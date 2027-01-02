//! What stands on the land going to pieces. TA paints the death of 327 of its 1,580 features (their
//! `seqnamedie`): a city's buildings, its cars and lamps, a metal world's pipes, rocks and ice, trees and plants
//! all go in a ball of fire, or several, and their bits fly: masonry, scraps of metal, stones, leaves. So they do
//! here, as big as what dies and in its own colours, by this game's own fireballs and particles (with TA's camera,
//! by its painted blasts). Only what is shot to pieces: what is reclaimed, burns down or makes room for a building
//! goes quietly, as in TA.
//!
//! Presentation only: nothing here feeds back into the simulation.

use glam::Vec3;
use ta_data::FeatureDef;
use ta_relief::looks::Painting;
use ta_render::{ParticleBurst as Burst, ParticleKind as Kind};
use ta_sim::{Sim, SimEvent};

use super::particles::{BURST_MARGIN, fireball_bursts};
use super::{Anim, Burning, Effects, Shown, how_shown, on_the_rock};

const UP: [f32; 3] = [0.0, 1.0, 0.0];

/// How many go up in fire in one frame at most: of a wood under a great blast, the rest lose their leaves alone.
const MOST_FIRES: u32 = 24;
/// And how many at all.
const MOST: u32 = 96;

/// What flies off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bits {
    /// Blocks and dust: a building, a statue.
    Masonry,
    /// Scraps of metal: a car, a lamp, pipes.
    Scraps,
    /// Stones, or lumps of ice.
    Stones,
    /// Leaves and twigs.
    Leaves,
}

impl Bits {
    /// Off a feature of type `def`; none where TA paints it no death. (TA Reborn's own, the winter maps', each
    /// by its model.)
    fn of(def: &FeatureDef) -> Option<Bits> {
        if !def.reborn_model.is_empty() {
            let is = |words: &[&str]| words.iter().any(|w| def.reborn_model.starts_with(w));
            return Some(match () {
                _ if is(&["snowpine", "festive_fir", "great_fir"]) => Bits::Leaves,
                _ if is(&["snowman", "snowrock", "ice_"]) => Bits::Stones,
                _ if is(&["cottage", "clock_tower"]) => Bits::Masonry,
                _ => Bits::Scraps,
            });
        }
        if def.seq_name_die.is_empty() {
            return None;
        }
        let category = def.category.to_ascii_lowercase();
        let is = |words: &[&str]| words.iter().any(|w| category.contains(w));
        Some(if def.flamable || is(&["tree", "plant", "foliage", "shrub"]) {
            Bits::Leaves
        } else if is(&["rock", "node", "ice", "crystal"]) {
            Bits::Stones
        } else if def.world.eq_ignore_ascii_case("urban") && is(&["buildings", "monument"]) {
            Bits::Masonry
        } else {
            Bits::Scraps
        })
    }
}

/// A feature as it goes to pieces: how wide and how tall it stands (world units), and what flies off it, of what
/// colour (linear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Goes {
    pub wide: f32,
    pub tall: f32,
    pub bits: Bits,
    pub colour: [f32; 3],
}

impl Goes {
    /// A feature of type `def` painted as `p`; none where TA paints it no death.
    pub fn of(def: &FeatureDef, p: &Painting) -> Option<Goes> {
        let bits = Bits::of(def)?;
        let colour = match bits {
            Bits::Leaves => p.crown_lit,
            Bits::Scraps => p.body,
            _ => p.all,
        };
        Some(Goes { wide: p.width.max(8.0), tall: (p.above + p.below).max(6.0), bits, colour })
    }
}

/// A ball of fire it goes in: where its middle is from the foot of what goes, how wide it burns from there, and
/// how many seconds after the first.
#[derive(Clone, Copy, Debug)]
struct Ball {
    at: Vec3,
    radius: f32,
    after: f32,
}

