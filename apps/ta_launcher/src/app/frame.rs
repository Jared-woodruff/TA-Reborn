//! The launcher's frame: the etched wall the window is, the two sides' signs standing out of it, the logo, the
//! conduits that come down to the pages' buttons, the controls over the page and the strip along the foot.
//!
//! What is only seen is painted once, behind everything ([`LauncherApp::frame_behind`]); the pages, their buttons and
//! the controls are put over it. [`Plan`] says where everything goes, in a window of any size.

use egui::emath::GuiRounding as _;
use egui::{Id, Rangef, Vec2};
use ta_ui::hall::{Sign, Stands};
use ta_ui::steel::{Lamp, Piece, Way, Works};

use super::*;

/// What the wall is on the whole: what a page's lists fade into where there is more of them.
pub(crate) const WALL: Color32 = BG;
/// Width of the narrow rail of icons in a small window.
const SMALL_RAIL: f32 = 58.0;
/// Height of a small window's header (the profile control's 52 points in it), of its foot, and its emblem's size.
pub(super) const SMALL_HEAD: f32 = 72.0;
const SMALL_FOOT: f32 = 44.0;
const SMALL_EMBLEM: f32 = 34.0;

/// Where the frame's parts are in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    pub window: Rect,
    /// A small window's: a header over everything, and a rail of icons.
    pub compact: bool,
    /// The pages' column, the strip of controls over the page, the one along the foot, and the room for a page between.
    pub rail: Rect,
    pub head: Rect,
    pub foot: Rect,
    pub page: Rect,
    /// The logo's letters; and PLAY, at the rail's foot.
    pub logo: Rect,
    pub play: Rect,
    /// How heavy its steel is.
    weight: f32,
    /// The conduits to the pages' buttons: the leftmost, and from one to the next.
    first: f32,
    apart: f32,
    /// The buttons: from where to where, the top of the first, from one's top to the next one's, and how high each is.
    across: Rangef,
    top: f32,
    step: f32,
    high: f32,
}

/// How far `v` is from `a` to `b`: 0 before it, 1 past it.
fn share(v: f32, a: f32, b: f32) -> f32 { ((v - a) / (b - a)).clamp(0.0, 1.0) }

impl Plan {
    pub(crate) fn of(ctx: &egui::Context) -> Plan {
        let window = ctx.content_rect();
        Plan::new(window, compact_layout(window.size()))
    }

    pub(crate) fn new(window: Rect, compact: bool) -> Plan {
        if compact { Plan::small(window) } else { Plan::whole(window) }
    }

    /// How heavy the window's steel is: the pages' is as heavy.
    pub(crate) fn weight(&self) -> f32 { self.weight }

    /// In a small window: the header and the foot from side to side, the rail between them.
    fn small(window: Rect) -> Plan {
        let head = window.with_max_y(window.min.y + SMALL_HEAD);
        let foot = window.with_min_y((window.max.y - SMALL_FOOT).max(head.max.y));
        let rail = Rect::from_min_max(pos2(window.min.x, head.max.y), pos2(window.min.x + SMALL_RAIL, foot.min.y));
        let none = Rect::from_min_size(window.min, Vec2::ZERO);
        Plan {
            window, compact: true, rail, head, foot, logo: none, play: none,
            page: Rect::from_min_max(pos2(rail.max.x, head.max.y), pos2(window.max.x, foot.min.y)),
            weight: 0.62, first: 0.0, apart: 0.0, across: Rangef::new(6.0, SMALL_RAIL - 6.0), top: 0.0, step: 0.0, high: 0.0,
        }
    }

    /// In any other: the pages' column as tall as the window, its steel heavier and further apart the wider that is, and
    /// everything looser the taller it is.
    fn whole(window: Rect) -> Plan {
        let (wide, tall) = (share(window.width(), 1000.0, 1560.0), share(window.height(), 640.0, 860.0));
        let by = |t: f32, a: f32, b: f32| a + (b - a) * t;
        let width = by(wide, 228.0, 396.0).round();
        let (head, foot) = (by(tall, 66.0, 84.0).round(), by(tall, 44.0, 64.0).round());
        let (first, apart) = (by(wide, 12.0, 25.0), by(wide, 8.2, 13.4));
        let left = (first + (PAGES.len() - 1) as f32 * apart + by(wide, 13.0, 37.0)).round();
        let right = (width - by(wide, 4.0, 34.0)).round();
        let logo_width = width + 6.0 - left;
        let logo = Rect::from_min_size(window.min + vec2(left - 6.0, by(tall, 14.0, 22.0).round()), vec2(logo_width, ta_ui::logo::flat_height(logo_width)));
        // PLAY's room at the foot, and over it a line that says how the game stands, is kept on every page: the buttons
        // over it never move.
        let (play, under) = (by(tall, 46.0, 58.0).round(), by(tall, 12.0, 24.0).round());
        let play = Rect::from_min_max(pos2(window.min.x + by(wide, 10.0, 20.0).round(), window.max.y - under - play), pos2(window.min.x + right, window.max.y - under));
        let top = (logo.max.y + by(tall, 14.0, 34.0)).round();
        let step = ((play.min.y - PLAY_SAYS - 8.0 - top) / PAGES.len() as f32).clamp(38.0, 60.0).floor();
        let rail = window.with_max_x(window.min.x + width);
        Plan {
            window, compact: false, rail, logo, play,
            head: Rect::from_min_max(rail.right_top(), pos2(window.max.x, window.min.y + head)),
            foot: Rect::from_min_max(pos2(rail.max.x, window.max.y - foot), window.max),
            page: Rect::from_min_max(pos2(rail.max.x, window.min.y + head), pos2(window.max.x, window.max.y - foot)),
            weight: if wide < 0.25 { 0.74 } else if wide < 0.6 { 0.86 } else { 1.0 },
            first: window.min.x + first, apart, across: Rangef::new(window.min.x + left, window.min.x + right),
            top, step, high: (step - 12.0).clamp(30.0, 42.0),
        }
    }

