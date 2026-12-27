//! A gamepad on the interface, the game's menus and the launcher's pages alike: the d-pad moves
//! the keyboard focus, A works what has it, B (and Start) go back, as their keys do
//! ([`nav_events`]), and so does the left stick, either again and again while it is held
//! ([`Held`]); and the control the pad moved to is scrolled into view ([`FocusFollow`]), which
//! egui leaves to whoever moved the focus. The focus stays with the
//! player, whichever of the two moves it: out of a dialog or a drop-down it comes back to what
//! opened it, a page come back to has it where it was left ([`keep_focus`]), and with a pad in hand
//! a page opens with it on its main button ([`main_control`]).

use egui::{Event, Id, Key, LayerId, Modifiers, Order};

/// The pad's buttons as the interface takes them, as keys: the d-pad moves the keyboard focus,
/// A works what has it, B (and on the menus Start) goes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Activate,
    /// B.
    Back,
    /// Start (in a battle, its own Escape: the game menu).
    Menu,
}

impl Nav {
    /// Whether it moves the focus.
    pub fn moves(self) -> bool {
        matches!(self, Nav::Up | Nav::Down | Nav::Left | Nav::Right)
    }
}

/// The pad's moves on the interface as egui's keys: the d-pad's arrows move the keyboard focus
/// (Tab the first time, nothing having it: to the first control that takes it), A is Enter on
/// what has it (nothing having it, A is the pointer's click alone), B and Start are Escape.
/// `typing`: a text field has the focus, which keeps the arrows for its cursor: the d-pad leaves
/// it with Tab (down and right) and Shift+Tab (up and left), the next control and the one before.
pub fn nav_events(nav: &[Nav], focused: bool, typing: bool) -> Vec<Event> {
    let mut focused = focused;
    let mut typing = typing && focused;
    let mut out = Vec::new();
    for &n in nav {
        let (key, modifiers) = match n {
            Nav::Up | Nav::Down | Nav::Left | Nav::Right if !focused => {
                focused = true;
                (Key::Tab, Modifiers::NONE)
            }
            Nav::Down | Nav::Right if typing => (Key::Tab, Modifiers::NONE),
            Nav::Up | Nav::Left if typing => (Key::Tab, Modifiers::SHIFT),
            Nav::Up => (Key::ArrowUp, Modifiers::NONE),
            Nav::Down => (Key::ArrowDown, Modifiers::NONE),
            Nav::Left => (Key::ArrowLeft, Modifiers::NONE),
            Nav::Right => (Key::ArrowRight, Modifiers::NONE),
            Nav::Activate if focused => (Key::Enter, Modifiers::NONE),
            Nav::Activate => continue,
            Nav::Back | Nav::Menu => (Key::Escape, Modifiers::NONE),
        };
        // (Off the text field, the next moves are arrows again.)
        typing &= !n.moves();
        out.extend(tap(key, modifiers));
    }
    out
}

/// A held direction's first repeat, and those after it (seconds).
const REPEATS: (f32, f32) = (0.42, 0.11);
/// How far the left stick goes before it is a direction, and how far back before it is not.
const STICK: (f32, f32) = (0.55, 0.35);

/// The direction held on the pad, for the interface: pushed that way the left stick is as good as the
/// d-pad, and either held goes on, so that a list of two hundred maps is run down, not pressed
/// through. (The game's; the launcher's `pad.rs` has its own, which does the same.)
#[derive(Debug, Default)]
pub struct Held {
    stick: Option<Nav>,
    /// The way held, and how long until it moves the focus again.
    next: Option<(Nav, f32)>,
}

impl Held {
    /// The move besides the d-pad's own presses, `dt` seconds after the last frame: the d-pad is held
    /// the way `dpad`, the stick stands at `stick` (x right, y down, at most 1 long). Where the
    /// interface has not got the pad (`on`) there is none, nor of what is still held once it has: the
    /// stick panned the camera as PAUSED opened.
    pub fn moves(&mut self, on: bool, dpad: Option<Nav>, stick: egui::Vec2, dt: f32) -> Option<Nav> {
        let reach = stick.x.abs().max(stick.y.abs());
        let pushed = match stick {
            egui::Vec2 { x, y } if x.abs() > y.abs() => if x > 0.0 { Nav::Right } else { Nav::Left },
            egui::Vec2 { y, .. } => if y > 0.0 { Nav::Down } else { Nav::Up },
        };
        self.stick = if reach >= STICK.0 { Some(pushed) } else { self.stick.filter(|_| reach >= STICK.1) };
        let Some(way) = dpad.or(self.stick) else {
            self.next = None;
            return None;
        };
        let left = match self.next {
            _ if !on => f32::INFINITY,
            Some((held, left)) if held == way => left - dt,
            // (A press of the d-pad has moved already.)
            _ if dpad.is_some() => REPEATS.0,
            _ => {
                self.next = Some((way, REPEATS.0));
                return Some(way);
            }
        };
        self.next = Some((way, if left <= 0.0 { REPEATS.1 } else { left }));
        (left <= 0.0).then_some(way)
    }
}

/// A key struck and let go.
pub fn tap(key: Key, modifiers: Modifiers) -> [Event; 2] {
    [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers })
}

fn in_use_id() -> Id {
    Id::new("ta_ui::pad::in_use")
}

/// Whether a gamepad is what the player has in hand (each frame, by whoever reads it), for the
/// pages to know.
pub fn set_in_use(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(in_use_id(), on));
}

/// A gamepad is what the player has in hand ([`set_in_use`]).
pub fn in_use(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(in_use_id())).unwrap_or(false)
}

/// A page or a dialog on the screen ([`page_on`]): its layer, which of the lists that take turns there
/// it is ([`list_on`]), the pass it opened in and the one it was last laid out in; and the pages it
/// came in the place of, one after the other, there again when it goes (PAUSED, under STATISTICS).
#[derive(Clone, Debug)]
struct Page {
    layer: LayerId,
    list: Option<Id>,
    since: u64,
    last: u64,
    before: Vec<LayerId>,
}

/// How many passes a page is opening for: the first ones find its size, and what is under it may have
/// the focus still.
const OPENING: u64 = 6;

/// A page or a dialog is on `layer`: said each pass before what is on it is laid out
/// (`panel::page` and the dialogs do), for its [`main_control`].
pub fn page_on(ctx: &egui::Context, layer: LayerId) {
    laid_out(ctx, layer, None);
}

/// [`page_on`], for a page whose place several lists take in turn (the title's menus), `list` the one it
/// shows: each opens as a page of its own does. (Its [`main_control`] is asked for once all that is on
/// it is laid out, and its controls have ids of their own list's.)
pub fn list_on(ctx: &egui::Context, layer: LayerId, list: Id) {
    laid_out(ctx, layer, Some(list));
}

fn laid_out(ctx: &egui::Context, layer: LayerId, list: Option<Id>) {
    let pass = ctx.cumulative_pass_nr();
    let opens = Page { layer, list, since: pass, last: pass, before: Vec::new() };
    ctx.with_plugin(|kept: &mut KeepFocus| match kept.pages.iter_mut().find(|page| page.layer == layer) {
        Some(page) if page.last + 1 >= pass && page.list == list => page.last = pass,
        Some(page) => *page = opens,
        None => kept.pages.push(opens),
    });
}

/// The pages of `pages` still on the screen in the pass `pass`. One gone as another opened is that
/// one's to come back to, unless it was itself gone back from.
fn on_screen(pages: Vec<Page>, pass: u64) -> Vec<Page> {
    let (mut up, gone): (Vec<Page>, Vec<Page>) = pages.into_iter().partition(|page| page.last + 1 >= pass);
    for page in gone {
        if let Some(next) = up.iter_mut().filter(|next| next.since > page.since).max_by_key(|next| next.since) {
            let back = page.before.iter().position(|&layer| layer == next.layer);
            next.before = page.before;
            match back {
                Some(at) => next.before.truncate(at),
                None => next.before.push(page.layer),
            }
        }
    }
    up
}

