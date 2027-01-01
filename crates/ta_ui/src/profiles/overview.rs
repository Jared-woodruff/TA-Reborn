//! A service record at a glance: the tallies that matter, stamped on plates; where the career's
//! XP came from; a ledger of the modes played and the best battles; the favourite units and
//! factions, each on a gauge; and the latest battles.

use std::sync::Arc;

use egui::{Color32, Galley, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use ta_config::achievements;
use ta_config::profiles::{Allegiance, Career, MatchMode, MatchRecord};

use super::career::{CareerData, duration, mode_label, utc_date};
use crate::i18n::{grouped, n, t, tf, upper};
use crate::metal;
use crate::steel::{self, Lamp, Works};
use crate::theme::*;
use crate::widgets;

/// The career's XP by source, of the XP the head counts ([`Career::total_xp`]): the battles' XP
/// ([`Career::xp`], each battle at its own rate) shared out by what earned it, in proportion to the
/// career's totals as every battle scores them (each battle's own split differs a little: shares,
/// not amounts, are shown), and the achievements' rewards.
pub fn xp_shares(career: &Career) -> Vec<(&'static str, Color32, u64)> {
    let built = career.units_built;
    let sources = [
        (n("Kills"), RED, career.kills.saturating_mul(20)),
        (n("Construction"), WARN, built.saturating_mul(10).saturating_add(career.buildings_built.min(built).saturating_mul(15))),
        (n("Captures"), SKY, career.units_captured.saturating_mul(30)),
        (n("Economy"), GREEN, career.metal_gathered / 100 + career.energy_gathered / 1000),
        (n("Time played"), STEEL, career.played_seconds / 30 * 5),
        (n("Result"), CREAM, career.matches_finished.saturating_mul(100).saturating_add(career.wins.saturating_mul(300))),
    ];
    let battles = shared_out(career.xp, &sources.map(|(_, _, weight)| weight));
    let mut parts: Vec<_> = sources.iter().zip(battles).map(|(&(label, color, _), xp)| (label, color, xp)).collect();
    parts.push((n("Achievements"), LIVE_BRIGHT, career.achievement_xp()));
    parts.into_iter().filter(|(_, _, xp)| *xp > 0).collect()
}

/// `total` shared out in proportion to `weights`, in whole numbers that add up to it (the largest
/// remainders rounded up); nothing when the weights are nothing.
fn shared_out<const N: usize>(total: u64, weights: &[u64; N]) -> [u64; N] {
    let sum: u128 = weights.iter().map(|w| u128::from(*w)).sum();
    if sum == 0 { return [0; N]; }
    let exact = weights.map(|w| u128::from(total) * u128::from(w));
    let mut out = exact.map(|x| (x / sum) as u64);
    let short = total.saturating_sub(out.iter().sum());
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by(|a, b| (exact[*b] % sum).cmp(&(exact[*a] % sum)).then(a.cmp(b)));
    for i in order.into_iter().take(short as usize) { out[i] += 1; }
    out
}

/// The overview; `short`, in a short dialog (the game's dossier in a small window), its tallies
/// on lower plates.
pub fn overview(ui: &mut Ui, data: &CareerData, short: bool) {
    let c = &data.career;
    let earned = achievements::ALL.iter().filter(|a| a.is_unlocked(c)).count();
    let rate = (c.wins * 100).checked_div(c.matches_finished).map_or_else(String::new, |percent| tf("{percent}% won", &[("percent", &percent)]));
    // (The parts a column's gap apart, whatever the rows' own spacing; closer in a short
    // dossier.)
    let gap = (if short { space::M } else { space::L } - ui.spacing().item_spacing.y).max(0.0);
    tiles(ui, short, &[
        (n("BATTLES FINISHED"), grouped(c.matches_finished), String::new()),
        (n("VICTORIES"), grouped(c.wins), rate),
        (n("TIME PLAYED"), duration(c.played_seconds), String::new()),
        (n("ACHIEVEMENTS"), format!("{earned} / {}", achievements::ALL.len()), String::new()),
        (n("CAREER XP"), grouped(c.total_xp()), String::new()),
    ]);
    ui.add_space(gap);
    if xp_by_source(ui, c, short) {
        ui.add_space(gap);
    }
    pairs(ui, c, gap);
    if !data.history.is_empty() {
        ui.add_space(gap);
        recent(ui, &data.history);
    }
    note(ui, gap);
}

/// A table of a career, for a page that has places of its own for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Table {
    Modes,
    Best,
    Favourites,
    Factions,
    Sources,
}

impl Table {
    /// What it goes by, not yet translated.
    pub fn heading(self) -> &'static str {
        match self {
            Table::Modes => n("BY MODE"),
            Table::Best => n("BEST BATTLES"),
            Table::Favourites => n("FAVOURITE UNITS"),
            Table::Factions => n("FACTIONS"),
            Table::Sources => n("XP BY SOURCE"),
        }
    }

    /// Whether there is anything to it: where a career's XP came from, once it has some.
    pub fn holds(self, career: &Career) -> bool {
        self != Table::Sources || xp_shares(career).iter().any(|(_, _, xp)| *xp > 0)
    }

    /// What it holds, without its heading.
    pub fn show(self, ui: &mut Ui, career: &Career) {
        match self {
            Table::Modes => by_mode(ui, career),
            Table::Best => best_battles(ui, career),
            Table::Favourites => favourite_units(ui, career),
            Table::Factions => factions(ui, career),
            Table::Sources => sources(ui, career, false, false),
        }
    }
}

