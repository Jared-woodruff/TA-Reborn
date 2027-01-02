//! The plate at the head of the Benchmark page: what this computer came to, over the scenes it was measured
//! on. Its class is a medal (`crate::foundry`), with the score beside it and the
//! three parts of that under them, each a row of lights, and the battles it keeps smooth; along the foot runs the road through the classes, lit
//! as far as the score has come, the medal of the next one built as far as that. The scenes are the pictures the
//! run took, the one looked at large on the plate, all eight in bays under it.
//!
//! A run that has just ended arrives, once. The game has shown its score climb already (its `benchmark/ending.rs`), so
//! that stands: the scenes light up one after another, and what only the launcher knows, how it compares with the
//! runs before it, is stamped on. It is over in a second and a half, and a click or a key has it over at once. With
//! reduced motion it is there from the start.

use std::path::{Path, PathBuf};

use egui::emath::TSTransform;
use egui::{Color32, Context, CornerRadius, Id, Mesh, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{Battle, LEAST_FPS, Mode, Part, REFERENCE_BATTLE, Report, Stats, TARGET_FPS};
pub(super) use ta_ui::benchmark::{CLASSES, CPU, GPU, RAM, along, dialled, gauge, tier_color};
use ta_ui::benchmark::{SCENES, SLOT, battle_gauge, battle_share, battle_words, cast, scene_at, score_at, starts};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion, pad};

mod share;

pub(crate) use share::Share;

use super::{deck, posters};
use crate::benchmarks::Pictures;
use crate::foundry::{self, Foundry, Piece, Stance};
use crate::library::screen::{self, by};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How high the scales of its three parts stand under the picture, where nothing stands beside that.
const STRIP: f32 = 54.0;
/// Narrower than this inside, what is told of the run stands on the picture and not beside it.
const BESIDE: f32 = 600.0;
/// The worlds the scenes are staged on, by their maps' names, in [`SCENES`]'s order.
pub(super) const WORLDS: [&str; 8] = ["Sapphire Reach", "Greenmantle", "Highland Rift", "Lagrange Station", "Redstone Mesas", "Reactor Grid", "Cinder Basin", "Midnight Square"];

// ---- What it tells ---------------------------------------------------------------------------

/// A run's results, as the plate tells them.
#[derive(Clone, Copy)]
pub(super) struct Run<'a> {
    pub report: &'a Report,
    pub file: &'a Path,
    /// The run like it before it, and whether it beat every other like it.
    pub before: Option<&'a Report>,
    pub best: bool,
}

pub(super) enum Tells<'a> {
    Run(Run<'a>),
    /// A run is under way: what and for how long, what is to be known of it, and whether it can be stopped yet.
    /// (`from`: the scene it begins with, on show until its own pictures come.)
    UnderWay { what: String, how: &'a str, stops: bool, from: usize },
    /// There has been none yet: what it is, and why there can be none now.
    Nothing { what: &'a str, why: Option<&'a str> },
}

/// The pictures there are for the scenes: those the run took, and those of the worlds they are staged on.
pub(super) struct Seen<'a> {
    pub taken: &'a Pictures,
    pub worlds: [Option<(TextureHandle, f32)>; 8],
}

/// What the player asked for on the plate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Full,
    Quick,
    Stop,
    /// A scene's picture, by itself.
    Picture(PathBuf),
}

// ---- How it stands ---------------------------------------------------------------------------

/// How large the plate is and where its parts stand, from its corner: from the line the conduits round it run along.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    size: Vec2,
    /// Of its steel.
    weight: f32,
    /// What is told stands beside the picture (else on it).
    beside: bool,
    /// The picture of the scene looked at; all of them (where there is a `film` of them), a bay each, in so many rows.
    screen: Rect,
    film: bool,
    scenes: [Rect; 8],
    rows: usize,
    /// What is told of the run, the medal in it, and the scales of its three parts; after them, where there is room for
    /// it, that of the battles it keeps smooth.
    told: Rect,
    medal: Rect,
    scales: Vec<Rect>,
    /// The road through the classes, along the foot.
    road: Rect,
    /// How large the score is written, and its class.
    score: f32,
    class: f32,
}

impl Plan {
    /// A plate `width` across, no taller than `tall` where that leaves its parts what they need; `battles`: the run
    /// has the size of those to be told.
    fn of(width: f32, tall: f32, weight: f32, battles: bool) -> Plan {
        let edge = steel::half(weight).ceil();
        let road = (width * 0.064).clamp(46.0, 74.0).round();
        let beside = width >= BESIDE;
        // The scenes in a row; in two where one would be a stamp.
        let rows = if width >= 420.0 { 1 } else { 2 };
        let a_row = 8 / rows;
        let small = vec2(width / a_row as f32, (width / a_row as f32 * 9.0 / 16.0).round());
        let film = rows as f32 * small.y;
        // The picture: as high as the page has room for, in its own shape, as long as there is room beside it.
        let screen = if beside {
            let high = (tall - film - road).clamp(218.0, 640.0);
            let wide = (high * 16.0 / 9.0).min((width - 318.0) / 0.86).floor();
            let high = high.min((wide * 9.0 / 16.0).max(218.0)).round();
            Rect::from_min_size(pos2(width - wide, 0.0), vec2(wide, high))
        } else {
            Rect::from_min_size(Pos2::ZERO, vec2(width, (tall * 0.40).clamp(148.0, 236.0).round()))
        };
        let strip = if beside { 0.0 } else { STRIP };
        let told = Rect::from_min_max(pos2(edge, edge), pos2(if beside { screen.min.x + screen.width() * 0.14 } else { edge + width * 0.66 }, screen.max.y - edge));
        let pad = if beside { by(weight, 12.0, 18.0) } else { 10.0 };
        // The scales one under another below what is told; or beside each other under the picture.
        let across = width - 2.0 * (edge + pad) + 14.0;
        let count = if battles && (if beside { told.height() >= 270.0 } else { across / 4.0 >= 118.0 }) { 4 } else { 3 };
        let share = if count == 4 { 0.36 } else { 0.30 };
        let scales_high = if beside { (told.height() * share).clamp(28.0 * count as f32, 38.0 * count as f32).round() } else { STRIP };
        let scales = if beside {
            let each = scales_high / count as f32;
            (0..count).map(|k| Rect::from_min_size(pos2(told.min.x + pad, told.max.y - pad * 0.5 - scales_high + k as f32 * each), vec2(told.width() - pad - 6.0, each - 6.0))).collect::<Vec<_>>()
        } else {
            let each = across / count as f32;
            (0..count).map(|k| Rect::from_min_size(pos2(edge + pad + k as f32 * each, screen.max.y + 11.0), vec2(each - 14.0, STRIP - 22.0))).collect()
        };
        let film_top = screen.max.y + strip;
        let scenes = std::array::from_fn(|k| Rect::from_min_size(pos2((k % a_row) as f32 * small.x, film_top + (k / a_row) as f32 * small.y), small));
        // The medal under the line over it all.
        let over = 28.0;
        let under = if beside { scales_high + pad * 0.5 + 4.0 } else { 8.0 };
        let medal = (told.height() - over - under).clamp(70.0, 250.0).min(told.width() * 0.46).floor();
        let middle = told.min.y + over + (told.height() - over - under) / 2.0;
        let medal = Rect::from_min_size(pos2(told.min.x + pad - medal * 0.05, middle - medal / 2.0), Vec2::splat(medal));
        let road = Rect::from_min_size(pos2(edge, film_top + film), vec2(width - 2.0 * edge, road));
        Plan {
            size: vec2(width, road.max.y),
            weight, beside, screen, film: true, scenes, rows, told, medal, scales, road,
            score: (medal.width() * 0.42).clamp(38.0, 88.0),
            class: (medal.width() * 0.18).clamp(16.0, 36.0),
        }
    }

