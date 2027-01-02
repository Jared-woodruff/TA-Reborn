//! Simulation-ready unit types, compiled once from [`ta_data::GameData`] into fixed-point
//! values in per-tick units, together with each type's piece hierarchy and COB program.

use std::sync::Arc;

use rustc_hash::FxHashMap;
use ta_data::unit::{MAX_WEAPONS, WeaponFunction};
use ta_data::{AdjacencyAffect, GameData, UnitDef};
use ta_formats::cob::CobScript;
use ta_formats::model3do::Model3do;

use crate::cob::{CobProgram, TICKS_PER_SECOND};
use crate::fixed::{Fx, FxVec3};

pub use ta_ai_api::{CategorySet, Locomotion, Trajectory};

/// A model piece: parent link and rest offset in world orientation (3DO z flipped).
#[derive(Clone, Debug)]
pub struct PieceDef {
    pub name: String,
    pub parent: Option<usize>,
    pub offset: FxVec3,
    /// Highest local vertex, for the surface of an authored landing pad.
    pub top: Fx,
}

#[derive(Clone, Debug, Default)]
pub struct ModelDef {
    pub pieces: Vec<PieceDef>,
    /// Highest point of the rest pose above the model origin.
    pub height: Fx,
    /// How far the rest pose reaches from the model origin across the ground (its barrels and
    /// all): the room a unit takes in a formation.
    pub reach: Fx,
    /// The faces of each piece that has any, as drawn: what shots at a building meet. (Buildings'
    /// alone: [`ModelDef::with_shells`].)
    pub shells: Vec<PieceShell>,
    /// The farthest any of them comes from the model's origin, however its script turns its pieces.
    pub bound: Fx,
}

/// A piece's faces as drawn (its ground selection plate aside), from the piece's own origin.
#[derive(Clone, Debug)]
pub struct PieceShell {
    pub piece: usize,
    /// The faces, those near one another together.
    pub faces: Vec<[FxVec3; 3]>,
    /// The boxes round them: the first round them all, and after each that holds more than a few
    /// those of its two halves. (A shot is tried against the few faces in its way: a building
    /// made from Forged Alliance's has thousands.)
    pub boxes: Vec<ShellBox>,
}

/// A box round some of a [`PieceShell`]'s faces: its least corner and its greatest.
#[derive(Clone, Debug)]
pub struct ShellBox {
    pub low: FxVec3,
    pub high: FxVec3,
    /// The faces in it, where no smaller boxes after it hold them.
    pub faces: std::ops::Range<usize>,
    /// The box to go on with past it and all it holds.
    pub next: usize,
}

/// How far (px) a building's script may move its pieces out from where they stand at rest.
pub(crate) const WALLS_MOVE: i64 = 32;

impl PieceShell {
    pub(crate) fn new(piece: usize, mut faces: Vec<[FxVec3; 3]>) -> PieceShell {
        let mut boxes = Vec::new();
        box_in(&mut faces, 0, &mut boxes);
        PieceShell { piece, faces, boxes }
    }
}

/// Adds to `boxes` the box round `faces` (the shell's from `first` on), then those of its halves.
fn box_in(faces: &mut [[FxVec3; 3]], first: usize, boxes: &mut Vec<ShellBox>) {
    const FEW: usize = 8;
    let Some(&start) = faces.iter().flatten().next() else { return };
    let (low, high) = faces.iter().flatten().fold((start, start), |(l, h), v| (FxVec3::new(l.x.min(v.x), l.y.min(v.y), l.z.min(v.z)), FxVec3::new(h.x.max(v.x), h.y.max(v.y), h.z.max(v.z))));
    let at = boxes.len();
    let held = if faces.len() <= FEW { first..first + faces.len() } else { 0..0 };
    boxes.push(ShellBox { low, high, faces: held, next: 0 });
    if faces.len() > FEW {
        // (Across its longest side.)
        let (size, half) = (high - low, faces.len() / 2);
        let across = |v: &FxVec3| if size.x >= size.y.max(size.z) { v.x } else if size.z >= size.y { v.z } else { v.y };
        faces.select_nth_unstable_by_key(half, |f| across(&f[0]) + across(&f[1]) + across(&f[2]));
        let (near, far) = faces.split_at_mut(half);
        box_in(near, first, boxes);
        box_in(far, first + half, boxes);
    }
    boxes[at].next = boxes.len();
}

impl ModelDef {
    pub fn from_3do(m: &Model3do) -> ModelDef {
        let pieces: Vec<PieceDef> = m
            .pieces
            .iter()
            .map(|p| PieceDef {
                name: p.name.clone(),
                parent: p.parent,
                offset: FxVec3::new(Fx(p.offset[0] as i64), Fx(p.offset[1] as i64), Fx(-(p.offset[2] as i64))),
                top: Fx(p.vertices.iter().map(|v| v[1] as i64).max().unwrap_or(0)),
            })
            .collect();
        let mut rest: Vec<(i64, i64, i64)> = Vec::with_capacity(pieces.len());
        let mut height = 0i64;
        let mut reach = 0i128;
        for (i, p) in pieces.iter().enumerate() {
            let base = p.parent.map_or((0, 0, 0), |q| rest[q]);
            let at = (base.0 + p.offset.x.0, base.1 + p.offset.y.0, base.2 + p.offset.z.0);
            rest.push(at);
            for v in &m.pieces[i].vertices {
                height = height.max(at.1 + v[1] as i64);
                let (x, z) = ((at.0 + v[0] as i64) as i128, (at.2 - v[2] as i64) as i128);
                reach = reach.max(x * x + z * z);
            }
        }
        ModelDef { pieces, height: Fx(height), reach: Fx(crate::fixed::isqrt_u128(reach as u128) as i64), ..Default::default() }
    }

    /// Whether it stands on legs, by its pieces' names: TA's walkers and its mods' name them so (`lleg`,
    /// `rfoot`, `lthigh`; TA: Escalation's Courier `Leg1-0`).
    pub fn on_legs(&self) -> bool {
        self.pieces.iter().any(|p| {
            let name = p.name.to_ascii_lowercase();
            ["leg", "foot", "thigh"].iter().any(|part| name.contains(part))
        })
    }

    /// With the faces of `m`, the model it was made from: a building's, which shots meet where they are.
    pub fn with_shells(mut self, m: &Model3do) -> ModelDef {
        let mut arms: Vec<Fx> = Vec::with_capacity(self.pieces.len());
        for (i, (p, piece)) in self.pieces.iter().zip(&m.pieces).enumerate() {
            let arm = p.parent.map_or(Fx::ZERO, |q| arms[q]) + p.offset.length();
            arms.push(arm);
            let at = |v: &u16| piece.vertices.get(*v as usize).map(|v| FxVec3::new(Fx(v[0] as i64), Fx(v[1] as i64), Fx(-(v[2] as i64))));
            let mut faces = Vec::new();
            for (_, face) in piece.primitives.iter().enumerate().filter(|&(k, p)| Some(k) != piece.selection_primitive && p.indices.len() >= 3) {
                let Some(corners) = face.indices.iter().map(at).collect::<Option<Vec<_>>>() else { continue };
                faces.extend(corners[1..].windows(2).map(|w| [corners[0], w[0], w[1]]));
            }
            if let Some(farthest) = faces.iter().flatten().map(|v| v.length()).max() {
                self.bound = self.bound.max(arm + farthest);
                self.shells.push(PieceShell::new(i, faces));
            }
        }
        self
    }

    pub fn piece_index(&self, name: &str) -> Option<usize> {
        self.pieces.iter().position(|p| p.name.eq_ignore_ascii_case(name))
    }
}

/// Which of TA's engine calls a unit's script answers (looked up once per type).
#[derive(Clone, Copy, Debug, Default)]
pub struct Callins {
    /// Extractors (the arm spins with the extraction rate) and wind generators.
    pub set_speed: bool,
    /// Wind generators: they turn to face the wind.
    pub set_direction: bool,
    /// Told the longest weapon reload once, after `Create` (turrets time their rest by it).
    pub set_max_reload_time: bool,
    /// Aircraft: `MoveRate0`..`MoveRate3` as their speed changes (wings, jets, rolls).
    pub move_rate: [bool; 4],
    /// Rocked by the recoil of their own shots (tanks, floating turrets).
    pub rock_unit: bool,
    /// Told what they move over (land, shallows, deep water): amphibians swim, hovercraft
    /// and seaplanes throw wakes.
    pub set_sfx_occupy: bool,
    pub target_cleared: bool,
    /// Builders: the piece the nano spray leaves from (factories alternate between two).
    pub query_nano_piece: bool,
    /// Told an enhancement installed or removed (`SetEnhancement(index, on)`: TA Reborn's own, for
    /// the parts it shows).
    pub set_enhancement: bool,
    /// Told its weapon toggle switched on or off (`SetToggle(on)`: TA Reborn's own).
    pub set_toggle: bool,
    /// The names its script gives its weapons' functions, by slot and [`WeaponFunction`]: TA's
    /// (`AimPrimary`) or Spring's (`AimWeapon1`), whichever it defines (TA's where neither).
    pub weapon_functions: [[&'static str; 4]; MAX_WEAPONS],
}

impl Callins {
    fn of(script: Option<&CobProgram>) -> Callins {
        let has = |name: &str| script.is_some_and(|s| s.function(name).is_some());
        let weapon = |f: WeaponFunction, slot: usize| {
            let [ta, numbered] = f.names(slot);
            if !has(ta) && has(numbered) { numbered } else { ta }
        };
        Callins {
            weapon_functions: std::array::from_fn(|slot| WeaponFunction::ALL.map(|f| weapon(f, slot))),
            set_speed: has("SetSpeed"),
            set_direction: has("SetDirection"),
            set_max_reload_time: has("SetMaxReloadTime"),
            move_rate: std::array::from_fn(|i| has(&format!("MoveRate{i}"))),
            rock_unit: has("RockUnit"),
            set_sfx_occupy: has("SetSFXoccupy"),
            target_cleared: has("TargetCleared"),
            query_nano_piece: has("QueryNanoPiece"),
            set_enhancement: has("SetEnhancement"),
            set_toggle: has("SetToggle"),
        }
    }
}

/// A unit's target tags (`BadTargetCategory`, its weapons' and `NoChaseCategory`) as TA's files
/// give them, but for one slip: the Battle Tactics anti-air hovercraft, the Arm's Swatter (ARMAH)
/// and the Core's Slinger (CORAH), carry the ground hovercraft's, VTOL, so that by TA's rule
/// they would never take on an aircraft of their own accord and would turn their anti-air
/// missiles on tanks. They are read as every other anti-air unit's, NOTAIR. (A mod that has put
/// them right keeps its own.)
fn target_tags<'a>(u: &UnitDef, tags: &'a str) -> &'a str {
    let anti_air_hovercraft = u.name.eq_ignore_ascii_case("ARMAH") || u.name.eq_ignore_ascii_case("CORAH");
    if anti_air_hovercraft && tags.trim().eq_ignore_ascii_case("VTOL") { "NOTAIR" } else { tags }
}

