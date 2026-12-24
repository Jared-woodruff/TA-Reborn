//! The Mods library's parts for the catalogue's mods: what can be done with one (GET, UPDATE, PLAY, its
//! switch, an import, its check), its pages and downloads, what is known of its release, its picture, the
//! mark of one that has none, the badge on it, progress rails and the celebration of an install.

use ta_ui::tooltip::TooltipExt as _;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};

use crate::app::Action;
use crate::catalogue::{self, Download, Entry, Fit};
use crate::getmods::Stage;
use crate::library::Fact;
use crate::theme::*;
use crate::widgets;
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};

/// Something there is to do with the chosen mod, on a button of its own.
pub(super) struct Deed {
    /// Which it is: its button's name for the keys, wherever it stands among the others.
    pub key: &'static str,
    /// On its button, translated.
    pub label: String,
    /// What it comes to, under the pointer.
    pub tip: String,
    /// Why it cannot be done now, where it cannot.
    pub why_not: Option<String>,
    pub does: Does,
}

/// What a [`Deed`] asks for.
pub(super) enum Does {
    Act(Action),
    /// The list of the mod's computer players, to choose which to play against.
    Against,
}

impl Deed {
    pub(super) fn new(key: &'static str, label: impl Into<String>, tip: impl Into<String>, action: Action) -> Self {
        Self { key, label: label.into(), tip: tip.into(), why_not: None, does: Does::Act(action) }
    }

    /// Not to be done now, where there is a reason (`why`).
    pub(super) fn unless(mut self, why: Option<impl Into<String>>) -> Self {
        self.why_not = why.map(Into::into);
        self
    }
}

/// The [`Deed`] that turns a mod on or off.
pub(super) const SWITCH: &str = "switch";

/// An installed mod turned on or off, whichever it is not.
pub(super) fn switch_deed(id: &str, on: bool) -> Deed {
    let (label, action) = if on { (n("TURN OFF"), Action::DisableMod(id.into())) } else { (n("TURN ON"), Action::EnableMod(id.into())) };
    Deed::new(SWITCH, t(label), t("Turn the mod on or off for the next game"), action)
}

/// All there is to know of how a mod fares.
pub(super) fn info_deed(id: &str) -> Deed {
    Deed::new("info", t("MOD INFO"), t("View validation results and known compatibility issues"), Action::ShowModReport(id.into()))
}

/// How long the celebration of a finished install lasts.
pub(super) const CELEBRATION: f32 = 2.2;

/// An install's progress as a rail shows it: how far it has come as a whole ([`share`]; `own`, from a file of
/// the player's own) and what is going on.
pub(super) fn stage_progress(stage: &Stage, own: bool) -> (Option<f32>, String) {
    let words = match stage {
        Stage::Queued => t("WAITING ITS TURN").to_string(),
        Stage::Connecting => t("CONNECTING…").to_string(),
        Stage::Downloading { got, total, since } => {
            let secs = since.elapsed().as_secs_f32();
            let mut text = format!("{} / {}", megabytes(*got), megabytes(*total));
            if *got > 0 && secs > 1.0 { text.push_str(&format!("  ·  {}", time_left((*total - (*got).min(*total)) as f32 * secs / *got as f32))); }
            text
        }
        Stage::Checking => t("CHECKING THE FILE…").to_string(),
        Stage::Copying { got, total } => tf("Copying {done} / {total}", &[("done", &megabytes(*got)), ("total", &megabytes(*total))]),
        Stage::Unpacking => t("UNPACKING AND INSTALLING…").to_string(),
        Stage::Sorting { .. } => t("LOOKING THROUGH ITS FILES…").to_string(),
        Stage::Waiting => t("READY · IT INSTALLS WHEN THE GAME CLOSES").to_string(),
        Stage::Cancelling => t("CANCELLING…").to_string(),
        Stage::Done { .. } | Stage::Cancelled | Stage::Failed(_) | Stage::Asked => String::new(),
    };
    (share(stage, own), words)
}

