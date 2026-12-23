//! Play page: the Play button, a battle on the map of the day and install details when the
//! original game is found, with the player's own battles (the last saved game to continue, the
//! last replay to watch, their last photo behind the banner). Where it is not found the page is
//! another, `super::start`.

use ta_ui::tooltip::TooltipExt as _;

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ta_config::profiles::MatchMode;
use ta_config::{CameraStyle, WindowMode};
use ta_ui::i18n::{n, t, tf};
use ta_vfs::install::{Content, InstallSource, TaInstall};

use super::strip::{LOW, Wrong};
use super::{deck, field, path_label, posters, wrapped};
use crate::app::{Action, LauncherApp};
use crate::battles::{self, Record};
use crate::detect;
use crate::fields::Field;
use crate::hero::Backdrop;
use crate::jump_list::Go;
use crate::launch::GameState;
use crate::modlist::Resolution;
use crate::theme::*;
use crate::widgets::{self, ActionButton, Mark, PlayState};
use ta_ui::metal;

/// Thickness of the hero's pipe frame.
pub(super) const HERO_PIPE: f32 = 4.0;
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
/// The space between the Play button and the battles under it, and between those.
const WAYS_GAP: f32 = 8.0;
/// How wide the banner's lines under its title run beside its buttons: this share of its width,
/// between the least and the most. The rest is the picture's.
const LINES: (f32, f32, f32) = (0.42, 440.0, 620.0);
/// What the banner's line of the mods that are on is for (the mods under it).
const MODS_LINE_TIP: &str = n("The mods that are on, in the order they load: press to change them on the Mods page");
/// The widest the page's paragraphs run however wide the window: a reading measure (about 75
/// letters a line of body text, as the launcher's prose keeps everywhere).
pub(super) const MEASURE: f32 = 760.0;
/// How far over the foot of the page in sight it begins to fade.
pub(super) const PAGE_FADES: f32 = 24.0;
/// A banner narrower than this has its words over the Play button, not beside it; so much of the land is
/// then clear over them, at the least and at the most.
const STACKED: f32 = 620.0;
const LAND: (f32, f32) = (10.0, 56.0);
/// A game that stops sooner than this did not get going: it failed to launch.
const FAILED_START: f32 = 10.0;

impl LauncherApp {
    pub(crate) fn play_page(&mut self, ui: &mut Ui) {
        // (The tiles and the battles come in a moment after the banner, as the page does: once the page
        // with no game found has come down on it. Each part has a name of its own, so that what is in it
        // keeps the keyboard's focus whatever comes and goes over it.)
        let since = self.start.landed().map_or(self.page_since, |landed| landed + 0.2);
        let named = |index: usize| UiBuilder::new().id(egui::Id::new(("launcher_play_part", index)));
        let part = |ui: &mut Ui, index: usize, add: &mut dyn FnMut(&mut Ui)| {
            ui.scope_builder(named(index), |ui| ta_ui::panel::stagger(ui, since + 0.04, index, 0.05, vec2(0.0, 8.0), add));
        };
        match self.detection.install().cloned() {
            // (Found just now: seen first.)
            Some(install) if self.start.tells() => self.start_page(ui, Some(&install)),
            Some(install) => {
                // (What wants saying of the last game, the first start or an update hangs from the banner:
                // [`super::strip`].)
                let banner = self.ready_hero(ui);
                self.banner_strip(ui, banner);
                // (The parts of the page spaced as the launcher's pages are, as seen: [`space::XXL`]
                // after the banner, [`space::XL`] after the strip and between cards; closer on a low page.)
                let low = ui.clip_rect().height() < LOW;
                let strip = self.strip_open(ui.ctx());
                gap(ui, egui::lerp(if low { space::L..=space::M } else { space::XXL..=space::XL }, strip));
                // (What is left of the first screen for the ways into the game, down to where the page
                // fades at its foot. A card over them pushes them down; it does not squeeze them.)
                let margin = crate::app::page_margin(crate::app::compact_layout(ui.ctx().content_rect().size()));
                // (A banner coming down to its own height yet leaves them what it will.)
                let left = ui.clip_rect().height() - margin - PAGE_FADES - (ui.cursor().top() - banner.top()) + self.start.taller;
                self.update_card(ui);
                part(ui, 0, &mut |ui| self.quick_start(ui, left));
                gap(ui, space::XL);
                part(ui, 1, &mut |ui| self.battles_card(ui));
                gap(ui, space::XL);
                ui.scope_builder(named(2), |ui| self.install_cards(ui, &install));
            }
            None => {
                self.start_page(ui, None);
                self.start_card(ui);
            },
        }
    }

    // ---- Found ---------------------------------------------------------------------------

    /// The game's folder, and what is in it: side by side where the page is wide enough.
    fn install_cards(&mut self, ui: &mut Ui, install: &TaInstall) {
        if ui.available_width() < 720.0 {
            self.install_card(ui, install, 0.0);
            gap(ui, space::XL);
            content_card(ui, &install.content, 0.0);
            return;
        }
        // The two cards line up: each is as tall as the taller one's contents (as
        // measured the frame before), the install card's buttons at its foot.
        let id = ui.id().with("install_cards");
        let natural: [f32; 2] = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
        let tallest = natural[0].max(natural[1]);
        let measured = widgets::columns(ui, 2, |columns| {
            [self.install_card(&mut columns[0], install, tallest - natural[0]), content_card(&mut columns[1], &install.content, tallest)]
        });
        if measured.iter().zip(natural).any(|(m, n)| (m - n).abs() > 0.5) {
            ui.ctx().data_mut(|d| d.insert_temp(id, measured));
            ui.ctx().request_repaint();
        }
    }

