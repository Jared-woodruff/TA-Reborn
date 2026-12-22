//! The Mods library's parts for the catalogue's mods: a mod's controls (GET, UPDATE, PLAY, its
//! switch, an import, its pages, its check, removal), its release details, its picture or a
//! plate of its own, the badge on it, progress rails and the celebration of an install.

use ta_ui::tooltip::TooltipExt as _;
use egui::{Align, Align2, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};

use crate::catalogue::{self, Download, Entry, Fit};
use crate::getmods::Stage;
use crate::theme::*;
use crate::widgets::{self, ActionButton};
use ta_ui::metal;

/// What a mod's controls ask for.
pub(super) enum CardAction {
    Get,
    Cancel,
    Play,
    TurnOn,
    TurnOff,
    FromFile,
    Open(String),
    Remove,
    Info,
    /// Puts away the reason the last install (or update) failed.
    Dismiss,
}

/// How long the celebration of a finished install lasts.
pub(super) const CELEBRATION: f32 = 2.2;

/// An install's progress as a rail shows it: how far (when that is known) and what is going on.
pub(super) fn stage_progress(stage: &Stage) -> (Option<f32>, String) {
    match stage {
        Stage::Queued => (None, t("WAITING FOR THE ONE BEFORE").to_string()),
        Stage::Connecting => (None, t("CONNECTING…").to_string()),
        Stage::Downloading { got, total, since } => {
            let secs = since.elapsed().as_secs_f32();
            let left = if *got > 0 && secs > 1.0 { ((*total - (*got).min(*total)) as f32 * secs / *got as f32).round() } else { f32::NAN };
            let mut text = format!("{} / {}", megabytes(*got), megabytes(*total));
            if left.is_finite() { text.push_str(&format!("  ·  {}", tf("{s} s left", &[("s", &left)]))); }
            (Some(*got as f32 / (*total).max(1) as f32), text)
        }
        Stage::Checking => (None, t("CHECKING THE FILE…").to_string()),
        Stage::Copying { got, total } => (Some(*got as f32 / (*total).max(1) as f32), tf("Copying {done} / {total}", &[("done", &megabytes(*got)), ("total", &megabytes(*total))])),
        Stage::Unpacking => (None, t("UNPACKING AND INSTALLING…").to_string()),
        Stage::Done { .. } | Stage::Cancelled | Stage::Failed(_) | Stage::Replaces { .. } => (None, String::new()),
    }
}

/// Keep release information visible for manual and installed mods too. Empty values
/// are explicit rather than disappearing, and dates retain their month and day.
pub(super) fn release_details(ui: &mut Ui, entry: &Entry) {
    let release = entry.release();
    let version = if release.version.is_empty() { t("Unknown") } else { release.version };
    let date = if release.date.is_empty() { t("Unknown") } else { release.date };
    let size = release.bytes.map(megabytes).unwrap_or_else(|| t("Unknown").to_string());
    ui.horizontal_wrapped(|ui| {
        for label in [tf("Version: {version}", &[("version", &version)]), tf("Released: {date}", &[("date", &date)]), tf("Download: {size}", &[("size", &size)])] {
            widgets::tag(ui, &label, STEEL);
        }
    });
}

/// The height of a mod's buttons on the details (its switch's too): all one height, as a mod's
/// not in the catalogue are, and MOD INFO.
pub(super) const BUTTON_HEIGHT: f32 = 28.0;

/// A catalogue mod's controls, one flow of buttons wrapping where the pane is narrow (so that
/// they never share the progress rail's room): first what to do with it (get, update or play it,
/// its switch, or install it from a file), then where it comes from (its pages, its download
/// links), its check, and last its removal. (One flow, not a row for each kind: on a pane as
/// short as the default window's, a row of their own pushed MOD INFO and REMOVE out of sight.)
/// `wait` is why the catalogue's downloads wait (offline, ModDB not answering), if they do;
/// `blocked`, why the mod cannot be removed now (the game running, installs at work), if it
/// cannot; `held`, why an installed mod cannot be updated now (the game running); `running`, the
/// game runs (PLAY waits for it: pressed, it would start nothing).
#[allow(clippy::too_many_arguments)]
pub(super) fn footer_ui(ui: &mut Ui, entry: &'static Entry, installed: Option<&str>, enabled: bool, stage: Option<&Stage>, wait: Option<&str>, running: bool, blocked: Option<&str>, held: Option<&str>) -> Option<CardAction> {
    let mut action = None;
    let manual = entry.fit == Fit::Unverified || entry.file.is_some_and(|file| !file.can_download());
    let active = stage.filter(|s| s.active());
    if let Some(stage) = active {
        let (fraction, label) = stage_progress(stage);
        let (_, cancel) = progress_with_cross(ui, None, fraction, &label);
        if cancel.hover_tip(t("Cancel")).clicked() { action = Some(CardAction::Cancel); }
    }
    // (A failed install says why where its rail was, over the buttons that try again: under them
    // it was out of sight, below the details' fold. Its cross where the rail's was: the mod is as
    // it was before.)
    if let Some(Stage::Failed(why)) = stage {
        ui.horizontal_top(|ui| {
            let room = rail_width(ui);
            ui.allocate_ui_with_layout(vec2(room, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(room);
                super::mod_order::marked_lines(ui, widgets::Mark::Error, None, RichText::new(why).color(RED));
            });
            if widgets::icon_button(ui, widgets::Glyph::Close, true).hover_tip(t("Dismiss")).clicked() { action = Some(CardAction::Dismiss); }
        });
        ui.add_space(space::XS);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        // Manual-only releases lead with the creator's website, beside local import.
        if manual && installed.is_none()
            && ui.add(ActionButton::primary("WEBSITE ↗").height(BUTTON_HEIGHT)).hover_tip(entry.page()).clicked()
        {
            action = Some(CardAction::Open(entry.page()));
        }
        if active.is_none() && entry.can_import() {
            match (installed, entry.file) {
                // (Over an older copy, never the release over a newer one; and over one of unknown
                // version, as its menu offers it: one added from Total Annihilation's folder may be
                // this release or a later one, so the badge and UPDATE ALL count it waiting for
                // nothing, but it can be replaced by the tested release here.)
                (Some(version), Some(file)) if file.can_download() && crate::mod_library::update(entry, Some(version)).is_some() => {
                    let why = wait.or(held);
                    if ui.add_enabled(why.is_none(), ActionButton::primary(&tf("UPDATE · {size}", &[("size", &megabytes(file.bytes))])).height(BUTTON_HEIGHT))
                        .disabled_tip(why.unwrap_or_default()).clicked() { action = Some(CardAction::Get); }
                    if ui.add_enabled(!running, ActionButton::secondary("PLAY").height(BUTTON_HEIGHT)).disabled_tip(t("The game is running.")).clicked() { action = Some(CardAction::Play); }
                    // (An older copy is on or off all the same: its switch beside the update.)
                    if let Some(turned) = switch(ui, entry.name, enabled) { action = Some(turned); }
                }
                (Some(_), _) => {
                    if ui.add_enabled(!running, ActionButton::primary("PLAY").height(BUTTON_HEIGHT)).hover_tip(t("Start the game with this mod (and no other conversion)"))
                        .disabled_tip(t("The game is running.")).clicked() { action = Some(CardAction::Play); }
                    if let Some(turned) = switch(ui, entry.name, enabled) { action = Some(turned); }
                }
                (None, Some(file)) if file.can_download() => {
                    let get = ui.add_enabled(wait.is_none(), ActionButton::primary(&tf("GET · {size}", &[("size", &megabytes(file.bytes))])).height(BUTTON_HEIGHT));
                    let get = match wait {
                        Some(why) => get.disabled_tip(why),
                        None => get.hover_tip(tf("Download {file} from {source} and install it", &[("file", &file.name), ("source", &entry.source_name())])),
                    };
                    if get.clicked() { action = Some(CardAction::Get); }
                }
                _ => {}
            }
            // Unpinned project releases stay importable for future updates; tested releases
            // retain their exact version and checksum checks in the installer. (A button as the
            // others are, named as the page's own: a link loose among buttons read as an aside.)
            if entry.file.is_none_or(|file| installed != Some(file.version)) && (installed.is_none() || held.is_none())
                && ui.add(ActionButton::secondary("INSTALL FROM FILE…").height(BUTTON_HEIGHT))
                    .hover_tip(tf("Install {file} from your computer", &[("file", &entry.file.map_or(entry.name, |file| file.name))])).clicked()
            {
                action = Some(CardAction::FromFile);
            }
        }
        let website_label = if entry.project.is_none() && entry.moddb().is_some() { n("MODDB ↗") } else { n("WEBSITE ↗") };
        if (!manual || installed.is_some()) && ui.add(ActionButton::secondary(website_label).height(BUTTON_HEIGHT)).hover_tip(entry.page()).clicked() { action = Some(CardAction::Open(entry.page())); }
        // Keep the tested release's host credited without replacing the creator's page.
        if entry.project.is_some() && entry.moddb().is_some()
            && ui.add(ActionButton::secondary("MODDB ↗").height(BUTTON_HEIGHT)).hover_tip(entry.source_page()).clicked()
        {
            action = Some(CardAction::Open(entry.source_page()));
        }
        if !manual && (entry.file.is_some_and(|file| matches!(file.download, Download::Direct(_))) || !entry.links.is_empty()) {
            // (A button as the others are, its menu under it.)
            let links = ui.add(ActionButton::secondary("DOWNLOAD LINKS").height(BUTTON_HEIGHT));
            egui::Popup::menu(&links).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).align(egui::emath::RectAlign::BOTTOM_START).show(|ui| {
                if let Some(catalogue::File { download: Download::Direct(urls), .. }) = entry.file {
                    for (index, url) in urls.iter().enumerate() {
                        let label = if index == 0 { n("Main download") } else { n("Backup download") };
                        if ui.button(t(label)).hover_tip(*url).clicked() {
                            action = Some(CardAction::Open((*url).into()));
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add(egui::Label::new(t("Download in your browser, then use INSTALL FROM FILE… to install the main mod.")).wrap());
                }
                if !entry.links.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(t("Optional downloads")).strong());
                    for link in entry.links {
                        if ui.button(t(link.label)).hover_tip(link.url).clicked() {
                            action = Some(CardAction::Open(link.url.into()));
                            ui.close();
                        }
                    }
                }
            });
        }
        if super::mod_report::info_button(ui).clicked() { action = Some(CardAction::Info); }
        // (REMOVE, as a mod not in the catalogue has it: a word, not a lone glyph.)
        if installed.is_some() {
            let why = if active.is_some() { Some(t("Wait for the installs to finish.")) } else { blocked };
            let remove = ui.add_enabled(why.is_none(), ActionButton::secondary("REMOVE").height(BUTTON_HEIGHT));
            let remove = match why { Some(why) => remove.disabled_tip(why), None => remove.hover_tip(t("Remove this mod (to the Recycle Bin)")) };
            if remove.clicked() { action = Some(CardAction::Remove); }
        }
    });
    action
}

