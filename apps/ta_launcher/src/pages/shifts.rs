//! Who wrote TA Reborn's code and who checked it, model by model: what a press on DEVELOPMENT or QUALITY ASSURANCE opens on
//! the About page. A conduit stands in the middle, the project's time: its first line of code at the foot, today at the
//! head, and on it every release as the changelog has them. On either side stand a model's lamps, for as long as it was
//! at work, and beside them its name, when that was and what came of it. As it opens the lamps come on from the foot up.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{Align, Color32, Context, FontId, Galley, Id, Painter, Rect, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::credits::{SHIFTS, Shift, day_of};
use ta_ui::i18n::{n, t, tf, upper};
use ta_ui::panel::{Exit, Panel};
use ta_ui::steel::{self, Lamp, Piece, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use crate::app::LauncherApp;
use crate::launch;
use crate::theme::*;
use crate::widgets;

/// What stands on either side of the conduit: the roles, as the credits have them.
const SIDES: [&str; 2] = [n("DEVELOPMENT"), n("QUALITY ASSURANCE")];

/// What it tells of: the line under its title, and the hint of what opens it.
pub(super) const ABOUT: &str = n("The AI models that have written TA Reborn's code and checked it, each in its time");

/// How long the lamps take from the foot to the head, and what comes before (seconds).
const CLIMBS: f32 = 1.5;
const BEGINS: f32 = 0.15;

/// The conduit's weight; and from its middle, how far off the lamps begin and end, and the words begin.
const WEIGHT: f32 = 0.86;
const LAMPS: [f32; 2] = [13.0, 25.0];
const WORDS: f32 = 42.0;

/// How tall a day is at least, and the room under a model's words to the next.
const DAY: f32 = 2.4;
const APART: f32 = 14.0;

/// The dialog, while it is open.
#[derive(Default)]
pub(super) struct Shifts {
    open: Option<Open>,
}

struct Open {
    /// When it was first drawn (egui's time).
    since: Option<f64>,
    /// The releases there have been: which, its day, and that as the changelog writes it.
    releases: Vec<(String, i32, String)>,
}

impl Shifts {
    pub(super) fn open(&mut self) {
        let notes = launch::app_dir().and_then(|dir| crate::news::changelog(&dir)).and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
        self.open = Some(Open { since: None, releases: releases_of(&notes) });
    }
}

/// The releases a changelog tells of.
fn releases_of(notes: &str) -> Vec<(String, i32, String)> {
    crate::news::releases(notes).into_iter().filter_map(|(version, date)| Some((version, day_of(&date)?, date))).collect()
}

/// Where the project's days lie on the conduit, from its head: each as tall as the next, but for those since the last
/// change of a model, which have the room at the head between them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale {
    head: f32,
    day: f32,
    /// The day a model came last, and that of the newest release, if that was later.
    last: i32,
    newest: i32,
}

impl Scale {
    /// `sides`: the days the words of each side's models hang from (none: today), and how tall those are; the newest first.
    fn of(sides: &[Vec<(Option<i32>, f32)>; 2], last: i32, newest: i32) -> Scale {
        let under = |side: &[(Option<i32>, f32)], k: usize| side.get(k + 1).and_then(|next| next.0).unwrap_or(0);
        let (mut day, mut head) = (DAY, 44.0f32);
        for side in sides {
            for (k, (at, tall)) in side.iter().enumerate() {
                if let Some(days) = at.map(|at| at - under(side, k)).filter(|days| *days > 0) { day = day.max(tall / days as f32); }
            }
        }
        for side in sides {
            if let Some((None, tall)) = side.first() { head = head.max(tall - (last - under(side, 0)) as f32 * day); }
        }
        Scale { head: head.ceil(), day, last, newest: newest.max(last) }
    }

    fn at(self, day: Option<i32>) -> f32 {
        let Some(day) = day else { return 0.0 };
        let since = (day - self.last) as f32;
        let tall = if since > 0.0 { self.day.min(self.head * 0.8 / (self.newest - self.last) as f32) } else { self.day };
        self.head - since * tall
    }

    fn tall(self) -> f32 { self.at(Some(0)) }
}

/// The day a model's words hang from: the end of its time (none: today), or the one day it was there.
fn hangs(shift: &Shift) -> Option<i32> { if shift.from == shift.until { shift.from } else { shift.until } }

