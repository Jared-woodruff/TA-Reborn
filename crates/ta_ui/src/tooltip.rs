//! Hints on dark glass in a small steel frame, anchored at the pointer with room for the themed
//! cursor and viewport-edge fallback; and side hints for a rail's items, beside the item so that
//! they cover neither it nor its neighbours.
//!
//! Where a host turns it on ([`follow_focus`], the launcher), the hints follow the keyboard's
//! focus too: what the focused control's hints say is kept ([`focus_hint`]) for a line of the
//! host's own (the launcher's footer), and a disabled control takes the focus all the same
//! ([`stand_in`]), so that Tab and a pad's d-pad stop on it and that line can say why it is off.
use egui::{Context, Frame, Id, Margin, RectAlign, Response, Sense, Shape, Tooltip, Ui, UiBuilder, WidgetText};
use ta_config::BuildTooltips;

use crate::{
    metal,
    theme::{PANEL_HI, TEXT},
};

pub fn set_pointer_clearance(ctx: &Context, points: f32) {
    let points = if points.is_finite() { points.clamp(12.0, 160.0) } else { 24.0 };
    ctx.data_mut(|data| data.insert_temp(Id::new("ta_ui::tooltip_clearance"), points));
}

fn width(ctx: &Context) -> f32 {
    ctx.global_style().spacing.tooltip_width.min((ctx.content_rect().width() - 24.0).max(1.0))
}

fn tooltip(response: &Response, disabled: bool) -> Tooltip<'_> {
    let ctx = &response.ctx;
    let gap = ctx.data(|data| data.get_temp::<f32>(Id::new("ta_ui::tooltip_clearance"))).unwrap_or(24.0);
    let tip = if disabled { Tooltip::for_disabled(response) } else { Tooltip::for_enabled(response) }.width(width(ctx));
    themed(if ctx.pointer_hover_pos().is_some() { tip.at_pointer().gap(gap) } else { tip }, response)
}

/// The popup without egui's own frame ([`plate`] paints the hint's), and none of what lies under
/// a dialog: egui keeps a hint up for as long as the pointer is over its control, whatever has
/// opened over that meanwhile (by a key), and draws it over the dialog.
fn themed<'a>(mut tip: Tooltip<'a>, response: &Response) -> Tooltip<'a> {
    tip.popup = tip.popup.frame(Frame::NONE);
    if !response.ctx.memory(|m| m.is_above_modal_layer(response.layer_id)) {
        tip.popup = tip.popup.open(false);
    }
    tip
}

/// A hint's glass round `content`, a little lighter than a panel's, in a small steel frame over a
/// soft shadow.
fn plate<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    let background = ui.painter().add(Shape::Noop);
    let inner = Frame::NONE.inner_margin(Margin { left: 13, right: 13, top: 10, bottom: 10 }).show(ui, |ui| {
        ui.visuals_mut().override_text_color = Some(TEXT);
        content(ui)
    });
    let rect = inner.response.rect;
    let ctx = ui.ctx().clone();
    ui.painter().set(
        background,
        Shape::Vec(vec![
            egui::Shadow { offset: [0, 5], blur: 14, spread: 0, color: egui::Color32::from_black_alpha(170) }.as_shape(rect, 0.0).into(),
            metal::screen(&ctx, rect, 3.0, PANEL_HI, &[]),
        ]),
    );
    inner.inner
}

pub trait TooltipExt: Sized {
    fn hover_tip(self, text: impl Into<WidgetText>) -> Self;
    fn disabled_tip(self, text: impl Into<WidgetText>) -> Self;
    fn hover_tip_ui(self, content: impl FnOnce(&mut Ui)) -> Self;
    /// A hint beside the widget (to its right, else its left), its top level with the widget's:
    /// for a rail's or a list's items, where a hint under the pointer would cover the next item.
    fn side_tip(self, text: impl Into<WidgetText>) -> Self;
    /// A hint of `content` at the pointer, up as soon as that is on the widget, moving or not, and
    /// moving with it: for what is read before it is pressed (a build menu's pictures). Where the
    /// player would have it wait as every other hint does, or not come at all, it does so
    /// ([`set_cards`]).
    fn hover_card(self, content: impl FnOnce(&mut Ui)) -> Self;
}