/// An installed mod's switch and the word for where it stands (ON or OFF): what the player asked
/// by it, when they did.
fn switch(ui: &mut Ui, name: &str, enabled: bool) -> Option<CardAction> {
    let mut on = enabled;
    let turned = switch_and_word(ui, enabled, BUTTON_HEIGHT, |ui| widgets::toggle_named(ui, &mut on, name).hover_tip(t("Turn the mod on or off for the next game"))).changed();
    turned.then_some(if on { CardAction::TurnOn } else { CardAction::TurnOff })
}

/// A mod's switch (`toggle`'s) and its word after it, ON or OFF, kept together where a row wraps
/// (the word never on a line of its own, away from its switch), `height` high, as the buttons
/// beside them are. What `toggle` made of the switch.
pub(super) fn switch_and_word(ui: &mut Ui, enabled: bool, height: f32, toggle: impl FnOnce(&mut Ui) -> egui::Response) -> egui::Response {
    let word = widgets::galley(ui, RichText::new(t(if enabled { "ON" } else { "OFF" })).font(strong(12.0)));
    // (A switch is 48 points wide: `widgets::toggle_named`.)
    let size = vec2(48.0 + ui.spacing().item_spacing.x + word.size().x, height);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let switch = toggle(ui);
        let (rect, _) = ui.allocate_exact_size(word.size(), Sense::hover());
        ui.painter().galley(rect.min, word, if enabled { GREEN } else { STEEL });
        switch
    }).inner
}

pub(super) fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb < 10.0 { format!("{mb:.1} MB") } else { format!("{mb:.0} MB") }
}

/// What a mod without a picture shows in its place: a plate of its own ([`paint_plate`]).
pub(super) struct Plate<'a> {
    /// Its id: its plate's colour and pattern, the same every time.
    pub id: &'a str,
    /// Its name, for its initials.
    pub name: &'a str,
    /// What kind of mod it is: its badge's shape, and the word stencilled in its corner.
    pub kind: crate::mod_library::Kind,
    /// Its own icon, struck in the badge's place where it has one.
    pub icon: Option<&'a TextureHandle>,
}

/// A mod's picture, cropped to fill (zooming in a little under the pointer; a `bundled`
/// banner fitted whole instead); without one (before it has come, offline, or a mod of the
/// player's own), its [`Plate`].
pub(super) fn paint_picture(painter: &egui::Painter, rect: Rect, texture: Option<&TextureHandle>, bundled: bool, hover: f32, plate: &Plate<'_>) {
    match texture {
        Some(texture) => {
            let size = texture.size_vec2();
            if bundled {
                // Composed banners need every ship visible, even in a narrow spotlight.
                // Fit the full illustration and keep hover zoom from clipping its subjects.
                let scale = (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
                let fitted = Rect::from_center_size(rect.center(), size * scale);
                painter.rect_filled(rect, 0.0, INSET);
                painter.image(texture.id(), fitted, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                let (want, have) = (rect.width() / rect.height(), size.x / size.y.max(1.0));
                let (mut u, mut v) = (1.0, 1.0);
                if have > want {
                    u = want / have;
                } else {
                    v = have / want;
                }
                let zoom = 1.0 - 0.04 * hover;
                let (u, v) = (u * zoom, v * zoom);
                let uv = Rect::from_min_max(pos2((1.0 - u) / 2.0, (1.0 - v) / 2.0), pos2((1.0 + u) / 2.0, (1.0 + v) / 2.0));
                painter.image(texture.id(), rect, uv, Color32::WHITE);
            }
            // Darker towards the edges, so the badges read.
            widgets::gradient_v(painter, Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + 44.0)), Color32::from_black_alpha(150), Color32::TRANSPARENT);
            widgets::gradient_v(painter, Rect::from_min_max(pos2(rect.min.x, rect.max.y - 44.0), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(130));
        }
        None => paint_plate(painter, rect, plate, hover),
    }
}

/// The colours a mod's plate is tinted in, one chosen by its id.
const PLATE_HUES: [Color32; 6] = [Color32::from_rgb(70, 92, 120), Color32::from_rgb(112, 74, 52), Color32::from_rgb(70, 104, 70), Color32::from_rgb(104, 64, 96), Color32::from_rgb(110, 98, 58), Color32::from_rgb(60, 98, 104)];

/// The patterns pressed into a mod's plate, one chosen by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pattern {
    /// A honeycomb.
    Hexes,
    /// Diagonal hatching.
    Hatching,
    /// Rings round the middle, as a radar's, and a cross through it.
    Rings,
    /// Ribs across, as a heat sink's.
    Ribs,
    /// Tread plate.
    Tread,
    /// Contour lines, as a map's.
    Contours,
}