/// A model's words, set for their side.
struct Told {
    shift: &'static Shift,
    name: Arc<Galley>,
    when: Arc<Galley>,
    did: Arc<Galley>,
}

impl Told {
    fn of(ui: &Ui, shift: &'static Shift, room: f32, side: usize) -> Told {
        let halign = if side == 0 { Align::RIGHT } else { Align::LEFT };
        // (Lines of a length: a compact few words by the conduit, none alone on the last.)
        let set = |text: String, font: FontId, colour: Color32, rows: usize| {
            let wide = widgets::balanced_width(ui, &RichText::new(text.as_str()).font(font.clone()), room);
            let mut job = LayoutJob::simple(text, font, colour, wide);
            (job.halign, job.wrap.max_rows) = (halign, rows);
            ui.painter().layout_job(job)
        };
        Told {
            shift,
            name: widgets::fitted_galley(ui, |size| RichText::new(shift.name.to_uppercase()).font(display(size)), 23.0, room, 0.6),
            when: set(format!("{} · {}", shift.maker, t(shift.when)), strong(12.0), STEEL, 2),
            did: set(t(shift.did).to_string(), body(13.5), TEXT, 9),
        }
    }

    fn tall(&self) -> f32 { self.name.size().y + 1.0 + self.when.size().y + 4.0 + self.did.size().y }

    fn paint(&self, painter: &Painter, from: egui::Pos2, side: usize) {
        let x = |galley: &Galley| if side == 0 { from.x - galley.size().x } else { from.x };
        metal::embossed(painter, pos2(x(&self.name), from.y), self.name.clone(), if self.shift.until.is_none() { CREAM_BRIGHT } else { CREAM });
        let y = from.y + self.name.size().y + 1.0;
        painter.galley(pos2(from.x, y), self.when.clone(), STEEL);
        painter.galley(pos2(from.x, y + self.when.size().y + 4.0), self.did.clone(), TEXT);
    }
}

impl LauncherApp {
    /// The dialog, while it is open.
    pub(crate) fn shifts_dialog(&mut self, ctx: &Context) {
        let Some(open) = &mut self.about.shifts.open else { return };
        let now = ctx.input(|i| i.time);
        let since = *open.since.get_or_insert(now);
        let content = ctx.content_rect();
        let panel = Panel::new("MODEL BY MODEL").subtitle(ABOUT).exit(Exit::Close)
            .width((content.width() - 80.0).clamp(1.0, 780.0)).max_height((content.height() - 24.0).max(1.0)).low(content.height() < 700.0);
        // (Told whole in a capture, and to whoever wants nothing to move.)
        let gone = if self.capture.is_some() || motion::reduced(ctx) { 1.0 } else { motion::in_out_cubic(motion::progress(now, since + f64::from(BEGINS), CLIMBS)) };
        let response = ta_ui::panel::modal(ctx, "launcher_shifts", panel, true, |ui| open.show(ui, gone));
        if gone < 1.0 { ctx.request_repaint(); }
        if response.exit { self.about.shifts.open = None; }
    }
}

impl Open {
    /// All of it, the lamps `gone` (0 to 1) of the way up.
    fn show(&self, ui: &mut Ui, gone: f32) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let width = ui.available_width();
        let room = (width / 2.0 - WORDS).max(60.0).floor();
        let sides = [0, 1].map(|side| {
            let mut told: Vec<Told> = SHIFTS.iter().filter(|shift| shift.role == SIDES[side]).map(|shift| Told::of(ui, shift, room, side)).collect();
            told.sort_by_key(|told| std::cmp::Reverse(hangs(told.shift).unwrap_or(i32::MAX)));
            told
        });
        let last = SHIFTS.iter().filter_map(|shift| shift.from).max().unwrap_or(0);
        let newest = self.releases.iter().map(|(_, day, _)| *day).max().unwrap_or(last);
        let scale = Scale::of(&[0, 1].map(|side| sides[side].iter().map(|told| (hangs(told.shift), told.tall() + APART)).collect()), last, newest);

