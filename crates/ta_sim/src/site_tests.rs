//! Building over trees, rocks and wrecks (`sim/site.rs`): a builder clears its site, then builds.
//! Synthetic definitions; no installed assets required.

use super::*;
use crate::world::{Occupant, PlacementError, SiteCell};

/// The cells a hut centred at [`SITE`] takes: 31 to 34 each way.
const SITE: (i64, i64) = (528, 528);

/// Open ground with `placed` on it (a feature's name and the first cell of its footprint): trees and
/// rocks, a shrub as TA's files have it (no `blocking` line), a wreck, a wall of dragon's teeth
/// (taken by order alone), a spire that cannot be reclaimed, a tree that leaves a stump in the way
/// and one that only turns into itself again.
fn ground(placed: &[(&str, usize, usize)]) -> Sim {
    let walker = "CanMove=1; MaxVelocity=2; Acceleration=1; BrakeRate=1; TurnRate=32768; FootprintX=2; FootprintZ=2;";
    let builder = format!("Builder=1; WorkerTime=300; BuildDistance=60; CanPatrol=1; {walker}");
    let features = [
        ("TREE", "footprintx=1; footprintz=1; blocking=1; reclaimable=1; energy=250;"),
        ("ROCK", "footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=20;"),
        ("SHRUB", "footprintx=1; footprintz=1; reclaimable=1; energy=20;"),
        ("WRECK", "footprintx=2; footprintz=2; blocking=1; reclaimable=1; metal=40; featurereclamate=SMUDGE;"),
        ("SMUDGE", "footprintx=2; footprintz=2; blocking=0;"),
        ("TEETH", "footprintx=2; footprintz=2; blocking=1; reclaimable=1; autoreclaimable=0; metal=8;"),
        ("SPIRE", "footprintx=1; footprintz=1; blocking=1;"),
        ("ELM", "footprintx=1; footprintz=1; blocking=1; reclaimable=1; energy=100; featurereclamate=STUMP;"),
        ("STUMP", "footprintx=1; footprintz=1; blocking=1; reclaimable=1; energy=10;"),
        ("HYDRA", "footprintx=1; footprintz=1; blocking=1; reclaimable=1; energy=10; featurereclamate=HYDRA;"),
    ];
    let data = data_of(&[
        unit("BUILDER", &format!("{builder} CanReclamate=1;")),
        unit("LAYER", &builder),
        unit("TANK", &format!("{walker} BuildCostMetal=50; Corpse=WRECK;")),
        unit("HUT", "BuildTime=300; BuildCostMetal=100; FootprintX=4; FootprintZ=4;"),
        unit("WALL", "BuildTime=30; BuildCostMetal=8; FootprintX=2; FootprintZ=2; Corpse=TEETH;"),
        unit("MEX", "BuildTime=30; BuildCostMetal=50; FootprintX=3; FootprintZ=3; ExtractsMetal=0.001;"),
        unit("STATION", "Builder=1; WorkerTime=300; BuildDistance=300; CanReclamate=1; DefaultMissionType=AssistPatrol; FootprintX=2; FootprintZ=2;"),
        ("features/all/site.tdf".into(), features.map(|(name, keys)| format!("[{name}] {{ {keys} }}")).join("\n")),
    ]);
    let data = with_menu(with_menu(data, "BUILDER", &["HUT", "WALL"]), "LAYER", &["HUT"]);
    let mut map = flat_map();
    map.feature_names.extend(features.map(|(name, _)| name.to_string()));
    for &(name, x, z) in placed {
        map.features[z * 64 + x] = features.iter().position(|f| f.0 == name).unwrap() as u16;
    }
    sim_on_map(data, 2, &map)
}

fn at((x, z): (i64, i64)) -> FxVec3 {
    FxVec3::from_ints(x, 60, z)
}

fn put(sim: &mut Sim, name: &str, owner: u8, place: (i64, i64)) -> UnitId {
    sim.spawn_unit(sim.types.id(name).unwrap(), owner, at(place), 0, true).unwrap()
}

fn build(sim: &Sim, name: &str, place: (i64, i64)) -> Order {
    Order::Build { type_id: sim.types.id(name).unwrap(), pos: at(place) }
}

fn order(units: &[UnitId], order: Order, queue: bool) -> Command {
    Command::Order { player: 0, units: units.to_vec(), order, queue }
}

/// What still stands, by name and the first cell of its footprint, in order.
fn standing(sim: &Sim) -> Vec<(String, (i32, i32))> {
    let mut left: Vec<_> = sim.features.iter().filter(|f| f.alive).map(|f| (sim.data.features[f.def].name.to_ascii_uppercase(), f.origin)).collect();
    left.sort();
    left
}