/// How far an install has come as a whole (0 to 1): each of its steps has its part of it, by how long it takes,
/// so that nothing goes back from one step to the next. Most of it is the download; of a file of the player's
/// `own`, the unpacking. None: it is being called off, or over without a mod.
pub(crate) fn share(stage: &Stage, own: bool) -> Option<f32> {
    let part = |from: f32, to: f32, done: f64| from + (to - from) * done.clamp(0.0, 1.0) as f32;
    let bytes = |got: u64, total: u64| got as f64 / total.max(1) as f64;
    let (checking, unpacking, sorting) = if own { (0.04, 0.12, 0.60) } else { (0.90, 0.92, 0.95) };
    Some(match stage {
        Stage::Queued => 0.0,
        Stage::Connecting => 0.01,
        Stage::Downloading { got, total, .. } => part(0.01, checking, bytes(*got, *total)),
        Stage::Copying { got, total } => part(0.01, 0.99, bytes(*got, *total)),
        Stage::Checking => checking,
        Stage::Unpacking => unpacking,
        Stage::Sorting { looked, total } => part(sorting, 0.99, bytes(*looked as u64, *total as u64)),
        Stage::Waiting | Stage::Done { .. } => 1.0,
        Stage::Cancelling | Stage::Cancelled | Stage::Failed(_) | Stage::Asked => return None,
    })
}

/// How long something still takes, as a rail says it: in seconds, minutes or hours, whichever is
/// read at a glance.
pub(super) fn time_left(seconds: f32) -> String {
    match seconds.round() as u64 {
        seconds @ 0..90 => tf("{s} s left", &[("s", &seconds)]),
        seconds @ 90..7200 => tf("{n} min left", &[("n", &seconds.div_ceil(60))]),
        seconds => tf("{n} h left", &[("n", &seconds.div_ceil(3600))]),
    }
}

/// GET's label, or UPDATE's (`update`): how much it downloads, `kept` of it here already from a
/// download that broke off or was cancelled.
fn download_label(update: bool, bytes: u64, kept: Option<u64>) -> String {
    let size = megabytes(bytes.saturating_sub(kept.unwrap_or(0)));
    match (update, kept) {
        (false, None) => tf("GET · {size}", &[("size", &size)]),
        (true, None) => tf("UPDATE · {size}", &[("size", &size)]),
        (false, Some(_)) => tf("GET · {size} left", &[("size", &size)]),
        (true, Some(_)) => tf("UPDATE · {size} left", &[("size", &size)]),
    }
}

/// What is known of a catalogue mod's release, for manual and installed mods too: what is not says so, rather than
/// disappearing, and dates retain their month and day.
pub(super) fn release_facts(entry: &Entry) -> [Fact<'static>; 3] {
    let release = entry.release();
    let known = |text: &str| if text.is_empty() { t("Unknown").to_string() } else { text.to_string() };
    [Fact::new(n("VERSION"), known(release.version)), Fact::new(n("RELEASED"), known(release.date)), Fact::new(n("DOWNLOAD"), release.bytes.map_or_else(|| known(""), megabytes))]
}

/// What can be done with a catalogue mod, what most came for first: got or updated, turned on or off and played; its
/// creators' website, where only they hand it out, beside the file the player has from there; then its check.
/// `failed`: its last install did. `wait` is why the catalogue's downloads wait (offline, ModDB not answering), if they
/// do; `held`, why an installed mod is not updated here (its copy is the game's own); `running`, the game runs (PLAY
/// waits for it: pressed, it would start nothing. An update does not: it goes in once the game has closed); `kept`, how
/// much of its download is here from one that broke off.
#[allow(clippy::too_many_arguments)]
pub(super) fn offered(entry: &'static Entry, installed: Option<&str>, enabled: bool, failed: bool, wait: Option<&str>, running: bool, held: Option<&str>, kept: Option<u64>) -> Vec<Deed> {
    let manual = is_manual(entry);
    let mut deeds = Vec::new();
    // Releases the launcher cannot download lead with the creators' page, beside local import.
    if page_leads(entry, installed.is_some()) { deeds.push(Deed::new("site", t(page_label(entry)), entry.page(), Action::OpenUrl(entry.page()))); }
    let play = || Deed::new("play", t("PLAY"), t("Start the game with this mod (and no other conversion)"), Action::PlayMod(entry.id.into())).unless(running.then(|| t("The game is running.")));
    let from = |file: &catalogue::File| tf("Download {file} from {source} and install it", &[("file", &file.name), ("source", &entry.source_name())]);
    match (installed, entry.file) {
        // (Over an older copy, never the release over a newer one. One of unknown version, added from Total
        // Annihilation's folder, may be this release or a later one: it plays, and its menu offers the tested release
        // over it.)
        (Some(version), Some(file)) if known(version) && file.can_download() && crate::mod_library::update(entry, Some(version)).is_some() => {
            deeds.push(Deed::new("get", download_label(true, file.bytes, kept), from(&file), Action::GetMod(entry.id)).unless(wait.or(held)));
            // (An older copy is on or off all the same.)
            deeds.extend([switch_deed(entry.id, enabled), play()]);
        }
        (Some(_), _) => deeds.extend([switch_deed(entry.id, enabled), play()]),
        (None, Some(file)) if file.can_download() => deeds.push(Deed::new("get", download_label(false, file.bytes, kept), from(&file), Action::GetMod(entry.id)).unless(wait)),
        _ => {}
    }
    // A file of the player's own: beside the website it comes from, over a copy known to be older than the release only
    // that hands out, and where a download failed or cannot be had now; else in the menu. (Unpinned project releases stay
    // importable for future updates; tested releases retain their exact version and checksum checks in the installer.)
    let older = installed.is_some_and(known) && crate::mod_library::update(entry, installed).is_some();
    let way_in = failed || manual && older || installed.is_none() && (manual || wait.is_some());
    if way_in && entry.can_import() && entry.file.is_none_or(|file| installed != Some(file.version)) && (installed.is_none() || held.is_none()) {
        let tip = tf("Install {file} from your computer", &[("file", &entry.file.map_or(entry.name, |file| file.name))]);
        let deed = Deed::new("file", t("INSTALL FROM FILE…"), tip, Action::InstallModFromFile(entry.id));
        // (The way to get it now, where its download cannot be had: at once after that.)
        deeds.insert(deeds.len().min(1), deed);
    }
    deeds.push(info_deed(entry.id));
    deeds
}

