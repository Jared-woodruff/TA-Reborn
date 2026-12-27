//! What hangs under the Play page's great screen, by two short conduits: one thing at a time, what matters most
//! first. After a game that went wrong, what else there is to try, and what goes with a report (the great screen
//! says what happened, and beside it is the battle it was fighting); on the first start, how the game was set up for
//! this computer; after an update, what is new. Put away, it draws up out of the way, and what waits comes down in
//! its place.

use egui::emath::GuiRounding as _;
use egui::{Align, Context, Galley, Id, Layout, Pos2, Rect, Response, RichText, Ui, UiBuilder, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::motion;
use ta_ui::steel::{Lamp, Piece, Works};

use super::play::{MEASURE, WayBack};
use super::ready_plan::Plan;
use crate::app::{Action, LauncherApp};
use crate::launch::GameState;
use crate::theme::*;
use crate::widgets::{self, ActionButton, Glyph};

/// What hangs there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hangs {
    WentWrong,
    SetUp,
    News,
}

/// A page lower than this has its strip on one line, and stands closer.
pub(super) const LOW: f32 = 470.0;

/// The buttons' height, and the room the lamps at the strip's head and the cross at its end take.
const TALL: f32 = 28.0;
const LAMPS: f32 = 19.0 + 11.0;
const CROSS: f32 = 26.0;

/// How far from either end of what it hangs from the conduits are that hold it, at the steel's weight 1.
pub(super) const HANGER: f32 = 36.0;

impl LauncherApp {
    /// What there is to hang there, what matters most first; nothing while the great screen is coming down from
    /// the page that found the game.
    pub(super) fn to_hang(&self) -> Option<Hangs> {
        if self.start.landed().is_some() {
            None
        } else if self.outcome().is_some() {
            Some(Hangs::WentWrong)
        } else if self.first_run.is_some() {
            Some(Hangs::SetUp)
        } else {
            self.news.as_ref().map(|_| Hangs::News)
        }
    }

    /// What hangs there, and how far it is down (0 to 1): drawn up out of the way once it is put away,
    /// before the next comes down.
    fn hanging(&self, ctx: &Context) -> (Option<Hangs>, f32) {
        let (id, wanted) = (Id::new("launcher_strip"), self.to_hang());
        let mut hangs = ctx.data(|d| d.get_temp::<Option<Hangs>>(id)).unwrap_or(wanted);
        let open = motion::glide(ctx, id.with("open"), if hangs.is_some() && hangs == wanted { 1.0 } else { 0.0 }, 0.22);
        if hangs != wanted && open <= 0.0 {
            hangs = wanted;
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(id, hangs));
        (hangs, open)
    }

    /// How far the strip is down (0 to 1).
    #[cfg(test)]
    fn strip_open(&self, ctx: &Context) -> f32 {
        self.hanging(ctx).1
    }

    /// How tall what hangs there is, as it was last set, and how far it is down (0 to 1): the great screen makes room
    /// for it.
    pub(super) fn strip_room(&self, ctx: &Context) -> (f32, f32) {
        let (hangs, open) = self.hanging(ctx);
        if hangs.is_none() || open <= 0.0 { return (0.0, 0.0); }
        (ctx.data(|d| d.get_temp(Id::new("launcher_strip_height"))).unwrap_or(TALL + 16.0), open)
    }

