//! The steel a page's parts stand in: a great screen for a library's bays and one for what is chosen of them, the
//! conduits between them, what can be done with the chosen one on the wall under it, and the green light on what is
//! pointed at. The Play page's first screen is built of the same.

use egui::{Align, Color32, Context, Id, Layout, Rect, Response, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_ui::steel::{self, Works};

pub use ta_ui::screen::{Screen, WASH, apart, between, by, clear_of, heat, lettered, level_with, placed, shared, standing_on, wash};

use crate::theme::*;

/// How heavy the page's steel is, by the window's size.
pub fn weight(ctx: &Context) -> f32 {
    crate::app::FramePlan::of(ctx).weight()
}

/// The screen that takes `room` of a page ([`Screen::within`]).
pub fn of(ctx: &Context, room: Rect) -> Screen {
    Screen::within(weight(ctx), room)
}

/// The conduits that join two screens side by side at `heights`: from the line `from` the one's conduit runs along to
/// `to`, the other's; and on from its far side `end` to the window's, where it stands there. (Drawn first: what they
/// join lies over their ends.) Each goes into a sleeve where it meets them.
pub fn links(ui: &Ui, heights: &[f32], across: (f32, f32), end: Option<f32>) {
    let page = crate::app::FramePlan::of(ui.ctx()).page;
    let clip = ui.clip_rect();
    let mut works = Works::new(ui.ctx(), weight(ui.ctx()));
    ta_ui::screen::link(&mut works, heights, across, end.map(|end| (end, page.max.x + 20.0)));
    ui.painter().with_clip_rect(clip.with_max_x(page.max.x.max(clip.max.x))).add(works.done());
}

/// Controls side by side across `rect`, each joined to the next by a short conduit ([`ta_ui::screen::joined`]).
pub fn joined(ui: &Ui, rect: Rect, rest: &[f32]) -> Vec<Rect> {
    ta_ui::screen::joined(ui, weight(ui.ctx()), rect, rest)
}

/// How what can be done with a chosen one stands on the wall under its screen: what it is for, as large as a page's
/// great button; under that the rest, side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub over: f32,
    pub main: f32,
    pub apart: f32,
    pub rest: f32,
}

/// A column of a page parted into its screen's room and the buttons under it ([`Foot::part`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parted {
    pub screen: Rect,
    pub main: Rect,
    pub rest: Rect,
}

impl Foot {
    pub fn of(weight: f32) -> Self {
        let whole = |a: f32, b: f32| by(weight, a, b).round();
        Self { over: whole(20.0, 30.0), main: whole(38.0, 56.0), apart: whole(10.0, 20.0), rest: whole(30.0, 42.0) }
    }

    /// One thing to do with it, and no more: a button by itself.
    pub fn lone(weight: f32) -> Self {
        let whole = |a: f32, b: f32| by(weight, a, b).round();
        Self { over: whole(20.0, 36.0), main: whole(32.0, 44.0), apart: 0.0, rest: 0.0 }
    }

    /// How much of a column's height it takes.
    pub fn tall(&self) -> f32 {
        self.over + self.main + self.apart + self.rest
    }

    /// `room` parted: the screen, and the buttons under it, the last of them at its foot.
    pub fn part(&self, room: Rect) -> Parted {
        let rest = room.with_min_y(room.max.y - self.rest);
        let main = Rect::from_x_y_ranges(room.x_range(), rest.min.y - self.apart - self.main..=rest.min.y - self.apart);
        Parted { screen: room.with_max_y((main.min.y - self.over).max(room.min.y + 1.0)), main, rest }
    }
}

/// What stands between a chosen one's picture and its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    /// Each has a frame of its own.
    Frames,
    /// A bar across their screen.
    Bar,
    /// Nothing: they lie on one glass.
    Glass,
}

/// How a page's chosen one shares its screen between its picture and its words, as each library has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    /// The least its words take under its picture, in a small window and in a large one.
    pub words: (f32, f32),
    /// How tall its picture is at most, by its width, and at least, by its screen's height.
    pub shape: f32,
    pub least: f32,
    /// What stands between its picture and its words.
    pub between: Between,
    /// There is one thing to do with it: its button hangs alone under its screen.
    pub lone: bool,
    pub notice: Option<Notice>,
}

/// A small screen of its own under a column's buttons, for what there is to know beside its chosen one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notice {
    /// It is there where the great screen keeps at least this height then, in a small window and in a large one.
    pub least: (f32, f32),
    /// How tall it is, conduit to conduit.
    pub tall: (f32, f32),
    /// Its name stands on the wall over it.
    pub named: bool,
}

