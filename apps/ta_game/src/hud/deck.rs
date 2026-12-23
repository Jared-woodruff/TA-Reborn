//! The modern HUD's command deck, along the foot of the screen, where TA's side panel took a
//! column of it: plates of steel in two wings, each as large as what it holds, the battlefield
//! open between them and above. (The minimap is not on the deck: it stands at the top right, under
//! the top bar, in a plate of its own, and the economy's readout is in the top bar.)
//!
//! * The left wing: the player's forces by group, a click away each, the group the selection is
//!   (or is in) lit, in a plate as tall as its rows; beside it the selection's card (`card.rs`),
//!   with nothing selected none.
//! * The right wing, when something of ours is selected: the command plate. At its right end, where
//!   they always stand, the orders and the standing orders (`order_block.rs`); before them, for a
//!   builder, its build menu: as many pictures across as fit in two rows (on pages past that), their
//!   costs along their feet, grouped by purpose on tabs that ride on the plate's top edge.
//!
//! What a plate holds stands in recessed trays, [`FRAME`] points of steel round them. The other
//! overlays keep above the deck and its tabs ([`clearance`]).

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2 as EVec2};
use glam::Vec3;
use ta_ai::Duty;
use ta_render::Camera;
use ta_sim::{Fx, Locomotion, Order, Seen, Target, Unit, UnitId, UnitType};
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::metal::{self, Slab};
use ta_vfs::Vfs;

use super::domain::{self, Domain};
use super::enhance::EnhanceClick;
use super::order_block::{Orders, short};
use super::{Hud, card, count, duration, pic_button, pic_button_on, pic_frame, unit_facts};
use crate::game::{Game, SelectionFilter};
use crate::hud_classic_art::SharedPlace;
use crate::hud_skin;
use crate::theme::*;

/// Seconds of economy the charts show.
const HISTORY: usize = 180;
/// The deck's plates: their height (points) at the most and the least, their share of the screen's
/// between those, and the room between them and round them.
const DECK_MOST: f32 = 181.0;
const DECK_LEAST: f32 = 141.0;
const DECK_SHARE: f32 = 0.21;
pub(super) const GAP: f32 = 8.0;
/// The steel round what a plate holds, the room a tray keeps round its buttons and pictures, and
/// the gap between those.
pub(super) const FRAME: f32 = 6.0;
pub(super) const TRAY: f32 = 2.0;
pub(super) const CELL: f32 = 3.0;
/// The order buttons' width: a share of the screen's, between these; and where a mixed selection can
/// give more orders than stand in six columns.
const ORDER_SHARE: f32 = 0.0315;
pub(crate) const ORDER_LEAST: f32 = 36.0;
const ORDER_MOST: f32 = 44.0;
const ORDER_CROWDED: f32 = 30.0;
/// The forces' plate's width: as it wants to be, on a narrow screen (but for a language whose names are
/// too long for that), and where even that leaves the selection's card too little, its groups' names
/// on the pointer alone; and a group's row at the most and the least.
const FORCES: [f32; 3] = [184.0, 152.0, 82.0];
const FORCES_NARROW: f32 = 1200.0;
pub(super) const FORCE_ROW: (f32, f32) = (30.0, 20.0);
/// Rows narrower than this have a group's picture and figures alone.
const BARE_ROW: f32 = 100.0;
/// Ticks the groups of the forces' plate are kept (their counts, health and idle marks).
pub(super) const FORCES_EVERY: u64 = 6;
/// The build menu's pictures: three across at the least and the most across, the smallest before
/// they go on pages.
const COLUMNS: usize = 3;
const COLUMNS_MOST: usize = 9;
const TILE_MIN: f32 = 46.0;
/// The tabs over the build menu; the pager beside its pictures; and the points of a trackpad's
/// scrolling that make a notch of the wheel (a page).
pub(super) const TABS: f32 = 22.0;
/// How much lower those not shown stand, the gap between tabs, the narrowest; and how they are
/// lettered, one way for them all: the first of these with which they fit side by side (the size of
/// their letters, the space between those, the room either side of a word).
const TAB_LOW: f32 = 3.0;
const TAB_GAP: f32 = 2.0;
const TAB_LEAST: f32 = 44.0;
const TAB_LETTERING: [(f32, f32, f32); 8] = [(11.0, 0.6, 12.0), (10.5, 0.5, 11.0), (10.5, 0.3, 9.0), (10.0, 0.2, 8.0), (9.5, 0.0, 7.0), (9.0, 0.0, 6.0), (8.5, 0.0, 5.0), (8.0, 0.0, 3.0)];
const PAGER: f32 = 17.0;
const WHEEL_STEP: f32 = 40.0;
/// Orders that fight, in the activity line.
const FIGHTING: Color32 = Color32::from_rgb(236, 128, 96);
/// Below this share of its health the Commander's in the forces' plate is in its health's colour.
const COMMANDER_WORN: f32 = 0.75;

/// The economy's last minutes: metal in and out, energy in and out (per second), one sample
/// a second of game time, each the mean of the frames drawn in that second; and the economy as
/// it stands this frame (what the top bar reads).
#[derive(Default)]
pub(super) struct EconomyTrend {
    samples: VecDeque<[f32; 4]>,
    sum: [f32; 4],
    frames: u32,
    now: [f32; 4],
    /// How far into its second the game is.
    fraction: f32,
    /// The game second being summed, and whose economy.
    second: u64,
    player: u8,
}

/// What the deck says of the selection as a whole.
#[derive(Clone, Default)]
pub(super) struct SelectionSummary {
    /// The types selected, most first.
    pub kinds: Vec<(usize, usize)>,
    /// How whole each of those kinds is, all its units together (0 to 1).
    pub whole: Vec<f32>,
    pub many: usize,
    pub health: f32,
    pub max_health: f32,
    /// How many of it each switch that narrows it down would keep (by [`SelectionFilter`]).
    pub narrowed: [usize; 4],
    /// What the constructors in it do by themselves.
    pub duty: crate::game::duty::SelectionDuty,
    /// What it makes and uses of metal and energy a second now, all of it together (its
    /// finished units: the figures TA's unit bar gives, `Sim::unit_flows`).
    pub flows: ta_sim::flows::UnitFlows,
}

/// Whether narrowing the selection by `keep` would keep `u` (as `Game::filter_selection` has it).
fn would_keep(game: &Game, keep: SelectionFilter, u: &Unit) -> bool {
    let ty = game.sim.unit_type(u);
    match keep {
        SelectionFilter::Combat => ty.weapons.iter().any(|w| w.is_some()) && !ty.is_builder,
        SelectionFilter::Builders => ty.is_builder && !ty.is_factory,
        SelectionFilter::Damaged => u.health < u.max_health(ty),
        // (One on duty has its own work, and waits for it when there is none.)
        SelectionFilter::Idle => u.orders.is_empty() && u.build.is_none() && !game.on_duty(u.id),
    }
}

/// What `units` make and use a second now, together: the finished ones the player may look
/// into (ours, an ally's).
fn flows_of<'a>(game: &Game, units: impl IntoIterator<Item = &'a Unit>) -> ta_sim::flows::UnitFlows {
    let mut total = ta_sim::flows::UnitFlows::default();
    for u in units.into_iter().filter(|u| game.may_inspect(u.owner) && u.is_complete()) {
        total += game.sim.unit_flows(u);
    }
    total
}

impl SelectionSummary {
    pub(super) fn of(game: &Game) -> Self {
        let units: Vec<&Unit> = game.selection.iter().filter_map(|&id| game.sim.unit(id)).collect();
        // (A kind, how many of it, their health together and what it could be.)
        let mut kinds: Vec<(usize, usize, f32, f32)> = Vec::new();
        for o in &units {
            let (health, most) = (o.health.to_f32(), o.max_health(game.sim.unit_type(o)).to_f32());
            match kinds.iter_mut().find(|k| k.0 == o.type_id) {
                Some(k) => (k.1, k.2, k.3) = (k.1 + 1, k.2 + health, k.3 + most),
                None => kinds.push((o.type_id, 1, health, most)),
            }
        }
        kinds.sort_by_key(|&(k, many, ..)| (std::cmp::Reverse(many), k));
        let (health, max_health) = kinds.iter().fold((0.0, 0.0), |(h, m), k| (h + k.2, m + k.3));
        let whole = kinds.iter().map(|&(_, _, health, most)| if most > 0.0 { (health / most).clamp(0.0, 1.0) } else { 1.0 }).collect();
        let kinds = kinds.into_iter().map(|(k, many, ..)| (k, many)).collect();
        let narrowed = [SelectionFilter::Combat, SelectionFilter::Builders, SelectionFilter::Damaged, SelectionFilter::Idle].map(|keep| units.iter().filter(|u| would_keep(game, keep, u)).count());
        let flows = flows_of(game, units.iter().copied());
        SelectionSummary { kinds, whole, many: units.len(), health, max_health, narrowed, duty: game.selection_duty(), flows }
    }
}

impl EconomyTrend {
    pub(super) fn sample(&mut self, game: &Game) {
        let player = game.hud_player();
        let second = game.sim.tick / 30;
        // A new game, a replay started over, another player watched: start again.
        if second < self.second || player != self.player {
            *self = EconomyTrend { player, second, ..Default::default() };
        }
        if second > self.second && self.frames > 0 {
            let frames = self.frames as f32;
            self.samples.push_back(self.sum.map(|v| v / frames));
            while self.samples.len() > HISTORY {
                self.samples.pop_front();
            }
            (self.sum, self.frames) = ([0.0; 4], 0);
        }
        self.second = second;
        self.fraction = (game.sim.tick % 30) as f32 / 30.0;
        let Some(p) = game.sim.players.get(player as usize) else { return };
        let e = &p.economy;
        self.now = [e.metal_income, e.metal_wanted, e.energy_income, e.energy_wanted].map(|v| v.to_f32());
        for (sum, v) in self.sum.iter_mut().zip(self.now) {
            *sum += v;
        }
        self.frames += 1;
    }

    /// Whether it holds no readings yet (a HUD new to a battle under way: the companion screen's,
    /// opened mid-battle).
    pub(super) fn is_empty(&self) -> bool {
        self.samples.is_empty() && self.frames == 0
    }

    /// Whether it would start from the battle's records (see [`EconomyTrend::seed`]) at `tick`,
    /// `player`'s economy shown: holding none of this battle's readings for them (new, another
    /// player watched, the battle gone back), and the battle a minute in.
    pub(super) fn wants_seed(&self, player: u8, tick: u64) -> bool {
        tick >= 60 * 30 && (self.is_empty() || player != self.player || tick / 30 < self.second)
    }

    /// The minutes before it was kept, from the battle's records (`history`, `player`'s, one every
    /// thirty seconds) up to `tick`: the incomes a second at a time between them. What was spent
    /// was not recorded: those seconds' spending is left out of the charts (NaN).
    pub(super) fn seed(&mut self, history: &[ta_sim::StatSample], player: u8, tick: u64) {
        let second = tick / 30;
        *self = EconomyTrend { player, second, ..Default::default() };
        let Some(first) = history.first() else { return };
        let income = |t: f64| -> [f32; 2] {
            let after = history.iter().position(|s| s.tick as f64 >= t);
            let at = |s: &ta_sim::StatSample| [s.metal_income.to_f32(), s.energy_income.to_f32()];
            match after {
                None => history.last().map_or([0.0; 2], at),
                Some(0) => at(first),
                Some(k) => {
                    let (a, b) = (&history[k - 1], &history[k]);
                    let w = ((t - a.tick as f64) / (b.tick as f64 - a.tick as f64).max(1.0)) as f32;
                    let (a, b) = (at(a), at(b));
                    [a[0] + (b[0] - a[0]) * w, a[1] + (b[1] - a[1]) * w]
                }
            }
        };
        for s in second.saturating_sub(HISTORY as u64)..second {
            let [metal, energy] = income((s * 30 + 30) as f64);
            self.samples.push_back([metal, f32::NAN, energy, f32::NAN]);
        }
    }

    /// The readings to chart, each at its time (seconds from the chart's left edge), and the
    /// time the chart spans: the seconds gone, each at its end, and the one under way so far,
    /// where it has got to (from the first frame of a battle, a level line at the first).
    pub(super) fn readings(&self) -> (Vec<(f32, [f32; 4])>, f32) {
        let under_way = if self.frames > 0 { self.sum.map(|v| v / self.frames as f32) } else { self.now };
        let span = (self.samples.len() as f32 + self.fraction).max(1.0);
        let mut readings = vec![(0.0, self.samples.front().copied().unwrap_or(under_way))];
        readings.extend(self.samples.iter().enumerate().map(|(i, s)| ((i + 1) as f32, *s)));
        readings.push((span, under_way));
        (readings, span)
    }
}

/// Where a unit belongs in the forces overview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Commander,
    Army,
    Builders,
    Factories,
    Aircraft,
    Navy,
    Defences,
}

impl Group {
    const ALL: [Group; 7] = [Group::Commander, Group::Army, Group::Builders, Group::Factories, Group::Aircraft, Group::Navy, Group::Defences];

    /// (A building that builds only its own upgrade, such as TA: Escalation's Guardian, is no
    /// factory: it makes no unit that moves, `UnitTypes::makes_units`.)
    fn of(types: &ta_sim::UnitTypes, ty: &UnitType) -> Option<Group> {
        let armed = ty.weapons.iter().any(|w| w.is_some());
        Some(if ty.def.is_commander {
            Group::Commander
        } else if types.makes_units(ty) {
            Group::Factories
        } else if ty.locomotion == Locomotion::Static {
            if armed { Group::Defences } else { return None }
        } else if ty.is_builder {
            Group::Builders
        } else if ty.locomotion == Locomotion::Air {
            Group::Aircraft
        } else if ty.locomotion == Locomotion::Naval {
            Group::Navy
        } else {
            Group::Army
        })
    }

    fn label(self) -> &'static str {
        match self {
            Group::Commander => n("COMMANDER"),
            Group::Army => n("ARMY"),
            // (As the selection's filter and the top bar call them; shorter in a narrow row.)
            Group::Builders => n("BUILDERS"),
            Group::Factories => n("FACTORIES"),
            Group::Aircraft => n("AIRCRAFT"),
            Group::Navy => n("NAVY"),
            Group::Defences => n("DEFENCES"),
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Group::Commander => n("Click to select the Commander and look at it (or press {key})"),
            Group::Army => n("Click to select the army: every unit on land or hovering that isn't a constructor"),
            Group::Builders => n("Click to select every constructor; click the idle count for the next idle one"),
            Group::Factories => n("Click to select every factory; click the idle count for the next idle one"),
            Group::Aircraft => n("Click to select every aircraft"),
            Group::Navy => n("Click to select every ship and submarine"),
            Group::Defences => n("Click to select every tower and battery"),
        }
    }
}

/// One group of the player's units in the overview.
pub(super) struct Force {
    group: Group,
    ids: Vec<UnitId>,
    /// Its unit types and how many of each (the commonest pictures the group).
    types: Vec<(usize, usize)>,
    /// Constructors or factories with nothing to do.
    idle: usize,
    health: f32,
    max_health: f32,
    /// How many of its units the selection holds (all of them: it is the selection).
    selected: usize,
}

impl Force {
    fn picture(&self) -> Option<usize> {
        self.types.iter().max_by_key(|&&(ty, k)| (k, std::cmp::Reverse(ty))).map(|&(ty, _)| ty)
    }
}

/// What a click on a group asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ForceClick {
    Select,
    NextIdle,
    Look,
}

/// What a building is for: the headings of a constructor's build menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Economy,
    Factories,
    Defence,
    Sensors,
    Other,
}

impl Purpose {
    pub(crate) const ALL: [Purpose; 5] = [Purpose::Economy, Purpose::Factories, Purpose::Defence, Purpose::Sensors, Purpose::Other];

