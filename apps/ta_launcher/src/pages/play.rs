//! Play page: the Play button, a battle on the map of the day and install details when the
//! original game is found, with the player's own battles (the last saved game to continue, the
//! last replay to watch, their last photo behind the banner); setup help (store links, folder
//! picker, rescan) when it is not.

use ta_ui::tooltip::TooltipExt as _;
use std::path::{Path, PathBuf};

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ta_config::{CameraStyle, WindowMode};
use ta_ui::i18n::{n, t, tf};
use ta_vfs::install::{self, Content, InstallError, InstallSource, TaInstall};

use super::{deck, field, paragraph, path_label, wrapped};
use crate::app::{Action, LauncherApp};
use crate::battles::{self, Record};
use crate::detect;
use crate::hero::Backdrop;
use crate::launch::GameState;
use crate::modlist::Resolution;
use crate::theme::*;
use crate::widgets::{self, ActionButton, Glyph, Mark, PlayState, caption};
use ta_ui::metal;

/// Thickness of the hero's pipe frame.
const HERO_PIPE: f32 = 4.0;
/// Thickness of a card's pipe frame, as `ta_ui`'s cards have it (a card's accent joints sit at
/// its corners: [`closable_card`]).
const CARD_PIPE: f32 = 3.0;
/// The moment the banner's animations are held at in a capture: the radar's scan has just crossed
/// (a second time) and its contacts are still alight, and every picture of the page is alike.
const HELD_AT: f64 = 15.3;
/// The height of the plate on the banner's frame that says where its picture is from.
const NAMEPLATE: f32 = 20.0;
/// The room a line of the banner that leads to a page has for the page's icon ([`banner_link`]).
const LINK_ICON: f32 = 24.0;
/// How wide the banner's lines under its title run beside its buttons: this share of its width,
/// between the least and the most. The rest is the picture's.
const LINES: (f32, f32, f32) = (0.42, 440.0, 620.0);
/// What the banner's line of the mods that are on is for (the mods under it).
const MODS_LINE_TIP: &str = n("The mods that are on, in the order they load: press to change them on the Mods page");
/// The widest the page's paragraphs run however wide the window: a reading measure (about 75
/// letters a line of body text, as the launcher's prose keeps everywhere).
pub(super) const MEASURE: f32 = 760.0;
/// A game that stops sooner than this did not get going: it failed to launch.
const FAILED_START: f32 = 10.0;

impl LauncherApp {
    pub(crate) fn play_page(&mut self, ui: &mut Ui) {
        // (The tiles and the battles come in a moment after the banner, as the page does.)
        let since = self.page_since;
        let part = |ui: &mut Ui, index: usize, add: &mut dyn FnMut(&mut Ui)| ta_ui::panel::stagger(ui, since + 0.04, index, 0.05, vec2(0.0, 8.0), add);
        match self.detection.install().cloned() {
            Some(install) => {
                // (What an update brought is said once, where it is seen: on a strip that hangs
                // from the banner.)
                let banner = self.ready_hero(ui);
                self.news_strip(ui, banner);
                // (The parts of the page spaced as the launcher's pages are, as seen: [`space::XXL`]
                // after the banner, [`space::XL`] after the strip and between cards.)
                let strip = self.strip_open(ui.ctx());
                gap(ui, egui::lerp(space::XXL..=space::XL, strip));
                self.launch_feedback(ui);
                // (A new version, and how the first start set the game up, once as well.)
                self.update_card(ui);
                self.first_run_card(ui);
                part(ui, 0, &mut |ui| self.quick_start(ui));
                gap(ui, space::XL);
                part(ui, 1, &mut |ui| self.battles_card(ui));
                gap(ui, space::XL);
                if ui.available_width() < 720.0 {
                    self.install_card(ui, &install, 0.0);
                    gap(ui, space::XL);
                    content_card(ui, &install.content, 0.0);
                } else {
                    // The two cards line up: each is as tall as the taller one's contents (as
                    // measured the frame before), the install card's buttons at its foot.
                    let id = ui.id().with("install_cards");
                    let natural: [f32; 2] = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
                    let tallest = natural[0].max(natural[1]);
                    let measured = widgets::columns(ui, 2, |columns| {
                        [self.install_card(&mut columns[0], &install, tallest - natural[0]), content_card(&mut columns[1], &install.content, tallest)]
                    });
                    if measured.iter().zip(natural).any(|(m, n)| (m - n).abs() > 0.5) {
                        ui.ctx().data_mut(|d| d.insert_temp(id, measured));
                        ui.ctx().request_repaint();
                    }
                }
            }
            None => {
                self.setup_page(ui);
                gap(ui, space::XL);
                self.update_card(ui);
            },
        }
    }

    // ---- Found ---------------------------------------------------------------------------

