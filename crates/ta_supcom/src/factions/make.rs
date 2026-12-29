//! The factions' mod made whole: every file, in a fixed order, handed to a writer (a folder, an
//! archive, a test), from the player's copy of Forged Alliance. What `ta-tools supcom-units` and
//! the launcher make.

use ta_formats::image::Palette;
use ta_formats::surface::{Finish, Material};

use super::{abilities, anims, effects, emblem, enhance, faction, launch, model, pictures, script, sounds, states, textures, units, work, UNIT_SCALE};
use crate::files::Files;
use crate::scm::{self, Mesh};
use crate::sca;
use crate::unit::{Faction, UnitBlueprint};
use crate::Result;

/// The mod's id and name.
pub const MOD_ID: &str = "supcom-factions";
pub const MOD_NAME: &str = "Supreme Commander factions";
/// The mod's words and tags as its manifest keeps them, in English.
pub const DESCRIPTION: &str = "Supreme Commander: Forged Alliance's factions, their units and buildings, made from your own copy of the game.";
pub const TAGS: [&str; 3] = ["units", "factions", "supreme commander"];
/// The converter's version, the mod's own (its manifest's `version`): a mod made by an older one
/// is offered to be made again. Raised whenever what is made changes (8: buildings' work and
/// upgrade animations; 9: buildings' floats left out where Forged Alliance hides them, on the
/// ground; 10: the paint as large as Forged Alliance paints it, its 1024s kept rather than halved
/// to 512, smaller textures enlarged keeping their edges sharp, the colour maps BC1, the
/// Seraphim's player's colour glowing; 11: factories' ways out, `[EXITS]` from their roll-off
/// points, their yards solid; weapons that unpack before they fire play their unpack animations in
/// their scripts, from their first frames, those that lock their unit's motion holding it still;
/// anti-air, the towers' and the aircraft's, takes aircraft alone, by order too,
/// `OnlyTargetCategory<n>`;
/// 12: the structures' adjacency, `[ADJACENCY]` and
/// `AdjacencySize`, from the buffs of the player's own copy; the engineering stations working round
/// them by themselves, `DefaultMissionType=AssistPatrol`, by their drones' work and reach; and the
/// units Forged Alliance makes only by upgrading made, so that what upgrades into them says so: the
/// tech 3 Kennel, the Hives of tech 2 and 3, the Cybran shield generator's four upgrades;
/// 13: units of a faction's different tiers sharing a name shown with their tiers, "T2 Engineer"
/// (`units::shown_name`), and every wreck by its unit's name, never its id; 14: a name's article
/// giving way to its tier, "T2 Kennel", the mod's words those of whatever factions it holds, and
/// its banner in the launcher's library; 15: each side's emblem in the classic interface, ten
/// frames in TA's palette as Arm's and Core's, `anims/supcomlogos.gaf`, named by the side
/// add-on's `logogaf` and `logo`: `emblem`; 16: TA Reborn's abilities, `factions::abilities`:
/// weapons' minimum ranges and stuns, jamming, stealth fields and remote viewing at their upkeep,
/// the weapon toggles, and the enhancements they made playable: the radar jammer, resource
/// allocation, the regeneration auras, the EMP Burst and the Chrono Dampener; 17: Forged Alliance's
/// own sounds, made from the copy's banks (`sounds`): a sound category a unit, sets, the weapons'
/// and projectiles' keys, the announcer, IMA ADPCM waves in `sounds/supcom/`; 18: the weapons' own
/// looks, Forged Alliance's muzzle flashes, trails and impacts made TA Reborn's particle effects
/// (`effects/supcom_<side>.tdf`), their shots' and beams' true colours and widths, their
/// projectiles' own models where TA Reborn draws them as models, and the structures' adjacency
/// beams: `effects`; 19: shields, `factions::shields`: the shield generators, the units with
/// shields of their own and the Fatboy's, at their upkeep and with their switches, and the
/// commanders' shield enhancements; 20: logistics: the air transports' slots, `TransportSlots`
/// from their attach bones, and the passengers' `TransportClass`; the Personal Teleporter,
/// `CanTeleport` at Forged Alliance's charge; the drones, `[DRONES]`: the Kennel's and the UEF
/// commanders' pods, made as units of their own; and the factories that move, `MobileFactory`
/// with their `BuildPiece`, the carriers air bases; 21: the tactical missiles their launchers do
/// not store, the missile trucks', the cruisers' and the submarines', leave upright (`vlaunch`) and
/// fly in an arc onto their targets (TA Reborn's `trajectoryheight`, `units::lofted`); and every
/// projectile is drawn with the mesh and paint its blueprint names (`effects::projectile_lod`):
/// the Flapjack's missile was the larger mesh left in its folder; and the commanders warp in with
/// their own `CommanderArrival` (the sound key `arrive`), not TA's commander's words; 22: the
/// units that move play their states in their scripts (`states`): the aircraft fold their legs
/// as they take off and unfold them as they land (the Soul Ripper, the transports), an
/// interrupted landing played back; the engineers' arms and the Fatboy's bay open as they build
/// and close after; the mobile shields open with their shields, and what opens once built does
/// (the Continental, the Aluminar); a turn past upright about x read on about x, not as half
/// turns about y and z (the Soul Ripper's legs swung round in their fold); 23: every shot
/// leaves its muzzle as Forged Alliance's does: the missiles off tilted rails and the homing
/// shots out of tubes fixed to the hull the way they point (TA Reborn's `[LAUNCHDIRECTIONS]`,
/// `launch::directions`: the Viper's and the Evensong's rails, the Monkeylord's and the
/// Megalith's tubes, the ships' torpedo tubes), the missile drawn on its rail hidden as it
/// leaves and shown again as the next is loaded (`HideMuzzle`), the recoil after the shot (not
/// before: shots left from down the barrels; a rack's once its last muzzle has fired), a
/// turret's second barrel and the racks slaved to it pitched with it, muzzles judged unpacked
/// (a launcher's raised for its salvo), those still under the ground lifted out for their
/// missiles to leave (a submarine's hatches kept), and the Torrent's tubes held at their pitch;
/// 24: the factories that move build only standing, `BuildStanding` (the Fatboy nothing on the
/// sea bed), and speed by layer and mode: `LandSpeedMultiplier` and `WaterSpeedMultiplier` from
/// the blueprints (the Salem's half on land, the Megalith's quarter more on the sea bed), a
/// toggle's `SpeedMultiplier` from its script (the Usha-Ah's three quarters in its sniper
/// mode); 25: the Fatboy keeps its bay open on its way while a unit waits on it (`StartMoving`
/// no longer shuts it; the engine tells it `StopBuilding` as it sets off only with nothing on it);
/// 26: each turret fires within its arc alone (`FiringArc<n>`, `units::arcs`: the Fatboy's guns
/// each over their own side, a ship's rear turrets astern), those slaved to the body turning their
/// unit as near its front as they say (`SlavedToBody<n>`, `SlavedToBodyArcRange<n>`: the Riptide,
/// the Ythotha, the ships); no weapon hurts its own unit
/// (`noselfdamage`: the bombers caught in their own bombs, the Fatboy in its torpedoes), shots
/// pass through friends as the blueprints say (`collidefriendly=0`: shells no longer burst on the
/// unit beside the gun), and the amphibious units' torpedoes wait for the water (`firesfromland=0`:
/// the Fatboy's fired into the ground beside it on dry land); 27: the far models painted as Forged
/// Alliance paints them, with their own level's paint at its own size (laid out for its own small
/// textures: the Triad far off was a dark square on the near paint), files named without a folder
/// read in the blueprint's own; 28: the builders work only on what they have a clear line to
/// over the ground (`BuildLineOfSight`: the Commander had built through The Pass's ridge); 29: the
/// materials' finishes (the Seraphim's player's colour a play of light on black chrome, the CZAR's
/// lights running), the Cybran's paint a warm black.
pub const VERSION: u32 = 29;

/// What [`make`]'s watch is told it makes once the units are made: their sounds.
pub const SOUNDS: &str = "sounds";

/// What was made.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub units: usize,
    pub files: usize,
    pub bytes: u64,
    /// Units left out, and why.
    pub skipped: Vec<(String, String)>,
    /// The sound files made (none without the copy's `sounds` folder).
    pub sounds: usize,
    /// Stopped before every unit was made (the watch said so): the files written are no whole mod.
    pub stopped: bool,
}

/// The mod's manifest: it needs a TA Reborn as new as the one that made it, `reborn` (models with
/// surfaces of their own, side add-ons).
pub fn manifest(reborn: &str) -> String {
    let tags: Vec<String> = TAGS.iter().map(|t| format!("\"{t}\"")).collect();
    format!(
        "id = \"{MOD_ID}\"\nname = \"{MOD_NAME}\"\nversion = \"{VERSION}\"\nrequires_reborn = \"{reborn}\"\ndescription = \"{DESCRIPTION}\"\ntags = [{}]\n",
        tags.join(", ")
    )
}

