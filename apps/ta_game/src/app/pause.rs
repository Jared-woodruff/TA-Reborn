//! The pause menu. Along its head the battle's own ground, seen from low over it with the armies
//! where they stand (as far as the player sees them), what is fought there and RESUME; under it the
//! battle in figures, then what else there is to do, in three groups, each thing with its mark and
//! its key. A mission's objectives and a briefing stand beside them.

use egui::{Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::sound::{self, UiSound};
use ta_ui::widgets as w;
use ta_ui::{metal, motion};

use super::{Transition, back_label, map_title, save_battle};
use crate::game::{Game, Leave};
use crate::page_fit::PageFit;
use crate::setup::Assets;
use crate::theme::*;

/// How tall the ground at the head is, between these: as much as the screen leaves it.
const GROUND: (f32, f32) = (108.0, 236.0);
/// How much of the map's longer side it shows across (as far as the forces are spread), how far in
/// the map's edges may come (bases stand by them), and how high the words and RESUME stand over its
/// foot.
const ACROSS: (f32, f32) = (0.44, 0.80);
const OVER: f32 = 0.7;
const WORDS: f32 = 80.0;
/// RESUME, on the ground's right.
const RESUME: egui::Vec2 = vec2(236.0, 54.0);
/// An entry, its gap to the next, and a column of them: at least so wide, and at most.
const ENTRY: f32 = 36.0;
const ENTRY_GAP: f32 = 3.0;
const COLUMN: (f32, f32) = (262.0, 330.0);
/// Between the columns, and the one a mission's objectives and a briefing have.
const GAP: f32 = 22.0;
const BRIEF: f32 = 408.0;

/// What the menu opens, closes and answers besides.
pub(super) struct Opens<'a> {
    pub menu: &'a mut bool,
    pub options: &'a mut bool,
    pub controls: &'a mut bool,
    pub photo: &'a mut bool,
}

/// The pause menu over the battle, in the middle of `room`; the way out of the battle once one is
/// taken. (A way that asks first says so in `Game::leave_asked`.)
pub(super) fn menu(ctx: &egui::Context, game: &mut Game, assets: &Assets, opens: Opens<'_>, back_to: crate::menu::Page, room: Rect) -> Option<Transition> {
    let mut out = None;
    // (A multiplayer battle goes on while the menu is open.)
    let goes_on = game.net.is_some() && !game.paused;
    let time = tf("BATTLE TIME {clock}", &[("clock", &crate::stats::clock(game.sim.tick))]);
    let (title, subtitle) = if goes_on { (n("BATTLE MENU"), format!("{} · {time}", t("THE BATTLE GOES ON"))) } else { (n("PAUSED"), time) };
    let briefed = game.mission.is_some() || game.scenario.is_some();
    let entries = entries(&Standing::of(game, back_to));
    // The columns as wide as the longest of the entries (translated) needs.
    let each = entries.iter().map(|e| e.width(ctx)).fold(COLUMN.0, f32::max).min(COLUMN.1).ceil();
    let width = (if briefed { BRIEF + GAP * 2.0 + each * 2.0 } else { each * 3.0 + GAP * 2.0 }).min(room.width() - 68.0).max(320.0);
    let fit = PageFit::of(ctx, if briefed { "pause_briefed" } else { "pause" }, width, GROUND);
    let page = Panel::new(title).subtitle(&subtitle).width(width).exit(Exit::Close);
    let response = panel::modal_within(ctx, "pause", page, false, room, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if ground(ui, game, assets, fit.body, goes_on).clicked() {
            *opens.menu = false;
        }
        ui.add_space(10.0);
        figures(ui, game);
        mutators(ui, game);
        if !game.record.available() {
            ui.add_space(8.0);
            ui.label(RichText::new(t(crate::replay::RECORDING_STOPPED)).color(AMBER));
        }
        ui.add_space(14.0);
        let mut done = None;
        let columns = if briefed { 2 } else { 3 };
        let each = (width - GAP * (columns - 1) as f32 - if briefed { BRIEF + GAP } else { 0.0 }) / columns as f32;
        let tall = fit.part(ctx, "entries", 220.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            if briefed {
                ui.vertical(|ui| {
                    ui.set_width(BRIEF);
                    brief(ui, game, assets, tall);
                });
            }
            let from = ui.cursor().top();
            // (The settings and the ways out one over the other where a briefing has a column.)
            let columns: &[&[Group]] = if briefed { &[&[Group::Battle], &[Group::Settings, Group::Leave]] } else { &[&[Group::Battle], &[Group::Settings], &[Group::Leave]] };
            let foot = columns.iter().map(|groups| column(ui, &entries, groups, each, &mut done)).fold(0.0, f32::max);
            fit.measured(ctx, "entries", 220.0, foot - from);
        });
        ui.add_space(12.0);
        panel::rule(ui);
        ui.add_space(8.0);
        let back = if goes_on { n("BACK TO THE BATTLE") } else { n("RESUME") };
        let keyed = [("photo_mode", n("PHOTO MODE")), ("screenshot", n("SCREENSHOT"))].into_iter().filter(|(action, _)| game.keys.has(action));
        let hints: Vec<(String, &str)> = std::iter::once(("Esc".to_string(), back)).chain(keyed.map(|(action, what)| (game.keys.text(action), what))).collect();
        panel::key_hints(ui, &hints.iter().map(|(key, what)| (key.as_str(), *what)).collect::<Vec<_>>());
        done
    });
    fit.drawn(ctx, response.rect.height(), fit.body);
    if response.exit {
        *opens.menu = false;
        game.leave_asked = None;
    }
    match response.inner {
        None => {}
        Some(Does::Save) => {
            save_battle(game, assets);
        }
        Some(Does::Statistics) => game.stats_open = !game.stats_open,
        Some(Does::History) => game.history_open = true,
        Some(Does::Photo) => (*opens.photo, *opens.menu) = (true, false),
        Some(Does::Companion) => game.companion_toggle = true,
        Some(Does::Options) => *opens.options = true,
        Some(Does::Controls) => *opens.controls = !*opens.controls,
        Some(Does::Cheats) => (game.cheat_panel, *opens.menu) = (true, false),
        // (Resigning: a second click confirms.)
        Some(Does::Resign) => {
            if game.resign_armed {
                game.issue(ta_sim::Command::Resign { player: game.local_player });
                *opens.menu = false;
            }
            game.resign_armed = !game.resign_armed;
        }
        Some(Does::Restart) => game.leave_asked = Some(Leave::Restart),
        // The ways out: asked first while there is something to lose.
        Some(Does::Menu) if game.leaving_asks() => game.leave_asked = Some(Leave::Menu),
        Some(Does::Menu) => out = Some(Transition::ToMenu),
        Some(Does::Quit) if game.leaving_asks() => game.leave_asked = Some(Leave::Quit),
        Some(Does::Quit) => out = Some(Transition::Quit),
    }
    out
}

