//! Transports whose script loads and unloads by itself, and the other things mods' scripts do with units
//! by their ids, played out with made-up units and scripts on a flat map (no TA install needed). As
//! TA: Escalation's air transports do: a ferry at LOAD takes aboard its player's units near it, one made
//! before them as well as one made after, at UNLOAD sets them down, at neither does neither; where there
//! is no ground for a unit, its script sees that it kept it; it fires at nobody, and lands flat. The
//! ordinary orders to load and to set down work with it. As its Galactic Gate does: an attack order is a
//! command to the script. As Total Mayhem's multi-lifters do: a shot that loads, and their own way to
//! unload. And a building's module stays on it as its script puts it from one piece onto another.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use ta_data::{GameData, MapInfo};
use ta_formats::cob::{Assembler, Function, Label, X_AXIS, Z_AXIS, op};
use ta_formats::model3do::{Model3do, Piece};
use ta_formats::tnt::{FEATURE_NONE, TntMap};
use ta_sim::host::value::{ACTIVATION, GROUND_HEIGHT, MAX_ID, MY_ID, PIECE_XZ, PIECE_Y, STANDING_FIRE_ORDERS, UNIT_ALLIED, UNIT_HEIGHT, UNIT_IS_ON_THIS_COMP, UNIT_XZ, XZ_HYPOT};
use ta_sim::{Command, Fx, FxVec3, Order, PlayerSetup, Seen, Sim, SimEvent, Target, UnitId, UnitTypes, ferry};

/// A pixel, as scripts and models have it.
const PX: i32 = 1 << 16;
/// The land's height.
const LAND: i64 = 60;

// ---- The made-up scripts

/// `get <value>(<what `arg` puts on the stack>)`.
fn get(f: &mut Function, value: i32, arg: impl FnOnce(&mut Function)) {
    f.push(value);
    arg(f);
    f.push(0).push(0).push(0).op(op::GET);
}

/// Puts the distance over the ground to the unit whose id is in `local` on the stack.
fn distance(f: &mut Function, local: u32) {
    get(f, XZ_HYPOT, |f| {
        get(f, UNIT_XZ, |f| {
            f.push_local(local);
        });
        get(f, UNIT_XZ, |f| {
            f.push(0);
        });
        f.op(op::SUB);
    });
}

/// Goes through every id up to the one in the static `most`: `body` is given the local the id is in,
/// where to go on with the next, and where they end.
fn each_unit(f: &mut Function, most: u32, body: impl FnOnce(&mut Function, u32, Label, Label)) {
    let i = f.local();
    let (again, next, end) = (f.label(), f.label(), f.label());
    f.push(1).pop_local(i);
    f.mark(again).push_local(i).push_static(most).op(op::SET_LESS_OR_EQUAL).jump_if_false(end);
    body(f, i, next, end);
    f.mark(next).push_local(i).push(1).op(op::ADD).pop_local(i).jump(again);
    f.mark(end);
}

/// On to `next` unless the unit in `local` is this far from the script's own.
fn between(f: &mut Function, local: u32, from: i32, to: i32, next: Label) {
    distance(f, local);
    f.push(from * PX).op(op::SET_GREATER).jump_if_false(next);
    distance(f, local);
    f.push(to * PX).op(op::SET_LESS).jump_if_false(next);
}

/// On to `next` unless the unit in `local` is aboard: right where the script's own unit is, and not it.
fn aboard(f: &mut Function, local: u32, next: Label) {
    f.push_local(local).push(MY_ID).op(op::GET_UNIT_VALUE).op(op::SET_NOT_EQUAL).jump_if_false(next);
    distance(f, local);
    f.push(3 * PX).op(op::SET_LESS_OR_EQUAL).jump_if_false(next);
}

fn attach(f: &mut Function, local: u32, piece: i32) {
    f.push_local(local).push(piece).push(0).op(op::ATTACH_UNIT);
}

fn add(f: &mut Function, var: u32, by: i32) {
    f.push_static(var).push(by).op(op::ADD).pop_static(var);
}

/// How many units the made-up ferry has room for, how tall each at most (px), and how near it finds them (one
/// that can be switched off as well, a hovercraft: farther off, as TA: Escalation's do).
const ROOM: i32 = 3;
const TALLEST: i32 = 30;
const REACH: i32 = 100;
const HULLS_REACH: i32 = 150;

/// A ferry's script, in the manner of TA: Escalation's. It keeps the highest id a unit may have as it is
/// made. Every half second it stands still (and, `switched`, is on) it looks at its fire orders: at 0 it
/// takes aboard whoever of its player's is near, one after another, and counts who came; at 1 it puts
/// them out one after another on an arm, ahead of its nose and on to a side, lets go, draws the arm in and
/// looks whether the unit came along with it: then it takes that one back inside. (A `switched` one lets
/// go in the same breath as it puts the unit on its arm; a slow one is `pause` ms about each.) As it dies
/// it lets go of them all. One that flies looks every three seconds of its flight, from a second and a half into it
/// on, where it is: a hand's breadth over the ground it takes itself to be lost, and a lost one does nothing.
fn ferry_script(switched: bool, pause: i32) -> Vec<u8> {
    let mut s = Assembler::new(vec!["base".into(), "arm".into()]);
    let (most, count, still) = (s.static_var(), s.static_var(), s.static_var());
    let (flies, lost) = (s.static_var(), s.static_var());
    let (track, take, put, watch) = (s.declare("Track"), s.declare("Take"), s.declare("Put"), s.declare("Watch"));

    let mut f = Function::new(0);
    f.push(MAX_ID).op(op::GET_UNIT_VALUE).pop_static(most);
    f.push(1).pop_static(still).start_script(track, 0).ret(0);
    s.define("Create", f);
    for (name, now) in [("StartMoving", 0), ("MoveRate1", 1), ("MoveRate2", 0), ("MoveRate3", 0), ("StopMoving", 1)] {
        let mut f = Function::new(0);
        f.push(now).pop_static(still).ret(0);
        s.define(name, f);
    }

    let mut f = Function::new(0);
    let (again, unload) = (f.label(), f.label());
    f.mark(again).push(500).op(op::SLEEP).push_static(still).jump_if_false(again);
    f.push_static(lost).push(0).op(op::SET_EQUAL).jump_if_false(again);
    if switched {
        f.push(ACTIVATION).op(op::GET_UNIT_VALUE).jump_if_false(again);
    }
    f.push(STANDING_FIRE_ORDERS).op(op::GET_UNIT_VALUE).push(0).op(op::SET_EQUAL).jump_if_false(unload).call_script(take, 0);
    f.mark(unload).push(STANDING_FIRE_ORDERS).op(op::GET_UNIT_VALUE).push(1).op(op::SET_EQUAL).jump_if_false(again).call_script(put, 0);
    f.jump(again);
    s.define("Track", f);

    if !switched {
        let mut f = Function::new(0);
        f.push(1500).op(op::SLEEP).push(1).pop_static(flies).start_script(watch, 0).ret(0);
        s.define("Activate", f);
        let mut f = Function::new(0);
        f.push(0).pop_static(flies).ret(0);
        s.define("Deactivate", f);
    }
    let mut f = Function::new(0);
    let (again, end) = (f.label(), f.label());
    f.mark(again).push_static(flies).jump_if_false(end);
    get(&mut f, PIECE_Y, |f| {
        f.push(0);
    });
    get(&mut f, GROUND_HEIGHT, |f| {
        get(f, PIECE_XZ, |f| {
            f.push(0);
        });
    });
    f.op(op::SUB).push(12 * PX).op(op::SET_LESS).pop_static(lost).push(3000).op(op::SLEEP).jump(again);
    f.mark(end).ret(0);
    s.define("Watch", f);

    let mut f = Function::new(0);
    each_unit(&mut f, most, |f, i, next, end| {
        f.push_static(count).push(ROOM).op(op::SET_LESS).jump_if_false(end);
        get(f, UNIT_ALLIED, |f| {
            f.push_local(i);
        });
        f.jump_if_false(next);
        between(f, i, 3, if switched { HULLS_REACH } else { REACH }, next);
        get(f, UNIT_HEIGHT, |f| {
            f.push_local(i);
        });
        f.push(TALLEST * PX).op(op::SET_LESS).jump_if_false(next);
        attach(f, i, -1);
        f.push(1).op(op::SLEEP);
        aboard(f, i, next);
        add(f, count, 1);
    });
    f.ret(0);
    s.define("Take", f);

    let mut f = Function::new(0);
    let nth = f.local();
    f.push(0).pop_local(nth);
    each_unit(&mut f, most, |f, i, next, end| {
        f.push_static(count).jump_if_false(end);
        aboard(f, i, next);
        if pause > 0 {
            f.push(pause).op(op::SLEEP);
        }
        f.push(150 * PX).move_now(1, Z_AXIS).push_local(nth).push(48 * PX).op(op::MUL).move_now(1, X_AXIS);
        attach(f, i, 1);
        if !switched {
            f.push(1).op(op::SLEEP);
        }
        f.push_local(i).op(op::DROP_UNIT);
        f.push(0).move_now(1, Z_AXIS).push(0).move_now(1, X_AXIS);
        let kept = f.label();
        distance(f, i);
        f.push(3 * PX).op(op::SET_GREATER).jump_if_false(kept);
        add(f, count, -1);
        f.push_local(nth).push(1).op(op::ADD).pop_local(nth).jump(next);
        f.mark(kept);
        attach(f, i, -1);
    });
    f.ret(0);
    s.define("Put", f);

    let mut f = Function::new(2);
    each_unit(&mut f, most, |f, i, next, _| {
        aboard(f, i, next);
        f.push_local(i).op(op::DROP_UNIT);
    });
    f.push(1).pop_local(1).ret(0);
    s.define("Killed", f);
    s.finish().to_bytes()
}