    /// The banner: the land the player last fought on (or TA Reborn's map of the day) in relief at dusk
    /// ([`super::land`]), filling its frame. Where there can be no reliefs, the player's last photo, else
    /// the map from above under a radar's scan, else a radar scope between the words and the button. At
    /// its foot the state of things and what the game will start with (each line the way to its page),
    /// and beside them the Play button over a battle to go on with and one on the map of the day, as
    /// many as there is the height for; on the frame, where the picture is from. Half of the page in
    /// sight tall, less while a strip hangs under it ([`super::strip`]), and always as tall
    /// as what it holds. Returns where it stands.
    fn ready_hero(&mut self, ui: &mut Ui) -> Rect {
        let width = ui.available_width();
        let stacked = width < STACKED;
        let compact = width < 720.0;
        let page = ui.clip_rect().height();
        let (inset, least) = (banner_inset(page), if page < LOW { (180.0, 180.0) } else { (230.0, 210.0) });
        let play_width = if compact { 214.0 } else { 270.0 };
        // (In a narrow window the Play button is under the words, the battle beside it where there
        // is the room.)
        let beside = stacked && width - 2.0 * inset - play_width - space::M >= 200.0;
        // (A film shows a launch without a game: it stands as one under way.)
        let standing = if self.stage() == super::land::Stage::Deploying && self.has_land() { Standing::Running } else { self.standing() };
        let tall = egui::lerp((page * 0.54).clamp(least.0, 480.0)..=(page * 0.46).clamp(least.1, 420.0), self.strip_open(ui.ctx()));
        let edges = 2.0 * (inset - space::S);
        // (How tall the words and the buttons were the frame before: both stand at the banner's
        // foot, and it holds them whatever the language.)
        let measured = |part: &str| egui::Id::new(("launcher_hero", part, stacked, beside));
        let height = |part: egui::Id| ui.ctx().data(|d| d.get_temp::<f32>(part));
        let buttons_height = height(measured("buttons")).unwrap_or(0.0);
        // (Whatever the window, PLAY is whole on the first screen: with the words over it, what does not
        // go there with it is left out.)
        let margin = crate::app::page_margin(crate::app::compact_layout(ui.ctx().content_rect().size()));
        let most = page - margin - PAGE_FADES + inset - space::S;
        let spoken = |says: Says| egui::Id::new(("launcher_hero_words", standing as u8, says as u8, stacked, beside));
        let over = |says: Says| if says == Says::Nothing { 0.0 } else { height(spoken(says)).map_or(0.0, |words| words + space::M) };
        let says = if stacked { Says::ALL.into_iter().find(|&says| over(says) + buttons_height + LAND.0 + edges <= most).unwrap_or(Says::Nothing) } else { Says::All };
        let words_height = if says == Says::Nothing { 0.0 } else { height(spoken(says)).unwrap_or(0.0) };
        // (A strip of the land is kept clear above both.)
        let held = if stacked { over(says) + buttons_height + (most - over(says) - buttons_height - edges).clamp(LAND.0, LAND.1) } else { words_height.max(buttons_height) } + edges;
        // (As many battles under Play as the banner has the height for without them: counted by its height
        // with them, those of a larger window stayed, and it as tall, as the window was made smaller.)
        let ways = self.battle_ways();
        let shown = if stacked { usize::from(beside) } else { ((tall.min(most).max(words_height + edges) - edges - 92.0) / (deck::WAY_TILE + WAYS_GAP)).floor().max(0.0) as usize };
        let ways = &ways[..ways.len().min(shown)];
        self.land.ways = ways.to_vec();
        // (As the page with no game found has just given way to it, it comes down to that from the whole
        // of the first screen.)
        let landing = self.start.landing(ui.ctx());
        let own = tall.min(most).max(held).round();
        self.start.taller = landing.as_ref().map_or(0.0, |landing| landing.taller(own));
        let (rect, _) = ui.allocate_exact_size(vec2(width, own + self.start.taller), Sense::hover());
        let painter = ui.painter().clone();
        painter.add(metal::plate(ui.ctx(), rect, PANEL));
        let inside = rect.shrink(HERO_PIPE + 2.0);
        // (The idle animations' clock: it holds while they are held, so nothing jumps; and at one
        // moment in every capture, whether its window has the focus or not.)
        let held = self.capture.is_some();
        let (time, scanning) = if held { (HELD_AT, !ta_ui::motion::reduced(ui.ctx())) } else { (self.ambient, !ta_ui::motion::still(ui.ctx())) };
        let land = self.land_scene(ui, inside, time, held);
        // What the land rises out of, or all there is: the flat picture.
        let photo = land.is_none() && self.battles.backdrop.is_some();
        let flat = if land.as_ref().is_none_or(super::land::Scene::thin) { self.scene(inside, time, photo) } else { None };
        // A map just made fades in over the radar scope that stood there while it was drawn.
        let appear = match self.hero.shown.as_ref().filter(|_| !photo) {
            Some(shown) if !ta_ui::motion::reduced(ui.ctx()) => (((ui.input(|i| i.time) - shown.since) / if shown.kept.is_some() { 0.3 } else { 0.8 }) as f32).clamp(0.0, 1.0),
            _ if flat.is_some() || land.is_some() => 1.0,
            _ => 0.0,
        };
        if appear > 0.0 && appear < 1.0 {
            ui.ctx().request_repaint();
        }
        // The scope goes where the words and the button leave room, so it is painted once they
        // are laid out, into this slot under the frame; as what the words stand on is, over the
        // picture and its scan.
        let scope = painter.add(egui::Shape::Noop);
        let mut backdrop = painter.with_clip_rect(inside);
        backdrop.multiply_opacity(egui::emath::easing::cubic_in_out(appear));
        if let Some((picture, uv)) = &flat {
            backdrop.image(picture.sharp.id(), inside, *uv, picture.light);
            if !photo {
                deck::paint_scan(&backdrop, inside, time, scanning);
            }
        }
        if let Some(land) = &land {
            land.paint(&backdrop, inside);
        }
        if let Some(landing) = &landing {
            landing.paint(&painter.with_clip_rect(inside), inside);
        }
        let ground = backdrop.add(egui::Shape::Noop);
        if flat.is_some() || land.is_some() {
            backdrop.add(deck::eaves(inside));
        }
        ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
        painter.add(metal::pipe_frame(rect, HERO_PIPE));
        let behind = match (&land, &flat) {
            (Some(_), _) => super::land::brightest_behind_words(),
            (None, Some(_)) => crate::hero::brightest_behind_words(),
            (None, None) => PANEL,
        };

        // The words and the buttons, laid out at the banner's foot without moving our cursor.
        let content = rect.shrink2(vec2(inset, inset - space::S)).round_ui();
        let mut column = ui.new_child(UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
        let come = landing.as_ref().map_or(1.0, super::start::Landing::words);
        column.multiply_opacity(come);
        if !stacked {
            column.set_max_width((content.width() - play_width - if compact { 26.0 } else { 30.0 }).max(200.0));
        }
        let foot = if stacked { buttons_height + if says == Says::Nothing { 0.0 } else { space::M } } else { 0.0 };
        column.add_space((content.height() - words_height - foot).max(0.0).round_ui());
        let lines = if stacked { content.width() } else { (width * LINES.0).clamp(LINES.1, LINES.2) };
        let words = column.vertical(|ui| if says != Says::Nothing { self.hero_words(ui, standing, says, tall, lines, behind) }).response.rect;
        let at = pos2(if stacked { content.left() } else { content.right() - play_width }, content.bottom() - buttons_height);
        let mut column = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(at, content.max.max(at))).layout(Layout::top_down(Align::Min)));
        column.multiply_opacity(come);
        let buttons = self.hero_buttons(&mut column, standing, compact, play_width, beside, ways);
        for (part, was, is) in [(spoken(says), words_height, words.height()), (measured("buttons"), buttons_height, buttons.height())] {
            if (was - is).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(part, is));
                ui.ctx().request_repaint();
            }
        }
        // What the words stand on: a shade over the land, the flat picture softened behind them, as
        // far as they reach.
        if land.is_some() {
            let whole = if stacked { Rect::from_min_max(words.min, pos2(inside.right(), inside.bottom())) } else { words };
            backdrop.set(ground, super::land::shade(inside, whole));
        } else if let Some((picture, uv)) = &flat {
            let reach = if stacked { inside.right() } else { words.right() + space::S };
            backdrop.set(ground, deck::softened(inside, reach, &picture.soft, *uv));
        }
        // The scope, whole and clear of both, when there is room for one worth the name (and no
        // picture behind the words; fading as one comes). It waits a moment: a picture kept from the
        // last start is there before it.
        let waited = ((ui.input(|i| i.time) - self.page_since - 0.4) / 0.4) as f32;
        let empty = (1.0 - appear) * if self.hero.loading() { waited.clamp(0.0, 1.0) } else { 1.0 };
        if empty > 0.0 {
            let room = if stacked { Rect::from_x_y_ranges(buttons.right() + 24.0..=inside.right() - 16.0, buttons.y_range()) }
                else { Rect::from_x_y_ranges(words.right() + 24.0..=buttons.left() - 24.0, inside.y_range().shrink(10.0)) };
            let r = (room.width().min(room.height()) / 2.0 - 3.0).min(70.0);
            if r >= 34.0 {
                let mut faded = painter.with_clip_rect(inside);
                faded.multiply_opacity(empty);
                faded.set(scope, radar(room.center(), r, time));
            }
        }
        let named = ways.iter().any(|way| matches!(way, BattleWay::Day(_) | BattleWay::First(_)));
        self.hero_source(ui, rect, appear, photo, named);
        rect
    }

    /// The banner's flat picture, and the part of it that fills `inside` as it stands now, `time` into
    /// its drift: the player's `photo`, else the map; none while there is neither.
    fn scene(&self, inside: Rect, time: f64, photo: bool) -> Option<(Backdrop, Rect)> {
        if photo && let Some((_, photo)) = &self.battles.backdrop {
            return Some((photo.clone(), deck::photo_window(photo.sharp.size_vec2(), inside, time)));
        }
        let map = &self.hero.shown.as_ref()?.picture;
        Some((map.clone(), deck::map_window(map.sharp.size_vec2(), inside, time)))
    }

    /// The banner's words, over a picture no brighter than `behind` where they stand: the state of
    /// things (with what puts it right), a title (larger in a banner `tall` enough), and what
    /// the game will start with, in `lines` no longer than that; as much of it as there is the room for
    /// (`says`).
    fn hero_words(&mut self, ui: &mut Ui, standing: Standing, says: Says, tall: f32, lines: f32, behind: Color32) {
        let running = standing == Standing::Running;
        // (On the banner's land the start is told here: [`Self::paint_launch`] has the other pages.)
        let deploying = self.stage() == super::land::Stage::Deploying && self.has_land();
        // A status lamp: green and steady when ready, brass and pulsing while running, brass
        // when something wants seeing to, red when no game can start.
        if says != Says::Title { ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (lamp, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
            let pulsing = running && !ta_ui::motion::still(ui.ctx());
            let on = if pulsing { (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.3 + 0.7 } else { 1.0 };
            if pulsing {
                ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::from_millis(33));
            }
            let told = self.debriefs.shown().filter(|_| standing == Standing::Debrief).map(|debrief| (debrief.heading(), debrief.outcome()));
            let colour = match standing {
                Standing::Career => RED,
                Standing::Debrief => told.as_ref().map_or(GREEN, |(_, (_, colour))| *colour),
                Standing::Ready => GREEN,
                Standing::Running if deploying => GREEN,
                Standing::Running | Standing::WentWrong | Standing::LoadOrder => AMBER,
            };
            ui.painter().add(metal::lamp(lamp.center(), 4.0, colour, on));
            let status = match (standing, self.game.running_for()) {
                (Standing::Running, _) if deploying => t("TA REBORN IS STARTING").to_string(),
                (Standing::Running, Some(time)) => tf("OPERATION IN PROGRESS · {time}", &[("time", &battles::length(time.as_secs()))]),
                (Standing::Running, None) => t("OPERATION IN PROGRESS").to_string(),
                (Standing::Career, _) => t("SERVICE RECORD UNREADABLE").to_string(),
                // (No game got going: it did not start, or was not let start.)
                (Standing::WentWrong, _) if launch_failed(&self.game) => t("THE GAME DID NOT START · SEE BELOW").to_string(),
                (Standing::WentWrong, _) => t("THE LAST GAME WENT WRONG · SEE BELOW").to_string(),
                (Standing::LoadOrder, _) => t("THE LOAD ORDER HAS A PROBLEM").to_string(),
                (Standing::Debrief, _) if told.is_some() => told.map_or(String::new(), |(heading, _)| heading),
                (Standing::Debrief | Standing::Ready, _) => t("ALL SYSTEMS GO").to_string(),
            };
            if running {
                // (The time ticks over each second.)
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
            }
            // (What stands after it has its room first.)
            let after = match standing {
                Standing::Running if self.game.is_running() && !deploying => Some("END GAME"),
                Standing::Career => Some("PUT IT RIGHT"),
                Standing::LoadOrder => Some("FIX IT"),
                _ => None,
            }.map_or(0.0, |label| ActionButton::secondary(label).height(26.0).width_in(ui) + space::M + 2.0 * ui.spacing().item_spacing.x);
            banner_state(ui, &status, legible(colour, behind, 4.5), after);
            // The way on, a button of its own apart from the words: a game that stopped
            // responding ended from here (asked first), the service record or the load order
            // put right.
            match standing {
                Standing::Running if self.game.is_running() && !deploying => {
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
        }); }
        let mut size = 40.0 + 10.0 * ((tall - 230.0) / 130.0).clamp(0.0, 1.0);
        if standing == Standing::Debrief && let Some((outcome, colour)) = self.debriefs.shown().map(super::debrief::Debrief::outcome) {
            size *= 1.25;
            widgets::fitted_title(ui, outcome, size, legible(colour, behind, 3.0));
            if says != Says::All { return; }
            ui.add_space(space::XS);
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width().min(lines));
                self.debrief_words(ui, behind);
            });
            return;
        }
        let welcome = if standing == Standing::Ready && self.newcomer() { self.welcome() } else { String::new() };
        let title = match standing {
            Standing::Running if deploying => t("DEPLOYING COMMANDER"),
            Standing::Running => t("GAME RUNNING"),
            Standing::Career => t("CAREER NEEDS ATTENTION"),
            Standing::WentWrong => outcome_title(&self.game),
            Standing::LoadOrder => t("MODS NEED ATTENTION"),
            Standing::Ready if !welcome.is_empty() => &welcome,
            Standing::Debrief | Standing::Ready => t("READY FOR DEPLOYMENT"),
        };
        widgets::fitted_title(ui, title, size, TEXT_BRIGHT);
        if says != Says::All { return; }
        ui.add_space(space::XS);
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(lines));
            if standing == Standing::WentWrong { return self.wrong_words(ui, behind); }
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

    /// The newest saved game that still plays and is not over.
    fn saved_game(&self) -> Option<&Record> {
        self.battles.save.iter().chain(&self.battles.older_saves).find(|save| save.playable && !self.debriefs.is_over(save))
    }

    /// The battles a press away under the Play button, the one the player is likeliest to want first: the
    /// newest saved game that still plays and is not over, to go on with; without one the skirmish last set
    /// up, again; and a battle on the map of the day. Back from a battle, what comes after it (the
    /// campaign's next mission, or the same skirmish again) and its replay are before those; after a game
    /// that went wrong, the battle it was fighting. A newcomer has the lessons, and a first battle.
    pub(super) fn battle_ways(&self) -> Vec<BattleWay> {
        let saved = self.saved_game().cloned();
        let again = self.battles.rematch.clone().map(BattleWay::Rematch);
        let mut ways: Vec<BattleWay> = self.ways_back_in().into_iter().filter_map(|way| match way {
            WayBack::Autosave(save) => Some(BattleWay::Continue(save)),
            WayBack::Replay(replay) => Some(BattleWay::Watch(replay)),
            _ => None,
        }).collect();
        if ways.is_empty() && self.newcomer() {
            ways.extend(saved.map(BattleWay::Continue));
            ways.push(BattleWay::Lessons);
            ways.extend(self.day.map.clone().map(BattleWay::First));
            return ways;
        }
        match self.debriefs.shown().filter(|_| self.standing() == Standing::Debrief) {
            Some(debrief) => {
                // (One left in the middle since is what they were at.)
                ways.extend(saved.filter(|save| save.when > debrief.ended()).map(BattleWay::Continue));
                ways.extend(match debrief.battle.context.mode {
                    MatchMode::Campaign if self.battles.looking_for_the_next_mission() => Some(BattleWay::Mission(None)),
                    MatchMode::Campaign => self.battles.next_mission.clone().map(|next| BattleWay::Mission(Some(next))),
                    MatchMode::Skirmish => again,
                    _ => None,
                });
                ways.extend(debrief.replay.clone().map(BattleWay::Watch));
            }
            None if ways.is_empty() => ways.extend(saved.map(BattleWay::Continue).or(again)),
            None => {}
        }
        ways.extend(self.day.map.clone().map(BattleWay::Day));
        ways
    }

    /// The maps of the battles under the Play button, for their pictures (the day's map has its own).
    pub(crate) fn way_maps(&self) -> Vec<Field> {
        let mut maps: Vec<Field> = Vec::new();
        for way in self.battle_ways() {
            let field = match &way {
                BattleWay::Continue(record) | BattleWay::Watch(record) => self.field_of(record),
                BattleWay::Rematch(rematch) => Some(self.field_now(rematch.map.clone())),
                BattleWay::Mission(_) | BattleWay::Lessons | BattleWay::Day(_) | BattleWay::First(_) => None,
            };
            if let Some(field) = field && !maps.iter().any(|known| known.map == field.map) { maps.push(field); }
        }
        maps
    }

    /// The banner's buttons, in a column `width` across: Play, and the battles a press away (`ways`)
    /// under it (`beside` it in a narrow window with the room). Where they stand.
    fn hero_buttons(&mut self, ui: &mut Ui, standing: Standing, compact: bool, width: f32, beside: bool, ways: &[BattleWay]) -> Rect {
        let running = standing == Standing::Running;
        ui.spacing_mut().item_spacing = vec2(space::M, WAYS_GAP);
        let play = |this: &mut Self, ui: &mut Ui| {
            // (Its well says what wants seeing to: the last game's end, the mods' load order.)
            let state = match standing {
                Standing::Running if this.stage() == super::land::Stage::Deploying => PlayState::Starting,
                Standing::Running => PlayState::Running,
                Standing::WentWrong if this.recovery_offered() => PlayState::Attention(n("WAYS BACK IN BELOW")),
                Standing::WentWrong => PlayState::Attention(n("SEE BELOW")),
                Standing::LoadOrder => PlayState::Attention(n("CHECK THE LOAD ORDER")),
                Standing::Career | Standing::Debrief | Standing::Ready => PlayState::Ready,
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
        if beside {
            ui.horizontal(|ui| {
                play(self, ui);
                let room = ui.available_width().min(width * 1.4);
                for way in ways.iter().take(1) { self.battle_way(ui, way, room, running); }
            });
        } else {
            play(self, ui);
            for way in ways { self.battle_way(ui, way, width, running); }
        }
        ui.min_rect()
    }

    /// One of the battles under the Play button, as a tile `width` across.
    fn battle_way(&mut self, ui: &mut Ui, way: &BattleWay, width: f32, running: bool) {
        // (Its place is held while it is not known yet: nothing jumps as it comes.)
        let Some(told) = self.told_of(way).filter(|_| !self.debriefs.reading()) else {
            ui.allocate_space(vec2(width, deck::WAY_TILE));
            return;
        };
        let drawn = |map: &str| self.way.pictures.iter().find(|(name, _)| name == map).map(|(_, picture)| picture);
        let face = match way {
            BattleWay::Day(_) | BattleWay::First(_) => deck::Face::Map(self.day.picture()),
            _ => match way.map(&self.debriefs).map(|map| (drawn(&map), self.way.loading())) {
                Some((picture, loading)) if picture.is_some() || loading => deck::Face::Map(picture),
                _ => deck::Face::Mode(told.mode, self.posters.picture(ui.ctx(), told.mode).map(|(picture, _)| picture)),
            },
        };
        let tile = deck::Way { caption: told.caption, name: &told.name, details: told.details, face, on: told.on };
        let response = ui.add_enabled_ui(!running, |ui| deck::way_tile(ui, &tile, width)).inner;
        if response.hover_tip(told.tip).disabled_tip(t("The game is running. Close it to launch again.")).clicked() {
            self.take_way(way.clone());
        }
    }

    /// What is told of a battle a press away, here and in the box for everything; nothing of a mission
    /// still being looked for.
    pub(super) fn told_of(&self, way: &BattleWay) -> Option<Told> {
        use deck::Mode;
        // (A battle goes by its map as the game titled it; a mission, whose map is but a file's name, by its own.)
        let named = |record: &Record| crate::hero::map_of_record(&record.title).unwrap_or_else(|| record.title.clone());
        let crashed = self.outcome().is_some();
        Some(match way {
            BattleWay::Mission(None) => return None,
            BattleWay::Lessons => Told { caption: t("NEW HERE?"), name: t("TUTORIAL").to_string(), details: Vec::new(), mode: Mode::Tutorial, on: true,
                tip: t("New to Total Annihilation? Start with the tutorial: five short lessons.") },
            BattleWay::First(map) => Told { caption: t("YOUR FIRST BATTLE"), name: map.clone(), details: Vec::new(), mode: Mode::Skirmish, on: false,
                tip: t("A small map and one easy opponent: straight into battle") },
            // (The battle the game was fighting as it went wrong.)
            BattleWay::Watch(replay) if crashed => Told { caption: t("WATCH TO THE CRASH"), name: named(replay), details: vec![battles::length(replay.length)], mode: Mode::Skirmish, on: true,
                tip: t("The battle's replay, kept as the game crashed: it plays up to the crash") },
            BattleWay::Mission(Some(next)) => Told {
                caption: if self.debriefs.shown().is_some_and(|debrief| debrief.lost_mission(next)) { t("TRY AGAIN") } else { t("NEXT MISSION") },
                name: next.title.clone(),
                details: vec![tf("MISSION {n} OF {total}", &[("n", &(next.index + 1)), ("total", &next.missions)]), format!("{} / {}", next.index + 1, next.missions)],
                mode: Mode::Campaign,
                on: true,
                tip: t("The briefing, then the mission"),
            },
            BattleWay::Watch(replay) => Told { caption: t("WATCH"), name: named(replay), details: vec![battles::length(replay.length)], mode: Mode::Skirmish, on: true,
                tip: t("Watch this battle's replay") },
            BattleWay::Continue(save) => {
                let (length, age) = (battles::length(save.length), battles::age(save.when));
                Told { caption: t("CONTINUE"), name: named(save), details: vec![format!("{length} · {age}"), age, length], mode: Mode::Campaign, on: true,
                    tip: t("Your newest saved game, from where it was left") }
            }
            BattleWay::Rematch(rematch) => Told { caption: t("REMATCH"), name: rematch.map.clone(), details: vec![tf("{n} players", &[("n", &rematch.players)])], mode: Mode::Skirmish, on: false,
                tip: t("The skirmish as you last set it up: straight into battle") },
            BattleWay::Day(map) => Told { caption: t("MAP OF THE DAY"), name: map.clone(), details: Vec::new(), mode: Mode::Skirmish, on: false,
                tip: t("A quick battle on this map: choose your opponents, and start. Another map each day.") },
        })
    }

    /// Goes on with it, or starts it.
    pub(super) fn take_way(&mut self, way: BattleWay) {
        match way {
            BattleWay::Continue(save) => self.open_battle(save, "--load"),
            BattleWay::Watch(replay) => self.open_battle(replay, "--replay"),
            BattleWay::Mission(next) => if let Some(next) = next { self.push(Action::PlayWith(next.briefing())) },
            BattleWay::Rematch(_) => self.push(Action::PlayWith(["--skip-intro", "--rematch"].map(Into::into).to_vec())),
            BattleWay::Day(map) => self.push(Action::QuickBattle(map)),
            BattleWay::Lessons => self.push(Action::PlayWith(["--skip-intro", "--open", "tutorial"].map(Into::into).to_vec())),
            BattleWay::First(map) => self.push(Action::PlayWith(self.first_battle_args(&map))),
        }
    }

    /// The ways into a battle there are for the menu of the launcher's button on the taskbar, once it
    /// is known which.
    pub(crate) fn ways_to_go(&self) -> Option<Vec<Go>> {
        if self.detection.install().is_none() { return Some(Vec::new()); }
        if self.debriefs.reading() || !self.day.known() { return None; }
        let there = |way: &Go| match way {
            Go::Continue => self.saved_game().is_some(),
            Go::Rematch => self.battles.rematch.is_some(),
            Go::MapOfTheDay => self.day.map.is_some(),
        };
        Some(<Go as clap::ValueEnum>::value_variants().iter().copied().filter(there).collect())
    }

    /// Goes on with the battle that the launcher was started for from there, or called for. (Where
    /// something is being asked it only comes to the front: that is what the player has before them
    /// then.)
    pub(crate) fn go_on(&mut self, ctx: &egui::Context) {
        let Some(go) = self.go else { return };
        if self.question_open() {
            self.go = None;
            return;
        }
        // (On the Play page, where a start is worth seeing, and where the day's map is looked up. And
        // not before it is known which saved games are over.)
        let ready = match go {
            _ if self.detection.install().is_none() => true,
            Go::Continue => self.page == crate::app::Page::Play && !self.debriefs.reading(),
            Go::Rematch => self.page == crate::app::Page::Play,
            Go::MapOfTheDay => self.day.known(),
        };
        if !ready {
            self.open_page(crate::app::Page::Play);
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
            return;
        }
        self.go = None;
        let way = match go {
            Go::Continue => self.saved_game().cloned().map(BattleWay::Continue),
            Go::Rematch => self.battles.rematch.clone().map(BattleWay::Rematch),
            Go::MapOfTheDay => self.day.map.clone().map(BattleWay::Day),
        };
        match (self.no_start(), way) {
            (Some(why), _) => self.notify(why, AMBER),
            (None, Some(way)) => self.take_way(way),
            // (Won or deleted since Windows was told of it.)
            (None, None) => self.notify(t("That battle is no longer there. Choose one here."), AMBER),
        }
    }

    /// Where the banner's picture is from, on a small steel plate bolted over its frame's upper
    /// pipe, a step in from the right corner (`banner` is the frame's): the player's photo (to
    /// their pictures), or the map of their last battle (to it on the Maps page), coming in with
    /// it (`appear`). The map of the day has a plate where no tile under the Play button names it
    /// (`named`).
    fn hero_source(&mut self, ui: &mut Ui, banner: Rect, appear: f32, photo: bool, named: bool) {
        use crate::hero::Source;
        let photo = self.battles.backdrop.as_ref().filter(|_| photo).map(|(path, _)| path.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string()));
        // (The battle just fought is named beside its land.)
        if self.standing() == Standing::Debrief { return; }
        let map = self.hero.shown.as_ref().map(|shown| (shown.source, shown.map.clone()));
        let (label, tip, action) = match (photo, map) {
            (Some(name), _) => (tf("YOUR PHOTO · {name}", &[("name", &ta_ui::i18n::upper(&name))]), t("Open your pictures"), Action::OpenFolder(self.battles.pictures_dir.clone())),
            (None, Some((Source::LastBattle, map))) => (tf("LAST BATTLE · {map}", &[("map", &ta_ui::i18n::upper(&map))]), t("Show this map on the Maps page"), Action::ShowMap(map)),
            (None, Some((Source::OfTheDay, map))) if !named => (format!("{} · {}", t("MAP OF THE DAY"), ta_ui::i18n::upper(&map)), t("Show this map on the Maps page"), Action::ShowMap(map)),
            _ => return,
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

    /// The ways into the game as posters ([`super::posters`]), all six in a row where there is the width,
    /// using the same saved settings and launch feedback as Play. A commander yet to finish a battle is
    /// led to the tutorial first: its poster comes first, framed in brass. `left`: how much there is of
    /// the first screen for them.
    fn quick_start(&mut self, ui: &mut Ui, left: f32) {
        use deck::Mode;
        let top = ui.cursor().top();
        let ready = !self.game_running();
        let newcomer = self.newcomer();
        // (Its title goes where that is what it takes to have the posters on the first screen.)
        let titled = !(posters::LOWEST..posters::LOWEST + 32.0).contains(&left);
        widgets::passing(ui, |ui| if titled { widgets::card_title(ui, "QUICK START") });
        let mut modes = MODES;
        if newcomer { modes.rotate_right(1); }
        // (No taller than leaves all of them on the first screen.)
        let (columns, size) = posters::layout(ui.available_width(), modes.len(), left - (ui.cursor().top() - top));
        let told = posters::tells(size);
        let rows = modes.len().div_ceil(columns);
        for (index, row) in modes.chunks(columns).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = posters::GAP;
                for &ModeIn { mode, label, hint, args } in row {
                    let response = ui.add_enabled_ui(ready, |ui| posters::poster(ui, &self.posters, mode, label, hint, size, newcomer && mode == Mode::Tutorial)).inner;
                    // (Its line is on the poster when there is room; else in its tooltip.)
                    let response = if told { response } else { response.hover_tip(t(hint)) };
                    if response.disabled_tip(t("The game is running. Close it to launch again.")).clicked() {
                        self.push(Action::PlayWith(args.iter().map(Into::into).collect()));
                    }
                }
            });
            // (The rows as far apart as the posters in them; the page spaces what comes after.)
            if index + 1 < rows {
                ui.add_space(posters::GAP - ui.spacing().item_spacing.y);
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

    /// The banner's word on the state of things, what matters most first ([`Standing`]).
    fn standing(&self) -> Standing {
        // (As it ends, what it came to is a moment in coming: it runs till then.)
        if self.game_running() || self.debriefs.reading_a_run() {
            Standing::Running
        } else if self.career_unreadable() {
            // (Whatever else, no game starts till the service record is put right.)
            Standing::Career
        } else if self.game.went_wrong() {
            Standing::WentWrong
        } else if self.load_order_broken() {
            Standing::LoadOrder
        } else if self.debriefs.shown().is_some() {
            Standing::Debrief
        } else {
            Standing::Ready
        }
    }

    /// The last game went wrong and that is still told on this page: what it came to, for the
    /// other pages to say (marked for translation).
    pub(crate) fn outcome(&self) -> Option<&'static str> {
        (self.game.went_wrong() && !self.game_running()).then(|| outcome_words(&self.game))
    }

    /// The Mods page's LOAD ORDER, where mods that cannot be loaded together are put right.
    pub(super) fn show_load_order(&mut self) {
        self.open_page(crate::app::Page::Mods);
        self.mods_tab = crate::app::ModsTab::LoadOrder;
    }

    /// The ways back in after the game went wrong, the most wanted first: the battle it was
    /// fighting, continued from the autosave written in that run, or watched up to the crash
    /// from the replay it kept; the game again without the mods that are on, with safe graphics
    /// or on the other graphics API, each for that start alone. (A start the launcher refused,
    /// the mods at odds, can go without them.)
    pub(super) fn ways_back_in(&self) -> Vec<WayBack> {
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

    /// Whether there are ways back in after a game that went wrong ([`Self::ways_back_in`]).
    fn recovery_offered(&self) -> bool {
        !self.ways_back_in().is_empty()
    }

    /// Whether this way back in is the battle a tile under the Play button goes on with, or shows.
    pub(super) fn under_play(&self, way: &WayBack) -> bool {
        self.land.ways.iter().any(|tile| match (way, tile) {
            (WayBack::Autosave(record), BattleWay::Continue(shown)) | (WayBack::Replay(record), BattleWay::Watch(shown)) => record == shown,
            _ => false,
        })
    }

    /// How the last game failed to start, crashed, or stopped with an error: what happened (and the
    /// game's own last error, when it said one), and what goes with a report.
    pub(super) fn wrong(&self) -> Option<Wrong> {
        self.outcome()?;
        match &self.game {
            GameState::Failed(message) => Some(Wrong { words: message.clone(), said: None, log: None, crash: None }),
            GameState::Exited { success: false, code, ran_for, log, crash, error, .. } => {
                let secs = ran_for.as_secs_f32();
                let length = if secs < 60.0 { seconds_in(secs, &ta_ui::i18n::language()) } else { battles::length(ran_for.as_secs()) };
                let words = match code {
                    Some(c) => tf("The game stopped after {time} with exit code {code}.", &[("time", &length), ("code", c)]),
                    // (A crash of a game the launcher followed but did not start, or that crashed
                    // while no launcher watched: its exit code is not known, only its report.)
                    None if crash.is_some() => t("The game stopped.").to_string(),
                    None => tf("The game stopped after {time}.", &[("time", &length)]),
                };
                let said = crash.as_ref().map(|crash| crash.message.clone()).or_else(|| error.clone());
                Some(Wrong { words, said, log: log.clone(), crash: crash.clone() })
            }
            _ => None,
        }
    }

    /// What happened as the last game went wrong, in the banner's words, over a picture no brighter than
    /// `behind`: whole in the tooltip where it is cut short.
    fn wrong_words(&self, ui: &mut Ui, behind: Color32) {
        let Some(wrong) = self.wrong() else { return };
        banner_words(ui, RichText::new(&wrong.words), legible(TEXT, behind, 4.5), if wrong.said.is_some() { 2 } else { 4 });
        if let Some(said) = &wrong.said {
            banner_words(ui, RichText::new(said).font(mono(12.0)), legible(STEEL, behind, 4.5), 2);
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
                self.order_before_play = Some(self.config.mods.enabled.clone());
                self.use_mod_order(order);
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
/// wrong, mods that cannot be loaded together, how the battle just fought came out, or all well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Running,
    Career,
    WentWrong,
    LoadOrder,
    Debrief,
    Ready,
}

/// How much the banner says beside PLAY: all of it; the state of things and its title, without the lines
/// of facts; the title alone; nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Says {
    All,
    State,
    Title,
    Nothing,
}

impl Says {
    const ALL: [Says; 4] = [Says::All, Says::State, Says::Title, Says::Nothing];
}

/// A way back in after the game went wrong ([`LauncherApp::ways_back_in`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum WayBack {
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
    /// Its button's label (marked for translation), and what it does.
    pub(super) fn button(&self) -> (&'static str, String) {
        use crate::launch::GraphicsApi;
        match self {
            WayBack::Autosave(record) => (n("CONTINUE FROM AUTOSAVE"), tf("The battle as it was autosaved, {time} into it", &[("time", &battles::length(record.length))])),
            WayBack::Replay(_) => (n("WATCH TO THE CRASH"), t("The battle's replay, kept as the game crashed: it plays up to the crash").to_string()),
            WayBack::WithoutMods => (n("TRY WITHOUT MODS"), t("Starts the game once without the mods that are on: they stay on for the next start").to_string()),
            WayBack::SafeGraphics => (n("SAFE GRAPHICS"), t("Starts the game once in a window, at the Low graphics level, without ray tracing and with vsync: your settings stay as they are").to_string()),
            WayBack::Api(GraphicsApi::Direct3d12) => (n("TRY DIRECT3D 12"), t("Starts the game once drawing with Direct3D 12 rather than Vulkan: a graphics driver that fails with one may not with the other").to_string()),
            WayBack::Api(GraphicsApi::Vulkan) => (n("TRY VULKAN"), t("Starts the game once drawing with Vulkan rather than Direct3D 12: a graphics driver that fails with one may not with the other").to_string()),
        }
    }
}

impl LauncherApp {
    /// A way back in taken: the battle opened as YOUR BATTLES opens it (its mods asked about), or
    /// the game started again for that start as it says.
    pub(super) fn take_way_back(&mut self, way: WayBack) {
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
/// with an error (marked for translation).
fn outcome_words(game: &GameState) -> &'static str {
    match game {
        GameState::Exited { crash: Some(_), .. } => n("THE GAME CRASHED"),
        _ if launch_failed(game) => n("LAUNCH FAILED"),
        _ => n("THE GAME STOPPED"),
    }
}

fn outcome_title(game: &GameState) -> &'static str {
    t(outcome_words(game))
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

/// A way into the game: its name, its line, and what the game is started with for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct ModeIn {
    pub mode: deck::Mode,
    pub label: &'static str,
    pub hint: &'static str,
    pub args: &'static [&'static str],
}

/// All six of them, the tutorial last (a newcomer has it first).
pub(super) const MODES: [ModeIn; 6] = {
    use deck::Mode;
    [
        ModeIn { mode: Mode::Skirmish, label: n("SKIRMISH"), hint: n("Choose a map and opponents for a new battle"), args: &["--skip-intro", "--open-skirmish"] },
        ModeIn { mode: Mode::Campaign, label: n("CAMPAIGN"), hint: n("Choose an Arm or Core campaign mission"), args: &["--skip-intro", "--open-campaign"] },
        ModeIn { mode: Mode::Scenarios, label: n("SCENARIOS"), hint: n("Battles set up in advance, each with a goal of its own"), args: &["--skip-intro", "--open", "scenarios"] },
        ModeIn { mode: Mode::Conquest, label: n("CONQUEST"), hint: n("Take a galaxy, system by system, as your Commander rises"), args: &["--skip-intro", "--open", "conquest"] },
        ModeIn { mode: Mode::Multiplayer, label: n("MULTIPLAYER"), hint: n("Host a battle or join one over the network"), args: &["--skip-intro", "--open", "multiplayer"] },
        ModeIn { mode: Mode::Tutorial, label: n("TUTORIAL"), hint: n("Learn the controls and practise commanding your army"), args: &["--skip-intro", "--open", "tutorial"] },
    ]
};

/// What is told of a [`BattleWay`]: what it is (translated), its map's or mission's name, what more there is
/// to say (the fullest first), the way into the game it is of, whether it goes on with a battle under way,
/// and what a press does.
pub(super) struct Told {
    pub caption: &'static str,
    pub name: String,
    pub details: Vec<String>,
    pub mode: deck::Mode,
    pub on: bool,
    pub tip: &'static str,
}

/// A battle a press away under the Play button ([`LauncherApp::battle_ways`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum BattleWay {
    Continue(Record),
    Rematch(battles::Rematch),
    /// The campaign's next mission; none while it is being looked for.
    Mission(Option<battles::NextMission>),
    /// The battle just fought, watched.
    Watch(Record),
    /// On the map of the day.
    Day(String),
    /// A newcomer's: the tutorial, and a first battle on a map that suits one.
    Lessons,
    First(String),
}

