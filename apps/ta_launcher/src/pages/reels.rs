//! YOUR BATTLES: the battles the player last fought as a wall of screens in one frame, each on its own
//! battlefield at dusk (`crate::stills`), the newest first and the largest, with the last photo beside them.
//! A picture says how things stand there (a saved game to go on with, a battle won or lost), and under the
//! pointer what a press does. A battle is there once: what is left of it to go on with and its replay are the same
//! picture's, and a saved game whose battle has since been fought to its end is not there at all.
//!
//! Under them the ways back into what the player was fighting, those the banner has not got already, and
//! the folders it is all in.

use std::path::Path;

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, CornerRadius, Layout, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::profiles::MatchMode;
use ta_ui::i18n::{n, t, tf, upper_name};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::steel::{self, Lamp, Piece, Works};
use ta_ui::{metal, motion};

use super::debrief::{Debriefs, Fought};
use super::deck::Mode;
use super::land::Stage;
use super::play::{BattleWay, OLDER_REPLAY, measured};
use super::posters::{self, Framed};
use super::wrapped;
use crate::app::{Action, LauncherApp};
use crate::battles::{self, Battles, Record};
use crate::fields::Field;
use crate::library::screen::{self, by, level_with};
use crate::relief::Place;
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// The space between pictures: none, a bar of steel lies over the edges of two.
const GAP: f32 = 0.0;
/// The narrowest a picture is, and the most of them side by side.
const NARROWEST: f32 = 188.0;
const MOST: usize = 6;
/// How tall a row of them is, and one on its own: at least, and in all but the widest window at most.
const ROW: (f32, f32) = (112.0, 150.0);
const ALONE: (f32, f32) = (150.0, 210.0);

/// A battle on the wall: what there is of it to go on with, and to watch (one or the other, at least).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Reel {
    pub save: Option<Record>,
    pub replay: Option<Record>,
    fought: Option<Fought>,
}

impl Reel {
    /// What a press opens: the saved game, to go on with, before the replay, to watch.
    pub fn record(&self) -> &Record {
        self.save.as_ref().or(self.replay.as_ref()).expect("a battle on the wall has one of them")
    }

    fn goes_on(&self) -> bool {
        self.save.is_some()
    }

    fn when(&self) -> std::time::SystemTime {
        self.save.iter().chain(&self.replay).map(|record| record.when).max().unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    }

    /// How things stand there, in a word (translated), and its lamp's colour (none: it is out).
    pub fn stands(&self) -> (&'static str, Option<Color32>) {
        let record = self.record();
        if !record.playable {
            return (t("EARLIER VERSION"), None);
        }
        match (self.goes_on(), self.fought.as_ref().and_then(|fought| fought.won)) {
            (true, _) if record.autosave => (t("AUTOSAVE"), Some(GREEN)),
            (true, _) => (t("SAVED GAME"), Some(GREEN)),
            (false, Some(true)) => (t("VICTORY"), Some(LIVE)),
            (false, Some(false)) => (t("DEFEAT"), Some(RED)),
            (false, None) => (t("REPLAY"), Some(STEEL)),
        }
    }

    /// Its name, and what more there is to say of it, the fullest first ("2 players · 24:14 · 40 min ago").
    pub fn words(&self) -> (String, Vec<String>) {
        let record = self.record();
        let title = record.title.as_str();
        let (name, sides) = match title.rsplit_once(" — ") {
            Some((name, sides)) if !name.trim().is_empty() => (name.trim(), Some(sides.trim().to_string())),
            _ => (title.trim(), None),
        };
        // (A battle of another kind than a skirmish is known by that before its players.)
        let kind = match self.fought.as_ref().and_then(|fought| fought.mode) {
            Some(MatchMode::Unknown | MatchMode::Skirmish) | None => sides,
            Some(mode) => Some(t(ta_ui::profiles::mode_label(mode)).to_string()),
        };
        let (length, age) = (battles::length(record.length), battles::age(record.when));
        let lasted = format!("{length} · {age}");
        (name.to_string(), kind.map(|kind| format!("{kind} · {lasted}")).into_iter().chain([lasted, age]).collect())
    }

    /// The way into the game it was of, for a battlefield there is no picture of.
    pub fn mode(&self) -> Mode {
        way_of(self.fought.as_ref().and_then(|fought| fought.mode))
    }
}

/// The way into the game a battle of this kind was fought by (a skirmish, where that is not known).
pub(super) fn way_of(kind: Option<MatchMode>) -> Mode {
    match kind {
        Some(MatchMode::Campaign) => Mode::Campaign,
        Some(MatchMode::Multiplayer) => Mode::Multiplayer,
        Some(MatchMode::Scenario) => Mode::Scenarios,
        Some(MatchMode::Conquest) => Mode::Conquest,
        Some(MatchMode::Tutorial) => Mode::Tutorial,
        Some(MatchMode::Skirmish | MatchMode::Unknown) | None => Mode::Skirmish,
    }
}

/// `reels` with the battle to go on with among the first `shown`: always on the wall, whatever has been
/// fought or copied in since.
fn with_the_way_on(mut reels: Vec<Reel>, shown: usize) -> Vec<Reel> {
    if shown > 0 && let Some(at) = reels.iter().position(|reel| reel.goes_on() && reel.record().playable) && at >= shown {
        let reel = reels.remove(at);
        reels.insert(shown - 1, reel);
    }
    reels
}