#[derive(Clone, Debug)]
pub struct UnitType {
    pub id: usize,
    pub name: String,
    pub def: UnitDef,
    pub model: Arc<ModelDef>,
    pub script: Option<Arc<CobProgram>>,
    pub callins: Callins,
    /// Model piece index → COB piece index (for animation lookups).
    pub model_to_cob: Vec<Option<usize>>,
    pub locomotion: Locomotion,
    pub move_class: Option<usize>,
    pub footprint: (u32, u32),
    /// Collision radius in pixels (half the footprint diagonal-ish).
    pub radius: Fx,
    pub max_health: Fx,
    /// Pixels per tick.
    pub max_speed: Fx,
    /// Pixels per tick².
    pub acceleration: Fx,
    pub brake: Fx,
    /// Angle units per tick.
    pub turn_rate: i32,
    pub cruise_alt: Fx,
    /// How far under the surface a submarine runs, whose place is kept at the surface ([`dives_to`]);
    /// 0 for whatever rides on the surface, whose `WaterLine` is its draft alone.
    pub waterline: Fx,
    /// A ship that goes ashore: its movement class lets it onto ground above the sea
    /// ([`goes_ashore`]). It goes on the land as it goes on the water: at its height
    /// ([`UnitType::surface`]), and tilted with it.
    pub goes_ashore: bool,
    /// One of TA's underwater buildings, standing on the sea bed (`UnitDef::stands_on_sea_bed`):
    /// wholly under the water wherever the water covers its base (`Sim::submerged_at`).
    pub on_sea_bed: bool,
    pub build_time: Fx,
    /// The work it takes to build one: its build time in worker-time ticks (`BuildTime` × 30,
    /// raw 16.16), which builders do [`UnitType::work_rate`] of a tick. Whole numbers, so
    /// progress is exact for any build time.
    pub build_work: u64,
    pub cost_metal: Fx,
    pub cost_energy: Fx,
    /// Build points added per tick.
    pub worker_rate: Fx,
    /// Work done on a build (repair, reclaim, resurrection, capture) a tick: `WorkerTime` (raw
    /// 16.16), as [`UnitType::build_work`] counts it.
    pub work_rate: u64,
    pub build_distance: Fx,
    pub sight: Fx,
    pub radar: Fx,
    /// Its weapons by slot (TA's units fill the first three at most), but for those that never fire
    /// ([`UnitType::unaimed`]).
    pub weapons: [Option<usize>; MAX_WEAPONS],
    /// Weapons its file names that never fire: they need its script to aim them, and it has no function
    /// for that ([`ta_data::WeaponDef::needs_aim`]). Mods give them to what is unarmed so that it may be sent
    /// along with an attack: an attack order it has nothing to fire at brings it as near as they reach
    /// (`Sim::comes_along_to`). TA: Escalation's scouts, radars, jammers and flak (`NULL_WEAPON`), Total
    /// Mayhem's too.
    pub unaimed: Vec<usize>,
    /// Its first weapon is a command to its script and no gun: it harms nothing, no unit fires it of
    /// its own accord (`commandfire`, `interceptor`), and the unit takes attack orders (`CanAttack`).
    /// An attack order is for that weapon alone and over once the script has answered it; the unit's
    /// guns go on choosing for themselves. Total Mayhem's multi-lifters take aboard what stands round
    /// the place (as they fire it), TA: Escalation's Galactic Gates link with the gate there (as they
    /// aim it: an interceptor by its file, which never fires).
    pub script_weapon: bool,
    /// A transport that loads and unloads by its script alone, as its fire orders say: 0 takes aboard
    /// whoever stands round it, 1 sets them down, 2 neither ([`CobProgram::loads_by_fire_orders`]: TA:
    /// Escalation's; `sim/ferry.rs`).
    pub loads_by_fire_orders: bool,
    /// Its script takes units aboard itself ([`CobProgram::takes_units_on`]).
    pub script_takes_units_on: bool,
    /// It builds missiles to launch (a `stockpile` weapon: nuclear silos, anti-missile
    /// defences).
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
    /// What it offers a player to build, in menu order (`UnitDef::build_options`).
    pub build_options: Vec<usize>,
    /// Everything it can build: its menu, then what the computer players' lists add to it (the
    /// 3.1 patch's `[CANBUILD]`, `UnitDef::ai_build_options`: mods' units for their AI alone).
    /// What a build order may name, and what the computer players build.
    pub ai_build_options: Vec<usize>,
    /// Whether a player can field it: it is a side's Commander, or something that leads to builds it
    /// (`fieldable`). Not so a campaign's own: the Galactic Gates.
    pub fieldable: bool,
    /// Per footprint cell, whether the building blocks movement with its yard closed.
    pub blocking_cells: Vec<bool>,
    /// Blocking cells while the script has opened its yard (c/i cells swap).
    pub open_yard_cells: Vec<bool>,
    pub is_builder: bool,
    pub is_factory: bool,
    /// Must be built over a geothermal vent (G cells in the yard map).
    pub needs_geo: bool,
    /// The unit's `Category` tokens and its `BadTargetCategory` tokens, as sets over every
    /// token in the game data.
    pub category_mask: CategorySet,
    pub bad_target_mask: CategorySet,
    /// What each weapon never picks as a target on its own (TA's bad targets: an attack order
    /// still names them): its `wpri_`, `wsec_` or `wspe_badTargetCategory`, else the unit's
    /// `BadTargetCategory`. TA's anti-air units list NOTAIR (fighters never strafe, AA K-bots
    /// never shoot tanks), its other armed units VTOL, the cruisers' depth charges NOTSUB. (Empty
    /// for a weapon whose bad targets are every unit a player can field that it could hit:
    /// `lift_bad_targets_of_everything`.)
    pub weapon_bad_masks: [CategorySet; MAX_WEAPONS],
    /// Whether each weapon's bad targets are its own (`wpri_`, `wsec_`, `wspe_badTargetCategory`,
    /// or a mod's `BadTargetCategory<n>`), not the unit's `BadTargetCategory`: TA's files give a
    /// weapon its own where its role is not the unit's (a laser boat's, a tank's, a missile
    /// ship's or a bomber's anti-air missiles or laser, `NOTAIR`; a destroyer's or cruiser's depth
    /// charges, `NOTSUB`). Such a weapon past the first keeps to its own targets on an attack
    /// order naming one of them (`Sim::keeps_to_own_targets`).
    pub own_bad_targets: [bool; MAX_WEAPONS],
    /// The only units each weapon takes on, of its own accord or by order (`OnlyTargetCategory<n>`):
    /// none, any (TA's own). A weapon with some never fires on the ground or on a unit of none of
    /// them, nor on one where it cannot hit it (an anti-air gun on an aircraft landed):
    /// [`crate::Sim::only_allows`].
    pub weapon_only_masks: [Option<CategorySet>; MAX_WEAPONS],
    /// Each weapon's arc (`FiringArc<n>`, and `SlavedToBody<n>`): none, all round (TA's own).
    pub weapon_arcs: [Option<WeaponArc>; MAX_WEAPONS],
    /// What it never goes after (`NoChaseCategory`: TA's ground units list VTOL).
    pub no_chase_mask: CategorySet,
    /// Gunships: aircraft that hover at range while attacking.
    pub hover_attack: bool,
    /// Transports: how many units fit (air transports carry one, but those with slots: as many
    /// of the smallest class as their slots take at once) and the largest footprint they take.
    pub transport_capacity: u32,
    pub transport_size: u32,
    /// An air transport's slots (`TransportSlots`, compiled: `sim/transport.rs`), and the class of
    /// slot it takes as a passenger of one (`TransportClass`).
    pub transport_slots: Vec<crate::sim::transport::Slot>,
    pub transport_class: u32,
    /// Its teleport (`CanTeleport`, compiled: `sim/teleport.rs`); an enhancement may give one.
    pub teleport: Option<crate::sim::teleport::Teleport>,
    /// Its drones (`[DRONES]`, compiled: `sim/drones.rs`); an enhancement may give more.
    pub drones: Vec<crate::sim::drones::DroneSpec>,
    /// What comes out of it as it is destroyed (`[DEATHSPAWN]`, compiled: `sim/spawns.rs`).
    pub death_spawn: Vec<crate::sim::spawns::SpawnSpec>,
    /// How many of it a factory's order makes, which count as one (`SquadSize`: `sim/squads.rs`; 1 for
    /// every unit of TA's, and for what cannot move).
    pub squad: u32,
    /// The units of its side that say so too pass through each other where either moves (`LooseOrder=1`).
    pub loose: bool,
    /// How far its course swings to either side of its way as it goes (`Weave`, in angle units; 0: it
    /// goes straight), and how far on in its swing each tick takes it.
    pub weave: i32,
    pub weave_rate: i32,
    /// It raises a wreck by going into it (`RaisesWrecks`: `sim/raise.rs`).
    pub raises: Option<crate::sim::raise::RaiseSpec>,
    /// A factory that moves (`MobileFactory=1`: `sim/mobile_factory.rs`), and the piece of its model
    /// it builds at (`BuildPiece`; its first piece where none is given or its model has not that).
    pub mobile_factory: bool,
    pub build_piece: Option<usize>,
    /// The ways shots leave the model pieces its file names them for (`[LAUNCHDIRECTIONS]`,
    /// [`ta_data::LaunchDirectionDef`]): a piece and a unit vector in the unit's frame as it stands
    /// at heading 0 with its script's turns none, which `combat.rs`'s `fire` turns as the piece is
    /// turned. None for TA's units, whose shots leave at their targets.
    pub launch_directions: Vec<(usize, FxVec3)>,
    /// A factory that moves that builds only standing (`BuildStanding=1`, Supreme Commander's):
    /// its unit waits on it while it goes, and one that walks or drives builds nothing on the sea
    /// bed (`sim/mobile_factory.rs`).
    pub build_standing: bool,
    /// A builder whose nano-lathe works only on what it has a clear line to over the ground
    /// (`BuildLineOfSight=1`, Supreme Commander's): `Sim::build_line_clear`.
    pub build_line_of_sight: bool,
    /// Its speed's share on land and in the water (`LandSpeedMultiplier`, `WaterSpeedMultiplier`;
    /// one, its whole speed, where none is given): `Sim::top_speed`.
    pub land_speed: Fx,
    pub water_speed: Fx,
    /// A big walker (see [`big_walker`]): it stands level whatever the ground under it, as
    /// TA's `Upright=1` units do ([`UnitType::level`]).
    pub big_walker: bool,
    /// It stands upright, as TA's kbots do (see [`stands_upright`]).
    pub stands_upright: bool,
    /// It mends itself (TA's `HealTime`, its Commanders' 27): the ticks it takes to regain
    /// [`HEAL_POINTS`] hit points, `HealTime` seconds; 0, it doesn't (`Sim::heal_units`).
    pub heal_ticks: u64,
    /// The type it becomes when upgraded in place (`UnitDef::upgrades_to`: Supreme Commander's
    /// factories, extractors, radars), if one of that name is in the game (never itself).
    pub upgrades_to: Option<usize>,
    /// What it may install on itself (`UnitDef::enhancements`, in their order), compiled.
    pub enhancements: Vec<Enhancement>,
    /// The slots they take, by name, in the order first named (an [`Enhancement::slot`] indexes it).
    pub enhancement_slots: Vec<String>,
    /// A factory's ways out (`UnitDef::exits`, in their order), compiled: none, its units drive
    /// out of its front, as TA's do.
    pub exits: Vec<Exit>,
    /// The way it faces while a factory with ways out builds it, whichever way it leaves by
    /// (`UnitDef::build_heading`, angle units from the pad's heading): none, it faces its way.
    pub build_heading: Option<i32>,
    /// What it gives the buildings of its player beside it (`UnitDef::adjacency`: Supreme
    /// Commander's adjacency), compiled; those of an affect not played left out. None of TA's.
    pub adjacency: Vec<AdjacencyBonus>,
    /// Its size class for what it takes of them (`AdjacencySize`; 0: none).
    pub adjacency_size: u32,
    /// TA Reborn's abilities, compiled (docs/MODDING.md, "Abilities"; played by `sim/toggle.rs`,
    /// `sim/remote_view.rs`, `sim/aura.rs` and the vision grid): its weapon toggle, jamming and
    /// stealth fields, remote viewing and regeneration aura. None of them on TA's units but
    /// jamming (`RadarDistanceJam`, `SonarDistanceJam`).
    pub abilities: Abilities,
}

/// A unit type's abilities beyond TA's (`UnitDef`'s keys: docs/MODDING.md), compiled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abilities {
    /// Its weapon toggle (`[TOGGLE]`): each slot while it is on.
    pub toggle: Option<Toggle>,
    /// TA's jamming and TA Reborn's stealth fields, whole pixels as the vision grid stamps them
    /// (`RadarDistanceJam`, `SonarDistanceJam`, `RadarStealthField`, `SonarStealthField`).
    pub radar_jam: i64,
    pub sonar_jam: i64,
    pub radar_field: i64,
    pub sonar_field: i64,
    /// Remote viewing: its reach (px) and the energy it takes a tick while it views.
    pub remote_view: Option<RemoteView>,
    /// Its regeneration aura.
    pub aura: Option<Aura>,
    /// Its shield, a personal one or a bubble (`sim/shield.rs`).
    pub shield: Option<Shield>,
}

/// A shield (`ta_data::ShieldDef`: `ShieldHealth` and the other shield keys), compiled: its hit
/// points, what it regains a tick from so long after a hit, how long a collapse keeps it down, a
/// bubble's dome (none: a personal shield) and its upkeep (`sim/shield.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shield {
    pub health: Fx,
    /// Hit points a tick it regains while up, from `regen_delay` ticks after its last hit.
    pub regen: Fx,
    pub regen_delay: u64,
    /// Ticks a collapse keeps it down before it comes back whole (one at least).
    pub recharge: u64,
    /// A bubble's radius across and height over the unit (px); a radius of none, a personal shield.
    pub radius: Fx,
    pub height: Fx,
    /// Energy a tick it takes while switched on.
    pub energy: Fx,
}

