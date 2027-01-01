//! Custom-painted widgets that give TA Reborn its look, in TA's materials ([`crate::metal`],
//! [`crate::steel`]): cards of dark glass in small steel frames, bolted buttons, switches and rows of
//! choices on worn plates with a lamp for each setting, fields and lists on warm glass, sliders that are
//! rows of lights, the launcher's PLAY button and the emblem.

use crate::tooltip::TooltipExt as _;
use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Galley, InnerResponse, Label, Layout, Margin, Mesh, Painter, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, TextWrapMode, Ui, Widget, WidgetInfo,
    WidgetText, WidgetType, pos2, vec2,
};

use crate::i18n::{n, t, tf};
use crate::metal::{self, Slab};
use crate::steel::{Lamp, Works};
use crate::theme::*;

/// Modifiers attached to the release that activated a pointer control. The frame's
/// final modifiers can already reflect a later Shift/Ctrl release. Keyboard activation
/// and synthetic clicks without a matching pointer event keep the current modifiers.
pub fn click_modifiers(response: &Response, button: egui::PointerButton) -> egui::Modifiers {
    // Egui owns the hit test: a valid nearby click or completed drag may end outside
    // the visual rectangle. Conversely, a release inside it need not activate it.
    let pointer = response.clicked_by(button) || response.drag_stopped_by(button);
    response.ctx.input(|input| {
        if !pointer {
            return input.modifiers;
        }
        input.raw.events.iter().rev().find_map(|event| match event {
            egui::Event::PointerButton { button: released, pressed: false, modifiers, .. }
                if *released == button => Some(*modifiers),
            _ => None,
        }).unwrap_or(input.modifiers)
    })
}

// ---- Geometry helpers ------------------------------------------------------------------

/// Lays out rich text on a single line, for widgets that paint their own labels.
pub fn galley(ui: &Ui, text: RichText) -> Arc<Galley> {
    WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, TextStyle::Body)
}

/// `text` wrapped across `width`.
pub fn wrapped_galley(ui: &Ui, text: RichText, width: f32) -> Arc<Galley> {
    WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Wrap), width, TextStyle::Body)
}

/// How wide `text` is best wrapped within `width`: as narrow as it goes on as few lines as
/// there, so they come out even and no word is left alone on the last.
pub fn balanced_width(ui: &Ui, text: &RichText, width: f32) -> f32 {
    let lines = |width: f32| wrapped_galley(ui, text.clone(), width).rows.len();
    let n = lines(width);
    if n < 2 {
        return width;
    }
    let (mut narrow, mut wide) = (width / n as f32, width);
    while wide - narrow > 1.0 {
        let mid = (narrow + wide) / 2.0;
        if lines(mid) <= n {
            wide = mid;
        } else {
            narrow = mid;
        }
    }
    wide.ceil().min(width)
}

/// How wide `text` is best wrapped within `width` with no word alone on its last line: as
/// wide as it goes on as few lines as there with two words or more on the last (one where the
/// language is written without spaces).
pub fn pretty_width(ui: &Ui, text: &RichText, width: f32) -> f32 {
    let wrap = |width: f32| wrapped_galley(ui, text.clone(), width);
    let lone = |galley: &Galley| galley.rows.last().is_some_and(|row| row.row.glyphs.iter().map(|g| g.chr).collect::<String>().split_whitespace().count() < 2);
    let full = wrap(width);
    let n = full.rows.len();
    if n < 2 || !lone(&full) {
        return width;
    }
    // Narrower, until a second word comes down to the last line.
    let (mut good, mut lone_word) = (balanced_width(ui, text, width), width);
    if lone(&wrap(good)) {
        return width;
    }
    while lone_word - good > 1.0 {
        let mid = (good + lone_word) / 2.0;
        let galley = wrap(mid);
        if galley.rows.len() <= n && !lone(&galley) {
            good = mid;
        } else {
            lone_word = mid;
        }
    }
    good.floor()
}

/// A wrapped label with even lines ([`balanced_width`]), placed as the layout places it.
pub fn balanced_label(ui: &mut Ui, text: RichText) -> Response {
    let width = balanced_width(ui, &text, ui.available_width());
    ui.scope(|ui| {
        ui.set_max_width(width);
        ui.add(Label::new(text).wrap())
    })
    .inner
}

/// A wrapped label with no word alone on its last line ([`pretty_width`]).
pub fn pretty_label(ui: &mut Ui, text: RichText) -> Response {
    let width = pretty_width(ui, &text, ui.available_width());
    ui.scope(|ui| {
        ui.set_max_width(width);
        ui.add(Label::new(text).wrap())
    })
    .inner
}

/// `text(size)` on one line no wider than `width`: smaller when it would be wider (down to
/// `min_scale` of `size`), then cut short with "…" (translations run longer than English).
pub fn fitted_galley(ui: &Ui, text: impl Fn(f32) -> RichText, size: f32, width: f32, min_scale: f32) -> Arc<Galley> {
    shrunk_galley(ui, text, size, width, size * min_scale)
}

/// [`fitted_galley`], down to letters of `least`.
fn shrunk_galley(ui: &Ui, text: impl Fn(f32) -> RichText, size: f32, width: f32, least: f32) -> Arc<Galley> {
    let full = galley(ui, text(size));
    if full.size().x <= width {
        return full;
    }
    // (By its measure again while it is too wide still: the space between spaced letters does not
    // shrink with them.)
    let (mut size, mut wide) = (size, full.size().x);
    while size > least {
        size = (size * width / wide - 0.25).max(least);
        let smaller = galley(ui, text(size));
        wide = smaller.size().x;
        if wide <= width {
            return smaller;
        }
    }
    WidgetText::from(text(size)).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Body)
}

/// [`fitted_galley`] for words set wide, `apart` between their letters: where there is no room for that they
/// come closer together first, then they are smaller, and only then cut.
pub fn fitted_letters(ui: &Ui, text: impl Fn(f32) -> RichText, size: f32, apart: f32, width: f32, min_scale: f32) -> Arc<Galley> {
    let set = |size: f32, share: f32| text(size).extra_letter_spacing(crate::i18n::tracking(apart * share));
    for share in [1.0, 0.6] {
        let words = galley(ui, set(size, share));
        if words.size().x <= width {
            return words;
        }
    }
    fitted_galley(ui, |size| set(size, 0.3), size, width, min_scale)
}

/// A display-font title, lettered as TA's are, that shrinks (to at most 60% of `size`) to
/// stay on one line. If even that minimum cannot fit, ellipsize within the available width.
pub fn fitted_title(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    let rich = |size: f32| RichText::new(text).font(display(size));
    let available = ui.available_width().max(0.0);
    // The outline starts one point to the left, and its shadow reaches two to
    // the right. Letter spacing is fixed, so scaling the font by a width ratio
    // does not scale the whole label (notably with the wider bundled faces).
    let room = (available - 3.0).max(0.0);
    let mut heading = galley(ui, rich(size));
    let mut truncated = false;
    if heading.size().x > room {
        let (mut low, mut high) = (size * 0.6, size);
        heading = galley(ui, rich(low));
        if heading.size().x <= room {
            // Keep all words at the largest size that actually fits. These
            // measured galleys are cached by egui between unchanged frames.
            for _ in 0..8 {
                let middle = (low + high) * 0.5;
                let candidate = galley(ui, rich(middle));
                if candidate.size().x <= room {
                    low = middle;
                    heading = candidate;
                } else {
                    high = middle;
                }
            }
        } else {
            heading = WidgetText::from(rich(low)).into_galley(ui, Some(TextWrapMode::Truncate), room, TextStyle::Body);
            truncated = true;
        }
    }
    let (rect, response) = ui.allocate_exact_size(vec2((heading.size().x + 3.0).min(available), heading.size().y + 2.0), Sense::hover());
    // (A screen reader reads it whole, however it was cut short to fit.)
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), text));
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(Rect::from_x_y_ranges(rect.x_range(), ui.clip_rect().y_range())));
    metal::embossed(&painter, rect.min + vec2(1.0, 0.0), heading, color);
    if truncated { response.hover_tip(text) } else { response }
}

/// Small letter-spaced caption, used for field names ("LOCATION", "SOURCE"): in the labels'
/// colour ([`STEEL`]; a theme's in the HUD, [`crate::theme::hud`]).
pub fn caption(text: &str) -> RichText {
    RichText::new(t(text)).font(strong(11.5)).color(pal().steel)
}

/// Fills `rect` with a horizontal gradient.
pub fn gradient_h(painter: &Painter, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

/// A soft round glow: `color` (its alpha the peak) out to `inner`, fading smoothly to nothing
/// at `outer` ((1 − s²)², no edge to band or alias), as one mesh whose vertex colours egui
/// blends (and dithers), where stacked translucent discs show their steps.
pub fn soft_glow(painter: &Painter, center: Pos2, inner: f32, outer: f32, color: Color32) {
    let rings = ((outer - inner) / 16.0).ceil().clamp(6.0, 32.0) as u32;
    let segments = (outer * 0.6).clamp(24.0, 96.0) as u32;
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let shade = |f: f32| {
        let alpha = a as f32 * f;
        Color32::from_rgba_premultiplied((r as f32 * alpha / 255.0).round() as u8, (g as f32 * alpha / 255.0).round() as u8, (b as f32 * alpha / 255.0).round() as u8, alpha.round() as u8)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, shade(1.0));
    for i in 0..=rings {
        let s = i as f32 / rings as f32;
        let radius = inner + (outer - inner) * s;
        let f = (1.0 - s * s).powi(2);
        for k in 0..segments {
            let angle = k as f32 / segments as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + vec2(angle.cos(), angle.sin()) * radius, shade(f));
        }
    }
    let at = |ring: u32, k: u32| 1 + ring * segments + k % segments;
    for k in 0..segments {
        mesh.add_triangle(0, at(0, k), at(0, k + 1));
    }
    for ring in 0..rings {
        for k in 0..segments {
            mesh.add_triangle(at(ring, k), at(ring + 1, k), at(ring + 1, k + 1));
            mesh.add_triangle(at(ring, k), at(ring + 1, k + 1), at(ring, k + 1));
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Fills `rect` with a vertical gradient.
pub fn gradient_v(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

/// Keeps a newly focused control in sight, including when it was below a scroll area's
/// clipping edge. Called before visibility culling; ordinary pointer scrolling is unchanged.
/// (With room for its ring: a list ends above a row whose ring its foot would cut.)
pub fn reveal_focus(ui: &Ui, response: &Response) {
    if response.gained_focus() || crate::pad::arrived(response) {
        ui.scroll_to_rect_animation(response.rect.expand(RING_REACH + 2.0), None, egui::style::ScrollAnimation::none());
    }
}

/// How lit a button still is from its last click (1 as it is let go, fading to nothing in a
/// fifth of a second): the metal springs back up lit and dims, so a click that leaves the button
/// where it is (adding a player, hearing a briefing again) is seen to have been taken. Nothing
/// with reduced flashes.
pub fn press_light(ui: &Ui, response: &Response) -> f32 {
    const FADE: f64 = 0.22;
    let key = response.id.with("ta_ui::widgets::pressed_at");
    let now = ui.input(|i| i.time);
    if response.clicked() {
        ui.data_mut(|d| d.insert_temp(key, now));
    }
    if crate::motion::reduced_flashes(ui.ctx()) {
        return 0.0;
    }
    match ui.data(|d| d.get_temp::<f64>(key)) {
        Some(at) if now - at < FADE => {
            ui.ctx().request_repaint();
            let k = (1.0 - (now - at) / FADE).clamp(0.0, 1.0) as f32;
            k * k
        }
        _ => 0.0,
    }
}

/// How far out of a control its [`focus_ring`] reaches.
pub const RING_REACH: f32 = 7.0;

/// Keyboard focus round a custom widget: a thin frame of green light over a dark edge, clear on steel, on glass and on
/// a picture alike. Where it would reach out of what is in view it is drawn just inside, whole: round the first and the
/// last row of a list, which has no more to scroll to there.
pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    const EDGE: f32 = 4.0;
    if response.has_focus() {
        let rim = rect.expand(3.0).intersect(ui.clip_rect().shrink(EDGE));
        let mut drawn = 0..0;
        if rim.is_positive() {
            let ring = |width: f32, colour: Color32| ui.painter().rect_stroke(rim, CornerRadius::ZERO, Stroke::new(width, colour), StrokeKind::Outside);
            let dark = ring(EDGE, Color32::from_black_alpha(220));
            ring(EDGE, pal().live.gamma_multiply(0.24));
            let light = ring(1.75, pal().live_bright);
            drawn = dark.0..light.0 + 1;
        }
        crate::scroll::keep_ring(ui, rect.expand(RING_REACH), drawn);
    }
}

// ---- Layout --------------------------------------------------------------------------------

/// Gap between side-by-side cards.
pub const COLUMN_GAP: f32 = space::L;

/// Equal-width columns separated by [`COLUMN_GAP`] (egui's `columns` uses the item spacing,
/// which is too tight between cards).
pub fn columns<R>(ui: &mut Ui, count: usize, add_contents: impl FnOnce(&mut [Ui]) -> R) -> R {
    let spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = COLUMN_GAP;
    let result = ui.columns(count, |columns| {
        for column in columns.iter_mut() {
            column.spacing_mut().item_spacing.x = spacing;
        }
        add_contents(columns)
    });
    ui.spacing_mut().item_spacing.x = spacing;
    result
}

// ---- Cards ---------------------------------------------------------------------------------

/// Thickness of the bars round a card.
const CARD_PIPE: f32 = 3.0;

/// The margin inside a card: its frame and a gap.
pub fn card_margin() -> f32 {
    (metal::pipe_inset(CARD_PIPE) + space::M).round()
}

/// A pane of dark glass in a small steel frame that fills the available width.
pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    card_accent(ui, None, add_contents)
}

/// Like [`card`], flagged (a warning, an error, news) by three lamps alight in its upper right corner.
pub fn card_accent<R>(ui: &mut Ui, accent: Option<Color32>, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let background = ui.painter().add(Shape::Noop);
    let margin = card_margin() as i8;
    let inner = Frame::new().inner_margin(Margin::same(margin)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        // A plain top-down layout: inside a justified parent (e.g. `columns`) egui would
        // otherwise justify wrapped text, stretching the spaces between words.
        ui.with_layout(Layout::top_down(Align::Min), add_contents).inner
    });
    let rect = inner.response.rect;
    let ctx = ui.ctx().clone();
    let mut shapes = vec![metal::screen(&ctx, rect, CARD_PIPE, PANEL, &[])];
    if let Some(color) = accent {
        let mut works = Works::new(&ctx, 1.0);
        works.lamps(Rect::from_min_size(rect.right_top() + vec2(-33.0, 14.0), vec2(19.0, 12.0)), 3, 3.0, Lamp::of(color));
        shapes.push(works.done());
    }
    ui.painter().set(background, Shape::Vec(shapes));
    inner
}

/// What a [`footer_link_with`] shows before its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FooterGlyph {
    /// An eighth note (the Jukebox).
    Note,
    /// A play triangle (the film behind the title menu: WATCH).
    Play,
}

/// A link in a line of small text straight on the battle (the title screen's Jukebox): a note
/// and its name in cream, outlined ([`metal::outlined`]), lit and underlined under the
/// pointer.
pub fn footer_link(ui: &mut Ui, label: &str) -> Response {
    footer_link_with(ui, label, FooterGlyph::Note)
}