/// Makes the mod of `units` (the playable ones of the player's copy), for TA Reborn `reborn` and
/// newer, writing each file through `write` (a path in the mod, its bytes), in a fixed order: the
/// same bytes on every computer. (Its banner too, the launcher's picture of it, where the copy
/// has the pictures it is made of: [`crate::banner::factions`]; the sides' emblems in the
/// classic interface in `palette`, TA's own, read from the player's copy of TA: none without it,
/// the sides keeping TA's plain square; and Forged Alliance's sounds, from the copy's `sounds`
/// folder: none without it, the units keeping TA's of their kinds.) `watch` is told before each
/// unit how many are made and the unit's id (and once more as the sounds are made, [`SOUNDS`]):
/// false from it stops the making there ([`Made::stopped`]).
pub fn make(files: &Files, units: &[UnitBlueprint], palette: Option<&Palette>, sounds: Option<&std::path::Path>, reborn: &str, write: &mut dyn FnMut(&str, &[u8]) -> Result<()>, watch: &mut dyn FnMut(usize, &str) -> bool) -> Result<Made> {
    let mut made = Made::default();
    let mut put = |path: &str, bytes: &[u8], made: &mut Made| -> Result<()> {
        made.files += 1;
        made.bytes += bytes.len() as u64;
        write(path, bytes)
    };
    // The banner the launcher shows the mod by (the emblems of the factions made), where the copy
    // has the pictures it is made of; the manifest naming it then.
    let sides: Vec<&str> = Faction::PLAYABLE.iter().filter(|f| units.iter().any(|u| u.faction == **f)).map(units::side).collect();
    let banner = crate::banner::factions(files, &sides);
    let mut text = manifest(reborn);
    if banner.is_some() {
        text.push_str(&crate::banner::manifest_lines());
    }
    put("mod.toml", text.as_bytes(), &mut made)?;
    if let Some(banner) = &banner {
        put(crate::banner::PATH, banner, &mut made)?;
    }
    // How each weapon looks (Forged Alliance's effects made TA Reborn's), the units made with it.
    let fx = effects::make(files, units)?;
    let dressed: Vec<UnitBlueprint> = units.iter().map(|u| fx.dressed(u)).collect();
    let units = &dressed[..];
    // The copy's sound banks (where they read: otherwise the units keep TA's sounds).
    let banks = match sounds.map(sounds::Banks::read) {
        Some(Ok(banks)) => Some(banks),
        Some(Err(e)) => {
            log::warn!("Forged Alliance's sounds left out: {e}");
            None
        }
        None => None,
    };
    let mut plan = sounds::Plan::default();
    // What each structure gives the structures beside it, as the player's copy has it.
    let adjacency = crate::adjacency::read(files)?;
    let adjacency_categories = adjacency.categories();
    // (Each unit made, with the footprint its model was given: its wreck lies on as much.)
    let mut done: Vec<std::borrow::Cow<UnitBlueprint>> = Vec::new();
    for (i, u) in units.iter().enumerate() {
        if !watch(i, &u.id) {
            made.stopped = true;
            made.units = done.len();
            return Ok(made);
        }
        // (What it upgrades into in place, and the units its enhancements add: of its faction,
        // among those made. An enhancement's picture where the game has it.)
        let faction: Vec<&UnitBlueprint> = units.iter().filter(|o| o.faction == u.faction).collect();
        let own = units::weapons(u);
        let extra_weapons = enhance::extra_weapons(u, &own);
        let (mut list, _) = enhance::enhancements(u, &faction, &own, &extra_weapons);
        let mut icons: Vec<(String, Vec<u8>)> = Vec::new();
        for e in &mut list {
            let icon = match &e.icon {
                Some(path) => files.read(path)?,
                None => None,
            };
            match icon.and_then(|bytes| pictures::picture(&bytes, None).ok()) {
                Some(picture) => icons.push((format!("unitpics/{}.pcx", enhance::picture_name(u, e)), picture)),
                None => e.icon = None,
            }
        }
        // Its sounds: its own category, its weapons' keys, what its weapons play as they unpack.
        let mut unpack_sounds: std::collections::BTreeMap<String, (Option<String>, Option<String>)> = Default::default();
        let sound_category = banks.as_ref().and_then(|banks| {
            for w in u.weapons.iter().filter(|w| w.unpack.is_some()) {
                unpack_sounds.insert(units::weapon_name(u, w), plan.unpacking(banks, u, w));
            }
            plan.unit(banks, u, units::ta_sound_category(u, &own))
        });
        let extra = units::Extra {
            upgrades_to: faction::upgrade_of(u, &faction).map(|t| t.id.as_str()),
            enhancements: enhance::section(u, &list),
            weapons: extra_weapons.clone(),
            exits: Vec::new(),
            adjacency: u.adjacency.as_deref().map_or(&[][..], |table| adjacency.of(table)),
            adjacency_categories: Some(&adjacency_categories),
            name: units::shown_name(u, &faction),
            // (Its weapon toggle is found with its model's footprint: `unit`; an air transport's
            // slots with its mesh.)
            toggle: None,
            sound_category,
            look: fx.unit_keys(u),
            transport_slots: Vec::new(),
            // (Its muzzles' ways and its weapons' arcs with its mesh too.)
            launch_directions: Vec::new(),
            arcs: Vec::new(),
        };
        let shown: Vec<Vec<String>> = list.iter().map(|e| enhance::shown_bones(u, e)).collect();
        match unit(files, u, &extra, &extra_weapons, shown, &unpack_sounds, &mut |path, bytes| put(path, bytes, &mut made))? {
            Ok(footprint) => {
                for (path, picture) in &icons {
                    put(path, picture, &mut made)?;
                }
                done.push(match footprint {
                    None => std::borrow::Cow::Borrowed(u),
                    Some(footprint) => std::borrow::Cow::Owned(UnitBlueprint { footprint: Some(footprint), ..u.clone() }),
                });
            }
            Err(why) => made.skipped.push((u.id.clone(), why)),
        }
    }
    made.units = done.len();
    // The factions' files.
    let factions: Vec<(Faction, Vec<&UnitBlueprint>)> = Faction::PLAYABLE.into_iter().map(|f| {
        let theirs = done.iter().map(|u| u.as_ref()).filter(|u| u.faction == f).collect();
        (f, theirs)
    }).filter(|(_, u): &(Faction, Vec<&UnitBlueprint>)| !u.is_empty()).collect();
    put("gamedata/sidedata_supcom.tdf", faction::side_add_on(&factions).as_bytes(), &mut made)?;
    // (The sides' emblems, where TA's palette was given and the copy has them.)
    if let Some(palette) = palette {
        let sides: Vec<&str> = faction::sides(&factions).map(|(f, _)| units::side(f)).collect();
        if let Some(gaf) = emblem::gaf(files, &sides, palette)? {
            put(&emblem::path(), &gaf, &mut made)?;
        }
    }
    for (f, theirs) in &factions {
        let name = units::side(f).to_ascii_lowercase();
        put(&format!("download/supcom_{name}.tdf"), faction::menus(theirs).as_bytes(), &mut made)?;
        put(&format!("features/corpses/supcom_{name}.tdf"), faction::wrecks(theirs).as_bytes(), &mut made)?;
        put(&format!("weapons/supcom_{name}.tdf"), faction::weapons(theirs, &plan.weapons).as_bytes(), &mut made)?;
    }
    // The sounds: the sound add-on (the units' categories, the sides' announcer, the sets) and the
    // waves.
    if let Some(banks) = &banks {
        if !watch(made.units, SOUNDS) {
            made.stopped = true;
            return Ok(made);
        }
        plan.commander_alert(banks, files)?;
        let sides: Vec<&str> = factions.iter().map(|(f, _)| units::side(f)).collect();
        put(sounds::TABLE, plan.table(&sides).as_bytes(), &mut made)?;
        let mut count = 0;
        plan.write(banks, 64, &mut |path, bytes| {
            count += 1;
            put(path, bytes, &mut made)
        })?;
        made.sounds = count;
    }
    // The factions' effects, and their projectiles' own models.
    for (path, text) in &fx.files {
        put(path, text.as_bytes(), &mut made)?;
    }
    for path in &fx.models {
        let shot = units.iter().flat_map(|u| &u.weapons).find_map(|w| w.shot.as_ref().filter(|s| s.path == *path));
        if let Some(shot) = shot
            && let Some(model) = effects::projectile_model(files, path, shot)?
        {
            for (p, bytes) in &model {
                put(p, bytes, &mut made)?;
            }
        }
    }
    Ok(made)
}

/// What a unit's files are made from, read whole before any is written: a unit whose files do
/// not read is left out with nothing of it written.
struct Read {
    mesh: Mesh,
    paint: [Option<Vec<u8>>; 3],
    far: Option<Mesh>,
    /// The far level's own paint, as `paint`: none where it has no far mesh, or where it names the
    /// near colour map (it is painted with the near paint then).
    far_paint: Option<[Option<Vec<u8>>; 3]>,
    walk: Option<sca::Animation>,
    deaths: Vec<sca::Animation>,
    /// What it plays as it works ([`work::clips`]): those the game has.
    work: Vec<(work::Source, sca::Animation)>,
    /// What its weapons that unpack play (`WeaponUnpackAnimation`), by the game's path: those the
    /// game has.
    unpacks: Vec<(String, sca::Animation)>,
    /// What it plays as it takes off and lands, builds, raises its shield and once it is built,
    /// where it moves ([`states::wanted`]), by the game's path: those the game has.
    states: Vec<(String, sca::Animation)>,
    icon: Option<Vec<u8>>,
    frame: Option<Vec<u8>>,
}

/// Reads what the unit's files are made from (what it plays as it works with the upgrade's where
/// it `upgrades` in place): `Err(why)` when one does not read (a file the archive cannot give, a
/// mesh that is no mesh).
fn read(files: &Files, u: &UnitBlueprint, upgrades: bool) -> std::result::Result<Read, String> {
    let get = |path: &str| files.read(path).map_err(|e| format!("{path}: {e}"));
    let Some(lod0) = u.display.lods.first() else { return Err("no mesh".into()) };
    let Some(bytes) = get(&lod0.mesh)? else { return Err(format!("no {}", lod0.mesh)) };
    let mesh = scm::parse(&bytes).map_err(|e| format!("{}: {e}", lod0.mesh))?;
    let paint = [get(&lod0.albedo)?, get(&lod0.specular)?, get(&lod0.normals)?];
    // (A far mesh that is no mesh is only left out: the near one draws far off too.)
    let far = match u.display.lods.get(1) {
        Some(lod1) => get(&lod1.mesh)?.and_then(|b| scm::parse(&b).ok()),
        None => None,
    };
    let far_paint = match u.display.lods.get(1) {
        Some(lod1) if far.is_some() && lod1.albedo != lod0.albedo => Some([get(&lod1.albedo)?, get(&lod1.specular)?, get(&lod1.normals)?]),
        _ => None,
    };
    let animation = |path: &str| -> std::result::Result<Option<sca::Animation>, String> { Ok(get(path)?.and_then(|b| sca::parse(&b).ok())) };
    let walk = match &u.display.walk {
        Some((path, _)) => animation(path)?,
        None => None,
    };
    let mut deaths = Vec::new();
    for path in &u.display.deaths {
        deaths.extend(animation(path)?);
    }
    // (One the game has not, or that does not read, is no clip: some are named and missing.)
    let mut work = Vec::new();
    for source in work::clips(u, upgrades) {
        if let Some(a) = animation(&source.path)? {
            work.push((source, a));
        }
    }
    let mut unpacks: Vec<(String, sca::Animation)> = Vec::new();
    for path in u.weapons.iter().filter_map(|w| w.unpack.as_ref()?.animation.clone()) {
        if !unpacks.iter().any(|(p, _)| *p == path)
            && let Some(a) = animation(&path)?
        {
            unpacks.push((path, a));
        }
    }
    let mut states = Vec::new();
    for path in states::wanted(u).paths() {
        if let Some(a) = animation(&path)? {
            states.push((path, a));
        }
    }
    let icon = get(&pictures::icon_path(u))?;
    let frame = match pictures::frame_path(u) {
        Some(p) => get(&p)?,
        None => None,
    };
    Ok(Read { mesh, paint, far, far_paint, walk, deaths, work, unpacks, states, icon, frame })
}

/// A level of detail's paint, its material named `name` and its files
/// `textures/supcom/<name>_<kind>.dds`, from its colour, specular and normal maps as the game has
/// them (`sources`) and its `shader`: each texture made the surface's (as large as Forged Alliance
/// paints it: the near level's 512 to 1024 texels a side, a far level's its own side,
/// `as_painted`), or a plain one where it has none; the colour map as bright as Forged Alliance
/// lights it (by its shader); the Seraphim's team colour moved from their albedo's alpha into the
/// specular map's; the colour map then BC1 (its alpha not drawn: half the bytes), but where its
/// alpha cuts out its lights; and its finish. `Err` where the team colour cannot be moved.
fn level_paint(name: &str, sources: &[Option<Vec<u8>>; 3], shader: &str, as_painted: bool) -> Result<(Material, Vec<(String, Vec<u8>)>)> {
    let (texture, plain): (fn(&[u8]) -> Result<Vec<u8>>, fn([u8; 4]) -> Vec<u8>) =
        if as_painted { (textures::texture_as_painted, textures::plain_as_painted) } else { (textures::texture, textures::plain) };
    let mut paint: Vec<(String, Vec<u8>)> = Vec::new();
    for ((kind, stand_in), source) in [("albedo", textures::PLAIN_ALBEDO), ("specteam", textures::PLAIN_SPECULAR), ("normals", textures::PLAIN_NORMALS)].into_iter().zip(sources) {
        let bytes = match source {
            Some(b) => texture(b).unwrap_or_else(|_| plain(stand_in)),
            None => plain(stand_in),
        };
        let bytes = if kind == "albedo" && source.is_some() { textures::brightened(&bytes, textures::paint_gain(shader)) } else { bytes };
        paint.push((format!("textures/supcom/{name}_{kind}.dds"), bytes));
    }
    let finish = textures::finish(shader);
    if finish == Finish::Lustre {
        paint[1].1 = textures::team_from_alpha(&paint[1].1, &paint[0].1)?;
    }
    let material = Material { name: name.to_string(), albedo: paint[0].0.clone(), specular: paint[1].0.clone(), normals: paint[2].0.clone(), mean: textures::mean(&paint[0].1), finish };
    if finish != Finish::Energy {
        paint[0].1 = textures::opaque(&paint[0].1);
    }
    Ok((material, paint))
}

