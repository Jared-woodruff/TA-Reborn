//! `ta-tools mod new <folder>`: a new mod's folder that plays at once. Its `mod.toml` names it
//! and writes out every other key a mod may have, commented, as docs/MODDING.md tells them; a
//! read-me tells what goes where and how to try, check and publish it; and an example unit of its
//! own, the Sprinter, shows the files a unit is made of: its definition (`units/`), its weapon
//! (`weapons/`), its place on a builder's menu (`download/`) and its picture (`unitpics/`). The
//! Sprinter borrows the Peewee's model and script from the player's own copy of the game, by
//! name: nothing of TA's is copied into the mod.

use std::path::Path;

use anyhow::{Context, Result};

/// The example unit's name (its `UnitName`): the files that are its own are named after it.
pub const EXAMPLE_UNIT: &str = "SPRINTER";

/// Makes the mod's folder `dir` (new, or empty), named `name` (its folder's name by default), its
/// id `id` (made from the name by default).
pub fn run(dir: &Path, id: Option<String>, name: Option<String>) -> Result<()> {
    if dir.exists() && std::fs::read_dir(dir).with_context(|| dir.display().to_string())?.next().is_some() {
        anyhow::bail!("{} is not empty: give a new folder for the mod", dir.display());
    }
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "My Mod".into());
    let name = name.unwrap_or(folder);
    let id = id.unwrap_or_else(|| id_of(&name)).to_lowercase();
    anyhow::ensure!(ta_vfs::mods::valid_id(&id), "the id {id:?} is not one a mod may have: 1 to 64 characters that can name a folder on every system (no control characters, none of < > : \" / \\ | ? *, not ending in a dot or a space, not a name Windows keeps for a device such as CON, NUL or COM1), other than base and reborn (give one with --id)");
    for (path, bytes) in files(&id, &name) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap_or(dir)).with_context(|| dir.display().to_string())?;
        std::fs::write(&path, bytes).with_context(|| path.display().to_string())?;
    }
    std::fs::create_dir_all(dir.join("media")).with_context(|| dir.display().to_string())?;
    // (What it was given reads as the game reads it.)
    let read = ta_vfs::mods::read_mod(dir).map_err(|e| anyhow::anyhow!("{e}"))?.context("the new mod does not read")?;
    println!("Made {} ({}) in {}", read.manifest.name, read.manifest.id, dir.display());
    println!("Its example unit, the Sprinter ({EXAMPLE_UNIT}), is on the Arm Kbot Lab's second page: its README.md tells how to try it.");
    println!("Put it in one of TA Reborn's mod folders (the launcher's MODS page, MOD FOLDERS...), press RESCAN and turn it on.");
    Ok(())
}

/// An id made from a name: its letters and digits in lower case, other runs of characters one
/// hyphen (`"My Naval Mod 2"` is `my-naval-mod-2`).
pub(crate) fn id_of(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            id.extend(c.to_lowercase());
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id.trim_end_matches('-').chars().take(64).collect::<String>();
    if id.is_empty() { "my-mod".into() } else { id }
}

/// The new mod's files, by their paths in its folder.
fn files(id: &str, name: &str) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("mod.toml", manifest(id, name).into_bytes()),
        ("README.md", readme(name).into_bytes()),
        ("units/sprinter.fbi", UNIT.as_bytes().to_vec()),
        ("weapons/sprinter.tdf", WEAPON.as_bytes().to_vec()),
        ("download/sprinter.tdf", MENU_ENTRY.as_bytes().to_vec()),
        ("unitpics/sprinter.pcx", picture()),
    ]
}

