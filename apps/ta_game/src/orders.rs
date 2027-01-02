//! The orders the selection can give, as the command plate lists them: each with its glyph, the
//! action its key is bound to and the group it belongs to. One list for every place that offers
//! orders (the plate, the radial menu), so that they never differ.

use ta_sim::{Locomotion, Sim, Unit, UnitId};
use ta_ui::i18n::{n, t, tf};

use crate::game::{CommandMode, Game};
use crate::hud_icons::Glyph;

/// What an order does when chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Stop what the selection is doing.
    Stop,
    /// A targeted order: the next click on the battlefield gives it.
    Mode(CommandMode),
    /// Perspective: into this unit, to ride along.
    Perspective(UnitId),
    /// Upgrade in place: the selected units that upgrade become the next step of their type's
    /// upgrades (with Shift, queued after those ordered).
    Upgrade,
}

/// What an order is for: moving and fighting; work (mending, reclaiming, taking over, raising
/// wrecks, extractors); and the special ones (cargo, the D-gun, Perspective).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Command,
    Work,
    Special,
}

/// One order the selection can give.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub kind: Kind,
    pub glyph: Glyph,
    /// The key binding that gives it (`Keys::text` names the key).
    pub action: &'static str,
    pub group: Group,
}

/// How many orders stand side by side on the command plate, in two rows.
pub const COLUMNS: usize = 6;

impl Def {
    /// Its home on the command plate, a row (0: moving and fighting; 1: work and the special
    /// orders) and a column. A few that hardly ever come together share one (a constructor's
    /// REPAIR, a transport's LOAD).
    fn home(&self) -> (usize, usize) {
        match self.action {
            "stop" => (0, 0),
            "move" => (0, 1),
            "attack" => (0, 2),
            "fight" => (0, 3),
            "patrol" => (0, 4),
            "guard" => (0, 5),
            "repair" | "load" => (1, 0),
            "reclaim" | "unload" => (1, 1),
            "capture" | "resurrect" => (1, 2),
            "area_mex" | "remote_view" => (1, 3),
            "dgun" | "upgrade" | "teleport" => (1, 4),
            _ => (1, 5),
        }
    }

    /// Its key as the player has it bound.
    pub fn key(&self, game: &Game) -> String {
        game.keys.text_or(self.action, "")
    }

    /// Its name.
    pub fn name(&self, game: &Game) -> &'static str {
        match self.kind {
            Kind::Stop => t("Stop"),
            Kind::Mode(mode) => t(mode.label_for(game)),
            Kind::Perspective(_) => t("Perspective"),
            Kind::Upgrade => t("Upgrade"),
        }
    }

    /// Its name, key and what it does, for the pointer.
    pub fn tip(&self, game: &Game) -> String {
        let named = |name: &str| game.keys.with_key(name, self.action);
        match self.kind {
            Kind::Stop => named(t("Stop")),
            Kind::Mode(mode) => format!("{}: {}", named(t(mode.label_for(game))), t(mode.hint_for(game))),
            Kind::Perspective(_) => {
                let what = n("See through its eyes as it goes on with its orders. In your own ground units, hovercraft and ships, {ride_control} takes the controls. Escape leaves.");
                format!("{}: {}", named(t("Perspective")), crate::keys::fill(what, game.keys.config(), game.order_button))
            }
            Kind::Upgrade => upgrade_tip(game),
        }
    }
}

/// A setting of a standing order: its glyph, its name, and what it does (none: the button's own words
/// say it).
pub type Setting = (Glyph, &'static str, &'static str);

