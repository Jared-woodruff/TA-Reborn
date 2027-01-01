//! The game's keys as the interface names them, and the wait for a new one in the settings' list
//! ([`Capture`]).

use egui::{Event, InputState, Key, Modifiers, PointerButton};
use ta_config::keys::{Action, Chord, Keys};

use crate::i18n::{n, t, tf};

/// What an action does, in the player's language (a numbered one with its number).
pub fn what(&(id, what, _): &Action) -> String {
    match Keys::number(id) {
        Some(number) => tf(what, &[("n", &number)]),
        None => t(what).to_string(),
    }
}

/// What stands for a key where an action has none.
pub const NONE: &str = n("no key");

/// A binding as the interface names it: a key as it is written ("Ctrl+F1"), a mouse button in
/// words ("Alt+Middle button"), and no key as that, for what is said in a sentence.
pub fn shown(binding: &str) -> String {
    shown_by(binding, t)
}

/// [`shown`], its words translated by `t` (English: the tutorial's lines as they were spoken).
pub fn shown_by(binding: &str, t: impl for<'x> Fn(&'x str) -> &'x str) -> String {
    let Some(chord) = Chord::parse(binding) else { return t(NONE).to_string() };
    let written = chord.to_string();
    match button_words(chord.key) {
        Some(words) => format!("{}{}", &written[..written.len() - chord.key.len()], t(words)),
        None => written,
    }
}

/// `key` with `modifiers` held, as this computer's keyboard names them: Ctrl+1 on Windows and
/// Linux, Cmd+1 on a Mac (or ⌘1 where the fonts the keys are shown in have the Mac's symbols), and
/// the names in the player's language (Strg+1). `key` is as it is shown (a word, translated).
pub fn named(ctx: &egui::Context, modifiers: Modifiers, key: &str) -> String {
    let (names, mac) = names(ctx);
    let mut text = names.format(&modifiers, mac);
    if !text.is_empty() {
        text.push_str(names.concat);
    }
    text.push_str(key);
    text
}

/// The names of the keys held with others, as the computer's keyboard has them (on a Mac: true).
fn names(ctx: &egui::Context) -> (egui::ModifierNames<'static>, bool) {
    use crate::theme::{body, mono};
    let mac = ctx.os().is_mac();
    let names = if mac && ctx.fonts_mut(|fonts| [mono(11.5), body(13.0)].iter().all(|font| fonts.has_glyphs(font, "⌘⇧⌥⌃"))) {
        egui::ModifierNames::SYMBOLS
    } else {
        egui::ModifierNames { is_short: false, alt: t("Alt"), ctrl: t("Ctrl"), shift: t("Shift"), mac_cmd: t("Cmd"), mac_alt: t("Option"), concat: "+" }
    };
    (names, mac)
}

/// [`named`], each key of it by itself: "Ctrl", "Shift", "Z". (`key` empty: what is held alone.)
pub fn caps(ctx: &egui::Context, modifiers: Modifiers, key: &str) -> Vec<String> {
    let (names, mac) = names(ctx);
    let alone = [(modifiers.ctrl || modifiers.command, Modifiers::COMMAND), (modifiers.alt, Modifiers::ALT), (modifiers.shift, Modifiers::SHIFT)];
    let held = alone.into_iter().filter(|(held, _)| *held).map(|(_, modifier)| names.format(&modifier, mac));
    held.chain((!key.is_empty()).then(|| key.to_string())).collect()
}

/// `words` in the player's language, each `{action}` in them the key it has ("Its key (Alt+C)").
pub fn fill(words: &str, keys: &Keys) -> String {
    let mut out = t(words).to_string();
    if out.contains('{') {
        for (action, ..) in Keys::actions() {
            let name = format!("{{{action}}}");
            if out.contains(&name) {
                out = out.replace(&name, &shown(keys.get(action)));
            }
        }
    }
    out
}

