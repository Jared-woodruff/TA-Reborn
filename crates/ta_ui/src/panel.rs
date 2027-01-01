//! Window chrome for the game's pages and dialogs, and the larger controls that live in
//! them: title-menu entries, list rows, key caps, the big call-to-action button, labelled
//! settings.
//!
//! A [`Panel`] is a screen of dark green glass in a frame of bolted steel conduits, as TA's dialogs
//! are, with a header (a title in worn cream metal, an optional subtitle, a back or close button)
//! over a bar across the glass. [`page`] shows one centred over whatever
//! is behind (the front end's live battle, which the menu dims with [`page_backdrop`]),
//! sliding in from the side the player came from ([`set_direction`]); [`modal`]
//! dims the screen and takes the input while it is open, rising into place. Escape goes
//! back from a page with a BACK button (unless it only left a text field or a drop-down).

use crate::tooltip::TooltipExt as _;
use std::hash::Hash;

use egui::emath::TSTransform;
use egui::{
    Align, Align2, Area, Color32, Context, CornerRadius, CursorIcon, Frame, Id, Key, Layout, Margin, Modifiers, Order,
    Pos2, Rangef, Rect, Response, RichText, Sense, Shadow, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetType, pos2,
    vec2,
};

use crate::i18n::t;
use crate::metal::{self, Slab};
use crate::sound::{self, UiSound};
use crate::steel::{Lamp, Works};
use crate::theme::*;
use crate::widgets::{Glyph, focus_ring, galley, icon_button, reveal_focus, wrapped_galley};

// ---- Panels --------------------------------------------------------------------------------

/// Thickness of the conduits round a panel, and of the bars round a floating strip.
const PANEL_PIPE: f32 = 6.5;
const STRIP_PIPE: f32 = 3.0;

/// How much wider a panel is than its contents' `width`: its frame and margins, both sides.
pub fn around() -> f32 {
    2.0 * (metal::pipe_inset(PANEL_PIPE) + space::L).round()
}

/// A theme's art round the menus' panels in place of their plates and pipes (the game's MENU
/// THEME: Supreme Commander: Forged Alliance's, from the player's own copy): its border's nine
/// pieces as textures, in [`PanelArt::PLACES`]'s order. The panels keep their size and layout.
#[derive(Clone)]
pub struct PanelArt {
    pub pieces: [egui::TextureHandle; 9],
    /// Its middle's colour (the mean of its texels, carried by their alpha): what a list over
    /// the panel fades into at its ends.
    pub middle: Color32,
}

impl PanelArt {
    /// The pieces' places: the corners, the edges between them and the middle.
    pub const PLACES: [&'static str; 9] = ["top_left", "top", "top_right", "left", "middle", "right", "bottom_left", "bottom", "bottom_right"];
}

thread_local! {
    /// The art the panels are drawn round in now ([`set_art`]): none, TA Reborn's steel.
    static PANEL_ART: std::cell::RefCell<Option<PanelArt>> = const { std::cell::RefCell::new(None) };
}

/// Draws the panels and strips in `art` from now on, or (none) in TA Reborn's own metal again.
/// The game sets it while it draws its menus in a theme with panel art, and takes it away for
/// everything else.
pub fn set_art(art: Option<PanelArt>) {
    PANEL_ART.with_borrow_mut(|held| *held = art);
}

fn art() -> Option<PanelArt> {
    PANEL_ART.with_borrow(Clone::clone)
}

/// The middle's colour of the art the panels are drawn round now, where they are.
pub(crate) fn art_middle() -> Option<Color32> {
    PANEL_ART.with_borrow(|art| art.as_ref().map(|art| art.middle))
}

/// How large the art is drawn round a panel, and round a strip: a share of its own size (Forged
/// Alliance's is drawn for its own screens; its rims a dozen points deep at half size).
const PANEL_ART_SCALE: f32 = 0.5;
const STRIP_ART_SCALE: f32 = 0.34;

/// `art` round `rect`, at `scale` of its own size (less, for a rect too small for its corners):
/// its middle stretched over the inside, its sides along the sides, and its bottom corners and
/// edge at the bottom and, upside down, at the top (its own top is a title bar, which the panels
/// lay out otherwise).
fn art_shapes(rect: Rect, art: &PanelArt, scale: f32) -> Shape {
    let size = |i: usize| art.pieces[i].size_vec2();
    let (corner, side, edge) = (size(6), size(3), size(7));
    let scale = scale.min(rect.width() / (2.0 * corner.x)).min(rect.height() / (2.0 * corner.y)).max(0.0);
    let (cw, ch) = (corner.x * scale, corner.y * scale);
    let (sw, eh) = (side.x * scale, edge.y * scale);
    let up = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let down = Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0));
    let piece = |i: usize, at: Rect, uv: Rect| Shape::image(art.pieces[i].id(), at, uv, Color32::WHITE);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    Shape::Vec(vec![
        piece(4, Rect::from_min_max(pos2(l + sw * 0.5, t + eh * 0.5), pos2(r - sw * 0.5, b - eh * 0.5)), up),
        piece(7, Rect::from_min_max(pos2(l + cw, t), pos2(r - cw, t + eh)), down),
        piece(7, Rect::from_min_max(pos2(l + cw, b - eh), pos2(r - cw, b)), up),
        piece(3, Rect::from_min_max(pos2(l, t + ch), pos2(l + sw, b - ch)), up),
        piece(5, Rect::from_min_max(pos2(r - sw, t + ch), pos2(r, b - ch)), up),
        piece(6, Rect::from_min_max(pos2(l, t), pos2(l + cw, t + ch)), down),
        piece(8, Rect::from_min_max(pos2(r - cw, t), pos2(r, t + ch)), down),
        piece(6, Rect::from_min_max(pos2(l, b - ch), pos2(l + cw, b)), up),
        piece(8, Rect::from_min_max(pos2(r - cw, b - ch), pos2(r, b)), up),
    ])
}

/// What closes a panel from its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    None,
    /// A "BACK" button (pages that return to the previous one).
    Back,
    /// A "LEAVE" button (a multiplayer lobby).
    Leave,
    /// A close cross (dialogs).
    Close,
}

/// Window chrome: see the module documentation.
pub struct Panel<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    width: f32,
    exit: Exit,
    lamps: Option<Lamp>,
    max_height: Option<f32>,
    low: bool,
    /// A page's own: in season something lies on its frame ([`crate::seasonal`]).
    page: bool,
}

pub struct PanelResponse<R> {
    pub inner: R,
    /// The back or close button was clicked.
    pub exit: bool,
    /// It was a click beside it that left it (a [`modal`]), which may have been meant for nothing: a
    /// dialog with work in it that is not kept yet may stay.
    pub beside: bool,
    pub rect: Rect,
}

impl<'a> Panel<'a> {
    pub fn new(title: &'a str) -> Self {
        Panel { title, subtitle: None, width: 480.0, exit: Exit::None, lamps: None, max_height: None, low: false, page: false }
    }

    /// A line under the title (letter-spaced caps look best).
    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// Width of the content (the panel adds its margins).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn exit(mut self, exit: Exit) -> Self {
        self.exit = exit;
        self
    }

    /// Lamps before the title, alight: red where something is wrong or cannot be undone, amber for what wants
    /// seeing to, green for good news. (None by default: a question is only a question.)
    pub fn lamps(mut self, lamps: impl Into<Option<Lamp>>) -> Self {
        self.lamps = lamps.into();
        self
    }

    /// The panel's whole height, its frame included, at most `height`: a taller body scrolls
    /// (in the body, `ui.available_height()` is the room left in it).
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Where there is little height (a small window, a large interface) and the body has need of it: a
    /// smaller title close to the top, the header's pipe close under it, less room round the footer.
    pub fn low(mut self, low: bool) -> Self {
        self.low = low;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> PanelResponse<R> {
        let response = self.show_with_footer(ui, 0.0, add_contents, |_| ());
        PanelResponse { inner: response.inner.0, exit: response.exit, beside: response.beside, rect: response.rect }
    }

    /// [`Panel::show`] with a footer under the body (a dialog's buttons), `footer_height` tall:
    /// with [`Panel::max_height`] the body scrolls over it and the footer stays in sight.
    ///
    /// A panel is TA Reborn's plate, and its contents are drawn in TA Reborn's own look wherever
    /// it is shown ([`crate::theme::reborn`]): a dialog the battle's HUD opens too, in a battle
    /// whose mod themes the HUD.
    pub fn show_with_footer<R, F>(self, ui: &mut Ui, footer_height: f32, add_contents: impl FnOnce(&mut Ui) -> R, add_footer: impl FnOnce(&mut Ui) -> F) -> PanelResponse<(R, F)> {
        crate::theme::reborn(ui, |ui| self.show_in(ui, footer_height, add_contents, add_footer))
    }

    fn show_in<R, F>(self, ui: &mut Ui, footer_height: f32, add_contents: impl FnOnce(&mut Ui) -> R, add_footer: impl FnOnce(&mut Ui) -> F) -> PanelResponse<(R, F)> {
        let background = ui.painter().add(Shape::Noop);
        let mut exit = false;
        // Where the bar under the header goes across the glass.
        let mut bar = None;
        // Inside the frame, a gap as wide as the cards' (the title a little closer to the top).
        let side = (metal::pipe_inset(PANEL_PIPE) + space::L).round() as i8;
        let low = self.low;
        let margin = Margin { left: side, right: side, top: side - if low { 11 } else { 4 }, bottom: side - if low { 7 } else { 0 } };
        let inner = Frame::new().inner_margin(margin).show(ui, |ui| {
            crate::theme::roomy(ui.style_mut());
            // (As wide as the body came out the pass before, where its words needed more room than
            // it was given: the way out and the header's rule reach the frame's corner then too.)
            let wide_id = ui.id().with("ta_ui::panel::wide");
            let kept = ui.ctx().data(|d| d.get_temp::<f32>(wide_id));
            let wide = kept.unwrap_or(0.0).max(self.width);
            ui.set_width(wide);
            let start = ui.min_rect().min;
            ui.ctx().data_mut(|data| {
                data.insert_temp(sides_id(), Rangef::new(start.x - body_in(), start.x + wide + body_in()));
                // (With no header, the frame's own conduit is over the body: [`body_path`].)
                let top = start.y - margin.top as f32 + edge_in();
                data.insert_temp(top_id(), top);
                data.insert_temp(bar_id(), top);
            });
            if !self.title.is_empty() || self.exit != Exit::None {
                ui.horizontal(|ui| {
                    // (Of the row: what it has so far begins in its middle.)
                    let top = ui.max_rect().min.y;
                    let mut title_mid = None;
                    let beacon = self.lamps.map(|light| (light, ui.painter().add(Shape::Noop)));
                    let lead = if beacon.is_some() && !self.title.is_empty() { TITLE_LAMPS + space::M } else { 0.0 };
                    // The title in the room the way out leaves it: a longer one (a unit's name,
                    // a translation) set smaller in the same place, so the panel keeps its width.
                    let room = wide
                        - lead
                        - match self.exit {
                            Exit::None => 0.0,
                            Exit::Close => 26.0 + space::S,
                            Exit::Back => back_button_width(ui, "BACK") + space::S,
                            Exit::Leave => back_button_width(ui, "LEAVE") + space::S,
                        };
                    // (The lamps begin where the body does.)
                    if lead > 0.0 {
                        ui.add_space(lead);
                    }
                    ui.vertical(|ui| {
                        ui.set_max_width(room.max(40.0));
                        if !self.title.is_empty() {
                            let most: f32 = if low { 21.0 } else { 31.0 };
                            let rich = |size: f32| RichText::new(t(self.title)).font(display(size));
                            let full = galley(ui, rich(most)).size();
                            let size = if full.x + 2.0 > room { (most * room / (full.x + 2.0) - 0.25).max(most * 0.6) } else { most };
                            // (One longer still, a skin's name of eighty letters in a question: on as many
                            // lines as it takes. It went under the way out, its end with the question mark.)
                            let one = galley(ui, rich(size));
                            let words = if size > most * 0.6 || one.size().x + 2.0 <= room { one } else { wrapped_galley(ui, rich(size), room - 2.0) };
                            let line = words.rows.first().map_or(words.size().y, |row| row.height());
                            let slack = (full.y - line) / 2.0;
                            ui.add_space(slack);
                            let (head, foot) = metal::cap_band(&words);
                            let title = metal::embossed_galley(ui, words, TEXT_BRIGHT);
                            ui.add_space(slack);
                            // (The middle of its capitals, its first line's: they stand low in it.)
                            let middle = title.rect.min.y + (head + foot) / 2.0;
                            title_mid = Some(middle);
                            if let Some((light, slot)) = beacon {
                                let tall = (size * 0.62).round();
                                let mut works = Works::new(ui.ctx(), 1.0);
                                works.lamps(Rect::from_min_size(pos2(title.rect.min.x - lead, middle - tall / 2.0), vec2(TITLE_LAMPS, tall)), 3, 3.0, light);
                                ui.painter().set(slot, works.done());
                            }
                        }
                        if let Some(subtitle) = self.subtitle {
                            ui.add(egui::Label::new(RichText::new(t(subtitle)).font(strong(12.0)).color(STEEL)).wrap());
                        }
                    });
                    // The way out on the right, level with the title's capitals, as far as the title's own room goes.
                    let height = if self.exit == Exit::Close { 26.0 } else { 30.0 };
                    let most = (ui.min_rect().height() - height).max(0.0);
                    let drop = title_mid.map_or(0.0, |mid| (mid - top - height / 2.0).clamp(0.0, most));
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        ui.add_space(drop);
                        match self.exit {
                            Exit::Close => exit = icon_button(ui, Glyph::Close, true).hover_tip(t("Close")).clicked(),
                            Exit::Back => {
                                exit = back_button(ui, "BACK").hover_tip(t("Back (Esc)")).clicked();
                                if escape_goes_back(ui.ctx(), ui.layer_id()) {
                                    sound::play(ui.ctx(), UiSound::Back);
                                    exit = true;
                                }
                            }
                            Exit::Leave => exit = back_button(ui, "LEAVE").clicked(),
                            Exit::None => {}
                        }
                    });
                });
                // The bar under the header: from side to side of the frame, drawn with it. (A title alone stands in the
                // middle between that and the conduit over it.)
                ui.add_space(if low || self.subtitle.is_none() { 0.0 } else { space::S });
                let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                bar = Some(rule.center().y);
                ui.ctx().data_mut(|data| data.insert_temp(bar_id(), rule.center().y));
                ui.add_space(if low { 2.0 } else { space::M });
            }
            let apart = if low { space::XS } else { space::M };
            // (The footer's room under the body, and the gap above it: the space after the body
            // and a little more.)
            let footer = if footer_height > 0.0 { footer_height + ui.spacing().item_spacing.y + apart } else { 0.0 };
            // Down to the plate's foot, less its margin and the footer's room. (An area offers only
            // the room it took last frame: the height is asked for outright.)
            let room = self.max_height.map(|height| (ui.min_rect().min.y - margin.top as f32 + height - margin.bottom as f32 - ui.cursor().min.y - footer).max(48.0));
            // (In the width asked for, whatever the header has: with shorter words it comes back to
            // it.)
            let body = ui.scope(|ui| {
                ui.set_width(self.width);
                match room {
                    None => add_contents(ui),
                    Some(room) => {
                        let area = egui::ScrollArea::vertical().id_salt("ta_ui::panel::body").max_height(room).min_scrolled_height(room).auto_shrink([false, true]);
                        crate::scroll::show(ui, area, crate::scroll::Behind::Plate, add_contents).inner
                    }
                }
            });
            let came = body.response.rect.width().max(self.width);
            if (came - wide).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(wide_id, came));
                ui.ctx().request_discard("a panel's header is as wide as its body");
            }
            let body = body.inner;
            if footer > 0.0 {
                ui.add_space(apart);
            }
            (body, add_footer(ui))
        });
        let rect = inner.response.rect;
        ui.painter().set(background, panel_shapes(ui.ctx(), rect, bar));
        if self.page && art().is_none() {
            crate::seasonal::frame_on(ui.painter(), metal::pipe_frame_path(rect, PANEL_PIPE), crate::steel::weight_of(PANEL_PIPE), crate::seasonal::Room::default());
        }
        // (Whether a text field is being typed in, for the next frame's Escape. Not a button with the
        // keyboard's focus: a gamepad's B went back only at its second press once the d-pad had moved.)
        let typing = ui.ctx().text_edit_focused();
        ui.ctx().data_mut(|d| d.insert_temp(typing_id(), typing));
        PanelResponse { inner: inner.inner, exit, beside: false, rect }
    }
}