    /// What hangs there, where the first screen (its upper left at `at`) has the room for it.
    pub(super) fn hung_strip(&mut self, ui: &mut Ui, at: Pos2, plan: &Plan) {
        let (hangs, open) = self.hanging(ui.ctx());
        let Some(hangs) = hangs.filter(|_| open > 0.0) else { return };
        let low = ui.clip_rect().height() < LOW;
        let kept = Id::new("launcher_strip_height");
        let (whole, _) = self.strip_room(ui.ctx());
        let top = at + vec2(0.0, plan.hangs);
        let frame = Rect::from_min_size(top, vec2(plan.size().x, whole * open)).round_ui();
        let pad = if low { vec2(12.0, 6.0) } else { vec2(16.0, 9.0) };
        let light = if hangs == Hangs::WentWrong { Lamp::Red } else { Lamp::Green };

        // Its frame, and what it hangs by.
        let mut works = Works::new(ui.ctx(), plan.weight);
        let from = plan.hung_from();
        for x in [from.min + HANGER * plan.weight, from.max - HANGER * plan.weight] {
            let x = (at.x + x).round_ui();
            works.conduit(pos2(x, at.y + plan.foot_line()), pos2(x, frame.min.y + 5.0));
            works.put(Piece::SleeveV, pos2(x, frame.min.y - 2.0));
        }
        works.of(frame).glass(frame.shrink(3.0), INSET);
        works.slim(frame);
        ui.painter().add(works.done());

        if self.to_hang() == Some(hangs) {
            let room = Rect::from_min_size(top + pad, vec2(frame.width() - 2.0 * pad.x, 1.0));
            // (By a name of its own: what is over it shows more or less as it comes down.)
            let mut ui = ui.new_child(UiBuilder::new().id(Id::new(("launcher_strip_part", hangs as u8))).max_rect(room).layout(Layout::top_down(Align::Min)));
            // (Coming down, what it says comes up in it.)
            if open < 1.0 {
                ui.set_clip_rect(ui.clip_rect().intersect(frame.shrink(4.0)));
                ui.multiply_opacity(motion::smooth((open - 0.35) / 0.65));
            }
            match hangs {
                Hangs::WentWrong => self.went_wrong_bay(&mut ui, light),
                Hangs::SetUp => self.set_up_bay(&mut ui, low, light),
                Hangs::News => self.news_bay(&mut ui, low, light),
            }
            let height = (ui.min_rect().height() + 2.0 * pad.y).round();
            if (height - whole).abs() > 0.5 {
                // (What is under it goes by how tall it is: laid out again at once.)
                ui.ctx().data_mut(|d| d.insert_temp(kept, height));
                ui.ctx().request_discard("what hangs under the great screen is as tall as what it says");
            }
        }
    }

    /// After an update: what is new, with WHAT'S NEW beside it.
    fn news_bay(&mut self, ui: &mut Ui, low: bool, light: Lamp) {
        let Some(release) = self.news.clone() else { return };
        let summary = if ta_ui::i18n::language().is_empty() && !release.summary.is_empty() { release.summary.as_str() } else { t("TA Reborn has been updated. The changelog tells what is new in this version.") };
        let heading = tf("UPDATED TO v{version}", &[("version", &release.version)]);
        let more = [(n("WHAT'S NEW"), n("Everything this version brings"))];
        let (pressed, away) = row(ui, light, heading, summary, None, &more, low);
        if pressed == Some(0) {
            self.open_whats_new();
        }
        if away || pressed.is_some() {
            self.news = None;
            self.config.launcher.seen_version = env!("CARGO_PKG_VERSION").to_string();
        }
    }

