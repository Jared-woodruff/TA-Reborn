//! The page with no game found: the first thing a new player sees. TA Reborn plays the player's own copy of
//! Total Annihilation and has none of its pictures to show before that is there, so the page is the world the
//! war goes on over, from orbit, by night (`crate::orbit`), in one great frame: over its stars what is wanted,
//! in a sentence, and in the frame's lowest bays the doors: the two shops, and the folder the game is in
//! already. The sun stays under the limb. It stirs as a door is pointed at, and the game's folder held over
//! the window brings out its first glint.
//!
//! Once the game is found, picked, dropped or by itself (`crate::detect::Seeker`), the doors go down out of the
//! frame, the sun comes up, what was found is counted off, and the eye goes down to the land on the Play page's
//! great screen. This page's frame is that screen's: it draws in to its place as the land rises in it, and the
//! rest of the page comes in round it. Seen once, by whoever is at the window, and over at a key or a click; a
//! first start with the game there already opens with it, once the commander is made. With reduced motion the
//! page is simply there.

use std::path::{Path, PathBuf};
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Context, Id, Layout, Painter, Rect, RichText, Sense, Shape, Stroke, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_render::orbit::Shot;
use ta_ui::i18n::{n, t, tf};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};
use ta_vfs::install::{self, InstallError, InstallSource, TaInstall};

use super::{deck, path_label, wrapped};
use crate::app::{Action, FramePlan, LauncherApp};
use crate::detect::{self, Picked, Seeker, Sight};
use crate::library::screen::{WASH, by, level_with};
use crate::orbit::Orbit;
use crate::theme::*;
use crate::widgets::{self, Glyph, Mark};

/// How far the sun has come up (0 to 1, as [`Shot::come`] has it): at rest, with a door pointed at, with the
/// game's folder held over the window, and with the game found.
const NIGHT: f32 = 0.3;
const STIRS: f32 = 0.6;
const GLINTS: f32 = 0.78;
const DAY: f32 = 1.0;
/// The world's clock as the page opens: the pictures that come with the launcher are of that moment.
const OPENS: f32 = 10.0;
/// How long the live world takes to come in over those pictures (seconds).
const HAND_OVER: f32 = 0.5;

/// The moment the game is found, in seconds since the sun began to rise: the first part of it is counted
/// off, each further one so long after; the sun is up; the eye goes down to the world; it is over.
const COUNTS: (f32, f32) = (0.5, 0.1);
/// The first of the sun is over the limb, and is heard. (By then the sounds of the game just found are there.)
const RINGS: f32 = 0.95;
const RISEN: f32 = 2.1;
const DIVES: f32 = 2.7;
const OVER: f32 = 3.6;
/// How long the doors take to go down as the game is found.
const GOES: f32 = 0.28;
/// How long the page's frame then takes to draw in to the great screen's place.
const LANDS: f32 = 0.85;
/// How long the page waits for its world before the sun rises without it (seconds).
const PATIENCE: f64 = 1.8;
/// A key or a click ends the moment from then on: one that found the game does not.
const SKIPS: f32 = 0.3;

/// The page as it stands: its world, what was found when, and what looks for the game meanwhile.
#[derive(Default)]
pub(crate) struct Start {
    world: Option<Orbit>,
    /// How far the sun is up; none before the page has been shown.
    sun: Option<f32>,
    /// A door was pointed at in the last frame.
    stirred: bool,
    moment: Moment,
    /// The doors as they last stood, with where: they go as the game is found.
    doors: Vec<(Door, Rect)>,
    /// What is held over the window, looked at once.
    held: Option<Held>,
    /// The page answers for what is held over the window: the plate that says what files do is not needed.
    pub(crate) answers: bool,
    /// Looks for the game while it is missing.
    pub(crate) seeker: Option<Seeker>,
    /// The moment held so far into it, the folder held over the window, and an installer at work: for
    /// captures.
    pub(crate) captured: Option<f32>,
    pub(crate) captured_over: Option<PathBuf>,
    pub(crate) captured_coming: bool,
}

/// The moment the game is found.
#[derive(Default)]
enum Moment {
    /// None: there is no game yet, or it was there all along.
    #[default]
    None,
    /// Found. `said`: since when the page has said so, and `goes`: since when the sun has been rising, as
    /// somebody is at the window to see it, with where it rose from (all in egui's time); `rang`: it was heard.
    Found { said: Option<f64>, goes: Option<(f64, f32)>, rang: bool },
    /// The great screen has taken over since then, its frame this wide and tall at first, the last of the sky in it.
    Lands { since: f64, from: Vec2, sky: Option<TextureHandle> },
}

/// A folder held over the window.
struct Held {
    path: PathBuf,
    /// The game is in it, or what it lacks.
    game: Result<(), Vec<String>>,
}

/// The great screen as this page hands over to it.
pub(super) struct Landing {
    /// How far it has come (0 to 1).
    k: f32,
    across: f32,
    from: f32,
    sky: Option<TextureHandle>,
}

impl Landing {
    /// Where the great screen's frame is, on its way from the whole of the first screen (its upper left at `at`) to its
    /// `own` place.
    pub(super) fn frame(&self, at: egui::Pos2, own: Rect) -> Rect {
        let k = motion::in_out_cubic(self.k);
        let whole = Rect::from_min_size(at, vec2(self.across, self.from));
        Rect::from_min_max(whole.min + (own.min - whole.min) * k, whole.max + (own.max - whole.max) * k)
    }

    /// How far its words and buttons have come in.
    pub(super) fn words(&self) -> f32 {
        motion::smooth((self.k - 0.45) / 0.55)
    }

    /// The last of the sky, over the land that rises in `inside`.
    pub(super) fn paint(&self, painter: &Painter, inside: Rect) {
        if let Some(sky) = &self.sky {
            let left = 1.0 - motion::smooth(self.k / 0.8);
            painter.image(sky.id(), inside, deck::window(sky.size_vec2(), inside, 1.0, Vec2::ZERO), Color32::WHITE.gamma_multiply(left));
        }
    }
}

impl Start {
    /// The game was found where there was none: the page shows it, unless nothing is to move (`reduced`).
    pub(crate) fn game_found(&mut self, reduced: bool) {
        self.moment = if reduced { Moment::None } else { Moment::Found { said: None, goes: None, rang: false } };
    }

    /// Whether the page shows that the game was found (or is about to): the Play page waits.
    pub(crate) fn tells(&self) -> bool {
        self.captured.is_some() || matches!(self.moment, Moment::Found { .. })
    }

    /// The page is left, or the game is gone again: nothing to go on with.
    pub(crate) fn leave(&mut self) {
        self.moment = Moment::None;
        (self.held, self.answers) = (None, false);
        if let Some(world) = &mut self.world {
            world.close();
        }
    }

    /// The great screen's way down from this page, as long as it takes.
    pub(super) fn landing(&mut self, ctx: &Context) -> Option<Landing> {
        let Moment::Lands { since, from, sky } = &self.moment else { return None };
        let k = motion::progress(ctx.input(|i| i.time), *since, LANDS);
        if k >= 1.0 || motion::reduced(ctx) {
            self.moment = Moment::None;
            return None;
        }
        ctx.request_repaint();
        Some(Landing { k, across: from.x, from: from.y, sky: sky.clone() })
    }

    /// Since when the great screen has been there (egui's time), as the page hands over to it.
    pub(super) fn landed(&self) -> Option<f64> {
        if let Moment::Lands { since, .. } = self.moment { Some(since) } else { None }
    }

    /// Whether the page's world is as it was asked for (captures).
    pub(crate) fn ready(&self) -> bool {
        self.world.as_ref().is_none_or(|world| world.idle())
    }
}

/// What a door shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    /// To be got: an arrow down into a tray.
    Get,
    Folder,
    /// There already.
    Found,
}