/// Whether a catalogue mod is had from its page alone: only its creators hand it out, or it has no file at all.
fn page_leads(entry: &Entry, installed: bool) -> bool { !installed && (is_manual(entry) || !entry.can_import()) }

/// What a catalogue mod's page is.
fn page_label(entry: &Entry) -> &'static str { if entry.project.is_none() && entry.moddb().is_some() { n("MODDB ↗") } else { n("WEBSITE ↗") } }

/// Whether a copy's version is known (one added from Total Annihilation's folder has none).
pub(super) fn known(version: &str) -> bool { !matches!(version.trim(), "" | "unverified") }

/// Whether only its creators hand out a catalogue mod: the launcher cannot download it.
fn is_manual(entry: &Entry) -> bool { entry.fit == Fit::Unverified || entry.file.is_some_and(|file| !file.can_download()) }

/// A catalogue mod's pages (its creators', where no button leads there already; the host of the tested release) and
/// where its files are to be had by hand: a row of links. The page asked for.
pub(super) fn links_ui(ui: &mut Ui, entry: &'static Entry, installed: bool) -> Option<String> {
    let mut page = None;
    let manual = is_manual(entry);
    let link = |ui: &mut Ui, label: &str| {
        let response = ui.link(RichText::new(t(label)).font(strong(12.0)).color(CREAM));
        widgets::reveal_focus(ui, &response);
        response
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 6.0);
        if !page_leads(entry, installed) && link(ui, page_label(entry)).hover_tip(entry.page()).clicked() { page = Some(entry.page()); }
        // Keep the tested release's host credited without replacing the creator's page.
        if entry.project.is_some() && entry.moddb().is_some() && link(ui, "MODDB ↗").hover_tip(entry.source_page()).clicked() {
            page = Some(entry.source_page());
        }
        if !manual && (entry.file.is_some_and(|file| matches!(file.download, Download::Direct(_))) || !entry.links.is_empty()) {
            let links = link(ui, n("DOWNLOAD LINKS"));
            egui::Popup::menu(&links).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).align(egui::emath::RectAlign::BOTTOM_START).show(|ui| {
                if let Some(catalogue::File { download: Download::Direct(urls), .. }) = entry.file {
                    for (index, url) in urls.iter().enumerate() {
                        let label = if index == 0 { n("Main download") } else { n("Backup download") };
                        if ui.button(t(label)).hover_tip(*url).clicked() {
                            page = Some((*url).into());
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
                            page = Some(link.url.into());
                            ui.close();
                        }
                    }
                }
            });
        }
    });
    page
}

/// How much a download is, its unit and its decimal point as the language in use writes them.
pub(super) fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    tf("{size} MB", &[("size", &if mb < 10.0 { crate::supcom::one_decimal(mb) } else { format!("{mb:.0}") })])
}