// ---- What there is to do --------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Battle,
    Settings,
    Leave,
}

impl Group {
    fn name(self) -> &'static str {
        match self {
            Group::Battle => n("THE BATTLE"),
            Group::Settings => n("THE GAME"),
            Group::Leave => n("LEAVE"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Save,
    Statistics,
    History,
    Photo,
    Companion,
    Options,
    Controls,
    Cheats,
    Resign,
    Restart,
    Menu,
    Quit,
}

/// One thing to do: what it says, the key that does it too or a word about it at its right, and
/// what it says under the pointer.
struct Entry {
    does: Does,
    group: Group,
    label: &'static str,
    key: Option<String>,
    note: Option<String>,
    tip: Option<String>,
    enabled: bool,
    /// It asks to be clicked again: lit in red.
    armed: bool,
}

/// What kind of battle this is and how it stands, as far as the menu goes by it.
struct Standing<'a> {
    keys: &'a crate::keys::Bindings,
    /// It can be saved, and begun again as it was; when it last was saved, in its own time; its
    /// record is still being kept.
    saves: bool,
    saved_at: Option<u64>,
    recorded: bool,
    companion_open: bool,
    cheats: bool,
    /// The player has an army to give up, allies who would get it, and has clicked RESIGN once.
    fights: bool,
    allied: bool,
    resign_armed: bool,
    /// It is won or lost.
    over: bool,
    from_editor: bool,
    /// The menu's page it came from.
    back_to: crate::menu::Page,
}

impl<'a> Standing<'a> {
    fn of(game: &'a Game, back_to: crate::menu::Page) -> Standing<'a> {
        Standing {
            keys: &game.keys,
            saves: game.can_save(),
            saved_at: game.saved_at,
            recorded: game.record.available(),
            companion_open: game.companion_open,
            cheats: game.cheats_available(),
            fights: game.mission.is_none() && !game.tutorial && !game.spectator && game.playback.is_none(),
            allied: !game.allies().is_empty(),
            resign_armed: game.resign_armed,
            over: game.outcome.is_some(),
            from_editor: game.from_editor,
            back_to,
        }
    }
}

/// What this battle offers, in the order it is shown: keeping the battle, its figures, its story,
/// its pictures; the settings; the ways out.
fn entries(battle: &Standing) -> Vec<Entry> {
    let of = |does, group, label| Entry { does, group, label, key: None, note: None, tip: None, enabled: true, armed: false };
    let key = |action: &str| battle.keys.has(action).then(|| battle.keys.text(action));
    let mut all = Vec::with_capacity(12);
    if battle.saves {
        // (When it was last saved, in the battle's time: the menu stays open.)
        let saved = battle.saved_at.map(|at| tf("Saved at {time}", &[("time", &crate::stats::clock(at))]));
        all.push(Entry { note: saved, enabled: battle.recorded, ..of(Does::Save, Group::Battle, n("SAVE GAME")) });
    }
    all.push(of(Does::Statistics, Group::Battle, n("STATISTICS")));
    all.push(Entry { key: key("event_history"), tip: Some(battle.keys.tip(n("What happened in this battle, and where ({key})"), "event_history")), ..of(Does::History, Group::Battle, n("BATTLE EVENT HISTORY")) });
    all.push(Entry { key: key("photo_mode"), ..of(Does::Photo, Group::Battle, n("PHOTO MODE")) });
    let companion = if battle.companion_open { n("CLOSE THE COMPANION SCREEN") } else { n("COMPANION SCREEN") };
    all.push(Entry { key: key("companion"), tip: Some(battle.keys.tip(n("The map and intel on a second display, or over the battle with one ({key})"), "companion")), ..of(Does::Companion, Group::Battle, companion) });
    all.push(of(Does::Options, Group::Settings, n("OPTIONS")));
    all.push(of(Does::Controls, Group::Settings, n("CONTROLS")));
    if battle.cheats {
        all.push(of(Does::Cheats, Group::Settings, n("CHEATS")));
    }
    // Resigning (skirmish and multiplayer; in a team game the army goes to the allies).
    if battle.fights {
        let tip = battle.allied.then(|| t("Your army goes to your allies; your Commander blows up").to_string());
        all.push(Entry { tip, armed: battle.resign_armed, ..of(Does::Resign, Group::Leave, if battle.resign_armed { n("REALLY RESIGN?") } else { n("RESIGN") }) });
    }
    if battle.saves && !battle.from_editor && !battle.over {
        all.push(Entry { tip: Some(t("The same battle again, from its start").to_string()), ..of(Does::Restart, Group::Leave, n("RESTART")) });
    }
    // (The way back names where it goes: the page the battle came from.)
    all.push(of(Does::Menu, Group::Leave, if battle.from_editor { n("BACK TO THE EDITOR") } else { back_label(battle.back_to) }));
    all.push(of(Does::Quit, Group::Leave, n("QUIT TO DESKTOP")));
    all
}

/// An entry's lettering, its mark's socket, and the room round them.
const LETTERS: f32 = 14.0;
const SOCKET: f32 = 26.0;
const LEAD: f32 = 7.0;

impl Entry {
    /// How wide it wants to be: its label whole, and its key beside it.
    fn width(&self, ctx: &egui::Context) -> f32 {
        let wide = |text: &str, font: egui::FontId, spaced: f32| ctx.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x) + spaced * text.chars().count().saturating_sub(1) as f32;
        let label = wide(t(self.label), strong(LETTERS), ta_ui::i18n::tracking(0.8));
        let beside = self.key.as_ref().map(|k| wide(k, strong(11.0), 0.0) + 12.0).or_else(|| self.note.as_ref().map(|n| wide(n, body(11.5), 0.0)));
        LEAD + SOCKET + 11.0 + label + beside.map_or(0.0, |b| b + 14.0) + 10.0
    }
}

/// Those of `entries` in `groups`, in a column `wide` across, each group under its name; the one
/// clicked goes into `done`. Returns where the column's foot is.
fn column(ui: &mut Ui, entries: &[Entry], groups: &[Group], wide: f32, done: &mut Option<Does>) -> f32 {
    ui.vertical(|ui| {
        ui.set_width(wide);
        ui.spacing_mut().item_spacing.y = ENTRY_GAP;
        for (k, group) in groups.iter().enumerate() {
            if k > 0 {
                ui.add_space(9.0);
            }
            heading(ui, group.name());
            for e in entries.iter().filter(|e| e.group == *group) {
                if entry(ui, e).clicked() {
                    *done = Some(e.does);
                }
            }
        }
        ui.min_rect().bottom()
    })
    .inner
}

/// A group's name over a seam.
fn heading(ui: &mut Ui, name: &str) {
    ui.label(w::caption(name));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter().add(metal::seam(rect.x_range(), rect.min.y + 1.0));
}

/// One thing to do, as wide as its column: flat on the plate, raised and lit where it is pointed at
/// or has the focus.
fn entry(ui: &mut Ui, e: &Entry) -> Response {
    let label = t(e.label);
    let sense = if e.enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY), sense);
    // (A double click on RESIGN asks, and answers nothing.)
    if e.armed {
        let fresh = ta_ui::fresh::just_up(ui.ctx(), response.id);
        response = ta_ui::fresh::answer(response, fresh);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, e.enabled, label));
    w::reveal_focus(ui, &response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Button);
    }
    if ui.is_rect_visible(rect) {
        let over = e.enabled && (response.hovered() || response.has_focus());
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), over, 0.12).max(w::press_light(ui, &response));
        let down = e.enabled && response.is_pointer_button_down_on();
        let painter = ui.painter();
        if e.armed {
            painter.add(metal::slab(ui.ctx(), rect, metal::Slab::Rust, hot, down));
        } else {
            painter.rect_filled(rect, CornerRadius::same(1), Color32::from_white_alpha(6));
            if hot > 0.0 {
                let lit = |c: Color32| c.gamma_multiply(hot);
                painter.add(metal::vgrad(rect, lit(Color32::from_rgb(66, 61, 48)), lit(Color32::from_rgb(38, 36, 29))));
                painter.hline(rect.x_range(), rect.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha((26.0 * hot) as u8)));
                painter.hline(rect.x_range(), rect.max.y - 0.5, Stroke::new(1.0, Color32::from_black_alpha((150.0 * hot) as u8)));
                painter.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), CornerRadius::ZERO, lit(AMBER));
            }
        }
        let sink = vec2(0.0, if down { 1.0 } else { 0.0 });
        // (Resigning in its own red from the start.)
        let (rest, bright) = if e.does == Does::Resign { (Color32::from_rgb(224, 124, 102), Color32::from_rgb(255, 168, 144)) } else { (TEXT, Color32::from_rgb(255, 246, 206)) };
        let ink = if !e.enabled { STEEL_DIM } else if e.armed { CREAM } else { rest.lerp_to_gamma(bright, hot) };
        let socket = Rect::from_center_size(pos2(rect.min.x + LEAD + SOCKET / 2.0, rect.center().y), vec2(SOCKET, SOCKET));
        if !e.armed {
            painter.add(metal::well(socket, INSET));
        }
        let mark = if !e.enabled { STEEL_DIM } else if e.armed || e.does == Does::Resign { ink } else { STEEL.lerp_to_gamma(AMBER_BRIGHT, hot) };
        paint_mark(painter, e.does, socket.center() + sink, mark, INSET);
        // Its key as a cap, or a word about it, at its right.
        let mut right = rect.max.x - 9.0;
        if let Some(key) = &e.key {
            let text = w::fitted_galley(ui, |size| RichText::new(key).font(strong(size)), 11.0, rect.width() * 0.36, 0.75);
            let cap = Rect::from_min_max(pos2(right - text.size().x - 12.0, rect.center().y - 10.0), pos2(right, rect.center().y + 10.0));
            painter.add(metal::slab(ui.ctx(), cap, metal::Slab::Steel, hot * 0.4, false));
            metal::slab_text(painter, cap.center() - vec2(0.0, 0.5), text, true, STEEL.lerp_to_gamma(CREAM, hot), false);
            right = cap.min.x - 8.0;
        } else if let Some(note) = &e.note {
            let text = w::fitted_galley(ui, |size| RichText::new(note).font(body(size)), 11.5, rect.width() * 0.42, 0.8);
            painter.galley_with_override_text_color(pos2(right - text.size().x, rect.center().y - text.size().y / 2.0), text.clone(), GREEN.gamma_multiply(0.85));
            right -= text.size().x + 8.0;
        }
        let x = socket.max.x + 11.0;
        let text = w::fitted_galley(ui, |size| RichText::new(label).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.8 * size / LETTERS)), LETTERS, right - x, 0.72);
        let at = pos2(x, rect.center().y - text.size().y / 2.0) + sink;
        painter.galley_with_override_text_color(at + vec2(0.0, 1.0), text.clone(), Color32::from_black_alpha(170));
        painter.galley_with_override_text_color(at, text, ink);
        w::focus_ring(ui, &response, rect);
    }
    let response = match &e.tip {
        Some(tip) => response.on_hover_text(tip),
        None if !e.enabled => response.on_hover_text(t(crate::replay::RECORDING_STOPPED)),
        None => response,
    };
    if e.enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// What each entry does, drawn as a mark some eighteen points across round `c`: strokes in `ink`,
