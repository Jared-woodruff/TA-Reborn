//! The case of medals, the Profile page's MEDALS: every achievement there is as the medal it is, on one glass by its
//! kind. Those earned are whole; the others are being made, each as far as the commander has come. Under the pointer a
//! medal comes up, a piece of metal (`crate::foundry`), and what there is to say of it stands beside the case: what it
//! asks, how far it is or when it was earned, and behind it the battle as it was at that moment. A press keeps it there.
//!
//! In a page with no room for that beside the case it is a strip under it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Align, Color32, FontId, Galley, Id, Pos2, Rect, Response, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::{self, Achievement, Category, Tier};
use ta_config::profiles::{Career, MAX_SHOWCASE, Profile};
use ta_ui::i18n::{grouped, n, t, tf, upper};
use ta_ui::profiles::{CareerData, Picture, achievement_moment, achievement_progress, achievement_words, utc_date};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{badges, metal, motion};

use super::plate::{self, Asked};
use super::service::{share, to_go};
use crate::app::LauncherApp;
use crate::foundry::{self, Foundry, Piece, Stance};
use crate::library::screen::{self, Screen, Stand, by, lettered};
use crate::library::{self, Empty, Layout, Section};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// The least a medal's bay is wide in a small window and in a large one, and how wide the bays get before there are more
/// of them side by side.
const BAY: (f32, f32) = (76.0, 86.0);
const WIDEST: f32 = 124.0;
/// How much of its bay a medal is across, and the room its name has under it.
const MEDAL: f32 = 0.83;
const NAME: (f32, f32) = (45.0, 56.0);
/// How tall what there is to say of a medal is as a strip under the case, and how tall in a low page.
const STRIP: f32 = 86.0;
const LOW_STRIP: f32 = 58.0;
/// How much of their light the medals have with the pointer not on them.
const RESTING: f32 = 0.95;
/// How long the case takes to light up as it is opened, and how far that has gone on in a second.
const LIGHTS: f32 = 0.3;
const RUNS: f32 = 2200.0;

/// The picture of a medal's moment is read once there has been told of the medal for this long: the pointer passes many
/// on its way to one.
const RESTS: f64 = 0.2;

/// Which medals lie in the case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    All,
    Earned,
    UnderWay,
    NotEarned,
}

impl Shown {
    const ALL: [Shown; 4] = [Shown::All, Shown::Earned, Shown::UnderWay, Shown::NotEarned];

    fn label(self) -> &'static str {
        match self {
            Shown::All => n("ALL"),
            Shown::Earned => n("EARNED"),
            Shown::UnderWay => n("IN PROGRESS"),
            Shown::NotEarned => n("NOT EARNED"),
        }
    }

    fn takes(self, medal: &Medal) -> bool {
        match self {
            Shown::All => true,
            Shown::Earned => medal.earned,
            Shown::UnderWay => !medal.earned && medal.cast > 0.0,
            Shown::NotEarned => !medal.earned,
        }
    }
}

/// An achievement as it lies in the case.
#[derive(Clone, Copy)]
struct Medal {
    index: usize,
    a: &'static Achievement,
    earned: bool,
    /// How much of it is made (0 to 1): a secret not earned does not tell.
    cast: f32,
}

impl Medal {
    fn of(index: usize, career: &Career) -> Medal {
        let a = &achievements::ALL[index];
        let earned = a.is_unlocked(career);
        Medal { index, a, earned, cast: if earned { 1.0 } else if a.hidden { 0.0 } else { share(a, career).min(0.995) } }
    }

    fn secret(&self) -> bool {
        self.a.hidden && !self.earned
    }

    fn piece(&self) -> Piece {
        if self.secret() { Piece::Secret } else { Piece::Medal(self.index) }
    }

    /// Where it stands, in words: when it was earned, or how far it is.
    fn stands(&self, career: &Career) -> Option<String> {
        if self.earned {
            let day = utc_date(career.achievements.get(self.a.id).copied().unwrap_or(0));
            Some(tf("Earned {date}", &[("date", &day.trim_end_matches(" UTC"))]))
        } else {
            (!self.a.hidden).then(|| achievement_progress(self.a, self.a.progress(career)))
        }
    }