impl Notice {
    /// One of a line or two.
    pub const fn line(least: (f32, f32)) -> Self {
        Self { least, tall: (46.0, 58.0), named: false }
    }

    /// Between the buttons and it.
    fn over(&self, weight: f32) -> f32 {
        (steel::reach(weight) + by(weight, 14.0, 20.0) + if self.named { by(weight, 8.0, 5.0) } else { 0.0 }).round()
    }
}

/// Where a library's chosen one stands in its room: its screen, the buttons on the wall under that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub screen: Screen,
    /// Its picture at the left of its words (a low, wide room), this wide; else over them, this tall.
    pub beside: bool,
    pub picture: f32,
    pub between: Between,
    /// What can be done with it: what it is for, and the rest (no room at all where there is but the one); in a room too
    /// low for that they are among its words.
    pub hung: Option<(Rect, Rect)>,
    pub notice: Option<Screen>,
    lone: bool,
}

impl Stand {
    /// In `room`; `alone` where it has taken the library's place.
    pub fn of(ctx: &Context, room: Rect, alone: bool, share: Share) -> Self {
        let weight = weight(ctx);
        let lone = share.lone;
        let foot = if lone { Foot::lone(weight) } else { Foot::of(weight) };
        let (width, height) = (room.width(), room.height());
        if alone && (width >= 560.0 || (height < 330.0 && width >= 330.0)) {
            // (One row of buttons under both.)
            let hangs = height - foot.over - foot.main >= 200.0 && width >= 560.0;
            let glass = if hangs { room.with_max_y(room.max.y - foot.over - foot.main) } else { room };
            let screen = of(ctx, glass);
            let part = if width >= 560.0 { 0.54 } else if width >= 400.0 { 0.46 } else { 0.42 };
            let hung = hangs.then(|| {
                let row = room.with_min_y(room.max.y - foot.main);
                if lone {
                    return (row, row.with_min_x(row.max.x));
                }
                let half = ((width - between(weight)) / 2.0).floor();
                (row.with_max_x(row.min.x + half), Rect::from_center_size(pos2(row.max.x - half / 2.0, row.center().y), vec2(half, foot.rest)))
            });
            return Self { screen, beside: true, picture: (width * part).floor(), between: share.between, hung, notice: None, lone };
        }
        // (In a column tall enough for it: what is to be known of the chosen one last, under all that is done with it.)
        let told = share.notice.map(|notice| (notice, by(weight, notice.tall.0, notice.tall.1).round(), notice.over(weight)))
            .filter(|(notice, told, over)| !alone && height - foot.tall() - told - over >= by(weight, notice.least.0, notice.least.1));
        let notice = told.map(|(_, told, _)| Screen { path: room.with_min_y(room.max.y - told), weight });
        let column = told.map_or(room, |(_, told, over)| room.with_max_y(room.max.y - told - over));
        let hangs = height - foot.tall() >= 220.0;
        let parted = foot.part(column);
        let screen = of(ctx, if hangs { parted.screen } else { column });
        // (As tall as leaves the most of its words in view under it; in a tall window, more of the height its own.)
        let tall = screen.path.height();
        let gap = match share.between { Between::Frames => super::parting(weight), Between::Bar => steel::rib_half(weight), Between::Glass => 0.0 };
        let picture = (tall - gap - by(weight, share.words.0, share.words.1)).min(width * share.shape).max(tall * share.least).max(96.0).floor();
        Self { screen, beside: false, picture, between: share.between, hung: hangs.then_some((parted.main, parted.rest)), notice, lone }
    }

    /// The heights at which conduits join it to the library's screen and to the page's edge (`some`: there is one to
    /// show, its buttons under its screen).
    pub fn joints(&self, some: bool) -> Vec<f32> {
        let picture = if self.beside { self.screen.path.height() } else { self.picture };
        std::iter::once((self.screen.path.min.y + picture * 0.4).round())
            .chain(self.hung.filter(|_| some).map(|(main, _)| main.center().y.round()))
            // (And to a notice that is a screen to look at, not a line.)
            .chain(self.notice.filter(|notice| notice.path.height() >= 100.0).map(|notice| notice.path.center().y.round()))
            .collect()
    }

