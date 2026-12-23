//! The case of medals, the Profile page's ACHIEVEMENTS: every achievement there is as the medal it is, on
//! trays by its kind. Those earned lie in their colours; the others are being cast, each mould with as much
//! metal in it as the commander has come. A lamp goes with the pointer over the case; the medal under it
//! comes up, a piece of metal (`crate::foundry`), and its words stand on the plaque beside the case: what it
//! asks, how far it is or when it was earned, and the picture of that moment. A press keeps it there.
//!
//! Where a page is too narrow for the two side by side the plaque is a strip along the foot of what is in
//! sight; where it is too short for the case to scroll in it, the case lies in it whole.

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rangef, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::achievements::{self, Achievement, Category, Tier};
use ta_config::profiles::{Career, MAX_SHOWCASE, Profile};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::profiles::{CareerData, Picture, achievement_moment, achievement_progress, achievement_words, utc_date};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{badges, metal, motion};

use super::plate::{self, Asked};
use super::service::{share, to_go};
use crate::app::LauncherApp;
use crate::foundry::{self, Foundry, Piece};
use crate::library;
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How large a medal lies in the case (its cell: the medal and the room for a laurel round it), and the room
/// round one.
const MEDAL: (f32, f32) = (76.0, 92.0);
const APART: f32 = 10.0;
/// The plaque beside the case: from how wide a page, and how wide it is.
const BESIDE: f32 = 560.0;
const PLAQUE: (f32, f32) = (216.0, 316.0);
/// The smallest medal over the plaque's words: where there is not the height for that, a smaller one stands
/// beside its name.
const OVER: f32 = 64.0;
const BY_ITS_NAME: f32 = 54.0;
/// How tall the plaque's button is, and what shows how far a medal is cast.
const BUTTON: f32 = 28.0;
const TRACK: f32 = 10.0;
/// How tall it is as a strip along the foot; and where the page's own view is lower than this, so that a row
/// of medals stays in sight over it.
const STRIP: f32 = 86.0;
const LOW_STRIP: f32 = 58.0;
const LOW: f32 = 330.0;
/// How far the lamp reaches, and how much light the case has away from it.
const REACH: f32 = 190.0;
const DUSK: f32 = 0.66;
/// How long the case takes to light up as it is opened, and how far that has gone on in a second.
const LIGHTS: f32 = 0.3;
const RUNS: f32 = 2200.0;
/// The lining of a tray.
const LINING: Color32 = Color32::from_rgb(17, 20, 17);

/// The picture of a medal's moment is read once the plaque has told of the medal for this long: the pointer
/// passes many on its way to one.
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
    /// How much of it is cast (0 to 1): a secret not earned does not tell.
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
            Some(tf("Earned {date}", &[("date", &utc_date(career.achievements.get(self.a.id).copied().unwrap_or(0)))]))
        } else {
            (!self.a.hidden).then(|| achievement_progress(self.a, self.a.progress(career)))
        }
    }
}

/// A tray of the case: its kind, where it lies, and its medals' places.
struct Tray {
    kind: Category,
    rect: Rect,
    medals: Vec<(Medal, Rect)>,
}

/// A tray's name plate over its medals, the room round them, and the room between two trays.
const HEAD: f32 = 34.0;
const LIP: f32 = 10.0;
const BETWEEN: f32 = 12.0;

/// The trays of a case `width` wide, one under another from its top, and how tall they are together.
fn trays(width: f32, medals: &[Medal]) -> (Vec<Tray>, f32) {
    let room = width - 2.0 * LIP;
    let size = if width >= 760.0 { MEDAL.1 } else { MEDAL.0 };
    let columns = (room / (size + APART)).floor().max(1.0) as usize;
    let pitch = room / columns as f32;
    let mut y = 0.0;
    let mut trays = Vec::new();
    for kind in Category::ALL {
        let of: Vec<&Medal> = medals.iter().filter(|medal| medal.a.category == kind).collect();
        if of.is_empty() {
            continue;
        }
        let rows = of.len().div_ceil(columns);
        let tall = size + APART;
        let rect = Rect::from_min_size(pos2(0.0, y), vec2(width, HEAD + rows as f32 * tall + LIP));
        let medals = of.into_iter().enumerate().map(|(k, medal)| {
            let middle = pos2(LIP + (k % columns) as f32 * pitch + pitch / 2.0, y + HEAD + (k / columns) as f32 * tall + tall / 2.0);
            (*medal, Rect::from_center_size(middle, Vec2::splat(size)))
        }).collect();
        trays.push(Tray { kind, rect, medals });
        y = rect.max.y + BETWEEN;
    }
    (trays, (y - BETWEEN).max(0.0))
}