/// The player's battles, the newest first: a battle's replay with the newest saved game of it, and no
/// saved game with nothing left to go on with.
pub(super) fn reels(battles: &Battles, debriefs: &Debriefs) -> Vec<Reel> {
    let of = |record: &Record| debriefs.fought(record).cloned();
    let mut reels: Vec<Reel> = battles.save.iter().chain(&battles.older_saves).filter(|save| !debriefs.is_over(save))
        .map(|save| Reel { save: Some(save.clone()), replay: None, fought: of(save) }).collect();
    for replay in battles.replay.iter().chain(&battles.older_replays) {
        let fought = of(replay);
        let same = reels.iter_mut().filter(|reel| reel.replay.is_none() && reel.fought.as_ref().zip(fought.as_ref()).is_some_and(|(a, b)| a.battle == b.battle)).max_by_key(|reel| reel.when());
        match same {
            Some(reel) => reel.replay = Some(replay.clone()),
            None => reels.push(Reel { save: None, replay: Some(replay.clone()), fought }),
        }
    }
    reels.sort_by_key(|reel| std::cmp::Reverse(reel.when()));
    reels
}

/// Where the pictures stand on the wall, from its top left corner: the battles' in order (those of them
/// that are shown), and the photo's.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wall {
    battles: Vec<Rect>,
    photo: Option<Rect>,
    height: f32,
}

/// A wall `width` across of so many `battles`, with the last `photo` when there is one: a row of them, or
/// two with the fewer (and so the larger) in the first, each row as wide as the wall. Where there is the
/// room the photo stands beside both, else it is the last of the pictures. Those there is no room for are
/// left out, or with `all` in rows of their own below.
fn wall(width: f32, battles: usize, photo: bool, all: bool) -> Wall {
    let columns = (((width + GAP) / (NARROWEST + GAP)).floor() as usize).clamp(2, MOST);
    let unit = (width - GAP * (columns - 1) as f32) / columns as f32;
    let large = photo && columns >= 4;
    let beside = if large { columns - 2 } else { columns };
    let room = beside as f32 * unit + GAP * (beside - 1) as f32;
    // (A small photo is one of the pictures: the last.)
    let small = usize::from(photo && !large);
    let shown = battles.min(2 * beside - small);
    let pictures = shown + small;
    let each = |count: usize| (room - GAP * count.saturating_sub(1) as f32) / count.max(1) as f32;
    // (A row is as tall as suits its pictures' width; in a very wide window they may be taller.)
    let row = |across: f32| (across * 0.625).clamp(ROW.0, ROW.1.max(unit * 0.7)).round();
    let alone = |across: f32| (across * 0.72).clamp(ALONE.0, ALONE.1.max(unit * 0.8)).round();
    let rows = if pictures <= beside {
        vec![(pictures, alone(each(pictures)))]
    } else {
        let first = pictures / 2;
        [first, pictures - first].map(|count| (count, row(each(count)))).to_vec()
    };
    let mut wall = Wall::default();
    for (count, tall) in rows {
        let top = if wall.battles.is_empty() { 0.0 } else { wall.height + GAP };
        wall.battles.extend((0..count).map(|k| Rect::from_min_size(pos2(k as f32 * (each(count) + GAP), top), vec2(each(count), tall))));
        wall.height = top + tall;
    }
    if large {
        wall.photo = Some(Rect::from_min_max(pos2(room + GAP, 0.0), pos2(width, wall.height)));
    } else if small > 0 {
        wall.photo = wall.battles.pop();
    }
    if all && battles > shown {
        let (top, tall) = (wall.height + GAP, row(unit));
        wall.battles.extend((0..battles - shown).map(|k| {
            Rect::from_min_size(pos2((k % columns) as f32 * (unit + GAP), top + (k / columns) as f32 * (tall + GAP)), vec2(unit, tall))
        }));
        wall.height = top + (battles - shown).div_ceil(columns) as f32 * (tall + GAP) - GAP;
    }
    wall
}

/// The bars between the pictures of `wall`, whose corner is at `at`: between two in a row, between two rows, and before
/// the photo beside both; a node where one ends on another.
fn bars(works: &mut Works, wall: &Wall, at: egui::Pos2, foot: f32) {
    let k = works.weight();
    let shift = at.to_vec2();
    let edge = wall.photo.filter(|photo| photo.height() > wall.battles[0].height() + 0.5).map_or(f32::INFINITY, |photo| photo.min.x);
    let right = wall.battles.iter().chain(&wall.photo).map(|rect| rect.max.x).fold(0.0, f32::max);
    let all: Vec<Rect> = wall.battles.iter().chain(&wall.photo).copied().filter(|rect| rect.min.y < foot).collect();
    let mut nodes = Vec::new();
    // Under each row but the last there is to be seen.
    let mut rows: Vec<f32> = all.iter().map(|rect| rect.min.y).filter(|y| *y > 0.5).collect();
    rows.sort_by(f32::total_cmp);
    rows.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    for y in &rows {
        // (The photo stands beside the first two of them.)
        let beside = wall.photo.is_some_and(|photo| photo.max.y > y + 0.5) && edge.is_finite();
        let end = if beside { edge } else { right };
        works.rib(pos2(0.0, *y) + shift, pos2(end, *y) + shift);
        works.put(Piece::FrameCollarH, pos2(7.0 * k, *y) + shift);
        if beside { nodes.push(pos2(end, *y)); } else { works.put(Piece::FrameCollarH, pos2(end - 7.0 * k, *y) + shift); }
    }
    for rect in all.iter().filter(|rect| rect.min.x > 0.5) {
        works.rib(rect.min + shift, pos2(rect.min.x, rect.max.y) + shift);
        for (y, inward) in [(rect.min.y, 7.0 * k), (rect.max.y, -7.0 * k)] {
            if rows.iter().any(|row| (row - y).abs() < 0.5) { nodes.push(pos2(rect.min.x, y)); } else { works.put(Piece::FrameCollarV, pos2(rect.min.x, y + inward) + shift); }
        }
    }
    for node in nodes { works.put(Piece::Node, node + shift); }
}

