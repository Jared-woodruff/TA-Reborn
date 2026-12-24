//! The plate at the head of the Benchmark page: what this computer came to, over the scenes it was measured
//! on. Its class is a medal that turns to the pointer (`crate::foundry`), with the score beside it and the
//! three parts of that under them, each on an instrument; along the foot runs the road through the classes,
//! the medal of the next one a mould in which the metal stands as high as the score has come. The scenes are
//! the pictures the run took, the one looked at large on the plate, all eight in a row under it.
//!
//! A run that has just ended arrives, once: the score climbs, the needles with it, the metal runs from mould
//! to mould and the medal is struck anew for each class it passes, the scenes light up and go by; it is over
//! in three seconds, and a click or a key has it over at once. With reduced motion it is there from the start.

use std::path::{Path, PathBuf};

use egui::emath::TSTransform;
use egui::{Color32, Context, CornerRadius, Id, Mesh, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{Mode, Part, Report, TARGET_FPS, Tier};
use ta_ui::benchmark::SCENES;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion, pad};

mod share;

pub(crate) use share::Share;

use super::{deck, posters};
use crate::benchmarks::Pictures;
use crate::foundry::{self, Foundry, Piece, Stance};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// The pipes round the plate, as thick as those round the Play page's banner.
const PIPE: f32 = 4.0;
/// Narrower than this inside, what is told of the run stands on the picture and not beside it.
const BESIDE: f32 = 600.0;
/// The classes of computers, the least first.
pub(super) const CLASSES: [Tier; 6] = [Tier::Peewee, Tier::Hammer, Tier::Bulldog, Tier::Goliath, Tier::Commander, Tier::Krogoth];
/// The worlds the scenes are staged on, by their maps' names, in [`SCENES`]'s order.
pub(super) const WORLDS: [&str; 8] = ["Sapphire Reach", "Greenmantle", "Highland Rift", "Lagrange Station", "Redstone Mesas", "Reactor Grid", "Cinder Basin", "Midnight Square"];

/// A class's colour.
pub(super) fn tier_color(tier: Tier) -> Color32 {
    match tier {
        Tier::Peewee => STEEL_DIM,
        Tier::Hammer => STEEL,
        Tier::Bulldog => GREEN,
        Tier::Goliath => SKY,
        Tier::Commander => AMBER,
        Tier::Krogoth => RED,
    }
}

/// The parts of a score: the colours of the graphics card's, the processor's, the memory's.
pub(super) const GPU: Color32 = SKY;
pub(super) const CPU: Color32 = GREEN;
pub(super) const RAM: Color32 = CREAM;

// ---- The road through the classes ------------------------------------------------------------

/// The score a class starts at.
fn starts(class: usize) -> f32 {
    class.checked_sub(1).and_then(|before| CLASSES[before].next_at()).map_or(0.0, |at| at as f32)
}

/// The score it is left at; the last one leads on to three times the reference computer's.
fn ends(class: usize) -> f32 {
    CLASSES[class].next_at().map_or(30_000.0, |at| at as f32)
}

/// How far along the road `score` is: the classes passed, and the share of the next one's.
pub(super) fn along(score: f32) -> f32 {
    let class = Tier::of(score.max(0.0) as u32) as usize;
    class as f32 + ((score - starts(class)) / (ends(class) - starts(class))).clamp(0.0, 0.9999)
}

/// The score that far along the road.
fn score_at(along: f32) -> f32 {
    let class = (along.max(0.0) as usize).min(CLASSES.len() - 1);
    starts(class) + (ends(class) - starts(class)) * (along - class as f32).clamp(0.0, 1.0)
}

/// How much of the medal of `class` is cast with a score `along` the road: the one of the class reached and
/// those before it all of it, the next as far as its class has come.
fn cast(class: usize, along: f32) -> f32 {
    if class == 0 { 1.0 } else { (along - (class - 1) as f32).clamp(0.0, 1.0) }
}

/// How far round an instrument `score` is, on a scale from 500 to 30,000 that doubles in equal steps.
pub(super) fn dialled(score: f32) -> f32 {
    ((score.max(1.0) / 500.0).ln() / 60f32.ln()).clamp(0.0, 1.0)
}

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
    UnderWay { what: String, how: &'a str, stops: bool },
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

/// How large the plate is and where its parts stand, from its corner.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    size: Vec2,
    /// What is told stands beside the picture (else on it).
    beside: bool,
    /// The picture of the scene looked at; all of them.
    screen: Rect,
    scenes: [Rect; 8],
    /// What is told of the run, the medal in it, and its three instruments.
    told: Rect,
    medal: Rect,
    dials: [Rect; 3],
    /// The road through the classes, on the steel along the foot.
    road: Rect,
    /// How large the score is written, and its class.
    score: f32,
    class: f32,
}

