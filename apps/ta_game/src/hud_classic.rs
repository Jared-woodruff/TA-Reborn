//! The classic interface: TA's own 1997 in-game panels rebuilt from its interface data
//! (`hud_classic_art.rs`) and scaled from TA's 640×480 layout to the window height.
//!
//! The side panel holds the minimap and a GUI page for the selection: the builder's build
//! menu (`guis/<unit><page>.gui`), the orders page (`guis/<side>gen.gui`) or, with nothing
//! selected, the main page (`guis/<side>main.gui`). The top bar shows the resources and the
//! bottom bar the selected and the hovered unit, where `gamedata/sidedata.tdf` puts them.
//! Buttons call the same `Game` methods as the modern HUD (`hud.rs`); commands TA had no
//! button for (fight, resurrect, factory repeat, self-destruct) get plain buttons in the
//! places the page leaves free.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Sense, Vec2, pos2, vec2};
use ta_render::Camera;
use ta_sim::{Fx, UnitId};
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::widgets::ActionButton;
use ta_vfs::Vfs;
use winit::keyboard::KeyCode;

use crate::game::{CommandMode, Game};
use crate::theme::pal;
use crate::hud_classic_art::{Art, Frames, Gadget, Gui, MenuPage, SideLayout, Sprite, TaFont};
use crate::hud_classic_scale::Look;
use crate::minimap::Minimap;

/// TA's screen, which every GUI and sidedata position is given in.
const TA_WIDTH: f32 = 640.0;
const TA_HEIGHT: f32 = 480.0;
/// Side panel width and the heights of the top and bottom bars, in TA pixels.
const SIDE_W: f32 = 128.0;
const TOP_H: f32 = 32.0;
const BOTTOM_H: f32 = 33.0;

/// What `unit` is good for, at the pointer on `resp`, its picture in the panel (what it is called and costs stands in the
/// bar at the foot): no card where there is nothing to say.
fn facts_over(resp: egui::Response, game: &Game, unit: usize) -> egui::Response {
    if !resp.hovered() {
        return resp;
    }
    let facts = crate::hud::build_tip::facts(&game.sim, game.sim.types.get(unit));
    if facts.is_empty() { resp } else { crate::hud::build_tip::lines_over(resp, || facts.join("\n"), false) }
}

/// TA's layout on the window: `s` points per TA pixel from `origin`, `ppp` screen pixels to a
/// point, the art enlarged as `look` has it.
#[derive(Clone, Copy)]
struct Ta {
    origin: Pos2,
    s: f32,
    ppp: f32,
    look: Look,
}

impl Ta {
    fn pos(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.s
    }

    fn rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.pos(r.min.x, r.min.y), self.pos(r.max.x, r.max.y))
    }

    /// Screen pixels to one of TA's.
    fn px(self) -> f32 {
        self.s * self.ppp
    }

    /// `r` (TA pixels) on the screen, its edges on whole screen pixels: art drawn there is
    /// drawn pixel for pixel, and pieces that meet in TA's layout meet on the screen.
    fn snap(self, r: Rect) -> Rect {
        let on = |v: f32| (v * self.ppp).round() / self.ppp;
        let r = self.rect(r);
        Rect::from_min_max(pos2(on(r.min.x), on(r.min.y)), pos2(on(r.max.x), on(r.max.y)))
    }

    /// The screen pixels `size` TA pixels take.
    fn pixels(self, size: Vec2) -> [usize; 2] {
        [(size.x * self.px()).round().max(1.0) as usize, (size.y * self.px()).round().max(1.0) as usize]
    }
}

/// Points per TA pixel: the window height over the layout's (`height`: TA's 480, or the taller
/// screen a mod's pages were made for), narrower than 4:3 the width.
fn scale(screen: Rect, height: f32) -> f32 {
    (screen.height() / height).min(screen.width() / (height * TA_WIDTH / TA_HEIGHT)).max(0.1)
}

/// TA's PAUSED title: how far under the top bar it stands, and how tall it is (TA pixels).
const PAUSED_AT: f32 = 24.0;
const PAUSED_HEIGHT: f32 = 29.0;

/// Where TA's PAUSED title ends, in points from the screen's top, the layout `height` TA pixels
/// tall: what else says the game is paused goes under it.
fn paused_title_bottom(screen: Rect, height: f32) -> f32 {
    (TOP_H + PAUSED_AT + PAUSED_HEIGHT) * scale(screen, height)
}

/// The part of the screen the classic panels leave to the battlefield, the layout `height` TA
/// pixels tall.
fn view_rect(screen: Rect, height: f32) -> Rect {
    let s = scale(screen, height);
    Rect::from_min_max(screen.min + vec2(SIDE_W * s, TOP_H * s), screen.max - vec2(0.0, BOTTOM_H * s))
}

/// What the bottom bar tells about the button under the pointer.
enum Tip {
    /// A build button: the unit it builds.
    Unit(usize),
    /// Anything else: its name and what it does.
    Text(String, String),
}

/// What a gadget of TA's in-game GUIs does, by its name without the side prefix.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    OrdersTab,
    BuildTab,
    Prev,
    Next,
    Stop,
    Mode(CommandMode),
    Fire,
    Movement,
    OnOff,
    Cloak,
}

fn action_of(name: &str) -> Option<Action> {
    Some(match name {
        "ORDERS" => Action::OrdersTab,
        "BUILD" => Action::BuildTab,
        "PREV" => Action::Prev,
        "NEXT" => Action::Next,
        "STOP" => Action::Stop,
        "MOVE" => Action::Mode(CommandMode::Move),
        "ATTACK" => Action::Mode(CommandMode::Attack),
        "PATROL" => Action::Mode(CommandMode::Patrol),
        "DEFEND" => Action::Mode(CommandMode::Guard),
        "BLAST" => Action::Mode(CommandMode::DGun),
        "RECLAIM" => Action::Mode(CommandMode::Reclaim),
        "REPAIR" => Action::Mode(CommandMode::Repair),
        "CAPTURE" => Action::Mode(CommandMode::Capture),
        "LOAD" => Action::Mode(CommandMode::Load),
        "UNLOAD" => Action::Mode(CommandMode::Unload),
        "FIREORD" => Action::Fire,
        "MOVEORD" => Action::Movement,
        "ONOFF" => Action::OnOff,
        "CLOAK" => Action::Cloak,
        _ => return None,
    })
}

/// An order's key binding action (the tutorial's guide finds its button by it).
fn mode_action(m: CommandMode) -> Option<&'static str> {
    Some(match m {
        CommandMode::Move => "move",
        CommandMode::Attack => "attack",
        CommandMode::Patrol => "patrol",
        CommandMode::Guard => "guard",
        CommandMode::DGun => "dgun",
        CommandMode::Reclaim => "reclaim",
        CommandMode::Repair => "repair",
        CommandMode::Capture => "capture",
        CommandMode::Load => "load",
        CommandMode::Unload => "unload",
        _ => return None,
    })
}

/// The viewed player's side: art, colours, lettering and bar layout.
struct Style {
    /// Gadget and GUI name prefix (`ARM`: `ARMATTACK`, `armgen.gui`).
    prefix: String,
    /// Every side's prefix: captured builders bring their own side's GUIs.
    prefixes: Vec<String>,
    /// The prefix of the orders and main pages the side uses (`<pages>gen.gui`), lower case: its
    /// own, or those of the side it borrows them from.
    pages: String,
    /// `anims/<intgaf>.gaf`: the bars and the side panel.
    intgaf: String,
    metal: u8,
    energy: u8,
    layout: Option<Arc<SideLayout>>,
    font: Option<Arc<TaFont>>,
    font_gui: Option<Arc<TaFont>>,
    /// Lettering for the buttons drawn without art: the condensed bold face of TA's order
    /// buttons (`hatt12`).
    font_button: Option<Arc<TaFont>>,
    /// The commander's first build page, the layout of pages that have no GUI (a side without
    /// pages of its own: the page of the side it borrows them from).
    template: String,
    /// How tall a screen the side panel is laid out for (TA pixels): TA's 480, or as tall as
    /// the side's pages reach (TA: Escalation's and Total Mayhem's, 768).
    height: f32,
}

/// What a frame's drawing needs besides the HUD's own state.
struct Env<'a> {
    ctx: egui::Context,
    vfs: &'a Vfs,
    data: Arc<ta_data::GameData>,
    st: Style,
    /// TA's layout from the top-left corner, and from the bottom-left one (the bottom bar).
    ta: Ta,
    tb: Ta,
}

/// What the selected units can do, and their standing orders: the first capable unit's,
/// and whether the others agree.
struct Selection {
    /// Factories alone: the fire and move orders are those they give the units they make.
    made: bool,
    fire: Option<(u8, bool)>,
    /// The fire orders tell transports to load and unload (`orders::fire_orders`): the page of the
    /// first one's own, whose pictures of the button say so (TA: Escalation's `armatlas1`).
    loading: Option<String>,
    movement: Option<(u8, bool)>,
    active: Option<(bool, bool)>,
    cloak: Option<(bool, bool)>,
    transport: bool,
    /// The first unit is a factory: whether it repeats its queue.
    repeat: Option<bool>,
    /// The first unit's self-destruct countdown is running.
    destructing: bool,
}

fn agree<T: PartialEq + Copy>(mut values: impl Iterator<Item = T>) -> Option<(T, bool)> {
    let first = values.next()?;
    Some((first, values.all(|v| v == first)))
}

impl Selection {
    fn of(game: &Game) -> Selection {
        let sim = &game.sim;
        let units: Vec<(&ta_sim::Unit, &ta_sim::UnitType)> = game.selection.iter().filter_map(|&id| sim.unit(id)).map(|u| (u, sim.unit_type(u))).collect();
        let armed = |t: &ta_sim::UnitType| t.weapons.iter().any(|w| w.is_some());
        let first = units.first();
        let made = crate::orders::made(sim, &game.selection).filter(|made| made.armed);
        let fire = if made.is_some() { None } else { crate::orders::fire_orders(sim, &game.selection) };
        let given = |order: fn(&ta_sim::Unit) -> Option<u8>| made.as_ref().and_then(|made| agree(made.factories.iter().filter_map(|f| order(f))));
        Selection {
            made: made.is_some(),
            fire: given(|f| f.made.fire).or_else(|| fire.as_ref().and_then(|f| agree(f.units.iter().map(|u| u.fire_state)))),
            loading: fire.filter(|f| f.loading).map(|f| format!("{}1", sim.unit_type(f.units[0]).name.to_ascii_lowercase())),
            movement: given(|f| f.made.movement).or_else(|| agree(units.iter().filter(|(_, t)| armed(t) && t.locomotion != ta_sim::Locomotion::Static).map(|(u, _)| u.move_state))),
            // (As the modern interface's button has it: frames not counted beside finished units.)
            active: game.selection_power().map(|p| (p.first_on(), !matches!(p, crate::game::Power::Mixed { .. }))),
            cloak: agree(units.iter().filter(|(_, t)| t.def.cloak_cost > 0.0).map(|(u, _)| u.cloak_on)),
            transport: units.iter().any(|(_, t)| t.carries_passengers()),
            repeat: first.filter(|(_, t)| t.is_factory).map(|(u, _)| u.factory_repeat),
            destructing: first.is_some_and(|(u, _)| u.self_destruct_at.is_some() && u.self_destruct_manual),
        }
    }
}

/// The first selected factory's queue: how many of each type, and the one in production.
#[derive(Default)]
struct Queue {
    factory: bool,
    counts: HashMap<usize, usize>,
    front: Option<(usize, f32)>,
}

/// A build menu on show: the builder type, the page and how many pages it has.
#[derive(Clone, Copy)]
struct MenuAt {
    builder: usize,
    page: usize,
    pages: usize,
}

