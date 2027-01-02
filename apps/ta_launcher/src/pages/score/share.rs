//! A score to be shown around: a card, as a picture of 1600 by 900 with a scene of the run, its class and
//! what it was made on, to be copied or saved. It is drawn on a thread of its own, in a context of its own
//! and without a graphics card (`ta_ui::raster`): the same from every window, at every interface scale. In
//! its dialog it is a plate that turns to the pointer, with a gleam across it.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use egui::{ColorImage, TextureFilter, TextureOptions};
use ta_config::benchmark::Tier;
use ta_ui::panel::{Exit, Panel};

use super::*;
use crate::app::{Action, LauncherApp};
use ta_ui::raster;

/// The card in points, and the pixels a point has on it.
const SIZE: Vec2 = vec2(800.0, 450.0);
const SHARP: f32 = 2.0;

/// Its frame's weight, and how far in from the card's edges its conduits run.
const WEIGHT: f32 = 0.86;
const AROUND: f32 = 21.0;

/// The card's name on the disk, before its score.
const FILE: &str = "TA Reborn benchmark";
/// The folder of the player's pictures that cards are kept in. (Its own: the latest photo of theirs is looked
/// for in the one around it.)
const FOLDER: &str = "Benchmarks";

// ---- The card --------------------------------------------------------------------------------

impl Plan {
    /// The card's, from its frame's corner ([`AROUND`]): the picture as large as leaves its foot to the computer's parts
    /// (`parts` of them), over it the scenes in a row where most have a picture (`film`).
    fn card(film: bool, parts: usize) -> Plan {
        const FOOT: f32 = 66.0;
        let size = SIZE - Vec2::splat(2.0 * AROUND);
        let edge = steel::half(WEIGHT);
        let small = vec2(size.x / 8.0, (size.x / 8.0 * 9.0 / 16.0).round());
        let road = Rect::from_min_max(pos2(edge, size.y - FOOT), pos2(size.x - edge, size.y - edge));
        let top = road.min.y - if film { small.y } else { 0.0 };
        let scenes = std::array::from_fn(|k| Rect::from_min_size(pos2(k as f32 * small.x, road.min.y - small.y), small));
        let wide = (top * 16.0 / 9.0).min(size.x * 0.76);
        let screen = Rect::from_min_max(pos2(size.x - wide, 0.0), pos2(size.x, top));
        let told = Rect::from_min_max(pos2(edge + 14.0, 76.0), pos2(screen.min.x + screen.width() * 0.30, top - 8.0));
        let medal = told.height().min(216.0);
        let medal = Rect::from_min_size(pos2(told.min.x - medal * 0.06, told.center().y - medal / 2.0), Vec2::splat(medal));
        let each = road.width() / parts as f32;
        let scales = (0..parts).map(|k| Rect::from_min_size(pos2(road.min.x + k as f32 * each, road.min.y), vec2(each, road.height())).shrink2(vec2(if parts > 3 { 11.0 } else { 14.0 }, 7.0))).collect();
        Plan { size, weight: WEIGHT, beside: true, screen, film, scenes, rows: 1, told, medal, scales, road, score: 80.0, class: 34.0 }
    }
}

/// A part's name as it is spoken of: without its maker, its marks and what is told in brackets.
fn spoken(name: &str) -> String {
    let name = ta_ui::benchmark::short_cpu(name);
    let name = name.split(" (").next().unwrap_or(&name);
    let maker = ["NVIDIA ", "AMD ", "Intel "].into_iter().filter_map(|maker| Some(name.find(maker)? + maker.len())).next();
    let bare = maker.map_or(name, |at| &name[at..]).trim();
    crate::pages::benchmark::known(bare)
}

