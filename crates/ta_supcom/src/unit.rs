//! Supreme Commander's units as their blueprints describe them (`units/<id>/<id>_unit.bp`, read
//! with [`crate::lua`]): who makes them, what they cost, how they move, see and fight, and the
//! meshes, textures and animations they are drawn with. The values are the game's own: health,
//! mass and energy as written, distances and sizes in grid squares (ogrids), speeds in ogrids a
//! second, turns in degrees (a second), times in seconds. The whole table is kept too
//! ([`UnitBlueprint::table`]) for what is not read here.

use crate::lua::{self, Table, Value};
use crate::{Error, Result};

/// The four factions of Forged Alliance; a blueprint of another (the campaign's, civilians')
/// keeps its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Faction {
    Uef,
    Cybran,
    Aeon,
    Seraphim,
    Other(String),
}

impl Default for Faction {
    fn default() -> Faction {
        Faction::Other(String::new())
    }
}

impl Faction {
    pub const PLAYABLE: [Faction; 4] = [Faction::Uef, Faction::Cybran, Faction::Aeon, Faction::Seraphim];

    fn of(name: &str) -> Faction {
        match name.to_ascii_lowercase().as_str() {
            "uef" => Faction::Uef,
            "cybran" => Faction::Cybran,
            "aeon" => Faction::Aeon,
            "seraphim" => Faction::Seraphim,
            _ => Faction::Other(name.to_string()),
        }
    }

    /// The faction's name as the game writes it.
    pub fn name(&self) -> &str {
        match self {
            Faction::Uef => "UEF",
            Faction::Cybran => "Cybran",
            Faction::Aeon => "Aeon",
            Faction::Seraphim => "Seraphim",
            Faction::Other(name) => name,
        }
    }
}

/// How a unit moves (`Physics.MotionType`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    /// Structures.
    #[default]
    None,
    Land,
    /// Walks on land and the sea bed (`RULEUMT_Amphibious`, and the frigate-legged
    /// `RULEUMT_AmphibiousFloating`).
    Amphibious,
    Hover,
    /// Ships on the surface.
    Water,
    /// Submarines (`RULEUMT_SurfacingSub`).
    Sub,
    Air,
}

impl Motion {
    fn of(name: &str) -> Motion {
        match name.to_ascii_lowercase().as_str() {
            "ruleumt_land" => Motion::Land,
            "ruleumt_amphibious" | "ruleumt_amphibiousfloating" => Motion::Amphibious,
            "ruleumt_hover" => Motion::Hover,
            "ruleumt_water" => Motion::Water,
            "ruleumt_surfacingsub" => Motion::Sub,
            "ruleumt_air" => Motion::Air,
            _ => Motion::None,
        }
    }
}

/// A unit's tier: tech 1 to 3, experimental, or a commander (ACU or support commander).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tech {
    T1,
    T2,
    T3,
    Experimental,
    Commander,
}

/// Where a unit may be built and stand (`Physics.BuildOnLayerCaps`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    pub land: bool,
    pub water: bool,
    pub seabed: bool,
    pub sub: bool,
    pub air: bool,
}

/// What a unit sees and hides (`Intel`, ogrids).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Intel {
    pub vision: f64,
    pub water_vision: f64,
    pub radar: f64,
    pub sonar: f64,
    pub omni: f64,
    pub radar_stealth: bool,
    pub sonar_stealth: bool,
    pub cloak: bool,
    /// The radii of the radar and sonar stealth fields it gives the units round it
    /// (`RadarStealthFieldRadius`, `SonarStealthFieldRadius`), and of its jamming (`JamRadius`, a
    /// number or its table's `Max`: where its false blips go out to).
    pub radar_field: f64,
    pub sonar_field: f64,
    pub jam: f64,
    /// How far round the place it views it sees (`RemoteViewingRadius`: the Eye of Rhianne's).
    pub remote_view: f64,
}

/// A rack of barrels (`RackBones`): the bone that recoils and the muzzles shots leave from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rack {
    pub rack: String,
    pub muzzles: Vec<String>,
    /// Its muzzles are the missiles drawn on it (`HideMuzzle`): each hidden as its shot leaves,
    /// shown again as the next is loaded (Forged Alliance's `defaultweapons.lua`: hidden just
    /// before the projectile is made, shown as the next muzzle charges and when the weapon is
    /// idle).
    pub hide_muzzle: bool,
}

/// A weapon (an entry of `Weapon`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeaponBlueprint {
    pub label: String,
    /// `WeaponCategory`: 'Direct Fire', 'Indirect Fire', 'Anti Air', 'Missile', 'Bomb',
    /// 'Anti Navy', 'Defense', 'Death', 'Kamikaze', 'Direct Fire Naval', 'Direct Fire Experimental'...
    pub category: String,
    pub display_name: String,
    pub damage: f64,
    pub damage_radius: f64,
    pub damage_type: String,
    pub max_radius: f64,
    pub min_radius: f64,
    /// Shots a second (of a whole salvo).
    pub rate_of_fire: f64,
    pub muzzle_velocity: f64,
    /// `BallisticArc`: 'RULEUBA_None', 'RULEUBA_LowArc', 'RULEUBA_HighArc'.
    pub ballistic_arc: String,
    pub salvo_size: u32,
    pub salvo_delay: f64,
    pub projectile: Option<String>,
    /// For each layer the unit may be on, what it may shoot at (`FireTargetLayerCapsTable`, the
    /// layers as written: 'Land|Water|Seabed').
    pub target_layers: Vec<(String, String)>,
    pub turreted: bool,
    pub yaw_bone: Option<String>,
    pub pitch_bone: Option<String>,
    pub muzzle_bone: Option<String>,
    /// A second barrel its aim pitches as it pitches the first (`TurretBoneDualPitch`), and the
    /// muzzle at its end (`TurretBoneDualMuzzle`), where the blueprint names them (Forged
    /// Alliance's `weapon.lua` `SetupTurret` aims each of the two with a manipulator of its own,
    /// `TurretDualManipulators`).
    pub dual_pitch_bone: Option<String>,
    pub dual_muzzle_bone: Option<String>,
    pub dual_manipulators: bool,
    /// Its racks follow its pitch bone (`RackSlavedToTurret`: `SetupTurret` slaves each rack bone
    /// that is not the pitch bone to it).
    pub racks_slaved: bool,
    pub racks: Vec<Rack>,
    pub rack_recoil: f64,
    /// The turret's arc (`TurretYaw` either side of `TurretYawRange`, degrees) and speed
    /// (degrees a second), and the same up and down.
    pub yaw: (f64, f64),
    pub yaw_speed: f64,
    /// It fires the way its unit's body faces, which turns to bring it to bear (`SlavedToBody`:
    /// ships' turrets, the Riptide's riot guns, the Ythotha's arms, the fighters' guns).
    pub slaved_to_body: bool,
    /// How near its front such a weapon's unit turns to bring its target, degrees either side
    /// (`SlavedToBodyArcRange`: as a rule its `TurretYawRange` less 5, its turret clear of the end
    /// of its turn).
    pub slaved_arc_range: Option<f64>,
    /// Its shots meet the units of its side and its allies (`CollideFriendly`: `false` in nearly all
    /// of Forged Alliance's weapons, which pass through them); none given, as written nowhere but
    /// death explosions.
    pub collide_friendly: Option<bool>,
    /// Its blasts hurt its own unit (`DamageSelf`: never given in Forged Alliance's, off).
    pub damage_self: bool,
    pub pitch: (f64, f64),
    pub pitch_speed: f64,
    pub firing_tolerance: f64,
    /// A beam's life in seconds (0: not a beam; a continuous beam keeps firing).
    pub beam_lifetime: f64,
    pub continuous_beam: bool,
    /// Energy each salvo needs before it fires.
    pub energy_required: f64,
    pub energy_drain: f64,
    /// A strategic missile's: its rings of damage (`NukeInnerRingDamage`...); none otherwise.
    pub nuke: Option<Nuke>,
    /// Needs to be ordered to fire (`ManualFire`: the commanders' overcharge, a launcher's
    /// strategic missile).
    pub manual_fire: bool,
    /// Its racks all fire at each shot (`RackFireTogether`), rather than one a shot in turn.
    pub racks_together: bool,
    /// Seconds it waits once every rack has fired (`RackSalvoReloadTime`), charges before a
    /// salvo (`RackSalvoChargeTime`) and before each muzzle fires (`MuzzleChargeDelay`).
    pub rack_reload: f64,
    pub rack_charge: f64,
    pub muzzle_charge: f64,
    /// Damage over time: `Damage` dealt `DoTPulses` times over `DoTTime` seconds (no time, once).
    pub dot_time: f64,
    pub dot_pulses: u32,
    /// A beam hits every `BeamCollisionDelay` seconds and a tick (0.1 s).
    pub beam_collision_delay: f64,
    /// Fires projectiles its launcher builds and stores (`CountedProjectile`: missiles), at most
    /// `MaxProjectileStorage` of them.
    pub counted: bool,
    pub max_storage: u32,
    /// What it may aim at alone (`TargetRestrictOnlyAllow`: 'TACTICAL MISSILE', 'AIR'...), as
    /// written.
    pub only_allow: String,
    /// It unpacks before it fires (`WeaponUnpacks`): see [`Unpack`].
    pub unpack: Option<Unpack>,
    /// Its projectile's blueprint (`ProjectileId`'s), where the game has it.
    pub shot: Option<crate::projectile::ProjectileBlueprint>,
    /// What its projectile splits into as it lands, all its splits followed (the Salvation's
    /// shell into six, each of those into six more: 36 pieces, each with the shell's damage).
    pub split: Option<Split>,
    /// How it looks in TA Reborn's keys (its effects, its shot's colours, its projectile's
    /// model), where the factions' effects were made: `factions::effects`.
    pub look: Option<crate::factions::effects::Look>,
    pub table: Table,
}

