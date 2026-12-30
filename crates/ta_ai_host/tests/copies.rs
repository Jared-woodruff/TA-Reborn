//! A battle stepped tick after tick on copies of itself, each made over an older one in the memory it
//! has (as the game steps the next tick while a frame draws: its `game/next_tick.rs`), is the battle
//! stepped in place, to its last event, whatever the older copy has been through since. On the
//! made-up battle between the game's own computer players: no install needed.

mod common;

use ta_ai::{Difficulty, SkirmishAi};
use ta_sim::{Command, Sim};

const TICKS: usize = 9 * 60 * 30;

#[test]
fn a_battle_stepped_on_copies_of_itself_is_the_battle() {
    common::with_stack(|| {
        let start = common::synthetic(2, 21);
        // In place: each tick's orders, its events, and the battle's checksum after it.
        let mut sim = start.clone();
        let mut ais: Vec<SkirmishAi> = [Difficulty::Hard, Difficulty::Normal].into_iter().zip(0..).map(|(d, p)| SkirmishAi::new(p, &sim, d)).collect();
        let told = |sim: &mut Sim| (format!("{:?}", sim.take_events()), sim.checksum());
        let story: Vec<(Vec<Command>, (String, u64))> = (0..TICKS)
            .map(|_| {
                let orders: Vec<Command> = ais.iter_mut().flat_map(|ai| ai.think(&sim)).collect();
                sim.step(&orders);
                (orders, told(&mut sim))
            })
            .collect();
        let count = |what: &str| story.iter().map(|(_, (events, _))| events.matches(what).count()).sum::<usize>();
        assert!(count("UnitCompleted") >= 40 && count("UnitDestroyed") >= 5, "a battle fought: {} built, {} lost", count("UnitCompleted"), count("UnitDestroyed"));

        let mut seed = 3u64;
        let mut random = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut sim = start.clone();
        let mut spare = start.clone();
        for (tick, (orders, then)) in story.iter().enumerate() {
            spare.clone_from(&sim);
            // Now and then the copy goes another way first, for some ticks, with orders of another
            // time: nobody wants it, and the next one is made over it.
            if random(6) == 0 {
                for _ in 0..=random(20) {
                    spare.step(&story[random(TICKS as u64) as usize].0);
                }
                if random(2) == 0 {
                    spare.clone_from(&sim);
                }
            }
            if spare.tick == sim.tick {
                spare.step(orders);
                std::mem::swap(&mut sim, &mut spare);
            } else {
                // (Nor is it always wanted: the battle goes on in place.)
                sim.step(orders);
            }
            assert_eq!(told(&mut sim), *then, "tick {tick}");
        }
    });
}
