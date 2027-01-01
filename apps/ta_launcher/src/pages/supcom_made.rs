//! What the Supreme Commander import makes, seen while it makes it. A thing's picture is raised from the
//! ground up as TA raises what it builds: dark until the nanolathe comes to it, the green lattice and the
//! beam where the work is, in its colours behind it. The wizard's parts are such pictures on every step
//! (`pages/supcom_wizard.rs`), side by side: what there is to make, what is chosen, what is under way, what
//! was made. On the maps' tab (`pages/supcom.rs`) the map in hand stands large while they are made, with
//! what is known of it, and under it every map of the import, each in colour once it is there.

use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{Color32, CornerRadius, Id, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::motion;
use ta_ui::tooltip::TooltipExt as _;

use super::supcom_stage::{shade_under, size_beside, stand, turned_in, wave};
use crate::app::LauncherApp;
use crate::supcom::{self, Entry, Phase, Tab};
use crate::supcom_reel::{FORCES, Reel, Standing, force};
use crate::theme::*;
use crate::widgets::{self, Glyph};

/// The nanolathe's green, as the construction rails have it (`ta_ui::progress`).
pub(super) const NANO: Color32 = Color32::from_rgb(132, 226, 104);
/// What a picture's colours are multiplied by where nothing is made yet: its shapes are there to see, unlit.
const UNMADE: Color32 = Color32::from_rgb(50, 56, 50);
/// Between two tiles, and between a tile's picture, its name and its words.
const GAP: f32 = 12.0;
pub(super) const LINE_GAP: f32 = 6.0;
/// A part's name and its words under its picture; a faction's name, alone under its own.
const NAME: f32 = 13.0;
const SIDE_NAME: f32 = 17.0;
const WORDS: f32 = 12.0;

/// How much of a picture is made: the share of its height, and whether the work goes on there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Raised {
    pub(super) share: f32,
    pub(super) working: bool,
}

impl Raised {
    pub(super) const WHOLE: Raised = Raised { share: 1.0, working: false };
    pub(super) const DARK: Raised = Raised { share: 0.0, working: false };

    /// The work goes on, `share` of the way up.
    pub(super) fn to(share: f32) -> Raised {
        Raised { share: if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 }, working: true }
    }
}

/// Draws a picture in `rect` as far as it is `raised`. `paint` draws all of it, with the painter it is given
/// (cut to what of it is to be seen) and in the light it is given (its colours multiplied by that).
pub(super) fn raise(ui: &Ui, rect: Rect, raised: Raised, mut paint: impl FnMut(&Painter, Color32)) {
    let painter = ui.painter_at(rect);
    let work = rect.bottom() - rect.height() * raised.share;
    let mut between = |top: f32, bottom: f32, light: Color32| {
        if bottom > top {
            paint(&painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_x_y_ranges(rect.x_range(), top..=bottom))), light);
        }
    };
    if !raised.working {
        between(rect.top(), work, UNMADE);
        between(work, rect.bottom(), Color32::WHITE);
        return;
    }
    // Over the work the picture is the nanolathe's hologram still, fainter the higher it is.
    let reach = (rect.height() * 0.24).clamp(8.0, 64.0);
    const STEPS: usize = 4;
    let step = |k: usize| (work - reach * k as f32 / STEPS as f32).max(rect.top());
    between(rect.top(), step(STEPS), UNMADE);
    for k in 0..STEPS {
        let near = 1.0 - (k as f32 + 0.5) / STEPS as f32;
        between(step(k + 1), step(k), UNMADE.lerp_to_gamma(Color32::from_rgb(96, 168, 84), near));
    }
    between(work, rect.bottom(), Color32::WHITE);
    let ctx = ui.ctx();
    let moving = !motion::still(ctx);
    let time = if moving { ui.input(|input| input.time).rem_euclid(3_600.0) as f32 } else { 0.0 };
    let above = painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_x_y_ranges(rect.x_range(), rect.top()..=work)));
    lattice(&above, rect, work, reach);
    // Its face: a soft light on both sides of it, and the bright edge.
    let glow = (reach * 0.5).min(18.0);
    for (from, to, strength) in [(work - glow, work, 0.34), (work + glow * 0.8, work, 0.26)] {
        widgets::gradient_v(&painter, Rect::from_x_y_ranges(rect.x_range(), from.min(to)..=from.max(to)),
            NANO.gamma_multiply(if from < to { 0.0 } else { strength }), NANO.gamma_multiply(if from < to { strength } else { 0.0 }));
    }
    painter.hline(rect.x_range(), work, Stroke::new(1.6, NANO));
    if moving {
        beam(&painter, rect, work, time);
        motion::next_frame(ctx, Duration::from_millis(33));
    }
}

/// The lattice TA draws what it builds in, before it is there: over the whole of what is still to be made of
/// `rect` very faint, and plain just over the `work`.
fn lattice(p: &Painter, rect: Rect, work: f32, reach: f32) {
    let pitch = (rect.height() * 0.075).clamp(5.0, 15.0);
    let slanted = |top: f32, bottom: f32, alpha: f32| {
        if bottom - top < 0.5 {
            return;
        }
        let (p, stroke, height) = (p.with_clip_rect(p.clip_rect().intersect(Rect::from_x_y_ranges(rect.x_range(), top..=bottom))), Stroke::new(1.0, NANO.gamma_multiply(alpha)), bottom - top);
        // (Both ways, on a grid fixed to the picture's foot: it stays where it is as the work goes up.)
        let down = rect.bottom() - bottom;
        let first = (-(height + down) / pitch).floor() as i32 - 1;
        let last = ((rect.width() + height + down) / pitch).ceil() as i32 + 1;
        for k in first..=last {
            let foot = rect.left() + k as f32 * pitch;
            for side in [1.0, -1.0] {
                let at = |y: f32| foot + side * (rect.bottom() - y);
                let (a, b) = (at(bottom), at(top));
                if a.max(b) >= rect.left() && a.min(b) <= rect.right() {
                    p.line_segment([pos2(a, bottom), pos2(b, top)], stroke);
                }
            }
        }
    };
    let near = (work - reach).max(rect.top());
    slanted(rect.top(), near, 0.055);
    let half = (work - reach * 0.45).max(rect.top());
    slanted(near, half, 0.16);
    slanted(half, work, 0.34);
}