impl Pattern {
    const ALL: [Pattern; 6] = [Pattern::Hexes, Pattern::Hatching, Pattern::Rings, Pattern::Ribs, Pattern::Tread, Pattern::Contours];
}

/// A plate of a mod's own, for a mod without a picture: dark metal in a colour of the mod's, a
/// pattern pressed into it (the mod's own, of six), lit over the middle, where its mark is
/// struck: its icon where it has one, else its initials in a steel badge shaped by its kind.
/// Its kind is stencilled along its foot where there is room. Never its name: the card's
/// caption and the details' heading give that, once.
pub(super) fn paint_plate(painter: &egui::Painter, rect: Rect, plate: &Plate<'_>, hover: f32) {
    let (tint, pattern, hash) = plate_look(plate.id);
    painter.add(metal::vgrad(rect, tint.lerp_to_gamma(Color32::BLACK, 0.55), Color32::from_rgb(12, 12, 10)));
    painter.add(metal::grime_over(painter.ctx(), rect, 1.0));
    paint_pattern(painter, rect, pattern, hash);
    // The light over the middle, where the mark is; the sides and the foot in shade.
    let centre = rect.center();
    // (The mark coming forward a little under the pointer, as a picture zooms in.)
    let side = badge_side(rect) * (1.0 + 0.04 * hover);
    for (grow, alpha) in [(2.2, 6), (1.6, 7), (1.15, 8)] {
        painter.circle_filled(centre, side * grow * 0.5, Color32::from_white_alpha(alpha));
    }
    widgets::gradient_h(painter, Rect::from_min_max(rect.min, pos2(rect.min.x + rect.width() * 0.22, rect.max.y)), Color32::from_black_alpha(90), Color32::TRANSPARENT);
    widgets::gradient_h(painter, Rect::from_min_max(pos2(rect.max.x - rect.width() * 0.22, rect.min.y), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(60));
    widgets::gradient_v(painter, Rect::from_min_max(pos2(rect.min.x, rect.max.y - 50.0), rect.max), Color32::TRANSPARENT, Color32::from_black_alpha(120));
    match plate.icon {
        // Its own icon, in a steel bezel.
        Some(icon) => {
            let at = Rect::from_center_size(centre, vec2(side, side) * 0.9);
            painter.rect_filled(at.translate(vec2(2.0, 3.0)), CornerRadius::same(3), Color32::from_black_alpha(130));
            painter.add(egui::Shape::Rect(egui::epaint::RectShape::filled(at, CornerRadius::same(2), Color32::WHITE).with_texture(icon.id(), square_uv(icon))));
            painter.add(metal::bezel(at, (side * 0.045).clamp(2.0, 5.0), side >= 60.0));
        }
        None => paint_badge(painter, centre, side, plate.kind, tint, &initials(plate.name)),
    }
    // Its kind, stencilled along the foot where the plate is tall enough to read it.
    if rect.height() >= 90.0 {
        let mut job = egui::text::LayoutJob::default();
        job.append(&ta_ui::i18n::upper(t(plate.kind.label())), 0.0, egui::TextFormat {
            font_id: strong(10.5), color: STEEL, extra_letter_spacing: ta_ui::i18n::tracking(1.6), ..Default::default()
        });
        let galley = painter.layout_job(job);
        if galley.size().x <= rect.width() - 24.0 {
            metal::outlined(painter, pos2(rect.min.x + 12.0, rect.max.y - 9.0 - galley.size().y), galley, STEEL);
        }
    }
}

/// A plate's colour and pattern, from the mod's id: the same every time, each from bits of its
/// own so that the two vary apart. With the id's hash, which places the pattern's hills.
fn plate_look(id: &str) -> (Color32, Pattern, u32) {
    let hash = id.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    (PLATE_HUES[hash as usize % PLATE_HUES.len()], Pattern::ALL[(hash >> 8) as usize % Pattern::ALL.len()], hash)
}

/// How large a plate's badge (or icon) is.
fn badge_side(rect: Rect) -> f32 {
    (rect.height() * 0.58).clamp(24.0, 132.0).min(rect.width() * 0.6)
}

/// A pattern pressed into a plate: each line a groove, dark, its lower lip catching the light
/// (a tread plate's bars raised instead). Scaled by the plate's height: a list's row has it as a
/// card has it, smaller.
fn paint_pattern(painter: &egui::Painter, rect: Rect, pattern: Pattern, hash: u32) {
    let u = (rect.height() / 6.0).max(6.0);
    let dark = Stroke::new(1.0, Color32::from_black_alpha(80));
    let lit = Stroke::new(1.0, Color32::from_white_alpha(13));
    let mut shapes = Vec::new();
    let groove = |shapes: &mut Vec<Shape>, points: Vec<Pos2>| {
        shapes.push(Shape::line(points.iter().map(|p| *p + vec2(0.0, 1.0)).collect(), lit));
        shapes.push(Shape::line(points, dark));
    };
    match pattern {
        Pattern::Hexes => {
            // Each cell's three upper edges: its neighbours' make the rest.
            let r = u * 1.2;
            let (w, h) = (r * 3f32.sqrt(), r * 1.5);
            for j in -1..=(rect.height() / h).ceil() as i32 {
                for i in -1..=(rect.width() / w).ceil() as i32 {
                    let c = pos2(rect.min.x + i as f32 * w + if j.rem_euclid(2) == 1 { w / 2.0 } else { 0.0 }, rect.min.y + j as f32 * h);
                    let corner = |k: f32| {
                        let a = (60.0 * k - 90.0f32).to_radians();
                        c + vec2(a.cos(), a.sin()) * r
                    };
                    groove(&mut shapes, vec![corner(5.0), corner(0.0), corner(1.0), corner(2.0)]);
                }
            }
        }
        Pattern::Hatching => {
            let step = u * 0.7;
            let n = ((rect.width() + rect.height()) / step).ceil() as i32;
            for k in 0..=n {
                let x = rect.min.x - rect.height() + k as f32 * step;
                groove(&mut shapes, vec![pos2(x, rect.max.y), pos2(x + rect.height(), rect.min.y)]);
            }
        }
        Pattern::Rings => {
            let c = rect.center();
            let reach = (rect.width().hypot(rect.height())) / 2.0;
            let mut radius = u * 1.4;
            while radius < reach {
                shapes.push(Shape::circle_stroke(c + vec2(0.0, 1.0), radius, lit));
                shapes.push(Shape::circle_stroke(c, radius, dark));
                radius += u * 0.85;
            }
            groove(&mut shapes, vec![pos2(rect.min.x, c.y), pos2(rect.max.x, c.y)]);
            groove(&mut shapes, vec![pos2(c.x, rect.min.y), pos2(c.x, rect.max.y)]);
        }
        Pattern::Ribs => {
            let step = u * 0.45;
            let mut y = rect.min.y + step;
            while y < rect.max.y {
                groove(&mut shapes, vec![pos2(rect.min.x, y), pos2(rect.max.x, y)]);
                y += step;
            }
        }
        Pattern::Tread => {
            // Raised bars, each turned against its neighbours': lit along the top, a shadow under.
            let step = u * 0.9;
            for j in 0..(rect.height() / step).ceil() as i32 {
                for i in 0..(rect.width() / step).ceil() as i32 {
                    let c = pos2(rect.min.x + (i as f32 + 0.5) * step, rect.min.y + (j as f32 + 0.5) * step);
                    let d = if (i + j) % 2 == 0 { vec2(0.26, -0.26) } else { vec2(0.26, 0.26) } * step;
                    shapes.push(Shape::line_segment([c - d + vec2(0.0, 1.5), c + d + vec2(0.0, 1.5)], Stroke::new(1.5, Color32::from_black_alpha(90))));
                    shapes.push(Shape::line_segment([c - d, c + d], Stroke::new(1.5, Color32::from_white_alpha(14))));
                }
            }
        }
        Pattern::Contours => {
            // The hills where the mod's id puts them.
            let phase = (hash >> 16) as f32 / 65536.0 * std::f32::consts::TAU;
            let step = u * 0.6;
            let lines = (rect.height() / step).ceil() as i32 + 1;
            for k in 0..lines {
                let y = rect.min.y + k as f32 * step;
                let points = (0..=32).map(|n| {
                    let t = n as f32 / 32.0;
                    let wave = (t * 7.5 + phase + k as f32 * 0.35).sin() + 0.5 * (t * 15.0 + phase * 1.7).sin();
                    pos2(rect.min.x + t * rect.width(), y + wave * step * 0.45)
                }).collect();
                groove(&mut shapes, points);
            }
        }
    }
    painter.add(Shape::Vec(shapes));
}

/// A badge's outline as its kind shapes it, round its middle, about 1 across from the middle to
/// an edge (screen axes, down positive): an overhaul's hexagon (the emblem's), a new race's
/// shield, a conversion's disc (another world), a map pack's square, an archive's octagon (a
/// crate's end), a mod of the player's own a diamond, a computer player's a chip (a square with
/// its corners cut, its pins along its sides: [`paint_pins`]). Each convex. With how wide its
/// lettering may be (over the badge's width) and how far its middle sits below the badge's.
fn badge_outline(kind: crate::mod_library::Kind) -> (Vec<egui::Vec2>, f32, f32) {
    use crate::mod_library::Kind;
    let round = |n: usize, start: f32| -> Vec<egui::Vec2> {
        (0..n).map(|k| {
            let a = (start + 360.0 * k as f32 / n as f32).to_radians();
            vec2(a.cos(), a.sin())
        }).collect()
    };
    match kind {
        Kind::Overhaul => (round(6, -90.0), 0.6, 0.0),
        Kind::NewRace => (vec![vec2(-0.84, -0.9), vec2(0.84, -0.9), vec2(0.84, 0.08), vec2(0.64, 0.54), vec2(0.33, 0.84), vec2(0.0, 1.0),
            vec2(-0.33, 0.84), vec2(-0.64, 0.54), vec2(-0.84, 0.08)], 0.62, -0.06),
        Kind::Conversion => (round(40, 0.0), 0.6, 0.0),
        Kind::MapPack => (vec![vec2(-0.86, -0.86), vec2(0.86, -0.86), vec2(0.86, 0.86), vec2(-0.86, 0.86)], 0.66, 0.0),
        Kind::Archive => (vec![vec2(-0.5, -0.92), vec2(0.5, -0.92), vec2(0.92, -0.5), vec2(0.92, 0.5), vec2(0.5, 0.92), vec2(-0.5, 0.92),
            vec2(-0.92, 0.5), vec2(-0.92, -0.5)], 0.66, 0.0),
        Kind::Mod => (vec![vec2(0.0, -1.05), vec2(1.05, 0.0), vec2(0.0, 1.05), vec2(-1.05, 0.0)], 0.5, 0.0),
        Kind::ComputerPlayer => (vec![vec2(-0.6, -0.8), vec2(0.6, -0.8), vec2(0.8, -0.6), vec2(0.8, 0.6), vec2(0.6, 0.8), vec2(-0.6, 0.8),
            vec2(-0.8, 0.6), vec2(-0.8, -0.6)], 0.6, 0.0),
    }
}

/// A chip's pins, three to a side, standing out from under a computer player's badge `side`
/// across round `centre`: steel, lit on the sides facing the light, each with its shadow.
fn paint_pins(painter: &egui::Painter, centre: Pos2, side: f32) {
    let half = side * 0.5;
    let (from, to, wide) = (0.7 * half, 1.0 * half, (0.12 * half).max(1.5));
    let lit = metal::STEEL_BODY.lerp_to_gamma(metal::STEEL_SHINE, 0.3);
    for (out, across) in [(vec2(0.0, -1.0), vec2(1.0, 0.0)), (vec2(-1.0, 0.0), vec2(0.0, 1.0)), (vec2(1.0, 0.0), vec2(0.0, 1.0)), (vec2(0.0, 1.0), vec2(1.0, 0.0))] {
        for along in [-0.42, 0.0, 0.42] {
            let base = centre + across * along * half;
            let pin = Rect::from_two_pos(base + out * from - across * wide * 0.5, base + out * to + across * wide * 0.5);
            painter.rect_filled(pin.translate(vec2(2.0, 3.0)), 0.0, Color32::from_black_alpha(110));
            // (Those facing up and to the left catch the light, as the rim's upper edges do.)
            let facing = out.y < 0.0 || out.x < 0.0;
            painter.rect_filled(pin, CornerRadius::same(1), if facing { lit } else { metal::STEEL_SHADE });
            painter.rect_stroke(pin, CornerRadius::same(1), Stroke::new(1.0, metal::STEEL_EDGE), StrokeKind::Inside);
        }
    }
}

/// A steel badge `side` across round `centre`, shaped by `kind` ([`badge_outline`]): its rim lit
/// along its upper edges, the well inside it sunk (shaded under the rim's upper edges, the mod's
/// colour, `tint`, deep in it), `letters` struck in it in TA's cream stencil.
fn paint_badge(painter: &egui::Painter, centre: Pos2, side: f32, kind: crate::mod_library::Kind, tint: Color32, letters: &str) {
    let (outline, wide, drop) = badge_outline(kind);
    let at = |scale: f32| -> Vec<Pos2> { outline.iter().map(|p| centre + *p * side * 0.5 * scale).collect() };
    let (outer, inner) = (at(1.0), at(0.8));
    let (top, foot) = (centre.y - side * 0.5, centre.y + side * 0.5);
    let down = |p: Pos2| ((p.y - top) / (foot - top)).clamp(0.0, 1.0);
    if kind == crate::mod_library::Kind::ComputerPlayer { paint_pins(painter, centre, side); }
    painter.add(Shape::convex_polygon(outer.iter().map(|p| *p + vec2(2.0, 3.0)).collect(), Color32::from_black_alpha(120), Stroke::NONE));
    let rim_top = metal::STEEL_BODY.lerp_to_gamma(metal::STEEL_SHINE, 0.2);
    painter.add(fan(centre, &outer, |p| rim_top.lerp_to_gamma(metal::STEEL_SHADE, down(p))));
    let (well_top, well_foot) = (INSET, tint.lerp_to_gamma(Color32::BLACK, 0.72));
    painter.add(fan(centre, &inner, |p| well_top.lerp_to_gamma(well_foot, down(p))));
    // The rim's edges facing the light lit, the others shaded; the well's the other way round.
    let edges = |points: &[Pos2], upper: Stroke, lower: Stroke| -> Vec<Shape> {
        points.iter().zip(points.iter().cycle().skip(1)).map(|(a, b)| {
            let stroke = if (a.y + b.y) / 2.0 < centre.y { upper } else { lower };
            Shape::line_segment([*a, *b], stroke)
        }).collect()
    };
    painter.extend(edges(&outer, Stroke::new(1.0, Color32::from_white_alpha(90)), Stroke::new(1.0, Color32::from_black_alpha(110))));
    painter.extend(edges(&inner, Stroke::new(1.5, Color32::from_black_alpha(150)), Stroke::new(1.0, Color32::from_white_alpha(36))));
    painter.add(Shape::closed_line(outer, Stroke::new(1.0, metal::STEEL_EDGE)));
    if letters.is_empty() { return; }
    // The letters as large as the well lets them be: fewer letters, larger.
    let tall = side * match letters.chars().count() { 1 => 0.5, 2 => 0.42, 3 => 0.33, _ => 0.27 };
    let mut galley = painter.layout_no_wrap(letters.to_string(), display(tall), CREAM);
    if galley.size().x > side * wide {
        galley = painter.layout_no_wrap(letters.to_string(), display(tall * side * wide / galley.size().x), CREAM);
    }
    // (Centred by its capitals' ink, not its line's box.)
    let (cap_top, cap_foot) = metal::cap_band(&galley);
    let at = pos2(centre.x - galley.size().x / 2.0, centre.y + side * drop - (cap_top + cap_foot) / 2.0);
    metal::embossed(painter, at, galley, CREAM);
}

/// A convex outline filled from its middle, each corner in the colour `colour` gives it there.
fn fan(centre: Pos2, outline: &[Pos2], colour: impl Fn(Pos2) -> Color32) -> Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(centre, colour(centre));
    for p in outline {
        mesh.colored_vertex(*p, colour(*p));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    Shape::mesh(mesh)
}

/// A mod's initials, for its plate: the first letter of each word of its name that counts (not
/// "the", "of", "and"..., nor a first "TA", the game's own name, with which many mods' names begin
/// and which tells none of them apart), up to three; of a name of one word, the whole of it where
/// it is an abbreviation of two to four capitals (CZTA), else its first three letters (TA:
/// Escalation's ESC, TA: Enhanced's ENH).
pub(super) fn initials(name: &str) -> String {
    const SMALL: [&str; 6] = ["the", "of", "and", "a", "an", "for"];
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let mut counted: Vec<&str> = words.iter().copied().filter(|word| !SMALL.contains(&word.to_lowercase().as_str())).collect();
    if counted.len() > 1 && counted[0] == "TA" { counted.remove(0); }
    let words = if counted.is_empty() { words } else { counted };
    let first = |word: &str| word.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    match words.as_slice() {
        [] => String::new(),
        [word] if (2..=4).contains(&word.chars().count()) && word.chars().all(|c| c.is_uppercase() || c.is_ascii_digit()) => word.to_string(),
        [word] => word.chars().take(3).flat_map(char::to_uppercase).collect(),
        many => many.iter().take(3).map(|word| first(word)).collect(),
    }
}

/// How wide `add`'s widgets come out side by side, laid out unseen and far from where the pointer
/// can be (a measuring copy at the row's start would show a disabled control's reason over
/// whatever the row holds there).
pub(super) fn row_width(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui)) -> f32 {
    let far = Rect::from_min_size(pos2(-1.0e5, -1.0e5), vec2(ui.available_width().max(1.0), ui.available_height().max(1.0)));
    let mut sizer = ui.new_child(egui::UiBuilder::new().id_salt(key).max_rect(far).sizing_pass().invisible().layout(egui::Layout::left_to_right(egui::Align::Center)));
    add(&mut sizer);
    sizer.min_rect().width()
}