    /// Its steel, over its pictures: round it all, between its scenes, and over and under them. Its corner at `at`.
    fn steel(&self, ctx: &Context, at: Pos2) -> Shape {
        let rect = Rect::from_min_size(at, self.size);
        let out = rect.expand(steel::reach(self.weight));
        let place = |part: Rect| part.translate(at.to_vec2());
        let mut works = Works::new(ctx, self.weight);
        // (What is told and the picture beside it are one glass: shaded as one.)
        works.of(out).shade_inside(rect.with_max_y(at.y + self.screen.max.y), 13.0 * self.weight, 0.7);
        let mut levels = vec![at.y + self.road.min.y];
        if self.film {
            for scene in self.scenes { works.shade_inside(place(scene), 10.0 * self.weight, 0.7); }
            let film = self.scenes.iter().fold(Rect::NOTHING, |all, scene| all | *scene).translate(at.to_vec2());
            levels.push(film.min.y);
            if film.min.y > at.y + self.screen.max.y + 1.0 { levels.push(at.y + self.screen.max.y); }
            if self.rows == 2 { levels.push(film.center().y); }
            for k in 1..8 / self.rows { works.divider(at.x + self.scenes[k].min.x, film.min.y, film.max.y); }
        }
        for y in levels { works.divider_across(y, rect.min.x, rect.max.x); }
        works.frame(out);
        works.done()
    }
}

// ---- A run that arrives ----------------------------------------------------------------------

/// How far a run that arrives has come.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    /// How many of its scenes are lit, and how far what has come of it since the runs before is stamped on
    /// its plate (0 to 1).
    lit: f32,
    stamped: f32,
}

impl Moment {
    const OVER: Moment = Moment { lit: f32::INFINITY, stamped: 1.0 };
    /// How long the scenes are dark at first, how long after one another they light up, and how long the stamp
    /// takes with what follows it.
    const DARK: f32 = 0.22;
    const EACH: f32 = 0.09;
    const ENDS: f32 = 0.45;

    /// `at` seconds on, for a run of this many `scenes`.
    fn of(at: f32, scenes: usize) -> Moment {
        let lights = Moment::EACH * scenes as f32;
        if at >= Moment::DARK + lights + Moment::ENDS {
            return Moment::OVER;
        }
        Moment { lit: motion::clamp01((at - Moment::DARK) / lights.max(Moment::EACH)) * (scenes as f32 + 0.5), stamped: motion::clamp01((at - Moment::DARK - lights) / 0.16) }
    }
}

struct Arrival {
    /// Of the run whose report this is.
    of: PathBuf,
    /// When its page was there to be looked at, and when it began: once its pictures were.
    asked: f64,
    since: Option<f64>,
    /// Its stamp has been heard.
    landed: bool,
}

/// How long the medal takes to come round as the page opens, to turn over to another run's, and a picture to give
/// way to the next.
const SWING: f32 = 0.55;
const TURNS: f32 = 0.42;
const PASSES: f32 = 0.18;

/// What the plate keeps from one frame to the next.
#[derive(Default)]
pub(crate) struct Scoreboard {
    /// The scene looked at, the one before it, and since when.
    looks: Option<(usize, Option<usize>, f64)>,
    /// The run on it, by its report's file.
    of: Option<PathBuf>,
    /// The frame it was drawn in last, when it came into sight, and the side its medal came from then.
    drawn: u64,
    came: f64,
    side: f32,
    /// The class of the medal on it, and the one it turns over from to that, since when.
    class: usize,
    turns: Option<(usize, f64)>,
    /// How often it has come: another scene is looked at first each time.
    visits: usize,
    arrival: Option<Arrival>,
}

impl Scoreboard {
    /// The run whose report is `file` has just ended: it arrives, the next time it is shown.
    pub(crate) fn arrives(&mut self, file: PathBuf) {
        self.arrival = Some(Arrival { of: file, asked: f64::NAN, since: None, landed: false });
    }

    /// The scene that is looked at.
    pub(super) fn looked_at(&self) -> Option<usize> {
        self.looks.map(|(scene, ..)| scene)
    }

    /// Whether a run is arriving.
    #[cfg(test)]
    fn arriving(&self) -> bool {
        self.arrival.is_some()
    }

