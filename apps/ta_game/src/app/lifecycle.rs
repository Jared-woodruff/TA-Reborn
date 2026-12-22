//! Lifecycle decisions kept independent of the window and renderer.
use std::time::{Duration, Instant};

use super::Screen;
use crate::game::Leave;

/// Direct battle starts obey the same speed preference as games started from the
/// menu. Spectator backdrops and measured/staged scenes retain their fixed pace.
pub(super) fn starting_speed(configured: f32, local_player: Option<u8>, technical: bool) -> f32 {
    if !technical && local_player.is_some() {
        configured
    } else {
        1.0
    }
}

/// Command-line dimensions bypass the settings file, but obey its allocation bounds.
pub(super) fn window_size(
    width: Option<u32>,
    height: Option<u32>,
    graphics: &ta_config::Graphics,
) -> (u32, u32) {
    use ta_config::limits;
    (
        width
            .unwrap_or(graphics.width)
            .clamp(*limits::WIDTH.start(), *limits::WIDTH.end()),
        height
            .unwrap_or(graphics.height)
            .clamp(*limits::HEIGHT.start(), *limits::HEIGHT.end()),
    )
}

/// OS close requests must keep asking until the player explicitly leaves. A second
/// click on the window's close button is not an answer to the save question.
pub(super) fn confirm_window_close(
    screen: Screen,
    networked: bool,
    leaving_asks: bool,
    asked: &mut Option<Leave>,
) -> bool {
    if screen == Screen::Playing && !networked && leaving_asks {
        *asked = Some(Leave::Quit);
        true
    } else {
        false
    }
}

/// Whether the menu's own world, which the graphics card had no room for, is tried again now
/// (`retry_at`): only while the menus are what is on the screen, and nothing else has their world's
/// place (`busy`: a unit or the credits' film on show, a change of screen under way, a lobby, which
/// nothing listens to while a world loads). A battle or the map editor would be thrown away for it.
pub(super) fn backdrop_due(retry_at: Option<Instant>, now: Instant, screen: Screen, busy: bool) -> bool {
    retry_at.is_some_and(|at| now >= at) && screen == Screen::Menu && !busy
}

/// The panels over a battle that are no dialogs (the jukebox over the menus' pages too): each an
/// area of the interface's own, put away by its X, by the key that opened it and by Escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpenPanel {
    Jukebox,
    /// F1's page on a unit.
    UnitInfo,
    Cheats,
    Share,
}

impl OpenPanel {
    const ALL: [OpenPanel; 4] = [OpenPanel::Jukebox, OpenPanel::UnitInfo, OpenPanel::Cheats, OpenPanel::Share];

    /// The area it is drawn in (`jukebox.rs`, `hud/info.rs`, `hud/cheats.rs`, `hud/allies.rs`).
    fn area(self) -> &'static str {
        match self {
            OpenPanel::Jukebox => "jukebox",
            OpenPanel::UnitInfo => "unit_info",
            OpenPanel::Cheats => "cheat_panel",
            OpenPanel::Share => "share_panel",
        }
    }
}

/// The panel Escape puts away: of those `open`, the one on top as the last frame drew them (the last
/// opened, or clicked). None that is under a dialog, which has the key then, nor one that is open but
/// not on the screen (the battle's own over its result, or in photo mode).
pub(super) fn top_panel(ctx: &egui::Context, open: impl Fn(OpenPanel) -> bool) -> Option<OpenPanel> {
    ctx.memory(|m| {
        m.layer_ids()
            .filter(|layer| m.areas().visible_last_frame(layer) && m.is_above_modal_layer(*layer))
            .filter_map(|layer| OpenPanel::ALL.into_iter().find(|p| layer == egui::LayerId::new(egui::Order::Foreground, egui::Id::new(p.area()))))
            .filter(|&p| open(p))
            .last()
    })
}

const AUTOSAVE_TICKS: u64 = 30 * 60 * 5;
const RETRY_DELAY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Autosave {
    epoch: u64,
    retry_at: Option<Instant>,
}

impl Autosave {
    pub(super) fn due(&self, tick: u64, now: Instant) -> bool {
        tick / AUTOSAVE_TICKS > self.epoch && self.retry_at.is_none_or(|at| now >= at)
    }