    /// The banner: the player's last photo behind it, else the map of their newest battle (or
    /// TA Reborn's map of the day) under a radar's scan, else a radar scope between the words
    /// and the button. Over it the state, what the game will start with (each line the way to
    /// its page), the Play button, and under that a battle on the map of the day; on the frame,
    /// where the picture is from. A good third of the page in sight tall, more while no strip of
    /// news hangs under it ([`Self::news_strip`]), and always as tall as what it holds. Returns
    /// where it stands.
    fn ready_hero(&mut self, ui: &mut Ui) -> Rect {
        let width = ui.available_width();
        let stacked = width < 620.0;
        let compact = width < 720.0;
        let inset = metal::pipe_inset(HERO_PIPE) + space::XL;
        let play_width = if compact { 214.0 } else { 270.0 };
        // (In a narrow window the Play button is under the words, the battle beside it where there
        // is the room.)
        let beside = stacked && width - 2.0 * inset - play_width - space::M >= 200.0;
        // (How tall the words and the buttons were the frame before: both stand in the middle of
        // the banner's height, and it holds them whatever the language.)
        let measured = |part: &str| egui::Id::new(("launcher_hero", part, stacked, beside));
        let [words_height, buttons_height] = ["words", "buttons"].map(|part| ui.ctx().data(|d| d.get_temp::<f32>(measured(part))).unwrap_or(0.0));
        let page = ui.clip_rect().height();
        let tall = egui::lerp((page * 0.46).clamp(188.0, 340.0)..=(page * 0.38).clamp(188.0, 300.0), self.strip_open(ui.ctx()));
        let held = if stacked { words_height + space::M + buttons_height } else { words_height.max(buttons_height) } + 2.0 * (inset - space::S);
        let (rect, _) = ui.allocate_exact_size(vec2(width, (if stacked { tall + 104.0 } else { tall }).max(held).round()), Sense::hover());
        let painter = ui.painter().clone();
        painter.add(metal::plate(ui.ctx(), rect, PANEL));
        let inside = rect.shrink(HERO_PIPE + 2.0);
        // (The idle animations' clock: it holds while they are held, so nothing jumps; and at one
        // moment in every capture, whether its window has the focus or not.)
        let (time, scanning) = if self.capture.is_some() { (HELD_AT, !ta_ui::motion::reduced(ui.ctx())) } else { (self.ambient, !ta_ui::motion::still(ui.ctx())) };
        let scene = self.scene(inside, time);
        // A map just made fades in over the radar scope that stood there while it was drawn.
        let photo = self.battles.backdrop.is_some();
        let appear = match self.hero.shown.as_ref().filter(|_| !photo) {
            Some(shown) if !ta_ui::motion::reduced(ui.ctx()) => (((ui.input(|i| i.time) - shown.since) / 0.8) as f32).clamp(0.0, 1.0),
            _ if scene.is_some() => 1.0,
            _ => 0.0,
        };
        if appear > 0.0 && appear < 1.0 {
            ui.ctx().request_repaint();
        }
        // The scope goes where the words and the button leave room, so it is painted once they
        // are laid out, into this slot under the frame; as the picture softened behind the words
        // is, over the picture and its scan.
        let scope = painter.add(egui::Shape::Noop);
        let mut backdrop = painter.with_clip_rect(inside);
        backdrop.multiply_opacity(egui::emath::easing::cubic_in_out(appear));
        if let Some((picture, uv)) = &scene {
            backdrop.image(picture.sharp.id(), inside, *uv, picture.light);
            if !photo {
                deck::paint_scan(&backdrop, inside, time, scanning);
            }
        }
        let soft = backdrop.add(egui::Shape::Noop);
        if scene.is_some() {
            backdrop.add(deck::eaves(inside));
        }
        ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
        painter.add(metal::pipe_frame(rect, HERO_PIPE));
        let behind = if scene.is_some() { crate::hero::brightest_behind_words() } else { PANEL };

        // The words and the buttons, laid out inside the banner without moving our cursor.
        let content = rect.shrink2(vec2(inset, inset - space::S));
        let standing = self.standing();
        let mut column = ui.new_child(UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
        if !stacked {
            column.set_max_width((content.width() - play_width - if compact { 26.0 } else { 30.0 }).max(200.0));
            column.add_space(((content.height() - words_height) / 2.0).max(0.0));
        }
        let lines = if stacked { content.width() } else { (width * LINES.0).clamp(LINES.1, LINES.2) };
        let words = column.vertical(|ui| self.hero_words(ui, standing, tall, lines, behind)).response.rect;
        let at = if stacked { pos2(content.left(), words.bottom() + space::M) } else { pos2(content.right() - play_width, content.center().y - buttons_height / 2.0) };
        let mut column = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(at, content.max.max(at))).layout(Layout::top_down(Align::Min)));
        let buttons = self.hero_buttons(&mut column, standing, compact, play_width, beside);
        for (part, was, is) in [("words", words_height, words.height()), ("buttons", buttons_height, buttons.height())] {
            if (was - is).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(measured(part), is));
                ui.ctx().request_repaint();
            }
        }
        // The picture softened behind the words, as far as they reach.
        if let Some((picture, uv)) = &scene {
            let reach = if stacked { deck::Reach::Down(words.bottom() + space::S) } else { deck::Reach::Across(words.right() + space::S) };
            backdrop.set(soft, deck::softened(inside, reach, &picture.soft, *uv));
        }
        // The scope, whole and clear of both, when there is room for one worth the name (and no
        // picture behind the words; fading as one comes).
        if appear < 1.0 {
            let room = if stacked { Rect::from_x_y_ranges(buttons.right() + 24.0..=inside.right() - 16.0, buttons.y_range()) }
                else { Rect::from_x_y_ranges(words.right() + 24.0..=buttons.left() - 24.0, inside.y_range().shrink(10.0)) };
            let r = (room.width().min(room.height()) / 2.0 - 3.0).min(70.0);
            if r >= 34.0 {
                let mut faded = painter.with_clip_rect(inside);
                faded.multiply_opacity(1.0 - appear);
                faded.set(scope, radar(room.center(), r, time));
            }
        }
        self.hero_source(ui, rect, appear);
        rect
    }

    /// The banner's picture, and the part of it that fills `inside` as it stands now, `time` into
    /// its drift: the player's photo, else the map; none while there is neither.
    fn scene(&self, inside: Rect, time: f64) -> Option<(Backdrop, Rect)> {
        if let Some((_, photo)) = &self.battles.backdrop {
            return Some((photo.clone(), deck::photo_window(photo.sharp.size_vec2(), inside, time)));
        }
        let map = &self.hero.shown.as_ref()?.picture;
        Some((map.clone(), deck::map_window(map.sharp.size_vec2(), inside, time)))
    }

    /// The banner's words, over a picture no brighter than `behind` where they stand: the state of
    /// things (with what puts it right), a title (larger in a banner `tall` enough), and what
    /// the game will start with, in `lines` no longer than that.
    fn hero_words(&mut self, ui: &mut Ui, standing: Standing, tall: f32, lines: f32, behind: Color32) {
        let running = standing == Standing::Running;
        // A status lamp: green and steady when ready, brass and pulsing while running, brass
        // when something wants seeing to, red when no game can start.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (lamp, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
            let pulsing = running && !ta_ui::motion::still(ui.ctx());
            let on = if pulsing { (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.3 + 0.7 } else { 1.0 };
            if pulsing {
                ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
            }
            let colour = match standing {
                Standing::Career => RED,
                Standing::Ready => GREEN,
                Standing::Running | Standing::WentWrong | Standing::LoadOrder => AMBER,
            };
            ui.painter().add(metal::lamp(lamp.center(), 4.0, colour, on));
            let status = match (standing, self.game.running_for()) {
                (Standing::Running, Some(time)) => tf("OPERATION IN PROGRESS · {time}", &[("time", &battles::length(time.as_secs()))]),
                (Standing::Running, None) => t("OPERATION IN PROGRESS").to_string(),
                (Standing::Career, _) => t("SERVICE RECORD UNREADABLE").to_string(),
                // (No game got going: it did not start, or was not let start.)
                (Standing::WentWrong, _) if launch_failed(&self.game) => t("THE GAME DID NOT START · SEE BELOW").to_string(),
                (Standing::WentWrong, _) => t("THE LAST GAME WENT WRONG · SEE BELOW").to_string(),
                (Standing::LoadOrder, _) => t("THE LOAD ORDER HAS A PROBLEM").to_string(),
                (Standing::Ready, _) => t("ALL SYSTEMS GO").to_string(),
            };
            if running {
                // (The time ticks over each second.)
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
            }
            banner_line(ui, RichText::new(status).font(strong(12.5)).extra_letter_spacing(ta_ui::i18n::tracking(2.2)), legible(colour, behind, 4.5));
            // The way on, a button of its own apart from the words: a game that stopped
            // responding ended from here (asked first), the service record or the load order
            // put right.
            match standing {
                Standing::Running if self.game.is_running() => {
                    ui.add_space(space::M);
                    if ui.add(ActionButton::danger("END GAME").height(26.0)).hover_tip(t("Close the game at once, if it has stopped responding")).clicked() {
                        self.push(Action::EndGame);
                    }
                }
                Standing::Career => {
                    ui.add_space(space::M);
                    if ui.add(ActionButton::secondary("PUT IT RIGHT").height(26.0)).hover_tip(t("The Profile page: start a fresh career, the damaged record kept, or try reading it again")).clicked() {
                        self.show_career_problem();
                    }
                }
                Standing::LoadOrder => {
                    ui.add_space(space::M);
                    if ui.add(ActionButton::secondary("FIX IT").height(26.0)).hover_tip(t("The mods that are on, in the order they load: what is wrong is shown there, with what puts it right")).clicked() {
                        self.show_load_order();
                    }
                }
                _ => {}
            }
        });
        let title = match standing {
            Standing::Running => t("GAME RUNNING"),
            Standing::Career => t("CAREER NEEDS ATTENTION"),
            Standing::WentWrong => outcome_title(&self.game),
            Standing::LoadOrder => t("MODS NEED ATTENTION"),
            Standing::Ready => t("READY FOR DEPLOYMENT"),
        };
        widgets::fitted_title(ui, title, 40.0 + 8.0 * ((tall - 210.0) / 90.0).clamp(0.0, 1.0), TEXT_BRIGHT);
        ui.add_space(space::XS);
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(lines));
            self.banner_settings(ui);
            self.mod_set_chooser(ui, true);
            self.banner_mods(ui);
        });
    }

    /// What the game will start with, of the settings, as a line of the banner that opens them:
    /// as many of them as there is room for, whole.
    fn banner_settings(&mut self, ui: &mut Ui) {
        let whole = self.settings_summary();
        let words = whole_parts(&whole, "  ·  ", |words| link_fits(ui, words));
        let mut tip = t("What the game starts with: press to change it in Settings").to_string();
        if words != whole {
            tip = format!("{tip}\n{whole}");
        }
        if banner_link(ui, widgets::NavIcon::Settings, words).hover_tip(tip).clicked() {
            self.page = crate::app::Page::Settings;
            self.settings_view.open(ta_ui::settings::Category::Graphics);
        }
    }

    /// The mods that are on, as a line of the banner that opens the Mods page at their load order:
    /// how many, and the first of them, as many as there is room for whole; all of them, in the
    /// order they load, in its tooltip. None on, it opens the library.
    fn banner_mods(&mut self, ui: &mut Ui) {
        let (words, tip) = match (&self.mods.resolution, self.config.mods.enabled.is_empty()) {
            (_, true) => (t("No mods enabled — original content only").to_owned(), t("The mods there are to turn on, on the Mods page").to_owned()),
            // (Why, as LOAD ORDER says it: the banner's FIX IT goes there.)
            (Resolution::Err(problem), _) => {
                let words = tf("Load order: {problem}", &[("problem", problem)]);
                (words.clone(), format!("{}\n{words}", t(MODS_LINE_TIP)))
            }
            (Resolution::Ok(order), _) => {
                let names: Vec<&str> = order.iter().map(|id| self.mods.get(id).map_or(id.as_str(), |m| crate::supcom::mod_name(&m.info.manifest))).collect();
                (mods_in_brief(&names, |words| link_fits(ui, words)), format!("{}\n{}", t(MODS_LINE_TIP), load_order(&names)))
            }
        };
        if banner_link(ui, widgets::NavIcon::Mods, &words).hover_tip(tip).clicked() {
            if self.config.mods.enabled.is_empty() {
                self.open_page(crate::app::Page::Mods);
                self.mods_tab = crate::app::ModsTab::Library;
            } else {
                self.show_load_order();
            }
        }
    }

    /// The banner's buttons, in a column `width` across: Play, and a battle on the map of the day
    /// under it (`beside` it in a narrow window with the room). Where they stand.
    fn hero_buttons(&mut self, ui: &mut Ui, standing: Standing, compact: bool, width: f32, beside: bool) -> Rect {
        let running = standing == Standing::Running;
        ui.spacing_mut().item_spacing = vec2(space::M, 10.0);
        let play = |this: &mut Self, ui: &mut Ui| {
            // (Its well says what wants seeing to: the last game's end, the mods' load order.)
            let state = match standing {
                Standing::Running => PlayState::Running,
                Standing::WentWrong if this.recovery_offered() => PlayState::Attention(n("WAYS BACK IN BELOW")),
                Standing::WentWrong => PlayState::Attention(n("SEE BELOW")),
                Standing::LoadOrder => PlayState::Attention(n("CHECK THE LOAD ORDER")),
                Standing::Career | Standing::Ready => PlayState::Ready,
            };
            let response = widgets::play_button(ui, state, compact);
            // (Where the gamepad's first move or A puts the focus: PLAY, not a link out.)
            if !running { crate::pad::main_action(ui.ctx(), response.id); }
            if response.clicked() {
                this.push(Action::Play);
            }
            match standing {
                Standing::Running => response.hover_tip(t("The game is running. Close it to launch again.")),
                Standing::Career => response.hover_tip(t("Your service record must be put right first: the Profile page shows how")),
                Standing::LoadOrder => response.hover_tip(t("The mods that are on cannot be loaded together: the game will not start with them until the load order is put right")),
                _ => response.hover_tip(t("Start the game (Enter)")),
            };
        };
        let battle = |this: &mut Self, ui: &mut Ui, width: f32| {
            let Some(map) = this.day.map.clone() else { return };
            let response = ui.add_enabled_ui(!running, |ui| deck::day_tile(ui, &map, this.day.picture(), width)).inner;
            if response.hover_tip(t("A quick battle on this map: choose your opponents, and start. Another map each day."))
                .disabled_tip(t("The game is running. Close it to launch again.")).clicked() {
                this.push(Action::QuickBattle(map));
            }
        };
        if beside {
            ui.horizontal(|ui| {
                play(self, ui);
                let room = ui.available_width().min(width * 1.4);
                battle(self, ui, room);
            });
        } else {
            play(self, ui);
            battle(self, ui, width);
        }
        ui.min_rect()
    }

    /// Where the banner's picture is from, on a small steel plate bolted over its frame's upper
    /// pipe, a step in from the right corner (`banner` is the frame's): the player's photo (to
    /// their pictures), or the map of their last battle (to it on the Maps page), coming in with
    /// it (`appear`). The map of the day has no plate: its tile under the Play button names it.
    fn hero_source(&mut self, ui: &mut Ui, banner: Rect, appear: f32) {
        let photo = self.battles.backdrop.as_ref().map(|(path, _)| path.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string()));
        let last = self.hero.shown.as_ref().filter(|shown| photo.is_none() && shown.source == crate::hero::Source::LastBattle).map(|shown| shown.map.clone());
        let (label, tip, action) = match (photo, last) {
            (Some(name), _) => (tf("YOUR PHOTO · {name}", &[("name", &ta_ui::i18n::upper(&name))]), t("Open your pictures"), Action::OpenFolder(self.battles.pictures_dir.clone())),
            (None, Some(map)) => (tf("LAST BATTLE · {map}", &[("map", &ta_ui::i18n::upper(&map))]), t("Show this map on the Maps page"), Action::ShowMap(map)),
            (None, None) => return,
        };
        let (at, room) = nameplate_room(banner);
        const BOLT: f32 = 15.0;
        let galley = egui::WidgetText::from(RichText::new(&label).font(strong(10.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.2)))
            .into_galley(ui, Some(egui::TextWrapMode::Truncate), (room - 2.0 * BOLT).max(1.0), egui::TextStyle::Body);
        let plate = Rect::from_min_max(pos2(at.x - galley.size().x - 2.0 * BOLT, at.y), pos2(at.x, at.y + NAMEPLATE)).round_ui();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(plate));
        ui.multiply_opacity(appear);
        let response = ui.allocate_rect(plate, Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, &label));
        widgets::reveal_focus(&ui, &response);
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), 0.12);
        let painter = ui.painter();
        painter.add(egui::Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(130) }.as_shape(plate, 2.0));
        painter.add(metal::slab(ui.ctx(), plate, metal::Slab::Steel, 0.6 * hot, response.is_pointer_button_down_on()));
        for x in [plate.left() + BOLT / 2.0, plate.right() - BOLT / 2.0] {
            painter.add(metal::rivet(pos2(x, plate.center().y), 2.2));
        }
        let elided = galley.elided;
        metal::slab_text(painter, plate.center(), galley, true, CREAM.lerp_to_gamma(TEXT_BRIGHT, hot), response.is_pointer_button_down_on());
        widgets::focus_ring(&ui, &response, plate);
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        // (Its name whole as well when it is cut short.)
        if response.hover_tip(if elided { format!("{tip}\n{label}") } else { tip.to_string() }).clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            self.push(action);
        }
    }

    /// How far the strip of news under the banner is down (0 to 1): all of it while there is news
    /// to tell, drawn up out of the way once it is put away.
    fn strip_open(&self, ctx: &egui::Context) -> f32 {
        ta_ui::motion::glide(ctx, egui::Id::new("launcher_news_strip"), if self.news.is_some() { 1.0 } else { 0.0 }, 0.22)
    }

    /// After an update, until it is put away: what is new, in two lines at the most, on a strip
    /// that hangs from the `banner`'s frame as one more bay of it, with WHAT'S NEW beside it
    /// (under it in a narrow window).
    fn news_strip(&mut self, ui: &mut Ui, banner: Rect) {
        const TICK: f32 = 18.0;
        let open = self.strip_open(ui.ctx());
        if open <= 0.0 {
            return;
        }
        // (The banner's lower pipe is the strip's upper one: the strip starts as far over it as
        // the frame's pipes stand in from its edge.)
        let edge = banner.bottom() - metal::pipe_frame_path(banner, HERO_PIPE).bottom();
        let top = pos2(banner.left(), banner.bottom() - 2.0 * edge);
        let pad = vec2(metal::pipe_inset(HERO_PIPE) + space::XL, metal::pipe_inset(HERO_PIPE) + 9.0);
        let under = ui.painter().add(egui::Shape::Noop);
        let kept = egui::Id::new("launcher_news_strip_height");
        let (mut done, mut notes) = (false, false);
        let height = if let Some(release) = self.news.clone() {
            let room = Rect::from_min_size(top + pad, vec2(banner.width() - 2.0 * pad.x, 1.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::top_down(Align::Min)));
            let more = ActionButton::secondary("WHAT'S NEW").height(28.0);
            let away = |ui: &mut Ui| widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked();
            let buttons = more.width_in(&ui) + space::S + 26.0;
            if room.width() >= 540.0 {
                let words = news_words(&ui, &release, true, (room.width() - TICK - 10.0 - space::XL - buttons).min(MEASURE));
                let row = vec2(room.width(), words.size().y.max(28.0));
                ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_size(row);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    widgets::status_mark(ui, Mark::Ok);
                    ui.add_space(10.0);
                    ui.add(egui::Label::new(words));
                    ui.add_space((ui.available_width() - buttons).max(0.0));
                    notes = ui.add(more).hover_tip(t("Everything this version brings")).clicked();
                    ui.add_space(space::S);
                    done = away(ui);
                });
            } else {
                ui.spacing_mut().item_spacing.y = space::S;
                ui.horizontal(|ui| {
                    widgets::status_mark(ui, Mark::Ok);
                    ui.label(news_heading(&release));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| done = away(ui));
                });
                ui.add(egui::Label::new(news_words(&ui, &release, false, room.width().min(MEASURE))));
                notes = ui.add(more).hover_tip(t("Everything this version brings")).clicked();
            }
            let height = (ui.min_rect().height() + 2.0 * pad.y).round();
            ui.ctx().data_mut(|d| d.insert_temp(kept, height));
            height
        } else {
            // (Put away: the empty bay, on its way up behind the banner's pipe.)
            egui::lerp(2.0 * edge..=ui.ctx().data(|d| d.get_temp(kept)).unwrap_or(2.0 * edge), open)
        };
        let frame = Rect::from_min_size(top, vec2(banner.width(), height));
        let path = metal::pipe_frame_path(frame, HERO_PIPE);
        let mut bay = vec![metal::plate(ui.ctx(), Rect::from_min_max(pos2(frame.left(), path.top()), frame.max), PANEL), metal::pipe_frame(frame, HERO_PIPE)];
        bay.extend([path.left_top(), path.right_top()].map(|corner| metal::accent_joint(corner, metal::pipe_frame_joint(HERO_PIPE), SKY)));
        ui.painter().set(under, egui::Shape::Vec(bay));
        ui.advance_cursor_after_rect(frame);
        if notes {
            self.open_whats_new();
        }
        if done || notes {
            self.news = None;
            self.config.launcher.seen_version = env!("CARGO_PKG_VERSION").to_string();
        }
    }

    /// The ways into the game as tiles (three across, each with a line or three on what it is,
    /// all as tall as the tallest's words need; two across with their names alone in a narrow
    /// window), using the same saved settings and launch feedback as Play. A commander yet to
    /// finish a battle is led to the tutorial first: its tile comes first, in brass.
    fn quick_start(&mut self, ui: &mut Ui) {
        use deck::Mode;
        let ready = !self.game_running();
        let newcomer = self.newcomer();
        widgets::card_title(ui, "QUICK START");
        if newcomer {
            ui.label(RichText::new(t("New to Total Annihilation? Start with the tutorial: five short lessons.")).color(TEXT));
            ui.add_space(space::XS);
        }
        let tutorial = (Mode::Tutorial, n("TUTORIAL"), n("Learn the controls and practise commanding your army"), &["--skip-intro", "--open", "tutorial"][..]);
        let modes: Vec<_> = newcomer.then_some(tutorial).into_iter().chain([
            (Mode::Skirmish, n("SKIRMISH"), n("Choose a map and opponents for a new battle"), &["--skip-intro", "--open-skirmish"][..]),
            (Mode::Campaign, n("CAMPAIGN"), n("Choose an Arm or Core campaign mission"), &["--skip-intro", "--open-campaign"][..]),
            (Mode::Scenarios, n("SCENARIOS"), n("Battles set up in advance, each with a goal of its own"), &["--skip-intro", "--open", "scenarios"][..]),
            (Mode::Conquest, n("CONQUEST"), n("Take a galaxy, system by system, as your Commander rises"), &["--skip-intro", "--open", "conquest"][..]),
            (Mode::Multiplayer, n("MULTIPLAYER"), n("Host a battle or join one over the network"), &["--skip-intro", "--open", "multiplayer"][..]),
        ]).chain((!newcomer).then_some(tutorial)).collect();
        let width = ui.available_width();
        let full = width >= 560.0;
        let (columns, gap) = (if full { 3 } else { 2 }, 12.0);
        let across = ((width - gap * (columns - 1) as f32) / columns as f32).floor();
        // (Every tile as tall as the tallest's words need: what a longer translation says is
        // read whole, not cut short.)
        let tall = if full { modes.iter().map(|&(_, label, hint, _)| deck::mode_tile_height(ui, label, hint, across, 76.0)).fold(76.0, f32::max) } else { 56.0 };
        let size = vec2(across, tall);
        let rows = modes.len().div_ceil(columns);
        for (index, row) in modes.chunks(columns).enumerate() {
            let words = row.iter().map(|&(_, label, hint, _)| deck::mode_words_height(ui, label, full.then_some(hint), size)).fold(0.0, f32::max);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(mode, label, hint, args) in row {
                    let response = ui.add_enabled_ui(ready, |ui| deck::mode_tile(ui, mode, label, full.then_some(hint), size, words, newcomer && mode == Mode::Tutorial)).inner;
                    // (Its line is on the tile when there is room; else in its tooltip.)
                    let response = if full { response } else { response.hover_tip(t(hint)) };
                    if response.disabled_tip(t("The game is running. Close it to launch again.")).clicked() {
                        self.push(Action::PlayWith(args.iter().map(Into::into).collect()));
                    }
                }
            });
            // (The rows as far apart as the tiles in them; the page spaces what comes after.)
            if index + 1 < rows {
                ui.add_space(gap - ui.spacing().item_spacing.y);
            }
        }
    }

    fn settings_summary(&self) -> String {
        let g = &self.config.graphics;
        let mode = match g.window_mode {
            WindowMode::Windowed => t("windowed"),
            WindowMode::Borderless => t("borderless"),
            WindowMode::Fullscreen => t("fullscreen"),
        };
        let camera = match g.camera {
            CameraStyle::Modern => t("modern camera"),
            CameraStyle::Classic => t("classic camera"),
        };
        let settings = tf(
            "{width} × {height} {mode}  ·  {camera}  ·  unit limit {limit}",
            &[("width", &g.width), ("height", &g.height), ("mode", &mode), ("camera", &camera), ("limit", &self.config.gameplay.unit_limit)],
        );
        format!("{settings}  ·  {}", self.skins_summary())
    }

    /// The skins the armies wear: one for both, or yours and the enemy's.
    fn skins_summary(&self) -> String {
        let g = &self.config.graphics;
        let name = |id: &str| crate::pages::builtin_skin_name(id)
            .or_else(|| self.skins.catalog.entries.iter().find(|entry| entry.id == id).map(|entry| entry.name.clone()))
            .unwrap_or_else(|| id.to_string());
        if g.enemy_skin() == g.unit_skin {
            tf("{skin} skin", &[("skin", &name(&g.unit_skin))])
        } else {
            tf("{skin} skin, the enemy {enemy}", &[("skin", &name(&g.unit_skin)), ("enemy", &name(g.enemy_skin()))])
        }
    }

    /// The first start: what it found on this computer and how it set the game up.
    fn first_run_card(&mut self, ui: &mut Ui) {
        let Some(first) = &self.first_run else { return };
        let mut dismiss = false;
        let mut settings = false;
        let mut optimise = false;
        closable_card(ui, GREEN, |ui| {
            ui.horizontal(|ui| {
                widgets::status_mark(ui, Mark::Ok);
                ui.label(RichText::new(t("SET UP FOR THIS COMPUTER")).font(strong(13.0)).color(GREEN).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    dismiss = widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked();
                });
            });
            measured(ui, |ui| {
                let computer = first.computer.summary_in(|threads| tf("{n} threads", &[("n", &threads)]), |gb| tf("{gb} GB", &[("gb", &gb)]));
                if !computer.is_empty() {
                    wrapped(ui, &computer, TEXT);
                }
                let (w, h) = first.size;
                // ("HIGH" in a sentence: "High".)
                let level: String = t(first.level.label()).chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_lowercase().next().unwrap_or(c) }).collect();
                wrapped(ui, &tf("{level} graphics, {width} × {height}, full screen. They are yours to change in Settings.", &[("level", &level), ("width", &w), ("height", &h)]), TEXT);
                if let Some(language) = &first.language {
                    let words = if cfg!(windows) { tf("The menus are in {language}, as Windows is.", &[("language", language)]) }
                        else { tf("The menus are in {language}, this computer's language.", &[("language", language)]) };
                    wrapped(ui, &words, TEXT);
                }
            });
            ui.add_space(space::XS);
            (settings, optimise) = super::benchmark::first_run_buttons(ui);
        });
        gap(ui, space::XL);
        if settings {
            // (The graphics it set, which the card is about.)
            self.page = crate::app::Page::Settings;
            self.settings_view.open(ta_ui::settings::Category::Graphics);
        }
        if optimise {
            self.open_optimise();
        }
        if dismiss || settings || optimise {
            self.first_run = None;
        }
    }

    /// The banner's word on the state of things, what matters most first ([`Standing`]).
    fn standing(&self) -> Standing {
        if self.game_running() {
            Standing::Running
        } else if self.career_unreadable() {
            // (Whatever else, no game starts till the service record is put right.)
            Standing::Career
        } else if self.game.went_wrong() {
            Standing::WentWrong
        } else if self.load_order_broken() {
            Standing::LoadOrder
        } else {
            Standing::Ready
        }
    }

    /// The Mods page's LOAD ORDER, where mods that cannot be loaded together are put right.
    fn show_load_order(&mut self) {
        self.open_page(crate::app::Page::Mods);
        self.mods_tab = crate::app::ModsTab::LoadOrder;
    }

    /// The ways back in after the game went wrong, the most wanted first: the battle it was
    /// fighting, continued from the autosave written in that run, or watched up to the crash
    /// from the replay it kept; the game again without the mods that are on, with safe graphics
    /// or on the other graphics API, each for that start alone. (A start the launcher refused,
    /// the mods at odds, can go without them.)
    fn ways_back_in(&self) -> Vec<WayBack> {
        let mut ways = Vec::new();
        match &self.game {
            GameState::Exited { success: false, started, crash, api, .. } => {
                // (Written as that run played: on or after it started, a second's grace for the
                // clocks, and playable.)
                let saves = self.battles.save.iter().chain(&self.battles.older_saves);
                if let Some(save) = saves.filter(|r| r.autosave && r.playable).find(|r| r.when + std::time::Duration::from_secs(2) >= *started) {
                    ways.push(WayBack::Autosave(save.clone()));
                }
                let kept = crash.as_ref().and_then(|crash| crash.replay.as_ref());
                if let Some(replay) = kept.and_then(|path| self.battles.replay.iter().chain(&self.battles.older_replays).find(|r| r.path == *path)) {
                    ways.push(WayBack::Replay(replay.clone()));
                }
                if !self.config.mods.enabled.is_empty() {
                    ways.push(WayBack::WithoutMods);
                }
                ways.push(WayBack::SafeGraphics);
                if let Some(other) = crate::launch::GraphicsApi::other(*api) {
                    ways.push(WayBack::Api(other));
                }
            }
            GameState::Failed(_) if self.load_order_broken() => ways.push(WayBack::WithoutMods),
            _ => {}
        }
        ways
    }

    /// Whether the card below the banner offers ways back in ([`Self::ways_back_in`]).
    fn recovery_offered(&self) -> bool {
        !self.ways_back_in().is_empty()
    }

    /// The game failed to start, crashed, or stopped with an error: what happened (the game's own
    /// last error, when it said one), the ways back in ([`Self::ways_back_in`]), and its crash
    /// report and log for a report.
    fn launch_feedback(&mut self, ui: &mut Ui) {
        let (title, text, log, crash, error) = match &self.game {
            GameState::Failed(message) => (t("LAUNCH FAILED"), message.clone(), None, None, None),
            GameState::Exited { success: false, code, ran_for, log, crash, error, .. } => {
                let secs = ran_for.as_secs_f32();
                let length = if secs < 60.0 { seconds_in(secs, &ta_ui::i18n::language()) } else { battles::length(ran_for.as_secs()) };
                let text = match code {
                    Some(c) => tf("The game stopped after {time} with exit code {code}.", &[("time", &length), ("code", c)]),
                    // (A crash of a game the launcher followed but did not start, or that crashed
                    // while no launcher watched: its exit code is not known, only its report.)
                    None if crash.is_some() => t("The game stopped.").to_string(),
                    None => tf("The game stopped after {time}.", &[("time", &length)]),
                };
                (outcome_title(&self.game), text, log.clone(), crash.clone(), error.clone())
            }
            _ => return,
        };
        let ways = self.ways_back_in();
        let ready = !self.game_running();
        closable_card(ui, RED, |ui| {
            ui.horizontal(|ui| {
                widgets::status_mark(ui, Mark::Error);
                ui.label(RichText::new(title).font(strong(13.0)).color(RED).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Glyph::Close, true).hover_tip(t("Dismiss")).clicked() {
                        self.game = GameState::Idle;
                        ui.ctx().request_repaint();
                    }
                });
            });
            // What happened; the ways back in; then, apart, what to send with a report.
            measured(ui, |ui| {
                wrapped(ui, &text, TEXT);
                if let Some(crash) = &crash {
                    ui.add(egui::Label::new(RichText::new(&crash.message).font(mono(12.0)).color(STEEL)).wrap());
                } else if let Some(error) = &error {
                    // (What the game itself said of why, from its log.)
                    ui.add(egui::Label::new(RichText::new(error).font(mono(12.0)).color(STEEL)).wrap());
                }
            });
            if !ways.is_empty() {
                ui.add_space(space::XS);
                ui.label(caption("WAYS BACK IN"));
                let chosen = ui.add_enabled_ui(ready, |ui| ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    let mut chosen = None;
                    for way in &ways {
                        let (button, tip) = way.button();
                        if ui.add(button).hover_tip(tip).disabled_tip(t("The game is running. Close it to launch again.")).clicked() {
                            chosen = Some(way.clone());
                        }
                    }
                    chosen
                }).inner).inner;
                if let Some(way) = chosen {
                    self.take_way_back(way);
                }
                ui.add_space(space::M);
            } else {
                ui.add_space(space::XS);
            }
            if crash.is_some() {
                measured(ui, |ui| wrapped(ui, t("Its crash report has what is needed to look into it: please include it if you report the problem."), STEEL));
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                // (Mods that cannot be loaded together: where to put them right.)
                if crash.is_none() && self.load_order_broken()
                    && ui.add(ActionButton::secondary("LOAD ORDER")).hover_tip(t("The mods that are on, in the order they load: what is wrong is shown there, with what puts it right")).clicked()
                {
                    self.show_load_order();
                }
                if let Some(crash) = &crash {
                    if ui.add(ActionButton::secondary("OPEN CRASH REPORT")).clicked() {
                        self.push(Action::OpenPath(crash.report.clone()));
                    }
                    let log_line = log.as_ref().map_or(String::new(), |log| format!("\n{}", log.display()));
                    let details = format!("TA Reborn {}\n{}\n{}{log_line}", crate::version_label(), crash.message, crash.report.display());
                    if ui.add(ActionButton::secondary("COPY DETAILS")).hover_tip(t("The version and the crash, to paste into a report")).clicked() {
                        self.push(Action::Copy(details));
                    }
                }
                if let Some(log) = log
                    && ui.add(ActionButton::secondary("OPEN GAME LOG")).clicked()
                {
                    self.push(Action::OpenPath(log));
                }
                let issues = format!("{}/issues/new", crate::app::PROJECT_URL);
                if ui.add(ActionButton::secondary("REPORT A PROBLEM ↗")).hover_tip(t("Tell us what happened on the project's page (copy the details first)")).clicked() {
                    self.push(Action::OpenUrl(issues));
                }
            });
        });
        gap(ui, space::XL);
    }

    /// Recent saved games and replays, each a click away; the ways back into what the player was
    /// fighting; the folders they are in.
    fn battles_card(&mut self, ui: &mut Ui) {
        self.want_next_mission();
        let (save, replay) = (self.battles.save.clone(), self.battles.replay.clone());
        let (older_saves, older_replays) = (self.battles.older_saves.clone(), self.battles.older_replays.clone());
        let ready = !self.game_running();
        let folders = [
            (t("SAVES"), self.battles.saves_dir.clone()),
            (t("REPLAYS"), self.battles.replays_dir.clone()),
            (t("PICTURES"), self.battles.pictures_dir.clone()),
        ];
        widgets::card(ui, |ui| {
            widgets::card_title(ui, "YOUR BATTLES");
            let mut chosen = None;
            if save.is_none() && replay.is_none() {
                measured(ui, |ui| wrapped(ui, t("Your battles come here: single-player battles save themselves every five minutes, and every battle is recorded as a replay. Continue the last one, or watch it again, with one click."), STEEL));
            } else {
                let mods = &self.mods;
                if ui.available_width() < 660.0 {
                    if let Some(record) = record_slot(ui, t("RECENT SAVES"), save.as_ref(), &older_saves, t("CONTINUE"), "--load", ready, mods, None) { chosen = Some((record, "--load")); }
                    ui.add_space(space::M);
                    if let Some(record) = record_slot(ui, t("RECENT REPLAYS"), replay.as_ref(), &older_replays, t("WATCH"), "--replay", ready, mods, None) { chosen = Some((record, "--replay")); }
                } else {
                    let row = egui::Id::new("launcher_recent_slots");
                    widgets::columns(ui, 2, |columns| {
                        if let Some(record) = record_slot(&mut columns[0], t("RECENT SAVES"), save.as_ref(), &older_saves, t("CONTINUE"), "--load", ready, mods, Some(row)) {
                            chosen = Some((record, "--load"));
                        }
                        if let Some(record) = record_slot(&mut columns[1], t("RECENT REPLAYS"), replay.as_ref(), &older_replays, t("WATCH"), "--replay", ready, mods, Some(row)) {
                            chosen = Some((record, "--replay"));
                        }
                    });
                    // The taller of the two, for both next frame (once more now if it changed).
                    let ctx = ui.ctx();
                    let tallest = ["--load", "--replay"].iter().map(|flag| ctx.data(|d| d.get_temp::<f32>(row.with(flag))).unwrap_or(0.0)).fold(0.0, f32::max);
                    if ctx.data(|d| d.get_temp::<f32>(row)).is_none_or(|was| (was - tallest).abs() > 0.5) {
                        ctx.data_mut(|d| d.insert_temp(row, tallest));
                        ctx.request_repaint();
                    }
                }
            }
            if let Some((record, flag)) = chosen {
                self.open_battle(record, flag);
            }
            self.jump_back_in(ui, ready);
            // Their folders, quietly at the foot.
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.label(widgets::caption("OPEN"));
                for (label, dir) in &folders {
                    if ui.link(RichText::new(*label).font(strong(11.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.0))).hover_tip(dir.display().to_string()).clicked() {
                        self.push(Action::OpenFolder(dir.clone()));
                    }
                }
            });
        });
    }

    /// The ways back into what the player was fighting, each where it applies: REMATCH (the
    /// skirmish last set up, straight into battle), NEXT MISSION (the campaign's, from its
    /// briefing) and ALL SAVES AND REPLAYS (the game's own list of them, to load, watch or delete).
    fn jump_back_in(&mut self, ui: &mut Ui, ready: bool) {
        let (rematch, next) = (self.battles.rematch.clone(), self.battles.next_mission.clone());
        let records = self.battles.save.is_some() || self.battles.replay.is_some();
        if rematch.is_none() && next.is_none() && !records {
            return;
        }
        ui.add_space(space::S);
        let start = ui.add_enabled_ui(ready, |ui| ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let mut start: Option<Vec<String>> = None;
            let busy = t("The game is running. Close it to launch again.");
            if let Some(rematch) = &rematch {
                let tip = tf("{map} with {n} players, as you last set it up: straight into battle", &[("map", &rematch.map), ("n", &rematch.players)]);
                if ui.add(ActionButton::secondary("REMATCH")).hover_tip(tip).disabled_tip(busy).clicked() {
                    start = Some(["--skip-intro", "--rematch"].map(String::from).to_vec());
                }
                ui.label(RichText::new(&rematch.map).color(STEEL));
                ui.add_space(space::S);
            }
            if let Some(next) = &next {
                let which = tf("{campaign} · mission {n} of {total}", &[("campaign", &next.title), ("n", &(next.index + 1)), ("total", &next.missions)]);
                if ui.add(ActionButton::secondary("NEXT MISSION")).hover_tip(t("The briefing, then the mission")).disabled_tip(busy).clicked() {
                    start = Some(vec!["--skip-intro".into(), "--open-campaign".into(), "--mission".into(), format!("{}:{}", next.campaign, next.index)]);
                }
                ui.label(RichText::new(which).color(STEEL));
                ui.add_space(space::S);
            }
            if records && ui.add(ActionButton::secondary("ALL SAVES AND REPLAYS")).hover_tip(t("The game's own list of your saved games and replays: load, watch or delete them")).disabled_tip(busy).clicked() {
                start = Some(["--skip-intro", "--open", "records"].map(String::from).to_vec());
            }
            start
        }).inner).inner;
        if let Some(args) = start {
            self.push(Action::PlayWith(args.into_iter().map(Into::into).collect()));
        }
    }

    /// A battle chosen to continue or watch: opened at once when its mods are as they were (or it
    /// names none), else asked about first ([`LauncherApp::battle_dialog`]).
    pub(crate) fn open_battle(&mut self, record: Record, flag: &'static str) {
        if !self.battle_still_there(&record, flag) {
            return;
        }
        match battles::mod_check(&record, &self.mods).filter(battles::asks) {
            Some(check) => self.battle_prompt = Some(battles::BattlePrompt { record, flag, check }),
            None => self.push(Action::PlayWith(vec![flag.into(), record.path.into_os_string()])),
        }
    }

    /// Whether the battle's file is still where Your battles found it: one moved or deleted since
    /// is said so (the game would fail to open it), and the folders looked at again.
    fn battle_still_there(&mut self, record: &Record, flag: &str) -> bool {
        if record.path.is_file() {
            return true;
        }
        log::info!("{} is gone: the battles are looked at again", record.path.display());
        let save = flag == "--load";
        let text = if save { t("That saved game is no longer there: it was moved or deleted.") } else { t("That replay is no longer there: it was moved or deleted.") };
        self.notify(text, AMBER);
        self.battles.refresh();
        false
    }

    /// A battle made with other mods than those on: which, and how they stand (as the game says
    /// it); its mods turned on (and the others off) and it opened, a missing one got, or opened as
    /// it is, or not.
    pub(crate) fn battle_dialog(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.battle_prompt else { return };
        let save = prompt.flag == "--load";
        let lines = ta_ui::record_mods::lines(&prompt.check);
        let accent = if lines.iter().any(|l| l.tone == ta_ui::record_mods::Tone::Bad) { RED } else { AMBER };
        let missing: Option<String> = prompt.check.missing().next().map(|m| m.id.clone());
        let catalogue = missing.as_deref().and_then(crate::catalogue::get);
        let switch = prompt.check.switchable();
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 600.0);
        let mut choice = None;
        let response = ta_ui::panel::modal(ctx, "launcher_battle_mods", ta_ui::panel::Panel::new("MADE WITH OTHER MODS").exit(ta_ui::panel::Exit::Close).width(width).accent(accent), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(&prompt.record.title).font(strong(15.0)).color(TEXT_BRIGHT)).wrap());
            ta_ui::record_mods::show(ui, &lines, 8);
            ui.add_space(2.0);
            let why = if save {
                t("A saved game is played over from its start to where it was saved. With other mods its orders can build other units, or none: it may not come out as the battle you saved.")
            } else {
                t("A replay is its battle played over from the orders given in it. With other mods they can lead elsewhere: it may not show the battle it recorded.")
            };
            ui.add(egui::Label::new(RichText::new(why).color(TEXT)).wrap());
            ui.add_space(space::S);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                if switch {
                    let label = if save { n("USE ITS MODS AND CONTINUE") } else { n("USE ITS MODS AND WATCH") };
                    if ui.add(ActionButton::primary(label)).hover_tip(t("Turns its mods on, in its order, and the others off (map packs stay on)")).clicked() {
                        choice = Some(BattleChoice::Switch);
                    }
                }
                if let Some(id) = &missing {
                    let primary = !switch;
                    let (label, hover) = match catalogue {
                        Some(entry) if entry.file.is_some_and(|f| f.can_download()) && !self.offline => (n("GET IT"), t("Downloads and installs it from the catalogue; then continue the battle again")),
                        _ => (n("SHOW IN MODS"), t("Install it on the Mods page (its card says how, or from a file you have), then continue the battle again")),
                    };
                    let button = if primary { ActionButton::primary(label) } else { ActionButton::secondary(label) };
                    if ui.add(button).hover_tip(hover).clicked() {
                        choice = Some(BattleChoice::Get(id.clone()));
                    }
                }
                let anyway = if save { n("CONTINUE ANYWAY") } else { n("WATCH ANYWAY") };
                if ui.add(ActionButton::secondary(anyway)).hover_tip(t("Its orders are played over with the mods on now")).clicked() {
                    choice = Some(BattleChoice::Anyway);
                }
                if ui.add(ActionButton::secondary("CANCEL")).clicked() {
                    choice = Some(BattleChoice::Cancel);
                }
            });
        });
        if response.exit && choice.is_none() {
            choice = Some(BattleChoice::Cancel);
        }
        if let Some(choice) = choice {
            self.choose_for_battle(choice);
        }
    }

    /// What the player chose for the battle asked about: its mods turned on and it opened, a
    /// missing mod got (or its card shown), it opened as it is, or nothing.
    fn choose_for_battle(&mut self, choice: BattleChoice) {
        let Some(prompt) = self.battle_prompt.take() else { return };
        // (Gone while the question was up: said, and nothing changed for it.)
        if matches!(choice, BattleChoice::Switch | BattleChoice::Anyway) && !self.battle_still_there(&prompt.record, prompt.flag) {
            return;
        }
        let args = |anyway: bool| {
            let mut args = vec![prompt.flag.into(), prompt.record.path.clone().into_os_string()];
            if anyway { args.push("--anyway".into()); }
            args
        };
        match choice {
            BattleChoice::Switch => {
                // (The mods kept on, translations and map packs, only with what they depend on.)
                let order = prompt.check.load_order(|id| self.mods.ties(id));
                log::info!("{}: its mods turned on ({order:?})", prompt.record.path.display());
                self.order_before_play = Some(std::mem::replace(&mut self.config.mods.enabled, order));
                self.mods.refresh(&self.config.mods.enabled);
                self.push(Action::PlayWith(args(false)));
            }
            BattleChoice::Get(id) => {
                if self.show_wanted_mod(&id)
                    && let Some(entry) = crate::catalogue::get(&id).filter(|e| e.file.is_some_and(|f| f.can_download()))
                {
                    self.push(Action::GetMod(entry.id));
                }
            }
            BattleChoice::Anyway => self.push(Action::PlayWith(args(true))),
            BattleChoice::Cancel => {}
        }
    }

    /// The install's details, `spare` taller than its contents (its buttons at the foot);
    /// returns the contents' height.
    fn install_card(&mut self, ui: &mut Ui, install: &TaInstall, spare: f32) -> f32 {
        let spare = spare.max(0.0);
        widgets::card(ui, |ui| {
            widgets::card_title(ui, "ORIGINAL GAME");
            field(ui, ta_ui::i18n::n("LOCATION"), |ui| {
                path_label(ui, &install.root, TEXT_BRIGHT);
            });
            field(ui, ta_ui::i18n::n("DETECTED VIA"), |ui| {
                wrapped(ui, t(detect::source_label(install.source)), TEXT);
            });
            field(ui, ta_ui::i18n::n("EDITION"), |ui| {
                wrapped(ui, t(detect::edition_name(&install.content)), TEXT);
            });
            // TA's version (the 3.1 patch's), and the store it came from (GOG's or Steam's): the
            // store's build number reads as debug output, so it is kept for a look on hover.
            if install.content.patch_3_1 || install.store.name().is_some() {
                field(ui, ta_ui::i18n::n("VERSION"), |ui| {
                    let version = if install.content.patch_3_1 { "3.1" } else { "—" };
                    let shown = match install.store.name() {
                        Some(store) => format!("{version} · {store}"),
                        None => version.to_string(),
                    };
                    let row = wrapped(ui, &shown, TEXT);
                    if let (Some(store), Some(build)) = (install.store.name(), &install.build) {
                        row.hover_tip(tf("{store} build {build}", &[("store", &store), ("build", build)]));
                    }
                });
            }
            ui.add_space(space::M + spare);
            ui.horizontal_wrapped(|ui| {
                if ui.add(ActionButton::secondary("OPEN FOLDER")).clicked() {
                    self.push(Action::OpenPath(install.root.clone()));
                }
                if ui.add(ActionButton::secondary("CHANGE…")).hover_tip(t("Use a different install folder")).clicked() {
                    self.push(Action::BrowseInstall);
                }
                if ui.add(ActionButton::secondary("RESCAN")).hover_tip(t("Look for the game again (F5)")).clicked() {
                    self.push(Action::Rescan);
                }
                if install.source == InstallSource::Explicit
                    && ui.add(ActionButton::secondary("AUTO-DETECT")).hover_tip(t("Forget the chosen folder and detect the install automatically")).clicked()
                {
                    self.push(Action::UseAutoDetect);
                }
            });
            self.browse_error_note(ui);
            ui.min_rect().height() - spare
        })
        .inner
    }

    // ---- Not found / invalid ---------------------------------------------------------------

    fn setup_page(&mut self, ui: &mut Ui) {
        let invalid = match &self.detection.result {
            Err(InstallError::Invalid { path, missing }) => Some((path.clone(), missing.clone())),
            _ => None,
        };
        let suggestion = self.detection.suggestion.as_ref().map(|s| (s.root.clone(), s.source));
        widgets::card_accent(ui, Some(RED), |ui| {
            let compact = ui.available_width() < 700.0;
            let stacked = ui.available_width() < 620.0;
            ui.with_layout(if stacked { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Center) }, |ui| {
                ui.vertical(|ui| {
                    if !stacked { ui.set_max_width((ui.available_width() - if compact { 240.0 } else { 300.0 }).clamp(280.0, MEASURE)); }
                    match &invalid {
                        None => not_found_text(ui),
                        Some((path, missing)) => invalid_folder_text(ui, path, missing, suggestion.as_ref()),
                    }
                });
                if !stacked {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::play_button(ui, PlayState::Unavailable, compact).hover_tip(t("Play becomes available once the original game has been found."));
                    });
                }
            });
            ui.add_space(space::L);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                match (&invalid, &suggestion) {
                    // The configured folder broke, but another install exists: one click fixes it.
                    (Some(_), Some(_)) => {
                        if ui.add(ActionButton::primary("USE DETECTED INSTALL")).clicked() {
                            self.push(Action::UseAutoDetect);
                        }
                        if ui.add(ActionButton::secondary("BROWSE FOR ANOTHER FOLDER…")).clicked() {
                            self.push(Action::BrowseInstall);
                        }
                    }
                    // The configured folder broke and nothing else was found.
                    (Some(_), None) => {
                        if ui.add(ActionButton::primary("BROWSE FOR THE GAME FOLDER…")).clicked() {
                            self.push(Action::BrowseInstall);
                        }
                        self.store_buttons(ui, false);
                        if ui.add(ActionButton::secondary("FORGET THIS FOLDER")).hover_tip(t("Go back to automatic detection")).clicked() {
                            self.push(Action::UseAutoDetect);
                        }
                    }
                    // Nothing found: the game from either store, or a folder already installed.
                    (None, _) => {
                        self.store_buttons(ui, true);
                        if ui.add(ActionButton::secondary("BROWSE FOR EXISTING INSTALL…")).clicked() {
                            self.push(Action::BrowseInstall);
                        }
                    }
                }
                if ui.add(ActionButton::secondary("RESCAN")).hover_tip(t("Look for the game again (F5)")).clicked() {
                    self.push(Action::Rescan);
                }
            });
            ui.add_space(space::S);
            wrapped(ui, t("Or drop the game's folder on this window."), STEEL_DIM);
            self.browse_error_note(ui);
        });

        if invalid.is_some() && suggestion.is_some() {
            return;
        }
        gap(ui, space::XXL);
        let steps = [
            ("01", n("GET THE GAME"), n("Total Annihilation: Commander Pack, from GOG.com or Steam: the base game plus The Core Contingency and Battle Tactics.")),
            ("02", n("INSTALL IT"), n("With GOG Galaxy, GOG's offline installer or Steam, into any folder. Already yours? Open it in your store's app:")),
            ("03", n("RESCAN & PLAY"), n("The launcher finds the install by itself. Nothing is copied or modified — the data is read in place.")),
        ];
        // (The second step's own buttons: the game in GOG Galaxy or in Steam's library. Side by
        // side, the steps are as tall as the tallest was last frame.)
        let mut open = None;
        let tallest_id = egui::Id::new("launcher_setup_steps_tallest");
        let side_by_side = ui.available_width() >= 720.0;
        let least = if side_by_side { ui.ctx().data(|d| d.get_temp::<f32>(tallest_id)).unwrap_or(108.0) } else { 108.0 };
        let mut tallest: f32 = 0.0;
        let mut step = |ui: &mut Ui, (number, title, text): (&str, &str, &str)| {
            let height = step_card(ui, number, title, text, least, |ui| {
                if number != "02" {
                    return;
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(ActionButton::secondary("GOG GALAXY")).hover_tip(t("Shows the game in GOG Galaxy, where you can install it if you own it")).clicked() {
                        open = Some(Action::OpenGalaxy);
                    }
                    if ui.add(ActionButton::secondary("STEAM")).hover_tip(t("Shows the game in your Steam library, where you can install it if you own it")).clicked() {
                        open = Some(Action::OpenSteam);
                    }
                });
            });
            tallest = tallest.max(height);
        };
        if !side_by_side {
            for s in steps {
                step(ui, s);
                ui.add_space(space::M);
            }
        } else {
            widgets::columns(ui, 3, |columns| {
                for (column, s) in columns.iter_mut().zip(steps) { step(column, s); }
            });
        }
        if side_by_side && (tallest - least).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(tallest_id, tallest));
            ui.ctx().request_repaint();
        }
        if let Some(action) = open {
            self.push(action);
        }

        if let Err(InstallError::NotFound { searched }) = &self.detection.result {
            gap(ui, space::XL);
            let searched = searched.clone();
            widgets::card(ui, |ui| {
                egui::CollapsingHeader::new(RichText::new(tf("SEARCHED {n} LOCATIONS", &[("n", &searched.len())])).font(strong(11.5)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(1.6)))
                    .id_salt("searched_locations")
                    .show(ui, |ui| {
                        for path in &searched {
                            path_label(ui, path, STEEL);
                        }
                    });
            });
        }
    }

    /// The game's pages in both its stores, GOG.com's and Steam's (gold when it is the way on).
    fn store_buttons(&mut self, ui: &mut Ui, first: bool) {
        for (label, url) in [(n("GET IT ON GOG"), install::GOG_STORE_URL), (n("GET IT ON STEAM"), install::STEAM_STORE_URL)] {
            let button = if first { ActionButton::primary(label) } else { ActionButton::secondary(label) };
            if ui.add(button).hover_tip(url).clicked() {
                self.push(Action::OpenUrl(url.into()));
            }
        }
    }

    /// Explains why the last folder picked (or dropped) is not the game's.
    fn browse_error_note(&mut self, ui: &mut Ui) {
        let Some((path, missing)) = &self.browse_error else { return };
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            widgets::status_mark(ui, Mark::Error);
            wrapped(ui, &tf("{path} is not a Total Annihilation folder (missing {files}).", &[("path", &path.display()), ("files", &missing.join(", "))]), RED);
        });
        wrapped(ui, t(r"Pick the folder that contains totala1.hpi, such as C:\GOG Games\Total Annihilation, or Total Annihilation in Steam's steamapps\common folder."), STEEL);
    }
}

