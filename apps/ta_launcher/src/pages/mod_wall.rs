//! The Mods library as a hangar: each mod has a bay of it (`bay.rs`), where the army that stands for it
//! (`crate::mod_faces`) waits in the dark while it is off, and in the light of its own lamps while it is on:
//! they come on as its switch is thrown. A mod with a picture of its own, or the catalogue's, has that in the
//! bay's place, in the same light. The library's rows and its cards, the large picture of the mod chosen and
//! the load order's rows all show the same bay.

use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::text::LayoutJob;
use egui::{Color32, Id, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t, tf, upper_name};
use ta_ui::rows::{Row, Rows, Under};
use ta_ui::steel::Lamp;
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion, steel};

use super::bay::{Bay, Lights};
use super::{getmods, lathe, posters};
use crate::app::{Action, LauncherApp};
use crate::library::menu::Icon as MenuIcon;
use crate::library::screen::{by, heat, level_with, lettered, standing_on, wash, weight};
use crate::library::{self};
use crate::mod_faces::{Colours, Stands};
use crate::mod_library::{self, Item};
use crate::theme::*;
use crate::widgets::{self, Glyph};

/// How large the button of what else can be done with it is.
const MORE: Vec2 = vec2(34.0, 24.0);

/// How a mod's picture is looked at.
pub(super) struct Seen {
    /// What of its frame is clear of words: where whoever stands there is to be seen.
    pub room: Rect,
    /// The chosen mod's, large; else a card's or a row's.
    pub large: bool,
    /// The pointer (or the keys) are on it, and how far it has lit up for that (0 to 1).
    pub on: bool,
    pub hot: f32,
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
        Seen { room: frame.shrink2(frame.size() * vec2(0.05, 0.08)), large: false, on: false, hot: 0.0, turn, lit: None, unmarked: false }
    }

    /// [`small`](Self::small), as the pointer or the keys on `response` have it, `lit` for them so far (0 to 1).
    fn looked_at(frame: Rect, response: &Response, lit: f32, turn: usize) -> Seen {
        Seen { on: response.hovered() || response.has_focus(), hot: motion::smooth(lit), ..Seen::small(frame, turn) }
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
            super::bay::in_light(motion::lerp(rest, 1.0, 0.5 * seen.hot))
        };
        if let Some((texture, next)) = moving {
            getmods::paint_picture(painter, place, seen.room, &texture, whole, Color32::WHITE);
            let next = Duration::from_secs_f32(next.max(0.01));
            // (Asked for with motion reduced, it plays though idle animations hold still.)
            if reduced { ctx.request_repaint_after(next); } else { motion::next_frame(ctx, next); }
            return shown;
        }
        let stands = if item.installed && banner.is_none() { self.mod_faces.borrow_mut().stands(&item.id, seen.large) } else { Stands::Nobody };
        let picture = banner.or_else(|| item.catalogue.filter(|_| matches!(stands, Stands::Nobody)).and_then(|entry| self.media.pictures.get(entry.id)).cloned());
        if let Some(texture) = picture {
            getmods::paint_picture(painter, place, seen.room, &texture, whole, light(lights));
            return shown;
        }
        let face = match &stands { Stands::There(face) => Some(face), _ => None };
        if let Some(land) = face.filter(|face| !face.cut) {
            painter.rect_filled(frame, 0.0, INSET);
            let come = posters::come(ctx, land.since);
            getmods::paint_picture(painter, frame, seen.room, &land.picture, false, light(lights).gamma_multiply(come));
            return shown;
        }
        // (Pointed at, a dark bay's lights glimmer: something stands there.)
        let hue = Colours::of(&item.id, own.map_or("", |info| &info.manifest.theme.look.accent)).hue;
        // (One that is still empty is kept lit a little, for whoever is to come; the chosen one's more, to be
        // looked at.)
        let glimmer = if item.installed && !seen.large { 0.36 * seen.hot } else { (if seen.large { 0.24 } else { 0.16 }) + 0.30 * seen.hot };
        let lights = Lights { lamps: lights.lamps.max(glimmer), floods: lights.floods.max(glimmer) };
        self.hangar.paint(painter, frame, seen.room, &Bay { face, hue, lights });
        if matches!(stands, Stands::Nobody) && !seen.unmarked {
            let plate = getmods::Plate { name: &item.name, kind: item.kind(&self.mods), icon: icon.as_ref() };
            let side = (seen.room.height() * 0.84).min(seen.room.width() * 0.5).clamp(18.0, 132.0);
            let lit = if item.installed { 0.3 + 0.7 * lights.lamps } else { 0.8 + 0.2 * seen.hot };
            getmods::paint_mark(&painter.with_clip_rect(ui.clip_rect().intersect(frame)), seen.room.center(), side, &plate, hue, lit);
        }
        shown
    }

    /// A mod that is installed as a row of the dialog about it: its picture, its name and its version, and where it is.
    pub(crate) fn mod_told(&self, ui: &mut Ui, rows: &Rows, id: &str) {
        let (Some(item), Some(entry)) = (Item::of(&self.mods, id), self.mods.get(id)) else { return };
        let (name, version) = (ta_ui::i18n::upper(&item.name), entry.info.manifest.version.trim());
        let picture = |ui: &Ui, frame: Rect| { self.mod_picture(ui, frame, &item, &Seen { lit: Some(1.0), ..Seen::small(frame, 0) }); };
        // (Left out where its words would have less than they need.)
        let size = vec2((ui.available_width() * 0.32).round().min(170.0), 82.0);
        let on = self.config.mods.enabled.iter().any(|on| on == id);
        rows.row(ui, &Row {
            word: getmods::known(version).then_some((version, STEEL)), under: Under::Path(&entry.info.path), picture: (size.x >= 100.0).then_some((size, &picture as &dyn Fn(&Ui, Rect))),
            ..Row::of(Lamp::Green, on, &name)
        }, |_| {});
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

    /// What a mod has over its picture: a Supreme Commander import's kind and a mod's computer players at its upper
    /// left (`labelled`; not in the hidden view, whose way back is there), a mark in the corner where a preview plays
    /// once the pointer rests on it.
    pub(super) fn mod_marks(&self, ui: &Ui, frame: Rect, item: &Item, shown: Shown, labelled: bool) {
        if labelled && !self.mod_library.hidden_view {
            let computers = mod_library::computer_players(&self.mods, &item.id);
            let tab = self.mods.get(&item.id).and_then(|entry| crate::supcom::import_tab(&entry.info.manifest));
            let label = match tab {
                Some(tab) => Some(tab.label()),
                // (One of computer players alone says it in its words.)
                None if computers > 0 && item.kind(&self.mods) != mod_library::Kind::ComputerPlayer => Some(mod_library::computer_players_word(computers)),
                None => None,
            };
            if let Some(label) = label { library::tag(ui, frame.left_top() + vec2(10.0, 19.0), frame.width() - 20.0, label); }
        }
        if shown.preview && !shown.moving {
            let plate = Rect::from_center_size(pos2(frame.right() - 20.0, frame.top() + 20.0), Vec2::splat(19.0));
            ui.painter().rect_filled(plate, 0.0, Color32::from_black_alpha(190));
            ui.painter().rect_stroke(plate, 0.0, Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
            widgets::paint_glyph(ui.painter(), Glyph::Play, plate.center() + vec2(1.0, 0.0), 0.5, CREAM_BRIGHT);
        }
    }

    /// The chosen mod's picture, large, in `frame`, conduit to conduit; at its upper left how it fared (its
    /// review, or this copy's check), where nothing beside it tells that (`tells`). What the player asked of its
    /// preview by the button on it: play it (true), or stop it.
    pub(super) fn mod_stage(&self, ui: &mut Ui, frame: Rect, item: &Item, tells: bool) -> Option<bool> {
        let ctx = ui.ctx().clone();
        let id = Id::new(("mod_stage", &item.id));
        let response = ui.interact(frame, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &item.name));
        let (over, reduced) = (response.hovered(), motion::reduced(&ctx));
        // (It comes up out of the dark as it is chosen.)
        let since = chosen_since(&ctx, &item.id);
        let come = if reduced { 1.0 } else { motion::out_cubic(motion::progress(ctx.input(|i| i.time), since, 0.4)) };
        if come < 1.0 { ctx.request_repaint(); }
        let hot = ctx.animate_bool_with_time(id.with("hot"), over, if reduced { 0.0 } else { 0.35 });
        let room = Rect::from_min_max(frame.min + vec2(14.0, 10.0), pos2(frame.max.x - 14.0, frame.max.y));
        let shown = self.mod_picture(ui, frame, item, &Seen { room, large: true, on: over, hot: motion::smooth(hot), turn: 0, lit: None, unmarked: false });
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
        painter.rect_filled(frame, 0.0, Color32::from_black_alpha((215.0 * (1.0 - come)) as u8));
        painter.add(metal::shade_inside(frame, 13.0 * weight(&ctx), 0.75));
        self.mod_coming(ui, frame, frame.max.y, &item.id, None);
        let corner = Rect::from_min_size(pos2(frame.max.x - 12.0 - MORE.x, frame.min.y + 12.0), MORE);
        // (In a low picture only what is wrong is told: the rest is in the words under it.)
        let (label, colour) = self.fit_badge(item);
        if tells && (frame.height() >= 170.0 || colour == WARN || colour == RED) {
            getmods::badge(ui, &painter, frame.left_top() + vec2(12.0, 12.0), t(label), colour, egui::Align2::LEFT_TOP);
        }

        // What else can be done with it, in its corner. (Laid over the picture: what follows goes under that,
        // not under the button.)
        let mut corner = ui.new_child(egui::UiBuilder::new().id_salt("mod_stage_more").max_rect(corner));
        library::head::more_menu(&mut corner, super::mods::mod_menu_id(), &item.id, &item.name, MORE, t("What else can be done with it"));

        // Its preview: a button to stop it as it plays (or is read to play), or to play it.
        if !shown.preview || motion::held(&ctx) { return None; }
        let (glyph, label) = if shown.playing { (Glyph::Stop, n("STOP PREVIEW")) } else { (Glyph::Play, n("PLAY PREVIEW")) };
        super::mods::banner_button(ui, &painter, frame, Id::new(("mod_preview_button", &item.id)), glyph, label).clicked().then_some(!shown.playing)
    }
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

/// What a mod's card or its row says.
pub(super) struct Words<'a> {
    pub name: &'a str,
    /// A row's, beside its name: what it is, or how it stands.
    pub caption: &'a str,
    /// A card's, its parts (a dot between them) by what they are worth; a row's, a sentence, on two lines at most.
    pub line: &'a str,
    /// The colour of what is wrong with it, or is under way.
    pub ink: Option<Color32>,
    pub spoken: &'a str,
    pub chosen: bool,
    /// It cannot be used as it is.
    pub dim: bool,
    /// What is kept clear at the right of its words, for its switch or what it takes to get it.
    pub keep: f32,
    pub turn: usize,
    /// A button: a press on it does something at once, where it may ([`library::Card::press`]).
    pub press: Option<bool>,
}

