//! The steam over the map's geothermal vents (TA's manual calls them "steaming vents", its files class them as
//! `steamvents`, and each one's painting has its anchor on the vent's mouth): soft puffs one after another, rising and
//! leaning with the wind.
//!
//! Where every puff is comes from the clock and the wind, and nothing of it is kept: a battle paused, or sought back in a
//! replay, shows its vents as they were, and the map editor as a battle does.

use glam::{Vec2, Vec3};
use ta_render::{SpriteId, SpriteInstance};
use ta_sim::Sim;

use crate::fog::Memory;

/// How long a puff lasts (seconds), and how many of a vent's are in the air.
const LIFE: f64 = 3.8;
const PUFFS: u32 = 18;
/// How high they rise, and how far a strong wind takes them (world units).
const RISE: f32 = 100.0;
const DRIFT: f32 = 38.0;
/// How wide a puff is as it leaves the vent, and as it is gone (world units).
const WIDTH: (f32, f32) = (13.0, 48.0);
/// The most of what is behind it that a puff hides.
const THICK: f32 = 0.55;
/// White: the smoke's pictures are a warm grey.
const WHITE: ([f32; 3], f32) = ([0.94, 1.0, 1.07], 2.0);
/// The smoke's pictures are so many texels wide.
const TEXELS: f32 = 64.0;

/// The steam over a vent at `mouth`, `seconds` into the battle: `left` of it (0 to 1), in `wind` (the way it blows, as long
/// as it is strong: 1 a strong wind), its puffs in the `shapes` of smoke.
pub fn over(mouth: Vec3, seconds: f64, left: f32, wind: Vec2, shapes: [SpriteId; 4]) -> impl Iterator<Item = SpriteInstance> {
    let own = scramble(mouth.x.to_bits() ^ mouth.z.to_bits().rotate_left(16));
    let turns = seconds / LIFE + own as f64 / u32::MAX as f64;
    (0..PUFFS).filter(move |_| left > 0.0).map(move |k| {
        // (Each comes again and again, evenly after the one before, and every time another.)
        let turn = turns + k as f64 / PUFFS as f64;
        let age = turn.fract() as f32;
        let mut dice = scramble(own ^ k.wrapping_mul(0x9e37_79b9) ^ (turn as u32).wrapping_mul(0x85eb_ca6b));
        let mut roll = || {
            dice = scramble(dice);
            dice as f32 / u32::MAX as f32
        };
        let (way, off) = (Vec2::from_angle(roll() * std::f32::consts::TAU), roll() * 3.0);
        let (size, high, shape) = (0.8 + 0.4 * roll(), 0.85 + 0.3 * roll(), (roll() * 4.0) as usize);
        let turned = (roll() + (roll() - 0.5) * 0.3 * age) * std::f32::consts::TAU;
        // It slows as it rises, spreads, and goes with the wind more and more.
        let up = 1.0 - (1.0 - age) * (1.0 - age);
        let aside = way * off * (1.0 + 2.0 * age) + wind * DRIFT * age * age;
        let wide = (WIDTH.0 + (WIDTH.1 - WIDTH.0) * up) * size;
        let thick = (age / 0.15).min(1.0) * (1.0 - age).powf(1.15) * THICK * left.min(1.0);
        SpriteInstance::new([mouth.x + aside.x, mouth.y + 2.0 + RISE * high * up, mouth.z + aside.y], shapes[shape.min(3)])
            .scale(wide / TEXELS)
            .rotation(turned)
            .alpha(thick)
            .tint(WHITE.0)
            .brightness(WHITE.1)
    })
}

/// Another number, as far from the one next to it as from any (the finish of MurmurHash3).
fn scramble(mut n: u32) -> u32 {
    n = (n ^ (n >> 16)).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    n ^ (n >> 16)
}

/// The vents of a battle's map.
#[derive(Default)]
pub struct Vents {
    /// How many of the battle's features have been looked through, and which of those are vents.
    looked: usize,
    vents: Vec<usize>,
}