fn not_found_text(ui: &mut Ui) {
    widgets::pill(ui, "ORIGINAL GAME NOT FOUND", RED);
    ui.add_space(4.0);
    widgets::fitted_title(ui, t("TOTAL ANNIHILATION REQUIRED"), 38.0, TEXT_BRIGHT);
    ui.add_space(2.0);
    paragraph(
        ui,
        "TA Reborn is a new engine for Total Annihilation. It ships none of the original game's \
         content — no units, maps, artwork, sound or music — and plays the data files of your own copy, \
         read in place from its install folder.",
    );
    ui.add_space(2.0);
    paragraph(ui, "Get Total Annihilation: Commander Pack from GOG or Steam (it includes both expansions), install it, then press Rescan. Already installed elsewhere? Browse for the folder.");
}

/// Explains that the configured folder is unusable, and shows the detected install if any.
fn invalid_folder_text(ui: &mut Ui, path: &Path, missing: &[String], suggestion: Option<&(PathBuf, InstallSource)>) {
    widgets::pill(ui, "GAME FOLDER INVALID", RED);
    ui.add_space(4.0);
    widgets::fitted_title(ui, t("GAME FOLDER NOT USABLE"), 38.0, TEXT_BRIGHT);
    ui.add_space(2.0);
    paragraph(
        ui,
        "The folder in your settings no longer contains Total Annihilation's data files — it may have been \
         moved or uninstalled.",
    );
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        widgets::status_mark(ui, Mark::Error);
        ui.vertical(|ui| {
            path_label(ui, path, TEXT_BRIGHT);
            ui.label(RichText::new(tf("Missing {files}", &[("files", &missing.join(", "))])).color(RED));
        });
    });
    if let Some((root, source)) = suggestion {
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            widgets::status_mark(ui, Mark::Ok);
            ui.vertical(|ui| {
                path_label(ui, root, TEXT_BRIGHT);
                ui.label(RichText::new(tf("Valid install detected · {source}", &[("source", &t(detect::source_label(*source)))])).color(GREEN));
            });
        });
    }
}