    /// Where the button of the page in this `place` of the rail is.
    pub(crate) fn button(&self, place: usize) -> Rect {
        Rect::from_x_y_ranges(self.across, Rangef::new(0.0, self.high)).translate(vec2(0.0, self.top + self.step * place as f32))
    }

    /// The conduit that goes to it: the last page's is the leftmost, so none crosses another.
    fn conduit(&self, place: usize) -> f32 { self.first + (PAGES.len() - 1 - place) as f32 * self.apart }

    /// The line of words along its foot.
    fn line(&self) -> Rect { Rect::from_x_y_ranges(self.foot.x_range(), self.foot.center().y - 9.0..=self.foot.center().y + 9.0) }

    /// What its plates go by: the pages' buttons have a column of their own, which ends behind them; and no seam runs
    /// across the words that stand straight on the wall: the page's (its title, and what is over its frames), the logo,
    /// what PLAY has to say, the foot's line, a small window's header.
    fn stands(&self) -> Stands {
        let page = Rect::from_min_max(self.page.min + vec2(0.0, 8.0), pos2(self.window.max.x, self.foot.min.y + 1.0));
        if self.compact { return Stands { column: None, words: vec![page, self.head.with_max_y(page.min.y), self.foot.with_max_y(self.window.max.y + 1.0)] }; }
        Stands {
            column: Some((self.across.max - 20.0).round()),
            words: vec![page, self.logo.expand(6.0), self.play.with_min_y(self.play.min.y - PLAY_SAYS - 4.0), self.line().expand2(vec2(0.0, 2.0))],
        }
    }

    /// The bare wall under the pages' buttons: down to what PLAY has to say, or (`alone`: it does not stand there) to the
    /// window's foot.
    fn wall(&self, alone: bool) -> Rect {
        let foot = if alone { self.window.max.y } else { self.play.min.y - PLAY_SAYS - 4.0 };
        let top = (self.button(PAGES.len() - 1).max.y + 8.0).min(foot);
        Rect::from_min_max(pos2(self.window.min.x + 4.0, top), pos2(self.rail.max.x - 10.0, foot))
    }

    /// How high something may lie along the window's foot: clear of its words and its bar, and of PLAY.
    fn floor(&self) -> f32 {
        let under = |rect: Rect, high: f32| (rect.height() - high) / 2.0 - 1.0;
        let words = under(self.foot, if self.foot.height() >= 58.0 { 32.0 } else { 24.0 });
        if self.compact { words } else { words.min(self.window.max.y - self.play.max.y - 3.0) }
    }

    /// Where the Arm's sign hangs on the wall: under the pages' buttons, clear of PLAY (`alone`: it does not stand
    /// there), on a plate of its own; the Core's, fainter, behind the controls over the page and its title. (Where there
    /// is the room to make them out.)
    fn signs(&self, alone: bool) -> [Option<Sign>; 2] {
        if self.compact { return [None, None]; }
        let room = Rangef::new(self.button(PAGES.len() - 1).max.y + 18.0, if alone { self.window.max.y - 20.0 } else { self.play.min.y - PLAY_SAYS - 6.0 });
        // (The Arm's is wider than it is tall: 0.77 of its square.)
        const TALL: f32 = 0.77;
        let size = ((room.span() - 34.0) / TALL).min(self.rail.width() - 84.0).min(340.0);
        let arm = (size >= 104.0).then(|| {
            let rect = Rect::from_center_size(pos2(self.window.min.x + (self.rail.width() - 6.0) / 2.0, room.center()), Vec2::splat(size)).round_ui();
            Sign { rect, arm: true, strength: 1.0, plate: Some(Rect::from_center_size(rect.center(), vec2(size + 36.0, size * TALL + 34.0)).round_ui()) }
        });
        let core = (self.window.height() >= 800.0 && self.page.width() >= 960.0).then(|| {
            let rect = Rect::from_center_size(self.head.min + vec2(24.0 + self.page.width() * 0.295, 112.0), Vec2::splat(236.0)).round_ui();
            Sign { rect, arm: false, strength: 0.42, plate: None }
        });
        [arm, core]
    }
}

/// Where the controls over the page stand, and where the conduit they hang on comes down ([`LauncherApp::controls`]).
struct Controls { finder: Rect, music: Rect, profile: Rect, down: f32 }

/// How much room there is over PLAY for what it has to say.
const PLAY_SAYS: f32 = 20.0;

