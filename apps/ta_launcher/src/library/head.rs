//! A library page's head: everything that stands over its screens, one part for Maps, Mods and
//! Skins, in one row where the page has the width and in two where it has not, so that the pictures
//! begin at the top of the page. From its left: the page's name and how many it lists, or its tabs; what
//! it is looked through by most, a press each; all else that says what it shows and how, behind one button that
//! tells how much of it is set (it unfolds under the head: [`drawer`]); the search; the one thing done to the
//! collection most; and at the page's edge everything else done to it, in a menu. Beside a chosen one's screen the
//! last three stand over that, as wide as it is, and the rest ends where the library's screen does.
//!
//! What gives way in a narrower page, or in a longer language, is worked out in one place ([`plan`]):
//! the filters' word first, then the die, the name before the tabs, the choices side by side; then the search comes in
//! among the rest; then the head takes a second row.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Align, Color32, Context, CursorIcon, FocusDirection, Galley, Id, Key, Layout, Modifiers, Painter, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
use ta_ui::i18n::{t, tf};
use ta_ui::metal::{self, Slab};
use ta_ui::motion;
use ta_ui::sound::{self, UiSound};
use ta_ui::steel::{Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::menu::{self, Menu};
use super::screen::{self, by, level_with, lettered};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How tall a row of the head stands.
const ROW: f32 = 36.0;
/// And the controls on it, under a steel of this `weight`.
pub fn control(weight: f32) -> f32 { by(weight, 28.0, 36.0).round() }
/// How large their words are, as a button's of that height.
fn letters(tall: f32) -> f32 { if tall >= 36.0 { 15.5 } else { 14.0 } }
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
    /// The page's views as tabs, `at` the one shown, and what went wrong; before them the page's name (translated),
    /// where there is the room. `apart`: the name is a commander's, of any length; it is smaller where it has to be, and
    /// the tabs stand at the end of the room there is.
    Tabs { title: &'a str, tabs: &'a [Tab], at: &'a mut usize, trouble: Option<Trouble<'a>>, apart: bool },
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
    /// It goes with what is over the library, ending where that does, not over the chosen one's screen: that has the
    /// button, all across.
    pub among: bool,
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
    /// What it leads to is on show: its glass is lit.
    pub on: bool,
    /// It adds to the collection: where the row has no room for a word, a plus says so.
    pub adds: bool,
}

pub struct Head<'a, A> {
    pub id: Id,
    /// Whether the chosen one's screen stands beside the library's ([`super::side_by_side`]).
    pub beside: bool,
    pub lead: Lead<'a>,
    pub search: Option<Search<'a>>,
    pub choice: Option<Choice<'a>>,
    pub filters: Option<Filters<'a>>,
    /// Whether the library shows as a list (else as cards), on a page without a drawer ([`view`]).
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

// ---- Its layout -----------------------------------------------------------------------------------

/// What a head's controls take: each in full, then in less where it can stand in less. 0: not there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sizes {
    lead: [f32; 3],
    search: bool,
    /// The search stands among what is over the library ([`Search::among`]).
    among: bool,
    choice: [f32; 2],
    filters: [f32; 2],
    view: f32,
    dice: f32,
    main: [f32; 3],
    more: f32,
}

/// How a head's controls stand: in one row or two, how much of each.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Form {
    two: bool,
    /// Over two screens: the search over the chosen one's, or `among` the rest over the library's.
    beside: bool,
    among: bool,
    lead: f32,
    /// How much of the lead: whole; its tabs without the page's name; what went wrong as its number alone.
    less: usize,
    search: f32,
    choice: usize,
    filters: usize,
    dice: bool,
    main: usize,
}

