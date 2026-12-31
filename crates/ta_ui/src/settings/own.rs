//! What the player changed: the settings that came with a value of their own, each by the name on its row,
//! told apart from how it came ([`Config::as_it_came`]) and put back alone. The rows are marked from this,
//! the categories count it, and CHANGED lists it.

use std::any::Any;

use ta_config::{Config, Keys, WindowMode};

use super::Category;

/// A setting: the row it is on (its label, in English), and what of the settings it is.
pub(super) struct Setting {
    pub category: Category,
    pub label: &'static str,
    differs: fn(&Config, &Config) -> bool,
    take: fn(&mut Config, &Config),
}

impl Setting {
    /// Whether it is another in `config` than it came.
    pub fn changed(&self, config: &Config, came: &Config) -> bool {
        (self.differs)(config, came)
    }

    /// Puts it back to how it came, and nothing else.
    pub fn put_back(&self, config: &mut Config, came: &Config) {
        (self.take)(config, came);
    }
}

/// Whether two values are one setting: a slider's need not be the same to its last bit.
fn same<T: PartialEq + 'static>(a: &T, b: &T) -> bool {
    let number = |value: &T| (value as &dyn Any).downcast_ref::<f32>().copied();
    match (number(a), number(b)) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-3,
        _ => a == b,
    }
}

/// Each category's settings: the label, and the field it is (or fields).
macro_rules! settings {
    ($($category:ident { $($label:literal: $($($field:ident).+),+;)+ })+) => {
        #[allow(clippy::clone_on_copy)]
        pub(super) const SETTINGS: &[Setting] = &[$($(Setting {
            category: Category::$category,
            label: $label,
            differs: |a, b| $(!same(&a.$($field).+, &b.$($field).+))||+,
            take: |to, from| {
                $(to.$($field).+ = from.$($field).+.clone();)+
            },
        },)+)+];
    };
}

// (Not here, for they came with nothing to go back to, or their rows say so themselves: the experience, which the rest
// are held against, the player's name and picture, the language, the graphics level, which its options tell of, and the
// coach's hidden advice.)
settings! {
    Gameplay {
        "HOW UNITS MOVE": gameplay.movement;
        "UNIT LIMIT": gameplay.unit_limit;
        "GAME SPEED": gameplay.speed;
        "AUTOSAVE": gameplay.autosave;
        "ENEMY TRANSMISSIONS": gameplay.ai_chatter;
        "BATTLE TIPS": gameplay.start_tips;
        "COACH": gameplay.coach;
    }
    Controls {
        "GIVE ORDERS WITH": gameplay.order_button;
        "RADIAL MENU": gameplay.radial_menu;
        "RADIAL MENU OPENS WITH": gameplay.radial_opens;
        "SCROLL SPEED": gameplay.scroll_speed;
        "EDGE SCROLLING": gameplay.edge_scroll;
        "GAMEPAD": gameplay.gamepad;
        "DRIVING": gameplay.driving;
        "LOOK SENSITIVITY": gameplay.look_sensitivity;
        "INVERT LOOK": gameplay.invert_look;
    }
    Interface {
        "HEALTH BARS": gameplay.health_bars;
        "RANGES": gameplay.range_overlays;
        "BUILD TOOLTIPS": gameplay.build_tooltips;
        "STRATEGIC ICONS": gameplay.strategic_icons;
        "MARKS OVER UNITS": gameplay.unit_marks;
        "MINIMALIST FIRST-PERSON VIEW": gameplay.minimalist_first_person;
        "CLASSIC INTERFACE": gameplay.classic_interface;
        "ORIGINAL PIXELS": gameplay.classic_pixels;
        "MODS' INTERFACE THEMES": gameplay.mod_themes;
        "COMPANION SCREEN": gameplay.companion;
        "COMPANION DISPLAY": gameplay.companion_display;
        "MENU THEME": gameplay.menu_theme;
        "MENU BACKDROP": gameplay.menu_backdrop;
        "SEASONAL EFFECTS": launcher.seasonal_effects;
        "SEASONAL THEME": launcher.seasonal_theme;
    }
    Accessibility {
        "INTERFACE SCALE": gameplay.ui_scale;
        "COLOUR-BLIND COLOURS": gameplay.colour_blind;
        "PLAYER MARKERS": gameplay.team_markers;
        "KEYBOARD POINTER": gameplay.keyboard_pointer;
        "SCREEN-READER ANNOUNCEMENTS": gameplay.screen_reader_announcements;
        "SPOKEN TUTORIAL": gameplay.tutorial_voice;
        "CONTROLLER DEAD ZONE": gameplay.gamepad_deadzone;
        "CONTROLLER POINTER SPEED": gameplay.gamepad_sensitivity;
        "REDUCED MOTION": gameplay.reduced_motion;
        "SCREEN SHAKE": gameplay.screen_shake;
        "REDUCED FLASHES": gameplay.reduced_flashes;
        "TA CURSORS": gameplay.ta_cursors;
        "CURSOR SIZE": gameplay.cursor_scale;
        "HIGH-CONTRAST CURSOR": gameplay.high_contrast_cursor;
        "MESSAGE DURATION": gameplay.message_duration;
    }
    Graphics {
        "CAMERA": graphics.camera;
        "UNIT STYLE": graphics.unit_style;
        "WORLD STYLE": graphics.world_style;
        "ANTIALIASING": graphics.msaa;
        "RENDER SCALE": graphics.render_scale;
        "SHADOWS": graphics.shadows;
        "SHADOW DEPTH": graphics.shadow_depth;
        "EFFECTS": graphics.effects;
        "DIRECTIONAL IMPACTS": graphics.directional_impacts;
        "WATER REFLECTIONS": graphics.water_reflections;
        "TERRAIN RELIGHTING": graphics.terrain_relight;
        "HD SURFACES": graphics.hd_surfaces;
        "GROUND IN THE WIND": graphics.ground_life;
        "3D TREES AND ROCKS": graphics.trees_3d;
        "RAY TRACING": graphics.ray_tracing;
        "BLOOM": graphics.bloom;
        "AMBIENT OCCLUSION": graphics.ambient_occlusion;
        "CLOUD SHADOWS": graphics.cloud_shadows;
        "HEAT HAZE": graphics.heat_haze;
        "WEATHER": graphics.weather;
        "INTRO ROOM": graphics.intro_room;
        "TIME OF DAY": graphics.time_of_day;
    }
    Display {
        "RESOLUTION": graphics.width, graphics.height;
        "WINDOW MODE": graphics.window_mode;
        "VERTICAL SYNC": graphics.vsync;
        "FRAME RATE LIMIT": graphics.fps_limit;
        "FRAME RATE COUNTER": graphics.show_frame_rate;
        "SAVE POWER IN THE BACKGROUND": graphics.save_power_in_background;
    }
    Sound {
        "MASTER VOLUME": audio.master;
        "MUSIC": audio.music;
        "SOUNDTRACK": audio.soundtrack;
        "SOUND EFFECTS": audio.effects;
        "UNIT VOICES": audio.voice;
        "UNIT REPLIES": audio.unit_replies;
        "MUTE IN THE BACKGROUND": audio.mute_in_background;
        "SIMULTANEOUS SOUNDS": audio.max_voices;
        "YOUR MUSIC": audio.user_music;
        "MUSIC FOLDER": audio.music_folder;
    }
    Launcher {
        "WHEN THE GAME STARTS": launcher.on_play;
        "SKIP THE INTRO": launcher.skip_intro;
        "LAUNCHER MUSIC": audio.launcher_music;
        "LAUNCHER MUSIC VOLUME": audio.launcher_music_volume;
        "LAUNCHER SOUNDS": audio.launcher_sounds;
        "LOOK FOR UPDATES": updates.check;
        "THEMED LAUNCHER CURSORS": launcher.themed_cursor;
        "BATTLE PICTURES": launcher.battle_pictures;
        "ENABLE EXPERIMENTAL FEATURES": launcher.experimental_features;
    }
}

