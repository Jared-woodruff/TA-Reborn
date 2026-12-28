//! The pictures of battles that the launcher's Play page shows. TA's units may not come with TA Reborn, so every player's
//! own game makes them from the player's own copy of TA: the launcher starts it unseen (`--launcher-pictures <folder>`),
//! and it plays staged scenes to their moment and photographs them (the game's `app/launcher_pictures.rs`). This is what the two
//! agree on: which pictures there are, what they are taken with, and where they are kept.
//!
//! The folder has a set of them for each look (`classic-<key>`, `reborn-<key>`, `own-<key>`), with a `look.toml` that says
//! what the set is taken with. The key is made from that and from the version, so that a set whose look has changed is
//! another set: nothing has to be compared.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::experience::Light;
use crate::{Config, Experience, Graphics, Preset, Reflections};

/// Raised when the scenes change, or how they are photographed or drawn: the pictures made before are made anew.
pub const VERSION: u32 = 3;

/// What a picture is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Subject {
    /// The great screen's battle.
    Battle,
    /// The ways into a battle under it, each its own.
    Skirmish,
    Campaign,
    Scenarios,
    Conquest,
    Multiplayer,
    Tutorial,
}

impl Subject {
    /// All of them, the great screen's first: it is made first.
    pub const ALL: [Subject; 7] = [Subject::Battle, Subject::Skirmish, Subject::Campaign, Subject::Scenarios, Subject::Conquest, Subject::Multiplayer, Subject::Tutorial];

    /// Its scene's name, and its file's.
    pub fn id(self) -> &'static str {
        match self {
            Subject::Battle => "battle",
            Subject::Skirmish => "skirmish",
            Subject::Campaign => "campaign",
            Subject::Scenarios => "scenarios",
            Subject::Conquest => "conquest",
            Subject::Multiplayer => "multiplayer",
            Subject::Tutorial => "tutorial",
        }
    }

    pub fn from_id(id: &str) -> Option<Subject> {
        Subject::ALL.into_iter().find(|s| s.id() == id)
    }

    /// How large its picture is, in pixels: a screen's worth for the great screen, a quarter of that for the others.
    pub fn size(self) -> (u32, u32) {
        match self {
            Subject::Battle => (1920, 1080),
            _ => (960, 540),
        }
    }
}

/// Which battle a set of pictures shows: each experience's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// CLASSIC TA's: from above, in TA's own art and light.
    Classic,
    /// TA REBORN's, in the skins the player's units wear.
    Reborn,
    /// The player's own mixture (CUSTOM).
    Own,
}

impl Look {
    /// The look of the battles `config` has.
    pub fn of(config: &Config) -> Look {
        match config.experience() {
            Experience::Classic => Look::Classic,
            Experience::Reborn => Look::Reborn,
            Experience::Custom => Look::Own,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Look::Classic => "classic",
            Look::Reborn => "reborn",
            Look::Own => "own",
        }
    }
}

/// What a set of pictures is taken with.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Taken {
    /// The players' colours those a colour-blind player tells apart.
    pub colour_blind: bool,
    pub graphics: Graphics,
}

impl Taken {
    /// What `look`'s pictures are taken with for a player whose settings are `config`: what the look is made of (as the
    /// player would have it on choosing it, a skin that comes back with it on), at a level for pictures (one frame each: not
    /// the level the player's computer keeps up with in a battle), and nothing of the settings that no picture shows.
    pub fn with(look: Look, config: &Config) -> Taken {
        let mut c = config.clone();
        match look {
            Look::Classic => _ = c.choose_experience(Experience::Classic),
            Look::Reborn => _ = c.choose_experience(Experience::Reborn),
            Look::Own => {}
        }
        let from = &c.graphics;
        let mut g = Graphics::default();
        Preset::High.apply(&mut g);
        g.preset = Preset::High;
        g.water_reflections = Reflections::Full;
        // (TA REBORN's with everything it brings; the others with what the player has of it, whatever the level leaves out.)
        if look != Look::Reborn {
            Light::meant(from, Light::of(&g)).give(&mut g);
        }
        g.shadow_depth = from.shadow_depth;
        g.camera = from.camera;
        g.unit_style = from.unit_style;
        g.world_style = from.world_style;
        g.unit_skin = from.unit_skin.clone();
        g.enemy_unit_skin = from.enemy_unit_skin.clone();
        // (Air that shimmers bends what stands behind it: nothing in a picture that stands still but bent units. The scenes
        // have their own time of day.)
        g.heat_haze = false;
        g.ray_tracing = false;
        Taken { colour_blind: config.gameplay.colour_blind, graphics: g }
    }