/// What the install holds, at least `height` tall; returns the contents' height.
fn content_card(ui: &mut Ui, content: &Content, height: f32) -> f32 {
    widgets::card(ui, |ui| {
        let top = ui.cursor().min.y;
        ui.set_min_height(height);
        widgets::card_title(ui, "DETECTED CONTENT");
        ui.spacing_mut().item_spacing.y = 5.0;
        let items = detect::content_items(content);
        let label = |text: &str, present: bool| RichText::new(text).color(if present { TEXT_BRIGHT } else { STEEL });
        let files = |text: &str| RichText::new(text).font(mono(11.5)).color(STEEL_DIM);
        // The file names are a detail: show them only if every row has room for them.
        let spacing = ui.spacing().item_spacing.x;
        let show_files = items.iter().all(|item| {
            let needed = 18.0 + widgets::galley(ui, label(t(item.label), true)).size().x + widgets::galley(ui, files(item.files)).size().x + 3.0 * spacing + 12.0;
            needed <= ui.available_width()
        });
        for item in items {
            ui.horizontal(|ui| {
                // (Its words say whether it is there to a screen reader, not the mark's colour:
                // "Battle Tactics: not found".)
                widgets::status_mark_named(ui, if item.present { Mark::Ok } else { Mark::Absent }, None);
                let said = if item.present { tf("{content}: found", &[("content", &t(item.label))]) } else { tf("{content}: not found", &[("content", &t(item.label))]) };
                ui.label(label(t(item.label), item.present)).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &said));
                if show_files {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(files(item.files));
                    });
                }
            })
            .response
            .hover_tip(item.files);
        }
        // (Where the rows end, whatever the height set above.)
        ui.cursor().min.y - ui.spacing().item_spacing.y - top
    })
    .inner
}