        let heads = SIDES.map(|role| widgets::fitted_galley(ui, |size| RichText::new(upper(t(role))).font(strong(size)), 14.0, room, 0.6));
        let foot = ui.painter().layout_job({
            let mut job = LayoutJob::simple(t("First line of code, 28 September 2026").to_string(), strong(12.0), STEEL, width);
            job.halign = Align::Center;
            job
        });
        // (A day's place on the conduit is level with the middle of a name that hangs from it.)
        let line = sides.iter().flatten().map(|told| told.name.size().y / 2.0).fold(0.0, f32::max).round();
        let (over, under) = (34.0, line + 12.0 + foot.size().y);
        let (rect, _) = ui.allocate_exact_size(vec2(width, over + scale.tall().ceil() + under), Sense::hover());
        let painter = ui.painter().clone();
        let middle = rect.center().x.round();
        let top = rect.min.y + over;
        let on = |day: Option<i32>| (top + line + scale.at(day)).round();
        let bottom = on(Some(0));
        // (How far up the lamps are, and how much there is of what lies from there down to `y`.)
        let front = bottom + 8.0 - (bottom - rect.min.y + 8.0) * gone;
        let there = |y: f32, over: f32| motion::smooth(motion::clamp01((y - front) / over));

        // The conduit, a joint on it where a model came, went, or was for a day.
        let mut works = Works::new(ui.ctx(), WEIGHT);
        works.conduit(pos2(middle, rect.min.y + 12.0), pos2(middle, bottom));
        for (side, told) in sides.iter().enumerate() {
            let out = if side == 0 { -1.0 } else { 1.0 };
            for told in told {
                let y = on(hangs(told.shift));
                works.rib(pos2(middle, y), pos2(middle + out * (WORDS - 8.0), y));
                works.put(Piece::SleeveV, pos2(middle, y));
            }
        }
        works.put(Piece::Node, pos2(middle, bottom));
        // The lamps of each model's time. (Of one whose first day nobody wrote down, going out towards the foot.)
        for (side, told) in sides.iter().enumerate() {
            let x = if side == 0 { [middle - LAMPS[1], middle - LAMPS[0]] } else { [middle + LAMPS[0], middle + LAMPS[1]] };
            for told in told.iter().filter(|told| told.shift.from != told.shift.until) {
                let (from, to) = (on(told.shift.until) + 9.0, on(told.shift.from.or(Some(0))) - 9.0);
                let steady = if told.shift.until.is_none() { 1.0 } else { 0.34 };
                let count = ((to - from + 2.6) / 8.0).floor().max(1.0);
                for k in 0..count as usize {
                    let y = from + (to - from + 2.6) / count * k as f32;
                    let fades = if told.shift.from.is_none() { 1.0 - motion::smooth(k as f32 / count) } else { 1.0 };
                    works.one_lamp(Rect::from_min_max(pos2(x[0], y), pos2(x[1], y + (to - from + 2.6) / count - 2.6)), steady * fades * there(y, 7.0), Lamp::Green);
                }
            }
        }
        // The releases: a light across the conduit for each, a plate for one that began a row of them, and this version's
        // at the head.
        let mut plates = vec![(ui.ctx().content_rect().center(), String::new()); 0];
        for (version, day, _) in &self.releases {
            let y = on(Some(*day));
            let row = version.strip_suffix(".0").filter(|row| row.contains('.'));
            match row {
                Some(row) => plates.push((pos2(middle, y), row.to_string())),
                None => {
                    let half = steel::half(WEIGHT) - 0.6;
                    works.fill(Rect::from_min_max(pos2(middle - half, y - 0.7), pos2(middle + half, y + 0.7)), LIVE_BRIGHT.gamma_multiply(0.95 * there(y, 5.0)));
                }
            }
        }
        plates.push((pos2(middle, rect.min.y + 11.0), crate::update::display_version(env!("CARGO_PKG_VERSION")).trim_start_matches('v').to_string()));
        let plates: Vec<(Rect, Arc<Galley>)> = plates.into_iter().map(|(at, words)| {
            let words = widgets::galley(ui, RichText::new(words).font(strong(13.0)));
            (Rect::from_center_size(at, vec2((words.size().x + 16.0).max(38.0).round(), 20.0)), words)
        }).collect();
        for (plate, _) in &plates { works.plate(*plate); }
        painter.add(works.done());
        for (plate, words) in plates { metal::embossed(&painter, plate.center() - words.size() / 2.0, words, CREAM_BRIGHT); }

