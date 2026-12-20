//! The starter kit: TA Reborn's own computer player (`crates/ta_ai`), built as a module. Built as
//! it is, it plays as the game's own does, move for move, on a module's turns (the half second's
//! first tick, with the battle's other modules, where the game's own take turns spread over the
//! half second); change it as you like.
//!
//! Its options: `difficulty` (`easy`, `normal`, `hard`; normal if not chosen) and `persona`
//! (`balanced`, `rush`, `turtle`, `tech`, `air`, `naval`, `random`; balanced if not chosen).

use ta_ai::{Difficulty, Persona, SkirmishAi};
use ta_reborn_ai::{Battle, Command, ComputerPlayer, Options};

struct Starter(SkirmishAi);

impl ComputerPlayer for Starter {
    fn new(player: u8, options: &Options, battle: &Battle) -> Result<Self, String> {
        let difficulty = match options.get("difficulty").unwrap_or("normal") {
            "easy" => Difficulty::Easy,
            "normal" => Difficulty::Normal,
            "hard" => Difficulty::Hard,
            other => return Err(format!("no difficulty {other:?}: easy, normal or hard")),
        };
        let persona = match options.get("persona").unwrap_or("balanced") {
            "balanced" => Persona::Balanced,
            "rush" => Persona::Rush,
            "turtle" => Persona::Turtle,
            "tech" => Persona::Tech,
            "air" => Persona::Air,
            "naval" => Persona::Naval,
            "random" => Persona::Random,
            other => return Err(format!("no persona {other:?}: balanced, rush, turtle, tech, air, naval or random")),
        };
        Ok(Starter(SkirmishAi::start(player, battle, difficulty, persona)))
    }

    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        // (Called on its turns alone: it thinks each time.)
        let commands = self.0.think_on(battle);
        // (Its answers to its allies' signals, for the game to word, as it words the game's own.)
        for answer in self.0.take_answers() {
            battle.answer(answer);
        }
        commands
    }
}

ta_reborn_ai::export_computer_player!(Starter);
