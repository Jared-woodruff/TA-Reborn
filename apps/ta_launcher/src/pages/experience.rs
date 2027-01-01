//! The experience, as the launcher has it chosen: the switch between TA's way and TA Reborn's at the head of what the game
//! starts with ([`super::ready`]); and behind its CUSTOM both side by side, part by part, a switch between them for each,
//! under a picture of a land as the mixture shows it. What each of them sets is [`ta_config::Experience`]'s and
//! [`ta_config::Part`]'s.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{Align, Color32, CursorIcon, Galley, Id, Layout, Rect, Response, RichText, Sense, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::{Experience, Gameplay, Part};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{Exit, Panel};
use ta_ui::settings::{Category, EXPERIENCES};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::deck;
use crate::app::{LauncherApp, Page};
use crate::library::screen::{WASH, by, heat, lettered, level_with, shared, wash};
use crate::relief::{Place, Way};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// A lamp beside a name: how large, and how far from it.
const LAMP: Vec2 = vec2(5.0, 13.0);
const BESIDE: f32 = 8.0;

/// How tall the buttons at the dialog's foot are.
const FOOTER: f32 = 32.0;

/// One of the three positions of the switch: where it stands, and what the pointer and the keys do to it.
pub(super) struct Cell {
    pub rect: Rect,
    response: Response,
    name: &'static str,
    hint: &'static str,
    lit: f32,
    hot: f32,
}

/// How far `response`'s own light has come on, or gone out (0 to 1).
fn lit(ui: &Ui, response: &Response, on: bool) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("lit"), on, if motion::reduced(ui.ctx()) { 0.0 } else { 0.18 })
}

/// A press on something to choose that is said to be one of several, chosen or not.
fn position(ui: &mut Ui, rect: Rect, id: Id, chosen: bool, said: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), chosen, said));
    widgets::reveal_focus(ui, &response);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

impl LauncherApp {
    /// The switch in `row`, in steel of `weight`: what is pressed of it, and the light on its glass. The steel goes over
    /// that, and then its lamps and names ([`Self::experience_names`]).
    pub(super) fn experience_cells(&mut self, ui: &mut Ui, row: Rect, weight: f32) -> Vec<Cell> {
        // (Where there is too little room for them all, each name has its share of what is left beside their lamps: all
        // three can be set as large as one another.)
        let beside = LAMP.x + BESIDE + 2.0 * Self::cell_inset(weight);
        let names = EXPERIENCES.map(|(_, name, _)| widgets::galley(ui, RichText::new(t(name)).font(label(by(weight, 11.0, 13.0)))).size().x);
        let short = names.iter().map(|name| name + beside).sum::<f32>() > row.width();
        let cells = if short { shared(row.width() - 3.0 * beside, &names).iter().map(|name| name + beside).collect() } else { shared(row.width(), &names.map(|name| name + beside)) };
        let ends: Vec<f32> = cells.iter().scan(row.min.x, |at, across| { *at += across; Some(*at) }).collect();
        let now = self.config.experience();
        let mut asked = None;
        let hits: Vec<(Rect, Response)> = EXPERIENCES.iter().enumerate().map(|(k, &(experience, name, _))| {
            let left = if k == 0 { row.min.x } else { ends[k - 1] };
            let rect = Rect::from_min_max(pos2(left, row.min.y), pos2(if k + 1 == ends.len() { row.max.x } else { ends[k] }, row.max.y)).round_ui();
            let said = format!("{}, {}", t(name), t("EXPERIENCE"));
            let response = position(ui, rect, Id::new(("launcher_experience", experience as u8)), experience == now, &said);
            if response.clicked() { asked = Some(experience); }
            (rect, response)
        }).collect();
        if let Some(experience) = asked { self.take_experience(ui, experience); }
        // (Its lamps change in the frame it is pressed in.)
        let now = self.config.experience();
        EXPERIENCES.iter().zip(hits).map(|(&(experience, name, hint), (rect, response))| {
            let (lit, hot) = (lit(ui, &response, experience == now), heat(ui, &response));
            let painter = ui.painter();
            if lit > 0.0 { painter.add(metal::vgrad(rect, WASH.gamma_multiply(0.18 * lit), WASH.gamma_multiply(0.74 * lit))); }
            if hot > 0.0 { painter.add(wash(rect, hot * (1.0 - 0.6 * lit))); }
            Cell { rect, response, name, hint, lit, hot }
        }).collect()
    }

