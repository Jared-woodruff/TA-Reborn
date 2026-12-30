//! The dialog that imports Supreme Commander: Forged Alliance's maps (`crate::supcom`), its
//! factions (`crate::supcom_factions`), its music (`crate::supcom_music`) and its look for the
//! menus (`crate::supcom_menus`), a tab each: where the game is, its maps (and the player's own)
//! with the game's pictures of them to choose from, its four factions with their units counted, each its
//! commander before its gate, its soundtrack's tracks by their parts under its menu theme (to be heard, too), or its
//! interface's film, light and pictures, and the import under way (or how the last went). The dialog is as tall
//! on every tab: the tabs stay at its top and each tab's contents scroll under them where they run
//! past the room. The maps are a wall of their pictures, searched by name; it ends between two rows and
//! draws only the rows in sight, and one past either edge for the keys to reach (each map's picture uploaded
//! once); while maps are made, the one in hand and all of the import's stand in its place
//! (`pages/supcom_made.rs`). The buttons stay in sight under the body however small the window, and why one
//! cannot be pressed, or what the maps chosen take, is written beside it. With nothing imported yet the
//! dialog shows its wizard instead (`pages/supcom_wizard.rs`), which makes every part in one go.

use egui::{Color32, CornerRadius, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{Exit, Panel};
use ta_ui::tooltip::TooltipExt as _;

use super::supcom_made::{LINE_GAP, Raised, Said, Tile, TileBox, cover, state_mark, tile_words};
use super::supcom_stage::{ALONE, Caption, Scene, Shown};
use crate::app::{Action, LauncherApp};
use crate::library;
use crate::supcom::{self, Phase, State, Tab};
use crate::supcom_factions;
use crate::supcom_menus;
use crate::supcom_music;
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// A map in the list is its picture, and a row of them this tall; shorter or taller, between these, where the
/// rows share the list's room ([`list_size`]).
const ROW: f32 = 118.0;
const ROW_SHORTEST: f32 = 78.0;
/// Two rows of them where each may be so tall, rather than one with room to spare.
const ROW_TWO: f32 = 92.0;
const ROW_TALLEST: f32 = 156.0;
/// The narrowest a map's picture is; as many as fit stand in a row.
const CARD: f32 = 142.0;
const GAP: f32 = 8.0;
/// The least room a tab scrolls in, under the dialog's tabs.
const LEAST_ROOM: f32 = 128.0;
/// In a window under this height (in points: a small one, or a large interface) the dialog and its wizard keep to
/// what is chosen in them: a lower heading, no introductions, where the game is behind a mark.
const LOW: f32 = 520.0;
/// The footer's height until it has been laid out (its row of buttons).
const FOOTER: f32 = 44.0;
/// The tallest the footer's list of what could not be made grows (it scrolls beyond).
const FAILED_HEIGHT: f32 = 96.0;
/// The tallest the list of what could not be read grows (it scrolls beyond).
const SKIPPED_HEIGHT: f32 = 120.0;
/// The narrowest a faction's picture is (the four stand in a row where they fit, else two), the least it is high, and
/// the room between two rows of them.
const FACTION_LEAST: f32 = 156.0;
const FACTION_LOW: f32 = 128.0;
const ROWS_APART: f32 = 14.0;
/// The stage over the music's tracks: the tallest it is, and the room left under it for them (they scroll).
const THEME: f32 = 236.0;
const UNDER_THEME: f32 = 120.0;
/// The shape of the menus' film, for the tallest it is shown.
const FILM: f32 = 9.0 / 16.0;
/// The narrowest a track's line is in the music's list (up to three stand in a row), its height,
/// and the room between two in a row (wide: a track's length and the next one's name stay apart).
const TRACK: f32 = 240.0;
const TRACK_ROW: f32 = 22.0;
const TRACK_GAP: f32 = 32.0;
/// The dialog's size at most: the same height on either tab, whatever each holds.
const WIDTH: f32 = 880.0;
const HEIGHT: f32 = 820.0;

/// What a tab's footer shows, taken before it is drawn (apart from the body, which the dialog
/// draws first).
struct Footer {
    tab: Tab,
    importing: bool,
    stopping: bool,
    progress: supcom::Progress,
    /// What the last import came to: its words and colour, and what could not be made (its name,
    /// and why).
    outcome: Option<(String, Color32, Vec<(String, String)>)>,
    /// There are maps (factions) to choose from: the game found, they listed.
    listed: bool,
    chosen: usize,
    /// How many maps are chosen, and what they take (the maps' tab, with any chosen).
    takes: Option<String>,
    blocked: Option<&'static str>,
    /// What is chosen is installed already, made by this TA Reborn: IMPORT would make it again
    /// for nothing (the factions' and the music's tabs).
    current: bool,
    /// The tab's mod (its import's own) is installed but turned off: TURN ON is offered.
    off: bool,
    /// The tab's mod's id.
    mod_id: &'static str,
}

/// Where the game is, as a tab's look found it.
#[derive(Default)]
struct Source {
    copies: Vec<ta_supcom::install::Install>,
    install: Option<ta_supcom::install::Install>,
    picked_gone: Option<std::path::PathBuf>,
    error: Option<String>,
}

/// What the footer was asked to do.
#[derive(Default)]
pub(super) struct Asked {
    pub(super) close: bool,
    pub(super) actions: Vec<Action>,
}

/// A part of the wizard's as a card to choose it by, where there is no room for larger pictures.
pub(super) struct Pick<'a> {
    /// Its own id, the same whatever stands before it (an id counted from that would change, and the keys' focus be lost).
    pub(super) id: egui::Id,
    pub(super) width: f32,
    /// Its height at least: taller where its lines need it.
    pub(super) height: f32,
    /// Its picture's middle square; where it has none, `glyph` on the dark square, else the square alone.
    pub(super) picture: Option<egui::TextureHandle>,
    pub(super) glyph: Option<widgets::Glyph>,
    pub(super) picture_side: f32,
    pub(super) title: &'a str,
    /// The lines under the title: their words and colour.
    pub(super) lines: &'a [(&'a str, Color32)],
    /// What the card says, for screen readers (its box's name).
    pub(super) spoken: &'a str,
    /// Why it cannot be chosen now.
    pub(super) held: Option<&'a str>,
}