impl LauncherApp {
    /// All of the frame that is only seen, behind everything else of the window.
    pub(super) fn frame_behind(&self, ui: &Ui, plan: &Plan) {
        let (ctx, painter) = (ui.ctx(), ui.painter());
        // (Where PLAY does not stand under the pages' buttons, the Arm's sign has its room as well.)
        let alone = self.page == Page::Play || self.detection.install().is_none();
        let (mut signs, wall) = (plan.signs(alone), (!plan.compact).then(|| plan.wall(alone)));
        // (In season something else hangs there, with the sign in it or without.)
        if let Some(season) = wall.and_then(|wall| ta_ui::seasonal::sign(ctx, wall, alone)) {
            signs[0] = season.map(|rect| Sign { rect: rect.round_ui(), arm: true, strength: 1.0, plate: None });
        }
        ta_ui::hall::paint(painter, plan.window, &plan.stands(), &signs.into_iter().flatten().collect::<Vec<_>>());
        let season = |stands: &[Rect]| {
            let (top, room) = if plan.compact { (Rangef::point(0.0), 0.0) } else { (Rangef::new(plan.rail.max.x, plan.window.max.x), plan.head.height() - 6.0) };
            ta_ui::seasonal::hall(painter, &ta_ui::seasonal::Hall { window: plan.window, top, room, stands, wall, floor: alone, foot: plan.floor() });
            ta_ui::seasonal::background(painter, plan.window);
        };
        if plan.compact { return season(&[]); }
        let mut works = Works::new(ctx, plan.weight);
        if let Some(plate) = signs[0].and_then(|sign| sign.plate) {
            // (Four bolts hold it.)
            let bolts = plate.shrink(11.0);
            for at in [bolts.left_top(), bolts.right_top(), bolts.left_bottom(), bolts.right_bottom()] { works.put(Piece::Bolt, at); }
        }
        // The leftmost first: each one's shadow falls under the next.
        let over = plan.window.min.y - 20.0;
        for place in (0..PAGES.len()).rev() {
            let (x, button) = (plan.conduit(place), plan.button(place));
            let y = button.center().y;
            works.conduit(pos2(x, over), pos2(x, y));
            works.conduit(pos2(x, y), pos2(button.min.x + 2.0, y));
            works.put(Piece::BottomLeft, pos2(x, y));
            works.put(Piece::SleeveH, pos2(button.min.x - 4.0, y));
            if plan.rail.max.x + 24.0 - button.max.x >= 42.0 { works.ring(pos2(button.max.x, y), Way::Right); }
        }
        painter.add(works.done());
        let Controls { finder, music, profile, down } = self.controls(ui, plan);
        season(&[finder, music, profile, Rect::from_min_max(pos2(down - 7.0, plan.window.min.y), pos2(down + 7.0, finder.center().y))]);
    }

    /// Where the controls over the page stand, from left to right: the box for everything, the music, the profile; and
    /// where the conduit they hang on comes down.
    fn controls(&self, ui: &Ui, plan: &Plan) -> Controls {
        let (cy, tall) = (plan.head.max.y - 33.0, plan.head.height() >= 76.0);
        let gap = if plan.head.width() >= 900.0 { 20.0 } else { 12.0 };
        let right = plan.head.max.x - page_margin(false);
        // (The profile control as wide as its name and rank want, in the room the others leave.)
        let music = 92.0;
        let least = 190.0 + gap + music + gap + 44.0;
        let wide = self.profile_widget_width(ui).clamp(200.0, (plan.head.width() - page_margin(false) - least).clamp(200.0, 340.0));
        let row = |right: f32, wide: f32, high: f32| Rect::from_min_max(pos2(right - wide, cy - high / 2.0), pos2(right, cy + high / 2.0));
        let profile = row(right, wide, if tall { 54.0 } else { 48.0 });
        let music = row(profile.min.x - gap, music, 38.0);
        let room = music.min.x - gap - (plan.head.min.x + 44.0);
        let finder = row(music.min.x - gap, Self::finder_plate_width(room, 38.0), 38.0);
        Controls { finder, music, profile, down: finder.min.x - if plan.head.width() >= 900.0 { 40.0 } else { 26.0 } }
    }

    /// The logo and the controls over the page.
    pub(super) fn header(&mut self, ui: &mut Ui, plan: &Plan) {
        self.logo(ui, plan);
        // The conduit they hang on: down from over the window, through them, and out at its side.
        let Controls { finder, music, profile, down } = self.controls(ui, plan);
        let cy = finder.center().y;
        let mut works = Works::new(ui.ctx(), 0.86);
        works.conduit(pos2(down, plan.window.min.y - 20.0), pos2(down, cy));
        for (from, to) in [(down, finder.min.x), (finder.max.x, music.min.x), (music.max.x, profile.min.x), (profile.max.x, plan.window.max.x + 20.0)] {
            works.conduit(pos2(from - 2.0, cy), pos2(to + 2.0, cy));
        }
        works.put(Piece::BottomLeft, pos2(down, cy));
        for x in [finder.min.x - 4.0, finder.max.x + 4.0, music.min.x - 4.0, music.max.x + 4.0, profile.min.x - 4.0, profile.max.x + 4.0] {
            works.put(Piece::SleeveH, pos2(x, cy));
        }
        ui.painter().add(works.done());

        self.finder_plate(ui, finder);
        self.music_switch(ui, music);
        let mut control = ui.new_child(UiBuilder::new().id_salt("profile_control").max_rect(profile).layout(Layout::top_down(Align::Min)));
        self.profile_widget(&mut control);
    }