/// The fire orders and the move orders, by the number the simulation keeps them as; the two ways a
/// unit goes with a group; a cloak off and on; and a switch.
pub const FIRE: [Setting; 3] = [
    (Glyph::HoldFire, n("HOLD FIRE"), n("Hold fire: never shoots")),
    (Glyph::ReturnFire, n("RETURN FIRE"), n("Return fire: shoots back when shot at")),
    (Glyph::FireAtWill, n("FIRE AT WILL"), n("Fire at will: shoots whatever comes in range")),
];
/// The fire orders of a transport that loads and unloads as they say (`UnitType::loads_by_fire_orders`:
/// TA: Escalation's, whose own buttons read LOAD, UNLOAD and NO ORDERS), by the same numbers.
pub const LOADING: [Setting; 3] = [
    (Glyph::Load, n("LOAD UNITS"), n("Load: takes aboard your units near it while it stays still")),
    (Glyph::Unload, n("UNLOAD UNITS"), n("Unload: sets all its units down round it")),
    (Glyph::Carry, n("CARRY UNITS"), n("Carry: keeps its units aboard and takes on no more")),
];
pub const MOVEMENT: [Setting; 3] = [
    (Glyph::HoldPosition, n("HOLD POSITION"), n("Hold position: stays where it is")),
    (Glyph::Maneuver, n("MANEUVER"), n("Maneuver: moves to answer fire nearby")),
    (Glyph::Roam, n("ROAM"), n("Roam: chases the enemy anywhere")),
];
pub const FORMATION: [Setting; 2] = [
    (Glyph::Formation, n("FORMATION"), n("Formation: keeps pace and shape with the group it is sent with. Click to move freely")),
    (Glyph::FreeMovement, n("FREE MOVEMENT"), n("Free movement: goes at its own speed when sent with a group. Click to keep formation")),
];
pub const CLOAK: [Setting; 2] = [(Glyph::Visible, n("VISIBLE"), ""), (Glyph::Cloaked, n("CLOAKED"), "")];
pub const SWITCH: [Setting; 2] = [(Glyph::SwitchOff, n("OFF"), ""), (Glyph::SwitchOn, n("ON"), "")];

/// The standing orders the factories selected give the units they make (`ta_sim::made_orders`).
pub struct Made<'a> {
    /// The factories (one at least): the first's are the settings a click goes on from.
    pub factories: Vec<&'a Unit>,
    /// They make armed units that move, which fire and move orders are for.
    pub armed: bool,
    /// They make units that march in formations.
    pub marching: bool,
}

impl Made<'_> {
    /// The fire and the move orders the first gives (a computer player's gives none: `made`).
    pub fn fire(&self) -> u8 {
        self.factories[0].made.fire.unwrap_or(2)
    }
    pub fn movement(&self) -> u8 {
        self.factories[0].made.movement.unwrap_or(1)
    }

    /// The setting shown of `settings` with those of `lit` on (a bit each): where the factories
    /// differ, `mixed`. And its words: what the units made do, and what a click does (`next`).
    pub fn shown(&self, settings: &[Setting; 3], lit: u8, mixed: Setting, next: &str) -> (Setting, String) {
        if lit.count_ones() > 1 {
            return (mixed, format!("{}\n{next}", t(mixed.2)));
        }
        let now = settings[lit.trailing_zeros().min(2) as usize];
        (now, format!("{}\n{}\n{next}", t("For every unit made here from now on:"), t(now.2)))
    }

    /// The settings the factories are at, a bit each.
    pub fn lit(&self, order: impl Fn(&Unit) -> Option<u8>) -> u8 {
        self.factories.iter().filter_map(|f| order(f)).fold(0, |lit, v| lit | 1 << v.min(2))
    }
}

/// The factories selected, for the standing orders of what they make: a selection of nothing else
/// (of an army with a factory in it, they are the army's), nor of a computer player's (which gives none).
pub fn made<'a>(sim: &'a Sim, selection: &[UnitId]) -> Option<Made<'a>> {
    let factories: Vec<&Unit> = selection.iter().filter_map(|&id| sim.unit(id)).collect();
    if factories.is_empty() || !factories.iter().all(|u| u.made.fire.is_some() && u.made.movement.is_some()) {
        return None;
    }
    let makes = |is: &dyn Fn(&ta_sim::UnitType) -> bool| factories.iter().any(|u| u.build_options(sim.unit_type(u)).iter().any(|&o| sim.sides_own(u.owner, o) && is(sim.types.get(o))));
    let armed = makes(&|t| t.locomotion != Locomotion::Static && t.weapons.iter().any(|w| w.is_some()));
    let marching = makes(&|t| matches!(t.locomotion, Locomotion::Ground | Locomotion::Hover | Locomotion::Naval));
    Some(Made { factories, armed, marching })
}