impl LauncherApp {
    /// Why the chosen maps cannot be imported now, if they cannot.
    pub(crate) fn supcom_blocked(&self) -> Option<&'static str> {
        if self.detection.install().is_none() {
            Some(t("Find your Total Annihilation install on the Play page first."))
        } else if self.game_running() {
            Some(t("Close the game first: maps cannot be imported while it runs."))
        } else if self.supcom.factions.importing() {
            Some(t("Wait for the Supreme Commander factions being made, then import these."))
        } else if self.supcom.music.importing() {
            Some(t("Wait for the Supreme Commander music being made, then import these."))
        } else if self.supcom.menus.importing() {
            Some(t("Wait for the Supreme Commander menus being made, then import these."))
        } else if self.installer.busy() {
            Some(t("Wait for the mod being installed, then import these."))
        } else if self.maps.importing() {
            Some(t("Wait for the maps being imported, then import these."))
        } else {
            supcom::pack_copy(&self.mods).and_then(|copy| copy.blocks())
        }
    }

    /// Why the chosen factions cannot be imported now, if they cannot. (They need nothing of TA's
    /// but its palette, for their sides' emblems in the classic interface, made without them where
    /// TA is not found: the game is found to play them.)
    pub(crate) fn factions_blocked(&self) -> Option<&'static str> {
        if self.game_running() {
            Some(t("Close the game first: the factions cannot be imported while it runs."))
        } else if self.supcom.importing() {
            Some(t("Wait for the Supreme Commander maps being made, then import these."))
        } else if self.supcom.music.importing() {
            Some(t("Wait for the Supreme Commander music being made, then import these."))
        } else if self.supcom.menus.importing() {
            Some(t("Wait for the Supreme Commander menus being made, then import these."))
        } else if self.installer.busy() {
            Some(t("Wait for the mod being installed, then import these."))
        } else if self.maps.importing() {
            Some(t("Wait for the maps being imported, then import these."))
        } else {
            // (A copy in TA Reborn's program folder comes before the mods folder, where the mod is
            // made: made there it would change nothing.)
            supcom_factions::mod_copy(&self.mods).and_then(|copy| copy.blocks())
        }
    }

    /// Why the game's music cannot be imported now, if it cannot. (It needs nothing of TA's.)
    pub(crate) fn music_blocked(&self) -> Option<&'static str> {
        if self.game_running() {
            Some(t("Close the game first: the music cannot be imported while it runs."))
        } else if self.supcom.importing() {
            Some(t("Wait for the Supreme Commander maps being made, then import the music."))
        } else if self.supcom.factions.importing() {
            Some(t("Wait for the Supreme Commander factions being made, then import the music."))
        } else if self.supcom.menus.importing() {
            Some(t("Wait for the Supreme Commander menus being made, then import the music."))
        } else if self.installer.busy() {
            Some(t("Wait for the mod being installed, then import the music."))
        } else if self.maps.importing() {
            Some(t("Wait for the maps being imported, then import the music."))
        } else {
            supcom_music::mod_copy(&self.mods).and_then(|copy| copy.blocks())
        }
    }

    /// Why the game's look for the menus cannot be imported now, if it cannot. (It needs nothing
    /// of TA's.)
    pub(crate) fn menus_blocked(&self) -> Option<&'static str> {
        if self.game_running() {
            Some(t("Close the game first: the menus' look cannot be imported while it runs."))
        } else if self.supcom.importing() {
            Some(t("Wait for the Supreme Commander maps being made, then import the menus' look."))
        } else if self.supcom.factions.importing() {
            Some(t("Wait for the Supreme Commander factions being made, then import the menus' look."))
        } else if self.supcom.music.importing() {
            Some(t("Wait for the Supreme Commander music being made, then import the menus' look."))
        } else if self.installer.busy() {
            Some(t("Wait for the mod being installed, then import the menus' look."))
        } else if self.maps.importing() {
            Some(t("Wait for the maps being imported, then import the menus' look."))
        } else {
            supcom_menus::mod_copy(&self.mods).and_then(|copy| copy.blocks())
        }
    }

    pub(crate) fn supcom_dialog(&mut self, ctx: &egui::Context) {
        if !self.supcom.open {
            self.sounds.forget_listened();
            return;
        }
        // What the pictures and films of the game's are taken from: the copy in use.
        if let Some(game) = self.supcom.game_at(Tab::Maps).or_else(|| self.supcom.game_at(self.supcom.tab)) {
            self.supcom.reels.follow(game.as_ref());
        }
        self.supcom.reels.poll(ctx);
        // (The wizard in the tabs' place: nothing imported yet, its import under way...)
        if self.supcom.wizard.shown {
            self.wizard_dialog(ctx);
            return;
        }
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, WIDTH);
        let height = (ctx.content_rect().height() - 24.0).clamp(1.0, HEIGHT);
        let footer = self.supcom_footer_state();
        // (The footer as tall as it came out last frame: its buttons stay in sight under a body
        // that scrolls.)
        let footer_id = egui::Id::new("launcher_supcom_footer");
        let footer_height = ctx.data(|d| d.get_temp::<f32>(footer_id)).unwrap_or(FOOTER);
        let mut actions = Vec::new();
        let mut asked = Asked::default();
        let panel = Panel::new("SUPREME COMMANDER").exit(Exit::Close).width(width).max_height(height).low(low(ctx));
        let response = ta_ui::panel::modal_with_footer(ctx, "launcher_supcom", panel, true, footer_height, |ui| self.supcom_body(ui, &mut actions), |ui| {
            let laid = ui.scope(|ui| supcom_footer(ui, &footer, &mut asked)).response.rect.height();
            if (laid - footer_height).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(footer_id, laid));
                ui.ctx().request_discard("the Supreme Commander dialog's footer changed its height");
            }
        });
        // (Not while the question over it is up: Escape is its.)
        if (response.exit && self.supcom.confirm_replace.is_none()) || asked.close {
            self.supcom.close();
        }
        for a in actions.into_iter().chain(asked.actions) {
            self.push(a);
        }
    }

    /// Whether an import's mod (`id`, named `name` by its import) is installed but turned off.
    fn supcom_mod_off(&self, id: &str, name: &str) -> bool {
        supcom::Installed::listed(&self.mods, id, name).is_some_and(|copy| copy.ours) && !self.config.mods.enabled.iter().any(|on| on == id)
    }

    /// What the footer of the tab shown shows.
    fn supcom_footer_state(&self) -> Footer {
        match self.supcom.tab {
            Tab::Maps => {
                let found = self.supcom.found();
                let chosen: Vec<&supcom::Entry> = found.iter().flat_map(|found| found.maps.iter()).filter(|e| self.supcom.is_chosen(&e.folder)).collect();
                let total = found.as_ref().map_or(0, |found| found.maps.len());
                Footer {
                    tab: Tab::Maps,
                    off: self.supcom_mod_off(crate::supcom::PACK_ID, crate::supcom::PACK_NAME),
                    mod_id: crate::supcom::PACK_ID,
                    importing: self.supcom.importing(),
                    stopping: self.supcom.stopping(),
                    progress: self.supcom.progress.lock().unwrap().clone(),
                    outcome: self.supcom.outcome.as_ref().map(|o| (o.summary(), o.went().colour(), o.failed.clone())),
                    listed: found.as_ref().is_some_and(|found| found.install.is_some() && !found.maps.is_empty()),
                    chosen: chosen.len(),
                    takes: (!chosen.is_empty()).then(|| tf("{n} of {total} maps chosen: about {size} on the disk, and {time} to make", &[("n", &chosen.len()), ("total", &total), ("size", &supcom::size_text(supcom::size_estimate(&chosen))), ("time", &supcom::time_text(supcom::time_estimate(&chosen)))])),
                    blocked: self.supcom_blocked(),
                    current: false,
                }
            }
            Tab::Factions => {
                let factions = &self.supcom.factions;
                let found = factions.found();
                Footer {
                    tab: Tab::Factions,
                    off: self.supcom_mod_off(crate::supcom_factions::MOD_ID, crate::supcom_factions::MOD_NAME),
                    mod_id: crate::supcom_factions::MOD_ID,
                    importing: factions.importing(),
                    stopping: factions.stopping(),
                    progress: factions.progress.lock().unwrap().clone(),
                    outcome: factions.outcome.as_ref().map(|o| (o.summary(), o.went().colour(), o.skipped.clone())),
                    listed: found.as_ref().is_some_and(|found| found.install.is_some() && !found.factions.is_empty()),
                    chosen: factions.chosen_entries().len(),
                    takes: None,
                    blocked: self.factions_blocked(),
                    // (Each chosen made by this converter, and the mod holds no other.)
                    current: found.as_ref().is_some_and(|found| !found.factions.is_empty()
                        && found.factions.iter().all(|e| if factions.is_chosen(e.side()) { e.state == State::Imported } else { e.state == State::New })
                        && found.factions.iter().any(|e| e.state == State::Imported)),
                }
            }
            Tab::Music => {
                let music = &self.supcom.music;
                let found = music.found();
                Footer {
                    tab: Tab::Music,
                    off: self.supcom_mod_off(crate::supcom_music::MOD_ID, crate::supcom_music::MOD_NAME),
                    mod_id: crate::supcom_music::MOD_ID,
                    importing: music.importing(),
                    stopping: music.stopping(),
                    progress: music.progress.lock().unwrap().clone(),
                    outcome: music.outcome.as_ref().map(|o| (o.summary(), o.went().colour(), o.skipped.clone())),
                    listed: found.as_ref().is_some_and(|found| found.install.is_some() && !found.tracks.is_empty()),
                    // (The soundtrack is made whole: nothing to choose.)
                    chosen: found.as_ref().map_or(0, |found| found.tracks.len()),
                    takes: None,
                    blocked: self.music_blocked(),
                    current: found.as_ref().is_some_and(|found| found.state == State::Imported),
                }
            }
            Tab::Menus => {
                let menus = &self.supcom.menus;
                let found = menus.found();
                Footer {
                    tab: Tab::Menus,
                    off: self.supcom_mod_off(crate::supcom_menus::MOD_ID, crate::supcom_menus::MOD_NAME),
                    mod_id: crate::supcom_menus::MOD_ID,
                    importing: menus.importing(),
                    stopping: menus.stopping(),
                    progress: menus.progress.lock().unwrap().clone(),
                    outcome: menus.outcome.as_ref().map(|o| (o.summary(), o.went().colour(), o.skipped.clone())),
                    listed: found.as_ref().is_some_and(|found| found.install.is_some() && found.contents.is_some()),
                    // (The look is made whole: nothing to choose.)
                    chosen: usize::from(found.as_ref().is_some_and(|found| found.contents.is_some())),
                    takes: None,
                    blocked: self.menus_blocked(),
                    current: found.as_ref().is_some_and(|found| found.state == State::Imported),
                }
            }
        }
    }

    /// The dialog's body: its tabs, and the one shown in the room under them, scrolling there.
    fn supcom_body(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        ui.spacing_mut().item_spacing.y = 6.0;
        let mut tab = self.supcom.tab;
        let tabs = Tab::ALL.map(|tab| (tab, tab.label()));
        if widgets::segmented(ui, &mut tab, &tabs).changed() {
            self.supcom.set_tab(tab);
        }
        ui.add_space(space::XS);
        // (All the room left: the dialog as tall on every tab, the tabs where they are.)
        let room = (ui.available_height() - 1.0).max(LEAST_ROOM);
        let area = ScrollArea::vertical().id_salt(("supcom_tab", self.supcom.tab.label())).max_height(room).min_scrolled_height(room).auto_shrink([false, false]);
        ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            // (With little height the maps' tab is for the maps alone; the Mods page makes the same offers.)
            let maps = self.supcom.tab == Tab::Maps;
            if !(maps && (low(ui.ctx()) || self.supcom.importing())) {
                self.wizard_offers(ui, actions);
            }
            self.other_tab_news(ui);
            match self.supcom.tab {
                Tab::Maps => self.maps_body(ui, actions),
                Tab::Factions => self.factions_body(ui, actions),
                Tab::Music => self.music_body(ui, actions),
                Tab::Menus => self.menus_body(ui, actions),
            }
        });
    }

    /// The other tabs' import under way, or how each went where it ended unseen: a line at the
    /// top for each, with the way to its tab.
    fn other_tab_news(&mut self, ui: &mut Ui) {
        let shown = self.supcom.tab;
        for other in Tab::ALL.into_iter().filter(|&tab| tab != shown) {
            let (running, words, colour) = match other {
                Tab::Maps if self.supcom.importing() => (true, progress_words(Tab::Maps, &self.supcom.progress.lock().unwrap(), self.supcom.stopping()), TEXT),
                Tab::Maps => match self.supcom.outcome.as_ref().filter(|_| self.supcom.unseen) {
                    Some(outcome) => (false, outcome.summary(), outcome.went().colour()),
                    None => continue,
                },
                Tab::Factions if self.supcom.factions.importing() => (true, progress_words(Tab::Factions, &self.supcom.factions.progress.lock().unwrap(), self.supcom.factions.stopping()), TEXT),
                Tab::Factions => match self.supcom.factions.outcome.as_ref().filter(|_| self.supcom.factions.unseen) {
                    Some(outcome) => (false, outcome.summary(), outcome.went().colour()),
                    None => continue,
                },
                Tab::Music if self.supcom.music.importing() => (true, progress_words(Tab::Music, &self.supcom.music.progress.lock().unwrap(), self.supcom.music.stopping()), TEXT),
                Tab::Music => match self.supcom.music.outcome.as_ref().filter(|_| self.supcom.music.unseen) {
                    Some(outcome) => (false, outcome.summary(), outcome.went().colour()),
                    None => continue,
                },
                Tab::Menus if self.supcom.menus.importing() => (true, progress_words(Tab::Menus, &self.supcom.menus.progress.lock().unwrap(), self.supcom.menus.stopping()), TEXT),
                Tab::Menus => match self.supcom.menus.outcome.as_ref().filter(|_| self.supcom.menus.unseen) {
                    Some(outcome) => (false, outcome.summary(), outcome.went().colour()),
                    None => continue,
                },
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(widgets::caption(other.label()));
                if running {
                    let (rail, _) = ui.allocate_exact_size(vec2(60.0, 8.0), Sense::hover());
                    ta_ui::progress::paint(ui, rail, None, true);
                }
                ui.add(egui::Label::new(RichText::new(words).color(colour)).wrap());
                if widgets::text_link(ui, "SHOW").clicked() {
                    self.supcom.set_tab(other);
                }
            });
            ui.add_space(space::XS);
        }
    }

    /// The maps' tab: what it is for and where the game is (with little height, neither: a folder's mark after the
    /// tools opens the latter), a search and what chooses many at once, and the maps; while maps are made, those
    /// (`pages/supcom_made.rs`).
    fn maps_body(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        if self.supcom.importing() {
            self.maps_being_made(ui);
            return;
        }
        let low = low(ui.ctx());
        if !low {
            let mut long = [
                t("Supreme Commander: Forged Alliance's maps, made into TA Reborn maps from your own copy of the game to play in skirmish: their land and ground, forests and rocks, metal deposits and starting places."),
                t("Once made, the pack is turned on. Online, a battle on one of its maps needs that map on every computer."),
            ].join("\n\n");
            // (Most players have no maps of their own: where they would be found.)
            if let Some(hint) = self.supcom.look.found.as_ref().filter(|found| found.own_folders.is_empty()).and_then(|found| found.own_hint.as_ref()) {
                long = [long.as_str(), &tf("Downloaded maps, and Forged Alliance Forever's, are listed from {folder} once it has some.", &[("folder", &hint.display())])].join("\n\n");
            }
            intro(ui, t("Its skirmish maps, made from your own copy of the game."), &long);
        }
        if !self.source_folded(ui.ctx()) {
            self.supcom_source(ui, actions);
        }
        let Some(found) = self.supcom.found() else { return };
        if found.install.is_none() {
            return;
        }
        if found.maps.is_empty() {
            ui.add(egui::Label::new(RichText::new(t("No skirmish maps were found in this copy of the game.")).color(WARN)).wrap());
            return;
        }
        ui.add_space(space::XS);
        let listed = self.maps_tools(ui, &found);
        // (An older TA Reborn's import, said in words, not only by its UPDATE mark.)
        if !low && found.maps.iter().any(|e| e.state == State::Outdated) {
            ui.add(egui::Label::new(RichText::new(t(supcom::OUTDATED)).color(WARN)).wrap());
        }
        ui.add_space(space::XS);
        if listed.is_empty() {
            ui.add(egui::Label::new(RichText::new(t("No map matches. Try another word, or clear the search.")).color(STEEL)).wrap());
            return;
        }
        // The list in the room left, its rows sharing it (one at least: a short window's tab
        // scrolls, the buttons under it in sight).
        let (height, row) = list_size(ui.available_height());
        self.supcom_list(ui, &found, &listed, height, row);
    }

    /// Over the maps: their search, and what chooses many at once, of those it leaves (what those chosen take is
    /// said beside the button that makes them). Enter in the search ticks the map it means, and the next name can
    /// be typed. The maps listed, by their place among those found.
    fn maps_tools(&mut self, ui: &mut Ui, found: &supcom::Found) -> Vec<usize> {
        let total = found.maps.len();
        // (Some in the pack, some not: what it lacks, or has from an older converter, chosen at
        // once. With them all, those made before would be made again.)
        let made = found.maps.iter().filter(|e| e.state == State::Imported).count();
        // (Each with a shorter name, for where the whole ones do not fit beside the search.)
        type Choice = (&'static str, String, fn(&supcom::Entry) -> bool);
        let choices: [Choice; 3] = [
            (n("SELECT ALL"), t("ALL").to_string(), |_| true),
            (n("SELECT NOT IMPORTED"), t("NOT IMPORTED").to_string(), |e| e.state != State::Imported),
            (n("SELECT NONE"), ta_ui::i18n::upper(t("None")), |_| false),
        ];
        let lettered = |label: &str| RichText::new(label).font(strong(11.5));
        let low = low(ui.ctx());
        let mut listed = self.supcom.listed();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let choices: Vec<_> = choices.into_iter().enumerate().filter(|(at, _)| *at != 1 || (made > 0 && made < total)).collect();
            let padding = 2.0 * ui.spacing().button_padding.x + 8.0;
            let long: f32 = choices.iter().map(|(_, (label, _, _))| widgets::galley(ui, lettered(t(label))).size().x + padding).sum();
            let brief: f32 = choices.iter().map(|(_, (_, label, _))| widgets::galley(ui, lettered(label)).size().x + padding).sum();
            // (After them: how many of how many are listed, and the folder's mark.)
            let room = ui.available_width() - 56.0 - if low { 34.0 } else { 0.0 };
            let short = room - long < 150.0;
            let id = egui::Id::new("supcom_search");
            let field = library::search(ui, &mut self.supcom.query, id, t("Search maps…"), (room - if short { brief } else { long }).clamp(130.0, 280.0), true);
            if field.changed() {
                listed = self.supcom.listed();
            }
            if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                if let Some(entry) = listed.first().and_then(|&at| found.maps.get(at)).filter(|_| !self.supcom.query.trim().is_empty()) {
                    let on = !self.supcom.is_chosen(&entry.folder);
                    self.supcom.choose(&entry.folder, on);
                    ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
                }
                // (All of it selected: the next name takes its place.)
                field.request_focus();
                let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.supcom.query.chars().count()))));
                state.store(ui.ctx(), id);
            }
            for (at, (label, brief, which)) in choices {
                let button = ui.add(egui::Button::new(lettered(if short { &brief } else { t(label) })).min_size(vec2(0.0, field.rect.height())));
                button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(label)));
                let button = if at == 1 { button.hover_tip(t("Every map the pack does not hold yet, and those an older TA Reborn made")) } else if short { button.hover_tip(t(label)) } else { button };
                if button.clicked() {
                    self.supcom.choose_shown(&listed, which);
                }
            }
            if low {
                self.source_mark(ui);
            }
            if listed.len() < total {
                ui.label(RichText::new(format!("{} / {total}", listed.len())).font(strong(12.5)).color(STEEL));
            }
        });
        listed
    }

    /// Whether where the game is goes without saying: with little height, a copy found and nothing the matter with
    /// it, until its mark is pressed ([`LauncherApp::source_mark`]).
    pub(super) fn source_folded(&self, ctx: &egui::Context) -> bool { low(ctx) && self.source_known(ctx) }

    /// The same, whatever height there is (the wizard's: its room is the stage's).
    pub(super) fn source_known(&self, ctx: &egui::Context) -> bool {
        self.supcom.checking().is_none() && self.supcom.folder_error.is_none()
            && self.supcom.found().is_some_and(|found| found.install.is_some() && found.picked_gone.is_none() && found.error.is_none())
            && !ctx.data(|d| d.get_temp(source_shown())).unwrap_or(false)
    }

    /// The folder's mark that shows where the game is, and which copy of it is used, where there is no height to
    /// say so all the time; and puts it away again.
    pub(super) fn source_mark(&mut self, ui: &mut Ui) {
        let Some(game) = self.supcom.found().and_then(|found| found.install.clone()) else { return };
        let about = [game.root.display().to_string().as_str(), t("Choose the folder Supreme Commander: Forged Alliance is installed in.")].join("\n\n");
        if widgets::mark_button_about(ui, widgets::Glyph::Folder, 26.0, t("CHANGE FOLDER…"), &about).clicked() {
            let shown: bool = ui.data(|d| d.get_temp(source_shown())).unwrap_or(false);
            ui.data_mut(|d| d.insert_temp(source_shown(), !shown));
        }
    }

    /// The factions' tab: what it does, where the game is, and its four factions to choose from, each its commander before
    /// its gate; while they are made, their units coming through it.
    fn factions_body(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let importing = self.supcom.factions.importing();
        intro(ui, t("Its four factions, each a side to play, made from your own copy of the game."), t("Supreme Commander: Forged Alliance's four factions, made into TA Reborn units from your own copy of the game to play in skirmish, against each other and TA's own: every unit and building with the game's own model, paint and numbers, in its faction's build menus."));
        ui.add_space(space::S);
        self.supcom_source(ui, actions);
        let Some(found) = self.supcom.factions.found() else { return };
        if found.install.is_none() || found.factions.is_empty() {
            return;
        }
        ui.add_space(space::S);
        let chosen = self.supcom.factions.chosen_entries();
        let total = found.factions.len();
        let summary = if chosen.is_empty() {
            tf("{total} factions to choose from", &[("total", &total)])
        } else {
            let units: usize = chosen.iter().map(supcom_factions::Entry::units).sum();
            tf("{n} of {total} factions chosen, {units} units, about {size} on the disk", &[("n", &chosen.len()), ("total", &total), ("units", &units), ("size", &supcom::size_text(supcom_factions::size_estimate(&chosen)))])
        };
        let held = importing.then(|| t("Held until the import ends"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.label(RichText::new(summary).color(STEEL));
            if let Some(held) = held {
                ui.label(RichText::new(held).color(WARN));
            }
        });
        // (An older TA Reborn's import, said in words, not only by its UPDATE mark.)
        if found.factions.iter().any(|e| e.state == State::Outdated) {
            ui.add(egui::Label::new(RichText::new(t(supcom::OUTDATED)).color(WARN)).wrap());
        }
        ui.add_space(space::XS);
        // What is said under them: made again, the mod holds the factions chosen only; and once made, it is on, and the
        // units it adds are compared with the other players' online.
        let mut under = Vec::new();
        if found.factions.iter().any(|e| e.state != State::New && !self.supcom.factions.is_chosen(e.side())) {
            under.push((t("The factions not chosen are taken out of the mod when it is made again."), WARN));
        }
        under.push((t("Once made, the factions' mod is on: choose a faction as a player's side when you set up a skirmish. Online, everyone in a battle needs it, made by the same version of TA Reborn; turn it off on the Mods page to join battles without it."), STEEL));
        let width = ui.available_width();
        let said: f32 = under.iter().map(|(words, _)| widgets::wrapped_galley(ui, RichText::new(*words), width).size().y + ui.spacing().item_spacing.y).sum();
        let room = ui.available_height() - said - space::S - ui.spacing().item_spacing.y - 1.0;
        if !(importing && self.stage_alone(ui, room, |app, _| app.making_shown(Tab::Factions))) {
            self.faction_cards(ui, &found.factions, held, room);
        }
        ui.add_space(space::S);
        for (words, colour) in under {
            ui.add(egui::Label::new(RichText::new(words).color(colour)).wrap());
        }
    }

    /// The factions side by side in `room` (two in a row, or one, in a narrow window), each a switch for its box.
    fn faction_cards(&mut self, ui: &mut Ui, factions: &[supcom_factions::Entry], held: Option<&'static str>, room: f32) {
        let width = ui.available_width();
        let columns = [4, 2, 1].map(|columns| columns.min(factions.len().max(1))).into_iter().find(|&columns| width >= columns as f32 * (FACTION_LEAST + GAP) - GAP).unwrap_or(1);
        let across = ((width - GAP * (columns - 1) as f32) / columns as f32).floor().max(1.0);
        let tiles: Vec<Tile> = factions.iter().map(|entry| self.faction_tile(entry, held)).collect();
        let words = tiles.iter().map(|tile| tile_words(ui, tile, across, Said::ALL).0).fold(0.0, f32::max).ceil();
        let rows = factions.len().div_ceil(columns) as f32;
        let tall = ((room - ROWS_APART * (rows - 1.0)) / rows - words).min(across * 1.6).max(FACTION_LOW).floor();
        let stride = vec2(across + GAP, tall + words + ROWS_APART);
        let origin = ui.cursor().min.round();
        for (i, (tile, entry)) in tiles.iter().zip(factions).enumerate() {
            let whole = Rect::from_min_size(origin + stride * vec2((i % columns) as f32, (i / columns) as f32), vec2(across, tall + words));
            let picture = Rect::from_min_size(whole.min, vec2(across, tall));
            let words = Rect::from_min_max(egui::pos2(whole.left(), picture.bottom() + LINE_GAP), whole.max);
            if self.part_tile(ui, tile, whole, picture, words, Said::ALL).0 {
                let on = !self.supcom.factions.is_chosen(entry.side());
                self.supcom.factions.choose(entry.side(), on);
            }
        }
        ui.allocate_rect(Rect::from_min_size(origin, vec2(width, rows * stride.y - ROWS_APART)), Sense::hover());
    }

    /// A faction: its commander's picture with its box in it, its units by kind, and whether it was imported before.
    fn faction_tile(&self, entry: &supcom_factions::Entry, held: Option<&'static str>) -> Tile {
        let side = entry.side();
        let units = tf("{n} units", &[("n", &entry.units())]);
        let kinds = tf("{buildings} buildings · {land} land · {air} air · {naval} naval", &[("buildings", &entry.buildings), ("land", &entry.land), ("air", &entry.air), ("naval", &entry.naval)]);
        let state = entry.state.label().map(|label| (t(label), if entry.state == State::Imported { GREEN } else { WARN }));
        let spoken = match state {
            Some((state, _)) => tf("{side}, {units}, {kinds}, {state}", &[("side", &side), ("units", &units), ("kinds", &kinds), ("state", &state)]),
            None => tf("{side}, {units}, {kinds}", &[("side", &side), ("units", &units), ("kinds", &kinds)]),
        };
        let ticked = self.supcom.factions.is_chosen(side);
        Tile {
            side: Some(side),
            raised: if ticked { Raised::WHOLE } else { Raised::DARK },
            state,
            words: vec![(units, TEXT), (kinds, STEEL)],
            pick: Some(TileBox { ticked, held: held.map(str::to_string), spoken }),
            ..Tile::of(Tab::Factions)
        }
    }

    /// The music's tab: what it does, where the game is, and its soundtrack's tracks by their
    /// parts (it is made whole: nothing to choose).
    fn music_body(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        intro(ui, t("Its soundtrack, made from your own copy of the game."), t("Supreme Commander: Forged Alliance's soundtrack, made into TA Reborn's music from your own copy of the game: its menu theme, building and battle themes, briefings and films, each track a lossless file."));
        ui.add_space(space::S);
        self.supcom_source(ui, actions);
        let Some(found) = self.supcom.music.found() else { return };
        if found.install.is_none() || found.tracks.is_empty() {
            return;
        }
        ui.add_space(space::S);
        // How many, how long, and what they take; whether they are in already.
        let minutes = (found.seconds() / 60.0).round() as u64;
        let summary = tf("{n} tracks, {minutes} minutes: about {size} on the disk", &[("n", &found.tracks.len()), ("minutes", &minutes), ("size", &supcom::size_text(supcom_music::size_estimate(&found.tracks)))]);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.label(RichText::new(summary).color(STEEL));
            if let Some(label) = found.state.label() {
                widgets::tag(ui, label, if found.state == State::Imported { GREEN } else { WARN });
            }
        });
        // (An older TA Reborn's import, said in words, not only by its UPDATE mark.)
        if found.state == State::Outdated {
            ui.add(egui::Label::new(RichText::new(t(supcom::OUTDATED)).color(WARN)).wrap());
        }
        // Its menu theme, to see and to hear; while it is made, the track in hand.
        let theme = found.tracks.iter().find(|track| track.part == ta_supcom::soundtrack::Part::Menu).map(|track| (supcom_music::track_name(track), clock(track.seconds)));
        self.stage_alone(ui, (ui.available_height() - UNDER_THEME).clamp(ALONE, THEME), |app, _| {
            if app.supcom.music.importing() {
                return app.making_shown(Tab::Music);
            }
            let (title, end) = theme.unwrap_or_default();
            Shown { scene: Scene::Part(Tab::Music), caption: Caption { title, end, ..Default::default() }, part: None }
        });
        // The tracks by their parts: a heading each, the tracks under it, up to three in a row.
        let width = ui.available_width();
        let columns = (((width + TRACK_GAP) / (TRACK + TRACK_GAP)).floor() as usize).clamp(1, 3);
        let cell = ((width - TRACK_GAP * (columns - 1) as f32) / columns as f32).max(1.0);
        for part in ta_supcom::soundtrack::Part::ALL {
            let tracks: Vec<&ta_supcom::soundtrack::Track> = found.tracks.iter().filter(|track| track.part == part).collect();
            if tracks.is_empty() {
                continue;
            }
            ui.add_space(space::XS);
            ui.label(widgets::caption(supcom_music::part_label(part)));
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = vec2(TRACK_GAP, 0.0);
                for row in tracks.chunks(columns) {
                    ui.horizontal(|ui| {
                        for track in row {
                            track_line(ui, &supcom_music::track_name(track), track.seconds, cell);
                        }
                    });
                }
            });
        }
        ui.add_space(space::S);
        // (Made, the mod is on, and the game's SOUNDTRACK chooses whose music plays.)
        ui.add(egui::Label::new(RichText::new(t("Once made, the music's mod is on, and SOUNDTRACK goes from TA to FORGED ALLIANCE (back to TA once the mod is turned off): in Settings, Sound, it plays Total Annihilation's music, Forged Alliance's, both, or by side (Forged Alliance's while you command one of its factions). The jukebox lists its tracks. Online, the other players need not have it.")).color(STEEL)).wrap());
    }

    /// The menus' tab: what it does, where the game is, and what the copy has of the look: its film, the light each
    /// side's panels are in, and its pictures (the first few; it is made whole: nothing to choose).
    fn menus_body(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        intro(ui, t("Its look for TA Reborn's menus and battles, made from your own copy of the game."), t("Supreme Commander: Forged Alliance's look for the game itself (this launcher keeps its own), made from your own copy of it: the film behind its main menu, its panels and buttons in each faction's light, its lettering, its pictures, its interface sounds and its menu music. The menus and the battle keep their layout."));
        ui.add_space(space::S);
        self.supcom_source(ui, actions);
        let Some(found) = self.supcom.menus.found() else { return };
        let (Some(_), Some(contents)) = (&found.install, &found.contents) else { return };
        ui.add_space(space::S);
        // What it holds, and whether it is in already.
        let summary = tf("{pictures} pictures, {sounds} interface sounds, the menu music: about {size} on the disk", &[("pictures", &contents.pictures.len()), ("sounds", &contents.sounds.len()), ("size", &supcom::size_text(supcom_menus::SIZE))]);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.label(RichText::new(summary).color(STEEL));
            if let Some(label) = found.state.label() {
                widgets::tag(ui, label, if found.state == State::Imported { GREEN } else { WARN });
            }
        });
        // (An older TA Reborn's import, said in words, not only by its UPDATE mark.)
        if found.state == State::Outdated {
            ui.add(egui::Label::new(RichText::new(t(supcom::OUTDATED)).color(WARN)).wrap());
        }
        // Its film, as it is behind the menus: as large as what stands under it leaves it (as high as that was last
        // frame), up to the whole of it.
        let words = supcom_menus::detail(contents);
        let (ctx, kept) = (ui.ctx().clone(), egui::Id::new("supcom_menus_under"));
        let under = ctx.data(|d| d.get_temp::<f32>(kept)).unwrap_or(120.0);
        let tall = (ui.available_height() - under).min(ui.available_width() * FILM).max(ALONE).floor();
        self.stage_alone(ui, tall, |app, _| {
            if app.supcom.menus.importing() {
                return app.making_shown(Tab::Menus);
            }
            Shown { scene: Scene::Part(Tab::Menus), caption: Caption { words, ..Default::default() }, part: None }
        });
        let foot = ui.cursor().top();
        // The light each side's panels are in, with the sides it is for.
        let lights = supcom_menus::lights(contents);
        if !lights.is_empty() {
            ui.add_space(space::XS);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(18.0, 4.0);
                ui.label(widgets::caption("EACH SIDE'S LIGHT"));
                for (sides, colour) in lights {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 12.0), Sense::hover());
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, colour);
                        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                        ui.label(RichText::new(sides).color(TEXT));
                    });
                }
            });
        }
        // The pictures behind the menus, where the copy has no film: as many as fit in a row.
        if !contents.film {
            ui.add_space(space::XS);
            ui.label(widgets::caption("PICTURES"));
            let side = supcom_menus::PICTURE_WIDTH;
            let fit = (((ui.available_width() + GAP) / (side + GAP)).floor() as usize).max(1);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                ui.horizontal_wrapped(|ui| {
                    for name in contents.pictures.iter().take(supcom_menus::PICTURES_SHOWN.min(fit)) {
                        let (rect, _) = ui.allocate_exact_size(vec2(side, side * 0.75), Sense::hover());
                        match self.supcom.menus.texture(ui.ctx(), name) {
                            Some(texture) => {
                                ui.painter().image(texture.id(), rect, cover(&texture, rect), Color32::WHITE);
                            }
                            None => {
                                ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(120));
                            }
                        }
                        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, STEEL.gamma_multiply(0.5)), StrokeKind::Inside);
                    }
                });
            });
        }
        ui.add_space(space::XS);
        // (Made, the mod is on, and the game's MENU THEME chooses it.)
        ui.add(egui::Label::new(RichText::new(t("Once made, MENU THEME goes to FORGED ALLIANCE: change it in Settings, Interface, or turn the mod off. In battle the panels and buttons are in your side's light. Online, the other players need not have it.")).color(STEEL)).wrap());
        let took = (ui.min_rect().bottom() - foot + ui.spacing().item_spacing.y).ceil();
        if (took - under).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(kept, took));
            ctx.request_repaint();
        }
    }

    /// Where the game is (or that it was not found, or could not be looked for) as the tab shown
    /// found it, and on the maps' tab the player's own maps' folders.
    fn supcom_source(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let tab = self.supcom.tab;
        self.supcom_source_of(ui, actions, tab, tab == Tab::Maps);
    }

    /// Where the game is as the tab `tab`'s look found it (the wizard's, as the maps' did), and
    /// with `maps` the player's own maps' folders.
    pub(super) fn supcom_source_of(&mut self, ui: &mut Ui, actions: &mut Vec<Action>, tab: Tab, maps: bool) {
        let (looking, failed, source) = match tab {
            Tab::Maps => {
                let found = self.supcom.found().unwrap_or_default();
                (self.supcom.scanning() && self.supcom.look.found.is_none(), self.supcom.look.failed, Source { copies: found.copies.clone(), install: found.install.clone(), picked_gone: found.picked_gone.clone(), error: found.error.clone() })
            }
            Tab::Factions => {
                let found = self.supcom.factions.found().unwrap_or_default();
                (self.supcom.factions.scanning() && self.supcom.factions.look.found.is_none(), self.supcom.factions.look.failed, Source { copies: found.copies.clone(), install: found.install.clone(), picked_gone: found.picked_gone.clone(), error: found.error.clone() })
            }
            Tab::Music => {
                let found = self.supcom.music.found().unwrap_or_default();
                (self.supcom.music.scanning() && self.supcom.music.look.found.is_none(), self.supcom.music.look.failed, Source { copies: found.copies.clone(), install: found.install.clone(), picked_gone: found.picked_gone.clone(), error: found.error.clone() })
            }
            Tab::Menus => {
                let found = self.supcom.menus.found().unwrap_or_default();
                (self.supcom.menus.scanning() && self.supcom.menus.look.found.is_none(), self.supcom.menus.look.failed, Source { copies: found.copies.clone(), install: found.install.clone(), picked_gone: found.picked_gone.clone(), error: found.error.clone() })
            }
        };
        if looking {
            widgets::busy_line(ui, match tab {
                Tab::Maps => t("Looking for Supreme Commander: Forged Alliance…"),
                Tab::Factions => t("Looking for Supreme Commander: Forged Alliance and its units…"),
                Tab::Music => t("Looking for Supreme Commander: Forged Alliance and its music…"),
                Tab::Menus => t("Looking for Supreme Commander: Forged Alliance and its interface…"),
            });
            return;
        }
        let found = &source;
        // (The copy in use is not changed while any tab's import reads it, nor while a folder
        // chosen is looked through.)
        let held = self.supcom.any_importing().then(|| t("Held until the import ends"));
        let checking = self.supcom.checking().map(|dir| dir.to_path_buf());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(widgets::caption("FORGED ALLIANCE"));
            if found.copies.len() > 1 {
                // (More than one copy found: each a switch, the one in use lit. Their maps make
                // the same TA maps.)
                for copy in &found.copies {
                    let on = found.install.as_ref().is_some_and(|game| ta_supcom::install::same_folder(&game.root, &copy.root));
                    let chip = ui.add_enabled_ui(held.is_none() && checking.is_none(), |ui| widgets::chip(ui, store_label(copy.store), on)).inner;
                    let chip = match held { Some(why) => chip.disabled_tip(why), None => chip.hover_tip(copy.root.display().to_string()) };
                    if chip.clicked() && !on {
                        actions.push(Action::SupcomUse(copy.root.clone()));
                    }
                }
            } else if let Some(store) = found.install.as_ref().and_then(|game| game.store.name()) {
                widgets::tag(ui, store, GREEN);
            }
            let label = if found.install.is_some() { n("CHANGE FOLDER…") } else { n("CHOOSE FOLDER…") };
            let button = ActionButton::secondary(label).height(24.0);
            if let Some(game) = &found.install {
                let room = ui.available_size_before_wrap().x - button.width_in(ui) - 8.0;
                folder_line(ui, &game.root, if room < 90.0 { ui.max_rect().width() } else { room });
            }
            let button = ui.add_enabled(held.is_none() && checking.is_none(), button);
            let button = match held { Some(why) => button.disabled_tip(why), None => button.hover_tip(t("Choose the folder Supreme Commander: Forged Alliance is installed in.")) };
            if button.clicked() {
                actions.push(Action::SupcomBrowse);
            }
        });
        if let Some(dir) = &checking {
            widgets::busy_line(ui, &tf("Looking through {folder}…", &[("folder", &dir.display())]));
        }
        match &found.install {
            Some(_) => {}
            None if failed => {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Label::new(RichText::new(t("Looking for the game failed.")).color(WARN)).wrap());
                    if ui.add(ActionButton::secondary("LOOK AGAIN").height(26.0)).hover_tip(t("Look for Supreme Commander: Forged Alliance again.")).clicked() {
                        actions.push(Action::SupcomLookAgain);
                    }
                });
            }
            None if checking.is_none() => game_needed(ui, actions),
            None => {}
        }
        if let Some(gone) = &found.picked_gone {
            ui.add(egui::Label::new(RichText::new(tf("The folder chosen before, {folder}, no longer holds the game: the copy found is used meanwhile.", &[("folder", &gone.display())])).color(WARN)).wrap());
        }
        if let Some(error) = &self.supcom.folder_error {
            ui.add(egui::Label::new(RichText::new(error).color(RED)).wrap());
        }
        if let Some(error) = &found.error {
            ui.add(egui::Label::new(RichText::new(error).color(RED)).wrap());
        }
        if !maps {
            return;
        }
        let found = self.supcom.found().unwrap_or_default();
        if found.install.is_some() {
            for folder in &found.own_folders {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(widgets::caption("YOUR OWN MAPS"));
                    folder_line(ui, folder, ui.available_width());
                });
            }
            // (What could not be read is said, each with why: it is not listed.)
            if !found.skipped.is_empty() {
                let header = if found.skipped.len() == 1 { t("1 map could not be read").to_string() } else { tf("{n} maps could not be read", &[("n", &found.skipped.len())]) };
                ui.collapsing(RichText::new(header).color(WARN), |ui| {
                    egui::ScrollArea::vertical().id_salt("supcom_skipped").max_height(SKIPPED_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
                        for line in &found.skipped {
                            ui.add(egui::Label::new(RichText::new(line).color(WARN)).wrap());
                        }
                    });
                });
            }
        }
    }

    /// The maps to choose from (those `listed`, by their place among those `found`), their pictures in rows
    /// `row_height` tall, the list `height` tall: only the rows in sight are drawn, and one past either edge, for
    /// the keys (and a pad) to reach and bring into sight.
    fn supcom_list(&mut self, ui: &mut Ui, found: &supcom::Found, listed: &[usize], height: f32, row_height: f32) {
        // (As many in a row as fit beside the scroll lane.)
        let width = (ui.available_width() - ta_ui::scroll::LANE).max(1.0);
        let columns = (((width + GAP) / (CARD + GAP)).floor() as usize).max(1);
        let rows = listed.len().div_ceil(columns);
        let pitch = row_height + GAP;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            let mut area = ScrollArea::vertical().id_salt("supcom_maps").max_height(height).min_scrolled_height(height).auto_shrink([false, true]);
            // (Its rows a little taller or lower than they were, as its room is, the list stands at the row
            // it stood at: by its points alone it went on a row in ten. Searched afresh, it starts at its top.)
            let kept = egui::Id::new("supcom_maps_pitch");
            let last: Option<(f32, egui::Id, String)> = ui.data(|d| d.get_temp(kept));
            if let Some((was, list, query)) = last {
                if query != self.supcom.query {
                    area = area.vertical_scroll_offset(0.0);
                } else if was != pitch && let Some(state) = egui::scroll_area::State::load(ui.ctx(), list) {
                    area = area.vertical_scroll_offset(state.offset.y * pitch / was);
                }
            }
            // (The boxes drawn, for the arrows. A row one of them takes the keys in comes into sight whole,
            // with the gap after it, so that the list still ends between two.)
            let mut drawn: Vec<library::Drawn> = Vec::new();
            let shown = ta_ui::scroll::show_list(ui, area, ta_ui::scroll::Behind::Plate, 0.0, |ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                let top = ui.max_rect().top();
                let view = ui.clip_rect();
                let first = (((view.min.y - top) / pitch).floor().max(0.0) as usize).saturating_sub(1).min(rows);
                let last = ((((view.max.y - top) / pitch).ceil().max(0.0) as usize) + 1).min(rows);
                ui.set_height((rows as f32 * pitch - GAP).max(0.0));
                let band = Rect::from_x_y_ranges(ui.max_rect().x_range(), (top + first as f32 * pitch)..=(top + last.max(first) as f32 * pitch));
                ui.scope_builder(UiBuilder::new().max_rect(band), |ui| {
                    let card = ((ui.available_width() - GAP * (columns - 1) as f32) / columns as f32).max(1.0);
                    for row in first..last {
                        ui.horizontal(|ui| {
                            for (at, entry) in listed.iter().enumerate().skip(row * columns).take(columns).filter_map(|(at, &of)| Some((at, found.maps.get(of)?))) {
                                let boxed = self.supcom_map(ui, entry, vec2(card, row_height));
                                drawn.push((at, boxed.id, boxed.rect));
                            }
                        });
                    }
                    library::arrows(ui, &drawn, || (0..rows).map(|row| (row * columns, (listed.len() - row * columns).min(columns))).collect());
                });
            });
            ui.data_mut(|d| d.insert_temp(kept, (pitch, shown.id, self.supcom.query.clone())));
        });
    }

    /// A map of the list: the game's picture of it, its name, size and players over its foot, its box in the
    /// corner (a click anywhere on it ticks it) and whether it was imported before. Its box, which alone takes
    /// the keys, named with all it says.
    fn supcom_map(&mut self, ui: &mut Ui, entry: &supcom::Entry, size: egui::Vec2) -> Response {
        let name = entry.scenario.name.as_str();
        let detail = supcom::facts(entry);
        let mark = entry.state.label().map(|label| (t(label), if entry.state == State::Imported { GREEN } else { WARN }));
        let spoken = match mark {
            Some((mark, _)) => tf("{name}, {detail}, {state}", &[("name", &name), ("detail", &detail), ("state", &mark)]),
            None => tf("{name}, {detail}", &[("name", &name), ("detail", &detail)]),
        };
        let mut chosen = self.supcom.is_chosen(&entry.folder);
        let texture = self.supcom.texture(ui.ctx(), &entry.folder);
        let (_, rect) = ui.allocate_space(size);
        // (All it takes, or nothing: cut at the list's foot it is left out, and it comes into sight whole as its
        // box takes the keys.)
        ta_ui::scroll::keep_together(ui, rect);
        let id = egui::Id::new(("supcom_map", &entry.folder));
        let response = ui.interact(rect, id, Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            chosen = !chosen;
            self.supcom.choose(&entry.folder, chosen);
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
        }
        let hot = response.hovered();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(150));
        if let Some(texture) = &texture {
            painter.image(texture.id(), rect, cover(texture, rect), Color32::from_gray(if hot || chosen { 255 } else { 222 }));
        }
        // Its words over the foot of the picture, dark enough behind them for any picture.
        let room = (rect.width() - 16.0).max(1.0);
        let facts = widgets::fitted_galley(ui, |size| RichText::new(&detail).font(body(size)).color(TEXT), 11.5, room, 0.8);
        let title = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)).color(TEXT_BRIGHT), 13.5, room, 0.8);
        let foot = rect.bottom() - 6.0;
        let top = foot - facts.size().y - title.size().y;
        let shade = Rect::from_min_max(egui::pos2(rect.left(), top - 5.0), rect.max);
        widgets::gradient_v(&painter, Rect::from_min_max(egui::pos2(rect.left(), shade.top() - 20.0), shade.right_top()), Color32::TRANSPARENT, Color32::from_black_alpha(184));
        widgets::gradient_v(&painter, shade, Color32::from_black_alpha(184), Color32::from_black_alpha(214));
        painter.galley(egui::pos2(rect.left() + 8.0, foot - facts.size().y), facts, TEXT);
        painter.galley(egui::pos2(rect.left() + 8.0, top), title, TEXT_BRIGHT);
        if let Some((mark, colour)) = mark {
            state_mark(ui, rect, mark, colour);
        }
        let (width, rim) = if chosen { (2.0, LIVE) } else if hot { (1.0, TEXT) } else { (1.0, STEEL.gamma_multiply(0.5)) };
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(width, rim), StrokeKind::Inside);
        // The box, on a dark plate of its own.
        let at = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(20.0, 20.0));
        painter.rect_filled(at.expand(3.0), CornerRadius::ZERO, Color32::from_black_alpha(150));
        let mut child = ui.new_child(UiBuilder::new().id(id.with("box")).max_rect(at));
        let boxed = widgets::check_box_named(&mut child, &mut chosen, &spoken);
        if boxed.changed() {
            self.supcom.choose(&entry.folder, chosen);
        }
        // (The keys at its box are at all of it.)
        widgets::focus_ring(ui, &boxed, rect.shrink(4.0));
        let description = entry.scenario.description.trim();
        if !description.is_empty() {
            response.on_hover_text(description);
        }
        boxed
    }

    /// The question before an import takes the place of another mod of its id (one an import did
    /// not make): REPLACE AND IMPORT, or KEEP.
    pub(crate) fn supcom_replace_dialog(&mut self, ctx: &egui::Context) {
        let Some((_, copy)) = self.supcom.confirm_replace.clone() else { return };
        let version = super::version_shown(&copy.version);
        let mut replace = false;
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 560.0);
        let response = ta_ui::panel::modal(ctx, "launcher_supcom_replace", Panel::new("REPLACE THIS MOD?").exit(Exit::Close).width(width).max_height((ctx.content_rect().height() - 24.0).max(1.0)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let text = tf("Another mod, {name} (version {version}), is installed under the id this import uses: importing would take its place and remove its files.", &[("name", &copy.name), ("version", &version)]);
            ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(copy.path.display().to_string()).font(mono(12.0)).color(STEEL)).wrap());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                replace = ui.add(ActionButton::danger("REPLACE AND IMPORT")).clicked();
                if ui.add(ActionButton::primary("KEEP")).clicked() {
                    self.supcom.confirm_replace = None;
                }
            });
        });
        if replace {
            self.push(Action::SupcomReplace);
        } else if response.exit {
            self.supcom.confirm_replace = None;
        }
    }
}