/// The banner's word on the state of things, what matters most first: the game running, a
/// service record that cannot be read (no game starts till it is put right), the last game gone
/// wrong, mods that cannot be loaded together, or all well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Running,
    Career,
    WentWrong,
    LoadOrder,
    Ready,
}

/// A way back in after the game went wrong ([`LauncherApp::ways_back_in`]).
#[derive(Clone, Debug, PartialEq)]
enum WayBack {
    /// The battle continued from the autosave written in the run that went wrong.
    Autosave(Record),
    /// The battle's replay, kept as the game crashed: watched up to the crash.
    Replay(Record),
    /// The game again without the mods that are on (`--no-mods`), for that start.
    WithoutMods,
    /// The game again in a window at the Low level (`--safe-graphics`), for that start.
    SafeGraphics,
    /// The game again on the other graphics API, for that start.
    Api(crate::launch::GraphicsApi),
}

impl WayBack {
    /// Its button (the battle's continued from the autosave in brass: the way most wanted), and
    /// what it does.
    fn button(&self) -> (ActionButton<'static>, String) {
        use crate::launch::GraphicsApi;
        match self {
            WayBack::Autosave(record) => (ActionButton::primary("CONTINUE FROM AUTOSAVE"), tf("The battle as it was autosaved, {time} into it", &[("time", &battles::length(record.length))])),
            WayBack::Replay(_) => (ActionButton::secondary("WATCH TO THE CRASH"), t("The battle's replay, kept as the game crashed: it plays up to the crash").to_string()),
            WayBack::WithoutMods => (ActionButton::secondary("TRY WITHOUT MODS"), t("Starts the game once without the mods that are on: they stay on for the next start").to_string()),
            WayBack::SafeGraphics => (ActionButton::secondary("SAFE GRAPHICS"), t("Starts the game once in a window, at the Low graphics level, without ray tracing and with vsync: your settings stay as they are").to_string()),
            WayBack::Api(GraphicsApi::Direct3d12) => (ActionButton::secondary("TRY DIRECT3D 12"), t("Starts the game once drawing with Direct3D 12 rather than Vulkan: a graphics driver that fails with one may not with the other").to_string()),
            WayBack::Api(GraphicsApi::Vulkan) => (ActionButton::secondary("TRY VULKAN"), t("Starts the game once drawing with Vulkan rather than Direct3D 12: a graphics driver that fails with one may not with the other").to_string()),
        }
    }
}

impl LauncherApp {
    /// A way back in taken: the battle opened as YOUR BATTLES opens it (its mods asked about), or
    /// the game started again for that start as it says.
    fn take_way_back(&mut self, way: WayBack) {
        match way {
            WayBack::Autosave(record) => self.open_battle(record, "--load"),
            WayBack::Replay(record) => self.open_battle(record, "--replay"),
            WayBack::WithoutMods => self.push(Action::PlayWith(vec!["--no-mods".into()])),
            WayBack::SafeGraphics => self.push(Action::PlayWith(vec!["--safe-graphics".into()])),
            WayBack::Api(api) => self.push(Action::PlayOn(api)),
        }
    }
}

/// What the last game came to, as the Play page heads it: crashed, did not get going, or stopped
/// with an error.
fn outcome_title(game: &GameState) -> &'static str {
    match game {
        GameState::Exited { crash: Some(_), .. } => t("THE GAME CRASHED"),
        _ if launch_failed(game) => t("LAUNCH FAILED"),
        _ => t("THE GAME STOPPED"),
    }
}

/// No game got going: it failed to start, was not let start (the settings unsaved, the mods at
/// odds), or stopped at once without crashing. The Play page says LAUNCH FAILED.
fn launch_failed(game: &GameState) -> bool {
    match game {
        GameState::Failed(_) => true,
        GameState::Exited { success: false, crash: None, ran_for, .. } => ran_for.as_secs_f32() < FAILED_START,
        _ => false,
    }
}

/// A step of getting the game, at least `least` points tall (its contents', returned).
fn step_card(ui: &mut Ui, number: &str, title: &str, text: &str, least: f32, more: impl FnOnce(&mut Ui)) -> f32 {
    widgets::card(ui, |ui| {
        let top = ui.cursor().top();
        ui.set_min_height(least);
        ui.horizontal(|ui| {
            ui.label(RichText::new(number).font(display(30.0)).color(AMBER));
            ui.add_space(4.0);
            ui.label(RichText::new(t(title)).font(strong(14.0)).color(TEXT_BRIGHT).extra_letter_spacing(ta_ui::i18n::tracking(1.4)));
        });
        ui.add(egui::Label::new(RichText::new(t(text)).color(STEEL)).wrap());
        more(ui);
        ui.cursor().top() - top
    })
    .inner
}

/// A saved game or replay in a well. The newest is selected initially; a compact chooser
/// offers recent alternatives and keeps the deliberate choice until its file disappears.
/// Side by side in a `row`, the slots are as tall as the tallest of them, their buttons level
/// at the foot.
#[allow(clippy::too_many_arguments)]
fn record_slot(ui: &mut Ui, heading: &str, latest: Option<&Record>, older: &[Record], button: &str, flag: &str, ready: bool, mods: &crate::modlist::ModList, row: Option<egui::Id>) -> Option<Record> {
    let mut pressed = None;
    let records: Vec<_> = latest.into_iter().chain(older.iter()).collect();
    // A profile owns its save/replay folder. Scope the choice to that folder, and keep it
    // independent of the responsive column layout so resizing never switches the battle.
    let id = egui::Id::new(("launcher_recent_battle", flag, latest.and_then(|r| r.path.parent())));
    let chosen = ui.ctx().data(|data| data.get_temp::<PathBuf>(id));
    let mut selected = selected_record(&records, chosen.as_deref());
    let frame = egui::Frame::new().fill(INSET).stroke(egui::Stroke::new(1.0, LINE)).corner_radius(egui::CornerRadius::same(3)).inner_margin(egui::Margin::symmetric(14, 12));
    // How much shorter than the row's tallest this slot was last frame: room left above its button.
    let spare = row.map_or(0.0, |row| ui.ctx().data(|d| {
        (d.get_temp::<f32>(row).unwrap_or(0.0) - d.get_temp::<f32>(row.with(flag)).unwrap_or(f32::INFINITY)).max(0.0)
    }));
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height(62.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        let top = ui.min_rect().top();
        let heading = ui.label(caption(heading));
        if let Some(index) = selected {
            if records.len() > 1 {
                let width = ui.available_width();
                let chooser = egui::ComboBox::from_id_salt(("recent_record", flag)).width(width).truncate()
                    .height((ui.ctx().content_rect().height() * 0.65).clamp(100.0, 360.0))
                    .selected_text(RichText::new(&records[index].title).font(strong(15.0)).color(TEXT_BRIGHT))
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        for (index, record) in records.iter().enumerate() {
                            let details = record_details(record);
                            let label = format!("{}\n{}", record.title, details);
                            if ui.selectable_label(selected == Some(index), label).hover_tip(record.path.display().to_string()).clicked() {
                                selected = Some(index);
                                ui.ctx().data_mut(|data| data.insert_temp(id, record.path.clone()));
                            }
                        }
                    }).response;
                // (Reached with the keys, it comes into sight; a screen reader names it by its
                // slot's heading.)
                widgets::reveal_focus(ui, &chooser);
                chooser.labelled_by(heading.id).hover_tip(t("Choose a recent battle"));
            } else {
                ui.add(egui::Label::new(RichText::new(&records[index].title).font(strong(15.0)).color(TEXT_BRIGHT)).truncate())
                    .hover_tip(records[index].path.display().to_string());
            }
            // Resolve after the chooser so Continue/Watch can never launch the previous
            // selection in the same frame as a keyboard or pointer choice.
            let record = records[selected.unwrap_or(index)];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(format!("{}  ·  {}", battles::length(record.length), battles::age(record.when))).color(STEEL));
                if record.autosave { widgets::tag(ui, "AUTOSAVE", STEEL); }
                if !record.current {
                    widgets::tag(ui, "EARLIER VERSION", AMBER);
                }
            });
            if !record.playable {
                slot_warning(ui, t("Made by an earlier version of the game: it no longer plays"));
            } else if !record.current {
                // (A replay of another version is watched as the game says: approximately.)
                slot_warning(ui, t(OLDER_REPLAY));
            } else if let Some(line) = battles::mod_check(record, mods).and_then(|check| mods_line(&check)) {
                // Its mods: which, when they are as they were; else what is not.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let fine = line.tone == ta_ui::record_mods::Tone::Fine;
                    if !fine {
                        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                        ui.painter().add(metal::lamp(rect.center(), 3.5, line.tone.color(), 1.0));
                    }
                    ui.add(egui::Label::new(RichText::new(&line.text).color(if fine { STEEL_DIM } else { line.tone.color() }).size(13.0)).truncate());
                });
            }
            ui.add_space(4.0 + spare);
            let response = ui.add_enabled(ready && record.playable, ActionButton::secondary(button).min_width(120.0).height(34.0));
            let response = if !ready {
                response.disabled_tip(t("The game is running"))
            } else if !record.playable {
                response.disabled_tip(t("Made by an earlier version of the game: it no longer plays"))
            } else if !record.current {
                response.hover_tip(t(OLDER_REPLAY))
            } else { response };
            if response.clicked() { pressed = Some(record.clone()); }
        } else {
            ui.label(RichText::new(t("None yet")).color(STEEL_DIM));
            ui.add_space(spare);
        }
        if let Some(row) = row {
            let natural = ui.min_rect().bottom() - top - spare;
            ui.ctx().data_mut(|d| d.insert_temp(row.with(flag), natural));
        }
    });
    pressed
}

/// What a slot says of its battle's mods: which, when they are as they were (map packs the
/// battle was made without aside); else the first that is not, and how many more.
fn mods_line(check: &ta_config::records::mods::ModCheck) -> Option<ta_ui::record_mods::Line> {
    ta_ui::record_mods::summary(check)
}

/// What the player chose in [`LauncherApp::battle_dialog`].
enum BattleChoice {
    Switch,
    Get(String),
    Anyway,
    Cancel,
}

fn selected_record(records: &[&Record], chosen: Option<&Path>) -> Option<usize> {
    chosen.and_then(|path| records.iter().position(|record| record.path == path))
        .or_else(|| records.iter().position(|record| record.playable))
        .or_else(|| (!records.is_empty()).then_some(0))
}

/// Seconds to a tenth as the language `code` writes them ("" English): "2.5 s", "2,5 s" with
/// the decimal comma of the languages that group thousands with a point or a space (as
/// `ta_ui::i18n::grouped` does), the unit translated.
fn seconds_in(secs: f32, code: &str) -> String {
    let tenths = format!("{:.1}", secs.max(0.0));
    let comma = matches!(code.split('-').next().unwrap_or(""), "de" | "es" | "fr" | "it" | "pl" | "pt" | "ru" | "tr" | "uk");
    tf("{seconds} s", &[("seconds", &if comma { tenths.replace('.', ",") } else { tenths })])
}

fn record_details(record: &Record) -> String {
    let mut details = format!("{}  ·  {}", battles::length(record.length), battles::age(record.when));
    if record.autosave { details.push_str(&format!("  ·  {}", t("AUTOSAVE"))); }
    if !record.current { details.push_str(&format!("  ·  {}", t("EARLIER VERSION"))); }
    details
}

/// A warning in a battle's slot, wrapped ragged on the right (the slot's justified layout would
/// spread a wrapped line's words across it).
fn slot_warning(ui: &mut Ui, text: &str) {
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.add(egui::Label::new(RichText::new(text).color(AMBER).size(13.0)).wrap());
    });
}

/// What the game says of a replay recorded by another version, as it plays it back.
const OLDER_REPLAY: &str = n("Recorded with different game data or an older engine. AI, physics and outcomes may differ.");

/// A gap of `step` after a part of the page, as it is seen: `step` less the spacing egui keeps
/// between any two widgets anyway.
pub(super) fn gap(ui: &mut Ui, step: f32) {
    ui.add_space((step - ui.spacing().item_spacing.y).max(0.0));
}

/// Where the plate that says where the banner's picture is from goes: its top right corner (it
/// stands on the upper pipe of the `banner`'s frame, a step in from the joint in the corner), and
/// how wide it may be.
fn nameplate_room(banner: Rect) -> (egui::Pos2, f32) {
    let corner = metal::pipe_frame_path(banner, HERO_PIPE).right_top();
    // (Half the joint, and the rim round it.)
    let joint = metal::pipe_frame_joint(HERO_PIPE) / 2.0 + 1.0;
    (pos2(corner.x - joint - space::M, corner.y - NAMEPLATE / 2.0), banner.width() * 0.46)
}

/// One of the banner's lines over its picture: outlined in black, as TA letters what stands on
/// the battlefield, so it reads over any of it; cut short with "…" where its room ends (its words
/// whole to a screen reader).
fn banner_line(ui: &mut Ui, text: RichText, colour: Color32) -> egui::Response {
    let words = text.text().to_owned();
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), (ui.available_width() - 2.0).max(1.0), egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(2.0, 2.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words));
    if ui.is_rect_visible(rect) {
        metal::outlined(ui.painter(), rect.min + vec2(1.0, 1.0), galley, colour);
    }
    response
}