    /// Its metal and when it was earned, and what it is worth, as they stand under its name.
    fn worth(&self, career: &Career) -> String {
        let earned = self.stands(career).filter(|_| self.earned).map(|line| upper(&line));
        [Some(t(badges::tier_label(self.a.tier)).to_string()), earned, Some(tf("+{xp} XP", &[("xp", &grouped(self.a.tier.reward()))]))].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

/// How the medals' bays stand in a `width`.
fn layout(width: f32, weight: f32) -> Layout {
    let bays = library::layout(width, (width / 8.2).clamp(by(weight, BAY.0, BAY.1), WIDEST), 0.0, 0.0);
    Layout { card: vec2(bays.card.x, side_of(bays.card.x) + by(weight, NAME.0, NAME.1).round()), bare: true, ..bays }
}

/// How large a medal is in a bay so wide.
fn side_of(across: f32) -> f32 {
    (across * MEDAL).min(108.0).round()
}

/// What the case keeps between frames.
#[derive(Default)]
pub(crate) struct Case {
    shown: Shown,
    query: String,
    /// The one that is told of while no other is looked at (its place in the list of them).
    chosen: Option<usize>,
    /// To be brought into sight.
    reach: bool,
    /// The frame it was drawn in last, and when it was opened.
    drawn: u64,
    opened: f64,
    /// Which is told of, and since when.
    told: Option<(usize, f64)>,
    /// The one looked at last, as long as the pointer is over the case.
    over: Option<usize>,
}

pub(super) fn case_search() -> Id {
    Id::new("launcher_medal_search")
}

impl Case {
    /// Has the achievement at `index` told of, and its medal in sight.
    pub(crate) fn choose(&mut self, index: usize) {
        *self = Case { chosen: Some(index), reach: true, drawn: self.drawn, opened: self.opened, ..Case::default() };
    }

    /// Has what is still to be earned in it, and no more.
    pub(crate) fn still_to_earn(&mut self) {
        (self.shown, self.query) = (Shown::NotEarned, String::new());
    }

    /// The medals that lie in it now, by their kinds: as they are chosen and looked for.
    fn medals(&self, all: &[Medal]) -> Vec<Medal> {
        let query = self.query.trim().to_lowercase();
        let mut lying: Vec<Medal> = all.iter().filter(|medal| self.shown.takes(medal) && (query.is_empty() || {
            let (name, asks) = achievement_words(medal.a, medal.earned);
            name.to_lowercase().contains(&query) || asks.to_lowercase().contains(&query)
        })).copied().collect();
        lying.sort_by_key(|medal| Category::ALL.iter().position(|kind| *kind == medal.a.category));
        lying
    }
}

/// The one told of before any is chosen: the last earned in a battle, the rarest of several; for whoever has none, the
/// nearest.
fn first(all: &[Medal], career: &Career) -> usize {
    let at = |medal: &&Medal| (!career.unlocks.get(medal.a.id).is_some_and(|unlock| unlock.earlier), career.achievements.get(medal.a.id).copied().unwrap_or(0), medal.a.tier, std::cmp::Reverse(medal.index));
    all.iter().filter(|medal| medal.earned).max_by_key(at)
        .or_else(|| all.iter().filter(|medal| !medal.a.hidden).max_by(|a, b| a.cast.total_cmp(&b.cast).then(b.a.tier.cmp(&a.a.tier)).then(b.index.cmp(&a.index))))
        .map_or(0, |medal| medal.index)
}

/// What a page that shows the case has of its height at least under its `list`: less where that stands beside it.
pub(crate) fn strip_room(beside: bool, weight: f32) -> f32 {
    if beside { 0.0 } else { STRIP + strip_gap(weight) }
}

/// Between the case and the strip under it.
fn strip_gap(weight: f32) -> f32 {
    (steel::reach(weight) + 6.0).round()
}

impl LauncherApp {
    /// The case on the `list`'s screen, its `tools` over it, what there is to say of one of them where it `stand`s, or under
    /// the case. What was asked for in it.
    pub(crate) fn medals(&mut self, ui: &mut Ui, profile: &Profile, data: &CareerData, list: &Screen, stand: Option<&Stand>, tools: Rect) -> Option<Asked> {
        let career = &data.career;
        let all: Vec<Medal> = (0..achievements::ALL.len()).map(|index| Medal::of(index, career)).collect();
        let shortcuts = self.search_shortcuts_allowed(ui);
        screen::placed(ui, Id::new("medal_tools"), tools, |ui| self.case.tools(ui, &all, shortcuts));
        let (now, pass) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr());
        if pass > self.case.drawn + 2 {
            self.case.opened = now;
        }
        self.case.drawn = pass;
        let lying = self.case.medals(&all);
        let chosen = *self.case.chosen.get_or_insert_with(|| first(&all, career));
        // (No column for what is told: that is under the case, lower where the case would have no row in sight.)
        let (mut case, mut strip) = (*list, None);
        if stand.is_none() {
            let weight = list.weight;
            let tall = if list.path.height() - STRIP - strip_gap(weight) < 130.0 { LOW_STRIP } else { STRIP };
            strip = Some(list.path.expand2(vec2(steel::half(weight), 0.0)).with_min_y(list.path.max.y - tall));
            case.path.max.y = (list.path.max.y - tall - strip_gap(weight)).max(case.path.min.y + 40.0);
        }
        let mut looked = None;
        if lying.is_empty() {
            if library::nothing_in(ui, &case, Empty::Search, t("No achievements match your filters."), true, |_| {}) {
                (self.case.shown, self.case.query) = (Shown::All, String::new());
            }
        } else {
            let offset = self.capture_scroll;
            looked = self.case.lay(ui, &mut self.foundry, &lying, career, &case, self.capture.is_some(), offset);
        }
        let medal = &all[looked.unwrap_or(chosen).min(all.len() - 1)];
        if self.case.told.is_none_or(|(index, _)| index != medal.index) {
            self.case.told = Some((medal.index, now));
        }
        let since = self.case.told.map_or(0.0, |(_, since)| since);
        match (stand, strip) {
            (Some(stand), _) => self.told_medal(ui, medal, profile, data, since, stand),
            (None, Some(rect)) => self.medal_strip(ui, rect, medal, profile, data, since),
            _ => None,
        }
    }

    /// What there is to say of `medal` where it `stand`s, and under that what is nearly earned.
    fn told_medal(&mut self, ui: &mut Ui, medal: &Medal, profile: &Profile, data: &CareerData, since: f64, stand: &Stand) -> Option<Asked> {
        let (career, weight) = (&data.career, stand.screen.weight);
        let picture: Option<PathBuf> = data.picture_folder.as_ref().filter(|_| medal.earned && data.pictures.contains(medal.a.id)).map(|dir| dir.join(format!("{}.jpg", medal.a.id)));
        // (Words longer than the room kept for them have it from the medal, as the frame before measured them: a medal a
        // little smaller is better than a bar for a line.)
        let measured = Id::new(("medal_words_tall", medal.index));
        let tall = ui.data(|data| data.get_temp::<f32>(measured));
        let mut stand = *stand;
        if let Some(tall) = tall.filter(|_| !stand.beside) {
            let (over, under) = library::clear(weight);
            let left = stand.screen.view().height() - over - under - tall;
            stand.picture = stand.picture.min(left.max(stand.picture * 0.7)).floor();
        }
        let asked = RefCell::new(None);
        let this = RefCell::new(&mut *self);
        let stage = |ui: &mut Ui, rect: Rect| {
            if this.borrow_mut().medal_stage(ui, rect, medal, picture.as_deref(), since, weight) {
                *asked.borrow_mut() = picture.clone().map(Asked::Picture);
            }
        };
        let words = |ui: &mut Ui| {
            if let Some((main, _)) = stand.among(ui) && let Some(wear) = wear(ui, main, medal, profile, career) {
                *asked.borrow_mut() = Some(wear);
            }
            medal_words(ui, medal, career, weight);
            let now = ui.min_rect().height();
            if tall.is_none_or(|tall| (tall - now).abs() > 0.5) {
                ui.data_mut(|data| data.insert_temp(measured, now));
                ui.ctx().request_discard("a medal as large as its words leave it");
            }
        };
        stand.show(ui, Id::new(("medal_told", medal.index)), None, stage, words);
        let mut asked = asked.into_inner();
        if let Some((main, _)) = stand.hung {
            asked = asked.or(wear(ui, main, medal, profile, career));
        }
        if let Some(notice) = &stand.notice {
            asked = asked.or(self.nearly(ui, career, notice));
        }
        asked
    }

    /// The medal in `rect`, large; behind it in the dark the battle as it was at the moment it was earned (`picture`), which
    /// comes up bright under the pointer. Whether that was pressed.
    fn medal_stage(&mut self, ui: &mut Ui, rect: Rect, medal: &Medal, picture: Option<&Path>, since: f64, weight: f32) -> bool {
        let (mut pressed, mut hot) = (false, 0.0);
        let side = (rect.height() - 2.0 * by(weight, 9.0, 12.0)).min(rect.width() * 0.62).clamp(20.0, 250.0).round();
        let at = Rect::from_center_size(rect.center() + vec2(0.0, by(weight, 2.0, 3.0)), Vec2::splat(side));
        if let Some(path) = picture {
            let rests = since + RESTS - ui.input(|i| i.time);
            (pressed, hot) = moment(ui, rect, path, medal.index, self.capture.is_none().then_some(rests));
            widgets::soft_glow(&ui.painter_at(rect), at.center(), side * 0.32, side * 0.86, Color32::from_black_alpha((190.0 * (1.0 - hot)) as u8));
        }
        let painter = ui.painter_at(rect);
        // (The picture's own shade: with none the medal and its words lie on one glass.)
        if picture.is_some() { painter.add(metal::shade_inside(rect, 13.0 * weight, 0.75)); }
        self.large_medal(ui, &painter, at, medal, since, 1.0 - hot);
        pressed
    }

    /// What there is to say of `medal` in a page with no column for it: a strip at `rect`, under the case.
    fn medal_strip(&mut self, ui: &mut Ui, rect: Rect, medal: &Medal, profile: &Profile, data: &CareerData, since: f64) -> Option<Asked> {
        let career = &data.career;
        let painter = ui.painter().clone();
        let mut works = Works::new(ui.ctx(), 0.62);
        works.of(rect).glass(rect.shrink(4.0), INSET);
        works.slim(rect);
        painter.add(works.done());
        // (Nothing under it is pressed through it.)
        ui.interact(rect, Id::new("medal_strip"), Sense::click());
        let side = rect.height() - 16.0;
        let at = Rect::from_min_size(rect.min + vec2(14.0, 8.0), Vec2::splat(side));
        self.large_medal(ui, &painter, at, medal, since, 1.0);
        let mut asked = None;
        let left = at.max.x + 12.0;
        let mut right = rect.max.x - 14.0;
        if medal.earned {
            // (The words beside it keep two fifths of the strip: a long language sets the button's smaller.)
            let most = (right - left) * 0.6;
            let wide = ActionButton::secondary(wear_label(medal, profile)).height(28.0).within(most).width_in(ui);
            let button = Rect::from_center_size(pos2(right - wide / 2.0, rect.center().y), vec2(wide, 28.0));
            asked = wear(ui, button, medal, profile, career);
            right = button.min.x - 12.0;
        }
        let room = right - left;
        let (name, asks) = achievement_words(medal.a, medal.earned);
        let name = widgets::fitted_galley(ui, |size| RichText::new(upper(&name)).font(strong(size)), 15.0, room, 0.76);
        let asks = lines(ui, &asks, body(12.5), room, 2, Align::Min);
        let stands = [Some(medal.worth(career)), (!medal.earned && !medal.a.hidden).then(|| format!("{} · {}", medal.stands(career).unwrap_or_default(), to_go(medal.a, career)))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        // (Where the strip is low, only as much of it as there is room for.)
        let stands = Some(lines(ui, &stands, label(11.5), room, 1, Align::Min)).filter(|line| name.size().y + asks.size().y + line.size().y + 2.0 <= rect.height() - 10.0);
        let mut y = rect.center().y - (name.size().y + 1.0 + asks.size().y + stands.as_ref().map_or(0.0, |line| line.size().y + 1.0)) / 2.0;
        lettered(ui, pos2(left, y), name.clone(), CREAM);
        y += name.size().y + 1.0;
        painter.galley_with_override_text_color(pos2(left, y), asks.clone(), TEXT);
        y += asks.size().y + 1.0;
        if let Some(stands) = stands {
            painter.galley_with_override_text_color(pos2(left, y), stands, STEEL);
        }
        asked
    }

    /// The medal told of, at `rect`, `shows` of it (0 to 1). Its metal rises as its words come up, and the light goes round
    /// it once.
    fn large_medal(&mut self, ui: &Ui, painter: &egui::Painter, rect: Rect, medal: &Medal, since: f64, shows: f32) {
        let ctx = ui.ctx();
        let still = motion::reduced(ctx) || motion::still(ctx) || self.capture.is_some();
        let come = if still { 1.0 } else { motion::progress(ui.input(|i| i.time), since, 0.55) };
        if come < 1.0 {
            ctx.request_repaint();
        }
        if shows <= 0.01 {
            return;
        }
        let cast = if medal.earned { 1.0 } else { medal.cast * motion::out_cubic(come) };
        let stance = if still { Stance::STILL } else { foundry::lit_round(ctx, since) };
        self.foundry.paint(ui, painter, rect, medal.piece(), stance, cast, shows);
    }
}

/// `text` in at most `rows` lines, from where it is put on or (`halign`) centred there.
fn lines(ui: &Ui, text: &str, font: FontId, width: f32, rows: usize, halign: Align) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, Color32::PLACEHOLDER, width.max(1.0));
    job.halign = halign;
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// The words under a medal told of, each line in the middle: its name in worn metal, its metal and when it was earned,
/// what it asks, where it was earned; or how far it is.
fn medal_words(ui: &mut Ui, medal: &Medal, career: &Career, weight: f32) {
    let (name, asks) = achievement_words(medal.a, medal.earned);
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    // One line of it, centred in the ui.
    let put = |ui: &mut Ui, galley: Arc<Galley>| {
        let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y.ceil()), Sense::hover());
        pos2(rect.center().x - galley.size().x / 2.0, rect.min.y)
    };
    let spoken = [Some(name.clone()), Some(medal.worth(career)), Some(asks.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let from = ui.cursor().min;
    let worth = widgets::fitted_galley(ui, |size| RichText::new(medal.worth(career)).font(label(size)), by(weight, 11.0, 12.4), width, 0.72);
    let titles = title_lines(ui, &upper(&name), screen::title_size(weight), width);
    for (k, line) in titles.iter().enumerate() {
        let at = put(ui, line.clone());
        metal::embossed(ui.painter(), at, line.clone(), TEXT_BRIGHT);
        let (gap, next) = titles.get(k + 1).map_or((by(weight, 1.0, 3.0), &worth), |next| (0.0, next));
        ui.add_space(gap.max(screen::clear_of(line, next) - line.size().y.ceil()));
    }
    let at = put(ui, worth.clone());
    ui.painter().galley_with_override_text_color(at, worth, STEEL);
    ui.add_space(by(weight, 5.0, 8.0));
    let middle = |ui: &mut Ui, text: &str, font: FontId, rows: usize, colour: Color32| {
        let galley = lines(ui, text, font, width, rows, Align::Center);
        let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y.ceil()), Sense::hover());
        ui.painter().galley_with_override_text_color(rect.center_top(), galley, colour);
    };
    middle(ui, &asks, body(by(weight, 13.0, 14.6)), 5, TEXT);
    let named = ui.interact(Rect::from_min_max(from, pos2(from.x + width, ui.cursor().min.y)), Id::new("medal_told_words"), Sense::hover());
    named.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &spoken));
    if medal.earned {
        if let Some(battle) = achievement_moment(medal.a, career) {
            ui.add_space(3.0);
            middle(ui, &battle, body(by(weight, 12.0, 13.0)), 2, STEEL);
        }
        ui.add_space(by(weight, 7.0, 10.0));
        let (row, _) = ui.allocate_exact_size(vec2(width, by(weight, 11.0, 13.0)), Sense::hover());
        let mut works = Works::new(ui.ctx(), 1.0);
        works.lamps(Rect::from_center_size(row.center(), vec2(row.height() * 3.2, row.height())), 6, 6.0, Lamp::Green);
        ui.painter().add(works.done());
    } else if !medal.a.hidden {
        ui.add_space(by(weight, 7.0, 10.0));
        let (row, response) = ui.allocate_exact_size(vec2(width, by(weight, 9.0, 11.0)), Sense::hover());
        let said = format!("{} · {}", medal.stands(career).unwrap_or_default(), to_go(medal.a, career));
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &said));
        let mut works = Works::new(ui.ctx(), 1.0);
        works.lights(row, medal.cast, Lamp::Green, 0.0);
        ui.painter().add(works.done());
        ui.add_space(by(weight, 4.0, 6.0));
        middle(ui, &said, value(by(weight, 12.5, 13.6)), 1, TEXT_BRIGHT);
    }
}

