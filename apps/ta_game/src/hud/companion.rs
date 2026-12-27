//! The companion screen's page (its window is `companion.rs`'s): the battle's map at the size of
//! the screen, beside the intel a commander keeps glancing at.
//!
//! * Across the top, a bar as the battle has it: the battle's title, its clock and pace and whose
//!   battle it is; under them a campaign mission's or a scenario's goals. An alarm (the Commander
//!   under attack, a nuclear launch) goes up over them in red, with LOOK.
//! * The map is the minimap's, in its frame on the wall, as large as the page has room for
//!   (`companion_map.rs`): a click looks there, a right-click sends the selection, Alt+click pings.
//! * Beside it or under it (`companion/layout.rs`), screens each as tall as what it holds: the
//!   economy (what is stored, coming in and going out, what spends the most, its charts over the
//!   last three minutes or the whole battle, what is being built and when it will be done); the
//!   forces (the control groups, the selection, the groups of units: a click selects them); the
//!   factories grouped by what they are and do, and the idle constructors (NEXT); our allies in a
//!   team game; the battle's events, coloured by what they are and filtered, LOOK on those that
//!   happened somewhere.
//! * Watching (a replay, spectating), the players head to head in a column of their own
//!   (`companion_watch.rs`). The battle decided, its result and statistics in place of the plates.
//!   Outside a battle, and while a saved game catches up with its battle, a card
//!   (`companion_cards.rs`).
//!
//! The page is the HUD's own panels drawn again in the companion's interface: a second `Hud`,
//! whose pictures and skin are loaded there.

use egui::{Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2};
use ta_render::Camera;
use ta_ui::i18n::{t, tf};
use ta_ui::steel::{self, Piece, Works};
use ta_vfs::Vfs;

use super::{Hud, column, frame};
use super::companion_cards::CompanionView;
use crate::battle_history::Topic;
use crate::game::Game;
use crate::hud_skin::{self, Ground};
use crate::minimap::Minimap;
use crate::theme::*;

mod command;
mod economy;
mod events;
mod layout;
mod over;

use layout::{GAP, Mode, PAD, Plate, Want};

/// Points at the page's sides and foot; the bar across its top with one row of words, how tall that is, and a row of goals
/// under it.
const MARGIN: f32 = 10.0;
const HEADER: f32 = 48.0;
const LINE: f32 = 22.0;
const GOALS_ROW: f32 = 24.0;
/// How long an alarm stays up over the header (seconds of the battle).
const ALARM_SECONDS: u64 = 15;

/// What the page keeps from one frame to the next (in its interface's memory: a companion screen
/// opened again starts afresh): the choices made on it and what it found among the units.
#[derive(Clone, Default)]
struct PageState {
    filter: events::Filter,
    span: economy::Span,
    series: crate::stats::Series,
    census: command::Census,
}

fn state_id() -> egui::Id {
    egui::Id::new("companion_page_state")
}

impl PageState {
    /// A page's first state: as the switches start, or for captures as `TA_COMPANION_VIEW` asks
    /// (`battle`: the charts over the whole battle; `combat`, `economy`, `allies`: those events).
    fn starting() -> PageState {
        let mut state = PageState::default();
        for word in std::env::var("TA_COMPANION_VIEW").unwrap_or_default().split(',').map(str::trim) {
            match word {
                "battle" => state.span = economy::Span::Battle,
                "combat" => state.filter = events::Filter::Combat,
                "economy" => state.filter = events::Filter::Economy,
                "allies" => state.filter = events::Filter::Allies,
                _ => {}
            }
        }
        state
    }
}