fn huts(sim: &Sim) -> Vec<&Unit> {
    let hut = sim.types.id("HUT").unwrap();
    sim.units.iter().flatten().filter(|u| u.type_id == hut && !u.dead).collect()
}

/// Plays on until `until` (a minute and a half at the most), and why each order that failed did.
fn play(sim: &mut Sim, until: impl Fn(&Sim) -> bool) -> Vec<&'static str> {
    let mut failed = Vec::new();
    for _ in 0..2700 {
        if until(sim) {
            return failed;
        }
        sim.step(&[]);
        failed.extend(sim.take_events().into_iter().filter_map(|e| match e {
            SimEvent::OrderFailed { reason, .. } => Some(reason),
            _ => None,
        }));
    }
    panic!("not in a minute and a half: {:?}, failed {failed:?}", sim.units.iter().flatten().map(|u| (u.pos, u.orders.clone())).collect::<Vec<_>>());
}

fn idle(sim: &Sim, id: UnitId) -> bool {
    sim.unit(id).is_some_and(|u| u.orders.is_empty())
}

/// A building planned over trees, a rock (which stands out past the site) and a wreck: its builder
/// comes, reclaims each, the nearest first, for what each is worth, and then builds. What stands
/// beside the site stays.
#[test]
fn a_builder_clears_its_site_and_then_builds() {
    let mut sim = ground(&[("TREE", 31, 31), ("TREE", 33, 32), ("ROCK", 34, 34), ("WRECK", 31, 33), ("TREE", 36, 31)]);
    let hut = sim.types.id("HUT").unwrap();
    let builder = put(&mut sim, "BUILDER", 0, (200, 528));
    // What stands there is in the way as the ground is, and not once it has been cleared.
    assert_eq!(sim.placement_error(hut, at(SITE)), Some(PlacementError::Feature));
    assert!(!sim.can_place(hut, at(SITE)));
    assert_eq!(sim.placement_error_cleared(hut, at(SITE)), None);
    assert_eq!(sim.to_clear(hut, at(SITE)).len(), 4);
    use SiteCell::{Barred as B, Cleared as C, Free as F};
    assert_eq!(sim.placement_cells(hut, at(SITE), true), [C, F, F, F, F, F, C, F, C, C, F, F, C, C, F, C]);
    assert_eq!(sim.placement_cells(hut, at(SITE), false), [B, F, F, F, F, F, B, F, B, B, F, F, B, B, F, B], "for a builder that cannot clear it");

    (sim.players[0].economy.metal, sim.players[0].economy.energy) = (Fx::ZERO, Fx::ZERO);
    let plan = build(&sim, "HUT", SITE);
    sim.step(&[order(&[builder], plan.clone(), false)]);
    assert_eq!(sim.clearing_for(sim.unit(builder).unwrap()), None, "on its way there");
    let failed = play(&mut sim, |sim| sim.clearing_for(sim.unit(builder).unwrap()).is_some());
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(sim.clearing_for(sim.unit(builder).unwrap()), Some((hut, at(SITE))));
    // The nearest first: it comes from the west.
    let first = match sim.unit(builder).unwrap().orders.front() {
        Some(Order::Reclaim(i)) => sim.features[*i].origin,
        other => panic!("{other:?}"),
    };
    assert_eq!(first.0, 31, "one on the near side");
    let failed = play(&mut sim, |sim| sim.to_clear(hut, at(SITE)).is_empty());
    assert!(failed.is_empty(), "{failed:?}");
    let pay = |sim: &Sim| (sim.players[0].economy.metal, sim.players[0].economy.energy);
    assert_eq!(pay(&sim), (Fx::from_int(20 + 40), Fx::from_int(250 + 250)), "each paid for, once");
    assert!(huts(&sim).is_empty(), "built on clear ground alone");
    sim.players[0].economy.metal = Fx::from_int(1000);
    let failed = play(&mut sim, |sim| huts(sim).iter().any(|u| u.is_complete()) && idle(sim, builder));
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(huts(&sim).len(), 1);
    assert_eq!(huts(&sim)[0].occupied_origin, Some((31, 31)));
    assert_eq!(standing(&sim), [("TREE".to_string(), (36, 31))], "the one beside the site stays");
}