impl TooltipExt for Response {
    fn hover_tip(self, text: impl Into<WidgetText>) -> Self {
        let text = noted(&self, text, false);
        self.hover_tip_ui(|ui| {
            ui.add(egui::Label::new(text).wrap());
        })
    }

    fn disabled_tip(self, text: impl Into<WidgetText>) -> Self {
        // (Only a control that is off is off for this reason: the same call is made on it on.)
        let text = if self.enabled() { text.into() } else { noted(&self, text, true) };
        tooltip(&self, true).show(|ui| {
            plate(ui, |ui| {
                ui.add(egui::Label::new(text).wrap());
            })
        });
        self
    }

    fn hover_tip_ui(self, content: impl FnOnce(&mut Ui)) -> Self {
        tooltip(&self, false).show(|ui| plate(ui, content));
        self
    }

    fn side_tip(self, text: impl Into<WidgetText>) -> Self {
        let text = noted(&self, text, false);
        side_hint(&self, text);
        self
    }

    fn hover_card(self, content: impl FnOnce(&mut Ui)) -> Self {
        card(&self, content);
        self
    }
}

/// [`TooltipExt::hover_card`]'s card, and where it stands when it shows.
fn card(response: &Response, content: impl FnOnce(&mut Ui)) -> Option<egui::Rect> {
    let show = || tooltip(response, false).show(|ui| plate(ui, content));
    let shown = match cards(&response.ctx) {
        BuildTooltips::Instant => at_once(response, show),
        BuildTooltips::Rested => show(),
        BuildTooltips::Off => None,
    };
    shown.map(|shown| shown.response.rect)
}

/// Where a context keeps when its cards come.
const CARDS: &str = "ta_ui::tooltip::cards";

/// When the cards of [`TooltipExt::hover_card`] come (at once, unless a host sets this).
pub fn set_cards(ctx: &Context, when: BuildTooltips) {
    ctx.data_mut(|data| data.insert_temp(Id::new(CARDS), when));
}

fn cards(ctx: &Context) -> BuildTooltips {
    ctx.data(|data| data.get_temp(Id::new(CARDS))).unwrap_or_default()
}

/// `show` with no wait for the hints of `response`, the pointer on it. (egui has one wait for all of
/// them, in the context's style, and looks at it as a hint is asked for: it is put back after.)
fn at_once<R>(response: &Response, show: impl FnOnce() -> R) -> R {
    if !response.hovered() {
        return show();
    }
    let ctx = &response.ctx;
    let set = |delay: f32, still: bool| {
        ctx.global_style_mut(|style| {
            style.interaction.tooltip_delay = delay;
            style.interaction.show_tooltips_only_when_still = still;
        });
    };
    let was = ctx.global_style().interaction.clone();
    set(0.0, false);
    let shown = show();
    set(was.tooltip_delay, was.show_tooltips_only_when_still);
    shown
}

// ---- Hints that follow the keyboard's focus ----------------------------------------------------

/// Where a context keeps whether its hints follow the keyboard's focus, and the focused control's.
const FOLLOW: &str = "ta_ui::tooltip::follow_focus";
const FOCUSED: &str = "ta_ui::tooltip::focused_hint";

/// Turns the hints that follow the keyboard's focus on (or off): the focused control's hints are
/// kept for the host to show ([`focus_hint`]), and a disabled control takes the focus all the same
/// ([`stand_in`]). Off unless a host turns it on: the game's menus and HUD are as they always were.
pub fn follow_focus(ctx: &Context, on: bool) {
    ctx.data_mut(|data| data.insert_temp(Id::new(FOLLOW), on));
}

