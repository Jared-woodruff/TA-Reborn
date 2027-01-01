//! The Play page's first screen, with the game found: the great screen with the land the player last fought on, or the
//! map of the day; beside it the battles to go on with, what the game starts with, each line the way to its page, and
//! PLAY; and under them the ways into the game, in one frame. What wants telling (a game under way, one that went wrong,
//! mods at odds, the battle just fought) has a bay at the great screen's foot: nothing is written over the land itself.
//! Where all of it stands is [`super::ready_plan`]'s, what it says and does [`super::play`]'s.

use std::sync::Arc;
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Galley, Id, Layout, Painter, Pos2, Rangef, Rect, Response, RichText, Sense, Shape, TextStyle, TextWrapMode, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, WidgetType, pos2, vec2};
use ta_ui::i18n::{n, t, tf, upper_name};
use ta_ui::steel::{self, Lamp, Piece, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::deck::{self, Mode};
use super::land::{Scene, Stage};
use super::play::{BattleWay, Line, MODES, ModeIn, PAGE_FADES, Standing};
use super::posters;
use super::ready_plan::{Asked, Plan};
use super::start::Landing;
use crate::app::{Action, FramePlan, LauncherApp};
use crate::battles;
use crate::library::screen::{WASH, by, heat, level_with, standing_on, wash};
use crate::modlist::Resolution;
use crate::theme::*;
use crate::widgets::{self, ActionButton, PlayState};

/// The moment the great screen's animations are held at in a capture: the radar's scan has just crossed (a second time)
/// and its contacts are still alight, and every picture of the page is alike.
const HELD_AT: f64 = 15.3;
/// A bay is at least this large where it has a line on what it is under its name.
const TELLS: Vec2 = vec2(168.0, 148.0);

/// What is told in the bay at the great screen's foot, set before the screen is drawn: how tall it is goes by it.
#[derive(Default)]
struct Telling {
    /// How things stand.
    heading: Option<(Arc<Galley>, String)>,
    /// What there is to say of it, whole in its tooltip where it is cut short.
    lines: Vec<(Arc<Galley>, String)>,
    remedy: Option<Remedy>,
    /// The figures of the battle just fought; beside the rest, where there is the room, else under it.
    figures: Option<bool>,
    tall: f32,
}

/// The way on from there: a button of its own, apart from the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Remedy {
    EndGame,
    PutItRight,
    FixIt,
}

impl Remedy {
    fn button(self) -> ActionButton<'static> {
        match self {
            Remedy::EndGame => ActionButton::danger("END GAME"),
            Remedy::PutItRight => ActionButton::secondary("PUT IT RIGHT"),
            Remedy::FixIt => ActionButton::secondary("FIX IT"),
        }
        .height(30.0)
    }

    fn tip(self) -> &'static str {
        match self {
            Remedy::EndGame => t("Close the game at once, if it has stopped responding"),
            Remedy::PutItRight => t("The Profile page: start a fresh career, the damaged record kept, or try reading it again"),
            Remedy::FixIt => t("The mods that are on, in the order they load: what is wrong is shown there, with what puts it right"),
        }
    }
}

/// A picture filling `rect`, as bright as it is lit (`hot`): at rest it has `light` of its light.
fn window_on(ui: &Ui, texture: &TextureHandle, rect: Rect, hot: f32, light: f32) {
    let uv = deck::window(texture.size_vec2(), rect, 1.0, Vec2::ZERO);
    ui.painter().image(texture.id(), rect, uv, Color32::from_gray((255.0 * egui::lerp(light..=1.0, hot)) as u8));
}

/// A small triangle that points on, its middle at `at`.
fn onward(painter: &Painter, at: Pos2, size: f32, colour: Color32) {
    let points = [(-0.6, -1.0), (1.0, 0.0), (-0.6, 1.0)].map(|(x, y)| at + vec2(x, y) * size);
    painter.add(Shape::convex_polygon(points.map(|p| p + vec2(1.0, 1.0)).to_vec(), Color32::from_black_alpha(170), egui::Stroke::NONE));
    painter.add(Shape::convex_polygon(points.to_vec(), colour, egui::Stroke::NONE));
}

impl LauncherApp {
    /// All of the first screen but the ways into the game, and what hangs under it. Where the rest of it stands
    /// ([`Self::ways_in`]).
    pub(super) fn ready_screen(&mut self, ui: &mut Ui) -> Plan {
        let ctx = ui.ctx().clone();
        let window = FramePlan::of(&ctx);
        let margin = crate::app::page_margin(window.compact);
        // (On its land it tells of the start itself: [`Self::paint_launch`] has the other pages.)
        let deploying = self.stage() == Stage::Deploying && self.has_land();
        // (A film shows a launch without a game: it stands as one under way.)
        let standing = if deploying { Standing::Running } else { self.standing() };
        let ways = self.battle_ways();
        let lines = self.starts_with();
        let (width, weight) = (ui.available_width(), window.weight());
        let sight = ui.clip_rect().height() - margin - PAGE_FADES;
        let (strip, open) = self.strip_room(&ctx);
        let card = self.update_room(&ctx);
        let waiting = ways.iter().take_while(|way| way.waits()).count();
        let asked = |told: f32| Asked { width, sight, weight, ways: ways.len(), waiting, lines: lines.len(), told, strip, open, card };
        // (What is told is set in the great screen's width, which does not go by it.)
        let told = self.telling(ui, standing, deploying, Plan::new(&asked(0.0)).screen.width(), weight);
        let plan = Plan::new(&asked(told.tall));
        self.land.ways = ways[..plan.ways.len()].to_vec();

        let room = vec2(width, plan.foot - ui.spacing().item_spacing.y);
        let at = ui.allocate_exact_size(room, Sense::hover()).0.min.round_ui();
        // (As the page with no game found has just given way to it, the great screen comes down to its own size from the
        // whole of the first one, and the rest comes in.)
        let landing = self.start.landing(&ctx);
        let come = landing.as_ref().map_or(1.0, Landing::words);
        let mut around = ui.new_child(UiBuilder::new().id(Id::new("launcher_ready")).max_rect(Rect::from_min_size(at, room)));
        around.multiply_opacity(come);
        self.title_row(&around, at, &plan, standing, deploying, ways.first());
        self.links(&around, at, &plan, window.page);
        self.great_screen(ui, at, &plan, standing, told, landing.as_ref());
        self.battles_bays(&mut around, at, &plan, &ways, standing);
        self.starts_with_table(&mut around, at, &plan, &lines);
        self.play_control(&mut around, at, &plan, standing);
        self.hung_strip(&mut around, at, &plan);
        plan
    }