/// Several builders clear the site between them and put up the one building.
#[test]
fn builders_clear_a_site_together() {
    let trees: Vec<(&str, usize, usize)> = (31..35).flat_map(|x| (31..35).map(move |z| ("TREE", x, z))).collect();
    let mut sim = ground(&trees);
    let builders: Vec<UnitId> = [(300, 528), (528, 300), (760, 528)].iter().map(|&p| put(&mut sim, "BUILDER", 0, p)).collect();
    sim.set_starting_resources(0, Fx::from_int(10_000), Fx::from_int(10_000));
    sim.players[0].economy.energy = Fx::ZERO;
    let plan = build(&sim, "HUT", SITE);
    sim.step(&[order(&builders, plan, false)]);
    let hut = sim.types.id("HUT").unwrap();
    let mut together = 0;
    let mut failed = Vec::new();
    for _ in 0..2700 {
        sim.step(&[]);
        together = together.max(builders.iter().filter(|&&b| sim.clearing_for(sim.unit(b).unwrap()).is_some()).count());
        failed.extend(sim.take_events().into_iter().filter(|e| matches!(e, SimEvent::OrderFailed { .. })));
        if huts(&sim).iter().any(|u| u.is_complete()) && builders.iter().all(|&b| idle(&sim, b)) {
            break;
        }
    }
    assert_eq!(together, 3, "each at a tree of its own or helping with one");
    assert!(failed.is_empty(), "{failed:?}");
    assert!(sim.to_clear(hut, at(SITE)).is_empty() && standing(&sim).is_empty());
    assert_eq!(huts(&sim).len(), 1, "one building between them");
    assert!(huts(&sim)[0].is_complete() && builders.iter().all(|&b| idle(&sim, b)));
    assert_eq!(sim.players[0].economy.energy, Fx::from_int(16 * 250), "each tree paid for once, whoever had a hand in it");
}

/// What a builder does not take unasked bars the site: dragon's teeth (reclaimed by order alone), a
/// spire that cannot be reclaimed, and what would only turn into itself again. Nothing else on the
/// site is cleared in vain.
#[test]
fn what_is_not_taken_unasked_bars_a_site() {
    for (bar, for_good) in [("TEETH", false), ("SPIRE", true), ("HYDRA", false)] {
        let mut sim = ground(&[("TREE", 31, 31), (bar, 33, 33)]);
        let hut = sim.types.id("HUT").unwrap();
        assert_eq!(sim.placement_error_cleared(hut, at(SITE)), Some(PlacementError::Feature), "{bar}");
        assert_eq!(sim.barred_for_good(hut, at(SITE)), for_good, "{bar}: whether an order could clear it");
        let cells = sim.placement_cells(hut, at(SITE), true);
        assert_eq!((cells[0], cells[2 * 4 + 2]), (SiteCell::Cleared, SiteCell::Barred), "{bar}: the tree can be, and it cannot");
        let builder = put(&mut sim, "BUILDER", 0, (400, 528));
        let plan = build(&sim, "HUT", SITE);
        sim.step(&[order(&[builder], plan, false)]);
        let failed = play(&mut sim, |sim| idle(sim, builder));
        assert_eq!(failed, ["build site blocked"], "{bar}");
        assert_eq!(standing(&sim).len(), 2, "{bar}: both still stand");
    }
}

/// An extractor goes where it yields the most: on a deposit with a tree on it, where its builder
/// clears that away, and beside it where the ground is taken as it is. Of sites that yield the same,
/// one with nothing to clear.
#[test]
fn an_extractor_goes_on_the_deposit_under_a_tree() {
    let mut sim = ground(&[("TREE", 33, 33)]);
    let mex = sim.types.id("MEX").unwrap();
    let origin = |sim: &Sim, clearing| sim.site_of(mex, sim.best_extraction_site(mex, at((520, 520)), 2, clearing)).2;
    for (x, z) in (31..34).flat_map(|x| (31..34).map(move |z| (x, z))) {
        sim.world.set_metal(x, z, 200);
    }
    assert_eq!(origin(&sim, true), (31, 31), "all of the deposit, over the tree");
    let beside = origin(&sim, false);
    assert!(beside == (30, 31) || beside == (31, 30), "as much of it as there is without the tree: {beside:?}");
    // (The same metal everywhere: off the tree, and no farther than that takes.)
    for (x, z) in (0..64).flat_map(|x| (0..64).map(move |z| (x, z))) {
        sim.world.set_metal(x, z, 200);
    }
    for clearing in [false, true] {
        let site = origin(&sim, clearing);
        assert!(!(31..34).contains(&site.0) || !(31..34).contains(&site.1), "{site:?} has the tree on it");
        assert!((site.0 - 31).abs() + (site.1 - 31).abs() == 1, "{site:?} is farther than it need be");
    }
}