/// What there is to know of all of them, under them.
pub fn tables_note(ui: &mut Ui) {
    ui.add(egui::Label::new(RichText::new(t("Favourites reflect time played and units constructed. Older matches keep their earned XP; detailed statistics begin when recorded by this version."))
        .font(body(12.0)).color(STEEL)).wrap());
}

fn pairs(ui: &mut Ui, c: &Career, gap: f32) {
    let table = |ui: &mut Ui, of: Table| {
        widgets::card_title(ui, of.heading());
        of.show(ui, c);
    };
    pair(ui, "modes", gap, &|ui: &mut Ui| table(ui, Table::Modes), &|ui: &mut Ui| table(ui, Table::Best));
    ui.add_space(gap);
    pair(ui, "favourites", gap, &|ui: &mut Ui| table(ui, Table::Favourites), &|ui: &mut Ui| table(ui, Table::Factions));
}

fn note(ui: &mut Ui, gap: f32) {
    ui.add_space(gap);
    tables_note(ui);
}

/// A tally's plate: its height, its margin inside, its name's top and its figure's foot from
/// its edges, its figure's size.
const PLATE: (f32, f32, f32, f32, f32) = (78.0, 16.0, 11.0, 13.0, 30.0);
/// A tally's plate in a short dossier (the game's in a small window).
const PLATE_SHORT: (f32, f32, f32, f32, f32) = (56.0, 14.0, 7.0, 9.0, 25.0);

/// The tallies, each on glass in a small steel frame: its name above, its figure in worn metal
/// below, and a note beside the figure (a share won). `short`: lower ones.
fn tiles(ui: &mut Ui, short: bool, values: &[(&str, String, String)]) {
    let width = ui.available_width();
    let cols = if width >= 640.0 { values.len() } else if width >= 300.0 { 3.min(values.len()) } else { 2 };
    let gap = space::M;
    let tile_w = ((width - gap * (cols - 1) as f32) / cols as f32).floor();
    let (height, inside, top, under, size) = if short { PLATE_SHORT } else { PLATE };
    let room = tile_w - 2.0 * inside;
    for (r, row) in values.chunks(cols).enumerate() {
        if r > 0 {
            ui.add_space((gap - ui.spacing().item_spacing.y).max(0.0));
        }
        let laid: Vec<_> = row.iter().map(|(label, value, note)| tally(ui, label, value, note, room, size)).collect();
        // (A name over two lines lowers its row's plates: never down onto the figures.)
        let height = laid
            .iter()
            .map(|(caption, figure, _)| {
                let (cap_top, cap_foot) = metal::cap_band(figure);
                top + caption.size().y + space::XS + (cap_foot - cap_top) + under
            })
            .fold(height, f32::max)
            .ceil();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for ((label, value, note), (caption, figure, aside)) in row.iter().zip(laid) {
                let (rect, response) = ui.allocate_exact_size(vec2(tile_w, height), Sense::hover());
                let words = if note.is_empty() { format!("{}: {value}", t(label)) } else { format!("{}: {value}, {note}", t(label)) };
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words.clone()));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                // (Shrunk to fit, a name stands on the line the others stand on.)
                let line = metal::cap_band(&widgets::galley(ui, RichText::new(t(label)).font(strong(11.5)))).1;
                let caption_at = pos2(rect.min.x + inside, rect.min.y + top + line - metal::cap_band(&caption).1);
                let painter = ui.painter();
                painter.add(metal::riveted_plate(ui.ctx(), rect, PANEL, 0.0));
                painter.galley(caption_at, caption, STEEL);
                // (The figure's capitals stand a set height over the plate's foot; the note's
                // last line on the same line.)
                let foot = rect.max.y - under;
                let (_, cap_foot) = metal::cap_band(&figure);
                metal::embossed(painter, pos2(rect.min.x + inside, foot - cap_foot), figure, CREAM_BRIGHT);
                if let Some(aside) = aside {
                    let (_, aside_foot) = metal::cap_band(&aside);
                    let last = aside.rows.last().map_or(0.0, |row| row.pos.y - aside.rows[0].pos.y);
                    painter.galley(pos2(rect.max.x - inside - aside.size().x, foot - aside_foot - last), aside, LIVE_BRIGHT);
                }
            }
        });
    }
}