/// The balls of fire `g` goes in (`rand`: 0 to 1, as it comes), as TA paints them: as wide as it is, one for what is
/// low, two for a tree, its crown's first, several all over a house, from its top down.
fn balls(g: &Goes, mut rand: impl FnMut() -> f32) -> Vec<Ball> {
    let (widest, most) = match g.bits {
        Bits::Masonry => (78.0, 5),
        Bits::Scraps => (46.0, 3),
        Bits::Stones => (44.0, 3),
        Bits::Leaves => (36.0, 2),
    };
    let radius = (0.6 * g.wide.min(g.tall * 1.5)).clamp(9.0, widest);
    let n = ((g.wide * g.tall / (2.4 * radius * radius)).round() as usize).clamp(1, most);
    (0..n)
        .map(|k| {
            let up = g.tall * (1.0 - (k as f32 + 0.5) / n as f32);
            let room = (g.wide - 1.6 * radius).max(0.0);
            let at = Vec3::new((rand() - 0.5) * room, up.max(0.5 * radius), (rand() - 0.5) * room);
            Ball { at, radius: radius * (0.85 + 0.3 * rand()), after: 0.07 * k as f32 }
        })
        .collect()
}

/// What flies off `g`, its foot at `foot`, as particles.
fn bits(g: &Goes, foot: Vec3) -> Vec<Burst> {
    let (w, h) = (g.wide, g.tall);
    let at = |up: f32| [foot.x, foot.y + up, foot.z];
    // (Thrown from all over it: `upright`, the ball they start in drawn out to its height.)
    let upright = (0.8 * h / w).clamp(0.3, 4.0);
    let paler = |by: f32| g.colour.map(|c| c + (0.55 - c) * by);
    match g.bits {
        // Slowed by the air at once, and fluttering down.
        Bits::Leaves => vec![Burst::new(Kind::Dirt, at(0.6 * h), (28.0 + 2.0 * w).min(150.0) as u32).color(g.colour).radius(0.4 * w).vertical(upright).toward(UP, 1.9).speed(40.0, 140.0 + 2.0 * w).life(1.0, 2.6).size(2.5, 1.9).gravity(80.0).drag(2.3)],
        Bits::Stones => vec![
            Burst::new(Kind::Dirt, at(0.4 * h), (14.0 + 0.8 * w).min(90.0) as u32).color(g.colour).radius(0.35 * w).vertical(upright).toward(UP, 1.15).speed(50.0, 130.0 + 1.5 * w).life(0.8, 1.9).size(2.8 + 0.035 * w, 2.6 + 0.03 * w),
            Burst::new(Kind::Dust, at(0.2 * h), (4.0 + 0.12 * w).min(24.0) as u32).color(paler(0.35)).radius(0.35 * w).vertical(0.4).outward(0.5).speed(0.3 * w, 0.9 * w).life(1.0, 2.4).size(0.35 * w, 1.0 * w).intensity(0.45),
        ],
        Bits::Scraps => vec![
            Burst::new(Kind::Dirt, at(0.5 * h), (10.0 + 0.6 * w).min(70.0) as u32).color(g.colour.map(|c| 0.6 * c)).radius(0.3 * w).vertical(upright).toward(UP, 1.1).speed(60.0, 170.0 + 1.5 * w).life(0.8, 1.9).size(2.4, 2.2),
            Burst::new(Kind::Spark, at(0.5 * h), (12.0 + 0.7 * w).min(90.0) as u32).radius(0.2 * w).toward(UP, 1.2).speed(60.0, 220.0 + 1.5 * w).life(0.4, 1.1).size(1.8, 0.9).intensity(2.8),
            Burst::new(Kind::Smoke, at(0.5 * h), (3.0 + 0.1 * w).min(14.0) as u32).color([0.12, 0.11, 0.1]).radius(0.3 * w).toward(UP, 0.5).speed(8.0, 26.0).life(1.8, 3.4).size(0.4 * w, 1.1 * w).intensity(0.6).gravity(-16.0).over(0.3).after(0.1),
        ],
        Bits::Masonry => vec![
            // Blocks, from all over it.
            Burst::new(Kind::Dirt, at(0.55 * h), (30.0 + 0.9 * w).min(190.0) as u32).color(g.colour).radius(0.4 * w).vertical(upright).toward(UP, 1.5).speed(40.0, 130.0 + w).life(1.2, 2.8).size(4.2, 3.8).over(0.15),
            // Its dust: hanging where it stood, and sinking...
            Burst::new(Kind::Dust, at(0.45 * h), (14.0 + 0.26 * w).min(64.0) as u32).color(paler(0.3)).radius(0.45 * w).vertical(upright).outward(0.9).speed(6.0, 0.35 * w).life(2.2, 4.6).size(0.35 * w, 0.95 * w).gravity(9.0).intensity(0.5).over(0.35).after(0.08),
            // ...and rolling away down the streets.
            Burst::new(Kind::Dust, at(3.0), (12.0 + 0.3 * w).min(70.0) as u32).color(paler(0.25)).radius(0.45 * w).vertical(0.08).outward(0.3).speed(0.5 * w, 1.5 * w).life(1.8, 4.2).size(0.3 * w, 0.9 * w).intensity(0.55).over(0.5).after(0.12),
            // The smoke of its fire, and what of it burns as it falls.
            Burst::new(Kind::Smoke, at(0.6 * h), (8.0 + 0.16 * w).min(40.0) as u32).color([0.13, 0.12, 0.11]).radius(0.35 * w).vertical(upright).toward(UP, 0.5).speed(10.0, 40.0).life(2.6, 5.5).size(0.35 * w, 1.1 * w).intensity(0.6).gravity(-16.0).over(0.6).after(0.25),
            Burst::new(Kind::Ember, at(0.5 * h), (16.0 + 0.4 * w).min(100.0) as u32).radius(0.35 * w).vertical(upright).toward(UP, 1.3).speed(40.0, 120.0 + w).life(1.2, 2.8).size(4.0, 2.2).gravity(240.0).drag(0.4).intensity(5.0),
        ],
    }
}