/// `words` in worn metal over a `room`: on one line, a long one a little smaller; else on two, parted where they come
/// out nearest to each other.
fn title_lines(ui: &Ui, words: &str, size: f32, room: f32) -> Vec<Arc<Galley>> {
    let set = |text: &str, size: f32| widgets::galley(ui, RichText::new(text).font(display(size)));
    let one = set(words, size);
    if one.size().x <= room {
        return vec![one];
    }
    let scale = room / one.size().x;
    let parts: Vec<&str> = words.split_whitespace().collect();
    if scale >= 0.74 || parts.len() < 2 {
        return vec![widgets::fitted_galley(ui, |size| RichText::new(words).font(display(size)), size, room, 0.4)];
    }
    let small = size * 0.84;
    let longest = |at: &usize| set(&parts[..*at].join(" "), small).size().x.max(set(&parts[*at..].join(" "), small).size().x);
    let at = (1..parts.len()).min_by(|a, b| longest(a).total_cmp(&longest(b))).unwrap_or(1);
    let small = small * (room / longest(&at)).min(1.0);
    vec![set(&parts[..at].join(" "), small), set(&parts[at..].join(" "), small)]
}

/// Whether the commander's plate shows the achievement.
fn showcased(medal: &Medal, profile: &Profile) -> bool {
    profile.showcase.iter().any(|id| id == medal.a.id)
}