/// What a head has given up so far to fit its room.
#[derive(Clone, Copy)]
struct Given {
    lead: usize,
    search: f32,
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

/// The least the search is left beside the button over a chosen one's screen, and the most it takes among the rest over
/// the library's.
const SEARCH_LEAST: f32 = 170.0;
const SEARCH_OVER: f32 = 480.0;

/// How a head of these `sizes` stands in `room`, or over two screens `beside` each other (how wide each is): whole
/// where it has the width; else giving way a step at a time, the least missed first; else in two rows, each giving way
/// for itself.
fn plan(sizes: &Sizes, room: f32, beside: Option<(f32, f32)>) -> Form {
    const BESIDE: [Given; 9] = [
        Given { lead: 0, search: 0.0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 0.0, main: 0, filters: 1, choice: 0, dice: true },
        Given { lead: 0, search: 0.0, main: 0, filters: 1, choice: 0, dice: false },
        Given { lead: 1, search: 0.0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 0.0, main: 0, filters: 1, choice: 0, dice: true },
        Given { lead: 1, search: 0.0, main: 0, filters: 0, choice: 1, dice: true },
        Given { lead: 1, search: 0.0, main: 0, filters: 1, choice: 1, dice: true },
        Given { lead: 1, search: 0.0, main: 0, filters: 1, choice: 1, dice: false },
        Given { lead: 2, search: 0.0, main: 0, filters: 1, choice: 1, dice: false },
    ];
    const ONE: [Given; 9] = [
        Given { lead: 0, search: 200.0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 200.0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 170.0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 170.0, main: 1, filters: 0, choice: 0, dice: true },
        Given { lead: 1, search: 160.0, main: 1, filters: 0, choice: 1, dice: true },
        Given { lead: 2, search: 160.0, main: 1, filters: 0, choice: 1, dice: true },
        Given { lead: 2, search: 150.0, main: 1, filters: 1, choice: 1, dice: true },
        Given { lead: 2, search: 140.0, main: 1, filters: 1, choice: 1, dice: false },
        Given { lead: 2, search: 140.0, main: 2, filters: 1, choice: 1, dice: false },
    ];
    const TOOLS: [Given; 6] = [
        Given { lead: 0, search: 170.0, main: 0, filters: 0, choice: 0, dice: true },
        Given { lead: 0, search: 150.0, main: 0, filters: 1, choice: 0, dice: true },
        Given { lead: 0, search: 150.0, main: 0, filters: 0, choice: 1, dice: true },
        Given { lead: 0, search: 140.0, main: 0, filters: 1, choice: 1, dice: true },
        Given { lead: 0, search: 130.0, main: 0, filters: 1, choice: 1, dice: false },
        Given { lead: 0, search: 60.0, main: 0, filters: 1, choice: 1, dice: false },
    ];
    let form = |given: &Given, two: bool, (less, lead): (usize, f32), search: f32, main: usize| Form {
        two, beside: false, among: false, lead, less, search, choice: given.choice, filters: given.filters, dice: given.dice, main,
    };
    let tools = |given: &Given, search: f32| row(&[search, sizes.choice[given.choice], sizes.filters[given.filters], sizes.view, if given.dice { sizes.dice } else { 0.0 }]);
    let ends = |main: usize| row(&[sizes.main[main], sizes.more]);
    // The name and the button on a row of their own: how much of each there is the room for.
    let alone = || {
        let (less, main) = [(0, 0), (1, 0), (1, 1), (2, 1), (2, 2)].into_iter().find(|&(less, main)| sizes.lead[less] + GROUP + ends(main) <= room).unwrap_or((2, 2));
        ((less, sizes.lead[less].min((room - GROUP - ends(main)).max(0.0))), main)
    };
    if !sizes.search {
        // (The views over the one screen, ending where it does; the button over the other, as wide as that is.)
        if let Some((left, _)) = beside && let Some(less) = (0..3).find(|&less| sizes.lead[less] <= left) {
            return Form { beside: true, ..form(&ONE[0], false, (less, left), 0.0, 0) };
        }
        let (lead, main) = alone();
        return form(&ONE[0], false, lead, 0.0, main);
    }
    if let Some((left, right)) = beside && sizes.among {
        // (The button and the menu have the other screen to themselves.)
        let main = (0..3).find(|&main| ends(main) <= right).unwrap_or(2);
        let used = |given: &Given| sizes.lead[given.lead] + GROUP + tools(given, SEARCH_LEAST);
        if let Some(given) = BESIDE.iter().find(|given| used(given) <= left) {
            let search = (SEARCH_LEAST + left - used(given)).min(SEARCH_OVER);
            return Form { beside: true, among: true, ..form(given, false, (given.lead, sizes.lead[given.lead]), search, main) };
        }
    } else if let Some((left, right)) = beside {
        // (The button in as many words as leave the search beside it its room.)
        let main = (0..3).find(|&main| row(&[SEARCH_LEAST, sizes.main[main], sizes.more]) <= right).unwrap_or(2);
        let search = right - if ends(main) > 0.0 { ends(main) + GAP } else { 0.0 };
        let given = BESIDE.iter().find(|given| {
            let tools = tools(given, 0.0);
            sizes.lead[given.lead] + if tools > 0.0 { GROUP + tools } else { 0.0 } <= left
        });
        if let Some(given) = given { return Form { beside: true, ..form(given, false, (given.lead, sizes.lead[given.lead]), search.max(1.0), main) }; }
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
    widgets::galley(ui, RichText::new(text).font(strong(size)))
}

/// The head's menu: one a page.
fn menu_id(id: Id) -> Id { id.with("more") }

impl<A: Clone> Head<'_, A> {
    fn sizes(&self, ui: &Ui) -> Sizes {
        let tall = control(screen::weight(ui.ctx()));
        let (small, size) = (tall + 4.0, letters(tall));
        let button = |label: &str| if label.is_empty() { 0.0 } else { ActionButton::secondary(label).height(tall).width_in(ui).ceil() };
        Sizes {
            lead: match &self.lead {
                Lead::Title { title, count, .. } => {
                    let count = count.as_ref().map_or(0.0, |count| count_words(ui, count).size().x.max(COUNT_LEAST) + COUNT_GAP);
                    [(title_words(ui, t(title)).size().x + 3.0 + count).ceil(); 3]
                }
                Lead::Tabs { title, tabs, trouble, apart, .. } => {
                    let title = (title_words(ui, title).size().x * if *apart { NAME_LEAST } else { 1.0 } + TITLE_GAP).ceil();
                    let tabs = tabs.iter().map(|tab| tab_width(ui, tab, tall)).sum::<f32>() + GAP * tabs.len().saturating_sub(1) as f32;
                    let trouble = |whole: bool| trouble.as_ref().map_or(0.0, |trouble| GAP + trouble_width(ui, trouble, whole));
                    [title + tabs + trouble(true), tabs + trouble(true), tabs + trouble(false)]
                }
                Lead::Own { width, .. } => [width.ceil(); 3],
            },
            search: self.search.is_some(),
            among: self.search.as_ref().is_some_and(|search| search.among),
            choice: self.choice.as_ref().map_or([0.0; 2], |choice| {
                let (least, _) = super::segmented_width(ui, choice.names);
                [least, widgets::combo_width(ui, choice.names.iter().map(|name| t(name).to_string()), 90.0).min(least)]
            }),
            filters: self.filters.as_ref().map_or([0.0; 2], |_| [(words(ui, t("FILTERS"), size).size().x + 2.0 * ends(tall) + 42.0).ceil(), 52.0]),
            view: if self.list.is_some() { 2.0 * small + VIEW_GAP } else { 0.0 },
            dice: if self.dice.is_some() { small } else { 0.0 },
            main: self.main.as_ref().map_or([0.0; 3], |main| {
                let short = button(if main.short.is_empty() { main.label } else { main.short });
                [button(main.label), short, if main.adds { small } else { short }]
            }),
            more: if self.menu.entries().next().is_some() { small } else { 0.0 },
        }
    }

    /// Draws the head across the page, and what was asked of it.
    pub fn show(self, ui: &mut Ui) -> Asked<A> {
        let room = ui.available_width().max(1.0);
        let sizes = self.sizes(ui);
        let tall = control(screen::weight(ui.ctx()));
        let screens = self.beside.then(|| super::side_by_side(ui.ctx(), Rect::from_min_size(ui.cursor().min, vec2(room, ROW))));
        let form = plan(&sizes, room, screens.map(|(left, right)| (left.width(), right.width())));
        let height = if form.two { 2.0 * ROW + ROWS } else { ROW };
        let (rect, _) = ui.allocate_exact_size(vec2(room, height), Sense::hover());
        let Head { id, beside: _, lead, search, choice, filters, list, dice, main, menu } = self;
        // (What is drawn in a part of its own has that part's name: whatever comes and goes before it, it is the
        // same control, and keeps the keys.)
        let mut asked = Asked { went: None, dice: false, main: false, chosen: None };
        // A control's place: from `x` along its row, in the row's middle.
        let place = |x: f32, width: f32, row: usize| {
            let top = rect.top() + row as f32 * (ROW + ROWS) + (ROW - tall) / 2.0;
            Rect::from_min_size(pos2(x.round(), top.round()), vec2(width, tall))
        };
        let whole = Rect::from_min_size(rect.min, vec2(form.lead, ROW));
        match lead {
            Lead::Title { title, about, count } => name(ui, id, whole, title, about, count),
            Lead::Tabs { title, tabs, at, trouble, apart } => {
                let whole = if apart && !form.beside && !form.two { whole.with_max_x((rect.right() - row(&[sizes.main[form.main], sizes.more]) - GROUP).max(whole.right())) } else { whole };
                views(ui, id, whole, tall, title, tabs, at, trouble, form.less);
            }
            Lead::Own { draw, .. } => {
                let mut own = ui.new_child(UiBuilder::new().id(id.with("lead_part")).max_rect(whole).layout(Layout::left_to_right(Align::Center)));
                draw(&mut own);
            }
        }
        // Where what is over the library ends, and where the search stands, beside a chosen one's screen.
        let (over, aside) = screens.filter(|_| form.beside).map_or((rect.right(), None), |(left, right)| (left.right(), Some(right.left())));
        let more_at = (sizes.more > 0.0).then(|| place(rect.right() - sizes.more, sizes.more, 0));
        let more = |ui: &mut Ui, asked: &mut Asked<A>| {
            let Some(at) = more_at else { return };
            more_button(ui, id, at);
            if menu::target(ui.ctx(), menu_id(id)).is_some() { asked.chosen = menu::show(ui, menu_id(id), &menu); }
        };
        // (With no search beside it, the button is as wide as what is chosen is.)
        let across = aside.filter(|_| search.is_none() || form.among).map_or(sizes.main[form.main], |left| (more_at.map_or(rect.right(), |more| more.left() - GAP) - left).max(1.0));
        let main_at = place(more_at.map_or(rect.right(), |more| more.left() - GAP) - across, across, 0);
        let main = |ui: &mut Ui, asked: &mut Asked<A>| if let Some(main) = &main { asked.main = button(ui, id, main_at, main, form.main); };
        // (The keys go along each row as it is read: in two rows, the button and the menu before the
        // search under them.)
        if form.two { main(ui, &mut asked); more(ui, &mut asked); }
        let tools = row(&[if form.among { form.search } else { 0.0 }, sizes.choice[form.choice], sizes.filters[form.filters], sizes.view, if form.dice { sizes.dice } else { 0.0 }]);
        let (mut x, tier) = if form.two { (rect.left(), 1) } else if aside.is_some() { (over - tools, 0) } else { (rect.left() + form.lead + GROUP, 0) };
        let field = |ui: &mut Ui, at: Rect, asked: &mut Asked<A>, search: Search<'_>| {
            let mut own = ui.new_child(UiBuilder::new().id(id.with("search_part")).max_rect(at).layout(Layout::left_to_right(Align::Center)));
            own.spacing_mut().interact_size.y = at.height();
            let response = super::search(&mut own, search.query, search.id, search.hint, at.width(), search.shortcuts);
            asked.went = went(ui, &response);
            // (The keys stay in it where the page sends them nowhere else: nothing was found.)
            if asked.went == Some(Went::Enter) { response.request_focus(); }
            if !response.has_focus() { response.hover_tip(search.about); }
        };
        let mut search = search;
        if (aside.is_none() || form.among) && let Some(search) = search.take() {
            field(ui, place(x, form.search, tier), &mut asked, search);
            x += form.search + GAP;
        }
        let mut next = |width: f32| { let at = place(x, width, tier); x += width + GAP; at };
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
        if let Some(list) = list { view_switch(ui, id, next(sizes.view), list); }
        if let Some(one) = dice.filter(|_| form.dice) { asked.dice = die(ui, id, next(sizes.dice), &one); }
        if let (Some(left), Some(search)) = (aside, search) { field(ui, place(left, form.search, 0), &mut asked, search); }
        if !form.two { main(ui, &mut asked); more(ui, &mut asked); }
        asked
    }
}