/// A card to choose a part of the wizard by: a click anywhere on it ticks its box; only the box takes the keys, named
/// with all the card says. Whether it was ticked or unticked, and its box.
pub(super) fn pick_card(ui: &mut Ui, pick: &Pick<'_>, chosen: &mut bool) -> (bool, Response) {
    // Its words first: its title, cut to its room, and its lines wrapped under it, which make the card as tall as they
    // need.
    let text_left = 38.0 + pick.picture_side + 12.0;
    let room = (pick.width - text_left - 8.0).max(1.0);
    let galley = |words: &str, font: egui::FontId, colour: Color32, mode: egui::TextWrapMode| egui::WidgetText::from(RichText::new(words).font(font).color(colour)).into_galley(ui, Some(mode), room, egui::TextStyle::Body);
    let title = galley(pick.title, strong(15.0), TEXT_BRIGHT, egui::TextWrapMode::Truncate);
    let lines: Vec<_> = pick.lines.iter().map(|(words, colour)| (galley(words, body(12.5), *colour, egui::TextWrapMode::Wrap), *colour)).collect();
    let tall = title.size().y + 4.0 + lines.iter().map(|(line, _)| line.size().y).sum::<f32>();
    let (_, rect) = ui.allocate_space(vec2(pick.width, pick.height.max(tall + 12.0)));
    // (All it takes, its plate painted or not: cut at a list's foot, a card is left out, and one that
    // showed only its picture and words was as the pointer came to it. And it comes into sight whole as
    // its box takes the keys.)
    ta_ui::scroll::keep_together(ui, rect);
    let response = ui.interact(rect, pick.id, Sense::CLICK);
    let free = pick.held.is_none();
    let painter = ui.painter_at(rect);
    if (response.hovered() && free) || *chosen {
        painter.rect(rect, CornerRadius::ZERO, if *chosen { LIVE.gamma_multiply(0.08) } else { Color32::from_white_alpha(6) }, Stroke::new(1.0, if *chosen { LIVE.gamma_multiply(0.5) } else { STEEL.gamma_multiply(0.3) }), StrokeKind::Inside);
    }
    // The box.
    let mut child = ui.new_child(UiBuilder::new().id(pick.id.with("box")).max_rect(Rect::from_min_size(rect.min + vec2(8.0, (rect.height() - 20.0) / 2.0), vec2(20.0, 20.0))));
    let boxed = child.add_enabled_ui(free, |ui| widgets::check_box_named(ui, chosen, pick.spoken)).inner;
    let toggled = boxed.changed();
    let boxed = match pick.held {
        Some(why) => boxed.disabled_tip(why),
        None => boxed,
    };
    // The picture, or its glyph.
    let picture = Rect::from_min_size(rect.min + vec2(38.0, (rect.height() - pick.picture_side) / 2.0), vec2(pick.picture_side, pick.picture_side));
    match &pick.picture {
        Some(texture) => {
            painter.image(texture.id(), picture, super::getmods::square_uv(texture), Color32::WHITE);
        }
        None => {
            painter.rect_filled(picture, CornerRadius::ZERO, Color32::from_black_alpha(120));
            if let Some(glyph) = pick.glyph {
                widgets::paint_glyph(&painter, glyph, picture.center(), pick.picture_side / 22.0, STEEL);
            }
        }
    };
    painter.rect_stroke(picture, CornerRadius::ZERO, Stroke::new(1.0, STEEL.gamma_multiply(0.5)), StrokeKind::Inside);
    // The words, all of them in the card's middle.
    let text_x = rect.left() + text_left;
    let mut y = rect.top() + ((rect.height() - tall) / 2.0).max(4.0);
    painter.galley(egui::pos2(text_x, y), title.clone(), TEXT_BRIGHT);
    y += title.size().y + 4.0;
    for (line, colour) in lines {
        let height = line.size().y;
        painter.galley(egui::pos2(text_x, y), line, colour);
        y += height;
    }
    let response = match pick.held {
        Some(why) => response.hover_tip(why),
        None => response,
    };
    if response.clicked() && free {
        *chosen = !*chosen;
        return (true, boxed);
    }
    (toggled, boxed)
}