fn manifest(id: &str, name: &str) -> String {
    let quoted = |s: &str| toml::Value::String(s.to_string()).to_string();
    // (Each key's comment beside it, in a column.)
    let keyed = |key: &str, value: String, comment: &str| format!("{:<34} # {comment}", format!("{key} = {value}"));
    let lines = [
        format!("# {name}: a TA Reborn mod. Every key is in docs/MODDING.md (\"The mod.toml manifest\")."),
        keyed("id", quoted(id), "its identity: keep it from version to version"),
        format!("name = {}", quoted(name)),
        keyed("version", quoted("0.1"), "raise it with each release: the launcher tells an update by it"),
        format!("description = {}", quoted("A new mod. Its example unit, the Sprinter, is a fast laser kbot built at the Arm Kbot Lab.")),
        keyed("authors", "[]".into(), "who made it: [\"Your name\"]"),
        keyed("requires_reborn", quoted(ta_vfs::mods::REBORN_VERSION), "the oldest TA Reborn it plays in"),
    ];
    format!("{}\n{}", lines.join("\n"), r##"# depends = ["other-mod"]          # mods that must be on too; they load before this one
# load_after = ["other-mod"]       # mods this one loads after, when they are on
# conflicts = ["other-mod"]        # mods that must not be on with this one
# tags = ["units"]                 # words the launcher's library finds it by
# source = "https://example.org"   # its web page

# How the launcher presents it ("Presenting a mod in the launcher"): pictures in its media folder.
# [media]
# banner = "media/banner.png"          # 1280 x 640: its card, and the top of its page
# preview = "media/gameplay.gif"       # an animated GIF of it in play, a few seconds
# icon = "media/icon.png"              # 256 x 256
# screenshots = ["media/shot1.png"]

# [links]                              # links on its page, by their words
# Discord = "https://discord.gg/example"

# The colours its battles' HUD is drawn in ("Theming the interface").
# [theme]
# accent = "#5ab4ff"
# text = "#dfe7ef"
# panel = "#18202b"
# panel_texture = "media/hud/panel.png"
# bar_texture = "media/hud/bar.png"
# font = "media/hud/font.ttf"
"##)
}

fn readme(name: &str) -> String {
    format!(r#"# {name}

A TA Reborn mod. Its files go in Total Annihilation's own folders, beside this read-me:

- `units/` (unit definitions, `.fbi`), `objects3d/` (models, `.3do`), `scripts/` (`.cob`),
  `weapons/` and `gamedata/` (`.tdf`), `download/` (build menu entries), `anims/` (`.gaf`),
  `sounds/` (`.wav`), `maps/` (`.tnt` and `.ota`), `guis/`, `unitpics/`, `textures/`, `features/`...
- or TA archives (`.ufo`, `.hpi`, `.ccx`, `.gpf`, `.gp3`) holding those folders;
- `media/`: the launcher's pictures of the mod and its interface theme's (see `mod.toml`).

## The example unit

The Sprinter is a fast laser kbot of the mod's own, on the Arm Kbot Lab's second build page. It
is made of four files, each commented:

- `units/sprinter.fbi`: what it is (name, side, cost, speed, armour, its weapon). It borrows
  the Peewee's model and script from your copy of the game by naming them (`Objectname=ARMPW`).
- `weapons/sprinter.tdf`: its laser.
- `download/sprinter.tdf`: its button on the lab's menu.
- `unitpics/sprinter.pcx`: its picture on that button, 64 by 64 pixels.

Change its numbers, or make it a unit of your own: give it another `UnitName` and name its picture
and its menu entry's `UNITNAME` after it. Delete the four files when you no longer need it.

## Trying it

Put this folder in one of TA Reborn's mod folders (the launcher's **MODS** page,
**MOD FOLDERS…**), press **RESCAN**, turn it on and **PLAY** a skirmish as Arm. Build a Kbot Lab:
the Sprinter is on its second page.

ta-tools comes with TA Reborn (`ta-tools.exe` beside `ta-reborn.exe` on Windows):

- `ta-tools validate-mod <this folder>` checks it, as the launcher's **MOD INFO** does.
- `ta-tools soak --mod <this folder>` plays computer players against each other with it on, and
  tells what they built, what they never built and what went wrong.
- `ta-tools mod pack <this folder>` makes the ZIP to publish.

Making mods: https://github.com/Jared-woodruff/TA-Reborn/blob/main/docs/MODDING.md
"#)
}

/// The Sprinter's definition: TA's FBI format, keys as TA's own units write them.
const UNIT: &str = r#"// The Sprinter: the mod's example unit, a fast laser kbot built at the Arm Kbot Lab.
// TA's unit definition: one [UNITINFO] section, a key and its value a line. docs/MODDING.md
// ("What TA Reborn reads") lists the keys; `ta-tools cat units/armpw.fbi` shows a unit of TA's.
[UNITINFO]
	{
	// Its name in the data: menus, scripts and other units know it by it. No two units share one.
	UnitName=SPRINTER;
	Name=Sprinter;
	Description=Fast Laser Kbot;
	Side=ARM;

	// Its model, objects3d/armpw.3do, from your copy of the game: the Peewee's. With no
	// scripts/sprinter.cob of its own, the unit runs its model's script, scripts/armpw.cob.
	Objectname=ARMPW;
	SoundCategory=ARMPW;
	Corpse=armpw_dead;
	ExplodeAs=SMALL_UNITEX;
	SelfDestructAs=SMALL_UNIT;

	// What it is: a level-one kbot with a weapon, which computer players and target lists know.
	TEDClass=KBOT;
	Category=ARM KBOT LEVEL1 WEAPON NOTAIR NOTSUB CTRL_W;
	BadTargetCategory=VTOL;
	NoChaseCategory=VTOL;

	// What it costs: metal, energy, and build time (a builder's WorkerTime a second).
	BuildCostMetal=70;
	BuildCostEnergy=950;
	BuildTime=1900;

	// Its armour, and how far it sees.
	MaxDamage=200;
	SightDistance=320;

	// How it moves: faster than the Peewee (1.8), and quicker to turn.
	BMcode=1;
	FootprintX=2;
	FootprintZ=2;
	MovementClass=TANKSH2;
	MaxVelocity=2.4;
	Acceleration=0.14;
	BrakeRate=0.25;
	TurnRate=1300;
	MaxSlope=17;
	MaxWaterDepth=12;
	Upright=1;

	// Its orders, and the standing orders it starts with (fire at will, manoeuvre).
	CanMove=1;
	CanAttack=1;
	CanGuard=1;
	CanPatrol=1;
	CanStop=1;
	StandingFireOrder=2;
	StandingMoveOrder=1;
	DefaultMissionType=Standby;
	ManeuverLeashLength=640;

	// Its weapon: a section of weapons/sprinter.tdf, by name.
	Weapon1=SPRINTER_LASER;
	}
"#;

/// The Sprinter's laser: TA's weapon format.
const WEAPON: &str = r#"// The Sprinter's laser. The unit names it (Weapon1=SPRINTER_LASER); a file of weapons/ may
// hold any number of them, a section each. TA's own weapons give an ID number too: TA Reborn
// finds a weapon by its name and needs none.
[SPRINTER_LASER]
	{
	name=Sprinter Laser;
	rendertype=0;              // a beam
	beamweapon=1;              // that hits the moment it fires
	rgbcolor=1 0.55 0.15;      // its colour, red, green and blue from 0 to 1 (TA Reborn's key)
	lineofsight=1;
	turret=1;                  // aimed by the script, the unit's gun turning
	range=230;
	reloadtime=0.7;            // seconds between shots
	weaponvelocity=900;
	tolerance=3000;            // how far off its aim it fires
	areaofeffect=8;
	soundstart=lasrfir1;       // sounds of TA's own, sounds/lasrfir1.wav
	soundhit=lasrhit1;
	soundtrigger=1;
	explosiongaf=fx;           // where it hits: a burst from anims/fx.gaf
	explosionart=explode5;
	waterexplosiongaf=fx;
	waterexplosionart=h2oboom1;
	lavaexplosiongaf=fx;
	lavaexplosionart=lavasplashsm;
	[DAMAGE]
		{
		default=20;            // damage to every unit not named here
		}
	}
"#;

/// The Sprinter's button on the Arm Kbot Lab's menu: TA's download entries.
const MENU_ENTRY: &str = r#"// The Sprinter's button on a builder's menu. MENU counts the orders menu as 1, so 3 is the
// second build page; BUTTON is the place on it, from 0, two across and then down. A place
// another unit takes passes it on to the next free one.
[MENUENTRY1]
	{
	UNITMENU=ARMLAB;
	MENU=3;
	BUTTON=2;
	UNITNAME=SPRINTER;
	}
"#;

/// The Sprinter's picture (`unitpics/sprinter.pcx`, 64 by 64): drawn here, a dark field with
/// chevrons for its speed and a beam for its laser.
fn picture() -> Vec<u8> {
    const SIZE: i32 = 64;
    let mut rgb = Vec::with_capacity((SIZE * SIZE * 3) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            // A blue-grey field, lighter at the top.
            let shade = 70 - y / 2;
            let mut pixel = [shade as u8 / 2, shade as u8, (shade + 30) as u8];
            // Two chevrons pointing right.
            for left in [10, 26] {
                let reach = (y - 32).abs();
                let along = x - left - reach / 2;
                if (0..7).contains(&along) && reach < 20 {
                    pixel = [235, 170, 40];
                }
            }
            // The beam, from the chevrons to the edge, bright at its core.
            let off = (y - 32).abs();
            if x > 42 && off < 3 {
                pixel = if off == 0 { [255, 240, 200] } else { [255, 140, 40] };
            }
            // A frame.
            if x < 2 || y < 2 || x >= SIZE - 2 || y >= SIZE - 2 {
                pixel = [20, 24, 30];
            }
            rgb.extend_from_slice(&pixel);
        }
    }
    ta_formats::pcx::write_rgb(SIZE as u32, SIZE as u32, &rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("ta_mod_new_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// A new mod's folder reads as the game reads mods: its id made from its name, its keys
    /// those it was given, its media folder there; a folder holding anything is never written in.
    #[test]
    fn a_new_mod_reads_as_the_game_reads_mods() {
        let root = scratch("reads");
        let dir = root.join("Naval Additions");
        run(&dir, None, None).unwrap();
        let read = ta_vfs::mods::read_mod(&dir).unwrap().unwrap();
        assert_eq!((read.manifest.id.as_str(), read.manifest.name.as_str(), read.manifest.version.as_str()), ("naval-additions", "Naval Additions", "0.1"));
        assert_eq!(read.manifest.requires_reborn, ta_vfs::mods::REBORN_VERSION, "it plays in this version and later");
        assert!(!read.manifest.description.is_empty());
        assert!(read.manifest.media.is_empty() && read.manifest.theme.is_empty(), "the rest is commented");
        assert!(dir.join("media").is_dir() && dir.join("README.md").is_file());
        assert!(run(&dir, None, None).is_err(), "never over a folder holding anything");
        run(&root.join("x"), Some("My_Id".into()), Some("A \"quoted\" name".into())).unwrap();
        let read = ta_vfs::mods::read_mod(&root.join("x")).unwrap().unwrap();
        assert_eq!((read.manifest.id.as_str(), read.manifest.name.as_str()), ("my_id", "A \"quoted\" name"));
        assert!(run(&root.join("y"), Some("base".into()), None).is_err(), "a reserved id");
        // The rule the error tells is the rule ids are held to: any script, dots and spaces too,
        // not a folder name some system refuses.
        run(&root.join("z"), Some("作者.mod v2".into()), None).expect("an id any script may write");
        let refused = run(&root.join("w"), Some("con".into()), None).unwrap_err().to_string();
        assert!(refused.contains("1 to 64 characters") && refused.contains("CON") && !refused.contains("letters, digits, - or _"), "{refused}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The example unit is whole as TA Reborn reads it: its definition names the weapon its
    /// weapon file defines, its menu entry puts it on the Arm Kbot Lab, its picture is 64 by 64,
    /// and it borrows the Peewee's model by name, with nothing of TA's in the mod.
    #[test]
    fn the_example_unit_is_whole() {
        let root = scratch("unit");
        let dir = root.join("Starter");
        run(&dir, None, None).unwrap();
        let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap();
        let unit_file = ta_formats::tdf::parse(&read("units/sprinter.fbi"));
        let unit = ta_data::UnitDef::from_tdf(unit_file.section("UNITINFO").unwrap()).unwrap();
        assert_eq!((unit.name.as_str(), unit.display_name.as_str(), unit.side.as_str()), (EXAMPLE_UNIT, "Sprinter", "ARM"));
        assert_eq!(unit.object, "ARMPW", "the Peewee's model, by name");
        assert!(unit.can_move && unit.max_velocity > 1.8 && unit.build_time > 0.0);
        let weapons = ta_formats::tdf::parse(&read("weapons/sprinter.tdf"));
        let weapon = ta_data::WeaponDef::from_tdf(weapons.section("SPRINTER_LASER").expect("the laser the unit names"));
        assert!(weapon.range > 0.0 && weapon.beam_weapon && weapon.look.rgb_color.is_some());
        assert_eq!(unit.weapons[0].as_deref(), Some(weapon.name.as_str()), "the unit carries it");
        let entry = ta_formats::tdf::parse(&read("download/sprinter.tdf"));
        let entry = entry.section("MENUENTRY1").unwrap();
        assert_eq!((entry.get("UNITMENU"), entry.get("UNITNAME"), entry.get("MENU")), (Some("ARMLAB"), Some(EXAMPLE_UNIT), Some("3")));
        let picture = ta_formats::pcx::PcxImage::parse(&std::fs::read(dir.join("unitpics/sprinter.pcx")).unwrap()).unwrap();
        assert_eq!((picture.width, picture.height), (64, 64));
        assert!(!dir.join("objects3d").exists() && !dir.join("scripts").exists(), "TA's model and script are named, not copied");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_id_is_made_from_a_name() {
        assert_eq!(id_of("My Naval Mod 2"), "my-naval-mod-2");
        assert_eq!(id_of("  TA: Escalation!  "), "ta-escalation");
        assert_eq!(id_of("!!!"), "my-mod");
    }
}
