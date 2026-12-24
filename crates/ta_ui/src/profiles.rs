//! Local commander identity editor, shared by first-launch setup and the launcher.
use crate::tooltip::TooltipExt as _;
use egui::{Color32, Rect, Response, RichText, Sense, TextureHandle, Ui, pos2, vec2};
use ta_config::profiles::{Allegiance, Career, Problem, Profile, Rank};
use crate::i18n::{grouped, n, t, tf};
use crate::metal;
use crate::steel::{Lamp, Works};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

mod achievements;
mod career;
mod hero;
mod overview;
mod pictures;
mod record;
mod toast;
pub use achievements::{AchievementsView, Sort as AchievementSort, Status as AchievementStatus, moment_text as achievement_moment, progress_text as achievement_progress, shown_text as achievement_words};
pub use career::{CampaignSummary, CareerAction, CareerData, CareerTab, CareerView, CareerWindow, Finished, campaign_side, duration, match_of, mode_label, replay_of, utc_date};
pub use hero::{HeroSize, hero};
pub use overview::{Table, tables_note, xp_shares};
pub use pictures::{Picture, known as picture_known, texture as picture};
pub use record::{BattleRecord, battle_record, battle_record_line};
pub use toast::CareerNotices;

pub struct ProfileDraft {
    pub name: String,
    /// The line under the name (trimmed; empty for none).
    pub motto: String,
    pub allegiance: Allegiance,
    /// A normalized PNG when the picture was changed; None keeps an existing picture.
    pub avatar_png: Option<Vec<u8>>,
    pub clear_avatar: bool,
}

pub struct ProfileEditor {
    pub name: String,
    pub motto: String,
    pub allegiance: Option<Allegiance>,
    pub error: Option<String>,
    /// The names of the device's other commanders: the name cannot be one of them (said under
    /// the button, before saving).
    pub taken: Vec<String>,
    editing: bool,
    avatar_png: Option<Vec<u8>>,
    avatar: Option<TextureHandle>,
    clear_avatar: bool,
    focus_name: bool,
    initial: (String, String, Option<Allegiance>),
}

impl ProfileEditor {
    pub fn new(existing: Option<&Profile>) -> Self {
        let name = existing.map_or(String::new(), |p| p.name.clone());
        let motto = existing.map_or(String::new(), |p| p.motto.clone());
        let allegiance = existing.map(|p| p.allegiance);
        Self {
            initial: (name.clone(), motto.clone(), allegiance), name, motto, allegiance,
            error: None, taken: Vec::new(), editing: existing.is_some(), avatar_png: None, avatar: None,
            clear_avatar: false, focus_name: true,
        }
    }

    /// Whether closing this editor would discard a draft, including a changed picture.
    pub fn changed(&self) -> bool {
        self.name != self.initial.0 || self.motto != self.initial.1 || self.allegiance != self.initial.2
            || self.avatar_png.is_some() || self.clear_avatar
    }

