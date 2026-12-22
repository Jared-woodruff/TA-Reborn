//! TA42 AI, the computer player that comes with TA Reborn as a mod (`assets/mods/ta42`, its source
//! `sdk/ta42`): the module the game ships is the one its sources make, the mod check takes it, and
//! it starts and plays a battle in each of its styles, the same twice, keeping to the map's AI
//! profile when asked. Its profile reader's own tests run here too (the kit's workspace builds for
//! WebAssembly alone). The tests that build the kit's modules skip where the toolchain has no
//! WebAssembly target, unless `TA_AI_MODULES_REQUIRED=1`.

mod common;

#[path = "../../../sdk/ta42/brain/src/profile.rs"]
#[allow(dead_code)]
mod profile;

use std::path::Path;

use ta_ai_api::{Fx, FxVec3};
use ta_ai_host::{AiFiles, Engine, ModuleAi};
use ta_sim::{Command, Order, Sim};

/// The module the game ships.
const SHIPPED: &[u8] = include_bytes!("../../../assets/mods/ta42/ai/ta42.wasm");

/// What the module shipped was built from: the SHA-256 of TA42 AI's sources, as
/// [`sources_digest`] reads them. After changing them, build the module again (`ta-tools ai build
/// sdk/ta42 --mod assets/mods/ta42`) and set this to the digest the test prints.
const SOURCES: &str = "616cada9a26a6c77925e4493262b7278b96b095b8193d999a30ea01119e7cbed";

/// TA42 AI's sources (`sdk/ta42`: its crates' `Cargo.toml` and Rust files), each by its path in
/// the folder (`/` between folders) in order, its line ends LF: the SHA-256 of them all.
fn sources_digest() -> String {
    use sha2::{Digest, Sha256};
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, std::path::PathBuf)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.unwrap().path()).collect();
        entries.sort();
        for path in entries {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "target" {
                    walk(root, &path, out);
                }
            } else if name == "Cargo.toml" || name.ends_with(".rs") {
                let rel = path.strip_prefix(root).unwrap().components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
                out.push((rel, path));
            }
        }
    }
    let root = common::workspace().join("sdk/ta42");
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    assert!(files.iter().any(|(rel, _)| rel == "brain/src/lib.rs"), "TA42 AI's sources: {files:?}");
    let mut hash = Sha256::new();
    for (rel, path) in files {
        let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        hash.update(rel.as_bytes());
        hash.update([0]);
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(text.as_bytes());
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// What `module` did as player 0 of `sim` for `seconds` of battle, its options `options` and the
/// battle's files `files`: its orders tick by tick, the battle's checksum every second, the keys of
/// what it said, the most units of each type it had at once (finished or not) and the battle as it
/// ended.
struct Played {
    orders: Vec<(u64, Vec<Command>)>,
    sums: Vec<u64>,
    said: Vec<String>,
    most: Vec<usize>,
    sim: Sim,
}

fn play(module: &[u8], mut sim: Sim, options: &[(String, String)], files: &std::sync::Arc<AiFiles>, seconds: u64) -> Played {
    let mut ai = ModuleAi::new(Engine::shared(), module, 0, options, files, &sim).unwrap_or_else(|e| panic!("it starts with {options:?}: {e:?}"));
    let mut said: Vec<String> = ai.take_lines().into_iter().map(|l| l.key).collect();
    let (mut orders, mut sums) = (Vec::new(), Vec::new());
    let mut most = vec![0; sim.types.types.len()];
    while sim.tick < 30 * seconds {
        let commands = ai.think(&sim).unwrap_or_else(|e| panic!("it plays with {options:?}: {e:?}"));
        said.extend(ai.take_lines().into_iter().map(|l| l.key));
        if !commands.is_empty() {
            orders.push((sim.tick, commands.clone()));
        }
        sim.step(&commands);
        if sim.tick.is_multiple_of(30) {
            sums.push(sim.checksum());
        }
        let mut now = vec![0; most.len()];
        for u in sim.units().filter(|u| u.owner == 0 && !u.dead) {
            now[u.type_id] += 1;
        }
        for (most, now) in most.iter_mut().zip(now) {
            *most = (*most).max(now);
        }
    }
    Played { orders, sums, said, most, sim }
}

/// The module shipped is TA42 AI's sources as they are, built (their digest is the one it was built
/// from), and plays as they do built now: the same orders, the same battle.
#[test]
fn the_module_shipped_is_its_sources_as_they_are() {
    let digest = sources_digest();
    assert_eq!(
        digest, SOURCES,
        "TA42 AI's sources have changed since its module was built: build it again (`ta-tools ai build sdk/ta42 --mod assets/mods/ta42`), raise its mod's version (assets/mods/ta42/mod.toml) and set SOURCES in crates/ta_ai_host/tests/ta42.rs to {digest}"
    );
    ta_data::validation::computers::inspect(SHIPPED).expect("the mod check takes it");
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let hard = options(&[("difficulty", "hard")]);
        let shipped = play(SHIPPED, common::synthetic(2, 11), &hard, &AiFiles::none(), 180);
        let built = play(&modules.get("ta42"), common::synthetic(2, 11), &hard, &AiFiles::none(), 180);
        assert_eq!(shipped.orders.len(), built.orders.len(), "as many orders shipped as built now");
        for (shipped, built) in shipped.orders.iter().zip(&built.orders) {
            assert_eq!(shipped, built, "the same orders shipped as built now");
        }
        assert_eq!(shipped.sums, built.sums, "the same battle");
    });
}