/// One unit's files: its model with its surface and its model for far off, its paint, its build
/// picture, its unit file and its script; the footprint (ogrids) its model was given where it is
/// not its blueprint's (`units::fitted_footprint`). `Err(why)` (inside the Ok) when it is left
/// out: what it is made of does not read, or its model cannot be written (nothing of it written
/// then).
fn unit(files: &Files, u: &UnitBlueprint, extra: &units::Extra, extra_weapons: &[&crate::unit::WeaponBlueprint], shown: Vec<Vec<String>>, unpack_sounds: &std::collections::BTreeMap<String, (Option<String>, Option<String>)>, put: &mut dyn FnMut(&str, &[u8]) -> Result<()>) -> Result<std::result::Result<Option<[f64; 2]>, String>> {
    let read = match read(files, u, extra.upgrades_to.is_some()) {
        Ok(r) => r,
        Err(why) => return Ok(Err(why)),
    };
    let lod0 = &u.display.lods[0];
    let mesh = &read.mesh;
    // Forged Alliance hides a building's floats (its `Floatation` bones) where it stands on land,
    // and shows them where it floats. TA Reborn stands every building but a floater (on the water
    // alone, `Floater`) on the ground, on land or on the sea bed: its floats are left out of its
    // model, and so of its wreck, its unit's own model at rest (drawn, they were dark slabs under
    // the wrecks of the air factories, the radars, the anti-air and others, 29 buildings), and of
    // what of it stands on the ground.
    let floats = if u.motion == crate::unit::Motion::None && !(u.layers.water && !u.layers.land) { model::floats(mesh) } else { Vec::new() };
    // A building's footprint covers what of its model stands on the ground.
    let footprint = units::fitted_footprint(u, model::ground_extent_leaving_out(mesh, u.display.uniform_scale, &floats));
    let fitted = footprint.map(|f| UnitBlueprint { footprint: Some(f), ..u.clone() });
    let u = fitted.as_ref().unwrap_or(u);
    let name = u.id.to_ascii_lowercase();
    let (material, paint) = match level_paint(&name, &read.paint, &lod0.shader, false) {
        Ok(made) => made,
        Err(e) => return Ok(Err(format!("{}: {e}", lod0.specular))),
    };
    let mut near = match model::convert_leaving_out(mesh, u.display.uniform_scale, material.clone(), &floats) {
        Ok(m) => m,
        Err(why) => return Ok(Err(format!("{}: {why}", lod0.mesh))),
    };
    // Far off, its second level of detail, painted as Forged Alliance paints it: with that level's
    // own paint (nearly every unit's, laid out for its own small textures: the Triad's on the near
    // paint was a dark square), or the near paint where it names the near colour map. One without
    // a colour map of its own, or that cannot be written, is left out: the near model draws far
    // off too.
    let far = read.far.as_ref().and_then(|far_mesh| {
        let (far_material, far_paint) = match &read.far_paint {
            None => (material.clone(), Vec::new()),
            Some(sources) if sources[0].is_some() => {
                let shader = u.display.lods.get(1).map(|l| l.shader.as_str()).filter(|s| !s.is_empty()).unwrap_or(&lod0.shader);
                level_paint(&format!("{name}_lod1"), sources, shader, true).ok()?
            }
            Some(_) => return None,
        };
        let model = model::convert_onto_leaving_out(far_mesh, mesh, &near, u.display.uniform_scale, far_material, &floats).ok()?;
        Some((model, far_paint))
    });
    for (path, bytes) in &paint {
        put(path, bytes)?;
    }
    if let Some((far, far_paint)) = far {
        for (path, bytes) in &far_paint {
            put(path, bytes)?;
        }
        let far_name = format!("{name}_lod1");
        put(&format!("objects3d/{far_name}.3do"), &far.model.to_bytes())?;
        put(&format!("objects3d/{far_name}.surface"), &far.surface.to_bytes())?;
        near.surface.far = far_name;
    }
    put(&format!("objects3d/{name}.3do"), &near.model.to_bytes())?;
    put(&format!("objects3d/{name}.surface"), &near.surface.to_bytes())?;
    // Its walk, its deaths and what it plays as it works (the far model has the same pieces: they
    // play on it as well); a clip turning what a weapon aims is not made (`work::turns_an_aim`).
    let at_work: Vec<anims::Work> = read.work.iter().map(|(s, a)| anims::Work { name: s.name, animation: a, rate: s.rate, cycle: s.cycle }).collect();
    let mut clips = anims::anims(mesh, &near.bones, u.display.uniform_scale * UNIT_SCALE, read.walk.as_ref(), &read.deaths, &at_work);
    clips.clips.retain(|c| !(matches!(c.name.as_str(), ta_formats::anims::ACTIVE | ta_formats::anims::OPEN) && work::turns_an_aim(u, mesh, &near.bones, c)));
    if !clips.clips.is_empty() {
        put(&format!("objects3d/{name}.anims"), &clips.to_bytes())?;
    }
    // Its build picture.
    if let Some(icon) = &read.icon
        && let Ok(picture) = pictures::picture(icon, read.frame.as_deref())
    {
        put(&format!("unitpics/{name}.pcx"), &picture)?;
    }
    // Its unit file and its script (a factory's ways out from its model: `units::exits`; its weapon
    // toggle's slots after its own and its enhancements', `abilities::toggle`; which way its
    // muzzles send their shots off, `launch::directions`, from its weapons as they fire).
    let weapons = units::weapons(u);
    let toggle = abilities::toggle(u, &weapons, extra_weapons);
    let builds = units::builds(u);
    let pieces: Vec<String> = near.model.pieces.iter().map(|p| p.name.clone()).collect();
    let mut motions = work::motions(u, mesh, &pieces, u.display.uniform_scale * UNIT_SCALE);
    // (Its own weapons, then those its enhancements switch on, in the slots after them, then its
    // weapon toggle's.)
    let slots: Vec<&crate::unit::WeaponBlueprint> =
        weapons.slots.iter().copied().chain(extra_weapons.iter().copied()).chain(abilities::toggle_weapons(toggle.as_ref())).take(units::MAX_WEAPONS).collect();
    // What it plays as it takes off and lands, builds, raises its shield and once it is built,
    // where it moves (`states`: played by its script).
    let states = states::states(&states::wanted(u), mesh, &near.bones, u.display.uniform_scale * UNIT_SCALE, &read.states);
    // (A part they move is theirs, not spun or slid as well.)
    let stated = states.pieces();
    motions.spins.retain(|s| !stated.contains(&s.piece));
    motions.slides.retain(|s| !stated.contains(&s.piece));
    // What those that unpack before they fire play: their animations as keys of the model's
    // pieces (`script::Unpacking`), but for the parts its own clips move as it works (they would
    // be moved twice: the Aeon silo's arm, held open by its opening and in its launch sequence),
    // and those its states move.
    let worked: Vec<u32> =
        clips.clips.iter().filter(|c| matches!(c.name.as_str(), ta_formats::anims::ACTIVE | ta_formats::anims::OPEN)).flat_map(|c| c.pieces.iter().copied()).chain(states.pieces()).collect();
    let unpacks: Vec<Option<script::Unpacking>> = slots
        .iter()
        .map(|w| {
            let up = unpacking(w, &read.unpacks, mesh, &near.bones, u.display.uniform_scale * UNIT_SCALE).and_then(|up| up.leaving_out(&worked))?;
            let sounds = unpack_sounds.get(&units::weapon_name(u, w)).cloned().unwrap_or_default();
            Some(script::Unpacking { sounds, ..up })
        })
        .collect();
    let posed: Vec<Option<&[anims::Pose]>> = unpacks.iter().map(|up| up.as_ref().map(|up| up.posed.as_slice())).collect();
    let extra = units::Extra {
        exits: units::exits(u, mesh, &floats),
        toggle: toggle.clone(),
        transport_slots: units::transport_slots(mesh),
        launch_directions: launch::directions(mesh, &pieces, &slots, &posed, u.motion == crate::unit::Motion::Air),
        arcs: units::arcs(u, mesh, &pieces, &slots),
        ..extra.clone()
    };
    put(&format!("units/{name}.fbi"), units::unit_file(u, &weapons, units::transport(mesh), &extra).as_bytes())?;
    let plan = script::Plan {
        unit: u,
        mesh,
        pieces,
        weapons: slots,
        factory: builds == units::Builds::Factory,
        // (An air staging platform's repair work sprays as a builder's does.)
        builder: builds != units::Builds::No || u.is("AIRSTAGINGPLATFORM"),
        pixels: u.display.uniform_scale * UNIT_SCALE,
        enhancements: shown,
        motions,
        switched: units::activated_when_built(u),
        unpacks,
        states,
    };
    put(&format!("scripts/{name}.cob"), &script::script(&plan).to_bytes())?;
    Ok(Ok(footprint))
}