/// A selection's fire orders: whom they are for, and what they are to them.
pub struct FireOrders<'a> {
    /// The units they are for (one at least): the first's is the setting shown.
    pub units: Vec<&'a Unit>,
    /// They tell transports to load and unload ([`LOADING`]), not guns when to fire ([`FIRE`]).
    pub loading: bool,
}

impl FireOrders<'_> {
    pub fn settings(&self) -> &'static [Setting; 3] {
        if self.loading { &LOADING } else { &FIRE }
    }

    /// The setting a click goes on from: the first unit's.
    pub fn first(&self) -> u8 {
        self.units[0].fire_state.min(2)
    }

    /// The setting shown: the units' own, or where they differ a word for that.
    pub fn shown(&self) -> Setting {
        if self.units.iter().any(|u| u.fire_state.min(2) != self.first()) {
            if self.loading {
                (Glyph::MixedLoad, n("MIXED LOADING"), n("Mixed: the selection's transports are told different things"))
            } else {
                (Glyph::MixedFire, n("MIXED FIRE"), n("Mixed: the selection's units have different fire orders"))
            }
        } else {
            self.settings()[usize::from(self.first())]
        }
    }

    /// The words that say what a click on the button does (`{key}`: its key).
    pub fn next(&self) -> &'static str {
        if self.loading { n("Click for the next: load, unload, carry ({key})") } else { n("Click for the next fire order ({key})") }
    }
}

/// The fire orders of the units selected: of its armed units, who fire as they say, or, with no gun
/// among them, of its transports that load and unload as theirs say. (Never of both at once: an army
/// told to hold its fire would be taken aboard.) None where the selection has neither.
pub fn fire_orders<'a>(sim: &'a Sim, selection: &[UnitId]) -> Option<FireOrders<'a>> {
    let units = || selection.iter().filter_map(|&id| sim.unit(id));
    let loads = |u: &&Unit| sim.unit_type(u).loads_by_fire_orders;
    let guns: Vec<&Unit> = units().filter(|u| !loads(u) && sim.unit_type(u).weapons.iter().any(|w| w.is_some())).collect();
    let loading = guns.is_empty();
    let units = if loading { units().filter(loads).collect() } else { guns };
    (!units.is_empty()).then_some(FireOrders { units, loading })
}

/// What a unit of type `from` upgrades into, by name: the new type's, with its tech level where
/// the two share a name (Supreme Commander's factories are all "Land Factory": "Land Factory T2"),
/// or, where they share that too, its step along the upgrades (the Cybran's Hives are all an
/// engineering station of tech 2, "The Hive": "The Hive II", "The Hive III").
pub fn upgrade_name(sim: &ta_sim::Sim, from: usize, to: usize) -> String {
    let name = crate::chat::unit_label(sim, to);
    if name != crate::chat::unit_label(sim, from) {
        return name;
    }
    // (Its tech level by its category's LEVELn or LEVn, as the computer players read it.)
    let level = |t: usize| {
        sim.types.get(t).def.category.split_whitespace().filter_map(|token| {
            let token = token.to_ascii_uppercase();
            token.strip_prefix("LEVEL").or_else(|| token.strip_prefix("LEV"))?.parse::<u8>().ok()
        }).max()
    };
    match level(to) {
        Some(n) if level(from) != Some(n) => tf("{name} T{n}", &[("name", &name), ("n", &n)]),
        _ => match upgrade_step(sim, to) {
            Some(step) => tf("{name} {step}", &[("name", &name), ("step", &step)]),
            None => name,
        },
    }
}

/// How far along its upgrades a type is, in Roman numerals (the second "II", the third "III"):
/// none for one nothing upgrades into.
fn upgrade_step(sim: &ta_sim::Sim, type_id: usize) -> Option<&'static str> {
    const STEPS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    let mut at = type_id;
    let mut before = 0;
    // (Back down the chain to the type nothing upgrades into, a step at a time.)
    while let Some(from) = sim.types.types.iter().find(|t| t.upgrades_to == Some(at) && t.id != type_id) {
        before += 1;
        at = from.id;
        if before >= STEPS.len() {
            break;
        }
    }
    before.checked_sub(1).and_then(|i| STEPS.get(i).copied())
}