#[derive(Default)]
pub struct ClassicHud {
    art: Art,
    /// The side panel shows the build menu rather than the orders page.
    building: bool,
    /// The unit the page was chosen for: a new first selected unit chooses again.
    page_for: Option<UnitId>,
    /// Build menu page shown per builder type.
    build_page: HashMap<usize, usize>,
    /// What the pointer is over in the panels, for the bottom bar.
    tip: Option<Tip>,
    /// The main page's ALLIES button keeps the players panel up.
    allies: bool,
    /// The SHARE button's menu is open.
    share: bool,
    /// The ENHANCE button's list is open (a unit with enhancements selected).
    enhancing: bool,
    /// The OPTIONS button was clicked: the app opens the game menu.
    pub open_menu: bool,
    /// TA's shortcut keys pressed this frame, the keys the page being drawn answers to, and
    /// those the page drawn last answered to.
    keys_pressed: Vec<KeyCode>,
    claiming: Vec<KeyCode>,
    claimed: Vec<KeyCode>,
    /// Where the panel drew what a lesson may point at, this frame.
    pub anchors: crate::hud::anchors::Anchors,
    /// How TA's art and lettering are enlarged (the setting `gameplay.classic_pixels`).
    pub look: Look,
    /// The layout's height last drawn ([`Style::height`]; 0 before the first frame: TA's).
    height: f32,
}

/// The selection's build menu: all of one type that builds something.
fn builder(game: &Game) -> Option<usize> {
    builds(&game.sim, &game.selection)
}

/// The type of these units if all are of one and the first has something to build: what its own
/// enhancements add to its menu too, without what is for other sides to build.
fn builds(sim: &ta_sim::Sim, units: &[ta_sim::UnitId]) -> Option<usize> {
    let u = sim.unit(*units.first()?)?;
    let same = units.iter().all(|&id| sim.unit(id).is_some_and(|o| o.type_id == u.type_id));
    (same && u.build_options(sim.unit_type(u)).iter().any(|&o| sim.sides_own(u.owner, o))).then_some(u.type_id)
}

/// The selection's first unit, where it is ours and has enhancements (the ENHANCE button's).
fn enhanceable(game: &Game) -> Option<&ta_sim::Unit> {
    let u = game.sim.unit(*game.selection.first()?)?;
    (!game.spectator && u.owner == game.local_player && u.is_complete() && !game.sim.unit_type(u).enhancements.is_empty()).then_some(u)
}

fn full_uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
}

/// A box of sidedata.tdf with its far edge included (`x2`/`y2` are inclusive).
fn inclusive(r: Rect) -> Rect {
    Rect::from_min_max(r.min, r.max + vec2(1.0, 1.0))
}

/// Art over `r` (TA pixels), made for the screen pixels it covers there.
/// A place several build buttons share on a page: the place, and each button's index among
/// the GUI's gadgets, zone (TA pixels, on the screen's panel) and unit, in the page's order.
type SharedButtons = (usize, Vec<(usize, Rect, usize)>);

/// What a click on a build button for `unit` does: a factory makes one more (Shift: five), or
/// fewer with the right button; a constructor starts placing it.
fn build_click(game: &mut Game, resp: &egui::Response, unit: usize, queue: &Queue) {
    if resp.clicked() {
        let shift = ta_ui::widgets::click_modifiers(resp, egui::PointerButton::Primary).shift;
        if queue.factory {
            game.produce(unit, if shift { 5 } else { 1 });
        } else {
            game.begin_placement(unit);
        }
    }
    if resp.secondary_clicked() && queue.factory {
        let shift = ta_ui::widgets::click_modifiers(resp, egui::PointerButton::Secondary).shift;
        game.produce(unit, if shift { -5 } else { -1 });
    }
}

fn fill(painter: &egui::Painter, sprite: &Sprite, ta: Ta, r: Rect, tint: Color32) {
    let texture = sprite.texture(painter.ctx(), ta.pixels(r.size()), ta.look);
    painter.image(texture, ta.snap(r), full_uv(), tint);
}

/// The part `uv` of art at its own size, over `r` (TA pixels).
fn part(painter: &egui::Painter, sprite: &Sprite, ta: Ta, r: Rect, uv: Rect, tint: Color32) {
    let texture = sprite.texture(painter.ctx(), ta.pixels(sprite.size), ta.look);
    painter.image(texture, ta.snap(r), uv, tint);
}

/// Art at its own size with its top-left corner at `at` (TA pixels).
fn blit(painter: &egui::Painter, sprite: &Sprite, ta: Ta, at: Pos2, tint: Color32) {
    part(painter, sprite, ta, Rect::from_min_size(at, sprite.size), full_uv(), tint);
}

/// Bar art at `at`, then its last `tile` columns repeated out to TA x `end`: windows wider
/// than 4:3 have more bar than TA's 640 pixels.
fn strip(painter: &egui::Painter, sprite: &Sprite, ta: Ta, at: Pos2, end: f32, tile: f32) {
    blit(painter, sprite, ta, at, Color32::WHITE);
    let w = sprite.size.x;
    let uv = Rect::from_min_max(pos2((w - tile) / w, 0.0), pos2(1.0, 1.0));
    let mut x = at.x + w;
    while x < end {
        part(painter, sprite, ta, Rect::from_min_size(pos2(x, at.y), vec2(tile, sprite.size.y)), uv, Color32::WHITE);
        x += tile;
    }
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

/// Text at TA position (`x` per `align`, `y` the top), whole TA pixels apart like TA's.
#[allow(clippy::too_many_arguments)]
fn text(painter: &egui::Painter, font: &TaFont, ta: Ta, x: f32, y: f32, align: Align, text: &str, color: Color32) {
    let w = font.width(text);
    let x = match align {
        Align::Left => x,
        Align::Center => x - w / 2.0,
        Align::Right => x - w,
    };
    font.draw_shadowed(painter, ta.pos(x.round(), y.round()), ta.s, text, color, ta.look);
}

/// A bar of `frac` in rows of the palette ramp starting at `color` (TA's shaded bars): with
/// the original pixels a band of the screen to each row; smooth, the ramp's colours shaded from
/// one row's middle to the next. Its end on the nearest screen pixel, not TA's.
fn bar(painter: &egui::Painter, ta: Ta, r: Rect, frac: f32, palette: &ta_formats::image::Palette, color: u8) {
    let w = r.width() * frac.clamp(0.0, 1.0);
    if w <= 0.0 {
        return;
    }
    let rows = r.height().round().max(1.0) as usize;
    let shade = |row: usize| {
        let [red, g, b] = palette.rgb(color.saturating_add(row.min(255) as u8));
        Color32::from_rgb(red, g, b)
    };
    match ta.look {
        Look::Pixels => {
            for row in 0..rows {
                painter.rect_filled(ta.snap(Rect::from_min_size(pos2(r.min.x, r.min.y + row as f32), vec2(w, 1.0))), 0.0, shade(row));
            }
        }
        Look::Smooth => {
            let outer = ta.snap(Rect::from_min_size(r.min, vec2(w, rows as f32)));
            let mut stops = vec![(outer.top(), shade(0))];
            stops.extend((0..rows).map(|row| (ta.pos(0.0, r.min.y + row as f32 + 0.5).y, shade(row))));
            stops.push((outer.bottom(), shade(rows - 1)));
            let mut mesh = egui::Mesh::default();
            for (i, &(y, c)) in stops.iter().enumerate() {
                mesh.colored_vertex(pos2(outer.left(), y), c);
                mesh.colored_vertex(pos2(outer.right(), y), c);
                if i > 0 {
                    let k = 2 * i as u32;
                    mesh.add_triangle(k - 2, k - 1, k);
                    mesh.add_triangle(k - 1, k + 1, k);
                }
            }
            painter.add(egui::Shape::mesh(mesh));
        }
    }
}

/// Health in TA's colours: green, yellow when hurt, red when nearly gone.
fn health_color(frac: f32) -> u8 {
    if frac > 0.66 {
        232
    } else if frac > 0.33 {
        208
    } else {
        211
    }
}

/// logos.gaf entry of a side's emblem by its name (ten frames, one per player colour): Arm's,
/// Core's, else TA's plain square of the player's colour.
fn logo_entry(side: &str) -> &'static str {
    let side = side.to_ascii_uppercase();
    if side.starts_with("ARM") {
        "Arm32Lt"
    } else if side.starts_with("COR") {
        "Core32Lt"
    } else {
        "32xlogos"
    }
}

/// Where the emblem of the side named `name` (`side`, its side data, where there is one) may be,
/// in the order looked for, each a GAF in `anims/` and its entry: its own (`SideDef::emblem`: a
/// mod's side names its GAF and entry, `logogaf` and `logo`, as the Supreme Commander factions name
/// theirs), else TA's by its name ([`logo_entry`]).
fn emblem_places(name: &str, side: Option<&ta_data::SideDef>) -> [(String, String); 2] {
    let own = side.map_or_else(|| ("logos".to_string(), format!("{}32Lt", name.trim())), ta_data::SideDef::emblem);
    [own, ("logos".to_string(), logo_entry(name).to_string())]
}

/// The frames of the emblem of the side named `name` (of `sides`), from the first of its
/// [`emblem_places`] there is in `vfs`.
fn emblem_frames(art: &mut Art, vfs: &Vfs, palette: &ta_formats::image::Palette, sides: &[ta_data::SideDef], name: &str) -> Option<Frames> {
    let side = sides.iter().find(|s| s.name.eq_ignore_ascii_case(name.trim()));
    emblem_places(name, side).into_iter().find_map(|(gaf, entry)| art.frames(vfs, palette, &gaf, &entry))
}

/// The pictures of the button by which a transport loads and unloads, on the unit's own page `page` of a mod
/// (TA: Escalation's `armatlas1`): LOAD, UNLOAD, NO ORDERS, mixed and pressed, and for most a greyed one.
fn loading_frames(art: &mut Art, vfs: &Vfs, palette: &ta_formats::image::Palette, prefixes: &[String], page: &str) -> Option<Frames> {
    prefixes.iter().find_map(|p| art.frames(vfs, palette, page, &format!("{p}FIREORD"))).filter(|frames| frames.len() >= 5)
}

/// Which picture a button of so many states shows, the units' state being `value` (and whether they agree):
/// the state's, after them one for units that differ, and one while it is pressed.
fn state_frame(states: usize, value: Option<(usize, bool)>, down: bool) -> usize {
    match value {
        _ if down => states + 1,
        Some((v, true)) => v.min(states - 1),
        _ => states,
    }
}

/// "12.5", "250": rates keep a decimal while small.
fn rate(v: f32) -> String {
    if v.abs() < 100.0 { format!("{v:.1}") } else { format!("{v:.0}") }
}

fn cycle(v: u8, n: u8, back: bool) -> u8 {
    if back { (v + n - 1) % n } else { (v + 1) % n }
}

/// A unit's resource flows per second as the unit bar shows them (metal made, metal used,
/// energy made, energy used): see [`ta_sim::Sim::unit_flows`].
/// The pages a side's interface is laid out on: the layout of its build pages that have no GUI
/// of their own (a Commander's first build page, `<commander>1`: [`Style::template`]) and the
/// prefix of its orders and main pages ([`Style::pages`]), each the side's own where it has them
/// (`exists`: whether `guis/<name>.gui` is there). A side without them (a mod's side add-on: the
/// Supreme Commander factions' name their art alone) borrows them from a side drawn in the same
/// panels (its `intgaf`), else from the first that has them: with none, its build menus were
/// laid out on a page that is not there, and its BUILD tab showed nothing.
fn side_pages(sides: &[ta_data::SideDef], side: Option<&ta_data::SideDef>, exists: &mut dyn FnMut(&str) -> bool) -> (String, String) {
    let lenders: Vec<&ta_data::SideDef> = side
        .into_iter()
        .chain(sides.iter().filter(|o| side.is_some_and(|s| !s.interface_gaf.is_empty() && o.interface_gaf.eq_ignore_ascii_case(&s.interface_gaf))))
        .chain(sides.iter())
        .collect();
    let template = lenders.iter().map(|s| format!("{}1", s.commander.to_ascii_lowercase())).find(|page| exists(page)).unwrap_or_else(|| "armcom1".to_string());
    let pages = lenders.iter().map(|s| s.name_prefix.to_ascii_lowercase()).find(|p| !p.is_empty() && exists(&format!("{p}gen"))).unwrap_or_else(|| "arm".to_string());
    (template, pages)
}

fn flows(sim: &ta_sim::Sim, u: &ta_sim::Unit) -> [f32; 4] {
    let f = sim.unit_flows(u);
    [f.metal_make.to_f32(), f.metal_use.to_f32(), f.energy_make.to_f32(), f.energy_use.to_f32()]
}

impl ClassicHud {
    fn art(&mut self, env: &Env, gaf: &str, entry: &str) -> Option<Frames> {
        self.art.frames(env.vfs, &env.data.palette, gaf, entry)
    }