    /// The chosen one in it: `picture` paints it from conduit to conduit, and stays in sight; `words` say the rest,
    /// scrolled where they are longer than their room (`offset` far down, for captures).
    pub fn show(&self, ui: &mut Ui, id: Id, offset: Option<f32>, picture: impl FnOnce(&mut Ui, Rect), words: impl FnOnce(&mut Ui)) {
        let screen = self.screen;
        if !self.beside {
            return super::pane(ui, id, &screen, super::Parts { tall: self.picture, between: self.between, offset }, picture, words);
        }
        let (path, view) = (screen.path, screen.view());
        let split = path.min.x + self.picture;
        screen.glass(ui);
        let mut own = ui.new_child(UiBuilder::new().id_salt(id).max_rect(path).layout(Layout::top_down(Align::Min)));
        picture(&mut own, path.with_max_x(split));
        let mut area = egui::ScrollArea::vertical().id_salt((id, "beside")).min_scrolled_height(0.0).auto_shrink([false, false]);
        if let Some(offset) = offset {
            area = area.vertical_scroll_offset(offset);
        }
        let under = Rect::from_x_y_ranges(split + steel::rib_half(screen.weight)..=path.max.x, view.y_range());
        super::words_in(&mut own, &screen, under, area, words);
        screen.steel(ui, |works| if self.between != Between::Glass { works.divider(split, path.min.y, path.max.y) });
    }

    /// Its screens in the dark: there is nothing chosen yet, nor anything to choose.
    pub fn unlit(&self, ui: &Ui) {
        for screen in std::iter::once(&self.screen).chain(&self.notice) { unlit(ui, screen, None); }
    }

    /// Room among the words for what hangs under the screen elsewhere, where it does not hang here: for what the chosen
    /// one is for, and for the rest.
    pub fn among(&self, ui: &mut Ui) -> Option<(Rect, Rect)> {
        if self.hung.is_some() {
            return None;
        }
        let foot = if self.lone { Foot::lone(self.screen.weight) } else { Foot::of(self.screen.weight) };
        let width = ui.available_width();
        let (main, _) = ui.allocate_exact_size(vec2(width, foot.main), Sense::hover());
        let rest = if self.lone { main.with_min_y(main.max.y) } else { ui.allocate_exact_size(vec2(width, foot.rest), Sense::hover()).0 };
        Some((main, rest))
    }
}

/// How large the chosen one's name is ([`title`]).
pub fn title_size(weight: f32) -> f32 {
    by(weight, 23.0, 33.0)
}

/// The chosen one's name in worn metal, in capitals, across a ui: a long one a little smaller, then on lines of its
/// own, never cut. `before` it is room for what stands there (an icon), so wide and so tall.
pub fn title(ui: &mut Ui, name: &str, before: Vec2) -> Response {
    let (size, width) = (title_size(weight(ui.ctx())), ui.available_width());
    let room = (width - before.x).max(1.0);
    let words = ta_ui::i18n::upper_name(name);
    let set = |size: f32| egui::RichText::new(&words).font(display(size));
    let galley = crate::widgets::fitted_galley(ui, set, size, room, 0.68);
    let galley = if galley.elided { crate::widgets::wrapped_galley(ui, set(size * 0.68), room) } else { galley };
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y.max(before.y).ceil()), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, name));
    ta_ui::metal::embossed(ui.painter(), pos2(rect.min.x + before.x, rect.center().y - galley.size().y / 2.0), galley, TEXT_BRIGHT);
    response
}

/// `words` (translated) on the wall under a `screen`, which gives them the room: something to know of what is on it.
pub fn noted(ui: &mut Ui, screen: &mut Screen, words: &str, ink: Color32) {
    let galley = crate::widgets::wrapped_galley(ui, egui::RichText::new(words).font(body(13.0)), screen.path.width().max(1.0));
    let clear = steel::reach(screen.weight) + 5.0;
    let foot = screen.path.max.y;
    screen.path.max.y = (foot - galley.size().y - clear).max(screen.path.min.y + 40.0).round();
    let at = Rect::from_min_size(pos2(screen.path.min.x, screen.path.max.y + clear), galley.size());
    ui.interact(at, Id::new(("noted", words)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words));
    ui.painter().galley_with_override_text_color(at.min, galley, ink);
}

/// The unlit screen of a chosen one there is none of; `words` on it (translated), where there is something to say.
pub fn unlit(ui: &Ui, screen: &Screen, words: Option<&str>) {
    screen.glass(ui);
    if let Some(words) = words {
        let words = crate::widgets::wrapped_galley(ui, egui::RichText::new(words).font(body(14.0)), (screen.view().width() - 2.0 * screen.inset()).max(1.0));
        ui.painter().galley_with_override_text_color(screen.view().min + Vec2::splat(screen.inset()), words, STEEL);
    }
    screen.steel(ui, |_| {});
}

