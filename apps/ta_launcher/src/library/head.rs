//! A library page's head: everything that stands over its pictures, one part for Maps, Mods and
//! Skins, in one row where the page has the width and in two where it has not, so that the pictures
//! begin at the top of the page. From its left: the page's name and how many it lists, or its tabs;
//! the search; the filters, behind one button that says how many are set (they unfold under the
//! head: [`drawer`]); the order and the view, as small as they can be; and at the page's edge the one
//! thing done to the collection most, with everything else of that kind in the menu after it.
//!
//! What gives way in a narrower page, or in a longer language, is worked out in one place ([`plan`]):
//! the order's name first, then the button's long words, the filters' word, the die; then the head
//! takes a second row.

use std::sync::Arc;

use egui::{
    Align, Color32, Context, CursorIcon, FocusDirection, Galley, Id, Key, Layout, Modifiers, Painter, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
use ta_ui::i18n::{t, tf};
use ta_ui::metal::{self, Slab};
use ta_ui::motion;
use ta_ui::sound::{self, UiSound};
use ta_ui::tooltip::TooltipExt as _;

use super::menu::{self, Icon, Menu};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How tall a row of the head stands, and the controls on it.
const ROW: f32 = 36.0;
const CONTROL: f32 = 28.0;
/// Between two rows, between two controls, between the name and the controls.
const ROWS: f32 = 6.0;
const GAP: f32 = 8.0;
const GROUP: f32 = 16.0;
/// As wide as the search grows beside the other controls (on a row of its own with them it takes
/// all there is).
const SEARCH_MOST: f32 = 420.0;

// ---- What a page says of its head -----------------------------------------------------------------

/// How many a library lists: `shown` beside its name ("304", "12 / 304"), `said` in words under the
/// pointer and to a screen reader; lit while `some` are left out. While the library is being looked
/// through, a construction rail at work in its place, `said` what goes on.
#[derive(Clone, Debug)]
pub struct Count {
    pub shown: String,
    pub said: String,
    pub some: bool,
    pub working: bool,
}

impl Count {
    /// `shown` of `total`, told in full by `said`.
    pub fn of(shown: usize, total: usize, said: String) -> Self {
        let some = shown < total;
        Self { shown: if some { format!("{shown} / {total}") } else { total.to_string() }, said, some, working: false }
    }

    /// The library being looked through: `said` (translated) in the count's place, no line of the page
    /// taken for it and given back.
    pub fn working(mut self, said: Option<&str>) -> Self {
        if let Some(said) = said {
            self.said = said.to_string();
            self.working = true;
        }
        self
    }
}

/// One of a page's views: its tab's words (translated, how many it lists last: "LIBRARY · 41", "LIBRARY · 12 /
/// 41", the number lit while `some` are left out), and what is wrong with it, if anything is (translated): a
/// lamp on it.
pub struct Tab {
    pub label: String,
    pub some: bool,
    pub wrong: Option<&'static str>,
}

/// What went wrong with what a page lists, behind a mark after its tabs that unfolds it under the head: in words
/// ("PROBLEMS · 1", translated) where there is the room, else only how many.
pub struct Trouble<'a> {
    pub label: &'a str,
    pub count: usize,
    pub open: &'a mut bool,
    /// Translated.
    pub tip: &'a str,
}

/// What stands at a head's left.
pub enum Lead<'a> {
    /// The page's name, what it is for under the pointer, and how many it lists.
    Title { title: &'static str, about: &'static str, count: Option<Count> },
    /// The page's views as tabs, `at` the one shown, and what went wrong.
    Tabs { tabs: &'a [Tab], at: &'a mut usize, trouble: Option<Trouble<'a>> },
    /// The page's own in its name's place (its tabs, the way back to its list), `width` wide where there
    /// is the room; `draw` has what there is.
    Own { width: f32, draw: &'a mut dyn FnMut(&mut Ui) },
}

pub struct Search<'a> {
    pub query: &'a mut String,
    pub id: Id,
    /// Translated: a word or two in the field, and all it looks through under the pointer.
    pub hint: &'a str,
    pub about: &'a str,
    /// Whether Ctrl+F and Escape are the page's now.
    pub shortcuts: bool,
}

/// A choice that stands in the head itself, where it is all a page filters by.
pub struct Choice<'a> {
    /// The chosen one's place among `names` (English, translated here).
    pub at: &'a mut usize,
    pub names: &'a [&'static str],
}

pub struct Filters<'a> {
    pub open: &'a mut bool,
    /// Those set, by name (translated), for its number and its hint.
    pub set: &'a [String],
}

pub struct Order<'a> {
    /// The chosen one's place among `names` (translated).
    pub at: &'a mut usize,
    pub names: &'a [String],
}

/// A die among the tools: what it is called (to translate), and what a throw does (translated).
pub struct Die<'a> {
    pub label: &'static str,
    pub tip: &'a str,
}

/// The head's button: the one thing done to the collection most.
pub struct Main<'a> {
    /// Its words, and fewer where the row is short of room (English, or translated already: what has a
    /// number in it).
    pub label: &'a str,
    pub short: &'a str,
    /// Translated.
    pub tip: &'a str,
    pub why_not: Option<&'a str>,
    /// Something waits for it: a lamp on its corner.
    pub lit: bool,
}

pub struct Head<'a, A> {
    pub id: Id,
    pub lead: Lead<'a>,
    pub search: Option<Search<'a>>,
    pub choice: Option<Choice<'a>>,
    pub filters: Option<Filters<'a>>,
    pub order: Option<Order<'a>>,
    /// Whether the library shows as a list (else as cards).
    pub list: Option<&'a mut bool>,
    /// A die, to be thrown for one of those on show: what it says (translated).
    pub dice: Option<Die<'a>>,
    pub main: Option<Main<'a>>,
    pub menu: Menu<A>,
}

/// Where the keys go from the search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    /// Enter: to what is wanted of the first it found.
    Enter,
    /// Down: into the list.
    Down,
}

/// What was asked of a head this frame.
pub struct Asked<A> {
    pub went: Option<Went>,
    pub dice: bool,
    pub main: bool,
    pub chosen: Option<A>,
}

/// Whether a page's filters stand unfolded: as the player left them (`open`), once they have; by
/// themselves where the page has the height and the width to spare for them.
pub fn filters_open(ui: &Ui, open: Option<bool>) -> bool {
    open.unwrap_or(ui.max_rect().height() >= 700.0 && ui.available_width() >= 1000.0)
}

// ---- Its layout -----------------------------------------------------------------------------------

/// What a head's controls take: each in full, then in less where it can stand in less. 0: not there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sizes {
    lead: [f32; 2],
    search: bool,
    choice: [f32; 2],
    filters: [f32; 2],
    order: [f32; 2],
    view: f32,
    dice: f32,
    main: [f32; 3],
    more: f32,
}

/// How a head's controls stand: in one row or two, how much of each.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Form {
    two: bool,
    lead: f32,
    /// The lead whole, or in less.
    whole: bool,
    search: f32,
    choice: usize,
    filters: usize,
    order: usize,
    dice: bool,
    main: usize,
}

