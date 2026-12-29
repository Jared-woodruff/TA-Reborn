//! Signs of steel letters in the battle (`steel_letters.rs`), a staged scene's (`stage.rs`, its
//! `[[shot]]`s) or the credits' (`credits_play.rs`): put up when the scene begins, moved on with
//! its clock every frame, and what they do shown by the battle's own effects.

use glam::Vec3;

use super::*;
use crate::steel_letters::{Around, Cue, Heavy, Signs, Spec};

impl State {
    /// Puts up these signs in place of those there are (none: they come down).
    pub(super) fn raise_signs(&mut self, specs: Vec<Spec>) {
        if specs.is_empty() {
            self.signs = Signs::default();
            self.renderer.drop_letters();
            return;
        }
        let (signs, shapes) = Signs::new(specs);
        self.renderer.set_letters(&shapes);
        self.signs = signs;
    }

    /// The signs as they are at `clock` (the scene's seconds), for this frame: their letters handed to the
    /// renderer, their lamps to the battle's lights, and what they do on the way there (since the last frame)
    /// shown and heard (`time`: the effects' own clock).
    pub(super) fn signs_frame(&mut self, clock: f32, time: f32) {
        if self.signs.is_empty() { return; }
        let world = &self.game.sim.world;
        let sea = world.sea_level.to_f32();
        let heavy = if self.signs.trampled(clock) { heavies(&self.game) } else { Vec::new() };
        let mut cues = Vec::new();
        let runs = self.signs.frame(
            clock,
            &Around { ground: &|x, z| crate::scene::drawn_ground(world, x, z), sea, heavy: &heavy },
            self.settings.gameplay.reduced_flashes,
            &mut cues,
            &mut self.game.effects.lights,
        );
        self.renderer.place_letters(&runs);
        for cue in cues {
            match &cue {
                Cue::Blast { at, wide, weapon } => crate::stage::explode(&mut self.game, weapon.as_deref(), wide * 0.5, at.x, at.z, true),
                _ => self.game.effects.letters(&cue, &self.game.sim, time),
            }
        }
    }
}

/// What is big enough to knock a sign's plates down where it walks or rolls.
fn heavies(game: &Game) -> Vec<Heavy> {
    let alpha = game.alpha();
    game.sim.units().filter_map(|u| {
        let t = game.sim.types.get(u.type_id);
        if t.locomotion == ta_sim::Locomotion::Air { return None; }
        let at = game.scene.unit_position(u.id, alpha)?;
        // (How far it went from the tick before to this one: thirty of them a second.)
        let speed: Vec3 = game.scene.unit_position(u.id, 1.0)? - game.scene.unit_position(u.id, 0.0)?;
        Some(Heavy { at, speed: speed * 30.0, wide: t.footprint.0.max(t.footprint.1) as f32 * 7.0, high: t.model.height.to_f32() * 1.05 })
    }).collect()
}