    /// The tab a building goes on. (One that builds only its own upgrade, such as TA:
    /// Escalation's Guardian, is no factory: it makes no unit that moves, `UnitTypes::makes_units`.)
    pub(crate) fn of(types: &ta_sim::UnitTypes, ty: &UnitType) -> Purpose {
        let d = &ty.def;
        let makes = ty.extracts_metal > Fx::ZERO || ty.makes_metal > Fx::ZERO || ty.metal_make > Fx::ZERO || ty.energy_make > ty.energy_use;
        if types.makes_units(ty) {
            Purpose::Factories
        } else if ty.locomotion != Locomotion::Static {
            Purpose::Other
        } else if ty.weapons.iter().any(|w| w.is_some()) || d.tedclass.eq_ignore_ascii_case("FORT") {
            Purpose::Defence
        } else if makes || ty.wind_generator > Fx::ZERO || ty.tidal_generator > Fx::ZERO || ty.metal_storage > Fx::ZERO || ty.energy_storage > Fx::ZERO {
            Purpose::Economy
        } else if d.radar_distance > 0.0 || d.sonar_distance > 0.0 || d.radar_jam > 0.0 || d.sonar_jam > 0.0 {
            Purpose::Sensors
        } else {
            Purpose::Other
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Purpose::Economy => n("Economy: metal, energy and storage"),
            Purpose::Factories => n("Factories: where units are made"),
            Purpose::Defence => n("Defence: towers, batteries and walls"),
            Purpose::Sensors => n("Sensors: radar, sonar and jammers"),
            Purpose::Other => n("Other buildings"),
        }
    }

    /// The tab's name.
    pub(crate) fn short(self) -> &'static str {
        match self {
            Purpose::Economy => n("ECONOMY"),
            Purpose::Factories => n("FACTORY"),
            Purpose::Defence => n("DEFENCE"),
            Purpose::Sensors => n("SENSORS"),
            Purpose::Other => n("OTHER"),
        }
    }
}

/// Where each builder's build menu was left: the tab it was last turned to, and whether that was its
/// enhancements'. One never turned opens at its first tab, a constructor's economy.
#[derive(Default)]
pub(super) struct MenuTabs(HashMap<UnitId, (Option<Purpose>, bool)>);

impl MenuTabs {
    /// The tab `builder`'s menu, of `tabs`, opens at, and whether it shows its enhancements.
    fn of(&self, builder: UnitId, tabs: &[Purpose]) -> (Option<Purpose>, bool) {
        let (shown, enhancing) = self.0.get(&builder).copied().unwrap_or_default();
        (shown.filter(|p| tabs.contains(p)).or_else(|| tabs.first().copied()), enhancing)
    }

    /// The menu of `builders`, selected together, was turned.
    fn turned(&mut self, builders: &[UnitId], shown: Option<Purpose>, enhancing: bool) {
        self.0.extend(builders.iter().map(|&id| (id, (shown, enhancing))));
    }

    /// Another battle: other units.
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

/// What a click in the build menu asks for: something on its list (with the right button, with
/// Shift), the upgrade offered first there (with Shift, after the one under way), an enhancement.
enum Picked {
    Listed { id: usize, secondary: bool, shift: bool },
    Upgrade { queue: bool },
    Enhance(EnhanceClick),
}

/// The selection's build menu as it stands this frame.
struct BuildMenu {
    /// The builders' type, and the first of them.
    builder: usize,
    unit: UnitId,
    factory: bool,
    /// A factory whose finished units go back on the end of its queue.
    repeat: bool,
    /// What it builds, by purpose on tabs (a factory's all together, without one).
    groups: Vec<(Option<Purpose>, Vec<usize>)>,
    /// The places of its own pages that several units share: one picture each (see
    /// `hud_classic_art::shared_places`).
    shared: Arc<Vec<SharedPlace>>,
    /// The type a factory becomes by upgrading in place, first among its pictures.
    upgrade: Option<usize>,
    /// How many enhancements its type has (they have a tab of their own), and whether they show.
    enhancements: usize,
    enhancing: bool,
    /// The purpose shown.
    shown: Option<Purpose>,
    /// What is being placed.
    placing: Option<usize>,
    /// How many pictures its fullest tab holds: the menu is laid out for those, so that nothing
    /// moves from tab to tab.
    fullest: usize,
}

impl BuildMenu {
    /// What the tab shown lists.
    fn list(&self) -> Vec<usize> {
        if self.enhancing { Vec::new() } else { self.groups.iter().filter(|(p, _)| p.is_none() || *p == self.shown).flat_map(|(_, list)| list.iter().copied()).collect() }
    }

    /// The place `o` shares with others the player may build, if it does.
    fn place_of(&self, game: &Game, o: usize) -> Option<&SharedPlace> {
        shared_place(&self.shared, game, o)
    }
}

/// The place of a builder's own pages that `o` shares with other units the player may build.
fn shared_place<'a>(shared: &'a [SharedPlace], game: &Game, o: usize) -> Option<&'a SharedPlace> {
    shared.iter().find(|place| place.iter().any(|&(u, _)| u == o)).filter(|place| place.iter().filter(|&&(u, _)| game.sim.is_allowed(u)).count() > 1)
}

/// A tab over the command plate, to be painted with it: where it stands, its word, whether it is the
/// one shown, the pointer's light on it, and a switch's lamp.
struct Tab {
    rect: Rect,
    word: Arc<egui::Galley>,
    up: bool,
    hot: f32,
    lamp: Option<bool>,
}

impl Tab {
    fn paint(&self, skin: &hud_skin::Skin, painter: &egui::Painter) {
        painter.add(skin.tab(painter.ctx(), self.rect, self.up, self.hot));
        let on = self.up || self.lamp == Some(true);
        let color = if on { pal().accent_bright } else { pal().steel.lerp_to_gamma(pal().button_text, self.hot) };
        let mut middle = self.rect.center() + EVec2::new(0.0, 1.0);
        if let Some(on) = self.lamp {
            painter.add(metal::lamp(Pos2::new(self.rect.left() + 11.0, middle.y), 2.6, pal().good, if on { 1.0 } else { 0.0 }));
            middle.x += 6.0;
        } else if self.up {
            // (A strip of brass along the top of the one shown.)
            painter.rect_filled(Rect::from_min_max(self.rect.min + EVec2::new(7.0, 1.5), Pos2::new(self.rect.right() - 7.0, self.rect.top() + 3.0)), 0.0, pal().accent);
        }
        metal::slab_text(painter, middle, self.word.clone(), true, color, false);
    }
}

/// What a builder has in hand of its menu: how many of each it is still to make, and the one it is
/// at, once that has a frame: its type, the frame and how far along it is.
#[derive(Default)]
struct InHand {
    queued: HashMap<usize, usize>,
    making: Option<(usize, UnitId, f32)>,
}

impl InHand {
    fn of(game: &Game, u: &Unit) -> InHand {
        let queue: Vec<usize> = if game.sim.unit_type(u).is_factory { u.factory_queue.iter().copied().collect() } else { game.builder_queue(u.id).into_iter().map(|(_, kind)| kind).collect() };
        let mut queued = HashMap::new();
        for &q in &queue {
            *queued.entry(q).or_default() += 1;
        }
        let frame = u.build.and_then(|b| game.sim.unit(b.target)).filter(|b| !b.is_complete() && queue.first() == Some(&b.type_id));
        InHand { queued, making: frame.map(|b| (b.type_id, b.id, b.build_progress.to_f32().clamp(0.0, 1.0))) }
    }
}

/// What the builder whose menu shows was making when it was last drawn, and what it finished last:
/// that one's picture shines for a moment as its unit is done.
#[derive(Default)]
pub(super) struct Finished {
    of: Option<UnitId>,
    making: Option<(usize, UnitId)>,
    done: Option<(usize, f64)>,
}

/// How long a picture shines, and how long a plate takes to come up and from how far under its place.
const SHINE: f32 = 0.55;
const RISE: (f32, f32) = (0.13, 18.0);

impl Finished {
    /// Whether the unit `builder` was making is done since the last frame, `making` what it makes now.
    fn watch(&mut self, builder: UnitId, making: Option<(usize, UnitId)>, complete: impl Fn(UnitId) -> bool, now: f64) {
        if self.of != Some(builder) {
            *self = Finished { of: Some(builder), making, done: None };
        }
        if self.making != making {
            if let Some((kind, _)) = self.making.filter(|&(_, frame)| complete(frame)) {
                self.done = Some((kind, now));
            }
            self.making = making;
        }
    }

    /// How brightly the picture of `kind` shines at `now` (1 as its unit is done, 0 a moment after).
    fn shine(&self, kind: usize, now: f64) -> f32 {
        self.done.filter(|&(done, since)| done == kind && now >= since).map_or(0.0, |(_, since)| 1.0 - ta_ui::motion::progress(now, since, SHINE))
    }
}

impl Hud {
    /// The command deck (see the module's notes): the forces and the selection's card in the left
    /// wing, what the selection can build and be ordered to do in the right; and the minimap's
    /// plate at the top right (see [`Hud::minimap_plate`]).
    pub(super) fn deck(&mut self, root: &mut egui::Ui, vfs: &Vfs, game: &mut Game, camera: &mut Camera, minimap: &mut crate::minimap::Minimap) {
        let ctx = root.ctx().clone();
        let selection = self.selection_now(&ctx, game);
        let commanding = selection.many > 0 && !game.spectator;
        let mut menu = if commanding && selection.kinds.len() == 1 { self.build_menu(vfs, game) } else { None };
        let orders = commanding.then(|| Orders::of(game, menu.is_some()));
        // The forces (in the cast, the scoreboard has those).
        let forces_key = (game.hud_player(), game.sim.tick / FORCES_EVERY, game.shown_version);
        let forces = if game.cast { None } else { Some(self.forces_now(game, forces_key)) };
        let shown = Shown { kinds: selection.kinds.len(), orders: orders.as_ref().map(|o| o.columns), short: orders.as_ref().is_some_and(Orders::short), build: menu.as_ref().map(|m| m.fullest), long_names: self.long_names };
        let layout = deck_layout(ctx.content_rect(), forces.as_ref().map(Vec::len), shown);
        self.minimap_plate(&ctx, game, camera, minimap);
        // (The right wing first and the forces last: a click on a kind of unit or on a group changes
        // the selection, which the rest of this frame still shows as it was.)
        if let (Some(command), Some(orders)) = (layout.command, &orders) {
            let tabs = match (&mut menu, layout.tabs) {
                (Some(menu), Some(row)) => self.build_tabs(&ctx, game, menu, row),
                _ => Vec::new(),
            };
            let back = |hud: &Hud, painter: &egui::Painter| {
                tabs.iter().filter(|tab| !tab.up).for_each(|tab| tab.paint(&hud.skin, painter));
                painter.add(hud.skin.deck(painter.ctx(), command, true));
                tabs.iter().filter(|tab| tab.up).for_each(|tab| tab.paint(&hud.skin, painter));
            };
            self.plate_over(&ctx, "deck_command", command, FRAME, back, |hud, ui| {
                if let (Some(menu), Some(tray)) = (&menu, layout.build) {
                    hud.build_pictures(ui, tray, &ctx, vfs, game, menu);
                }
                hud.order_block(ui, layout.orders, game, orders);
            });
        }
        if let Some(card) = layout.card {
            self.plate(&ctx, "deck_card", card, true, FRAME, |hud, ui| hud.selection_card(ui, &ctx, vfs, game, true));
        }
        self.forces_height = layout.forces.map_or(0.0, |plate| plate.height());
        self.command_left = layout.command.map(|plate| plate.left());
        self.wing_right = layout.card.or(layout.forces).map(|plate| plate.right());
        if let (Some(plate), Some(forces)) = (layout.forces, forces.as_deref()) {
            self.plate(&ctx, "deck_forces", plate, true, FRAME, |hud, ui| hud.forces_plate(ui, &ctx, vfs, game, forces));
        }
        self.forces_cache = forces.map(|f| (forces_key, f));
    }

    /// The minimap in its bezel, in a plate of its own at the top right, under the top bar (its
    /// place and size: [`minimap_layout`]); the economy's panel and the idle alerts keep clear of
    /// it, as do the panels that hang at the right (`Clearance::right_top`).
    fn minimap_plate(&mut self, ctx: &egui::Context, game: &mut Game, camera: &mut Camera, minimap: &mut crate::minimap::Minimap) {
        let aspect = game.map.height_px() as f32 / game.map.width_px().max(1) as f32;
        let Some(rect) = self.minimap_rect else { return };
        self.plate(ctx, "deck_map", rect, true, MAP_PAD, |_, ui| {
            const BEZEL: f32 = MAP_BEZEL;
            let room = ui.available_rect_before_wrap().shrink(BEZEL + 1.0);
            // (A map wider than the plate's shape: in the middle of it, top to bottom.)
            let room = Rect::from_center_size(room.center(), EVec2::new(room.width(), (room.width() * aspect).min(room.height())));
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(room));
            let map = minimap.draw(&mut inner, game, camera, room.width(), room.height(), crate::minimap::MapStyle::Battle);
            ui.painter().add(hud_skin::bezel(map, BEZEL, true));
        });
    }

    /// One of the deck's plates at `rect`: its metal (riveted when `rivets`), and what `add`
    /// puts in it, inside `pad` points of steel.
    fn plate(&mut self, ctx: &egui::Context, id: &str, rect: Rect, rivets: bool, pad: f32, add: impl FnOnce(&mut Hud, &mut egui::Ui)) {
        self.plate_over(ctx, id, rect, pad, |hud, painter| _ = painter.add(hud.skin.deck(painter.ctx(), rect, rivets)), add);
    }

    /// [`Hud::plate`] over what `back` paints: its metal, and what of it reaches past `rect` (the
    /// command plate's tabs), where the battlefield still takes the pointer. A plate that was not
    /// there comes up into its place, worked there from the first frame (not with reduced motion).
    fn plate_over(&mut self, ctx: &egui::Context, id: &str, rect: Rect, pad: f32, back: impl FnOnce(&Hud, &egui::Painter), add: impl FnOnce(&mut Hud, &mut egui::Ui)) {
        let id = egui::Id::new(id);
        let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
        let since = match self.plates_up.iter_mut().find(|(plate, ..)| *plate == id) {
            // (There a pass or two ago: a pass may be made again.)
            Some((_, since, last)) => {
                if pass > *last + 3 {
                    *since = now;
                }
                *last = pass;
                *since
            }
            None => {
                self.plates_up.push((id, now, pass));
                now
            }
        };
        let up = if ta_ui::motion::still(ctx) { 1.0 } else { ta_ui::motion::out_cubic(ta_ui::motion::progress(now, since, RISE.0)) };
        egui::Area::new(id).fixed_pos(rect.min).movable(false).constrain(false).order(egui::Order::Middle).show(ctx, |ui| {
            ui.multiply_opacity(up);
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            back(self, ui.painter());
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(pad)).layout(egui::Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(rect.shrink(2.0));
            add(self, &mut inner);
        });
        if up < 1.0 {
            ctx.transform_layer_shapes(egui::LayerId::new(egui::Order::Middle, id), egui::emath::TSTransform::from_translation(EVec2::new(0.0, RISE.1 * (1.0 - up))));
            ctx.request_repaint();
        }
    }
}