/// One of the banner's lines that leads to a page, a link: the page's `icon` as the rail has it,
/// and the `words`, lettered as [`banner_line`] letters them; lit, and underlined, under the
/// pointer or the keyboard's focus.
fn banner_link(ui: &mut Ui, icon: widgets::NavIcon, words: &str) -> egui::Response {
    let galley = egui::WidgetText::from(RichText::new(words)).into_galley(ui, Some(egui::TextWrapMode::Truncate), (ui.available_width() - LINK_ICON - 2.0).max(1.0), egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(LINK_ICON + 2.0, 2.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, ui.is_enabled(), words));
    widgets::reveal_focus(ui, &response);
    if ui.is_rect_visible(rect) {
        let hot = ui.ctx().animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), 0.12);
        let painter = ui.painter();
        let mark = Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), vec2(16.0, 16.0));
        widgets::paint_nav_icon(painter, icon, mark.translate(vec2(0.8, 1.2)), Color32::from_black_alpha(170));
        widgets::paint_nav_icon(painter, icon, mark, STEEL.lerp_to_gamma(CREAM, 0.35).lerp_to_gamma(AMBER_BRIGHT, hot));
        let at = pos2(rect.left() + LINK_ICON + 1.0, rect.top() + 1.0);
        if hot > 0.01 {
            let (x, y) = (at.x..=at.x + galley.size().x * hot, at.y + galley.size().y - 1.0);
            painter.hline(x.clone(), y + 1.0, egui::Stroke::new(1.0, Color32::from_black_alpha(150)));
            painter.hline(x, y, egui::Stroke::new(1.0, AMBER.gamma_multiply(0.9)));
        }
        metal::outlined(painter, at, galley, TEXT.lerp_to_gamma(TEXT_BRIGHT, hot));
        widgets::focus_ring(ui, &response, rect);
    }
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Whether `words` fit whole in a [`banner_link`] laid out here.
fn link_fits(ui: &Ui, words: &str) -> bool {
    widgets::galley(ui, RichText::new(words)).size().x + LINK_ICON + 2.5 <= ui.available_width()
}

/// As many of the first parts of `whole` (`between` each two of them) as `fits`; the first of them
/// alone where even that is too much (the line then cuts it short).
fn whole_parts<'a>(whole: &'a str, between: &str, fits: impl Fn(&str) -> bool) -> &'a str {
    if fits(whole) {
        return whole;
    }
    let ends: Vec<usize> = whole.match_indices(between).map(|(at, _)| at).collect();
    ends.iter().rev().map(|&end| &whole[..end]).find(|words| fits(words)).unwrap_or_else(|| &whole[..ends.first().copied().unwrap_or(whole.len())])
}

/// The mods that are on in one line: how many, and those `names` first in their load order that
/// it `fits`, never one cut short.
fn mods_in_brief(names: &[&str], fits: impl Fn(&str) -> bool) -> String {
    let count = names.len();
    let all = if count == 1 { tf("1 mod on: {name}", &[("name", &names[0])]) } else { tf("{n} mods on: {names}", &[("n", &count), ("names", &crate::pages::listed(names))]) };
    if fits(&all) {
        return all;
    }
    let first = |shown: usize| tf("{n} mods on: {names} and {more} more", &[("n", &count), ("names", &names[..shown].join(", ")), ("more", &(count - shown))]);
    (1..count).map(first).take_while(|words| fits(words)).last()
        .unwrap_or_else(|| if count == 1 { t("1 mod on").to_string() } else { tf("{n} mods on", &[("n", &count)]) })
}

/// The mods' `names` in the order they load, one to a line and numbered; one after another where
/// they are too many for a tooltip.
fn load_order(names: &[&str]) -> String {
    if names.len() > 18 {
        return names.join(" → ");
    }
    names.iter().enumerate().map(|(at, name)| format!("{}. {name}", at + 1)).collect::<Vec<_>>().join("\n")
}

/// The strip of news's heading: the version the launcher was updated to.
fn news_heading(release: &crate::news::Release) -> RichText {
    RichText::new(tf("UPDATED TO v{version}", &[("version", &release.version)])).font(strong(13.0)).color(SKY).extra_letter_spacing(ta_ui::i18n::tracking(1.4))
}

/// What the strip of news says of `release`, `width` across, in two lines at the most (after its
/// `heading`, on the same line, when it is asked for): what of its summary fits them, cut at a
/// sentence or a clause. The changelog is in English: its words are shown in English, and a word
/// of the update in other languages.
fn news_words(ui: &Ui, release: &crate::news::Release, heading: bool, width: f32) -> std::sync::Arc<egui::Galley> {
    let summary = if ta_ui::i18n::language().is_empty() && !release.summary.is_empty() { release.summary.as_str() } else { t("TA Reborn has been updated. The changelog tells what is new in this version.") };
    let lay = |words: &str| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width.max(1.0);
        if heading {
            news_heading(release).append_to(&mut job, ui.style(), egui::FontSelection::Default, Align::Center);
        }
        let body = egui::TextFormat { valign: Align::Center, ..egui::TextFormat::simple(egui::TextStyle::Body.resolve(ui.style()), TEXT) };
        job.append(words, if heading { 12.0 } else { 0.0 }, body);
        ui.painter().layout_job(job)
    };
    lay(&crate::news::cut(summary, |words| lay(words).rows.len() <= 2))
}

/// A card flagged in `accent` that the player can put away with the cross in its heading: its
/// top joints plated in the colour as [`widgets::card_accent`] plates them, but no lamp in its
/// corner, where the cross stands (its heading's own mark or lamp says what it is).
pub(super) fn closable_card<R>(ui: &mut Ui, accent: Color32, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let card = widgets::card(ui, add_contents);
    let path = metal::pipe_frame_path(card.response.rect, CARD_PIPE);
    for corner in [path.left_top(), path.right_top()] {
        ui.painter().add(metal::accent_joint(corner, metal::pipe_frame_joint(CARD_PIPE), accent));
    }
    card
}

/// `add_contents` no wider than a reading measure ([`MEASURE`]), however wide the card.
pub(super) fn measured<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width().min(MEASURE));
        add_contents(ui)
    })
    .inner
}