/// A way to the game: a bay of the frame, dark glass over the world, pressed as a whole, but for the strip along its
/// foot, which is a press of its own.
#[derive(Clone, Debug)]
struct Door {
    sign: Sign,
    /// What it is for, over its name (marked for translation); and what a screen reader calls it.
    caption: &'static str,
    name: &'static str,
    spoken: &'static str,
    tip: &'static str,
    action: Action,
    /// It leads out of the launcher.
    away: bool,
    /// The way on: a light behind it.
    leads: bool,
    below: Option<Below>,
}

#[derive(Clone, Debug)]
struct Below {
    label: &'static str,
    tip: &'static str,
    action: Action,
}

/// The ways to the game: the shops and the player's own folder where none was found; with the folder in the
/// settings not one (`invalid`), the install found besides it (`other`: where the launcher found it), or
/// else a folder first.
fn doors(invalid: bool, other: Option<InstallSource>) -> Vec<Door> {
    let folder = Door {
        sign: Sign::Folder,
        caption: n("IT IS ON THIS COMPUTER"),
        name: n("CHOOSE FOLDER…"),
        spoken: n("CHOOSE FOLDER…"),
        tip: n(r"Pick the folder that contains totala1.hpi, such as C:\GOG Games\Total Annihilation, or Total Annihilation in Steam's steamapps\common folder."),
        action: Action::BrowseInstall,
        away: false,
        leads: false,
        below: Some(Below { label: n("LOOK AGAIN"), tip: n("Look for the game again (F5)"), action: Action::Rescan }),
    };
    if let Some(source) = other.filter(|_| invalid) {
        let found = Door {
            sign: Sign::Found,
            caption: detect::source_label(source),
            name: n("USE DETECTED INSTALL"),
            spoken: n("USE DETECTED INSTALL"),
            tip: n("Go back to automatic detection"),
            action: Action::UseAutoDetect,
            away: false,
            leads: true,
            below: None,
        };
        return vec![found, folder];
    }
    let shop = |name, spoken, store: &str, tip, open| Door {
        sign: Sign::Get,
        caption: n("GET THE GAME"),
        name,
        spoken,
        tip: n("Total Annihilation: Commander Pack, from GOG.com or Steam: the base game plus The Core Contingency and Battle Tactics."),
        action: Action::OpenUrl(store.into()),
        away: true,
        leads: !invalid,
        below: Some(Below { label: n("ALREADY BOUGHT? INSTALL IT"), tip, action: open }),
    };
    let shops = [
        shop("GOG.com", n("GET IT ON GOG"), install::GOG_STORE_URL, n("Shows the game in GOG Galaxy, where you can install it if you own it"), Action::OpenGalaxy),
        shop("Steam", n("GET IT ON STEAM"), install::STEAM_STORE_URL, n("Shows the game in your Steam library, where you can install it if you own it"), Action::OpenSteam),
    ];
    if invalid {
        let forget = Below { label: n("FORGET THIS FOLDER"), tip: n("Go back to automatic detection"), action: Action::UseAutoDetect };
        std::iter::once(Door { leads: true, below: Some(forget), ..folder }).chain(shops).collect()
    } else {
        shops.into_iter().chain([folder]).collect()
    }
}

/// How the page stands in its window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    /// The frame's height, and how far inside it the words stand.
    tall: f32,
    inset: Vec2,
    /// The doors in a row, or one under another; each so large, the strip along its foot so high.
    row: bool,
    door: Vec2,
    strip: f32,
    /// There is the room for the line over the doors.
    line: bool,
}

impl Plan {
    /// The narrowest a door is in a row of them.
    const NARROWEST: f32 = 170.0;
    /// The line over the doors, with the space under it.
    const LINE: f32 = 28.0;

    /// For a page `width` across, `page` of it in sight, `words` tall over so many `doors`, its frame of `weight`: it
    /// fills what is in sight, no taller than suits its width, and never less than what stands in it.
    fn of(width: f32, page: f32, words: f32, doors: usize, weight: f32) -> Plan {
        let low = page < 430.0;
        let inset = vec2(steel::half(weight) + if low { space::M } else { space::XL }, steel::half(weight) + if low { space::S } else { space::L });
        let count = doors.max(1) as f32;
        let row = width / count >= Self::NARROWEST;
        let strip = if page < 330.0 { 24.0 } else { 28.0 };
        let door = if row {
            let plate = if page < 330.0 { 50.0 } else if low { 60.0 } else { 78.0 + ((width / count - 240.0) * 0.12).clamp(0.0, 20.0) };
            vec2(width / count, (plate + strip + steel::half(weight)).round())
        } else {
            vec2(width, 48.0 + strip)
        };
        let line = page >= 330.0 || !row;
        let least = inset.y + words + space::L + if line { Self::LINE } else { 0.0 } + if row { door.y } else { count * door.y };
        Plan { tall: page.min(width * 0.66).max(least).round(), inset, row, door, strip, line }
    }

    /// How much of the frame's foot so many doors take.
    fn taken(&self, count: usize) -> f32 { if self.row { self.door.y } else { count as f32 * self.door.y } }

    /// Where the doors stand in the `frame` (the line its conduits run along).
    fn doors(&self, frame: Rect, count: usize) -> Vec<Rect> {
        let top = frame.max.y - self.taken(count);
        (0..count).map(|k| {
            let by = if self.row { vec2(k as f32 * self.door.x, 0.0) } else { vec2(0.0, k as f32 * self.door.y) };
            Rect::from_min_size(pos2(frame.min.x, top) + by, self.door).round_ui()
        }).collect()
    }
}

impl LauncherApp {
    /// The page with no game found; or, with the `install` that was, the moment that shows it.
    pub(super) fn start_page(&mut self, ui: &mut Ui, install: Option<&TaInstall>) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let width = ui.available_width();
        // (A new version's card stands under the frame, on the first screen as well.)
        let margin = crate::app::page_margin(crate::app::compact_layout(ctx.content_rect().size()));
        let page = ui.clip_rect().height() - 2.0 * margin - self.card_under(&ctx);
        let (invalid, missing) = match &self.detection.result {
            Err(InstallError::Invalid { path, missing }) => (Some(path.clone()), missing.clone()),
            _ => (None, Vec::new()),
        };
        let other = self.detection.suggestion.as_ref().map(|found| (found.root.clone(), found.source));
        let doors = if install.is_some() { Vec::new() } else { doors(invalid.is_some(), other.as_ref().map(|(_, source)| *source)) };
        let measured = Id::new(("launcher_start_words", install.is_some()));
        let words: f32 = ctx.data(|d| d.get_temp(measured)).unwrap_or(0.0);
        let weight = FramePlan::of(&ctx).weight();
        let plan = Plan::of(width, page, words, if install.is_some() { self.start.doors.len().max(3) } else { doors.len() }, weight);
        let rect = ui.allocate_exact_size(vec2(width, plan.tall), Sense::hover()).0.round_ui();
        let painter = ui.painter().clone();
        let mut glass = Works::new(&ctx, weight);
        glass.of(rect.expand(steel::reach(weight))).glass(rect, PANEL);
        painter.add(glass.done());
        let content = rect.shrink2(plan.inset);

        // How far things have come: since the game was found, and since the sun began to rise.
        self.held_folder(&ctx, install.is_some());
        let (said, goes) = match (&mut self.start.moment, self.start.captured) {
            (_, Some(at)) => (at + 1.0, at),
            (Moment::Found { said, goes, .. }, None) => ((now - *said.get_or_insert(now)) as f32, goes.map_or(0.0, |(since, _)| (now - since) as f32)),
            _ => (0.0, 0.0),
        };
        let dive = motion::in_out_cubic((goes - DIVES) / (OVER - DIVES));
        let sun = self.rising(&ctx, install.is_some(), goes);
        let sky = painter.with_clip_rect(painter.clip_rect().intersect(rect));
        let there = self.paint_world(ui, &sky, rect, sun, dive);
        let ground = sky.add(Shape::Noop);
        let mut works = Works::new(&ctx, weight);
        works.of(rect.expand(steel::reach(weight))).shade_inside(rect, 16.0 * weight, 0.8);
        painter.add(works.done());