/// It starts and plays a battle in each of its styles and difficulties, saying it is ready as it
/// starts; the same battle twice is the same, order for order.
#[test]
fn it_plays_in_each_style_the_same_twice() {
    common::with_stack(|| {
        let plays = ["general", "rush", "turtle", "tech", "air", "land", "naval", "random"].map(|style| (style, "hard")).into_iter().chain([("general", "easy"), ("general", "normal")]);
        for (style, difficulty) in plays {
            let options = options(&[("difficulty", difficulty), ("style", style)]);
            let first = play(SHIPPED, common::synthetic(2, 5), &options, &AiFiles::none(), 120);
            assert!(first.orders.len() > 10, "{style}, {difficulty}: {} orders", first.orders.len());
            assert_eq!(first.said.first().map(String::as_str), Some("ready"), "{style}, {difficulty}: {:?}", first.said);
            if difficulty == "hard" {
                let again = play(SHIPPED, common::synthetic(2, 5), &options, &AiFiles::none(), 120);
                assert_eq!(first.orders, again.orders, "{style}: the same orders twice");
                assert_eq!(first.sums, again.sums, "{style}: the same battle twice");
            }
        }
        // (An option it does not know a choice of: it refuses to start, saying why.)
        let sim = common::synthetic(2, 5);
        assert!(ModuleAi::new(Engine::shared(), SHIPPED, 0, &options(&[("style", "sneaky")]), &AiFiles::none(), &sim).is_err());
    });
}

/// On a map whose AI profile its install has, it builds none of what the profile's limits for its
/// difficulty forbid, when asked to keep to them; ignoring them, as when not asked, it does. A limit
/// of one holds too: never two at once, though three factories choose in the same turn.
#[test]
fn it_keeps_to_the_maps_profile_when_asked() {
    common::with_stack(|| {
        let ota = "[GlobalHeader]\n{\n\tmissionname=Made Up;\n\t[Schema 0]\n\t{\n\t\tType=Network 1;\n\t\tAIProfile=Made;\n\t}\n}\n";
        let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(ota.as_bytes()));
        let profile = b"plan easy\nLimit TANK 5\nplan hard\nLimit TANK 0 // none\nLimit RAIDER -1\n".to_vec();
        let files = AiFiles::of(vec![("ai/made.txt".into(), profile)]);
        let tanks = |played: &Played| {
            let tank = played.sim.types.id("TANK").unwrap();
            played.sim.units().filter(|u| u.owner == 0 && u.type_id == tank).count()
        };
        let kept = play(SHIPPED, common::synthetic_on(2, 5, &info), &options(&[("difficulty", "hard"), ("style", "land"), ("profile", "keep")]), &files, 360);
        let ignored = play(SHIPPED, common::synthetic_on(2, 5, &info), &options(&[("difficulty", "hard"), ("style", "land")]), &files, 360);
        assert_eq!(tanks(&kept), 0, "kept to: no tank");
        assert!(tanks(&ignored) > 0, "ignored: tanks");
        // (Each also keeps a second unit waiting behind the one under way: counted as well.)
        let mut sim = common::synthetic_on(2, 5, &info);
        let (factory, start) = (sim.types.id("FACTORY").unwrap(), sim.players[0].start);
        assert_eq!(sim.place_units(factory, 0, start, 3).len(), 3);
        let one = AiFiles::of(vec![("ai/made.txt".into(), b"plan hard\nLimit BUILDER 1\nLimit TANK 1\n".to_vec())]);
        let limited = play(SHIPPED, sim, &options(&[("difficulty", "hard"), ("style", "land"), ("profile", "keep")]), &one, 240);
        for name in ["BUILDER", "TANK"] {
            let t = limited.sim.types.id(name).unwrap();
            assert_eq!(limited.most[t], 1, "kept to one {name} at a time");
        }
    });
}