/// A mod's bay at `rect`, its picture `well` tall over its words: `picture` paints what is in it. Its response, and
/// where its picture is.
pub(super) fn card(ui: &mut Ui, id: Id, rect: Rect, well: f32, words: &Words<'_>, picture: impl FnOnce(&Ui, Rect, &Seen)) -> (Response, Rect) {
    let card = library::Card { title: words.name, detail: words.line, ink: words.ink, selected: words.chosen, dim: words.dim, spoken: words.spoken, keep: words.keep, press: words.press, ..Default::default() };
    let response = library::card_seen(ui, id, rect, well, card, |ui, frame, response, lit| picture(ui, frame, &Seen::looked_at(frame, response, lit, words.turn)));
    (response, rect.with_max_y(rect.min.y + well))
}

/// How wide a row's picture is, by the row's height.
const PICTURE: f32 = 1.45;
/// A row lower than this has one line for its sentence.
const LOW: f32 = 70.0;

/// A mod's row at `rect`: its picture at the left from bar to bar, then its name, what it is and a sentence on it.
/// Its response, and where its picture is.
pub(super) fn row(ui: &mut Ui, id: Id, rect: Rect, words: &Words<'_>, picture: impl FnOnce(&Ui, Rect, &Seen)) -> (Response, Rect) {
    let frame = rect.with_max_x((rect.min.x + rect.height() * PICTURE).min(rect.center().x).round());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| library::card_info(ui, words.press, words.chosen, words.spoken));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !words.chosen && words.press != Some(false) { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
    if !ui.is_rect_visible(rect) { return (response, frame); }
    let k = weight(ui.ctx());
    let lit = heat(ui, &response);
    let shown = lit.max(if words.chosen { 1.0 } else { 0.0 });
    let on = if words.chosen { 1.0 } else { 0.42 * lit };
    if on > 0.01 { ui.painter().add(wash(rect.with_min_x(frame.max.x), on)); }
    picture(ui, frame, &Seen::looked_at(frame, &response, lit, words.turn));
    library::dimmed(ui, frame, shown, words.dim);
    ui.painter().add(metal::shade_inside(frame, 13.0 * k, 0.8));

    let (left, tall) = (frame.max.x + by(k, 12.0, 18.0), rect.height());
    let room = (rect.max.x - by(k, 10.0, 14.0) - words.keep - left).max(1.0);
    let name = upper_name(&words.name);
    let caption = widgets::galley(ui, RichText::new(words.caption).font(label(by(k, 11.4, 12.4))));
    // (What is wrong with it, or is under way, keeps its room beside the name; what it merely is gives way to that.)
    let beside = if words.caption.is_empty() { 0.0 } else { caption.size().x + 12.0 };
    let name_room = if words.ink.is_some() { (room - beside).max(room * 0.5) } else { room };
    let name = widgets::fitted_galley(ui, |size| RichText::new(&name).font(strong(size)), by(k, 15.0, 17.0), name_room, 0.8);
    // (In a low one the name and one line of the sentence stand about its middle, as in the load order's.)
    let low = tall < LOW;
    let line = rect.min.y + tall * if low { 0.31 } else { 0.25 };
    let after = left + name.size().x + 12.0;
    let left_over = left + room - after;
    lettered(ui, level_with(&name, left, line), name, library::named(shown, words.dim));
    let ink = words.ink.unwrap_or(if words.dim { STEEL_DIM } else { CREAM_DIM });
    let set = |room: f32| widgets::fitted_galley(ui, |size| RichText::new(words.caption).font(label(size)), by(k, 11.4, 12.4), room.max(1.0), 0.8);
    // (Beside the name where there is room for all of it; else what is wrong with it is said over its sentence, never cut
    // off.)
    let mut over = false;
    if beside > 0.0 {
        let fitted = if beside - 12.0 <= left_over { caption } else { set(left_over) };
        over = fitted.elided && words.ink.is_some() && !low;
        if !fitted.elided || words.ink.is_some() && !over {
            ui.painter().galley_with_override_text_color(level_with(&fitted, after, line), fitted, ink);
        }
    }
    let mut sentence = LayoutJob::simple(words.line.to_string(), body(by(k, 12.6, 14.2)), Color32::PLACEHOLDER, room);
    sentence.wrap.max_rows = if !low && !over { 2 } else { 1 };
    let sentence = ui.painter().layout_job(sentence);
    let mut from = rect.min.y + tall * if low { 0.76 } else { 0.53 };
    if over {
        let caption = set(room);
        ui.painter().galley_with_override_text_color(standing_on(&caption, left, from), caption, ink);
        from += sentence.size().y;
    }
    ui.painter().galley_with_override_text_color(standing_on(&sentence, left, from), sentence, library::said(shown, words.dim));
    widgets::focus_ring(ui, &response, rect.shrink(steel::rib_half(k) + 3.0));
    (response.on_hover_cursor(egui::CursorIcon::PointingHand), frame)
}