/// What a head has given up so far to fit its room.
#[derive(Clone, Copy)]
struct Given {
    lead: usize,
    search: f32,
    order: usize,
    main: usize,
    filters: usize,
    choice: usize,
    dice: bool,
}

/// A row's width: those that are there, `GAP` between two.
fn row(widths: &[f32]) -> f32 {
    let there = widths.iter().filter(|width| **width > 0.0);
    there.clone().sum::<f32>() + there.count().saturating_sub(1) as f32 * GAP
}

/// How a head of these `sizes` stands in `room`: whole where it has the width; else giving way a step
/// at a time, the least missed first; else in two rows, each giving way for itself.
fn plan(sizes: &Sizes, room: f32) -> Form {
    const ONE: [Given; 9] = [
        Given { lead: 0, search: 200.0, order: 0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 200.0, order: 1, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 170.0, order: 1, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 170.0, order: 1, main: 1, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 160.0, order: 1, main: 1, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 160.0, order: 1, main: 1, filters: 0, choice: 1, dice: true },
        Given { lead: 1, search: 150.0, order: 1, main: 1, filters: 1, choice: 1, dice: true },
        Given { lead: 1, search: 140.0, order: 1, main: 1, filters: 1, choice: 1, dice: false },
        Given { lead: 1, search: 140.0, order: 1, main: 2, filters: 1, choice: 1, dice: false },
    ];
    const TOOLS: [Given; 6] = [
        Given { lead: 0, search: 170.0, order: 0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 150.0, order: 1, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 140.0, order: 1, main: 0, filters: 1, choice: 0, dice: true },
        Given { lead: 0, search: 130.0, order: 1, main: 0, filters: 1, choice: 0, dice: false },
        Given { lead: 0, search: 130.0, order: 1, main: 0, filters: 1, choice: 1, dice: false },
        Given { lead: 0, search: 60.0, order: 1, main: 0, filters: 1, choice: 1, dice: false },
    ];
    let form = |given: &Given, two: bool, (less, lead): (usize, f32), search: f32, main: usize| Form {
        two, lead, whole: less == 0, search, choice: given.choice, filters: given.filters, order: given.order, dice: given.dice, main,
    };
    let tools = |given: &Given, search: f32| row(&[search, sizes.choice[given.choice], sizes.filters[given.filters], sizes.order[given.order], sizes.view,
        if given.dice { sizes.dice } else { 0.0 }]);
    let ends = |main: usize| row(&[sizes.main[main], sizes.more]);
    // The name and the button on a row of their own: how much of each there is the room for.
    let alone = || {
        let (less, main) = [(0, 0), (0, 1), (1, 1), (1, 2)].into_iter().find(|&(less, main)| sizes.lead[less] + GROUP + ends(main) <= room).unwrap_or((1, 2));
        ((less, sizes.lead[less].min((room - GROUP - ends(main)).max(0.0))), main)
    };
    if !sizes.search {
        let (lead, main) = alone();
        return form(&ONE[0], false, lead, 0.0, main);
    }
    for given in &ONE {
        let lead = sizes.lead[given.lead];
        let used = lead + GROUP + tools(given, given.search) + GROUP + ends(given.main);
        if used <= room {
            return form(given, false, (given.lead, lead), (given.search + room - used).min(SEARCH_MOST), given.main);
        }
    }
    let (lead, main) = alone();
    let given = TOOLS.iter().find(|given| tools(given, given.search) <= room).unwrap_or(&TOOLS[TOOLS.len() - 1]);
    // (The search takes what its row has to spare.)
    let search = (given.search + room - tools(given, given.search)).max(1.0);
    form(given, true, lead, search, main)
}

// ---- Drawing it ----------------------------------------------------------------------------------

fn words(ui: &Ui, text: &str, size: f32) -> Arc<Galley> {
    widgets::galley(ui, RichText::new(text).font(strong(size)).extra_letter_spacing(ta_ui::i18n::tracking(0.8)))
}

/// The head's menu, and the order's: one of each a page.
fn menu_id(id: Id) -> Id { id.with("more") }
fn order_id(id: Id) -> Id { id.with("order") }