/// How a weapon that unpacks before it fires does (`WeaponUnpacks = true`; Forged Alliance's
/// `lua/sim/defaultweapons.lua`, its `WeaponUnpackingState` and `WeaponPackingState`): given a
/// target it plays its unpack animation (`WeaponUnpackAnimation`, at `WeaponUnpackAnimationRate`)
/// and fires once it is done; with none left (or, a weapon whose missiles are counted, once it has
/// fired) it waits `WeaponRepackTimeout` seconds and plays the animation back. One that locks its
/// unit's motion (`WeaponUnpackLocksMotion`) keeps the unit where it stands from the moment it
/// starts unpacking until it is packed up again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unpack {
    /// The animation (the game's path, lower case); none named, it unpacks at once.
    pub animation: Option<String>,
    pub rate: f64,
    pub repack: f64,
    pub locks_motion: bool,
}

/// One of a factory's roll-off points (`Physics.RollOffPoints`): where a unit it makes is sent
/// as it is done (ogrids from the factory's middle: `X`, `Z`; `Y` is never other than 0), and how
/// its build bone is turned for it as it is built (`UnitSpin`, degrees by the right hand about y:
/// 90 towards +x). The factory takes the one nearest its rally point (`CalculateRollOffPoint`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RollOffPoint {
    pub x: f64,
    pub z: f64,
    pub spin: f64,
}

/// A projectile's pieces once it has split, all the way down: how many reach the ground, and the
/// share of the projectile's damage each deals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    pub pieces: u32,
    pub share: f64,
}

impl WeaponBlueprint {
    /// How many times its projectile's damage lands for each one fired: its pieces, each with its
    /// share (1 for a projectile that does not split).
    pub fn hits_per_shot(&self) -> f64 {
        self.split.map_or(1.0, |s| s.pieces as f64 * s.share)
    }

    /// How many times its `Damage` is dealt for each hit: its damage over time's pulses (1 without).
    pub fn pulses(&self) -> f64 {
        if self.dot_time > 0.0 { self.dot_pulses.max(1) as f64 } else { 1.0 }
    }
}

/// A strategic missile's two rings of damage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nuke {
    pub inner_damage: f64,
    pub inner_radius: f64,
    pub outer_damage: f64,
    pub outer_radius: f64,
}

/// A level of detail of the mesh: the mesh and its textures (game paths, lower case), and the
/// distance it is drawn to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lod {
    pub mesh: String,
    pub albedo: String,
    pub specular: String,
    pub normals: String,
    pub cutoff: f64,
    /// How the game shades it (`ShaderName`: `Unit`, `Insect`, `Aeon`, `Seraphim`...), which
    /// says what its textures' channels hold (docs/SUPCOM_UNITS.md); empty where none is named.
    pub shader: String,
}

/// How a unit is drawn (`Display`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Display {
    /// Mesh units to ogrids.
    pub uniform_scale: f64,
    pub lods: Vec<Lod>,
    /// The walk (and how many times faster than its frames it plays at full speed).
    pub walk: Option<(String, f64)>,
    pub deaths: Vec<String>,
    pub build_attach_bone: Option<String>,
    /// The turn its factory's build bone is given for it, whichever roll-off point it takes
    /// (`ForcedBuildSpin`, degrees by the right hand about y as a point's `UnitSpin`): the long
    /// transports and gunships, built along their air factories' platforms.
    pub forced_build_spin: Option<f64>,
    /// Every animation it names by a key of its own (`AnimationOpen`, `AnimationUpgrade`,
    /// `LoopingAnimation`...: the key and the path, lower case), which its classes and its script
    /// play as it works ([`crate::motions`]).
    pub animations: Vec<(String, String)>,
}

impl Display {
    /// The animation its key `key` names (any case).
    pub fn animation(&self, key: &str) -> Option<&str> {
        self.animations.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, path)| path.as_str())
    }
}

/// What its wreck is worth (`Wreckage`): shares of its cost and its health.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wreckage {
    pub mass: f64,
    pub energy: f64,
    pub health: f64,
}

/// A drone a structure keeps (`Economy.EngineeringPods`: the UEF's Kennel's), as its own blueprint
/// gives it: its build power and how far round its station it looks for work (`AI.GuardScanRadius`,
/// ogrids); the bone it is made at (`PodAttachpoint`); and its price and build time, for making one
/// lost again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pod {
    pub id: String,
    pub build_rate: f64,
    pub reach: f64,
    pub bone: String,
    pub cost_mass: f64,
    pub cost_energy: f64,
    pub build_time: f64,
}