impl Hud {
    /// The companion screen's page in `ui` (the whole of its window): the battle's, or the card
    /// `view` calls for (outside a battle, or while one cannot be shown).
    pub fn companion_page(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &mut Game, camera: &mut Camera, minimap: &mut Minimap, view: CompanionView) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        if super::companion_cards::card(ui, screen, view, game) {
            return;
        }
        self.skin.load(&ctx, &self.theme_pictures);
        ui.painter().add(self.skin.ground(&ctx, screen, Ground::Column));
        // (A page new to a battle under way starts its charts from the battle's records.)
        let player = game.hud_player();
        if self.trend.wants_seed(player, game.sim.tick)
            && let Some(p) = game.sim.players.get(player as usize)
        {
            self.trend.seed(&p.stats.history, player, game.sim.tick);
        }
        self.trend.sample(game);
        self.etas.forget_old(ctx.input(|i| i.time) as f32);
        let mut state: PageState = ctx.data_mut(|d| d.remove_temp(state_id())).unwrap_or_else(PageState::starting);
        state.census.update(game);
        let watching = super::companion_watch::watching(game);
        let mode = if watching {
            Mode::Watching
        } else if game.outcome.is_some() {
            Mode::Over
        } else {
            Mode::Playing
        };

        // The header: the title, the clock and whose battle; the goals under them.
        let goals = goals(game);
        let width = screen.width() - 2.0 * MARGIN;
        let rows = goal_rows(ui, &goals, width);
        let bar = screen.with_max_y(screen.top() + HEADER + rows.len() as f32 * GOALS_ROW);
        self.header_bar(ui.painter(), bar);
        let line = Rect::from_min_size(pos2(screen.left() + MARGIN, bar.top() + (HEADER - 2.0 * steel::half(frame::ROWS) - LINE) / 2.0), vec2(width, LINE));
        self.companion_close |= header_line(ui, line, game);
        goal_chips(ui, pos2(line.left(), line.bottom() + 6.0), &goals, &rows);
        alarm(ui, line, game);

        // The map, and the plates beside it or under it.
        let page = Rect::from_min_max(pos2(line.left(), bar.bottom() + GAP), pos2(line.right(), screen.bottom() - MARGIN));
        let aspect = game.map.height_px() as f32 / game.map.width_px().max(1) as f32;
        let regions = layout::regions(page, aspect, layout::chrome(super::companion_map::LEGEND), 4);
        let mut place = ui.new_child(UiBuilder::new().id_salt("companion_map").max_rect(regions.map));
        self.companion_map(&mut place, vfs, game, camera, minimap, watching);
        // (The forces' groups as the battle's foot bar keeps them, a few ticks at a time.)
        let forces_key = (game.hud_player(), game.sim.tick / super::deck::FORCES_EVERY, game.shown_version);
        let forces = self.forces_now(game, forces_key);
        // (A plate's room inside: as wide as a column of them, less its padding.)
        let inside = regions.columns.first().map_or(layout::COLUMN_LEAST, |c| c.width()) - 2.0 * PAD;
        let kinds = self.companion_kinds(ui.ctx(), game);
        let wants = self.wants(game, &state, mode, forces.len(), kinds, inside);
        for (plate, rect) in layout::place(&regions, mode, &wants) {
            self.companion_plate(ui, rect, |hud, ui| match plate {
                Plate::Players => hud.players_plate(ui, vfs, game),
                Plate::Economy => hud.companion_economy(ui, vfs, game, &mut state.span, &state.census),
                Plate::Forces => hud.companion_forces(ui, vfs, game, &forces),
                Plate::Production => hud.companion_production(ui, vfs, game, &state.census),
                Plate::Allies => command::allies(ui, game, &state.census),
                Plate::Events => events::events(ui, game, &mut state.filter),
                Plate::Result => over::result(ui, game, &mut state.series),
            });
        }
        self.forces_cache = Some((forces_key, forces));
        ctx.data_mut(|d| d.insert_temp(state_id(), state));
    }

    /// What each plate would hold this frame, in the order they are read (`groups`: the forces'
    /// groups of units; `kinds`: the kinds of unit selected).
    fn wants(&self, game: &Game, state: &PageState, mode: Mode, groups: usize, kinds: usize, inside: f32) -> Vec<Want> {
        let mut wants = Vec::new();
        match mode {
            Mode::Watching => {
                let players = game.sim.players.len() as f32;
                wants.push(Want::new(Plate::Players, 200.0, 40.0 + 50.0 * players, true));
            }
            Mode::Over => wants.push(Want::new(Plate::Result, 300.0, 720.0, true)),
            Mode::Playing => {}
        }
        // (What is made beside what pays for it, the forces beside what befalls them.)
        wants.push(economy::want(&state.census));
        if mode != Mode::Watching {
            wants.push(command::production_want(&state.census));
        }
        wants.push(command::forces_want(game, groups, kinds, inside));
        if mode != Mode::Watching && !game.allies().is_empty() {
            wants.push(command::allies_want(&state.census));
        }
        wants.push(events::want());
        wants
    }

    /// The bar across the top of the page, as the battle has its own: the wall, darker behind its letters, and a conduit
    /// along its foot.
    fn header_bar(&self, painter: &egui::Painter, bar: Rect) {
        painter.add(self.skin.ground(painter.ctx(), bar, Ground::Bar));
        let y = bar.bottom() - steel::half(frame::ROWS);
        let mut works = Works::new(painter.ctx(), frame::ROWS);
        works.conduit(pos2(bar.left() - 8.0, y), pos2(bar.right() + 8.0, y));
        let mut along = bar.left() + column::COUPLINGS;
        while along < bar.right() - 40.0 {
            works.put(Piece::SleeveH, pos2(along, y));
            along += column::COUPLINGS;
        }
        painter.add(works.done());
    }

    /// A plate of the page at `rect`: a screen in thin conduits, and what `add` puts on its glass inside its padding.
    fn companion_plate(&mut self, ui: &mut egui::Ui, rect: Rect, add: impl FnOnce(&mut Hud, &mut egui::Ui)) {
        ui.painter().add(hud_skin::screen(ui.ctx(), rect));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink(PAD)).layout(Layout::top_down(Align::Min)));
        inner.set_clip_rect(rect.shrink(6.0));
        add(self, &mut inner);
    }
}