/// The hud player's units by group (those with none left out), as the forces' plate and the
/// companion screen show them.
pub(super) fn force_list(game: &Game) -> Vec<Force> {
    let owner = game.hud_player();
    let mut forces: Vec<Force> = Group::ALL.iter().map(|&group| Force { group, ids: Vec::new(), types: Vec::new(), idle: 0, health: 0.0, max_health: 0.0, selected: 0 }).collect();
    for u in game.sim.units() {
        if u.owner != owner || u.dead || !u.is_complete() || u.carried_by.is_some() {
            continue;
        }
        let ty = game.sim.unit_type(u);
        let Some(f) = Group::of(&game.sim.types, ty).and_then(|g| forces.iter_mut().find(|f| f.group == g)) else { continue };
        f.ids.push(u.id);
        match f.types.iter_mut().find(|(k, _)| *k == u.type_id) {
            Some((_, k)) => *k += 1,
            None => f.types.push((u.type_id, 1)),
        }
        // (As the idle counters on the top bar count them.)
        f.idle += match f.group {
            Group::Builders => usize::from(u.orders.is_empty() && u.build.is_none() && !game.on_duty(u.id)),
            Group::Factories => usize::from(u.factory_queue.is_empty() && u.build.is_none() && u.self_work.is_none()),
            _ => 0,
        };
        f.health += u.health.to_f32();
        f.max_health += u.max_health(ty).to_f32();
    }
    forces.retain(|f| !f.ids.is_empty());
    mark_selected(&mut forces, game);
    forces
}

/// The trays of `count` groups in `columns`, the first `head` of them across all of those, their
/// rows as tall as `room` lets them be ([`Hud::force_grid`]): the room they take together, and each
/// tray in it with how many rows it holds, the groups in order.
pub(super) fn force_trays(room: EVec2, count: usize, head: usize, columns: usize, least: f32) -> (EVec2, Vec<(Rect, usize)>) {
    const BETWEEN: f32 = 6.0;
    let rest = count - head;
    let per_column = rest.div_ceil(columns);
    // (The head's tray and the gap under it, beside the rows'.)
    let over = if head > 0 && rest > 0 { 2.0 * TRAY - 1.0 + BETWEEN } else { 0.0 };
    let rows = (head + per_column).max(1) as f32;
    let tall = ((room.y - over - 2.0 * TRAY + 1.0) / rows - 1.0).floor().clamp(least, 42.0);
    let height = |rows: usize| 2.0 * TRAY + rows as f32 * (tall + 1.0) - 1.0;
    let width = ((room.x - BETWEEN * (columns - 1) as f32) / columns as f32).floor();
    let mut trays = Vec::new();
    let mut top = 0.0;
    if head > 0 {
        trays.push((Rect::from_min_size(Pos2::ZERO, EVec2::new(room.x, height(head))), head));
        top = height(head) + if rest > 0 { BETWEEN } else { 0.0 };
    }
    for (c, rows) in (0..rest).step_by(per_column.max(1)).map(|from| per_column.min(rest - from)).enumerate() {
        trays.push((Rect::from_min_size(Pos2::new(c as f32 * (width + BETWEEN), top), EVec2::new(width, height(rows))), rows));
    }
    let foot = trays.iter().map(|(tray, _)| tray.bottom()).fold(0.0, f32::max);
    (EVec2::new(room.x, foot), trays)
}

/// How large a group's picture is in a row so `tall`.
fn force_side(tall: f32) -> f32 {
    (tall - 4.0).min(34.0)
}

/// Whether a row `size` large of a group with idle units has room for the word of its idle mark ("2
/// idle") beside the group's name whole ([`Hud::force_row`]).
fn room_for_idle(painter: &egui::Painter, size: EVec2, f: &Force) -> bool {
    let wide = |text: String, font: egui::FontId| painter.layout_no_wrap(text, font, Color32::WHITE).size().x;
    let name = 5.0 + force_side(size.y) + 7.0 + wide(t(f.group.label()).to_string(), strong(11.0));
    let mark = wide(tf("{n} idle", &[("n", &f.idle)]), strong(10.5)) + 27.0;
    name + mark + wide(f.ids.len().to_string(), display(16.0)) + 6.0 <= size.x
}

/// How many units of each group the selection holds (a pass over the selection alone, so that
/// the groups can be kept for a few ticks and the lit one still follow the selection).
fn mark_selected(forces: &mut [Force], game: &Game) {
    let owner = game.hud_player();
    for f in forces.iter_mut() {
        f.selected = 0;
    }
    for &id in &game.selection {
        let Some(u) = game.sim.unit(id).filter(|u| u.owner == owner) else { continue };
        if let Some(g) = Group::of(&game.sim.types, game.sim.unit_type(u))
            && let Some(f) = forces.iter_mut().find(|f| f.group == g)
        {
            f.selected += 1;
        }
    }
}

impl Hud {
    /// The player's forces for this frame: the groups as they were within the last few ticks (a
    /// pass over every unit of a big battle was not to be made every frame), the selection's
    /// share as it is now. (`deck` keeps them again when it has drawn them.)
    pub(super) fn forces_now(&mut self, game: &Game, key: (u8, u64, u64)) -> Vec<Force> {
        let mut forces = match self.forces_cache.take() {
            Some((k, forces)) if k == key => forces,
            _ => force_list(game),
        };
        mark_selected(&mut forces, game);
        forces
    }
}

impl Hud {
    /// The forces' plate: the groups in one tray, a row each (nothing left: a line that says so).
    fn forces_plate(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, forces: &[Force]) {
        let room = ui.max_rect();
        if forces.is_empty() {
            ui.painter().add(metal::well(room, pal().inset));
            ui.painter().text(room.center(), Align2::CENTER_CENTER, t("No units left."), body(12.0), pal().steel_dim);
            return;
        }
        self.name_cut = false;
        let clicked = self.force_column(ui, room, ctx, vfs, game, forces);
        // (A name cut short in a narrow screen's plate: it is as wide as any for the rest of the battle,
        // where the card leaves it that.)
        if self.name_cut && !self.long_names {
            self.long_names = true;
            ctx.request_discard("the forces' plate takes the width its names need");
        }
        if let Some((i, click)) = clicked {
            act_on_force(game, &forces[i], click);
        }
    }

    /// The groups in `columns` of rows between `least` and 42 points tall, as the room lets them
    /// be; a click on one acts on it. In two columns the Commander has a row across both: the name
    /// is long beside the health, and it is the one to find first. (The companion screen's: the deck
    /// has them in one column.)
    #[allow(clippy::too_many_arguments)]
    pub(super) fn force_grid(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, forces: &[Force], columns: usize, least: f32) {
        let columns = columns.clamp(1, forces.len().max(1));
        let head = usize::from(columns > 1 && forces.first().is_some_and(|f| f.group == Group::Commander));
        let mut clicked = None;
        let (room, trays) = force_trays(ui.available_size(), forces.len(), head, columns, least);
        let (room, _) = ui.allocate_exact_size(room, egui::Sense::hover());
        let mut first = 0;
        for (tray, rows) in trays {
            if let Some((i, click)) = self.force_column(ui, tray.translate(room.min.to_vec2()), ctx, vfs, game, &forces[first..first + rows]) {
                clicked = Some((first + i, click));
            }
            first += rows;
        }
        if let Some((i, click)) = clicked {
            act_on_force(game, &forces[i], click);
        }
    }

    /// `forces` in a dark tray over `room`, a row each, parted by hairlines; which was clicked, and
    /// what for.
    fn force_column(&mut self, ui: &mut egui::Ui, room: Rect, ctx: &egui::Context, vfs: &Vfs, game: &Game, forces: &[Force]) -> Option<(usize, ForceClick)> {
        ui.painter().add(metal::well(room, pal().inset));
        let inside = room.shrink(TRAY);
        // (On whole points, however the room divides.)
        let step = (inside.height() + 1.0) / forces.len() as f32;
        // (Their idle marks have their word, in every row or in none.)
        let said = forces.iter().filter(|f| f.idle > 0).all(|f| room_for_idle(ui.painter(), EVec2::new(inside.width(), step - 1.0), f));
        let mut clicked = None;
        for (i, f) in forces.iter().enumerate() {
            let (from, to) = ((step * i as f32).round(), (step * (i + 1) as f32).round() - 1.0);
            let row = Rect::from_x_y_ranges(inside.x_range(), inside.top() + from..=inside.top() + to);
            if i > 0 {
                ui.painter().hline(row.x_range().shrink(2.0), row.top() - 0.5, Stroke::new(1.0, Color32::from_white_alpha(15)));
            }
            if let Some(click) = self.force_row(ui, row, ctx, vfs, game, f, said) {
                clicked = Some((i, click));
            }
        }
        clicked
    }

    /// What the player's constructors and factories are building, nearest done first: a
    /// click selects those building it and looks at it.
    pub(super) fn under_construction(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, vfs: &Vfs, game: &mut Game) {
        const SHOWN: usize = 12;
        let owner = game.hud_player();
        let mut frames: Vec<(UnitId, usize, f32)> = game.sim.units().filter(|u| u.owner == owner && !u.dead && !u.is_complete()).map(|u| (u.id, u.type_id, u.build_progress.to_f32().clamp(0.0, 1.0))).collect();
        if frames.is_empty() {
            return;
        }
        frames.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        ui.add_space(4.0);
        section(ui, "UNDER CONSTRUCTION");
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = EVec2::new(3.0, 3.0);
            for &(id, kind, done) in frames.iter().take(SHOWN) {
                let size = EVec2::splat(28.0);
                let label = crate::chat::unit_label(&game.sim, kind);
                let resp = match self.unit_pic(ctx, vfs, game, kind, size.x) {
                    Some(p) => pic_button(ui, &p, size),
                    None => ui.add_sized(size, egui::Button::new(RichText::new(&label).size(8.0))),
                };
                let r = resp.rect;
                let bar = Rect::from_min_max(Pos2::new(r.min.x + 1.0, r.max.y - 5.0), Pos2::new(r.max.x - 1.0, r.max.y - 1.0));
                ui.painter().rect_filled(bar, CornerRadius::ZERO, Color32::from_black_alpha(180));
                ui.painter().rect_filled(Rect::from_min_size(bar.min, EVec2::new(bar.width() * done, bar.height())), CornerRadius::ZERO, pal().good);
                let pct = format!("{:.0}", (done * 100.0).floor());
                if resp.on_hover_text(tf("{name}: {pct}% built. Click to select those building it and look at it", &[("name", &label), ("pct", &pct)])).clicked() {
                    chosen = Some(id);
                }
            }
            if frames.len() > SHOWN {
                ui.label(RichText::new(format!("+{}", frames.len() - SHOWN)).font(strong(12.0)).color(pal().text));
            }
        });
        if let Some(id) = chosen.filter(|_| !game.spectator) {
            let builders: Vec<UnitId> = game.sim.units().filter(|u| u.owner == owner && u.build.is_some_and(|b| b.target == id)).map(|u| u.id).collect();
            game.selection = if builders.is_empty() { vec![id] } else { builders };
            game.focus_request = game.sim.unit(id).map(|u| Vec3::from_array(u.pos.to_f32()));
        }
    }

    /// A group's row in the forces' tray, over `rect`: its commonest unit's picture, its name and
    /// its size (the Commander's: its health), how many are idle (in words where `said`, else by a lamp
    /// and their number; a click on that picks the next of them), and once any of it is worn its
    /// health along the foot. A narrow row has the picture and the figures alone, its name on the
    /// pointer.
    #[allow(clippy::too_many_arguments)]
    fn force_row(&mut self, ui: &mut egui::Ui, rect: Rect, ctx: &egui::Context, vfs: &Vfs, game: &Game, f: &Force, said: bool) -> Option<ForceClick> {
        let active = !game.spectator;
        let resp = ui.interact(rect, ui.id().with(("force", f.group as u8)), if active { egui::Sense::click() } else { egui::Sense::hover() });
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let bare = rect.width() < BARE_ROW;
        let hot = active && resp.hovered();
        // The group the selection is: lit, a brass edge at its left; one it has some of, the edge.
        let all = f.selected > 0 && f.selected >= f.ids.len();
        if all {
            ui.painter().rect_filled(rect, CornerRadius::same(1), pal().accent_deep.gamma_multiply(0.8));
        }
        if hot {
            ui.painter().rect_filled(rect, CornerRadius::same(1), Color32::from_white_alpha(if resp.is_pointer_button_down_on() { 9 } else { 20 }));
        }
        if f.selected > 0 {
            ui.painter().rect_filled(Rect::from_min_size(rect.min, EVec2::new(2.5, rect.height())), 0.0, if all { pal().accent_bright } else { pal().accent_dim });
        }
        let side = force_side(rect.height());
        let pic = Rect::from_center_size(Pos2::new(rect.left() + 5.0 + side / 2.0, rect.center().y), EVec2::splat(side));
        match f.picture().and_then(|ty| self.unit_pic(ctx, vfs, game, ty, pic.width())) {
            Some(p) => p.paint(ui.painter(), pic, Color32::WHITE),
            None => {
                ui.painter().rect_filled(pic, CornerRadius::same(1), pal().inset);
            }
        }
        ui.painter().add(pic_frame(pic, false));
        let painter = ui.painter();
        let x = pic.right() + if bare { 4.0 } else { 7.0 };
        let fraction = if f.max_health > 0.0 { (f.health / f.max_health).clamp(0.0, 1.0) } else { 1.0 };
        let worn = fraction < 0.995;
        if worn {
            let foot = Rect::from_min_max(Pos2::new(x, rect.bottom() - 4.0), Pos2::new(rect.right() - 6.0, rect.bottom() - 2.0));
            painter.rect_filled(foot, CornerRadius::ZERO, Color32::from_black_alpha(150));
            painter.rect_filled(Rect::from_min_size(foot.min, EVec2::new(foot.width() * fraction, foot.height())), CornerRadius::ZERO, hud_skin::health_color(fraction));
        }
        let mid = rect.center().y - if worn { 1.5 } else { 0.0 };
        // The size at the end (the Commander's health instead, when there is one: in its health's
        // colour once it is worn, so that a Commander in danger stands out).
        let commander = f.group == Group::Commander && f.ids.len() == 1;
        let size = if commander { format!("{:.0}%", (fraction * 100.0).floor()) } else { f.ids.len().to_string() };
        let tone = if commander && fraction < COMMANDER_WORN { hud_skin::health_color(fraction) } else { pal().text_bright };
        let size = painter.text(Pos2::new(rect.right() - 6.0, mid), Align2::RIGHT_CENTER, size, display(if bare { 14.0 } else { 16.0 }), tone);
        let name = t(f.group.label()).to_string();
        let name_color = if hot || all { pal().accent_bright } else { pal().button_text };
        let name_width = painter.layout_no_wrap(name.clone(), strong(11.0), name_color).size().x;
        let idle_words = tf("{n} idle", &[("n", &f.idle)]);
        let mut idle = None;
        if f.idle > 0 {
            // (A narrow row's is its lamp alone.)
            let galley = painter.layout_no_wrap(if said { idle_words.clone() } else { f.idle.to_string() }, strong(10.5), pal().accent_bright);
            let wide = if bare { 0.0 } else { galley.size().x };
            let text = Align2::RIGHT_CENTER.anchor_size(Pos2::new(size.left() - if bare { 1.0 } else { 9.0 }, mid), EVec2::new(wide, galley.size().y));
            let lamp = Pos2::new(text.left() - if bare { 3.5 } else { 6.0 }, text.center().y);
            let area = Rect::from_min_max(Pos2::new(lamp.x - 6.0, rect.top() + 1.0), Pos2::new(text.right() + 4.0, rect.bottom() - 1.0));
            if active && resp.hover_pos().is_some_and(|p| area.contains(p)) {
                painter.rect_filled(area, CornerRadius::same(2), Color32::from_white_alpha(22));
            }
            painter.add(metal::lamp(lamp, 2.5, pal().accent, 1.0));
            if !bare {
                painter.galley(text.min, galley, pal().accent_bright);
            }
            idle = Some(area);
        }
        if !bare {
            // The name in the room the count and the idle mark leave it: smaller (to 9 points),
            // then cut short with an ellipsis.
            let room = (idle.map_or(size.left(), |a| a.left()) - 6.0 - x).max(1.0);
            let points = if name_width <= room { 11.0 } else { (11.0 * room / name_width).max(9.0) };
            self.name_cut |= name_width * points / 11.0 > room + 0.5;
            let mut job = egui::text::LayoutJob::simple(name.clone(), strong(points), name_color, room);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let label = painter.layout_job(job);
            painter.galley(Pos2::new(x, mid - label.size().y / 2.0), label, name_color);
        }
        // (A narrow row's name and idle count, and a group's worn health in figures.)
        let mut tip = Vec::new();
        if bare {
            tip.push(if f.idle > 0 { format!("{name}  ·  {idle_words}") } else { name });
        }
        if active {
            tip.push(if f.group == Group::Commander { game.keys.tip(f.group.tip(), "select_commander") } else { t(f.group.tip()).to_string() });
            tip.push(t("Double-click to look at them").to_string());
        }
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip.join("\n")) };
        if !active {
            return None;
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.double_clicked() {
            Some(ForceClick::Look)
        } else if resp.clicked() {
            let on_idle = idle.zip(resp.interact_pointer_pos()).is_some_and(|(area, p)| area.contains(p));
            Some(if on_idle { ForceClick::NextIdle } else { ForceClick::Select })
        } else {
            None
        }
    }

    /// A resource's income (filled) and spending (a red line) over the last three minutes, in a
    /// well `height` points tall: named at its top left, the net rate now at its top right (as
    /// the top bar reads it), the chart under them.
    pub(super) fn trend_chart(&self, ui: &mut egui::Ui, label: &str, color: Color32, index: usize, height: f32) {
        let (income, spending) = (self.trend.now[index], self.trend.now[index + 1]);
        let net = income - spending;
        let (rect, resp) = ui.allocate_exact_size(EVec2::new(ui.available_width(), height), egui::Sense::hover());
        let name = ta_ui::widgets::galley(ui, ta_ui::widgets::caption(label).font(strong(10.0)).color(color));
        let text = if net >= 0.0 { format!("+{net:.1}") } else { format!("{net:.1}") };
        // Growing, steady or shrinking: green, grey, amber (the top bar warns when it runs dry).
        let tone = if net > 0.05 { pal().good } else if net < -0.05 { pal().accent_bright } else { pal().steel };
        let rate = ta_ui::widgets::galley(ui, RichText::new(tf("{rate}/s", &[("rate", &text)])).font(strong(11.5)).color(tone));
        let painter = ui.painter();
        painter.add(metal::well(rect, pal().inset));
        let inner = Rect::from_min_max(Pos2::new(rect.left() + 3.0, rect.top() + 3.0 + name.size().y.max(rate.size().y)), rect.max - EVec2::splat(3.0));
        for k in 1..4 {
            painter.hline(inner.x_range(), (inner.top() + inner.height() * k as f32 / 4.0).round() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(9)));
        }
        // (The battle so far across the whole chart, the newest reading at the right edge: a
        // level line from the first frame, its shape coming as the seconds go by; after three
        // minutes, the last three.)
        let (readings, span) = self.trend.readings();
        let top = readings.iter().map(|(_, s)| s[index].max(s[index + 1])).fold(1.0f32, f32::max) * 1.15;
        let x = |t: f32| inner.left() + inner.width() * t / span;
        let y = |v: f32| inner.bottom() - inner.height() * (v / top).clamp(0.0, 1.0);
        let made: Vec<Pos2> = readings.iter().map(|(t, s)| Pos2::new(x(*t), y(s[index]))).collect();
        let mut fill = egui::Mesh::default();
        let shade = color.gamma_multiply(0.22);
        for (i, p) in made.iter().enumerate() {
            fill.colored_vertex(*p, shade);
            fill.colored_vertex(Pos2::new(p.x, inner.bottom()), shade);
            if i > 0 {
                let k = 2 * i as u32;
                fill.add_triangle(k - 2, k - 1, k);
                fill.add_triangle(k - 1, k + 1, k);
            }
        }
        painter.add(egui::Shape::mesh(fill));
        painter.add(egui::Shape::line(made, Stroke::new(1.5, color)));
        let spent: Vec<Pos2> = readings.iter().map(|(t, s)| Pos2::new(x(*t), y(s[index + 1]))).collect();
        painter.add(egui::Shape::line(spent, Stroke::new(1.2, pal().bad)));
        painter.galley(rect.left_top() + EVec2::new(6.0, 3.0), name, color);
        painter.galley(Pos2::new(rect.right() - 6.0 - rate.size().x, rect.top() + 2.0), rate, tone);
        resp.on_hover_text(tf(
            "Income {income}/s, spending {spending}/s. The chart shows up to three minutes: income filled, spending in red.",
            &[("income", &format!("{income:.1}")), ("spending", &format!("{spending:.1}"))],
        ));
    }
}