/// A count's least room, a rail's while it is being counted.
const COUNT_LEAST: f32 = 36.0;
/// Between a page's name and how many it lists, and between its name and its tabs.
const COUNT_GAP: f32 = 14.0;
const TITLE_GAP: f32 = 22.0;
/// Between the two halves of the view's switch.
const VIEW_GAP: f32 = 2.0;

/// What a control's bolted end takes at each side of its words, `tall`.
fn ends(tall: f32) -> f32 { metal::slab_inset(vec2(f32::INFINITY, tall)) + 5.0 }

/// How small a commander's name gets before the tabs go without it.
const NAME_LEAST: f32 = 0.6;

fn title_size(ui: &Ui) -> f32 { by(screen::weight(ui.ctx()), 28.0, 46.0).round() }

/// A page's name (translated), as it is lettered.
pub fn title_words(ui: &Ui, title: &str) -> Arc<Galley> {
    widgets::galley(ui, RichText::new(title).font(display(title_size(ui))))
}

fn count_words(ui: &Ui, count: &Count) -> Arc<Galley> {
    widgets::galley(ui, RichText::new(&count.shown).font(label(by(screen::weight(ui.ctx()), 12.5, 14.0))))
}

/// The page's name, lettered as TA's titles are, and how many it lists on its line.
fn name(ui: &Ui, id: Id, rect: Rect, title: &str, about: &str, count: Option<Count>) {
    let words = title_words(ui, t(title));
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
        let rail = Rect::from_min_size(pos2(area.right() + COUNT_GAP, rect.center().y - 1.0), vec2((rect.right() - area.right() - COUNT_GAP).max(COUNT_LEAST), 8.0));
        let shown = ui.interact(rail.expand2(vec2(2.0, 8.0)), id.with("count"), Sense::hover());
        shown.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &count.said));
        shown.hover_tip(count.said.as_str());
        ta_ui::progress::paint(ui, rail, None, true);
        return;
    }
    let words = count_words(ui, &count);
    let up = words.rows.first().map_or(words.size().y, |row| row.pos.y + baseline(row));
    let at = pos2(area.right() + COUNT_GAP, (line - up).round());
    let shown = ui.interact(Rect::from_min_size(at, words.size()).expand(2.0), id.with("count"), Sense::hover());
    shown.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &count.said));
    shown.hover_tip(count.said.as_str());
    metal::outlined(&painter, at, words, if count.some { CREAM_BRIGHT } else { STEEL });
}