    pub fn show(&mut self, ui: &mut Ui) -> Option<ProfileDraft> {
        ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
        if let Some(error) = &self.error {
            ui.add(egui::Label::new(RichText::new(error).color(RED)).wrap());
        }
        // Panel supplies a bounded body. Only the form scrolls on short windows; the primary
        // action keeps its own space below it, with what is still needed said under it (wrapped
        // as it will be), and remains reachable: the separator and its gaps, the button, the line.
        let spacing = ui.spacing().item_spacing.y;
        let hint = self.missing().map_or(0.0, |text| spacing + widgets::wrapped_galley(ui, hint_text(&text), ui.available_width()).size().y);
        let below = 2.0 * spacing + 1.0 + 40.0 + hint + 2.0;
        let form_height = (ui.available_height() - below).max(64.0);
        let area = egui::ScrollArea::vertical().id_salt("profile_identity_form")
            .max_height(form_height).min_scrolled_height(64.0).auto_shrink([false, true]);
        let mut entered = false;
        crate::scroll::show(ui, area, crate::scroll::Behind::Plate, |ui| {
            ui.add(egui::Label::new(RichText::new(t("Your profile keeps your settings, saves and career separate from other players on this device."))
                .color(STEEL).size(13.0)).wrap());
            ui.add_space(8.0);
            let texture = self.avatar.clone().or_else(|| {
                (self.editing && !self.clear_avatar).then(|| crate::portrait::texture(ui.ctx())).flatten()
            });
            let mut name = None;
            if ui.available_width() >= 340.0 {
                ui.horizontal_top(|ui| {
                    avatar_picture(ui, texture.as_ref(), self.allegiance, 96.0)
                        .hover_tip(t("Your picture"));
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        name = Some(self.name_field(ui));
                        self.picture_actions(ui, texture.is_some());
                    });
                });
            } else {
                name = Some(self.name_field(ui));
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - 72.0) / 2.0).max(0.0));
                    avatar_picture(ui, texture.as_ref(), self.allegiance, 72.0)
                        .hover_tip(t("Your picture"));
                });
                self.picture_actions(ui, texture.is_some());
            }
            ui.add(egui::Label::new(RichText::new(t("Picture is optional. Your emblem is used by default."))
                .color(STEEL).size(12.0)).wrap());
            ui.add_space(8.0);
            ui.label(widgets::caption("MOTTO"));
            let motto = widgets::field(ui, egui::TextEdit::singleline(&mut self.motto)
                .char_limit(ta_config::profiles::MAX_MOTTO_CHARS).hint_text(t("A line of your own under your name (optional)"))
                .desired_width(ui.available_width()).min_size(vec2(0.0, 32.0))
                .margin(egui::Margin::symmetric(10, 6)).vertical_align(egui::Align::Center));
            ui.ctx().accesskit_node_builder(motto.id, |node| node.set_label(t("MOTTO")));
            if motto.changed() { self.error = None; }
            // Enter in the name or the motto: the profile is made (or saved) when it can be; else,
            // only a side wanting, the keys go on to the sides.
            entered = [name.as_ref(), Some(&motto)].into_iter().flatten()
                .any(|field| field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            ui.add_space(8.0);
            ui.label(widgets::caption("ALLEGIANCE"));
            let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            ui.horizontal(|ui| {
                for side in [Allegiance::Arm, Allegiance::Core] {
                    let choice = faction_choice(ui, side, self.allegiance == Some(side), width);
                    if side == Allegiance::Arm && entered && self.allegiance.is_none() && self.missing_side_only() {
                        choice.request_focus();
                    }
                    if choice.clicked() {
                        self.allegiance = Some(side);
                        self.error = None;
                    }
                }
            });
            ui.add(egui::Label::new(RichText::new(t("Allegiance adds a faction badge to your avatar. You can play either army."))
                .color(STEEL).size(12.0)).wrap());
            ui.add_space(4.0);
        });
        ui.add(egui::Separator::default().spacing(1.0));
        // What is still needed, said under the button rather than left to a grey button.
        let missing = self.missing();
        let valid = missing.is_none();
        let label = if self.editing { n("SAVE PROFILE") } else { n("CREATE PROFILE") };
        let button = ui.add_enabled(valid, ActionButton::primary(label).size(ui.available_width(), 40.0));
        if let Some(missing) = missing {
            ui.add(egui::Label::new(hint_text(&missing)).wrap());
        }
        // (Enter where the button would be off does what it says under it instead: nothing.)
        if button.clicked() || (entered && valid && ui.is_enabled()) {
            return Some(ProfileDraft { name: self.name.trim().to_owned(), motto: self.motto.trim().to_owned(), allegiance: self.allegiance.unwrap(),
                avatar_png: self.avatar_png.clone(), clear_avatar: self.clear_avatar });
        }
        None
    }

    /// Whether a side is all the profile still needs (the name and the motto will do).
    fn missing_side_only(&self) -> bool {
        self.allegiance.is_none() && self.missing_with(Some(Allegiance::Arm)).is_none()
    }

    /// What is still needed before the profile can be saved, if anything: a name (not another
    /// commander's), a motto short enough, a side.
    fn missing(&self) -> Option<String> {
        self.missing_with(self.allegiance)
    }

    /// [`ProfileEditor::missing`] with this side chosen.
    fn missing_with(&self, allegiance: Option<Allegiance>) -> Option<String> {
        if ta_config::profiles::clean_name(&self.name).is_err() {
            Some(t("Type your commander's name (1 to 24 characters)").to_string())
        } else if let Some(other) = self.taken.iter().find(|other| ta_config::profiles::same_name(other, self.name.trim())) {
            Some(tf("Another commander on this device is called {name}: choose another name.", &[("name", other)]))
        } else if ta_config::profiles::clean_motto(&self.motto).is_err() {
            Some(t("Shorten the motto").to_string())
        } else if allegiance.is_none() {
            Some(t("Choose Arm or Core").to_string())
        } else {
            None
        }
    }

    fn name_field(&mut self, ui: &mut Ui) -> Response {
        ui.label(widgets::caption("COMMANDER NAME"));
        let name_field = widgets::field(ui, egui::TextEdit::singleline(&mut self.name)
            .char_limit(ta_config::limits::PLAYER_NAME_CHARS).hint_text(t("Commander"))
            .desired_width(ui.available_width()).min_size(vec2(0.0, 36.0))
            .margin(egui::Margin::symmetric(10, 6)).vertical_align(egui::Align::Center));
        ui.ctx().accesskit_node_builder(name_field.id, |node| node.set_label(t("COMMANDER NAME")));
        if self.focus_name && !ui.is_sizing_pass() {
            name_field.request_focus();
            self.focus_name = false;
        }
        if name_field.changed() { self.error = None; }
        name_field
    }

    fn picture_actions(&mut self, ui: &mut Ui, has_picture: bool) {
        ui.horizontal_wrapped(|ui| {
            // Wrap translations as a pair of complete controls; never squeeze their labels.
            if ui.add(ActionButton::secondary("CHOOSE PICTURE…").height(30.0)).clicked()
                && let Some(file) = crate::settings::file_dialog(ui.ctx()).set_title(t("Your picture"))
                    .add_filter(t("Pictures"), &["png", "jpg", "jpeg"]).pick_file()
            {
                match crate::portrait::read_from(&file) {
                    Ok(bytes) => {
                        if let Ok(image) = image::load_from_memory(&bytes) {
                            let rgba = image.to_rgba8();
                            self.avatar = Some(ui.ctx().load_texture("profile-editor-avatar",
                                egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()),
                                egui::TextureOptions::LINEAR));
                            self.avatar_png = Some(bytes);
                            self.clear_avatar = false;
                            self.error = None;
                        }
                    }
                    Err(error) => self.error = Some(tf("Could not open picture: {error}", &[("error", &error)])),
                }
            }
            if ui.add_enabled(has_picture, ActionButton::secondary("USE EMBLEM").height(30.0)).clicked() {
                self.avatar = None;
                self.avatar_png = None;
                self.clear_avatar = true;
                self.error = None;
            }
        });
    }

}