/// What weapon `w` plays to unpack before it fires, where it unpacks and the game has its
/// animation (`animations`, by path) and that moves a piece of the model (`pieces`: each piece's
/// bone; mesh units `pixels` pixels): its animation as keys of the pieces, at its rate.
pub fn unpacking(w: &crate::unit::WeaponBlueprint, animations: &[(String, sca::Animation)], mesh: &Mesh, pieces: &[usize], pixels: f64) -> Option<script::Unpacking> {
    let u = w.unpack.as_ref()?;
    let path = u.animation.as_ref()?;
    let (_, animation) = animations.iter().find(|(p, _)| p == path)?;
    let clips = anims::anims(mesh, pieces, pixels, None, &[], &[anims::Work { name: "unpack", animation, rate: u.rate, cycle: false }]);
    let clip = clips.clips.into_iter().find(|c| c.name == "unpack")?;
    Some(script::Unpacking { clip, repack_ms: (u.repack * 1000.0).round() as i32, locks_motion: u.locks_motion, after_launch: w.counted, sounds: (None, None), posed: anims::posed(mesh, Some(animation)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// A blueprint of the test faction's: `cats` its categories, the rest its sections (its own
    /// `General` and `Display`, where it gives them: a table holds a key once, the first read).
    fn blueprint(cats: &str, rest: &str) -> String {
        let general = if rest.contains("General =") { "" } else { "General = { FactionName = 'UEF' }, " };
        let display = if rest.contains("Display =") { "" } else { "Display = { UniformScale = 0.05 }, " };
        format!("UnitBlueprint {{ Categories = {{ 'PRODUCTSC1', 'UEF', {cats} }}, {general}{display}{rest} }}")
    }

    /// A gun on the test tank's turret, firing `projectile`.
    fn gun(label: &str, extra: &str, projectile: &str) -> String {
        format!(
            "{{ Label = '{label}', WeaponCategory = 'Direct Fire', Damage = 100, MaxRadius = 22, RateOfFire = 1.5, MuzzleVelocity = 30, MuzzleSalvoDelay = 0, MuzzleSalvoSize = 1, \
             RackBones = {{ {{ RackBone = 'Turret_Barrel', MuzzleBones = {{ 'Turret_Barrel', 'Exhaust' }} }} }}, Turreted = true, TurretBoneYaw = 'Turret', TurretBonePitch = 'Turret_Barrel', \
             TurretYawSpeed = 90, TurretPitchSpeed = 45, ProjectileId = '{projectile}', FireTargetLayerCapsTable = {{ Land = 'Land|Water' }}, {extra} }}"
        )
    }

    /// A small faction in an archive of the game's own: a commander (its missile switched off as
    /// it is made), a factory and the one its upgrade makes, an engineer, a tank whose shells split,
    /// a silo storing strategic missiles and an anti-nuke, each drawn with the test tank's mesh,
    /// with the projectiles they fire and the scripts saying what they switch off and split into.
    fn archive() -> Vec<u8> {
        let mesh = crate::scm::tests::tank();
        let units: Vec<(&str, String)> = vec![
            ("UEL0001", blueprint("'COMMAND', 'MOBILE', 'LAND'", &format!(
                "Defense = {{ MaxHealth = 12000, RegenRate = 10 }}, Economy = {{ BuildCostMass = 18000, BuildCostEnergy = 5000000, BuildTime = 6000000, BuildRate = 10, BuildableCategory = {{ 'BUILTBYCOMMANDER UEF' }}, \
                   TeleportEnergyMod = 0.03, TeleportMassMod = 0, TeleportTimeMod = 0.0001 }}, \
                 General = {{ FactionName = 'UEF', BuildBones = {{ YawBone = 'Turret', BuildEffectBones = {{ 'Turret_Barrel' }} }} }}, Intel = {{ VisionRadius = 26, SonarRadius = 60 }}, \
                 Physics = {{ MotionType = 'RULEUMT_Amphibious', MaxSpeed = 1.7, TurnRate = 90 }}, Audio = {{ CommanderArrival = Sound {{ Bank = 'UELWeapon', Cue = 'Gun' }} }}, \
                 Weapon = {{ {}, {{ Label = 'Missile', WeaponCategory = 'Missile', Damage = 3000, MaxRadius = 60, RateOfFire = 1, CountedProjectile = true, ProjectileId = '/projectiles/Tactical/Tactical_proj.bp' }} }}, \
                 Enhancements = {{ Slots = {{ Back = {{ name = 'Back' }} }}, \
                   AdvancedEngineering = {{ BuildCostMass = 720, BuildCostEnergy = 18000, BuildTime = 900, BuildableCategoryAdds = 'BUILTBYTIER2COMMANDER UEF', Name = '<LOC e_1>Tech 2 Engineering Suite', NewBuildRate = 30, NewHealth = 3000, NewRegenRate = 20, Slot = 'LCH', Icon = 'aes' }}, \
                   AdvancedEngineeringRemove = {{ BuildCostMass = 1, Slot = 'LCH', Prerequisite = 'AdvancedEngineering' }}, \
                   HeavyAntiMatterCannon = {{ BuildCostMass = 800, BuildCostEnergy = 24000, BuildTime = 800, Name = 'Zephyr Amplifier', NewMaxRadius = 30, ZephyrDamageMod = 100, Slot = 'RCH', ShowBones = {{ 'Turret_Barrel' }} }}, \
                   Missile = {{ BuildCostMass = 1000, BuildCostEnergy = 50000, BuildTime = 1000, Name = 'Tactical Missile Launcher', Slot = 'Back' }}, \
                   Teleporter = {{ BuildCostMass = 15000, BuildCostEnergy = 1500000, BuildTime = 3000, Name = 'Personal Teleporter', Slot = 'Back' }}, \
                   LeftPod = {{ BuildCostMass = 120, BuildCostEnergy = 2400, BuildTime = 400, Name = 'Shoulder Drone', Slot = 'Back', UpgradeEffectBones = {{ 'Turret' }} }}, \
                   Shield = {{ BuildCostMass = 1500, BuildCostEnergy = 112500, BuildTime = 1500, Name = 'Personal Shield Generator', ShieldMaxHealth = 24000, Slot = 'Back' }} }}",
                gun("RightZephyr", "", "/projectiles/Shell/Shell_proj.bp")
            ))),
            ("UEB0101", blueprint("'STRUCTURE', 'FACTORY', 'LAND', 'TECH1', 'SIZE16', 'BUILTBYCOMMANDER', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 240, BuildCostEnergy = 2100, BuildTime = 300, BuildRate = 20, BuildableCategory = { 'BUILTBYTIER1FACTORY UEF MOBILE', 'BUILTBYTIER1FACTORY UEF STRUCTURE LAND' } }, \
                 General = { FactionName = 'UEF', UpgradesTo = 'ueb0201' }, Footprint = { SizeX = 4, SizeZ = 4 }, Display = { UniformScale = 0.05, BuildAttachBone = 'Turret' }, \
                 Physics = { MotionType = 'RULEUMT_None', RollOffPoints = { { UnitSpin = 90, X = 3, Y = 0, Z = 0 }, { UnitSpin = -90, X = -3, Y = 0, Z = 0 } } }")),
            ("UEB0201", blueprint("'STRUCTURE', 'FACTORY', 'LAND', 'TECH2', 'BUILTBYTIER1FACTORY'",
                "Economy = { BuildCostMass = 1040, BuildCostEnergy = 12000, BuildTime = 2400, BuildRate = 40, BuildableCategory = { 'BUILTBYTIER2FACTORY UEF MOBILE' } }, \
                 General = { FactionName = 'UEF', UpgradesFrom = 'ueb0101' }, Footprint = { SizeX = 4, SizeZ = 4 }")),
            ("UEB0104", blueprint("'STRUCTURE', 'TECH2', 'BUILTBYTIER2COMMANDER'", "Economy = { BuildCostMass = 300, BuildCostEnergy = 3000, BuildTime = 600 }")),
            ("UEL0105", blueprint("'MOBILE', 'LAND', 'TECH1', 'ENGINEER', 'BUILTBYTIER1FACTORY', 'BUILTBYTIER2FACTORY'",
                "Economy = { BuildCostMass = 52, BuildCostEnergy = 260, BuildTime = 260, BuildRate = 5, BuildableCategory = { 'BUILTBYTIER1ENGINEER UEF' } }, \
                 Physics = { MotionType = 'RULEUMT_Land', MaxSpeed = 1.9, TurnRate = 120 }, Display = { UniformScale = 0.05, Mesh = { LODs = { { ShaderName = 'Seraphim' } } } }")),
            ("UEL0201", blueprint("'MOBILE', 'LAND', 'TECH1', 'DIRECTFIRE', 'BUILTBYTIER1FACTORY', 'BUILTBYTIER2FACTORY'", &format!(
                "Defense = {{ MaxHealth = 300 }}, Economy = {{ BuildCostMass = 56, BuildCostEnergy = 266, BuildTime = 280 }}, Physics = {{ MotionType = 'RULEUMT_Land', MaxSpeed = 3.4, TurnRate = 90 }}, \
                 Audio = {{ UISelection = Sound {{ Bank = 'UELWeapon', Cue = 'Late' }}, StartMove = Sound {{ Bank = 'UELWeapon', Cue = 'Gun' }}, AmbientMove = Sound {{ Bank = 'UELWeapon', Cue = 'Engine' }}, \
                   Destroyed = Sound {{ Bank = 'UELWeapon', Cue = 'Layered' }}, StopMove = Sound {{ Bank = 'NoBank', Cue = 'Nothing' }}, DoneBeingBuilt = Sound {{ Bank = 'UELWeapon', Cue = 'Engine' }} }}, \
                 Weapon = {{ {} }}",
                gun("MainGun", "DoTPulses = 3, DoTTime = 1, Audio = { Fire = Sound { Bank = 'UELWeapon', Cue = 'Gun' }, BarrelLoop = Sound { Bank = 'UELWeapon', Cue = 'Engine' } }", "/projectiles/Frag/Frag_proj.bp")
            ))),
            ("UEB2305", blueprint("'STRUCTURE', 'TECH1', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 15000, BuildCostEnergy = 210000, BuildTime = 9000, BuildRate = 1080 }, Audio = { NuclearLaunchDetected = Sound { Bank = 'XGG', Cue = 'Alarm' } }, \
                 Weapon = { { Label = 'NukeMissiles', WeaponCategory = 'Missile', Damage = 0, MaxRadius = 20000, RateOfFire = 1, CountedProjectile = true, ManualFire = 1, \
                   NukeInnerRingDamage = 70000, NukeInnerRingRadius = 30, NukeOuterRingDamage = 500, NukeOuterRingRadius = 40, ProjectileId = '/projectiles/Nuke/Nuke_proj.bp' } }")),
            ("UEB4302", blueprint("'STRUCTURE', 'TECH1', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 1500, BuildCostEnergy = 100000, BuildTime = 9000, BuildRate = 1080 }, \
                 Weapon = { { Label = 'AntiNuke', WeaponCategory = 'Defense', Damage = 30, MaxRadius = 90, RateOfFire = 0.6, CountedProjectile = true, \
                   TargetRestrictOnlyAllow = 'STRATEGIC MISSILE', ProjectileId = '/projectiles/AntiNuke/AntiNuke_proj.bp' } }")),
            // An extractor pumping as it works and turning into the next as it upgrades, that next,
            // a generator whose turret spins once it is built, and a radar whose turret spins
            // while it watches.
            ("UEB1103", blueprint("'STRUCTURE', 'MASSEXTRACTION', 'TECH1', 'SIZE4', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 50, BuildCostEnergy = 360, BuildTime = 60, BuildRate = 10, MaintenanceConsumptionPerSecondEnergy = 2, ProductionPerSecondMass = 2 }, \
                 General = { FactionName = 'UEF', UpgradesTo = 'ueb1202' }, Display = { UniformScale = 0.05, AnimationOpen = '/units/UEB1103/UEB1103_pump.sca', AnimationUpgrade = '/units/UEB1103/UEB1103_up.sca' }")),
            ("UEB1202", blueprint("'STRUCTURE', 'MASSEXTRACTION', 'TECH2', 'BUILTBYTIER2ENGINEER'",
                "Economy = { BuildCostMass = 900, BuildCostEnergy = 5400, BuildTime = 900, MaintenanceConsumptionPerSecondEnergy = 9, ProductionPerSecondMass = 6 }, \
                 General = { FactionName = 'UEF', UpgradesFrom = 'ueb1103' }")),
            ("UEB1101", blueprint("'STRUCTURE', 'ENERGYPRODUCTION', 'TECH1', 'SIZE4', 'BUILTBYTIER1ENGINEER'",
                "Adjacency = 'GeneratorBuffs', Economy = { BuildCostMass = 75, BuildCostEnergy = 750, BuildTime = 125, ProductionPerSecondEnergy = 20 }")),
            ("UEB3101", blueprint("'STRUCTURE', 'RADAR', 'INTELLIGENCE', 'TECH1', 'SIZE4', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 60, BuildCostEnergy = 600, BuildTime = 120, MaintenanceConsumptionPerSecondEnergy = 20 }, Intel = { RadarRadius = 115, VisionRadius = 20 }")),
            ("UEL0111", blueprint("'MOBILE', 'LAND', 'TECH2', 'INDIRECTFIRE', 'BUILTBYTIER1FACTORY'",
                "Economy = { BuildCostMass = 200, BuildCostEnergy = 1500, BuildTime = 1000 }, Physics = { MotionType = 'RULEUMT_Land', MaxSpeed = 2.8, TurnRate = 60 }, Transport = { TransportClass = 2 }, \
                 Audio = { Unpack = Sound { Bank = 'UELWeapon', Cue = 'Gun' }, Pack = Sound { Bank = 'UELWeapon', Cue = 'Late' } }, \
                 Weapon = { { Label = 'MissileWeapon', WeaponCategory = 'Missile', Damage = 300, MaxRadius = 60, RateOfFire = 0.1, MuzzleVelocity = 3, Turreted = false, \
                   RackBones = { { RackBone = 'Turret_Barrel', MuzzleBones = { 'Turret_Barrel' } } }, ProjectileId = '/projectiles/Tactical/Tactical_proj.bp', \
                   FireTargetLayerCapsTable = { Land = 'Land|Water' }, WeaponUnpacks = true, WeaponUnpackAnimation = '/units/UEL0111/UEL0111_aopen.sca', \
                   WeaponUnpackAnimationRate = 1, WeaponRepackTimeout = 1, WeaponUnpackLocksMotion = true } }")),
            ("UEB2104", blueprint("'STRUCTURE', 'ANTIAIR', 'TECH1', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 70, BuildCostEnergy = 400, BuildTime = 100 }, \
                 Weapon = { { Label = 'AAGun', WeaponCategory = 'Anti Air', Damage = 20, MaxRadius = 44, RateOfFire = 3, MuzzleVelocity = 45, Turreted = true, \
                   TurretBoneYaw = 'Turret', TurretBonePitch = 'Turret_Barrel', TurretYawSpeed = 180, TurretPitchSpeed = 90, \
                   RackBones = { { RackBone = 'Turret_Barrel', MuzzleBones = { 'Turret_Barrel' } } }, ProjectileId = '/projectiles/Shell/Shell_proj.bp', \
                   FireTargetLayerCapsTable = { Land = 'Air', Water = 'Air' } } }")),
            // An engineering station the engineer builds, working through its drone, and the next
            // tier of it, which nothing builds: made by upgrading alone, with two drones. (Made-up
            // figures.)
            ("XEB0104", blueprint("'STRUCTURE', 'TECH2', 'ENGINEERSTATION', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 400, BuildCostEnergy = 2000, BuildTime = 1000, BuildRate = 18, BuildableCategory = { 'xeb0204' }, EngineeringPods = { { PodUnitID = 'XEA3204', PodName = 'PodOne' } } }, \
                 General = { FactionName = 'UEF', UpgradesTo = 'xeb0204', CommandCaps = { RULEUCC_Guard = false, RULEUCC_Stop = true } }")),
            ("XEB0204", blueprint("'STRUCTURE', 'TECH3', 'ENGINEERSTATION'",
                "Economy = { BuildCostMass = 600, BuildCostEnergy = 3000, BuildTime = 1500, BuildRate = 18, EngineeringPods = { { PodUnitID = 'XEA3204', PodName = 'PodOne' }, { PodUnitID = 'XEA3204', PodName = 'PodTwo' } } }, \
                 General = { FactionName = 'UEF', UpgradesFrom = 'xeb0104', CommandCaps = { RULEUCC_Guard = true } }")),
            ("XEA3204", blueprint("'UEF', 'MOBILE', 'AIR', 'POD'", "AI = { GuardScanRadius = 12 }, Economy = { BuildRate = 12, BuildCostMass = 250, BuildCostEnergy = 2500, BuildTime = 750 }, Physics = { MotionType = 'RULEUMT_Air' }")),
            // The commander's pod, made by its enhancement; a factory that moves, an air staging
            // platform too; an air transport. (Made-up figures.)
            ("UEA0001", blueprint("'MOBILE', 'AIR', 'POD'", "AI = { GuardScanRadius = 10 }, Economy = { BuildRate = 5, BuildCostMass = 160, BuildCostEnergy = 1600, BuildTime = 400, BuildableCategory = { 'BUILTBYCOMMANDER UEF' } }, Physics = { MotionType = 'RULEUMT_Air' }")),
            ("UEL0401", blueprint("'MOBILE', 'LAND', 'EXPERIMENTAL', 'FACTORY', 'AIRSTAGINGPLATFORM', 'BUILTBYTIER1ENGINEER'",
                "Economy = { BuildCostMass = 28000, BuildCostEnergy = 350000, BuildTime = 20000, BuildRate = 180, BuildableCategory = { 'BUILTBYTIER1FACTORY UEF MOBILE' } }, \
                 Physics = { MotionType = 'RULEUMT_Land', MaxSpeed = 2.5, TurnRate = 20 }")),
            ("UEA0107", blueprint("'MOBILE', 'AIR', 'TRANSPORTATION', 'TECH1', 'TRANSPORTBUILTBYTIER1FACTORY'",
                "Economy = { BuildCostMass = 105, BuildCostEnergy = 1600, BuildTime = 800 }, Physics = { MotionType = 'RULEUMT_Air', Elevation = 9 }, Air = { MaxAirspeed = 10 }")),
        ];
        let projectile = |cats: &str, rest: &str| format!("ProjectileBlueprint {{ Categories = {{ 'PROJECTILE', {cats} }}, {rest} }}");
        // (What the structures give those beside them.)
        let mut files: Vec<(String, Vec<u8>)> = vec![("lua/sim/AdjacencyBuffs.lua".into(), crate::adjacency::tests::BUFFS.as_bytes().to_vec())];
        for (id, bp) in &units {
            files.push((format!("units/{id}/{id}_unit.bp"), bp.clone().into_bytes()));
            // (The transport's mesh its attach bones: three small, a medium one.)
            let lifter = || {
                let still = [1.0f32, 0.0, 0.0, 0.0];
                crate::scm::tests::write(
                    &[("Hull", -1, [0.0, 0.0, 0.0], still), ("Left_Attachpoint01", 0, [3.0, -1.0, 4.0], still), ("Right_Attachpoint01", 0, [-3.0, -1.0, 4.0], still), ("Left_Attachpoint02", 0, [3.0, -1.0, -4.0], still), ("Attachpoint_Med_01", 0, [0.0, -1.0, 0.0], still)],
                    &[([1.0, 0.0, 2.0], [0.0, 0.0], 0), ([-1.0, 0.0, 2.0], [1.0, 0.0], 0), ([0.0, 1.0, -3.0], [0.5, 1.0], 0)],
                    &[[0, 1, 2]],
                )
            };
            files.push((format!("units/{id}/{id}_lod0.scm"), if *id == "UEA0107" { lifter() } else { mesh.clone() }));
        }
        files.push(("units/UEL0001/UEL0001_script.lua".into(), b"Unit = Class(Base) { Weapons = { Missile = Class(Launcher) { OnCreate = function(self) self:SetWeaponEnabled(false) end, }, }, \
            OnStopBeingBuilt = function(self, builder, layer) self:DisableUnitIntel('Sonar') end, \
            CreateEnhancement = function(self, enh) if enh == 'Missile' then self:SetWeaponEnabledByLabel('Missile', true) elseif enh == 'MissileRemove' then self:SetWeaponEnabledByLabel('Missile', false) \
            elseif enh == 'Teleporter' then self:AddCommandCap('RULEUCC_Teleport') elseif enh == 'LeftPod' then local pod = CreateUnitHPR('UEA0001', self:GetArmy(), 0, 0, 0, 0, 0, 0) end end, }".to_vec()));
        // The factory that moves builds at the bone its script names.
        files.push(("units/UEL0401/UEL0401_script.lua".into(), b"Fatboy = Class(MobileFactory) { BuildAttachBone = 'Turret', }".to_vec()));
        files.push(("units/UEB1103/UEB1103_script.lua".into(), b"Extractor = Class(Base) { PlayActiveAnimation = function(self) Base.PlayActiveAnimation(self) \
            self.Pump = CreateAnimator(self) self.Pump:PlayAnim(self:GetBlueprint().Display.AnimationOpen, true) end, \
            OnProductionPaused = function(self) self.Pump:SetRate(0) end, }".to_vec()));
        files.push(("units/UEB1101/UEB1101_script.lua".into(), b"Generator = Class(Base) { OnStopBeingBuilt = function(self, builder, layer) \
            self.Trash:Add(CreateRotator(self, 'Turret', 'y', nil, 0, 30, 90)) end, }".to_vec()));
        files.push(("units/UEB3101/UEB3101_script.lua".into(), b"Radar = Class(Base) { OnIntelEnabled = function(self) self.Dish = CreateRotator(self, 'Turret', 'y') \
            self.Dish:SetTargetSpeed(-45) self.Dish:SetAccel(15) end, OnIntelDisabled = function(self) self.Dish:SetTargetSpeed(0) end, }".to_vec()));
        // The pump lifts the turret and lowers it again; the upgrade turns the barrel up.
        let still = [1.0f32, 0.0, 0.0, 0.0];
        let key = |y: f32| ([0.0, y, -3.0], still);
        files.push(("units/UEB1103/UEB1103_pump.sca".into(), crate::sca::tests::write(&[("Turret", -1)], &[(0.0, vec![key(4.0)]), (0.5, vec![key(5.0)]), (1.0, vec![key(4.0)])], 1.0)));
        let s = std::f32::consts::FRAC_1_SQRT_2;
        files.push(("units/UEB1103/UEB1103_up.sca".into(), crate::sca::tests::write(&[("Turret_Barrel", -1)], &[(0.0, vec![([0.0, -0.5, 3.0], still)]), (2.0, vec![([0.0, -0.5, 3.0], [s, -s, 0.0, 0.0])])], 2.0)));
        let (c, n) = ((std::f32::consts::PI / 8.0).cos(), (std::f32::consts::PI / 8.0).sin());
        files.push(("units/UEL0111/UEL0111_aopen.sca".into(), crate::sca::tests::write(&[("Turret", -1)], &[(0.0, vec![([0.0, 4.0, -3.0], still)]), (0.5, vec![([0.0, 4.5, -3.0], [c, -n, 0.0, 0.0])]), (1.0, vec![([0.0, 5.0, -3.0], [s, -s, 0.0, 0.0])])], 1.0)));
        // Paint: the factory's colour map of 1024 texels (DXT1, every level, a quarter of its blocks
        // of three colours, as Forged Alliance's are) and its specular map of 512 (DXT5); the
        // tank's and the engineer's small and uncompressed (enlarged to 512), the engineer drawn as
        // the Seraphim are (its player's colour in its colour map's alpha).
        let dxt = |side: u32, fourcc: &[u8; 4], seed: u32| -> Vec<u8> {
            let levels = side.ilog2() + 1;
            let mut file = ta_formats::dds::header(side, side, levels, Some(fourcc));
            let grey = |v: u32| (((v >> 3) << 11) | ((v >> 2) << 5) | (v >> 3)) as u16;
            for l in 0..levels {
                for i in 0..((side >> l).max(4) / 4).pow(2) {
                    let k = i.wrapping_mul(2_654_435_761).wrapping_add(seed + l);
                    if fourcc == b"DXT5" {
                        file.extend_from_slice(&[(k >> 24) as u8, (k >> 16) as u8, (k >> 5) as u8, (k >> 13) as u8, (k >> 3) as u8, (k >> 9) as u8, (k >> 1) as u8, (k >> 19) as u8]);
                    }
                    let (c0, c1, bits) = if fourcc == b"DXT1" && i % 4 == 0 {
                        // (Three colours: the ends and halfway, never the see-through black.)
                        let bits = (0..16).fold(0u32, |b, t| b | (((k >> t) % 3) << (2 * t)));
                        (grey(40 + i % 50), grey(110 + i % 60), bits)
                    } else {
                        (((k >> 16) as u16) | 0x8000, (k as u16) & 0x7FFF, k.rotate_left(7))
                    };
                    file.extend_from_slice(&c0.to_le_bytes());
                    file.extend_from_slice(&c1.to_le_bytes());
                    file.extend_from_slice(&bits.to_le_bytes());
                }
            }
            file
        };
        let small = |seed: u32| -> Vec<u8> {
            let mut file = ta_formats::dds::header(64, 64, 1, None);
            for i in 0..64 * 64u32 {
                let (x, y) = (i % 64, i / 64);
                file.extend_from_slice(&[(x * 4 + seed) as u8, (y * 3) as u8, ((x ^ y) * 5) as u8, if (x / 8 + y / 8) % 3 == 0 { 255 } else { 0 }]);
            }
            file
        };
        files.push(("units/UEB0101/UEB0101_albedo.dds".into(), dxt(1024, b"DXT1", 1)));
        files.push(("units/UEB0101/UEB0101_specteam.dds".into(), dxt(512, b"DXT5", 2)));
        for (id, seed) in [("UEL0201", 3), ("UEL0105", 4)] {
            files.push((format!("units/{id}/{id}_albedo.dds"), small(seed)));
            files.push((format!("units/{id}/{id}_specteam.dds"), small(seed + 40)));
        }
        // The engineering suite's button.
        let mut icon = ta_formats::dds::header(8, 8, 1, None);
        icon.extend(std::iter::repeat_n([40u8, 80, 160, 255], 64).flatten());
        files.push(("textures/ui/common/game/uef-enhancements/aes_btn_up.dds".into(), icon));
        // The faction's emblem (a square with a hole in it).
        files.push((crate::banner::emblem_path("UEF").unwrap().into(), emblem::tests::icon(48, 12)));
        files.push(("projectiles/Shell/Shell_proj.bp".into(), projectile("'DIRECTFIRE'", "Physics = { InitialSpeed = 30 }").into_bytes()));
        files.push(("projectiles/Frag/Frag_proj.bp".into(), projectile("'INDIRECTFIRE'", "Physics = { InitialSpeed = 30 }, Audio = { Impact = Sound { Bank = 'UELWeapon', Cue = 'Late' } }").into_bytes()));
        // (What the announcer says of a commander under attack, as the game's brain names it.)
        files.push(("lua/aibrain.lua".into(), b"AIBrain = Class(Base) { OnPlayCommanderUnderAttackVO = function(self) local Voice = Sound { Bank = 'XGG', Cue = 'Alarm', } end, }".to_vec()));
        files.push(("projectiles/Frag/Frag_script.lua".into(), b"Frag = Class(TestShellProjectile) { OnImpact = function(self, t, e) local ChildProjectileBP = '/projectiles/Shell/Shell_proj.bp' \
            self:CreateChildProjectile(ChildProjectileBP) local numProjectiles = 4 for i = 0, (numProjectiles -1) do self:CreateChildProjectile(ChildProjectileBP) end end, }\nTypeClass = Frag".to_vec()));
        // Their weapons' effects: the game's templates and classes (made up, `fx::tests`), the
        // tank's gun's class, the emitters they name and their pictures; the tactical missile's
        // own mesh; the UEF's adjacency beam.
        files.push(("lua/EffectTemplates.lua".into(), crate::fx::tests::TEMPLATES_LUA.as_bytes().to_vec()));
        files.push(("lua/terranweapons.lua".into(), crate::fx::tests::CLASSES_LUA.as_bytes().to_vec()));
        files.push(("units/UEL0201/UEL0201_script.lua".into(), b"local TestCannonWeapon = import('/lua/terranweapons.lua').TestCannonWeapon\nUEL0201 = Class(TLandUnit) { Weapons = { MainGun = Class(TestCannonWeapon) {}, }, }\nTypeClass = UEL0201".to_vec()));
        let emitter = |texture: &str, blend: u32, lifetime: f64, curves: &str| format!(
            "EmitterBlueprint {{ Lifetime = {lifetime}, Blendmode = {blend}, Texture = [[/textures/particles/{texture}.dds]], RampTexture = [[/textures/particles/test_ramp.dds]], {curves} }}"
        );
        let curve = |name: &str, y: f64, z: f64| format!("{name} = {{ XRange = 1, Keys = {{ {{ x=0.5,y={y},z={z} }}, }}, }},");
        let flash = emitter("flare_test", 3, 1.0, &[curve("EmitRateCurve", 4.0, 0.0), curve("LifetimeCurve", 2.0, 0.0), curve("StartSizeCurve", 0.5, 0.0), curve("EndSizeCurve", 0.25, 0.0)].concat());
        let sparks = emitter("sparkle_test", 3, 3.0, &[curve("EmitRateCurve", 5.0, 2.0), curve("LifetimeCurve", 8.0, 4.0), curve("VelocityCurve", 0.6, 0.2), curve("YDirectionCurve", 0.5, 0.6), curve("XDirectionCurve", 0.0, 0.6), curve("StartSizeCurve", 0.05, 0.0), curve("YAccelCurve", -0.01, 0.0)].concat());
        let smoke = emitter("cloud_smoke_test", 0, 2.0, &[curve("EmitRateCurve", 3.0, 0.0), curve("LifetimeCurve", 10.0, 2.0), curve("VelocityCurve", 0.1, 0.0), curve("YDirectionCurve", 1.0, 0.2), curve("StartSizeCurve", 0.3, 0.0), curve("EndSizeCurve", 0.8, 0.1)].concat());
        let trail = emitter("glow_test", 3, -1.0, &[curve("EmitRateCurve", 2.0, 0.0), curve("LifetimeCurve", 1.0, 0.0), curve("StartSizeCurve", 0.4, 0.0)].concat());
        for (name, text) in [("test_flash_01", flash), ("test_sparks_01", sparks), ("test_smoke_01", smoke), ("test_trail_01", trail)] {
            files.push((format!("effects/emitters/{name}_emit.bp"), text.into_bytes()));
        }
        files.push(("effects/emitters/test_polytrail_01_emit.bp".into(), b"TrailEmitterBlueprint { Lifetime = -1, TrailLength = 4, Size = 0.05, RepeatTexture = [[/textures/particles/glow_test.dds]], RampTexture = [[/textures/particles/test_ramp.dds]], }".to_vec()));
        files.push(("effects/emitters/adjacency_uef_beam_01_emit.bp".into(), b"BeamBlueprint { Lifetime = 1, TextureName = '/textures/particles/glow_test.dds', Thickness = 0.05, Length = 8, StartColor = {x=0.2,y=0.4,z=1,w=0.5}, EndColor = {x=0,y=0,z=0,w=0}, }".to_vec()));
        // (Pictures: a warm flare, blue sparkles, grey smoke, a white glow; a ramp from white to red.)
        let picture = |rgba: [u8; 4]| -> Vec<u8> {
            let mut file = ta_formats::dds::header(8, 8, 1, None);
            for i in 0..64u32 {
                let edge = if (i % 8 == 0) || (i / 8 == 0) { 0 } else { rgba[3] };
                file.extend_from_slice(&[rgba[2], rgba[1], rgba[0], edge]);
            }
            file
        };
        for (name, rgba) in [("flare_test", [255, 200, 120, 255]), ("sparkle_test", [120, 160, 255, 255]), ("cloud_smoke_test", [128, 128, 128, 200]), ("glow_test", [255, 255, 255, 255])] {
            files.push((format!("textures/particles/{name}.dds"), picture(rgba)));
        }
        let mut ramp = ta_formats::dds::header(16, 1, 1, None);
        for i in 0..16u32 {
            ramp.extend_from_slice(&[(255 - i * 16) as u8 / 2, (255 - i * 16) as u8, 255, 255 - (i * 12) as u8]);
        }
        files.push(("textures/particles/test_ramp.dds".into(), ramp));
        // (The tactical missile drawn with another's mesh, as the Flapjack's is: none in its folder.)
        files.push(("projectiles/Cruise/Cruise_lod0.scm".into(), mesh.clone()));
        files.push(("projectiles/Tactical/Tactical_proj.bp".into(), projectile("'TACTICAL', 'MISSILE'", "Economy = { BuildCostMass = 180, BuildCostEnergy = 3600, BuildTime = 300 }, Physics = { MaxSpeed = 12, TrackTarget = true }, \
             Display = { UniformScale = 0.2, Mesh = { LODs = { { MeshName = '/projectiles/Cruise/Cruise_lod0.scm', ShaderName = 'TMeshAlpha' } } } }").into_bytes()));
        files.push(("projectiles/Nuke/Nuke_proj.bp".into(), projectile("'STRATEGIC', 'MISSILE'", "Economy = { BuildCostMass = 12000, BuildCostEnergy = 1350000, BuildTime = 324000 }, Physics = { MaxSpeed = 30, Acceleration = 3 }").into_bytes()));
        files.push(("projectiles/AntiNuke/AntiNuke_proj.bp".into(), projectile("'ANTIMISSILE'", "Economy = { BuildCostMass = 3600, BuildCostEnergy = 360000, BuildTime = 259200 }, Physics = { MaxSpeed = 90, Acceleration = 30, TrackTarget = true, TurnRate = 180 }").into_bytes()));
        let entries: Vec<(&str, &[u8], bool)> = files.iter().map(|(p, b)| (p.as_str(), b.as_slice(), true)).collect();
        crate::scd::tests::zip(&entries)
    }

    /// The test faction made into the mod: every unit made, and the mod's every file (its path
    /// and bytes) the same on every computer: the same bytes twice here, and the hash the
    /// converter gives on every platform (raised whenever what it makes changes: the bytes must
    /// never depend on a platform's powers, roots or trigonometry, or on an order not fixed).
    #[test]
    fn the_mod_is_the_same_bytes_on_every_computer() {
        let dir = crate::tests::Temp::new("make");
        std::fs::write(dir.0.join("units.scd"), archive()).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&dir.0.join("units.scd")).unwrap()]);
        let units: Vec<UnitBlueprint> = crate::unit::catalogue(&files).unwrap().into_iter().filter(|u| u.playable()).collect();
        assert_eq!(units.len(), 20, "the station's next tier, made by upgrading alone, among them; its drone and the commander's pod too");
        let palette = emblem::tests::palette();
        // (The copy's sound banks: synthetic ones.)
        let sounds = Some(dir.0.join("sounds"));
        sounds::tests::sounds_folder(sounds.as_deref().unwrap());
        let run = || {
            let mut hash = Sha256::new();
            let mut paths: Vec<String> = Vec::new();
            let made = make(&files, &units, Some(&palette), sounds.as_deref(), "test", &mut |path, bytes| {
                hash.update(path.as_bytes());
                hash.update((bytes.len() as u64).to_le_bytes());
                hash.update(bytes);
                paths.push(path.to_string());
                Ok(())
            }, &mut |_, _| true).unwrap();
            let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
            (made, paths, hex)
        };
        let (made, paths, first) = run();
        assert_eq!((made.units, made.skipped.len()), (20, 0), "{:?}", made.skipped);
        // The tech 1 factory upgrades into the tech 2 one, which no builder builds.
        let mut texts: std::collections::BTreeMap<String, String> = Default::default();
        let mut emblems: Option<Vec<u8>> = None;
        let mut truck: Option<Vec<u8>> = None;
        make(&files, &units, Some(&palette), sounds.as_deref(), "test", &mut |path, bytes| {
            if path.ends_with(".fbi") || path.ends_with(".tdf") {
                texts.insert(path.to_string(), String::from_utf8_lossy(bytes).into_owned());
            } else if path == "scripts/uel0111.cob" {
                truck = Some(bytes.to_vec());
            } else if path == emblem::path() {
                emblems = Some(bytes.to_vec());
            }
            Ok(())
        }, &mut |_, _| true).unwrap();
        // The side's emblem in the classic interface: ten frames of TA's size in the mod's GAF,
        // which the side add-on names.
        let side = ta_formats::tdf::parse(&texts["gamedata/sidedata_supcom.tdf"]);
        let uef = side.section("SIDE0").unwrap();
        assert_eq!((uef.get("name"), uef.get("logogaf"), uef.get("logo")), (Some("UEF"), Some(emblem::GAF), Some("UEF32Lt")));
        let emblems = ta_formats::gaf::Gaf::parse(&emblems.expect("the emblems made")).unwrap();
        assert_eq!(emblems.entries.iter().map(|e| (e.name.as_str(), e.frames.len())).collect::<Vec<_>>(), [("UEF32Lt", 10)]);
        assert!(emblems.entries[0].frames.iter().all(|f| (f.image.width, f.image.height) == (emblem::SIDE, emblem::SIDE)));
        assert!(texts["units/ueb0101.fbi"].contains("	UpgradesTo=UEB0201;"), "{}", texts["units/ueb0101.fbi"]);
        assert!(!texts["units/ueb0201.fbi"].contains("UpgradesTo"));
        assert!(!texts["download/supcom_uef.tdf"].contains("UNITNAME=UEB0201;"), "on no menu");
        // The engineering station upgrades into its next tier, which nothing builds; each works
        // round it by itself, by its drones' reach (12 ogrids) and its own work; its drones made
        // with it, one and two, made again in their build time at its build rate.
        let station = |id: &str| ta_formats::tdf::parse(&texts[&format!("units/{id}.fbi")]).sections.remove(0);
        let (t2, t3) = (station("xeb0104"), station("xeb0204"));
        assert_eq!((t2.get("UpgradesTo"), t2.get("DefaultMissionType"), t2.get("WorkerTime"), t2.get("BuildDistance"), t2.get("canguard")), (Some("XEB0204"), Some("AssistPatrol"), Some("180"), Some("384"), None));
        assert_eq!((t3.get("UpgradesTo"), t3.get("DefaultMissionType"), t3.get("WorkerTime"), t3.get("canguard")), (None, Some("AssistPatrol"), Some("180"), Some("1")), "its own work; told to help, as FA lets it");
        assert!(!texts["download/supcom_uef.tdf"].contains("UNITNAME=XEB0204;") && texts["download/supcom_uef.tdf"].contains("UNITNAME=XEB0104;"), "the next tier on no menu");
        let drones = |s: &ta_formats::tdf::TdfSection| s.sections.iter().find(|d| d.name == "DRONES").map(|d| d.sections.iter().map(|k| (k.get("Unit").unwrap_or("").to_string(), k.get("Count").unwrap_or("").to_string(), k.get("RebuildTime").unwrap_or("").to_string(), k.get("Leash").unwrap_or("").to_string())).collect::<Vec<_>>());
        assert_eq!(drones(&t2), Some(vec![("XEA3204".into(), "1".into(), "41.67".into(), "384".into())]), "750 at its 18 a second");
        assert_eq!(drones(&t3).map(|d| d[0].1.clone()), Some("2".into()));
        let drone = station("xea3204");
        assert_eq!((drone.get("Builder"), drone.get("WorkerTime")), (Some("1"), Some("120")), "a drone helps with its own build power");
        assert!(!texts["download/supcom_uef.tdf"].contains("UNITMENU=XEA3204;") && !texts["download/supcom_uef.tdf"].contains("UNITNAME=XEA3204;"), "on no menu, nor with one");
        // A factory that moves, building standing, at the bone its script names, an air staging
        // platform too; its menu its units.
        let fatboy = station("uel0401");
        assert_eq!((fatboy.get("MobileFactory"), fatboy.get("BuildPiece"), fatboy.get("IsAirBase"), fatboy.get("Builder")), (Some("1"), Some("Turret"), Some("1"), Some("1")));
        assert_eq!(fatboy.get("BuildStanding"), Some("1"), "it builds standing");
        assert!(texts["download/supcom_uef.tdf"].contains("UNITMENU=UEL0401;"), "its menu");
        // An air transport's slots, from its attach bones; a medium passenger's class.
        let lifter = station("uea0107");
        assert_eq!(lifter.get("TransportSlots"), Some("Left_Attachpoint01 Right_Attachpoint01 Left_Attachpoint02 Attachpoint_Med_01:2"));
        assert_eq!(station("uel0111").get("TransportClass"), Some("2"));
        // The generator gives the structures beside it its buffs; the factory, the extractor and
        // the radar say their size classes.
        let generator = ta_formats::tdf::parse(&texts["units/ueb1101.fbi"]).sections.remove(0);
        let buffs = generator.sections.iter().find(|s| s.name == "ADJACENCY").expect("its adjacency");
        let buff = &buffs.sections[0];
        assert_eq!((buff.name.as_str(), buff.get("Affects"), buff.get("Add"), buff.get("Size")), ("GenBuildSize4", Some("BuildEnergy"), Some("-0.05"), Some("4")));
        assert_eq!(buffs.sections.len(), 4);
        assert_eq!(buffs.sections[3].get("Category"), Some("ARTILLERY"));
        for (id, size) in [("ueb0101", "16"), ("ueb1103", "4"), ("ueb3101", "4"), ("ueb1101", "4")] {
            assert_eq!(ta_formats::tdf::parse(&texts[&format!("units/{id}.fbi")]).sections[0].get("AdjacencySize"), Some(size), "{id}");
        }
        assert!(station("xeb0104").get("AdjacencySize").is_none(), "a station has no size class: it takes nothing");
        // The commander's enhancements, each as the engine plays it, its personal shield among them;
        // the removal left out.
        let acu = ta_formats::tdf::parse(&texts["units/uel0001.fbi"]);
        let list = acu.section("UNITINFO").and_then(|u| u.sections.iter().find(|s| s.name == "ENHANCEMENTS")).expect("its enhancements");
        let names: Vec<&str> = list.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["AdvancedEngineering", "HeavyAntiMatterCannon", "LeftPod", "Missile", "Shield", "Teleporter"], "the removal left out");
        let shield = &list.sections[4];
        assert_eq!((shield.get("ShieldHealth"), shield.get("ShieldRadius"), shield.get("Slot")), (Some("24000"), None, Some("Back")), "a personal shield");
        // The teleporter at Forged Alliance's charge; the pod made at the bone its effects start at,
        // made again in its build time at the commander's build rate.
        let teleporter = &list.sections[5];
        assert_eq!((teleporter.get("CanTeleport"), teleporter.get("TeleportEnergy"), teleporter.get("TeleportTime")), (Some("1"), Some("150000"), Some("15")));
        let pod = list.sections[2].sections.iter().find(|d| d.name == "DRONES").and_then(|d| d.sections.first()).expect("its pod");
        assert_eq!((pod.get("Unit"), pod.get("Count"), pod.get("Piece"), pod.get("RebuildTime"), pod.get("RebuildCostMetal"), pod.get("Leash")), (Some("UEA0001"), Some("1"), Some("Turret"), Some("40"), Some("160"), Some("320")));
        let suite = &list.sections[0];
        assert_eq!((suite.get("Name"), suite.get("Slot"), suite.get("BuildTime"), suite.get("WorkerTime")), (Some("Tech 2 Engineering Suite"), Some("LCH"), Some("9000"), Some("200")));
        assert_eq!((suite.get("MaxDamage"), suite.get("HealRate"), suite.get("BuildOptions"), suite.get("Picture")), (Some("3000"), Some("20"), Some("UEB0104"), Some("uel0001_advancedengineering")));
        assert!(paths.iter().any(|p| p == "unitpics/uel0001_advancedengineering.pcx"), "its picture");
        let gun = &list.sections[1];
        assert_eq!(gun.get("Weapon1"), Some("UEL0001_RIGHTZEPHYR_HEAVYANTIMATTERCANNON"));
        assert_eq!(list.sections[3].get("Weapon2"), Some("UEL0001_MISSILE"), "the missile in the slot after the gun's");
        let fbi = acu.section("UNITINFO").unwrap();
        assert_eq!((fbi.get("Weapon1"), fbi.get("Weapon2")), (Some("UEL0001_RIGHTZEPHYR"), None), "a fresh commander without the missile");
        let weapons = ta_formats::tdf::parse(&texts["weapons/supcom_uef.tdf"]);
        let amplified = weapons.section("UEL0001_RIGHTZEPHYR_HEAVYANTIMATTERCANNON").expect("the gun as amplified");
        assert_eq!(amplified.get("range"), Some("960"), "30 ogrids");
        assert!(weapons.section("UEL0001_MISSILE").is_some());
        // Its sounds: the tank's own category (TA's tank's for the rest), the commander's warp-in,
        // its gun's and its shell's keys (its barrels' loop a loop), the missile truck's script
        // playing its unpacking and packing, the announcer's alerts, the sets and their waves.
        let table = ta_formats::tdf::parse(&texts[sounds::TABLE]);
        let tank = table.section("SUPCOM_UEL0201").expect("the tank's category");
        assert_eq!((tank.get("base"), tank.get("select1"), tank.get("startmove"), tank.get("moveloop"), tank.get("death")), (Some("ARM_TANK"), Some("FA_UELWEAPON_LATE"), Some("FA_UELWEAPON_GUN"), Some("FA_UELWEAPON_ENGINE"), Some("FA_UELWEAPON_LAYERED")));
        assert!(tank.get("stopmove").is_none(), "a bank the copy has not");
        assert!(tank.get("donebuilt").is_none(), "a loop is no one-shot");
        let commander = table.section("SUPCOM_UEL0001").expect("the commander's category");
        assert_eq!((commander.get("base"), commander.get("arrive")), (Some("ARM_COM"), Some("FA_UELWEAPON_GUN")), "its warp-in as it appears, TA's commander's replies");
        assert!(texts["units/uel0201.fbi"].contains("SoundCategory=SUPCOM_UEL0201;") && texts["units/ueb0101.fbi"].contains("SoundCategory=TANKPLANT;"), "TA's for a unit with no sounds of its own");
        let gun = weapons.section("UEL0201_MAINGUN").unwrap();
        assert_eq!((gun.get("soundstart"), gun.get("soundloop"), gun.get("soundhit"), gun.get("soundwater"), gun.get("soundtrigger")), (Some("FA_UELWEAPON_GUN"), Some("FA_UELWEAPON_ENGINE"), Some("FA_UELWEAPON_LATE"), Some("FA_UELWEAPON_LATE"), None));
        let alerts = table.section("ALERTS_UEF").expect("the announcer");
        assert_eq!((alerts.get("commanderattacked"), alerts.get("nuclearlaunch")), (Some("FA_XGG_ALARM"), Some("FA_XGG_ALARM")));
        let sets = table.section("SOUNDSETS").unwrap();
        let fired = sets.sections.iter().find(|s| s.name == "FA_UELWEAPON_GUN").unwrap();
        assert_eq!((fired.get("sound1"), fired.get("maxplaying"), fired.get("norepeat")), (Some("sounds/supcom/uelweapon/0000"), Some("3"), Some("1")));
        assert!(sets.sections.iter().find(|s| s.name == "FA_UELWEAPON_ENGINE").unwrap().get("fadeout").is_some(), "a loop fades out");
        assert!(paths.iter().any(|p| p == "sounds/supcom/uelweapon/0000.wav") && paths.iter().any(|p| p == "sounds/supcom/mix/uelweapon_layered_0.wav"));
        assert_eq!(made.sounds, paths.iter().filter(|p| p.starts_with("sounds/")).count());
        let truck = ta_formats::cob::CobScript::parse(&truck.expect("the truck's script")).unwrap();
        assert_eq!(truck.sounds, ["FA_UELWEAPON_GUN", "FA_UELWEAPON_LATE"], "its unpacking's and its packing's");
        assert!(!table.sections.iter().any(|s| s.name == "SUPCOM_UEL0111" && s.get("open").is_some()), "its opening in its script, not on its switch");
        // Its script shows the gun's barrel once amplified.
        // The factory's ways out to either side; the truck unpacks before it fires, holding still;
        // the tower shoots aircraft alone.
        let factory = ta_formats::tdf::parse(&texts["units/ueb0101.fbi"]);
        let ways = factory.section("UNITINFO").and_then(|u| u.sections.iter().find(|s| s.name == "EXITS")).expect("its ways out");
        assert_eq!(ways.sections.iter().map(|s| s.get("Heading").unwrap_or("")).collect::<Vec<_>>(), ["90", "-90"]);
        assert!(texts["units/ueb2104.fbi"].contains("OnlyTargetCategory1=VTOL;") && !texts["units/uel0111.fbi"].contains("OnlyTargetCategory"));
        let menus = &texts["download/supcom_uef.tdf"];
        assert!(!menus.contains("UNITNAME=UEB0104;"), "the station not on its menu: its suite's");
        assert!(paths.iter().any(|p| p == "units/ueb0201.fbi") && paths.iter().any(|p| p == "weapons/supcom_uef.tdf"), "{paths:?}");
        // The weapons' effects, as Forged Alliance's classes and emitters name them: the tank's gun
        // flashes, trails and hits in TA Reborn's effects, read as the game reads them; the missile
        // truck's missile is its projectile's own model; the generator draws its adjacency beam.
        let gun = weapons.section("UEL0201_MAINGUN").expect("the tank's gun");
        let fx = ta_formats::tdf::parse(&texts["effects/supcom_uef.tdf"]);
        for key in ["fireeffect", "traileffect", "hiteffect"] {
            let name = gun.get(key).unwrap_or_else(|| panic!("{key}"));
            let effect = fx.section(name).unwrap_or_else(|| panic!("{key} {name}"));
            let (def, problems) = ta_data::EffectDef::from_tdf(effect);
            assert!(problems.is_empty() && !def.bursts.is_empty(), "{key}: {problems:?}");
        }
        assert_eq!(gun.get("fireeffect"), Some("UEF_TESTCANNONWEAPON_FIRE"));
        let hit = ta_data::EffectDef::from_tdf(fx.section(gun.get("hiteffect").unwrap()).unwrap()).0;
        assert_eq!(hit.bursts.iter().map(|b| b.kind.name()).collect::<Vec<_>>(), ["glow", "spark", "smoke"], "the flash, the sparks flying, the smoke");
        assert!(gun.get("rgbcolor").is_some(), "its shot in its own colour");
        assert_eq!(weapons.section("UEL0111_MISSILEWEAPON").and_then(|w| w.get("model")), Some("tactical"));
        // (Its missiles up out of its launcher and over in an arc: `units::lofted`.)
        let missile = weapons.section("UEL0111_MISSILEWEAPON").unwrap();
        assert_eq!((missile.get("vlaunch"), missile.get("trajectoryheight")), (Some("1"), Some("1")));
        // (Its missile's model made of the mesh its blueprint names, in another's folder.)
        assert!(paths.iter().any(|p| p == "objects3d/tactical.3do") && paths.iter().any(|p| p == "objects3d/tactical.surface") && paths.iter().any(|p| p == "textures/supcom/tactical_albedo.dds"), "the missile's model: {paths:?}");
        assert!(generator.get("AdjacencyBeamColor").is_some() && generator.get("AdjacencyBeamThickness").is_some(), "the generator's beam");
        assert!(station("ueb0101").get("AdjacencyBeamColor").is_none(), "a factory gives nothing: no beam of its own");
        assert_eq!(run().2, first, "made twice, the same bytes");
        assert_eq!(first, EXPECTED, "the converter's bytes changed: if it was meant to, put the new hash here");
    }

    /// The test faction's buildings at work: the extractor's clips (its pump, its upgrade), its
    /// script switched on and off; the generator spinning once its build is done, the radar while
    /// it is on.
    #[test]
    fn buildings_play_and_spin_as_they_work() {
        let dir = crate::tests::Temp::new("make-work");
        std::fs::write(dir.0.join("units.scd"), archive()).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&dir.0.join("units.scd")).unwrap()]);
        let units: Vec<UnitBlueprint> = crate::unit::catalogue(&files).unwrap().into_iter().filter(|u| u.playable()).collect();
        let mut written: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
        make(&files, &units, None, None, "test", &mut |path, bytes| {
            written.insert(path.to_string(), bytes.to_vec());
            Ok(())
        }, &mut |_, _| true).unwrap();
        // (Made without TA's palette: no emblems; the side add-on names the side's all the same.)
        assert!(!written.contains_key(&emblem::path()) && String::from_utf8_lossy(&written["gamedata/sidedata_supcom.tdf"]).contains("logo=UEF32Lt;"));
        let clips = ta_formats::anims::Anims::parse(&written["objects3d/ueb1103.anims"]).unwrap();
        let names: Vec<&str> = clips.clips.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["active", "upgrade"]);
        let pump = clips.clip("active").unwrap();
        assert_eq!((pump.seconds, pump.pieces.as_slice()), (1.0, &[1u32][..]), "the turret (piece 1) up and down");
        assert_eq!(pump.frame(1)[0].moved[1], (1.0 * 0.05 * 32.0 * 65536.0f64).round() as i32);
        assert!(!written.contains_key("objects3d/ueb1202.anims"), "the next has nothing to play");
        let script = |id: &str| ta_formats::cob::CobScript::parse(&written[&format!("scripts/{id}.cob")]).unwrap();
        let extractor = script("ueb1103");
        assert!(extractor.function("Activate").is_none(), "nothing spins: its pump is its clip");
        let (generator, radar) = (script("ueb1101"), script("ueb3101"));
        for f in ["StartWorking", "StopWorking", "WorkWhenBuilt"] {
            assert!(generator.function(f).is_some(), "{f}");
        }
        assert!(generator.function("Activate").is_none(), "no switch: it starts once built");
        let listing = ta_formats::cob::disassemble(&generator);
        assert!(listing.contains("spin             1 1"), "the turret about y: {listing}");
        for f in ["Activate", "Deactivate", "StartWorking", "StopWorking"] {
            assert!(radar.function(f).is_some(), "{f}");
        }
        assert!(radar.function("WorkWhenBuilt").is_none());
        let listing = ta_formats::cob::disassemble(&radar);
        assert!(listing.contains("push-const       -8192") && listing.contains("stop-spin        1 1"), "45 degrees a second the other way, stopped: {listing}");
        let fbi = |id: &str| String::from_utf8(written[&format!("units/{id}.fbi")].clone()).unwrap();
        assert!(fbi("ueb3101").contains("ActivateWhenBuilt=1;") && !fbi("ueb1101").contains("ActivateWhenBuilt"));
        // The missile truck raises its launcher before it fires (an aim of its own, though it has no
        // turret), lowers it again its target gone, and holds still meanwhile.
        let truck = script("uel0111");
        for f in ["AimPrimary", "UnpackWeapon1", "PackWeapon1", "TargetCleared", "RestoreAfterDelay", "StartMoving", "StopMoving"] {
            assert!(truck.function(f).is_some(), "{f}");
        }
        let listing = ta_formats::cob::disassemble(&truck);
        assert!(listing.contains("turn             1 0") && listing.contains("move             1 1"), "its turret turned up and lifted: {listing}");
        assert!(script("uel0201").function("UnpackWeapon1").is_none(), "a tank fires at once");
    }

    /// The test faction's paint: the factory's colour map of 1024 kept at 1024 (BC1, its own
    /// colours), its specular map of 512 at 512; the tank's small maps enlarged to 512; the
    /// engineer, drawn as the Seraphim, with its player's colour moved from its colour map's alpha
    /// into its specular map's and glowing there; the stand-in for a texture a unit lacks at 512.
    #[test]
    fn the_paint_keeps_its_own_size() {
        use ta_formats::dds;
        let dir = crate::tests::Temp::new("make-paint");
        std::fs::write(dir.0.join("units.scd"), archive()).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&dir.0.join("units.scd")).unwrap()]);
        let units: Vec<UnitBlueprint> = crate::unit::catalogue(&files).unwrap().into_iter().filter(|u| u.playable()).collect();
        let mut written: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
        make(&files, &units, None, None, "test", &mut |path, bytes| {
            if path.starts_with("textures/") || path.ends_with(".surface") {
                written.insert(path.to_string(), bytes.to_vec());
            }
            Ok(())
        }, &mut |_, _| true).unwrap();
        let header = |path: &str| {
            let bytes = &written[path];
            let h = dds::Header::parse(bytes).unwrap();
            assert_eq!(h.levels_held(bytes), h.levels, "{path}: every level");
            (h.width, h.format)
        };
        assert_eq!(header("textures/supcom/ueb0101_albedo.dds"), (1024, dds::Format::Dxt1));
        assert_eq!(header("textures/supcom/ueb0101_specteam.dds"), (512, dds::Format::Dxt5));
        assert_eq!(header("textures/supcom/ueb0101_normals.dds"), (512, dds::Format::Dxt5), "a stand-in");
        assert_eq!(header("textures/supcom/uel0201_albedo.dds"), (512, dds::Format::Dxt1));
        // (The factory's colours, its source's, its blocks of three colours to a step or two: no
        // gain for a unit naming no shader.)
        let source = files.read("units/ueb0101/ueb0101_albedo.dds").unwrap().unwrap();
        let (was, now) = (dds::decode(&source, 0).unwrap(), dds::decode(&written["textures/supcom/ueb0101_albedo.dds"], 0).unwrap());
        let mut off = 0u64;
        for (a, b) in was.rgba.iter().zip(&now.rgba) {
            assert!((0..3).all(|k| a[k].abs_diff(b[k]) <= 12), "{a:?} became {b:?}");
            off += (0..3).map(|k| a[k].abs_diff(b[k]) as u64).sum::<u64>();
        }
        assert!(off * 2 < was.rgba.len() as u64 * 3, "{off} steps off over {} texels", was.rgba.len());
        // (The engineer's player's colour where its colour map's alpha was, a play of light: its
        // shader the Seraphim's; the tank's is paint.)
        let spec = dds::decode(&written["textures/supcom/uel0105_specteam.dds"], 0).unwrap();
        let marked = spec.rgba.iter().filter(|t| t[3] > 200).count();
        assert!(marked > 512 * 512 / 5, "{marked}");
        let finish = |path: &str| ta_formats::surface::Surface::parse(&written[path]).unwrap().materials[0].finish;
        assert_eq!((finish("objects3d/uel0105.surface"), finish("objects3d/uel0201.surface")), (Finish::Lustre, Finish::Paint));
    }

    /// The CZAR's colour map keeps its alpha (its lights run where it is cut out), any other's is
    /// left out of it.
    #[test]
    fn a_hull_run_through_by_lights_keeps_its_cut_outs() {
        use ta_formats::dds;
        let mut file = dds::header(64, 64, 1, None);
        for i in 0..64 * 64u32 {
            file.extend_from_slice(&[40, 40, 40, if i % 64 < 32 { 0 } else { 255 }]);
        }
        let paint = |shader: &str| {
            let (material, files) = level_paint("czar", &[Some(file.clone()), None, None], shader, false).unwrap();
            let texels = dds::decode(&files[0].1, 0).unwrap().rgba;
            (material.finish, dds::Header::parse(&files[0].1).unwrap().format, texels[20][3], texels[500][3])
        };
        assert_eq!(paint("AeonCZAR"), (Finish::Energy, dds::Format::Dxt5, 0, 255));
        assert_eq!(paint("Aeon"), (Finish::Paint, dds::Format::Dxt1, 255, 255));
    }

    /// A far model is painted with its own level's paint, as Forged Alliance paints it: the Triad's
    /// far mesh, laid out for its own small textures, drawn with the near paint was a dark square.
    /// Its paint keeps its own size (64, not enlarged to 512), named without a folder as the
    /// blueprints name it; a far level naming the near colour map is painted with the near paint
    /// (nothing more written); one with no colour map of its own is left out (the near model draws
    /// far off too).
    #[test]
    fn far_models_are_painted_with_their_own_levels_paint() {
        use ta_formats::dds;
        use ta_formats::surface::Surface;
        let dir = crate::tests::Temp::new("make-far");
        let mesh = crate::scm::tests::tank();
        let tank = |lods: &str| blueprint("'MOBILE', 'LAND', 'TECH1', 'BUILTBYTIER1FACTORY'", &format!("Physics = {{ MotionType = 'RULEUMT_Land', MaxSpeed = 3, TurnRate = 90 }}, Display = {{ UniformScale = 0.05, Mesh = {{ LODs = {{ {{ }}, {lods} }} }} }}"));
        // (One colour all over, 64 texels a side, uncompressed: blue, green and red in the file.)
        let solid = |rgb: [u8; 3]| {
            let mut file = dds::header(64, 64, 1, None);
            file.extend(std::iter::repeat_n([rgb[2], rgb[1], rgb[0], 255], 64 * 64).flatten());
            file
        };
        let (own, shared, none) = (
            tank("{ AlbedoName = 'uel0201_lod1_albedo.dds', SpecularName = 'UEL0201_lod1_SpecTeam.dds' }"),
            tank("{ AlbedoName = '/Units/UEL0202/UEL0202_Albedo.dds' }"),
            tank("{ }"),
        );
        let (grey, red, spec) = (solid([100, 100, 100]), solid([200, 30, 20]), solid([0, 64, 0]));
        let mut entries: Vec<(&str, &[u8], bool)> = vec![
            ("units/UEL0201/UEL0201_unit.bp", own.as_bytes(), false),
            ("units/UEL0201/UEL0201_lod1_Albedo.dds", &red, false),
            ("units/UEL0201/UEL0201_lod1_SpecTeam.dds", &spec, false),
            ("units/UEL0202/UEL0202_unit.bp", shared.as_bytes(), false),
            ("units/UEL0203/UEL0203_unit.bp", none.as_bytes(), false),
        ];
        let meshes: Vec<(String, String, String)> = ["UEL0201", "UEL0202", "UEL0203"].iter().map(|id| (format!("units/{id}/{id}_lod0.scm"), format!("units/{id}/{id}_lod1.scm"), format!("units/{id}/{id}_albedo.dds"))).collect();
        for (near, far, albedo) in &meshes {
            entries.extend([(near.as_str(), mesh.as_slice(), false), (far.as_str(), mesh.as_slice(), false), (albedo.as_str(), grey.as_slice(), false)]);
        }
        std::fs::write(dir.0.join("units.scd"), crate::scd::tests::zip(&entries)).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&dir.0.join("units.scd")).unwrap()]);
        let units: Vec<UnitBlueprint> = crate::unit::catalogue(&files).unwrap();
        let run = || {
            let mut written: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
            let made = make(&files, &units, None, None, "test", &mut |path, bytes| {
                written.insert(path.to_string(), bytes.to_vec());
                Ok(())
            }, &mut |_, _| true).unwrap();
            assert_eq!((made.units, made.skipped.len()), (3, 0), "{:?}", made.skipped);
            written
        };
        let written = run();
        assert!(written == run(), "made again, the same bytes");
        let surface = |path: &str| Surface::parse(&written[path]).unwrap_or_else(|e| panic!("{path}: {e}"));
        // Its own: the far model's surface names its own paint, written at its own size, its
        // colour the far level's (not the near grey); a plain normal map where it has none.
        assert_eq!(surface("objects3d/uel0201.surface").far, "uel0201_lod1");
        assert_eq!(surface("objects3d/uel0201.surface").materials[0].albedo, "textures/supcom/uel0201_albedo.dds");
        let far = surface("objects3d/uel0201_lod1.surface");
        let names = |m: &ta_formats::surface::Material| [m.albedo.clone(), m.specular.clone(), m.normals.clone()];
        assert_eq!(names(&far.materials[0]), ["textures/supcom/uel0201_lod1_albedo.dds", "textures/supcom/uel0201_lod1_specteam.dds", "textures/supcom/uel0201_lod1_normals.dds"]);
        let side = |path: &str| {
            let h = dds::Header::parse(&written[path]).unwrap();
            assert_eq!(h.levels_held(&written[path]), h.levels, "{path}: every level");
            (h.width, h.format)
        };
        assert_eq!(side("textures/supcom/uel0201_lod1_albedo.dds"), (64, dds::Format::Dxt1));
        assert_eq!(side("textures/supcom/uel0201_lod1_specteam.dds"), (64, dds::Format::Dxt5));
        assert_eq!(side("textures/supcom/uel0201_lod1_normals.dds"), (4, dds::Format::Dxt5), "a stand-in");
        assert_eq!(side("textures/supcom/uel0201_albedo.dds"), (512, dds::Format::Dxt1), "the near paint as it was");
        let colour = dds::decode(&written["textures/supcom/uel0201_lod1_albedo.dds"], 0).unwrap().rgba[0];
        assert!(colour[0].abs_diff(200) <= 8 && colour[1].abs_diff(30) <= 8 && colour[2].abs_diff(20) <= 8, "{colour:?}");
        let mean = far.materials[0].mean;
        assert!(mean[0].abs_diff(200) <= 8 && mean[1].abs_diff(30) <= 8 && mean[2].abs_diff(20) <= 8, "drawn in its own colour while its paint is read: {mean:?}");
        // The near colour map's: the near paint, nothing more.
        assert_eq!(surface("objects3d/uel0202.surface").far, "uel0202_lod1");
        assert_eq!(names(&surface("objects3d/uel0202_lod1.surface").materials[0]), names(&surface("objects3d/uel0202.surface").materials[0]));
        assert!(!written.keys().any(|p| p.contains("uel0202_lod1_")), "{:?}", written.keys().filter(|p| p.contains("uel0202")).collect::<Vec<_>>());
        // No colour map of its own: no far model.
        assert!(!written.contains_key("objects3d/uel0203_lod1.3do") && !written.keys().any(|p| p.contains("uel0203_lod1")));
        assert_eq!(surface("objects3d/uel0203.surface").far, "");
    }

    /// The hash of the test faction's mod (see the test above).
    const EXPECTED: &str = "754ec6e4df3138413fdda62f29e32f4b4c131c0daf7e4638a06aabca0e38d190";

    /// A unit whose mesh does not read is left out, with its reason; the rest are made.
    #[test]
    fn a_unit_that_does_not_read_is_left_out_with_its_reason() {
        let dir = crate::tests::Temp::new("make-broken");
        let good = blueprint("'MOBILE', 'LAND', 'TECH1', 'BUILTBYTIER1FACTORY'", "Physics = { MotionType = 'RULEUMT_Land', MaxSpeed = 3, TurnRate = 90 }");
        let mesh = crate::scm::tests::tank();
        let zip = crate::scd::tests::zip(&[
            ("units/UEL0201/UEL0201_unit.bp", good.as_bytes(), false),
            ("units/UEL0201/UEL0201_lod0.scm", &mesh, false),
            ("units/UEL0202/UEL0202_unit.bp", good.as_bytes(), false),
            ("units/UEL0202/UEL0202_lod0.scm", b"MODL not a mesh at all, cut short", false),
        ]);
        std::fs::write(dir.0.join("units.scd"), zip).unwrap();
        let files = Files::of(Vec::new(), vec![crate::scd::Scd::open(&dir.0.join("units.scd")).unwrap()]);
        let units: Vec<UnitBlueprint> = crate::unit::catalogue(&files).unwrap();
        let mut written: Vec<String> = Vec::new();
        let made = make(&files, &units, None, None, "test", &mut |path, _| {
            written.push(path.to_string());
            Ok(())
        }, &mut |_, _| true).unwrap();
        assert_eq!(made.units, 1);
        assert_eq!(made.skipped.len(), 1);
        assert!(made.skipped[0].0 == "UEL0202" && made.skipped[0].1.contains("uel0202_lod0.scm"), "{:?}", made.skipped);
        assert!(!written.iter().any(|p| p.contains("uel0202")), "nothing of it written: {written:?}");
    }
}