fn wear_label(medal: &Medal, profile: &Profile) -> &'static str {
    if showcased(medal, profile) { n("TAKE IT OFF") } else { n("WEAR THIS ONE") }
}

/// Whether an earned medal is worn, shown on the commander's plate, and what they are to wear from now on: the button at
/// `rect`.
fn wear(ui: &mut Ui, rect: Rect, medal: &Medal, profile: &Profile, career: &Career) -> Option<Asked> {
    let on = showcased(medal, profile);
    let shown = achievements::on_show(&profile.showcase, career);
    let why_not = if !medal.earned {
        Some(t("Earn this one first."))
    } else if !on && shown.len() >= MAX_SHOWCASE {
        Some(t("Your profile shows up to five achievements: remove one first."))
    } else {
        None
    };
    screen::placed(ui, Id::new("medal_wear"), rect, |ui| {
        let button = ui.add_enabled(why_not.is_none(), ActionButton::primary(wear_label(medal, profile)).great(false).size(rect.width(), rect.height()));
        let button = match why_not {
            Some(why) => button.disabled_tip(why),
            None => button.hover_tip(t("The medals you wear are shown on your profile, up to five of them")),
        };
        button.clicked().then(|| {
            let mut list: Vec<String> = shown.iter().filter(|a| a.id != medal.a.id).map(|a| a.id.to_string()).collect();
            if !on { list.push(medal.a.id.to_string()) }
            Asked::Showcase(list)
        })
    })
}