impl Plan {
    /// A plate `width` across, no taller than `tall` where that leaves its parts what they need.
    fn of(width: f32, tall: f32) -> Plan {
        let inset = metal::pipe_inset(PIPE);
        let across = width - 2.0 * inset;
        let gap = if across >= 1000.0 { 8.0 } else { 6.0 };
        let road = (across * 0.068).clamp(46.0, 76.0).round();
        let beside = across >= BESIDE;
        // The scenes in a row; in two where one would be a stamp.
        let rows = if across >= 420.0 { 1 } else { 2 };
        let a_row = 8 / rows;
        let wide = ((across - gap * (a_row + 1) as f32) / a_row as f32).floor();
        let small = vec2(wide, (wide * 9.0 / 16.0).round());
        let film = rows as f32 * (small.y + gap) + gap;
        let foot = road + PIPE + 2.0;
        // The picture: as high as the page has room for, in its own shape, as long as there is room beside it.
        let (screen, instruments) = if beside {
            let high = (tall - 2.0 * inset - film - foot).clamp(218.0, 640.0);
            let wide = (high * 16.0 / 9.0).min((across - 318.0) / 0.86).floor();
            let high = high.min((wide * 9.0 / 16.0).max(218.0)).round();
            (Rect::from_min_size(pos2(inset + across - wide, inset), vec2(wide, high)), 0.0)
        } else {
            (Rect::from_min_size(pos2(inset, inset), vec2(across, (tall * 0.40).clamp(148.0, 236.0).round())), 84.0)
        };
        let told = Rect::from_min_max(pos2(inset, inset), pos2(if beside { screen.min.x + screen.width() * 0.14 } else { inset + across * 0.66 }, screen.max.y));
        let pad = if beside { 16.0 } else { 10.0 };
        // The instruments under what is told, or under the picture.
        let dials_high = if beside { (told.height() * 0.32).clamp(78.0, 136.0) } else { instruments };
        let dials_in = if beside {
            Rect::from_min_max(pos2(told.min.x + pad * 0.5, told.max.y - dials_high), pos2(told.max.x - pad * 0.5, told.max.y))
        } else {
            Rect::from_min_size(pos2(inset + 4.0, screen.max.y + 4.0), vec2(across - 8.0, dials_high - 4.0))
        };
        let each = dials_in.width() / 3.0;
        let dials = std::array::from_fn(|k| Rect::from_min_size(pos2(dials_in.min.x + k as f32 * each, dials_in.min.y), vec2(each, dials_in.height())));
        let film_top = screen.max.y + instruments + gap;
        let scenes = std::array::from_fn(|k| Rect::from_min_size(pos2(inset + gap + (k % a_row) as f32 * (small.x + gap), film_top + (k / a_row) as f32 * (small.y + gap)), small));
        // The medal under the line over it all.
        let over = 30.0;
        let under = if beside { dials_high + 2.0 } else { 8.0 };
        let medal = (told.height() - over - under).clamp(70.0, 250.0).min(told.width() * 0.46).floor();
        let middle = told.min.y + over + (told.height() - over - under) / 2.0;
        let medal = Rect::from_min_size(pos2(told.min.x + pad - medal * 0.05, middle - medal / 2.0), Vec2::splat(medal));
        let seam = film_top + film - gap;
        let road = Rect::from_min_size(pos2(inset, seam + PIPE + 2.0), vec2(across, road));
        Plan {
            size: vec2(width, road.max.y + inset),
            beside, screen, scenes, told, medal, dials, road,
            score: (medal.width() * 0.42).clamp(38.0, 88.0),
            class: (medal.width() * 0.18).clamp(16.0, 36.0),
        }
    }

    /// Where the seam over the steel along the foot is, from the plate's top.
    fn seam(&self) -> f32 {
        self.road.min.y - PIPE / 2.0 - 1.0
    }
}

// ---- A run that arrives ----------------------------------------------------------------------

/// How far a run that arrives has come.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    /// How much of the way up (0 to 1), how many of its scenes are lit, and how far what is said of it is
    /// stamped on its plate (0 to 1).
    climbed: f32,
    lit: f32,
    stamped: f32,
}

impl Moment {
    const OVER: Moment = Moment { climbed: 1.0, lit: f32::INFINITY, stamped: 1.0 };
    /// How long it is dark at first, and how long the stamp takes with what follows it.
    const DARK: f32 = 0.22;
    const ENDS: f32 = 0.55;

    /// `at` seconds on, for a run that comes to `along` the road with this many `scenes`.
    fn of(at: f32, along: f32, scenes: usize) -> Moment {
        // (The further up, the longer the way: each class is seen for a third of a second and more.)
        let climb = 0.9 + 0.32 * along;
        let up = motion::clamp01((at - Moment::DARK) / climb);
        if at >= Moment::DARK + climb + Moment::ENDS {
            return Moment::OVER;
        }
        Moment { climbed: motion::smooth(up), lit: up * scenes as f32 * 1.02, stamped: motion::clamp01((at - Moment::DARK - climb) / 0.16) }
    }
}

struct Arrival {
    /// Of the run whose report this is.
    of: PathBuf,
    /// When its page was there to be looked at, and when it began: once its pictures were.
    asked: f64,
    since: Option<f64>,
    /// The class passed last, and when.
    class: usize,
    struck: f64,
    /// It has been told of its end.
    landed: bool,
}