/// A unit's blueprint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnitBlueprint {
    /// Its folder's name (`UEL0201`), as the archive writes it.
    pub id: String,
    pub faction: Faction,
    pub name: String,
    pub description: String,
    pub categories: Vec<String>,
    pub tech: Option<Tech>,
    pub health: f64,
    pub regen: f64,
    pub cost_mass: f64,
    pub cost_energy: f64,
    pub build_time: f64,
    pub build_rate: f64,
    /// What it builds (`Economy.BuildableCategory`): each entry the categories a unit must all
    /// have ('BUILTBYTIER1ENGINEER UEF').
    pub buildable: Vec<String>,
    pub production_mass: f64,
    pub production_energy: f64,
    pub upkeep_energy: f64,
    pub storage_mass: f64,
    pub storage_energy: f64,
    pub motion: Motion,
    pub max_speed: f64,
    pub max_speed_reverse: f64,
    /// Its speed's share on land and in the water (`Physics.LandSpeedMultiplier`,
    /// `WaterSpeedMultiplier`; none given, its whole): the Salem's half on land, the Megalith's
    /// quarter more on the sea bed, each set by its script as it changes layer.
    pub land_speed: Option<f64>,
    pub water_speed: Option<f64>,
    pub acceleration: f64,
    pub brake: f64,
    pub turn_rate: f64,
    pub layers: Layers,
    pub size: [f64; 3],
    pub footprint: Option<[f64; 2]>,
    pub skirt: Option<[f64; 2]>,
    /// A factory's roll-off points (`Physics.RollOffPoints`), in their order.
    pub roll_off: Vec<RollOffPoint>,
    pub max_slope: Option<f64>,
    pub elevation: Option<f64>,
    pub max_airspeed: Option<f64>,
    pub intel: Intel,
    pub weapons: Vec<WeaponBlueprint>,
    pub display: Display,
    /// The bones an engineer aims its build beam with, and those the beams leave from.
    pub build_bones: Option<(Option<String>, Option<String>, Vec<String>)>,
    pub wreckage: Option<Wreckage>,
    pub upgrades_to: Option<String>,
    pub upgrades_from: Option<String>,
    /// Made only by upgrading a unit a player can make: no builder's lists name it (it has no
    /// `BUILTBY…` category), and a unit of its faction a player makes, with build power, upgrades
    /// into it (`General.UpgradesTo`), as the Kennel's and the Hives' later tiers and the Cybran
    /// shield generator's are made. Set by [`catalogue`], which knows them all.
    pub upgrade_only: bool,
    /// The table of what it gives the structures beside it (`Adjacency =
    /// 'T1PowerGeneratorAdjacencyBuffs'`: `crate::adjacency`).
    pub adjacency: Option<String>,
    /// Its drones (`Economy.EngineeringPods`), with what their blueprints say (set by
    /// [`catalogue`]).
    pub pods: Vec<Pod>,
    /// A drone of a unit a player can make (a station's `EngineeringPods`, or what a commander's
    /// enhancement makes: the UEF's pods), made with it (set by [`catalogue`]).
    pub drone: bool,
    /// The bone it builds its units at: its blueprint's `Display.BuildAttachBone`, else its
    /// script's `BuildAttachBone` (Forged Alliance's factories that move name theirs there).
    pub build_bone: Option<String>,
    pub transport_class: Option<u32>,
    /// What its script switches off as it is made (`units/<id>/<id>_script.lua`).
    pub birth: crate::behaviour::Birth,
    /// What its script's `CreateEnhancement` does for each enhancement it names.
    pub enhancement_scripts: Vec<crate::behaviour::EnhancementScript>,
    /// What its script spins, slides and plays as it works.
    pub motions: crate::motions::Motions,
    /// What its script says of the abilities TA Reborn plays (its weapon toggle, its stuns, its
    /// remote viewing: [`crate::abilities`]).
    pub abilities: crate::abilities::Scripted,
    pub table: Table,
}

impl UnitBlueprint {
    /// Whether it has the category `name` (any case).
    pub fn is(&self, name: &str) -> bool {
        self.categories.iter().any(|c| c.eq_ignore_ascii_case(name))
    }

    /// Whether a player may make it in Forged Alliance's skirmish: of one of the four factions,
    /// in the game (not the campaign's own), and built by something (its `BUILTBY…` categories,
    /// an air transport's `TRANSPORTBUILTBY…`), or a commander, or made by upgrading such a unit
    /// ([`UnitBlueprint::upgrade_only`]: the tech 3 Kennel, the Hives of tech 2 and 3, which nothing
    /// builds).
    pub fn playable(&self) -> bool {
        self.built_by_something() || self.upgrade_only || self.drone
    }

    /// [`UnitBlueprint::playable`] by its own categories alone: built by something, or a commander.
    fn built_by_something(&self) -> bool {
        Faction::PLAYABLE.contains(&self.faction)
            && self.in_the_game()
            && (self.is("COMMAND")
                || self.categories.iter().any(|c| {
                    let c = c.to_ascii_uppercase();
                    c.starts_with("BUILTBY") || c.starts_with("TRANSPORTBUILTBY")
                }))
    }

    /// Of the game rather than its campaign alone (`PRODUCTSC1`, `PRODUCTFA`).
    fn in_the_game(&self) -> bool {
        self.is("PRODUCTSC1") || self.is("PRODUCTFA")
    }

    /// Its size class among structures (`SIZE4` to `SIZE20`: how many of the smallest structures
    /// fit round it, side by side), which says which of a neighbour's adjacency bonuses it takes
    /// (`crate::adjacency`). None for a unit without one (walls, the engineering stations).
    pub fn size_class(&self) -> Option<u32> {
        self.categories.iter().find_map(|c| crate::adjacency::size_of(c))
    }

    /// Whether a builder whose `buildable` holds `expression` ('BUILTBYTIER1ENGINEER UEF') may
    /// make this unit: it has every category the expression names.
    pub fn matches(&self, expression: &str) -> bool {
        let mut any = false;
        for word in expression.split_whitespace() {
            any = true;
            if !self.is(word) {
                return false;
            }
        }
        any
    }
}