    /// How far inside its cell a name of the switch keeps, at either side.
    fn cell_inset(weight: f32) -> f32 { steel::rib_half(weight) + by(weight, 4.0, 7.0) }

    /// The lamps and names of the switch's `cells`, over its steel.
    pub(super) fn experience_names(&self, ui: &Ui, cells: Vec<Cell>, weight: f32) {
        let set = |cell: &Cell, size: f32| RichText::new(t(cell.name)).font(label(size));
        let room = |cell: &Cell| (cell.rect.width() - 2.0 * Self::cell_inset(weight) - LAMP.x - BESIDE).max(10.0);
        // (One size for the three of them: the longest's.)
        let size = cells.iter()
            .filter_map(|cell| widgets::fitted_galley(ui, |size| set(cell, size), by(weight, 11.0, 13.0), room(cell), 0.74).job.sections.first().map(|section| section.format.font_id.size))
            .fold(by(weight, 11.0, 13.0), f32::min);
        for cell in cells {
            let glass = Rect::from_min_max(cell.rect.min + vec2(0.0, steel::half(weight)), cell.rect.max - vec2(0.0, steel::rib_half(weight)));
            let name = widgets::fitted_galley(ui, |size| set(&cell, size), size, room(&cell), 1.0);
            let elided = name.elided;
            let left = glass.center().x - (LAMP.x + BESIDE + name.size().x) / 2.0;
            let mut works = Works::new(ui.ctx(), 1.0);
            works.one_lamp(Rect::from_min_size(pos2(left, glass.center().y - LAMP.y / 2.0), LAMP).round_ui(), cell.lit, Lamp::Green);
            ui.painter().add(works.done());
            let ink = STEEL_DIM.lerp_to_gamma(STEEL, 0.5).lerp_to_gamma(CREAM, cell.hot).lerp_to_gamma(CREAM_BRIGHT, cell.lit);
            lettered(ui, level_with(&name, left + LAMP.x + BESIDE, glass.center().y), name, ink);
            widgets::focus_ring(ui, &cell.response, glass.shrink2(vec2(steel::rib_half(weight), 0.0)));
            cell.response.hover_tip(if elided { format!("{}\n{}", t(cell.name), t(cell.hint)) } else { t(cell.hint).to_string() });
        }
    }