/// A gate's script, in the manner of TA: Escalation's: aimed, it brings its player's units from afar to
/// itself, counts how often it was aimed, and never answers that it is ready to fire.
fn gate_script() -> Vec<u8> {
    let mut s = Assembler::new(vec!["base".into(), "arm".into()]);
    let (most, aimed) = (s.static_var(), s.static_var());
    let bring = s.declare("Bring");
    let mut f = Function::new(2);
    f.push(MAX_ID).op(op::GET_UNIT_VALUE).pop_static(most);
    add(&mut f, aimed, 1);
    f.start_script(bring, 0).ret(0);
    s.define("AimPrimary", f);
    let mut f = Function::new(0);
    each_unit(&mut f, most, |f, i, next, _| {
        get(f, UNIT_ALLIED, |f| {
            f.push_local(i);
        });
        f.jump_if_false(next);
        between(f, i, 500, 5000, next);
        attach(f, i, 1);
        f.push(1).op(op::SLEEP).push_local(i).op(op::DROP_UNIT);
    });
    f.ret(0);
    s.define("Bring", f);
    s.finish().to_bytes()
}

/// A multi-lifter's script, in the manner of Total Mayhem's: its shot takes aboard whoever stands under it
/// and is its player's (asked only whether they are "on this computer"), on its links, and counts them;
/// what one order takes hangs from the hook; told `EndTransport`, it sets down those on its links, and
/// only once none is left counts on from nothing.
fn lifter_script() -> Vec<u8> {
    let mut s = Assembler::new(vec!["base".into(), "hook".into(), "link".into()]);
    let (most, count) = (s.static_var(), s.static_var());
    let mut f = Function::new(2);
    f.ret(1);
    s.define("AimPrimary", f);
    let mut f = Function::new(0);
    f.push(MAX_ID).op(op::GET_UNIT_VALUE).pop_static(most);
    each_unit(&mut f, most, |f, i, next, _| {
        get(f, UNIT_IS_ON_THIS_COMP, |f| {
            f.push_local(i);
        });
        f.jump_if_false(next);
        between(f, i, 3, 200, next);
        attach(f, i, 2);
        add(f, count, 1);
    });
    f.ret(0);
    s.define("FirePrimary", f);
    let mut f = Function::new(1);
    f.push(1).pop_local(0).ret(0);
    s.define("QueryTransport", f);
    let mut f = Function::new(0);
    let (looking, done) = (f.label(), f.label());
    f.mark(looking).push_static(count).jump_if_false(done);
    each_unit(&mut f, most, |f, i, next, _| {
        aboard(f, i, next);
        f.push_local(i).op(op::DROP_UNIT);
        add(f, count, -1);
        f.push(100).op(op::SLEEP);
    });
    f.push(100).op(op::SLEEP).jump(looking);
    f.mark(done).ret(0);
    s.define("EndTransport", f);
    s.finish().to_bytes()
}

/// A transport with a boom: a second long in taking a unit aboard, and in setting one down. With a
/// `mate` it has scripts it starts do either, and waits for them.
fn boom_script(mate: bool) -> Vec<u8> {
    let mut s = Assembler::new(vec!["base".into(), "arm".into()]);
    let mut take = Function::new(1);
    take.push(1000).op(op::SLEEP);
    attach(&mut take, 0, 1);
    take.ret(0);
    let mut drop = Function::new(2);
    drop.push(1000).op(op::SLEEP).push_local(0).op(op::DROP_UNIT).ret(0);
    for (name, work, args) in [("TransportPickup", take, 1), ("TransportDrop", drop, 2)] {
        if !mate {
            s.define(name, work);
            continue;
        }
        let work = s.define(&format!("Mate{name}"), work);
        let mut f = Function::new(args);
        (0..args).for_each(|i| {
            f.push_local(i);
        });
        f.start_script(work, args).push(3000).op(op::SLEEP).ret(0);
        s.define(name, f);
    }
    s.finish().to_bytes()
}

/// A building's that takes the module beside it on and, twice a second from then on, puts it from its pad
/// onto its pad again: lets it go and takes it on in one breath. It asks nobody whose they are. (It goes through the ids up to the highest
/// and leaves that one out, as some of the mods' do: nobody has it.)
fn holder_script() -> Vec<u8> {
    let mut s = Assembler::new(vec!["base".into(), "arm".into()]);
    let most = s.static_var();
    let hold = s.declare("Hold");
    let mut f = Function::new(0);
    f.start_script(hold, 0).ret(0);
    s.define("Create", f);
    let mut f = Function::new(0);
    let again = f.label();
    f.mark(again).push(500).op(op::SLEEP).push(MAX_ID).op(op::GET_UNIT_VALUE).push(1).op(op::SUB).pop_static(most);
    each_unit(&mut f, most, |f, i, next, _| {
        f.push_local(i).push(MY_ID).op(op::GET_UNIT_VALUE).op(op::SET_NOT_EQUAL).jump_if_false(next);
        distance(f, i);
        f.push(REACH * PX).op(op::SET_LESS).jump_if_false(next);
        f.push_local(i).op(op::DROP_UNIT);
        attach(f, i, 1);
    });
    f.jump(again);
    s.define("Hold", f);
    s.finish().to_bytes()
}

// ---- The made-up units

