//! Units' handles, the orders they are given and the work they do on themselves: the simulation's
//! own types (`ta_sim` re-exports them where they were).

use ta_fixed::{Fx, FxVec3};

/// Stable handle to a unit: slot index plus a generation that changes when the slot is
/// reused, so stale references never alias a new unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct UnitId {
    pub slot: u32,
    pub generation: u32,
}

impl UnitId {
    /// Integer id exposed to COB scripts (`UNIT_XZ(id)` etc.).
    pub fn script_id(self) -> i32 {
        self.slot as i32 + 1
    }
}

/// What a weapon or attack order is aimed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    /// A projectile in flight (anti-missile interceptors).
    Projectile(u32),
    Unit(UnitId),
    Ground(FxVec3),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    /// Move to a point.
    Move(FxVec3),
    /// Attack a unit or a ground position.
    Attack(Target),
    /// Attack-move: head for a point, engaging enemies met on the way.
    Fight(FxVec3),
    /// Reclaim a feature (wreck, rock, tree) for its metal and energy.
    Reclaim(usize),
    /// Raise a unit wreck (feature index) back into the unit it was.
    Resurrect(usize),
    /// Take one of our own units apart for its metal.
    ReclaimUnit(UnitId),
    /// Fire command-only weapons (the Commander's D-gun) once at a target.
    ManualFire(Target),
    /// Construct a unit of `type_id` centred at `pos` (mobile builders).
    Build { type_id: usize, pos: FxVec3 },
    /// Help finish / repair another unit.
    Repair(UnitId),
    /// Patrol towards a point; reached patrol points go to the back of the queue so
    /// consecutive patrol orders loop. Engages enemies on the way; builders also repair,
    /// assist and reclaim what they pass.
    Patrol(FxVec3),
    /// Stay with a unit and protect it; builders help it build and keep it repaired.
    Guard(UnitId),
    /// Take over an enemy unit (units with `CanCapture`, e.g. the Commander).
    Capture(UnitId),
    /// Mission scripts: do nothing for this many ticks.
    Wait(u32),
    /// Mission scripts: do nothing until this unit (or the given one) is attacked.
    WaitAttacked(Option<UnitId>),
    /// Mission scripts: attack the nearest enemy unit of a type.
    AttackType(usize),
    /// Mission scripts: set standing fire and move orders.
    SetStates { fire: u8, movement: u8 },
    /// Transports: pick up a unit.
    Load(UnitId),
    /// Transports: set cargo down at a point.
    Unload(FxVec3),
    Stop,
    /// Become the unit type given, built in place on itself (its type's `UpgradesTo`: Supreme
    /// Commander's factories, extractors, radars...), with its own build power and that of the
    /// builders helping it, paying as construction does (see `Sim::update_upgrade_order`). Taken
    /// off its orders, the upgrade is called off. (After `Stop`: records keep the earlier
    /// variants' numbers.)
    Upgrade(usize),
    /// Install (or with `remove`, take out) its type's enhancement `index` (`[ENHANCEMENTS]`:
    /// Supreme Commander's commanders'): installed, it stands and builds it on itself as an
    /// upgrade is built, in its slot in place of the one there; removed, at once, for nothing
    /// (see `sim/enhance.rs`).
    Enhance { index: u16, remove: bool },
    /// See round a place from afar (a unit with remote viewing, `RemoteViewRadius`: the Aeon's Eye
    /// of Rhianne), as long as the order stands and it pays its `RemoteViewEnergy` (see
    /// `sim/remote_view.rs`). (After `Enhance`: records keep the earlier variants' numbers.)
    RemoteView(FxVec3),
    /// Teleport to a place (a unit that can, `CanTeleport`: Supreme Commander's commanders'
    /// Personal Teleporter): it stands and pays its charge, then lands on the nearest spot there it
    /// can stand on (see `sim/teleport.rs`). (After `RemoteView`: records keep the earlier variants'
    /// numbers.)
    Teleport(FxVec3),
}

/// What a unit builds on itself: the type it is becoming ([`Order::Upgrade`]), or an enhancement
/// of its type's ([`Order::Enhance`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfJob {
    Upgrade(usize),
    Enhance(u16),
}

/// A unit's work on itself under way: what, and the work done on it so far (of its whole, as
/// construction counts work: the type's `build_work` for an upgrade). Called off, the
/// metal paid for it comes back (`Sim::cancel_self_work`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfWork {
    pub job: SelfJob,
    pub work: u64,
    /// The metal adjacency spared those working on it so far: called off, what was paid comes
    /// back, not its price.
    pub metal_saved: Fx,
}

/// Progress of a builder's current job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildJob {
    pub target: UnitId,
    /// `StartBuilding` has been called.
    pub started: bool,
}