/// [`footer_link`] with another glyph before its name.
pub fn footer_link_with(ui: &mut Ui, label: &str, glyph: FooterGlyph) -> Response {
    let label = t(label);
    let text = galley(ui, RichText::new(label).font(strong(11.5)));
    const NOTE: f32 = 9.0;
    let (rect, response) = ui.allocate_exact_size(vec2(NOTE + 5.0 + text.size().x + 2.0, text.size().y + 2.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, label));
    reveal_focus(ui, &response);
    if response.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Tab);
    }
    if ui.is_rect_visible(rect) {
        let hot = response.hovered() || response.has_focus();
        let color = if hot { CREAM_BRIGHT } else { CREAM };
        let painter = ui.painter();
        match glyph {
            FooterGlyph::Note => {
                // An eighth note: its head, its stem and its flag, rimmed in black.
                let c = pos2(rect.min.x + 3.0, rect.center().y + 2.5);
                let stem = [pos2(c.x + 2.3, c.y), pos2(c.x + 2.3, c.y - 7.5)];
                let flag = [stem[1], pos2(c.x + 5.8, c.y - 4.2)];
                for (color, grow) in [(Color32::from_black_alpha(150), 1.0), (color, 0.0)] {
                    painter.circle_filled(c, 2.6 + grow, color);
                    painter.line_segment(stem, Stroke::new(1.4 + 2.0 * grow, color));
                    painter.line_segment(flag, Stroke::new(1.4 + 2.0 * grow, color));
                }
            }
            FooterGlyph::Play => {
                // A play triangle, rimmed in black.
                let c = pos2(rect.min.x + 4.0, rect.center().y);
                let points = vec![pos2(c.x - 3.0, c.y - 4.5), pos2(c.x + 4.5, c.y), pos2(c.x - 3.0, c.y + 4.5)];
                painter.add(Shape::convex_polygon(points.clone(), Color32::TRANSPARENT, Stroke::new(2.0, Color32::from_black_alpha(150))));
                painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
            }
        }
        let at = pos2(rect.min.x + NOTE + 5.0 + 1.0, rect.min.y + 1.0);
        let foot = at.y + text.size().y;
        metal::outlined(painter, at, text.clone(), color);
        if hot {
            painter.hline(at.x..=at.x + text.size().x, foot - 1.5, Stroke::new(1.0, color));
        }
        focus_ring(ui, &response, rect.expand(2.0));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A line of facts set apart by middle dots ("7 steps · about 7 min") with each fact's words
/// kept on one line where the line wraps (no "about 7" at the end of one line and "min" alone on
/// the next); `free` (a sentence among them, a summary) is left to wrap as it will.
pub fn keep_facts_whole(line: &str, free: &str) -> String {
    const NO_BREAK: char = '\u{a0}';
    line.split(" · ").map(|fact| if fact.contains(free) && !free.is_empty() { fact.to_owned() } else { fact.replace(' ', &NO_BREAK.to_string()) }).collect::<Vec<_>>().join(" · ")
}

/// A line that wraps with its last word kept off a row of its own ("... 1600 × 900" over "drawn"):
/// its last two words held together, and a size ("1600 × 900") never broken at its sign. Lines of
/// three words or fewer, and those written without spaces (Chinese, Japanese), are left as they are.
pub fn no_widow(line: &str) -> String {
    const NO_BREAK: &str = "\u{a0}";
    let mut line = line.replace(" × ", &format!("{NO_BREAK}×{NO_BREAK}"));
    if line.split(' ').filter(|word| !word.is_empty()).count() >= 4
        && let Some(at) = line.trim_end().rfind(' ')
    {
        line.replace_range(at..at + 1, NO_BREAK);
    }
    line
}

/// [`card_title`] painted where it is wanted (`at` its top left) rather than laid out: for a
/// heading over something placed by hand. Returns the rect it covers.
pub fn card_title_at(ui: &Ui, painter: &Painter, at: Pos2, title: &str) -> Rect {
    let text = galley(ui, RichText::new(t(title)).font(strong(14.0)));
    let size = text.size();
    metal::embossed(painter, at + vec2(1.0, 0.0), text, CREAM);
    Rect::from_min_size(at, size + vec2(2.0, 2.0))
}

/// A card's heading: cream capitals, their edge black as TA's labels have it; close over what it heads.
pub fn card_title(ui: &mut Ui, title: &str) {
    let heading = ui.scope(|ui| {
        // (A row as tall as its lettering, not as a control.)
        ui.spacing_mut().interact_size.y = 0.0;
        metal::embossed_label(ui, RichText::new(t(title)).font(strong(14.0)), CREAM);
    });
    ui.add_space(space::XS);
    // (In a scroll area, never the last thing in sight: kept with the top of what follows.)
    crate::scroll::keep_together(ui, Rect::from_x_y_ranges(heading.response.rect.x_range(), heading.response.rect.min.y..=ui.cursor().min.y + 12.0));
}

// ---- Buttons -------------------------------------------------------------------------------

/// Colour scheme of an [`ActionButton`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Green light behind its glass; reserved for the main action of a card.
    Primary,
    /// Dark glass: every other button.
    Secondary,
    /// Red light behind its glass as it is pointed at: what cannot be taken back. It takes no click as it comes up ([`crate::fresh`]):
    /// the second of a double click on what brought it up would be its answer.
    Danger,
}

impl Tone {
    fn slab(self) -> Slab {
        match self {
            Tone::Primary => Slab::Main,
            Tone::Secondary => Slab::Plain,
            Tone::Danger => Slab::Danger,
        }
    }
}

/// A button: dark glass between two bolted ends, its words in cream. Honors `ui.add_enabled(false, …)`.
pub struct ActionButton<'a> {
    tone: Tone,
    label: &'a str,
    /// Fixed width (else sized to the label, at least `min_width`), and height.
    width: Option<f32>,
    min_width: f32,
    height: f32,
    /// No wider than this ([`ActionButton::within`]).
    most: f32,
    /// Its words no larger than this ([`ActionButton::letters`]).
    letters: f32,
    /// What it is for, said after its label ([`ActionButton::about`]).
    about: Option<&'a str>,
    /// What it answers, and whether that has only just come up ([`ActionButton::answers`]).
    answers: Option<bool>,
    /// What a chosen thing is for ([`ActionButton::great`]), with lamps or without.
    great: Option<bool>,
}

impl<'a> ActionButton<'a> {
    fn new(tone: Tone, label: &'a str) -> Self {
        ActionButton { tone, label, width: None, min_width: 72.0, height: 32.0, most: f32::INFINITY, letters: f32::INFINITY, about: None, answers: None, great: None }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(Tone::Primary, label)
    }

    pub fn secondary(label: &'a str) -> Self {
        Self::new(Tone::Secondary, label)
    }

    pub fn danger(label: &'a str) -> Self {
        Self::new(Tone::Danger, label)
    }

    /// A fixed size, e.g. the full width of a menu column.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width);
        self.height = height;
        self
    }

    /// A height of its own, the width still sized to the label (a translation longer than the
    /// English widens the button rather than spilling out of it).
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// At least this wide (buttons side by side kept alike), wider when the label needs it.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// As wide as its label, and no wider than `most`: words too long for that are set smaller.
    pub fn within(mut self, most: f32) -> Self {
        self.most = most;
        self
    }

    /// Its words no larger than `size`: buttons side by side are set alike, in the size that has room for the longest
    /// of their words ([`ActionButton::letters_in`]).
    pub fn letters(mut self, size: f32) -> Self {
        self.letters = size;
        self
    }

    /// What it is for, said after its label by a screen reader and not shown ("DELETE, Cinder"): for
    /// the buttons of a list's rows, which sound alike without it.
    pub fn about(mut self, what: &'a str) -> Self {
        self.about = Some(what);
        self
    }

    /// It answers a question, or comes in the place of the button that brought it up: a click while
    /// that has only just come up (`fresh`: [`crate::fresh::just_up`]) does nothing, nor does a key
    /// held down. (A red one goes by its own coming up.)
    pub fn answers(mut self, fresh: bool) -> Self {
        self.answers = Some(fresh);
        self
    }

    /// What a chosen thing is for, as large as that (a battle on the map, the skin put on): its words in worn cream
    /// metal, and where it has `lamps` five of them at its right, alight while it can be pressed.
    pub fn great(mut self, lamps: bool) -> Self {
        self.great = Some(lamps);
        self
    }

    /// How wide it is laid out in `ui` (its own width, else its label's): for a row that sets
    /// something beside it.
    pub fn width_in(&self, ui: &Ui) -> f32 {
        self.width_for(&self.label_galley(ui))
    }

    /// How large its words are set in `ui`, in the room it has.
    pub fn letters_in(&self, ui: &Ui) -> f32 {
        self.label_galley(ui).job.sections.first().map_or(self.letters, |words| words.format.font_id.size)
    }

    /// Its label, laid out in its lettering.
    fn label_galley(&self, ui: &Ui) -> Arc<Galley> {
        let room = self.width.map_or(self.most, |width| width.min(self.most)) - self.around();
        if self.great.is_some() { return great_words(ui, t(self.label), self.height, GREAT_LETTERS, room); }
        let label = |size: f32| RichText::new(t(self.label)).font(strong(size));
        let usual: f32 = if self.height >= 36.0 { 15.5 } else if self.height >= 26.0 { 14.0 } else { LABEL_BELOW };
        let (size, least) = (usual.min(self.letters), usual * 0.72);
        // (In a button's own letters as long as there is room for them: smaller ones are a label's, of another cut, and in
        // a menu theme of another make.)
        if size > LABEL_BELOW {
            let words = shrunk_galley(ui, label, size, room, LABEL_BELOW);
            if !words.elided { return words; }
        }
        shrunk_galley(ui, label, size, room, least)
    }

    /// What there is of it beside its label: its two ends and a little air.
    fn around(&self) -> f32 {
        let inset = metal::slab_inset(vec2(f32::INFINITY, self.height));
        self.great.map_or(2.0 * (inset + 5.0), |lamps| { let (left, right) = great_sides(inset, self.height, lamps); left + right })
    }

    fn width_for(&self, text: &Galley) -> f32 {
        self.width.unwrap_or((text.size().x + self.around()).max(self.min_width))
    }
}

impl Widget for ActionButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let label = t(self.label);
        let text = self.label_galley(ui);
        let size = vec2(self.width_for(&text), self.height);
        let (rect, mut response) = ui.allocate_exact_size(size, crate::tooltip::off_sense(ui, enabled).unwrap_or_else(Sense::click));
        let fresh = self.answers.or_else(|| (self.tone == Tone::Danger).then(|| crate::fresh::just_up(ui.ctx(), response.id)));
        if let Some(fresh) = fresh {
            response = crate::fresh::answer(response, fresh);
        }
        // (Off, it takes the keyboard's focus all the same where hints follow it: its stand-in is
        // what has the focus, and is named.)
        let focus = crate::tooltip::stand_in(ui, &response).unwrap_or_else(|| response.clone());
        let row = row_label(ui.ctx());
        let about = self.about.or(row.as_ref().map(|row| &*row.words));
        focus.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, spoken(label, about)));
        reveal_focus(ui, &focus);
        if self.tone == Tone::Primary {
            crate::pad::main_control(&focus);
        }
        if response.clicked() {
            crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
        }
        if ui.is_rect_visible(rect) {
            let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), enabled && response.hovered(), 0.1);
            // (Just clicked: lit as it is when pressed, dimming back.)
            let lit = press_light(ui, &response);
            let down = enabled && response.is_pointer_button_down_on();
            // (A great one is dark glass as every other: it is its size and its letters that are great.)
            let kind = if self.great.is_some() && self.tone == Tone::Primary { Slab::Plain } else { self.tone.slab() };
            let mut painter = ui.painter().clone();
            if !enabled {
                // add_enabled(false) halves all a widget paints (egui's disabled_alpha), and the
                // button dulls itself: it is painted solid (in any fade of the panel round it).
                painter.set_opacity(painter.opacity() / ui.visuals().disabled_alpha().max(0.05));
            }
            if let Some(lamps) = self.great {
                let colour = if enabled { TEXT_BRIGHT } else { STEEL_DIM };
                paint_great_button(ui, &painter, rect, label, GreatLook { slab: kind, hot: hot.max(lit), down, colour, letters: GREAT_LETTERS,
                    lamps: lamps.then_some([if enabled { 1.0 } else { 0.0 }; 5]), light: Lamp::Green, off: !enabled });
            } else if enabled {
                painter.add(metal::slab(ui.ctx(), rect, kind, hot.max(lit * 1.6), down));
                metal::slab_text(&painter, rect.center(), text, kind.text(hot.max(lit)), down);
            } else {
                // Not to be pressed now, every tone is the same dark glass, its steel dulled and its words dim.
                painter.add(metal::slab_off(ui.ctx(), rect, kind));
                metal::slab_text(&painter, rect.center(), text, STEEL_DIM.gamma_multiply(0.8), false);
            }
            focus_ring(ui, &focus, rect);
        }
        if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
    }
}

/// Glyphs for [`icon_button`], painted as vectors so they stay crisp at any scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Up,
    Down,
    Left,
    Right,
    Close,
    /// A player's transport: the track before, play, stop, the next track.
    Previous,
    Play,
    Stop,
    Next,
    /// A magnifying glass (a search box's).
    Search,
    /// A waste bin (removing something).
    Trash,
    /// A folder (opening one).
    Folder,
    /// A triangle up to a bar, and down to one: to the top of a list, and to its bottom.
    Top,
    Bottom,
    /// A player's order of play: crossed arrows (at random), a loop (again).
    Shuffle,
    Repeat,
    /// A loudspeaker (a volume).
    Speaker,
    /// An arrow going back round (to what something was before it was changed).
    Undo,
    /// Two sheets, one over the other (copying something), and a tick (done).
    Copy,
    Tick,
    /// A pencil (changing what something says).
    Pencil,
}

/// A small square button with a painted glyph.
pub fn icon_button(ui: &mut Ui, glyph: Glyph, enabled: bool) -> Response {
    glyph_button(ui, glyph, vec2(26.0, 26.0), Tone::Secondary, enabled)
}

/// A button of `size` with a painted glyph (its size follows the button's height), of `tone`.
pub fn glyph_button(ui: &mut Ui, glyph: Glyph, size: egui::Vec2, tone: Tone, enabled: bool) -> Response {
    let enabled = enabled && ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { crate::tooltip::off_sense(ui, false).unwrap_or_else(Sense::hover) });
    let label = match glyph {
        Glyph::Up => t("Up"), Glyph::Down => t("Down"), Glyph::Left => t("Left"), Glyph::Right => t("Right"),
        Glyph::Close => t("Close"), Glyph::Previous => t("Previous"), Glyph::Next => t("Next"),
        Glyph::Play => t("Play"), Glyph::Stop => t("Stop"), Glyph::Search => t("Search"),
        Glyph::Trash => t("Remove"), Glyph::Folder => t("Open folder"), Glyph::Top => t("Move to the top"), Glyph::Bottom => t("Move to the bottom"),
        Glyph::Shuffle => t("Shuffle"), Glyph::Repeat => t("Repeat"), Glyph::Speaker => t("Volume"), Glyph::Undo => t("Undo"),
        Glyph::Copy => t("Copy to the clipboard"), Glyph::Tick => t("COPIED"), Glyph::Pencil => t("EDIT"),
    };
    // (Off, it takes the keyboard's focus all the same where hints follow it: in a disabled `ui`
    // by its stand-in.)
    let focus = crate::tooltip::stand_in(ui, &response).unwrap_or_else(|| response.clone());
    focus.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    reveal_focus(ui, &focus);
    if response.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
    }
    // (One that has yet to come up, there for the keys to find, has nothing to be worked out for.)
    if ui.is_rect_visible(rect) && ui.opacity() > 0.0 {
        let hot = if enabled && response.hovered() { 1.0f32 } else { 0.0 };
        let lit = press_light(ui, &response);
        let down = enabled && response.is_pointer_button_down_on();
        let kind = tone.slab();
        let painter = ui.painter();
        painter.add(if enabled { metal::slab(ui.ctx(), rect, kind, hot.max(lit * 1.6), down) } else { metal::slab_off(ui.ctx(), rect, kind) });
        let color = if !enabled { STEEL_DIM.gamma_multiply(0.8) } else if down { pal().on_live } else { kind.text(hot) };
        // The glyph, with a dark edge below and to the right as the lettering has.
        let scale = (rect.height() / 26.0).max(0.5);
        if !down { paint_glyph(painter, glyph, rect.center() + vec2(1.0, 1.0), scale, Color32::from_black_alpha(190)); }
        paint_glyph(painter, glyph, rect.center(), scale, color);
        focus_ring(ui, &focus, rect);
    }
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// A glyph to click with no button round it, `size` a side: faint until the pointer or the focus
/// is on it, for marks repeated down a list. `label` says what it does (its hint too).
pub fn mark_button(ui: &mut Ui, glyph: Glyph, size: f32, label: &str) -> Response { mark_button_about(ui, glyph, size, label, label) }

/// A [`mark_button`] whose hint says more than its name does.
pub fn mark_button_about(ui: &mut Ui, glyph: Glyph, size: f32, label: &str, hint: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, CONTROL_HEIGHT), Sense::click());
    let row = row_label(ui.ctx());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), spoken(label, row.as_ref().map(|row| &*row.words))));
    reveal_focus(ui, &response);
    if response.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
    }
    if ui.is_rect_visible(rect) {
        let colour = if response.hovered() || response.has_focus() { CREAM_BRIGHT } else { STEEL_DIM };
        paint_glyph(ui.painter(), glyph, rect.center() + vec2(1.0, 1.0), 0.9, Color32::from_black_alpha(190));
        paint_glyph(ui.painter(), glyph, rect.center(), 0.9, colour);
        focus_ring(ui, &response, rect.shrink(3.0));
    }
    response.on_hover_cursor(CursorIcon::PointingHand).hover_tip(hint)
}

