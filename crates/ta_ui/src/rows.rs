//! What a dialog lists, in rows from side to side of its panel: the folders mods are looked for in, mod sets, the mods a battle
//! was made with, what goes with one that is removed. A row is a lamp that says how its thing stands, its name and a word on
//! it, a line under them, and at its right end what can be done with it. Over the first of them and under the last goes a bar,
//! between two a seam.

use std::path::Path;

use egui::{Align, Color32, Layout, Rangef, Rect, RichText, Sense, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};

use crate::metal;
use crate::panel;
use crate::steel::{self, Lamp};
use crate::theme::{STEEL, STEEL_DIM, TEXT, TEXT_BRIGHT, body, mono, space, strong};
use crate::tooltip::TooltipExt as _;
use crate::widgets;

/// What stands under a row's name.
#[derive(Clone, Copy)]
pub enum Under<'a> {
    Nothing,
    /// A place on the disk, on one line ([`widgets::path_galley`]), whole under the pointer where it is cut.
    Path(&'a Path),
    /// On one line, whole under the pointer where it is cut.
    Line(&'a str),
    /// On as many lines as it takes.
    Words(&'a str),
}

/// A row ([`Row::of`], and what else there is to it).
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub lamp: Lamp,
    pub lit: bool,
    /// None: what is under it stands in its place, in the colour of `ink`.
    pub name: &'a str,
    pub ink: Color32,
    /// A word on it, beside its name (under it where there is no room).
    pub word: Option<(&'a str, Color32)>,
    pub under: Under<'a>,
    /// It has been put away: its name struck through.
    pub gone: bool,
    /// It belongs to the one over it.
    pub inside: bool,
    /// A picture at its left, from bar to bar: how wide it is and how high at least.
    pub picture: Option<(Vec2, &'a dyn Fn(&Ui, Rect))>,
}

impl<'a> Row<'a> {
    pub fn of(lamp: Lamp, lit: bool, name: &'a str) -> Row<'a> {
        Row { lamp, lit, name, ink: TEXT_BRIGHT, word: None, under: Under::Nothing, gone: false, inside: false, picture: None }
    }

    /// A sentence by a lamp.
    pub fn said(lamp: Lamp, lit: bool, words: &'a str, ink: Color32) -> Row<'a> {
        Row { ink, under: Under::Words(words), ..Row::of(lamp, lit, "") }
    }
}

/// A list going up: where its first row is, and how far across its bars and seams go.
pub struct Rows { top: f32, sides: Rangef }

/// How far a row's name is from its left: its lamp stands there.
const LAMP: f32 = 22.0;
/// Over and under a row's words.
const AROUND: f32 = 10.0;
/// Between two lines of them.
const APART: f32 = 3.0;
/// Over a list and under it.
const FREE: f32 = 6.0;

impl Rows {
    /// A list of what `add` puts in it, its bars over and under it.
    pub fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui, &Rows) -> R) -> R {
        let sides = panel::sides(ui);
        // (A little further from what is over it and under it than that would be from each other: the bars close it off.)
        ui.add_space(FREE);
        let top = ui.cursor().top();
        let inner = ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui, &Rows { top, sides })
        });
        panel::bars_across(ui, &[top, inner.response.rect.bottom()]);
        ui.add_space(FREE);
        inner.inner
    }

    /// The row `of`; `tools` are what can be done with it. (They are laid out twice, the first time unseen: how wide they are.)
    pub fn row(&self, ui: &mut Ui, of: &Row<'_>, mut tools: impl FnMut(&mut Ui)) {
        let key = (of.name, match of.under { Under::Words(words) | Under::Line(words) => words.to_string(), Under::Path(path) => path.display().to_string(), Under::Nothing => String::new() });
        let room = ui.available_rect_before_wrap().x_range();
        let taken = wide(ui, (&key, "measure"), &mut tools);
        let picture = of.picture.map(|(size, _)| Rangef::new(self.sides.min + steel::half(panel::weight()), self.sides.min + size.x));
        let from = picture.map_or(room.min, |picture| picture.max + space::L) + LAMP * if of.inside { 2.0 } else { 1.0 };
        let wide = (room.max - if taken > 0.0 { taken + space::L } else { 0.0 } - from).max(60.0);
        let name = (!of.name.is_empty()).then(|| widgets::fitted_galley(ui, |size| {
            let words = RichText::new(of.name).font(strong(size));
            if of.gone { words.strikethrough().color(STEEL_DIM) } else { words.color(of.ink) }
        }, 14.5, wide, 0.8));
        // (A state in capitals, or words that go on from its name.)
        let word = of.word.map(|(word, colour)| widgets::galley(ui, RichText::new(word).font(if word.chars().any(char::is_lowercase) { body(13.0) } else { strong(11.5) }).color(colour)));
        let beside = matches!((&name, &word), (Some(name), Some(word)) if name.size().x + space::M + word.size().x <= wide);
        let (under, whole) = match of.under {
            Under::Nothing => (None, None),
            Under::Path(path) => {
                let (line, cut) = widgets::path_galley(ui, path, mono(12.0), STEEL, wide);
                (Some(line), cut.then(|| path.display().to_string()))
            }
            Under::Line(words) => {
                let line = widgets::fitted_galley(ui, |size| RichText::new(words).font(body(size)).color(STEEL), 13.0, wide, 1.0);
                let cut = line.elided;
                (Some(line), cut.then(|| words.to_string()))
            }
            Under::Words(words) => {
                let words = if name.is_some() { RichText::new(words).font(body(13.0)).color(STEEL) } else { RichText::new(words).font(body(14.0)).color(of.ink) };
                (Some(widgets::wrapped_galley(ui, words, wide)), None)
            }
        };
        let whole = whole.or_else(|| name.as_ref().filter(|name| name.elided).map(|_| of.name.to_string()));
        // (One under the other, the word on its name's line where there is room.)
        let lines: Vec<_> = name.iter().chain(word.iter().filter(|_| !beside)).chain(under.iter()).cloned().collect();
        let tall = lines.iter().map(|line| line.size().y).sum::<f32>() + APART * lines.len().saturating_sub(1) as f32;
        let least = of.picture.map_or(if taken > 0.0 { 46.0 } else { 0.0 }, |(size, _)| size.y);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), (tall + 2.0 * AROUND).max(least).ceil()), Sense::hover());
        let words = Rect::from_min_max(pos2(from, rect.top()), pos2(from + wide, rect.bottom()));
        let response = ui.interact(words, ui.id().with(&key), Sense::hover());
        response.widget_info(|| {
            let said = [Some(of.name), of.word.map(|(word, _)| word), Some(key.1.as_str())];
            WidgetInfo::labeled(WidgetType::Label, true, said.into_iter().flatten().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(", "))
        });
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if let (Some((_, paint)), Some(across)) = (of.picture, picture) {
                let frame = Rect::from_x_y_ranges(across, rect.y_range());
                paint(ui, frame);
                painter.add(metal::shade_inside(frame, 13.0, 0.8));
            }
            if rect.top() > self.top + 1.0 { painter.add(metal::seam((self.sides.min + 9.0..=self.sides.max - 9.0).into(), rect.top())); }
            let mut y = rect.center().y - tall / 2.0;
            // (Its lamp level with the first line's capitals.)
            if let Some(first) = lines.first() {
                let (top, foot) = metal::cap_band(first);
                steel::lamp(painter, pos2(from - LAMP + 5.0, y + (top + foot) * 0.5), 13.0, of.lamp, if of.lit { 1.0 } else { 0.0 });
            }
            for line in &lines {
                painter.galley(pos2(from, y).round(), line.clone(), TEXT);
                y += line.size().y + APART;
            }
            if let (true, Some(name), Some(word)) = (beside, &name, &word) {
                let foot = rect.center().y - tall / 2.0 + metal::cap_band(name).1;
                painter.galley(pos2(from + name.size().x + space::M, foot - metal::cap_band(word).1).round(), word.clone(), TEXT);
            }
        }
        if let Some(whole) = whole { response.hover_tip(whole); }
        if taken > 0.0 {
            let place = Rect::from_min_max(pos2(room.max - taken, rect.top()), pos2(room.max, rect.bottom()));
            tools(&mut ui.new_child(UiBuilder::new().id_salt((&key, "tools")).max_rect(place).layout(Layout::left_to_right(Align::Center))));
        }
    }
}