/// With a gamepad in hand, a page or a dialog ([`page_on`]) opens with the keyboard's focus on `main`,
/// what it is for: the player sees where they are, and A does it at once (B leaves the page), with no
/// trip there by the d-pad, which begins at the page's way out. Called each pass it is laid out (a hero
/// button and a primary one do it themselves); the first on the page has it, and from then on the focus
/// is the player's. A page come back to has it where they left it, and one with no main control opens
/// on its first. (Where [`keep_focus`] is on.)
pub fn main_control(main: &egui::Response) {
    let ctx = &main.ctx;
    if !in_use(ctx) || !main.enabled() || !main.sense.is_focusable() || ctx.memory(|m| m.focused().is_some()) {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    let opening = ctx.with_plugin(|kept: &mut KeepFocus| {
        let Some(page) = kept.pages.iter().find(|page| page.layer == main.layer_id && page.last == pass && pass < page.since + OPENING) else { return false };
        // (Of lists that take turns, only the one that has the control come back to.)
        let come_back_to = kept.way.iter().any(|&(id, layer)| layer == main.layer_id && (page.list.is_none() || ctx.viewport(|v| v.this_pass.widgets.get(id).is_some())));
        // (Opened with a click of the pad's pointer, the page's A goes on clicking there.)
        kept.opened |= !come_back_to && kept.pointed.is_none_or(|at| page.since > at + OPENING);
        !come_back_to
    });
    if opening == Some(true) {
        main.request_focus();
    }
}

/// Whether a page or a dialog has opened with the focus on its [`main_control`] since this was last
/// asked: the pad's A is that control's then, as it is once the d-pad has moved the focus, and no
/// click where its pointer happens to rest.
pub fn opened_on_main(ctx: &egui::Context) -> bool {
    ctx.with_plugin(|kept: &mut KeepFocus| std::mem::take(&mut kept.opened)).unwrap_or(false)
}

/// `gone`, just pressed, gives way to another control in its `place`: a button to the question it asks,
/// the answer to that button again. Where it had the keyboard's focus, the one that comes has it
/// ([`takes_over`]): egui let go of it with the control, and the way began again at the top of the page.
pub fn gives_way(gone: &egui::Response, place: Id) {
    if gone.has_focus() {
        let pass = gone.ctx.cumulative_pass_nr();
        gone.ctx.data_mut(|d| d.insert_temp(place.with("ta_ui::pad::gives_way"), pass));
    }
}

/// The focus to `comes`, where what had it in the pass before gave way to it ([`gives_way`]).
pub fn takes_over(comes: &egui::Response, place: Id) {
    let (key, pass) = (place.with("ta_ui::pad::gives_way"), comes.ctx.cumulative_pass_nr());
    let given = comes.ctx.data(|d| d.get_temp::<u64>(key)).filter(|&then| then < pass);
    if let Some(then) = given {
        comes.ctx.data_mut(|d| d.remove::<u64>(key));
        if then + 1 == pass {
            comes.request_focus();
        }
    }
}

/// The focus back to the control `id` as the pass after this one ends, where the keys had it: by then
/// egui is done with the key pressed now (one caught for an action may be an arrow or Tab, which move
/// it). For a host that keeps the focus ([`keep_focus`]); a click of the mouse meanwhile calls it off.
pub(crate) fn comes_back(ctx: &egui::Context, id: Id) {
    ctx.with_plugin(|kept: &mut KeepFocus| kept.back = Some((id, false)));
}

/// Enter in a `field` takes what was typed and lets go of it, and egui of the player's place on the page
/// with it: the field has the focus back ([`comes_back`]; a number's box then shows it as it was taken,
/// marked whole to type over). Not one clicked into: a player who points is done with it.
pub(crate) fn stays_in(field: &egui::Response) {
    if !field.lost_focus() || !field.ctx.input(|i| i.key_pressed(Key::Enter)) {
        return;
    }
    let clicked = field.ctx.with_plugin(|kept: &mut KeepFocus| kept.clicked == Some(field.id));
    if clicked == Some(false) {
        comes_back(&field.ctx, field.id);
    }
}

/// Whether an arrow key has just brought the focus to `control`: egui, which moves it as a pass ends, does
/// not call it gained in the next, and left what lay out of sight there. (Not where whoever moved it scrolls
/// there: [`FocusFollow`], to the middle.)
pub(crate) fn arrived(control: &egui::Response) -> bool {
    control.has_focus() && control.ctx.with_plugin(|kept: &mut KeepFocus| kept.arrived == Some(control.id)) == Some(true)
}

/// The scroll area whose stop on the keys' way is `whole` shows a list, some of its `controls` in sight
/// (said each pass, `scroll.rs`): an arrow key goes to one of them, not to the list as a whole, and from one
/// of them up or down the list to its end before out of it.
pub(crate) fn list_of(ctx: &egui::Context, whole: Id, controls: &[(Id, egui::Rect)]) {
    let focused = ctx.memory(|m| m.focused());
    let holds = controls.iter().any(|(id, _)| Some(*id) == focused);
    ctx.with_plugin(|kept: &mut KeepFocus| {
        kept.lists.push(whole);
        // (Of lists in lists the innermost, which is laid out first.)
        if holds && kept.round.is_empty() {
            kept.round = controls.to_vec();
        }
    });
}

/// The list being laid out has a row to a setting, one under the other, its controls at the rows' ends (said each
/// pass): up and down go from row to row, not past one whose control lies to the side of the way to a wider one
/// beyond it.
pub(crate) fn by_rows(ctx: &egui::Context) {
    ctx.with_plugin(|kept: &mut KeepFocus| kept.by_rows = true);
}

/// A control that had the keyboard's focus, and the layer it is on.
type Stop = (Id, LayerId);

/// Keeps the keyboard's focus with the player ([`keep_focus`]).
#[derive(Debug, Default)]
struct KeepFocus {
    /// The way the focus came: on each page, dialog and list it went through the control it was on
    /// last (what opened the next), the one that has it now, or had it last, at the end.
    way: Vec<Stop>,
    /// It was taken away with that control, or by a dialog over it: not let go of by the player.
    lost: bool,
    /// The list of a drop-down that was open in the pass before; the one the keys opened, and whether
    /// one of its choices has been given the focus (the passes waited for them so far).
    list_shown: Option<LayerId>,
    list: Option<LayerId>,
    in_list: bool,
    waited: u8,
    /// Whether the names and states of the controls are only made for finding the list's choice.
    looking: bool,
    /// The way an arrow key turned in the pass before, the lists that pass laid out ([`list_of`]), and the
    /// controls of the one that had the focus in it.
    turned: Option<egui::Vec2>,
    lists: Vec<Id>,
    round: Vec<(Id, egui::Rect)>,
    /// That list goes by its rows ([`by_rows`]).
    by_rows: bool,
    /// A control to scroll into view; the one an arrow key moved the focus to ([`arrived`]).
    reveal: Option<Id>,
    arrived: Option<Id>,
    /// The control the focus comes back to, and whether the pass that asked for it is over
    /// ([`comes_back`]); the one a click of the mouse gave the focus to, while it has it.
    back: Option<(Id, bool)>,
    clicked: Option<Id>,
    /// The pages and dialogs on the screen; the pass a pointer's button was last pressed or let go of
    /// in; one of them has opened on its main control ([`opened_on_main`]).
    pages: Vec<Page>,
    pointed: Option<u64>,
    opened: bool,
}

/// From now on, in this `ctx` (the game's: `theme::install_compact` does it; the launcher's: its own
/// `theme::install`), the focus stays with a player who works the interface with the keys or a pad,
/// where egui lets go of it:
///
/// - out of a dialog or a drop-down it comes back to the control that opened it, and on a page come
///   back to it is where it was as the page was left (else every choice made began the way again at
///   the top of the page);
/// - a drop-down opened with a key has the keys: they start on its choice, stay in its list, and
///   Enter chooses and closes it (egui leaves it open until Escape, its arrow keys going off to what
///   lies under it);
/// - under a dialog too, an arrow key finds nothing;
/// - up and down go to what there is higher or lower on the page however far to the side of the way
///   it lies, where nothing is nearer to it (egui finds nothing more than 45 degrees off it: from a
///   result's tabs there was no way down to its buttons).
///
/// A click of the mouse forgets it all: what the keys had is nothing to a player who points.
pub fn keep_focus(ctx: &egui::Context) {
    ctx.add_plugin(KeepFocus::default());
}

impl egui::Plugin for KeepFocus {
    fn debug_name(&self) -> &'static str {
        "ta-keep-focus"
    }

    fn input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.events.extend(self.reveal.take().map(scroll_into_view));
    }

    /// The arrow key of the pass before moved the focus as that ended: to the nearest control that way,
    /// be it under a dialog, or a list as a whole. Then to the nearest of those the keys can have, one of
    /// that list's, or nowhere. Or it found none: then to one further up or down there is no straight way
    /// to.
    fn on_begin_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        self.arrived = None;
        let (lists, round, by_rows) = (std::mem::take(&mut self.lists), std::mem::take(&mut self.round), std::mem::take(&mut self.by_rows));
        let (Some(way), Some(&(was, _))) = (self.turned.take(), self.way.last()) else { return };
        let Some(id) = ctx.memory(|m| m.focused()) else { return };
        // (Along a slider and in words typed the arrows are theirs.)
        if id == was && (way.y == 0.0 || ctx.text_edit_focused()) {
            return;
        }
        let from = round.iter().find(|(its, _)| *its == was).filter(|_| by_rows && way.y != 0.0);
        // (A field takes the arrows for itself: a number typed beside its slider would keep them.)
        let field = |id: Id| ctx.viewport(|v| v.prev_pass.widgets.get(id).is_some_and(|w| w.sense.senses_click() && w.sense.senses_drag()));
        if let Some(next) = from.and_then(|&(_, from)| next_row(from, &round, way, field)) {
            if next == id {
                self.arrived = Some(id);
            } else {
                self.reveal = Some(next);
                ctx.memory_mut(|m| m.request_focus(next));
            }
            return;
        }
        // (Up a list row by row: what stands over it lies nearer to the first row in sight than the one gone
        // by behind that.)
        let left = way.y != 0.0 && (id == was || !round.iter().any(|(its, _)| *its == id));
        if let Some(&(_, from)) = round.iter().find(|(its, _)| *its == was).filter(|_| left) {
            let others = || round.iter().filter(|(its, _)| *its != was).copied();
            if let Some(next) = nearest(from, others(), way).or_else(|| beyond(from, others(), way)) {
                self.reveal = Some(next);
                ctx.memory_mut(|m| m.request_focus(next));
                return;
            }
        }
        let controls: Vec<egui::WidgetRect> = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, of)| of.iter().copied()).filter(|w| w.enabled && w.sense.is_focusable()).collect());
        let within = |w: &&egui::WidgetRect| ctx.memory(|m| m.allows_interaction(w.layer_id));
        if id != was && !lists.contains(&id) && controls.iter().filter(within).any(|w| w.id == id) {
            self.arrived = (!ctx.input(|i| i.has_accesskit_action_request(id, egui::accesskit::Action::ScrollIntoView))).then_some(id);
            return;
        }
        // (Each where egui looked for it: the launcher's header keeps out of the way of left and right.)
        let place = |w: &egui::WidgetRect| ctx.viewport(|v| v.prev_pass.used_ids.get(&w.id).copied()).unwrap_or(w.rect);
        if let Some(from) = controls.iter().filter(within).find(|w| w.id == was).map(place) {
            let others = || controls.iter().filter(within).filter(|w| w.id != was).map(|w| (w.id, place(w)));
            let rows = others().filter(|(id, _)| !lists.contains(id));
            let next = nearest(from, rows, way).or_else(|| nearest(from, others(), way)).or_else(|| beyond(from, others(), way)).unwrap_or(was);
            if next != id {
                self.reveal = Some(next);
                ctx.memory_mut(|m| m.request_focus(next));
            }
        }
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let (pointed, chose) = ctx.input(|i| (i.pointer.any_pressed() || i.pointer.any_released(), i.key_pressed(Key::Enter) || i.key_pressed(Key::Space)));
        self.turned = ctx.input(|i| {
            let arrows = [(Key::ArrowUp, egui::Vec2::UP), (Key::ArrowDown, egui::Vec2::DOWN), (Key::ArrowLeft, egui::Vec2::LEFT), (Key::ArrowRight, egui::Vec2::RIGHT)];
            arrows.into_iter().find(|&(key, _)| i.key_pressed(key)).map(|(_, way)| way)
        });
        // The list open (egui has one at a time).
        let layers: Vec<LayerId> = ctx.viewport(|v| v.this_pass.widgets.layers().filter(|(layer, of)| layer.order == Order::Foreground && !of.is_empty()).map(|(layer, _)| *layer).collect());
        let list = layers.into_iter().find(|layer| egui::Popup::is_id_open(ctx, layer.id));
        let opened = list.filter(|_| list != self.list_shown);
        self.list_shown = list;
        let pass = ctx.cumulative_pass_nr();
        self.pages = on_screen(std::mem::take(&mut self.pages), pass);
        if pointed {
            self.stop_looking(ctx);
            let clicked = ctx.memory(|m| m.focused());
            *self = KeepFocus { list_shown: list, pages: std::mem::take(&mut self.pages), pointed: Some(pass), clicked, ..KeepFocus::default() };
            return;
        }
        let layer_of = |id: Id| ctx.viewport(|v| v.this_pass.widgets.get(id).filter(|w| w.enabled && w.sense.is_focusable()).map(|w| w.layer_id));
        if let Some((id, due)) = self.back.take() {
            if !due {
                self.back = Some((id, true));
                ctx.request_repaint();
            } else if layer_of(id).is_some() {
                self.give(ctx, id);
            }
        }
        let focused = ctx.memory(|m| m.focused());
        self.clicked = self.clicked.filter(|_| focused == self.clicked);
        if opened.is_some() && focused.is_some() && focused == self.way.last().map(|stop| stop.0) {
            (self.list, self.in_list, self.waited) = (opened, false, 0);
        }
        if let Some(open) = self.list {
            let opener = self.way.iter().rev().find(|(_, layer)| *layer != open).copied();
            // (A choice made: egui's own drop-down closes for a click of the mouse alone.)
            let inside = focused.and_then(layer_of) == Some(open);
            let done = inside && chose && !ctx.text_edit_focused() && opener.is_some_and(|(id, _)| egui::ComboBox::is_open(ctx, id));
            if done {
                egui::Popup::close_all(ctx);
                self.list_shown = None;
            }
            if done || list != Some(open) {
                self.list = None;
                self.stop_looking(ctx);
                self.way.retain(|(_, layer)| *layer != open);
                if let Some((id, _)) = opener.filter(|&(id, _)| layer_of(id).is_some()) {
                    self.lost = false;
                    self.give(ctx, id);
                }
                return;
            }
            // (What lies under it is out of the keys' reach from the next pass on.)
            ctx.memory_mut(|m| m.set_modal_layer(open));
            if !self.in_list {
                self.enter_list(ctx, open);
                return;
            }
            // (Tab goes on from its last choice to the list as a whole, and from that to its first.)
            if focused == Some(whole_list(open)) {
                let choices = choices(ctx, open);
                let on = if ctx.input(|i| i.modifiers.shift) { choices.last() } else { choices.first() };
                if let Some(&id) = on {
                    self.reveal = Some(id);
                    self.give(ctx, id);
                }
                return;
            }
        }
        match focused {
            Some(id) => {
                let Some(layer) = layer_of(id) else { return };
                self.lost = false;
                if self.list == Some(layer) && self.way.last() != Some(&(id, layer)) {
                    self.reveal = Some(id);
                }
                match self.way.iter().position(|stop| stop.0 == id) {
                    Some(at) => self.way.truncate(at + 1),
                    None => {
                        // On within a page, or on to the next.
                        if self.way.last().is_some_and(|&(was, its)| its == layer && layer_of(was).is_some()) {
                            self.way.pop();
                        }
                        self.way.push((id, layer));
                        if self.way.len() > LONGEST_WAY {
                            self.way.remove(0);
                        }
                    }
                }
            }
            None => {
                let open = |layer: LayerId| ctx.memory(|m| m.allows_interaction(layer));
                // (A page that has opened for a pad, with nothing on it that it is for: on its first
                // control, where the d-pad's first press would go. The focus shows, and what opened the
                // page has it again after.)
                let new = self.pages.iter().rev().find(|page| page.last == pass && open(page.layer)).filter(|page| pass == page.since + OPENING);
                if let Some(page) = new.filter(|page| in_use(ctx) && self.pointed.is_none_or(|at| page.since > at + OPENING) && !self.way.iter().any(|stop| stop.1 == page.layer))
                    && let Some(&first) = choices(ctx, page.layer).first()
                {
                    self.opened = true;
                    self.give(ctx, first);
                    return;
                }
                let Some(&(was, its)) = self.way.last() else { return };
                self.lost |= layer_of(was).is_none() || !open(its);
                if !self.lost {
                    return;
                }
                // (A dialog or a list that has closed is not come back to, but for one whose place
                // another page has taken.)
                let comes_back = |layer: &LayerId| self.pages.iter().any(|page| page.layer == *layer || page.before.contains(layer));
                self.way.retain(|(_, layer)| layer.order <= Order::Middle || comes_back(layer) || ctx.viewport(|v| v.this_pass.widgets.get_layer(*layer).next().is_some()));
                let Some(at) = self.way.iter().rposition(|stop| layer_of(stop.0).is_some()) else { return };
                let (id, layer) = self.way[at];
                if open(layer) {
                    self.way.truncate(at + 1);
                    self.lost = false;
                    self.give(ctx, id);
                }
            }
        }
    }
}