impl<A: Clone> Head<'_, A> {
    fn sizes(&self, ui: &Ui) -> Sizes {
        let button = |label: &str| if label.is_empty() { 0.0 } else { ActionButton::secondary(label).height(CONTROL).width_in(ui).ceil() };
        Sizes {
            lead: match &self.lead {
                Lead::Title { title, count, .. } => {
                    let count = count.as_ref().map_or(0.0, |count| count_words(ui, count).size().x.max(COUNT_LEAST) + 12.0);
                    [(title_words(ui, title).size().x + 3.0 + count).ceil(); 2]
                }
                Lead::Tabs { tabs, trouble, .. } => {
                    let tabs = tabs.iter().map(|tab| (tab_words(ui, tab, false, false).size().x + TAB_GAP).ceil()).sum::<f32>();
                    trouble.as_ref().map_or([tabs - TAB_GAP; 2], |trouble| [true, false].map(|whole| tabs + trouble_width(ui, trouble, whole)))
                }
                Lead::Own { width, .. } => [width.ceil(); 2],
            },
            search: self.search.is_some(),
            choice: self.choice.as_ref().map_or([0.0; 2], |choice| {
                let (least, _) = super::segmented_width(ui, choice.names);
                [least, widgets::combo_width(ui, choice.names.iter().map(|name| t(name).to_string()), 90.0).min(least)]
            }),
            filters: self.filters.as_ref().map_or([0.0; 2], |_| [(words(ui, t("FILTERS"), 12.5).size().x + 62.0).ceil(), 50.0]),
            order: self.order.as_ref().map_or([0.0; 2], |order| {
                // (As wide as its longest name: choosing another moves nothing.)
                let widest = order.names.iter().map(|name| words(ui, name, 12.5).size().x).fold(0.0, f32::max);
                [(widest + 50.0).ceil(), 34.0]
            }),
            view: if self.list.is_some() { 66.0 } else { 0.0 },
            dice: if self.dice.is_some() { 34.0 } else { 0.0 },
            main: self.main.as_ref().map_or([0.0; 3], |main| [button(main.label), button(if main.short.is_empty() { main.label } else { main.short }), 34.0]),
            more: if self.menu.entries().next().is_some() { 34.0 } else { 0.0 },
        }
    }

    /// Draws the head across the page, and what was asked of it.
    pub fn show(self, ui: &mut Ui) -> Asked<A> {
        let room = ui.available_width().max(1.0);
        let sizes = self.sizes(ui);
        let form = plan(&sizes, room);
        let height = if form.two { 2.0 * ROW + ROWS } else { ROW };
        let (rect, _) = ui.allocate_exact_size(vec2(room, height), Sense::hover());
        let Head { id, lead, search, choice, filters, order, list, dice, main, menu } = self;
        // (What is drawn in a part of its own has that part's name: whatever comes and goes before it, it is the
        // same control, and keeps the keys.)
        let mut asked = Asked { went: None, dice: false, main: false, chosen: None };
        // A control's place: from `x` along its row, in the row's middle.
        let place = |x: f32, width: f32, row: usize| {
            let top = rect.top() + row as f32 * (ROW + ROWS) + (ROW - CONTROL) / 2.0;
            Rect::from_min_size(pos2(x.round(), top.round()), vec2(width, CONTROL))
        };
        let whole = Rect::from_min_size(rect.min, vec2(form.lead, ROW));
        match lead {
            Lead::Title { title, about, count } => name(ui, id, whole, title, about, count),
            Lead::Tabs { tabs, at, trouble } => views(ui, id, whole, tabs, at, trouble, form.whole),
            Lead::Own { draw, .. } => {
                let mut own = ui.new_child(UiBuilder::new().id(id.with("lead_part")).max_rect(whole).layout(Layout::left_to_right(Align::Center)));
                draw(&mut own);
            }
        }
        // (The keys go along each row as it is read: in two rows, the button and the menu before the
        // search under them.)
        let ends = |ui: &mut Ui, asked: &mut Asked<A>| {
            let mut right = rect.right();
            let more = (sizes.more > 0.0).then(|| { right -= sizes.more; place(right, sizes.more, 0) });
            if more.is_some() { right -= GAP; }
            if let Some(main) = &main {
                asked.main = button(ui, id, place(right - sizes.main[form.main], sizes.main[form.main], 0), main, form.main);
            }
            if let Some(at) = more {
                more_button(ui, id, at);
                if menu::target(ui.ctx(), menu_id(id)).is_some() { asked.chosen = menu::show(ui, menu_id(id), &menu); }
            }
        };
        if form.two { ends(ui, &mut asked); }
        let (mut x, tools) = if form.two { (rect.left(), 1) } else { (rect.left() + form.lead + GROUP, 0) };
        let mut next = |width: f32| { let at = place(x, width, tools); x += width + GAP; at };
        if let Some(search) = search {
            let at = next(form.search);
            let mut own = ui.new_child(UiBuilder::new().id(id.with("search_part")).max_rect(at).layout(Layout::left_to_right(Align::Center)));
            let response = super::search(&mut own, search.query, search.id, search.hint, at.width(), search.shortcuts);
            asked.went = went(ui, &response);
            // (The keys stay in it where the page sends them nowhere else: nothing was found.)
            if asked.went == Some(Went::Enter) { response.request_focus(); }
            if !response.has_focus() { response.hover_tip(search.about); }
        }
        if let Some(choice) = choice {
            let at = next(sizes.choice[form.choice]);
            let mut own = ui.new_child(UiBuilder::new().id(id.with("choice_part")).max_rect(at).layout(Layout::left_to_right(Align::Center)));
            if form.choice == 0 {
                let names: Vec<(usize, &str)> = choice.names.iter().copied().enumerate().collect();
                widgets::segmented_fill(&mut own, choice.at, &names);
            } else {
                let names: Vec<(usize, String)> = choice.names.iter().map(|name| t(name).to_string()).enumerate().collect();
                super::choice(&mut own, "head_choice", at.width(), "", choice.at, &names);
            }
        }
        if let Some(filters) = filters { filters_button(ui, id, next(sizes.filters[form.filters]), filters, form.filters == 0); }
        if let Some(order) = order { order_button(ui, id, next(sizes.order[form.order]), order, form.order == 0); }
        if let Some(list) = list { view_switch(ui, id, next(sizes.view), list); }
        if let Some(one) = dice.filter(|_| form.dice) { asked.dice = die(ui, id, next(sizes.dice), &one); }
        if !form.two { ends(ui, &mut asked); }
        asked
    }
}

/// A count's least room, a rail's while it is being counted.
const COUNT_LEAST: f32 = 36.0;

fn title_words(ui: &Ui, title: &str) -> Arc<Galley> {
    widgets::galley(ui, RichText::new(t(title)).font(display(28.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.6)))
}

fn count_words(ui: &Ui, count: &Count) -> Arc<Galley> {
    widgets::galley(ui, RichText::new(&count.shown).font(strong(14.0)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)))
}

/// The page's name, lettered as TA's titles are, and how many it lists on its line.
fn name(ui: &Ui, id: Id, rect: Rect, title: &str, about: &str, count: Option<Count>) {
    let words = title_words(ui, title);
    let at = pos2(rect.left() + 1.0, (rect.center().y - words.size().y / 2.0).round());
    let area = Rect::from_min_size(at, words.size());
    let line = at.y + words.rows.first().map_or(words.size().y, |row| row.pos.y + baseline(row));
    let heading = ui.interact(area, id.with("title"), Sense::hover());
    heading.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t(title)));
    heading.hover_tip(t(about));
    // (Cut at the head's end where even its least is wider: the smallest window at the largest scale.)
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(Rect::from_x_y_ranges(rect.left()..=rect.right() + 1.0, ui.clip_rect().y_range())));
    metal::embossed(&painter, at, words, TEXT_BRIGHT);
    let Some(count) = count else { return };
    if count.working {
        let rail = Rect::from_min_size(pos2(area.right() + 12.0, rect.center().y - 1.0), vec2((rect.right() - area.right() - 12.0).max(COUNT_LEAST), 8.0));
        let shown = ui.interact(rail.expand2(vec2(2.0, 8.0)), id.with("count"), Sense::hover());
        shown.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &count.said));
        shown.hover_tip(count.said.as_str());
        ta_ui::progress::paint(ui, rail, None, true);
        return;
    }
    let words = count_words(ui, &count);
    let up = words.rows.first().map_or(words.size().y, |row| row.pos.y + baseline(row));
    let at = pos2(area.right() + 12.0, (line - up).round());
    let shown = ui.interact(Rect::from_min_size(at, words.size()).expand(2.0), id.with("count"), Sense::hover());
    shown.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &count.said));
    shown.hover_tip(count.said.as_str());
    painter.galley(at, words, if count.some { AMBER_BRIGHT } else { STEEL });
}

/// How far down a row of text its letters stand.
fn baseline(row: &egui::epaint::text::PlacedRow) -> f32 {
    row.glyphs.first().map_or(row.size.y, |glyph| glyph.pos.y)
}

/// Between two tabs.
const TAB_GAP: f32 = 24.0;

/// A tab's words in two parts: its name, and how many it lists after the dot between them (nothing, in a
/// language that says it otherwise: the name is then all of it).
fn parted(label: &str) -> (&str, &str, &str) {
    let number = label.char_indices().rev().take_while(|(_, c)| c.is_ascii_digit() || matches!(c, ' ' | '/')).last().map_or(label.len(), |(at, _)| at);
    let number = number + label[number..].chars().take_while(|c| *c == ' ').count();
    let name = label[..number].trim_end_matches(|c: char| c == '·' || c.is_whitespace());
    (name, &label[name.len()..number], &label[number..])
}