/// What the editor still needs, as it is said under its button.
fn hint_text(text: &str) -> RichText {
    RichText::new(text).color(WARN).size(13.0)
}

/// What a profile change was refused for ([`Problem`]), in the player's language.
pub fn problem_text(problem: Problem) -> &'static str {
    match problem {
        Problem::NameTaken => t("Another commander on this device already has this name."),
        Problem::BadName => t("Type your commander's name (1 to 24 characters)"),
        Problem::BadMotto => t("A motto has at most 60 characters, all of them visible."),
        Problem::TooManyProfiles => t("This device keeps as many profiles as it can: delete one first."),
        Problem::BadShowcase => t("Your profile shows up to five achievements: remove one first."),
        Problem::PictureFormat => t("The picture must be a PNG or a JPEG."),
        Problem::PictureSize => t("The picture's file is empty, or larger than 16 MB."),
        Problem::PictureDamaged => t("The picture could not be read: it may be damaged."),
    }
}

/// A profile store's error as the player reads it: what it was refused for, in their language;
/// anything else (a file damaged or out of reach) in the file's or the system's own words, their
/// first line (the whole report is the log's).
pub fn error_text(error: &std::io::Error) -> String {
    match Problem::of(error) {
        Some(problem) => problem_text(problem).to_string(),
        None => first_line(&error.to_string()),
    }
}