/// The picture of the moment an achievement was earned, over all of `rect` and in the dark, bright under the pointer:
/// whether it was pressed, and how far it is lit (0 to 1). It is read in `rests` seconds, if it is still asked for then,
/// and comes up as it comes in (None: as it is there, in captures).
fn moment(ui: &mut Ui, rect: Rect, path: &Path, index: usize, rests: Option<f64>) -> (bool, f32) {
    let response = ui.interact(rect, Id::new(("medal_moment", index)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t("The battle the moment it was earned")));
    // (One looked at a moment ago is there at once.)
    let picture = match rests.filter(|rests| *rests > 0.0) {
        Some(rests) => {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(rests));
            ta_ui::profiles::picture_known(ui.ctx(), path).unwrap_or(Picture::Reading)
        }
        None => ta_ui::profiles::picture(ui.ctx(), path),
    };
    let quick = |long: f32| if rests.is_none() || motion::reduced(ui.ctx()) { 0.0 } else { long };
    let come = motion::smooth(ui.ctx().animate_bool_with_time(response.id.with("come"), matches!(picture, Picture::Ready(_)), quick(0.35)));
    let hot = motion::smooth(ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), quick(0.22)));
    let painter = ui.painter_at(rect);
    match picture {
        Picture::Ready(texture) => {
            let uv = super::deck::window(texture.size_vec2(), rect, 1.0, Vec2::ZERO);
            painter.image(texture.id(), rect, uv, Color32::from_gray(egui::lerp(104.0..=255.0, hot) as u8).gamma_multiply(come));
        }
        Picture::Reading => {}
        Picture::Failed => {
            // (Said once it is asked for: until then its medal is there.)
            let words = widgets::wrapped_galley(ui, RichText::new(t("The picture of this moment could not be read: it may be damaged.")).font(body(12.5)), rect.width() - 40.0);
            painter.galley_with_override_text_color(rect.center() - words.size() / 2.0, words, STEEL.gamma_multiply(hot));
        }
    }
    widgets::focus_ring(ui, &response, rect.shrink(8.0));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Open the picture"));
    (response.clicked(), hot)
}