/// The battlefield on a photo, by its file's name ("Sapphire Reach 001.png").
fn photographed(path: &Path) -> String {
    let stem = path.file_stem().map_or(String::new(), |stem| stem.to_string_lossy().into_owned());
    let name = stem.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches([' ', '_', '-']);
    if name.is_empty() { stem } else { name.to_string() }
}

/// A picture's sign, at its upper left on dark glass: how things stand, beside its lamp; under the pointer
/// it turns into what a press does, on glass that is lit.
fn sign(ui: &Ui, inside: Rect, hot: f32, stands: (&str, Option<Color32>), does: &str, glyph: Glyph) {
    let letters = |ui: &Ui, words: &str| widgets::galley(ui, RichText::new(words).font(strong(11.0)).color(Color32::PLACEHOLDER));
    let (rest, over) = (letters(ui, stands.0), letters(ui, does));
    const TALL: f32 = 21.0;
    let wide = |words: f32| (words + 27.0).min(inside.width() - 16.0);
    let lit = motion::smooth(hot);
    let plate = Rect::from_min_size(inside.min + vec2(8.0, 8.0), vec2(egui::lerp(wide(rest.size().x)..=wide(over.size().x), lit), TALL)).round_ui();
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(plate));
    glass_plate(&painter, plate, lit);
    let mark = pos2(plate.min.x + 10.0, plate.center().y);
    // (One goes before the other comes: the two never show through each other.)
    let (goes, comes) = (1.0 - motion::clamp01(lit * 2.0), motion::clamp01(lit * 2.0 - 1.0));
    if goes > 0.0 {
        let mut painter = painter.clone();
        painter.multiply_opacity(goes);
        lamp(&painter, mark, 11.0, stands.1);
        painter.galley_with_override_text_color(level_with(&rest, plate.min.x + 19.0, plate.center().y), rest, CREAM);
    }
    if comes > 0.0 {
        let ink = CREAM_BRIGHT.gamma_multiply(comes);
        glyph.paint(&painter, mark, 0.62, ink);
        painter.galley_with_override_text_color(level_with(&over, plate.min.x + 20.0, plate.center().y), over, ink);
    }
}

/// A small plate of dark glass over a picture, `lit` green (0 to 1).
fn glass_plate(painter: &egui::Painter, plate: Rect, lit: f32) {
    painter.rect_filled(plate, CornerRadius::ZERO, Color32::from_black_alpha(190).lerp_to_gamma(Color32::from_rgb(24, 62, 16), lit));
    painter.rect_stroke(plate, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_white_alpha(34).lerp_to_gamma(LIVE, lit)), StrokeKind::Inside);
}

/// An upright lamp in the middle of `at`, so `tall`, in `colour` (none: it is out).
fn lamp(painter: &egui::Painter, at: egui::Pos2, tall: f32, colour: Option<Color32>) {
    let rect = Rect::from_center_size(at, vec2((tall * 0.42).round(), tall)).round_ui();
    let mut works = Works::new(painter.ctx(), 1.0);
    works.of(rect).one_lamp(rect, f32::from(colour.is_some()), colour.map_or(Lamp::Green, Lamp::of));
    painter.add(works.done());
}

/// What a press does, drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    /// Go on: a bar, and a triangle from it.
    GoOn,
    /// Watch: a triangle.
    Watch,
    /// Look at a picture: a frame with a peak in it.
    Look,
}

impl Glyph {
    /// Centred on `c`, `scale` 1 about 15 points across.
    fn paint(self, painter: &egui::Painter, c: egui::Pos2, scale: f32, ink: Color32) {
        let p = |x: f32, y: f32| c + vec2(x, y) * scale;
        let triangle = |left: f32, right: f32| Shape::convex_polygon(vec![p(left, -7.5), p(right, 0.0), p(left, 7.5)], ink, Stroke::NONE);
        match self {
            Glyph::Watch => {
                painter.add(triangle(-4.8, 7.6));
            }
            Glyph::GoOn => {
                painter.rect_filled(Rect::from_min_max(p(-7.0, -7.5), p(-4.4, 7.5)), 0.0, ink);
                painter.add(triangle(-2.0, 8.2));
            }
            Glyph::Look => {
                painter.rect_stroke(Rect::from_min_max(p(-8.0, -6.0), p(8.0, 6.0)), CornerRadius::ZERO, Stroke::new((1.8 * scale).max(1.2), ink), StrokeKind::Middle);
                painter.add(Shape::convex_polygon(vec![p(-6.0, 4.5), p(-1.0, -2.0), p(2.0, 1.4), p(3.6, -0.2), p(6.4, 4.5)], ink, Stroke::NONE));
            }
        }
    }
}

