//! The Mods library as a hangar: each mod has a bay of it (`bay.rs`), where the army that stands for it
//! (`crate::mod_faces`) waits in the dark while it is off, and in the light of its own lamps while it is on:
//! they come on as its switch is thrown. A mod with a picture of its own, or the catalogue's, has that in the
//! bay's place, in the same light. The library's cards, the large picture of the mod chosen, the list's rows
//! and the load order's all show the same bay.

use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{Color32, CornerRadius, Id, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::bay::{Bay, Lights};
use super::{getmods, lathe};
use super::posters::{self, Framed};
use crate::app::{Action, LauncherApp};
use crate::library::menu::Icon as MenuIcon;
use crate::mod_faces::{Colours, Stands};
use crate::mod_library::{self, Item};
use crate::theme::*;
use crate::widgets::{self, Glyph};

/// How far over a card's foot the middle of its words is (and of what stands at their right).
const WORDS: f32 = 29.0;
/// How tall the strip is that the chosen mod's name has under its picture.
const PLINTH: f32 = 54.0;
/// How large the button of what else can be done with it is.
const MORE: Vec2 = vec2(34.0, 24.0);

/// How a mod's picture is looked at.
pub(super) struct Seen {
    /// What of its frame is clear of words: where whoever stands there is to be seen.
    pub room: Rect,
    /// The chosen mod's, large; else a card's or a row's.
    pub large: bool,
    /// The pointer (or the keys) are on it; how far it has come forward for that (0 to 1), and where on it
    /// the pointer is (each axis -1 to 1).
    pub on: bool,
    pub near: f32,
    pub lean: Vec2,
    /// How many are before it on the page: as that is first opened, their lights come on before its own.
    pub turn: usize,
    /// So far lit (0 to 1), whether the mod is on or not: a mod set's card, lit as one.
    pub lit: Option<f32>,
    /// Something else stands where its mark would.
    pub unmarked: bool,
}

impl Seen {
    /// A small one, in a row: nothing of it moves.
    pub(super) fn small(frame: Rect, turn: usize) -> Seen {
        Seen { room: frame.shrink2(frame.size() * vec2(0.05, 0.08)), large: false, on: false, near: 0.0, lean: Vec2::ZERO, turn, lit: None, unmarked: false }
    }
}

/// What a mod's picture showed.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    /// It has a gameplay preview; that plays (or is read to play), and has a frame up.
    pub preview: bool,
    pub playing: bool,
    pub moving: bool,
}