/// The beam on the `work`, out of a corner above the picture, what it carries running down it, and the sparks
/// it throws up where it lands.
fn beam(p: &Painter, rect: Rect, work: f32, time: f32) {
    let sway = 0.5 + 0.5 * (time * 0.8).sin();
    let source = pos2(rect.left() + rect.width() * (0.72 + 0.2 * sway), rect.top() - rect.height() * 0.08 - 6.0);
    p.add(Shape::convex_polygon(vec![source, pos2(rect.right(), work), pos2(rect.left(), work)], NANO.gamma_multiply(0.055), Stroke::NONE));
    let small = (rect.height() / 160.0).clamp(0.55, 1.0);
    let motes = (rect.width() / 9.0).clamp(6.0, 26.0) as u32;
    for i in 0..motes {
        let phase = (time / (0.7 + 0.35 * chance(i * 5 + 1)) + chance(i * 7 + 3)).fract();
        let lands = pos2(rect.left() + rect.width() * (0.03 + 0.94 * chance(i * 11 + 2)), work);
        p.circle_filled(source + (lands - source) * phase, 1.35 * small, NANO.gamma_multiply(0.15 + 0.8 * phase));
    }
    for i in 0..(motes / 2) {
        let life = 0.45 + 0.4 * chance(i * 13 + 5);
        let phase = (time / life + chance(i * 3 + 8)).fract();
        let from = pos2(rect.left() + rect.width() * chance(i * 17 + (time / life + chance(i * 3 + 8)) as u32 * 31), work);
        let drift = (chance(i * 19 + 4) - 0.5) * 26.0 * small;
        let at = from + vec2(drift * phase, (-30.0 * phase + 34.0 * phase * phase) * small * (0.6 + 0.7 * chance(i * 23 + 6)));
        let cool = 1.0 - phase;
        p.line_segment([at, at + vec2(-drift * 0.05, 1.8 * small)], Stroke::new(1.3 * small, WARN.lerp_to_gamma(Color32::from_rgb(255, 226, 160), cool).gamma_multiply(cool.sqrt())));
    }
}

/// A fixed fraction from `i`: a particle's place, the same on every frame.
pub(super) fn chance(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65_535.0
}

/// What became of a thing, in a picture's upper corner: a glyph on dark glass, come up as it is told
/// (`id` keeps it), and with a tick the picture lights up in the nanolathe's green for a moment.
pub(super) fn told(ui: &Ui, id: Id, rect: Rect, mark: Option<(Glyph, Color32)>) {
    let grown = ui.ctx().animate_bool_with_time(id.with("told"), mark.is_some(), if motion::still(ui.ctx()) { 0.0 } else { 0.35 });
    let Some((glyph, colour)) = mark else { return };
    let painter = ui.painter_at(rect);
    if grown < 1.0 && glyph == Glyph::Tick && !motion::reduced_flashes(ui.ctx()) {
        painter.rect_filled(rect, 0.0, NANO.gamma_multiply(0.3 * (1.0 - grown)));
    }
    let radius = (rect.width().min(rect.height()) * 0.11).clamp(6.0, 13.0);
    let centre = pos2(rect.right() - radius - radius * 0.6, rect.top() + radius + radius * 0.6);
    let light = motion::smooth(grown);
    painter.rect_filled(Rect::from_center_size(centre, vec2(2.0 * radius, 2.0 * radius)).round_ui(), 0.0, Color32::from_black_alpha((205.0 * light) as u8));
    widgets::paint_glyph(&painter, glyph, centre, radius / 11.0, colour.gamma_multiply(light));
}

/// A part of the import as its tile shows it: its picture, as far as it is made, what became of it, and what is
/// said of it under its name.
pub(super) struct Tile {
    pub(super) tab: Tab,
    /// One faction alone, by its side's name: its commander is the picture (the factions' tab).
    pub(super) side: Option<&'static str>,
    pub(super) raised: Raised,
    pub(super) mark: Option<(Glyph, Color32)>,
    /// Whether it was imported before, in the picture's upper corner.
    pub(super) state: Option<(&'static str, Color32)>,
    /// Most telling first, in the same order on every tile: where there is no height for all of them, only the
    /// first are said, and the rest left to the pointer's tip.
    pub(super) words: Vec<(String, Color32)>,
    /// Its words change as the work goes on: these many lines are kept for them, whatever they say, so that
    /// the picture stays as tall as it is.
    pub(super) lines: Option<usize>,
    /// What more there is to say than its words do: under the pointer, and to a screen reader in their place.
    pub(super) more: String,
    /// Where it is chosen by its tile: its box.
    pub(super) pick: Option<TileBox>,
}

impl Tile {
    /// The part `tab`'s, dark and with nothing said of it yet.
    pub(super) fn of(tab: Tab) -> Tile {
        Tile { tab, side: None, raised: Raised::DARK, mark: None, state: None, words: Vec::new(), lines: None, more: String::new(), pick: None }
    }

