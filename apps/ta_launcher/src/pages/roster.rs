//! The commanders of this device, the Profile page's COMMANDERS: a strip each with the land they have won on
//! most coming up out of the dark behind their picture, in their side's light, and their insignia, which turns
//! to the pointer. To switch to one, or to delete them; the active one, in brass, is edited. And the profiles
//! that cannot be read, with what can be done with them.

use egui::{Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_config::profiles::{Allegiance, Career, Profile, Unreadable};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal;
use ta_ui::tooltip::TooltipExt as _;

use super::posters::Framed;
use super::{deck, plate};
use crate::foundry::{Foundry, Piece};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How tall a strip is, and the room between two.
pub(crate) const ROW: f32 = 68.0;
pub(crate) const APART: f32 = 8.0;
/// How much of a strip its picture has, and at most how wide it is.
const PICTURE: f32 = 0.30;
const WIDEST: f32 = 380.0;

/// What a commander's row asks for.
pub(crate) enum RowAction { Switch, Edit, Delete }

/// What a row of a profile that cannot be read asks for.
#[derive(Clone, Copy)]
pub(crate) enum UnreadableAction { Open, Remove }

/// A commander's rank as their row shows it: their career's, or that it is not read yet, or that
/// it cannot be.
#[derive(Clone, Copy)]
pub(crate) enum Rank<'a> { Of(&'a Career), Unknown, Unreadable }

/// The battlefield a commander's strip is of: the one they have won on most.
pub(crate) fn homeland(career: &Career) -> Option<&str> {
    career.map_wins.iter().filter(|(map, wins)| !map.is_empty() && **wins > 0).max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0))).map(|(map, _)| map.as_str())
}

/// What is known of a commander for their row, and what they may be asked.
pub(crate) struct Row<'a> {
    pub entry: &'a Profile,
    pub rank: Rank<'a>,
    pub picture: Option<&'a std::path::Path>,
    /// Their land's picture, and how far it has come up out of the dark.
    pub land: Option<(&'a TextureHandle, f32)>,
    pub active: bool,
    /// Why nobody can be switched to, edited or deleted now; why this one cannot be deleted.
    pub blocked: Option<&'static str>,
    pub only: Option<&'static str>,
    /// Whether its first button has only just come up there.
    pub fresh: bool,
}

// ---- Nobody commands yet ------------------------------------------------------------------------

/// The way to a first commander, over the `world` from orbit: whether it was taken. With what went wrong as
/// their profile was read, and why none can be made now.
pub(crate) fn invitation(ui: &mut Ui, world: Option<(TextureHandle, f32)>, problem: Option<&str>, blocked: Option<&'static str>) -> bool {
    const PIPE: f32 = 4.0;
    let width = ui.available_width();
    let pad = metal::pipe_inset(PIPE) + space::XL;
    let room = (width * 0.55).clamp(260.0, 480.0).min(width - 2.0 * pad);
    let title = widgets::wrapped_galley(ui, RichText::new(t("Create your commander profile")).font(display(if width >= 760.0 { 32.0 } else { 26.0 })), room);
    let words = widgets::wrapped_galley(ui, RichText::new(t("Your profile keeps your settings, saves and career separate from other players on this device.")).font(body(14.0)), room);
    let problem = problem.map(|problem| widgets::wrapped_galley(ui, RichText::new(problem).font(body(12.5)), room));
    const BUTTON: f32 = 42.0;
    let tall = title.size().y + 6.0 + words.size().y + problem.as_ref().map_or(0.0, |line| line.size().y + 6.0) + space::L + BUTTON;
    let (rect, _) = ui.allocate_exact_size(vec2(width, (tall + 2.0 * pad).max(224.0)), Sense::hover());
    let painter = ui.painter().clone();
    let picture = rect.shrink(PIPE + 2.0);
    painter.rect_filled(picture, 0.0, INSET);
    if let Some((world, come)) = world {
        painter.image(world.id(), picture, deck::window(world.size_vec2(), picture, 0.96, Vec2::ZERO), Color32::from_gray((240.0 * come) as u8));
        painter.add(deck::shaded(picture, rect.min.x + pad + room * 0.92, 200));
        painter.add(deck::eaves(picture));
    }
    painter.add(metal::pipe_frame(rect, PIPE));
    let mut at = pos2(rect.min.x + pad, rect.center().y - tall / 2.0);
    metal::outlined(&painter, at, title.clone(), TEXT_BRIGHT);
    at.y += title.size().y + 6.0;
    metal::outlined(&painter, at, words.clone(), TEXT);
    at.y += words.size().y;
    if let Some(problem) = problem {
        at.y += 6.0;
        metal::outlined(&painter, at, problem.clone(), AMBER);
        at.y += problem.size().y;
    }
    let mut button = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at + vec2(0.0, space::L), vec2(room, BUTTON))).layout(Layout::left_to_right(Align::Center)));
    let create = button.add_enabled(blocked.is_none(), ActionButton::primary("CREATE PROFILE").height(BUTTON));
    match blocked { Some(why) => create.disabled_tip(why), None => create }.clicked()
}