impl LauncherApp {
    /// A mod's picture in `frame`: its gameplay preview while it plays (the chosen mod's as it shows, a
    /// card's once the pointer has rested on it; never while motion is held), its own picture, else its bay
    /// with who stands for it; the catalogue's picture where nobody does (one that is not installed), or its
    /// mark. In the dark while it is off.
    pub(super) fn mod_picture(&self, ui: &Ui, frame: Rect, item: &Item, seen: &Seen) -> Shown {
        // (Nothing here reaches past the frame but a mark's light. A clip of its own for each picture would be
        // a drawing of its own for each, and what is over it another.)
        let (ctx, painter) = (ui.ctx(), ui.painter());
        let own = self.mods.get(&item.id).map(|entry| &entry.info);
        let mut media = self.mod_media.borrow_mut();
        let banner = own.and_then(|info| media.banner(info));
        let icon = own.and_then(|info| media.icon(info));
        // (Large, a mod's own picture shows whole: its lettering is never cut.)
        let bundled = item.catalogue.is_some_and(|entry| entry.bundled_image().is_some());
        let whole = seen.large && (banner.is_some() || bundled);
        let preview = own.filter(|info| media.has_preview(info));
        let (reduced, held) = (motion::reduced(ctx), motion::held(ctx));
        let choice = self.preview_choice.as_ref().filter(|(id, _)| *id == item.id).map(|(_, play)| *play);
        let playing = preview.is_some() && !held && if seen.large {
            if reduced { choice == Some(true) } else { choice != Some(false) }
        } else {
            !reduced && media.resting(ctx, &item.id, seen.on)
        };
        let moving = if playing { preview.and_then(|info| media.preview(ctx, info)) } else { None };
        drop(media);

        let on = item.installed && self.config.mods.enabled.contains(&item.id);
        let lights = seen.lit.map_or_else(|| self.hangar.lights(ctx, &item.id, on, seen.turn), |lit| Lights { lamps: lit, floods: lit });
        let shown = Shown { preview: preview.is_some(), playing, moving: moving.is_some() };
        // (A picture has its words under it where it shows whole; else it fills the frame.)
        let place = if whole { Rect::from_min_max(frame.min, pos2(frame.max.x, seen.room.max.y)) } else { frame };
        let light = |lights: Lights| {
            let lit = 0.5 * (lights.lamps + lights.floods);
            let rest = if item.installed { motion::lerp(0.26, 0.94, lit) } else { 0.66 };
            super::bay::in_light(motion::lerp(rest, 1.0, 0.5 * seen.near))
        };
        if let Some((texture, next)) = moving {
            getmods::paint_picture(painter, place, seen.room, &texture, whole, Vec2::ZERO, 0.0, Color32::WHITE);
            let next = Duration::from_secs_f32(next.max(0.01));
            // (Asked for with motion reduced, it plays though idle animations hold still.)
            if reduced { ctx.request_repaint_after(next); } else { motion::next_frame(ctx, next); }
            return shown;
        }
        let stands = if item.installed && banner.is_none() { self.mod_faces.borrow_mut().stands(&item.id, seen.large) } else { Stands::Nobody };
        let picture = banner.or_else(|| item.catalogue.filter(|_| matches!(stands, Stands::Nobody)).and_then(|entry| self.media.pictures.get(entry.id)).cloned());
        if let Some(texture) = picture {
            getmods::paint_picture(painter, place, seen.room, &texture, whole, seen.lean, seen.near, light(lights));
            return shown;
        }
        let face = match &stands { Stands::There(face) => Some(face), _ => None };
        if let Some(land) = face.filter(|face| !face.cut) {
            painter.rect_filled(frame, 0.0, INSET);
            let come = posters::come(ctx, land.since);
            getmods::paint_picture(painter, frame, seen.room, &land.picture, false, seen.lean, seen.near, light(lights).gamma_multiply(come));
            return shown;
        }
        // (Pointed at, a dark bay's lights glimmer: something stands there.)
        let hue = Colours::of(&item.id, own.map_or("", |info| &info.manifest.theme.look.accent)).hue;
        // (One that is still empty is kept lit a little, for whoever is to come; the chosen one's more, to be
        // looked at.)
        let glimmer = if item.installed && !seen.large { 0.36 * seen.near } else { (if seen.large { 0.24 } else { 0.16 }) + 0.30 * seen.near };
        let lights = Lights { lamps: lights.lamps.max(glimmer), floods: lights.floods.max(glimmer) };
        self.hangar.paint(painter, frame, seen.room, &Bay { face, hue, lights, lean: seen.lean, near: seen.near });
        if matches!(stands, Stands::Nobody) && !seen.unmarked {
            let plate = getmods::Plate { name: &item.name, kind: item.kind(&self.mods), icon: icon.as_ref() };
            let side = (seen.room.height() * 0.84).min(seen.room.width() * 0.5).clamp(18.0, 132.0) * (1.0 + 0.05 * seen.near);
            let lit = if item.installed { 0.3 + 0.7 * lights.lamps } else { 0.8 + 0.2 * seen.near };
            getmods::paint_mark(&painter.with_clip_rect(ui.clip_rect().intersect(frame)), seen.room.center(), side, &plate, hue, lit);
        }
        shown
    }

    /// Over a mod's picture in `frame`, seen down to `foot`: what is still to come of it, while an install of
    /// it is under way; and its light as it is in, `fresh` seconds ago.
    pub(super) fn mod_coming(&self, ui: &Ui, frame: Rect, foot: f32, id: &str, fresh: Option<f32>) {
        if let Some(stage) = self.installer.stages.get(id).filter(|stage| stage.active()) {
            let share = getmods::share(stage, self.installer.own(id));
            // (One that waits its turn, or is being given up, is not worked on.)
            lathe::over(ui, frame, foot, share.unwrap_or(0.0), share.is_some_and(|share| share > 0.0));
        } else if let Some(age) = fresh {
            lathe::whole(ui, frame, age);
        }
    }