/// A builder that cannot reclaim (TA's minelayers) does not clear a site, and an enemy standing on
/// it keeps one from being cleared.
#[test]
fn only_one_that_can_reclaim_clears_and_not_under_an_enemy() {
    for (name, enemy) in [("LAYER", false), ("BUILDER", true)] {
        let mut sim = ground(&[("TREE", 31, 31)]);
        if enemy {
            put(&mut sim, "TANK", 1, (540, 540));
        }
        let builder = put(&mut sim, name, 0, (400, 528));
        let plan = build(&sim, "HUT", SITE);
        sim.step(&[order(&[builder], plan, false)]);
        let failed = play(&mut sim, |sim| idle(sim, builder));
        assert_eq!(failed, ["build site blocked"], "{name}");
        assert_eq!(standing(&sim).len(), 1, "{name}: the tree still stands");
    }
}

/// What reclaiming one thing leaves in the way is reclaimed after it (a mod's tree with a stump),
/// and a wreck that comes down on the site once the builder is on its way goes as the trees do.
#[test]
fn what_is_left_and_what_falls_on_the_site_is_cleared_too() {
    let mut sim = ground(&[("ELM", 32, 32)]);
    let builder = put(&mut sim, "BUILDER", 0, (200, 528));
    let plan = build(&sim, "HUT", SITE);
    sim.step(&[order(&[builder], plan, false)]);
    for _ in 0..20 {
        sim.step(&[]);
    }
    sim.place_feature("WRECK", at((552, 552)), 0).unwrap();
    let failed = play(&mut sim, |sim| huts(sim).iter().any(|u| u.is_complete()));
    assert!(failed.is_empty(), "{failed:?}");
    assert!(standing(&sim).is_empty(), "the elm, its stump, the wreck and its smudge: {:?}", standing(&sim));
}

/// Shrubs as TA's files have them stand in nobody's way: walked over, built over, and gone without
/// pay as the building takes its ground.
#[test]
fn shrubs_are_walked_over_and_built_over() {
    let shrubs: Vec<(&str, usize, usize)> = (20..40).flat_map(|x| (20..40).map(move |z| ("SHRUB", x, z))).collect();
    let mut sim = ground(&shrubs);
    let hut = sim.types.id("HUT").unwrap();
    assert!(sim.can_place(hut, at(SITE)));
    assert_eq!(sim.placement_cells(hut, at(SITE), true), [SiteCell::Free; 16]);
    assert!(sim.to_clear(hut, at(SITE)).is_empty());
    assert_eq!(sim.world.occupant(32, 32), Occupant::Free);
    let builder = put(&mut sim, "BUILDER", 0, (200, 528));
    sim.step(&[order(&[builder], Order::Move(at((520, 520))), false)]);
    let failed = play(&mut sim, |sim| idle(sim, builder));
    assert!(failed.is_empty(), "{failed:?}");
    assert!(sim.unit(builder).unwrap().pos.within_xz(at((520, 520)), Fx::from_int(32)), "walked in among them: {:?}", sim.unit(builder).unwrap().pos);
    sim.players[0].economy.energy = Fx::ZERO;
    let plan = build(&sim, "HUT", SITE);
    sim.step(&[order(&[builder], plan, false)]);
    let failed = play(&mut sim, |sim| huts(sim).iter().any(|u| u.is_complete()));
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(sim.players[0].economy.energy, Fx::ZERO, "nothing for the shrubs under it");
    assert_eq!(standing(&sim).len(), 400 - 16);
}

/// Where what stands on the site is out of the builder's reach, the plan is given up with it, said
/// once, and the builder goes on with its next order.
#[test]
fn a_site_that_cannot_be_cleared_is_given_up_once() {
    // (Penned in: within reach of the site's near side, not of the tree at its far one.)
    let mut pen: Vec<(&str, usize, usize)> = vec![("TREE", 34, 32)];
    for x in 18..=28 {
        pen.extend([("SPIRE", x, 26), ("SPIRE", x, 38)]);
    }
    for z in 27..38 {
        pen.extend([("SPIRE", 18, z), ("SPIRE", 28, z)]);
    }
    let mut sim = ground(&pen);
    let builder = put(&mut sim, "BUILDER", 0, (370, 528));
    let (hut, after) = (sim.types.id("HUT").unwrap(), at((330, 560)));
    let plan = build(&sim, "HUT", SITE);
    sim.step(&[order(&[builder], plan, false), order(&[builder], Order::Move(after), true)]);
    let failed = play(&mut sim, |sim| idle(sim, builder));
    assert_eq!(failed, ["can't reach the build site"]);
    assert_eq!(sim.to_clear(hut, at(SITE)).len(), 1, "the tree still stands");
    assert!(sim.unit(builder).unwrap().pos.within_xz(after, Fx::from_int(32)), "on to its next order");
}

