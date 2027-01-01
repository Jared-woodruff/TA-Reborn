//! What the staged scenes show, played without their pictures: the benchmark's battles, the menu's film, the credits and the
//! launcher's pictures, on TA Reborn's maps as they are now. A map made anew has its roads, its fords and its woods elsewhere, and a
//! scene staged by the old ones plays on: its units still stand where they can, and its camera looks at a tree.

use super::tests::{battle, test_assets};
use super::*;
use crate::crags::Relief;
use ta_sim::world::{CELL, Occupant};

/// How often the picture is looked at (ticks).
const EVERY: u64 = 6;

/// An eye in the world: where it is, which way it looks, how much it sees (the tangents of half its picture's width and height)
/// and how far things in it still count.
struct Eye {
    at: Vec3,
    forward: Vec3,
    right: Vec3,
    reach: Vec2,
    far: f32,
}

impl Eye {
    /// Looking `yaw` (0 north, clockwise) and `pitch` (below the level), as the game's camera does.
    fn new(at: Vec3, yaw: f32, pitch: f32, reach: Vec2, far: f32) -> Eye {
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        Eye { at, forward: Vec3::new(sy * cp, -sp, -cy * cp), right: Vec3::new(cy, 0.0, sy), reach, far }
    }

    fn of(v: &FreeView) -> Eye {
        let up = (v.fov / 2.0).tan();
        Eye::new(v.eye, v.yaw, v.pitch, Vec2::new(up * 16.0 / 9.0, up), (v.distance * 2.5).max(1500.0))
    }

    /// Whether what is at `p` is in its picture, with neither the land, nor its `rock`, nor anything standing on it in between.
    fn sees(&self, sim: &Sim, rock: &Relief, p: Vec3) -> bool {
        let d = p - self.at;
        let ahead = d.dot(self.forward);
        if ahead < 1.0 || d.length() > self.far {
            return false;
        }
        let up = self.right.cross(self.forward);
        if (d.dot(self.right) / ahead).abs() > self.reach.x || (d.dot(up) / ahead).abs() > self.reach.y {
            return false;
        }
        let steps = (d.length() / 12.0) as u32;
        !(1..steps.saturating_sub(2)).map(|k| self.at + d * (k as f32 / steps as f32)).any(|q| {
            sim.world.height_at(Fx::from_f32(q.x), Fx::from_f32(q.z)).to_f32() + rock.over(q.x, q.z) > q.y + 2.0 || within(sim, q).is_some()
        })
    }
}

/// What stands on the map at `p` and reaches over it (a tree, a rock, a wreck), if anything.
fn within(sim: &Sim, p: Vec3) -> Option<&str> {
    let Occupant::Feature(i) = sim.world.occupant((p.x / CELL as f32).floor() as i32, (p.z / CELL as f32).floor() as i32) else { return None };
    let f = &sim.features[i as usize];
    let def = &sim.data.features[f.def];
    (f.alive && p.y < f.pos.y.to_f32() + def.height as f32).then_some(def.name.as_str())
}

/// The rock that stands out of the hills of the map a scene is on (crags.rs), and a little more: as if TA had painted all of its
/// slopes as stone.
fn rock(assets: &Assets, stage: &Stage, sim: &Sim) -> Relief {
    let map = stage.setup(None, assets).unwrap().map;
    let info = ta_data::MapInfo::from_ota(&ta_formats::tdf::parse_bytes(&assets.vfs.read(&format!("maps/{map}.ota")).unwrap()));
    Relief::about(&sim.world, &info.planet)
}

/// What a scene showed between two seconds of its clock.
#[derive(Default, Debug)]
struct Shown {
    /// The eye in something that stands on the map: when, and what.
    within: Vec<(f32, String)>,
    /// The longest with no unit in the picture, and with no shot and no blast in it once the first was: when it began, and how long.
    empty: (f32, f32),
    quiet: (f32, f32),
    /// The first shot or blast in the picture.
    begun: Option<f32>,
    /// On a ride: how far (degrees) its view was from where its unit went, at most, and when.
    astray: (f32, f32),
    /// On a ride: how fast its unit got on, as a share of its full speed (the slowest ride's), and when it was lost.
    pace: Option<f32>,
    lost: Option<f32>,
    /// How many of its units the ground moved from where they were staged, of how many.
    moved: (usize, usize),
}