/// Whether the hints follow the keyboard's focus ([`follow_focus`]).
pub fn follows_focus(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(Id::new(FOLLOW))).unwrap_or(false)
}

/// What the focused control's hints say, as given to [`TooltipExt::hover_tip`],
/// [`TooltipExt::side_tip`] and [`TooltipExt::disabled_tip`] when it was last drawn: why it is
/// off (`reason`), and what it is for (`hint`).
#[derive(Clone, Debug, PartialEq)]
pub struct FocusHint {
    /// The control with the focus (a disabled one's [`stand_in`]).
    pub id: Id,
    pub reason: Option<String>,
    pub hint: Option<String>,
    /// The pass it was drawn in.
    pass: u64,
}

impl Default for FocusHint {
    fn default() -> Self {
        FocusHint { id: Id::NULL, reason: None, hint: None, pass: 0 }
    }
}

/// The focused control's hints ([`FocusHint`]), where the hints follow the focus and it has any:
/// as drawn in this pass or the last (a host's line drawn before the page has the last's).
pub fn focus_hint(ctx: &Context) -> Option<FocusHint> {
    if !follows_focus(ctx) {
        return None;
    }
    let focused = ctx.memory(|memory| memory.focused())?;
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<FocusHint>(Id::new(FOCUSED)))
        .filter(|hint| hint.id == focused && hint.pass + 1 >= pass && (hint.reason.is_some() || hint.hint.is_some()))
}

/// The id of the stand-in that takes the keyboard's focus for the disabled control `id`.
fn stand_in_id(id: Id) -> Id {
    id.with("ta_ui::tooltip::stand_in")
}

/// A disabled control's stand-in for the keyboard's focus, where hints follow it
/// ([`follow_focus`]): egui gives up a disabled control's focus, so a widget of its own over the
/// control takes it, sensing nothing else (no click; Enter does nothing). The control is drawn
/// focused while its stand-in has the focus, named by it for screen readers, and its hints are
/// the focused control's ([`focus_hint`]). A control its own press turned off (NEXT, on the last
/// page) gives it the focus, and has it back once it works again: the focus was gone with the
/// control, and the keys began at the top of the page. `None` for a control that is enabled, or
/// where hints do not follow the focus: the control is as it always was.
pub fn stand_in(ui: &Ui, response: &Response) -> Option<Response> {
    if !follows_focus(ui.ctx()) || ui.is_sizing_pass() || !ui.is_visible() {
        return None;
    }
    let id = stand_in_id(response.id);
    if response.enabled() {
        if ui.memory(|memory| memory.has_focus(id)) {
            response.request_focus();
        }
        return None;
    }
    // (Out of the disabled `ui`, in a `Ui` of its own on the same layer: a disabled `ui`'s widgets
    // never take the focus. It stands in the accessibility tree where the control does.)
    let mut host = Ui::new(ui.ctx().clone(), id.with("host"), UiBuilder::new().layer_id(ui.layer_id()).max_rect(response.rect).accessibility_parent(ui.unique_id()));
    host.set_clip_rect(ui.clip_rect());
    let stand_in = host.interact(response.rect, id, Sense::focusable_noninteractive());
    if ui.memory(|memory| memory.had_focus_last_frame(response.id) && memory.focused().is_none()) {
        stand_in.request_focus();
    }
    Some(stand_in)
}

/// How a control that does nothing now (`works` false) is allocated where hints follow the focus:
/// taking the focus itself in an enabled `ui` (a control off by its own say), sensing the pointer
/// alone in a disabled one, its [`stand_in`] taking the focus (a widget that took it too would
/// show in the accessibility tree twice). `None` otherwise: as it always was.
pub fn off_sense(ui: &Ui, works: bool) -> Option<Sense> {
    (!works && follows_focus(ui.ctx())).then(|| if ui.is_enabled() { Sense::focusable_noninteractive() } else { Sense::hover() })
}