impl Case {
    /// Which medals lie in it, and what is looked for, in one row.
    fn tools(&mut self, ui: &mut Ui, all: &[Medal], shortcuts: bool) {
        let options = Shown::ALL.map(|shown| (shown, t(shown.label()), all.iter().filter(|medal| shown.takes(medal)).count()));
        library::sift(ui, &mut self.shown, &options, &mut self.query, case_search(), t("Search achievements…"), shortcuts);
    }

    /// The medals of the case on their `screen`. Returns the one looked at: under the pointer, or with the keyboard's
    /// focus. `offset`: how far down, for captures.
    #[allow(clippy::too_many_arguments)]
    fn lay(&mut self, ui: &mut Ui, foundry: &mut Foundry, medals: &[Medal], career: &Career, screen: &Screen, still: bool, offset: Option<f32>) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let quiet = still || motion::reduced(&ctx) || motion::still(&ctx);
        let (view, weight) = (screen.view(), screen.weight);
        // Its kinds, how many of each are earned, and of each metal.
        let kinds: Vec<(Category, usize)> = Category::ALL.into_iter().map(|kind| (kind, medals.iter().filter(|medal| medal.a.category == kind).count())).filter(|(_, count)| *count > 0).collect();
        let earned = |of: &dyn Fn(&&Achievement) -> bool| {
            let of: Vec<_> = achievements::ALL.iter().filter(|a| of(a)).collect();
            (of.iter().filter(|a| a.is_unlocked(career)).count(), of.len())
        };
        let notes: Vec<String> = kinds.iter().map(|(kind, _)| { let (n, total) = earned(&|a| a.category == *kind); tf("{n} of {total} earned", &[("n", &n), ("total", &total)]) }).collect();
        let tallies: Vec<Vec<(Color32, String)>> = kinds.iter().map(|(kind, _)| {
            Tier::ALL.into_iter().map(|tier| (tier, earned(&|a| a.category == *kind && a.tier == tier))).filter(|(_, (_, total))| *total > 0).map(|(tier, (n, total))| (badges::tier_color(tier), format!("{n}/{total}"))).collect()
        }).collect();
        let sections: Vec<Section<'_>> = kinds.iter().zip(&notes).zip(&tallies).map(|(((kind, count), note), tally)| Section { title: badges::category_label(*kind), note: Some(note), count: *count, star: false, tally }).collect();
        let counts: Vec<usize> = kinds.iter().map(|(_, count)| *count).collect();
        let layout = library::bays(screen, &counts, |width| layout(width, weight));
        let reveal = std::mem::take(&mut self.reach).then(|| medals.iter().position(|medal| Some(medal.index) == self.chosen)).flatten()
            .or(offset.map(|offset| ((offset / layout.card.y) as usize * layout.columns).min(medals.len() - 1)));

        // As it is opened the light runs over it from where the page's parts are chosen.
        let since = ((ui.input(|i| i.time) - self.opened) as f32).max(0.0);
        let opened = |at: Pos2| if quiet { 1.0 } else { motion::smooth(motion::clamp01((since - at.distance(pos2(view.center().x, view.min.y)) / RUNS) / LIGHTS)) };
        if !quiet && since < LIGHTS + 1.0 {
            ctx.request_repaint();
        }