/// A button's glyph on its own, centred on `c` (`scale` 1 for a 26-point button's).
pub fn paint_glyph(painter: &Painter, glyph: Glyph, c: Pos2, scale: f32, color: Color32) {
    let p = |x: f32, y: f32| pos2(c.x + x * scale, c.y + y * scale);
    let triangle = |points: [Pos2; 3]| Shape::convex_polygon(points.to_vec(), color, Stroke::NONE);
    match glyph {
        Glyph::Up => {
            painter.add(triangle([p(0.0, -4.0), p(5.0, 3.0), p(-5.0, 3.0)]));
        }
        Glyph::Down => {
            painter.add(triangle([p(-5.0, -3.0), p(5.0, -3.0), p(0.0, 4.0)]));
        }
        Glyph::Left => {
            painter.add(triangle([p(-4.0, 0.0), p(3.0, -5.0), p(3.0, 5.0)]));
        }
        Glyph::Right => {
            painter.add(triangle([p(4.0, 0.0), p(-3.0, 5.0), p(-3.0, -5.0)]));
        }
        Glyph::Close => {
            let s = Stroke::new(1.8 * scale, color);
            painter.line_segment([p(-4.0, -4.0), p(4.0, 4.0)], s);
            painter.line_segment([p(4.0, -4.0), p(-4.0, 4.0)], s);
        }
        Glyph::Play => {
            painter.add(triangle([p(-3.5, -5.5), p(5.0, 0.0), p(-3.5, 5.5)]));
        }
        Glyph::Stop => {
            painter.add(Shape::rect_filled(Rect::from_min_max(p(-4.5, -4.5), p(4.5, 4.5)), CornerRadius::ZERO, color));
        }
        Glyph::Search => {
            painter.circle_stroke(p(-1.5, -1.5), 4.2 * scale, Stroke::new(1.6 * scale, color));
            painter.line_segment([p(1.6, 1.6), p(5.0, 5.0)], Stroke::new(2.0 * scale, color));
        }
        Glyph::Trash => {
            let s = Stroke::new(1.5 * scale, color);
            // The lid and its handle, the bin narrowing to its foot, two ribs.
            painter.line_segment([p(-5.5, -3.5), p(5.5, -3.5)], s);
            painter.add(Shape::line(vec![p(-2.0, -3.5), p(-2.0, -5.5), p(2.0, -5.5), p(2.0, -3.5)], s));
            painter.add(Shape::closed_line(vec![p(-4.2, -1.8), p(4.2, -1.8), p(3.4, 5.5), p(-3.4, 5.5)], s));
            painter.line_segment([p(-1.2, 0.0), p(-1.0, 3.8)], Stroke::new(1.2 * scale, color));
            painter.line_segment([p(1.2, 0.0), p(1.0, 3.8)], Stroke::new(1.2 * scale, color));
        }
        Glyph::Folder => {
            let s = Stroke::new(1.5 * scale, color);
            painter.add(Shape::closed_line(vec![p(-6.0, -4.5), p(-1.5, -4.5), p(0.0, -3.0), p(6.0, -3.0), p(6.0, 4.5), p(-6.0, 4.5)], s));
            painter.line_segment([p(-6.0, -1.0), p(6.0, -1.0)], s);
        }
        Glyph::Top | Glyph::Bottom => {
            let d = if glyph == Glyph::Top { 1.0 } else { -1.0 };
            painter.add(triangle([p(0.0, -2.0 * d), p(5.0, 4.5 * d), p(-5.0, 4.5 * d)]));
            painter.add(Shape::rect_filled(Rect::from_two_pos(p(-5.0, -5.5 * d), p(5.0, -3.6 * d)), CornerRadius::ZERO, color));
        }
        Glyph::Shuffle => {
            // Two paths crossing, each ending in an arrowhead to the right.
            let s = Stroke::new(1.5 * scale, color);
            painter.add(Shape::line(vec![p(-6.0, -3.5), p(-2.5, -3.5), p(2.0, 3.5), p(4.5, 3.5)], s));
            painter.add(Shape::line(vec![p(-6.0, 3.5), p(-2.5, 3.5), p(2.0, -3.5), p(4.5, -3.5)], s));
            painter.add(triangle([p(4.0, 1.0), p(7.0, 3.5), p(4.0, 6.0)]));
            painter.add(triangle([p(4.0, -6.0), p(7.0, -3.5), p(4.0, -1.0)]));
        }
        Glyph::Repeat => {
            // A loop: along the top to the right, back along the bottom to the left.
            let s = Stroke::new(1.5 * scale, color);
            painter.add(Shape::line(vec![p(-5.5, 1.5), p(-5.5, -3.5), p(3.0, -3.5)], s));
            painter.add(triangle([p(2.5, -6.0), p(6.0, -3.5), p(2.5, -1.0)]));
            painter.add(Shape::line(vec![p(5.5, -1.5), p(5.5, 3.5), p(-3.0, 3.5)], s));
            painter.add(triangle([p(-2.5, 1.0), p(-6.0, 3.5), p(-2.5, 6.0)]));
        }
        Glyph::Undo => {
            // Round from the lower left by the right to the upper left, its head there.
            let arc: Vec<Pos2> = (0..=20).map(|i| {
                let a = std::f32::consts::PI * (0.8 - 1.5 * i as f32 / 20.0);
                p(0.4 + 4.6 * a.cos(), 0.6 + 4.6 * a.sin())
            }).collect();
            painter.add(Shape::line(arc, Stroke::new(1.6 * scale, color)));
            painter.add(triangle([p(-5.8, -3.2), p(-1.2, -6.6), p(-0.8, -0.6)]));
        }
        Glyph::Copy => {
            // The sheet in front whole, of the one behind what shows round it.
            let s = Stroke::new(1.5 * scale, color);
            painter.add(Shape::closed_line(vec![p(-2.2, -2.6), p(5.2, -2.6), p(5.2, 6.2), p(-2.2, 6.2)], s));
            painter.add(Shape::line(vec![p(-4.0, 2.8), p(-5.2, 2.8), p(-5.2, -6.0), p(2.2, -6.0), p(2.2, -4.6)], s));
        }
        Glyph::Tick => {
            painter.add(Shape::line(vec![p(-5.0, 0.4), p(-1.6, 4.0), p(5.4, -4.2)], Stroke::new(2.2 * scale, color)));
        }
        Glyph::Pencil => {
            // Its body, from the upper right down, and apart from it the point.
            painter.add(Shape::convex_polygon(vec![p(3.0, -6.0), p(6.0, -3.0), p(-1.4, 4.4), p(-4.4, 1.4)], color, Stroke::NONE));
            painter.add(triangle([p(-5.1, 2.3), p(-2.3, 5.1), p(-6.4, 6.4)]));
        }
        Glyph::Speaker => {
            // Its box and cone, and two waves of sound.
            painter.add(Shape::convex_polygon(vec![p(-6.0, -2.2), p(-3.0, -2.2), p(0.5, -5.5), p(0.5, 5.5), p(-3.0, 2.2), p(-6.0, 2.2)], color, Stroke::NONE));
            let s = Stroke::new(1.3 * scale, color);
            for (r, reach) in [(3.2, 0.75), (6.0, 0.8)] {
                let arc: Vec<Pos2> = (0..=8).map(|i| {
                    let a = (i as f32 / 8.0 - 0.5) * 2.0 * reach;
                    p(1.5 + r * a.cos(), r * a.sin())
                }).collect();
                painter.add(Shape::line(arc, s));
            }
        }
        Glyph::Previous | Glyph::Next => {
            // A triangle pointing at a bar: right for the next track, left for the one before.
            let d = if glyph == Glyph::Next { 1.0 } else { -1.0 };
            painter.add(triangle([p(-4.0 * d, -5.0), p(3.0 * d, 0.0), p(-4.0 * d, 5.0)]));
            painter.add(Shape::rect_filled(Rect::from_two_pos(p(3.0 * d, -5.0), p(5.2 * d, 5.0)), CornerRadius::ZERO, color));
        }
    }
}

/// How the game stands, as the PLAY button says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayState {
    Ready,
    /// Ready, but something wants seeing to first (the last game went wrong, the mods cannot be
    /// loaded together): the button as ready, its lamps amber; these say what (translated
    /// here: `n(..)` them where they are given).
    Attention(&'static str),
    /// Pressed: the game is on its way.
    Starting,
    Running,
    /// No valid install: shown, but inert.
    Unavailable,
}

impl PlayState {
    /// It in words, for beside the button (to translate).
    pub fn words(self) -> &'static str {
        match self {
            PlayState::Ready => n("GAME DATA VERIFIED"),
            PlayState::Attention(words) => words,
            PlayState::Starting => n("TA REBORN IS STARTING"),
            PlayState::Running => n("GAME RUNNING"),
            PlayState::Unavailable => n("ORIGINAL GAME NOT FOUND"),
        }
    }

    /// The light that says it.
    pub fn light(self) -> Lamp {
        match self {
            PlayState::Attention(_) => Lamp::Amber,
            PlayState::Unavailable => Lamp::Red,
            PlayState::Ready | PlayState::Starting | PlayState::Running => Lamp::Green,
        }
    }

    /// Whether the button can be pressed.
    pub fn ready(self) -> bool { matches!(self, PlayState::Ready | PlayState::Attention(_)) }
}

/// The PLAY button, `size` large: its word in worn cream metal between bolted ends and five lamps that say how the game
/// stands ([`PlayState`]): alight when it can be played, running along while it starts, breathing while it runs.
pub fn play_button(ui: &mut Ui, state: PlayState, size: egui::Vec2) -> Response {
    let ready = state.ready();
    let works = ready && ui.is_enabled();
    let sense = if works { Sense::click() } else { crate::tooltip::off_sense(ui, false).unwrap_or_else(|| if ready { Sense::click() } else { Sense::hover() }) };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    // (Not ready, it takes the keyboard's focus all the same where hints follow it, to say why.)
    let focus = crate::tooltip::stand_in(ui, &response).unwrap_or_else(|| response.clone());
    focus.widget_info(|| WidgetInfo::labeled(WidgetType::Button, works,
        tf("{action} · {status}", &[("action", &t(if state == PlayState::Running { "Running" } else { "Play" })), ("status", &t(state.words()))])));
    reveal_focus(ui, &focus);
    crate::pad::main_control(&focus);
    if response.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::BigButton);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), works && response.hovered(), 0.15);
    let down = works && response.is_pointer_button_down_on();
    // (Still while the window is in the background: the game runs beside it, and every frame drawn here is one taken
    // from it.)
    let (moving, time) = (!crate::motion::still(ui.ctx()), ui.input(|i| i.time) as f32);
    let (word, slab, colour, alight): (_, _, _, fn(f32, bool, usize) -> f32) = match state {
        PlayState::Ready | PlayState::Attention(_) => (n("PLAY"), Slab::Plain, TEXT_BRIGHT, |_, _, _| 1.0),
        // (A light running along them, over and over.)
        PlayState::Starting => (n("DEPLOYING"), Slab::Main, TEXT_BRIGHT, |time, moving, k| if moving { (1.0 - ((time * 7.0 - k as f32).rem_euclid(8.0)) / 3.0).clamp(0.12, 1.0) } else { 1.0 }),
        PlayState::Running => (n("RUNNING"), Slab::Plain, CREAM, |time, moving, _| if moving { 0.72 + 0.28 * (time * 2.4).sin() } else { 1.0 }),
        PlayState::Unavailable => (n("PLAY"), Slab::Plain, STEEL_DIM, |_, _, _| 0.0),
    };
    if moving && matches!(state, PlayState::Starting | PlayState::Running) {
        crate::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
    }
    let lamps: [f32; 5] = std::array::from_fn(|k| alight(time, moving, k));
    paint_great_button(ui, ui.painter(), rect, t(word), GreatLook { slab, hot: hover.max(press_light(ui, &response)), down, colour, letters: PAGE_LETTERS, lamps: Some(lamps),
        light: state.light(), off: state == PlayState::Unavailable });
    focus_ring(ui, &focus, rect);
    if ready { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// How a [`paint_great_button`] looks.
pub(crate) struct GreatLook {
    pub slab: Slab,
    /// Pointed at, 0 to 1; and pressed.
    pub hot: f32,
    pub down: bool,
    pub colour: Color32,
    /// How large its letters are, by its height: [`PAGE_LETTERS`] or [`GREAT_LETTERS`].
    pub letters: f32,
    /// How far each of its lamps is alight, where it has them, and in what light.
    pub lamps: Option<[f32; 5]>,
    pub light: Lamp,
    /// Not to be pressed: its steel dulled.
    pub off: bool,
}

/// How large a great button's letters are, by its height: a page's (PLAY, START BATTLE), and one thing's among others.
pub(crate) const PAGE_LETTERS: f32 = 0.76;
const GREAT_LETTERS: f32 = 0.61;

/// How far apart the letters of a great button stand, `size` large.
fn great_spacing(size: f32) -> f32 { crate::i18n::tracking(size * 0.075) }

/// `words` as a great button `high` has them, `letters` large by that, no wider than `room` (a translation's smaller).
fn great_words(ui: &Ui, words: &str, high: f32, letters: f32, room: f32) -> Arc<Galley> {
    // (Chinese, Japanese and Korean signs are as tall as the letters are large, twice what capitals are of it: set as
    // large they filled the glass.)
    let letters = if crate::i18n::tracking(1.0) == 0.0 { letters * 0.8 } else { letters };
    let large = (high * letters).round();
    // (On a large button no smaller than still reads across the room; on a low one by its own size.)
    let least = (15.0 / large).min(0.45);
    fitted_galley(ui, |size| RichText::new(words).font(display(size.round())).extra_letter_spacing(great_spacing(size)), large, room.max(20.0), least)
}

/// `text` in the middle of a great button `high`, `room` across: as it is, or, where its accents or tails would lie over
/// the button's rails, set as much smaller as clears them; and how far it is moved down (or up) to stand between them.
fn great_seat(ui: &Ui, text: Arc<Galley>, high: f32, room: f32) -> (Arc<Galley>, f32) {
    // (A rail's middle is 4 in from the edge, 3.7 thick to either side; and a hair of glass.)
    let glass = high - 2.0 * (8.4 * crate::steel::button_weight(high));
    let over = |galley: &Galley| (galley.size().y / 2.0 - galley.mesh_bounds.min.y, galley.mesh_bounds.max.y - galley.size().y / 2.0);
    let (up, down) = over(&text);
    // (A Q's tail a hair over it moves nothing: its word would stand higher than its neighbours'.)
    if up.max(down) <= glass / 2.0 + 0.75 { return (text, 0.0); }
    let text = if up + down <= glass { text } else {
        let size = text.job.sections.first().map_or(high * GREAT_LETTERS, |section| section.format.font_id.size) * glass / (up + down);
        let words = text.text().to_owned();
        fitted_galley(ui, |size| RichText::new(&words).font(display(size)).extra_letter_spacing(great_spacing(size)), size, room.max(20.0), 0.6)
    };
    let (up, down) = over(&text);
    (text, if up > glass / 2.0 { (up - glass / 2.0).min((glass / 2.0 - down).max(0.0)) } else { -(down - glass / 2.0).max(0.0).min((glass / 2.0 - up).max(0.0)) })
}

/// What a great button `high`, its bolted ends `inset` deep, keeps at the left and the right of its words: those and a
/// little air, and its `lamps` at the right.
fn great_sides(inset: f32, high: f32, lamps: bool) -> (f32, f32) {
    (inset + high * 0.1, if lamps { inset + high * 0.48 + 33.0 } else { inset + high * 0.1 })
}

/// A great button over `rect`: `words` in worn cream metal in its middle, its lamps at its right.
pub(crate) fn paint_great_button(ui: &Ui, painter: &Painter, rect: Rect, words: &str, look: GreatLook) {
    let high = rect.height();
    painter.add(if look.off { metal::slab_off(ui.ctx(), rect, look.slab) } else { metal::slab(ui.ctx(), rect, look.slab, look.hot, look.down) });
    let inset = metal::slab_inset(rect.size());
    if let Some(alight) = look.lamps {
        let tall = (high * 0.32).clamp(9.0, 24.0).round();
        let lamps = Rect::from_min_size(pos2(rect.max.x - inset - high * 0.2 - 33.0, rect.center().y - tall / 2.0), vec2(33.0, tall));
        let mut works = Works::new(ui.ctx(), 1.0);
        for (k, on) in alight.into_iter().enumerate() {
            works.one_lamp(Rect::from_min_size(lamps.min + vec2(7.0 * k as f32, 0.0), vec2(5.0, tall)), on, look.light);
        }
        painter.add(works.done());
    }
    // The words in the middle, or, too long for that, in the middle of the room before the lamps (a translation's set
    // smaller as well).
    let sides = great_sides(inset, high, look.lamps.is_some());
    let (left, right) = (rect.min.x + sides.0, rect.max.x - sides.1);
    let (text, seat) = great_seat(ui, great_words(ui, words, high, look.letters, right - left), high, right - left);
    // (The room after its last letter is not its own.)
    let x = (rect.center().x + great_spacing(high * look.letters) / 2.0).min(right - text.size().x / 2.0).max(left + text.size().x / 2.0);
    let center = pos2(x, rect.center().y + seat);
    if look.down {
        metal::slab_text(painter, center, text, look.colour, true);
    } else {
        let colour = if look.off { look.colour } else { look.colour.lerp_to_gamma(CREAM_BRIGHT, look.hot) };
        metal::embossed(painter, (center - text.size() / 2.0).round(), text, colour);
    }
}

// ---- Inputs --------------------------------------------------------------------------------

/// A square of warm glass with a check mark in green light (a theme's own in the HUD).
pub fn check_box(ui: &mut Ui, checked: &mut bool) -> Response {
    check_box_named(ui, checked, "")
}

/// [`check_box`] with a translated name for keyboard and assistive-technology metadata.
pub fn check_box_named(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *checked, t(label)));
    reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.add(metal::slab(ui.ctx(), rect, Slab::Field, if response.hovered() { 1.0 } else { 0.0 }, false));
        if *checked {
            paint_check(painter, rect.shrink(1.5), Stroke::new(2.3, pal().live_bright));
        }
        focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn paint_check(painter: &Painter, r: Rect, stroke: Stroke) {
    painter.add(Shape::line(
        vec![
            pos2(r.min.x + r.width() * 0.24, r.min.y + r.height() * 0.52),
            pos2(r.min.x + r.width() * 0.43, r.min.y + r.height() * 0.72),
            pos2(r.min.x + r.width() * 0.78, r.min.y + r.height() * 0.30),
        ],
        stroke,
    ));
}

/// An on/off switch: a worn plate that says ON or OFF, two lamps on it alight when it is on.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    toggle_named(ui, on, "")
}

/// How tall a [`toggle`] is, and what there is of it beside its word: its lamps and its margins.
const SWITCH_HEIGHT: f32 = 24.0;
const SWITCH_AROUND: f32 = 41.0;

/// A switch's word, in the language shown, on one `tall`: a long one ("DÉSACTIVÉ") smaller.
fn switch_word(ui: &Ui, on: bool, tall: f32) -> Arc<Galley> {
    let word = t(if on { n("ON") } else { n("OFF") });
    let k = tall / SWITCH_HEIGHT;
    fitted_galley(ui, |size| RichText::new(word).font(strong(size)), 13.0 * (0.4 + 0.6 * k), 74.0 * k, 0.72)
}

/// How large a [`toggle`] is: as wide whether it is on or off.
pub fn toggle_size(ui: &Ui) -> egui::Vec2 { toggle_size_of(ui, SWITCH_HEIGHT) }

/// How large a [`toggle_tall`] of that height is.
pub fn toggle_size_of(ui: &Ui, tall: f32) -> egui::Vec2 {
    let widest = switch_word(ui, true, tall).size().x.max(switch_word(ui, false, tall).size().x);
    vec2((widest + SWITCH_AROUND * tall / SWITCH_HEIGHT).max(66.0 + 4.5 * (tall - SWITCH_HEIGHT)).ceil(), tall)
}

/// [`toggle`] with a translated name for keyboard and assistive-technology metadata.
pub fn toggle_named(ui: &mut Ui, on: &mut bool, label: &str) -> Response { toggle_tall(ui, on, label, SWITCH_HEIGHT, false) }

/// [`toggle_named`] on a plate `tall`, for what a row or a card is there for. `fault`: what it is for cannot be turned
/// on, and its lamps are red (the caller disables it, and says why).
pub fn toggle_tall(ui: &mut Ui, on: &mut bool, label: &str, tall: f32, fault: bool) -> Response {
    let size = toggle_size_of(ui, tall);
    toggle_sized(ui, on, label, size, fault)
}