    /// The player presses one of the three: the settings go over to it, and CUSTOM to what it is made of.
    fn take_experience(&mut self, ui: &Ui, experience: Experience) {
        if self.config.choose_experience(experience) { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle); }
        if experience == Experience::Custom { self.open_experience(); }
    }

    /// Opens what is behind CUSTOM.
    pub(crate) fn open_experience(&mut self) {
        self.experience_was = Some(Box::new(self.config.clone()));
    }

    /// Both ways side by side, part by part. Every press holds at once, as on the Settings page; closing it changes nothing.
    pub(crate) fn experience_dialog(&mut self, ctx: &egui::Context) {
        let Some(was) = self.experience_was.take() else { return };
        let content = ctx.content_rect();
        let (width, height) = ((content.width() - 80.0).clamp(1.0, 840.0), (content.height() - 24.0).max(1.0));
        let panel = Panel::new("EXPERIENCE").subtitle("TA as it was on the left, TA Reborn on the right: your choice, part by part").exit(Exit::Close).width(width).max_height(height).low(content.height() < 700.0);
        let (mut done, mut settings) = (false, false);
        let response = ta_ui::panel::modal_with_footer(ctx, "launcher_experience_parts", panel, true, FOOTER, |ui| self.experience_parts(ui, &was), |ui| {
            // (No higher than they are: a row set from the right takes all the height it is offered.)
            ui.allocate_ui_with_layout(vec2(ui.available_width(), FOOTER), Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::M;
                done = ui.add(ActionButton::primary("DONE").height(FOOTER)).clicked();
                settings = ui.add(ActionButton::secondary("ALL SETTINGS").height(FOOTER)).hover_tip(t("Everything there is to set, page by page")).clicked();
            });
        });
        if settings {
            self.page = Page::Settings;
            self.settings_view.open(Category::Gameplay);
        } else if !done && !response.exit {
            self.experience_was = Some(was);
        }
    }

    /// The picture, the two ways' names under it with CUSTOM between them, and a switch for each part.
    fn experience_parts(&mut self, ui: &mut Ui, was: &ta_config::Config) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let width = ui.available_width();
        let desk = Desk::new(ui, width, &self.config, was);
        // (As much of the picture as the window has the height for; none where that is a strip.)
        let picture = (ui.available_height() - desk.tall() - space::M).min(width * 0.26).floor();
        if picture >= 84.0 {
            let (rect, _) = ui.allocate_exact_size(vec2(width, picture), Sense::hover());
            self.experience_picture(ui, rect.round_ui());
            ui.add_space(space::M);
        }
        self.experience_heads(ui, &desk);
        for (k, part) in Part::ALL.into_iter().enumerate() {
            if let Some(classic) = desk.row(ui, k, part, &self.config) && self.config.switch_part(part, classic, was) {
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            }
        }
    }

    /// The great screen's land once more, as the settings have it shown now: it climbs, sinks, rises and darkens as the
    /// parts of it are switched.
    fn experience_picture(&self, ui: &Ui, rect: Rect) {
        let painter = ui.painter();
        painter.add(egui::Shape::rect_filled(rect, 0.0, PANEL));
        if let Some(shown) = &self.hero.shown {
            let live = self.reliefs.last(Place::Banner).filter(|live| live.key == shown.land.key).map(|live| live.texture);
            let kept = || shown.kept.as_ref().filter(|(_, way)| *way == Way::of(&self.config)).map(|(kept, _)| kept.clone());
            let (texture, light) = live.or_else(kept).map_or_else(|| (shown.picture.sharp.clone(), shown.picture.light), |texture| (texture, Color32::WHITE));
            painter.image(texture.id(), rect, deck::window(texture.size_vec2(), rect, 1.0, Vec2::ZERO), light);
        }
        painter.add(metal::shade_inside(rect, 14.0, 0.8));
    }

    /// The heads of the two sides, each a press that takes all of it there, and CUSTOM between them, which brings back the
    /// player's last mixture: whichever these settings are is lit.
    fn experience_heads(&mut self, ui: &mut Ui, desk: &Desk) {
        let (row, _) = ui.allocate_exact_size(vec2(desk.width, desk.head), Sense::hover());
        let row = row.round_ui();
        let plate = desk.plate(row.center().x, row.y_range().shrink(4.0));
        let sides = [row.with_max_x(plate.min.x), row.with_min_x(plate.max.x)];
        let now = self.config.experience();
        let [classic, reborn, custom] = EXPERIENCES;
        let mut asked = None;
        for (left, (experience, name, hint), rect) in [(true, classic, sides[0]), (false, reborn, sides[1])] {
            let response = position(ui, rect, Id::new(("launcher_experience_head", experience as u8)), experience == now, t(name));
            if response.clicked() { asked = Some(experience); }
            let (lit, hot) = (lit(ui, &response, experience == now), heat(ui, &response));
            ui.painter().add(falls(rect, left, 0.9 * lit + 0.35 * hot * (1.0 - lit)));
            let words = widgets::fitted_galley(ui, |size| RichText::new(t(name)).font(display(size)), desk.great, rect.width() - LAMP.x - 26.0, 0.6);
            let ink = STEEL.lerp_to_gamma(CREAM, hot).lerp_to_gamma(CREAM_BRIGHT, lit);
            let lamp = if left { rect.max.x - 10.0 - LAMP.x } else { rect.min.x + 10.0 };
            let at = if left { lamp - 10.0 - words.size().x } else { lamp + LAMP.x + 10.0 };
            let mut works = Works::new(ui.ctx(), 1.0);
            works.one_lamp(Rect::from_min_size(pos2(lamp, rect.center().y - LAMP.y / 2.0), LAMP).round_ui(), lit, Lamp::Green);
            ui.painter().add(works.done());
            metal::embossed(ui.painter(), level_with(&words, at, rect.center().y), words, ink);
            widgets::focus_ring(ui, &response, rect.shrink(3.0));
            response.hover_tip(t(hint));
        }
        let (experience, name, hint) = custom;
        let response = position(ui, plate, Id::new(("launcher_experience_head", experience as u8)), experience == now, t(name));
        if response.clicked() { asked = Some(experience); }
        let (lit, hot) = (lit(ui, &response, experience == now), heat(ui, &response));
        desk.paint_plate(ui, plate, t(name), hot, [lit, lit], response.is_pointer_button_down_on());
        widgets::focus_ring(ui, &response, plate.shrink(3.0));
        response.hover_tip(t(hint));
        if let Some(experience) = asked && self.config.choose_experience(experience) {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
        }
    }
}