/// How far down a row of text its letters stand.
fn baseline(row: &egui::epaint::text::PlacedRow) -> f32 {
    row.glyphs.first().map_or(row.size.y, |glyph| glyph.pos.y)
}

/// A tab's words in two parts: its name, and how many it lists after the dot between them (nothing, in a
/// language that says it otherwise: the name is then all of it).
fn parted(label: &str) -> (&str, &str, &str) {
    let number = label.char_indices().rev().take_while(|(_, c)| c.is_ascii_digit() || matches!(c, ' ' | '/')).last().map_or(label.len(), |(at, _)| at);
    let number = number + label[number..].chars().take_while(|c| *c == ' ').count();
    let name = label[..number].trim_end_matches(|c: char| c == '·' || c.is_whitespace());
    (name, &label[name.len()..number], &label[number..])
}

/// A tab's words, on a button `tall`: its name as every button's, its number smaller on the name's line.
fn tab_words(ui: &Ui, tab: &Tab, tall: f32, chosen: bool, hot: f32) -> Arc<Galley> {
    let (name, dot, number) = parted(&tab.label);
    let ink = if chosen { CREAM_BRIGHT } else { Slab::Plain.text(hot) };
    let mut job = egui::text::LayoutJob::default();
    let size = letters(tall);
    job.append(name, 0.0, egui::TextFormat::simple(strong(size), ink));
    // (The dot of its words, unseen: smaller, the number stands apart from the name by itself.)
    job.append(dot, 0.0, egui::TextFormat::simple(strong(size * 0.62), Color32::TRANSPARENT));
    job.append(number, 0.0, egui::TextFormat::simple(label(size * 0.86), if tab.some { LIVE_BRIGHT } else { ink.gamma_multiply(0.72) }));
    ui.painter().layout_job(job)
}