/// Whether the window leaves the dialog little height ([`LOW`]).
pub(super) fn low(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() < LOW
}

fn source_shown() -> egui::Id {
    egui::Id::new("supcom_source_shown")
}

/// The maps' list's height for `room`, and its rows': as many rows as fit near a card's own
/// height, sharing the room between them (each a little shorter or taller, within bounds), so the
/// list ends on a row's edge with no band of empty room under it. Each with the gap after it: come to
/// rest in the gap over a row, the list ends in the gap under another.
fn list_size(room: f32) -> (f32, f32) {
    let rows = (room / (ROW + GAP)).round().max(if room >= 2.0 * (ROW_TWO + GAP) { 2.0 } else { 1.0 });
    let row = (room / rows - GAP).clamp(ROW_SHORTEST, ROW_TALLEST);
    (rows * (row + GAP), row)
}

/// What an import under way is doing, as said under its rail.
pub(super) fn progress_words(tab: Tab, p: &supcom::Progress, stopping: bool) -> String {
    match (tab, p.phase) {
        (Tab::Maps, Phase::Reading) => t("Reading Total Annihilation's and the game's files…").to_string(),
        (_, Phase::Making) if p.current.is_empty() && !stopping && tab != Tab::Menus => {
            let mut reading = p.clone();
            reading.phase = Phase::Reading;
            progress_words(tab, &reading, stopping)
        }
        (Tab::Maps, Phase::Making) if stopping => tf("Stopping once {map} is made ({i} of {n})…", &[("map", &p.current), ("i", &p.number()), ("n", &p.total)]),
        (Tab::Maps, Phase::Making) => tf("Making {map} ({i} of {n})…", &[("map", &p.current), ("i", &p.number()), ("n", &p.total)]),
        (Tab::Maps, Phase::Installing) => t("Installing the maps made…").to_string(),
        (Tab::Factions, Phase::Reading) => t("Reading the game's units…").to_string(),
        (Tab::Factions, Phase::Making) if stopping => t("Stopping: nothing is installed, and the factions stay as they were…").to_string(),
        (Tab::Factions, Phase::Making) => tf("Making {unit} ({i} of {n})…", &[("unit", &p.current), ("i", &p.number()), ("n", &p.total)]),
        (Tab::Factions, Phase::Installing) => t("Installing the factions…").to_string(),
        (Tab::Music, Phase::Reading) => t("Reading the game's music…").to_string(),
        (Tab::Music, Phase::Making) if stopping => t("Stopping: nothing is installed, and the music stays as it was…").to_string(),
        (Tab::Music, Phase::Making) => tf("Making {track} ({i} of {n})…", &[("track", &p.current), ("i", &p.number()), ("n", &p.total)]),
        (Tab::Music, Phase::Installing) => t("Installing the music…").to_string(),
        (Tab::Menus, Phase::Reading) => t("Reading the game's interface…").to_string(),
        (Tab::Menus, Phase::Making) if stopping => t("Stopping: nothing is installed, and the menus stay as they were…").to_string(),
        (Tab::Menus, Phase::Making) => tf("Making the menus' look ({i} of {n})…", &[("i", &p.number()), ("n", &p.total)]),
        (Tab::Menus, Phase::Installing) => t("Installing the menus' look…").to_string(),
    }
}

/// A track of the soundtrack in the music's list: its name, and how long it plays at the right,
/// `width` wide.
fn track_line(ui: &mut Ui, name: &str, seconds: f64, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, TRACK_ROW), Sense::hover());
    let painter = ui.painter_at(rect);
    let length = egui::WidgetText::from(RichText::new(clock(seconds)).font(mono(12.0)).color(STEEL)).into_galley(ui, Some(egui::TextWrapMode::Extend), width, egui::TextStyle::Body);
    let room = (width - length.size().x - 12.0).max(1.0);
    let title = egui::WidgetText::from(RichText::new(name).font(body(13.0)).color(TEXT)).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body);
    painter.galley(egui::pos2(rect.left(), rect.center().y - title.size().y / 2.0), title, TEXT);
    let at = egui::pos2(rect.right() - length.size().x - 4.0, rect.center().y - length.size().y / 2.0);
    painter.galley(at, length, STEEL);
}