    fn name(&self) -> &'static str { self.side.unwrap_or_else(|| t(self.tab.label())) }
}

/// A tile's box, on the step that chooses.
pub(super) struct TileBox {
    pub(super) ticked: bool,
    /// Why it cannot be ticked.
    pub(super) held: Option<String>,
    /// All the tile says, as the box's name for a screen reader.
    pub(super) spoken: String,
}

/// How large the pictures of `count` tiles are in `width` × `room`, `under` being what the tallest has under its
/// picture: none where they would be lower than `least` of their width (or slivers).
fn picture_size(count: usize, width: f32, room: f32, under: f32, least: f32) -> Option<egui::Vec2> {
    let count = count.max(1) as f32;
    let across = ((width - GAP * (count - 1.0)) / count).floor().max(1.0);
    let tall = (room - under).min(across * 4.0 / 3.0).floor();
    // (A picture to itself is not drawn out into a strip.)
    let across = across.min((tall * 1.9).floor());
    (tall >= (across * least).min(170.0) && tall >= LEAST_PICTURE).then_some(vec2(across, tall))
}

const LEAST_PICTURE: f32 = 56.0;

/// How much of the tiles' words is said: so many of them at most, and each in so many lines.
#[derive(Clone, Copy, Debug)]
pub(super) struct Said {
    pub(super) words: usize,
    pub(super) lines: usize,
}

impl Said {
    pub(super) const ALL: Said = Said { words: usize::MAX, lines: usize::MAX };
}

/// The ways to say a tile's words, the fullest first, each with how low its picture may be for it (of its width):
/// the first there is room for is taken, so that words give way before pictures do.
const WAYS: [(Said, f32); 6] = [
    (Said::ALL, 0.9),
    (Said { words: 2, lines: usize::MAX }, 0.8),
    (Said { words: 1, lines: usize::MAX }, 0.62),
    (Said { words: 1, lines: 3 }, 0.62),
    (Said { words: 1, lines: 2 }, 0.55),
    (Said { words: 1, lines: 1 }, 0.5),
];
/// The same for parts with nothing to choose, where the words tell what became of them: the pictures give way first.
const TOLD: [(Said, f32); 4] = [
    (Said::ALL, 0.5),
    (Said { words: 1, lines: usize::MAX }, 0.5),
    (Said { words: 1, lines: 2 }, 0.5),
    (Said { words: 1, lines: 1 }, 0.5),
];

impl LauncherApp {
    /// The parts of `tiles` side by side in `room`, each a picture over its name and words: with a box in the
    /// picture's corner where parts are chosen, the whole tile a switch for it. What was ticked or unticked; `Err` with nothing
    /// drawn where there is no room for the pictures (they stand in rows then).
    pub(super) fn part_tiles(&mut self, ui: &mut Ui, room: f32, tiles: &[Tile]) -> Result<Option<Tab>, ()> {
        let width = ui.available_width();
        let count = tiles.len().max(1) as f32;
        let across = ((width - GAP * (count - 1.0)) / count).floor().max(1.0);
        // (Measured across the widest they may be, and again as wide as they come out.)
        let measure = |ui: &Ui, across: f32, said: Said| tiles.iter().map(|tile| tile_words(ui, tile, across, said).0).fold(0.0, f32::max);
        let ways: &[(Said, f32)] = if tiles.iter().any(|tile| tile.pick.is_some()) { &WAYS } else { &TOLD };
        let (size, said) = ways.iter().find_map(|&(said, least)| {
            let first = picture_size(tiles.len(), width, room, measure(ui, across, said), least)?;
            let size = picture_size(tiles.len(), width, room, measure(ui, first.x, said), least)?;
            Some((size, said))
        }).ok_or(())?;
        let under = measure(ui, size.x, said);
        // (From one step to the next the pictures grow or give way to their words; they do not jump.)
        let tall = motion::glide(ui.ctx(), Id::new("supcom_tiles"), size.y, 0.25).round();
        let origin = ui.cursor().min;
        let mut toggled = None;
        for (at, tile) in tiles.iter().enumerate() {
            let left = (origin.x + at as f32 * (size.x + GAP)).round();
            let whole = Rect::from_min_size(pos2(left, origin.y), vec2(size.x, tall + under));
            let picture = Rect::from_min_size(whole.min, vec2(whole.width(), tall));
            let words = Rect::from_min_max(pos2(whole.left(), picture.bottom() + LINE_GAP), whole.max);
            if self.part_tile(ui, tile, whole, picture, words, said).0 {
                toggled = Some(tile.tab);
            }
        }
        ui.allocate_rect(Rect::from_min_size(origin, vec2(width, tall + under)), Sense::hover());
        Ok(toggled)
    }

    /// A tile in `whole`: its `picture`, its name and its words, as they are `said`, from the top of `words` down. Whether
    /// its box was ticked or unticked, and whether it is looked at: under the pointer, or its box in hand of the keys.
    pub(super) fn part_tile(&mut self, ui: &mut Ui, tile: &Tile, whole: Rect, picture: Rect, words: Rect, said: Said) -> (bool, bool) {
        let id = Id::new(("supcom_part_tile", tile.tab.label(), tile.side));
        // The whole tile is a switch for its box (the box takes the keys, and is what is spoken of; the tile comes into
        // sight whole as it does).
        let mut hot = false;
        let mut pressed = false;
        if let Some(pick) = &tile.pick {
            ta_ui::scroll::keep_together(ui, whole);
            let response = ui.interact(whole, id, Sense::CLICK);
            hot = response.hovered() && pick.held.is_none();
            pressed = response.clicked() && pick.held.is_none();
            if pressed {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            }
            let tip = pick.held.as_deref().unwrap_or(&tile.more);
            if !tip.is_empty() {
                response.hover_tip(tip);
            }
            if hot {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        } else if !tile.more.is_empty() {
            ui.interact(whole, id, Sense::hover()).hover_tip(tile.more.as_str());
        }
        let art = match tile.side {
            Some(side) => self.side_art(ui.ctx(), side, picture.height()),
            None => self.part_art(ui.ctx(), tile.tab),
        };
        // (Found, ticked, made: it comes into its colours from the ground up, and goes out of them the same
        // way. The work under way has its own pace.)
        let lit = |on: bool, seconds: f32| ui.ctx().animate_bool_with_time(id.with("lit"), on, if motion::still(ui.ctx()) { 0.0 } else { seconds });
        let raised = if tile.raised.working {
            lit(true, 0.0);
            tile.raised
        } else {
            Raised { share: motion::smooth(lit(tile.raised.share > 0.5, 0.35)), working: false }
        };
        ui.painter().rect_filled(picture, CornerRadius::ZERO, Color32::from_black_alpha(150));
        raise(ui, picture, raised, |painter, light| art.paint(painter, picture, light));
        if hot {
            ui.painter().rect_filled(picture, CornerRadius::ZERO, Color32::from_white_alpha(12));
        }
        let ticked = tile.pick.as_ref().is_some_and(|pick| pick.ticked);
        let rim = if raised.working { NANO.gamma_multiply(0.8) } else if ticked { LIVE.gamma_multiply(0.85) } else if hot { TEXT.gamma_multiply(0.7) } else { STEEL.gamma_multiply(0.5) };
        ui.painter().rect_stroke(picture, CornerRadius::ZERO, Stroke::new(if ticked || raised.working { 1.5 } else { 1.0 }, rim), StrokeKind::Inside);
        told(ui, id, picture, tile.mark);
        if let Some((state, colour)) = tile.state {
            state_mark(ui, picture, state, colour);
        }
        // Its name and words.
        let (left, mut y) = (words.left(), words.top());
        let (_, name, words) = tile_words(ui, tile, words.width(), said);
        let ink = if tile.pick.is_some() && !ticked && !hot { STEEL } else { TEXT_BRIGHT };
        let mut say = |ui: &mut Ui, galley: std::sync::Arc<egui::Galley>, colour: Color32, more: &str| {
            let at = Rect::from_min_size(pos2(left, y), galley.size());
            y += galley.size().y;
            // (Chosen by it, the tile's box says it all. Cut short, the whole of it is under the pointer.)
            if tile.pick.is_none() {
                let words = if more.is_empty() { galley.text().to_owned() } else { more.to_owned() };
                let response = ui.interact(at, id.with(("said", at.top() as i32)), Sense::hover());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words));
                if galley.elided || !more.is_empty() {
                    response.hover_tip(words);
                }
            }
            ui.painter().galley_with_override_text_color(at.min, galley, colour);
        };
        say(ui, name, ink, "");
        for (words, colour) in words {
            say(ui, words, colour, &tile.more);
        }
        let over = ui.rect_contains_pointer(whole);
        let Some(pick) = &tile.pick else { return (false, over) };
        // The box in the picture's corner, on a plate that keeps it plain over any picture.
        let at = Rect::from_min_size(picture.min + vec2(9.0, 9.0), vec2(20.0, 20.0));
        ui.painter().rect_filled(at.expand(4.0), CornerRadius::ZERO, Color32::from_black_alpha(150));
        let mut child = ui.new_child(egui::UiBuilder::new().id(id.with("box")).max_rect(at));
        let mut on = pick.ticked;
        let boxed = child.add_enabled_ui(pick.held.is_none(), |ui| widgets::check_box_named(ui, &mut on, &pick.spoken)).inner;
        let (changed, focused) = (boxed.changed(), boxed.has_focus());
        if let Some(why) = &pick.held {
            boxed.disabled_tip(why.as_str());
        }
        (changed || pressed, over || focused)
    }
}

