//! Scroll areas in TA's materials. egui's own bar floats out of sight until the pointer comes
//! near it, and its fade takes the colour of a frame's fill, which the panels' painted metal
//! has none of: a list or a text cut off at a well's edge looked either complete or broken.
//!
//! [`show`] keeps a lane beside contents that run past their area, with a steel rod down it and
//! a sleeve on the rod for a thumb (brighter under the pointer, green light on it while it is
//! dragged), and fades the contents into what is behind them ([`Behind`]) at an edge with more
//! beyond it. [`whole_rows`] fits a list's height to its rows, so the cut falls between two of them.
//!
//! Lists in a well or on a plate stop between two rows of any height as well: what the
//! contents painted is read back, and where the area's foot would cut a line of text or
//! anything short (a row's plate, a key cap, a button; [`keep_together`] joins more into one)
//! they end above it, over a blank strip. Once still, their top edge eases off a row it cuts
//! too.

use std::ops::Range;

use egui::layers::ShapeIdx;
use egui::scroll_area::ScrollAreaOutput;
use egui::style::{ScrollFadeStyle, ScrollStyle};
use egui::{Color32, FocusDirection, Id, Key, LayerId, Margin, Modifiers, Painter, Rangef, Rect, ScrollArea, Sense, Shape, Ui, UiBuilder, WidgetInfo, WidgetType, emath, pos2};

use crate::metal;
use crate::steel::{self, Works};
use crate::theme::*;

/// The lane beside the contents a scroll bar takes, while they run past their area.
pub const LANE: f32 = 12.0;
/// A thumb is never shorter than this.
const THUMB_MIN: f32 = 28.0;
/// How far in from an edge the contents fade, at most.
const FADE: f32 = 24.0;
/// How far they fade (1: into nothing but what is behind them).
const FADE_DEPTH: f32 = 0.9;
/// A shape taller than this (a picture, a card, a plate behind many rows), or than this share
/// of the view, may be cut by its edges; a line of text and anything shorter is kept whole.
/// Nor do the contents end further than that above the foot to keep a row whole.
const ROW_MAX: f32 = 120.0;
const WHOLE: f32 = 0.5;
/// How quickly still contents ease off a row their top edge cuts (seconds, the ease's time
/// constant).
const SETTLE: f32 = 0.05;

/// What is behind a scroll area's contents: they fade into it at an edge with more beyond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    /// A recessed well ([`crate::panel::well`]).
    Well,
    /// A panel's or a card's dark glass.
    Plate,
    /// The same, its rows going on under its foot: cut there and faded, none left out for a blank strip.
    Sheet,
    /// The wall behind a page ([`metal::backdrop`]) on this colour.
    Backdrop(Color32),
    /// The launcher's hall ([`crate::hall`]).
    Hall,
    /// A flat colour.
    Fill(Color32),
    /// Pictures (a set of tiles): cut off cleanly, as a picture is, with no fade.
    Picture,
}

/// The scroll bar egui draws itself, for scroll areas not shown through [`show`] (a drop-down
/// list's): the same lane, its thumb in sight before the pointer comes near.
pub fn style() -> ScrollStyle {
    ScrollStyle {
        floating: true,
        bar_width: 8.0,
        floating_width: 5.0,
        floating_allocated_width: LANE,
        handle_min_length: THUMB_MIN,
        bar_inner_margin: 0.0,
        bar_outer_margin: 2.0,
        foreground_color: true,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.4,
        interact_background_opacity: 0.7,
        dormant_handle_opacity: 0.45,
        active_handle_opacity: 0.7,
        interact_handle_opacity: 1.0,
        content_margin: Margin::ZERO,
        fade: ScrollFadeStyle { strength: 0.0, size: 0.0 },
    }
}

/// The style [`show`] gives egui: the lane kept, and the whole of it the bar's to click and
/// drag, but nothing of egui's painted (the rod and its sleeve are painted here); `outer` from the area's edge.
fn lane_style(outer: f32) -> ScrollStyle {
    ScrollStyle {
        bar_width: LANE,
        floating_width: LANE,
        bar_outer_margin: outer,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.0,
        interact_handle_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        ..style()
    }
}

/// Shows `area` with `add` in it, a thumb in a lane beside it when the contents run past it,
/// and the contents fading into what is `behind` them at an edge with more beyond.
pub fn show<R>(ui: &mut Ui, area: ScrollArea, behind: Behind, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    show_as(ui, area, behind, false, 0.0, add)
}

/// What fills a scroll area's room is given this much less than is seen of it ([`show_as`]).
const HAIR: f32 = 0.0625;

/// How far a page's bar stands from its window's edge.
const PAGE_EDGE: f32 = 6.0;

/// [`show`] for a page as wide as its window, over the wall of the launcher's hall: its bar stands in the page's margin,
/// whole and clear of the window's edge.
pub fn show_page<R>(ui: &mut Ui, area: ScrollArea, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    show_as(ui, area, Behind::Hall, false, PAGE_EDGE, add)
}

/// [`show`] for the words of a great frame, `outer` of its right side under a conduit: its bar stands beside that.
pub fn show_framed<R>(ui: &mut Ui, area: ScrollArea, behind: Behind, outer: f32, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    show_as(ui, area, behind, false, outer, add)
}

/// [`show`] for a long list that draws only what is in sight of it, as [`show_rows`] does, but lays
/// that out itself (cards side by side, or under headings), its bar `outer` from the area's right edge: the list of
/// a great frame goes on under the conduits at its sides, its bar stands beside them. What it leaves out is more of
/// the list, not a text to scroll through first: the arrow keys go in among its cards.
pub fn show_list<R>(ui: &mut Ui, area: ScrollArea, behind: Behind, outer: f32, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    show_as(ui, area, behind, true, outer, add)
}

/// [`show`], of a list `rows` or of what its contents show it to be ([`inside`]), its bar `outer` from the area's edge.
fn show_as<R>(ui: &mut Ui, area: ScrollArea, behind: Behind, rows: bool, outer: f32, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    let own = ui.spacing().scroll;
    ui.spacing_mut().scroll = lane_style(outer);
    // (The room kept under the contents for their top edge to settle between two rows at
    // their end, by where the area is laid out.)
    let pad_id = ui.next_auto_id().with("ta_ui::scroll::pad");
    let pad = ui.ctx().data(|d| d.get_temp::<f32>(pad_id)).unwrap_or(0.0);
    let lane_id = ui.next_auto_id().with("ta_ui::scroll::lane");
    let room = ui.available_rect_before_wrap().width();
    let mut lane = ui.ctx().data(|d| d.get_temp::<Lane>(lane_id)).unwrap_or_default();
    if (lane.room - room).abs() > 0.5 {
        lane = Lane { room, ..Lane::default() };
    }
    let area = if lane.held.is_some() { area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible) } else { area };
    let mut width = 0.0;
    let mut laid = begin(ui);
    let out = area.show_viewport(ui, |ui, seen| {
        // (egui rounds the contents' edges to whole pixels, which can give them one more than is seen of them: what
        // fills its room to the last of it had a bar with nothing to scroll.)
        let room = Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.max_rect().width(), (seen.height() - HAIR).max(0.0)));
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            // (The contents get the scroll style back, for scroll areas of their own.)
            ui.spacing_mut().scroll = own;
            width = ui.available_width();
            let view = seen.translate(ui.max_rect().min.to_vec2());
            let inner = add(ui);
            reveal_focused_child(ui, view);
            laid.ends(ui);
            laid.top = ui.max_rect().top();
            laid.foot = ui.min_rect().bottom();
            if pad > 0.0 {
                ui.add_space(pad);
            }
            inner
        }).inner
    });
    ui.spacing_mut().scroll = own;
    lane.settle(out.id, width, out.content_size.y);
    ui.ctx().data_mut(|d| d.insert_temp(lane_id, lane));
    let (controls, plate) = (laid.controls.clone(), laid.plate);
    let foot = whole(ui, &out, behind, laid, Some(pad_id));
    paint(ui, &out, behind, foot, plate);
    keyboard_scroll(ui, &out, controls, rows);
    out
}

/// How a scroll area's bar came and went over its last frames, for [`show`]. Contents that fit
/// beside the bar's lane but not without it (a picture as wide as the area and as tall as it is
/// wide) would make egui show the bar one frame and hide it the next, for as long as nothing
/// changed: the contents flickered between two widths. Once the widths they were given
/// alternate, the lane is kept for them, until the area's room or its contents change. (Twice
/// over: the bar also comes for a frame and goes for good, where contents that grew are given
/// more room. A battle's result, a line longer with a promotion, kept a lane for no bar.)
#[derive(Clone, Copy, Debug, Default)]
struct Lane {
    /// The room the area had across, lane and all.
    room: f32,
    /// The area, and the widths its contents were given over the last four frames (newest
    /// last).
    area: Option<Id>,
    widths: [f32; 4],
    /// The lane is kept for contents this tall beside it.
    held: Option<f32>,
}

impl Lane {
    fn settle(&mut self, area: Id, width: f32, height: f32) {
        if self.area != Some(area) {
            *self = Lane { room: self.room, area: Some(area), ..Lane::default() };
        }
        self.widths.rotate_left(1);
        self.widths[3] = width;
        match self.held {
            // (Other contents, or as many again: let the bar decide afresh.)
            Some(kept) if (kept - height).abs() > 1.0 => self.held = None,
            Some(_) => {}
            None => {
                // (Kept by their height beside it: this frame's is the lane's.)
                let [full, beside, full_again, now] = self.widths;
                if beside > 0.0 && beside + 0.5 < full && (full - full_again).abs() < 0.25 && (beside - now).abs() < 0.25 {
                    self.held = Some(height);
                }
            }
        }
    }
}

/// [`show`] for a long list of rows `row_height` high (and the item spacing apart), only those
/// in sight drawn: `add` gets their range.
pub fn show_rows<R>(ui: &mut Ui, area: ScrollArea, behind: Behind, row_height: f32, rows: usize, add: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R) -> ScrollAreaOutput<R> {
    let own = ui.spacing().scroll;
    ui.spacing_mut().scroll = lane_style(0.0);
    let mut laid = begin(ui);
    let out = area.show_rows(ui, row_height, rows, |ui, range| {
        ui.spacing_mut().scroll = own;
        let inner = add(ui, range);
        reveal_focused_child(ui, ui.clip_rect());
        laid.ends(ui);
        inner
    });
    ui.spacing_mut().scroll = own;
    laid.top = out.inner_rect.min.y - out.state.offset.y;
    laid.foot = laid.top + out.content_size.y;
    let (controls, plate) = (laid.controls.clone(), laid.plate);
    let foot = whole(ui, &out, behind, laid, None);
    paint(ui, &out, behind, foot, plate);
    keyboard_scroll(ui, &out, controls, true);
    out
}