        // What is wanted, over the stars; or what was found.
        let lines = if width < 620.0 { content.width() } else { (width * 0.5).clamp(400.0, 640.0).min(content.width()) };
        let mut column = ui.new_child(UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
        column.set_max_width(lines);
        let title = (28.0 + 18.0 * ((plan.tall - 260.0) / 300.0)).clamp(26.0, 46.0);
        let laid = match install {
            Some(install) => {
                column.multiply_opacity(motion::smooth((said - 0.1) / 0.3) * (1.0 - motion::smooth((goes - DIVES) / 0.35)));
                column.vertical(|ui| self.found_words(ui, install, title)).response.rect
            }
            None => column.vertical(|ui| self.wanted_words(ui, invalid.as_deref(), &missing, other.as_ref(), title, page < 230.0)).response.rect,
        };
        if (laid.height() - words).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(measured, laid.height()));
            ctx.request_repaint();
        }
        sky.set(ground, over_the_stars(rect, laid));

        if let Some(install) = install {
            self.leaving_doors(ui, said, &plan, rect, weight);
            counted_off(ui, content.with_min_y(content.center().y), install, goes, dive);
        } else {
            self.the_doors(ui, &doors, &plan, rect, weight);
        }
        // (The frame over all of it: a door goes down behind its lower conduit.)
        let mut works = Works::new(&ctx, weight);
        works.frame(rect.expand(steel::reach(weight)));
        ui.painter().add(works.done());
        ta_ui::seasonal::frame_on(ui.painter(), rect, weight, Default::default());
        if install.is_some() { self.tell_on(ui, goes, there, rect); }
    }

    /// The room a new version's card takes under the frame, as it was measured the frame before.
    fn card_under(&self, ctx: &Context) -> f32 {
        ctx.data(|d| d.get_temp::<f32>(Id::new("launcher_start_card"))).unwrap_or(0.0).min(ctx.content_rect().height() * 0.3)
    }

    /// The card of a new version, under the frame.
    pub(super) fn start_card(&mut self, ui: &mut Ui) {
        let top = ui.cursor().top();
        // (Nothing at all without one: the page fits its room to the point.)
        if self.update_stands() {
            super::play::gap(ui, space::XL);
            self.update_card(ui);
        }
        let took = ui.cursor().top() - top;
        let id = Id::new("launcher_start_card");
        if (ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0) - took).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(id, took));
            ui.ctx().request_repaint();
        }
    }

    /// Whether the game's files are on their way: an installer is at work.
    fn coming(&mut self) -> bool {
        self.start.captured_coming || self.start.seeker.as_mut().is_some_and(|seeker| seeker.sees() == Sight::Coming)
    }

    /// Where the sun is this frame: going to where what the player does has it, or up.
    fn rising(&mut self, ctx: &Context, found: bool, goes: f32) -> f32 {
        let capture = self.capture.is_some();
        let good = self.start.held.as_ref().is_some_and(|held| held.game.is_ok()) || !found && self.coming();
        let was = self.start.sun.unwrap_or(NIGHT);
        let sun = if found {
            let from = match self.start.moment {
                Moment::Found { goes: Some((_, from)), .. } => from,
                _ if self.start.captured.is_some() => NIGHT,
                _ => was,
            };
            motion::lerp(from, DAY, motion::in_out_cubic((goes - 0.1) / (RISEN - 0.1)))
        } else {
            let target = if good { GLINTS } else if self.start.stirred { STIRS } else { NIGHT };
            let left = target - was;
            if capture || motion::reduced(ctx) || left.abs() < 0.002 {
                target
            } else {
                ctx.request_repaint();
                was + left * (1.0 - (-ctx.input(|i| i.stable_dt).min(0.05) * 2.8).exp())
            }
        };
        self.start.sun = Some(sun);
        sun
    }

    /// The world in `inside`, its sun and the eye over it as they stand: live, or as the launcher's own
    /// pictures have it, before that is there and where it cannot be. Whether there is anything to see.
    fn paint_world(&mut self, ui: &Ui, painter: &Painter, inside: Rect, sun: f32, dive: f32) -> bool {
        let ctx = ui.ctx();
        let (now, still, capture) = (ctx.input(|i| i.time), motion::reduced(ctx), self.capture.is_some());
        let (ambient, gentle, folder) = (self.ambient, self.config.gameplay.reduced_flashes, self.store.dir());
        // (With reduced motion the sun stands where it is: a picture does.)
        let live = if still { None } else {
            let world = self.start.world.get_or_insert_with(|| Orbit::new(&folder));
            let (size, rate) = (world.pixels(inside.size(), ctx.pixels_per_point()), world.rate());
            let moves = dive > 0.0 || (sun - NIGHT).abs() > 0.001 && sun < DAY;
            let clock = if capture { 0.0 } else if moves { ambient } else { (ambient * rate).floor() / rate };
            let shot = Shot { come: sun, time: OPENS + clock as f32, aspect: size[0] as f32 / size[1] as f32, dive, gentle, ..Default::default() };
            world.show(ctx, shot, size, !motion::still(ctx) || moves)
        };
        let come = live.as_ref().map_or(0.0, |live| if capture { 1.0 } else { motion::smooth(motion::progress(now, live.since, HAND_OVER)) * (1.0 - live.goes(now)) });
        let mut there = live.is_some();
        if come < 1.0 {
            // (They have no way down: the eye goes in to the limb a little.)
            let part = |size: Vec2| deck::window(size, inside, 1.0 - 0.4 * motion::smooth(dive), vec2(0.1, 0.3) * dive);
            if let Some((night, up)) = self.posters.night(ctx) {
                painter.image(night.id(), inside, part(night.size_vec2()), Color32::from_gray((255.0 * up) as u8));
                there = true;
            }
            let day = motion::smooth((sun - STIRS) / (DAY - STIRS));
            if day > 0.0 && let Some((dawn, up)) = self.posters.world(ctx) {
                painter.image(dawn.id(), inside, part(dawn.size_vec2()), Color32::WHITE.gamma_multiply(day * up));
            }
            if live.is_some() {
                ctx.request_repaint();
            }
        }
        if let Some(live) = &live {
            painter.image(live.texture.id(), inside, deck::window(live.texture.size_vec2(), inside, 1.0, Vec2::ZERO), Color32::WHITE.gamma_multiply(come));
        }
        motion::next_frame(ctx, Duration::from_millis(33));
        there
    }

    /// What is wanted: that there is no game yet, or that the folder in the settings is not one, or what
    /// the folder just chosen lacks, or that the one held over the window is the game's. `brief`: hardly
    /// any room, the sentence that says what the doors do is left out.
    fn wanted_words(&mut self, ui: &mut Ui, invalid: Option<&Path>, missing: &[String], other: Option<&(PathBuf, InstallSource)>, title: f32, brief: bool) {
        let held = self.start.held.as_ref().map(|held| (held.path.clone(), held.game.clone()));
        let coming = held.is_none() && self.coming();
        let (colour, status, heading) = match (&held, invalid) {
            (Some((_, Ok(()))), _) => (GREEN, t("TOTAL ANNIHILATION FOUND"), t("DROP IT HERE")),
            (Some((_, Err(_))), _) => (WARN, t("NOT THE GAME'S FOLDER"), t("TOTAL ANNIHILATION REQUIRED")),
            _ if coming => (GREEN, t("TOTAL ANNIHILATION FOUND"), t("ALMOST THERE")),
            (None, Some(_)) => (RED, t("GAME FOLDER INVALID"), t("GAME FOLDER NOT USABLE")),
            (None, None) => (WARN, t("ORIGINAL GAME NOT FOUND"), t("TOTAL ANNIHILATION REQUIRED")),
        };
        status_line(ui, colour, status);
        const WHY: &str = n("TA Reborn is a new engine for Total Annihilation. It ships none of the original game's content — no units, maps, artwork, sound or music — and plays the data files of your own copy, read in place from its install folder.");
        let heading = widgets::fitted_title(ui, heading, title, TEXT_BRIGHT);
        if invalid.is_none() {
            heading.hover_tip(t(WHY));
        }
        ui.add_space(space::XS);
        match (held, &self.browse_error, invalid) {
            (Some((path, Ok(()))), ..) => { path_label(ui, &path, TEXT_BRIGHT); }
            (Some((path, Err(missing))), ..) => not_the_game(ui, &path, &missing),
            _ if coming => { wrapped(ui, t("It is being installed: this page goes on by itself once all of its files are there."), TEXT); }
            // (The folder just chosen: said until another is, or the game is found.)
            (None, Some((path, missing)), _) => {
                not_the_game(ui, path, missing);
                wrapped(ui, t(r"Pick the folder that contains totala1.hpi, such as C:\GOG Games\Total Annihilation, or Total Annihilation in Steam's steamapps\common folder."), TEXT);
            }
            (None, None, Some(path)) => {
                wrapped(ui, t("The folder in your settings no longer contains Total Annihilation's data files — it may have been moved or uninstalled."), TEXT);
                ui.horizontal_top(|ui| {
                    widgets::status_mark(ui, Mark::Error);
                    ui.vertical(|ui| {
                        path_label(ui, path, TEXT_BRIGHT);
                        ui.label(RichText::new(tf("Missing {files}", &[("files", &missing.join(", "))])).color(RED));
                    });
                });
                if let Some((root, source)) = other {
                    ui.horizontal_top(|ui| {
                        widgets::status_mark(ui, Mark::Ok);
                        ui.vertical(|ui| {
                            path_label(ui, root, TEXT_BRIGHT);
                            ui.label(RichText::new(tf("Valid install detected · {source}", &[("source", &t(detect::source_label(*source)))])).color(GREEN));
                        });
                    });
                }
            }
            (None, None, None) if brief => {}
            (None, None, None) => {
                wrapped(ui, t("TA Reborn plays your own copy of Total Annihilation. Once it is installed, this page finds it by itself."), TEXT).hover_tip(t(WHY));
            }
        }
    }

    /// What was found, and a welcome.
    fn found_words(&self, ui: &mut Ui, install: &TaInstall, title: f32) {
        status_line(ui, GREEN, t("TOTAL ANNIHILATION FOUND"));
        widgets::fitted_title(ui, &self.welcome(), title, TEXT_BRIGHT);
        ui.add_space(space::XS);
        let edition = t(detect::edition_name(&install.content));
        let kind = match install.store.name() {
            Some(store) => format!("{edition} · {store}"),
            None => edition.to_string(),
        };
        over_the_night(ui, RichText::new(kind).font(body(15.0)), TEXT);
        over_the_night(ui, RichText::new(install.root.display().to_string()).font(mono(12.5)), STEEL);
    }

    /// The commander welcomed, by name once there is one.
    pub(super) fn welcome(&self) -> String {
        let name = self.commanders_name().map(ta_ui::i18n::upper);
        match (name, self.veteran()) {
            (Some(name), false) => tf("WELCOME, {name}", &[("name", &name)]),
            (Some(name), true) => tf("WELCOME BACK, {name}", &[("name", &name)]),
            (None, _) => t("WELCOME, COMMANDER").to_string(),
        }
    }

    /// The doors in the frame's lowest bays, and over them that the folder can be dropped, and where the launcher has
    /// looked. What is on them comes in one after another as the page opens.
    fn the_doors(&mut self, ui: &mut Ui, doors: &[Door], plan: &Plan, frame: Rect, weight: f32) {
        // (While a folder is held over the window, or the game is being installed, they are not what it is
        // about.)
        let aside = self.start.held.is_some() || self.coming();
        let away = ui.ctx().animate_bool_with_time(Id::new("launcher_start_doors_away"), aside, if motion::reduced(ui.ctx()) { 0.0 } else { 0.2 });
        let places = plan.doors(frame, doors.len());
        the_bays(ui, &places, plan, frame, weight, 0.0);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(frame).layout(Layout::top_down(Align::Min)));
        ui.multiply_opacity(1.0 - 0.65 * away);
        let (mut stirred, mut pressed) = (false, None);
        for (k, (door, &at)) in doors.iter().zip(&places).enumerate() {
            let (on, action) = ta_ui::panel::stagger(&mut ui, self.page_since + 0.12, k, 0.07, Vec2::ZERO, |ui| open_door(ui, door, at, plan.strip, weight, k == 0));
            stirred |= on;
            pressed = pressed.or(action);
        }
        if stirred != self.start.stirred {
            self.start.stirred = stirred;
            ui.ctx().request_repaint();
        }
        let top = places.first().map_or(frame.max.y, |door| door.min.y);
        self.start.doors = doors.iter().cloned().zip(places).collect();
        if let Some(action) = pressed {
            self.push(action);
        }
        if plan.line {
            let foot = top - 7.0;
            self.over_the_doors(&mut ui, Rect::from_min_max(pos2(frame.min.x + plan.inset.x, foot - 20.0), pos2(frame.max.x - plan.inset.x, foot)));
        }
    }

    /// The line over the doors, `at` there: the folder can be dropped anywhere, and where the launcher has looked for
    /// the game (a list of its own, opened from there).
    fn over_the_doors(&mut self, ui: &mut Ui, at: Rect) {
        let mut row = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::right_to_left(Align::Center)));
        if let Err(InstallError::NotFound { searched }) = &self.detection.result {
            let label = tf("SEARCHED {n} LOCATIONS", &[("n", &searched.len())]);
            let link = small_link(&mut row, &label);
            egui::Popup::menu(&link).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).align(egui::emath::RectAlign::TOP_END).show(|ui| {
                ui.set_width(460.0_f32.min(ui.ctx().content_rect().width() - 48.0));
                egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() * 0.45).max(120.0)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for path in searched {
                        path_label(ui, path, STEEL);
                    }
                });
            });
            row.add_space(space::L);
        }
        row.with_layout(Layout::left_to_right(Align::Center), |ui| {
            over_the_night(ui, RichText::new(t("Or drop the game's folder on this window.")).font(body(13.5)), TEXT);
        });
    }

    /// The doors as they stood, going as the game is found: down, behind the frame's lower conduit.
    fn leaving_doors(&mut self, ui: &mut Ui, said: f32, plan: &Plan, frame: Rect, weight: f32) {
        let gone = motion::in_cubic(said / GOES);
        if gone >= 1.0 {
            self.start.doors.clear();
            return;
        }
        if self.start.doors.is_empty() { return; }
        let places: Vec<Rect> = self.start.doors.iter().map(|(_, at)| *at).collect();
        let down = places.iter().map(|at| frame.max.y - at.min.y).fold(0.0, f32::max) * gone;
        the_bays(ui, &places, plan, frame, weight, down);
        let painter = &mut ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
        painter.multiply_opacity(1.0 - gone);
        for (door, at) in &self.start.doors {
            paint_door(ui, painter, door, at.translate(vec2(0.0, down)), plan.strip, weight, Lit::default());
        }
    }

    /// The moment goes on: the sun waits for somebody to be at the window, a key or a click ends it, and at
    /// its end the Play page takes over.
    fn tell_on(&mut self, ui: &Ui, goes: f32, there: bool, frame: Rect) {
        let ctx = ui.ctx();
        let now = ctx.input(|i| i.time);
        // (A film's window need not be in front. And first things first: the commander is made.)
        let seen = (self.film.is_some() || ctx.input(|i| i.viewport().focused.unwrap_or(true))) && !self.dialog_open();
        let Moment::Found { said: Some(said), goes: began, rang } = &mut self.start.moment else { return };
        let Some((since, _)) = *began else {
            let live = self.start.world.as_ref().is_none_or(Orbit::awake);
            if seen && (there && live || now - *said > PATIENCE) {
                *began = Some((now, self.start.sun.unwrap_or(NIGHT)));
            }
            ctx.request_repaint_after(Duration::from_millis(if seen { 16 } else { 250 }));
            return;
        };
        ctx.request_repaint();
        if goes >= RINGS && !std::mem::replace(rang, true) {
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Done);
        }
        // (The land it comes down on, made ready meanwhile.)
        self.ready_the_land(ctx, frame.width());
        let skipped = goes > SKIPS && now > since && ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, repeat: false, .. } | egui::Event::PointerButton { pressed: true, .. })));
        if goes >= OVER || skipped {
            let sky = self.start.world.as_ref().and_then(|world| world.last()).map(|shown| shown.texture.clone()).or_else(|| self.posters.world(ctx).map(|(dawn, _)| dawn));
            self.start.moment = Moment::Lands { since: now, from: frame.size(), sky };
            self.start.doors.clear();
            self.land_from(now);
            if let Some(world) = &mut self.start.world {
                world.close();
            }
        }
    }

    /// Whether the folder held over the window is the game's, looked at once; the page answers for it.
    fn held_folder(&mut self, ctx: &Context, found: bool) {
        let over = |start: &Start| start.captured_over.clone().or_else(|| ctx.input(|i| i.raw.hovered_files.iter().find_map(|file| file.path.clone())));
        let path = if found { None } else { over(&self.start).filter(|path| path.is_dir()) };
        self.start.answers = path.is_some();
        match path {
            Some(path) if self.start.held.as_ref().is_none_or(|held| held.path != path) => {
                let game = match detect::validate_picked(&path) {
                    Picked::Valid { .. } => Ok(()),
                    Picked::Invalid { missing, .. } => Err(missing),
                };
                self.start.held = Some(Held { path, game });
            }
            Some(_) => {}
            None => self.start.held = None,
        }
    }

    /// Lets the graphics card go while nothing moves on the page (each frame, a minimised window's too): the
    /// player is away, getting the game, or has touched nothing for a while.
    pub(crate) fn rest_the_world(&mut self, ctx: &Context) {
        if (!self.in_front || motion::still(ctx)) && self.capture.is_none() && self.film.is_none() && let Some(world) = &mut self.start.world {
            world.rest();
        }
    }

    /// Looks for the game while there is none (each frame, a minimised window's too): found, the page shows
    /// it; and the taskbar's button asks for the player where the window is behind another.
    pub(crate) fn seek_the_game(&mut self, ctx: &Context) {
        let wanted = self.detection.install().is_none() && !self.looks_for_itself_off();
        if wanted != self.start.seeker.is_some() {
            self.start.seeker = wanted.then(|| Seeker::start(self.config.game_dir.clone(), self.detection.suggestion.is_some(), ctx.clone())).flatten();
        }
        let Some(seeker) = &mut self.start.seeker else { return };
        // (Installed while the player was away, it is there as they come back.)
        if ctx.input(|i| i.raw.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(true)))) {
            seeker.look_now();
        }
        if seeker.sees() != Sight::Found {
            return;
        }
        self.start.seeker = None;
        self.rescan();
        if let Some(install) = self.detection.install() {
            log::info!("original game found by itself at {} ({})", install.root.display(), install.source);
            self.tell_found();
            if !ctx.input(|i| i.viewport().focused.unwrap_or(true)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
            }
        }
        ctx.request_repaint();
    }

    /// Not looked for by itself in a capture, a film or a test, nor where it is pretended to be missing.
    fn looks_for_itself_off(&self) -> bool {
        cfg!(test) || self.capture.is_some() || self.film.is_some() || self.pretend_missing
    }

    /// That the game was found, said in a notice where the page does not show it.
    pub(crate) fn tell_found(&mut self) {
        if !(self.start.tells() && self.page == crate::app::Page::Play) {
            let (text, colour) = detect::rescan_notice(&self.detection);
            self.notify(text, colour);
        }
    }
}

