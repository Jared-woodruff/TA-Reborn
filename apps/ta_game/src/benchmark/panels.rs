//! What is shown over a benchmark's run while it plays. Along the foot of the window a rail with the run's parts in
//! lights, and how to stop it. A scene's name as it begins, on a conduit up from that. In the corner the instruments: the
//! frames a second and how long each took, the processor's, the graphics card's and the simulation's work, a lamp at the
//! one that sets the pace. Across from them a board for what is found, as it is found: the frames of each graphics level,
//! what each effect costs, what the growing war comes to at each of its sizes, the stress test's rounds; and for that war
//! a great figure of the units in battle, counting up as each army comes in.

use std::collections::VecDeque;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{Color32, Galley, Id, Mesh, Rect, RichText, Shape, Stroke, Ui, Vec2, pos2, vec2};
use ta_config::benchmark::{self as report, Effect, Frame, LEVELS, Mode, Pace, Stats, WAR, paces};
use ta_ui::benchmark::{CPU, GPU, RAM, SLOT, STEADY, SceneInfo, effect_label, level_name, paced};
use ta_ui::i18n::{grouped, n, t, tf, upper};
use ta_ui::motion::{clamp01, out_cubic, smooth};
use ta_ui::panel::PAGE_BEYOND;
use ta_ui::screen;
use ta_ui::steel::{self, Lamp, Piece, Way, Works};
use ta_ui::{metal, widgets as w};

use super::{Benchmark, GRAPH_SECONDS, ROUND, SCENES, Step, qa_shots, stress_for};
use crate::theme::*;

/// A scene's caption: when it comes in, how long it stays, and how long it takes to go.
pub(super) const CAPTION_IN: f32 = 0.4;
const CAPTION_FOR: f32 = 4.5;
const CAPTION_GOES: f32 = 0.6;
/// How long the figure of the units takes to count an army that comes in.
const MUSTERS: f32 = 0.9;

// ---- What the instruments say ----------------------------------------------------------------

/// What the instruments say: read a few times a second (a figure that changed with every frame could not be read), of
/// the last second's frames.
#[derive(Clone, Copy, Default)]
pub(super) struct Reading {
    at: f32,
    stats: Stats,
}

impl Reading {
    const EVERY: f32 = 0.2;
    const OVER: f32 = 1.0;

    /// Reads them again, if it is time to.
    pub fn keep(&mut self, recent: &VecDeque<(f32, Frame)>, now: f32) {
        if now - self.at < Self::EVERY && self.stats.frames > 0 {
            return;
        }
        let last: Vec<Frame> = recent.iter().rev().take_while(|(at, _)| now - at <= Self::OVER).map(|&(_, f)| f).collect();
        *self = Reading { at: now, stats: report::summarize(&last) };
    }

    pub fn fps(&self) -> f32 {
        self.stats.fps
    }
}

// ---- Where they stand ------------------------------------------------------------------------

/// Where they stand in the window, and how heavy their steel is.
#[derive(Clone, Copy, Debug)]
struct Plan {
    weight: f32,
    window: Rect,
    /// The rail.
    foot: Rect,
    /// The instruments, and the board's width and corner: as many rows as it has.
    gauges: Rect,
    board: Rect,
}

impl Plan {
    fn of(window: Rect) -> Plan {
        let weight = (window.width() / 1600.0).min(window.height() / 900.0).clamp(0.62, 1.0);
        let by = |small, large| screen::by(weight, small, large).round();
        let away = by(8.0, 20.0);
        let size = vec2(by(212.0, 300.0), by(180.0, 256.0));
        Plan {
            weight,
            window,
            foot: window.with_min_y(window.max.y - by(30.0, 44.0)),
            gauges: Rect::from_min_size(pos2(window.max.x - away - size.x, window.min.y + away), size),
            board: Rect::from_min_size(window.min + Vec2::splat(away), vec2(by(238.0, 336.0), 0.0)),
        }
    }

    fn by(&self, small: f32, large: f32) -> f32 {
        screen::by(self.weight, small, large)
    }

    /// The glass in a frame round `rect`.
    fn glass(&self, rect: Rect) -> Rect {
        steel::frame_path(rect, self.weight).shrink(steel::half(self.weight))
    }
}

/// How high the capitals of `words` are.
fn capitals(words: &Galley) -> f32 {
    let (top, foot) = metal::cap_band(words);
    foot - top
}

// ---- The board -------------------------------------------------------------------------------

/// What is found, as the board shows it.
struct Board {
    title: String,
    note: String,
    rows: Vec<Row>,
}

/// One thing found: its name, its figure once there is one, as lights that far along.
struct Row {
    name: String,
    figure: String,
    share: f32,
    light: Lamp,
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Found,
    Running,
    Waiting,
}

impl State {
    /// Of the row `k` with the row `now` running.
    fn of(k: usize, now: usize) -> State {
        match k.cmp(&now) {
            std::cmp::Ordering::Less => State::Found,
            std::cmp::Ordering::Equal => State::Running,
            std::cmp::Ordering::Greater => State::Waiting,
        }
    }
}

/// The frames a second of `frames` so far (none before there are enough to say).
fn so_far(frames: &[Frame]) -> Option<f32> {
    let took: f32 = frames.iter().map(|f| f.ms).sum();
    (frames.len() >= 3).then(|| frames.len() as f32 * 1000.0 / took.max(0.001))
}

/// The graphics card's time a frame of `frames` so far.
fn card_so_far(frames: &[Frame]) -> Option<f32> {
    let timed: Vec<f32> = frames.iter().filter_map(|f| f.gpu_ms).collect();
    (timed.len() >= 3).then(|| timed.iter().sum::<f32>() / timed.len() as f32)
}