    /// How far the run on the plate has come, one of this many `scenes`; over at once where nothing `moves`, and with
    /// the player at the mouse or the keys.
    fn moment(&mut self, ctx: &Context, now: f64, run: &Run, scenes: usize, loading: bool, moves: bool) -> Moment {
        let Some(arrival) = self.arrival.as_mut().filter(|arrival| arrival.of == run.file) else {
            self.arrival = None;
            return Moment::OVER;
        };
        let hurried = ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. })));
        if !moves || (hurried && !arrival.asked.is_nan()) {
            self.arrival = None;
            return Moment::OVER;
        }
        ctx.request_repaint();
        if arrival.asked.is_nan() {
            arrival.asked = now;
        }
        // (Not before there is something to see: but not for long.)
        const PATIENCE: f64 = 1.2;
        if arrival.since.is_none() && (!loading || now - arrival.asked > PATIENCE) {
            arrival.since = Some(now);
        }
        let moment = Moment::of(arrival.since.map_or(0.0, |since| (now - since) as f32), scenes);
        if moment.stamped > 0.0 && !std::mem::replace(&mut arrival.landed, true) && run.best {
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Achievement);
        }
        if moment == Moment::OVER {
            self.arrival = None;
        }
        moment
    }

    /// Looks at `scene` from now on.
    fn look(&mut self, scene: usize, now: f64) {
        match &mut self.looks {
            Some((at, _, _)) if *at == scene => {}
            Some((at, before, since)) => (*at, *before, *since) = (scene, Some(*at), now),
            None => self.looks = Some((scene, None, f64::NEG_INFINITY)),
        }
    }

    /// The plate across the room there is, no taller than `tall` where it can be. `settled`: as it stands once
    /// everything has come (a capture's).
    pub(super) fn show(&mut self, ui: &mut Ui, foundry: &mut Foundry, tells: &Tells, seen: &Seen, tall: f32, settled: bool) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        // (Its fittings stand out over it and under it.)
        let weight = screen::weight(&ctx);
        let out = steel::reach(weight).ceil();
        let battle = match tells { Tells::Run(run) => run.report.battle(TARGET_FPS), _ => None };
        let plan = Plan::of(ui.available_width(), tall - 2.0 * out, weight, battle.is_some());
        let (whole, plate) = ui.allocate_exact_size(plan.size + vec2(0.0, 2.0 * out), Sense::hover());
        let rect = whole.shrink2(vec2(0.0, out));
        let place = |part: Rect| part.translate(rect.min.to_vec2());
        let moves = !settled && !motion::still(&ctx) && !motion::reduced(&ctx);
        let run = match tells {
            Tells::Run(run) => Some(run),
            _ => None,
        };
        // (It was not there the frame before: it comes, its medal from the other side than the last time.)
        let frame = ctx.cumulative_frame_nr();
        if self.drawn + 1 < frame || self.drawn == 0 {
            (self.came, self.looks, self.turns) = (now, None, None);
            self.side = if self.side < 0.0 { 1.0 } else { -1.0 };
            self.visits += 1;
        }
        self.drawn = frame;
        if self.of.as_deref() != run.map(|run| run.file) {
            // (Another run in its place: its medal is on the other side of that one's.)
            self.turns = (self.of.is_some() && run.is_some() && now > self.came).then_some((self.class, now));
            (self.of, self.looks) = (run.map(|run| run.file.to_path_buf()), None);
        }

        // Which scenes there is something of to be seen, and the one looked at until another is.
        let part = |k: usize| run.and_then(|run| part_at(run.report, k));
        let there: Vec<usize> = match tells {
            Tells::Run(_) => (0..8).filter(|&k| part(k).is_some()).collect(),
            // (Those the run has come by; before the first the first there will be.)
            Tells::UnderWay { from, .. } => match (0..8).filter(|&k| taken_at(seen.taken, k).is_some()).collect::<Vec<_>>() {
                none if none.is_empty() => vec![*from],
                come => come,
            },
            Tells::Nothing { .. } => (0..8).collect(),
        };
        if self.looks.is_none() && !there.is_empty() {
            let first = if settled { 0 } else { self.visits + run.map_or(0, |run| run.report.when as usize) };
            self.look(there[first % there.len()], now);
        }

        // How far it has come.
        let scores = run.map(|run| run.report.scores());
        let reached = scores.map(|scores| along(scores.overall as f32));
        let class = reached.map_or(0, |reached| reached as usize);
        let moment = run.map_or(Moment::OVER, |run| self.moment(&ctx, now, run, there.len(), seen.taken.loading(), moves));
        let arriving = moment != Moment::OVER;
        if let Tells::UnderWay { .. } = tells && let Some(&last) = there.last() {
            // (The last one the run has put down, unless another is being looked at.)
            if !ui.rect_contains_pointer(rect) {
                self.look(last, now);
            }
        }
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let painter = ui.painter().clone();
        let mut asked = None;

        // The pictures.
        let mut glass = Works::new(&ctx, weight);
        glass.of(rect.expand(out)).glass(rect, PANEL);
        painter.add(glass.done());
        let screen = place(plan.screen);
        if self.screen(ui, plate.id, screen, run, seen, &plan) {
            let picture = self.looks.and_then(|(k, ..)| part(k)).and_then(|part| part.picture.as_deref());
            asked = run.zip(picture).map(|(run, name)| Asked::Picture(ta_config::benchmark::pictures_dir(run.file).join(name)));
        }
        let mut marks = [None; 8];
        for (k, mark) in marks.iter_mut().enumerate() {
            // (As the run arrives they light up one after another.)
            let at = there.iter().position(|&there| there == k);
            let lit = if arriving { at.map_or(0.0, |at| motion::clamp01((moment.lit - at as f32) * 2.0)) } else { 1.0 };
            let (response, on) = self.scene(ui, plate.id, place(plan.scenes[k]), k, part(k), tells, seen, lit, weight);
            *mark = Some((response.id, on));
            if response.hovered() && ctx.input(|i| i.pointer.is_moving()) || response.gained_focus() || response.clicked() {
                self.look(k, now);
            }
        }

        // The steel, and on it which of the scenes is looked at, and which has the keys.
        painter.add(plan.steel(&ctx, rect.min));
        ta_ui::seasonal::frame_on(&painter, Rect::from_min_size(rect.min, plan.size), plan.weight, Default::default());
        for (k, mark) in marks.into_iter().enumerate() {
            let Some((id, on)) = mark else { continue };
            let bay = place(plan.scenes[k]).shrink(steel::rib_half(weight));
            if on > 0.01 { painter.rect_stroke(bay, CornerRadius::ZERO, Stroke::new(2.0, LIVE.gamma_multiply(on)), StrokeKind::Inside); }
            if let Some(response) = ctx.read_response(id) { widgets::focus_ring(ui, &response, bay); }
        }

        // What is told.
        let medal = place(plan.medal);
        let stance = foundry::gleams(ui, plate.id.with("stance"), ui.rect_contains_pointer(medal));
        let come = if moves { motion::progress(now, self.came, SWING) } else { 1.0 };
        if come < 1.0 {
            ctx.request_repaint();
        }
        let told = place(plan.told);
        let mut large = None;
        match (tells, scores, reached) {
            (Tells::Run(run), Some(scores), Some(_)) => {
                let mut label = vec![CLASSES[class].name().to_string(), grouped(u64::from(scores.overall)), format!("{} {}", t("GRAPHICS CARD"), grouped(u64::from(scores.gpu))), format!("{} {}", t("PROCESSOR"), grouped(u64::from(scores.cpu))), format!("{} {}", t("MEMORY"), grouped(u64::from(scores.ram)))];
                if battle.is_some() { label.push(format!("{} {}", t("SMOOTH BATTLES"), battle_words(battle))); }
                plate.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label.join(", ")));
                let glide = |name: &str, to: u32| motion::glide(&ctx, plate.id.with(name), to as f32, if moves { 0.35 } else { 0.0 });
                let overall = glide("overall", scores.overall);
                let spin = self.side * (1.0 - motion::out_back(come, 1.1));
                let (mut of, mut turned) = (class, 0.0);
                if let Some((was, since)) = self.turns.filter(|_| moves) {
                    let over = motion::progress(now, since, TURNS);
                    if over < 1.0 {
                        ctx.request_repaint();
                        let over = motion::smooth(over);
                        (of, turned) = if over < 0.5 { (was, over) } else { (class, over - 1.0) };
                    }
                }
                self.class = class;
                let stance = Stance { right: stance.right + spin + self.side * std::f32::consts::PI * turned, ..stance };
                self.medal(ui, foundry, medal, of, stance);
                large = Some((of, stance));
                words(ui, plate.id, told, medal, run, overall, class, moment, &plan);
                let sweep = motion::out_cubic(come);
                let parts = [("gpu", n("GRAPHICS CARD"), scores.gpu, GPU), ("cpu", n("PROCESSOR"), scores.cpu, CPU), ("ram", n("MEMORY"), scores.ram, RAM)];
                for ((name, title, score, colour), at) in parts.into_iter().zip(&plan.scales) {
                    let shown = glide(name, score);
                    let share = dialled(shown) * sweep;
                    let mut lines = lines_of(run.report, name);
                    lines.push(t("The reference computer scores 10,000").to_string());
                    scale(ui, plate.id.with(name), place(*at), &Scale { name: t(title), figure: grouped(shown.round().max(0.0) as u64), lights: Lights::Score(share, colour), lines });
                }
                if let (Some(at), Some(smooth)) = (plan.scales.get(3), battle) {
                    let played = run.report.battle(LEAST_FPS);
                    let mut lines = battle_lines(run.report);
                    lines.push(tf("The reference computer: {n} units", &[("n", &grouped(u64::from(REFERENCE_BATTLE)))]));
                    scale(ui, plate.id.with("battle"), place(*at), &Scale { name: t("SMOOTH BATTLES"), figure: battle_words(Some(smooth)), lights: Lights::Battles(battle_share(battle) * sweep, battle_share(played) * sweep), lines });
                }
            }
            (Tells::UnderWay { what, how, stops, .. }, ..) => asked = under_way(ui, told, what, how, *stops, &plan).or(asked),
            (Tells::Nothing { what, why }, ..) => asked = nothing_yet(ui, told, what, *why, &plan).or(asked),
            _ => {}
        }
        let on_road = reached.map(|reached| along(motion::glide(&ctx, plate.id.with("road"), score_at(reached), if moves { 0.35 } else { 0.0 })));
        let score = scores.map(|scores| scores.overall);
        road(ui, foundry, plate.id, place(plan.road), on_road, reached.map(|_| class), large, score);
        asked
    }

    /// The scene looked at, on `screen`, with what the run made of it. Whether its picture was asked for.
    fn screen(&self, ui: &mut Ui, id: Id, screen: Rect, run: Option<&Run>, seen: &Seen, plan: &Plan) -> bool {
        let Some((k, before, since)) = self.looks else { return false };
        let (ctx, painter) = (ui.ctx().clone(), ui.painter().with_clip_rect(ui.clip_rect().intersect(screen)));
        let clear = Rect::from_min_max(pos2(if plan.beside { screen.min.x + screen.width() * 0.16 } else { screen.min.x + screen.width() * 0.66 }, screen.min.y), screen.max);
        let part = run.and_then(|run| part_at(run.report, k));
        let opens = part.is_some_and(|part| part.picture.is_some()) && taken_at(seen.taken, k).is_some();
        let response = ui.interact(clear, id.with("screen"), if opens { Sense::click() } else { Sense::hover() });
        // The one before it goes as it comes.
        let passes = if motion::reduced(&ctx) || motion::still(&ctx) { 1.0 } else { motion::progress(ctx.input(|i| i.time), since, PASSES) };
        if passes < 1.0 {
            ctx.request_repaint();
        }
        let hot = ctx.animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), if motion::reduced(&ctx) { 0.0 } else { 0.25 });
        for (scene, share) in [(before.filter(|_| passes < 1.0), 1.0), (Some(k), motion::smooth(passes))] {
            let Some(scene) = scene else { continue };
            if let Some((picture, light)) = picture_of(&ctx, seen, scene, part_of(run, scene)) {
                let uv = deck::window(picture.size_vec2(), screen, 1.0, Vec2::ZERO);
                painter.image(picture.id(), screen, uv, Color32::from_gray((255.0 * light) as u8).gamma_multiply(share));
            }
        }
        let info = &SCENES[k];
        let large = screen.width() >= 640.0;
        let mut right = screen.max.x - 14.0;
        let foot = screen.max.y - 11.0;
        // (With little room beside its figures, its name stands over them.)
        let over = !plan.beside && clear.width() < 230.0;
        let high = if large { 52.0 } else { 42.0 };
        let mut lid = foot;
        // Darker where its own words stand; and out of the dark on the side of what is told.
        painter.add(posters::foot_shade(screen, foot - high));
        if over {
            painter.add(metal::vgrad(Rect::from_min_max(pos2(screen.min.x, foot - 104.0), pos2(screen.max.x, foot - high)), Color32::TRANSPARENT, Color32::from_black_alpha(70)));
        }
        painter.add(metal::vgrad(Rect::from_min_max(screen.min, pos2(screen.max.x, screen.min.y + 26.0)), Color32::from_black_alpha(90), Color32::TRANSPARENT));
        if plan.beside {
            let shade = Rect::from_min_max(screen.min, pos2(screen.min.x + screen.width() * 0.34, screen.max.y));
            painter.add(fade(shade, PANEL));
        } else {
            painter.add(deck::shaded(screen, screen.min.x + screen.width() * 0.62, 218));
        }
        match part {
            Some(part) => {
                let (figure, unit, low, slow) = figures_of(run, part);
                let unit = painter.layout_no_wrap(unit.to_string(), strong(11.0), Color32::PLACEHOLDER);
                let figure = widgets::galley(ui, RichText::new(figure).font(display(if large { 40.0 } else { 31.0 })));
                let low = painter.layout_no_wrap(low, strong(12.5), Color32::PLACEHOLDER);
                let (top, base) = metal::cap_band(&figure);
                let low_at = foot - low.size().y;
                metal::outlined(&painter, pos2(right - low.size().x, low_at), low.clone(), if slow { RED } else { TEXT });
                let y = low_at - 2.0 - (base - top);
                metal::outlined(&painter, pos2(right - unit.size().x, y + base - top - metal::cap_band(&unit).1), unit.clone(), CREAM_BRIGHT);
                let x = right - unit.size().x - 5.0 - figure.size().x;
                metal::embossed(&painter, pos2(x, y - top), figure, TEXT_BRIGHT);
                right = x.min(right - low.size().x) - 14.0;
                lid = y - 5.0;
            }
            None if run.is_some() => {
                let words = painter.layout_no_wrap(t("A full run plays it").to_string(), body(13.0), Color32::PLACEHOLDER);
                metal::outlined(&painter, pos2(right - words.size().x, foot - words.size().y), words.clone(), STEEL);
                right -= words.size().x + 14.0;
                lid = foot - words.size().y - 3.0;
            }
            None => {}
        }
        let (right, foot) = if over { (screen.max.x - 14.0, lid) } else { (right, foot) };
        // Its world and its moment: from the left where it is in the clear, else by its figures.
        let left = if plan.beside { clear.min.x } else { clear.min.x.max(right - 190.0) };
        let title = widgets::fitted_galley(ui, |size| RichText::new(info.title).font(strong(size)), if large { 21.0 } else { 16.5 }, right - left, 0.66);
        let moment = widgets::fitted_galley(ui, |size| RichText::new(t(scene_moment(k, run))).font(body(size)), if large { 15.0 } else { 13.0 }, right - left, 0.8);
        let y = foot - moment.size().y;
        let x = |wide: f32| if plan.beside { left } else { right - wide };
        metal::outlined(&painter, pos2(x(moment.size().x), y), moment.clone(), TEXT);
        metal::outlined(&painter, pos2(x(title.size().x), y - title.size().y), title.clone(), CREAM.lerp_to_gamma(TEXT_BRIGHT, hot));
        if opens {
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}, {}: {}", info.title, t(scene_moment(k, run)), t("Open the picture"))));
            widgets::reveal_focus(ui, &response);
            widgets::focus_ring(ui, &response, clear.shrink(steel::half(plan.weight) + 4.0));
        }
        let response = if opens { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
        let clicked = opens && response.clicked();
        response.hover_tip_ui(|ui| tip(ui, k, run, part, opens));
        if clicked {
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Tab);
        }
        clicked
    }

    /// The scene `k` small, in its bay among them all, `lit` so far as the run arrives. How far it is marked as the one
    /// looked at.
    #[allow(clippy::too_many_arguments)]
    fn scene(&self, ui: &mut Ui, id: Id, rect: Rect, k: usize, part: Option<&Part>, tells: &Tells, seen: &Seen, lit: f32, weight: f32) -> (Response, f32) {
        let run = if let Tells::Run(run) = tells { Some(run) } else { None };
        let response = ui.interact(rect, id.with(("scene", k)), Sense::click());
        let looked = self.looks.is_some_and(|(at, ..)| at == k);
        response.widget_info(|| {
            let name = format!("{}, {}", SCENES[k].title, t(scene_moment(k, run)));
            let said = match (part, run) {
                (Some(part), _) => { let (figure, unit, low, _) = figures_of(run, part); format!("{name}: {figure} {unit}, {low}") }
                (None, Some(_)) => format!("{name}: {}", t("A full run plays it")),
                (None, None) => name,
            };
            WidgetInfo::selected(WidgetType::SelectableLabel, true, looked, said)
        });
        widgets::reveal_focus(ui, &response);
        let ctx = ui.ctx();
        let painter = ui.painter();
        let hot = ctx.animate_bool_with_time(response.id.with("hot"), looked || response.hovered() || response.has_focus(), if motion::reduced(ctx) { 0.0 } else { 0.14 });
        if let Some((picture, light)) = picture_of(ctx, seen, k, part.map(|_| ())) {
            let light = light * egui::lerp(0.74..=1.0, hot) * egui::lerp(0.12..=1.0, lit);
            painter.image(picture.id(), rect, deck::window(picture.size_vec2(), rect, 1.0, Vec2::ZERO), Color32::from_gray((255.0 * light) as u8));
        }
        let inside = rect.shrink(steel::rib_half(weight) + 1.0);
        if let Some(part) = part {
            // (A shade in the corner of its figure, and a glow there as it lights up.)
            let (figure, _, _, slow) = figures_of(run, part);
            let figure = painter.layout_no_wrap(figure, strong(if rect.width() >= 120.0 { 15.0 } else { 12.5 }), Color32::PLACEHOLDER);
            let foot = Rect::from_min_max(pos2(inside.min.x, inside.max.y - figure.size().y - 5.0), inside.max);
            painter.add(metal::vgrad(foot, Color32::TRANSPARENT, Color32::from_black_alpha((190.0 * lit) as u8)));
            metal::outlined(painter, pos2(inside.max.x - figure.size().x - 5.0, inside.max.y - figure.size().y - 2.0), figure, (if slow { WARN } else { TEXT_BRIGHT }).gamma_multiply(lit));
        }
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
        }
        (response.on_hover_cursor(egui::CursorIcon::PointingHand), if looked { 1.0 } else { hot * 0.6 } * lit)
    }

    /// The medal of the class.
    #[allow(clippy::too_many_arguments)]
    fn medal(&self, ui: &Ui, foundry: &mut Foundry, rect: Rect, class: usize, stance: Stance) {
        let colour = tier_color(CLASSES[class]);
        widgets::soft_glow(ui.painter(), rect.center(), 0.0, rect.width() * 0.62, colour.gamma_multiply(0.13));
        foundry.paint(ui, ui.painter(), rect, Piece::Class(class), stance, 1.0, 1.0);
    }
}