/// Lamps in `colour`, and how things stand.
fn status_line(ui: &mut Ui, colour: Color32, status: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (lamps, _) = ui.allocate_exact_size(vec2(19.0, 18.0), Sense::hover());
        let mut works = Works::new(ui.ctx(), 1.0);
        works.lamps(Rect::from_center_size(lamps.center(), vec2(19.0, 14.0)).round_ui(), 3, 3.0, Lamp::of(colour));
        ui.painter().add(works.done());
        let words = widgets::fitted_galley(ui, |size| RichText::new(status).font(label(size)), 12.4, (ui.available_width() - 2.0).max(1.0), 0.8);
        outlined(ui, status, words, CREAM);
    });
}

/// A line over the night: outlined in black, as what stands on the battlefield is; cut short with "…" where its room ends
/// (its words whole to a screen reader).
fn over_the_night(ui: &mut Ui, text: RichText, colour: Color32) -> egui::Response {
    let words = text.text().to_owned();
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), (ui.available_width() - 2.0).max(1.0), egui::TextStyle::Body);
    outlined(ui, &words, galley, colour)
}

/// `galley`, which `words` are laid out in, outlined in its place.
fn outlined(ui: &mut Ui, words: &str, galley: std::sync::Arc<egui::Galley>, colour: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(2.0, 2.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
    if ui.is_rect_visible(rect) {
        metal::outlined(ui.painter(), rect.min + vec2(1.0, 1.0), galley, colour);
    }
    response
}

/// The glass of the doors' bays at `places` and the conduits between them, all of it `down` from there, as much as is in
/// the `frame`. (The night's lights are seen through it.)
fn the_bays(ui: &Ui, places: &[Rect], plan: &Plan, frame: Rect, weight: f32, down: f32) {
    let Some(all) = places.iter().copied().reduce(Rect::union).map(|all| all.translate(vec2(0.0, down))) else { return };
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(frame));
    let mut works = Works::new(ui.ctx(), weight);
    works.of(all).fill(all, Color32::from_rgba_unmultiplied(PANEL.r(), PANEL.g(), PANEL.b(), 218));
    for at in places { works.shade_inside(at.translate(vec2(0.0, down)), 13.0 * weight, 0.75); }
    if plan.row {
        for at in &places[1..] { works.divider(at.min.x, all.min.y, all.max.y); }
        works.divider_across(all.min.y, all.min.x, all.max.x);
    } else {
        for at in places { works.divider_across(at.min.y + down, all.min.x, all.max.x); }
    }
    painter.add(works.done());
}