/// Light on the glass of one side of the desk, falling away from its middle: `left` of it, or right.
fn falls(rect: Rect, left: bool, on: f32) -> egui::Shape {
    let (bright, gone) = (WASH.gamma_multiply(0.62 * on), Color32::TRANSPARENT);
    if left { metal::hgrad(rect, gone, bright) } else { metal::hgrad(rect, bright, gone) }
}

/// What a part is called, and what it is at either end of its switch. The settings behind it, where it stands for several.
fn words(part: Part, config: &ta_config::Config, was: &ta_config::Config) -> (&'static str, String, String, Vec<&'static str>) {
    let said = |name: &'static str, classic: &str, reborn: &str| (t(name), t(classic).to_string(), t(reborn).to_string(), Vec::new());
    match part {
        Part::Camera => said(n("CAMERA"), n("From straight above, north up"), n("Free: turn it, tilt it, zoom")),
        Part::Units => said(n("UNIT STYLE"), n("TA's own shapes and paint"), n("True curves, painted anew")),
        Part::Worlds => said(n("WORLD STYLE"), n("As TA painted them"), n("Grass, rock and snow in detail")),
        Part::Effects => {
            let of = [n("WEATHER"), n("WATER REFLECTIONS"), n("CLOUD SHADOWS"), n("AMBIENT OCCLUSION"), n("BLOOM"), n("HEAT HAZE"), n("HD SURFACES"), n("3D TREES AND ROCKS"), n("TERRAIN RELIGHTING"), n("GROUND IN THE WIND"), n("DIRECTIONAL IMPACTS"), n("SHADOW DEPTH")];
            (t("LIGHT AND EFFECTS"), t("TA's even light").to_string(), t("Shade, weather, reflections").to_string(), of.map(t).to_vec())
        }
        Part::Interface => said(n("INTERFACE"), n("TA's panel and bars"), n("TA Reborn's own")),
        Part::Mouse => said(n("GIVE ORDERS WITH"), n("Left button"), n("Right button")),
        Part::Aids => {
            let of = [n("STRATEGIC ICONS"), n("MARKS OVER UNITS"), n("RANGES"), n("RADIAL MENU"), n("BATTLE TIPS"), n("COACH"), n("ENEMY TRANSMISSIONS")];
            (t("HELP IN BATTLE"), t("None, as in 1997").to_string(), t("Icons, ranges, tips and more").to_string(), of.map(t).to_vec())
        }
        Part::Movement => said(n("HOW UNITS MOVE"), n("Each finds its own way"), n("Groups march in formation")),
        Part::Limit => {
            // (Each end says what a press there brings: the player's own number, where it is on that side of the two.)
            let own = |classic: bool| [config, was].into_iter().find(|config| part.leans_classic(config) == classic).map(|config| config.gameplay.unit_limit);
            let limit = |limit: u32| tf("{n} a player", &[("n", &ta_ui::i18n::grouped(u64::from(limit)))]);
            let mut classic = ta_config::Config::default();
            part.set_classic(&mut classic);
            (t("UNIT LIMIT"), limit(own(true).unwrap_or(classic.gameplay.unit_limit)), limit(own(false).unwrap_or(Gameplay::default().unit_limit)), Vec::new())
        }
    }
}