/// The made-up battle under a sea at 40, over ground lowered to `floor`'s height for each cell
/// (in cells) where that is lower than the made-up map's own, its features cleared there: a lake,
/// a river. Player 0 has sixteen tanks at its base, player 1 an extractor at each of `extractors`
/// (in cells); the fog of war is off. (A ground unit without a model stands 8 high, so a building
/// or a tank is under the water where the floor is below 32. The made-up tanks ford water up to
/// 12 deep, and their cannon neither fire into the water nor from under it.)
fn water_battle(floor: impl Fn(i64, i64) -> i64, extractors: &[(i64, i64)]) -> Sim {
    let c = common::CELLS as i64;
    let mut sim = common::synthetic_with(2, 3, &ta_data::MapInfo::default(), |map| {
        map.sea_level = 40;
        for z in 0..c {
            for x in 0..c {
                let (i, h) = ((z * c + x) as usize, floor(x, z).min(255) as u8);
                if h < map.heights[i] {
                    map.heights[i] = h;
                    map.features[i] = ta_formats::tnt::FEATURE_NONE;
                }
            }
        }
    });
    sim.los_enabled = false;
    let (tank, extractor) = (sim.types.id("TANK").unwrap(), sim.types.id("EXTRACTOR").unwrap());
    for k in 0..16 {
        sim.spawn_unit(tank, 0, FxVec3::from_ints((14 + 2 * (k % 4)) * 16, 0, (26 + 2 * (k / 4)) * 16), 0, true).unwrap();
    }
    for &(x, z) in extractors {
        sim.spawn_unit(extractor, 1, FxVec3::from_ints(x * 16, 0, z * 16), 0, true).unwrap();
    }
    sim
}

/// The middle of the lake of [`its_zone_groups_go_only_where_their_guns_reach`], in cells:
/// towards player 1's side of the map, off the way between the two bases.
const LAKE: (i64, i64) = (100, 60);