/// The lamp of what is wrong with a view, on its tab: how wide it stands after the words.
const WRONG: f32 = 13.0;

fn tab_width(ui: &Ui, tab: &Tab, tall: f32) -> f32 {
    (tab_words(ui, tab, tall, false, 0.0).size().x + 2.0 * ends(tall) + if tab.wrong.is_some() { WRONG } else { 0.0 }).ceil()
}

/// Whether `tabs` fit side by side in a head `room` wide with a button (`short`: in as few words as it has) and a menu
/// after them, the page's name left out.
pub fn tabs_fit(ui: &Ui, tabs: &[Tab], short: &str, room: f32) -> bool {
    let tall = control(screen::weight(ui.ctx()));
    let wide: f32 = tabs.iter().map(|tab| tab_width(ui, tab, tall) + GAP).sum();
    let button = ActionButton::secondary(short).height(tall).width_in(ui).ceil();
    wide - GAP + GROUP + button + GAP + tall + 4.0 <= room
}

/// The page's name, where there is the room (`less`: what the lead does without), then its views as buttons `tall`,
/// the one shown on lit glass; then the mark of what went wrong.
#[allow(clippy::too_many_arguments)]
fn views(ui: &Ui, id: Id, rect: Rect, tall: f32, title: &str, tabs: &[Tab], at: &mut usize, trouble: Option<Trouble<'_>>, less: usize) {
    let mut x = rect.left();
    let wide = tabs.iter().map(|tab| tab_width(ui, tab, tall) + GAP).sum::<f32>() - GAP + trouble.as_ref().map_or(0.0, |trouble| GAP + trouble_width(ui, trouble, less < 2));
    if less == 0 {
        let mut words = title_words(ui, title);
        let room = (rect.width() - wide - TITLE_GAP).max(1.0);
        if words.size().x > room + 1.0 {
            words = widgets::fitted_galley(ui, |size| RichText::new(title).font(display(size)), title_size(ui), room, NAME_LEAST * 0.98);
        }
        let across = words.size().x;
        let place = pos2(x + 1.0, (rect.center().y - words.size().y / 2.0).round());
        ui.interact(Rect::from_min_size(place, words.size()), id.with("title"), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, title));
        metal::embossed(ui.painter(), place, words, TEXT_BRIGHT);
        x += (across + TITLE_GAP).ceil();
    }
    // (At the end of their room, where that is wider than they are.)
    x = x.max((rect.right() - wide).floor());
    for (place, tab) in tabs.iter().enumerate() {
        let chosen = *at == place;
        let button = Rect::from_min_size(pos2(x, rect.center().y - tall / 2.0).round(), vec2(tab_width(ui, tab, tall), tall));
        let (response, hot) = slot(ui, id.with(("tab", place)), button, Slab::Plain, chosen);
        response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), chosen, &tab.label));
        let words = tab_words(ui, tab, tall, chosen, hot);
        let left = button.left() + ends(tall);
        let end = left + words.size().x;
        lettered_as_laid(ui, level_with(&words, left, button.center().y), words);
        if tab.wrong.is_some() {
            let mut works = Works::new(ui.ctx(), 1.0);
            works.one_lamp(Rect::from_center_size(pos2(end + WRONG - 3.0, button.center().y), vec2(5.0, 11.0)), 1.0, Lamp::Amber);
            ui.painter().add(works.done());
        }
        let response = match tab.wrong { Some(wrong) => response.hover_tip(wrong), None => response };
        if response.clicked() && !chosen {
            sound::play(ui.ctx(), UiSound::Tab);
            *at = place;
        }
        x = button.right() + GAP;
    }
    if let Some(trouble) = trouble {
        let whole = less < 2;
        let at = Rect::from_min_size(pos2(x, rect.center().y - tall / 2.0).round(), vec2(trouble_width(ui, &trouble, whole), tall));
        trouble_mark(ui, id, at, trouble, whole);
    }
}

/// Words in the colours they were laid out in.
fn lettered_as_laid(ui: &Ui, at: Pos2, words: Arc<Galley>) {
    // (Not the dot between a name and its number: it is there for the words alone.)
    ui.painter().galley(at, words, TEXT);
}

fn trouble_words(ui: &Ui, trouble: &Trouble<'_>, whole: bool) -> Arc<Galley> {
    if whole { return words(ui, trouble.label, 13.0); }
    words(ui, &trouble.count.to_string(), 13.0)
}