/// as the launcher's rail has its own (`behind`: what it lies on, for what one shape hides of
/// another).
fn paint_mark(painter: &egui::Painter, does: Does, c: Pos2, ink: Color32, behind: Color32) {
    let stroke = Stroke::new(1.5, ink);
    let at = |(x, y): (f32, f32)| c + vec2(x, y);
    let line = |points: &[(f32, f32)]| painter.add(Shape::line(points.iter().map(|&p| at(p)).collect(), stroke));
    let outline = |points: &[(f32, f32)]| painter.add(Shape::closed_line(points.iter().map(|&p| at(p)).collect(), stroke));
    let solid = |points: &[(f32, f32)]| painter.add(Shape::convex_polygon(points.iter().map(|&p| at(p)).collect(), ink, Stroke::NONE));
    let block = |x0: f32, y0: f32, x1: f32, y1: f32| painter.rect_filled(Rect::from_min_max(at((x0, y0)), at((x1, y1))), CornerRadius::ZERO, ink);
    let arc = |r: f32, from: f32, to: f32| painter.add(Shape::line((0..=20).map(|k| c + egui::Vec2::angled((from + (to - from) * k as f32 / 20.0).to_radians()) * r).collect(), stroke));
    match does {
        // A disk.
        Does::Save => {
            outline(&[(-7.0, -7.0), (4.0, -7.0), (7.0, -4.0), (7.0, 7.0), (-7.0, 7.0)]);
            block(-3.5, -7.0, 2.5, -2.6);
            line(&[(-4.0, 7.0), (-4.0, 1.4), (4.0, 1.4), (4.0, 7.0)]);
        }
        // Bars.
        Does::Statistics => {
            block(-7.0, 1.0, -3.6, 7.0);
            block(-1.7, -3.0, 1.7, 7.0);
            block(3.6, -7.0, 7.0, 7.0);
        }
        // A clock.
        Does::History => {
            painter.circle_stroke(c, 7.2, stroke);
            line(&[(0.0, -4.4), (0.0, 0.4), (3.4, 2.4)]);
        }
        // A camera.
        Does::Photo => {
            painter.rect_stroke(Rect::from_min_max(at((-8.0, -4.4)), at((8.0, 6.4))), CornerRadius::same(1), stroke, StrokeKind::Middle);
            solid(&[(-3.6, -4.4), (-2.2, -7.2), (2.2, -7.2), (3.6, -4.4)]);
            painter.circle_stroke(at((0.0, 1.0)), 3.0, stroke);
        }
        // A screen, and one more before it.
        Does::Companion => {
            painter.rect_stroke(Rect::from_min_max(at((-8.0, -7.0)), at((4.6, 2.2))), CornerRadius::same(1), stroke, StrokeKind::Middle);
            line(&[(-5.4, 5.4), (0.4, 5.4)]);
            let front = Rect::from_min_max(at((0.0, -1.4)), at((8.2, 6.8)));
            painter.rect_filled(front.expand(1.6), CornerRadius::ZERO, behind);
            painter.rect(front, CornerRadius::same(1), ink.gamma_multiply(0.35), stroke, StrokeKind::Middle);
        }
        // Three faders.
        Does::Options => {
            for (y, knob) in [(-5.2, -2.8), (0.0, 3.6), (5.2, -0.8)] {
                line(&[(-7.6, y), (7.6, y)]);
                block(knob - 2.0, y - 2.4, knob + 2.0, y + 2.4);
            }
        }
        // A keyboard.
        Does::Controls => {
            painter.rect_stroke(Rect::from_min_max(at((-8.4, -5.4)), at((8.4, 5.4))), CornerRadius::same(1), stroke, StrokeKind::Middle);
            for x in [-5.0, -1.7, 1.6, 4.9] {
                block(x - 0.9, -2.9, x + 0.9, -1.1);
            }
            line(&[(-3.8, 2.2), (3.8, 2.2)]);
        }
        // A spark, and a small one.
        Does::Cheats => {
            solid(&[(-1.2, -7.6), (0.5, 0.8), (-1.2, 8.0), (-2.9, 0.8)]);
            solid(&[(-8.0, 0.6), (-1.2, -1.1), (6.0, 0.6), (-1.2, 2.3)]);
            line(&[(5.6, -7.6), (5.6, -3.0)]);
            line(&[(3.3, -5.3), (7.9, -5.3)]);
        }
        // A flag struck.
        Does::Resign => {
            line(&[(-6.0, -7.8), (-6.0, 7.8)]);
            solid(&[(-5.2, -7.2), (7.0, -7.2), (4.0, -3.4), (-5.2, -3.4)]);
            solid(&[(-5.2, -3.5), (4.0, -3.5), (7.0, 0.4), (-5.2, 0.4)]);
        }
        // Round again.
        Does::Restart => {
            arc(6.4, -40.0, 250.0);
            solid(&[(3.2, -8.2), (3.6, -1.6), (8.6, -4.6)]);
        }
        // Out through the door.
        Does::Menu => {
            line(&[(0.4, -7.2), (7.2, -7.2), (7.2, 7.2), (0.4, 7.2)]);
            line(&[(3.6, 0.0), (-7.0, 0.0)]);
            line(&[(-3.2, -4.0), (-7.2, 0.0), (-3.2, 4.0)]);
        }
        // The power switch.
        Does::Quit => {
            arc(6.6, -55.0, 235.0);
            line(&[(0.0, -8.0), (0.0, -1.2)]);
        }
    }
}