/// A row of the desk, its words set: its part's name, and what it is at either end.
struct Row {
    name: &'static str,
    sides: [String; 2],
    of: Vec<&'static str>,
    set: [Arc<Galley>; 2],
    tall: f32,
}

/// The switches one under another: a worn plate with the part's name in the middle, a lamp at either end of it, and beside
/// them what it is there. In a narrow window the plate stands over the words.
struct Desk {
    width: f32,
    stacked: bool,
    /// How wide the plates are, and how tall.
    plate: Vec2,
    head: f32,
    great: f32,
    rows: Vec<Row>,
}

impl Desk {
    /// Narrower than this, the words stand under the plates.
    const STACKED: f32 = 540.0;
    /// A plate's lamps: how far inside its ends, and how far its name keeps from them.
    const END: f32 = 10.0;
    const CLEAR: f32 = 9.0;

    fn new(ui: &Ui, width: f32, config: &ta_config::Config, was: &ta_config::Config) -> Desk {
        let stacked = width < Self::STACKED;
        let said: Vec<_> = Part::ALL.into_iter().map(|part| words(part, config, was)).collect();
        let widest = said.iter().map(|(name, ..)| widgets::galley(ui, RichText::new(*name).font(label(12.5))).size().x).fold(0.0, f32::max);
        let plate = vec2((widest + 2.0 * (Self::END + LAMP.x + Self::CLEAR)).min(width * if stacked { 0.9 } else { 0.38 }).round(), 26.0);
        let room = if stacked { width / 2.0 - 12.0 } else { (width - plate.x) / 2.0 - 22.0 }.max(20.0);
        let rows = said.into_iter().map(|(name, classic, reborn, of)| {
            let sides = [classic, reborn];
            let set = [0, 1].map(|k| {
                let mut job = egui::text::LayoutJob::simple(sides[k].clone(), body(13.5), TEXT, room);
                // (Against the plate they stand beside; under it, against the desk's own sides.)
                job.halign = if (k == 0) == stacked { Align::Min } else { Align::Max };
                ui.painter().layout_job(job)
            });
            let words = set.iter().map(|words| words.size().y).fold(0.0, f32::max);
            let tall = if stacked { plate.y + words + 14.0 } else { (words + 8.0).max(plate.y + 8.0) }.round();
            Row { name, sides, of, set, tall }
        }).collect();
        Desk { width, stacked, plate, head: 44.0, great: if stacked { 17.0 } else { 23.0 }, rows }
    }

    fn tall(&self) -> f32 { self.head + self.rows.iter().map(|row| row.tall).sum::<f32>() }

    fn plate(&self, middle: f32, down: egui::Rangef) -> Rect {
        Rect::from_center_size(pos2(middle, down.center()), vec2(self.plate.x, down.span().min(self.plate.y + 4.0))).round_ui()
    }

