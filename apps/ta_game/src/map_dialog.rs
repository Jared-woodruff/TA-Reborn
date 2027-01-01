//! The choice of battlefield, in a dialog, a skirmish's and the lobby's host's alike: the maps to choose from (a search,
//! where they come from, their order) beside the one pointed out, on a sand table of its own, with what it is and who is
//! without it. The battle has it once it is chosen, not every one looked at on the way.

use egui::{Align, Color32, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ta_ui::i18n::{of_map, t, td, tf, upper};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::scroll::{self, Behind};
use ta_ui::widgets::{self as w};

use crate::map_list::Choice;
use crate::page_fit::PageFit;
use crate::setup::{Assets, MapEntry};
use crate::theme::*;

/// The width of the list, and the gap beside it.
const LIST: f32 = 300.0;
const GAP: f32 = 22.0;

/// The dialog while it is open.
pub struct Choosing {
    /// The map pointed out, and whether to bring it into view.
    map: String,
    reveal: bool,
}

/// For whom a map is chosen.
pub struct Asking<'a> {
    /// The dialog's name to the interface.
    pub id: &'a str,
    /// How many play: a map with fewer starts has its count of players in red.
    pub players: usize,
    /// Those a map is missing at, each told in full (nobody, where one plays alone).
    pub lacking: &'a dyn Fn(&MapEntry) -> Vec<String>,
}

/// What came of it this frame.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Open,
    /// Closed without another map.
    Closed,
    Chosen(String),
}

impl Choosing {
    /// Opened with the battle's `map` pointed out.
    pub fn of(map: &str) -> Choosing {
        Choosing { map: map.to_string(), reveal: true }
    }