/// A picture's words along its foot, over a shade: its name, what more there is to say of it (the fullest
/// there is room for of `details`), and a `note` with its lamp.
fn foot(ui: &Ui, inside: Rect, hot: f32, name: &str, details: &[String], note: Option<(&str, Color32)>) {
    let painter = ui.painter();
    let room = inside.width() - 20.0;
    let large = if inside.width() >= 340.0 { 19.0 } else if inside.width() >= 240.0 { 16.5 } else { 15.0 };
    // (In capitals, as the maps and the missions are named on every bay.)
    let name = widgets::fitted_galley(ui, |size| RichText::new(upper_name(name)).font(strong(size)), large, room, 0.72);
    let line = |words: &str| painter.layout_no_wrap(words.to_string(), body(12.0), Color32::PLACEHOLDER);
    let details = details.iter().map(|words| line(words)).find(|words| words.size().x <= room);
    let note = note.map(|(words, colour)| (widgets::fitted_galley(ui, |size| RichText::new(words).font(body(size)), 12.0, room - 12.0, 1.0), colour));
    let tall = name.size().y + details.iter().map(|words| words.size().y).sum::<f32>() + note.iter().map(|(words, _)| words.size().y + 1.0).sum::<f32>();
    painter.add(posters::foot_shade(inside, inside.max.y - tall - 12.0));
    let mut at = pos2(inside.min.x + 10.0, inside.max.y - 8.0 - tall);
    painter.galley_with_override_text_color(at + vec2(1.0, 1.0), name.clone(), Color32::from_black_alpha(220));
    painter.galley(at, name.clone(), CREAM.lerp_to_gamma(TEXT_BRIGHT, hot));
    at.y += name.size().y;
    if let Some(details) = details {
        painter.galley(at, details.clone(), TEXT);
        at.y += details.size().y;
    }
    if let Some((words, colour)) = note {
        lamp(painter, pos2(at.x + 2.0, at.y + 1.0 + words.size().y / 2.0), 9.0, Some(colour));
        painter.galley(pos2(at.x + 10.0, at.y + 1.0), words, colour);
    }
}

/// What the player chose on the wall.
enum Chosen {
    GoOn(Record),
    Watch(Record),
    Look,
    All(bool),
}

impl LauncherApp {
    /// The battlefields of the wall, in its order, for their pictures.
    pub(crate) fn wall_maps(&self) -> Vec<Field> {
        let mut maps: Vec<Field> = Vec::new();
        for field in reels(&self.battles, &self.debriefs).iter().filter_map(|reel| self.field_of(reel.record())) {
            if !maps.iter().any(|known| known.map == field.map) {
                maps.push(field);
            }
        }
        maps
    }

    /// Where `record` was fought: its map, which may be of one of its mods.
    pub(crate) fn field_of(&self, record: &Record) -> Option<Field> {
        let map = self.debriefs.map_of(record)?;
        Some(match &record.mods {
            Some(mods) => Field { map, mods: mods.iter().map(|fought| fought.id.clone()).collect() },
            None => self.field_now(map),
        })
    }

    /// `map` as the game has it now, with the mods that are on.
    pub(crate) fn field_now(&self, map: String) -> Field {
        let mods = match &self.mods.resolution {
            crate::modlist::Resolution::Ok(order) => order.clone(),
            crate::modlist::Resolution::Err(_) => self.config.mods.enabled.clone(),
        };
        Field { map, mods }
    }

    /// The player's battles, each a click away; the ways back into what they were fighting; the folders it
    /// is all in.
    pub(super) fn battles_card(&mut self, ui: &mut Ui) {
        self.want_next_mission();
        let ready = !self.game_running();
        let reels = reels(&self.battles, &self.debriefs);
        let mut chosen = None;
        if reels.is_empty() {
            widgets::card(ui, |ui| {
                widgets::card_title(ui, "YOUR BATTLES");
                measured(ui, |ui| wrapped(ui, t("Your battles come here: single-player battles save themselves every five minutes, and every battle is recorded as a replay. Continue the last one, or watch it again, with one click."), STEEL));
                self.jump_back_in(ui, ready);
            });
        } else {
            chosen = self.battles_wall(ui, reels, ready);
            self.jump_back_in(ui, ready);
        }
        match chosen {
            Some(Chosen::GoOn(save)) => self.open_battle(save, "--load"),
            Some(Chosen::Watch(replay)) => self.open_battle(replay, "--replay"),
            Some(Chosen::Look) => if let Some((path, _)) = &self.battles.backdrop {
                self.push(Action::OpenPath(path.clone()));
            },
            Some(Chosen::All(all)) => {
                ui.ctx().data_mut(|d| d.insert_temp(Self::whole_wall(&self.battles), all));
                ui.ctx().request_repaint();
            }
            None => {}
        }
    }

    /// Whether the whole wall is shown: by the commander whose battles they are.
    fn whole_wall(battles: &Battles) -> egui::Id {
        egui::Id::new(("launcher_whole_wall", &battles.saves_dir))
    }