/// What the case keeps between frames.
#[derive(Default)]
pub(crate) struct Case {
    shown: Shown,
    query: String,
    /// The one whose words stay on the plaque while no other is looked at (its place in the list of them).
    chosen: Option<usize>,
    /// To be brought into sight.
    reach: bool,
    /// The frame it was drawn in last, and when it was opened.
    drawn: u64,
    opened: f64,
    /// Whose words stand on the plaque, and since when.
    told: Option<(usize, f64)>,
    /// The one looked at last, as long as the pointer is over the case.
    over: Option<usize>,
}

pub(super) fn case_search() -> Id {
    Id::new("launcher_medal_search")
}

impl Case {
    /// Has the words of the achievement at `index` on the plaque, and its medal in sight.
    pub(crate) fn choose(&mut self, index: usize) {
        *self = Case { chosen: Some(index), reach: true, drawn: self.drawn, opened: self.opened, ..Case::default() };
    }

    /// The medals that lie in it now: as they are chosen and looked for.
    fn medals(&self, all: &[Medal]) -> Vec<Medal> {
        let query = self.query.trim().to_lowercase();
        all.iter().filter(|medal| self.shown.takes(medal) && (query.is_empty() || {
            let (name, asks) = achievement_words(medal.a, medal.earned);
            name.to_lowercase().contains(&query) || asks.to_lowercase().contains(&query)
        })).copied().collect()
    }
}

/// The one on the plaque before any is chosen: the last earned in a battle, the rarest of several; for
/// whoever has none, the nearest.
fn first(all: &[Medal], career: &Career) -> usize {
    let at = |medal: &&Medal| (!career.unlocks.get(medal.a.id).is_some_and(|unlock| unlock.earlier), career.achievements.get(medal.a.id).copied().unwrap_or(0), medal.a.tier, std::cmp::Reverse(medal.index));
    all.iter().filter(|medal| medal.earned).max_by_key(at)
        .or_else(|| all.iter().filter(|medal| !medal.a.hidden).max_by(|a, b| a.cast.total_cmp(&b.cast).then(b.a.tier.cmp(&a.a.tier)).then(b.index.cmp(&a.index))))
        .map_or(0, |medal| medal.index)
}