    /// The frames of the emblem of the side named `side` (as players hold it): [`emblem_frames`].
    fn emblem(&mut self, env: &Env, side: &str) -> Option<Frames> {
        emblem_frames(&mut self.art, env.vfs, &env.data.palette, &env.data.sides, side)
    }

    fn style(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &Game) -> Style {
        let player = game.sim.players.get(game.hud_player() as usize);
        let side_name = player.map_or("ARM", |p| p.side.as_str());
        let sides = &game.sim.data.sides;
        let side = sides.iter().find(|s| s.name.eq_ignore_ascii_case(side_name)).or(sides.first());
        let prefix = side.map_or("ARM".to_string(), |s| s.name_prefix.to_ascii_uppercase());
        let intgaf = side.map(|s| s.interface_gaf.to_ascii_lowercase()).filter(|g| !g.is_empty()).unwrap_or_else(|| format!("{}int", prefix.to_ascii_lowercase()));
        let layout = self.art.side_layout(vfs, side_name);
        let font = layout.as_ref().and_then(|l| self.art.font(ctx, vfs, &l.font));
        let font_gui = layout.as_ref().and_then(|l| self.art.font(ctx, vfs, &l.font_gui)).or_else(|| font.clone());
        let font_button = self.art.font(ctx, vfs, "hatt12").or_else(|| font_gui.clone());
        let (template, pages) = side_pages(sides, side, &mut |page| self.art.gui(vfs, page).is_some());
        let height = self.art.layout_height(vfs, &pages, &template);
        Style {
            prefixes: sides.iter().map(|s| s.name_prefix.to_ascii_uppercase()).filter(|p| !p.is_empty()).collect(),
            pages,
            intgaf,
            metal: side.map_or(224, |s| s.metal_color),
            energy: side.map_or(208, |s| s.energy_color),
            layout,
            font,
            font_gui,
            font_button,
            template,
            height,
            prefix,
        }
    }

    /// TA's shortcut keys pressed this frame (letters, no Ctrl or Alt; none while a menu or
    /// the chat line has the keyboard), for the page's gadgets.
    pub fn set_keys(&mut self, pressed: Vec<KeyCode>) {
        self.keys_pressed = pressed;
    }

    /// The keys the page shown last frame answers to (the rebindable keys stand down for them).
    pub fn claimed_keys(&self) -> Vec<KeyCode> {
        self.claimed.clone()
    }

    /// Whether a gadget's key was pressed, noting that the page answers to it.
    fn key_hit(&mut self, key: Option<char>) -> bool {
        let Some(k) = key.and_then(crate::keys::letter_key) else { return false };
        if !self.claiming.contains(&k) {
            self.claiming.push(k);
            self.keys_pressed.contains(&k)
        } else {
            // (A second gadget on the page with the same key: the first has it.)
            false
        }
    }

    /// The layout's height (TA pixels): TA's 480 until a frame has been drawn.
    fn layout_height(&self) -> f32 {
        self.height.max(TA_HEIGHT)
    }

    /// The part of the screen the panels leave to the battlefield.
    pub fn view_rect(&self, screen: Rect) -> Rect {
        view_rect(screen, self.layout_height())
    }

    /// Where TA's PAUSED title ends, in points from the screen's top.
    pub fn paused_title_bottom(&self, screen: Rect) -> f32 {
        paused_title_bottom(screen, self.layout_height())
    }

    /// Draws the three panels, the pause title and the popups of the main page.
    pub fn draw(&mut self, root: &mut egui::Ui, vfs: &Vfs, game: &mut Game, camera: &mut Camera, minimap: &mut Minimap) {
        self.claiming.clear();
        self.anchors.clear(true);
        let ctx = root.ctx().clone();
        let screen = ctx.content_rect();
        let st = self.style(&ctx, vfs, game);
        self.height = st.height;
        let s = scale(screen, st.height);
        let (ppp, look) = (ctx.pixels_per_point(), self.look);
        let env = Env {
            ctx: ctx.clone(),
            vfs,
            data: game.sim.data.clone(),
            st,
            ta: Ta { origin: screen.min, s, ppp, look },
            tb: Ta { origin: pos2(screen.min.x, screen.max.y - TA_HEIGHT * s), s, ppp, look },
        };
        self.anchors.side_panel = Some(Rect::from_min_max(screen.min, pos2(screen.min.x + SIDE_W * s, screen.max.y)));
        // A newly selected unit opens its build menu if it has one.
        let first = game.selection.first().copied();
        if first != self.page_for {
            self.page_for = first;
            self.building = builder(game).is_some();
        }
        self.tip = None;
        let panel = |p: egui::Panel, size: f32| p.exact_size(size).resizable(false).show_separator_line(false).frame(egui::Frame::new());
        panel(egui::Panel::left("classic_side"), SIDE_W * s).show(root, |ui| self.side_panel(ui, &env, game, camera, minimap));
        panel(egui::Panel::top("classic_top"), TOP_H * s).show(root, |ui| self.top_bar(ui, &env, game));
        panel(egui::Panel::bottom("classic_bottom"), BOTTOM_H * s).show(root, |ui| self.bottom_bar(ui, &env, game));
        if game.paused {
            self.paused(&env, self.view_rect(screen));
        }
        if self.allies && !game.show_players {
            crate::hud::players_panel(&ctx, game, [self.view_rect(screen).center().x - screen.center().x, TOP_H * s + 36.0], &[]);
        }
        if self.share {
            self.share_menu(&env, game);
        }
        if self.enhancing {
            self.enhance_menu(&env, game);
        }
        self.claimed = std::mem::take(&mut self.claiming);
        self.keys_pressed.clear();
    }