    /// What a card has over its picture: a Supreme Commander import's kind and a mod's computer players at
    /// its upper left (not in the hidden view, whose way back is there), a mark in the corner where a preview
    /// plays once the pointer rests on it.
    pub(super) fn mod_marks(&self, ui: &Ui, frame: Rect, item: &Item, shown: Shown) {
        if !self.mod_library.hidden_view {
            let computers = mod_library::computer_players(&self.mods, &item.id);
            let tab = self.mods.get(&item.id).and_then(|entry| crate::supcom::import_tab(&entry.info.manifest));
            let label = match tab {
                Some(tab) => Some(tab.label()),
                // (One of computer players alone says it in its words.)
                None if computers > 0 && item.kind(&self.mods) != mod_library::Kind::ComputerPlayer => Some(mod_library::computer_players_word(computers)),
                None => None,
            };
            if let Some(label) = label { crate::library::tag(ui, frame.left_top() + vec2(8.0, 15.0), frame.width() - 16.0, label); }
        }
        if shown.preview && !shown.moving {
            let centre = pos2(frame.right() - 18.0, frame.top() + 18.0);
            ui.painter().circle(centre, 10.5, Color32::from_black_alpha(165), Stroke::new(1.0, STEEL_DIM));
            widgets::paint_glyph(ui.painter(), Glyph::Play, centre + vec2(1.0, 0.0), 0.58, TEXT_BRIGHT);
        }
    }

    /// The chosen mod's picture, large, in `frame`: its name along the foot under it, who made it, and at
    /// the top how it fared (its review, or this copy's check). What the player asked of its preview by the
    /// button on it: play it (true), or stop it.
    pub(super) fn mod_stage(&self, ui: &mut Ui, frame: Rect, item: &Item, by: &str) -> Option<bool> {
        let ctx = ui.ctx().clone();
        let id = Id::new(("mod_stage", &item.id));
        let response = ui.interact(frame, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, if by.is_empty() { item.name.clone() } else { format!("{}, {by}", item.name) }));
        let foot = frame.max.y - PLINTH;
        let over = response.hovered();
        // (It comes up out of the dark as it is chosen, from a step farther off.)
        let since = chosen_since(&ctx, &item.id);
        let come = if motion::reduced(&ctx) { 1.0 } else { motion::out_cubic(motion::progress(ctx.input(|i| i.time), since, 0.4)) };
        if come < 1.0 { ctx.request_repaint(); }
        let near = ctx.animate_bool_with_time(id.with("near"), over, if motion::reduced(&ctx) { 0.0 } else { 0.35 });
        let lean = if motion::reduced(&ctx) { Vec2::ZERO } else { posters::leaning(ui, &response, frame, over) };
        let room = Rect::from_min_max(frame.min + vec2(14.0, 30.0), pos2(frame.max.x - 14.0, foot - 2.0));
        let room = if self.mods.get(&item.id).is_some() { room } else { room.shrink2(vec2(0.0, 4.0)) };
        let shown = self.mod_picture(ui, frame, item, &Seen { room, large: true, on: over, near: motion::smooth(near) - 0.8 * (1.0 - come), lean, turn: 0, lit: None, unmarked: false });
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
        painter.rect_filled(frame, 0.0, Color32::from_black_alpha((215.0 * (1.0 - come)) as u8));
        painter.add(posters::foot_shade(frame, foot + 4.0));
        self.mod_coming(ui, frame, foot, &item.id, None);
        let (label, colour) = self.fit_badge(item);
        getmods::badge(ui, &painter, frame.left_top() + vec2(10.0, 10.0), t(label), colour, egui::Align2::LEFT_TOP);