    /// The first start: how it set the game up, and what for.
    fn set_up_bay(&mut self, ui: &mut Ui, low: bool, light: Lamp) {
        let Some(first) = &self.first_run else { return };
        let (w, h) = first.size;
        // ("HIGH" in a sentence: "High".)
        let level: String = t(first.level.label()).chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_lowercase().next().unwrap_or(c) }).collect();
        let mut words = tf("{level} graphics, {width} × {height}, full screen. They are yours to change in Settings.", &[("level", &level), ("width", &w), ("height", &h)]);
        if let Some(language) = &first.language {
            let menus = if cfg!(windows) { tf("The menus are in {language}, as Windows is.", &[("language", language)]) }
                else { tf("The menus are in {language}, this computer's language.", &[("language", language)]) };
            words = format!("{words} {menus}");
        }
        let computer = first.computer.summary_in(|threads| tf("{n} threads", &[("n", &threads)]), |gb| tf("{gb} GB", &[("gb", &gb)]));
        let tip = if computer.is_empty() { words.clone() } else { format!("{computer}\n{words}") };
        // (OPTIMISE FOR THIS PC, which is with the graphics as well, where it leaves the words room.)
        let (pressed, away) = row(ui, light, t("SET UP FOR THIS COMPUTER").to_string(), &words, Some(tip), &super::benchmark::FIRST_RUN, low);
        match pressed {
            Some(0) => {
                // (The graphics it set, which the strip is about.)
                self.page = crate::app::Page::Settings;
                self.settings_view.open(ta_ui::settings::Category::Graphics);
            }
            Some(_) => self.open_optimise(),
            None => {}
        }
        if away || pressed.is_some() {
            self.first_run = None;
        }
    }

    /// After a game that went wrong: what else there is to try than the battles beside the great screen, and at its
    /// end what goes with a report.
    fn went_wrong_bay(&mut self, ui: &mut Ui, light: Lamp) {
        let Some(wrong) = self.wrong() else { return };
        let ways: Vec<WayBack> = self.ways_back_in().into_iter().filter(|way| !self.under_play(way)).collect();
        // (Mods that cannot be loaded together: where to put them right.)
        let mods = wrong.crash.is_none() && self.load_order_broken();
        let (narrow, first) = (ui.available_width() < 540.0, ways.is_empty() && !mods);
        let button = |label| ActionButton::secondary(label).height(TALL);
        let wide = |ui: &Ui, label| button(label).width_in(ui) + space::S;
        const ORDER: &str = n("LOAD ORDER");
        const OTHERS: &str = n("MORE…");
        // (The report is at the end of the row; the ways beside it, as many as there is the room for. The
        // rest are in a menu, so that it stays one row; in a narrow window, one under another.)
        let room = ui.available_width() - LAMPS - CROSS - space::L - if narrow || first { 0.0 } else { wide(ui, wrong.report()) };
        let took: f32 = ways.iter().map(|way| wide(ui, way.button().0)).sum::<f32>() + if mods { wide(ui, ORDER) } else { 0.0 };
        let mut shown = ways.len();
        if !narrow && took - space::S > room {
            let mut left = room - wide(ui, OTHERS) - if mods { wide(ui, ORDER) } else { 0.0 };
            shown = ways.iter().take_while(|way| { left -= wide(ui, way.button().0); left >= -space::S }).count();
        }
        let (mut chosen, mut away, mut order) = (None, false, false);
        ui.spacing_mut().item_spacing = vec2(space::S, space::S);
        ui.horizontal_top(|ui| {
            lamps(ui, light);
            ui.allocate_ui_with_layout(vec2(room, TALL), Layout::left_to_right(Align::Min).with_main_wrap(narrow), |ui| {
                ui.set_max_width(room);
                if first {
                    self.report_menu(ui, &wrong);
                }
                if mods {
                    order = ui.add(button(ORDER)).hover_tip(t("The mods that are on, in the order they load: what is wrong is shown there, with what puts it right")).clicked();
                }
                for way in &ways[..shown] {
                    let (label, tip) = way.button();
                    if ui.add(button(label)).hover_tip(tip).clicked() {
                        chosen = Some(way.clone());
                    }
                }
                if shown < ways.len() {
                    egui::Popup::menu(&ui.add(button(OTHERS))).show(|ui| {
                        ui.spacing_mut().item_spacing.y = space::XS;
                        for way in &ways[shown..] {
                            let (label, tip) = way.button();
                            if ui.button(t(label)).hover_tip(tip).clicked() {
                                chosen = Some(way.clone());
                            }
                        }
                    });
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                away = widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked();
                if !narrow && !first {
                    self.report_menu(ui, &wrong);
                }
            });
        });
        if narrow && !first {
            self.report_menu(ui, &wrong);
        }
        if order {
            self.show_load_order();
        }
        if let Some(way) = chosen {
            self.take_way_back(way);
        }
        if away {
            self.game = GameState::Idle;
            ui.ctx().request_repaint();
        }
    }

    /// REPORT A PROBLEM: the crash's report, its details to paste and the game's log, and the project's
    /// page to tell of it on.
    fn report_menu(&mut self, ui: &mut Ui, wrong: &Wrong) {
        let issues = format!("{}/issues/new", crate::app::PROJECT_URL);
        let away = t("Tell us what happened on the project's page (copy the details first)");
        let button = ui.add(ActionButton::secondary(wrong.report()).height(TALL));
        if !wrong.kept() {
            if button.hover_tip(away).clicked() {
                self.push(Action::OpenUrl(issues));
            }
            return;
        }
        egui::Popup::menu(&button).align(egui::emath::RectAlign::BOTTOM_END).show(|ui| {
            ui.set_max_width(300.0);
            ui.spacing_mut().item_spacing.y = space::XS;
            if let Some(crash) = &wrong.crash {
                ui.add(egui::Label::new(RichText::new(t("Its crash report has what is needed to look into it: please include it if you report the problem.")).size(12.5).color(STEEL)).wrap());
                ui.add_space(space::XS);
                if ui.button(t("OPEN CRASH REPORT")).clicked() {
                    self.push(Action::OpenPath(crash.report.clone()));
                }
                if ui.button(t("COPY DETAILS")).hover_tip(t("The version and the crash, to paste into a report")).clicked() {
                    let log = wrong.log.as_ref().map_or(String::new(), |log| format!("\n{}", log.display()));
                    self.push(Action::Copy(format!("TA Reborn {}\n{}\n{}{log}", crate::version_label(), crash.message, crash.report.display())));
                }
            }
            if let Some(log) = &wrong.log
                && ui.button(t("OPEN GAME LOG")).clicked()
            {
                self.push(Action::OpenPath(log.clone()));
            }
            if ui.button(t("REPORT A PROBLEM ↗")).hover_tip(away).clicked() {
                self.push(Action::OpenUrl(issues));
            }
        });
    }
}

