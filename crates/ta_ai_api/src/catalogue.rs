//! What never changes in a battle: its unit types, weapon types and feature definitions, as a
//! computer player reads them (the simulation's `UnitTypes`, `WeaponTypes` and `GameData`, with
//! the fields the computer players use, under the same names). Made once for a battle and
//! borrowed by every [`crate::Battle`] after.

use ta_fixed::{Fx, FxVec3};

use crate::{CategorySet, Locomotion, MoveSpec, Trajectory};

/// Weapon slots a unit has (`ta_data::unit::MAX_WEAPONS`).
pub const MAX_WEAPONS: usize = 8;
/// The class of the strategic missiles: nukes (`ta_data::STRATEGIC_CLASS`).
pub const STRATEGIC_CLASS: u32 = 1;
/// The most missiles a silo keeps (`ta_sim::combat::MAX_STOCKPILE`).
pub const MAX_STOCKPILE: u32 = 10;

/// The battle's unchanging tables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalogue {
    pub types: UnitTypes,
    pub weapon_types: WeaponTypes,
    pub data: GameData,
    pub map_keys: MapKeys,
}

/// The map's own keys for the battle, as its file (`maps/<name>.ota`) writes them, each key in
/// lower case: its header's (`[GlobalHeader]`: `planet`, `tidalstrength`...) and those of the
/// schema the battle is played by (`[Schema 0]` in a skirmish and a multiplayer battle:
/// `aiprofile`, `computermetal`, `meteorweapon`...), in the file's order, their subsections (the
/// start positions, a mission's units) left out. Every player has the same map, and may read them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapKeys {
    pub header: Vec<(String, String)>,
    pub schema: Vec<(String, String)>,
}

impl MapKeys {
    /// A key's value: the schema's, else the header's (the key's case ignored; of a key written
    /// twice, the last, as TA reads it).
    pub fn get(&self, key: &str) -> Option<&str> {
        fn last<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
            pairs.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
        }
        last(&self.schema, key).or_else(|| last(&self.header, key))
    }

    /// The profile the map names for its computer players (`aiprofile`: `DEFAULT`, `SeaBattle`...),
    /// if it names one.
    pub fn ai_profile(&self) -> Option<&str> {
        self.get("aiprofile").map(str::trim).filter(|p| !p.is_empty())
    }

    /// The profile's file, as the game's files are named (`ai/seabattle.txt`), for
    /// `Battle::read_ai_file`.
    pub fn ai_profile_file(&self) -> Option<String> {
        self.ai_profile().map(|p| format!("ai/{}.txt", p.to_ascii_lowercase()))
    }
}

/// The unit types, by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnitTypes {
    pub types: Vec<UnitType>,
}

impl UnitTypes {
    pub fn get(&self, id: usize) -> &UnitType {
        &self.types[id]
    }

    /// Whether `t` is a factory that makes units that move: not a building whose menu holds only
    /// its own upgrade module (a mod's geothermal plant or tower), which is no factory to the
    /// player (its idle factories) nor to the computer players.
    pub fn makes_units(&self, t: &UnitType) -> bool {
        t.makes_units
    }

    /// The types a unit of type `from` becomes upgraded in place, step by step (`upgrades_to`,
    /// then what that upgrades to...), in order: Supreme Commander's tech 1 factory its tech 2 and
    /// then its tech 3. None for TA's own units.
    pub fn upgrade_chain(&self, from: usize) -> Vec<usize> {
        self.types.get(from).map_or_else(Vec::new, |t| t.upgrade_chain.clone())
    }
}

