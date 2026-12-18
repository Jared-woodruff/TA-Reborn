//! The game's keys: every action a key or a mouse button can be given, what each has to begin
//! with, what the player changed, and how a binding is written ("Ctrl+R", "MouseMiddle").

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// An action: its id, what it does (`{n}` in it is the number its id ends with: see
/// [`Keys::number`]), and its binding to begin with ("": none).
pub type Action = (&'static str, &'static str, &'static str);

/// Actions of a kind, which the settings list under a title of their own.
pub struct Group {
    pub title: &'static str,
    pub actions: &'static [Action],
}

/// Rebindable game keys: action id -> binding ("A", "Ctrl+D", "MouseMiddle", "" for none; see
/// [`Chord`]). Only changed actions are stored; the rest use [`Keys::GROUPS`]' defaults.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Keys {
    pub bindings: BTreeMap<String, String>,
}

impl Keys {
    /// Every rebindable action, by kind.
    pub const GROUPS: &'static [Group] = &[
        Group {
            title: "ORDERS",
            actions: &[
                // TA's own orders on TA's own keys (its GUI files' quick keys); TA Reborn's additions
                // on Alt and the letter they would have taken.
                ("attack", "Attack", "A"),
                ("move", "Move", "M"),
                ("fight", "Fight (attack-move)", "Alt+F"),
                ("patrol", "Patrol", "P"),
                ("guard", "Guard", "G"),
                ("stop", "Stop", "S"),
                ("dgun", "D-gun / launch", "D"),
                ("capture", "Capture", "C"),
                ("repair", "Repair", "R"),
                ("load", "Load", "L"),
                ("unload", "Unload", "U"),
                ("resurrect", "Resurrect", "Alt+R"),
                ("reclaim", "Reclaim", "E"),
                ("area_mex", "Extractors on every metal spot in an area", "Alt+X"),
                ("fire_orders", "Fire orders: hold fire, return fire, fire at will", "F"),
                ("move_orders", "Move orders: hold position, maneuver, roam", "V"),
                ("on_off", "On / off", "X"),
                ("duty", "Duty: the constructors work by themselves (economy, repair, reclaim, defence, then none)", "Alt+D"),
                ("cloak", "Cloak / decloak", "K"),
                ("upgrade", "Upgrade in place (with Shift: queued after the upgrade under way)", "Alt+U"),
                ("weapon_toggle", "Weapon toggle: switch to the other weapons and back", "Alt+T"),
                ("remote_view", "View from afar (remote viewing)", "Alt+V"),
                ("teleport", "Teleport", "Alt+P"),
                ("self_destruct", "Self-destruct", "Ctrl+D"),
                ("radial_menu", "Radial menu of the unit under the pointer", "MouseMiddle"),
            ],
        },
        Group {
            title: "SELECTING",
            actions: &[
                ("select_all", "Select everything", "Ctrl+A"),
                ("select_commander", "Select the Commander", "Ctrl+C"),
                ("select_type", "Every unit of the selected types", "Ctrl+Z"),
                ("select_on_screen", "Every unit on the screen", "Ctrl+S"),
                // TA's selections by category: the units whose category says CTRL_B, CTRL_F...
                ("select_builders", "Every constructor (not the Commander)", "Ctrl+B"),
                ("select_factories", "Every factory", "Ctrl+F"),
                ("select_mines", "Every mine", "Ctrl+M"),
                ("select_armed_aircraft", "Every aircraft with weapons", "Ctrl+P"),
                ("select_radar", "Every radar, jammer and sonar", "Ctrl+R"),
                ("select_aircraft", "Every aircraft", "Ctrl+V"),
                ("select_armed", "Every armed unit that moves (not the Commander)", "Ctrl+W"),
                ("idle_builder", "Next idle constructor", "Period"),
                ("idle_factory", "Next idle factory", "Comma"),
            ],
        },
        Group {
            title: "CONTROL GROUPS",
            actions: &[
                ("group_1", "Select control group {n} (with Shift: add it)", "1"),
                ("group_2", "Select control group {n} (with Shift: add it)", "2"),
                ("group_3", "Select control group {n} (with Shift: add it)", "3"),
                ("group_4", "Select control group {n} (with Shift: add it)", "4"),
                ("group_5", "Select control group {n} (with Shift: add it)", "5"),
                ("group_6", "Select control group {n} (with Shift: add it)", "6"),
                ("group_7", "Select control group {n} (with Shift: add it)", "7"),
                ("group_8", "Select control group {n} (with Shift: add it)", "8"),
                ("group_9", "Select control group {n} (with Shift: add it)", "9"),
                ("group_0", "Select control group {n} (with Shift: add it)", "0"),
                ("make_group_1", "Make the selection control group {n}", "Ctrl+1"),
                ("make_group_2", "Make the selection control group {n}", "Ctrl+2"),
                ("make_group_3", "Make the selection control group {n}", "Ctrl+3"),
                ("make_group_4", "Make the selection control group {n}", "Ctrl+4"),
                ("make_group_5", "Make the selection control group {n}", "Ctrl+5"),
                ("make_group_6", "Make the selection control group {n}", "Ctrl+6"),
                ("make_group_7", "Make the selection control group {n}", "Ctrl+7"),
                ("make_group_8", "Make the selection control group {n}", "Ctrl+8"),
                ("make_group_9", "Make the selection control group {n}", "Ctrl+9"),
                ("make_group_0", "Make the selection control group {n}", "Ctrl+0"),
            ],
        },
        Group {
            title: "CAMERA",
            actions: &[
                ("turn_view", "Turn the view: hold it and move the mouse", "MouseRight"),
                ("drag_view", "Move the view: hold it and move the mouse", "MouseMiddle"),
                ("turn_left", "Turn the view to the left", "Ctrl+Left"),
                ("turn_right", "Turn the view to the right", "Ctrl+Right"),
                ("tilt_up", "Tilt the camera up", "PageUp"),
                ("tilt_down", "Tilt the camera down", "PageDown"),
                ("scroll_up", "Scroll up (Ctrl: tilt)", "Up"),
                ("scroll_down", "Scroll down (Ctrl: tilt)", "Down"),
                ("scroll_left", "Scroll left (Ctrl: orbit)", "Left"),
                ("scroll_right", "Scroll right (Ctrl: orbit)", "Right"),
                ("zoom_in", "Zoom in (the mouse wheel does too)", ""),
                ("zoom_out", "Zoom out (the mouse wheel does too)", ""),
                ("reset_view", "Reset the view", "Home"),
                ("camera_style", "Modern / classic camera", "F5"),
                ("follow", "Follow the selected unit", "T"),
                ("next_unit", "Look at the next of your units off the screen (of the selection, if any)", "N"),
                // TA's function keys: F1 information, F2 the menu, F3 the last report; TA Reborn's
                // map overlays on Alt and the key they would have taken.
                ("last_alert", "Look at the last attack", "F3"),
                ("view_1", "Go to camera position {n}", "F6"),
                ("view_2", "Go to camera position {n}", "F7"),
                ("view_3", "Go to camera position {n}", "F8"),
                ("view_4", "Go to camera position {n}", "F9"),
                ("store_view_1", "Save camera position {n}", "Ctrl+F6"),
                ("store_view_2", "Save camera position {n}", "Ctrl+F7"),
                ("store_view_3", "Save camera position {n}", "Ctrl+F8"),
                ("store_view_4", "Save camera position {n}", "Ctrl+F9"),
            ],
        },
        Group {
            title: "RIDING IN A UNIT",
            actions: &[
                ("perspective", "Perspective: into the selected unit (Escape leaves)", "Q"),
                ("ride_control", "Take control of the unit, or let it go", "E"),
                ("ride_forward", "Drive ahead", "W"),
                ("ride_back", "Drive back", "S"),
                ("ride_left", "Drive to the left", "A"),
                ("ride_right", "Drive to the right", "D"),
                ("ride_fire", "Fire its weapons", "MouseLeft"),
                ("ride_alt_fire", "Fire its other weapon (a Commander's D-gun, a destroyer's depth charges)", "MouseRight"),
                ("ride_zoom_in", "Sight: zoom in (the mouse wheel does too)", "Z"),
                ("ride_zoom_out", "Sight: zoom out (the mouse wheel does too)", "Shift+Z"),
                ("ride_behind", "View from behind the unit, or from inside", "V"),
                ("ride_night", "Night sight", "N"),
            ],
        },
        Group {
            title: "GAME",
            actions: &[
                ("pause", "Pause", "Space"),
                ("faster", "Faster", "Equals"),
                ("slower", "Slower", "Minus"),
                ("chat", "Chat (with Shift: to allies)", "Enter"),
                ("players", "Players panel (hold)", "Tab"),
                ("share", "Share resources and units with an ally", "H"),
                ("health_bars", "Health bars: damaged units, every damaged unit, the selection", "Backtick"),
                ("range_overlays", "Ranges: all, radar, sonar and jammers only, none", "Alt+O"),
                ("overlay_path", "Map: where the selected units can go", "Alt+F2"),
                ("overlay_height", "Map: heights", "Alt+F3"),
                ("overlay_metal", "Map: metal", "F4"),
                ("overlay_sight", "Map: sight and radar", "Alt+L"),
                ("jukebox", "Jukebox: the music, your own too", "J"),
                ("clear_messages", "Clear the messages and the chat", "Delete"),
                ("event_history", "Battle event history", "Alt+H"),
                ("companion", "Companion screen: the map and intel on a second display (over the battle with one)", "Alt+C"),
                ("keyboard_pointer", "Toggle keyboard pointer controls", "Alt+K"),
                ("quick_save", "Quick save (single player)", "Ctrl+Shift+S"),
                ("cheats", "Cheats (single player)", "Ctrl+Alt+C"),
                ("help", "Information on the selected unit (with none, the controls reference)", "F1"),
                ("game_menu", "Menu: save, options, statistics", "F2"),
                ("screenshot", "Screenshot", "F12"),
                ("photo_mode", "Photo mode", "F11"),
                ("photo_hide", "Photo mode: hide its panel", "H"),
                ("quit", "Quit", "F10"),
            ],
        },
    ];

    /// Every rebindable action.
    pub fn actions() -> impl Iterator<Item = &'static Action> {
        Self::GROUPS.iter().flat_map(|group| group.actions)
    }

    /// The binding an action begins with ("" for none, and for no action of ours).
    pub fn default_of(action: &str) -> &'static str {
        Self::actions().find(|a| a.0 == action).map_or("", |a| a.2)
    }

    /// The number an action's id ends with ("group_3": 3), which its description has as `{n}`.
    pub fn number(action: &str) -> Option<u32> {
        action.rsplit_once('_').and_then(|(_, n)| n.parse().ok())
    }

    /// An action's binding: the player's, else the one it begins with; "" where the player took
    /// its key away. What is no binding at all counts for nothing: a hand edit gone wrong, or the
    /// "Ctrl+ControlLeft" the settings kept, up to 1.1.4, of a chord pressed with Ctrl.
    pub fn get(&self, action: &str) -> &str {
        match self.bindings.get(action).map(|own| own.trim()) {
            Some(own) if own.is_empty() || Chord::parse(own).is_some() => own,
            _ => Self::default_of(action),
        }
    }

    /// An action's binding in its parts (`None`: no key).
    pub fn chord(&self, action: &str) -> Option<Chord> {
        Chord::parse(self.get(action))
    }

    /// Binds an action ("" takes its key away); binding what it begins with again forgets the
    /// change.
    pub fn set(&mut self, action: &str, binding: &str) {
        if Chord::parse(binding) == Chord::parse(Self::default_of(action)) {
            self.bindings.remove(action);
        } else {
            self.bindings.insert(action.to_string(), binding.trim().to_string());
        }
    }

    /// Whether the player gave an action another key than it begins with (or none).
    pub fn changed(&self, action: &str) -> bool {
        self.chord(action) != Chord::parse(Self::default_of(action))
    }

    /// Whether an action is a drag: its key or button held while the mouse moves the view. The
    /// others are done at a press, or, on a mouse button that drags the view, at its click.
    pub fn is_drag(action: &str) -> bool {
        matches!(action, "turn_view" | "drag_view")
    }

    /// Whether an action can be on the right button. In a battle its clicks give orders (or clear
    /// the selection), so only the view's drags share it; from a unit's eyes it is free.
    pub fn takes_right_button(action: &str) -> bool {
        Self::is_drag(action) || places(action) == RIDING
    }

    /// Whether the keys of two actions are listened for in the same place. Where they are not, one
    /// key does for both.
    pub fn share_a_place(action: &str, other: &str) -> bool {
        places(action) & places(other) != 0
    }

    /// Whether an action's key is listened for in a place.
    pub fn listened_for(action: &str, place: Place) -> bool {
        places(action) & place as u8 != 0
    }

    /// Whether an action's key is listened for in a battle (not only from a unit's eyes, or in photo
    /// mode).
    pub fn in_battle(action: &str) -> bool {
        Self::listened_for(action, Place::Battle)
    }

    /// Whether two actions can get in each other's way on the same key, or with `button` the same
    /// mouse button: where both are listened for, but not a button's click and its drag.
    pub fn can_clash(action: &str, other: &str, button: bool) -> bool {
        action != other && Self::share_a_place(action, other) && !(button && Self::is_drag(action) != Self::is_drag(other))
    }

    /// Whether an action of a battle is on `chord`.
    pub fn taken(&self, chord: &Chord) -> bool {
        Self::actions().any(|action| Self::in_battle(action.0) && self.chord(action.0).as_ref() == Some(chord))
    }

    /// The actions that share a key with others where both are listened for, each with those
    /// others.
    pub fn conflicts(&self) -> BTreeMap<&'static str, Vec<&'static Action>> {
        let mut by_chord: BTreeMap<String, (Chord, Vec<&'static Action>)> = BTreeMap::new();
        for action in Self::actions() {
            if let Some(chord) = self.chord(action.0) {
                by_chord.entry(chord.to_string()).or_insert_with(|| (chord, Vec::new())).1.push(action);
            }
        }
        let mut out: BTreeMap<&'static str, Vec<&'static Action>> = BTreeMap::new();
        for (chord, actions) in by_chord.values().filter(|(_, actions)| actions.len() > 1) {
            for action in actions {
                let others: Vec<&'static Action> = actions.iter().copied().filter(|other| Self::can_clash(action.0, other.0, chord.is_button())).collect();
                if !others.is_empty() {
                    out.insert(action.0, others);
                }
            }
        }
        out
    }
}