impl Shield {
    /// The shield `def` gives, if it is one (it has hit points).
    pub fn of(def: Option<&ta_data::ShieldDef>) -> Option<Shield> {
        let def = def.filter(|d| d.works())?;
        // (Seconds as whole ticks; mods' outlandish numbers held to a day.)
        let ticks = |seconds: f64| (seconds.clamp(0.0, 86_400.0) * TICKS_PER_SECOND as f64).round() as u64;
        let px = |v: f64| Fx::from_f64(v.clamp(0.0, 1.0e6));
        let radius = if def.is_bubble() { px(def.radius) } else { Fx::ZERO };
        Some(Shield {
            health: Fx::from_f64(def.health.min(1.0e12)),
            regen: per_tick(def.regen.min(1.0e12)),
            regen_delay: ticks(def.regen_delay),
            recharge: ticks(def.recharge_time).max(1),
            radius,
            height: if radius > Fx::ZERO { px(def.dome_height()).max(Fx::ONE) } else { Fx::ZERO },
            energy: per_tick(def.energy_use.min(1.0e12)),
        })
    }

    /// Whether it is a bubble (else a personal shield).
    #[inline]
    pub fn bubble(&self) -> bool {
        self.radius > Fx::ZERO
    }

    /// The stronger of two (the one of the more hit points; a bubble of equals, the wider).
    pub fn stronger(a: Option<Shield>, b: Option<Shield>) -> Option<Shield> {
        match (a, b) {
            (Some(a), Some(b)) => Some(if (b.health, b.radius) > (a.health, a.radius) { b } else { a }),
            (a, b) => a.or(b),
        }
    }
}

/// A weapon toggle (`ta_data::ToggleDef`), compiled: each slot while it is on (none: the unit's
/// own; `Some(None)`: empty; else that weapon), whether one of those builds missiles, and its
/// unit's speed's share while it is on (none: its whole speed; `Sim::top_speed`).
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

/// Remote viewing (`RemoteViewRadius`, `RemoteViewEnergy`), compiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoteView {
    pub radius: Fx,
    /// Energy a tick while it views.
    pub energy: Fx,
}

/// A regeneration aura (`RegenAuraRadius`, `RegenAuraRate`, `RegenAuraShare`), compiled: it mends
/// its side's other finished units within `radius` by `rate` hit points a second, or by `share` of
/// their most health a second (no more than `rate` where both are given).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aura {
    pub radius: Fx,
    pub rate: Fx,
    pub share: Fx,
}

impl Aura {
    fn of(radius: f64, rate: f64, share: f64) -> Option<Aura> {
        (radius > 0.0 && (rate > 0.0 || share > 0.0)).then(|| Aura { radius: Fx::from_f64(radius), rate: Fx::from_f64(rate), share: Fx::from_f64(share) })
    }

    /// What it mends a second on a unit of `most` health: its rate, or its share of `most` (up to
    /// the rate, where both are given).
    pub fn mends(&self, most: Fx) -> Fx {
        match (self.share > Fx::ZERO, self.rate > Fx::ZERO) {
            (true, true) => (most * self.share).min(self.rate),
            (true, false) => most * self.share,
            _ => self.rate,
        }
    }

    /// The stronger of two (the one mending more on a unit of `most`), the wider of equals.
    pub fn stronger(a: Option<Aura>, b: Option<Aura>, most: Fx) -> Option<Aura> {
        match (a, b) {
            (Some(a), Some(b)) => Some(if (b.mends(most), b.radius) > (a.mends(most), a.radius) { b } else { a }),
            (a, b) => a.or(b),
        }
    }
}

impl Abilities {
    fn of(u: &UnitDef, data: &GameData) -> Abilities {
        let toggle = u.toggle.as_ref().map(|t| {
            let weapons: [Option<Option<usize>>; MAX_WEAPONS] = std::array::from_fn(|k| match t.weapons[k].as_deref() {
                None => None,
                Some("") => Some(None),
                // (A name no weapon has changes nothing: the mod check tells it.)
                Some(name) => data.weapon_id(name).map(Some),
            });
            let stockpile = weapons.iter().flatten().flatten().any(|&w| data.weapons[w].stockpile);
            Toggle { weapons, stockpile, speed: t.speed.map(speed_share) }
        });
        Abilities {
            toggle: toggle.filter(|t| t.weapons.iter().any(Option::is_some) || t.speed.is_some()),
            radar_jam: field_px(u.radar_jam),
            sonar_jam: field_px(u.sonar_jam),
            radar_field: field_px(u.radar_stealth_field),
            sonar_field: field_px(u.sonar_stealth_field),
            remote_view: (u.remote_view_radius > 0.0).then(|| RemoteView { radius: Fx::from_f64(u.remote_view_radius), energy: per_tick(u.remote_view_energy) }),
            aura: Aura::of(u.regen_aura_radius, u.regen_aura_rate, u.regen_aura_share),
            shield: Shield::of(u.shield.as_ref()),
        }
    }
}

/// A share of a unit's speed (`LandSpeedMultiplier`, `WaterSpeedMultiplier`, a toggle's
/// `SpeedMultiplier`), held to 0..16 (a mod's outlandish number stays a speed).
fn speed_share(share: f64) -> Fx {
    Fx::from_f64(share.clamp(0.0, 16.0))
}

/// A jamming or stealth field's radius as the vision grid stamps it: whole pixels, as TA's jamming
/// always was (`as i64` of its file's number), a mod's outlandish number held to a million, far
/// wider than any map (the grid's sums then stay in range).
fn field_px(radius: f64) -> i64 {
    radius.clamp(0.0, 1.0e6) as i64
}

/// One of a factory's ways out (`ta_data::ExitDef`), compiled: where it leads (pixels from the
/// factory's middle, at its heading 0), the heading a unit made for it takes beside the pad's, and
/// its ramp (pixels along the way from the pad: the pad's height kept to the first, the ground
/// reached at the second).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit {
    pub to: FxVec3,
    pub heading: i32,
    pub ramp: (Fx, Fx),
}

impl Exit {
    fn of(e: &ta_data::ExitDef) -> Exit {
        let px = |v: f64| Fx::from_f64(v.clamp(-1.0e6, 1.0e6));
        Exit { to: FxVec3::new(px(e.x), Fx::ZERO, px(e.z)), heading: heading_of_degrees(e.heading), ramp: (px(e.ramp.0.max(0.0)), px(e.ramp.1.max(e.ramp.0).max(0.0))) }
    }
}

/// A weapon's arc (`UnitDef::weapon_arcs`, `UnitDef::weapon_slaved`), in angle units: it fires
/// at what lies within `spread` either side of `centre` (from the unit's front, towards +x), as
/// seen from where it aims from: the heading its aim script is given. One slaved to the body turns
/// its unit, standing, to bring its target round (`Sim::face_to_fire`, [`WeaponArc::turn_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponArc {
    pub centre: i32,
    pub spread: i32,
    pub slaved: bool,
    /// How near its front a unit slaved to it turns to bring its target, either side
    /// (`UnitDef::weapon_slaved_range`); none given, into the arc.
    pub turn_within: Option<i32>,
}

/// How far inside its weapon's arc (and the range it keeps to) a unit turning to fire brings its
/// target (angle units, 2°), where they leave room for it: the target drifting a little does not
/// turn it again at once, nor stand it on the arc's very end.
const TURN_MARGIN: i32 = 364;

impl WeaponArc {
    /// The arc of a unit file's `FiringArc<n>=<heading> <spread>` (degrees), its unit turning for
    /// it if `slaved`, to bring its target as near its front as `turn_within` (degrees) where given.
    fn of(heading: f64, spread: f64, slaved: bool, turn_within: Option<f64>) -> WeaponArc {
        let units = |degrees: f64| ((degrees.clamp(0.0, 180.0) * 65536.0 / 360.0).round() as i32).min(i16::MAX as i32);
        WeaponArc { centre: heading_of_degrees(heading), spread: units(spread), slaved, turn_within: turn_within.map(units) }
    }

    /// Whether a target at `heading` from the unit's front (angle units) lies within it.
    pub fn holds(&self, heading: i32) -> bool {
        crate::fixed::wrap_angle(heading - self.centre).abs() <= self.spread
    }

    /// How a unit slaved to it turns for a target at `heading` from its front: not at all once it
    /// has come round, the target in the arc and as near its front as `turn_within` says (where
    /// the arc reaches so near), `TURN_MARGIN` inside both where they leave room; else to bring the
    /// target to the heading from its front given, the nearest that is so.
    pub fn turn_for(&self, heading: i32) -> Option<i32> {
        let wrap = crate::fixed::wrap_angle;
        // (How near its front it turns to bring its target, where the arc reaches so near.)
        let within = self.turn_within.filter(|&r| wrap(self.centre).abs() - self.spread <= r);
        let fits = |h: i32, margin: i32| wrap(h - self.centre).abs() <= self.spread - margin && within.is_none_or(|r| wrap(h).abs() <= r - margin);
        // The nearest of those that fit is an end of the arc or of the range, if not its middle or
        // the front.
        let ends = |margin: i32| {
            let (arc, front) = (self.spread - margin, within.map(|r| r - margin));
            [self.centre - arc, self.centre + arc, self.centre].into_iter().chain(front.into_iter().flat_map(|r| [-r, r, 0])).map(wrap).filter(move |&g| fits(g, margin))
        };
        let margin = if ends(TURN_MARGIN).next().is_some() { TURN_MARGIN } else { 0 };
        if fits(heading, margin) {
            return None;
        }
        ends(margin).min_by_key(|&g| wrap(heading - g).abs()).or(Some(self.centre))
    }
}

/// A heading in degrees as a unit file gives it (0 the front, 90 towards +x), in angle units.
fn heading_of_degrees(degrees: f64) -> i32 {
    crate::fixed::wrap_angle(((degrees.clamp(-1.0e6, 1.0e6) * 65536.0 / 360.0).round() as i64).rem_euclid(65536) as i32)
}

/// One bonus a building gives the buildings beside it (`ta_data::AdjacencyDef`), compiled: what it
/// changes in them, the share it adds (16.16), and which take it (`sim/adjacency.rs`).
#[derive(Clone, Debug, PartialEq)]
pub struct AdjacencyBonus {
    pub affect: AdjacencyAffect,
    pub add: Fx,
    /// The size class of those that take it (0: any).
    pub size: u32,
    /// The `Category` tokens a building that takes it must have, every one; none where one of
    /// them no unit's `Category` names (or past what a [`CategorySet`] holds): nothing takes it.
    pub category: Option<CategorySet>,
}

/// One of a unit type's enhancements (`ta_data::EnhancementDef`, its `def` beside it in the unit
/// type's), compiled: its slot, prerequisite, price and work, and what it adds to the unit while
/// installed (`crate::unit::Boost` sums them).
#[derive(Clone, Debug)]
pub struct Enhancement {
    pub slot: u8,
    /// The one it needs installed first (an index of the type's), if any it names is there.
    pub prerequisite: Option<u16>,
    pub cost_metal: Fx,
    pub cost_energy: Fx,
    /// The work it takes, as a unit's build work: `BuildTime` in worker-time ticks (raw 16.16).
    pub build_work: u64,
    pub max_health: Fx,
    /// Hit points a second it mends.
    pub heal_rate: Fx,
    /// Build power added: work a tick (raw 16.16), and points a tick.
    pub work_rate: u64,
    pub worker_rate: Fx,
    pub sight: Fx,
    pub radar: Fx,
    pub sonar: Fx,
    /// Units added to its menu (and what its computer player may build).
    pub build_options: Vec<usize>,
    /// The weapon each slot fires while it is installed (none: as it was).
    pub weapons: [Option<usize>; MAX_WEAPONS],
    /// One of those weapons builds missiles to launch.
    pub stockpile: bool,
    /// It lets the unit cloak: energy a second cloaked, a second cloaked on the move, and how
    /// near an enemy sees through it.
    pub cloak: Option<(Fx, Fx, Fx)>,
    pub stealth: bool,
    /// What TA Reborn's abilities it gives (its jamming, fields, remote viewing and aura: the
    /// widest and strongest of the unit's and its enhancements' count; no toggle).
    pub abilities: Abilities,
    /// What it makes and takes a tick while installed (its upkeep paid whatever the unit's switch).
    pub metal_make: Fx,
    pub energy_make: Fx,
    pub upkeep: Fx,
    /// A teleport it gives the unit (`CanTeleport`: `sim/teleport.rs`).
    pub teleport: Option<crate::sim::teleport::Teleport>,
    /// The drones it gives the unit (`[DRONES]`: `sim/drones.rs`), beside its own.
    pub drones: Vec<crate::sim::drones::DroneSpec>,
}