/// A scene's moment, as the benchmark of the run had it.
fn scene_moment(k: usize, run: Option<&Run>) -> &'static str {
    scene_at(k, run.map_or(ta_config::benchmark::CONTENT, |run| run.report.content)).subtitle
}

/// What a run made of a scene in large and small: its frames a second and its slowest ones', and whether those are too
/// slow; of the war that grows the largest battle that is smooth (the rate of all its sizes together says nothing).
fn figures_of(run: Option<&Run>, part: &Part) -> (String, &'static str, String, bool) {
    match run.and_then(|run| run.report.battle(TARGET_FPS)).filter(|_| part.id == "war") {
        Some(battle) => (battle_words(Some(battle)), t("UNITS"), tf("at {fps} frames a second", &[("fps", &format!("{TARGET_FPS:.0}"))]), matches!(battle, Battle::Under(_))),
        None => (format!("{:.0}", part.stats.fps), t("FPS"), tf("1% low {low}", &[("low", &format!("{:.0}", part.stats.low1))]), part.stats.low1 < TARGET_FPS * 0.9),
    }
}

/// How large the battles are that a run's computer keeps up with, in lines.
pub(super) fn battle_lines(report: &Report) -> Vec<String> {
    [TARGET_FPS, LEAST_FPS].into_iter().filter_map(|fps| Some(tf("{units} units at {fps} frames a second", &[("units", &battle_words(Some(report.battle(fps)?))), ("fps", &format!("{fps:.0}"))]))).collect()
}