/// UPGRADE's words: into what, its cost and how long it takes on the unit's own build power,
/// what it does meanwhile, and how many of the selection upgrade.
pub fn upgrade_tip(game: &Game) -> String {
    let Some((to, count)) = game.upgrade_offer() else { return game.keys.with_key(t("Upgrade"), "upgrade") };
    let sim = &game.sim;
    let kind = sim.types.get(to);
    let from = game.selection.iter().filter_map(|&id| sim.unit(id)).find(|u| game.upgrade_step(u, false) == Some(to)).map(|u| sim.unit_type(u));
    let name = upgrade_name(sim, from.map_or(to, |f| f.id), to);
    let secs = from.filter(|f| f.worker_rate > ta_sim::Fx::ZERO).map_or(0.0, |f| (kind.build_time / f.worker_rate).to_f32() / 30.0);
    let mut lines = vec![game.keys.tip_with(n("Upgrade ({key}): into {name}"), "upgrade", &[("name", &name)])];
    lines.push(tf(
        "Metal {metal}  ·  Energy {energy}  ·  {duration} on its own build power",
        &[("metal", &format!("{:.0}", kind.cost_metal.to_f32())), ("energy", &format!("{:.0}", kind.cost_energy.to_f32())), ("duration", &crate::hud::duration(secs))],
    ));
    if from.is_some_and(|f| f.is_factory) {
        lines.push(t("A factory makes nothing while it upgrades; Stop calls it off, its metal back").to_string());
    } else {
        lines.push(t("It works on while it upgrades; Stop calls it off, its metal back").to_string());
    }
    if count > 1 {
        lines.push(tf("{n} of the selection upgrade", &[("n", &count)]));
    }
    lines.push(t("Shift: queued after the upgrade under way").to_string());
    lines.join("\n")
}

/// The orders the selection can give, in the order the plate sets them: every group's in turn
/// (Stop always; Perspective for the first selected unit when it can be entered).
pub fn available(game: &Game) -> Vec<Def> {
    const MODES: [(CommandMode, Glyph, &str, Group); 15] = [
        (CommandMode::Move, Glyph::Move, "move", Group::Command),
        (CommandMode::Attack, Glyph::Attack, "attack", Group::Command),
        (CommandMode::Fight, Glyph::Fight, "fight", Group::Command),
        (CommandMode::Patrol, Glyph::Patrol, "patrol", Group::Command),
        (CommandMode::Guard, Glyph::Guard, "guard", Group::Command),
        (CommandMode::Repair, Glyph::Repair, "repair", Group::Work),
        (CommandMode::Reclaim, Glyph::Reclaim, "reclaim", Group::Work),
        (CommandMode::Capture, Glyph::Capture, "capture", Group::Work),
        (CommandMode::Resurrect, Glyph::Resurrect, "resurrect", Group::Work),
        (CommandMode::AreaMex, Glyph::AreaMex, "area_mex", Group::Work),
        (CommandMode::Load, Glyph::Load, "load", Group::Special),
        (CommandMode::Unload, Glyph::Unload, "unload", Group::Special),
        (CommandMode::DGun, Glyph::DGun, "dgun", Group::Special),
        // (Remote viewing: an eye, as what is seen there.)
        (CommandMode::RemoteView, Glyph::Visible, "remote_view", Group::Special),
        (CommandMode::Teleport, Glyph::Teleport, "teleport", Group::Special),
    ];
    let mut out = vec![Def { kind: Kind::Stop, glyph: Glyph::Stop, action: "stop", group: Group::Command }];
    // (Stop first, then the movers' orders; the work and special rows after.)
    for (mode, glyph, action, group) in MODES {
        if game.mode_available(mode) {
            out.push(Def { kind: Kind::Mode(mode), glyph, action, group });
        }
    }
    if game.upgrade_offer().is_some() {
        out.push(Def { kind: Kind::Upgrade, glyph: Glyph::Upgrade, action: "upgrade", group: Group::Work });
    }
    if let Some(&id) = game.selection.first()
        && crate::perspective::Perspective::can_enter(game, id)
    {
        out.push(Def { kind: Kind::Perspective(id), glyph: Glyph::Perspective, action: "perspective", group: Group::Special });
    }
    out
}