/// Reads a unit blueprint: `id` is its folder's name, `text` the file.
pub fn parse(id: &str, text: &str) -> Result<UnitBlueprint> {
    let statements = lua::parse(text)?;
    let table = statements
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("UnitBlueprint"))
        .and_then(|(_, value)| value.table())
        .ok_or_else(|| Error::Format(format!("{id}: no UnitBlueprint")))?
        .clone();
    let num = |path: &[&str], key: &str| -> Option<f64> { table.path(path).and_then(|t| t.get_ci(key)).and_then(Value::num) };
    let text_at = |path: &[&str], key: &str| -> Option<String> { table.path(path).and_then(|t| t.get_ci(key)).and_then(Value::str).map(str::to_string) };
    let general = |key: &str| text_at(&["General"], key);
    let categories: Vec<String> = table.get_ci("Categories").and_then(Value::table).map(|t| t.array.iter().filter_map(Value::str).map(str::to_string).collect()).unwrap_or_default();
    let has = |name: &str| categories.iter().any(|c| c.eq_ignore_ascii_case(name));
    let tech = if has("COMMAND") || has("SUBCOMMANDER") {
        Some(Tech::Commander)
    } else if has("EXPERIMENTAL") {
        Some(Tech::Experimental)
    } else if has("TECH3") {
        Some(Tech::T3)
    } else if has("TECH2") {
        Some(Tech::T2)
    } else if has("TECH1") {
        Some(Tech::T1)
    } else {
        None
    };
    let layers = table.path(&["Physics", "BuildOnLayerCaps"]).map_or_else(Layers::default, |t| {
        let on = |k: &str| t.get_ci(k).and_then(Value::bool).unwrap_or(false);
        Layers { land: on("LAYER_Land"), water: on("LAYER_Water"), seabed: on("LAYER_Seabed"), sub: on("LAYER_Sub"), air: on("LAYER_Air") }
    });
    let size = [num(&[], "SizeX").unwrap_or(1.0), num(&[], "SizeY").unwrap_or(1.0), num(&[], "SizeZ").unwrap_or(1.0)];
    let footprint = num(&["Footprint"], "SizeX").zip(num(&["Footprint"], "SizeZ")).map(|(x, z)| [x, z]);
    let skirt = num(&["Physics"], "SkirtSizeX").zip(num(&["Physics"], "SkirtSizeZ")).map(|(x, z)| [x, z]);
    let roll_off = table
        .path(&["Physics", "RollOffPoints"])
        .map(|t| {
            t.array
                .iter()
                .filter_map(Value::table)
                .map(|p| {
                    let n = |k: &str| p.get_ci(k).and_then(Value::num).unwrap_or(0.0);
                    RollOffPoint { x: n("X"), z: n("Z"), spin: n("UnitSpin") }
                })
                .collect()
        })
        .unwrap_or_default();
    let intel = table.get_ci("Intel").and_then(Value::table).map_or_else(Intel::default, |t| {
        let n = |k: &str| t.get_ci(k).and_then(Value::num).unwrap_or(0.0);
        let b = |k: &str| t.get_ci(k).and_then(Value::bool).unwrap_or(false);
        Intel {
            vision: n("VisionRadius"),
            water_vision: n("WaterVisionRadius"),
            radar: n("RadarRadius"),
            sonar: n("SonarRadius"),
            omni: n("OmniRadius"),
            radar_stealth: b("RadarStealth"),
            sonar_stealth: b("SonarStealth"),
            cloak: b("Cloak"),
            radar_field: n("RadarStealthFieldRadius"),
            sonar_field: n("SonarStealthFieldRadius"),
            // (A table of how near and how far its blips go: `{ Max = 26, Min = 26 }`.)
            jam: t.get_ci("JamRadius").and_then(|j| j.num().or_else(|| j.table().and_then(|j| j.get_ci("Max")).and_then(Value::num))).unwrap_or(0.0),
            remote_view: n("RemoteViewingRadius"),
        }
    });
    let weapons = table.get_ci("Weapon").and_then(Value::table).map(|t| t.array.iter().filter_map(Value::table).map(weapon).collect()).unwrap_or_default();
    let buildable = table.path(&["Economy"]).and_then(|t| t.get_ci("BuildableCategory")).and_then(Value::table).map(|t| t.array.iter().filter_map(Value::str).map(str::to_string).collect()).unwrap_or_default();
    let display = display(id, table.get_ci("Display").and_then(Value::table));
    let build_bones = table.path(&["General", "BuildBones"]).map(|t| {
        let s = |k: &str| t.get_ci(k).and_then(Value::str).map(str::to_string);
        let effects = t.get_ci("BuildEffectBones").and_then(Value::table).map(|t| t.array.iter().filter_map(Value::str).map(str::to_string).collect()).unwrap_or_default();
        (s("YawBone"), s("PitchBone"), effects)
    });
    let wreckage = table.get_ci("Wreckage").and_then(Value::table).map(|t| {
        let n = |k: &str| t.get_ci(k).and_then(Value::num).unwrap_or(0.0);
        Wreckage { mass: n("MassMult"), energy: n("EnergyMult"), health: n("HealthMult") }
    });
    let blueprint_id = |s: Option<String>| s.filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string());
    // (Its drones by their blueprints' ids: what they are, `catalogue` reads.)
    let pods = table
        .path(&["Economy", "EngineeringPods"])
        .map(|t| {
            t.array
                .iter()
                .filter_map(Value::table)
                .filter_map(|p| {
                    let bone = p.get_ci("PodAttachpoint").and_then(Value::str).unwrap_or("").trim().to_string();
                    p.get_ci("PodUnitID").and_then(Value::str).map(|id| Pod { id: id.trim().to_ascii_uppercase(), bone, ..Pod::default() })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(UnitBlueprint {
        id: id.to_string(),
        faction: Faction::of(&general("FactionName").unwrap_or_default()),
        name: strip_loc(&general("UnitName").unwrap_or_default()),
        description: strip_loc(&text_at(&[], "Description").unwrap_or_default()),
        tech,
        health: num(&["Defense"], "MaxHealth").or_else(|| num(&["Defense"], "Health")).unwrap_or(1.0),
        regen: num(&["Defense"], "RegenRate").unwrap_or(0.0),
        cost_mass: num(&["Economy"], "BuildCostMass").unwrap_or(0.0),
        cost_energy: num(&["Economy"], "BuildCostEnergy").unwrap_or(0.0),
        build_time: num(&["Economy"], "BuildTime").unwrap_or(0.0),
        build_rate: num(&["Economy"], "BuildRate").unwrap_or(0.0),
        buildable,
        production_mass: num(&["Economy"], "ProductionPerSecondMass").unwrap_or(0.0),
        production_energy: num(&["Economy"], "ProductionPerSecondEnergy").unwrap_or(0.0),
        upkeep_energy: num(&["Economy"], "MaintenanceConsumptionPerSecondEnergy").unwrap_or(0.0),
        storage_mass: num(&["Economy"], "StorageMass").unwrap_or(0.0),
        storage_energy: num(&["Economy"], "StorageEnergy").unwrap_or(0.0),
        motion: Motion::of(&text_at(&["Physics"], "MotionType").unwrap_or_default()),
        max_speed: num(&["Physics"], "MaxSpeed").unwrap_or(0.0),
        max_speed_reverse: num(&["Physics"], "MaxSpeedReverse").unwrap_or(0.0),
        land_speed: num(&["Physics"], "LandSpeedMultiplier"),
        water_speed: num(&["Physics"], "WaterSpeedMultiplier"),
        acceleration: num(&["Physics"], "MaxAcceleration").unwrap_or(0.0),
        brake: num(&["Physics"], "MaxBrake").unwrap_or(0.0),
        turn_rate: num(&["Physics"], "TurnRate").unwrap_or(0.0),
        layers,
        size,
        footprint,
        skirt,
        roll_off,
        max_slope: num(&["Footprint"], "MaxSlope"),
        elevation: num(&["Physics"], "Elevation"),
        max_airspeed: num(&["Air"], "MaxAirspeed"),
        intel,
        weapons,
        display,
        build_bones,
        wreckage,
        upgrades_to: blueprint_id(general("UpgradesTo")),
        upgrades_from: blueprint_id(general("UpgradesFrom")),
        upgrade_only: false,
        adjacency: blueprint_id(text_at(&[], "Adjacency")),
        pods,
        drone: false,
        build_bone: None,
        transport_class: num(&["Transport"], "TransportClass").map(|n| n as u32),
        birth: crate::behaviour::Birth::default(),
        enhancement_scripts: Vec::new(),
        motions: crate::motions::Motions::default(),
        abilities: crate::abilities::Scripted::default(),
        categories,
        table,
    })
}

fn weapon(t: &Table) -> WeaponBlueprint {
    let n = |k: &str| t.get_ci(k).and_then(Value::num).unwrap_or(0.0);
    let s = |k: &str| t.get_ci(k).and_then(Value::str).map(str::to_string).filter(|s| !s.is_empty());
    let b = |k: &str| t.get_ci(k).and_then(Value::bool).unwrap_or(false);
    let racks = t
        .get_ci("RackBones")
        .and_then(Value::table)
        .map(|r| {
            r.array
                .iter()
                .filter_map(Value::table)
                .map(|rack| Rack {
                    rack: rack.get_ci("RackBone").and_then(Value::str).unwrap_or_default().to_string(),
                    muzzles: rack.get_ci("MuzzleBones").and_then(Value::table).map(|m| m.array.iter().filter_map(Value::str).map(str::to_string).collect()).unwrap_or_default(),
                    hide_muzzle: rack.get_ci("HideMuzzle").and_then(Value::bool).unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();
    let target_layers = t.get_ci("FireTargetLayerCapsTable").and_then(Value::table).map(|l| l.fields.iter().filter_map(|(k, v)| Some((k.clone(), v.str()?.to_string()))).collect()).unwrap_or_default();
    let nuke = t.get_ci("NukeInnerRingDamage").and_then(Value::num).map(|inner_damage| Nuke {
        inner_damage,
        inner_radius: n("NukeInnerRingRadius"),
        outer_damage: n("NukeOuterRingDamage"),
        outer_radius: n("NukeOuterRingRadius"),
    });
    WeaponBlueprint {
        label: s("Label").unwrap_or_default(),
        category: s("WeaponCategory").unwrap_or_default(),
        display_name: s("DisplayName").unwrap_or_default(),
        damage: n("Damage"),
        damage_radius: n("DamageRadius"),
        damage_type: s("DamageType").unwrap_or_default(),
        max_radius: n("MaxRadius"),
        min_radius: n("MinRadius"),
        rate_of_fire: n("RateOfFire"),
        muzzle_velocity: n("MuzzleVelocity"),
        ballistic_arc: s("BallisticArc").unwrap_or_default(),
        salvo_size: n("MuzzleSalvoSize").max(1.0) as u32,
        salvo_delay: n("MuzzleSalvoDelay"),
        projectile: s("ProjectileId").map(|p| p.to_ascii_lowercase()),
        target_layers,
        turreted: b("Turreted"),
        yaw_bone: s("TurretBoneYaw"),
        pitch_bone: s("TurretBonePitch"),
        muzzle_bone: s("TurretBoneMuzzle"),
        dual_pitch_bone: s("TurretBoneDualPitch"),
        dual_muzzle_bone: s("TurretBoneDualMuzzle"),
        dual_manipulators: b("TurretDualManipulators"),
        racks_slaved: b("RackSlavedToTurret"),
        racks,
        rack_recoil: n("RackRecoilDistance"),
        yaw: (n("TurretYaw"), n("TurretYawRange")),
        yaw_speed: n("TurretYawSpeed"),
        slaved_to_body: b("SlavedToBody"),
        slaved_arc_range: t.get_ci("SlavedToBodyArcRange").and_then(Value::num),
        collide_friendly: t.get_ci("CollideFriendly").and_then(Value::bool),
        damage_self: b("DamageSelf"),
        pitch: (n("TurretPitch"), n("TurretPitchRange")),
        pitch_speed: n("TurretPitchSpeed"),
        firing_tolerance: n("FiringTolerance"),
        beam_lifetime: n("BeamLifetime"),
        continuous_beam: b("ContinuousBeam"),
        energy_required: n("EnergyRequired"),
        energy_drain: n("EnergyDrainPerSecond"),
        nuke,
        // (`ManualFire = 1` in some, `true` in others.)
        manual_fire: b("ManualFire") || n("ManualFire") > 0.0,
        racks_together: b("RackFireTogether"),
        rack_reload: n("RackSalvoReloadTime"),
        rack_charge: n("RackSalvoChargeTime"),
        muzzle_charge: n("MuzzleChargeDelay"),
        dot_time: n("DoTTime"),
        dot_pulses: n("DoTPulses").max(0.0) as u32,
        beam_collision_delay: n("BeamCollisionDelay"),
        counted: b("CountedProjectile"),
        max_storage: n("MaxProjectileStorage").max(0.0) as u32,
        only_allow: s("TargetRestrictOnlyAllow").unwrap_or_default(),
        unpack: b("WeaponUnpacks").then(|| Unpack {
            animation: s("WeaponUnpackAnimation").map(|a| a.trim().trim_start_matches('/').to_ascii_lowercase()),
            rate: t.get_ci("WeaponUnpackAnimationRate").and_then(Value::num).filter(|r| *r > 0.0).unwrap_or(1.0),
            repack: n("WeaponRepackTimeout").max(0.0),
            locks_motion: b("WeaponUnpackLocksMotion"),
        }),
        shot: None,
        split: None,
        look: None,
        table: t.clone(),
    }
}

fn display(id: &str, t: Option<&Table>) -> Display {
    display_of(format!("units/{0}/{0}", id.to_ascii_lowercase()), t)
}

/// How a blueprint says it is drawn (its `Display`, `t`), `own` the folder and name of its own
/// files (`units/uel0201/uel0201`, `projectiles/tifmissilecruise03/tifmissilecruise03`): its
/// levels of detail with the files they name, its own where they name none, as the game reads
/// them. A projectile drawn with another's mesh names it so: the Flapjack's missile,
/// TIFMissileCruise03, is TIFMissileCruise01's mesh and paint, not the larger mesh in its folder.
/// A file named without a folder is the blueprint's own (`ueb2301_lod1_albedo.dds`, as nearly
/// every far level names its paint).
pub(crate) fn display_of(own: String, t: Option<&Table>) -> Display {
    let Some(t) = t else { return Display { uniform_scale: 1.0, lods: default_lods(&own), ..Display::default() } };
    let folder = own.trim_start_matches('/').rsplit_once('/').map_or(String::new(), |(f, _)| f.to_string());
    // A unit drawn with another's mesh names its blueprint (`/Units/URL0101/URL0101_mesh.bp`, a
    // prop's for the walls); `<none>`: nothing drawn (the concrete pads).
    let stem = match t.get_ci("MeshBlueprint").and_then(Value::str).map(|m| m.trim().trim_start_matches('/').to_ascii_lowercase()) {
        Some(m) if m.starts_with('<') => return Display { uniform_scale: t.get_ci("UniformScale").and_then(Value::num).unwrap_or(1.0), ..Display::default() },
        Some(m) => match m.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{}", folder.rsplit('/').next().unwrap_or(folder)),
            None => own,
        },
        None => own,
    };
    let lods = t
        .path(&["Mesh", "LODs"])
        .map(|l| {
            l.array
                .iter()
                .filter_map(Value::table)
                .enumerate()
                .map(|(k, lod)| {
                    let s = |key: &str| {
                        lod.get_ci(key).and_then(Value::str).map(str::trim).filter(|s| !s.is_empty()).map(|s| match s.contains('/') || folder.is_empty() {
                            true => s.trim_start_matches('/').to_ascii_lowercase(),
                            false => format!("{folder}/{}", s.to_ascii_lowercase()),
                        })
                    };
                    let mut own = default_lod(&stem, k);
                    own.mesh = s("MeshName").unwrap_or(own.mesh);
                    own.albedo = s("AlbedoName").unwrap_or(own.albedo);
                    own.specular = s("SpecularName").unwrap_or(own.specular);
                    own.normals = s("NormalsName").unwrap_or(own.normals);
                    own.cutoff = lod.get_ci("LODCutoff").and_then(Value::num).unwrap_or(0.0);
                    own.shader = lod.get_ci("ShaderName").and_then(Value::str).unwrap_or("").to_string();
                    own
                })
                .collect::<Vec<Lod>>()
        })
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| default_lods(&stem));
    let anim = |key: &str| t.get_ci(key).and_then(Value::str).map(|s| s.trim_start_matches('/').to_ascii_lowercase());
    let walk = anim("AnimationWalk").map(|a| (a, t.get_ci("AnimationWalkRate").and_then(Value::num).unwrap_or(1.0)));
    let deaths = t
        .get_ci("AnimationDeath")
        .and_then(Value::table)
        .map(|d| d.array.iter().filter_map(Value::table).filter_map(|e| e.get_ci("Animation").and_then(Value::str)).map(|a| a.trim_start_matches('/').to_ascii_lowercase()).collect())
        .unwrap_or_default();
    // (Its other animations, by their keys: `AnimationOpen = '/units/x/x_aopen.sca'`.)
    let animations = t
        .fields
        .iter()
        .filter(|(key, _)| key.to_ascii_lowercase().contains("animation"))
        .filter_map(|(key, v)| v.str().filter(|p| p.to_ascii_lowercase().ends_with(".sca")).map(|p| (key.clone(), p.trim().trim_start_matches('/').to_ascii_lowercase())))
        .collect();
    Display {
        uniform_scale: t.get_ci("UniformScale").and_then(Value::num).unwrap_or(1.0),
        lods,
        walk,
        deaths,
        build_attach_bone: t.get_ci("BuildAttachBone").and_then(Value::str).map(str::to_string),
        forced_build_spin: t.get_ci("ForcedBuildSpin").and_then(Value::num).filter(|v| v.is_finite()),
        animations,
    }
}

/// The game's own names for a mesh's two levels and their textures, `stem` its folder and name
/// (`units/uel0201/uel0201`), when its blueprint names none.
fn default_lods(stem: &str) -> Vec<Lod> {
    vec![default_lod(stem, 0), default_lod(stem, 1)]
}

/// The game's own names for level `k` of a mesh and its textures (the first's textures unnumbered).
fn default_lod(stem: &str, k: usize) -> Lod {
    let textures = if k == 0 { stem.to_string() } else { format!("{stem}_lod{k}") };
    Lod {
        mesh: format!("{stem}_lod{k}.scm"),
        albedo: format!("{textures}_albedo.dds"),
        specular: format!("{textures}_specteam.dds"),
        normals: format!("{textures}_normalsts.dds"),
        cutoff: 0.0,
        shader: String::new(),
    }
}

/// Every unit blueprint in the game's files (`units/<id>/<id>_unit.bp`), in order of their ids,
/// each with what its script switches off as it is made and its weapons' projectiles
/// ([`attach`]); one that does not read is left out, and said in the log.
pub fn catalogue(files: &crate::files::Files) -> Result<Vec<UnitBlueprint>> {
    let mut out = Vec::new();
    for path in files.list("units/") {
        let Some((folder, file)) = path.strip_prefix("units/").and_then(|rest| rest.split_once('/')) else { continue };
        if file.contains('/') || file != format!("{folder}_unit.bp") {
            continue;
        }
        let Some(bytes) = files.read(&path)? else { continue };
        let id = folder.to_ascii_uppercase();
        match parse(&id, &String::from_utf8_lossy(&bytes)) {
            Ok(bp) => out.push(bp),
            Err(e) => log::warn!("{path}: {e}"),
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    attach(files, &mut out)?;
    relate(&mut out);
    Ok(out)
}

/// What each of `units` is to the others: its drones as their blueprints have them
/// ([`UnitBlueprint::pods`]), and whether it is made only by upgrading a unit a player can make
/// ([`UnitBlueprint::upgrade_only`]), all the way along a chain of upgrades (the Hive of tech 1
/// into that of tech 2, and that into tech 3's).
pub fn relate(units: &mut [UnitBlueprint]) {
    let pods: Vec<Vec<Pod>> = units
        .iter()
        .map(|u| {
            u.pods
                .iter()
                .map(|p| match units.iter().find(|o| o.id.eq_ignore_ascii_case(&p.id)) {
                    Some(o) => {
                        let reach = o.table.path(&["AI"]).and_then(|a| a.get_ci("GuardScanRadius")).and_then(Value::num).unwrap_or(0.0);
                        Pod { id: o.id.clone(), build_rate: o.build_rate, reach, bone: p.bone.clone(), cost_mass: o.cost_mass, cost_energy: o.cost_energy, build_time: o.build_time }
                    }
                    None => p.clone(),
                })
                .collect()
        })
        .collect();
    for (u, p) in units.iter_mut().zip(pods) {
        u.pods = p;
    }
    loop {
        let reached: Vec<usize> = (0..units.len())
            .filter(|&k| {
                let u = &units[k];
                !u.playable()
                    && Faction::PLAYABLE.contains(&u.faction)
                    && u.in_the_game()
                    && units.iter().any(|from| from.playable() && from.faction == u.faction && from.id != u.id && from.build_rate > 0.0 && from.upgrades_to.as_deref().is_some_and(|to| to.eq_ignore_ascii_case(&u.id)))
            })
            .collect();
        if reached.is_empty() {
            break;
        }
        for k in reached {
            units[k].upgrade_only = true;
        }
    }
    // The drones of those a player can make: a station's, and what a commander's enhancement makes
    // (the UEF's pods), of its faction.
    let drones: Vec<usize> = (0..units.len())
        .filter(|&k| {
            let u = &units[k];
            !u.playable()
                && Faction::PLAYABLE.contains(&u.faction)
                && units.iter().any(|from| {
                    from.playable() && from.faction == u.faction && from.id != u.id
                        && (from.pods.iter().any(|p| p.id.eq_ignore_ascii_case(&u.id)) || from.enhancement_scripts.iter().any(|s| s.units_made.iter().any(|m| m.eq_ignore_ascii_case(&u.id))))
                })
        })
        .collect();
    for k in drones {
        units[k].drone = true;
    }
}

/// How many times a projectile's splits are followed down (the deepest, the Salvation's, two).
const MAX_SPLITS: usize = 4;

/// Each of `units` given what the game's files say beside its blueprint: what its script
/// (`units/<id>/<id>_script.lua`) switches off as it is made ([`crate::behaviour::birth`]), and
/// each weapon's projectile's blueprint and what that splits into ([`crate::behaviour::fragments`],
/// from the projectile's script beside its blueprint). A file that is missing or does not read
/// leaves that part as it is.
pub fn attach(files: &crate::files::Files, units: &mut [UnitBlueprint]) -> Result<()> {
    use std::collections::BTreeMap;
    let mut shots: BTreeMap<String, Option<crate::projectile::ProjectileBlueprint>> = BTreeMap::new();
    let mut splits: BTreeMap<String, Option<Split>> = BTreeMap::new();
    for u in units.iter_mut() {
        let id = u.id.to_ascii_lowercase();
        if let Some(bytes) = files.read(&format!("units/{id}/{id}_script.lua"))? {
            let text = String::from_utf8_lossy(&bytes);
            u.birth = crate::behaviour::birth(&text);
            u.enhancement_scripts = crate::behaviour::enhancements(&text);
            u.build_bone = u.display.build_attach_bone.clone().or_else(|| crate::behaviour::build_attach_bone(&text));
            u.motions = crate::motions::motions(&text);
            u.abilities = crate::abilities::scripted(&text);
        }
        for w in &mut u.weapons {
            let Some(path) = w.projectile.as_deref().map(crate::projectile::normalise) else { continue };
            if !shots.contains_key(&path) {
                let read = crate::projectile::read(files, &path)?;
                shots.insert(path.clone(), read);
            }
            w.shot = shots[&path].clone();
            w.split = split(files, &path, &mut splits, 0)?;
        }
    }
    Ok(())
}

/// What the projectile at `path` splits into, all the way down (its script beside its blueprint:
/// `x_proj.bp`'s `x_script.lua`).
fn split(files: &crate::files::Files, path: &str, known: &mut std::collections::BTreeMap<String, Option<Split>>, depth: usize) -> Result<Option<Split>> {
    if let Some(s) = known.get(path) {
        return Ok(*s);
    }
    let Some(stem) = path.strip_suffix("_proj.bp") else { return Ok(None) };
    let found = match files.read(&format!("{stem}_script.lua"))? {
        Some(bytes) => crate::behaviour::fragments(&String::from_utf8_lossy(&bytes)),
        None => None,
    };
    let out = match found {
        Some(f) => {
            let child = crate::projectile::normalise(&f.child);
            let below = if depth + 1 < MAX_SPLITS && child != path { split(files, &child, known, depth + 1)? } else { None };
            let (pieces, share) = below.map_or((1, 1.0), |b| (b.pieces, b.share));
            Some(Split { pieces: f.count.saturating_mul(pieces), share: f.share * share })
        }
        None => None,
    };
    known.insert(path.to_string(), out);
    Ok(out)
}

/// A text the game localises ('<LOC uel0201_name>MA12 Striker') as its English, which follows the
/// key.
pub fn strip_loc(text: &str) -> String {
    crate::map::strip_loc(text).trim().to_string()
}

/// The localisation key of such a text (`uel0201_name`), if it has one.
pub fn loc_key(text: &str) -> Option<&str> {
    text.trim().strip_prefix("<LOC ").and_then(|rest| rest.split_once('>')).map(|(key, _)| key.trim())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A blueprint in the game's own words: a medium tank of the UEF with one turreted cannon.
    pub(crate) const TANK: &str = r#"
UnitBlueprint {
    Categories = { 'PRODUCTSC1', 'SELECTABLE', 'BUILTBYTIER1FACTORY', 'UEF', 'MOBILE', 'LAND', 'TECH1', 'DIRECTFIRE' },
    Defense = { ArmorType = 'Normal', Health = 300, MaxHealth = 300, RegenRate = 0 },
    Description = '<LOC uel0201_desc>Medium Tank',
    Display = {
        Mesh = { IconFadeInZoom = 130, LODs = { { LODCutoff = 100, ShaderName = 'Unit' }, { LODCutoff = 215, ShaderName = 'Unit' } } },
        UniformScale = 0.07,
    },
    Economy = { BuildCostEnergy = 266, BuildCostMass = 56, BuildTime = 280 },
    General = { FactionName = 'UEF', TechLevel = 'RULEUTL_Basic', UnitName = '<LOC uel0201_name>MA12 Striker' },
    Intel = { VisionRadius = 20 },
    Physics = {
        BuildOnLayerCaps = { LAYER_Air = false, LAYER_Land = true, LAYER_Orbit = false, LAYER_Seabed = false, LAYER_Sub = false, LAYER_Water = false },
        MaxAcceleration = 3.4, MaxBrake = 3.4, MaxSpeed = 3.4, MotionType = 'RULEUMT_Land', TurnRate = 90,
    },
    SizeX = 0.7, SizeY = 0.5, SizeZ = 0.9,
    Weapon = {
        {
            BallisticArc = 'RULEUBA_LowArc',
            Damage = 14, DamageRadius = 0, DamageType = 'Normal', DisplayName = 'Gauss Cannon',
            FireTargetLayerCapsTable = { Land = 'Land|Water|Seabed', Water = 'Land|Water|Seabed' },
            Label = 'MainGun', MaxRadius = 18, MuzzleVelocity = 30,
            ProjectileId = '/projectiles/TDFGauss01/TDFGauss01_proj.bp',
            RackBones = { { MuzzleBones = { 'Turret_Muzzle' }, RackBone = 'Turret_Barrel' } },
            RackRecoilDistance = -1, RateOfFire = 1,
            TurretBoneMuzzle = 'Turret_Muzzle', TurretBonePitch = 'Turret_Barrel', TurretBoneYaw = 'Turret',
            TurretPitch = 10, TurretPitchRange = 20, TurretPitchSpeed = 30,
            TurretYaw = 0, TurretYawRange = 180, TurretYawSpeed = 100,
            Turreted = true,
            WeaponCategory = 'Direct Fire',
        },
    },
    Wreckage = { EnergyMult = 0, HealthMult = 0.9, MassMult = 0.9 },
}
"#;

    #[test]
    fn a_tanks_blueprint_reads() {
        let bp = parse("UEL0201", TANK).unwrap();
        assert_eq!(bp.faction, Faction::Uef);
        assert_eq!(bp.name, "MA12 Striker");
        assert_eq!(bp.description, "Medium Tank");
        assert_eq!(bp.tech, Some(Tech::T1));
        assert_eq!((bp.health, bp.cost_mass, bp.cost_energy, bp.build_time), (300.0, 56.0, 266.0, 280.0));
        assert_eq!(bp.motion, Motion::Land);
        assert_eq!((bp.max_speed, bp.turn_rate), (3.4, 90.0));
        assert!(bp.layers.land && !bp.layers.water);
        assert_eq!(bp.size, [0.7, 0.5, 0.9]);
        assert_eq!(bp.intel.vision, 20.0);
        assert!(bp.playable());
        // An air transport is built by the factories' transport category; a unit built by nothing,
        // or the campaign's, is no player's.
        let transport = UnitBlueprint { faction: Faction::Uef, categories: vec!["PRODUCTSC1".into(), "TRANSPORTBUILTBYTIER1FACTORY".into()], ..Default::default() };
        assert!(transport.playable());
        assert!(!UnitBlueprint { categories: vec!["PRODUCTSC1".into()], ..transport.clone() }.playable());
        assert!(!UnitBlueprint { categories: vec!["TRANSPORTBUILTBYTIER1FACTORY".into()], ..transport }.playable());
        let gun = &bp.weapons[0];
        assert_eq!((gun.label.as_str(), gun.category.as_str()), ("MainGun", "Direct Fire"));
        assert_eq!((gun.damage, gun.max_radius, gun.rate_of_fire, gun.muzzle_velocity), (14.0, 18.0, 1.0, 30.0));
        assert_eq!((gun.yaw_bone.as_deref(), gun.pitch_bone.as_deref(), gun.muzzle_bone.as_deref()), (Some("Turret"), Some("Turret_Barrel"), Some("Turret_Muzzle")));
        assert_eq!(gun.racks, vec![Rack { rack: "Turret_Barrel".into(), muzzles: vec!["Turret_Muzzle".into()], hide_muzzle: false }]);
        assert_eq!(gun.projectile.as_deref(), Some("/projectiles/tdfgauss01/tdfgauss01_proj.bp"));
        assert_eq!(gun.target_layers[0], ("Land".to_string(), "Land|Water|Seabed".to_string()));
        assert_eq!(bp.display.uniform_scale, 0.07);
        assert_eq!(bp.display.lods.len(), 2);
        assert_eq!(bp.display.lods[0].mesh, "units/uel0201/uel0201_lod0.scm");
        assert_eq!(bp.display.lods[1].albedo, "units/uel0201/uel0201_lod1_albedo.dds");
        assert_eq!(bp.wreckage, Some(Wreckage { mass: 0.9, energy: 0.0, health: 0.9 }));
    }

    /// The files a level of detail names: without a folder, in the blueprint's own (as the Triad,
    /// UEB2301, names its far paint), even with its mesh another's (the Megalith's far mesh is
    /// XRL0404's, its paint its own); with one, from the archive's root.
    #[test]
    fn files_named_without_a_folder_are_the_blueprints_own() {
        let bp = parse(
            "XRL0403",
            "UnitBlueprint { Categories = { 'CYBRAN', 'MOBILE' }, Display = { Mesh = { LODs = { \
               { ShaderName = 'Insect' }, \
               { AlbedoName = 'xrl0403_lod1_albedo.dds', MeshName = '/Units/xrl0404/xrl0404_LOD1.scm', SpecularName = ' XRL0403_lod1_SpecTeam.dds ', NormalsName = '/Units/URL0001/URL0001_normalsTS.dds' } } } } }",
        )
        .unwrap();
        let far = &bp.display.lods[1];
        assert_eq!(far.albedo, "units/xrl0403/xrl0403_lod1_albedo.dds");
        assert_eq!(far.specular, "units/xrl0403/xrl0403_lod1_specteam.dds");
        assert_eq!(far.mesh, "units/xrl0404/xrl0404_lod1.scm");
        assert_eq!(far.normals, "units/url0001/url0001_normalsts.dds");
        assert_eq!(bp.display.lods[0].albedo, "units/xrl0403/xrl0403_albedo.dds", "its own where it names none");
    }

    /// A factory's roll-off points (in their order, `Y` not kept) and a weapon that unpacks: its
    /// animation's path as the game's files name it (lower case, from the archive's root), its
    /// rate (1 where none or none above 0 is given), its repack timeout and its hold on its unit;
    /// a weapon that says it does not unpack, or says nothing, does not.
    #[test]
    fn roll_off_points_and_unpacking_weapons_read() {
        let bp = parse(
            "UEL0111",
            "UnitBlueprint { Categories = { 'UEF', 'MOBILE' }, \
             Physics = { RollOffPoints = { { UnitSpin = 90, X = 3, Y = 0, Z = 0.5 }, { UnitSpin = -90, X = -3, Y = 0, Z = 0 } } }, \
             Weapon = { \
               { Label = 'Launcher', WeaponUnpacks = true, WeaponUnpackAnimation = ' /units/UEL0111/UEL0111_aopen01.sca', \
                 WeaponUnpackAnimationRate = 0, WeaponRepackTimeout = 1.5, WeaponUnpackLocksMotion = true }, \
               { Label = 'Phalanx', WeaponUnpacks = true }, \
               { Label = 'Gun', WeaponUnpacks = false, WeaponUnpackAnimation = '/units/x/x_aopen.sca' }, \
               { Label = 'Plain' } } }",
        )
        .unwrap();
        assert_eq!(bp.roll_off, [RollOffPoint { x: 3.0, z: 0.5, spin: 90.0 }, RollOffPoint { x: -3.0, z: 0.0, spin: -90.0 }]);
        let unpack = |k: usize| bp.weapons[k].unpack.clone();
        assert_eq!(
            unpack(0),
            Some(Unpack { animation: Some("units/uel0111/uel0111_aopen01.sca".into()), rate: 1.0, repack: 1.5, locks_motion: true })
        );
        assert_eq!(unpack(1), Some(Unpack { animation: None, rate: 1.0, repack: 0.0, locks_motion: false }), "unpacking at once");
        assert_eq!((unpack(2), unpack(3)), (None, None));
        let tank = parse("UEL0201", TANK).unwrap();
        assert!(tank.roll_off.is_empty() && tank.display.forced_build_spin.is_none());
        // A transport's turn on its factory's build bone, whatever point it takes.
        let transport = parse("UEA0104", "UnitBlueprint { Categories = { 'UEF', 'AIR' }, Display = { UniformScale = 0.1, ForcedBuildSpin = 90 } }").unwrap();
        assert_eq!(transport.display.forced_build_spin, Some(90.0));
    }

    /// A unit no builder's lists name, made by upgrading one a player makes, is a player's too,
    /// all the way along its chain (the Hives: tech 1 into tech 2 into tech 3); not one a unit
    /// with no build power names (a fabricator's), nor the campaign's. A station's drones are
    /// read from their own blueprints.
    #[test]
    fn units_made_by_upgrading_alone_are_a_players() {
        let bp = |id: &str, cats: &str, rest: &str| parse(id, &format!("UnitBlueprint {{ Categories = {{ {cats} }}, General = {{ FactionName = 'Cybran', {rest} }} }}")).unwrap();
        // (Made-up figures.)
        let mut hive1 = bp("XRB0104", "'PRODUCTFA', 'CYBRAN', 'STRUCTURE', 'BUILTBYCOMMANDER', 'ENGINEERSTATION'", "UpgradesTo = 'xrb0204'");
        hive1.build_rate = 11.0;
        let mut hive2 = bp("XRB0204", "'PRODUCTFA', 'CYBRAN', 'STRUCTURE', 'ENGINEERSTATION'", "UpgradesFrom = 'xrb0104', UpgradesTo = 'xrb0304'");
        hive2.build_rate = 21.0;
        let hive3 = bp("XRB0304", "'PRODUCTFA', 'CYBRAN', 'STRUCTURE', 'ENGINEERSTATION'", "UpgradesFrom = 'xrb0204'");
        // (A fabricator naming an upgrade has no build power: it never upgrades.)
        let fab = bp("URB1104", "'PRODUCTSC1', 'CYBRAN', 'STRUCTURE', 'BUILTBYTIER2ENGINEER'", "UpgradesTo = 'urb9999'");
        let nowhere = bp("URB9999", "'PRODUCTSC1', 'CYBRAN', 'STRUCTURE'", "");
        let mut campaign = bp("URB0999", "'CYBRAN', 'STRUCTURE'", "");
        campaign.upgrades_from = Some("xrb0304".into());
        let mut hive3_named = hive3.clone();
        hive3_named.upgrades_to = Some("urb0999".into());
        hive3_named.build_rate = 31.0;
        let kennel = parse("XEB0104", "UnitBlueprint { Categories = { 'PRODUCTFA', 'UEF', 'STRUCTURE', 'BUILTBYTIER2ENGINEER', 'ENGINEERSTATION' }, General = { FactionName = 'UEF' }, Economy = { BuildRate = 18, EngineeringPods = { { PodUnitID = 'XEA3204', PodName = 'PodOne' } } } }").unwrap();
        let drone = parse("XEA3204", "UnitBlueprint { AI = { GuardScanRadius = 12 }, Categories = { 'UEF', 'POD' }, General = { FactionName = 'UEF' }, Economy = { BuildRate = 12 } }").unwrap();
        let mut all = vec![campaign, fab, nowhere, hive1, hive2, hive3_named, kennel, drone];
        relate(&mut all);
        let playable: Vec<&str> = all.iter().filter(|u| u.playable()).map(|u| u.id.as_str()).collect();
        assert_eq!(playable, ["URB1104", "XRB0104", "XRB0204", "XRB0304", "XEB0104", "XEA3204"], "the Kennel's drone made with it");
        assert!(all.iter().filter(|u| u.upgrade_only).all(|u| u.id.starts_with("XRB0")), "built by none, made by upgrading");
        assert!(all.iter().filter(|u| u.drone).map(|u| u.id.as_str()).eq(["XEA3204"]));
        let pods = &all.iter().find(|u| u.id == "XEB0104").unwrap().pods;
        assert_eq!(pods, &[Pod { id: "XEA3204".into(), build_rate: 12.0, reach: 12.0, ..Pod::default() }]);
    }

    #[test]
    fn a_builder_makes_what_has_every_category_its_list_names() {
        let tank = parse("UEL0201", TANK).unwrap();
        assert!(tank.matches("BUILTBYTIER1FACTORY UEF MOBILE LAND"));
        assert!(!tank.matches("BUILTBYTIER1FACTORY CYBRAN"));
        assert!(!tank.matches(""), "an empty list makes nothing");
    }

    #[test]
    fn localised_names_read_as_their_english() {
        assert_eq!(strip_loc("<LOC uel0201_name>MA12 Striker"), "MA12 Striker");
        assert_eq!(loc_key("<LOC uel0201_name>MA12 Striker"), Some("uel0201_name"));
        assert_eq!(loc_key("Plain"), None);
    }
}