    /// A worn plate with `name` on it and a lamp at either end, each as far on as `lit` has it.
    fn paint_plate(&self, ui: &Ui, rect: Rect, name: &str, hot: f32, lit: [f32; 2], down: bool) {
        ui.painter().add(metal::slab(ui.ctx(), rect, metal::Slab::Plate, hot, down));
        let mut works = Works::new(ui.ctx(), 1.0);
        for (at, on) in [rect.min.x + Self::END, rect.max.x - Self::END - LAMP.x].into_iter().zip(lit) {
            let lamp = Rect::from_min_size(pos2(at, rect.center().y - LAMP.y / 2.0), LAMP).round_ui();
            works.fill(lamp.expand(1.5), Color32::from_black_alpha(150));
            works.one_lamp(lamp, on, Lamp::Green);
        }
        ui.painter().add(works.done());
        let words = widgets::fitted_galley(ui, |size| RichText::new(name).font(label(size)), 12.5, rect.width() - 2.0 * (Self::END + LAMP.x + Self::CLEAR), 0.7);
        metal::slab_text(ui.painter(), rect.center(), words, metal::Slab::Plate.text(hot), down);
    }

    /// The `k`th row, `part`'s: the side pressed, TA's or the other.
    fn row(&self, ui: &mut Ui, k: usize, part: Part, config: &ta_config::Config) -> Option<bool> {
        let row = &self.rows[k];
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, row.tall), Sense::hover());
        let rect = rect.round_ui();
        let plate = Rect::from_center_size(pos2(rect.center().x, if self.stacked { rect.min.y + 4.0 + self.plate.y / 2.0 } else { rect.center().y }), self.plate).round_ui();
        ui.painter().add(metal::seam(rect.x_range(), rect.min.y));
        let (leans, whole) = (part.leans_classic(config), part.whole(config));
        let halves = [rect.with_max_x(rect.center().x), rect.with_min_x(rect.center().x)];
        let mut pressed = None;
        let hits = [0, 1].map(|side| {
            let classic = side == 0;
            let response = position(ui, halves[side], Id::new(("launcher_experience_part", part as u8, side)), leans == classic, &format!("{}: {}", row.name, row.sides[side]));
            if response.clicked() { pressed = Some(classic); }
            response
        });
        let mut lamps = [0.0; 2];
        let mut hottest: f32 = 0.0;
        for (side, response) in hits.iter().enumerate() {
            let on = leans == (side == 0);
            let (lit, hot) = (lit(ui, response, on), heat(ui, response));
            hottest = hottest.max(hot);
            // (Not whole at that end, something of the other's in it: its lamp is dimmer.)
            lamps[side] = lit * if whole { 1.0 } else { 0.45 };
            // (From the plate outwards; from under it, where it stands over the words.)
            let mut glass = halves[side].shrink2(vec2(0.0, 1.0));
            if self.stacked {
                glass.min.y = plate.max.y;
            } else if side == 0 {
                glass.max.x = plate.min.x;
            } else {
                glass.min.x = plate.max.x;
            }
            ui.painter().add(falls(glass, side == 0, 0.7 * lit + 0.35 * hot * (1.0 - lit)));
            let words = &row.set[side];
            let ink = STEEL_DIM.lerp_to_gamma(CREAM, hot).lerp_to_gamma(CREAM_BRIGHT, lit);
            let (x, top) = match (self.stacked, side) {
                (false, 0) => (plate.min.x - 14.0, rect.center().y - words.size().y / 2.0),
                (false, _) => (plate.max.x + 14.0, rect.center().y - words.size().y / 2.0),
                (true, 0) => (rect.min.x + 4.0, plate.max.y + 4.0),
                (true, _) => (rect.max.x - 4.0, plate.max.y + 4.0),
            };
            ui.painter().galley_with_override_text_color(pos2(x, top).round_ui(), words.clone(), ink);
        }
        let down = hits.iter().any(|response| response.is_pointer_button_down_on());
        self.paint_plate(ui, plate, row.name, hottest * 0.6, lamps, down);
        for (side, response) in hits.into_iter().enumerate() {
            widgets::focus_ring(ui, &response, halves[side].shrink(3.0));
            if !row.of.is_empty() { response.hover_tip(row.of.join("\n")); }
        }
        pressed
    }
}