/// What a shot that goes off on a wall of `colour` at `p` knocks out of it, `out` the way the wall faces, `radius` how
/// far the blast reaches: chips of it and its dust, thrown back off it.
fn chips(p: Vec3, out: Vec3, colour: [f32; 3], radius: f32) -> [Burst; 2] {
    let (at, r) = ((p + out * 3.0).to_array(), radius.clamp(8.0, 160.0));
    [
        Burst::new(Kind::Dirt, at, (5.0 + 0.3 * r) as u32).color(colour).radius(3.0 + 0.06 * r).toward((out + Vec3::Y * 0.4).normalize().to_array(), 1.0).speed(25.0, 80.0 + 1.1 * r).life(0.6, 1.7).size(1.7 + 0.018 * r, 1.6 + 0.015 * r),
        Burst::new(Kind::Dust, at, (3.0 + 0.07 * r) as u32).color(colour.map(|c| c + (0.55 - c) * 0.35)).radius(4.0 + 0.1 * r).toward(out.to_array(), 0.9).speed(6.0, 24.0 + 0.4 * r).life(1.1, 2.8).size(7.0 + 0.22 * r, 18.0 + 0.6 * r).gravity(14.0).intensity(0.5),
    ]
}

/// The way a building's wall faces at `off` from its middle, its footprint reaching `half` of it from there.
fn faces(off: Vec3, half: (f32, f32)) -> Vec3 {
    if off.x.abs() * half.1 > off.z.abs() * half.0 { Vec3::X * off.x.signum() } else { Vec3::Z * off.z.signum() }
}

impl Effects {
    /// A shot went off (`e`, an `Explosion`) on a wall of feature `index`, a building that goes to pieces as `g`.
    pub(crate) fn strikes_a_wall(&mut self, e: &SimEvent, index: usize, g: &Goes, sim: &Sim) {
        let (SimEvent::Explosion { pos, weapon, when, .. }, Some(f)) = (e, sim.features.get(index)) else { return };
        let p = Vec3::from_array(pos.to_f32());
        let w = &sim.weapon_types.types[*weapon];
        // (An EMP breaks nothing.)
        if w.def.paralyzer || !self.in_view(p, BURST_MARGIN) || how_shown(e, sim, self.viewer) == Shown::Not {
            return;
        }
        let def = &sim.data.features[f.def];
        let half = (def.footprint_x as f32 * 8.0, def.footprint_z as f32 * 8.0);
        for b in chips(p, faces(p - Vec3::from_array(f.pos.to_f32()), half), g.colour, w.aoe_radius.to_f32()) {
            self.burst(b.after(when.to_f32() / 30.0));
        }
    }