/// [`toggle_tall`] on a plate of a `size` of its own, at least as wide as its words need.
pub fn toggle_sized(ui: &mut Ui, on: &mut bool, label: &str, size: egui::Vec2, fault: bool) -> Response {
    let tall = size.y;
    let (rect, mut response) = ui.allocate_exact_size(size.max(toggle_size_of(ui, tall)), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *on, t(label)));
    reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        // (Its lamps come on one after the other, and it brightens under the pointer, as the buttons do; at once with
        // reduced motion.)
        let reduced = crate::motion::reduced(ui.ctx());
        let lit = if reduced { if *on { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_responsive(response.id, *on) };
        let hovered = ui.is_enabled() && response.hovered();
        let hot = if reduced { if hovered { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(response.id.with("hot"), hovered, 0.1) };
        let (lit, light) = if fault { (1.0, Lamp::Red) } else { (lit, Lamp::Green) };
        plate_choice(ui, rect, switch_word(ui, *on, tall), PlateLook { hot, down: response.is_pointer_button_down_on(), lit, lamps: 2, light, chosen: *on });
        focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The look of a [`toggle_tall`] in `rect` ([`toggle_size_of`]'s size) without one: on a card that is the switch, all of
/// it. `hot`: how far it is pointed at; `fault` as there.
pub fn paint_switch(ui: &Ui, rect: Rect, on: bool, hot: f32, fault: bool) {
    let (lit, light) = if fault { (1.0, Lamp::Red) } else { (if on { 1.0 } else { 0.0 }, Lamp::Green) };
    plate_choice(ui, rect, switch_word(ui, on, rect.height()), PlateLook { hot: if fault { 0.0 } else { hot }, down: false, lit, lamps: 2, light, chosen: on });
}

/// How a [`plate_choice`] looks: pointed at (0 to 1), pressed, how far its `lamps` are alight and in what `light`, and
/// whether it is what is chosen (its words bright).
struct PlateLook {
    hot: f32,
    down: bool,
    lit: f32,
    lamps: usize,
    light: Lamp,
    chosen: bool,
}

/// How wide `lamps` side by side are on a plate.
fn plate_lamps(lamps: usize) -> f32 { lamps as f32 * 7.0 - 2.0 }

/// The lettering of a plate that is not the one chosen, or is off.
pub const RESTING: Color32 = Color32::from_rgb(168, 171, 143);

/// A worn plate over `rect` with its words and, at its right, its lamps: a switch, one of a row of choices.
fn plate_choice(ui: &Ui, rect: Rect, words: Arc<Galley>, look: PlateLook) {
    let mut painter = ui.painter().clone();
    if !ui.is_enabled() {
        // (egui halves all that a control not to be used paints: this one dulls itself.)
        painter.set_opacity(painter.opacity() / ui.visuals().disabled_alpha().max(0.05));
    }
    let painter = &painter;
    painter.add(if ui.is_enabled() { metal::slab(ui.ctx(), rect, Slab::Plate, look.hot, look.down) } else { metal::slab_off(ui.ctx(), rect, Slab::Plate) });
    let (wide, tall) = (plate_lamps(look.lamps), (rect.height() * 0.5).round());
    // (Nearer its edge on a plate no wider than its words need: clear of them.)
    let edge = (9.0 - (22.0 - (rect.width() - words.size().x - wide)).max(0.0)).clamp(5.0, 9.0).round();
    let lamps = Rect::from_min_size(pos2(rect.max.x - edge - wide, rect.center().y - tall / 2.0), vec2(wide, tall));
    let mut works = Works::new(ui.ctx(), 1.0);
    // (The dark slot they are set in.)
    works.fill(lamps.expand(1.5), Color32::from_black_alpha(150));
    works.lamps(lamps, look.lamps, look.lit * look.lamps as f32, look.light);
    painter.add(works.done());
    let color = if !ui.is_enabled() {
        STEEL_DIM
    } else if look.chosen {
        Slab::Plate.text(look.hot)
    } else {
        RESTING.lerp_to_gamma(Slab::Plate.text(0.0), look.hot)
    };
    metal::slab_text(painter, pos2((rect.min.x + edge - 1.0 + lamps.min.x - 4.0) / 2.0, rect.center().y), words, color, false);
}

/// The widest figure ('0' to '9') of `font`. The faces' figures are proportional (a 1 is
/// narrower than a 4) and egui asks for no OpenType features (no tabular figures), so a column
/// of numbers is set in cells this wide.
pub fn figure_width(painter: &Painter, font: &egui::FontId) -> f32 {
    ('0'..='9').map(|d| painter.layout_no_wrap(d.to_string(), font.clone(), TEXT).size().x).fold(0.0, f32::max)
}

/// `text` (figures) ending at `right`, each figure centred in a cell of the widest figure's
/// width, so numbers line up row after row; the rect it covers.
pub fn paint_figures(painter: &Painter, right: f32, centre_y: f32, text: &str, font: &egui::FontId, color: Color32) -> Rect {
    let cell = figure_width(painter, font);
    let count = text.chars().count() as f32;
    let left = right - cell * count;
    let mut height = 0.0f32;
    for (i, c) in text.chars().enumerate() {
        let figure = painter.layout_no_wrap(c.to_string(), font.clone(), color);
        height = height.max(figure.size().y);
        painter.galley(pos2(left + cell * i as f32 + (cell - figure.size().x) / 2.0, centre_y - figure.size().y / 2.0), figure, color);
    }
    Rect::from_min_max(pos2(left, centre_y - height / 2.0), pos2(right, centre_y + height / 2.0))
}

/// `n` in a column `digits` figures wide (leading zeros when `zeros`), so numbers line up row
/// after row and what follows them starts at one place.
pub fn figures(ui: &mut Ui, n: usize, digits: usize, zeros: bool, font: egui::FontId, color: Color32) -> Response {
    let text = if zeros { format!("{n:0digits$}") } else { n.to_string() };
    let cell = figure_width(ui.painter(), &font);
    let height = ui.painter().layout_no_wrap("0".to_owned(), font.clone(), color).size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(digits as f32 * cell, height), Sense::hover());
    paint_figures(ui.painter(), rect.max.x, rect.center().y, &text, &font, color);
    response
}

/// The name of a text field for a screen reader (`name` in English, or as it is where it has no
/// translation): the caption by it, or else its hint.
pub fn name_field(field: &Response, name: &str) {
    field.ctx.accesskit_node_builder(field.id, |node| node.set_label(t(name)));
}

/// egui's own control in `add`, without what egui would paint behind it: its fill and its border are ours to paint.
fn bare<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let style = ui.style().clone();
    let visuals = ui.visuals_mut();
    visuals.selection.stroke.width = 0.0;
    let widgets = &mut visuals.widgets;
    for state in [&mut widgets.noninteractive, &mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
        (state.bg_fill, state.weak_bg_fill, state.bg_stroke, state.expansion) = (Color32::TRANSPARENT, Color32::TRANSPARENT, Stroke::NONE, 0.0);
    }
    let shown = add(ui);
    ui.set_style(style);
    shown
}

/// A text field: `edit` on warm glass in a small steel frame, a frame of green light round it while it is written in.
pub fn field(ui: &mut Ui, edit: egui::TextEdit<'_>) -> Response {
    let glass = ui.painter().add(Shape::Noop);
    let response = bare(ui, |ui| ui.add(edit.background_color(Color32::TRANSPARENT)));
    if ui.is_rect_visible(response.rect) {
        let hot = if ui.is_enabled() && (response.hovered() || response.has_focus()) { 1.0 } else { 0.0 };
        ui.painter().set(glass, metal::slab(ui.ctx(), response.rect, Slab::Field, hot, false));
        focus_ring(ui, &response, response.rect);
    }
    response
}

/// egui's drop-down lists as the interface has them.
pub trait ListLook {
    /// [`egui::ComboBox::show_ui`], on warm glass in a small steel frame.
    fn show_list<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>>;
}

impl ListLook for egui::ComboBox {
    fn show_list<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        let glass = ui.painter().add(Shape::Noop);
        let arrow = |ui: &Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _open: bool| {
            let c = rect.center();
            ui.painter().add(Shape::convex_polygon(vec![c + vec2(-4.0, -2.5), c + vec2(4.0, -2.5), c + vec2(0.0, 3.5)], visuals.fg_stroke.color, Stroke::NONE));
        };
        let shown = bare(ui, |ui| {
            ui.spacing_mut().button_padding = list_padding(ui);
            self.icon(arrow).show_ui(ui, contents)
        });
        let (rect, response) = (shown.response.rect, &shown.response);
        if ui.is_rect_visible(rect) {
            let hot = if ui.is_enabled() && (response.hovered() || shown.inner.is_some()) { 1.0 } else { 0.0 };
            ui.painter().set(glass, metal::slab(ui.ctx(), rect, Slab::Field, hot, false));
            focus_ring(ui, response, rect);
        }
        shown
    }
}

/// The room round a drop-down's words: the style's own, and no less than keeps them clear of the steel round them.
fn list_padding(ui: &Ui) -> egui::Vec2 { ui.spacing().button_padding.max(vec2(10.0, 3.0)) }

/// A search box that matches the drop-downs it stands with: their height and side padding,
/// a magnifier in their arrows' column (where the hint leaves room for it), its hint (`hint`,
/// translated) quieter than typed text. `id` keeps its focus where it is looked up by (Ctrl+F).
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32, id: Option<egui::Id>) -> Response {
    let s = ui.spacing().clone();
    // (A drop-down's height.)
    let padding = list_padding(ui);
    let height = (ui.text_style_height(&TextStyle::Button) + 2.0 * padding.y).max(s.interact_size.y);
    let left = padding.x.round() as i8;
    let glyph_room = (padding.x + s.icon_width + s.icon_spacing).round() as i8;
    let wide = |words: &str| galley(ui, RichText::new(words)).size().x;
    // (A hint there is no room for is not cut short: that it is a search says enough.)
    let shown = if wide(hint) + 2.0 * left as f32 + 2.0 <= width { hint } else { t("Search") };
    let magnifier = wide(shown) + (left + glyph_room) as f32 + 2.0 <= width;
    let right = if magnifier { glyph_room } else { left };
    let mut edit = egui::TextEdit::singleline(text)
        .hint_text(RichText::new(shown).color(STEEL_DIM))
        .desired_width(width)
        .min_size(vec2(0.0, height))
        .vertical_align(Align::Center)
        .margin(Margin { left, right, top: 2, bottom: 2 });
    if let Some(id) = id {
        edit = edit.id(id);
    }
    let mut response = field(ui, edit);
    name_field(&response, hint);
    if magnifier {
        let glyph = pos2(response.rect.right() - padding.x - s.icon_width / 2.0, response.rect.center().y);
        if text.is_empty() {
            let color = if response.has_focus() {
                LIVE_BRIGHT
            } else if response.hovered() {
                TEXT_BRIGHT
            } else {
                STEEL
            };
            paint_glyph(ui.painter(), Glyph::Search, glyph, 1.0, color);
        } else {
            // With something in it, a cross in the magnifier's place: the mouse's way to the whole
            // list again. (It takes no focus: the keys clear the field itself.)
            let at = Rect::from_center_size(glyph, vec2(24.0, response.rect.height()));
            let cross = ui.interact(at, response.id.with("ta_ui::clear"), Sense::CLICK).on_hover_cursor(CursorIcon::PointingHand);
            cross.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), t("Clear the search")));
            paint_glyph(ui.painter(), Glyph::Close, glyph, 0.8, if cross.hovered() { TEXT_BRIGHT } else { STEEL });
            if cross.clicked() {
                text.clear();
                response.mark_changed();
                response.request_focus();
                crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
            }
        }
    }
    response
}

/// The height of a form's controls: a value box, a row of choices, a key binding.
pub const CONTROL_HEIGHT: f32 = 28.0;

/// How wide a slider's value box must be for the widest of `samples` (as the box letters
/// them), so a form's boxes can all be one width.
pub fn value_box_width(ui: &Ui, samples: &[&str]) -> f32 {
    let style = ui.style();
    let font = style.drag_value_text_style.resolve(style);
    let widest = samples.iter().map(|s| ui.painter().layout_no_wrap((*s).to_owned(), font.clone(), TEXT).size().x).fold(0.0, f32::max);
    (widest + 2.0 * style.spacing.button_padding.x + 2.0).max(style.spacing.interact_size.x).ceil()
}

/// The label of the row being laid out ([`in_row`]), for a screen reader: it names the row's slider,
/// box or drop-down, which says nothing of itself but its value, and its words follow what a button or
/// a choice of the row says ("CLEAR", "OFF"; on a key, "A").
#[derive(Clone)]
struct RowLabel {
    id: egui::Id,
    words: Arc<str>,
}

const ROW_LABEL: &str = "ta_ui::widgets::row_label";

/// Lays out the controls of a row whose label, `words`, is the widget `label`.
pub(crate) fn in_row(ui: &mut Ui, label: egui::Id, words: &str, add: impl FnOnce(&mut Ui)) {
    let key = egui::Id::new(ROW_LABEL);
    ui.data_mut(|d| d.insert_temp(key, RowLabel { id: label, words: words.into() }));
    add(ui);
    ui.data_mut(|d| d.remove::<RowLabel>(key));
}

fn row_label(ctx: &egui::Context) -> Option<RowLabel> {
    ctx.data(|d| d.get_temp(egui::Id::new(ROW_LABEL)))
}

/// `control`, which says its value alone, named by the label of the row it is in.
pub(crate) fn named_by_row(control: Response) -> Response {
    match row_label(&control.ctx) {
        Some(row) => control.labelled_by(row.id),
        None => control,
    }
}

/// `control`, one of several in a row, called `says` (translated here), and its row's words after it.
pub(crate) fn named_in_row(control: Response, says: &str) -> Response {
    let row = row_label(&control.ctx);
    let name = spoken(t(says), row.as_ref().map(|row| &*row.words));
    control.ctx.accesskit_node_builder(control.id, |node| node.set_label(name));
    control
}

/// What a control says, and what it is about where that does not say it.
fn spoken(says: &str, about: Option<&str>) -> String {
    about.map_or_else(|| says.to_owned(), |about| format!("{says}, {about}"))
}

/// A slider filling the room it has, its value in a box `value_box` wide at the right: a row of lights in a small steel
/// frame, alight as far as it is set, to a gap before the box; the box as tall as a form's other controls and level with
/// it, so a form's sliders and boxes line up whatever their values.
pub fn value_slider(ui: &mut Ui, slider: egui::Slider<'_>, value_box: f32) -> Response {
    let room = ui.available_width();
    ui.scope(|ui| {
        let spacing = ui.spacing_mut();
        spacing.item_spacing.x = space::M;
        spacing.interact_size = vec2(value_box, CONTROL_HEIGHT);
        spacing.slider_width = (room - value_box - space::M).max(60.0);
        let response = lit_slider(ui, slider);
        crate::pad::stays_in(&response);
        // (The rail and the box of its number: each a control of its own.)
        if let Some(row) = row_label(ui.ctx())
            && ui.ctx().accesskit_node_builder(response.id, |_| ()).is_some()
        {
            let (layer, place) = (ui.layer_id(), response.rect.expand(1.0));
            let made: Vec<egui::Id> = ui.ctx().viewport(|v| v.this_pass.widgets.get_layer(layer).filter(|w| w.sense.is_focusable() && place.contains_rect(w.rect)).map(|w| w.id).collect());
            for id in made {
                ui.ctx().accesskit_node_builder(id, |node| node.push_labelled_by(row.id.accesskit_id()));
            }
        }
        if response.changed() {
            let key = response.id.with("ta_ui::widgets::slider_tick");
            let now = ui.input(|i| i.time);
            if ui.data(|d| d.get_temp::<f64>(key)).is_none_or(|then| now - then >= 0.08) {
                ui.data_mut(|d| d.insert_temp(key, now));
                crate::sound::play(ui.ctx(), crate::sound::UiSound::Slider);
            }
        }
        response
    })
    .inner
}

/// How far in from its frame's rect a slider's first and last lights are.
const RAIL_INSET: f32 = 4.5;
/// How thick a slider's frame is, across.
const RAIL: f32 = 20.0;

/// egui's `slider`, level or upright, as a row of lights in a small steel frame; the box of its number, if it has one,
/// a field.
pub fn lit_slider(ui: &mut Ui, slider: egui::Slider<'_>) -> Response {
    let place = ui.painter().add(Shape::Noop);
    let style = ui.style().clone();
    let thick = ui.text_style_height(&TextStyle::Body).max(ui.spacing().interact_size.y);
    let visuals = ui.visuals_mut();
    // (Its two ends where the first and the last light are: a knob that wide is what egui keeps clear of them.)
    visuals.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: RAIL_INSET / (thick / 2.5) };
    visuals.slider_trailing_fill = false;
    let widgets = &mut visuals.widgets;
    for (state, fill, line) in [(&mut widgets.inactive, Color32::TRANSPARENT, LINE), (&mut widgets.hovered, INSET, STEEL_DIM), (&mut widgets.active, INSET, LIVE_DIM)] {
        (state.weak_bg_fill, state.bg_stroke, state.expansion) = (fill, Stroke::new(1.0, line), 0.0);
    }
    let response = ui.add(slider);
    ui.set_style(style);
    // What egui painted first is its rail and then its knob, which stands where the value is: ours in their place.
    let layer = ui.layer_id();
    let painted = ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let first: Vec<(usize, Rect)> = list.all_entries().enumerate().skip(place.0 + 1).filter_map(|(at, clipped)| match &clipped.shape { Shape::Rect(rect) => Some((at, rect.rect)), _ => None }).take(2).collect();
        for (at, _) in &first { list.reset_shape(egui::layers::ShapeIdx(*at)); }
        first
    });
    if let [(_, rail), (_, knob)] = painted[..] {
        let upright = rail.height() > rail.width();
        let frame = if upright { Rect::from_center_size(rail.center(), vec2(RAIL, rail.height())) } else { Rect::from_center_size(rail.center(), vec2(rail.width(), RAIL)) };
        let share = if upright { (frame.max.y - RAIL_INSET - knob.center().y) / (frame.height() - 2.0 * RAIL_INSET) } else { (knob.center().x - frame.min.x - RAIL_INSET) / (frame.width() - 2.0 * RAIL_INSET) };
        let mut works = Works::new(ui.ctx(), 0.62);
        works.fill(frame.shrink(2.0), DARK_RAIL);
        if ui.is_enabled() {
            let held = response.hovered() || response.dragged() || response.has_focus();
            works.lights(frame.shrink(RAIL_INSET), share, Lamp::Green, if held { 1.0 } else { 0.35 });
        } else {
            works.lights(frame.shrink(RAIL_INSET), 0.0, Lamp::Green, 0.0);
            works.tint(Color32::from_gray(150));
        }
        works.slim(frame);
        ui.painter().set(place, works.done());
        // (The focus is the rail's or its box's.)
        let own = ui.ctx().read_response(response.id).map_or(frame, |own| own.rect);
        focus_ring(ui, &response, if own.contains(frame.center()) { frame } else { own });
    }
    response
}