/// A tab's words: its name lettered as the page's titles are, a size down, and its number on the name's line
/// as a title's count is.
fn tab_words(ui: &Ui, tab: &Tab, chosen: bool, hot: bool) -> Arc<Galley> {
    let (name, dot, number) = parted(&tab.label);
    let mut job = egui::text::LayoutJob::default();
    let format = |font, spacing, colour| egui::TextFormat { extra_letter_spacing: ta_ui::i18n::tracking(spacing), ..egui::TextFormat::simple(font, colour) };
    job.append(name, 0.0, format(display(22.0), 1.4, if chosen { TEXT_BRIGHT } else if hot { TEXT } else { STEEL }));
    // (The dot of its words, unseen: smaller, the number stands apart from the name by itself.)
    job.append(dot, 0.0, format(strong(9.0), 0.0, Color32::TRANSPARENT));
    job.append(number, 0.0, format(strong(14.0), 0.6, if tab.some { AMBER_BRIGHT } else if chosen || hot { STEEL } else { STEEL_DIM }));
    ui.painter().layout_job(job)
}

/// The page's views as tabs, a brass bar under the one shown, which slides to the other as it is chosen; then the
/// mark of what went wrong.
fn views(ui: &Ui, id: Id, rect: Rect, tabs: &[Tab], at: &mut usize, trouble: Option<Trouble<'_>>, whole: bool) {
    let mut x = rect.left();
    let mut under = None;
    // (Cut at the head's end where even its least is wider, as a title is.)
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(Rect::from_x_y_ranges(rect.left() - 4.0..=rect.right() + 6.0, ui.clip_rect().y_range())));
    for (place, tab) in tabs.iter().enumerate() {
        let tab_id = id.with(("tab", place));
        let hot = ui.ctx().read_response(tab_id).is_some_and(|response| response.hovered());
        let chosen = *at == place;
        let words = tab_words(ui, tab, chosen, hot);
        let width = words.size().x.ceil();
        let response = ui.interact(Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height())), tab_id, Sense::click());
        response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), chosen, &tab.label));
        widgets::reveal_focus(ui, &response);
        let place_at = pos2(x + 1.0, (rect.center().y - words.size().y / 2.0 - 1.0).round());
        if chosen {
            // (Standing off the page as a title does; its number does not.)
            let name = widgets::galley(ui, RichText::new(parted(&tab.label).0).font(display(22.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
            metal::embossed(&painter, place_at, name, TEXT_BRIGHT);
        }
        painter.galley(place_at, words, TEXT);
        if chosen { under = Some((x, width)); } else if hot {
            painter.rect_filled(Rect::from_min_size(pos2(x, rect.bottom() - 3.0), vec2(width, 2.0)), 0.0, LINE_HI);
        }
        if tab.wrong.is_some() { painter.add(metal::lamp(pos2(x + width + 7.0, rect.top() + 9.0), 4.0, AMBER, 1.0)); }
        widgets::focus_ring(ui, &response, response.rect.expand2(vec2(3.0, 0.0)));
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let response = match tab.wrong { Some(wrong) => response.hover_tip(wrong), None => response };
        if response.clicked() && !chosen {
            sound::play(ui.ctx(), UiSound::Tab);
            *at = place;
        }
        x += width + TAB_GAP;
    }
    if let Some((x, width)) = under {
        let x = motion::glide(ui.ctx(), id.with("tab_bar_x"), x - rect.left(), 0.16) + rect.left();
        let width = motion::glide(ui.ctx(), id.with("tab_bar_width"), width, 0.16);
        painter.add(metal::vgrad(Rect::from_min_size(pos2(x, rect.bottom() - 4.0), vec2(width, 3.0)), AMBER_BRIGHT, AMBER_DIM));
    }
    if let Some(trouble) = trouble {
        let at = Rect::from_min_size(pos2(x, rect.center().y - CONTROL / 2.0).round(), vec2(trouble_width(ui, &trouble, whole), CONTROL));
        trouble_mark(ui, id, at, trouble, whole);
    }
}

fn trouble_words(ui: &Ui, trouble: &Trouble<'_>, whole: bool) -> Arc<Galley> {
    if whole { return words(ui, trouble.label, 12.0); }
    words(ui, &trouble.count.to_string(), 12.0)
}

fn trouble_width(ui: &Ui, trouble: &Trouble<'_>, whole: bool) -> f32 { (trouble_words(ui, trouble, whole).size().x + 36.0).ceil() }

/// The mark of what went wrong: a warning's triangle in red, and how many.
fn trouble_mark(ui: &Ui, id: Id, rect: Rect, trouble: Trouble<'_>, whole: bool) {
    let open = *trouble.open;
    let (response, hot) = slot(ui, id.with("trouble"), rect, Slab::Slot, open);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, trouble.label));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let colour = RED.lerp_to_gamma(TEXT_BRIGHT, 0.35 * hot);
    let up = vec2(0.0, if open { -1.0 } else { 0.0 });
    let c = pos2(rect.left() + 15.0, rect.center().y) + up;
    let painter = ui.painter();
    painter.add(Shape::convex_polygon(vec![c + vec2(0.0, -6.5), c + vec2(7.0, 5.5), c + vec2(-7.0, 5.5)], colour, Stroke::NONE));
    painter.rect_filled(Rect::from_min_max(c + vec2(-0.9, -2.5), c + vec2(0.9, 1.8)), 0.0, BG_DEEP);
    painter.rect_filled(Rect::from_min_max(c + vec2(-0.9, 2.8), c + vec2(0.9, 4.4)), 0.0, BG_DEEP);
    let words = trouble_words(ui, &trouble, whole);
    let at = (pos2(rect.left() + 27.0, rect.center().y - words.size().y / 2.0) + up).round();
    painter.galley_with_override_text_color(at, words, colour);
    if response.hover_tip(trouble.tip).clicked() {
        *trouble.open = !open;
        sound::play(ui.ctx(), UiSound::Toggle);
    }
}

/// Where the keys go from the search: Enter to what it found first, Down into the list.
fn went(ui: &Ui, response: &Response) -> Option<Went> {
    let enter = |i: &egui::InputState| i.key_pressed(Key::Enter) && i.modifiers.is_none();
    if response.lost_focus() && ui.input(enter) { return Some(Went::Enter); }
    if response.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        // (Where the keys go is the page's to say: egui's own move, to whatever is nearest below, is
        // held back.)
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        return Some(Went::Down);
    }
    None
}

/// The one button: in words, in fewer, or a plus alone. (In steel: the brass of a page is what its chosen
/// thing is for, a battle on a map, a skin put on, beside its picture.)
fn button(ui: &mut Ui, id: Id, rect: Rect, main: &Main<'_>, form: usize) -> bool {
    let mut own = ui.new_child(UiBuilder::new().id(id.with("main_part")).max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    let label = match form { 0 => main.label, 1 if !main.short.is_empty() => main.short, 2 => "", _ => main.label };
    let response = own.add_enabled(main.why_not.is_none(), ActionButton::secondary(label).size(rect.width(), CONTROL));
    if form == 2 {
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(t(main.label)));
        let colour = if main.why_not.is_none() { Slab::Steel.text(if response.hovered() { 1.0 } else { 0.0 }) } else { STEEL_DIM };
        plus(ui.painter(), rect.center() + vec2(0.0, if response.is_pointer_button_down_on() { 1.0 } else { 0.0 }), 1.0, colour);
    }
    if main.lit && main.why_not.is_none() { ui.painter().add(metal::lamp(rect.right_top() + vec2(-4.0, 4.0), 3.5, AMBER, 1.0)); }
    // (Its words whole where it says fewer.)
    let tip = if form == 0 { main.tip.to_string() } else { format!("{}\n{}", t(main.label), main.tip) };
    response.hover_tip(tip).disabled_tip(main.why_not.unwrap_or_default()).clicked()
}