/// Whether a thing was imported before, in its `picture`'s upper right corner, on a plate that keeps it plain over any.
pub(super) fn state_mark(ui: &Ui, picture: Rect, state: &'static str, colour: Color32) {
    let words = widgets::fitted_galley(ui, |size| RichText::new(state).font(strong(size)).color(colour), 9.5, (picture.width() - 52.0).max(1.0), 0.75);
    let at = pos2(picture.right() - words.size().x - 9.0, picture.top() + 8.0);
    let painter = ui.painter_at(picture);
    painter.rect_filled(Rect::from_min_size(at, words.size()).expand2(vec2(5.0, 3.0)), CornerRadius::ZERO, Color32::from_black_alpha(190));
    painter.galley(at, words, colour);
}

/// What stands under a tile's picture (or beside it), `across` wide, its words as they are `said`: how tall it is, its
/// name, and its words with their colours.
pub(super) fn tile_words(ui: &Ui, tile: &Tile, across: f32, said: Said) -> (f32, std::sync::Arc<egui::Galley>, Vec<(std::sync::Arc<egui::Galley>, Color32)>) {
    let name = |size: f32| RichText::new(tile.name()).font(strong(size)).color(Color32::PLACEHOLDER);
    let name = widgets::fitted_galley(ui, name, if tile.side.is_some() { SIDE_NAME } else { NAME }, across, 0.7);
    let lines = tile.lines.map_or(said.lines, |lines| lines.min(said.lines));
    let words: Vec<_> = tile.words.iter().take(said.words).filter(|(words, _)| !words.is_empty()).map(|(words, colour)| {
        let words = brackets_whole(words);
        if lines < usize::MAX {
            let mut job = egui::text::LayoutJob::single_section(words.clone(), egui::TextFormat::simple(body(WORDS), Color32::PLACEHOLDER));
            job.wrap = egui::text::TextWrapping { max_width: across, max_rows: lines, ..Default::default() };
            return (ui.fonts_mut(|fonts| fonts.layout_job(job)), *colour);
        }
        let text = RichText::new(words).font(body(WORDS)).color(Color32::PLACEHOLDER);
        let across = widgets::pretty_width(ui, &text, across);
        (widgets::wrapped_galley(ui, text, across), *colour)
    }).collect();
    let height = words.iter().map(|(words, _)| words.size().y).sum::<f32>();
    let kept = tile.lines.map_or(0.0, |_| lines as f32 * widgets::galley(ui, RichText::new("0").font(body(WORDS))).size().y);
    (LINE_GAP + name.size().y + height.max(kept), name, words)
}

/// `words` with what stands in brackets kept on one line ("(2 of 3)": not "(2 of" over "3)").
fn brackets_whole(words: &str) -> String {
    let mut inside = false;
    words.chars().map(|c| {
        inside = match c { '(' => true, ')' => false, _ => inside };
        if inside && c == ' ' { '\u{a0}' } else { c }
    }).collect()
}

/// What a part's picture is drawn from.
pub(super) enum Art {
    /// One picture, cut to the tile's shape.
    Picture(Option<egui::TextureHandle>),
    /// Four maps of the many, a quarter each.
    Maps(Vec<egui::TextureHandle>),
    /// The factions' commanders, a quarter each on their faction's colour.
    Factions(Vec<(Color32, Face)>),
    /// One faction's commander before its gate, where the copy has that (else on its faction's colour).
    Commander { gate: Option<egui::TextureHandle>, colour: Color32, face: Face },
    /// A sound's trace: its loudness over its length, where that is known.
    Sound(Option<Vec<u16>>),
}

/// A commander as it is shown.
pub(super) enum Face {
    /// Itself, from the game's own model.
    Standing(Standing),
    /// The picture the game builds it by.
    Icon(Option<egui::TextureHandle>),
}