/// The card, over all of `ui`: `scene` large, or the world from orbit where the run has no pictures.
fn card(ui: &mut Ui, foundry: &mut Foundry, run: &Run, scene: Option<usize>, seen: &Seen, world: Option<&TextureHandle>) {
    let (ctx, painter, report) = (ui.ctx().clone(), ui.painter().clone(), run.report);
    let film = (0..8).filter(|&k| taken_at(seen.taken, k).is_some()).count() >= 5;
    let battle = report.battle(TARGET_FPS);
    let plan = Plan::card(film, if battle.is_some() { 4 } else { 3 });
    let all = Rect::from_min_size(Pos2::ZERO, SIZE);
    let id = Id::new("score_card");
    painter.add(steel::wall(&ctx, all, crate::app::WALL));
    // (An edge of its own, whatever it is shown on.)
    painter.rect_stroke(all, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_rgb(74, 80, 80)), StrokeKind::Inside);
    let rect = Rect::from_min_size(pos2(AROUND, AROUND), plan.size);
    let place = |part: Rect| part.translate(rect.min.to_vec2());
    let mut glass = Works::new(&ctx, WEIGHT);
    glass.of(rect.expand(steel::reach(WEIGHT))).glass(rect, PANEL);
    painter.add(glass.done());

    let board = Scoreboard { looks: scene.map(|scene| (scene, None, f64::NEG_INFINITY)), ..Default::default() };
    match (scene, world) {
        (Some(_), _) => {
            board.screen(ui, id, place(plan.screen), Some(run), seen, &plan);
        }
        (None, Some(world)) => {
            let screen = place(plan.screen);
            painter.image(world.id(), screen, deck::window(world.size_vec2(), screen, 1.0, Vec2::ZERO), Color32::WHITE);
            painter.add(fade(Rect::from_min_max(screen.min, pos2(screen.min.x + screen.width() * 0.34, screen.max.y)), PANEL));
        }
        (None, None) => {}
    }
    if film {
        for (k, at) in plan.scenes.into_iter().enumerate() {
            board.scene(ui, id, place(at), k, part_at(report, k), &Tells::Run(*run), seen, 1.0, WEIGHT);
        }
    }
    let scores = report.scores();
    let tier = Tier::of(scores.overall);
    painter.add(plan.steel(&ctx, rect.min));
    if let Some(looked) = scene.filter(|_| film) {
        painter.rect_stroke(place(plan.scenes[looked]).shrink(steel::rib_half(WEIGHT)), CornerRadius::ZERO, Stroke::new(2.0, LIVE), StrokeKind::Inside);
    }

    // Whose it is, and what was run.
    let brand = pos2(rect.min.x + plan.told.min.x, rect.min.y + 15.0);
    const BRAND: f32 = 118.0;
    ta_ui::logo::flat(&painter, brand, BRAND, Color32::WHITE);
    let under = widgets::galley(ui, RichText::new(format!("{}  ·  V{}", t("BENCHMARK"), report.version)).font(strong(11.0)).color(Color32::PLACEHOLDER));
    let foot = brand.y + ta_ui::logo::flat_height(BRAND);
    metal::outlined(&painter, screen::standing_on(&under, brand.x + BRAND + 12.0, foot - 1.0), under, STEEL);
    let kind = if report.mode == Mode::Quick { t("QUICK RUN") } else { t("FULL RUN") };
    let facts = widgets::galley(ui, RichText::new(format!("{kind}  ·  {} × {}", report.width, report.height)).font(strong(11.0)).color(Color32::PLACEHOLDER));
    // (On a plate of its own, as the record's words on their pictures: the sky behind it may be bright.)
    let plate = Rect::from_min_size(pos2(rect.max.x - 30.0 - facts.size().x, rect.min.y + 13.0), facts.size() + vec2(16.0, 8.0));
    painter.rect_filled(plate, CornerRadius::ZERO, Color32::from_black_alpha(176));
    metal::outlined(&painter, plate.min + vec2(8.0, 4.0), facts, TEXT_BRIGHT);

    // Its class and its score.
    let medal = place(plan.medal);
    board.medal(ui, foundry, medal, tier as usize, Stance::STILL);
    let x = medal.max.x + 2.0;
    let room = place(plan.told).max.x + 40.0 - x;
    let name = widgets::fitted_galley(ui, |size| RichText::new(tier.name()).font(display(size)), plan.class, room, 0.6);
    let score = widgets::fitted_galley(ui, |size| RichText::new(grouped(u64::from(scores.overall))).font(display(size)), plan.score, room, 0.5);
    let ((name_top, name_foot), (score_top, score_foot)) = (metal::cap_band(&name), metal::cap_band(&score));
    let y = medal.center().y - (name_foot - name_top + 17.0 + score_foot - score_top) / 2.0;
    metal::embossed(&painter, pos2(x, y - name_top), name, tier_color(tier));
    metal::embossed(&painter, pos2(x, y + name_foot - name_top + 17.0 - score_top), score, TEXT_BRIGHT);

    // What it was made on: each part by its name, over a scale of its own.
    let s = &report.system;
    let ram = if s.ram_mb > 0 { crate::pages::benchmark::gb(s.ram_mb) } else { crate::pages::benchmark::known("") };
    let score = |score: u32, colour: Color32| (grouped(u64::from(score)), Lights::Score(dialled(score as f32), colour), colour);
    let mut parts = vec![(n("GRAPHICS CARD"), spoken(&s.gpu), score(scores.gpu, GPU)), (n("PROCESSOR"), spoken(&s.cpu), score(scores.cpu, CPU)), (n("MEMORY"), ram, score(scores.ram, RAM))];
    if battle.is_some() {
        // (And how large a battle that keeps smooth.)
        let lights = Lights::Battles(battle_share(battle), battle_share(report.battle(LEAST_FPS)));
        parts.push((n("SMOOTH BATTLES"), tf("units at {fps} FPS", &[("fps", &format!("{TARGET_FPS:.0}"))]), (battle_words(battle), lights, TEXT_BRIGHT)));
    }
    for ((title, name, (score, shows, colour)), cell) in parts.into_iter().zip(&plan.scales) {
        let cell = place(*cell);
        let score = widgets::galley(ui, RichText::new(score).font(strong(21.0)).color(Color32::PLACEHOLDER));
        let room = cell.width() - score.size().x - 12.0;
        let title = widgets::fitted_galley(ui, |size| RichText::new(t(title)).font(label(size)), 10.5, room, 0.7);
        let name = widgets::fitted_galley(ui, |size| RichText::new(&name).font(strong(size)), 15.0, room, 0.6);
        let lights = cell.with_min_y(cell.max.y - 13.0);
        let foot = lights.min.y - 6.0;
        metal::outlined(&painter, screen::standing_on(&score, cell.max.x - score.size().x, foot), score, colour);
        let (top, base) = metal::cap_band(&name);
        metal::outlined(&painter, screen::standing_on(&name, cell.min.x, foot), name, TEXT_BRIGHT);
        metal::outlined(&painter, screen::standing_on(&title, cell.min.x, foot - (base - top) - 5.0), title, STEEL);
        match shows {
            Lights::Score(share, colour) => gauge(&painter, lights, share, colour),
            Lights::Battles(smooth, played) => battle_gauge(&painter, lights, smooth, played),
        }
    }
}