/// What the player changed, by category: settings by their labels, and in CONTROLS the actions given other
/// keys by their ids.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Changed(Vec<(Category, &'static str)>);

impl Changed {
    /// Of the settings a host shows (`in_launcher`: the launcher's own too; `experimental`: it shows ENABLE
    /// EXPERIMENTAL FEATURES).
    pub fn of(config: &Config, came: &Config, in_launcher: bool, experimental: bool) -> Changed {
        // (A full screen is its screen's own size: the window's, which the first start may not have known the
        // screen's for, is nothing the player has set then.)
        let window = config.graphics.window_mode == WindowMode::Windowed;
        let shown = |s: &&Setting| (in_launcher || s.category != Category::Launcher) && (experimental || s.label != "ENABLE EXPERIMENTAL FEATURES") && (window || s.label != "RESOLUTION");
        let mut out: Vec<(Category, &'static str)> = SETTINGS.iter().filter(shown).filter(|s| s.changed(config, came)).map(|s| (s.category, s.label)).collect();
        if !config.keys.bindings.is_empty() {
            out.extend(Keys::actions().filter(|action| config.keys.changed(action.0)).map(|action| (Category::Controls, action.0)));
        }
        Changed(out)
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn count_in(&self, category: Category) -> usize {
        self.0.iter().filter(|(of, _)| *of == category).count()
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(_, changed)| *changed == key)
    }

    /// Their names (the settings' labels, the actions' ids).
    pub fn names(&self) -> Vec<&'static str> {
        self.0.iter().map(|(_, name)| *name).collect()
    }
}