/// What a commander's record will hold: the ranks to rise through, the achievements to earn, a place of one's
/// own on the device.
pub(crate) fn promises(ui: &mut Ui) {
    let (ranks, achievements) = (ta_config::profiles::RANKS.len(), ta_config::achievements::ALL.len());
    let promises: [(&str, String); 3] = [
        (n("RISE THROUGH THE RANKS"), tf("Every battle earns experience: {n} ranks from Recruit to Commander, each with its insignia.", &[("n", &ranks)])),
        (n("EARN ACHIEVEMENTS"), tf("{n} feats of the campaigns, skirmishes, multiplayer and battle, in bronze, silver, gold and platinum.", &[("n", &achievements)])),
        (n("A PLACE OF YOUR OWN"), t("Each commander keeps their own settings, saved games, replays and photos, and their own match history.").to_string()),
    ];
    const PAD: f32 = 18.0;
    const APART: f32 = 4.0;
    let gap = widgets::COLUMN_GAP;
    let columns = if ui.available_width() >= 760.0 { 3 } else { 1 };
    let wide = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).floor();
    // (Side by side as tall as the tallest; one under another its pieces beside the words.)
    let beside = columns == 1 && wide >= 480.0;
    // (Five of them in the plate's width, each as large as goes.)
    let piece = ((if beside { wide * 0.5 } else { wide } - 2.0 * PAD - 4.0 * APART) / 5.0).floor().min(56.0);
    let pieces = 5.0 * piece + 4.0 * APART;
    let room = wide - 2.0 * PAD - if beside { pieces + PAD } else { 0.0 };
    let told: Vec<_> = promises.iter().map(|(title, words)| (
        widgets::wrapped_galley(ui, RichText::new(t(title)).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.0)).color(AMBER), room),
        widgets::wrapped_galley(ui, RichText::new(words).font(body(13.0)).color(TEXT), room))).collect();
    let high: Vec<f32> = told.iter().map(|(title, words)| title.size().y + 4.0 + words.size().y).collect();
    let most = high.iter().copied().fold(0.0, f32::max);
    let tall = if beside { most.max(piece) + 2.0 * PAD } else { piece + 12.0 + most + 2.0 * PAD };
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), if columns == 3 { tall } else { 3.0 * tall + 2.0 * gap }), Sense::hover());
    let painter = ui.painter().clone();
    for (k, (title, text)) in told.into_iter().enumerate() {
        let step = k as f32 * (gap + if columns == 3 { wide } else { tall });
        let rect = Rect::from_min_size(area.min + if columns == 3 { vec2(step, 0.0) } else { vec2(0.0, step) }, vec2(wide, tall));
        ui.interact(rect, ui.id().with(("promise", k)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}: {}", title.text(), text.text())));
        painter.add(metal::riveted_plate(ui.ctx(), rect, PANEL, 0.0));
        // Its pieces: insignia from the first rank up, medals of each metal, the two sides' frames.
        let middle = if beside { rect.center().y } else { rect.min.y + PAD + piece / 2.0 };
        let place = |k: usize| Rect::from_center_size(pos2(rect.min.x + PAD + piece / 2.0 + k as f32 * (piece + APART), middle), Vec2::splat(piece));
        match k {
            0 => for (k, grade) in [0, ranks / 4, ranks / 2, ranks * 3 / 4, ranks - 1].into_iter().enumerate() {
                Piece::Insignia(grade).picture(ui.ctx(), &painter, place(k), 1.0, Color32::WHITE);
            },
            1 => for k in 0..5 {
                Piece::Medal(k * (achievements - 1) / 4).picture(ui.ctx(), &painter, place(k), 1.0, Color32::WHITE);
            },
            _ => for (k, side) in [Allegiance::Arm, Allegiance::Core].into_iter().enumerate() {
                let mut child = ui.new_child(UiBuilder::new().max_rect(place(k)));
                ta_ui::profiles::avatar_picture(&mut child, None, Some(side), piece);
            },
        }
        let at = if beside { pos2(rect.min.x + 2.0 * PAD + pieces, rect.center().y - high[k] / 2.0) } else { pos2(rect.min.x + PAD, middle + piece / 2.0 + 12.0) };
        let below = at + vec2(0.0, title.size().y + 4.0);
        painter.galley(at, title, AMBER);
        painter.galley(below, text, TEXT);
    }
}