/// A control in the head's own slot: its response, and how lit it is (0 to 1).
fn slot(ui: &Ui, id: Id, rect: Rect, kind: Slab, held: bool) -> (Response, f32) {
    let response = ui.interact(rect, id, Sense::click());
    widgets::reveal_focus(ui, &response);
    let hot = ui.ctx().animate_bool_with_time(id.with("hot"), response.hovered(), 0.1);
    let lit = widgets::press_light(ui, &response);
    ui.painter().add(metal::slab(ui.ctx(), rect, kind, hot.max(lit * 1.6), response.is_pointer_button_down_on()));
    if held {
        // (Pressed in for as long as what it opens is open, with the brass bar of what is chosen.)
        let chip = rect.shrink(2.5);
        ui.painter().add(metal::slab(ui.ctx(), chip, Slab::Steel, 0.0, true));
        let bar = Rect::from_min_max(pos2(chip.min.x + 6.0, chip.max.y - 4.0), pos2(chip.max.x - 6.0, chip.max.y - 2.0));
        ui.painter().add(metal::vgrad(bar, AMBER_BRIGHT, AMBER_DIM));
    }
    widgets::focus_ring(ui, &response, rect);
    (response.on_hover_cursor(CursorIcon::PointingHand), hot.max(lit))
}

/// What is on a slot: lit where it is held, lighter under the pointer.
fn ink(held: bool, hot: f32) -> Color32 {
    if held { Color32::from_rgb(255, 250, 214) } else { STEEL.lerp_to_gamma(TEXT_BRIGHT, hot) }
}

/// The filters behind one button: a funnel, its word where there is room, and how many are set.
fn filters_button(ui: &Ui, id: Id, rect: Rect, filters: Filters<'_>, full: bool) {
    let open = *filters.open;
    let (response, hot) = slot(ui, id.with("filters"), rect, Slab::Slot, open);
    let set = filters.set.len();
    let label = if set == 0 { t("FILTERS").to_string() } else { format!("{} ({set})", t("FILTERS")) };
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, &label));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
    ui.ctx().data_mut(|d| d.insert_temp(notch_id(id), rect.center().x));
    let painter = ui.painter();
    let colour = if set > 0 && !open { AMBER_BRIGHT } else { ink(open, hot) };
    let up = vec2(0.0, if open { -1.0 } else { 0.0 });
    funnel(painter, pos2(rect.left() + 16.0, rect.center().y) + up, colour);
    if full {
        let words = words(ui, t("FILTERS"), 12.5);
        let at = pos2(rect.left() + 28.0, rect.center().y - words.size().y / 2.0) + up;
        painter.galley_with_override_text_color(at.round(), words, if open { ink(true, hot) } else { ink(false, hot) });
    }
    let end = pos2(rect.right() - 17.0, rect.center().y) + up;
    if set > 0 {
        // (Their number, in brass: a list that leaves some out says so with its filters folded away.)
        let number = widgets::galley(ui, RichText::new(set.to_string()).font(strong(12.0)));
        let disc = Rect::from_center_size(end.round(), vec2(18.0, 16.0));
        painter.rect_filled(disc, 8.0, AMBER);
        painter.rect_stroke(disc, 8.0, Stroke::new(1.0, Color32::from_black_alpha(120)), StrokeKind::Outside);
        painter.galley_with_override_text_color((disc.center() - number.size() / 2.0).round(), number, ON_AMBER);
    } else {
        arrow(painter, end, ui.ctx().animate_bool_with_time(id.with("filters_way"), open, 0.12), ink(open, hot));
    }
    let tip = if set > 0 { tf("Filters set: {names}", &[("names", &crate::pages::listed(filters.set))]) }
        else { t(if open { "Fold the filters away" } else { "Choose what the list shows" }).to_string() };
    if response.hover_tip(tip).clicked() {
        *filters.open = !open;
        sound::play(ui.ctx(), UiSound::Toggle);
    }
}

/// The order behind one button, the menus' plate under it: its bars and its name, or the bars alone.
fn order_button(ui: &Ui, id: Id, rect: Rect, order: Order<'_>, full: bool) {
    let menu_id = order_id(id);
    let open = menu::target(ui.ctx(), menu_id).is_some();
    let (response, hot) = slot(ui, id.with("order_button"), rect, Slab::Slot, open);
    let name = order.names.get(*order.at).cloned().unwrap_or_default();
    let label = format!("{}  {name}", t("ORDER"));
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, &label));
    let painter = ui.painter();
    let up = vec2(0.0, if open { -1.0 } else { 0.0 });
    let colour = ink(open, hot);
    bars(painter, pos2(if full { rect.left() + 16.0 } else { rect.center().x }, rect.center().y) + up, colour);
    if full {
        let words = words(ui, &name, 12.5);
        painter.galley_with_override_text_color((pos2(rect.left() + 29.0, rect.center().y - words.size().y / 2.0) + up).round(), words, colour);
        arrow(painter, pos2(rect.right() - 12.0, rect.center().y) + up, 0.0, colour);
    }
    if response.clicked() { menu::open_under(ui.ctx(), menu_id, "order", rect, false, by_keys(&response).then_some(response.id)); }
    response.hover_tip(label.as_str());
    let mut choices = Menu::bare();
    for (at, name) in order.names.iter().enumerate() {
        choices.add_text(name.clone(), Icon::Chosen(at == *order.at), at);
    }
    if menu::target(ui.ctx(), menu_id).is_some() && let Some(at) = menu::show(ui, menu_id, &choices) { *order.at = at; }
}

/// Cards or a list: the two as marks in one slot, the chosen one's chip gliding between them.
fn view_switch(ui: &Ui, id: Id, rect: Rect, list: &mut bool) {
    let half = rect.width() / 2.0;
    let cell = |at: usize| Rect::from_min_size(pos2(rect.left() + at as f32 * half, rect.top()), vec2(half, rect.height()));
    let mut hot = [false; 2];
    let mut responses = Vec::with_capacity(2);
    for (at, name) in [t("CARDS"), t("LIST")].into_iter().enumerate() {
        let chosen = *list == (at == 1);
        let response = ui.interact(cell(at), id.with(("view", at)), Sense::click());
        response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, chosen, name));
        widgets::reveal_focus(ui, &response);
        if response.clicked() && !chosen {
            *list = at == 1;
            sound::play(ui.ctx(), UiSound::Toggle);
        }
        hot[at] = response.hovered();
        responses.push(response.on_hover_cursor(CursorIcon::PointingHand).hover_tip(name));
    }
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), rect, Slab::Slot, 0.0, false));
    let along = motion::glide(ui.ctx(), id.with("view_chip"), if *list { 1.0 } else { 0.0 }, 0.12);
    let chip = cell(0).shrink(2.5).translate(vec2(half * along, 0.0));
    painter.add(metal::slab(ui.ctx(), chip, Slab::Steel, 0.0, true));
    let bar = Rect::from_min_max(pos2(chip.min.x + 6.0, chip.max.y - 4.0), pos2(chip.max.x - 6.0, chip.max.y - 2.0));
    painter.add(metal::vgrad(bar, AMBER_BRIGHT, AMBER_DIM));
    for (at, response) in responses.iter().enumerate() {
        let lit = if at == 1 { along } else { 1.0 - along };
        let colour = (if hot[at] { TEXT_BRIGHT } else { STEEL }).lerp_to_gamma(Color32::from_rgb(255, 250, 214), lit);
        let c = cell(at).center() - vec2(0.0, lit);
        if at == 0 { cards(painter, c, colour) } else { lines(painter, c, colour) }
        widgets::focus_ring(ui, response, cell(at).shrink(5.0));
    }
}