// ---- The battle -----------------------------------------------------------------------------

/// The ground fought over, `tall` high in a steel frame: the armies on it, what is fought there and
/// who against whom, and RESUME, whose click this answers.
fn ground(ui: &mut Ui, game: &Game, assets: &Assets, tall: f32, goes_on: bool) -> Response {
    let (frame, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    let rect = frame.shrink(6.0);
    ui.painter().add(metal::well(rect, INSET));
    // (In a battle that goes on behind the menu, and in a replay, their middle moves by steps: the
    // view glides after it.)
    let forces = forces(game).map(|to| {
        let (kept, now) = (egui::Id::new("pause_ground"), ui.input(|i| i.time));
        let at = match ui.data(|d| d.get_temp::<(f64, [f32; 3])>(kept)) {
            Some((seen, was)) if now - seen < 0.5 => {
                let k = 1.0 - (-1.5 * (now - seen) as f32).exp();
                std::array::from_fn(|i| was[i] + (to[i] - was[i]) * k)
            }
            _ => to,
        };
        ui.data_mut(|d| d.insert_temp(kept, (now, at)));
        at
    });
    let part = crate::sand_table::Part { at: forces.map(|f| (f[0], f[1])), across: forces.map_or(ACROSS.1, |f| f[2]), foot: (WORDS / rect.height()).clamp(0.25, 0.62), over: OVER };
    let window = crate::sand_table::window(ui, assets, "pause", &game.setup.map, rect, part);
    let painter = ui.painter_at(rect);
    if let Some(window) = &window {
        armies(&painter, game, window);
    }
    // (Dark under the words along the foot, falling off to the open ground.)
    painter.add(panel::shade(rect, 24, 12, |u, v| {
        let left = 0.45 * panel::shade_fall(u / 0.70);
        let foot = 0.82 * panel::shade_fall((1.0 - v) / 0.80);
        1.0 - (1.0 - left) * (1.0 - foot)
    }));
    // RESUME on the right of the foot, as wide as its words need.
    let label = if goes_on { n("BACK TO THE BATTLE") } else { n("RESUME") };
    let high = RESUME.y.min(tall * 0.46).round();
    let words = w::galley(ui, RichText::new(t(label)).font(display((high * 0.5).round()))).size().x + high * 1.5;
    let size = vec2(RESUME.x.max(words).min(rect.width() * 0.5).round(), high);
    let at = Rect::from_min_size(rect.max - vec2(14.0, 14.0) - size, size);
    painter.add(egui::Shadow { offset: [0, 4], blur: 20, spread: 2, color: Color32::from_black_alpha(170) }.as_shape(at, CornerRadius::same(2)));
    // What is fought there, over who fights.
    let left = rect.min.x + 16.0;
    let room = at.min.x - 18.0 - left;
    let mut foot = rect.max.y - 13.0;
    match sides(ui, game, room) {
        Some(sides) => {
            foot -= 17.0;
            sides.paint(&painter, pos2(left, foot + 8.5));
        }
        None => {
            let words = w::fitted_galley(ui, |size| RichText::new(kind(game, assets)).font(strong(size)), 13.5, room, 0.8);
            foot -= words.size().y;
            metal::outlined(&painter, pos2(left, foot).round(), words, AMBER_BRIGHT);
        }
    }
    let what = match &game.scenario {
        Some(run) => crate::scenario::words(&run.id, &run.title).to_string(),
        None => map_title(game, assets),
    };
    let what = ta_ui::i18n::upper(&what);
    let title = w::fitted_galley(ui, |size| RichText::new(&what).font(display(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.6 * size / 34.0)), if tall > 150.0 { 34.0 } else { 27.0 }, room, 0.6);
    metal::embossed(&painter, pos2(left - 1.0, foot - title.size().y - 1.0).round(), title, TEXT_BRIGHT);
    painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_black_alpha(190)), StrokeKind::Inside);
    ui.painter().add(metal::bezel(rect, 4.0, true));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::top_down(egui::Align::Min)));
    panel::hero_button(&mut child, label, size, true)
}