/// The card of the run whose report `file` is, `scene` large on it if the run took a picture of that.
fn drawn(report: &Report, file: &Path, scene: usize) -> Option<ColorImage> {
    let ctx = Context::default();
    crate::theme::install(&ctx);
    motion::set_reduced(&ctx, true);
    let dir = ta_config::benchmark::pictures_dir(file);
    let taken = Pictures::now(&ctx, report.scenes().filter_map(|part| Some((part.id.clone(), dir.join(part.picture.as_deref()?)))));
    let seen = Seen { taken: &taken, worlds: Default::default() };
    let scene = std::iter::once(scene).chain(0..8).find(|&k| k < 8 && taken_at(&taken, k).is_some());
    let world = scene.is_none().then(|| ctx.load_texture("world", posters::orbit(), TextureOptions::LINEAR));
    let run = Run { report, file, before: None, best: false };
    let (mut foundry, mut textures, since) = (Foundry::default(), raster::Textures::default(), Instant::now());
    loop {
        let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), ..Default::default() };
        raw.viewports.entry(raw.viewport_id).or_default().native_pixels_per_point = Some(SHARP);
        let output = ctx.run_ui(raw, |ui| card(ui, &mut foundry, &run, scene, &seen, world.as_ref()));
        textures.take(output.textures_delta);
        // (Drawn once its medal has been struck.)
        if foundry.idle(&ctx) {
            let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
            return Some(raster::draw([(SIZE.x * SHARP) as usize, (SIZE.y * SHARP) as usize], SHARP, &shapes, &mut textures, INSET));
        }
        if since.elapsed() > Duration::from_secs(20) {
            log::warn!("the score's card: its medal was not struck");
            return None;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// Keeps `card` in `dir` as a PNG file, under a name that is not taken there.
fn save(card: &ColorImage, dir: &Path, score: u32) -> Result<PathBuf, String> {
    let said = |error: &dyn std::fmt::Display| error.to_string();
    std::fs::create_dir_all(dir).map_err(|e| said(&e))?;
    let pixels = image::RgbaImage::from_raw(card.size[0] as u32, card.size[1] as u32, card.as_raw().to_vec()).ok_or_else(|| said(&"no picture"))?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(pixels).into_rgb8().write_to(&mut bytes, image::ImageFormat::Png).map_err(|e| said(&e))?;
    for k in 1..1000 {
        let path = dir.join(if k == 1 { format!("{FILE} {score}.png") } else { format!("{FILE} {score} ({k}).png") });
        match std::fs::File::options().write(true).create_new(true).open(&path) {
            Ok(mut file) => return std::io::Write::write_all(&mut file, bytes.get_ref()).map(|()| path).map_err(|e| said(&e)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(said(&e)),
        }
    }
    Err(said(&"no name is left"))
}

// ---- Its dialog ------------------------------------------------------------------------------

/// What has been done with the card, said under it.
enum Done {
    Copied,
    CopiedText,
    Saved(PathBuf),
    NotSaved(String),
}

/// The dialog a score is shown around from.
pub(crate) struct Share {
    report: Report,
    file: PathBuf,
    /// The scene on the card.
    scene: usize,
    coming: Option<Receiver<ColorImage>>,
    /// The card, and since when the dialog has had one (egui's time); the one it took the place of, and when.
    card: Option<(Arc<ColorImage>, TextureHandle)>,
    since: f64,
    before: Option<(TextureHandle, f64)>,
    saving: Option<Receiver<Result<PathBuf, String>>>,
    done: Option<Done>,
    /// How much room its buttons take beside each other.
    row: f32,
}

impl Share {
    /// Of the run whose report `file` is, with `scene` on it.
    pub(in crate::pages) fn new(ctx: &Context, report: Report, file: PathBuf, scene: usize) -> Share {
        let mut share = Share { report, file, scene, coming: None, card: None, since: f64::NAN, before: None, saving: None, done: None, row: 400.0 };
        share.draw(ctx);
        share
    }

    fn draw(&mut self, ctx: &Context) {
        let (tx, rx) = channel();
        let (ctx, report, file, scene) = (ctx.clone(), self.report.clone(), self.file.clone(), self.scene);
        let spawned = std::thread::Builder::new().name("launcher score card".into()).spawn(move || {
            let since = Instant::now();
            if let Some(card) = drawn(&report, &file, scene) {
                log::debug!("the score's card took {:.0?}", since.elapsed());
                let _ = tx.send(card);
            }
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => self.coming = Some(rx),
            Err(error) => log::warn!("the score's card: {error}"),
        }
    }

    /// Whether something of it is still to come (for captures).
    pub(crate) fn busy(&self) -> bool {
        self.coming.is_some() || self.saving.is_some()
    }

    fn take_in(&mut self, ctx: &Context) {
        if let Some(rx) = &self.coming {
            match rx.try_recv() {
                Ok(card) => {
                    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                    let card = Arc::new(card);
                    let texture = ctx.load_texture("score card", egui::ImageData::Color(card.clone()), options);
                    let now = ctx.input(|i| i.time);
                    match self.card.replace((card, texture)) {
                        Some((_, before)) => self.before = Some((before, now)),
                        None => self.since = now,
                    }
                    self.coming = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.coming = None,
            }
        }
        if let Some(rx) = &self.saving {
            match rx.try_recv() {
                Ok(saved) => {
                    self.done = Some(saved.map_or_else(Done::NotSaved, Done::Saved));
                    self.saving = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.saving = None,
            }
        }
    }

    fn save(&mut self, ctx: &Context, dir: PathBuf) {
        let Some((card, _)) = &self.card else { return };
        let (tx, rx) = channel();
        let (ctx, card, score) = (ctx.clone(), card.clone(), self.report.scores().overall);
        let spawned = std::thread::Builder::new().name("launcher score card's file".into()).spawn(move || {
            let _ = tx.send(save(&card, &dir, score));
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => self.saving = Some(rx),
            Err(error) => self.done = Some(Done::NotSaved(error.to_string())),
        }
    }

    /// The card in `rect`; its scenes to be put on it. The one asked for.
    fn plate(&self, ui: &mut Ui, rect: Rect) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let id = ui.id().with("card");
        let response = ui.interact(rect, id, Sense::hover());
        let scores = self.report.scores();
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, format!("{}: {}, {}", t("BENCHMARK"), Tier::of(scores.overall).name(), grouped(u64::from(scores.overall)))));
        let painter = ui.painter().clone();
        let Some((_, texture)) = &self.card else {
            painter.rect_filled(rect, CornerRadius::ZERO, PANEL);
            painter.add(metal::bezel(painter.ctx(), rect, 2.0, false));
            let words = widgets::galley(ui, RichText::new(t("Making the card…")).font(body(14.0)).color(STEEL));
            painter.galley(rect.center() - words.size() / 2.0, words, STEEL);
            if self.coming.is_some() {
                motion::next_frame(&ctx, Duration::from_millis(100));
            }
            return None;
        };
        let moves = !motion::reduced(&ctx) && !motion::still(&ctx);
        let come = if moves { motion::progress(ctx.input(|i| i.time), self.since, 0.55) } else { 1.0 };
        if come < 1.0 {
            ctx.request_repaint();
        }
        // (It comes round from its side, and stands.)
        let stance = Stance { right: 1.1 * (1.0 - motion::out_back(come, 1.0)), ..Stance::STILL };
        let seen = foundry::seen_at(rect, stance, 0.0);
        let shadow = egui::Shadow { offset: [0, 10], blur: 26, spread: 0, color: Color32::from_black_alpha((190.0 * come) as u8) };
        painter.add(shadow.as_shape(Rect::from_two_pos(seen(vec2(0.02, 0.02)), seen(vec2(0.98, 0.98))), CornerRadius::ZERO));
        // (With another scene on it, it comes out of the one there was.)
        let mut shows = motion::smooth(come);
        if let Some((before, since)) = self.before.as_ref().filter(|_| moves) {
            let passes = motion::progress(ctx.input(|i| i.time), *since, PASSES);
            if passes < 1.0 {
                painter.add(foundry::turned(before.id(), rect, stance, 0.0, Color32::WHITE, 12));
                shows = motion::smooth(passes);
                ctx.request_repaint();
            }
        }
        painter.add(foundry::turned(texture.id(), rect, stance, 0.0, Color32::WHITE.gamma_multiply(shows), 12));
        if come < 1.0 {
            painter.add(gleam(&seen, stance, come));
        }
        // The scenes on it, each a press away from being the large one.
        let film = Plan::card(true, 3).scenes;
        let taken = |k: usize| part_at(&self.report, k).is_some_and(|part| part.picture.is_some());
        if (0..8).filter(|&k| taken(k)).count() < 5 {
            return None;
        }
        let mut asked = None;
        for (k, at) in film.into_iter().enumerate().filter(|(k, _)| taken(*k)) {
            let at = at.translate(Vec2::splat(AROUND));
            let at = Rect::from_two_pos(seen(at.min.to_vec2() / SIZE), seen(at.max.to_vec2() / SIZE));
            let response = ui.interact(at, id.with(k), Sense::click());
            let on = k == self.scene;
            response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, SCENES[k].title));
            widgets::focus_ring(ui, &response, at);
            // (The one asked for is marked at once, the card with it large a moment later.)
            if response.hovered() || (on && self.coming.is_some()) {
                painter.rect_stroke(at, CornerRadius::ZERO, Stroke::new(2.0, LIVE_BRIGHT), StrokeKind::Middle);
            }
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(t("Put this scene on the card")).clicked() && !on {
                ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Tab);
                asked = Some(k);
            }
        }
        asked
    }
}