impl LauncherApp {
    /// The case; `natural`: in a page that scrolls whole. What was asked for in it.
    pub(crate) fn medals(&mut self, ui: &mut Ui, profile: &Profile, data: &CareerData, natural: bool) -> Option<Asked> {
        let career = &data.career;
        let all: Vec<Medal> = (0..achievements::ALL.len()).map(|index| Medal::of(index, career)).collect();
        let shortcuts = self.search_shortcuts_allowed(ui);
        self.case.tools(ui, &all, shortcuts);
        ui.add_space(space::XS);
        let (now, pass) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr());
        if pass > self.case.drawn + 2 {
            self.case.opened = now;
        }
        self.case.drawn = pass;
        let lying = self.case.medals(&all);
        let width = ui.available_width();
        let beside = width >= BESIDE;
        let plaque = (width * 0.30).clamp(PLAQUE.0, PLAQUE.1).floor();
        let wide = if beside { width - plaque - widgets::COLUMN_GAP } else { width };
        let chosen = *self.case.chosen.get_or_insert_with(|| first(&all, career));
        let top = ui.cursor().min;
        let mut looked = None;
        let mut asked = None;
        let still = self.capture.is_some();
        if natural {
            ui.allocate_ui(vec2(wide, 0.0), |ui| looked = self.case.lay(ui, &mut self.foundry, &lying, career, still));
        } else {
            let tall = ui.available_height() - if beside { 0.0 } else { STRIP + space::S };
            let area = self.record_scroll(ui, "medals").max_height(tall);
            ui.allocate_ui(vec2(wide, tall), |ui| {
                ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Backdrop(BG), |ui| looked = self.case.lay(ui, &mut self.foundry, &lying, career, still));
            });
        }
        let medal = &all[looked.unwrap_or(chosen).min(all.len() - 1)];
        if self.case.told.is_none_or(|(index, _)| index != medal.index) {
            self.case.told = Some((medal.index, now));
        }
        let since = self.case.told.map_or(0.0, |(_, since)| since);
        // (In a page that scrolls whole: in what is in sight of it, down to the case's own end.)
        if natural {
            ta_ui::scroll::plate_at_foot(ui);
        }
        let sight = ui.clip_rect();
        let end = ui.cursor().min.y;
        if beside {
            let left = top.x + wide + widgets::COLUMN_GAP;
            let (first, last) = if natural { (top.y.max(sight.min.y + 2.0), end.min(sight.max.y - 2.0)) } else { (top.y, ui.max_rect().max.y) };
            let rect = Rect::from_min_max(pos2(left, first), pos2(left + plaque, last.max(first + 200.0).min(first + 620.0)));
            asked = asked.or(self.plaque(ui, rect, medal, profile, data, since));
        } else {
            let tall = if natural && sight.height() < LOW { LOW_STRIP } else { STRIP };
            // (On the very edge of what is in sight: nothing of the medals gone by under it shows below it.)
            let low = if natural { end.min(sight.max.y - tall).max(top.y) } else { end + space::S - ui.spacing().item_spacing.y };
            let rect = Rect::from_min_size(pos2(top.x, low), vec2(width, tall));
            asked = asked.or(self.strip(ui, rect, medal, profile, data, since));
            if natural {
                ui.add_space(tall + space::S);
            }
        }
        asked
    }

    /// What there is to say of `medal`, on the plaque at `rect`.
    fn plaque(&mut self, ui: &mut Ui, rect: Rect, medal: &Medal, profile: &Profile, data: &CareerData, since: f64) -> Option<Asked> {
        let career = &data.career;
        let painter = ui.painter().clone();
        painter.add(metal::riveted_plate(ui.ctx(), rect, PANEL, 0.0));
        let inside = rect.shrink2(vec2(16.0, 14.0));
        let (width, middle) = (inside.width(), inside.center().x);
        let tint = badges::tier_color(medal.a.tier);
        let (name, asks) = achievement_words(medal.a, medal.earned);
        let words = |text: String, font: FontId, colour: Color32, rows: usize| lines(&painter, text, font, colour, width, rows, Align::Center);
        let name = words(name, strong(18.0), TEXT_BRIGHT, 2);
        let worth = words(format!("{} · {}", t(badges::tier_label(medal.a.tier)), tf("+{xp} XP", &[("xp", &grouped(medal.a.tier.reward()))])), strong(12.0), tint, 1);
        let asks = words(asks, body(13.0), TEXT, 4);
        // Where it stands: when it was earned and where; or how far it is.
        let stands = medal.stands(career).map(|line| words(line, strong(13.0), if medal.earned { CREAM } else { TEXT_BRIGHT }, 1));
        let left = (!medal.earned && !medal.a.hidden).then(|| words(to_go(medal.a, career), body(12.5), AMBER, 1));
        let battle = medal.earned.then(|| achievement_moment(medal.a, career)).flatten().map(|line| words(line, body(12.0), STEEL, 2));
        let picture = data.picture_folder.as_ref().filter(|_| medal.earned && data.pictures.contains(medal.a.id)).map(|dir| dir.join(format!("{}.jpg", medal.a.id)));
        let mut used = name.size().y + 3.0 + worth.size().y + 9.0 + asks.size().y + 21.0;
        used += stands.iter().chain(&battle).chain(&left).map(|line| line.size().y + 3.0).sum::<f32>();
        used += if medal.earned { BUTTON + 10.0 } else if left.is_some() { TRACK + 8.0 } else { 0.0 };
        // The medal and the picture share the rest: the picture only where it is large enough to be one.
        let rest = inside.height() - used;
        if rest < OVER {
            return self.low_plaque(ui, inside, medal, profile, data, since);
        }
        let mut shot = if picture.is_some() { (width * 0.5625).min(rest - 100.0) } else { 0.0 };
        if shot < 70.0 {
            shot = 0.0;
        }
        let size = (rest - if shot > 0.0 { shot + 12.0 } else { 0.0 }).clamp(OVER, 192.0).min(width);
        // (What is left over is over the medal and under it.)
        let spare = (rest - size - if shot > 0.0 { shot + 12.0 } else { 0.0 }).clamp(0.0, 60.0);
        let mut y = inside.min.y + spare * 0.4;
        let at = Rect::from_min_size(pos2(middle - size / 2.0, y), Vec2::splat(size));
        self.large(ui, &painter, at, medal, tint, since, rect);
        y = at.max.y + 4.0 + spare * 0.3;
        metal::outlined(&painter, pos2(middle, y), name.clone(), TEXT_BRIGHT);
        y += name.size().y + 3.0;
        painter.galley(pos2(middle, y), worth.clone(), tint);
        y += worth.size().y + 9.0;
        painter.galley(pos2(middle, y), asks.clone(), TEXT);
        y += asks.size().y + 10.0;
        painter.add(metal::seam(Rangef::new(inside.min.x + 6.0, inside.max.x - 6.0), y));
        y += 11.0;
        for line in stands.iter().chain(&battle) {
            painter.galley(pos2(middle, y), line.clone(), TEXT);
            y += line.size().y + 3.0;
        }
        if let Some(left) = &left {
            y += 3.0;
            let track = Rect::from_min_size(pos2(inside.min.x, y), vec2(width, TRACK));
            ta_ui::profiles::paint_xp_track(ui, track, medal.cast);
            y += TRACK + 5.0;
            painter.galley(pos2(middle, y), left.clone(), AMBER);
        }
        let mut asked = None;
        if shot > 0.0 && let Some(path) = picture {
            y += 6.0;
            let wide = shot / 0.5625;
            let at = Rect::from_min_size(pos2(middle - wide / 2.0, y), vec2(wide, shot)).round_to_pixels(ui.pixels_per_point());
            let rests = since + RESTS - ui.input(|i| i.time);
            if moment(ui, at, &path, medal.index, self.capture.is_none().then_some(rests)) {
                asked = Some(Asked::Picture(path));
            }
        }
        if medal.earned {
            asked = asked.or(showcase_at_foot(ui, inside, medal, profile, career));
        }
        asked
    }

    /// [`plaque`](Self::plaque) in a low window, or at a large interface scale, `inside` its edges: the medal
    /// beside its name, and under them as much of the rest as there is room for over the button.
    fn low_plaque(&mut self, ui: &mut Ui, inside: Rect, medal: &Medal, profile: &Profile, data: &CareerData, since: f64) -> Option<Asked> {
        const APART: f32 = 5.0;
        let career = &data.career;
        let painter = ui.painter().clone();
        let tint = badges::tier_color(medal.a.tier);
        // (Its cell has room round the medal for a laurel, which stands under the words' edge.)
        let at = Rect::from_min_size(inside.min - vec2(4.0, 3.0), Vec2::splat(BY_ITS_NAME));
        self.large(ui, &painter, at, medal, tint, since, inside);
        let left = at.max.x + 7.0;
        let (name, asks) = achievement_words(medal.a, medal.earned);
        let beside = |text: String, font: FontId, colour: Color32, rows: usize| lines(&painter, text, font, colour, inside.max.x - left, rows, Align::Min);
        let name = beside(name, strong(15.5), TEXT_BRIGHT, 2);
        let worth = beside(format!("{} · {}", t(badges::tier_label(medal.a.tier)), tf("+{xp} XP", &[("xp", &grouped(medal.a.tier.reward()))])), strong(11.5), tint, 1);
        let tall = name.size().y + 1.0 + worth.size().y;
        let mut y = (at.center().y - tall / 2.0).max(inside.min.y);
        metal::outlined(&painter, pos2(left, y), name.clone(), TEXT_BRIGHT);
        y += name.size().y + 1.0;
        painter.galley(pos2(left, y), worth.clone(), tint);
        y = (y + worth.size().y).max(at.max.y) + APART;
        let foot = inside.max.y - if medal.earned { BUTTON + APART } else { 0.0 };
        let words = |text: String, font: FontId, colour: Color32, rows: usize| lines(&painter, text, font, colour, inside.width(), rows, Align::Min);
        let mut under = vec![words(asks, body(12.5), TEXT, 3)];
        under.extend(medal.stands(career).map(|line| words(line, strong(12.5), if medal.earned { CREAM } else { TEXT_BRIGHT }, 1)));
        for line in under {
            if y + line.size().y > foot {
                break;
            }
            painter.galley(pos2(inside.min.x, y), line.clone(), TEXT);
            y += line.size().y + APART;
        }
        if medal.earned {
            // (Where it was earned: in two lines, in one, or not.)
            let battle = achievement_moment(medal.a, career).map(|line| [2, 1].map(|rows| words(line.clone(), body(12.0), STEEL, rows)));
            if let Some(line) = battle.into_iter().flatten().find(|line| y + line.size().y <= foot) {
                painter.galley(pos2(inside.min.x, y), line, STEEL);
            }
            return showcase_at_foot(ui, inside, medal, profile, career);
        }
        if !medal.a.hidden && y + TRACK <= foot {
            ta_ui::profiles::paint_xp_track(ui, Rect::from_min_size(pos2(inside.min.x, y), vec2(inside.width(), TRACK)), medal.cast);
            y += TRACK + APART;
            let left = words(to_go(medal.a, career), body(12.0), AMBER, 1);
            if y + left.size().y <= foot {
                painter.galley(pos2(inside.min.x, y), left, AMBER);
            }
        }
        None
    }

    /// [`plaque`](Self::plaque) as a strip along the foot.
    fn strip(&mut self, ui: &mut Ui, rect: Rect, medal: &Medal, profile: &Profile, data: &CareerData, since: f64) -> Option<Asked> {
        let career = &data.career;
        let painter = ui.painter().clone();
        painter.add(metal::riveted_plate(ui.ctx(), rect, PANEL, 0.0));
        // (Nothing under it is pressed through it.)
        ui.interact(rect, ui.id().with("medal_strip"), Sense::click());
        let tint = badges::tier_color(medal.a.tier);
        let size = rect.height() - 10.0;
        let at = Rect::from_min_size(rect.min + vec2(12.0, 5.0), Vec2::splat(size));
        self.large(ui, &painter, at, medal, tint, since, rect);
        let mut asked = None;
        let left = at.max.x + 10.0;
        let mut right = rect.max.x - 14.0;
        if medal.earned {
            // (The words beside it keep two fifths of the strip: a long language sets the button's smaller.)
            let most = (right - left) * 0.6;
            let wide = ActionButton::secondary(showcase_label(medal, profile)).height(28.0).within(most).width_in(ui);
            let button = Rect::from_center_size(pos2(right - wide / 2.0, rect.center().y), vec2(wide, 28.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(button).id_salt("showcase").layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
            asked = showcase(&mut child, medal, profile, career, 28.0, most);
            right = button.min.x - 12.0;
        }
        let room = right - left;
        let (name, asks) = achievement_words(medal.a, medal.earned);
        let name = widgets::fitted_galley(ui, |size| RichText::new(&name).font(strong(size)), 15.5, room, 0.8);
        let line = |text: String, font: FontId, colour: Color32, rows: usize| {
            let mut job = egui::text::LayoutJob::simple(text, font, colour, room.max(1.0));
            job.wrap.max_rows = rows;
            painter.layout_job(job)
        };
        let asks = line(asks, body(12.0), TEXT, 2);
        let stands = [Some(t(badges::tier_label(medal.a.tier)).to_string()), medal.stands(career), (!medal.earned && !medal.a.hidden).then(|| to_go(medal.a, career))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        // (Where the strip is low, only as much of it as there is room for.)
        let stands = Some(line(stands, body(12.0), tint, 1)).filter(|line| name.size().y + asks.size().y + line.size().y + 2.0 <= rect.height() - 4.0);
        let mut y = rect.center().y - (name.size().y + 1.0 + asks.size().y + stands.as_ref().map_or(0.0, |line| line.size().y + 1.0)) / 2.0;
        metal::outlined(&painter, pos2(left, y), name.clone(), TEXT_BRIGHT);
        y += name.size().y + 1.0;
        painter.galley(pos2(left, y), asks.clone(), TEXT);
        y += asks.size().y + 1.0;
        if let Some(stands) = stands {
            painter.galley(pos2(left, y), stands, tint);
        }
        asked
    }

    /// The medal on the plaque at `rect`, turning to the pointer wherever that is in the page (`near`: the
    /// plaque). Its metal rises as its words come up.
    #[allow(clippy::too_many_arguments)]
    fn large(&mut self, ui: &Ui, painter: &Painter, rect: Rect, medal: &Medal, tint: Color32, since: f64, near: Rect) {
        let ctx = ui.ctx();
        let still = motion::reduced(ctx) || motion::still(ctx) || self.capture.is_some();
        let come = if still { 1.0 } else { motion::progress(ui.input(|i| i.time), since, 0.55) };
        if come < 1.0 {
            ctx.request_repaint();
        }
        if medal.earned {
            widgets::soft_glow(painter, rect.center(), 0.0, rect.width() * 0.62, tint.gamma_multiply(0.16));
        }
        let cast = if medal.earned { 1.0 } else { medal.cast * motion::out_cubic(come) };
        let reach = Rect::from_min_max(pos2(ui.max_rect().min.x.min(near.min.x), ui.clip_rect().min.y), near.max);
        let stance = foundry::follows(ui, Id::new("medal_on_the_plaque"), rect, reach);
        self.foundry.paint(ui, painter, rect, medal.piece(), stance, cast, 1.0);
    }
}

/// `text` in at most `rows` lines, from where it is put on or (`halign`) centred there.
fn lines(painter: &Painter, text: String, font: FontId, colour: Color32, width: f32, rows: usize, halign: Align) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, font, colour, width.max(1.0));
    job.halign = halign;
    job.wrap.max_rows = rows;
    painter.layout_job(job)
}

