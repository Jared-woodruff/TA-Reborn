//! The cheat panel (single player): TA's cheats and TA Reborn's at a click, and the spawn
//! tool's unit picker, which lists every unit of the game data (mods' included). Two tabs, the
//! battle's rules and its units, each short enough to stand whole beside the battle.

use egui::{Align2, Color32, RichText, Vec2 as EVec2};
use ta_sim::Cheat;
use ta_ui::i18n::{t, td, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::steel::Lamp;
use ta_ui::widgets::{self as w, ActionButton, ListLook};
use ta_vfs::Vfs;

use super::{Clearance, Hud};
use crate::chat::{Reveal, SpawnTool, find_unit_types, unit_label};
use crate::controls::Rows;
use crate::game::Game;
use crate::theme::*;

/// The panel's two halves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    /// Its rules: the resources, harm, building, sight, and its end.
    Battle,
    /// Its units: those selected, and more of any kind.
    Units,
}

/// How much of a tab goes down one column: all of it, or half on a screen too low for that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Whole,
    Left,
    Right,
}

/// The panel's own state: the tab it stands at, the spawn picker's search, choice, count and owner.
pub(super) struct CheatPanel {
    tab: Tab,
    search: String,
    /// The search the list was made for, and the list.
    listed: Option<(String, Vec<usize>)>,
    chosen: Option<usize>,
    count: u16,
    /// Whose the spawned units are (`None`: the player's).
    owner: Option<u8>,
    /// How many rows its list of units shows, and what is round the list.
    rows_listed: usize,
    round_list: RoundList,
}

/// What the unit list has over it and under it in its column, and how tall the other column is (none:
/// 0), as laid out last.
#[derive(Clone, Copy, Debug, Default)]
struct RoundList {
    over: f32,
    under: f32,
    beside: f32,
}

impl RoundList {
    /// How tall the tab is with so many `rows` in the list.
    fn tall(&self, rows: usize) -> f32 {
        (self.over + ROW * rows as f32 + self.under).max(self.beside)
    }
}

impl Default for CheatPanel {
    fn default() -> CheatPanel {
        CheatPanel { tab: Tab::Battle, search: String::new(), listed: None, chosen: None, count: 1, owner: None, rows_listed: LISTED.0, round_list: RoundList::default() }
    }
}

/// Width of the panel's content: room for the Sight switch's three settings with the switch's
/// full padding (narrower, "AS THE RULES SAY" filled its segment to the edges), and for a setting's
/// explanation on one line beside its switch.
const WIDTH: f32 = 392.0;
/// The gap between its two columns on a screen too low for one, and the least a column is wide.
const BETWEEN: f32 = 24.0;
const COLUMN_LEAST: f32 = 330.0;
/// A row of the unit list, and how many it shows at once: the least, and the most where the panel
/// has room.
const ROW: f32 = 34.0;
const LISTED: (usize, usize) = (4, 8);