/// A type's enhancements compiled (with the names of the slots they take).
fn compile_enhancements(u: &UnitDef, data: &GameData) -> (Vec<Enhancement>, Vec<String>) {
    let mut slots: Vec<String> = Vec::new();
    let out = u
        .enhancements
        .iter()
        .map(|e| {
            let slot = match slots.iter().position(|s| s.eq_ignore_ascii_case(&e.slot)) {
                Some(k) => k,
                None => {
                    slots.push(e.slot.clone());
                    slots.len() - 1
                }
            };
            let weapons: [Option<usize>; MAX_WEAPONS] = std::array::from_fn(|k| e.weapons[k].as_deref().and_then(|w| data.weapon_id(w)));
            let build_time = Fx::from_f64(e.build_time.max(1.0));
            Enhancement {
                slot: slot.min(u8::MAX as usize) as u8,
                prerequisite: (!e.prerequisite.is_empty()).then(|| u.enhancements.iter().position(|o| o.id.eq_ignore_ascii_case(&e.prerequisite))).flatten().map(|i| i as u16),
                cost_metal: Fx::from_f64(e.build_cost_metal),
                cost_energy: Fx::from_f64(e.build_cost_energy),
                build_work: (build_time.0.max(1) as u64).saturating_mul(TICKS_PER_SECOND as u64),
                max_health: Fx::from_f64(e.max_damage),
                heal_rate: Fx::from_f64(e.heal_rate),
                work_rate: Fx::from_f64(e.worker_time).0.max(0) as u64,
                worker_rate: per_tick(e.worker_time),
                sight: Fx::from_f64(e.sight_distance),
                radar: Fx::from_f64(e.radar_distance),
                sonar: Fx::from_f64(e.sonar_distance),
                build_options: e.build_options.iter().filter_map(|b| data.unit_id(b)).collect(),
                weapons,
                stockpile: weapons.iter().flatten().any(|&w| data.weapons[w].stockpile),
                cloak: e.cloaks().then(|| (Fx::from_f64(e.cloak_cost), Fx::from_f64(e.cloak_cost_moving.max(e.cloak_cost)), Fx::from_f64(e.min_cloak_distance.max(8.0)))),
                stealth: e.stealth,
                abilities: Abilities {
                    toggle: None,
                    radar_jam: field_px(e.radar_jam),
                    sonar_jam: field_px(e.sonar_jam),
                    radar_field: field_px(e.radar_stealth_field),
                    sonar_field: field_px(e.sonar_stealth_field),
                    remote_view: (e.remote_view_radius > 0.0).then(|| RemoteView { radius: Fx::from_f64(e.remote_view_radius), energy: per_tick(e.remote_view_energy) }),
                    aura: Aura::of(e.regen_aura_radius, e.regen_aura_rate, e.regen_aura_share),
                    shield: Shield::of(e.shield.as_ref()),
                },
                metal_make: per_tick(e.metal_make),
                energy_make: per_tick(e.energy_make),
                upkeep: per_tick(e.energy_use),
                teleport: e.teleport.as_ref().map(crate::sim::teleport::Teleport::of),
                // (Its drones: compiled with the unit's model, `UnitTypes::compile`.)
                drones: Vec::new(),
            }
        })
        .collect();
    (out, slots)
}

/// What a unit that mends itself regains every `HealTime` seconds (its [`UnitType::heal_ticks`]):
/// TA's Commander, with `HealTime=27`, was measured mending 100 hit points in 27 seconds.
pub const HEAL_POINTS: Fx = Fx::from_int(100);

/// Whether a unit that moves is a ship, which lives in the water: its own file or its movement class
/// asks for some depth of it (`MinWaterDepth`), or it floats (`Floater`) and its class says how far it
/// goes over the sea ([`goes_ashore`]), or nothing says where it goes: no class, and no `MaxWaterDepth`
/// of its own.
///
/// A floater whose movement class has no `MinWaterDepth` is no ship. TA's own floaters are all ships, on
/// classes that ask for 3 or 15 px of water; the mods' amphibians float too, on the classes of TA's
/// amphibious tanks, and their makers say what for: "Floater=1; allows for fast movement under water"
/// (TA: Escalation's notes). They drive on land and along the sea bed. Read by their own files alone,
/// which leave their depths to the class, TA: Escalation's Triton, Croc, Gimp, Ark and Courier and
/// Total Mayhem's Mammoth and amphibious construction subs were ships that never came ashore.
fn is_ship(u: &UnitDef, class: Option<&ta_data::MoveClass>) -> bool {
    u.min_water_depth > 0.0
        || match class {
            Some(c) => c.min_water_depth > 0.0 || u.floater && c.min_water_depth > ta_data::MoveClass::ANY_DEPTH,
            None => u.floater && u.max_water_depth <= 0.0,
        }
}

/// How deep under the surface a ship `height` px tall runs (px): a submarine does, and what rides on the
/// surface none.
///
/// What floats (`Floater`) rides on the surface, its `WaterLine` no more than its draft: TA's Sea
/// Serpents, `NOTSUB` by their category, say 3 and Total Mayhem's capital ships 1. (Unless its whole height
/// is under it.) A ship that does not float is a submarine, every one of TA's and the mods'. It runs as deep
/// as its `WaterLine` says; one that says none goes along the sea bed in TA, as its amphibians do and its
/// underwater buildings stand there (Total Mayhem's, all that fight), and here as deep as the water it asks
/// for and wholly under it, or on the sea bed where that is less deep ([`UnitType::surface`]). So does one
/// that floats `Upright`, the mods' way to say along the sea bed ([`is_ship`]), and asks for water all the
/// same: Total Mayhem's capital submarines.
pub(crate) fn dives_to(u: &UnitDef, class: Option<&ta_data::MoveClass>, height: f64) -> f64 {
    if u.floater && !u.upright && (u.water_line <= 0.0 || u.water_line < height) {
        0.0
    } else if u.water_line > 0.0 {
        u.water_line
    } else {
        u.min_water_depth.max(class.map_or(0.0, |c| c.min_water_depth)).max(height + 4.0)
    }
}

/// Whether a ship that rides on the surface (no submarine: [`dives_to`]) goes ashore: its movement class
/// gives a `MinWaterDepth` under 0, the height over the sea it still goes to.
/// TA's ships all need water. TA: Escalation's Monitor and Rancor ("walks on low terrain") and
/// Inferno have a class that goes to -40, and 15 in their own files: a unit goes by its class, as
/// everywhere, where it has one.
fn goes_ashore(class: Option<&ta_data::MoveClass>) -> bool {
    class.is_some_and(|c| c.min_water_depth < 0.0 && c.min_water_depth > ta_data::MoveClass::ANY_DEPTH)
}

/// How deep a ship gone ashore ([`UnitType::goes_ashore`]) stands in the ground (px).
///
/// The walking ships' scripts tell land from water by asking whether the ground is higher than the
/// ship itself (`GROUND_HEIGHT` at its base, over that base's `PIECE_Y`): they stand up on their legs
/// where it is. So TA must keep whatever floats at the height of the sea, over land too, for on the
/// ground itself, where TA Reborn puts it, the two heights are the same: such a ship stood up, and lay
/// down again whenever it stopped. Two px are as far as the ground can fall, on the steepest beach the
/// ships' classes climb (16 px a cell each way), from where one stands to the whole px its script asks
/// about.
pub const KEEL_ASHORE: Fx = Fx::from_int(2);

/// Walkers at least this tall (px: the highest point of their model at rest) are big walkers.
/// TA's own walkers that the ground tilts (those without `Upright=1`) are 32 px tall at most
/// (the Eraser; the Sumo 30, the Fido 28), TA's Krogoth 68 (upright); the mods' giants that the
/// ground tilted are 63 to 136 px tall (TA: Enhanced's SpiderBot 136, XBot Fury 101, Spiderbot
/// Pod 92, Behemoth Rhino 75, Mech Drake 72, Cavor Aristocrate 63; TA: Escalation's Juggernaut and
/// Total Mayhem's Wolf 70).
pub const BIG_WALKER_HEIGHT: i64 = 60;

/// The farthest round a landing aircraft the ground is looked at (px; TA's reach 46 at most).
pub const MAX_LANDING_REACH: i64 = 96;

/// Whether a ground unit is a big walker: one that walks (a kbot or a Commander by its
/// `TEDClass`, a kbot by its `Category`, or a spider, whose movement class climbs any slope:
/// TA's spiders are `TEDClass=TANK` on `SPID3`) and stands at least [`BIG_WALKER_HEIGHT`] tall.
/// Tilted with the slope under its footprint, as TA tilts what is not `Upright=1`, such a unit
/// rocked with every bump: a footprint is a cell or a few (TA: Enhanced's units name none, and
/// take a cell), the SpiderBot's legs reach 121 px out to each side, and its top swung tens of
/// pixels as bumps under its belly passed (up to 45 degrees on Cinder Basin). Big walkers stand
/// level, as TA's Krogoth and the mods' upright giants do; the client keeps their feet on the
/// ground (`apps/ta_game/src/scene/footing.rs`).
pub fn big_walker(u: &UnitDef, model: &ModelDef, class: Option<&ta_data::MoveClass>, locomotion: Locomotion) -> bool {
    let walks = matches!(u.tedclass.as_str(), "KBOT" | "COMMANDER") || u.has_category("KBOT") || class.is_some_and(|c| c.max_slope >= 255.0);
    locomotion == Locomotion::Ground && walks && model.height >= Fx::from_int(BIG_WALKER_HEIGHT)
}

/// Whether a unit stands upright, as TA's kbots do, by its `Upright=1`. What floats as well
/// (`Floater=1`) has that flag for the water: with `Floater` and `Digger` it makes a mod's amphibious
/// tank, and has it follow the ground under the water (TA: Escalation's makers' own notes; its Triton
/// and Croc and most of Total Mayhem's are so). On land such a tank lies on the slope it climbs, as
/// TA's own Triton and Crock do, which have none of the three. The walkers among them stand upright on
/// land too: the kbots, and what has legs whatever its `TEDClass` (TA: Escalation's Courier and Total
/// Mayhem's Replenisher are tanks by theirs).
pub(crate) fn stands_upright(u: &UnitDef, model: &ModelDef) -> bool {
    u.upright && (!u.floater || matches!(u.tedclass.as_str(), "KBOT" | "COMMANDER") || model.on_legs())
}

/// A unit's ways out for its shots ([`UnitType::launch_directions`]): each piece its file names
/// (`[LAUNCHDIRECTIONS]`) found in its model, with its way in fixed point.
pub(crate) fn launch_directions(u: &UnitDef, model: &ModelDef) -> Vec<(usize, FxVec3)> {
    u.launch_directions
        .iter()
        .filter_map(|d| {
            let Some(piece) = model.piece_index(&d.piece) else {
                log::warn!("{}: its model has no piece {} for its launch direction", u.name, d.piece);
                return None;
            };
            Some((piece, FxVec3::new(Fx::from_f64(d.direction[0]), Fx::from_f64(d.direction[1]), Fx::from_f64(d.direction[2]))))
        })
        .collect()
}

/// How fast a construction aircraft turns, slowed down to turn, at the least (angle units a tick: about
/// in four and a half seconds).
const AIR_CONSTRUCTOR_TURN: i32 = 240;

impl UnitType {
    /// How many of it one order makes at a builder of `maker`'s type: a squad at a factory (`SquadSize`).
    pub fn made_at_once(&self, maker: &UnitType) -> u32 {
        if maker.is_factory { self.squad } else { 1 }
    }

    /// Whether it brings wrecks back, with its nanolathe (`CanResurrect`) or by going into them
    /// (`RaisesWrecks`).
    pub fn resurrects(&self) -> bool {
        self.def.can_resurrect || self.raises.is_some()
    }

    /// The way shots leave model piece `piece` (its [`UnitType::launch_directions`]), if its file
    /// names one.
    pub fn launch_direction(&self, piece: usize) -> Option<FxVec3> {
        self.launch_directions.iter().find(|(p, _)| *p == piece).map(|(_, d)| *d)
    }

    pub(crate) fn collision_radius(&self) -> Fx {
        self.radius.max(self.model.height.max(Fx::from_int(8)) / 2).max(Fx::from_int(8)) * 3 / 4
    }

    /// How far from its middle a shot may meet the faces of its model, a building's; none where a
    /// shot meets its sphere.
    pub(crate) fn walls_reach(&self) -> Fx {
        if self.model.shells.is_empty() { Fx::ZERO } else { self.model.bound + Fx::from_int(WALLS_MOVE) }
    }

    /// A factory as TA's are, `TEDClass=PLANT` every one: it opens when it has work and closes up
    /// when it has none, never switched on as it is finished. A mod's other building that builds
    /// (one making its own upgrade module) keeps its switch as its file and its script set it, its
    /// work being on: Total Mayhem's moho mines extract, TA: Escalation's repair pads repair.
    pub fn is_plant(&self) -> bool {
        self.is_factory && self.def.tedclass.eq_ignore_ascii_case("PLANT")
    }

    /// Whether its `EnergyUse` ever counts: the economy takes it (or, below nothing, gives it) only
    /// while the unit is switched on, as it is when built (`ActivateWhenBuilt`), by the player
    /// (`OnOffable`), at work (a factory, a pad), in flight, or by its own script (`ACTIVATION`).
    /// The campaigns' Galactic Gate, 3,000 a second by its file, is none of those: it idles for free.
    pub fn uses_energy(&self) -> bool {
        self.def.activate_when_built || self.def.on_offable || self.is_factory || self.def.is_airbase || self.locomotion == Locomotion::Air
            || self.script.as_ref().is_some_and(|s| s.may_set(crate::host::value::ACTIVATION))
    }