/// Plays a scene and looks at what its camera sees from `from` to `until` seconds of it.
fn shown(assets: &Assets, stage: &Stage, from: f32, until: f32) -> Shown {
    let mut sim = battle(assets, stage);
    let rock = rock(assets, stage, &sim);
    let mut run = StageRun::start(stage, &mut sim);
    let mut out = Shown { moved: moved(stage, &run, &sim), ..Default::default() };
    // (Vehicles' cockpits: 64 degrees up and down, their window's slit narrower than the picture.)
    let slit = Vec2::new(40f32.to_radians().tan(), 32f32.to_radians().tan());
    // Who is ridden, and which way it stood as the view got in; where it was and which way the view looked, look by look.
    let mut ridden: Option<(UnitId, f32)> = None;
    let mut ways: Vec<Vec<(f32, Vec2, f32)>> = Vec::new();
    let (mut anyone, mut fight) = (from, None);
    let mut fights: Vec<Vec3> = Vec::new();
    for tick in 1..=(until * TICKS) as u64 {
        let commands = run.commands(&mut sim);
        sim.step(&commands);
        for e in sim.take_events() {
            match e {
                SimEvent::WeaponFired { pos, .. } | SimEvent::Explosion { pos, .. } | SimEvent::UnitExploded { pos, .. } => fights.push(Vec3::from_array(pos.to_f32())),
                _ => {}
            }
        }
        run.after_ticks(&mut sim);
        run.finish_risen(&mut sim);
        let t = tick as f32 / TICKS;
        match run.ride_cue(&sim, t) {
            Some(RideCue::Enter(id)) => {
                ridden = Some((id, sim.unit(id).map_or(0.0, |u| compass(u.heading))));
                ways.push(Vec::new());
            }
            Some(RideCue::Leave) => ridden = None,
            None => {}
        }
        if tick % EVERY != 0 {
            continue;
        }
        let fights = std::mem::take(&mut fights);
        if t < from {
            continue;
        }
        let sea = sim.world.sea_level.to_f32();
        let ground = |x: f32, z: f32| crate::scene::drawn_ground(&sim.world, x, z).max(sea);
        let place = |id: UnitId| sim.unit(id).map(|u| Vec3::from_array(u.pos.to_f32()));
        let eye = if let Some((id, entered)) = ridden {
            let Some(u) = sim.unit(id).filter(|u| !u.dead) else {
                out.lost.get_or_insert(t);
                continue;
            };
            let flies = sim.types.get(u.type_id).locomotion == Locomotion::Air;
            let look = run.ride_look(t).filter(|_| !flies).unwrap_or(if flies { compass(u.heading) } else { entered });
            let at = place(id).unwrap();
            ways.last_mut().unwrap().push((t, Vec2::new(at.x, at.z), look));
            Eye::new(at + Vec3::Y * 22.0, look.to_radians(), 0.12, slit, 1500.0)
        } else if let Some((_, shot)) = run.shot_at(t).filter(|(_, s)| !s.keys.is_empty()) {
            Eye::of(&shot.view(t, 16.0 / 9.0, &ground).unwrap())
        } else if let Some(v) = run.free_view_with(&sim, &ground, &place, t) {
            let crag = rock.over(v.eye.x, v.eye.z);
            if let Some(what) = within(&sim, v.eye).or_else(|| (crag > 0.0 && v.eye.y < ground(v.eye.x, v.eye.z) + crag + 2.0).then_some("the rock")) {
                out.within.push((t, what.to_string()));
            }
            Eye::of(&v)
        } else {
            continue;
        };
        if sim.units().filter(|u| !u.dead && ridden.is_none_or(|(id, _)| id != u.id)).any(|u| eye.sees(&sim, &rock, Vec3::from_array(u.pos.to_f32()) + Vec3::Y * 14.0)) {
            anyone = t;
        } else if t - anyone > out.empty.1 {
            out.empty = (anyone, t - anyone);
        }
        if fights.iter().any(|&p| eye.sees(&sim, &rock, p + Vec3::Y * 8.0)) {
            out.begun.get_or_insert(t);
            fight = Some(t);
        } else if let Some(last) = fight.filter(|last| t - last > out.quiet.1) {
            out.quiet = (last, t - last);
        }
    }
    // Where a ridden unit got to in the next second and a half, beside where its view looked (while it was going anywhere).
    let ahead = (1.5 * TICKS) as usize / EVERY as usize;
    for way in &ways {
        for (k, &(t, at, look)) in way.iter().enumerate() {
            let Some(&(_, then, _)) = way.get(k + ahead) else { break };
            let d = then - at;
            if d.length() < 24.0 {
                continue;
            }
            let off = (d.x.atan2(-d.y).to_degrees() - look + 180.0).rem_euclid(360.0) - 180.0;
            if off.abs() > out.astray.1 {
                out.astray = (t, off.abs());
            }
        }
    }
    let speed = |way: &Vec<(f32, Vec2, f32)>| Some(way.windows(2).map(|w| w[0].1.distance(w[1].1)).sum::<f32>() / (way.last()?.0 - way.first()?.0).max(0.1));
    if let Some((id, _)) = ridden
        && let Some(u) = sim.unit(id)
        && let Some(pace) = ways.last().and_then(speed)
    {
        out.pace = Some(pace / (sim.types.get(u.type_id).max_speed.to_f32() * TICKS).max(1.0));
    }
    out
}