/// A mouse button in words.
fn button_words(name: &str) -> Option<&'static str> {
    Some(match name {
        "MouseLeft" => n("Left button"),
        "MouseRight" => n("Right button"),
        "MouseMiddle" => n("Middle button"),
        "Mouse4" => n("Mouse 4"),
        "Mouse5" => n("Mouse 5"),
        _ => return None,
    })
}

/// The wait for an action's new key or mouse button. What comes is told as the system tells it:
/// Ctrl, Alt and Shift are keys of their own, pressed before the one they go with, so the wait
/// goes on past them; and egui tells the presses the clipboard answers (Ctrl+C, Ctrl+X, Ctrl+V and
/// a few more) as the copy, the cut or the paste they ask for (a paste with no text to paste not at
/// all), so those are known by the key's coming up.
#[derive(Debug)]
pub struct Capture {
    /// The action that waits.
    pub action: &'static str,
    /// The modifiers held now.
    held: Modifiers,
    /// Those held at the last press the clipboard answered.
    asked: Option<Modifiers>,
    /// Those held just before some were last let go of, and when.
    before: (Modifiers, f64),
}

/// How long after a modifier is let go of a key coming up may still have gone down with it, where
/// its press was not told: as a chord's keys come up together, sooner than a hand presses another.
const MOMENT: f64 = 0.25;

/// What a [`Capture`] came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Caught {
    /// The binding, as the settings keep it ("Ctrl+R", "Mouse4").
    Binding(String),
    /// Escape: the action keeps the key it has.
    Cancelled,
}

impl Capture {
    pub fn new(action: &'static str) -> Capture {
        Capture { action, held: Modifiers::NONE, asked: None, before: (Modifiers::NONE, 0.0) }
    }

    /// The modifiers held, as a binding has them ("Ctrl+Shift"; "" with none).
    pub fn held(&self) -> String {
        let written = chord(self.held, "A").to_string();
        written[..written.len() - 1].trim_end_matches('+').to_string()
    }

    /// Takes the frame's keys, and the text they type, for the wait (nothing else answers them);
    /// what it came to, once something did.
    pub fn poll(&mut self, input: &mut InputState) -> Option<Caught> {
        let mut caught = None;
        let now = input.time;
        input.events.retain(|event| match event {
            Event::ModifiersChanged(modifiers) => {
                self.hold(*modifiers, now);
                true
            }
            Event::Key { key, physical_key, pressed, repeat, modifiers } => {
                if caught.is_none() {
                    let at = place(*key, *physical_key);
                    caught = if *pressed { self.pressed(at, *repeat, *modifiers, now) } else { self.released(*key, at, *modifiers, now) };
                }
                false
            }
            Event::Cut | Event::Copy | Event::Paste(_) => {
                self.asked = Some(self.held);
                false
            }
            Event::Text(_) => false,
            Event::PointerButton { button, pressed: true, modifiers, .. } => match button_name(*button) {
                Some(name) if name != "MouseRight" || Keys::takes_right_button(self.action) => {
                    caught.get_or_insert_with(|| Caught::Binding(chord(*modifiers, name).to_string()));
                    false
                }
                _ => true,
            },
            _ => true,
        });
        caught
    }

    fn hold(&mut self, modifiers: Modifiers, now: f64) {
        if !modifiers.contains(self.held) {
            self.before = (self.lately(now), now);
        }
        self.held = modifiers;
    }

    /// The modifiers held, and those let go of a moment ago.
    fn lately(&self, now: f64) -> Modifiers {
        if now - self.before.1 < MOMENT { self.held | self.before.0 } else { self.held }
    }

    fn pressed(&mut self, at: Option<Key>, repeat: bool, modifiers: Modifiers, now: f64) -> Option<Caught> {
        self.hold(modifiers, now);
        match at? {
            // (Still down from before the wait: the Enter that began it, held a little long.)
            _ if repeat => None,
            Key::Escape => Some(Caught::Cancelled),
            at => key_binding(modifiers, at),
        }
    }