    /// Whether it stands level whatever the ground under it: TA's `Upright=1` units (most
    /// kbots, [`stands_upright`]) and big walkers ([`big_walker`]). The rest tilt with the
    /// slope under their footprint (`Sim::settle`).
    pub fn level(&self) -> bool {
        self.stands_upright || self.big_walker
    }

    /// The height a hovercraft or a ship goes at over `ground`: the water's, or on land the ground's; a
    /// ship gone ashore a little under that ([`KEEL_ASHORE`]). A submarine in water less deep than it runs
    /// is held as much higher, so that its keel lies on the sea bed.
    pub fn surface(&self, ground: Fx, sea: Fx) -> Fx {
        (if self.goes_ashore { ground - KEEL_ASHORE } else { ground + self.waterline }).max(sea)
    }

    /// The height a unit that is not in the air goes at over `ground`, wherever it is put there: the ground's, or for a
    /// hovercraft and a ship the [`surface`](Self::surface)'s.
    pub fn height_over(&self, ground: Fx, sea: Fx) -> Fx {
        match self.locomotion {
            Locomotion::Hover | Locomotion::Naval => self.surface(ground, sea),
            _ => ground,
        }
    }

    /// Whether this transport can carry a unit of type `other` (with slots: one of its class or
    /// larger).
    pub fn can_carry(&self, other: &UnitType) -> bool {
        self.transport_capacity > 0
            && matches!(other.locomotion, Locomotion::Ground | Locomotion::Hover)
            && (self.transport_size == 0 || other.footprint.0.max(other.footprint.1) <= self.transport_size.max(1).saturating_mul(2))
            && (self.transport_slots.is_empty() || self.transport_slots.iter().any(|s| s.class >= other.transport_class))
    }

    /// Whether what it has aboard are passengers, who do nothing there, not modules at work on the
    /// building that took them on (a mod's upgrade: TA: Escalation's fusion reactor's shield): a
    /// transport, loaded by orders or by its script alone.
    pub fn carries_passengers(&self) -> bool {
        self.transport_capacity > 0 || self.loads_by_fire_orders
    }

    /// Whether this transport may be sent to take a unit of type `other` aboard: one it can carry, or,
    /// loading by its script ([`UnitType::loads_by_fire_orders`]), any that goes on the ground (whether
    /// there is room for it only its script knows).
    pub fn picks_up(&self, other: &UnitType) -> bool {
        self.can_carry(other) || self.loads_by_fire_orders && matches!(other.locomotion, Locomotion::Ground | Locomotion::Hover)
    }

    /// Fixed-wing combat aircraft: they attack in passes and can't hover over a target. So does a mod's
    /// scout with a weapon that never fires ([`UnitType::unaimed`]): sent at something, it passes over it.
    /// (Not a transport that loads by its fire orders, whose weapon is there for their button alone.)
    pub fn is_plane(&self) -> bool {
        self.locomotion == Locomotion::Air && !self.hover_attack && !self.loads_by_fire_orders && (self.weapons.iter().any(|w| w.is_some()) || !self.unaimed.is_empty())
    }

    /// A bomb that walks (or swims, hovers, flies) to its target: TA's Invader and Roach. Told to
    /// attack, it goes up to what it was sent at and goes off there (`Sim::update_attack_order`).
    pub fn walking_bomb(&self) -> bool {
        self.def.kamikaze && self.locomotion != Locomotion::Static && self.weapons.iter().all(|w| w.is_none())
    }

    /// How near an enemy sets a mine or a walking bomb off: its `KamikazeDistance`, or where its file
    /// gives none (TA's mines) a little more than its own size.
    pub fn kamikaze_reach(&self) -> Fx {
        if self.def.kamikaze_distance > 0.0 { Fx::from_f64(self.def.kamikaze_distance) } else { self.radius + Fx::from_int(24) }
    }

    /// A construction aircraft: it hovers over its work, and flies to it as a plane does, along its
    /// nose, coming round in a turn (`Sim::update_air`).
    pub fn is_air_constructor(&self) -> bool {
        self.locomotion == Locomotion::Air && self.is_builder && !self.is_factory && !self.is_plane()
    }

    /// How fast an aircraft turns (angle units a tick). TA's construction aircraft say 90, twelve
    /// seconds to turn about, which they hid by sliding along whichever way they pointed.
    pub fn flight_turn_rate(&self) -> i32 {
        if self.is_air_constructor() { self.turn_rate.max(AIR_CONSTRUCTOR_TURN) } else { self.turn_rate }
    }

    /// How fast an aircraft flies as it comes round in a turn (px a tick): a construction aircraft slows
    /// down for it, and turns tightly.
    pub fn turning_speed(&self) -> Fx {
        if self.is_air_constructor() { self.max_speed / 8 } else { self.max_speed }
    }

    /// Where it may set down, as an aircraft (`World::air_landing_height`): its footprint,
    /// its model's reach (at most [`MAX_LANDING_REACH`]: a mod's giant asks no more ground than
    /// that), its `MaxSlope`, and for a seaplane (`Amphibious`) its `MaxWaterDepth`.
    pub fn landing(&self) -> crate::world::Landing {
        crate::world::Landing {
            footprint: self.footprint,
            reach: self.model.reach.to_int().clamp(0, MAX_LANDING_REACH),
            max_slope: self.def.max_slope.clamp(0.0, 255.0) as i64,
            water: self.def.amphibious.then(|| self.def.max_water_depth.clamp(0.0, 255.0) as i64),
        }
    }
}

fn per_tick(v: f64) -> Fx {
    Fx::from_f64(v / TICKS_PER_SECOND as f64)
}

/// All unit types, indexed like `GameData::units`.
pub struct UnitTypes {
    pub types: Vec<UnitType>,
    pub(crate) airbase_reach: Fx,
    pub(crate) collision_reach: Fx,
    pub(crate) target_reach: Fx,
    /// Whether any type mends itself ([`UnitType::heal_ticks`]).
    pub(crate) heals: bool,
    /// Whether any type gives the buildings beside it a bonus ([`UnitType::adjacency`]): without,
    /// nothing of adjacency runs (TA's own games).
    pub(crate) adjacency: bool,
    /// Whether any type (or enhancement) has a regeneration aura ([`Abilities::aura`]): without,
    /// none is looked for (TA's own games).
    pub(crate) auras: bool,
    /// Whether any type (or enhancement) has a shield ([`Abilities::shield`]): without, nothing of
    /// shields runs (TA's own games).
    pub shields: bool,
    /// Whether any type (or enhancement) keeps drones ([`UnitType::drones`]): without, nothing of
    /// them runs (TA's own games).
    pub(crate) drones: bool,
    by_name: FxHashMap<String, usize>,
    /// Upper-case `Category` token → its number in a [`CategorySet`].
    categories: FxHashMap<String, usize>,
}