impl BattleWay {
    /// Its map; none of a mission's yet to be fought.
    pub(super) fn map(&self, debriefs: &super::Debriefs) -> Option<String> {
        match self {
            BattleWay::Continue(record) | BattleWay::Watch(record) => debriefs.map_of(record),
            BattleWay::Rematch(rematch) => Some(rematch.map.clone()),
            BattleWay::Mission(_) | BattleWay::Lessons => None,
            BattleWay::Day(map) | BattleWay::First(map) => Some(map.clone()),
        }
    }
}

/// What the player chose in [`LauncherApp::battle_dialog`].
enum BattleChoice {
    Switch,
    Get(String),
    Anyway,
    Cancel,
}

/// Seconds to a tenth as the language `code` writes them ("" English): "2.5 s", "2,5 s" with
/// the decimal comma of the languages that group thousands with a point or a space (as
/// `ta_ui::i18n::grouped` does), the unit translated.
fn seconds_in(secs: f32, code: &str) -> String {
    let tenths = format!("{:.1}", secs.max(0.0));
    let comma = matches!(code.split('-').next().unwrap_or(""), "de" | "es" | "fr" | "it" | "pl" | "pt" | "ru" | "tr" | "uk");
    tf("{seconds} s", &[("seconds", &if comma { tenths.replace('.', ",") } else { tenths })])
}