fn trouble_width(ui: &Ui, trouble: &Trouble<'_>, whole: bool) -> f32 { (trouble_words(ui, trouble, whole).size().x + 46.0).ceil() }

/// The mark of what went wrong: a warning's triangle in red, and how many.
fn trouble_mark(ui: &Ui, id: Id, rect: Rect, trouble: Trouble<'_>, whole: bool) {
    let open = *trouble.open;
    let (response, hot) = slot(ui, id.with("trouble"), rect, Slab::Field, false);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, trouble.label));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let colour = RED.lerp_to_gamma(TEXT_BRIGHT, 0.35 * hot.max(if open { 1.0 } else { 0.0 }));
    let c = pos2(rect.left() + 18.0, rect.center().y);
    let painter = ui.painter();
    painter.add(Shape::convex_polygon(vec![c + vec2(0.0, -6.5), c + vec2(7.0, 5.5), c + vec2(-7.0, 5.5)], colour, Stroke::NONE));
    painter.rect_filled(Rect::from_min_max(c + vec2(-0.9, -2.5), c + vec2(0.9, 1.8)), 0.0, BG_DEEP);
    painter.rect_filled(Rect::from_min_max(c + vec2(-0.9, 2.8), c + vec2(0.9, 4.4)), 0.0, BG_DEEP);
    let words = trouble_words(ui, &trouble, whole);
    lettered(ui, level_with(&words, rect.left() + 31.0, rect.center().y), words, colour);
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

/// The one button: in words, in fewer, or a plus alone. (On dark glass: a page's lit button is what its chosen
/// thing is for, a battle on a map, a skin put on, under its picture.)
fn button(ui: &mut Ui, id: Id, rect: Rect, main: &Main<'_>, form: usize) -> bool {
    let mut own = ui.new_child(UiBuilder::new().id(id.with("main_part")).max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    let plus_alone = form == 2 && main.adds;
    let label = match form { 0 => main.label, _ if plus_alone => "", _ if !main.short.is_empty() => main.short, _ => main.label };
    let response = own.add_enabled(main.why_not.is_none(), if main.on { ActionButton::primary(label) } else { ActionButton::secondary(label) }.size(rect.width(), rect.height()));
    if plus_alone {
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(t(main.label)));
        let colour = if main.why_not.is_none() { Slab::Plain.text(if response.hovered() { 1.0 } else { 0.0 }) } else { STEEL_DIM };
        plus(ui.painter(), rect.center() + vec2(0.0, if response.is_pointer_button_down_on() { 1.0 } else { 0.0 }), 1.0, colour);
    }
    if main.lit && main.why_not.is_none() {
        let mut works = Works::new(ui.ctx(), 1.0);
        works.one_lamp(Rect::from_center_size(pos2(rect.right() - ends(rect.height()) + 1.0, rect.center().y), vec2(5.0, 11.0)), 1.0, Lamp::Green);
        ui.painter().add(works.done());
    }
    // (Its words whole where it says fewer.)
    let tip = if form == 0 { main.tip.to_string() } else { format!("{}\n{}", t(main.label), main.tip) };
    response.hover_tip(tip).disabled_tip(main.why_not.unwrap_or_default()).clicked()
}

/// A control in the head: its response, and how lit it is (0 to 1); its glass is lit for as long as it is `held`, or
/// what it opens is open.
fn slot(ui: &Ui, id: Id, rect: Rect, kind: Slab, held: bool) -> (Response, f32) {
    let response = ui.interact(rect, id, Sense::click());
    widgets::reveal_focus(ui, &response);
    let hot = ui.ctx().animate_bool_with_time(id.with("hot"), response.hovered(), 0.1);
    let lit = widgets::press_light(ui, &response);
    // (One with no more than a mark or two on it, in a slim frame: bolted ends would stand on them.)
    let slab = if rect.width() < 64.0 { metal::slab_slim } else { metal::slab };
    ui.painter().add(slab(ui.ctx(), rect, if held { Slab::Main } else { kind }, hot.max(lit * 1.6), response.is_pointer_button_down_on()));
    widgets::focus_ring(ui, &response, rect);
    (response.on_hover_cursor(CursorIcon::PointingHand), hot.max(lit))
}

/// What is on a control: bright where it is held, brighter under the pointer.
fn ink(held: bool, hot: f32) -> Color32 { if held { CREAM_BRIGHT } else { Slab::Plain.text(hot) } }