impl Row {
    /// A rate of frames a second.
    fn rate(name: String, fps: Option<f32>, state: State) -> Row {
        let light = if fps.is_some_and(|fps| fps < report::TARGET_FPS) { Lamp::Amber } else { Lamp::Green };
        Row { name, figure: fps.map_or_else(String::new, |fps| format!("{fps:.0}")), share: fps.map_or(0.0, paced), light, state }
    }
}

impl Benchmark {
    /// What the part playing finds; nothing where it is a scene like the others.
    fn board(&self) -> Option<Board> {
        let running = |k: usize, now: usize, found: Option<f32>, frames: &[Frame]| if k == now { so_far(frames) } else { found };
        match self.steps.get(self.step)? {
            Step::Settings => {
                let mut rows: Vec<Row> = LEVELS.iter().enumerate().map(|(k, level)| Row::rate(upper(&level_name(*level)), running(k, self.pass, self.levels.get(k).map(|run| run.stats.fps), &self.pass_frames), State::of(k, self.pass))).collect();
                let last = LEVELS.len();
                rows.push(Row::rate(t("GRAPHICS CARD").to_string(), running(last, self.pass, None, &self.pass_frames), State::of(last, self.pass)));
                Some(Board { title: t("SETTINGS TEST").to_string(), note: t("FPS").to_string(), rows })
            }
            Step::Effects => {
                // (What each costs is how much sooner the card is done without it.)
                let whole = self.effects.first().map(|run| run.stats.gpu_ms);
                let rows = self
                    .effect_list
                    .iter()
                    .enumerate()
                    .map(|(k, &effect)| {
                        let card = if k == self.pass { card_so_far(&self.pass_frames) } else { self.effects.get(k).map(|run| run.stats.gpu_ms) };
                        let (figure, share) = match (effect, card, whole) {
                            (Effect::High, Some(card), _) => (tf("{ms} ms", &[("ms", &format!("{card:.1}"))]), 0.0),
                            (_, Some(card), Some(whole)) => (tf("{ms} ms", &[("ms", &format!("{:.2}", (whole - card).max(0.0)))]), ((whole - card) / whole.max(0.1) * 2.0).clamp(0.0, 1.0)),
                            _ => (String::new(), 0.0),
                        };
                        let name = if effect == Effect::High { t("High, everything on").to_string() } else { t(effect_label(effect)).to_string() };
                        Row { name, figure, share, light: Lamp::Own(GPU), state: State::of(k, self.pass) }
                    })
                    .collect();
                Some(Board { title: t("EFFECTS TEST").to_string(), note: t("A FRAME").to_string(), rows })
            }
            Step::Scene { scene, .. } if SCENES[*scene].id == "war" => {
                let now = self.war.size;
                let found = |k: usize| self.war.steps.iter().find(|step| step.units == WAR[k]).map(|step| step.stats.fps);
                let rows = (0..WAR.len()).map(|k| Row::rate(grouped(u64::from(WAR[k])), running(k, now, found(k), &self.war.frames), State::of(k, now))).collect();
                Some(Board { title: t("UNITS").to_string(), note: t("FPS").to_string(), rows })
            }
            _ => None,
        }
    }

    // ---- All of it