        // Its icon, where it has one, and its name, as large as fits.
        let mut left = frame.min.x + 14.0;
        let icon = self.mods.get(&item.id).and_then(|entry| self.mod_media.borrow_mut().icon(&entry.info));
        if let Some(icon) = icon {
            let at = Rect::from_min_size(pos2(left, foot + 7.0), vec2(38.0, 38.0));
            painter.rect_filled(at.expand(1.0), CornerRadius::same(4), INSET);
            painter.add(egui::Shape::Rect(egui::epaint::RectShape::filled(at, CornerRadius::same(3), Color32::WHITE).with_texture(icon.id(), getmods::square_uv(&icon))));
            left += 48.0;
        }
        let room = (frame.max.x - 14.0 - left).max(1.0);
        let name = item.name.to_uppercase();
        let name = widgets::fitted_galley(ui, |size| RichText::new(&name).font(display(size)).color(TEXT_BRIGHT).extra_letter_spacing(ta_ui::i18n::tracking(1.0)), 27.0, room, 0.56);
        let line = line(ui, RichText::new(by).font(strong(12.0)).color(AMBER).extra_letter_spacing(ta_ui::i18n::tracking(0.5)), room);
        let words = name.size().y + if by.is_empty() { 0.0 } else { line.size().y };
        let top = foot + (PLINTH - words) * 0.5 - 1.0;
        // (Its words come in from the side a moment after it.)
        let slide = -14.0 * (1.0 - come);
        let mut painter = painter;
        painter.multiply_opacity(come);
        metal::embossed(&painter, pos2(left + slide, top), name.clone(), TEXT_BRIGHT);
        if !by.is_empty() { painter.galley(pos2(left + slide * 0.6, top + name.size().y), line, AMBER); }

        // What else can be done with it, in its corner. (Laid over the picture: what follows goes under that,
        // not under the button.)
        let corner = Rect::from_min_size(pos2(frame.max.x - 10.0 - MORE.x, frame.min.y + 10.0), MORE);
        let mut corner = ui.new_child(egui::UiBuilder::new().id_salt("mod_stage_more").max_rect(corner));
        crate::library::head::more_menu(&mut corner, super::mods::mod_menu_id(), &item.id, &item.name, MORE, t("What else can be done with it"));

        // Its preview: a button to stop it as it plays (or is read to play), or to play it.
        if !shown.preview || motion::held(&ctx) { return None; }
        let (glyph, label) = if shown.playing { (Glyph::Stop, n("STOP PREVIEW")) } else { (Glyph::Play, n("PLAY PREVIEW")) };
        let place = Rect::from_min_max(frame.min, pos2(frame.max.x, foot + 4.0));
        super::mods::banner_button(ui, &ui.painter().with_clip_rect(ui.clip_rect().intersect(frame)), place, Id::new(("mod_preview_button", &item.id)), glyph, label).clicked().then_some(!shown.playing)
    }
}

/// How tall the chosen mod's picture stands `width` wide, its name under it, in a pane `height` tall: a
/// picture twice as wide as it is high, as a mod's own are made, less where that would leave its words too
/// little; never a mere strip.
pub(super) fn stage_height(width: f32, height: f32) -> f32 {
    ((width * 0.5).min(height * 0.52 - PLINTH).max(width * 0.3).max(84.0) + PLINTH).round()
}

/// Since when the mod `id` has been the one on the stage (egui's time).
fn chosen_since(ctx: &egui::Context, id: &str) -> f64 {
    let (key, now) = (Id::new("mod_stage_since"), ctx.input(|i| i.time));
    ctx.data_mut(|data| {
        let was = data.get_temp::<(String, f64)>(key);
        match was {
            Some((on, since)) if on == id => since,
            // (The first since the launcher opened is there.)
            other => {
                let since = if other.is_some() { now } else { f64::NEG_INFINITY };
                data.insert_temp(key, (id.to_string(), since));
                since
            }
        }
    })
}

fn line(ui: &Ui, text: RichText, room: f32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), room.max(1.0), TextStyle::Body)
}

/// A mod's card: its name and a line under it, along the foot of its picture.
pub(super) struct WallCard<'a> {
    pub name: &'a str,
    /// The line, its parts (a dot between them) by what they are worth.
    pub line: &'a str,
    pub ink: Color32,
    pub spoken: &'a str,
    pub chosen: bool,
    /// Whether it is on: its name is lit.
    pub on: bool,
    /// What is kept clear at the right of its words, for its switch or what it takes to get it.
    pub room: f32,
    pub turn: usize,
}