/// The orders in their places on the command plate: how many columns, and the places of its two
/// rows, left to right, the upper row first (none: that place stays empty). An order always stands
/// at its home (`Def::home`), whatever else the selection can do, so that the hand finds it
/// without looking; one whose home is taken goes to the next free place, the lower row's first.
/// [`COLUMNS`] across, or more where a mixed selection can give more orders than those hold.
pub fn places(defs: &[Def]) -> (usize, Vec<Option<Def>>) {
    let columns = defs.len().div_ceil(2).max(COLUMNS);
    let mut places = vec![None; 2 * columns];
    let mut homeless = Vec::new();
    for &def in defs {
        let (row, column) = def.home();
        let place = &mut places[row * columns + column];
        if place.is_none() { *place = Some(def) } else { homeless.push(def) }
    }
    // (As many of the free places as they need, the lower row's first; then in reading order, so that
    // LOAD stands over UNLOAD, or before it.)
    let mut free: Vec<usize> = (columns..2 * columns).chain(0..columns).filter(|&i| places[i].is_none()).take(homeless.len()).collect();
    free.sort_unstable();
    for (place, def) in free.into_iter().zip(homeless) {
        places[place] = Some(def);
    }
    (columns, places)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A factory's standing orders are for the units it makes, where factories alone are selected;
    /// none to give for one that makes no armed unit, and a tower that makes only its own upgrade is
    /// no factory.
    #[test]
    fn factories_alone_give_the_units_they_make_orders() {
        let dir = std::env::temp_dir().join(format!("ta-made-orders-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let unit = |name: &str, keys: &str| write(&format!("units/{name}.fbi"), &format!("[UNITINFO] {{ UnitName={name}; Name={name}; Objectname={name}; Side=ARM; FootprintX=2; FootprintZ=2; BuildTime=100; MaxDamage=100; {keys} }}"));
        unit("LAB", "Builder=1; WorkerTime=10;");
        unit("YARD", "Builder=1; WorkerTime=10;");
        unit("TOWER", "Builder=1; WorkerTime=10; Weapon1=GUN;");
        unit("TANK", "CanMove=1; MaxVelocity=1; Weapon1=GUN;");
        unit("TRUCK", "CanMove=1; MaxVelocity=1;");
        unit("PART", "");
        write("weapons/w.tdf", "[GUN] { range=200; reloadtime=1; }");
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "made-orders-tests").unwrap();
        let mut data = ta_data::GameData::load(&vfs);
        std::fs::remove_dir_all(&dir).unwrap();
        for (maker, makes) in [("LAB", "TANK"), ("YARD", "TRUCK"), ("TOWER", "PART")] {
            let maker = data.unit_id(maker).unwrap();
            data.units[maker].build_options = vec![makes.into()];
        }
        let data = std::sync::Arc::new(data);
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; 64 * 64], features: vec![ta_formats::tnt::FEATURE_NONE; 64 * 64], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::ZERO, energy: ta_sim::Fx::ZERO, ai: false };
        let mut sim = Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let mut put = |name: &str, x: i64| sim.spawn_unit(sim.types.id(name).unwrap(), 0, ta_sim::FxVec3::from_ints(x, 60, 300), 0, true).unwrap();
        let (lab, yard, tower, tank) = (put("LAB", 100), put("YARD", 250), put("TOWER", 400), put("TANK", 550));
        let of = |selection: &[UnitId]| made(&sim, selection).map(|m| (m.factories.len(), m.armed, m.marching));
        assert_eq!(of(&[lab]), Some((1, true, true)));
        assert_eq!(of(&[lab, yard]), Some((2, true, true)));
        assert_eq!(of(&[yard]), Some((1, false, true)), "trucks march, and have no gun");
        assert_eq!((of(&[tower]), of(&[lab, tank]), of(&[])), (None, None, None));
    }

    fn def(action: &'static str) -> Def {
        Def { kind: Kind::Stop, glyph: Glyph::Stop, action, group: Group::Command }
    }

    /// Where each order stands: the actions of the places, by row.
    fn laid_out(actions: &[&'static str]) -> Vec<Vec<&'static str>> {
        let defs: Vec<Def> = actions.iter().map(|&a| def(a)).collect();
        let (columns, places) = places(&defs);
        assert_eq!(places.len(), 2 * columns);
        assert_eq!(places.iter().flatten().count(), defs.len(), "none lost: {actions:?}");
        places.chunks(columns).map(|row| row.iter().map(|p| p.map_or("", |d| d.action)).collect()).collect()
    }

    /// Every order keeps its place on the plate whoever is selected: moving and fighting in the
    /// upper row, work and the special orders in the lower, an order the selection cannot give
    /// leaving its place empty.
    #[test]
    fn the_orders_keep_their_places() {
        let army = laid_out(&["stop", "move", "attack", "fight", "patrol", "guard", "perspective"]);
        assert_eq!(army, [vec!["stop", "move", "attack", "fight", "patrol", "guard"], vec!["", "", "", "", "", "perspective"]]);
        let commander = laid_out(&["stop", "move", "attack", "fight", "patrol", "guard", "repair", "reclaim", "capture", "area_mex", "dgun", "perspective"]);
        assert_eq!(commander[1], ["repair", "reclaim", "capture", "area_mex", "dgun", "perspective"]);
        // A transport's cargo orders stand where a constructor's work does.
        let transport = laid_out(&["stop", "move", "patrol", "guard", "load", "unload", "perspective"]);
        assert_eq!(transport, [vec!["stop", "move", "", "", "patrol", "guard"], vec!["load", "unload", "", "", "", "perspective"]]);
        // A building's lone Stop.
        assert_eq!(laid_out(&["stop"]), [vec!["stop", "", "", "", "", ""], vec![""; 6]]);
        assert_eq!(laid_out(&[]), [vec![""; 6], vec![""; 6]]);
    }

    /// The fire orders of a selection are its guns'; with none in it they are its transports' that load and
    /// unload by them, in words of their own, never both.
    #[test]
    fn the_fire_orders_are_for_guns_else_for_transports() {
        use ta_sim::Command;
        let mut y = crate::game::clicks::tests::Yard::new();
        let (tank, con) = (y.put("TANK", 0, 100, true), y.put("CON", 0, 140, true));
        let (one, two) = (y.put("FERRY", 0, 200, true), y.put("FERRY", 0, 240, true));
        let set = |units: Vec<UnitId>, fire: u8| Command::SetStates { player: 0, units, fire: Some(fire), movement: None };
        assert!(fire_orders(&y.sim, &[]).is_none());
        assert!(fire_orders(&y.sim, &[con]).is_none());
        // (Nor for a radar whose weapon never fires.)
        let radar = y.put("RADAR", 0, 300, true);
        assert!(fire_orders(&y.sim, &[radar]).is_none());
        y.sim.step(&[set(vec![tank], 1), set(vec![one, two], 2)]);
        let ids = |fire: &FireOrders| fire.units.iter().map(|u| u.id).collect::<Vec<_>>();
        let guns = fire_orders(&y.sim, &[one, con, tank, two]).unwrap();
        assert_eq!((guns.loading, ids(&guns), guns.first(), guns.shown()), (false, vec![tank], 1, FIRE[1]));
        let ferries = fire_orders(&y.sim, &[con, two, one]).unwrap();
        assert_eq!((ferries.loading, ids(&ferries), ferries.first(), ferries.shown()), (true, vec![two, one], 2, LOADING[2]));
        assert_eq!((ferries.settings(), guns.settings()), (&LOADING, &FIRE));
        assert_ne!(ferries.next(), guns.next());
        y.sim.step(&[set(vec![one], 0)]);
        let mixed = fire_orders(&y.sim, &[one, two]).unwrap();
        assert_eq!((mixed.first(), mixed.shown().0, mixed.shown().1), (0, Glyph::MixedLoad, "MIXED LOADING"));
    }

    /// Orders that share a home, all of them to give at once (a transport among constructors): the
    /// first keeps it, the others take the free places, the lower row's first; and more orders than
    /// two rows of six hold take more columns, never a third row.
    #[test]
    fn orders_that_share_a_place_find_another() {
        let mixed = laid_out(&["stop", "move", "attack", "fight", "patrol", "guard", "repair", "reclaim", "load", "unload", "perspective"]);
        assert_eq!(mixed[1], ["repair", "reclaim", "load", "unload", "", "perspective"]);
        // The Commander with a transport: a column more, LOAD over UNLOAD in it.
        let cargo = laid_out(&["stop", "move", "attack", "fight", "patrol", "guard", "repair", "reclaim", "capture", "area_mex", "load", "unload", "dgun", "perspective"]);
        assert_eq!(cargo.iter().map(|row| row[6]).collect::<Vec<_>>(), ["load", "unload"]);
        assert_eq!(cargo[1][..6], ["repair", "reclaim", "capture", "area_mex", "dgun", "perspective"]);
        let every = ["stop", "move", "attack", "fight", "patrol", "guard", "repair", "reclaim", "capture", "resurrect", "area_mex", "load", "unload", "dgun", "remote_view", "teleport", "upgrade", "perspective"];
        let all = laid_out(&every);
        assert_eq!((all.len(), all[0].len()), (2, 9));
        assert_eq!(&all[0][..6], ["stop", "move", "attack", "fight", "patrol", "guard"]);
        assert_eq!(&all[1][..6], ["repair", "reclaim", "capture", "area_mex", "dgun", "perspective"]);
    }

    /// What an upgrade is called: the new type's name where it has its own, its tech level where
    /// only that tells the two apart (the factories), its step along the upgrades where neither
    /// does (the Hives, all of tech 2).
    #[test]
    fn an_upgrade_is_named_by_what_tells_it_apart() {
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("ta-game-upgrade-names-{}", std::process::id()));
        for (name, keys) in [
            ("HIVE1", "Name=The Hive; Category=CORE LEVEL2; UpgradesTo=HIVE2;"),
            ("HIVE2", "Name=The Hive; Category=CORE LEVEL2; UpgradesTo=HIVE3;"),
            ("HIVE3", "Name=The Hive; Category=CORE LEVEL2;"),
            ("LAB1", "Name=Land Factory; Category=ARM LEVEL1; UpgradesTo=LAB2;"),
            ("LAB2", "Name=Land Factory; Category=ARM LEVEL2;"),
            ("SOLAR", "Name=Solar Collector; UpgradesTo=FUSION;"),
            ("FUSION", "Name=Fusion Reactor;"),
        ] {
            let path = dir.join("units").join(format!("{}.fbi", name.to_ascii_lowercase()));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nWorkerTime=10;\n{keys}\n}}\n")).unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 16, height: 16, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![0; 256], features: vec![ta_formats::tnt::FEATURE_NONE; 256], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::ZERO, energy: ta_sim::Fx::ZERO, ai: false };
        let sim = ta_sim::Sim::new(types, data, &map, &Default::default(), 0, &[player], 7);
        let id = |name: &str| sim.types.id(name).unwrap();
        assert_eq!(upgrade_name(&sim, id("HIVE1"), id("HIVE2")), "The Hive II");
        assert_eq!(upgrade_name(&sim, id("HIVE2"), id("HIVE3")), "The Hive III");
        assert_eq!(upgrade_name(&sim, id("HIVE1"), id("HIVE3")), "The Hive III", "a step queued past the next");
        assert_eq!(upgrade_name(&sim, id("LAB1"), id("LAB2")), "Land Factory T2");
        assert_eq!(upgrade_name(&sim, id("SOLAR"), id("FUSION")), "Fusion Reactor");
    }
}