/// A plan taken back while its site is being cleared takes the clearing with it; one sent to the
/// front of the orders is there already; and another sent before it leaves the clearing to its own
/// turn.
#[test]
fn a_plan_taken_back_stops_the_clearing() {
    let trees: Vec<(&str, usize, usize)> = (31..35).flat_map(|x| (31..35).map(move |z| ("TREE", x, z))).collect();
    let mut sim = ground(&trees);
    let builder = put(&mut sim, "BUILDER", 0, (440, 528));
    let hut = sim.types.id("HUT").unwrap();
    let (first, second) = (build(&sim, "HUT", SITE), build(&sim, "HUT", (200, 528)));
    sim.step(&[order(&[builder], first.clone(), false), order(&[builder], second.clone(), true)]);
    play(&mut sim, |sim| sim.clearing_for(sim.unit(builder).unwrap()).is_some());
    let edit = |to_front| Command::EditQueue { player: 0, unit: builder, index: 1, type_id: hut, pos: Some(at(SITE)), to_front };
    let queue = |sim: &Sim| sim.unit(builder).unwrap().orders.iter().cloned().collect::<Vec<_>>();
    let clearing = queue(&sim);
    assert_eq!(clearing[1..], [first.clone(), second.clone()]);
    let mut again = sim.clone();
    again.apply(&edit(true));
    assert_eq!(queue(&again), clearing);
    again.apply(&Command::EditQueue { player: 0, unit: builder, index: 2, type_id: hut, pos: Some(at((200, 528))), to_front: true });
    assert_eq!(queue(&again), [second.clone(), first.clone()]);
    play(&mut again, |sim| huts(sim).iter().filter(|u| u.is_complete()).count() == 2);
    sim.apply(&edit(false));
    assert_eq!(sim.unit(builder).unwrap().orders.iter().cloned().collect::<Vec<_>>(), [second], "the trees are left alone");
    let left = standing(&sim).len();
    let failed = play(&mut sim, |sim| huts(sim).iter().any(|u| u.is_complete()));
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(standing(&sim).len(), left);
    assert_eq!(huts(&sim)[0].occupied_origin, Some((10, 31)));
}

/// Dragon's teeth are taken by order alone: a builder on patrol takes the wreck beside them and
/// leaves them, as does an engineering station (they are the corpse of the wall they were built as,
/// and so wreckage to it); told to, the builder takes them.
#[test]
fn dragons_teeth_are_reclaimed_by_order_alone() {
    let placed = [("TEETH", 24, 24), ("WRECK", 28, 24)];
    for worker in ["BUILDER", "STATION"] {
        let mut sim = ground(&placed);
        let id = put(&mut sim, worker, 0, (420, 300));
        if worker == "BUILDER" {
            sim.step(&[order(&[id], Order::Patrol(at((500, 380))), false)]);
        }
        let failed = play(&mut sim, |sim| !standing(sim).iter().any(|(name, _)| name == "WRECK"));
        assert!(failed.is_empty(), "{worker}: {failed:?}");
        for _ in 0..600 {
            sim.step(&[]);
        }
        assert!(standing(&sim).iter().any(|(name, _)| name == "TEETH"), "{worker}: they stay");
        if worker == "BUILDER" {
            let teeth = sim.features.iter().position(|f| f.alive && sim.data.features[f.def].name.eq_ignore_ascii_case("TEETH")).unwrap();
            sim.step(&[order(&[id], Order::Reclaim(teeth), false)]);
            play(&mut sim, |sim| !sim.features[teeth].alive);
        }
    }
}

/// A copy of the game taken in the middle of the clearing plays on the same (saved games, players
/// joining again).
#[test]
fn a_copy_taken_while_clearing_plays_on_the_same() {
    let mut sim = ground(&[("TREE", 31, 31), ("TREE", 33, 32), ("ROCK", 34, 34), ("WRECK", 31, 33)]);
    let builders = [put(&mut sim, "BUILDER", 0, (300, 528)), put(&mut sim, "BUILDER", 0, (528, 300))];
    let plan = build(&sim, "HUT", SITE);
    sim.step(&[order(&builders, plan, false)]);
    play(&mut sim, |sim| builders.iter().all(|&b| sim.clearing_for(sim.unit(b).unwrap()).is_some()));
    let mut copy = sim.clone();
    for _ in 0..900 {
        sim.step(&[]);
        copy.step(&[]);
        assert_eq!(sim.checksum(), copy.checksum());
    }
    assert!(huts(&sim).iter().any(|u| u.is_complete()));
}
