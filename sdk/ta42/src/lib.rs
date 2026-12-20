//! TA42 AI, as a module of TA Reborn's computer players' contract: what the game hands it (its
//! options, the battle) to its brain (`brain/`, `ta42_brain`), and what the brain decides back to
//! the game (its orders, its answers to its allies' signals, its lines in the chat, its marks).
//!
//! Its options (`mod.toml` offers them): `difficulty` (`easy`, `normal`, `hard`; normal if not
//! chosen), `style` (`general`, `rush`, `turtle`, `tech`, `air`, `land`, `naval`, `random`;
//! general if not chosen) and `profile` (`keep` to the unit limits of the map's AI profile, or
//! `ignore` them, as when not chosen).

use ta42_brain::{Difficulty, Persona, SkirmishAi, profile};
use ta_reborn_ai::{Audience, Battle, Blank, Command, ComputerPlayer, Options};

struct Ta42(SkirmishAi);

impl ComputerPlayer for Ta42 {
    fn new(player: u8, options: &Options, battle: &Battle) -> Result<Self, String> {
        let difficulty = match options.get("difficulty").unwrap_or("normal") {
            "easy" => Difficulty::Easy,
            "normal" => Difficulty::Normal,
            "hard" => Difficulty::Hard,
            other => return Err(format!("no difficulty {other:?}: easy, normal or hard")),
        };
        let style = match options.get("style").unwrap_or("general") {
            "general" => Persona::Ta42Ai,
            "rush" => Persona::Ta42AiRush,
            "turtle" => Persona::Ta42AiTurtle,
            "tech" => Persona::Ta42AiTech,
            "air" => Persona::Ta42AiAir,
            "land" => Persona::Ta42AiLand,
            "naval" => Persona::Ta42AiNaval,
            "random" => Persona::Ta42AiRandom,
            other => return Err(format!("no style {other:?}: general, rush, turtle, tech, air, land, naval or random")),
        };
        let mut brain = SkirmishAi::start(player, battle, difficulty, style);
        // The map's AI profile, when it names one TA's install (or a mod) has: whether the war is
        // at sea, and if asked, its unit limits for this difficulty.
        let keep_to_profile = options.get("profile") == Some("keep");
        if let (Some(name), Some(file)) = (battle.map_keys.ai_profile(), battle.map_keys.ai_profile_file()) {
            if keep_to_profile && let Ok(bytes) = battle.read_ai_file(&file) {
                let limits = profile::Limits::read(&String::from_utf8_lossy(&bytes), difficulty.plan());
                brain.keep_to_profile(battle, &limits);
            }
            brain.set_navy_map(profile::at_sea(name));
        }
        let (zones, deposits) = brain.chart();
        battle.say(Audience::Allies, "ready", &[("zones", Blank::Number(zones as i64)), ("deposits", Blank::Number(deposits as i64))]);
        Ok(Ta42(brain))
    }

    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        // (Called on its turns alone: it thinks each time.)
        let commands = self.0.think_on(battle);
        // (Its answers to its allies' signals, for the game to word, as it words the game's own.)
        for answer in self.0.take_answers() {
            battle.answer(answer);
        }
        for line in self.0.take_lines() {
            battle.say(Audience::Allies, line.key, &line.blanks);
        }
        self.0.mark_for_maker(battle);
        commands
    }
}

ta_reborn_ai::export_computer_player!(Ta42);