    pub(super) fn saved(&mut self, tick: u64) {
        self.epoch = tick / AUTOSAVE_TICKS;
        self.retry_at = None;
    }

    pub(super) fn failed(&mut self, now: Instant) {
        self.retry_at = Some(now + RETRY_DELAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_battles_use_the_speed_preference_without_changing_technical_runs() {
        assert_eq!(starting_speed(2.5, Some(0), false), 2.5);
        assert_eq!(starting_speed(0.5, Some(1), false), 0.5);
        assert_eq!(starting_speed(2.5, None, false), 1.0);
        assert_eq!(starting_speed(2.5, Some(0), true), 1.0);
        assert_eq!(starting_speed(2.5, None, true), 1.0);
    }

    #[test]
    fn startup_dimensions_bound_cli_overrides_and_keep_valid_capture_sizes() {
        let graphics = ta_config::Graphics {
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        assert_eq!(window_size(None, None, &graphics), (1920, 1080));
        assert_eq!(window_size(Some(1280), None, &graphics), (1280, 1080));
        assert_eq!(window_size(Some(3840), Some(2160), &graphics), (3840, 2160));
        assert_eq!(window_size(Some(0), Some(0), &graphics), (640, 480));
        assert_eq!(
            window_size(Some(u32::MAX), Some(u32::MAX), &graphics),
            (16384, 16384)
        );
        let invalid = ta_config::Graphics {
            width: u32::MAX,
            height: 0,
            ..graphics
        };
        assert_eq!(window_size(None, None, &invalid), (16384, 480));
    }

    /// Escape goes to the panel on top (the last opened), then to the one under it; to none under a
    /// dialog, and to none that is not on the screen.
    #[test]
    fn escape_puts_away_the_panel_on_top() {
        use OpenPanel::*;
        let ctx = egui::Context::default();
        let frame = |shown: &[OpenPanel], dialog: bool| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for p in shown {
                    egui::Area::new(egui::Id::new(p.area())).order(egui::Order::Foreground).show(ui.ctx(), |ui| ui.label(p.area()));
                }
                if dialog {
                    egui::Modal::new(egui::Id::new("a dialog")).show(ui.ctx(), |ui| ui.label("sure?"));
                }
            });
            output.textures_delta.clear();
        };
        let all = |_: OpenPanel| true;
        frame(&[], false);
        assert_eq!(top_panel(&ctx, all), None, "nothing on the screen");
        // CHEATS, then F1's page over it: that first, then CHEATS.
        frame(&[Cheats], false);
        assert_eq!(top_panel(&ctx, all), Some(Cheats));
        frame(&[UnitInfo, Cheats], false);
        assert_eq!(top_panel(&ctx, all), Some(UnitInfo), "the one opened last, whatever the order they are drawn in");
        assert_eq!(top_panel(&ctx, |p| p != UnitInfo), Some(Cheats));
        frame(&[Cheats], false);
        assert_eq!(top_panel(&ctx, all), Some(Cheats));
        // The jukebox on its own; one that is open but was not drawn (behind a battle's result).
        frame(&[Jukebox], false);
        assert_eq!(top_panel(&ctx, all), Some(Jukebox));
        assert_eq!(top_panel(&ctx, |p| p == Share), None);
        // A dialog over it has the key; the jukebox opened over the dialog is before it.
        frame(&[Jukebox], true);
        assert_eq!(top_panel(&ctx, all), None, "the dialog's");
        frame(&[], true);
        frame(&[Jukebox], true);
        assert_eq!(top_panel(&ctx, all), Some(Jukebox));
        // The names are those the panels are drawn under.
        for (panel, source) in [(Jukebox, include_str!("../jukebox.rs")), (UnitInfo, include_str!("../hud/info.rs")), (Cheats, include_str!("../hud/cheats.rs")), (Share, include_str!("../hud/allies.rs"))] {
            assert!(source.contains(&format!("Area::new(egui::Id::new(\"{}\"))", panel.area())), "{panel:?} is drawn under another name");
        }
    }

