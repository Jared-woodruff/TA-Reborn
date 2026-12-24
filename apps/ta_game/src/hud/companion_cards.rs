//! The companion screen's cards: what its page shows in place of the battle's map and intel, on
//! the backdrop of dark plates the loading screens have. Outside a battle (the menus, the map
//! editor), what will be there: a sketch of the page's plates, its key, the display it fills and
//! whether every battle opens it. While a battle loads, what the loading screen in the battle's
//! window tells of it: its map and who starts where, what kind of battle it is and who fights, and how
//! far the loading is (where that screen has no share of the work done to tell, nor has this). While a
//! saved game catches up with its battle, its map and how far along, the figure the battle's window
//! shows: the battle being played through then is the record's, every player's figures in it, none of
//! which the page may show.

use egui::{Align2, Color32, Painter, Rect, pos2, vec2};
use ta_ui::i18n::{t, tf, upper};
use ta_ui::loading::battle::{BattleCard, Side, Tag, who_fights, who_fights_height};
use ta_ui::metal;

use crate::game::Game;
use crate::loading::told::Place;
use crate::map_preview::Picture;
use crate::theme::*;

/// What the companion screen's page shows.
#[derive(Clone, Copy, Debug)]
pub enum CompanionView<'a> {
    /// The battle: its map and intel (or a card while it cannot be shown).
    Battle,
    /// Outside a battle: `key` opens and closes the screen; `display` is the display it fills,
    /// as the player knows it ("" a window beside the battle); `every_battle`, whether battles
    /// open it (the setting).
    Menu { key: &'a str, display: &'a str, every_battle: bool },
    /// A battle loading: its name (`title`), what the loading screen tells of it and how far that is
    /// (0..1; none where it tells of none), its map's picture and who starts where on it (as the
    /// loading screen tells it), and the stage of loading the battle's window shows (`stage`).
    Loading { title: &'a str, told: Option<(&'a BattleCard, f32)>, stage: &'a str, picture: Option<&'a Picture>, starts: &'a [Place] },
}

impl CompanionView<'_> {
    /// Whether a card's close button was pressed in the interface `ctx` since this was last asked
    /// (the page's header has its own, its HUD's): a display the screen fills has no other.
    pub fn take_closed(ctx: &egui::Context) -> bool {
        ctx.data_mut(|d| d.remove_temp::<bool>(close_id())).unwrap_or(false)
    }
}

fn close_id() -> egui::Id {
    egui::Id::new("companion_card_close")
}

/// The card `view` calls for, drawn over `screen`; true when there was one (the page shows
/// nothing else then).
pub(super) fn card(ui: &mut egui::Ui, screen: Rect, view: CompanionView, game: &Game) -> bool {
    let time = ui.input(|i| i.time);
    match view {
        CompanionView::Menu { key, display: filling, every_battle } => {
            backdrop(ui, screen);
            menu_card(ui, screen, key, filling, every_battle);
        }
        CompanionView::Loading { title, told, stage, picture, starts } => {
            backdrop(ui, screen);
            land(ui, screen, picture);
            let lines = match told {
                Some((card, come)) => Lines { heading: &card.kind, title: &card.name, about: &card.about, teams: &card.teams, starts, done: Some(come), foot: stage.to_string(), ..Default::default() },
                None => Lines { heading: stage, title, ..Default::default() },
            };
            battle_card(ui, screen, picture, &lines, time);
        }
        CompanionView::Battle => {
            let Some(done) = catching_up(game) else { return false };
            backdrop(ui, screen);
            let picture = crate::map_preview::picture_of(ui.ctx(), &game.setup.map, &game.map, &game.sim.data.palette, 640.0);
            land(ui, screen, picture.as_ref());
            let title = game.mission.as_ref().filter(|m| !m.name.is_empty()).map_or_else(|| game.map_title.clone(), |m| crate::campaign::mission_title(&m.name));
            let end = game.playback.as_ref().map_or(game.sim.tick, |p| p.end_tick);
            let clock = tf("{time} of {length}", &[("time", &clock(game.sim.tick)), ("length", &clock(end))]);
            let lines = Lines { heading: t("LOADING SAVED GAME"), title: &title, words: t("The saved battle is played through to where it was saved"), done: Some(done), figure: true, foot: clock, ..Default::default() };
            battle_card(ui, screen, picture.as_ref(), &lines, time);
        }
    }
    close_button(ui, screen);
    true
}