/// A gleam across the plate as it comes round, where the lamp would be seen in it: it runs over all of it, and off it.
fn gleam(seen: &impl Fn(Vec2) -> Pos2, stance: Stance, come: f32) -> Shape {
    const ACROSS: u32 = 36;
    const DOWN: u32 = 6;
    let mut mesh = Mesh::default();
    let middle = 1.5 - 2.0 * stance.right;
    for k in 0..(ACROSS + 1) * (DOWN + 1) {
        let at = vec2((k % (ACROSS + 1)) as f32 / ACROSS as f32, (k / (ACROSS + 1)) as f32 / DOWN as f32);
        let off = (at.x + 0.22 * at.y - middle) / 0.13;
        let light = ((-off * off).exp() * 40.0 * motion::smooth(come)) as u8;
        // (Added to what is under it.)
        mesh.colored_vertex(seen(at), Color32::from_rgba_premultiplied(light, light, (f32::from(light) * 0.92) as u8, 0));
    }
    for row in 0..DOWN {
        for column in 0..ACROSS {
            let (a, wide) = (row * (ACROSS + 1) + column, ACROSS + 1);
            mesh.add_triangle(a, a + 1, a + wide);
            mesh.add_triangle(a + 1, a + wide + 1, a + wide);
        }
    }
    Shape::mesh(mesh)
}