        let (mut looked, mut pressed) = (None, None);
        let chosen = self.chosen;
        library::sections(ui, Id::new("medal_case"), screen, &sections, layout, reveal, |ui, at, rect| {
            let medal = &medals[at];
            let response = ui.interact(rect, Id::new(("medal", medal.a.id)), Sense::click());
            response.widget_info(|| {
                let (name, asks) = achievement_words(medal.a, medal.earned);
                WidgetInfo::selected(WidgetType::SelectableLabel, true, chosen == Some(medal.index), [Some(format!("{name}: {asks}")), medal.stands(career)].into_iter().flatten().collect::<Vec<_>>().join(" · "))
            });
            widgets::reveal_focus(ui, &response);
            if response.hovered() || response.has_focus() {
                looked = Some(medal.index);
            }
            if response.clicked() {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
                pressed = Some(medal.index);
            }
            if ui.is_rect_visible(rect) {
                lie(ui, foundry, rect, medal, RESTING * (0.16 + 0.84 * opened(rect.center())), chosen == Some(medal.index), weight, &response);
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        });
        self.chosen = pressed.or(self.chosen);
        // (From one to the next there is told of the last: not of the chosen one in between.)
        self.over = looked.or(self.over.filter(|&index| ui.rect_contains_pointer(view) && medals.iter().any(|medal| medal.index == index)));
        self.over
    }
}

/// One medal in its bay at `rect`, its name under it.
#[allow(clippy::too_many_arguments)]
fn lie(ui: &Ui, foundry: &mut Foundry, rect: Rect, medal: &Medal, light: f32, chosen: bool, weight: f32, response: &Response) {
    let hot = screen::heat(ui, response);
    let on = if chosen { 1.0 } else { 0.4 * hot };
    if on > 0.01 {
        ui.painter().add(metal::vgrad(rect, screen::WASH.gamma_multiply(0.62 * on), screen::WASH.gamma_multiply(0.30 * on)));
        ui.painter().add(metal::shade_inside(rect, 10.0 * weight, 0.42 * on));
    }
    let side = side_of(rect.width());
    let top = rect.min.y + by(weight, 6.0, 10.0);
    let at = Rect::from_min_size(pos2((rect.center().x - side / 2.0).round(), top.round()), Vec2::splat(side));
    plate::medal(ui, foundry, at, medal.piece(), medal.cast, light, response);
    // Its name: in the light once it is earned, dim while it is on its way, and nearly out where it is not begun.
    let ink = if medal.earned { TEXT_BRIGHT } else if medal.cast > 0.0 { STEEL } else { STEEL_DIM.gamma_multiply(0.8) };
    let ink = ink.lerp_to_gamma(CREAM_BRIGHT, hot.max(if chosen { 1.0 } else { 0.0 }));
    let (name, _) = achievement_words(medal.a, medal.earned);
    let words = name_lines(ui, &name, by(weight, 12.4, 13.4), rect.width() - 6.0);
    ui.painter().galley_with_override_text_color(pos2(rect.center().x, at.max.y + by(weight, 2.0, 4.0)).round(), words, ink.gamma_multiply(0.35 + 0.65 * light.min(1.0)));
    widgets::focus_ring(ui, response, rect.shrink(4.0));
}