impl Art {
    pub(super) fn paint(&self, painter: &Painter, rect: Rect, light: Color32) {
        match self {
            Art::Picture(Some(texture)) => {
                painter.image(texture.id(), rect, cover(texture, rect), light);
            }
            Art::Picture(None) => {}
            Art::Maps(maps) => {
                for (cell, texture) in quarters(rect).zip(maps) {
                    painter.image(texture.id(), cell, cover(texture, cell), light);
                }
            }
            Art::Sound(levels) => sound(painter, rect, levels.as_deref(), light),
            Art::Commander { gate, colour, face } => {
                match gate {
                    Some(gate) => {
                        painter.image(gate.id(), rect, cover(gate, rect), Color32::from_gray(222) * light);
                    }
                    None => {
                        widgets::gradient_v(painter, rect, colour.gamma_multiply(0.6) * light, colour.gamma_multiply(0.1) * light);
                        widgets::soft_glow(painter, rect.center(), rect.width() * 0.2, rect.width() * 0.7, colour.gamma_multiply(0.45) * light);
                    }
                }
                widgets::gradient_v(painter, Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(200));
                match face {
                    Face::Standing(standing) => {
                        let foot = pos2(rect.center().x, rect.bottom() - rect.height() * 0.09);
                        let high = (rect.height() * 0.78).min(rect.width() * 0.86) * size_beside(standing);
                        shade_under(painter, foot, high * 0.42);
                        stand(painter, standing, foot, high, light);
                    }
                    Face::Icon(Some(texture)) => {
                        let side = rect.width().min(rect.height()) * 0.6;
                        painter.image(texture.id(), Rect::from_center_size(rect.center(), vec2(side, side)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), light);
                    }
                    Face::Icon(None) => {}
                }
            }
            Art::Factions(sides) => {
                for (cell, (colour, face)) in quarters(rect).zip(sides) {
                    let (w, h) = (cell.width(), cell.height());
                    if !painter.clip_rect().intersects(cell) {
                        continue;
                    }
                    widgets::gradient_v(painter, cell, colour.gamma_multiply(0.8) * light, colour.gamma_multiply(0.1) * light);
                    widgets::soft_glow(painter, cell.center(), w.min(h) * 0.25, w.min(h) * 0.7, colour.gamma_multiply(0.45) * light);
                    match face {
                        Face::Standing(standing) => {
                            let painter = painter.with_clip_rect(painter.clip_rect().intersect(cell));
                            // (Its head and shoulders fill the quarter where that is small.)
                            let high = h * if h < 70.0 { 1.3 } else { 0.96 };
                            let foot = pos2(cell.center().x, cell.top() + h * 0.04 + high * standing.foot.y);
                            stand(&painter, standing, foot, high, light);
                        }
                        Face::Icon(Some(texture)) => {
                            let side = (w.min(h) * 0.78).floor();
                            let at = Rect::from_center_size(cell.center(), vec2(side, side));
                            painter.image(texture.id(), at, WHOLE_PICTURE, light);
                            painter.rect_stroke(at, CornerRadius::ZERO, Stroke::new(1.0, colour.gamma_multiply(0.9) * light), StrokeKind::Outside);
                        }
                        Face::Icon(None) => {}
                    }
                }
            }
        }
    }
}

/// The four quarters of `rect`, a seam between them.
fn quarters(rect: Rect) -> impl Iterator<Item = Rect> {
    let cell = (rect.size() - vec2(2.0, 2.0)) / 2.0;
    (0..4).map(move |i| Rect::from_min_size(rect.min + vec2((i % 2) as f32 * (cell.x + 2.0), (i / 2) as f32 * (cell.y + 2.0)), cell))
}

const WHOLE_PICTURE: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));