/// What a run made of the scene in the place `k`, as its benchmark had it.
pub(super) fn part_at(report: &Report, k: usize) -> Option<&Part> {
    report.part(scene_at(k, report.content).id)
}

/// The picture a run took of the scene in the place `k`, whichever benchmark's it was.
pub(super) fn taken_at(taken: &Pictures, k: usize) -> Option<(&TextureHandle, f64)> {
    taken.picture(SCENES[k].id).or_else(|| taken.picture(scene_at(k, 2).id))
}

fn part_of(run: Option<&Run>, k: usize) -> Option<()> {
    run.and_then(|run| part_at(run.report, k)).map(|_| ())
}

/// The picture of the scene `k` and how light it is: the run's own; else the world it is staged on, darker
/// where the run has it (`played`) but no picture of it, and darker still where it was not played.
fn picture_of<'a>(ctx: &Context, seen: &'a Seen, k: usize, played: Option<()>) -> Option<(&'a TextureHandle, f32)> {
    if let Some((picture, since)) = taken_at(seen.taken, k) {
        return Some((picture, posters::come(ctx, since)));
    }
    let (picture, come) = seen.worlds[k].as_ref()?;
    Some((picture, come * if played.is_some() { 0.62 } else { 0.40 }))
}

/// `rect` out of the dark: `colour` at its left, softly nothing at its right.
fn fade(rect: Rect, colour: Color32) -> Shape {
    const STEPS: u32 = 10;
    let mut mesh = Mesh::default();
    for k in 0..=STEPS {
        let along = k as f32 / STEPS as f32;
        let colour = colour.gamma_multiply(1.0 - motion::smooth(along));
        for y in [rect.min.y, rect.max.y] {
            mesh.colored_vertex(pos2(rect.min.x + rect.width() * along, y), colour);
        }
    }
    for k in 0..STEPS {
        mesh.add_triangle(2 * k, 2 * k + 1, 2 * k + 2);
        mesh.add_triangle(2 * k + 1, 2 * k + 3, 2 * k + 2);
    }
    Shape::mesh(mesh)
}

/// What there is to know of a scene, for its tooltip.
fn tip(ui: &mut Ui, k: usize, run: Option<&Run>, part: Option<&Part>, opens: bool) {
    let info = &SCENES[k];
    ui.label(RichText::new(format!("{} · {}", info.title, t(scene_moment(k, run)))).font(strong(13.0)).color(TEXT_BRIGHT));
    ui.label(RichText::new(info.features.map(t).join(" · ")).color(CREAM_BRIGHT));
    let war = run.map(|run| run.report).filter(|report| !report.war.is_empty() && part.is_some_and(|part| part.id == "war"));
    if let Some(report) = war {
        for size in report.war.iter().filter(|size| size.stats.frames > 0) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.add_sized(vec2(48.0, 16.0), egui::Label::new(RichText::new(grouped(u64::from(size.units))).font(strong(13.0)).color(TEXT_BRIGHT)));
                ui.label(RichText::new(tf("{fps} FPS · 1% low {low}", &[("fps", &format!("{:.0}", size.stats.fps)), ("low", &format!("{:.0}", size.stats.low1))])).color(TEXT));
            });
        }
        for line in battle_lines(report) {
            ui.label(RichText::new(line).color(CREAM_BRIGHT));
        }
    } else if let Some(part) = part {
        stats_told(ui, &part.stats);
    } else if run.is_some() {
        ui.label(RichText::new(t("A quick run plays the storm's first seconds and the war that grows: a full run plays all eight scenes.")).color(STEEL));
    }
    if opens {
        ui.label(RichText::new(t("Open the picture")).color(STEEL));
    }
}

/// What was measured, in lines for a tooltip.
pub(super) fn stats_told(ui: &mut Ui, s: &Stats) {
    ui.label(RichText::new(tf("{fps} frames a second · 1% low {low1} · 0.1% low {low01}", &[("fps", &format!("{:.0}", s.fps)), ("low1", &format!("{:.0}", s.low1)), ("low01", &format!("{:.0}", s.low01))])).color(TEXT));
    ui.label(RichText::new(tf("Processor {cpu} ms · graphics card {gpu} ms a frame", &[("cpu", &format!("{:.1}", s.cpu_ms)), ("gpu", &format!("{:.1}", s.gpu_ms))])).color(TEXT));
    ui.label(RichText::new(tf("Simulation {ms} ms a tick · {units} units at most", &[("ms", &format!("{:.2}", s.tick_ms)), ("units", &grouped(u64::from(s.units)))])).color(STEEL));
    if s.hitches > 0 {
        ui.label(RichText::new(tf("{n} stutters", &[("n", &s.hitches)])).color(WARN));
    }
}

/// The run in a line, its class, its score, and what has come of it since the run before.
#[allow(clippy::too_many_arguments)]
fn words(ui: &Ui, id: Id, told: Rect, medal: Rect, run: &Run, overall: f32, class: usize, moment: Moment, plan: &Plan) {
    let (painter, report) = (ui.painter(), run.report);
    let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(report.when);
    let kind = if report.mode == Mode::Quick { t("QUICK RUN") } else { t("FULL RUN") };
    let left = plan.scales[0].min.x + told.min.x - plan.told.min.x;
    // (As much of it as there is room for: the version where it is another.)
    let version = (report.version != env!("CARGO_PKG_VERSION")).then(|| format!("V{}", report.version));
    let facts = [Some(kind.to_string()), Some(ta_ui::i18n::upper(&crate::battles::age(when))), Some(format!("{} × {}", report.width, report.height)), version].into_iter().flatten().collect::<Vec<_>>();
    let line = |facts: &[String]| widgets::galley(ui, RichText::new(facts.join("  ·  ")).font(strong(11.0)).color(Color32::PLACEHOLDER));
    let mut shown = facts.len();
    while shown > 1 && line(&facts[..shown]).size().x > told.max.x - left {
        shown -= 1;
    }
    metal::outlined(painter, pos2(left, told.min.y + 11.0), line(&facts[..shown]), STEEL);

    let x = medal.max.x + medal.width() * if plan.beside { 0.02 } else { -0.02 };
    let room = told.max.x - x - if plan.beside { 4.0 } else { 0.0 };
    let tier = CLASSES[class];
    // (Its size by what it comes to: it does not change on the way there.)
    let whole = grouped(u64::from(report.scores().overall));
    let size = {
        let full = widgets::galley(ui, RichText::new(&whole).font(display(plan.score))).size().x;
        (plan.score * (room / full).min(1.0)).floor()
    };
    let score = widgets::galley(ui, RichText::new(grouped(overall.round().max(0.0) as u64)).font(display(size)));
    let name = widgets::fitted_galley(ui, |size| RichText::new(tier.name()).font(display(size)), plan.class, room, 0.6);
    let since = since(ui, run, room);
    let ((name_top, name_foot), (score_top, score_foot)) = (metal::cap_band(&name), metal::cap_band(&score));
    let (gap, under) = (plan.score * 0.20, plan.score * 0.20);
    let tall = name_foot - name_top + gap + score_foot - score_top + since.as_ref().map_or(0.0, |since| under + since.0.size().y.max(BADGE));
    let mut y = medal.center().y - tall / 2.0;
    metal::embossed(painter, pos2(x, y - name_top), name.clone(), tier_color(tier));
    y += name_foot - name_top + gap;
    metal::embossed(painter, pos2(x, y - score_top), score.clone(), TEXT_BRIGHT);
    let score_at = Rect::from_min_size(pos2(x, y), vec2(score.size().x, score_foot - score_top));
    ui.interact(score_at.expand(4.0), id.with("score"), Sense::hover()).hover_tip(t("The reference computer scores 10,000"));
    y += score_foot - score_top + under;
    if let Some((change, colour, note, best, tip)) = since {
        let mut at = pos2(x, y);
        let high = change.size().y.max(BADGE);
        let shown = moment.stamped;
        painter.galley_with_override_text_color(pos2(at.x, at.y + (high - change.size().y) / 2.0), change.clone(), colour.gamma_multiply(shown));
        at.x += change.size().x + 8.0;
        if best {
            // The best yet: a plate, stamped on.
            let words = widgets::galley(ui, RichText::new(t("BEST YET")).font(strong(10.5)).color(Color32::PLACEHOLDER));
            let plate = Rect::from_min_size(pos2(at.x, at.y + (high - BADGE) / 2.0), vec2(words.size().x + 14.0, BADGE));
            if shown > 0.0 {
                let mut shapes = Shape::Vec(vec![
                    metal::slab(ui.ctx(), plate, metal::Slab::Plate, 0.0, false),
                    Shape::galley_with_override_text_color(plate.center() - words.size() / 2.0, words, CREAM_BRIGHT),
                ]);
                let scale = 1.0 + 0.7 * (1.0 - motion::in_cubic(shown));
                shapes.transform(TSTransform::new(plate.center().to_vec2() * (1.0 - scale), scale));
                painter.add(shapes);
            }
            at.x = plate.max.x + 8.0;
        }
        if let Some(note) = note.filter(|note| at.x + note.size().x <= told.max.x + 8.0) {
            painter.galley_with_override_text_color(pos2(at.x, at.y + (high - note.size().y) / 2.0), note, STEEL.gamma_multiply(shown));
        }
        ui.interact(Rect::from_min_size(pos2(x, y), vec2(told.max.x - x, high)), id.with("since"), Sense::hover()).hover_tip(tip);
    }
}