/// How long the medal takes to come round as the page opens, to be struck for another class, to turn over to
/// another run's, and a picture to give way to the next.
const SWING: f32 = 0.55;
const STRUCK: f32 = 0.24;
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
        self.arrival = Some(Arrival { of: file, asked: f64::NAN, since: None, class: 0, struck: f64::NEG_INFINITY, landed: false });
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

    /// How far the run on the plate has come, `along` the road at its end, and the class it is at with when
    /// that was reached; over at once where nothing `moves`, and with the player at the mouse or the keys.
    fn moment(&mut self, ctx: &Context, now: f64, run: &Run, along: f32, scenes: usize, loading: bool, moves: bool) -> (Moment, usize, f64) {
        let last = along as usize;
        let Some(arrival) = self.arrival.as_mut().filter(|arrival| arrival.of == run.file) else {
            self.arrival = None;
            return (Moment::OVER, last, f64::NEG_INFINITY);
        };
        let hurried = ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. })));
        if !moves || (hurried && !arrival.asked.is_nan()) {
            self.arrival = None;
            return (Moment::OVER, last, f64::NEG_INFINITY);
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
        let moment = Moment::of(arrival.since.map_or(0.0, |since| (now - since) as f32), along, scenes);
        let class = ((moment.climbed * along) as usize).min(last);
        if class > arrival.class {
            (arrival.class, arrival.struck) = (class, now);
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Tab);
        }
        if moment.stamped > 0.0 && !arrival.landed {
            (arrival.landed, arrival.struck) = (true, now);
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Achievement);
        }
        let struck = arrival.struck;
        if moment == Moment::OVER {
            self.arrival = None;
        }
        (moment, class, struck)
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
        let plan = Plan::of(ui.available_width(), tall);
        let (rect, plate) = ui.allocate_exact_size(plan.size, Sense::hover());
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
        let part = |k: usize| run.and_then(|run| run.report.part(SCENES[k].id));
        let there: Vec<usize> = match tells {
            Tells::Run(_) => (0..8).filter(|&k| part(k).is_some()).collect(),
            // (Those the run has come by; before the first the first there will be.)
            Tells::UnderWay { .. } => match (0..8).filter(|&k| seen.taken.picture(SCENES[k].id).is_some()).collect::<Vec<_>>() {
                none if none.is_empty() => vec![0],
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
        let (moment, class, struck) = match (run, reached) {
            (Some(run), Some(reached)) => self.moment(&ctx, now, run, reached, there.len(), seen.taken.loading(), moves),
            _ => (Moment::OVER, 0, f64::NEG_INFINITY),
        };
        let arriving = moment != Moment::OVER;
        if arriving && !there.is_empty() && !motion::reduced_flashes(&ctx) {
            self.look(there[(moment.lit as usize).min(there.len() - 1)], now);
        }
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
        painter.rect_filled(rect.shrink(metal::pipe_inset(PIPE) - 1.0), 0.0, INSET);
        let screen = place(plan.screen);
        if self.screen(ui, plate.id, screen, run, seen, &plan, arriving && moment.climbed <= 0.0) {
            let picture = self.looks.and_then(|(k, ..)| part(k)).and_then(|part| part.picture.as_deref());
            asked = run.zip(picture).map(|(run, name)| Asked::Picture(ta_config::benchmark::pictures_dir(run.file).join(name)));
        }
        for k in 0..8 {
            // (As the run arrives they light up one after another.)
            let at = there.iter().position(|&there| there == k);
            let lit = if arriving { at.map_or(0.0, |at| motion::clamp01((moment.lit - at as f32) * 2.0)) } else { 1.0 };
            let response = self.scene(ui, plate.id, place(plan.scenes[k]), k, part(k), tells, seen, lit);
            if response.hovered() && ctx.input(|i| i.pointer.is_moving()) || response.gained_focus() || response.clicked() {
                self.look(k, now);
            }
        }

        // The steel along the foot, and the pipes.
        let path = metal::pipe_frame_path(rect, PIPE);
        let seam = rect.min.y + plan.seam();
        painter.add(metal::plate(&ctx, Rect::from_min_max(pos2(path.min.x, seam), path.max), PANEL));
        painter.add(metal::pipe_frame(rect, PIPE));
        painter.add(metal::pipe_rule(path.x_range(), seam, PIPE, Some(reached.map_or(STEEL_DIM, |_| tier_color(CLASSES[class])).gamma_multiply(0.8))));

        // What is told.
        let medal = place(plan.medal);
        let stance = foundry::follows(ui, plate.id.with("stance"), medal, rect);
        let come = if moves { motion::progress(now, self.came, SWING) } else { 1.0 };
        if come < 1.0 {
            ctx.request_repaint();
        }
        let told = place(plan.told);
        let mut large = None;
        match (tells, scores, reached) {
            (Tells::Run(run), Some(scores), Some(reached)) => {
                let label = [CLASSES[class].name().to_string(), grouped(u64::from(scores.overall)), format!("{} {}", t("GRAPHICS CARD"), grouped(u64::from(scores.gpu))), format!("{} {}", t("PROCESSOR"), grouped(u64::from(scores.cpu))), format!("{} {}", t("MEMORY"), grouped(u64::from(scores.ram)))];
                plate.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label.join(", ")));
                let glide = |name: &str, to: u32| motion::glide(&ctx, plate.id.with(name), to as f32, if moves { 0.35 } else { 0.0 });
                let overall = glide("overall", scores.overall);
                let overall = if arriving { score_at(moment.climbed * reached) } else { overall };
                let spin = self.side * (1.0 - motion::out_back(come, 1.1)) - std::f32::consts::FRAC_PI_2 * (1.0 - motion::out_cubic(motion::progress(now, struck, STRUCK)));
                let spin = if arriving && moment.stamped > 0.0 { 0.0 } else if arriving { spin.min(0.0) } else { spin };
                let (mut of, mut turned) = (class, 0.0);
                if let Some((was, since)) = self.turns.filter(|_| moves && !arriving) {
                    let over = motion::progress(now, since, TURNS);
                    if over < 1.0 {
                        ctx.request_repaint();
                        let over = motion::smooth(over);
                        (of, turned) = if over < 0.5 { (was, over) } else { (class, over - 1.0) };
                    }
                }
                self.class = class;
                let stance = Stance { right: stance.right + spin + self.side * std::f32::consts::PI * turned, ..stance };
                if moment.climbed > 0.0 || !arriving {
                    self.medal(ui, foundry, medal, of, stance, now, struck);
                    large = Some((of, stance));
                }
                words(ui, plate.id, told, medal, run, overall, class, moment, &plan);
                let sweep = if arriving { moment.climbed } else { motion::out_cubic(come) };
                let parts = [("gpu", n("GRAPHICS CARD"), scores.gpu, GPU), ("cpu", n("PROCESSOR"), scores.cpu, CPU), ("ram", n("MEMORY"), scores.ram, RAM)];
                for ((name, title, score, colour), at) in parts.into_iter().zip(plan.dials) {
                    let shown = glide(name, score);
                    let (shown, share) = (if arriving { shown * moment.climbed } else { shown }, dialled(shown) * sweep);
                    instrument(ui, plate.id.with(name), place(at), t(title), shown, share, colour, &lines_of(run.report, name));
                }
            }
            (Tells::UnderWay { what, how, stops }, ..) => asked = under_way(ui, told, what, how, *stops, &plan).or(asked),
            (Tells::Nothing { what, why }, ..) => asked = nothing_yet(ui, told, what, *why, &plan).or(asked),
            _ => {}
        }
        let on_road = reached.map(|reached| if arriving { moment.climbed * reached } else { along(motion::glide(&ctx, plate.id.with("road"), score_at(reached), if moves { 0.35 } else { 0.0 })) });
        // (How far it is to the next class is told once it is there.)
        let score = scores.map(|scores| scores.overall).filter(|_| !arriving || moment.stamped > 0.0);
        road(ui, foundry, plate.id, place(plan.road), on_road, reached.map(|_| class), large, score);
        asked
    }

    /// The scene looked at, on `screen`, with what the run made of it; dark still where it is to be. Whether
    /// its picture was asked for.
    #[allow(clippy::too_many_arguments)]
    fn screen(&self, ui: &mut Ui, id: Id, screen: Rect, run: Option<&Run>, seen: &Seen, plan: &Plan, dark: bool) -> bool {
        let Some((k, before, since)) = self.looks.filter(|_| !dark) else { return false };
        let (ctx, painter) = (ui.ctx().clone(), ui.painter().with_clip_rect(ui.clip_rect().intersect(screen)));
        let clear = Rect::from_min_max(pos2(if plan.beside { screen.min.x + screen.width() * 0.16 } else { screen.min.x + screen.width() * 0.66 }, screen.min.y), screen.max);
        let part = run.and_then(|run| run.report.part(SCENES[k].id));
        let opens = part.is_some_and(|part| part.picture.is_some()) && seen.taken.picture(SCENES[k].id).is_some();
        let response = ui.interact(clear, id.with("screen"), if opens { Sense::click() } else { Sense::hover() });
        // The one before it goes as it comes.
        let passes = if motion::reduced(&ctx) || motion::still(&ctx) { 1.0 } else { motion::progress(ctx.input(|i| i.time), since, PASSES) };
        if passes < 1.0 {
            ctx.request_repaint();
        }
        let hot = ctx.animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), if motion::reduced(&ctx) { 0.0 } else { 0.25 });
        let lean = if motion::reduced(&ctx) { Vec2::ZERO } else { posters::leaning(ui, &response, screen, response.hovered()) };
        for (scene, share) in [(before.filter(|_| passes < 1.0), 1.0), (Some(k), motion::smooth(passes))] {
            let Some(scene) = scene else { continue };
            if let Some((picture, light)) = picture_of(&ctx, seen, scene, part_of(run, scene)) {
                let uv = deck::window(picture.size_vec2(), screen, 0.97 - 0.05 * motion::smooth(hot), lean);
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
            painter.add(fade(shade, INSET));
        } else {
            painter.add(deck::shaded(screen, screen.min.x + screen.width() * 0.62, 218));
        }
        match part {
            Some(part) => {
                let (fps, low) = (format!("{:.0}", part.stats.fps), tf("1% low {low}", &[("low", &format!("{:.0}", part.stats.low1))]));
                let unit = painter.layout_no_wrap(t("FPS").to_string(), strong(11.0), Color32::PLACEHOLDER);
                let figure = widgets::galley(ui, RichText::new(fps).font(display(if large { 40.0 } else { 31.0 })));
                let low = painter.layout_no_wrap(low, strong(12.5), Color32::PLACEHOLDER);
                let (top, base) = metal::cap_band(&figure);
                let low_at = foot - low.size().y;
                metal::outlined(&painter, pos2(right - low.size().x, low_at), low.clone(), if part.stats.low1 < TARGET_FPS * 0.9 { RED } else { TEXT });
                let y = low_at - 2.0 - (base - top);
                metal::outlined(&painter, pos2(right - unit.size().x, y + base - top - metal::cap_band(&unit).1), unit.clone(), AMBER_BRIGHT);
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
        let title = widgets::fitted_galley(ui, |size| RichText::new(info.title).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.2)), if large { 21.0 } else { 16.5 }, right - left, 0.66);
        let moment = widgets::fitted_galley(ui, |size| RichText::new(t(scene_moment(k, run))).font(body(size)), if large { 15.0 } else { 13.0 }, right - left, 0.8);
        let y = foot - moment.size().y;
        let x = |wide: f32| if plan.beside { left } else { right - wide };
        metal::outlined(&painter, pos2(x(moment.size().x), y), moment.clone(), TEXT);
        metal::outlined(&painter, pos2(x(title.size().x), y - title.size().y), title.clone(), CREAM.lerp_to_gamma(TEXT_BRIGHT, hot));
        if opens {
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{}, {}: {}", info.title, t(scene_moment(k, run)), t("Open the picture"))));
            widgets::reveal_focus(ui, &response);
            widgets::focus_ring(ui, &response, clear.shrink(5.0));
        }
        let response = if opens { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
        let clicked = opens && response.clicked();
        response.hover_tip_ui(|ui| tip(ui, k, run, part, opens));
        if clicked {
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Tab);
        }
        clicked
    }

    /// The scene `k` small, in the row of them all, `lit` so far as the run arrives.
    #[allow(clippy::too_many_arguments)]
    fn scene(&self, ui: &mut Ui, id: Id, rect: Rect, k: usize, part: Option<&Part>, tells: &Tells, seen: &Seen, lit: f32) -> Response {
        let run = if let Tells::Run(run) = tells { Some(run) } else { None };
        let response = ui.interact(rect, id.with(("scene", k)), Sense::click());
        let looked = self.looks.is_some_and(|(at, ..)| at == k);
        response.widget_info(|| {
            let name = format!("{}, {}", SCENES[k].title, t(scene_moment(k, run)));
            let said = match (part, run) {
                (Some(part), _) => format!("{name}: {}, {}", tf("{fps} FPS", &[("fps", &format!("{:.0}", part.stats.fps))]), tf("1% low {low}", &[("low", &format!("{:.0}", part.stats.low1))])),
                (None, Some(_)) => format!("{name}: {}", t("A full run plays it")),
                (None, None) => name,
            };
            WidgetInfo::selected(WidgetType::SelectableLabel, true, looked, said)
        });
        widgets::reveal_focus(ui, &response);
        let ctx = ui.ctx();
        let painter = ui.painter();
        let hot = ctx.animate_bool_with_time(response.id.with("hot"), looked || response.hovered() || response.has_focus(), if motion::reduced(ctx) { 0.0 } else { 0.14 });
        let inside = rect.shrink(2.0);
        painter.rect_filled(rect, CornerRadius::same(1), INSET);
        if let Some((picture, light)) = picture_of(ctx, seen, k, part.map(|_| ())) {
            let light = light * egui::lerp(0.74..=1.0, hot) * egui::lerp(0.12..=1.0, lit);
            painter.image(picture.id(), inside, deck::window(picture.size_vec2(), inside, 1.0 - 0.06 * hot, Vec2::ZERO), Color32::from_gray((255.0 * light) as u8));
        }
        if let Some(part) = part {
            // (A shade in the corner of its figure, and a glow there as it lights up.)
            let figure = painter.layout_no_wrap(format!("{:.0}", part.stats.fps), strong(if rect.width() >= 120.0 { 15.0 } else { 12.5 }), Color32::PLACEHOLDER);
            let foot = Rect::from_min_max(pos2(inside.min.x, inside.max.y - figure.size().y - 5.0), inside.max);
            painter.add(metal::vgrad(foot, Color32::TRANSPARENT, Color32::from_black_alpha((190.0 * lit) as u8)));
            metal::outlined(painter, pos2(inside.max.x - figure.size().x - 5.0, inside.max.y - figure.size().y - 2.0), figure, (if part.stats.low1 < TARGET_FPS * 0.9 { AMBER_BRIGHT } else { TEXT_BRIGHT }).gamma_multiply(lit));
        }
        painter.add(metal::bezel(inside, 2.0, false));
        let brass = if looked { 1.0 } else { hot * 0.6 } * lit;
        if brass > 0.01 {
            painter.rect_stroke(inside.expand(1.0), CornerRadius::same(1), Stroke::new(2.0, AMBER.gamma_multiply(brass)), StrokeKind::Middle);
        }
        widgets::focus_ring(ui, &response, rect);
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// The medal of the class, with the flash it is struck in.
    #[allow(clippy::too_many_arguments)]
    fn medal(&self, ui: &Ui, foundry: &mut Foundry, rect: Rect, class: usize, stance: Stance, now: f64, struck: f64) {
        let colour = tier_color(CLASSES[class]);
        widgets::soft_glow(ui.painter(), rect.center(), 0.0, rect.width() * 0.62, colour.gamma_multiply(0.13));
        let flash = 1.0 - motion::progress(now, struck, 0.45);
        if flash > 0.0 && struck.is_finite() && !motion::reduced_flashes(ui.ctx()) {
            widgets::soft_glow(ui.painter(), rect.center(), rect.width() * 0.2, rect.width() * (0.66 + 0.24 * (1.0 - flash)), colour.lerp_to_gamma(Color32::WHITE, 0.35).gamma_multiply(0.55 * flash * flash));
        }
        foundry.paint(ui, ui.painter(), rect, Piece::Class(class), stance, 1.0, 1.0);
    }
}