fn bar_id() -> Id {
    Id::new("ta_ui::panel::bar")
}

fn top_id() -> Id {
    Id::new("ta_ui::panel::top")
}

fn sides_id() -> Id {
    Id::new("ta_ui::panel::sides")
}

/// How far in from a panel's edge the middle of the conduit round it runs.
fn edge_in() -> f32 {
    metal::pipe_frame_path(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0)), PANEL_PIPE).min.x
}

/// How far in a panel's body begins from the middle of the conduit beside it.
fn body_in() -> f32 {
    (metal::pipe_inset(PANEL_PIPE) + space::L).round() - edge_in()
}

/// The weight of a panel's steel: for the bars between the bays of its body.
pub fn weight() -> f32 {
    crate::steel::weight_of(PANEL_PIPE)
}

/// What is seen of `bay`, which goes from the middle of one bar or conduit to the next: what the steel leaves of it.
pub fn seen_of(bay: Rect) -> Rect {
    bay.shrink(crate::steel::half(weight()))
}

/// The middles of the conduits at the sides of the panel whose body this is: from where to where a bar across it goes. (Its
/// contents end before the right one, and where they scroll a little further from it.)
pub fn sides(ui: &Ui) -> Rangef {
    ui.ctx().data(|data| data.get_temp(sides_id())).unwrap_or_else(|| ui.max_rect().x_range().expand(body_in()))
}

/// The middles of the conduits round a panel's body, seen from inside it: the frame's at its sides and its foot, and the bar
/// under its header, or with none the frame's over it. It is where bars between the bays of a body go from and to. (`body`:
/// all the room it has, in a panel of a [`Panel::max_height`]. Not of a [`Panel::low`] one, nor of one with a footer.)
pub fn body_path(ui: &Ui, body: Rect) -> Rect {
    let out = body_in();
    let top = ui.ctx().data(|data| data.get_temp(bar_id())).unwrap_or(body.min.y - out);
    Rect::from_min_max(pos2(body.min.x - out, top), body.max + vec2(out, out))
}

/// A ui of its own over `body` (as [`body_path`] has it) for bays that go as far as the conduits round it, further than what
/// scrolls in a dialog is seen; and where those conduits are.
pub fn bays(ui: &mut Ui, body: Rect) -> (Ui, Rect) {
    let path = body_path(ui, body);
    let mut bays = ui.new_child(egui::UiBuilder::new().id_salt("ta_ui::panel::bays").max_rect(body));
    bays.set_clip_rect(path.expand(crate::steel::half(weight())));
    (bays, path)
}

/// The bars between [`bays`], put up by `more` from the middle of one conduit or bar to the next; and over their ends, and over
/// what the bays hold at their edges, the steel round them once more (`path`: theirs).
pub fn bolted(bays: &Ui, path: Rect, more: impl FnOnce(&mut Works)) {
    let mut works = Works::new(bays.ctx(), weight());
    more(&mut works);
    let top = bays.ctx().data(|data| data.get_temp(top_id())).unwrap_or(path.min.y).min(path.min.y);
    if path.min.y > top + 1.0 {
        works.divider_across(path.min.y, path.min.x, path.max.x);
    }
    works.frame(Rect::from_min_max(pos2(path.min.x, top), path.max).expand(crate::steel::reach(weight())));
    bays.painter().add(works.done());
}

/// Bars across a panel's body at each of `ys`, from the one conduit at its sides to the other ([`sides`]).
pub fn bars_across(ui: &Ui, ys: &[f32]) {
    let sides = sides(ui);
    // (In a frame of a skin's own art, the seam its header has.)
    if art().is_some() {
        let inner = sides.expand(edge_in() - 28.0);
        ui.painter().extend(ys.iter().map(|&y| metal::seam(inner, y)));
        return;
    }
    let mut works = Works::new(ui.ctx(), weight());
    for &y in ys {
        works.divider_up_to(y, sides.min, sides.max);
    }
    ui.painter().add(works.done());
}

/// How wide the lamps before a panel's title are.
const TITLE_LAMPS: f32 = 19.0;

fn typing_id() -> Id {
    Id::new("ta_ui::panel::typing")
}

/// Escape was pressed to go back: not to leave a text field (egui has already let go of its
/// focus, so this asks about the frame before), to close a drop-down, or to close a dialog over
/// the page (`layer` the page's: a dialog open over it last frame, other than itself, takes the
/// key; the page went back under the dialog closing). For the pages with a way back of their own;
/// a [`Panel`]'s [`Exit::Back`] asks it itself.
pub fn escape_goes_back(ctx: &Context, layer: egui::LayerId) -> bool {
    let typing = ctx.data(|d| d.get_temp::<bool>(typing_id())).unwrap_or(false);
    !typing && !dialog_over(ctx, layer) && !egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

/// Enter was pressed for what the page on `layer` is for (its [`hero_button`]'s work: the mission
/// begins, the battle is launched): with no control having the keyboard's focus, no drop-down open
/// and no dialog over the page. A control with the focus takes Enter as its click, and egui leaves
/// the key where it is: BACK, or the X, with the focus started the battle it was to leave. Struck,
/// not held: an Enter still down from the page before began the mission as its briefing opened.
pub fn enter_goes_ahead(ctx: &Context, layer: egui::LayerId) -> bool {
    if ctx.memory(|m| m.focused().is_some()) || dialog_over(ctx, layer) || egui::Popup::is_any_open(ctx) {
        return false;
    }
    ctx.input_mut(|i| {
        let struck = i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers, .. } if modifiers.is_none()));
        struck && i.consume_key(Modifiers::NONE, Key::Enter)
    })
}

/// A dialog was open last frame over what is on `layer`, other than itself: the keys are its (and
/// what moves by itself under it may as well hold still).
pub fn dialog_over(ctx: &Context, layer: egui::LayerId) -> bool {
    ctx.memory(|m| m.top_modal_layer()).is_some_and(|top| top != layer)
}

// ---- Transitions ---------------------------------------------------------------------------

/// How long a page takes to come in ([`crate::motion::Pace`]'s, at full motion).
pub const PAGE_TIME: f32 = crate::motion::Pace::FULL.page_in;
/// How far a page slides, and a dialog rises.
const PAGE_SLIDE: f32 = 40.0;
const DIALOG_RISE: f32 = 14.0;

/// Which way the player went to the page about to come into view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// Deeper in (it slides in from the right).
    #[default]
    Forward,
    /// Back out (from the left).
    Back,
}

fn direction_id() -> Id {
    Id::new("ta_ui::panel::direction")
}

/// Sets the direction the next page to come into view slides in from.
pub fn set_direction(ctx: &Context, direction: Direction) {
    ctx.data_mut(|d| d.insert_temp(direction_id(), direction));
}

/// How far along its entrance whatever is drawn under `id` is: 0 to 1, eased. It starts
/// over whenever it was not drawn the frame before; also returns the direction it came
/// from.
pub fn entrance(ctx: &Context, id: Id, duration: f32) -> (f32, Direction) {
    entrance_held(ctx, id, duration, false)
}

/// [`entrance`], not begun while `held` (nothing of it in sight, its clock waiting): a page or
/// dialog whose layout has not settled yet ([`settled`]).
fn entrance_held(ctx: &Context, id: Id, duration: f32, held: bool) -> (f32, Direction) {
    #[derive(Clone, Copy)]
    struct Shown {
        pass: u64,
        since: f64,
        direction: Direction,
    }
    let key = id.with("ta_ui::panel::entrance");
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|i| i.time);
    let shown = ctx.data_mut(|d| {
        let shown = match d.get_temp::<Shown>(key) {
            Some(s) if s.pass + 1 >= pass && held => Shown { pass, since: now, ..s },
            Some(s) if s.pass + 1 >= pass => Shown { pass, ..s },
            _ => Shown { pass, since: now, direction: d.get_temp(direction_id()).unwrap_or_default() },
        };
        d.insert_temp(key, shown);
        shown
    });
    if held {
        // (Laid out again in this frame, where egui allows another pass: it settles in half
        // the frames, and nothing waits on it long.)
        ctx.request_discard("a new page or dialog settles its layout before it is shown");
        ctx.request_repaint();
        ctx.data_mut(|d| {
            d.insert_temp(since_id(), shown.since);
            d.insert_temp(held_id(), pass);
        });
        return (0.0, shown.direction);
    }
    let t = if crate::motion::reduced(ctx) { 1.0 } else { crate::motion::progress(now, shown.since, duration) };
    if t < 1.0 {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(since_id(), shown.since));
    (crate::motion::out_cubic(t), shown.direction)
}

/// The most frames a page or dialog new to the screen is kept out of sight while its layout
/// settles (a page whose size keeps changing is shown after them all the same).
const SETTLE_FRAMES: u32 = 4;

/// How a page or dialog's layout has come out frame by frame since it came: egui lays a new area
/// out unseen, to measure it, then where that measure puts it (often smaller, shown smaller to
/// fit, or off the middle), and only then where it belongs; shown at once (reduced motion) or
/// fading in, those first frames jumped.
#[derive(Clone, Copy, Debug, Default)]
struct Settle {
    pass: u64,
    frames: u32,
    size: Vec2,
    steady: bool,
}

fn settle_id(id: Id) -> Id {
    id.with("ta_ui::panel::settle")
}

/// Whether what is drawn under `id` was laid out last frame as the frame before (or has been in
/// sight long enough): until then it is drawn out of sight and its entrance waits.
fn settled(ctx: &Context, id: Id) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Settle>(settle_id(id))).is_some_and(|s| s.pass + 1 >= pass && s.steady)
}

/// Notes how what is drawn under `id` came out this frame (`rect`, its panel as laid out).
fn settle(ctx: &Context, id: Id, rect: Rect) {
    let key = settle_id(id);
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let settle = match d.get_temp::<Settle>(key) {
            Some(s) if s.pass + 1 >= pass => {
                let frames = s.frames + 1;
                // (Once steady it stays so: a page that grows later is not hidden again.)
                let steady = s.steady || (s.size - rect.size()).length() < 1.0 || frames >= SETTLE_FRAMES;
                Settle { pass, frames, size: rect.size(), steady }
            }
            _ => Settle { pass, frames: 0, size: rect.size(), steady: false },
        };
        d.insert_temp(key, settle);
    });
}