/// How wide `add`'s widgets come out side by side: laid out unseen, far from where the pointer can be, and not heard.
fn wide(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, add: &mut impl FnMut(&mut Ui)) -> f32 {
    let far = Rect::from_min_size(pos2(-1.0e5, -1.0e5), vec2(ui.available_width().max(1.0), 60.0));
    let mut sizer = ui.new_child(UiBuilder::new().id_salt(key).max_rect(far).sizing_pass().invisible().layout(Layout::left_to_right(Align::Center)));
    ui.ctx().accesskit_node_builder(sizer.unique_id(), |node| node.set_hidden());
    add(&mut sizer);
    sizer.min_rect().width()
}

/// A line that says of what it is before its last colon ("Total Mayhem 11.3.0: installed, but off"), taken apart there: in
/// every language it is said so.
pub fn parted(line: &str) -> (&str, &str) {
    let Some((at, colon)) = line.char_indices().rev().find(|(at, c)| *c == '：' || *c == ':' && line[at + 1..].starts_with(' ')) else { return ("", line) };
    (line[..at].trim_end(), line[at + colon.len_utf8()..].trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_of_what_it_is_before_its_last_colon() {
        for (line, of, said) in [
            ("TA: Escalation Gold 10.2.0: installed, but off", "TA: Escalation Gold 10.2.0", "installed, but off"),
            ("Total Mayhem : non installé", "Total Mayhem", "non installé"),
            ("Total Mayhem：未安装", "Total Mayhem", "未安装"),
            ("Its mods are on, in another load order", "", "Its mods are on, in another load order"),
        ] {
            assert_eq!(parted(line), (of, said));
        }
    }
}