impl Hud {
    /// The build menu of the selection, all of one type (none: they build nothing). A factory's units
    /// are one list, a constructor's buildings go by purpose, each list land first, then what goes
    /// on both, then the sea's, then aircraft, otherwise in TA's order (`domain::menu_order`). The
    /// purpose shown is the one that builder's menu was left at (the economy, never opened before:
    /// [`MenuTabs`]), or the one that holds what is being placed, once as that starts.
    fn build_menu(&mut self, vfs: &Vfs, game: &Game) -> Option<BuildMenu> {
        let u = game.selection.iter().find_map(|&id| game.sim.unit(id))?;
        let types = &game.sim.types;
        let builder = types.get(u.type_id);
        let allowed = |o: usize| game.sim.is_allowed(o);
        // The units of a place several share on the builder's own page (Total Mayhem's long-range
        // guns, a variant for each way they face round one picture; its plants' halves, land and
        // sea) go as one picture, the plain one's, with the place's zones (`build_tile`).
        let shared = self.shared_places.entry(builder.id).or_insert_with(|| Arc::new(crate::hud_classic_art::shared_places(vfs, types, builder))).clone();
        // (Its own menu: what its enhancements add to it too.)
        let mut options: Vec<usize> = u
            .build_options(builder)
            .iter()
            .copied()
            .filter(|&o| allowed(o) && shared_place(&shared, game, o).is_none_or(|place| crate::hud_classic_art::plain_of(types, place, allowed) == Some(o)))
            .collect();
        let enhancements = builder.enhancements.len();
        if options.is_empty() && enhancements == 0 {
            return None;
        }
        domain::menu_order(types, &game.sim.data.move_classes, &mut options);
        let mut groups: Vec<(Option<Purpose>, Vec<usize>)> = if builder.is_factory {
            vec![(None, options)]
        } else {
            Purpose::ALL.iter().map(|&p| (Some(p), options.iter().copied().filter(|&o| Purpose::of(types, types.get(o)) == p).collect())).collect()
        };
        groups.retain(|(_, list)| !list.is_empty());
        let tabs: Vec<Purpose> = groups.iter().filter_map(|(p, _)| *p).collect();
        let (mut shown, enhancing) = self.menu_tabs.of(u.id, &tabs);
        let mut enhancing = enhancements > 0 && (enhancing || groups.is_empty());
        // Placing something picked elsewhere (a key, the radial menu): its tab, once.
        let placing = game.placement.as_ref().map(|p| p.type_id);
        if placing != self.build_tab_placing {
            self.build_tab_placing = placing;
            if let Some(p) = placing.map(|o| Purpose::of(types, types.get(o))).filter(|p| tabs.contains(p)) {
                (shown, enhancing) = (Some(p), false);
                self.menu_tabs.turned(&game.selection, shown, enhancing);
            }
        }
        // A factory that upgrades in place offers its next step first among its pictures, as Forged
        // Alliance's build menus do (`upgrade_tile`).
        let upgrade = if builder.is_factory { game.upgrade_offer().map(|(to, _)| to) } else { None };
        let fullest = (groups.iter().map(|(_, list)| list.len()).max().unwrap_or(0) + usize::from(upgrade.is_some())).max(enhancements);
        Some(BuildMenu { builder: builder.id, unit: u.id, factory: builder.is_factory, repeat: u.factory_repeat, groups, shared, upgrade, enhancements, enhancing, shown, placing, fullest })
    }