impl LauncherApp {
    /// The card of a score, and what can be done with it.
    pub(crate) fn share_dialog(&mut self, ctx: &Context) {
        let Some(share) = &mut self.bench.share else { return };
        share.take_in(ctx);
        // (As large as leaves its title and its buttons in sight.)
        let screen = ctx.content_rect();
        let card = (screen.width() - 96.0).min((screen.height() - 262.0) * SIZE.x / SIZE.y).clamp(260.0, 860.0).floor();
        let width = card.max(share.row.min(screen.width() - 96.0)).ceil();
        let (mut asked, mut copy, mut keep, mut text) = (None, false, false, false);
        let mut open = None;
        let response = ta_ui::panel::modal(ctx, "launcher_share", Panel::new(t("SHOW IT OFF")).exit(Exit::Close).width(width).max_height((screen.height() - 24.0).max(1.0)), true, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let wide = card.min(ui.available_width());
            let (across, _) = ui.allocate_exact_size(vec2(ui.available_width(), (wide * SIZE.y / SIZE.x).round()), Sense::hover());
            asked = share.plate(ui, Rect::from_center_size(across.center(), vec2(wide, across.height())));
            ui.add_space(4.0);
            let ways = [ActionButton::primary("COPY PICTURE"), ActionButton::secondary("SAVE PICTURE"), ActionButton::secondary("COPY AS TEXT")];
            // (And a scroll bar's room: with less, one below the others would keep the bar that has put it there.)
            let row = ways.iter().map(|way| way.width_in(ui)).sum::<f32>() + 2.0 * 10.0 + 24.0;
            if (row - share.row).abs() > 0.5 {
                share.row = row;
                ui.ctx().request_repaint();
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
                let there = share.card.is_some();
                let [picture, save, words] = ways;
                copy = ui.add_enabled(there, picture).clicked();
                keep = ui.add_enabled(there && share.saving.is_none(), save).clicked();
                text = ui.add(words).hover_tip(t("Copy this run's scores, frame rates and computer details to share")).clicked();
            });
            // (Room for a line of what has been done, from the start: the dialog keeps its size.)
            ui.horizontal(|ui| {
                ui.set_min_height(20.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                let said = |ui: &mut Ui, words: &str, colour: Color32| ui.add(egui::Label::new(RichText::new(words).font(strong(13.0)).color(colour)).truncate());
                match &share.done {
                    _ if share.coming.is_some() && share.card.is_some() => {
                        said(ui, t("Making the card…"), STEEL);
                    }
                    None => {
                        if ui.link(RichText::new(t("Open the report's file")).font(body(12.5))).clicked() {
                            open = Some(share.file.clone());
                        }
                    }
                    Some(Done::Copied) => {
                        said(ui, t("✔ The picture is copied: paste it where you like"), GREEN);
                    }
                    Some(Done::CopiedText) => {
                        said(ui, t("✔ The words are copied: paste them where you like"), GREEN);
                    }
                    Some(Done::Saved(path)) => {
                        if ui.link(RichText::new(t("Open the folder")).font(strong(12.5))).clicked() {
                            open = path.parent().map(Path::to_path_buf);
                        }
                        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                        said(ui, &tf("✔ Saved as {name}", &[("name", &name)]), GREEN);
                    }
                    Some(Done::NotSaved(error)) => {
                        said(ui, &tf("The picture could not be saved: {error}", &[("error", error)]), RED);
                    }
                }
            });
        });
        if let Some(scene) = asked {
            (share.scene, share.done) = (scene, None);
            share.draw(ctx);
        }
        if copy && let Some((card, _)) = &share.card {
            ctx.copy_image(ColorImage::clone(card));
            share.done = Some(Done::Copied);
        }
        if keep {
            share.save(ctx, self.battles.pictures_dir.join(FOLDER));
        }
        if text {
            ctx.copy_text(crate::pages::benchmark::report_summary(&share.report));
            share.done = Some(Done::CopiedText);
        }
        if copy || text {
            ta_ui::sound::play(ctx, ta_ui::sound::UiSound::Done);
        }
        if response.exit {
            self.bench.share = None;
        }
        if let Some(path) = open {
            self.push(Action::OpenPath(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::report;
    use super::*;
    use crate::app::Page;
    use crate::app::driven::Driven;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ta_launcher_share_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A colour of its own for each scene, bright enough to be told in the row they stand dimmer in.
    fn colour(k: usize) -> [u8; 3] {
        [(k & 1, 0), (k >> 1 & 1, 1), (k >> 2 & 1, 2)].map(|(on, _)| if on == 1 { 220 } else { 60 })
    }

    /// `report` with a picture of each of its scenes, kept beside `file`.
    fn pictured(mut report: Report, file: &Path) -> Report {
        let dir = ta_config::benchmark::pictures_dir(file);
        std::fs::create_dir_all(&dir).unwrap();
        for (k, scene) in SCENES.iter().enumerate() {
            let name = format!("{}.jpg", scene.id);
            image::RgbImage::from_pixel(320, 180, image::Rgb(colour(k))).save(dir.join(&name)).unwrap();
            report.parts.iter_mut().filter(|part| part.id == scene.id).for_each(|part| part.picture = Some(name.clone()));
        }
        report
    }

    #[test]
    fn parts_are_called_what_they_are_spoken_of_as() {
        for (name, said) in [
            ("NVIDIA GeForce RTX 4080", "GeForce RTX 4080"), ("AMD Radeon RX 6800 (RADV NAVI21)", "Radeon RX 6800"), ("Intel(R) Iris(R) Xe Graphics", "Iris Xe Graphics"),
            ("AMD Ryzen 7 5800X 8-Core Processor", "Ryzen 7 5800X"), ("11th Gen Intel(R) Core(TM) i7-1165G7 @ 2.80GHz", "Core i7-1165G7"),
            ("Apple M2 Pro", "Apple M2 Pro"), ("NVIDIA", "NVIDIA"), ("", "\u{2014}"),
        ] {
            assert_eq!(spoken(name), said, "{name}");
        }
    }

    /// The parts of the card keep clear of each other and inside its frame, whose steel stands whole on the card; the
    /// scenes stand flush in a row between the great one and what the run was made on.
    #[test]
    fn the_card_has_room_for_everything() {
        for (film, parts) in [(true, 3), (true, 4), (false, 3), (false, 4)] {
            let plan = Plan::card(film, parts);
            let frame = Rect::from_min_size(Pos2::ZERO, plan.size);
            assert!(Rect::from_min_size(Pos2::ZERO, SIZE).contains_rect(frame.translate(Vec2::splat(AROUND)).expand(steel::reach(WEIGHT))), "{plan:?}");
            let inside = frame.expand(0.01);
            assert!([plan.screen, plan.road, plan.told, plan.medal].iter().chain(&plan.scales).all(|part| inside.contains_rect(*part)), "{plan:?}");
            let foot = if film { plan.scenes[0].min.y } else { plan.road.min.y };
            assert!([plan.screen, plan.told, plan.medal].iter().all(|part| part.max.y <= foot + 0.01), "{plan:?}");
            assert!(plan.scales.iter().all(|scale| plan.road.contains_rect(*scale)) && plan.scales.windows(2).all(|two| two[0].max.x < two[1].min.x), "{plan:?}");
            if film {
                assert!(plan.scenes.iter().all(|scene| inside.contains_rect(*scene) && scene.min.y == foot && scene.max.y <= plan.road.min.y + 0.01), "{plan:?}");
                assert!(plan.scenes.windows(2).all(|two| (two[0].max.x - two[1].min.x).abs() < 0.01), "{plan:?}");
            }
        }
    }

    /// The card is all there: the scene asked for large, each of the others in its place, a medal of its class;
    /// and one of a run without pictures has the world on it.
    #[test]
    fn a_card_is_drawn_whole() {
        let dir = folder("card");
        let file = dir.join("run.json");
        let bare = report(1_790_000_000);
        let report = pictured(bare.clone(), &file);
        let card = drawn(&report, &file, 5).expect("a card");
        assert_eq!(card.size, [1600, 900]);
        assert!(card.pixels.iter().all(|pixel| pixel.a() == 255), "it is a plate, not glass");
        // (What it plans is measured from its frame's corner.)
        let plan = Plan::card(true, 4);
        let at = |card: &ColorImage, at: Pos2| card.pixels[((at.y + AROUND) * SHARP) as usize * card.size[0] + ((at.x + AROUND) * SHARP) as usize].to_array();
        // (Which scene's colours these are: their brightest and darkest parts, however dimmed.)
        let told = |[r, g, b, _]: [u8; 4]| {
            let most = r.max(g).max(b);
            usize::from(r > most / 2) | usize::from(g > most / 2) << 1 | usize::from(b > most / 2) << 2
        };
        assert_eq!(told(at(&card, pos2(plan.screen.max.x - 90.0, plan.screen.min.y + 90.0))), 5);
        for k in 1..8 {
            assert_eq!(told(at(&card, plan.scenes[k].left_top() + vec2(20.0, 16.0))), k, "scene {k}");
        }
        let gold = |card: &ColorImage, within: Rect| {
            let within = within.translate(Vec2::splat(AROUND));
            let (from, to) = (within.min.to_vec2() * SHARP, within.max.to_vec2() * SHARP);
            (from.y as usize..to.y as usize).flat_map(|y| (from.x as usize..to.x as usize).map(move |x| (x, y))).filter(|&(x, y)| {
                let [r, g, b, _] = card.pixels[y * card.size[0] + x].to_array();
                r > 140 && g > 90 && b < 120
            }).count()
        };
        assert!(Tier::of(report.scores().overall) == Tier::Commander || Tier::of(report.scores().overall) == Tier::Goliath, "{}", report.scores().overall);
        // (Six in a hundred of its square's pixels at the least, a Goliath's seven and a half, a Commander's more: it is
        // as large as the words beside it are tall.)
        let square = plan.medal.area() * SHARP * SHARP;
        assert!(gold(&card, plan.medal) as f32 > square * 0.06, "a gold medal: {} of {square}", gold(&card, plan.medal));

        let card = drawn(&bare, &file, 5).expect("a card");
        let screen = Plan::card(false, 4).screen;
        let light: u32 = (0..40).map(|k| at(&card, pos2(screen.min.x + screen.width() * (0.4 + 0.014 * k as f32), screen.min.y + screen.height() * 0.6))).map(|[r, g, b, _]| u32::from(r) + u32::from(g) + u32::from(b)).sum();
        assert!(light > 2_000, "the world is on it: {light}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_card_is_kept_under_a_name_of_its_own() {
        let dir = folder("kept");
        let card = ColorImage::new([4, 2], (0..8).map(|k| Color32::from_rgb(k * 20, 90, 200)).collect());
        let folder = dir.join("Benchmarks");
        let first = save(&card, &folder, 8623).unwrap();
        let second = save(&card, &folder, 8623).unwrap();
        assert_eq!([&first, &second].map(|path| path.file_name().unwrap().to_str().unwrap().to_owned()), ["TA Reborn benchmark 8623.png", "TA Reborn benchmark 8623 (2).png"]);
        let kept = image::open(&second).unwrap().into_rgb8();
        assert_eq!((kept.dimensions(), kept.get_pixel(3, 0).0), ((4, 2), [60, 90, 200]));
        std::fs::write(dir.join("a file"), b"").unwrap();
        assert!(save(&card, &dir.join("a file"), 1).is_err(), "no folder can be there");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Left alone, a score draws nothing more, whatever is told under it, and with its card up; nor do the
    /// settings and what is told of the program.
    #[test]
    fn a_score_left_alone_comes_to_rest() {
        let (mut launcher, _, _) = Driven::new("rest_score", &["First"], vec2(1120.0, 720.0));
        launcher.app.config.gameplay.reduced_motion = false;
        let file = launcher.root.join("benchmarks").join("run.json");
        launcher.app.benchmarks.runs = vec![(file.clone(), pictured(report(1_790_000_000), &file)), (launcher.root.join("benchmarks").join("before.json"), report(1_780_000_000))];
        launcher.app.open_page(Page::Benchmark);
        launcher.until(|launcher| !launcher.app.benchmarks.loading());
        launcher.settle();
        for tab in ["WHAT IT CAN DO", "THE RUN", "HARDWARE", "ALL RUNS", "SCORE"] {
            launcher.click(tab);
            assert_eq!(launcher.rests(), Ok(()), "{tab}");
        }
        launcher.click("SHARE SCORE");
        launcher.until(|launcher| !launcher.app.bench.busy());
        assert_eq!(launcher.rests(), Ok(()), "its card");
        launcher.tap(egui::Key::Escape);
        launcher.app.open_page(Page::Settings);
        for category in ta_ui::settings::Category::ALL {
            launcher.app.settings_view.open(category);
            assert_eq!(launcher.rests(), Ok(()), "{category:?}");
        }
        launcher.app.open_page(Page::About);
        launcher.settle();
        launcher.until(|launcher| !launcher.app.posters.loading() && launcher.app.foundry.idle(&launcher.ctx));
        for part in ["CREDITS", "THE PROJECT", "LEGAL", "THIS COMPUTER"] {
            launcher.click(part);
            assert_eq!(launcher.rests(), Ok(()), "{part}");
        }
        launcher.done();
    }

    /// SHARE makes a card of the run on the plate, with the scene looked at; it is copied, kept in the player's
    /// pictures, had with another scene, told in words; Escape puts it away, and the focus is on SHARE again.
    #[test]
    fn a_score_is_shown_around_from_its_page() {
        let (mut launcher, _, _) = Driven::new("share_score", &["First"], vec2(1120.0, 720.0));
        let pictures = launcher.root.join("pictures");
        launcher.app.battles.pictures_dir = pictures.clone();
        let file = launcher.root.join("benchmarks").join("run.json");
        launcher.app.benchmarks.runs = vec![(file.clone(), pictured(report(1_790_000_000), &file))];
        launcher.app.open_page(Page::Benchmark);
        launcher.until(|launcher| !launcher.app.benchmarks.loading());
        launcher.settle();
        launcher.focus_on("SHARE SCORE");
        launcher.tap(egui::Key::Enter);
        assert!(launcher.app.question_open());
        launcher.until(|launcher| !launcher.app.bench.busy());
        launcher.settle();
        launcher.click("COPY PICTURE");
        let copied = |launcher: &Driven| launcher.commands.iter().filter_map(|command| if let egui::OutputCommand::CopyImage(image) = command { Some(image.size) } else { None }).collect::<Vec<_>>();
        assert_eq!(copied(&launcher), [[1600, 900]]);
        launcher.click("COPY AS TEXT");
        assert!(launcher.commands.iter().any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text.contains("Overall score"))));
        launcher.click("SAVE PICTURE");
        launcher.until(|launcher| !launcher.app.bench.busy());
        launcher.settle();
        assert!(launcher.app.battles.pictures_dir == pictures, "not into the player's own");
        assert_eq!(std::fs::read_dir(pictures.join(FOLDER)).unwrap().count(), 1);
        assert!(launcher.named("Open the folder").is_some());
        // Another scene on it.
        let before = launcher.app.bench.share.as_ref().unwrap().scene;
        let other = (before + 3) % 8;
        launcher.click(SCENES[other].title);
        assert_eq!(launcher.app.bench.share.as_ref().unwrap().scene, other);
        launcher.until(|launcher| !launcher.app.bench.busy());
        launcher.tap(egui::Key::Escape);
        assert!(!launcher.app.bench.sharing());
        // By the keys alone: into it, and out to where they were.
        launcher.focus_on("SHARE SCORE");
        launcher.tap(egui::Key::Enter);
        launcher.until(|launcher| !launcher.app.bench.busy());
        assert!(launcher.app.bench.sharing() && launcher.focused().as_deref() != Some("SHARE SCORE"));
        launcher.tap(egui::Key::Escape);
        assert!(!launcher.app.bench.sharing());
        assert_eq!(launcher.focused().as_deref(), Some("SHARE SCORE"));
        launcher.done();
    }
}