    /// The pictures in their frame, under their heading on the wall, and what was pressed.
    fn battles_wall(&self, ui: &mut Ui, reels: Vec<Reel>, ready: bool) -> Option<Chosen> {
        let ctx = ui.ctx().clone();
        let photo = self.battles.backdrop.as_ref();
        let width = ui.available_width();
        let short = wall(width, reels.len(), photo.is_some(), false);
        let more = reels.len() > short.battles.len();
        let whole = more && ctx.data(|d| d.get_temp::<bool>(Self::whole_wall(&self.battles))).unwrap_or(false);
        // (The rows below come out from under the others, and go back.)
        let open = motion::glide(&ctx, Self::whole_wall(&self.battles).with("open"), f32::from(whole), 0.24);
        let long = (more && open > 0.0).then(|| wall(width, reels.len(), photo.is_some(), true));
        let tall = long.as_ref().map_or(short.height, |long| egui::lerp(short.height..=long.height, open)).round();
        let reels = with_the_way_on(reels, short.battles.len());
        let wall = long.unwrap_or(short);

        let mut chosen = None;
        let k = screen::weight(&ctx);
        ui.horizontal(|ui| {
            // (Lettered as START A BATTLE is over the ways in.)
            let size = by(k, 11.5, 14.5);
            let (place, response) = ui.allocate_exact_size(vec2((width - 170.0).max(80.0), 18.0), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t("YOUR BATTLES")));
            let words = widgets::fitted_galley(ui, |size| RichText::new(t("YOUR BATTLES")).font(label(size)), size, place.width(), 0.8);
            metal::outlined(ui.painter(), level_with(&words, place.min.x + 4.0, place.center().y), words, CREAM);
            if more {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if whole { t("SHOW FEWER").to_string() } else { tf("SHOW ALL {n}", &[("n", &reels.len())]) };
                    if ui.link(RichText::new(label).font(strong(11.5))).clicked() {
                        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
                        chosen = Some(Chosen::All(!whole));
                    }
                });
            }
        });
        ui.spacing_mut().item_spacing.y = 0.0;
        let (room, _) = ui.allocate_exact_size(vec2(width, screen::Screen::over(k) + tall), Sense::hover());
        let frame = screen::of(&ctx, room);
        frame.glass(ui);
        let area = frame.path;
        let mut rings = Vec::new();
        {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::top_down(Align::Min)));
            ui.set_clip_rect(ui.clip_rect().intersect(area));
            for (k, (reel, at)) in reels.iter().zip(&wall.battles).enumerate() {
                let (press, ring) = self.battle_picture(&mut ui, k, reel, at.translate(area.min.to_vec2()).round_ui(), ready);
                rings.extend(ring);
                if press.is_some() { chosen = press; }
            }
            if let (Some((path, photo)), Some(at)) = (photo, wall.photo) {
                let at = at.translate(area.min.to_vec2()).round_ui();
                let response = photo_picture(&mut ui, &photographed(path), &photo.sharp, at);
                if response.clicked() { chosen = Some(Chosen::Look); }
                rings.push((response, at));
            }
            let mut works = Works::new(&ctx, k);
            bars(works.of(area), &wall, area.min, tall);
            ui.painter().add(works.done());
        }
        frame.steel(ui, |_| {});
        for (response, at) in rings { widgets::focus_ring(ui, &response, at.shrink(steel::half(k))); }
        ui.add_space(steel::reach(k));
        chosen
    }

    /// A battle's picture in its bay `rect` (its number on the wall `k`): what was pressed on it, and what the keys go to
    /// there.
    fn battle_picture(&self, ui: &mut Ui, k: usize, reel: &Reel, rect: Rect, ready: bool) -> (Option<Chosen>, Vec<(Response, Rect)>) {
        let record = reel.record();
        let (name, details) = reel.words();
        let stands = reel.stands();
        let (does, glyph, sound) = if reel.goes_on() { (t("CONTINUE"), Glyph::GoOn, Mode::Campaign.sound()) } else { (t("WATCH"), Glyph::Watch, Mode::Skirmish.sound()) };
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("battle", k)));
        if !ready || !record.playable {
            ui.disable();
        }
        let ui = &mut ui;
        let response = ui.interact(rect, ui.id().with("picture"), Sense::click());
        let told = [does, name.as_str()].into_iter().chain(details.first().map(String::as_str)).chain([stands.0]).collect::<Vec<_>>().join(" · ");
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), &told));
        widgets::reveal_focus(ui, &response);
        // (Over the picture: its replay, where a press on the rest goes on with it.)
        let watch = reel.replay.as_ref().filter(|replay| reel.goes_on() && replay.playable).map(|replay| {
            let at = Rect::from_center_size(pos2(rect.max.x - 26.0, rect.min.y + 25.0), Vec2::splat(26.0)).round_ui();
            let response = ui.interact(at, ui.id().with("watch"), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), format!("{} · {name}", t("WATCH"))));
            (replay, response)
        });
        let mut chosen = None;
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), sound);
            chosen = Some(if reel.goes_on() { Chosen::GoOn(record.clone()) } else { Chosen::Watch(record.clone()) });
        }
        if let Some((replay, response)) = &watch && response.clicked() {
            ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
            chosen = Some(Chosen::Watch((*replay).clone()));
        }
        if !ui.is_rect_visible(rect) {
            return (chosen, Vec::new());
        }

        // (Lit as well while the pointer is on its replay's button, but only that says what a press does.)
        let on_watch = watch.as_ref().is_some_and(|(_, response)| response.hovered() || response.has_focus());
        let framed = Framed::bay(ui, rect, steel::half(screen::weight(ui.ctx())), &response, on_watch);
        if let Some((picture, come)) = self.battlefield(ui, reel) {
            // (Under the steel, as far as its edges.)
            framed.show_in(ui, picture, rect, 1.0, framed.light(come, if record.playable { 0.86 } else { 0.42 }));
        }
        let note = self.note_of(record);
        let hot = ui.ctx().animate_bool_with_time(response.id.with("says"), framed.on && !on_watch, if motion::reduced(ui.ctx()) { 0.0 } else { 0.16 });
        foot(ui, framed.inside, framed.hot, &name, &details, note.as_ref().map(|(words, colour)| (words.as_str(), *colour)));
        framed.lit(ui.painter(), false);
        sign(ui, framed.inside, hot, stands, does, glyph);
        let mut rings = vec![(response.clone(), rect)];
        if let Some((_, response)) = &watch {
            glass_plate(ui.painter(), response.rect, screen::heat(ui, response));
            Glyph::Watch.paint(ui.painter(), response.rect.center(), 0.74, CREAM_BRIGHT);
            rings.push((response.clone(), response.rect.expand(steel::half(screen::weight(ui.ctx())))));
        }

        let tip = if reel.goes_on() { t("Go on with this battle from where it was saved") } else { t("Watch this battle's replay") };
        let tip = if !record.current && record.playable { format!("{tip}\n{}", t(OLDER_REPLAY)) } else { tip.to_string() };
        let why_not = if !ready { t("The game is running. Close it to launch again.") } else { t("Made by an earlier version of the game: it no longer plays") };
        response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(format!("{tip}\n{}", record.path.display())).disabled_tip(why_not);
        if let Some((_, response)) = watch {
            response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Watch this battle's replay")).disabled_tip(why_not);
        }
        (chosen, rings)
    }

    fn battlefield(&self, ui: &Ui, reel: &Reel) -> Option<(&TextureHandle, f32)> {
        self.battlefield_of(ui.ctx(), self.debriefs.map_of(reel.record()).as_deref(), reel.mode())
    }

    /// The picture of the land a battle was fought on, and how far it has come up out of the dark (0 to 1):
    /// in relief, else from above, else (its `map` not known, or not here) of the `way` into the game it was
    /// of.
    pub(super) fn battlefield_of(&self, ctx: &egui::Context, map: Option<&str>, way: Mode) -> Option<(&TextureHandle, f32)> {
        if let Some(map) = map {
            if let Some((picture, since)) = self.stills.picture(map) {
                return Some((picture, posters::come(ctx, since)));
            }
            if self.reliefs.refused() {
                if let Some((_, picture)) = self.way.pictures.iter().find(|(name, _)| name == map) {
                    return Some((picture, 1.0));
                }
                if self.way.loading() {
                    return None;
                }
            } else if !self.stills.missing(map) {
                return None;
            }
        }
        self.way_picture(ctx, way)
    }

    /// Has the wall's battlefields drawn for the install at `root` (each frame of the page), once the
    /// banner has its own picture; not while a game has the graphics card.
    pub(crate) fn want_battlefields(&mut self, ctx: &egui::Context, root: Option<&Path>) {
        if self.reliefs.refused() || self.stage() == Stage::Away {
            return;
        }
        if self.reliefs.last(Place::Banner).is_some() || !self.has_land() && !self.hero.loading() {
            let cache = crate::library::cache_dir(&self.store.dir(), "battles");
            self.stills.want(ctx, root, self.wall_maps(), &self.mods, cache);
        }
        self.stills.poll(ctx, &mut self.reliefs);
    }

    /// Whether every battlefield there will be a picture of is there (for captures).
    pub(crate) fn wall_ready(&self) -> bool {
        self.reliefs.refused() || self.detection.install().is_none() || self.wall_maps().iter().all(|Field { map, .. }| self.stills.picture(map).is_some() || self.stills.missing(map))
    }

    /// What else is to be known before a battle is opened: that it was recorded by another version, or how
    /// the mods it was fought with stand when they are not as they were.
    pub(super) fn note_of(&self, record: &Record) -> Option<(String, Color32)> {
        if !record.playable {
            return None;
        }
        if !record.current {
            return Some((t("EARLIER VERSION").to_string(), WARN));
        }
        let line = ta_ui::record_mods::summary(&battles::mod_check(record, &self.mods)?)?;
        (line.tone != ta_ui::record_mods::Tone::Fine).then(|| (line.text, line.tone.color()))
    }

    /// The ways back into what the player was fighting, each where it applies and the banner has it not:
    /// REMATCH (the skirmish last set up, straight into battle), ALL SAVES AND REPLAYS (the game's own list
    /// of them, to load, watch or delete) and NEXT MISSION (the campaign's, from its briefing); and the
    /// folders, quietly, at the end of their row or on one of their own.
    fn jump_back_in(&mut self, ui: &mut Ui, ready: bool) {
        let shown = self.land.ways.clone();
        let rematch = self.battles.rematch.clone().filter(|_| !shown.iter().any(|way| matches!(way, BattleWay::Rematch(_))));
        let next = self.battles.next_mission.clone().filter(|_| !shown.iter().any(|way| matches!(way, BattleWay::Mission(_))));
        let records = self.battles.save.is_some() || self.battles.replay.is_some();
        ui.add_space(if records { space::M } else { space::S });
        let mut row = None;
        if rematch.is_some() || next.is_some() || records {
            let ways = ui.add_enabled_ui(ready, |ui| ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let mut start: Option<Vec<std::ffi::OsString>> = None;
                let busy = t("The game is running. Close it to launch again.");
                if let Some(rematch) = &rematch {
                    let tip = tf("{map} with {n} players, as you last set it up: straight into battle", &[("map", &rematch.map), ("n", &rematch.players)]);
                    if ui.add(ActionButton::secondary("REMATCH")).hover_tip(tip).disabled_tip(busy).clicked() {
                        start = Some(["--skip-intro", "--rematch"].map(Into::into).to_vec());
                    }
                    ui.label(RichText::new(&rematch.map).color(STEEL));
                    ui.add_space(space::S);
                }
                if records {
                    if ui.add(ActionButton::secondary("ALL SAVES AND REPLAYS")).hover_tip(t("The game's own list of your saved games and replays: load, watch or delete them")).disabled_tip(busy).clicked() {
                        start = Some(["--skip-intro", "--open", "records"].map(Into::into).to_vec());
                    }
                    ui.add_space(space::S);
                }
                // (Last: it is known a second after the others, which it would push from under the pointer.)
                if let Some(next) = &next {
                    let which = RichText::new(tf("{campaign} · mission {n} of {total}", &[("campaign", &next.title), ("n", &(next.index + 1)), ("total", &next.missions)])).color(STEEL);
                    let button = ActionButton::secondary("NEXT MISSION");
                    // (Its words go with it, on a line of their own where they do not fit after the others.)
                    let width = button.width_in(ui) + ui.spacing().item_spacing.x + widgets::galley(ui, which.clone()).size().x;
                    if (rematch.is_some() || records) && ui.available_size_before_wrap().x < width { ui.end_row(); }
                    if ui.add(button).hover_tip(t("The briefing, then the mission")).disabled_tip(busy).clicked() {
                        start = Some(next.briefing());
                    }
                    ui.label(which);
                }
                start
            })).inner;
            row = Some(ways.response.rect);
            if let Some(args) = ways.inner {
                self.push(Action::PlayWith(args));
            }
        }
        let folders = [(n("SAVES"), self.battles.saves_dir.clone()), (n("REPLAYS"), self.battles.replays_dir.clone()), (n("PICTURES"), self.battles.pictures_dir.clone())];
        // (At the end of the row above where there is the room, as wide as they were the frame before.)
        let measured = ui.id().with("folders");
        let wide: f32 = ui.ctx().data(|d| d.get_temp(measured)).unwrap_or(f32::INFINITY);
        let right = ui.max_rect().right();
        let end = row.filter(|row| row.height() < 44.0 && row.right() + 28.0 + wide <= right).map(|row| Rect::from_x_y_ranges(right - wide..=right, row.y_range()));
        let layout = Layout::left_to_right(Align::Center).with_main_wrap(end.is_none());
        let builder = UiBuilder::new().layout(layout).id_salt("folders");
        let mut links = match end {
            Some(end) => ui.new_child(builder.max_rect(end)),
            None => {
                ui.add_space(2.0);
                ui.new_child(builder.max_rect(Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 18.0))))
            }
        };
        links.spacing_mut().item_spacing.x = 16.0;
        links.label(widgets::caption("OPEN"));
        for (label, dir) in &folders {
            if widgets::text_link(&mut links, label).hover_tip(dir.display().to_string()).clicked() {
                self.push(Action::OpenFolder(dir.clone()));
            }
        }
        let used = links.min_rect();
        if end.is_none() {
            ui.allocate_rect(used, Sense::hover());
        }
        // (On one line only: wrapped, they are narrower than they would be. A point less than there was room
        // for is the same: asked again each time, the page would never come to rest.)
        let needs = used.width().ceil();
        if used.height() < 30.0 && (needs > wide || wide - needs >= 2.0) {
            ui.ctx().data_mut(|d| d.insert_temp(measured, needs));
            ui.ctx().request_repaint();
        }
    }
}