/// How long a track plays, as minutes and seconds ("4:02").
fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0).round() as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// The tab's import under way (map by map, unit by unit), or the button to start one, and what
/// the last came to; CLOSE either way, and why IMPORT cannot be pressed, in words beside it.
fn supcom_footer(ui: &mut Ui, footer: &Footer, asked: &mut Asked) {
    ui.spacing_mut().item_spacing.y = 6.0;
    let maps = footer.tab == Tab::Maps;
    if footer.importing {
        let p = &footer.progress;
        let installing = p.phase == Phase::Installing;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 10.0), Sense::hover());
        ta_ui::progress::paint(ui, rect, p.fraction(), true);
        ui.label(RichText::new(progress_words(footer.tab, p, footer.stopping)).color(TEXT));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let label = match (maps, footer.stopping) {
                (_, true) => n("STOPPING…"),
                (true, false) if p.phase == Phase::Making => n("STOP AFTER THIS MAP"),
                _ => n("STOP"),
            };
            let tip = match footer.tab {
                Tab::Maps => t("The maps made so far are kept."),
                Tab::Factions => t("Nothing is installed: the factions stay as they were."),
                Tab::Music => t("Nothing is installed: the music stays as it was."),
                Tab::Menus => t("Nothing is installed: the menus stay as they were."),
            };
            let stop = ui.add_enabled(!installing && !footer.stopping, ActionButton::secondary(label)).hover_tip(tip);
            let stop = if installing { stop.disabled_tip(t("Installing cannot be stopped.")) } else { stop };
            if stop.clicked() {
                asked.actions.push(match footer.tab {
                    Tab::Maps => Action::SupcomStop,
                    Tab::Factions => Action::SupcomFactionsStop,
                    Tab::Music => Action::SupcomMusicStop,
                    Tab::Menus => Action::SupcomMenusStop,
                });
            }
            if ui.add(ActionButton::secondary("CLOSE")).hover_tip(t("The import goes on with this closed.")).clicked() {
                asked.close = true;
            }
            let note = if installing { t("Installing cannot be stopped; it goes on with this closed.") } else { t("The import goes on with this closed: the launcher's footer shows how far it has got.") };
            ui.add(egui::Label::new(RichText::new(note).color(STEEL)).wrap());
        });
        return;
    }
    // What the last import came to: beside the buttons, in the place of what is said there while there is nothing to
    // do; over them where there is more to say (what could not be made, why it cannot be made now).
    let idle = footer.listed && footer.blocked.is_none() && !footer.off && (footer.chosen == 0 || footer.current);
    let outcome = footer.outcome.as_ref().filter(|(_, _, failed)| failed.is_empty() && idle);
    if let Some((summary, colour, failed)) = footer.outcome.as_ref().filter(|_| outcome.is_none()) {
        ui.add(egui::Label::new(RichText::new(summary).color(*colour)).wrap());
        failed_list(ui, footer.tab, failed, "supcom_failed");
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if footer.listed {
            let (label, tip, none) = match footer.tab {
                Tab::Maps => (n("IMPORT MAPS"), t("Makes the chosen maps into TA Reborn maps, in a map pack of their own, turned on once made: the smallest in seconds, the largest in about a minute each on a fast computer."), t("Choose the maps to import.")),
                Tab::Factions => (n("IMPORT FACTIONS"), t("Makes the chosen factions into a mod of TA Reborn units, turned on once made. All four take about half a minute on a fast computer."), t("Choose the factions to import.")),
                Tab::Music => (n("IMPORT MUSIC"), t("Makes the soundtrack into TA Reborn's music, a lossless file a track, in a mod of its own, turned on once made: in seconds on a fast computer."), t("No tracks were found to import.")),
                Tab::Menus => (n("IMPORT MENUS"), t("Makes Forged Alliance's look for the menus into a mod of its own, turned on once made: in a moment on a fast computer."), t("Nothing of the look was found to import.")),
            };
            let why = footer.blocked.or((footer.chosen == 0).then_some(none));
            // (Its mod installed but off: turned on again here, as the Mods page's switch does,
            // not made again.)
            if footer.off && !footer.importing
                && ui.add(ActionButton::primary("TURN ON")).hover_tip(t("Turns its mod on again, as its switch on the Mods page does.")).clicked()
            {
                asked.actions.push(Action::EnableMod(footer.mod_id.into()));
            }
            // (Everything chosen made already, by this TA Reborn: the button makes it again, no
            // longer the way on.)
            let (button, tip) = match (footer.current, footer.tab) {
                (true, Tab::Music) => (ActionButton::secondary("MAKE AGAIN"), t("The soundtrack is imported already, made by this version of TA Reborn: makes its mod again all the same.")),
                (true, Tab::Menus) => (ActionButton::secondary("MAKE AGAIN"), t("The menus' look is imported already, made by this version of TA Reborn: makes its mod again all the same.")),
                (true, _) => (ActionButton::secondary("MAKE AGAIN"), t("The factions chosen are imported already, made by this version of TA Reborn: makes their mod again all the same.")),
                (false, _) if footer.off => (ActionButton::secondary(label), tip),
                (false, _) => (ActionButton::primary(label), tip),
            };
            if ui.add_enabled(why.is_none(), button).hover_tip(tip).disabled_tip(why.unwrap_or_default()).clicked() {
                asked.actions.push(match footer.tab {
                    Tab::Maps => Action::SupcomImport,
                    Tab::Factions => Action::SupcomFactionsImport,
                    Tab::Music => Action::SupcomMusicImport,
                    Tab::Menus => Action::SupcomMenusImport,
                });
            }
            let close = ui.add(ActionButton::secondary("CLOSE"));
            if close.clicked() {
                asked.close = true;
            }
            // (Why IMPORT cannot be pressed, in words: a greyed button takes no keys to say it.)
            let off = footer.off && !footer.importing;
            if off {
                beside_in(ui, t("Imported, but turned off on the Mods page."), WARN, close.rect.height());
            }
            if let Some((summary, colour, _)) = outcome {
                beside_in(ui, summary, *colour, close.rect.height());
            } else if let Some(why) = why {
                beside_in(ui, why, if footer.blocked.is_some() { WARN } else { STEEL }, close.rect.height());
            } else if footer.current && !off {
                beside_in(ui, t("Imported and up to date."), GREEN, close.rect.height());
            } else if let Some(takes) = &footer.takes {
                beside(ui, takes, close.rect.height());
            }
        } else if ui.add(ActionButton::secondary("CLOSE")).clicked() {
            asked.close = true;
        }
    });
}

/// What is chosen takes, beside a row of buttons `tall`: on two lines where one is too short, no taller than they
/// are, so that what stands over them keeps its room (and never on under them, a word by itself).
pub(super) fn beside(ui: &mut Ui, takes: &str, tall: f32) {
    beside_in(ui, takes, STEEL, tall);
}

fn beside_in(ui: &mut Ui, takes: &str, colour: Color32, tall: f32) {
    let room = ui.available_size_before_wrap().x;
    let words = egui::Label::new(RichText::new(takes).color(colour).line_height(Some(tall / 2.0))).wrap();
    if room < 200.0 {
        ui.add(words);
    } else {
        ui.allocate_ui_with_layout(vec2(room, tall), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(words));
    }
}

/// What a tab is for, in a line; all there is to say of it (`long`) under the pointer.
fn intro(ui: &mut Ui, short: &str, long: &str) {
    ui.add(egui::Label::new(RichText::new(short).color(TEXT)).wrap().sense(Sense::hover())).hover_tip(long);
}

/// A folder in a line `room` wide, cut short where it is longer: all of it under the pointer, and for a screen
/// reader.
fn folder_line(ui: &mut Ui, folder: &std::path::Path, room: f32) {
    let path = folder.display().to_string();
    let words = egui::WidgetText::from(RichText::new(&path).font(mono(12.0)).color(TEXT)).into_galley(ui, Some(egui::TextWrapMode::Truncate), room.max(1.0), egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(words.size(), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &path));
    ui.painter().galley(rect.min, words, TEXT);
    response.hover_tip(path);
}

/// What an import of the tab `tab` could not make (each thing's name, and why), folded under a
/// line that counts them, scrolling beyond a few (none: nothing drawn). `list_id` keeps one list's
/// fold and scroll apart from another's of the same tab.
pub(super) fn failed_list(ui: &mut Ui, tab: Tab, failed: &[(String, String)], list_id: &str) {
    if failed.is_empty() {
        return;
    }
    let header = match (tab, failed.len()) {
        (Tab::Maps, 1) => t("1 map could not be made").to_string(),
        (Tab::Maps, n) => tf("{n} maps could not be made", &[("n", &n)]),
        (Tab::Factions, n) => tf("Units that could not be made: {n}", &[("n", &n)]),
        (Tab::Music, n) => tf("Tracks that could not be made: {n}", &[("n", &n)]),
        (Tab::Menus, n) => tf("Parts that could not be made: {n}", &[("n", &n)]),
    };
    egui::CollapsingHeader::new(header).id_salt((list_id, tab.label())).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt((list_id, tab.label(), "list")).max_height(FAILED_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            for (name, why) in failed {
                ui.label(RichText::new(name).font(strong(12.5)).color(TEXT));
                ui.add(egui::Label::new(RichText::new(why).color(WARN)).wrap());
            }
        });
    });
}

/// The game not found (most players have no copy): what the import needs, that nothing of it is
/// downloaded or shipped, where to get it, and LOOK AGAIN for a copy installed since (CHOOSE
/// FOLDER… is in the row above, for one installed elsewhere).
fn game_needed(ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.add_space(space::XS);
    widgets::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new(t(NEEDED)).font(strong(15.0)).color(TEXT_BRIGHT));
        needed_words(ui);
        ui.add_space(space::XS);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            stores_and_look(ui, actions);
        });
    });
}

pub(super) const NEEDED: &str = n("SUPREME COMMANDER: FORGED ALLIANCE NEEDED");

/// What the import needs, and what of it is TA Reborn's.
pub(super) fn needed_words(ui: &mut Ui) {
    ui.add(egui::Label::new(RichText::new(t("The maps, factions, music and menus' look are made on your computer from your own installed copy of Supreme Commander: Forged Alliance: GOG's Gold Edition, or Steam's Forged Alliance. The original Supreme Commander alone will not do. TA Reborn downloads nothing of it and includes none of it.")).color(TEXT)).wrap());
    ui.add(egui::Label::new(RichText::new(t("It looks for GOG's, Steam's and a boxed copy. Installed it since this opened? LOOK AGAIN. Installed it somewhere else? CHOOSE FOLDER…")).color(STEEL)).wrap());
}

/// Where to get the game, and LOOK AGAIN.
pub(super) fn stores_and_look(ui: &mut Ui, actions: &mut Vec<Action>) {
    for (label, url) in [(n("GET IT ON GOG"), ta_supcom::install::GOG_STORE_URL), (n("GET IT ON STEAM"), ta_supcom::install::STEAM_STORE_URL)] {
        if ui.add(ActionButton::secondary(label)).hover_tip(url).clicked() {
            actions.push(Action::OpenUrl(url.into()));
        }
    }
    if ui.add(ActionButton::secondary("LOOK AGAIN")).hover_tip(t("Look for Supreme Commander: Forged Alliance again.")).clicked() {
        actions.push(Action::SupcomLookAgain);
    }
}