/// How far from where egui would centre it the page or dialog `id` goes, to stand in the middle as it
/// was last shown. egui goes by how it came out in the last pass, also one laid out again in the same
/// frame, never shown: with a map's words a line longer, the picture over them yet to make room for
/// it, the whole page hopped up and back as the keys went through the maps.
fn as_shown(ctx: &Context, id: Id) -> Vec2 {
    let key = id.with("ta_ui::panel::as_shown");
    let now = egui::AreaState::load(ctx, id).and_then(|area| area.size);
    let first = ctx.current_pass_index() == 0;
    let shown = ctx.data_mut(|d| {
        if first {
            d.insert_temp(key, now);
        }
        d.get_temp::<Option<Vec2>>(key).flatten()
    });
    let at = |size| Align2::CENTER_CENTER.align_size_within_rect(size, ctx.content_rect()).min;
    now.zip(shown).map_or(Vec2::ZERO, |(now, shown)| at(shown) - at(now))
}

fn since_id() -> Id {
    Id::new("ta_ui::panel::since")
}

/// When the page or dialog last drawn (the one being drawn, inside it) began to come into view:
/// for a list in it to build up from ([`stagger`]).
pub fn since(ctx: &Context) -> f64 {
    ctx.data(|d| d.get_temp(since_id())).unwrap_or_default()
}

/// Draws `add` fading and sliding in (from `from`, an offset) with the others of a list:
/// item `index` starts `stagger` seconds after the one before, all counted from `since`
/// (e.g. the list's [`entrance`] start, [`since`]). For menus that build up item by item.
pub fn stagger<R>(ui: &mut Ui, since: f64, index: usize, stagger: f32, from: Vec2, add: impl FnOnce(&mut Ui) -> R) -> R {
    let now = ui.input(|i| i.time);
    let t = if crate::motion::reduced(ui.ctx()) { 1.0 } else { crate::motion::progress(now - index as f64 * stagger as f64, since, PAGE_TIME) };
    if t >= 1.0 {
        // (In its place: drawn as it is, in the same two scopes, so that what is in it goes by the
        // same names as while it came in: a button pressed, or given the focus, on its way there
        // would lose its click and the focus as it arrived.)
        return ui.scope(|ui| ui.scope(add).inner).inner;
    }
    ui.ctx().request_repaint();
    let t = crate::motion::out_cubic(t);
    ui.scope(|ui| {
        ui.multiply_opacity(t);
        ui.with_visual_transform(TSTransform::from_translation(from * (1.0 - t)), add).inner
    })
    .inner
}

/// [`stagger`] for the entries of a list in a page or dialog: entry `index` fades in and rises a
/// little, a moment after the one before, as the page comes in ([`since`]); entries far down
/// the list come in with the last of those in sight (`cap`: how many wait their turn).
pub fn list_entry<R>(ui: &mut Ui, index: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
    const CAP: usize = 10;
    let pace = crate::motion::Pace::of(ui.ctx());
    let since = since(ui.ctx());
    stagger(ui, since + 0.06, index.min(CAP), pace.stagger, vec2(0.0, 8.0 * pace.travel), add)
}

// ---- Exits ---------------------------------------------------------------------------------

/// What a page or dialog last looked like (its layer's shapes as last drawn), kept so that it can
/// go out when it is no longer drawn: a page sliding away as the next comes in, a dialog sinking
/// as it closes. Only while [`exits`] runs once a frame (the launcher's windows do without).
#[derive(Clone)]
struct Picture {
    layer: egui::LayerId,
    pass: u64,
    time: f64,
    shapes: std::sync::Arc<Vec<egui::epaint::ClippedShape>>,
    to_global: TSTransform,
    /// The interface's scale it was drawn at.
    zoom: f32,
    kind: Leaves,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaves {
    /// A page: it slides away from the side the next comes in from.
    Page,
    /// A dialog, sinking a little into the middle of its room as it goes.
    Dialog { centre: Pos2 },
}

#[derive(Clone)]
struct Going {
    picture: Picture,
    since: f64,
    /// Which way (a page): the way the one coming in pushes it.
    direction: Direction,
}

#[derive(Clone, Default)]
struct Exits {
    shown: Vec<Picture>,
    going: Vec<Going>,
}

fn exits_id() -> Id {
    Id::new("ta_ui::panel::exits")
}

/// Whether [`exits`] runs (it ran in the pass before this one): the game's windows, not the
/// launcher's. Only there is a page or dialog kept to go out, or held while what comes in its
/// place settles.
fn exits_run(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(exits_id().with("pass"))).is_some_and(|p| p + 1 >= pass)
}

/// Keeps what `layer` looks like this frame, to let it go out when it is no longer drawn.
fn remember(ctx: &Context, layer: egui::LayerId, kind: Leaves) {
    let pass = ctx.cumulative_pass_nr();
    if !exits_run(ctx) {
        return;
    }
    let shapes: Vec<egui::epaint::ClippedShape> = ctx.graphics(|g| g.get(layer).map(|list| list.all_entries().cloned().collect())).unwrap_or_default();
    let picture = Picture {
        layer,
        pass,
        time: ctx.input(|i| i.time),
        shapes: std::sync::Arc::new(shapes),
        to_global: ctx.layer_transform_to_global(layer).unwrap_or(TSTransform::IDENTITY),
        zoom: ctx.zoom_factor(),
        kind,
    };
    ctx.data_mut(|d| {
        let exits = d.get_temp_mut_or_default::<Exits>(exits_id());
        exits.shown.retain(|p| p.layer != layer);
        exits.shown.push(picture);
    });
}

/// Lets the pages and dialogs that were drawn the frame before and not this one go out: each
/// fades and moves away over a moment, as it last looked (nothing in it answers the pointer),
/// once what comes in its place is in sight. Call it once a frame, after every page and dialog
/// has been drawn. With reduced motion they are simply gone then.
pub fn exits(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|i| i.time);
    let pace = crate::motion::Pace::of(ctx);
    let direction = ctx.data(|d| d.get_temp::<Direction>(direction_id())).unwrap_or_default();
    let mut exits = ctx.data_mut(|d| {
        d.insert_temp(exits_id().with("pass"), pass);
        d.get_temp::<Exits>(exits_id()).unwrap_or_default()
    });
    // Something new held out of sight this frame while its layout settles (`settled`): what is
    // going waits in full view for it, so that the one comes in as the other goes, with no bare
    // frame between them (with reduced motion it is simply gone once the new one is in sight).
    let held = ctx.data(|d| d.get_temp::<u64>(held_id())) == Some(pass);
    let reduced = pace.page_out <= 0.0;
    let shown = std::mem::take(&mut exits.shown);
    for picture in shown {
        if picture.pass == pass {
            exits.shown.push(picture);
        } else if picture.pass + 1 == pass && (now - picture.time) < 0.25 && (!reduced || held) && !exits.going.iter().any(|g| g.picture.layer == picture.layer) {
            // Gone this frame: it goes out from here (unless the clock has jumped, a loading
            // screen between: then it went with the screen it was on).
            exits.going.push(Going { picture, since: now, direction });
        }
    }
    if held {
        // (Only those that have not begun to go: one well on its way is not called back.)
        for going in exits.going.iter_mut().filter(|g| now - g.since < 0.05) {
            going.since = now;
        }
    }
    // (A page or dialog drawn again while going: it is back, no ghost of it.)
    exits.going.retain(|g| {
        let back = exits.shown.iter().any(|p| p.layer == g.picture.layer);
        let len = match g.picture.kind {
            Leaves::Page => pace.page_out,
            Leaves::Dialog { .. } => pace.dialog_out,
        };
        !back && if reduced { held } else { crate::motion::progress(now, g.since, len) < 1.0 }
    });
    for going in &exits.going {
        let len = match going.picture.kind {
            Leaves::Page => pace.page_out,
            Leaves::Dialog { .. } => pace.dialog_out,
        };
        let p = if reduced { 0.0 } else { crate::motion::progress(now, going.since, len) };
        let go = crate::motion::in_cubic(p) * pace.travel;
        let alpha = 1.0 - crate::motion::smooth(p);
        let moved = match going.picture.kind {
            // Pushed the other way from the one coming in: left as a page comes in from the
            // right, right going back.
            Leaves::Page => TSTransform::from_translation(vec2(if going.direction == Direction::Back { 1.0 } else { -1.0 } * PAGE_SLIDE * 0.75 * go, 0.0)),
            Leaves::Dialog { centre } => {
                let scale = 1.0 - 0.03 * go;
                TSTransform::from_translation(centre.to_vec2() + vec2(0.0, DIALOG_RISE * 0.6 * go)) * TSTransform::from_scaling(scale) * TSTransform::from_translation(-centre.to_vec2())
            }
        };
        paint_going(ctx, going, moved, alpha);
    }
    if !exits.going.is_empty() {
        // What is coming in over what is going: the pages and dialogs drawn this frame above
        // the pictures of those going (each new area goes on top of its order), in the order
        // they were drawn.
        for picture in &exits.shown {
            if exits.going.iter().any(|g| g.picture.layer.order == picture.layer.order) {
                ctx.move_to_top(picture.layer);
            }
        }
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(exits_id(), exits));
}

fn held_id() -> Id {
    Id::new("ta_ui::panel::held")
}

/// Forgets what was shown (a loading screen comes, or the screen changes outright): nothing of
/// it goes out over what comes next.
pub fn forget_exits(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Exits>(exits_id()));
}

/// A page or dialog going: its picture in a layer of its own over where it was, moved by `moved`
/// (in its own coordinates) and faded to `alpha`.
fn paint_going(ctx: &Context, going: &Going, moved: TSTransform, alpha: f32) {
    let layer = going.picture.layer;
    let id = layer.id.with("ta_ui::panel::going");
    let ghost = egui::LayerId::new(layer.order, id);
    // (An area of its own, so that it is drawn in the order of the others; it takes no input.)
    Area::new(id).order(layer.order).interactable(false).fade_in(false).fixed_pos(Pos2::ZERO).show(ctx, |_| {});
    // (As large as it was, where what comes in its place is drawn at another scale: the game's
    // menus and its options.)
    let rescaled = TSTransform::from_scaling(going.picture.zoom / ctx.zoom_factor());
    ctx.set_transform_layer(ghost, rescaled * going.picture.to_global * moved);
    let mut painter = egui::Painter::new(ctx.clone(), ghost, Rect::EVERYTHING);
    painter.set_opacity(alpha);
    for shape in going.picture.shapes.iter() {
        painter.with_clip_rect(shape.clip_rect).add(shape.shape.clone());
    }
}

/// The shapes behind a panel: its shadow, its glass with the bar under its header (at `bar`, if it has one) and
/// its frame (or a theme's art, [`set_art`]).
fn panel_shapes(ctx: &Context, rect: Rect, bar: Option<f32>) -> Shape {
    let shadow = Shadow { offset: [0, 12], blur: 36, spread: 4, color: Color32::from_black_alpha(170) };
    if let Some(art) = art() {
        let rule = bar.map_or(Shape::Noop, |y| metal::seam((rect.min.x + 28.0..=rect.max.x - 28.0).into(), y));
        return Shape::Vec(vec![Shape::Rect(shadow.as_shape(rect, CornerRadius::ZERO)), art_shapes(rect, &art, PANEL_ART_SCALE), rule]);
    }
    let within = metal::pipe_frame_path(rect, PANEL_PIPE);
    Shape::Vec(vec![Shape::Rect(shadow.as_shape(within, CornerRadius::ZERO)), metal::screen(ctx, rect, PANEL_PIPE, PANEL, bar.as_slice())])
}

/// A panel centred on the screen over what is behind it (front-end pages): it slides in
/// from the side the player came from ([`set_direction`]) as it fades in.
pub fn page<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, panel: Panel<'_>, add_contents: impl FnOnce(&mut Ui) -> R) -> PanelResponse<R> {
    // (TA Reborn's own look, its window's too, wherever it is shown: see `Panel::show_with_footer`.)
    crate::theme::reborn_on(ctx, || page_shown(ctx, Id::new(id), panel, add_contents))
}

fn page_shown<R>(ctx: &egui::Context, id: Id, mut panel: Panel<'_>, add_contents: impl FnOnce(&mut Ui) -> R) -> PanelResponse<R> {
    panel.page = true;
    let (t, direction) = entrance_held(ctx, id, PAGE_TIME, exits_run(ctx) && !settled(ctx, id));
    let slide = if direction == Direction::Back { -PAGE_SLIDE } else { PAGE_SLIDE };
    let shown = Area::new(id)
        .anchor(Align2::CENTER_CENTER, as_shown(ctx, id))
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            // Shown smaller to fit (see `fit_to_screen`), the page is clipped where the screen's
            // edges fall in its own coordinates, not at the screen's size.
            if let Some(to_global) = ctx.layer_transform_to_global(ui.layer_id()) {
                ui.set_clip_rect(to_global.inverse() * ctx.content_rect());
            }
            crate::pad::page_on(ctx, ui.layer_id());
            ui.multiply_opacity(t);
            ui.with_visual_transform(TSTransform::from_translation(vec2(slide * (1.0 - t), 0.0)), |ui| panel.show(ui, add_contents)).inner
        });
    fit_to_screen(ctx, shown.response.layer_id, shown.response.rect, ctx.content_rect());
    settle(ctx, id, shown.response.rect);
    remember(ctx, shown.response.layer_id, Leaves::Page);
    shown.inner
}