    fn paused(&mut self, env: &Env, view: Rect) {
        let painter = env.ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("classic_paused")));
        let at = |w: f32| pos2(view.center().x - w * env.ta.s / 2.0, view.top() + PAUSED_AT * env.ta.s);
        match self.art(env, "igtitles", "igpaused") {
            Some(f) => {
                // (In TA pixels from the layout's corner, where the title's middle falls.)
                let corner = (at(f[0].size.x) - env.ta.origin) / env.ta.s;
                blit(&painter, &f[0], env.ta, corner.to_pos2(), Color32::WHITE);
            }
            None => {
                if let Some(font) = &env.st.font {
                    font.draw_shadowed(&painter, at(font.width("PAUSED")), env.ta.s, "PAUSED", pal().classic_text, env.ta.look);
                }
            }
        }
    }

    /// The side's `gen` (orders) or `main` page; sides without their own use those of the side
    /// they borrow them from ([`Style::pages`]), else Arm's.
    fn side_gui(&mut self, env: &Env, page: &str) -> Option<Arc<Gui>> {
        let own = format!("{}{page}", env.st.pages);
        self.art.gui(env.vfs, &own).or_else(|| self.art.gui(env.vfs, &format!("arm{page}")))
    }

    fn share_menu(&mut self, env: &Env, game: &mut Game) {
        let mut gift = None;
        let mut close = false;
        let at = env.ta.pos(SIDE_W + 4.0, 128.0 + 228.0);
        egui::Area::new(egui::Id::new("classic_share")).fixed_pos(at).order(egui::Order::Foreground).show(&env.ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                gift = crate::hud::share_menu(ui, game);
                close = ui.add(ActionButton::secondary("CLOSE").height(28.0)).clicked();
            });
        });
        match gift {
            Some(crate::hud::Gift::Resources(to, metal, energy)) => game.share(to, metal, energy),
            Some(crate::hud::Gift::Units(to)) => {
                game.give_selection(to);
                close = true;
            }
            None => {}
        }
        if close || game.allies().is_empty() {
            self.share = false;
        }
    }

    /// The ENHANCE button's list: the first selected unit's enhancements (`hud::enhance::list`),
    /// beside the side panel; a choice goes to each of the selection that may take it.
    fn enhance_menu(&mut self, env: &Env, game: &mut Game) {
        let Some(u) = enhanceable(game) else {
            self.enhancing = false;
            return;
        };
        let ty = game.sim.unit_type(u);
        // (Its type's list: a choice goes to the selected units of that type alone.)
        let type_id = ty.id;
        let mut chosen = None;
        let mut close = false;
        let at = env.ta.pos(SIDE_W + 4.0, 128.0 + 40.0);
        egui::Area::new(egui::Id::new("classic_enhance")).fixed_pos(at).order(egui::Order::Foreground).show(&env.ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new(t("ENHANCEMENTS")).strong());
                chosen = crate::hud::enhance::list(ui, game, u, ty);
                close = ui.add(ActionButton::secondary("CLOSE").height(28.0)).clicked();
            });
        });
        match chosen {
            Some(crate::hud::enhance::EnhanceClick::Install { index, queue }) => game.enhance_selection(type_id, index, false, queue),
            Some(crate::hud::enhance::EnhanceClick::Remove { index }) => game.enhance_selection(type_id, index, true, false),
            None => {}
        }
        if close {
            self.enhancing = false;
        }
    }

    // ---- Side panel -------------------------------------------------------------------

    fn side_panel(&mut self, ui: &mut egui::Ui, env: &Env, game: &mut Game, camera: &mut Camera, minimap: &mut Minimap) {
        let painter = ui.painter().clone();
        match self.art(env, &env.st.intgaf, "PANELSIDE") {
            Some(f) => {
                // (As tall as the panel: TA's 480 pixels, or more in a window narrower than 4:3.)
                fill(&painter, &f[0], env.ta, Rect::from_min_size(Pos2::ZERO, vec2(f[0].size.x, ui.max_rect().height() / env.ta.s)), Color32::WHITE);
            }
            None => {
                painter.rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(12, 13, 17));
            }
        }
        // The minimap in TA's 128×128 corner, the map's shape kept.
        let map = vec2(game.map.width_px() as f32, game.map.height_px() as f32).max(vec2(1.0, 1.0));
        let fit = map * ((SIDE_W - 2.0) / map.x.max(map.y));
        let r = Rect::from_min_size(env.ta.pos((SIDE_W - fit.x) / 2.0, (SIDE_W - fit.y) / 2.0), fit * env.ta.s);
        let mut mini = ui.new_child(egui::UiBuilder::new().max_rect(r));
        minimap.draw(&mut mini, game, camera, r.width(), f32::INFINITY, crate::minimap::MapStyle::Battle);
        if game.selection.is_empty() {
            self.main_page(ui, env, game);
            return;
        }
        let menu = builder(game).filter(|_| self.building);
        let (gui_name, menu_at, page) = match menu {
            Some(b) => {
                // (Its own menu: what the first one's enhancements add to it too, without what is for
                // other sides to build.)
                let own: Vec<usize> = game.selection.first().and_then(|&id| game.sim.unit(id)).map(|u| u.build_options(game.sim.unit_type(u)).iter().copied().filter(|&o| game.sim.sides_own(u.owner, o)).collect()).unwrap_or_default();
                let pages = self.art.own_menu(env.vfs, &game.sim.types, b, &own, &env.st.template);
                let p = self.build_page.get(&b).copied().unwrap_or(0).min(pages.len().saturating_sub(1));
                self.anchors.pages(pages.iter().enumerate().flat_map(|(k, pg)| pg.units().map(move |o| (o, k))), p);
                let page = pages.get(p).cloned();
                match page {
                    Some(page) => (page.gui.clone(), Some(MenuAt { builder: b, page: p, pages: pages.len() }), Some(page)),
                    None => (format!("{}gen", env.st.pages), None, None),
                }
            }
            None => (format!("{}gen", env.st.pages), None, None),
        };
        let Some(gui) = self.art.gui(env.vfs, &gui_name).or_else(|| self.side_gui(env, "gen")) else { return };
        self.page(ui, env, game, &gui, &gui_name, menu_at.zip(page.as_ref()));
    }

    /// A GUI page: its panel, its gadgets, and extra buttons in the places left free.
    fn page(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, gui: &Gui, gui_name: &str, menu: Option<(MenuAt, &MenuPage)>) {
        let painter = ui.painter().clone();
        if let Some(f) = self.art(env, "commongui", &gui.panel) {
            blit(&painter, &f[0], env.ta, gui.origin, Color32::WHITE);
        }
        let sel = Selection::of(game);
        let queue = self.queue(game);
        // Places several build buttons share (Total Mayhem's): the shares of each, and the place's
        // own button with them, in the page's order (`Grid::share_of`).
        let mut shared: Vec<SharedButtons> = Vec::new();
        if let Some((_, page)) = menu {
            for (i, g) in gui.gadgets.iter().enumerate().filter(|(_, g)| g.kind == 1 && g.attribs & 32 != 0) {
                let Some(place) = gui.grid.share_of(g.rect) else { continue };
                let Some(unit) = page.unit_at(&gui.grid, i, g.rect) else { continue };
                let zone = g.rect.intersect(gui.grid.square(place)).translate(gui.origin.to_vec2());
                match shared.iter_mut().find(|(p, _)| *p == place) {
                    Some((_, zones)) => zones.push((i, zone, unit)),
                    None => shared.push((place, vec![(i, zone, unit)])),
                }
            }
            for (i, g) in gui.gadgets.iter().enumerate().filter(|(_, g)| g.kind == 1 && g.attribs & 32 != 0 && gui.grid.is_place(g.rect)) {
                let place = gui.grid.place_of(g.rect);
                if let Some((_, zones)) = shared.iter_mut().find(|(p, _)| *p == place)
                    && let Some(unit) = page.unit_at(&gui.grid, i, g.rect)
                {
                    zones.push((i, g.rect.translate(gui.origin.to_vec2()), unit));
                }
            }
        }
        let (mut shown, mut small, mut wide) = (Vec::new(), Vec::new(), Vec::new());
        for (i, g) in gui.gadgets.iter().enumerate() {
            if g.kind != 1 {
                continue;
            }
            let rect = g.rect.translate(gui.origin.to_vec2());
            let id = ui.id().with(("gadget", i));
            if g.attribs & 32 != 0 {
                if let Some((_, page)) = menu
                    && !shared.iter().any(|(_, zones)| zones.iter().any(|&(index, ..)| index == i))
                {
                    self.build_button(ui, env, game, rect, id, page.unit_at(&gui.grid, i, g.rect), gui_name, &queue);
                }
                continue;
            }
            let name = env.st.prefixes.iter().find_map(|p| g.name.strip_prefix(p.as_str())).unwrap_or(g.name.as_str());
            let Some(action) = action_of(name) else { continue };
            if self.gadget(ui, env, game, &sel, g, rect, id, action, menu.map(|m| m.0)) {
                shown.push(rect);
            } else if g.rect.width() >= 100.0 {
                wide.push(rect);
            } else {
                small.push(rect);
            }
        }
        // Places of hidden gadgets another gadget doesn't cover.
        small.retain(|r| !shown.iter().any(|s| s.intersects(r.shrink(1.0))));
        wide.retain(|r| !shown.iter().any(|s| s.intersects(r.shrink(1.0))));
        for (place, zones) in &shared {
            let square = gui.grid.square(*place).translate(gui.origin.to_vec2());
            let zones: Vec<(Rect, usize)> = zones.iter().map(|&(_, zone, unit)| (zone, unit)).collect();
            self.shared_build_place(ui, env, game, square, &zones, ui.id().with(("shared", *place)), gui_name, &queue);
        }
        self.extras(ui, env, game, &sel, small, wide);
    }

    fn queue(&self, game: &Game) -> Queue {
        let Some(u) = game.selection.first().and_then(|&id| game.sim.unit(id)) else { return Queue::default() };
        if !game.sim.unit_type(u).is_factory {
            return Queue::default();
        }
        let mut counts = HashMap::new();
        for &t in &u.factory_queue {
            *counts.entry(t).or_default() += 1;
        }
        // (Of a squad, how far all of it has come.)
        let under_way = game.sim.order_under_way(u).map(|(_, _, done)| done).or_else(|| Some(game.sim.unit(u.build?.target)?.build_progress));
        let progress = under_way.map_or(0.0, |done| done.to_f32().clamp(0.0, 1.0));
        Queue { factory: true, counts, front: u.factory_queue.front().map(|&t| (t, progress)) }
    }

    /// One of the GUIs' standard gadgets, doing what it says when clicked. Returns whether
    /// it shows: orders the selection can't carry out leave their place free.
    #[allow(clippy::too_many_arguments)]
    fn gadget(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, sel: &Selection, g: &Gadget, rect: Rect, id: egui::Id, action: Action, menu: Option<MenuAt>) -> bool {
        let (shown, enabled) = match action {
            Action::OrdersTab | Action::Stop => (true, true),
            Action::BuildTab => (true, builder(game).is_some()),
            Action::Prev | Action::Next => (menu.is_some(), menu.is_some_and(|m| m.pages > 1)),
            // Transports keep UNLOAD, greyed while empty.
            Action::Mode(CommandMode::Unload) => (sel.transport || game.mode_available(CommandMode::Unload), game.mode_available(CommandMode::Unload)),
            Action::Mode(m) => (game.mode_available(m), true),
            Action::Fire => (sel.fire.is_some(), true),
            Action::Movement => (sel.movement.is_some(), true),
            Action::OnOff => (sel.active.is_some(), true),
            Action::Cloak => (sel.cloak.is_some(), true),
        };
        if !shown {
            return false;
        }
        // (The button that loads and unloads by the fire orders has pictures of its own, the unit's: LOAD,
        // UNLOAD, NO ORDERS. Without them it is lettered.)
        let loading = sel.loading.as_ref().filter(|_| action == Action::Fire);
        let art = match loading {
            Some(page) => loading_frames(&mut self.art, env.vfs, &env.data.palette, &env.st.prefixes, page),
            None => self.art(env, "commongui", &g.name),
        };
        let lettered = match (&art, loading, sel.fire) {
            (None, Some(_), Some((v, same))) => Some(if same { crate::orders::LOADING[usize::from(v.min(2))].1 } else { n("MIXED LOADING") }),
            (None, ..) => return false,
            _ => None,
        };
        let resp = match lettered {
            Some(words) => self.plate_button(ui, env, rect, id, &[words], false, true),
            None => ui.interact(env.ta.rect(rect), id, Sense::click()),
        };
        // (For the tutorial's guide: the way to the build menu, its pages, the orders.)
        match action {
            Action::BuildTab if enabled && !self.building => self.anchors.build_page(resp.rect),
            Action::Prev if enabled => self.anchors.pager(Some(resp.rect), None),
            Action::Next if enabled => self.anchors.pager(None, Some(resp.rect)),
            Action::Fire => self.anchors.order("fire_state", resp.rect),
            Action::Mode(m) if enabled => {
                if let Some(a) = mode_action(m) {
                    self.anchors.order(a, resp.rect);
                }
            }
            _ => {}
        }
        let down = enabled && resp.is_pointer_button_down_on();
        let n = art.as_ref().map_or(0, |frames| frames.len());
        let frame = match action {
            // State buttons: a frame per state, then "mixed", pressed and greyed (which TA: Escalation's
            // Valkyrie's has none of).
            Action::Fire | Action::Movement | Action::OnOff | Action::Cloak => {
                let states = if loading.is_some() { 3 } else { n.saturating_sub(3).max(1) };
                let value = match action {
                    Action::Fire => sel.fire.map(|(v, same)| (v as usize, same)),
                    Action::Movement => sel.movement.map(|(v, same)| (v as usize, same)),
                    Action::OnOff => sel.active.map(|(v, same)| (v as usize, same)),
                    _ => sel.cloak.map(|(v, same)| (v as usize, same)),
                };
                state_frame(states, value, down)
            }
            // Buttons: up, down, greyed. Tabs and pending orders stay down.
            _ => {
                let on = match action {
                    Action::OrdersTab => !self.building || builder(game).is_none(),
                    Action::BuildTab => self.building && builder(game).is_some(),
                    Action::Mode(m) => game.command_mode == Some(m),
                    _ => false,
                };
                if !enabled {
                    2
                } else if down || on {
                    1
                } else {
                    0
                }
            }
        };
        if let Some(frames) = &art {
            blit(ui.painter(), &frames[frame.min(n - 1)], env.ta, rect.min, Color32::WHITE);
        }
        if resp.hovered() {
            self.tip = Some(action_tip(action, game, menu));
        }
        if !enabled {
            return true;
        }
        // Its key (TA's quickkey) presses it too; state buttons step back on a right-click.
        let key = self.key_hit(g.quickkey);
        let back = resp.secondary_clicked();
        if !resp.clicked() && !key && !(back && matches!(action, Action::Fire | Action::Movement | Action::OnOff | Action::Cloak)) {
            return true;
        }
        match action {
            Action::OrdersTab => self.building = false,
            Action::BuildTab => self.building = true,
            Action::Prev | Action::Next => {
                if let Some(m) = menu {
                    let page = if action == Action::Next { (m.page + 1) % m.pages } else { (m.page + m.pages - 1) % m.pages };
                    self.build_page.insert(m.builder, page);
                }
            }
            Action::Stop => {
                game.stop_selection();
                game.command_mode = None;
            }
            Action::Mode(m) => game.set_command_mode(if game.command_mode == Some(m) { None } else { Some(m) }),
            Action::Fire if sel.made => {
                game.step_made_fire(back);
            }
            Action::Movement if sel.made => {
                game.step_made_movement(back);
            }
            Action::Fire => {
                if let Some((v, _)) = sel.fire {
                    game.set_states(Some(cycle(v, 3, back)), None);
                }
            }
            Action::Movement => {
                if let Some((v, _)) = sel.movement {
                    game.set_states(None, Some(cycle(v, 3, back)));
                }
            }
            Action::OnOff => {
                if let Some((on, _)) = sel.active {
                    game.set_active(!on);
                }
            }
            Action::Cloak => game.toggle_cloak(),
        }
        true
    }

    /// A build menu button: the unit's art, or the empty-place patch. Builders pick what to
    /// place; factories queue one (Shift: five) and a right-click takes one off.
    #[allow(clippy::too_many_arguments)]
    fn build_button(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, rect: Rect, id: egui::Id, unit: Option<usize>, gui_name: &str, queue: &Queue) {
        let painter = ui.painter().clone();
        let ta = env.ta;
        let Some(unit) = unit else {
            if let Some(f) = self.art(env, "commongui", "IGPATCH") {
                blit(&painter, &f[0], ta, rect.min, Color32::WHITE);
            }
            return;
        };
        let name = game.sim.types.get(unit).name.clone();
        let frames = self.art.unit_button(env.vfs, &env.data.palette, gui_name, &name);
        let allowed = game.sim.is_allowed(unit);
        let resp = ui.interact(ta.rect(rect), id, Sense::click());
        self.anchors.picture(unit, resp.rect);
        let placing = game.placement.as_ref().is_some_and(|p| p.type_id == unit);
        let down = allowed && (resp.is_pointer_button_down_on() || placing);
        let square = Rect::from_min_size(rect.min, vec2(64.0, 64.0));
        let place = ta.snap(square);
        match &frames {
            Some(f) if f.len() >= 3 => blit(&painter, &f[if !allowed { 2 } else if down { 1 } else { 0 }], ta, rect.min, Color32::WHITE),
            Some(f) => {
                fill(&painter, &f[0], ta, square, if allowed { Color32::WHITE } else { Color32::from_gray(90) });
                if down {
                    painter.rect_filled(place, 0.0, Color32::from_white_alpha(36));
                }
            }
            None => {
                painter.rect_filled(place, 0.0, Color32::from_gray(34));
                if let Some(font) = &env.st.font_gui {
                    text(&painter, font, ta, rect.min.x + 32.0, rect.min.y + 26.0, Align::Center, &name, pal().classic_dim);
                }
            }
        }
        // Factories: how many are queued, and how far the one in production is.
        if let (Some(&n), Some(font)) = (queue.counts.get(&unit), &env.st.font_gui) {
            text(&painter, font, ta, rect.min.x + 4.0, rect.min.y + 3.0, Align::Left, &n.to_string(), Color32::WHITE);
        }
        if let Some((_, done)) = queue.front.filter(|&(q, _)| q == unit) {
            let r = Rect::from_min_size(pos2(rect.min.x + 2.0, rect.min.y + 59.0), vec2(60.0, 2.0));
            painter.rect_filled(ta.snap(r), 0.0, Color32::from_black_alpha(170));
            bar(&painter, ta, Rect::from_min_size(r.min, vec2(60.0, 2.0)), done, &env.data.palette, 225);
        }
        if resp.hovered() {
            self.tip = Some(Tip::Unit(unit));
        }
        let resp = facts_over(resp, game, unit);
        if allowed {
            build_click(game, &resp, unit, queue);
        }
    }

    /// A place several build buttons share ([`crate::hud_classic_art::Grid::share_of`]: Total
    /// Mayhem's long-range guns, a variant for each way they face round one picture, the side
    /// clicked the way the gun faces; its plants' halves, land and sea), as TA laid it out: each
    /// unit's picture over its zone (`zones`, TA pixels, in the page's order; a build picture
    /// shown as its part of the place's), and the zone pointed at is the button, the first
    /// holding the pointer: lit, its unit's facts shown, its unit built by a click.
    #[allow(clippy::too_many_arguments)]
    fn shared_build_place(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, square: Rect, zones: &[(Rect, usize)], id: egui::Id, gui_name: &str, queue: &Queue) {
        let painter = ui.painter().clone();
        let ta = env.ta;
        let resp = ui.interact(ta.rect(square), id, Sense::click());
        for &(_, unit) in zones {
            self.anchors.picture(unit, resp.rect);
        }
        let zone_of = |p: Pos2| zones.iter().position(|&(zone, _)| ta.rect(zone).contains(p));
        let pointed = resp.hover_pos().and_then(zone_of);
        // (The last first: the first is over the others where they overlap, as it takes the
        // pointer there.)
        for (k, &(zone, unit)) in zones.iter().enumerate().rev() {
            let name = game.sim.types.get(unit).name.clone();
            let frames = self.art.unit_button(env.vfs, &env.data.palette, gui_name, &name);
            let allowed = game.sim.is_allowed(unit);
            let placing = game.placement.as_ref().is_some_and(|p| p.type_id == unit);
            let down = allowed && ((pointed == Some(k) && resp.is_pointer_button_down_on()) || placing);
            let clip = painter.with_clip_rect(ta.rect(zone).intersect(painter.clip_rect()));
            match &frames {
                // (Its own art, as its button was laid out.)
                Some(f) if f.len() >= 3 => blit(&clip, &f[if !allowed { 2 } else if down { 1 } else { 0 }], ta, zone.min, Color32::WHITE),
                Some(f) => fill(&clip, &f[0], ta, square, if allowed { Color32::WHITE } else { Color32::from_gray(90) }),
                None => {
                    clip.rect_filled(ta.snap(zone), 0.0, Color32::from_gray(34));
                }
            }
            if down {
                clip.rect_filled(ta.snap(zone), 0.0, Color32::from_white_alpha(36));
            }
        }
        let Some(k) = pointed else { return };
        // The zone pointed at stands out: the rest of the place dimmed, where the zone does not
        // take the pointer (in eighths of the place).
        let cell = square.width() / 8.0;
        for row in 0..8 {
            for col in 0..8 {
                let r = Rect::from_min_size(square.min + vec2(col as f32, row as f32) * cell, vec2(cell, cell));
                if zone_of(ta.rect(r).center()) != Some(k) {
                    painter.rect_filled(ta.snap(r), 0.0, Color32::from_black_alpha(110));
                }
            }
        }
        let unit = zones[k].1;
        self.tip = Some(Tip::Unit(unit));
        let resp = facts_over(resp, game, unit);
        if game.sim.is_allowed(unit) {
            build_click(game, &resp, unit, queue);
        }
    }

    /// A button TA has no art for: a face made like its order buttons, lettered in their
    /// style (the first label that fits).
    #[allow(clippy::too_many_arguments)]
    fn plate_button(&mut self, ui: &egui::Ui, env: &Env, rect: Rect, id: egui::Id, labels: &[&str], on: bool, enabled: bool) -> egui::Response {
        let painter = ui.painter().clone();
        let ta = env.ta;
        let resp = ui.interact(ta.rect(rect), id, Sense::click());
        let down = enabled && (on || resp.is_pointer_button_down_on());
        // The art of TA's buttons is a pixel smaller than their gadgets.
        let face = Rect::from_min_size(rect.min, rect.size() - vec2(1.0, 1.0));
        let plate = self.art.plate(face.width() as u32, face.height() as u32);
        fill(&painter, &plate, ta, face, if enabled { Color32::WHITE } else { Color32::from_gray(150) });
        // Pressed (or on), lit up like TA's down frames.
        if down {
            painter.rect_filled(ta.snap(face.shrink(1.0)), 0.0, Color32::from_white_alpha(44));
        }
        if let Some(font) = &env.st.font_button {
            let label = labels.iter().map(|l| t(l)).find(|l| font.width(l) <= face.width() - 6.0).or(labels.last().map(|l| t(l))).unwrap_or("");
            let nudge = if down { 1.0 } else { 0.0 };
            let color = if !enabled {
                Color32::from_gray(110)
            } else if down {
                pal().classic_pressed
            } else {
                pal().classic_button
            };
            text(&painter, font, ta, face.center().x + nudge, face.center().y - font.height / 2.0 + nudge, Align::Center, label, color);
        }
        resp
    }

    /// A two-state toggle in a state button's place, on the side's ON/OFF art: its blank
    /// face, the light of the state and our label.
    fn wide_toggle(&mut self, ui: &egui::Ui, env: &Env, rect: Rect, id: egui::Id, labels: &[&str], on: bool) -> egui::Response {
        let art = [env.st.prefix.clone(), env.st.pages.to_ascii_uppercase()].into_iter().find_map(|p| self.art(env, "commongui", &format!("{p}ONOFF")).filter(|f| f.len() >= 4));
        let Some(f) = art else {
            return self.plate_button(ui, env, rect, id, labels, on, true);
        };
        let painter = ui.painter().clone();
        let ta = env.ta;
        let resp = ui.interact(ta.rect(rect), id, Sense::click());
        blit(&painter, &f[3], ta, rect.min, Color32::WHITE);
        // The lights sit right of x = 90 (the first lit is OFF, the second ON).
        let lights = &f[if on { 1 } else { 0 }];
        let (x0, w) = (90.0, lights.size.x);
        let r = Rect::from_min_size(pos2(rect.min.x + x0, rect.min.y), vec2(w - x0, lights.size.y));
        part(&painter, lights, ta, r, Rect::from_min_max(pos2(x0 / w, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        if let Some(font) = &env.st.font_button {
            let label = labels.iter().map(|l| t(l)).find(|l| font.width(l) <= x0 - 8.0).or(labels.last().map(|l| t(l))).unwrap_or("");
            let nudge = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
            text(&painter, font, ta, rect.min.x + 5.0 + nudge, rect.center().y - font.height / 2.0 + nudge, Align::Left, label, pal().classic_button);
        }
        resp
    }

    /// Commands TA's GUIs have no gadget for, in the page's free places: the order ones
    /// where order buttons would be (bottom right first), the toggles where state buttons
    /// would be (top first) or else in order places.
    fn extras(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, sel: &Selection, mut small: Vec<Rect>, mut wide: Vec<Rect>) {
        // Sorted so that `pop` takes the bottom-right order place and the top state place;
        // gadgets sharing a place (LOAD and BLAST) leave it once.
        small.sort_by(|a, b| a.min.y.total_cmp(&b.min.y).then(a.min.x.total_cmp(&b.min.x)));
        wide.sort_by(|a, b| b.min.y.total_cmp(&a.min.y));
        small.dedup_by(|a, b| a.intersects(b.shrink(1.0)));
        wide.dedup_by(|a, b| a.intersects(b.shrink(1.0)));
        let teleport = (CommandMode::Teleport, &[n("TELEPORT"), n("WARP")][..], n("Teleport: go to a place in an instant, once its charge is paid"), "teleport");
        // (Teleporting first: a commander that can teleport has one order place free on its page,
        // FIGHT going by its key there; where none is free, in a state place left once the rest
        // have theirs, below.)
        let mut teleport_late = false;
        for (mode, labels, what, action) in [
            teleport,
            (CommandMode::Fight, &[n("FIGHT")][..], n("Attack-move: head for a place, fighting on the way"), "fight"),
            (CommandMode::Resurrect, &[n("RESURRECT"), n("REVIVE")][..], n("Raise a wreck back into the unit it was"), "resurrect"),
            (CommandMode::RemoteView, &[n("REMOTE VIEW"), n("VIEW")][..], n("View from afar: see round a place far off for as long as its energy is paid"), "remote_view"),
        ] {
            if !game.mode_available(mode) {
                continue;
            }
            let Some(r) = small.pop() else {
                teleport_late |= mode == CommandMode::Teleport;
                continue;
            };
            self.extra_order(ui, env, game, r, (mode, labels, what, action));
        }
        // Upgrade in place, where the selection has an upgrade (TA has no gadget for it).
        if game.upgrade_offer().is_some()
            && let Some(r) = small.pop()
        {
            let on = game.selection.iter().filter_map(|&id| game.sim.unit(id)).any(|u| matches!(u.orders.front(), Some(ta_sim::Order::Upgrade(_))));
            let resp = self.plate_button(ui, env, r, ui.id().with("extra_upgrade"), &[n("UPGRADE"), n("UPGR")], on, true);
            self.anchors.order("upgrade", resp.rect);
            if resp.hovered() {
                // (TA's bar holds a line: what it upgrades into and what that costs.)
                let tip = crate::orders::upgrade_tip(game).lines().take(2).collect::<Vec<_>>().join("  ·  ");
                self.tip = Some(Tip::Text(n("UPGRADE").into(), tip));
            }
            if resp.clicked() {
                game.upgrade_selection(ui.input(|i| i.modifiers.shift));
            }
        }
        // A weapon toggle, where the selection has one (TA has no gadget for it): in a state place,
        // else an order place (`game/abilities.rs`).
        if let Some(state) = game.weapon_toggle() {
            let name = ta_ui::i18n::upper(&state.name);
            let labels = [name.as_str(), n("TOGGLE")];
            let resp = match (wide.pop(), small.pop()) {
                (Some(r), unused) => {
                    small.extend(unused);
                    Some(self.wide_toggle(ui, env, r, ui.id().with("extra_toggle"), &labels, state.on))
                }
                (None, Some(r)) => Some(self.plate_button(ui, env, r, ui.id().with("extra_toggle"), &labels, state.on, true)),
                (None, None) => None,
            };
            if let Some(resp) = resp {
                self.anchors.order("weapon_toggle", resp.rect);
                if resp.hovered() {
                    self.tip = Some(Tip::Text(name.clone(), game.weapon_toggle_tip()));
                }
                if resp.clicked() {
                    game.toggle_selection_weapons();
                }
            }
        }
        // A metal maker's automatic switch, likewise.
        if let Some(auto) = game.selection_auto_switch() {
            let (labels, on) = ([crate::hud::AUTO_SWITCH, n("AUTO")], auto == crate::game::Power::On);
            let resp = match (wide.pop(), small.pop()) {
                (Some(r), unused) => {
                    small.extend(unused);
                    Some(self.wide_toggle(ui, env, r, ui.id().with("extra_auto_switch"), &labels, on))
                }
                (None, Some(r)) => Some(self.plate_button(ui, env, r, ui.id().with("extra_auto_switch"), &labels, on, true)),
                (None, None) => None,
            };
            if let Some(resp) = resp {
                if resp.hovered() {
                    self.tip = Some(Tip::Text(crate::hud::AUTO_SWITCH.into(), crate::hud::AUTO_SWITCH_TIP.into()));
                }
                if resp.clicked() {
                    game.toggle_auto_switch();
                }
            }
        }
        // Enhancements, where the selection's first unit has them (TA has no gadget for them):
        // their list beside the panel. (In an order place, else a state place: a Commander's
        // orders take every order place TA's page has.)
        if enhanceable(game).is_some()
            && let Some(r) = small.pop().or_else(|| wide.pop())
        {
            let resp = self.plate_button(ui, env, r, ui.id().with("extra_enhance"), &[n("ENHANCE"), n("ENH")], self.enhancing, true);
            self.anchors.order("enhance", resp.rect);
            if resp.hovered() {
                self.tip = Some(Tip::Text(n("ENHANCE").into(), n("Enhancements: parts it installs on itself, one a slot").into()));
            }
            if resp.clicked() {
                self.enhancing = !self.enhancing;
            }
        }
        if let Some(on) = sel.repeat {
            let labels = [n("REPEAT BUILD"), n("REPEAT")];
            let resp = match (wide.pop(), small.pop()) {
                (Some(r), unused) => {
                    small.extend(unused);
                    Some(self.wide_toggle(ui, env, r, ui.id().with("extra_repeat"), &labels, on))
                }
                (None, Some(r)) => Some(self.plate_button(ui, env, r, ui.id().with("extra_repeat"), &labels, on, true)),
                (None, None) => None,
            };
            if let Some(resp) = resp {
                self.anchors.repeat = Some(resp.rect);
                if resp.hovered() {
                    self.tip = Some(Tip::Text(n("REPEAT").into(), n("Finished units go back on the end of the queue").into()));
                }
                if resp.clicked() {
                    game.set_repeat(!on);
                }
            }
        }
        let on = sel.destructing;
        let labels = [n("SELF-DESTRUCT"), n("SELF-D")];
        let resp = match (small.pop(), wide.pop()) {
            (Some(r), _) => Some(self.plate_button(ui, env, r, ui.id().with("extra_destruct"), &labels, on, true)),
            (None, Some(r)) => Some(self.wide_toggle(ui, env, r, ui.id().with("extra_destruct"), &labels, on)),
            (None, None) => None,
        };
        if let Some(resp) = resp {
            if resp.hovered() {
                self.tip = Some(Tip::Text(n("SELF-DESTRUCT").into(), game.keys.with_key(t("Blow up after a five-second countdown; again to cancel"), "self_destruct")));
            }
            if resp.clicked() {
                game.self_destruct_selection();
            }
        }
        if teleport_late && let Some(r) = wide.pop() {
            self.extra_order(ui, env, game, r, teleport);
        }
    }

    /// An order TA's GUIs have no gadget for (`extras`), its button at `r`: lit while its order is
    /// being given, a click giving it (again: not).
    fn extra_order(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, r: Rect, (mode, labels, what, action): (CommandMode, &[&'static str], &'static str, &'static str)) {
        let on = game.command_mode == Some(mode);
        let resp = self.plate_button(ui, env, r, ui.id().with(("extra", mode.label())), labels, on, true);
        self.anchors.order(action, resp.rect);
        if resp.hovered() {
            self.tip = Some(Tip::Text(ta_ui::i18n::upper(t(mode.label_for(game))), game.keys.with_key(t(what), action)));
        }
        if resp.clicked() {
            game.set_command_mode(if on { None } else { Some(mode) });
        }
    }

    /// Nothing selected: the side's main page with the score and the ALLIES, SHARE and
    /// OPTIONS buttons.
    fn main_page(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game) {
        let Some(gui) = self.side_gui(env, "main") else { return };
        let painter = ui.painter().clone();
        if let Some(f) = self.art(env, "commongui", &gui.panel) {
            blit(&painter, &f[0], env.ta, gui.origin, Color32::WHITE);
        }
        let Some(p) = game.sim.players.get(game.hud_player() as usize) else { return };
        let limit = game.sim.unit_limit;
        // (Against the limit, a squad counts as one.)
        let (kills, lost, units) = (p.stats.kills, p.stats.lost, if limit < u32::MAX { game.sim.places(p.index) } else { p.unit_count });
        let allies = !game.allies().is_empty();
        for (i, g) in gui.gadgets.iter().enumerate() {
            let rect = g.rect.translate(gui.origin.to_vec2());
            let id = ui.id().with(("main", i));
            match (g.kind, g.name.as_str()) {
                (5, label @ ("KILLS" | "LOSSES" | "TOTALUNITS")) => {
                    let line = match label {
                        "KILLS" => tf("Kills: {n}", &[("n", &kills)]),
                        "LOSSES" => tf("Losses: {n}", &[("n", &lost)]),
                        _ if limit < u32::MAX => tf("Units: {n}/{limit}", &[("n", &units), ("limit", &limit)]),
                        _ => tf("Units: {n}", &[("n", &units)]),
                    };
                    if let Some(font) = &env.st.font_gui {
                        text(&painter, font, env.ta, rect.min.x, rect.min.y, Align::Left, &line, pal().classic_button);
                    }
                }
                (1, "ALLIES") => {
                    let resp = self.plate_button(ui, env, rect, id, &[g.text.as_str(), n("Allies")], self.allies, true);
                    if resp.hovered() {
                        self.tip = Some(Tip::Text(n("ALLIES").into(), game.keys.tip(n("Every player at a glance (or hold {key})"), "players")));
                    }
                    if resp.clicked() || self.key_hit(g.quickkey) {
                        self.allies = !self.allies;
                    }
                }
                (1, "SHARE") => {
                    let resp = self.plate_button(ui, env, rect, id, &[g.text.as_str(), n("Share")], self.share, allies);
                    if resp.hovered() {
                        self.tip = Some(Tip::Text(n("SHARE").into(), if allies { n("Send your allies metal, energy or units") } else { n("You have no allies to share with") }.into()));
                    }
                    if (resp.clicked() || self.key_hit(g.quickkey)) && allies {
                        self.share = !self.share;
                    }
                }
                (1, "OPTIONS") => {
                    let resp = self.plate_button(ui, env, rect, id, &[if g.text.is_empty() { n("Options Menu") } else { g.text.as_str() }, n("Options")], false, true);
                    if resp.hovered() {
                        self.tip = Some(Tip::Text(n("OPTIONS").into(), n("The game menu: options, saving, leaving").into()));
                    }
                    if resp.clicked() || self.key_hit(g.quickkey) {
                        self.open_menu = true;
                    }
                }
                _ => {}
            }
        }
    }

    // ---- Top bar ----------------------------------------------------------------------

    fn top_bar(&mut self, ui: &mut egui::Ui, env: &Env, game: &mut Game) {
        let painter = ui.painter().clone();
        let ta = env.ta;
        let end = (ui.max_rect().right() - ta.origin.x) / ta.s;
        // TA's bar starts a pixel into the side panel.
        match self.art(env, &env.st.intgaf, "PANELTOP") {
            Some(f) => strip(&painter, &f[0], ta, pos2(SIDE_W - 1.0, 0.0), end, 24.0),
            None => {
                painter.rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(12, 13, 17));
            }
        }
        let (Some(l), Some(font)) = (env.st.layout.clone(), env.st.font.clone()) else { return };
        let Some(p) = game.sim.players.get(game.hud_player() as usize) else { return };
        if let (Some(b), Some(f)) = (l.get("LOGO"), self.emblem(env, &p.side)) {
            fill(&painter, &f[(p.color as usize).min(f.len() - 1)], ta, inclusive(b), Color32::WHITE);
        }
        let e = &p.economy;
        let readouts = [
            ("METAL", e.metal, e.metal_capacity, e.metal_income, e.metal_wanted, env.st.metal),
            ("ENERGY", e.energy, e.energy_capacity, e.energy_income, e.energy_wanted, env.st.energy),
        ];
        for (name, amount, cap, income, expense, color) in readouts {
            if let Some(b) = l.get(&format!("{name}BAR")).map(inclusive) {
                let frac = if cap > Fx::ZERO { (amount / cap).to_f32() } else { 0.0 };
                bar(&painter, ta, b, frac, &env.data.palette, color);
                // The amount under the bar's middle, the storage over its ends.
                if let Some(r) = l.get(&format!("{name}NUM")) {
                    text(&painter, &font, ta, b.center().x, r.min.y, Align::Center, &format!("{:.0}", amount.to_f32()), pal().classic_text);
                }
                if let Some(r) = l.get(&format!("{name}0")) {
                    text(&painter, &font, ta, r.min.x, r.min.y, Align::Left, "0", pal().classic_dim);
                }
                // Its right end (the "+" of the art follows close behind).
                if let Some(r) = l.get(&format!("{name}MAX")) {
                    text(&painter, &font, ta, r.min.x, r.min.y, Align::Right, &format!("{:.0}", cap.to_f32()), pal().classic_dim);
                }
            }
            if let Some(r) = l.get(&format!("{name}PRODUCED")) {
                text(&painter, &font, ta, r.min.x, r.min.y, Align::Left, &rate(income.to_f32()), pal().classic_text);
            }
            if let Some(r) = l.get(&format!("{name}CONSUMED")) {
                text(&painter, &font, ta, r.min.x, r.min.y, Align::Left, &rate(expense.to_f32()), pal().classic_text);
            }
        }
        self.top_extras(ui, env, game, &font, end);
    }

    /// Past TA's 640 pixels, right to left as room allows: the game clock, the unit count,
    /// idle factories and constructors (click selects the next), and the game speed.
    fn top_extras(&mut self, ui: &egui::Ui, env: &Env, game: &mut Game, font: &TaFont, end: f32) {
        let painter = ui.painter().clone();
        let ta = env.ta;
        let secs = game.sim.tick / 30;
        let p = game.sim.players.get(game.hud_player() as usize);
        let limit = game.sim.unit_limit;
        let units = p.map_or(0, |p| if limit < u32::MAX { game.sim.places(p.index) } else { p.unit_count });
        let mut items: Vec<(String, Color32, u8)> = vec![(format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60), pal().classic_text, 0)];
        items.push(if limit < u32::MAX {
            (tf("Units {n}/{limit}", &[("n", &units), ("limit", &limit)]), if units >= limit { Color32::from_rgb(255, 130, 90) } else { pal().classic_text }, 0)
        } else {
            (tf("Units {n}", &[("n", &units)]), pal().classic_text, 0)
        });
        let idle_factories = game.idle_factories().len();
        if idle_factories > 0 {
            items.push((tf("Idle factories {n}", &[("n", &idle_factories)]), Color32::from_rgb(255, 200, 110), 1));
        }
        let idle = game.idle_builders().len();
        if idle > 0 {
            items.push((tf("Idle builders {n}", &[("n", &idle)]), Color32::from_rgb(120, 220, 255), 2));
        }
        // (Pausing puts TA's own title over the battlefield.)
        if !game.paused && (game.speed - 1.0).abs() > 0.01 {
            items.push((tf("Speed x{speed}", &[("speed", &format!("{:.2}", game.speed))]), pal().classic_text, 0));
        }
        let y = ((TOP_H - font.height) / 2.0).round();
        let mut x = end - 8.0;
        for (label, color, click) in items {
            let w = font.width(&label);
            if x - w < TA_WIDTH + 6.0 {
                break;
            }
            text(&painter, font, ta, x, y, Align::Right, &label, color);
            if click > 0 {
                let r = ta.rect(Rect::from_min_size(pos2(x - w, y), vec2(w, font.height)));
                let resp = ui.interact(r, ui.id().with(("idle", click)), Sense::click());
                if resp.hovered() {
                    let (what, key) = if click == 1 { (n("Select the next factory with nothing to build ({key})"), "idle_factory") } else { (n("Select the next idle constructor ({key})"), "idle_builder") };
                    self.tip = Some(Tip::Text(ta_ui::i18n::upper(&label), game.keys.tip(what, key)));
                }
                if resp.clicked() {
                    if click == 1 {
                        game.select_next_idle_factory();
                    } else {
                        game.select_next_idle_builder();
                    }
                }
            }
            x -= w + 16.0;
        }
    }

    // ---- Bottom bar -------------------------------------------------------------------

    fn bottom_bar(&mut self, ui: &mut egui::Ui, env: &Env, game: &Game) {
        let painter = ui.painter().clone();
        let tb = env.tb;
        let end = (ui.max_rect().right() - tb.origin.x) / tb.s;
        match self.art(env, &env.st.intgaf, "PANELBOT") {
            Some(f) => strip(&painter, &f[0], tb, pos2(SIDE_W, TA_HEIGHT - BOTTOM_H), end, 40.0),
            None => {
                painter.rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(12, 13, 17));
            }
        }
        let (Some(l), Some(font)) = (env.st.layout.clone(), env.st.font.clone()) else { return };
        let at = |name: &str, x: f32, y: f32| l.get(name).map_or(pos2(x, y), |r| r.min);
        match self.tip.take() {
            Some(Tip::Unit(id)) => {
                let t = game.sim.types.get(id);
                let (name, desc) = (at("NAME", 132.0, 452.0), at("DESCRIPTION", 132.0, 465.0));
                // (Of a unit that comes by the squad, the squad's.)
                let maker = game.selection.first().and_then(|&b| game.sim.unit(b)).map(|b| game.sim.unit_type(b));
                let squad = maker.map_or(1, |b| t.made_at_once(b));
                let called = if squad > 1 { format!("{squad} × {}", td(&t.def.display_name)) } else { td(&t.def.display_name).to_string() };
                text(&painter, &font, tb, name.x, name.y, Align::Left, &called, pal().classic_text);
                text(&painter, &font, tb, desc.x, desc.y, Align::Left, td(&t.def.description), pal().classic_dim);
                // Costs where the hovered unit goes; the time with the selected builder.
                let x = at("DAMAGEBAR2", 510.0, 463.0).x - 34.0;
                let metal = format!("{}  ", tf("Metal {n}", &[("n", &format!("{:.0}", t.cost_metal.to_f32() * squad as f32))]));
                text(&painter, &font, tb, x, name.y, Align::Left, &metal, self.color(env, env.st.metal));
                text(&painter, &font, tb, x + font.width(&metal), name.y, Align::Left, &tf("Energy {n}", &[("n", &format!("{:.0}", t.cost_energy.to_f32() * squad as f32))]), self.color(env, env.st.energy));
                let rate = maker.map_or(Fx::ZERO, |b| b.worker_rate);
                if rate > Fx::ZERO {
                    let secs = (t.build_time / rate).to_f32() * squad as f32 / 30.0;
                    text(&painter, &font, tb, x, desc.y, Align::Left, &tf("Build time {time}", &[("time", &crate::hud::duration(secs))]), pal().classic_dim);
                }
            }
            Some(Tip::Text(name, what)) => {
                let (n, d) = (at("NAME", 132.0, 452.0), at("DESCRIPTION", 132.0, 465.0));
                text(&painter, &font, tb, n.x, n.y, Align::Left, t(&name), pal().classic_text);
                text(&painter, &font, tb, d.x, d.y, Align::Left, t(&what), pal().classic_dim);
            }
            None => self.selected_readout(&painter, env, game, &l, &font),
        }
        self.hovered_readout(&painter, env, game, &l, &font);
    }

    fn color(&self, env: &Env, index: u8) -> Color32 {
        let [r, g, b] = env.data.palette.rgb(index);
        Color32::from_rgb(r, g, b)
    }

    /// The first selected unit: emblem, name, health (and build progress), and what it
    /// makes and uses.
    fn selected_readout(&mut self, painter: &egui::Painter, env: &Env, game: &Game, l: &SideLayout, font: &TaFont) {
        let tb = env.tb;
        let Some(u) = game.selection.first().and_then(|&id| game.sim.unit(id)) else { return };
        let t = game.sim.unit_type(u);
        let owner = game.sim.players.get(u.owner as usize);
        if let (Some(b), Some(p)) = (l.get("LOGO2"), owner) && let Some(f) = self.emblem(env, &p.side) {
            fill(painter, &f[(p.color as usize).min(f.len() - 1)], tb, inclusive(b), Color32::WHITE);
        }
        let n = game.selection.len();
        let same = game.selection.iter().all(|&id| game.sim.unit(id).is_some_and(|o| o.type_id == u.type_id));
        let shown = td(&t.def.display_name);
        let name = match (n, same) {
            (1, _) => shown.to_string(),
            (_, true) => format!("{shown} x{n}"),
            _ => tf("{name} +{n} more", &[("name", &shown), ("n", &(n - 1))]),
        };
        let at = l.get("UNITNAME").map_or(pos2(245.0, 452.0), |r| r.min);
        text(painter, font, tb, at.x, at.y, Align::Center, &name, pal().classic_text);
        if let Some(b) = l.get("DAMAGEBAR").map(inclusive) {
            health(painter, env, b, u, t, &game.sim);
        }
        // A missile silo or anti-missile system: the missiles ready and the next one, under the
        // health bar (where an unfinished unit's build progress goes).
        if u.is_complete() && let Some((line, _)) = crate::hud::stockpile(&game.sim, u) {
            let y = l.get("DAMAGEBAR").map_or(466.0, |r| inclusive(r).max.y) + 1.0;
            text(painter, font, tb, at.x, y, Align::Center, &line, pal().classic_dim);
        }
        // Upgrading in place, or installing an enhancement: into what and how far, there too.
        if let Some((job, done)) = game.sim.self_work_progress(u).filter(|_| game.may_inspect(u.owner)) {
            let y = l.get("DAMAGEBAR").map_or(466.0, |r| inclusive(r).max.y) + 1.0;
            let pct = format!("{:.0}", (done.to_f32() * 100.0).floor());
            let (line, short) = match job {
                ta_sim::SelfJob::Upgrade(to) => (tf("Upgrading into {name}: {pct}%", &[("name", &crate::orders::upgrade_name(&game.sim, u.type_id, to)), ("pct", &pct)]), ta_ui::i18n::t("UPGRADE")),
                ta_sim::SelfJob::Enhance(index) => (tf("Installing {name}: {pct}%", &[("name", &crate::hud::enhance::name(t, index)), ("pct", &pct)]), ta_ui::i18n::t("ENHANCE")),
            };
            // (The button's word and how far, where the line would run into the figures beside it.)
            let room = l.get("UNITMETALMAKE").map_or(f32::INFINITY, |r| 2.0 * (r.min.x - at.x - 6.0));
            let line = if font.width(&line) > room { format!("{short} {pct}%") } else { line };
            text(painter, font, tb, at.x, y, Align::Center, &line, pal().classic_text);
        }
        // A constructor on duty, there too (TA's panel has no button for it: the key gives one).
        if let Some(duty) = game.duty_of(u.id) {
            let y = l.get("DAMAGEBAR").map_or(466.0, |r| inclusive(r).max.y) + 1.0;
            text(painter, font, tb, at.x, y, Align::Center, &tf("On duty: {duty}", &[("duty", &ta_ui::i18n::t(crate::game::duty::label(duty)))]), pal().classic_text);
        }
        let [mm, mu, em, eu] = flows(&game.sim, u);
        let (metal, energy) = (self.color(env, env.st.metal), self.color(env, env.st.energy));
        for (name, value, sign, color) in [("UNITMETALMAKE", mm, "+", metal), ("UNITMETALUSE", mu, "-", metal), ("UNITENERGYMAKE", em, "+", energy), ("UNITENERGYUSE", eu, "-", energy)] {
            if let Some(r) = l.get(name) {
                text(painter, font, tb, r.min.x, r.min.y, Align::Left, &format!("{sign}{}", rate(value)), color);
            }
        }
    }

    /// The unit (or wreck, rock, tree) under the pointer, in the bar's right part.
    fn hovered_readout(&mut self, painter: &egui::Painter, env: &Env, game: &Game, l: &SideLayout, font: &TaFont) {
        let tb = env.tb;
        let at = l.get("UNITNAME2").map_or(pos2(555.0, 452.0), |r| r.min);
        if let Some(u) = game.hovered.and_then(|h| game.sim.unit(h)).filter(|u| game.seen(u) == ta_sim::Seen::Visible) {
            let t = game.sim.unit_type(u);
            text(painter, font, tb, at.x, at.y, Align::Center, td(&t.def.display_name), pal().classic_text);
            if let Some(b) = l.get("DAMAGEBAR2").map(inclusive) {
                health(painter, env, b, u, t, &game.sim);
            }
            // What a finished unit of ours (or an ally's) makes and uses, under the bar: the
            // metal's figures in the metal's colour, then the energy's.
            if game.may_inspect(u.owner) && u.is_complete() {
                let [mm, mu, em, eu] = flows(&game.sim, u);
                let y = l.get("DAMAGEBAR2").map_or(463.0, |r| inclusive(r).max.y) + 4.0;
                let parts: Vec<(String, Color32)> = [(mm, mu, self.color(env, env.st.metal)), (em, eu, self.color(env, env.st.energy))]
                    .into_iter()
                    .filter_map(|(make, uses, color)| {
                        let words: Vec<String> = [(make, "+"), (uses, "-")].into_iter().filter(|(v, _)| *v >= 0.05).map(|(v, sign)| format!("{sign}{}", rate(v))).collect();
                        (!words.is_empty()).then(|| (words.join(" "), color))
                    })
                    .collect();
                let gap = 8.0;
                let total: f32 = parts.iter().map(|(s, _)| font.width(s)).sum::<f32>() + gap * parts.len().saturating_sub(1) as f32;
                let mut x = at.x - total / 2.0;
                for (words, color) in parts {
                    text(painter, font, tb, x, y, Align::Left, &words, color);
                    x += font.width(&words) + gap;
                }
            }
            return;
        }
        if env.ctx.is_pointer_over_egui() || !matches!(game.command_mode, None | Some(CommandMode::Reclaim | CommandMode::Resurrect)) {
            return;
        }
        let Some(f) = game.hovered_feature() else { return };
        let feature = &game.sim.features[f];
        let def = &game.sim.data.features[feature.def];
        let left = (1.0 - feature.reclaimed.to_f32()).clamp(0.0, 1.0);
        let name = if def.description.is_empty() { def.name.clone() } else { td(&def.description).to_string() };
        text(painter, font, tb, at.x, at.y, Align::Center, &name, pal().classic_text);
        let mut worth = Vec::new();
        // (A wreck's metal alone, whatever its file gives: `Sim::reclaim_value`.)
        let (metal, energy) = game.sim.reclaim_value(feature.def);
        if metal > ta_sim::Fx::ZERO {
            worth.push(tf("Metal {n}", &[("n", &format!("{:.0}", metal.to_f64() * left as f64))]));
        }
        if energy > ta_sim::Fx::ZERO {
            worth.push(tf("Energy {n}", &[("n", &format!("{:.0}", energy.to_f64() * left as f64))]));
        }
        if !worth.is_empty() {
            let y = l.get("DAMAGEBAR2").map_or(463.0, |r| r.min.y) + 1.0;
            text(painter, font, tb, at.x, y, Align::Center, &worth.join("  "), pal().classic_dim);
        }
    }
}

/// A health bar in the unit bar, with the build progress under it while unfinished, or its shield's
/// hit points (TA Reborn's shields: `hud/shield.rs`) under a finished one that has one.
fn health(painter: &egui::Painter, env: &Env, b: Rect, u: &ta_sim::Unit, t: &ta_sim::UnitType, sim: &ta_sim::Sim) {
    let tb = env.tb;
    let frac = (u.health / u.max_health(t)).to_f32().clamp(0.0, 1.0);
    painter.rect_filled(tb.snap(b.expand(0.5)), 0.0, Color32::from_black_alpha(170));
    bar(painter, tb, b, frac, &env.data.palette, health_color(frac));
    if !u.is_complete() {
        let r = Rect::from_min_size(pos2(b.min.x, b.max.y + 1.0), vec2(b.width(), 2.0));
        painter.rect_filled(tb.snap(r.expand(0.5)), 0.0, Color32::from_black_alpha(170));
        bar(painter, tb, r, u.build_progress.to_f32(), &env.data.palette, 225);
    } else if let Some((make, state)) = sim.shield(u) {
        // (Down, an empty bar; whole where it has not been powered yet.)
        let shield = state.map_or(1.0, |s| if s.up { (s.health / make.health).to_f32().clamp(0.0, 1.0) } else { 0.0 });
        let r = Rect::from_min_size(pos2(b.min.x, b.max.y + 1.0), vec2(b.width(), 2.0));
        painter.rect_filled(tb.snap(r.expand(0.5)), 0.0, Color32::from_black_alpha(170));
        bar(painter, tb, r, shield, &env.data.palette, shield_color(&env.data.palette));
    }
}

/// The entry of TA's palette nearest a shield's blue (its bar in the unit bar), and the one after
/// it as near (the bar shades down a ramp of two).
fn shield_color(palette: &ta_formats::image::Palette) -> u8 {
    let far = |i: u8| {
        let [r, g, b] = palette.rgb(i);
        let d = |c: u8, to: i32| (c as i32 - to).pow(2);
        d(r, 70) + d(g, 150) + d(b, 255)
    };
    (0..=253u8).min_by_key(|&i| far(i) + far(i.saturating_add(1))).unwrap_or(232)
}

/// What the bottom bar says about a gadget.
fn action_tip(action: Action, game: &Game, menu: Option<MenuAt>) -> Tip {
    let (name, what) = match action {
        Action::OrdersTab => (n("ORDERS").into(), n("The selected units' orders and states").into()),
        Action::BuildTab => (n("BUILD").into(), n("What the selected unit can build").into()),
        Action::Prev | Action::Next => {
            let what = menu.map_or_else(|| t("More of the build menu").to_string(), |m| tf("More of the build menu (page {page} of {pages})", &[("page", &(m.page + 1)), ("pages", &m.pages)]));
            ((if action == Action::Prev { n("PREVIOUS PAGE") } else { n("NEXT PAGE") }).to_string(), what)
        }
        Action::Stop => (n("STOP").into(), game.keys.with_key(t("Drop every order"), "stop")),
        Action::Mode(m) => {
            let (what, action) = match m {
                CommandMode::Move if game.order_button == ta_config::OrderButton::Left => (n("Click where to go (a click on the ground does it too)"), "move"),
                CommandMode::Move => (n("Click where to go (right-click the ground does it too)"), "move"),
                CommandMode::Attack => (n("Click a unit or the ground to attack; drag for an area"), "attack"),
                CommandMode::Patrol => (n("Click where to patrol to and back from"), "patrol"),
                CommandMode::Guard => (n("Click a unit to guard"), "guard"),
                CommandMode::DGun => (n("Click the target"), "dgun"),
                CommandMode::Reclaim => (n("Click a wreck, rock or tree (or your own unit) to reclaim; drag for an area"), "reclaim"),
                CommandMode::Repair => (n("Click a unit to repair or help build"), "repair"),
                CommandMode::Capture => (n("Click an enemy unit to take over; drag for an area"), "capture"),
                CommandMode::Load => (n("Click a unit to pick up"), "load"),
                CommandMode::Unload => (n("Click where to set the cargo down"), "unload"),
                CommandMode::Fight => (n("Click where to fight your way to"), "fight"),
                CommandMode::Resurrect => (n("Click a wreck to raise; drag for an area"), "resurrect"),
                CommandMode::AreaMex => (n("Drag a circle: extractors on every metal spot in it"), "area_mex"),
                CommandMode::RemoteView => (n("Click the place to view from afar"), "remote_view"),
                CommandMode::Teleport => (n("Click the place to teleport to"), "teleport"),
            };
            (ta_ui::i18n::upper(t(m.label_for(game))), game.keys.with_key(t(what), action))
        }
        Action::Fire | Action::Movement if let Some(made) = crate::orders::made(&game.sim, &game.selection).filter(|made| made.armed) => {
            let (name, set) = if action == Action::Fire { (n("FIRE ORDERS"), crate::orders::FIRE[usize::from(made.fire())]) } else { (n("MOVE ORDERS"), crate::orders::MOVEMENT[usize::from(made.movement())]) };
            (name.into(), ta_ui::i18n::tf("For the units made here: {setting} (right-click steps back)", &[("setting", &t(set.1))]))
        }
        Action::Fire if crate::orders::fire_orders(&game.sim, &game.selection).is_some_and(|fire| fire.loading) => {
            (n("LOADING ORDERS").into(), n("Load units, unload them, carry them (right-click steps back)").into())
        }
        Action::Fire => (n("FIRE ORDERS").into(), n("Hold fire, return fire, fire at will (right-click steps back)").into()),
        Action::Movement => (n("MOVE ORDERS").into(), n("Hold position, maneuver, roam (right-click steps back)").into()),
        Action::OnOff => (n("ON / OFF").into(), n("Switch the selected units on or off").into()),
        Action::Cloak => (n("CLOAK").into(), game.keys.with_key(t("Cloak or decloak; cloaking costs energy"), "cloak")),
    };
    Tip::Text(name, what)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(name: &str, prefix: &str, commander: &str, art: &str) -> ta_data::SideDef {
        ta_data::SideDef { name: name.into(), name_prefix: prefix.into(), commander: commander.into(), interface_gaf: art.into(), ..Default::default() }
    }

    /// A side's own pages where it has them; a side without (the Supreme Commander factions')
    /// those of the side drawn in the same panels, else of the first side with pages.
    #[test]
    fn a_side_without_pages_borrows_those_of_its_panels() {
        let sides = [
            side("ARM", "ARM", "ARMCOM", "ARMINT"),
            side("CORE", "COR", "CORCOM", "CORINT"),
            side("UEF", "UE", "UEL0001", "ARMINT"),
            side("CYBRAN", "UR", "URL0001", "CORINT"),
            side("MOD", "MD", "MDCOM", "MDINT"),
            side("ODD", "OD", "ODCOM", "ODINT"),
        ];
        let guis = ["armcom1", "corcom1", "armgen", "corgen", "mdcom1", "mdgen"];
        let pages_of = |i: usize| side_pages(&sides, Some(&sides[i]), &mut |page| guis.contains(&page));
        assert_eq!(pages_of(0), ("armcom1".to_string(), "arm".to_string()));
        assert_eq!(pages_of(1), ("corcom1".to_string(), "cor".to_string()));
        assert_eq!(pages_of(2), ("armcom1".to_string(), "arm".to_string()), "the UEF in Arm's panels");
        assert_eq!(pages_of(3), ("corcom1".to_string(), "cor".to_string()), "the Cybran in Core's");
        assert_eq!(pages_of(4), ("mdcom1".to_string(), "md".to_string()), "a mod's side with pages of its own");
        assert_eq!(pages_of(5), ("armcom1".to_string(), "arm".to_string()), "in panels nobody else's: the first side's");
    }

    /// A builder's menu has what its enhancements add to it, and not what is for other sides to build: with
    /// nothing else, it has none (no BUILD tab).
    #[test]
    fn a_builders_menu_is_of_what_its_owner_may_build() {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-classic-menu-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let unit = |name: &str, keys: &str| (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=100;\nFootprintX=1;\nFootprintZ=1;\n{keys}\n}}\n"));
        let files = [
            unit("YARD", "Builder=1; WorkerTime=10; CanMove=1; MaxVelocity=1; BuildDistance=100; [ENHANCEMENTS]{ [Tools]{ Slot=Back; BuildTime=10; BuildOptions=SHED; } }"),
            unit("HALL", "OnlySide=NOVA;"),
            unit("SHED", ""),
            ("gamedata/sidedata.tdf".to_string(), "[SIDE0]{name=ARM;nameprefix=ARM;commander=ARMCOM;}[SIDE1]{name=NOVA;nameprefix=NV;commander=NVCOM;}[CANBUILD]{[YARD]{canbuild1=HALL;}}".to_string()),
        ];
        for (path, text) in files {
            std::fs::create_dir_all(dir.join(&path).parent().unwrap()).unwrap();
            std::fs::write(dir.join(path), text).unwrap();
        }
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let mut data = ta_data::GameData::load(&vfs);
        std::fs::remove_dir_all(&dir).ok();
        let yard = data.unit_id("YARD").unwrap();
        data.units[yard].build_options = vec!["HALL".into()];
        let data = std::sync::Arc::new(data);
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 32, height: 32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; 1024], features: vec![ta_formats::tnt::FEATURE_NONE; 1024], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = |side: &str, color: u8| ta_sim::PlayerSetup { side: side.into(), color, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::ZERO, energy: ta_sim::Fx::ZERO, ai: false };
        let mut sim = ta_sim::Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &[player("ARM", 0), player("NOVA", 1)], 7);
        let mut put = |owner: u8, x: i64| sim.spawn_unit(yard, owner, ta_sim::FxVec3::from_ints(x, 60, 200), 0, true).unwrap();
        let (ours, theirs) = (put(0, 100), put(1, 300));
        assert_eq!((builds(&sim, &[ours]), builds(&sim, &[theirs])), (None, Some(yard)), "the hall is for the other side alone");
        sim.install_enhancement(ours, 0);
        assert_eq!(builds(&sim, &[ours]), Some(yard), "the shed its tools add to its menu");
        assert_eq!(builds(&sim, &[]), None);
    }

    /// A side's emblem: the GAF and entry its side data names (a mod's side add-on: the Supreme
    /// Commander factions'), else TA's by its name (Arm's, Core's); TA's plain square for a side
    /// naming an entry its GAF lacks, a GAF that is not there, or for no side at all.
    #[test]
    fn a_sides_emblem_is_its_own_else_tas() {
        use ta_formats::gaf::{Gaf, GafEntry, GafFrame};
        use ta_formats::image::{IndexedImage, Palette};
        let root = std::env::temp_dir().join(format!("ta_hud_emblems_{}", std::process::id()));
        // (Each entry's frames of a size of their own, to tell them by.)
        let entry = |name: &str, px: u32| GafEntry {
            name: name.into(),
            frames: (0..10).map(|_| GafFrame { image: IndexedImage { width: px, height: px, pixels: vec![1; (px * px) as usize], opaque: vec![true; (px * px) as usize] }, origin_x: 0, origin_y: 0, transparency_index: 9, duration: 0 }).collect(),
        };
        let gafs = [("logos", vec![entry("Arm32Lt", 3), entry("Core32Lt", 4), entry("32xlogos", 5)]), ("supcomlogos", vec![entry("UEF32Lt", 6)])];
        std::fs::create_dir_all(root.join("anims")).unwrap();
        for (name, entries) in gafs {
            std::fs::write(root.join(format!("anims/{name}.gaf")), Gaf { entries }.write().unwrap()).unwrap();
        }
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&root, "test").unwrap();
        let own = |name: &str, gaf: &str, logo: &str| ta_data::SideDef { logo_gaf: gaf.into(), logo: logo.into(), ..side(name, "", "", "") };
        let sides = [side("ARM", "ARM", "ARMCOM", "ARMINT"), side("CORE", "COR", "CORCOM", "CORINT"), own("UEF", "supcomlogos", "UEF32Lt"), own("CYBRAN", "supcomlogos", "CYBRAN32Lt"), own("GOK", "goklogos", "")];
        let mut art = Art::default();
        let mut size = |name: &str| emblem_frames(&mut art, &vfs, &Palette::default(), &sides, name).map(|f| (f.len(), f[0].size.x));
        assert_eq!(size("ARM"), Some((10, 3.0)), "TA's");
        assert_eq!(size("core"), Some((10, 4.0)), "TA's, whatever its case");
        assert_eq!(size("UEF"), Some((10, 6.0)), "its own, from its mod's GAF");
        assert_eq!(size("CYBRAN"), Some((10, 5.0)), "an entry its GAF lacks: TA's square");
        assert_eq!(size("GOK"), Some((10, 5.0)), "a GAF not there: TA's square");
        assert_eq!(size("NOBODY"), Some((10, 5.0)), "no side of the name: TA's square");
        std::fs::remove_dir_all(&root).ok();
    }

    /// The button by which a transport loads and unloads has the pictures of its unit's own page, by the
    /// side's name for it, where there are enough of them; the last, greyed, may be missing.
    #[test]
    fn a_transports_own_pictures_say_load_and_unload() {
        use ta_formats::gaf::{Gaf, GafEntry, GafFrame};
        use ta_formats::image::{IndexedImage, Palette};
        let root = std::env::temp_dir().join(format!("ta_hud_loading_{}", std::process::id()));
        std::fs::create_dir_all(root.join("anims")).unwrap();
        for (page, name, frames) in [("ferry1", "ARMFIREORD", 6), ("lifter1", "CORFIREORD", 5), ("barge1", "ARMFIREORD", 4), ("tug1", "ARMMOVEORD", 6)] {
            let frame = || GafFrame { image: IndexedImage { width: 2, height: 2, pixels: vec![1; 4], opaque: vec![true; 4] }, origin_x: 0, origin_y: 0, transparency_index: 9, duration: 0 };
            let entry = GafEntry { name: name.into(), frames: (0..frames).map(|_| frame()).collect() };
            std::fs::write(root.join(format!("anims/{page}.gaf")), Gaf { entries: vec![entry] }.write().unwrap()).unwrap();
        }
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&root, "test").unwrap();
        let mut art = Art::default();
        let prefixes = ["ARM".to_string(), "COR".to_string()];
        let mut pictures = |page: &str| loading_frames(&mut art, &vfs, &Palette::default(), &prefixes, page).map(|frames| frames.len());
        assert_eq!(["ferry1", "lifter1", "barge1", "tug1", "raft1"].map(&mut pictures), [Some(6), Some(5), None, None, None]);
        std::fs::remove_dir_all(&root).ok();

        assert_eq!([0, 1, 2].map(|v| state_frame(3, Some((v, true)), false)), [0, 1, 2]);
        assert_eq!([Some((0, false)), None].map(|value| state_frame(3, value, false)), [3; 2], "they differ, or nobody has any");
        assert_eq!(state_frame(3, Some((1, true)), true), 4, "pressed");
        assert_eq!(state_frame(2, Some((7, true)), false), 1, "no state of it");
    }
}