/// Native egui text fields, sliders and combo boxes need the same reveal behaviour as our
/// custom buttons. In particular Ctrl+F can focus a search box above a scrolled page.
/// (`view`: the area's, on the screen, all of it, though one around it leaves some of it out.)
fn reveal_focused_child(ui: &Ui, view: Rect) {
    let focused = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id));
    let Some(response) = focused.filter(|r| r.layer_id == ui.layer_id()) else { return };
    let here = ui.min_rect().contains(response.rect.center());
    let ring = response.rect.expand(crate::widgets::RING_REACH);
    // All of the row it is in, where that is kept together: with its foot past the area's, the row would
    // be left out, and what has the keys with it. In an area among these contents, as that one tells: it
    // has yet to go there.
    let mut row = None;
    kept_in(ui, |kept| {
        row = kept.focused.filter(|row| row.height() <= view.height());
        row = row.or_else(|| row_of(response.rect, &kept.rows, view.height()).filter(|_| here).map(|row| row.union(ring)));
        kept.focused = row.or(here.then_some(ring));
    });
    let Some(row) = row.filter(|_| response.gained_focus() || crate::pad::arrived(&response)) else {
        if here {
            crate::widgets::reveal_focus(ui, &response);
        }
        return;
    };
    // (By all of the view, where egui goes by the part of it in sight: the area around this one, if it
    // cuts it short, goes on too.)
    let (row, gap) = (row.expand(2.0), ui.spacing().item_spacing);
    let start = |row: Rangef, view: Rangef, gap: f32| {
        if row.min < view.min && row.max < view.max {
            row.min - gap
        } else if row.max > view.max && row.min > view.min {
            row.max + gap - view.span()
        } else {
            view.min
        }
    };
    // (In the middle of a view with room for little else.)
    let low = row.height() + 2.0 * gap.y > view.height();
    let top = if low { row.center().y - view.height() / 2.0 } else { start(row.y_range(), view.y_range(), gap.y) };
    let from = pos2(start(row.x_range(), view.x_range(), gap.x), top);
    ui.scroll_to_rect_animation(Rect::from_min_size(from, ui.clip_rect().size()), Some(egui::Align::Center), egui::style::ScrollAnimation::none());
}

/// The row of `rows`, those kept together, that `control` is in (none taller than `tallest`).
fn row_of(control: Rect, rows: &[Rect], tallest: f32) -> Option<Rect> {
    rows.iter().copied().filter(|row| row.height() <= tallest && row.expand(0.5).contains_rect(control)).reduce(|a, b| a.union(b))
}

/// The longest stretch of a list without a control in it, of its view's height ([`inside`]): with the
/// next one scrolled into view, all of the stretch is in sight.
const STRETCH: f32 = 0.6;

/// A scroll area's `controls`, from the top down; and whether it is a list (always one of `rows`, all of a
/// kind): the keys see all of it on their way along its controls, as down a page of settings. A text with a
/// picture to press at its head is none.
fn inside<R>(ui: &Ui, out: &ScrollAreaOutput<R>, controls: Range<usize>, rows: bool) -> (Vec<(Id, Rect)>, bool) {
    let mut all: Vec<(Id, Rect)> = ui.ctx().viewport(|v| {
        let its = v.this_pass.widgets.get_layer(ui.layer_id()).skip(controls.start).take(controls.len());
        its.filter(|w| w.enabled && w.sense.is_focusable()).map(|w| (w.id, w.rect)).collect()
    });
    all.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    let view = out.inner_rect;
    let mut seen = view.top() - out.state.offset.y;
    let foot = seen + out.content_size.y;
    let mut stretch: f32 = 0.0;
    for (_, rect) in &all {
        stretch = stretch.max(rect.top() - seen);
        seen = seen.max(rect.bottom());
    }
    let list = !all.is_empty() && (rows || stretch.max(foot - seen) <= STRETCH * view.height());
    (all, list)
}

/// Of `controls`, from the top down, the first the way down or the last (the first the way up), the
/// leftmost on its line.
fn first_that_way(controls: &[(Id, Rect)], down: bool) -> Option<Id> {
    let line = if down { controls.first() } else { controls.last() }?.1.center().y;
    controls.iter().filter(|(_, rect)| rect.y_range().contains(line)).min_by(|a, b| a.1.left().total_cmp(&b.1.left())).map(|(id, _)| *id)
}

/// A focusable scroll viewport lets text-only panels and virtualized rows be reached with
/// the keyboard. It does not take pointer clicks from children, or steal navigation keys
/// from a focused slider/text field. The outline makes this Tab stop visible. Up and down go in
/// among a list's controls, and scroll a text to its end, where they go on.
fn keyboard_scroll<R>(ui: &mut Ui, out: &ScrollAreaOutput<R>, controls: Range<usize>, rows: bool) {
    let mut max = (out.content_size - out.inner_rect.size()).max(egui::Vec2::ZERO);
    // (A few points over the side are contents laid out a little too wide, nothing to go and see.)
    if max.x < 8.0 {
        max.x = 0.0;
    }
    if max.x < 1.0 && max.y < 1.0 {
        return;
    }
    let response = ui.interact(out.inner_rect, out.id.with("keyboard"), Sense::focusable_noninteractive());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ScrollBar, ui.is_enabled(), crate::i18n::t("Scroll content (arrow keys, Page Up/Down, Home/End)")));
    crate::widgets::focus_ring(ui, &response, out.inner_rect.shrink(2.0));
    if ui.memory(|m| m.focused()).is_none() {
        return;
    }
    let (all, list) = inside(ui, out, controls, rows);
    // (Of them those in sight.)
    let within: Vec<(Id, Rect)> = all.iter().filter(|(_, rect)| out.inner_rect.contains(rect.center())).copied().collect();
    if list && !within.is_empty() {
        crate::pad::list_of(ui.ctx(), response.id, &all);
    }
    if !response.has_focus() {
        return;
    }
    // (The arrows are the view's while they scroll it, as a slider's are its own: egui took the first
    // of them for the way to the next control. With no more to see that way they are.)
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: max.x >= 1.0, vertical_arrows: max.y >= 1.0, ..Default::default() }));
    let mut state = out.state;
    let to = |key: Key| keyboard_offset(key, out.state.offset, max, out.inner_rect.size());
    let scrolls = |key: Key| (to(key) - out.state.offset).abs().max_elem() > 0.5;
    // (At a text's end, first to what there is to press there.)
    let middle = out.inner_rect.center().y;
    let into = [(Key::ArrowDown, true), (Key::ArrowUp, false)].into_iter().find_map(|(key, down)| {
        let there: Vec<(Id, Rect)> = within.iter().filter(|(_, rect)| list || (!scrolls(key) && (rect.center().y > middle) == down)).copied().collect();
        let id = first_that_way(&there, down)?;
        ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)).then_some(id)
    });
    if let Some(id) = into {
        ui.memory_mut(|m| m.request_focus(id));
        ui.ctx().request_repaint();
        return;
    }
    let key = ui.input_mut(|i| {
        [Key::PageUp, Key::PageDown, Key::Home, Key::End, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight]
            .into_iter().find(|&key| scrolls(key) && i.consume_key(Modifiers::NONE, key))
    });
    if let Some(key) = key {
        state.offset = to(key);
        state.store(ui.ctx(), out.id);
        let keyed = Some((out.state.offset.y, state.offset.y)).filter(|(from, to)| from != to);
        ui.ctx().data_mut(|d| d.insert_temp(out.id.with("ta_ui::scroll::rest"), Rest { offset: f32::NAN, target: None, keyed }));
        ui.ctx().request_repaint();
        return;
    }
    let on = [(Key::ArrowUp, FocusDirection::Up), (Key::ArrowDown, FocusDirection::Down), (Key::ArrowLeft, FocusDirection::Left), (Key::ArrowRight, FocusDirection::Right)];
    if let Some((_, way)) = ui.input(|i| on.into_iter().find(|&(key, _)| i.key_pressed(key) && i.modifiers.is_none())) {
        ui.memory_mut(|m| m.move_focus(way));
    }
}

fn keyboard_offset(key: Key, mut offset: egui::Vec2, max: egui::Vec2, view: egui::Vec2) -> egui::Vec2 {
    match key {
        Key::PageUp => offset.y -= (view.y * 0.85).max(32.0),
        Key::PageDown => offset.y += (view.y * 0.85).max(32.0),
        Key::Home => offset = egui::Vec2::ZERO,
        Key::End => offset = max,
        Key::ArrowUp => offset.y -= 32.0,
        Key::ArrowDown => offset.y += 32.0,
        Key::ArrowLeft => offset.x -= 32.0,
        Key::ArrowRight => offset.x += 32.0,
        _ => {}
    }
    offset.max(egui::Vec2::ZERO).min(max)
}

/// [`show`] in a recessed well ([`crate::panel::well`]): a list, a briefing.
pub fn well<R>(ui: &mut Ui, area: ScrollArea, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    crate::panel::well(ui, |ui| show(ui, area, Behind::Well, add))
}

/// [`well`] for text in `margin`: the bar's lane takes the room of the margins on its right
/// (the well's and the text's), so the text keeps the well's whole width whether the bar
/// shows or not (it wrapped narrower beside the bar, a line longer).
pub fn text_well<R>(ui: &mut Ui, area: ScrollArea, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
    // (panel::well's margin, kept on the left, above and below.)
    const WELL: i8 = 6;
    let background = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::new().inner_margin(Margin { left: WELL, right: 0, top: WELL, bottom: WELL }).show(ui, |ui| {
        let outer = ui.available_width();
        show(ui, area, Behind::Well, |ui| {
            // Right of the text: its margin and the well's, less the lane when the bar shows.
            let lane = outer - ui.available_width();
            let right = (f32::from(margin.right) + f32::from(WELL) - lane).max(0.0).round() as i8;
            egui::Frame::new()
                .inner_margin(Margin { right, ..margin })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add(ui)
                })
                .inner
        })
    });
    ui.painter().set(background, metal::well(inner.response.rect, INSET));
    inner.inner
}

/// Keeps `rect` whole at the edges of the scroll area being shown, as a line of text is: a row
/// of several parts, or a heading reaching into what follows it (so that it never ends a list).
pub fn keep_together(ui: &Ui, rect: Rect) {
    kept_in(ui, |kept| kept.rows.push(rect));
}

/// A plate of the contents' own stands over them along the foot of what is in sight: they go by under it, and
/// neither they nor the plate fade there.
pub fn plate_at_foot(ui: &Ui) {
    kept_in(ui, |kept| kept.plate = true);
}

/// Keeps the focus's ring (`rect`, all it takes round its control) whole as well, where the contents
/// go on to give it room: past their first row and their last there is none, and the ring is drawn
/// within the view there ([`crate::widgets::focus_ring`], as the shapes `drawn`).
pub(crate) fn keep_ring(ui: &Ui, rect: Rect, drawn: Range<usize>) {
    kept_in(ui, |kept| kept.ring = Some((rect, drawn)));
}

/// Brings `row` of the list laid out in `ui` to the middle of its scroll area, the view's top edge
/// between two rows. (In the very middle, that edge cut a row in half whenever the view held an even
/// number of them, and the list eased back off it: at every step of the arrow keys it went on a row
/// and came half of one back.)
pub fn centre_row(ui: &Ui, row: &egui::Response) {
    let wanted = row.rect.center().y - ui.clip_rect().height() / 2.0;
    let tops = rows_down_to(ui, row).into_iter().map(|rect| rect.top());
    let top = tops.min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()));
    view_from(ui, row, top.unwrap_or(wanted));
}

/// Brings `row` of the list laid out in `ui` into sight, with the rows next to it (over the first,
/// what stands over the list), the list going no further than it takes and the view's top edge between
/// two rows, as [`centre_row`]'s: the arrow keys then move it on a row at a time.
pub fn reveal_row(ui: &Ui, row: &egui::Response) {
    let (view, at) = (ui.clip_rect(), row.rect);
    let tops: Vec<f32> = rows_down_to(ui, row).into_iter().map(|rect| rect.top()).collect();
    // How far down the view may start for the row before this one, and how far up for the next. (Where
    // there is no room for all three, for this one alone.)
    let before = tops.iter().copied().filter(|top| *top < at.top() - 0.5).fold(ui.min_rect().top(), f32::max);
    let after = at.bottom() + ui.spacing().item_spacing.y + at.height() - view.height();
    let (after, before) = if after <= before { (after, before) } else { (at.bottom() - view.height(), at.top()) };
    // (The view starts at the row it stands at, however the screen's pixels round that: a hair's breadth
    // off it, the list now and then stood still at one step and went on two rows at the next.)
    let start = tops.iter().copied().find(|top| (top - view.top()).abs() < 1.0).unwrap_or(view.top());
    if start > before + 0.5 {
        view_from(ui, row, before);
    } else if start < after - 0.5 {
        view_from(ui, row, tops.into_iter().filter(|top| *top >= after - 0.5).fold(before, f32::min));
    }
}