    /// Shows it. `choice`: what the list shows; `seed`: for a map at random.
    pub fn show(&mut self, ctx: &egui::Context, assets: &Assets, choice: &mut Choice, seed: &mut u64, asking: &Asking) -> Outcome {
        let fit = PageFit::of(ctx, asking.id, (ctx.content_rect().width() - 130.0).clamp(760.0, 1080.0).floor(), (330.0, 640.0));
        let dialog = Panel::new("BATTLEFIELD").subtitle("CHOOSE WHERE THE BATTLE IS FOUGHT").width(fit.width).exit(Exit::Close);
        let response = panel::modal(ctx, asking.id, dialog, true, |ui| {
            let top = ui.cursor().top();
            let foot = top + fit.body;
            let mut chosen = false;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(LIST);
                    chosen |= self.list(ui, assets, choice, seed, asking, foot);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    chosen |= self.told(ui, assets, &fit, asking, foot);
                });
            });
            chosen |= panel::enter_goes_ahead(ui.ctx(), ui.layer_id());
            (chosen, ui.min_rect().bottom().max(foot) - top)
        });
        let (chosen, tall) = response.inner;
        fit.drawn(ctx, response.rect.height(), tall);
        if chosen {
            Outcome::Chosen(self.map.clone())
        } else if response.exit {
            Outcome::Closed
        } else {
            Outcome::Open
        }
    }

    /// The list, down to `foot`; true once a map is chosen in it (a double click; Enter, or a
    /// gamepad's A, on the one pointed out).
    fn list(&mut self, ui: &mut Ui, assets: &Assets, choice: &mut Choice, seed: &mut u64, asking: &Asking, foot: f32) -> bool {
        ui.spacing_mut().item_spacing.x = 8.0;
        let maps = &assets.selectable_maps;
        let shown = choice.shown(maps);
        panel::section(ui, &if choice.narrowed() { tf("MAPS · {shown} OF {n}", &[("shown", &shown.len()), ("n", &maps.len())]) } else { tf("MAPS · {n}", &[("n", &maps.len())]) });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let search = w::search_field(ui, &mut choice.words, t("Search maps and planets…"), LIST - 6.0 - 32.0, None);
            let size = vec2(32.0, search.rect.height());
            if w::glyph_button(ui, w::Glyph::Shuffle, size, w::Tone::Secondary, maps.len() > 1).on_hover_text(t("A map at random, with room for these players")).clicked()
                && let Some(map) = at_random(maps, choice, seed, asking.players, &self.map)
            {
                *self = Choosing::of(&maps[map].name);
            }
        });
        ui.add_space(4.0);
        // Where the maps come from, and their order (the one pointed out brought into view after a
        // change).
        self.reveal |= choice.controls(ui, asking.id, maps, LIST);
        // Up and down the list, the arrow keys.
        let current = maps.iter().position(|m| m.name == self.map).unwrap_or(usize::MAX);
        if let Some(next) = panel::step_through(&choice.shown(maps), current, panel::list_arrows(ui)) {
            *self = Choosing::of(&maps[next].name);
        }
        ui.add_space(4.0);
        let mut chosen = false;
        let reveal = std::mem::take(&mut self.reveal);
        panel::well(ui, |ui| {
            let room = (foot - 6.0 - ui.cursor().top()).max(150.0);
            ui.set_min_height(room);
            let height = scroll::whole_rows(room, panel::LIST_ROW + 1.0, 1.0);
            let area = egui::ScrollArea::vertical().id_salt((asking.id, "list")).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
            scroll::show(ui, area, Behind::Well, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let shown = choice.shown(maps);
                if shown.is_empty() && choice.narrowed() {
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(t("No map matches. Try another word, or clear the search.")).color(STEEL)).wrap());
                    if ui.add(w::ActionButton::secondary("CLEAR")).clicked() {
                        choice.clear();
                    }
                }
                // (The favourites first under their heading; put in order by origin, each origin's
                // name over its maps.)
                let (headings, counts) = choice.headings(maps, &shown);
                let mut last = None;
                for (at, m) in shown.iter().map(|&i| &maps[i]).enumerate() {
                    if let Some(heading) = headings[at].filter(|heading| last != Some(*heading)) {
                        last = Some(heading);
                        crate::map_list::heading(ui, heading, counts.iter().find(|(h, _)| *h == heading).map_or(0, |(_, n)| *n));
                    }
                    // (A map someone lacks, or has another version of, or without room for everyone who
                    // plays: its count of players in red, and why under the pointer.)
                    let lacking = (asking.lacking)(m);
                    let short = m.start_positions < asking.players;
                    let count = RichText::new(tf("{n}P", &[("n", &m.start_positions)])).font(strong(11.5));
                    let count = if short || !lacking.is_empty() { count.color(RED) } else { count };
                    let on = m.name == self.map;
                    let mut row = crate::map_list::row(ui, m, on, count);
                    if on {
                        ta_ui::pad::main_control(&row);
                    }
                    if reveal && on {
                        scroll::centre_row(ui, &row);
                    }
                    if !lacking.is_empty() {
                        row = row.on_hover_text(format!("{}\n{}", t("Not everyone in the lobby has this map:"), lacking.join("\n")));
                    } else if short {
                        row = row.on_hover_text(tf("Room for {n} of the {players} players set up", &[("n", &m.start_positions), ("players", &asking.players)]));
                    }
                    let keyed = row.clicked() && !row.clicked_by(egui::PointerButton::Primary);
                    chosen |= row.double_clicked() || keyed && on;
                    if row.clicked() {
                        self.map.clone_from(&m.name);
                    }
                }
            });
        });
        chosen
    }

    /// The map pointed out, down to `foot`: on its table, its name and what it is, who is without it;
    /// true once it is chosen.
    fn told(&self, ui: &mut Ui, assets: &Assets, fit: &PageFit, asking: &Asking, foot: f32) -> bool {
        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
        let ctx = ui.ctx().clone();
        let Some(m) = assets.selectable_maps.iter().find(|m| m.name == self.map) else { return false };
        let across = ui.available_width();
        let below = fit.part(&ctx, "below the map", 130.0);
        let free = foot - ui.cursor().top() - below;
        let aspect = crate::map_preview::picture(&ctx, assets, &m.name, across - 10.0).map_or(1.3, |p| p.aspect());
        let tall = free.clamp(140.0, crate::sand_table::height_for(across, aspect).max(140.0)).floor();
        let (frame, _) = ui.allocate_exact_size(vec2(across, tall), Sense::hover());
        if let Some(placed) = crate::sand_table::show(ui, assets, asking.id, &m.name, frame) {
            // (Its starts numbered as the map has them: whose each is, the page deals once it is
            // chosen.)
            let starts = m.info.schemas.first().map(|sc| sc.start_positions.iter().take(m.start_positions).copied().collect::<Vec<_>>()).unwrap_or_default();
            placed.starts(ui.painter(), starts.iter().enumerate().map(|(i, &(_, x, z))| ((x, z), Color32::from_gray(66), i + 1)));
            placed.hint(ui, asking.id, "");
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
        let mut aside = ui.new_child(UiBuilder::new().id_salt((asking.id, "choose")).max_rect(at).layout(Layout::top_down(Align::Max)));
        let chosen = panel::hero_button(&mut aside, "CHOOSE", button, true).clicked();
        ui.scope(|ui| {
            ui.set_max_width(across - button.x - 16.0);
            facts(ui, m, across - button.x - 16.0);
        });
        let lacking = (asking.lacking)(m);
        if !lacking.is_empty() {
            ui.add(egui::Label::new(RichText::new(lacking.join("\n")).font(body(12.5)).color(RED)).wrap());
        }
        fit.measured(&ctx, "below the map", 130.0, (ui.cursor().top() - under).max(54.0));
        chosen
    }
}