/// Whether the commander's plate shows the achievement.
fn showcased(medal: &Medal, profile: &Profile) -> bool {
    profile.showcase.iter().any(|id| id == medal.a.id)
}

fn showcase_label(medal: &Medal, profile: &Profile) -> &'static str {
    if showcased(medal, profile) { n("REMOVE FROM YOUR PROFILE") } else { n("SHOW ON YOUR PROFILE") }
}

/// Whether an earned achievement is shown on the commander's plate, and what that is to be from now on: a
/// button `tall` high and `most` wide at the most.
fn showcase(ui: &mut Ui, medal: &Medal, profile: &Profile, career: &Career, tall: f32, most: f32) -> Option<Asked> {
    let on = showcased(medal, profile);
    let shown = achievements::on_show(&profile.showcase, career);
    let full = shown.len() >= MAX_SHOWCASE;
    let button = ui.add_enabled(on || !full, ActionButton::secondary(showcase_label(medal, profile)).height(tall).within(most)).disabled_tip(t("Your profile shows up to five achievements: remove one first."));
    button.clicked().then(|| {
        let mut list: Vec<String> = shown.iter().filter(|a| a.id != medal.a.id).map(|a| a.id.to_string()).collect();
        if !on { list.push(medal.a.id.to_string()) }
        Asked::Showcase(list)
    })
}