    /// A feature shot to pieces (`e`, a `FeatureDestroyed`) goes up as `g` has it, `now` its moment.
    pub(crate) fn goes_to_pieces(&mut self, e: &SimEvent, g: &Goes, sim: &Sim, now: f32) {
        let SimEvent::FeatureDestroyed { pos, shot: true, .. } = *e else { return };
        let p = Vec3::from_array(pos.to_f32());
        let shown = how_shown(e, sim, self.viewer);
        if shown == Shown::Not || !self.in_view(p, BURST_MARGIN) {
            return;
        }
        // (Since this frame's first: `gone` holds the moment and how many.)
        if self.gone.0 != now {
            self.gone = (now, 0);
        }
        self.gone.1 += 1;
        if self.gone.1 > MOST {
            return;
        }
        self.shown_as = shown;
        let foot = { let (_, ground) = on_the_rock(sim, p); Vec3::new(p.x, ground.max(p.y.min(ground + 4.0)), p.z) };
        if self.gone.1 <= MOST_FIRES {
            self.goes_up(g, foot, now);
        }
        for b in bits(g, foot) {
            self.burst(b);
        }
        match g.bits {
            Bits::Masonry => {
                let name = ["xplobld1", "xplobld2", "xplobld3"][((self.rand() * 3.0) as usize).min(2)];
                self.sounds.push((name, p, if shown == Shown::InFog { 0.45 } else { 0.9 }).into());
                self.shake_from((0.06 * g.wide).min(9.0), p);
                // What is left of it burns a while, and smoulders.
                let heart = foot + Vec3::Y * (0.22 * g.tall);
                self.burn(Burning { pos: heart, start: now, big: g.wide > 90.0, next_puff: now + 0.6, fire: 3.5, smoulder: 12.0 });
            }
            Bits::Scraps if shown != Shown::InFog => self.sounds.push((if g.wide > 44.0 { "xplomed2" } else { "xplosml2" }, p, 0.5).into()),
            _ => {}
        }
        self.shown_as = Shown::InSight;
    }