fn data_of(files: &[(String, String)]) -> GameData {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("ta-sim-ferries-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_mod_dir(&dir, "test").unwrap();
    let data = GameData::load(&vfs);
    std::fs::remove_dir_all(&dir).ok();
    data
}

fn unit(name: &str, keys: &str) -> (String, String) {
    (format!("units/{}.fbi", name.to_ascii_lowercase()), format!("[UNITINFO]\n{{\nUnitName={name};\nObjectname={name};\nMaxDamage=1000;\nSightDistance=600;\n{keys}\n}}\n"))
}

/// A model so tall (px), of a root and the pieces given at its middle.
fn model(height: i32, pieces: &[&str]) -> Vec<u8> {
    let piece = |name: &str, parent: Option<usize>, vertices: Vec<[i32; 3]>, children: Vec<usize>| Piece { name: name.into(), parent, offset: [0; 3], vertices, primitives: Vec::new(), selection_primitive: None, children };
    let mut all = vec![piece("base", None, vec![[0; 3], [0, height * PX, 0]], (1..=pieces.len()).collect())];
    all.extend(pieces.iter().map(|name| piece(name, Some(0), Vec::new(), Vec::new())));
    Model3do { pieces: all }.to_bytes()
}

const FLIER: &str = "CanFly=1; CanMove=1; CanLoad=1; MaxVelocity=6; Acceleration=0.4; BrakeRate=1.5; TurnRate=600; CruiseAlt=80; FootprintX=2; FootprintZ=2;";
const WALKER: &str = "CanMove=1; BMcode=1; MaxVelocity=1.5; Acceleration=0.5; BrakeRate=1; TurnRate=2000; FootprintX=1; FootprintZ=1; MaxWaterDepth=5;";

struct Play {
    sim: Sim,
    /// Who was taken aboard and set down so far, what orders failed and why, and which weapons fired.
    loaded: Vec<UnitId>,
    unloaded: Vec<UnitId>,
    failed: Vec<&'static str>,
    shots: usize,
}

impl Play {
    fn new() -> Play {
        Play::on(|_, _| LAND as u8)
    }

    /// On land with a lake 30 px deep from x = 900 to x = 1700.
    fn with_a_lake() -> Play {
        Play::on(|x, _| if (56..106).contains(&x) { 10 } else { LAND as u8 })
    }

    /// A long land with a wall along its middle, and at its west end a way round it, or none.
    fn with_a_wall(way_round: bool) -> Play {
        Play::over((500, 120), |x, z| if (58..62).contains(&z) && (x >= 10 || !way_round) { 200 } else { LAND as u8 })
    }

    fn on(height: impl Fn(usize, usize) -> u8) -> Play {
        Play::over((160, 160), height)
    }

    fn over((wide, deep): (usize, usize), height: impl Fn(usize, usize) -> u8) -> Play {
        let data = Arc::new(data_of(&[
            unit("FERRY", &format!("{FLIER} CanAttack=1; StandingFireOrder=0; Weapon1=NULL_GUN;")),
            unit("SLOW", &format!("{FLIER} CanAttack=1; StandingFireOrder=0; Weapon1=NULL_GUN;")),
            // The same with orders of the game's own as well while it is switched off, by water and land.
            unit("HULL", "CanMove=1; CanHover=1; BMcode=1; CanLoad=1; OnOffable=1; ActivateWhenBuilt=1; TransportCapacity=20; TransportSize=5; StandingFireOrder=2; MaxVelocity=3; Acceleration=0.3; BrakeRate=1; TurnRate=900; FootprintX=3; FootprintZ=3; MaxSlope=20;"),
            // As big as the largest of them, and slow.
            unit("HULK", "CanMove=1; CanHover=1; BMcode=1; CanLoad=1; OnOffable=1; ActivateWhenBuilt=1; TransportCapacity=20; TransportSize=5; StandingFireOrder=2; MaxVelocity=1.2; Acceleration=0.05; BrakeRate=0.2; TurnRate=300; FootprintX=7; FootprintZ=7; MaxSlope=20;"),
            unit("LIFTER", &format!("{FLIER} CanAttack=1; HoverAttack=1; TransportCapacity=12; TransportSize=5; Weapon1=HOOKS; Weapon3=GUN;")),
            unit("BOOM", "CanMove=1; BMcode=1; CanLoad=1; TransportCapacity=3; TransportSize=5; MaxVelocity=2; Acceleration=0.3; BrakeRate=1; TurnRate=900; FootprintX=3; FootprintZ=3; MaxSlope=20;"),
            unit("WINCH", "CanMove=1; BMcode=1; CanLoad=1; TransportCapacity=3; TransportSize=5; MaxVelocity=2; Acceleration=0.3; BrakeRate=1; TurnRate=900; FootprintX=3; FootprintZ=3; MaxSlope=20;"),
            // The lifter's script on wheels: its gun reaches farther than its hooks.
            unit("CRANE", "CanMove=1; BMcode=1; CanAttack=1; TransportCapacity=12; TransportSize=5; MaxVelocity=2; Acceleration=0.3; BrakeRate=1; TurnRate=900; FootprintX=3; FootprintZ=3; MaxSlope=20; Weapon1=HOOKS; Weapon3=GUN;"),
            unit("GATE", "CanAttack=1; FootprintX=4; FootprintZ=4; Weapon1=LINK;"),
            // Harmless too, but nothing a script waits for: it fires at will like any gun.
            unit("DUMMY", "CanAttack=1; FootprintX=2; FootprintZ=2; Weapon1=NULL_GUN;"),
            // Fired on command, but a gun.
            unit("ZAPPER", "CanAttack=1; FootprintX=2; FootprintZ=2; Weapon1=ZAP;"),
            unit("HOLDER", "FootprintX=4; FootprintZ=4;"),
            unit("MODULE", "FootprintX=1; FootprintZ=1; EnergyMake=50;"),
            unit("KBOT", &format!("{WALKER} EnergyMake=2;")),
            unit("CAPTOR", "CanCapture=1; WorkerTime=100; FootprintX=2; FootprintZ=2;"),
            unit("GIANT", &format!("{WALKER} FootprintX=2; FootprintZ=2;")),
            unit("RUNNER", "CanMove=1; BMcode=1; MaxVelocity=16; Acceleration=16; BrakeRate=16; TurnRate=20000; FootprintX=1; FootprintZ=1; MaxWaterDepth=5;"),
            unit("KILLER", "CanAttack=1; FootprintX=2; FootprintZ=2; Weapon1=DOOM;"),
            (
                "weapons/all.tdf".into(),
                "[NULL_GUN] { range=750; reloadtime=1; weaponvelocity=300; tolerance=65535; [DAMAGE] { default=0; } }\n\
                 [LINK] { range=5000; reloadtime=1; weaponvelocity=300; interceptor=1; coverage=10; tolerance=65535; [DAMAGE] { default=0; } }\n\
                 [HOOKS] { range=120; reloadtime=2; weaponvelocity=300; commandfire=1; tolerance=3000; [DAMAGE] { default=0; } }\n\
                 [ZAP] { range=200; reloadtime=1; weaponvelocity=300; commandfire=1; tolerance=65535; [DAMAGE] { default=500; } }\n\
                 [GUN] { range=300; reloadtime=0.5; weaponvelocity=400; turret=1; [DAMAGE] { default=1; } }\n\
                 [DOOM] { range=600; reloadtime=9; weaponvelocity=900; turret=1; tolerance=9000; [DAMAGE] { default=9000; } }"
                    .into(),
            ),
        ]));
        let files = HashMap::from([
            ("scripts/ferry.cob", ferry_script(false, 0)),
            ("scripts/slow.cob", ferry_script(false, 4000)),
            ("scripts/hull.cob", ferry_script(true, 0)),
            ("scripts/hulk.cob", ferry_script(true, 0)),
            ("scripts/lifter.cob", lifter_script()),
            ("scripts/crane.cob", lifter_script()),
            ("scripts/boom.cob", boom_script(false)),
            ("scripts/winch.cob", boom_script(true)),
            ("scripts/gate.cob", gate_script()),
            ("scripts/holder.cob", holder_script()),
            ("objects3d/ferry.3do", model(20, &["arm"])),
            ("objects3d/slow.3do", model(20, &["arm"])),
            ("objects3d/hull.3do", model(20, &["arm"])),
            ("objects3d/hulk.3do", model(20, &["arm"])),
            ("objects3d/lifter.3do", model(20, &["hook", "link"])),
            ("objects3d/crane.3do", model(20, &["hook", "link"])),
            ("objects3d/boom.3do", model(20, &["arm"])),
            ("objects3d/winch.3do", model(20, &["arm"])),
            ("objects3d/gate.3do", model(20, &["arm"])),
            ("objects3d/holder.3do", model(20, &["arm"])),
            ("objects3d/kbot.3do", model(20, &[])),
            ("objects3d/runner.3do", model(20, &[])),
            ("objects3d/giant.3do", model(40, &[])),
        ]);
        let types = Arc::new(UnitTypes::compile(&data, &|p| files.get(p).cloned()));
        let heights = (0..wide * deep).map(|k| height(k % wide, k / wide)).collect();
        let map = TntMap { width: wide as u32, height: deep as u32, sea_level: 40, tiles: Vec::new(), tile_map: Vec::new(), heights, features: vec![FEATURE_NONE; wide * deep], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let setups: Vec<PlayerSetup> = (0..2).map(|i| PlayerSetup { side: "ARM".into(), color: i, start: FxVec3::ZERO, metal: Fx::from_int(1000), energy: Fx::from_int(1000), ai: false }).collect();
        let mut sim = Sim::new(types, data, &map, &MapInfo::default(), 0, &setups, 7);
        sim.los_enabled = false;
        Play { sim, loaded: Vec::new(), unloaded: Vec::new(), failed: Vec::new(), shots: 0 }
    }

    fn put(&mut self, name: &str, owner: u8, x: i64, z: i64) -> UnitId {
        self.sim.spawn_unit(self.sim.types.id(name).unwrap(), owner, FxVec3::from_ints(x, LAND, z), 0, true).unwrap()
    }

    /// `n` of a kind in a row, 32 px apart.
    fn row(&mut self, name: &str, n: i64, x: i64, z: i64) -> Vec<UnitId> {
        (0..n).map(|k| self.put(name, 0, x + 32 * k, z)).collect()
    }

    fn step(&mut self, commands: &[Command]) {
        self.sim.step(commands);
        for e in self.sim.take_events() {
            match e {
                SimEvent::UnitLoaded { unit, .. } => self.loaded.push(unit),
                SimEvent::UnitUnloaded { unit, .. } => self.unloaded.push(unit),
                SimEvent::OrderFailed { reason, .. } => self.failed.push(reason),
                SimEvent::WeaponFired { .. } => self.shots += 1,
                _ => {}
            }
        }
    }

    fn run(&mut self, seconds: u32) {
        self.ticks(30 * seconds);
    }

    fn ticks(&mut self, n: u32) {
        for _ in 0..n {
            self.step(&[]);
        }
    }

    /// Plays until `done`, at most so many seconds: whether it was.
    fn until(&mut self, seconds: u32, done: impl Fn(&Sim) -> bool) -> bool {
        for _ in 0..30 * seconds {
            if done(&self.sim) {
                return true;
            }
            self.step(&[]);
        }
        done(&self.sim)
    }

    fn fire(&mut self, units: &[UnitId], to: u8) {
        self.step(&[Command::SetStates { player: 0, units: units.to_vec(), fire: Some(to), movement: None }]);
    }

    fn order(&mut self, unit: UnitId, order: Order, queue: bool) {
        self.step(&[Command::Order { player: 0, units: vec![unit], order, queue }]);
    }

    fn aboard(&self, transport: UnitId, who: &[UnitId]) -> usize {
        who.iter().filter(|&&u| self.sim.unit(u).is_some_and(|u| u.carried_by == Some(transport))).count()
    }

    fn at(&self, u: UnitId) -> (i64, i64) {
        let p = self.sim.unit(u).unwrap().pos;
        (p.x.to_int(), p.z.to_int())
    }

    fn orders(&self, u: UnitId) -> usize {
        self.sim.unit(u).unwrap().orders.len()
    }

    fn statics(&self, u: UnitId) -> Vec<i32> {
        self.sim.unit(u).unwrap().cob.as_ref().unwrap().statics.clone()
    }
}

fn near(a: (i64, i64), b: (i64, i64), within: i64) -> bool {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) <= within * within
}

// ---- What they do

/// What each kind is taken for, by its files and its script alone.
#[test]
fn a_transports_script_tells_whether_it_loads_by_its_fire_orders() {
    let p = Play::new();
    let kinds = |f: &dyn Fn(&ta_sim::UnitType) -> bool| p.sim.types.types.iter().filter(|t| f(t)).map(|t| t.name.clone()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(kinds(&|t| t.loads_by_fire_orders), ["FERRY", "HULK", "HULL", "SLOW"].map(String::from).into());
    assert_eq!(kinds(&|t| t.script_weapon), ["CRANE", "GATE", "LIFTER"].map(String::from).into(), "not a harmless gun fired at will, nor a gun fired on command");
    assert_eq!(kinds(&|t| t.carries_passengers()), ["BOOM", "CRANE", "FERRY", "HULK", "HULL", "LIFTER", "SLOW", "WINCH"].map(String::from).into());
}

/// The button: at LOAD the ferry takes on who stands near it, at CARRY it keeps them, at UNLOAD it sets
/// them down. Whether it was made before them or after: it kept the highest id there was as it was made.
#[test]
fn a_ferry_loads_and_unloads_as_its_button_says() {
    for before in [true, false] {
        let mut p = Play::new();
        let first = before.then(|| p.put("FERRY", 0, 500, 500));
        let kbots = p.row("KBOT", 3, 470, 540);
        let ferry = first.unwrap_or_else(|| p.put("FERRY", 0, 500, 500));
        assert_eq!(p.sim.unit(ferry).unwrap().fire_state, ferry::LOAD, "made so, as its file says");
        p.run(3);
        assert_eq!(p.aboard(ferry, &kbots), 3, "made {} them", if before { "before" } else { "after" });
        assert_eq!(p.loaded, kbots);
        p.fire(&[ferry], ferry::CARRY);
        p.order(ferry, Order::Move(FxVec3::from_ints(500, LAND, 1500)), false);
        assert!(p.until(20, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
        p.run(4);
        assert_eq!(p.aboard(ferry, &kbots), 3, "kept aboard");
        p.fire(&[ferry], ferry::UNLOAD);
        p.run(3);
        assert_eq!((p.aboard(ferry, &kbots), p.unloaded.len()), (0, 3));
        for (k, &u) in kbots.iter().enumerate() {
            let u = p.sim.unit(u).unwrap();
            assert!(u.carried_by.is_none() && u.pos.y == Fx::from_int(LAND), "on the ground");
            assert!(kbots[..k].iter().all(|&o| !near(p.at(o), p.at(u.id), 12)), "beside each other");
        }
        // Nobody is taken on again until the button says so.
        p.run(3);
        assert_eq!(p.loaded.len(), 3);
    }
}

/// It takes as many as its script has room for and none its script has no room for, no enemy, and nobody
/// that stands too far off.
#[test]
fn a_ferry_takes_on_whom_its_script_finds_room_for() {
    let mut p = Play::new();
    let kbots = p.row("KBOT", 4, 460, 540);
    let giant = p.put("GIANT", 0, 500, 460);
    let theirs = p.put("KBOT", 1, 540, 480);
    let far = p.put("KBOT", 0, 500, 640);
    let ferry = p.put("FERRY", 0, 500, 500);
    p.run(5);
    assert_eq!(p.aboard(ferry, &kbots), 3, "it has room for three");
    assert_eq!(p.aboard(ferry, &[giant, theirs, far]), 0);
    assert_eq!(p.statics(ferry)[1], 3, "and counts three");
}

/// Over water there is no ground to set a kbot down on: its script sees that it still has it, and sets it
/// down once there is.
#[test]
fn a_unit_that_cannot_be_set_down_stays_aboard_and_the_script_sees_it() {
    let mut p = Play::with_a_lake();
    let ferry = p.put("FERRY", 0, 500, 500);
    let kbots = p.row("KBOT", 2, 480, 540);
    p.run(3);
    assert_eq!(p.aboard(ferry, &kbots), 2);
    p.fire(&[ferry], ferry::CARRY);
    p.order(ferry, Order::Move(FxVec3::from_ints(1300, LAND, 1200)), false);
    assert!(p.until(30, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
    p.run(1);
    p.fire(&[ferry], ferry::UNLOAD);
    p.run(4);
    assert_eq!((p.aboard(ferry, &kbots), p.unloaded.len(), p.statics(ferry)[1]), (2, 0, 2), "over the lake");
    p.order(ferry, Order::Move(FxVec3::from_ints(2100, LAND, 1200)), false);
    p.run(12);
    assert_eq!((p.aboard(ferry, &kbots), p.unloaded.len(), p.statics(ferry)[1]), (0, 2, 0), "over land");
}

/// The order to load goes to the unit it names and to nobody beside it, hovers near it, not over it, and
/// leaves the button at CARRY. The order to set down does so at the place it names.
#[test]
fn the_ordinary_orders_load_and_unload_a_ferry() {
    let mut p = Play::new();
    let ferry = p.put("FERRY", 0, 500, 500);
    p.fire(&[ferry], ferry::CARRY);
    let kbots = p.row("KBOT", 4, 1400, 1400);
    p.order(ferry, Order::Load(kbots[1]), false);
    p.order(ferry, Order::Load(kbots[2]), true);
    assert!(p.until(25, |sim| sim.unit(ferry).unwrap().orders.is_empty()), "over once they are aboard");
    p.run(3);
    assert_eq!((p.aboard(ferry, &kbots[1..3]), p.aboard(ferry, &kbots)), (2, 2), "they alone");
    assert_eq!(p.sim.unit(ferry).unwrap().fire_state, ferry::CARRY);
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    p.order(ferry, Order::Unload(FxVec3::from_ints(700, LAND, 1900)), false);
    assert!(p.until(25, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
    assert_eq!(p.aboard(ferry, &kbots), 0);
    assert!(near(p.at(kbots[1]), (700, 1900), 24), "the first where it was told: {:?}", p.at(kbots[1]));
    assert!(near(p.at(kbots[2]), p.at(kbots[1]), 80), "the next beside it: {:?}", p.at(kbots[2]));
    p.run(4);
    assert_eq!((p.aboard(ferry, &kbots), p.sim.unit(ferry).unwrap().fire_state), (0, ferry::CARRY), "and taken on no more");
}

/// What an order cannot do is said, and is over: no room left (the pickups queued behind it with it), too
/// large a unit, an enemy's; and it goes after a unit that walks off.
#[test]
fn a_ferrys_orders_end() {
    let mut p = Play::new();
    let ferry = p.put("FERRY", 0, 500, 500);
    p.fire(&[ferry], ferry::CARRY);
    let kbots = p.row("KBOT", 6, 700, 700);
    for (k, &u) in kbots.iter().enumerate() {
        p.order(ferry, Order::Load(u), k > 0);
    }
    p.order(ferry, Order::Move(FxVec3::from_ints(1500, LAND, 500)), true);
    assert!(p.until(60, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
    assert_eq!((p.aboard(ferry, &kbots), &p.failed[..]), (3, &["cannot carry that"][..]), "said once");
    assert!(near(p.at(ferry), (1500, 500), 24), "and on with what comes after: {:?}", p.at(ferry));

    let mut p = Play::new();
    let ferry = p.put("FERRY", 0, 500, 500);
    let (giant, theirs) = (p.put("GIANT", 0, 700, 700), p.put("KBOT", 1, 900, 700));
    p.order(ferry, Order::Load(theirs), false);
    p.run(1);
    assert_eq!((p.orders(ferry), &p.failed[..]), (0, &["cannot carry that"][..]), "an enemy's: at once");
    let flier = p.put("FERRY", 0, 900, 900);
    p.order(ferry, Order::Load(flier), false);
    p.run(1);
    assert_eq!((p.orders(ferry), p.failed.len()), (0, 2), "another aircraft: at once too");
    p.order(ferry, Order::Load(giant), false);
    assert!(p.until(25, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
    assert_eq!((p.aboard(ferry, &[giant, theirs, flier]), p.failed.len()), (0, 3));

    let mut p = Play::new();
    let ferry = p.put("FERRY", 0, 500, 500);
    let kbot = p.put("KBOT", 0, 1000, 500);
    p.order(kbot, Order::Move(FxVec3::from_ints(1000, LAND, 2300)), false);
    p.order(ferry, Order::Load(kbot), false);
    assert!(p.until(30, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
    assert_eq!(p.aboard(ferry, &[kbot]), 1, "taken on as it walked: {:?}", p.at(kbot));
}

/// A transport of any kind goes all the way round to a place beyond a wall, some 15,000 px, and sets
/// everyone down there, and only there: it was once enough to be sent, and they were there at once.
#[test]
fn a_transport_goes_all_the_way_round() {
    for (name, on) in [("BOOM", false), ("HULL", false), ("HULL", true)] {
        // (From straight across the wall, and from farther off.)
        for x in [7500, 5500] {
            let mut p = Play::with_a_wall(true);
            let transport = p.put(name, 0, x, 480);
            let kbots = p.row("KBOT", 2, x + 60, 480);
            p.step(&[Command::SetActive { player: 0, units: vec![transport], on }]);
            for (k, &u) in kbots.iter().enumerate() {
                p.order(transport, Order::Load(u), k > 0);
            }
            assert!(p.until(30, |sim| sim.unit(transport).unwrap().orders.is_empty()), "{name} {on}");
            assert_eq!(p.aboard(transport, &kbots), 2, "{name} {on}: {:?}", p.failed);
            p.order(transport, Order::Unload(FxVec3::from_ints(7500, LAND, 1460)), false);
            for _ in 0..30 * 400 {
                p.step(&[]);
                for u in std::mem::take(&mut p.unloaded) {
                    assert!(near(p.at(u), p.at(transport), 320), "{name} {on}: {:?} set down from {:?}", p.at(u), p.at(transport));
                }
                if p.orders(transport) == 0 {
                    break;
                }
            }
            assert!(p.failed.is_empty() && p.aboard(transport, &kbots) == 0, "{name} {on}: {:?} at {:?}", p.failed, p.at(transport));
            assert!(kbots.iter().all(|&k| near(p.at(k), (7500, 1460), 300)), "{name} {on}: {:?}", kbots.iter().map(|&k| p.at(k)).collect::<Vec<_>>());
            // And back for one that stayed behind.
            let last = p.put("KBOT", 0, 7500, 480);
            p.order(transport, Order::Load(last), false);
            assert!(p.until(400, |sim| sim.unit(transport).unwrap().orders.is_empty()), "{name} {on}");
            assert_eq!(p.aboard(transport, &[last]), 1, "{name} {on}: {:?} at {:?}", p.failed, p.at(transport));
        }
    }
}

/// Where there is no way, it goes as near as it gets, says so and keeps its cargo aboard.
#[test]
fn a_transport_that_cannot_get_there_keeps_its_cargo() {
    for (name, on) in [("BOOM", false), ("HULL", false), ("HULL", true)] {
        for x in [7500, 5500] {
            let mut p = Play::with_a_wall(false);
            let transport = p.put(name, 0, x, 480);
            let kbots = p.row("KBOT", 2, x + 60, 480);
            p.step(&[Command::SetActive { player: 0, units: vec![transport], on }]);
            for (k, &u) in kbots.iter().enumerate() {
                p.order(transport, Order::Load(u), k > 0);
            }
            assert!(p.until(30, |sim| sim.unit(transport).unwrap().orders.is_empty()), "{name} {on}");
            let looked = p.sim.stats.path_searches;
            p.order(transport, Order::Unload(FxVec3::from_ints(7500, LAND, 1460)), false);
            assert!(p.until(90, |sim| sim.unit(transport).unwrap().orders.is_empty()), "{name} {on}");
            assert_eq!((p.aboard(transport, &kbots), p.unloaded.len(), &p.failed[..]), (2, 0, &["out of reach"][..]), "{name} {on}");
            assert_eq!(p.sim.stats.path_searches - looked, 1, "{name} {on}: a way is looked for once");
            // Nor is a unit over there taken aboard from here.
            let there = p.put("KBOT", 0, 7500, 1460);
            p.order(transport, Order::Load(there), false);
            assert!(p.until(90, |sim| sim.unit(transport).unwrap().orders.is_empty()), "{name} {on}");
            assert_eq!((p.aboard(transport, &[there]), &p.failed[1..]), (0, &["out of reach"][..]), "{name} {on}");
        }
    }
}

/// One too large for it does not keep the smaller ones behind it from getting on.
#[test]
fn a_unit_with_no_room_leaves_the_smaller_ones_their_turn() {
    for (name, x) in [("FERRY", 1200), ("HULL", 700)] {
        let mut p = Play::new();
        let transport = p.put(name, 0, 500, 500);
        p.fire(&[transport], ferry::CARRY);
        let giants = p.row("GIANT", 2, x, 700);
        let kbots = p.row("KBOT", 2, x, 1100);
        for (k, &u) in [giants[0], giants[1], kbots[0], kbots[1]].iter().enumerate() {
            p.order(transport, Order::Load(u), k > 0);
        }
        assert!(p.until(60, |sim| sim.unit(transport).unwrap().orders.is_empty()), "{name}");
        assert_eq!((p.aboard(transport, &kbots), p.aboard(transport, &giants), &p.failed[..]), (2, 0, &["cannot carry that"][..]), "{name}: both giants at once");
    }
}

/// Stop, another order or the button, while it loads or sets down: it does what it was told last.
#[test]
fn a_ferry_does_what_it_was_told_last() {
    let setting_down = |p: &mut Play| {
        let ferry = p.put("FERRY", 0, 500, 500);
        let kbots = p.row("KBOT", 3, 470, 540);
        p.run(3);
        assert_eq!(p.aboard(ferry, &kbots), 3);
        p.order(ferry, Order::Unload(FxVec3::from_ints(500, LAND, 1200)), false);
        (ferry, kbots)
    };
    // Stopped on its way: nobody is set down, and nobody is taken on.
    let mut p = Play::new();
    let (ferry, kbots) = setting_down(&mut p);
    p.run(1);
    assert_eq!(p.sim.unit(ferry).unwrap().fire_state, ferry::CARRY, "on its way");
    p.order(ferry, Order::Stop, false);
    p.run(4);
    assert_eq!((p.aboard(ferry, &kbots), p.sim.unit(ferry).unwrap().fire_state), (3, ferry::CARRY));
    // Stopped at it: whoever is still aboard stays.
    let mut p = Play::new();
    let (ferry, kbots) = setting_down(&mut p);
    assert!(p.until(20, |sim| sim.unit(kbots[0]).unwrap().carried_by.is_none()));
    p.order(ferry, Order::Stop, false);
    let left = p.aboard(ferry, &kbots);
    p.run(4);
    assert!(left > 0 && p.aboard(ferry, &kbots) == left);
    // Its button pressed on the way: the order is over, and it does what the button says where it is.
    let mut p = Play::new();
    let (ferry, kbots) = setting_down(&mut p);
    p.run(1);
    p.fire(&[ferry], ferry::UNLOAD);
    assert_eq!((p.orders(ferry), p.sim.unit(ferry).unwrap().fire_state), (0, ferry::UNLOAD));
    p.run(5);
    assert_eq!(p.aboard(ferry, &kbots), 0);
    assert!(p.at(kbots[0]).1 < 1000, "short of the place it was sent to: {:?}", p.at(kbots[0]));
}

/// A ferry that the game's own orders can load as well has two ways: by its script while it is switched
/// on, by those orders while it is off. Neither lets the other's take anyone.
#[test]
fn a_ferry_switched_off_loads_as_other_transports_do() {
    for on in [true, false] {
        let mut p = Play::new();
        let hull = p.put("HULL", 0, 500, 500);
        let kbots = p.row("KBOT", 3, 900, 900);
        p.step(&[Command::SetActive { player: 0, units: vec![hull], on }]);
        assert_eq!(ferry::by_script(p.sim.unit(hull).unwrap(), &p.sim.types.by_name("HULL").unwrap().clone()), on);
        for (k, &u) in kbots.iter().enumerate() {
            p.order(hull, Order::Load(u), k > 0);
        }
        assert!(p.until(40, |sim| sim.unit(hull).unwrap().orders.is_empty()), "on: {on}");
        assert_eq!(p.aboard(hull, &kbots), 3, "on: {on}");
        assert_eq!(p.statics(hull)[1], if on { 3 } else { 0 }, "by its script: {on}");
        p.order(hull, Order::Unload(FxVec3::from_ints(1500, LAND, 600)), false);
        assert!(p.until(40, |sim| sim.unit(hull).unwrap().orders.is_empty()), "on: {on}");
        assert_eq!(p.aboard(hull, &kbots), 0, "on: {on}");
        assert!(kbots.iter().all(|&k| near(p.at(k), (1500, 600), 260)), "on: {on}: {:?}", kbots.iter().map(|&k| p.at(k)).collect::<Vec<_>>());
        if on {
            assert!(kbots.iter().all(|&k| !near(p.at(k), p.at(hull), 120)), "each where its arm was: {:?} round {:?}", kbots.iter().map(|&k| p.at(k)).collect::<Vec<_>>(), p.at(hull));
        }
        // Off, the button does nothing.
        p.fire(&[hull], ferry::LOAD);
        p.order(hull, Order::Move(FxVec3::from_ints(p.at(kbots[0]).0 + 48, LAND, p.at(kbots[0]).1)), false);
        p.run(6);
        assert_eq!(p.aboard(hull, &kbots) > 0, on, "on: {on}");
    }
}

/// Whatever its fire orders, a ferry fires at nobody of its own accord, nor sets off after anyone; it
/// lands with its passengers inside it, flat on the ground, and its script is told as it starts down.
#[test]
fn a_ferry_keeps_out_of_the_fighting_and_lands_flat() {
    for state in [ferry::LOAD, ferry::UNLOAD, ferry::CARRY] {
        let mut p = Play::new();
        let ferry = p.put("FERRY", 0, 500, 500);
        let foe = p.put("KBOT", 1, 700, 500);
        p.fire(&[ferry], state);
        p.run(8);
        let u = p.sim.unit(ferry).unwrap();
        assert!(near(p.at(ferry), (500, 500), 4) && u.weapons.iter().all(|w| w.target.is_none()), "at {state}: {:?}", p.at(ferry));
        assert_eq!(p.sim.seen_by(p.sim.unit(foe).unwrap(), 0), Seen::Visible, "though it sees it");
        assert_eq!(p.shots, 0);
    }
    let mut p = Play::new();
    let ferry = p.put("FERRY", 0, 500, 500);
    let kbots = p.row("KBOT", 3, 470, 540);
    p.run(3);
    p.fire(&[ferry], ferry::CARRY);
    p.order(ferry, Order::Move(FxVec3::from_ints(1200, LAND, 500)), false);
    assert!(p.until(20, |sim| sim.unit(ferry).unwrap().activated && sim.unit(ferry).unwrap().pos.x > Fx::from_int(800)), "on in flight");
    assert!(p.until(30, |sim| !sim.unit(ferry).unwrap().activated));
    let height = p.sim.unit(ferry).unwrap().pos.y.to_int() - LAND;
    assert!(height > 30, "told while it is still {height} px up");
    assert!(p.until(20, |sim| sim.unit(ferry).unwrap().landed));
    assert_eq!((p.sim.unit(ferry).unwrap().pos.y, p.aboard(ferry, &kbots)), (Fx::from_int(LAND), 3), "flat on the ground");
}

/// On a lake whose banks it can climb at the far side alone, it stays on the water for units on the near
/// bank: it lies to within reach of them, and does not go round by the land.
#[test]
fn a_ferry_stays_on_its_lake_for_units_on_the_bank() {
    // (The lake from x = 896 to 1696 and z = 800 to 1600, its bed rising to the land over twelve cells
    // from x = 1504 on.)
    let mut p = Play::on(|x, z| {
        let wet = (50..100).contains(&z);
        if wet && (56..94).contains(&x) { 10 } else if wet && (94..106).contains(&x) { 10 + 4 * (x - 94) as u8 } else { LAND as u8 }
    });
    let hull = p.put("HULL", 0, 1100, 1200);
    let kbots = p.row("KBOT", 2, 830, 1190);
    for (k, &u) in kbots.iter().enumerate() {
        p.order(hull, Order::Load(u), k > 0);
    }
    p.order(hull, Order::Unload(FxVec3::from_ints(830, LAND, 900)), true);
    let mut most = 0;
    for _ in 0..30 * 60 {
        p.step(&[]);
        assert!((910..1200).contains(&p.at(hull).0), "off its water: {:?}", p.at(hull));
        most = most.max(p.aboard(hull, &kbots));
    }
    assert_eq!((most, p.aboard(hull, &kbots), p.orders(hull)), (2, 0, 0), "{:?}", p.failed);
    assert!(kbots.iter().all(|&k| near(p.at(k), (830, 900), 260)), "{:?}", kbots.iter().map(|&k| p.at(k)).collect::<Vec<_>>());
}

/// Those standing against a big slow one hold it off for a while, and a unit that a crowd holds off is
/// taken to be where it was going, a good way short of it: a transport is not, and sets out again.
#[test]
fn a_transport_held_off_by_a_crowd_sets_out_again() {
    let mut p = Play::new();
    let hulk = p.put("HULK", 0, 500, 500);
    let kbots = p.row("KBOT", 3, 470, 580);
    p.fire(&[hulk], ferry::LOAD);
    p.run(8);
    p.fire(&[hulk], ferry::CARRY);
    assert_eq!(p.aboard(hulk, &kbots), 3);
    for (x, z) in [(-38, 105), (10, 105), (-38, 57), (58, 57), (10, 57)] {
        p.put("KBOT", 0, 500 + x, 500 + z);
    }
    p.order(hulk, Order::Unload(FxVec3::from_ints(640, LAND, 160)), false);
    let mut sent = 0;
    for _ in 0..30 * 40 {
        p.step(&[]);
        sent = sent.max(p.sim.unit(hulk).unwrap().transport_job.filter(|&(with, _)| with == hulk).map_or(0, |(_, sent)| sent));
    }
    assert!((2..10).contains(&sent), "held off by nobody, or all the time: sent {sent} times");
    assert_eq!((p.aboard(hulk, &kbots), p.orders(hulk)), (0, 0), "{:?}", p.failed);
    assert!(kbots.iter().all(|&k| near(p.at(k), (640, 160), 260)), "{:?}", kbots.iter().map(|&k| p.at(k)).collect::<Vec<_>>());
}

/// One slow to set its passengers down is left to it as long as it gets on: it is given up where it gets
/// nowhere, not when it has been at it for ten seconds.
#[test]
fn a_slow_ferry_is_left_to_it() {
    let mut p = Play::new();
    let slow = p.put("SLOW", 0, 500, 500);
    let kbots = p.row("KBOT", 3, 470, 540);
    p.run(3);
    assert_eq!(p.aboard(slow, &kbots), 3);
    p.order(slow, Order::Unload(FxVec3::from_ints(900, LAND, 900)), false);
    assert!(p.until(30, |sim| sim.unit(slow).unwrap().orders.is_empty()));
    assert_eq!((p.aboard(slow, &kbots), p.unloaded.len(), p.failed.len()), (0, 3, 0), "{:?}", p.failed);
}

/// On its way to a unit that walks on, a hovercraft changes its course for it as it goes.
#[test]
fn a_hovercraft_steers_for_where_the_unit_is_by_now() {
    let mut p = Play::new();
    let (hull, runner) = (p.put("HULL", 0, 300, 300), p.put("RUNNER", 0, 2300, 300));
    let step = (p.sim.types.by_name("RUNNER").unwrap().max_speed * 15).to_int();
    p.order(runner, Order::Move(FxVec3::from_ints(2300, LAND, 2300)), false);
    p.order(hull, Order::Load(runner), false);
    for _ in 0..5 {
        p.run(1);
        let to = p.sim.unit(hull).unwrap().move_request.map(|m| (m.x.to_int(), m.z.to_int()));
        assert!(to.is_some_and(|to| near(to, p.at(runner), 32 + step + 8)), "to {to:?}, and it is at {:?}", p.at(runner));
    }
    assert!(p.at(runner).1 > 300 + 32 + step + 8, "it stood still");
}

/// A unit that runs off as the ferry has come for it is gone after.
#[test]
fn a_ferry_goes_after_a_unit_that_runs_off() {
    let mut p = Play::new();
    let (ferry, runner) = (p.put("FERRY", 0, 500, 500), p.put("RUNNER", 0, 900, 500));
    p.fire(&[ferry], ferry::CARRY);
    p.order(ferry, Order::Load(runner), false);
    assert!(p.until(20, |sim| sim.unit(ferry).unwrap().fire_state == ferry::LOAD), "over it");
    p.order(runner, Order::Move(FxVec3::from_ints(1800, LAND, 500)), false);
    assert!(p.until(2, |sim| sim.unit(runner).unwrap().pos.x > Fx::from_int(1200)) && p.aboard(ferry, &[runner]) == 0, "off before the script looked: {:?}", p.at(runner));
    assert!(p.until(20, |sim| sim.unit(ferry).unwrap().orders.is_empty()));
    assert_eq!((p.aboard(ferry, &[runner]), p.failed.len()), (1, 0), "{:?}", p.failed);
}

/// Taken by another player, a ferry keeps what its button said, whatever its captor's fire orders; one at
/// work for an order leaves off, and carries whom it has.
#[test]
fn a_captured_ferry_keeps_its_button() {
    for at_work in [false, true] {
        let mut p = Play::new();
        let hull = p.put("HULL", 0, 500, 500);
        let captor = p.put("CAPTOR", 1, 560, 500);
        p.fire(&[hull], ferry::UNLOAD);
        if at_work {
            let giant = p.put("GIANT", 0, 430, 500);
            p.order(hull, Order::Load(giant), false);
            p.run(1);
            assert_eq!(p.sim.unit(hull).unwrap().fire_state, ferry::LOAD);
        }
        p.step(&[Command::Order { player: 1, units: vec![captor], order: Order::Capture(hull), queue: false }]);
        assert!(p.until(9, |sim| sim.unit(hull).unwrap().owner == 1), "at work: {at_work}");
        let u = p.sim.unit(hull).unwrap();
        assert_eq!((u.fire_state, u.orders.len()), (if at_work { ferry::CARRY } else { ferry::UNLOAD }, 0), "at work: {at_work}");
    }
}

/// Its script is told that it lands before it is near the ground, and not before it has taken in that it
/// flies: one left where it was made still loads, and so does one come down from a flight, however long
/// that was (its script's look, every three seconds, falls on another moment of the way down each time).
#[test]
fn a_ferry_come_down_still_loads() {
    let mut p = Play::new();
    let left = p.put("FERRY", 0, 2300, 300);
    let ferries: Vec<UnitId> = (0..22).map(|k| p.put("FERRY", 0, 200, 150 + 100 * k)).collect();
    let mut all = ferries.clone();
    all.push(left);
    p.fire(&all, ferry::CARRY);
    for (k, &f) in ferries.iter().enumerate() {
        p.order(f, Order::Move(FxVec3::from_ints(500 + 25 * k as i64, LAND, 150 + 100 * k as i64)), false);
    }
    assert!(p.until(30, |sim| all.iter().all(|&f| sim.unit(f).unwrap().landed)));
    p.run(5);
    for &f in &all {
        let u = p.sim.unit(f).unwrap();
        assert_eq!((u.landed, u.activated, p.statics(f)[3], p.statics(f)[4]), (true, false, 0, 0), "it knows where it stands: {:?}", p.at(f));
    }
    let kbots = p.row("KBOT", 2, 2270, 340);
    p.fire(&[left], ferry::LOAD);
    p.run(3);
    assert_eq!(p.aboard(left, &kbots), 2);
}

/// Its passengers make and use nothing aboard, unlike a building's module, and they are let go as it dies
/// if its script does so.
#[test]
fn a_ferrys_passengers_are_no_modules() {
    let mut p = Play::new();
    let ferry = p.put("FERRY", 0, 500, 500);
    let kbots = p.row("KBOT", 3, 470, 540);
    p.run(3);
    assert_eq!(p.aboard(ferry, &kbots), 3);
    assert_eq!(p.sim.unit_flows(p.sim.unit(ferry).unwrap()).energy_make, Fx::ZERO, "a passenger's energy is not its own");
    let holder = p.put("HOLDER", 0, 1200, 1200);
    let (module, theirs) = (p.put("MODULE", 0, 1200, 1250), p.put("MODULE", 1, 1250, 1200));
    p.run(2);
    assert_eq!((p.aboard(holder, &[module]), p.aboard(holder, &[theirs])), (1, 0), "nobody else's, whatever its script asks");
    assert_eq!(p.sim.unit_flows(p.sim.unit(holder).unwrap()).energy_make.to_int(), 50, "a module's is its building's");
    // Shot down, whatever its button says, its script lets go of them, and they live.
    p.fire(&[ferry], ferry::CARRY);
    p.put("KILLER", 1, 700, 500);
    assert!(p.until(15, |sim| sim.unit(ferry).is_none_or(|u| u.dead)));
    p.ticks(5);
    assert_eq!(kbots.iter().filter(|&&k| p.sim.unit(k).is_some_and(|u| !u.dead && u.carried_by.is_none())).count(), 3);
}

/// A module let go and taken on again in one breath only changes its piece: it is never set down.
#[test]
fn a_module_put_onto_its_pad_anew_stays_on_its_building() {
    let mut p = Play::new();
    let holder = p.put("HOLDER", 0, 500, 500);
    let module = p.put("MODULE", 0, 500, 550);
    assert!(p.until(3, |sim| sim.unit(module).unwrap().carried_by == Some(holder)));
    for _ in 0..30 * 6 {
        p.step(&[]);
        assert_eq!(p.sim.unit(module).unwrap().carried_by, Some(holder));
    }
    assert!(p.unloaded.is_empty() && p.loaded.len() == 1);
}

/// An attack order on another gate is a command to a gate's script: it is aimed once at what it is told,
/// ours as it is, and the order is over once the script has answered.
#[test]
fn an_attack_order_commands_a_gates_script() {
    for ground in [false, true] {
        let mut p = Play::new();
        let (gate, far) = (p.put("GATE", 0, 500, 500), p.put("GATE", 0, 2000, 2000));
        let kbots = p.row("KBOT", 3, 1950, 2080);
        p.run(2);
        assert_eq!(p.statics(gate)[1], 0, "not before it is told to");
        p.order(gate, Order::Attack(if ground { Target::Ground(FxVec3::from_ints(2000, LAND, 2000)) } else { Target::Unit(far) }), false);
        p.run(5);
        assert_eq!((p.orders(gate), p.statics(gate)[1]), (0, 1), "asked once");
        assert!(kbots.iter().all(|&k| near(p.at(k), (500, 500), 150)), "{:?}", kbots.iter().map(|&k| p.at(k)).collect::<Vec<_>>());
        assert_eq!(p.shots, 0, "and nothing is fired");
    }
}

/// A multi-lifter's shot takes on its player's units under it, not an enemy's; its other gun leaves the
/// order alone. Told to unload, its script sets them all down itself, so that it can load again.
#[test]
fn a_shot_that_loads_and_a_script_that_unloads() {
    let mut p = Play::new();
    let lifter = p.put("LIFTER", 0, 500, 500);
    let kbots = p.row("KBOT", 5, 1000, 1000);
    let theirs = p.put("KBOT", 1, 1060, 1060);
    p.fire(&[lifter], 0);
    for round in 1..=2 {
        let (x, z) = p.at(kbots[2]);
        p.order(lifter, Order::Attack(Target::Ground(FxVec3::from_ints(x, LAND, z))), false);
        assert!(p.until(25, |sim| sim.unit(lifter).unwrap().orders.is_empty()), "round {round}");
        p.run(1);
        assert_eq!((p.aboard(lifter, &kbots), p.aboard(lifter, &[theirs]), p.statics(lifter)[1]), (5, 0, 5), "round {round}");
        assert_eq!(p.shots, round, "one shot, the hooks': round {round}");
        p.order(lifter, Order::Unload(FxVec3::from_ints(800 + 500 * round as i64, LAND, 1800)), false);
        assert!(p.until(30, |sim| sim.unit(lifter).unwrap().orders.is_empty()), "round {round}");
        assert_eq!((p.aboard(lifter, &kbots), p.statics(lifter)[1]), (0, 0), "round {round}");
        p.run(2);
    }
    // One taken by the ordinary order hangs from the hook, and is set down by the engine, as ever.
    p.order(lifter, Order::Load(kbots[0]), false);
    assert!(p.until(25, |sim| sim.unit(kbots[0]).unwrap().carried_by == Some(lifter)));
    p.order(lifter, Order::Unload(FxVec3::from_ints(600, LAND, 600)), false);
    assert!(p.until(30, |sim| sim.unit(lifter).unwrap().orders.is_empty()));
    assert!(p.aboard(lifter, &kbots) == 0 && near(p.at(kbots[0]), (600, 600), 24), "{:?}", p.at(kbots[0]));
    assert!(p.failed.is_empty(), "{:?}", p.failed);
}

/// Within its gun's reach of its target, but not its hooks', it goes nearer: the command is its first
/// weapon's alone.
#[test]
fn a_command_goes_as_near_as_its_own_weapon_needs() {
    let mut p = Play::new();
    let (crane, kbots) = (p.put("CRANE", 0, 500, 500), p.row("KBOT", 3, 700, 500));
    p.order(crane, Order::Attack(Target::Unit(kbots[0])), false);
    assert!(p.until(20, |sim| sim.unit(crane).unwrap().orders.is_empty()), "at {:?}", p.at(crane));
    p.run(1);
    assert_eq!((p.aboard(crane, &kbots), p.shots), (3, 1));
}

/// A unit's harmless gun that fires at will is a gun: no attack order is taken for a command to its script.
#[test]
fn a_harmless_gun_is_no_command() {
    let mut p = Play::new();
    let dummy = p.put("DUMMY", 0, 500, 500);
    let foe = p.put("KBOT", 1, 700, 500);
    p.order(dummy, Order::Attack(Target::Unit(foe)), false);
    p.run(4);
    assert!(p.orders(dummy) == 1 && p.shots > 1, "it fires on until it is told otherwise: {} shots", p.shots);
}

/// The boom's loading called off by Stop takes nobody aboard, though its script goes on, and whatever that
/// has started; an order of its own takes an enemy's unit too, on its hook.
#[test]
fn a_boom_takes_whom_it_is_told_to_while_it_is_told_to() {
    for kind in ["BOOM", "WINCH"] {
        let mut p = Play::new();
        let boom = p.put(kind, 0, 500, 500);
        let (kbot, theirs) = (p.put("KBOT", 0, 560, 500), p.put("KBOT", 1, 440, 500));
        p.order(boom, Order::Load(kbot), false);
        p.ticks(15);
        assert!(p.sim.unit(boom).unwrap().cob.as_ref().unwrap().is_running(ta_sim::cob::ThreadTag::Transport), "at it");
        p.order(boom, Order::Stop, false);
        p.run(4);
        assert_eq!((p.aboard(boom, &[kbot]), p.loaded.len()), (0, 0), "{kind}");
        p.order(boom, Order::Load(theirs), false);
        assert!(p.until(20, |sim| sim.unit(theirs).unwrap().carried_by == Some(boom)), "{kind}");
        assert_eq!(p.sim.unit(theirs).unwrap().carry_piece, Some(1), "on its arm, not in its hold: {kind}");
    }
}

/// A boom sent for a unit some way off, and to a place farther on, goes there first: then its own script
/// takes the unit on, onto its arm, and sets it down.
#[test]
fn a_boom_works_its_arm_once_it_is_there() {
    let mut p = Play::new();
    let (boom, kbot) = (p.put("BOOM", 0, 300, 500), p.put("KBOT", 0, 800, 500));
    let at_it = |sim: &Sim| sim.unit(boom).unwrap().cob.as_ref().unwrap().is_running(ta_sim::cob::ThreadTag::Transport);
    p.order(boom, Order::Load(kbot), false);
    assert!(p.until(30, at_it) && p.aboard(boom, &[kbot]) == 0, "{:?}", p.failed);
    assert!(p.until(5, |sim| sim.unit(kbot).unwrap().carried_by == Some(boom)));
    assert_eq!(p.sim.unit(kbot).unwrap().carry_piece, Some(1), "on its arm, not in its hold");
    p.order(boom, Order::Unload(FxVec3::from_ints(1300, LAND, 500)), false);
    assert!(p.until(30, at_it) && p.aboard(boom, &[kbot]) == 1, "{:?}", p.failed);
    assert!(p.until(5, |sim| sim.unit(kbot).unwrap().carried_by.is_none()));
    assert!(p.failed.is_empty() && near(p.at(kbot), (1300, 500), 160), "{:?} {:?}", p.failed, p.at(kbot));
}

/// What an order set going is done only while that order stands: the boom's unloading called off by Stop
/// keeps its passenger, whether its script lets go itself or one that it started.
#[test]
fn an_unloading_called_off_keeps_the_passenger_aboard() {
    for kind in ["BOOM", "WINCH"] {
        let mut p = Play::new();
        let boom = p.put(kind, 0, 500, 500);
        let kbot = p.put("KBOT", 0, 560, 500);
        let at_it = |p: &Play| p.sim.unit(boom).unwrap().cob.as_ref().unwrap().is_running(ta_sim::cob::ThreadTag::Transport);
        p.order(boom, Order::Load(kbot), false);
        assert!(p.until(20, |sim| sim.unit(kbot).unwrap().carried_by == Some(boom)));
        p.run(4);
        p.order(boom, Order::Unload(FxVec3::from_ints(560, LAND, 500)), false);
        // (Its script is a second long in letting go.)
        p.ticks(15);
        assert!(p.aboard(boom, &[kbot]) == 1 && at_it(&p), "still at it: {kind}");
        p.order(boom, Order::Stop, false);
        p.run(4);
        assert_eq!((p.aboard(boom, &[kbot]), p.unloaded.len(), at_it(&p)), (1, 0, false), "{kind}");
        p.order(boom, Order::Unload(FxVec3::from_ints(560, LAND, 500)), false);
        p.ticks(15);
        assert!(p.aboard(boom, &[kbot]) == 1 && at_it(&p), "at it once more: {kind}");
        // (Let go by the script, a second after it began, not by the game once that has ended.)
        p.ticks(30);
        assert_eq!((p.aboard(boom, &[kbot]), p.unloaded.len()), (0, 1), "{kind}");
    }
}