/// A unit type (the simulation's `UnitType`, the fields the computer players read).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitType {
    pub id: usize,
    pub name: String,
    pub def: UnitDef,
    pub locomotion: Locomotion,
    pub footprint: (u32, u32),
    /// Collision radius in pixels.
    pub radius: Fx,
    pub max_health: Fx,
    /// Pixels per tick.
    pub max_speed: Fx,
    /// Naval model depth below its surface movement anchor (WaterLine).
    pub waterline: Fx,
    pub build_time: Fx,
    pub cost_metal: Fx,
    pub cost_energy: Fx,
    /// Build points added per tick.
    pub worker_rate: Fx,
    /// Work done on a build a tick (raw 16.16).
    pub work_rate: u64,
    pub build_distance: Fx,
    pub sight: Fx,
    pub radar: Fx,
    /// Its weapons by slot.
    pub weapons: [Option<usize>; MAX_WEAPONS],
    /// It builds missiles to launch.
    pub stockpile: bool,
    // Economy, all per tick.
    pub energy_make: Fx,
    pub metal_make: Fx,
    pub energy_use: Fx,
    pub extracts_metal: Fx,
    pub makes_metal: Fx,
    pub energy_storage: Fx,
    pub metal_storage: Fx,
    pub wind_generator: Fx,
    pub tidal_generator: Fx,
    /// What it offers a player to build, in menu order.
    pub build_options: Vec<usize>,
    /// Everything it can build: its menu, then what the computer players' lists add to it.
    pub ai_build_options: Vec<usize>,
    pub is_builder: bool,
    pub is_factory: bool,
    /// Must be built over a geothermal vent.
    pub needs_geo: bool,
    /// Its `Category` tokens and its `BadTargetCategory` tokens.
    pub category_mask: CategorySet,
    pub bad_target_mask: CategorySet,
    /// Gunships: aircraft that hover at range while attacking.
    pub hover_attack: bool,
    /// Transports: how many units fit and the largest footprint they take.
    pub transport_capacity: u32,
    pub transport_size: u32,
    /// An air transport's slots (none: it carries as TA's do), and the class of slot it takes as a
    /// passenger of one.
    pub transport_slots: Vec<Slot>,
    pub transport_class: u32,
    /// A factory that moves, and one of those that builds only standing.
    pub mobile_factory: bool,
    pub build_standing: bool,
    /// The type it becomes when upgraded in place, if any.
    pub upgrades_to: Option<usize>,
    /// What it may install on itself.
    pub enhancements: Vec<Enhancement>,
    /// What it gives the buildings of its player beside it, and its size class for what it takes
    /// of them (0: none).
    pub adjacency: Vec<AdjacencyBonus>,
    pub adjacency_size: u32,
    pub abilities: Abilities,
    /// How it moves over the ground (`MoveSpec::for_type` with the game's movement classes).
    pub move_spec: MoveSpec,
    /// Whether it is a factory that makes units that move ([`UnitTypes::makes_units`]).
    pub makes_units: bool,
    /// What it becomes upgraded in place, step by step ([`UnitTypes::upgrade_chain`]).
    pub upgrade_chain: Vec<usize>,
}

impl UnitType {
    /// Whether it can carry a unit of type `other`.
    pub fn can_carry(&self, other: &UnitType) -> bool {
        self.transport_capacity > 0
            && matches!(other.locomotion, Locomotion::Ground | Locomotion::Hover)
            && (self.transport_size == 0 || other.footprint.0.max(other.footprint.1) <= self.transport_size.max(1).saturating_mul(2))
            && (self.transport_slots.is_empty() || self.transport_slots.iter().any(|s| s.class >= other.transport_class))
    }

    /// Whether this transport has slots (`TransportSlots`): it carries a unit in each.
    pub fn has_slots(&self) -> bool {
        !self.transport_slots.is_empty()
    }

    /// Whether passengers of these classes, taken aboard in this order, all find a slot (a
    /// transport without slots: no more of them than it carries).
    pub fn fits(&self, classes: &[u32]) -> bool {
        slots_fit(&self.transport_slots, self.transport_capacity, classes)
    }

    /// Fixed-wing combat aircraft: they attack in passes and can't hover over a target.
    pub fn is_plane(&self) -> bool {
        self.locomotion == Locomotion::Air && !self.hover_attack && self.weapons.iter().any(|w| w.is_some())
    }
}

/// One of an air transport's slots, compiled: the model piece its passenger hangs from, its class,
/// the piece's place at rest (in the model, its heading 0), and the slots that may not be held with
/// it (the larger slots it is under, and the smaller under it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub piece: usize,
    pub class: u32,
    pub rest: FxVec3,
    pub overlaps: Vec<u8>,
}

/// The slot a passenger of `class` takes, with `taken` held: the first free one of its class in
/// the list's order, else of the smallest larger class with one free. None: no room.
pub fn slot_for(slots: &[Slot], taken: &[u8], class: u32) -> Option<u8> {
    let free = |k: usize| !taken.contains(&(k as u8)) && slots[k].overlaps.iter().all(|o| !taken.contains(o));
    (0..slots.len()).filter(|&k| slots[k].class >= class && free(k)).min_by_key(|&k| (slots[k].class, k)).map(|k| k as u8)
}

