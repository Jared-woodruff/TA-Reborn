//! Keyboard and mouse state accumulated from window events.

use std::collections::{HashMap, HashSet};

use glam::Vec2;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};

/// How far (window pixels) a held button may move from where it went down and still make a
/// click, not a drag.
pub const DRAG_THRESHOLD: f32 = 6.0;

#[derive(Default)]
pub struct Input {
    held: HashSet<KeyCode>,
    /// Keys reserved by the opt-in keyboard pointer for this frame.
    claimed: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    /// Chords use the modifiers at key-down, even if they change before redraw.
    key_modifiers: HashMap<KeyCode, ModifiersState>,
    /// The letters of the keys pressed this frame, as the player's layout has them ([`letter_of`]).
    letters: HashMap<KeyCode, char>,
    pub mouse: Vec2,
    pub mouse_delta: Vec2,
    /// The mouse's own motion (device counts), also while the cursor is held in the window
    /// (Perspective looks round with it), and whether any has come (where it never does, a
    /// remote desktop, the cursor's motion stands in).
    pub raw_delta: Vec2,
    pub raw_seen: bool,
    pub buttons_held: HashSet<MouseButtonId>,
    pub buttons_pressed: HashSet<MouseButtonId>,
    pub buttons_released: HashSet<MouseButtonId>,
    /// Modifiers belong to each click edge, not the eventual redraw. A quick Shift+click
    /// must still queue when Shift is released before the frame processes that click.
    pressed_modifiers: HashMap<MouseButtonId, ModifiersState>,
    released_modifiers: HashMap<MouseButtonId, ModifiersState>,
    /// Accumulated wheel movement in "lines" (positive = away from the user).
    pub wheel: f32,
    /// Camera displacement in physical screen pixels, accumulated between frames.
    pub trackpad_pan: Vec2,
    /// A touch surface's scrolling is under way ([`Self::camera_gesture`]).
    #[cfg(any(target_os = "macos", test))]
    touch_scroll: bool,
    /// The keyboard's modifiers and a gamepad's bumpers together.
    pub modifiers: winit::keyboard::ModifiersState,
    kb_modifiers: winit::keyboard::ModifiersState,
    pad_modifiers: winit::keyboard::ModifiersState,
    /// Gamepad: camera pan (-1..1 each way on screen), and the actions it struck this frame.
    pub pad_pan: Vec2,
    /// Gamepad: its right stick the same way (it moves the cursor), and the buttons it struck this
    /// frame as they are (Perspective's own uses of them, [`Self::pad_struck`]).
    pub pad_aim: Vec2,
    pad_buttons: Vec<gilrs::Button>,
    /// The cursor is over the window, as its last enter, leave or move said (edge scrolling stops
    /// when it leaves).
    pub cursor_inside: bool,
    pad_actions: HashSet<&'static str>,
    /// The buttons held, as each went down ([`Self::dragged`]).
    downs: HashMap<MouseButtonId, Down>,
}

/// A button gone down: where (the pointer as that frame ended) and with which modifiers, and
/// whether the pointer has since gone further than a click's few pixels from there.
#[derive(Clone, Copy, Debug)]
struct Down {
    at: Vec2,
    modifiers: ModifiersState,
    dragged: bool,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum MouseButtonId {
    Left,
    Right,
    Middle,
    Other(u16),
}

impl MouseButtonId {
    /// The two at a mouse's side.
    pub const BACK: MouseButtonId = MouseButtonId::Other(3);
    pub const FORWARD: MouseButtonId = MouseButtonId::Other(4);
}

impl From<MouseButton> for MouseButtonId {
    fn from(b: MouseButton) -> Self {
        match b {
            MouseButton::Left => MouseButtonId::Left,
            MouseButton::Right => MouseButtonId::Right,
            MouseButton::Middle => MouseButtonId::Middle,
            MouseButton::Back => MouseButtonId::BACK,
            MouseButton::Forward => MouseButtonId::FORWARD,
            MouseButton::Other(n) => MouseButtonId::Other(n),
        }
    }
}

/// A numpad's key as the main one of its name: the settings cannot tell the two apart (egui names
/// them alike), so a binding on one is on both.
pub fn main_key(code: KeyCode) -> KeyCode {
    use KeyCode::*;
    match code {
        Numpad0 => Digit0,
        Numpad1 => Digit1,
        Numpad2 => Digit2,
        Numpad3 => Digit3,
        Numpad4 => Digit4,
        Numpad5 => Digit5,
        Numpad6 => Digit6,
        Numpad7 => Digit7,
        Numpad8 => Digit8,
        Numpad9 => Digit9,
        NumpadEnter => Enter,
        NumpadDivide => Slash,
        NumpadSubtract => Minus,
        NumpadAdd | NumpadEqual => Equal,
        NumpadDecimal | NumpadComma => Period,
        code => code,
    }
}

/// The Latin letter (small) on a key: the one the player's layout types with it, `typed` (winit's
/// logical key, which Ctrl does not change; Shift only makes it a capital). The physical keys are named
/// by their places on a US keyboard, where a German one has Z and Y the other way round and a French
/// one its Z on W. A layout that types another script there (Russian, Greek, Hebrew) goes by the place,
/// as its keyboards' own Latin letters do; one with something else on the key (Dvorak's semicolon in
/// Z's place) has no letter there.
fn letter_of(key: KeyCode, typed: &Key) -> Option<char> {
    match typed {
        Key::Character(text) if text.is_ascii() => text.chars().next().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_lowercase()),
        _ => crate::keys::letter_at(key),
    }
}