/// A die: thrown, it turns over once and shows another face. True when it is.
fn die(ui: &Ui, id: Id, rect: Rect, one: &Die) -> bool {
    let (response, hot) = slot(ui, id.with("die"), rect, Slab::Slot, false);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t(one.label)));
    let thrown = response.clicked();
    if thrown {
        sound::play(ui.ctx(), UiSound::Button);
        throw(ui.ctx(), id);
    }
    let (turn, face) = turned(ui.ctx(), id);
    dice(ui.painter(), rect.center(), turn, face, ink(false, hot));
    response.hover_tip(one.tip);
    thrown
}

fn die_id(id: Id) -> Id { id.with("die_thrown") }

/// The die of the head `id` thrown (from its key, or the menu, as from itself).
pub fn throw(ctx: &Context, id: Id) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let (_, face) = d.get_temp::<(f64, usize)>(die_id(id)).unwrap_or((0.0, 4));
        d.insert_temp(die_id(id), (now, (face + 2) % 6));
    });
}

/// How far the die has turned (0 to 1, at rest at both), and the face it shows (0 to 5).
fn turned(ctx: &Context, id: Id) -> (f32, usize) {
    const LENGTH: f32 = 0.42;
    let Some((since, face)) = ctx.data(|d| d.get_temp::<(f64, usize)>(die_id(id))) else { return (0.0, 4) };
    if motion::reduced(ctx) || motion::still(ctx) { return (0.0, face) }
    let k = motion::progress(ctx.input(|i| i.time), since, LENGTH);
    if k >= 1.0 { return (0.0, face) }
    ctx.request_repaint();
    (motion::out_cubic(k), if k < 0.35 { (face + 4) % 6 } else { face })
}

/// Everything else done to the collection: three dots, the menus' plate under them.
fn more_button(ui: &Ui, id: Id, rect: Rect) {
    let button = id.with("more_button");
    let open = menu::target(ui.ctx(), menu_id(id)).is_some();
    if let Some(from) = dots(ui, button, rect, open, t("MORE"), t("MORE")) { menu::open_under(ui.ctx(), menu_id(id), "more", rect, true, from); }
}

/// The button of three dots `id` in `rect`, `name` to a screen reader, pressed in while what it opens is
/// `open`: when it is pressed, the widget the keys are to come back to, where it was pressed with them.
fn dots(ui: &Ui, id: Id, rect: Rect, open: bool, name: &str, tip: &str) -> Option<Option<Id>> {
    let (response, hot) = slot(ui, id, rect, Slab::Steel, open);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let c = rect.center() + vec2(0.0, if open { -1.0 } else if response.is_pointer_button_down_on() { 1.0 } else { 0.0 });
    for along in [-6.0, 0.0, 6.0] {
        let dot = c + vec2(along, 0.0);
        ui.painter().circle_filled(dot + vec2(1.0, 1.0), 1.9, Color32::from_black_alpha(190));
        ui.painter().circle_filled(dot, 1.9, if open { ink(true, hot) } else { Slab::Steel.text(hot) });
    }
    let asked = response.clicked().then(|| by_keys(&response).then_some(response.id));
    response.hover_tip(tip);
    asked
}

/// Whether a control was pressed with the keys (or a gamepad), not the mouse.
fn by_keys(response: &Response) -> bool {
    response.has_focus() && !response.clicked_by(egui::PointerButton::Primary)
}

/// Three dots on a button of `size`, for what else can be done with the item `target` of a page, called
/// `name`: its menu (`menu`, which the page shows) opens under it. `tip` (translated) says what is in it.
pub fn more_menu(ui: &mut Ui, menu: Id, target: &str, name: &str, size: Vec2, tip: &str) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let open = menu::target(ui.ctx(), menu).is_some_and(|of| of == target);
    let name = format!("{}: {name}", t("MORE"));
    if let Some(from) = dots(ui, more_id(menu, target), rect, open, &name, tip) { menu::open_under(ui.ctx(), menu, target, rect, true, from); }
}

/// The button that opens `menu` for `target` ([`more_menu`]).
pub fn more_id(menu: Id, target: &str) -> Id { menu.with(("button", target)) }

// ---- The filters, unfolded -----------------------------------------------------------------------

fn notch_id(id: Id) -> Id { id.with("notch") }

/// The head's filters, under it while they are `open`: a strip let into the page, notched under the
/// button they came from. It slides out from under the head, the page moving down with it.
pub fn drawer(ui: &mut Ui, id: Id, open: bool, add: impl FnOnce(&mut Ui)) {
    const MARGIN: Vec2 = vec2(8.0, 7.0);
    const NOTCH: f32 = 5.0;
    let ctx = ui.ctx().clone();
    let shown = motion::glide(&ctx, id.with("drawer"), if open { 1.0 } else { 0.0 }, 0.15);
    if shown <= 0.0 {
        ui.add_space(space::S - ui.spacing().item_spacing.y);
        return;
    }
    let tall_id = id.with("drawer_height");
    let tall: f32 = ctx.data(|d| d.get_temp(tall_id)).unwrap_or(42.0);
    let width = ui.available_width();
    let top = ui.cursor().min;
    let out = (tall * shown).round();
    let strip = Rect::from_min_size(pos2(top.x, top.y + NOTCH - (tall - out)), vec2(width, tall));
    let clip = Rect::from_min_max(top, pos2(top.x + width + 1.0, top.y + NOTCH + out + 1.0));
    let mut own = ui.new_child(UiBuilder::new().id(id.with("drawer_part")).max_rect(strip.shrink2(MARGIN)).layout(Layout::top_down(Align::Min)));
    own.set_clip_rect(ui.clip_rect().intersect(clip));
    own.multiply_opacity(shown);
    if let Some(x) = ctx.data(|d| d.get_temp::<f32>(notch_id(id))) {
        let at = pos2(x.clamp(strip.left() + 12.0, strip.right() - 12.0), strip.top());
        own.painter().add(Shape::convex_polygon(vec![at + vec2(-7.0, 0.5), at + vec2(0.0, 0.5 - NOTCH), at + vec2(7.0, 0.5)], INSET, Stroke::NONE));
    }
    own.painter().add(metal::well(strip, INSET));
    add(&mut own);
    let measured = (own.min_rect().height() + 2.0 * MARGIN.y).round();
    if (measured - tall).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(tall_id, measured));
        ctx.request_repaint();
    }
    ui.allocate_rect(Rect::from_min_size(top, vec2(width, NOTCH + out)), Sense::hover());
    ui.add_space(space::S - ui.spacing().item_spacing.y);
}