/// The most stops kept on the way ([`KeepFocus`]).
const LONGEST_WAY: usize = 24;

/// The list of a drop-down as a whole: egui makes each area a control of its own, to click to the
/// front (its `Area`), and it is there a pass before what is in it.
fn whole_list(list: LayerId) -> Id {
    list.id.with("move")
}

/// What there is to choose from in the drop-down's `list`, or on a page: its controls, in their order.
fn choices(ctx: &egui::Context, list: LayerId) -> Vec<Id> {
    ctx.viewport(|v| v.this_pass.widgets.get_layer(list).filter(|w| w.enabled && w.sense.is_focusable() && w.id != whole_list(list)).map(|w| w.id).collect())
}

impl KeepFocus {
    fn give(&mut self, ctx: &egui::Context, id: Id) {
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.request_repaint();
    }

    /// The keys into the list `open`: on the choice that is made in it, or else its first. (Which one
    /// that is, is told to screen readers alone: it takes a pass with their word for it.)
    fn enter_list(&mut self, ctx: &egui::Context, open: LayerId) {
        let choices = choices(ctx, open);
        let chosen: Vec<Option<bool>> = choices.iter().map(|&id| ctx.accesskit_node_builder(id, |node| node.toggled() == Some(egui::accesskit::Toggled::True))).collect();
        self.waited += 1;
        ctx.request_repaint();
        if (choices.is_empty() || chosen.contains(&None)) && self.waited < 5 {
            if !self.looking && ctx.accesskit_node_builder(open.id, |_| ()).is_none() {
                self.looking = true;
                ctx.enable_accesskit();
            }
            return;
        }
        self.stop_looking(ctx);
        self.in_list = true;
        if let Some(&id) = chosen.iter().position(|c| *c == Some(true)).map(|at| &choices[at]).or(choices.first()) {
            self.reveal = Some(id);
            self.give(ctx, id);
        }
    }