/// The battle's title as the menus give it: a campaign mission's name, else the map's.
fn battle_title(game: &Game) -> String {
    match game.mission.as_ref().filter(|m| !m.name.is_empty()) {
        Some(m) => crate::campaign::mission_title(&m.name),
        None => game.map_title.trim().to_string(),
    }
}

/// "12:34", "1:02:03".
fn clock(tick: u64) -> String {
    let s = tick / 30;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// The header's first row in `rect`: the battle's title under what kind of battle it is, the
/// clock in the middle with the battle's pace beside it, whose battle at the right, and the
/// screen's close button (a display it fills has no other); true when that was pressed.
fn header_line(ui: &mut egui::Ui, rect: Rect, game: &Game) -> bool {
    let close = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), vec2(26.0, 26.0));
    let closed = ui.scope_builder(UiBuilder::new().max_rect(close), |ui| ta_ui::widgets::icon_button(ui, ta_ui::widgets::Glyph::Close, true)).inner.clicked();
    let rect = Rect::from_min_max(rect.min, pos2(close.left() - 16.0, rect.max.y));
    let p = ui.painter();
    let mid = rect.center().y;
    // Whose battle at the right: their colour, name and side (watching, named as the players'
    // cards name them: those named alike told apart).
    let player = game.hud_player();
    let mut right = rect.right();
    if let Some(pl) = game.sim.players.get(player as usize) {
        let colour = crate::palette::team_color(pl.color);
        let label = super::companion_watch::whose(game).map_or_else(|| game.player_label(player), |(who, _)| who);
        let name = p.layout_no_wrap(label, strong(14.0), colour.lerp_to_gamma(Color32::WHITE, 0.35));
        let side = p.layout_no_wrap(pl.side.to_uppercase(), strong(10.5), pal().steel);
        let side_x = right - side.size().x;
        let name_x = side_x - 6.0 - name.size().x;
        crate::palette::bar_on_glass(p, Rect::from_center_size(pos2(name_x - 10.0, mid), vec2(5.0, 22.0)), colour);
        p.galley(pos2(name_x, mid - name.size().y / 2.0), name, Color32::WHITE);
        p.galley(pos2(side_x, mid - side.size().y / 2.0 + 1.0), side, Color32::WHITE);
        right = name_x - 22.0;
    }
    // The clock in the middle of the whole header, the pace beside it (always: ×1 dimmed).
    let clock_rect = crate::hud_skin::running(p, pos2(rect.center().x + 13.0, mid), &clock(game.sim.tick), &display(22.0), pal().text_bright);
    let (pace, tone) = if game.paused {
        (t("PAUSED").to_string(), pal().accent_bright)
    } else if (game.speed - 1.0).abs() > 0.01 {
        (format!("×{}", format!("{:.2}", game.speed).trim_end_matches('0').trim_end_matches('.')), pal().accent)
    } else {
        ("×1".to_string(), pal().steel_dim)
    };
    p.text(pos2(clock_rect.right() + 10.0, mid + 1.0), Align2::LEFT_CENTER, pace, strong(12.0), tone);
    // The title at the left, short of the clock: what kind of battle over its name.
    let kind = match (&game.scenario, &game.mission, game.playback.as_ref().filter(|p| !p.resume), game.spectator) {
        (Some(s), _, _, _) => ta_ui::i18n::upper(crate::scenario::words(&s.id, &s.title)),
        (None, Some(_), _, _) => t("CAMPAIGN MISSION").to_string(),
        (None, None, Some(_), _) => t("REPLAY").to_string(),
        (None, None, None, true) => t("SPECTATING").to_string(),
        _ => t("COMPANION SCREEN").to_string(),
    };
    let room = (clock_rect.left() - 16.0 - rect.left()).min(right - rect.left()).max(40.0);
    let caption = one_line(p, kind, strong(10.5), pal().accent, room);
    let title = one_line(p, battle_title(game), strong(15.0), pal().text_bright, room);
    p.galley(pos2(rect.left(), mid - 7.0 - caption.size().y / 2.0), caption, pal().accent);
    p.galley(pos2(rect.left(), mid + 8.0 - title.size().y / 2.0), title, pal().text_bright);
    closed
}