/// Where the player is as a key is pressed: what it does there, only the actions listened for there
/// say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// A battle, seen from above.
    #[default]
    Battle = 1,
    /// A unit's eyes.
    Riding = 2,
    /// Photo mode.
    Photo = 4,
    /// A battle's highlights, shown one after another.
    Highlights = 8,
    /// The map editor.
    Editor = 16,
    /// The menu, and what else is no battle: the intro, a battle loading.
    Menu = 32,
}

const BATTLE: u8 = Place::Battle as u8;
const RIDING: u8 = Place::Riding as u8;
const PHOTO: u8 = Place::Photo as u8;
const HIGHLIGHTS: u8 = Place::Highlights as u8;
const EDITOR: u8 = Place::Editor as u8;
const MENU: u8 = Place::Menu as u8;

/// Where an action's key is listened for. (What is listened for in the highlights, the editor or the
/// menu is in a battle as well: those three never make two actions clash.)
fn places(action: &str) -> u8 {
    const CAMERA: &[&str] = &["turn_", "drag_view", "tilt_", "scroll_", "zoom_", "reset_view", "camera_style", "view_", "store_view_"];
    const ANY_BATTLE: u8 = BATTLE | RIDING | PHOTO | HIGHLIGHTS;
    match action {
        "photo_hide" => PHOTO,
        "photo_mode" => BATTLE | PHOTO | HIGHLIGHTS,
        "pause" => BATTLE | RIDING | HIGHLIGHTS,
        "faster" | "slower" | "perspective" => BATTLE | RIDING,
        "health_bars" | "range_overlays" | "quick_save" => ANY_BATTLE,
        "jukebox" | "companion" | "help" => ANY_BATTLE | MENU,
        "screenshot" | "quit" => ANY_BATTLE | MENU | EDITOR,
        _ if action.starts_with("ride_") => RIDING,
        _ if CAMERA.iter().any(|start| action.starts_with(start)) => BATTLE | PHOTO | EDITOR,
        _ => BATTLE,
    }
}

