//! What a setting does, told in one place for all of them: a plaque along the foot of the list, or beside it
//! where there is room, that speaks of the row the pointer or the keys are on, and goes on about it once
//! they have left. (The words stood under each setting's name, two lines of them or three: a window showed
//! four settings and a half.)

use std::sync::Arc;

use egui::emath::TSTransform;
use egui::layers::ShapeIdx;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Galley, Pos2, Rangef, Rect, Ui, Vec2, pos2, vec2};

use crate::i18n::{t, tracking};
use crate::theme::*;
use crate::widgets::{self, NavIcon};
use crate::{metal, motion};

/// What the plaque speaks of: a row, by what tells it from the others (a setting's label, a key's action; ""
/// for none), its name and what there is to say of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Told {
    pub key: &'static str,
    pub name: String,
    pub said: Vec<Said>,
}

/// Something said of it: the kind of thing it is, in that kind's colour, where that tells something, and the
/// words.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Said {
    pub kind: Option<(&'static str, Color32)>,
    pub words: String,
}

impl Told {
    pub fn plain(key: &'static str, name: impl Into<String>, words: impl Into<String>) -> Told {
        Told { key, name: name.into(), said: vec![Said { kind: None, words: words.into() }] }
    }

    /// All that is said, for a screen reader.
    pub fn words(&self) -> String {
        self.said.iter().map(|said| said.words.as_str()).filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}

/// The strip's letters, and the sizes they are made smaller to for words that would not fit in it; the room
/// round them.
const LETTERS: [f32; 6] = [12.5, 12.0, 11.5, 11.0, 10.5, 10.0];
const ROUND: Vec2 = vec2(14.0, 9.0);

fn format(font: FontId, colour: Color32, spacing: f32) -> TextFormat {
    TextFormat { font_id: font, color: colour, extra_letter_spacing: tracking(spacing), ..TextFormat::default() }
}

/// The name run in before the words, `width` wide.
fn run_in(ui: &Ui, told: &Told, size: f32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width.max(1.0);
    job.append(&told.name, 0.0, format(strong(size), AMBER, 0.8));
    for said in &told.said {
        if let Some((kind, colour)) = said.kind {
            job.append(t(kind), 14.0, format(strong(size - 2.0), colour, 1.0));
        }
        if !said.words.is_empty() {
            job.append(&said.words, if said.kind.is_some() { 7.0 } else { 12.0 }, format(body(size), TEXT, 0.0));
        }
    }
    ui.painter().layout_job(job)
}

/// How tall a strip `width` wide is for all of `told` in its own letters.
pub(super) fn height(ui: &Ui, told: &Told, width: f32) -> f32 {
    (run_in(ui, told, LETTERS[0], width - 2.0 * ROUND.x).size().y + 2.0 * ROUND.y).ceil()
}

/// The words come up as they change (`since`: when they did), sooner than they could be waited for.
fn come(ui: &Ui, since: f64) -> f32 {
    let t = if motion::reduced(ui.ctx()) || motion::still(ui.ctx()) { 1.0 } else { motion::progress(ui.input(|i| i.time), since, 0.14) };
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    motion::lerp(0.25, 1.0, t)
}

/// The plaque along the foot of the list.
pub(super) fn strip(ui: &Ui, rect: Rect, told: &Told, since: f64) {
    ui.painter().add(metal::well(rect, INSET));
    let room = rect.shrink2(ROUND);
    let laid = |size: f32| run_in(ui, told, size, room.width());
    let words = LETTERS.into_iter().map(laid).find(|words| words.size().y <= room.height() + 0.5).unwrap_or_else(|| laid(LETTERS[LETTERS.len() - 1]));
    let mut painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.multiply_opacity(come(ui, since));
    painter.galley(pos2(room.min.x, (room.center().y - words.size().y / 2.0).max(rect.min.y + 2.0)), words, TEXT);
}

/// The plaque beside the list: the name over the words, and the category's sign stamped into its foot.
pub(super) fn column(ui: &Ui, rect: Rect, icon: NavIcon, told: &Told, since: f64) {
    ui.painter().add(metal::riveted_plate(ui.ctx(), rect, PANEL, 0.0));
    let room = rect.shrink2(vec2(18.0, 20.0));
    let size = (room.width() * 0.6).min(room.height() * 0.34);
    stamped(ui, pos2(room.center().x, room.max.y - size / 2.0 - 4.0), size, icon);
    let mut painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.multiply_opacity(come(ui, since));
    let wrapped = |text: &str, format: TextFormat| {
        let mut job = LayoutJob::default();
        job.wrap.max_width = room.width();
        job.append(text, 0.0, format);
        ui.painter().layout_job(job)
    };
    let name = wrapped(&told.name, format(strong(16.0), AMBER_BRIGHT, 0.8));
    let mut y = room.min.y;
    metal::outlined(&painter, pos2(room.min.x, y), name.clone(), AMBER_BRIGHT);
    y += name.size().y + 9.0;
    painter.add(metal::seam(Rangef::new(room.min.x, room.max.x), y));
    y += 12.0;
    for said in &told.said {
        if let Some((kind, colour)) = said.kind {
            let kind = wrapped(t(kind), format(strong(11.0), colour, 1.2));
            painter.galley(pos2(room.min.x, y), kind.clone(), colour);
            y += kind.size().y + 2.0;
        }
        if !said.words.is_empty() {
            let words = wrapped(&said.words, format(body(13.5), TEXT, 0.0));
            painter.galley(pos2(room.min.x, y), words.clone(), TEXT);
            y += words.size().y + 10.0;
        }
    }
}

/// A category's sign struck into the plate, `size` across: its shade over and to the left, its light under
/// and to the right.
fn stamped(ui: &Ui, at: Pos2, size: f32, icon: NavIcon) {
    let layer = ui.layer_id();
    let painted = || ui.ctx().graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
    for (off, colour) in [(vec2(0.9, 1.1), Color32::from_white_alpha(14)), (vec2(-0.9, -1.1), Color32::from_black_alpha(130)), (Vec2::ZERO, Color32::from_rgb(26, 25, 22))] {
        let first = painted();
        widgets::paint_nav_icon(ui.painter(), icon, Rect::from_center_size(Pos2::ZERO, Vec2::splat(20.0)), colour);
        let place = TSTransform::new((at + off).to_vec2(), size / 20.0);
        let last = painted();
        ui.ctx().graphics_mut(|g| {
            let list = g.entry(layer);
            for i in first..last {
                list.mutate_shape(ShapeIdx(i), |clipped| clipped.shape.transform(place));
            }
        });
    }
}