/// How the last game went wrong: what the page says of it, and what goes with a report.
pub(super) struct Wrong {
    pub words: String,
    /// What the game itself said of why: its crash's, or the last error in its log.
    pub said: Option<String>,
    pub log: Option<std::path::PathBuf>,
    pub crash: Option<crate::launch::Crash>,
}

impl Wrong {
    /// Whether there is anything of it to look at, or to send: a report's button opens a menu then.
    fn kept(&self) -> bool {
        self.crash.is_some() || self.log.is_some()
    }

    /// That button's label (marked for translation).
    fn report(&self) -> &'static str {
        if self.kept() { n("REPORT A PROBLEM…") } else { n("REPORT A PROBLEM ↗") }
    }
}

/// The lamps at a strip's head, in the room of a button's height.
fn lamps(ui: &mut Ui, light: Lamp) {
    let (rect, _) = ui.allocate_exact_size(vec2(LAMPS - ui.spacing().item_spacing.x, TALL), egui::Sense::hover());
    let mut works = Works::new(ui.ctx(), 1.0);
    works.lamps(Rect::from_min_size(pos2(rect.min.x, rect.center().y - 7.5), vec2(19.0, 15.0)).round_ui(), 3, 3.0, light);
    ui.painter().add(works.done());
}

/// What a strip says in a row: its lamps (`light`), its `heading` and after it as much of the `summary` as
/// fits two lines (one where the page is `low`), cut at a sentence or a clause, with a `tip`; at its right
/// the `actions` (a button's label, and what it does), those past the first only where they leave the words
/// whole, and the cross. In a narrow window the words under the heading, and the buttons under them. Which
/// was pressed, and whether it was put away.
fn row(ui: &mut Ui, light: Lamp, heading: String, summary: &str, tip: Option<String>, actions: &[(&'static str, &'static str)], low: bool) -> (Option<usize>, bool) {
    let title = RichText::new(&heading).font(strong(13.0)).color(CREAM_BRIGHT);
    let lay = |ui: &Ui, words: &str, inline: bool, width: f32| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width.max(1.0);
        if inline {
            title.clone().append_to(&mut job, ui.style(), egui::FontSelection::Default, Align::Center);
        }
        let body = egui::TextFormat { valign: Align::Center, ..egui::TextFormat::simple(egui::TextStyle::Body.resolve(ui.style()), TEXT) };
        job.append(words, if inline { 12.0 } else { 0.0 }, body);
        ui.painter().layout_job(job)
    };
    let rows = if low { 1 } else { 2 };
    let said = |ui: &Ui, inline: bool, width: f32| -> std::sync::Arc<Galley> {
        lay(ui, &crate::news::cut(summary, |words| lay(ui, words, inline, width).rows.len() <= rows), inline, width)
    };
    let button = |label| ActionButton::secondary(label).height(TALL);
    let widths: Vec<f32> = actions.iter().map(|&(label, _)| button(label).width_in(ui)).collect();
    let (mut pressed, mut away) = (None, false);
    let cross = |ui: &mut Ui| widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked();
    let tipped = |response: Response| if let Some(tip) = &tip { response.hover_tip(tip) } else { response };
    let room = ui.available_width();
    if room >= 540.0 {
        let take = |count: usize| widths[..count].iter().map(|wide| wide + space::S).sum::<f32>() + CROSS;
        let across = |count: usize| (room - LAMPS - space::XL - take(count)).min(MEASURE);
        let whole = |count: usize| across(count) > 0.0 && lay(ui, summary, true, across(count)).rows.len() <= rows;
        let count = (1..=actions.len()).rev().find(|&count| count == 1 || whole(count)).unwrap_or(0);
        let words = said(ui, true, across(count));
        let size = vec2(room, words.size().y.max(TALL));
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(size);
            ui.spacing_mut().item_spacing.x = 0.0;
            lamps(ui, light);
            tipped(ui.add(egui::Label::new(words)));
            ui.add_space((ui.available_width() - take(count)).max(0.0));
            for (k, &(label, tip)) in actions[..count].iter().enumerate() {
                if ui.add(button(label)).hover_tip(t(tip)).clicked() {
                    pressed = Some(k);
                }
                ui.add_space(space::S);
            }
            away = cross(ui);
        });
    } else {
        ui.spacing_mut().item_spacing.y = space::S;
        ui.horizontal(|ui| {
            lamps(ui, light);
            ui.label(title.clone());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| away = cross(ui));
        });
        tipped(ui.add(egui::Label::new(said(ui, false, room.min(MEASURE)))));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            for (k, &(label, tip)) in actions.iter().enumerate() {
                if ui.add(button(label)).hover_tip(t(tip)).clicked() {
                    pressed = Some(k);
                }
            }
        });
    }
    (pressed, away)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::driven::Driven;
    use crate::battles::Record;
    use crate::launch::Crash;
    use std::time::{Duration, SystemTime};

    fn first_run() -> crate::app::FirstRun {
        let computer = ta_config::hardware::Hardware { gpu: "Test GPU".into(), threads: 8, ..Default::default() };
        crate::app::FirstRun { computer, level: ta_config::Preset::High, size: (1920, 1080), language: None }
    }

    fn news() -> crate::news::Release {
        crate::news::Release { version: "9.9.9".into(), date: String::new(), summary: "Buildings can be planned over trees.".into() }
    }

    /// A game that crashed; with its autosave and its replay there where `kept`.
    fn crash(launcher: &mut Driven, kept: bool) {
        let root = launcher.root.clone();
        let started = SystemTime::now() - Duration::from_secs(900);
        let record = |name: &str, autosave| Record { path: root.join(name), title: "Coast To Coast — ARM".into(), length: 600, when: started + Duration::from_secs(600), autosave, playable: true, current: true, mods: None };
        launcher.app.battles.save = kept.then(|| record("autosave.tasav", true));
        launcher.app.battles.replay = kept.then(|| record("crashed.tarep", false));
        let crash = Crash { report: root.join("crash.txt"), message: "boom".into(), replay: Some(root.join("crashed.tarep")) };
        launcher.app.game = GameState::Exited { code: Some(101), success: false, ran_for: Duration::from_secs(754), started, log: Some(root.join("game.log")), crash: Some(crash), error: None, api: None };
    }

    fn launcher(name: &str) -> Driven {
        let (mut launcher, _, _) = Driven::new(name, &["Commander"], vec2(1120.0, 720.0));
        launcher.with_a_game();
        launcher.app.has_fought();
        launcher
    }

    /// One thing hangs there at a time, what matters most first: a game that went wrong, then how
    /// the first start set the game up, then the news; each put away by its cross, the next then in its
    /// place. Nothing is lost by waiting.
    #[test]
    fn one_thing_hangs_at_a_time() {
        let mut launcher = launcher("one_thing");
        assert_eq!(launcher.app.to_hang(), None);
        launcher.app.news = Some(news());
        launcher.app.first_run = Some(first_run());
        crash(&mut launcher, false);
        launcher.settle();
        let shown = |launcher: &Driven| [
            launcher.named("REPORT A PROBLEM…").is_some(),
            launcher.words.iter().any(|word| word.text.contains("SET UP FOR THIS COMPUTER")),
            launcher.words.iter().any(|word| word.text.contains("UPDATED TO v9.9.9")),
        ];
        assert_eq!(shown(&launcher), [true, false, false]);
        launcher.click("Close");
        launcher.settle();
        assert!(matches!(launcher.app.game, GameState::Idle));
        assert_eq!(shown(&launcher), [false, true, false]);
        launcher.click("Close");
        launcher.settle();
        assert!(launcher.app.first_run.is_none());
        assert_eq!(shown(&launcher), [false, false, true]);
        launcher.click("Close");
        launcher.settle();
        assert!(launcher.app.news.is_none());
        assert_eq!(shown(&launcher), [false; 3]);
        assert_eq!(launcher.app.strip_open(&launcher.ctx), 0.0);
        launcher.done();
    }

    /// Put away, what hangs there draws up behind the banner before the next comes down, a frame at a time
    /// and no more: the page never jumps, and never shows both.
    #[test]
    fn what_is_put_away_draws_up_before_the_next_comes_down() {
        let mut launcher = launcher("draws_up");
        launcher.app.news = Some(news());
        launcher.app.first_run = Some(first_run());
        launcher.settle();
        launcher.app.config.gameplay.reduced_motion = false;
        launcher.wait(1.0);
        launcher.settle();
        let top = |launcher: &Driven| launcher.named("SKIRMISH").expect("the posters").rect.top();
        let (down, mut last, mut least) = (top(&launcher), top(&launcher), 1.0_f32);
        launcher.app.first_run = None;
        let mut came = None;
        for frame in 0..60 {
            launcher.frame(Vec::new());
            let (at, open) = (top(&launcher), launcher.app.strip_open(&launcher.ctx));
            assert!((at - last).abs() < 24.0, "the page jumped {} in frame {frame}", at - last);
            (last, least) = (at, least.min(open));
            let told = |words: &str| launcher.words.iter().any(|word| word.text.contains(words) && word.seen.is_positive());
            assert!(!(told("SET UP FOR THIS COMPUTER") && told("UPDATED TO")), "both at once");
            if told("UPDATED TO") { came.get_or_insert(frame); }
        }
        assert_eq!(least, 0.0);
        assert!(came.is_some_and(|frame| (12..40).contains(&frame)), "{came:?}");
        assert!((top(&launcher) - down).abs() < 30.0);
        launcher.done();
    }

    /// What has the keyboard's focus keeps it, a way into the game or a button further down, as something comes
    /// to hang from the banner and goes again, and as a new version's card comes between that and the page.
    /// (The controls of a page are told apart by their place on it.)
    #[test]
    fn the_keys_stay_where_they_are_as_something_comes_and_goes() {
        let mut launcher = launcher("strip_keys");
        launcher.app.config.gameplay.reduced_motion = false;
        let release = || crate::update::Release { version: "v9.9.9".into(), title: "TA Reborn 9.9.9".into(), notes: "New.".into(), ..Default::default() };
        for (pixels, scale) in [(vec2(1120.0, 720.0), 1.0), (vec2(940.0, 600.0), 1.0), (vec2(1920.0, 1080.0), 2.0)] {
            (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
            for _ in 0..3 { launcher.settle(); }
            // (What hangs there keeps them too, as the banner makes room for it.)
            launcher.app.news = Some(news());
            for n in 0..40 {
                launcher.frame(Vec::new());
                if n == 6 { launcher.focus_on("WHAT'S NEW"); }
                assert!(n < 6 || launcher.focused().as_deref() == Some("WHAT'S NEW"), "{n} at {pixels:?} x{scale}");
            }
            launcher.app.news = None;
            for _ in 0..40 { launcher.frame(Vec::new()); }
            for name in ["CONQUEST", "OPEN FOLDER"] {
                launcher.focus_on(name);
                // (All the way down, and up.)
                let stays = |after: &str, launcher: &mut Driven| for _ in 0..40 {
                    launcher.frame(Vec::new());
                    assert_eq!(launcher.focused().as_deref(), Some(name), "{after} at {pixels:?} x{scale}");
                };
                launcher.app.news = Some(news());
                stays("the news has come", &mut launcher);
                launcher.app.update = crate::update::UpdateState::Available(release());
                stays("a new version is out", &mut launcher);
                launcher.app.game = GameState::Failed("ta-reborn.exe was not found".into());
                stays("the game did not start", &mut launcher);
                (launcher.app.game, launcher.app.news) = (GameState::Idle, None);
                launcher.app.update = crate::update::UpdateState::UpToDate;
                stays("all of it is gone", &mut launcher);
            }
        }
        launcher.done();
    }

    /// Everything there is to try after a crash is offered once, whatever the window's size: its battles under
    /// Play, or where there is no room for them there, on the strip with the rest.
    #[test]
    fn each_way_back_in_is_offered_once() {
        let mut launcher = launcher("offered_once");
        launcher.app.config.mods.enabled = vec!["gone".into()];
        crash(&mut launcher, true);
        for (pixels, scale) in [(vec2(1120.0, 720.0), 1.0), (vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(940.0, 600.0), 2.0), (vec2(2560.0, 1440.0), 1.0)] {
            (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
            for _ in 0..3 { launcher.settle(); }
            let names: Vec<&str> = launcher.spoken.iter().filter(|control| control.role == egui::accesskit::Role::Button).map(|control| control.name.as_str()).collect();
            let ways = launcher.app.ways_back_in();
            let (under, hang): (Vec<_>, Vec<_>) = ways.iter().partition(|way| launcher.app.under_play(way));
            let mut names: Vec<String> = names.into_iter().map(str::to_string).collect();
            // (What the row has no room for is in the menu at its end.)
            if names.iter().any(|name| name == "MORE…") {
                launcher.click("MORE…");
                launcher.settle();
                names.extend(launcher.spoken.iter().filter(|control| control.role == egui::accesskit::Role::Button).map(|control| control.name.clone()).filter(|name| !names.contains(name)).collect::<Vec<_>>());
                launcher.click_at(pos2(300.0, 150.0) / scale);
            }
            for way in &hang {
                assert_eq!(names.iter().filter(|name| *name == way.button().0).count(), 1, "{way:?} at {pixels:?} x{scale}: {names:?}");
            }
            // (Those under Play are its tiles, by the battle's name: not on the strip as well.)
            for way in &under {
                assert!(!names.iter().any(|name| name == way.button().0), "{way:?} at {pixels:?} x{scale}: {names:?}");
            }
            assert_eq!(names.iter().filter(|name| *name == "REPORT A PROBLEM…").count(), 1);
            // (One row, wherever there is the width for one.)
            let (first, last) = (launcher.named("REPORT A PROBLEM…").unwrap().rect, launcher.named("SKIRMISH").unwrap().rect);
            assert!(scale > 1.0 || last.top() - first.bottom() < 90.0, "at {pixels:?} x{scale}: {first:?} {last:?}");
        }
        launcher.done();
    }

    /// REPORT A PROBLEM has the crash's report, its details to paste and the game's log with it; a start that
    /// was refused has none of them, and goes to the project's page at once.
    #[test]
    fn a_report_has_what_there_is_of_the_crash() {
        let mut launcher = launcher("report");
        crash(&mut launcher, false);
        launcher.settle();
        launcher.click("REPORT A PROBLEM…");
        launcher.settle();
        for name in ["OPEN CRASH REPORT", "COPY DETAILS", "OPEN GAME LOG", "REPORT A PROBLEM ↗"] {
            assert!(launcher.named(name).is_some(), "{name}");
        }
        launcher.click_at(pos2(300.0, 200.0));
        launcher.settle();
        assert!(launcher.named("COPY DETAILS").is_none(), "closed again");
        launcher.app.game = GameState::Failed("ta-reborn.exe was not found".into());
        launcher.settle();
        assert!(launcher.named("REPORT A PROBLEM…").is_none() && launcher.named("REPORT A PROBLEM ↗").is_some());
        launcher.done();
    }
}