// ---- The rows -----------------------------------------------------------------------------------

/// The room at the right of a row (`rect`) for its two buttons, side by side: made in the order they
/// stand in, which is the order the keys take them in.
fn row_buttons(ui: &mut Ui, rect: Rect, buttons: [&ActionButton; 2]) -> Ui {
    let gap = 8.0;
    let width = buttons.iter().map(|button| button.width_in(ui)).sum::<f32>() + gap;
    let at = Rect::from_x_y_ranges(rect.max.x - 12.0 - width..=rect.max.x - 12.0, rect.y_range());
    let mut right = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center)));
    right.spacing_mut().item_spacing.x = gap;
    right
}

/// One commander of this device: their picture, name, motto and rank; their insignia, and
/// switching to them (or, the active one, editing: neither while that button is `fresh` there), and
/// deleting them.
pub(crate) fn commander_row(ui: &mut Ui, foundry: &mut Foundry, row: &Row) -> Option<RowAction> {
    let &Row { entry, rank: career, active, blocked, only, .. } = row;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    // (The keys bring all of it into sight, not a button alone.)
    ta_ui::scroll::keep_together(ui, rect);
    let (rank, rank_color) = match career {
        Rank::Of(career) => (ta_ui::profiles::rank_text(career), AMBER),
        Rank::Unknown => (String::new(), AMBER),
        Rank::Unreadable => (t("Service record unreadable").to_string(), RED),
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, if rank.is_empty() { entry.name.clone() } else { format!("{}, {rank}", entry.name) }));
    let framed = Framed::stand(ui, rect, &response, false);
    let inside = framed.inside;
    let wide = (inside.width() * PICTURE).min(WIDEST).floor();
    if ui.is_rect_visible(rect) {
        ui.painter().add(metal::plate(ui.ctx(), inside, PANEL.lerp_to_gamma(PANEL_HI, framed.hot * 0.7)));
        if let Some((picture, come)) = row.land {
            framed.show_in(ui, &response, picture, Rect::from_min_size(inside.min, vec2(wide, inside.height())), 0.30, framed.light(come, 0.80));
        }
        let side = if entry.allegiance == Allegiance::Arm { Color32::from_rgb(36, 104, 182) } else { Color32::from_rgb(170, 42, 50) };
        ui.painter().add(metal::hgrad(Rect::from_min_size(inside.min, vec2(wide * 0.86, inside.height())), side.gamma_multiply(0.62), Color32::TRANSPARENT));
        framed.frame(ui, &response, active);
    }
    // The buttons at the right, out of sight as well: the keys go from row to row by them, and bring
    // the one they reach into sight. (SWITCH TO is brass on the row the pointer is on.)
    let mut action = None;
    let main = if active { ActionButton::secondary("EDIT") } else if framed.on { ActionButton::primary("SWITCH TO") } else { ActionButton::secondary("SWITCH TO") };
    let main = main.height(30.0).about(&entry.name).answers(row.fresh);
    let delete = ActionButton::secondary("DELETE").height(30.0).about(&entry.name);
    let mut right = row_buttons(ui, rect, [&main, &delete]);
    let main = right.add_enabled(blocked.is_none(), main);
    let main = match (blocked, active) {
        (Some(why), _) => main.disabled_tip(why),
        (None, true) => main.hover_tip(t("Change your name, motto, allegiance or picture")),
        (None, false) => main.hover_tip(t("Play as this commander, with their settings, saves and career")),
    };
    if main.clicked() { action = Some(if active { RowAction::Edit } else { RowAction::Switch }); }
    let delete = right.add_enabled(blocked.is_none() && only.is_none(), delete);
    let delete = match (blocked, only) {
        (Some(why), _) | (None, Some(why)) => delete.disabled_tip(why),
        (None, None) => delete.hover_tip(t("Move this profile to the Recycle Bin")),
    };
    if delete.clicked() { action = Some(RowAction::Delete); }
    if !ui.is_rect_visible(rect) { return action; }
    // The insignia beside them; what is left is the commander's.
    let mut text_right = right.max_rect().min.x - 16.0;
    if let Rank::Of(career) = career {
        let insignia = Rect::from_center_size(pos2(text_right - 26.0, inside.center().y), Vec2::splat(52.0));
        plate::medal(ui, foundry, insignia, Piece::Insignia(career.rank().grade), 1.0, 0.94, &response);
        text_right = insignia.min.x - 12.0;
    }
    let avatar = Rect::from_min_size(pos2(inside.min.x + 7.0, inside.center().y - 24.0), Vec2::splat(48.0));
    let texture = row.picture.and_then(|path| ta_ui::portrait::texture_at(ui.ctx(), path));
    let mut portrait = ui.new_child(UiBuilder::new().max_rect(avatar));
    ta_ui::profiles::avatar_picture(&mut portrait, texture.as_ref(), Some(entry.allegiance), 48.0);
    // The name (and, the active one, its tag), the motto, the rank: a line each, centred.
    let left = if row.land.is_some() { (inside.min.x + wide * 0.86).max(avatar.max.x + 14.0).round() } else { avatar.max.x + 14.0 };
    let width = (text_right - left).max(40.0);
    let line = |text: String, font: egui::FontId, color: Color32, italics: bool| {
        let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat { font_id: font, color, italics, ..Default::default() });
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('\u{2026}');
        ui.painter().layout_job(job)
    };
    let name = line(entry.name.clone(), strong(16.0), TEXT_BRIGHT, false);
    let motto = (!entry.motto.is_empty()).then(|| line(format!("\u{201c}{}\u{201d}", entry.motto), body(12.5), CREAM, true));
    // (The rank and the XP once the career is read; that it cannot be, when it cannot. As much of it as fits.)
    let facts = {
        let allegiance = tf("{faction} allegiance", &[("faction", &entry.allegiance.label())]);
        let xp = match career { Rank::Of(career) => Some(tf("{xp} career XP", &[("xp", &grouped(career.total_xp()))])), _ => None };
        let said = |rest: &[&str]| {
            let mut job = egui::text::LayoutJob::default();
            job.append(&rank, 0.0, egui::TextFormat { font_id: strong(12.5), color: rank_color, ..Default::default() });
            for (k, words) in rest.iter().enumerate() {
                let words = if k == 0 && rank.is_empty() { words.to_string() } else { format!(" \u{b7} {words}") };
                job.append(&words, 0.0, egui::TextFormat { font_id: body(12.0), color: STEEL, ..Default::default() });
            }
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job
        };
        let tellings: Vec<Vec<&str>> = match &xp {
            Some(xp) => vec![vec![&allegiance, xp], vec![xp], vec![]],
            None if rank.is_empty() => vec![vec![&allegiance]],
            None => vec![vec![&allegiance], vec![]],
        };
        tellings.iter().map(|rest| ui.painter().layout_job(said(rest))).find(|line| line.size().x <= width).unwrap_or_else(|| {
            let mut job = said(&[]);
            job.wrap.max_width = width;
            job.wrap.overflow_character = Some('\u{2026}');
            ui.painter().layout_job(job)
        })
    };
    let gap = 2.0;
    let total = name.size().y + motto.as_ref().map_or(0.0, |m| m.size().y + gap) + gap + facts.size().y;
    let mut y = inside.center().y - total / 2.0;
    let (name_width, name_height) = (name.size().x, name.size().y);
    metal::outlined(ui.painter(), pos2(left, y), name.clone(), TEXT_BRIGHT);
    if active {
        // (The tag beside the name, where it fits.)
        let tag = widgets::galley(ui, RichText::new(t("ACTIVE PROFILE")).font(strong(10.5)));
        let tag_rect = Rect::from_min_size(pos2(left + name_width + 10.0, y + (name_height - 18.0) / 2.0), vec2(tag.size().x + 14.0, 18.0));
        if tag_rect.max.x <= text_right {
            let mut slot = ui.new_child(UiBuilder::new().max_rect(tag_rect.expand2(vec2(4.0, 2.0))).layout(Layout::left_to_right(Align::Center)));
            widgets::tag(&mut slot, n("ACTIVE PROFILE"), AMBER);
        }
    }
    y += name_height + gap;
    if let Some(motto) = motto {
        let h = motto.size().y;
        ui.painter().galley(pos2(left, y), motto, CREAM);
        y += h + gap;
    }
    ui.painter().galley(pos2(left, y), facts, AMBER);
    action
}

