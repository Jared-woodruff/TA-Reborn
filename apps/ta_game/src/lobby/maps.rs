//! The host's choice of battlefield, in a dialog: the maps to choose from (a search, where they come
//! from, their order) beside the one pointed out, on a sand table of its own, with what it is and
//! who in the lobby is without it. The others are told of a map once it is chosen, not of every one
//! looked at on the way.

use egui::{Align, Color32, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ta_net::MapStatus;
use ta_ui::i18n::{t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::scroll::{self, Behind};
use ta_ui::widgets::{self as w};

use super::page::{View, guests, map_tip};
use super::{NetLobby, Role};
use crate::page_fit::PageFit;
use crate::setup::{Assets, MapEntry};
use crate::theme::*;

/// The width of the list, and the gap beside it.
const LIST: f32 = 300.0;
const GAP: f32 = 22.0;

/// The dialog while it is open.
pub(super) struct Choosing {
    /// The map pointed out, and whether to bring it into view.
    map: String,
    reveal: bool,
}

impl Choosing {
    /// Opened with the battle's `map` pointed out.
    pub(super) fn of(map: &str) -> Choosing {
        Choosing { map: map.to_string(), reveal: true }
    }
}

impl NetLobby {
    /// The dialog of the maps, while it is open (not past the countdown's start, which leaves the
    /// map be): the one chosen in it is the battle's.
    pub(super) fn maps_shown(&mut self, ctx: &egui::Context, v: &mut View) {
        let Some(mut choosing) = self.choosing.take().filter(|_| v.host && !v.counting) else { return };
        let fit = PageFit::of(ctx, "lobby_maps", (ctx.content_rect().width() - 130.0).clamp(760.0, 1080.0).floor(), (330.0, 640.0));
        let dialog = Panel::new("BATTLEFIELD").subtitle("CHOOSE WHERE THE BATTLE IS FOUGHT").width(fit.width).exit(Exit::Close);
        let response = panel::modal(ctx, "lobby_maps", dialog, true, |ui| {
            let top = ui.cursor().top();
            let foot = top + fit.body;
            let mut chosen = false;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(LIST);
                    chosen |= self.map_list(ui, v, &mut choosing, foot);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    chosen |= self.map_told(ui, v, &fit, &choosing.map, foot);
                });
            });
            chosen |= panel::enter_goes_ahead(ui.ctx(), ui.layer_id());
            (chosen, ui.min_rect().bottom().max(foot) - top)
        });
        let (chosen, tall) = response.inner;
        fit.drawn(ctx, response.rect.height(), tall);
        if chosen {
            if self.state.map != choosing.map {
                self.state.map = choosing.map;
                v.changed = true;
            }
        } else if !response.exit {
            self.choosing = Some(choosing);
        }
    }

    /// The list, down to `foot`; true once a map is chosen in it (a double click; Enter, or a
    /// gamepad's A, on the one pointed out).
    fn map_list(&mut self, ui: &mut Ui, v: &View, choosing: &mut Choosing, foot: f32) -> bool {
        ui.spacing_mut().item_spacing.x = 8.0;
        let maps = &v.assets.selectable_maps;
        let shown = self.map_choice.shown(maps);
        panel::section(ui, &if self.map_choice.narrowed() { tf("MAPS · {shown} OF {n}", &[("shown", &shown.len()), ("n", &maps.len())]) } else { tf("MAPS · {n}", &[("n", &maps.len())]) });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let search = w::search_field(ui, &mut self.map_choice.words, t("Search maps…"), LIST - 6.0 - 32.0, None);
            let size = vec2(32.0, search.rect.height());
            if w::glyph_button(ui, w::Glyph::Shuffle, size, w::Tone::Secondary, maps.len() > 1).on_hover_text(t("A map at random, with room for these players")).clicked()
                && let Some(map) = self.random_map(v.assets, &choosing.map)
            {
                *choosing = Choosing::of(&map);
            }
        });
        ui.add_space(4.0);
        // Where the maps come from, and their order (the one pointed out brought into view after a
        // change).
        choosing.reveal |= self.map_choice.controls(ui, "mp_maps", maps, LIST);
        // Up and down the list, the arrow keys.
        let current = maps.iter().position(|m| m.name == choosing.map).unwrap_or(usize::MAX);
        if let Some(next) = panel::step_through(&self.map_choice.shown(maps), current, panel::list_arrows(ui)) {
            *choosing = Choosing::of(&maps[next].name);
        }
        ui.add_space(4.0);
        let mut chosen = false;
        let reveal = std::mem::take(&mut choosing.reveal);
        panel::well(ui, |ui| {
            let room = (foot - 6.0 - ui.cursor().top()).max(150.0);
            ui.set_min_height(room);
            let height = scroll::whole_rows(room, panel::LIST_ROW + 1.0, 1.0);
            let area = egui::ScrollArea::vertical().id_salt("mp_maps").max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
            scroll::show(ui, area, Behind::Well, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let shown = self.map_choice.shown(maps);
                if shown.is_empty() && self.map_choice.narrowed() {
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(t("No map matches. Try another word, or clear the search.")).color(STEEL)).wrap());
                    if ui.add(w::ActionButton::secondary("CLEAR")).clicked() {
                        self.map_choice.clear();
                    }
                }
                // (The favourites first under their heading; put in order by origin, each origin's
                // name over its maps.)
                let (headings, counts) = self.map_choice.headings(maps, &shown);
                let players = self.state.slots.iter().filter(|s| s.kind.plays()).count();
                let people = guests(&self.state);
                let mut last = None;
                for (at, m) in shown.iter().map(|&i| &maps[i]).enumerate() {
                    if let Some(heading) = headings[at].filter(|heading| last != Some(*heading)) {
                        last = Some(heading);
                        crate::map_list::heading(ui, heading, counts.iter().find(|(h, _)| *h == heading).map_or(0, |(_, n)| *n));
                    }
                    // (A map someone in the lobby lacks, or has another version of, or without room for
                    // everyone who plays: its count of players in red, and why under the pointer.)
                    let lacking = self.without(&people, m);
                    let short = m.start_positions < players;
                    let count = RichText::new(tf("{n}P", &[("n", &m.start_positions)])).font(strong(11.5));
                    let count = if short || !lacking.is_empty() { count.color(RED) } else { count };
                    let on = m.name == choosing.map;
                    let mut row = crate::map_list::row(ui, m, on, count);
                    if on {
                        ta_ui::pad::main_control(&row);
                    }
                    if reveal && on {
                        row.scroll_to_me(Some(Align::Center));
                    }
                    if !lacking.is_empty() {
                        row = row.on_hover_text(format!("{}\n{}", t("Not everyone in the lobby has this map:"), lacking.join("\n")));
                    } else if short {
                        row = row.on_hover_text(tf("Room for {n} of the {players} players set up", &[("n", &m.start_positions), ("players", &players)]));
                    }
                    let keyed = row.clicked() && !row.clicked_by(egui::PointerButton::Primary);
                    chosen |= row.double_clicked() || keyed && on;
                    if row.clicked() {
                        choosing.map.clone_from(&m.name);
                    }
                }
            });
        });
        chosen
    }

    /// The map pointed out (`map`), down to `foot`: on its table, its name and what it is, who is
    /// without it; true once it is chosen.
    fn map_told(&self, ui: &mut Ui, v: &View, fit: &PageFit, map: &str, foot: f32) -> bool {
        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
        let ctx = ui.ctx().clone();
        let Some(m) = v.assets.selectable_maps.iter().find(|m| m.name == map) else { return false };
        let across = ui.available_width();
        let below = fit.part(&ctx, "below the map", 130.0);
        let free = foot - ui.cursor().top() - below;
        let aspect = crate::map_preview::picture(&ctx, v.assets, &m.name, across - 10.0).map_or(1.3, |p| p.aspect());
        let tall = free.clamp(140.0, crate::sand_table::height_for(across, aspect).max(140.0)).floor();
        let (frame, _) = ui.allocate_exact_size(vec2(across, tall), Sense::hover());
        if let Some(placed) = crate::sand_table::show(ui, v.assets, "lobby_choice", &m.name, frame) {
            // (Its starts numbered as the map has them: whose each is, the page deals once it is
            // chosen.)
            let starts = m.info.schemas.first().map(|sc| sc.start_positions.iter().take(m.start_positions).copied().collect::<Vec<_>>()).unwrap_or_default();
            placed.starts(ui.painter(), starts.iter().enumerate().map(|(i, &(_, x, z))| ((x, z), Color32::from_gray(66), i + 1)));
            placed.hint(ui, "lobby_choice", "");
        }
        let under = ui.cursor().top();
        ui.add_space(2.0);
        let title = ui.cursor().top();
        let button = vec2(w::ActionButton::primary("CHOOSE").width_in(ui).max(150.0) + 30.0, 48.0);
        ui.scope(|ui| {
            ui.set_max_width(across - button.x - 16.0);
            w::fitted_title(ui, &m.title, 26.0, TEXT_BRIGHT);
        });
        // CHOOSE at the right of the name and of what it is.
        let at = Rect::from_min_size(pos2(ui.max_rect().right() - button.x, title), button);
        let mut aside = ui.new_child(UiBuilder::new().id_salt("lobby_choose").max_rect(at).layout(Layout::top_down(Align::Max)));
        let chosen = panel::hero_button(&mut aside, "CHOOSE", button, true).clicked();
        ui.scope(|ui| {
            ui.set_max_width(across - button.x - 16.0);
            crate::menu::map_facts(ui, m, across - button.x - 16.0);
        });
        let lacking = self.without(&guests(&self.state), m);
        if !lacking.is_empty() {
            ui.add(egui::Label::new(RichText::new(lacking.join("\n")).font(body(12.5)).color(RED)).wrap());
        }
        fit.measured(&ctx, "below the map", 130.0, (ui.cursor().top() - under).max(54.0));
        chosen
    }

    /// Those of `people` (the lobby's `guests`) without map `m`, or with another version of it: each
    /// told in full.
    fn without(&self, people: &[(u8, String)], m: &MapEntry) -> Vec<String> {
        let Some(Role::Host(host)) = self.role.as_ref().filter(|_| !people.is_empty()) else { return Vec::new() };
        let ours = self.own_maps.get(&m.name.to_ascii_lowercase()).copied();
        let told = |(peer, name): &(u8, String)| {
            let status = MapStatus::of(ours, host.peer_map(*peer, &m.name));
            matches!(status, MapStatus::Missing | MapStatus::Other).then(|| map_tip(name, status))
        };
        people.iter().filter_map(told).collect()
    }

    /// A map at random but `now`: of those the list shows with room for everyone who plays, else of
    /// all those with room.
    pub(super) fn random_map(&mut self, assets: &Assets, now: &str) -> Option<String> {
        let players = self.state.slots.iter().filter(|s| s.kind.plays()).count().max(2);
        let maps = &assets.selectable_maps;
        let fits = |pool: Vec<usize>| -> Vec<usize> { pool.into_iter().filter(|&i| maps[i].name != now && maps[i].start_positions >= players).collect() };
        let mut pool = fits(self.map_choice.shown(maps));
        if pool.is_empty() {
            pool = fits((0..maps.len()).collect());
        }
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let chosen = &maps[*pool.get(((self.seed >> 33) % pool.len().max(1) as u64) as usize)?];
        if !self.map_choice.accepts(chosen) {
            self.map_choice.clear();
        }
        Some(chosen.name.clone())
    }
}