/// `text` on one line at most `width` wide, cut short with an ellipsis.
pub(super) fn one_line(painter: &egui::Painter, text: String, font: egui::FontId, colour: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, font, colour, width.max(1.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

/// One of the battle's goals as the header shows it: its words, how it stands (a clock, a tally;
/// empty for none), whether meeting it wins (else loses), and whether it is pressing.
struct Goal {
    text: String,
    value: String,
    wins: bool,
    urgent: bool,
}

/// A campaign mission's goals (what wins it, what fails it) or a scenario's, as they stand.
fn goals(game: &Game) -> Vec<Goal> {
    if game.scenario.is_some() {
        return super::scenario::goal_lines(game).into_iter().map(|g| Goal { text: g.text, value: g.value, wins: g.winning, urgent: g.urgent }).collect();
    }
    let Some(mission) = &game.mission else { return Vec::new() };
    let data = &game.sim.data;
    let mut out: Vec<Goal> = mission.victory.iter().map(|g| Goal { text: crate::campaign::describe_in(g, data), value: String::new(), wins: true, urgent: false }).collect();
    out.extend(mission.defeat.iter().map(|g| Goal { text: tf("Fail if {goal}", &[("goal", &crate::campaign::describe_in(g, data))]), value: String::new(), wins: false, urgent: false }));
    out
}

/// A goal's chip: a diamond (one that wins) or a cross (one that loses) and its words.
fn goal_galleys(ui: &egui::Ui, goal: &Goal) -> (std::sync::Arc<egui::Galley>, Option<std::sync::Arc<egui::Galley>>) {
    let words = ui.painter().layout_no_wrap(goal.text.clone(), body(12.5), pal().text_bright);
    let value = (!goal.value.is_empty()).then(|| ui.painter().layout_no_wrap(goal.value.clone(), crate::theme::value(12.5), if goal.urgent { pal().bad } else { pal().text }));
    (words, value)
}

/// How wide a goal's chip is.
fn goal_width(ui: &egui::Ui, goal: &Goal) -> f32 {
    let (words, value) = goal_galleys(ui, goal);
    20.0 + words.size().x + value.map_or(0.0, |v| v.size().x + 8.0) + 10.0
}

/// The goals in rows `width` wide, two at the most (each row the indices of its goals; a chip
/// wider than a row has one to itself, cut short).
fn goal_rows(ui: &egui::Ui, goals: &[Goal], width: f32) -> Vec<Vec<usize>> {
    let widths: Vec<f32> = goals.iter().map(|g| goal_width(ui, g)).collect();
    pack(&widths, width, 2)
}

/// Chips `widths` wide in rows `room` wide (in order, as many to a row as fit), `most` rows at the
/// most: those that do not fit are left out.
fn pack(widths: &[f32], room: f32, most: usize) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = f32::MAX;
    for (k, &w) in widths.iter().enumerate() {
        if used + 8.0 + w > room {
            if rows.len() == most {
                break;
            }
            rows.push(Vec::new());
            used = -8.0;
        }
        if let Some(row) = rows.last_mut() {
            row.push(k);
        }
        used += 8.0 + w;
    }
    rows
}

/// The goals' chips in their `rows` from `at`.
fn goal_chips(ui: &mut egui::Ui, at: egui::Pos2, goals: &[Goal], rows: &[Vec<usize>]) {
    let right = ui.max_rect().right();
    for (r, row) in rows.iter().enumerate() {
        let mut x = at.x;
        let y = at.y + r as f32 * GOALS_ROW + GOALS_ROW / 2.0 - 3.0;
        for &k in row {
            let goal = &goals[k];
            let (words, value) = goal_galleys(ui, goal);
            let width = (20.0 + words.size().x + value.as_ref().map_or(0.0, |v| v.size().x + 8.0) + 10.0).min(right - x);
            let chip = Rect::from_min_size(pos2(x, y - 10.0), vec2(width, 20.0));
            let p = ui.painter().with_clip_rect(chip);
            p.rect_filled(chip, 0.0, Color32::from_black_alpha(70));
            let c = pos2(chip.left() + 10.0, chip.center().y);
            if goal.wins {
                p.add(egui::Shape::convex_polygon(vec![pos2(c.x, c.y - 4.5), pos2(c.x + 4.5, c.y), pos2(c.x, c.y + 4.5), pos2(c.x - 4.5, c.y)], pal().accent, Stroke::NONE));
            } else {
                let s = Stroke::new(1.6, pal().bad);
                p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], s);
                p.line_segment([c + vec2(3.5, -3.5), c + vec2(-3.5, 3.5)], s);
            }
            let words_w = words.size().x;
            p.galley(pos2(chip.left() + 20.0, chip.center().y - words.size().y / 2.0), words, pal().text_bright);
            if let Some(v) = value {
                p.galley(pos2(chip.left() + 28.0 + words_w, chip.center().y - v.size().y / 2.0), v, pal().text);
            }
            x += width + 8.0;
        }
    }
}