impl UnitTypes {
    /// Compiles every unit type. `load` reads a VFS path (models and scripts).
    pub fn compile(data: &GameData, load: &dyn Fn(&str) -> Option<Vec<u8>>) -> UnitTypes {
        // Category tokens get numbers in the order they first appear.
        let categories = category_numbers(data);
        if categories.len() > CategorySet::CAPACITY {
            log::warn!(
                "the units name {} category tokens; only the first {} count for targeting (BadTargetCategory)",
                categories.len(),
                CategorySet::CAPACITY
            );
        }
        let mut model_cache: FxHashMap<(String, bool), Arc<ModelDef>> = FxHashMap::default();
        let mut types = Vec::with_capacity(data.units.len());
        for (id, u) in data.units.iter().enumerate() {
            let move_class = data.move_classes.iter().position(|m| m.name == u.movement_class);
            let class = move_class.map(|c| &data.move_classes[c]);
            // (A unit that cannot get going stands where it was made: `UnitDef::cannot_get_going`.)
            let locomotion = if u.can_fly {
                Locomotion::Air
            } else if !u.can_move || u.max_velocity <= 0.0 || u.cannot_get_going {
                Locomotion::Static
            } else if u.can_hover {
                Locomotion::Hover
            } else if is_ship(u, class) {
                Locomotion::Naval
            } else {
                Locomotion::Ground
            };
            let object = u.object.to_ascii_lowercase();
            // (A building's with its faces, which shots meet.)
            let building = locomotion == Locomotion::Static;
            let model = model_cache
                .entry((object.clone(), building))
                .or_insert_with(|| {
                    let parsed = load(&format!("objects3d/{object}.3do")).and_then(|b| Model3do::parse(&b).ok());
                    if parsed.is_none() {
                        log::warn!("{}: model {object}.3do missing or invalid", u.name);
                    }
                    Arc::new(parsed.map(|m| if building { ModelDef::from_3do(&m).with_shells(&m) } else { ModelDef::from_3do(&m) }).unwrap_or_default())
                })
                .clone();
            let piece_names: Vec<String> = model.pieces.iter().map(|p| p.name.clone()).collect();
            // (Its own script, else its model's: `UnitDef::script_paths`.)
            let script = u
                .script_paths()
                .iter()
                .find_map(|path| load(path))
                .and_then(|b| CobScript::parse(&b).ok())
                .map(|s| Arc::new(CobProgram::new(s, &piece_names)));
            let model_to_cob = (0..model.pieces.len())
                .map(|mi| script.as_ref().and_then(|s| s.piece_map.iter().position(|&m| m == Some(mi))))
                .collect();

            let fp = (u.footprint_x.clamp(1, ta_data::MAX_FOOTPRINT_SIDE), u.footprint_z.clamp(1, ta_data::MAX_FOOTPRINT_SIDE));
            let radius = Fx::from_f64((fp.0.max(fp.1) as f64) * 8.0);
            // (A unit given no footprint takes no ground: `UnitDef::takes_no_ground`.)
            let (blocking_cells, open_yard_cells) = if u.takes_no_ground {
                (vec![false; (fp.0 * fp.1) as usize], vec![false; (fp.0 * fp.1) as usize])
            } else {
                (yard_blocking(&u.yard_map, fp, false), yard_blocking(&u.yard_map, fp, true))
            };
            let build_time = Fx::from_f64(u.build_time);
            let callins = Callins::of(script.as_deref());
            let named: [Option<usize>; MAX_WEAPONS] = std::array::from_fn(|i| u.weapons[i].as_deref().and_then(|w| data.weapon_id(w)));
            // (Without a script nothing is asked: its weapons are always aimed.)
            let never_aimed = |slot: usize, w: usize| {
                data.weapons[w].needs_aim() && script.as_ref().is_some_and(|s| s.function(callins.weapon_functions[slot][WeaponFunction::Aim as usize]).is_none())
            };
            let unaimed: Vec<usize> = (0..MAX_WEAPONS).filter_map(|slot| named[slot].filter(|&w| never_aimed(slot, w))).collect();
            let weapons: [Option<usize>; MAX_WEAPONS] = std::array::from_fn(|slot| named[slot].filter(|&w| !never_aimed(slot, w)));
            let big_walker = big_walker(u, &model, class, locomotion);
            let stands_upright = stands_upright(u, &model);
            // A unit builds with build power (`WorkerTime`): what its menu offers, whatever its
            // Builder flag says (the mods' buildings that make their own upgrade modules have
            // none). Without power it builds nothing: a silo's missile button is TA's stockpile
            // (built on its own), and a pseudo-unit a mod lists for one (Total Mayhem's
            // `MAKENUKEARM` for its computer players) is no build option.
            let can_build = u.worker_time > 0.0;
            let build_options: Vec<_> = if can_build { u.build_options.iter().filter_map(|b| data.unit_id(b)).collect() } else { Vec::new() };
            let ai_build_options: Vec<_> = if can_build { build_options.iter().copied().chain(u.ai_build_options.iter().filter_map(|b| data.unit_id(b))).collect() } else { Vec::new() };
            // (A builder and a factory by all it builds: a mod's units for its AI alone, such as
            // TA: The Final Frontier's `AAILAB`, have nothing on a menu.)
            let is_builder = can_build && (u.builder || !ai_build_options.is_empty());
            // (A factory that moves, `MobileFactory`, is one too: `sim/mobile_factory.rs`.)
            let is_factory = is_builder && (locomotion == Locomotion::Static || u.mobile_factory) && !ai_build_options.is_empty();
            let (mut enhancements, enhancement_slots) = compile_enhancements(u, data);
            // (Drones, its own and its enhancements': `sim/drones.rs`.)
            for (e, def) in enhancements.iter_mut().zip(&u.enhancements) {
                e.drones = crate::sim::drones::compile_drones(&def.drones, u, u.worker_time, &model, data);
            }
            let drones = crate::sim::drones::compile_drones(&u.drones, u, u.worker_time, &model, data);
            let mobile_factory = is_factory && locomotion != Locomotion::Static;
            let build_piece = if mobile_factory { model.piece_index(&u.build_piece).or((!model.pieces.is_empty()).then_some(0)) } else { None };
            // (An air transport with slots carries a unit in each: `sim/transport.rs`.)
            let transport_slots = crate::sim::transport::compile_slots(u, &model, locomotion);
            let launch_directions = launch_directions(u, &model);
            let dives = if locomotion == Locomotion::Naval { dives_to(u, class, model.height.to_f64()) } else { 0.0 };
            types.push(UnitType {
                id,
                name: u.name.clone(),
                model,
                callins,
                loads_by_fire_orders: script.as_ref().is_some_and(|s| s.loads_by_fire_orders()),
                script_takes_units_on: script.as_ref().is_some_and(|s| s.takes_units_on()),
                script,
                model_to_cob,
                locomotion,
                move_class,
                footprint: fp,
                radius,
                max_health: Fx::from_f64(u.max_damage),
                max_speed: Fx::from_f64(u.max_velocity),
                acceleration: Fx::from_f64(u.acceleration.max(0.01)),
                brake: Fx::from_f64(u.brake_rate.max(0.02)),
                turn_rate: (u.turn_rate.max(1.0) as i32).min(32768),
                cruise_alt: Fx::from_f64(u.cruise_alt),
                waterline: Fx::from_f64(dives),
                goes_ashore: locomotion == Locomotion::Naval && dives <= 0.0 && goes_ashore(class),
                on_sea_bed: locomotion == Locomotion::Static && u.stands_on_sea_bed(),
                build_time,
                build_work: (build_time.0.max(1) as u64).saturating_mul(TICKS_PER_SECOND as u64),
                cost_metal: Fx::from_f64(u.build_cost_metal),
                cost_energy: Fx::from_f64(u.build_cost_energy),
                worker_rate: per_tick(u.worker_time),
                work_rate: Fx::from_f64(u.worker_time).0.max(0) as u64,
                build_distance: Fx::from_f64(u.build_distance.max(32.0)),
                sight: Fx::from_f64(u.sight_distance),
                radar: Fx::from_f64(u.radar_distance),
                weapons,
                unaimed,
                stockpile: weapons.iter().flatten().any(|&w| data.weapons[w].stockpile),
                energy_make: per_tick(u.energy_make),
                metal_make: per_tick(u.metal_make),
                energy_use: per_tick(u.energy_use),
                extracts_metal: Fx::from_f64(u.extracts_metal),
                makes_metal: per_tick(u.makes_metal),
                energy_storage: Fx::from_f64(u.energy_storage),
                metal_storage: Fx::from_f64(u.metal_storage),
                wind_generator: Fx::from_f64(u.wind_generator),
                tidal_generator: Fx::from_f64(u.tidal_generator),
                build_options,
                ai_build_options,
                // (Known once they all are: below.)
                fieldable: true,
                blocking_cells,
                open_yard_cells,
                is_builder,
                // Factories set CanMove=1 for rally orders. A stationary builder
                // without products is an assist turret, not a production queue.
                is_factory,
                needs_geo: u.yard_map.contains(['G', 'g']),
                category_mask: token_set(&categories, &u.category),
                bad_target_mask: token_set(&categories, target_tags(u, &u.bad_target_category)),
                weapon_bad_masks: std::array::from_fn(|k| match u.weapon_bad_target_category[k].trim() {
                    "" => token_set(&categories, target_tags(u, &u.bad_target_category)),
                    list => token_set(&categories, target_tags(u, list)),
                }),
                own_bad_targets: std::array::from_fn(|k| !u.weapon_bad_target_category[k].trim().is_empty()),
                weapon_only_masks: std::array::from_fn(|k| u.weapon_only_target_category[k].as_deref().map(|list| token_set(&categories, list))),
                weapon_arcs: std::array::from_fn(|k| u.weapon_arcs[k].map(|(heading, spread)| WeaponArc::of(heading, spread, u.weapon_slaved[k], u.weapon_slaved_range[k]))),
                no_chase_mask: token_set(&categories, target_tags(u, &u.no_chase_category)),
                hover_attack: u.hover_attack,
                transport_capacity: if !transport_slots.is_empty() {
                    crate::sim::transport::slot_capacity(&transport_slots)
                } else if u.transport_capacity == 0 {
                    0
                } else if locomotion == Locomotion::Air {
                    1
                } else {
                    u.transport_capacity
                },
                transport_size: u.transport_size,
                transport_slots,
                transport_class: u.transport_class.max(1),
                teleport: u.teleport.as_ref().map(crate::sim::teleport::Teleport::of),
                drones,
                death_spawn: crate::sim::spawns::compile_spawns(&u.death_spawn, &u.name, data),
                squad: if locomotion == Locomotion::Static { 1 } else { u.squad.size.clamp(1, ta_data::squad::MAX_SQUAD) },
                loose: u.squad.loose,
                weave: (u.squad.weave.clamp(0.0, ta_data::squad::MAX_WEAVE) * 65536.0 / 360.0).round() as i32,
                weave_rate: crate::sim::squads::weave_rate(Fx::from_f64(u.max_velocity), radius),
                raises: u.raises.as_ref().map(crate::sim::raise::RaiseSpec::of),
                mobile_factory,
                build_piece,
                launch_directions,
                build_standing: mobile_factory && u.build_standing,
                build_line_of_sight: u.build_line_of_sight,
                land_speed: u.land_speed.map_or(Fx::ONE, speed_share),
                water_speed: u.water_speed.map_or(Fx::ONE, speed_share),
                script_weapon: u.can_attack && weapons[0].is_some_and(|w| {
                    let w = &data.weapons[w];
                    w.harms_nothing() && (w.command_fire || w.interceptor) && !w.stockpile
                }),
                big_walker,
                stands_upright,
                // (`HealTime` seconds, in ticks: at least one; none, or none given, no mending.)
                heal_ticks: if u.heal_time > 0.0 { ((u.heal_time * TICKS_PER_SECOND as f64).round() as u64).max(1) } else { 0 },
                upgrades_to: data.unit_id(&u.upgrades_to).filter(|&to| to != id),
                enhancements,
                enhancement_slots,
                // (A factory's alone: a building that makes nothing has no unit to see out.)
                exits: if is_factory { u.exits.iter().map(Exit::of).collect() } else { Vec::new() },
                build_heading: u.build_heading.map(heading_of_degrees),
                adjacency: u
                    .adjacency
                    .iter()
                    .filter_map(|a| {
                        Some(AdjacencyBonus { affect: a.affect?, add: Fx::from_f64(a.add), size: a.size, category: all_tokens(&categories, &a.category) }).filter(|b| !b.add.is_zero())
                    })
                    .collect(),
                adjacency_size: u.adjacency_size,
                abilities: Abilities::of(u, data),
                def: u.clone(),
            });
        }
        for (i, can) in fieldable(&types, data).into_iter().enumerate() {
            types[i].fieldable = can;
        }
        lift_bad_targets_of_everything(&mut types, data);
        let by_name = types.iter().map(|t| (t.name.clone(), t.id)).collect();
        let airbase_reach = types.iter().filter(|t| t.def.is_airbase).map(|t| t.radius + Fx::from_int(24)).max().unwrap_or(Fx::ZERO);
        let collision_reach = types.iter().map(UnitType::collision_radius).max().unwrap_or(Fx::ZERO);
        let target_reach = types.iter().map(|t| t.radius).max().unwrap_or(Fx::ZERO);
        // (A unit mends itself by its type's `HealTime`, or by an enhancement's `HealRate`.)
        let heals = types.iter().any(|t| t.heal_ticks > 0 || t.enhancements.iter().any(|e| e.heal_rate > Fx::ZERO));
        let adjacency = types.iter().any(|t| !t.adjacency.is_empty());
        // (A regeneration aura, a unit's or an enhancement's: without, none is looked for.)
        let auras = types.iter().any(|t| t.abilities.aura.is_some() || t.enhancements.iter().any(|e| e.abilities.aura.is_some()));
        // (A shield, a unit's or an enhancement's: without, nothing of shields runs.)
        let shields = types.iter().any(|t| t.abilities.shield.is_some() || t.enhancements.iter().any(|e| e.abilities.shield.is_some()));
        let drones = types.iter().any(|t| !t.drones.is_empty() || t.enhancements.iter().any(|e| !e.drones.is_empty()));
        UnitTypes { types, by_name, categories, airbase_reach, collision_reach, target_reach, heals, adjacency, auras, shields, drones }
    }

    pub fn get(&self, id: usize) -> &UnitType {
        &self.types[id]
    }

    /// Whether `t` is a factory that makes units that move: not a building whose menu holds only
    /// its own upgrade module (a mod's geothermal plant or tower), which is no factory to the
    /// player (its idle factories) nor to the computer players.
    pub fn makes_units(&self, t: &UnitType) -> bool {
        t.is_factory && t.ai_build_options.iter().any(|&o| self.get(o).locomotion != Locomotion::Static)
    }

    /// The set of the `Category` tokens in `list` (a unit's `Category` or `BadTargetCategory`
    /// line; tokens no unit's `Category` names are left out).
    pub fn categories(&self, list: &str) -> CategorySet {
        token_set(&self.categories, list)
    }

    /// The types a unit of type `from` becomes upgraded in place, step by step (`upgrades_to`,
    /// then what that upgrades to...), in order: Supreme Commander's tech 1 factory its tech 2 and
    /// then its tech 3. None for TA's own units.
    pub fn upgrade_chain(&self, from: usize) -> Vec<usize> {
        let mut chain = Vec::new();
        let mut at = from;
        while let Some(next) = self.types.get(at).and_then(|t| t.upgrades_to) {
            if next == from || chain.contains(&next) {
                break;
            }
            chain.push(next);
            at = next;
        }
        chain
    }

    pub fn by_name(&self, name: &str) -> Option<&UnitType> {
        self.by_name.get(&name.to_ascii_uppercase()).map(|&i| &self.types[i])
    }

    pub fn id(&self, name: &str) -> Option<usize> {
        self.by_name.get(&name.to_ascii_uppercase()).copied()
    }
}

/// Every `Category` token of the game data's units (upper case), numbered as it first appears:
/// its bit in a [`CategorySet`]. (Unit and weapon types alike number them so.)
fn category_numbers(data: &GameData) -> FxHashMap<String, usize> {
    let mut categories: FxHashMap<String, usize> = FxHashMap::default();
    for u in &data.units {
        for tok in u.category.split_whitespace() {
            let next = categories.len();
            categories.entry(tok.to_ascii_uppercase()).or_insert(next);
        }
    }
    categories
}

/// The set of the `Category`-style tokens in `list` (unknown tokens, and those past the
/// set's capacity, are ignored).
fn token_set(categories: &FxHashMap<String, usize>, list: &str) -> CategorySet {
    let mut set = CategorySet::EMPTY;
    for t in list.split_whitespace() {
        if let Some(&bit) = categories.get(&t.to_ascii_uppercase()) {
            set.insert(bit);
        }
    }
    set
}

/// The set of every `Category`-style token in `list`: none where one of them is unknown (no
/// unit's `Category` names it) or past the set's capacity, as nothing could then have them all.
fn all_tokens(categories: &FxHashMap<String, usize>, list: &str) -> Option<CategorySet> {
    let mut set = CategorySet::EMPTY;
    for t in list.split_whitespace() {
        if !set.insert(*categories.get(&t.to_ascii_uppercase())?) {
            return None;
        }
    }
    Some(set)
}

/// TA yard maps list one character per footprint cell: y stays free, c opens with
/// the yard, i closes with it, and g is a solid geothermal cell. Missing/unknown
/// cells are solid, as ordinary o cells are.
fn yard_blocking(yard: &str, fp: (u32, u32), open: bool) -> Vec<bool> {
    let n = (fp.0 * fp.1) as usize;
    let cells: Vec<char> = yard.chars().filter(|c| !c.is_whitespace()).take(n).collect();
    (0..n)
        .map(|i| match cells.get(i).map(|c| c.to_ascii_lowercase()) {
            Some('y') => false,
            Some('c') => !open,
            Some('i') => open,
            _ => true,
        })
        .collect()
}