impl Hud {
    pub(super) fn cheat_panel(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, clear: Clearance) {
        if game.spawn_tool.is_some() {
            spawn_hint(ctx, game, clear);
        }
        if !game.cheat_panel {
            return;
        }
        if !game.cheats_available() {
            game.cheat_panel = false;
            return;
        }
        // As tall as what it holds (as last laid out, by its tab), between the bars at the battlefield's
        // right; on a screen too low for that, in two columns. Only where those have no room does it scroll, its foot between two
        // rows then (through one, it showed the top of a setting's name, its switch hidden).
        let screen = ctx.content_rect();
        let tab = self.cheats.tab;
        // (Its rows in so many columns, with the unit list as short as it may be, and what the panel
        // has round them.)
        let held_id = |columns: usize| egui::Id::new(("cheat_panel_held", tab as u8, columns));
        let held = |columns: usize| ctx.data(|d| d.get_temp::<(Rows, RoundList, EVec2)>(held_id(columns)));
        let least = |held: &Option<(Rows, RoundList, EVec2)>| held.as_ref().map_or(440.0, |(rows, round, _)| if tab == Tab::Units { round.tall(LISTED.0) } else { rows.height() });
        let one = held(1);
        let chrome = one.as_ref().map_or(EVec2::new(56.0, 130.0), |(.., chrome)| *chrome);
        let (right, top, foot) = (14.0, clear.top + 8.0, screen.height() - clear.bottom - 6.0);
        let across = (screen.width() - right - clear.left - 8.0 - chrome.x).min(2.0 * WIDTH + BETWEEN);
        let columns = if one.is_some() && top + chrome.y + least(&one) > foot && across >= 2.0 * COLUMN_LEAST + BETWEEN { 2 } else { 1 };
        let now = if columns == 1 { one } else { held(2) };
        let chrome = now.as_ref().map_or(chrome, |(.., chrome)| *chrome);
        let room = (foot - top - chrome.y).max(120.0);
        // (The unit list as long as the room lets it be; the height what the tab is about to hold.)
        let round = now.as_ref().map_or(RoundList::default(), |(_, round, _)| *round);
        let tall = match (tab, &now) {
            (Tab::Units, Some(_)) => {
                self.cheats.rows_listed = (LISTED.0..=LISTED.1).rev().find(|&rows| round.tall(rows) <= room).unwrap_or(LISTED.0);
                round.tall(self.cheats.rows_listed)
            }
            _ => least(&now),
        };
        let height = if tall <= room { tall } else { now.as_ref().map_or(room, |(rows, ..)| rows.cut(room)) };
        let new = now.is_none();
        let mut close = false;
        egui::Area::new(egui::Id::new("cheat_panel")).anchor(Align2::RIGHT_TOP, [-right, top]).order(egui::Order::Foreground).show(ctx, |ui| {
            // (Its lamps say what cheats cost, as its first line does: amber before any is used, red
            // once one has been.)
            let cost = if game.cheated() { Lamp::Red } else { Lamp::Amber };
            let page = Panel::new("CHEATS").subtitle("SINGLE PLAYER · +HELP ON THE CHAT LINE").width(if columns == 1 { WIDTH } else { across }).exit(Exit::Close).lamps(cost).low(true);
            let mut list = egui::Rect::NOTHING;
            let mut rows_now = None;
            let response = page.show(ui, |ui| {
                // What cheats cost: the battle's XP and achievements (taken back as one is used).
                let (note, colour) = if game.cheated() {
                    (t("Cheats used: this battle earns no XP or achievements"), pal().bad)
                } else {
                    (t("Cheats cost this battle its XP and achievements."), caution())
                };
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(egui::Label::new(RichText::new(note).font(body(12.5)).color(colour)).wrap());
                    // (And what they do not cost.)
                    if game.setup.mission.is_some() {
                        ui.add(egui::Label::new(RichText::new(t("A mission won with cheats still opens the next one.")).font(body(12.5)).color(pal().text)).wrap());
                    }
                });
                w::segmented(ui, &mut self.cheats.tab, &[(Tab::Battle, "BATTLE"), (Tab::Units, "UNITS")]);
                ui.add_space(4.0);
                // (An area offers only the room it took last frame: ask for the height outright.)
                let area = egui::ScrollArea::vertical().id_salt(("cheats", tab as u8, columns)).max_height(height).min_scrolled_height(height).auto_shrink([false, true]);
                list = ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
                    ui.set_width(ui.available_width());
                    let mut rows = Rows::new(ui);
                    if columns == 1 {
                        self.cheat_rows(ui, vfs, game, &mut rows, tab, Part::Whole);
                    } else {
                        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, BETWEEN);
                        ui.columns(2, |sides| {
                            for (side, part) in sides.iter_mut().zip([Part::Left, Part::Right]) {
                                side.spacing_mut().item_spacing.x = gap;
                                crate::theme::left_in(side, |side| self.cheat_rows(side, vfs, game, &mut rows, tab, part));
                            }
                        });
                    }
                    rows_now = Some(rows);
                })
                .inner_rect;
            });
            if let Some(rows) = rows_now.filter(|_| list.is_positive()) {
                ctx.data_mut(|d| d.insert_temp(held_id(columns), (rows, self.cheats.round_list, response.rect.size() - EVec2::new(list.width(), list.height()))));
                // (Laid out so for the first time: how tall it is, and so where it goes, is known only now.)
                if new {
                    ctx.request_discard("the cheats laid out for the first time");
                    ctx.request_repaint();
                }
            }
            close = response.exit;
        });
        if close {
            game.cheat_panel = false;
        }
    }

    /// A tab's rows down `ui`, all of them or those of a column (each kept in `rows`).
    fn cheat_rows(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, rows: &mut Rows, tab: Tab, part: Part) {
        match (tab, part) {
            (Tab::Battle, Part::Whole) => {
                battle_switches(ui, game, rows);
                battle_choices(ui, game, rows);
            }
            (Tab::Battle, Part::Left) => battle_switches(ui, game, rows),
            (Tab::Battle, Part::Right) => battle_choices(ui, game, rows),
            (Tab::Units, Part::Whole) => {
                selected_units(ui, game, rows);
                self.spawn_list(ui, vfs, game, rows);
                let listed = ui.min_rect().bottom();
                ui.add_space(8.0);
                self.spawn_choices(ui, game, rows);
                self.cheats.round_list.under += ui.min_rect().bottom() - listed;
                self.cheats.round_list.beside = 0.0;
            }
            // (The spawn tool read across: what it places, then how many and for whom; the selected
            // units under those.)
            (Tab::Units, Part::Left) => self.spawn_list(ui, vfs, game, rows),
            (Tab::Units, Part::Right) => {
                self.spawn_choices(ui, game, rows);
                ui.add_space(14.0);
                selected_units(ui, game, rows);
                self.cheats.round_list.beside = ui.min_rect().height();
            }
        }
    }
}