    fn stop_looking(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.looking) {
            ctx.disable_accesskit();
        }
    }
}

/// The control nearest to the one at `from` the way `way` turns, as egui finds it (straight on first:
/// those off to the side count as farther).
fn nearest(from: egui::Rect, controls: impl Iterator<Item = (Id, egui::Rect)>, way: egui::Vec2) -> Option<Id> {
    // (Side by side for as much as half of the smaller: no way at all between them.)
    let between = |a: egui::Rangef, b: egui::Rangef| if a.intersection(b).span() >= 0.5 * a.span().min(b.span()) { 0.0 } else { a.center() - b.center() };
    controls
        .filter_map(|(id, rect)| {
            let to = egui::vec2(between(rect.x_range(), from.x_range()), between(rect.y_range(), from.y_range()));
            let along = to.normalized().dot(way);
            (along >= 0.5f32.sqrt()).then(|| (to.length() / (along * along), id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// The control nearest to the one at `from` of those wholly over it (`way` up) or under it (down),
/// however far to the side: the next ones that way first, of those the least far off.
fn beyond(from: egui::Rect, controls: impl Iterator<Item = (Id, egui::Rect)>, way: egui::Vec2) -> Option<Id> {
    let aside = |rect: &egui::Rect| (rect.min.x - from.max.x).max(from.min.x - rect.max.x).max(0.0);
    controls
        .filter_map(|(id, rect)| {
            let on = if way.y > 0.0 { rect.min.y - from.max.y } else { from.min.y - rect.max.y };
            (way.y != 0.0 && on >= -1.0).then(|| (on.max(0.0) + 0.5 * aside(&rect), id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// Of a list's `controls` the one of the next row over (`way` up) or under (down) the one at `from`: the nearest that way,
/// and of those beside it the least far to the side, a `field` only where there is nothing else.
fn next_row(from: egui::Rect, controls: &[(Id, egui::Rect)], way: egui::Vec2, field: impl Fn(Id) -> bool) -> Option<Id> {
    let on = |rect: &egui::Rect| if way.y > 0.0 { rect.min.y - from.max.y } else { from.min.y - rect.max.y };
    let row = controls.iter().filter(|(_, rect)| on(rect) >= -1.0).min_by(|a, b| on(&a.1).total_cmp(&on(&b.1)))?.1;
    let beside = controls.iter().filter(|(_, rect)| on(rect) >= -1.0 && rect.y_range().intersection(row.y_range()).span() >= 0.5 * rect.height().min(row.height()));
    let how_far = |id: Id, rect: &egui::Rect| (field(id), (rect.min.x - from.max.x).max(from.min.x - rect.max.x).max(0.0), (rect.center().x - from.center().x).abs());
    beside.map(|&(id, rect)| (how_far(id, &rect), id)).min_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2))).map(|(_, id)| id)
}

/// The request that scrolls every scroll area round the control `id` until it is in view, as a
/// screen reader's does (egui takes it as the control is laid out).
pub fn scroll_into_view(id: Id) -> Event {
    Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::ScrollIntoView,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: id.accesskit_id(),
        data: None,
    })
}

/// Follows the keyboard focus the pad moves: once it has gone to another control, that control
/// is scrolled into view. egui moves the focus as the frame with the keys is laid out and hands
/// it over as the next one begins, so the new control is known a frame or two later.
#[derive(Debug, Default)]
pub struct FocusFollow {
    /// The control that had the focus when the pad last moved it, and the frames left to see it go.
    moved: Option<(Option<Id>, u8)>,
    /// Frames still wanted after a scroll was asked for: a list scrolls as the frame after the
    /// request ends, and is drawn so in the one after that.
    settling: u8,
}

impl FocusFollow {
    /// The events for this frame (to go into egui's raw input): the keys for the pad's moves
    /// `nav`, and the scroll to the control the moves before them reached. `focused` is the
    /// control that has the focus now (`typing`: a text field, [`nav_events`]). True in the
    /// second: frames are still wanted (to see the focus go and scroll to it), however still the
    /// pad is.
    pub fn events(&mut self, nav: &[Nav], focused: Option<Id>, typing: bool) -> (Vec<Event>, bool) {
        let mut out = Vec::new();
        if let Some((from, frames)) = self.moved.take() {
            match focused {
                Some(id) if focused != from => out.push(scroll_into_view(id)),
                _ if frames > 1 => self.moved = Some((from, frames - 1)),
                _ => {}
            }
        }
        self.settling = if out.is_empty() { self.settling.saturating_sub(1) } else { 2 };
        out.extend(nav_events(nav, focused.is_some(), typing));
        if nav.iter().any(|n| n.moves()) {
            self.moved = Some((focused, 3));
        }
        let waiting = self.moved.is_some() || self.settling > 0;
        (out, waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(events: &[Event]) -> Vec<(Key, bool)> {
        events.iter().filter_map(|e| match e { Event::Key { key, pressed, .. } => Some((*key, *pressed)), _ => None }).collect()
    }

    /// Down a list of settings: from a slider to the switch at the end of the next row, not to the wider control beyond
    /// it; from a switch to the slider of the row after it, not into the number beside that; along a row's segments to
    /// the one that is straight on; out of the list from its last row.
    #[test]
    fn the_arrows_go_from_row_to_row() {
        let at = |x: f32, y: f32, wide: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(wide, 28.0));
        let named = |k: u64| Id::new(k);
        let (slider, number, switch, second, its_number) = (named(1), named(2), named(3), named(4), named(5));
        let segments = [named(6), named(7), named(8)];
        let mut controls = vec![(slider, at(700.0, 100.0, 250.0)), (number, at(980.0, 100.0, 90.0)), (switch, at(980.0, 142.0, 90.0)), (second, at(700.0, 184.0, 250.0)), (its_number, at(980.0, 184.0, 90.0))];
        controls.extend(segments.iter().enumerate().map(|(k, &id)| (id, at(700.0 + 125.0 * k as f32, 226.0, 120.0))));
        let field = |id: Id| id == number || id == its_number;
        let go = |from: Id, way: egui::Vec2| next_row(controls.iter().find(|(id, _)| *id == from).unwrap().1, &controls, way, field);
        assert_eq!(go(slider, egui::Vec2::DOWN), Some(switch));
        assert_eq!(go(switch, egui::Vec2::DOWN), Some(second));
        assert_eq!(go(switch, egui::Vec2::UP), Some(slider));
        assert_eq!(go(second, egui::Vec2::UP), Some(switch));
        assert_eq!(go(segments[1], egui::Vec2::UP), Some(second));
        assert_eq!((go(slider, egui::Vec2::UP), go(segments[0], egui::Vec2::DOWN)), (None, None));
        // (A field alone in its row is come to as anything else is.)
        assert_eq!(next_row(at(700.0, 100.0, 250.0), &[(number, at(980.0, 142.0, 90.0))], egui::Vec2::DOWN, field), Some(number));
    }

    #[test]
    fn the_pad_works_the_interface_as_keys_do() {
        // Nothing focused: the first move focuses the first control, the next ones move on.
        assert_eq!(keys(&nav_events(&[Nav::Down, Nav::Down], false, false)), [(Key::Tab, true), (Key::Tab, false), (Key::ArrowDown, true), (Key::ArrowDown, false)]);
        assert_eq!(keys(&nav_events(&[Nav::Left], true, false)), [(Key::ArrowLeft, true), (Key::ArrowLeft, false)]);
        // A works what has the focus, else it is the pointer's click alone.
        assert_eq!(keys(&nav_events(&[Nav::Activate], true, false)), [(Key::Enter, true), (Key::Enter, false)]);
        assert!(nav_events(&[Nav::Activate], false, false).is_empty());
        assert_eq!(keys(&nav_events(&[Nav::Back], false, false)), [(Key::Escape, true), (Key::Escape, false)]);
        assert_eq!(keys(&nav_events(&[Nav::Menu], true, false)), [(Key::Escape, true), (Key::Escape, false)]);
    }

    /// A direction held goes on after a pause; let go, it stops, and the next press is not hurried.
    /// The left stick is as good as the d-pad, past a point and until it is well back; what is held
    /// as the interface gets the pad waits to be let go.
    #[test]
    fn a_direction_held_goes_on() {
        let still = egui::Vec2::ZERO;
        let mut held = Held::default();
        // Two seconds of the d-pad held down (its press is the button's own event): the first after
        // 0.42 s, then nine a second.
        let moves = (0..120).filter(|_| held.moves(true, Some(Nav::Down), still, 1.0 / 60.0) == Some(Nav::Down)).count();
        assert!((14..=16).contains(&moves), "{moves}");
        assert_eq!(held.moves(true, None, still, 0.5), None);
        assert_eq!((held.moves(true, Some(Nav::Down), still, 0.4), held.moves(true, Some(Nav::Down), still, 0.4)), (None, None), "a new press");
        assert_eq!(held.moves(true, Some(Nav::Down), still, 0.1), Some(Nav::Down));
        // Another way at once is a press of its own.
        assert_eq!((held.moves(true, Some(Nav::Left), still, 0.4), held.moves(true, Some(Nav::Left), still, 0.4)), (None, None));

        // The stick: nothing until it is pushed, once as it is, on as it is held; not let go of by a
        // little less, nor taken up again by a little more.
        let mut held = Held::default();
        let push = |x: f32, y: f32| egui::vec2(x, y);
        assert_eq!(held.moves(true, None, push(0.1, 0.4), 0.016), None);
        assert_eq!(held.moves(true, None, push(0.2, 0.7), 0.016), Some(Nav::Down));
        assert_eq!((held.moves(true, None, push(0.1, 0.45), 0.3), held.moves(true, None, push(0.0, 1.0), 0.016)), (None, None));
        assert_eq!(held.moves(true, None, push(0.0, 1.0), 0.2), Some(Nav::Down));
        assert_eq!((held.moves(true, None, push(0.0, 0.2), 0.016), held.moves(true, None, push(0.0, 0.5), 9.0)), (None, None));
        assert_eq!([push(-0.9, 0.1), push(0.9, 0.1), push(0.2, -0.9)].map(|to| held.moves(true, None, to, 0.016)), [Some(Nav::Left), Some(Nav::Right), Some(Nav::Up)]);

        // Panning the camera as a page opens: nothing until it has been let go.
        let mut held = Held::default();
        assert_eq!(held.moves(false, None, push(0.0, 1.0), 0.016), None);
        assert!((0..200).all(|_| held.moves(true, None, push(0.0, 1.0), 0.016).is_none()));
        assert_eq!((held.moves(true, None, still, 0.016), held.moves(true, None, push(0.0, 1.0), 0.016)), (None, Some(Nav::Down)));
    }

    /// On a text field (which keeps the arrows for its cursor) the d-pad goes on with Tab, down
    /// and right to the next control, up and left to the one before; off it, arrows again.
    #[test]
    fn the_pad_leaves_a_text_field_with_tab() {
        assert_eq!(keys(&nav_events(&[Nav::Down], true, true)), [(Key::Tab, true), (Key::Tab, false)]);
        let shift_tab: Vec<_> = nav_events(&[Nav::Left], true, true).into_iter().filter_map(|e| match e { Event::Key { key, modifiers, pressed: true, .. } => Some((key, modifiers)), _ => None }).collect();
        assert_eq!(shift_tab, [(Key::Tab, Modifiers::SHIFT)]);
        assert_eq!(keys(&nav_events(&[Nav::Right, Nav::Down], true, true)), [(Key::Tab, true), (Key::Tab, false), (Key::ArrowDown, true), (Key::ArrowDown, false)]);
        assert_eq!(keys(&nav_events(&[Nav::Activate], true, true)), [(Key::Enter, true), (Key::Enter, false)]);
    }

    /// The control the pad moves to is scrolled to once it has the focus (which egui hands over
    /// a frame after the keys); not when the focus stays put, nor when it moves another way.
    #[test]
    fn the_control_the_pad_moves_to_is_scrolled_into_view() {
        let (a, b) = (Id::new("a"), Id::new("b"));
        let scrolled = |events: &[Event]| events.iter().find_map(|e| match e { Event::AccessKitActionRequest(r) => Some(r.target_node), _ => None });
        let mut follow = FocusFollow::default();
        let (events, waiting) = follow.events(&[Nav::Down], Some(a), false);
        assert_eq!(keys(&events), [(Key::ArrowDown, true), (Key::ArrowDown, false)]);
        assert!(waiting, "frames are wanted to see the focus go");
        // (A frame on, egui has not handed it over yet.)
        let (events, waiting) = follow.events(&[], Some(a), false);
        assert!(events.is_empty() && waiting);
        let (events, waiting) = follow.events(&[], Some(b), false);
        assert_eq!(scrolled(&events), Some(b.accesskit_id()));
        assert!(waiting, "frames more, to draw the list scrolled");
        assert!(follow.events(&[], Some(b), false).1);
        assert!(!follow.events(&[], Some(b), false).1);
        assert!(follow.events(&[], Some(a), false).0.is_empty(), "a focus moved by the mouse is left where it is");
        // At the end of a list the focus stays: nothing scrolls, and the wait ends.
        follow.events(&[Nav::Down], Some(b), false);
        for _ in 0..3 {
            assert!(scrolled(&follow.events(&[], Some(b), false).0).is_none());
        }
        assert!(!follow.events(&[], Some(b), false).1);
        // A and B do not move it.
        assert!(!follow.events(&[Nav::Activate, Nav::Back], Some(b), false).1);
    }

    /// A page opens with the focus on its main button with a gamepad in hand, once each time it
    /// opens: the d-pad takes it elsewhere, and it is not brought back. With the mouse or the keyboard
    /// nothing has it.
    #[test]
    fn a_page_opens_on_its_main_button_for_a_gamepad() {
        /// A frame of one page or the other: "begin" and "back" of the first, or the button of the
        /// page it was opened from.
        fn frame(ctx: &egui::Context, first: bool, nav: &[Nav]) -> (egui::Response, egui::Response) {
            let events = nav_events(nav, ctx.memory(|m| m.focused()).is_some(), false);
            let mut shown = None;
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                // (An area, as the pages are: its first pass finds its size, with all in it off.)
                egui::Area::new(Id::new(("page", first))).show(&ui.ctx().clone(), |ui| {
                    page_on(ui.ctx(), ui.layer_id());
                    let back = ui.button("back");
                    main_control(&ui.add_enabled(false, egui::Button::new("not yet")));
                    let begin = ui.button("begin");
                    main_control(&begin);
                    main_control(&ui.button("the second to ask"));
                    shown = Some((begin, back));
                });
            })
            .drop_without_applying_deltas();
            shown.unwrap()
        }
        let ctx = egui::Context::default();
        keep_focus(&ctx);
        let focused = |r: &egui::Response| ctx.memory(|m| m.has_focus(r.id));
        for _ in 0..10 {
            assert!(!focused(&frame(&ctx, true, &[]).0), "no gamepad: nothing has the focus");
        }
        set_in_use(&ctx, true);
        assert!(!focused(&frame(&ctx, true, &[]).0), "taken up on a page long open, it has none until it moves");
        // On to another page, and back, and on again.
        assert!(!opened_on_main(&ctx));
        frame(&ctx, false, &[]);
        assert!(focused(&frame(&ctx, false, &[]).0), "on BEGIN as it opens");
        assert!(opened_on_main(&ctx) && !opened_on_main(&ctx), "A is its, said once");
        assert!(frame(&ctx, false, &[Nav::Activate]).0.clicked(), "A does it");
        frame(&ctx, true, &[]);
        assert!(focused(&frame(&ctx, true, &[]).0));
        frame(&ctx, true, &[Nav::Up]);
        for _ in 0..3 {
            let (begin, back) = frame(&ctx, true, &[]);
            assert!(!focused(&begin) && focused(&back), "the d-pad's from then on");
        }
        for _ in 0..3 {
            frame(&ctx, false, &[]);
        }
        assert!(focused(&frame(&ctx, false, &[]).0), "where it was left on the page before");
        frame(&ctx, true, &[]);
        assert!(focused(&frame(&ctx, true, &[]).0), "opened again: on BEGIN again");
        // With a click of the pad's pointer: on BEGIN too, but A stays the pointer's.
        opened_on_main(&ctx);
        let click = |pressed| Event::PointerButton { pos: egui::pos2(590.0, 390.0), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        ctx.run_ui(egui::RawInput { events: vec![click(true), click(false)], ..Default::default() }, |_| ()).drop_without_applying_deltas();
        frame(&ctx, false, &[]);
        assert!(focused(&frame(&ctx, false, &[]).0));
        assert!(!opened_on_main(&ctx), "a click opened it");
    }

    /// A page with nothing on it that it is for (the battle's history: its X, and a field to search in)
    /// opens on its first control; closed again, the one that opened it has the focus as after any other.
    #[test]
    fn a_page_without_a_main_button_opens_on_its_first_control() {
        fn frame(ctx: &egui::Context, open: Option<bool>, nav: &[Nav]) -> Option<String> {
            let events = nav_events(nav, ctx.memory(|m| m.focused()).is_some(), false);
            let mut on = None;
            let mut shown = |r: egui::Response, name: &str| if r.has_focus() { on = Some(name.to_owned()) };
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                let ctx = ui.ctx().clone();
                let page = |name: &str| egui::Area::new(Id::new(("page", name))).order(Order::Foreground);
                match open {
                    Some(true) => _ = page("history").show(&ctx, |ui| {
                        page_on(&ctx, ui.layer_id());
                        shown(ui.button("x"), "x");
                        shown(ui.button("look there"), "look there");
                    }),
                    Some(false) => _ = page("paused").show(&ctx, |ui| {
                        page_on(&ctx, ui.layer_id());
                        let resume = ui.button("resume");
                        main_control(&resume);
                        shown(resume, "resume");
                        shown(ui.button("history"), "history");
                    }),
                    None => {}
                }
            })
            .drop_without_applying_deltas();
            on
        }
        let ctx = egui::Context::default();
        keep_focus(&ctx);
        let settled = |open: Option<bool>| (0..OPENING + 4).map(|_| frame(&ctx, open, &[])).last().unwrap();
        let (paused, history, battle) = (Some(false), Some(true), None);
        // By the keys alone, which it opens without a focus for.
        assert_eq!(settled(paused), None, "no gamepad: nothing has the focus");
        frame(&ctx, paused, &[Nav::Down]);
        frame(&ctx, paused, &[Nav::Down]);
        assert_eq!(settled(paused).as_deref(), Some("history"));
        assert_eq!(settled(history), None);
        assert_eq!(settled(paused).as_deref(), Some("history"), "back on what opened it");
        assert_eq!(settled(battle), None);
        assert_eq!(settled(paused), None, "paused anew: nothing has it");
        settled(battle);
        // With a pad in hand.
        set_in_use(&ctx, true);
        assert_eq!(settled(paused).as_deref(), Some("resume"));
        frame(&ctx, paused, &[Nav::Down]);
        assert_eq!(settled(paused).as_deref(), Some("history"));
        opened_on_main(&ctx);
        assert_eq!(settled(history).as_deref(), Some("x"));
        assert!(opened_on_main(&ctx), "A is its");
        frame(&ctx, history, &[Nav::Down]);
        assert_eq!(settled(history).as_deref(), Some("look there"), "the d-pad's from then on");
        assert_eq!(settled(paused).as_deref(), Some("history"), "back on what opened it");
        assert_eq!(settled(history).as_deref(), Some("x"), "opened again, it begins again");
        settled(battle);
        assert_eq!(settled(paused).as_deref(), Some("resume"), "closed from there: paused anew");
    }

    /// A page of a button, one that opens a dialog, a drop-down of thirty choices, and buttons under
    /// where its list comes; or another page; the focus kept ([`keep_focus`]).
    struct Pages {
        ctx: egui::Context,
        other: bool,
        dialog: bool,
        choice: usize,
        done: usize,
    }

    impl Pages {
        fn new() -> Pages {
            let ctx = egui::Context::default();
            keep_focus(&ctx);
            let mut pages = Pages { ctx, other: false, dialog: false, choice: 20, done: 0 };
            pages.go(Vec::new());
            pages
        }

        /// Six frames, the first with `events`; what has the focus then, by its name, and whether it
        /// is in view.
        fn go(&mut self, events: Vec<Event>) -> Option<String> {
            let ctx = self.ctx.clone();
            let mut events = Some(events);
            let mut names: Vec<(egui::Response, String)> = Vec::new();
            for _ in 0..6 {
                names.clear();
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), events: events.take().unwrap_or_default(), ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let ctx = ui.ctx().clone();
                    egui::Area::new(Id::new(if self.other { "other page" } else { "page" })).order(Order::Middle).show(&ctx, |ui| {
                        if self.other {
                            names.push((ui.button("back"), "back".into()));
                            return;
                        }
                        names.push((ui.button("top"), "top".into()));
                        let opens = ui.button("opens");
                        self.dialog |= opens.clicked();
                        names.push((opens, "opens".into()));
                        let list = egui::ComboBox::from_id_salt("choice").selected_text(format!("{}", self.choice)).height(120.0).show_ui(ui, |ui| {
                            for i in 0..30 {
                                let option = ui.selectable_label(self.choice == i, format!("option {i}"));
                                if option.clicked() {
                                    (self.choice, self.done) = (i, self.done + 1);
                                }
                                let seen = ui.clip_rect().expand(2.0).contains_rect(option.rect);
                                names.push((option, format!("{i}{}", if seen { "" } else { " out of view" })));
                            }
                        });
                        names.push((list.response, "choice".into()));
                        // (Between the choices, as they lie over these.)
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for i in 0..12 {
                            names.push((ui.add(egui::Button::new("under").min_size(egui::vec2(90.0, 9.0 + (i % 3) as f32 * 4.0))), "under".into()));
                        }
                    });
                    if self.dialog {
                        let dialog = egui::Modal::new(Id::new("dialog")).show(&ctx, |ui| {
                            ui.set_min_size(egui::vec2(200.0, 200.0));
                            let done = ui.button("done");
                            let clicked = done.clicked();
                            names.push((done, "done".into()));
                            clicked
                        });
                        self.dialog = !(dialog.inner || dialog.should_close());
                    }
                })
                .drop_without_applying_deltas();
            }
            let focused = ctx.memory(|m| m.focused())?;
            Some(names.iter().find(|(response, _)| response.id == focused).map_or("something else".into(), |(_, name)| name.clone()))
        }

        fn press(&mut self, key: Key) -> String {
            self.go(tap(key, Modifiers::NONE).to_vec()).unwrap_or_default()
        }
    }

    /// Out of a dialog, done or given up, the focus comes back to what opened it, and goes on from
    /// there; while the dialog is open the arrow keys find nothing under it.
    #[test]
    fn the_focus_comes_back_to_what_opened_a_dialog() {
        let mut pages = Pages::new();
        assert_eq!(pages.press(Key::Tab), "top");
        assert_eq!(pages.press(Key::ArrowDown), "opens");
        assert_eq!((pages.press(Key::Enter), pages.dialog), (String::new(), true), "the dialog has the keys");
        assert_eq!(pages.press(Key::Tab), "done");
        for key in [Key::ArrowLeft, Key::ArrowUp, Key::ArrowDown, Key::ArrowRight] {
            assert_eq!(pages.press(key), "done", "{key:?}: nothing under the dialog");
        }
        assert_eq!((pages.press(Key::Enter), pages.dialog), ("opens".into(), false), "done: back on what opened it");
        pages.press(Key::Enter);
        assert_eq!((pages.press(Key::Escape), pages.dialog), ("opens".into(), false), "given up, none of its controls reached");
        assert_eq!(pages.press(Key::ArrowDown), "choice", "and on from there");
        // Let go of by the player, it is left alone.
        pages.press(Key::Escape);
        assert_eq!(pages.go(Vec::new()), None);
    }

    /// A drop-down opened with a key: the keys start on its choice, in view, go through its list and
    /// no farther (whatever lies under it), Enter chooses and closes it, Escape leaves it as it was,
    /// and either way the focus is back on the drop-down.
    #[test]
    fn a_drop_down_opened_with_a_key_is_worked_with_the_keys() {
        // (With a screen reader listening from the start, the list's first pass has an answer too: that
        // nothing is in it yet.)
        for told in [false, true] {
            let pages = Pages::new();
            if told {
                pages.ctx.enable_accesskit();
            }
            work_the_drop_down(pages, told);
        }
    }

    fn work_the_drop_down(mut pages: Pages, told: bool) {
        for reached in ["top", "opens", "choice"] {
            assert_eq!(pages.press(Key::Tab), reached);
        }
        assert_eq!(pages.press(Key::Enter), "20", "on its choice, scrolled to");
        for to in ["21", "22", "23", "24", "25", "26", "27", "28", "29", "29"] {
            assert_eq!(pages.press(Key::ArrowDown), to);
        }
        assert_eq!(pages.press(Key::Tab), "0", "round again");
        assert_eq!(pages.press(Key::Tab), "1");
        assert_eq!(pages.press(Key::Escape), "choice");
        assert_eq!(pages.press(Key::Enter), "20");
        for to in ["21", "22", "23", "24", "25", "26", "27", "28", "29"] {
            assert_eq!(pages.press(Key::ArrowDown), to);
        }
        assert_eq!(pages.press(Key::ArrowUp), "28");
        assert_eq!((pages.press(Key::Enter), pages.choice, pages.done), ("choice".into(), 28, 1), "chosen once, and the list closed");
        assert!(!egui::Popup::is_any_open(&pages.ctx));
        assert_eq!(pages.press(Key::Enter), "28");
        pages.press(Key::ArrowUp);
        assert_eq!((pages.press(Key::Escape), pages.choice), ("choice".into(), 28), "given up");
        // (Opened with the mouse, it is the mouse's: the focus stays where it was.)
        let choice = pages.ctx.read_response(pages.ctx.memory(|m| m.focused()).unwrap()).unwrap().rect.center();
        let click = |pressed| Event::PointerButton { pos: choice, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        assert_eq!(pages.go(vec![Event::PointerMoved(choice), click(true), click(false)]).as_deref(), Some("choice"));
        assert!(egui::Popup::is_any_open(&pages.ctx) && pages.ctx.memory(|m| m.top_modal_layer()).is_none());
        let mut names = None;
        pages.ctx.run_ui(egui::RawInput::default(), |ui| names = ui.ctx().accesskit_node_builder(Id::new("any"), |_| ())).drop_without_applying_deltas();
        assert_eq!(names.is_some(), told, "names are made only where a screen reader listens");
    }

    /// A page come back to has the focus where it was left; one gone on to begins without; and the
    /// mouse, once used, is given none.
    #[test]
    fn a_page_come_back_to_has_the_focus_where_it_was_left() {
        let mut pages = Pages::new();
        pages.press(Key::Tab);
        assert_eq!(pages.press(Key::Tab), "opens");
        pages.other = true;
        assert_eq!(pages.go(Vec::new()), None, "another page: nothing has it");
        assert_eq!(pages.press(Key::Tab), "back");
        pages.other = false;
        assert_eq!(pages.go(Vec::new()).as_deref(), Some("opens"));
        // (The other page is new again.)
        pages.other = true;
        assert_eq!(pages.go(Vec::new()), None);
        pages.other = false;
        pages.go(Vec::new());
        // With a pad in hand a page opens on its main control, unless it is come back to.
        set_in_use(&pages.ctx, true);
        let opens = |main: &str, layer: &str| {
            let ctx = pages.ctx.clone();
            let mut focused = false;
            for _ in 0..2 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    egui::Area::new(Id::new(layer)).order(Order::Middle).show(&ui.ctx().clone(), |ui| {
                        page_on(ui.ctx(), ui.layer_id());
                        let main = ui.button(main);
                        main_control(&main);
                        focused = main.has_focus();
                    });
                })
                .drop_without_applying_deltas();
            }
            focused
        };
        assert!(opens("start", "a third page"));
        assert!(!opens("start", "page"));
        // A click of the mouse on nothing, and there and back again.
        let click = |pressed| Event::PointerButton { pos: egui::pos2(590.0, 390.0), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        pages.go(vec![Event::PointerMoved(egui::pos2(590.0, 390.0)), click(true), click(false)]);
        pages.press(Key::Escape);
        pages.other = true;
        pages.go(Vec::new());
        pages.other = false;
        assert_eq!(pages.go(Vec::new()), None, "the mouse's page has no focus to come back to");
    }

    /// Up and down reach what is over and under a control however far to the side, as a result's
    /// buttons are of its tabs; nothing beyond the last, along a slider or in a text field.
    #[test]
    fn up_and_down_find_what_is_far_to_the_side() {
        let ctx = egui::Context::default();
        keep_focus(&ctx);
        let (mut value, mut words) = (5.0, String::new());
        let mut go = |key: Option<Key>| {
            let mut events = key.map(|key| tap(key, Modifiers::NONE).to_vec());
            let mut focused = None;
            for _ in 0..4 {
                ctx.run_ui(egui::RawInput { events: events.take().unwrap_or_default(), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 700.0))), ..Default::default() }, |ui| {
                    let at = |ui: &mut egui::Ui, name: &str, x: f32, y: f32| ui.put(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(100.0, 30.0)), egui::Button::new(name.to_string()));
                    let mut all = vec![("summary", at(ui, "summary", 10.0, 200.0)), ("graphs", at(ui, "graphs", 120.0, 200.0))];
                    all.push(("leave", at(ui, "leave", 900.0, 400.0)));
                    all.push(("again", at(ui, "again", 1010.0, 400.0)));
                    all.push(("slider", ui.put(egui::Rect::from_min_size(egui::pos2(10.0, 500.0), egui::vec2(100.0, 30.0)), egui::Slider::new(&mut value, 0.0..=10.0).show_value(false))));
                    all.push(("field", ui.put(egui::Rect::from_min_size(egui::pos2(900.0, 640.0), egui::vec2(100.0, 30.0)), egui::TextEdit::singleline(&mut words))));
                    focused = all.iter().find(|(_, response)| response.has_focus()).map(|(name, _)| *name);
                })
                .drop_without_applying_deltas();
            }
            focused.unwrap_or_default()
        };
        go(None);
        assert_eq!(go(Some(Key::Tab)), "summary");
        assert_eq!(go(Some(Key::ArrowUp)), "summary", "nothing over it");
        assert_eq!(go(Some(Key::ArrowDown)), "slider", "straight down first");
        assert_eq!(go(Some(Key::ArrowRight)), "slider", "its own arrows");
        assert_eq!(go(Some(Key::ArrowDown)), "field", "far to the side");
        assert_eq!(go(Some(Key::ArrowUp)), "field", "a field's arrows are its words'");
        assert_eq!(go(Some(Key::Tab)), "summary");
        go(Some(Key::ArrowRight));
        assert_eq!(go(Some(Key::ArrowRight)), "leave", "off to the side");
        assert_eq!(go(Some(Key::ArrowUp)), "graphs", "and back up to the nearer of the tabs");
    }

    /// From beside a list an arrow goes to the one of its rows at that height, though the list as a whole
    /// lies nearer (its middle does): from OPTIONS' categories into their settings.
    #[test]
    fn an_arrow_goes_to_a_row_and_not_to_the_list_as_a_whole() {
        let ctx = egui::Context::default();
        keep_focus(&ctx);
        let go = |key: Option<Key>| {
            let mut events = key.map(|key| tap(key, Modifiers::NONE).to_vec());
            let mut focused = None;
            for _ in 0..4 {
                ctx.run_ui(egui::RawInput { events: events.take().unwrap_or_default(), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0))), ..Default::default() }, |ui| {
                    let category = ui.put(egui::Rect::from_min_size(egui::pos2(10.0, 110.0), egui::vec2(100.0, 30.0)), egui::Button::new("category"));
                    let mut all = vec![(100, category)];
                    let mut settings = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(200.0, 50.0), egui::vec2(500.0, 200.0))));
                    let out = crate::scroll::show(&mut settings, egui::ScrollArea::vertical().auto_shrink([false, false]), crate::scroll::Behind::Plate, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        for k in 0..12 {
                            ui.horizontal(|ui| {
                                ui.add_space(380.0);
                                all.push((k, ui.add_sized([90.0, 30.0], egui::Button::new(k.to_string()))));
                            });
                        }
                    });
                    focused = all.iter().find(|(_, response)| response.has_focus()).map(|(k, _)| *k);
                    if ctx.memory(|m| m.has_focus(out.id.with("keyboard"))) {
                        focused = Some(200);
                    }
                })
                .drop_without_applying_deltas();
            }
            focused
        };
        go(None);
        assert_eq!(go(Some(Key::Tab)), Some(100));
        assert_eq!(go(Some(Key::ArrowRight)), Some(1), "the row at its height");
        assert_eq!((go(Some(Key::ArrowDown)), go(Some(Key::ArrowLeft))), (Some(2), Some(100)));
        // (Tab stops at the list as a whole after its rows, for the keys that scroll it.)
        assert_eq!((0..13).map(|_| go(Some(Key::Tab))).last().unwrap(), Some(200));
    }

    /// Up a list goes row by row to its first, and only then out of it: the tabs over it lie nearer to the first
    /// row in sight than the row before that, gone by behind them. (Up from a commander's SWITCH TO went to
    /// MATCH HISTORY, with three commanders more to come to.) So down, to the last and out.
    #[test]
    fn up_a_list_goes_row_by_row_before_the_tabs_over_it() {
        const ROWS: usize = 9;
        let ctx = egui::Context::default();
        keep_focus(&ctx);
        let go = |key: Option<Key>| {
            let mut events = key.map(|key| tap(key, Modifiers::NONE).to_vec());
            let mut focused = None;
            for _ in 0..5 {
                ctx.run_ui(egui::RawInput { events: events.take().unwrap_or_default(), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 330.0))), ..Default::default() }, |ui| {
                    let mut all = vec![(100, ui.put(egui::Rect::from_min_size(egui::pos2(380.0, 14.0), egui::vec2(110.0, 30.0)), egui::Button::new("tab")))];
                    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(10.0, 50.0), egui::vec2(560.0, 220.0))));
                    crate::scroll::show(&mut list, egui::ScrollArea::vertical().auto_shrink([false, false]), crate::scroll::Behind::Plate, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        for k in 0..ROWS {
                            let (row, _) = ui.allocate_exact_size(egui::vec2(500.0, 68.0), egui::Sense::hover());
                            crate::scroll::keep_together(ui, row);
                            all.push((k, ui.put(egui::Rect::from_center_size(egui::pos2(row.max.x - 70.0, row.center().y), egui::vec2(100.0, 30.0)), egui::Button::new(k.to_string()))));
                        }
                    });
                    all.push((200, ui.put(egui::Rect::from_min_size(egui::pos2(380.0, 285.0), egui::vec2(110.0, 30.0)), egui::Button::new("foot"))));
                    focused = all.iter().find(|(_, response)| response.has_focus()).map(|(k, _)| *k);
                })
                .drop_without_applying_deltas();
            }
            focused
        };
        go(None);
        assert_eq!(go(Some(Key::Tab)), Some(100));
        for k in 0..ROWS {
            assert_eq!(go(Some(Key::ArrowDown)), Some(k), "down");
        }
        assert_eq!(go(Some(Key::ArrowDown)), Some(200), "out of it at its foot");
        assert_eq!(go(Some(Key::ArrowUp)), Some(ROWS - 1), "and back in");
        for k in (0..ROWS - 1).rev() {
            assert_eq!(go(Some(Key::ArrowUp)), Some(k), "up");
        }
        assert_eq!(go(Some(Key::ArrowUp)), Some(100), "out of it at its head");
    }

    /// The title's menus: one list in the other's place, the entry that opened it left out, and back.
    #[test]
    fn a_list_in_the_place_of_another_opens_as_a_page_does() {
        /// A frame of the first list, or of the second: which of its entries has the focus.
        fn frame(ctx: &egui::Context, second: bool, nav: &[Nav]) -> Option<String> {
            let events = nav_events(nav, ctx.memory(|m| m.focused()).is_some(), false);
            let mut focused = None;
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                egui::Area::new(Id::new("title")).order(Order::Middle).show(&ui.ctx().clone(), |ui| {
                    list_on(ui.ctx(), ui.layer_id(), Id::new(second));
                    ui.push_id(second, |ui| {
                        let entries = if second { ["skirmish", "campaign", "conquest"] } else { ["continue", "single player", "quit"] }.map(|name| (name, ui.button(name)));
                        main_control(&entries[0].1);
                        focused = entries.iter().find(|(_, entry)| entry.has_focus()).map(|(name, _)| name.to_string());
                    });
                });
            })
            .drop_without_applying_deltas();
            focused
        }
        let ctx = egui::Context::default();
        keep_focus(&ctx);
        set_in_use(&ctx, true);
        let settled = |second: bool| (0..3).map(|_| frame(&ctx, second, &[])).last().unwrap();
        assert_eq!(settled(false).as_deref(), Some("continue"));
        frame(&ctx, false, &[Nav::Down]);
        assert_eq!(settled(false).as_deref(), Some("single player"));
        assert_eq!(settled(true).as_deref(), Some("skirmish"), "the second list on its first entry");
        frame(&ctx, true, &[Nav::Down]);
        assert_eq!(settled(true).as_deref(), Some("campaign"));
        assert_eq!(settled(false).as_deref(), Some("single player"), "back on the entry that opened it");
        assert_eq!(settled(true).as_deref(), Some("skirmish"), "and in again");
    }

    /// A frame of a list of 60 buttons in a scroll area 200 points high: how far it is scrolled,
    /// and each button's id and place.
    fn list(ctx: &egui::Context, events: Vec<Event>) -> (f32, Vec<(Id, egui::Rect)>) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0))), events, ..Default::default() };
        let (mut offset, mut buttons) = (0.0, Vec::new());
        ctx.run_ui(input, |ui| {
            offset = egui::ScrollArea::vertical()
                .show(ui, |ui| {
                    for i in 0..60 {
                        let button = ui.button(format!("row {i}"));
                        buttons.push((button.id, button.rect));
                    }
                })
                .state
                .offset
                .y;
        })
        .drop_without_applying_deltas();
        (offset, buttons)
    }

    /// The request reaches the control: a list at its top scrolls down to a control far below it.
    #[test]
    fn the_request_scrolls_a_list_to_the_control() {
        let ctx = egui::Context::default();
        let (offset, buttons) = list(&ctx, Vec::new());
        assert_eq!(offset, 0.0);
        let (far, _) = buttons[50];
        list(&ctx, vec![scroll_into_view(far)]);
        // (Drawn scrolled two frames on, as `FocusFollow` waits for.)
        list(&ctx, Vec::new());
        let (offset, buttons) = list(&ctx, Vec::new());
        assert!(offset > 0.0, "scrolled down");
        let rect = buttons[50].1;
        assert!(rect.top() >= 0.0 && rect.bottom() <= 200.0, "row 50 in view: {rect:?}");
    }
}