/// The middle of the forces whose figures the page shows (our own, watching those of the player
/// watched), the place its ground is seen round, and how much of the map's longer side to show for
/// how far they are spread ([`ACROSS`]); none when they have none.
fn forces(game: &Game) -> Option<[f32; 3]> {
    let me = game.hud_player();
    let (mut x, mut z): (Vec<f32>, Vec<f32>) = game.sim.units().filter(|u| u.owner == me && !u.dead).map(|u| u.pos.to_f32()).map(|[x, _, z]| (x, z)).unzip();
    let (w, h) = game.sim.world.size_px();
    middle(&mut x, &mut z, w.max(h).to_f32())
}

/// [`forces`] of units at these places on a map `long` pixels long: where the middle one each way
/// stands (their mean would be drawn off a base by the extractors far round it), and the share of
/// the map to show.
fn middle(x: &mut [f32], z: &mut [f32], long: f32) -> Option<[f32; 3]> {
    if x.is_empty() {
        return None;
    }
    let half = x.len() / 2;
    let (at_x, at_z) = (*x.select_nth_unstable_by(half, f32::total_cmp).1, *z.select_nth_unstable_by(half, f32::total_cmp).1);
    // (Most of them: two deviations either way, and as much again round them.)
    let spread = (x.iter().map(|x| ((x - at_x) as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt() as f32 * 4.0 / long.max(1.0);
    Some([at_x, at_z, (spread * 1.6).clamp(ACROSS.0, ACROSS.1)])
}

/// The armies on the ground, as the minimap has them (what the player sees and what their radar
/// tells of): a dot each in its player's colour, a square for a building, and a ring breathing
/// round the player's own Commander.
fn armies(painter: &egui::Painter, game: &Game, window: &crate::sand_table::Window) {
    if window.shown <= 0.0 {
        return;
    }
    let colours: Vec<Color32> = game.sim.players.iter().map(|p| crate::palette::team_color(p.color)).collect();
    let clip = painter.clip_rect().expand(4.0);
    let mut dots = egui::Mesh::default();
    let round = std::array::from_fn::<egui::Vec2, 8, _>(|k| egui::Vec2::angled((k as f32 + 0.5) * std::f32::consts::FRAC_PI_4));
    let mut dot = |at: Pos2, r: f32, colour: Color32| {
        let first = dots.vertices.len() as u32;
        for by in round {
            dots.colored_vertex(at + by * r, colour);
        }
        for k in 1..7 {
            dots.add_triangle(first, first + k, first + k + 1);
        }
    };
    let mut buildings = egui::Mesh::default();
    // (One mark for all that stand in one place: an army of thousands has as many dots as the
    // picture has room for.)
    let mut taken = std::collections::HashSet::new();
    let mut commander = None;
    for u in game.sim.units() {
        if u.dead || u.carried_by.is_some() {
            continue;
        }
        let seen = game.seen(u);
        if seen == ta_sim::Seen::Hidden {
            continue;
        }
        let p = u.pos.to_f32();
        let at = window.placed.at(p[0], p[2]);
        if !clip.contains(at) {
            continue;
        }
        let kind = game.sim.unit_type(u);
        if kind.def.is_commander && u.owner == game.hud_player() && seen == ta_sim::Seen::Visible {
            commander = Some((at, u.owner));
            continue;
        }
        if !taken.insert(((at.x / 2.0) as i32, (at.y / 2.0) as i32, u.owner)) {
            continue;
        }
        let known = seen == ta_sim::Seen::Visible;
        let building = known && kind.locomotion == ta_sim::Locomotion::Static;
        // (Radar tells of a contact, not whose it is.)
        let colour = if known { colours.get(u.owner as usize).copied().unwrap_or(STEEL).lerp_to_gamma(Color32::WHITE, 0.18) } else { TEXT_BRIGHT.gamma_multiply(0.8) };
        let (rim, colour) = (Color32::from_black_alpha(190).gamma_multiply(window.shown), colour.gamma_multiply(window.shown));
        if building {
            let square = |r: f32| Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r));
            buildings.add_colored_rect(square(3.6), rim);
            buildings.add_colored_rect(square(2.6), colour);
        } else {
            dot(at, 3.3, rim);
            dot(at, 2.3, colour);
        }
    }
    painter.add(Shape::mesh(buildings));
    painter.add(Shape::mesh(dots));
    if let Some((at, owner)) = commander {
        let colour = colours.get(owner as usize).copied().unwrap_or(STEEL);
        let beat = if motion::still(painter.ctx()) { 0.35 } else { (painter.ctx().input(|i| i.time) / 1.8).fract() as f32 };
        painter.circle_stroke(at, 6.0 + 11.0 * beat, Stroke::new(1.6, AMBER_BRIGHT.gamma_multiply((1.0 - beat) * window.shown)));
        painter.circle(at, 5.0, colour.gamma_multiply(window.shown), Stroke::new(1.8, Color32::from_black_alpha(220).gamma_multiply(window.shown)));
        painter.circle_stroke(at, 6.6, Stroke::new(1.2, AMBER_BRIGHT.gamma_multiply(window.shown)));
    }
}

/// What kind of battle this is, where that says more than who fights: a campaign's mission, a
/// scenario on its difficulty.
fn kind(game: &Game, assets: &Assets) -> String {
    if let Some(m) = &game.setup.mission
        && let Some(campaign) = assets.campaigns.iter().find(|c| c.id == m.campaign)
    {
        return tf("{campaign} · mission {n} of {total}", &[("campaign", &crate::campaign::campaign_title(&campaign.title)), ("n", &(m.index + 1)), ("total", &campaign.missions.len())]);
    }
    if let Some(s) = &game.setup.scenario {
        return format!("{} · {}", t("Scenario"), t(crate::setup::difficulty_name(s.difficulty)));
    }
    tf("{n} players", &[("n", &game.setup.players.len())])
}

/// Who fights whom, on one line: the players of a side by name, a lamp in their colour before each
/// (dark once they are beaten), ours first.
struct Sides {
    parts: Vec<Part>,
}

enum Part {
    /// Players of one name (computer players alike): their lamps, and it.
    Players(Vec<(Color32, bool)>, std::sync::Arc<egui::Galley>),
    Against(std::sync::Arc<egui::Galley>),
}

/// The width of a lamp in the line, and the gap between its parts.
const LAMP: f32 = 12.0;
const APART: f32 = 11.0;

/// The line of this battle's players, `room` wide at most; none where they do not fit, or say less
/// than the kind of battle does (a mission, a scenario).
fn sides(ui: &Ui, game: &Game, room: f32) -> Option<Sides> {
    if game.setup.mission.is_some() || game.setup.scenario.is_some() {
        return None;
    }
    let players = &game.sim.players;
    let ours = players.get(game.hud_player() as usize).map(|p| p.team);
    let mut teams: Vec<u8> = Vec::new();
    for team in ours.into_iter().chain(players.iter().map(|p| p.team)) {
        if !teams.contains(&team) {
            teams.push(team);
        }
    }
    let words = |text: &str, colour: Color32| w::galley(ui, RichText::new(text).font(strong(13.5)).color(colour));
    let mut parts = Vec::new();
    for (k, team) in teams.iter().enumerate() {
        if k > 0 {
            parts.push(Part::Against(w::galley(ui, RichText::new(t("vs")).font(body(12.5)).color(STEEL))));
        }
        let mut alike: Vec<(String, Vec<(Color32, bool)>)> = Vec::new();
        for (i, p) in players.iter().enumerate().filter(|(_, p)| p.team == *team) {
            let (name, lamp) = (game.player_label(i as u8), (crate::palette::team_color(p.color), !p.defeated));
            match alike.iter_mut().find(|(n, _)| *n == name) {
                Some((_, lamps)) => lamps.push(lamp),
                None => alike.push((name, vec![lamp])),
            }
        }
        for (name, lamps) in alike {
            let name = if lamps.len() > 1 { tf("{level} ×{n}", &[("level", &name), ("n", &lamps.len())]) } else { name };
            let colour = if lamps.iter().any(|l| l.1) { AMBER_BRIGHT } else { STEEL_DIM };
            parts.push(Part::Players(lamps, words(&name, colour)));
        }
    }
    let sides = Sides { parts };
    (sides.width() <= room).then_some(sides)
}

impl Sides {
    fn width(&self) -> f32 {
        let part = |p: &Part| match p {
            Part::Players(lamps, name) => lamps.len() as f32 * LAMP + 3.0 + name.size().x,
            Part::Against(word) => word.size().x,
        };
        self.parts.iter().map(part).sum::<f32>() + APART * self.parts.len().saturating_sub(1) as f32
    }

    /// Painted from `at` on, the middle of its left end.
    fn paint(&self, painter: &egui::Painter, at: Pos2) {
        let mut x = at.x;
        let write = |x: f32, galley: &std::sync::Arc<egui::Galley>| {
            let to = pos2(x, at.y - galley.size().y / 2.0).round();
            for by in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0), vec2(0.5, 1.5)] {
                painter.galley_with_override_text_color(to + by, galley.clone(), Color32::from_black_alpha(150));
            }
            painter.galley(to, galley.clone(), CREAM);
        };
        for part in &self.parts {
            match part {
                Part::Players(lamps, name) => {
                    for (colour, on) in lamps {
                        painter.add(metal::lamp(pos2(x + 4.5, at.y), 4.0, *colour, if *on { 1.0 } else { 0.0 }));
                        x += LAMP;
                    }
                    x += 3.0;
                    write(x, name);
                    x += name.size().x + APART;
                }
                Part::Against(word) => {
                    write(x, word);
                    x += word.size().x + APART;
                }
            }
        }
    }
}