    fn text(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// The name of the set of `look`'s pictures taken with this: another as soon as anything they show is. `edition`: which
    /// one the files of the skin of that id are now (one of the player's own changes, and keeps its name).
    pub fn set(&self, look: Look, edition: impl Fn(&str) -> u64) -> String {
        // (FNV-1a, over what makes them what they are.)
        let skins = [edition(&self.graphics.unit_skin), edition(self.graphics.enemy_skin())];
        let of = format!("{VERSION}|{}|{skins:x?}|{}", env!("CARGO_PKG_VERSION"), self.text());
        let key = of.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
        format!("{}-{key:016x}", look.name())
    }

    /// Writes what the set `set` of `root` is taken with, for the game to read.
    pub fn write(&self, root: &Path, set: &str) -> std::io::Result<()> {
        crate::write_atomic(&root.join(set).join(TAKEN), &self.text())
    }

    /// What the set `set` of `root` is taken with.
    pub fn read(root: &Path, set: &str) -> std::io::Result<Taken> {
        let text = std::fs::read_to_string(root.join(set).join(TAKEN))?;
        toml::from_str(&text).map_err(std::io::Error::other)
    }
}

/// Beside a set's pictures: what they are taken with.
const TAKEN: &str = "look.toml";

/// A picture asked for: one of a set's, `<set>/<subject>` on the game's command line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shot {
    pub set: String,
    pub subject: Subject,
}

impl Shot {
    /// Its file, in the folder `root`.
    pub fn file(&self, root: &Path) -> PathBuf {
        root.join(&self.set).join(self.subject.id()).with_extension("jpg")
    }
}

impl std::fmt::Display for Shot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.set, self.subject.id())
    }
}

impl FromStr for Shot {
    type Err = String;

    fn from_str(text: &str) -> Result<Shot, String> {
        let (set, subject) = text.trim().split_once('/').ok_or("<set>/<picture>")?;
        // (A folder in the one given, never one outside it.)
        if set.is_empty() || !set.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(format!("no set's name: {set:?}"));
        }
        let subject = Subject::from_id(subject).ok_or_else(|| format!("no such picture: {subject:?}"))?;
        Ok(Shot { set: set.to_string(), subject })
    }
}

/// Where the pictures are kept: in the settings' folder, all profiles' together (a set is told by its look alone).
pub fn folder(settings: &Path) -> PathBuf {
    settings.join("cache").join("pictures").join("scenes")
}