/// What a copy of the game is called on its switch: its store's name, or what it is.
fn store_label(store: ta_supcom::install::Store) -> &'static str {
    store.name().unwrap_or(match store {
        ta_supcom::install::Store::Retail => n("Boxed copy"),
        _ => n("Folder"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use egui::{Pos2, Rect};
    use std::path::PathBuf;

    fn launcher(name: &str) -> (PathBuf, egui::Context, LauncherApp) {
        let root = std::env::temp_dir().join(format!("ta-supcom-dialog-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        ta_ui::motion::set_reduced(&ctx, true);
        (root, ctx, app)
    }

    /// `count` of the game's maps, every third imported, the first named at length; a picture
    /// each.
    fn found(count: usize) -> (supcom::Found, supcom::Previews) {
        let maps: Vec<supcom::Entry> = (0..count).map(|i| supcom::Entry {
            folder: PathBuf::from(format!("C:/Game/maps/SCMP_{i:03}")),
            players_own: false,
            scenario: ta_supcom::map::Scenario {
                folder: format!("SCMP_{i:03}"),
                name: if i == 0 { "A Very Long Name For A Map Of The Game".into() } else { format!("Map {i:03}") },
                size: (512, 512),
                armies: vec!["ARMY_1".into(), "ARMY_2".into()],
                ..Default::default()
            },
            state: if i % 3 == 0 { State::Imported } else { State::New },
        }).collect();
        let previews = maps.iter().map(|e| (e.folder.clone(), egui::ColorImage::filled([8, 8], Color32::RED))).collect();
        let install = ta_supcom::install::Install { root: PathBuf::from("C:/Game"), store: ta_supcom::install::Store::Gog };
        (supcom::Found { install: Some(install), maps, ..Default::default() }, previews)
    }

    /// The factions' look of a copy of the game: the four, as the mod holds them.
    fn factions_found(states: [State; 4]) -> supcom_factions::Found {
        use ta_supcom::unit::Faction;
        let factions = Faction::PLAYABLE.into_iter().zip(states).map(|(faction, state)| supcom_factions::Entry { faction, buildings: 47, land: 20, air: 12, naval: 10, state }).collect();
        let install = ta_supcom::install::Install { root: PathBuf::from("C:/Game"), store: ta_supcom::install::Store::Gog };
        supcom_factions::Found { install: Some(install.clone()), copies: vec![install], factions, ..Default::default() }
    }

    /// The music's look of a copy of the game: a track or two of each part, the mod as `state`.
    fn music_found(state: State) -> supcom_music::Found {
        use ta_supcom::soundtrack::{Part, Track};
        let track = |part, number, stem: &str, seconds| Track { part, number, stem: stem.into(), bank: "Music.xwb", wave: 0, seconds, bytes: 40_000_000 };
        let tracks = vec![
            track(Part::Menu, 1, "menu", 81.0),
            track(Part::Building, 1, "building_1", 242.0),
            track(Part::Building, 2, "building_2", 180.4),
            track(Part::Battle, 1, "battle_1", 150.0),
            track(Part::Battle, 2, "battle_2", 151.0),
            track(Part::Briefing, 1, "briefing_1", 95.0),
            track(Part::Film, 5, "film_credits", 120.0),
        ];
        let install = ta_supcom::install::Install { root: PathBuf::from("C:/Game"), store: ta_supcom::install::Store::Gog };
        supcom_music::Found { install: Some(install.clone()), copies: vec![install], tracks, state, ..Default::default() }
    }

    /// The menus' look of a copy of the game: its colours, three pictures, the panel art, two
    /// sounds and the music, the mod as `state`; with a picture each.
    fn menus_found(state: State) -> (supcom_menus::Found, supcom_menus::Pictures) {
        let skin = ta_supcom::menus::Skin { colours: vec![("fontColor".into(), [0xba, 0xdb, 0xdb, 0xff]), ("bodyColor".into(), [0x6f, 0xaf, 0xaf, 0xff]), ("panelColor".into(), [0x4a, 0x5d, 0x6b, 0xff])] };
        let contents = ta_supcom::menus::Contents { skin, pictures: vec!["space_1", "painting_1", "factions"], panel: true, sounds: vec!["UI_Back_MouseDown", "UI_Menu_MouseDown"], music_seconds: Some(80.9), film: true, letters: true, steel: vec!["uef", "cybran", "aeon", "seraphim"] };
        let install = ta_supcom::install::Install { root: PathBuf::from("C:/Game"), store: ta_supcom::install::Store::Gog };
        let pictures = ["space_1", "painting_1", "factions"].into_iter().map(|n| (n, egui::ColorImage::filled([32, 24], Color32::DARK_BLUE))).collect();
        (supcom_menus::Found { install: Some(install.clone()), copies: vec![install], contents: Some(contents), state, ..Default::default() }, pictures)
    }

    /// A frame of the dialog, `size` points large: the words drawn, where, and what they are
    /// clipped to.
    fn frame(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, events: Vec<egui::Event>) -> (egui::FullOutput, Vec<(String, Rect, Rect)>) {
        app.supcom.poll(ctx);
        app.supcom.factions.poll(ctx, app.supcom.open);
        app.supcom.music.poll(ctx, app.supcom.open);
        app.supcom.menus.poll(ctx, app.supcom.open);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| app.supcom_dialog(ui.ctx()));
        output.textures_delta.clear();
        let texts = texts_in(&output);
        (output, texts)
    }

    /// The words drawn in `output`, where, and what they are clipped to.
    fn texts_in(output: &egui::FullOutput) -> Vec<(String, Rect, Rect)> {
        let mut texts = Vec::new();
        fn walk(shape: &egui::Shape, clip: Rect, into: &mut Vec<(String, Rect, Rect)>) {
            match shape {
                egui::Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()), clip)),
                egui::Shape::Vec(shapes) => for shape in shapes { walk(shape, clip, into); },
                _ => {}
            }
        }
        for shape in &output.shapes { walk(&shape.shape, shape.clip_rect, &mut texts); }
        texts
    }

    /// Without the game (most players): the dialog says what is needed, and that nothing of it is
    /// downloaded or shipped, with its stores, CHOOSE FOLDER… and LOOK AGAIN, which looks for it
    /// afresh, the tab shown at once and the other when shown (never with an import under way).
    #[test]
    fn without_the_game_the_dialog_says_what_is_needed_and_looks_again() {
        let (root, ctx, mut app) = launcher("needed");
        app.supcom.open = true;
        app.supcom.tab = Tab::Maps;
        app.supcom.pretend_found(supcom::Found::default(), supcom::Previews::new());
        let size = egui::vec2(900.0, 900.0);
        for _ in 0..3 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        for words in ["SUPREME COMMANDER: FORGED ALLIANCE NEEDED", "GET IT ON GOG", "GET IT ON STEAM", "LOOK AGAIN", "CHOOSE FOLDER…"] {
            assert!(texts.iter().any(|(text, _, _)| text == words), "{words}: {:?}", texts_of(&texts));
        }
        assert!(texts.iter().any(|(text, _, _)| text.contains("TA Reborn downloads nothing of it and includes none of it")), "{:?}", texts_of(&texts));
        assert!(!texts.iter().any(|(text, _, _)| text == "IMPORT MAPS"), "nothing to import: {:?}", texts_of(&texts));
        let (_, look, _) = texts.iter().find(|(text, _, _)| text == "LOOK AGAIN").unwrap().clone();
        app.actions.clear();
        let press = |pressed: bool| egui::Event::PointerButton { pos: look.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(&ctx, &mut app, size, vec![egui::Event::PointerMoved(look.center()), press(true)]);
        frame(&ctx, &mut app, size, vec![press(false)]);
        assert!(app.actions.iter().any(|a| matches!(a, Action::SupcomLookAgain)), "LOOK AGAIN asked");
        // (Never this computer's copy: what a look finds in a test is canned.)
        app.supcom.look.canned = Some(std::sync::Arc::new(|| (supcom::Found::default(), supcom::Previews::new())));
        app.supcom.factions.look.canned = Some(std::sync::Arc::new(|| (supcom_factions::Found::default(), Default::default())));
        app.apply(Action::SupcomLookAgain, &eframe::Frame::_new_kittest());
        assert!(app.supcom.scanning(), "the tab shown looks again");
        assert!(!app.supcom.factions.look.current(), "the other looks again when shown");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The game's menu theme is listened to from the stage of its tab, where there is sound and it was read: LISTEN, then
    /// STOP; it is let go of as the dialog closes.
    #[test]
    fn the_menu_theme_is_listened_to_from_its_tab() {
        let (root, ctx, mut app) = launcher("listen");
        app.supcom.open = true;
        app.supcom.tab = Tab::Music;
        app.supcom.music.pretend_found(music_found(State::New));
        let size = egui::vec2(1120.0, 720.0);
        let words = |app: &mut LauncherApp| {
            for _ in 0..3 { frame(&ctx, app, size, Vec::new()); }
            frame(&ctx, app, size, Vec::new()).1
        };
        let found = |texts: &[(String, Rect, Rect)], words: &str| texts.iter().find(|(text, _, _)| text == words).map(|(_, rect, _)| rect.center());
        let texts = words(&mut app);
        assert!(found(&texts, "LISTEN").is_none() && found(&texts, "Menu theme").is_some(), "{:?}", texts_of(&texts));
        // (What the tab asked the copy for has come first: there is none, and that would take the theme's place.)
        let began = std::time::Instant::now();
        while !app.supcom.reels.ready() {
            assert!(began.elapsed() < std::time::Duration::from_secs(20), "the copy is still being read");
            std::thread::sleep(std::time::Duration::from_millis(2));
            words(&mut app);
        }
        // (Its sound read, but nothing to play it.)
        app.supcom.reels.pretend_theme(crate::supcom_reel::tests::theme());
        assert!(found(&words(&mut app), "LISTEN").is_none());
        app.sounds = crate::sounds::tests::sounds_of(1);
        let click = |app: &mut LauncherApp, at: Pos2| {
            let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(&ctx, app, size, vec![egui::Event::PointerMoved(at), press(true)]);
            frame(&ctx, app, size, vec![press(false)]);
        };
        for _ in 0..2 {
            // (The second time its sound is held already.)
            let listen = found(&words(&mut app), "LISTEN").expect("LISTEN");
            click(&mut app, listen);
            assert_eq!(app.sounds.listened(), Some(0.0));
            let texts = words(&mut app);
            assert!(found(&texts, "LISTEN").is_none());
            click(&mut app, found(&texts, "STOP").expect("STOP"));
            assert_eq!(app.sounds.listened(), None);
        }
        let listen = found(&words(&mut app), "LISTEN").expect("LISTEN");
        click(&mut app, listen);
        app.supcom.close();
        frame(&ctx, &mut app, size, Vec::new());
        assert!(app.sounds.listened().is_none(), "the dialog closed");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What each tab shows of the game stands still with reduced motion, and asks for nothing more; with motion the maps
    /// and the theme's film go on for as long as they are looked at.
    #[test]
    fn the_tabs_pictures_come_to_rest() {
        let (root, ctx, mut app) = launcher("rest");
        app.supcom.open = true;
        let (found, previews) = found(9);
        app.supcom.pretend_found(found, previews);
        app.supcom.factions.pretend_found(factions_found([State::New; 4]), Default::default());
        app.supcom.music.pretend_found(music_found(State::New));
        let (menus, pictures) = menus_found(State::New);
        app.supcom.menus.pretend_found(menus, pictures);
        for tab in Tab::ALL {
            app.supcom.tab = tab;
            let began = std::time::Instant::now();
            // (No copy of the game is there to read: the worker says so first.)
            loop {
                let (output, _) = frame(&ctx, &mut app, egui::vec2(1120.0, 720.0), Vec::new());
                let next = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
                if app.supcom.reels.ready() && next >= std::time::Duration::from_secs(1) {
                    break;
                }
                assert!(began.elapsed() < std::time::Duration::from_secs(20), "{tab:?}: the next frame after {next:?}, asked for by {:?}", ctx.repaint_causes());
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The list's rows share its room: it ends on a row's edge, its cards near their own height.
    #[test]
    fn the_lists_rows_share_its_room() {
        for room in [70.0, 100.0, 136.0, 180.0, 270.0, 400.0, 900.0] {
            let (height, row) = list_size(room);
            assert!((ROW_SHORTEST..=ROW_TALLEST).contains(&row), "{room}: rows {row} tall");
            let rows = height / (row + GAP);
            assert!((rows - rows.round()).abs() < 0.01, "{room}: whole rows");
            assert!(height <= room + 0.01 || row == ROW_SHORTEST, "{room}: within the room ({height})");
            assert!(room - height < ROW_TALLEST - ROW + 0.01 || height + GAP + ROW_SHORTEST > room, "{room}: no band of a row's room left ({height})");
        }
    }

    fn texts_of(texts: &[(String, Rect, Rect)]) -> Vec<&String> {
        texts.iter().map(|t| &t.0).collect()
    }

    /// The dialog's frame (its outermost painted words' reach is not it: its pipes are).
    fn dialog_rect(ctx: &egui::Context) -> Rect {
        ctx.memory(|m| m.area_rect(egui::Id::new("launcher_supcom"))).expect("the dialog's area")
    }

    /// In a small window (940 × 600 at 1.3 times, as reported) the buttons stay in sight under
    /// the list, which scrolls, and the tabs stay in sight above both tabs' contents.
    #[test]
    fn the_dialogs_buttons_and_tabs_stay_in_sight_in_a_small_window() {
        let (root, ctx, mut app) = launcher("small");
        app.supcom.open = true;
        let (found, previews) = found(54);
        app.supcom.pretend_found(found, previews);
        app.supcom.factions.pretend_found(factions_found([State::Imported, State::New, State::Outdated, State::New]), Default::default());
        app.supcom.music.pretend_found(music_found(State::New));
        let (menus, pictures) = menus_found(State::New);
        app.supcom.menus.pretend_found(menus, pictures);
        let size = egui::vec2(723.0, 461.0);
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for tab in Tab::ALL {
            app.supcom.tab = tab;
            for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
            let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
            let import = match tab {
                Tab::Maps => "IMPORT MAPS",
                Tab::Factions => "IMPORT FACTIONS",
                Tab::Music => "IMPORT MUSIC",
                Tab::Menus => "IMPORT MENUS",
            };
            for words in [import, "CLOSE", "MAPS", "FACTIONS", "MUSIC", "MENUS"] {
                let (_, rect, clip) = texts.iter().find(|(text, _, _)| text == words).unwrap_or_else(|| panic!("{words}: {:?}", texts_of(&texts)));
                assert!(screen.contains_rect(*rect) && clip.contains_rect(*rect), "{tab:?}: {words} in sight: {rect:?}, clipped to {clip:?}");
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The dialog is as tall on either tab, and the maps' list ends between two rows: no row is
    /// cut off at its foot (where ta_ui would hide it, leaving an empty band).
    #[test]
    fn the_dialog_is_as_tall_on_either_tab_and_its_list_ends_between_rows() {
        let (root, ctx, mut app) = launcher("height");
        app.supcom.open = true;
        let (found, previews) = found(54);
        app.supcom.pretend_found(found, previews);
        app.supcom.factions.pretend_found(factions_found([State::New; 4]), Default::default());
        app.supcom.music.pretend_found(music_found(State::New));
        let (menus, pictures) = menus_found(State::New);
        app.supcom.menus.pretend_found(menus, pictures);
        for size in [egui::vec2(723.0, 461.0), egui::vec2(1120.0, 720.0), egui::vec2(1600.0, 900.0)] {
            let mut heights = Vec::new();
            for tab in Tab::ALL {
                app.supcom.tab = tab;
                for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
                heights.push(dialog_rect(&ctx).height());
                if tab == Tab::Maps {
                    let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
                    // (Every map name drawn is whole in its clip: none cut at the list's foot.)
                    let names: Vec<&(String, Rect, Rect)> = texts.iter().filter(|(text, _, _)| text.starts_with("Map ")).collect();
                    assert!(!names.is_empty(), "{size:?}");
                    let shown: Vec<_> = names.iter().filter(|(_, rect, clip)| clip.intersects(*rect)).collect();
                    assert!(shown.iter().all(|(_, rect, clip)| clip.contains_rect(*rect)), "{size:?}: a row cut by the list's foot");
                }
            }
            assert!(heights.iter().all(|h| (h - heights[0]).abs() < 1.0), "{size:?}: the dialog's height jumps between tabs: {heights:?}");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Over the maps' list nothing scrolls, whatever stands there: the tab fits its room, and the list's bar is the only
    /// one. (There were two side by side, the outer with nothing to scroll.)
    #[test]
    fn the_maps_list_has_the_only_scroll_bar() {
        let (root, ctx, mut app) = launcher("one_bar");
        app.supcom.open = true;
        let (found, previews) = found(54);
        app.supcom.pretend_found(found, previews);
        // (With an import of an older TA Reborn's: UPDATE ALL over the list.)
        for version in [supcom_menus::VERSION.to_string(), "0".to_string()] {
            let (id, name) = Tab::Menus.mod_of();
            let folder = root.join("mods").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"{version}\"\n")).unwrap();
            app.refresh_mods();
            assert_eq!(app.supcom_outdated().is_empty(), version != "0");
            for scale in [1.0, 1.25, 1.5] {
                for height in (560..900).step_by(17) {
                    for _ in 0..5 {
                        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1120.0, height as f32))), ..Default::default() };
                        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
                        app.supcom.poll(&ctx);
                        app.supcom.menus.poll(&ctx, true);
                        let mut output = ctx.run_ui(input, |ui| app.supcom_dialog(ui.ctx()));
                        output.textures_delta.clear();
                    }
                    // (A bar: what is dragged, as wide as its lane.)
                    let bars: Vec<Rect> = ctx.viewport(|viewport| {
                        let laid = viewport.prev_pass.widgets.layers().flat_map(|(_, widgets)| widgets.iter());
                        laid.filter(|w| w.sense.senses_drag() && (w.rect.width() - ta_ui::scroll::LANE).abs() < 1.0 && w.rect.height() > 60.0).map(|w| w.rect).collect()
                    });
                    assert_eq!(bars.len(), 1, "version {version}, {height} high at {scale}: {bars:?}");
                }
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// With 400 maps the list draws the rows in sight (and one past either edge), not all of
    /// them, each map's picture made a texture once (its pixels let go of then), and none kept
    /// once the dialog is closed.
    #[test]
    fn the_list_draws_the_rows_in_sight_and_lets_its_pictures_go_when_closed() {
        let (root, ctx, mut app) = launcher("rows");
        app.supcom.open = true;
        let (found, previews) = found(400);
        app.supcom.pretend_found(found, previews);
        let size = egui::vec2(1280.0, 800.0);
        for _ in 0..3 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        let drawn = texts.iter().filter(|(text, _, _)| text.starts_with("Map ")).count();
        assert!(drawn > 0 && drawn < 60, "{drawn} of 400 maps drawn");
        let (pixels, textures) = app.supcom.pictures_held();
        assert!(textures > 0 && textures < 60 && pixels + textures == 400, "{pixels} pictures as pixels, {textures} as textures");
        // Closed with its CLOSE: nothing held.
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        let (_, close, _) = texts.iter().find(|(text, _, _)| text == "CLOSE").unwrap().clone();
        let click = |at: Pos2| vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }];
        frame(&ctx, &mut app, size, click(close.center()));
        frame(&ctx, &mut app, size, vec![egui::Event::PointerButton { pos: close.center(), button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
        assert!(!app.supcom.open, "CLOSE closes it");
        app.supcom.poll(&ctx);
        assert_eq!(app.supcom.pictures_held(), (0, 0));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The keys stop on each map once, at its box (not at its card as well), whose name says all
    /// the card shows: its name, size, players and whether it was imported. A long name gives the
    /// mark room. Going back up from the first row in sight scrolls the row above into sight
    /// rather than leaving the list.
    #[test]
    fn each_map_is_one_named_stop_for_the_keys_and_the_keys_scroll_the_list_both_ways() {
        let (root, ctx, mut app) = launcher("keys");
        app.supcom.open = true;
        let (six, previews) = found(6);
        app.supcom.pretend_found(six, previews);
        let size = egui::vec2(820.0, 900.0);
        for _ in 0..3 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        let (_, title, _) = texts.iter().find(|(text, _, _)| text == "A Very Long Name For A Map Of The Game").expect("the long name").clone();
        let (_, mark, _) = texts.iter().filter(|(text, _, _)| text == "IMPORTED").min_by(|a, b| a.1.center().distance(title.center()).total_cmp(&b.1.center().distance(title.center()))).expect("its mark").clone();
        assert!(!title.expand(1.0).intersects(mark), "the name ({title:?}) keeps clear of its mark ({mark:?})");
        let key = |key: egui::Key, modifiers: egui::Modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let mut boxes = Vec::new();
        for _ in 0..30 {
            let (output, _) = frame(&ctx, &mut app, size, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
            if let Some(focused) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) {
                assert!(focused.rect.height() < ROW_SHORTEST - 6.0, "a map's card took the keys: {:?}", focused.rect);
            }
            for event in &output.platform_output.events {
                if let egui::output::OutputEvent::FocusGained(info) = event
                    && info.typ == egui::WidgetType::Checkbox
                    && let Some(label) = &info.label
                    && !boxes.contains(label)
                {
                    boxes.push(label.clone());
                }
            }
        }
        assert_eq!(boxes.len(), 6, "{boxes:?}");
        assert!(boxes.iter().any(|label| label.starts_with("A Very Long Name For A Map Of The Game, 10 km · 2 players, IMPORTED")), "{boxes:?}");
        assert!(boxes.iter().any(|label| label == "Map 001, 10 km · 2 players"), "{boxes:?}");
        // A short window and many maps: down past the foot, then back up past the top.
        let (sixty, previews) = found(60);
        app.supcom.pretend_found(sixty, previews);
        let size = egui::vec2(900.0, 560.0);
        ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let focused_label = |output: &egui::FullOutput| output.platform_output.events.iter().rev().find_map(|event| match event {
            egui::output::OutputEvent::FocusGained(info) if info.typ == egui::WidgetType::Checkbox => info.label.clone(),
            _ => None,
        });
        let mut furthest = String::new();
        for _ in 0..40 {
            let (output, _) = frame(&ctx, &mut app, size, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
            if let Some(label) = focused_label(&output) { furthest = label; }
        }
        assert!(furthest.starts_with("Map 0") && furthest.as_str() > "Map 015", "the keys went down the list, past its foot: {furthest}");
        let mut back = String::new();
        for _ in 0..12 {
            let (output, _) = frame(&ctx, &mut app, size, vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)]);
            if let Some(label) = focused_label(&output) { back = label; }
        }
        assert!(back.starts_with("Map 0") && back.as_str() < furthest.as_str(), "Shift+Tab goes back up the list rather than out of it: from {furthest} to {back}");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The arrows go from map to map, down past the list's foot and back up to its top, each brought
    /// into sight, and out of the list only where it ends.
    #[test]
    fn the_arrows_go_from_map_to_map_down_the_list_and_back() {
        let (root, ctx, mut app) = launcher("arrows");
        app.supcom.open = true;
        let (sixty, previews) = found(60);
        let ids: Vec<egui::Id> = sixty.maps.iter().map(|e| egui::Id::new(("supcom_map", &e.folder))).collect();
        app.supcom.pretend_found(sixty, previews);
        let size = egui::vec2(900.0, 560.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let key = |key: egui::Key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        // (The map whose card the keys are on, by its box within it: not the list as a whole, whose
        // middle is in a card too. In the frame just drawn.)
        let drawn = |ctx: &egui::Context, id: egui::Id| ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|widget| widget.rect));
        let on = |ctx: &egui::Context| {
            let boxed = ctx.memory(|memory| memory.focused()).and_then(|id| drawn(ctx, id)).filter(|boxed| boxed.width() < 40.0)?.center();
            ids.iter().position(|id| drawn(ctx, *id).is_some_and(|card| card.contains(boxed)))
        };
        let top = |at: usize| drawn(&ctx, ids[at]).map(|card| card.top());
        let across = (0..60).take_while(|at| top(*at) == top(0)).count();
        assert!((4..=6).contains(&across), "{across} in a row");
        while on(&ctx) != Some(0) {
            frame(&ctx, &mut app, size, vec![key(egui::Key::Tab)]);
        }
        let last = (60 - 1) / across;
        for row in (1..=last).chain((0..last).rev()) {
            let down = on(&ctx).unwrap() < row * across;
            frame(&ctx, &mut app, size, vec![key(if down { egui::Key::ArrowDown } else { egui::Key::ArrowUp })]);
            for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
            assert_eq!(on(&ctx), Some(row * across), "{} to the row {row}", if down { "down" } else { "up" });
        }
        // (Out of the list, and into it again: to a map, not to the list as a whole.)
        for (to, inside) in [(egui::Key::ArrowUp, false), (egui::Key::ArrowDown, true)] {
            frame(&ctx, &mut app, size, vec![key(to)]);
            for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
            assert_eq!(on(&ctx), inside.then_some(0), "{to:?}");
        }
        frame(&ctx, &mut app, size, vec![key(egui::Key::ArrowRight)]);
        frame(&ctx, &mut app, size, Vec::new());
        assert_eq!(on(&ctx), Some(1));
        // From the dialog's way out too, in its corner, the maps' boxes all off to the side of it: Down
        // went to the list as a whole, right under it, and on into nothing.
        let corner = |w: &egui::WidgetRect| w.rect.top() - w.rect.right();
        let out = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, of)| of.iter().copied()).filter(|w| w.enabled && w.sense.is_focusable()).min_by(|a, b| corner(a).total_cmp(&corner(b)))).unwrap();
        assert!(out.rect.width() < 40.0 && out.rect.right() > 800.0, "the way out: {:?}", out.rect);
        ctx.memory_mut(|memory| memory.request_focus(out.id));
        frame(&ctx, &mut app, size, Vec::new());
        for _ in 0..6 {
            if on(&ctx).is_some() { break; }
            frame(&ctx, &mut app, size, vec![key(egui::Key::ArrowDown)]);
            for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        }
        assert!(on(&ctx).is_some(), "{:?}", ctx.memory(|memory| memory.focused()).and_then(|id| ctx.read_response(id)).map(|on| on.rect));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Of `texts`, the names starting with one of `names` that are in sight.
    fn in_sight(texts: &[(String, Rect, Rect)], names: &[&str]) -> Vec<(String, Rect)> {
        texts.iter().filter(|(text, rect, clip)| names.iter().any(|name| text.starts_with(name)) && clip.contains(rect.center())).map(|(text, rect, _)| (text.clone(), *rect)).collect()
    }

    /// Wherever the wheel leaves the list, the lowest map in sight stays there with the pointer on it,
    /// and is ticked by a click. (Its card has a plate then, all it takes; without one the list went by
    /// its picture and words. Cut by a few points at the list's foot, the whole row went from under the
    /// pointer, came back and went again, and took no click.)
    #[test]
    fn the_lowest_map_in_sight_stays_there_pointed_at_and_ticked() {
        let (root, ctx, mut app) = launcher("lowest");
        app.supcom.open = true;
        let (sixty, previews) = found(60);
        app.supcom.pretend_found(sixty, previews);
        let size = egui::vec2(1120.0, 720.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        let middle = in_sight(&texts, &["Map "])[0].1.center();
        for step in 0..16 {
            // (Each turn of it by another share of a row.)
            let turn = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -41.0 - 7.0 * step as f32), phase: egui::TouchPhase::Move, modifiers: Default::default() };
            frame(&ctx, &mut app, size, vec![egui::Event::PointerMoved(middle), turn]);
            for _ in 0..40 { frame(&ctx, &mut app, size, vec![egui::Event::PointerGone]); }
            let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
            let seen = in_sight(&texts, &["Map "]);
            let (name, at) = seen.iter().max_by(|a, b| a.1.top().total_cmp(&b.1.top())).unwrap().clone();
            app.supcom.choose_every(|_| false);
            let press = |pressed: bool| egui::Event::PointerButton { pos: at.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            for events in [vec![egui::Event::PointerMoved(at.center())], Vec::new(), Vec::new(), Vec::new(), vec![press(true)], vec![press(false)], Vec::new(), Vec::new()] {
                let (_, texts) = frame(&ctx, &mut app, size, events);
                assert_eq!(in_sight(&texts, &["Map "]), seen, "step {step}: {name} pointed at");
            }
            let folder = format!("C:/Game/maps/SCMP_{}", name.trim_start_matches("Map "));
            assert!(app.supcom.is_chosen(std::path::Path::new(&folder)), "step {step}: {name} ticked");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A card its area cuts at the foot, a point of its margin or half of it, is the same with the
    /// pointer on it as without: there, or left out.
    #[test]
    fn pointing_at_a_card_does_not_take_it_away() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        const PICTURE: f32 = 64.0;
        const TALL: f32 = PICTURE + 8.0;
        for cut in 0..40 {
            let height = 4.0 * (TALL + 6.0) - 6.0 - cut as f32;
            let names = |at: Option<Pos2>| {
                let mut seen = Vec::new();
                // (The pointer there for some frames: it came and went by turns.)
                for _ in 0..4 {
                    let events = vec![at.map_or(egui::Event::PointerGone, egui::Event::PointerMoved)];
                    let output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 500.0))), events, ..Default::default() }, |ui| {
                        let area = ScrollArea::vertical().id_salt(("cards", cut)).max_height(height).auto_shrink([false, false]);
                        ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            for name in ["Part 1", "Part 2", "Part 3", "Part 4", "Part 5", "Part 6"] {
                                let lines = [("What it makes", TEXT), ("What it takes", STEEL)];
                                let pick = Pick { id: egui::Id::new(name), width: 340.0, height: TALL, picture: None, glyph: Some(widgets::Glyph::Speaker), picture_side: PICTURE, title: name, lines: &lines, spoken: name, held: None };
                                pick_card(ui, &pick, &mut false);
                            }
                        });
                    });
                    seen.push(in_sight(&texts_in(&output), &["Part "]));
                    output.drop_without_applying_deltas();
                }
                seen
            };
            let without = names(None).pop().unwrap();
            let (lowest, at) = without.last().unwrap();
            for seen in names(Some(at.center())) { assert_eq!(seen, without, "cut by {cut}, the pointer on {lowest}"); }
        }
    }

    /// What the keys come to is in sight, all of its card, and stays where it is as it is ticked, with all
    /// round it: a map past the list's foot, in a window with room for one row of them too or for none
    /// until the tab has gone on, and a faction in a window too short for the four.
    #[test]
    fn a_card_with_the_keys_is_in_sight_and_stays_there_ticked() {
        let key = |key: egui::Key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        // (The card of a box with the keys, a map's or a faction's picture with the box in its corner, by its name under
        // that.)
        let on = |ctx: &egui::Context, texts: &[(String, Rect, Rect)], names: &[&str]| {
            let boxed = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).filter(|boxed| boxed.rect.width() < 40.0)?.rect;
            texts.iter().filter(|(text, _, _)| names.iter().any(|name| text.starts_with(name)))
                .filter(|(_, rect, _)| rect.top() > boxed.bottom() && (rect.left() - boxed.left()).abs() < 12.0)
                .min_by(|a, b| a.1.top().total_cmp(&b.1.top())).map(|(text, _, _)| text.clone())
        };
        for (tab, names, size, steps) in [
            (Tab::Maps, &["Map ", "A Very"][..], egui::vec2(1120.0, 720.0), 14),
            (Tab::Maps, &["Map ", "A Very"][..], egui::vec2(900.0, 560.0), 14),
            (Tab::Maps, &["Map ", "A Very"][..], egui::vec2(900.0, 500.0), 14),
            (Tab::Maps, &["Map ", "A Very"][..], egui::vec2(723.0, 461.0), 14),
            (Tab::Factions, &["UEF", "CYBRAN", "AEON", "SERAPHIM"][..], egui::vec2(820.0, 430.0), 12),
            (Tab::Factions, &["UEF", "CYBRAN", "AEON", "SERAPHIM"][..], egui::vec2(620.0, 500.0), 12),
        ] {
            let (root, ctx, mut app) = launcher("card_keys");
            app.supcom.open = true;
            app.supcom.tab = tab;
            let (sixty, previews) = found(60);
            app.supcom.pretend_found(sixty, previews);
            app.supcom.factions.pretend_found(factions_found([State::New; 4]), Default::default());
            for _ in 0..6 { frame(&ctx, &mut app, size, Vec::new()); }
            let mut came = Vec::new();
            for step in 0..60 {
                if came.len() >= steps { break; }
                let way = if tab == Tab::Maps && !came.is_empty() { egui::Key::ArrowDown } else { egui::Key::Tab };
                frame(&ctx, &mut app, size, vec![key(way)]);
                for _ in 0..16 { frame(&ctx, &mut app, size, Vec::new()); }
                let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
                let Some(name) = on(&ctx, &texts, names) else { continue };
                let seen = in_sight(&texts, names);
                assert!(seen.iter().any(|(of, _)| *of == name), "{} at {size:?}, step {step}: {name} is in sight", tab.label());
                came.push(name.clone());
                for events in [vec![key(egui::Key::Space)], Vec::new(), Vec::new(), Vec::new(), Vec::new()] {
                    let (_, texts) = frame(&ctx, &mut app, size, events);
                    assert_eq!(in_sight(&texts, names), seen, "{} at {size:?}, step {step}: {name} ticked", tab.label());
                }
            }
            assert!(came.len() >= 4, "{}: {came:?}", tab.label());
            drop(app);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// Gone on down the list, it stands at the same maps as its room changes a little, and its rows' height
    /// with it (a line more or less over it or under it, a window a little taller): they moved on by a
    /// point or two each, and those in sight were others.
    #[test]
    fn the_list_stands_at_its_maps_with_a_little_more_room_or_less() {
        let (root, ctx, mut app) = launcher("list_room");
        app.supcom.open = true;
        let (many, previews) = found(120);
        app.supcom.pretend_found(many, previews);
        let shown = |app: &mut LauncherApp, height: f32, events: Vec<egui::Event>| {
            frame(&ctx, app, egui::vec2(1120.0, height), events);
            for _ in 0..40 { frame(&ctx, app, egui::vec2(1120.0, height), Vec::new()); }
            let (_, texts) = frame(&ctx, app, egui::vec2(1120.0, height), Vec::new());
            in_sight(&texts, &["Map "])
        };
        let list = shown(&mut app, 760.0, Vec::new());
        let over = list[list.len() / 2].1.center();
        let down = shown(&mut app, 760.0, vec![egui::Event::PointerMoved(over), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -1200.0), phase: egui::TouchPhase::Move, modifiers: Default::default() }]);
        let first = &down.iter().min_by(|a, b| (a.1.top(), a.1.left()).partial_cmp(&(b.1.top(), b.1.left())).unwrap()).unwrap().0;
        assert!(first.as_str() > "Map 030", "gone on: {first}");
        let mut heights = std::collections::BTreeSet::new();
        for height in (0..14).map(|n| 760.0 - 3.0 * n as f32).chain([770.0, 760.0]) {
            let now = shown(&mut app, height, Vec::new());
            let top = now.iter().min_by(|a, b| (a.1.top(), a.1.left()).partial_cmp(&(b.1.top(), b.1.left())).unwrap()).unwrap();
            assert_eq!(&top.0, first, "in a window {height} high");
            let next = now.iter().map(|(_, rect)| rect.top()).filter(|at| *at > top.1.top() + 20.0).fold(f32::INFINITY, f32::min);
            heights.insert(((next - top.1.top()) * 10.0).round() as i32);
        }
        assert!(heights.len() > 3, "its rows' height changed: {heights:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// With some of the maps in the pack, those it lacks (and those an older converter made) are
    /// chosen at one press, none made again that need not be; with none in it, or every one, there is
    /// nothing to tell apart.
    #[test]
    fn the_maps_not_imported_are_chosen_at_one_press() {
        let (root, ctx, mut app) = launcher("not_imported");
        app.supcom.open = true;
        let size = egui::vec2(820.0, 900.0);
        let show = |app: &mut LauncherApp, state: &dyn Fn(usize) -> State| {
            let (mut six, previews) = found(6);
            for (at, map) in six.maps.iter_mut().enumerate() { map.state = state(at); }
            app.supcom.pretend_found(six, previews);
            for _ in 0..3 { frame(&ctx, app, size, Vec::new()); }
            let (_, texts) = frame(&ctx, app, size, Vec::new());
            assert!(texts.iter().any(|(text, _, _)| text == "SELECT ALL"), "{:?}", texts_of(&texts));
            texts.iter().find(|(text, _, _)| text == "SELECT NOT IMPORTED").map(|(_, rect, _)| rect.center())
        };
        assert_eq!(show(&mut app, &|_| State::New), None);
        assert_eq!(show(&mut app, &|_| State::Imported), None);
        let at = show(&mut app, &|at| [State::Imported, State::New, State::Outdated][at % 3]).expect("its button");
        app.supcom.choose_every(|_| false);
        for pressed in [true, false] {
            frame(&ctx, &mut app, size, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        let chosen: Vec<usize> = (0..6).filter(|at| app.supcom.is_chosen(std::path::Path::new(&format!("C:/Game/maps/SCMP_{at:03}")))).collect();
        assert_eq!(chosen, [1, 2, 4, 5]);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The search leaves the maps it finds, the one it means first; Enter ticks that one, and its words are then
    /// all selected: the next name takes their place. SELECT ALL and SELECT NONE keep to what is listed.
    #[test]
    fn a_name_and_enter_tick_a_map_and_the_next_name_takes_its_place() {
        let (root, ctx, mut app) = launcher("search");
        app.supcom.open = true;
        let (mut maps, previews) = found(40);
        for (at, name) in [(4, "Open Palms"), (9, "Seton's Clutch"), (17, "The Clutches"), (30, "Clutch")] { maps.maps[at].scenario.name = name.into(); }
        app.supcom.pretend_found(maps, previews);
        let size = egui::vec2(1120.0, 720.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let key = |key: egui::Key, modifiers: egui::Modifiers, pressed: bool| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        // (Ctrl+F comes to the search, as on the pages.)
        frame(&ctx, &mut app, size, vec![key(egui::Key::F, egui::Modifiers::COMMAND, true), key(egui::Key::F, egui::Modifiers::COMMAND, false)]);
        let typed = |app: &mut LauncherApp, words: &str| {
            frame(&ctx, app, size, vec![egui::Event::Text(words.into())]);
            for _ in 0..2 { frame(&ctx, app, size, Vec::new()); }
            let texts = frame(&ctx, app, size, Vec::new()).1;
            let listed: Vec<String> = app.supcom.listed().into_iter().map(|at| app.supcom.found().unwrap().maps[at].scenario.name.clone()).collect();
            assert!(listed.iter().all(|name| texts.iter().any(|(text, _, _)| text == name)), "{listed:?}: {:?}", texts_of(&texts));
            listed
        };
        assert_eq!(typed(&mut app, "clutch"), ["Clutch", "Seton's Clutch", "The Clutches"]);
        for pressed in [true, false] { frame(&ctx, &mut app, size, vec![key(egui::Key::Enter, egui::Modifiers::NONE, pressed)]); }
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        let chosen = |app: &LauncherApp| (0..40).filter(|at| app.supcom.is_chosen(std::path::Path::new(&format!("C:/Game/maps/SCMP_{at:03}")))).collect::<Vec<usize>>();
        assert_eq!(chosen(&app), [30], "the very name, before those it is only in");
        assert_eq!(typed(&mut app, "palms"), ["Open Palms"], "typed in place of the words before");
        for pressed in [true, false] { frame(&ctx, &mut app, size, vec![key(egui::Key::Enter, egui::Modifiers::NONE, pressed)]); }
        assert_eq!(chosen(&app), [4, 30]);
        // Of what is listed alone.
        let listed = app.supcom.listed();
        app.supcom.choose_shown(&listed, |_| false);
        assert_eq!(chosen(&app), [30], "the maps not listed as they were");
        // Nothing found: said, and Enter ticks nothing.
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        assert!(typed(&mut app, "krogoth").is_empty());
        let texts = frame(&ctx, &mut app, size, vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)]).1;
        assert!(texts.iter().any(|(text, _, _)| text == "No map matches. Try another word, or clear the search."), "{:?}", texts_of(&texts));
        assert_eq!(chosen(&app), [30]);
        // Escape clears it, and only then closes the dialog.
        frame(&ctx, &mut app, size, vec![key(egui::Key::Enter, egui::Modifiers::NONE, false), key(egui::Key::Escape, egui::Modifiers::NONE, true), key(egui::Key::Escape, egui::Modifiers::NONE, false)]);
        assert!(app.supcom.open && app.supcom.query.is_empty() && app.supcom.listed().len() == 40);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// However little height, or large the lettering, the maps are what the tab shows: a row of them at least is
    /// in sight, whole, before anything is scrolled, in English and in German's longer words.
    #[test]
    fn the_maps_are_in_sight_with_little_height_and_large_lettering() {
        let (root, ctx, mut app) = launcher("list_seen");
        app.supcom.open = true;
        let (many, previews) = found(54);
        app.supcom.pretend_found(many, previews);
        // (940 x 600 and 1120 x 720, at INTERFACE SCALE 1, 1.5 and 2.)
        for (size, rows) in [(vec2(940.0, 600.0), 2), (vec2(627.0, 400.0), 1), (vec2(1120.0, 720.0), 3), (vec2(747.0, 480.0), 1), (vec2(560.0, 360.0), 1)] {
            for _ in 0..6 { frame(&ctx, &mut app, size, Vec::new()); }
            let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
            let dialog = dialog_rect(&ctx);
            let seen: Vec<_> = texts.iter().filter(|(text, rect, clip)| text.starts_with("Map ") && clip.contains_rect(*rect) && dialog.contains_rect(*rect)).collect();
            let tops: std::collections::BTreeSet<i32> = seen.iter().map(|(_, rect, _)| rect.top().round() as i32).collect();
            assert!(tops.len() >= rows, "{size:?}: {} rows of maps in sight: {:?}", tops.len(), texts_of(&texts));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The pack turned off on the Mods page: the dialog says so, and why IMPORT cannot be pressed as
    /// well (it was only in the greyed button's tip, which the keys and a pad cannot come to).
    #[test]
    fn with_the_pack_off_the_dialog_still_says_why_import_waits() {
        let (root, ctx, mut app) = launcher("off");
        let pack = root.join("mods").join(supcom::PACK_ID);
        std::fs::create_dir_all(pack.join("maps")).unwrap();
        std::fs::write(pack.join("mod.toml"), format!("id = \"{}\"\nname = \"Supreme Commander maps\"\n", supcom::PACK_ID)).unwrap();
        app.refresh_mods();
        app.supcom.open = true;
        let (three, previews) = found(3);
        app.supcom.pretend_found(three, previews);
        let size = egui::vec2(900.0, 900.0);
        for _ in 0..3 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        for words in ["TURN ON", "Imported, but turned off on the Mods page.", "Find your Total Annihilation install on the Play page first."] {
            assert!(texts.iter().any(|(text, _, _)| text == words), "{words}: {:?}", texts_of(&texts));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The factions' tab: the four factions, a card each with its units by kind and whether the
    /// mod holds it, a stop for the keys at each box named with all its card says; a faction
    /// unticked leaves it out; none chosen says so, and why IMPORT FACTIONS cannot be pressed.
    #[test]
    fn the_factions_tab_lists_each_faction_and_says_why_import_waits() {
        let (root, ctx, mut app) = launcher("factions");
        app.supcom.open = true;
        app.supcom.tab = Tab::Factions;
        let pictures = [("UEF", egui::ColorImage::filled([64, 64], Color32::BLUE))].into_iter().collect();
        app.supcom.factions.pretend_found(factions_found([State::Imported, State::New, State::Outdated, State::New]), pictures);
        let size = egui::vec2(900.0, 900.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        // (The mod holds the UEF and the Aeon: those are chosen at first.)
        assert!(texts.iter().any(|(text, _, _)| text == "2 of 4 factions chosen, 178 units, about 389 MB on the disk"), "{:?}", texts_of(&texts));
        assert!(texts.iter().any(|(text, _, _)| text.contains("Online, everyone in a battle needs it")), "online play said: {:?}", texts_of(&texts));
        // The keys stop at each faction's box once.
        let tab = egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let mut boxes = Vec::new();
        for _ in 0..20 {
            let (output, _) = frame(&ctx, &mut app, size, vec![tab.clone()]);
            for event in &output.platform_output.events {
                if let egui::output::OutputEvent::FocusGained(info) = event
                    && info.typ == egui::WidgetType::Checkbox
                    && let Some(label) = &info.label
                    && !boxes.contains(label)
                {
                    boxes.push(label.clone());
                }
            }
        }
        assert_eq!(boxes.len(), 4, "{boxes:?}");
        assert!(boxes.contains(&"UEF, 89 units, 47 buildings · 20 land · 12 air · 10 naval, IMPORTED".to_string()), "{boxes:?}");
        assert!(boxes.contains(&"CYBRAN, 89 units, 47 buildings · 20 land · 12 air · 10 naval".to_string()), "{boxes:?}");
        // Unticked, a faction the mod holds is said to be left out when it is made again.
        app.supcom.factions.choose("AEON", false);
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(texts.iter().any(|(text, _, _)| text.starts_with("The factions not chosen are taken out of the mod")), "{:?}", texts_of(&texts));
        // None chosen: said so, not "0 of 4 factions chosen, 0 units, about 0.0 GB", and why
        // IMPORT FACTIONS waits is written beside it.
        app.supcom.factions.choose("UEF", false);
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(texts.iter().any(|(text, _, _)| text == "4 factions to choose from"), "{:?}", texts_of(&texts));
        assert!(texts.iter().any(|(text, _, _)| text == "Choose the factions to import."), "{:?}", texts_of(&texts));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A tab whose mod is installed but turned off says so and offers TURN ON (not only MAKE
    /// AGAIN), which turns it on as the Mods page's switch does.
    #[test]
    fn a_tab_whose_mod_is_off_offers_to_turn_it_on() {
        let (root, ctx, mut app) = launcher("off");
        let folder = root.join("mods").join(supcom_music::MOD_ID);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"{}\"\nname = \"{}\"\nversion = \"{}\"\n", supcom_music::MOD_ID, supcom_music::MOD_NAME, supcom_music::VERSION)).unwrap();
        app.refresh_mods();
        app.config.mods.enabled.retain(|id| id != supcom_music::MOD_ID);
        app.supcom.open = true;
        app.supcom.tab = Tab::Music;
        app.supcom.music.pretend_found(music_found(State::Imported));
        let size = egui::vec2(900.0, 900.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(texts.iter().any(|(text, _, _)| text == "Imported, but turned off on the Mods page."), "{:?}", texts_of(&texts));
        assert!(!texts.iter().any(|(text, _, _)| text == "Imported and up to date."), "{:?}", texts_of(&texts));
        let at = texts.iter().find(|(text, _, _)| text == "TURN ON").map(|(_, rect, _)| rect.center()).expect("TURN ON");
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(&ctx, &mut app, size, vec![egui::Event::PointerMoved(at), press(true)]);
        frame(&ctx, &mut app, size, vec![press(false)]);
        assert!(app.actions.iter().any(|a| matches!(a, Action::EnableMod(id) if id == supcom_music::MOD_ID)), "turned on as the Mods page's switch does");
        // (On, the tab is as it was: no TURN ON.)
        app.config.mods.enabled.push(supcom_music::MOD_ID.into());
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(!texts.iter().any(|(text, _, _)| text == "TURN ON"), "{:?}", texts_of(&texts));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The music's tab: the soundtrack's tracks by their parts, each with how long it plays, how
    /// many, how long and what they take, and IMPORT MUSIC (nothing to choose: it is made whole);
    /// made by this version, MAKE AGAIN and up to date; while the factions are made, why it waits,
    /// and the factions' news with the way to their tab.
    #[test]
    fn the_music_tab_lists_the_soundtrack_by_its_parts_and_imports_it_whole() {
        let (root, ctx, mut app) = launcher("music");
        app.supcom.open = true;
        app.supcom.tab = Tab::Music;
        app.supcom.music.pretend_found(music_found(State::New));
        let size = egui::vec2(900.0, 900.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, mut texts) = frame(&ctx, &mut app, size, Vec::new());
        // (The menu theme over them all, as it sounds; the last of the list further down.)
        assert!(texts.iter().filter(|(text, _, _)| text == "Menu theme").count() > 1, "on the stage and in the list: {:?}", texts_of(&texts));
        let over = in_sight(&texts, &["THE MENUS"])[0].1.center();
        let turn = |app: &mut LauncherApp, by: f32| {
            let turn = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, by), phase: egui::TouchPhase::Move, modifiers: Default::default() };
            frame(&ctx, app, size, vec![egui::Event::PointerMoved(over), turn]);
            for _ in 0..40 { frame(&ctx, app, size, Vec::new()); }
            frame(&ctx, app, size, Vec::new()).1
        };
        texts.extend(turn(&mut app, -2000.0));
        for words in ["THE MENUS", "BUILDING", "BATTLE", "BRIEFINGS", "FILMS", "Menu theme", "Building theme 2", "Battle theme 1", "Briefing 1", "Credits", "1:21", "4:02", "3:00", "IMPORT MUSIC"] {
            assert!(texts.iter().any(|(text, _, _)| text == words), "{words}: {:?}", texts_of(&texts));
        }
        assert!(texts.iter().any(|(text, _, _)| text == "7 tracks, 17 minutes: about 146 MB on the disk"), "{:?}", texts_of(&texts));
        assert!(texts.iter().any(|(text, _, _)| text.contains("SOUNDTRACK goes from TA to FORGED ALLIANCE")), "{:?}", texts_of(&texts));
        turn(&mut app, 2000.0);
        assert!(texts.iter().any(|(text, _, _)| text.contains("Online, the other players need not have it")), "{:?}", texts_of(&texts));
        assert!(!texts.iter().any(|(text, _, _)| text == "IMPORTED"), "not in yet: {:?}", texts_of(&texts));
        // Made by this version: MAKE AGAIN, and up to date.
        app.supcom.music.pretend_found(music_found(State::Imported));
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        for words in ["IMPORTED", "MAKE AGAIN", "Imported and up to date."] {
            assert!(texts.iter().any(|(text, _, _)| text == words), "{words}: {:?}", texts_of(&texts));
        }
        // The factions being made: the music waits, said why, and the factions' news is at the top.
        app.supcom.factions.pretend_importing();
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(texts.iter().any(|(text, _, _)| text == "Wait for the Supreme Commander factions being made, then import the music."), "{:?}", texts_of(&texts));
        assert!(texts.iter().any(|(text, _, _)| text == "SHOW"), "the way to the factions' tab: {:?}", texts_of(&texts));
        app.supcom.factions.finish_on_exit();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The menus' tab: the film behind the menus (of a copy without it, its pictures), the light
    /// each side's panels are in, what the mod holds and takes, and IMPORT MENUS (nothing to
    /// choose); made by this version, MAKE AGAIN; while the music is made, why it waits.
    #[test]
    fn the_menus_tab_shows_the_look_and_imports_it_whole() {
        let (root, ctx, mut app) = launcher("menus");
        app.supcom.open = true;
        app.supcom.tab = Tab::Menus;
        let (found, pictures) = menus_found(State::New);
        app.supcom.menus.pretend_found(found, pictures);
        let size = egui::vec2(900.0, 900.0);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        for words in ["Forged Alliance's film behind the menus, its panels and buttons in each faction's light, its lettering, sounds and music", "EACH SIDE'S LIGHT", "UEF · ARM", "CYBRAN · CORE", "AEON", "SERAPHIM", "IMPORT MENUS"] {
            assert!(texts.iter().any(|(text, _, _)| text == words), "{words}: {:?}", texts_of(&texts));
        }
        assert!(!texts.iter().any(|(text, _, _)| text == "PICTURES"), "the film says it all: {:?}", texts_of(&texts));
        assert!(texts.iter().any(|(text, _, _)| text.starts_with("3 pictures, 2 interface sounds, the menu music")), "{:?}", texts_of(&texts));
        assert!(texts.iter().any(|(text, _, _)| text.contains("MENU THEME goes to FORGED ALLIANCE")), "{:?}", texts_of(&texts));
        // A copy without the film, the letters and the panels' parts: its pictures in the film's place.
        let (mut found, pictures) = menus_found(State::New);
        let contents = found.contents.as_mut().unwrap();
        (contents.film, contents.letters, contents.steel) = (false, false, Vec::new());
        app.supcom.menus.pretend_found(found, pictures);
        for _ in 0..4 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        for words in ["PICTURES", "The game's menus in its colours, 3 pictures, panel art, 2 sounds and menu music", "IMPORT MENUS"] {
            assert!(texts.iter().any(|(text, _, _)| text == words), "{words}: {:?}", texts_of(&texts));
        }
        assert!(!texts.iter().any(|(text, _, _)| text == "EACH SIDE'S LIGHT"), "{:?}", texts_of(&texts));
        assert_eq!(app.supcom.menus.look.held().1, 3, "the three pictures shown, as textures");
        let (found, pictures) = menus_found(State::Imported);
        app.supcom.menus.pretend_found(found, pictures);
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(texts.iter().any(|(text, _, _)| text == "MAKE AGAIN"), "{:?}", texts_of(&texts));
        app.supcom.music.pretend_importing();
        for _ in 0..2 { frame(&ctx, &mut app, size, Vec::new()); }
        let (_, texts) = frame(&ctx, &mut app, size, Vec::new());
        assert!(texts.iter().any(|(text, _, _)| text == "Wait for the Supreme Commander music being made, then import the menus' look."), "{:?}", texts_of(&texts));
        app.supcom.music.finish_on_exit();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// During an import: its phase in words (reading, making, stopping once asked, installing),
    /// STOP greyed once pressed and while installing (said why in words), a CLOSE that says the
    /// import goes on, and in the list's place the map in hand, which of how many it is, and all of them; the
    /// other tab says it is under way.
    #[test]
    fn an_import_under_way_says_what_it_does_and_that_it_goes_on_closed() {
        let (root, ctx, mut app) = launcher("during");
        app.supcom.open = true;
        let (found, previews) = found(12);
        app.supcom.pretend_found(found, previews);
        app.supcom.poll(&ctx);
        app.supcom.choose_every(|_| true);
        app.supcom.pretend_importing(&["scmp_001"]);
        {
            let mut p = app.supcom.progress.lock().unwrap();
            (p.phase, p.done, p.total, p.current) = (Phase::Making, 2, 12, "Seton's Clutch".into());
        }
        let size = egui::vec2(1120.0, 720.0);
        let painted = |app: &mut LauncherApp| {
            for _ in 0..3 { frame(&ctx, app, size, Vec::new()); }
            frame(&ctx, app, size, Vec::new()).1
        };
        let has = |texts: &[(String, Rect, Rect)], words: &str| texts.iter().any(|(text, _, _)| text == words);
        let texts = painted(&mut app);
        for words in ["Making Seton's Clutch (3 of 12)…", "STOP AFTER THIS MAP", "CLOSE", "Map 002", "3 of 12", "TIME LEFT", "The import goes on with this closed: the launcher's footer shows how far it has got."] {
            assert!(has(&texts, words), "{words}: {:?}", texts_of(&texts));
        }
        assert!(!has(&texts, "SELECT ALL") && !has(&texts, "Map 003"), "nothing to choose meanwhile: {:?}", texts_of(&texts));
        let (_, textures) = app.supcom.pictures_held();
        assert_eq!(textures, 12, "a picture of each map of the import");
        app.supcom.stop();
        // (Stopped as asked: the pretend import ends at once; a real one makes the map in hand.)
        assert!(app.supcom.stopping());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.supcom.importing() && std::time::Instant::now() < until {
            app.supcom.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        // The factions installing: STOP greyed, said why; the maps' tab says the factions are made.
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        app.supcom.factions.pretend_found(factions_found([State::New; 4]), Default::default());
        app.supcom.factions.pretend_installing(done.clone());
        app.supcom.tab = Tab::Factions;
        let texts = painted(&mut app);
        for words in ["Installing the factions…", "STOP", "Installing cannot be stopped; it goes on with this closed."] {
            assert!(has(&texts, words), "{words}: {:?}", texts_of(&texts));
        }
        app.supcom.tab = Tab::Maps;
        let texts = painted(&mut app);
        assert!(has(&texts, "Installing the factions…") && has(&texts, "SHOW"), "the maps' tab tells of the factions' import: {:?}", texts_of(&texts));
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.supcom.factions.importing() && std::time::Instant::now() < until {
            frame(&ctx, &mut app, size, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