/// How high the plate is that says BEST YET.
const BADGE: f32 = 18.0;

type Since = (std::sync::Arc<egui::Galley>, Color32, Option<std::sync::Arc<egui::Galley>>, bool, String);

/// What has come of it since the run before like it, if there was one: by how much, since when, whether none
/// was better, and all of that in words.
fn since(ui: &Ui, run: &Run, room: f32) -> Option<Since> {
    let before = run.before?;
    let (score, was) = (run.report.scores().overall, before.scores().overall);
    let change = (score as f32 / was.max(1) as f32 - 1.0) * 100.0;
    let (text, colour) = if change.abs() < 1.0 {
        (t("much the same").to_string(), STEEL)
    } else if change > 0.0 {
        (format!("▲ {change:.0}%"), GREEN)
    } else {
        (format!("▼ {:.0}%", -change), WARN)
    };
    let when = crate::battles::age(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(before.when));
    let change = widgets::fitted_galley(ui, |size| RichText::new(&text).font(strong(size)), 15.0, room, 0.7);
    let note = widgets::galley(ui, RichText::new(ta_ui::i18n::upper(&tf("SINCE THE RUN {when}", &[("when", &when)]))).font(strong(10.0)).color(Color32::PLACEHOLDER));
    Some((change, colour, Some(note), run.best, format!("{} ({when})", tf("The run before scored {score}", &[("score", &grouped(u64::from(was)))]))))
}

/// What was measured of a part of the computer, in lines: its name first.
pub(super) fn lines_of(report: &Report, part: &str) -> Vec<String> {
    let (s, r) = (&report.system, &report.reference);
    let ms = |ms: f32| format!("{ms:.2}");
    match part {
        "gpu" => {
            let drawn = ((report.width as f32 * report.reference_scale).round(), (report.height as f32 * report.reference_scale).round());
            vec![
                if s.vram_mb > 0 { format!("{} · {}", super::benchmark::known(&s.gpu), super::benchmark::gb(s.vram_mb)) } else { super::benchmark::known(&s.gpu) },
                if report.gpu_timed {
                    tf("{ms} ms a frame at High, {width} × {height} drawn", &[("ms", &ms(r.gpu_ms)), ("width", &drawn.0), ("height", &drawn.1)])
                } else {
                    tf("{ms} ms a frame at High (not timed by the card)", &[("ms", &ms(r.frame_ms))])
                },
                tf("{fps} frames a second in the scenes", &[("fps", &format!("{:.0}", report.overall().fps))]),
            ]
        }
        "cpu" => {
            // (The tick its score is worked out from; of a run before the war grew, its largest battle's.)
            let at = ta_config::benchmark::COMPARED_AT;
            let (tick_ms, units) = report.tick_at(at).map_or_else(|| { let big = report.largest(); (big.tick_ms, big.units) }, |ms| (ms, at as u32));
            let name = super::benchmark::known(&ta_ui::benchmark::short_cpu(&s.cpu));
            vec![
                if s.threads > 0 { tf("{cpu} · {threads} threads", &[("cpu", &name), ("threads", &s.threads)]) } else { name },
                tf("{ms} ms a simulation tick for {units} units", &[("ms", &ms(tick_ms)), ("units", &grouped(u64::from(units)))]),
                tf("{ms} ms of other work a frame", &[("ms", &ms(r.prep_ms()))]),
            ]
        }
        _ => {
            let m = &report.memory;
            vec![
                if s.ram_mb > 0 { super::benchmark::gb(s.ram_mb) } else { super::benchmark::known("") },
                tf("Copies at {gbs} GB/s", &[("gbs", &format!("{:.1}", m.bandwidth_gbs))]),
                tf("Reads at random in {ns} ns", &[("ns", &format!("{:.0}", m.latency_ns))]),
            ]
        }
    }
}

// ---- The scales ------------------------------------------------------------------------------

/// The lights of a scale: of a score, so much of them in its part's colour; or of the battles that are smooth, and that
/// can be played.
enum Lights {
    Score(f32, Color32),
    Battles(f32, f32),
}

struct Scale<'a> {
    name: &'a str,
    figure: String,
    lights: Lights,
    /// What there is to know of it: the first line the one that counts, the last what it compares with.
    lines: Vec<String>,
}

/// A part of what a run came to, in `cell`: its name and its figure over a row of lights.
fn scale(ui: &Ui, id: Id, cell: Rect, of: &Scale) {
    let painter = ui.painter();
    let (large, name) = (cell.height() >= 30.0, of.name);
    let figure = painter.layout_no_wrap(of.figure.clone(), strong(if large { 17.0 } else { 15.0 }), Color32::PLACEHOLDER);
    let caption = widgets::fitted_galley(ui, |size| RichText::new(name).font(label(size)), if large { 12.2 } else { 11.0 }, cell.width() - figure.size().x - 10.0, 0.66);
    let high = (cell.height() * 0.46).clamp(12.0, 16.0).round();
    let lights = Rect::from_min_max(pos2(cell.min.x, cell.max.y - high), cell.max);
    let foot = lights.min.y - 4.0;
    metal::outlined(painter, screen::standing_on(&figure, cell.max.x - figure.size().x, foot), figure, TEXT_BRIGHT);
    metal::outlined(painter, screen::standing_on(&caption, cell.min.x, foot), caption, STEEL);
    let colour = match of.lights {
        Lights::Score(share, colour) => { gauge(painter, lights, share, colour); colour }
        Lights::Battles(smooth, played) => { battle_gauge(painter, lights, smooth, played); GREEN }
    };
    let response = ui.interact(cell.expand(2.0), id, Sense::hover());
    response.hover_tip_ui(|ui| {
        ui.label(RichText::new(name).font(strong(11.0)).color(colour));
        for (k, line) in of.lines.iter().enumerate() {
            let line = RichText::new(line);
            ui.label(if k == 0 { line.font(strong(13.5)).color(TEXT_BRIGHT) } else { line.color(if k + 1 == of.lines.len() { STEEL } else { TEXT }) });
        }
    });
}

// ---- The road --------------------------------------------------------------------------------