/// Whether a folder in there called `name` is a set's.
pub fn is_set(name: &str) -> bool {
    let Some((look, key)) = name.split_once('-') else { return false };
    [Look::Classic, Look::Reborn, Look::Own].iter().any(|l| l.name() == look) && key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArtStyle, CameraStyle};

    /// The two experiences are photographed the way they are played, whatever the settings are now, and at a level for
    /// pictures; what no picture shows makes no other set, what one shows does.
    #[test]
    fn a_set_is_told_by_what_its_pictures_show() {
        let mut config = Config::default();
        Preset::Low.apply(&mut config.graphics);
        let classic = Taken::with(Look::Classic, &config);
        assert!(classic.graphics.unlit() && classic.graphics.camera == CameraStyle::Classic);
        assert_eq!((classic.graphics.unit_style, classic.graphics.world_style), (ArtStyle::Classic, ArtStyle::Classic));
        let reborn = Taken::with(Look::Reborn, &config);
        assert!(!reborn.graphics.unlit() && reborn.graphics.bloom && reborn.graphics.hd_surfaces, "TA REBORN's pictures have what LOW leaves out");
        assert_eq!((reborn.graphics.unit_style, reborn.graphics.camera), (ArtStyle::Reborn, CameraStyle::Modern));
        assert_ne!(set(&classic, Look::Classic), set(&reborn, Look::Reborn));

        // (The level, the window, the frame rate, the interface: none of it is in a picture.)
        let mut other = config.clone();
        Preset::Ultra.apply(&mut other.graphics);
        (other.graphics.width, other.graphics.vsync, other.graphics.fps_limit) = (1234, false, 77);
        other.gameplay.classic_interface = true;
        for (look, was) in [(Look::Classic, &classic), (Look::Reborn, &reborn)] {
            assert_eq!(Taken::with(look, &other), *was, "{look:?}");
        }
        // (The units' skins are in TA REBORN's, not in CLASSIC TA's, whose units wear none.)
        other.graphics.unit_skin = "builtin:desert".into();
        assert_eq!(Taken::with(Look::Classic, &other), classic);
        let desert = Taken::with(Look::Reborn, &other);
        assert_ne!(set(&desert, Look::Reborn), set(&reborn, Look::Reborn));
        // (Nor are they lost to them while the player is in the other: they come back on with TA REBORN, and are in its
        // pictures.)
        let mut there = Config::default();
        there.graphics.unit_skin = "builtin:desert".into();
        assert!(there.choose_experience(Experience::Classic));
        assert_eq!((Taken::with(Look::Reborn, &there), Taken::with(Look::Classic, &there)), (desert.clone(), classic.clone()));
        // (A skin of the player's own is edited under its name.)
        let edited = |skin: &str| u64::from(skin == "builtin:desert");
        assert_ne!(desert.set(Look::Reborn, edited), set(&desert, Look::Reborn));
        assert_eq!(classic.set(Look::Classic, edited), set(&classic, Look::Classic), "CLASSIC TA's units wear none");
        // (The players' colours are in both.)
        other.gameplay.colour_blind = true;
        assert_ne!(set(&Taken::with(Look::Classic, &other), Look::Classic), set(&classic, Look::Classic));
    }

    /// `taken`'s set of `look`, no skin of the player's own on the units.
    fn set(taken: &Taken, look: Look) -> String {
        let name = taken.set(look, |_| 0);
        assert!(is_set(&name), "{name}");
        name
    }

    /// The player's own mixture is photographed as it is mixed.
    #[test]
    fn a_mixture_is_photographed_as_it_is() {
        let mut config = Config::default();
        config.graphics.world_style = ArtStyle::Classic;
        config.graphics.bloom = false;
        assert_eq!(Look::of(&config), Look::Own);
        let own = Taken::with(Look::Own, &config);
        assert_eq!((own.graphics.unit_style, own.graphics.world_style), (ArtStyle::Reborn, ArtStyle::Classic));
        assert!(!own.graphics.bloom && own.graphics.hd_surfaces);
        assert_eq!((Look::of(&Config::default()), set(&own, Look::Own).starts_with("own-")), (Look::Reborn, true));
        // (Where nothing of it is seen it is an experience's own, however little the player's computer keeps up with.)
        for (experience, look) in [(Experience::Reborn, Look::Reborn), (Experience::Classic, Look::Classic)] {
            for level in [Preset::Low, Preset::High, Preset::Ultra] {
                let mut config = Config::default();
                config.choose_experience(experience);
                level.apply(&mut config.graphics);
                config.graphics.preset = level;
                config.gameplay.order_button = if look == Look::Reborn { crate::OrderButton::Left } else { crate::OrderButton::Right };
                assert_eq!(Look::of(&config), Look::Own);
                assert_eq!(Taken::with(Look::Own, &config), Taken::with(look, &config), "{look:?} at {level:?}");
            }
        }
    }

    #[test]
    fn what_a_set_is_taken_with_is_read_as_it_was_written() {
        let root = std::env::temp_dir().join(format!("ta_pictures_{}", std::process::id()));
        let taken = Taken::with(Look::Classic, &Config::default());
        let set = set(&taken, Look::Classic);
        taken.write(&root, &set).unwrap();
        assert_eq!(Taken::read(&root, &set).unwrap(), taken);
        assert!(Taken::read(&root, "reborn-0").is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_shot_is_asked_for_by_its_set_and_its_name() {
        for subject in Subject::ALL {
            let shot = Shot { set: "classic-00ff".into(), subject };
            assert_eq!(shot.to_string().parse::<Shot>(), Ok(shot.clone()));
            assert_eq!(shot.file(Path::new("x")), Path::new("x").join("classic-00ff").join(format!("{}.jpg", subject.id())));
        }
        for wrong in ["", "battle", "../battle", "a/../battle", "a b/battle", "classic/", "classic/nothing", "/battle", "C:/battle"] {
            assert!(wrong.parse::<Shot>().is_err(), "{wrong:?}");
        }
        for other in ["", "classic", "classic-", "classic-00ff", "mine-0123456789abcdef", "classic-0123456789abcdeg", "banner"] {
            assert!(!is_set(other), "{other:?} is no set of ours");
        }
    }
}