/// The middle square of a picture, as texture coordinates: an icon not square, shown square.
pub(super) fn square_uv(texture: &TextureHandle) -> Rect {
    let [width, height] = texture.size();
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    if width > height {
        let u = height / width;
        Rect::from_min_max(pos2((1.0 - u) / 2.0, 0.0), pos2((1.0 + u) / 2.0, 1.0))
    } else {
        let v = width / height;
        Rect::from_min_max(pos2(0.0, (1.0 - v) / 2.0), pos2(1.0, (1.0 + v) / 2.0))
    }
}

/// A small label on a dark plate, with a lit lamp.
pub(super) fn badge(ui: &Ui, painter: &egui::Painter, at: Pos2, text: &str, color: Color32, align: Align2) {
    let galley = widgets::galley(ui, RichText::new(text).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.2)));
    let rect = align.anchor_size(at, galley.size() + vec2(24.0, 8.0));
    painter.rect(rect, CornerRadius::same(2), Color32::from_black_alpha(200), Stroke::new(1.0, metal::STEEL_SHADE), StrokeKind::Inside);
    painter.add(metal::lamp(pos2(rect.min.x + 10.0, rect.center().y), 2.8, color, 1.0));
    painter.galley(pos2(rect.min.x + 18.0, rect.center().y - galley.size().y / 2.0), galley, color);
}