/// The dark behind a row of lights.
const DARK_RAIL: Color32 = Color32::from_rgb(4, 7, 3);

/// A key binding ("Ctrl+F", "MouseMiddle", "" for none) as the keys it takes, [CTRL] + [F], in a
/// field `width` wide, lit under the pointer: wider for a long one, and once that would be
/// over `most`, its keys closer and lettered smaller. While it waits for a new one (`waiting`: the
/// modifiers held so far, "Ctrl+Shift"), "PRESS A KEY…" in green light, or those modifiers' keys and
/// the gap the key they go with will fill.
pub fn key_binding(ui: &mut Ui, binding: &str, waiting: Option<&str>, width: f32, most: f32) -> Response {
    const CAP: f32 = 22.0;
    // The lettering's size, the room beside it on its key and the room beside a plus, the largest
    // that fits first.
    const SIZES: [[f32; 3]; 5] = [[12.0, 6.0, 6.0], [12.0, 4.0, 3.0], [11.0, 3.5, 2.0], [10.0, 3.0, 1.0], [9.0, 2.0, 1.0]];
    let named = crate::keys::shown(binding);
    let shown = match waiting {
        Some("") => String::new(),
        Some(held) => format!("{held}+…"),
        None if binding.is_empty() => String::new(),
        None => named.clone(),
    };
    let laid_out = |[size, side, gap]: [f32; 3]| {
        let lettering = |text: &str, size| galley(ui, RichText::new(text).font(strong(size)));
        let keys: Vec<Arc<Galley>> = shown.split('+').map(str::trim).filter(|k| !k.is_empty()).map(|k| lettering(&crate::i18n::upper(k), size)).collect();
        let plus = lettering("+", size - 1.0);
        let caps: Vec<f32> = keys.iter().map(|k| (k.size().x + 2.0 * side).max(CAP)).collect();
        let row = caps.iter().sum::<f32>() + caps.len().saturating_sub(1) as f32 * (plus.size().x + 2.0 * gap);
        (keys, caps, plus, gap, row)
    };
    let [larger @ .., least] = SIZES;
    let (keys, caps, plus, gap, row) = larger.into_iter().map(laid_out).find(|(.., row)| row + 12.0 <= most).unwrap_or_else(|| laid_out(least));
    let (rect, response) = ui.allocate_exact_size(vec2(width.max(row + 12.0), CONTROL_HEIGHT), Sense::click());
    // (Enter or Space, given to it as its key and held a little long, does not ask for another.)
    let response = crate::fresh::answer(response, false);
    let (action, says) = (row_label(ui.ctx()), if waiting.is_some() { t("PRESS A KEY…") } else { &named });
    // (The action first: its key says little.)
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), action.as_ref().map_or_else(|| says.to_owned(), |action| spoken(&action.words, Some(says)))));
    reveal_focus(ui, &response);
    if response.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Button);
    }
    if ui.is_rect_visible(rect) {
        let hot = if waiting.is_some() || response.hovered() { 1.0 } else { 0.0 };
        let painter = ui.painter();
        painter.add(metal::slab(ui.ctx(), rect, Slab::Field, hot, false));
        let pulse = 0.65 + 0.35 * (ui.input(|i| i.time) as f32 * 4.0).sin().abs();
        if waiting.is_some() {
            ui.ctx().request_repaint();
        }
        if keys.is_empty() {
            let (words, colour) = if waiting.is_some() { (t("PRESS A KEY…").to_string(), LIVE_BRIGHT.gamma_multiply(pulse)) } else { (crate::i18n::upper(&named), STEEL_DIM) };
            let text = galley(ui, RichText::new(words).font(strong(12.0)));
            painter.galley(rect.center() - text.size() / 2.0, text, colour);
        } else {
            let last = keys.len() - 1;
            let mut x = rect.center().x - row / 2.0;
            for (i, (key, w)) in keys.into_iter().zip(caps).enumerate() {
                if i > 0 {
                    painter.galley(pos2(x + gap, rect.center().y - plus.size().y / 2.0), plus.clone(), STEEL_DIM);
                    x += plus.size().x + 2.0 * gap;
                }
                let cap = Rect::from_min_size(pos2(x, rect.center().y - CAP / 2.0), vec2(w, CAP));
                if waiting.is_some() && i == last {
                    painter.galley(cap.center() - key.size() / 2.0, key, LIVE_BRIGHT.gamma_multiply(pulse));
                } else {
                    painter.add(metal::slab(ui.ctx(), cap, Slab::Plate, hot, false));
                    metal::slab_text(painter, cap.center(), key, Slab::Plate.text(hot), false);
                }
                x += w;
            }
        }
        focus_ring(ui, &response, rect);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A row of mutually exclusive options, a worn plate each with a lamp, the chosen one's alight;
/// `changed()` is set when the selection changes. The plates are all as wide as the widest needs
/// where there is room; where there is not, as wide as their own lettering, then tighter, then in
/// smaller lettering, and failing that they become a drop-down list.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> Response {
    segments(ui, value, options, Make { translate: true, ..Make::default() })
}

/// [`segmented`] across all the room it has (a form's column), its plates sharing it.
pub fn segmented_fill<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> Response {
    segments(ui, value, options, Make { translate: true, fill: true, ..Make::default() })
}

/// [`segmented`] with labels shown as they are, not translated (names from the game data).
pub fn segmented_raw<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> Response {
    segments(ui, value, options, Make::default())
}

/// [`segmented_raw`] across all the room it has (a tab for each, across a column).
pub fn segmented_raw_fill<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> Response {
    segments(ui, value, options, Make { fill: true, ..Make::default() })
}

/// How many there are to be of something, 1 to `most`: a plate for each number across all the room it has, the lamps alight
/// up to the one chosen, as many as there will be.
pub fn segmented_count(ui: &mut Ui, value: &mut usize, most: usize) -> Response {
    let labels: Vec<String> = (1..=most).map(|count| count.to_string()).collect();
    let options: Vec<(usize, &str)> = labels.iter().enumerate().map(|(at, label)| (at + 1, label.as_str())).collect();
    segments(ui, value, &options, Make { fill: true, counts: true, ..Make::default() })
}

/// How a row of [`segments`] is made: its labels translated, or as they are; across all the room it has; counting, all up to
/// the chosen one alight.
#[derive(Clone, Copy, Default)]
struct Make {
    translate: bool,
    fill: bool,
    counts: bool,
}

fn segments<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)], make: Make) -> Response {
    // (Beside its lettering a plate has its lamp, 5 wide, 9 from its right edge; 5 on a figure's narrow one.)
    const PAD: f32 = 36.0;
    const TIGHT_PAD: f32 = 27.0;
    const FIGURE_PAD: f32 = 18.0;
    const LEAST: f32 = 58.0;
    const HEIGHT: f32 = 28.0;
    let Make { translate, fill, counts } = make;
    let shown = |label: &str| if translate { t(label).to_owned() } else { label.to_owned() };
    let lettering = |size: f32| -> Vec<Arc<Galley>> { options.iter().map(|(_, label)| galley(ui, RichText::new(shown(label)).font(strong(size)))).collect() };
    let fit = |galleys: &[Arc<Galley>], pad: f32, least: f32| -> Vec<f32> { galleys.iter().map(|g| (g.size().x + pad).max(least)).collect() };
    let mut galleys = lettering(13.0);
    let room = ui.available_width();
    let widest = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let equal = (widest + PAD).max(LEAST);
    let mut widths = vec![equal; galleys.len()];
    if equal * galleys.len() as f32 > room {
        widths = fit(&galleys, PAD, LEAST);
        if widths.iter().sum::<f32>() > room {
            widths = fit(&galleys, if counts { FIGURE_PAD } else { TIGHT_PAD }, 0.0);
            if widths.iter().sum::<f32>() > room {
                galleys = lettering(11.0);
                widths = fit(&galleys, if counts { FIGURE_PAD } else { TIGHT_PAD }, 0.0);
                if widths.iter().sum::<f32>() > room {
                    return segmented_list(ui, value, options, make);
                }
            }
        }
        // (Numbers side by side are all as wide, whatever their figures.)
        let alike = room / widths.len() as f32;
        if counts && widths.iter().all(|w| *w <= alike) { widths.fill(alike); }
    }
    if fill {
        let spare = (room - widths.iter().sum::<f32>()) / widths.len() as f32;
        widths.iter_mut().for_each(|w| *w += spare.max(0.0));
    }
    let (rect, mut response) = ui.allocate_exact_size(vec2(widths.iter().sum(), HEIGHT), Sense::hover());
    let segments: Vec<Rect> = widths
        .iter()
        .scan(rect.min.x, |x, w| {
            let segment = Rect::from_min_size(pos2(*x, rect.min.y), vec2(*w, HEIGHT));
            *x += w;
            Some(segment)
        })
        .collect();
    // Clicks first, so that the lamps change in the frame a new choice is made.
    let mut hits = Vec::with_capacity(options.len());
    let row = row_label(ui.ctx());
    for (i, ((option, label), segment)) in options.iter().zip(&segments).enumerate() {
        let seg = ui.interact(*segment, response.id.with(i), Sense::click());
        let selected = *value == *option;
        seg.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), selected, spoken(&shown(label), row.as_ref().map(|row| &*row.words))));
        reveal_focus(ui, &seg);
        if seg.clicked() && !selected {
            *value = *option;
            response.mark_changed();
            crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
        }
        hits.push(seg);
    }
    let chosen = options.iter().position(|(option, _)| *option == *value);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let reduced = crate::motion::reduced(ui.ctx());
    let eased = |id: egui::Id, on: bool, time: f32| if reduced { if on { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(id, on, time) };
    for (i, ((segment, seg), text)) in segments.iter().zip(&hits).zip(galleys).enumerate() {
        // (A hairline of the dark between each two.)
        let plate = Rect::from_min_max(segment.min + vec2(if i > 0 { 0.5 } else { 0.0 }, 0.0), segment.max - vec2(if i + 1 < segments.len() { 0.5 } else { 0.0 }, 0.0));
        let is_chosen = chosen == Some(i);
        let alight = is_chosen || counts && chosen.is_some_and(|chosen| i < chosen);
        let lit = eased(seg.id.with("lit"), alight, 0.12);
        let hot = eased(seg.id.with("hot"), ui.is_enabled() && seg.hovered() && !is_chosen, 0.1);
        plate_choice(ui, plate, text, PlateLook { hot, down: seg.is_pointer_button_down_on() && !is_chosen, lit, lamps: 1, light: Lamp::Green, chosen: alight });
        focus_ring(ui, seg, plate.shrink(4.0));
        if seg.hovered() && !is_chosen {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }
    response
}

/// The width to give an egui `ComboBox` so it keeps one width whichever of `labels` it
/// shows (its `width` is only a least: a box grows to the text chosen), at least `min`.
pub fn combo_width<S: Into<String>>(ui: &Ui, labels: impl IntoIterator<Item = S>, min: f32) -> f32 {
    let font = TextStyle::Button.resolve(ui.style());
    let s = ui.spacing();
    let widest = labels.into_iter().map(|l| ui.painter().layout_no_wrap(l.into(), font.clone(), TEXT).size().x).fold(0.0, f32::max);
    (widest + s.icon_spacing + s.icon_width + 2.0 * list_padding(ui).x).ceil().max(min)
}

/// [`segmented`] as a drop-down list, where its segments would not fit: as wide as they would have been, where they fill
/// their room.
fn segmented_list<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)], make: Make) -> Response {
    let shown_label = |label: &str| if make.translate { t(label).to_owned() } else { label.to_owned() };
    let shown = options.iter().find(|(o, _)| *o == *value).map_or(String::new(), |(_, label)| shown_label(label));
    // (Two rows with the same choices, as SHADOWS and EFFECTS, are two lists: by their names.)
    let row = row_label(ui.ctx()).map(|row| row.words);
    let id = ui.id().with(("ta_ui::segmented", row.as_deref(), options.iter().map(|(_, label)| *label).collect::<Vec<_>>()));
    let mut changed = false;
    let mut response = egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(ui.available_width().min(if make.fill { f32::INFINITY } else { 240.0 }))
        .show_list(ui, |ui| {
            for (option, label) in options {
                if ui.selectable_label(*value == *option, shown_label(label)).clicked() && *value != *option {
                    *value = *option;
                    changed = true;
                }
            }
        })
        .response;
    // (Named by its row, or by the choices it holds, as the row of them is read: a list with no name
    // said nothing of what it chose. A caller with a caption of its own names it after this.)
    let name = row.map_or_else(|| options.iter().map(|(_, label)| shown_label(label)).collect::<Vec<_>>().join(", "), |row| row.to_string());
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
    if changed {
        response.mark_changed();
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
    }
    response
}

// ---- Status --------------------------------------------------------------------------------

/// Kind of [`status_mark`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Present / fine (green check).
    Ok,
    /// Optional and absent (dim cross).
    Absent,
    /// Required and missing (red cross).
    Error,
}

impl Mark {
    /// What the mark says, for a screen reader (translated where it is said).
    pub fn name(self) -> &'static str {
        match self {
            Mark::Ok => n("OK"),
            Mark::Absent => n("Not present"),
            Mark::Error => n("Error"),
        }
    }
}

/// A path on one line, no wider than `width`: where it is longer its middle is left out, a folder at a time
/// (`C:\Users\…\TA Reborn\mods`), then letter by letter where its two ends alone are too long. And whether any of it was.
pub fn path_galley(ui: &Ui, path: &std::path::Path, font: egui::FontId, color: Color32, width: f32) -> (Arc<Galley>, bool) {
    let whole = path.display().to_string();
    let set = |words: &str| galley(ui, RichText::new(words).font(font.clone()).color(color));
    let full = set(&whole);
    if full.size().x <= width { return (full, false); }
    let parts: Vec<&str> = whole.split_inclusive(['\\', '/']).collect();
    let between = whole.chars().find(|c| matches!(c, '\\' | '/')).unwrap_or(std::path::MAIN_SEPARATOR);
    for kept in (2..parts.len()).rev() {
        let head = kept / 2;
        let words = set(&format!("{}…{between}{}", parts[..head].concat(), parts[parts.len() - (kept - head)..].concat()));
        if words.size().x <= width { return (words, true); }
    }
    let letters: Vec<char> = whole.chars().collect();
    let cut = |kept: usize| -> String { letters[..kept / 2].iter().chain(&['…']).chain(&letters[letters.len() - (kept - kept / 2)..]).collect() };
    let (mut fits, mut over) = (0, letters.len());
    while over - fits > 1 {
        let middle = (fits + over) / 2;
        if set(&cut(middle)).size().x <= width { fits = middle } else { over = middle }
    }
    (set(&cut(fits)), true)
}

/// A small square status indicator, its state named for a screen reader ([`Mark::name`]).
pub fn status_mark(ui: &mut Ui, mark: Mark) -> Response {
    status_mark_named(ui, mark, Some(t(mark.name())))
}

/// [`status_mark`] named `name` for a screen reader, or not at all (`None`) where the words
/// beside it say everything (a row that reads "Battle Tactics: not found").
pub fn status_mark_named(ui: &mut Ui, mark: Mark, name: Option<&str>) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    if let Some(name) = name {
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), name));
    }
    // A tile of an annunciator: its glass alight in the colour of the state, the sign dark on it; out, the sign is pale.
    let tile = rect.shrink(1.5);
    let (light, on, ink) = match mark {
        Mark::Ok => (Lamp::Green, 1.0, Color32::from_rgb(4, 24, 4)),
        Mark::Error => (Lamp::Red, 1.0, Color32::from_rgb(34, 4, 2)),
        Mark::Absent => (Lamp::Green, 0.0, STEEL),
    };
    let painter = ui.painter();
    let mut works = Works::new(ui.ctx(), 1.0);
    works.fill(tile.expand(1.0), Color32::from_black_alpha(165));
    works.one_lamp(tile, on, light);
    painter.add(works.done());
    if mark == Mark::Ok {
        paint_check(painter, tile.shrink(0.5), Stroke::new(2.4, ink));
    } else {
        let s = tile.shrink(4.2);
        let stroke = Stroke::new(if on > 0.0 { 2.4 } else { 1.6 }, ink);
        painter.line_segment([s.left_top(), s.right_bottom()], stroke);
        painter.line_segment([s.right_top(), s.left_bottom()], stroke);
    }
    response
}