    /// The menu's world tried again never takes the place of a battle, the map editor, a lobby or a
    /// unit on show.
    #[test]
    fn the_menus_world_is_tried_again_only_behind_the_menus() {
        let now = Instant::now();
        let due = Some(now);
        assert!(backdrop_due(due, now, Screen::Menu, false));
        assert!(!backdrop_due(due, now, Screen::Menu, true));
        assert!(!backdrop_due(None, now, Screen::Menu, false));
        assert!(!backdrop_due(Some(now + Duration::from_secs(2)), now, Screen::Menu, false));
        for screen in [Screen::Intro, Screen::Playing, Screen::Editor, Screen::Space] {
            assert!(!backdrop_due(due, now, screen, false), "{screen:?}");
        }
    }

    #[test]
    fn repeated_window_closes_never_answer_the_unsaved_battle_question() {
        let mut asked = None;
        for _ in 0..3 {
            assert!(confirm_window_close(
                Screen::Playing,
                false,
                true,
                &mut asked
            ));
            assert!(matches!(asked, Some(Leave::Quit)));
        }
        // A close request while another leave question is open still asks about quitting.
        for leave in [Leave::Menu, Leave::Restart] {
            let mut asked = Some(leave);
            assert!(confirm_window_close(
                Screen::Playing,
                false,
                true,
                &mut asked
            ));
            assert!(matches!(asked, Some(Leave::Quit)));
        }
    }

    #[test]
    fn only_live_single_player_battles_need_a_window_close_question() {
        for screen in [Screen::Intro, Screen::Menu, Screen::Editor, Screen::Space] {
            assert!(!confirm_window_close(screen, false, true, &mut None));
        }
        assert!(!confirm_window_close(
            Screen::Playing,
            true,
            true,
            &mut None
        ));
        // Replays, spectators, tutorials and finished battles all have leaving_asks=false.
        assert!(!confirm_window_close(
            Screen::Playing,
            false,
            false,
            &mut None
        ));
    }

    #[test]
    fn autosave_follows_game_time_and_success_is_not_repeated() {
        let now = Instant::now();
        let mut save = Autosave::default();
        assert!(!save.due(AUTOSAVE_TICKS - 1, now));
        assert!(save.due(AUTOSAVE_TICKS, now));
        save.saved(AUTOSAVE_TICKS + 12);
        assert!(!save.due(AUTOSAVE_TICKS + 13, now + Duration::from_secs(600)));
        assert!(save.due(AUTOSAVE_TICKS * 2, now));
        save.saved(AUTOSAVE_TICKS * 4);
        assert!(!save.due(AUTOSAVE_TICKS * 4 + 1, now));
    }

    /// A saved game loaded past five minutes was saved where it ends (`Transition::Play` marks it
    /// so): its first autosave comes at its next five minutes, not at once over the rolling file
    /// another battle wrote.
    #[test]
    fn a_saved_game_loaded_past_five_minutes_is_not_autosaved_at_once() {
        let now = Instant::now();
        let ends = AUTOSAVE_TICKS * 3 / 2;
        assert!(Autosave::default().due(ends, now), "a battle of its own at that tick would be");
        let mut save = Autosave::default();
        save.saved(ends);
        assert!(!save.due(ends, now));
        assert!(!save.due(AUTOSAVE_TICKS * 2 - 1, now));
        assert!(save.due(AUTOSAVE_TICKS * 2, now));
    }

    #[test]
    fn failed_autosaves_retry_while_paused_without_hammering_storage() {
        let now = Instant::now();
        let mut save = Autosave::default();
        let tick = AUTOSAVE_TICKS + 1;
        save.failed(now);
        assert!(!save.due(tick, now));
        assert!(!save.due(tick, now + RETRY_DELAY - Duration::from_millis(1)));
        assert!(save.due(tick, now + RETRY_DELAY));
        save.failed(now + RETRY_DELAY);
        assert!(!save.due(tick, now + RETRY_DELAY));
        assert!(save.due(tick, now + RETRY_DELAY * 2));
        save.saved(tick);
        assert!(!save.due(tick, now + RETRY_DELAY * 3));
        assert!(save.due(AUTOSAVE_TICKS * 2, now + RETRY_DELAY * 3));
        // Starting another battle clears both the previous epoch and its retry delay.
        save = Autosave::default();
        assert!(!save.due(0, now));
        assert!(save.due(AUTOSAVE_TICKS, now));
    }
}