/// The rows of the list laid out in `ui` as far as `row`: the controls as wide as it is, and as far
/// left. (Not the view itself, which egui lays under them, as wide, for a touch screen's drags: the
/// list then stood still at one step and went on two rows at the next.)
fn rows_down_to(ui: &Ui, row: &egui::Response) -> Vec<Rect> {
    let view = ui.clip_rect().height();
    let like = |rect: &Rect| rect.height() < view - 0.5 && (rect.left() - row.rect.left()).abs() < 0.5 && (rect.width() - row.rect.width()).abs() < 0.5 && rect.top() <= row.rect.top();
    ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id()).map(|w| w.rect).filter(like).collect())
}

/// Scrolls the list `row` is in so that its view starts at `top`.
fn view_from(ui: &Ui, row: &egui::Response, top: f32) {
    let size = egui::vec2(row.rect.width(), ui.clip_rect().height());
    ui.scroll_to_rect(Rect::from_min_size(pos2(row.rect.left(), top), size), Some(egui::Align::Center));
}

/// Tells the scroll area whose contents `ui` lays out, if any, what to keep whole.
fn kept_in(ui: &Ui, tell: impl FnOnce(&mut KeptIn)) {
    let layer = ui.layer_id();
    ui.ctx().data_mut(|d| {
        if let Some(kept) = d.get_temp_mut_or_default::<Kept>(kept_id()).0.last_mut().filter(|kept| kept.layer == Some(layer)) {
            tell(kept);
        }
    });
}

/// What [`keep_together`] and [`keep_ring`] were given in the contents of each scroll area being
/// shown, the innermost last.
#[derive(Clone, Default)]
struct Kept(Vec<KeptIn>);

/// One scroll area's, with the layer its contents are painted in (a popup's are not theirs).
#[derive(Clone, Default)]
struct KeptIn {
    layer: Option<LayerId>,
    rows: Vec<Rect>,
    ring: Option<(Rect, Range<usize>)>,
    /// What has the focus, with its ring and all of its row; in a scroll area among these contents, where
    /// that one has it in view, once it has gone there.
    focused: Option<Rect>,
    /// [`plate_at_foot`].
    plate: bool,
}

fn kept_id() -> Id {
    Id::new("ta_ui::scroll::kept")
}

/// What a scroll area's contents laid out: the shapes they painted in its layer and the controls they
/// put there, and where they begin and end down the screen (without the room added under them); whether a
/// plate of theirs stands along the foot of what is in sight.
struct Laid {
    shapes: Range<usize>,
    controls: Range<usize>,
    top: f32,
    foot: f32,
    plate: bool,
}

impl Laid {
    /// The contents end here.
    fn ends(&mut self, ui: &Ui) {
        (self.shapes.end, self.controls.end) = (painted(ui), laid_out(ui));
        kept_in(ui, |kept| self.plate = kept.plate);
    }
}

/// Starts reading back the contents about to be shown in a scroll area in `ui`.
fn begin(ui: &Ui) -> Laid {
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Kept>(kept_id()).0.push(KeptIn { layer: Some(ui.layer_id()), ..KeptIn::default() }));
    let (first, control) = (painted(ui), laid_out(ui));
    Laid { shapes: first..first, controls: control..control, top: 0.0, foot: 0.0, plate: false }
}

/// How many shapes `ui`'s layer holds so far.
fn painted(ui: &Ui) -> usize {
    ui.ctx().graphics(|g| g.get(ui.layer_id()).map_or(0, |list| list.next_idx().0))
}

/// How many controls (and the like) `ui`'s layer holds so far.
fn laid_out(ui: &Ui) -> usize {
    ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id()).count())
}

/// Where a scroll area's contents stood last frame, where they are easing to, and where a key took them
/// from and to ([`keyboard_scroll`]).
#[derive(Clone, Copy, Debug, Default)]
struct Rest {
    offset: f32,
    target: Option<f32>,
    keyed: Option<(f32, f32)>,
}

/// Keeps rows whole at a scroll area's edges, its contents laid out as `laid`: they end above
/// a row their foot would cut (returned: where, for the fade), and once still, their top edge
/// eases off a row it cuts, up to show it or on past it, whichever is nearer (at their end,
/// over room `pad_id` keeps under them for that).
fn whole<R>(ui: &Ui, out: &ScrollAreaOutput<R>, behind: Behind, laid: Laid, pad_id: Option<Id>) -> Option<f32> {
    let ctx = ui.ctx();
    let kept = ctx.data_mut(|d| d.get_temp_mut_or_default::<Kept>(kept_id()).0.pop()).unwrap_or_default();
    let view = out.inner_rect;
    // (The area this one is in, if any, brings all of this one into sight with it, or with less room the
    // row where this one has it, or is about to.)
    if let Some(row) = kept.focused {
        let on = if row.bottom() > view.bottom() { view.bottom() - row.bottom() } else { (view.top() - row.top()).max(0.0) };
        let row = row.translate(egui::vec2(0.0, on)).intersect(Rect::from_x_y_ranges(Rangef::EVERYTHING, view.y_range()));
        let room = ui.clip_rect().height();
        kept_in(ui, |around| around.focused = Some(if view.height() <= room { view } else { row }));
    }
    // (Contents that fit want no room under them: what was put there while they did not would keep a
    // bar beside them for as long as the page is open.)
    let fit = laid.foot - laid.top <= view.height().ceil();
    if let Some(pad_id) = pad_id.filter(|id| fit && ctx.data(|d| d.get_temp::<f32>(*id)).is_some_and(|pad| pad != 0.0)) {
        ctx.data_mut(|d| d.insert_temp(pad_id, 0.0f32));
        ctx.request_repaint();
        return None;
    }
    // (Not a page over the backdrop: cards there come into sight as they are, cut or not.)
    if matches!(behind, Behind::Picture | Behind::Backdrop(_) | Behind::Hall | Behind::Sheet) || out.content_size.y <= view.height().ceil() || view.height() < 1.0 {
        return None;
    }
    let layer = ui.layer_id();
    let limit = (view.height() * WHOLE).min(ROW_MAX);
    let mut spans = kept.rows;
    // (The ring as far as the contents go, not as it is drawn, within the view: a last row whose ring
    // reached past them was left out for it. In a view too low for all of it, without its dark edge.)
    let (ring, drawn) = kept.ring.unwrap_or((Rect::NOTHING, 0..0));
    let contents = Rect::from_x_y_ranges(Rangef::EVERYTHING, laid.top..=laid.foot);
    let ring = [ring, ring.shrink(2.0)].map(|r| r.intersect(contents));
    spans.extend(ring.into_iter().filter(|r| r.height() > 0.0 && r.height() <= limit && r.y_range().intersects(view.y_range())));
    ctx.graphics(|g| {
        if let Some(list) = g.get(layer) {
            for (i, clipped) in list.all_entries().enumerate().skip(laid.shapes.start).take(laid.shapes.len()) {
                if !drawn.contains(&i) {
                    spans_of(&clipped.shape, clipped.clip_rect, limit, &mut spans);
                }
            }
        }
    });
    let blocks = merged(spans.iter().map(|r| r.y_range()).collect());
    let pixel = |y: f32| (y * ctx.pixels_per_point()).round() / ctx.pixels_per_point();

    // The foot: above a row it would cut, the rest of the view left blank and out of reach.
    // Columns of rows side by side whose rows fall out of step (a list in two columns) each
    // end above a row of their own instead, when one foot across them would have to rise far
    // higher to clear both (a row's parts, its name and its figures, end together).
    let rise = |foot: Option<f32>| foot.map_or(0.0, |f| view.max.y - f);
    let across = foot_of(&blocks, view.y_range(), limit);
    let columns = columns_met(&spans, &blocks, view.max.y, view.x_range());
    let own: Vec<Option<f32>> = columns.iter().map(|&column| foot_of(&merged(spans.iter().filter(|r| r.x_range().intersects(column)).map(|r| r.y_range()).collect()), view.y_range(), limit)).collect();
    let apart = columns.len() > 1 && own.iter().any(Option::is_some) && across.is_none_or(|_| rise(across) > 1.5 * own.iter().map(|f| rise(*f)).fold(0.0, f32::max) + 8.0);
    let feet: Vec<(Rangef, Option<f32>)> = if apart { columns.iter().copied().zip(own).collect() } else { vec![(view.x_range(), across)] };
    let feet: Vec<(Rangef, Option<f32>)> = feet.into_iter().map(|(x, f)| (x, f.map(pixel))).collect();
    let foot = feet.iter().all(|(_, f)| f.is_some()).then(|| feet.iter().filter_map(|(_, f)| *f).fold(view.min.y, f32::max));
    if feet.iter().any(|(_, f)| f.is_some()) {
        // (A shape reaching past the view's side, of contents wider than their area, is cut with
        // the column it reaches out of: it showed on under the blank, down to the area's foot.)
        let at = |x: f32| {
            let x = x.clamp(view.min.x, view.max.x);
            feet.iter().find(|(column, _)| column.contains(x)).and_then(|(_, f)| *f).unwrap_or(view.max.y)
        };
        ctx.graphics_mut(|g| {
            if let Some(list) = g.get_mut(layer) {
                for i in laid.shapes.clone() {
                    list.mutate_shape(ShapeIdx(i), |c| c.clip_rect.max.y = c.clip_rect.max.y.min(at(c.shape.visual_bounding_rect().center().x)));
                }
            }
        });
        for (k, (column, f)) in feet.iter().enumerate() {
            if let Some(f) = f {
                // This only blocks pointer clicks on clipped rows. It is not a control,
                // and must not become an invisible stop in keyboard navigation.
                let _ = ui.interact(Rect::from_x_y_ranges(*column, *f..=view.max.y), out.id.with(("ta_ui::scroll::blank", k)), Sense::CLICK);
            }
        }
    }

    // The room under the contents for their top edge to settle past a row it cuts at their
    // end, worked out while that end is in sight.
    if let Some(pad_id) = pad_id {
        let end = laid.top + (laid.foot - laid.top - view.height()).max(0.0);
        if !fit && view.y_range().contains(end) {
            let pad = ease_off(&blocks, end, limit).map_or(0.0, |(_, on)| on.ceil());
            if ctx.data(|d| d.get_temp::<f32>(pad_id)).unwrap_or(0.0) != pad {
                ctx.data_mut(|d| d.insert_temp(pad_id, pad));
                ctx.request_repaint();
            }
        }
    }

    // Still (where it was last frame, no button held, no momentum): the top edge eases off a
    // row it cuts. Never up so far that the contents' end goes out of sight once in it.
    let rest_id = out.id.with("ta_ui::scroll::rest");
    let offset = out.state.offset.y;
    let max = (out.content_size.y - view.height()).max(0.0);
    let last = ctx.data(|d| d.get_temp::<Rest>(rest_id));
    // (Never so that what has the keyboard's focus, in sight with its ring and all of its row, goes out
    // of it: the row the keys were on would be the one left out at the foot.)
    let held = kept.focused.map(|row| row.y_range()).filter(|h| h.min >= view.min.y - 1.0 && h.max <= view.max.y + 1.0);
    let keeps = |to: &f32| held.is_none_or(|h| h.min + offset - to >= view.min.y - 1.0 && h.max + offset - to <= view.max.y + 1.0);
    // (Nor, where a key took it, back to where it was: an arrow goes less than half a tall row, and each
    // press of it came to nothing.)
    let keyed = last.and_then(|l| l.keyed).filter(|(_, at)| (at - offset).abs() < 0.01);
    let onward = |to: &f32| keyed.is_none_or(|(from, at)| if at > from { *to > from + 1.0 } else { *to < from - 1.0 });
    let still = last.is_some_and(|l| (l.offset - offset).abs() < 0.01) && out.state.velocity().y == 0.0 && !ctx.input(|i| i.pointer.any_down());
    let target = match last.and_then(|l| l.target) {
        Some(target) if still => Some(target),
        _ if still => ease_off(&blocks, view.min.y, limit).and_then(|(up, on)| {
            let room = if laid.foot > view.max.y + 0.5 { f32::INFINITY } else { view.max.y - laid.foot };
            let up = (up <= room).then_some(offset - up).map(|o| o.max(0.0)).filter(keeps).filter(onward);
            let on = (offset + on <= max + 0.5).then_some((offset + on).min(max)).filter(keeps).filter(onward);
            match (up, on) {
                (Some(u), Some(o)) => Some(if offset - u <= o - offset { u } else { o }),
                (u, o) => u.or(o),
            }
            .map(pixel)
        }),
        _ => None,
    };
    let rest = match target.filter(|t| (t - offset).abs() > 0.25) {
        Some(target) => {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            let eased = target + (offset - target) * (-dt / SETTLE).exp();
            let next = if (eased - target).abs() < 0.5 { target } else { eased };
            let mut state = out.state;
            state.offset.y = next;
            state.store(ctx, out.id);
            ctx.request_repaint();
            Rest { offset: next, target: (next != target).then_some(target), keyed: None }
        }
        None => Rest { offset, target: None, keyed },
    };
    ctx.data_mut(|d| d.insert_temp(rest_id, rest));
    foot
}