/// Where what is done with a mod stands on its card or its row `rect`, its middle: `wide` across, at the right of its
/// words, its `picture` beside them or over them.
pub(super) fn control(rect: Rect, picture: Rect, wide: f32, weight: f32) -> Pos2 {
    if picture.max.x < rect.max.x - 1.0 {
        pos2(rect.right() - by(weight, 10.0, 14.0) - wide * 0.5, rect.center().y)
    } else {
        pos2(rect.right() - by(weight, 10.0, 16.0) - wide * 0.5, (picture.max.y + rect.max.y) * 0.5)
    }
}

/// What gets a mod that is not installed, on a button at the right of its card's words: how much it downloads;
/// an arrow out, to its creators' website, where only they hand it out; a cross while it is on its way.
pub(super) struct ToGet {
    way: Way,
    words: Option<std::sync::Arc<egui::Galley>>,
    size: Vec2,
}

/// How wide its picture is, and how far its words are from that.
const ICON: Vec2 = vec2(14.0, 6.0);

#[derive(Clone, Copy, PartialEq)]
enum Way { Download, Website, Cancel }

impl ToGet {
    /// `under_way`: an install of it is; `tall`: as high as the switches of the mods that are in.
    pub(super) fn of(ui: &Ui, item: &Item, under_way: bool, tall: f32) -> Option<ToGet> {
        let entry = item.catalogue?;
        let file = entry.file.filter(|file| file.can_download());
        let way = if under_way { Way::Cancel } else if file.is_some() { Way::Download } else { Way::Website };
        let words = file.filter(|_| !under_way).map(|file| widgets::galley(ui, RichText::new(getmods::megabytes(file.bytes)).font(strong(if tall >= 26.0 { 13.5 } else { 12.0 }))));
        let wide = words.as_ref().map_or(ICON.x, |words| ICON.x + ICON.y + words.size().x) + 2.0 * (metal::slab_inset(vec2(f32::INFINITY, tall)) + 2.0);
        Some(ToGet { way, words, size: vec2(wide.ceil(), tall) })
    }