    /// The logo at the head of the rail, the website's link: under the pointer (or with the keys) it brightens, and says
    /// where it leads.
    fn logo(&mut self, ui: &mut Ui, plan: &Plan) {
        let logo = ui.interact(plan.logo, ui.id().with("project_logo"), egui::Sense::click());
        let hot = link_heat(ui, &logo);
        let painter = ui.painter();
        if hot > 0.0 {
            let glow = plan.logo.expand(10.0);
            painter.add(egui::Shadow { offset: [0, 0], blur: 26, spread: 0, color: LIVE.gamma_multiply(0.16 * hot) }.as_shape(glow.shrink(8.0), CornerRadius::ZERO));
        }
        ta_ui::logo::flat(painter, plan.logo.min, plan.logo.width(), Color32::WHITE);
        if hot > 0.0 {
            let address = widgets::galley(ui, RichText::new(WEBSITE_LABEL).font(strong(11.0)));
            let at = pos2(plan.logo.center().x - address.size().x / 2.0 - 7.0, plan.logo.max.y + 2.0).round();
            let ink = CREAM.gamma_multiply(hot);
            let (top, foot) = metal::cap_band(&address);
            out_arrow(painter, pos2(at.x + address.size().x + 9.0, at.y + (top + foot) / 2.0), 3.4, ink);
            painter.galley_with_override_text_color(at, address, ink);
        }
        ta_ui::seasonal::logo_flat(painter, plan.logo);
        widgets::focus_ring(ui, &logo, plan.logo.expand(3.0));
        self.website_link(logo);
    }

    /// The pages' buttons down the rail, and PLAY at its foot (on every page but Play's own, which has it).
    pub(super) fn nav(&mut self, ui: &mut Ui, plan: &Plan) {
        // (By a name of their own: whether PLAY stands under them or not, a page's button is the same one, and keeps the
        // keys that opened it.)
        let rail = &mut ui.new_child(UiBuilder::new().id(Id::new("launcher_rail_pages")).max_rect(plan.rail).layout(Layout::top_down(Align::Min)));
        for (place, page) in PAGES.into_iter().enumerate() {
            let (badge, why) = self.nav_badge(page);
            let shortcut = polish::page_shortcut(rail.ctx(), page);
            let hint = match why { Some(why) => format!("{shortcut} · {why}"), None => shortcut };
            let item = widgets::nav_item_in(rail, plan.button(place), page_label(page), badge, self.page == page, Some(&hint));
            // (Where a pad's first move puts the focus, when the page has no main action of its own.)
            if self.page == page { crate::pad::page_anchor(rail.ctx(), item.id); }
            if item.clicked() { self.open_page(page); }
            ta_ui::seasonal::navigation(rail.painter(), plan.button(place), place as u32);
        }
        if self.page == Page::Play || self.detection.install().is_none() { return; }
        let running = self.game_running();
        // (Mods that cannot be loaded together, as the Play page says.)
        let broken = !running && self.load_order_broken();
        let state = if running { widgets::PlayState::Running } else if broken { widgets::PlayState::Attention(ta_ui::i18n::n("CHECK THE LOAD ORDER")) }
            else { self.outcome().map_or(widgets::PlayState::Ready, widgets::PlayState::Attention) };
        let foot = &mut ui.new_child(UiBuilder::new().id(Id::new("launcher_rail_play")).max_rect(plan.play).layout(Layout::top_down(Align::Min)));
        if state != widgets::PlayState::Ready {
            let light = if state.light() == Lamp::Amber { WARN } else { CREAM };
            let words = widgets::fitted_galley(foot, |size| RichText::new(ta_ui::i18n::t(state.words())).font(strong(size)), 12.0, plan.play.width() - 8.0, 0.75);
            let at = pos2(plan.play.center().x - words.size().x / 2.0, plan.play.min.y - 3.0 - words.size().y).round();
            metal::outlined(foot.painter(), at, words, light);
        }
        let button = widgets::play_button(foot, state, plan.play.size());
        if state == widgets::PlayState::Ready { ta_ui::seasonal::ledge(foot.painter(), plan.play); }
        // (While the game runs, it says so, as the small window's does.)
        let tip = if running { "The game is running" } else if broken { "The mods that are on cannot be loaded together: LOAD ORDER shows why" } else { "Start the game" };
        if button.hover_tip(ta_ui::i18n::t(tip)).clicked() { self.actions.push(Action::Play); }
    }

    // ---- A small window's ----------------------------------------------------------------------