/// What `path` lacks to be the game's folder.
fn not_the_game(ui: &mut Ui, path: &Path, missing: &[String]) {
    ui.horizontal_top(|ui| {
        widgets::status_mark(ui, Mark::Error);
        wrapped(ui, &tf("{path} is not a Total Annihilation folder (missing {files}).", &[("path", &path.display()), ("files", &missing.join(", "))]), TEXT_BRIGHT);
    });
}

/// The shade the `words` at the head of the picture in `rect` stand on: [`super::land::shade`], upside down.
fn over_the_stars(rect: Rect, words: Rect) -> Shape {
    let over = |y: f32| rect.min.y + rect.max.y - y;
    let mut shade = super::land::shade(rect, Rect::from_min_max(pos2(words.min.x, over(words.max.y)), pos2(words.max.x, over(words.min.y))));
    if let Shape::Mesh(mesh) = &mut shade {
        for vertex in &mut std::sync::Arc::make_mut(mesh).vertices {
            vertex.pos.y = over(vertex.pos.y);
            // (The night behind them is dark already.)
            vertex.color = vertex.color.gamma_multiply(0.8);
        }
    }
    shade
}

/// What the game was found with, a small plate each along the foot of `room`, arriving one after another as the
/// sun comes up (`goes` seconds since), and gone with the way down (`dive`).
fn counted_off(ui: &mut Ui, room: Rect, install: &TaInstall, goes: f32, dive: f32) {
    const TALL: f32 = 32.0;
    let parts: Vec<_> = detect::content_items(&install.content).into_iter().filter(|part| part.present).map(|part| widgets::galley(ui, RichText::new(t(part.label)).font(strong(13.0)).color(CREAM))).collect();
    // (As many a row as fit, the last row at the foot.)
    let mut rows: Vec<Vec<(f32, f32)>> = vec![Vec::new()];
    let mut x = 0.0;
    for words in &parts {
        let wide = words.size().x + 38.0;
        if x > 0.0 && x + wide > room.width() {
            rows.push(Vec::new());
            x = 0.0;
        }
        rows.last_mut().expect("a row").push((x, wide));
        x += wide + space::S;
    }
    let top = room.max.y - rows.len() as f32 * (TALL + space::S) + space::S;
    let places = rows.iter().enumerate().flat_map(|(row, places)| places.iter().map(move |&(x, wide)| Rect::from_min_size(pos2(room.min.x + x, top + row as f32 * (TALL + space::S)), vec2(wide, TALL))));
    let going = 1.0 - motion::smooth(dive * 3.0);
    for (k, (words, at)) in parts.into_iter().zip(places).enumerate() {
        let since = goes - COUNTS.0 - COUNTS.1 * k as f32;
        let come = motion::out_cubic(since / 0.32);
        if come <= 0.0 || going <= 0.0 {
            continue;
        }
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(come * going);
        let at = at.translate(vec2(0.0, 12.0 * (1.0 - come))).round_ui();
        let mut works = Works::new(ui.ctx(), 0.62);
        works.of(at).glass(at.shrink(2.0), PANEL);
        works.slim(at);
        works.one_lamp(Rect::from_center_size(pos2(at.min.x + 15.0, at.center().y), vec2(5.0, 14.0)).round_ui(), motion::smooth((since - 0.12) / 0.2), Lamp::Green);
        painter.add(works.done());
        painter.galley(level_with(&words, at.min.x + 25.0, at.center().y), words, CREAM);
    }
}