/// Adds to `spans` what `shape` keeps whole where it shows within `clip`: each line of a text
/// (it may end between two of them), the control or the frame a piece of steelwork is of, and
/// the whole of any other shape no taller than `tallest`.
fn spans_of(shape: &Shape, clip: Rect, tallest: f32, spans: &mut Vec<Rect>) {
    let keep = |rect: Rect, spans: &mut Vec<Rect>| {
        if rect.is_finite() && rect.height() > 0.0 && rect.height() <= tallest && rect.intersects(clip) {
            spans.push(rect);
        }
    };
    match shape {
        Shape::Noop => {}
        Shape::Vec(shapes) => {
            for shape in shapes {
                spans_of(shape, clip, tallest, spans);
            }
        }
        Shape::Text(text) if text.angle == 0.0 => {
            for row in &text.galley.rows {
                keep(row.rect().translate(text.pos.to_vec2()), spans);
            }
        }
        Shape::Mesh(mesh) => keep(steel::made_for(mesh).unwrap_or_else(|| mesh.calc_bounds()), spans),
        shape => keep(shape.visual_bounding_rect(), spans),
    }
}

/// The stretches kept whole, in order down the screen, joined where they overlap (by more
/// than a pixel: a seam along a row's foot does not join it to the next).
fn merged(mut spans: Vec<Rangef>) -> Vec<Rangef> {
    spans.sort_by(|a, b| a.min.total_cmp(&b.min));
    let mut blocks: Vec<Rangef> = Vec::with_capacity(spans.len());
    for span in spans {
        match blocks.last_mut() {
            Some(last) if span.min < last.max - 1.0 => last.max = last.max.max(span.max),
            _ => blocks.push(span),
        }
    }
    blocks
}

/// The columns side by side that what is kept whole stands in, across `view` (each reaching
/// halfway to the next): their stretches across, joined where they overlap.
fn columns_of(spans: &[Rect], view: Rangef) -> Vec<Rangef> {
    let mut across: Vec<Rangef> = spans.iter().map(|r| r.x_range()).collect();
    across.sort_by(|a, b| a.min.total_cmp(&b.min));
    let mut columns: Vec<Rangef> = Vec::new();
    for x in across {
        match columns.last_mut() {
            Some(last) if x.min <= last.max + 1.0 => last.max = last.max.max(x.max),
            _ => columns.push(x),
        }
    }
    let n = columns.len();
    (0..n).map(|k| Rangef::new(if k == 0 { view.min } else { (columns[k - 1].max + columns[k].min) / 2.0 }, if k + 1 == n { view.max } else { (columns[k].max + columns[k + 1].min) / 2.0 })).collect()
}

/// The columns of the rows a foot at `foot` meets (as [`columns_of`]): what lies across them
/// elsewhere (a heading, a row of tiles above them) does not join them.
fn columns_met(spans: &[Rect], blocks: &[Rangef], foot: f32, view: Rangef) -> Vec<Rangef> {
    let met = blocks.iter().find(|b| b.min < foot - 1.0 && b.max > foot + 1.0);
    let near: Vec<Rect> = spans.iter().filter(|r| met.is_none_or(|b| r.y_range().intersects(*b))).copied().collect();
    columns_of(&near, view)
}

/// Where contents shown in `view` end when its foot would cut one of `blocks`: midway in the
/// gap above that one (at its top with nothing above it in sight). None: the foot cuts
/// nothing, or keeping the block whole would leave more than `limit` blank.
fn foot_of(blocks: &[Rangef], view: Rangef, limit: f32) -> Option<f32> {
    let i = blocks.iter().position(|b| b.min < view.max - 1.0 && b.max > view.max + 1.0)?;
    let cut = match i.checked_sub(1).map(|j| blocks[j]) {
        Some(above) if above.max >= view.min => (above.max + blocks[i].min) / 2.0,
        _ => blocks[i].min,
    };
    (cut > view.min + 1.0 && view.max - cut <= limit).then_some(cut)
}

/// How far an edge at `y` cutting one of `blocks` would go to clear it: (up, on), each to the
/// middle of the gap beyond it (the other gap's half where there is none in sight, as rows
/// are alike). None: it cuts none, or one taller than `limit`.
fn ease_off(blocks: &[Rangef], y: f32, limit: f32) -> Option<(f32, f32)> {
    let i = blocks.iter().position(|b| b.min < y - 1.0 && b.max > y + 1.0)?;
    let block = blocks[i];
    if block.span() > limit {
        return None;
    }
    let above = i.checked_sub(1).map(|j| (block.min - blocks[j].max) / 2.0);
    let below = blocks.get(i + 1).map(|b| (b.min - block.max) / 2.0);
    let (above, below) = (above.or(below).unwrap_or(0.0), below.or(above).unwrap_or(0.0));
    Some((y - block.min + above, block.max - y + below))
}

/// The height of a list whose rows come `stride` apart (a row and the gap after it, `gap`)
/// that shows only whole rows and is at most `room` high: its edge falls between two rows.
pub fn whole_rows(room: f32, stride: f32, gap: f32) -> f32 {
    let rows = ((room + gap) / stride).floor().max(1.0);
    rows * stride - gap
}

/// The height of a view onto lines of text `line` high under a margin of `lead`, at most
/// `room` high: its edge falls between two lines.
pub fn whole_lines(room: f32, line: f32, lead: f32) -> f32 {
    lead + ((room - lead) / line).floor().max(1.0) * line
}

/// Where a scroll bar's thumb is along its track (`track`), for a view `view` long onto
/// contents `content` long scrolled `offset` along them: egui's own reckoning, so the thumb
/// painted is the one dragged.
fn thumb(track: Rangef, view: f32, content: f32, offset: f32) -> Rangef {
    let from_content = |c: f32| emath::remap_clamp(c, 0.0..=content, track.min..=track.max);
    let length = (from_content(offset + view) - from_content(offset)).max(THUMB_MIN.min(track.span()));
    let start = emath::remap_clamp(offset, 0.0..=(content - view).max(0.0), track.min..=(track.max - length));
    Rangef::new(start, start + length)
}

/// The bar of each way the contents run past their area, and their fades (the foot's where
/// they end, `foot`, above a row the area's foot would cut; none where a `plate` stands there).
fn paint<R>(ui: &Ui, out: &ScrollAreaOutput<R>, behind: Behind, foot: Option<f32>, plate: bool) {
    let ctx = ui.ctx();
    // (Past their area this frame: egui shows the bar now, its response the lane it takes.)
    let bars: Vec<(usize, egui::Response)> =
        (0..2usize).filter(|&d| out.content_size[d] > out.inner_rect.size()[d].ceil()).filter_map(|d| ctx.read_response(out.id.with(d)).map(|bar| (d, bar))).collect();
    if bars.is_empty() {
        return;
    }
    // The contents' view: the area as it is shown, less the lanes.
    let mut view = out.inner_rect;
    for (d, bar) in &bars {
        if *d == 1 {
            view.max.x = bar.rect.min.x;
            view.max.y = view.max.y.min(bar.rect.max.y);
        } else {
            view.max.y = bar.rect.min.y;
            view.max.x = view.max.x.min(bar.rect.max.x);
        }
    }
    let painter = ui.painter();
    if bars.iter().any(|(d, _)| *d == 1) {
        let above = out.state.offset.y;
        let below = if plate { 0.0 } else { out.content_size.y - view.height() - above };
        let shown = Rect::from_min_max(view.min, pos2(view.max.x, foot.map_or(view.max.y, |f| f.min(view.max.y))));
        paint_fades(painter, shown, above, below, behind);
    }
    for (d, bar) in bars {
        // The bar runs along the view, in its lane.
        let (lane, track) = if d == 1 { (Rect::from_x_y_ranges(bar.rect.x_range(), view.y_range()), view.y_range()) } else { (Rect::from_x_y_ranges(view.x_range(), bar.rect.y_range()), view.x_range()) };
        let along = thumb(track, track.span(), out.content_size[d], out.state.offset[d]);
        let held = bar.dragged() || bar.is_pointer_button_down_on();
        let hot = ctx.animate_bool_with_time(out.id.with(("ta_ui::scroll::hot", d)), bar.hovered() || held, 0.12);
        paint_bar(painter, lane, along, d == 1, hot, held);
    }
}

/// A scroll bar: a steel rod down the middle of its lane, and the thumb on it, a thick sleeve
/// (lighter when `hot`, in green light while `held`).
fn paint_bar(painter: &Painter, lane: Rect, along: Rangef, vertical: bool, hot: f32, held: bool) {
    let mut works = Works::new(painter.ctx(), 0.74);
    let (from, to) = if vertical { (lane.center_top(), lane.center_bottom()) } else { (lane.left_center(), lane.right_center()) };
    works.tint(Color32::from_gray(150)).bar(from, to);
    let thumb = if vertical { Rect::from_x_y_ranges(lane.x_range(), along) } else { Rect::from_x_y_ranges(along, lane.y_range()) };
    works.tint(if held { Color32::from_rgb(150, 255, 140) } else { Color32::from_gray(emath::lerp(205.0..=255.0, hot).round() as u8) }).grip(thumb);
    painter.add(works.done());
}