    pub(super) fn wide(&self) -> f32 { self.size.x }

    /// The button, its middle at `centre`: whether it was pressed. `wait`: why nothing is downloaded now, if so.
    pub(super) fn button(&self, ui: &mut Ui, centre: Pos2, item: &Item, wait: Option<&str>) -> bool {
        let rect = Rect::from_center_size(centre, self.size).round_ui();
        let why = wait.filter(|_| self.way == Way::Download);
        let response = ui.interact(rect, Id::new(("mod_get", &item.id)), if why.is_none() { Sense::click() } else { Sense::hover() });
        let entry = item.catalogue;
        let size = entry.and_then(|entry| entry.file).map(|file| getmods::megabytes(file.bytes)).unwrap_or_default();
        let name = match self.way { Way::Download => tf("GET · {size}", &[("size", &size)]), Way::Website => t("WEBSITE ↗").trim_end_matches('↗').trim_end().to_string(), Way::Cancel => t("Cancel").to_string() };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, why.is_none(), format!("{name}: {}", item.name)));
        widgets::reveal_focus(ui, &response);
        if ui.is_rect_visible(rect) {
            let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), why.is_none() && (response.hovered() || response.has_focus()), if motion::reduced(ui.ctx()) { 0.0 } else { 0.12 });
            let down = why.is_none() && response.is_pointer_button_down_on();
            let (painter, plain) = (ui.painter(), metal::Slab::Plain);
            painter.add(if why.is_some() { metal::slab_off(ui.ctx(), rect, plain) } else { metal::slab(ui.ctx(), rect, plain, hot, down) });
            let ink = if down { ON_LIVE } else if why.is_some() { STEEL_DIM } else { plain.text(hot) };
            let icon = match self.way { Way::Download => MenuIcon::Download, Way::Website => MenuIcon::Web, Way::Cancel => MenuIcon::Cancel };
            let across = self.words.as_ref().map_or(ICON.x, |words| ICON.x + ICON.y + words.size().x);
            let left = rect.center().x - across * 0.5;
            library::menu::paint_icon(painter, icon, pos2(left + ICON.x * 0.5, rect.center().y), ink);
            if let Some(words) = &self.words { painter.galley_with_override_text_color(level_with(words, left + ICON.x + ICON.y, rect.center().y), words.clone(), ink); }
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Shape;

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
                let shown = Words { name: "Frontier", caption: "", line: parts[2], ink: None, spoken: "", chosen: false, dim: false, keep: 0.0, turn: 0, press: None };
                card(ui, Id::new("card"), Rect::from_min_size(pos2(10.0, 10.0), vec2(wide, 170.0)), 110.0, &shown, |_, _, _| {});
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

    /// A row's picture is at its left from bar to bar, and what is done with its mod at its right end, clear of the
    /// words; a card's is under its picture. What a mod waits for is said beside its name however long that is; what it
    /// merely is, where there is room for it.
    #[test]
    fn a_rows_words_keep_clear_of_what_is_done_with_it() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let long = "The Extraordinarily Thorough Balance Overhaul: Community League Edition";
        for (name, ink, caption, said) in [("Frontier", None, "UNITS", true), (long, None, "COMPUTER PLAYER", false), (long, Some(RED), "UPDATE FAILED", true)] {
            let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(520.0, 100.0));
            let keep = 120.0;
            let mut picture = Rect::NOTHING;
            let mut output = ctx.run_ui(input(Vec::new()), |ui| {
                let shown = Words { name, caption, line: "A few words on it, long enough for a second line of them, and then for some more than that.", ink, spoken: "", chosen: true, dim: false, keep, turn: 0, press: None };
                picture = row(ui, Id::new("row"), rect, &shown, |_, _, _| {}).1;
            });
            output.textures_delta.clear();
            assert_eq!((picture.min, picture.max.y), (rect.min, rect.max.y), "from bar to bar");
            let spot = control(rect, picture, keep - 8.0, 0.62);
            assert!((spot.y - rect.center().y).abs() < 0.5 && spot.x + (keep - 8.0) * 0.5 < rect.max.x - 5.0, "at its right end: {spot:?}");
            fn texts(shape: &Shape, into: &mut Vec<(String, Rect)>) {
                match shape {
                    Shape::Text(text) => into.push((text.galley.job.text.clone(), Rect::from_min_size(text.pos, text.galley.size()))),
                    Shape::Vec(shapes) => for shape in shapes { texts(shape, into); },
                    _ => {}
                }
            }
            let mut all = Vec::new();
            for shape in &output.shapes { texts(&shape.shape, &mut all); }
            assert!(all.iter().all(|(_, at)| at.min.x > picture.max.x && at.max.x < spot.x - (keep - 8.0) * 0.5 + 1.0), "{all:?} against {spot:?}");
            assert_eq!(all.iter().any(|(words, _)| words == caption), said, "{caption} beside {name}: {all:?}");
        }
        let (card, picture) = (Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 160.0)), Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 110.0)));
        assert_eq!(control(card, picture, 60.0, 0.62), pos2(160.0, 135.0));
    }

    /// The button on a card that is not installed: a click downloads the mod, or gives up its download, or
    /// opens the page of one only its creators hand out; nothing where downloads wait.
    #[test]
    fn a_card_gets_its_mod() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let none = crate::modlist::ModList::scan(Vec::new(), &[]);
        let item = |id: &str| Item::of(&none, id).expect("in the catalogue");
        let spot = pos2(200.0, 90.0);
        let press = |item: &Item, under_way: bool, wait: Option<&str>| {
            let button = |pressed| egui::Event::PointerButton { pos: spot, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let mut got = None;
            for events in [vec![egui::Event::PointerMoved(spot)], vec![button(true)], vec![button(false)]] {
                ctx.run_ui(input(events), |ui| {
                    let get = ToGet::of(ui, item, under_way, 24.0).unwrap();
                    if get.button(ui, spot, item, wait) { got = get.action(item); }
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