/// The part of `texture` that covers `rect` (cut to its shape, not squeezed into it), as texture
/// coordinates.
pub(super) fn cover(texture: &egui::TextureHandle, rect: Rect) -> Rect {
    let (have, want) = (texture.aspect_ratio(), rect.aspect_ratio());
    if have > want {
        let w = want / have;
        Rect::from_min_max(pos2((1.0 - w) / 2.0, 0.0), pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = have / want;
        Rect::from_min_max(pos2(0.0, (1.0 - h) / 2.0), pos2(1.0, (1.0 + h) / 2.0))
    }
}

/// A faction's colour, by its side's name (as Forged Alliance has them: the UEF's blue, the
/// Cybrans' red, the Aeon's green, the Seraphim's gold).
fn faction_colour(side: &str) -> Color32 {
    match side {
        "UEF" => Color32::from_rgb(56, 108, 186),
        "CYBRAN" => Color32::from_rgb(184, 52, 44),
        "AEON" => Color32::from_rgb(78, 156, 72),
        "SERAPHIM" => Color32::from_rgb(204, 170, 68),
        _ => STEEL,
    }
}

/// The music's picture: a sound's trace across it, as a meter shows one (the game's own menu theme's `levels`; until they
/// are read, a phrase swelling and falling away, its beat in it), over the deep blue of a night sky, the loudspeaker in
/// its corner.
fn sound(painter: &Painter, rect: Rect, levels: Option<&[u16]>, light: Color32) {
    widgets::gradient_v(painter, rect, Color32::from_rgb(20, 38, 58) * light, Color32::from_rgb(6, 9, 14) * light);
    let small = (rect.height() / 120.0).clamp(0.4, 1.0);
    let rim = 6.0 * small;
    for k in 1..6 {
        let y = rect.top() + rect.height() * k as f32 / 6.0;
        painter.hline(rect.x_range().shrink(rim), y, Stroke::new(1.0, Color32::from_white_alpha(8) * light));
    }
    if let Some(levels) = levels {
        wave(painter, Rect::from_center_size(rect.center(), rect.size() * vec2(0.86, 0.8)), levels, None, light);
        return;
    }
    let mid = rect.center().y;
    let pitch = 5.0 * small;
    let bars = ((rect.width() - 16.0 * small) / pitch).floor().max(1.0) as usize;
    let left = rect.center().x - (bars as f32 * pitch) / 2.0 + pitch / 2.0;
    for i in 0..bars {
        let at = i as f32 / (bars - 1).max(1) as f32;
        let swell = (std::f32::consts::PI * at).sin().powf(0.6);
        let beat = 0.5 + 0.5 * ((at * 37.0).sin() * (at * 11.0 + 1.3).cos()).abs();
        let reach = (rect.height() * 0.4 * swell * beat).max(1.5);
        let x = left + i as f32 * pitch;
        let colour = SKY.lerp_to_gamma(CREAM, (reach / (rect.height() * 0.4)).clamp(0.0, 1.0) * 0.6) * light;
        painter.rect_filled(Rect::from_min_max(pos2(x - 2.5 * small, mid - reach - 1.5), pos2(x + 2.5 * small, mid + reach + 1.5)), CornerRadius::ZERO, colour.gamma_multiply(0.18));
        painter.rect_filled(Rect::from_min_max(pos2(x - 1.2 * small, mid - reach), pos2(x + 1.2 * small, mid + reach)), CornerRadius::ZERO, colour);
    }
    painter.hline(rect.x_range().shrink(rim), mid, Stroke::new(1.0, SKY.gamma_multiply(0.45) * light));
    widgets::paint_glyph(painter, Glyph::Speaker, pos2(rect.left() + 10.0 * small + 12.0 * small, rect.bottom() - 10.0 * small - 10.0 * small), small * 0.8, SKY.gamma_multiply(0.8) * light);
}

impl LauncherApp {
    /// What the picture of the part `tab` is drawn from, as far as its look has read it: the factions'
    /// commanders, the music's sound, one of the menus' pictures, a map (the one in hand while they are made).
    /// The picture of the faction of the side `side` alone, `tall` points high.
    fn side_art(&mut self, ctx: &egui::Context, side: &'static str, tall: f32) -> Art {
        let at = FORCES.iter().position(|force| force.side == side);
        let gate = at.and_then(|at| self.supcom.reels.still(ctx, Reel::Gate(at)));
        let standing = at.and_then(|at| self.supcom.reels.unit(ctx, FORCES[at].commander, turned_in(at, FORCES.len()), tall * ctx.pixels_per_point()));
        let face = standing.map_or_else(|| Face::Icon(self.supcom.factions.texture(ctx, side)), Face::Standing);
        Art::Commander { gate, colour: faction_colour(side), face }
    }

    pub(super) fn part_art(&mut self, ctx: &egui::Context, tab: Tab) -> Art {
        match tab {
            Tab::Factions => {
                let sides: Vec<&'static str> = self.supcom.factions.found().map(|found| found.factions.iter().map(|e| e.side()).collect()).unwrap_or_default();
                let count = sides.len();
                Art::Factions(sides.into_iter().enumerate().map(|(i, side)| {
                    let standing = force(side).and_then(|force| self.supcom.reels.unit(ctx, force.commander, turned_in(i, count), 240.0));
                    (faction_colour(side), standing.map_or_else(|| Face::Icon(self.supcom.factions.texture(ctx, side)), Face::Standing))
                }).collect())
            }
            Tab::Music => Art::Sound(self.supcom.reels.theme(ctx).map(|theme| theme.levels.clone())),
            Tab::Menus => {
                if let Some(film) = self.supcom.reels.still(ctx, Reel::Menus) {
                    return Art::Picture(Some(film));
                }
                let first = self.supcom.menus.found().and_then(|found| found.contents.as_ref().and_then(|c| c.pictures.first().copied()));
                Art::Picture(first.and_then(|name| self.supcom.menus.texture(ctx, name)))
            }
            Tab::Maps => {
                if let Some(in_hand) = self.supcom.making().get(self.supcom.progress_at(Tab::Maps).done).cloned() {
                    return Art::Picture(self.supcom.texture(ctx, &in_hand));
                }
                // (Seton's Clutch first, which every player of the game knows; then others that are not alike.)
                const KNOWN: [&str; 4] = ["SCMP_009", "SCMP_012", "SCMP_019", "SCMP_016"];
                let Some(found) = self.supcom.found() else { return Art::Maps(Vec::new()) };
                let games: Vec<&Entry> = found.maps.iter().filter(|e| !e.players_own).collect();
                let known = KNOWN.iter().filter_map(|name| games.iter().find(|e| e.folder.file_name().is_some_and(|folder| folder.eq_ignore_ascii_case(name))));
                let mut shown: Vec<&Entry> = known.copied().collect();
                shown.extend(games.iter().copied().filter(|e| !KNOWN.iter().any(|name| e.folder.file_name().is_some_and(|folder| folder.eq_ignore_ascii_case(name)))));
                let mut pictures: Vec<egui::TextureHandle> = shown.iter().take(8).filter_map(|e| self.supcom.texture(ctx, &e.folder)).take(4).collect();
                match pictures.len() {
                    0 => Art::Maps(pictures),
                    4 => Art::Maps(pictures),
                    _ => Art::Picture(pictures.drain(..).next()),
                }
            }
        }
    }

    /// How far the part `tab` in hand is, for its picture: the maps' by the map in hand, whose picture it is.
    pub(super) fn part_share(&self, ctx: &egui::Context, tab: Tab) -> f32 {
        let progress = self.supcom.progress_at(tab);
        let (share, id) = match (tab, progress.phase) {
            (_, Phase::Reading) => (0.0, Id::new(("supcom_share", tab.label(), "read"))),
            (_, Phase::Installing) => (1.0, Id::new(("supcom_share", tab.label(), progress.total))),
            (Tab::Maps, _) => (progress.share, Id::new(("supcom_share", tab.label(), progress.done))),
            _ => (progress.fraction().unwrap_or(0.0), Id::new(("supcom_share", tab.label()))),
        };
        // (It is told of in steps, and goes up smoothly; the next map begins at the ground again.)
        motion::glide(ctx, id, share, 0.3)
    }

    /// The maps' tab while its maps are made: the one in hand large, raised as it is painted, what is known of it
    /// beside it, and under it all the maps of this import.
    pub(super) fn maps_being_made(&mut self, ui: &mut Ui) {
        // (Opened again meanwhile, the dialog reads the pictures afresh.)
        let Some(found) = self.supcom.found() else {
            widgets::busy_line(ui, t("Looking for Supreme Commander: Forged Alliance…"));
            return;
        };
        let making = self.supcom.making().to_vec();
        let progress = self.supcom.progress_at(Tab::Maps);
        let entries: Vec<Option<&Entry>> = making.iter().map(|folder| found.maps.iter().find(|entry| &entry.folder == folder)).collect();
        if entries.is_empty() {
            return;
        }
        let room = ui.available_size();
        let at = progress.done.min(entries.len() - 1);
        let share = self.part_share(ui.ctx(), Tab::Maps);
        let raised = if progress.phase == Phase::Installing { Raised::WHOLE } else { Raised::to(share) };
        // (The large one's frame stands round it, and within the room: the scrolled area's edge would cut it off.)
        const FRAME: f32 = 6.0;
        let (side, sheet) = stage(entries.len(), room - vec2(0.0, 2.0 * FRAME));
        let alone = entries.len() == 1;
        let origin = ui.cursor().min.round();
        let large = Rect::from_min_size(origin + vec2(FRAME, FRAME), vec2(side, side));
        let art = Art::Picture(self.supcom.texture(ui.ctx(), &making[at]));
        ui.painter().add(ta_ui::metal::well(large, Color32::BLACK));
        raise(ui, large, raised, |painter, light| art.paint(painter, large, light));
        ui.painter().add(ta_ui::metal::bezel(ui.ctx(), large, 4.0, true));
        // What is known of it.
        let words = Rect::from_min_max(pos2(large.right() + space::XL, large.top()), pos2(origin.x + room.x, large.bottom()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(words).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let name = entries[at].map_or(progress.current.as_str(), |entry| entry.scenario.name.as_str());
            widgets::fitted_title(ui, name, 32.0, TEXT_BRIGHT);
            if let Some(entry) = entries[at] {
                ui.label(RichText::new(supcom::facts(entry)).font(body(15.0)).color(STEEL));
            }
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::XL;
                let figure = |ui: &mut Ui, label: &str, value: String| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(widgets::caption(label));
                        ui.label(RichText::new(value).font(strong(19.0)).color(CREAM_BRIGHT));
                    });
                };
                if !alone {
                    figure(ui, n("MAP"), tf("{i} of {n}", &[("i", &(at + 1)), ("n", &entries.len())]));
                }
                if let Some(left) = self.supcom.time_left().filter(|_| progress.phase != Phase::Installing) {
                    figure(ui, n("TIME LEFT"), supcom::time_text(left));
                }
            });
            // (The game's own words on it, as far as there is room.)
            let left = words.bottom() - ui.cursor().top() - space::M;
            if let Some(told) = entries[at].map(|entry| entry.scenario.description.trim()).filter(|told| !told.is_empty() && left > 34.0) {
                ui.add_space(space::S);
                let mut job = egui::text::LayoutJob::single_section(told.to_owned(), egui::TextFormat::simple(body(13.5), TEXT));
                job.wrap = egui::text::TextWrapping { max_width: words.width().min(420.0), max_rows: ((left - space::S) / 18.0).floor().max(1.0) as usize, ..Default::default() };
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                ui.add(egui::Label::new(galley));
            }
        });
        let mut foot = large.bottom() + FRAME;
        if let Some(cells) = sheet {
            let sheet = Rect::from_min_max(pos2(origin.x, foot + space::L), pos2(origin.x + room.x, origin.y + room.y));
            self.maps_sheet(ui, sheet, cells, &making, &entries, at, raised, &progress);
            foot = sheet.bottom();
        }
        ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + room.x, foot)), Sense::hover());
    }

    /// Under the wizard's parts while its maps are made (they take the longest by far), in the `tall` room there is:
    /// all of them, each in its colours once it is there.
    pub(super) fn maps_wall(&mut self, ui: &mut Ui, tall: f32) {
        let making = self.supcom.making().to_vec();
        let width = ui.available_width();
        let Some(cells) = sheet_cells(making.len(), vec2(width, tall)).filter(|_| making.len() > 1) else { return };
        let Some(found) = self.supcom.found() else { return };
        let progress = self.supcom.progress_at(Tab::Maps);
        let entries: Vec<Option<&Entry>> = making.iter().map(|folder| found.maps.iter().find(|entry| &entry.folder == folder)).collect();
        let raised = if progress.phase == Phase::Installing { Raised::WHOLE } else { Raised::to(self.part_share(ui.ctx(), Tab::Maps)) };
        let (sheet, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
        self.maps_sheet(ui, sheet, cells, &making, &entries, progress.done.min(making.len() - 1), raised, &progress);
    }

    /// Every map of the import, small (`cells`: [`sheet_cells`]), in the order they are made: those made in
    /// colour, the one in hand (`at`) as far as it is, the rest dark; where not all of them fit in `sheet`, the
    /// rows round the one in hand.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn maps_sheet(&mut self, ui: &mut Ui, sheet: Rect, (side, across, rows): (f32, usize, usize), making: &[std::path::PathBuf], entries: &[Option<&Entry>], at: usize, raised: Raised, progress: &supcom::Progress) {
        let row = |of: usize| of / across;
        let all = row(entries.len() - 1) + 1;
        let first = row(at).saturating_sub(rows / 2).min(all.saturating_sub(rows));
        let painted = ui.painter_at(sheet.expand(4.0));
        // (Rows that are full reach the sheet's edge.)
        let gap = if entries.len() > across && across > 1 { (sheet.width() - across as f32 * side) / (across - 1) as f32 } else { SHEET_GAP };
        for (n, entry) in entries.iter().enumerate().filter(|(n, _)| (first..first + rows).contains(&row(*n))) {
            let place = Rect::from_min_size(sheet.min + vec2((n % across) as f32 * (side + gap), (row(n) - first) as f32 * (side + SHEET_GAP)), vec2(side, side)).round_ui();
            let done = progress.phase == Phase::Installing || n < at;
            let failed = progress.failed.contains(&n);
            let raised = if failed { Raised::DARK } else if done { Raised::WHOLE } else if n == at { raised } else { Raised::DARK };
            let art = Art::Picture(self.supcom.texture(ui.ctx(), &making[n]));
            painted.rect_filled(place, 1.0, Color32::from_black_alpha(150));
            // (The one in hand is drawn large above: here its place in the row, without the beam.)
            raise(ui, place, Raised { working: false, ..raised }, |painter, light| art.paint(painter, place, light));
            let in_hand = n == at && !done;
            painted.rect_stroke(place, 1.0, Stroke::new(if in_hand { 1.5 } else { 1.0 }, if in_hand { NANO } else { STEEL.gamma_multiply(0.45) }), StrokeKind::Inside);
            // (A tick would hide half of a picture as small as many maps leave it: there its colours tell.)
            told(ui, Id::new(("supcom_sheet", n)), place, if failed { Some((Glyph::Close, RED)) } else { (done && side >= 52.0).then_some((Glyph::Tick, GREEN)) });
            let name = entry.map_or_else(String::new, |entry| entry.scenario.name.clone());
            let state = if failed { t("Not made") } else if done { t("Made") } else if in_hand { t("Being made") } else { t("Waiting") };
            let response = ui.interact(place, Id::new(("supcom_sheet", n, "at")), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, format!("{name}: {state}")));
            response.hover_tip(format!("{name}: {state}"));
        }
    }

    /// How far the wizard's import is in all, by what its parts take (`supcom::time_estimate`'s seconds): the share
    /// made, and about how many seconds are left; none where nothing is known of what they take.
    pub(super) fn wizard_share(&self) -> Option<(f32, u64)> {
        let wizard = &self.supcom.wizard;
        let (mut made, mut all) = (0.0, 0.0);
        for part in &wizard.parts {
            let takes = match (part.estimate, &part.fate) {
                (Some((_, seconds)), _) => seconds as f64,
                (None, fate) if fate.over() => 0.0,
                (None, _) => match self.wizard_choice(part.tab) {
                    super::supcom_wizard::Choice::Make { seconds, .. } => seconds as f64,
                    _ => 0.0,
                },
            }.max(1.0);
            all += takes;
            made += match &part.fate {
                fate if fate.over() => takes,
                crate::supcom_wizard::Fate::Making => {
                    let progress = self.supcom.progress_at(part.tab);
                    takes * f64::from(if progress.phase == Phase::Installing { 1.0 } else { progress.fraction().unwrap_or(0.0) })
                }
                _ => 0.0,
            };
        }
        (all > 0.0).then(|| ((made / all) as f32, supcom::time_left(made, all, wizard.took)))
    }
}