// ---- Its marks -----------------------------------------------------------------------------------

fn plus(painter: &Painter, c: Pos2, scale: f32, colour: Color32) {
    let stroke = Stroke::new(2.4 * scale, colour);
    painter.line_segment([c - vec2(6.0 * scale, 0.0), c + vec2(6.0 * scale, 0.0)], stroke);
    painter.line_segment([c - vec2(0.0, 6.0 * scale), c + vec2(0.0, 6.0 * scale)], stroke);
}

fn funnel(painter: &Painter, c: Pos2, colour: Color32) {
    let p = |x: f32, y: f32| c + vec2(x, y);
    painter.add(Shape::convex_polygon(vec![p(-6.0, -5.0), p(6.0, -5.0), p(1.3, 0.8), p(-1.3, 0.8)], colour, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![p(-1.3, 0.4), p(1.3, 0.4), p(1.3, 4.4), p(-1.3, 6.0)], colour, Stroke::NONE));
}

/// Bars from long to short: an order.
fn bars(painter: &Painter, c: Pos2, colour: Color32) {
    for (y, length) in [(-4.5, 12.0), (0.0, 8.0), (4.5, 4.0)] {
        painter.rect_filled(Rect::from_min_size(c + vec2(-6.0, y - 1.0), vec2(length, 2.0)), 0.0, colour);
    }
}

/// A small arrow down, turned up by `up`.
fn arrow(painter: &Painter, c: Pos2, up: f32, colour: Color32) {
    let y = 2.0 * (1.0 - 2.0 * up);
    painter.add(Shape::line(vec![c + vec2(-4.0, -y), c + vec2(0.0, y), c + vec2(4.0, -y)], Stroke::new(1.6, colour)));
}

fn cards(painter: &Painter, c: Pos2, colour: Color32) {
    for (x, y) in [(-5.5, -5.5), (1.0, -5.5), (-5.5, 1.0), (1.0, 1.0)] {
        painter.rect_filled(Rect::from_min_size(c + vec2(x, y), vec2(4.5, 4.5)), 0.5, colour);
    }
}

fn lines(painter: &Painter, c: Pos2, colour: Color32) {
    for y in [-4.5, 0.0, 4.5] {
        painter.rect_filled(Rect::from_min_size(c + vec2(-6.0, y - 1.0), vec2(2.0, 2.0)), 0.0, colour);
        painter.rect_filled(Rect::from_min_size(c + vec2(-2.5, y - 1.0), vec2(8.5, 2.0)), 0.0, colour);
    }
}

/// The die `id` as it was thrown last ([`throw`]), `scale` times as large as the head's, round `c`.
pub fn thrown_die(ui: &Ui, id: Id, c: Pos2, scale: f32, colour: Color32) {
    let (turn, face) = turned(ui.ctx(), id);
    scaled_dice(ui.painter(), c, scale, turn, face, colour);
}

/// A die, `turn` (0 to 1) of the way round, showing `face` (0 to 5, a one to a six).
pub fn dice(painter: &Painter, c: Pos2, turn: f32, face: usize, colour: Color32) { scaled_dice(painter, c, 1.0, turn, face, colour); }