        // The words: what each side is, and its models as the lamps come up to them.
        for (side, head) in heads.into_iter().enumerate() {
            let x = if side == 0 { middle - WORDS - head.size().x } else { middle + WORDS };
            metal::embossed(&painter, pos2(x, rect.min.y + 11.0 - head.size().y / 2.0), head, LIVE_BRIGHT);
        }
        for (side, told) in sides.iter().enumerate() {
            for told in told {
                let from = pos2(if side == 0 { middle - WORDS } else { middle + WORDS }, (top + scale.at(hangs(told.shift))).round());
                let mut own = painter.clone();
                own.multiply_opacity(there(from.y + told.tall() * 0.5, 40.0));
                told.paint(&own, from, side);
                let at = Rect::from_min_size(pos2(if side == 0 { from.x - room } else { from.x }, from.y), vec2(room, told.tall()));
                let shift = told.shift;
                ui.interact(at, Id::new(("launcher_shift", shift.name)), Sense::hover())
                    .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}: {}, {}, {}. {}", t(shift.role), shift.name, shift.maker, t(shift.when), t(shift.did))));
            }
        }
        painter.galley(pos2(middle, bottom + 12.0), foot, STEEL);
        // (Which release it is, where the pointer is on one.)
        for (version, day, date) in &self.releases {
            let y = on(Some(*day));
            let tall = if version.ends_with(".0") { 20.0 } else { scale.day.clamp(1.0, 6.0) };
            ui.interact(Rect::from_center_size(pos2(middle, y), vec2(26.0, tall)), Id::new(("launcher_release", version)), Sense::hover()).hover_tip(tf("Release {version}, {date}", &[("version", version), ("date", date)]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Page;
    use crate::app::clear::unclear;
    use crate::app::driven::{Driven, in_every_language};
    use egui::Key;
    use egui::accesskit::Role;
    use ta_ui::credits::TEAM;

    /// The About page's plaque of a role, as a screen reader says it.
    fn plaque(role: &str) -> String {
        let (credit, shift) = (TEAM.iter().find(|credit| credit.role == role).unwrap(), SHIFTS.iter().find(|shift| shift.role == role).unwrap());
        format!("{}, {}", credit.text(), t(shift.when))
    }

    /// What the dialog says of a model.
    fn told(shift: &Shift) -> String { format!("{}: {}, {}, {}. {}", t(shift.role), shift.name, shift.maker, t(shift.when), t(shift.did)) }

    fn is_told(launcher: &Driven, shift: &Shift) -> bool { launcher.spoken.iter().any(|one| one.role == Role::Label && one.name == told(shift)) }

    /// A press on either role opens it, as Enter does: every model is told of, and each release by its number and day under
    /// the pointer; Escape and the cross close it. It comes to rest once its lamps are up.
    #[test]
    fn a_press_on_a_role_tells_of_its_models() {
        let (mut launcher, _, _) = Driven::new("models_told", &["First"], vec2(1280.0, 800.0));
        launcher.app.open_page(Page::About);
        launcher.settle();
        for (role, close) in SIDES.into_iter().zip(["the cross", "Escape"]) {
            assert!(SHIFTS.iter().all(|shift| !is_told(&launcher, shift)));
            launcher.bring(&plaque(role));
            if role == SIDES[0] { launcher.click(&plaque(role)) } else { launcher.focus_on(&plaque(role)); launcher.tap(Key::Enter) }
            launcher.settle();
            for shift in &SHIFTS { assert!(is_told(&launcher, shift), "{role}: {}", shift.name); }
            if close == "Escape" { launcher.tap(Key::Escape) } else { launcher.wait(1.0); launcher.click("Close") }
            launcher.settle();
            assert!(launcher.app.about.shifts.open.is_none(), "{close}");
        }
        // (With its lamps moving, and a release under the pointer.)
        launcher.app.config.gameplay.reduced_motion = false;
        launcher.app.about.open_shifts();
        // (Those of the repository's own changelog: how far from it a test program lies is the build's to say.)
        let notes = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CHANGELOG.md")).unwrap();
        launcher.app.about.shifts.open.as_mut().unwrap().releases = releases_of(&notes);
        launcher.settle();
        launcher.wait(3.0);
        let first = launcher.words.iter().find(|word| word.text == "1.0").expect("the first release").ink.center();
        for _ in 0..3 {
            launcher.frame(vec![egui::Event::PointerMoved(first)]);
            launcher.wait(0.6);
        }
        assert!(launcher.words.iter().any(|word| word.text == "Release 1.0.0, 2026-11-09"), "{:?}", launcher.words.iter().map(|word| &word.text).collect::<Vec<_>>());
        launcher.frame(vec![egui::Event::PointerGone]);
        launcher.rests().unwrap();
        launcher.done();
    }

    /// In every language and window all of it is clear: no words over others, none cut off or short.
    #[test]
    fn its_words_have_their_room_in_every_language() {
        in_every_language("pages::shifts::tests::its_words_have_their_room_in_every_language", || {
            let (mut launcher, _, _) = Driven::new("models_clear", &["First"], vec2(940.0, 600.0));
            launcher.app.open_page(Page::About);
            launcher.app.about.open_shifts();
            let mut wrong = Vec::new();
            for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(1120.0, 720.0), 1.0), (vec2(1280.0, 720.0), 1.25), (vec2(1600.0, 900.0), 1.0), (vec2(2560.0, 1440.0), 1.0)] {
                (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                for _ in 0..3 { launcher.settle(); }
                let mut look = |launcher: &Driven, at: &str| {
                    let desk = launcher.named(t("Close")).and_then(|cross| cross.layer);
                    let at = format!("{at} of {}x{} x{scale}", pixels.x, pixels.y);
                    wrong.extend(unclear(launcher).into_iter().map(|what| format!("{at}: {what}")));
                    wrong.extend(launcher.words.iter().filter(|word| word.short && word.ink.is_positive() && word.layer == desk).map(|word| format!("{at}: {:?} is cut short", word.text)));
                };
                look(&launcher, "the head");
                // (Down at its foot, where it scrolls.)
                let foot = launcher.spoken.iter().find(|one| one.name == told(&SHIFTS[2])).expect("the last model").id;
                launcher.frame(vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action: egui::accesskit::Action::ScrollIntoView, target_tree: egui::accesskit::TreeId::ROOT, target_node: foot, data: None })]);
                launcher.settle();
                look(&launcher, "the foot");
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
            launcher.done();
        });
    }

    /// However long a language's words are, no model's lie over the next one's, and all of them are over the foot; and the
    /// days go one way, those of releases after the last model came too.
    #[test]
    fn every_model_has_its_room() {
        for [a, b, c, d, e] in [[110.0, 110.0, 80.0, 90.0, 90.0], [60.0, 240.0, 40.0, 50.0, 300.0], [400.0, 90.0, 500.0, 20.0, 60.0], [70.0, 70.0, 70.0, 420.0, 70.0]] {
            for newest in [0, 86, 90, 400] {
                let sides = [vec![(None, a), (Some(85), b), (Some(43), c)], vec![(None, d), (Some(74), e)]];
                let scale = Scale::of(&sides, 85, newest);
                for side in &sides {
                    for (k, (at, tall)) in side.iter().enumerate() {
                        let end = side.get(k + 1).map_or(scale.tall(), |next| scale.at(next.0));
                        assert!(scale.at(*at) + tall <= end + 1.5, "{scale:?}: {at:?}, {tall} tall, to {end}");
                    }
                }
                let days: Vec<f32> = (0..=newest.max(85)).map(|day| scale.at(Some(day))).collect();
                assert!(days.windows(2).all(|pair| pair[1] < pair[0]) && *days.last().unwrap() >= 0.0, "{scale:?}: {days:?}");
            }
        }
    }

    /// The models as the credits have them: each of both roles hangs from a day of its own on its side.
    #[test]
    fn every_model_is_on_its_side() {
        for role in SIDES {
            let mut days: Vec<Option<i32>> = SHIFTS.iter().filter(|shift| shift.role == role).map(hangs).collect();
            let count = days.len();
            days.sort();
            days.dedup();
            assert!(days.len() == count && count >= 2, "{role}: {days:?}");
        }
        assert!(SHIFTS.iter().all(|shift| SIDES.contains(&shift.role)));
    }
}