/// A map at random but `now`, by its place among `maps`: of those the list shows (`choice`) with a start for each of
/// `players`, else of all those with one (all of them shown again then). None where there is none.
pub fn at_random(maps: &[MapEntry], choice: &mut Choice, seed: &mut u64, players: usize, now: &str) -> Option<usize> {
    let fits = |pool: Vec<usize>| -> Vec<usize> { pool.into_iter().filter(|&i| maps[i].name != now && maps[i].start_positions >= players).collect() };
    let mut pool = fits(choice.shown(maps));
    if pool.is_empty() {
        pool = fits((0..maps.len()).collect());
    }
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let chosen = *pool.get(((*seed >> 33) % pool.len().max(1) as u64) as usize)?;
    if !choice.accepts(&maps[chosen]) {
        choice.clear();
    }
    Some(chosen)
}

/// What map `m` is, under its name (`across` wide): its world, its size and how many it is for; what
/// is said of it, two lines at most (the rest under the pointer); its wind, tides and gravity.
fn facts(ui: &mut Ui, m: &MapEntry, across: f32) {
    ui.label(RichText::new(tf("{planet} · {size} · UP TO {n} PLAYERS", &[("planet", &upper(td(&m.planet))), ("size", &m.size), ("n", &m.start_positions)])).font(strong(11.5)).color(CREAM));
    if !m.description.is_empty() {
        let told = of_map(&m.description);
        let mut words = egui::text::LayoutJob::simple(told.clone(), body(13.0), TEXT, across);
        words.wrap.max_rows = 2;
        words.wrap.overflow_character = Some('…');
        let shown = ui.add(egui::Label::new(words));
        if shown.rect.height() > 0.0 {
            shown.on_hover_text(told);
        }
    }
    ui.add_space(2.0);
    let i = &m.info;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let whole = |v: f64| format!("{v:.0}");
        w::tag(ui, &tf("WIND {low}–{high}", &[("low", &whole(i.min_wind / 100.0)), ("high", &whole(i.max_wind / 100.0))]), STEEL);
        w::tag(ui, &tf("TIDAL {n}", &[("n", &whole(i.tidal_strength))]), STEEL);
        w::tag(ui, &tf("GRAVITY {n}", &[("n", &whole(i.gravity))]), STEEL);
        // (Acid seas eat what goes in them: TA's `waterdoesdamage`.)
        if i.water_does_damage && i.water_damage > 0.0 {
            w::tag(ui, &tf("ACID SEA · {n} DAMAGE A SECOND", &[("n", &whole(i.water_damage))]), RED);
        }
    });
}