/// A page without a panel round it: its screens and controls stand straight on what is behind it, all over the window. It
/// comes in and goes out as a [`page`] does; `add` is given the room there is, the whole window, and no less than `least`:
/// a smaller window shows all of it smaller. (The way back is the page's own to give, and to ask Escape for:
/// [`escape_goes_back`].)
pub fn open_page<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, least: Vec2, add: impl FnOnce(&mut Ui, Rect) -> R) -> R {
    // (TA Reborn's own look, as a panel has.)
    crate::theme::reborn_on(ctx, || open_page_shown(ctx, Id::new(id), least, true, add))
}

/// An [`open_page`] with an entrance of its own (a battle's result, whose wall comes down): it is there at once, for
/// `add` to bring in what it shows; it goes out as any other.
pub fn standing_page<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, least: Vec2, add: impl FnOnce(&mut Ui, Rect) -> R) -> R {
    crate::theme::reborn_on(ctx, || open_page_shown(ctx, Id::new(id), least, false, add))
}

/// The room of a page laid out for no less than `least` in a window of `screen`, and how it is brought into that.
fn open_room(screen: Rect, least: Vec2) -> (Rect, TSTransform) {
    let scale = (screen.width() / least.x.max(1.0)).min(screen.height() / least.y.max(1.0)).min(1.0);
    if scale >= 0.995 {
        return (screen, TSTransform::IDENTITY);
    }
    let from = screen.min.to_vec2();
    (Rect::from_min_size(screen.min, screen.size() / scale), TSTransform::from_translation(from) * TSTransform::from_scaling(scale) * TSTransform::from_translation(-from))
}

fn open_page_shown<R>(ctx: &egui::Context, id: Id, least: Vec2, slides: bool, add: impl FnOnce(&mut Ui, Rect) -> R) -> R {
    let (t, direction) = if slides { entrance_held(ctx, id, PAGE_TIME, exits_run(ctx) && !settled(ctx, id)) } else { (1.0, Direction::Forward) };
    let slide = if direction == Direction::Back { -PAGE_SLIDE } else { PAGE_SLIDE };
    let (room, transform) = open_room(ctx.content_rect(), least);
    let layer = egui::LayerId::new(Order::Middle, id);
    if ctx.layer_transform_to_global(layer).unwrap_or(TSTransform::IDENTITY) != transform {
        ctx.set_transform_layer(layer, transform);
    }
    let shown = Area::new(id).order(Order::Middle).fixed_pos(room.min).constrain(false).fade_in(false).show(ctx, |ui| {
        // (What runs off the window's edge goes on past it: the clip slides with the page.)
        ui.set_clip_rect(room.expand(PAGE_BEYOND));
        ui.set_min_size(room.size());
        crate::pad::page_on(ctx, ui.layer_id());
        ui.multiply_opacity(t);
        ui.with_visual_transform(TSTransform::from_translation(vec2(slide * (1.0 - t), 0.0)), |ui| ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| add(ui, room)).inner).inner
    });
    settle(ctx, id, room);
    remember(ctx, layer, Leaves::Page);
    shown.inner
}

/// How far beyond the window's edge what runs off an [`open_page`] goes: its end is not seen as the page slides.
pub const PAGE_BEYOND: f32 = PAGE_SLIDE + 24.0;

/// Space kept round a page that has to shrink to fit.
const FIT_MARGIN: f32 = 10.0;

/// A page or dialog bigger than the window (a small window, or a display scaled up) is shown
/// smaller, all of it, round the middle of `room` (the screen, or the part of it a dialog keeps
/// to) where it is anchored; clicks follow it (the transform is its layer's, which egui applies
/// to the pointer too). `rect` is the panel as laid out.
fn fit_to_screen(ctx: &egui::Context, layer: egui::LayerId, rect: Rect, room: Rect) {
    let fit = room.shrink(FIT_MARGIN);
    let scale = (fit.width() / rect.width().max(1.0)).min(fit.height() / rect.height().max(1.0)).min(1.0);
    let transform = if scale < 0.995 {
        let centre = room.center().to_vec2();
        TSTransform::from_translation(centre) * TSTransform::from_scaling(scale) * TSTransform::from_translation(-centre)
    } else {
        TSTransform::IDENTITY
    };
    if ctx.layer_transform_to_global(layer).unwrap_or(TSTransform::IDENTITY) != transform {
        ctx.set_transform_layer(layer, transform);
        ctx.request_repaint();
    }
}

/// A dialog: the screen behind dims and ignores the pointer while it is open. `exit` is also
/// set by Escape and by a click outside the panel when `dismissable` (not in its first moments: the
/// second click of a double click on what opened it closed it again).
pub fn modal<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, panel: Panel<'_>, dismissable: bool, add_contents: impl FnOnce(&mut Ui) -> R) -> PanelResponse<R> {
    modal_within(ctx, id, panel, dismissable, ctx.content_rect(), add_contents)
}

/// [`modal`] in the middle of `room`, the part of the screen it keeps to (a battle's, clear of
/// its interface's bars), and shown smaller if it does not fit there; the whole screen dims.
pub fn modal_within<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, panel: Panel<'_>, dismissable: bool, room: Rect, add_contents: impl FnOnce(&mut Ui) -> R) -> PanelResponse<R> {
    modal_shown(ctx, id, dismissable, room, |ui| panel.show(ui, add_contents))
}

/// [`modal`] with a footer that stays in sight under its body however that scrolls (its
/// buttons), `footer_height` tall: see [`Panel::show_with_footer`].
pub fn modal_with_footer<R, F>(
    ctx: &egui::Context,
    id: impl Hash + std::fmt::Debug,
    panel: Panel<'_>,
    dismissable: bool,
    footer_height: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
    add_footer: impl FnOnce(&mut Ui) -> F,
) -> PanelResponse<(R, F)> {
    modal_shown(ctx, id, dismissable, ctx.content_rect(), |ui| panel.show_with_footer(ui, footer_height, add_contents, add_footer))
}

/// A modal dialog in the middle of `room`, `show` drawing its panel (in TA Reborn's own look, its
/// window's too, wherever it is shown: see [`Panel::show_with_footer`]).
fn modal_shown<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, dismissable: bool, room: Rect, show: impl FnOnce(&mut Ui) -> PanelResponse<R>) -> PanelResponse<R> {
    crate::theme::reborn_on(ctx, || modal_in(ctx, Id::new(id), dismissable, room, show))
}

fn modal_in<R>(ctx: &egui::Context, id: Id, dismissable: bool, room: Rect, show: impl FnOnce(&mut Ui) -> PanelResponse<R>) -> PanelResponse<R> {
    // (Opening, as TA's panels did, with a servo's whirr: on the first frame shown.)
    let key = id.with("ta_ui::panel::opened");
    let pass = ctx.cumulative_pass_nr();
    let opened = ctx.data_mut(|d| {
        let last = d.get_temp::<u64>(key);
        d.insert_temp(key, pass);
        last.is_none_or(|last| last + 1 < pass)
    });
    if opened {
        crate::sound::play(ctx, crate::sound::UiSound::Panel);
    }
    let (t, _) = entrance_held(ctx, id, crate::motion::Pace::FULL.dialog_in, exits_run(ctx) && !settled(ctx, id));
    // Dialogs sit in the middle of their room: they grow from just short of their size
    // there, rising into place, as the screen behind darkens.
    let centre = room.center().to_vec2();
    let scale = 0.96 + 0.04 * t;
    let rise = TSTransform::from_translation(centre + vec2(0.0, DIALOG_RISE * (1.0 - t))) * TSTransform::from_scaling(scale) * TSTransform::from_translation(-centre);
    let backdrop = Color32::from_rgba_premultiplied(2, 4, 6, modal_dim(ctx)).gamma_multiply(t);
    let fresh = crate::fresh::just_up(ctx, id);
    let mut response = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false).anchor(Align2::CENTER_CENTER, room.center() - ctx.content_rect().center() + as_shown(ctx, id)))
        .frame(Frame::NONE)
        // Painted below over the whole screen, which egui's own would not cover once the
        // dialog is shown smaller to fit (see `fit_to_screen`).
        .backdrop_color(Color32::TRANSPARENT)
        .show(ctx, |ui| {
            let screen = ctx.layer_transform_to_global(ui.layer_id()).map_or(ctx.content_rect(), |to_global| to_global.inverse() * ctx.content_rect());
            ui.set_clip_rect(screen);
            ui.painter().rect_filled(screen, 0.0, backdrop);
            crate::pad::page_on(ctx, ui.layer_id());
            ui.multiply_opacity(t);
            ui.with_visual_transform(rise, show).inner
        });
    fit_to_screen(ctx, response.response.layer_id, response.inner.rect, room);
    settle(ctx, id, response.inner.rect);
    remember(ctx, response.response.layer_id, Leaves::Dialog { centre: room.center() });
    response.backdrop_response = crate::fresh::answer(response.backdrop_response, fresh);
    // (Escape held down closes nothing: the press that had a question asked went on to answer it.)
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key: Key::Escape, repeat: true, .. })));
    let beside = dismissable && response.backdrop_response.clicked();
    let dismissed = dismissable && response.should_close();
    let mut inner = response.inner;
    inner.beside = beside && !inner.exit;
    inner.exit |= dismissed;
    inner
}

/// The margin inside a floating [`strip`]: its frame and a gap.
pub fn strip_margin() -> Margin {
    let pad = metal::pipe_inset(STRIP_PIPE) + space::M;
    Margin::symmetric((pad + 4.0) as i8, pad as i8)
}

/// A floating strip (notices, the replay bar): the panel plate without a header, at a
/// fixed anchor.
pub fn strip<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, anchor: Align2, offset: Vec2, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    strip_area(Area::new(Id::new(id)).anchor(anchor, offset), ctx, 1.0, add_contents)
}

/// [`strip`], `t` (0 to 1) of the way into view: faded and dropping into place.
pub fn strip_shown<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, anchor: Align2, offset: Vec2, t: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    strip_area(Area::new(Id::new(id)).anchor(anchor, offset), ctx, t.clamp(0.0, 1.0), add_contents)
}

/// A floating strip in a free band of a page (`slot`): centred on `centre_x` where it fits,
/// moved along to keep inside the band, its text wrapping at the band's width; it fades and
/// drops into place when it comes into view.
pub fn strip_in<R>(ctx: &egui::Context, id: impl Hash + std::fmt::Debug, slot: Rect, centre_x: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::new(id);
    let (t, _) = entrance(ctx, id, PAGE_TIME);
    let area = Area::new(id).pivot(Align2::CENTER_TOP).fixed_pos(pos2(centre_x, slot.min.y)).constrain_to(slot).fade_in(false);
    let width = (slot.width() - strip_margin().sum().x).max(160.0);
    strip_area(area, ctx, t, |ui| {
        ui.set_max_width(width);
        add_contents(ui)
    })
}

/// A strip's glass in `area`, round `add_contents`: `t` (0 to 1) of the way into view,
/// faded and dropping into place. It is the palette's panel: the HUD's strips (the replay
/// bar, the chat, the goals) take a theme's, as their lettering does ([`crate::theme::hud`]).
fn strip_area<R>(area: Area, ctx: &egui::Context, t: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    area.order(Order::Foreground)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            ui.with_visual_transform(TSTransform::from_translation(vec2(0.0, -8.0 * (1.0 - t))), |ui| {
                let background = ui.painter().add(Shape::Noop);
                let inner = Frame::new().inner_margin(strip_margin()).show(ui, add_contents);
                let rect = inner.response.rect;
                let shadow = Shape::Rect(Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(140) }.as_shape(rect, CornerRadius::ZERO));
                let shapes = match art() {
                    Some(art) => vec![shadow, art_shapes(rect, &art, STRIP_ART_SCALE)],
                    None => vec![shadow, metal::screen(ui.ctx(), rect, STRIP_PIPE, pal().panel, &[])],
                };
                ui.painter().set(background, Shape::Vec(shapes));
                inner.inner
            })
            .inner
        })
        .inner
}

// ---- Buttons -------------------------------------------------------------------------------