    /// Its balls of fire, and their light.
    fn goes_up(&mut self, g: &Goes, foot: Vec3, now: f32) {
        let balls = balls(g, || self.rand());
        for (k, b) in balls.iter().enumerate() {
            let (at, life) = (foot + b.at, 0.65 + b.radius / 70.0);
            if self.modern {
                for burst in fireball_bursts(at, b.radius, life) {
                    self.burst(burst.after(burst.delay + b.after));
                }
            } else if let Some(&a) = self.generic_blasts.get(if b.radius > 24.0 { "fx/explode4" } else { "fx/explode3" }) {
                let fps = self.anims[a].len() as f32 / life.max(0.5);
                self.active.push(Anim { frames: a, start: now + b.after, pos: at, fps, scale: b.radius / self.anim_looks[a].radius.max(1.0), brightness: 0.8 });
            }
            if k == 0 {
                self.flash(at, now, 0.16, 1.7 * b.radius, [1.0, 0.62, 0.3], 1.5);
                self.light(at, now, 0.5 + b.radius / 110.0, (5.0 * b.radius).clamp(50.0, 320.0), [2.0, 0.88, 0.25]);
                if g.bits != Bits::Leaves {
                    self.heat(at, now, 1.4 + b.radius / 60.0, (2.4 * b.radius).min(160.0), 0.6);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(world: &str, category: &str, flamable: bool, die: &str) -> FeatureDef {
        FeatureDef { world: world.into(), category: category.into(), flamable, seq_name_die: die.into(), ..Default::default() }
    }

    /// What TA paints a death goes to pieces of its own kind, and what it paints none just goes.
    #[test]
    fn everything_goes_in_its_own_bits() {
        for (d, bits) in [
            (def("urban", "buildings", false, "ur-boom01"), Some(Bits::Masonry)),
            (def("Urban", "monuments", false, "comstatboom01"), Some(Bits::Masonry)),
            (def("urban", "cars", false, "carboom01"), Some(Bits::Scraps)),
            (def("urban", "machines", false, "u-lightboom01"), Some(Bits::Scraps)),
            (def("metal", "building", false, "bigboom"), Some(Bits::Scraps)),
            (def("lava", "rocks", false, "rockboom01"), Some(Bits::Stones)),
            (def("lava", "nodes", false, "rockboom02"), Some(Bits::Stones)),
            (def("ice", "rocks", false, "iceboom"), Some(Bits::Stones)),
            (def("greenworld", "trees", true, "treeboom"), Some(Bits::Leaves)),
            (def("acid", "gasplants", false, "acidp-boom01"), Some(Bits::Leaves)),
            (def("a mod's", "odds and ends", false, "bang"), Some(Bits::Scraps)),
            (def("urban", "buildings", false, ""), None),
        ] {
            assert_eq!(Bits::of(&d), bits, "{} {}", d.world, d.category);
        }
        for (model, bits) in [("snowpine_b", Bits::Leaves), ("festive_fir_a", Bits::Leaves), ("snowman_a", Bits::Stones), ("ice_star_a", Bits::Stones), ("cottage_c", Bits::Masonry), ("presents_a", Bits::Scraps)] {
            let d = FeatureDef { reborn_model: model.into(), ..def("", "festive", false, "") };
            assert_eq!(Bits::of(&d), Some(bits), "{model}");
        }
    }

    /// One ball of fire for a car or a stone, two for a tree, several for a house, all of them on it, the topmost first.
    #[test]
    fn a_house_goes_in_several_balls_of_fire_from_the_top() {
        let of = |wide, tall, bits| {
            let mut n = 0u32;
            balls(&Goes { wide, tall, bits, colour: [0.3; 3] }, || {
                n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (n >> 16 & 0x7FFF) as f32 / 32767.0
            })
        };
        for (wide, tall, kind) in [(34.0, 62.0, Bits::Leaves), (16.0, 12.0, Bits::Scraps), (30.0, 24.0, Bits::Stones), (12.0, 80.0, Bits::Scraps)] {
            let b = of(wide, tall, kind);
            assert!(b.len() <= 3 && !b.is_empty() && b[0].after == 0.0, "{kind:?}");
            assert!(b.len() == if tall > 1.5 * wide && kind == Bits::Leaves { 2 } else { b.len() }, "{b:?}");
            assert!(tall > wide || b.len() == 1, "{b:?}");
            assert!(b.iter().all(|b| b.radius > 0.45 * wide.min(20.0) && b.at.y < tall), "{b:?}");
        }
        for (wide, tall) in [(176.0, 341.0), (192.0, 420.0), (80.0, 60.0)] {
            let b = of(wide, tall, Bits::Masonry);
            assert!(b.windows(2).all(|p| p[0].at.y > p[1].at.y && p[0].after < p[1].after));
            assert!(b.iter().all(|b| b.at.x.abs() + b.radius < wide && b.at.y < tall && b.radius > 0.2 * wide.min(tall)), "{b:?}");
        }
        assert!(of(176.0, 341.0, Bits::Masonry).len() >= 2);
    }

    /// A wall throws its chips back off itself, the way it faces: the side a shot came from, whichever of the four.
    #[test]
    fn a_wall_throws_its_chips_off_itself() {
        for (off, out) in [((-50.0, 10.0), -Vec3::X), ((52.0, -30.0), Vec3::X), ((20.0, 85.0), Vec3::Z), ((-30.0, -80.0), -Vec3::Z)] {
            assert_eq!(faces(Vec3::new(off.0, 40.0, off.1), (56.0, 88.0)), out);
        }
        for radius in [0.0, 16.0, 64.0, 900.0] {
            let [stones, dust] = chips(Vec3::ZERO, Vec3::X, [0.1; 3], radius);
            assert!(stones.position[0] > 0.0 && (5..=60).contains(&stones.count) && (3..=16).contains(&dust.count));
        }
    }

    /// Nothing of it flies for long or in thousands, however big it is: a mod's house may be.
    #[test]
    fn its_bits_are_few_and_soon_gone() {
        for bits_ in [Bits::Masonry, Bits::Scraps, Bits::Stones, Bits::Leaves] {
            for (wide, tall) in [(8.0, 6.0), (40.0, 90.0), (192.0, 420.0), (1500.0, 900.0)] {
                let all = bits(&Goes { wide, tall, bits: bits_, colour: [0.2; 3] }, Vec3::ZERO);
                assert!(all.iter().map(|b| b.count).sum::<u32>() <= 480, "{bits_:?}");
                assert!(all.iter().all(|b| b.life[1] <= 6.0 && b.count > 0 && b.color.iter().all(|c| (0.0..=1.0).contains(c))));
            }
        }
    }
}