/// The classes along `rect`, each its medal: lights from one to the next, on as far as the score is `along` the road,
/// and the next one built as far; none of them begun with no score yet. The medal that is the `large` one too stands
/// as that does (one piece has one light).
#[allow(clippy::too_many_arguments)]
fn road(ui: &Ui, foundry: &mut Foundry, id: Id, rect: Rect, along: Option<f32>, class: Option<usize>, large: Option<(usize, Stance)>, score: Option<u32>) {
    let painter = ui.painter();
    let side = rect.height();
    let named = rect.width() >= 600.0;
    let name = |k: usize, room: f32| widgets::fitted_letters(ui, |size| RichText::new(CLASSES[k].name()).font(strong(size)), if rect.width() >= 1000.0 { 13.0 } else { 11.0 }, 0.8, room, 0.7);
    let last = if named { name(5, 200.0).size().x + 6.0 } else { 0.0 };
    let pad = 6.0;
    let pitch = (rect.width() - 2.0 * pad - side - last) / 5.0;
    let middle = |k: usize| pos2((rect.min.x + pad + side / 2.0 + k as f32 * pitch).round(), rect.center().y.round());
    // (The gold ones and the last are the wider.)
    let rim = |k: usize| side * if k < 3 { 0.43 } else { 0.51 };
    let mut works = Works::new(ui.ctx(), 1.0);
    works.of(rect);
    let reached = class.unwrap_or(0);
    for k in 0..6 {
        let at = middle(k);
        let known = class.is_some() && k <= reached;
        // The way on to the next.
        if k < 5 {
            // (Higher on a low road: what is still to go stands under it.)
            let y = if named { (at.y + egui::remap_clamp(side, 46.0..=74.0, 0.0..=6.0)).round() } else { at.y };
            let track = Rect::from_min_max(pos2(at.x + rim(k) + 4.0, y - 4.5), pos2(middle(k + 1).x - rim(k + 1) - 4.0, y + 4.5));
            works.fill(track, SLOT);
            let gone = along.map_or(0.0, |along| (along - k as f32).clamp(0.0, 1.0));
            works.lights(track.shrink(1.5), gone, Lamp::Green, if gone < 1.0 { 0.7 } else { 0.0 });
            if named {
                let words = name(k, track.width());
                let (_, foot) = metal::cap_band(&words);
                metal::outlined(painter, pos2(track.min.x, track.min.y - 5.0 - foot), words, if known { tier_color(CLASSES[k]).lerp_to_gamma(TEXT_BRIGHT, if k == reached { 0.25 } else { 0.0 }) } else { STEEL_DIM });
                if class == Some(k) && let Some(to) = score.and_then(|score| CLASSES[k].next_at().map(|at| at.saturating_sub(score))) {
                    let words = widgets::fitted_galley(ui, |size| RichText::new(tf("{n} to go", &[("n", &grouped(u64::from(to)))])).font(body(size)), 11.5, track.width(), 0.8);
                    metal::outlined(painter, pos2(track.min.x, track.max.y + 2.0), words, CREAM);
                }
            }
        } else if named {
            let words = name(k, last);
            let (top, foot) = metal::cap_band(&words);
            metal::outlined(painter, pos2(at.x + rim(k) + 4.0, at.y - (top + foot) / 2.0), words, if known { tier_color(CLASSES[k]) } else { STEEL_DIM });
        }
        // Its medal.
        let cell = Rect::from_center_size(at, Vec2::splat(side));
        let response = ui.interact(cell.shrink(side * 0.08), id.with(("class", k)), Sense::hover());
        let own = match large {
            Some((of, stance)) if of == k => stance,
            _ => foundry::gleams(ui, response.id.with("stance"), response.hovered()),
        };
        let poured = along.map_or(0.0, |along| cast(k, along));
        foundry.paint(ui, painter, cell, Piece::Class(k), own, poured, 1.0);
        response.hover_tip_ui(|ui| {
            ui.label(RichText::new(CLASSES[k].name()).font(strong(13.0)).color(tier_color(CLASSES[k]).lerp_to_gamma(TEXT_BRIGHT, 0.2)));
            let from = grouped(starts(k) as u64);
            let words = match CLASSES[k].next_at() {
                Some(to) => tf("A score from {from} to {to}", &[("from", &from), ("to", &grouped(u64::from(to)))]),
                None => tf("A score of {from} and more: the reference computer's class", &[("from", &from)]),
            };
            ui.label(RichText::new(words).color(STEEL));
        });
    }
    painter.add(works.done());
}

// ---- With no score yet -----------------------------------------------------------------------

/// A run under way, in `told`: what and how long, what it is, and STOP.
fn under_way(ui: &mut Ui, told: Rect, what: &str, how: &str, stops: bool, plan: &Plan) -> Option<Asked> {
    let ctx = ui.ctx().clone();
    let pulsing = !motion::still(&ctx) && !motion::reduced(&ctx);
    let on = if pulsing { (ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.3 + 0.7 } else { 1.0 };
    if pulsing {
        motion::next_frame(&ctx, std::time::Duration::from_millis(33));
    }
    ctx.request_repaint_after(std::time::Duration::from_secs(1));
    let mut asked = None;
    column(ui, told, plan, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (lamps, _) = ui.allocate_exact_size(vec2(19.0, 14.0), Sense::hover());
            let mut works = Works::new(ui.ctx(), 1.0);
            works.of(lamps).lamps(lamps, 3, 3.0 * on, Lamp::Green);
            ui.painter().add(works.done());
            ui.add(egui::Label::new(RichText::new(what).font(strong(12.5)).color(CREAM)).wrap());
        });
        widgets::fitted_title(ui, t("MEASURING"), if plan.beside { 34.0 } else { 26.0 }, TEXT_BRIGHT);
        ui.add(egui::Label::new(RichText::new(how).color(TEXT)).wrap());
        ui.add_space(space::S);
        // (It has come up where RUN was: nothing to press while the start is on show, nor for a key held down
        // since. The second click of a double click stopped the run at once.)
        let width = 150f32.max(ActionButton::secondary("STOP").width_in(ui));
        let stop = ui.add_enabled(stops, ActionButton::secondary("STOP").size(width, 38.0).answers(false)).hover_tip(t("Ends the run at once: the game closes, and no report is kept"));
        keeps_the_keys(&stop, true);
        if stop.clicked() {
            asked = Some(Asked::Stop);
        }
    });
    asked
}

/// Before the first run, in `told`: what it is, and the two ways to make one.
fn nothing_yet(ui: &mut Ui, told: Rect, what: &str, why: Option<&str>, plan: &Plan) -> Option<Asked> {
    let mut asked = None;
    column(ui, told, plan, |ui| {
        let title = widgets::wrapped_galley(ui, RichText::new(t("HOW FAST IS THIS COMPUTER?")).font(display(if plan.beside { 27.0 } else { 21.0 })), ui.available_width());
        metal::embossed_galley(ui, title, TEXT_BRIGHT);
        ui.add(egui::Label::new(RichText::new(what).color(TEXT)).wrap());
        ui.add_space(space::XS);
        let ways = [(n("FULL RUN"), FULL, Asked::Full), (n("QUICK RUN"), QUICK, Asked::Quick)];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
            for (k, (label, tip, way)) in ways.into_iter().enumerate() {
                let button = if k == 0 { ActionButton::primary(label) } else { ActionButton::secondary(label) };
                let width = button.width_in(ui).max(if k == 0 { 150.0 } else { 124.0 });
                let response = ui.add_enabled(why.is_none(), button.size(width, 40.0));
                let response = match why {
                    Some(why) => response.disabled_tip(why),
                    None => response.hover_tip(t(tip)),
                };
                keeps_the_keys(&response, false);
                if response.clicked() {
                    ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::BigButton);
                    asked = Some(way);
                }
            }
        });
        // (Why they cannot be pressed, in words: a greyed button takes no keys to say it.)
        if let Some(why) = why {
            ui.add(egui::Label::new(RichText::new(why).font(body(12.5)).color(WARN)).wrap());
        }
    });
    asked
}

/// The ways to run it and STOP take each other's place, wherever they stand: where the one had the keys, the
/// other has them (else the way began again at the top of the page).
pub(super) fn keeps_the_keys(button: &Response, stops: bool) {
    let place = |stops: bool| Id::new(("benchmark_run", stops));
    pad::takes_over(button, place(!stops));
    pad::gives_way(button, place(stops));
}

/// What the ways to run it do.
pub(super) const FULL: &str = n("Every scene and both tests: about five minutes; Esc in the game stops it");
pub(super) const QUICK: &str = n("The scores alone: about a minute and a half; Esc in the game stops it");