/// A card's close button, where the page's header has its own (at the screen's top right).
fn close_button(ui: &mut egui::Ui, screen: Rect) {
    let rect = Rect::from_center_size(pos2(screen.right() - 33.0, screen.top() + 31.0), vec2(26.0, 26.0));
    let pressed = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| ta_ui::widgets::icon_button(ui, ta_ui::widgets::Glyph::Close, true)).inner.clicked();
    if pressed {
        ui.ctx().data_mut(|d| d.insert_temp(close_id(), true));
    }
}

/// A saved game catching up with its battle (`Playback::resume`): how far along, 0 to 1, as the
/// battle's window has it (its LOADING SAVED GAME panel): the battle's ticks played through of
/// those recorded. (A replay running ahead to a moment is watching: its page shows.)
fn catching_up(game: &Game) -> Option<f32> {
    game.playback.as_ref().filter(|p| p.resume).and(game.catch_up_progress())
}

/// A battle's clock at `tick`: minutes and seconds (hours past the first).
fn clock(tick: u64) -> String {
    let s = tick / 30;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// The screen behind a card: TA Reborn's dark plates, as the loading screens have them.
fn backdrop(ui: &egui::Ui, screen: Rect) {
    ui.painter().add(metal::backdrop(ui.ctx(), screen, pal().bg_deep));
}

/// The land a card's battle is fought on over the whole of `screen`, dimmed, once its `picture` is there.
fn land(ui: &egui::Ui, screen: Rect, picture: Option<&Picture>) {
    let there = ui.ctx().animate_bool_with_time(egui::Id::new("companion_land"), picture.is_some(), 0.4);
    if let Some(picture) = picture {
        let part = picture.filling(screen.width() / screen.height().max(1.0));
        ui.painter().image(picture.texture.id(), screen, part, Color32::from_gray(50).gamma_multiply(there));
        // (Darker towards its head and its foot.)
        let dark = |most: f32| Color32::from_black_alpha((most * there) as u8);
        let (head, foot) = (screen.top() + screen.height() * 0.36, screen.bottom() - screen.height() * 0.36);
        ui.painter().add(metal::vgrad(Rect::from_min_max(screen.min, pos2(screen.right(), head)), dark(150.0), dark(0.0)));
        ui.painter().add(metal::vgrad(Rect::from_min_max(pos2(screen.left(), foot), screen.max), dark(0.0), dark(170.0)));
    }
}

/// The emblem, `size` points across, centred at `centre`.
fn emblem(ui: &egui::Ui, centre: egui::Pos2, size: f32) {
    let ctx = ui.ctx().clone();
    let id = egui::Id::new("companion_emblem");
    let emblem = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let image = egui::ColorImage::from_rgba_unmultiplied([128, 128], &ta_ui::icon::emblem_rgba(128));
        let texture = ctx.load_texture("companion_emblem", image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    ui.painter().image(emblem.id(), Rect::from_center_size(centre, vec2(size, size)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// Points: round a card's plate, inside it, and between its parts.
const MARGIN: f32 = 24.0;
const PAD: f32 = 20.0;
const GAP: f32 = 16.0;

/// Whether the menu card on `screen` lays its parts one under the other (a screen standing up, or
/// one too narrow for them side by side) rather than side by side. (A battle's card goes by its
/// map's shape too: `picture_place`.)
fn stacked(screen: Rect) -> bool {
    screen.width() < screen.height() || screen.width() < 700.0
}

/// Outside a battle: the emblem, the screen's name and what will be there; on a plate, a sketch
/// of the page beside its key, the display it fills and whether every battle opens it (one over
/// the other where the screen stands up). The plate is as wide as what it says needs, its lines
/// wrapped where the screen leaves less.
fn menu_card(ui: &mut egui::Ui, screen: Rect, key: &str, filling: &str, every_battle: bool) {
    let p = ui.painter().clone();
    let stacked = stacked(screen);
    let room = (screen.width() - 2.0 * MARGIN).max(200.0);
    let sketch_width = if stacked { (room - 2.0 * PAD).min(560.0) } else { 330.0 };
    let sketch_size = vec2(sketch_width, (sketch_width * 0.56).min(220.0));
    // What it says, laid out where it has room: beside the sketch, or under it.
    let facts_room = if stacked { sketch_width } else { (room - 2.0 * PAD - sketch_width - GAP - 8.0).min(420.0) };
    let sentence = if key.is_empty() { t(ta_ui::keys::NONE).to_string() } else { tf("{key} opens and closes this screen", &[("key", &key)]) };
    // (The key on a cap of its own where the sentence leads with it, the rest of the sentence
    // after it; else the sentence as it is.)
    let (cap, rest) = match sentence.strip_prefix(key).filter(|_| !key.is_empty()) {
        Some(rest) => (Some(p.layout_no_wrap(key.to_string(), strong(13.0), pal().button_text)), rest.trim_start().to_string()),
        None => (None, sentence.clone()),
    };
    let cap_width = cap.as_ref().map_or(0.0, |cap| cap.size().x + 16.0 + 8.0);
    let key_line = p.layout(rest, body(14.0), pal().text, (facts_room - cap_width).max(80.0));
    let shown = if filling.is_empty() { t("A window beside the battle").to_string() } else { filling.to_string() };
    let display_line = p.layout(shown, strong(14.0), pal().text_bright, facts_room);
    let (said, colour) = if every_battle { (t("ON"), pal().good) } else { (t("OFF"), pal().steel) };
    let said = p.layout_no_wrap(said.to_string(), strong(14.0), colour);
    let how = if every_battle { t("Battles open it on this display") } else { t("Options, INTERFACE: COMPANION SCREEN") };
    let how = p.layout(how.to_string(), body(13.0), pal().steel, (facts_room - said.size().x - 10.0).max(80.0));
    let labels = [t("KEY"), t("DISPLAY"), t("EVERY BATTLE")].map(|label| p.layout_no_wrap(label.to_string(), strong(10.5), pal().steel));
    let lines = [key_line.size().y.max(24.0), display_line.size().y, said.size().y.max(how.size().y)];
    let facts_height: f32 = labels.iter().zip(lines).map(|(label, line)| label.size().y + 4.0 + line + 14.0).sum::<f32>() - 14.0;
    let facts_width = [cap_width + key_line.size().x, display_line.size().x, said.size().x + 10.0 + how.size().x].into_iter().chain(labels.iter().map(|l| l.size().x)).fold(0.0, f32::max);
    let width = if stacked { sketch_width + 2.0 * PAD } else { (2.0 * PAD + sketch_width + GAP + 8.0 + facts_width).min(room) };
    let title = p.layout_no_wrap(t("COMPANION SCREEN").to_string(), display(30.0), pal().accent);
    let words = p.layout(t("The battle's map and intel appear here when a battle begins").to_string(), body(15.0), pal().text, room);
    // (On a short screen the emblem is left out, and then, one over the other, the sketch.)
    let head = title.size().y + 6.0 + words.size().y + GAP;
    let plate_height = |sketch: bool| 2.0 * PAD + if !stacked { sketch_size.y.max(facts_height) } else if sketch { sketch_size.y + GAP + facts_height } else { facts_height };
    let tall = screen.height() - 2.0 * MARGIN;
    let emblem_size = if 82.0 + head + plate_height(true) <= tall { 72.0 } else { 0.0 };
    let sketched = !stacked || emblem_size > 0.0 || head + plate_height(true) <= tall;
    let plate_height = plate_height(sketched);
    let total = if emblem_size > 0.0 { emblem_size + 10.0 } else { 0.0 } + head + plate_height;
    let mut y = screen.center().y - total / 2.0;
    let x = screen.center().x;
    if emblem_size > 0.0 {
        emblem(ui, pos2(x, y + emblem_size / 2.0), emblem_size);
        y += emblem_size + 10.0;
    }
    let title_height = title.size().y;
    p.galley(pos2(x - title.size().x / 2.0, y), title, pal().accent);
    y += title_height + 6.0;
    let words_height = words.size().y;
    p.galley(pos2(x - words.size().x / 2.0, y), words, pal().text);
    y += words_height + GAP;
    let plate = Rect::from_min_size(pos2(x - width / 2.0, y), vec2(width, plate_height));
    p.add(metal::riveted_plate(ui.ctx(), plate, pal().panel, 0.4));
    let inner = plate.shrink(PAD);
    let sketch = if stacked { Rect::from_min_size(inner.min, sketch_size) } else { Rect::from_min_size(pos2(inner.left(), inner.center().y - sketch_size.y / 2.0), sketch_size) };
    if sketched {
        page_sketch(&p, sketch);
    }
    let left = if stacked { inner.left() } else { sketch.right() + GAP + 8.0 };
    let mut row = if !stacked { inner.center().y - facts_height / 2.0 } else if sketched { sketch.bottom() + GAP } else { inner.top() };
    // Its key, the display it fills, and whether battles open it: each under its label.
    let [key_label, display_label, battle_label] = labels;
    let label = |label: std::sync::Arc<egui::Galley>, row: &mut f32| {
        let height = label.size().y;
        p.galley(pos2(left, *row), label, pal().steel);
        *row += height + 4.0;
    };
    label(key_label, &mut row);
    if let Some(cap) = cap {
        let cap_rect = Rect::from_min_size(pos2(left, row + (lines[0] - 24.0) / 2.0), vec2(cap_width - 8.0, 24.0));
        p.add(metal::slab(ui.ctx(), cap_rect, metal::Slab::Steel, 0.0, false));
        metal::slab_text(&p, cap_rect.center(), cap, true, pal().button_text, false);
    }
    p.galley(pos2(left + cap_width, row + (lines[0] - key_line.size().y) / 2.0), key_line, pal().text);
    row += lines[0] + 14.0;
    label(display_label, &mut row);
    p.galley(pos2(left, row), display_line, pal().text_bright);
    row += lines[1] + 14.0;
    label(battle_label, &mut row);
    let said_width = said.size().x;
    p.galley(pos2(left, row), said, colour);
    p.galley(pos2(left + said_width + 10.0, row + 1.0), how, pal().steel);
}

/// A sketch of the companion's page in `rect`: its header across the top, the map (a few units,
/// the view's footprint) and the plates beside it, each named.
fn page_sketch(p: &Painter, rect: Rect) {
    p.add(metal::well(rect, pal().inset));
    let r = rect.shrink(6.0);
    let gap = 4.0;
    let header = Rect::from_min_size(r.min, vec2(r.width(), 14.0));
    let body = Rect::from_min_max(pos2(r.left(), header.bottom() + gap), r.max);
    let map = Rect::from_min_size(body.min, vec2(body.width() * 0.48, body.height()));
    let column = (body.right() - map.right() - 2.0 * gap) / 2.0;
    let left = map.right() + gap;
    let right = left + column + gap;
    let split = body.top() + body.height() * 0.48;
    let plates = [
        (header, ""),
        (map, t("MAP")),
        (Rect::from_min_max(pos2(left, body.top()), pos2(left + column, split - gap / 2.0)), t("ECONOMY")),
        (Rect::from_min_max(pos2(left, split + gap / 2.0), pos2(left + column, body.bottom())), t("FORCES")),
        (Rect::from_min_max(pos2(right, body.top()), pos2(right + column, split - gap / 2.0)), t("PRODUCTION")),
        (Rect::from_min_max(pos2(right, split + gap / 2.0), pos2(right + column, body.bottom())), t("EVENTS")),
    ];
    for (plate, name) in plates {
        p.rect_filled(plate, 2.0, pal().panel_hi.gamma_multiply(0.55));
        p.rect_stroke(plate, 2.0, egui::Stroke::new(1.0, pal().line), egui::StrokeKind::Inside);
        if !name.is_empty() {
            let galley = p.layout(name.to_string(), strong(9.5), pal().steel, plate.width() - 6.0);
            p.galley(pos2(plate.center().x - galley.size().x / 2.0, plate.center().y - galley.size().y / 2.0), galley, pal().steel);
        }
    }
    // (On the map: a few of yours and a few of theirs, and the view's footprint over yours.)
    let at = |u: f32, v: f32| map.min + vec2(map.width() * u, map.height() * v);
    for (u, v) in [(0.18, 0.2), (0.26, 0.16), (0.22, 0.3), (0.3, 0.26), (0.14, 0.34)] {
        p.rect_filled(Rect::from_center_size(at(u, v), vec2(3.5, 3.5)), 0.5, Color32::from_rgb(70, 110, 230));
    }
    for (u, v) in [(0.78, 0.76), (0.84, 0.7), (0.72, 0.84), (0.86, 0.82)] {
        p.rect_filled(Rect::from_center_size(at(u, v), vec2(3.5, 3.5)), 0.5, Color32::from_rgb(220, 60, 50));
    }
    let view = [at(0.08, 0.08), at(0.44, 0.08), at(0.4, 0.42), at(0.12, 0.42)];
    p.add(egui::Shape::closed_line(view.to_vec(), egui::Stroke::new(1.0, Color32::from_white_alpha(150))));
}

/// What a battle's card says: a heading over the battle's name, the land it is fought on (`about`) and
/// words under it, who fights and where they start, how far along (none: work of unknown length, as the
/// battle's window shows it), as a `figure` too, and a line at its foot: the stage of loading, or the
/// battle's clock.
#[derive(Default)]
struct Lines<'a> {
    heading: &'a str,
    title: &'a str,
    about: &'a str,
    words: &'a str,
    teams: &'a [Vec<Side>],
    starts: &'a [Place],
    done: Option<f32>,
    figure: bool,
    foot: String,
}

/// How large a card's list of those who fight is, to the loading screen's.
const FIGHTERS: f32 = 0.74;

/// Where a battle's card puts its map's picture in `room` beside the words (`text`, their size) or
/// over them, whichever leaves the picture (its shape `aspect`, width over height) the larger:
/// a wide map across the top, a tall one beside them, either on a screen standing up over them.
/// The picture's size, and whether it is over the words.
fn picture_place(room: egui::Vec2, aspect: f32, text: egui::Vec2) -> (egui::Vec2, bool) {
    let fit = |space: egui::Vec2| {
        let space = space.max(vec2(40.0, 40.0));
        if space.x / space.y > aspect { vec2(space.y * aspect, space.y) } else { vec2(space.x, space.x / aspect) }
    };
    let beside = fit(vec2(room.x - text.x - GAP - 8.0, room.y.min(460.0)));
    let over = fit(vec2(room.x, room.y - text.y - GAP));
    // (Beside them unless over them is clearly larger: the words then sit by the picture's middle.)
    if over.x * over.y > beside.x * beside.y * 1.15 { (over, true) } else { (beside, false) }
}

/// Who starts where on a battle's map: a light in their colour, the player's own the largest, a pale one
/// where anybody may; and their names over them, no wider than it is.
fn starts(p: &Painter, screen: Rect, placed: &crate::map_preview::Placed, places: &[Place]) {
    let mut names = Vec::new();
    // (The player's own is the first: over the others.)
    for place in places.iter().rev() {
        let at = placed.at(place.at.0, place.at.1);
        let (colour, size) = match &place.whose {
            Some((colour, _)) => (*colour, if place.own { 1.35 } else { 1.0 }),
            None => (Color32::from_gray(190), 0.8),
        };
        ta_ui::widgets::soft_glow(p, at, 3.0 * size, 17.0 * size, colour.gamma_multiply(0.6));
        p.circle_filled(at, 6.5 * size, Color32::from_black_alpha(190));
        p.circle_stroke(at, 5.0 * size, egui::Stroke::new(1.8, colour));
        p.circle_filled(at, 2.0 * size, colour.lerp_to_gamma(Color32::WHITE, 0.6));
        if let Some((_, name)) = &place.whose {
            names.push(Tag { at: at - vec2(0.0, 8.0 * size), colour, name: name.clone(), shown: 1.0 });
        }
    }
    ta_ui::loading::battle::names(p, screen, Rect::from_x_y_ranges(placed.rect.x_range(), screen.y_range()), FIGHTERS, &names);
}

/// A battle's card (loading, or a saved game catching up): its map's picture in its bezel beside
/// what it says or over it (`picture_place`), the rail of how far along under the words.
fn battle_card(ui: &mut egui::Ui, screen: Rect, picture: Option<&Picture>, lines: &Lines, time: f64) {
    let p = ui.painter().clone();
    let room = screen.shrink(MARGIN);
    let width = room.width().min(900.0);
    let text_width = (width * 0.5).clamp(220.0_f32.min(width), 420.0);
    let heading = p.layout(upper(lines.heading), strong(13.0), pal().accent, text_width);
    let title = p.layout(upper(lines.title), display(30.0), pal().text_bright, text_width);
    let about = p.layout(lines.about.to_string(), strong(12.5), pal().text, text_width);
    let words = p.layout(lines.words.to_string(), body(14.0), pal().text, text_width);
    let foot = p.layout(lines.foot.clone(), strong(12.5), pal().steel, text_width);
    let rail_height = 14.0;
    let part = |galley: &egui::Galley, after: f32| if galley.text().is_empty() { 0.0 } else { galley.size().y + after };
    let said = part(&heading, 6.0) + part(&title, 8.0) + part(&about, 14.0) + part(&words, 14.0) + rail_height + if lines.foot.is_empty() { 0.0 } else { 8.0 + foot.size().y };
    // (As many of those who fight as there is room for beside the rest.)
    let fighters = match who_fights_height(FIGHTERS, lines.teams) {
        none if none <= 0.0 => 0.0,
        all => all.min((room.height() - said - 18.0).max(0.0)),
    };
    let text_height = said + if fighters > 0.0 { fighters + 18.0 } else { 0.0 };
    // The picture as large as the room leaves it, its shape the map's (which its place takes on as it
    // comes: until then it has the last one's).
    let ctx = ui.ctx().clone();
    let there = ctx.animate_bool_with_time(egui::Id::new("companion_picture"), picture.is_some(), 0.35);
    let aspect = ctx.data_mut(|d| {
        let last = d.get_temp_mut_or(egui::Id::new("companion_shape"), 1.0f32);
        *last = picture.map_or(*last, Picture::aspect).clamp(0.25, 4.0);
        *last
    });
    let aspect = ta_ui::motion::glide(&ctx, egui::Id::new("companion_shape"), aspect, 0.3);
    let (picture_size, stacked) = picture_place(vec2(width, room.height()), aspect, vec2(text_width, text_height));
    let (picture_rect, text_left, text_top) = if stacked {
        let total = picture_size.y + GAP + text_height;
        let top = room.center().y - total / 2.0;
        let rect = Rect::from_min_size(pos2(room.center().x - picture_size.x / 2.0, top), picture_size);
        (rect, room.center().x - text_width / 2.0, rect.bottom() + GAP)
    } else {
        let total = picture_size.x + GAP + 8.0 + text_width;
        let left = room.center().x - total / 2.0;
        let rect = Rect::from_min_size(pos2(left, room.center().y - picture_size.y / 2.0), picture_size);
        (rect, rect.right() + GAP + 8.0, room.center().y - text_height / 2.0)
    };
    // (The map not read yet, or not at all: the emblem in a well where it goes.)
    if picture.is_none() || there < 1.0 {
        p.add(metal::well(picture_rect, pal().inset));
        emblem(ui, picture_rect.center(), picture_rect.width().min(picture_rect.height()).min(96.0));
    }
    if let Some(picture) = picture {
        let mut over = p.clone();
        over.multiply_opacity(there);
        let placed = crate::map_preview::show(&over, picture, picture_rect.expand(5.0));
        starts(&over, screen, &placed, lines.starts);
    }
    let mut y = text_top;
    let mut place = |galley: std::sync::Arc<egui::Galley>, colour: Color32, after: f32| {
        let (at, tall) = (pos2(text_left, y), part(&galley, after));
        if tall > 0.0 {
            metal::embossed(&p, at, galley, colour);
        }
        y += tall;
    };
    place(heading, pal().accent, 6.0);
    place(title, pal().text_bright, 8.0);
    place(about, pal().text, 14.0);
    place(words, pal().text, 14.0);
    if fighters > 0.0 {
        who_fights(&p, Rect::from_min_size(pos2(text_left, y), vec2(text_width, fighters + 0.5)), FIGHTERS, lines.teams);
        y += fighters + 18.0;
    }
    // How far along: the battle's window's rail and figure; a rail at work where the share is
    // not known.
    let figure = lines.done.filter(|_| lines.figure).map(|done| format!("{:.0}%", ta_ui::progress::fraction(done) * 100.0));
    let figure_width = if figure.is_some() { 52.0 } else { 0.0 };
    let rail = Rect::from_min_size(pos2(text_left, y), vec2((text_width - figure_width).max(60.0), rail_height));
    ta_ui::progress::paint_at(&p, rail, lines.done, true, time);
    if let Some(figure) = figure {
        p.text(pos2(text_left + text_width, rail.center().y), Align2::RIGHT_CENTER, figure, strong(15.0), pal().text_bright);
    }
    if !lines.foot.is_empty() {
        metal::embossed(&p, pos2(text_left, rail.bottom() + 8.0), foot, pal().steel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battles_clock_reads_as_the_header_does() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(30 * 228), "03:48");
        assert_eq!(clock(30 * 3725), "1:02:05");
    }

    /// Every card stays on its screen, whatever the screen's size and shape (laid out as the
    /// companion's interface is: 16:9 and 21:9 displays, a 5:4 one, one standing up, small
    /// windows: the emblem, then the sketch, left out where it is short), long words wrapped on it.
    #[test]
    fn the_cards_stay_on_the_screen() {
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        let long = "Shore to Shore, the long way round the northern coast";
        // (The smallest a companion's page is laid out on is some 1,000 by 580 points; a smaller
        // one still, a window made tiny at the interface's least zoom, keeps it on the screen too.)
        for size in [vec2(1067.0, 600.0), vec2(1433.0, 600.0), vec2(1024.0, 819.0), vec2(1024.0, 1820.0), vec2(1000.0, 583.0), vec2(667.0, 500.0), vec2(640.0, 400.0)] {
            let screen = Rect::from_min_size(pos2(0.0, 0.0), size);
            let side = |k: usize| Side { colour: Color32::RED, name: format!("Commander {k} of the Northern Line"), about: "Core".into(), you: k == 0 };
            let ten: Vec<Vec<Side>> = (0..2).map(|team| (0..5).map(|k| side(team * 5 + k)).collect()).collect();
            // (Its map there, somebody in its corners.)
            let picture = Picture { texture: ctx.load_texture("a land", egui::ColorImage::filled([4, 4], Color32::GREEN), egui::TextureOptions::LINEAR), area: (4096.0, 4096.0) };
            let whose = Some((Color32::RED, "Commander of the Northern Line".to_string()));
            let starts = [(80.0, 80.0, true), (4000.0, 120.0, false), (2048.0, 4010.0, false)].map(|(x, z, own)| Place { at: (x, z), whose: whose.clone(), own });
            for card in 0..5 {
                let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| match card {
                    0 => menu_card(ui, screen, "Alt+C", "Display 2 · 2560 × 1440", true),
                    1 => menu_card(ui, screen, "Ctrl+Shift+F12", "", false),
                    2 => battle_card(ui, screen, None, &Lines { heading: "Preparing battlefield", title: long, ..Default::default() }, 3.0),
                    3 => battle_card(ui, screen, Some(&picture), &Lines { heading: "Skirmish", title: long, about: "Green Planet · 16 × 16 · Wind 0–3,000", teams: &ten, starts: &starts, done: Some(0.4), foot: "Preparing battlefield".into(), ..Default::default() }, 3.0),
                    _ => battle_card(ui, screen, None, &Lines { heading: "LOADING SAVED GAME", title: "Metal Heck", words: long, done: Some(0.85), figure: true, foot: "04:15 of 05:00".into(), ..Default::default() }, 3.0),
                });
                output.textures_delta.clear();
                for shape in &output.shapes {
                    let mut r = shape.shape.visual_bounding_rect();
                    // (What is kept to a part of the screen, as a rail's plates are to the rail, shows no more
                    // than that part.)
                    if shape.clip_rect != screen && screen.contains_rect(shape.clip_rect) {
                        r = r.intersect(shape.clip_rect);
                    }
                    assert!(!r.is_positive() || screen.expand(2.0).contains_rect(r), "card {card} on {size:?}: {r:?}");
                }
            }
        }
    }

    /// A battle's card puts a wide map's picture over its words and a tall one beside them, on a
    /// screen standing up over them; never larger than the room.
    #[test]
    fn a_maps_picture_goes_where_it_is_largest() {
        let text = vec2(420.0, 120.0);
        let (square, over) = picture_place(vec2(900.0, 552.0), 1.0, text);
        assert!(!over && (square.x - 456.0).abs() < 1.0, "a square map beside the words on 16:9: {square:?}");
        let (wide, over) = picture_place(vec2(900.0, 552.0), 2.4, text);
        assert!(over && wide.x == 900.0, "a wide map across: {wide:?}");
        let (tall, over) = picture_place(vec2(900.0, 552.0), 0.5, text);
        assert!(!over && tall.y == 460.0, "a tall map beside: {tall:?}");
        let (standing, over) = picture_place(vec2(900.0, 1772.0), 1.0, text);
        assert!(over && standing.x == 900.0, "a screen standing up: {standing:?}");
        let (small, _) = picture_place(vec2(592.0, 352.0), 1.0, text);
        assert!(small.x <= 592.0 && small.y <= 352.0);
    }

    /// The cards lay their parts side by side where the screen is wide enough, one over the other
    /// on a screen standing up or a narrow one.
    #[test]
    fn a_card_stacks_on_a_screen_standing_up() {
        assert!(!stacked(Rect::from_min_size(pos2(0.0, 0.0), vec2(1067.0, 600.0))));
        assert!(!stacked(Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 819.0))), "1280×1024");
        assert!(stacked(Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 1820.0))), "portrait");
        assert!(stacked(Rect::from_min_size(pos2(0.0, 0.0), vec2(640.0, 400.0))), "narrow");
    }
}