/// `text`, kept as what the control `response` says when it has the focus (itself or its
/// [`stand_in`]) where the hints follow it ([`focus_hint`]): why it is off (`disabled`), or what it
/// is for.
fn noted(response: &Response, text: impl Into<WidgetText>, disabled: bool) -> WidgetText {
    let text = text.into();
    let ctx = &response.ctx;
    if !follows_focus(ctx) || text.text().trim().is_empty() {
        return text;
    }
    let Some(focused) = ctx.memory(|memory| memory.focused()).filter(|&id| id == response.id || id == stand_in_id(response.id)) else { return text };
    let pass = ctx.cumulative_pass_nr();
    let moved = ctx.data_mut(|data| {
        let kept = data.get_temp_mut_or_default::<FocusHint>(Id::new(FOCUSED));
        let moved = kept.id != focused;
        if moved || kept.pass != pass {
            *kept = FocusHint { id: focused, pass, ..Default::default() };
        }
        *if disabled { &mut kept.reason } else { &mut kept.hint } = Some(text.text().to_owned());
        moved
    });
    // (A host's line drawn before the page shows it in the next frame.)
    if moved {
        ctx.request_repaint();
    }
    text
}

/// [`TooltipExt::side_tip`]'s hint, and where it stands when shown.
fn side_hint(response: &Response, text: impl Into<WidgetText>) -> Option<egui::Rect> {
    let mut tip = Tooltip::for_enabled(response).width(width(&response.ctx));
    tip.popup = tip.popup.align(RectAlign::RIGHT_START).align_alternatives(&[RectAlign::LEFT_START, RectAlign::BOTTOM_START]).gap(8.0);
    themed(tip, response)
        .show(|ui| {
            plate(ui, |ui| {
                ui.add(egui::Label::new(text).wrap());
            })
        })
        .map(|shown| shown.response.rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect, vec2};

    #[test]
    fn hints_follow_the_pointer_and_stay_in_the_viewport() {
        for (at, disabled) in [(egui::pos2(80.0, 60.0), false), (egui::pos2(780.0, 565.0), false), (egui::pos2(80.0, 60.0), true)] {
            let ctx = Context::default();
            ctx.all_styles_mut(|s| {
                s.interaction.tooltip_delay = 0.0;
                s.interaction.show_tooltips_only_when_still = false;
            });
            set_pointer_clearance(&ctx, 42.0);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            let mut hint = None;
            for frame in 0..6 {
                let input = egui::RawInput { screen_rect: Some(screen), time: Some(frame as f64), events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let response = ui.add_enabled(!disabled, egui::Button::new("A wide launcher control").min_size(vec2(780.0, 570.0)));
                    if let Some(shown) = tooltip(&response, disabled).show(|ui| plate(ui, |ui| ui.label("Pointer hint"))) {
                        hint = Some(shown.response.rect);
                    }
                })
                .drop_without_applying_deltas();
            }
            let hint = hint.expect("enabled and disabled controls retain their hints");
            assert!(screen.contains_rect(hint), "{hint:?}");
            assert!(hint.distance_to_pos(at) < 100.0, "hint must anchor to the pointer, not the far side of a wide widget: {hint:?} {at:?}");
            assert!(!hint.contains(at), "hint must not cover its pointer hotspot");
        }
    }

    /// A dialog that opens (by a key) while a hint is up puts it away, though the pointer still
    /// rests on its control; the dialog's own controls have theirs, and the hint is back once it
    /// is closed.
    #[test]
    fn a_dialog_puts_away_the_hints_under_it() {
        let ctx = Context::default();
        ctx.all_styles_mut(|s| {
            s.interaction.tooltip_delay = 0.0;
            s.interaction.show_tooltips_only_when_still = false;
        });
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let mut frame = 0.0;
        let mut run = |at: Pos2, dialog: bool| {
            let (mut under, mut over) = (false, false);
            for _ in 0..6 {
                frame += 1.0;
                let input = egui::RawInput { screen_rect: Some(screen), time: Some(frame), events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let page = ui.add(egui::Button::new("The page's").min_size(vec2(200.0, 60.0)));
                    under = tooltip(&page, false).show(|ui| plate(ui, |ui| ui.label("Of the page"))).is_some();
                    if dialog {
                        egui::Modal::new(Id::new("dialog")).show(ui.ctx(), |ui| {
                            let own = ui.add(egui::Button::new("The dialog's").min_size(vec2(200.0, 60.0)));
                            over = tooltip(&own, false).show(|ui| plate(ui, |ui| ui.label("Of the dialog"))).is_some();
                        });
                    }
                })
                .drop_without_applying_deltas();
            }
            (under, over)
        };
        let on_the_page = egui::pos2(60.0, 30.0);
        assert_eq!(run(on_the_page, false), (true, false));
        assert_eq!(run(on_the_page, true), (false, false), "the page's hint goes as the dialog opens");
        assert_eq!(run(screen.center(), true), (false, true), "the dialog's own shows");
        assert_eq!(run(on_the_page, false), (true, false));
    }

    /// A rail item's hint stands beside the item, level with it: clear of the items above and
    /// below it, and of the item itself.
    #[test]
    fn side_hints_stand_beside_their_item() {
        let ctx = Context::default();
        ctx.all_styles_mut(|s| {
            s.interaction.tooltip_delay = 0.0;
            s.interaction.show_tooltips_only_when_still = false;
        });
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let at = egui::pos2(60.0, 115.0);
        let (mut item, mut hint) = (Rect::NOTHING, None);
        for frame in 0..6 {
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(frame as f64), events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
            ctx.run_ui(input, |ui| {
                ui.allocate_space(vec2(200.0, 100.0));
                let response = ui.add_sized(vec2(200.0, 36.0), egui::Button::new("MODS"));
                item = response.rect;
                hint = side_hint(&response, "Ctrl+2").or(hint);
            })
            .drop_without_applying_deltas();
        }
        let hint = hint.expect("the side hint shows");
        assert!(hint.left() >= item.right(), "beside the item, not over it: {hint:?} {item:?}");
        assert!(hint.top() >= item.top() - 1.0 && hint.top() <= item.top() + 1.0, "level with the item: {hint:?} {item:?}");
    }

    /// A hint shown at once is up while the pointer still moves over its widget; one beside it
    /// waits as long as ever, and the wait is left as it was.
    #[test]
    fn a_hint_at_once_does_not_wait_for_the_pointer_to_rest() {
        for at_once in [true, false] {
            let ctx = Context::default();
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.8);
            let mut shown = false;
            for frame in 0..6 {
                let at = egui::pos2(20.0 + 3.0 * frame as f32, 20.0);
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(f64::from(frame) / 60.0), events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let tile = ui.add(egui::Button::new("A picture").min_size(vec2(200.0, 60.0)));
                    let tile = if at_once { tile.hover_card(|ui| { ui.label("Its cost"); }) } else { tile.on_hover_text("Its cost") };
                    shown = tile.is_tooltip_open();
                })
                .drop_without_applying_deltas();
            }
            assert_eq!(shown, at_once);
            let after = ctx.global_style().interaction.clone();
            assert_eq!((after.tooltip_delay, after.show_tooltips_only_when_still), (0.8, true));
        }
    }

    /// A card stands at the pointer, close under it and clear of it however large the pointer is, and
    /// moves with it over its picture; at the window's edges it stays whole, on the pointer's other
    /// side.
    #[test]
    fn a_card_stands_at_the_pointer_and_moves_with_it() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        for clearance in [24.0, 54.0] {
            for (from, below) in [(egui::pos2(60.0, 80.0), true), (egui::pos2(60.0, 540.0), false), (egui::pos2(720.0, 80.0), true), (egui::pos2(720.0, 540.0), false)] {
                let ctx = Context::default();
                set_pointer_clearance(&ctx, clearance);
                let picture = Rect::from_center_size(from, vec2(64.0, 64.0));
                let mut shown = Vec::new();
                for frame in 0..12_u8 {
                    let at = from + vec2(f32::from(frame), f32::from(frame));
                    let input = egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(frame) / 60.0), events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
                    ctx.run_ui(input, |ui| {
                        let tile = ui.put(picture, egui::Button::new("A picture"));
                        let card = card(&tile, |ui| {
                            ui.allocate_space(vec2(240.0, 120.0));
                        });
                        shown.extend(card.map(|card| (at, card)));
                    })
                    .drop_without_applying_deltas();
                }
                assert!(shown.len() >= 10, "up at once, and while the pointer moves: {}", shown.len());
                // (Its first frames are laid out before its size is known.)
                for (at, card) in &shown[3..] {
                    assert!(screen.contains_rect(*card), "whole in the window: {card:?}");
                    let gap = if below { card.top() - at.y } else { at.y - card.bottom() };
                    assert!((gap - clearance).abs() <= 1.0, "{gap} from the pointer, which is {clearance} large: {card:?} {at:?}");
                    assert!(card.left() <= at.x + 1.0 && card.right() >= at.x - 1.0, "at it, not beside it: {card:?} {at:?}");
                }
            }
        }
    }

    /// Told to wait, a card comes with the other hints: not while the pointer moves, but once it has
    /// rested for their wait. Told to come at once it does, and turned off it never comes.
    #[test]
    fn a_card_told_to_wait_comes_when_the_other_hints_do() {
        // (Sixty frames a second, the pointer moving for the first thirty: the frame each hint shows.)
        let shows = |card: bool, when: BuildTooltips| {
            let ctx = Context::default();
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.8);
            set_cards(&ctx, when);
            (0..150_u8).find(|&frame| {
                let mut shown = false;
                let at = egui::pos2(20.0 + 3.0 * f32::from(frame.min(30)), 20.0);
                let events = if frame <= 30 { vec![egui::Event::PointerMoved(at)] } else { Vec::new() };
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(f64::from(frame) / 60.0), events, ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let tile = ui.add(egui::Button::new("A picture").min_size(vec2(200.0, 60.0)));
                    let tile = if card { tile.hover_card(|ui| { ui.label("Its cost"); }) } else { tile.on_hover_text("Its cost") };
                    shown = tile.is_tooltip_open();
                })
                .drop_without_applying_deltas();
                shown
            })
        };
        let other = shows(false, BuildTooltips::Off).expect("the other hint shows");
        assert!(other >= 30 + 48, "0.8 s after the pointer came to rest: frame {other}");
        assert_eq!(shows(true, BuildTooltips::Rested), Some(other));
        assert!(shows(true, BuildTooltips::Instant).is_some_and(|frame| frame < 10));
        assert_eq!(shows(true, BuildTooltips::Off), None);
    }

    /// Where a host turns them on, the hints follow the keyboard's focus: Tab stops on a disabled
    /// button (its stand-in has the focus; Enter does nothing there) and the focused control's
    /// hints are kept, why it is off with what it is for. Elsewhere (the game's menus and HUD) Tab
    /// passes the disabled button by and nothing is kept, as before.
    #[test]
    fn hints_follow_the_focus_where_the_host_turns_them_on() {
        use crate::widgets::ActionButton;
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        for follow in [false, true] {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            follow_focus(&ctx, follow);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
            // (A frame: the three buttons' ids, and whether the disabled one was clicked.)
            let run = |events: Vec<egui::Event>| {
                let (mut ids, mut clicked) = ([Id::NULL; 3], false);
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                    let first = ui.add(ActionButton::secondary("FIRST")).hover_tip("What the first one does");
                    let off = ui.add_enabled(false, ActionButton::secondary("OFF")).hover_tip("What it would do").disabled_tip("Why it is off");
                    let last = ui.add(ActionButton::secondary("LAST"));
                    (ids, clicked) = ([first.id, off.id, last.id], off.clicked());
                })
                .drop_without_applying_deltas();
                (ids, clicked)
            };
            let (ids, _) = run(Vec::new());
            let mut path = Vec::new();
            for _ in 0..2 {
                run(vec![key(egui::Key::Tab)]);
                let focused = ctx.memory(|m| m.focused());
                path.push(ids.iter().position(|&id| Some(id) == focused || Some(stand_in_id(id)) == focused));
                if path.len() == 1 {
                    assert_eq!(focus_hint(&ctx).and_then(|hint| hint.hint).as_deref(), follow.then_some("What the first one does"));
                }
            }
            if !follow {
                assert_eq!(path, [Some(0), Some(2)], "Tab passes the disabled button by");
                assert_eq!(focus_hint(&ctx), None);
                continue;
            }
            assert_eq!(path, [Some(0), Some(1)], "Tab stops on the disabled button");
            let hint = focus_hint(&ctx).expect("the disabled button's hints");
            assert_eq!((hint.reason.as_deref(), hint.hint.as_deref()), (Some("Why it is off"), Some("What it would do")));
            assert!(!run(vec![key(egui::Key::Enter)]).1, "Enter on it does nothing");
            run(vec![key(egui::Key::Tab)]);
            assert_eq!(ctx.memory(|m| m.focused()), Some(ids[2]), "and Tab goes on past it");
        }
    }

    /// A button its own press turns off (NEXT, on a history's last page) keeps the player's place: its
    /// stand-in has the focus while it is off, the button again once it works, and Tab goes on from
    /// there. A click of the mouse gives neither of them the focus.
    #[test]
    fn a_button_that_turns_itself_off_keeps_the_focus() {
        use crate::widgets::ActionButton;
        let ctx = Context::default();
        crate::theme::install(&ctx);
        follow_focus(&ctx, true);
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let page = std::cell::Cell::new(0);
        let run = |events: Vec<egui::Event>| {
            let mut buttons = [(Id::NULL, Pos2::ZERO); 3];
            ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() }, |ui| {
                let first = ui.add(ActionButton::secondary("FIRST"));
                let next = ui.add_enabled(page.get() < 2, ActionButton::secondary("NEXT"));
                if next.clicked() {
                    page.set(page.get() + 1);
                }
                let last = ui.add(ActionButton::secondary("LAST"));
                buttons = [&first, &next, &last].map(|b| (b.id, b.rect.center()));
            })
            .drop_without_applying_deltas();
            (buttons, ctx.memory(|m| m.focused()))
        };
        let ([_, (next, at), (last, _)], _) = run(Vec::new());
        run(vec![key(egui::Key::Tab)]);
        run(vec![key(egui::Key::Tab)]);
        assert_eq!(run(vec![key(egui::Key::Enter)]).1, Some(next));
        run(vec![key(egui::Key::Enter)]);
        assert_eq!((page.get(), run(Vec::new()).1), (2, Some(stand_in_id(next))), "off, on the last page: its stand-in");
        run(vec![key(egui::Key::Enter)]);
        assert_eq!((page.get(), run(Vec::new()).1), (2, Some(stand_in_id(next))), "where Enter does nothing");
        page.set(0);
        run(Vec::new());
        assert_eq!(run(Vec::new()).1, Some(next), "it works again, and has it back");
        page.set(2);
        run(Vec::new());
        assert_eq!(run(vec![key(egui::Key::Tab)]).1, Some(last), "Tab goes on from there");
        // The same with the mouse.
        ctx.memory_mut(|m| m.surrender_focus(last));
        page.set(1);
        run(Vec::new());
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        run(vec![egui::Event::PointerMoved(at), press(true)]);
        run(vec![press(false)]);
        assert_eq!((page.get(), run(Vec::new()).1), (2, None));
    }
}