/// This device's profiles that cannot be read: what they are, a row each with its folder, and
/// what can be done with them. Returns the one asked about, its folder, and what was asked.
pub(crate) fn unreadable_profiles(ui: &mut Ui, list: &[Unreadable], blocked: Option<&'static str>) -> Option<(String, std::path::PathBuf, UnreadableAction)> {
    ui.label(widgets::caption("PROFILES THAT CANNOT BE READ"));
    ui.add(egui::Label::new(RichText::new(t("Their files are damaged, or from a newer version of TA Reborn. They are left as they are: repair them in their folders, or move them to the Recycle Bin."))
        .color(STEEL).size(12.0)).wrap());
    let mut picked = None;
    ui.spacing_mut().item_spacing.y = 6.0;
    for entry in list {
        let row = UiBuilder::new().id(ui.id().with(("unreadable_profile", &entry.id)));
        if let Some(action) = ui.scope_builder(row, |ui| unreadable_row(ui, entry, blocked)).inner {
            picked = Some((entry.id.clone(), entry.folder.clone(), action));
        }
    }
    picked
}

/// A profile that cannot be read: the emblem, what it is, its folder and why (on hover); opening
/// the folder, and moving it to the Recycle Bin.
fn unreadable_row(ui: &mut Ui, entry: &Unreadable, blocked: Option<&'static str>) -> Option<UnreadableAction> {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::hover());
    ta_ui::scroll::keep_together(ui, rect);
    let folder = entry.folder.display().to_string();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}, {folder}", t("A profile that cannot be read"))));
    ui.painter().rect_filled(rect, 4.0, BG_DEEP);
    ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, RED.gamma_multiply(0.5)), StrokeKind::Inside);
    // (Its buttons out of sight too, for the keys: as a commander's.)
    let mut action = None;
    let name = entry.folder.file_name().unwrap_or_default().to_string_lossy();
    let open = ActionButton::secondary("OPEN FOLDER").height(30.0).about(&name);
    let remove = ActionButton::secondary("MOVE TO RECYCLE BIN").height(30.0).about(&name);
    let mut right = row_buttons(ui, rect, [&open, &remove]);
    let open = right.add(open).hover_tip(t("Its folder: repair its files there, or take what is in it"));
    if open.clicked() {
        action = Some(UnreadableAction::Open);
    }
    let remove = right.add_enabled(blocked.is_none(), remove);
    let remove = match blocked { Some(why) => remove.disabled_tip(why), None => remove.hover_tip(t("Move this profile to the Recycle Bin")) };
    if remove.clicked() { action = Some(UnreadableAction::Remove); }
    if !ui.is_rect_visible(rect) { return action; }
    let text_right = right.max_rect().min.x - 12.0;
    let avatar = Rect::from_min_size(pos2(rect.min.x + 10.0, rect.center().y - 25.0), vec2(50.0, 50.0));
    let mut picture = ui.new_child(UiBuilder::new().max_rect(avatar));
    ta_ui::profiles::avatar_picture(&mut picture, None, None, 50.0);
    let left = avatar.max.x + 12.0;
    let width = (text_right - left).max(40.0);
    let line = |text: String, font: egui::FontId, color: egui::Color32| {
        let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat { font_id: font, color, ..Default::default() });
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('\u{2026}');
        ui.painter().layout_job(job)
    };
    let title = line(t("A profile that cannot be read").to_string(), strong(15.0), TEXT_BRIGHT);
    // (Its folder whole where it fits, else its end: where it is, the folder's own name.)
    let mut path = line(folder.clone(), mono(11.5), STEEL);
    if path.size().x >= width - 1.0 {
        let end: Vec<_> = entry.folder.components().rev().take(2).collect();
        let end: std::path::PathBuf = end.into_iter().rev().collect();
        path = line(format!("\u{2026}{}{}", std::path::MAIN_SEPARATOR, end.display()), mono(11.5), STEEL);
    }
    let reason = line(ta_ui::profiles::first_line(&entry.error), body(12.0), STEEL_DIM);
    let gap = 3.0;
    let mut y = rect.center().y - (title.size().y + path.size().y + reason.size().y + 2.0 * gap) / 2.0;
    for (galley, color) in [(title, TEXT_BRIGHT), (path, STEEL), (reason, STEEL_DIM)] {
        let h = galley.size().y;
        ui.painter().galley(pos2(left, y), galley, color);
        y += h + gap;
    }
    // (Where it is and the whole of why, on hover of the row.)
    let _ = ui.interact(Rect::from_min_max(rect.min, pos2(text_right, rect.max.y)), ui.id().with(("unreadable_profile", &entry.id)), Sense::hover())
        .hover_tip(format!("{folder}\n{}", entry.error));
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A commander's strip is of the land they have won on most; of two alike always the same one.
    #[test]
    fn a_strip_is_of_the_land_won_on_most() {
        let mut career = Career::default();
        assert_eq!(homeland(&career), None);
        career.map_wins = [("Mossvale".to_string(), 2), ("".to_string(), 9), ("Cinder Basin".to_string(), 4), ("Coast To Coast".to_string(), 4), ("Seven Islands".to_string(), 0)].into();
        assert_eq!(homeland(&career), Some("Cinder Basin"));
    }
}