    /// The title, how things stand at the great screen's right end, and what the first of the battles beside it is.
    fn title_row(&self, ui: &Ui, at: Pos2, plan: &Plan, standing: Standing, deploying: bool, first: Option<&BattleWay>) {
        let (painter, k) = (ui.painter(), plan.weight);
        let line = at.y + plan.line;
        let says = |id: &str, rect: Rect, words: &str| {
            let response = ui.interact(rect, Id::new(("launcher_ready_says", id)), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
            response
        };
        let caption = |words: &str, room: f32| widgets::fitted_galley(ui, |size| RichText::new(words).font(label(size)), plan.caption, room, 0.8);

        // How things stand: lamps, and words to them where all is well or the game is on its way.
        let light = match standing {
            Standing::Career | Standing::WentWrong => Lamp::Red,
            Standing::LoadOrder => Lamp::Amber,
            Standing::Debrief if self.debriefs.shown().is_some_and(|debrief| !debrief.battle.counters.won) => Lamp::Red,
            _ => Lamp::Green,
        };
        let middle = line - 9.0 * k;
        let tall = by(k, 13.0, 17.0).round();
        let end = at.x + if plan.beside { plan.screen.max.x - 26.0 * k } else { plan.screen.max.x - 4.0 };
        let lamps = Rect::from_min_size(pos2(end - 26.0, middle - tall / 2.0), vec2(26.0, tall)).round_ui();
        let title = self.title(standing, deploying);
        let room = lamps.min.x - by(k, 12.0, 20.0) - at.x - 4.0;
        let set = |size: f32| RichText::new(&*title).font(display(size));
        let heading = widgets::fitted_galley(ui, set, plan.title, room, 0.6);
        let status = match standing {
            Standing::Ready => Some(t("ALL SYSTEMS GO")),
            Standing::Running if deploying => Some(t("TA REBORN IS STARTING")),
            _ => None,
        };
        if let Some(status) = status {
            let words = caption(status, f32::INFINITY);
            let left = lamps.min.x - 11.0 - words.size().x;
            // (Beside the title, where both are whole.)
            if at.x + 4.0 + heading.size().x + by(k, 18.0, 30.0) <= left {
                let place = level_with(&words, left, middle);
                says("status", Rect::from_min_size(place, words.size()), status);
                metal::outlined(painter, place, words, CREAM);
            } else {
                says("status", lamps, status);
            }
        }
        let mut works = Works::new(ui.ctx(), 1.0);
        let (moving, time) = (!motion::still(ui.ctx()), ui.input(|i| i.time) as f32);
        for lamp in 0..4 {
            let on = match standing {
                Standing::Running if deploying && moving => (1.0 - (time * 7.0 - lamp as f32).rem_euclid(7.0) / 3.0).clamp(0.12, 1.0),
                Standing::Running if moving => 0.7 + 0.3 * (time * 2.4).sin(),
                _ => 1.0,
            };
            works.one_lamp(Rect::from_min_size(lamps.min + vec2(7.0 * lamp as f32, 0.0), vec2(5.0, tall)), on, light);
        }
        if standing == Standing::Running {
            // (The time ticks over each second.)
            if moving { motion::next_frame(ui.ctx(), Duration::from_millis(33)); } else { ui.ctx().request_repaint_after(Duration::from_secs(1)); }
        }
        painter.add(works.done());
        let place = standing_on(&heading, at.x + 4.0, line);
        let whole = !heading.elided;
        let response = says("title", Rect::from_min_size(place, heading.size()), &title);
        metal::embossed(painter, place, heading, TEXT_BRIGHT);
        if !whole { response.hover_tip(title.to_string()); }

        // What the first of the battles is; in a narrow page it says so itself.
        if plan.beside && let (Some(rect), Some(told)) = (plan.ways.first(), first.and_then(|way| self.told_of(way)).filter(|_| !self.debriefs.reading())) {
            // (In line with the switch's name, where that stands under it.)
            let under = plan.over_switch().and(plan.table).is_some_and(|table| (table.min.x - rect.min.x).abs() < 1.0);
            let x = if under { rect.min.x + super::experience::named_in(plan.weight) } else { plan.over(*rect).x };
            let words = caption(told.caption, rect.max.x - x - 4.0);
            let place = level_with(&words, at.x + x, middle);
            metal::outlined(painter, place, words, CREAM);
        }
    }

    /// What the page is headed with.
    fn title(&self, standing: Standing, deploying: bool) -> String {
        match standing {
            Standing::Running if deploying => t("DEPLOYING COMMANDER").to_string(),
            Standing::Running => t("GAME RUNNING").to_string(),
            Standing::Career => t("CAREER NEEDS ATTENTION").to_string(),
            Standing::WentWrong => super::play::outcome_title(&self.game).to_string(),
            Standing::LoadOrder => t("MODS NEED ATTENTION").to_string(),
            Standing::Debrief if let Some(debrief) = self.debriefs.shown() => debrief.outcome().0.to_string(),
            _ => Some(self.welcome()).filter(|welcome| self.newcomer() && !welcome.is_empty()).unwrap_or_else(|| t("READY FOR DEPLOYMENT").to_string()),
        }
    }

    /// The conduits that join the great screen to the battles and to PLAY, and PLAY to the window's side (`page`: the
    /// room for a page in it).
    fn links(&self, ui: &Ui, at: Pos2, plan: &Plan, page: Rect) {
        let Some((from, to)) = plan.joints().map(|(from, to)| (at.x + from, at.x + to)) else { return };
        let clip = ui.clip_rect();
        let painter = ui.painter().with_clip_rect(clip.with_max_x(page.max.x.max(clip.max.x)));
        let mut works = Works::new(ui.ctx(), plan.weight);
        let sleeve = 8.0 * plan.weight;
        let screen = plan.screen.y_range().shrink(plan.reach);
        let play = plan.play.center().y;
        for y in plan.ways.first().or(plan.table.as_ref()).map(|way| way.center().y).into_iter().chain([play]).filter(|y| screen.contains(*y)) {
            works.conduit(pos2(from, at.y + y), pos2(to, at.y + y));
            for x in [from + sleeve, to - sleeve] { works.put(Piece::SleeveH, pos2(x, at.y + y)); }
        }
        let end = at.x + plan.play.max.x;
        works.conduit(pos2(end - 2.0, at.y + play), pos2(page.max.x + 20.0, at.y + play));
        works.put(Piece::SleeveH, pos2(end + 4.0, at.y + play));
        painter.add(works.done());
    }

    /// The great screen: a battle of the player's own game, once it has taken its picture ([`super::battle_pictures`]). Else,
    /// and to tell of a battle just fought and of the game as it starts, the land in relief at dusk ([`super::land`]); where
    /// there can be no reliefs, the player's last photo, else the map from above under a radar's scan; else a radar scope.
    /// At its foot what wants telling (`told`), and on its lower conduit where the picture is from.
    fn great_screen(&mut self, ui: &mut Ui, at: Pos2, plan: &Plan, standing: Standing, told: Telling, landing: Option<&Landing>) {
        let ctx = ui.ctx().clone();
        let own = plan.screen.translate(at.to_vec2());
        let path = landing.map_or(own, |landing| landing.frame(at, own)).round_ui();
        let painter = ui.painter().clone();
        let mut glass = Works::new(&ctx, plan.weight);
        glass.of(path.expand(plan.reach)).glass(path, PANEL);
        painter.add(glass.done());
        let foot = plan.told.map_or(path.max.y, |told| at.y + told).round_ui();
        let inside = path.with_max_y(foot);

        // (The idle animations' clock: it holds while they are held, so nothing jumps; and at one moment in every
        // capture, whether its window has the focus or not.)
        let held = self.capture.is_some();
        let (time, scanning) = if held { (HELD_AT, !motion::reduced(&ctx)) } else { (self.ambient, !motion::still(&ctx)) };
        let over = self.battle_over(&ctx, landing.is_none() && standing != Standing::Debrief && self.stage() == Stage::Standing);
        let covered = self.battle_covers(&ctx, over);
        // (Under the battle the land stands still. EXPERIENCE shows it as it is switched.)
        let land = self.land_scene(ui, inside, time, held, covered && self.experience_was.is_none());
        // What the land rises out of, or all there is: the flat picture.
        let photo = land.is_none() && self.battles.backdrop.is_some();
        let flat = if !covered && land.as_ref().is_none_or(Scene::thin) { self.scene(inside, time, photo) } else { None };
        // A map just made fades in over the radar scope that stood there while it was drawn.
        let now = ctx.input(|i| i.time);
        let appear = match self.hero.shown.as_ref().filter(|_| !photo) {
            Some(shown) if !motion::reduced(&ctx) => (((now - shown.since) / if shown.kept.is_some() { 0.3 } else { 0.8 }) as f32).clamp(0.0, 1.0),
            _ if flat.is_some() || land.is_some() => 1.0,
            _ => 0.0,
        };
        if appear > 0.0 && appear < 1.0 && !covered { ctx.request_repaint(); }
        let seen = painter.with_clip_rect(painter.clip_rect().intersect(inside));
        // (The scope waits a moment: a picture kept from the last start is there before it.)
        let waited = ((now - self.page_since - 0.4) / 0.4) as f32;
        let empty = (1.0 - appear) * if self.hero.loading() { waited.clamp(0.0, 1.0) } else { 1.0 };
        let r = (inside.width().min(inside.height()) * 0.36).min(110.0);
        if empty > 0.0 && r >= 26.0 && !covered {
            let mut faded = seen.clone();
            faded.multiply_opacity(empty);
            faded.add(super::play::radar(inside.center(), r, time));
        }
        let mut backdrop = seen.clone();
        backdrop.multiply_opacity(egui::emath::easing::cubic_in_out(appear));
        if let Some((picture, uv)) = &flat {
            backdrop.image(picture.sharp.id(), inside, *uv, picture.light);
            if !photo { deck::paint_scan(&backdrop, inside, time, scanning); }
        }
        if !covered {
            if let Some(land) = &land { land.paint(&backdrop, inside); }
            motion::next_frame(&ctx, Duration::from_millis(33));
        }
        self.paint_battle(&seen, inside, over);
        if let Some(landing) = landing { landing.paint(&seen, inside); }

        // The shade of its frame on the picture, what is told on glass under it, and the frame.
        let mut works = Works::new(&ctx, plan.weight);
        works.of(path.expand(plan.reach)).shade_inside(inside, 14.0 * plan.weight, 0.8);
        let bay = path.with_min_y(foot);
        if plan.told.is_some() {
            works.glass(bay, PANEL);
            works.divider_across(foot, path.min.x, path.max.x);
        }
        works.frame(path.expand(plan.reach));
        painter.add(works.done());
        ta_ui::seasonal::frame_on(&painter, path, plan.weight, ta_ui::seasonal::Room { below: foot - path.min.y, ..Default::default() });
        if plan.told.is_some() { self.tell(ui, bay, plan.weight, told); }
        // (The battle just fought is named under its land; and a battle beside it may be on the day's map.)
        let named = self.land.ways.iter().any(|way| matches!(way, BattleWay::Day(_) | BattleWay::First(_)));
        if landing.is_none() && standing != Standing::Debrief && over < 1.0 { self.picture_source(ui, path, plan, appear * (1.0 - over), photo, named); }
    }

    /// What wants telling as things stand, set for a great screen `width` across.
    fn telling(&self, ui: &Ui, standing: Standing, deploying: bool, width: f32, weight: f32) -> Telling {
        let (across, down) = Self::told_inset(weight);
        let room = (width - 2.0 * across).max(60.0);
        let heading = |words: String, room: f32| (widgets::fitted_galley(ui, |size| RichText::new(&words).font(strong(size)), by(weight, 12.0, 13.5), room, 0.8), words);
        let mut told = Telling::default();
        let remedy = match standing {
            Standing::Running if self.game.is_running() && !deploying => Some(Remedy::EndGame),
            Standing::Career => Some(Remedy::PutItRight),
            Standing::LoadOrder => Some(Remedy::FixIt),
            _ => None,
        };
        let beside = remedy.map_or(0.0, |remedy| remedy.button().width_in(ui) + space::L);
        let words_room = (room - beside).max(60.0);
        let status = match standing {
            Standing::Ready => return told,
            Standing::Running if deploying => return told,
            Standing::Running => self.game.running_for().map_or_else(|| t("OPERATION IN PROGRESS").to_string(), |time| tf("OPERATION IN PROGRESS · {time}", &[("time", &battles::length(time.as_secs()))])),
            Standing::Career => t("SERVICE RECORD UNREADABLE").to_string(),
            // (No game got going: it did not start, or was not let start.)
            Standing::WentWrong if super::play::launch_failed(&self.game) => t("THE GAME DID NOT START · SEE BELOW").to_string(),
            Standing::WentWrong => t("THE LAST GAME WENT WRONG · SEE BELOW").to_string(),
            Standing::LoadOrder => t("THE LOAD ORDER HAS A PROBLEM").to_string(),
            Standing::Debrief => match self.debriefs.shown() { Some(debrief) => debrief.heading(), None => return told },
        };
        if standing == Standing::Debrief {
            // (The figures beside its heading where both are whole.)
            let figures = self.figures_width(ui, room);
            let line = heading(status, room);
            let sum = self.debriefs.shown().and_then(super::debrief::Debrief::run_words);
            let sum = sum.map(|words| (WidgetText::from(RichText::new(&words).font(body(13.0))).into_galley(ui, Some(TextWrapMode::Truncate), room, TextStyle::Body), words));
            let words = line.0.size().x.max(sum.as_ref().map_or(0.0, |(sum, _)| sum.size().x));
            let side = words + space::XXL + figures <= room;
            let set = line.0.size().y + sum.as_ref().map_or(0.0, |(sum, _)| sum.size().y + 1.0);
            told.tall = (2.0 * down + if side { set.max(FIGURES) } else { set + space::XS + FIGURES }).round();
            (told.heading, told.lines, told.figures) = (Some(line), sum.into_iter().collect(), Some(side));
            return told;
        }
        told.heading = Some(heading(status, words_room));
        let line = |text: RichText, rows: usize| {
            let words = text.text().to_owned();
            let mut job = egui::text::LayoutJob::default();
            // (No word alone on the last line, unless they are cut there.)
            let wide = words_room.min(super::play::MEASURE);
            let across = if widgets::wrapped_galley(ui, text.clone(), wide).rows.len() <= rows { widgets::pretty_width(ui, &text, wide) } else { wide };
            job.wrap = egui::text::TextWrapping { max_rows: rows, break_anywhere: false, ..egui::text::TextWrapping::wrap_at_width(across) };
            text.append_to(&mut job, ui.style(), egui::FontSelection::Default, Align::Min);
            (ui.painter().layout_job(job), words)
        };
        if standing == Standing::WentWrong && let Some(wrong) = self.wrong() {
            told.lines.push(line(RichText::new(&wrong.words).font(body(13.5)).color(TEXT), 2));
            if let Some(said) = &wrong.said { told.lines.push(line(RichText::new(said).font(mono(12.0)).color(STEEL), 2)); }
        }
        if standing == Standing::LoadOrder && let Resolution::Err(problem) = &self.mods.resolution {
            told.lines.push(line(RichText::new(problem).font(body(13.5)).color(TEXT), 2));
        }
        told.remedy = remedy;
        let words = told.heading.iter().chain(&told.lines).map(|(line, _)| line.size().y + 2.0).sum::<f32>() - 2.0;
        told.tall = (2.0 * down + words.max(if remedy.is_some() { 30.0 } else { 0.0 })).round();
        told
    }

    /// How far inside the lines of its frame what is told stands: across, and down.
    fn told_inset(weight: f32) -> (f32, f32) { (steel::half(weight) + by(weight, 10.0, 16.0), steel::half(weight) + by(weight, 6.0, 9.0)) }

    /// What is `told`, in its `bay`.
    fn tell(&mut self, ui: &mut Ui, bay: Rect, weight: f32, told: Telling) {
        let (across, down) = Self::told_inset(weight);
        let inside = bay.shrink2(vec2(across, down));
        let words = told.heading.iter().chain(&told.lines).map(|(line, _)| line.size().y + 2.0).sum::<f32>() - 2.0;
        let mut top = match told.figures {
            Some(false) => inside.min.y,
            _ => inside.center().y - words / 2.0,
        };
        for (k, (line, words)) in told.heading.into_iter().chain(told.lines).enumerate() {
            let place = pos2(inside.min.x, top).round_ui();
            top += line.size().y + 2.0;
            let response = ui.interact(Rect::from_min_size(place, line.size()), Id::new(("launcher_told", k)), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &words));
            if line.elided { response.hover_tip(words); }
            if k == 0 { metal::outlined(ui.painter(), place, line, CREAM_BRIGHT); } else { ui.painter().galley(place, line, TEXT); }
        }
        if let Some(remedy) = told.remedy {
            let button = remedy.button();
            let size = vec2(button.width_in(ui), 30.0);
            let at = Rect::from_min_size(pos2(inside.max.x - size.x, inside.center().y - 15.0), size).round_ui();
            let mut place = ui.new_child(UiBuilder::new().id(Id::new("launcher_remedy")).max_rect(at).layout(Layout::left_to_right(Align::Center)));
            if place.add(button).hover_tip(remedy.tip()).clicked() {
                match remedy {
                    Remedy::EndGame => self.push(Action::EndGame),
                    Remedy::PutItRight => self.show_career_problem(),
                    Remedy::FixIt => self.show_load_order(),
                }
            }
        }
        if let Some(side) = told.figures {
            let wide = self.figures_width(ui, inside.width());
            let at = if side { pos2(inside.max.x - wide, inside.center().y - FIGURES / 2.0) } else { pos2(inside.min.x, inside.max.y - FIGURES) };
            let mut place = ui.new_child(UiBuilder::new().id(Id::new("launcher_figures")).max_rect(Rect::from_min_size(at.round_ui(), vec2(wide, FIGURES))).layout(Layout::top_down(Align::Min)));
            self.debrief_figures(&mut place);
        }
    }

