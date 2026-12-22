//! Rebindable game keys: the bindings from `config.toml` (`[keys]`, edited in the settings),
//! parsed into physical keys or mouse buttons and the modifiers held with them.

use std::collections::HashMap;

use ta_config::keys::{Chord, Keys, Place};
use winit::keyboard::{KeyCode, ModifiersState};

use crate::input::{Input, MouseButtonId};

/// The actions of the control groups (selecting one, making one) and of the camera's positions
/// (going to one, saving one), by their place.
pub const GROUPS: [(&str, &str); 10] = [
    ("group_0", "make_group_0"),
    ("group_1", "make_group_1"),
    ("group_2", "make_group_2"),
    ("group_3", "make_group_3"),
    ("group_4", "make_group_4"),
    ("group_5", "make_group_5"),
    ("group_6", "make_group_6"),
    ("group_7", "make_group_7"),
    ("group_8", "make_group_8"),
    ("group_9", "make_group_9"),
];
pub const VIEWS: [(&str, &str); 4] = [("view_1", "store_view_1"), ("view_2", "store_view_2"), ("view_3", "store_view_3"), ("view_4", "store_view_4")];

/// The actions that turn the view by a key: the classic camera, which never turns, has no use for
/// them.
const TURNS: [&str; 2] = ["turn_left", "turn_right"];

/// What a binding is on: a key, or a mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Key(KeyCode),
    Button(MouseButtonId),
}

/// A key or a mouse button, and the modifiers that must be held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub on: Trigger,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// Ctrl as a binding has it: on a Mac, Command is Ctrl too. The settings take it so, and macOS
/// keeps some of Ctrl's own chords for itself (Ctrl and an arrow go to another desktop).
pub fn ctrl(m: ModifiersState) -> bool {
    m.control_key() || cfg!(target_os = "macos") && m.super_key()
}

impl Binding {
    /// "A", "Ctrl+D", "Alt+MouseMiddle": a [`Chord`] as the settings write it.
    pub fn parse(text: &str) -> Option<Binding> {
        Binding::of(Chord::parse(text)?)
    }

    pub fn of(Chord { ctrl, alt, shift, key }: Chord) -> Option<Binding> {
        let on = match key {
            "MouseLeft" => Trigger::Button(MouseButtonId::Left),
            "MouseRight" => Trigger::Button(MouseButtonId::Right),
            "MouseMiddle" => Trigger::Button(MouseButtonId::Middle),
            "Mouse4" => Trigger::Button(MouseButtonId::BACK),
            "Mouse5" => Trigger::Button(MouseButtonId::FORWARD),
            key => Trigger::Key(key_code(key)?),
        };
        Some(Binding { on, ctrl, shift, alt })
    }

    /// Whether it is on `key`, whatever the modifiers.
    pub fn is_on(&self, key: KeyCode) -> bool {
        self.on == Trigger::Key(key)
    }

    /// Whether it is what was pressed with these modifiers. Ctrl and Alt must match exactly (so
    /// "A" is not "Ctrl+A"); Shift only counts when the binding asks for it (Shift queues orders).
    fn exactly(&self, m: ModifiersState) -> bool {
        ctrl(m) == self.ctrl && m.alt_key() == self.alt && (!self.shift || m.shift_key())
    }

    /// Whether the modifiers it asks for are held, whichever others are.
    fn within(&self, m: ModifiersState) -> bool {
        (!self.ctrl || ctrl(m)) && (!self.alt || m.alt_key()) && (!self.shift || m.shift_key())
    }

    /// The modifiers it asks for.
    pub fn modifiers(&self) -> ModifiersState {
        let mut out = ModifiersState::empty();
        out.set(ModifiersState::CONTROL, self.ctrl);
        out.set(ModifiersState::SHIFT, self.shift);
        out.set(ModifiersState::ALT, self.alt);
        out
    }

    /// How many they are.
    fn asks(&self) -> u8 {
        u8::from(self.ctrl) + u8::from(self.alt) + u8::from(self.shift)
    }
}