/// A tally's name, figure and note laid out for a plate `room` wide inside: the name shrunk a
/// little to fit, else over two lines (cut short after them); the note on the figure's line
/// beside it, else over two smaller lines there, else left out (its words are still the
/// plate's, for screen readers).
fn tally(ui: &Ui, label: &str, value: &str, note: &str, room: f32, size: f32) -> (Arc<Galley>, Arc<Galley>, Option<Arc<Galley>>) {
    const NAME: f32 = 11.5;
    const LEAST: f32 = 0.75;
    let name = |size: f32| RichText::new(t(label)).font(strong(size)).color(STEEL);
    let caption = if widgets::galley(ui, name(NAME * LEAST)).size().x <= room {
        widgets::fitted_galley(ui, name, NAME, room, LEAST)
    } else {
        // (Two lines at most, close together over the figure: the rest cut short.)
        let wrapping = egui::text::TextWrapping { max_width: room, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
        egui::WidgetText::from(name(NAME).line_height(Some(NAME + 1.0))).into_galley_impl(ui.ctx(), ui.style(), wrapping, egui::TextStyle::Body.into(), ui.text_valign())
    };
    let number = |size: f32| RichText::new(value).font(display(size)).color(CREAM_BRIGHT);
    // (Hours and minutes are words as well in some languages: smaller, not cut.)
    let figure = widgets::fitted_galley(ui, number, size, room, 0.42);
    if note.is_empty() {
        return (caption, figure, None);
    }
    const APART: f32 = 10.0;
    let line = widgets::galley(ui, RichText::new(note).font(strong(12.5)).color(LIVE_BRIGHT));
    let beside = room - figure.size().x - APART;
    if line.size().x <= beside {
        return (caption, figure, Some(line));
    }
    let stacked = widgets::wrapped_galley(ui, RichText::new(note).font(strong(11.0)).color(LIVE_BRIGHT), beside.max(1.0));
    if stacked.rows.len() <= 2 && !stacked.elided && stacked.size().x <= beside + 0.5 {
        return (caption, figure, Some(stacked));
    }
    (caption, figure, None)
}

/// Where the career's XP came from: a gauge of its sources' shares, and their names under it,
/// each by a lamp of its colour. Nothing (false) when there is no XP yet.
fn xp_by_source(ui: &mut Ui, career: &Career, short: bool) -> bool {
    if !Table::Sources.holds(career) {
        return false;
    }
    card(ui, |ui| sources(ui, career, short, true));
    true
}

/// [`xp_by_source`]'s gauge and names, with its heading (`headed`) or without.
fn sources(ui: &mut Ui, career: &Career, short: bool, headed: bool) {
    let shares = xp_shares(career);
    let total: u64 = shares.iter().map(|(_, _, xp)| *xp).sum::<u64>().max(1);
    let text: Vec<String> = shares.iter().map(|(label, _, xp)| match (xp * 100 + total / 2) / total {
        0 => format!("{} <1%", t(label)),
        percent => format!("{} {percent}%", t(label)),
    }).collect();
    const BAR: f32 = 18.0;
    let (bar, response) = if short && ui.available_width() >= 420.0 {
        // (In a short dossier, the heading beside its gauge, its capitals level with the
        // gauge: a line less, for the cards under it to come into sight.)
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), BAR), Sense::hover());
        let (top, foot) = metal::cap_band(&widgets::galley(ui, RichText::new(t("XP BY SOURCE")).font(strong(13.5))));
        let heading = widgets::card_title_at(ui, ui.painter(), pos2(row.min.x, row.center().y - (top + foot) / 2.0), n("XP BY SOURCE"));
        (Rect::from_min_max(pos2(heading.max.x + space::L, row.min.y), row.max), response)
    } else {
        if headed { widgets::card_title(ui, n("XP BY SOURCE")); }
        ui.allocate_exact_size(vec2(ui.available_width(), BAR), Sense::hover())
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text.join(", ")));
    let mut works = Works::new(ui.ctx(), 0.62);
    works.of(bar).fill(bar.shrink(2.0), BG_DEEP);
    works.lights_by(bar.shrink(4.5), |k, count| {
        // Each light in the colour of the source its middle falls to, every source with a light to itself.
        let (mut color, mut seen, mut nearest) = (GREEN, 0, u64::MAX);
        let at = (2 * k as u64 + 1) * total;
        for &(_, of, xp) in &shares {
            let (from, to) = (2 * count as u64 * seen, 2 * count as u64 * (seen + xp));
            let away = if (from..to).contains(&at) { 0 } else { from.abs_diff(at).min(to.abs_diff(at)) };
            if away < nearest { (color, nearest) = (of, away); }
            seen += xp;
        }
        (Lamp::Own(color), 1.0, 0.0)
    });
    works.slim(bar);
    ui.painter().add(works.done());
    if !short {
        ui.add_space(space::XS);
    }
    // (On one line, closer together where that keeps the last from a line of its own.)
    let names: Vec<_> = text.iter().map(|line| widgets::galley(ui, RichText::new(line).font(body(12.5)).color(TEXT))).collect();
    const APART: f32 = space::M + 2.0;
    let spare = ui.available_width() - names.iter().map(|name| 13.0 + name.size().x).sum::<f32>();
    let apart = Some(spare / (names.len() as f32 - 1.0).max(1.0) - 0.1).filter(|room| *room >= 6.0).map_or(APART, |room| room.min(APART));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(apart, 6.0);
        ui.spacing_mut().interact_size.y = 0.0;
        for ((_, color, _), galley) in shares.iter().zip(names) {
            let (rect, _) = ui.allocate_exact_size(vec2(13.0 + galley.size().x, galley.size().y), Sense::hover());
            steel::lamp(ui.painter(), pos2(rect.min.x + 4.0, rect.center().y), 10.0, Lamp::Own(*color), 1.0);
            ui.painter().galley(pos2(rect.min.x + 13.0, rect.min.y), galley, TEXT);
        }
    });
}

/// A card of the record, kept whole with its heading at a scroll area's edges
/// ([`super::card`]).
fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    super::card(ui, None, add);
}

/// Two cards side by side, as tall as each other (the taller as laid out last frame), or one
/// over the other where the room is narrow.
fn pair(ui: &mut Ui, key: &str, gap: f32, left: &dyn Fn(&mut Ui), right: &dyn Fn(&mut Ui)) {
    let width = ui.available_width();
    if width < 620.0 {
        card(ui, left);
        ui.add_space(gap);
        card(ui, right);
        return;
    }
    let id = ui.id().with(("ta_ui::profiles::overview::pair", key));
    let tallest = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    let half = ((width - widgets::COLUMN_GAP) / 2.0).floor();
    let mut natural = [0.0_f32; 2];
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = widgets::COLUMN_GAP;
        for (k, side) in [left, right].into_iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(half);
                card(ui, |ui| {
                    // (The least height first, from the top: set after the contents, it would be
                    // counted on from their foot. The contents measured on their own.)
                    ui.set_min_height(tallest);
                    natural[k] = ui.scope(|ui| side(ui)).response.rect.height();
                });
            });
        }
    });
    let wanted = natural[0].max(natural[1]);
    if (wanted - tallest).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(id, wanted));
        ui.ctx().request_repaint();
    }
}

