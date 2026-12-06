//! Per-profile visibility of installed maps. This only controls new battle choices;
//! campaign missions, saved games and the editor retain access to the original files.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Maps {
    /// Source layer and normalized map stem. A mod's replacement and the original map
    /// have separate preferences; changing the mod load order never hides both by accident.
    pub disabled: Vec<String>,
    /// Maps marked as favourites, by normalized stem: a map is a favourite whichever source
    /// supplies it.
    pub favourites: Vec<String>,
    /// The launcher's QUICK BATTLE as this commander last set it up.
    pub quick_battle: QuickBattle,
}

/// QUICK BATTLE's opponents: how many computer players (as many as a map has room for, when it
/// has fewer starts), how well they play and their bonus.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct QuickBattle {
    pub opponents: u8,
    /// "easy", "normal" or "hard" (anything else is normal).
    pub difficulty: String,
    /// The computer players' bonus, in percent more income and build power: 0 (off), 25, 50 or
    /// 100 (anything else is off).
    pub bonus: u8,
}

impl Default for QuickBattle {
    fn default() -> Self { Self { opponents: 1, difficulty: "normal".into(), bonus: 0 } }
}

/// The bonuses a computer player may have, in percent (the game's `--bonus`, `ta_sim::AiBonus`).
pub const BONUSES: [u8; 4] = [0, 25, 50, 100];

impl QuickBattle {
    /// The difficulty, as the game's `--difficulty` takes it.
    pub fn level(&self) -> &'static str {
        match self.difficulty.trim().to_ascii_lowercase().as_str() { "easy" => "easy", "hard" => "hard", _ => "normal" }
    }

    /// The bonus, in percent, as the game's `--bonus` takes it (0: off).
    pub fn bonus(&self) -> u8 {
        if BONUSES.contains(&self.bonus) { self.bonus } else { 0 }
    }

    /// How many opponents on a map with `starts` start positions: those asked for, as many as
    /// there is room for, one at least.
    pub fn opponents_on(&self, starts: usize) -> usize {
        usize::from(self.opponents).clamp(1, starts.saturating_sub(1).clamp(1, 9))
    }
}

impl Maps {
    pub fn key(source: &str, stem: &str) -> String {
        format!("{}|{}", source.to_ascii_lowercase(), stem.replace('\\', "/").to_ascii_lowercase())
    }

    pub fn is_enabled(&self, source: &str, stem: &str) -> bool {
        let key = Self::key(source, stem);
        !self.disabled.iter().any(|item| item == &key)
    }

    pub fn set_enabled(&mut self, source: &str, stem: &str, enabled: bool) {
        let key = Self::key(source, stem);
        self.disabled.retain(|item| item != &key);
        if !enabled { self.disabled.push(key); }
    }

    fn stem(stem: &str) -> String { stem.replace('\\', "/").to_ascii_lowercase() }

    pub fn is_favourite(&self, stem: &str) -> bool {
        let stem = Self::stem(stem);
        self.favourites.iter().any(|item| item == &stem)
    }

    pub fn set_favourite(&mut self, stem: &str, favourite: bool) {
        let stem = Self::stem(stem);
        self.favourites.retain(|item| item != &stem);
        if favourite { self.favourites.push(stem); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_preferences_are_source_specific_and_idempotent() {
        let mut maps = Maps::default();
        maps.set_enabled("space-pack", "Asteroid Field", false);
        maps.set_enabled("SPACE-PACK", "ASTEROID FIELD", false);
        assert_eq!(maps.disabled.len(), 1);
        assert!(!maps.is_enabled("space-pack", "asteroid field"));
        assert!(maps.is_enabled("base", "asteroid field"));
        maps.set_enabled("space-pack", "asteroid field", true);
        assert!(maps.disabled.is_empty());
    }
    #[test]
    fn favourites_follow_the_map_whatever_its_source_and_roundtrip() {
        let mut maps = Maps::default();
        maps.set_favourite("Coast To Coast", true);
        maps.set_favourite("COAST TO COAST", true);
        assert_eq!(maps.favourites, ["coast to coast"]);
        assert!(maps.is_favourite("coast to coast"));
        let mut config: crate::Config = toml::from_str("").unwrap();
        config.maps = maps.clone();
        let loaded: crate::Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert_eq!(loaded.maps, maps);
        maps.set_favourite("coast to coast", false);
        assert!(maps.favourites.is_empty());
    }

    /// QUICK BATTLE's opponents, one Normal by default (and in a profile from before it), kept
    /// as set; as many as a map has room for, one at least.
    #[test]
    fn quick_battles_opponents_are_kept_and_fit_the_map() {
        let old: crate::Config = toml::from_str("[maps]\nfavourites = [\"coast to coast\"]\n").unwrap();
        assert_eq!((old.maps.quick_battle.opponents, old.maps.quick_battle.level()), (1, "normal"));
        let mut config = old.clone();
        config.maps.quick_battle = QuickBattle { opponents: 3, difficulty: "hard".into(), bonus: 50 };
        let loaded: crate::Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert_eq!(loaded.maps.quick_battle, config.maps.quick_battle);
        assert_eq!((loaded.maps.quick_battle.opponents_on(8), loaded.maps.quick_battle.opponents_on(2), loaded.maps.quick_battle.opponents_on(0)), (3, 1, 1));
        assert_eq!(loaded.maps.quick_battle.bonus(), 50);
        assert_eq!(QuickBattle { opponents: 0, difficulty: "Brutal".into(), bonus: 0 }.opponents_on(4), 1);
        assert_eq!(QuickBattle { opponents: 0, difficulty: "Brutal".into(), bonus: 0 }.level(), "normal");
        // A bonus that is none of the four is off; a quick battle kept before the bonus has none.
        assert_eq!(QuickBattle { bonus: 30, ..Default::default() }.bonus(), 0);
        let old: crate::Config = toml::from_str("[maps.quick_battle]\nopponents = 2\ndifficulty = \"hard\"\n").unwrap();
        assert_eq!((old.maps.quick_battle.opponents, old.maps.quick_battle.level(), old.maps.quick_battle.bonus()), (2, "hard", 0));
    }

    #[test]
    fn old_configs_enable_all_maps_and_preferences_roundtrip() {
        let mut config: crate::Config = toml::from_str("").unwrap();
        assert_eq!(config.maps, Maps::default());
        config.maps.set_enabled("base", "Sherwood", false);
        let text = toml::to_string(&config).unwrap();
        let loaded: crate::Config = toml::from_str(&text).unwrap();
        assert_eq!(loaded.maps, config.maps);
    }
}