    /// Where the great screen's picture is from, on a small plate that stands on its lower conduit: the player's photo (to
    /// their pictures), or the map of their last battle (to it on the Maps page), coming in with it (`appear`). The map
    /// of the day has one where no battle beside it is on it (`named`).
    fn picture_source(&mut self, ui: &mut Ui, path: Rect, plan: &Plan, appear: f32, photo: bool, named: bool) {
        use crate::hero::Source;
        let photo = self.battles.backdrop.as_ref().filter(|_| photo).map(|(file, _)| file.file_stem().map_or(String::new(), |name| name.to_string_lossy().to_string()));
        let map = self.hero.shown.as_ref().map(|shown| (shown.source, shown.map.clone()));
        let (words, tip, action) = match (photo, map) {
            (Some(name), _) => (tf("YOUR PHOTO · {name}", &[("name", &ta_ui::i18n::upper(&name))]), t("Open your pictures"), Action::OpenFolder(self.battles.pictures_dir.clone())),
            (None, Some((Source::LastBattle, map))) => (tf("LAST BATTLE · {map}", &[("map", &ta_ui::i18n::upper(&map))]), t("Show this map on the Maps page"), Action::ShowMap(map)),
            (None, Some((Source::OfTheDay, map))) if !named => (format!("{} · {}", t("MAP OF THE DAY"), ta_ui::i18n::upper(&map)), t("Show this map on the Maps page"), Action::ShowMap(map)),
            _ => return,
        };
        let galley = WidgetText::from(RichText::new(&words).font(label(by(plan.weight, 9.5, 10.5)))).into_galley(ui, Some(TextWrapMode::Truncate), (path.width() * 0.6).max(1.0), TextStyle::Body);
        let size = vec2(galley.size().x + 26.0, 22.0);
        // (Clear of what the strip under the screen hangs by, whether it hangs or not.)
        let at = Rect::from_min_size(pos2(path.min.x + super::strip::HANGER * plan.weight + 14.0, path.max.y - size.y / 2.0), size).round_ui();
        let mut ui = ui.new_child(UiBuilder::new().id(Id::new("launcher_picture_source")).max_rect(at));
        ui.multiply_opacity(appear);
        let response = ui.interact(at, Id::new("launcher_picture_source_link"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, &words));
        widgets::reveal_focus(&ui, &response);
        let hot = heat(&ui, &response);
        let painter = ui.painter();
        let mut works = Works::new(ui.ctx(), 0.62);
        works.of(at).fill(at.shrink(2.0), PANEL.lerp_to_gamma(LIVE_DEEP, hot));
        works.slim(at);
        painter.add(works.done());
        let elided = galley.elided;
        let place = level_with(&galley, at.center().x - galley.size().x / 2.0, at.center().y);
        painter.galley_with_override_text_color(place, galley, STEEL.lerp_to_gamma(CREAM_BRIGHT, hot));
        widgets::focus_ring(&ui, &response, at);
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        // (Its name whole as well where it is cut short.)
        if response.hover_tip(if elided { format!("{tip}\n{words}") } else { tip.to_string() }).clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab);
            self.push(action);
        }
    }

    /// The battles a press away, one under another in one frame: the likeliest first and largest.
    pub(super) fn battles_bays(&mut self, ui: &mut Ui, at: Pos2, plan: &Plan, ways: &[BattleWay], standing: Standing) {
        let bays: Vec<Rect> = plan.ways.iter().map(|way| way.translate(at.to_vec2())).collect();
        let Some(path) = bays.iter().copied().reduce(Rect::union) else { return };
        let running = standing == Standing::Running;
        let mut glass = Works::new(ui.ctx(), plan.weight);
        glass.of(path.expand(plan.reach)).glass(path, PANEL);
        ui.painter().add(glass.done());
        let mut rings = Vec::new();
        for (k, (way, bay)) in ways.iter().zip(&bays).enumerate() {
            let mut place = ui.new_child(UiBuilder::new().id(Id::new(("launcher_way_place", k))).max_rect(*bay));
            if running { place.disable(); }
            rings.extend(self.battle_bay(&mut place, way, *bay, k == 0 && plan.beside, plan.weight));
        }
        let mut works = Works::new(ui.ctx(), plan.weight);
        works.of(path.expand(plan.reach));
        for bay in &bays { works.shade_inside(*bay, 13.0 * plan.weight, 0.75); }
        for bay in &bays[1..] { works.divider_across(bay.min.y, path.min.x, path.max.x); }
        works.frame(path.expand(plan.reach));
        ui.painter().add(works.done());
        ta_ui::seasonal::frame_on(ui.painter(), path, plan.weight, Default::default());
        for (response, bay) in rings { widgets::focus_ring(ui, &response, bay.shrink(steel::half(plan.weight))); }
    }

    /// One of them in its `bay`: its map (or its kind's picture), its name and what there is to say of it. `great`: what
    /// it is stands over the bay, and there is the room for more.
    fn battle_bay(&mut self, ui: &mut Ui, way: &BattleWay, bay: Rect, great: bool, weight: f32) -> Option<(Response, Rect)> {
        // (Its place is held while it is not known yet: nothing jumps as it comes.)
        let told = self.told_of(way).filter(|_| !self.debriefs.reading())?;
        let inside = bay.shrink(steel::half(weight));
        let response = ui.interact(inside, Id::new(("launcher_way", told.caption)), Sense::click());
        let named = [told.caption, &told.name].into_iter().chain(told.details.first().map(String::as_str)).collect::<Vec<_>>().join(" · ");
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), &named));
        widgets::reveal_focus(ui, &response);
        let hot = heat(ui, &response);
        let down = if ui.is_enabled() && response.is_pointer_button_down_on() { vec2(0.0, 1.0) } else { Vec2::ZERO };
        ui.painter().add(wash(bay, hot));

        // The picture, flush with the frame: a map as wide as its shape has it, within bounds.
        let drawn = |map: &str| self.way.pictures.iter().find(|(name, _)| name == map).map(|(_, picture)| picture.clone());
        let map = match way {
            BattleWay::Day(_) | BattleWay::First(_) => Some(self.day.picture().cloned()),
            _ => way.map(&self.debriefs).map(|map| drawn(&map)).filter(|picture| picture.is_some() || self.way.loading()),
        };
        let shape = map.as_ref().and_then(|map| map.as_ref()).map_or(1.3, |map| map.size_vec2().x / map.size_vec2().y.max(1.0)).clamp(0.9, 1.9);
        // (The great one's fills it where it is too low for more than two lines beside it: they stand on its foot. Else
        // it gives way to a long name.)
        let over = great && bay.height() < 92.0;
        let beside = |share: f32| bay.with_max_x(bay.min.x + (bay.height() * shape).clamp(bay.width() * 0.26, bay.width() * share)).round_ui();
        let words = |picture: Rect| Rangef::new(picture.max.x + by(weight, 10.0, 14.0), inside.max.x - by(weight, 7.0, 12.0));
        let great_name = |ui: &Ui, picture: Rect| posters::lettered(ui, &upper_name(&told.name), by(weight, 14.5, 17.0), words(picture).span().max(20.0));
        let picture = if over { bay.round_ui() } else if great { [0.47, 0.41, 0.35].map(beside).into_iter().find(|&at| !great_name(ui, at).elided).unwrap_or(beside(0.35)) } else { beside(0.36) };
        let seen = ui.painter().with_clip_rect(ui.clip_rect().intersect(picture));
        match map {
            Some(Some(map)) => window_on(ui, &map, picture, hot, 0.84),
            Some(None) => { seen.add(metal::vgrad(picture, INSET, PANEL)); }
            None => {
                let ink = if self.paint_way(ui, told.mode, picture, hot, 0.72) { TEXT_BRIGHT } else { STEEL };
                if picture.height() < 70.0 && !over { deck::paint_mode_glyph(&seen, told.mode, picture.center(), 1.0, ink); }
            }
        }
        // (A line of shade where the glass goes on from it.)
        if !over { ui.painter().add(metal::hgrad(Rect::from_min_max(pos2(picture.max.x - 10.0, bay.min.y), picture.max), Color32::TRANSPARENT, Color32::from_black_alpha(150))); }

        let painter = ui.painter().clone();
        let Rangef { min: left, max: right } = words(picture);
        let dim = STEEL.lerp_to_gamma(CREAM, hot);
        let small = by(weight, 10.0, 11.5);
        if over {
            // Its name on the picture's foot, a detail under it, and that a press goes on.
            let left = inside.min.x + by(weight, 8.0, 14.0);
            let room = (right - 22.0 - left).max(20.0);
            let name = widgets::fitted_galley(ui, |size| RichText::new(upper_name(&told.name)).font(strong(size)), by(weight, 15.0, 17.0), room, 0.7);
            let detail = told.details.iter().chain(&self.facts(way)).map(|detail| ui.painter().layout_no_wrap(detail.clone(), body(by(weight, 11.5, 12.5)), TEXT)).find(|detail| detail.size().x <= room);
            let under = detail.as_ref().map_or(0.0, |detail| detail.size().y - 1.0);
            let top = (inside.max.y - by(weight, 4.0, 6.0) - under - name.size().y).round();
            painter.add(posters::foot_shade(picture, top));
            onward(&painter, pos2(right - 5.0 + 2.0 * hot, top + (name.size().y + under) / 2.0) + down, 5.0, CREAM.lerp_to_gamma(LIVE_BRIGHT, hot));
            if let Some(detail) = detail { painter.galley(pos2(left, top + name.size().y - 1.0).round_ui(), detail, TEXT); }
            metal::outlined(&painter, pos2(left, top).round_ui() + down, name, CREAM_BRIGHT);
        } else if great {
            // Its name, a line for each thing there is to say of it, and what a press does at its foot.
            let room = (right - left).max(20.0);
            let pad = by(weight, 8.0, 14.0).min((bay.height() - 78.0) * 0.5).max(6.0) + steel::half(weight);
            let name = great_name(ui, picture);
            let verb = widgets::fitted_galley(ui, |size| RichText::new(told.verb).font(label(size)), by(weight, 11.0, 12.4), room - 18.0, 0.8);
            let (cap, _) = metal::cap_band(&name);
            let mut top = (bay.min.y + pad - cap).round();
            painter.galley_with_override_text_color(pos2(left, top) + vec2(1.0, 1.0), name.clone(), Color32::from_black_alpha(200));
            painter.galley_with_override_text_color(pos2(left, top), name.clone(), CREAM_BRIGHT);
            top += name.size().y + by(weight, 1.0, 3.0);
            let foot = bay.max.y - pad;
            let end = foot - verb.size().y - by(weight, 1.0, 6.0);
            let line = |text: &str, rows: usize| {
                let mut job = egui::text::LayoutJob::simple(text.to_owned(), body(by(weight, 12.5, 14.0)), TEXT, room);
                (job.wrap.max_rows, job.wrap.break_anywhere) = (rows, false);
                ui.painter().layout_job(job)
            };
            for fact in self.facts(way) {
                let fact = line(&fact, 2);
                if top + fact.size().y > end { break; }
                let tall = fact.size().y;
                painter.galley(pos2(left, top).round_ui(), fact, TEXT);
                top += tall;
            }
            let place = standing_on(&verb, left, foot) + down;
            let middle = { let (top, foot) = metal::cap_band(&verb); place.y + (top + foot) / 2.0 };
            let lit = CREAM.lerp_to_gamma(LIVE_BRIGHT, hot);
            onward(&painter, pos2(left + verb.size().x + 11.0 + 2.0 * hot, middle), 3.6, lit);
            painter.galley_with_override_text_color(place + vec2(1.0, 1.0), verb.clone(), Color32::from_black_alpha(200));
            painter.galley_with_override_text_color(place, verb, lit);
        } else {
            // What it is with a detail beside it, its name, and that a press goes on.
            onward(&painter, pos2(right - 5.0 + 2.0 * hot, bay.center().y) + down, 5.0, STEEL.lerp_to_gamma(LIVE_BRIGHT, hot));
            let room = (right - 20.0 - left).max(20.0);
            let name = widgets::fitted_galley(ui, |size| RichText::new(upper_name(&told.name)).font(strong(size)), by(weight, 13.5, 15.0), room, 0.75);
            let caption = widgets::fitted_galley(ui, |size| RichText::new(told.caption).font(label(size)), small, room, 0.8);
            let detail = told.details.iter().map(|detail| ui.painter().layout_no_wrap(detail.clone(), body(by(weight, 11.0, 12.0)), STEEL)).find(|detail| caption.size().x + 12.0 + detail.size().x <= room);
            let (tall, top) = (caption.size().y, (bay.center().y - (caption.size().y + name.size().y) / 2.0).round());
            if let Some(detail) = detail { painter.galley(pos2(left + room - detail.size().x, top + (tall - detail.size().y) / 2.0).round_ui(), detail, STEEL); }
            painter.galley_with_override_text_color(pos2(left, top), caption, dim);
            let place = pos2(left, top + tall).round_ui() + down;
            painter.galley_with_override_text_color(place + vec2(1.0, 1.0), name.clone(), Color32::from_black_alpha(200));
            painter.galley_with_override_text_color(place, name, CREAM_BRIGHT);
        }
        if response.clicked() {
            ta_ui::sound::play(ui.ctx(), Mode::Skirmish.sound());
            self.take_way(way.clone());
        }
        let shown = if ui.is_enabled() { response.clone().on_hover_cursor(egui::CursorIcon::PointingHand) } else { response.clone() };
        shown.hover_tip(told.tip).disabled_tip(t("The game is running. Close it to launch again."));
        Some((response, bay))
    }

    /// What the game starts with: the switch between TA's way and TA Reborn's ([`super::experience`]), and under it a line
    /// each on warm glass, what it is at the left, how it is set at the right; each of them the way to where that is changed.
    pub(super) fn starts_with_table(&mut self, ui: &mut Ui, at: Pos2, plan: &Plan, lines: &[Line]) {
        let Some(table) = plan.table.map(|table| table.translate(at.to_vec2())) else { return };
        // (Those that say the most, where not all of them have the room.)
        let mut lines = lines.to_vec();
        for spare in Line::SPARED {
            if lines.len() > plan.lines { lines.retain(|line| *line != spare); }
        }
        lines.truncate(plan.lines);
        let mut glass = Works::new(ui.ctx(), plan.weight);
        glass.of(table.expand(plan.reach)).glass(table, INSET);
        ui.painter().add(glass.done());
        let head = table.with_max_y((table.min.y + plan.switch).min(table.max.y)).round_ui();
        let cells = self.experience_cells(ui, head, plan.weight);
        let mut works = Works::new(ui.ctx(), plan.weight);
        works.of(table.expand(plan.reach));
        for cell in &cells[1..] { works.rib(pos2(cell.rect.min.x, head.min.y), pos2(cell.rect.min.x, head.max.y)); }
        if table.max.y > head.max.y + 1.0 { works.divider_across(head.max.y, table.min.x, table.max.x); }
        works.frame(table.expand(plan.reach));
        ui.painter().add(works.done());
        self.experience_names(ui, cells, plan.weight);
        if let Some(middle) = plan.over_switch() { super::experience::named(ui, head, at.y + middle, plan.weight, plan.caption); }
        let table = table.with_min_y(head.max.y);
        let pad = (table.height() - plan.pitch * lines.len() as f32) / 2.0;
        let (left, right) = (table.min.x + steel::half(plan.weight) + by(plan.weight, 8.0, 14.0), table.max.x - steel::half(plan.weight) - by(plan.weight, 7.0, 12.0));
        for (k, &line) in lines.iter().enumerate() {
            let top = table.min.y + pad + plan.pitch * k as f32;
            let row = Rect::from_min_max(pos2(table.min.x + steel::half(plan.weight), top), pos2(table.max.x - steel::half(plan.weight), top + plan.pitch)).round_ui();
            let response = ui.interact(row, Id::new(("launcher_starts_with", line as u8)), Sense::click());
            let caption = widgets::fitted_galley(ui, |size| RichText::new(line.caption()).font(label(size)), by(plan.weight, 10.0, 12.0), (right - left) * 0.5, 0.8);
            let room = right - left - caption.size().x - 12.0;
            let set = |words: &str, size: f32| RichText::new(words).font(value(size));
            let size = by(plan.weight, 12.5, 14.0);
            let (words, tip) = self.line_of(line, |words| widgets::galley(ui, set(words, size)).size().x <= room);
            let shown = widgets::fitted_galley(ui, |size| set(&words, size), size, room, 0.86);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, format!("{} · {words}", line.caption())));
            widgets::reveal_focus(ui, &response);
            let hot = heat(ui, &response);
            let painter = ui.painter();
            if hot > 0.0 { painter.add(wash(row, hot)); }
            let place = level_with(&caption, left, row.center().y);
            painter.galley_with_override_text_color(place, caption, STEEL_DIM.lerp_to_gamma(STEEL, 0.35).lerp_to_gamma(CREAM, hot));
            let place = level_with(&shown, right - shown.size().x, row.center().y);
            let ink = if line == Line::Mods && self.load_order_broken() { RED } else { TEXT.lerp_to_gamma(CREAM_BRIGHT, hot) };
            let tip = if shown.elided { format!("{tip}\n{words}") } else { tip };
            painter.galley_with_override_text_color(place, shown, ink);
            widgets::focus_ring(ui, &response, row);
            if response.clicked() { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Tab); }
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            if line == Line::Set {
                self.mod_sets_menu(&response);
                response.hover_tip(tip);
            } else if response.hover_tip(tip).clicked() {
                self.open_line(line);
            }
        }
    }

    /// PLAY.
    pub(super) fn play_control(&mut self, ui: &mut Ui, at: Pos2, plan: &Plan, standing: Standing) {
        let rect = plan.play.translate(at.to_vec2());
        // (What wants seeing to is told at the great screen's foot: a screen reader has it here as well.)
        let state = match standing {
            Standing::Running if self.stage() == Stage::Deploying => PlayState::Starting,
            Standing::Running => PlayState::Running,
            Standing::WentWrong if self.recovery_offered() => PlayState::Attention(n("WAYS BACK IN BELOW")),
            Standing::WentWrong => PlayState::Attention(n("SEE BELOW")),
            Standing::LoadOrder => PlayState::Attention(n("CHECK THE LOAD ORDER")),
            Standing::Career | Standing::Debrief | Standing::Ready => PlayState::Ready,
        };
        let mut place = ui.new_child(UiBuilder::new().id(Id::new("launcher_play_place")).max_rect(rect).layout(Layout::top_down(Align::Min)));
        let response = widgets::play_button(&mut place, state, rect.size());
        if state == PlayState::Ready { ta_ui::seasonal::way_on(place.painter(), rect); }
        // (Where the gamepad's first move or A puts the focus: PLAY, not a link out.)
        if standing != Standing::Running { crate::pad::main_action(ui.ctx(), response.id); }
        if response.clicked() { self.push(Action::Play); }
        response.hover_tip(match standing {
            Standing::Running => t("The game is running. Close it to launch again."),
            Standing::Career => t("Your service record must be put right first: the Profile page shows how"),
            Standing::LoadOrder => t("The mods that are on cannot be loaded together: the game will not start with them until the load order is put right"),
            _ => t("Start the game (Enter)"),
        });
    }

    /// The ways into the game: their bays in one frame, each with its picture, its name and, where there is the room, a
    /// line on what it is. All use the same saved settings and launch feedback as PLAY. A commander yet to finish a
    /// battle is led to the tutorial first: it comes first, its lamps alight.
    pub(super) fn ways_in(&mut self, ui: &mut Ui, plan: &Plan) {
        let ready = !self.game_running();
        let newcomer = self.newcomer();
        let mut modes = MODES;
        if newcomer { modes.rotate_right(1); }
        let at = ui.allocate_exact_size(vec2(ui.available_width(), plan.bays_tall), Sense::hover()).0.min.round_ui();
        let bays: Vec<Rect> = plan.bays.iter().map(|bay| bay.translate(at.to_vec2())).collect();
        let Some(path) = bays.iter().copied().reduce(Rect::union) else { return };
        let k = plan.weight;
        if plan.captioned > 0.05 {
            let words = widgets::fitted_galley(ui, |size| RichText::new(t("START A BATTLE")).font(label(size)), plan.caption, path.width() - 8.0, 0.8);
            let place = level_with(&words, path.min.x + 4.0, path.min.y - plan.reach - by(k, 11.0, 16.0));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(plan.captioned);
            metal::outlined(&painter, place, words, CREAM);
        }
        let mut glass = Works::new(ui.ctx(), k);
        glass.of(path.expand(plan.reach)).glass(path, PANEL);
        ui.painter().add(glass.done());

        // Their words first: all have the room that the longest want, so that the pictures are equally high.
        let (wide, tall) = (bays[0].width(), bays[0].height());
        let inset = steel::half(k) + by(k, 7.0, 10.0);
        let room = (wide - 2.0 * inset).max(20.0);
        let tells = wide >= TELLS.x && tall >= TELLS.y;
        let large = if wide >= 186.0 { 17.0 } else if wide >= 150.0 { 15.0 } else { 13.5 };
        let words: Vec<(Arc<Galley>, Option<Arc<Galley>>)> = modes.iter().map(|way| {
            let name = posters::lettered(ui, t(way.label), large, room - if newcomer && way.mode == Mode::Tutorial { 26.0 } else { 0.0 });
            let line = tells.then(|| {
                let mut job = egui::text::LayoutJob::simple(t(way.hint).to_string(), body(13.5), TEXT, room);
                (job.wrap.max_rows, job.wrap.break_anywhere) = (2, false);
                ui.painter().layout_job(job)
            });
            (name, line)
        }).collect();
        let (over, under) = if tells { (by(k, 6.0, 8.0), by(k, 6.0, 8.0) + steel::half(k)) } else { (by(k, 4.0, 5.0), by(k, 3.0, 4.0) + steel::half(k)) };
        let most = words.iter().map(|(name, line)| name.size().y + line.as_ref().map_or(0.0, |line| line.size().y + 1.0)).fold(0.0, f32::max);
        let foot = (over + most + under).min(tall * 0.62).round();

        let mut rings = Vec::new();
        for ((ModeIn { mode, label: name, hint, args }, bay), (title, line)) in modes.into_iter().zip(&bays).zip(words) {
            let mut place = ui.new_child(UiBuilder::new().id(Id::new(("launcher_way_in", mode as u8))).max_rect(*bay));
            if !ready { place.disable(); }
            // (By its own name, not its place: TUTORIAL is the first of them for a newcomer, and the last after a battle.)
            let response = place.interact(bay.shrink(steel::half(k)), Id::new(("launcher_poster", mode as u8)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ready, t(name)));
            widgets::reveal_focus(&place, &response);
            let hot = heat(&place, &response);
            let first = newcomer && mode == Mode::Tutorial;
            let picture = bay.with_max_y(bay.max.y - foot);
            self.paint_way(&place, mode, picture, hot, 0.82);
            let under = bay.with_min_y(picture.max.y);
            let painter = place.painter();
            let lit = if first { 0.7 + 0.3 * hot } else { hot };
            if lit > 0.0 { painter.add(metal::vgrad(under, WASH.gamma_multiply(0.16 * lit), WASH.gamma_multiply(0.62 * lit))); }
            // (The picture's shade on the glass under it.)
            painter.add(metal::vgrad(under.with_max_y(under.min.y + 7.0), Color32::from_black_alpha(150), Color32::TRANSPARENT));
            let down = if ready && response.is_pointer_button_down_on() { 1.0 } else { 0.0 };
            let at = pos2(bay.min.x + inset, under.min.y + over + down).round_ui();
            let tall = title.size().y;
            painter.galley_with_override_text_color(at + vec2(1.0, 1.0), title.clone(), Color32::from_black_alpha(220));
            if first {
                let (top, low) = metal::cap_band(&title);
                let lamps = Rect::from_min_size(pos2(bay.max.x - inset - 19.0, at.y + (top + low) / 2.0 - 6.5), vec2(19.0, 13.0)).round_ui();
                let mut works = Works::new(ui.ctx(), 1.0);
                works.lamps(lamps, 3, 3.0, Lamp::Green);
                painter.add(works.done());
            }
            painter.galley_with_override_text_color(at, title, CREAM_BRIGHT);
            if let Some(line) = line { painter.galley(pos2(at.x, at.y + tall + 1.0), line, TEXT); }
            if response.clicked() {
                ta_ui::sound::play(ui.ctx(), mode.sound());
                self.push(Action::PlayWith(args.iter().map(Into::into).collect()));
            }
            let shown = if ready { response.clone().on_hover_cursor(egui::CursorIcon::PointingHand) } else { response.clone() };
            // (Its line is in its tooltip where there is no room for it.)
            let shown = if tells { shown } else { shown.hover_tip(t(hint)) };
            shown.disabled_tip(t("The game is running. Close it to launch again."));
            rings.push((response, *bay));
        }

        let mut works = Works::new(ui.ctx(), k);
        works.of(path.expand(plan.reach));
        for bay in &bays { works.shade_inside(*bay, 13.0 * k, 0.75); }
        let (mut across, mut down): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
        for bay in &bays {
            if bay.min.x > path.min.x + 1.0 && !across.contains(&bay.min.x) { across.push(bay.min.x); }
            if bay.min.y > path.min.y + 1.0 && !down.contains(&bay.min.y) { down.push(bay.min.y); }
        }
        for &y in &down { works.divider_across(y, path.min.x, path.max.x); }
        for &x in &across { works.divider(x, path.min.y, path.max.y); }
        for &y in &down { for &x in &across { works.put(Piece::Node, pos2(x, y)); } }
        works.frame(path.expand(plan.reach));
        ui.painter().add(works.done());
        ta_ui::seasonal::frame_on(ui.painter(), path, k, Default::default());
        for (response, bay) in rings { widgets::focus_ring(ui, &response, bay.shrink(steel::half(k))); }
    }
}

/// How high the figures of a battle just fought are, with their names under them.
pub(super) const FIGURES: f32 = 46.0;