/// How something stands, in words, three lamps alight before them ("GAME DATA VERIFIED").
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let text = galley(ui, RichText::new(t(text)).font(strong(12.0)).color(color));
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 30.0, 26.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), text.text()));
    let painter = ui.painter();
    let mut works = Works::new(ui.ctx(), 1.0);
    works.lamps(Rect::from_center_size(pos2(rect.min.x + 11.5, rect.center().y), vec2(19.0, 13.0)), 3, 3.0, Lamp::of(color));
    painter.add(works.done());
    metal::outlined(painter, pos2(rect.min.x + 29.0, rect.center().y - text.size().y / 2.0).round(), text, color);
    response
}

/// A switch among others: a worn plate with its lettering and a lamp, alight when `on`; a click asks for it to turn (the
/// caller turns what it stands for). For a set of options any of which may be on.
pub fn chip(ui: &mut Ui, text: &str, on: bool) -> Response {
    let enabled = ui.is_enabled();
    let label = t(text);
    let words = galley(ui, RichText::new(label).font(strong(12.5)));
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 34.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, on, label));
    reveal_focus(ui, &response);
    let hot = if enabled && response.hovered() { 1.0 } else { 0.0 };
    if hot > 0.0 {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let lit = if !on { 0.0 } else if enabled { 1.0 } else { 0.5 };
    plate_choice(ui, rect, words, PlateLook { hot, down: response.is_pointer_button_down_on(), lit, lamps: 1, light: Lamp::Green, chosen: on });
    focus_ring(ui, &response, rect.shrink(2.0));
    if response.clicked() {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle);
    }
    response
}

/// A tiny tag such as "FOLDER" or "v1.2": coloured lettering in a hairline of its colour. In a row that
/// wraps (`horizontal_wrapped`), one wider than the whole row wraps its words within it, taller,
/// rather than running out of it.
pub fn tag(ui: &mut Ui, text: &str, color: Color32) -> Response {
    tag_words(ui, t(text), color)
}

/// A [`tag`] of words already in the player's language, drawn as given: a mod's own words (its
/// `lang/`'s, else as it wrote them), which the interface's translations must not change.
pub fn tag_words(ui: &mut Ui, words: &str, color: Color32) -> Response {
    let words = tag_text(words, color);
    let row = ui.max_rect().width();
    let text = galley(ui, words.clone());
    let text = if ui.layout().main_wrap() && text.size().x + 12.0 > row && row > 24.0 { wrapped_galley(ui, words, row - 12.0) } else { text };
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 12.0, (text.size().y + 4.0).max(18.0)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), text.text()));
    ui.painter().rect(rect, CornerRadius::ZERO, Color32::from_black_alpha(90), Stroke::new(1.0, color.gamma_multiply(0.4)), StrokeKind::Inside);
    ui.painter().galley(rect.center() - text.size() / 2.0, text, color);
    response
}

/// How wide [`tag_words`] draws `words` on one line.
pub fn tag_width(ui: &Ui, words: &str) -> f32 {
    galley(ui, tag_text(words, Color32::PLACEHOLDER)).size().x + 12.0
}

fn tag_text(words: &str, color: Color32) -> RichText {
    RichText::new(words).font(strong(10.5)).color(color)
}

// ---- Navigation ----------------------------------------------------------------------------

/// Icons of the navigation rail (the launcher's pages, the settings' categories).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavIcon {
    Play,
    Mods,
    /// A folded map.
    Maps,
    Settings,
    About,
    /// A crosshair.
    Gameplay,
    /// A mouse.
    Controls,
    /// A window with a side panel.
    Interface,
    /// A figure with open arms in a ring (the access symbol).
    Accessibility,
    /// Sun over a mountain.
    Graphics,
    /// A monitor.
    Display,
    /// A loudspeaker.
    Sound,
    /// A dial and its needle (the benchmark).
    Benchmark,
    /// A person from the shoulders up (the profile).
    Profile,
    /// An arrow going back round (what was changed, to put back).
    Changed,
}

/// One entry of the navigation rail: a button with the page's name; the page shown has green light behind its glass and
/// three lamps, which come on one after the other as it is chosen (no dark lamps on the others: a column of them read as
/// stray marks), fewer beside a long name. `badge` shows a small count on the right.
pub fn nav_item(ui: &mut Ui, label: &str, badge: Option<(String, Color32)>, selected: bool) -> Response {
    nav_item_sized(ui, label, badge, selected, NAV_ITEM_HEIGHT)
}

/// A [`nav_item`]'s height: its button and the room between it and the next.
pub const NAV_ITEM_HEIGHT: f32 = 46.0;

/// A [`nav_item`] `height` tall (a rail that has to fit a short window).
pub fn nav_item_sized(ui: &mut Ui, label: &str, badge: Option<(String, Color32)>, selected: bool, height: f32) -> Response {
    nav_item_hinted(ui, label, badge, selected, height, None)
}

/// [`nav_item_sized`] with one hint beside it (`hint`: a shortcut), never under the pointer
/// where it would cover the next item; the label in it too when the label had to be shrunk to
/// fit, and no hint at all for a label shown whole with nothing to add.
pub fn nav_item_hinted(ui: &mut Ui, label: &str, badge: Option<(String, Color32)>, selected: bool, height: f32, hint: Option<&str>) -> Response {
    nav_entry(ui, label, badge, None, selected, height, hint)
}

/// [`nav_item_sized`] with how many there are of something behind it at its right, in quiet figures
/// without a badge's frame: as shown, and as a screen reader says it.
pub fn nav_item_counted(ui: &mut Ui, label: &str, count: Option<(String, String)>, selected: bool, height: f32) -> Response {
    let (shown, spoken) = count.unzip();
    nav_entry(ui, label, shown.map(|shown| (shown, STEEL)), Some(spoken), selected, height, None)
}

/// The button of a rail's entry in its row, `rect`: the rest is between it and the next.
pub fn nav_button(rect: Rect) -> Rect { rect.shrink2(vec2(0.0, (rect.height() * 0.07).clamp(1.0, 3.5).round())) }

/// An entry of the rail; `quiet`: its badge is bare figures, said so by a screen reader after its name.
fn nav_entry(ui: &mut Ui, label: &str, badge: Option<(String, Color32)>, quiet: Option<Option<String>>, selected: bool, height: f32, hint: Option<&str>) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    nav_entry_at(ui, response, nav_button(rect), label, badge, quiet, selected, hint)
}

/// [`nav_item_hinted`] over the whole of `button`: in a rail that says itself where each of its entries goes.
pub fn nav_item_in(ui: &mut Ui, button: Rect, label: &str, badge: Option<(String, Color32)>, selected: bool, hint: Option<&str>) -> Response {
    let response = ui.interact(button, ui.id().with(("nav item", label)), Sense::click());
    nav_entry_at(ui, response, button, label, badge, None, selected, hint)
}

#[allow(clippy::too_many_arguments)]
fn nav_entry_at(ui: &mut Ui, response: Response, button: Rect, label: &str, badge: Option<(String, Color32)>, quiet: Option<Option<String>>, selected: bool, hint: Option<&str>) -> Response {
    let label = t(label);
    response.widget_info(|| {
        let says = quiet.as_ref().and_then(|count| count.as_ref()).map_or_else(|| label.to_string(), |count| format!("{label}, {count}"));
        WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, says)
    });
    reveal_focus(ui, &response);
    if response.clicked() && !selected {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Tab);
    }
    if !ui.is_rect_visible(button) {
        return response;
    }
    let reduced = crate::motion::reduced(ui.ctx());
    let eased = |key: &str, on: bool| if reduced { if on { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(response.id.with(key), on, 0.15) };
    let (on, hot) = (eased("on", selected), eased("hot", response.hovered() && !selected).max(press_light(ui, &response)));
    let painter = ui.painter();
    painter.add(metal::slab(ui.ctx(), button, if selected { Slab::Main } else { Slab::Plain }, hot, response.is_pointer_button_down_on() && !selected));
    let color = if selected { CREAM_BRIGHT } else { Slab::Plain.text(hot) };
    // (The name as large as there is height for, in a wide rail; no larger in a narrow one, where the longest would be set small.)
    let size = if button.height() >= 40.0 { 16.0 + ((button.width() - 160.0) / 15.0).clamp(0.0, 3.0) } else if button.height() >= 34.0 { 16.0 } else if button.height() >= 26.0 { 14.5 } else { 13.0 };
    let natural = galley(ui, RichText::new(label).font(strong(size))).size().x;
    let framed = quiet.is_none();
    let badge = badge.map(|(text, color)| {
        let text = galley(ui, RichText::new(text).font(if framed { strong(11.0) } else { value(13.0) }).color(color));
        let wide = text.size().x + if framed { 10.0 } else { 0.0 };
        (text, wide, color)
    });
    // From its right: the lamps of the page shown, then the badge. (As many lamps as leave the name the size it has while
    // another page is shown; one, at the cost of a little of that, where it is long.)
    let inset = metal::slab_inset(button.size()) + 3.0;
    let left = button.min.x + inset;
    let mut right = button.max.x - inset;
    let across = |lamps: usize| if lamps == 0 { 0.0 } else { 7.0 * lamps as f32 - 2.0 };
    let whole = right - left - badge.as_ref().map_or(0.0, |(_, wide, _)| wide + 7.0);
    let beside = |lamps: usize| whole - across(lamps) - 7.0;
    let lamps = (1..=3).rev().find(|lamps| natural.min(whole) <= beside(*lamps)).unwrap_or(usize::from(natural * 0.74 <= beside(1)));
    if on > 0.0 && lamps > 0 {
        let tall = (button.height() * 0.4).clamp(9.0, 16.0).round();
        let mut works = Works::new(ui.ctx(), 1.0);
        works.lamps(Rect::from_min_size(pos2(right - across(lamps), button.center().y - tall / 2.0), vec2(across(lamps), tall)), lamps, lamps as f32 * on, Lamp::Green);
        painter.add(works.done());
    }
    if selected && lamps > 0 { right -= across(lamps) + 7.0; }
    if let Some((text, wide, color)) = badge {
        let r = Rect::from_center_size(pos2(right - wide / 2.0, button.center().y), vec2(wide, 18.0));
        if framed {
            painter.rect(r, CornerRadius::ZERO, color.gamma_multiply(0.12), Stroke::new(1.0, color.gamma_multiply(0.5)), StrokeKind::Inside);
        }
        painter.galley(r.center() - text.size() / 2.0, text, color);
        right -= wide + 7.0;
    }
    // The name in the button's middle, or, where that runs into what is at its right, in the middle of what is left.
    let room = (right - left).max(1.0);
    let shrunk = natural > room + 0.5;
    let text = fitted_galley(ui, |size| RichText::new(label).font(strong(size)), size, room, 0.72);
    let x = button.center().x.min(right - text.size().x / 2.0).max(left + text.size().x / 2.0);
    metal::slab_text(painter, pos2(x, button.center().y), text, color, response.is_pointer_button_down_on() && !selected);
    focus_ring(ui, &response, button);
    let tip = match (shrunk, hint) {
        (true, Some(hint)) => Some(format!("{label} · {hint}")),
        (true, None) => Some(label.to_string()),
        (false, Some(hint)) => Some(hint.to_string()),
        (false, None) => None,
    };
    let response = match tip {
        Some(tip) => response.side_tip(tip),
        None => response,
    };
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A [`nav_item`] of a narrow rail: the icon alone (the name and `hint` in its tooltip), `badge`
/// over its corner; `size` tall. The page shown has green light behind its glass, and its lamps under its icon where
/// there is room for them.
pub fn nav_icon_item(ui: &mut Ui, icon: NavIcon, label: &str, badge: Option<(String, Color32)>, selected: bool, size: f32, hint: Option<&str>) -> Response {
    let label = t(label);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label));
    reveal_focus(ui, &response);
    if response.clicked() && !selected {
        crate::sound::play(ui.ctx(), crate::sound::UiSound::Tab);
    }
    if ui.is_rect_visible(rect) {
        let hot = if response.hovered() && !selected { 1.0 } else { 0.0f32 }.max(press_light(ui, &response));
        let button = nav_button(rect);
        let down = response.is_pointer_button_down_on() && !selected;
        let painter = ui.painter();
        painter.add(metal::slab_slim(ui.ctx(), button, if selected { Slab::Main } else { Slab::Plain }, hot, down));
        let color = if down { ON_LIVE } else if selected { CREAM_BRIGHT } else { Slab::Plain.text(hot) };
        let lamps = selected && button.height() >= 38.0;
        let icon_at = button.center() - vec2(0.0, if lamps { 4.0 } else { 0.0 });
        paint_nav_icon(painter, icon, Rect::from_center_size(icon_at, vec2(20.0, 20.0)), color);
        if lamps {
            let mut works = Works::new(ui.ctx(), 1.0);
            works.lamps(Rect::from_center_size(pos2(icon_at.x, button.max.y - 9.0), vec2(25.0, 4.0)), 3, 3.0, Lamp::Green);
            painter.add(works.done());
        }
        focus_ring(ui, &response, button);
        if let Some((text, badge_color)) = badge {
            let text = galley(ui, RichText::new(text).font(strong(10.0)).color(badge_color));
            let r = Rect::from_center_size(icon_at + vec2(12.0, -10.0), vec2((text.size().x + 7.0).max(15.0), 15.0));
            painter.rect(r, CornerRadius::ZERO, BG_DEEP, Stroke::new(1.0, badge_color.gamma_multiply(0.7)), StrokeKind::Inside);
            painter.galley(r.center() - text.size() / 2.0, text, badge_color);
        }
    }
    let tip = match hint {
        Some(hint) => format!("{label} · {hint}"),
        None => label.to_string(),
    };
    response.side_tip(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// The rail's `icon` in the middle of `r` (16 points across), in `color`: for what leads to its
/// page from elsewhere as well.
pub fn paint_nav_icon(painter: &Painter, icon: NavIcon, r: Rect, color: Color32) {
    let c = r.center();
    let stroke = Stroke::new(1.6, color);
    match icon {
        NavIcon::Changed => paint_glyph(painter, Glyph::Undo, c, 1.3, color),
        NavIcon::Play => {
            painter.add(Shape::convex_polygon(
                vec![pos2(c.x - 5.0, c.y - 7.0), pos2(c.x + 7.0, c.y), pos2(c.x - 5.0, c.y + 7.0)],
                color,
                Stroke::NONE,
            ));
        }
        NavIcon::Mods => {
            // Stacked layers: the load order.
            for (k, dy) in [(0, 5.0), (1, 0.0), (2, -5.0)] {
                let y = c.y + dy;
                let diamond = vec![pos2(c.x, y - 4.0), pos2(c.x + 8.0, y), pos2(c.x, y + 4.0), pos2(c.x - 8.0, y)];
                if k == 2 {
                    painter.add(Shape::convex_polygon(diamond, color, Stroke::NONE));
                } else {
                    painter.add(Shape::closed_line(diamond, stroke));
                }
            }
        }
        NavIcon::Maps => {
            painter.add(Shape::closed_line(vec![pos2(c.x - 8.0,c.y - 6.0),pos2(c.x - 2.5,c.y - 8.0),pos2(c.x + 2.5,c.y - 5.0),pos2(c.x + 8.0,c.y - 7.0),pos2(c.x + 8.0,c.y + 6.0),pos2(c.x + 2.5,c.y + 8.0),pos2(c.x - 2.5,c.y + 5.0),pos2(c.x - 8.0,c.y + 7.0)], stroke));
            painter.line_segment([pos2(c.x - 2.5,c.y - 8.0),pos2(c.x - 2.5,c.y + 5.0)], stroke);
            painter.line_segment([pos2(c.x + 2.5,c.y - 5.0),pos2(c.x + 2.5,c.y + 8.0)], stroke);
        }
        NavIcon::Settings => {
            // Three faders.
            for (dy, knob) in [(-5.5, -3.0), (0.0, 4.0), (5.5, -1.0)] {
                painter.hline((c.x - 8.0)..=(c.x + 8.0), c.y + dy, stroke);
                painter.rect_filled(Rect::from_center_size(pos2(c.x + knob, c.y + dy), vec2(4.0, 5.0)), CornerRadius::ZERO, color);
            }
        }
        NavIcon::About => {
            painter.circle_stroke(c, 8.0, stroke);
            painter.circle_filled(pos2(c.x, c.y - 3.8), 1.3, color);
            painter.vline(c.x, (c.y - 1.0)..=(c.y + 4.5), Stroke::new(1.8, color));
        }
        NavIcon::Gameplay => {
            painter.circle_stroke(c, 6.0, stroke);
            painter.circle_filled(c, 1.6, color);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                painter.line_segment([c + vec2(dx, dy) * 4.0, c + vec2(dx, dy) * 9.0], stroke);
            }
        }
        NavIcon::Controls => {
            let body = Rect::from_center_size(c, vec2(11.0, 16.0));
            painter.rect_stroke(body, CornerRadius::same(5), stroke, StrokeKind::Middle);
            painter.vline(c.x, (body.min.y)..=(c.y - 2.0), stroke);
            painter.hline((body.min.x)..=(body.max.x), c.y - 2.0, stroke);
            painter.rect_filled(Rect::from_min_max(pos2(body.min.x + 1.0, body.min.y + 1.0), pos2(c.x, c.y - 2.0)), CornerRadius { nw: 4, ..CornerRadius::ZERO }, color);
        }
        NavIcon::Interface => {
            let frame = Rect::from_center_size(c, vec2(17.0, 13.0));
            painter.rect_stroke(frame, CornerRadius::ZERO, stroke, StrokeKind::Middle);
            painter.rect_filled(Rect::from_min_max(frame.min, pos2(frame.min.x + 5.0, frame.max.y)), CornerRadius::ZERO, color);
            painter.hline((frame.min.x + 7.5)..=(frame.max.x - 2.0), frame.min.y + 4.0, stroke);
        }
        NavIcon::Accessibility => {
            painter.circle_stroke(c, 8.5, Stroke::new(1.4, color));
            painter.circle_filled(pos2(c.x, c.y - 4.6), 1.7, color);
            painter.hline((c.x - 5.0)..=(c.x + 5.0), c.y - 1.6, stroke);
            painter.vline(c.x, (c.y - 1.6)..=(c.y + 1.8), Stroke::new(2.0, color));
            painter.line_segment([pos2(c.x, c.y + 1.4), pos2(c.x - 3.0, c.y + 5.6)], stroke);
            painter.line_segment([pos2(c.x, c.y + 1.4), pos2(c.x + 3.0, c.y + 5.6)], stroke);
        }
        NavIcon::Graphics => {
            painter.add(Shape::closed_line(vec![pos2(c.x - 8.5, c.y + 6.0), pos2(c.x - 2.5, c.y - 3.0), pos2(c.x + 1.0, c.y + 1.5), pos2(c.x + 3.5, c.y - 1.0), pos2(c.x + 8.5, c.y + 6.0)], stroke));
            painter.circle_filled(pos2(c.x + 4.5, c.y - 5.5), 2.4, color);
        }
        NavIcon::Display => {
            let screen = Rect::from_min_max(pos2(c.x - 8.5, c.y - 7.0), pos2(c.x + 8.5, c.y + 4.0));
            painter.rect_stroke(screen, CornerRadius::same(1), stroke, StrokeKind::Middle);
            painter.vline(c.x, (screen.max.y)..=(c.y + 7.5), stroke);
            painter.hline((c.x - 4.5)..=(c.x + 4.5), c.y + 7.5, stroke);
        }
        NavIcon::Benchmark => {
            let centre = pos2(c.x, c.y + 4.0);
            let arc: Vec<Pos2> = (0..=12)
                .map(|k| {
                    let a = std::f32::consts::PI * (1.0 + k as f32 / 12.0);
                    pos2(centre.x + 8.5 * a.cos(), centre.y + 8.5 * a.sin())
                })
                .collect();
            painter.add(Shape::line(arc, stroke));
            let a = std::f32::consts::PI * 1.72;
            painter.line_segment([centre, pos2(centre.x + 7.5 * a.cos(), centre.y + 7.5 * a.sin())], Stroke::new(1.8, color));
            painter.circle_filled(centre, 2.0, color);
        }
        NavIcon::Profile => {
            painter.circle_stroke(pos2(c.x, c.y - 3.5), 3.8, stroke);
            let shoulders: Vec<Pos2> = (0..=12).map(|k| {
                let a = std::f32::consts::PI * (1.0 + k as f32 / 12.0);
                pos2(c.x + 7.5 * a.cos(), c.y + 8.5 + 6.5 * a.sin())
            }).collect();
            painter.add(Shape::line(shoulders, stroke));
        }
        NavIcon::Sound => {
            painter.add(Shape::convex_polygon(
                vec![pos2(c.x - 8.0, c.y - 3.0), pos2(c.x - 4.5, c.y - 3.0), pos2(c.x, c.y - 7.0), pos2(c.x, c.y + 7.0), pos2(c.x - 4.5, c.y + 3.0), pos2(c.x - 8.0, c.y + 3.0)],
                color,
                Stroke::NONE,
            ));
            for r in [4.0, 7.5] {
                let arc: Vec<Pos2> = (-3..=3).map(|k| {
                    let a = k as f32 * 0.22;
                    pos2(c.x + 1.0 + r * a.cos(), c.y + r * a.sin())
                }).collect();
                painter.add(Shape::line(arc, stroke));
            }
        }
    }
}