/// A column of words and buttons in the middle of `told`'s height, as high as it was the frame before.
fn column(ui: &mut Ui, told: Rect, plan: &Plan, add: impl FnOnce(&mut Ui)) {
    let id = ui.id().with("score_column");
    let pad = if plan.beside { 18.0 } else { 12.0 };
    let room = Rect::from_min_max(told.min + vec2(pad, 8.0), told.max - vec2(if plan.beside { 0.0 } else { 6.0 }, 6.0));
    let was: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let top = room.min.y + ((room.height() - was) / 2.0).max(0.0);
    let mut column = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(room.min.x, top), pos2(room.max.x, room.max.y.max(top + 1.0)))));
    column.spacing_mut().item_spacing.y = 6.0;
    add(&mut column);
    let high = column.min_rect().height();
    if (high - was).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, high));
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plate's parts keep clear of each other and inside its conduits at every size a page has for it, and
    /// its foot is in sight where there is any height to speak of.
    #[test]
    fn the_plate_fits_every_page() {
        let pages = [(1600.0, 1130.0, 1.0), (1344.0, 592.0, 1.0), (1156.0, 560.0, 1.0), (1100.0, 560.0, 1.0), (851.0, 412.0, 0.74), (684.0, 291.0, 0.62), (640.0, 400.0, 0.62), (560.0, 330.0, 0.62), (480.0, 200.0, 0.62), (400.0, 260.0, 0.62), (320.0, 260.0, 0.62)];
        for ((width, tall, weight), battles) in pages.into_iter().flat_map(|page| [(page, false), (page, true)]) {
            let plan = Plan::of(width, tall, weight, battles);
            assert_eq!(plan.scales.len(), if battles && (plan.beside && plan.told.height() >= 270.0 || !plan.beside && width >= 500.0) { 4 } else { 3 }, "{width}x{tall}");
            let whole = Rect::from_min_size(Pos2::ZERO, plan.size);
            let edge = steel::half(weight);
            let scenes = plan.scenes.iter().fold(Rect::NOTHING, |all, scene| all | *scene);
            for (what, part) in [("picture", plan.screen), ("scenes", scenes), ("road", plan.road)] {
                assert!(whole.expand(0.1).contains_rect(part), "{width}x{tall}: the {what} at {part:?} is out of {whole:?}");
            }
            for (what, part) in [("told", plan.told), ("medal", plan.medal.shrink(plan.medal.width() * 0.1))].into_iter().chain(plan.scales.iter().map(|scale| ("scale", *scale))) {
                assert!(whole.shrink(edge - 0.1).contains_rect(part), "{width}x{tall}: the {what} at {part:?} is under the steel of {whole:?}");
            }
            assert!(plan.screen.max.y <= scenes.min.y && scenes.max.y <= plan.road.min.y, "{width}x{tall}: {plan:?}");
            assert!((scenes.width() - width).abs() < 0.1 && plan.scenes.iter().all(|scene| scene.width() >= 40.0 && scene.height() >= 22.0), "{width}x{tall}: {plan:?}");
            for (k, scene) in plan.scenes.iter().enumerate() {
                assert!(plan.scenes[..k].iter().all(|other| !other.intersects(scene.shrink(0.1))), "{width}x{tall}: two scenes in one place");
            }
            // (The medal and the scales one under another, with room for the score beside the medal.)
            assert!(plan.scales.iter().all(|scale| scale.min.y >= plan.medal.max.y - plan.medal.width() * 0.1 && scale.width() >= 76.0 && scale.height() >= 21.0), "{width}x{tall}: {plan:?}");
            assert!(plan.scales.iter().all(|scale| scale.max.y <= scenes.min.y - edge), "{width}x{tall}: {plan:?}");
            assert!(plan.told.max.x - plan.medal.max.x >= 90.0, "{width}x{tall}: no room for the score");
            if plan.beside {
                assert!(plan.size.y <= tall.max(410.0) + 1.0, "{width}x{tall}: {} high", plan.size.y);
                assert!(plan.screen.width() >= 300.0 && plan.told.max.x <= plan.screen.min.x + plan.screen.width() * 0.15);
            }
        }
    }

    /// A run arrives from nothing to all of it, without ever going back, in good time.
    #[test]
    fn a_run_arrives_in_good_time() {
        for scenes in [2, 8] {
            let mut last = Moment::of(0.0, scenes);
            assert_eq!((last.lit, last.stamped), (0.0, 0.0));
            let (mut at, mut stamped) = (0.0, None);
            while last != Moment::OVER {
                at += 1.0 / 60.0;
                let next = Moment::of(at, scenes);
                assert!(next.lit >= last.lit && next.stamped >= last.stamped, "{at}: {last:?}, {next:?}");
                if next.stamped > 0.0 && stamped.is_none() {
                    assert!(next.lit >= scenes as f32, "its scenes are lit when it is stamped: {next:?}");
                    stamped = Some(at);
                }
                last = next;
            }
            assert!((0.7..1.6).contains(&at) && stamped.is_some_and(|stamped| stamped < at - 0.3), "{scenes}: {at} seconds, stamped at {stamped:?}");
        }
    }

    pub(super) fn report(when: u64) -> Report {
        let stats = ta_config::benchmark::Stats { frames: 100, fps: 90.0, low1: 60.0, gpu_ms: 6.0, tick_ms: 15.0, cpu_ms: 8.0, ..Default::default() };
        let war = ta_config::benchmark::WAR.map(|units| ta_config::benchmark::WarStep { units, stats: ta_config::benchmark::Stats { units, tick_ms: 7.5 * units as f32 / 10_000.0, frame_p90: 8.0 + units as f32 / 1_000.0, ..stats } });
        Report {
            when, format: ta_config::benchmark::FORMAT, content: ta_config::benchmark::CONTENT, scored_by: ta_config::benchmark::SCORED_BY, width: 1920, height: 1080, reference_scale: 1.0, tested_msaa: 4, gpu_timed: true, reference: stats, war: war.to_vec(),
            parts: SCENES.iter().map(|scene| Part { id: scene.id.into(), stats, ..Default::default() }).collect(),
            memory: ta_config::benchmark::Memory { peak_mb: 0, bandwidth_gbs: 39.0, latency_ns: 96.0 },
            ..Default::default()
        }
    }

    /// A run that arrives does so once; a click has it there at once, and with reduced motion it is there from the
    /// start.
    #[test]
    fn a_run_arrives_once() {
        let file = PathBuf::from("run.json");
        let report = report(5);
        let run = Run { report: &report, file: &file, before: None, best: false };
        let ctx = Context::default();
        let sees = |board: &mut Scoreboard, now: f64, events: Vec<egui::Event>, moves: bool| {
            let mut told = None;
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| told = Some(board.moment(ui.ctx(), now, &run, 8, false, moves))).drop_without_applying_deltas();
            told.expect("drawn")
        };
        let mut board = Scoreboard::default();
        assert_eq!(sees(&mut board, 1.0, vec![], true), Moment::OVER, "one that was there before is there");
        board.arrives(file.clone());
        let frames = (0..400).take_while(|&k| sees(&mut board, 1.0 + f64::from(k) / 60.0, vec![], true) != Moment::OVER).count();
        assert!((60..120).contains(&frames), "{frames} frames");
        assert!(!board.arriving(), "and only once");
        let click = || vec![egui::Event::PointerButton { pos: pos2(5.0, 5.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }];
        board.arrives(file.clone());
        assert_ne!(sees(&mut board, 20.0, vec![], true), Moment::OVER);
        assert_eq!(sees(&mut board, 20.1, click(), true), Moment::OVER);
        board.arrives(file.clone());
        assert_eq!(sees(&mut board, 30.0, vec![], false), Moment::OVER, "nothing moves");
        // (Another run was picked before it could.)
        board.arrives(PathBuf::from("another.json"));
        assert_eq!(sees(&mut board, 40.0, vec![], true), Moment::OVER);
        assert!(!board.arriving());
    }

    /// The worlds are the maps the scenes are named after, all of them the game's own.
    #[test]
    fn the_scenes_worlds_are_maps_of_ours() {
        for (scene, world) in SCENES.iter().zip(WORLDS) {
            assert_eq!(scene.title, world.to_uppercase());
            let maps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/reborn/maps");
            assert!(maps.join(format!("{world}.ota")).is_file(), "{world}");
        }
    }
}