/// A medal's `name` in two lines (a very long one in three), `room` wide and centred: its letters smaller where a word of it would not
/// go into one.
fn name_lines(ui: &Ui, name: &str, size: f32, room: f32) -> Arc<Galley> {
    const LEAST: f32 = 0.74;
    let word = |size: f32| name.split_whitespace().map(|word| ui.painter().layout_no_wrap(word.to_owned(), body(size), Color32::PLACEHOLDER).size().x).fold(1.0, f32::max);
    let set = |scale: f32| lines(ui, name, body(size * scale), room, 2, Align::Center);
    let scale = (room / word(size)).clamp(LEAST, 1.0);
    // (A step smaller at a time, only as far as the whole of it takes; three small lines where two do not hold it.)
    [scale, 0.86, 0.80, LEAST].into_iter().filter(|step| *step <= scale).map(&set).find(|words| !words.elided).unwrap_or_else(|| lines(ui, name, body(size * LEAST), room, 3, Align::Center))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(career: &Career) -> Vec<Medal> {
        (0..achievements::ALL.len()).map(|index| Medal::of(index, career)).collect()
    }

    /// The medals lie by their kinds, each kind's together and all of them there; and at any width their bays share it.
    #[test]
    fn every_medal_has_its_place() {
        let medals = Case::default().medals(&all(&Career::default()));
        assert_eq!(medals.len(), achievements::ALL.len());
        let kinds: Vec<_> = medals.iter().map(|medal| medal.a.category).collect();
        let mut parted = kinds.clone();
        parted.dedup();
        assert_eq!(parted.len(), Category::ALL.len(), "each kind in one place: {parted:?}");
        for weight in [0.62, 1.0] {
            for width in [230.0, 420.0, 580.0, 733.0, 860.0, 1240.0, 1900.0] {
                let bays = layout(width, weight);
                assert!((bays.card.x * bays.columns as f32 - width).abs() < 0.5 && bays.bare, "{width}: {bays:?}");
                let side = side_of(bays.card.x);
                assert!(side >= 60.0 && side <= bays.card.x && side + by(weight, NAME.0, NAME.1) <= bays.card.y + 1.0, "{width}: {side} in {bays:?}");
            }
        }
        assert_eq!(layout(733.0, 1.0).columns, 8, "eight across in a window of 1600");
    }

    /// Every name goes into its bay whole, no word of it broken, in every language: in two lines, or in three small ones.
    #[test]
    fn every_name_goes_under_its_medal() {
        crate::app::driven::in_every_lettered_language("pages::medals::tests::every_name_goes_under_its_medal", || {
            let ctx = egui::Context::default();
            install(&ctx);
            ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))), ..Default::default() }, |ui| {
                let mut cut = Vec::new();
                for (width, weight) in [(733.0, 1.0), (600.0, 0.86)] {
                    let bay = layout(width, weight).card;
                    let room = vec2(bay.x - 6.0, bay.y - side_of(bay.x) - by(weight, 6.0, 10.0) - by(weight, 2.0, 4.0));
                    for a in achievements::ALL.iter() {
                        let (name, _) = achievement_words(a, true);
                        let galley = name_lines(ui, &name, by(weight, 12.4, 13.4), room.x);
                        assert!(galley.rows.len() <= 3 && galley.size().y <= room.y, "{name}: {:?} in {room:?}", galley.size());
                        if galley.elided || galley.size().x > room.x + 0.5 { cut.push(format!("{name} ({width})")); }
                    }
                }
                assert!(cut.is_empty(), "cut: {cut:?}");
            }).drop_without_applying_deltas();
        });
    }

    /// What is chosen and looked for lies in the case; a secret is not found by what it asks.
    #[test]
    fn the_case_shows_what_is_asked_for() {
        let mut career = Career { kills: 400, ..Default::default() };
        career.achievements.insert("career_kills_1".into(), 10);
        career.achievements.insert("career_kills_100".into(), 20);
        let all = all(&career);
        let ids = |case: &Case| case.medals(&all).iter().map(|medal| medal.a.id).collect::<Vec<_>>();
        let mut case = Case { shown: Shown::Earned, ..Default::default() };
        assert_eq!(ids(&case).len(), 2);
        case.shown = Shown::UnderWay;
        assert!(ids(&case).contains(&"career_kills_1000") && !ids(&case).contains(&"career_kills_100"));
        case = Case { query: "duel".into(), ..Default::default() };
        assert!(ids(&case).is_empty());
        case.query = "secret".into();
        assert!(!ids(&case).is_empty() && case.medals(&all).iter().all(|medal| medal.secret()));
        case.still_to_earn();
        assert_eq!(ids(&case).len(), all.len() - 2);
        // Asked for from elsewhere, one is found whatever the case was showing.
        case.choose(achievements::find("career_kills_1000").unwrap().index());
        assert!(ids(&case).len() == all.len() && case.reach);
    }

    /// The medals with the most to say are told of without a bar, in a small window and in a middling one: the medal is
    /// smaller for it.
    #[test]
    fn the_longest_words_are_all_in_sight() {
        crate::app::driven::in_languages("pages::medals::tests::the_longest_words_are_all_in_sight", &["en", "de", "ru"], || {
            use crate::app::driven::Driven;
            let mut longest: Vec<usize> = (0..achievements::ALL.len()).filter(|index| !achievements::ALL[*index].hidden).collect();
            longest.sort_by_key(|index| std::cmp::Reverse(achievement_words(&achievements::ALL[*index], false).1.chars().count()));
            for pixels in [vec2(960.0, 600.0), vec2(1280.0, 800.0)] {
                let (mut driven, _store, _) = Driven::new(&format!("medal_words_{}", pixels.x), &["Kestrel"], pixels);
                driven.app.open_page(crate::app::Page::Profile);
                driven.app.show("achievements");
                driven.until(|driven| driven.app.case.drawn > 0);
                driven.settle();
                let side = pixels.x * 0.6;
                for index in &longest[..8] {
                    driven.app.case.chosen = Some(*index);
                    for _ in 0..3 { driven.frame(Vec::new()); }
                    let name = achievement_words(&achievements::ALL[*index], false).0;
                    assert!(driven.spoken.iter().any(|one| one.name.contains(&name) && one.rect.min.x > side), "{name} is told of at the side at {pixels:?}");
                    let bars: Vec<Rect> = driven.spoken.iter().filter(|one| one.name == t("Scroll content (arrow keys, Page Up/Down, Home/End)")).map(|one| one.rect).filter(|rect| rect.min.x > side).collect();
                    assert!(bars.is_empty(), "{name} at {pixels:?}: {bars:?}");
                }
                driven.done();
            }
        });
    }

    /// Before any is chosen there is told of the last earned in battle; for who has none, the nearest.
    #[test]
    fn the_last_earned_is_told_of_first() {
        let career = Career { kills: 60, ..Default::default() };
        let nearest = &achievements::ALL[first(&all(&career), &career)];
        assert!(!nearest.hidden && share(nearest, &career) >= 0.5);
        let mut career = Career::default();
        for (id, at, earlier) in [("career_kills_1", 10, false), ("career_kills_100", 900, true), ("battle_kills", 500, false)] {
            career.achievements.insert(id.into(), at);
            career.unlocks.insert(id.into(), ta_config::profiles::Unlock { earlier, ..Default::default() });
        }
        assert_eq!(achievements::ALL[first(&all(&career), &career)].id, "battle_kills");
    }
}