    pub(super) fn compact_header(&mut self, ui: &mut Ui, plan: &Plan) {
        let band = plan.head.shrink2(vec2(space::M, 0.0));
        let cy = band.center().y;
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("compact_header").max_rect(plan.head).layout(Layout::top_down(Align::Min)));
        // Right to left: the profile control (as wide as its name and rank want, a share of the window at least), PLAY
        // on every page but Play's own (which has it), the music's control. The name at the left has what they leave.
        let play = self.page != Page::Play && self.detection.install().is_some();
        let (music_size, play_width, glass) = (vec2(80.0, 34.0), 96.0, 34.0);
        let name = widgets::galley(ui, RichText::new("TA REBORN").font(strong(16.0))).size().x;
        let least = (band.width() * 0.42).clamp(170.0, 240.0);
        let room = band.width() - (SMALL_EMBLEM + space::S + name + space::L) - (glass + space::S + music_size.x + space::M) - if play { play_width + space::M } else { 0.0 };
        let profile_width = self.profile_widget_width(ui).clamp(least, room.max(least));
        let profile_rect = Rect::from_min_max(pos2(band.max.x - profile_width, cy - 26.0), pos2(band.max.x, cy + 26.0));
        let mut profile = ui.new_child(UiBuilder::new().max_rect(profile_rect).layout(Layout::top_down(Align::Min)));
        self.profile_widget(&mut profile);
        let mut right = profile_rect.min.x - space::M;
        if play {
            let at = Rect::from_min_max(pos2(right - play_width, cy - 19.0), pos2(right, cy + 19.0));
            let mut slot = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center)));
            let running = self.game_running();
            let button = slot.add_enabled(!running, widgets::ActionButton::primary("PLAY").size(at.width(), at.height()));
            if button.hover_tip(ta_ui::i18n::t("Start the game")).disabled_tip(ta_ui::i18n::t("The game is running")).clicked() {
                self.actions.push(Action::Play);
            }
            right = at.min.x - space::M;
        }
        let music = Rect::from_min_max(pos2(right - music_size.x, cy - music_size.y / 2.0), pos2(right, cy + music_size.y / 2.0));
        self.music_switch(ui, music);
        // The box for everything: a line, or its glass alone.
        let right = music.min.x - space::S;
        let words = band.min.x + SMALL_EMBLEM + space::S + name.max(150.0) + space::L;
        let width = Self::finder_plate_width(right - words, glass);
        let finder = Rect::from_min_max(pos2(right - width, music.min.y), pos2(right, music.max.y));
        self.finder_plate(ui, finder);
        // The emblem and the name, the website's link, the page shown under the name (the rail of icons chooses). Short
        // of room, the name shortens to TA, then the emblem goes, and last the name (About has the link too).
        let left = Rect::from_min_max(band.min, pos2(finder.min.x - space::L, band.max.y));
        let title = widgets::galley(ui, RichText::new("TA REBORN").font(strong(16.0)));
        let emblem_room = SMALL_EMBLEM + space::S;
        let (title, emblem) = if emblem_room + title.size().x <= left.width() {
            (title, true)
        } else {
            let short = widgets::galley(ui, RichText::new("TA").font(strong(16.0)));
            if short.size().x > left.width() { return; }
            let emblem = emblem_room + short.size().x <= left.width();
            (short, emblem)
        };
        let x = left.min.x + if emblem { emblem_room } else { 0.0 };
        // (On one line, smaller where it must be; left out where that does not hold it either, the rail and the page's
        // own heading saying it: wrapped, its words broke into letters.)
        let page = [13.0, 12.0, 11.0, 10.0].into_iter()
            .map(|size| widgets::galley(ui, RichText::new(ta_ui::i18n::t(page_label(self.page))).font(strong(size)).color(CREAM_DIM)))
            .find(|page| page.size().x <= left.max.x - x);
        let top = cy - (title.size().y + page.as_ref().map_or(0.0, |page| page.size().y)) / 2.0;
        let emblem_rect = Rect::from_center_size(pos2(left.min.x + SMALL_EMBLEM / 2.0, cy), Vec2::splat(SMALL_EMBLEM));
        let words = Rect::from_min_size(pos2(x, top), title.size());
        let logo_bounds = if emblem { emblem_rect.union(words) } else { words };
        let logo = ui.interact(logo_bounds, ui.id().with("compact_logo"), egui::Sense::click());
        let hot = link_heat(ui, &logo);
        let painter = ui.painter();
        if emblem {
            if hot > 0.0 { widgets::soft_glow(painter, emblem_rect.center(), 12.0, 24.0, LIVE.gamma_multiply(0.22 * hot)); }
            widgets::paint_emblem(painter, emblem_rect);
            ta_ui::seasonal::logo(painter, emblem_rect);
        }
        metal::outlined(painter, words.min, title.clone(), CREAM.lerp_to_gamma(CREAM_BRIGHT, hot));
        if hot > 0.0 { painter.hline(words.x_range(), words.max.y - 1.0, egui::Stroke::new(1.0, CREAM.gamma_multiply(hot))); }
        if let Some(page) = page { painter.galley(pos2(x, words.max.y), page, CREAM_DIM); }
        widgets::focus_ring(ui, &logo, logo_bounds.expand(2.0));
        self.website_link(logo);
    }

    /// The narrow rail of a small window: the pages' icons, their lamps and badges, the names and keys in their tooltips.
    pub(super) fn nav_compact(&mut self, ui: &mut Ui, plan: &Plan) {
        let inside = Rect::from_min_max(plan.rail.min + vec2(6.0, 0.0), plan.rail.max - vec2(6.0, 0.0));
        // Items as tall as the window leaves room for, 44 points at most: every page in reach, whatever the interface's
        // scale. Short of 30, the gaps between the groups and over them go first, and the items shrink to 20 (twice that
        // in pixels at 200%); shorter still, the rail scrolls.
        const SPACING: f32 = 1.0;
        const GAP: f32 = 4.0;
        const SMALLEST: f32 = 20.0;
        let (count, groups) = (PAGES.len() as f32, PAGES.iter().filter(|&&page| starts_group(page)).count() as f32);
        let fit = |top: f32, gap: f32| (inside.height() - top - groups * gap - count * SPACING) / count;
        let (top, gap) = if fit(space::S, GAP) >= 30.0 { (space::S, GAP) } else { (2.0, 0.0) };
        let size = fit(top, gap).clamp(SMALLEST, 44.0);
        let scroll = top + groups * gap + count * (size + SPACING) > inside.height() + 0.5;
        let ui = &mut ui.new_child(UiBuilder::new().id(Id::new("launcher_rail_icons")).max_rect(inside).layout(Layout::top_down(Align::Min)));
        ui.set_clip_rect(ui.clip_rect().intersect(plan.rail));
        ui.add_space(top);
        ui.spacing_mut().item_spacing.y = SPACING;
        // (Scrolling, the page shown is brought into view as it changes, or as the rail comes to scroll.)
        let reveal = scroll && ui.ctx().data(|d| d.get_temp::<(Page, bool)>(Id::new("nav_compact_shown"))) != Some((self.page, true));
        let mut pages = |ui: &mut Ui| {
            for page in PAGES {
                if starts_group(page) && gap > 0.0 { ui.add_space(gap); }
                let (badge, why) = self.nav_badge(page);
                let hint = polish::page_shortcut(ui.ctx(), page);
                let hint = match why { Some(why) => format!("{hint} · {why}"), None => hint };
                let item = widgets::nav_icon_item(ui, page_icon(page), page_label(page), badge, self.page == page, size, Some(&hint));
                if self.page == page {
                    // (Where a pad's first move puts the focus, when the page has no main action of its own.)
                    crate::pad::page_anchor(ui.ctx(), item.id);
                    if reveal { item.scroll_to_me(None); }
                }
                if item.clicked() { self.open_page(page); }
            }
        };
        if scroll {
            ScrollArea::vertical().id_salt("nav_compact_pages").auto_shrink([false, false]).show(ui, |ui| pages(ui));
        } else {
            pages(ui);
        }
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("nav_compact_shown"), (self.page, scroll)));
    }

    // ---- The foot --------------------------------------------------------------------------------

    /// The footer's word on the settings: saving, just saved, could not save, unreadable; nothing otherwise (they save by
    /// themselves, as the Settings page says).
    pub(super) fn save_status_label(&self) -> Option<(&'static str, Color32)> {
        use ta_ui::i18n::n;
        match &self.store.status {
            SaveStatus::Failed(_) => Some((n("COULD NOT SAVE SETTINGS"), RED)),
            SaveStatus::Pending => Some((n("SAVING CHANGES…"), CREAM)),
            SaveStatus::Saved(at) if at.elapsed() < SAVED_SHOWN => Some((n("ALL CHANGES SAVED"), GREEN)),
            SaveStatus::Unchanged | SaveStatus::Saved(_) if self.store.load_error.is_some() => Some((n("SETTINGS FILE UNREADABLE — DEFAULTS IN USE"), WARN)),
            SaveStatus::Unchanged | SaveStatus::Saved(_) => None,
        }
    }

    /// That word, where there is one.
    fn save_word_ui(&mut self, ui: &mut Ui) {
        use ta_ui::i18n::t;
        // ("Saved" goes again after a moment. The clock is read once: read again, it may have passed the moment, and a
        // duration cannot go below nothing.)
        if let SaveStatus::Saved(at) = &self.store.status && let Some(left) = saved_left(*at) {
            ui.ctx().request_repaint_after(left);
        }
        let Some((label, color)) = self.save_status_label() else { return };
        let mark = match &self.store.status {
            SaveStatus::Failed(_) => '×', SaveStatus::Saved(_) if self.store.load_error.is_none() => '✓',
            SaveStatus::Unchanged | SaveStatus::Saved(_) if self.store.load_error.is_some() => '!', _ => '●',
        };
        let response = widgets::status_label(ui, t(label), color, mark);
        if let SaveStatus::Failed(error) = &self.store.status {
            response.hover_tip(error);
            // (An id of its own: what the control with the focus is for stands before it, and goes as it takes that.)
            let retry = ui.scope_builder(UiBuilder::new().id(Id::new("launcher_save_retry")), |ui| ui.link(t("Retry"))).inner;
            if retry.clicked() { self.push(Action::RetrySave); }
        }
    }

    /// How wide that word is, its Retry with it; 0 where there is none.
    fn save_word_width(&self, ui: &Ui) -> f32 {
        let retry = if matches!(self.store.status, SaveStatus::Failed(_)) { 56.0 } else { 0.0 };
        self.save_status_label().map_or(0.0, |(label, _)| 17.0 + widgets::galley(ui, RichText::new(ta_ui::i18n::t(label)).font(strong(10.0))).size().x + retry)
    }

    /// The strip along the foot, one row at every width: F1's key; the light bar, which fills with all that is under way
    /// and opens its tray, and beside it what that is, or the settings' word; what goes on besides; what the control with
    /// the focus is for; and at the right the version and the owners' line, which gives way to the rest (it stands on
    /// About as well).
    pub(super) fn footer(&mut self, ui: &mut Ui, plan: &Plan) {
        use ta_ui::i18n::t;
        let margin = if plan.compact { space::M } else { page_margin(false) };
        let row = plan.foot.shrink2(vec2(margin, 0.0));
        let high = if plan.foot.height() >= 58.0 { 32.0 } else { 24.0 };
        let rings = high >= 32.0 && row.width() >= 800.0;
        let loads = self.has_loads();
        const KEY: f32 = 30.0;
        const GAP: f32 = 12.0;
        // (The version before the owners' line, where there is the room for both.)
        let owners = t("Total Annihilation is © its respective owners.");
        let lines = [format!("v{} · {owners}", env!("CARGO_PKG_VERSION")), owners.to_string()]
            .map(|line| widgets::galley(ui, RichText::new(line).font(body(if plan.compact { 10.5 } else { 12.0 })).color(STEEL_DIM)));
        // What has to be there, then how much of what is left the bar has, and whether the owners' line fits beside it.
        let word = self.save_word_width(ui);
        let ready = if !loads && word == 0.0 && !plan.compact { widgets::galley(ui, RichText::new(t("Ready")).font(body(13.5))).size().x } else { 0.0 };
        let (says, others) = (self.tray_chip_width(ui), self.chips_width(ui));
        let words = [says, word, ready, others].into_iter().filter(|wide| *wide > 0.0).map(|wide| wide + GAP).sum::<f32>();
        let around = if rings { 2.0 * RING_ROOM } else { 0.0 };
        let wanted = if plan.compact { if loads { 92.0 } else { 0.0 } } else { (row.width() * 0.38).clamp(120.0, 440.0) };
        let needs = KEY + GAP + around + wanted + GAP + words;
        // (The keys in use, what they are on is told there: `focus_hint_ui`. It has the owners' line's room in a small window,
        // and in any other where there is not enough for it beside that.)
        let hint = match (crate::pad::keys_in_use(ui.ctx()), plan.compact) { (false, _) => 0.0, (true, false) => HINT_ROOM, (true, true) => f32::INFINITY };
        let owners = lines.into_iter().find(|line| needs + hint + line.size().x + 2.0 * GAP <= row.width());
        let bar = (wanted - (needs - row.width()).max(0.0)).floor();
        let bar = if bar >= 60.0 { bar } else { 0.0 };

        let slot = |ui: &mut Ui, rect: Rect, name: &str| {
            let mut slot = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect).layout(Layout::left_to_right(Align::Center)));
            slot.set_clip_rect(slot.clip_rect().intersect(rect.expand2(vec2(6.0, 12.0))));
            slot.spacing_mut().item_spacing.x = 8.0;
            slot
        };
        let mut key = slot(ui, row.with_max_x(row.min.x + KEY + 8.0), "foot_key");
        self.shortcuts_button(&mut key);
        let mut x = row.min.x + KEY + GAP;
        let end = row.max.x - owners.as_ref().map_or(0.0, |owners| owners.size().x + 2.0 * GAP);
        let started = x;
        let bar = (bar > 0.0).then(|| {
            let left = x + around / 2.0;
            x = left + bar + around / 2.0 + GAP;
            Rect::from_min_size(pos2(left, row.center().y - high / 2.0), vec2(bar, high)).round_ui()
        });
        if let Some(bar) = bar && rings {
            let mut works = Works::new(ui.ctx(), 0.86);
            works.ring(bar.left_center(), Way::Left);
            works.ring(bar.right_center(), Way::Right);
            ui.painter().add(works.done());
        }
        if loads {
            // (What else goes on keeps its room.)
            let most = (end - x - if others > 0.0 { others + GAP } else { 0.0 }).max(60.0);
            x = self.tray_chip(ui, bar, Rect::from_min_max(pos2(x, row.min.y), pos2(x + most, row.max.y))) + GAP;
        } else if let Some(bar) = bar {
            // Nothing is under way: all its lights are on, calm.
            ta_ui::progress::great(ui.painter(), bar, Some(1.0), ta_ui::progress::Burn::Calm);
        }
        let mut rest = slot(ui, Rect::from_min_max(pos2(x, row.min.y), pos2(end.max(x + 1.0), row.max.y)), "foot_words");
        if word > 0.0 { self.save_word_ui(&mut rest); } else if ready > 0.0 && ready <= rest.available_width() {
            rest.label(RichText::new(t("Ready")).font(body(13.5)).color(STEEL));
        }
        if others > 0.0 { self.activity_chips(&mut rest); }
        let left = rest.available_width() - 8.0;
        self.focus_hint_ui(&mut rest, left);
        if let Some(owners) = owners { ui.painter().galley(pos2(row.max.x - owners.size().x, row.center().y - owners.size().y / 2.0).round(), owners, STEEL_DIM); }
        // (After the strip's own controls, so that Tab goes from the bar on into its tray.)
        let ctx = ui.ctx().clone();
        self.tray_ui(&ctx, bar.map_or(started, |bar| bar.min.x), plan.foot.min.y + (plan.foot.height() - high) / 2.0 - 6.0);
    }
}