/// What the game says of a replay recorded by another version, as it plays it back.
pub(super) const OLDER_REPLAY: &str = n("Recorded with different game data or an older engine. AI, physics and outcomes may differ.");

/// A gap of `step` after a part of the page, as it is seen: `step` less the spacing egui keeps
/// between any two widgets anyway.
pub(super) fn gap(ui: &mut Ui, step: f32) {
    ui.add_space((step - ui.spacing().item_spacing.y).max(0.0));
}

/// How far inside the banner's frame what it holds stands, and what the strip under it holds: closer on a
/// low `page`.
pub(super) fn banner_inset(page: f32) -> f32 {
    metal::pipe_inset(HERO_PIPE) + if page < LOW { space::L } else { space::XL }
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
pub(super) fn banner_line(ui: &mut Ui, text: RichText, colour: Color32) -> egui::Response {
    let words = text.text().to_owned();
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), (ui.available_width() - 2.0).max(1.0), egui::TextStyle::Body);
    lettered(ui, &words, galley, colour)
}

/// How things stand, over the banner's title: in capitals set wide, which come closer together and then are a
/// little smaller where there is no room for that (`after` them something as wide as that is still to come).
pub(super) fn banner_state(ui: &mut Ui, status: &str, colour: Color32, after: f32) -> egui::Response {
    let galley = widgets::fitted_letters(ui, |size| RichText::new(status).font(strong(size)), 12.5, 2.2, (ui.available_width() - 2.0 - after).max(1.0), 0.86);
    lettered(ui, status, galley, colour)
}