impl LauncherApp {
    /// Whether the import is as far as a capture or a film waits for ([`supcom::shot_importing`]).
    pub(crate) fn import_as_far(&self) -> bool {
        let Some(share) = supcom::shot_importing().filter(|share| *share > 0.0 && self.supcom.open) else { return true };
        let made = if self.supcom.wizard.shown { self.wizard_share().map_or(0.0, |(made, _)| made) } else { self.supcom.progress_at(self.supcom.tab).fraction().unwrap_or(0.0) };
        made >= share
    }
}

const SHEET_GAP: f32 = 5.0;
/// The smallest the pictures on a sheet of them get: the least height a sheet needs.
pub(super) const LEAST_SHEET: f32 = 24.0;

/// The side of the large picture of the map in hand in `room`, for an import of `count` maps, and how the small
/// ones stand under it: as large as leaves the small ones a size to tell them apart by; to itself for one map,
/// and where there is no height for both.
fn stage(count: usize, room: egui::Vec2) -> (f32, Option<(f32, usize, usize)>) {
    let most = (room.x * 0.44).min(400.0).min(room.y - 2.0).max(64.0).floor();
    if count < 2 || room.y < 190.0 {
        return (most, None);
    }
    let least = (room.y * 0.5).min(most).floor();
    let under = |side: f32| sheet_cells(count, vec2(room.x, room.y - side - space::L));
    let holds = |cells: Option<(f32, usize, usize)>| cells.is_some_and(|(side, across, rows)| side >= 42.0 && across * rows >= count);
    let mut side = most.min(room.y - space::L - 42.0).max(least);
    while side > least && !holds(under(side)) {
        side -= 2.0;
    }
    (side, under(side))
}