/// What the mark of a mod without a picture is made of ([`paint_mark`]).
pub(super) struct Plate<'a> {
    /// Its name, for its initials.
    pub name: &'a str,
    /// What kind of mod it is: its badge's shape.
    pub kind: crate::mod_library::Kind,
    /// Its own icon, in the badge's place where it has one.
    pub icon: Option<&'a TextureHandle>,
}

/// A mod's picture filling `rect` (cropped to it, its middle as near as may be to that of the `clear` part of
/// it, where no words lie), or shown `whole` in it, in bars where it is shaped otherwise: nearer by a little as
/// the pointer comes (`near`, 0 to 1), leaning with it (`lean`, each axis -1 to 1), in the light `tint` gives it.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_picture(painter: &egui::Painter, rect: Rect, clear: Rect, texture: &TextureHandle, whole: bool, lean: egui::Vec2, near: f32, tint: Color32) {
    let size = texture.size_vec2();
    painter.rect_filled(rect, 0.0, INSET);
    if whole {
        // (Composed for its frame: every bit of it is shown, whatever the pointer does.)
        let scale = (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
        painter.image(texture.id(), Rect::from_center_size(rect.center(), size * scale), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), tint);
    } else {
        let zoom = 0.97 - 0.06 * near;
        let seen = super::deck::window(size, rect, zoom, egui::Vec2::ZERO);
        let (off, room) = ((rect.center().y - clear.center().y) / rect.height().max(1.0) * seen.height(), (1.0 - seen.height()) * 0.5);
        let pan = vec2(lean.x, if room > 0.001 { off / room } else { 0.0 } + lean.y * 0.5);
        painter.image(texture.id(), rect, super::deck::window(size, rect, zoom, pan), tint);
    }
}