/// "BACK": a button with an arrow to the left before its word.
pub fn back_button(ui: &mut Ui, label: &str) -> Response {
    let label = t(label);
    let text = back_lettering(ui, label);
    let size = vec2(text.size().x + BACK_AROUND, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    reveal_focus(ui, &response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Back);
    }
    if ui.is_rect_visible(rect) {
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.1);
        let hot = hot.max(crate::widgets::press_light(ui, &response));
        let down = response.is_pointer_button_down_on();
        let painter = ui.painter();
        painter.add(metal::slab(ui.ctx(), rect, Slab::Plain, hot, down));
        let color = Slab::Plain.text(hot);
        // (The arrow and the word together in the middle.)
        let left = rect.center().x - (text.size().x + BACK_ARROW) / 2.0;
        let tip = pos2(left, rect.center().y);
        painter.add(Shape::convex_polygon(vec![tip, tip + vec2(6.0, -4.5), tip + vec2(6.0, 4.5)], if down { ON_LIVE } else { color }, Stroke::NONE));
        let center = pos2(left + BACK_ARROW + text.size().x / 2.0, rect.center().y);
        metal::slab_text(painter, center, text, color, down);
        focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// What a [`back_button`]'s arrow takes before its word, and all there is beside the word.
const BACK_ARROW: f32 = 13.0;
const BACK_AROUND: f32 = 54.0;

/// A [`back_button`]'s lettering (`label` translated).
fn back_lettering(ui: &Ui, label: &str) -> std::sync::Arc<egui::Galley> {
    galley(ui, RichText::new(label).font(strong(13.5)))
}

/// How wide a [`back_button`] lettered `label` is.
pub fn back_button_width(ui: &Ui, label: &str) -> f32 {
    back_lettering(ui, t(label)).size().x + BACK_AROUND
}

/// The button a page is for ("START BATTLE"): its words in worn cream metal between bolted ends, five lamps at its
/// right, alight while it can be pressed; dim and inert when `enabled` is false.
pub fn hero_button(ui: &mut Ui, label: &str, size: Vec2, enabled: bool) -> Response {
    hero_button_lit(ui, label, size, enabled, 1.0)
}

/// [`hero_button`] with `lit` (0 to 1) of its lamps alight: one that is pressed by itself once they are out.
pub fn hero_button_lit(ui: &mut Ui, label: &str, size: Vec2, enabled: bool, lit: f32) -> Response {
    let label = t(label);
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    reveal_focus(ui, &response);
    crate::pad::main_control(&response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::BigButton);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), enabled && response.hovered(), 0.15);
    let hot = hover.max(crate::widgets::press_light(ui, &response) * 1.6).min(1.0);
    crate::widgets::paint_great_button(ui, ui.painter(), rect, label, crate::widgets::GreatLook {
        slab: Slab::Plain,
        letters: crate::widgets::PAGE_LETTERS,
        hot,
        down: enabled && response.is_pointer_button_down_on(),
        colour: if enabled { TEXT_BRIGHT } else { STEEL_DIM },
        lamps: Some(std::array::from_fn(|k| if enabled { (lit * 5.0 - k as f32).clamp(0.0, 1.0) } else { 0.0 })),
        light: Lamp::Green,
        off: !enabled,
    });
    focus_ring(ui, &response, rect);
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

// ---- Lists ---------------------------------------------------------------------------------

/// The height of a [`list_row`].
pub const LIST_ROW: f32 = 28.0;

/// The step the Up and Down arrow keys take through a list this frame (-1 up, 1 down, 0), while
/// nothing else has the keyboard: no widget focused (a search or a chat being typed in), no
/// drop-down open, no dialog over the list (the keys chose another map behind SKIRMISH's rules, and
/// behind the lobby's question, for everyone in it).
pub fn list_arrows(ui: &Ui) -> isize {
    if ui.memory(|m| m.focused().is_some()) || egui::Popup::is_any_open(ui.ctx()) || dialog_over(ui.ctx(), ui.layer_id()) {
        return 0;
    }
    ui.input(|i| i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize)
}

/// The entry of `order` (a list's entries that may be chosen, in the order it shows them) `step`
/// on from `current`: from none of them, the first going down and the last going up; none past
/// either end, or with no step.
pub fn step_through<T: PartialEq + Copy>(order: &[T], current: T, step: isize) -> Option<T> {
    if step == 0 || order.is_empty() {
        return None;
    }
    let to = match order.iter().position(|&e| e == current) {
        Some(at) => at.checked_add_signed(step).filter(|&to| to < order.len())?,
        None if step > 0 => 0,
        None => order.len() - 1,
    };
    Some(order[to])
}

/// A full-width selectable row: `label` on the left, `detail` right-aligned. The one chosen
/// has green light behind it; disabled ones are dimmed and inert.
pub fn list_row(ui: &mut Ui, selected: bool, enabled: bool, label: RichText, detail: Option<RichText>) -> Response {
    row(ui, selected, enabled, None, label, None, detail)
}

/// [`list_row`] numbered `n` of `count`: the numbers in a column of figures, right-aligned,
/// the names after them all starting at one place.
pub fn numbered_row(ui: &mut Ui, selected: bool, enabled: bool, n: usize, count: usize, label: RichText, detail: Option<RichText>) -> Response {
    row(ui, selected, enabled, Some((n, count)), label, None, detail)
}

/// [`list_row`] with a tag before its detail: a few letters, already translated, in a small dark
/// slot of their colour (where a map comes from: "CC").
pub fn tagged_row(ui: &mut Ui, selected: bool, enabled: bool, label: RichText, tag: Option<(&str, Color32)>, detail: Option<RichText>) -> Response {
    row(ui, selected, enabled, None, label, tag, detail)
}

fn row(ui: &mut Ui, selected: bool, enabled: bool, number: Option<(usize, usize)>, label: RichText, tag: Option<(&str, Color32)>, detail: Option<RichText>) -> Response {
    let height = LIST_ROW;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), if enabled { Sense::click() } else { Sense::hover() });
    let text = match number {
        Some((n, _)) => format!("{n} {}", label.text()),
        None => label.text().to_owned(),
    };
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, enabled, selected, &text));
    reveal_focus(ui, &response);
    if response.clicked() && !selected {
        sound::play(ui.ctx(), UiSound::Toggle);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hot = enabled && response.hovered();
    let painter = ui.painter();
    row_state(painter, rect, selected, hot);
    let color = if !enabled {
        STEEL_DIM
    } else if selected {
        CREAM_BRIGHT
    } else if hot {
        TEXT_BRIGHT
    } else {
        TEXT
    };
    let right = detail.map(|d| galley(ui, d));
    // The number's column, as wide as the largest number's figures.
    let lead = match number {
        Some((n, count)) => {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let column = count.max(1).to_string().len() as f32 * crate::widgets::figure_width(painter, &font);
            crate::widgets::paint_figures(painter, rect.min.x + 12.0 + column, rect.center().y, &n.to_string(), &font, color);
            column + 10.0
        }
        None => 0.0,
    };
    // The tag's lettering and its slot's width (its letters and 5 a side).
    let tag = tag.map(|(text, tint)| {
        let tint = if enabled { tint } else { STEEL_DIM };
        let text = galley(ui, RichText::new(text).font(strong(9.5)).color(tint));
        let width = text.size().x + 10.0;
        (text, tint, width)
    });
    let right_width = right.as_ref().map_or(0.0, |g| g.size().x + 12.0);
    let tag_width = tag.as_ref().map_or(0.0, |(_, _, width)| width + 8.0);
    let room = rect.width() - 24.0 - lead - right_width - tag_width;
    // (A long name a little smaller before it is cut short.)
    let mut words = galley(ui, label.clone());
    if words.size().x > room {
        words = crate::widgets::fitted_galley(ui, |size| label.clone().size(size), egui::TextStyle::Body.resolve(ui.style()).size, room, 0.84);
    }
    painter.galley(pos2(rect.min.x + 12.0 + lead, rect.center().y - words.size().y / 2.0), words, color);
    if let Some((text, tint, width)) = tag {
        // (Its right end 8 before the detail, or at the row's margin.)
        let end = rect.max.x - 10.0 - right.as_ref().map_or(0.0, |g| g.size().x + 8.0);
        let slot = Rect::from_min_max(pos2(end - width, rect.center().y - 8.0), pos2(end, rect.center().y + 8.0));
        painter.rect(slot, CornerRadius::ZERO, Color32::from_black_alpha(90), Stroke::new(1.0, tint.gamma_multiply(0.45)), egui::StrokeKind::Inside);
        painter.galley((slot.center() - text.size() / 2.0).round(), text, tint);
    }
    if let Some(right) = right {
        painter.galley(pos2(rect.max.x - 10.0 - right.size().x, rect.center().y - right.size().y / 2.0), right, if enabled { STEEL } else { STEEL_DIM });
    }
    focus_ring(ui, &response, rect.shrink(7.0));
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// One of the choices of a list that says what each of them comes to: its `name`, `about` it in a sentence or two under
/// that (nothing: it is a line high), and `tag` at its right, a word ("STANDARD"); all of them translated. The one chosen
/// has green light behind it.
pub fn choice(ui: &mut Ui, name: &str, about: &str, tag: Option<&str>, on: bool) -> Response {
    const IN: f32 = 12.0;
    let (width, enabled) = (ui.available_width(), ui.is_enabled());
    let tag = tag.map(|tag| galley(ui, RichText::new(tag).font(label(10.5))));
    let room = width - 2.0 * IN - tag.as_ref().map_or(0.0, |tag| tag.size().x + 10.0);
    let title = crate::widgets::fitted_galley(ui, |size| RichText::new(name).font(value(size)), 15.0, room.max(1.0), 0.75);
    let words = (!about.is_empty()).then(|| wrapped_galley(ui, RichText::new(about).font(body(12.5)), (width - 2.0 * IN).max(1.0)));
    let height = words.as_ref().map_or(LIST_ROW, |words| (title.size().y + words.size().y + 13.0).round());
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, enabled, on, if about.is_empty() { name.to_owned() } else { format!("{name}: {about}") }));
    reveal_focus(ui, &response);
    if response.clicked() {
        sound::play(ui.ctx(), UiSound::Toggle);
    }
    if ui.is_rect_visible(rect) {
        let hot = enabled && (response.hovered() || response.has_focus());
        let painter = ui.painter();
        row_state(painter, rect, on, hot);
        let top = if words.is_some() { rect.min.y + 6.0 } else { rect.center().y - title.size().y / 2.0 };
        let level = top + title.size().y / 2.0;
        painter.galley(pos2(rect.min.x + IN, top), title, if on { CREAM_BRIGHT } else if hot { TEXT_BRIGHT } else { TEXT });
        if let Some(words) = words {
            painter.galley(pos2(rect.min.x + IN, rect.max.y - 7.0 - words.size().y), words, if hot || on { STEEL } else { STEEL_DIM });
        }
        if let Some(tag) = tag {
            painter.galley(pos2(rect.max.x - IN - tag.size().x, level - tag.size().y / 2.0), tag, STEEL_DIM);
        }
        focus_ring(ui, &response, rect.shrink(4.0));
    }
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// Under a row of a list, what state it is in: chosen, green light from its left fading across it (as every list
/// marks its choice); pointed at, a fainter one.
pub fn row_state(painter: &egui::Painter, rect: Rect, selected: bool, hot: bool) {
    if !selected && !hot {
        return;
    }
    let live = pal().live;
    let light = |a: f32| live.gamma_multiply(a * if selected { 1.0 } else { 0.42 });
    let bend = rect.min.x + rect.width() * 0.7;
    crate::widgets::gradient_h(painter, Rect::from_min_max(rect.min, pos2(bend, rect.max.y)), light(0.27), light(0.09));
    crate::widgets::gradient_h(painter, Rect::from_min_max(pos2(bend, rect.min.y), rect.max), light(0.09), light(0.02));
    if selected {
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, rect.height())), CornerRadius::ZERO, pal().live);
    }
}

/// A recess for lists and text (the map list, a briefing): warm near-black glass.
pub fn well<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let background = ui.painter().add(Shape::Noop);
    let inner = Frame::new().inner_margin(Margin::same(6)).show(ui, add_contents);
    ui.painter().set(background, metal::well(inner.response.rect, INSET));
    inner.inner
}

// ---- Text ----------------------------------------------------------------------------------

/// A key as a small worn plate ("Ctrl+F1", "Right-click").
pub fn keycap(ui: &mut Ui, text: &str) -> Response {
    let text = galley(ui, RichText::new(text).font(strong(12.0)));
    let size = vec2(text.size().x + 14.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), rect, Slab::Plate, 0.0, false));
    metal::slab_text(painter, rect.center() - vec2(0.0, 0.5), text, Slab::Plate.text(0.0), false);
    response
}

/// A dialog's keys, at its foot: each key as a cap and what it does ("Esc" "RESUME"), in a line
/// that wraps where the dialog is narrow.
pub fn key_hints(ui: &mut Ui, hints: &[(&str, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        for (i, (key, does)) in hints.iter().enumerate() {
            if i > 0 {
                ui.add_space(10.0);
            }
            // (Each pair whole on its line.)
            let label = galley(ui, RichText::new(t(does)).font(strong(11.5)).color(STEEL));
            let cap = galley(ui, RichText::new(*key).font(strong(12.0))).size().x + 14.0;
            let width = cap + 6.0 + label.size().x;
            if ui.available_width() < width && ui.cursor().min.x > ui.min_rect().min.x + 1.0 {
                ui.end_row();
            }
            ui.scope(|ui| {
                ui.set_max_width(width);
                ui.horizontal(|ui| {
                    keycap(ui, key);
                    let (rect, _) = ui.allocate_exact_size(label.size(), Sense::hover());
                    ui.painter().galley(rect.min, label, STEEL);
                });
            });
        }
    });
}

/// A section heading inside panels (see [`crate::widgets::card_title`]): set apart from what
/// comes before it, so it reads with what follows.
pub fn section(ui: &mut Ui, title: &str) {
    if ui.cursor().min.y > ui.min_rect().min.y + 1.0 {
        ui.add_space(space::L);
    }
    crate::widgets::card_title(ui, title);
}