/// How `count` small pictures stand in `room`: their side, how many across, and how many rows are seen. None
/// where there is no room for a row of the smallest.
pub(super) fn sheet_cells(count: usize, room: egui::Vec2) -> Option<(f32, usize, usize)> {
    const LARGEST: f32 = 74.0;
    let across = |side: f32| (((room.x + SHEET_GAP) / (side + SHEET_GAP)).floor() as usize).max(1);
    let rows = |side: f32| ((room.y + SHEET_GAP) / (side + SHEET_GAP)).floor() as usize;
    let mut side = LARGEST;
    while side > LEAST_SHEET && count.div_ceil(across(side)) > rows(side) {
        side -= 1.0;
    }
    (rows(side) > 0).then(|| (side, across(side), rows(side)))
}

/// How high a sheet of `count` pictures is, standing as `cells` ([`sheet_cells`]) has them.
pub(super) fn sheet_height(count: usize, (side, across, rows): (f32, usize, usize)) -> f32 {
    let rows = count.div_ceil(across).min(rows).max(1) as f32;
    rows * (side + SHEET_GAP) - SHEET_GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A count in brackets stays on one line, the words round it free to wrap.
    #[test]
    fn a_count_in_brackets_is_never_broken() {
        assert_eq!(brackets_whole("Making Seton's Clutch (2 of 3)… and on"), "Making Seton's Clutch (2\u{a0}of\u{a0}3)… and on");
    }

    /// Pictures side by side are never slivers, never wider than their share, and a picture to itself is no strip.
    #[test]
    fn tiles_are_pictures_or_left_out() {
        for count in 1..=4 {
            for width in [480.0, 667.0, 760.0, 880.0] {
                for (_, least) in WAYS {
                    for room in (60..500).step_by(10) {
                        let Some(size) = picture_size(count, width, room as f32, 90.0, least) else { continue };
                        assert!(size.y >= LEAST_PICTURE && size.y >= (size.x * least).min(170.0) && size.y + 90.0 <= room as f32, "{count} in {width} x {room}: {size:?}");
                        assert!(size.x * count as f32 + GAP * (count - 1) as f32 <= width + 0.01 && size.x <= size.y * 1.91, "{count} in {width} x {room}: {size:?}");
                    }
                    assert!(picture_size(count, width, 420.0, 90.0, least).is_some(), "{count} in {width}");
                }
            }
        }
    }

    /// All the maps of an import are in sight on their sheet while their pictures can be told apart; of hundreds,
    /// the rows that fit.
    #[test]
    fn the_sheet_holds_every_map_there_is_room_for() {
        for (count, room) in [(2, vec2(860.0, 180.0)), (12, vec2(860.0, 180.0)), (54, vec2(860.0, 180.0)), (54, vec2(860.0, 110.0)), (54, vec2(880.0, 88.0)), (20, vec2(500.0, 80.0))] {
            let (side, across, rows) = sheet_cells(count, room).unwrap();
            assert!(count.div_ceil(across) <= rows, "{count} in {room:?}: {side}, {across} across, {rows} rows");
            assert!(across as f32 * (side + SHEET_GAP) - SHEET_GAP <= room.x && rows as f32 * (side + SHEET_GAP) - SHEET_GAP <= room.y);
        }
        let (side, across, rows) = sheet_cells(400, vec2(860.0, 180.0)).unwrap();
        assert!(side == 24.0 && across * rows < 400 && rows >= 4);
        assert!(sheet_cells(10, vec2(860.0, 20.0)).is_none());
    }

    /// The map in hand is large over the sheet of them all, both within the tab; with one map, or no height, it has
    /// the tab to itself.
    #[test]
    fn the_map_in_hand_stands_large_over_them_all() {
        for room in [vec2(830.0, 470.0), vec2(830.0, 350.0), vec2(830.0, 620.0), vec2(460.0, 260.0)] {
            for count in [2, 6, 12, 54, 300] {
                let (side, cells) = stage(count, room);
                let (small, _, rows) = cells.unwrap_or_else(|| panic!("{count} in {room:?}: no sheet"));
                assert!(side >= room.y * 0.45 && side >= small * 1.6, "{count} in {room:?}: {side} over {small}");
                assert!(side + space::L + rows as f32 * (small + SHEET_GAP) - SHEET_GAP <= room.y + 0.01, "{count} in {room:?}");
            }
            assert!(stage(1, room).1.is_none() && stage(1, room).0 >= stage(12, room).0);
        }
        let (side, cells) = stage(12, vec2(400.0, 140.0));
        assert!(cells.is_none() && side <= 140.0);
    }
}