/// How far in over its frame the switch's name begins, clear of the bolts at the frame's corner.
pub(super) fn named_in(weight: f32) -> f32 { steel::reach(weight) + 6.0 }

/// The name of the switch on the wall over it, clear of the bolts of the frame it heads (`rect`), its middle at `middle`
/// ([`super::ready_plan::Plan::over_switch`]).
pub(super) fn named(ui: &Ui, rect: Rect, middle: f32, weight: f32, size: f32) {
    let clear = named_in(weight);
    let words = widgets::fitted_galley(ui, |size| RichText::new(t("EXPERIENCE")).font(label(size)), size, rect.width() - 2.0 * clear, 0.8);
    metal::outlined(ui.painter(), level_with(&words, rect.min.x + clear, middle), words, CREAM);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::clear::unclear;
    use crate::app::driven::{Driven, in_languages};
    use egui::Key;
    use ta_config::{ArtStyle, CameraStyle, OrderButton};

    fn launcher(name: &str) -> Driven {
        let (mut driven, _, _) = Driven::new(name, &["Commander Alder"], vec2(1280.0, 800.0));
        driven.with_a_game();
        driven
    }

    fn cell(name: &str) -> String { format!("{}, {}", t(name), t("EXPERIENCE")) }

    /// What a press on either side of a part's switch says it does.
    fn side(driven: &Driven, part: Part, side: usize) -> String {
        let (name, classic, reborn, _) = words(part, &driven.app.config, driven.app.experience_was.as_deref().unwrap_or(&driven.app.config));
        format!("{name}: {}", [classic, reborn][side])
    }

    /// Over PLAY the three are a press each: the settings go over whole, and come back as they were left; one changed
    /// anywhere else makes it CUSTOM, on the page as well.
    #[test]
    fn the_switch_is_what_the_settings_are() {
        let mut driven = launcher("experience_switch");
        assert_eq!(driven.app.config.experience(), Experience::Reborn);
        driven.app.config.gameplay.unit_limit = 2000;
        driven.settle();
        assert!(driven.says("2,000"));
        driven.click(&cell("CLASSIC TA"));
        driven.settle();
        assert_eq!((driven.app.config.experience(), driven.app.config.graphics.camera), (Experience::Classic, CameraStyle::Classic));
        assert!(driven.says("250") && driven.app.experience_was.is_none());
        driven.click(&cell("TA REBORN"));
        driven.settle();
        assert_eq!((driven.app.config.experience(), driven.app.config.gameplay.unit_limit), (Experience::Reborn, 2000));
        driven.app.config.graphics.camera = CameraStyle::Classic;
        driven.settle();
        assert_eq!(driven.app.config.experience(), Experience::Custom);
        // (And with the keys.)
        driven.focus_on(&cell("CLASSIC TA"));
        driven.tap(Key::Enter);
        assert_eq!(driven.app.config.experience(), Experience::Classic);
        driven.done();
    }

    /// Behind CUSTOM a part goes over by itself, and back as the player had it; the heads take all of it; DONE, the cross
    /// and Escape leave everything as it is.
    #[test]
    fn behind_custom_is_a_switch_for_each_part() {
        let mut driven = launcher("experience_parts");
        driven.app.config.graphics.unit_skin = "builtin:desert".into();
        driven.settle();
        driven.click(&cell("CUSTOM"));
        driven.settle();
        assert_eq!(driven.app.config.experience(), Experience::Custom, "as it was asked for, though nothing is changed yet");
        for part in Part::ALL {
            let to = side(&driven, part, 0);
            driven.click(&to);
            driven.settle();
            assert!(part.classic(&driven.app.config), "{to}");
            assert_eq!(Part::ALL.into_iter().filter(|part| part.leans_classic(&driven.app.config)).count(), 1, "{to} alone");
            let back = side(&driven, part, 1);
            driven.click(&back);
            driven.settle();
            assert!(part.reborn(&driven.app.config), "{back}");
        }
        assert_eq!(driven.app.config.graphics.unit_skin, "builtin:desert", "it came back in its skin");
        for part in [Part::Camera, Part::Mouse] {
            let to = side(&driven, part, 0);
            driven.click(&to);
        }
        driven.click(&t("DONE").to_string());
        driven.settle();
        let config = &driven.app.config;
        assert!(driven.app.experience_was.is_none());
        assert_eq!((config.graphics.camera, config.gameplay.order_button, config.graphics.unit_style, config.experience()), (CameraStyle::Classic, OrderButton::Left, ArtStyle::Reborn, Experience::Custom));
        // Pressed again it opens again; the head of TA's side takes the rest there too, and CUSTOM brings the mixture back.
        driven.click(&cell("CUSTOM"));
        driven.settle();
        driven.click(t("CLASSIC TA"));
        driven.settle();
        assert_eq!(driven.app.config.experience(), Experience::Classic);
        driven.click(t("CUSTOM"));
        driven.settle();
        assert_eq!((driven.app.config.graphics.camera, driven.app.config.graphics.unit_style), (CameraStyle::Classic, ArtStyle::Reborn));
        driven.tap(Key::Escape);
        driven.settle();
        assert!(driven.app.experience_was.is_none() && driven.app.config.experience() == Experience::Custom);
        // ALL SETTINGS is the page they are all on.
        driven.click(&cell("CUSTOM"));
        driven.settle();
        driven.click(t("ALL SETTINGS"));
        driven.settle();
        assert!(driven.app.experience_was.is_none() && driven.app.page == Page::Settings);
        driven.done();
    }

    /// In every window, at every scale, every part can be got at and nothing lies over anything else, in English and in the
    /// languages whose words are the longest for it.
    #[test]
    fn the_desk_is_clear_in_every_window() {
        in_languages("pages::experience::tests::the_desk_is_clear_in_every_window", &["en", "de", "es", "ru"], || {
            let mut driven = launcher("experience_clear");
            driven.app.config.choose_experience(Experience::Custom);
            driven.app.open_experience();
            let mut wrong = Vec::new();
            for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(1120.0, 720.0), 1.0), (vec2(1280.0, 800.0), 1.0), (vec2(1600.0, 900.0), 1.0), (vec2(1600.0, 900.0), 2.0), (vec2(2560.0, 1440.0), 1.0)] {
                (driven.pixels, driven.app.config.gameplay.ui_scale) = (pixels, scale);
                for _ in 0..3 { driven.settle(); }
                let at = format!("{}x{} x{scale}", pixels.x, pixels.y);
                // (No empty glass between the list and the buttons, nor under them.)
                let done = driven.named(t("DONE")).unwrap().rect;
                let last = side(&driven, Part::Limit, 0);
                driven.bring(&last);
                let list = driven.named(&last).unwrap().seen;
                assert!(done.min.y - list.max.y < 40.0, "{at}: {list:?} over {done:?}");
                let mut look = |driven: &Driven, at: &str| {
                    wrong.extend(unclear(driven).into_iter().map(|what| format!("{at}: {what}")));
                    let desk = driven.named(t("DONE")).and_then(|done| done.layer);
                    wrong.extend(driven.words.iter().filter(|word| word.short && word.ink.is_positive() && word.layer == desk).map(|word| format!("{at}: {:?} is cut short", word.text)));
                };
                look(&driven, &at);
                for part in Part::ALL {
                    for k in [0, 1] {
                        let name = side(&driven, part, k);
                        driven.bring(&name);
                        let control = driven.named(&name).unwrap();
                        assert!(control.seen.width() > 60.0 && control.seen.height() > 20.0, "{at}: {name} is in sight");
                    }
                }
                look(&driven, &format!("{at}, at its foot"));
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
            driven.done();
        });
    }
}