    /// The tabs over the command plate, along `row` from its left: a constructor's purposes, or a
    /// factory's production, then its enhancements, and a factory's REPEAT switch. A click turns the
    /// menu to one. They are worked here, in an area no larger than they are, and painted with the
    /// plate they ride on ([`Tab::paint`]).
    fn build_tabs(&mut self, ctx: &egui::Context, game: &mut Game, menu: &mut BuildMenu, row: Rect) -> Vec<Tab> {
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        enum Turn {
            Production,
            To(usize),
            Enhance,
            Repeat,
        }
        let mut entries: Vec<(Turn, String, String)> = Vec::new();
        if menu.factory && !menu.groups.is_empty() {
            entries.push((Turn::Production, t("PRODUCTION").to_string(), String::new()));
        }
        for (i, purpose) in menu.groups.iter().enumerate().filter_map(|(i, (p, _))| p.map(|p| (i, p))) {
            entries.push((Turn::To(i), t(purpose.short()).to_string(), t(purpose.label()).to_string()));
        }
        if menu.enhancements > 0 {
            entries.push((Turn::Enhance, t("ENHANCE").to_string(), t("Enhancements: parts it installs on itself, one a slot").to_string()));
        }
        if menu.factory {
            entries.push((Turn::Repeat, ta_ui::i18n::upper(t("Repeat")), t("Finished units go back on the end of the queue").to_string()));
        }
        let mut tabs = Vec::new();
        let mut turned = None;
        egui::Area::new(egui::Id::new("deck_tabs")).fixed_pos(row.min).movable(false).constrain(false).order(egui::Order::Middle).show(ctx, |ui| {
            let words = |size: f32, spacing: f32| -> Vec<Arc<egui::Galley>> { entries.iter().map(|(_, word, _)| ta_ui::widgets::galley(ui, RichText::new(word).font(strong(size)).extra_letter_spacing(spacing))).collect() };
            // (A switch's lamp before its word.)
            let lamp = |turn: Turn| if turn == Turn::Repeat { 12.0 } else { 0.0 };
            let across = |words: &[Arc<egui::Galley>], pad: f32| -> Vec<f32> { words.iter().zip(&entries).map(|(g, (turn, ..))| (g.size().x + lamp(*turn) + 2.0 * pad).max(TAB_LEAST).round()).collect() };
            let mut fits = (Vec::new(), Vec::new());
            for (size, spacing, pad) in TAB_LETTERING {
                let words = words(size, ta_ui::i18n::tracking(spacing));
                let widths = across(&words, pad);
                let all = widths.iter().sum::<f32>() + TAB_GAP * (widths.len() - 1) as f32;
                fits = (words, widths);
                if all <= row.width() {
                    break;
                }
            }
            let mut x = row.left();
            for (((turn, _, tip), word), wide) in entries.iter().zip(fits.0).zip(fits.1) {
                let (turn, whole) = (*turn, Rect::from_min_size(Pos2::new(x, row.top()), EVec2::new(wide, row.height())));
                x += wide + TAB_GAP;
                let resp = ui.allocate_rect(whole, egui::Sense::click());
                let up = match turn {
                    Turn::Production => !menu.enhancing,
                    Turn::To(i) => !menu.enhancing && menu.groups[i].0 == menu.shown,
                    Turn::Enhance => menu.enhancing,
                    Turn::Repeat => false,
                };
                match turn {
                    Turn::To(i) if !up => self.anchors.tab(whole, menu.groups[i].1.clone()),
                    Turn::Repeat => self.anchors.repeat = Some(whole),
                    _ => {}
                }
                let hot = if resp.hovered() && !up { 1.0 } else { 0.0 };
                // (Those not shown stand a little lower, behind the plate's edge.)
                let rect = if up { whole } else { Rect::from_min_max(whole.min + EVec2::new(0.0, TAB_LOW), whole.max) };
                tabs.push(Tab { rect, word, up, hot, lamp: (turn == Turn::Repeat).then_some(menu.repeat) });
                let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip.as_str()) };
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !up {
                    turned = Some(turn);
                }
            }
        });
        if let Some(turn) = turned {
            ta_ui::sound::play(ctx, if turn == Turn::Repeat { ta_ui::sound::UiSound::Toggle } else { ta_ui::sound::UiSound::Tab });
            match turn {
                Turn::Production => menu.enhancing = false,
                Turn::To(i) => (menu.shown, menu.enhancing) = (menu.groups[i].0, false),
                Turn::Enhance => menu.enhancing = true,
                Turn::Repeat => game.set_repeat(!menu.repeat),
            }
            self.menu_tabs.turned(&game.selection, menu.shown, menu.enhancing);
        }
        tabs
    }

    /// The build menu's pictures in their `tray`: those of the tab shown, in whole rows from the left,
    /// as large as the fullest tab lets them be ([`BuildGrid`]), the places it does not fill bare;
    /// a page at a time where they do not all fit, over which the wheel turns the pages, the pager
    /// at the tray's right end. A click queues a unit, starts placing a building, upgrades or
    /// installs.
    fn build_pictures(&mut self, ui: &mut egui::Ui, tray: Rect, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, menu: &BuildMenu) {
        ui.painter().add(metal::well(tray, pal().inset));
        let room = tray.shrink(TRAY);
        let list = menu.list();
        // (The upgrade first, marked so; then the menu's.)
        let lead = usize::from(menu.upgrade.is_some() && !menu.enhancing);
        let total = if menu.enhancing { menu.enhancements } else { list.len() + lead };
        let grid = BuildGrid::fit(menu.fullest, room.size());
        let per_page = grid.columns * grid.rows;
        let pages = total.div_ceil(per_page).max(1);
        // The page: the first for another builder or tab; the one holding what is being placed
        // when that starts (as the tab turns to it).
        let key = (menu.builder, menu.shown, menu.enhancing);
        if self.build_page.0 != key {
            self.build_page = (key, 0);
        }
        if menu.placing != self.build_page_placing {
            self.build_page_placing = menu.placing;
            if let Some(i) = menu.placing.and_then(|o| list.iter().position(|&q| q == o)) {
                self.build_page.1 = (i + lead) / per_page;
            }
        }
        let mut page = self.build_page.1.min(pages - 1);
        if !menu.enhancing {
            self.anchors.pages(list.iter().enumerate().map(|(i, &o)| (o, (i + lead) / per_page)), page);
        }
        let picked = match game.sim.unit(menu.unit) {
            Some(u) => {
                let ty = game.sim.unit_type(u).clone();
                let in_hand = InHand::of(game, u);
                self.finished.watch(u.id, in_hand.making.map(|(kind, frame, _)| (kind, frame)), |id| game.sim.unit(id).is_some_and(|f| f.is_complete()), ui.input(|i| i.time));
                // The costs lettered in one size across the menu, every tab's (fitted picture by
                // picture, the larger figures came out smaller than their neighbours').
                let mut costs: Vec<(Fx, Fx)> = menu.groups.iter().flat_map(|(_, list)| list.iter()).chain(menu.upgrade.as_ref()).map(|&o| game.sim.types.get(o)).map(|k| (k.cost_metal, k.cost_energy)).collect();
                costs.extend(ty.enhancements.iter().map(|e| (e.cost_metal, e.cost_energy)));
                let costs: Vec<(f32, f32)> = costs.into_iter().map(|(m, e)| (m.to_f32(), e.to_f32())).collect();
                let lettering = cost_lettering(ui.painter(), &costs, grid.tile);
                let mut picked = None;
                for (i, rect) in grid.places(room).into_iter().enumerate() {
                    let i = page * per_page + i;
                    let click = if i >= total {
                        socket(ui.painter(), rect);
                        None
                    } else if menu.enhancing {
                        self.enhancement_tile(ui, rect, ctx, vfs, game, u, &ty, i as u16, lettering).map(Picked::Enhance)
                    } else if i < lead {
                        menu.upgrade.and_then(|to| self.upgrade_tile(ui, rect, ctx, vfs, game, u, to, lettering)).map(|queue| Picked::Upgrade { queue })
                    } else {
                        let o = list[i - lead];
                        self.build_tile(ui, rect, ctx, vfs, game, &ty, u, o, menu.place_of(game, o), &in_hand, menu.placing, lettering)
                    };
                    picked = click.or(picked);
                }
                picked
            }
            None => None,
        };
        if pages > 1 {
            // The pager at the tray's end; the wheel over the pictures turns the pages too.
            let (turn, prev, next) = pager(ui, Rect::from_min_max(Pos2::new(room.right() - PAGER, room.top()), room.max), page, pages);
            self.anchors.pager(prev, next);
            // (In notches: a trackpad's points add up to them.)
            let wheel: f32 = ui.input(|i| {
                i.events
                    .iter()
                    .map(|e| match e {
                        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => delta.y / WHEEL_STEP,
                        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, .. } => delta.y,
                        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Page, delta, .. } => delta.y * 3.0,
                        _ => 0.0,
                    })
                    .sum()
            });
            self.build_wheel = if ui.rect_contains_pointer(tray) { self.build_wheel + wheel } else { 0.0 };
            let step = if self.build_wheel <= -1.0 { 1 } else if self.build_wheel >= 1.0 { -1 } else { 0 };
            if step != 0 {
                self.build_wheel = 0.0;
            }
            match turn.unwrap_or(step) {
                1 if page + 1 < pages => page += 1,
                -1 if page > 0 => page -= 1,
                _ => {}
            }
        }
        self.build_page.1 = page;
        match picked {
            Some(Picked::Listed { id, secondary, shift }) if menu.factory => game.produce(id, if secondary { -1 } else { 1 } * if shift { 5 } else { 1 }),
            Some(Picked::Listed { id, secondary: false, .. }) => game.begin_placement(id),
            Some(Picked::Upgrade { queue }) => game.upgrade_selection(queue),
            // (For each of the selection that may.)
            Some(Picked::Enhance(EnhanceClick::Install { index, queue })) => game.enhance_selection(menu.builder, index, false, queue),
            Some(Picked::Enhance(EnhanceClick::Remove { index })) => game.enhance_selection(menu.builder, index, true, false),
            Some(Picked::Listed { .. }) | None => {}
        }
    }

    /// A factory's next step, first among its pictures (as Forged Alliance's build menus offer an
    /// upgrade), at `rect`: the unit it becomes, on the ground where that goes (`domain`), stamped
    /// UPGRADE, its price along the foot, filling while `u` upgrades. A click upgrades the
    /// selection (`Game::upgrade_selection`; Shift: the step after, queued: what is returned).
    #[allow(clippy::too_many_arguments)]
    fn upgrade_tile(&mut self, ui: &mut egui::Ui, rect: Rect, ctx: &egui::Context, vfs: &Vfs, game: &Game, u: &Unit, to: usize, lettering: f32) -> Option<bool> {
        let kind = game.sim.types.get(to);
        let ground = Some(Domain::of(kind, &game.sim.data.move_classes));
        let picture = self.unit_pic(ctx, vfs, game, to, rect.width());
        let resp = tile_button(ui, rect, ("upgrade", to), picture, ground, &crate::chat::unit_label(&game.sim, to));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let under_way = matches!(game.sim.self_work_progress(u), Some((ta_sim::SelfJob::Upgrade(_), _)));
            if let Some((ta_sim::SelfJob::Upgrade(_), done)) = game.sim.self_work_progress(u) {
                filling(ui, rect, egui::Id::new("upgrade filling"), key_of(u.id, to), done.to_f32());
            }
            cost_strip(painter, rect, kind.cost_metal.to_f32(), kind.cost_energy.to_f32(), lettering);
            // The stamp: no unit made on the pad, the factory's own next step.
            let stamp = Rect::from_min_size(rect.min + EVec2::new(2.0, 2.0), EVec2::splat((rect.width() * 0.3).clamp(14.0, 26.0)));
            painter.rect_filled(stamp, CornerRadius::same(2), Color32::from_black_alpha(170));
            crate::hud_icons::paint(painter, stamp.shrink(2.0), crate::hud_icons::Glyph::Upgrade, pal().accent_bright);
            if under_way {
                chosen_frame(painter, rect);
            }
        }
        let resp = resp.on_hover_text(crate::orders::upgrade_tip(game));
        resp.clicked().then(|| ta_ui::widgets::click_modifiers(&resp, egui::PointerButton::Primary).shift)
    }

    /// One of `u`'s type's enhancements at `rect`: its picture (its name where it has none), its
    /// costs along the foot and its slot over it; lit where installed, filling while it is being
    /// installed, dimmed where it may not be now (what it needs missing). A click installs it
    /// (Shift: queued), a right-click takes an installed one out.
    #[allow(clippy::too_many_arguments)]
    fn enhancement_tile(&mut self, ui: &mut egui::Ui, rect: Rect, ctx: &egui::Context, vfs: &Vfs, game: &Game, u: &Unit, ty: &UnitType, index: u16, lettering: f32) -> Option<EnhanceClick> {
        use ta_sim::EnhancementFit as Fit;
        let e = ty.enhancements.get(index as usize)?;
        let picture = ty.def.enhancements.get(index as usize).map(|d| d.picture.clone()).filter(|p| !p.is_empty()).and_then(|p| self.enhancement_pic(ctx, vfs, &p));
        let fit = game.sim.enhancement_fit(u, index);
        let resp = tile_button(ui, rect, ("enhancement", index), picture, None, &super::enhance::name(ty, index));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            match fit {
                Fit::Installing => {
                    let done = game.sim.self_work_progress(u).filter(|(j, _)| *j == ta_sim::SelfJob::Enhance(index)).map_or(0.0, |(_, d)| d.to_f32());
                    filling(ui, rect, egui::Id::new("enhancement filling"), key_of(u.id, usize::from(index)), done);
                }
                Fit::Needs(_) | Fit::No => {
                    painter.rect_filled(rect, CornerRadius::same(1), Color32::from_black_alpha(140));
                }
                Fit::Installed | Fit::Free { .. } => {}
            }
            cost_strip(painter, rect, e.cost_metal.to_f32(), e.cost_energy.to_f32(), lettering);
            // Its slot, small, at the top left.
            let slot = ta_ui::widgets::galley(ui, RichText::new(super::enhance::slot_name(ty, index)).font(strong(10.0)));
            let plate = Rect::from_min_size(rect.min + EVec2::new(2.0, 2.0), slot.size() + EVec2::new(6.0, 2.0));
            painter.rect_filled(plate, CornerRadius::same(2), Color32::from_black_alpha(170));
            painter.galley(plate.min + EVec2::new(3.0, 1.0), slot, pal().text_bright);
            if fit == Fit::Installed {
                painter.rect_stroke(rect.shrink(1.0), CornerRadius::same(1), Stroke::new(2.0, pal().good), egui::StrokeKind::Inside);
                painter.add(metal::lamp(rect.right_top() + EVec2::new(-8.0, 8.0), 3.0, pal().good, 1.0));
            } else if fit == Fit::Installing {
                chosen_frame(painter, rect);
            }
            let queued = u.orders.iter().filter(|o| matches!(o, Order::Enhance { index: i, remove: false } if *i == index)).count();
            if queued > 0 && fit != Fit::Installing {
                count(ui, rect.right_top() + EVec2::new(-4.0, 5.0), Align2::RIGHT_TOP, queued, 15.0);
            }
        }
        let resp = resp.on_hover_text(super::enhance::tip(game, u, ty, index));
        if resp.clicked() && matches!(fit, Fit::Free { .. } | Fit::Needs(_)) {
            // (One needing another: that one first, then it.)
            Some(EnhanceClick::Install { index, queue: ta_ui::widgets::click_modifiers(&resp, egui::PointerButton::Primary).shift })
        } else if resp.secondary_clicked() && fit == Fit::Installed {
            Some(EnhanceClick::Remove { index })
        } else {
            None
        }
    }

    /// One picture of the build menu at `rect`, on the ground where its unit goes (`domain`): its
    /// costs along the foot (lettered `lettering`), how many are queued, brass while it is being
    /// placed; the one being made fills from its foot up. A place several units share (`place`, its
    /// zones in shares of the picture) shows the unit whose zone is pointed at (the plain one, `o`,
    /// else), lit, and dots where its zones are; a click builds the unit pointed at.
    #[allow(clippy::too_many_arguments)]
    fn build_tile(&mut self, ui: &mut egui::Ui, rect: Rect, ctx: &egui::Context, vfs: &Vfs, game: &Game, builder: &UnitType, u: &Unit, o: usize, place: Option<&SharedPlace>, in_hand: &InHand, placing: Option<usize>, lettering: f32) -> Option<Picked> {
        let side = rect.width();
        let ground = |o: usize| Some(Domain::of(game.sim.types.get(o), &game.sim.data.move_classes));
        let picture = self.unit_pic(ctx, vfs, game, o, side);
        let resp = tile_button(ui, rect, ("build", o), picture, ground(o), &crate::chat::unit_label(&game.sim, o));
        let zones = place.map(Vec::as_slice).unwrap_or_default();
        let share = |p: Pos2| Pos2::new((p.x - rect.min.x) / rect.width(), (p.y - rect.min.y) / rect.height());
        let pointed = resp.hover_pos().and_then(|p| crate::hud_classic_art::zone_at(zones, share(p))).filter(|&k| game.sim.is_allowed(zones[k].0));
        let o = pointed.map_or(o, |k| zones[k].0);
        for &(unit, _) in zones {
            self.anchors.picture(unit, rect);
            // (Each one's picture drawn by the time it is pointed at.)
            let _ = self.unit_pic(ctx, vfs, game, unit, side);
        }
        let kind = game.sim.types.get(o);
        let label = crate::chat::unit_label(&game.sim, o);
        self.anchors.picture(o, rect);
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if !zones.is_empty() {
                // The unit pointed at in the picture, its zone standing out (the rest dimmed, in
                // eighths of the picture, where the zone does not take the pointer); a dot in
                // each zone.
                if let Some(k) = pointed {
                    if let Some(p) = self.unit_pic(ctx, vfs, game, o, side) {
                        p.paint_on(painter, rect, Color32::WHITE, ground(o));
                        painter.add(pic_frame(rect, true));
                    }
                    let cell = rect.size() / 8.0;
                    for row in 0..8 {
                        for col in 0..8 {
                            let r = Rect::from_min_size(rect.min + EVec2::new(col as f32 * cell.x, row as f32 * cell.y), cell);
                            if crate::hud_classic_art::zone_at(zones, share(r.center())) != Some(k) {
                                painter.rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(90));
                            }
                        }
                    }
                }
                for (k, (_, zone)) in zones.iter().enumerate() {
                    let at = Pos2::new(rect.min.x + zone.center().x * rect.width(), rect.min.y + zone.center().y * rect.height());
                    let lit = pointed == Some(k);
                    painter.circle_filled(at, if lit { 2.5 } else { 1.8 }, if lit { pal().accent_bright } else { Color32::from_white_alpha(150) });
                }
            }
            if let Some((_, frame, done)) = in_hand.making.filter(|(making, ..)| *making == o) {
                filling(ui, rect, egui::Id::new(("build filling", u.id, o)), key_of(frame, o), done);
            }
            glint(ui, rect, self.finished.shine(o, ui.input(|i| i.time)));
            cost_strip(painter, rect, kind.cost_metal.to_f32(), kind.cost_energy.to_f32(), lettering);
            if placing.is_some_and(|p| p == o || zones.iter().any(|&(u, _)| u == p)) {
                chosen_frame(painter, rect);
                painter.add(metal::lamp(rect.left_top() + EVec2::new(8.0, 8.0), 3.0, pal().good, 1.0));
            }
            if let Some(&k) = in_hand.queued.get(&o) {
                count(ui, rect.right_top() + EVec2::new(-4.0, 4.0), Align2::RIGHT_TOP, k, 18.0);
            }
        }
        // How long this builder takes on its own, resources allowing.
        let secs = if builder.worker_rate > Fx::ZERO { (kind.build_time / builder.worker_rate).to_f32() / 30.0 } else { 0.0 };
        let mut tip = vec![label];
        if !kind.def.description.trim().is_empty() {
            tip.push(td(kind.def.description.trim()).to_string());
        }
        let (metal_cost, energy_cost, time) = (format!("{:.0}", kind.cost_metal.to_f32()), format!("{:.0}", kind.cost_energy.to_f32()), format!("{:.0}", kind.build_time.to_f32()));
        tip.push(tf(
            "Metal {metal}  ·  Energy {energy}  ·  Build time {time} ({duration})",
            &[("metal", &metal_cost), ("energy", &energy_cost), ("time", &time), ("duration", &duration(secs))],
        ));
        tip.extend(unit_facts(&game.sim, kind));
        if builder.is_factory {
            tip.push(t("Click: one more  ·  Shift+click: five  ·  Right-click: fewer").to_string());
        }
        let resp = resp.on_hover_text(tip.join("\n"));
        if resp.clicked() {
            Some(Picked::Listed { id: o, secondary: false, shift: ta_ui::widgets::click_modifiers(&resp, egui::PointerButton::Primary).shift })
        } else if resp.secondary_clicked() {
            Some(Picked::Listed { id: o, secondary: true, shift: ta_ui::widgets::click_modifiers(&resp, egui::PointerButton::Secondary).shift })
        } else {
            None
        }
    }
}

/// What a click on a group does: selects it, or the next idle of it (and looks at the Commander, or
/// at any group clicked twice).
fn act_on_force(game: &mut Game, f: &Force, click: ForceClick) {
    match click {
        ForceClick::NextIdle if f.group == Group::Factories => game.select_next_idle_factory(),
        ForceClick::NextIdle => game.select_next_idle_builder(),
        ForceClick::Select | ForceClick::Look => {
            game.selection = f.ids.clone();
            if f.group == Group::Commander || click == ForceClick::Look {
                game.focus_request = middle_of(game, &f.ids);
            }
        }
    }
}

/// A picture of the build menu as a button at `rect`, on its `ground` (its name in place of one that
/// could not be drawn).
fn tile_button(ui: &mut egui::Ui, rect: Rect, salt: impl egui::AsIdSalt, picture: Option<super::UnitPic>, ground: Option<Domain>, label: &str) -> egui::Response {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(salt), |ui| match picture {
        Some(p) => pic_button_on(ui, &p, rect.size(), ground),
        None => ui.add_sized(rect.size(), egui::Button::new(RichText::new(label).size(10.0)).wrap()),
    })
    .inner
}

/// A picture's brass rim: what is being placed, or worked on.
fn chosen_frame(painter: &egui::Painter, rect: Rect) {
    painter.rect_stroke(rect.shrink(1.0), CornerRadius::same(1), Stroke::new(2.0, pal().accent_bright), egui::StrokeKind::Inside);
}

/// What a level that fills is of: the unit (`id`) and what is being made of it or by it. Another: it
/// starts afresh ([`filling`]).
pub(super) fn key_of(id: UnitId, what: usize) -> u64 {
    egui::Id::new((id, what)).value()
}

/// A picture at `rect` filling from its foot up as what it shows is made (`done` of it, 0 to 1): in
/// its own light below the level, dimmed above it, a bright line along it. `id`: whose level it is
/// (it moves smoothly between the simulation's steps); `of`: what is being made ([`key_of`]).
pub(super) fn filling(ui: &egui::Ui, rect: Rect, id: egui::Id, of: u64, done: f32) {
    let done = super::chase(ui.ctx(), id, of, done.clamp(0.0, 1.0), 0.001);
    let inside = rect.shrink(1.0);
    let level = egui::lerp(inside.bottom()..=inside.top(), done);
    let painter = ui.painter();
    painter.rect_filled(Rect::from_min_max(inside.min, Pos2::new(inside.right(), level)), 0.0, Color32::from_black_alpha(158));
    let glow = pal().good.lerp_to_gamma(Color32::WHITE, 0.25);
    let above = Rect::from_min_max(Pos2::new(inside.left(), (level - 7.0).max(inside.top())), Pos2::new(inside.right(), level));
    painter.add(metal::vgrad(above, Color32::TRANSPARENT, glow.gamma_multiply(0.34)));
    painter.hline(inside.x_range(), level.max(inside.top() + 0.75), Stroke::new(1.5, glow));
}