/// Whether passengers of these classes, taken aboard in this order, all find a slot of `slots` (a
/// transport without slots: no more of them than its `capacity`).
pub fn slots_fit(slots: &[Slot], capacity: u32, classes: &[u32]) -> bool {
    if slots.is_empty() {
        return classes.len() as u32 <= capacity;
    }
    let mut taken: Vec<u8> = Vec::with_capacity(classes.len());
    for &class in classes {
        let Some(s) = slot_for(slots, &taken, class) else { return false };
        taken.push(s);
    }
    true
}

/// A unit type's definition as its file gives it (`ta_data::UnitDef`, the fields the computer
/// players read).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnitDef {
    pub is_commander: bool,
    pub can_reclaim: bool,
    pub kamikaze: bool,
    pub floater: bool,
    pub min_water_depth: f64,
    pub category: String,
    pub enhancements: Vec<EnhancementDef>,
}

/// An enhancement as its file gives it (`ta_data::EnhancementDef`: its id and the name players see).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnhancementDef {
    pub id: String,
    pub name: String,
}

/// One of a unit type's enhancements, compiled (the simulation's `Enhancement`).
#[derive(Clone, Debug, PartialEq)]
pub struct Enhancement {
    pub slot: u8,
    /// The one it needs installed first (an index of the type's), if any.
    pub prerequisite: Option<u16>,
    pub cost_metal: Fx,
    pub cost_energy: Fx,
    pub build_work: u64,
    pub max_health: Fx,
    /// Hit points a second it mends.
    pub heal_rate: Fx,
    pub work_rate: u64,
    pub worker_rate: Fx,
    pub sight: Fx,
    pub radar: Fx,
    pub sonar: Fx,
    /// Units added to its menu (and what its computer player may build).
    pub build_options: Vec<usize>,
    /// The weapon each slot fires while it is installed (none: as it was).
    pub weapons: [Option<usize>; MAX_WEAPONS],
    pub stockpile: bool,
    pub abilities: Abilities,
    /// What it makes and takes a tick while installed.
    pub metal_make: Fx,
    pub energy_make: Fx,
    pub upkeep: Fx,
}

/// A unit type's abilities beyond TA's (the simulation's `Abilities`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abilities {
    pub toggle: Option<Toggle>,
    pub radar_jam: i64,
    pub sonar_jam: i64,
    pub radar_field: i64,
    pub sonar_field: i64,
    pub remote_view: Option<RemoteView>,
    pub aura: Option<Aura>,
    pub shield: Option<Shield>,
}

/// A weapon toggle: each slot while it is on (none: the unit's own; `Some(None)`: empty; else that
/// weapon), whether one of those builds missiles, and its unit's speed's share while it is on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toggle {
    pub weapons: [Option<Option<usize>>; MAX_WEAPONS],
    pub stockpile: bool,
    pub speed: Option<Fx>,
}

impl Toggle {
    /// The slots of a unit whose own (or enhanced) slots are `slots`, with this toggle on.
    pub fn apply(&self, slots: &mut [Option<usize>; MAX_WEAPONS]) {
        for (slot, w) in slots.iter_mut().zip(&self.weapons) {
            if let Some(w) = w {
                *slot = *w;
            }
        }
    }
}

/// Remote viewing: its reach (px) and the energy it takes a tick while it views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoteView {
    pub radius: Fx,
    pub energy: Fx,
}

/// A regeneration aura: it mends its side's other finished units within `radius` by `rate` hit
/// points a second, or by `share` of their most health a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aura {
    pub radius: Fx,
    pub rate: Fx,
    pub share: Fx,
}

/// A shield: its hit points, what it regains, its bubble's dome (a radius of none: a personal
/// shield) and its upkeep a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shield {
    pub health: Fx,
    pub regen: Fx,
    pub regen_delay: u64,
    pub recharge: u64,
    pub radius: Fx,
    pub height: Fx,
    pub energy: Fx,
}

impl Shield {
    /// Whether it is a bubble (else a personal shield).
    #[inline]
    pub fn bubble(&self) -> bool {
        self.radius > Fx::ZERO
    }
}

/// What adjacency changes in a building beside the one giving it (`ta_data::AdjacencyAffect`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdjacencyAffect {
    BuildEnergy,
    BuildMetal,
    EnergyUse,
    EnergyPerShot,
    ReloadTime,
    EnergyMake,
    MetalMake,
}