    /// A key come up whose press was not told: the clipboard's, if it is one of those. `key` is
    /// the one it types, which the clipboard goes by. Its modifiers are those held at its press
    /// where that was told; else those held as it comes up, with any let go of a moment before (as
    /// the keys of a chord come up together), or failing that, the last let go of.
    fn released(&mut self, key: Key, at: Option<Key>, modifiers: Modifiers, now: f64) -> Option<Caught> {
        self.hold(modifiers, now);
        let with = [self.asked, Some(self.lately(now)), Some(self.before.0)].into_iter().flatten().find(|&with| the_clipboards(key, with))?;
        key_binding(with, at?)
    }
}

/// Whether the clipboard answers `key` (the one it types) with these modifiers, as egui takes it.
fn the_clipboards(key: Key, with: Modifiers) -> bool {
    match key {
        Key::C | Key::X | Key::V => with.command,
        Key::Insert => with.ctrl || with.shift,
        Key::Delete => with.shift,
        Key::Copy | Key::Cut | Key::Paste => true,
        _ => false,
    }
}

/// A key where it is on the keyboard, as the game reads its keys, by its name on a US one: on AZERTY
/// the key marked A is Q's, and Shift+1 is not "!". None for a key no US keyboard has (the one
/// beside the right Shift on a Brazilian or a Japanese keyboard): the game would not know it.
fn place(key: Key, physical: Option<Key>) -> Option<Key> {
    physical.or(match key {
        // (The numpad's point, told only by what it types: "," in German, Delete without NumLock.)
        Key::Period | Key::Comma | Key::Delete => Some(Key::Period),
        // (The equals sign of a Mac's numpad.)
        Key::Escape | Key::Equals | Key::BrowserBack => Some(key),
        _ => None,
    })
}

/// What the system tells the interface as a key is pressed with its modifiers, each a key of its own
/// before it, or let go of again (scripted input: captures and tests).
pub fn told(chord: Chord, pressed: bool) -> Vec<Event> {
    let Some(at) = Key::from_name(chord.key) else { return Vec::new() };
    const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    let held = [(chord.ctrl, Key::ControlLeft, CTRL), (chord.alt, Key::AltLeft, Modifiers::ALT), (chord.shift, Key::ShiftLeft, Modifiers::SHIFT)];
    let event = |key, modifiers| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
    let mut with = Modifiers::NONE;
    let mut out = Vec::new();
    for (_, key, modifier) in held.into_iter().filter(|held| held.0) {
        with = with | modifier;
        if pressed {
            out.extend([Event::ModifiersChanged(with), event(key, with)]);
        }
    }
    out.push(event(at, with));
    if !pressed && with != Modifiers::NONE {
        out.extend(held.into_iter().filter(|held| held.0).map(|(_, key, _)| event(key, Modifiers::NONE)));
        out.push(Event::ModifiersChanged(Modifiers::NONE));
    }
    out
}

/// A key's binding; none for a key that cannot be one (the modifiers' own).
fn key_binding(modifiers: Modifiers, at: Key) -> Option<Caught> {
    let key = Chord::parse(at.name())?.key;
    Some(Caught::Binding(chord(modifiers, key).to_string()))
}

/// `key` with egui's `modifiers` (on a Mac Command is Ctrl too, as the game takes it).
fn chord(modifiers: Modifiers, key: &'static str) -> Chord {
    Chord { ctrl: modifiers.ctrl || modifiers.command, alt: modifiers.alt, shift: modifiers.shift, key }
}