/// A weapon compiled into fixed-point, per-tick units.
#[derive(Clone, Debug)]
pub struct WeaponType {
    pub id: usize,
    pub name: String,
    pub range: Fx,
    pub reload_ticks: u32,
    /// Pixels per tick.
    pub velocity: Fx,
    pub start_velocity: Fx,
    /// Pixels per tick².
    pub acceleration: Fx,
    /// Angle units per tick.
    pub turn_rate: i32,
    pub aoe_radius: Fx,
    pub edge_effectiveness: Fx,
    pub default_damage: Fx,
    /// Damage overrides by unit type id.
    pub damage: FxHashMap<usize, Fx>,
    pub burst: u32,
    pub burst_ticks: u32,
    pub trajectory: Trajectory,
    pub tolerance: i32,
    /// Random aim error (angle units).
    pub spread: i32,
    pub energy_per_shot: Fx,
    pub metal_per_shot: Fx,
    pub flight_ticks: u32,
    /// Vertically launched missiles climb this long before guidance takes over.
    pub launch_ticks: u32,
    /// Ticks a torpedo steers for its target: TA's run, its `weapontimer` (its whole life in
    /// TA). The rest of the way Reborn gives it to reach the end of its range (`flight_ticks`)
    /// it runs on straight: steering on, one that missed a submarine nearby circled round it,
    /// a turn wider than it can close, for seconds. (Every other weapon: for ever.)
    pub guided_ticks: u32,
    pub to_air: bool,
    /// What automatic targeting may engage: `toairweapon` weapons only aircraft; other
    /// direct-fire and guided weapons both; shells and bombs only the ground.
    pub hits_air: bool,
    pub hits_ground: bool,
    pub water: bool,
    /// Torpedoes/depth charges, as distinct from water-capable beams or shells.
    pub torpedo: bool,
    pub command_fire: bool,
    /// Passes through targets damaging each (the Commander's D-gun).
    pub no_explode: bool,
    pub vlaunch: bool,
    /// How high over its target a guided missile steers, of its distance across from it (TA
    /// Reborn's `trajectoryheight`, `combat/projectiles.rs`'s `lofted_aim`): it flies in an arc and
    /// comes down onto its target from above. 0 for every other weapon, and TA's own.
    pub loft: Fx,
    pub paralyzer: bool,
    pub line_of_sight: bool,
    /// The nearest it fires (`minrange`, px across the ground from its unit to the target): 0, as
    /// near as it likes (TA's own).
    pub min_range: Fx,
    /// Its stun (`paralyzetime`), compiled: none for TA's weapons.
    pub stun: Option<Stun>,
    /// How it takes over what it would destroy (`captureonkill`: `combat/takeover.rs`), compiled:
    /// none for TA's weapons.
    pub takeover: Option<Takeover>,
    pub def: ta_data::WeaponDef,
}

/// A weapon's stun (`paralyzetime`, `paralyzeradius`, `paralyzeonfire`, `paralyzeexempt`),
/// compiled: how long, how far round where it goes off (none: its blast's), whether it goes off
/// round its unit as it fires, and the categories it spares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stun {
    pub ticks: u64,
    pub radius: Option<Fx>,
    pub on_fire: bool,
    pub exempt: CategorySet,
}

/// How a weapon takes over what it would destroy (`ta_data::CaptureDef`), compiled: the share of its
/// most health a unit has then, the categories it destroys all the same, whether what it takes keeps
/// its colours, and what comes out of that once it is destroyed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Takeover {
    pub health: Fx,
    pub exempt: CategorySet,
    pub colors: bool,
    pub spawns: Vec<crate::sim::spawns::SpawnSpec>,
}

impl WeaponType {
    /// Whether its shots end at its range: a piercing one's (TA's `noexplode`: the Commanders' D-gun),
    /// which nothing in its way ends sooner, unless it says `noautorange`. TA's D-gun ball goes out
    /// 240 px from the Commander and is gone, for all its `weapontimer` of 4 s (800 px).
    pub fn ends_at_range(&self) -> bool {
        self.no_explode && self.trajectory == Trajectory::Straight && !self.def.interceptor && !self.def.no_auto_range && self.def.flight_time <= 0.0
    }

    /// Protected radius of an anti-missile weapon, distinct from its missile's travel range.
    /// Older mods without `coverage` keep the existing fallback, capped at 2000 pixels. None for a
    /// range circle drawn with one, which shoots nothing down (`WeaponDef::range_ring`).
    pub fn interceptor_coverage(&self) -> Fx {
        if self.def.interceptor_classes() == 0 {
            Fx::ZERO
        } else if self.def.coverage > 0.0 {
            Fx::from_f64(self.def.coverage)
        } else {
            self.range.min(Fx::from_int(2000))
        }
    }

    pub fn damage_to(&self, unit_type: usize) -> Fx {
        self.damage.get(&unit_type).copied().unwrap_or(self.default_damage)
    }

    /// Whether its launch is told to every player as a nuclear launch ("Nuclear launch
    /// detected!", the impact marker, the minimap's track), and so tells the computer players
    /// that its side has a strategic silo, seen or not: a stored strategic missile (`targetable`
    /// of the strategic class, [`ta_data::STRATEGIC_CLASS`]: TA's nukes, EMP and tactical
    /// missiles), not an interceptor.
    pub fn nuclear_launch(&self) -> bool {
        self.def.stockpile && !self.def.interceptor && self.def.targetable_classes() & ta_data::STRATEGIC_CLASS != 0
    }

    /// Whether its missiles strike a place, not a unit: sent at a unit, one flies to the ground
    /// the unit stands on as it is launched (one in flight: where it is in the air then) and never
    /// follows it, as TA's did. Every guided weapon of TA's that does not say `tracks`, an
    /// interceptor aside (which chases its missile): its strategic missiles (both nukes, the EMP
    /// and tactical missiles) and its rockets launched upright (the Merl's and the Diplomat's,
    /// "unguided" in TA's manual, effective only against buildings and units standing still; the
    /// Wombat's, the Nixer's, the Dominator's and the missile ships'). Those that say `tracks`
    /// follow their target: TA's anti-air missiles, torpedoes and the Krogoth's rockets, and a
    /// mod's nuke that says it. (A torpedo hunts its target under the water with `guidance` alone,
    /// as ever: every one of TA's says `tracks`.)
    pub fn strikes_a_place(&self) -> bool {
        self.trajectory == Trajectory::Guided && !self.def.interceptor && !self.def.tracks && !self.torpedo
    }

    /// The speed (px a tick) a missile's `weaponacceleration` takes it to and holds it at: gathering
    /// speed, its top speed (`weaponvelocity`), or the speed it was launched at (`startvelocity`) if
    /// that is higher; losing it (a negative acceleration), its top speed, or its launch speed if
    /// that is lower. A missile launched faster than its top speed is not pulled down to it: TA:
    /// Escalation's vertical missiles (its missile batteries', battleships', submarines') leave
    /// their tubes at 360 to 1,280 px a second with a `weaponvelocity` of -1 to -10 and slow down as
    /// they fly (their flight times end before they would stop); held to their top speed (half a
    /// pixel a tick, the least a weapon is given) from their first tick, they hung over their
    /// launchers until their time was up and went off there. One launched upright at a negative
    /// speed (its pulse bombs, -400 px a second) holds it, falling.
    pub fn speed_limit(&self) -> Fx {
        if self.acceleration < Fx::ZERO { self.velocity.min(self.start_velocity) } else { self.velocity.max(self.start_velocity) }
    }

    /// Whether its shots never touch their own side: lasers and other straight shots, and flames
    /// (not the D-gun, which takes all it meets).
    pub fn spares_friends(&self) -> bool {
        self.trajectory == Trajectory::Straight && !self.no_explode || self.def.render_type == ta_data::RenderType::Flame
    }

    /// Whether its shots fly through their own side's units on their way to a target
    /// ([`WeaponType::spares_friends`], or `collidefriendly=0`): they need no clear way to it.
    pub fn passes_friends(&self) -> bool {
        self.def.passes_friends || self.spares_friends()
    }

    /// How high a missile launched upright climbs before it turns towards its target (px).
    pub fn climb(&self) -> Fx {
        let rest = self.acceleration > Fx::ZERO || !self.start_velocity.is_zero();
        let mut speed = if rest { self.start_velocity } else { self.velocity };
        let mut up = Fx::ZERO;
        for _ in 1..self.launch_ticks {
            speed = self.speed_after(speed);
            up += speed;
        }
        up.max(Fx::ZERO)
    }

    /// Whether its shots go off on the rock they fly into ([`crate::spires`]): not those that run on
    /// through all they meet, interceptors, or what runs under the water.
    pub(crate) fn meets_rock(&self) -> bool {
        !self.no_explode && !self.def.interceptor && !self.water
    }

    /// A missile's speed a tick on from `speed` (px a tick along its way; a vertically launched one's
    /// climb counts up): its acceleration added, as far as its [`WeaponType::speed_limit`].
    pub fn speed_after(&self, speed: Fx) -> Fx {
        let next = speed + self.acceleration;
        if self.acceleration < Fx::ZERO { next.max(self.speed_limit()) } else { next.min(self.speed_limit()) }
    }
}

pub struct WeaponTypes {
    pub types: Vec<WeaponType>,
    /// Name (exactly as written) → the first weapon of that name.
    by_name: FxHashMap<String, usize>,
}

/// How a weapon flies, and whether it is a torpedo (which runs in the water only).
fn flight(w: &ta_data::WeaponDef) -> (Trajectory, bool) {
    let torpedo = w.water_weapon && !w.vlaunch && !w.ballistic && !w.beam_weapon
        && matches!(w.render_type, ta_data::RenderType::Model | ta_data::RenderType::Bomb);
    // (A vertically launched missile turns towards its target once it has climbed,
    // whatever its `guidance` says: TA's own all declare it, but Total Mayhem's nine
    // leave it out, its missile trucks', ships' and hovercraft's, its EMP and tactical
    // missiles and both nukes, which climbed straight up for ever or, leaving the tube
    // at rest and gathering speed only when guided, hung over their silos.)
    let trajectory = if w.dropped {
        Trajectory::Dropped
    } else if w.tracks || (w.guidance || w.vlaunch) && w.turn_rate > 0.0 {
        Trajectory::Guided
    } else if w.ballistic {
        Trajectory::Ballistic
    } else {
        Trajectory::Straight
    };
    (trajectory, torpedo)
}

/// What a weapon can hit: aircraft in flight, and what is on the ground or the water
/// ([`WeaponType::hits_air`], [`WeaponType::hits_ground`]).
fn reach(w: &ta_data::WeaponDef) -> (bool, bool) {
    let (trajectory, torpedo) = flight(w);
    (
        !w.interceptor && !torpedo && (w.to_air_weapon || matches!(trajectory, Trajectory::Straight | Trajectory::Guided)),
        !w.interceptor && !w.to_air_weapon,
    )
}

/// The unit types a player can field: each side's Commander, what it builds, what those build,
/// and so on. Every type, when no side names a Commander the data has.
fn fieldable(types: &[UnitType], data: &GameData) -> Vec<bool> {
    let mut queue: Vec<usize> = data.sides.iter().filter_map(|s| data.unit_id(&s.commander)).collect();
    if queue.is_empty() {
        return vec![true; types.len()];
    }
    let mut seen = vec![false; types.len()];
    while let Some(i) = queue.pop() {
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        queue.extend(types[i].ai_build_options.iter().copied().filter(|&o| !seen[o]));
        // (And what it upgrades into in place: Supreme Commander's tech 2 and 3 factories,
        // which nothing builds outright; and what its enhancements add to its menu.)
        queue.extend(types[i].upgrades_to.filter(|&o| !seen[o]));
        queue.extend(types[i].enhancements.iter().flat_map(|e| e.build_options.iter().copied()).filter(|&o| !seen[o]));
    }
    seen
}

/// A weapon's bad targets that cover every unit of the game data it could hit (in flight or
/// landed, for an aircraft) would leave it never firing of its own accord, which no unit of TA's
/// is made to do: TA's own data has no such weapon. Mods with tags of their own have them: Total
/// Mayhem's flak towers list `ALL`, which every one of its units carries, Escalation's anti-air
/// missiles a tag all of its aircraft carry (`NLND`, not a land unit), TA: Enhanced's Nightflower
/// `NOTSUB` on rockets that hit only aircraft. Until bad targets were held to (SIMULATION_VERSION
/// 72) those weapons took aircraft on, as their makers meant them to. Such a weapon's bad targets
/// are lifted: every target it can take on is one of them alike, so it takes on what it can.
fn lift_bad_targets_of_everything(types: &mut [UnitType], data: &GameData) {
    // (Only units a player can field count: Escalation's joke unit and mission-only units,
    // which nobody builds, lack the `ALL` its weapons list, and kept the Raptor's Starburst
    // Missiles, the Victory's rockets and others from ever firing of their own accord.)
    let lifted: Vec<(usize, usize)> = types
        .iter()
        .enumerate()
        .flat_map(|(i, t)| (0..MAX_WEAPONS).map(move |k| (i, k, t)))
        .filter(|&(_, k, t)| !t.weapon_bad_masks[k].is_empty())
        .filter_map(|(i, k, t)| {
            let (air, ground) = reach(&data.weapons[t.weapons[k]?]);
            // (An anti-missile hits no unit: its bad targets never come into it.)
            if !air && !ground {
                return None;
            }
            let left = types.iter().any(|u| {
                let hit = if u.locomotion == Locomotion::Air { air || ground } else { ground };
                u.fieldable && hit && !u.category_mask.intersects(&t.weapon_bad_masks[k])
            });
            (!left).then_some((i, k))
        })
        .collect();
    if !lifted.is_empty() {
        let names: Vec<String> = lifted.iter().map(|&(i, k)| format!("{} {}", types[i].name, k + 1)).collect();
        log::info!("{} weapons' bad targets are every unit they could hit: lifted ({})", lifted.len(), names.join(", "));
    }
    for (i, k) in lifted {
        types[i].weapon_bad_masks[k] = CategorySet::EMPTY;
    }
}