/// The first line of an error's report (a damaged TOML file's runs on over several, quoting it).
pub fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().to_string()
}

/// A whole-card radio target: the side's sign and name on glass, lit and three lamps on it for the one chosen.
fn faction_choice(ui: &mut Ui, side: Allegiance, selected: bool, width: f32) -> Response {
    let narrow = width < 130.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, if narrow { 88.0 } else { 66.0 }), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), selected, side.label()));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && !selected { crate::sound::play(ui.ctx(), crate::sound::UiSound::Tab); }
    if ui.is_rect_visible(rect) {
        let hot = if response.hovered() && ui.is_enabled() { 1.0 } else { 0.0 };
        let painter = ui.painter();
        painter.add(metal::slab_slim(ui.ctx(), rect, if selected { metal::Slab::Main } else { metal::Slab::Plain }, hot, false));
        let symbol = if narrow {
            Rect::from_center_size(pos2(rect.center().x, rect.top() + 29.0), vec2(40.0, 40.0))
        } else {
            Rect::from_center_size(pos2(rect.left() + 36.0, rect.center().y), vec2(44.0, 44.0))
        };
        crate::faction::paint(painter, symbol, side);
        let name = widgets::galley(ui, RichText::new(side.label()).font(strong(17.0)));
        let at = if narrow { pos2(rect.center().x, rect.bottom() - 21.0) } else { pos2(rect.left() + 68.0 + name.size().x / 2.0, rect.center().y) };
        metal::slab_text(painter, at, name, if selected { CREAM_BRIGHT } else { metal::Slab::Plain.text(hot) }, false);
        let lamps = if narrow { Rect::from_min_size(rect.right_top() + vec2(-31.0, 11.0), vec2(19.0, 12.0)) } else { Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(19.0, 16.0)) };
        let mut works = Works::new(ui.ctx(), 1.0);
        works.lamps(lamps, 3, if selected { 3.0 } else { 0.0 }, Lamp::Green);
        painter.add(works.done());
        widgets::focus_ring(ui, &response, rect.shrink(3.0));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Read identity metadata at most once a second per profile, even on animated screens.
pub fn current(ctx: &egui::Context) -> Option<Profile> {
    let id = egui::Id::new(("profile_identity", ta_config::player_data_dir()));
    let now = ctx.input(|i| i.time);
    if let Some((checked, profile)) = ctx.data(|d| d.get_temp::<(f64, Option<Profile>)>(id))
        && now - checked < 1.0 { return profile; }
    let profile = ta_config::profiles::current_profile().ok().flatten();
    ctx.data_mut(|d| d.insert_temp(id, (now, profile.clone())));
    profile
}

/// The pinned player's portrait. The faction mark remains legible on any photograph.
pub fn avatar(ui: &mut Ui, profile: &Profile, size: f32) -> Response {
    let texture = crate::portrait::texture(ui.ctx());
    avatar_picture(ui, texture.as_ref(), Some(profile.allegiance), size)
        .hover_tip(tf("{name} · {faction}", &[("name", &profile.name), ("faction", &profile.allegiance.label())]))
}

pub fn avatar_picture(ui: &mut Ui, texture: Option<&TextureHandle>, side: Option<Allegiance>, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, BG_DEEP);
    let inside = rect.shrink((size * 0.04).clamp(1.0, 4.0));
    if let Some(texture) = texture {
        painter.image(texture.id(), inside, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        crate::widgets::paint_emblem(painter, inside);
    }
    painter.add(metal::bezel(&painter.ctx().clone(), inside, (size * 0.04).clamp(1.0, 4.0), size >= 60.0));
    if let Some(side) = side { badge(painter, rect, side); }
    response
}

/// The same faction stamp is used on profile, chat and player-list portraits.
pub fn badge(painter: &egui::Painter, rect: Rect, side: Allegiance) {
    let size = rect.width().min(rect.height());
    let diameter = (size * 0.39).max(15.0).min(size * 0.6);
    seal(painter, Rect::from_min_size(rect.right_bottom() - vec2(diameter, diameter), vec2(diameter, diameter)), side);
}