/// How far a door is lit (each 0 to 1): its own press, and the strip along its foot.
#[derive(Clone, Copy, Default)]
struct Lit {
    press: f32,
    strip: f32,
    down: bool,
}

/// A door laid out `at`: whether it is pointed at (or has the keys), and what a press on it asks for.
/// `first`: where a gamepad's first move goes.
fn open_door(ui: &mut Ui, door: &Door, at: Rect, strip: f32, weight: f32, first: bool) -> (bool, Option<Action>) {
    let ctx = ui.ctx().clone();
    let id = Id::new(("launcher_start_door", door.name));
    let seam = door.seam(at, strip, weight);
    let press = ui.interact(Rect::from_min_max(at.min, pos2(at.max.x, seam)), id, Sense::click());
    press.widget_info(|| WidgetInfo::labeled(if door.away { WidgetType::Link } else { WidgetType::Button }, ui.is_enabled(), t(door.spoken)));
    if first {
        crate::pad::main_action(&ctx, id);
    }
    let below = door.below.as_ref().map(|below| {
        let response = ui.interact(Rect::from_min_max(pos2(at.min.x, seam), at.max), id.with("below"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), t(below.label)));
        (below, response)
    });
    let mut asked = None;
    let on = |response: &egui::Response| response.hovered() || response.has_focus();
    let (over, under) = (on(&press), below.as_ref().is_some_and(|(_, response)| on(response)));
    let light = |salt: &str, on: bool| motion::smooth(ctx.animate_bool_with_time(id.with(salt), on, if motion::reduced(&ctx) { 0.0 } else { 0.18 }));
    let lit = Lit {
        press: light("press", over),
        strip: light("strip", under),
        down: press.is_pointer_button_down_on() || below.as_ref().is_some_and(|(_, response)| response.is_pointer_button_down_on()),
    };
    paint_door(ui, &ui.painter().clone(), door, at, strip, weight, lit);
    let inside = at.shrink(steel::half(weight));
    for (response, rect) in [(Some(&press), inside.with_max_y(seam.min(inside.max.y))), (below.as_ref().map(|(_, response)| response), inside.with_min_y(seam))] {
        if let Some(response) = response {
            widgets::reveal_focus(ui, response);
            widgets::focus_ring(ui, response, rect.shrink(2.0));
        }
    }
    if press.clicked() {
        ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::BigButton);
        asked = Some(door.action.clone());
    }
    press.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t(door.tip));
    if let Some((below, response)) = below {
        if response.clicked() {
            ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Button);
            asked = Some(below.action.clone());
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t(below.tip));
    }
    (over || under, asked)
}

impl Door {
    /// Where the strip along its foot begins, in the bay it has.
    fn seam(&self, bay: Rect, strip: f32, weight: f32) -> f32 {
        bay.max.y - if self.below.is_some() { strip + steel::half(weight) } else { 0.0 }
    }
}

/// A door painted in its `bay`, as far as it is `lit`.
fn paint_door(ui: &Ui, painter: &Painter, door: &Door, bay: Rect, strip: f32, weight: f32, lit: Lit) {
    let seam = door.seam(bay, strip, weight);
    let (plate, foot) = (bay.with_max_y(seam), bay.with_min_y(seam).with_max_y(bay.max.y - if door.below.is_some() { steel::half(weight) } else { 0.0 }));
    // The way on has a light behind it; what is pointed at is lit from its foot up.
    let glow = lit.press.max(if door.leads { 0.4 } else { 0.0 });
    if glow > 0.0 { painter.add(metal::vgrad(plate, WASH.gamma_multiply(0.1 * glow), WASH.gamma_multiply(0.62 * glow))); }
    if door.below.is_some() {
        painter.rect_filled(foot, 0.0, Color32::from_black_alpha(90));
        if lit.strip > 0.0 { painter.add(metal::vgrad(foot, WASH.gamma_multiply(0.2 * lit.strip), WASH.gamma_multiply(0.62 * lit.strip))); }
        painter.hline(foot.x_range().shrink(steel::half(weight)), seam, Stroke::new(1.0, LINE));
    }
    let pressed = if lit.down { 1.0 } else { 0.0 };

    // Its sign in a small frame of its own, where there is the room beside its name.
    let mut left = bay.min.x + steel::half(weight) + by(weight, 11.0, 16.0);
    if plate.width() >= 200.0 && plate.height() >= 44.0 {
        let side = (plate.height() * 0.58).clamp(30.0, 48.0).round();
        let socket = Rect::from_min_size(pos2(left, plate.center().y - side / 2.0), Vec2::splat(side)).round_ui();
        let mut works = Works::new(ui.ctx(), 0.62);
        works.glass(socket.shrink(2.0), PANEL.lerp_to_gamma(LIVE_DEEP, glow));
        works.slim(socket);
        painter.add(works.done());
        paint_sign(painter, door.sign, socket.center() + vec2(0.0, pressed), side / 31.0, CREAM.lerp_to_gamma(CREAM_BRIGHT, lit.press));
        left = socket.max.x + by(weight, 11.0, 15.0);
    }
    let room = bay.max.x - steel::half(weight) - left - if door.away { 32.0 } else { 12.0 };
    let caption = widgets::fitted_galley(ui, |size| RichText::new(t(door.caption)).font(label(size)), by(weight, 10.0, 11.5), room, 0.75);
    let large = if plate.height() >= 74.0 { 19.0 } else { 16.0 };
    let name = widgets::fitted_galley(ui, |size| RichText::new(t(door.name)).font(strong(size)), large, room, 0.6);
    // (A capital's accent stays clear of what hangs under the line over it.)
    let under = caption.size().y + 1.0 + (caption.mesh_bounds.max.y - caption.size().y - name.mesh_bounds.min.y + 1.0).max(0.0);
    let top = plate.center().y - (under + name.size().y) / 2.0;
    painter.galley_with_override_text_color(pos2(left, top).round_ui(), caption, STEEL.lerp_to_gamma(CREAM, lit.press));
    let place = pos2(left, top + under + pressed).round_ui();
    painter.galley_with_override_text_color(place + vec2(1.0, 1.0), name.clone(), Color32::from_black_alpha(220));
    painter.galley_with_override_text_color(place, name, CREAM.lerp_to_gamma(CREAM_BRIGHT, glow));
    if door.away {
        // (Out of the launcher: an arrow up and away.)
        let c = pos2(bay.max.x - steel::half(weight) - 16.0, plate.min.y + steel::half(weight) + 16.0) + vec2(1.5, -1.5) * lit.press;
        let stroke = Stroke::new(1.6, STEEL.lerp_to_gamma(CREAM_BRIGHT, lit.press));
        painter.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
        painter.add(Shape::line(vec![c + vec2(-2.0, -4.0), c + vec2(4.0, -4.0), c + vec2(4.0, 2.0)], stroke));
    }
    if let Some(below) = &door.below {
        let words = widgets::fitted_galley(ui, |size| RichText::new(t(below.label)).font(label(size)), 11.0, foot.width() - 2.0 * steel::half(weight) - 14.0, 0.72);
        let at = level_with(&words, foot.center().x - words.size().x / 2.0, foot.center().y);
        painter.galley_with_override_text_color(at, words, STEEL.lerp_to_gamma(CREAM, 0.35).lerp_to_gamma(CREAM_BRIGHT, lit.strip));
    }
}