/// Room taken in a page for what is drawn at places of its own in it.
pub fn taken(ui: &mut Ui, room: Rect) {
    ui.allocate_rect(room, Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    /// A column's screen and its buttons fill it from its top to its foot, in a small window and in a large one, none
    /// over another.
    #[test]
    fn a_column_is_parted_from_its_top_to_its_foot() {
        let room = Rect::from_min_size(pos2(40.0, 100.0), vec2(356.0, 640.0));
        for weight in [0.62, 0.74, 0.86, 1.0] {
            let foot = Foot::of(weight);
            let Parted { screen, main, rest } = foot.part(room);
            assert_eq!((screen.min.y, rest.max.y), (room.min.y, room.max.y));
            assert!((screen.max.y + foot.over - main.min.y).abs() < 0.01 && (main.max.y + foot.apart - rest.min.y).abs() < 0.01, "{weight}: {screen:?} {main:?} {rest:?}");
            assert!((screen.height() + foot.tall() - room.height()).abs() < 0.01);
            assert_eq!((main.height(), rest.height()), (foot.main, foot.rest));
            assert!(foot.over > steel::reach(weight) + 4.0, "clear of the fittings at the frame's foot");
        }
    }

    /// What is chosen has its screen, its buttons and what is to be known of it one under the other, none over
    /// another, all in its room, from the smallest page to the largest; its words never without room under its picture.
    #[test]
    fn a_chosen_one_has_its_parts_one_under_the_other() {
        let ctx = Context::default();
        let shares = [
            Share { words: (132.0, 160.0), shape: 0.86, least: 0.42, between: Between::Frames, lone: false, notice: None },
            Share { words: (150.0, 216.0), shape: 0.5, least: 0.3, between: Between::Bar, lone: false, notice: Some(Notice::line((330.0, 380.0))) },
            Share { words: (118.0, 156.0), shape: 0.8, least: 0.4, between: Between::Bar, lone: true, notice: Some(Notice { least: (230.0, 290.0), tall: (132.0, 178.0), named: true }) },
            Share { words: (118.0, 156.0), shape: 0.8, least: 0.4, between: Between::Glass, lone: true, notice: None },
        ];
        let mut told = 0;
        for size in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1280.0, 800.0), vec2(1600.0, 900.0), vec2(2560.0, 1440.0)] {
            ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() }, |ui| {
                let page = crate::app::FramePlan::of(ui.ctx()).page.shrink(24.0);
                for share in shares {
                    for (room, alone) in [(crate::library::side_by_side(ui.ctx(), page.with_min_y(page.min.y + 36.0)).1, false), (page.with_min_y(page.min.y + 36.0), true)] {
                        let stand = Stand::of(ui.ctx(), room, alone, share);
                        let mut parts = vec![stand.screen.path];
                        if let Some((main, rest)) = stand.hung {
                            parts.push(main);
                            if !stand.beside && !share.lone { parts.push(rest); }
                        }
                        if let Some(notice) = stand.notice { parts.push(notice.path); }
                        told += usize::from(stand.notice.is_some());
                        assert!(parts.windows(2).all(|pair| pair[1].min.y - pair[0].max.y > 6.0), "{size:?} {share:?} {alone}: {parts:?}");
                        assert!(parts.iter().all(|part| room.expand(0.6).contains_rect(*part)), "{size:?}: {room:?} {parts:?}");
                        let words = if stand.beside { stand.screen.path.width() - stand.picture } else { stand.screen.path.height() - stand.picture };
                        assert!(words >= 100.0, "{size:?} {share:?} {alone}: {words} for its words of {stand:?}");
                        assert!(stand.joints(true).iter().all(|y| room.y_range().contains(*y)));
                    }
                }
            }).drop_without_applying_deltas();
        }
        assert!(told >= 2, "what is to be known of it, in a tall column ({told})");
    }

    /// Side by side, controls fill their row, the first as wide as the rest leave it.
    #[test]
    fn joined_controls_fill_their_row() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut places = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            places = joined(ui, Rect::from_min_size(pos2(10.0, 10.0), vec2(300.0, 40.0)), &[40.0, 90.0]);
        });
        output.textures_delta.clear();
        assert_eq!(places.len(), 3);
        assert_eq!((places[0].min.x, places[2].max.x), (10.0, 310.0));
        assert_eq!((places[1].width(), places[2].width()), (40.0, 90.0));
        assert!(places.windows(2).all(|pair| pair[1].min.x - pair[0].max.x >= 8.0));
    }
}