/// A mouse button as a binding names it. (Not the left one, which works the list itself.)
fn button_name(button: PointerButton) -> Option<&'static str> {
    Some(match button {
        PointerButton::Primary => return None,
        PointerButton::Secondary => "MouseRight",
        PointerButton::Middle => "MouseMiddle",
        PointerButton::Extra1 => "Mouse4",
        PointerButton::Extra2 => "Mouse5",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers }
    }

    /// What a wait for `action` came to over these frames of events, a tenth of a second each, and
    /// what it left of them.
    fn wait_for(action: &'static str, frames: Vec<Vec<Event>>) -> (Option<Caught>, usize) {
        let mut capture = Capture::new(action);
        let mut input = InputState::default();
        let mut left = 0;
        for events in frames {
            input.events = events;
            let caught = capture.poll(&mut input);
            input.time += 0.1;
            left += input.events.iter().filter(|e| !matches!(e, Event::ModifiersChanged(_))).count();
            if caught.is_some() {
                return (caught, left);
            }
        }
        (None, left)
    }

    fn wait(frames: Vec<Vec<Event>>) -> Option<Caught> {
        wait_for("attack", frames).0
    }

    fn bound(binding: &str) -> Option<Caught> {
        Some(Caught::Binding(binding.to_string()))
    }

    const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

    #[test]
    fn descriptions_name_the_keys_there_are() {
        let mut keys = Keys::default();
        let said = |keys: &Keys| fill("Its key ({companion}) opens it; {turn_view} turns the view", keys);
        assert_eq!(said(&keys), "Its key (Alt+C) opens it; Right button turns the view");
        keys.set("companion", "");
        keys.set("turn_view", "Ctrl+Mouse4");
        assert_eq!(said(&keys), "Its key (no key) opens it; Ctrl+Mouse 4 turns the view");
        assert_eq!(fill("No key in it", &keys), "No key in it");
    }

    /// Any chord told as the system tells it is the chord bound.
    #[test]
    fn what_is_pressed_is_what_is_bound() {
        for binding in ["R", "Ctrl+R", "Ctrl+Alt+Shift+F12", "Alt+Left", "Shift+Equals", "Ctrl+Space"] {
            let chord = Chord::parse(binding).unwrap();
            assert_eq!(wait_for("attack", vec![told(chord, true), told(chord, false)]), (bound(binding), 0), "{binding}");
        }
    }

    #[test]
    fn modifiers_wait_for_the_key_they_go_with() {
        let shift = CTRL | Modifiers::SHIFT;
        // As the system sends Ctrl+Shift+R: each modifier a key of its own, frames apart.
        let chord = vec![
            vec![Event::ModifiersChanged(CTRL), key(Key::ControlLeft, true, CTRL)],
            vec![],
            vec![Event::ModifiersChanged(shift), key(Key::ShiftRight, true, shift)],
            vec![key(Key::R, true, shift), Event::Text("R".into()), key(Key::R, false, shift)],
        ];
        assert_eq!(wait_for("attack", chord), (bound("Ctrl+Shift+R"), 0));
        for (name, m) in [(Key::AltLeft, Modifiers::ALT), (Key::ShiftLeft, Modifiers::SHIFT), (Key::ControlRight, CTRL), (Key::SuperLeft, Modifiers::NONE)] {
            assert_eq!(wait(vec![vec![key(name, true, m)], vec![key(name, false, Modifiers::NONE)]]), None, "{name:?} alone is no key");
        }
        // Let go of again, a modifier is no part of what comes after it.
        assert_eq!(wait(vec![vec![key(Key::AltLeft, true, Modifiers::ALT), key(Key::AltLeft, false, Modifiers::NONE)], vec![key(Key::R, true, Modifiers::NONE)]]), bound("R"));
    }

    #[test]
    fn the_modifiers_held_are_told_while_it_waits() {
        let mut capture = Capture::new("attack");
        let mut input = InputState::default();
        assert_eq!(capture.held(), "");
        input.events = vec![key(Key::ControlLeft, true, CTRL), key(Key::AltLeft, true, CTRL | Modifiers::ALT)];
        assert_eq!((capture.poll(&mut input), capture.held().as_str()), (None, "Ctrl+Alt"));
        input.events = vec![key(Key::ControlLeft, false, Modifiers::ALT)];
        assert_eq!((capture.poll(&mut input), capture.held().as_str()), (None, "Alt"));
    }

    /// egui tells the clipboard's presses as the copy, the cut or the paste they ask for (a paste
    /// with nothing to paste not at all), and their keys only as they come up.
    #[test]
    fn the_clipboards_chords_are_known_by_their_keys_coming_up() {
        let ctrl = || vec![Event::ModifiersChanged(CTRL), key(Key::ControlLeft, true, CTRL)];
        for (name, told) in [(Key::C, vec![Event::Copy]), (Key::X, vec![Event::Cut]), (Key::V, vec![Event::Paste("words".into())]), (Key::V, vec![])] {
            let binding = format!("Ctrl+{}", name.name());
            assert_eq!(wait_for("attack", vec![ctrl(), told.clone(), vec![key(name, false, CTRL)]]), (bound(&binding), 0), "{binding}");
            // (Ctrl let go of first.)
            assert_eq!(wait(vec![ctrl(), told, vec![key(Key::ControlLeft, false, Modifiers::NONE)], vec![key(name, false, Modifiers::NONE)]]), bound(&binding), "{binding}");
        }
        let alt = CTRL | Modifiers::ALT;
        assert_eq!(wait(vec![ctrl(), vec![key(Key::AltLeft, true, alt)], vec![Event::Copy], vec![key(Key::C, false, alt)]]), bound("Ctrl+Alt+C"));
        // Windows' older chords for them.
        let shift = || vec![key(Key::ShiftLeft, true, Modifiers::SHIFT)];
        assert_eq!(wait(vec![shift(), vec![Event::Cut], vec![key(Key::Delete, false, Modifiers::SHIFT)]]), bound("Shift+Delete"));
        assert_eq!(wait(vec![shift(), vec![], vec![key(Key::Insert, false, Modifiers::SHIFT)]]), bound("Shift+Insert"));
        assert_eq!(wait(vec![ctrl(), vec![Event::Copy], vec![key(Key::Insert, false, CTRL)]]), bound("Ctrl+Insert"));
        // On Dvorak, C is where I is on a US keyboard.
        assert_eq!(wait(vec![ctrl(), vec![Event::Copy], vec![Event::Key { key: Key::C, physical_key: Some(Key::I), pressed: false, repeat: false, modifiers: CTRL }]]), bound("Ctrl+I"));
        // Another key coming up is none of theirs: the Space or Enter that began the wait.
        assert_eq!(wait(vec![vec![key(Key::Space, false, Modifiers::NONE), key(Key::Enter, false, Modifiers::NONE), key(Key::C, false, Modifiers::NONE)]]), None);
    }

    /// What the clipboard answers is bound with the modifiers held as its key went down: one let go
    /// of before it is no part of it, one let go of before the key comes up is.
    #[test]
    fn a_clipboards_chord_has_the_modifiers_of_its_press() {
        let both = CTRL | Modifiers::SHIFT;
        let held = || vec![key(Key::ControlLeft, true, CTRL), key(Key::ShiftLeft, true, both)];
        let shift_up = || vec![Event::ModifiersChanged(CTRL), key(Key::ShiftLeft, false, CTRL)];
        for (name, told) in [(Key::C, vec![Event::Copy]), (Key::X, vec![Event::Cut]), (Key::V, vec![Event::Paste("words".into())]), (Key::V, vec![])] {
            let up = |modifiers| vec![key(name, false, modifiers)];
            let what = format!("{} told as {told:?}", name.name());
            assert_eq!(wait(vec![held(), shift_up(), vec![], told.clone(), vec![], up(CTRL)]), bound(&format!("Ctrl+{}", name.name())), "{what}");
            assert_eq!(wait(vec![held(), told.clone(), shift_up(), up(CTRL)]), bound(&format!("Ctrl+Shift+{}", name.name())), "{what}");
            // (Every modifier let go of first, and long before the key.)
            let none = || vec![key(Key::ControlLeft, false, Modifiers::NONE)];
            assert_eq!(wait(vec![vec![key(Key::ControlLeft, true, CTRL)], told, none(), vec![], vec![], vec![], up(Modifiers::NONE)]), bound(&format!("Ctrl+{}", name.name())), "{what}");
        }
        // One pressed while the key is still down is no part of it either.
        assert_eq!(wait(vec![vec![key(Key::ControlLeft, true, CTRL)], vec![Event::Copy], vec![key(Key::ShiftLeft, true, both)], vec![key(Key::C, false, both)]]), bound("Ctrl+C"));
    }

    #[test]
    fn mouse_buttons_bind_where_they_can() {
        let press = |button, modifiers| vec![vec![Event::PointerButton { pos: egui::pos2(5.0, 5.0), button, pressed: true, modifiers }]];
        assert_eq!(wait_for("attack", press(PointerButton::Middle, Modifiers::ALT)), (bound("Alt+MouseMiddle"), 0));
        assert_eq!(wait(press(PointerButton::Extra1, Modifiers::NONE)), bound("Mouse4"));
        assert_eq!(wait(press(PointerButton::Extra2, Modifiers::NONE)), bound("Mouse5"));
        // The left button works the list; the right one gives a battle's orders, and only the
        // view's drags and a unit's own keys can share it.
        assert_eq!(wait_for("turn_view", press(PointerButton::Primary, Modifiers::NONE)), (None, 1));
        assert_eq!(wait_for("attack", press(PointerButton::Secondary, Modifiers::NONE)), (None, 1));
        assert_eq!(wait_for("turn_view", press(PointerButton::Secondary, Modifiers::NONE)).0, bound("MouseRight"));
        assert_eq!(wait_for("ride_fire", press(PointerButton::Secondary, Modifiers::NONE)).0, bound("MouseRight"));
    }

    #[test]
    fn escape_cancels_and_a_key_still_down_is_not_pressed_again() {
        assert_eq!(wait(vec![vec![key(Key::Escape, true, Modifiers::NONE)]]), Some(Caught::Cancelled));
        assert_eq!(wait(vec![vec![Event::Key { key: Key::Enter, physical_key: Some(Key::Enter), pressed: true, repeat: true, modifiers: Modifiers::NONE }]]), None);
    }

    /// A key goes by its place on a US keyboard, whatever it types; one that has none there is no
    /// binding, as the game would never hear of it.
    #[test]
    fn a_key_is_known_by_its_place() {
        let typed = |key, physical_key| wait(vec![vec![Event::Key { key, physical_key, pressed: true, repeat: false, modifiers: Modifiers::NONE }]]);
        assert_eq!(typed(Key::A, Some(Key::Q)), bound("Q"), "AZERTY");
        assert_eq!(typed(Key::ArrowLeft, Some(Key::Num4)), bound("4"), "the numpad without NumLock");
        assert_eq!(typed(Key::Plus, Some(Key::Plus)), bound("Equals"), "its plus");
        for point in [Key::Period, Key::Comma, Key::Delete] {
            assert_eq!(typed(point, None), bound("Period"), "its point, typing {point:?}");
        }
        assert_eq!(typed(Key::Slash, None), None, "beside the right Shift on a Brazilian keyboard");
    }

    /// Every key egui can tell of is one a binding can name, the modifiers' apart: what is pressed
    /// is what is kept.
    #[test]
    fn every_key_but_the_modifiers_can_be_bound() {
        for &at in Key::ALL {
            let modifier = matches!(at, Key::ShiftLeft | Key::ShiftRight | Key::ControlLeft | Key::ControlRight | Key::AltLeft | Key::AltRight | Key::SuperLeft | Key::SuperRight);
            assert_eq!(key_binding(Modifiers::NONE, at).is_none(), modifier, "{at:?}");
        }
    }

    #[test]
    fn bindings_are_named_in_words() {
        for (binding, words) in [("Ctrl+F1", "Ctrl+F1"), ("alt+mousemiddle", "Alt+Middle button"), ("Mouse5", "Mouse 5"), ("MouseRight", "Right button"), ("", "no key")] {
            assert_eq!(shown(binding), words);
        }
        let action = |id: &str| what(Keys::actions().find(|a| a.0 == id).unwrap());
        assert_eq!((action("attack").as_str(), action("group_7").as_str()), ("Attack", "Select control group 7 (with Shift: add it)"));
    }
}