impl Input {
    /// A benchmark accepts keyboard input only for its cancellation keys. Consume pointer
    /// and text events before egui sees them too: an idle pointer must not hover the scene,
    /// click an overlay, or ask egui to restore the system cursor. Window lifecycle events
    /// still reach the normal handler, so resizing, focus changes and closing keep working.
    pub fn benchmark_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput { .. } | WindowEvent::ModifiersChanged(_) => {
                self.on_event(event, false, false);
                true
            }
            WindowEvent::Focused(false) => {
                self.on_event(event, false, false);
                false
            }
            WindowEvent::CursorMoved { .. }
            | WindowEvent::CursorEntered { .. }
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::Touch(_)
            | WindowEvent::Ime(_)
            | WindowEvent::PinchGesture { .. }
            | WindowEvent::PanGesture { .. }
            | WindowEvent::DoubleTapGesture { .. }
            | WindowEvent::RotationGesture { .. } => true,
            _ => false,
        }
    }

    /// One notch zooms by this factor. Pinch and wheel use the same zoom limits and anchor.
    pub const WHEEL_ZOOM: f32 = 1.15;

    /// macOS delivers two-finger scrolling (including momentum) in physical pixels.
    /// Leave ordinary wheel notches and Command-scroll to the usual zoom handler.
    ///
    /// A mouse whose driver smooths its wheel sends pixels too, and is to zoom as any wheel. It is
    /// told apart by the gesture: macOS marks where a touch surface's scrolling begins and ends (a
    /// trackpad's, a Magic Mouse's; their momentum's as well), a wheel's it does not. So this is to
    /// be told of every scroll, though the battle view is not `free` to take it: one begun over a
    /// panel goes on over the battle.
    #[cfg(any(target_os = "macos", test))]
    pub fn camera_gesture(&mut self, event: &WindowEvent, free: bool) -> bool {
        use winit::event::TouchPhase;
        let mut touch = self.touch_scroll;
        if let WindowEvent::MouseWheel { phase, .. } = event {
            touch |= *phase == TouchPhase::Started;
            self.touch_scroll = touch && !matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
        }
        if !free {
            return false;
        }
        match event {
            WindowEvent::MouseWheel { delta: MouseScrollDelta::PixelDelta(p), .. } if touch && !self.modifiers.super_key() => {
                // The delta moves the map. Move the camera the other way, as for a middle drag.
                self.trackpad_pan -= Vec2::new(p.x as f32, p.y as f32);
            }
            WindowEvent::PinchGesture { delta, .. } => {
                // As in egui-winit, a magnification delta d scales by exp(d). winit permits NaN.
                if delta.is_finite() {
                    self.wheel += *delta as f32 / Self::WHEEL_ZOOM.ln();
                }
            }
            _ => return false,
        }
        true
    }

    /// A key is down: pressed just now, or (`repeat`) held since before, whoever had the keyboard then. That
    /// is no press of it: the key that started a battle, held a moment, cut its loading screen short.
    fn key_held_down(&mut self, code: KeyCode, letter: Option<char>, repeat: bool) {
        if self.held.insert(code) && !repeat {
            self.key_down(code, letter);
        }
    }

    /// Feeds a window event. `ui_wants_pointer`/`ui_wants_keyboard` suppress game input
    /// while the UI is being interacted with.
    pub fn on_event(&mut self, event: &WindowEvent, ui_wants_pointer: bool, ui_wants_keyboard: bool) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let code = main_key(code);
                    match event.state {
                        ElementState::Pressed if !ui_wants_keyboard => self.key_held_down(code, letter_of(code, &event.logical_key), event.repeat),
                        ElementState::Released => {
                            self.held.remove(&code);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.kb_modifiers = m.state();
                self.modifiers = self.kb_modifiers | self.pad_modifiers;
            }
            WindowEvent::CursorEntered { .. } => self.cursor_inside = true,
            WindowEvent::CursorLeft { .. } => self.cursor_inside = false,
            WindowEvent::CursorMoved { position, .. } => {
                // (A window is told of the cursor entering only as it crosses into it: after a
                // loading screen or a dialog has let the input go, the cursor still over the
                // window is known to be by its moves.)
                self.cursor_inside = true;
                let p = Vec2::new(position.x as f32, position.y as f32);
                self.mouse_delta += p - self.mouse;
                self.mouse = p;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = MouseButtonId::from(*button);
                // (The interface has no use for the buttons at a mouse's side: over it too, they
                // are whatever the player made of them, as the keys are.)
                let side = matches!(b, MouseButtonId::Other(_));
                match state {
                    ElementState::Pressed if !ui_wants_pointer || side => {
                        self.buttons_held.insert(b);
                        self.buttons_pressed.insert(b);
                        self.pressed_modifiers.insert(b, self.modifiers);
                    }
                    ElementState::Released => {
                        // Preserve UI-owned release metadata too, without exposing a game
                        // action. The HUD may finish a Shift+click after game input runs.
                        self.released_modifiers.insert(b, self.modifiers);
                        if self.buttons_held.remove(&b) {
                            self.buttons_released.insert(b);
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !ui_wants_pointer => {
                self.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
            }
            WindowEvent::Focused(false) => {
                // Releases can happen in another app. Retire both held state and pending
                // edges so returning cannot issue an old order or retain Ctrl/Shift.
                self.held.clear();
                self.buttons_held.clear();
                self.end_frame();
                self.modifiers = winit::keyboard::ModifiersState::empty();
                self.kb_modifiers = winit::keyboard::ModifiersState::empty();
                self.pad_modifiers = winit::keyboard::ModifiersState::empty();
                self.pad_pan = Vec2::ZERO;
                self.pad_aim = Vec2::ZERO;
            }
            _ => {}
        }
    }

    pub fn held(&self, key: KeyCode) -> bool {
        self.held.contains(&key) && !self.claimed.contains(&key)
    }

    pub fn pressed(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key) && !self.claimed.contains(&key)
    }

    /// Whether the key of `letter` (small) was pressed this frame, wherever the player's layout has it:
    /// for what is known by its letter on every keyboard, as Ctrl+Z is.
    pub fn letter_pressed(&self, letter: char) -> bool {
        self.pressed.iter().any(|key| !self.claimed.contains(key) && self.letters.get(key) == Some(&letter))
    }

    /// A key gone down this frame, with the letter on it.
    fn key_down(&mut self, key: KeyCode, letter: Option<char>) {
        self.pressed.insert(key);
        self.key_modifiers.insert(key, self.modifiers);
        match letter {
            Some(letter) => self.letters.insert(key, letter),
            None => self.letters.remove(&key),
        };
    }

    pub fn key_pressed_modifiers(&self, key: KeyCode) -> ModifiersState {
        self.key_modifiers.get(&key).copied().unwrap_or(self.modifiers)
    }

    /// The keys and the keyboard's modifiers let go of, as when the window loses the keyboard,
    /// but not the pointer's buttons: the companion screen lost the keyboard it passed on here
    /// (the releases of the keys held through it go to another window), while the pointer's are
    /// this window's own.
    pub fn let_go_of_keys(&mut self) {
        self.held.clear();
        self.pressed.clear();
        self.key_modifiers.clear();
        self.letters.clear();
        self.kb_modifiers = ModifiersState::empty();
        self.modifiers = self.pad_modifiers;
    }

    /// Reserve keys without losing physical holds: movement continues next frame and
    /// normal battle hotkeys cannot run alongside the keyboard pointer's actions.
    pub fn claim_keys(&mut self, keys: &[KeyCode]) {
        self.claimed.extend(keys.iter().copied());
    }

    /// A button's press or click of this frame, done with: nothing else answers it.
    pub fn claim_button(&mut self, button: MouseButtonId) {
        self.buttons_pressed.remove(&button);
        self.buttons_released.remove(&button);
    }

    /// Everything pressed, clicked or struck this frame, done with: the settings wait for a key,
    /// which is theirs. What is held stays so (a key's repeats are no press of it once they have
    /// it).
    pub fn claim_presses(&mut self) {
        self.pressed.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.pad_actions.clear();
        self.pad_buttons.clear();
    }

    /// Whether anything was pressed or clicked this frame, on the keyboard, the mouse or the pad.
    pub fn struck(&self) -> bool {
        !self.pressed.is_empty() || !self.buttons_pressed.is_empty() || !self.pad_buttons.is_empty()
    }

    /// Presses a key for this frame (scripted checks), as on a US keyboard.
    pub fn press(&mut self, key: KeyCode) {
        self.held.insert(key);
        self.key_down(key, crate::keys::letter_at(key));
    }

    /// The keyboard's modifiers held from now on (scripted checks).
    pub fn script_modifiers(&mut self, held: ModifiersState) {
        self.kb_modifiers = held;
        self.modifiers = held | self.pad_modifiers;
    }

    /// Lets go of a key (scripted checks).
    pub fn release(&mut self, key: KeyCode) {
        self.held.remove(&key);
    }

    /// The keys pressed this frame.
    pub fn pressed_keys(&self) -> Vec<KeyCode> {
        self.pressed.iter().filter(|key| !self.claimed.contains(key)).copied().collect()
    }

    pub fn button_held(&self, b: MouseButtonId) -> bool {
        self.buttons_held.contains(&b)
    }

    pub fn button_pressed(&self, b: MouseButtonId) -> bool {
        self.buttons_pressed.contains(&b)
    }

    pub fn button_released(&self, b: MouseButtonId) -> bool {
        self.buttons_released.contains(&b)
    }

    /// The button, since it went down, has gone further than a click's few pixels
    /// (`DRAG_THRESHOLD`) from where it did: a drag, which may turn the 3D view
    /// (`App::update_camera`) and is no click when it comes up, even back where it began (players
    /// giving orders with the right button found every click turned the view a little). Kept here,
    /// not by the battle, so that every view whose camera turns sees it (photo mode and the map
    /// editor too, which take no orders). Never in the frame the button goes down.
    pub fn dragged(&self, b: MouseButtonId) -> bool {
        !self.buttons_pressed.contains(&b) && self.downs.get(&b).is_some_and(|down| down.dragged || (self.mouse - down.at).length() >= DRAG_THRESHOLD)
    }

    /// The button came up this frame, a click ([`Self::dragged`]): the modifiers it went down with.
    pub fn clicked(&self, b: MouseButtonId) -> Option<ModifiersState> {
        (self.button_released(b) && !self.dragged(b)).then(|| self.down_modifiers(b))
    }

    /// The modifiers a button went down with, held since or let go of this frame.
    pub fn down_modifiers(&self, b: MouseButtonId) -> ModifiersState {
        match self.downs.get(&b) {
            Some(down) if !self.button_pressed(b) => down.modifiers,
            _ => self.button_pressed_modifiers(b),
        }
    }

    /// Modifiers when this button was pressed/released, falling back to the current
    /// state for held gestures and scripted input that directly supplies button edges.
    pub fn button_pressed_modifiers(&self, b: MouseButtonId) -> ModifiersState {
        self.pressed_modifiers.get(&b).copied().unwrap_or(self.modifiers)
    }

    pub fn button_released_modifiers(&self, b: MouseButtonId) -> ModifiersState {
        self.released_modifiers.get(&b).copied().unwrap_or(self.modifiers)
    }

    /// Includes UI-owned releases for deciding when to retire a repeated tool. Unlike
    /// `button_released`, this must never be used to dispatch a battlefield command.
    pub fn pointer_released(&self, b: MouseButtonId) -> bool {
        self.buttons_released.contains(&b) || self.released_modifiers.contains_key(&b)
    }

    /// A gamepad's frame: its cursor, clicks (not over the interface), keys, actions and
    /// bumpers become this input's.
    pub fn apply_pad(&mut self, f: &crate::gamepad::PadFrame, ui_wants_pointer: bool) {
        let mut pad = ModifiersState::empty();
        if f.shift {
            pad |= ModifiersState::SHIFT;
        }
        if f.ctrl {
            pad |= ModifiersState::CONTROL;
        }
        self.pad_modifiers = pad;
        self.modifiers = self.kb_modifiers | pad;
        self.pad_pan = f.pan;
        self.pad_aim = f.aim;
        self.pad_buttons.extend(f.struck.iter().copied());
        if !ui_wants_pointer { self.wheel += f.zoom; }
        if let Some(p) = f.cursor {
            self.mouse_delta += p - self.mouse;
            self.mouse = p;
        }
        for (b, state) in [(MouseButtonId::Left, f.left), (MouseButtonId::Right, f.right)] {
            match state {
                Some(true) if !ui_wants_pointer => {
                    if self.buttons_held.insert(b) {
                        self.buttons_pressed.insert(b);
                        self.pressed_modifiers.insert(b, self.modifiers);
                    }
                }
                Some(false) => {
                    self.released_modifiers.insert(b, self.modifiers);
                    if self.buttons_held.remove(&b) {
                        self.buttons_released.insert(b);
                    }
                }
                _ => {}
            }
        }
        for &key in &f.keys {
            self.pressed.insert(key);
            self.key_modifiers.entry(key).or_insert(self.modifiers);
        }
        self.pad_actions.extend(f.actions.iter().copied());
    }

    /// A gamepad struck this action this frame.
    pub fn pad_action(&self, action: &str) -> bool {
        self.pad_actions.contains(action)
    }

    /// A gamepad struck this button this frame.
    pub fn pad_struck(&self, button: gilrs::Button) -> bool {
        self.pad_buttons.contains(&button)
    }

    /// A gamepad's right bumper is held (Ctrl in a battle; Perspective's trigger).
    pub fn pad_right_bumper(&self) -> bool {
        self.pad_modifiers.control_key()
    }

    /// Which way the cursor scrolls the view `size` (window pixels) from its edges: -1, 0 or 1
    /// each way, within a few pixels of a side. Only from inside the view: a drag carried out
    /// of the window goes on reporting where the cursor is out there (Windows and macOS do),
    /// and must not scroll.
    pub fn edge_scroll(&self, size: Vec2) -> Vec2 {
        const EDGE: f32 = 3.0;
        let m = self.mouse;
        if !self.cursor_inside || m.x < 0.0 || m.y < 0.0 || m.x >= size.x || m.y >= size.y {
            return Vec2::ZERO;
        }
        Vec2::new(
            if m.x <= EDGE { -1.0 } else if m.x >= size.x - 1.0 - EDGE { 1.0 } else { 0.0 },
            if m.y <= EDGE { -1.0 } else if m.y >= size.y - 1.0 - EDGE { 1.0 } else { 0.0 },
        )
    }

    /// Nothing pressed or held this frame, and the pointer away (the benchmark's battles take no
    /// input). Keep the keyboard modifiers: cancellation can be a chord whose modifier was
    /// pressed in an earlier frame.
    pub fn ignore(&mut self) {
        self.end_frame();
        self.held.clear();
        self.buttons_held.clear();
        self.pad_pan = Vec2::ZERO;
        self.pad_aim = Vec2::ZERO;
        self.cursor_inside = false;
    }

    /// Clears per-frame edge state; call at the end of each frame.
    pub fn end_frame(&mut self) {
        // (The buttons' drags, `dragged`: where each went down, and whether it has gone far enough
        // from there, as the frames saw the pointer: scripted input moves it without window
        // events.)
        for &b in &self.buttons_pressed {
            self.downs.insert(b, Down { at: self.mouse, modifiers: self.button_pressed_modifiers(b), dragged: false });
        }
        let (mouse, held) = (self.mouse, &self.buttons_held);
        self.downs.retain(|b, down| {
            down.dragged |= (mouse - down.at).length() >= DRAG_THRESHOLD;
            held.contains(b)
        });
        self.claimed.clear();
        self.pad_actions.clear();
        self.pad_buttons.clear();
        self.pressed.clear();
        self.key_modifiers.clear();
        self.letters.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.pressed_modifiers.clear();
        self.released_modifiers.clear();
        self.trackpad_pan = Vec2::ZERO;
        self.mouse_delta = Vec2::ZERO;
        self.raw_delta = Vec2::ZERO;
        self.wheel = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    use winit::event::{DeviceId, Ime, Touch, TouchPhase};
    use winit::keyboard::ModifiersState;

    #[test]
    fn cursor_movement_restores_edge_scrolling_after_input_is_ignored() {
        let mut input = Input::default();
        let device_id = DeviceId::dummy();
        input.on_event(&WindowEvent::CursorEntered { device_id }, false, false);
        input.ignore();
        assert!(!input.cursor_inside);
        input.on_event(&WindowEvent::CursorMoved { device_id, position: PhysicalPosition::new(1919.0, 540.0) }, true, true);
        assert!(input.cursor_inside);
        assert_eq!(input.mouse, Vec2::new(1919.0, 540.0));
        input.end_frame();
        assert!(input.cursor_inside);
        assert_eq!(input.mouse, Vec2::new(1919.0, 540.0));
    }

    /// A key held since before the input began (a loading screen's begins anew, a chat line's Enter was the
    /// chat's) is held, and is not pressed by its own repeats.
    #[test]
    fn a_key_held_since_before_is_not_pressed_again() {
        let mut input = Input::default();
        for _ in 0..3 {
            input.key_held_down(KeyCode::Enter, None, true);
            assert!(input.held(KeyCode::Enter) && !input.pressed(KeyCode::Enter) && !input.struck());
            input.end_frame();
        }
        input.key_held_down(KeyCode::Space, None, false);
        assert!(input.pressed(KeyCode::Space) && input.struck());
    }

    /// The companion screen losing the keyboard lets go of the keys and modifiers it passed on,
    /// and of nothing of the pointer's: a click on the battle's window that took the keyboard
    /// back is not lost.
    #[test]
    fn letting_go_of_the_keys_keeps_the_pointers_buttons() {
        let mut input = Input::default();
        input.on_event(&WindowEvent::ModifiersChanged(ModifiersState::SHIFT.into()), false, false);
        input.press(KeyCode::ArrowLeft);
        input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state: ElementState::Pressed, button: MouseButton::Left }, false, false);
        input.let_go_of_keys();
        assert!(!input.held(KeyCode::ArrowLeft) && !input.pressed(KeyCode::ArrowLeft));
        assert!(input.modifiers.is_empty());
        assert!(input.button_held(MouseButtonId::Left) && input.button_pressed(MouseButtonId::Left), "the click stays");
    }

    /// Ctrl+Z is the key marked Z on every keyboard: by the letter the player's layout has on the key,
    /// by the key's place where the layout has no Latin letters.
    #[test]
    fn a_letter_is_the_one_the_players_layout_has_on_the_key() {
        let typed = |code: KeyCode, text: &str| {
            let mut input = Input::default();
            input.on_event(&WindowEvent::ModifiersChanged(ModifiersState::CONTROL.into()), false, false);
            input.key_down(code, letter_of(code, &Key::Character(text.into())));
            assert!(input.pressed(code), "the key's place stays what the battle's keys go by");
            ('a'..='z').filter(|&c| input.letter_pressed(c)).collect::<String>()
        };
        assert_eq!(typed(KeyCode::KeyZ, "z"), "z", "a US keyboard");
        assert_eq!(typed(KeyCode::KeyZ, "Z"), "z", "with Shift");
        assert_eq!((typed(KeyCode::KeyY, "z"), typed(KeyCode::KeyZ, "y")), ("z".into(), "y".into()), "a German one");
        assert_eq!((typed(KeyCode::KeyW, "z"), typed(KeyCode::KeyZ, "w")), ("z".into(), "w".into()), "a French one");
        assert_eq!((typed(KeyCode::Slash, "z"), typed(KeyCode::KeyZ, ";")), ("z".into(), String::new()), "Dvorak's");
        assert_eq!((typed(KeyCode::KeyZ, "я"), typed(KeyCode::KeyS, "Ы")), ("z".into(), "s".into()), "a Russian one, by its places");
        assert_eq!(letter_of(KeyCode::KeyZ, &Key::Named(winit::keyboard::NamedKey::Process)), Some('z'), "an input method has the key: by its place");
        assert_eq!(letter_of(KeyCode::Escape, &Key::Named(winit::keyboard::NamedKey::Escape)), None);
        // Let go of with the frame, and theirs who claim the key.
        let mut input = Input::default();
        input.press(KeyCode::KeyZ);
        assert!(input.letter_pressed('z'), "a scripted key is a US keyboard's");
        input.claim_keys(&[KeyCode::KeyZ]);
        assert!(!input.letter_pressed('z'));
        input.end_frame();
        assert!(!input.letter_pressed('z'));
    }

    #[test]
    fn cursor_movement_initializes_tracking_without_an_enter_event() {
        let mut input = Input::default();
        input.on_event(&WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: PhysicalPosition::new(0.0, 540.0) }, false, false);
        assert!(input.cursor_inside);
        assert_eq!(input.mouse, Vec2::new(0.0, 540.0));
    }

    #[test]
    fn cursor_leave_stops_edge_scrolling_until_the_cursor_returns() {
        let mut input = Input::default();
        let device_id = DeviceId::dummy();
        input.on_event(&WindowEvent::CursorEntered { device_id }, true, true);
        assert!(input.cursor_inside);
        input.on_event(&WindowEvent::CursorLeft { device_id }, true, true);
        input.end_frame();
        assert!(!input.cursor_inside);
        input.on_event(&WindowEvent::CursorEntered { device_id }, true, true);
        assert!(input.cursor_inside);
    }

    #[test]
    fn edge_scrolling_comes_from_inside_the_view_only() {
        let (mut input, size, device_id) = (Input::default(), Vec2::new(1920.0, 1080.0), DeviceId::dummy());
        let at = |input: &mut Input, x: f64, y: f64| {
            input.on_event(&WindowEvent::CursorMoved { device_id, position: PhysicalPosition::new(x, y) }, false, false);
            input.edge_scroll(size)
        };
        assert_eq!(at(&mut input, 960.0, 540.0), Vec2::ZERO);
        assert_eq!(at(&mut input, 0.0, 540.0), Vec2::new(-1.0, 0.0));
        assert_eq!(at(&mut input, 1919.0, 540.0), Vec2::new(1.0, 0.0));
        assert_eq!(at(&mut input, 960.0, 2.0), Vec2::new(0.0, -1.0));
        assert_eq!(at(&mut input, 1917.0, 1079.0), Vec2::new(1.0, 1.0));
        // A drag carried out of the window: Windows says it left, then goes on with moves from
        // out there, which say the cursor is over the window again.
        input.on_event(&WindowEvent::CursorLeft { device_id }, false, false);
        for (x, y) in [(-200.0, 540.0), (2400.0, 540.0), (960.0, -5.0), (960.0, 1080.0)] {
            assert_eq!(at(&mut input, x, y), Vec2::ZERO, "the cursor at {x}, {y}, outside the view");
        }
        // The cursor gone from the window where it last was: at the edge, it scrolls nothing.
        at(&mut input, 0.0, 540.0);
        input.on_event(&WindowEvent::CursorLeft { device_id }, false, false);
        assert_eq!(input.edge_scroll(size), Vec2::ZERO);
    }

    fn scroll(delta: MouseScrollDelta) -> WindowEvent {
        scroll_phase(delta, TouchPhase::Moved)
    }

    fn scroll_phase(delta: MouseScrollDelta, phase: TouchPhase) -> WindowEvent {
        WindowEvent::MouseWheel { device_id: DeviceId::dummy(), delta, phase }
    }

    /// As macOS sends them, precise: where a touch gesture (or its momentum) begins or ends.
    fn touch(phase: TouchPhase) -> WindowEvent {
        scroll_phase(MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 0.0)), phase)
    }

    #[test]
    fn trackpad_scroll_drags_the_map_in_both_axes_without_zoom_or_button_events() {
        let mut input = Input::default();
        let drag = scroll(MouseScrollDelta::PixelDelta(PhysicalPosition::new(24.5, -12.0)));
        assert!(input.camera_gesture(&touch(TouchPhase::Started), true));
        for _ in 0..2 {
            if !input.camera_gesture(&drag, true) { input.on_event(&drag, false, false); }
        }
        assert_eq!(input.wheel, 0.0);
        assert_eq!(input.trackpad_pan, Vec2::new(-49.0, 24.0));
        assert!(input.buttons_pressed.is_empty() && input.buttons_held.is_empty());
        assert_eq!(input.mouse_delta, Vec2::ZERO);
        input.end_frame();
        assert_eq!(input.trackpad_pan, Vec2::ZERO);
        input.camera_gesture(&drag, true);
        input.on_event(&WindowEvent::Focused(false), false, false);
        assert_eq!(input.trackpad_pan, Vec2::ZERO);
    }

    /// A mouse whose driver smooths its wheel sends pixels as a trackpad does, but no beginning
    /// or end of a gesture: it zooms, as it did, and goes on doing so after a trackpad was used.
    #[test]
    fn a_mouse_with_smooth_scrolling_zooms_as_any_wheel() {
        let mut input = Input::default();
        let turn = scroll(MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 60.0)));
        let turned = |input: &mut Input| {
            input.end_frame();
            if !input.camera_gesture(&turn, true) { input.on_event(&turn, false, false); }
            (input.wheel, input.trackpad_pan)
        };
        assert_eq!(turned(&mut input), (1.0, Vec2::ZERO), "a mouse's");
        input.camera_gesture(&touch(TouchPhase::Started), true);
        assert_eq!(turned(&mut input), (0.0, Vec2::new(0.0, -60.0)), "the fingers on the trackpad");
        input.camera_gesture(&touch(TouchPhase::Ended), true);
        input.camera_gesture(&touch(TouchPhase::Started), true);
        assert_eq!(turned(&mut input), (0.0, Vec2::new(0.0, -60.0)), "its momentum, the fingers gone");
        input.camera_gesture(&touch(TouchPhase::Ended), true);
        assert_eq!(turned(&mut input), (1.0, Vec2::ZERO), "the mouse again");
        input.camera_gesture(&touch(TouchPhase::Started), true);
        input.camera_gesture(&touch(TouchPhase::Cancelled), true);
        assert_eq!(turned(&mut input), (1.0, Vec2::ZERO), "fingers laid on the trackpad and lifted");
    }

    /// A touch gesture begun over a panel, which takes it, pans the battle once the pointer is
    /// over that: it never turns into a zoom half way.
    #[test]
    fn a_trackpad_gesture_begun_over_a_panel_pans_the_battle_after_it() {
        let mut input = Input::default();
        let drag = scroll(MouseScrollDelta::PixelDelta(PhysicalPosition::new(10.0, 0.0)));
        assert!(!input.camera_gesture(&touch(TouchPhase::Started), false));
        assert!(!input.camera_gesture(&drag, false), "the panel's");
        assert_eq!(input.trackpad_pan, Vec2::ZERO);
        assert!(input.camera_gesture(&drag, true));
        assert_eq!(input.trackpad_pan, Vec2::new(-10.0, 0.0));
        assert!(!input.camera_gesture(&touch(TouchPhase::Ended), false), "ended over a panel");
        assert!(!input.camera_gesture(&drag, true), "and over with");
    }

    #[test]
    fn pinch_zooms_and_wheel_or_command_scroll_keep_their_zoom() {
        let mut input = Input::default();
        let pinch = |delta| WindowEvent::PinchGesture { device_id: DeviceId::dummy(), delta, phase: TouchPhase::Moved };
        assert!(input.camera_gesture(&pinch(0.2), true));
        assert!((Input::WHEEL_ZOOM.powf(input.wheel) - 0.2_f32.exp()).abs() < 1e-5);
        input.camera_gesture(&pinch(f64::NAN), true);
        input.camera_gesture(&pinch(-0.2), true);
        assert!(input.wheel.abs() < 1e-5);
        let wheel = scroll(MouseScrollDelta::LineDelta(0.0, 2.0));
        assert!(!input.camera_gesture(&wheel, true));
        input.on_event(&wheel, false, false);
        input.modifiers = ModifiersState::SUPER;
        let precise = scroll(MouseScrollDelta::PixelDelta(PhysicalPosition::new(3.0, 60.0)));
        assert!(!input.camera_gesture(&touch(TouchPhase::Started), true));
        assert!(!input.camera_gesture(&precise, true));
        input.on_event(&precise, false, false);
        assert_eq!(input.wheel, 3.0);
        assert_eq!(input.trackpad_pan, Vec2::ZERO);
    }

    #[test]
    fn ui_pointer_capture_blocks_controller_zoom_as_it_blocks_the_mouse_wheel() {
        let mut input = Input::default();
        let wheel = WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(), delta: MouseScrollDelta::LineDelta(0.0, 2.0), phase: TouchPhase::Moved,
        };
        let pad = crate::gamepad::PadFrame { zoom: 2.0, left: Some(true), ..Default::default() };
        input.on_event(&wheel, true, false);
        input.apply_pad(&pad, true);
        assert_eq!(input.wheel, 0.0, "scrolling over a HUD control must not zoom the battlefield");
        assert!(!input.button_pressed(MouseButtonId::Left));
        input.on_event(&wheel, false, false);
        input.apply_pad(&pad, false);
        assert_eq!(input.wheel, 4.0, "both input devices still zoom over the battlefield");
        assert!(input.button_pressed(MouseButtonId::Left));
    }

    #[test]
    fn modal_input_discard_clears_newly_polled_controller_actions() {
        let mut input = Input::default();
        let pad = crate::gamepad::PadFrame {
            keys: vec![KeyCode::Escape, KeyCode::Digit1], actions: vec!["stop", "fight"],
            pan: Vec2::ONE, zoom: 1.0, left: Some(true), ..Default::default()
        };
        input.apply_pad(&pad, false);
        input.ignore();
        assert!(!input.pressed(KeyCode::Escape) && !input.pressed(KeyCode::Digit1));
        assert!(!input.pad_action("stop") && !input.pad_action("fight"));
        assert_eq!(input.pad_pan, Vec2::ZERO);
        assert_eq!(input.wheel, 0.0);
        assert!(!input.button_held(MouseButtonId::Left) && !input.button_pressed(MouseButtonId::Left));
        // The frame remains intact for the separate egui input consumer.
        assert!(!crate::gamepad::Gamepad::egui_events(&pad, Vec2::ZERO, 1.0, egui::Modifiers::NONE).is_empty());
    }

    fn mouse_event(input: &mut Input, button: MouseButton, state: ElementState, over_ui: bool) {
        input.on_event(&WindowEvent::MouseInput { device_id: DeviceId::dummy(), state, button }, over_ui, false);
    }

    fn modifiers(input: &mut Input, modifiers: ModifiersState) {
        input.on_event(&WindowEvent::ModifiersChanged(modifiers.into()), false, false);
    }

    #[test]
    fn quick_keyboard_chords_keep_the_modifiers_of_the_press() {
        // (A attacks and Ctrl+A selects everything.)
        let keys = crate::keys::Bindings::from_config(&Default::default());
        let (plain, chord) = ("attack", "select_all");
        let mut input = Input::default();
        modifiers(&mut input, ModifiersState::CONTROL);
        input.press(KeyCode::KeyA);
        modifiers(&mut input, ModifiersState::empty());
        input.apply_pad(&crate::gamepad::PadFrame::default(), false);
        assert!(keys.pressed(&input, chord), "releasing Ctrl before redraw must not lose Ctrl+A");
        assert!(!keys.pressed(&input, plain), "Ctrl+A must not become a plain A command");
        assert!(keys.held(&input, plain) && !keys.held(&input, chord), "holds follow the current modifiers");
        input.end_frame();
        input.press(KeyCode::KeyA);
        modifiers(&mut input, ModifiersState::CONTROL);
        assert!(keys.pressed(&input, plain), "a later Ctrl press must not change an earlier A");
        assert!(!keys.pressed(&input, chord));
    }

    /// The buttons at a mouse's side are the game's over the interface too, as the keys are.
    #[test]
    fn side_buttons_reach_the_game_over_a_panel() {
        let mut input = Input::default();
        for button in [MouseButton::Back, MouseButton::Middle, MouseButton::Left] {
            mouse_event(&mut input, button, ElementState::Pressed, true);
        }
        assert_eq!(input.buttons_pressed, HashSet::from([MouseButtonId::BACK]));
        input.end_frame();
        mouse_event(&mut input, MouseButton::Back, ElementState::Released, true);
        assert!(input.clicked(MouseButtonId::BACK).is_some());
    }

    /// A key the settings are given is no shortcut of the game's, nor are its repeats.
    #[test]
    fn a_press_the_settings_take_is_not_the_games() {
        let mut input = Input::default();
        input.press(KeyCode::F10);
        mouse_event(&mut input, MouseButton::Middle, ElementState::Pressed, false);
        input.apply_pad(&crate::gamepad::PadFrame { actions: vec!["stop"], struck: vec![gilrs::Button::North], ..Default::default() }, false);
        input.claim_presses();
        assert!(!input.pressed(KeyCode::F10) && input.held(KeyCode::F10));
        assert!(!input.button_pressed(MouseButtonId::Middle) && !input.pad_action("stop") && !input.pad_struck(gilrs::Button::North));
        input.end_frame();
        mouse_event(&mut input, MouseButton::Middle, ElementState::Released, false);
        input.claim_button(MouseButtonId::Middle);
        assert_eq!(input.clicked(MouseButtonId::Middle), None);
    }

    #[test]
    fn a_drag_is_further_than_a_clicks_few_pixels() {
        use MouseButtonId::{Left, Right};
        let mut input = Input { mouse: Vec2::new(500.0, 400.0), ..Default::default() };
        let moved = |input: &mut Input, x: f32| {
            let p = PhysicalPosition::new(f64::from(x), 400.0);
            input.on_event(&WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: p }, false, false);
        };
        // A click whose pointer shakes by 4 px: never a drag, not even as it comes up.
        modifiers(&mut input, ModifiersState::ALT);
        mouse_event(&mut input, MouseButton::Right, ElementState::Pressed, false);
        assert!(!input.dragged(Right), "not in the frame it goes down");
        input.end_frame();
        modifiers(&mut input, ModifiersState::empty());
        moved(&mut input, 504.0);
        assert!(!input.dragged(Right), "a click's few pixels");
        assert_eq!(input.clicked(Right), None, "not yet let go of");
        input.end_frame();
        mouse_event(&mut input, MouseButton::Right, ElementState::Released, false);
        assert_eq!(input.clicked(Right), Some(ModifiersState::ALT), "a click, with what it went down with");
        input.end_frame();
        // A drag of 40 px: dragging, and still a drag back where it began and as it comes up.
        mouse_event(&mut input, MouseButton::Right, ElementState::Pressed, false);
        assert!(!input.dragged(Right), "a new press starts afresh");
        input.end_frame();
        moved(&mut input, 544.0);
        assert!(input.dragged(Right) && !input.dragged(Left), "a drag, and of no other button");
        input.end_frame();
        moved(&mut input, 504.0);
        assert!(input.dragged(Right), "still a drag, back where it began");
        input.end_frame();
        mouse_event(&mut input, MouseButton::Right, ElementState::Released, false);
        assert!(input.button_released(Right) && input.dragged(Right) && input.clicked(Right).is_none(), "a drag's release is no click");
        input.end_frame();
        assert!(!input.dragged(Right), "over with");
        // Moved and let go between two frames: a drag all the same.
        mouse_event(&mut input, MouseButton::Right, ElementState::Pressed, false);
        input.end_frame();
        moved(&mut input, 560.0);
        mouse_event(&mut input, MouseButton::Right, ElementState::Released, false);
        assert!(input.dragged(Right), "let go far from where it went down");
        input.end_frame();
        // A scripted click, down and up in one frame, wherever the pointer was set: a click.
        input.mouse = Vec2::new(100.0, 100.0);
        input.modifiers = ModifiersState::SHIFT;
        input.buttons_pressed.insert(Right);
        input.buttons_released.insert(Right);
        assert_eq!(input.clicked(Right), Some(ModifiersState::SHIFT), "a click in one frame");
        input.end_frame();
        // Two buttons at once, each by itself.
        mouse_event(&mut input, MouseButton::Left, ElementState::Pressed, false);
        input.end_frame();
        moved(&mut input, 700.0);
        mouse_event(&mut input, MouseButton::Right, ElementState::Pressed, false);
        input.end_frame();
        mouse_event(&mut input, MouseButton::Right, ElementState::Released, false);
        assert!(input.dragged(Left) && input.clicked(Right).is_some());
    }

    #[test]
    fn completed_shift_click_keeps_queue_modifier_until_the_frame_handles_it() {
        for button in [MouseButton::Left, MouseButton::Right] {
            let mut input = Input::default();
            modifiers(&mut input, ModifiersState::SHIFT);
            mouse_event(&mut input, button, ElementState::Pressed, false);
            input.end_frame(); // mouse-down and mouse-up can fall in different frames
            mouse_event(&mut input, button, ElementState::Released, false);
            modifiers(&mut input, ModifiersState::empty());
            input.apply_pad(&crate::gamepad::PadFrame::default(), false);
            let button = MouseButtonId::from(button);
            assert!(!input.modifiers.shift_key(), "the live keyboard state has moved on");
            assert!(input.button_released(button));
            assert!(input.button_released_modifiers(button).shift_key(), "the completed Shift+click still queues its order");
            input.end_frame();
            assert!(!input.button_released_modifiers(button).shift_key(), "the following plain click does not inherit Shift");
        }
    }

    #[test]
    fn mouse_modifier_edges_are_independent_and_ui_clicks_do_not_leak() {
        let mut input = Input::default();
        modifiers(&mut input, ModifiersState::CONTROL | ModifiersState::SHIFT);
        mouse_event(&mut input, MouseButton::Left, ElementState::Pressed, false);
        mouse_event(&mut input, MouseButton::Left, ElementState::Released, false);
        modifiers(&mut input, ModifiersState::empty());
        mouse_event(&mut input, MouseButton::Right, ElementState::Pressed, false);
        mouse_event(&mut input, MouseButton::Right, ElementState::Released, false);
        modifiers(&mut input, ModifiersState::SHIFT);
        assert_eq!(input.button_pressed_modifiers(MouseButtonId::Left), ModifiersState::CONTROL | ModifiersState::SHIFT);
        assert_eq!(input.button_released_modifiers(MouseButtonId::Left), ModifiersState::CONTROL | ModifiersState::SHIFT);
        assert!(input.button_released_modifiers(MouseButtonId::Right).is_empty(), "a later Shift press must not queue an earlier plain click");
        input.on_event(&WindowEvent::Focused(false), false, false);
        assert!(input.pressed_modifiers.is_empty() && input.released_modifiers.is_empty());
        modifiers(&mut input, ModifiersState::SHIFT);
        mouse_event(&mut input, MouseButton::Left, ElementState::Pressed, true);
        mouse_event(&mut input, MouseButton::Left, ElementState::Released, false);
        assert!(!input.button_released(MouseButtonId::Left));
        assert!(input.pointer_released(MouseButtonId::Left), "a HUD release delays repeat-mode cleanup until the HUD handles its own click");
        assert!(input.button_released_modifiers(MouseButtonId::Left).shift_key());
    }

    #[test]
    fn releasing_keyboard_shift_preserves_a_held_gamepad_queue_bumper() {
        let mut input = Input::default();
        modifiers(&mut input, ModifiersState::SHIFT);
        input.apply_pad(&crate::gamepad::PadFrame { shift: true, ..Default::default() }, false);
        mouse_event(&mut input, MouseButton::Right, ElementState::Pressed, false);
        modifiers(&mut input, ModifiersState::empty());
        mouse_event(&mut input, MouseButton::Right, ElementState::Released, false);
        assert!(input.button_released_modifiers(MouseButtonId::Right).shift_key(), "keyboard and gamepad holds are independent even between pad polls");
        input.apply_pad(&crate::gamepad::PadFrame::default(), false);
        assert!(!input.modifiers.shift_key());
    }

    #[test]
    fn gamepad_click_edges_use_the_same_frames_bumpers() {
        let mut input = Input::default();
        input.apply_pad(&crate::gamepad::PadFrame { left: Some(true), shift: true, ctrl: true, ..Default::default() }, false);
        assert_eq!(input.button_pressed_modifiers(MouseButtonId::Left), ModifiersState::SHIFT | ModifiersState::CONTROL);
        input.end_frame();
        input.apply_pad(&crate::gamepad::PadFrame { left: Some(false), shift: true, ..Default::default() }, false);
        input.apply_pad(&crate::gamepad::PadFrame::default(), false);
        assert_eq!(input.button_released_modifiers(MouseButtonId::Left), ModifiersState::SHIFT);
        assert!(input.modifiers.is_empty());
    }

    #[test]
    fn gameplay_focus_loss_releases_modifiers_and_pending_actions() {
        let mut input = Input::default();
        input.on_event(&WindowEvent::ModifiersChanged((ModifiersState::CONTROL | ModifiersState::SHIFT).into()), false, false);
        input.press(KeyCode::KeyD);
        input.buttons_held.insert(MouseButtonId::Right);
        input.buttons_pressed.insert(MouseButtonId::Right);
        input.wheel = 2.0;
        input.on_event(&WindowEvent::Focused(false), false, false);
        input.on_event(&WindowEvent::Focused(true), false, false);
        assert!(!input.held(KeyCode::KeyD) && !input.pressed(KeyCode::KeyD), "unhandled commands must not survive leaving the window");
        assert!(input.modifiers.is_empty(), "Ctrl/Shift released in another app must not force fire or queue orders on return");
        assert!(!input.button_held(MouseButtonId::Right) && !input.button_pressed(MouseButtonId::Right));
        assert_eq!(input.wheel, 0.0);
        input.apply_pad(&crate::gamepad::PadFrame::default(), false);
        assert!(input.modifiers.is_empty(), "gamepad input must not restore stale keyboard modifiers");
        input.on_event(&WindowEvent::ModifiersChanged(ModifiersState::SHIFT.into()), false, false);
        assert!(input.modifiers.shift_key(), "fresh modifiers still work");
    }

    #[test]
    fn benchmark_pointer_events_never_reach_game_or_ui() {
        let device_id = DeviceId::dummy();
        let mut input = Input { mouse: Vec2::new(40.0, 80.0), ..Default::default() };
        let events = [
            WindowEvent::CursorEntered { device_id },
            WindowEvent::CursorMoved { device_id, position: PhysicalPosition::new(400.0, 600.0) },
            WindowEvent::MouseInput { device_id, state: ElementState::Pressed, button: MouseButton::Left },
            WindowEvent::MouseWheel { device_id, delta: MouseScrollDelta::LineDelta(0.0, 3.0), phase: TouchPhase::Moved },
            WindowEvent::Touch(Touch { device_id, phase: TouchPhase::Started, location: PhysicalPosition::new(400.0, 600.0), force: None, id: 0 }),
            WindowEvent::Ime(Ime::Commit("q".into())),
            WindowEvent::CursorLeft { device_id },
            WindowEvent::CursorEntered { device_id },
        ];
        for event in events {
            assert!(input.benchmark_event(&event), "must stop before egui: {event:?}");
            assert_eq!(input.mouse, Vec2::new(40.0, 80.0));
            assert_eq!(input.mouse_delta, Vec2::ZERO);
            assert_eq!(input.wheel, 0.0);
            assert!(input.buttons_held.is_empty());
            assert!(input.buttons_pressed.is_empty());
            assert!(!input.cursor_inside);
        }
        for event in [WindowEvent::Resized(PhysicalSize::new(1920, 1080)), WindowEvent::Focused(false), WindowEvent::RedrawRequested, WindowEvent::CloseRequested] {
            assert!(!input.benchmark_event(&event), "lifecycle events still work: {event:?}");
        }
    }

    #[test]
    fn benchmark_ignores_actions_but_keeps_cancellation_chords() {
        let mut input = Input::default();
        assert!(input.benchmark_event(&WindowEvent::ModifiersChanged(ModifiersState::CONTROL.into())));
        input.press(KeyCode::KeyQ);
        input.buttons_held.insert(MouseButtonId::Left);
        input.buttons_pressed.insert(MouseButtonId::Left);
        input.mouse_delta = Vec2::ONE;
        input.raw_delta = Vec2::ONE;
        input.pad_pan = Vec2::ONE;
        input.pad_actions.insert("attack");
        input.wheel = 1.0;
        input.cursor_inside = true;
        assert!(input.modifiers.control_key() && input.pressed(KeyCode::KeyQ), "quit is checked before the frame's input is discarded");
        input.ignore();
        assert!(!input.held(KeyCode::KeyQ) && !input.pressed(KeyCode::KeyQ));
        assert!(input.buttons_held.is_empty() && input.buttons_pressed.is_empty());
        assert_eq!(input.mouse_delta, Vec2::ZERO);
        assert_eq!(input.raw_delta, Vec2::ZERO);
        assert_eq!(input.pad_pan, Vec2::ZERO);
        assert_eq!(input.wheel, 0.0);
        assert!(!input.cursor_inside && !input.pad_action("attack"));
        input.press(KeyCode::KeyQ);
        assert!(input.modifiers.control_key() && input.pressed(KeyCode::KeyQ), "a held modifier still works in a later frame");
        assert!(input.benchmark_event(&WindowEvent::ModifiersChanged(ModifiersState::empty().into())));
        assert!(!input.modifiers.control_key());
    }

    #[test]
    fn loading_cancellation_uses_fresh_edges_and_drops_unfocused_keys() {
        let mut keys = ta_config::Keys::default();
        keys.set("quit", "Ctrl+Q");
        let keys = crate::keys::Bindings::from_config(&keys);
        let quit = |input: &Input| keys.pressed(input, "quit");
        let mut input = Input::default();
        input.press(KeyCode::KeyQ);
        assert!(!quit(&input));
        input.end_frame(); // loading checks and retires edges after every window event
        input.held.remove(&KeyCode::KeyQ); // Q released before Ctrl
        input.benchmark_event(&WindowEvent::ModifiersChanged(ModifiersState::CONTROL.into()));
        assert!(!quit(&input), "a later modifier must not revive an old key press");
        input.end_frame();
        input.press(KeyCode::KeyQ);
        assert!(quit(&input), "a fresh quit key still cancels with Ctrl held");

        assert!(!input.benchmark_event(&WindowEvent::Focused(false)), "focus still reaches the window handler");
        assert!(!input.held(KeyCode::KeyQ) && !input.pressed(KeyCode::KeyQ));
        assert!(input.modifiers.is_empty());
        assert!(!input.benchmark_event(&WindowEvent::Focused(true)));
        input.press(KeyCode::KeyQ);
        assert!(!quit(&input), "Ctrl released outside the window must not stick");
        input.end_frame();
        input.apply_pad(&crate::gamepad::PadFrame::default(), false);
        assert!(input.modifiers.is_empty(), "the saved keyboard modifiers were cleared too");
    }
}