/// Puts the setting on the row `label` back to how it came.
pub(super) fn put_back(label: &str, config: &mut Config, came: &Config) {
    if let Some(setting) = SETTINGS.iter().find(|setting| setting.label == label) {
        setting.put_back(config, came);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::{ArtStyle, Coach, OrderButton, Quality};

    /// One setting changed is the one that is told of, in its category; put back, it leaves nothing changed,
    /// and the others as they were.
    #[test]
    fn a_setting_changed_is_told_and_goes_back_alone() {
        let came = Config::default();
        assert_eq!(Changed::of(&came, &came, true, true), Changed::default());
        let mut config = Config::default();
        config.gameplay.coach = Coach::Off;
        config.gameplay.order_button = OrderButton::Left;
        config.graphics.shadows = Quality::Low;
        config.graphics.unit_style = ArtStyle::Classic;
        config.graphics.width = 1280;
        config.audio.effects = 0.25;
        config.keys.set("attack", "Z");
        config.keys.set("chat", "Enter");
        let changed = Changed::of(&config, &came, true, true);
        assert_eq!(changed.names(), ["COACH", "GIVE ORDERS WITH", "UNIT STYLE", "SHADOWS", "RESOLUTION", "SOUND EFFECTS", "attack"]);
        assert_eq!((changed.count_in(Category::Controls), changed.count_in(Category::Graphics), changed.count_in(Category::Launcher)), (2, 2, 0));
        put_back("SHADOWS", &mut config, &came);
        let changed = Changed::of(&config, &came, true, true);
        assert!(!changed.has("SHADOWS") && changed.count() == 6, "{changed:?}");
        for name in changed.names() {
            put_back(name, &mut config, &came);
        }
        config.keys.set("attack", Keys::default_of("attack"));
        assert_eq!(config, came);
    }

    /// A window's size is told of where there is a window.
    #[test]
    fn a_full_screens_size_is_nobodys_choice() {
        let mut came = Config::default();
        came.graphics.window_mode = WindowMode::Borderless;
        let mut config = came.clone();
        (config.graphics.width, config.graphics.height) = (came.graphics.width + 320, came.graphics.height + 180);
        assert_eq!(Changed::of(&config, &came, true, true).count(), 0);
        config.graphics.window_mode = WindowMode::Windowed;
        assert_eq!(Changed::of(&config, &came, true, true).names(), ["RESOLUTION", "WINDOW MODE"]);
    }

    /// A slider come back to its value by the mouse is as it came, though not to its last bit.
    #[test]
    fn a_sliders_value_need_not_be_the_same_to_its_last_bit() {
        let came = Config::default();
        let mut config = Config::default();
        config.audio.effects = came.audio.effects + 2e-4;
        assert_eq!(Changed::of(&config, &came, true, true).count(), 0);
        config.audio.effects = came.audio.effects + 0.01;
        assert!(Changed::of(&config, &came, true, true).has("SOUND EFFECTS"));
    }

    /// The launcher's own are the launcher's to tell of: the game's options do not show them.
    #[test]
    fn what_a_host_does_not_show_it_does_not_count() {
        let came = Config::default();
        let mut config = Config::default();
        config.launcher.skip_intro = true;
        config.launcher.experimental_features = true;
        assert_eq!(Changed::of(&config, &came, true, true).count(), 2);
        assert_eq!(Changed::of(&config, &came, true, false).names(), ["SKIP THE INTRO"]);
        assert_eq!(Changed::of(&config, &came, false, false).count(), 0);
    }

    /// What a category's RESTORE DEFAULTS puts back is what is marked in it, and no more: whatever of the
    /// settings differs is told of by one of its rows, but for what its rows say themselves.
    #[test]
    fn every_setting_restore_defaults_puts_back_is_marked() {
        // (Every value of the settings another than it came, from their file's own form.)
        fn other(value: &mut toml::Value, path: &str, seen: &mut Vec<String>) {
            match value {
                toml::Value::Table(table) => table.iter_mut().for_each(|(key, value)| other(value, &format!("{path}.{key}"), seen)),
                toml::Value::Boolean(on) => {
                    *on = !*on;
                    seen.push(path.to_string());
                }
                _ => {}
            }
        }
        let came = Config::default();
        let mut file = toml::Value::try_from(&came).unwrap();
        let mut switches = Vec::new();
        other(&mut file, "", &mut switches);
        let changed: Config = file.try_into().unwrap();
        // Of the switches, every one a category puts back is one that is marked in it.
        for category in Category::ALL {
            let mut config = changed.clone();
            let before = Changed::of(&config, &came, true, true).count_in(category);
            super::super::take(category, &mut config, came.clone());
            let after = Changed::of(&config, &came, true, true);
            assert_eq!(after.count_in(category), 0, "{category:?}: {after:?}");
            // (And one by one they come to the same.)
            let mut one_by_one = changed.clone();
            for setting in SETTINGS.iter().filter(|s| s.category == category) {
                setting.put_back(&mut one_by_one, &came);
            }
            let kept = |config: &Config| toml::to_string(config).unwrap();
            // (Whether the first start is still to come is no row's, but the whole category's; the order the
            // jukebox plays in, its own buttons'.)
            one_by_one.graphics.set_up = config.graphics.set_up;
            one_by_one.graphics.scale_fitted = config.graphics.scale_fitted;
            one_by_one.audio.music_shuffle = config.audio.music_shuffle;
            one_by_one.audio.music_repeat = config.audio.music_repeat;
            assert_eq!(kept(&one_by_one), kept(&config), "{category:?}, {before} marked");
        }
        assert!(switches.len() > 40, "{switches:?}");
    }
}