/// The mark of a mod that has no picture, `side` large round `centre`: its icon in a steel bezel where it
/// has one, else its initials in a badge shaped by its kind, a light of the mod's colour (`hue`) behind it as
/// far as it is `lit`. Never its name: the words beside it give that, once.
pub(super) fn paint_mark(painter: &egui::Painter, centre: Pos2, side: f32, plate: &Plate<'_>, hue: [f32; 3], lit: f32) {
    let [r, g, b] = hue.map(|c| (c * 255.0) as u8);
    let hue = Color32::from_rgb(r, g, b);
    for (grow, share) in [(2.3, 0.030), (1.75, 0.045), (1.3, 0.07)] {
        painter.circle_filled(centre, side * grow * 0.5, hue.gamma_multiply(share * lit));
    }
    match plate.icon {
        Some(icon) => {
            let at = Rect::from_center_size(centre, vec2(side, side) * 0.9);
            painter.rect_filled(at.translate(vec2(2.0, 3.0)), CornerRadius::ZERO, Color32::from_black_alpha(130));
            painter.add(egui::Shape::Rect(egui::epaint::RectShape::filled(at, CornerRadius::ZERO, Color32::WHITE).with_texture(icon.id(), square_uv(icon))));
            painter.add(metal::bezel(painter.ctx(), at, (side * 0.045).clamp(2.0, 5.0), side >= 60.0));
        }
        None => {
            paint_badge(painter, centre, side, plate.kind, hue.lerp_to_gamma(Color32::from_gray(90), 0.35 * (1.0 - lit)), &initials(plate.name));
            // (A tube of its colour round the well, lit as far as the bay is.)
            let tube: Vec<Pos2> = badge_outline(plate.kind).0.iter().map(|p| centre + *p * side * 0.4).collect();
            let bright = hue.lerp_to_gamma(Color32::WHITE, 0.35);
            for (wide, share) in [(side * 0.16, 0.10), (side * 0.085, 0.20)] {
                painter.add(Shape::closed_line(tube.clone(), Stroke::new(wide, hue.gamma_multiply(share * lit))));
            }
            painter.add(Shape::closed_line(tube, Stroke::new((side * 0.026).max(1.2), Color32::from_gray(58).lerp_to_gamma(bright, lit))));
        }
    }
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
            painter.rect_filled(pin, CornerRadius::ZERO, if facing { lit } else { metal::STEEL_SHADE });
            painter.rect_stroke(pin, CornerRadius::ZERO, Stroke::new(1.0, metal::STEEL_EDGE), StrokeKind::Inside);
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
    // (Nor for a screen reader, which would name each of them twice.)
    ui.ctx().accesskit_node_builder(sizer.unique_id(), |node| node.set_hidden());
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

/// A small label on a dark plate, with a lit lamp in the colour of what it says.
pub(super) fn badge(ui: &Ui, painter: &egui::Painter, at: Pos2, text: &str, color: Color32, align: Align2) {
    let galley = widgets::galley(ui, RichText::new(text).font(strong(12.0)));
    let rect = align.anchor_size(at, galley.size() + vec2(28.0, 7.0));
    painter.rect(rect, CornerRadius::ZERO, Color32::from_black_alpha(205), Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
    let mut works = Works::new(ui.ctx(), 1.0);
    works.one_lamp(Rect::from_center_size(pos2(rect.min.x + 11.0, rect.center().y), vec2(5.0, 11.0)), if color == STEEL { 0.0 } else { 1.0 }, Lamp::of(color));
    painter.add(works.done());
    painter.galley_with_override_text_color(pos2(rect.min.x + 20.0, rect.center().y - galley.size().y / 2.0), galley, TEXT_BRIGHT);
}

/// The height [`progress`] takes: its label, then its rail.
pub(super) const PROGRESS_HEIGHT: f32 = 42.0;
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
    // (What has not begun waits: nobody works on it.)
    ta_ui::progress::paint(ui, rail, fraction, fraction != Some(0.0));
    let text = egui::WidgetText::from(RichText::new(label).font(strong(12.0)))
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
    let colors = [CREAM, LIVE_BRIGHT, GREEN, SKY, TEXT_BRIGHT];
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
    use crate::app::driven::Driven;

    fn collect_text(shape: &Shape, text: &mut String) {
        match shape {
            Shape::Text(item) => { text.push_str(&item.galley.job.text); text.push('\n'); }
            Shape::Vec(items) => for item in items { collect_text(item, text); },
            _ => {}
        }
    }

    /// What can be done with a catalogue mod, by its buttons' words, what most came for first (its details have them all:
    /// on the wall under its screen, and in its picture's menu); and the words of its links, which stand in a narrow
    /// column without running out of it.
    fn told(entry: &'static Entry, installed: Option<&str>, enabled: bool, wait: Option<&str>) -> (Vec<String>, String) {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
        let mut bounds = Rect::NOTHING;
        let mut output = ctx.run_ui(input, |ui| {
            links_ui(ui, entry, installed.is_some());
            bounds = ui.min_rect();
        });
        output.textures_delta.clear();
        assert!(bounds.max.x <= 301.0, "its links wrap within a narrow column: {bounds:?}");
        let mut links = String::new();
        for shape in &output.shapes { collect_text(&shape.shape, &mut links); }
        (offered(entry, installed, enabled, false, wait, false, None, None).into_iter().map(|deed| deed.label).collect(), links)
    }

    /// The one of what can be done that goes by `key`.
    fn deed(deeds: &[Deed], key: &str) -> Option<usize> { deeds.iter().position(|deed| deed.key == key) }

    /// A copy of the catalogue's `entry` among the player's mods, as far as its manifest says.
    fn have(launcher: &mut Driven, entry: &Entry, version: &str) {
        let folder = launcher.root.join("mods").join(entry.id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"{}\"\nname = \"{}\"\nversion = \"{version}\"\n", entry.id, entry.name)).unwrap();
        launcher.app.refresh_mods();
    }

    /// An install or an update that failed says why, the first of its details' words and whole in sight (under the
    /// fold nobody saw it); and there is its way in by hand, on a button right after the one that tries it again.
    #[test]
    fn failed_mod_updates_keep_their_error_and_manual_import_visible() {
        for entry in &catalogue::MODS[..1] {
            for installed in [None, Some("old version")] {
                let deeds = offered(entry, installed, false, true, None, false, None, None);
                assert_eq!(deed(&deeds, "file"), Some(1), "manual recovery remains available after a failed download, next to it");
                assert!(deeds[1].why_not.is_none() && matches!(&deeds[1].does, Does::Act(Action::InstallModFromFile(id)) if *id == entry.id));
            }
        }
        let entry = catalogue::get("totalmayhem").unwrap();
        for installed in [false, true] {
            let (mut launcher, _, _) = Driven::new(&format!("mod_failed_{installed}"), &["First"], vec2(1120.0, 720.0));
            if installed { have(&mut launcher, entry, "0.9"); }
            launcher.app.show_wanted_mod(entry.id);
            launcher.app.installer.stages.insert(entry.id.into(), Stage::Failed("Connection interrupted".into()));
            for size in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1600.0, 900.0)] {
                launcher.pixels = size;
                launcher.settle();
                assert!(launcher.says("Connection interrupted"), "{size:?}: failed upgrades must explain the failure");
                let whole = |name: &str| launcher.named(name).is_some_and(|control| control.seen.contains_rect(control.rect.shrink(0.5)));
                assert!(whole("INSTALL FROM FILE…"), "{size:?}: its way in by hand is on the page");
            }
            launcher.done();
        }
    }

    /// A rail tells the time left in what is read at a glance, and GET what is still to come of a
    /// download that broke off.
    #[test]
    fn time_and_size_left_are_told_at_a_glance() {
        for (seconds, words) in [(0.2, "0 s left"), (89.0, "89 s left"), (90.0, "2 min left"), (4380.0, "73 min left"), (7199.0, "120 min left"), (7200.0, "2 h left"), (50_000.0, "14 h left")] {
            assert_eq!(time_left(seconds), words);
        }
        const MB: u64 = 1024 * 1024;
        assert_eq!(download_label(false, 241 * MB, None), "GET · 241 MB");
        assert_eq!(download_label(false, 241 * MB, Some(229 * MB)), "GET · 12 MB left");
        assert_eq!(download_label(true, 241 * MB, Some(233 * MB)), "UPDATE · 8.0 MB left");
        let entry = catalogue::get("totalmayhem").unwrap();
        let bytes = entry.file.unwrap().bytes;
        for (installed, words) in [(None, "GET · 3.0 MB left"), (Some("0.9"), "UPDATE · 3.0 MB left")] {
            assert_eq!(offered(entry, installed, false, false, None, false, None, Some(bytes - 3 * MB))[0].label, words);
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
            let (deeds, links) = told(entry, None, false, None);
            assert!(deeds[0].starts_with("GET ·") && links.contains(label), "{label} beside what gets it: {deeds:?} {links}");
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), ..Default::default() };
            let mut output = ctx.run_ui(input(), |ui| { links_ui(ui, entry, false); });
            output.textures_delta.clear();
            let at = output.shapes.iter().find_map(|shape| text_center(&shape.shape, label)).expect("link is visible");
            let mut page = None;
            for pressed in [true, false] {
                let mut raw = input();
                raw.events = vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
                ctx.run_ui(raw, |ui| page = links_ui(ui, entry, false)).drop_without_applying_deltas();
            }
            assert_eq!(page.as_ref(), Some(&expected), "{label} opens its own page");
        }
    }

    /// PLAY on an installed mod's details waits while the game runs: pressed, it switched the
    /// conversion for a game that never started.
    #[test]
    fn play_on_a_card_waits_while_the_game_runs() {
        let entry = catalogue::get("totalmayhem").unwrap();
        for running in [true, false] {
            let deeds = offered(entry, Some(entry.release().version), true, false, None, running, None, None);
            let play = &deeds[deed(&deeds, "play").expect("PLAY is offered")];
            assert!(matches!(&play.does, Does::Act(Action::PlayMod(id)) if id == entry.id));
            assert_eq!(play.why_not.is_some(), running, "the game running: {running}");
        }
        let (mut launcher, _, _) = Driven::new("mod_play_waits", &["First"], vec2(1120.0, 720.0));
        have(&mut launcher, entry, entry.release().version);
        launcher.app.show_wanted_mod(entry.id);
        launcher.settle();
        assert!(launcher.named("PLAY").is_some_and(|play| !play.off), "PLAY is shown");
        launcher.app.show("running");
        launcher.settle();
        assert!(launcher.named("PLAY").is_some_and(|play| play.off), "it waits for the game");
        launcher.click("PLAY");
        assert!(launcher.app.config.mods.enabled.is_empty() && launcher.app.turn_on_prompt.is_none(), "pressed, it changes nothing");
        launcher.done();
    }

    #[test]
    fn manual_only_mod_card_keeps_website_and_import_without_download_controls() {
        let entry = catalogue::get("finalfrontier").unwrap();
        for installed in [None, Some("old version"), Some("7.4")] {
            for online in [false, true] {
                let (deeds, links) = told(entry, installed, false, (!online).then_some("The launcher is offline."));
                // (On a button till it is in, then among its links: never twice.)
                assert_eq!(deeds[0].starts_with("WEBSITE"), installed.is_none(), "{deeds:?}");
                assert_eq!(links.contains("WEBSITE"), installed.is_some(), "{links}");
                assert_eq!(deeds.iter().any(|label| label == "INSTALL FROM FILE…"), installed != Some("7.4"), "{installed:?}: {deeds:?}");
                assert_eq!(deeds.iter().any(|label| label == "PLAY"), installed.is_some());
                let all = deeds.join("\n") + "\n" + &links;
                for unwanted in ["GET ·", "UPDATE ·", "DOWNLOAD LINKS", "Main download", "Backup download", "Optional downloads"] {
                    assert!(!all.contains(unwanted), "manual-only cards must not offer {unwanted}");
                }
            }
        }
    }

    #[test]
    fn unverified_project_keeps_import_and_installed_controls_without_stale_updates() {
        let entry = Box::leak(Box::new(Entry { file: None, fit: Fit::Unverified, ..*catalogue::get("escalation").unwrap() }));
        for installed in [None, Some("Gold 9.4.0"), Some("Gold 10.2.0"), Some("unverified")] {
            for online in [false, true] {
                let (deeds, links) = told(entry, installed, true, (!online).then_some("The launcher is offline."));
                let all = deeds.join("\n") + "\n" + &links;
                assert!(all.contains("WEBSITE"));
                assert_eq!(deeds.iter().any(|label| label == "INSTALL FROM FILE…"), installed.is_none(), "the way in, till it is in (then in its menu)");
                assert_eq!(deeds.iter().any(|label| label == "PLAY"), installed.is_some());
                assert_eq!(deeds.iter().any(|label| label == "TURN OFF"), installed.is_some(), "installed imports retain the enabled control");
                for unwanted in ["GET ·", "UPDATE ·", "MODDB", "DOWNLOAD LINKS"] {
                    assert!(!all.contains(unwanted), "unverified project cards must not offer {unwanted}");
                }
            }
        }
        assert!(!crate::mod_library::plays_well(entry, false, &crate::validation::ValidationStatus::Unknown));
    }

    /// An older copy waiting for its update is on or off all the same: its details have its switch
    /// beside UPDATE, and a click on it turns the mod off (or on).
    #[test]
    fn an_outdated_copy_keeps_its_switch() {
        let entry = catalogue::get("totalmayhem").unwrap();
        for on in [true, false] {
            let deeds = offered(entry, Some("0.9"), on, false, None, false, None, None);
            assert!(deeds[0].label.starts_with("UPDATE ·"), "{}", deeds[0].label);
            let switch = &deeds[deed(&deeds, SWITCH).expect("its switch")];
            assert_eq!((switch.label.as_str(), switch.why_not.is_none()), (if on { "TURN OFF" } else { "TURN ON" }, true));
        }
        let (mut launcher, _, _) = Driven::new("mod_outdated", &["First"], vec2(1120.0, 720.0));
        have(&mut launcher, entry, "0.9");
        launcher.app.config.mods.enabled = vec![entry.id.into()];
        launcher.app.show_wanted_mod(entry.id);
        launcher.settle();
        assert!(launcher.spoken.iter().any(|control| control.name.starts_with("UPDATE ·")), "its update");
        launcher.click("TURN OFF");
        assert!(launcher.app.config.mods.enabled.is_empty(), "turned off by its switch");
        launcher.settle();
        launcher.click("TURN ON");
        assert_eq!(launcher.app.config.mods.enabled, [entry.id], "and on");
        launcher.done();
    }

    /// The details offer UPDATE only for an older copy than the catalogue's release: never to put
    /// the release over a newer copy, nor over the same written with a "v"; nor before PLAY over one
    /// of unknown version, which may be either.
    #[test]
    fn update_is_offered_only_over_an_older_copy() {
        let entry = catalogue::get("totalmayhem").unwrap();
        let file = entry.file.unwrap();
        for (installed, update) in [("0.9", true), (&*format!("v{}", file.version), false), ("99.0.0", false), ("unverified", false)] {
            let (deeds, _) = told(entry, Some(installed), true, None);
            assert_eq!(deeds.iter().any(|label| label.starts_with("UPDATE ·")), update, "{installed} against {}: {deeds:?}", file.version);
        }
    }

    #[test]
    fn install_stages_read_the_same_everywhere() {
        let (fraction, label) = stage_progress(&Stage::Copying { got: 1 << 20, total: 4 << 20 }, true);
        assert_eq!(label, "Copying 1.0 MB / 4.0 MB");
        assert!(fraction.is_some_and(|share| (share - 0.255).abs() < 1e-3), "{fraction:?}");
        assert_eq!(stage_progress(&Stage::Queued, false), (Some(0.0), "WAITING ITS TURN".to_string()), "nothing of it has come");
        assert!(stage_progress(&Stage::Failed("x".into()), false).1.is_empty());
    }

    /// An install's share of all it has to do goes on from step to step, from nothing to all of it, and never
    /// back: downloaded from the catalogue, or from a file of the player's own.
    #[test]
    fn an_installs_share_never_goes_back() {
        let since = std::time::Instant::now();
        let steps = |own: bool| {
            let mut steps = vec![Stage::Queued];
            if !own {
                steps.push(Stage::Connecting);
                steps.extend((0..=4).map(|k| Stage::Downloading { got: k * 25, total: 100, since }));
            }
            steps.extend([Stage::Checking, Stage::Unpacking]);
            steps.extend((0..=4).map(|k| Stage::Sorting { looked: k * 25, total: 100 }));
            steps.extend([Stage::Waiting, Stage::Done { units: 1, maps: 0, id: "x".into() }]);
            steps
        };
        for own in [false, true] {
            let shares: Vec<f32> = steps(own).iter().map(|stage| share(stage, own).expect("known at every step")).collect();
            assert!(shares.windows(2).all(|two| two[1] >= two[0]), "{shares:?}");
            assert_eq!((shares[0], *shares.last().unwrap()), (0.0, 1.0));
        }
        // (An empty size told by a site divides nothing by nothing.)
        assert!(share(&Stage::Downloading { got: 0, total: 0, since }, false).is_some_and(|share| share.is_finite()));
        assert_eq!(share(&Stage::Cancelling, false), None);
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
            let mut output = ctx.run_ui(input, |ui| { crate::library::facts(ui, &release_facts(catalogue::get(id).unwrap())); bounds = ui.min_rect(); });
            output.textures_delta.clear();
            let mut text = String::new();
            for shape in output.shapes { collect_text(&shape.shape, &mut text); }
            // (Each caption, and its value after it.)
            for wanted in [format!("VERSION\n{version}\n"), format!("RELEASED\n{date}\n"), format!("DOWNLOAD\n{size}\n")] {
                assert!(text.contains(&wanted), "{id}: missing {wanted}: {text}");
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

    /// A release with download links of its own offers them all, in a menu opening under its link.
    #[test]
    fn download_links_open_under_their_link() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let base = catalogue::get("totalmayhem").unwrap();
        let file = catalogue::File { download: Download::Direct(&["https://example.invalid/main.zip", "https://example.invalid/backup.zip"]), ..base.file.unwrap() };
        let entry: &'static Entry = Box::leak(Box::new(Entry { file: Some(file), ..*base }));
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 700.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { links_ui(ui, entry, false); });
            output.textures_delta.clear();
            spoken(&mut output)
        };
        let shown = frame(Vec::new());
        let links = shown.iter().find(|(name, _)| name == "DOWNLOAD LINKS").map(|(_, rect)| *rect).expect("DOWNLOAD LINKS shown");
        let at = links.center();
        frame(vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
        }
        let shown = frame(Vec::new());
        let main = shown.iter().find(|(name, _)| name == "Main download").map(|(_, rect)| *rect).unwrap_or_else(|| panic!("its menu open: {shown:?}"));
        assert!(main.top() >= links.bottom() - 0.5, "under it: {main:?} {links:?}");
        assert!(shown.iter().any(|(name, _)| name == "Backup download"), "every link offered");
    }

    /// A mark's initials: one letter a word that counts, up to three (a first TA does not); one
    /// word, the whole of an abbreviation, else its first three letters. Every catalogue mod's
    /// apart from the others'.
    #[test]
    fn a_marks_initials_read_as_the_names_do() {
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

    /// A mod without a picture shows its initials in its mark, never its name (the words beside it give
    /// that), every kind's.
    #[test]
    fn a_mark_shows_initials_never_the_name() {
        use crate::mod_library::Kind;
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for side in [18.0, 58.0, 132.0] {
            for kind in [Kind::Overhaul, Kind::NewRace, Kind::Conversion, Kind::MapPack, Kind::Archive, Kind::Mod, Kind::ComputerPlayer] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| paint_mark(ui.painter(), pos2(200.0, 150.0), side, &Plate { name: "Naval Additions", kind, icon: None }, [1.0, 0.6, 0.2], 1.0));
                output.textures_delta.clear();
                let mut text = String::new();
                for shape in &output.shapes { collect_text(&shape.shape, &mut text); }
                assert!(text.lines().any(|line| line == "NA"), "{kind:?}: its initials: {text}");
                assert!(!text.to_uppercase().contains("NAVAL"), "{kind:?}: never its name: {text}");
            }
        }
    }
}