/// A faction's seal, centred in `rect`: its mark on a plate of its colour, the corners cut, in a rim of steel (the
/// stamp on a portrait, [`badge`]; a faction's row in a service record).
pub fn seal(painter: &egui::Painter, rect: Rect, side: Allegiance) {
    let size = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), vec2(size, size));
    let plate = |inside: f32, colour: Color32| {
        let r = square.shrink(size * inside);
        let cut = size * (0.24 - 0.41 * inside);
        egui::Shape::convex_polygon(vec![
            pos2(r.min.x + cut, r.min.y), pos2(r.max.x - cut, r.min.y), pos2(r.max.x, r.min.y + cut), pos2(r.max.x, r.max.y - cut),
            pos2(r.max.x - cut, r.max.y), pos2(r.min.x + cut, r.max.y), pos2(r.min.x, r.max.y - cut), pos2(r.min.x, r.min.y + cut),
        ], colour, egui::Stroke::NONE)
    };
    painter.add(plate(0.0, BG_DEEP));
    painter.add(plate(0.045, metal::STEEL_SHINE.lerp_to_gamma(metal::STEEL_BODY, 0.45)));
    painter.add(plate(0.12, if side == Allegiance::Arm { Color32::from_rgb(28, 72, 142) } else { Color32::from_rgb(140, 32, 34) }));
    crate::faction::paint(painter, square.shrink(size * 0.17), side);
}

/// A card of a service record ([`widgets::card_accent`]), the top of its frame kept with its
/// first line at a scroll area's edges: where a view ends above a row it would cut (the game's
/// dossier), the card goes out of sight with that line, never the edge of its frame left alone
/// over a blank.
fn card<R>(ui: &mut Ui, accent: Option<Color32>, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let mut start = 0.0;
    let inner = widgets::card_accent(ui, accent, |ui| {
        start = ui.cursor().min.y;
        add(ui)
    });
    let rect = inner.response.rect;
    // (Down into its first line, whatever that keeps with it: a heading, what follows it.)
    crate::scroll::keep_together(ui, Rect::from_x_y_ranges(rect.x_range(), rect.min.y..=(start + space::XL).min(rect.max.y)));
    inner
}

pub fn rank_text(career: &Career) -> String { rank_line(&career.rank()) }

/// "Staff Sergeant · Level 32", with the service stars past the top level.
pub fn rank_line(rank: &Rank) -> String {
    if rank.stars > 0 {
        tf("{rank} ★{stars} · Level {level}", &[("rank", &t(rank.title)), ("stars", &rank.stars), ("level", &rank.level)])
    } else {
        tf("{rank} · Level {level}", &[("rank", &t(rank.title)), ("level", &rank.level)])
    }
}

/// [`rank_line`] with the level first, "Level 32 · Staff Sergeant": for a place too narrow for the
/// whole line, where the title is cut and the level kept.
pub fn rank_line_level_first(rank: &Rank) -> String {
    if rank.stars > 0 {
        tf("Level {level} · {rank} ★{stars}", &[("rank", &t(rank.title)), ("stars", &rank.stars), ("level", &rank.level)])
    } else {
        tf("Level {level} · {rank}", &[("rank", &t(rank.title)), ("level", &rank.level)])
    }
}

/// "Next rank: Master Sergeant at level 35", or how far to the next service star.
pub fn next_rank_text(rank: &Rank) -> String {
    match rank.next {
        Some((title, level)) => tf("Next rank: {rank} at level {level}", &[("rank", &t(title)), ("level", &level)]),
        None if rank.stars >= ta_config::profiles::MAX_STARS => t("Every service star earned").to_string(),
        None => tf("A service star for every {xp} XP past the top rank", &[("xp", &grouped(ta_config::profiles::STAR_XP))]),
    }
}

/// The insignia of `career`'s rank, `size` points across, its rank and the next on hover.
pub fn rank_insignia(ui: &mut Ui, career: &Career, size: f32) -> Response {
    let rank = career.rank();
    let response = crate::badges::insignia(ui, rank.grade, size);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, rank_line(&rank)));
    response.hover_tip_ui(|ui| {
        ui.label(RichText::new(rank_line(&rank)).font(strong(13.0)).color(CREAM));
        ui.label(RichText::new(next_rank_text(&rank)).color(STEEL));
    })
}