/// [`showcase`]'s button along the plaque's foot, `inside` the plaque's edges.
fn showcase_at_foot(ui: &mut Ui, inside: Rect, medal: &Medal, profile: &Profile, career: &Career) -> Option<Asked> {
    let button = Rect::from_min_max(pos2(inside.min.x, inside.max.y - BUTTON), inside.max);
    let mut child = ui.new_child(UiBuilder::new().max_rect(button).id_salt("showcase").layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    showcase(&mut child, medal, profile, career, BUTTON, inside.width())
}

/// The picture of the moment an achievement was earned, at `rect`: whether it was pressed. It is read in
/// `rests` seconds, if it is still asked for then, and comes up as it comes in (None: as it is there, in
/// captures).
fn moment(ui: &mut Ui, rect: Rect, path: &std::path::Path, index: usize, rests: Option<f64>) -> bool {
    let response = ui.interact(rect, ui.id().with(("moment", index)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t("The battle the moment it was earned")));
    ui.painter().rect_filled(rect, CornerRadius::ZERO, BG_DEEP);
    // (One looked at a moment ago is there at once.)
    let picture = match rests.filter(|rests| *rests > 0.0) {
        Some(rests) => {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(rests));
            ta_ui::profiles::picture_known(ui.ctx(), path).unwrap_or(Picture::Reading)
        }
        None => ta_ui::profiles::picture(ui.ctx(), path),
    };
    let quick = |long: f32| if rests.is_none() || motion::reduced(ui.ctx()) { 0.0 } else { long };
    let come = motion::smooth(ui.ctx().animate_bool_with_time(response.id.with("come"), matches!(picture, Picture::Ready(_)), quick(0.2)));
    match picture {
        Picture::Ready(texture) => {
            let hot = motion::smooth(ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), quick(0.18)));
            let uv = super::deck::window(texture.size_vec2(), rect, 1.0 - 0.05 * hot, Vec2::ZERO);
            ui.painter().image(texture.id(), rect, uv, Color32::from_gray((226.0 + 29.0 * hot) as u8).gamma_multiply(come));
        }
        Picture::Reading => {}
        Picture::Failed => {
            let words = widgets::wrapped_galley(ui, RichText::new(t("The picture of this moment could not be read: it may be damaged.")).font(body(11.5)).color(STEEL), rect.width() - 12.0);
            ui.painter().with_clip_rect(rect).galley(rect.center() - words.size() / 2.0, words, STEEL);
        }
    }
    ui.painter().add(metal::bezel(rect, 2.0, false));
    widgets::focus_ring(ui, &response, rect);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Open the picture"));
    response.clicked()
}