/// The filters behind one button: a funnel, its word where there is room, and how many are set.
fn filters_button(ui: &Ui, id: Id, rect: Rect, filters: Filters<'_>, full: bool) {
    let open = *filters.open;
    let (response, hot) = slot(ui, id.with("filters"), rect, Slab::Plain, open);
    let set = filters.set.len();
    let label = if set == 0 { t("FILTERS").to_string() } else { format!("{} ({set})", t("FILTERS")) };
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, &label));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let painter = ui.painter();
    let middle = rect.center().y;
    let inset = if full { ends(rect.height()) } else { 10.0 };
    funnel(painter, pos2(rect.left() + inset + 6.0, middle), ink(open, hot));
    if full {
        let words = words(ui, t("FILTERS"), letters(rect.height()));
        lettered(ui, level_with(&words, rect.left() + inset + 18.0, middle), words, ink(open, hot));
    }
    let end = pos2(rect.right() - inset - 7.0, middle);
    if set > 0 {
        // (Their number, in green light: a list that leaves some out says so with its filters folded away.)
        let number = widgets::galley(ui, RichText::new(set.to_string()).font(strong(12.0)));
        let plate = Rect::from_center_size(end, vec2(17.0, 16.0)).round_ui();
        painter.rect_filled(plate, 0.0, LIVE_DEEP);
        painter.rect_stroke(plate, 0.0, Stroke::new(1.0, LIVE), StrokeKind::Inside);
        let at = level_with(&number, plate.center().x - number.size().x / 2.0, middle);
        painter.galley_with_override_text_color(at, number, LIVE_BRIGHT);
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

/// How large [`view`] is.
pub const VIEW: Vec2 = vec2(74.0, widgets::CONTROL_HEIGHT);

/// Cards or a list, among what a page's drawer holds.
pub fn view(ui: &mut Ui, id: Id, list: &mut bool) {
    let (rect, _) = ui.allocate_exact_size(VIEW, Sense::hover());
    view_switch(ui, id, rect, list);
}

/// Cards or a list: two buttons side by side, the one of what is shown on lit glass.
fn view_switch(ui: &Ui, id: Id, rect: Rect, list: &mut bool) {
    let across = (rect.width() - VIEW_GAP) / 2.0;
    for (at, name) in [t("CARDS"), t("LIST")].into_iter().enumerate() {
        let chosen = *list == (at == 1);
        let half = Rect::from_min_size(pos2(rect.left() + at as f32 * (across + VIEW_GAP), rect.top()), vec2(across, rect.height()));
        let (response, hot) = slot(ui, id.with(("view", at)), half, Slab::Plain, chosen);
        response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, chosen, name));
        let colour = if chosen { CREAM_BRIGHT } else { CREAM_DIM.lerp_to_gamma(TEXT_BRIGHT, hot) };
        if at == 0 { cards(ui.painter(), half.center(), colour) } else { lines(ui.painter(), half.center(), colour) }
        if response.clicked() && !chosen {
            *list = at == 1;
            sound::play(ui.ctx(), UiSound::Toggle);
        }
        response.hover_tip(name);
    }
}