/// A row of lights, with the readable value outside the changing fill.
/// The same treatment is used in the launcher, career dossier and game results.
pub fn xp_progress(ui: &mut Ui, career: &Career) -> Response {
    let rank = career.rank();
    let value = progress_text(&rank);
    ui.horizontal_wrapped(|ui| {
        ui.label(widgets::caption(if rank.xp_for_next_level.is_some() { n("RANK PROGRESS") } else { n("SERVICE STARS") }));
        ui.label(RichText::new(&value).font(strong(13.0)).color(TEXT_BRIGHT));
    });
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 15.0), Sense::hover());
    paint_xp_track(ui, rect, rank.progress);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, ui.is_enabled(), value.clone()));
    response
}

/// "14000 / 16000 XP" into the level; at the top level, toward the next service star.
pub fn progress_text(rank: &Rank) -> String {
    use ta_config::profiles::{MAX_STARS, STAR_XP};
    match rank.xp_for_next_level {
        Some(next) => tf("{xp} / {next} XP", &[("xp", &grouped(rank.xp_into_level)), ("next", &grouped(next))]),
        None if rank.stars >= MAX_STARS => t("Maximum rank").to_string(),
        None => tf("{xp} / {next} XP to the next star", &[("xp", &grouped(rank.xp_into_level % STAR_XP)), ("next", &grouped(STAR_XP))]),
    }
}

pub fn paint_xp_track(ui: &Ui, rect: Rect, fraction: f32) {
    if !ui.is_rect_visible(rect) { return; }
    let target = crate::progress::fraction(fraction);
    // The allocation's stable auto-ID follows the widget, not its screen position
    // while scrolling. Existing ranks appear immediately; earned progress assembles.
    let duration = if crate::motion::still(ui.ctx()) { 0.0 } else { 0.45 };
    let shown = ui.ctx().animate_value_with_time(ui.next_auto_id().with("career_progress"), target, duration);
    crate::progress::paint(ui, rect, Some(shown), (shown - target).abs() > 0.0001);
}

/// A whole row target, including portrait and faction. Selected state is named as
/// well as coloured, and the whole row participates in keyboard navigation.
pub fn profile_choice(ui: &mut Ui, profile: &Profile, portrait: Option<&TextureHandle>, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), selected,
        format!("{} · {}", profile.name, profile.allegiance.label())));
    widgets::reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.add(metal::slab_slim(ui.ctx(), rect, if selected { metal::Slab::Main } else { metal::Slab::Plain }, if response.hovered() { 1.0 } else { 0.0 }, false));
        let avatar = Rect::from_min_size(rect.min + vec2(7.0, 7.0), vec2(40.0, 40.0));
        let mut picture = ui.new_child(egui::UiBuilder::new().max_rect(avatar));
        avatar_picture(&mut picture, portrait, Some(profile.allegiance), 40.0);
        let text = Rect::from_min_max(rect.min + vec2(58.0, 7.0), rect.max - vec2(10.0, 7.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text));
        child.set_clip_rect(child.clip_rect().intersect(text));
        child.spacing_mut().item_spacing.y = 3.0;
        child.add(egui::Label::new(RichText::new(&profile.name).font(strong(13.0)).color(TEXT_BRIGHT)).truncate());
        child.add(egui::Label::new(RichText::new(if selected {
            tf("{faction} · ACTIVE PROFILE", &[("faction", &profile.allegiance.label())])
        } else { profile.allegiance.label().to_string() }).font(body(11.0)).color(if selected { LIVE_BRIGHT } else { STEEL })).truncate());
        widgets::focus_ring(ui, &response, rect.shrink(2.0));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Mark rank names for extraction even though the progression model belongs to ta_config