/// The battle's rules that are on or off: the resources, harm, building, the camera, the voices (each
/// row kept in `rows`).
fn battle_switches(ui: &mut egui::Ui, game: &mut Game, rows: &mut Rows) {
    // (As wide as the panel leaves: less a scroll bar's lane when the rows run past it.)
    let width = ui.available_width();
    let mine = game.my_cheats();
    // (Each setting close to its explanation: the tab stands whole on a screen 720 points tall.)
    ui.spacing_mut().item_spacing.y = 2.0;
    rows.start(ui);
    if ui.add(ActionButton::secondary("FILL STORAGE").size(width, 30.0)).on_hover_text(t("Metal and energy to the brim (TA's +atm)")).clicked() {
        game.cheat(Cheat::Resources);
    }
    rows.end(ui);
    ui.add_space(4.0);
    rows.start(ui);
    let mut unlimited = mine.unlimited;
    if panel::switch_row(ui, "UNLIMITED RESOURCES", "Storage stays full, whatever you spend", &mut unlimited) {
        game.cheat(Cheat::Unlimited(unlimited));
    }
    rows.end(ui);
    rows.start(ui);
    let mut god = mine.invulnerable;
    if panel::switch_row(ui, "GOD MODE", "Your units take no harm", &mut god) {
        game.cheat(Cheat::Invulnerable(god));
    }
    rows.end(ui);
    rows.start(ui);
    let mut instant = mine.instant_build;
    if panel::switch_row(ui, "INSTANT BUILD", "Construction is done at once, for nothing", &mut instant) {
        game.cheat(Cheat::InstantBuild(instant));
    }
    rows.end(ui);
    rows.start(ui);
    panel::switch_row(ui, "NO SCREEN SHAKE", "Blasts leave the camera still (TA's +noshake)", &mut game.view_cheats.no_shake);
    rows.end(ui);
    rows.start(ui);
    panel::switch_row(ui, "SINGING UNITS", "Acknowledgements to a tune (TA's +sing)", &mut game.view_cheats.sing);
    rows.end(ui);
}