// ---- Emblem --------------------------------------------------------------------------------

/// Paints the emblem into `rect` (square): its picture ([`crate::icon`]) at the size it is drawn
/// on the screen, made once for each size.
pub fn paint_emblem(painter: &Painter, rect: Rect) {
    let px = (rect.width().max(rect.height()) * painter.ctx().pixels_per_point()).round().clamp(16.0, 1024.0) as u32;
    let id = egui::Id::new(("ta_ui::emblem", px));
    let texture = painter.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let image = egui::ColorImage::from_rgba_unmultiplied([px as usize; 2], &crate::icon::emblem_rgba(px));
        let texture = painter.ctx().load_texture(format!("emblem-{px}"), image, egui::TextureOptions::LINEAR);
        painter.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    painter.image(texture.id(), rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many vertices of `shape` are at the top of a lamp alight.
    fn alight(shape: &Shape) -> usize {
        match shape {
            Shape::Vec(shapes) => shapes.iter().map(alight).sum(),
            Shape::Mesh(mesh) => mesh.vertices.iter().filter(|v| v.color == LIVE_BRIGHT).count(),
            _ => 0,
        }
    }

    /// A frame of `add` in a window 900 points wide.
    fn shown(ctx: &egui::Context, events: Vec<egui::Event>, add: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 300.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, add);
        out.textures_delta.clear();
        out
    }

    /// A path stays on one line: whole where there is room, else its middle left out, both its ends kept as long as they fit.
    #[test]
    fn a_path_is_cut_in_its_middle() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let path = std::path::Path::new("C:\\Users\\Someone\\AppData\\Roaming\\TA Reborn\\mods\\escalation");
        shown(&ctx, Vec::new(), |ui| {
            let set = |width: f32| path_galley(ui, path, mono(12.0), TEXT, width);
            let (whole, cut) = set(2000.0);
            assert_eq!((whole.text(), cut), (path.to_str().unwrap(), false));
            for share in [0.95, 0.8, 0.6] {
                let width = whole.size().x * share;
                let (line, cut) = set(width);
                assert!(cut && line.size().x <= width && line.rows.len() == 1, "{share}: {}", line.text());
                assert!(line.text().starts_with("C:\\") && line.text().ends_with("\\escalation") && line.text().matches('…').count() == 1, "{share}: {}", line.text());
            }
            // (Too little for its two ends: letters of each.)
            let (line, cut) = set(70.0);
            assert!(cut && line.size().x <= 70.0 && line.text().starts_with("C:") && line.text().ends_with("on") && line.text().contains('…'), "{}", line.text());
        });
    }

    /// A row of plates that counts has one for each number, all alike, across all the room there is; those up to the one
    /// chosen are alight, and a press on another chooses that.
    #[test]
    fn a_row_that_counts_is_alight_up_to_the_number_chosen() {
        for (most, wide) in [(2, 300.0), (3, 260.0), (9, 260.0), (9, 420.0)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, true);
            let mut value = 1;
            let mut row = Rect::NOTHING;
            let mut frame = |value: &mut usize, events: Vec<egui::Event>| -> usize {
                let out = shown(&ctx, events, |ui| {
                    ui.set_width(wide);
                    row = segmented_count(ui, value, most).rect;
                });
                out.shapes.iter().map(|shape| alight(&shape.shape)).sum()
            };
            frame(&mut value, Vec::new());
            let one = frame(&mut value, Vec::new());
            assert!(one > 0, "{most} in {wide}");
            let at = pos2(8.0 + wide * (most as f32 - 0.5) / most as f32, 20.0);
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(&mut value, vec![egui::Event::PointerMoved(at)]);
            frame(&mut value, vec![button(true)]);
            frame(&mut value, vec![button(false)]);
            assert_eq!(value, most, "{most} in {wide}: the last of them, alike");
            frame(&mut value, vec![egui::Event::PointerGone]);
            let all = frame(&mut value, Vec::new());
            assert_eq!(all, one * most, "{most} in {wide}: as many alight as there will be");
            assert!((row.width() - wide).abs() < 0.5, "{most} in {wide}: {row:?}");
        }
    }

    /// The rail's items light their lamps on the page shown only: the others carry none (a column of dark ones read as
    /// stray marks).
    #[test]
    fn only_the_page_shown_has_its_lamps() {
        for narrow in [false, true] {
            for selected in [false, true] {
                let ctx = egui::Context::default();
                crate::theme::install(&ctx);
                let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() }, |ui| {
                    ui.set_width(200.0);
                    if narrow {
                        nav_icon_item(ui, NavIcon::Play, "PLAY", None, selected, 46.0, None);
                    } else {
                        nav_item(ui, "PLAY", None, selected);
                    }
                });
                out.textures_delta.clear();
                let lamps: usize = out.shapes.iter().map(|c| alight(&c.shape)).sum();
                assert_eq!(lamps > 0, selected, "narrow {narrow}, selected {selected}: {lamps}");
            }
        }
    }

    /// A chord's keys keep to the room they have, closer and smaller where they must (its marks
    /// beside it would go off the panel), and are no smaller than they need to be.
    #[test]
    fn a_long_chord_keeps_to_its_room() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let drawn = |binding: &str, waiting: Option<&str>, most: f32| {
            let mut width = 0.0;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| width = key_binding(ui, binding, waiting, most.min(190.0), most).rect.width());
            out.textures_delta.clear();
            let mut heights: Vec<f32> = Vec::new();
            fn collect(shape: &Shape, out: &mut Vec<f32>) {
                match shape {
                    Shape::Text(text) if text.galley.text() != "+" => out.push(text.galley.size().y),
                    Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|clipped| collect(&clipped.shape, &mut heights));
            (width, heights.into_iter().fold(0.0, f32::max))
        };
        let (width, full) = drawn("F", None, 196.0);
        assert_eq!(width, 190.0);
        for (binding, waiting) in [("Ctrl+Alt+Shift+MouseMiddle", None), ("Ctrl+Alt+Shift+PageDown", None), ("F", Some("Ctrl+Alt+Shift"))] {
            let (width, height) = drawn(binding, waiting, 400.0);
            assert!(width <= 400.0 && height == full, "{binding} as large as any: {width}, {height}");
            let (width, height) = drawn(binding, waiting, 196.0);
            assert!(width <= 196.0 && height > 0.6 * full, "{binding} in a narrow column: {width}, {height} of {full}");
        }
        assert!(drawn("Ctrl+Alt+Shift+MouseMiddle", None, 196.0).1 < full);
    }

    /// The space between spaced letters stays as they shrink, so such a label comes out wider than
    /// its size says: it is shrunk on till it fits whole, as large as it can be, and cut short
    /// only where its least size is too wide.
    #[test]
    fn a_spaced_label_shrinks_till_it_fits_before_it_is_cut() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let label = |size: f32| RichText::new("SCHLACHTEN BEENDET").font(strong(size)).extra_letter_spacing(4.0);
            let wide = |size: f32| galley(ui, label(size)).size().x;
            for size in [12.0_f32, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0] {
                let room = wide(size) + 0.1;
                let fitted = fitted_galley(ui, label, 20.0, room, 0.6);
                assert!(!fitted.elided && fitted.size().x <= room, "whole where it fits at {size}: {:?} of {room}", fitted.size());
                assert!(fitted.size().x >= wide((size - 1.0).max(12.0)), "no smaller than it must be where it fits at {size}: {:?} of {room}", fitted.size());
            }
            let room = wide(12.0) - 5.0;
            let cut = fitted_galley(ui, label, 20.0, room, 0.6);
            assert!(cut.elided && cut.size().x <= room + 0.5 && cut.size().y <= galley(ui, label(12.0)).size().y, "cut short at its least size: {:?} of {room}", cut.size());
        })
        .drop_without_applying_deltas();
    }

    /// A button with only so much room keeps to it, its words smaller and still whole; with room enough it is
    /// as wide as it always was.
    #[test]
    fn a_button_keeps_to_the_room_it_is_given() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let label = "AFFICHER SUR VOTRE PROFIL";
            let button = || ActionButton::secondary(label).height(28.0);
            let whole = button().width_in(ui);
            assert_eq!(button().within(whole + 1.0).width_in(ui), whole);
            let room = whole * 0.85;
            assert!(!button().within(room).label_galley(ui).elided, "whole in {room} of {whole}");
            let wide = ui.add(button().within(room)).rect.width();
            assert!(wide <= room + 0.1 && wide > room * 0.9, "{wide} in {room}");
        })
        .drop_without_applying_deltas();
    }

    /// Words that have to be smaller stay in a button's own letters while there is room for those, and only then are a
    /// label's; and two buttons side by side can be set alike, in the size that has room for both.
    #[test]
    fn buttons_side_by_side_are_set_alike() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let button = |label, width: f32| ActionButton::secondary(label).size(width, 28.0);
            let font = |button: &ActionButton| button.label_galley(ui).job.sections[0].format.font_id.clone();
            let (long, short) = ("CHANGER DE CARTE", "AU HASARD");
            let least = ActionButton::secondary(long).height(28.0).letters(LABEL_BELOW).width_in(ui);
            for (width, own) in [(least + 0.5, true), (least - 3.0, false)] {
                let (one, other) = (button(long, width), button(short, width));
                assert_eq!(font(&one).family, if own { strong(LABEL_BELOW) } else { strong(LABEL_BELOW - 1.0) }.family, "{width}");
                assert!(!one.label_galley(ui).elided && one.letters_in(ui) == font(&one).size);
                assert_eq!(other.letters_in(ui), 14.0, "there is room for the short one");
                let letters = one.letters_in(ui).min(other.letters_in(ui));
                assert_eq!(font(&one.letters(letters)), font(&other.letters(letters)), "{width}");
            }
        })
        .drop_without_applying_deltas();
    }

    /// Each fact of a line keeps its words together; the sentence among them wraps as it will;
    /// a line with no facts is left as it is.
    #[test]
    fn a_line_of_facts_keeps_each_fact_whole() {
        let nb = '\u{a0}';
        let line = keep_facts_whole("Your Commander and a first factory. · 7 steps · about 7 min", "Your Commander and a first factory.");
        assert_eq!(line, format!("Your Commander and a first factory. · 7{nb}steps · about{nb}7{nb}min"));
        assert_eq!(keep_facts_whole("one sentence alone", "one sentence alone"), "one sentence alone");
        assert_eq!(keep_facts_whole("a b · c d", ""), format!("a{nb}b · c{nb}d"));
    }

    /// A wrapped line's last word is never left alone, nor a size broken at its sign; short lines
    /// are left as they are.
    #[test]
    fn a_line_keeps_its_last_word_company() {
        let nb = '\u{a0}';
        assert_eq!(no_widow("5.98 ms a frame at High, 1600 × 900 drawn"), format!("5.98 ms a frame at High, 1600{nb}×{nb}900{nb}drawn"));
        assert_eq!(no_widow("Reads at random in 131 ns"), format!("Reads at random in 131{nb}ns"));
        assert_eq!(no_widow("Copies at 34.7"), "Copies at 34.7");
        assert_eq!(no_widow("毎秒60フレーム"), "毎秒60フレーム");
    }

    /// In a row of choices the lamp of the one chosen is alight and no other; a new choice's comes on as the old one's goes
    /// out, at once with reduced motion.
    #[test]
    fn the_chosen_ones_lamp_is_alight() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let options = [(0, "ONE"), (1, "TWO"), (2, "THREE")];
        // Which of the plates (by the middle of what is alight) have their lamp alight at `time`, the choice being `value`.
        let lit = |time: f64, value: i32| {
            let (mut value, mut row) = (value, Rect::NOTHING);
            let mut out = ctx.run_ui(egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 200.0))), ..Default::default() }, |ui| {
                row = segmented(ui, &mut value, &options).rect;
            });
            out.textures_delta.clear();
            let mut found = Vec::new();
            for clipped in &out.shapes {
                if let Shape::Mesh(mesh) = &clipped.shape {
                    let places: Vec<f32> = mesh.vertices.iter().filter(|v| v.color == LIVE_BRIGHT).map(|v| v.pos.x).collect();
                    if !places.is_empty() {
                        let middle = places.iter().sum::<f32>() / places.len() as f32;
                        found.push(((middle - row.min.x) / row.width() * 3.0) as i32);
                    }
                }
            }
            found
        };
        assert_eq!(lit(0.0, 1), [1]);
        assert_eq!(lit(1.0, 1), [1]);
        assert!(lit(1.01, 2).is_empty(), "one going out, the other coming on");
        assert_eq!(lit(2.0, 2), [2]);
        crate::motion::set_reduced(&ctx, true);
        assert_eq!(lit(2.01, 0), [0], "reduced motion: at once");
    }

    /// A slider is alight as far as its value is along its range, from one end to the other, and the pointer sets it to
    /// where it is pressed.
    #[test]
    fn a_slider_is_alight_as_far_as_its_value() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0));
        let mut value = 0.0f64;
        let show = |value: &mut f64, events: Vec<egui::Event>| {
            let mut rect = Rect::NOTHING;
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                ui.set_width(300.0);
                rect = value_slider(ui, egui::Slider::new(value, 0.0..=10.0), 50.0).rect;
            });
            out.textures_delta.clear();
            let ends: Vec<f32> = out.shapes.iter().flat_map(|clipped| match &clipped.shape {
                Shape::Mesh(mesh) => mesh.vertices.iter().filter(|v| v.color.g() > 200 && v.color.r() < 240).map(|v| v.pos.x).collect(),
                _ => Vec::new(),
            }).collect();
            (rect, ends.iter().copied().fold(f32::NAN, f32::max))
        };
        show(&mut value, vec![]);
        let rail = 300.0 - 50.0 - space::M;
        for (set, share) in [(2.5, 0.25), (5.0, 0.5), (10.0, 1.0)] {
            value = set;
            let (rect, end) = show(&mut value, vec![]);
            let wanted = rect.min.x + RAIL_INSET + (rail - 2.0 * RAIL_INSET) * share;
            assert!((end - wanted).abs() <= 8.0, "{set}: alight to {end}, not {wanted}");
        }
        let (rect, _) = show(&mut value, vec![]);
        let at = pos2(rect.min.x + rail * 0.3, rect.center().y);
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        show(&mut value, vec![egui::Event::PointerMoved(at)]);
        show(&mut value, vec![press(true)]);
        let (_, end) = show(&mut value, vec![press(false)]);
        assert!((value - 3.0).abs() < 0.2, "{value}");
        assert!((end - at.x).abs() <= 8.0, "alight to {end}, pressed at {}", at.x);
    }

    #[test]
    fn fitted_titles_keep_bundled_font_letter_spacing_inside_the_available_width() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.families.insert(egui::FontFamily::Name(DISPLAY_FAMILY.into()), vec!["Ubuntu-Light".into()]);
        ctx.set_fonts(fonts);
        for width in [40.0, 120.0, 300.0, 380.0, 420.0] {
            let output = frame(&ctx, input(None), |ui| {
                ui.set_max_width(width);
                let start = ui.cursor().min.x;
                let response = fitted_title(ui, "TOTAL ANNIHILATION REQUIRED", 38.0, TEXT_BRIGHT);
                assert!(response.rect.right() <= start + width, "{width}: {:?}", response.rect);
                assert!(ui.min_rect().right() <= start + width);
            });
            for clipped in output.shapes {
                if let Shape::Text(text) = clipped.shape {
                    let bounds = text.galley.rect.translate(text.pos.to_vec2());
                    assert!(bounds.right().min(clipped.clip_rect.right()) <= width, "{width}: {bounds:?}");
                }
            }
        }
    }

    // These paint-only tests intentionally discard GPU uploads after inspecting the UI.
    fn frame(ctx: &egui::Context, input: egui::RawInput, draw: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let mut output = ctx.run_ui(input, draw);
        output.textures_delta.clear();
        output
    }

    fn input(key: Option<egui::Key>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            events: key.into_iter().map(|key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn click_modifiers_keep_release_state_when_keys_change_before_redraw() {
        for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
            for (at_click, at_redraw) in [(egui::Modifiers::SHIFT, egui::Modifiers::NONE),
                (egui::Modifiers::NONE, egui::Modifiers::SHIFT)] {
                let ctx = egui::Context::default();
                let mut rect = Rect::NOTHING;
                let _ = frame(&ctx, input(None), |ui| { rect = ui.button("Batch construction").rect; });
                let at = rect.center();
                let mut raw = input(None);
                raw.events = vec![egui::Event::ModifiersChanged(at_click), egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: at_click }];
                let _ = frame(&ctx, raw, |ui| { let _ = ui.button("Batch construction"); });
                let mut raw = input(None);
                raw.events = vec![egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: at_click }, egui::Event::ModifiersChanged(at_redraw)];
                let _ = frame(&ctx, raw, |ui| {
                    let response = ui.button("Batch construction");
                    assert!(response.clicked_by(button));
                    assert_eq!(click_modifiers(&response, button), at_click);
                });
            }
        }
    }

    #[test]
    fn click_modifiers_keep_valid_edge_clicks_outside_the_visual_rectangle() {
        for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
            let ctx = egui::Context::default();
            let mut rect = Rect::NOTHING;
            let _ = frame(&ctx, input(None), |ui| { rect = ui.button("Batch construction").rect; });
            // Egui accepts nearby clicks within its interaction radius, even outside the
            // painted rectangle. Their modifiers must follow the click too.
            let at = rect.right_center() + vec2(2.0, 0.0);
            assert!(!rect.contains(at));
            let mut raw = input(None);
            raw.events = vec![egui::Event::ModifiersChanged(egui::Modifiers::SHIFT), egui::Event::PointerMoved(at),
                egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: egui::Modifiers::SHIFT }];
            let _ = frame(&ctx, raw, |ui| { let _ = ui.button("Batch construction"); });
            let mut raw = input(None);
            raw.events = vec![egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: egui::Modifiers::SHIFT },
                egui::Event::ModifiersChanged(egui::Modifiers::NONE)];
            let _ = frame(&ctx, raw, |ui| {
                let response = ui.button("Batch construction");
                assert!(response.clicked_by(button), "the nearby pointer belongs to this control");
                assert_eq!(click_modifiers(&response, button), egui::Modifiers::SHIFT);
            });
        }
    }

    #[test]
    fn click_modifiers_keep_drag_release_state_outside_the_control() {
        for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
            let ctx = egui::Context::default();
            let mut rect = Rect::NOTHING;
            let _ = frame(&ctx, input(None), |ui| { rect = ui.allocate_response(vec2(100.0, 80.0), Sense::click_and_drag()).rect; });
            let at = rect.center();
            let outside = rect.right_center() + vec2(100.0, 0.0);
            let mut raw = input(None);
            raw.events = vec![egui::Event::ModifiersChanged(egui::Modifiers::SHIFT), egui::Event::PointerMoved(at),
                egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: egui::Modifiers::SHIFT }];
            let _ = frame(&ctx, raw, |ui| { let _ = ui.allocate_response(vec2(100.0, 80.0), Sense::click_and_drag()); });
            let mut raw = input(None);
            raw.events = vec![egui::Event::PointerMoved(outside)];
            let _ = frame(&ctx, raw, |ui| {
                let response = ui.allocate_response(vec2(100.0, 80.0), Sense::click_and_drag());
                assert!(response.dragged_by(button));
            });
            let mut raw = input(None);
            raw.events = vec![egui::Event::PointerButton { pos: outside, button, pressed: false, modifiers: egui::Modifiers::SHIFT },
                egui::Event::ModifiersChanged(egui::Modifiers::NONE)];
            let _ = frame(&ctx, raw, |ui| {
                let response = ui.allocate_response(vec2(100.0, 80.0), Sense::click_and_drag());
                assert!(response.drag_stopped_by(button));
                assert!(!response.rect.contains(response.interact_pointer_pos().unwrap()));
                assert_eq!(click_modifiers(&response, button), egui::Modifiers::SHIFT);
            });
        }
    }

    #[test]
    fn click_modifiers_use_current_state_for_keyboard_activation() {
        let ctx = egui::Context::default();
        let mut id = egui::Id::NULL;
        let mut rect = Rect::NOTHING;
        let _ = frame(&ctx, input(None), |ui| {
            let response = ui.button("Batch construction");
            id = response.id;
            rect = response.rect;
        });
        ctx.memory_mut(|memory| memory.request_focus(id));
        let mut raw = input(Some(egui::Key::Space));
        // A pointer release with no press did not activate this widget, even when it is
        // inside its rectangle. The keyboard activation uses the current modifiers.
        raw.events.insert(0, egui::Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary,
            pressed: false, modifiers: egui::Modifiers::SHIFT });
        raw.events.push(egui::Event::ModifiersChanged(egui::Modifiers::CTRL));
        let _ = frame(&ctx, raw, |ui| {
            let response = ui.button("Batch construction");
            assert!(response.clicked());
            assert!(!response.clicked_by(egui::PointerButton::Primary));
            assert_eq!(click_modifiers(&response, egui::PointerButton::Primary), egui::Modifiers::CTRL);
        });
    }

    #[test]
    fn click_modifiers_ignore_another_controls_release() {
        let ctx = egui::Context::default();
        let mut rect = Rect::NOTHING;
        let _ = frame(&ctx, input(None), |ui| {
            let _ = ui.button("First control");
            rect = ui.button("Second control").rect;
        });
        let at = rect.center();
        let mut raw = input(None);
        raw.events = vec![egui::Event::ModifiersChanged(egui::Modifiers::SHIFT), egui::Event::PointerMoved(at),
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::SHIFT }];
        let _ = frame(&ctx, raw, |ui| { let _ = ui.button("First control"); let _ = ui.button("Second control"); });
        let mut raw = input(None);
        raw.events = vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::SHIFT },
            egui::Event::ModifiersChanged(egui::Modifiers::CTRL)];
        let _ = frame(&ctx, raw, |ui| {
            let first = ui.button("First control");
            let second = ui.button("Second control");
            assert!(!first.clicked());
            assert!(second.clicked());
            assert_eq!(click_modifiers(&first, egui::PointerButton::Primary), egui::Modifiers::CTRL);
            assert_eq!(click_modifiers(&second, egui::PointerButton::Primary), egui::Modifiers::SHIFT);
        });
    }

    #[test]
    fn named_controls_activate_from_keyboard_and_respect_disabled_state() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut on = false;
        let mut id = egui::Id::NULL;
        let mut changed = false;
        let _ = frame(&ctx, input(None), |ui| { id = toggle_named(ui, &mut on, "Music").id; });
        ctx.memory_mut(|m| m.request_focus(id));
        let output = frame(&ctx, input(Some(egui::Key::Space)), |ui| { changed = toggle_named(ui, &mut on, "Music").changed(); });
        assert!(on && changed);
        assert!(output.platform_output.events.iter().any(|event| {
            let info = event.widget_info();
            info.typ == WidgetType::Checkbox && info.label.as_deref() == Some("Music") && info.selected == Some(true)
        }));
        let _ = frame(&ctx, input(Some(egui::Key::Enter)), |ui| { changed = toggle_named(ui, &mut on, "Music").changed(); });
        assert!(!on && changed, "Enter activates the focused switch too");
        let _ = frame(&ctx, input(None), |ui| { ui.disable(); id = toggle_named(ui, &mut on, "Music").id; });
        ctx.memory_mut(|m| m.request_focus(id));
        let _ = frame(&ctx, input(Some(egui::Key::Space)), |ui| { ui.disable(); changed = toggle_named(ui, &mut on, "Music").changed(); });
        assert!(!on && !changed, "disabled controls remain inert when keyboard activation is attempted");
    }

    #[test]
    fn keyboard_focus_reveals_a_control_below_the_scroll_view() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut ids = Vec::new();
        let mut offset = 0.0;
        let mut focused_rect = Rect::NOTHING;
        let mut clip = Rect::NOTHING;
        let mut draw = |ui: &mut Ui| {
            ids.clear();
            let out = crate::scroll::show(ui, egui::ScrollArea::vertical().max_height(85.0).auto_shrink([false, false]), crate::scroll::Behind::Plate, |ui| {
                for n in 0..20 {
                    let response = ui.add(ActionButton::secondary("Button"));
                    ids.push(response.id);
                    if n == 12 { focused_rect = response.rect; clip = ui.clip_rect(); }
                }
            });
            offset = out.state.offset.y;
            if let Some(blank) = ctx.read_response(out.id.with(("ta_ui::scroll::blank", 0usize))) {
                assert!(!blank.sense.is_focusable(), "clipped-row blockers must not be invisible Tab stops");
            }
        };
        let _ = frame(&ctx, input(None), &mut draw);
        // Tab through the actual focus order, including controls initially below the fold.
        for _ in 0..13 {
            let _ = frame(&ctx, input(Some(egui::Key::Tab)), &mut draw);
        }
        for _ in 0..2 {
            let _ = frame(&ctx, input(None), &mut draw);
        }
        drop(draw);
        assert_eq!(ctx.memory(|m| m.focused()), Some(ids[12]));
        assert!(offset > 300.0, "focused button was revealed: {offset}");
        assert!(clip.contains_rect(focused_rect), "focused control must be fully visible: {focused_rect:?} in {clip:?}");
    }

    /// A tag wider than the row that wraps it wraps its words within the row, taller; a short
    /// one, or one in a row that does not wrap, keeps to a line.
    #[test]
    fn a_tag_wider_than_its_wrapping_row_wraps_within_it() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let long = "VERSION: 1.0.0-RELEASE-CANDIDATE.12+BUILD.20261115.WINDOWS-X86_64-NIGHTLY";
        let mut rects = Vec::new();
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(240.0, 400.0))), ..Default::default() }, |ui| {
            ui.horizontal_wrapped(|ui| {
                rects.push(tag(ui, "FOLDER", Color32::WHITE).rect);
                rects.push(tag(ui, long, Color32::WHITE).rect);
            });
            ui.horizontal(|ui| rects.push(tag(ui, long, Color32::WHITE).rect));
        }).drop_without_applying_deltas();
        let (short, wrapped, unwrapped) = (rects[0], rects[1], rects[2]);
        assert_eq!(short.height(), 18.0, "a short tag keeps to a line");
        assert!(wrapped.width() <= 240.0 + 0.5 && wrapped.height() > 30.0, "wrapped within the row: {wrapped:?}");
        assert!(unwrapped.width() > 240.0 && unwrapped.height() == 18.0, "a row that does not wrap is left as it was: {unwrapped:?}");
    }

    /// What a screen reader is told of the painted words: a pill's, a tag's, a fitted title's
    /// (whole, though cut short on the screen), a card's title and a status mark's state; a mark
    /// whose row says it all (`status_mark_named` without a name) says nothing of its own.
    #[test]
    fn painted_words_are_read_by_screen_readers() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let mut output = ctx.run_ui(input(None), |ui| {
            ui.set_max_width(160.0);
            pill(ui, "ORIGINAL GAME NOT FOUND", RED);
            tag(ui, "EARLIER VERSION", WARN);
            fitted_title(ui, "TOTAL ANNIHILATION REQUIRED", 38.0, TEXT_BRIGHT);
            card_title(ui, "DETECTED CONTENT");
            status_mark(ui, Mark::Error);
            status_mark_named(ui, Mark::Ok, None);
        });
        output.textures_delta.clear();
        let nodes = output.platform_output.accesskit_update.expect("an accessibility tree").nodes;
        let labels: Vec<&str> = nodes.iter().filter(|(_, node)| node.role() == egui::accesskit::Role::Label).filter_map(|(_, node)| node.value()).collect();
        for words in ["ORIGINAL GAME NOT FOUND", "EARLIER VERSION", "TOTAL ANNIHILATION REQUIRED", "DETECTED CONTENT", "Error"] {
            assert!(labels.contains(&words), "{words:?} in {labels:?}");
        }
        assert!(!labels.contains(&"OK"), "the unnamed mark: {labels:?}");
    }

    /// Words set wide come closer together where there is no room for them, then they are smaller, then cut.
    #[test]
    fn letters_set_wide_come_closer_before_they_shrink() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = frame(&ctx, input(None), |ui| {
            let words = |width: f32| fitted_letters(ui, |size| RichText::new("ALL SYSTEMS GO").font(strong(size)), 12.5, 2.2, width, 0.86);
            let size = |words: &Galley| words.job.sections[0].format.font_id.size;
            let whole = words(1000.0);
            let wide = whole.size().x;
            let closer = words(wide - 4.0);
            assert!(closer.size().x <= wide - 4.0 && size(&closer) == size(&whole) && !closer.elided);
            let smaller = words(wide * 0.8);
            assert!(smaller.size().x <= wide * 0.8 && size(&smaller) < size(&whole) && !smaller.elided);
            let cut = words(wide * 0.4);
            assert!(cut.size().x <= wide * 0.4 && cut.elided);
        });
    }

    /// The words painted in a frame. (An empty field's own line has none.)
    fn painted(output: &egui::FullOutput) -> Vec<String> {
        fn each(shape: &Shape, found: &mut Vec<String>) {
            match shape {
                Shape::Text(text) if !text.galley.text().is_empty() => found.push(text.galley.text().to_owned()),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| each(shape, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        output.shapes.iter().for_each(|clipped| each(&clipped.shape, &mut found));
        found
    }

    /// Two rows with the same choices, too narrow for their segments, are two lists: each opens by itself and sets
    /// its own row's value. (The settings' SHADOWS and EFFECTS were one, in the languages with long words for them.)
    #[test]
    fn two_rows_of_the_same_choices_are_two_lists() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let options = [(0, "THE FIRST OF THEM"), (1, "THE SECOND OF THEM"), (2, "THE LAST OF THEM")];
        let mut values = [0, 1];
        let mut time = 1.0;
        let mut show = |values: &mut [i32; 2], events: Vec<egui::Event>| {
            time += 0.2;
            let mut lists = Vec::new();
            let output = frame(&ctx, egui::RawInput { time: Some(time), events, ..input(None) }, |ui| {
                ui.set_max_width(150.0);
                lists = values.iter_mut().zip(["SHADOWS", "EFFECTS"]).map(|(value, words)| {
                    let label = ui.label(words).id;
                    let mut list = None;
                    in_row(ui, label, words, |ui| list = Some(segmented(ui, value, &options)));
                    list.unwrap()
                }).collect();
            });
            (lists, painted(&output))
        };
        let click = |at: Pos2| [true, false].map(|pressed| vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
        show(&mut values, Vec::new());
        let (lists, words) = show(&mut values, Vec::new());
        assert_ne!(lists[0].id, lists[1].id);
        assert!(!words.iter().any(|words| words.contains("widget ID")), "egui marks two controls under one id: {words:?}");
        let count = |words: &[String], what: &str| words.iter().filter(|word| *word == what).count();
        assert_eq!((count(&words, "THE FIRST OF THEM"), count(&words, "THE LAST OF THEM")), (1, 0), "both closed: {words:?}");
        for events in click(lists[1].rect.center()) { show(&mut values, events); }
        let (_, words) = show(&mut values, Vec::new());
        assert_eq!((count(&words, "THE FIRST OF THEM"), count(&words, "THE LAST OF THEM")), (2, 1), "the second alone open: {words:?}");
        assert_eq!(values, [0, 1]);
    }

    /// A search box's hint is whole or it is SEARCH, never cut; a screen reader hears the whole of it.
    #[test]
    fn a_hint_there_is_no_room_for_is_not_cut() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let hint = "Search the maps and the planets they are on";
        for (width, shown) in [(400.0, hint), (150.0, "Search")] {
            let mut text = String::new();
            let output = frame(&ctx, input(None), |ui| { search_field(ui, &mut text, hint, width, None); });
            assert_eq!(painted(&output), [shown], "{width} wide");
            let nodes = output.platform_output.accesskit_update.expect("an accessibility tree").nodes;
            assert!(nodes.iter().any(|(_, node)| node.label() == Some(hint)), "{width} wide");
        }
    }

    #[test]
    fn icon_buttons_report_a_name_and_parent_disabled_state() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut id = egui::Id::NULL;
        let _ = frame(&ctx, input(None), |ui| { id = icon_button(ui, Glyph::Close, true).id; });
        ctx.memory_mut(|m| m.request_focus(id));
        let output = frame(&ctx, input(Some(egui::Key::Enter)), |ui| { assert!(icon_button(ui, Glyph::Close, true).clicked()); });
        assert!(output.platform_output.events.iter().any(|event| event.widget_info().label.as_deref() == Some("Close")));
        let _ = frame(&ctx, input(None), |ui| {
            ui.disable();
            let response = icon_button(ui, Glyph::Close, true);
            assert!(!response.enabled());
            assert!(!response.sense.is_focusable());
        });
    }
}