/// A card at `rect`: `picture` paints what is in it. Its response, and where it stands (it rises under the
/// pointer), for what lies on it.
pub(super) fn card(ui: &mut Ui, id: Id, rect: Rect, card: &WallCard<'_>, picture: impl FnOnce(&Ui, Rect, &Seen)) -> (Response, Rect) {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), card.chosen, card.spoken));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !card.chosen { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    if !ui.is_rect_visible(rect) { return (response, rect); }
    let framed = Framed::stand(ui, rect, &response, ui.rect_contains_pointer(rect));
    let inside = framed.inside;
    let room = inside.width() - 20.0 - card.room;
    let name = widgets::fitted_galley(ui, |size| RichText::new(card.name).font(strong(size)), 14.5, room, 0.86);
    let detail = |words: &str| line(ui, RichText::new(words).font(body(11.5)).color(card.ink), room);
    // (What there is no room for is left out part by part, the last first, before a word is cut short.)
    let (mut words, mut detail_line) = (card.line, detail(card.line));
    while detail_line.elided && let Some((kept, _)) = words.rsplit_once(" · ") { (words, detail_line) = (kept, detail(kept)); }
    // (And the one that is left is a little smaller before that.)
    let detail = if detail_line.elided { widgets::fitted_galley(ui, |size| RichText::new(words).font(body(size)).color(card.ink), 11.5, room, 0.84) } else { detail_line };
    let words = name.size().y + 1.0 + detail.size().y;
    let top = rect_foot(framed.at) - words * 0.5;
    let lean = if motion::reduced(ui.ctx()) { Vec2::ZERO } else { posters::leaning(ui, &response, inside, framed.on) };
    let seen = Seen { room: Rect::from_min_max(inside.min + vec2(9.0, 8.0), pos2(inside.max.x - 9.0, top - 6.0)), large: false, on: framed.on, near: motion::smooth(framed.hot), lean, turn: card.turn, lit: None, unmarked: false };
    picture(ui, inside, &seen);
    ui.painter().add(shade(inside, top));
    let brass = framed.frame(ui, &response, card.chosen);
    let at = pos2(inside.min.x + 10.0, top);
    let painter = ui.painter();
    let ink = if card.chosen { AMBER_BRIGHT } else if card.on { TEXT_BRIGHT } else { TEXT.lerp_to_gamma(TEXT_BRIGHT, brass) };
    painter.galley_with_override_text_color(at + vec2(1.0, 1.0), name.clone(), Color32::from_black_alpha(220));
    painter.galley_with_override_text_color(at, name.clone(), ink);
    painter.galley_with_override_text_color(at + vec2(1.0, name.size().y + 2.0), detail.clone(), Color32::from_black_alpha(200));
    painter.galley(at + vec2(0.0, name.size().y + 1.0), detail, card.ink);
    widgets::focus_ring(ui, &response, framed.at);
    (response.on_hover_cursor(egui::CursorIcon::PointingHand), framed.at)
}

/// Where the middle of the words of a card at `at` is, down the page.
fn rect_foot(at: Rect) -> f32 { at.max.y - WORDS }

/// Where on a card at `at` its switch stands, its middle: `wide` across, right of its words.
pub(super) fn card_control(at: Rect, wide: f32) -> egui::Pos2 { pos2(at.right() - 13.0 - wide * 0.5, rect_foot(at)) }

/// The middle of what is seen of the picture on a card at `at`, over its words.
pub(super) fn card_middle(at: Rect) -> egui::Pos2 { pos2(at.center().x, (at.min.y + rect_foot(at) - 20.0) * 0.5) }

/// What gets a mod that is not installed, on a button at the right of its card's words: how much it downloads;
/// an arrow out, to its creators' website, where only they hand it out; a cross while it is on its way.
pub(super) struct ToGet {
    way: Way,
    words: Option<std::sync::Arc<egui::Galley>>,
    pub wide: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Way { Download, Website, Cancel }

impl ToGet {
    /// `under_way`: an install of it is.
    pub(super) fn of(ui: &Ui, item: &Item, under_way: bool) -> Option<ToGet> {
        let entry = item.catalogue?;
        let file = entry.file.filter(|file| file.can_download());
        let way = if under_way { Way::Cancel } else if file.is_some() { Way::Download } else { Way::Website };
        let words = file.filter(|_| !under_way).map(|file| widgets::galley(ui, RichText::new(getmods::megabytes(file.bytes)).font(strong(11.5)).color(Color32::PLACEHOLDER)));
        let wide = words.as_ref().map_or(26.0, |words| words.size().x + 31.0).ceil();
        Some(ToGet { way, words, wide })
    }