/// Those with more settings, sight among them, the campaigns' missions, and the battle's end.
fn battle_choices(ui: &mut egui::Ui, game: &mut Game, rows: &mut Rows) {
    let mine = game.my_cheats();
    let half = (ui.available_width() - 8.0) / 2.0;
    ui.spacing_mut().item_spacing.y = 2.0;
    rows.start(ui);
    ui.label(w::caption("YOUR WEAPONS"));
    let mut damage = mine.damage;
    if w::segmented(ui, &mut damage, &[(-1, "HALF"), (0, "NORMAL"), (1, "DOUBLE")]).on_hover_text(t("TA's +halfshot and +doubleshot")).changed() {
        game.cheat(Cheat::Damage(damage));
    }
    rows.end(ui);
    ui.add_space(6.0);
    rows.start(ui);
    ui.label(w::caption("SIGHT"));
    let mut reveal = match game.view_cheats.reveal {
        Reveal::Player(_) => Reveal::Off,
        r => r,
    };
    if w::segmented(ui, &mut reveal, &[(Reveal::Off, "AS THE RULES SAY"), (Reveal::Radar, "RADAR"), (Reveal::All, "EVERYTHING")]).on_hover_text(t("TA's +radar and +nowisee")).changed() {
        game.set_reveal(reveal);
    }
    rows.end(ui);
    ui.add_space(6.0);
    // (The campaigns', not this battle's: it keeps what it earns.)
    rows.start(ui);
    let mut all = game.missions_unlocked();
    if panel::switch_row(ui, "UNLOCK ALL MISSIONS", "Play any mission of any campaign (+missions)", &mut all) {
        game.unlock_missions(all);
    }
    rows.end(ui);
    // (No caption over them: they say what they do, and the tab stands whole on a screen 720 points tall.)
    rows.start(ui);
    ui.horizontal(|ui| {
        let restricted = game.sim.allowed.is_some();
        if ui.add_enabled(restricted, ActionButton::secondary("UNLOCK ALL UNITS").size(half, 30.0)).on_hover_text(t("Every unit may be built, whatever the mission allows (+unlock)")).clicked() {
            game.cheat(Cheat::Unlock);
        }
        if ui.add(ActionButton::danger("WIN NOW").size(half, 30.0)).on_hover_text(t("Your enemies surrender (+win)")).clicked() {
            game.cheat(Cheat::Win);
        }
    });
    rows.end(ui);
}

/// What may be done to the units selected (its row kept in `rows`, with its heading).
fn selected_units(ui: &mut egui::Ui, game: &mut Game, rows: &mut Rows) {
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = 4.0;
    let selected = game.selection.clone();
    let n = selected.len();
    let heading = if n == 0 { t("SELECTED UNITS").to_string() } else { tf("SELECTED UNITS · {n}", &[("n", &n)]) };
    rows.start(ui);
    panel::section(ui, &heading);
    ui.add_enabled_ui(n > 0, |ui| {
        ui.horizontal(|ui| {
            let third = (width - 16.0) / 3.0;
            if ui.add(ActionButton::secondary("MEND").size(third, 30.0)).on_hover_text(t("Back to full health (+heal)")).clicked() {
                game.cheat(Cheat::Heal(selected.clone()));
            }
            if ui.add(ActionButton::secondary("ELITE").size(third, 30.0)).on_hover_text(t("The top veteran rank (+elite)")).clicked() {
                game.cheat(Cheat::Promote(selected.clone()));
            }
            if ui.add(ActionButton::danger("DESTROY").size(third, 30.0)).on_hover_text(t("They blow up (+kill)")).clicked() {
                game.cheat(Cheat::Destroy(selected.clone()));
            }
        });
    });
    // (Its room kept while units are selected: the rows under it stay put.)
    let words = if n == 0 { t("Select units to mend, promote or destroy them.") } else { " " };
    ui.label(RichText::new(words).font(body(12.5)).color(pal().steel_dim));
    rows.end(ui);
}