/// The contents fading into what is behind them in `view`'s top `FADE` when `above` more lies
/// above it, and in its bottom when `below` more lies below (deeper the further it goes on).
fn paint_fades(painter: &Painter, view: Rect, above: f32, below: f32, behind: Behind) {
    if behind == Behind::Picture {
        return;
    }
    let size = FADE.min(view.height() / 4.0);
    if size < 2.0 {
        return;
    }
    for (more, top) in [(above, true), (below, false)] {
        if more <= 0.5 {
            continue;
        }
        // (Deeper as more comes into it, as egui's does, so it never jumps on.)
        let depth = FADE_DEPTH * (more / size).min(1.0);
        let band = if top { Rect::from_min_max(view.min, pos2(view.max.x, view.min.y + size)) } else { Rect::from_min_max(pos2(view.min.x, view.max.y - size), view.max) };
        // (How deep along the band's top and along its foot.)
        let (upper, lower) = if top { (depth, 0.0) } else { (0.0, depth) };
        match behind {
            Behind::Well => {
                painter.add(metal::vgrad(band, INSET.gamma_multiply(upper), INSET.gamma_multiply(lower)));
            }
            Behind::Fill(color) => {
                painter.add(metal::vgrad(band, color.gamma_multiply(upper), color.gamma_multiply(lower)));
            }
            // (A theme's panel art: its middle's colour.)
            Behind::Plate | Behind::Sheet => {
                let middle = crate::panel::art_middle().unwrap_or(PANEL);
                painter.add(metal::vgrad(band, middle.gamma_multiply(upper), middle.gamma_multiply(lower)));
            }
            Behind::Backdrop(base) => {
                // The backdrop again over the band, in strips more opaque towards the edge.
                const STRIPS: usize = 12;
                for k in 0..STRIPS {
                    let (t0, t1) = (k as f32 / STRIPS as f32, (k + 1) as f32 / STRIPS as f32);
                    let strip = Rect::from_min_max(pos2(band.min.x, emath::lerp(band.y_range(), t0)), pos2(band.max.x, emath::lerp(band.y_range(), t1)));
                    let alpha = emath::lerp(upper..=lower, (t0 + t1) / 2.0);
                    let mut layer = painter.with_clip_rect(strip);
                    layer.multiply_opacity(alpha);
                    layer.add(metal::backdrop(painter.ctx(), strip, base));
                }
            }
            Behind::Hall => crate::hall::veil(painter, band, upper, lower),
            Behind::Picture => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::Pos2;

    use super::*;

    #[test]
    fn keyboard_pages_clamp_and_reach_both_ends() {
        let view = egui::vec2(300.0, 200.0);
        let max = egui::vec2(100.0, 700.0);
        let zero = egui::Vec2::ZERO;
        assert_eq!(keyboard_offset(Key::PageDown, zero, max, view), egui::vec2(0.0, 170.0));
        assert_eq!(keyboard_offset(Key::PageUp, zero, max, view), zero);
        assert_eq!(keyboard_offset(Key::End, zero, max, view), max);
        assert_eq!(keyboard_offset(Key::PageDown, max, max, view), max);
        assert_eq!(keyboard_offset(Key::Home, max, max, view), zero);
        assert_eq!(keyboard_offset(Key::ArrowLeft, max, max, view), egui::vec2(68.0, 700.0));
    }

    #[test]
    fn only_the_focused_scroll_viewport_consumes_paging_keys() {
        let ctx = egui::Context::default();
        let mut id: Option<Id> = None;
        let mut run = |events: Vec<egui::Event>, focused: bool| {
            if let Some(id) = id {
                ctx.memory_mut(|m| if focused { m.request_focus(id.with("keyboard")); } else { m.surrender_focus(id.with("keyboard")); });
            }
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 240.0))), events, ..Default::default() };
            let mut offset = 0.0;
            let mut key_left = false;
            ctx.run_ui(raw, |ui| {
                let out = show(ui, ScrollArea::vertical().id_salt("test_keyboard").max_height(180.0), Behind::Picture, |ui| {
                    ui.set_min_height(900.0);
                });
                id = Some(out.id);
                offset = egui::scroll_area::State::load(ui.ctx(), out.id).unwrap().offset.y;
                key_left = ui.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { key: Key::PageDown, .. })));
            }).drop_without_applying_deltas();
            (offset, key_left)
        };
        let key = || vec![egui::Event::Key { key: Key::PageDown, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
        run(vec![], false);
        let (offset, left) = run(key(), false);
        assert_eq!(offset, 0.0);
        assert!(left, "unfocused scroll areas must leave keys for the game or another control");
        let (offset, left) = run(key(), true);
        assert!(offset > 100.0, "focused viewport should page down: {offset}");
        assert!(!left);
    }

    /// What fills a scroll area's room to the last of it has no bar, wherever the area stands and at every scale of
    /// the interface. (egui rounds the contents' edges to whole pixels: they were given up to one more than is seen of
    /// them, and had a bar with nothing to scroll.)
    #[test]
    fn contents_that_fill_their_room_have_no_bar() {
        let ctx = egui::Context::default();
        let mut wrong = Vec::new();
        for scale in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.4] {
            for (top, height) in (0..12).flat_map(|top| (0..12).map(move |height| (top as f32 / 12.0, 180.0 + height as f32 / 12.0))) {
                let (mut given, mut foot, mut seen) = (0.0, 0.0, 0.0);
                for _ in 0..3 {
                    let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 240.0))), ..Default::default() };
                    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
                    ctx.run_ui(raw, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(top);
                        let area = ScrollArea::vertical().id_salt(("full", scale.to_bits(), top.to_bits(), height.to_bits())).max_height(height).auto_shrink([false, false]);
                        let out = show(ui, area, Behind::Plate, |ui| {
                            given = ui.available_width();
                            ui.allocate_space(egui::vec2(ui.available_width(), 31.0));
                            ui.allocate_space(ui.available_size()).1.bottom()
                        });
                        (foot, seen) = (out.inner, out.inner_rect.bottom());
                    }).drop_without_applying_deltas();
                }
                if given < 320.0 - LANE * 0.5 || (foot - seen).abs() > 1.0 / scale + 0.1 {
                    wrong.push((scale, top, height, given, foot - seen));
                }
            }
        }
        assert!(wrong.is_empty(), "{} with a bar, or not filled: {:?}", wrong.len(), &wrong[..wrong.len().min(6)]);
    }

    /// The arrows scroll the view that has the focus, which keeps it until there is no more to see that
    /// way: then they go on to the next control. (egui went on with the first.)
    #[test]
    fn the_arrows_scroll_to_the_end_before_they_go_on() {
        let ctx = egui::Context::default();
        let run = |key: Option<Key>| {
            let events = key.map(|key| [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE })).into_iter().flatten().collect();
            let mut now = None;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 240.0))), events, ..Default::default() };
            ctx.run_ui(raw, |ui| {
                let out = show(ui, ScrollArea::vertical().id_salt("told").max_height(100.0), Behind::Well, |ui| {
                    ui.set_width(200.0);
                    ui.allocate_space(egui::vec2(200.0, 200.0));
                });
                let after = ui.button("On");
                now = Some((out.id.with("keyboard"), out.state.offset.y, after.has_focus()));
            }).drop_without_applying_deltas();
            now.unwrap()
        };
        let view = run(None).0;
        ctx.memory_mut(|m| m.request_focus(view));
        run(None);
        run(None);
        for down in [32.0, 64.0, 96.0, 100.0] {
            run(Some(Key::ArrowDown));
            let (_, at, after) = run(None);
            assert!((at - down).abs() < 1.0 && !after && ctx.memory(|m| m.has_focus(view)), "{at} for {down}");
        }
        run(Some(Key::ArrowDown));
        assert!(run(None).2, "the end was in view: on to the button under it");
    }

    /// Of a list, or a page of settings, up and down go in to the last or the first control in sight:
    /// all of it is seen along them. A text is scrolled through first, whatever there is to press at
    /// its head and its foot, and then they are reached.
    #[test]
    fn the_arrows_go_in_among_a_lists_controls_and_read_a_text_first() {
        /// The number of the button with the focus after `key`, those in sight, the view, and where it is
        /// scrolled to: buttons 30 high with `between` points of text from each to the next.
        fn run(ctx: &egui::Context, key: Option<Key>, buttons: usize, between: f32) -> (Option<usize>, Vec<usize>, Id, f32) {
            let mut events = key.map(|key| crate::pad::tap(key, Modifiers::NONE).to_vec());
            let mut now = None;
            for _ in 0..3 {
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 300.0))), events: events.take().unwrap_or_default(), ..Default::default() };
                ctx.run_ui(raw, |ui| {
                    let mut all = Vec::new();
                    let out = show(ui, ScrollArea::vertical().id_salt(buttons).max_height(200.0), Behind::Well, |ui| {
                        ui.set_width(200.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for k in 0..buttons {
                            if k > 0 {
                                ui.allocate_space(egui::vec2(200.0, between));
                            }
                            all.push(ui.add_sized([120.0, 30.0], egui::Button::new(k.to_string())));
                        }
                    });
                    let focused = all.iter().position(|b| b.has_focus());
                    let shown = (0..all.len()).filter(|&k| out.inner_rect.contains(all[k].rect.center())).collect();
                    now = Some((focused, shown, out.id.with("keyboard"), out.state.offset.y));
                })
                .drop_without_applying_deltas();
            }
            now.unwrap()
        }
        let ctx = egui::Context::default();
        let on_the_view = |ctx: &egui::Context, buttons: usize, between: f32| {
            let view = run(ctx, None, buttons, between).2;
            ctx.memory_mut(|m| m.request_focus(view));
            run(ctx, None, buttons, between);
            view
        };
        // A page of settings: 20 of them, 20 points apart.
        on_the_view(&ctx, 20, 20.0);
        assert_eq!(run(&ctx, Some(Key::ArrowDown), 20, 20.0).0, Some(0));
        assert_eq!(run(&ctx, Some(Key::ArrowDown), 20, 20.0).0, Some(1), "and on along them");
        on_the_view(&ctx, 20, 20.0);
        let (focused, shown, _, _) = run(&ctx, Some(Key::PageDown), 20, 20.0);
        assert!(focused.is_none() && shown[0] > 1, "{focused:?} {shown:?}");
        assert_eq!(run(&ctx, Some(Key::ArrowUp), 20, 20.0).0, shown.last().copied(), "the last in sight");
        on_the_view(&ctx, 20, 20.0);
        let shown = run(&ctx, None, 20, 20.0).1;
        assert_eq!(run(&ctx, Some(Key::ArrowDown), 20, 20.0).0, shown.first().copied(), "the first in sight");

        // A text of 340 points with a button at its head and one at its foot, seen 200 at a time.
        let ctx = egui::Context::default();
        let view = on_the_view(&ctx, 2, 340.0);
        for _ in 0..7 {
            let (focused, _, _, at) = run(&ctx, Some(Key::ArrowDown), 2, 340.0);
            assert!(focused.is_none() && at > 0.0 && ctx.memory(|m| m.has_focus(view)), "it is read: {focused:?} at {at}");
        }
        assert_eq!(run(&ctx, None, 2, 340.0).3, 200.0, "to its end");
        assert_eq!(run(&ctx, Some(Key::ArrowDown), 2, 340.0).0, Some(1), "then what is there to press");
        on_the_view(&ctx, 2, 340.0);
        for _ in 0..7 {
            assert_eq!(run(&ctx, Some(Key::ArrowUp), 2, 340.0).0, None);
        }
        assert_eq!((run(&ctx, None, 2, 340.0).3, run(&ctx, Some(Key::ArrowUp), 2, 340.0).0), (0.0, Some(0)));
    }

    /// A long list that draws only the rows in sight, laid out by itself, is a list to the arrows: from
    /// what stands over it they go to its first row in sight, and from the list as a whole (Tab goes
    /// there too). It was taken for a text, for all the rows it left out, and a press of Down scrolled
    /// it by less than a row, back to where it settled.
    #[test]
    fn the_arrows_go_in_among_the_rows_a_list_draws() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::pad::keep_focus(&ctx);
        let (over, row) = (Id::new("over the list"), |k: usize| Id::new(("a row", k)));
        // What has the focus after `key`, and the list as a whole.
        let run = |key: Option<Key>| {
            let mut whole = Id::NULL;
            for frame in 0..4 {
                let events = key.filter(|_| frame == 0).map(|key| crate::pad::tap(key, Modifiers::NONE).to_vec()).unwrap_or_default();
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 300.0))), events, ..Default::default() };
                ctx.run_ui(raw, |ui| {
                    ui.interact(Rect::from_min_size(pos2(40.0, 4.0), egui::vec2(60.0, 24.0)), over, Sense::click());
                    ui.add_space(40.0);
                    let out = show_list(ui, ScrollArea::vertical().max_height(200.0), Behind::Well, 0.0, |ui| {
                        let (top, clip) = (ui.max_rect().top(), ui.clip_rect());
                        ui.set_height(60.0 * 80.0);
                        for k in (0..60).filter(|k| (clip.top() - 80.0..clip.bottom() + 80.0).contains(&(top + *k as f32 * 80.0))) {
                            ui.interact(Rect::from_min_size(pos2(8.0, top + k as f32 * 80.0), egui::vec2(120.0, 76.0)), row(k), Sense::click());
                        }
                    });
                    whole = out.id.with("keyboard");
                })
                .drop_without_applying_deltas();
            }
            (ctx.memory(|m| m.focused()), whole)
        };
        run(None);
        ctx.memory_mut(|m| m.request_focus(over));
        assert_eq!(run(None).0, Some(over));
        let (first, whole) = run(Some(Key::ArrowDown));
        assert_eq!(first, Some(row(0)), "from over it, to its first row");
        ctx.memory_mut(|m| m.request_focus(whole));
        run(None);
        assert_eq!(run(Some(Key::ArrowDown)).0, Some(row(0)), "from the list as a whole too");
    }

    #[test]
    fn focusing_an_offscreen_native_text_field_reveals_it() {
        let ctx = egui::Context::default();
        let field = Id::new("offscreen_search");
        let mut text = String::new();
        let mut scroll = None;
        let mut offset = 0.0;
        for frame in 0..4 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 240.0))), ..Default::default() };
            ctx.run_ui(raw, |ui| {
                if frame == 2 {
                    // As SettingsView handles Ctrl+F, during the pass before drawing.
                    ui.memory_mut(|m| m.request_focus(field));
                }
                let out = show(ui, ScrollArea::vertical().id_salt("native_focus").max_height(180.0), Behind::Picture, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut text).id(field));
                    ui.set_min_height(900.0);
                });
                scroll = Some(out.id);
                offset = out.state.offset.y;
            }).drop_without_applying_deltas();
            if frame == 0 {
                let id = scroll.unwrap();
                let mut state = egui::scroll_area::State::load(&ctx, id).unwrap();
                state.offset.y = 600.0;
                state.store(&ctx, id);
            }
            if frame == 1 {
                assert!(offset >= 600.0);
            }
        }
        assert!(offset < 1.0, "newly focused search must return into view: {offset}");
    }

    /// The arrows bring what they go to into view, down a list and up it again, as Tab does: the list no
    /// further than it takes. (The focus went on out of sight.)
    #[test]
    fn an_arrow_brings_what_it_goes_to_into_view() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::pad::keep_focus(&ctx);
        let mut offset = 0.0;
        // Which of twenty buttons has the focus after `key`, and whether all of it is in sight.
        let mut go = |key: Key| {
            let mut now = None;
            for frame in 0..4 {
                let events = if frame == 0 { crate::pad::tap(key, Modifiers::NONE).to_vec() } else { Vec::new() };
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 300.0))), events, ..Default::default() };
                ctx.run_ui(raw, |ui| {
                    let out = show(ui, ScrollArea::vertical().id_salt("arrows").max_height(200.0), Behind::Well, |ui| {
                        // (Every other one egui's own.)
                        let label = "ROW";
                        (0..20).map(|k| if k % 2 == 0 { ui.add(crate::widgets::ActionButton::secondary(label).size(120.0, 30.0)) } else { ui.add_sized([120.0, 30.0], egui::Button::new("row")) }).collect::<Vec<_>>()
                    });
                    now = out.inner.iter().position(|b| b.has_focus()).map(|k| (k, out.inner_rect.contains_rect(out.inner[k].rect), out.state.offset.y - offset));
                    offset = out.state.offset.y;
                })
                .drop_without_applying_deltas();
            }
            now
        };
        assert!(matches!(go(Key::Tab), Some((0, true, _))));
        for (key, row) in (1..20).map(|row| (Key::ArrowDown, row)).chain((0..19).rev().map(|row| (Key::ArrowUp, row))) {
            let (at, whole, by) = go(key).expect("a button has the focus");
            assert_eq!((at, whole), (row, true), "{key:?}");
            assert!(by.abs() < 80.0, "{key:?} to {row}: {by} further");
        }
    }

    /// The room put under a long list, for its last rows to stand whole at its end, goes once what the
    /// area shows next fits it (a search with few finds, another tab): it kept a bar beside contents that
    /// had nothing more to show.
    #[test]
    fn the_room_under_a_list_goes_once_its_contents_fit() {
        let ctx = egui::Context::default();
        let mut id: Option<Id> = None;
        // (A frame of blocks as high as `rows` in an area 170 high: how high its contents are, with the
        // room under them, and how far they are scrolled.)
        let mut frame = |rows: &[f32], scrolled: Option<f32>| {
            if let (Some(offset), Some(id)) = (scrolled, id) {
                let mut state = egui::scroll_area::State::load(&ctx, id).unwrap();
                state.offset.y = offset;
                state.store(&ctx, id);
            }
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 240.0))), ..Default::default() };
            let mut seen = (0.0, 0.0);
            ctx.run_ui(raw, |ui| {
                let out = show(ui, ScrollArea::vertical().id_salt("shrinking").max_height(170.0).auto_shrink([false, false]), Behind::Plate, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for &height in rows {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(200.0, height), egui::Sense::hover());
                        ui.painter().rect_filled(rect.shrink(1.0), 0.0, Color32::GRAY);
                    }
                });
                id = Some(out.id);
                seen = (out.content_size.y, out.state.offset.y);
            }).drop_without_applying_deltas();
            seen
        };
        let mut last = |rows: &[f32], scrolled: Option<f32>| {
            frame(rows, scrolled);
            (0..4).map(|_| frame(rows, None)).last().unwrap()
        };
        last(&[40.0; 8], None);
        let (height, _) = last(&[40.0; 8], Some(1000.0));
        assert!(height > 320.0, "room under the list, its last rows whole at its end: {height}");
        assert_eq!(last(&[165.0], None), (165.0, 0.0), "all of it in view: no room under it, nowhere to scroll");
    }


    /// Wherever the keys go in a list of cards, down it and up again, the one they are on is in sight
    /// whole, its ring with it, once the list is still.
    #[test]
    fn the_card_with_the_focus_is_never_left_out_at_an_edge() {
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frame = |focus: Option<usize>| {
            time += 1.0 / 60.0;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 400.0))), time: Some(time), ..Default::default() };
            let output = ctx.run_ui(raw, |ui| {
                show(ui, ScrollArea::vertical().id_salt("cards").max_height(331.0), Behind::Plate, |ui| {
                    egui::Frame::new().inner_margin(8.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        for k in 0..24 {
                            let (rect, card) = ui.allocate_exact_size(egui::vec2(300.0, 78.0), Sense::click());
                            if focus == Some(k) {
                                card.request_focus();
                            }
                            crate::widgets::reveal_focus(ui, &card);
                            ui.painter().rect_filled(rect, 4.0, PANEL);
                            crate::widgets::focus_ring(ui, &card, rect);
                        }
                    });
                });
            });
            let ring = output.shapes.iter().find_map(|c| match &c.shape {
                Shape::Rect(r) if r.stroke.color == LIVE_BRIGHT && r.rect.width() > 200.0 => Some((r.visual_bounding_rect(), c.clip_rect)),
                _ => None,
            });
            output.drop_without_applying_deltas();
            ring
        };
        frame(None);
        for k in (0..24).chain((0..23).rev()) {
            frame(Some(k));
            let shown = (0..40).map(|_| frame(None)).last().unwrap();
            let (ring, clip) = shown.unwrap_or_else(|| panic!("card {k}: no ring"));
            assert!(clip.expand(1.0).contains_rect(ring), "card {k}: its ring {ring:?} is cut off at {clip:?}");
        }
    }

    /// Nor a card with the focus on a box in it, far smaller: the list goes on by the card, not by the
    /// box alone, wherever it stood, and the card is there to be ticked. (It has a plate only then, and
    /// the list, cutting it by a few points at its foot, left it out as it was ticked.) In a view with
    /// room for four, and for one.
    #[test]
    fn a_card_is_in_sight_with_the_focus_on_a_box_in_it() {
        for view in [331.0, 88.0] {
            a_card_is_in_sight_in(view);
        }
    }

    fn a_card_is_in_sight_in(view: f32) {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut time = 0.0;
        let mut id = None;
        let mut frame = |focus: Option<usize>, scrolled: Option<f32>, ticked: Option<usize>| {
            time += 1.0 / 60.0;
            if let (Some(offset), Some(id)) = (scrolled, id) {
                let mut state = egui::scroll_area::State::load(&ctx, id).unwrap();
                state.offset.y = offset;
                state.store(&ctx, id);
            }
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 400.0))), time: Some(time), ..Default::default() };
            let output = ctx.run_ui(raw, |ui| {
                let out = show(ui, ScrollArea::vertical().id_salt("boxes").max_height(view), Behind::Plate, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for k in 0..24 {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(300.0, 78.0), Sense::hover());
                        keep_together(ui, rect);
                        let boxed = ui.interact(Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), egui::vec2(18.0, 18.0)), Id::new(("box", k)), Sense::click());
                        if focus == Some(k) {
                            boxed.request_focus();
                        }
                        if ticked == Some(k) {
                            ui.painter().rect_filled(rect, 0.0, Color32::GREEN);
                        }
                    }
                });
                id = Some(out.id);
            });
            let plate = output.shapes.iter().find_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == Color32::GREEN => Some((r.rect, c.clip_rect)),
                _ => None,
            });
            output.drop_without_applying_deltas();
            plate
        };
        frame(None, None, None);
        for (k, from) in (0..24).map(|k| (k, None)).chain((0..23).rev().map(|k| (k, None))).chain((0..40).map(|n| (9, Some(400.0 + 11.0 * n as f32)))) {
            ctx.memory_mut(|m| if let Some(on) = m.focused() { m.surrender_focus(on) });
            frame(None, from, None);
            frame(Some(k), None, None);
            for _ in 0..40 {
                frame(None, None, None);
            }
            let (card, clip) = (0..40).map(|_| frame(None, None, Some(k))).last().flatten().unwrap();
            assert!(clip.expand(1.0).contains_rect(card), "a view of {view}: card {k} from {from:?}: {card:?} is cut off at {clip:?}");
        }
    }

    /// Nor in a list in an area that scrolls too (a dialog's tab in a low window): that one goes where the
    /// card is seen, with words after the list or none. (It left the card out at its foot, or stayed where
    /// it was: until the list had gone on, the card was past the end of all there is.)
    #[test]
    fn a_card_is_in_sight_in_a_list_within_another_area() {
        for (list, after) in [(84.0, 0), (84.0, 6), (168.0, 0), (168.0, 6)] {
            for view in (0..6).map(|n| 160.0 + 19.0 * n as f32).filter(|view| *view >= list) {
                let ctx = egui::Context::default();
                crate::theme::install(&ctx);
                let mut time = 0.0;
                let mut frame = |focus: Option<usize>, ticked: Option<usize>| {
                    time += 1.0 / 60.0;
                    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 400.0))), time: Some(time), ..Default::default() };
                    let output = ctx.run_ui(raw, |ui| {
                        let area = |salt: &str, height: f32| ScrollArea::vertical().id_salt(salt).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
                        show(ui, area("tab", view), Behind::Plate, |ui| {
                            for n in 0..6 {
                                ui.label(format!("over it {n}"));
                            }
                            show_list(ui, area("list", list), Behind::Plate, 0.0, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                for k in 0..10 {
                                    let (rect, _) = ui.allocate_exact_size(egui::vec2(300.0, 78.0), Sense::hover());
                                    keep_together(ui, rect);
                                    let boxed = ui.interact(Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), egui::vec2(18.0, 18.0)), Id::new(("box", k)), Sense::click());
                                    if focus == Some(k) {
                                        boxed.request_focus();
                                    }
                                    if ticked == Some(k) {
                                        ui.painter().rect_filled(rect, 0.0, Color32::GREEN);
                                    }
                                }
                            });
                            for n in 0..after {
                                ui.label(format!("after it {n}"));
                            }
                        });
                    });
                    let plate = output.shapes.iter().find_map(|c| match &c.shape {
                        Shape::Rect(r) if r.fill == Color32::GREEN => Some((r.rect, c.clip_rect)),
                        _ => None,
                    });
                    output.drop_without_applying_deltas();
                    plate
                };
                frame(None, None);
                for k in (0..10).chain((0..9).rev()) {
                    frame(Some(k), None);
                    for _ in 0..30 {
                        frame(None, None);
                    }
                    let (card, clip) = (0..4).map(|_| frame(None, Some(k))).last().flatten().unwrap();
                    assert!(clip.expand(1.0).contains_rect(card), "a list {list} high in {view}, {after} lines after it: card {k}, {card:?}, is cut off at {clip:?}");
                }
            }
        }
    }

    /// The arrows bring all of the card into view that the box they go to is in, down the list and up it again:
    /// with the box alone in sight the list, settling, left the card out that its foot cut, and the player's
    /// place with it.
    #[test]
    fn an_arrow_brings_the_card_it_goes_to_whole() {
        for view in [331.0, 88.0] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            crate::pad::keep_focus(&ctx);
            let mut time = 0.0;
            // The box that has the focus once the list has settled, its card and the view.
            let mut go = |key: Option<Key>| {
                let mut now = None;
                for frame in 0..40 {
                    time += 1.0 / 60.0;
                    let events = key.filter(|_| frame == 0).map(|key| crate::pad::tap(key, Modifiers::NONE).to_vec()).unwrap_or_default();
                    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 400.0))), time: Some(time), events, ..Default::default() };
                    ctx.run_ui(raw, |ui| {
                        let out = show(ui, ScrollArea::vertical().id_salt("boxes").max_height(view), Behind::Plate, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            let mut on = None;
                            for k in 0..24 {
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(300.0, 78.0), Sense::hover());
                                keep_together(ui, rect);
                                let boxed = ui.interact(Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), egui::vec2(18.0, 18.0)), Id::new(("box", k)), Sense::click());
                                if boxed.has_focus() { on = Some((k, rect)); }
                            }
                            on
                        });
                        now = out.inner.map(|(k, card)| (k, card, out.inner_rect));
                    })
                    .drop_without_applying_deltas();
                }
                now
            };
            go(None);
            ctx.memory_mut(|m| m.request_focus(Id::new(("box", 0))));
            go(None);
            for (key, k) in (1..24).map(|k| (Key::ArrowDown, k)).chain((0..23).rev().map(|k| (Key::ArrowUp, k))) {
                let (at, card, seen) = go(Some(key)).expect("a box has the focus");
                assert_eq!(at, k, "a view of {view}: {key:?}");
                assert!(seen.expand(1.0).contains_rect(card), "a view of {view}: {key:?} to card {k}: {card:?} is cut off at {seen:?}");
            }
        }
    }

    /// Nor is the last row, which the list ends with: there is no room under it for the ring to go on,
    /// so the ring is drawn within the view, and the row is no less whole for having it. The first the
    /// same.
    #[test]
    fn the_last_row_shows_with_the_focus_on_it() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let mut time = 0.0;
        let mut frame = |focus: Option<usize>| {
            time += 1.0 / 60.0;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 400.0))), time: Some(time), ..Default::default() };
            let mut view = Rect::NOTHING;
            let output = ctx.run_ui(raw, |ui| {
                let area = ScrollArea::vertical().id_salt("rows").max_height(300.0).min_scrolled_height(300.0).auto_shrink([false, false]);
                view = show(ui, area, Behind::Well, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for k in 0..13 {
                        let (rect, row) = ui.allocate_exact_size(egui::vec2(300.0, 48.0), Sense::click());
                        if focus == Some(k) {
                            row.request_focus();
                        }
                        crate::widgets::reveal_focus(ui, &row);
                        ui.painter().rect_filled(rect.shrink2(egui::vec2(0.0, 4.0)), 0.0, Color32::from_rgb(1, 2, k as u8));
                        crate::widgets::focus_ring(ui, &row, rect.shrink(4.0));
                    }
                }).inner_rect;
            });
            let seen = |on: &dyn Fn(&egui::epaint::RectShape) -> bool| {
                output.shapes.iter().find_map(|c| match &c.shape {
                    Shape::Rect(r) if on(r) => Some((r.visual_bounding_rect(), c.clip_rect)),
                    _ => None,
                })
            };
            let ring = seen(&|r| r.stroke.color == LIVE_BRIGHT && r.rect.width() > 200.0);
            let rows: Vec<_> = (0..13).map(|k| seen(&|r: &egui::epaint::RectShape| r.fill == Color32::from_rgb(1, 2, k))).collect();
            output.drop_without_applying_deltas();
            (ring, rows, view)
        };
        frame(None);
        for k in [12, 11, 0, 12] {
            frame(Some(k));
            let (ring, rows, view) = (0..40).map(|_| frame(None)).last().unwrap();
            let (ring, clip) = ring.unwrap_or_else(|| panic!("row {k}: no ring"));
            assert!(clip.expand(0.1).contains_rect(ring) && view.expand(0.1).contains_rect(ring), "row {k}: its ring {ring:?} is cut off at {clip:?} in {view:?}");
            let (row, clip) = rows[k].unwrap_or_else(|| panic!("row {k}: not drawn"));
            assert!(clip.expand(0.1).contains_rect(row), "row {k}: {row:?} is left out at {clip:?}");
        }
    }

    /// The arrow keys going down a list of forty rows, 28 high and 1 apart, and up it again, `bring`
    /// bringing the row they are on into sight: the list goes down and never back, then up and only up,
    /// and that row is in sight once it is still. Where it stood after each step. `view`: how much of it
    /// shows; `heading`: the share of its width and the height of what comes before every fifteenth row;
    /// `frames`: how quickly the keys are struck; `touch`: on a computer whose touch screen was used.
    fn stepped(bring: fn(&Ui, &egui::Response), view: f32, heading: egui::Vec2, frames: usize, scale: f32, touch: bool) -> Vec<f32> {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let mut time = 0.0;
        // (A finger put to the screen once, beside the list.)
        let mut touches: Vec<egui::Event> = [egui::TouchPhase::Start, egui::TouchPhase::End]
            .into_iter()
            .filter(|_| touch)
            .map(|phase| egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: pos2(400.0, 580.0), force: None })
            .collect();
        let mut frame = |reveal: Option<usize>, chosen: usize| {
            time += 1.0 / 60.0;
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 600.0))), time: Some(time), events: std::mem::take(&mut touches), ..Default::default() };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
            let (mut offset, mut seen) = (0.0, false);
            ctx.run_ui(raw, |ui| {
                let area = ScrollArea::vertical().id_salt("steps").max_height(view).min_scrolled_height(view).auto_shrink([false, false]);
                let out = show(ui, area, Behind::Well, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut at = Rect::NOTHING;
                    for k in 0..40 {
                        if k % 15 == 0 {
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width() * heading.x, heading.y), Sense::hover());
                            ui.painter().rect_filled(rect, 0.0, PANEL);
                        }
                        let (rect, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), Sense::click());
                        ui.painter().rect_filled(rect, 0.0, PANEL);
                        if reveal == Some(k) {
                            bring(ui, &row);
                        }
                        if k == chosen {
                            at = rect;
                        }
                    }
                    at
                });
                offset = out.state.offset.y;
                seen = out.inner_rect.expand(1.0).contains_rect(out.inner);
            })
            .drop_without_applying_deltas();
            (offset, seen)
        };
        for _ in 0..30 {
            frame(None, 0);
        }
        let mut last = frame(None, 0).0;
        let mut stops = Vec::new();
        for (k, way) in (1..40).map(|k| (k, 1.0)).chain((0..39).rev().map(|k| (k, -1.0))) {
            let mut seen = false;
            // (Still before it turns round, and at its end.)
            let frames = if k == 39 || k == 0 { 45 } else { frames };
            for f in 0..frames {
                let offset;
                (offset, seen) = frame((f == 0).then_some(k), k);
                assert!((offset - last) * way > -0.6, "a view of {view}, headings {heading}, row {k}: went back from {last} to {offset}");
                last = offset;
            }
            assert!(seen || frames < 45, "a view of {view}, headings {heading}: row {k} is out of sight at {last}");
            stops.push(last);
        }
        stops
    }

    /// The arrow keys going down a list move it down and never back, and up only up, whether the view
    /// holds an odd or an even number of rows and whatever rows come between (a heading of another
    /// height), and however quickly they are struck; the row they are on is in sight once the list is
    /// still. On a computer with a touch screen it goes the same way, at any scaling.
    #[test]
    fn stepping_through_a_list_never_moves_it_back() {
        for (rows_in_view, heading, frames) in [(8, 28.0, 45), (9, 28.0, 45), (8, 17.0, 45), (9, 17.0, 45), (8, 28.0, 4), (9, 28.0, 4)] {
            stepped(centre_row, rows_in_view as f32 * 29.0 - 1.0, egui::vec2(1.0, heading), frames, 1.0, false);
        }
        let [without, with] = [false, true].map(|touch| stepped(centre_row, 8.0 * 29.0 - 1.0, egui::vec2(1.0, 28.0), 45, 1.5, touch));
        assert_eq!(without, with, "where the list stops at each step, without a touch screen and with one");
    }

    /// A list that only follows the keys (the unit pages') goes on a row at a time, and never back,
    /// whatever share of a row its view ends with: it ran on past the row and came back at every step,
    /// and going up went on two rows at every other one. The first row is in sight with its heading.
    #[test]
    fn a_list_follows_the_keys_a_row_at_a_time() {
        for (view, frames, scale) in [(8.0, 45, 1.0), (8.25, 45, 1.0), (8.6, 45, 1.25), (8.6, 4, 1.0), (13.4, 45, 1.5)] {
            let stops = stepped(reveal_row, view * 29.0 - 1.0, egui::vec2(0.4, 17.0), frames, scale, false);
            let steps: Vec<f32> = stops.windows(2).map(|s| (s[1] - s[0]).abs()).collect();
            // (Farther only for a heading: two of them come in at the foot and go out at the top on the
            // way down, and come in there on the way up.)
            let far = steps.iter().filter(|step| **step > 29.6).count();
            assert!(frames < 45 || far <= 6, "a view of {view} rows: more than a row at {far} steps, {steps:?}");
            assert_eq!(stops.last(), Some(&0.0), "a view of {view} rows");
        }
    }

    /// An arrow takes a list of rows without controls on by one of them and back by one, tall or low, and
    /// Page Down never comes back: an arrow is less than half a tall row, and the list settled on the row
    /// it came from (COMMANDERS).
    #[test]
    fn an_arrow_takes_a_list_on_by_a_row_however_tall() {
        for (row, gap) in [(74.0, 0.0), (70.0, 4.0), (110.0, 6.0), (28.0, 0.0)] {
            let ctx = egui::Context::default();
            let mut time = 0.0;
            let mut settled = |key: Option<Key>| {
                let mut offset = 0.0;
                for frame in 0..60 {
                    time += 1.0 / 60.0;
                    let pressed = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
                    let events = key.filter(|_| frame == 0).map(pressed).into_iter().collect();
                    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 600.0))), time: Some(time), events, ..Default::default() };
                    ctx.run_ui(raw, |ui| {
                        let area = ScrollArea::vertical().id_salt("tall").max_height(300.0).auto_shrink([false, false]);
                        let out = show(ui, area, Behind::Well, |ui| {
                            ui.spacing_mut().item_spacing.y = gap;
                            for _ in 0..30 {
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row), Sense::hover());
                                ui.painter().rect_filled(rect, 0.0, PANEL);
                            }
                        });
                        offset = out.state.offset.y;
                    })
                    .drop_without_applying_deltas();
                }
                offset
            };
            settled(None);
            assert_eq!(settled(Some(Key::Tab)), 0.0);
            // (Its edge rests in the middle of the gap over a row.)
            let at = |rows: f32| if rows == 0.0 { 0.0 } else { rows * (row + gap) - gap / 2.0 };
            for (key, rows) in [(Key::ArrowDown, 1.0), (Key::ArrowDown, 2.0), (Key::ArrowDown, 3.0), (Key::ArrowUp, 2.0), (Key::ArrowUp, 1.0), (Key::ArrowUp, 0.0)] {
                let offset = settled(Some(key));
                assert!((offset - at(rows)).abs() < 1.0, "rows {row} high, {gap} apart, {key:?} to row {rows}: {offset}, not {}", at(rows));
            }
            let paged = settled(Some(Key::PageDown));
            assert!(paged > at(1.0) && settled(None) == paged, "{paged}");
        }
    }

    #[test]
    fn whole_rows_end_between_two_rows() {
        // Rows 28 high, 1 apart: 15 of them take 15 * 29 - 1.
        assert_eq!(whole_rows(440.0, 29.0, 1.0), 434.0);
        assert_eq!(whole_rows(434.0, 29.0, 1.0), 434.0);
        assert_eq!(whole_rows(433.0, 29.0, 1.0), 405.0);
        assert_eq!(whole_rows(10.0, 29.0, 1.0), 28.0, "one row at least");
        assert_eq!(whole_lines(100.0, 20.0, 8.0), 88.0);
    }

    #[test]
    fn rows_of_any_height_stay_whole_at_the_edges() {
        let r = Rangef::new;
        // Lines of text with gaps between them, a shape overlapping one by two pixels (joined
        // to it), and a seam touching another (not joined).
        let blocks = merged(vec![r(6.0, 22.0), r(35.0, 51.0), r(64.0, 80.0), r(49.0, 53.0), r(79.5, 81.0)]);
        assert_eq!(blocks, vec![r(6.0, 22.0), r(35.0, 53.0), r(64.0, 80.0), r(79.5, 81.0)]);
        // A foot through the third ends midway in the gap above it.
        assert_eq!(foot_of(&blocks, r(0.0, 70.0), 40.0), Some(58.5));
        // A foot in a gap cuts nothing; nor does one that would leave too much blank.
        assert_eq!(foot_of(&blocks, r(0.0, 60.0), 40.0), None);
        assert_eq!(foot_of(&blocks, r(0.0, 70.0), 5.0), None);
        // A top edge through the second eases up or on, to the middle of the gap beyond.
        let (up, on) = ease_off(&blocks, 40.0, 40.0).unwrap();
        assert_eq!((40.0 - up, 40.0 + on), (28.5, 58.5));
        assert_eq!(ease_off(&blocks, 30.0, 40.0), None);
        assert_eq!(ease_off(&blocks, 40.0, 10.0), None, "taller than the limit");
    }

    #[test]
    fn columns_side_by_side_reach_halfway_to_each_other() {
        let rect = |x0: f32, x1: f32| Rect::from_x_y_ranges(Rangef::new(x0, x1), Rangef::new(0.0, 10.0));
        // Two columns of rows (one row overlapping another in it), across a view 0..300.
        let columns = columns_of(&[rect(10.0, 100.0), rect(160.0, 290.0), rect(50.0, 120.0)], Rangef::new(0.0, 300.0));
        assert_eq!(columns, vec![Rangef::new(0.0, 140.0), Rangef::new(140.0, 300.0)]);
        // One plate across them joins them.
        assert_eq!(columns_of(&[rect(10.0, 100.0), rect(160.0, 290.0), rect(0.0, 300.0)], Rangef::new(0.0, 300.0)).len(), 1);
    }

    #[test]
    fn columns_are_those_of_the_rows_the_foot_meets() {
        let rect = |x: (f32, f32), y: (f32, f32)| Rect::from_x_y_ranges(Rangef::new(x.0, x.1), Rangef::new(y.0, y.1));
        // A row of tiles across the view, and two columns of rows under it, out of step.
        let spans = [
            rect((100.0, 500.0), (0.0, 60.0)),
            rect((0.0, 280.0), (80.0, 100.0)),
            rect((0.0, 280.0), (110.0, 130.0)),
            rect((0.0, 280.0), (140.0, 160.0)),
            rect((320.0, 600.0), (80.0, 124.0)),
            rect((320.0, 600.0), (132.0, 176.0)),
        ];
        let blocks = merged(spans.iter().map(|r| r.y_range()).collect());
        let view = Rangef::new(0.0, 600.0);
        assert_eq!(columns_of(&spans, view).len(), 1, "over the whole view the tiles join them");
        assert_eq!(columns_met(&spans, &blocks, 150.0, view).len(), 2, "the foot meets two columns");
        assert_eq!(columns_met(&spans, &blocks, 30.0, view).len(), 1, "and the tiles' row is one");
    }

    /// Rows wider than their area (laid out at its whole width, the bar's lane and all), a row
    /// the foot cuts: the part of it past the view's side is cut with the rest of the row, not
    /// left showing under the blank (photo mode's looks: the last look's last band of colour, a
    /// green block below the cut).
    #[test]
    fn a_row_reaching_past_the_side_is_cut_with_the_rest() {
        let ctx = egui::Context::default();
        let mut shapes = Vec::new();
        let mut view = Rect::NOTHING;
        for _ in 0..4 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 600.0))), ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                ui.allocate_ui(egui::vec2(320.0, 600.0), |ui| {
                    let area = ScrollArea::vertical().id_salt("test_past_the_side").max_height(150.0).auto_shrink([false, true]);
                    view = show(ui, area, Behind::Plate, |ui| {
                        for _ in 0..4 {
                            // A row 50 high and 320 wide, its last 12 a swatch of its own.
                            let (row, _) = ui.allocate_exact_size(egui::vec2(320.0, 50.0), Sense::hover());
                            let edge = row.max.x - 12.0;
                            ui.painter().rect_filled(Rect::from_min_max(row.min, pos2(edge, row.max.y)), 0.0, Color32::GRAY);
                            ui.painter().rect_filled(Rect::from_min_max(pos2(edge, row.min.y), row.max), 0.0, Color32::GREEN);
                        }
                    })
                    .inner_rect;
                });
            });
            shapes = std::mem::take(&mut output.shapes);
            output.drop_without_applying_deltas();
        }
        // (The swatches as they show: where each is drawn, within its clip.)
        let swatches: Vec<Rect> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == Color32::GREEN => Some(r.rect.intersect(c.clip_rect)),
                _ => None,
            })
            .collect();
        assert!(view.max.x < swatches[0].center().x, "the swatches past the view's side: {view:?}, {swatches:?}");
        assert!(swatches[0].is_positive() && swatches[1].is_positive(), "the rows above the foot show: {swatches:?}");
        // The third row crosses the view's foot: none of it shows (nor the fourth's, out of sight).
        assert!(swatches[2..].iter().all(|s| !s.is_positive()), "a swatch shows under the blank: {swatches:?} in {view:?}");
    }

    #[test]
    fn the_thumb_spans_the_view_and_runs_the_track() {
        let track = Rangef::new(100.0, 400.0);
        let near = |a: Rangef, b: (f32, f32)| (a.min - b.0).abs() < 0.01 && (a.max - b.1).abs() < 0.01;
        // A view onto a third of the contents: a third of the track, at the top, then the foot.
        assert!(near(thumb(track, 300.0, 900.0, 0.0), (100.0, 200.0)));
        assert!(near(thumb(track, 300.0, 900.0, 600.0), (300.0, 400.0)));
        // Long contents: never shorter than THUMB_MIN.
        assert_eq!(thumb(track, 300.0, 90_000.0, 0.0).span(), THUMB_MIN);
    }

    /// Contents as tall as they are wide (a map's picture filling a details pane), in a view just
    /// short of them at its full width: beside the bar's lane they fit, without it they do not.
    /// The bar must settle, not come and go every frame (the pane flickered until a resize).
    #[test]
    fn contents_that_fit_beside_the_bar_do_not_make_it_flicker() {
        let ctx = egui::Context::default();
        let run = |screen: egui::Vec2, slack: f32| {
            let mut widths = Vec::new();
            for _ in 0..16 {
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)), ..Default::default() };
                ctx.run_ui(raw, |ui| {
                    // (Just under the picture at the full width, just over it beside the lane.)
                    let view = (ui.available_width() - LANE * 0.5) * 0.75 + slack;
                    show(ui, ScrollArea::vertical().id_salt("test_flicker").max_height(view).auto_shrink([false, false]), Behind::Plate, |ui| {
                        let width = ui.available_width();
                        widths.push(width);
                        ui.allocate_exact_size(egui::vec2(width, width * 0.75), Sense::hover());
                    });
                }).drop_without_applying_deltas();
            }
            widths
        };
        let widths = run(egui::vec2(400.0, 600.0), 0.0);
        assert!(widths[8..].windows(2).all(|w| w[0] == w[1]), "the lane came and went: {widths:?}");
        // A bigger window lays the contents out afresh; contents with room to spare keep the
        // whole width, no lane kept for a bar they never need.
        let widths = run(egui::vec2(500.0, 900.0), 200.0);
        assert_eq!(widths.last(), Some(&500.0), "{widths:?}");
    }

    /// A plate that stands over the foot of what is in sight is no darker there: the contents' fade was drawn
    /// over it as over them. (The achievements' words, in a small window.) Without one they fade.
    #[test]
    fn a_plate_at_the_foot_is_not_faded_over() {
        let faded = |plate: bool| {
            let ctx = egui::Context::default();
            let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 200.0));
            let mut fades = 0;
            for _ in 0..3 {
                let out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                    show(ui, ScrollArea::vertical().auto_shrink([false, false]), Behind::Fill(Color32::BLACK), |ui| {
                        ui.allocate_exact_size(egui::vec2(100.0, 600.0), Sense::hover());
                        if plate {
                            plate_at_foot(ui);
                        }
                    });
                });
                fades = out.shapes.iter().filter(|s| matches!(s.shape, Shape::Mesh(_)) && s.shape.visual_bounding_rect() == Rect::from_min_max(pos2(0.0, 200.0 - FADE), pos2(300.0 - LANE, 200.0))).count();
                out.drop_without_applying_deltas();
            }
            fades
        };
        assert_eq!((faded(false), faded(true)), (1, 0));
    }

    /// Contents a line taller than before, in a page placed by its height as last drawn: they are past
    /// the view for a frame, the bar comes, and the page gives them room. The bar goes, and its lane.
    #[test]
    fn contents_that_grew_and_were_given_room_get_their_width_back() {
        for (late, line) in [(1, 20.0), (2, 20.0), (3, 60.0)] {
            let ctx = egui::Context::default();
            let mut widths = Vec::new();
            let mut heights = Vec::new();
            for frame in 0..24 {
                let height = if frame < 6 { 100.0 } else { 100.0 + line };
                heights.push(height);
                // (The view the page gives them follows their height some frames late.)
                let view = heights[heights.len().saturating_sub(1 + late)] + 5.0;
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 600.0))), ..Default::default() };
                ctx.run_ui(raw, |ui| {
                    show(ui, ScrollArea::vertical().id_salt("test_grown").max_height(view).auto_shrink([false, true]), Behind::Plate, |ui| {
                        widths.push(ui.available_width());
                        ui.allocate_exact_size(egui::vec2(100.0, height), Sense::hover());
                    });
                }).drop_without_applying_deltas();
            }
            assert!(widths.iter().any(|&w| w < 399.5), "the bar came: {widths:?}");
            assert_eq!(widths.last(), Some(&400.0), "{late} frames late: {widths:?}");
        }
    }
}