/// What a part of the record says while it has nothing to show.
fn quiet(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(t(text)).font(body(13.0)).color(STEEL)).wrap());
}

/// A column's heading over figures: small letter-spaced capitals.
fn column_head(ui: &Ui, text: &str) -> std::sync::Arc<egui::Galley> {
    widgets::galley(ui, RichText::new(upper(t(text))).font(strong(10.5)).color(STEEL_DIM))
}

/// A ledger's row: `height` tall, ruled off from the one above by a seam (not the first).
fn ledger_row(ui: &mut Ui, first: bool, height: f32, words: String) -> Rect {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words.clone()));
    if !first {
        ui.painter().add(metal::seam(rect.x_range(), rect.min.y.round()));
    }
    rect
}

fn by_mode(ui: &mut Ui, career: &Career) {
    let modes = [MatchMode::Campaign, MatchMode::Skirmish, MatchMode::Multiplayer, MatchMode::Scenario, MatchMode::Conquest, MatchMode::Tutorial];
    let played: Vec<_> = modes.iter().filter_map(|m| career.modes.get(m).filter(|s| s.played_seconds > 0 || s.matches_finished > 0).map(|s| (*m, s))).collect();
    if played.is_empty() {
        quiet(ui, n("Play a battle to fill in your record by mode."));
        return;
    }
    // A ledger: each mode's name, then its figures in columns set to the right, each as wide as
    // its widest figure or heading.
    let heads = [n("Won"), n("Finished"), n("Time")];
    let cells: Vec<[String; 3]> = played.iter().map(|(_, s)| [grouped(s.wins), grouped(s.matches_finished), duration(s.played_seconds)]).collect();
    let figure = |ui: &Ui, text: &str, color: Color32| widgets::galley(ui, RichText::new(text).font(strong(14.0)).color(color));
    let mut widths = [0.0_f32; 3];
    for (k, head) in heads.iter().enumerate() {
        widths[k] = column_head(ui, head).size().x;
        for row in &cells {
            widths[k] = widths[k].max(figure(ui, &row[k], TEXT).size().x);
        }
    }
    let width = ui.available_width();
    const APART: f32 = 22.0;
    let rights = [width - widths[2] - widths[1] - 2.0 * APART, width - widths[2] - APART, width];
    let name_room = (rights[0] - widths[0] - APART).max(40.0);
    let head = ledger_row(ui, true, 18.0, String::new());
    let painter = ui.painter();
    painter.galley(pos2(head.min.x, head.min.y), column_head(ui, n("Mode")), STEEL_DIM);
    for (k, text) in heads.iter().enumerate() {
        let galley = column_head(ui, text);
        painter.galley(pos2(head.min.x + rights[k] - galley.size().x, head.min.y), galley, STEEL_DIM);
    }
    for ((mode, s), row) in played.iter().zip(&cells) {
        let words = format!("{}: {} {}, {} {}, {} {}", t(mode_label(*mode)), t(heads[0]), row[0], t(heads[1]), row[1], t(heads[2]), row[2]);
        let rect = ledger_row(ui, false, 30.0, words);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        let name = widgets::fitted_galley(ui, |size| RichText::new(t(mode_label(*mode))).font(strong(size)).color(TEXT_BRIGHT), 14.0, name_room, 0.66);
        painter.galley(pos2(rect.min.x, rect.center().y - name.size().y / 2.0), name, TEXT_BRIGHT);
        let colors = [if s.wins > 0 { GREEN } else { STEEL_DIM }, TEXT, STEEL];
        for k in 0..3 {
            let galley = figure(ui, &row[k], colors[k]);
            painter.galley(pos2(rect.min.x + rights[k] - galley.size().x, rect.center().y - galley.size().y / 2.0), galley, colors[k]);
        }
    }
}

fn best_battles(ui: &mut Ui, career: &Career) {
    let feat = |key: &str| career.feats.get(key).copied().unwrap_or(0);
    let rows = [
        (n("Enemies destroyed"), feat("battle_kills"), ""),
        (n("Units and buildings built"), feat("battle_built"), ""),
        (n("Destroyed by your Commander"), feat("battle_commander_kills"), ""),
        (n("Metal income"), feat("battle_metal_income"), "/s"),
        (n("Energy income"), feat("battle_energy_income"), "/s"),
        (n("Largest army (metal)"), feat("battle_army"), ""),
    ];
    let shown: Vec<_> = rows.iter().filter(|(_, v, _)| *v > 0).collect();
    if shown.is_empty() {
        quiet(ui, n("Your best battles appear here once you have fought a battle from its start."));
        return;
    }
    for (i, (label, value, unit)) in shown.into_iter().enumerate() {
        let value = format!("{}{unit}", grouped(*value));
        let rect = ledger_row(ui, i == 0, 30.0, format!("{}: {value}", t(label)));
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let figure = widgets::galley(ui, RichText::new(value).font(strong(15.0)).color(TEXT_BRIGHT));
        let name = widgets::fitted_galley(ui, |size| RichText::new(t(label)).font(body(size)).color(TEXT), 13.5, (rect.width() - figure.size().x - 16.0).max(40.0), 0.8);
        let painter = ui.painter();
        painter.galley(pos2(rect.min.x, rect.center().y - name.size().y / 2.0), name, TEXT);
        painter.galley(pos2(rect.max.x - figure.size().x, rect.center().y - figure.size().y / 2.0), figure, TEXT_BRIGHT);
    }
}