/// The battle in figures, in a line of dials: the army and what it is worth, what the economy brings
/// in, what was built, lost and destroyed, and the Commander's health.
fn figures(ui: &mut Ui, game: &Game) {
    let me = game.hud_player() as usize;
    let Some(player) = game.sim.players.get(me) else { return };
    let now = crate::stats::finals(game).get(me).copied().flatten();
    let s = &player.stats;
    let income = |v: f32| if v >= 1000.0 { format!("+{v:.0}") } else { format!("+{v:.1}") };
    let dials: [(&str, String, Color32); 7] = [
        (n("UNITS"), now.map_or(player.unit_count, |s| s.units).to_string(), TEXT_BRIGHT),
        (n("ARMY VALUE"), now.map_or_else(|| "0".to_string(), |s| crate::stats::big(s.army_value)), TEXT_BRIGHT),
        (n("METAL"), income(now.map_or(0.0, |s| s.metal_income.to_f32())), Color32::from_rgb(196, 204, 214)),
        (n("ENERGY"), income(now.map_or(0.0, |s| s.energy_income.to_f32())), AMBER),
        (n("BUILT"), s.built.to_string(), TEXT_BRIGHT),
        (n("LOST"), s.lost.to_string(), if s.lost > 0 { RED } else { TEXT_BRIGHT }),
        (n("KILLS"), s.kills.to_string(), if s.kills > 0 { GREEN } else { TEXT_BRIGHT }),
    ];
    let health = game.local_commander().and_then(|id| game.sim.unit(id)).filter(|_| !game.spectator).map(|u| u.health_percent(game.sim.unit_type(u)));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
    let rect = rect.shrink2(vec2(2.0, 0.0));
    ui.painter().add(metal::well(rect, INSET));
    // (The Commander's dial, with its bar, is wider than the rest.)
    let cell = rect.width() / (dials.len() as f32 + if health.is_some() { 1.7 } else { 0.0 });
    let caption = |ui: &Ui, what: &str, wide: f32| w::fitted_galley(ui, |size| RichText::new(t(what)).font(strong(size)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(1.0 * size / 10.0)), 10.0, wide - 14.0, 0.7);
    for (k, (what, value, colour)) in dials.iter().enumerate() {
        let at = Rect::from_min_size(pos2(rect.min.x + cell * k as f32, rect.min.y), vec2(cell, rect.height()));
        if k > 0 {
            ui.painter().add(metal::seam_down(at.min.x, egui::Rangef::new(at.min.y + 9.0, at.max.y - 9.0)));
        }
        let value = w::fitted_galley(ui, |size| RichText::new(value).font(display(size)).color(*colour), 23.0, cell - 12.0, 0.6);
        let what = caption(ui, what, cell);
        ui.painter().galley(pos2(at.center().x - value.size().x / 2.0, at.min.y + 17.5 - value.size().y / 2.0), value, *colour);
        ui.painter().galley(pos2(at.center().x - what.size().x / 2.0, at.max.y - 12.5 - what.size().y / 2.0), what, STEEL);
    }
    if let Some(health) = health {
        let at = Rect::from_min_max(pos2(rect.min.x + cell * dials.len() as f32, rect.min.y), rect.max);
        ui.painter().add(metal::seam_down(at.min.x, egui::Rangef::new(at.min.y + 9.0, at.max.y - 9.0)));
        let inside = at.shrink2(vec2(14.0, 0.0));
        let colour = crate::palette::health_color(health as f32 / 100.0);
        let value = w::galley(ui, RichText::new(format!("{health}%")).font(strong(14.0)).color(colour));
        let what = caption(ui, n("COMMANDER"), inside.width() - value.size().x);
        let bar = Rect::from_min_max(pos2(inside.min.x, at.min.y + 12.0), pos2(inside.max.x, at.min.y + 23.0));
        let painter = ui.painter();
        painter.add(metal::well(bar, Color32::from_rgb(8, 8, 6)));
        let fill = Rect::from_min_max(bar.min + vec2(1.0, 1.0), pos2(bar.min.x + 1.0 + (bar.width() - 2.0) * health as f32 / 100.0, bar.max.y - 1.0));
        if fill.width() > 0.5 {
            painter.add(metal::vgrad(fill, colour, colour.lerp_to_gamma(Color32::BLACK, 0.5)));
        }
        let y = at.max.y - 14.0;
        painter.galley(pos2(inside.min.x, y - what.size().y / 2.0), what, STEEL);
        painter.galley(pos2(inside.max.x - value.size().x, y - value.size().y / 2.0), value, colour);
    }
}