    /// The button, on the card at `at`: whether it was pressed. `wait`: why nothing is downloaded now, if so.
    pub(super) fn button(&self, ui: &mut Ui, at: Rect, item: &Item, wait: Option<&str>) -> bool {
        let rect = Rect::from_center_size(card_control(at, self.wide), vec2(self.wide, 24.0)).round_ui();
        let why = wait.filter(|_| self.way == Way::Download);
        let response = ui.interact(rect, Id::new(("mod_get", &item.id)), if why.is_none() { Sense::click() } else { Sense::hover() });
        let entry = item.catalogue;
        let size = entry.and_then(|entry| entry.file).map(|file| getmods::megabytes(file.bytes)).unwrap_or_default();
        let name = match self.way { Way::Download => tf("GET · {size}", &[("size", &size)]), Way::Website => t("WEBSITE ↗").trim_end_matches('↗').trim_end().to_string(), Way::Cancel => t("Cancel").to_string() };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, why.is_none(), format!("{name}: {}", item.name)));
        widgets::reveal_focus(ui, &response);
        if ui.is_rect_visible(rect) {
            let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), why.is_none() && (response.hovered() || response.has_focus()), if motion::reduced(ui.ctx()) { 0.0 } else { 0.12 });
            let down = response.is_pointer_button_down_on();
            let painter = ui.painter();
            // (A dark plate till it is pointed at, then the brass of what is there to be pressed.)
            painter.rect_filled(rect, 3.0, Color32::from_black_alpha(150));
            painter.rect_stroke(rect, 3.0, Stroke::new(1.0, STEEL_DIM.gamma_multiply(0.9)), StrokeKind::Inside);
            let brass = metal::Slab::Brass;
            if hot > 0.5 { painter.add(metal::slab(ui.ctx(), rect.shrink(1.0), brass, hot, down)); }
            let ink = if hot > 0.5 { brass.text(hot) } else if why.is_some() { STEEL_DIM } else { TEXT };
            let middle = rect.center() + vec2(0.0, if down { 1.0 } else { 0.0 });
            let icon = match self.way { Way::Download => MenuIcon::Download, Way::Website => MenuIcon::Web, Way::Cancel => MenuIcon::Cancel };
            let mark = if self.words.is_some() { pos2(rect.left() + 13.0, middle.y) } else { middle };
            crate::library::menu::paint_icon(painter, icon, mark, ink);
            if let Some(words) = &self.words { painter.galley_with_override_text_color(pos2(rect.left() + 23.0, middle.y - words.size().y * 0.5).round_ui(), words.clone(), ink); }
            widgets::focus_ring(ui, &response, rect);
        }
        let response = match (why, self.way, entry) {
            (Some(why), ..) => { response.hover_tip(why); return false; }
            (_, Way::Download, Some(entry)) => response.hover_tip(tf("Download {file} from {source} and install it", &[("file", &entry.file.map_or(entry.name, |file| file.name)), ("source", &entry.source_name())])),
            (_, Way::Website, Some(entry)) => response.hover_tip(entry.page()),
            _ => response.hover_tip(t("Cancel")),
        };
        response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// What it does.
    pub(super) fn action(&self, item: &Item) -> Option<Action> {
        let entry = item.catalogue?;
        Some(match self.way { Way::Download => Action::GetMod(entry.id), Way::Website => Action::OpenUrl(entry.page()), Way::Cancel => Action::CancelInstall(entry.id.into()) })
    }
}