fn scaled_dice(painter: &Painter, c: Pos2, scale: f32, turn: f32, face: usize, colour: Color32) {
    const PIPS: [&[(f32, f32)]; 6] = [
        &[(0.0, 0.0)],
        &[(-1.0, -1.0), (1.0, 1.0)],
        &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
        &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)],
        &[(-1.0, -1.0), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
        &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
    ];
    // (It hops as it turns.)
    let c = c - vec2(0.0, (turn * std::f32::consts::PI).sin() * 3.0 * scale);
    let (sin, cos) = (turn * std::f32::consts::PI).sin_cos();
    let p = |x: f32, y: f32| c + vec2(x * cos - y * sin, x * sin + y * cos) * scale;
    const HALF: f32 = 6.5;
    painter.add(Shape::closed_line(vec![p(-HALF + 1.0, -HALF), p(HALF - 1.0, -HALF), p(HALF, -HALF + 1.0), p(HALF, HALF - 1.0), p(HALF - 1.0, HALF), p(-HALF + 1.0, HALF),
        p(-HALF, HALF - 1.0), p(-HALF, -HALF + 1.0)], Stroke::new(1.5 * scale.sqrt(), colour)));
    for (x, y) in PIPS[face.min(5)] {
        painter.circle_filled(p(x * 3.2, y * 3.2), 1.25 * scale, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three pages' heads as they measure in English, then as in a language of long words.
    fn heads() -> Vec<(&'static str, Sizes)> {
        let maps = Sizes { lead: [135.0; 2], search: true, choice: [0.0; 2], filters: [118.0, 50.0], order: [130.0, 34.0], view: 66.0, dice: 34.0, main: [135.0, 90.0, 34.0], more: 34.0 };
        let mods = Sizes { lead: [310.0; 2], search: true, choice: [0.0; 2], filters: [118.0, 50.0], order: [115.0, 34.0], view: 66.0, dice: 0.0, main: [175.0, 90.0, 34.0], more: 34.0 };
        let skins = Sizes { lead: [140.0; 2], search: true, choice: [290.0, 110.0], filters: [0.0; 2], order: [0.0; 2], view: 66.0, dice: 34.0, main: [100.0, 100.0, 34.0], more: 34.0 };
        let long = |sizes: Sizes| Sizes { lead: sizes.lead.map(|w| w * 1.2), choice: sizes.choice.map(|w| w * 1.4), filters: [sizes.filters[0] * 1.2, sizes.filters[1]], order: [sizes.order[0] * 1.3, sizes.order[1]],
            main: [sizes.main[0] * 1.4, sizes.main[1] * 1.4, sizes.main[2]], ..sizes };
        // (What went wrong after the tabs, in words or as how many.)
        let troubled = Sizes { lead: [450.0, 380.0], ..mods };
        vec![("maps", maps), ("mods", mods), ("mods, one unread", troubled), ("skins", skins), ("maps, long", long(maps)), ("mods, long", long(mods)), ("skins, long", long(skins)),
            ("the load order", Sizes { search: false, filters: [0.0; 2], order: [0.0; 2], view: 0.0, ..troubled })]
    }

    /// How wide a form's rows are.
    fn widths(sizes: &Sizes, form: &Form) -> (f32, f32) {
        let tools = if sizes.search { row(&[form.search, sizes.choice[form.choice], sizes.filters[form.filters], sizes.order[form.order], sizes.view, if form.dice { sizes.dice } else { 0.0 }]) } else { 0.0 };
        let ends = row(&[sizes.main[form.main], sizes.more]);
        if form.two { (form.lead + GROUP + ends, tools) } else if sizes.search { (form.lead + GROUP + tools + GROUP + ends, 0.0) } else { (form.lead + GROUP + ends, 0.0) }
    }

    /// However wide the page, no row of a head runs past it, the search keeps room for a word, and a
    /// wider page never has less of a head than a narrower one.
    #[test]
    fn a_head_stands_inside_its_page_at_every_width() {
        for (name, sizes) in heads() {
            let mut last: Option<Form> = None;
            for room in (380..2400).map(|room| room as f32) {
                let form = plan(&sizes, room);
                let (first, second) = widths(&sizes, &form);
                assert!(first <= room + 0.01 && second <= room + 0.01, "{name} in {room}: {form:?} is {first} and {second} wide");
                assert!(!sizes.search || form.search >= 100.0, "{name} in {room}: {form:?}");
                if let Some(last) = last { assert!(last.two || !form.two, "{name}: one row in {}, two in {room}", room - 1.0); }
                last = Some(form);
            }
            let widest = plan(&sizes, 2000.0);
            assert!(!widest.two && widest.whole && widest.order == 0 && widest.main == 0 && widest.filters == 0 && widest.dice, "{name}: whole in a wide page, {widest:?}");
        }
    }

    /// A tab's words part into its name and how many it lists, whatever stands between them; words of a
    /// language that puts the number elsewhere stay whole, and no letter is lost either way.
    #[test]
    fn a_tabs_number_stands_apart_from_its_name() {
        for (label, name, number) in [("LIBRARY · 41", "LIBRARY", "41"), ("LIBRARY · 12 / 41", "LIBRARY", "12 / 41"), ("LOAD ORDER · 5", "LOAD ORDER", "5"), ("MODS 2", "MODS", "2"), ("41 MODS", "41 MODS", ""),
            ("庫 · 7", "庫", "7"), ("", "", ""), ("7", "", "7")] {
            let (a, dot, b) = parted(label);
            assert_eq!((a, b), (name, number), "{label}");
            assert_eq!(format!("{a}{dot}{b}"), label);
        }
    }

    /// In the default window (a page 863 points wide) every head is one row, and in the smallest at most
    /// two.
    #[test]
    fn a_head_is_one_row_in_the_default_window() {
        for (name, sizes) in heads() {
            let form = plan(&sizes, 863.0);
            assert!(!form.two, "{name}: {form:?}");
        }
    }

    /// A page's head by the keys alone, the Mods page's: its tabs say how many each lists, a search leaving some
    /// out too, and lead to it; what the look through the folders found wrong is a mark beside them that unfolds it;
    /// FILTERS counts those set; what is done to the library as a whole is behind "...", which gives the keys back.
    #[test]
    fn a_head_counts_marks_and_keeps_the_rest_behind_its_dots() {
        use crate::app::{ModsTab, Page, driven::Driven};
        use egui::accesskit::Role;
        let (mut player, _, _) = Driven::new("head", &["First"], vec2(1120.0, 720.0));
        for (id, manifest) in [("naval", "id = \"naval\"\nname = \"Naval Additions\"\n"), ("tweaks", "id = \"tweaks\"\nname = \"Ship Tweaks\"\n"), ("broken", "id = [")] {
            let dir = player.root.join("mods").join(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("mod.toml"), manifest).unwrap();
        }
        player.app.refresh_mods();
        player.app.open_page(Page::Mods);
        player.settle();
        let called = |player: &Driven, start: &str| player.spoken.iter().find(|control| control.role != Role::Label && control.name.starts_with(start)).map(|control| control.name.clone());
        let all = called(&player, "LIBRARY · ").expect("the library's tab");
        let of = all.trim_start_matches("LIBRARY · ").to_string();
        assert!(of.parse::<usize>().is_ok_and(|many| many > 2), "{all}");
        // Searched: how many of them, on the tab itself.
        player.focus_on("Search mods");
        player.frame(vec![egui::Event::Text("naval add".into())]);
        player.settle();
        assert_eq!(called(&player, "LIBRARY · "), Some(format!("LIBRARY · 1 / {of}")));
        player.tap(Key::ArrowDown);
        assert!(player.focused().is_some_and(|card| card.starts_with("Naval Additions")), "to what it found: {:?}", player.focused());
        player.app.mod_library.query.clear();
        player.settle();
        // What went wrong.
        let problems = called(&player, "PROBLEMS · ").expect("the mark of the one that does not read");
        assert!(!player.words.iter().any(|word| word.text.contains("broken")), "folded away");
        player.focus_on(&problems);
        player.tap(Key::Enter);
        assert!(player.words.iter().any(|word| word.text.contains("broken")), "{:?}", player.words.iter().map(|word| &word.text).collect::<Vec<_>>());
        player.tap(Key::Enter);
        // The filters set, counted with the drawer folded away.
        assert!(player.named("FILTERS").is_some());
        player.app.mod_library.filter = crate::mod_library::Filter::Enabled;
        player.settle();
        assert!(player.named("FILTERS (1)").is_some());
        player.app.mod_library.filter = crate::mod_library::Filter::All;
        // The rest, behind the dots.
        player.settle();
        for rest in ["MOD FOLDERS…", "RESCAN", "SUPREME COMMANDER…"] { assert!(player.named(rest).is_none(), "{rest} is no button of the head's"); }
        player.focus_on("MORE");
        player.tap(Key::Enter);
        for rest in ["INSTALL FROM FILE…", "MOD FOLDERS…", "RESCAN", "SUPREME COMMANDER…"] { assert!(player.named(rest).is_some(), "{rest}: {:?}", player.spoken.iter().map(|control| &control.name).collect::<Vec<_>>()); }
        player.tap(Key::Escape);
        assert_eq!((player.focused().as_deref(), player.named("MOD FOLDERS…").is_none()), (Some("MORE"), true));
        // The load order's tab: no search over it, and back again.
        player.focus_on("LOAD ORDER · 0");
        player.tap(Key::Enter);
        assert!(player.app.mods_tab == ModsTab::LoadOrder && player.named("Search mods").is_none() && player.named("FILTERS").is_none());
        player.focus_on(&all);
        player.tap(Key::Enter);
        assert!(player.app.mods_tab == ModsTab::Library && player.named("Search mods").is_some());
        player.done();
    }

    /// The die comes to rest on another face than it was thrown from.
    #[test]
    fn a_thrown_die_shows_another_face() {
        let ctx = Context::default();
        let id = Id::new("head");
        let (_, before) = turned(&ctx, id);
        throw(&ctx, id);
        let (_, after) = turned(&ctx, id);
        ctx.data_mut(|d| { let (_, face) = d.get_temp::<(f64, usize)>(die_id(id)).unwrap(); d.insert_temp(die_id(id), (-10.0, face)); });
        let (turn, rest) = turned(&ctx, id);
        assert_eq!(turn, 0.0, "at rest");
        assert_ne!(before, rest);
        assert!(after < 6 && rest < 6);
    }
}