impl Vents {
    /// The vents on the ground from `lo` to `hi`: where each one's mouth is, and how much of its steam comes out (0 to 1):
    /// the less, the further a building over it is built, as far as the viewer knows of one (`known`: an enemy's plant they
    /// have not seen must not be told by its vent).
    pub fn open(&mut self, sim: &Sim, known: &Memory, lo: Vec2, hi: Vec2) -> impl Iterator<Item = (Vec3, f32)> {
        // (A battle's features only grow in number, unless it was sought back.)
        if sim.features.len() < self.looked {
            *self = Vents::default();
        }
        let geothermal = |f: &ta_sim::Feature| sim.data.features[f.def].geothermal;
        self.vents.extend((self.looked..sim.features.len()).filter(|&i| geothermal(&sim.features[i])));
        self.looked = sim.features.len();
        self.vents.iter().filter_map(move |&i| {
            let feature = sim.features.get(i).filter(|f| f.alive)?;
            let at = Vec3::from_array(feature.pos.to_f32());
            if at.x < lo.x || at.x > hi.x || at.z < lo.y || at.z > hi.y {
                return None;
            }
            let left = 1.0 - known.standing_on(sim, (at.x / 16.0) as i32, (at.z / 16.0) as i32).map_or(0.0, |over| over.built);
            (left > 0.0).then(|| (Vec3::new(at.x, crate::scene::drawn_ground(&sim.world, at.x, at.z), at.z), left))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::clicks::tests::Yard;

    const MOUTH: Vec3 = Vec3::new(400.0, 60.0, 320.0);

    fn shapes() -> [SpriteId; 4] {
        [0, 1, 2, 3].map(SpriteId)
    }

    fn steam(seconds: f64, wind: Vec2) -> Vec<SpriteInstance> {
        over(MOUTH, seconds, 1.0, wind, shapes()).collect()
    }

    /// Steam rises from the vent's mouth and goes with the wind, the higher the further.
    #[test]
    fn steam_rises_and_goes_with_the_wind() {
        for seconds in [0.0, 1.3, 77.7, 5_000.25] {
            let puffs = steam(seconds, Vec2::new(1.0, 0.0));
            assert_eq!(puffs.len(), PUFFS as usize);
            for p in &puffs {
                let (up, aside) = (p.pos[1] - MOUTH.y, p.pos[0] - MOUTH.x);
                assert!((2.0..RISE * 1.2).contains(&up), "{seconds} s: {up} up");
                assert!((-10.0..DRIFT + 10.0).contains(&aside) && (p.pos[2] - MOUTH.z).abs() < 10.0, "{seconds} s: {aside} aside");
                assert!(p.params[2] > 1.0, "{seconds} s: white, {:?}", p.params);
                assert!((0.0..=THICK).contains(&p.params[0]) && p.params[1] * TEXELS < WIDTH.1 * 1.3, "{seconds} s: {:?}", p.params);
            }
            let high = |p: &&SpriteInstance| p.pos[1] - MOUTH.y > RISE * 0.8;
            assert!(puffs.iter().filter(high).all(|p| p.pos[0] - MOUTH.x > 2.0) && puffs.iter().any(|p| high(&p)), "{seconds} s: with the wind");
            assert!(steam(seconds, Vec2::ZERO).iter().all(|p| (p.pos[0] - MOUTH.x).abs() < 10.0), "{seconds} s: straight up with none");
        }
    }

    /// From one frame to the next nothing of it jumps: a puff that begins anew is not to be seen as it does.
    #[test]
    fn no_puff_jumps() {
        let frame = 1.0 / 60.0;
        for n in 0..900 {
            let at = 40.0 + n as f64 * frame;
            for (a, b) in steam(at, Vec2::new(0.4, 0.3)).iter().zip(&steam(at + frame, Vec2::new(0.4, 0.3))) {
                let gone = Vec3::from_array(a.pos).distance(Vec3::from_array(b.pos));
                assert!((a.params[0] - b.params[0]).abs() < 0.02, "{at} s: from {} to {}", a.params[0], b.params[0]);
                assert!(gone < 1.5 || (a.params[0] < 0.005 && b.params[0] < 0.02), "{at} s: {gone} units on, {} and {}", a.params[0], b.params[0]);
            }
        }
    }

    /// The same moment shows the same steam, another vent steams in its own time, and every puff is another.
    #[test]
    fn steam_is_told_by_the_clock() {
        let looks = |puffs: &[SpriteInstance]| puffs.iter().map(|p| (p.pos, p.frame, p.params)).collect::<Vec<_>>();
        assert_eq!(looks(&steam(12.5, Vec2::X)), looks(&steam(12.5, Vec2::X)));
        let another: Vec<_> = over(MOUTH + Vec3::new(160.0, 0.0, 0.0), 12.5, 1.0, Vec2::X, shapes()).collect();
        // (How thick a puff is goes by its age alone: in step, both would have the same.)
        let ages = |puffs: &[SpriteInstance]| {
            let mut thick: Vec<f32> = puffs.iter().map(|p| p.params[0]).collect();
            thick.sort_by(f32::total_cmp);
            thick
        };
        let apart = ages(&another).iter().zip(&ages(&steam(12.5, Vec2::X))).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(apart > 0.002, "in step: {apart}");
        // (The same puff again, a turn later.)
        assert_ne!(looks(&steam(12.5, Vec2::X))[3], looks(&steam(12.5 + LIFE, Vec2::X))[3]);
        let shown: std::collections::BTreeSet<u32> = (0..20).flat_map(|n| steam(n as f64, Vec2::X)).map(|p| p.frame).collect();
        assert_eq!(shown.len(), 4, "every shape of smoke");
        assert_eq!(over(MOUTH, 1.0, 0.0, Vec2::X, shapes()).count(), 0, "none left");
        let half: f32 = over(MOUTH, 1.0, 0.5, Vec2::ZERO, shapes()).map(|p| p.params[0]).sum();
        assert!((half * 2.0 - steam(1.0, Vec2::ZERO).iter().map(|p| p.params[0]).sum::<f32>()).abs() < 1e-4, "half as thick");
    }

    /// A map's vents are found, those in view alone; one steams the less the further the plant over it is built, and
    /// again once that is gone. A unit standing on it does not stop it, nor an enemy's plant the viewer knows nothing of.
    #[test]
    fn a_vent_steams_until_a_plant_stands_on_it() {
        let mut yard = Yard::new();
        let everywhere = (Vec2::splat(-1e4), Vec2::splat(1e4));
        let mut vents = Vents::default();
        let everything = Memory::default();
        assert_eq!(vents.open(&yard.sim, &everything, everywhere.0, everywhere.1).count(), 0);
        let at = |x: i64| ta_sim::FxVec3::from_ints(x, 60, 300);
        yard.sim.place_feature("ROCK", at(500), 0).expect("a rock");
        yard.sim.place_feature("VENT", at(200), 0).expect("a vent");
        let open = |vents: &mut Vents, sim: &Sim| vents.open(sim, &everything, everywhere.0, everywhere.1).collect::<Vec<_>>();
        let [(mouth, left)] = open(&mut vents, &yard.sim)[..] else { panic!("one vent") };
        assert!((mouth.x - 200.0).abs() < 1.0 && (mouth.z - 300.0).abs() < 1.0 && left == 1.0, "{mouth} {left}");
        assert!((mouth.y - 60.0).abs() < 1.0, "on the ground: {mouth}");
        assert_eq!(vents.open(&yard.sim, &everything, Vec2::new(300.0, 0.0), Vec2::new(900.0, 900.0)).count(), 0, "not in view");
        // A tank on it; then a building begun over it, and whole.
        let gone = |yard: &mut Yard, unit| {
            yard.sim.remove_unit(unit);
            yard.sim.step(&[]);
            yard.sim.step(&[]);
        };
        let tank = yard.put("TANK", 0, 200, true);
        assert_eq!(open(&mut vents, &yard.sim)[0].1, 1.0, "under a tank");
        gone(&mut yard, tank);
        let frame = yard.put("LAB", 0, 200, false);
        assert!(open(&mut vents, &yard.sim)[0].1 > 0.9, "through its frame");
        gone(&mut yard, frame);
        let whole = yard.put("LAB", 0, 200, true);
        assert_eq!(open(&mut vents, &yard.sim).len(), 0, "under a building");
        gone(&mut yard, whole);
        assert_eq!(open(&mut vents, &yard.sim).len(), 1, "again");
        let theirs = yard.put("LAB", 2, 200, true);
        let mut known = Memory::default();
        known.update(&yard.sim, Some(0));
        let shown = |vents: &mut Vents, sim: &Sim, known: &Memory| vents.open(sim, known, everywhere.0, everywhere.1).map(|(_, left)| left).collect::<Vec<_>>();
        assert_eq!((shown(&mut vents, &yard.sim, &known), open(&mut vents, &yard.sim).len()), (vec![1.0], 0), "under an enemy's, never seen");
        yard.sim.vision.set_all(0, ta_sim::vision::LOS);
        assert_eq!(shown(&mut vents, &yard.sim, &known).len(), 0, "seen");
        gone(&mut yard, theirs);
        // One that is no longer there is a vent no more.
        yard.sim.features[1].alive = false;
        assert_eq!(open(&mut vents, &yard.sim).len(), 0, "gone");
        // This battle sought back to before there were as many features: they are looked through anew.
        let mut before = Yard::new();
        assert_eq!(open(&mut vents, &before.sim).len(), 0);
        before.sim.place_feature("VENT", at(200), 0).expect("a vent");
        assert_eq!(open(&mut vents, &before.sim).len(), 1, "another one, at its place in the list");
        // (Where the vent stood in the list of the battle before it, a rock stands in this one.)
        before.sim.place_feature("ROCK", at(500), 0).expect("a rock");
        assert_eq!(open(&mut vents, &before.sim).len(), 1, "what is no vent does not steam");
    }
}