/// How many figures adjacency changes.
pub const ADJACENCY_AFFECTS: usize = AdjacencyAffect::ALL.len();

impl AdjacencyAffect {
    pub const ALL: [AdjacencyAffect; 7] = [
        AdjacencyAffect::BuildEnergy,
        AdjacencyAffect::BuildMetal,
        AdjacencyAffect::EnergyUse,
        AdjacencyAffect::EnergyPerShot,
        AdjacencyAffect::ReloadTime,
        AdjacencyAffect::EnergyMake,
        AdjacencyAffect::MetalMake,
    ];

    /// Its place in a list of the figures ([`AdjacencyAffect::ALL`]'s order).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// One bonus a building gives the buildings beside it: what it changes in them, the share it adds
/// (16.16), the size class of those that take it (0: any) and the `Category` tokens they must have.
#[derive(Clone, Debug, PartialEq)]
pub struct AdjacencyBonus {
    pub affect: AdjacencyAffect,
    pub add: Fx,
    pub size: u32,
    pub category: Option<CategorySet>,
}

/// The weapon types, by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeaponTypes {
    pub types: Vec<WeaponType>,
}

impl WeaponTypes {
    pub fn get(&self, id: usize) -> &WeaponType {
        &self.types[id]
    }
}

/// A weapon type (the simulation's `WeaponType`, the fields the computer players read).
#[derive(Clone, Debug, PartialEq)]
pub struct WeaponType {
    pub id: usize,
    pub name: String,
    pub range: Fx,
    pub reload_ticks: u32,
    pub velocity: Fx,
    pub aoe_radius: Fx,
    pub edge_effectiveness: Fx,
    pub default_damage: Fx,
    pub burst: u32,
    pub burst_ticks: u32,
    pub trajectory: Trajectory,
    pub energy_per_shot: Fx,
    pub metal_per_shot: Fx,
    pub to_air: bool,
    pub hits_air: bool,
    pub hits_ground: bool,
    pub water: bool,
    pub torpedo: bool,
    pub command_fire: bool,
    pub vlaunch: bool,
    pub paralyzer: bool,
    pub line_of_sight: bool,
    pub min_range: Fx,
    pub def: WeaponDef,
    /// [`WeaponType::interceptor_coverage`] and [`WeaponType::nuclear_launch`], as the simulation
    /// works them out.
    pub coverage: Fx,
    pub nuclear: bool,
}

impl WeaponType {
    /// Protected radius of an anti-missile weapon (none for one that shoots nothing down).
    pub fn interceptor_coverage(&self) -> Fx {
        self.coverage
    }

    /// Whether its missiles are strategic ones launched from a stock: a nuke.
    pub fn nuclear_launch(&self) -> bool {
        self.nuclear
    }
}

/// A weapon as its file gives it (`ta_data::WeaponDef`, the fields the computer players read).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeaponDef {
    pub name: String,
    pub stockpile: bool,
    pub command_fire: bool,
    pub interceptor: bool,
    pub targetable: bool,
    pub fire_submersed: bool,
    /// What [`WeaponDef::interceptor_classes`] and [`WeaponDef::targetable_classes`] give.
    pub intercepts: u32,
    pub targetable_by: u32,
}

impl WeaponDef {
    /// The classes of missiles it shoots down (0: none, not an interceptor).
    pub fn interceptor_classes(&self) -> u32 {
        self.intercepts
    }

    /// The classes of interceptors that may shoot it down (0: none, not targetable).
    pub fn targetable_classes(&self) -> u32 {
        self.targetable_by
    }
}

/// The game's data the computer players read besides the types: the map features' definitions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameData {
    pub features: Vec<FeatureDef>,
}

/// A map feature's definition (`ta_data::FeatureDef`, the fields the computer players read).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeatureDef {
    pub name: String,
    pub footprint_x: u32,
    pub footprint_z: u32,
    pub blocking: bool,
    pub indestructible: bool,
    pub reclaimable: bool,
    pub auto_reclaimable: bool,
    pub metal: f64,
    pub energy: f64,
    pub geothermal: bool,
    /// What [`FeatureDef::is_metal_deposit`] gives.
    pub metal_deposit: bool,
}

impl FeatureDef {
    /// Whether it is a metal deposit (a patch of ore to build an extractor on).
    pub fn is_metal_deposit(&self) -> bool {
        self.metal_deposit
    }
}