fn favourite_units(ui: &mut Ui, career: &Career) {
    let units = career.units_by_name();
    if units.is_empty() {
        quiet(ui, n("Build units to discover your favourite unit."));
        return;
    }
    let most = units[0].1 as f32;
    ui.spacing_mut().item_spacing.y = 6.0;
    for (name, count) in units.into_iter().take(6) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{name}: {}", grouped(count))));
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        // Its name and how many, over as many lights as its share of the most made.
        let number = widgets::galley(ui, RichText::new(grouped(count)).font(value(13.5)).color(TEXT_BRIGHT));
        let text = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)).color(CREAM), 13.0, (rect.width() - number.size().x - 16.0).max(30.0), 0.8);
        painter.galley(pos2(rect.min.x, rect.min.y), text, CREAM);
        painter.galley(pos2(rect.max.x - number.size().x, rect.min.y - 1.0), number, TEXT_BRIGHT);
        let mut works = Works::new(ui.ctx(), 0.62);
        works.lights(Rect::from_min_max(pos2(rect.min.x, rect.max.y - 7.0), rect.max - vec2(0.0, 1.0)), (count as f32 / most).max(0.02), Lamp::Green, 0.0);
        painter.add(works.done());
    }
}

fn factions(ui: &mut Ui, career: &Career) {
    let total: u64 = career.faction_usage.values().sum();
    if total == 0 {
        quiet(ui, n("Play a match to discover your favourite faction."));
        return;
    }
    let mut sides: Vec<_> = career.faction_usage.iter().collect();
    sides.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    for (side, seconds) in sides.into_iter().take(4) {
        let share = *seconds as f32 / total as f32;
        let percent = format!("{:.0}%", share * 100.0);
        let played = tf("{time} played", &[("time", &duration(*seconds))]);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{side}: {percent}, {played}")));
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let (allegiance, color) = match side.as_str() {
            "ARM" => (Some(Allegiance::Arm), SKY),
            "CORE" => (Some(Allegiance::Core), RED),
            _ => (None, CREAM),
        };
        let painter = ui.painter();
        // The faction's seal (another side's lamp), its name and time played, its share.
        let seal = Rect::from_center_size(pos2(rect.min.x + 17.0, rect.center().y), vec2(32.0, 32.0));
        match allegiance {
            Some(allegiance) => super::seal(painter, seal, allegiance),
            None => steel::lamp(painter, seal.center(), 20.0, Lamp::Own(color), 1.0),
        }
        let x = seal.max.x + space::M;
        let figure = widgets::galley(ui, RichText::new(&percent).font(display(22.0)).color(TEXT_BRIGHT));
        let name = widgets::galley(ui, RichText::new(side.as_str()).font(strong(14.5)).color(color));
        let time = widgets::fitted_galley(ui, |size| RichText::new(&played).font(body(size)).color(STEEL), 12.5, (rect.max.x - x - name.size().x - figure.size().x - 30.0).max(30.0), 0.8);
        let line = rect.min.y + 13.0;
        let (_, name_foot) = metal::cap_band(&name);
        let (_, time_foot) = metal::cap_band(&time);
        let (_, figure_foot) = metal::cap_band(&figure);
        let name_w = name.size().x;
        painter.galley(pos2(x, line - name_foot + 6.0), name, color);
        painter.galley(pos2(x + name_w + 10.0, line - time_foot + 6.0), time, STEEL);
        metal::embossed(painter, pos2(rect.max.x - figure.size().x - 2.0, line - figure_foot + 6.0), figure, TEXT_BRIGHT);
        let mut works = Works::new(ui.ctx(), 0.62);
        works.lights(Rect::from_min_max(pos2(x, rect.max.y - 12.0), pos2(rect.max.x, rect.max.y - 5.0)), share.max(0.01), Lamp::Own(color), 0.0);
        painter.add(works.done());
    }
}