impl WeaponTypes {
    pub fn compile(data: &GameData) -> WeaponTypes {
        let tps = TICKS_PER_SECOND as f64;
        // (The units' categories, numbered as the unit types number them: whom a stun spares.)
        let categories = category_numbers(data);
        let types = data
            .weapons
            .iter()
            .enumerate()
            .map(|(id, w)| {
                let velocity = Fx::from_f64((w.velocity / tps).max(0.5));
                let (trajectory, torpedo) = flight(w);
                let (hits_air, hits_ground) = reach(w);
                let range = Fx::from_f64(w.range.max(1.0));
                // Missiles self-destruct after `flighttime`; on vertically launched missiles
                // `weapontimer` is the climb before guidance starts (gathering speed from their
                // start speed), elsewhere it doubles as the lifetime. Other projectiles fly until they have covered their range.
                // A torpedo runs at least that far too: TA's say a `weapontimer` of 3 s at 85 to
                // 110 px a second, against ranges of 375 to 650 (the submarines' 400, the advanced
                // torpedo launchers' 600 and 650), and died two fifths to three quarters of the way
                // to the end of their range.
                let covers_range = (((w.range / (w.velocity / tps).max(0.5)) * 1.6) as u32).saturating_add(10);
                let flight_ticks = if w.flight_time > 0.0 {
                    (w.flight_time * tps) as u32
                } else if w.weapon_timer > 0.0 && !w.vlaunch {
                    let timer = (w.weapon_timer * tps) as u32;
                    if torpedo { timer.max(covers_range) } else { timer }
                } else {
                    covers_range
                };
                let launch_ticks = if w.vlaunch { (w.weapon_timer.max(0.4) * tps) as u32 } else { 0 };
                let guided_ticks = if torpedo && w.flight_time <= 0.0 && w.weapon_timer > 0.0 { (w.weapon_timer * tps) as u32 } else { u32::MAX };
                WeaponType {
                    id,
                    name: w.name.clone(),
                    range,
                    reload_ticks: ((w.reload_time * tps).round() as u32).max(1),
                    velocity,
                    start_velocity: Fx::from_f64(w.start_velocity / tps),
                    acceleration: Fx::from_f64(w.acceleration / (tps * tps)),
                    turn_rate: (w.turn_rate / tps) as i32,
                    aoe_radius: Fx::from_f64((w.area_of_effect * 0.5).max(4.0)),
                    edge_effectiveness: Fx::from_f64(w.edge_effectiveness.clamp(0.0, 0.99)),
                    default_damage: Fx::from_f64(w.default_damage),
                    damage: w.damage.iter().filter_map(|(k, &v)| Some((data.unit_id(k)?, Fx::from_f64(v)))).collect(),
                    burst: w.burst.max(1),
                    burst_ticks: ((w.burst_rate * tps).round() as u32).max(1),
                    trajectory,
                    tolerance: (w.tolerance as i32).max(0),
                    spread: ((w.accuracy + w.spray_angle) as i32).max(0),
                    energy_per_shot: Fx::from_f64(w.energy_per_shot),
                    metal_per_shot: Fx::from_f64(w.metal_per_shot),
                    flight_ticks: flight_ticks.clamp(5, 30 * 600),
                    launch_ticks,
                    guided_ticks,
                    to_air: w.to_air_weapon,
                    hits_air,
                    hits_ground,
                    water: w.water_weapon,
                    torpedo,
                    command_fire: w.command_fire,
                    no_explode: w.no_explode,
                    vlaunch: w.vlaunch,
                    loft: if trajectory == Trajectory::Guided { Fx::from_f64(w.trajectory_height) } else { Fx::ZERO },
                    paralyzer: w.paralyzer,
                    line_of_sight: w.line_of_sight,
                    min_range: Fx::from_f64(w.min_range.min(1.0e9)),
                    stun: w.stuns().then(|| Stun {
                        ticks: ((w.paralyze_time.min(3600.0) * tps).round() as u64).max(1),
                        radius: (w.paralyze_radius > 0.0).then(|| Fx::from_f64(w.paralyze_radius.min(1.0e6))),
                        on_fire: w.paralyze_on_fire,
                        exempt: token_set(&categories, &w.paralyze_exempt),
                    }),
                    takeover: w.capture.as_ref().filter(|_| !w.paralyzer).map(|c| Takeover {
                        health: Fx::from_f64(c.health.clamp(0.0, 1.0)),
                        exempt: token_set(&categories, &c.exempt),
                        colors: c.colors,
                        spawns: crate::sim::spawns::compile_spawns(&c.spawns, "", data),
                    }),
                    def: w.clone(),
                }
            })
            .collect::<Vec<WeaponType>>();
        let mut by_name = FxHashMap::default();
        for w in &types {
            by_name.entry(w.name.clone()).or_insert(w.id);
        }
        WeaponTypes { types, by_name }
    }

    pub fn get(&self, id: usize) -> &WeaponType {
        &self.types[id]
    }

    /// The first weapon named exactly `name` (a unit's `ExplodeAs`, say).
    pub fn by_name(&self, name: &str) -> Option<&WeaponType> {
        self.by_name.get(name).map(|&i| &self.types[i])
    }
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn extreme_definition_dimensions_and_transport_sizes_compile_safely() {
        let doc = ta_formats::tdf::parse("[UNITINFO]{UnitName=HOSTILE;FootprintX=4294967295;FootprintZ=2;CanMove=1;MaxVelocity=1;TransportCapacity=1;TransportSize=4294967295;} [weapon]{Range=999999999999999;}");
        let mut data = GameData::load(&ta_vfs::Vfs::new());
        let mut unit = UnitDef::from_tdf(&doc.sections[0]).unwrap();
        // Directly constructed public definitions also pass through the compile guard.
        unit.footprint_x = u32::MAX;
        data.units.push(unit);
        data.weapons.push(ta_data::WeaponDef::from_tdf(&doc.sections[1]));
        let units = UnitTypes::compile(&data, &|_| None);
        let unit = &units.types[0];
        assert_eq!(unit.footprint, (ta_data::MAX_FOOTPRINT_SIDE, 2));
        assert_eq!(unit.blocking_cells.len(), ta_data::MAX_FOOTPRINT_SIDE as usize * 2);
        assert!(unit.can_carry(unit));
        assert_eq!(WeaponTypes::compile(&data).types[0].flight_ticks, 30 * 600);
    }
}

#[cfg(test)]
mod script_lookup_tests {
    use super::*;

    /// The smallest script `CobScript::parse` reads: one function named `function`, one piece.
    fn script(function: &str) -> Vec<u8> {
        let word = |b: &mut Vec<u8>, at: usize, n: u32| b[at..at + 4].copy_from_slice(&n.to_le_bytes());
        let (offsets, names, pieces, code_at) = (44, 48, 52, 56);
        let mut b = vec![0; code_at + 4];
        word(&mut b, 0, 4);
        word(&mut b, 4, 1);
        word(&mut b, 8, 1);
        word(&mut b, 12, 1);
        word(&mut b, 24, offsets);
        word(&mut b, 28, names);
        word(&mut b, 32, pieces);
        word(&mut b, 36, code_at as u32);
        word(&mut b, code_at, ta_formats::cob::op::RETURN);
        let at = b.len() as u32;
        word(&mut b, names as usize, at);
        b.extend_from_slice(function.as_bytes());
        b.push(0);
        let at = b.len() as u32;
        word(&mut b, pieces as usize, at);
        b.extend_from_slice(b"base\0");
        b
    }

    /// TA runs a unit's own script (`scripts/<UnitName>.cob`) whatever model it borrows, as TA:
    /// Enhanced's 35 units with another's model and scripts under their own names only show;
    /// a unit with no script of its own runs its model's (Escalation's xARMMLS).
    #[test]
    fn a_unit_runs_its_own_script_before_its_models() {
        let doc = ta_formats::tdf::parse(
            "[UNITINFO]{UnitName=Lender;Objectname=LENDER;} [UNITINFO]{UnitName=Borrower;Objectname=Lender;} \
             [UNITINFO]{UnitName=Copier;Objectname=lender;} [UNITINFO]{UnitName=Stray;Objectname=nobody;}",
        );
        let mut data = GameData::load(&ta_vfs::Vfs::new());
        data.units.extend(doc.sections.iter().map(|s| UnitDef::from_tdf(s).unwrap()));
        let files = |path: &str| match path {
            "scripts/lender.cob" => Some(script("LenderScript")),
            "scripts/borrower.cob" => Some(script("BorrowerScript")),
            _ => None,
        };
        let types = UnitTypes::compile(&data, &files);
        let runs = |name: &str| {
            let t = types.types.iter().find(|t| t.name == name).unwrap();
            t.script.as_ref().map(|s| s.script.functions[0].name.clone())
        };
        assert_eq!(runs("LENDER").as_deref(), Some("LenderScript"));
        assert_eq!(runs("BORROWER").as_deref(), Some("BorrowerScript"), "its own script, not its model's");
        assert_eq!(runs("COPIER").as_deref(), Some("LenderScript"), "no script of its own: its model's");
        assert_eq!(runs("STRAY"), None);
        let stray = &data.units[3];
        assert_eq!(stray.script_paths(), ["scripts/stray.cob", "scripts/nobody.cob"]);
        assert_eq!(stray.script_path(|_| false), "scripts/stray.cob", "a missing script is its own");
        assert_eq!(data.units[0].script_paths(), ["scripts/lender.cob"], "one name for both: one path");
    }
}

#[cfg(test)]
mod arc_tests {
    use super::WeaponArc;

    /// Degrees in angle units, as the arcs count them.
    fn units(degrees: f64) -> i32 {
        crate::fixed::wrap_angle((degrees * 65536.0 / 360.0).round() as i32)
    }

    /// How a unit slaved to a weapon turns for a target (`WeaponArc::turn_for`), in degrees: the
    /// heading from its front it brings the target to, the nearest within the arc and as near its
    /// front as its range says; none once it is so.
    fn turn(arc: &WeaponArc, degrees: f64) -> Option<f64> {
        arc.turn_for(units(degrees)).map(|g| (g as f64 * 360.0 / 65536.0 * 10.0).round() / 10.0)
    }

    /// Two degrees inside the arc and the range, where they leave room.
    #[test]
    fn a_slaved_unit_turns_to_bring_its_target_round() {
        // No range given: into the arc, by its nearer end.
        let riot = WeaponArc::of(0.0, 40.0, true, None);
        assert_eq!((turn(&riot, 37.0), turn(&riot, 39.0), turn(&riot, 90.0), turn(&riot, -90.0)), (None, Some(38.0), Some(38.0), Some(-38.0)));
        // A range within the arc (the Ythotha's left arm): within both, its arc's end nearer the
        // front on one side, the range's on the other.
        let arm = WeaponArc::of(5.8, 35.1, true, Some(30.0));
        assert_eq!((turn(&arm, 20.0), turn(&arm, -29.5), turn(&arm, 29.0)), (None, Some(-27.3), Some(28.0)));
        // A rear turret (a ship's, the range the front's): its target kept off the stern, turned
        // the nearer way.
        let rear = WeaponArc::of(180.0, 155.0, true, Some(140.0));
        assert_eq!((turn(&rear, 120.0), turn(&rear, 170.0), turn(&rear, -160.0)), (None, Some(138.0), Some(-138.0)));
        // An arc the range does not reach: the range is not kept.
        let side = WeaponArc::of(90.0, 20.0, true, Some(30.0));
        assert_eq!((turn(&side, 100.0), turn(&side, 0.0)), (None, Some(72.0)));
        // Arcs too narrow for the margin: just within them.
        let narrow = WeaponArc::of(10.0, 1.0, true, Some(30.0));
        assert_eq!((turn(&narrow, 10.5), turn(&narrow, 0.0)), (None, Some(9.0)));
        let unmet = WeaponArc::of(40.0, 15.0, true, Some(26.0));
        assert_eq!((turn(&unmet, 25.5), turn(&unmet, 0.0)), (None, Some(25.0)));
    }
}