/// The last photo the player took, of the battlefield `name`, at `rect`: a press opens it.
fn photo_picture(ui: &mut Ui, name: &str, picture: &TextureHandle, rect: Rect) -> Response {
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("photo"));
    let ui = &mut ui;
    let response = ui.interact(rect, ui.id().with("picture"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{} · {name}", t("LATEST PHOTO"))));
    widgets::reveal_focus(ui, &response);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let framed = Framed::bay(ui, rect, steel::half(screen::weight(ui.ctx())), &response, false);
    framed.show_in(ui, picture, rect, 1.0, framed.light(1.0, 0.94));
    foot(ui, framed.inside, framed.hot, name, &[], None);
    framed.lit(ui.painter(), false);
    sign(ui, framed.inside, framed.hot, (t("LATEST PHOTO"), Some(CREAM)), t("LOOK AT IT"), Glyph::Look);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Your last photo of a battle: press to open it"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn record(path: &str, title: &str, minutes: u64) -> Record {
        Record { path: path.into(), title: title.into(), length: 754, when: SystemTime::UNIX_EPOCH + Duration::from_secs(60 * minutes), autosave: path.contains("autosave"), playable: true, current: true, mods: None }
    }

    fn fought(battle: &str, map: &str, mode: MatchMode, won: Option<bool>) -> Fought {
        Fought { battle: battle.into(), map: Some(map.into()), mode: Some(mode), won }
    }

    /// Every picture is on the wall, none over another, none past its edges, the photo with them, and each
    /// row as wide as the wall; the newest battle is never the smallest. Those left out are there with `all`.
    #[test]
    fn the_wall_holds_every_picture() {
        for width in [300.0, 404.0, 656.0, 815.0, 1296.0, 1900.0f32] {
            for battles in 1..=12usize {
                for photo in [false, true] {
                    let short = wall(width, battles, photo, false);
                    for all in [false, true] {
                        let wall = wall(width, battles, photo, all);
                        let told = format!("{battles} battles, photo {photo}, all {all}, {width} wide: {wall:?}");
                        assert!(!wall.battles.is_empty() && wall.battles.len() <= battles, "{told}");
                        assert!(!all || wall.battles.len() == battles, "{told}");
                        assert_eq!(wall.battles[..short.battles.len()], short.battles[..], "{told}");
                        assert_eq!(wall.photo.is_some(), photo, "{told}");
                        let pictures: Vec<Rect> = wall.battles.iter().copied().chain(wall.photo).collect();
                        for (k, a) in pictures.iter().enumerate() {
                            assert!(a.min.x >= -0.01 && a.max.x <= width + 0.01 && a.min.y >= 0.0 && a.max.y <= wall.height + 0.01, "{told}");
                            assert!(a.width() >= 120.0 && a.height() >= ROW.0, "{told}");
                            for b in &pictures[..k] {
                                let apart = (a.min.x - b.max.x).max(b.min.x - a.max.x).max((a.min.y - b.max.y).max(b.min.y - a.max.y));
                                assert!(apart >= GAP - 0.01, "{a:?} on {b:?}: {told}");
                            }
                        }
                        let widest = wall.battles.iter().map(|at| at.width()).fold(0.0, f32::max);
                        assert!(wall.battles[0].width() >= widest - 0.01, "{told}");
                        // (To the edge in the first row, whatever is in it.)
                        let right = pictures.iter().filter(|at| at.min.y == 0.0).map(|at| at.max.x).fold(0.0, f32::max);
                        assert!((right - width).abs() < 0.1, "{told}");
                    }
                    // (Two rows at the most, each no taller than a row is or, where they are wide, seven tenths of a
                    // picture's width.)
                    let column = width / ((width + GAP) / (NARROWEST + GAP)).floor().clamp(2.0, MOST as f32);
                    assert!(short.height <= 2.0 * ROW.1.max(column * 0.7).round() + GAP, "{short:?}");
                }
            }
        }
    }

    /// A battle is on the wall once, its replay with the newest saved game of it; one fought to its end has
    /// nothing left to go on with, and says how it came out. The newest first.
    #[test]
    fn a_battle_is_on_the_wall_once() {
        let (autosave, first, older) = (record("saves/autosave.tasav", "Metal Heck — 3 players", 90), record("saves/first.tasav", "Metal Heck — 3 players", 60), record("saves/older.tasav", "Coast To Coast — 2 players", 30));
        let (same, won, lost, unknown) = (record("replays/same.tarep", "Metal Heck — 3 players", 91), record("replays/won.tarep", "Coast To Coast — 2 players", 40), record("replays/lost.tarep", "The Hydra Gambit", 20), record("replays/old.tarep", "Gods of War — 4 players", 10));
        let mut battles = Battles::default();
        (battles.save, battles.older_saves) = (Some(autosave.clone()), vec![first.clone(), older.clone()]);
        (battles.replay, battles.older_replays) = (Some(same.clone()), vec![won.clone(), lost.clone(), unknown.clone()]);
        let mut debriefs = Debriefs::default();
        debriefs.set_over(&[older.path.as_path()]);
        debriefs.set_fought(&autosave.path, fought("a", "Metal Heck", MatchMode::Skirmish, None));
        debriefs.set_fought(&first.path, fought("a", "Metal Heck", MatchMode::Skirmish, None));
        debriefs.set_fought(&older.path, fought("b", "Coast To Coast", MatchMode::Skirmish, Some(true)));
        debriefs.set_fought(&same.path, fought("a", "Metal Heck", MatchMode::Skirmish, None));
        debriefs.set_fought(&won.path, fought("b", "Coast To Coast", MatchMode::Skirmish, Some(true)));
        debriefs.set_fought(&lost.path, fought("c", "AC05", MatchMode::Campaign, Some(false)));
        let reels = reels(&battles, &debriefs);
        let told: Vec<(Option<&Path>, Option<&Path>, &str)> = reels.iter().map(|reel| (reel.save.as_ref().map(|r| r.path.as_path()), reel.replay.as_ref().map(|r| r.path.as_path()), reel.stands().0)).collect();
        assert_eq!(told, [
            (Some(autosave.path.as_path()), Some(same.path.as_path()), "AUTOSAVE"),
            (Some(first.path.as_path()), None, "SAVED GAME"),
            (None, Some(won.path.as_path()), "VICTORY"),
            (None, Some(lost.path.as_path()), "DEFEAT"),
            (None, Some(unknown.path.as_path()), "REPLAY"),
        ]);
        // What they say: the map, or the mission by its name; how many fought, or what kind of battle it was.
        let words = |k: usize| { let (name, details) = reels[k].words(); (name, details[0].clone(), details.len()) };
        // (Each its own age: a day begins between two of them once every day.)
        let days = |k: usize| battles::age(reels[k].record().when);
        assert_eq!(words(0), ("Metal Heck".into(), format!("3 players · 12:34 · {}", days(0)), 3));
        assert_eq!(words(3), ("The Hydra Gambit".into(), format!("Campaign · 12:34 · {}", days(3)), 3));
        assert_eq!((reels[3].mode(), reels[4].mode()), (Mode::Campaign, Mode::Skirmish));
        assert_eq!((debriefs.map_of(&lost).as_deref(), debriefs.map_of(&unknown).as_deref()), (Some("AC05"), Some("Gods of War")));
    }

    /// The battle to go on with is on the wall however many have been fought since.
    #[test]
    fn the_way_on_is_always_there() {
        let played = |k: u64| Reel { save: None, replay: Some(record(&format!("replays/{k}.tarep"), "Coast To Coast — 2 players", 100 - k)), fought: None };
        let mut reels: Vec<Reel> = (0..5).map(played).collect();
        reels.push(Reel { save: Some(record("saves/autosave.tasav", "Metal Heck — 3 players", 1)), replay: None, fought: None });
        let at = |reels: &[Reel]| reels.iter().position(Reel::goes_on);
        assert_eq!(at(&with_the_way_on(reels.clone(), 4)), Some(3));
        assert_eq!(at(&with_the_way_on(reels.clone(), 6)), Some(5), "in its place when all are shown");
        // (One that no longer plays is nothing to go on with.)
        reels[5].save.as_mut().unwrap().playable = false;
        assert_eq!(at(&with_the_way_on(reels, 4)), Some(5));
    }

    #[test]
    fn a_photo_goes_by_its_battlefield() {
        for (file, name) in [("Sapphire Reach 001.png", "Sapphire Reach"), ("coast_to_coast_12.jpg", "coast_to_coast"), ("Area 51.png", "Area"), ("20261223.png", "20261223")] {
            assert_eq!(photographed(Path::new(file)), name);
        }
    }
}