/// What a door leads to, `c` its middle (`scale` 1 for a socket 15 points in radius).
fn paint_sign(painter: &Painter, sign: Sign, c: egui::Pos2, scale: f32, colour: Color32) {
    let p = |x: f32, y: f32| c + vec2(x, y) * scale;
    match sign {
        Sign::Folder => widgets::paint_glyph(painter, Glyph::Folder, c, 1.15 * scale, colour),
        Sign::Found => widgets::paint_glyph(painter, Glyph::Tick, c, 1.2 * scale, colour),
        Sign::Get => {
            let stroke = Stroke::new(1.8 * scale, colour);
            painter.line_segment([p(0.0, -7.0), p(0.0, 2.0)], stroke);
            painter.add(Shape::line(vec![p(-3.8, -1.6), p(0.0, 2.4), p(3.8, -1.6)], stroke));
            painter.add(Shape::line(vec![p(-6.8, 2.6), p(-6.8, 6.4), p(6.8, 6.4), p(6.8, 2.6)], stroke));
        }
    }
}

/// A link in small capitals over the picture.
fn small_link(ui: &mut Ui, label: &str) -> egui::Response {
    let words = widgets::galley(ui, RichText::new(label).font(crate::theme::label(11.0)));
    let (rect, response) = ui.allocate_exact_size(words.size() + vec2(4.0, 6.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), 0.12);
    let at = rect.min + vec2(2.0, 3.0);
    if hot > 0.01 {
        ui.painter().hline(at.x..=at.x + words.size().x * hot, at.y + words.size().y, Stroke::new(1.0, CREAM.gamma_multiply(0.9)));
    }
    metal::outlined(ui.painter(), at, words, CREAM.lerp_to_gamma(CREAM_BRIGHT, hot));
    widgets::focus_ring(ui, &response, rect);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::driven::{Driven, in_every_language};
    use crate::app::Page;
    use crate::launch::GameState;
    use egui::Key;

    fn found_at(root: &str, source: InstallSource) -> TaInstall {
        TaInstall { root: root.into(), source, content: Default::default(), store: install::Store::Gog, build: None }
    }

    /// The two shops and the player's own folder where there is no game; with the folder in the settings not
    /// one, another first, and the shops still there, or the game found besides it: that one first, whatever
    /// else there is. The way on is the one with a light behind it.
    #[test]
    fn the_doors_are_what_leads_to_the_game() {
        let told = |doors: Vec<Door>| doors.into_iter().map(|door| (door.name, door.leads, door.below.map(|below| below.label))).collect::<Vec<_>>();
        assert_eq!(told(doors(false, None)), [("GOG.com", true, Some("ALREADY BOUGHT? INSTALL IT")), ("Steam", true, Some("ALREADY BOUGHT? INSTALL IT")), ("CHOOSE FOLDER…", false, Some("LOOK AGAIN"))]);
        assert_eq!(told(doors(true, None)), [("CHOOSE FOLDER…", true, Some("FORGET THIS FOLDER")), ("GOG.com", false, Some("ALREADY BOUGHT? INSTALL IT")), ("Steam", false, Some("ALREADY BOUGHT? INSTALL IT"))]);
        assert_eq!(told(doors(true, Some(InstallSource::GogRegistry))), [("USE DETECTED INSTALL", true, None), ("CHOOSE FOLDER…", false, Some("LOOK AGAIN"))]);
        // (Two doors to the shops, told apart by what a screen reader calls them.)
        let shops: Vec<_> = doors(false, None).into_iter().take(2).map(|door| (door.spoken, door.away)).collect();
        assert_eq!(shops, [("GET IT ON GOG", true), ("GET IT ON STEAM", true)]);
    }

    /// The page in every window the launcher may have, in every language: none of its words over others or
    /// cut short by its frame, and every door pressed with the keys, in sight as it has them. In the smallest
    /// window the doors are whole on the first screen.
    #[test]
    fn the_page_with_no_game_stands_in_every_window() {
        in_every_language("pages::start::tests::the_page_with_no_game_stands_in_every_window", || {
            let (mut launcher, _, _) = Driven::new("no_game", &["Commander"], vec2(940.0, 600.0));
            let states: [(&str, fn(&mut Driven)); 6] = [
                ("none found", |_| {}),
                ("on its way", |launcher| launcher.app.start.captured_coming = true),
                ("a folder that is not one", |launcher| {
                    launcher.app.start.captured_coming = false;
                    launcher.app.browse_error = Some((PathBuf::from(r"C:\Users\Somebody\Documents\My Games"), install::REQUIRED_FILES.iter().map(|file| file.to_string()).collect()));
                }),
                ("the folder in the settings gone", |launcher| {
                    launcher.app.browse_error = None;
                    launcher.app.detection.result = Err(InstallError::Invalid { path: PathBuf::from(r"D:\Old\Total Annihilation"), missing: vec!["totala1.hpi".into(), "totala2.hpi".into()] });
                }),
                ("another found besides it", |launcher| launcher.app.detection.suggestion = Some(found_at(r"C:\GOG Games\Total Annihilation", InstallSource::GogRegistry))),
                ("found", |launcher| {
                    launcher.with_a_game();
                    launcher.app.start.captured = Some(2.4);
                }),
            ];
            for (state, put) in states {
                put(&mut launcher);
                for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(940.0, 600.0), 2.0), (vec2(1120.0, 720.0), 1.0), (vec2(1600.0, 900.0), 1.0)] {
                    (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                    for _ in 0..2 { launcher.settle(); }
                    let at = format!("{state} at {pixels:?} x{scale}");
                    let over = launcher.collisions();
                    assert!(over.is_empty(), "{at}: {over:?}");
                    let doors: Vec<Door> = launcher.app.start.doors.iter().map(|(door, _)| door.clone()).collect();
                    if state != "found" { assert!(doors.len() >= 2, "{at}"); }
                    for (k, door) in doors.iter().enumerate() {
                        let name = t(door.spoken);
                        if scale == 1.0 {
                            let (door, view) = (launcher.named(name).unwrap_or_else(|| panic!("{name}, {at}")).rect, launcher.in_sight(name));
                            assert!(view.contains_rect(door), "{at}: {name} {door:?} in {view:?}");
                        }
                        launcher.focus_on(name);
                        launcher.settle();
                        let (rect, view) = (launcher.named(name).unwrap().rect, launcher.in_sight(name));
                        assert!(view.expand(0.5).contains_rect(rect), "{at}: {name} {rect:?} as it has the keys, in {view:?}");
                        // (Its own words whole on it, and the strip's along its foot.)
                        let plate = launcher.app.start.doors[k].1;
                        for words in [door.caption, door.name].into_iter().chain(door.below.as_ref().map(|below| below.label)).map(t) {
                            assert!(launcher.words.iter().any(|word| word.text == words && word.lines == 1 && plate.translate(rect.min - plate.min).expand(1.0).contains_rect(word.rect)), "{at}: {words} on {name}");
                        }
                    }
                }
            }
            launcher.done();
        });
    }

    /// The moment the game is found, on the page it was missing on: seen once, by its commander, from the
    /// sun's first light to the Play page's great screen, then the page as it always is. Nothing starts meanwhile, whatever is
    /// pressed; a key ends it. With reduced motion, or on another page, the ready page is simply there.
    #[test]
    fn the_moment_the_game_is_found_is_seen_once() {
        let begin = |name: &str| {
            let (mut launcher, _, _) = Driven::new(name, &["Aria"], vec2(1120.0, 720.0));
            assert!(launcher.named("CHOOSE FOLDER…").is_some() && launcher.play().is_none());
            launcher.app.config.gameplay.reduced_motion = false;
            launcher.install_a_game();
            launcher
        };
        let play = |launcher: &Driven| launcher.play().is_some();
        let nothing_started = |launcher: &Driven| assert!(matches!(launcher.app.game, GameState::Idle), "{:?}", launcher.app.game);

        let mut launcher = begin("found_moment");
        launcher.app.rescan();
        launcher.settle();
        assert!(launcher.app.start.tells() && !play(&launcher));
        // (Until its pictures are there, the sun waits; a key that comes with it does not end it.)
        launcher.until(|launcher| matches!(launcher.app.start.moment, Moment::Found { goes: Some(_), .. }));
        launcher.tap(Key::Enter);
        assert!(launcher.app.start.tells());
        nothing_started(&launcher);
        launcher.wait(0.8);
        assert!(launcher.says("WELCOME, ARIA") && launcher.says("TOTAL ANNIHILATION FOUND"));
        for _ in 0..3 { launcher.wait(0.8); }
        assert!(launcher.app.start.tells() && !play(&launcher), "on its way down");
        launcher.wait(0.8);
        assert!(!launcher.app.start.tells() && launcher.app.start.landed().is_some());
        launcher.frame(Vec::new());
        assert!(play(&launcher), "the Play page has taken over");
        launcher.wait(1.0);
        launcher.settle();
        assert!(launcher.app.start.landed().is_none());
        nothing_started(&launcher);
        launcher.app.rescan();
        launcher.settle();
        assert!(!launcher.app.start.tells(), "not again");
        launcher.done();

        // A key ends it once the sun is on its way.
        let mut launcher = begin("found_moment_ended");
        launcher.app.rescan();
        launcher.until(|launcher| matches!(launcher.app.start.moment, Moment::Found { goes: Some(_), .. }));
        launcher.wait(0.6);
        launcher.tap(Key::Enter);
        assert!(!launcher.app.start.tells());
        nothing_started(&launcher);
        launcher.done();

        // With reduced motion the ready page is there at once; and so it is on the way back from another page.
        let mut launcher = begin("found_moment_still");
        launcher.app.config.gameplay.reduced_motion = true;
        launcher.app.rescan();
        launcher.frame(Vec::new());
        assert!(!launcher.app.start.tells() && launcher.app.start.landed().is_none() && play(&launcher));
        launcher.done();
        let mut launcher = begin("found_moment_elsewhere");
        launcher.app.open_page(Page::Settings);
        launcher.settle();
        launcher.app.rescan();
        launcher.app.tell_found();
        assert!(launcher.app.last_notice_words().is_some_and(|(words, _)| words.contains("Found Total Annihilation")));
        launcher.app.open_page(Page::Play);
        launcher.settle();
        assert!(!launcher.app.start.tells() && play(&launcher));
        launcher.done();
        // Left for another page before it was over: it is.
        let mut launcher = begin("found_moment_left");
        launcher.app.rescan();
        launcher.settle();
        launcher.app.open_page(Page::Maps);
        launcher.settle();
        assert!(!launcher.app.start.tells());
        launcher.done();
    }

    /// A folder held over the window is looked at at once, and the page says whether it is the game's; so is
    /// one a folder over the game's. A file is not what the page is about: the plate that says what files do
    /// answers for it.
    #[test]
    fn a_folder_held_over_the_window_is_told_apart() {
        let (mut launcher, _, _) = Driven::new("held_over", &["Commander"], vec2(1120.0, 720.0));
        let game = launcher.install_a_game();
        launcher.app.config.game_dir = None;
        let (empty, file) = (launcher.root.join("empty"), launcher.root.join("some.zip"));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(&file, b"PK").unwrap();
        assert!(launcher.says("TOTAL ANNIHILATION REQUIRED") && !launcher.app.start.answers);
        for folder in [game.clone(), launcher.root.clone()] {
            launcher.over = vec![folder];
            launcher.settle();
            assert!(launcher.says("DROP IT HERE") && launcher.app.start.answers);
        }
        launcher.over = vec![empty];
        launcher.settle();
        assert!(launcher.says("NOT THE GAME'S FOLDER") && launcher.app.start.answers);
        launcher.over = vec![file];
        launcher.settle();
        assert!(!launcher.app.start.answers && launcher.app.start.held.is_none());
        launcher.over.clear();
        launcher.settle();
        assert!(launcher.says("TOTAL ANNIHILATION REQUIRED"));
        launcher.done();
    }

    /// How the page stands: the doors in a row where each is wide enough for its name, else one under
    /// another; along the frame's foot, side by side and under the words, whatever the window.
    #[test]
    fn the_doors_stand_inside_the_frame() {
        for doors in [2, 3] {
            for width in (300..1900).step_by(40).map(|width| width as f32) {
                for page in (150..1300).step_by(50).map(|page| page as f32) {
                    for words in [40.0, 130.0, 260.0] {
                        let weight = if width < 700.0 { 0.62 } else { 1.0 };
                        let plan = Plan::of(width, page, words, doors, weight);
                        let frame = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, plan.tall));
                        let places = plan.doors(frame, doors);
                        let at = format!("{doors} doors in {width} x {page} under {words}: {plan:?} {places:?}");
                        assert_eq!(plan.row, places.windows(2).all(|pair| pair[0].min.y == pair[1].min.y), "{at}");
                        assert!(places.iter().all(|door| frame.expand(1.0).contains_rect(*door) && door.width() >= Plan::NARROWEST - 1.0), "{at}");
                        assert!((places[doors - 1].max.y - frame.max.y).abs() <= 1.0, "{at}");
                        assert!(places.windows(2).all(|pair| !pair[0].shrink(1.0).intersects(pair[1].shrink(1.0))), "{at}");
                        assert!(places.iter().all(|door| door.min.y >= frame.min.y + plan.inset.y + words + space::M), "{at}");
                        assert!(plan.tall <= page.max(words + 4.0 * 80.0 + 120.0), "{at}");
                    }
                }
            }
        }
    }
}