impl Case {
    /// Which medals lie in it, and what is looked for, in one row.
    fn tools(&mut self, ui: &mut Ui, all: &[Medal], shortcuts: bool) {
        let labels = Shown::ALL.map(|shown| (shown, format!("{} {}", t(shown.label()), all.iter().filter(|medal| shown.takes(medal)).count())));
        let options: Vec<(Shown, &str)> = labels.iter().map(|(shown, label)| (*shown, label.as_str())).collect();
        ui.horizontal(|ui| {
            let room = ui.available_width();
            let search = (room * 0.28).clamp(120.0, 300.0);
            ui.allocate_ui(vec2(room - search - ui.spacing().item_spacing.x, widgets::CONTROL_HEIGHT), |ui| widgets::segmented_raw_fill(ui, &mut self.shown, &options));
            library::search(ui, &mut self.query, case_search(), t("Search achievements…"), ui.available_width(), shortcuts);
        });
    }

    /// The trays with `medals` on them. Returns the one looked at: under the pointer, or with the keyboard's
    /// focus.
    fn lay(&mut self, ui: &mut Ui, foundry: &mut Foundry, medals: &[Medal], career: &Career, still: bool) -> Option<usize> {
        if medals.is_empty() {
            if library::no_results(ui, t("No achievements match your filters."), self.shown != Shown::All || !self.query.is_empty(), |_| {}) {
                (self.shown, self.query) = (Shown::All, String::new());
            }
            return None;
        }
        let (trays, tall) = trays(ui.available_width(), medals);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        let away = area.min.to_vec2();
        let ctx = ui.ctx().clone();
        let quiet = still || motion::reduced(&ctx) || motion::still(&ctx);
        // The lamp goes with the pointer, and comes on and goes out by degrees: the last place it was.
        let id = ui.id().with("lamp");
        let pointer = ctx.pointer_hover_pos().filter(|_| !quiet && ui.rect_contains_pointer(area));
        let on = motion::smooth(ctx.animate_bool_with_time(id, pointer.is_some(), if quiet { 0.0 } else { 0.25 }));
        let lamp = pointer.or_else(|| ui.data(|d| d.get_temp::<Pos2>(id)));
        if let Some(lamp) = pointer {
            ui.data_mut(|d| d.insert_temp(id, lamp));
        }
        let light = |at: Pos2| {
            let near = lamp.map_or(0.0, |lamp| (1.0 - (at.distance(lamp) / REACH).powi(2)).max(0.0).powi(2));
            egui::lerp(0.93..=(DUSK + (1.0 - DUSK) * near), on)
        };
        // As it is opened the light runs over it from where the page's tabs are.
        let since = ((ui.input(|i| i.time) - self.opened) as f32).max(0.0);
        let opened = |at: Pos2| if quiet { 1.0 } else { motion::smooth(motion::clamp01((since - at.distance(pos2(area.center().x, ui.clip_rect().min.y)) / RUNS) / LIGHTS)) };
        if !quiet && since < LIGHTS + 1.0 {
            ctx.request_repaint();
        }
        let mut looked = None;
        for tray in &trays {
            let rect = tray.rect.translate(away);
            if ui.is_rect_visible(rect) {
                tray_plate(ui, rect, tray.kind, career);
                if on > 0.0 && let Some(lamp) = lamp {
                    widgets::soft_glow(&ui.painter().with_clip_rect(ui.clip_rect().intersect(rect.shrink(1.0))), lamp, 0.0, REACH * 1.15, Color32::from_rgb(255, 226, 170).gamma_multiply(0.105 * on));
                }
            }
            for (medal, at) in &tray.medals {
                let rect = at.translate(away);
                let response = ui.interact(rect, ui.id().with(medal.a.id), Sense::click());
                response.widget_info(|| {
                    let (name, asks) = achievement_words(medal.a, medal.earned);
                    WidgetInfo::selected(WidgetType::SelectableLabel, true, self.chosen == Some(medal.index), [Some(format!("{name}: {asks}")), medal.stands(career)].into_iter().flatten().collect::<Vec<_>>().join(" · "))
                });
                widgets::reveal_focus(ui, &response);
                if self.reach && self.chosen == Some(medal.index) {
                    ui.scroll_to_rect(rect.expand2(vec2(0.0, 40.0)), Some(Align::Center));
                    self.reach = false;
                }
                if response.hovered() || response.has_focus() {
                    looked = Some(medal.index);
                }
                if response.clicked() {
                    ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
                    self.chosen = Some(medal.index);
                }
                if ui.is_rect_visible(rect) {
                    self.lie(ui, foundry, rect, medal, light(rect.center()) * (0.16 + 0.84 * opened(rect.center())), &response);
                }
            }
        }
        // (From one to the next the plaque goes on telling of the last: not of the chosen one in between.)
        self.over = looked.or(self.over.filter(|&index| ui.rect_contains_pointer(area) && medals.iter().any(|medal| medal.index == index)));
        self.over
    }