/// The latest battles, a line each: how it ended, where, and what it earned.
fn recent(ui: &mut Ui, history: &[MatchRecord]) {
    card(ui, |ui| {
        widgets::card_title(ui, n("LATEST BATTLES"));
        for (i, record) in history.iter().take(5).enumerate() {
            let c = &record.counters;
            let (label, color) = if c.won { (n("VICTORY"), GREEN) } else if c.finished { (n("DEFEAT"), RED) } else { (n("UNFINISHED"), STEEL) };
            let place = if record.context.map.is_empty() { t(mode_label(record.context.mode)).to_string() }
                else { format!("{} · {}", t(mode_label(record.context.mode)), record.context.map) };
            let mut facts = vec![duration(c.played_seconds)];
            if record.updated_at != 0 { facts.push(utc_date(record.updated_at)); }
            let facts = facts.join(" · ");
            let xp = tf("+{xp} XP", &[("xp", &grouped(record.earned_xp))]);
            // (Narrow, the facts go under the place.)
            let tag = widgets::galley(ui, RichText::new(t(label)).font(strong(10.5)).color(color));
            let xp_galley = widgets::galley(ui, RichText::new(&xp).font(strong(13.5)).color(CREAM));
            let facts_galley = widgets::galley(ui, RichText::new(&facts).font(body(12.5)).color(STEEL));
            let tag_w = tag.size().x + 12.0;
            let right_w = xp_galley.size().x + 16.0 + facts_galley.size().x;
            let width = ui.available_width();
            let two_lines = width - tag_w - right_w - 40.0 < 160.0;
            let words = format!("{}: {place}, {facts}, {xp}", t(label));
            let rect = ledger_row(ui, i == 0, if two_lines { 48.0 } else { 32.0 }, words);
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let painter = ui.painter();
            let line = Rect::from_min_size(rect.min, vec2(rect.width(), 32.0));
            let chip = Rect::from_min_size(pos2(line.min.x, line.center().y - 9.0), vec2(tag_w, 18.0));
            painter.rect(chip, 0.0, color.gamma_multiply(0.10), Stroke::new(1.0, color.gamma_multiply(0.45)), egui::StrokeKind::Inside);
            painter.galley(chip.center() - tag.size() / 2.0, tag, color);
            let x = chip.max.x + 10.0;
            let room = if two_lines { line.max.x - x - xp_galley.size().x - 12.0 } else { line.max.x - x - right_w - 16.0 };
            let place = widgets::fitted_galley(ui, |size| RichText::new(&place).font(strong(size)).color(TEXT_BRIGHT), 13.5, room.max(40.0), 0.85);
            painter.galley(pos2(x, line.center().y - place.size().y / 2.0), place, TEXT_BRIGHT);
            painter.galley(pos2(line.max.x - xp_galley.size().x, line.center().y - xp_galley.size().y / 2.0), xp_galley.clone(), CREAM);
            if two_lines {
                painter.galley(pos2(x, line.max.y - 6.0), facts_galley, STEEL);
            } else {
                painter.galley(pos2(line.max.x - xp_galley.size().x - 16.0 - facts_galley.size().x, line.center().y - facts_galley.size().y / 2.0), facts_galley, STEEL);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A career with something in every part of the overview.
    fn veteran() -> CareerData {
        let mut career = Career { xp: 9_000, kills: 300, units_built: 420, played_seconds: 9_000, matches_finished: 9, wins: 5, ..Default::default() };
        for (mode, wins) in [(MatchMode::Campaign, 3), (MatchMode::Skirmish, 2), (MatchMode::Multiplayer, 0), (MatchMode::Scenario, 1), (MatchMode::Conquest, 4), (MatchMode::Tutorial, 2)] {
            career.modes.insert(mode, ta_config::profiles::ModeStats { matches_finished: wins + 1, wins, played_seconds: 3_600, ..Default::default() });
        }
        for (key, value) in [("battle_kills", 70), ("battle_built", 48), ("battle_metal_income", 85)] {
            career.feats.insert(key.into(), value);
        }
        for (unit, count) in [("ARMPW", 62), ("ARMSOLAR", 31), ("ARMSTUMP", 29)] {
            career.unit_usage.insert(unit.into(), count);
        }
        career.faction_usage.insert("ARM".into(), 6_000);
        career.faction_usage.insert("CORE".into(), 3_000);
        CareerData { career, ..Default::default() }
    }

    /// Cards side by side end level, at the taller one's own height: neither grows from one frame
    /// to the next (a card made as tall as the other must not then count that as its own).
    #[test]
    fn paired_cards_end_level_at_the_taller_ones_height() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let data = veteran();
        let mut heights = Vec::new();
        for _ in 0..6 {
            let mut cards: Vec<egui::Rect> = Vec::new();
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 700.0))), ..Default::default() }, |ui| {
                egui::ScrollArea::vertical().max_height(680.0).show(ui, |ui| overview(ui, &data, false));
            });
            // (The cards' plates: the overview's grimy panels, as wide as half the room.)
            fn plates(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
                match shape {
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| plates(s, out)),
                    egui::Shape::Rect(rect) if rect.fill == PANEL && rect.rect.width() > 300.0 && rect.rect.width() < 500.0 => out.push(rect.rect),
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                plates(&clipped.shape, &mut cards);
            }
            output.drop_without_applying_deltas();
            cards.sort_by(|a, b| a.min.y.total_cmp(&b.min.y).then(a.min.x.total_cmp(&b.min.x)));
            heights.push(cards.iter().map(|r| r.height().round()).collect::<Vec<_>>());
        }
        let last = heights.last().unwrap();
        assert_eq!(last.len(), 4, "two pairs of cards: {heights:?}");
        assert_eq!(heights[heights.len() - 2], *last, "settled: {heights:?}");
        assert!(last[0] == last[1] && last[2] == last[3], "each pair level: {heights:?}");
        // (The modes' ledger is the taller of the first pair: six rows of 30 and their heading.)
        assert!(last[0] < 330.0, "no taller than its rows: {heights:?}");
    }

    /// The game's dossier (as the game opens it in a 1920x1080 window at its interface's scale)
    /// with a panel `height` points tall at most, `frames` frames on: what it painted last.
    fn dossier(ctx: &egui::Context, view: &mut super::super::career::CareerView, data: &CareerData, height: f32, frames: usize) -> Vec<egui::epaint::ClippedShape> {
        let profile = ta_config::profiles::Profile { id: "test".into(), name: "Commander".into(), ..Default::default() };
        ctx.set_pixels_per_point(1.6);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 675.0));
        let mut shapes = Vec::new();
        for _ in 0..frames {
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |_| {
                let panel = crate::panel::Panel::new("COMMANDER DOSSIER").width(760.0).max_height(height).exit(crate::panel::Exit::Close);
                crate::panel::modal(ctx, "dossier_test", panel, true, |ui| {
                    ui.set_min_height(ui.available_height());
                    view.show(ui, &profile, data);
                });
            });
            shapes = output.shapes.clone();
            output.drop_without_applying_deltas();
        }
        shapes
    }

    /// The cards' plates painted, as wide as half the dossier's room or all of it (not the
    /// tallies' plates, nor the dialog's own), each with what it is clipped to.
    fn card_plates(shapes: &[egui::epaint::ClippedShape]) -> Vec<(egui::Rect, egui::Rect)> {
        fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(egui::Rect, egui::Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
                egui::Shape::Rect(rect) if rect.fill == PANEL && rect.rect.width() > 250.0 && rect.rect.width() < 760.0 => out.push((rect.rect, clip)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            walk(&clipped.shape, clipped.clip_rect, &mut out);
        }
        out.sort_by(|a, b| a.0.min.y.total_cmp(&b.0.min.y).then(a.0.min.x.total_cmp(&b.0.min.x)));
        out
    }

    /// The same in the game's dossier, where the record scrolls inside the dialog (not with the
    /// page, as in the launcher): the paired cards keep their contents' height there too.
    #[test]
    fn paired_cards_keep_their_height_in_the_games_dossier() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let mut view = super::super::career::CareerView::default();
        let shapes = dossier(&ctx, &mut view, &veteran(), 645.0, 6);
        let cards: Vec<egui::Rect> = card_plates(&shapes).into_iter().map(|(rect, _)| rect).filter(|rect| rect.width() < 400.0).collect();
        assert_eq!(cards.len(), 4, "two pairs of cards: {cards:?}");
        assert!(cards.iter().all(|card| card.height() > 120.0 && card.height() < 400.0), "each as tall as its contents: {cards:?}");
        assert!(cards[0].height() == cards[1].height() && cards[2].height() == cards[3].height(), "each pair level: {cards:?}");
    }

    /// The dossier's view ends above a row it would cut, and a card's heading is kept with what
    /// follows it: a card there goes out of sight whole, never leaving its frame's top in sight
    /// with nothing in it (as the modes' ledger and the best battles did in a 1080p window).
    #[test]
    fn a_card_at_the_dossiers_foot_shows_its_heading_or_nothing() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let data = veteran();
        let headings = ["XP BY SOURCE", "BY MODE", "BEST BATTLES", "FAVOURITE UNITS", "FACTIONS"];
        let mut met = 0;
        for height in (520..=720).step_by(4) {
            let mut view = super::super::career::CareerView::default();
            let shapes = dossier(&ctx, &mut view, &data, height as f32, 6);
            let mut texts: Vec<(egui::Rect, egui::Rect)> = Vec::new();
            fn walk(shape: &egui::Shape, clip: egui::Rect, headings: &[&str], out: &mut Vec<(egui::Rect, egui::Rect)>) {
                match shape {
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, headings, out)),
                    egui::Shape::Text(text) if headings.contains(&text.galley.text()) => out.push((egui::Rect::from_min_size(text.pos, text.galley.size()), clip)),
                    _ => {}
                }
            }
            for clipped in &shapes {
                walk(&clipped.shape, clipped.clip_rect, &headings, &mut texts);
            }
            for (card, clip) in card_plates(&shapes) {
                // (Only a card whose top the view's foot leaves in sight.)
                if !(clip.min.y <= card.min.y && clip.max.y > card.min.y + 2.0 && clip.max.y < card.max.y) {
                    continue;
                }
                met += 1;
                let heading: Vec<_> = texts.iter().filter(|(text, _)| card.contains_rect(*text)).collect();
                assert!(!heading.is_empty(), "a heading in the card at {card:?} ({height} high)");
                for (text, text_clip) in heading {
                    assert!(text_clip.max.y >= text.max.y - 0.5, "the heading at {text:?} shown whole in the card at {card:?} cut at {} ({height} high)", text_clip.max.y);
                }
            }
        }
        assert!(met > 0, "some card's top was left in sight at the foot");
    }

    /// A tally on a narrow plate (the game's dossier in German): its name whole, over two lines
    /// where it must be, and its note clear of its figure.
    #[test]
    fn a_tally_keeps_its_note_off_its_figure_on_a_narrow_plate() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let (caption, figure, note) = tally(ui, "SCHLACHTEN BEENDET", "124", "66% gewonnen", 108.0, 30.0);
            assert!(caption.size().x <= 108.5 && !caption.elided, "the name whole: {:?}", caption.size());
            let (longer, _, _) = tally(ui, "SCHLACHTEN BEENDET UND GEWONNEN", "124", "", 108.0, 30.0);
            assert!(longer.rows.len() <= 2 && longer.size().x <= 108.5, "two lines at most: {} lines", longer.rows.len());
            let note = note.expect("the note kept");
            assert!(figure.size().x + 10.0 + note.size().x <= 108.5, "the note clear of the figure: {} + {}", figure.size().x, note.size().x);
            // (With room, each on one line, as large as ever.)
            let (caption, figure, note) = tally(ui, "VICTORIES", "124", "66% won", 260.0, 30.0);
            assert_eq!((caption.rows.len(), note.map(|n| n.rows.len())), (1, Some(1)));
            assert_eq!(figure.size(), widgets::galley(ui, RichText::new("124").font(display(30.0))).size());
        });
        output.drop_without_applying_deltas();
    }

    /// On the short dossier's lower plates too, a name over two lines stays off the figure
    /// under it: its row's plates are lowered for it.
    #[test]
    fn a_name_over_two_lines_lowers_its_plates() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut texts: Vec<(String, egui::Rect, f32)> = Vec::new();
        let mut plates: Vec<egui::Rect> = Vec::new();
        let output = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 400.0))), ..Default::default() }, |ui| {
            tiles(ui, true, &[("SCHLACHTEN BEENDET UND GEWONNEN", "186".into(), String::new()), ("VICTORIES", "124".into(), String::new())]);
        });
        fn walk(shape: &egui::Shape, texts: &mut Vec<(String, egui::Rect, f32)>, plates: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, texts, plates)),
                egui::Shape::Text(text) => texts.push((text.galley.text().to_string(), egui::Rect::from_min_size(text.pos, text.galley.size()), text.pos.y + metal::cap_band(&text.galley).0)),
                egui::Shape::Mesh(mesh) if crate::steel::coloured(mesh, PANEL).is_some() => plates.extend(crate::steel::made_for(mesh)),
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut texts, &mut plates);
        }
        output.drop_without_applying_deltas();
        let name = texts.iter().find(|(text, _, _)| text.starts_with("SCHLACHTEN")).expect("the name drawn");
        let figure = texts.iter().filter(|(text, _, _)| text == "186").map(|(_, _, ink)| *ink).fold(f32::INFINITY, f32::min);
        assert!(name.1.max.y <= figure, "the name ({:?}) clear of the figure's capitals ({figure})", name.1);
        assert!(plates.len() == 2 && plates[0].height() == plates[1].height() && plates[0].height() > PLATE_SHORT.0, "the row lowered alike: {plates:?}");
    }

    /// In the game's dossier in a 1280x720 window (short: a compact head, closer cards), the
    /// tallies and the XP leave the first pair's headings in sight, with a line of each, as
    /// before the record was redrawn: not a blank band under the XP that looked like its end.
    #[test]
    fn a_short_dossier_shows_the_first_cards_headings() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let profile = ta_config::profiles::Profile { id: "test".into(), name: "Commander".into(), ..Default::default() };
        let data = veteran();
        let mut view = super::super::career::CareerView::default();
        // (The game's interface scale in a 1280x720 window, and its dossier's frame there.)
        let ppp = 1.272;
        ctx.set_pixels_per_point(ppp);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0 / ppp, 720.0 / ppp));
        let mut shapes = Vec::new();
        for _ in 0..6 {
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |_| {
                let panel = crate::panel::Panel::new("COMMANDER DOSSIER").width((screen.width() - 76.0).clamp(180.0, 760.0))
                    .max_height((screen.height() - 30.0).clamp(120.0, 760.0)).exit(crate::panel::Exit::Close);
                crate::panel::modal(&ctx, "dossier_test", panel, true, |ui| {
                    ui.set_min_height(ui.available_height());
                    view.show(ui, &profile, &data);
                });
            });
            shapes = output.shapes.clone();
            output.drop_without_applying_deltas();
        }
        let mut shown: Vec<(String, egui::Rect, egui::Rect)> = Vec::new();
        fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, egui::Rect, egui::Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
                egui::Shape::Text(text) => out.push((text.galley.text().to_string(), egui::Rect::from_min_size(text.pos, text.galley.size()), clip)),
                _ => {}
            }
        }
        for clipped in &shapes {
            walk(&clipped.shape, clipped.clip_rect, &mut shown);
        }
        assert!(view.short, "a 1280x720 window makes the dossier short");
        for heading in ["XP BY SOURCE", "BY MODE", "BEST BATTLES"] {
            let (_, rect, clip) = shown.iter().find(|(text, _, _)| text == heading).unwrap_or_else(|| panic!("{heading} drawn"));
            assert!(rect.max.y <= clip.max.y + 0.5, "{heading} ({rect:?}) in sight above the view's foot ({})", clip.max.y);
        }
    }

    #[test]
    fn xp_shares_leave_out_what_earned_nothing() {
        // (Battles at the current rate: three quarters of what each source scored at first.)
        let career = Career { xp: 300, kills: 10, played_seconds: 600, matches_finished: 1, ..Default::default() };
        let shares = xp_shares(&career);
        assert_eq!(shares.iter().map(|(l, _, xp)| (*l, *xp)).collect::<Vec<_>>(), [("Kills", 150), ("Time played", 75), ("Result", 75)]);
    }

    /// The shares are of the XP the head counts: the battles' XP as the career has it (whatever
    /// the rates its battles were scored at), and the achievements' rewards whole.
    #[test]
    fn xp_shares_add_up_to_the_career_xp_the_head_shows() {
        let mut career = Career { xp: 11_882, kills: 300, units_built: 420, buildings_built: 90, units_captured: 2,
            metal_gathered: 60_000, energy_gathered: 700_000, played_seconds: 9_000, matches_finished: 9, wins: 5, ..Default::default() };
        for id in ["career_kills_1", "career_kills_100", "career_built_1", "career_buildings_1", "career_captures_1", "rank_2", "rank_10"] {
            assert!(achievements::find(id).is_some(), "{id}");
            career.achievements.insert(id.into(), 1);
        }
        let shares = xp_shares(&career);
        let total: u64 = shares.iter().map(|(_, _, xp)| *xp).sum();
        assert_eq!(total, career.total_xp());
        let battles: u64 = shares.iter().filter(|(l, _, _)| *l != "Achievements").map(|(_, _, xp)| *xp).sum();
        assert_eq!(battles, career.xp, "the battles' XP as recorded, not recounted at the first rate");
        let earned = shares.iter().find(|(l, _, _)| *l == "Achievements").unwrap().2;
        assert_eq!(earned, career.achievement_xp());
        assert_eq!(shared_out(10, &[1, 1, 1]), [4, 3, 3]);
        assert_eq!(shared_out(7, &[0, 0]), [0, 0]);
        assert_eq!(shared_out(u64::MAX / 2, &[u64::MAX, 1]).iter().map(|x| u128::from(*x)).sum::<u128>(), u128::from(u64::MAX / 2));
    }
}