/// Its zone groups go only where their guns reach (after pull request 248's `d8ecc9b8`, its
/// author's own fix): an enemy extractor on a lake's floor, under the water, draws no group of
/// tanks (one went to the zone's middle and stayed there, unable to fire into the water, held out
/// of the waves for the rest of the battle); with a second extractor on the bank, a group goes,
/// destroys that one and leaves, though the zone still holds the first.
#[test]
fn its_zone_groups_go_only_where_their_guns_reach() {
    common::with_stack(|| {
        let hard = options(&[("difficulty", "hard")]);
        let (floor, bank) = (LAKE, (LAKE.0, LAKE.1 + 9));
        let px = |(x, z): (i64, i64)| FxVec3::from_ints(x * 16, 0, z * 16);
        // (Its zone's middle is 128 px from the lake's; the way between the bases passes 450 px
        // from it.)
        let near = |p: FxVec3| p.within_xz(px(LAKE), Fx::from_int(300));
        // The most units it sent at the lake at once, its tanks there as the battle ended, and
        // player 1's extractors left standing.
        let at_lake = |played: &Played| {
            let sent = played.orders.iter().flat_map(|(_, c)| c).filter_map(|c| match c {
                Command::Order { units, order: Order::Fight(p), .. } if near(*p) => Some(units.len()),
                _ => None,
            });
            let types = &played.sim.types;
            let (tank, extractor) = (types.id("TANK").unwrap(), types.id("EXTRACTOR").unwrap());
            let there = played.sim.units().filter(|u| u.owner == 0 && u.type_id == tank && !u.dead && near(u.pos)).count();
            let left: Vec<bool> = [floor, bank].map(|at| played.sim.units().any(|u| u.owner == 1 && u.type_id == extractor && !u.dead && u.pos.within_xz(px(at), Fx::from_int(32)))).into();
            (sent.max().unwrap_or(0), there, left)
        };
        // (The one on the floor is under the water, the one on the bank is not.)
        let lake = |x: i64, z: i64| 20 + 3 * ((x - LAKE.0).pow(2) + (z - LAKE.1).pow(2)).isqrt();
        let sim = water_battle(lake, &[floor, bank]);
        let submerged: Vec<bool> = sim.units().filter(|u| u.owner == 1 && u.type_id == sim.types.id("EXTRACTOR").unwrap()).map(|u| sim.submerged(u)).collect();
        assert_eq!(submerged, [true, false], "the floor's under the water, the bank's not");

        let (sent, there, left) = at_lake(&play(SHIPPED, water_battle(lake, &[floor]), &hard, &AiFiles::none(), 150));
        assert_eq!((sent, there), (0, 0), "none sent at an extractor under the water: {sent} sent, {there} there at the end");
        assert_eq!(left, [true, false]);

        let (sent, there, left) = at_lake(&play(SHIPPED, sim, &hard, &AiFiles::none(), 150));
        assert!(sent >= 3, "a group sent at the extractor on the bank: {sent} units at most");
        assert_eq!(left, [true, false], "the extractor on the bank destroyed, the one under the water left");
        assert_eq!(there, 0, "the group gone from the lake once it could hit nothing there");
    });
}

/// A raider under a pond by its base is left alone, its tanks unable to hit it there (they went
/// and stood over it, sent again every 25 seconds); one on the bank they go after.
#[test]
fn its_base_is_defended_by_units_that_can_hit_the_raiders() {
    common::with_stack(|| {
        let hard = options(&[("difficulty", "hard")]);
        // A pond 10 deep and 8 cells square, 400 px from its base (the made-up tanks ford it, and
        // one on its floor is under the water), an enemy tank in it or on its bank.
        let pond = |x: i64, z: i64| if (40..48).contains(&x) && (6..14).contains(&z) { 30 } else { 255 };
        let raid = |at: (i64, i64)| {
            let spot = FxVec3::from_ints(at.0 * 16, 0, at.1 * 16);
            let mut sim = water_battle(pond, &[]);
            let raider = sim.spawn_unit(sim.types.id("TANK").unwrap(), 1, spot, 0, true).unwrap();
            let under = sim.submerged(sim.unit(raider).unwrap());
            let played = play(SHIPPED, sim, &hard, &AiFiles::none(), 90);
            // Fights ordered at it, and whether it is left.
            let sent = played.orders.iter().flat_map(|(_, c)| c).filter(|c| matches!(c, Command::Order { order: Order::Fight(p), .. } if p.within_xz(spot, Fx::from_int(200)))).count();
            (under, sent, played.sim.unit(raider).is_some_and(|u| !u.dead))
        };
        let (under, sent, left) = raid((44, 10));
        assert!(under, "the raider in the pond is under the water");
        assert_eq!((sent, left), (0, true), "no fight ordered at a raider under the water");
        let (under, sent, left) = raid((44, 16));
        assert!(!under, "the raider on the bank is not");
        assert!(sent > 0 && !left, "a fight ordered at the raider on the bank ({sent}), and it destroyed");
    });
}