/// The light over a picture whose unit has just been finished, `shine` of it still to go: a bar of light
/// that crosses it, as over polished steel, in a green rim that fades (the rim alone with reduced
/// motion or flashes).
fn glint(ui: &egui::Ui, rect: Rect, shine: f32) {
    if shine <= 0.0 {
        return;
    }
    let inside = rect.shrink(1.0);
    if !ta_ui::motion::reduced(ui.ctx()) && !ta_ui::motion::reduced_flashes(ui.ctx()) {
        // (Across at an even pace in two thirds of the time, leaning.)
        let across = ((1.0 - shine) * 1.5).min(1.0);
        let (half, lean) = (inside.width() * 0.34, inside.height() * 0.3);
        let x = egui::lerp(inside.left() - half - lean..=inside.right() + half + lean, across);
        let mut light = egui::Mesh::default();
        for (from, alpha) in [(-half, 0), (0.0, 150), (half, 0)] {
            light.colored_vertex(Pos2::new(x + from + lean, inside.top()), Color32::from_white_alpha(alpha));
            light.colored_vertex(Pos2::new(x + from - lean, inside.bottom()), Color32::from_white_alpha(alpha));
        }
        for k in [0, 2] {
            light.add_triangle(k, k + 1, k + 2);
            light.add_triangle(k + 1, k + 2, k + 3);
        }
        ui.painter().with_clip_rect(inside.intersect(ui.clip_rect())).add(egui::Shape::mesh(light));
    }
    ui.painter().rect_stroke(inside, CornerRadius::same(1), Stroke::new(2.0, pal().good.gamma_multiply(shine)), egui::StrokeKind::Inside);
    ui.ctx().request_repaint();
}

/// A place in a tray with nothing in it: bare, but for the faintest edge of a cover plate.
pub(super) fn socket(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 2.0, Color32::from_white_alpha(4));
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, Color32::from_black_alpha(70)), egui::StrokeKind::Inside);
}

/// What the deck shows this frame, which its plates are as large as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Shown {
    /// How many kinds of unit are selected (0: nothing is).
    pub kinds: usize,
    /// How many columns its orders stand in (none: it takes none, a spectator's), and whether on two
    /// lines, not three (`order_block::Orders`).
    pub orders: Option<usize>,
    pub short: bool,
    /// How many pictures the fullest tab of its build menu holds (none: it builds nothing).
    pub build: Option<usize>,
    /// The groups' names are too long for a narrow screen's forces' plate ([`Hud::forces_plate`]).
    pub long_names: bool,
}

/// Where the deck's plates stand this frame: the forces' and the selection's card from the left, the
/// command plate at the right; in that the tray of its build menu, and its orders; and over it the
/// row its tabs ride in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DeckLayout {
    pub forces: Option<Rect>,
    pub card: Option<Rect>,
    pub command: Option<Rect>,
    pub build: Option<Rect>,
    pub orders: Rect,
    pub tabs: Option<Rect>,
}

/// The deck on `screen`, its plates along the foot in two wings: at the left the plate of `forces`
/// groups (none: no plate), as tall as its rows, and beside it, while something is selected, its
/// card; at the right the command plate, its orders always at its right end (on two lines, lower by
/// the third), before them the build menu as wide as its pictures.
///
/// Where the room is short the card is as wide as it is let ([`card::width`]), then the forces'
/// plate narrows ([`FORCES`]) until the card has [`card::WANTED`], and at the last the build menu
/// takes smaller pictures, or pages, until the card has its least.
pub(super) fn deck_layout(screen: Rect, forces: Option<usize>, shown: Shown) -> DeckLayout {
    let deck = deck_height(screen);
    let (left, right, foot) = (screen.left() + GAP, screen.right() - GAP, screen.bottom() - GAP);
    let plate = |x: f32, width: f32, height: f32| Rect::from_min_max(Pos2::new(x, foot - height), Pos2::new(x + width, foot));
    let orders = shown.orders.map_or(0.0, |columns| orders_width(screen, columns));
    let mut build = shown.build.filter(|_| shown.orders.is_some()).map_or(0.0, |count| BuildGrid::wanted(count, deck - 2.0 * (FRAME + TRAY)).width(count));
    let command_width = |build: f32| 2.0 * FRAME + orders + if build > 0.0 { build + FRAME } else { 0.0 };
    // What is left for the card beside forces so wide and a build menu so wide.
    let rest = |forces_wide: f32, build: f32| {
        let forces = if forces.is_some() { forces_wide + GAP } else { 0.0 };
        let command = if shown.orders.is_some() { command_width(build) + GAP } else { 0.0 };
        (right - left - forces - command).floor()
    };
    let widths = &FORCES[usize::from(screen.width() < FORCES_NARROW && !shown.long_names)..];
    let forces_wide = widths.iter().copied().find(|&wide| shown.kinds == 0 || rest(wide, build) >= card::WANTED).unwrap_or(FORCES[2]);
    if build > 0.0 && shown.kinds > 0 {
        let least = 2.0 * TRAY + COLUMNS as f32 * (TILE_MIN + CELL) + PAGER;
        build = (build - (card::LEAST - rest(forces_wide, build)).max(0.0)).max(least.min(build));
    }
    let forces = forces.map(|count| plate(left, forces_wide, forces_height(count, deck)));
    let card = (shown.kinds > 0).then(|| {
        let x = forces.map_or(left, |p| p.right() + GAP);
        plate(x, card::width(shown.kinds, deck).min(rest(forces_wide, build)), deck)
    });
    let command = shown.orders.map(|_| plate(right - command_width(build), command_width(build), if shown.short { short(deck) } else { deck }));
    let inside = command.map_or(Rect::NOTHING, |c| c.shrink(FRAME));
    DeckLayout {
        forces,
        card,
        command,
        build: command.filter(|_| build > 0.0).map(|_| Rect::from_min_size(inside.min, EVec2::new(build, inside.height()))),
        orders: Rect::from_min_max(Pos2::new(inside.right() - orders, inside.top()), inside.max),
        tabs: command.filter(|_| build > 0.0).map(|c| Rect::from_min_max(Pos2::new(c.left() + 6.0, c.top() - TABS), Pos2::new(c.right() - 6.0, c.top()))),
    }
}

/// The deck's height on `screen`: [`DECK_SHARE`] of it, between [`DECK_LEAST`] and [`DECK_MOST`]
/// (an odd number of points: two rows of pictures and the gap between them fill it).
pub(super) fn deck_height(screen: Rect) -> f32 {
    (2.0 * (screen.height() * DECK_SHARE / 2.0).round() + 1.0).clamp(DECK_LEAST, DECK_MOST)
}

/// How wide the orders are in so many `columns` on `screen`, their tray with them.
pub(super) fn orders_width(screen: Rect, columns: usize) -> f32 {
    let button = if columns > crate::orders::COLUMNS { ORDER_CROWDED } else { (screen.width() * ORDER_SHARE).floor().clamp(ORDER_LEAST, ORDER_MOST) };
    columns as f32 * (button + CELL) - CELL + 2.0 * TRAY
}

/// How tall the forces' plate is with `count` groups in a deck `deck` tall: as tall as its rows. With
/// nearly enough of them to reach the deck's height it takes that, its rows a little taller or closer,
/// to stand level with the card; with more it rises over it.
fn forces_height(count: usize, deck: f32) -> f32 {
    let of = |row: f32| 2.0 * (FRAME + TRAY) + count.max(1) as f32 * (row + 1.0) - 1.0;
    if of(FORCE_ROW.0) < deck * 0.86 { of(FORCE_ROW.0) } else { of(FORCE_ROW.1).max(deck) }
}

/// How much steel the minimap's plate keeps round its picture and the bezel on it (points).
const MAP_PAD: f32 = 3.0;
/// The minimap's bezel (see [`Hud::minimap_plate`]).
const MAP_BEZEL: f32 = 4.0;

/// The minimap's plate on `screen`, at the top right under the top bar (`bar_bottom`: its lower
/// edge): the map of shape `aspect` (its height over its width) as large as fits in a box a
/// quarter of the screen's height tall and a third as wide again, inside the steel round it.
pub(super) fn minimap_layout(screen: Rect, bar_bottom: f32, aspect: f32) -> Rect {
    let side = (screen.height() * 0.26).clamp(150.0, 320.0);
    let aspect = aspect.clamp(0.2, 5.0);
    let width = (side / aspect).min(side * 1.3).round();
    let height = (width * aspect).round();
    let frame = 2.0 * (MAP_PAD + MAP_BEZEL + 1.0);
    let size = EVec2::new(width + frame, height + frame);
    Rect::from_min_size(Pos2::new(screen.right() - GAP - size.x, bar_bottom.max(34.0) + GAP), size)
}

/// How the build menu's pictures are laid out: so many across, so big, so many rows to a page.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BuildGrid {
    columns: usize,
    tile: f32,
    rows: usize,
}

/// How large `count` pictures side by side in `room` points can be.
fn tile_in(room: f32, count: usize) -> f32 {
    ((room + CELL) / count as f32 - CELL).floor()
}

impl BuildGrid {
    /// As the menu wants to be, its tray `height` tall inside, for `count` pictures in its fullest
    /// tab: in two rows as tall as that lets them be, as many across as they need, three at the
    /// least. More than two rows of [`COLUMNS_MOST`] hold go in three rows of smaller pictures,
    /// where those are large enough and no wider together; else on pages.
    fn wanted(count: usize, height: f32) -> BuildGrid {
        let count = count.max(1);
        let (tile, small) = (tile_in(height, 2), tile_in(height, 3));
        let columns = count.div_ceil(2).max(COLUMNS);
        if columns <= COLUMNS_MOST {
            return BuildGrid { columns, tile, rows: 2 };
        }
        let most = COLUMNS_MOST as f32 * (tile + CELL);
        let columns = count.div_ceil(3);
        if small >= TILE_MIN && columns as f32 * (small + CELL) <= most {
            return BuildGrid { columns, tile: small, rows: 3 };
        }
        BuildGrid { columns: COLUMNS_MOST, tile, rows: 2 }
    }

    /// How wide its tray is for `count` pictures, with the pager beside them when they take pages.
    fn width(&self, count: usize) -> f32 {
        2.0 * TRAY + self.columns as f32 * (self.tile + CELL) - CELL + if count > self.columns * self.rows { CELL + PAGER } else { 0.0 }
    }

    /// `count` pictures in `room` (a tray's inside), in whole rows: all of them, in the two rows or the three
    /// that let them be larger; if they are too small so ([`TILE_MIN`]), a page of them at a time
    /// beside a pager, as many to a page as fit.
    fn fit(count: usize, room: EVec2) -> BuildGrid {
        let count = count.max(1);
        let grid = |columns: usize, rows: usize, across: f32| BuildGrid { columns, tile: tile_in(across, columns).min(tile_in(room.y, rows.max(2))), rows };
        let (two, three) = (grid(count.div_ceil(2).max(COLUMNS), 2, room.x), grid(count.div_ceil(3).max(COLUMNS), 3, room.x));
        let all = if three.tile > two.tile { three } else { two };
        if all.tile >= TILE_MIN {
            return all;
        }
        (1..=3)
            .flat_map(|rows| (COLUMNS..=2 * COLUMNS_MOST).map(move |columns| (columns, rows)))
            .map(|(columns, rows)| grid(columns, rows, room.x - CELL - PAGER))
            .filter(|g| g.tile >= TILE_MIN)
            .max_by(|a, b| (a.columns * a.rows).cmp(&(b.columns * b.rows)).then(a.tile.total_cmp(&b.tile)))
            .unwrap_or(BuildGrid { columns: COLUMNS, tile: TILE_MIN, rows: 1 })
    }

    /// Where the places of a page stand in `room`: from its left, the rows in the middle of it.
    fn places(&self, room: Rect) -> Vec<Rect> {
        let step = self.tile + CELL;
        let top = room.top() + ((room.height() - self.rows as f32 * step + CELL) / 2.0).floor().max(0.0);
        (0..self.columns * self.rows).map(|i| Rect::from_min_size(Pos2::new(room.left() + (i % self.columns) as f32 * step, top + (i / self.columns) as f32 * step), EVec2::splat(self.tile))).collect()
    }
}

/// The build menu's pager down `rect`: the page before, which of how many, the page after. Returns
/// -1 or 1 for a click on either, and the buttons that can be pressed (before, after).
fn pager(ui: &mut egui::Ui, rect: Rect, page: usize, pages: usize) -> (Option<i32>, Option<Rect>, Option<Rect>) {
    let side = EVec2::new(rect.width(), (rect.height() * 0.3).floor());
    let mut turn = None;
    let mut buttons = [None, None];
    for (step, r) in [(-1, Rect::from_min_size(rect.min, side)), (1, Rect::from_min_size(rect.max - side, side))] {
        let usable = if step < 0 { page > 0 } else { page + 1 < pages };
        if usable {
            buttons[usize::from(step > 0)] = Some(r);
        }
        let resp = ui.interact(r, ui.id().with(("build_pager", step)), if usable { egui::Sense::click() } else { egui::Sense::hover() });
        let hot = if usable && resp.hovered() { 1.0 } else { 0.0 };
        ui.painter().add(metal::slab(ui.ctx(), r, if usable { Slab::Steel } else { Slab::Slot }, hot, usable && resp.is_pointer_button_down_on()));
        // A chevron up for the page before, down for the one after.
        let c = r.center() + EVec2::new(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 });
        let (w, h) = (4.5, if step < 0 { -2.5 } else { 2.5 });
        let colour = if usable { Slab::Steel.text(hot) } else { pal().steel_dim };
        let chevron = vec![Pos2::new(c.x - w, c.y - h), Pos2::new(c.x, c.y + h), Pos2::new(c.x + w, c.y - h)];
        ui.painter().add(egui::Shape::line(chevron, Stroke::new(2.0, colour)));
        if usable && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
            turn = Some(step);
        }
    }
    // Which page, between them: a lamp for each, the one shown lit (past five, its number over how
    // many there are).
    let middle = rect.center();
    if pages <= 5 {
        let spacing = ((rect.height() - 2.0 * side.y - 6.0) / pages as f32).min(9.0);
        let first = middle.y - spacing * (pages - 1) as f32 / 2.0;
        for k in 0..pages {
            ui.painter().add(metal::lamp(Pos2::new(middle.x, first + spacing * k as f32), 2.3, pal().accent, if k == page { 1.0 } else { 0.0 }));
        }
    } else {
        ui.painter().text(middle - EVec2::new(0.0, 1.0), Align2::CENTER_BOTTOM, (page + 1).to_string(), strong(11.0), pal().text_bright);
        ui.painter().hline(middle.x - 5.0..=middle.x + 5.0, middle.y, Stroke::new(1.0, pal().steel_dim));
        ui.painter().text(middle + EVec2::new(0.0, 1.0), Align2::CENTER_TOP, pages.to_string(), strong(11.0), pal().steel);
    }
    (turn, buttons[0], buttons[1])
}

