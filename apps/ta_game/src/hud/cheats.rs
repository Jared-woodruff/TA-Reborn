//! The cheat panel (single player): TA's cheats and TA Reborn's at a click, and the spawn
//! tool's unit picker, which lists every unit of the game data (mods' included). Two tabs, the
//! battle's rules and its units, each short enough to stand whole beside the battle.

use egui::{Align2, Color32, RichText, Vec2 as EVec2};
use ta_sim::Cheat;
use ta_ui::i18n::{t, td, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::widgets::{self as w, ActionButton};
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
    /// How many rows its list of units shows.
    rows_listed: usize,
}

impl Default for CheatPanel {
    fn default() -> CheatPanel {
        CheatPanel { tab: Tab::Battle, search: String::new(), listed: None, chosen: None, count: 1, owner: None, rows_listed: LISTED.0 }
    }
}

/// Width of the panel's content: room for the Sight switch's three settings with the switch's
/// full padding (narrower, "AS THE RULES SAY" filled its segment to the edges), and for a setting's
/// explanation on one line beside its switch.
const WIDTH: f32 = 392.0;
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
        // As tall as what it holds (last frame, by its tab): under the minimap where it stands whole
        // there, else beside it, from the top bar to the screen's foot; only on a screen too short for
        // that does it scroll, its foot between two rows then (through one, it showed the top of a
        // setting's name, its switch hidden).
        let screen = ctx.content_rect();
        let tab = self.cheats.tab;
        let held_id = egui::Id::new(("cheat_panel_held", tab as u8));
        let (rows, chrome): (Option<Rows>, f32) = ctx.data(|d| d.get_temp(held_id)).map_or((None, 150.0), |(rows, chrome)| (Some(rows), chrome));
        // (The unit list as short as it may be when the place is chosen, then as long as that lets it.)
        let listed = self.cheats.rows_listed;
        let held = rows.as_ref().map_or(440.0, Rows::height);
        let least = if tab == Tab::Units { held - ROW * (listed - LISTED.0) as f32 } else { held };
        let under = clear.top + clear.right_top + 12.0;
        let beside = self.minimap_rect.filter(|_| !self.classic).map_or(0.0, |m| screen.right() - m.left());
        let foot = screen.height() - 8.0;
        let (right, top) = if beside == 0.0 || under + chrome + least <= foot { (14.0, under) } else { (beside + 14.0, clear.top + 12.0) };
        let room = (foot - top - chrome).max(120.0);
        let mut tall = held;
        if tab == Tab::Units && rows.is_some() {
            let longer = ((room - least) / ROW).clamp(0.0, (LISTED.1 - LISTED.0) as f32) as usize;
            self.cheats.rows_listed = LISTED.0 + longer;
            tall = least + ROW * longer as f32;
        }
        // (By what it is about to hold, not what it held: shorter than its rows for one frame, the
        // view kept room under them from then on, and a bar beside rows that stood whole. A point to
        // spare, for its edges fall on whole pixels.)
        let height = if tall < room { tall + 1.0 } else { rows.as_ref().map_or(room, |rows| rows.cut(room)) };
        let mut close = false;
        egui::Area::new(egui::Id::new("cheat_panel")).anchor(Align2::RIGHT_TOP, [-right, top]).order(egui::Order::Foreground).show(ctx, |ui| {
            // (A dialog on TA Reborn's plate, in its look whatever the HUD's theme: its red too.)
            let page = Panel::new("CHEATS").subtitle("SINGLE PLAYER · +HELP ON THE CHAT LINE").width(WIDTH).exit(Exit::Close).accent(ta_ui::theme::RED);
            let mut list = egui::Rect::NOTHING;
            let mut rows_now = None;
            let response = page.show(ui, |ui| {
                // What cheats cost: the battle's XP and achievements (taken back as one is used).
                let (note, colour) = if game.cheated() {
                    (t("Cheats used: this battle earns no XP or achievements"), pal().bad)
                } else {
                    (t("A battle with cheats earns no XP or achievements, and what it has earned is taken back."), pal().accent)
                };
                ui.add(egui::Label::new(RichText::new(note).font(body(12.5)).color(colour)).wrap());
                w::segmented(ui, &mut self.cheats.tab, &[(Tab::Battle, "BATTLE"), (Tab::Units, "UNITS")]);
                ui.add_space(6.0);
                // (An area offers only the room it took last frame: ask for the height outright.)
                let area = egui::ScrollArea::vertical().id_salt(("cheats", tab as u8)).max_height(height).min_scrolled_height(height).auto_shrink([false, true]);
                list = ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
                    ui.set_width(ui.available_width());
                    let mut rows = Rows::new(ui);
                    match tab {
                        Tab::Battle => self.battle_rows(ui, game, &mut rows),
                        Tab::Units => self.unit_rows(ui, vfs, game, &mut rows),
                    }
                    rows_now = Some(rows);
                })
                .inner_rect;
            });
            if let Some(rows) = rows_now.filter(|_| list.is_positive()) {
                ctx.data_mut(|d| d.insert_temp(held_id, (rows, response.rect.height() - list.height())));
            }
            close = response.exit;
        });
        if close {
            game.cheat_panel = false;
        }
    }

    /// The battle's rules (each row kept in `rows`).
    fn battle_rows(&mut self, ui: &mut egui::Ui, game: &mut Game, rows: &mut Rows) {
        // (As wide as the panel leaves: less a scroll bar's lane when the rows run past it.)
        let width = ui.available_width();
        let mine = game.my_cheats();
        let half = (width - 8.0) / 2.0;
        // (Each setting close to its explanation: the tab stands whole on a screen 720 points tall.)
        ui.spacing_mut().item_spacing.y = 2.0;
        rows.start(ui);
        if ui.add(ActionButton::secondary("FILL STORAGE").size(width, 30.0)).on_hover_text(t("Metal and energy to the brim (TA's +atm)")).clicked() {
            game.cheat(Cheat::Resources);
        }
        rows.end(ui);
        ui.add_space(6.0);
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
        rows.start(ui);
        ui.label(w::caption("YOUR WEAPONS"));
        let mut damage = mine.damage;
        if w::segmented(ui, &mut damage, &[(-1, "HALF"), (0, "NORMAL"), (1, "DOUBLE")]).on_hover_text(t("TA's +halfshot and +doubleshot")).changed() {
            game.cheat(Cheat::Damage(damage));
        }
        rows.end(ui);
        ui.add_space(8.0);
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
        ui.add_space(8.0);
        rows.start(ui);
        ui.label(w::caption("THE GAME"));
        ui.horizontal(|ui| {
            let restricted = game.sim.allowed.is_some();
            if ui.add_enabled(restricted, ActionButton::secondary("UNLOCK ALL").size(half, 30.0)).on_hover_text(t("Every unit may be built, whatever the mission allows (+unlock)")).clicked() {
                game.cheat(Cheat::Unlock);
            }
            if ui.add(ActionButton::danger("WIN NOW").size(half, 30.0)).on_hover_text(t("Your enemies surrender (+win)")).clicked() {
                game.cheat(Cheat::Win);
            }
        });
        rows.end(ui);
    }

    /// The battle's units: what may be done to those selected, and the spawn tool (each row kept in
    /// `rows`, a heading with the row after it).
    fn unit_rows(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, rows: &mut Rows) {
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

        rows.start(ui);
        panel::section(ui, "SPAWN UNITS");
        self.spawn_picker(ui, vfs, game, rows);
    }

    /// The spawn tool: a unit (searched by name or key), how many, for whom (its rows kept in
    /// `rows`, which has the first open, under the heading).
    fn spawn_picker(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, rows: &mut Rows) {
        let width = ui.available_width();
        let ctx = ui.ctx().clone();
        ui.add(egui::TextEdit::singleline(&mut self.cheats.search).hint_text(t("Search units by name")).desired_width(width).margin(egui::Margin::symmetric(8, 5)));
        rows.end(ui);
        ui.add_space(4.0);
        rows.start(ui);
        let query = self.cheats.search.trim().to_string();
        if self.cheats.listed.as_ref().is_none_or(|(q, _)| *q != query) {
            let found = find_unit_types(&game.sim, &query);
            self.cheats.listed = Some((query, found));
        }
        let list = self.cheats.listed.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
        panel::well(ui, |ui| {
            // (Its rows close together, so many of them whole.)
            ui.spacing_mut().item_spacing.y = 0.0;
            let area = egui::ScrollArea::vertical().id_salt("spawn_list").max_height(ROW * self.cheats.rows_listed as f32).auto_shrink([false, false]);
            ta_ui::scroll::show_rows(ui, area, ta_ui::scroll::Behind::Well, ROW, list.len(), |ui, rows| {
                ui.set_width(ui.available_width());
                for &type_id in &list[rows] {
                    let chosen = self.cheats.chosen == Some(type_id);
                    let pic = self.cameo(&ctx, vfs, game, type_id);
                    let ty = game.sim.types.get(type_id);
                    let detail = format!("{} · {}", ty.name, ty.def.side);
                    let (rect, response) = ui.allocate_exact_size(EVec2::new(ui.available_width(), ROW), egui::Sense::click());
                    let painter = ui.painter();
                    if chosen {
                        painter.rect_filled(rect, 2.0, pal().accent_deep);
                    } else if response.hovered() {
                        painter.rect_filled(rect, 2.0, pal().panel_hi);
                    }
                    let icon = egui::Rect::from_min_size(rect.min + EVec2::new(3.0, 2.0), EVec2::splat(ROW - 4.0));
                    match pic {
                        Some(tex) => {
                            painter.image(tex.id(), icon, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        None => {
                            painter.rect_filled(icon, 2.0, pal().inset);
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
        ui.add_space(8.0);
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
                egui::ComboBox::from_id_salt("spawn_owner").selected_text(label(game, owner)).width(ui.available_width() - 8.0).truncate().show_ui(ui, |ui| {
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
    panel::strip(ctx, "spawn_hint", Align2::CENTER_BOTTOM, EVec2::new(clear.center, -clear.bottom - 60.0), |ui| {
        ui.label(RichText::new(text).font(strong(13.5)).color(pal().accent_bright));
    });
}