    /// One medal in its place on the tray.
    fn lie(&self, ui: &Ui, foundry: &mut Foundry, rect: Rect, medal: &Medal, light: f32, response: &Response) {
        let painter = ui.painter();
        let (middle, radius) = (rect.center() + vec2(0.0, rect.height() * 0.008), rect.width() * 0.43);
        // The hollow it lies in: dark, its lower edge caught by the light.
        painter.circle_filled(middle, radius, Color32::from_black_alpha(96));
        painter.circle_stroke(middle + vec2(0.0, 1.0), radius, Stroke::new(1.0, Color32::from_white_alpha((20.0 * light) as u8)));
        painter.circle_stroke(middle, radius, Stroke::new(1.0, Color32::from_black_alpha(150)));
        if medal.earned {
            // Its shadow in the hollow.
            widgets::soft_glow(painter, middle + vec2(1.5, 4.0), radius * 0.72, radius * 1.12, Color32::from_black_alpha(150));
        }
        plate::medal(ui, foundry, rect, medal.piece(), medal.cast, light, response);
        if self.chosen == Some(medal.index) {
            painter.circle_stroke(middle, radius + 3.0, Stroke::new(1.5, AMBER));
        }
        widgets::focus_ring(ui, response, rect);
        response.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

/// A tray at `rect`, its name on a plate at its head: of brass once every medal of its kind is earned.
fn tray_plate(ui: &Ui, rect: Rect, kind: Category, career: &Career) {
    let painter = ui.painter();
    painter.add(metal::well(rect, LINING));
    // (Lit from over the case, and darker down in it.)
    painter.add(metal::vgrad(Rect::from_min_max(rect.min + vec2(1.0, 1.0), pos2(rect.max.x - 1.0, rect.min.y + 90.0_f32.min(rect.height() - 2.0))), Color32::from_rgba_unmultiplied(255, 236, 196, 11), Color32::TRANSPARENT));
    painter.rect_stroke(rect.expand(1.5), CornerRadius::same(3), Stroke::new(2.0, INSET.lerp_to_gamma(STEEL_DIM, 0.45)), StrokeKind::Outside);
    let of = achievements::ALL.iter().filter(|a| a.category == kind);
    let (total, earned) = (of.clone().count(), of.filter(|a| a.is_unlocked(career)).count());
    let full = earned == total;
    let letters = |text: String, size: f32, colour: Color32| widgets::galley(ui, RichText::new(text).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(1.4)).color(colour));
    let name = letters(t(badges::category_label(kind)).to_string(), 12.0, Color32::PLACEHOLDER);
    let count = letters(format!("{earned} / {total}"), 12.0, Color32::PLACEHOLDER);
    let plate = Rect::from_min_size(rect.min + vec2(LIP, 7.0), vec2(name.size().x + count.size().x + 48.0, 22.0)).round_to_pixels(ui.pixels_per_point());
    painter.add(metal::slab(ui.ctx(), plate, if full { metal::Slab::Brass } else { metal::Slab::Steel }, 0.0, false));
    for x in [plate.min.x + 7.0, plate.max.x - 7.0] {
        painter.add(metal::rivet(pos2(x, plate.center().y), 2.2));
    }
    let ink = if full { INSET } else { CREAM };
    metal::slab_text(painter, pos2(plate.min.x + 16.0 + name.size().x / 2.0, plate.center().y), name, !full, ink, false);
    metal::slab_text(painter, pos2(plate.max.x - 16.0 - count.size().x / 2.0, plate.center().y), count, !full, if full { INSET } else { AMBER }, false);
    // How many of each metal, at the tray's other end.
    let mut x = rect.max.x - LIP - 2.0;
    let mut cells: Vec<(Tier, usize, usize)> = Vec::new();
    for tier in Tier::ALL {
        let of = achievements::ALL.iter().filter(|a| a.category == kind && a.tier == tier);
        let (total, earned) = (of.clone().count(), of.filter(|a| a.is_unlocked(career)).count());
        if total > 0 {
            cells.push((tier, earned, total));
        }
    }
    for (tier, earned, total) in cells {
        let words = widgets::galley(ui, RichText::new(format!("{earned}/{total}")).font(strong(11.5)).color(if earned == total { TEXT } else { STEEL }));
        let wide = words.size().x + 15.0;
        if x - wide < plate.max.x + 10.0 {
            break;
        }
        let y = plate.center().y;
        painter.galley(pos2(x - words.size().x, y - words.size().y / 2.0), words, STEEL);
        let dot = pos2(x - wide + 4.5, y);
        painter.circle_filled(dot, 4.5, badges::tier_color(tier));
        painter.circle_stroke(dot, 4.5, Stroke::new(1.0, Color32::from_black_alpha(170)));
        painter.add(Shape::circle_filled(dot - vec2(1.2, 1.4), 1.3, Color32::from_white_alpha(110)));
        x -= wide + 12.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(career: &Career) -> Vec<Medal> {
        (0..achievements::ALL.len()).map(|index| Medal::of(index, career)).collect()
    }

    /// Every achievement has its place in the case at any width, none over another, each on its kind's tray.
    #[test]
    fn every_medal_has_its_place() {
        let medals = all(&Career::default());
        for width in [230.0, 420.0, 580.0, 860.0, 1240.0] {
            let (trays, tall) = trays(width, &medals);
            assert_eq!(trays.iter().map(|tray| tray.medals.len()).sum::<usize>(), medals.len());
            let mut foot = 0.0;
            for tray in &trays {
                assert!(tray.rect.min.y >= foot && tray.rect.width() <= width + 0.1);
                foot = tray.rect.max.y;
                for (k, (medal, at)) in tray.medals.iter().enumerate() {
                    assert_eq!(medal.a.category, tray.kind);
                    assert!(tray.rect.contains_rect(*at), "{width}: {at:?} on {:?}", tray.rect);
                    assert!(tray.medals[k + 1..].iter().all(|(_, other)| !at.shrink(0.5).intersects(other.shrink(0.5))), "{width}");
                }
            }
            assert!((foot - tall).abs() < 0.5);
        }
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
        // Asked for from elsewhere, one is found whatever the case was showing.
        case.choose(achievements::find("career_kills_1000").unwrap().index());
        assert!(ids(&case).len() == all.len() && case.reach);
    }

    /// Before any is chosen the plaque has the last earned in battle; for who has none, the nearest.
    #[test]
    fn the_plaque_begins_with_the_last_earned() {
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