    /// The panels over the run, `seconds` into the scene playing (none on a frame whose picture is taken); `stop`: the
    /// key that stops it, by its name. Once it is over, what it came to.
    pub fn overlay(&mut self, ctx: &egui::Context, seconds: Option<f32>, stop: &str) {
        if let Some(ending) = &mut self.ending {
            return ending.draw(ctx);
        }
        if self.picture_asked && !qa_shots() {
            return;
        }
        let window = ctx.content_rect();
        let plan = Plan::of(window);
        egui::Area::new(Id::new("benchmark_panels")).order(egui::Order::Middle).fixed_pos(window.min).interactable(false).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.set_clip_rect(window);
            if let (Some(Step::Scene { scene, .. }), Some(seconds), false) = (self.steps.get(self.step), seconds, self.loading) {
                self.caption(ui, &plan, SCENES[*scene].info(), seconds);
                if SCENES[*scene].id == "war" {
                    self.muster(ui, &plan, seconds);
                }
            }
            self.rail(ui, &plan, seconds, stop);
            self.instruments(ui, &plan);
            if let Some(board) = self.board() {
                draw_board(ui, &plan, &board);
            } else if self.steps.get(self.step) == Some(&Step::Steady) {
                self.rounds(ui, &plan);
            }
        });
    }

    // ---- The rail

    /// The rail along the window's foot: which run it is, the part playing and which of how many that is; the parts, each
    /// as many lights as it is long, lit as far as the run has come; and how to stop it.
    fn rail(&self, ui: &Ui, plan: &Plan, seconds: Option<f32>, stop: &str) {
        let (ctx, painter, foot) = (ui.ctx(), ui.painter(), plan.foot);
        painter.add(metal::vgrad(Rect::from_min_max(pos2(foot.min.x, foot.min.y - plan.by(26.0, 44.0)), foot.right_top()), Color32::TRANSPARENT, Color32::from_black_alpha(130)));
        painter.add(steel::cool_wall(ctx, foot, BG));
        let line = foot.min.y;
        let middle = line + (foot.max.y - line) / 2.0 + steel::half(plan.weight) * 0.5;
        let pad = plan.by(12.0, 22.0);
        let step = self.step.min(self.steps.len() - 1);

        let mode = match self.mode {
            Mode::Full => t("BENCHMARK"),
            Mode::Quick => t("QUICK BENCHMARK"),
            Mode::Stress => t("STRESS TEST"),
        };
        let name = |words: &str, size: f32, most: f32| w::fitted_letters(ui, |size| RichText::new(words).font(strong(size)), size, 1.2, most, 0.7);
        let size = plan.by(11.0, 14.5);
        let room = foot.width();
        let mode = name(mode, size, room * 0.2);
        let part = name(ta_ui::benchmark::part_title(self.steps[step].id()), size, room * 0.2);
        let count = w::galley(ui, RichText::new(tf("{n} / {count}", &[("n", &(step + 1)), ("count", &self.steps.len())])).font(strong(size)));
        let stops = w::fitted_galley(ui, |size| RichText::new(tf("{key} stops it", &[("key", &stop)])).font(body(size)), plan.by(11.5, 14.5), room * 0.2, 0.7);

        // Which run it is, a lamp before it that is lit while it is measured.
        let mut works = Works::new(ctx, plan.weight);
        works.of(plan.window.expand(PAGE_BEYOND));
        let lamp = Rect::from_center_size(pos2(foot.min.x + pad + 3.5, middle), vec2(5.0, plan.by(10.0, 14.0)));
        works.one_lamp(lamp, if self.loading { 0.0 } else { 1.0 }, Lamp::Green);
        let mut left = lamp.max.x + plan.by(7.0, 11.0);
        for (words, colour, apart) in [(&mode, CREAM_BRIGHT, plan.by(12.0, 20.0)), (&count, STEEL, plan.by(6.0, 10.0)), (&part, TEXT, plan.by(14.0, 24.0))] {
            screen::lettered(ui, screen::level_with(words, left, middle), words.clone(), colour);
            left += words.size().x + apart;
        }
        let right = foot.max.x - pad - stops.size().x;
        screen::lettered(ui, screen::level_with(&stops, right, middle), stops, STEEL);

        // The parts in lights, a gap between each and the next.
        let high = plan.by(8.0, 11.0);
        let track = Rect::from_min_max(pos2(left, middle - high / 2.0), pos2(right - plan.by(14.0, 24.0), middle + high / 2.0));
        if track.width() > 60.0 {
            let (lengths, apart) = (self.lengths(), plan.by(5.0, 8.0));
            let total: f32 = lengths.iter().sum::<f32>().max(0.01);
            let whole = track.width() - apart * (lengths.len() - 1) as f32;
            let here = seconds.map_or(0.0, |seconds| self.part_progress(seconds));
            let mut from = track.min.x;
            for (k, length) in lengths.iter().enumerate() {
                let own = Rect::from_min_size(pos2(from, track.min.y), vec2(whole * length / total, high));
                works.fill(own.expand(1.5), SLOT);
                let share = if k < step { 1.0 } else if k == step { here } else { 0.0 };
                works.lights(own, share, Lamp::Green, if k == step { 0.8 } else { 0.0 });
                from = own.max.x + apart;
            }
        }
        works.conduit(pos2(plan.window.min.x - 8.0, line), pos2(plan.window.max.x + 8.0, line));
        let mut along = plan.window.min.x + plan.by(150.0, 230.0);
        while along < plan.window.max.x - 40.0 {
            works.put(Piece::SleeveH, pos2(along, line));
            along += plan.by(260.0, 400.0);
        }
        painter.add(works.done());
    }

    // ---- The scene's name, and the war's units

    /// How far the caption is there, `seconds` into a scene: in, held, out.
    fn captioned(seconds: f32) -> (f32, f32) {
        (out_cubic(clamp01((seconds - CAPTION_IN) / 0.55)), 1.0 - smooth(clamp01((seconds - CAPTION_IN - CAPTION_FOR) / CAPTION_GOES)))
    }

    /// A conduit up out of the rail, `come` of its `high` points there, and a shade behind what is written beside it. Where
    /// that begins, and where it stands.
    fn upright(ui: &Ui, plan: &Plan, high: f32, come: f32, shown: f32) -> (f32, f32) {
        let (x, foot) = (plan.window.min.x + plan.by(24.0, 50.0).round(), plan.foot.min.y);
        ui.painter().add(dusk(Rect::from_min_max(pos2(plan.window.min.x, foot - high * 1.9), pos2(plan.window.min.x + plan.window.width() * 0.52, foot)), 190.0 * come * shown));
        if come * shown > 0.0 {
            let mut works = Works::new(ui.ctx(), plan.weight);
            works.of(plan.window.expand(PAGE_BEYOND)).tint(Color32::WHITE.gamma_multiply(shown));
            let top = foot - high * come;
            works.conduit(pos2(x, foot), pos2(x, top));
            works.put(Piece::SleeveV, pos2(x, foot - 9.0 * plan.weight));
            works.ring(pos2(x, top), Way::Up);
            ui.painter().add(works.done());
        }
        (x + plan.by(16.0, 27.0), foot - plan.by(15.0, 25.0))
    }

    /// A scene's name as it begins: its world, its moment, and what it shows.
    fn caption(&self, ui: &mut Ui, plan: &Plan, scene: &SceneInfo, seconds: f32) {
        let (come, stays) = Self::captioned(seconds);
        if come <= 0.0 || stays <= 0.0 {
            return;
        }
        let most = plan.window.width() * 0.62;
        let title = w::fitted_letters(ui, |size| RichText::new(scene.title).font(display(size)), plan.by(40.0, 66.0), 1.0, most, 0.6);
        let moment = w::fitted_galley(ui, |size| RichText::new(t(scene.subtitle)).font(body(size)), plan.by(16.0, 22.0), most, 0.7);
        let features = scene.features.map(|words| w::galley(ui, RichText::new(upper(t(words))).font(strong(plan.by(10.5, 13.5))).extra_letter_spacing(ta_ui::i18n::tracking(1.0))));
        let (under, over) = (plan.by(12.0, 18.0), plan.by(10.0, 15.0));
        let high = capitals(&title) + capitals(&moment) + capitals(&features[0]) + under + over + plan.by(20.0, 34.0);
        let (x, foot) = Self::upright(ui, plan, high, come, stays);
        let mut own = ui.new_child(egui::UiBuilder::new().id_salt("the scene's name"));
        own.multiply_opacity(smooth(clamp01(come * 1.6 - 0.6)) * stays);
        let x = x + (1.0 - come) * plan.by(18.0, 30.0);
        // From the foot up: what it shows, a rivet between one and the next; its moment; its world in metal.
        let mut at = x;
        for (k, words) in features.iter().enumerate() {
            if k > 0 {
                own.painter().add(metal::rivet(pos2(at + plan.by(9.0, 14.0), foot - capitals(words) / 2.0), plan.by(1.9, 2.6)));
                at += plan.by(18.0, 28.0);
            }
            screen::lettered(&own, screen::standing_on(words, at, foot), words.clone(), CREAM);
            at += words.size().x;
        }
        let mut stands = foot - capitals(&features[0]) - under;
        screen::lettered(&own, screen::standing_on(&moment, x, stands), moment.clone(), TEXT);
        stands -= capitals(&moment) + over;
        metal::embossed(own.painter(), screen::standing_on(&title, x, stands), title, TEXT_BRIGHT);
    }

    /// How many units are in the war's battle `seconds` into it: counted up as an army comes in.
    fn mustered(&self, seconds: f32) -> u32 {
        let k = self.war.comes.iter().rposition(|&at| seconds >= at).unwrap_or(0).min(WAR.len() - 1);
        let before = k.checked_sub(1).map_or(0, |before| WAR[before]);
        let share = smooth(clamp01((seconds - self.war.comes.get(k).copied().unwrap_or(0.0)) / MUSTERS));
        before + ((WAR[k] - before) as f32 * share).round() as u32
    }

    /// The units in the growing war, large, once its name has gone.
    fn muster(&self, ui: &mut Ui, plan: &Plan, seconds: f32) {
        let from = CAPTION_IN + CAPTION_FOR + CAPTION_GOES * 0.6;
        let come = out_cubic(clamp01((seconds - from) / 0.5));
        if come <= 0.0 {
            return;
        }
        let figure = w::galley(ui, RichText::new(grouped(u64::from(self.mustered(seconds)))).font(display(plan.by(58.0, 96.0))));
        let words = w::fitted_letters(ui, |size| RichText::new(t("UNITS IN BATTLE")).font(strong(size)), plan.by(13.0, 18.0), 2.0, plan.window.width() * 0.4, 0.6);
        // (Room for the tail of the figure's comma.)
        let between = plan.by(18.0, 28.0);
        let (x, foot) = Self::upright(ui, plan, capitals(&figure) + capitals(&words) + between + plan.by(20.0, 34.0), come, 1.0);
        let mut own = ui.new_child(egui::UiBuilder::new().id_salt("the war's units"));
        own.multiply_opacity(come);
        screen::lettered(&own, screen::standing_on(&words, x, foot), words.clone(), CREAM);
        let stands = foot - capitals(&words) - between;
        metal::embossed(own.painter(), screen::standing_on(&figure, x, stands), figure, TEXT_BRIGHT);
    }

    // ---- The instruments

    /// The instruments in the corner, their frame hung from the window's edges.
    fn instruments(&self, ui: &Ui, plan: &Plan) {
        let (painter, stats) = (ui.painter(), &self.reading.stats);
        let rect = plan.gauges;
        let path = steel::frame_path(rect, plan.weight);
        let glass = plan.glass(rect);
        let mut under = Works::new(ui.ctx(), plan.weight);
        under.of(plan.window.expand(PAGE_BEYOND));
        for y in [path.min.y + path.height() * 0.24, path.min.y + path.height() * 0.76].map(f32::round) {
            under.conduit(pos2(path.max.x, y), pos2(plan.window.max.x + 8.0, y));
        }
        if !under.own_pane(path) { under.glass(glass, PANEL); }
        painter.add(under.done());

        let view = glass.shrink2(vec2(plan.by(7.0, 12.0), plan.by(7.0, 11.0)));
        // The frames a second, large; the units in battle across from them.
        let fps = w::galley(ui, RichText::new(format!("{:.0}", stats.fps)).font(display(plan.by(31.0, 47.0))));
        let small = plan.by(10.0, 13.0);
        let label = |words: &str| w::galley(ui, RichText::new(words).font(strong(small)));
        let line = view.min.y + capitals(&fps);
        metal::embossed(painter, screen::standing_on(&fps, view.min.x, line), fps.clone(), TEXT_BRIGHT);
        let unit = label(t("FPS"));
        screen::lettered(ui, screen::standing_on(&unit, view.min.x + fps.size().x + plan.by(4.0, 6.0), line), unit, STEEL);
        let units = w::galley(ui, RichText::new(grouped(u64::from(stats.units))).font(strong(plan.by(16.0, 23.0))));
        let caption = label(t("UNITS"));
        screen::lettered(ui, screen::standing_on(&units, view.max.x - units.size().x, line), units.clone(), CREAM_BRIGHT);
        screen::lettered(ui, screen::standing_on(&caption, view.max.x - caption.size().x, line - capitals(&units) - plan.by(5.0, 7.0)), caption, STEEL);

        // How long each frame took.
        let graph = Rect::from_min_size(pos2(view.min.x, line + plan.by(8.0, 12.0)), vec2(view.width(), plan.by(33.0, 50.0))).round_ui();
        self.graph(ui, plan, graph);

        // The work a frame, against the thirtieth of a second a frame may take at the slowest; a lamp at what sets the pace.
        let rows = Rect::from_min_max(pos2(view.min.x, graph.max.y + plan.by(1.0, 2.0)), view.max);
        let each = rows.height() / 3.0;
        let mut works = Works::new(ui.ctx(), plan.weight);
        works.of(rect);
        let pace = stats.pace();
        let card = (stats.gpu_ms > 0.0).then_some(stats.gpu_ms);
        for (k, (name, ms, light, own)) in [(n("Processor"), Some(stats.cpu_ms), CPU, Pace::Processor), (n("Graphics card"), card, GPU, Pace::GraphicsCard), (n("Simulation tick"), Some(stats.tick_ms), RAM, Pace::Simulation)].into_iter().enumerate() {
            let row = Rect::from_min_size(pos2(rows.min.x, rows.min.y + k as f32 * each), vec2(rows.width(), each));
            let bar = Rect::from_min_max(pos2(row.min.x, row.max.y - plan.by(4.0, 6.0)), row.max).translate(vec2(0.0, -plan.by(0.5, 1.0)));
            let ahead = pace == Some(own);
            let figure = w::galley(ui, RichText::new(ms.map_or_else(|| "–".to_string(), |ms| tf("{ms} ms", &[("ms", &format!("{ms:.1}"))]))).font(strong(plan.by(11.0, 14.0))));
            let stands = bar.min.y - plan.by(3.0, 5.0);
            screen::lettered(ui, screen::standing_on(&figure, row.max.x - figure.size().x, stands), figure.clone(), if ahead { TEXT_BRIGHT } else { TEXT });
            let words = w::fitted_galley(ui, |size| RichText::new(t(name)).font(body(size)), plan.by(11.0, 14.0), row.width() - figure.size().x - 20.0, 0.7);
            let lamp = Rect::from_min_size(pos2(row.min.x, stands - capitals(&words)), vec2(4.0, capitals(&words)));
            works.one_lamp(lamp, if ahead { 1.0 } else { 0.0 }, Lamp::Green);
            screen::lettered(ui, screen::standing_on(&words, lamp.max.x + plan.by(5.0, 8.0), stands), words, if ahead { TEXT_BRIGHT } else { STEEL });
            works.lights(bar, ms.map_or(0.0, |ms| ms / 33.3), if light == GREEN { Lamp::Green } else { Lamp::Own(light) }, 0.0);
        }
        works.frame(rect);
        painter.add(works.done());
    }

    /// The last seconds' frames, the newest at the right: a bar as high as each took (of those in as long as a bar is wide,
    /// the slowest), amber past the sixtieth of a second that the line is at.
    fn graph(&self, ui: &Ui, plan: &Plan, rect: Rect) {
        const MOST: f32 = 50.0;
        const STEP: f32 = 3.0;
        // (More room for the short ones, which most are.)
        let high = |ms: f32| (ms / MOST).clamp(0.0, 1.0).sqrt() * rect.height();
        let painter = ui.painter().with_clip_rect(rect);
        let glass = Color32::from_rgb(4, 9, 3);
        painter.rect_filled(rect, 0.0, glass);
        let sixty = rect.max.y - high(1000.0 / 60.0);
        let Some(&(now, _)) = self.recent.back() else { return };
        let bars = (rect.width() / STEP).floor().max(1.0) as usize;
        let slot = GRAPH_SECONDS / bars as f32;
        let newest = (now / slot).floor() as i64;
        let mut slowest = vec![0f32; bars + 1];
        for (at, frame) in &self.recent {
            // (A long one stands in every bar it took.)
            let (from, to) = (newest - (at / slot).floor() as i64, newest - ((at - frame.ms / 1000.0) / slot).floor() as i64);
            for k in from.max(0)..=to.min(bars as i64) {
                slowest[k as usize] = slowest[k as usize].max(frame.ms);
            }
        }
        let mut mesh = Mesh::default();
        for (k, &ms) in slowest.iter().enumerate().filter(|(_, ms)| **ms > 0.0) {
            let right = rect.max.x - (now - (newest - k as i64 + 1) as f32 * slot) / GRAPH_SECONDS * rect.width();
            let bar = Rect::from_min_max(pos2(right - STEP + 1.0, rect.max.y - high(ms).max(1.5)), pos2(right, rect.max.y));
            let light = if ms > 34.0 { WARN } else if ms > 17.0 { WARN.lerp_to_gamma(LIVE, 0.45) } else { LIVE };
            let first = mesh.vertices.len() as u32;
            for (at, colour) in [(bar.left_top(), light), (bar.right_top(), light), (bar.right_bottom(), light.gamma_multiply(0.35)), (bar.left_bottom(), light.gamma_multiply(0.35))] {
                mesh.colored_vertex(at, colour);
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
        painter.add(Shape::mesh(mesh));
        painter.hline(rect.x_range(), sixty, Stroke::new(1.0, STEEL.gamma_multiply(0.5)));
        let words = w::galley(ui, RichText::new("60").font(strong(plan.by(8.5, 10.5))));
        let at = pos2(rect.min.x + 3.0, sixty - words.size().y + 1.0);
        // (Clear of the bars that are taller than its line.)
        painter.rect_filled(Rect::from_min_max(pos2(rect.min.x, at.y), pos2(at.x + words.size().x + 3.0, sixty - 0.5)), 0.0, glass.gamma_multiply(0.85));
        painter.galley_with_override_text_color(at, words, STEEL);
    }

    // ---- The stress test

    /// The stress test's rounds: each a bar as high as its frames a second against the fastest; how much is left.
    fn rounds(&self, ui: &Ui, plan: &Plan) {
        let left = (stress_for() - (self.clock - self.stressed_from)).max(0.0) as u32;
        let note = tf("{time} left", &[("time", &format!("{}:{:02}", left / 60, left % 60))]);
        let rect = plan.board.with_max_y(plan.board.min.y + plan.by(134.0, 192.0).round());
        let view = framed(ui, plan, rect, &upper(&t("STRESS TEST").to_string()), &note);
        let most = self.rounds.iter().map(|round| round.fps).fold(0.0f32, f32::max);
        let count = (stress_for() / (ROUND + super::EFFECT_SETTLE)).ceil().max(1.0);
        let step = view.width() / count;
        let words = |k: usize| self.rounds.get(k).map_or_else(|| "–".to_string(), |round| format!("{:.0}", round.fps));
        // The fastest round, the slowest, and the last, in figures; the bars over them.
        let slowest = (0..self.rounds.len()).min_by(|&a, &b| self.rounds[a].fps.total_cmp(&self.rounds[b].fps)).unwrap_or(0);
        let fastest = (0..self.rounds.len()).max_by(|&a, &b| self.rounds[a].fps.total_cmp(&self.rounds[b].fps)).unwrap_or(0);
        let facts = [(n("Fastest"), words(fastest)), (n("Slowest"), words(slowest)), (n("Now"), words(self.rounds.len().saturating_sub(1)))];
        let wide = view.width() / 3.0;
        for (k, (name, value)) in facts.iter().enumerate() {
            let value = w::galley(ui, RichText::new(value).font(strong(plan.by(14.0, 19.0))));
            let name = w::fitted_galley(ui, |size| RichText::new(t(name)).font(body(size)), plan.by(10.5, 13.0), wide - value.size().x - plan.by(9.0, 14.0), 0.6);
            // (The first at the left, the last at the right, the one between them in the middle.)
            let own = name.size().x + plan.by(5.0, 8.0) + value.size().x;
            let x = view.min.x + (view.width() - own) * k as f32 / 2.0;
            screen::lettered(ui, screen::standing_on(&name, x, view.max.y), name.clone(), STEEL);
            screen::lettered(ui, screen::standing_on(&value, x + name.size().x + plan.by(5.0, 8.0), view.max.y), value, TEXT_BRIGHT);
        }
        let bars = view.with_max_y(view.max.y - plan.by(20.0, 28.0)).round_ui();
        let mut mesh = Mesh::default();
        for (k, (round, pace)) in self.rounds.iter().zip(paces(&self.rounds)).enumerate() {
            let share = (round.fps / most.max(1.0)).clamp(0.02, 1.0);
            let bar = Rect::from_min_max(pos2(bars.min.x + k as f32 * step, bars.max.y - share * bars.height()), pos2(bars.min.x + (k + 1) as f32 * step - 1.0, bars.max.y));
            mesh.add_colored_rect(bar, if pace < STEADY { WARN } else { LIVE });
        }
        ui.painter().add(Shape::mesh(mesh));
    }
}

/// A frame round `rect` hung from the window's edge, its glass with `title` at its head and `note` across from that. The room
/// under them.
fn framed(ui: &Ui, plan: &Plan, rect: Rect, title: &str, note: &str) -> Rect {
    let path = steel::frame_path(rect, plan.weight);
    let glass = plan.glass(rect);
    let mut works = Works::new(ui.ctx(), plan.weight);
    works.of(plan.window.expand(PAGE_BEYOND));
    let y = (path.min.y + path.height() * 0.5).round();
    works.conduit(pos2(plan.window.min.x - 8.0, y), pos2(path.min.x, y));
    if !works.own_pane(path) { works.glass(glass, PANEL); }
    let view = glass.shrink2(vec2(plan.by(7.0, 12.0), plan.by(7.0, 11.0)));
    let size = plan.by(11.0, 14.5);
    let note = w::galley(ui, RichText::new(note).font(strong(size)));
    let title = w::fitted_letters(ui, |size| RichText::new(title).font(strong(size)), size, 1.2, view.width() - note.size().x - 12.0, 0.7);
    let foot = view.min.y + capitals(&title);
    let under = foot + plan.by(7.0, 11.0);
    works.frame(rect);
    works.divider_across(under, path.min.x, path.max.x);
    ui.painter().add(works.done());
    screen::lettered(ui, screen::standing_on(&title, view.min.x, foot), title, CREAM_BRIGHT);
    screen::lettered(ui, screen::standing_on(&note, view.max.x - note.size().x, foot), note, STEEL);
    view.with_min_y(under + steel::rib_half(plan.weight) + plan.by(4.0, 6.0))
}

/// The board with what is found, a row each: its name, lights as far as it comes, its figure.
fn draw_board(ui: &Ui, plan: &Plan, board: &Board) {
    let row = plan.by(17.0, 25.0).round();
    let head = plan.by(24.0, 35.0) + 2.0 * (steel::reach(plan.weight) + steel::half(plan.weight));
    let rect = plan.board.with_max_y(plan.board.min.y + (head + row * board.rows.len() as f32 + plan.by(8.0, 12.0)).round());
    let view = framed(ui, plan, rect, &board.title, &board.note);
    let size = plan.by(11.5, 15.0);
    let room = view.width();
    let set = |words: &str, most: f32| w::fitted_galley(ui, |size| RichText::new(words).font(strong(size)), size, most, 0.62);
    let names: Vec<Arc<Galley>> = board.rows.iter().map(|row| set(&row.name, room * 0.52)).collect();
    // (As wide as the figures there may be: the lights do not move as those come.)
    let figure = w::galley(ui, RichText::new(if board.rows.iter().any(|row| row.figure.contains(' ')) { tf("{ms} ms", &[("ms", &"0.00")]) } else { "000".to_string() }).font(strong(size))).size().x;
    let named = names.iter().map(|name| name.size().x).fold(0.0, f32::max);
    let mut works = Works::new(ui.ctx(), plan.weight);
    works.of(rect);
    for (k, (found, name)) in board.rows.iter().zip(names).enumerate() {
        let own = Rect::from_min_size(pos2(view.min.x, view.min.y + k as f32 * row), vec2(room, row));
        if found.state == State::Running {
            ui.painter().add(screen::wash(own.expand2(vec2(plan.by(4.0, 7.0), 0.0)), 1.0));
        }
        let colour = match found.state { State::Running => TEXT_BRIGHT, State::Found => TEXT, State::Waiting => STEEL_DIM };
        let middle = own.center().y;
        screen::lettered(ui, screen::level_with(&name, own.min.x, middle), name, colour);
        let words = w::galley(ui, RichText::new(&found.figure).font(strong(size)));
        screen::lettered(ui, screen::level_with(&words, own.max.x - words.size().x, middle), words, colour);
        let high = plan.by(6.0, 9.0);
        let lights = Rect::from_min_max(pos2(own.min.x + named + plan.by(8.0, 13.0), middle - high / 2.0), pos2(own.max.x - figure - plan.by(7.0, 11.0), middle + high / 2.0));
        if lights.width() > 20.0 {
            works.lights(lights, found.share, found.light, if found.state == State::Running { 0.6 } else { 0.0 });
        }
    }
    ui.painter().add(works.done());
}

/// A dark corner: `rect` shaded from its lower left, softly to nothing at its other edges, `strong` (0 to 255) at the most.
fn dusk(rect: Rect, strong: f32) -> Shape {
    const ACROSS: u32 = 10;
    const DOWN: u32 = 6;
    if strong < 1.0 {
        return Shape::Noop;
    }
    let mut mesh = Mesh::default();
    for j in 0..=DOWN {
        for i in 0..=ACROSS {
            let (x, y) = (i as f32 / ACROSS as f32, j as f32 / DOWN as f32);
            let share = smooth(1.0 - x) * smooth(y);
            mesh.colored_vertex(pos2(rect.min.x + rect.width() * x, rect.min.y + rect.height() * y), Color32::from_black_alpha((strong * share) as u8));
        }
    }
    for j in 0..DOWN {
        for i in 0..ACROSS {
            let at = j * (ACROSS + 1) + i;
            mesh.add_triangle(at, at + 1, at + ACROSS + 1);
            mesh.add_triangle(at + 1, at + ACROSS + 2, at + ACROSS + 1);
        }
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run `step` parts in, with frames as a computer at some `fps` has them.
    fn run(mode: Mode, step: &str, fps: f32) -> Benchmark {
        let mut b = Benchmark::new(std::env::temp_dir().join("panels.json"), mode, false, |_| true).unwrap();
        b.step = b.steps.iter().position(|s| s.id() == step).expect("a part of that run");
        let ms = 1000.0 / fps;
        let units = if step == "war" { 5_000 } else { 213 };
        let mut at = 0.0;
        for k in 0..(6.0 * fps) as usize {
            // (Uneven, with a stutter now and then.)
            let own = ms * (1.0 + 0.16 * (k as f32 * 0.37).sin() + 0.1 * (k as f32 * 1.7).sin()) + if k % 311 == 200 { 24.0 } else { 0.0 };
            at += own / 1000.0;
            b.recent.push_back((at, Frame { t: at, ms: own, cpu_ms: own * 0.62, gpu_ms: Some(own * 0.83), ticks: 1, tick_ms: 0.6, held_ms: 0.1, units }));
        }
        b.reading.keep(&b.recent, at);
        let stats = |fps: f32, gpu_ms: f32| Stats { fps, low1: fps * 0.6, gpu_ms, frames: 100, ..Default::default() };
        let now: Vec<Frame> = b.recent.iter().rev().take(200).map(|&(_, f)| f).collect();
        match step {
            "settings" => {
                b.levels = LEVELS.iter().take(2).enumerate().map(|(k, &level)| report::LevelRun { level, stats: stats(213.0 - 46.0 * k as f32, 3.0) }).collect();
                (b.pass, b.pass_frames, b.copy_at) = (2, now, 16.0);
            }
            "effects" => {
                b.effects = b.effect_list.iter().take(4).enumerate().map(|(k, &effect)| report::EffectRun { effect, stats: stats(130.0, 5.2 - 0.4 * k as f32) }).collect();
                (b.pass, b.copy_at) = (4, 16.0);
                b.pass_frames = now.into_iter().map(|f| Frame { gpu_ms: Some(3.2), ..f }).collect();
            }
            "war" => {
                b.war.steps = [(1_250, 262.0), (2_500, 171.0)].map(|(units, fps)| report::WarStep { units, stats: stats(fps, 3.0) }).to_vec();
                (b.war.size, b.war.frames) = (2, now);
            }
            "steady" => {
                b.rounds = (0..31).map(|k| stats(128.0 - (k as f32 * 0.4).min(7.0) + (k as f32 * 1.3).sin(), 5.0)).collect();
                (b.clock, b.stressed_from) = (350.0, 15.0);
            }
            _ => {}
        }
        b
    }

    /// The figure of the units counts each army in as it comes, and stands at the war's sizes between.
    #[test]
    fn the_units_are_counted_in() {
        let b = run(Mode::Full, "war", 90.0);
        let comes = b.war.comes.clone();
        assert_eq!(comes.len(), WAR.len());
        for (k, &at) in comes.iter().enumerate() {
            assert_eq!(b.mustered(at + MUSTERS), WAR[k]);
            assert_eq!(b.mustered(comes.get(k + 1).map_or(99.0, |next| next - 0.01)), WAR[k]);
        }
        let counted: Vec<u32> = (0..400).map(|k| b.mustered(k as f32 * 0.1)).collect();
        assert!(counted.is_sorted(), "{counted:?}");
    }

    /// The board tells what has been found, what is being measured with what it comes to so far, and what is still to come.
    #[test]
    fn the_board_tells_what_is_found() {
        let of = |step: &str| run(Mode::Full, step, 120.0).board();
        for (step, found, all) in [("settings", 2, LEVELS.len() + 1), ("effects", 4, Effect::ALL.len() - 1), ("war", 2, WAR.len())] {
            let board = of(step).unwrap();
            let states: Vec<State> = board.rows.iter().map(|row| row.state).collect();
            assert_eq!(states.len(), all, "{step}");
            assert!(states[..found].iter().all(|s| *s == State::Found) && states[found] == State::Running && states[found + 1..].iter().all(|s| *s == State::Waiting), "{step}: {states:?}");
            assert!(board.rows[..=found].iter().all(|row| !row.figure.is_empty()) && board.rows[found + 1..].iter().all(|row| row.figure.is_empty() && row.share == 0.0), "{step}");
        }
        assert!(of("sapphire").is_none());
    }

    /// In every window the panels stand in it, none over another: the board with the most rows clear of the caption, too.
    #[test]
    fn the_panels_stand_clear() {
        for (wide, high) in [(853.0, 480.0), (1000.0, 580.0), (1067.0, 600.0), (1067.0, 667.0), (1138.0, 640.0), (1280.0, 720.0), (1280.0, 800.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1080.0), (3840.0, 2160.0)] {
            let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(wide, high));
            let plan = Plan::of(window);
            assert!(window.contains_rect(plan.gauges) && window.contains_rect(plan.foot), "{window:?}");
            let tallest = plan.by(24.0, 35.0) + 2.0 * (steel::reach(plan.weight) + steel::half(plan.weight)) + plan.by(17.0, 25.0).round() * Effect::ALL.len() as f32 + plan.by(8.0, 12.0);
            let board = plan.board.with_max_y(plan.board.min.y + tallest);
            assert!(!board.intersects(plan.gauges) && board.max.y < plan.foot.min.y - 20.0, "{board:?} in {window:?}");
        }
    }

    /// What the panels take of a frame, laid out and cut into triangles: they are drawn while it is measured (`--release`,
    /// `--ignored`; a tenth of a millisecond is under a hundredth of the pace the scores are compared at).
    #[test]
    #[ignore = "a measure"]
    fn what_the_panels_take_of_a_frame() {
        for (name, mode, step, fps, seconds) in [("caption", Mode::Full, "highland", 160.0, 2.4), ("a scene", Mode::Full, "highland", 160.0, 12.0), ("effects", Mode::Full, "effects", 131.0, 17.5), ("war", Mode::Full, "war", 74.0, 12.45), ("steady", Mode::Stress, "steady", 121.0, 17.0)] {
            let mut b = run(mode, step, fps);
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.set_pixels_per_point(1.5);
            let mut took = Vec::new();
            for k in 0..600 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0))), max_texture_side: Some(8192), time: Some(k as f64 / fps as f64), ..Default::default() };
                let from = std::time::Instant::now();
                let mut output = ctx.run_ui(input, |ui| b.overlay(ui.ctx(), Some(seconds + k as f32 * 0.0001), "Esc"));
                let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
                took.push(from.elapsed().as_secs_f32() * 1000.0);
                std::hint::black_box(shapes);
                output.textures_delta.clear();
            }
            let mut late = took.split_off(100);
            late.sort_by(f32::total_cmp);
            println!("{name}: {:.3} ms a frame in the middle, {:.3} at the 99th of a hundred, the first {:.1}", late[late.len() / 2], late[late.len() * 99 / 100], took[0]);
        }
    }

    /// The panels over a picture, for the eyes (`TA_LOOK_OUT=<dir>`, `TA_LOOK_UNDER=<a picture of a battle>`, `--ignored`).
    #[test]
    #[ignore = "pictures to look at"]
    fn the_panels() {
        let out = std::path::PathBuf::from(std::env::var("TA_LOOK_OUT").expect("TA_LOOK_OUT=<dir>"));
        let under = std::env::var("TA_LOOK_UNDER").ok().map(|path| {
            let image = image::open(path).expect("the picture").to_rgba8();
            egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw())
        });
        let sizes = [(vec2(1280.0, 720.0), 1.5), (vec2(1067.0, 600.0), 1.2)];
        for (k, (size, scale)) in sizes.into_iter().enumerate() {
            for (name, mode, step, fps, seconds) in [
                ("caption", Mode::Full, "highland", 160.0, 2.4),
                ("settings", Mode::Full, "settings", 126.0, 19.0),
                ("effects", Mode::Full, "effects", 131.0, 17.5),
                ("war", Mode::Full, "war", 74.0, 12.45),
                ("steady", Mode::Stress, "steady", 121.0, 17.0),
                ("slow", Mode::Quick, "war", 23.0, 9.0),
            ] {
                if k > 0 && !matches!(name, "caption" | "effects" | "war") { continue; }
                let mut b = run(mode, step, fps);
                let mut texture = None;
                let picture = ta_ui::raster::page(size, scale, None, |ui| {
                    if let Some(under) = &under {
                        let texture = texture.get_or_insert_with(|| ui.ctx().load_texture("under", under.clone(), Default::default()));
                        ui.painter().image(texture.id(), Rect::from_min_size(pos2(0.0, 0.0), size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    b.overlay(ui.ctx(), Some(seconds), "Esc");
                });
                let [wide, high] = picture.size;
                let raw: Vec<u8> = picture.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::RgbaImage::from_raw(wide as u32, high as u32, raw).unwrap().save(out.join(format!("panels_{name}_{k}.png"))).unwrap();
            }
        }
    }
}