/// The height [`progress`] takes: its label, then its rail.
const PROGRESS_HEIGHT: f32 = 42.0;
/// Where its rail starts, under the label.
const RAIL_TOP: f32 = 20.0;
/// A cross's width (`widgets::icon_button`'s).
const CROSS: f32 = 26.0;

/// A progress rail: filled to `fraction`, or with stripes marching along it when there is
/// nothing to count; `label` over it.
pub(super) fn progress(ui: &mut Ui, width: f32, fraction: Option<f32>, label: &str) -> egui::Response {
    let width = width.min(ui.available_width()).max(1.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, PROGRESS_HEIGHT), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, ui.is_enabled(), label));
    let response = response.hover_tip(label);
    let rail = Rect::from_min_max(pos2(rect.left(), rect.top() + RAIL_TOP), rect.max);
    ta_ui::progress::paint(ui, rail, fraction, true);
    let text = egui::WidgetText::from(RichText::new(label).font(strong(12.0)).extra_letter_spacing(ta_ui::i18n::tracking(0.6)))
        .into_galley(ui, Some(egui::TextWrapMode::Truncate), (width - 12.0).max(1.0), egui::TextStyle::Body);
    // Keep the readable value clear of the moving construction head at every
    // fraction, especially the middle of a download.
    ui.painter().galley(pos2(rect.center().x - text.size().x / 2.0, rect.top()), text, TEXT_BRIGHT);
    response
}

/// How wide a rail with a cross beside it is: the rest of the row (the same with the cross or
/// without it, so that a rail keeps its length as the cross comes and goes).
pub(super) fn rail_width(ui: &Ui) -> f32 {
    (ui.available_width() - CROSS - ui.spacing().item_spacing.x).max(1.0)
}

/// A progress rail `width` across (`None`: the rest of the row, [`rail_width`]) with a cross
/// beside it, level with the rail rather than with its label: the rail's response, and the cross's.
pub(super) fn progress_with_cross(ui: &mut Ui, width: Option<f32>, fraction: Option<f32>, label: &str) -> (egui::Response, egui::Response) {
    let width = width.unwrap_or_else(|| rail_width(ui));
    ui.horizontal_top(|ui| {
        let rail = progress(ui, width, fraction, label);
        let cross = level_with_rail(ui, CROSS, |ui| widgets::icon_button(ui, widgets::Glyph::Close, true));
        (rail, cross)
    })
    .inner
}