/// A scene's moment, as the benchmark of the run had it.
fn scene_moment(k: usize, run: Option<&Run>) -> &'static str {
    ta_ui::benchmark::scene(SCENES[k].id, run.is_some_and(|run| run.report.first())).map_or("", |scene| scene.subtitle)
}

fn part_of(run: Option<&Run>, k: usize) -> Option<()> {
    run.and_then(|run| run.report.part(SCENES[k].id)).map(|_| ())
}

/// The picture of the scene `k` and how light it is: the run's own; else the world it is staged on, darker
/// where the run has it (`played`) but no picture of it, and darker still where it was not played.
fn picture_of<'a>(ctx: &Context, seen: &'a Seen, k: usize, played: Option<()>) -> Option<(&'a TextureHandle, f32)> {
    if let Some((picture, since)) = seen.taken.picture(SCENES[k].id) {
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
    ui.label(RichText::new(info.features.map(t).join(" · ")).color(AMBER_BRIGHT));
    if let Some(part) = part {
        let s = part.stats;
        ui.label(RichText::new(tf("{fps} frames a second · 1% low {low1} · 0.1% low {low01}", &[("fps", &format!("{:.0}", s.fps)), ("low1", &format!("{:.0}", s.low1)), ("low01", &format!("{:.0}", s.low01))])).color(TEXT));
        ui.label(RichText::new(tf("Processor {cpu} ms · graphics card {gpu} ms a frame", &[("cpu", &format!("{:.1}", s.cpu_ms)), ("gpu", &format!("{:.1}", s.gpu_ms))])).color(TEXT));
        ui.label(RichText::new(tf("Simulation {ms} ms a tick · {units} units at most", &[("ms", &format!("{:.2}", s.tick_ms)), ("units", &grouped(u64::from(s.units)))])).color(STEEL));
        if s.hitches > 0 {
            ui.label(RichText::new(tf("{n} stutters", &[("n", &s.hitches)])).color(AMBER));
        }
    } else if run.is_some() {
        ui.label(RichText::new(t("A quick run plays the storm's first seconds and the twenty thousand: a full run plays all eight scenes.")).color(STEEL));
    }
    if opens {
        ui.label(RichText::new(t("Open the picture")).color(STEEL));
    }
}

/// The run in a line, its class, its score, and what has come of it since the run before.
#[allow(clippy::too_many_arguments)]
fn words(ui: &Ui, id: Id, told: Rect, medal: Rect, run: &Run, overall: f32, class: usize, moment: Moment, plan: &Plan) {
    let (painter, report) = (ui.painter(), run.report);
    let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(report.when);
    let kind = if report.mode == Mode::Quick { t("QUICK RUN") } else { t("FULL RUN") };
    let left = told.min.x + if plan.beside { 16.0 } else { 10.0 };
    // (As much of it as there is room for: the version where it is another.)
    let version = (report.version != env!("CARGO_PKG_VERSION")).then(|| format!("V{}", report.version));
    let facts = [Some(kind.to_string()), Some(ta_ui::i18n::upper(&crate::battles::age(when))), Some(format!("{} × {}", report.width, report.height)), version].into_iter().flatten().collect::<Vec<_>>();
    let line = |facts: &[String]| widgets::galley(ui, RichText::new(facts.join("  ·  ")).font(strong(11.0)).extra_letter_spacing(ta_ui::i18n::tracking(0.8)).color(Color32::PLACEHOLDER));
    let mut shown = facts.len();
    while shown > 1 && line(&facts[..shown]).size().x > told.max.x - left {
        shown -= 1;
    }
    metal::outlined(painter, pos2(left, told.min.y + 13.0), line(&facts[..shown]), STEEL);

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
    let name = widgets::fitted_galley(ui, |size| RichText::new(tier.name()).font(display(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.6)), plan.class, room, 0.6);
    let since = since(ui, run, room);
    let ((name_top, name_foot), (score_top, score_foot)) = (metal::cap_band(&name), metal::cap_band(&score));
    let (gap, under) = (plan.score * 0.20, plan.score * 0.20);
    let tall = name_foot - name_top + gap + score_foot - score_top + since.as_ref().map_or(0.0, |since| under + since.0.size().y.max(BADGE));
    let mut y = medal.center().y - tall / 2.0;
    if moment.climbed > 0.0 || moment == Moment::OVER {
        metal::embossed(painter, pos2(x, y - name_top), name.clone(), tier_color(tier));
    }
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
            // The best yet: a brass plate, stamped on.
            let words = widgets::galley(ui, RichText::new(t("BEST YET")).font(strong(10.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.0)).color(Color32::PLACEHOLDER));
            let plate = Rect::from_min_size(pos2(at.x, at.y + (high - BADGE) / 2.0), vec2(words.size().x + 14.0, BADGE));
            if shown > 0.0 {
                let mut shapes = Shape::Vec(vec![
                    metal::slab(ui.ctx(), plate, metal::Slab::Brass, 0.0, false),
                    Shape::galley_with_override_text_color(plate.center() - words.size() / 2.0, words, Color32::from_rgb(38, 26, 8)),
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
        (format!("▼ {:.0}%", -change), AMBER)
    };
    let when = crate::battles::age(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(before.when));
    let change = widgets::fitted_galley(ui, |size| RichText::new(&text).font(strong(size)), 15.0, room, 0.7);
    let note = widgets::galley(ui, RichText::new(ta_ui::i18n::upper(&tf("SINCE THE RUN {when}", &[("when", &when)]))).font(strong(10.0)).extra_letter_spacing(ta_ui::i18n::tracking(0.8)).color(Color32::PLACEHOLDER));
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
            let big = report.largest();
            let name = super::benchmark::known(&super::benchmark::short_cpu(&s.cpu));
            vec![
                if s.threads > 0 { tf("{cpu} · {threads} threads", &[("cpu", &name), ("threads", &s.threads)]) } else { name },
                tf("{ms} ms a simulation tick for {units} units", &[("ms", &ms(big.tick_ms)), ("units", &grouped(u64::from(big.units)))]),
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

// ---- The instruments -------------------------------------------------------------------------

/// Which way on an instrument's face `share` of its scale is (0 at the lower left, 1 at the lower right).
fn round(share: f32) -> Vec2 {
    let (sin, cos) = (150.0 + 240.0 * share).to_radians().sin_cos();
    vec2(cos, sin)
}

/// An instrument in `cell`, its needle at `share` of the scale, `score` in its window and `name` under it.
#[allow(clippy::too_many_arguments)]
fn instrument(ui: &Ui, id: Id, cell: Rect, name: &str, score: f32, share: f32, colour: Color32, lines: &[String]) {
    let painter = ui.painter();
    let label = widgets::fitted_galley(ui, |size| RichText::new(name).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.8)), if cell.height() >= 110.0 { 11.0 } else { 9.5 }, cell.width() - 6.0, 0.66);
    let radius = ((cell.height() - label.size().y - 3.0) / 2.0).min(cell.width() / 2.0 - 3.0).max(10.0).floor();
    let c = pos2(cell.center().x.round(), cell.min.y + radius);
    dial(painter, c, radius, share, colour);
    let window = painter.layout_no_wrap(grouped(score.round().max(0.0) as u64), strong((radius * 0.36).clamp(11.0, 22.0)), Color32::PLACEHOLDER);
    metal::outlined(painter, pos2(c.x - window.size().x / 2.0, c.y + radius * 0.30), window, TEXT_BRIGHT);
    painter.galley_with_override_text_color(pos2(c.x - label.size().x / 2.0, c.y + radius + 2.0), label, STEEL);
    let response = ui.interact(cell.shrink(2.0), id, Sense::hover());
    response.hover_tip_ui(|ui| {
        ui.label(RichText::new(name).font(strong(11.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.0)).color(colour));
        for (k, line) in lines.iter().enumerate() {
            ui.label(if k == 0 { RichText::new(line).font(strong(13.5)).color(TEXT_BRIGHT) } else { RichText::new(line).color(TEXT) });
        }
        ui.label(RichText::new(t("The reference computer scores 10,000")).color(STEEL));
    });
}

/// An instrument's face, its scale lit up to its needle at `share` of it.
pub(super) fn dial(painter: &Painter, c: Pos2, radius: f32, share: f32, colour: Color32) {
    let r = radius;
    // The case: steel, lighter over its upper half, on its shadow.
    painter.circle_filled(c + vec2(0.0, 1.5), r + 0.5, Color32::from_black_alpha(150));
    painter.circle_filled(c, r, Color32::from_rgb(104, 101, 93));
    painter.circle_stroke(c + vec2(0.0, 0.6), r - 1.0, Stroke::new(1.2, Color32::from_rgb(58, 56, 52)));
    painter.circle_stroke(c - vec2(0.0, 0.4), r - 0.6, Stroke::new(0.9, Color32::from_white_alpha(70)));
    let face = r - (r * 0.09).max(2.6);
    painter.circle_filled(c, face, Color32::from_rgb(15, 17, 16));
    painter.circle_stroke(c + vec2(0.0, 0.8), face - 0.6, Stroke::new(1.4, Color32::from_black_alpha(170)));
    // The scale: lit as far as the needle, its marks over it.
    let scale = face - (r * 0.12).max(3.0);
    let arc = |from: f32, to: f32| (0..=36).map(|k| c + round(from + (to - from) * k as f32 / 36.0) * scale).collect::<Vec<_>>();
    let line = (r * 0.075).max(2.0);
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(line, Color32::from_rgb(42, 43, 40))));
    if share > 0.002 {
        painter.add(Shape::line(arc(0.0, share), Stroke::new(line * 2.6, colour.gamma_multiply(0.16))));
        painter.add(Shape::line(arc(0.0, share), Stroke::new(line, colour)));
    }
    for (mark, main) in [(500.0, true), (1000.0, true), (2000.0, true), (3000.0, false), (5000.0, true), (7000.0, false), (10_000.0, true), (15_000.0, false), (20_000.0, true), (30_000.0, true)] {
        if !main && r < 40.0 {
            continue;
        }
        let way = round(dialled(mark));
        let long = if main { r * 0.13 } else { r * 0.075 };
        painter.line_segment([c + way * (scale - line * 0.8), c + way * (scale - line * 0.8 - long)], Stroke::new(if main { 1.1 } else { 0.8 }, Color32::from_white_alpha(if main { 120 } else { 70 })));
    }
    // The reference computer's mark: a brass wedge from the rim.
    let (way, tip) = (round(dialled(10_000.0)), scale + line * 0.4);
    let side = way.rot90() * (r * 0.075).max(2.0);
    painter.add(Shape::convex_polygon(vec![c + way * tip, c + way * (face + 1.5) + side, c + way * (face + 1.5) - side], AMBER_BRIGHT, Stroke::NONE));
    // The needle, over its shadow.
    let way = round(share);
    let side = way.rot90();
    let needle = |off: Vec2| {
        let (tail, end) = (c - way * r * 0.16 + off, c + way * (scale - line) + off);
        vec![tail + side * r * 0.045, end + side * 0.5, end - side * 0.5, tail - side * r * 0.045]
    };
    painter.add(Shape::convex_polygon(needle(vec2(1.0, 2.0)), Color32::from_black_alpha(130), Stroke::NONE));
    painter.add(Shape::convex_polygon(needle(Vec2::ZERO), Color32::from_rgb(240, 228, 200), Stroke::NONE));
    painter.add(metal::bolt(c, (r * 0.12).max(3.0)));
    // (The glass.)
    let glass: Vec<Pos2> = (0..=14).map(|k| {
        let (sin, cos) = (200.0 + 70.0 * k as f32 / 14.0f32).to_radians().sin_cos();
        c + vec2(cos, sin) * (face - 2.0)
    }).collect();
    painter.add(Shape::line(glass, Stroke::new(1.0, Color32::from_white_alpha(26))));
}

// ---- The road --------------------------------------------------------------------------------

/// The classes along `rect`, each its medal: brass laid from one to the next as far as the score is `along`
/// the road, and the metal of the next one as high in its mould; all of them moulds with no score yet. The
/// medal that is the `large` one too stands as that does (one piece has one light).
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
    // (The gold ones and the last have a laurel round them.)
    let rim = |k: usize| side * if k < 3 { 0.41 } else { 0.51 };
    let reached = class.unwrap_or(0);
    for k in 0..6 {
        let at = middle(k);
        let known = class.is_some() && k <= reached;
        // The way on to the next.
        if k < 5 {
            let y = if named { at.y + 7.0 } else { at.y };
            let track = Rect::from_min_max(pos2(at.x + rim(k) + 3.0, y - 3.5), pos2(middle(k + 1).x - rim(k + 1) - 3.0, y + 3.5));
            painter.add(metal::well(track, Color32::from_black_alpha(225)));
            let gone = along.map_or(0.0, |along| (along - k as f32).clamp(0.0, 1.0));
            let laid = Rect::from_min_max(track.min + vec2(2.0, 1.5), pos2(egui::lerp(track.min.x + 2.0..=track.max.x - 2.0, gone), track.max.y - 1.5));
            if gone > 0.0 && laid.width() > 0.5 {
                painter.add(metal::vgrad(laid, Color32::from_rgb(238, 200, 112), Color32::from_rgb(140, 100, 36)));
                painter.hline(laid.x_range(), laid.min.y + 0.5, Stroke::new(1.0, Color32::from_white_alpha(110)));
                if gone < 1.0 {
                    widgets::soft_glow(painter, pos2(laid.max.x, track.center().y), 1.0, 11.0, AMBER_BRIGHT.gamma_multiply(0.5));
                }
            }
            if named {
                let words = name(k, track.width());
                let (_, foot) = metal::cap_band(&words);
                metal::outlined(painter, pos2(track.min.x, track.min.y - 5.0 - foot), words, if known { tier_color(CLASSES[k]).lerp_to_gamma(TEXT_BRIGHT, if k == reached { 0.25 } else { 0.0 }) } else { STEEL_DIM });
                if class == Some(k) && let Some(to) = score.and_then(|score| CLASSES[k].next_at().map(|at| at.saturating_sub(score))) {
                    let words = widgets::fitted_galley(ui, |size| RichText::new(tf("{n} to go", &[("n", &grouped(u64::from(to)))])).font(body(size)), 11.5, track.width(), 0.8);
                    metal::outlined(painter, pos2(track.min.x, track.max.y + 1.0), words, CREAM);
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
            _ => foundry::follows(ui, response.id.with("stance"), cell, cell),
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
            let (lamp, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
            ui.painter().add(metal::lamp(lamp.center(), 4.0, AMBER, on));
            ui.add(egui::Label::new(RichText::new(what).font(strong(12.5)).color(AMBER).extra_letter_spacing(ta_ui::i18n::tracking(1.4))).wrap());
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
        let title = widgets::wrapped_galley(ui, RichText::new(t("HOW FAST IS THIS COMPUTER?")).font(display(if plan.beside { 27.0 } else { 21.0 })).extra_letter_spacing(ta_ui::i18n::tracking(1.0)), ui.available_width());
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
            ui.add(egui::Label::new(RichText::new(why).font(body(12.5)).color(AMBER)).wrap());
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

    /// The plate's parts keep clear of each other and inside its pipes at every size a page has for it, and
    /// its foot is in sight where there is any height to speak of.
    #[test]
    fn the_plate_fits_every_page() {
        for (width, tall) in [(1600.0, 1130.0), (1344.0, 592.0), (1100.0, 560.0), (851.0, 412.0), (684.0, 291.0), (640.0, 400.0), (560.0, 330.0), (480.0, 200.0), (400.0, 260.0), (320.0, 260.0)] {
            let plan = Plan::of(width, tall);
            let whole = Rect::from_min_size(Pos2::ZERO, plan.size).shrink(metal::pipe_inset(PIPE) - 0.6);
            let scenes = plan.scenes.iter().fold(Rect::NOTHING, |all, scene| all | *scene);
            for (what, part) in [("picture", plan.screen), ("scenes", scenes), ("told", plan.told), ("medal", plan.medal.shrink(plan.medal.width() * 0.1)), ("road", plan.road)].into_iter().chain(plan.dials.map(|dial| ("dial", dial))) {
                assert!(whole.contains_rect(part), "{width}x{tall}: the {what} at {part:?} is out of {whole:?}");
            }
            assert!(plan.screen.max.y <= scenes.min.y && scenes.max.y <= plan.road.min.y - PIPE, "{width}x{tall}: {plan:?}");
            assert!(plan.scenes.iter().all(|scene| scene.width() >= 40.0 && scene.height() >= 22.0), "{width}x{tall}: {plan:?}");
            for (k, scene) in plan.scenes.iter().enumerate() {
                assert!(plan.scenes[..k].iter().all(|other| !other.intersects(*scene)), "{width}x{tall}: two scenes in one place");
            }
            // (The medal and the instruments one under another, with room for the score beside the medal.)
            assert!(plan.dials.iter().all(|dial| dial.min.y >= plan.medal.max.y - plan.medal.width() * 0.1 && dial.width() >= 86.0), "{width}x{tall}: {plan:?}");
            assert!(plan.told.max.x - plan.medal.max.x >= 90.0, "{width}x{tall}: no room for the score");
            if plan.beside {
                assert!(plan.size.y <= tall.max(410.0) + 1.0, "{width}x{tall}: {} high", plan.size.y);
                assert!(plan.screen.width() >= 300.0 && plan.told.max.x <= plan.screen.min.x + plan.screen.width() * 0.15);
            }
        }
    }

    /// The road goes from class to class with the score and back again, each medal cast as its class begins.
    #[test]
    fn the_road_follows_the_score() {
        for score in [1.0, 700.0, 1_499.0, 1_500.0, 4_200.0, 7_499.0, 8_623.0, 9_999.0, 10_000.0, 13_623.0, 29_000.0] {
            let at = along(score);
            assert_eq!(at as usize, Tier::of(score as u32) as usize, "{score}");
            assert!((score_at(at) - score).abs() < 3.0, "{score}: {}", score_at(at));
        }
        assert!(along(99_999.0) < 6.0);
        let commander = along(8_750.0);
        assert_eq!((0..6).map(|class| cast(class, commander)).collect::<Vec<_>>(), [1.0, 1.0, 1.0, 1.0, 1.0, commander - 4.0]);
        assert!((cast(5, commander) - 0.5).abs() < 1e-3);
        assert_eq!((0..6).map(|class| cast(class, along(0.0))).collect::<Vec<_>>(), [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    /// A run arrives from nothing to all of it, without ever going back, in good time.
    #[test]
    fn a_run_arrives_in_good_time() {
        for (reached, scenes) in [(0.4, 2), (2.7, 8), (4.45, 8), (5.99, 8)] {
            let mut last = Moment::of(0.0, reached, scenes);
            assert_eq!((last.climbed, last.stamped), (0.0, 0.0));
            let mut seen = std::collections::BTreeSet::new();
            let mut at = 0.0;
            while last != Moment::OVER {
                at += 1.0 / 60.0;
                let next = Moment::of(at, reached, scenes);
                assert!(next.climbed >= last.climbed && next.lit >= last.lit && next.stamped >= last.stamped, "{at}: {last:?}, {next:?}");
                if next != Moment::OVER {
                    seen.insert((next.lit as usize).min(scenes - 1));
                }
                last = next;
            }
            assert!((1.2..3.7).contains(&at), "{reached}: {at} seconds");
            assert_eq!(seen.len(), scenes, "each of its scenes is seen");
        }
    }

    pub(super) fn report(when: u64) -> Report {
        let stats = ta_config::benchmark::Stats { frames: 100, fps: 90.0, low1: 60.0, gpu_ms: 6.0, tick_ms: 15.0, cpu_ms: 8.0, ..Default::default() };
        Report {
            when, format: 2, content: 2, width: 1920, height: 1080, reference_scale: 1.0, tested_msaa: 4, gpu_timed: true, reference: stats,
            parts: SCENES.iter().map(|scene| Part { id: scene.id.into(), stats, ..Default::default() }).collect(),
            memory: ta_config::benchmark::Memory { peak_mb: 0, bandwidth_gbs: 39.0, latency_ns: 96.0 },
            ..Default::default()
        }
    }

    /// A run that arrives climbs from class to class and lands, once; a click has it there at once, and with
    /// reduced motion it is there from the start.
    #[test]
    fn a_run_arrives_once() {
        let file = PathBuf::from("run.json");
        let report = report(5);
        let run = Run { report: &report, file: &file, before: None, best: false };
        let reached = along(report.scores().overall as f32);
        assert!(reached > 3.0, "{reached}");
        let ctx = Context::default();
        let sees = |board: &mut Scoreboard, now: f64, events: Vec<egui::Event>, moves: bool| {
            let mut told = None;
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| told = Some(board.moment(ui.ctx(), now, &run, reached, 8, false, moves))).drop_without_applying_deltas();
            told.expect("drawn")
        };
        let mut board = Scoreboard::default();
        assert_eq!(sees(&mut board, 1.0, vec![], true).0, Moment::OVER, "one that was there before is there");
        board.arrives(file.clone());
        let mut classes = vec![];
        for k in 0..400 {
            let (moment, class, _) = sees(&mut board, 1.0 + k as f64 / 60.0, vec![], true);
            if classes.last() != Some(&class) {
                classes.push(class);
            }
            if moment == Moment::OVER {
                break;
            }
        }
        assert_eq!(classes, (0..=reached as usize).collect::<Vec<_>>());
        assert!(!board.arriving(), "and only once");
        let click = || vec![egui::Event::PointerButton { pos: pos2(5.0, 5.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }];
        board.arrives(file.clone());
        assert_ne!(sees(&mut board, 20.0, vec![], true).0, Moment::OVER);
        assert_eq!(sees(&mut board, 20.1, click(), true), (Moment::OVER, reached as usize, f64::NEG_INFINITY));
        board.arrives(file.clone());
        assert_eq!(sees(&mut board, 30.0, vec![], false).0, Moment::OVER, "nothing moves");
        // (Another run was picked before it could.)
        board.arrives(PathBuf::from("another.json"));
        assert_eq!(sees(&mut board, 40.0, vec![], true).0, Moment::OVER);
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
