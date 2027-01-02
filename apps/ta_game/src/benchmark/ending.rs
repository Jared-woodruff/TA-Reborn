//! What a benchmark comes to, shown before the game closes as a battle's result is (`crate::result`, whose plan and show
//! it has): the class the computer is in struck as a great word over the last scene, the wall let down before that, and in
//! the wall the class's medal, what the growing war came to at each of its sizes, the battles this computer keeps up with
//! and the settings that suit it, and the score climbing over the three it is made of. After a stress test instead
//! whether the computer kept its pace, its rounds, and what took longer by the last of them. The way on is back to the
//! launcher, which has the whole report; where nobody is there, it is taken by itself after a while.

use egui::emath::{GuiRounding as _, TSTransform};
use egui::{Color32, Event, Id, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::benchmark::{Mode, Pace, Report, Scores, TARGET_FPS, Tier, WAR};
use ta_ui::benchmark::{CLASSES, CPU, GPU, RAM, STEADY, along, battle_words, dialled, gauge, level_name, paced, round_lights, score_at, short_cpu};
use ta_ui::i18n::{grouped, n, t, tf, upper};
use ta_ui::mint::{self, armour::Plate};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{badges, metal, panel, screen, sound, widgets as w};

use crate::result::plan::{self, Plan};
use crate::result::show::{self, Great, Show};
use crate::result::{HAIR, held_at, steelwork};
use crate::theme::*;

/// Where nobody is there, the way on is taken by itself so long after all of it has come (seconds).
const STAYS: f32 = 15.0;
/// The score stands in these, from the figures' heads to their feet.
const FIGURES: [(f32, Color32); 3] = [(0.0, Color32::from_rgb(255, 253, 232)), (0.52, Color32::from_rgb(222, 218, 178)), (1.0, Color32::from_rgb(142, 146, 112))];
/// Where the columns of the war's table begin, as shares of its screen's width: the lights, the frames a second, the
/// slowest of them, a tick's time, and what sets the pace.
const COLUMNS: [f32; 5] = [0.16, 0.425, 0.545, 0.665, 0.795];

/// A run that is over, and how far what it came to has been shown.
pub(super) struct Ending {
    report: Report,
    scores: Scores,
    /// How steady the pace of a stress test was; none for another run.
    steady: Option<f32>,
    great: Great,
    /// When it came up, and how far in the last frame was (seconds).
    since: Option<f64>,
    told: f32,
    /// Somebody is there (a key was pressed, the pointer moved): it stays for them.
    watched: bool,
    /// It stands still so far in (`TA_RESULT_AT`, and the tests' pictures).
    held: Option<f32>,
    /// The wall hid the last scene, all of it, in the frame drawn last.
    pub walled: bool,
    /// The page may be used, the pointer shown over it.
    pub lit: bool,
    /// The way on was taken: the game closes.
    pub closes: bool,
}

impl Ending {
    pub fn new(report: Report) -> Ending {
        let (scores, steady) = (report.scores(), report.steadiness());
        Ending { report, scores, steady, great: Great::default(), since: None, told: 0.0, watched: false, held: held_at(), walled: false, lit: false, closes: false }
    }

    fn stressed(&self) -> bool {
        self.report.mode == Mode::Stress
    }

    /// Its great word, and whether that is good news. (A class is named as TA names the unit: not translated.)
    fn word(&self) -> (&'static str, bool) {
        match self.steady {
            Some(kept) if kept < STEADY => (t(n("SLOWED DOWN")), false),
            Some(_) => (t(n("STEADY")), true),
            None if self.stressed() => (t("STRESS TEST"), true),
            None => (Tier::of(self.scores.overall).name(), true),
        }
    }

    /// Whether every picture of it is made (captures wait for them).
    pub fn ready(&self) -> bool {
        self.great.ready()
    }

    /// How far in it is (seconds): a key, a click or a gamepad's button goes straight on to where the page is lit, once
    /// the word has been seen. With reduced motion all of it is there at once.
    fn time(&mut self, ctx: &egui::Context) -> f32 {
        const SEEN: f32 = 1.0;
        let now = ctx.input(|i| i.time);
        let since = *self.since.get_or_insert(now);
        if let Some(at) = self.held {
            return at;
        }
        let mut t = (now - since) as f32;
        let (pressed, stirred) = ctx.input(|i| {
            let pressed = i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, Event::Key { pressed: true, repeat: false, .. }));
            (pressed, pressed || i.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::MouseWheel { .. })))
        });
        self.watched |= stirred && t > SEEN;
        if ta_ui::motion::still(ctx) {
            return t + show::WHOLE;
        }
        if (SEEN..Show::onward()).contains(&t) && pressed {
            t = Show::onward();
            self.since = Some(now - f64::from(t));
        }
        t
    }

    /// How much of the while it stays by itself is left at `t` (1 to 0); all of it where somebody is there.
    fn left(&self, t: f32) -> f32 {
        if self.watched { 1.0 } else { 1.0 - ((t - show::WHOLE) / STAYS).clamp(0.0, 1.0) }
    }

    /// Draws it over the last scene; `closes` once the way on is taken.
    pub fn draw(&mut self, ctx: &egui::Context) {
        let t = self.time(ctx);
        if let Some(heard) = show::sounds(self.told, t).filter(|_| t < show::WHOLE) {
            sound::play(ctx, heard);
        }
        self.told = t;
        let (word, good) = self.word();
        let show = Show::at(t, !good);
        let mut great = std::mem::take(&mut self.great);
        let goes = panel::standing_page(ctx, "benchmark_ending", plan::LEAST, |ui, window| {
            let plan = Plan::of(window, WAR.len(), 1);
            great.keep(ui.ctx(), word, if good { Plate::Whole } else { Plate::Burnt }, [plan.word.size(), plan.first.size()]);
            show::darken(ui.painter(), window, &show);
            let mut goes = false;
            if let Some(moved) = show::up(window, &show) {
                ui.with_visual_transform(TSTransform::from_translation(moved), |ui| {
                    show::wall(ui, window, &plan, None);
                    self.medal(ui, &plan);
                    steelwork(ui, window, &plan);
                    self.told(ui, &plan, &show);
                    self.scored(ui, &plan, &show);
                    goes = self.way_on(ui, &plan, &show);
                    self.line(ui, &plan, &show);
                });
            }
            great.draw(ui, &plan, &show);
            let place = if show.walled() { plan.word } else { plan.first };
            named(ui, place, "the word", word);
            goes
        });
        self.great = great;
        (self.walled, self.lit) = (show.walled(), show.lit());
        self.closes |= goes || self.held.is_none() && self.left(t) <= 0.0;
    }

    /// In the wall beside the word: the class's medal, or the game's emblem where there is none.
    fn medal(&self, ui: &Ui, plan: &Plan) {
        let rect = Rect::from_center_size(plan.sign.center(), plan.sign.size() * 0.94);
        w::soft_glow(ui.painter(), rect.center() + vec2(5.0, 9.0), rect.width() * 0.30, rect.width() * 0.56, Color32::from_black_alpha(150));
        let piece = if self.stressed() { (mint::Piece::Emblem, mint::EMBLEM_BUILT) } else { (mint::Piece::Class(Tier::of(self.scores.overall) as usize), 1.0) };
        badges::paint_piece(ui.ctx(), ui.painter(), rect, piece.0, piece.1, Color32::WHITE);
    }

    /// Under the word: what kind of run it was, how large the picture, and on what computer.
    fn line(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        if !show.lit() {
            return;
        }
        let r = &self.report;
        let kind = match r.mode {
            Mode::Full => t("full run"),
            Mode::Quick => t("quick run"),
            Mode::Stress => t("stress test"),
        };
        let picture = format!("{} × {}", r.width, r.height);
        let size = screen::by(plan.weight, 13.5, 17.0);
        let set = |words: &str, least: f32| w::fitted_letters(ui, |size| RichText::new(words).font(body(size)), size, size * 0.1, plan.line.width(), least);
        let mut letters = kind.chars();
        let kind: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
        let parts = [kind, picture, r.system.gpu.clone(), short_cpu(&r.system.cpu)];
        // (A name too long for the line is left out rather than run under the medal.)
        let (words, galley) = (2..=parts.len()).rev().map(|n| parts[..n].iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join("  ·  ")).map(|words| { let galley = set(&words, 0.75); (words, galley) }).find(|(_, galley)| galley.size().x <= plan.line.width()).unwrap_or_else(|| (parts[0].clone(), set(&parts[0], 0.6)));
        let at = screen::standing_on(&galley, plan.line.min.x, plan.line.max.y - screen::by(plan.weight, 5.0, 9.0));
        named(ui, Rect::from_min_size(at, galley.size()), "the line", &words);
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(show.part(0.2, 0.5));
        painter.galley_with_override_text_color(at + vec2(1.0, 1.0), galley.clone(), Color32::from_black_alpha(210));
        painter.galley_with_override_text_color(at, galley, TEXT);
    }

    // ---- The great screen

    /// The great screen: what the run found, and three facts of it to remember.
    fn told(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        plan.told.glass(ui);
        let path = plan.told.path;
        let [under_headings, under_rows, _] = plan.dividers;
        let thirds = [1.0, 2.0].map(|k| (path.min.x + path.width() * k / 3.0).round());
        if show.lit() {
            ui.scope_builder(UiBuilder::new().id_salt("what the run found").max_rect(plan.page), |ui| {
                ui.multiply_opacity(show.part(0.15, 0.4));
                let facts = if self.stressed() {
                    self.rounds(ui, plan, show);
                    self.pace_facts()
                } else {
                    self.war(ui, plan, show);
                    self.battle_facts()
                };
                let bay = Rect::from_min_max(plan.words.min, plan.strip.max);
                let edges = [bay.min.x, thirds[0], thirds[1], bay.max.x];
                for (k, (caption, value, note)) in facts.into_iter().enumerate() {
                    let own = Rect::from_x_y_ranges(edges[k]..=edges[k + 1], bay.y_range());
                    let mut ui = ui.new_child(UiBuilder::new().id_salt(("a fact", k)).max_rect(own));
                    ui.multiply_opacity(show.part(1.5 + 0.25 * k as f32, 0.5));
                    a_fact(&mut ui, plan, own, k, caption, &value, &note);
                }
            });
        }
        plan.told.steel(ui, |works| {
            for y in [under_headings, under_rows] {
                works.divider_across(y, path.min.x, path.max.x);
            }
            for x in thirds {
                works.divider(x, under_rows, path.max.y);
            }
        });
    }

    /// The growing war, a row for each of its sizes: how many frames a second in lights and figures, the slowest of them,
    /// how long a tick of the simulation took, and what set the pace.
    fn war(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        let by = |small, large| screen::by(plan.weight, small, large);
        let path = plan.told.path;
        let at = |k: usize| (path.min.x + COLUMNS[k] * path.width()).round();
        let room = |k: usize| COLUMNS.get(k + 1).map_or(plan.rows.max.x - by(5.0, 12.0), |_| at(k + 1)) - at(k) - by(7.0, 12.0);
        let first = plan.name()[0];
        let heads = [(first, at(0) - first + by(40.0, 60.0), n("UNITS")), (at(1), room(1), n("FPS")), (at(2), room(2), n("1% LOW")), (at(3), room(3), n("TICK")), (at(4), room(4), n("LIMITED BY"))];
        for (k, (x, most, words)) in heads.into_iter().enumerate() {
            let words = w::fitted_letters(ui, |size| RichText::new(t(words)).font(strong(size)), by(11.5, 15.5), by(1.2, 1.9), most, 0.7);
            let place = screen::level_with(&words, x, plan.headings.center().y);
            named(ui, Rect::from_min_size(place, words.size()), ("a heading", k), words.text());
            screen::lettered(ui, place, words, CREAM);
        }
        let mut works = Works::new(ui.ctx(), plan.weight);
        works.of(plan.rows);
        for (k, units) in WAR.into_iter().enumerate() {
            let row = plan.row(k);
            if k > 0 {
                ui.painter().hline(plan.told.view().x_range(), row.min.y, Stroke::new(1.0, HAIR));
            }
            let middle = row.center().y;
            let come = show.part(0.35 + 0.22 * k as f32, 0.9);
            let step = self.report.war.iter().find(|step| step.units == units).filter(|step| step.stats.frames > 0);
            let figure = |words: String, size: f32| w::galley(ui, RichText::new(words).font(strong(size)));
            let name = figure(grouped(u64::from(units)), by(15.0, 22.0));
            screen::lettered(ui, screen::level_with(&name, first, middle), name, if step.is_some() { TEXT_BRIGHT } else { STEEL_DIM });
            let high = by(8.0, 12.0);
            let lights = Rect::from_min_max(pos2(at(0), middle - high / 2.0), pos2(at(1) - by(13.0, 24.0), middle + high / 2.0));
            let Some(step) = step else {
                let words = w::fitted_galley(ui, |size| RichText::new(t("Too much for this computer")).font(body(size)), by(12.5, 16.0), plan.rows.max.x - at(1) - 12.0, 0.7);
                works.lights(lights, 0.0, Lamp::Green, 0.0);
                named(ui, row, ("a size", k), &format!("{}: {}", grouped(u64::from(units)), t("Too much for this computer")));
                screen::lettered(ui, screen::level_with(&words, at(1), middle), words, STEEL_DIM);
                continue;
            };
            let s = &step.stats;
            works.lights(lights, paced(s.fps) * come, if s.fps < TARGET_FPS { Lamp::Amber } else { Lamp::Green }, 0.0);
            let fps = w::galley(ui, RichText::new(format!("{:.0}", s.fps * come)).font(display(by(17.0, 26.0))));
            metal::embossed(ui.painter(), screen::level_with(&fps, at(1), middle), fps, TEXT_BRIGHT);
            let low = figure(format!("{:.0}", s.low1 * come), by(13.5, 19.0));
            screen::lettered(ui, screen::level_with(&low, at(2), middle), low, TEXT);
            let tick = tf("{ms} ms", &[("ms", &format!("{:.1}", s.tick_ms))]);
            let words = w::fitted_galley(ui, |size| RichText::new(&tick).font(strong(size)), by(12.5, 17.0), room(3), 0.7);
            screen::lettered(ui, screen::level_with(&words, at(3), middle), words, TEXT);
            let (pace, light) = match s.pace() {
                Some(Pace::GraphicsCard) => (t("Graphics card"), GPU),
                Some(Pace::Simulation) => (t("Simulation"), RAM),
                Some(Pace::Processor) => (t("Processor"), CPU),
                None => ("–", STEEL_DIM),
            };
            let lamp = Rect::from_center_size(pos2(at(4) + 2.5, middle), vec2(5.0, by(9.0, 13.0)));
            works.one_lamp(lamp, come, if light == GREEN { Lamp::Green } else { Lamp::Own(light) });
            let words = w::fitted_galley(ui, |size| RichText::new(pace).font(body(size)), by(12.5, 16.0), room(4) - by(12.0, 18.0), 0.65);
            screen::lettered(ui, screen::level_with(&words, lamp.max.x + by(6.0, 10.0), middle), words, TEXT);
            let whole = [format!("{} {}", grouped(u64::from(units)), t("UNITS")), tf("{fps} FPS · 1% low {low}", &[("fps", &format!("{:.0}", s.fps)), ("low", &format!("{:.0}", s.low1))]), format!("{}: {tick}", t("TICK")), format!("{}: {pace}", t("LIMITED BY"))].join(", ");
            named(ui, row, ("a size", k), &whole);
        }
        ui.painter().add(works.done());
    }

    /// How large a battle this computer keeps up with, and what suits it.
    fn battle_facts(&self) -> [(&'static str, String, String); 3] {
        let r = &self.report;
        let units = |fps: f32| battle_words(r.battle(fps));
        let note = |fps: u32| tf("units at {fps} frames a second", &[("fps", &fps)]);
        let level = if r.levels.is_empty() { "–".to_string() } else { upper(&level_name(r.recommend().level)) };
        [
            (n("SMOOTH BATTLES"), upper(&units(60.0)), note(60)),
            (n("LARGEST BATTLES"), upper(&units(30.0)), note(30)),
            (n("GRAPHICS THAT SUIT IT"), level, tf("at {width} × {height}", &[("width", &r.width), ("height", &r.height)])),
        ]
    }

    /// A stress test's rounds: a column of lights each, as high as its frames a second, those over its slowest frames'
    /// dimmer; amber where the computer had lost some of its pace.
    fn rounds(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        let by = |small, large| screen::by(plan.weight, small, large);
        let rounds = &self.report.rounds;
        let inset = plan.name()[0] - plan.rows.min.x;
        let size = by(11.5, 15.5);
        let head = w::fitted_letters(ui, |size| RichText::new(t("FRAMES A SECOND, ROUND BY ROUND")).font(strong(size)), size, by(1.2, 1.9), plan.headings.width() - 2.0 * inset, 0.7);
        screen::lettered(ui, screen::level_with(&head, plan.headings.min.x + inset, plan.headings.center().y), head, CREAM);
        let area = plan.rows.shrink2(vec2(inset, by(10.0, 18.0))).round_ui();
        round_lights(ui, area, rounds, by(26.0, 40.0), show.part(0.35, 1.4));
        named(ui, plan.rows, "the rounds", &rounds.iter().map(|round| format!("{:.0}", round.fps)).collect::<Vec<_>>().join(", "));
    }

    /// The fastest, the slowest and the last round of a stress test.
    fn pace_facts(&self) -> [(&'static str, String, String); 3] {
        let rounds = &self.report.rounds;
        let slowest = (0..rounds.len()).min_by(|&a, &b| rounds[a].fps.total_cmp(&rounds[b].fps));
        let fastest = (0..rounds.len()).max_by(|&a, &b| rounds[a].fps.total_cmp(&rounds[b].fps));
        let told = |k: Option<usize>| match k.and_then(|k| rounds.get(k).map(|round| (k, round))) {
            Some((k, round)) => {
                let ends = rounds[..=k].iter().map(|round| round.frames as f32 * round.frame_ms / 1000.0).sum::<f32>().round() as u32;
                (tf("{fps} FPS", &[("fps", &format!("{:.0}", round.fps))]), tf("after {time}", &[("time", &format!("{}:{:02}", ends / 60, ends % 60))]))
            }
            None => ("–".to_string(), String::new()),
        };
        let of = |caption, k| { let (value, note) = told(k); (caption, value, note) };
        [of(n("FASTEST ROUND"), fastest), of(n("SLOWEST ROUND"), slowest), of(n("LAST ROUND"), rounds.len().checked_sub(1))]
    }

    // ---- The screen beside it

    /// The screen beside it: the score, on its way to the next class, over the three it is made of.
    fn scored(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        plan.career.glass(ui);
        if show.lit() {
            ui.scope_builder(UiBuilder::new().id_salt("the score").max_rect(plan.career.view()), |ui| {
                ui.multiply_opacity(show.part(0.3, 0.4));
                if self.stressed() {
                    self.kept(ui, plan, show.part(0.7, 1.7));
                    self.longer(ui, plan, show);
                } else {
                    self.climb(ui, plan, show.part(0.7, 2.1));
                    self.parts(ui, plan, show);
                }
            });
        }
        let path = plan.career.path;
        plan.career.steel(ui, |works| works.divider_across((plan.rank.max.y + plan.earned.min.y) / 2.0, path.min.x, path.max.x));
    }

    /// A figure large in metal over a row of lights, `share` of them on, with a word at either end under them.
    fn great_figure(&self, ui: &mut Ui, plan: &Plan, figure: &str, caption: &str, (light, share, moving): (Lamp, f32, bool), [left, right]: [&str; 2]) {
        let by = |small, large| screen::by(plan.weight, small, large);
        let bay = plan.rank.shrink2(vec2(by(9.0, 16.0), by(7.0, 12.0)));
        let small = by(11.5, 14.5);
        let left = w::fitted_letters(ui, |size| RichText::new(left).font(strong(size)), small, 1.0, bay.width() * 0.5, 0.7);
        let right = w::fitted_galley(ui, |size| RichText::new(right).font(body(size)), small, bay.width() - left.size().x - 12.0, 0.7);
        let (top, foot) = metal::cap_band(&left);
        let bottom = bay.max.y - by(1.0, 2.0);
        let lights = by(9.0, 13.0);
        let bar = Rect::from_min_size(pos2(bay.min.x, bottom - (foot - top) - by(6.0, 9.0) - lights), vec2(bay.width(), lights));
        let caption = w::fitted_letters(ui, |size| RichText::new(caption).font(strong(size)), by(11.0, 14.0), 1.4, bay.width() * 0.4, 0.6);
        // (A comma hangs a seventh of the figures' size under them.)
        let room = Rect::from_min_max(bay.min, pos2(bay.max.x, bar.min.y - by(3.0, 5.0)));
        let large = (room.height() * 1.14).min(by(48.0, 82.0));
        let room = room.with_max_y(room.max.y - large * 0.15);
        let words = w::fitted_galley(ui, |size| RichText::new(figure).font(display(size)), large, bay.width() - caption.size().x - by(10.0, 18.0), 0.6);
        metal::graded(ui.painter(), screen::standing_on(&words, bay.min.x, room.max.y), words, &FIGURES);
        screen::lettered(ui, screen::standing_on(&caption, bay.max.x - caption.size().x, room.max.y), caption, STEEL);
        let mut works = Works::new(ui.ctx(), 1.0);
        works.of(bar.expand(8.0)).lights(bar, share, light, if moving { 0.6 } else { 0.0 });
        ui.painter().add(works.done());
        let x = bay.max.x - right.size().x;
        screen::lettered(ui, screen::standing_on(&left, bay.min.x, bottom), left, CREAM_BRIGHT);
        screen::lettered(ui, screen::standing_on(&right, x, bottom), right, STEEL);
    }

    /// The score `counted` of the way up (0 to 1), through the classes under it to its own, and how far it is to the next.
    fn climb(&self, ui: &mut Ui, plan: &Plan, counted: f32) {
        let whole = self.scores.overall as f32;
        let now = along(whole) * counted;
        let score = if counted >= 1.0 { whole } else { score_at(now).min(whole) };
        let class = CLASSES[(now as usize).min(CLASSES.len() - 1)];
        let next = match class.next_at() {
            Some(at) => tf("{n} to go", &[("n", &grouped(at.saturating_sub(score as u32).into()))]),
            None => t("The highest class").to_string(),
        };
        // (Past the last class there is nowhere to go: its lights are all on.)
        let share = if class.next_at().is_some() { now.fract() } else { 1.0 };
        self.great_figure(ui, plan, &grouped(score as u64), t("SCORE"), (Lamp::Green, share, counted < 1.0), [class.name(), &next]);
        named(ui, plan.rank, "the score", &format!("{} {}, {}", t("SCORE"), grouped(u64::from(self.scores.overall)), Tier::of(self.scores.overall).name()));
    }

    /// The graphics card's, the processor's and the memory's scores, each on its lights, the reference computer's marked.
    fn parts(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        let by = |small, large| screen::by(plan.weight, small, large);
        let bay = plan.earned.shrink2(vec2(by(9.0, 16.0), by(4.0, 8.0)));
        let each = bay.height() / 3.0;
        let all = [(n("GRAPHICS CARD"), self.scores.gpu, GPU), (n("PROCESSOR"), self.scores.cpu, CPU), (n("MEMORY"), self.scores.ram, RAM)];
        let names = all.map(|(name, ..)| w::fitted_letters(ui, |size| RichText::new(t(name)).font(strong(size)), by(11.0, 14.0), 0.8, bay.width() * 0.40, 0.65));
        let figures = all.map(|(_, score, _)| w::galley(ui, RichText::new(grouped(u64::from(score))).font(strong(by(14.0, 19.0)))));
        let (left, right) = (names.iter().map(|name| name.size().x).fold(0.0, f32::max), figures.iter().map(|figure| figure.size().x).fold(0.0, f32::max));
        for (k, (((name, score, light), words), figure)) in all.into_iter().zip(names).zip(figures).enumerate() {
            let row = Rect::from_min_size(pos2(bay.min.x, bay.min.y + k as f32 * each), vec2(bay.width(), each));
            let middle = row.center().y;
            let come = show.part(1.0 + 0.25 * k as f32, 1.2);
            screen::lettered(ui, screen::level_with(&words, row.min.x, middle), words, CREAM);
            screen::lettered(ui, screen::level_with(&figure, row.max.x - figure.size().x, middle), figure, TEXT_BRIGHT);
            let high = by(14.0, 18.0);
            let scale = Rect::from_min_max(pos2(row.min.x + left + by(9.0, 14.0), middle - high / 2.0), pos2(row.max.x - right - by(8.0, 13.0), middle + high / 2.0));
            if scale.width() >= 44.0 {
                gauge(ui.painter(), scale.round_ui(), dialled(score as f32) * come, light);
            }
            named(ui, row, ("a part of it", k), &format!("{}: {}", t(name), grouped(u64::from(score)))).hover_tip(t("The reference computer scores 10,000"));
        }
    }

    /// How much of its best pace the computer kept in a stress test.
    fn kept(&self, ui: &mut Ui, plan: &Plan, counted: f32) {
        let Some(kept) = self.steady else { return };
        let (words, light) = if kept < STEADY { (t("Check the computer's cooling and its power settings."), Lamp::Amber) } else { (t("The game runs as it did at first however long it is played."), Lamp::Green) };
        self.great_figure(ui, plan, &format!("{:.0}%", kept * 100.0 * counted), t("OF ITS PACE"), (light, kept * counted, counted < 1.0), ["", ""]);
        // (In place of the two words under the lights: a sentence has the row.)
        let by = |small, large| screen::by(plan.weight, small, large);
        let bay = plan.rank.shrink2(vec2(by(9.0, 16.0), by(7.0, 12.0)));
        let told = w::fitted_galley(ui, |size| RichText::new(words).font(body(size)), by(11.5, 14.5), bay.width(), 0.62);
        screen::lettered(ui, screen::standing_on(&told, bay.min.x, bay.max.y - by(1.0, 2.0)), told, TEXT);
        named(ui, plan.rank, "the pace kept", &format!("{:.0}% {}. {words}", kept * 100.0, t("OF ITS PACE")));
    }

    /// What each part of the computer's work on a frame took in the fastest round and in the last.
    fn longer(&self, ui: &mut Ui, plan: &Plan, show: &Show) {
        let by = |small, large| screen::by(plan.weight, small, large);
        let bay = plan.earned.shrink2(vec2(by(9.0, 16.0), by(4.0, 8.0)));
        let rounds = &self.report.rounds;
        let (Some(best), Some(last)) = (rounds.iter().max_by(|a, b| a.fps.total_cmp(&b.fps)), rounds.last()) else { return };
        let each = bay.height() / 3.0;
        for (k, (name, before, now)) in [(n("GRAPHICS CARD"), best.gpu_ms, last.gpu_ms), (n("PROCESSOR"), best.cpu_ms, last.cpu_ms), (n("SIMULATION"), best.tick_ms, last.tick_ms)].into_iter().enumerate() {
            let row = Rect::from_min_size(pos2(bay.min.x, bay.min.y + k as f32 * each), vec2(bay.width(), each));
            let figure = if before > 0.0 { tf("{before} → {now} ms", &[("before", &format!("{before:.1}")), ("now", &format!("{now:.1}"))]) } else { "–".to_string() };
            let figure = w::fitted_galley(ui, |size| RichText::new(&figure).font(strong(size)), by(13.0, 17.0), row.width() * 0.58, 0.7);
            let words = w::fitted_letters(ui, |size| RichText::new(t(name)).font(strong(size)), by(11.0, 14.0), 0.8, row.width() - figure.size().x - 12.0, 0.65);
            named(ui, row, ("a part of it", k), &format!("{}: {}", t(name), figure.text()));
            let longer = before > 0.0 && now > before * 1.06;
            let mut own = ui.new_child(UiBuilder::new().id_salt(("longer", k)).max_rect(row));
            own.multiply_opacity(show.part(1.0 + 0.2 * k as f32, 0.5));
            screen::lettered(&own, screen::level_with(&words, row.min.x, row.center().y), words, CREAM);
            screen::lettered(&own, screen::level_with(&figure, row.max.x - figure.size().x, row.center().y), figure, if longer { WARN } else { TEXT_BRIGHT });
        }
    }

    // ---- The way on

    /// The way on: back to the launcher, by itself once its lamps are out; and what waits there.
    fn way_on(&self, ui: &mut Ui, plan: &Plan, show: &Show) -> bool {
        let lit = show.lit();
        let left = self.left(show.t);
        let response = screen::placed(ui, Id::new("benchmark_way_on"), plan.great, |ui| panel::hero_button_lit(ui, n("BACK TO THE LAUNCHER"), plan.great.size(), lit, left));
        let ahead = lit && show.t >= Show::onward() + 0.6 && panel::enter_goes_ahead(ui.ctx(), ui.layer_id());
        if let (true, Some(under)) = (lit, plan.ways.first()) {
            let words = if self.watched || self.held.is_some() { t(if self.stressed() { "The whole report is there." } else { "The whole report is there, with the settings to apply." }).to_string() } else { tf("The whole report is there. This closes in {n} s.", &[("n", &((left * STAYS).ceil() as u32))]) };
            let by = |small, large| screen::by(plan.weight, small, large);
            let words = w::fitted_galley(ui, |size| RichText::new(&words).font(body(size)), by(12.0, 15.0), under.width(), 0.62);
            let mut own = ui.new_child(UiBuilder::new().id_salt("what waits there").max_rect(*under));
            own.multiply_opacity(show.part(0.9, 0.5));
            let at = screen::level_with(&words, under.center().x - words.size().x / 2.0, under.min.y + under.height() * 0.4);
            named(&own, Rect::from_min_size(at, words.size()), "what waits there", words.text());
            screen::lettered(&own, at, words, TEXT);
        }
        response.clicked() || ahead
    }
}

/// What is at `rect`, for a screen reader.
fn named(ui: &Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, words: &str) -> Response {
    let response = ui.interact(rect, Id::new(("the benchmark's ending", id)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
    response
}

/// A fact in its bay: a caption, its value large, and what that is.
fn a_fact(ui: &mut Ui, plan: &Plan, bay: Rect, k: usize, caption: &str, value: &str, note: &str) {
    let by = |small, large| screen::by(plan.weight, small, large);
    let room = bay.width() - 2.0 * by(12.0, 20.0) - steel::rib_half(plan.weight);
    let caption = w::fitted_letters(ui, |size| RichText::new(t(caption)).font(strong(size)), by(10.5, 13.5), by(1.0, 1.6), room, 0.6);
    let value = w::fitted_galley(ui, |size| RichText::new(value).font(display(size)), by(23.0, 40.0), room, 0.5);
    let note = w::fitted_galley(ui, |size| RichText::new(note).font(body(size)), by(11.5, 14.5), room, 0.65);
    let high = |words: &egui::Galley| { let (top, foot) = metal::cap_band(words); foot - top };
    let (gap, comma) = (by(7.0, 13.0), by(3.0, 5.0));
    let whole = high(&caption) + high(&value) + high(&note) + 2.0 * gap + comma;
    named(ui, bay, ("a fact", k), &format!("{}: {}, {}", caption.text(), value.text(), note.text()));
    let middle = bay.center().x;
    let mut foot = bay.center().y - whole / 2.0;
    for (words, colour) in [(caption, CREAM), (value, TEXT_BRIGHT), (note, STEEL)] {
        foot += high(&words);
        let at = screen::standing_on(&words, middle - words.size().x / 2.0, foot);
        if colour == TEXT_BRIGHT {
            metal::embossed(ui.painter(), at, words, colour);
            foot += comma;
        } else {
            screen::lettered(ui, at, words, colour);
        }
        foot += gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::benchmark::{LEVELS, LevelRun, Memory, Stats, System, WarStep};

    /// A run's report as this reference computer writes it, `slower` than that by so many times; a stress test's rounds
    /// `tiring` by that share to their end.
    fn report(mode: Mode, slower: f32, tiring: f32) -> Report {
        let stats = |fps: f32, cpu_ms: f32, gpu_ms: f32, tick_ms: f32, units: u32| {
            let frame_ms = 1000.0 / fps * slower;
            Stats { frames: (5000.0 / frame_ms) as u32, fps: fps / slower, low1: fps / slower * 0.62, frame_ms, frame_p50: frame_ms, frame_p90: frame_ms * 1.12, frame_p99: frame_ms * 1.6, cpu_ms: cpu_ms * slower, gpu_ms: gpu_ms * slower, tick_ms: tick_ms * slower, ticks_per_second: 30.0, units, ..Default::default() }
        };
        let war = [(1_250, 262.0, 2.9, 3.1, 0.8), (2_500, 171.0, 4.7, 5.1, 1.6), (5_000, 96.0, 8.8, 7.4, 3.6), (10_000, 48.0, 18.6, 11.0, 7.4), (20_000, 23.0, 39.0, 17.8, 20.2)];
        let war = war.map(|(units, fps, cpu, gpu, tick)| WarStep { units, stats: stats(fps, cpu, gpu, tick, units) });
        let reached = war.iter().take_while(|step| step.stats.fps >= 8.0).count();
        let round = |k: usize| { let mut round = stats(126.0 * (1.0 - tiring * (k as f32 / 40.0).min(1.0)), 4.6, 7.1 / (1.0 - tiring * (k as f32 / 40.0).min(1.0)), 0.6, 213); round.frames = (10_000.0 / round.frame_ms) as u32; round };
        Report {
            format: ta_config::benchmark::FORMAT,
            content: ta_config::benchmark::CONTENT,
            scored_by: ta_config::benchmark::SCORED_BY,
            mode,
            system: System { gpu: "NVIDIA GeForce RTX 4080".into(), cpu: "AMD Ryzen 9 5950X 16-Core Processor".into(), threads: 32, ram_mb: 65_536, ..Default::default() },
            width: 1920,
            height: 1080,
            refresh_hz: 60.0,
            levels: if mode == Mode::Stress { Vec::new() } else { LEVELS.iter().zip([213.0, 167.0, 126.0, 101.0]).map(|(&level, fps)| LevelRun { level, stats: stats(fps, 4.6, 5.2, 0.6, 213) }).collect() },
            war: if mode == Mode::Stress { Vec::new() } else { war[..reached.max(1)].to_vec() },
            rounds: if mode == Mode::Stress { (0..56).map(round).collect() } else { Vec::new() },
            reference: stats(125.0, 6.8, 5.3, 0.6, 213),
            reference_scale: 1.0,
            tested_msaa: 4,
            memory: Memory { bandwidth_gbs: 38.0 / slower, latency_ns: 92.0 * slower, ..Default::default() },
            gpu_timed: true,
            ..Default::default()
        }
    }

    /// Frames of it, so many seconds after the first of them, the input's events with them.
    fn shown(ending: &mut Ending, ctx: &egui::Context, at: f64, events: Vec<Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0))), time: Some(at), max_texture_side: Some(8192), events, ..Default::default() };
        ctx.run_ui(input, |ui| ending.draw(ui.ctx())).drop_without_applying_deltas();
    }

    fn key(key: egui::Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        ctx
    }

    /// Its word: the computer's class; after a stress test whether it kept its pace.
    #[test]
    fn it_has_its_word() {
        let word = |mode, slower, tiring| Ending::new(report(mode, slower, tiring)).word();
        assert_eq!(word(Mode::Full, 4.0, 0.0), (Tier::Hammer.name(), true));
        assert_eq!(word(Mode::Quick, 0.8, 0.0), (Tier::Krogoth.name(), true));
        assert_eq!(word(Mode::Stress, 1.0, 0.01), ("STEADY", true));
        assert_eq!(word(Mode::Stress, 1.0, 0.12), ("SLOWED DOWN", false));
        // (Stopped by the clock before it had rounds enough to compare.)
        let mut short = report(Mode::Stress, 1.0, 0.0);
        short.rounds.truncate(1);
        assert_eq!(Ending::new(short).word(), ("STRESS TEST", true));
    }

    /// Where nobody is there the way on is taken by itself; with somebody there it is theirs to take.
    #[test]
    fn it_goes_on_by_itself_where_nobody_is_there() {
        let (ctx, mut ending) = (context(), Ending::new(report(Mode::Quick, 1.0, 0.0)));
        let over = f64::from(show::WHOLE + STAYS);
        for at in [0.0, 1.0, 3.0, 7.0, over - 0.1] {
            shown(&mut ending, &ctx, at, Vec::new());
            assert!(!ending.closes, "{at}");
        }
        assert!(ending.walled && ending.lit);
        shown(&mut ending, &ctx, over + 0.1, Vec::new());
        assert!(ending.closes);

        let (ctx, mut ending) = (context(), Ending::new(report(Mode::Quick, 1.0, 0.0)));
        shown(&mut ending, &ctx, 0.0, Vec::new());
        shown(&mut ending, &ctx, 9.0, vec![Event::PointerMoved(pos2(300.0, 200.0))]);
        shown(&mut ending, &ctx, over + 60.0, Vec::new());
        assert!(!ending.closes, "they are reading");
        shown(&mut ending, &ctx, over + 61.0, vec![key(egui::Key::Enter)]);
        assert!(ending.closes);
    }

    /// A key goes straight on to the page, the next one from there; the last keys of the run do neither.
    #[test]
    fn a_key_goes_straight_on() {
        let (ctx, mut ending) = (context(), Ending::new(report(Mode::Full, 1.0, 0.0)));
        shown(&mut ending, &ctx, 0.0, Vec::new());
        shown(&mut ending, &ctx, 0.3, vec![key(egui::Key::Space)]);
        assert!(!ending.walled);
        shown(&mut ending, &ctx, 1.5, vec![key(egui::Key::Enter)]);
        assert!(ending.walled && ending.lit && !ending.closes);
        shown(&mut ending, &ctx, 1.6, vec![key(egui::Key::Enter)]);
        assert!(!ending.closes, "the same press, held");
        let up = Event::Key { key: egui::Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE };
        shown(&mut ending, &ctx, 2.9, vec![up]);
        shown(&mut ending, &ctx, 3.0, vec![key(egui::Key::Enter)]);
        assert!(ending.closes);
    }

    /// It is drawn whatever a report holds: of a slow computer that did not reach the war's end, of an empty one.
    #[test]
    fn it_is_drawn_whatever_was_found() {
        let ctx = context();
        let mut empty = report(Mode::Quick, 1.0, 0.0);
        (empty.war, empty.levels, empty.reference, empty.memory) = Default::default();
        for report in [report(Mode::Full, 3.0, 0.0), report(Mode::Stress, 1.0, 0.2), empty, Report::default(), Report { mode: Mode::Stress, ..Default::default() }] {
            let mut ending = Ending::new(report);
            for at in [0.0, 1.0, 2.6, 4.0, 8.0] {
                shown(&mut ending, &ctx, at, Vec::new());
            }
            assert!(ending.lit);
        }
    }

    /// It at some moments, for the eyes (`TA_LOOK_OUT=<dir>`, `TA_LOOK_UNDER=<a picture of a battle>`, `--ignored`).
    #[test]
    #[ignore = "pictures to look at"]
    fn the_ending() {
        let out = std::path::PathBuf::from(std::env::var("TA_LOOK_OUT").expect("TA_LOOK_OUT=<dir>"));
        let under = std::env::var("TA_LOOK_UNDER").ok().map(|path| {
            let image = image::open(path).expect("the picture").to_rgba8();
            egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw())
        });
        let (large, small) = ((vec2(1280.0, 720.0), 1.5), (vec2(1067.0, 600.0), 1.2));
        let shots = [
            ("word", report(Mode::Full, 0.97, 0.0), 1.9, large),
            ("whole", report(Mode::Full, 0.97, 0.0), 9.0, large),
            ("climbing", report(Mode::Full, 0.97, 0.0), 4.3, large),
            ("slow", report(Mode::Quick, 3.4, 0.0), 9.0, large),
            ("small", report(Mode::Quick, 1.6, 0.0), 9.0, small),
            ("steady", report(Mode::Stress, 1.0, 0.012), 9.0, large),
            ("slowed", report(Mode::Stress, 1.0, 0.13), 9.0, large),
        ];
        std::thread::scope(|scope| {
            for (name, report, at, (size, scale)) in shots {
                let (out, under) = (out.join(format!("ending_{name}.png")), under.clone());
                scope.spawn(move || {
                    let mut ending = Ending::new(report);
                    ending.held = Some(at);
                    let (mut texture, mut frame) = (None, 0);
                    let picture = ta_ui::raster::page(size, scale, None, |ui| {
                        if let Some(under) = &under {
                            let texture = texture.get_or_insert_with(|| ui.ctx().load_texture("under", under.clone(), Default::default()));
                            ui.painter().image(texture.id(), Rect::from_min_size(pos2(0.0, 0.0), size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        ending.draw(ui.ctx());
                        // (Its word is made on a thread of its own, its medal on others.)
                        std::thread::sleep(std::time::Duration::from_millis(if frame == 0 { 4000 } else { 300 }));
                        frame += 1;
                    });
                    let [wide, high] = picture.size;
                    let raw: Vec<u8> = picture.pixels.iter().flat_map(|p| p.to_array()).collect();
                    image::RgbaImage::from_raw(wide as u32, high as u32, raw).unwrap().save(out).unwrap();
                });
            }
        });
    }
}