/// TA's angle (0 south, a quarter turn east) as the compass has it.
fn compass(heading: i32) -> f32 {
    (180.0 - heading as f32 * 360.0 / 65536.0).rem_euclid(360.0)
}

/// How many of the units put down stand elsewhere than staged (where they were asked to they could not stand), of how many.
fn moved(stage: &Stage, run: &StageRun, sim: &Sim) -> (usize, usize) {
    let (w, h) = sim.world.size_px();
    let middle = (w.to_f32() / 2.0, h.to_f32() / 2.0);
    let mut spots: Vec<(f32, f32)> = Vec::new();
    for spec in &stage.units {
        if let (Some(id), Some(at)) = (sim.types.id(&spec.kind), point(spec.at, spec.rel, middle)) {
            spots.extend(block(at, spec.heading, spec.count, spec.rows, spec.spacing, sim.types.get(id).footprint));
        }
    }
    let far = |p: FxVec3| !spots.iter().any(|&(x, z)| (p.x.to_f32() - x).abs() < 17.0 && (p.z.to_f32() - z).abs() < 17.0);
    (run.cast.iter().filter_map(|m| sim.unit(m.id)).filter(|u| far(u.pos)).count(), run.cast.len())
}

impl Shown {
    /// What is wrong with what it showed, if anything.
    fn faults(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let (Some((from, what)), Some((to, _))) = (self.within.first(), self.within.last()) {
            out.push(format!("its eye is in {what} from {from:.1} to {to:.1} s"));
        }
        if self.empty.1 > EMPTY {
            out.push(format!("nobody is in the picture for {:.1} s from {:.1}", self.empty.1, self.empty.0));
        }
        if self.quiet.1 > QUIET {
            out.push(format!("the fighting is out of the picture for {:.1} s from {:.1}", self.quiet.1, self.quiet.0));
        }
        if self.astray.1 > ASTRAY {
            out.push(format!("a ride looks {:.0} degrees away from where it goes at {:.1} s", self.astray.1, self.astray.0));
        }
        if let Some(pace) = self.pace.filter(|p| *p < PACE) {
            out.push(format!("the unit ridden makes {:.0} % of its speed", pace * 100.0));
        }
        if let Some(t) = self.lost {
            out.push(format!("the unit ridden is lost at {t:.1} s"));
        }
        // (A few put down a step from where they were staged show nothing amiss.)
        if self.moved.0 > 3 && self.moved.0 * 5 > self.moved.1 {
            out.push(format!("{} of its {} units cannot stand where they are staged", self.moved.0, self.moved.1));
        }
        out
    }
}

/// How long nobody may be in the picture, and how long the fighting may stay out of it once it has shown (seconds: the credits'
/// signs stand before it for a while); how far a ride may look from where it goes (degrees: what its window still shows); and the
/// least of its speed the unit ridden must make.
const EMPTY: f32 = 6.0;
const QUIET: f32 = 8.0;
const ASTRAY: f32 = 45.0;
const PACE: f32 = 0.7;

/// A scene to play: its name, the scene, and from when to when it is seen.
type Showing = (String, Stage, f32, f32);

/// Every scene the game shows by itself. (The two greatest battles, thousands of units each, are left to builds without the
/// debug checks, as the release runners' are: minutes long with them.)
fn scenes() -> Vec<Showing> {
    let mut all: Vec<Showing> = Vec::new();
    for s in &crate::benchmark::SCENES {
        all.push((format!("benchmark/{}", s.id), crate::benchmark::scene_stage(s), 0.0, s.seconds));
    }
    for s in crate::backdrop::SHOTS.iter().chain([&crate::backdrop::IN_A_SKIN]) {
        all.push((format!("menu/{}/{}", s.world, s.id), Stage::parse(s.scene.1).unwrap(), 0.0, s.length));
    }
    let sheet = crate::credits_song::Sheet::load().unwrap();
    for (act, stage) in crate::credits_show::scenes().expect("the credits' scenes") {
        let part = sheet.part(&act.part).expect("its part of the song");
        all.push((format!("credits/{}", act.part), stage, act.lead, act.lead + (part.end() - part.start()) as f32));
    }
    all.retain(|(name, ..)| !cfg!(debug_assertions) || !matches!(name.as_str(), "benchmark/war" | "benchmark/cinder"));
    all
}