/// The menu the DUTY button opens: the four duties, each with what it does in a line and a lamp
/// on the one the selection is on, and under them "under my command" (none), as the radial menu's
/// ring has them (`game::duty::CHOICES`). A choice goes to the selected constructors.
pub(super) fn duty_menu(button: &egui::Response, game: &mut Game) {
    let now = game.selection_duty();
    let mut chosen: Option<Option<Duty>> = None;
    egui::Popup::menu(button).width(310.0).show(|ui| {
        ui.set_width(310.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for &(duty, glyph) in crate::game::duty::CHOICES.iter() {
            // (A little apart: the last is not a duty.)
            if duty.is_none() {
                ui.add_space(2.0);
            }
            let on = match duty {
                Some(_) => now.shared == duty,
                None => now.on_duty == 0,
            };
            if duty_row(ui, glyph, &t(crate::game::duty::choice_label(duty)), &t(crate::game::duty::choice_blurb(duty)), on).clicked() {
                chosen = Some(duty);
            }
        }
        if game.keys.has("duty") {
            ui.add_space(4.0);
            let hint = tf("Any order you give a constructor takes it off duty. {key} goes through the duties.", &[("key", &game.keys.text("duty"))]);
            ui.label(RichText::new(hint).font(body(10.5)).color(pal().steel_dim));
        }
    });
    if let Some(duty) = chosen {
        game.set_duty(duty);
    }
}

/// One choice in the duty menu: its glyph, its name and a line on what it does, with a lamp when it
/// is the one the selection is on.
fn duty_row(ui: &mut egui::Ui, glyph: crate::hud_icons::Glyph, title: &str, about: &str, on: bool) -> egui::Response {
    const LEFT: f32 = 36.0;
    let width = ui.available_width();
    let galley = ui.painter().layout(about.to_string(), body(11.0), pal().steel, width - LEFT - 26.0);
    let (rect, response) = ui.allocate_exact_size(EVec2::new(width, (26.0 + galley.size().y + 8.0).max(42.0)), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, 3.0, pal().accent_deep);
        } else if on {
            painter.rect_filled(rect, 3.0, Color32::from_white_alpha(12));
        }
        let ink = if on { pal().accent_bright } else { pal().button_text };
        crate::hud_icons::paint(painter, Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.top() + 21.0), EVec2::splat(20.0)), glyph, ink);
        painter.text(Pos2::new(rect.left() + LEFT, rect.top() + 7.0), Align2::LEFT_TOP, title, strong(12.0), if on { pal().accent_bright } else { pal().text_bright });
        painter.galley(Pos2::new(rect.left() + LEFT, rect.top() + 24.0), galley, pal().steel);
        if on {
            painter.add(metal::lamp(Pos2::new(rect.right() - 12.0, rect.top() + 14.0), 2.6, pal().good, 1.0));
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A key as a small steel button (the information page's), lettered with it.
pub(super) fn key_button(ui: &mut egui::Ui, key: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(key.to_uppercase(), strong(9.5), pal().text_bright);
    let (rect, resp) = ui.allocate_exact_size(EVec2::new(galley.size().x + 12.0, 16.0), egui::Sense::click());
    let hot = if resp.hovered() { 1.0 } else { 0.0 };
    let down = resp.is_pointer_button_down_on();
    ui.painter().add(metal::slab(ui.ctx(), rect, Slab::Steel, hot, down));
    metal::slab_text(ui.painter(), rect.center(), galley, true, Slab::Steel.text(hot), down);
    if resp.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A caption in the panel, in brass, with a seam running on to the panel's edge: the seam's place,
/// at whose end something may stand.
pub(super) fn section(ui: &mut egui::Ui, title: &str) -> Rect {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(ta_ui::widgets::caption(title).color(pal().accent));
        let (rect, _) = ui.allocate_exact_size(EVec2::new(ui.available_width(), 10.0), egui::Sense::hover());
        ui.painter().add(metal::seam(rect.x_range(), rect.center().y.round()));
        rect
    })
    .inner
}

/// A caption in `rect`, in brass at its left (see [`section`]), a seam running on from it to the end:
/// the seam's place.
pub(super) fn section_seam(ui: &egui::Ui, rect: Rect, title: &str) -> Rect {
    let words = ta_ui::widgets::galley(ui, ta_ui::widgets::caption(title).color(pal().accent));
    let (size, middle) = (words.size(), rect.center().y);
    ui.painter().galley(Pos2::new(rect.left(), middle - size.y / 2.0), words, pal().accent);
    let seam = rect.with_min_x((rect.left() + size.x + 7.0).min(rect.right()));
    if seam.width() > 7.0 {
        ui.painter().add(metal::seam(seam.x_range(), middle.round()));
    }
    seam
}

/// A five-pointed star (a rank).
pub(super) fn star(painter: &egui::Painter, c: Pos2, r: f32, fill: Color32, edge: Color32) {
    let points: Vec<Pos2> = (0..10)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            c + EVec2::new(a.cos(), a.sin()) * if i % 2 == 0 { r } else { r * 0.45 }
        })
        .collect();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, fill);
    for &p in &points {
        mesh.colored_vertex(p, fill);
    }
    for i in 0..10u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 10);
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::closed_line(points, Stroke::new(1.0, edge)));
}

/// A cost as a build picture shows it.
fn short_cost(v: f32) -> String {
    if v >= 10_000.0 { format!("{:.0}k", v / 1000.0) } else { format!("{v:.0}") }
}

/// The size the build menu's costs are lettered in, on its pictures `tile` points across: the
/// largest at which each picture's two (`costs`, metal and energy) stay apart along its foot
/// (smaller on small pictures).
fn cost_lettering(painter: &egui::Painter, costs: &[(f32, f32)], tile: f32) -> f32 {
    let band = tile - 2.0;
    let wide = |size: f32, (metal_cost, energy_cost): (f32, f32)| [short_cost(metal_cost), short_cost(energy_cost)].into_iter().map(|s| painter.layout_no_wrap(s, strong(size), Color32::WHITE).size().x).sum::<f32>();
    // (The widest pair at full size is the widest at every size.)
    let Some((_, widest)) = costs.iter().map(|&c| (wide(10.5, c), c)).max_by(|a, b| a.0.total_cmp(&b.0)) else { return 10.5 };
    let mut size = 10.5;
    while size > 8.5 && wide(size, widest) + 6.0 + 6.0 > band {
        size -= 0.5;
    }
    size
}

/// The costs along the foot of a build picture, lettered `size` ([`cost_lettering`]): metal on
/// the left, energy on the right.
fn cost_strip(painter: &egui::Painter, rect: Rect, metal_cost: f32, energy_cost: f32, size: f32) {
    let band = Rect::from_min_max(Pos2::new(rect.left() + 1.0, rect.bottom() - 15.0), Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0));
    painter.add(metal::vgrad(band, Color32::from_black_alpha(40), Color32::from_black_alpha(210)));
    let (metal_text, energy_text) = (short_cost(metal_cost), short_cost(energy_cost));
    let y = band.bottom() - 1.0;
    for (text, at, align, color) in [(metal_text, band.left() + 3.0, Align2::LEFT_BOTTOM, pal().metal_bar), (energy_text, band.right() - 3.0, Align2::RIGHT_BOTTOM, pal().energy_bar)] {
        painter.text(Pos2::new(at + 1.0, y + 1.0), align, &text, strong(size), Color32::from_black_alpha(230));
        painter.text(Pos2::new(at, y), align, &text, strong(size), color);
    }
}

/// Where to look at a group: the unit nearest its middle.
fn middle_of(game: &Game, ids: &[UnitId]) -> Option<Vec3> {
    let points: Vec<Vec3> = ids.iter().filter_map(|&id| game.sim.unit(id)).map(|u| Vec3::from_array(u.pos.to_f32())).collect();
    let mean = points.iter().copied().sum::<Vec3>() / points.len().max(1) as f32;
    points.into_iter().min_by(|a, b| a.distance_squared(mean).total_cmp(&b.distance_squared(mean)))
}

/// A share as a whole percentage, never 100 before it is done.
fn percent(v: Fx) -> String {
    format!("{:.0}", (v.to_f32() * 100.0).clamp(0.0, 100.0).floor())
}