/// How much room a ring takes at an end of the light bar.
const RING_ROOM: f32 = 32.0;
/// The least room for what the control with the focus is for, the keys in use: about fifty letters.
const HINT_ROOM: f32 = 300.0;

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    fn plans() -> impl Iterator<Item = Plan> {
        let (least_w, least_h) = ta_config::limits::LAUNCHER_POINTS;
        [least_w, 900.0, 1000.0, 1120.0, 1280.0, 1366.0, 1600.0, 1920.0, 2560.0, 3840.0].into_iter()
            .flat_map(move |w| [least_h, 640.0, 680.0, 720.0, 768.0, 800.0, 900.0, 1080.0, 1440.0, 2160.0].map(|h| Rect::from_min_size(Pos2::ZERO, vec2(w, h))))
            .map(|window| Plan::new(window, compact_layout(window.size())))
    }

    /// In a window of any size the parts share it out without a gap between them, and none runs into another.
    #[test]
    fn the_frame_fits_every_window() {
        for plan in plans() {
            let size = plan.window.size();
            assert_eq!((plan.page.min.x, plan.page.min.y, plan.page.max.y), (plan.rail.max.x, plan.head.max.y, plan.foot.min.y), "{size:?}");
            assert_eq!(plan.page.max.x, plan.window.max.x, "{size:?}");
            for part in [plan.rail, plan.head, plan.foot, plan.page] { assert!(plan.window.contains_rect(part), "{size:?}: {part:?}"); }
            assert!(plan.page.width() >= 400.0 && plan.page.height() >= 180.0, "{size:?}: {:?} is left for a page", plan.page);
            if plan.compact { continue; }
            assert!(plan.rail.contains_rect(plan.logo.shrink(0.5)), "{size:?}: {:?} in {:?}", plan.logo, plan.rail);
            let mut over = plan.logo;
            for place in 0..PAGES.len() {
                let button = plan.button(place);
                assert!(button.min.y >= over.max.y + 6.0 && button.height() >= 30.0 && button.width() >= 138.0, "{size:?}: {button:?} under {over:?}");
                assert!(button.min.x > plan.conduit(place) + 8.0 && button.max.x < plan.rail.max.x, "{size:?}: {button:?}");
                over = button;
            }
            assert!(plan.play.min.y >= over.max.y + PLAY_SAYS, "{size:?}: PLAY {:?} clear of {over:?}", plan.play);
            assert!(plan.rail.contains_rect(plan.play), "{size:?}: {:?}", plan.play);
            for alone in [false, true] {
                let signs = plan.signs(alone);
                for sign in signs.iter().flatten() {
                    // (A casting has a little room round it.)
                    assert!(plan.window.contains_rect(sign.rect.shrink(8.0)) && sign.plate.is_none_or(|plate| plan.window.contains_rect(plate)), "{size:?}: {sign:?}");
                }
                // (The Arm's own plate is clear of the last button, and of what PLAY has to say.)
                let Some(plate) = signs[0].and_then(|sign| sign.plate) else { continue };
                assert!(plate.min.y > over.max.y && (alone || plate.max.y < plan.play.min.y - PLAY_SAYS + 0.5), "{size:?}: {plate:?}");
            }
        }
    }

    /// The wall behind it all has no seam through the words that stand straight on it, and one down behind the buttons.
    #[test]
    fn no_seam_runs_through_the_frames_words() {
        for plan in plans() {
            let stands = plan.stands();
            let titles = Rect::from_min_max(plan.page.min + vec2(0.0, 10.0), pos2(plan.page.max.x, plan.page.min.y + 60.0));
            let mut words = vec![titles, plan.line()];
            if plan.compact { words.push(plan.head.shrink2(vec2(0.0, 2.0))) } else { words.extend([plan.logo, Rect::from_x_y_ranges(plan.play.x_range(), plan.play.min.y - PLAY_SAYS..=plan.play.max.y)]) }
            for words in words { assert!(!stands.ends_across(plan.window, words), "{:?}: a seam through {words:?}", plan.window.size()); }
            if !plan.compact { assert!(stands.column.is_some_and(|x| plan.across.contains(x)), "{:?}", plan.window.size()); }
        }
    }

    /// The conduits come down in the order of the pages' buttons, the furthest to the left for the last: none crosses
    /// another on its way.
    #[test]
    fn no_conduit_crosses_another() {
        for plan in plans().filter(|plan| !plan.compact) {
            for place in 1..PAGES.len() {
                assert!(plan.conduit(place) < plan.conduit(place - 1) - 8.0, "{:?}", plan.window);
                assert!(plan.button(place).center().y > plan.button(place - 1).center().y, "{:?}", plan.window);
            }
            assert!(plan.conduit(PAGES.len() - 1) >= 10.0, "{:?}", plan.window);
        }
    }

    /// As it was drawn, in a window of 1600 by 900.
    #[test]
    fn a_large_window_is_as_it_was_drawn() {
        let plan = Plan::new(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)), false);
        assert_eq!((plan.page.min, plan.page.max), (pos2(396.0, 84.0), pos2(1600.0, 836.0)));
        let first = plan.button(0);
        assert!((first.min.x - 156.0).abs() < 1.5 && (first.width() - 206.0).abs() < 1.5 && (first.height(), plan.step) == (42.0, 60.0), "{first:?}");
        assert!((first.min.y - 155.0).abs() < 3.0, "{first:?}");
        assert!((plan.logo.min - pos2(150.0, 22.0)).length() < 1.5 && (plan.logo.width() - 246.0).abs() < 1.5, "{:?}", plan.logo);
        assert_eq!(plan.weight, 1.0);
        assert!([false, true].into_iter().flat_map(|alone| plan.signs(alone)).all(|sign| sign.is_some()));
    }
}