impl Hud {
    /// The spawn tool's units, searched by name or key (its rows kept in `rows`, the search with
    /// the heading).
    fn spawn_list(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, rows: &mut Rows) {
        let ctx = ui.ctx().clone();
        let top = ui.min_rect().top();
        ui.spacing_mut().item_spacing.y = 4.0;
        rows.start(ui);
        panel::section(ui, "SPAWN UNITS");
        let width = ui.available_width();
        w::search_field(ui, &mut self.cheats.search, t("Search units by name"), width, None);
        rows.end(ui);
        ui.add_space(4.0);
        rows.start(ui);
        let query = self.cheats.search.trim().to_string();
        if self.cheats.listed.as_ref().is_none_or(|(q, _)| *q != query) {
            let found = find_unit_types(&game.sim, &query);
            self.cheats.listed = Some((query, found));
        }
        let list = self.cheats.listed.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
        self.cheats.round_list.over = ui.cursor().top() - top;
        let listed = ROW * self.cheats.rows_listed as f32;
        panel::well(ui, |ui| {
            // (Its rows close together, so many of them whole.)
            ui.spacing_mut().item_spacing.y = 0.0;
            let area = egui::ScrollArea::vertical().id_salt("spawn_list").max_height(listed).auto_shrink([false, false]);
            ta_ui::scroll::show_rows(ui, area, ta_ui::scroll::Behind::Well, ROW, list.len(), |ui, rows| {
                ui.set_width(ui.available_width());
                for &type_id in &list[rows] {
                    let chosen = self.cheats.chosen == Some(type_id);
                    let pic = self.cameo(&ctx, vfs, game, type_id);
                    let ty = game.sim.types.get(type_id);
                    let detail = format!("{} · {}", ty.name, ty.def.side);
                    let (rect, response) = ui.allocate_exact_size(EVec2::new(ui.available_width(), ROW), egui::Sense::click());
                    let painter = ui.painter();
                    panel::row_state(painter, rect, chosen, response.hovered());
                    let icon = egui::Rect::from_min_size(rect.min + EVec2::new(3.0, 2.0), EVec2::splat(ROW - 4.0));
                    match pic {
                        Some(tex) => {
                            painter.image(tex.id(), icon, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        None => {
                            painter.rect_filled(icon, 0.0, pal().inset);
                        }
                    }
                    let x = icon.right() + 8.0;
                    painter.text(egui::pos2(x, rect.top() + 3.0), Align2::LEFT_TOP, unit_label(&game.sim, type_id), strong(13.0), if chosen { pal().accent_bright } else { pal().text_bright });
                    painter.text(egui::pos2(x, rect.bottom() - 3.0), Align2::LEFT_BOTTOM, detail, body(11.0), pal().steel_dim);
                    if response.on_hover_text(td(&ty.def.description)).clicked() {
                        self.cheats.chosen = Some(type_id);
                    }
                }
            });
        });
        if list.is_empty() {
            ui.label(RichText::new(t("No unit by that name.")).font(body(12.5)).color(pal().steel_dim));
        }
        rows.end(ui);
        self.cheats.round_list.under = ui.min_rect().bottom() - top - self.cheats.round_list.over - listed;
    }

    /// How many of the unit chosen a click on the map places, and for whom; the button that takes the
    /// tool out (its rows kept in `rows`).
    fn spawn_choices(&mut self, ui: &mut egui::Ui, game: &mut Game, rows: &mut Rows) {
        let width = ui.available_width();
        ui.spacing_mut().item_spacing.y = 4.0;
        rows.start(ui);
        let me = game.local_player;
        let owner = self.cheats.owner.filter(|&o| (o as usize) < game.sim.players.len()).unwrap_or(me);
        let label = |g: &Game, p: u8| format!("{} · {}", g.player_label(p), g.sim.players[p as usize].side);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.vertical(|ui| {
                ui.label(w::caption("HOW MANY"));
                w::segmented(ui, &mut self.cheats.count, &[(1, "1"), (5, "5"), (10, "10"), (25, "25")]);
            });
            ui.vertical(|ui| {
                ui.label(w::caption("FOR"));
                egui::ComboBox::from_id_salt("spawn_owner").selected_text(label(game, owner)).width(ui.available_width() - 8.0).truncate().show_list(ui, |ui| {
                    for p in 0..game.sim.players.len() as u8 {
                        if ui.selectable_label(owner == p, label(game, p)).clicked() {
                            self.cheats.owner = Some(p);
                        }
                    }
                });
            });
        });
        rows.end(ui);
        ui.add_space(10.0);
        rows.start(ui);
        let chosen = self.cheats.chosen;
        let placing = game.spawn_tool.is_some();
        let text = if placing { ta_ui::i18n::n("STOP PLACING") } else { ta_ui::i18n::n("PLACE ON THE MAP") };
        let button = if placing { ActionButton::secondary(text) } else { ActionButton::primary(text) };
        if ui.add_enabled(chosen.is_some() || placing, button.size(width, 36.0)).on_hover_text(t("Each click on the map places them; right-click to stop")).clicked() {
            game.spawn_tool = match (placing, chosen) {
                (false, Some(type_id)) => Some(SpawnTool { type_id, count: self.cheats.count, owner }),
                _ => None,
            };
        }
        // A change of mind while placing carries over to the tool.
        if let (Some(tool), Some(type_id)) = (game.spawn_tool.as_mut(), chosen) {
            *tool = SpawnTool { type_id, count: self.cheats.count, owner };
        }
        rows.end(ui);
    }
}