/// `galley`, which `words` are laid out in, as [`banner_line`] letters it.
fn lettered(ui: &mut Ui, words: &str, galley: std::sync::Arc<egui::Galley>, colour: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(2.0, 2.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words));
    if ui.is_rect_visible(rect) {
        metal::outlined(ui.painter(), rect.min + vec2(1.0, 1.0), galley, colour);
    }
    response
}

/// The banner's words over as many as `rows` lines, lettered as [`banner_line`] letters them; cut short
/// with "…" where they are more, whole in their tooltip and to a screen reader.
fn banner_words(ui: &mut Ui, text: RichText, colour: Color32, rows: usize) -> egui::Response {
    let words = text.text().to_owned();
    let mut job = egui::text::LayoutJob::default();
    // (No word alone on the last line, unless they are cut there.)
    let room = (ui.available_width() - 2.0).max(1.0);
    let width = if widgets::wrapped_galley(ui, text.clone(), room).rows.len() <= rows { widgets::pretty_width(ui, &text, room) } else { room };
    job.wrap = egui::text::TextWrapping { max_rows: rows, break_anywhere: false, ..egui::text::TextWrapping::wrap_at_width(width) };
    text.append_to(&mut job, ui.style(), egui::FontSelection::Default, Align::Min);
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(2.0, 2.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words));
    let elided = galley.elided;
    if ui.is_rect_visible(rect) {
        metal::outlined(ui.painter(), rect.min + vec2(1.0, 1.0), galley, colour);
    }
    if elided { response.hover_tip(words) } else { response }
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
    use crate::app::driven::{Driven, in_every_language};
    use clap::Parser;
    use std::path::PathBuf;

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

    /// USE ITS MODS puts a battle's mods in the place of the player's own, once for all it seemed:
    /// as its game ends the player's are offered back, in their order, for as long as they do not
    /// say; after another battle with mods of its own, still the player's.
    #[test]
    fn the_players_own_mods_are_offered_back_after_a_battle_with_others() {
        let (root, ctx, mut app) = app_in("mods_back");
        ctx.enable_accesskit();
        for id in ["mine", "other", "theirs", "more"] {
            // (Units of its own: a mod of maps or words alone stays on whatever the battle's are.)
            std::fs::create_dir_all(root.join("mods").join(id).join("units")).unwrap();
            std::fs::write(root.join("mods").join(id).join("units").join(format!("{id}.fbi")), "[UNITINFO]{}").unwrap();
            std::fs::write(root.join("mods").join(id).join("mod.toml"), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\n")).unwrap();
        }
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES { std::fs::write(game.join(file), b"").unwrap(); }
        app.config.game_dir = Some(game);
        app.config.mods.enabled = vec!["other".into(), "mine".into()];
        app.config.launcher.on_play = ta_config::OnPlay::Stay;
        app.store.flush(&mut app.config).unwrap();
        app.refresh_mods();
        crate::launch::stand_in::game_that_ends(true);
        let clock = std::cell::Cell::new(0.0);
        let frame = |app: &mut LauncherApp, seconds: f64, input: egui::RawInput| {
            clock.set(clock.get() + seconds);
            let input = egui::RawInput { time: Some(clock.get()), screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1120.0, 720.0))), ..input };
            let mut frame = eframe::Frame::_new_kittest();
            let mut output = ctx.run_ui(input, |ui| {
                eframe::App::logic(app, ui.ctx(), &mut frame);
                eframe::App::ui(app, ui, &mut frame);
            });
            output.textures_delta.clear();
            output
        };
        let fight = |app: &mut LauncherApp, id: &str| {
            let path = root.join("saves").join(format!("{id}.tasav"));
            std::fs::write(&path, b"").unwrap();
            let its = ta_config::records::RecordMod { id: id.into(), name: id.into(), version: "1".into(), digest: [1; 16] };
            app.open_battle(Record { path, title: id.into(), length: 300, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: Some(vec![its]) }, "--load");
            app.choose_for_battle(BattleChoice::Switch);
            frame(app, 0.1, Default::default());
            assert!(app.game.is_running(), "{:?}", app.game);
            assert_eq!(app.config.mods.enabled, [id]);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while app.game.is_running() && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(10));
                frame(app, 0.01, Default::default());
            }
            assert!(!app.game.is_running());
        };
        // What the player reads and may press, `seconds` later.
        let shown = |app: &mut LauncherApp, seconds: f64| {
            let output = frame(app, seconds, Default::default());
            let texts = texts_of(&output);
            let says = |words: &str| texts.iter().any(|(text, _)| text == words);
            (says("Your mods were changed for the battle.") && says("UNDO"), says("SAVE AS SET…"), output)
        };
        fight(&mut app, "theirs");
        let (offered, set, _) = shown(&mut app, 0.5);
        assert!(offered && set, "beside the offer to keep the battle's as a set");
        fight(&mut app, "more");
        for _ in 0..3 { shown(&mut app, 60.0); }
        let (offered, _, output) = shown(&mut app, 60.0);
        assert!(offered, "held until the player says, however long they were away");
        frame(&mut app, 0.1, press(&output, "UNDO"));
        assert_eq!(app.config.mods.enabled, ["other", "mine"], "the player's own, not the first battle's");
        assert!(!shown(&mut app, 0.5).0, "once");
        // Put back by hand: nothing left to offer.
        fight(&mut app, "theirs");
        assert!(shown(&mut app, 0.5).0);
        app.config.mods.enabled = vec!["other".into(), "mine".into()];
        assert!(!shown(&mut app, 0.5).0);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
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
    /// of a battle's picture, what a press does, which battle it is and how things stand there.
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
        for words in ["DETECTED CONTENT", "Base game: found", "Battle Tactics: not found", "Movies: not found", "YOUR BATTLES"] {
            assert!(labels.contains(&words), "{words:?} in {labels:?}");
        }
        assert!(!labels.contains(&"Not present") && !labels.contains(&"OK"), "the rows' marks say nothing their words do not: {labels:?}");
        let buttons: Vec<&str> = nodes.iter().filter(|(_, node)| node.role() == Role::Button).filter_map(|(_, node)| node.label()).collect();
        let named = "CONTINUE · Coast To Coast · 2 players · 12:34 · just now · AUTOSAVE";
        assert_eq!(buttons.iter().filter(|&&label| label == named).count(), 2, "{buttons:?}");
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
        app.has_fought();
        let draw = |app: &mut LauncherApp, standing: Standing, input: egui::RawInput| {
            let ways = app.battle_ways();
            let mut output = ctx.run_ui(input, |ui| { app.hero_buttons(ui, standing, false, 270.0, false, &ways); });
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

    /// What stands under the Play button, in the order the player is likeliest to want it: a saved game to
    /// go on with (never one whose battle is over), else the last skirmish again, and the day's map. Back
    /// from a battle, first what comes after it, and its replay.
    #[test]
    fn the_battles_under_play_are_what_the_player_wants_next() {
        use super::super::debrief::tests::battle;
        let (root, _ctx, mut app) = app_in("ways");
        let record = |name: &str, at: u64| Record {
            path: root.join(name), title: "Coast To Coast — ARM".into(), length: 1454, when: std::time::UNIX_EPOCH + std::time::Duration::from_secs(at), autosave: false, playable: true, current: true, mods: None,
        };
        let told = |app: &LauncherApp| app.battle_ways().iter().map(|way| match way {
            BattleWay::Continue(save) => format!("continue {}", save.path.file_stem().unwrap().to_string_lossy()),
            BattleWay::Rematch(rematch) => format!("rematch {}", rematch.map),
            BattleWay::Mission(next) => format!("mission {:?}", next.as_ref().map(|next| next.index)),
            BattleWay::Watch(replay) => format!("watch {}", replay.path.file_stem().unwrap().to_string_lossy()),
            BattleWay::Day(map) => format!("day {map}"),
            BattleWay::Lessons => "lessons".into(),
            BattleWay::First(map) => format!("first {map}"),
        }).collect::<Vec<_>>();
        app.has_fought();
        assert!(told(&app).is_empty());
        app.day.map = Some("Sapphire Reach".into());
        app.battles.rematch = Some(battles::Rematch { map: "Metal Heck".into(), players: 4 });
        assert_eq!(told(&app), ["rematch Metal Heck", "day Sapphire Reach"]);
        (app.battles.save, app.battles.older_saves) = (Some(record("autosave.tasav", 300)), vec![record("mine.tasav", 200)]);
        assert_eq!(told(&app), ["continue autosave", "day Sapphire Reach"]);
        // (The autosave's battle was won since: the one left in the middle is what there is to go on with.)
        app.debriefs.set_over(&[&root.join("autosave.tasav")]);
        assert_eq!(told(&app), ["continue mine", "day Sapphire Reach"]);
        app.battles.older_saves.clear();
        assert_eq!(told(&app), ["rematch Metal Heck", "day Sapphire Reach"]);
        // Back from a battle: again, or to watch it; one left in the middle after it comes first.
        app.battles.older_saves = vec![record("mine.tasav", 200)];
        app.debriefs.tell(battle("a", MatchMode::Skirmish, 250, true, true), Some(record("fought.tarep", 250)));
        assert_eq!(told(&app), ["continue autosave", "rematch Metal Heck", "watch fought", "day Sapphire Reach"]);
        app.battles.save = Some(record("mine.tasav", 200));
        assert_eq!(told(&app), ["rematch Metal Heck", "watch fought", "day Sapphire Reach"]);
        assert_eq!(app.way_maps().iter().map(|field| field.map.as_str()).collect::<Vec<_>>(), ["Metal Heck", "Coast To Coast"]);
        // From a mission: the campaign goes on, its place kept while that is looked for.
        app.debriefs.tell(battle("b", MatchMode::Campaign, 250, true, true), None);
        assert_eq!(told(&app), ["mission None", "day Sapphire Reach"]);
        app.battles.want_next_mission(None, None, &[], Vec::new);
        assert_eq!(told(&app), ["day Sapphire Reach"], "the campaign is over");
        app.battles.next_mission = Some(battles::NextMission { campaign: "arm campaign".into(), title: "Arm Campaign".into(), index: 18, missions: 25 });
        assert_eq!(told(&app), ["mission Some(18)", "day Sapphire Reach"]);
        // (Another start puts it away.)
        app.debriefs.dismiss();
        assert_eq!(told(&app), ["continue mine", "day Sapphire Reach"]);
        // After a crash, the battle it was: gone on with from its autosave, or watched to the crash.
        let started = std::time::UNIX_EPOCH + std::time::Duration::from_secs(280);
        app.battles.save = Some(Record { autosave: true, ..record("autosave.tasav", 300) });
        app.battles.replay = Some(record("crashed.tarep", 310));
        let crash = crate::launch::Crash { report: root.join("crash.txt"), message: "boom".into(), replay: Some(root.join("crashed.tarep")) };
        app.game = GameState::Exited { code: Some(101), success: false, ran_for: std::time::Duration::from_secs(30), started, log: None, crash: Some(crash), error: None, api: None };
        app.debriefs.set_over(&[]);
        assert_eq!(told(&app), ["continue autosave", "watch crashed", "day Sapphire Reach"]);
        // (Neither of them there: what there is without a crash.)
        (app.battles.save, app.battles.replay) = (None, None);
        assert_eq!(told(&app), ["continue mine", "day Sapphire Reach"]);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Started for a battle from its button on the taskbar, or called for one while it runs, the launcher
    /// goes on with it from its Play page; not over a question, nor where no battle can start: then it
    /// says why. The menu there has the ways there are.
    #[test]
    fn it_goes_on_with_the_battle_it_was_started_for() {
        let (mut launcher, ..) = crate::app::driven::Driven::new("go_on", &["Commander"], vec2(1120.0, 720.0));
        assert_eq!(launcher.app.ways_to_go(), Some(Vec::new()), "no game to play");
        launcher.with_a_game();
        launcher.app.has_fought();
        launcher.until(|d| d.app.day.map.is_some() && !d.app.debriefs.reading());
        assert_eq!(launcher.app.ways_to_go(), Some(vec![Go::MapOfTheDay]));
        let path = launcher.root.join("mine.tasav");
        std::fs::write(&path, b"a saved game").unwrap();
        launcher.app.battles.save = Some(Record { path: path.clone(), title: "Coast To Coast — ARM".into(), length: 1454, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: None });
        launcher.app.battles.rematch = Some(battles::Rematch { map: "Metal Heck".into(), players: 4 });
        assert_eq!(launcher.app.ways_to_go(), Some(vec![Go::Continue, Go::Rematch, Go::MapOfTheDay]));
        // (What it would start with, in place of starting it.)
        let ctx = launcher.ctx.clone();
        let asked = |app: &mut LauncherApp, go| {
            app.go = Some(go);
            app.go_on(&ctx);
            assert_eq!(app.go, None, "once");
            std::mem::take(&mut app.actions)
        };
        launcher.app.actions.clear();
        assert!(matches!(&asked(&mut launcher.app, Go::Continue)[..], [Action::PlayWith(args)] if args[0] == "--load" && args[1] == path.as_os_str()));
        assert!(matches!(&asked(&mut launcher.app, Go::Rematch)[..], [Action::PlayWith(args)] if args.iter().any(|arg| arg == "--rematch")));
        let day = launcher.app.day.map.clone().unwrap();
        assert!(matches!(&asked(&mut launcher.app, Go::MapOfTheDay)[..], [Action::QuickBattle(map)] if *map == day));
        // From another page: its Play page first, a frame before it starts.
        launcher.app.page = crate::app::Page::About;
        launcher.app.go = Some(Go::Continue);
        launcher.app.go_on(&ctx);
        assert_eq!((launcher.app.go, launcher.app.page, launcher.app.actions.len()), (Some(Go::Continue), crate::app::Page::Play, 0));
        launcher.app.go_on(&ctx);
        assert_eq!((launcher.app.go, launcher.app.actions.len()), (None, 1));
        launcher.app.actions.clear();
        // The saved game's battle has been fought to its end since: known in a moment, and waited for.
        launcher.app.look_at_battles(Some(std::time::SystemTime::now()));
        launcher.app.go = Some(Go::Continue);
        launcher.app.go_on(&ctx);
        assert_eq!((launcher.app.go.take(), launcher.app.ways_to_go(), launcher.app.actions.len()), (Some(Go::Continue), None, 0));
        launcher.until(|d| !d.app.debriefs.reading());
        launcher.app.debriefs.set_over(&[&path]);
        assert!(asked(&mut launcher.app, Go::Continue).is_empty());
        assert_eq!(launcher.app.ways_to_go(), Some(vec![Go::Rematch, Go::MapOfTheDay]));
        // Asked something, nothing starts under the question, then or later.
        launcher.app.show_shortcuts = true;
        assert!(asked(&mut launcher.app, Go::Rematch).is_empty());
        launcher.app.show_shortcuts = false;
        // Gone since: said so.
        launcher.app.battles.rematch = None;
        assert!(asked(&mut launcher.app, Go::Rematch).is_empty());
        assert!(launcher.app.last_notice_words().is_some_and(|(words, _)| words.contains("no longer there")));
        launcher.done();
    }

    /// A newcomer has the lessons under Play, and a first battle: the day's map, small and on dry land,
    /// against one easy opponent, straight into it. A game they left in the middle comes first.
    #[test]
    fn a_newcomer_is_led_to_the_lessons_and_a_first_battle() {
        let (root, ctx, mut app) = app_in("newcomer");
        ctx.enable_accesskit();
        app.day.map = Some("Mossvale".into());
        assert_eq!(app.battle_ways(), [BattleWay::Lessons, BattleWay::First("Mossvale".into())]);
        assert!(app.way_maps().is_empty(), "their pictures are the poster's and the day's own");
        let draw = |app: &mut LauncherApp, input: egui::RawInput| {
            let ways = app.battle_ways();
            let mut output = ctx.run_ui(input, |ui| { app.hero_buttons(ui, Standing::Ready, false, 270.0, false, &ways); });
            output.textures_delta.clear();
            output
        };
        let pressed = |app: &mut LauncherApp, name: &str| {
            draw(app, Default::default());
            let output = draw(app, Default::default());
            draw(app, press(&output, name));
            match app.actions.drain(..).collect::<Vec<_>>().as_slice() {
                [Action::PlayWith(args)] => args.iter().map(|arg| arg.to_string_lossy().into_owned()).collect::<Vec<_>>(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(pressed(&mut app, "NEW HERE? · TUTORIAL"), ["--skip-intro", "--open", "tutorial"]);
        // (However the quick battles of the Maps page are set.)
        app.config.maps.quick_battle.difficulty = "hard".into();
        app.config.maps.quick_battle.opponents = 3;
        let args = pressed(&mut app, "YOUR FIRST BATTLE · Mossvale");
        assert_eq!(args[..args.len() - 1], ["--map", "Mossvale", "--side", "ARM", "--opponents", "1", "--difficulty", "easy", "--seed"]);
        let save = Record { path: root.join("saves/first.tasav"), title: "Mossvale — ARM".into(), length: 90, when: std::time::SystemTime::now(), autosave: true, playable: true, current: true, mods: None };
        app.battles.save = Some(save.clone());
        assert_eq!(app.battle_ways(), [BattleWay::Continue(save), BattleWay::Lessons, BattleWay::First("Mossvale".into())]);
        // (Once they have fought one, the page is as any other commander's.)
        app.has_fought();
        app.battles.save = None;
        assert_eq!(app.battle_ways(), [BattleWay::Day("Mossvale".into())]);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The launcher as it stands after a game that crashed, its autosave and its replay there.
    fn crashed(launcher: &mut Driven) {
        let root = launcher.root.clone();
        let started = std::time::SystemTime::now() - std::time::Duration::from_secs(900);
        let record = |name: &str, autosave| Record { path: root.join(name), title: "Coast To Coast — ARM".into(), length: 600, when: started + std::time::Duration::from_secs(600), autosave, playable: true, current: true, mods: None };
        launcher.app.battles.save = Some(record("autosave.tasav", true));
        launcher.app.battles.replay = Some(record("crashed.tarep", false));
        let crash = crate::launch::Crash { report: root.join("crash.txt"), message: "thread 'main' panicked at the disco: the ball fell off its hook".into(), replay: Some(root.join("crashed.tarep")) };
        launcher.app.game = GameState::Exited { code: Some(101), success: false, ran_for: std::time::Duration::from_secs(754), started, log: Some(root.join("game.log")), crash: Some(crash), error: None, api: None };
    }

    /// Whatever the window's size and the interface's scale, PLAY is whole on the first screen, over where the
    /// page fades at its foot, and none of the banner's words are over others: for a newcomer, for anyone
    /// else, after a crash, back from a battle, with the mods at odds. In every language. (In the smallest
    /// window, the interface half as large again, the banner's words pushed it under the fold.)
    #[test]
    fn play_is_whole_on_the_first_screen() {
        use super::super::debrief::tests::battle;
        in_every_language("pages::play::tests::play_is_whole_on_the_first_screen", || {
            let (mut launcher, _, _) = Driven::new("play_in_sight", &["Commander"], vec2(940.0, 600.0));
            launcher.with_a_game();
            launcher.app.day.map = Some("Sapphire Reach".into());
            let states: [(&str, fn(&mut Driven)); 5] = [
                ("a newcomer", |_| {}),
                ("ready", |launcher| launcher.app.has_fought()),
                ("back from a battle", |launcher| launcher.app.debriefs.tell(battle("a", MatchMode::Skirmish, 250, true, true), None)),
                ("the mods at odds", |launcher| {
                    launcher.app.debriefs.dismiss();
                    launcher.app.config.mods.enabled = vec!["gone".into()];
                    launcher.app.mods.refresh(&launcher.app.config.mods.enabled);
                }),
                ("a crash", crashed),
            ];
            for (state, put) in states {
                put(&mut launcher);
                for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(940.0, 600.0), 2.0), (vec2(1120.0, 720.0), 1.5), (vec2(1920.0, 1080.0), 2.0)] {
                    (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                    for _ in 0..3 { launcher.settle(); }
                    let play = launcher.play().unwrap_or_else(|| panic!("PLAY, {state} at {pixels:?} x{scale}")).rect;
                    let view = launcher.words.iter().find(|word| play.contains_rect(word.rect)).expect("its word").view;
                    assert!(play.top() >= view.top() && play.bottom() <= view.bottom() - PAGE_FADES + 0.5, "{state} at {pixels:?} x{scale}: PLAY {play:?} in {view:?}");
                    let over = launcher.collisions();
                    assert!(over.is_empty(), "{state} at {pixels:?} x{scale}: {over:?}");
                }
            }
            launcher.done();
        });
    }

    /// The posters are whole on the first screen, their names with them, whatever hangs from the banner: the
    /// news, how the game was set up on the first start, what there is to try after a crash. In every
    /// language, down to a page 414 points high. (On a screen at twice the size the news pushed their names
    /// under the fold.)
    #[test]
    fn the_posters_are_whole_on_the_first_screen_whatever_hangs_from_the_banner() {
        in_every_language("pages::play::tests::the_posters_are_whole_on_the_first_screen_whatever_hangs_from_the_banner", || {
            let (mut launcher, _, _) = Driven::new("posters_in_sight", &["Commander"], vec2(1120.0, 720.0));
            launcher.with_a_game();
            launcher.app.has_fought();
            launcher.app.day.map = Some("Sapphire Reach".into());
            let states: [(&str, fn(&mut Driven)); 4] = [
                ("nothing", |_| {}),
                ("the news", |launcher| launcher.app.news = Some(crate::news::Release { version: "9.9.9".into(), date: String::new(), summary: "Far more can be given a key of your own, turning and moving the view among them, and buildings can be planned over trees, rocks and wrecks.".into() })),
                ("the first start", |launcher| {
                    let computer = ta_config::hardware::Hardware { gpu: "Test GPU".into(), threads: 8, ..Default::default() };
                    launcher.app.first_run = Some(crate::app::FirstRun { computer, level: ta_config::Preset::High, size: (1920, 1080), language: Some("Deutsch".into()) });
                }),
                ("a crash", crashed),
            ];
            for (state, put) in states {
                put(&mut launcher);
                for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(1120.0, 720.0), 1.0), (vec2(1600.0, 900.0), 1.0), (vec2(1920.0, 1080.0), 2.0), (vec2(2560.0, 1440.0), 1.0)] {
                    (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                    for _ in 0..3 { launcher.settle(); }
                    for name in ["SKIRMISH", "CAMPAIGN", "SCENARIOS", "CONQUEST", "MULTIPLAYER", "TUTORIAL"].map(t) {
                        let poster = launcher.spoken.iter().find(|control| control.role == egui::accesskit::Role::Button && control.name == name).map(|control| control.rect).unwrap_or_else(|| panic!("{name}, {state} at {pixels:?} x{scale}"));
                        let word = launcher.words.iter().find(|word| word.text == name && poster.contains_rect(word.rect)).unwrap_or_else(|| panic!("{name} on its poster, {state} at {pixels:?} x{scale}: {poster:?}"));
                        assert!(poster.bottom() <= word.view.bottom() - PAGE_FADES + 0.5, "{state} at {pixels:?} x{scale}: {name} {poster:?} in {:?}", word.view);
                    }
                    let over = launcher.collisions();
                    assert!(over.is_empty(), "{state} at {pixels:?} x{scale}: {over:?}");
                }
            }
            launcher.done();
        });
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
            let mut output = ctx.run_ui(input, |ui| app.hero_words(ui, Standing::Ready, Says::All, 240.0, 620.0, PANEL));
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
        app.hero.shown = Some(crate::hero::Shown { map: "Moon Base".into(), source: crate::hero::Source::OfTheDay, picture, kept: None, file: None, land: crate::relief::Source::installed(std::path::Path::new(""), None, "Moon Base", Vec::new()), since: -10.0 });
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
        app.battles.replay = Some(Record { path: root.join("replays/a.tarep"), title: "A".into(), length: 60, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: None });
        // (The next mission is looked for after the others are there, and moves none of them as it
        // comes: a click meant for the saves landed on it.)
        let places = |app: &mut LauncherApp| {
            let mut nodes = frame(app, Vec::new());
            for _ in 0..2 { nodes = frame(app, Vec::new()); }
            let places: Vec<_> = ["REMATCH", "ALL SAVES AND REPLAYS"].iter().map(|way| nodes.iter().find(|(_, n)| n.label() == Some(way)).and_then(|(_, n)| n.bounds()).unwrap_or_else(|| panic!("{way}"))).collect();
            (places, nodes)
        };
        let (before, _) = places(&mut app);
        app.battles.next_mission = Some(battles::NextMission { campaign: "arm campaign".into(), title: "Arm Campaign".into(), index: 18, missions: 25 });
        let (after, mut nodes) = places(&mut app);
        assert_eq!(before, after);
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

    /// NEXT MISSION and what it says of the campaign stay beside each other on one line, however
    /// wide the window and however long the words before them (the last of the row, the words went
    /// on at the start of the next line in German).
    #[test]
    fn the_next_mission_goes_with_its_words() {
        let (root, ctx, mut app) = app_in("next_mission");
        let drawn = |app: &mut LauncherApp, width: i32| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width as f32, 1600.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.battles_card(ui));
            output.textures_delta.clear();
            texts_of(&output)
        };
        // (Asked for by the card's first frame; here told.)
        drawn(&mut app, 440);
        app.battles.next_mission = Some(battles::NextMission { campaign: "arm campaign".into(), title: "Arm Campaign".into(), index: 18, missions: 25 });
        for (map, others) in [("Coast To Coast", true), ("The Pass of a Thousand Sorrows", true), ("", false)] {
            app.battles.rematch = others.then(|| battles::Rematch { map: map.into(), players: 3 });
            app.battles.replay = others.then(|| Record { path: root.join("replays/a.tarep"), title: "A".into(), length: 60, when: std::time::SystemTime::now(), autosave: false, playable: true, current: true, mods: None });
            for width in (440..1240).step_by(20) {
                drawn(&mut app, width);
                let texts = drawn(&mut app, width);
                let at = |words: &str| texts.iter().find(|(text, _)| text == words).unwrap_or_else(|| panic!("{words:?} at {width}: {texts:?}")).1;
                let (button, words) = (at("NEXT MISSION"), at("Arm Campaign · mission 19 of 25"));
                // (One line, the button's.)
                assert!(words.height() < 40.0 && (words.center().y - button.center().y).abs() < 6.0, "{map:?} at {width}: {button:?} {words:?}");
            }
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
            app.first_run = None;
            app.news = Some(crate::news::Release { version: "9.9.9".into(), date: String::new(), summary: summary.into() });
            let banner = Rect::from_min_size(pos2(20.0, 20.0), vec2(width, 240.0));
            let frame = |app: &mut LauncherApp, events: Vec<egui::Event>| {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width + 40.0, 800.0))), events, ..Default::default() };
                let mut bottom = 0.0;
                ta_ui::motion::set_reduced(&ctx, true);
                let mut output = ctx.run_ui(input, |ui| {
                    ui.allocate_rect(banner, Sense::hover());
                    app.banner_strip(ui, banner);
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
        app.first_run = None;
        app.news = Some(crate::news::Release { version: "9.9.9".into(), date: String::new(), summary });
        app.battles.save = None;
        app.battles.replay = None;
        app.browse_error = Some((root.clone(), vec!["totala1.hpi".into()]));
        for ready in [true, false] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1800.0, 2400.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| if ready { app.banner_strip(ui, Rect::from_min_size(egui::Pos2::ZERO, vec2(1800.0, 300.0))); app.battles_card(ui); } else { app.start_page(ui, None); });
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
                    if ready { app.ready_hero(ui); app.battles_card(ui); } else { app.start_page(ui, None); }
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