/// Plays the scenes side by side, each on a thread of its own.
fn played(assets: &Assets, scenes: Vec<Showing>) -> Vec<(String, Shown)> {
    std::thread::scope(|s| {
        let each: Vec<_> = scenes.into_iter().map(|(name, stage, from, until)| s.spawn(move || (name, shown(assets, &stage, from, until)))).collect();
        each.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

/// Every scene the game shows by itself shows what it was staged for, on TA Reborn's maps as they are now: its camera in no tree, its
/// units and their fighting in the picture, a ride looking where it goes. (Fighting, for the scenes with any.)
#[test]
fn every_staged_scene_shows_its_battle() {
    let Some(assets) = test_assets() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let fights = |name: &str| !["benchmark/build", "menu/Highland Rift/crossing", "menu/Highland Rift/base", "menu/Hollyridge/christmas", "menu/Midnight Square/newyear", "menu/Sapphire Reach/fleet", "credits/finale"].contains(&name);
    let mut wrong = Vec::new();
    for (name, shown) in played(&assets, scenes()) {
        let mut faults = shown.faults();
        if fights(&name) != shown.begun.is_some() {
            faults.push(format!("its first shot in the picture is at {:?}", shown.begun));
        }
        if !faults.is_empty() {
            wrong.push(format!("{name}: {}", faults.join("; ")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The launcher's pictures of battles, at the moment each is taken: nothing before the lens, and units in it.
#[test]
fn the_launchers_pictures_show_their_battles() {
    let Some(assets) = test_assets() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let scenes: Vec<Showing> = crate::app::launcher_pictures::scenes().into_iter().map(|(name, stage)| {
        let at = stage.picture.as_ref().expect("when it is taken").at;
        (name, stage, at - 0.2, at + 0.2)
    }).collect();
    assert_eq!(scenes.len(), 7);
    for (name, shown) in played(&assets, scenes) {
        assert!(shown.empty.1 < 0.1 && shown.faults().is_empty(), "{name}: {shown:?}");
    }
}

/// What a map made anew does to the scenes staged on it is told: an eye in a tree, a ride that looks back the way it came, a
/// picture of nothing.
#[test]
fn a_scene_its_map_left_behind_is_told() {
    let Some(assets) = test_assets() else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let sim = battle(&assets, &Stage::parse("map = \"Greenmantle\"").unwrap());
    let tree = sim.features.iter().map(|f| Vec3::from_array(f.pos.to_f32())).find(|&p| within(&sim, p + Vec3::Y * 8.0).is_some()).expect("a tree");
    // (Along the road beyond the ford, north-east.)
    let scene = |camera: &str| Stage::parse(&format!("map = \"Greenmantle\"\n[[unit]]\ntype = \"ARMSTUMP\"\nat = [9550, 9395]\nheading = 45\nlabel = \"lead\"\n[[order]]\nt = 0\nunits = \"lead\"\ndo = \"move\"\nat = [9930, 8900]\n{camera}")).unwrap();
    let faults = |camera: &str| shown(&assets, &scene(camera), 0.0, 9.0).faults();
    let in_a_tree = faults(&format!("[[camera.key]]\nt = 0\neye = [{}, {}]\nheight = 8\nyaw = 0", tree.x, tree.z));
    assert!(in_a_tree.iter().any(|f| f.contains("its eye is in")) && in_a_tree.iter().any(|f| f.contains("nobody is in the picture")), "{in_a_tree:?}");
    let back = faults("[[ride]]\nt = 0.5\nunit = \"lead\"\nlook = 220");
    assert!(back.iter().any(|f| f.contains("a ride looks")), "{back:?}");
    let ahead = faults("[[ride]]\nt = 0.5\nunit = \"lead\"\nlook = 38");
    assert!(!ahead.iter().any(|f| f.contains("a ride looks") || f.contains("speed")), "{ahead:?}");
}

/// (Ignored: a report.) What every scene's camera sees; `TA_STAGE=<file.toml>` that scene alone, `TA_STAGE_SECONDS=<n>` (25) of it.
#[test]
#[ignore]
fn what_the_scenes_show() {
    let Some(assets) = test_assets() else { return };
    let scenes = match std::env::var("TA_STAGE") {
        Ok(file) => {
            let seconds = std::env::var("TA_STAGE_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(25.0);
            vec![(file.clone(), Stage::parse(&std::fs::read_to_string(&file).unwrap()).unwrap(), 0.0, seconds)]
        }
        Err(_) => scenes(),
    };
    for (name, s) in played(&assets, scenes) {
        println!(
            "{name}: moved {}/{}; in the way of the eye {:?}; nobody in the picture {:.1} s from {:.1}; the first shot at {:?}, the longest without {:.1} s from {:.1}; a ride {:.0} degrees astray at {:.1}, pace {:?}, lost {:?}",
            s.moved.0, s.moved.1, s.within.iter().map(|(t, w)| format!("{t:.1} {w}")).collect::<Vec<_>>(), s.empty.1, s.empty.0, s.begun, s.quiet.1, s.quiet.0, s.astray.1, s.astray.0, s.pace, s.lost
        );
    }
}