/// A hairline across the available width.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().add(metal::seam(rect.x_range(), rect.center().y));
}

// ---- Settings ------------------------------------------------------------------------------

/// Caption above a control, with an optional hint below it.
pub fn setting(ui: &mut Ui, label: &str, hint: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let top = ui.cursor().min.y;
    ui.label(crate::widgets::caption(label));
    add(ui);
    if let Some(hint) = hint {
        crate::widgets::pretty_label(ui, RichText::new(t(hint)).font(body(12.5)).color(STEEL_DIM));
    }
    crate::scroll::keep_together(ui, Rect::from_x_y_ranges(ui.min_rect().x_range(), top..=ui.min_rect().max.y));
    ui.add_space(10.0);
}

/// Caption and hint on the left, a switch on the right. Returns whether it changed.
pub fn switch_row(ui: &mut Ui, label: &str, hint: &str, value: &mut bool) -> bool {
    let mut changed = false;
    let row = ui.horizontal(|ui| {
        // The hint wraps short of the switch instead of running under it.
        let text_width = (ui.available_width() - 110.0).max(120.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_width);
            ui.label(crate::widgets::caption(label));
            if !hint.is_empty() {
                crate::widgets::pretty_label(ui, RichText::new(t(hint)).font(body(12.5)).color(STEEL_DIM));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed = crate::widgets::toggle_named(ui, value, label).changed();
        });
    });
    crate::scroll::keep_together(ui, row.response.rect);
    ui.add_space(10.0);
    changed
}

// ---- Backgrounds ---------------------------------------------------------------------------

/// `rect` darkened as `dark` says (0..1 at a place 0..1 across and down it), in one mesh of
/// `across` × `down` parts.
pub fn shade(rect: Rect, across: u32, down: u32, dark: impl Fn(f32, f32) -> f32) -> Shape {
    let mut mesh = egui::Mesh::default();
    for j in 0..=down {
        for i in 0..=across {
            let (u, v) = (i as f32 / across as f32, j as f32 / down as f32);
            let alpha = (dark(u, v).clamp(0.0, 1.0) * 255.0).round() as u8;
            mesh.colored_vertex(rect.min + vec2(u * rect.width(), v * rect.height()), Color32::from_black_alpha(alpha));
        }
    }
    for j in 0..down {
        for i in 0..across {
            let at = j * (across + 1) + i;
            mesh.add_triangle(at, at + 1, at + across + 1);
            mesh.add_triangle(at + 1, at + across + 2, at + across + 1);
        }
    }
    Shape::mesh(mesh)
}

/// A shade's fall from all of it (`s` 0) to none of it (1 and on), level at both ends: a straight
/// gradient shows an edge where it stops.
pub fn shade_fall(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    (1.0 - s * s).powi(2)
}

/// How dark a [`modal`]'s backdrop is (alpha): the screen behind a dialog that takes the input.
pub const MODAL_DIM: u8 = 178;

/// How dark [`modal`]s' backdrops are (alpha) from now on: lighter behind a picture that steps
/// back from its dialogs itself (the battle's, blurred and graded down). [`MODAL_DIM`] until set.
pub fn set_modal_dim(ctx: &Context, dim: u8) {
    ctx.data_mut(|d| d.insert_temp(Id::new("ta_ui::panel::modal_dim"), dim));
}

fn modal_dim(ctx: &Context) -> u8 {
    ctx.data(|d| d.get_temp(Id::new("ta_ui::panel::modal_dim"))).unwrap_or(MODAL_DIM)
}

/// How much a page's backdrop darkens the battle (alpha) in the middle of the screen and in its
/// corners: lighter than a [`modal`]'s, the battle going on behind.
const PAGE_DIM_MIDDLE: f32 = 64.0;
const PAGE_DIM_CORNERS: f32 = 128.0;