/// An action's binding among the others.
#[derive(Clone, Debug)]
struct Bound {
    binding: Binding,
    /// Other actions' bindings on the same key that ask for more modifiers: with those held the key
    /// is theirs, where both are listened for (Shift+R is not R too).
    over: Vec<(&'static str, Binding)>,
    /// On a mouse button, the view's drags on it: where one of them may begin as the button goes
    /// down, the action is done at its click, not at its press.
    drags: Vec<(&'static str, Binding)>,
    /// For a battle's action on a key without Ctrl or Alt, which the classic interface's page may
    /// want for a shortcut of TA's: whether it goes before the page's, being the player's choice.
    before_page: Option<bool>,
}

/// Every action's binding.
#[derive(Clone, Debug, Default)]
pub struct Bindings {
    /// The configuration these were parsed from (to notice changes).
    source: Option<Keys>,
    map: HashMap<&'static str, Bound>,
    /// Where the player is this frame: what is not listened for there takes no key from what is.
    pub place: Place,
    /// Keys the classic interface's page takes for TA's own shortcuts this frame: the battle's
    /// actions on them without Ctrl or Alt stand down, but for those the player put there (see
    /// `chose`).
    pub claimed: Vec<KeyCode>,
}

impl Bindings {
    pub fn from_config(keys: &Keys) -> Bindings {
        let parsed: Vec<(&'static str, Binding)> = Keys::actions()
            .filter_map(|&(id, _, default)| {
                let text = keys.get(id);
                if let Some(own) = keys.bindings.get(id).filter(|own| own.trim() != text) {
                    log::warn!("key binding {id} = {own:?} not understood; using {default:?}");
                }
                Some((id, Binding::parse(text)?))
            })
            .collect();
        let map = parsed
            .iter()
            .map(|&(id, binding)| {
                let button = matches!(binding.on, Trigger::Button(_));
                let shares = |&&(other, b): &&(&'static str, Binding)| other != id && b.on == binding.on && Keys::share_a_place(id, other);
                let over = parsed.iter().filter(shares).filter(|(other, b)| b.asks() > binding.asks() && Keys::can_clash(id, other, button)).copied().collect();
                let drags = parsed.iter().filter(shares).filter(|(other, _)| button && !Keys::is_drag(id) && Keys::is_drag(other)).copied().collect();
                let before_page = (Keys::in_battle(id) && !button && !binding.ctrl && !binding.alt).then(|| keys.changed(id));
                (id, Bound { binding, over, drags, before_page })
            })
            .collect();
        Bindings { source: Some(keys.clone()), map, place: Place::default(), claimed: Vec::new() }
    }

    /// Re-parses when the configuration changed.
    pub fn sync(&mut self, keys: &Keys) {
        if self.source.as_ref() != Some(keys) {
            *self = Bindings { place: self.place, ..Bindings::from_config(keys) };
        }
    }

    /// An action's key in words ("F1", "Ctrl+S", "Middle-click"), for hints.
    pub fn text(&self, action: &str) -> String {
        hint(self.config(), action)
    }

    /// [`Bindings::text`], or `otherwise` where the action has no key: the fixed one that does as much.
    pub fn text_or(&self, action: &str, otherwise: &str) -> String {
        if self.has(action) { self.text(action) } else { otherwise.to_string() }
    }

    /// A button's words for the pointer, translated, with its action's key where they have `{key}`:
    /// "Pause ({key})", "SHARE · {key} CLOSES". Where the action has no key, without the brackets
    /// or the part of the line that name it.
    pub fn tip(&self, words: &str, action: &str) -> String {
        let words = ta_ui::i18n::t(words);
        if self.has(action) { words.replace("{key}", &self.text(action)) } else { without_key(words) }
    }

    /// [`Bindings::tip`] for words with other `{name}`s to fill in, as `tf` does.
    pub fn tip_with(&self, words: &str, action: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
        args.iter().fold(self.tip(words, action), |said, (name, value)| said.replace(&format!("{{{name}}}"), &value.to_string()))
    }

    /// `words` (translated already), and an action's key in brackets after them if it has one.
    pub fn with_key(&self, words: &str, action: &str) -> String {
        if self.has(action) { format!("{words} ({})", self.text(action)) } else { words.to_string() }
    }

    /// The configuration these were parsed from (for `fill`).
    pub fn config(&self) -> &Keys {
        static NONE_YET: Keys = Keys { bindings: std::collections::BTreeMap::new() };
        self.source.as_ref().unwrap_or(&NONE_YET)
    }

    fn bound(&self, action: &str) -> Option<&Bound> {
        self.map.get(action).filter(|b| b.before_page != Some(false) || !self.claimed.iter().any(|&key| b.binding.is_on(key)))
    }

    /// Whether the player gave this key, with neither Ctrl nor Alt, to an action of the battle's: it
    /// is that action's then, and no shortcut of the classic interface's page.
    pub fn chose(&self, key: KeyCode) -> bool {
        self.map.values().any(|b| b.before_page == Some(true) && b.binding.is_on(key))
    }

    /// Whether an action was asked for this frame: its key pressed (its mouse button, or that one
    /// clicked where it drags the view as well), with Ctrl and Alt just as it has them.
    pub fn pressed(&self, input: &Input, action: &str) -> bool {
        input.pad_action(action) || self.bound(action).is_some_and(|b| self.struck(b, input).is_some_and(|m| b.binding.exactly(m) && !self.outranked(b, m, &[])))
    }

    /// Whether an action's key was pressed this frame, whichever modifiers were held with it.
    pub fn key_pressed(&self, input: &Input, action: &str) -> bool {
        input.pad_action(action) || self.bound(action).is_some_and(|b| self.struck(b, input).is_some_and(|m| b.binding.within(m) && !self.outranked(b, m, &[])))
    }

    /// Whether Shift was held with the key an action was asked for by: what Shift makes of it (a
    /// group added to the selection, a chat line to our allies). Not where Shift is part of the
    /// binding, and asks for the action itself.
    pub fn shifted(&self, input: &Input, action: &str) -> bool {
        match self.map.get(action).filter(|_| !input.pad_action(action)) {
            Some(b) => !b.binding.shift && self.struck(b, input).unwrap_or(input.modifiers).shift_key(),
            None => input.modifiers.shift_key(),
        }
    }

    /// Whether an action's key is held, with Ctrl and Alt just as it has them.
    pub fn held(&self, input: &Input, action: &str) -> bool {
        self.bound(action).is_some_and(|b| b.down(input) && b.binding.exactly(input.modifiers) && !self.outranked(b, input.modifiers, &[]))
    }

    /// Whether an action's key is held, whichever modifiers are held with it (camera scrolling
    /// keeps going with Shift for speed).
    pub fn key_held(&self, input: &Input, action: &str) -> bool {
        self.key_held_over(input, action, &[])
    }

    /// Whether a key that scrolls the view is held: in a view that does not turn (`turns`), with
    /// what would turn it too (Ctrl and an arrow).
    pub fn scrolls(&self, input: &Input, action: &str, turns: bool) -> bool {
        self.key_held_over(input, action, if turns { &[] } else { &TURNS })
    }

    /// [`Bindings::key_held`], the chords of the actions `idle` on the same key nothing to it.
    fn key_held_over(&self, input: &Input, action: &str, idle: &[&str]) -> bool {
        self.bound(action).is_some_and(|b| b.down(input) && b.binding.within(input.modifiers) && !self.outranked(b, input.modifiers, idle))
    }

    /// Whether one of the view's drags is under way (`turn_view`, `drag_view`): its key held, or its
    /// mouse button once that has gone further than a click's few pixels, so that what it does at a
    /// click never turns the view a little too. (Moving the view, only the right button, whose
    /// clicks give orders, waits for that: the ground goes with the others at once.) A button goes
    /// by the modifiers it went down with, as its click does: those pressed or let go of while it
    /// is held change nothing of it.
    pub fn drags(&self, input: &Input, action: &str) -> bool {
        debug_assert!(Keys::is_drag(action));
        self.bound(action).is_some_and(|b| match b.binding.on {
            Trigger::Key(_) => self.key_held(input, action),
            Trigger::Button(button) => {
                let m = input.down_modifiers(button);
                input.button_held(button) && b.binding.within(m) && !self.outranked(b, m, &[])
                    && (input.dragged(button) || action == "drag_view" && button != MouseButtonId::Right)
            }
        })
    }

    /// Whether a drag of this mouse button, gone down with these modifiers, turns or moves the view:
    /// then it is no click.
    pub fn view_drags_with(&self, button: MouseButtonId, m: ModifiersState) -> bool {
        self.drags_on(button).any(|b| b.within(m))
    }

    /// Whether one of the view's drags is on Ctrl and this mouse button: what Ctrl makes of a drag of
    /// it otherwise (a formation) gives way.
    pub fn view_drags_with_ctrl_and(&self, button: MouseButtonId) -> bool {
        self.drags_on(button).any(|b| b.ctrl)
    }

    fn drags_on(&self, button: MouseButtonId) -> impl Iterator<Item = &Binding> {
        ["turn_view", "drag_view"].into_iter().filter_map(|action| self.map.get(action)).map(|b| &b.binding).filter(move |b| b.on == Trigger::Button(button))
    }

    /// Whether an action has a key at all.
    pub fn has(&self, action: &str) -> bool {
        self.map.contains_key(action)
    }

    /// Whether an action's own binding asks for Alt.
    pub fn asks_for_alt(&self, action: &str) -> bool {
        self.map.get(action).is_some_and(|b| b.binding.alt)
    }

    /// Whether some action listened for here is bound to `key` with exactly these Ctrl and Alt.
    pub fn uses(&self, key: KeyCode, ctrl: bool, alt: bool) -> bool {
        self.map.iter().any(|(&action, b)| b.binding.is_on(key) && b.binding.ctrl == ctrl && b.binding.alt == alt && Keys::listened_for(action, self.place))
    }

    /// Lets no other use of an action's key answer it this frame (the action was done by it).
    pub fn claim(&self, input: &mut Input, action: &str) {
        match self.map.get(action).map(|b| b.binding.on) {
            Some(Trigger::Key(key)) => input.claim_keys(&[key]),
            Some(Trigger::Button(button)) => input.claim_button(button),
            None => {}
        }
    }

    /// The modifiers an action's key went down with, if it did this frame: its key, or its mouse
    /// button (that one's click where a drag of the view may have begun with it).
    fn struck(&self, b: &Bound, input: &Input) -> Option<ModifiersState> {
        match b.binding.on {
            Trigger::Key(key) => input.pressed(key).then(|| input.key_pressed_modifiers(key)),
            Trigger::Button(button) if self.any_here(&b.drags, input.down_modifiers(button), &[]) => input.clicked(button),
            Trigger::Button(button) => input.button_pressed(button).then(|| input.button_pressed_modifiers(button)),
        }
    }

    /// Whether, with these modifiers, another action has an action's key (none of those that are
    /// `idle`).
    fn outranked(&self, b: &Bound, m: ModifiersState, idle: &[&str]) -> bool {
        self.any_here(&b.over, m, idle)
    }

    /// Whether one of these, listened for where the player is and not `idle`, asks for no more than
    /// these modifiers.
    fn any_here(&self, actions: &[(&'static str, Binding)], m: ModifiersState, idle: &[&str]) -> bool {
        actions.iter().any(|(action, b)| b.within(m) && !idle.contains(action) && Keys::listened_for(action, self.place))
    }
}

impl Bound {
    fn down(&self, input: &Input) -> bool {
        match self.binding.on {
            Trigger::Key(key) => input.held(key),
            Trigger::Button(button) => input.button_held(button),
        }
    }
}

/// `words` without what names their `{key}`: the brackets round it, else its part of the line.
fn without_key(words: &str) -> String {
    let Some(at) = words.find("{key}") else { return words.to_string() };
    let brackets = words[..at].rfind(['(', '（']).zip(words[at..].find([')', '）']));
    if let Some((start, length)) = brackets {
        let after = words[at + length..].trim_start_matches([')', '）']);
        return format!("{}{after}", words[..start].trim_end());
    }
    words.split(" · ").filter(|part| !part.contains("{key}")).collect::<Vec<_>>().join(" · ")
}

/// An action's key in words: "Ctrl+F1"; a mouse button as it is used, "Middle-click", "Right-drag"
/// for the drags of the view ("Z and move the mouse" on a key).
pub fn hint(keys: &Keys, action: &str) -> String {
    hint_by(keys, action, ta_ui::i18n::t)
}

fn hint_by(keys: &Keys, action: &str, t: impl for<'x> Fn(&'x str) -> &'x str) -> String {
    use ta_ui::i18n::n;
    let drag = Keys::is_drag(action);
    let used = keys.chord(action).and_then(|chord| {
        let words = match (chord.key, drag) {
            ("MouseLeft", false) => n("Click"),
            ("MouseRight", false) => n("Right-click"),
            ("MouseMiddle", false) => n("Middle-click"),
            ("MouseRight", true) => n("Right-drag"),
            ("MouseMiddle", true) => n("Middle-drag"),
            _ => return None,
        };
        let written = chord.to_string();
        Some(format!("{}{}", &written[..written.len() - chord.key.len()], t(words)))
    });
    used.unwrap_or_else(|| {
        let key = ta_ui::keys::shown_by(keys.get(action), &t);
        if drag && keys.chord(action).is_some() { t(n("{key} and move the mouse")).replace("{key}", &key) } else { key }
    })
}

/// The keys of several actions of a kind in few words: "0-9", "Ctrl+F6-F9", "1-4 / 6-9 / Q" (runs of
/// three and more digits or F keys, then the others as they come).
fn hint_of_all(keys: &Keys, actions: &[&str], t: impl for<'x> Fn(&'x str) -> &'x str) -> String {
    // (What comes before its number, and that.)
    let mut numbered: Vec<(String, u8)> = Vec::new();
    let mut others = Vec::new();
    for action in actions {
        let Some(chord) = keys.chord(action) else { continue };
        let written = chord.to_string();
        let start = written.trim_end_matches(|c: char| c.is_ascii_digit());
        match written[start.len()..].parse() {
            Ok(number) if !chord.is_button() => numbered.push((start.to_string(), number)),
            _ => others.push(hint_by(keys, action, &t)),
        }
    }
    numbered.sort();
    numbered.dedup();
    let mut words = Vec::new();
    for run in numbered.chunk_by(|a, b| a.0 == b.0 && a.1 + 1 == b.1) {
        match run {
            [(start, first), _, .., (_, last)] => words.push(format!("{start}{first}-{}{last}", &start[start.rfind('+').map_or(0, |at| at + 1)..])),
            _ => words.extend(run.iter().map(|(start, number)| format!("{start}{number}"))),
        }
    }
    words.extend(others);
    if words.is_empty() { t(ta_ui::keys::NONE).to_string() } else { words.join(" / ") }
}

/// The actions that `{groups}`, `{make_groups}`, `{views}` and `{store_views}` stand for in a
/// template: the control groups' keys from 1 to 0, the camera's positions'.
fn all_of(name: &str) -> Option<Vec<&'static str>> {
    Some(match name {
        "groups" => GROUPS.iter().map(|group| group.0).collect(),
        "make_groups" => GROUPS.iter().map(|group| group.1).collect(),
        "views" => VIEWS.iter().map(|view| view.0).collect(),
        "store_views" => VIEWS.iter().map(|view| view.1).collect(),
        _ => return None,
    })
}

/// What a template names in braces.
fn named(template: &str) -> impl Iterator<Item = &str> {
    template.split('{').skip(1).filter_map(|rest| rest.split_once('}')).map(|(name, _)| name)
}

/// What `template` names that is no action, list of actions or mouse button of ours: a slip.
#[cfg(test)]
pub fn unknown(template: &str) -> impl Iterator<Item = &str> {
    named(template).filter(|name| !["order_click", "order_drag", "deselect", "look_click"].contains(name) && all_of(name).is_none() && !Keys::actions().any(|action| action.0 == *name))
}

/// Whether what a template names has a key: an action the player took it from has none, nor those
/// that begin without one. (The mouse's words, `{order_click}`, always hold.)
fn has_key(name: &str, keys: &Keys) -> bool {
    match all_of(name) {
        Some(actions) => actions.iter().any(|action| keys.chord(action).is_some()),
        None => keys.chord(name).is_some() || !Keys::actions().any(|action| action.0 == name),
    }
}

/// Whether every action `template` names has a key, so that what it says can be done.
pub fn all_bound(template: &str, keys: &Keys) -> bool {
    named(template).all(|name| has_key(name, keys))
}

/// Whether `template` names no action, or one at least with a key.
pub fn any_bound(template: &str, keys: &Keys) -> bool {
    named(template).next().is_none() || named(template).any(|name| has_key(name, keys))
}

/// Whether the player gave an action `template` names another key than it begins with.
pub fn any_changed(template: &str, keys: &Keys) -> bool {
    named(template).any(|name| keys.changed(name) || all_of(name).is_some_and(|actions| actions.iter().any(|action| keys.changed(action))))
}

/// `template` translated, with every `{action}` replaced by its binding and the mouse buttons
/// by the ones that give orders and clear the selection (`{order_click}`, `{order_drag}`,
/// `{deselect}`) and the one that looks about the minimap (`{look_click}`: the other one); the
/// keys of the control groups and of the camera's positions together as `{groups}`,
/// `{make_groups}`, `{views}` and `{store_views}`: the controls reference's rows, tips and the
/// tutorial's steps.
pub fn fill(template: &str, keys: &Keys, order_button: ta_config::OrderButton) -> String {
    fill_by(ta_ui::i18n::t(template), keys, order_button, ta_ui::i18n::t)
}

/// A line of keys and what they do ("{photo_hide} hides this panel · Esc returns"), translated and
/// filled in, in its parts: without those of actions that have no key.
pub fn parts(template: &str, keys: &Keys) -> Vec<String> {
    let line = ta_ui::i18n::t(template).split(" · ").filter(|part| any_bound(part, keys));
    // (A key of several, missing: "W S DRIVES" is "W DRIVES".)
    let there = |part: &str| part.split(' ').filter(|word| all_bound(word, keys)).collect::<Vec<_>>().join(" ");
    line.map(|part| fill_by(&there(part), keys, ta_config::OrderButton::Right, ta_ui::i18n::t)).collect()
}

/// [`fill`] in English whatever the language: what names the tutorial's spoken lines.
pub fn fill_english(template: &str, keys: &Keys, order_button: ta_config::OrderButton) -> String {
    fn same(text: &str) -> &str {
        text
    }
    fill_by(template, keys, order_button, same)
}

/// What `words` name filled in, the mouse's words by `t`; the keys' names stay.
fn fill_by(words: &str, keys: &Keys, order_button: ta_config::OrderButton, t: impl for<'x> Fn(&'x str) -> &'x str) -> String {
    let left = order_button == ta_config::OrderButton::Left;
    let mut out = String::new();
    let mut rest = words;
    while let Some(start) = rest.find('{') {
        let Some(len) = rest[start..].find('}') else { break };
        out.push_str(&rest[..start]);
        match &rest[start + 1..start + len] {
            "order_click" if left => out.push_str(t("Click")),
            "order_click" => out.push_str(t("Right-click")),
            "order_drag" if left => out.push_str(t("Drag")),
            "order_drag" => out.push_str(t("Right-drag")),
            "deselect" if left => out.push_str(t("Esc / Right-click")),
            "deselect" => out.push_str("Esc"),
            "look_click" if left => out.push_str(t("Right-click")),
            "look_click" => out.push_str(t("Click")),
            name => match all_of(name) {
                Some(actions) => out.push_str(&hint_of_all(keys, &actions, &t)),
                None => out.push_str(&hint_by(keys, name, &t)),
            },
        }
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    out
}

/// The physical key of a letter (TA's GUI shortcuts).
pub fn letter_key(c: char) -> Option<KeyCode> {
    key_code(c.to_ascii_uppercase().encode_utf8(&mut [0; 4]))
}

/// The letter (small) on a physical key of a US keyboard, none on its others: [`letter_key`]'s way back.
pub fn letter_at(code: KeyCode) -> Option<char> {
    ('a'..='z').find(|&c| letter_key(c) == Some(code))
}

/// The physical keys of [`Chord::KEYS`]' names (US layout).
fn key_code(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ];
    const DIGITS: [KeyCode; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    const F_KEYS: [KeyCode; 35] = [
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24, F25, F26, F27, F28, F29, F30, F31, F32, F33, F34, F35,
    ];
    if let &[c] = name.as_bytes() {
        return match c {
            b'A'..=b'Z' => Some(LETTERS[(c - b'A') as usize]),
            b'0'..=b'9' => Some(DIGITS[(c - b'0') as usize]),
            _ => None,
        };
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return F_KEYS.get(n.checked_sub(1)?).copied();
    }
    Some(match name {
        "Space" => Space,
        "Enter" => Enter,
        "Tab" => Tab,
        "Backspace" => Backspace,
        "Escape" => Escape,
        "Period" => Period,
        "Comma" => Comma,
        "Minus" => Minus,
        "Equals" => Equal,
        "Semicolon" => Semicolon,
        "Slash" => Slash,
        "Backslash" => Backslash,
        "IntlBackslash" => IntlBackslash,
        "OpenBracket" => BracketLeft,
        "CloseBracket" => BracketRight,
        "Backtick" => Backquote,
        "Quote" => Quote,
        "Home" => Home,
        "End" => End,
        "Insert" => Insert,
        "Delete" => Delete,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "Up" => ArrowUp,
        "Down" => ArrowDown,
        "Left" => ArrowLeft,
        "Right" => ArrowRight,
        "BrowserBack" => BrowserBack,
        "Copy" => Copy,
        "Cut" => Cut,
        "Paste" => Paste,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ModifiersState as M;

    const PLAIN: Binding = Binding { on: Trigger::Key(KeyCode::KeyA), ctrl: false, shift: false, alt: false };

    fn with(change: &[(&str, &str)]) -> Bindings {
        let mut keys = Keys::default();
        for &(action, binding) in change {
            keys.set(action, binding);
        }
        Bindings::from_config(&keys)
    }

    /// The input of a frame in which `key` went down with these modifiers.
    fn press(modifiers: M, key: KeyCode) -> Input {
        let mut input = Input::default();
        input.script_modifiers(modifiers);
        input.press(key);
        input
    }

    #[test]
    fn bindings_parse_keys_and_modifiers() {
        assert_eq!(Binding::parse("A"), Some(PLAIN));
        assert_eq!(Binding::parse("Ctrl+D"), Some(Binding { on: Trigger::Key(KeyCode::KeyD), ctrl: true, ..PLAIN }));
        assert_eq!(Binding::parse("shift + alt + F7"), Some(Binding { on: Trigger::Key(KeyCode::F7), shift: true, alt: true, ..PLAIN }));
        assert_eq!(Binding::parse("Ctrl++"), Some(Binding { on: Trigger::Key(KeyCode::Equal), ctrl: true, ..PLAIN }));
        // Shift+1 as Options wrote it once (the "!" it types): the 1 key.
        assert_eq!(Binding::parse("Shift+Exclamationmark"), Some(Binding { on: Trigger::Key(KeyCode::Digit1), shift: true, ..PLAIN }));
        assert_eq!(Binding::parse("Alt+Mouse4"), Some(Binding { on: Trigger::Button(MouseButtonId::Other(3)), alt: true, ..PLAIN }));
        for nothing in ["", "Hyper+A", "Blorp", "Ctrl+ControlLeft", "F36"] {
            assert_eq!(Binding::parse(nothing), None, "{nothing}");
        }
    }

    /// Whatever the settings can keep, the game knows: a key it did not was taken for the action's
    /// own one again.
    #[test]
    fn every_key_the_settings_take_is_one_the_game_knows() {
        let mut seen = std::collections::HashSet::new();
        for key in Chord::KEYS {
            let code = key_code(key).unwrap_or_else(|| panic!("{key}"));
            assert!(seen.insert(code), "{key}: {code:?} twice");
            assert_eq!(crate::input::main_key(code), code, "{key}");
        }
        for button in Chord::BUTTONS {
            assert!(matches!(Binding::parse(button), Some(Binding { on: Trigger::Button(_), .. })), "{button}");
        }
        // (As egui tells them: every key of its own but the modifiers.)
        for key in egui::Key::ALL {
            let modifier = format!("{key:?}").starts_with("Shift") || ["Control", "Alt", "Super"].iter().any(|m| format!("{key:?}").starts_with(m));
            assert_eq!(Binding::parse(key.name()).is_some(), !modifier, "{key:?}");
        }
    }

    #[test]
    fn every_default_binding_parses() {
        let b = Bindings::from_config(&Keys::default());
        for &(id, _, default) in Keys::actions() {
            assert_eq!(b.bound(id).is_some(), !default.is_empty(), "{id} = {default}");
        }
        for (i, (go, store)) in GROUPS.iter().enumerate() {
            assert_eq!((b.text(go), b.text(store)), (i.to_string(), format!("Ctrl+{i}")));
        }
        for (i, (go, store)) in VIEWS.iter().enumerate() {
            assert_eq!((b.text(go), b.text(store)), (format!("F{}", i + 6), format!("Ctrl+F{}", i + 6)));
        }
    }

    #[test]
    fn chords_distinguish_ctrl_and_alt_while_shift_keeps_orders_queueable() {
        for (binding, expected) in [("G", [true, true, false, false, false]), ("Ctrl+G", [false, false, true, false, false]), ("Shift+G", [false, true, false, false, false]), ("Alt+G", [false, false, false, true, false])] {
            let keys = with(&[("guard", binding)]);
            let modifiers = [M::empty(), M::SHIFT, M::CONTROL, M::ALT, M::CONTROL | M::ALT];
            assert_eq!(modifiers.map(|m| keys.pressed(&press(m, KeyCode::KeyG), "guard")), expected, "{binding}");
            assert_eq!(modifiers.map(|m| keys.held(&press(m, KeyCode::KeyG), "guard")), expected, "{binding}");
        }
        let keys = with(&[("guard", "G")]);
        let mut input = press(M::empty(), KeyCode::KeyG);
        input.end_frame();
        assert!(keys.held(&input, "guard") && !keys.pressed(&input, "guard"), "a held scroll key is not a repeated command edge");
        input.claim_keys(&[KeyCode::KeyG]);
        assert!(!keys.held(&input, "guard"), "the keyboard pointer reserves both holds and edges");
    }

    /// With modifiers bound like any other key (issue 246), a chord is its own action's alone:
    /// Shift+R does not repair as well.
    #[test]
    fn a_chord_is_not_its_plain_key_too() {
        let keys = with(&[("attack", "Shift+R")]);
        let asked = |m| ["repair", "attack"].map(|action| keys.pressed(&press(m, KeyCode::KeyR), action));
        assert_eq!((asked(M::empty()), asked(M::SHIFT)), ([true, false], [false, true]));
        // (With nothing on Shift+R, Shift queues the repair.)
        assert!(with(&[]).pressed(&press(M::SHIFT, KeyCode::KeyR), "repair"));
        // Ctrl+Shift+S saves the game and selects nothing.
        let keys = with(&[]);
        let asked = |m| ["select_on_screen", "quick_save", "stop"].map(|action| keys.pressed(&press(m, KeyCode::KeyS), action));
        assert_eq!((asked(M::CONTROL), asked(M::CONTROL | M::SHIFT)), ([true, false, false], [false, true, false]));
        // Where the other is not listened for, it takes nothing: a unit's own keys in a battle.
        let keys = with(&[("ride_night", "Shift+R")]);
        assert!(keys.pressed(&press(M::SHIFT, KeyCode::KeyR), "repair"));
    }

    /// Nor from what is listened for in both places: there the key is the chord's only where its
    /// action is.
    #[test]
    fn a_chord_has_its_key_only_where_it_is_listened_for() {
        let mut keys = with(&[("ride_night", "Shift+F1"), ("photo_hide", "Shift+F12"), ("attack", "Shift+Left"), ("stop", "Shift+Space"), ("share", "Shift+J")]);
        let mut asked = |place, key, actions: [&str; 2]| {
            keys.place = place;
            actions.map(|action| keys.key_pressed(&press(M::SHIFT, key), action))
        };
        for (key, actions, its) in [
            (KeyCode::F1, ["help", "ride_night"], Place::Riding),
            (KeyCode::F12, ["screenshot", "photo_hide"], Place::Photo),
            (KeyCode::ArrowLeft, ["scroll_left", "attack"], Place::Battle),
            (KeyCode::Space, ["pause", "stop"], Place::Battle),
            (KeyCode::KeyJ, ["jukebox", "share"], Place::Battle),
        ] {
            for place in [Place::Battle, Place::Riding, Place::Photo, Place::Highlights, Place::Editor, Place::Menu] {
                if Keys::listened_for(actions[0], place) {
                    assert_eq!(asked(place, key, actions)[0], place != its, "{} in {place:?}", actions[0]);
                }
            }
            assert!(asked(its, key, actions)[1], "{} in {its:?}", actions[1]);
        }
        // The same for a key held, and for what TA has on a key nobody took there.
        let held = press(M::SHIFT, KeyCode::ArrowLeft);
        keys.place = Place::Editor;
        assert!(keys.key_held(&held, "scroll_left") && keys.scrolls(&held, "scroll_left", true));
        keys.place = Place::Battle;
        assert!(!keys.key_held(&held, "scroll_left") && !keys.scrolls(&held, "scroll_left", true));
        let keys = with(&[("ride_behind", "Backspace"), ("attack", "Ctrl+T")]);
        assert!(!keys.uses(KeyCode::Backspace, false, false) && keys.uses(KeyCode::KeyT, true, false));
        // New settings change nothing of where the player is.
        let mut keys = with(&[]);
        keys.place = Place::Riding;
        keys.sync(&Keys { bindings: [("attack".to_string(), "G".to_string())].into() });
        assert_eq!((keys.place, keys.text("attack").as_str()), (Place::Riding, "G"));
    }

    /// Control groups: 1 to 0 select them, with Alt or Shift too, and Ctrl makes them.
    #[test]
    fn a_group_is_made_with_ctrl_and_selected_without() {
        let keys = with(&[]);
        let asked = |m| ["group_3", "make_group_3"].map(|action| keys.key_pressed(&press(m, KeyCode::Digit3), action));
        for m in [M::empty(), M::SHIFT, M::ALT] {
            assert_eq!(asked(m), [true, false], "{m:?}");
        }
        assert_eq!((asked(M::CONTROL), asked(M::CONTROL | M::SHIFT)), ([false, true], [false, true]));
    }

    /// Ctrl and an arrow turn the view in place of scrolling it; a view that does not turn is
    /// scrolled.
    #[test]
    fn a_scroll_key_gives_way_to_what_turns_the_view() {
        let keys = with(&[]);
        let held = |m, turns| {
            let input = press(m, KeyCode::ArrowLeft);
            (keys.scrolls(&input, "scroll_left", turns), keys.key_held(&input, "turn_left"))
        };
        assert_eq!((held(M::empty(), true), held(M::SHIFT, true)), ((true, false), (true, false)));
        assert_eq!((held(M::CONTROL, true), held(M::CONTROL | M::SHIFT, true)), ((false, true), (false, true)));
        assert!(held(M::CONTROL, false).0, "the classic view goes on scrolling");
        // (Nothing on Ctrl+Left: the key scrolls, and Ctrl makes of it what it does.)
        assert!(with(&[("turn_left", "Q")]).scrolls(&press(M::CONTROL, KeyCode::ArrowLeft), "scroll_left", true));
    }

    #[test]
    fn on_a_mac_command_is_ctrl() {
        let keys = with(&[]);
        let input = press(M::SUPER, KeyCode::KeyC);
        assert_eq!(keys.pressed(&input, "select_commander"), cfg!(target_os = "macos"));
        assert_eq!(keys.pressed(&input, "capture"), !cfg!(target_os = "macos"));
    }

    /// A button down at `from`, moved to `to` and let go of, a frame each: whether `action` was
    /// asked for at each of them, and dragged the view.
    fn click(keys: &Bindings, action: &str, button: MouseButtonId, from: f32, to: f32) -> [(bool, bool); 3] {
        let mut input = Input::default();
        input.mouse.x = from;
        let mut frames = [(false, false); 3];
        for (i, frame) in frames.iter_mut().enumerate() {
            match i {
                0 => {
                    input.buttons_pressed.insert(button);
                    input.buttons_held.insert(button);
                }
                1 => input.mouse.x = to,
                _ => {
                    input.buttons_held.remove(&button);
                    input.buttons_released.insert(button);
                }
            }
            *frame = (keys.pressed(&input, action), Keys::is_drag(action) && keys.drags(&input, action));
            input.end_frame();
        }
        frames
    }

    #[test]
    fn a_mouse_buttons_click_is_not_the_views_drag() {
        use MouseButtonId::{Middle, Other, Right};
        const NO: (bool, bool) = (false, false);
        let keys = with(&[("attack", "Mouse4")]);
        // The middle button drags the view: a click of it opens the menu as it is let go, a drag none.
        assert_eq!(click(&keys, "radial_menu", Middle, 100.0, 102.0), [NO, NO, (true, false)]);
        assert_eq!(click(&keys, "radial_menu", Middle, 100.0, 140.0), [NO, NO, NO]);
        let drags = |keys: &Bindings, button| keys.view_drags_with(button, M::empty());
        assert!(drags(&keys, Middle) && drags(&keys, Right) && !drags(&keys, Other(3)));
        // A button of its own acts as it goes down.
        assert_eq!(click(&keys, "attack", Other(3), 100.0, 140.0), [(true, false), NO, NO]);
        // The view turns once the button has gone further than a click does; the middle button moves
        // it from the first.
        let dragged = |keys: &Bindings, action: &str, button, to: f32| click(keys, action, button, 100.0, to).map(|f| f.1);
        assert_eq!(dragged(&keys, "turn_view", Right, 103.0), [false, false, false]);
        assert_eq!(dragged(&keys, "turn_view", Right, 140.0), [false, true, false]);
        assert_eq!(dragged(&keys, "drag_view", Middle, 103.0), [true, true, false]);
        // The view's drags moved elsewhere: the middle button's click is had at its press, and the
        // right button's, which gives orders, never moves the view.
        let keys = with(&[("drag_view", "MouseRight"), ("turn_view", "Z")]);
        assert_eq!(click(&keys, "radial_menu", Middle, 100.0, 100.0), [(true, false), NO, NO]);
        assert!(!drags(&keys, Middle) && drags(&keys, Right) && !keys.view_drags_with_ctrl_and(Right));
        assert_eq!(dragged(&keys, "drag_view", Right, 103.0), [false, false, false]);
        assert_eq!(dragged(&keys, "drag_view", Right, 140.0), [false, true, false]);
        // A key held drags it at once, whichever modifiers are held.
        for m in [M::empty(), M::SHIFT, M::CONTROL] {
            let input = press(m, KeyCode::KeyZ);
            assert_eq!(keys.drags(&input, "turn_view"), m != M::CONTROL, "{m:?} (Ctrl+Z selects units)");
        }
        // With modifiers of its own, the button alone drags nothing, and its click is a click.
        let keys = with(&[("turn_view", "Ctrl+MouseRight")]);
        assert!(!drags(&keys, Right) && keys.view_drags_with(Right, M::CONTROL) && keys.view_drags_with_ctrl_and(Right));
        assert_eq!(dragged(&keys, "turn_view", Right, 140.0), [false, false, false]);
    }

    /// A button goes by the modifiers it went down with until it is let go of: what it began, a
    /// click or a drag of the view, is what it ends.
    #[test]
    fn modifiers_after_a_buttons_press_change_nothing_of_it() {
        use MouseButtonId::{Middle, Right};
        // The button down with `first`, then `then` held and the mouse moved, then let go of: what
        // `action` was at the press, under way and at the end.
        let held = |keys: &Bindings, action: &str, button, first, then| {
            let mut input = Input::default();
            input.script_modifiers(first);
            input.buttons_pressed.insert(button);
            input.buttons_held.insert(button);
            let asked = |input: &Input| if Keys::is_drag(action) { keys.drags(input, action) } else { keys.pressed(input, action) };
            let down = asked(&input);
            input.end_frame();
            input.script_modifiers(then);
            input.mouse.x += 40.0;
            let under_way = asked(&input);
            input.end_frame();
            input.buttons_held.remove(&button);
            input.buttons_released.insert(button);
            [down, under_way, asked(&input)]
        };
        let keys = with(&[("turn_view", "Ctrl+MouseRight")]);
        assert_eq!(held(&keys, "turn_view", Right, M::empty(), M::CONTROL), [false; 3], "its release gives an order");
        assert_eq!(held(&keys, "turn_view", Right, M::CONTROL, M::empty()), [false, true, false], "its release gives none");
        // Two drags on a button: the one it began.
        let keys = with(&[("drag_view", "Shift+MouseRight")]);
        for (first, then, turns) in [(M::empty(), M::SHIFT, true), (M::SHIFT, M::empty(), false)] {
            assert_eq!(["turn_view", "drag_view"].map(|action| held(&keys, action, Right, first, then)[1]), [turns, !turns], "{first:?}");
        }
        // Down without the drag's modifiers, the button acts at once, however far it goes then.
        let keys = with(&[("drag_view", "Ctrl+MouseMiddle")]);
        assert_eq!(held(&keys, "radial_menu", Middle, M::empty(), M::CONTROL), [true, false, false]);
        // (Where the view has no drags, so does any button: the mouse looks round from a unit.)
        let mut keys = with(&[("pause", "MouseMiddle")]);
        assert_eq!(held(&keys, "pause", Middle, M::empty(), M::empty()), [false; 3], "a drag of the view");
        keys.place = Place::Riding;
        assert_eq!(held(&keys, "pause", Middle, M::empty(), M::empty()), [true, false, false]);
    }

    /// Shift makes something else of some actions; in a binding of its own it is only the key.
    #[test]
    fn shift_in_a_binding_asks_for_nothing_more() {
        let shifted = |keys: &Bindings, m| {
            let input = press(m, KeyCode::Enter);
            (keys.pressed(&input, "chat"), keys.shifted(&input, "chat"))
        };
        let keys = with(&[]);
        assert_eq!((shifted(&keys, M::empty()), shifted(&keys, M::SHIFT)), ((true, false), (true, true)));
        let keys = with(&[("chat", "Shift+Enter")]);
        assert_eq!((shifted(&keys, M::empty()), shifted(&keys, M::SHIFT)), ((false, false), (true, false)));
        // (A gamepad's bumper is its Shift, whatever the keys are.)
        let mut input = Input::default();
        input.apply_pad(&crate::gamepad::PadFrame { actions: vec!["chat"], shift: true, ..Default::default() }, false);
        assert!(keys.pressed(&input, "chat") && keys.shifted(&input, "chat"));
    }

    /// The classic interface's page has TA's letters before the keys TA Reborn begins with, not
    /// before those the player chose.
    #[test]
    fn a_key_the_player_chose_is_not_the_classic_pages() {
        let mut keys = with(&[("scroll_left", "A"), ("ride_night", "S")]);
        keys.claimed = vec![KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
        assert!(keys.key_held(&press(M::empty(), KeyCode::KeyA), "scroll_left") && keys.chose(KeyCode::KeyA));
        assert!(!keys.pressed(&press(M::empty(), KeyCode::KeyA), "attack"), "the page's");
        assert!(!keys.pressed(&press(M::empty(), KeyCode::KeyD), "dgun") && !keys.chose(KeyCode::KeyD));
        assert!(!keys.chose(KeyCode::KeyS), "a unit's own key is none of the battle's");
        // (From a unit's eyes the page is not there to take any.)
        let held = press(M::empty(), KeyCode::KeyD);
        assert!(keys.key_held(&held, "ride_right") && keys.key_pressed(&press(M::empty(), KeyCode::KeyS), "ride_night"));
    }

    #[test]
    fn live_rebindings_and_classic_page_claims_keep_the_correct_input_owner() {
        let mut config = Keys::default();
        config.bindings.insert("attack".into(), "not a key".into());
        let mut keys = Bindings::from_config(&config);
        let mut input = Input::default();
        input.press(KeyCode::KeyA);
        assert!(keys.pressed(&input, "attack"), "a malformed hand edit falls back to the default");
        config.set("attack", "B");
        keys.sync(&config);
        assert_eq!(keys.config(), &config);
        assert_eq!(keys.text("attack"), "B");
        assert!(!keys.pressed(&input, "attack"));
        input.press(KeyCode::KeyB);
        assert!(keys.pressed(&input, "attack") && keys.held(&input, "attack"));
        assert!(keys.key_pressed(&input, "attack") && keys.key_held(&input, "attack"));
        assert!(keys.uses(KeyCode::KeyB, false, false));
        input.press(KeyCode::KeyS);
        assert!(keys.pressed(&input, "stop"));
        keys.claimed.push(KeyCode::KeyS);
        keys.sync(&config);
        assert!(!keys.pressed(&input, "stop"), "unchanged settings must retain this frame's classic page claim");
        config.set("attack", "Ctrl+B");
        keys.sync(&config);
        keys.claimed.push(KeyCode::KeyB);
        input.modifiers = M::CONTROL;
        input.press(KeyCode::KeyB);
        assert!(keys.uses(KeyCode::KeyB, true, false));
        assert!(keys.pressed(&input, "attack"), "Ctrl and Alt chords remain available over classic build-page letters");
        keys.claim(&mut input, "attack");
        assert!(!keys.pressed(&input, "attack"), "done once, and by nothing else");
        config.set("attack", "");
        keys.sync(&config);
        assert!(!keys.pressed(&press(M::empty(), KeyCode::KeyA), "attack"), "its key taken away, it has none");
        assert_eq!(keys.text("attack"), "no key");
        input.apply_pad(&crate::gamepad::PadFrame { actions: vec!["attack"], ..Default::default() }, false);
        assert!(keys.pressed(&input, "attack") && keys.key_pressed(&input, "attack"), "a gamepad's button has it still");
        assert!(!keys.pressed(&input, "missing") && !keys.held(&input, "missing"));
    }

    #[test]
    fn control_hints_follow_rebindings_and_the_selected_order_button_scheme() {
        let mut keys = Keys::default();
        keys.set("attack", "Ctrl+F7");
        let template = "{attack}: {order_click}; {order_drag}; {deselect}; {look_click}";
        assert_eq!(fill(template, &keys, ta_config::OrderButton::Right), "Ctrl+F7: Right-click; Right-drag; Esc; Click");
        assert_eq!(fill(template, &keys, ta_config::OrderButton::Left), "Ctrl+F7: Click; Drag; Esc / Right-click; Right-click");
        assert_eq!(fill("Unfinished {attack", &keys, ta_config::OrderButton::Right), "Unfinished {attack");
        assert_eq!(letter_key('z'), Some(KeyCode::KeyZ));
        assert_eq!(letter_key('é'), None);
        assert_eq!((letter_at(KeyCode::KeyZ), letter_at(KeyCode::Digit1), letter_at(KeyCode::Escape)), (Some('z'), None, None));
    }

    #[test]
    fn hints_say_how_a_mouse_button_is_used() {
        let mut keys = Keys::default();
        let said = |keys: &Keys| fill("{turn_view}, {drag_view}, {radial_menu}, {ride_fire}, {zoom_in}", keys, ta_config::OrderButton::Right);
        assert_eq!(said(&keys), "Right-drag, Middle-drag, Middle-click, Click, no key");
        for (action, binding) in [("turn_view", "Alt+MouseMiddle"), ("drag_view", "Space"), ("radial_menu", "Mouse5"), ("ride_fire", "Ctrl+MouseRight"), ("zoom_in", "PageUp")] {
            keys.set(action, binding);
        }
        assert_eq!(said(&keys), "Alt+Middle-drag, Space and move the mouse, Mouse 5, Ctrl+Right-click, PageUp");
    }

    #[test]
    fn the_groups_and_the_cameras_positions_are_named_together() {
        let mut keys = Keys::default();
        let said = |keys: &Keys| ["{groups}", "{make_groups}", "{views}", "{store_views}"].map(|name| fill(name, keys, ta_config::OrderButton::Right));
        assert_eq!(said(&keys), ["0-9", "Ctrl+0-9", "F6-F9", "Ctrl+F6-F9"]);
        for (action, binding) in [("group_5", "Q"), ("group_0", ""), ("make_group_2", "Alt+2"), ("view_1", "Mouse4"), ("view_3", "F12")] {
            keys.set(action, binding);
        }
        assert_eq!(said(&keys), ["1-4 / 6-9 / Q", "Alt+2 / Ctrl+0 / Ctrl+1 / Ctrl+3-9", "F7 / F9 / F12 / Mouse 4", "Ctrl+F6-F9"]);
        for (go, _) in VIEWS {
            keys.set(go, "");
        }
        assert_eq!(said(&keys)[2], "no key");
        assert!(!all_bound("{views} go there", &keys) && all_bound("{store_views} save it, {order_click}", &keys));
        assert!(any_changed("{groups}", &keys) && any_changed("{group_5}", &keys) && !any_changed("{store_views}, {group_1}, {order_click}", &keys));
    }

    #[test]
    fn what_has_no_key_is_left_out_of_a_line_of_keys() {
        let mut keys = Keys::default();
        let line = "{ride_forward} {ride_back} DRIVES · {zoom_in} ZOOMS · {photo_hide} hides this · ESC LEAVES";
        assert_eq!(parts(line, &keys), ["W S DRIVES", "H hides this", "ESC LEAVES"]);
        keys.set("ride_back", "");
        keys.set("photo_hide", "Mouse4");
        assert_eq!(parts(line, &keys), ["W DRIVES", "Mouse 4 hides this", "ESC LEAVES"]);
        keys.set("ride_forward", "");
        keys.set("zoom_in", "Z");
        assert_eq!(parts(line, &keys), ["Z ZOOMS", "Mouse 4 hides this", "ESC LEAVES"]);
        assert!(!any_bound("{ride_forward} / {ride_back}", &keys) && any_bound("{ride_forward} / {ride_left}", &keys) && any_bound("Esc", &keys));
        let bindings = Bindings::from_config(&keys);
        assert_eq!((bindings.text_or("ride_back", "Esc"), bindings.text_or("ride_left", "Esc")), ("Esc".to_string(), "A".to_string()));
    }

    #[test]
    fn a_tip_names_no_key_where_there_is_none() {
        let keys = with(&[("pause", ""), ("share", "Mouse4")]);
        let tips = |action| ["Pause ({key})", "Look at it (or press {key}), then go on", "SHARE · {key} CLOSES", "Pause"].map(|words| keys.tip(words, action));
        assert_eq!(tips("share"), ["Pause (Mouse 4)", "Look at it (or press Mouse 4), then go on", "SHARE · Mouse 4 CLOSES", "Pause"]);
        assert_eq!(tips("pause"), ["Pause", "Look at it, then go on", "SHARE", "Pause"]);
        assert_eq!(without_key("一時停止（{key}）"), "一時停止");
        assert_eq!((keys.with_key("Stop", "share"), keys.with_key("Stop", "pause")), ("Stop (Mouse 4)".to_string(), "Stop".to_string()));
        let upgrade = |action| keys.tip_with("Upgrade ({key}): into {name}", action, &[("name", &"a Moho Mine")]);
        assert_eq!((upgrade("share"), upgrade("pause")), ("Upgrade (Mouse 4): into a Moho Mine".to_string(), "Upgrade: into a Moho Mine".to_string()));
    }

    /// In every language the words of a button name its key in brackets, or in a part of the line
    /// of their own: without it they still say what it does.
    #[test]
    fn tips_without_their_key_say_something_in_every_language() {
        let lang = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang");
        let mut read = 0;
        for file in std::fs::read_dir(&lang).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")) {
            let words: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
            for tip in TIPS {
                let said = words.values().filter_map(|v| v.as_table()).chain([&words]).find_map(|table| table.get(*tip)?.as_str()).unwrap_or_else(|| panic!("{}: {tip}", file.display()));
                let said = if said.is_empty() { tip } else { said };
                assert!(said.contains("{key}"), "{}: {said}", file.display());
                let without = without_key(said);
                let count = |of: [char; 2]| without.matches(of).count();
                assert!(!without.trim().is_empty() && !without.contains("{key}") && count(['(', '（']) == count([')', '）']), "{}: {said}: {without}", file.display());
                assert!(![" ,", " ;", " .", "  ", "()"].iter().any(|slip| without.contains(slip)), "{}: {said}: {without}", file.display());
                read += 1;
            }
        }
        assert!(read >= 14 * TIPS.len());
    }

    /// The words given to [`Bindings::tip`] and [`Bindings::tip_with`].
    const TIPS: &[&str] = &[
        "Pause ({key})",
        "What happened in this battle, and where ({key})",
        "The map and intel on a second display, or over the battle with one ({key})",
        "Click to select the Commander and look at it (or press {key})",
        "Click for the next fire order ({key})",
        "Click for the next move order ({key})",
        "Select the next factory with nothing to build ({key})",
        "Select the next idle constructor ({key})",
        "Every player at a glance (or hold {key})",
        "WITH YOUR ALLIES · {key} CLOSES",
        "On: click to turn off ({key})",
        "Off: click to turn on ({key})",
        "Some on, some off: click to turn them all off ({key})",
        "Some on, some off: click to turn them all on ({key})",
        "Cloaked ({key}): click to show yourself. Cloaking costs {cost} energy/s ({moving} while moving)",
        "Visible ({key}): click to cloak, for {cost} energy/s ({moving} while moving)",
        "Self-destruct: blow up the selection after a five-second countdown ({key}); again to cancel",
        "Upgrade ({key}): into {name}",
        "{name} ({key}): its other weapons in use. Click for its own again",
        "{name} ({key}): click to switch its weapons over",
        "{duty} duty ({key})",
        "Duties ({key}): the selected constructors are on different duties",
        "Duty ({key}): send the constructors to work by themselves: the economy, repairs, reclaiming or defence. Any order you give takes them off duty.",
        "Heights shown ({key} toggles them)",
        "Modern 3D camera ({key}: classic top-down)",
        "Classic top-down camera ({key}: modern 3D)",
        "Camera position {n} saved ({key} recalls it)",
    ];
}