/// The newest alarm still up (the Commander under attack, a nuclear launch): over the header's
/// first row `line`, in red, pulsing, with LOOK where it happened somewhere.
fn alarm(ui: &mut egui::Ui, line: Rect, game: &mut Game) {
    let now = game.sim.tick;
    let Some(entry) = game.event_history.entries().rev().take_while(|e| now.saturating_sub(e.tick) < ALARM_SECONDS * 30).find(|e| e.topic == Topic::Alarm) else { return };
    let (text, link, repeats) = (entry.text.clone(), entry.link, entry.repeats);
    // (Over the title and the clock: whose battle and the close button stay.)
    let band = Rect::from_min_max(line.min - vec2(4.0, 7.0), pos2(line.left() + line.width() * 0.62, line.bottom() + 7.0));
    let time = ui.input(|i| i.time);
    let pulse = (0.6 + 0.4 * (time * 4.0).sin()) as f32;
    let p = ui.painter();
    p.rect_filled(band, 0.0, Color32::from_rgb(70, 16, 12));
    p.rect_stroke(band, 0.0, Stroke::new(2.0, pal().bad.gamma_multiply(pulse)), StrokeKind::Inside);
    let look = ta_ui::widgets::ActionButton::secondary("LOOK").height(26.0);
    let wide = look.width_in(ui);
    let words = if repeats > 1 { format!("{text}  ×{repeats}") } else { text.clone() };
    let room = band.width() - 24.0 - if link.is_some() { wide + 12.0 } else { 0.0 };
    let galley = one_line(p, words, strong(17.0), Color32::WHITE, room);
    p.galley(pos2(band.left() + 14.0, band.center().y - galley.size().y / 2.0), galley, Color32::WHITE);
    ui.ctx().request_repaint();
    if let Some(link) = link {
        // (In a place of its own: the header under it keeps its lines.)
        let button = Rect::from_min_size(pos2(band.right() - 10.0 - wide, band.center().y - 13.0), vec2(wide, 26.0));
        let mut over = ui.new_child(UiBuilder::new().id_salt("alarm_look").max_rect(button));
        if over.add(look).on_hover_text(text).clicked() {
            game.follow(link);
        }
    }
}