/// A zone group fords a river on its way to its zone, its cannon unable to fire while it is under
/// the water, and goes on: none of it is sent back on the way. (Its members are asked whether they
/// can fight at the zone, not whether they can fire from where they stand.)
#[test]
fn its_zone_groups_ford_rivers_on_their_way() {
    common::with_stack(|| {
        // A river from north to south, 4 cells across and 10 deep, its banks rising 3 a cell,
        // between player 0's base and an extractor of player 1's: the made-up tanks ford it, under
        // the water as they cross.
        let river = |x: i64, _: i64| 30 + 3 * if x < 58 { 58 - x } else { (x - 61).max(0) };
        let at = FxVec3::from_ints(100 * 16, 0, 60 * 16);
        let mut sim = water_battle(river, &[(100, 60)]);
        let (tank, extractor) = (sim.types.id("TANK").unwrap(), sim.types.id("EXTRACTOR").unwrap());
        let theirs = sim.units().find(|u| u.owner == 1 && u.type_id == extractor).unwrap().id;
        let mut ai = ModuleAi::new(Engine::shared(), SHIPPED, 0, &options(&[("difficulty", "hard")]), &AiFiles::none(), &sim).unwrap();
        // Fights it ordered elsewhere than the extractor's zone (its middle is 128 px from the
        // extractor) while the extractor stood, and the most tanks under the water at once.
        let (mut away, mut under) = (Vec::new(), 0);
        while sim.unit(theirs).is_some_and(|u| !u.dead) && sim.tick < 30 * 120 {
            let commands = ai.think(&sim).unwrap();
            for c in &commands {
                if let Command::Order { units, order: Order::Fight(p), .. } = c
                    && !p.within_xz(at, Fx::from_int(300))
                {
                    away.push((sim.tick / 30, units.len(), p.x.to_int(), p.z.to_int()));
                }
            }
            sim.step(&commands);
            under = under.max(sim.units().filter(|u| u.owner == 0 && u.type_id == tank && !u.dead && sim.submerged(u)).count());
        }
        assert!(sim.unit(theirs).is_none_or(|u| u.dead), "the extractor destroyed within two minutes");
        assert!(under > 0, "tanks under the water as they forded");
        assert!(away.is_empty(), "no fight ordered away from the extractor's zone while it stood: {away:?} (second, units, x, z)");
    });
}

/// One advanced power plant at a time, on every difficulty: three advanced constructors with no
/// power in store never have two reactors ordered or going up at once, and one gets finished. (Each
/// ordered its own through the ordinary power-plant task, though the fusion task kept to one: pull
/// request 299.)
#[test]
fn it_puts_up_one_advanced_power_plant_at_a_time() {
    common::with_stack(|| {
        for difficulty in ["easy", "normal", "hard"] {
            let mut sim = common::synthetic_advanced(2, 5);
            let (engineer, reactor) = (sim.types.id("ENGINEER").unwrap(), sim.types.id("REACTOR").unwrap());
            for k in 0..3 {
                sim.spawn_unit(engineer, 0, FxVec3::from_ints((24 + 4 * k) * 16, 0, 26 * 16), 0, true).unwrap();
            }
            sim.players[0].economy.energy = Fx::ZERO;
            let mut ai = ModuleAi::new(Engine::shared(), SHIPPED, 0, &options(&[("difficulty", difficulty)]), &AiFiles::none(), &sim).unwrap();
            // The reactors under way (ordered, or going up, each by its place), the most of them at
            // once and when.
            let mut most = (0, 0);
            while sim.tick < 30 * 180 {
                let commands = ai.think(&sim).unwrap();
                sim.step(&commands);
                let mut sites: Vec<FxVec3> = Vec::new();
                for u in sim.units().filter(|u| u.owner == 0 && !u.dead) {
                    let frame = (u.type_id == reactor && !u.is_complete()).then_some(u.pos);
                    let ordered = u.orders.iter().filter_map(|o| match o {
                        Order::Build { type_id, pos } if *type_id == reactor => Some(*pos),
                        _ => None,
                    });
                    for at in frame.into_iter().chain(ordered) {
                        if !sites.iter().any(|s| s.within_xz(at, Fx::from_int(32))) {
                            sites.push(at);
                        }
                    }
                }
                if sites.len() > most.0 {
                    most = (sites.len(), sim.tick / 30);
                }
            }
            let finished = sim.units().filter(|u| u.owner == 0 && u.type_id == reactor && u.is_complete()).count();
            assert_eq!(most.0, 1, "{difficulty}: {} reactors under way at once, {} s in; {finished} finished", most.0, most.1);
            assert!(finished >= 1, "{difficulty}: a reactor finished in three minutes");
        }
    });
}