/// While the spawn tool is out: what a click places, and how to stop.
fn spawn_hint(ctx: &egui::Context, game: &Game, clear: Clearance) {
    let Some(tool) = game.spawn_tool else { return };
    let unit = unit_label(&game.sim, tool.type_id);
    let text = if tool.owner == game.local_player {
        tf("Click the map to place {count} × {unit} · right-click to stop", &[("count", &tool.count), ("unit", &unit)])
    } else {
        tf("Click the map to place {count} × {unit} for {player} · right-click to stop", &[("count", &tool.count), ("unit", &unit), ("player", &game.player_label(tool.owner))])
    };
    // (In the room the cheats' own panel leaves at its left, where it leaves enough: over the panel,
    // the strip hid the unit just chosen.)
    let screen = ctx.content_rect();
    let laid = |id: &str| ctx.memory(|m| m.area_rect(egui::Id::new(id)));
    let wide = laid("spawn_hint").map_or(360.0, |r| r.width() + 16.0);
    let free = laid("cheat_panel").filter(|_| game.cheat_panel).map(|p| (screen.left() + clear.left, p.left())).filter(|(left, right)| right - left >= wide);
    let centre = free.map_or(clear.center, |(left, right)| (left + right) / 2.0 - screen.center().x);
    panel::strip(ctx, "spawn_hint", Align2::CENTER_BOTTOM, EVec2::new(centre, -clear.bottom - 60.0), |ui| {
        ui.label(RichText::new(text).font(strong(13.5)).color(pal().accent_bright));
    });
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use std::sync::Arc;
    use winit::platform::windows::EventLoopBuilderExtWindows;

    /// UNLOCK ALL MISSIONS, by its switch and by its code, asks the app for it and costs the battle nothing; a cheat
    /// of its own does.
    /// Run with `cargo test --release -p ta_game native_every_mission -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs installed Total Annihilation data and a Windows graphics adapter"]
    #[allow(deprecated)]
    fn native_every_mission_is_unlocked_at_no_cost_to_the_battle() {
        let install = ta_vfs::install::discover(None).expect("Total Annihilation install");
        let mut vfs = Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let event_loop = winit::event_loop::EventLoop::builder().with_any_thread(true).build().unwrap();
        let window = Arc::new(event_loop.create_window(winit::window::Window::default_attributes().with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(1024, 768))).unwrap());
        let mut renderer = ta_render::Renderer::new(window, 1024, 768).unwrap();
        let assets = crate::setup::Assets::load(Arc::new(vfs), Default::default(), &mut renderer, None, None, &Default::default()).unwrap();
        let mut game = Game::new(&assets, &mut renderer, &crate::setup::GameSetup::duel("Coast To Coast")).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ctx.enable_accesskit();
        // The switch as the panel draws it: whether it is on, and where it is.
        let switch = |game: &mut Game, events: Vec<egui::Event>| {
            let input = egui::RawInput { events, max_texture_side: Some(8192), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_width(WIDTH);
                battle_choices(ui, game, &mut Rows::new(ui));
            });
            let tree = output.platform_output.accesskit_update.take().expect("a tree for a screen reader");
            output.drop_without_applying_deltas();
            let node = tree.nodes.iter().find(|(_, node)| node.label() == Some("UNLOCK ALL MISSIONS")).expect("its switch").1.clone();
            let at = node.bounds().expect("its place");
            (node.toggled() == Some(egui::accesskit::Toggled::True), egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0))
        };
        let press = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for on in [true, false] {
            let (was, at) = switch(&mut game, Vec::new());
            assert_eq!(was, !on);
            switch(&mut game, vec![egui::Event::PointerMoved(at), press(at, true)]);
            switch(&mut game, vec![press(at, false)]);
            assert_eq!(game.missions_asked, Some(on));
            assert_eq!(switch(&mut game, Vec::new()).0, on);
            // (As the app does: it keeps it, and says so.)
            game.all_missions = game.missions_asked.take().unwrap();
            assert_eq!(switch(&mut game, Vec::new()).0, on, "as kept");
        }
        for on in [true, false] {
            game.say("+missions", false);
            assert_eq!((game.missions_asked, game.missions_unlocked()), (Some(on), on));
        }
        assert!(!game.cheated(), "no cheat of the battle's");
        game.say("+radar", false);
        assert!(game.cheated());
    }
}