/// A die: thrown, it turns over once and shows another face. True when it is.
fn die(ui: &Ui, id: Id, rect: Rect, one: &Die) -> bool {
    let (response, hot) = slot(ui, id.with("die"), rect, Slab::Plain, false);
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

/// The button of three dots `id` in `rect`, `name` to a screen reader, lit while what it opens is
/// `open`: when it is pressed, the widget the keys are to come back to, where it was pressed with them.
fn dots(ui: &Ui, id: Id, rect: Rect, open: bool, name: &str, tip: &str) -> Option<Option<Id>> {
    let (response, hot) = slot(ui, id, rect, Slab::Plain, open);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let c = rect.center();
    for along in [-6.0, 0.0, 6.0] {
        let dot = Rect::from_center_size(c + vec2(along, 0.0), vec2(3.5, 3.5));
        ui.painter().rect_filled(dot.translate(vec2(1.0, 1.0)), 0.0, Color32::from_black_alpha(190));
        ui.painter().rect_filled(dot, 0.0, ink(open, hot));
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

/// The head's filters, under it while they are `open`, on the wall in line with it. They slide out from under the
/// head, the page moving down with them.
pub fn drawer(ui: &mut Ui, id: Id, open: bool, add: impl FnOnce(&mut Ui)) {
    // (The ends' bolts stand out a little; a focus ring too.)
    const OVER: f32 = 8.0;
    const FOOT: f32 = 2.0;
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
    let strip = Rect::from_min_size(pos2(top.x, top.y + OVER - (tall - out)), vec2(width, tall));
    let clip = Rect::from_min_max(top - vec2(6.0, -2.0), pos2(top.x + width + 6.0, top.y + OVER + out + 4.0));
    let mut own = ui.new_child(UiBuilder::new().id(id.with("drawer_part")).max_rect(strip).layout(Layout::top_down(Align::Min)));
    own.set_clip_rect(ui.clip_rect().intersect(clip));
    own.multiply_opacity(shown);
    add(&mut own);
    let measured = (own.min_rect().height() + FOOT).round();
    if (measured - tall).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(tall_id, measured));
        ctx.request_repaint();
    }
    ui.allocate_rect(Rect::from_min_size(top, vec2(width, OVER * shown + out)), Sense::hover());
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

/// A small arrow down, turned up by `up`.
fn arrow(painter: &Painter, c: Pos2, up: f32, colour: Color32) {
    let y = 2.0 * (1.0 - 2.0 * up);
    painter.add(Shape::line(vec![c + vec2(-4.0, -y), c + vec2(0.0, y), c + vec2(4.0, -y)], Stroke::new(1.6, colour)));
}

fn cards(painter: &Painter, c: Pos2, colour: Color32) {
    for (x, y) in [(-5.5, -5.5), (1.0, -5.5), (-5.5, 1.0), (1.0, 1.0)] {
        painter.rect_filled(Rect::from_min_size(c + vec2(x, y), vec2(4.5, 4.5)), 0.0, colour);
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

    /// The pages' heads as they measure in English, then as in a language of long words: the libraries', and that of the
    /// settings, whose search goes with what is over them.
    fn heads() -> Vec<(&'static str, Sizes)> {
        let maps = Sizes { lead: [135.0; 3], search: true, among: false, choice: [330.0, 150.0], filters: [118.0, 52.0], view: 0.0, dice: 34.0, main: [135.0, 90.0, 34.0], more: 34.0 };
        let mods = Sizes { lead: [420.0, 310.0, 310.0], search: true, among: false, choice: [0.0; 2], filters: [118.0, 52.0], view: 0.0, dice: 0.0, main: [175.0, 90.0, 34.0], more: 34.0 };
        let skins = Sizes { lead: [140.0; 3], search: true, among: false, choice: [290.0, 110.0], filters: [0.0; 2], view: 74.0, dice: 34.0, main: [100.0, 100.0, 34.0], more: 34.0 };
        let settings = Sizes { lead: [170.0; 3], search: true, among: true, choice: [0.0; 2], filters: [0.0; 2], view: 0.0, dice: 0.0, main: [195.0, 110.0, 110.0], more: 34.0 };
        let long = |sizes: Sizes| Sizes { lead: sizes.lead.map(|w| w * 1.2), choice: sizes.choice.map(|w| w * 1.4), filters: [sizes.filters[0] * 1.2, sizes.filters[1]],
            main: [sizes.main[0] * 1.4, sizes.main[1] * 1.4, sizes.main[2]], ..sizes };
        // (What went wrong after the tabs, in words or as how many.)
        let troubled = Sizes { lead: [560.0, 450.0, 380.0], ..mods };
        vec![("maps", maps), ("mods", mods), ("mods, one unread", troubled), ("skins", skins), ("the settings", settings), ("maps, long", long(maps)), ("mods, long", long(mods)), ("skins, long", long(skins)),
            ("the settings, long", long(settings)), ("the load order", Sizes { search: false, filters: [0.0; 2], view: 0.0, ..troubled })]
    }

    /// How wide a form's rows are.
    fn widths(sizes: &Sizes, form: &Form) -> (f32, f32) {
        let tools = if sizes.search { row(&[form.search, sizes.choice[form.choice], sizes.filters[form.filters], sizes.view, if form.dice { sizes.dice } else { 0.0 }]) } else { 0.0 };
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
                let form = plan(&sizes, room, None);
                let (first, second) = widths(&sizes, &form);
                assert!(first <= room + 0.01 && second <= room + 0.01, "{name} in {room}: {form:?} is {first} and {second} wide");
                assert!(!sizes.search || form.search >= 100.0, "{name} in {room}: {form:?}");
                if let Some(last) = last { assert!(last.two || !form.two, "{name}: one row in {}, two in {room}", room - 1.0); }
                last = Some(form);
            }
            let widest = plan(&sizes, 2000.0, None);
            assert!(!widest.two && widest.less == 0 && widest.main == 0 && widest.filters == 0 && widest.dice, "{name}: whole in a wide page, {widest:?}");
        }
    }

    /// Beside a chosen one's screen a head stands over both, whatever their widths: the search and what follows it no
    /// wider than that, the rest no wider than the library's (the settings' search among it); nothing of it is lost for
    /// that but words.
    #[test]
    fn a_head_stands_over_both_screens() {
        for (name, sizes) in heads().into_iter().filter(|(_, sizes)| sizes.search) {
            let mut beside = 0;
            for room in (760..1600).map(|room| room as f32) {
                let right = super::super::details_width(room);
                let left = room - right - 30.0;
                let form = plan(&sizes, room, Some((left, right)));
                if !form.beside { continue; }
                beside += 1;
                assert_eq!(form.among, sizes.among, "{name} in {room}: {form:?}");
                let (over, aside) = if form.among { (form.search, 0.0) } else { (0.0, form.search) };
                let tools = row(&[over, sizes.choice[form.choice], sizes.filters[form.filters], sizes.view, if form.dice { sizes.dice } else { 0.0 }]);
                assert!(!form.two && form.lead + GROUP + tools <= left + 0.01, "{name} in {room}: {form:?}");
                assert!(row(&[aside, sizes.main[form.main], sizes.more]) <= right + 0.01 && form.search >= SEARCH_LEAST - 0.01, "{name} in {room}: {form:?}");
            }
            assert!(beside > 300, "{name}: over both in {beside} widths of 840");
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

    /// In the default window every head is one row, and in the smallest at most two.
    #[test]
    fn a_head_is_one_row_in_the_default_window() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0));
        let page = crate::app::FramePlan::new(window, false).page.width() - 2.0 * crate::app::page_margin(false);
        assert!((780.0..840.0).contains(&page), "{page}");
        for (name, sizes) in heads() {
            let form = plan(&sizes, page, None);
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