/// A binding in its parts: the modifiers held with it, and its key or mouse button by name. It is
/// written "Ctrl+Alt+Shift+Key", as it is read whatever the order and the capitals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// One of [`Chord::KEYS`] or [`Chord::BUTTONS`].
    pub key: &'static str,
}

impl Chord {
    /// The keys, by egui's names for them and where they are on a US keyboard. The modifiers are
    /// none of them: they go with a key.
    pub const KEYS: &'static [&'static str] = &[
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
        "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15", "F16", "F17", "F18",
        "F19", "F20", "F21", "F22", "F23", "F24", "F25", "F26", "F27", "F28", "F29", "F30", "F31", "F32", "F33", "F34", "F35",
        "Up", "Down", "Left", "Right", "Escape", "Tab", "Backspace", "Enter", "Space", "Insert", "Delete", "Home", "End", "PageUp", "PageDown",
        "Comma", "Minus", "Period", "Equals", "Semicolon", "Backslash", "Slash", "OpenBracket", "CloseBracket", "Backtick", "Quote",
        "IntlBackslash", "BrowserBack", "Copy", "Cut", "Paste",
    ];

    /// The mouse's buttons: "Mouse4" and "Mouse5" the two at its side (back, forward).
    pub const BUTTONS: &'static [&'static str] = &["MouseLeft", "MouseRight", "MouseMiddle", "Mouse4", "Mouse5"];

    /// Other names of those keys: the numpad's plus, and what some type with Shift, as the settings
    /// wrote them once.
    const ALSO: &'static [(&'static str, &'static str)] = &[
        ("Plus", "Equals"),
        ("Colon", "Semicolon"),
        ("Questionmark", "Slash"),
        ("Exclamationmark", "1"),
        ("Pipe", "Backslash"),
        ("OpenCurlyBracket", "OpenBracket"),
        ("CloseCurlyBracket", "CloseBracket"),
    ];

    /// "A", "Ctrl+D", "Shift+Enter", "Alt+MouseMiddle"; `None` for anything else ("" too).
    pub fn parse(text: &str) -> Option<Chord> {
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        // "Plus" names the key; a trailing "+" (as in "Ctrl++") does too.
        if parts.len() >= 2 && parts[parts.len() - 1].is_empty() {
            parts.pop();
            *parts.last_mut()? = "Plus";
        }
        let (name, modifiers) = parts.split_last()?;
        for modifier in modifiers {
            match modifier.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                _ => return None,
            }
        }
        let name = Self::ALSO.iter().find(|(also, _)| also.eq_ignore_ascii_case(name)).map_or(*name, |&(_, key)| key);
        let key = Self::KEYS.iter().chain(Self::BUTTONS).find(|key| key.eq_ignore_ascii_case(name))?;
        Some(Chord { ctrl, alt, shift, key })
    }

    /// Whether it is a mouse button, not a key.
    pub fn is_button(&self) -> bool {
        Self::BUTTONS.contains(&self.key)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if held {
                f.write_str(name)?;
            }
        }
        f.write_str(self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_bindings_of_their_own() {
        let keys = Keys::default();
        let mut seen = std::collections::BTreeSet::new();
        for &(id, what, default) in Keys::actions() {
            assert!(seen.insert(id), "{id} twice");
            assert_eq!(Chord::parse(default).map(|c| c.to_string()).unwrap_or_default(), default, "{id}");
            assert_eq!(keys.get(id), default);
            assert!(!keys.changed(id));
            // A numbered action's words have a place for its number, and no others do.
            assert_eq!(what.contains("{n}"), Keys::number(id).is_some(), "{id}: {what}");
            assert!(Keys::takes_right_button(id) || !default.ends_with("MouseRight"), "{id}");
        }
        assert!(keys.conflicts().is_empty(), "no two share a key where both are listened for");
        assert_eq!((keys.get("no_such_action"), keys.chord("zoom_in")), ("", None));
    }

    #[test]
    fn chords_are_read_whatever_their_order_and_written_one_way() {
        let chord = |text| Chord::parse(text).map(|c| c.to_string());
        for (text, written) in [
            ("a", Some("A")),
            ("shift + control+F7", Some("Ctrl+Shift+F7")),
            ("Shift+Alt+Ctrl+mousemiddle", Some("Ctrl+Alt+Shift+MouseMiddle")),
            ("Ctrl++", Some("Ctrl+Equals")),
            ("Plus", Some("Equals")),
            // (Shift+1 as the settings wrote it once: the "!" it types.)
            ("Shift+Exclamationmark", Some("Shift+1")),
            ("F35", Some("F35")),
            ("", None),
            ("Ctrl+", Some("Equals")),
            ("Hyper+A", None),
            ("Blorp", None),
            ("F36", None),
            ("Mouse6", None),
        ] {
            assert_eq!(chord(text).as_deref(), written, "{text}");
        }
        // The modifiers are keys too, as the system has them: none is a binding.
        for name in ["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "SuperLeft", "SuperRight"] {
            assert_eq!((Chord::parse(name), Chord::parse(&format!("Ctrl+{name}"))), (None, None), "{name}");
        }
    }

    /// A chord pressed with Ctrl was kept as "Ctrl+ControlLeft" (issue 246): those settings have
    /// the action's own key again, shown as the game takes it.
    #[test]
    fn what_is_no_binding_counts_for_nothing() {
        let mut keys = Keys::default();
        for broken in ["Ctrl+ControlLeft", "Shift+ShiftRight", "SuperLeft", "not a key"] {
            keys.bindings.insert("reclaim".into(), broken.into());
            assert_eq!((keys.get("reclaim"), keys.changed("reclaim")), ("E", false), "{broken}");
        }
        assert!(keys.conflicts().is_empty());
    }

    #[test]
    fn a_key_can_be_changed_taken_away_and_given_back() {
        let mut keys = Keys::default();
        keys.set("attack", "Ctrl+R");
        assert_eq!((keys.get("attack"), keys.changed("attack")), ("Ctrl+R", true));
        keys.set("attack", "");
        assert_eq!((keys.get("attack"), keys.chord("attack"), keys.changed("attack")), ("", None, true), "no key at all");
        keys.set("attack", "A");
        assert!(keys.bindings.is_empty(), "its own key again: no change to keep");
        // (The numpad's plus is the key `faster` has.)
        keys.set("faster", "Plus");
        assert!(keys.bindings.is_empty());
        keys.set("zoom_in", "");
        assert!(keys.bindings.is_empty(), "it has none to begin with");
    }

    #[test]
    fn keys_clash_only_where_both_are_listened_for() {
        let mut keys = Keys::default();
        let others = |keys: &Keys, action: &str| keys.conflicts().get(action).map(|c| c.iter().map(|a| a.0).collect::<Vec<_>>()).unwrap_or_default();
        // (Riding, E, W, A, S and D are the unit's; the battle's orders on them are not listened for.)
        assert!(others(&keys, "reclaim").is_empty() && others(&keys, "ride_control").is_empty());
        keys.set("ride_night", "space");
        assert_eq!(others(&keys, "ride_night"), ["pause"], "but the pause key is");
        keys.set("attack", "Shift+Ctrl+S");
        assert_eq!((others(&keys, "attack"), others(&keys, "quick_save")), (vec!["quick_save"], vec!["attack"]));
        // A button's click and its drag are told apart; two drags are not.
        keys.set("attack", "MouseMiddle");
        assert_eq!(others(&keys, "attack"), ["radial_menu"]);
        keys.set("turn_view", "MouseMiddle");
        assert_eq!(others(&keys, "turn_view"), ["drag_view"]);
        // (A key held to turn the view is pressed as well.)
        keys.set("turn_view", "G");
        assert_eq!(others(&keys, "turn_view"), ["guard"]);
    }

    /// What says where a key is listened for names actions there are.
    #[test]
    fn places_know_their_actions() {
        let at = |place: u8| Keys::actions().filter(|a| places(a.0) & place != 0).map(|a| a.0).collect::<Vec<_>>();
        for id in ["photo_hide", "photo_mode", "turn_view", "turn_left", "drag_view", "zoom_in", "view_1", "store_view_4", "screenshot", "quit"] {
            assert!(at(PHOTO).contains(&id), "{id}");
        }
        assert!(!at(PHOTO).contains(&"share") && !at(PHOTO).contains(&"follow"));
        assert!(at(RIDING).contains(&"pause") && at(RIDING).contains(&"ride_fire") && !at(RIDING).contains(&"turn_view"));
        assert!(at(EDITOR).contains(&"turn_view") && at(EDITOR).contains(&"quit") && !at(EDITOR).contains(&"attack") && !at(EDITOR).contains(&"pause"));
        assert!(at(HIGHLIGHTS).contains(&"pause") && at(MENU).contains(&"jukebox") && !at(MENU).contains(&"pause"));
        for id in at(HIGHLIGHTS | EDITOR | MENU) {
            assert!(Keys::in_battle(id), "{id}");
        }
        assert_eq!(Keys::actions().filter(|a| Keys::takes_right_button(a.0)).map(|a| a.0).filter(|id| !id.starts_with("ride_")).collect::<Vec<_>>(), ["turn_view", "drag_view"]);
    }
}