/// What a unit is doing, in a few words, and the colour to say it in (the deck's card,
/// and Perspective's status screen).
pub(crate) fn activity(game: &Game, u: &Unit) -> (String, Color32) {
    let sim = &game.sim;
    // Another unit by name, when the player can see what it is, or saw it standing there (an enemy's
    // building out of sight, which an order goes on against).
    let known = |id: UnitId| {
        let seen = sim.unit(id).filter(|o| o.owner == u.owner || game.seen(o) == Seen::Visible).map(|o| o.type_id);
        seen.or_else(|| game.memory.type_of(id)).map(|type_id| crate::chat::unit_label(sim, type_id))
    };
    let named = |id: UnitId, text: &str, unseen: &str| known(id).map_or_else(|| t(unseen).to_string(), |name| tf(text, &[("name", &name)]));
    if !u.is_complete() {
        return (tf("Under construction: {pct}%", &[("pct", &percent(u.build_progress))]), pal().accent);
    }
    if u.carried_by.is_some() {
        return (t("Aboard a transport").to_string(), pal().text);
    }
    if u.paralyzed_until > sim.tick {
        return (t("Paralyzed").to_string(), pal().accent_bright);
    }
    if u.self_destruct_manual
        && let Some(at) = u.self_destruct_at
    {
        return (tf("Self-destructing in {secs} s", &[("secs", &at.saturating_sub(sim.tick).div_ceil(30))]), pal().bad);
    }
    let ty = sim.unit_type(u);
    // Upgrading in place (a factory's unit on its pad waits meanwhile), or installing an
    // enhancement.
    match sim.self_work_progress(u) {
        Some((ta_sim::SelfJob::Upgrade(to), done)) => {
            return (tf("Upgrading into {name}: {pct}%", &[("name", &crate::orders::upgrade_name(sim, u.type_id, to)), ("pct", &percent(done))]), pal().accent);
        }
        Some((ta_sim::SelfJob::Enhance(index), done)) => {
            return (tf("Installing {name}: {pct}%", &[("name", &super::enhance::name(ty, index)), ("pct", &percent(done))]), pal().accent);
        }
        None => {}
    }
    // (What stands on the site of the building it is to put up, reclaimed first.)
    if let Some((type_id, _)) = sim.clearing_for(u) {
        return (tf("Clearing the site for: {name}", &[("name", &crate::chat::unit_label(sim, type_id))]), pal().good);
    }
    // (A unit taking a wreck or a tree apart works on itself, as far as its build job says.)
    if u.build.is_some_and(|job| job.target == u.id) {
        return (t("Reclaiming").to_string(), pal().good);
    }
    if let Some(job) = u.build
        && let Some(target) = sim.unit(job.target)
    {
        let what = crate::chat::unit_label(sim, target.type_id);
        let pct = percent(target.build_progress);
        let text = if target.is_complete() {
            tf("Repairing: {name}", &[("name", &what)])
        } else if ty.is_factory {
            tf("Producing: {name} {pct}%", &[("name", &what), ("pct", &pct)])
        } else {
            tf("Building: {name} {pct}%", &[("name", &what), ("pct", &pct)])
        };
        return (text, pal().good);
    }
    // (A constructor on duty that is getting away from enemies says so, not just that it moves.)
    if matches!(u.orders.front(), Some(Order::Move(_))) && game.duty_status(u.id) == Some(ta_ai::DutyStatus::GettingAway) {
        return (t("Getting away from enemies").to_string(), pal().accent);
    }
    match u.orders.front() {
        Some(Order::Move(_)) => (t("Moving").to_string(), pal().text),
        Some(Order::Attack(Target::Unit(id)) | Order::ManualFire(Target::Unit(id))) => (named(*id, n("Attacking: {name}"), n("Attacking a radar contact")), FIGHTING),
        Some(Order::Attack(_) | Order::ManualFire(_)) => (t("Attacking the ground").to_string(), FIGHTING),
        Some(Order::AttackType(_)) => (t("Hunting").to_string(), FIGHTING),
        Some(Order::Fight(_)) => (t("Fighting its way forward").to_string(), FIGHTING),
        Some(Order::Patrol(_)) => (t("Patrolling").to_string(), pal().text),
        Some(Order::Guard(id)) => (named(*id, n("Guarding: {name}"), n("Guarding")), pal().text),
        Some(Order::Build { type_id, .. }) => (tf("On the way to build: {name}", &[("name", &crate::chat::unit_label(sim, *type_id))]), pal().good),
        Some(Order::Repair(id)) => (named(*id, n("Repairing: {name}"), n("Repairing")), pal().good),
        Some(Order::Reclaim(_) | Order::ReclaimUnit(_)) => (t("Reclaiming").to_string(), pal().good),
        Some(Order::Resurrect(_)) => (t("Resurrecting a wreck").to_string(), pal().good),
        Some(Order::Capture(id)) => (named(*id, n("Capturing: {name}"), n("Capturing")), FIGHTING),
        Some(Order::Load(_)) => (t("Picking a unit up").to_string(), pal().text),
        Some(Order::Unload(_)) => (t("Setting its cargo down").to_string(), pal().text),
        Some(Order::Wait(_) | Order::WaitAttacked(_)) => (t("Waiting").to_string(), pal().text),
        Some(Order::SetStates { .. } | Order::Stop) => (t("Idle").to_string(), pal().steel),
        Some(Order::Upgrade(to)) => (tf("About to upgrade into {name}", &[("name", &crate::orders::upgrade_name(sim, u.type_id, *to))]), pal().accent),
        Some(Order::Enhance { index, remove: false }) => (tf("About to install {name}", &[("name", &super::enhance::name(ty, *index))]), pal().accent),
        Some(Order::Enhance { index, remove: true }) => (tf("Taking out {name}", &[("name", &super::enhance::name(ty, *index))]), pal().accent),
        // (A view from afar: seeing there while it pays for it.)
        Some(Order::RemoteView(_)) if u.remote_view.is_some() => (t("Viewing from afar").to_string(), pal().info),
        Some(Order::RemoteView(_)) => (t("Too short of energy to view from afar").to_string(), pal().bad),
        // (A teleport: its charge, as far as it has been paid.)
        Some(Order::Teleport(_)) => match u.teleport {
            Some(charge) => (tf("Charging to teleport: {pct}%", &[("pct", &percent(charge.progress()))]), pal().info),
            None => (t("About to teleport").to_string(), pal().info),
        },
        None if ty.is_factory && !u.factory_queue.is_empty() => (t("Starting the next unit").to_string(), pal().good),
        None if ty.is_factory => (t("Idle: nothing queued").to_string(), pal().steel),
        None => match u.weapons.iter().find_map(|w| w.target) {
            Some(Target::Unit(id)) => (named(id, n("Engaging: {name}"), n("Engaging a radar contact")), FIGHTING),
            // (On duty with nothing to do: it looks again every few seconds, and says why.)
            _ if game.on_duty(u.id) => (game.duty_line(u.id).unwrap_or_else(|| t("Waiting for work").to_string()), pal().info),
            _ => (t("Idle").to_string(), pal().steel),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The screens the deck stands on, in the interface's points: a full HD one at a laptop's
    /// scaling and at 100%, a small window (or the interface at 160%), 1440p's width in an
    /// ultrawide, 4K at its own scaling, and the least the interface is laid out for.
    const SCREENS: [(f32, f32); 6] = [(1297.0, 730.0), (1920.0, 1080.0), (1067.0, 600.0), (2293.0, 960.0), (2560.0, 1440.0), (1024.0, 600.0)];

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, EVec2::new(w, h))
    }

    /// Each builder's menu opens at the economy the first time, and where it was left after that; a tab
    /// turned to with several selected is all of theirs.
    #[test]
    fn a_builders_menu_opens_at_the_economy_then_where_it_was_left() {
        let id = |slot| UnitId { slot, generation: 0 };
        let mut left = MenuTabs::default();
        let tabs = [Purpose::Economy, Purpose::Factories, Purpose::Defence];
        assert_eq!(left.of(id(1), &tabs), (Some(Purpose::Economy), false), "never opened");
        left.turned(&[id(1)], Some(Purpose::Factories), false);
        assert_eq!(left.of(id(1), &tabs), (Some(Purpose::Factories), false), "as it was left");
        assert_eq!(left.of(id(2), &tabs), (Some(Purpose::Economy), false), "another has not been opened");
        left.turned(&[id(1), id(2)], Some(Purpose::Defence), true);
        assert_eq!(left.of(id(2), &tabs), (Some(Purpose::Defence), true), "both had it turned");
        assert_eq!(left.of(id(2), &tabs[..2]), (Some(Purpose::Economy), true), "a tab no longer there");
        assert_eq!(left.of(UnitId { slot: 1, generation: 1 }, &tabs).0, Some(Purpose::Economy), "a new unit in a lost one's place");
    }

    /// The build menu is as wide as its fullest tab needs, in two rows as tall as the deck, and laid
    /// out in that width shows them all as large; past two rows of nine it goes on in three rows
    /// or on pages; narrower, its pictures are smaller, then on pages: always whole ones, inside
    /// their tray, apart.
    #[test]
    fn the_build_menu_fills_its_room_in_whole_rows() {
        for (w, h) in SCREENS {
            let height = deck_height(screen(w, h)) - 2.0 * (FRAME + TRAY);
            let full = tile_in(height, 2);
            assert!(full >= 60.0, "{w}x{h}: pictures {full} across");
            for count in 1..=60 {
                let wanted = BuildGrid::wanted(count, height);
                let room = EVec2::new(wanted.width(count) - 2.0 * TRAY, height);
                let grid = BuildGrid::fit(count, room);
                assert!(grid.columns * grid.rows >= count.min(wanted.columns * wanted.rows), "{count}: {grid:?} for {wanted:?}");
                if count <= 2 * COLUMNS_MOST {
                    assert_eq!((grid.tile, grid.rows), (full, 2), "{count} at full size");
                    assert_eq!(grid.columns, count.div_ceil(2).max(COLUMNS));
                }
                // As wide, and narrower.
                for across in [room.x, room.x * 0.8, 3.0 * TILE_MIN + 2.0 * CELL + CELL + PAGER] {
                    let room = Rect::from_min_size(Pos2::new(100.0, 50.0), EVec2::new(across, height));
                    let grid = BuildGrid::fit(count, room.size());
                    assert!(grid.tile >= TILE_MIN && grid.tile <= full && grid.columns >= COLUMNS, "{count} in {across}: {grid:?}");
                    let places = grid.places(room);
                    let beside = if count > places.len() { room.right() - CELL - PAGER } else { room.right() };
                    assert!(places.iter().all(|p| room.contains_rect(*p) && p.right() <= beside + 0.01), "{count} in {across}: {grid:?}");
                    for (i, a) in places.iter().enumerate() {
                        assert!(places[i + 1..].iter().all(|b| !a.intersects(b.shrink(0.5))), "{grid:?}");
                    }
                }
            }
        }
        // A Commander's ten, five over five; a kbot lab's seven, four over three.
        assert_eq!(BuildGrid::wanted(10, 137.0), BuildGrid { columns: 5, tile: 67.0, rows: 2 });
        assert_eq!(BuildGrid::wanted(7, 137.0).columns, 4);
        // A small window's eleven: smaller pictures, all of them still.
        assert_eq!(BuildGrid::fit(11, EVec2::new(300.0, 137.0)), BuildGrid { columns: 6, tile: 47.0, rows: 2 });
        // However short, a row.
        assert_eq!(BuildGrid::fit(11, EVec2::new(300.0, 10.0)).rows, 1);
    }

    /// The deck's plates stand along the foot of any screen, in order, apart, inside it, whatever is
    /// selected: the card beside the forces, never too narrow to read; the orders always at the
    /// same place at the right end, the build menu before them, three pictures across at the least;
    /// the tabs over it, on its plate's edge. Nothing selected: the forces alone.
    #[test]
    fn the_deck_keeps_to_the_foot_and_its_plates_stand_apart() {
        for (w, h) in SCREENS.into_iter().chain([(900.0, 600.0)]) {
            let screen = screen(w, h);
            let deck = deck_height(screen);
            for forces in [None, Some(0), Some(3), Some(7)] {
                for kinds in [1, 4, 12] {
                    for build in [None, Some(1), Some(5), Some(10), Some(14), Some(30)] {
                        for orders in [None, Some(6), Some(9)] {
                            let build = build.filter(|_| kinds == 1 && orders.is_some());
                            let d = deck_layout(screen, forces, Shown { kinds, orders, build, ..Default::default() });
                            let what = format!("{w}x{h}, forces {forces:?}, {kinds} kinds, build {build:?}, orders {orders:?}: {d:?}");
                            let plates: Vec<Rect> = [d.forces, d.card, d.command].into_iter().flatten().collect();
                            assert!(plates.iter().all(|p| screen.contains_rect(*p) && p.bottom() == h - GAP), "{what}");
                            assert!(plates.windows(2).all(|p| p[0].right() + GAP <= p[1].left() + 0.01), "{what}");
                            assert_eq!((d.forces.is_some(), d.command.is_some(), d.build.is_some()), (forces.is_some(), orders.is_some(), build.is_some()), "{what}");
                            let card = d.card.unwrap_or_else(|| panic!("no card: {what}"));
                            assert!(card.width() >= card::LEAST - 0.01 && card.height() == deck, "{what}");
                            assert_eq!(card.left(), d.forces.map_or(GAP, |f| f.right() + GAP), "{what}");
                            let Some(command) = d.command else { continue };
                            assert_eq!(command.height(), deck, "{what}");
                            // The orders at the right end, at one place whatever else is there.
                            let alone = deck_layout(screen, forces, Shown { kinds, orders, ..Default::default() });
                            assert_eq!(d.orders, alone.orders, "{what}");
                            assert!(command.shrink(FRAME - 0.01).contains_rect(d.orders), "{what}");
                            let (Some(tray), Some(tabs)) = (d.build, d.tabs) else { continue };
                            assert!(command.shrink(FRAME - 0.01).contains_rect(tray) && tray.right() + FRAME <= d.orders.left() + 0.01, "{what}");
                            assert!(BuildGrid::fit(build.unwrap(), tray.shrink(TRAY).size()).columns >= COLUMNS, "{what}");
                            assert!(tabs.bottom() == command.top() && tabs.left() > command.left() && tabs.right() < command.right(), "{what}");
                        }
                    }
                }
                let idle = deck_layout(screen, forces, Shown::default());
                assert_eq!((idle.forces.is_some(), idle.card, idle.command, idle.tabs), (forces.is_some(), None, None, None));
            }
        }
        // On a full HD screen a Commander's ten buildings stand at their full size, and the forces have
        // their names and the card more than its least beside them.
        let d = deck_layout(screen(1297.0, 730.0), Some(4), Shown { kinds: 1, orders: Some(6), build: Some(10), ..Default::default() });
        assert_eq!(d.forces.map(|f| f.width()), Some(FORCES[0]));
        assert!(d.card.unwrap().width() >= 380.0, "{d:?}");
        // The orders are no further from the corner for a mixed army's nine columns.
        let d = deck_layout(screen(1067.0, 600.0), Some(4), Shown { kinds: 1, orders: Some(6), build: Some(10), ..Default::default() });
        assert_eq!(d.forces.map(|f| f.width()), Some(FORCES[1]), "a small window's forces keep their names beside a Commander: {d:?}");
        // A language's long names have the full width in a small window where the card leaves it, a
        // Commander's build menu beside it as before.
        let small = |long_names: bool, build: Option<usize>| deck_layout(screen(1024.0, 576.0), Some(6), Shown { kinds: 1, orders: Some(6), build, long_names, ..Default::default() });
        assert_eq!([false, true].map(|long| small(long, None).forces.unwrap().width()), [FORCES[1], FORCES[0]]);
        assert_eq!(small(true, Some(11)), small(false, Some(11)));
    }

    /// What has its orders on two lines (a tower, a solar plant) has a lower command plate: at the
    /// same right end and foot, as wide, lower by the row it leaves out, and nothing else moves.
    #[test]
    fn orders_on_two_lines_take_a_lower_plate() {
        for (w, h) in SCREENS {
            let screen = screen(w, h);
            let deck = deck_height(screen);
            let of = |short: bool| deck_layout(screen, Some(4), Shown { kinds: 1, orders: Some(6), short, ..Default::default() });
            let (tall, low) = (of(false), of(true));
            let (a, b) = (tall.command.unwrap(), low.command.unwrap());
            assert_eq!((a.right_bottom(), a.width()), (b.right_bottom(), b.width()), "{w}x{h}");
            assert_eq!((b.height(), low.orders.left(), low.orders.width()), (short(deck), tall.orders.left(), tall.orders.width()));
            assert!(b.height() < deck - ORDER_LEAST && b.height() > 0.6 * deck, "{w}x{h}: {} of {deck}", b.height());
            assert_eq!((tall.forces, tall.card), (low.forces, low.card), "{w}x{h}");
        }
    }

    /// The companion screen's groups in one column or two: every one in a tray, in order, the trays
    /// apart and inside the room they take; in two columns the Commander's row across both, the rows
    /// under it as many in each to within one, every row as tall as the rest.
    #[test]
    fn the_forces_stand_in_trays() {
        for count in 1..=7usize {
            for (columns, head) in [(1, 0), (2, 0), (2, 1)] {
                for room in [EVec2::new(230.0, 60.0), EVec2::new(300.0, 150.0), EVec2::new(460.0, 400.0)] {
                    let (taken, trays) = force_trays(room, count, head, columns.min(count), 24.0);
                    let what = format!("{count} in {columns}, {head} over them, in {room:?}: {trays:?}");
                    assert_eq!(trays.iter().map(|t| t.1).sum::<usize>(), count, "{what}");
                    let all = Rect::from_min_size(Pos2::ZERO, taken);
                    assert!(taken.x == room.x && trays.iter().all(|(t, rows)| all.expand(0.01).contains_rect(*t) && *rows > 0), "{what}");
                    for (i, (a, _)) in trays.iter().enumerate() {
                        assert!(trays[i + 1..].iter().all(|(b, _)| !a.expand(2.0).intersects(*b)), "{what}");
                    }
                    let row = |(tray, rows): &(Rect, usize)| (tray.height() - 2.0 * TRAY + 1.0) / *rows as f32 - 1.0;
                    assert!(trays.iter().all(|t| (row(t) - row(&trays[0])).abs() < 0.01 && (24.0..=42.0).contains(&row(t))), "{what}");
                    if head > 0 {
                        assert_eq!((trays[0].1, trays[0].0.width()), (1, room.x), "{what}");
                    }
                    let columns: Vec<usize> = trays[head..].iter().map(|t| t.1).collect();
                    assert!(columns.iter().max().zip(columns.iter().min()).is_none_or(|(most, least)| most - least <= 1), "{what}");
                }
            }
        }
    }

    /// The deck takes a fifth of the screen, within bounds.
    #[test]
    fn the_deck_is_slim() {
        for (w, h) in SCREENS {
            let deck = deck_height(screen(w, h));
            assert!(deck <= h * 0.236 && (DECK_LEAST..=DECK_MOST).contains(&deck), "{deck} of {h}");
            assert_eq!(deck % 2.0, 1.0, "two rows of pictures and their gap fill it");
        }
    }

    /// The forces' plate is as tall as its rows: a line for the Commander alone, level with the card
    /// when its groups come near that (six of them on every screen), over it with all seven, whose
    /// rows are still tall enough.
    #[test]
    fn the_forces_plate_is_as_tall_as_its_rows() {
        for (w, h) in SCREENS {
            let deck = deck_height(screen(w, h));
            let tall: Vec<f32> = (0..=7).map(|n| forces_height(n, deck)).collect();
            assert_eq!(tall[0], tall[1], "a line that says there are none left");
            assert_eq!(tall[1], 2.0 * (FRAME + TRAY) + FORCE_ROW.0);
            assert_eq!(tall[6], deck, "six groups");
            assert!(tall.windows(2).all(|t| t[0] <= t[1]), "{tall:?}");
            for n in 1..=7 {
                let row = (tall[n] - 2.0 * (FRAME + TRAY) + 1.0) / n as f32 - 1.0;
                assert!((FORCE_ROW.1..=FORCE_ROW.0 + 6.0).contains(&row), "{n} groups in a deck of {deck}: rows of {row}");
            }
            assert!(tall.iter().all(|&t| t == deck || t < deck * 0.87 || t > deck), "never a little short of the card: {tall:?}");
        }
    }

    /// The orders' plate is no wider in a small window than the hand needs, and holds a mixed army's
    /// nine columns.
    #[test]
    fn the_orders_keep_their_size() {
        for (w, h) in SCREENS {
            let screen = screen(w, h);
            assert!((235.0..=290.0).contains(&orders_width(screen, 6)), "{}", orders_width(screen, 6));
            assert!(orders_width(screen, 9) <= 300.0);
        }
    }

    /// A trend kept from the middle of a battle (the companion screen opened late) starts from the
    /// battle's records: the last three minutes of income, a second at a time on the line between
    /// two records, and no spending (it was not recorded) until its own readings come.
    #[test]
    fn a_trend_opened_mid_battle_starts_from_the_records() {
        let record = |tick: u64, metal: i64| ta_sim::StatSample { tick, metal_income: Fx::from_int(metal), energy_income: Fx::from_int(metal * 10), ..Default::default() };
        let history: Vec<ta_sim::StatSample> = (0..=16).map(|k| record(900 * k, 2 * k as i64)).collect();
        let mut trend = EconomyTrend::default();
        assert!(trend.is_empty());
        trend.seed(&history, 0, 8 * 60 * 30);
        assert!(!trend.is_empty());
        let (readings, span) = trend.readings();
        assert_eq!(span, HISTORY as f32, "three minutes of them");
        // Halfway between the records at 7:00 (28) and 7:30 (30): 29.
        let (_, at) = readings.iter().find(|(t, _)| (*t - 135.0).abs() < 0.01).copied().unwrap();
        assert!((at[0] - 29.0).abs() < 0.01 && (at[2] - 290.0).abs() < 0.1, "{at:?}");
        assert!(at[1].is_nan() && at[3].is_nan(), "no spending was recorded");
        // Nothing recorded yet (the first seconds of a battle): nothing to start from.
        let mut early = EconomyTrend::default();
        early.seed(&[], 0, 300);
        assert!(early.is_empty());
    }

    /// The minimap stands at the top right, under the top bar, in the window, clear of the deck
    /// (and of the middle of the screen: no more than the screen's third of its width), whatever
    /// the shape of the map.
    #[test]
    fn the_minimap_stands_at_the_top_right_clear_of_the_deck() {
        for (w, h) in [(1297.0, 730.0), (1067.0, 600.0), (2560.0, 1440.0), (900.0, 600.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(w, h));
            for aspect in [1.0, 0.5, 2.0, 0.25, 4.0] {
                let m = minimap_layout(screen, 36.0, aspect);
                assert!(screen.contains_rect(m), "{m:?} out of {screen:?}");
                assert_eq!(m.right(), w - GAP, "at the right edge");
                assert!(m.top() >= 36.0 + GAP - 0.01, "under the top bar: {m:?}");
                let deck = Rect::from_min_size(Pos2::new(0.0, h - GAP - deck_height(screen)), EVec2::new(w, deck_height(screen)));
                assert!(m.bottom() < deck.top(), "{w}x{h}, shape {aspect}: {m:?} over the deck");
                assert!(m.width() <= w / 3.0, "{m:?}");
                // The picture keeps the map's shape (to a point's rounding).
                let frame = 2.0 * (MAP_PAD + MAP_BEZEL + 1.0);
                let shape = (m.height() - frame) / (m.width() - frame);
                assert!((shape - aspect.clamp(0.2, 5.0)).abs() < 0.02 * aspect.max(1.0) + 0.02, "{shape} for {aspect}");
            }
        }
        // A window short of the top bar's size's laid out as if it were the top bar's least.
        let screen = Rect::from_min_size(Pos2::ZERO, EVec2::new(1297.0, 730.0));
        assert_eq!(minimap_layout(screen, 0.0, 1.0).top(), 34.0 + GAP);
    }
}