/// The skirmish's mutators, and the ceasefire's time left; nothing for a battle without any.
fn mutators(ui: &mut Ui, game: &Game) {
    let tags = crate::menu::mutator_tags(&game.sim.mutators);
    if tags.is_empty() {
        return;
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        ui.label(w::caption("MUTATORS"));
        for tag in &tags {
            w::tag(ui, tag, AMBER);
        }
        if let Some(left) = game.sim.ceasefire_left() {
            ui.label(RichText::new(tf("ceasefire {clock}", &[("clock", &crate::stats::clock(left as u64))])).font(strong(13.0)).color(AMBER));
        }
    });
}

/// A mission's objectives and briefing, or a scenario's briefing (its goals are on the screen), as a
/// reminder: `tall` high at least, as the entries beside it are.
fn brief(ui: &mut Ui, game: &mut Game, assets: &Assets, tall: f32) {
    let from = ui.cursor().top();
    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
    // (The briefing takes what is left of that height, but shows some lines of itself.)
    let room = |ui: &Ui| (from + tall - ui.cursor().top() - 14.0).max(92.0);
    if let Some(m) = &game.mission {
        heading(ui, "OBJECTIVES");
        crate::campaign::objectives(ui, &m.victory, &m.defeat, assets);
        // (In the language picked since, where a mod translates it.)
        if game.briefing_in != ta_ui::i18n::data_generation() && !m.brief.is_empty() {
            game.briefing = crate::campaign::briefing(&assets.vfs, &m.brief);
            game.briefing_in = ta_ui::i18n::data_generation();
        }
        if !game.briefing.is_empty() {
            ui.add_space(8.0);
            let narration = format!("camps/briefs/{}.wav", m.narration.to_ascii_lowercase());
            ui.horizontal(|ui| {
                ui.label(w::caption("BRIEFING"));
                // The narrator again.
                if !m.narration.is_empty() && assets.vfs.exists(&narration) && ui.add(w::ActionButton::secondary("HEAR IT AGAIN").height(24.0)).clicked() {
                    game.music_requests.push(crate::chat::MusicRequest::Narration(narration.clone()));
                }
            });
            let area = egui::ScrollArea::vertical().max_height(ta_ui::scroll::whole_lines(room(ui), crate::campaign::BRIEF_LINE, 6.0));
            ta_ui::scroll::well(ui, area, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    crate::campaign::briefing_text(ui, &game.briefing);
                });
            });
        }
    } else if let Some(run) = &game.scenario {
        heading(ui, "BRIEFING");
        ta_ui::scroll::well(ui, egui::ScrollArea::vertical().max_height(room(ui)), |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(crate::scenario::words(&run.id, run.briefing.trim())).color(TEXT)).wrap());
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Page;

    /// A skirmish under way.
    fn skirmish(keys: &crate::keys::Bindings) -> Standing<'_> {
        Standing { keys, saves: true, saved_at: None, recorded: true, companion_open: false, cheats: true, fights: true, allied: false, resign_armed: false, over: false, from_editor: false, back_to: Page::Skirmish }
    }

    /// Every kind of battle offers what it has, in the same order, and names where its way back
    /// goes; what it has not is left out, not greyed.
    #[test]
    fn each_kind_of_battle_offers_what_it_has() {
        use Does::*;
        let keys = crate::keys::Bindings::from_config(&Default::default());
        let does = |battle: &Standing| entries(battle).iter().map(|e| e.does).collect::<Vec<_>>();
        let find = |battle: &Standing, does: Does| entries(battle).into_iter().find(|e| e.does == does).unwrap();
        let whole = skirmish(&keys);
        assert_eq!(does(&whole), [Save, Statistics, History, Photo, Companion, Options, Controls, Cheats, Resign, Restart, Menu, Quit]);
        assert_eq!(find(&whole, Menu).label, "BACK TO THE SKIRMISH SETUP");
        // A mission is not resigned, a multiplayer battle neither saved nor begun again (and has its
        // cheats only as its host allows), a replay is watched, a lesson left, a battle over not
        // begun again here (its page of results does that).
        let mission = Standing { fights: false, back_to: Page::Campaign, ..skirmish(&keys) };
        assert_eq!(does(&mission), [Save, Statistics, History, Photo, Companion, Options, Controls, Cheats, Restart, Menu, Quit]);
        let networked = Standing { saves: false, cheats: false, allied: true, back_to: Page::Multiplayer, ..skirmish(&keys) };
        assert_eq!(does(&networked), [Statistics, History, Photo, Companion, Options, Controls, Resign, Menu, Quit]);
        assert!(find(&networked, Resign).tip.is_some() && find(&whole, Resign).tip.is_none(), "the allies get the army");
        let watched = Standing { saves: false, fights: false, cheats: false, back_to: Page::Records, ..skirmish(&keys) };
        assert_eq!(does(&watched), [Statistics, History, Photo, Companion, Options, Controls, Menu, Quit]);
        assert_eq!(does(&Standing { over: true, ..skirmish(&keys) }).contains(&Restart), false);
        // The map editor's trial goes back to the editor, and is not begun again from here.
        let tried = Standing { from_editor: true, ..skirmish(&keys) };
        assert!(!does(&tried).contains(&Restart));
        assert_eq!(find(&tried, Menu).label, "BACK TO THE EDITOR");
        // What it says of how things stand.
        assert_eq!(find(&Standing { companion_open: true, ..skirmish(&keys) }, Companion).label, "CLOSE THE COMPANION SCREEN");
        let asked = find(&Standing { resign_armed: true, ..skirmish(&keys) }, Resign);
        assert!(asked.armed && asked.label == "REALLY RESIGN?");
        assert_eq!(find(&Standing { saved_at: Some(30 * 61), ..skirmish(&keys) }, Save).note.as_deref(), Some("Saved at 01:01"));
        let stopped = Standing { recorded: false, ..skirmish(&keys) };
        assert!(!find(&stopped, Save).enabled && entries(&stopped).iter().filter(|e| !e.enabled).count() == 1, "nothing to save from: said, not hidden");
        // Each group has something, and the keys that do the same stand by the entries.
        for battle in [&whole, &mission, &networked, &watched] {
            for group in [Group::Battle, Group::Settings, Group::Leave] {
                assert!(entries(battle).iter().any(|e| e.group == group), "{group:?}");
            }
        }
        for (what, action) in [(History, "event_history"), (Photo, "photo_mode"), (Companion, "companion")] {
            assert_eq!(find(&whole, what).key, Some(keys.text(action)), "{action}");
        }
    }

    /// Tab goes over the entries in the order they are shown, down each column, and Enter does the
    /// one it is on; one that cannot be done is passed over.
    #[test]
    fn the_keys_reach_every_entry_and_do_it() {
        let keys = crate::keys::Bindings::from_config(&Default::default());
        for (recorded, briefed) in [(true, false), (false, false), (true, true)] {
            let all = entries(&Standing { recorded, ..skirmish(&keys) });
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            let columns: &[&[Group]] = if briefed { &[&[Group::Battle], &[Group::Settings, Group::Leave]] } else { &[&[Group::Battle], &[Group::Settings], &[Group::Leave]] };
            let press = |key: Option<egui::Key>| {
                let events = key.map(|key| [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() })).into_iter().flatten().collect();
                let mut done = None;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1053.0, 592.0))), events, ..Default::default() };
                ctx.run_ui(input, |ui| {
                    ui.horizontal_top(|ui| {
                        for groups in columns {
                            column(ui, &all, groups, 300.0, &mut done);
                        }
                    });
                })
                .drop_without_applying_deltas();
                done
            };
            press(None);
            let mut did = Vec::new();
            for _ in 0..all.iter().filter(|e| e.enabled).count() {
                assert_eq!(press(Some(egui::Key::Tab)), None);
                did.extend(press(Some(egui::Key::Enter)));
            }
            assert_eq!(did, all.iter().filter(|e| e.enabled).map(|e| e.does).collect::<Vec<_>>(), "recorded: {recorded}, briefed: {briefed}");
        }
    }

    /// RESIGN double clicked asks, and gives up nothing: the second click was meant for the button the
    /// question has come in the place of. One made half a second after it came up resigns.
    #[test]
    fn a_double_click_on_resign_gives_nothing_up() {
        let keys = crate::keys::Bindings::from_config(&Default::default());
        for (apart, given_up) in [(0.1, false), (0.45, false), (0.6, true)] {
            let ctx = egui::Context::default();
            crate::theme::install_compact(&ctx);
            let (mut armed, mut resigned) = (false, false);
            let mut frame = |time: f64, events: Vec<egui::Event>| {
                let all = entries(&Standing { resign_armed: armed, ..skirmish(&keys) });
                let mut done = None;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), time: Some(time), events, ..Default::default() };
                ctx.run_ui(input, |ui| {
                    column(ui, &all, &[Group::Leave], 300.0, &mut done);
                })
                .drop_without_applying_deltas();
                // (As the page takes it: the first click asks, the second gives up.)
                if done == Some(Does::Resign) {
                    resigned |= armed;
                    armed = !armed;
                }
                (armed, resigned)
            };
            frame(0.0, Vec::new());
            let first = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, of)| of.iter().copied()).find(|w| w.sense.senses_click()).unwrap());
            let button = |pressed| egui::Event::PointerButton { pos: first.rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(1.0, vec![egui::Event::PointerMoved(first.rect.center()), button(true)]);
            assert_eq!(frame(1.05, vec![button(false)]), (true, false), "it asks");
            frame(1.07, Vec::new());
            frame(1.07 + apart, vec![button(true)]);
            assert_eq!(frame(1.12 + apart, vec![button(false)]), (!given_up, given_up), "{apart} s after it");
        }
    }

    /// The ground shown is the base's, however many extractors stand far round it; as wide as they
    /// are spread, within what the picture takes.
    #[test]
    fn the_ground_shown_is_where_most_of_the_forces_are() {
        let base = (0..60).map(|k| (4000.0 + (k % 8) as f32 * 32.0, 500.0 + (k / 8) as f32 * 32.0));
        let far = (0..40).map(|k| (100.0 + k as f32 * 95.0, 1500.0 + k as f32 * 80.0));
        let (mut x, mut z): (Vec<f32>, Vec<f32>) = base.chain(far).unzip();
        let [at_x, at_z, across] = middle(&mut x, &mut z, 5000.0).unwrap();
        assert!((3700.0..4300.0).contains(&at_x) && (500.0..760.0).contains(&at_z), "{at_x} {at_z}");
        assert_eq!(across, ACROSS.1, "all over the map");
        assert_eq!(middle(&mut [300.0], &mut [400.0], 5000.0), Some([300.0, 400.0, ACROSS.0]), "the Commander alone");
        assert_eq!(middle(&mut [], &mut [], 5000.0), None);
    }
}