/// Darkens the battle behind a page (`amount` 0 to 1), more towards the screen's edges and
/// corners, so the page is the clear focus with the battle still going on behind it.
pub fn page_backdrop(painter: &egui::Painter, rect: Rect, amount: f32) {
    const ACROSS: u32 = 16;
    const DOWN: u32 = 9;
    let mut mesh = egui::Mesh::default();
    let (centre, half) = (rect.center(), rect.size() / 2.0);
    for j in 0..=DOWN {
        for i in 0..=ACROSS {
            let p = pos2(rect.min.x + rect.width() * i as f32 / ACROSS as f32, rect.min.y + rect.height() * j as f32 / DOWN as f32);
            // (1 at the middle of each edge.)
            let d = vec2((p.x - centre.x) / half.x, (p.y - centre.y) / half.y).length();
            let s = ((d - 0.35) / 0.95).clamp(0.0, 1.0);
            let a = amount * (PAGE_DIM_MIDDLE + (PAGE_DIM_CORNERS - PAGE_DIM_MIDDLE) * s * s * (3.0 - 2.0 * s));
            // (The modal's cool black.)
            mesh.colored_vertex(p, Color32::from_rgba_premultiplied((a * 2.0 / 150.0) as u8, (a * 4.0 / 150.0) as u8, (a * 6.0 / 150.0) as u8, a as u8));
        }
    }
    for j in 0..DOWN {
        for i in 0..ACROSS {
            let k = j * (ACROSS + 1) + i;
            mesh.add_triangle(k, k + 1, k + ACROSS + 2);
            mesh.add_triangle(k, k + ACROSS + 2, k + ACROSS + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A soft dark pool under text straight on the battle (a caption's line), `rect` the text's: all of
/// it under the words, falling off slowly round them, no edge to it.
pub fn scrim(rect: Rect) -> Shape {
    const REACH: f32 = 58.0;
    let whole = rect.expand(REACH);
    let away = |at: f32, from: f32, to: f32| (from - at).max(at - to).max(0.0);
    shade(whole, 28, 16, |u, v| {
        let p = whole.min + vec2(u * whole.width(), v * whole.height());
        0.52 * shade_fall(away(p.x, rect.min.x, rect.max.x).hypot(away(p.y, rect.min.y, rect.max.y)) / REACH)
    })
}

/// A title in the display font, outlined and shadowed as TA's are, for text straight on
/// the battle.
pub fn shadowed_title(painter: &egui::Painter, pos: Pos2, text: &str, size: f32, color: Color32) -> Rect {
    let galley = painter.layout_no_wrap(t(text).to_owned(), display(size), color);
    let rect = Rect::from_min_size(pos, galley.size());
    for (dx, dy, a) in [(0.0, 4.0, 90), (2.0, 6.0, 50)] {
        painter.galley_with_override_text_color(pos + vec2(dx, dy), galley.clone(), Color32::from_black_alpha(a));
    }
    metal::embossed(painter, pos, galley, color);
    rect
}

/// A title with a soft coloured glow (VICTORY, DEFEAT), centred in the available width.
pub fn glow_title(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    let galley = galley(ui, RichText::new(t(text)).font(display(size)));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    let pos = pos2(rect.center().x - galley.size().x / 2.0, rect.min.y);
    let painter = ui.painter();
    // The glow: the title's letters blurred (made once for the title and its size), in its
    // colour behind it. (Sharp copies of the title round it showed as bands following each
    // letter's outline.)
    if let Some((glow, reach)) = glow_mask(ui.ctx(), &galley, size * 0.065) {
        painter.image(glow.id(), Rect::from_min_size(pos - vec2(reach, reach), galley.size() + vec2(reach, reach) * 2.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color.gamma_multiply(0.85));
    }
    metal::embossed(painter, pos, galley, color);
    response
}

/// `galley`'s letters (as the font's atlas has them) blurred by `sigma` points, in white with
/// the coverage for alpha, and how far the picture reaches past the galley's box (points); kept
/// for the text, its font and the screen's scale.
fn glow_mask(ctx: &egui::Context, galley: &egui::Galley, sigma: f32) -> Option<(egui::TextureHandle, f32)> {
    let ppp = ctx.pixels_per_point();
    let key = Id::new(("glow_title", galley.job.text.as_str(), galley.job.sections.first().map(|s| s.format.font_id.size.to_bits()), ppp.to_bits(), sigma.to_bits()));
    if let Some(found) = ctx.data(|d| d.get_temp::<(egui::TextureHandle, f32)>(key)) {
        return Some(found);
    }
    let reach = (sigma * 3.0).ceil();
    let pad = (reach * ppp).ceil() as usize;
    let (w, h) = ((galley.size().x * ppp).ceil() as usize + 2 * pad, (galley.size().y * ppp).ceil() as usize + 2 * pad);
    if w * h == 0 || w * h > 4096 * 1024 {
        return None;
    }
    // The letters' coverage, from the atlas, where each is drawn.
    let mut mask = vec![0.0f32; w * h];
    // (A copy of the atlas, once for the title.)
    let atlas = ctx.fonts(|fonts| fonts.image());
    {
        for row in &galley.rows {
            for glyph in &row.row.glyphs {
                let uv = glyph.uv_rect;
                if uv.is_nothing() {
                    continue;
                }
                let at = (row.pos + glyph.pos.to_vec2() + uv.offset) * ppp;
                let (x0, y0) = ((at.x.round() as isize) + pad as isize, (at.y.round() as isize) + pad as isize);
                for ty in uv.min[1] as usize..uv.max[1] as usize {
                    for tx in uv.min[0] as usize..uv.max[0] as usize {
                        let (x, y) = (x0 + (tx - uv.min[0] as usize) as isize, y0 + (ty - uv.min[1] as usize) as isize);
                        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && tx < atlas.size[0] && ty < atlas.size[1] {
                            let cover = atlas.pixels[ty * atlas.size[0] + tx].a() as f32 / 255.0;
                            let m = &mut mask[y as usize * w + x as usize];
                            *m = m.max(cover);
                        }
                    }
                }
            }
        }
    }
    // Blurred, across then down (a Gaussian's weights).
    let s = sigma * ppp;
    let radius = (s * 3.0).ceil() as isize;
    let kernel: Vec<f32> = (-radius..=radius).map(|i| (-(i * i) as f32 / (2.0 * s * s)).exp()).collect();
    let total: f32 = kernel.iter().sum();
    let blur = |src: &[f32], step: (usize, usize), len: usize, lines: usize| -> Vec<f32> {
        let mut out = vec![0.0f32; src.len()];
        for line in 0..lines {
            for i in 0..len {
                let mut sum = 0.0;
                for (k, wgt) in kernel.iter().enumerate() {
                    let j = i as isize + k as isize - radius;
                    if j >= 0 && (j as usize) < len {
                        sum += src[line * step.1 + j as usize * step.0] * wgt;
                    }
                }
                out[line * step.1 + i * step.0] = sum / total;
            }
        }
        out
    };
    let across = blur(&mask, (1, w), w, h);
    let down = blur(&across, (w, 1), h, w);
    let pixels: Vec<Color32> = down.iter().map(|&a| Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8)).collect();
    let texture = ctx.load_texture("glow_title", egui::ColorImage::new([w, h], pixels), egui::TextureOptions::LINEAR);
    let reach = pad as f32 / ppp;
    ctx.data_mut(|d| d.insert_temp(key, (texture.clone(), reach)));
    Some((texture, reach))
}

/// Construction activity with no known percentage. Reduced-motion mode keeps a
/// static unfinished section; hidden or background rails never request frames.
pub fn busy_bar(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(1.0), 16.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::new(egui::WidgetType::ProgressIndicator));
    crate::progress::paint(ui, rect, None, true);
    response
}

/// Construction progress with a readable percentage; narrow layouts keep valid geometry.
pub fn progress_bar(ui: &mut Ui, fraction: f32, width: f32) -> Response {
    let fraction = crate::progress::fraction(fraction);
    let width = width.min(ui.available_width()).max(1.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
    let label = format!("{:.0}%", fraction * 100.0);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, ui.is_enabled(), &label));
    let label_width = width.min(48.0);
    let rail = Rect::from_min_max(rect.min, pos2((rect.max.x - label_width).max(rect.min.x), rect.max.y)).shrink2(vec2(0.0, 4.0));
    crate::progress::paint(ui, rail, Some(fraction), true);
    ui.painter().with_clip_rect(ui.clip_rect().intersect(rect)).text(pos2(rect.max.x, rect.center().y), Align2::RIGHT_CENTER, label, strong(13.0), TEXT_BRIGHT);
    response
}

/// A panel width that fits the screen: `preferred`, or less on a narrow window.
pub fn fit_width(ctx: &egui::Context, preferred: f32) -> f32 {
    preferred.min(ctx.content_rect().width() - 96.0).max(320.0)
}

/// A list or text height that fits the screen: the window height minus `reserved`, between
/// `min` and `max`.
pub fn fit_height(ctx: &egui::Context, reserved: f32, min: f32, max: f32) -> f32 {
    (ctx.content_rect().height() - reserved).clamp(min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_keys_step_through_a_lists_choices_in_its_order() {
        let shown = [4, 1, 7];
        assert_eq!(step_through(&shown, 1, 1), Some(7));
        assert_eq!(step_through(&shown, 1, -1), Some(4));
        assert_eq!(step_through(&shown, 7, 1), None, "no further than the end");
        assert_eq!(step_through(&shown, 4, -1), None);
        assert_eq!(step_through(&shown, 9, 1), Some(4), "from one not shown: the first going down");
        assert_eq!(step_through(&shown, 9, -1), Some(7), "the last going up");
        assert_eq!(step_through(&shown, 1, 0), None);
        assert_eq!(step_through::<i32>(&[], 1, 1), None);
    }

    /// An entry of a list is the same control on its way in and in its place: pressed on the way, it has
    /// its click as it is let go of there.
    #[test]
    fn a_button_pressed_on_its_way_in_has_its_click() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let frame = |time: f64, events: Vec<egui::Event>| {
            let mut entry = None;
            ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(time), events, ..Default::default() }, |ui| {
                entry = Some(stagger(ui, 1.0, 0, 0.0, vec2(60.0, 0.0), |ui| ui.button("an entry")));
            })
            .drop_without_applying_deltas();
            entry.unwrap()
        };
        let there = 1.0 + PAGE_TIME as f64;
        frame(1.0, Vec::new());
        let coming = frame(there - 0.08, Vec::new());
        let pos = coming.rect.center();
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        assert!(frame(there - 0.06, vec![egui::Event::PointerMoved(pos), button(true)]).is_pointer_button_down_on());
        let arrived = frame(there + 0.06, vec![button(false)]);
        assert!(arrived.clicked() && arrived.id == coming.id && arrived.rect == coming.rect);
    }

    /// In season a page has something of it on its frame, over no word of its own; a dialog stays as it is, and so does all
    /// that is no page.
    #[test]
    fn a_page_is_dressed_and_a_dialog_is_not() {
        for seasonal_theme in crate::seasonal::tests::THEMES {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, true);
            let settings = ta_config::Launcher { seasonal_theme, ..Default::default() };
            for size in [vec2(800.0, 600.0), vec2(1280.0, 720.0), vec2(1920.0, 1080.0)] {
                for page in [true, false] {
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                    let mut time = 0.0;
                    let mut shown = || {
                        time += 0.4;
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), max_texture_side: Some(8192), ..Default::default() };
                        let mut output = ctx.run_ui(input, |ui| {
                            crate::seasonal::begin(ui.ctx(), &settings, false);
                            let panel = Panel::new("CAMPAIGNS").width(0.7 * size.x).exit(if page { Exit::Back } else { Exit::Close });
                            let holds = |ui: &mut Ui| { ui.label("Its first line, right under the frame"); ui.allocate_space(vec2(100.0, 200.0)); };
                            if page { super::page(ui.ctx(), "campaigns", panel, holds); } else { modal(ui.ctx(), "a question", panel, true, holds); }
                        });
                        output.textures_delta.clear();
                        output.shapes
                    };
                    while { shown(); !crate::seasonal::idle(&ctx) } {
                        assert!(std::time::Instant::now() < until, "the season never comes");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    shown();
                    let there = shown();
                    let what = format!("{seasonal_theme:?} at {size:?}, a page {page}");
                    assert!(there.iter().any(|shape| matches!(&shape.shape, Shape::Text(text) if text.galley.text() == "CAMPAIGNS")), "{what}: no title");
                    assert_eq!(!crate::seasonal::hangs(&ctx, &there).is_empty(), page, "{what}");
                    assert_eq!(crate::seasonal::over(&ctx, &there), Vec::<String>::new(), "{what}");
                }
            }
        }
    }

    /// A title too long for its panel even at its smallest goes on over more lines, all of it inside the
    /// panel and clear of the way out (a skin's name of eighty letters in the question before it is
    /// removed went under the ×, its question mark off the panel); a shorter one keeps to one line.
    #[test]
    fn a_long_title_goes_on_over_more_lines_inside_its_panel() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        // The title's lines, its letters' rectangle and the panel's.
        let show = |title: &str| {
            let mut shown = None;
            for _ in 0..2 {
                let mut panel = Rect::NOTHING;
                let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() }, |ui| {
                    panel = Panel::new(title).width(420.0).exit(Exit::Close).show(ui, |ui| ui.allocate_space(vec2(100.0, 40.0))).rect;
                });
                output.textures_delta.clear();
                shown = output.shapes.iter().find_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.text() == title => Some((text.galley.rows.len(), text.galley.rect.translate(text.pos.to_vec2()), panel)),
                    _ => None,
                });
            }
            shown.expect("the title")
        };
        let (lines, _, one) = show("Remove Desert?");
        assert_eq!(lines, 1);
        for title in [format!("Remove {}?", "WWWWWWWW ".repeat(9)), format!("Remove {}?", "W".repeat(80))] {
            let (lines, words, panel) = show(&title);
            assert!(lines > 1 && words.height() > 30.0, "{lines} lines, {words:?}");
            assert_eq!(panel.width(), one.width(), "the panel as wide as ever");
            assert!(words.left() > panel.left() && words.right() <= panel.right() - 26.0 - space::S, "{words:?} in {panel:?}");
        }
    }

    /// The way out stands level with the capitals of the title, whether that stands alone or over a line of its own.
    #[test]
    fn the_way_out_is_level_with_the_title() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        // (Not interface text: kept out of the languages' template.)
        let (title, under) = (String::from("A PAGE"), String::from("UNDER IT"));
        for exit in [Exit::Close, Exit::Back] {
            for subtitle in [None, Some(under.as_str())] {
                let mut level = None;
                for _ in 0..2 {
                    let mut way_out = None;
                    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() }, |ui| {
                        let panel = Panel { subtitle, ..Panel::new(&title).width(420.0).exit(exit) };
                        panel.show(ui, |ui| ui.allocate_space(vec2(100.0, 40.0)));
                        // (Words can be marked with the pointer too: it is the last at the right.)
                        way_out = ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id()).filter(|w| w.sense.senses_click()).map(|w| w.rect).max_by(|a, b| a.max.x.total_cmp(&b.max.x)));
                    });
                    output.textures_delta.clear();
                    // (The last of the title's letters are its own, over those of its edge and its shadow.)
                    let letters = output.shapes.iter().rev().find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.text() == title => { let (head, foot) = metal::cap_band(&text.galley); Some(text.pos.y + (head + foot) / 2.0) }
                        _ => None,
                    });
                    level = way_out.zip(letters);
                }
                let (way_out, letters) = level.expect("a title and a way out");
                assert!((way_out.center().y - letters).abs() < 1.5, "{exit:?} {subtitle:?}: {way_out:?}, the letters' middle at {letters}");
            }
        }
    }

    /// A frame of a page with a BACK, a button in it and a list, and over it a dialog with a button of
    /// its own if `dialog`: what the page's keys did (went back, went ahead, the list's step), and the
    /// page's button.
    fn keyed_frame(ctx: &Context, keys: &[(Key, bool)], dialog: bool) -> ((bool, bool, isize), Response) {
        // (Not interface text: kept out of the languages' template.)
        let title = String::from("A PAGE");
        let events = keys.iter().map(|&(key, pressed)| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }).collect();
        let (mut did, mut button) = ((false, false, 0), None);
        ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() }, |ui| {
            let page = Panel::new(&title).width(400.0).exit(Exit::Back).show(ui, |ui| {
                did.2 = list_arrows(ui);
                button = Some(ui.button("a button"));
            });
            did.1 = enter_goes_ahead(ui.ctx(), ui.layer_id());
            did.0 = page.exit;
            if dialog {
                modal(ui.ctx(), "over it", Panel::new(&title).width(200.0), false, |ui| ui.allocate_space(vec2(100.0, 40.0)));
            }
        })
        .drop_without_applying_deltas();
        (did, button.unwrap())
    }

    /// Enter goes ahead only while no control has the focus (it is that control's click then), when
    /// struck, not held from the page before; Escape goes back at its first press from a button, as
    /// from nothing.
    #[test]
    fn enter_goes_ahead_and_escape_back_as_they_are_struck() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        keyed_frame(&ctx, &[], false);
        assert_eq!(keyed_frame(&ctx, &[(Key::Enter, true)], false).0, (false, true, 0), "struck with nothing focused: ahead");
        assert_eq!(keyed_frame(&ctx, &[(Key::Enter, true)], false).0, (false, false, 0), "still held, its repeats go nowhere");
        keyed_frame(&ctx, &[(Key::Enter, false)], false);
        // The button focused: Enter is its click.
        let (_, button) = keyed_frame(&ctx, &[], false);
        ctx.memory_mut(|m| m.request_focus(button.id));
        keyed_frame(&ctx, &[], false);
        let (did, button) = keyed_frame(&ctx, &[(Key::Enter, true), (Key::Enter, false)], false);
        assert!(button.clicked() && did == (false, false, 0), "the button's click and no more: {did:?}");
        assert!(ctx.memory(|m| m.has_focus(button.id)));
        assert_eq!(keyed_frame(&ctx, &[(Key::Escape, true), (Key::Escape, false)], false).0, (true, false, 0), "back at the first press");
    }

    /// The keys are the dialog's while one is over the page: no arrow goes to the page's list, no Enter
    /// goes ahead, no Escape goes back.
    #[test]
    fn a_dialog_keeps_the_keys_from_the_page_under_it() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let tap = |key| [(key, true), (key, false)];
        keyed_frame(&ctx, &[], false);
        assert_eq!(keyed_frame(&ctx, &tap(Key::ArrowDown), false).0, (false, false, 1));
        assert_eq!(keyed_frame(&ctx, &tap(Key::ArrowUp), false).0, (false, false, -1));
        keyed_frame(&ctx, &[], true);
        keyed_frame(&ctx, &[], true);
        for key in [Key::ArrowDown, Key::ArrowUp, Key::Enter, Key::Escape] {
            assert_eq!(keyed_frame(&ctx, &tap(key), true).0, (false, false, 0), "{key:?}");
        }
        // Closed: the page's again, from the frame after.
        keyed_frame(&ctx, &[], false);
        assert_eq!(keyed_frame(&ctx, &tap(Key::ArrowDown), false).0, (false, false, 1));
    }

    /// A body taller than the panel scrolls; the footer under it stays inside the panel.
    #[test]
    fn a_footer_stays_in_sight_under_a_tall_body() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        // (Not interface text: kept out of the languages' template.)
        let title = String::from("A DIALOG");
        for frame in 0..3 {
            let mut panel_rect = Rect::NOTHING;
            let mut footer = Rect::NOTHING;
            ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() }, |ui| {
                let response = Panel::new(&title).width(400.0).max_height(360.0).show_with_footer(
                    ui,
                    40.0,
                    |ui| ui.allocate_space(vec2(400.0, 1000.0)),
                    |ui| ui.allocate_exact_size(vec2(400.0, 40.0), Sense::hover()).0,
                );
                panel_rect = response.rect;
                footer = response.inner.1;
            })
            .drop_without_applying_deltas();
            if frame == 2 {
                assert!(panel_rect.height() <= 361.0, "the panel kept to its height: {panel_rect:?}");
                assert!(panel_rect.contains_rect(footer), "the footer in sight: {footer:?} in {panel_rect:?}");
            }
        }
    }

    /// Frames of a page (`shown`) or none, at `time`, with [`exits`] after them as the game runs
    /// it: how many shapes the page's picture going out has, if it is going.
    fn frame_with_page(ctx: &Context, time: f64, shown: bool, dialog: bool) -> Option<usize> {
        let mut going = None;
        // (Not interface text: kept out of the languages' template.)
        let title = String::from("A PAGE");
        ctx.run_ui(egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() }, |ui| {
            if shown {
                if dialog {
                    modal(ui.ctx(), "test_dialog", Panel::new(&title).width(300.0), false, |ui| ui.allocate_space(vec2(300.0, 40.0)));
                } else {
                    page(ui.ctx(), "test_page", Panel::new(&title).width(300.0), |ui| ui.allocate_space(vec2(300.0, 40.0)));
                }
            }
            exits(ui.ctx());
            let layer = egui::LayerId::new(if dialog { Order::Foreground } else { Order::Middle }, Id::new(if dialog { "test_dialog" } else { "test_page" }).with("ta_ui::panel::going"));
            going = ui.ctx().graphics(|g| g.get(layer).map(|list| list.all_entries().filter(|s| !matches!(s.shape, Shape::Noop)).count())).filter(|&n| n > 0);
        })
        .drop_without_applying_deltas();
        going
    }

    /// A page no longer drawn goes out over a moment, as it last looked, and is gone after it;
    /// one drawn again has no ghost; a dialog closing does the same.
    #[test]
    fn a_page_or_dialog_that_is_left_goes_out_over_a_moment() {
        for dialog in [false, true] {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            for k in 0..4 {
                assert_eq!(frame_with_page(&ctx, k as f64 * 0.05, true, dialog), None, "shown: nothing going ({dialog})");
            }
            let first = frame_with_page(&ctx, 0.2, false, dialog);
            assert!(first.is_some_and(|n| n > 3), "left: its picture goes out ({dialog}): {first:?}");
            assert!(frame_with_page(&ctx, 0.26, false, dialog).is_some(), "still going a moment later ({dialog})");
            assert_eq!(frame_with_page(&ctx, 0.6, false, dialog), None, "gone after its time ({dialog})");
            // Shown again, and left again: it goes again; shown in the next frame, nothing goes.
            frame_with_page(&ctx, 1.0, true, dialog);
            frame_with_page(&ctx, 1.05, true, dialog);
            assert!(frame_with_page(&ctx, 1.1, false, dialog).is_some());
            assert_eq!(frame_with_page(&ctx, 1.15, true, dialog), None, "back again: no ghost of it ({dialog})");
        }
    }

    /// What comes in its place drawn at another scale (the game's menus, its options), a page goes
    /// out as large as it was.
    #[test]
    fn a_page_going_out_keeps_its_size_at_another_scale() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        for k in 0..4 {
            frame_with_page(&ctx, k as f64 * 0.05, true, false);
        }
        let ghost = egui::LayerId::new(Order::Middle, Id::new("test_page").with("ta_ui::panel::going"));
        for (zoom, scaling) in [(2.0, 0.5), (0.8, 1.25)] {
            ctx.set_zoom_factor(zoom);
            assert!(frame_with_page(&ctx, 0.2, false, false).is_some(), "it goes out");
            let to_global = ctx.layer_transform_to_global(ghost).unwrap();
            assert!((to_global.scaling - scaling).abs() < 0.001, "{to_global:?} at {zoom}");
        }
    }

    /// A page left for another that is still settling out of sight stays in view until the other is
    /// in sight (with reduced motion too, and then it is gone at once): never a frame with neither.
    #[test]
    fn a_page_left_waits_in_sight_for_the_one_coming_in() {
        // Whether `layer` shows anything this frame: a shape not faded to nothing, a text not
        // faded out.
        fn shows(ctx: &Context, layer: egui::LayerId) -> bool {
            ctx.graphics(|g| {
                g.get(layer).is_some_and(|list| {
                    list.all_entries().any(|c| match &c.shape {
                        Shape::Noop => false,
                        Shape::Text(text) => text.opacity_factor > 0.02 && text.override_text_color.or(Some(text.fallback_color)).is_some_and(|c| c.a() > 0),
                        _ => false,
                    })
                })
            })
        }
        for reduced in [false, true] {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, reduced);
            // (Not interface text: kept out of the languages' template.)
            let title = String::from("A PAGE");
            // A frame of page `which` at `time`: whether the first page's picture going out is in
            // sight, and whether the second page is.
            let frame = |time: f64, which: &str| {
                let mut out = (false, false);
                ctx.run_ui(egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() }, |ui| {
                    page(ui.ctx(), which, Panel::new(&title).width(300.0), |ui| ui.allocate_space(vec2(300.0, 40.0)));
                    exits(ui.ctx());
                    let ghost = egui::LayerId::new(Order::Middle, Id::new("first").with("ta_ui::panel::going"));
                    out.0 = ui.ctx().graphics(|g| g.get(ghost).is_some_and(|list| list.all_entries().any(|s| !matches!(s.shape, Shape::Noop))));
                    out.1 = shows(ui.ctx(), egui::LayerId::new(Order::Middle, Id::new("second")));
                })
                .drop_without_applying_deltas();
                out
            };
            for k in 0..8 {
                frame(k as f64 * 0.03, "first");
            }
            let mut time = 0.3;
            let mut second_seen = false;
            for _ in 0..20 {
                let (first, second) = frame(time, "second");
                assert!(first || second, "a frame with neither in sight at {time} ({reduced})");
                if reduced && second {
                    assert!(!first, "reduced motion: one or the other, not both");
                }
                second_seen |= second;
                time += 0.03;
            }
            assert!(second_seen, "the second came into sight ({reduced})");
            assert!(!frame(time + 1.0, "second").0, "the first's picture is gone in the end ({reduced})");
        }
    }

    /// With reduced motion, after a jump of the clock (a loading screen between) or once the
    /// screen has been forgotten, what is left is simply gone.
    #[test]
    fn nothing_goes_out_with_reduced_motion_or_after_the_screen_changed() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        frame_with_page(&ctx, 0.0, true, false);
        frame_with_page(&ctx, 0.05, true, false);
        assert_eq!(frame_with_page(&ctx, 0.1, false, false), None, "reduced motion");
        crate::motion::set_reduced(&ctx, false);
        frame_with_page(&ctx, 1.0, true, false);
        frame_with_page(&ctx, 1.05, true, false);
        assert_eq!(frame_with_page(&ctx, 3.0, false, false), None, "the clock jumped: it went with its screen");
        frame_with_page(&ctx, 4.0, true, false);
        frame_with_page(&ctx, 4.05, true, false);
        forget_exits(&ctx);
        assert_eq!(frame_with_page(&ctx, 4.1, false, false), None, "forgotten");
    }

    /// A page new to the screen is held out of sight until its layout comes out as it did the
    /// frame before, or for a few frames at most; once in sight it stays, however it grows; and
    /// shown again later, it settles again.
    #[test]
    fn a_new_page_is_held_until_its_layout_settles() {
        let ctx = Context::default();
        let id = Id::new("page");
        // Frames of the page laid out `height` tall (`None`: not drawn): whether it was in sight.
        let frame = |height: Option<f32>| {
            let mut seen = false;
            ctx.run_ui(egui::RawInput::default(), |ui| {
                if let Some(height) = height {
                    seen = settled(ui.ctx(), id);
                    settle(ui.ctx(), id, Rect::from_min_size(Pos2::ZERO, vec2(400.0, height)));
                }
            })
            .drop_without_applying_deltas();
            seen
        };
        // Measured unseen, then too short, then as it belongs: in sight once it is as before.
        let seen: Vec<bool> = [100.0, 300.0, 300.0, 300.0, 500.0, 300.0].into_iter().map(|h| frame(Some(h))).collect();
        assert_eq!(seen, [false, false, false, true, true, true], "held while it settles; then it stays");
        // Gone a frame and back: it settles again.
        frame(None);
        assert!(!frame(Some(300.0)));
        // A page that never comes out the same twice is in sight after a few frames all the same.
        frame(None);
        let seen: Vec<bool> = (0..8).map(|k| frame(Some(100.0 + k as f32 * 10.0))).collect();
        let first = seen.iter().position(|&s| s).expect("in sight in the end");
        assert!(first as u32 <= SETTLE_FRAMES + 1 && seen[first..].iter().all(|&s| s), "{seen:?}");
    }

    /// A page or dialog stands still while one of its parts takes another line and another makes room for
    /// it, as the map's picture does for its words.
    #[test]
    fn a_page_stands_still_while_its_parts_share_out_its_room() {
        let title = String::from("A PAGE");
        for dialog in [false, true] {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            let mut tops = Vec::new();
            for frame in 0..24 {
                let words = if (8..16).contains(&frame) { 62.0 } else { 40.0 };
                let parts = |ui: &mut Ui| {
                    let room = ui.data(|d| d.get_temp::<f32>(Id::new("room"))).unwrap_or(40.0);
                    ui.allocate_space(vec2(200.0, 300.0 - room));
                    ui.allocate_space(vec2(200.0, words));
                    if room != words {
                        ui.data_mut(|d| d.insert_temp(Id::new("room"), words));
                        ui.ctx().request_discard("the picture makes room for the words");
                    }
                };
                let mut top = 0.0;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(frame as f64 / 60.0), ..Default::default() };
                ctx.run_ui(input, |ui| {
                    let panel = Panel::new(&title).width(300.0);
                    let shown = if dialog { modal(ui.ctx(), "it", panel, false, parts) } else { page(ui.ctx(), "it", panel, parts) };
                    top = shown.rect.top();
                })
                .drop_without_applying_deltas();
                tops.push(top);
            }
            assert!(tops[4..].iter().all(|top| *top == tops[4]), "a dialog: {dialog}, its top frame by frame: {tops:?}");
        }
    }

    /// Where nothing runs [`exits`] (the launcher's windows) a page is never held: it comes in
    /// from its first frame as it always has.
    #[test]
    fn without_exits_a_page_is_not_held() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        // (Not interface text: kept out of the languages' template.)
        let title = String::from("A PAGE");
        let mut held = Vec::new();
        for k in 0..3 {
            ctx.run_ui(egui::RawInput { time: Some(k as f64 * 0.05), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() }, |ui| {
                page(ui.ctx(), "launcher_page", Panel::new(&title).width(300.0), |ui| ui.allocate_space(vec2(300.0, 40.0)));
                held.push(ui.ctx().data(|d| d.get_temp::<u64>(held_id())).is_some());
            })
            .drop_without_applying_deltas();
        }
        assert_eq!(held, [false; 3]);
    }

    /// A page whose body needs more room than it was given has its way out in the frame's corner all
    /// the same, and still there once the body is narrower again.
    #[test]
    fn the_way_out_keeps_to_the_corner_of_a_page_wider_than_asked() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        // (Not interface text: kept out of the languages' template.)
        let title = String::from("A PAGE");
        let mut time = 0.0;
        // How far the way out's right edge is from the page's, and the page's width.
        let mut settled = |wide: f32| {
            let mut out = (0.0, 0.0);
            for _ in 0..6 {
                time += 0.05;
                let raw = egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))), ..Default::default() };
                ctx.run_ui(raw, |ui| {
                    let shown = page(ui.ctx(), "wide", Panel::new(&title).width(300.0).exit(Exit::Close), |ui| ui.allocate_space(vec2(wide, 60.0)));
                    out.1 = shown.rect.width();
                    // (The page itself takes clicks too, to be brought to the front.)
                    let layer = egui::LayerId::new(Order::Middle, Id::new("wide"));
                    out.0 = ui.ctx().viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.sense.senses_click() && w.rect.width() < 100.0).map(|w| shown.rect.right() - w.rect.right()).fold(f32::MAX, f32::min));
                })
                .drop_without_applying_deltas();
            }
            out
        };
        let (inset, asked) = settled(300.0);
        assert!(inset > 0.0 && inset < 60.0, "the way out by the frame's right side ({inset})");
        let (wider, width) = settled(460.0);
        assert_eq!((wider, width), (inset, asked + 160.0), "as far in on a page 160 points wider than asked");
        assert_eq!(settled(300.0), (inset, asked), "and back with it");
    }

    #[test]
    fn entrances_run_once_and_start_over_when_shown_again() {
        let ctx = Context::default();
        let id = Id::new("page");
        let frame = |time: f64, shown: bool| {
            let mut t = None;
            ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                if shown {
                    t = Some(entrance(ui.ctx(), id, 0.2));
                }
            })
            .drop_without_applying_deltas();
            t
        };
        set_direction(&ctx, Direction::Back);
        assert_eq!(frame(1.0, true), Some((0.0, Direction::Back)), "a page comes in from the start");
        let (t, _) = frame(1.1, true).unwrap();
        assert!(t > 0.5 && t < 1.0, "halfway in time, most of the way in ({t})");
        assert_eq!(frame(1.3, true).map(|e| e.0), Some(1.0));
        frame(1.4, false);
        set_direction(&ctx, Direction::Forward);
        assert_eq!(frame(1.5, true), Some((0.0, Direction::Forward)), "shown again: from the start, the new way");
        crate::motion::set_reduced(&ctx, true);
        assert_eq!(frame(1.51, true), Some((1.0, Direction::Forward)), "the current animation finishes immediately");
        frame(1.6, false);
        assert_eq!(frame(1.7, true), Some((1.0, Direction::Forward)), "new pages appear without an entrance");
    }

    /// Whether `shape` (or a shape in it) is a rectangle filled with `fill`, or steelwork with glass of it.
    fn fills(shape: &Shape, fill: Color32) -> bool {
        match shape {
            Shape::Vec(shapes) => shapes.iter().any(|s| fills(s, fill)),
            Shape::Rect(rect) => rect.fill == fill,
            Shape::Mesh(mesh) => crate::steel::coloured(mesh, fill).is_some(),
            _ => false,
        }
    }

    /// A floating strip takes the palette's panel for its plate, as its lettering takes its colours:
    /// a theme's in the HUD (the replay bar, the chat), TA Reborn's anywhere else. A dialog keeps
    /// TA Reborn's own plate and look in the HUD too.
    #[test]
    fn strips_take_the_huds_panel_and_dialogs_keep_reborns() {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let themed = Palette::REBORN.themed(&|key| (key == "panel").then_some(Color32::from_rgb(1, 2, 3)));
        set_battle_palette(themed);
        let plates = |in_hud: bool| {
            // (Areas new to the screen are laid out unseen first: the third frame is seen.)
            let mut shapes = Vec::new();
            for time in [0.0, 0.5, 1.0] {
                let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                    let draw = |ui: &mut Ui| {
                        strip(ui.ctx(), "strip", Align2::CENTER_TOP, Vec2::ZERO, |ui| ui.label("REPLAY"));
                        modal(ui.ctx(), "dialog", Panel::new("SHARE"), false, |_| assert_eq!(pal(), Palette::REBORN, "a dialog's contents"));
                    };
                    if in_hud { crate::theme::hud(ui, draw) } else { draw(ui) }
                });
                output.textures_delta.clear();
                shapes = output.shapes.iter().map(|clipped| clipped.shape.clone()).collect::<Vec<Shape>>();
            }
            (shapes.iter().any(|s| fills(s, themed.panel)), shapes.iter().any(|s| fills(s, PANEL)))
        };
        assert_eq!(plates(true), (true, true), "in the HUD: the strip the theme's panel, the dialog TA Reborn's");
        assert_eq!(plates(false), (false, true), "outside it: TA Reborn's");
        set_battle_palette(Palette::REBORN);
    }
}