/// A radar scope set into the hero: dark glass in a steel bezel, three rings, the beam turning
/// once in six seconds and the contacts it passes glowing after it.
fn radar(c: egui::Pos2, r: f32, time: f64) -> egui::Shape {
    use egui::{Shape, Stroke};
    let green = |a: u8| Color32::from_rgba_unmultiplied(110, 214, 92, a);
    let mut shapes = vec![
        Shape::circle_filled(c, r + 3.0, metal::STEEL_EDGE),
        Shape::circle_filled(c, r, Color32::from_rgb(7, 13, 9)),
    ];
    for k in 1..=3 {
        shapes.push(Shape::circle_stroke(c, r * k as f32 / 3.0, Stroke::new(1.0, green(if k == 3 { 46 } else { 30 }))));
    }
    shapes.push(Shape::line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], Stroke::new(1.0, green(20))));
    shapes.push(Shape::line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], Stroke::new(1.0, green(20))));
    let angle = (time / 6.0 % 1.0) as f32 * std::f32::consts::TAU;
    // The beam, with a fading wedge behind it.
    let steps = 24;
    for i in 0..steps {
        let a0 = angle - i as f32 * 0.05;
        let a1 = a0 - 0.05;
        let alpha = (64.0 * (1.0 - i as f32 / steps as f32)) as u8;
        let p0 = c + vec2(a0.cos(), a0.sin()) * r;
        let p1 = c + vec2(a1.cos(), a1.sin()) * r;
        shapes.push(Shape::convex_polygon(vec![c, p0, p1], green(alpha), Stroke::NONE));
    }
    shapes.push(Shape::line_segment([c, c + vec2(angle.cos(), angle.sin()) * r], Stroke::new(1.5, green(150))));
    // A few contacts, lit as the beam passes.
    for (k, (dx, dy)) in [(0.55f32, -0.35f32), (-0.4, 0.5), (0.2, 0.75), (-0.7, -0.2)].iter().enumerate() {
        let p = c + vec2(*dx, *dy) * r;
        let bearing = dy.atan2(*dx);
        let since = (angle - bearing).rem_euclid(std::f32::consts::TAU);
        let glow = (1.0 - since / 3.0).clamp(0.0, 1.0);
        if glow > 0.0 {
            shapes.push(Shape::circle_filled(p, 2.0 + (k % 2) as f32 * 0.8, green((190.0 * glow) as u8)));
        }
    }
    // The bezel's lit rim over the glass's edge.
    shapes.push(Shape::circle_stroke(c, r + 1.5, Stroke::new(1.0, metal::STEEL_SHADE)));
    Shape::Vec(shapes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// The mods kept on as a battle's mods are put back (translations) go off with the mod they
    /// depend on, where the battle's mods leave it off: else the load order would not resolve and
    /// the launcher would not start the game. With it among the battle's mods they stay on.
    #[test]
    fn a_mod_kept_on_goes_off_with_the_mod_it_depends_on() {
        let root = std::env::temp_dir().join(format!("ta_launcher_kept_mods_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // (A gameplay mod, another, and translations of the first that depend on it.)
        for (id, file, more) in [("gameplay", "units/tank.fbi", ""), ("other", "units/other.fbi", ""), ("translations", "lang/de.toml", "depends = [\"gameplay\"]\n")] {
            let folder = root.join("mods").join(id);
            std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.join(file), "[strings]\n").unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n{more}")).unwrap();
        }
        let config = root.join("config.toml");
        let mut seed = ta_config::Config::default();
        seed.mods.enabled = vec!["gameplay".into(), "translations".into()];
        seed.save_to(&config).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        assert!(matches!(app.mods.resolution, crate::modlist::Resolution::Ok(_)));
        let replay = |name: &str, mods: Vec<ta_config::records::RecordMod>| {
            let path = root.join("replays").join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"").unwrap();
            Record { path, title: name.into(), length: 60, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: Some(mods) }
        };
        let plays = |app: &mut LauncherApp| app.actions.drain(..).filter(|a| matches!(a, Action::PlayWith(_))).count();
        // Made without mods: asked; the gameplay mod goes off, and the translations with it, so
        // the load order resolves and the replay opens.
        app.open_battle(replay("plain.tarep", Vec::new()), "--replay");
        app.choose_for_battle(BattleChoice::Switch);
        assert!(app.config.mods.enabled.is_empty(), "{:?}", app.config.mods.enabled);
        assert!(matches!(app.mods.resolution, crate::modlist::Resolution::Ok(_)));
        assert_eq!(plays(&mut app), 1);
        // Made with the gameplay mod alone, another on as well: the translations stay on.
        app.config.mods.enabled = vec!["other".into(), "gameplay".into(), "translations".into()];
        app.mods.refresh(&app.config.mods.enabled);
        let gameplay = ta_config::records::RecordMod { id: "gameplay".into(), name: "gameplay".into(), version: "1".into(), digest: [4; 16] };
        app.open_battle(replay("with.tarep", vec![gameplay]), "--replay");
        app.choose_for_battle(BattleChoice::Switch);
        assert_eq!(app.config.mods.enabled, ["gameplay", "translations"]);
        assert!(matches!(app.mods.resolution, crate::modlist::Resolution::Ok(_)));
        assert_eq!(plays(&mut app), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A battle made with other mods than those on is asked about before the game starts: its
    /// mods turned on (map packs kept) and it opened, or opened as it is (the game asks nothing
    /// then), or a missing mod's card shown; one made with the mods on opens at once.
    #[test]
    fn a_battle_made_with_other_mods_is_asked_about_before_it_opens() {
        let root = std::env::temp_dir().join(format!("ta_launcher_battle_mods_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (id, version) in [("totalmayhem", "11.3.0"), ("map-pack-1f", "")] {
            std::fs::create_dir_all(root.join("mods").join(id).join("units")).unwrap();
            std::fs::write(root.join("mods").join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\n")).unwrap();
        }
        let config = root.join("config.toml");
        let mut seed = ta_config::Config::default();
        seed.mods.enabled = vec!["map-pack-1f".into()];
        seed.save_to(&config).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        let mayhem = ta_config::records::RecordMod { id: "totalmayhem".into(), name: "Total Mayhem".into(), version: "11.3.0".into(), digest: [1; 16] };
        let save = Record { path: root.join("saves/mayhem.tasav"), title: "With Mayhem".into(), length: 300, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: Some(vec![mayhem.clone()]) };
        // (The battle's file is there: one gone is not opened.)
        std::fs::create_dir_all(root.join("saves")).unwrap();
        std::fs::write(&save.path, b"").unwrap();
        let plays = |app: &mut LauncherApp| app.actions.drain(..).filter_map(|a| match a { Action::PlayWith(args) => Some(args), _ => None }).collect::<Vec<_>>();
        // Off: asked; its mods turned on (the map pack kept) and it opened.
        app.open_battle(save.clone(), "--load");
        assert!(app.battle_prompt.as_ref().is_some_and(|p| p.check.switchable()));
        assert!(plays(&mut app).is_empty(), "nothing starts before the player says");
        app.choose_for_battle(BattleChoice::Switch);
        assert_eq!(app.config.mods.enabled, ["totalmayhem", "map-pack-1f"]);
        assert_eq!(plays(&mut app), [vec![std::ffi::OsString::from("--load"), save.path.clone().into_os_string()]]);
        // On now (and a map pack it was made without): opened at once.
        app.open_battle(save.clone(), "--load");
        assert!(app.battle_prompt.is_none());
        assert_eq!(plays(&mut app).len(), 1);
        // Another version on: asked; opened as it is, the game told the player chose so.
        let mut newer = save.clone();
        newer.mods = Some(vec![ta_config::records::RecordMod { version: "11.2.0".into(), ..mayhem.clone() }]);
        app.open_battle(newer, "--replay");
        assert!(app.battle_prompt.as_ref().is_some_and(|p| !p.check.switchable()));
        app.choose_for_battle(BattleChoice::Anyway);
        assert_eq!(plays(&mut app)[0].last().map(|a| a.to_string_lossy().to_string()), Some("--anyway".into()));
        // Missing: its card on the Mods page.
        let mut missing = save.clone();
        missing.mods = Some(vec![ta_config::records::RecordMod { id: "escalation".into(), name: "TA: Escalation".into(), version: "Gold 10.2.0".into(), digest: [2; 16] }]);
        app.open_battle(missing, "--load");
        app.choose_for_battle(BattleChoice::Get("escalation".into()));
        assert_eq!((app.page, app.mod_library.selected.as_str(), app.mod_library.details_open), (crate::app::Page::Mods, "escalation", true));
        assert!(plays(&mut app).is_empty());
        // A record that names no mods (made before records did) opens as before.
        app.open_battle(Record { mods: None, ..save.clone() }, "--load");
        assert!(app.battle_prompt.is_none() && plays(&mut app).len() == 1);
        // Deleted while it was asked about: not handed to the game, whatever the answer.
        app.config.mods.enabled = vec!["map-pack-1f".into()];
        app.mods.refresh(&app.config.mods.enabled);
        for choice in [BattleChoice::Switch, BattleChoice::Anyway] {
            std::fs::write(&save.path, b"").unwrap();
            app.open_battle(save.clone(), "--load");
            assert!(app.battle_prompt.is_some());
            std::fs::remove_file(&save.path).unwrap();
            app.choose_for_battle(choice);
            assert!(app.battle_prompt.is_none() && plays(&mut app).is_empty());
        }
        assert_eq!(app.config.mods.enabled, ["map-pack-1f"], "its mods were not turned on for it");
        // And gone before it is chosen: nothing asked, nothing opened.
        app.open_battle(save, "--load");
        assert!(app.battle_prompt.is_none() && plays(&mut app).is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What a screen reader is told on the Play page: whether each part of the install is there,
    /// in words ("Battle Tactics: not found"), not by a mark's colour alone; the cards' titles;
    /// a slot's chooser of recent battles named by the slot's heading.
    #[test]
    fn the_play_pages_state_is_told_in_words() {
        use egui::accesskit::Role;
        let root = std::env::temp_dir().join(format!("ta_launcher_play_words_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        let recent = Record { path: root.join("saves/latest.tasav"), title: "Coast To Coast — 2 players".into(), length: 754, when: std::time::SystemTime::now(), autosave: true, playable: true, current: true, mods: None };
        app.battles.save = Some(recent.clone());
        app.battles.older_saves = vec![Record { path: root.join("saves/older.tasav"), ..recent }];
        ctx.enable_accesskit();
        let content = Content { base_game: true, campaigns: true, core_contingency: true, battle_tactics: false, patch_3_1: true, music: true, movies: false };
        let mut nodes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 1600.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                content_card(ui, &content, 0.0);
                app.battles_card(ui);
            });
            output.textures_delta.clear();
            nodes = output.platform_output.accesskit_update.expect("an accessibility tree").nodes;
        }
        let labels: Vec<&str> = nodes.iter().filter(|(_, node)| node.role() == Role::Label).filter_map(|(_, node)| node.value()).collect();
        for words in ["DETECTED CONTENT", "Base game: found", "Battle Tactics: not found", "Movies: not found", "YOUR BATTLES", "AUTOSAVE"] {
            assert!(labels.contains(&words), "{words:?} in {labels:?}");
        }
        assert!(!labels.contains(&"Not present") && !labels.contains(&"OK"), "the rows' marks say nothing their words do not: {labels:?}");
        let heading = nodes.iter().find(|(_, node)| node.role() == Role::Label && node.value() == Some("RECENT SAVES")).map(|(id, _)| *id).expect("the slot's heading");
        let chooser = nodes.iter().find(|(_, node)| node.role() == Role::ComboBox).map(|(_, node)| node).expect("the chooser");
        assert!(chooser.labelled_by().contains(&heading), "named by its heading");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    fn app_in(name: &str) -> (std::path::PathBuf, egui::Context, LauncherApp) {
        let root = std::env::temp_dir().join(format!("ta_launcher_play_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("saves")).unwrap();
        std::fs::create_dir_all(root.join("replays")).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        (root, ctx, app)
    }

    /// Presses the button (or link) called `name` as a screen reader would, in what `output` drew.
    fn press(output: &egui::FullOutput, name: &str) -> egui::RawInput {
        let nodes = &output.platform_output.accesskit_update.as_ref().expect("a tree").nodes;
        let target_node = nodes.iter().find(|(_, node)| node.label() == Some(name)).map(|(id, _)| *id).unwrap_or_else(|| panic!("no {name}"));
        let request = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node, data: None };
        egui::RawInput { events: vec![egui::Event::AccessKitActionRequest(request)], ..Default::default() }
    }

    /// The map of the day under the Play button is a button of its own: pressed, it asks for a
    /// quick battle on that map. Not while the game runs; and there is none before the day's map
    /// is known (no install, or no maps of TA Reborn's).
    #[test]
    fn the_map_of_the_day_is_pressed_for_a_battle_on_it() {
        let (root, ctx, mut app) = app_in("day_tile");
        ctx.enable_accesskit();
        let draw = |app: &mut LauncherApp, standing: Standing, input: egui::RawInput| {
            let mut output = ctx.run_ui(input, |ui| { app.hero_buttons(ui, standing, false, 270.0, false); });
            output.textures_delta.clear();
            output
        };
        draw(&mut app, Standing::Ready, Default::default());
        let output = draw(&mut app, Standing::Ready, Default::default());
        assert!(!texts_of(&output).iter().any(|(words, _)| words == "MAP OF THE DAY"));
        app.day.map = Some("Sapphire Reach".into());
        let output = draw(&mut app, Standing::Ready, Default::default());
        let texts = texts_of(&output);
        assert!(["MAP OF THE DAY", "Sapphire Reach"].iter().all(|wanted| texts.iter().any(|(words, _)| words == wanted)), "{texts:?}");
        draw(&mut app, Standing::Ready, press(&output, "MAP OF THE DAY · Sapphire Reach"));
        assert!(matches!(app.actions.drain(..).collect::<Vec<_>>().as_slice(), [Action::QuickBattle(map)] if map == "Sapphire Reach"));
        // (The game running, it is there, and held.)
        let output = draw(&mut app, Standing::Running, Default::default());
        let nodes = &output.platform_output.accesskit_update.as_ref().unwrap().nodes;
        let (_, tile) = nodes.iter().find(|(_, node)| node.label() == Some("MAP OF THE DAY · Sapphire Reach")).expect("the tile");
        assert!(tile.is_disabled());
        draw(&mut app, Standing::Running, press(&output, "MAP OF THE DAY · Sapphire Reach"));
        assert!(app.actions.is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The banner's lines lead where they say: what the game starts with to the settings, the mods
    /// that are on to their load order (with none on, to the library).
    #[test]
    fn the_banners_lines_open_their_pages() {
        let (root, ctx, mut app) = app_in("banner_links");
        std::fs::create_dir_all(root.join("mods/first")).unwrap();
        std::fs::write(root.join("mods/first/mod.toml"), "id = 'first'\nname = 'First Mod'\n").unwrap();
        ctx.enable_accesskit();
        let draw = |app: &mut LauncherApp, input: egui::RawInput| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 600.0))), ..input };
            let mut output = ctx.run_ui(input, |ui| app.hero_words(ui, Standing::Ready, 240.0, 620.0, PANEL));
            output.textures_delta.clear();
            output
        };
        let settings = app.settings_summary();
        let output = draw(&mut app, Default::default());
        draw(&mut app, press(&output, &settings));
        assert_eq!(app.page, crate::app::Page::Settings);
        app.page = crate::app::Page::Play;
        let output = draw(&mut app, Default::default());
        draw(&mut app, press(&output, "No mods enabled — original content only"));
        assert_eq!((app.page, app.mods_tab), (crate::app::Page::Mods, crate::app::ModsTab::Library));
        app.config.mods.enabled = vec!["first".into()];
        app.mods.refresh(&app.config.mods.enabled);
        app.page = crate::app::Page::Play;
        let output = draw(&mut app, Default::default());
        draw(&mut app, press(&output, "1 mod on: First Mod"));
        assert_eq!((app.page, app.mods_tab), (crate::app::Page::Mods, crate::app::ModsTab::LoadOrder));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The banner's picture drifts on the launcher's idle clock while the launcher is in use, a
    /// frame at a time and no more once it is still (nothing asks for the next); and it is held in
    /// a capture: every picture of the page alike, whenever it is taken.
    #[test]
    fn the_banners_picture_drifts_only_while_the_launcher_is_in_use() {
        let (root, ctx, mut app) = app_in("held");
        let picture = crate::hero::Picture::new(egui::ColorImage::filled([260, 100], Color32::GREEN), crate::hero::map_light).load(&ctx, "test");
        let id = picture.sharp.id();
        app.hero.shown = Some(crate::hero::Shown { map: "Moon Base".into(), source: crate::hero::Source::OfTheDay, picture, since: -10.0 });
        // (Where the picture's corner is, in the banner's first mesh of it.)
        let corner = |app: &mut LauncherApp, clock: f64| {
            app.ambient = clock;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { app.ready_hero(ui); });
            output.textures_delta.clear();
            output.shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == id => Some(mesh.vertices[0].uv),
                egui::Shape::Rect(rect) if rect.fill_texture_id() == id => rect.brush.as_ref().map(|brush| brush.uv.min),
                _ => None,
            }).expect("the picture")
        };
        let (first, later) = (corner(&mut app, 2.0), corner(&mut app, 30.0));
        assert!((first - later).length() > 0.005, "it drifts: {first:?} {later:?}");
        let next_frame = |app: &mut LauncherApp| {
            let mut delay = std::time::Duration::ZERO;
            for _ in 0..4 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| { app.ready_hero(ui); });
                output.textures_delta.clear();
                delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            }
            delay
        };
        assert!(next_frame(&mut app) <= std::time::Duration::from_millis(33));
        ta_ui::motion::set_still(&ctx, true);
        assert!(next_frame(&mut app) > std::time::Duration::from_secs(1), "a still launcher draws nothing more for it");
        ta_ui::motion::set_still(&ctx, false);
        app.capture = Some(crate::capture::Capture::new(root.join("x.png"), 10));
        assert_eq!(corner(&mut app, 2.0), corner(&mut app, 30.0), "held in a capture");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// After a crash, the ways back in, the battle first: continued from the autosave written as
    /// that game played (not an older one), or watched to the crash from the replay the game kept;
    /// then the game again without the mods that are on, with safe graphics, and (on Windows) on
    /// the other graphics API, each for that start. Each starts what it says. A start the
    /// launcher refused, the mods at odds, can go without them; others offer nothing.
    #[test]
    fn a_crash_offers_the_ways_back_in() {
        use crate::launch::{Crash, GraphicsApi};
        let (root, _ctx, mut app) = app_in("ways_back");
        let started = std::time::SystemTime::now() - std::time::Duration::from_secs(900);
        let record = |path: PathBuf, when: std::time::SystemTime, autosave: bool| {
            std::fs::write(&path, b"").unwrap();
            Record { path, title: "Coast To Coast — 2 players".into(), length: 600, when, autosave, playable: true, current: true, mods: None }
        };
        let autosave = record(root.join("saves/autosave.tasav"), started + std::time::Duration::from_secs(300), true);
        let replay = record(root.join("replays/crashed.tarep"), started + std::time::Duration::from_secs(600), false);
        app.battles.save = Some(autosave.clone());
        app.battles.replay = Some(replay.clone());
        app.config.mods.enabled = vec!["gone".into()];
        app.mods.refresh(&app.config.mods.enabled);
        let crashed = |api| GameState::Exited {
            code: Some(101), success: false, ran_for: std::time::Duration::from_secs(900), started, log: None,
            crash: Some(Crash { report: root.join("crash.txt"), message: "boom".into(), replay: Some(replay.path.clone()) }), error: None, api,
        };
        app.game = crashed(Some(GraphicsApi::Vulkan));
        let mut expected = vec![WayBack::Autosave(autosave.clone()), WayBack::Replay(replay.clone()), WayBack::WithoutMods, WayBack::SafeGraphics];
        if cfg!(windows) { expected.push(WayBack::Api(GraphicsApi::Direct3d12)); }
        assert_eq!(app.ways_back_in(), expected);
        assert!(app.recovery_offered());
        // Each starts what it says.
        let started_with = |app: &mut LauncherApp, way: WayBack| {
            app.take_way_back(way);
            app.actions.drain(..).map(|action| match action {
                Action::PlayWith(args) => args.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "),
                Action::PlayOn(api) => format!("{api:?}"),
                other => format!("{other:?}"),
            }).collect::<Vec<_>>()
        };
        assert_eq!(started_with(&mut app, WayBack::Autosave(autosave.clone())), [format!("--load {}", autosave.path.display())]);
        assert_eq!(started_with(&mut app, WayBack::Replay(replay.clone())), [format!("--replay {}", replay.path.display())]);
        assert_eq!(started_with(&mut app, WayBack::WithoutMods), ["--no-mods"]);
        assert_eq!(started_with(&mut app, WayBack::SafeGraphics), ["--safe-graphics"]);
        assert_eq!(started_with(&mut app, WayBack::Api(GraphicsApi::Direct3d12)), ["Direct3d12"]);
        // An autosave older than that game is another battle's; drawn with Direct3D 12, Vulkan is
        // the one to try.
        app.battles.save = Some(Record { when: started - std::time::Duration::from_secs(60), ..autosave });
        app.game = crashed(Some(GraphicsApi::Direct3d12));
        let ways = app.ways_back_in();
        assert!(!ways.iter().any(|way| matches!(way, WayBack::Autosave(_))), "{ways:?}");
        assert_eq!(ways.last() == Some(&WayBack::Api(GraphicsApi::Vulkan)), cfg!(windows));
        // A start refused for the mods: without them; another refusal: nothing to try.
        app.game = GameState::Failed("The mods that are on cannot be loaded together".into());
        assert_eq!(app.ways_back_in(), [WayBack::WithoutMods]);
        app.config.mods.enabled.clear();
        app.mods.refresh(&app.config.mods.enabled);
        app.game = GameState::Failed("Your settings could not be saved".into());
        assert!(app.ways_back_in().is_empty() && !app.recovery_offered());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// YOUR BATTLES gets the player back in, each way only where it applies: REMATCH with a
    /// skirmish kept, NEXT MISSION with a campaign under way, ALL SAVES AND REPLAYS with any; each
    /// starts the game where it says.
    #[test]
    fn your_battles_get_you_back_in() {
        use egui::accesskit::{Action as Ask, ActionRequest, NodeId, Role, TreeId};
        let (root, ctx, mut app) = app_in("back_in");
        ctx.enable_accesskit();
        let frame = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 1600.0))), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.battles_card(ui));
            output.textures_delta.clear();
            output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default()
        };
        let button = |nodes: &[(NodeId, egui::accesskit::Node)], name: &str| nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some(name)).map(|(id, _)| *id);
        let ways = ["REMATCH", "NEXT MISSION", "ALL SAVES AND REPLAYS"];
        let nodes = frame(&mut app, Vec::new());
        assert!(ways.iter().all(|way| button(&nodes, way).is_none()), "nothing to go back to");
        app.battles.rematch = Some(battles::Rematch { map: "Coast To Coast".into(), players: 3 });
        app.battles.next_mission = Some(battles::NextMission { campaign: "arm campaign".into(), title: "Arm Campaign".into(), index: 18, missions: 25 });
        app.battles.replay = Some(Record { path: root.join("replays/a.tarep"), title: "A".into(), length: 60, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: None });
        let mut nodes = frame(&mut app, Vec::new());
        for _ in 0..2 { nodes = frame(&mut app, Vec::new()); }
        for (way, args) in ways.iter().zip(["--skip-intro --rematch", "--skip-intro --open-campaign --mission arm campaign:18", "--skip-intro --open records"]) {
            let id = button(&nodes, way).unwrap_or_else(|| panic!("{way}"));
            frame(&mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ask::Click, target_tree: TreeId::ROOT, target_node: id, data: None })]);
            let started: Vec<String> = app.actions.drain(..).filter_map(|action| match action {
                Action::PlayWith(args) => Some(args.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")),
                _ => None,
            }).collect();
            assert_eq!(started, [args], "{way}");
            nodes = frame(&mut app, Vec::new());
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The banner says what wants seeing to, what matters most first: the game running, the
    /// service record, the last game gone wrong, mods that cannot load together, else all well.
    #[test]
    fn the_banner_stands_by_what_matters_most() {
        let (root, _ctx, mut app) = app_in("standing");
        assert_eq!(app.standing(), Standing::Ready);
        app.config.mods.enabled = vec!["gone".into()];
        app.mods.refresh(&app.config.mods.enabled);
        assert_eq!(app.standing(), Standing::LoadOrder);
        app.game = GameState::Failed("refused".into());
        assert_eq!(app.standing(), Standing::WentWrong, "the last game's end first");
        app.show("running");
        assert_eq!(app.standing(), Standing::Running);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// UPDATE NOW says that saved games this version continues will most likely not continue
    /// after the update; without such saves it says nothing of them.
    #[test]
    fn an_update_warns_of_the_saved_games_it_leaves_behind() {
        let (root, ctx, mut app) = app_in("update_saves");
        app.show("update");
        fn texts(shape: &egui::Shape, out: &mut String) {
            match shape {
                egui::Shape::Text(text) => { out.push_str(text.galley.text()); out.push('\n'); }
                egui::Shape::Vec(shapes) => for shape in shapes { texts(shape, out); },
                _ => {}
            }
        }
        let words = |app: &mut LauncherApp| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 1400.0))), ..Default::default() }, |ui| app.update_card(ui));
            output.textures_delta.clear();
            let mut out = String::new();
            for clipped in &output.shapes { texts(&clipped.shape, &mut out); }
            out
        };
        assert!(!words(&mut app).contains("will most likely not continue"), "no saves, no word of them");
        let save = Record { path: root.join("saves/battle.tasav"), title: "Battle".into(), length: 60, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: None };
        app.battles.save = Some(save.clone());
        assert!(app.saves_left_behind());
        assert!(words(&mut app).contains("will most likely not continue"));
        // (Saves an earlier version made are behind already: nothing left behind.)
        app.battles.save = Some(Record { playable: false, current: false, ..save });
        assert!(!app.saves_left_behind());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Seconds as the language writes them: a decimal comma where the language groups thousands
    /// with a point or a space, a point elsewhere.
    #[test]
    fn short_runs_are_timed_as_the_language_writes_numbers() {
        assert_eq!(seconds_in(2.46, ""), "2.5 s");
        assert_eq!(seconds_in(2.46, "de"), "2,5 s");
        assert_eq!(seconds_in(0.04, "pt-BR"), "0,0 s");
        assert_eq!(seconds_in(9.96, "ja"), "10.0 s");
    }

    /// A game that did not get going (it failed to start, was not let start, or stopped at once
    /// without crashing) is told as a launch that failed, on the banner too; a crash or a game
    /// that stopped later, as a game that went wrong.
    #[test]
    fn a_launch_that_failed_is_told_as_one() {
        let exited = |secs: u64, crash: bool| GameState::Exited {
            code: Some(1), success: false, ran_for: std::time::Duration::from_secs(secs), started: std::time::SystemTime::now(), log: None,
            crash: crash.then(|| crate::launch::Crash { report: PathBuf::from("crash.txt"), message: "boom".into(), replay: None }),
            error: None, api: None,
        };
        assert!(launch_failed(&GameState::Failed("ta-reborn.exe was not found".into())));
        assert!(launch_failed(&exited(2, false)));
        assert!(!launch_failed(&exited(2, true)), "a crash at once is a crash");
        assert!(!launch_failed(&exited(600, false)));
        assert!(!launch_failed(&GameState::Idle));
        // (Headed so, on the banner as on its card.)
        assert_eq!([outcome_title(&exited(2, false)), outcome_title(&exited(2, true)), outcome_title(&exited(600, false))], ["LAUNCH FAILED", "THE GAME CRASHED", "THE GAME STOPPED"]);
    }

    #[test]
    fn recent_battle_selection_survives_reordering_and_falls_back_for_missing_files() {
        let make = |name: &str| Record {
            path: PathBuf::from("profiles/commander/saves").join(name),
            title: "Same map — 2 players".into(), length: 120, when: std::time::SystemTime::UNIX_EPOCH,
            autosave: false, playable: true, current: true, mods: None,
        };
        let newest = make("newest.tasav");
        let older = make("older.tasav");
        let choices = [&newest, &older];
        assert_eq!(selected_record(&choices, None), Some(0));
        assert_eq!(selected_record(&choices, Some(&older.path)), Some(1));
        assert_eq!(selected_record(&[&older, &newest], Some(&older.path)), Some(0));
        assert_eq!(selected_record(&choices, Some(Path::new("profiles/another/saves/older.tasav"))), Some(0));
        assert_eq!(selected_record(&choices, Some(Path::new("deleted.tasav"))), Some(0));
        assert_eq!(selected_record(&[], Some(&older.path)), None);
    }

    #[test]
    fn compact_play_and_install_help_keep_content_inside_the_viewport() {
        compact_play_layout(false);
        // Exercise the bundled Linux/macOS faces even on Windows, where the
        // narrower system display font would otherwise hide layout regressions.
        compact_play_layout(true);
    }

    /// A gap between two parts of the page is its step as seen, whatever spacing egui keeps
    /// between widgets.
    #[test]
    fn a_gap_is_its_step_as_seen() {
        let ctx = egui::Context::default();
        for (spacing, step) in [(7.0, space::XL), (7.0, space::XXL), (0.0, space::XL)] {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                ui.spacing_mut().item_spacing.y = spacing;
                let (above, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                gap(ui, step);
                let (below, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                assert!((below.top() - above.bottom() - step).abs() < 0.01, "{step} with {spacing}: {above:?} {below:?}");
            });
            output.textures_delta.clear();
        }
    }

    /// The plate that says where the banner's picture is from stands on the frame's upper pipe, a
    /// step in from the joint in its corner, however wide the banner: over none of the words, and
    /// well above the Play button.
    #[test]
    fn the_pictures_plate_stands_on_the_frames_upper_pipe() {
        for (width, height) in [(420.0, 340.0), (700.0, 200.0), (1100.0, 260.0), (1600.0, 340.0)] {
            let banner = Rect::from_min_size(pos2(40.0, 30.0), vec2(width, height));
            let size = metal::pipe_frame_joint(HERO_PIPE) + 2.0;
            let path = metal::pipe_frame_path(banner, HERO_PIPE);
            let joint = Rect::from_center_size(path.right_top(), vec2(size, size));
            let (corner, room) = nameplate_room(banner);
            let plate = Rect::from_min_max(pos2(corner.x - room, corner.y), pos2(corner.x, corner.y + NAMEPLATE));
            assert!((joint.left() - plate.right() - space::M).abs() < 0.01, "{plate:?} against the joint {joint:?}");
            assert!((plate.center().y - path.top()).abs() < 0.01, "on the pipe");
            assert!(plate.width() < banner.width() / 2.0 && plate.bottom() < banner.top() + metal::pipe_inset(HERO_PIPE) + space::XL - space::S, "{plate:?}");
        }
    }

    /// The banner's lines are cut between their parts: as many settings as fit, whole; as many
    /// mods, first in their load order, never one cut short, and how many more there are. The
    /// whole order is in the tooltip, numbered, or in a run where there are too many mods.
    #[test]
    fn the_banners_lines_are_cut_between_their_parts() {
        let fits = |letters: usize| move |words: &str| words.chars().count() <= letters;
        let settings = "1920 × 1080 windowed  ·  modern camera  ·  unit limit 1500  ·  Classic skin";
        assert_eq!(whole_parts(settings, "  ·  ", fits(100)), settings);
        assert_eq!(whole_parts(settings, "  ·  ", fits(70)), "1920 × 1080 windowed  ·  modern camera  ·  unit limit 1500");
        assert_eq!(whole_parts(settings, "  ·  ", fits(45)), "1920 × 1080 windowed  ·  modern camera");
        assert_eq!(whole_parts(settings, "  ·  ", fits(10)), "1920 × 1080 windowed", "its first part, for the line to cut");
        assert_eq!(whole_parts("No parts at all", "  ·  ", fits(3)), "No parts at all");

        let mods = ["TA42 AI", "Total Mayhem", "Map Pack 1", "Reborn Skins"];
        assert_eq!(mods_in_brief(&mods, fits(100)), "4 mods on: TA42 AI, Total Mayhem, Map Pack 1 and Reborn Skins");
        assert_eq!(mods_in_brief(&mods, fits(55)), "4 mods on: TA42 AI, Total Mayhem, Map Pack 1 and 1 more");
        assert_eq!(mods_in_brief(&mods, fits(45)), "4 mods on: TA42 AI, Total Mayhem and 2 more");
        assert_eq!(mods_in_brief(&mods, fits(30)), "4 mods on: TA42 AI and 3 more");
        assert_eq!(mods_in_brief(&mods, fits(20)), "4 mods on", "no name rather than part of one");
        assert_eq!(mods_in_brief(&mods[..1], fits(30)), "1 mod on: TA42 AI");
        assert_eq!(mods_in_brief(&mods[..1], fits(10)), "1 mod on");

        assert_eq!(load_order(&mods), "1. TA42 AI\n2. Total Mayhem\n3. Map Pack 1\n4. Reborn Skins");
        let many: Vec<String> = (1..=30).map(|n| format!("Mod {n}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(load_order(&many).starts_with("Mod 1 → Mod 2 → ") && !load_order(&many).contains('\n'));
    }

    /// Every text drawn: its words, and where.
    fn texts_of(output: &egui::FullOutput) -> Vec<(String, Rect)> {
        fn gather(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(text) => out.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()))),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| gather(shape, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        output.shapes.iter().for_each(|clipped| gather(&clipped.shape, &mut out));
        out
    }

    /// The strip of news under the banner tells what is new in two lines at the most, whole words
    /// of it, however wide the window; the cross, or WHAT'S NEW, puts it away until the next
    /// version, and the strip draws up behind the banner.
    #[test]
    fn the_strip_of_news_is_two_lines_and_put_away() {
        let summary = "Far more can be given a key of your own, turning and moving the view among them, and buildings can be planned over trees, rocks and wrecks, which the constructor reclaims first. On a Mac, two fingers on the trackpad pan and pinch.";
        for (width, button) in [(420.0, 0), (640.0, 1), (864.0, 0), (1500.0, 1)] {
            let (root, ctx, mut app) = app_in(&format!("news_{width}"));
            ctx.enable_accesskit();
            app.config.gameplay.reduced_motion = true;
            app.news = Some(crate::news::Release { version: "9.9.9".into(), date: String::new(), summary: summary.into() });
            let banner = Rect::from_min_size(pos2(20.0, 20.0), vec2(width, 240.0));
            let frame = |app: &mut LauncherApp, events: Vec<egui::Event>| {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width + 40.0, 800.0))), events, ..Default::default() };
                let mut bottom = 0.0;
                ta_ui::motion::set_reduced(&ctx, true);
                let mut output = ctx.run_ui(input, |ui| {
                    ui.allocate_rect(banner, Sense::hover());
                    app.news_strip(ui, banner);
                    bottom = ui.min_rect().bottom();
                });
                output.textures_delta.clear();
                (output, bottom)
            };
            frame(&mut app, Vec::new());
            let (output, bottom) = frame(&mut app, Vec::new());
            let texts = texts_of(&output);
            let (words, at) = texts.iter().find(|(words, _)| words.contains("Far more")).unwrap_or_else(|| panic!("{width}: {texts:?}"));
            let told = &words[words.find("Far more").unwrap()..];
            let kept = told.trim_end_matches('…');
            assert!(summary.starts_with(kept) && !summary[kept.len()..].starts_with(char::is_alphanumeric), "{width}: {told}");
            assert!(kept.len() > 50, "{width}: {told}");
            assert!(at.height() < 42.0 && at.width() <= MEASURE + 1.0 && banner.x_range().contains(at.left()) && banner.x_range().contains(at.right()), "{width}: two lines, inside the frame: {at:?}");
            assert!(texts.iter().any(|(words, _)| words.contains("UPDATED TO v9.9.9")));
            assert!((40.0..130.0).contains(&(bottom - banner.bottom())), "{width}: a slim strip: {}", bottom - banner.bottom());
            // (The cross in one, WHAT'S NEW in the other.)
            let nodes = output.platform_output.accesskit_update.expect("a tree").nodes;
            let name = ["Close", "WHAT'S NEW"][button];
            let press = nodes.iter().find(|(_, node)| node.role() == egui::accesskit::Role::Button && node.label() == Some(name)).map(|(id, _)| *id).unwrap_or_else(|| panic!("{name}"));
            let request = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: press, data: None };
            frame(&mut app, vec![egui::Event::AccessKitActionRequest(request)]);
            assert!(app.news.is_none());
            assert_eq!(app.config.launcher.seen_version, env!("CARGO_PKG_VERSION"), "told once");
            // (The dialog where the changelog is found: a test program built for a named target
            // sits a folder too deep below it.)
            let found = crate::launch::app_dir().is_some_and(|dir| crate::news::changelog(&dir).is_some());
            assert_eq!(app.whats_new.is_some(), button == 1 && found);
            let (output, bottom) = frame(&mut app, Vec::new());
            assert!(texts_of(&output).is_empty() && (bottom - banner.bottom()).abs() < 1.0, "{width}: gone");
            drop(app);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// However wide the window, the page's paragraphs keep to a reading measure: what an update
    /// brought, the word of where battles come, the setup page's.
    #[test]
    fn wide_pages_keep_their_paragraphs_to_a_reading_measure() {
        let root = std::env::temp_dir().join(format!("ta_launcher_play_measure_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config = root.join("config.toml");
        ta_config::Config::default().save_to(&config).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        let summary = "Mods can bring their own scenarios, soundtracks, mutator presets, strategic icons and translations, and a map can set its own time of day and weather. ".repeat(3);
        app.news = Some(crate::news::Release { version: "9.9.9".into(), date: String::new(), summary });
        app.battles.save = None;
        app.battles.replay = None;
        for ready in [true, false] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1800.0, 2400.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| if ready { app.news_strip(ui, Rect::from_min_size(egui::Pos2::ZERO, vec2(1800.0, 300.0))); app.battles_card(ui); } else { app.setup_page(ui); });
                output.textures_delta.clear();
                let paragraphs: Vec<_> = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.rows.len() > 1 => Some(text.galley.clone()),
                    _ => None,
                }).collect();
                assert!(!paragraphs.is_empty(), "paragraphs on the page (ready={ready})");
                for galley in paragraphs {
                    assert!(galley.rect.width() <= MEASURE + 1.0, "a paragraph ran {} wide (ready={ready}): {}", galley.rect.width(), galley.job.text);
                }
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    fn compact_play_layout(fallback_fonts: bool) {
        let root = std::env::temp_dir().join(format!("ta_launcher_play_compact_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config = root.join("config.toml");
        let mut seed = ta_config::Config::default();
        seed.graphics.preset = ta_config::Preset::High;
        seed.save_to(&config).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        if fallback_fonts {
            // Finish the initial language-change font refresh before substituting
            // the fixture; otherwise the begin-pass hook restores the host font.
            ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
            let mut fonts = egui::FontDefinitions::default();
            let regular = fonts.families[&egui::FontFamily::Proportional].clone();
            fonts.families.insert(egui::FontFamily::Name(STRONG_FAMILY.into()), regular.clone());
            fonts.families.insert(egui::FontFamily::Name(DISPLAY_FAMILY.into()), regular);
            ctx.set_fonts(fonts);
        }
        app.skins.shutdown();
        let recent = Record {
            path: root.join("saves/latest.tasav"), title: "A very long battlefield title with a complete saved game description that should fit the chooser".into(),
            length: 3725, when: std::time::SystemTime::now(), autosave: true, playable: true, current: true, mods: None,
        };
        app.battles.save = Some(recent.clone());
        app.battles.older_saves = vec![Record { path: root.join("saves/older.tasav"), playable: false, current: false, ..recent }];
        for ready in [true, false] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(420.0, 1800.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    if ready { app.ready_hero(ui); app.battles_card(ui); } else { app.setup_page(ui); }
                    assert!(ui.min_rect().right() <= 421.0, "page grew beyond the compact viewport (ready={ready}, fallback_fonts={fallback_fonts}): {:?}", ui.min_rect());
                });
                output.textures_delta.clear();
                for clipped in &output.shapes {
                    if let egui::Shape::Text(text) = &clipped.shape {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(rect.right().min(clipped.clip_rect.right()) <= 421.0, "text escaped viewport: {rect:?}");
                    }
                }
            }
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