/// (`ta_config::profiles::RANKS`; a test keeps the two lists together).
#[cfg_attr(not(test), allow(dead_code))]
const RANK_TITLES: [&str; 21] = [n("Recruit"), n("Private"), n("Private First Class"), n("Lance Corporal"), n("Corporal"),
    n("Sergeant"), n("Staff Sergeant"), n("Master Sergeant"), n("Sergeant Major"), n("Warrant Officer"), n("Second Lieutenant"),
    n("Lieutenant"), n("Captain"), n("Major"), n("Lieutenant Colonel"), n("Colonel"), n("Brigadier"), n("Major General"),
    n("Lieutenant General"), n("General"), n("Commander")];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_rank_title_is_marked_for_translation() {
        assert_eq!(RANK_TITLES.to_vec(), ta_config::profiles::RANKS.iter().map(|(_, title)| *title).collect::<Vec<_>>());
    }

    #[test]
    fn rank_lines_show_service_stars_past_the_top() {
        use ta_config::profiles::{STAR_XP, rank, rank_threshold};
        assert_eq!(rank_line(&rank(rank_threshold(32))), "Staff Sergeant · Level 32");
        assert_eq!(next_rank_text(&rank(rank_threshold(32))), "Next rank: Master Sergeant at level 35");
        let top = rank(rank_threshold(100) + 3 * STAR_XP + 250);
        assert_eq!(rank_line(&top), "Commander ★3 · Level 100");
        assert_eq!(progress_text(&top), "250 / 100,000 XP to the next star");
        // (Where the line is cut, the level first.)
        assert_eq!(rank_line_level_first(&rank(rank_threshold(32))), "Level 32 · Staff Sergeant");
        assert_eq!(rank_line_level_first(&top), "Level 100 · Commander ★3");
    }

    /// Enter in the name (or the motto) makes the profile when nothing is missing, as CREATE
    /// PROFILE does; with only a side to choose, the keys go on to the sides, and nothing is made;
    /// with no name, nothing either.
    #[test]
    fn enter_in_the_name_makes_the_profile() {
        let enter = vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
        for (name, side) in [("Kestrel", Some(Allegiance::Arm)), ("Kestrel", None), ("", Some(Allegiance::Core))] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut editor = ProfileEditor::new(None);
            editor.name = name.into();
            editor.allegiance = side;
            let mut run = |events: Vec<egui::Event>| {
                let mut draft = None;
                ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(460.0, 700.0))), events, ..Default::default() }, |ui| draft = editor.show(ui))
                    .drop_without_applying_deltas();
                draft
            };
            assert!(run(Vec::new()).is_none());
            assert!(ctx.text_edit_focused(), "the name has the keys as the editor opens");
            let draft = run(enter.clone());
            match (name, side) {
                ("Kestrel", Some(side)) => assert!(draft.as_ref().is_some_and(|d| d.name == "Kestrel" && d.allegiance == side), "made"),
                ("Kestrel", None) => {
                    assert!(draft.is_none(), "a side is still to be chosen");
                    run(Vec::new());
                    assert!(ctx.memory(|m| m.focused()).is_some() && !ctx.text_edit_focused(), "the keys on the sides");
                }
                _ => assert!(draft.is_none(), "no name: nothing made"),
            }
        }
    }

    #[test]
    fn earned_progress_animates_then_rests_and_respects_reduced_motion() {
        let ctx = egui::Context::default();
        let draw = |time, value, reduced| {
            crate::motion::set_reduced(&ctx, reduced);
            let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(220.0, 15.0), Sense::hover());
                paint_xp_track(ui, rect, value);
            });
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        for i in 0..5 { draw(i as f64, 0.25, false); }
        assert!(draw(5.0, 0.25, false) > std::time::Duration::from_secs(1), "unchanged rank stays quiet");
        assert!(draw(6.0, 0.75, false) < std::time::Duration::from_millis(34), "earned XP assembles visibly");
        // egui carries an immediate repaint request into the following frame.
        // Let that already-requested frame drain before checking idle behavior.
        draw(7.0, 0.75, false);
        assert!(draw(7.1, 0.75, false) > std::time::Duration::from_secs(1), "completed animation stops");
        assert!(draw(8.0, 0.9, true) > std::time::Duration::from_secs(1), "reduced motion applies immediately");
    }

    #[test]
    fn commander_name_and_placeholder_are_centered_in_the_input() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for name in ["", "Jared Woodruff", "Commander gjpq"] {
            let mut editor = ProfileEditor::new(None);
            editor.name = name.to_string();
            editor.focus_name = false;
            let mut rect = Rect::NOTHING;
            let output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 200.0))), ..Default::default() }, |ui| {
                rect = editor.name_field(ui).rect;
            });
            fn text_rect(shape: &egui::Shape, wanted: &str) -> Option<Rect> {
                match shape {
                    egui::Shape::Text(text) if text.galley.text() == wanted => Some(Rect::from_min_size(text.pos, text.galley.size())),
                    egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_rect(shape, wanted)),
                    _ => None,
                }
            }
            let text = output.shapes.iter().find_map(|s| text_rect(&s.shape, if name.is_empty() { "Commander" } else { name })).expect("name or placeholder is painted");
            assert!(rect.height() >= 36.0);
            assert!((text.center().y - rect.center().y).abs() <= 1.0, "{name:?}: text {text:?} is not centered in {rect:?}");
            output.drop_without_applying_deltas();
        }
    }

    /// What is still needed is said under the greyed button, in sight, in the smallest window the
    /// launcher has and in a narrow one where it wraps (the first start's dialog).
    #[test]
    fn whats_still_needed_stays_in_sight_under_the_button() {
        fn shown(shape: &egui::Shape, clip: Rect, wanted: &str) -> Option<bool> {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == wanted => Some(clip.contains_rect(shape.visual_bounding_rect())),
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| shown(s, clip, wanted)),
                _ => None,
            }
        }
        let hint = "Type your commander's name (1 to 24 characters)";
        for (viewport, taken) in [(vec2(940.0, 600.0), false), (vec2(330.0, 600.0), false), (vec2(1120.0, 700.0), false), (vec2(940.0, 600.0), true)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            crate::motion::set_reduced(&ctx, true);
            let mut editor = ProfileEditor::new(None);
            editor.focus_name = false;
            let wanted = if taken {
                editor.name = "second".into();
                editor.taken = vec!["Second".into()];
                "Another commander on this device is called Second: choose another name."
            } else { hint };
            let mut visible = None;
            for frame in 0..5 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, viewport)), time: Some(frame as f64), ..Default::default() };
                let output = ctx.run_ui(input, |_| {
                    let panel = crate::panel::Panel::new("CREATE PROFILE").width((viewport.x - 76.0).clamp(180.0, 460.0))
                        .max_height((viewport.y - 24.0).max(120.0)).exit(crate::panel::Exit::None);
                    crate::panel::modal(&ctx, "commander_setup_test", panel, false, |ui| editor.show(ui));
                });
                visible = output.shapes.iter().find_map(|s| shown(&s.shape, s.clip_rect, wanted));
                output.drop_without_applying_deltas();
            }
            assert_eq!(visible, Some(true), "{wanted:?} at {viewport:?}");
        }
    }

    #[test]
    fn profile_rows_activate_with_keyboard_but_not_when_switching_is_blocked() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let profile = Profile { id: "test".into(), name: "Commander".into(), allegiance: Allegiance::Core, has_avatar: false, created_at: 0, ..Default::default() };
        let mut id = egui::Id::NULL;
        let input = |key: Option<egui::Key>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 200.0))),
            events: key.into_iter().map(|key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }).collect(),
            ..Default::default()
        };
        ctx.run_ui(input(None), |ui| { id = profile_choice(ui, &profile, None, false).id; }).drop_without_applying_deltas();
        ctx.memory_mut(|m| m.request_focus(id));
        let mut clicked = false;
        ctx.run_ui(input(Some(egui::Key::Enter)), |ui| { clicked = profile_choice(ui, &profile, None, false).clicked(); }).drop_without_applying_deltas();
        assert!(clicked);
        ctx.run_ui(input(None), |ui| { ui.disable(); id = profile_choice(ui, &profile, None, false).id; }).drop_without_applying_deltas();
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.run_ui(input(Some(egui::Key::Enter)), |ui| { ui.disable(); clicked = profile_choice(ui, &profile, None, false).clicked(); }).drop_without_applying_deltas();
        assert!(!clicked);
    }
}