/// `add`'s widget, `height` tall, set down far enough to sit level with the rail of a [`progress`]
/// beside it in a row laid out from the top (`Ui::horizontal_top`), under the rail's label.
pub(super) fn level_with_rail<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.add_space((RAIL_TOP + (PROGRESS_HEIGHT - RAIL_TOP - height) / 2.0).max(0.0));
        add(ui)
    })
    .inner
}

/// Bits of colour bursting up from `origin` and falling, `age` seconds in.
pub(super) fn confetti(painter: &egui::Painter, origin: Pos2, age: f32, seed: &str) {
    let mut state = seed.bytes().fold(0x9e37_79b9u32, |h, b| h.rotate_left(5) ^ b as u32).wrapping_mul(2_654_435_761);
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1u32 << 24) as f32
    };
    let colors = [AMBER, AMBER_BRIGHT, GREEN, SKY, TEXT_BRIGHT];
    let fade = (1.0 - (age - CELEBRATION + 0.6).max(0.0) / 0.6).clamp(0.0, 1.0);
    for i in 0..42 {
        let angle = std::f32::consts::PI * (1.1 + 0.8 * random());
        let speed = 160.0 + 260.0 * random();
        let spin = (random() - 0.5) * 14.0;
        let size = 3.0 + 3.5 * random();
        let p = origin + vec2(angle.cos(), angle.sin()) * speed * age + vec2(0.0, 420.0 * age * age);
        let a = spin * age + i as f32;
        let (s, c) = a.sin_cos();
        let corner = |dx: f32, dy: f32| p + vec2(dx * c - dy * s, dx * s + dy * c) * size;
        let color = colors[i % colors.len()].gamma_multiply(fade);
        painter.add(Shape::convex_polygon(vec![corner(-1.0, -0.5), corner(1.0, -0.5), corner(1.0, 0.5), corner(-1.0, 0.5)], color, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_text(shape: &Shape, text: &mut String) {
        match shape {
            Shape::Text(item) => { text.push_str(&item.galley.job.text); text.push('\n'); }
            Shape::Vec(items) => for item in items { collect_text(item, text); },
            _ => {}
        }
    }

    #[test]
    fn failed_mod_updates_keep_their_error_and_manual_import_visible() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let entry = &catalogue::MODS[0];
        for installed in [None, Some("old version")] {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
            let mut bounds = Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| {
                footer_ui(ui, entry, installed, false, Some(&Stage::Failed("Connection interrupted".into())), None, false, None, None);
                bounds = ui.min_rect();
            });
            output.textures_delta.clear();
            let mut text = String::new();
            for shape in &output.shapes { collect_text(&shape.shape, &mut text); }
            assert!(text.contains("Connection interrupted"), "failed upgrades must explain the failure");
            assert!(text.contains("INSTALL FROM FILE…"), "manual recovery remains available after a failed download");
            assert!(bounds.max.x <= 301.0, "wrapped controls fit a compact card: {bounds:?}");
            // (The reason where the rail was, over the buttons: under them it fell below the fold.)
            fn top(shape: &Shape, words: &str) -> Option<f32> {
                match shape {
                    Shape::Text(text) if text.galley.job.text.contains(words) => Some(text.pos.y),
                    Shape::Vec(items) => items.iter().find_map(|shape| top(shape, words)),
                    _ => None,
                }
            }
            let at = |words: &str| output.shapes.iter().find_map(|shape| top(&shape.shape, words)).unwrap_or_else(|| panic!("{words} shown"));
            assert!(at("Connection interrupted") < at("INSTALL FROM FILE…"), "a failure's reason comes before the buttons that try again");
        }
    }

    #[test]
    fn project_and_download_host_links_open_their_own_pages() {
        fn text_center(shape: &Shape, label: &str) -> Option<Pos2> {
            match shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    // Wrapped inline links include leading space from preceding controls.
                    // Click visible text, not the galley center (which may be another button).
                    let row = text.galley.rows.iter().find(|row| !row.glyphs.is_empty())?;
                    let at = text.pos + row.rect_without_leading_space().center().to_vec2();
                    Some(at)
                }
                Shape::Vec(items) => items.iter().find_map(|shape| text_center(shape, label)),
                _ => None,
            }
        }
        let entry = catalogue::get("totalmayhem").unwrap();
        for (label, expected) in [("WEBSITE ↗", entry.page()), ("MODDB ↗", entry.source_page())] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
            let mut bounds = Rect::NOTHING;
            let mut output = ctx.run_ui(input(), |ui| {
                footer_ui(ui, entry, None, false, None, None, false, None, None);
                bounds = ui.min_rect();
            });
            output.textures_delta.clear();
            let mut text = String::new();
            for shape in &output.shapes { collect_text(&shape.shape, &mut text); }
            assert!(text.contains("GET ·") && text.contains("INSTALL FROM FILE…"), "project links retain download and import controls");
            assert!(bounds.max.x <= 301.0, "project and provider controls wrap within compact cards: {bounds:?}");
            let at = output.shapes.iter().find_map(|shape| text_center(&shape.shape, label)).expect("link is visible");
            let mut action = None;
            for pressed in [true, false] {
                let mut raw = input();
                raw.events = vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
                ctx.run_ui(raw, |ui| { action = footer_ui(ui, entry, None, false, None, None, false, None, None); }).drop_without_applying_deltas();
            }
            assert!(matches!(action, Some(CardAction::Open(ref url)) if url == &expected), "{label} opens its own page");
        }
    }

    /// PLAY on an installed mod's card waits while the game runs: pressed, it switched the
    /// conversion for a game that never started.
    #[test]
    fn play_on_a_card_waits_while_the_game_runs() {
        fn centre(shape: &Shape, label: &str) -> Option<Pos2> {
            match shape {
                Shape::Text(text) if text.galley.job.text == label => Some(text.pos + text.galley.rect.center().to_vec2()),
                Shape::Vec(items) => items.iter().find_map(|shape| centre(shape, label)),
                _ => None,
            }
        }
        let entry = catalogue::get("totalmayhem").unwrap();
        for running in [true, false] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
            let mut output = ctx.run_ui(input(), |ui| { footer_ui(ui, entry, Some(entry.release().version), true, None, None, running, None, None); });
            output.textures_delta.clear();
            let at = output.shapes.iter().find_map(|shape| centre(&shape.shape, "PLAY")).expect("PLAY is shown");
            let mut action = None;
            for pressed in [true, false] {
                let mut raw = input();
                raw.events = vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
                ctx.run_ui(raw, |ui| { action = action.take().or(footer_ui(ui, entry, Some(entry.release().version), true, None, None, running, None, None)); }).drop_without_applying_deltas();
            }
            assert_eq!(matches!(action, Some(CardAction::Play)), !running, "the game running: {running}");
        }
    }

    #[test]
    fn manual_only_mod_card_keeps_website_and_import_without_download_controls() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let entry = catalogue::get("finalfrontier").unwrap();
        for installed in [None, Some("old version"), Some("7.4")] {
            for online in [false, true] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
                let mut bounds = Rect::NOTHING;
                let mut output = ctx.run_ui(input, |ui| {
                    footer_ui(ui, entry, installed, false, None, (!online).then_some("The launcher is offline."), false, None, None);
                    bounds = ui.min_rect();
                });
                output.textures_delta.clear();
                let mut text = String::new();
                for shape in output.shapes { collect_text(&shape.shape, &mut text); }
                assert!(text.contains("WEBSITE"));
                assert_eq!(text.contains("INSTALL FROM FILE…"), installed != Some("7.4"));
                assert_eq!(text.contains("PLAY"), installed.is_some());
                for unwanted in ["GET ·", "UPDATE ·", "DOWNLOAD LINKS", "Main download", "Backup download", "Optional downloads"] {
                    assert!(!text.contains(unwanted), "manual-only cards must not offer {unwanted}");
                }
                assert!(bounds.max.x <= 301.0, "manual controls fit compact cards: {bounds:?}");
            }
        }
    }

    #[test]
    fn unverified_project_keeps_import_and_installed_controls_without_stale_updates() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let entry = Box::leak(Box::new(Entry { file: None, fit: Fit::Unverified, ..*catalogue::get("escalation").unwrap() }));
        for installed in [None, Some("Gold 9.4.0"), Some("Gold 10.2.0"), Some("unverified")] {
            for online in [false, true] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
                let mut bounds = Rect::NOTHING;
                let mut output = ctx.run_ui(input, |ui| {
                    footer_ui(ui, entry, installed, true, None, (!online).then_some("The launcher is offline."), false, None, None);
                    bounds = ui.min_rect();
                });
                output.textures_delta.clear();
                let mut text = String::new();
                for shape in output.shapes { collect_text(&shape.shape, &mut text); }
                assert!(text.contains("WEBSITE") && text.contains("INSTALL FROM FILE…"));
                assert_eq!(text.contains("PLAY"), installed.is_some());
                assert_eq!(text.lines().any(|line| line == "ON"), installed.is_some(), "installed imports retain the enabled control");
                for unwanted in ["GET ·", "UPDATE ·", "MODDB", "DOWNLOAD LINKS"] {
                    assert!(!text.contains(unwanted), "unverified project cards must not offer {unwanted}");
                }
                assert!(bounds.max.x <= 301.0, "project controls fit compact cards: {bounds:?}");
            }
        }
        assert!(!crate::mod_library::plays_well(entry, false, &crate::validation::ValidationStatus::Unknown));
    }

    /// An older copy waiting for its update is on or off all the same: its details have its switch
    /// beside UPDATE, and a click on it turns the mod off (or on).
    #[test]
    fn an_outdated_copy_keeps_its_switch() {
        // (A label in a wrapped row is laid out from the row's start: its words where they show.)
        fn centre(shape: &Shape, label: &str) -> Option<Pos2> {
            match shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    let row = text.galley.rows.iter().find(|row| !row.glyphs.is_empty())?;
                    Some(text.pos + row.rect_without_leading_space().center().to_vec2())
                }
                Shape::Vec(items) => items.iter().find_map(|shape| centre(shape, label)),
                _ => None,
            }
        }
        let entry = catalogue::get("totalmayhem").unwrap();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420.0, 700.0))), ..Default::default() };
        let mut output = ctx.run_ui(input(), |ui| { footer_ui(ui, entry, Some("0.9"), true, None, None, false, None, None); });
        output.textures_delta.clear();
        let mut text = String::new();
        for shape in &output.shapes { collect_text(&shape.shape, &mut text); }
        assert!(text.contains("UPDATE ·") && text.lines().any(|line| line == "ON"), "its update and its switch: {text}");
        // The switch is just before its word.
        let word = output.shapes.iter().find_map(|shape| centre(&shape.shape, "ON")).expect("ON is shown");
        let at = word - vec2(40.0, 0.0);
        let mut action = None;
        for pressed in [true, false] {
            let mut raw = input();
            raw.events = vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
            ctx.run_ui(raw, |ui| { action = action.take().or(footer_ui(ui, entry, Some("0.9"), true, None, None, false, None, None)); }).drop_without_applying_deltas();
        }
        assert!(matches!(action, Some(CardAction::TurnOff)), "turned off by its switch");
    }

    /// The card offers UPDATE only for an older copy than the catalogue's release: never to put
    /// the release over a newer copy, nor over the same written with a "v".
    #[test]
    fn update_is_offered_only_over_an_older_copy() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let entry = catalogue::get("totalmayhem").unwrap();
        let file = entry.file.unwrap();
        for (installed, offered) in [("0.9", true), (&*format!("v{}", file.version), false), ("99.0.0", false)] {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { footer_ui(ui, entry, Some(installed), true, None, None, false, None, None); });
            output.textures_delta.clear();
            let mut text = String::new();
            for shape in output.shapes { collect_text(&shape.shape, &mut text); }
            assert_eq!(text.contains("UPDATE ·"), offered, "{installed} against {}: {text}", file.version);
        }
    }

    #[test]
    fn install_stages_read_the_same_everywhere() {
        let (fraction, label) = stage_progress(&Stage::Copying { got: 1 << 20, total: 4 << 20 });
        assert_eq!((fraction, label.as_str()), (Some(0.25), "Copying 1.0 MB / 4.0 MB"));
        assert_eq!(stage_progress(&Stage::Queued), (None, "WAITING FOR THE ONE BEFORE".to_string()));
        assert!(stage_progress(&Stage::Failed("x".into())).1.is_empty());
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!(megabytes(26_035_480), "25 MB");
        assert_eq!(megabytes(899_690), "0.9 MB");
    }

    #[test]
    fn release_metadata_is_visible_for_manual_and_unavailable_mods() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for (id, version, date, size) in [("escalation", "Gold 10.2.0", "2026-08-08", "335 MB"),
            ("totalmayhem", "11.3.0", "2024-06-20", "25 MB"), ("finalfrontier", "7.4", "Unknown", "8.2 MB"),
            ("czta", "Unknown", "Unknown", "Unknown")] {
            let mut bounds = Rect::NOTHING;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(280.0, 700.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { release_details(ui, catalogue::get(id).unwrap()); bounds = ui.min_rect(); });
            output.textures_delta.clear();
            let mut text = String::new();
            for shape in output.shapes { collect_text(&shape.shape, &mut text); }
            for wanted in [format!("Version: {version}"), format!("Released: {date}"), format!("Download: {size}")] {
                assert!(text.contains(&wanted), "{id}: missing {wanted}");
            }
            assert!(bounds.max.x <= 281.0, "metadata fits compact cards: {bounds:?}");
        }
    }

    /// A rail with a cross beside it runs the rest of the row, the cross level with the rail (not
    /// with the label over it), and the rail as long with the cross as without it.
    #[test]
    fn a_rails_cross_sits_level_with_it_at_the_rows_end() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for width in [420.0, 900.0, 1800.0] {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 300.0))), ..Default::default() };
            let (mut rail, mut cross, mut alone, mut row) = (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING, 0.0);
            let mut output = ctx.run_ui(input, |ui| {
                row = ui.available_width();
                let (a, b) = progress_with_cross(ui, None, Some(0.88), "202 MB / 228 MB  ·  2 s left");
                (rail, cross) = (a.rect, b.rect);
                alone = progress(ui, rail_width(ui), None, "CHECKING THE DOWNLOAD…").rect;
            });
            output.textures_delta.clear();
            assert!((cross.right() - (rail.left() + row)).abs() < 0.5, "the cross ends the row at {width}: {rail:?} {cross:?} in {row}");
            assert!(cross.left() > rail.right(), "beside the rail, not over it: {rail:?} {cross:?}");
            let level = rail.top() + RAIL_TOP + (PROGRESS_HEIGHT - RAIL_TOP) / 2.0;
            assert!((cross.center().y - level).abs() < 0.5, "level with the rail at {width}: {} against {level}", cross.center().y);
            assert!((alone.width() - rail.width()).abs() < 0.5, "as long without the cross: {alone:?} {rail:?}");
        }
    }

    /// The widgets a frame named for screen readers, by name: where each is.
    fn spoken(output: &mut egui::FullOutput) -> Vec<(String, Rect)> {
        let nodes = output.platform_output.accesskit_update.take().map(|tree| tree.nodes).unwrap_or_default();
        nodes.iter().filter_map(|(_, node)| {
            let (name, b) = (node.label()?, node.bounds()?);
            Some((name.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32))))
        }).collect()
    }

    /// A catalogue mod's actions are one flow of buttons at one height (as a mod's not in the
    /// catalogue are): each goes on to the next row only when the row it would follow on has no
    /// room for it (a row for each kind of action pushed MOD INFO and REMOVE below the details'
    /// fold at the default window's size), and REMOVE comes last.
    #[test]
    fn a_mods_actions_are_one_flow_at_one_height() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let width = 300.0;
        for (id, installed) in [("escalation", true), ("totalmayhem", true), ("totalmayhem", false)] {
            let entry = catalogue::get(id).unwrap();
            let version = installed.then(|| entry.release().version);
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 700.0))), ..Default::default() };
            let mut right = 0.0;
            let mut output = ctx.run_ui(input, |ui| {
                right = ui.max_rect().right();
                footer_ui(ui, entry, version, true, None, None, false, None, None);
            });
            output.textures_delta.clear();
            let labels: &[&str] = if installed { &["PLAY", "WEBSITE ↗", "MOD INFO", "REMOVE"] } else { &["WEBSITE ↗", "MOD INFO"] };
            let mut buttons: Vec<(String, Rect)> = spoken(&mut output).into_iter()
                .filter(|(name, _)| labels.contains(&name.as_str()) || name.starts_with("GET ·") || name == "INSTALL FROM FILE…" || name == "MODDB ↗")
                .collect();
            for label in labels { assert!(buttons.iter().any(|(name, _)| name == label), "{id}: {label} shown: {buttons:?}"); }
            for (name, rect) in &buttons { assert!((rect.height() - BUTTON_HEIGHT).abs() < 0.5, "{id}: {name} as tall as the others: {rect:?}"); }
            buttons.sort_by(|a, b| (a.1.top(), a.1.left()).partial_cmp(&(b.1.top(), b.1.left())).unwrap());
            for pair in buttons.windows(2) {
                let ((before, a), (after, b)) = (&pair[0], &pair[1]);
                if b.top() > a.top() + 0.5 {
                    assert!(a.right() + 8.0 + b.width() > right + 0.5, "{id}: {after} had room after {before} on its row: {buttons:?}");
                }
            }
            if installed { assert_eq!(buttons.last().map(|(name, _)| name.as_str()), Some("REMOVE"), "{id}: REMOVE last: {buttons:?}"); }
        }
    }

    /// A release with download links of its own offers them on a button as the others are (not
    /// egui's own, shorter one), its menu opening under it.
    #[test]
    fn download_links_are_a_button_as_the_others_are() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let base = catalogue::get("totalmayhem").unwrap();
        let file = catalogue::File { download: Download::Direct(&["https://example.invalid/main.zip", "https://example.invalid/backup.zip"]), ..base.file.unwrap() };
        let entry: &'static Entry = Box::leak(Box::new(Entry { file: Some(file), ..*base }));
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { footer_ui(ui, entry, None, false, None, None, false, None, None); });
            output.textures_delta.clear();
            spoken(&mut output)
        };
        let shown = frame(Vec::new());
        let links = shown.iter().find(|(name, _)| name == "DOWNLOAD LINKS").map(|(_, rect)| *rect).expect("DOWNLOAD LINKS shown");
        assert!((links.height() - BUTTON_HEIGHT).abs() < 0.5, "as tall as the others: {links:?}");
        let at = links.center();
        frame(vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
        }
        let shown = frame(Vec::new());
        let main = shown.iter().find(|(name, _)| name == "Main download").map(|(_, rect)| *rect).unwrap_or_else(|| panic!("its menu open: {shown:?}"));
        assert!(main.top() >= links.bottom() - 0.5, "under the button: {main:?} {links:?}");
        assert!(shown.iter().any(|(name, _)| name == "Backup download"), "every link offered");
    }

    /// A plate's initials: one letter a word that counts, up to three (a first TA does not); one
    /// word, the whole of an abbreviation, else its first three letters. Every catalogue mod's
    /// apart from the others'.
    #[test]
    fn a_plates_initials_read_as_the_names_do() {
        for (name, want) in [("Total Mayhem", "TM"), ("TA: Escalation", "ESC"), ("TA: Enhanced", "ENH"), ("TA Frenzy", "FRE"), ("The Secret Forces", "SF"),
            ("Talon", "TAL"), ("CZTA", "CZTA"), ("TA", "TA"), ("The Extraordinarily Thorough Balance Overhaul: Community League Edition", "ETB"),
            ("my units", "MU"), ("ship-hulls", "SH"), ("The", "THE"), ("", ""), ("Überkrieg", "ÜBE"), ("戦争", "戦争")] {
            assert_eq!(initials(name), want, "{name}");
        }
        let all: Vec<String> = crate::catalogue::MODS.iter().map(|entry| initials(entry.name)).collect();
        for (index, one) in all.iter().enumerate() {
            assert!(!all[index + 1..].contains(one), "two of the catalogue's mods are {one}: {all:?}");
        }
    }

    /// A mod without a picture shows its initials on its plate, never its name (the caption under
    /// a card and the heading of the details give it), and its kind where the plate is tall
    /// enough: every kind's badge, on every pattern.
    #[test]
    fn a_plate_shows_initials_and_kind_but_never_the_name() {
        use crate::mod_library::Kind;
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for (rect, kind_shown) in [(Rect::from_min_size(pos2(10.0, 10.0), vec2(330.0, 165.0)), true), (Rect::from_min_size(pos2(10.0, 10.0), vec2(104.0, 58.0)), false)] {
            for kind in [Kind::Overhaul, Kind::NewRace, Kind::Conversion, Kind::MapPack, Kind::Archive, Kind::Mod, Kind::ComputerPlayer] {
                // (Ids enough for every pattern.)
                let ids: Vec<String> = (0..60).map(|n| format!("mod-{n}")).collect();
                let mut patterns = Vec::new();
                for id in &ids {
                    let pattern = plate_look(id).1;
                    if patterns.contains(&pattern) { continue; }
                    patterns.push(pattern);
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() };
                    let mut output = ctx.run_ui(input, |ui| {
                        let painter = ui.painter().with_clip_rect(rect);
                        paint_picture(&painter, rect, None, false, 0.0, &Plate { id, name: "Naval Additions", kind, icon: None });
                    });
                    output.textures_delta.clear();
                    let mut text = String::new();
                    for shape in &output.shapes { collect_text(&shape.shape, &mut text); }
                    assert!(text.lines().any(|line| line == "NA"), "{kind:?} {id}: its initials: {text}");
                    assert!(!text.to_uppercase().contains("NAVAL"), "{kind:?} {id}: never its name: {text}");
                    assert_eq!(text.contains(&ta_ui::i18n::upper(t(kind.label()))), kind_shown, "{kind:?} at {rect:?}: {text}");
                }
                assert_eq!(patterns.len(), Pattern::ALL.len(), "every pattern tried");
            }
        }
    }
}