/// The shade a card's words stand on, whole from `top` down: hardly any of it above them, where those pictured
/// have their feet.
fn shade(rect: Rect, top: f32) -> egui::Shape {
    const RISE: f32 = 16.0;
    let mut mesh = egui::Mesh::default();
    let stops = [(top - RISE, 0.0), (top - RISE * 0.5, 0.34), (top, 0.80), (top + 6.0, 0.90), (rect.max.y, 0.95)];
    for (k, (y, share)) in stops.into_iter().enumerate() {
        let colour = Color32::from_rgba_unmultiplied(6, 7, 10, (255.0 * share) as u8);
        mesh.colored_vertex(pos2(rect.min.x, y.max(rect.min.y)), colour);
        mesh.colored_vertex(pos2(rect.max.x, y.max(rect.min.y)), colour);
        if k > 0 {
            let a = 2 * (k as u32 - 1);
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    egui::Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Shape};

    fn words(shape: &Shape, into: &mut Vec<String>) {
        match shape {
            Shape::Text(text) => into.push(text.galley.rows.iter().flat_map(|row| row.glyphs.iter().map(|glyph| glyph.chr)).collect()),
            Shape::Vec(shapes) => for shape in shapes { words(shape, into); },
            _ => {}
        }
    }

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))), events, ..Default::default() }
    }

    /// What a card has no room to say is left out part by part, the last first, before a word is cut:
    /// only its first part, where even that is too long, ends in "…".
    #[test]
    fn a_cards_line_gives_up_its_last_parts_first() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let parts = ["by Ostrava Works", "by Ostrava Works · 11 units", "by Ostrava Works · 11 units · 2.4"];
        let mut seen: Vec<String> = Vec::new();
        for step in 0..60 {
            let wide = 300.0 - step as f32 * 4.0;
            let mut output = ctx.run_ui(input(Vec::new()), |ui| {
                let shown = WallCard { name: "Frontier", line: parts[2], ink: STEEL, spoken: "", chosen: false, on: true, room: 0.0, turn: 0 };
                card(ui, Id::new("card"), Rect::from_min_size(pos2(10.0, 10.0), vec2(wide, 110.0)), &shown, |_, _, _| {});
            });
            output.textures_delta.clear();
            let mut found = Vec::new();
            for shape in &output.shapes { words(&shape.shape, &mut found); }
            let line = found.into_iter().find(|words| words.starts_with("by") || words == "…").expect("its line");
            if seen.last() != Some(&line) { seen.push(line); }
        }
        assert_eq!(seen[..3], [parts[2], parts[1], parts[0]], "a part at a time, from the last");
        assert!(seen[3..].iter().all(|line| line.ends_with('…') && !line.contains('·')), "then only who made it, cut: {seen:?}");
    }

    /// The button on a card that is not installed: a click downloads the mod, or gives up its download, or
    /// opens the page of one only its creators hand out; nothing where downloads wait.
    #[test]
    fn a_card_gets_its_mod() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let none = crate::modlist::ModList::scan(Vec::new(), &[]);
        let item = |id: &str| Item::of(&none, id).expect("in the catalogue");
        let at = Rect::from_min_size(pos2(20.0, 20.0), vec2(220.0, 110.0));
        let press = |item: &Item, under_way: bool, wait: Option<&str>| {
            // (Where it stands goes by how wide its words are.)
            let mut wide = 0.0;
            ctx.run_ui(input(Vec::new()), |ui| wide = ToGet::of(ui, item, under_way).unwrap().wide).drop_without_applying_deltas();
            let spot = card_control(at, wide);
            let button = |pressed| egui::Event::PointerButton { pos: spot, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let mut got = None;
            for events in [vec![egui::Event::PointerMoved(spot)], vec![button(true)], vec![button(false)]] {
                ctx.run_ui(input(events), |ui| {
                    let get = ToGet::of(ui, item, under_way).unwrap();
                    if get.button(ui, at, item, wait) { got = get.action(item); }
                }).drop_without_applying_deltas();
            }
            got
        };
        assert!(matches!(press(&item("totalmayhem"), false, None), Some(Action::GetMod("totalmayhem"))));
        assert!(matches!(press(&item("totalmayhem"), true, None), Some(Action::CancelInstall(id)) if id == "totalmayhem"));
        assert!(press(&item("totalmayhem"), false, Some("The launcher is offline.")).is_none(), "nothing while downloads wait");
        assert!(matches!(press(&item("finalfrontier"), false, Some("The launcher is offline.")), Some(Action::OpenUrl(url)) if url.starts_with("http")), "its page all the same");
    }
}