/// A caption with a seam to the plate's edge and, at its end, `right`'s choices.
fn caption_with(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(ta_ui::widgets::caption(title).color(pal().accent));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
            ui.painter().add(ta_ui::metal::seam(rect.x_range(), rect.center().y.round()));
        });
    });
}

/// A small switch in a caption's row, `label` on it, its lamp alight when `on`.
fn chip(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(t(label).to_string(), strong(10.0), Color32::WHITE);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 12.0, 20.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, t(label)));
    let hot = if response.hovered() { 1.0 } else { 0.0 };
    crate::hud_skin::switch_plate(ui.painter(), rect, galley, Some(on), hot, response.is_pointer_button_down_on() && !on);
    if response.clicked() && !on {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// How many more rows (`row` tall) of a list that scrolls (`shown`, what its scroll area showed) are
/// below what it shows: "N more" at the end of its heading's `seam`, off the rows themselves, so that
/// a glance tells there are more (the scroll bar shows only under the pointer).
fn more_below<R>(ui: &egui::Ui, seam: Rect, shown: &egui::scroll_area::ScrollAreaOutput<R>, row: f32) {
    let count = rows_below(shown.content_size.y - shown.state.offset.y - shown.inner_rect.height(), row);
    if count == 0 {
        return;
    }
    let p = ui.painter();
    let set = |words: String| p.layout_no_wrap(words, strong(10.5), pal().accent_bright);
    // (The count alone where a long heading leaves its words no room.)
    let (around, words) = (vec2(22.0, 4.0), set(tf("{count} more", &[("count", &count)])));
    let text = if words.size().x + around.x <= seam.width() { words } else { set(count.to_string()) };
    let chip = Align2::RIGHT_CENTER.anchor_size(seam.right_center(), text.size() + around);
    // (Solid: the seam under it is not to show through.)
    p.rect_filled(chip, 0.0, pal().inset.to_opaque());
    p.rect_stroke(chip, 0.0, Stroke::new(1.0, pal().accent.gamma_multiply(0.5)), StrokeKind::Inside);
    let tip = pos2(chip.left() + 9.0, chip.center().y);
    p.add(egui::Shape::convex_polygon(vec![tip + vec2(-4.0, -2.5), tip + vec2(4.0, -2.5), tip + vec2(0.0, 3.0)], pal().accent_bright, Stroke::NONE));
    p.galley(pos2(chip.left() + 17.0, chip.center().y - text.size().y / 2.0), text, pal().accent_bright);
}

/// How tall a list of `count` rows, each `row` tall and `gap` apart, stands in `room`: all of it where
/// they fit, else as many whole rows as do (no sliver of the next at its foot).
fn whole_rows(room: f32, count: usize, row: f32, gap: f32) -> f32 {
    let rows = (room + gap) / (row + gap);
    if count as f32 <= rows || rows.fract() > 0.9 { room } else { rows.floor().max(1.0) * (row + gap) - gap }
}

/// A list `tall` points high ([`whole_rows`]) and no higher: egui gives one that scrolls 64 points at
/// the least, which under two whole rows of events showed a third with the feet of its letters cut.
fn rows_list(id: impl egui::AsIdSalt, tall: f32) -> egui::ScrollArea {
    egui::ScrollArea::vertical().id_salt(id).max_height(tall).min_scrolled_height(tall)
}

/// How many rows, each `row` tall, are out of sight in the last `hidden` points of a list: one that
/// shows but for its last quarter is seen.
fn rows_below(hidden: f32, row: f32) -> usize {
    (hidden / row - 0.25).ceil().max(0.0) as usize
}

/// A LOOK button at `rect`: true when clicked.
fn look_button(ui: &mut egui::Ui, rect: Rect, id: egui::Id) -> bool {
    crate::hud_skin::small_button(ui, rect, id, t("LOOK")).clicked()
}

/// The interface's zoom on a companion screen `width` by `height` physical pixels, `scale` of
/// them a point on its display (the display's scaling): as large as reads at arm's length (as
/// large as the display's own scaling makes the desktop's, [`GLANCE`] times), but never so large
/// that the page has less room than it is laid out in at the least (1,024 by 600 points, or 600
/// by 1,024 standing up). So a larger screen shows more, its lettering as large: a 27-inch 1440p
/// screen at 100% lays the page out on 1,422 by 800 points, a 1080p one on 1,067 by 600, as
/// before; a 4K one at 150% as the 1440p, at 200% as the 1080p. (`TA_COMPANION_SCALE` takes the
/// display's scaling to be that, for captures.)
pub fn companion_zoom(width: f32, height: f32, scale: f32) -> f32 {
    static FORCED: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let forced = FORCED.get_or_init(|| std::env::var("TA_COMPANION_SCALE").ok().and_then(|v| v.trim().parse::<f32>().ok()).filter(|s| *s > 0.0));
    zoom_for(width, height, forced.unwrap_or(scale))
}

/// How many times the display's own scaling the companion's lettering is: its body text at 12
/// points is then some 5 to 6 millimetres high on a desktop screen, read at 70 centimetres.
const GLANCE: f32 = 1.8;

/// [`companion_zoom`] for a display scaling by `scale`.
fn zoom_for(width: f32, height: f32, scale: f32) -> f32 {
    let native = scale.max(0.5);
    let (least_w, least_h) = if height > width { (600.0, 1024.0) } else { (1024.0, 600.0) };
    // (Pixels to a point: as large as reads at a glance, as large as still leaves the least room.)
    let fits = (width / least_w).min(height / least_h);
    ((native * GLANCE).min(fits) / native).clamp(0.6, 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page's points on a screen `width` by `height` pixels at `scale`.
    fn points(width: f32, height: f32, scale: f32) -> (f32, f32) {
        let ppp = zoom_for(width, height, scale) * scale;
        ((width / ppp).round(), (height / ppp).round())
    }

    /// A larger screen shows more, its lettering as large: 1080p as before (1,067 by 600), a 1440p
    /// screen at 100% more of it, 4K at 150% as the 1440p and at 200% as the 1080p; a laptop's
    /// 1080p at 125% as large as the page's least room lets it be; standing up, laid out standing
    /// up (as large as lying down, not 41% smaller).
    #[test]
    fn a_larger_screen_shows_more_at_a_size_that_reads() {
        assert_eq!(points(1920.0, 1080.0, 1.0), (1067.0, 600.0));
        assert_eq!(points(2560.0, 1440.0, 1.0), (1422.0, 800.0));
        assert_eq!(points(2560.0, 1440.0, 1.5), (1067.0, 600.0), "this computer's: the page's least room at 2.4 pixels a point");
        assert_eq!(points(3840.0, 2160.0, 1.5), (1422.0, 800.0));
        assert_eq!(points(3840.0, 2160.0, 2.0), (1067.0, 600.0));
        assert_eq!(points(3840.0, 2160.0, 1.0), (2133.0, 1200.0));
        assert_eq!(points(1920.0, 1080.0, 1.25), (1067.0, 600.0), "a laptop: no less room than the page's least");
        assert_eq!(points(3440.0, 1440.0, 1.0), (1911.0, 800.0));
        assert_eq!(points(1080.0, 1920.0, 1.0), (600.0, 1067.0), "standing up, as large as lying down");
        assert_eq!(points(1366.0, 768.0, 1.0), (1067.0, 600.0));
        assert_eq!(points(1280.0, 1024.0, 1.0), (1024.0, 819.0));
        // Never smaller than this, nor larger.
        assert_eq!(zoom_for(320.0, 200.0, 1.0), 0.6);
        assert_eq!(zoom_for(8000.0, 8000.0, 0.1), 1.8, "a display scaling by less than half, taken as half");
    }

    /// Goals go in rows as many to a row as fit, two rows at the most.
    #[test]
    fn goals_go_in_rows_of_what_fits() {
        assert_eq!(pack(&[100.0, 100.0, 100.0], 400.0, 2), vec![vec![0, 1, 2]]);
        assert_eq!(pack(&[300.0, 100.0, 300.0], 400.0, 2), vec![vec![0], vec![1]], "a third row is left out");
        assert_eq!(pack(&[500.0], 400.0, 2), vec![vec![0]], "one wider than the row has it to itself");
        assert!(pack(&[], 400.0, 2).is_empty());
    }

    /// Of six cards, two seen and the second's edge cut leave four; a third seen no further than its
    /// name is one of those; none at the list's end, nor for a hair's breadth.
    #[test]
    fn a_row_all_but_whole_is_seen() {
        let (row, list) = (96.0, 6.0 * 96.0 - 4.0);
        assert_eq!(rows_below(list - 175.0, row), 4);
        assert_eq!(rows_below(list - 213.0, row), 4);
        assert_eq!(rows_below(list - 90.0, row), 5);
        assert_eq!([rows_below(0.0, row), rows_below(-30.0, row), rows_below(3.0, row)], [0; 3]);
        assert_eq!(rows_below(40.0, row), 1, "its buttons out of sight");
    }

    /// A list that scrolls ends with a whole row, or with one cut by a hair's breadth; one that fits
    /// has all its room.
    #[test]
    fn a_list_ends_with_a_whole_row() {
        assert_eq!(whole_rows(80.0, 8, 22.0, 2.0), 70.0, "three of 22 and their gaps");
        assert_eq!(whole_rows(93.0, 8, 22.0, 2.0), 93.0, "the fourth all but whole");
        assert_eq!(whole_rows(80.0, 3, 22.0, 2.0), 80.0, "all three of them");
        assert_eq!(whole_rows(70.0, 3, 22.0, 2.0), 70.0);
        assert_eq!(whole_rows(10.0, 8, 22.0, 2.0), 22.0, "one at the least");
        // (And so it is drawn, however low: in room for two rows and a half, two of them.)
        let ctx = egui::Context::default();
        for (room, tall) in [(60.0, 46.0), (80.0, 70.0), (10.0, 22.0)] {
            let mut seen = Rect::NOTHING;
            ctx.run_ui(Default::default(), |ui| {
                let shown = rows_list("rows", whole_rows(room, 8, 22.0, 2.0)).show(ui, |ui| (0..8).for_each(|_| drop(ui.allocate_exact_size(vec2(100.0, 22.0), Sense::hover()))));
                seen = shown.inner_rect;
            })
            .drop_without_applying_deltas();
            assert_eq!(seen.height(), tall, "in {room}");
        }
    }

    /// How many more a list holds stands at the end of its heading, off the heading's words and the
    /// list's rows, in every language and in the narrowest plate; and not at all over a list shown
    /// whole.
    #[test]
    fn how_many_more_keeps_off_the_rows() {
        crate::hud::languages::each("hud::companion::tests::how_many_more_keeps_off_the_rows", &crate::hud::languages::ALL, |code| {
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            for (wide, rows) in [(160.0, 40), (210.0, 12), (400.0, 12), (400.0, 3)] {
                for title in ["EVENTS", "PRODUCTION", "ALLIES"] {
                    let (mut seam, mut list) = (Rect::NOTHING, Rect::NOTHING);
                    let out = ctx.run_ui(Default::default(), |ui| {
                        ui.set_width(wide);
                        seam = crate::hud::deck::section(ui, title);
                        let shown = egui::ScrollArea::vertical().max_height(80.0).show(ui, |ui| (0..rows).for_each(|_| drop(ui.allocate_exact_size(vec2(wide, 22.0), Sense::hover()))));
                        more_below(ui, seam, &shown, 22.0);
                        list = shown.inner_rect;
                    });
                    let said: Vec<Rect> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(text) = &s.shape { Some(Rect::from_min_size(text.pos, text.galley.size())) } else { None }).collect();
                    assert_eq!(said.len(), 1 + usize::from(rows > 3), "{code}: {title} of {rows} rows: the heading, and how many more");
                    if let Some(more) = said.get(1) {
                        assert!(more.left() - 17.0 >= seam.left() && more.right() <= seam.right() && more.bottom() + 2.0 <= list.top(), "{code}: {title}, {wide} wide: {more:?} on {seam:?} over {list:?}");
                    }
                    out.drop_without_applying_deltas();
                }
            }
        });
    }
}
