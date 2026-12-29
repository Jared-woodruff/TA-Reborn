//! What the battle's effects show of the steel letters' doings (`steel_letters.rs`): sparks and a
//! wink of light where a plate locks into its place, dust where something heavy comes down, embers
//! where a D-gun burns one away, the nanolathe's motes at work on them, spray or earth where a sign
//! breaks through the sea or the ground.
//!
//! Presentation only: nothing here feeds back into the simulation.

use glam::{Vec3, vec3};
use ta_render::{ParticleBurst as Burst, ParticleKind as Kind};
use ta_sim::Sim;

use super::Effects;
use super::impacts::shock_dust;
use crate::steel_letters::Cue;

const UP: [f32; 3] = [0.0, 1.0, 0.0];

impl Effects {
    /// Shows what a sign does. (What blows one apart is a weapon's own blast: `stage::explode`.)
    pub fn letters(&mut self, cue: &Cue, sim: &Sim, now: f32) {
        let sea = sim.world.sea_level.to_f32();
        match *cue {
            Cue::Lock { at, out, green } => {
                let color = if green { [0.45, 1.0, 0.5] } else { [1.0, 0.86, 0.62] };
                self.burst(
                    Burst::new(Kind::Spark, at.to_array(), 9)
                        .toward((out + Vec3::Y * 0.35).normalize_or(Vec3::Y).to_array(), 1.1)
                        .speed(40.0, 190.0).life(0.22, 0.6).size(1.3, 0.7).intensity(2.4).color(color).cold(),
                );
                let c = Vec3::from(color) * 2.6;
                self.light(at + out * 16.0, now, 0.22, 90.0, c.to_array());
            }
            Cue::Slam { at, wide } => {
                if at.y <= sea + 0.5 {
                    self.thrown(at, sea, wide * 0.5, 0.7, now);
                    return;
                }
                self.burst(shock_dust(at, wide, wide * 1.9, 0.5));
                self.burst(
                    Burst::new(Kind::Dirt, [at.x, at.y + 2.0, at.z], (wide * 0.5) as u32)
                        .ground_color().radius(wide * 0.6).vertical(0.1).toward(UP, 0.9)
                        .speed(30.0, 120.0).life(0.4, 0.9).size(1.8, 1.2).gravity(380.0),
                );
                self.shake = self.shake.max((wide / 26.0).min(3.0));
            }
            Cue::Burn { at } => {
                self.burst(Burst::new(Kind::Ember, at.to_array(), 12).radius(7.0).speed(20.0, 130.0).life(0.5, 1.5).size(2.0, 0.6).intensity(2.6));
                self.burst(Burst::new(Kind::Smoke, at.to_array(), 2).radius(6.0).speed(4.0, 22.0).life(0.8, 1.7).size(12.0, 34.0).intensity(0.5));
                self.light(at, now, 0.3, 130.0, [5.2, 3.0, 0.9]);
            }
            Cue::Build { from, to } => {
                for _ in 0..3 {
                    let spot = to + (vec3(self.rand(), self.rand(), 0.0) - 0.5) * vec3(150.0, 14.0, 0.0);
                    self.mote(from, spot, now);
                }
                if self.rand() < 0.3 { self.light(to + Vec3::Y * 8.0, now, 0.25, 120.0, [0.5, 2.4, 0.7]); }
            }
            Cue::Break { at, wide } => {
                let wet = at.y <= sea + 0.5;
                for k in -2..=2 {
                    let p = at + vec3(k as f32 * wide * 0.36, 0.0, 0.0);
                    if wet {
                        self.thrown(p, sea, wide * 0.3, 1.3, now);
                    } else {
                        self.burst(shock_dust(p, wide * 0.5, wide * 0.8, 0.9));
                        self.burst(
                            Burst::new(Kind::Dirt, [p.x, p.y + 2.0, p.z], 60)
                                .ground_color().radius(wide * 0.2).vertical(0.1).toward(UP, 0.7)
                                .speed(60.0, 260.0).life(0.8, 1.8).size(2.6, 1.8).gravity(380.0).over(0.5),
                        );
                    }
                }
                self.shake = self.shake.max(2.5);
            }
            Cue::Blast { .. } => {}
        }
    }

    /// What the sea throws up round `at`, `wide` each way: water, or on a lava world molten rock.
    fn thrown(&mut self, at: Vec3, sea: f32, wide: f32, how: f32, now: f32) {
        let from = [at.x, at.y + 2.0, at.z];
        if self.lava_world {
            let count = (24.0 + wide * 0.7).min(120.0) as u32;
            self.burst(
                Burst::new(Kind::Ember, from, count).radius(wide).vertical(0.1).toward(UP, 0.55)
                    .speed(50.0 * how, 210.0 * how).life(0.6, 1.5).size(3.4, 1.2).gravity(330.0).drag(0.2).intensity(4.2).speck().over(0.2),
            );
            self.burst(Burst::new(Kind::Ember, from, count / 2).radius(wide).toward(UP, 0.8).speed(40.0 * how, 190.0 * how).life(0.8, 2.2).size(1.6, 0.6).intensity(2.6).over(0.3));
            self.light(at + Vec3::Y * 20.0, now, 0.9, 170.0, [4.2, 1.5, 0.35]);
            return;
        }
        self.splash_ripples(at, sea, (wide * 0.35).min(14.0), now);
        self.burst(
            Burst::new(Kind::Spray, from, (30.0 + wide * 0.8).min(160.0) as u32)
                .radius(wide).vertical(0.1).toward(UP, 0.6)
                .speed(60.0 * how, 230.0 * how).life(0.5, 1.4).size(5.0, 15.0).gravity(320.0).over(0.2),
        );
    }
}
