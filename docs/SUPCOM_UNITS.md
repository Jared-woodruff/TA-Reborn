# Supreme Commander units

TA Reborn makes the factions of **Supreme Commander: Forged Alliance** (the UEF, the Cybran
Nation, the Aeon Illuminate and the Seraphim) into a mod of TA units, to play in skirmish beside or
against ARM and CORE. As with the maps (docs/SUPCOM_MAPS.md), they are made on the player's
computer from their own copy of the game into their mods folder: nothing of Supreme Commander's is
shipped with TA Reborn or kept in this repository.

As with the maps, the import was an experimental feature up to 1.0.9; it is now offered to every
player (the launcher's Mods page, SUPREME COMMANDER…). Made, the mod is turned on, and each faction
is a side to choose for a player when a skirmish is set up.

**Online:** the mod adds units, so it is part of the game data players compare: everyone in a
multiplayer battle needs it, made by the same version of TA Reborn with the same factions chosen,
or nobody (it is turned off on the Mods page to join battles without it). The dialog says so, and a
player turned away is told to make it from their own copy rather than to install it. The maps'
pack is maps alone and keeps nobody apart, though a battle on one of its maps needs that map on
every computer.

This page records what the game's units are made of (`crates/ta_supcom`: [`unit`], [`projectile`],
[`behaviour`], [`motions`], [`fx`], [`scm`], [`sca`]) and how they are made into TA's ([`factions`]):
their models, paint, build pictures and gameplay, their walks and deaths, what their buildings do
as they work, how their weapons look, and their sounds.

- **Players:** the launcher's Mods page, **SUPREME COMMANDER…** (or the Maps page's, its
  FACTIONS tab). The dialog finds the game (as for its maps: GOG's or Steam's copy, or a folder
  chosen, kept for the next start), shows each faction by its commander before its quantum gate (what
  does not read of the two by the commander's build picture and the faction's colour), with its units
  counted by kind, and makes the factions chosen into the mod **Supreme Commander factions**
  (`supcom-factions`), turned on, a side each in skirmish. All four take about 796 MB (5,359
  files: their sounds 63 MB of it, their weapons' effects and projectiles' models 25 MB) and, on a
  fast computer, about half a minute, most of it writing and installing their files; the room on
  the disk is checked first. A stop installs nothing (not once the mod is being
  installed: STOP is greyed then), and the mod is made whole each time, of the factions chosen
  (those left out are taken out of it); a unit that cannot be made is named in the dialog. It goes
  on with the dialog closed (the launcher's footer shows it), and an update of the launcher waits
  for it; the mod cannot be removed or replaced meanwhile. Like the maps' pack, it is made again
  where the launcher finds it, and in place of another mod of its id only once the player agrees.
  Its banner in the Mods library is the game's hall of the factions with the emblems of those it
  holds (`media/banner.png`; docs/SUPCOM_MAPS.md, "Banners"), and its page names them ("Its
  factions: UEF and CYBRAN", from its side add-on).
  The mod keeps the version of the converter that made it (`factions::make::VERSION`, its
  manifest's `version`): a mod made by an older one is marked UPDATE, in the dialog and on the Mods
  page (its card, the UPDATES filter, UPDATE…). It needs the TA Reborn that made it, or newer
  (`requires_reborn`).
- **Developers:** every unit of the player's copy read, with what its blueprints name that is not
  there, the conventions below held over all of them, and every unit made a model twice, the same:
  `cargo test --release -p ta_supcom --test installed_units -- --ignored --nocapture`
  (`TA_SUPCOM_DIR=<folder>` another copy; `every_sound_the_units_name_is_made` and
  `the_sounds_are_clean` for the sounds alone, `every_weapons_projectile_and_effects_are_made`
  every weapon's effects and projectile's model, `TA_SUPCOM_FX_OUT=<dir>` writing the effects'
  files there). `ta-tools supcom-units <mod folder> [--only UEL0201,..]
  [--faction uef] [--game <folder>] [--preview <dir>]` makes the units' models, surfaces, paint,
  build pictures, sounds and effects, with first unit files, into a folder to mount as a mod (`--demo gallery
  TA_GALLERY_UNITS=UEL0201` shows them; `ta-tools --mod <mod folder> gaf anims/supcomlogos.gaf
  <dir>` writes the sides' emblems' frames as pictures). The launcher's dialog for captures:
  `--page mods --show supcom-factions` (`supcom-factions:uef,cybran`, or `:all`, imports those once
  the units are listed; `TA_SUPCOM_SHOT_IMPORTING=1` takes the picture while they are made).

## What the game holds

Read from the game's own archives only (`gamedata/*.scd`, `Files::own`): Forged Alliance Forever's
archives rebalance the units, and the import plays them as Forged Alliance does.

- `units.scd`: 679 unit folders, 568 blueprints (`<id>_unit.bp`), 1,148 meshes (`.scm`), 474
  animations (`.sca`) and 3,276 textures (`.dds`).
- **364 units a player can make** ([`UnitBlueprint::playable`]: of the four factions, in the game
  rather than its campaign, built by something (an air transport by its factories'
  `TRANSPORTBUILTBY…` categories) or a commander, or made by upgrading such a unit): UEF 93,
  Cybran 97, Aeon 92, Seraphim 82, each about 26 tech 1, 31 tech 2, 26 tech 3, three or four
  experimentals, the ACU and a support commander. Every one is made by some builder, by its lists'
  categories, but those Forged Alliance makes only by upgrading the one below
  (`General.UpgradesTo`; no `BUILTBY…` category), as TA Reborn does (Upgrades, below): the tech 2
  and 3 factories, the tech 3 Kennel, the Hives of tech 2 and 3, and the Cybran tech 2 shield
  generator's four upgrades ([`UnitBlueprint::upgrade_only`], found by [`unit::relate`]: before
  converter version 12 these last seven were not made, and what upgrades into them offered no
  upgrade). Every one is then reached from its faction's commander, by builds and upgrades (UEF 14
  upgrades, Cybran 18, Aeon and Seraphim 12 each).
- Their first levels of detail hold 785,000 vertices in all (the Fatboy, UEL0401, the most: 15,100);
  194 walks and deaths.
- `projectiles.scd` (289 projectile blueprints, 48 meshes), `textures.scd` (539 build icons,
  1,249 strategic icons), `effects.scd` (2,827 emitter blueprints), `loc_US.scd` (the string
  table; the blueprints carry their English after each key, `'<LOC uel0201_name>MA12 Striker'`),
  `sounds/` (160 XACT banks).

## Blueprints

Lua tables (`UnitBlueprint { ... }`, read as data by [`lua`]). What the conversion uses, kept
typed in [`UnitBlueprint`] (and the whole table beside it):

| Section | Read | Note |
| --- | --- | --- |
| `Categories` | all | faction, tier (`TECH1`..`TECH3`, `EXPERIMENTAL`, `COMMAND`, `SUBCOMMANDER`), kind, and the `BUILTBY*` categories builders' lists name |
| `General` | FactionName, UnitName, BuildBones, UpgradesTo/From | |
| `Defense` | MaxHealth, RegenRate | |
| `Economy` | BuildCostMass/Energy, BuildTime, BuildRate, BuildableCategory, ProductionPerSecondMass/Energy, MaintenanceConsumptionPerSecondEnergy, StorageMass/Energy | a builder makes the units with every category of one of its `BuildableCategory` entries ('BUILTBYTIER1ENGINEER UEF') |
| `Physics` | MotionType, MaxSpeed (and reverse), MaxAcceleration, MaxBrake, TurnRate, BuildOnLayerCaps, Elevation, SkirtSize, RollOffPoints | speeds in ogrids a second, turns in degrees a second |
| `SizeX/Y/Z`, `Footprint` | sizes, MaxSlope | ogrids |
| `Intel` | Vision, WaterVision, Radar, Sonar, Omni radii; stealth, cloak, stealth fields, jamming | ogrids |
| `Air` | MaxAirspeed | |
| `Weapon` | per weapon: label, WeaponCategory, damage and its radius, Min/MaxRadius, RateOfFire, MuzzleVelocity, BallisticArc, salvo (MuzzleSalvoSize, MuzzleSalvoDelay, MuzzleChargeDelay), RackFireTogether, RackSalvoReloadTime and RackSalvoChargeTime, DoTPulses and DoTTime, ProjectileId, FireTargetLayerCapsTable, TargetRestrictOnlyAllow, the turret's bones (TurretBoneYaw/Pitch/Muzzle) and RackBones (rack, muzzles), its arcs and speeds, beams (BeamLifetime, BeamCollisionDelay), energy, CountedProjectile and MaxProjectileStorage, nukes' rings, ManualFire, WeaponUnpacks (WeaponUnpackAnimation and its rate, WeaponRepackTimeout, WeaponUnpackLocksMotion) | |
| `Display` | UniformScale, Mesh.LODs (or the game's own names), AnimationWalk and its rate, AnimationDeath, BuildAttachBone, MeshBlueprint | |
| `Wreckage` | MassMult, EnergyMult, HealthMult | |

A weapon's projectile (`projectiles.scd`, `<name>_proj.bp`, its `ProjectileId`; [`projectile`])
says what kind of shot it is (its `Categories`: a `STRATEGIC` or `TACTICAL` `MISSILE` is what
missile defences take), what a counted one costs to build (`Economy`: a nuke 12,000 mass and
1,350,000 energy over 324,000 of its silo's build power) and how it flies (`Physics`: its speeds,
`TrackTarget`, `TurnRate`). What a projectile splits into as it lands is its script's (beside its
blueprint: `OnImpact` making `numProjectiles` children; [`behaviour::fragments`]): the
Salvation's shell six, each of those six more.

What a unit's script switches off as it is made (`units/<id>/<id>_script.lua`;
[`behaviour::birth`]): its weapons' `OnCreate` and its own `OnCreate` and `OnStopBeingBuilt`, in
turn (`SetWeaponEnabled(false)`, `SetWeaponEnabledByLabel`, `EnableUnitIntel`,
`DisableUnitIntel`). Switched by the layer it stands on (an `if` there, or its `OnLayerChange`:
the Wagner's guns on land and torpedo under the water) counts as on. Off at birth in this copy:
the Seraphim commanders' missiles (an enhancement's), the toggled second guns (the sniper's, the
Cybran ships' and anti-air's ground guns), the Megalith's hack-peg launcher, the Cybran
commanders' stealth, cloak and sonar, the Seraphim scout's stealth and cloak, the UEF support
commander's jammer.

A blueprint names its meshes and textures, or the game's own names hold: level `k`'s mesh
`<id>_lod<k>.scm`, the first level's textures `<id>_albedo.dds`, `<id>_specteam.dds` and
`<id>_normalsts.dds`, the others' `<id>_lod<k>_albedo.dds`... A few borrow another's mesh
(`Display.MeshBlueprint`: the walls a prop's, URB3103 URL0101's) or have none (`<none>`: the
concrete pads).

Sizes: a mesh's units times `Display.UniformScale` are ogrids (the Striker, UEL0201: 0.57 by 0.58 by
0.84; its blueprint's `Size` 0.7 by 0.5 by 0.9).

## Meshes (`.scm`, version 5)

Little-endian. Every vertex is bound to one bone, as TA's pieces hold their polygons: a unit's
skeleton is its piece tree.

| Bytes | What |
| --- | --- |
| 0 | `MODL`, version (5) |
| 8 | where the bones are; how many have vertices; where the vertices are; where the extra vertices are (none); how many vertices; where the indices are; how many indices; where the info is and how long; how many bones in all (u32 each) |
| 64 | the bones' names, NUL-ended (after a `NAME` mark at 60, between `0xC5` padding) |
| bones | 108 bytes each: the inverse of the bone's rest pose in the model (4 x 4 floats, rows: the translation in the last), its place and turn relative to its parent (3 floats, then a quaternion w, x, y, z), where its name is (u32), its parent (i32, -1 the root), two words unused |
| vertices | 68 bytes each: place, normal, tangent, binormal (3 floats each, in the model at rest; the tangent and binormal run against the texture's u and v), two texture coordinates (2 floats each), four bone indices (u8: the first binds it) |
| indices | u16, three a triangle |
| info | text |

A bone's rest pose in the model is its parents' composed with its own ([`Mesh::rest_poses`]): that
matches the inverse the file keeps, bone for bone (held over every unit). Parents always come
before their children, not always depth first.

The axes are right-handed, y up; a unit faces +z, its right at -x (the commanders' `Right_` arms,
the Striker's muzzle forward of its exhausts): TA Reborn's own. A triangle's corners wind
anticlockwise about the normal seen from outside (99% of them; the rest degenerate or folded). No
triangle has corners bound to two bones.

## Models

Each unit's first level of detail becomes `objects3d/<id>.3do` with its surface
(`objects3d/<id>.surface`, docs/FORMATS.md), its paint three DDS textures in `textures/supcom/`:

- **Size:** a mesh unit is `Display.UniformScale` ogrids, an ogrid 32 TA pixels (twice the maps'
  16: a T1 tank about a TA tank's size, the player's choice). The meshes times their scale match the
  blueprints' sizes: the Striker 0.57 × 0.58 × 0.84 ogrids, 18 × 19 × 27 pixels.
- **Pieces:** a bone a piece, depth first (as a 3DO lists them), each laid along the model's axes at
  its bone's place at rest (its offset its place less its parent's), its vertices where they are at
  rest less that place: the model at rest is the mesh exactly, and a piece a script turns turns
  about the model's axes there, as TA's do, whatever turn its bone rests in. z is negated (a 3DO
  holds it the other way round) and each triangle's corners taken the other way round with it.
- **Floats:** 29 buildings (the air factories, the quantum gateways, radars, anti-air, point and
  missile defences, an energy storage) carry pontoons, their `Floatation` bones, which Forged Alliance hides (with
  every bone under them) where a building stands on land and shows where it floats. TA Reborn
  stands every structure but a floater (`Floater`, on the water alone) on the ground, on land or on
  the sea bed: their triangles are left out of the model and its far one (`model::floats`,
  `convert_leaving_out`), the bones staying pieces that draw nothing, and out of what of the
  building stands on the ground. Drawn, they hung under the buildings and lay under their wrecks
  (the units' own models at rest) as dark slabs (converter version 9).
- **Paint:** the colour, specular and team colour, and normal maps, each as large as Forged
  Alliance paints it, from 512 to 1024 texels a side, with every level (`textures::texture`,
  `ta_formats::dds::paint_side`): its 1024s keep their texels (145 of the 357 units' colour and
  specular maps, 71 normal maps: most buildings, the commanders, the larger ships and the
  experimentals), the Monkeylord's 2048s are taken at their 1024 level, its 512s stay as they are,
  and its 256s and smaller are enlarged to 512, twice each way at a time by a Catmull-Rom spline
  kept within the two by two texels nearest each new one (`dds::enlarge`: edges as sharp as the
  texture has them, where sampling between texels blurred them; whole numbers, the same on every
  computer). Forged Alliance's blocks are kept as they are wherever a texture has a level of the
  size taken; its DXT1 colour maps' blocks of three colours (two thirds of their blocks), which
  BC3's colour half cannot read, are given the same three colours as four-colour blocks where BC3
  can hold them (`three_as_four`: one end moved half as far again past the other, so that a third
  of the way is the halfway colour; encoded again, the halfway colour fell between the thirds),
  else encoded again. Halved to 512 as before version 10, a factory filling much of the screen at
  the classic camera's closest was drawn from a quarter of Forged Alliance's texels, each blown up
  over two pixels and more, DXT's 4 × 4 blocks and all. The specular and normal maps are BC3, the
  colour map BC1 (`textures::opaque`: the same colours, its alpha not drawn; half the bytes). The
  units are shaded as `Unit` (UEF), `Insect` (Cybran), `Aeon`, `AeonCZAR` (the CZAR alone) and
  `Seraphim` (each LOD's `ShaderName`): the Seraphim keep the player's colour in their colour
  map's alpha (their specular map's empty), which the converter moves into the specular map's, as
  the others have it. The CZAR's colour map is cut out where light runs through its hull, so it
  stays BC3, alpha and all. Each material's **finish** (docs/FORMATS.md; `textures::finish`) says
  which of them the game is to draw it as: the Seraphim's a lustre, the CZAR's energy, the rest
  paint ("Light", below). The normal
  maps are Direct3D's (x along u, y along v, down the picture): across the meshes' seams, where
  the two sides' texture coordinates run different ways, the normals they give agree best read
  so (the meshes' own tangents and binormals run against u and v).
- **Drawn:** the game holds a battle's paint in two arrays (docs/ARCHITECTURE.md, "Models with
  surfaces of their own"): the 1024s in one of their own with HD surfaces (1.3 MB a texture on the
  graphics card), else at their 512 level as every texture was before (a third of a megabyte), so
  a small graphics card at the Low level holds what it did. On a scene of the four factions'
  bases (each its three land factories, an air factory, power, extraction, a defence and four
  units) the paint takes 126 MB with HD surfaces, and 31 MB without, as before.
- **Light:** Forged Alliance lights its paint in its texels' own (gamma) space, by its map's
  lighting multiplier and sun (about 1.3 each on its maps): a lit face of the UEF's (`Unit`, the
  sky its specular map's red mirrors on top) some 1.6 times as bright as its texel, of the Cybran's
  (`Insect`, the sun taken twice) 2.3 times, and warmer (a dark red-brown sheen goes by the light's
  angle: their paint itself is a neutral black), of the Aeon's (`Aeon`, six tenths of the sun, the
  mirrored sky on top) and the Seraphim's (`Seraphim`, their look the sky they mirror) about as
  bright as it. TA Reborn lights a colour map as the colour of what is painted (a lit face about 1.3
  times it, in light's own measure), so the converter brightens each by its shader
  (`textures::paint_gain`: the UEF's 1.45 times, the Cybran's red, green and blue 2.25, 2 and 1.77
  times, the others as they are) by multiplying each block's two colour ends, Forged Alliance's
  blocks otherwise as they were made: drawn as they were, the UEF's and the Cybran's units were
  half as bright as in their game, and brightened evenly the Cybran a flat cold grey.
  A model's rim light, and its highlight when selected, go by its faces' own normals: lit by every
  turn of its normal map, a selected Commander was a pale haze, the ground seeming to show through
  it. Both art styles go by these rules (`unit.wgsl`):
  - **The player's colour** is laid on as Forged Alliance lays it (`laid_on`): the paint blended into
    it as far as the alpha says, in the measure both are painted in. Blended as light is, the
    Aeon's panels, marked by half over most of them, were a pale grey with an outline of the
    colour. On matte paint it is half as bright again as the player's colour is (`worn`; no channel
    past nine tenths, all three alike, so that it keeps its hue): Forged Alliance's light multiplies
    it as it does the paint, which only the converter could brighten for itself.
  - **What mirrors its surroundings** (the red, all of it from about nine tenths up) is a polished
    metal in the paint's own tint and the player's colour's, brighter than it is painted
    (`MIRROR_SILVER`, `MIRROR_COLOUR`), and ever less so the brighter that is. Forged Alliance adds
    the sky it mirrors, and a broad cool highlight, to the light on the paint: the Aeon's armour is
    painted a dark grey, and is silver in its game. Whitened as it used to be, metal showed the sky
    and no paint: silver-lilac Aeon units and white canopies on the UEF's aircraft.
  - **The Seraphim's lustre** (`lustrous`): their paint is nearly black and mirrors over three
    quarters of it. Forged Alliance never shows it the sun, only the shadows' cool light, and lays
    light over what is marked as the player's, from a picture read by how squarely the surface
    faces the eye: near white square on, bands of the colour and of a paler one beside it as it
    turns, dark slantwise, and bands again at the rim. TA Reborn draws black chrome
    (`LUSTRE_CHROME`) under a play of light of its own (`lustre`), worked out from the player's
    colour (nothing of Forged Alliance's picture is in it), which shows at night as it does in
    their game. A black player's lines are a dull gold, as there. Drawn as the others' polished
    metal, their mark a steady glow, the Seraphim were pale silver-blue.
  - **The CZAR's lights** (`running_lights`): where its colour map is cut out, a twentieth of it, in
    lines round its hull and rings, Forged Alliance slides a picture of energy across. TA Reborn
    runs waves and sparks of its own through them. They go out with the unit's other lights.

  The rest by the art style:
  - **Enhanced Classic** draws Forged Alliance's look: the specular map's green is how strongly a
    broad, cool sheen shines over the paint where the sun glances off it towards the eye (Forged
    Alliance's highlights on its units' metal, a power of 2 or 3 broad: what makes that paint read
    as metal).
  - **Reborn** finishes the paint as it finishes TA's (`surfaced_finish`), from what each map says
    rather than from Forged Alliance's light. Forged Alliance's artists painted its light into the
    paint (streaks of sheen over the panels, a blue cast in the UEF's greys) and laid its cool
    highlight over that: under Reborn's light, sky and reflections the two read as frost, the
    UEF's buildings a pale, washed-out blue-white, every panel line a row of white specks. So the
    greys lose most of their cast (gunmetal), the painted highlights rise on a shoulder (the light
    shines on the metal itself), and the paint is matte, as glossy as the green says over some six
    texels round each (its panels' gloss, not its outlines); the green's outlines (glossier than
    round about: the panels' edges) are worn to brighter, smoother bare metal. (Only cold greys lose
    their cast: the Cybran's warm black keeps its own.) The paint is lit by Reborn's
    physically based light as every model is (no cool sheen), and where it is magnified (a texel
    over a pixel and a half) its colour map is read through a Catmull-Rom spline of its four by
    four texels (`surface_sharp`), its panel lines staying sharp rather than blurring between
    texels.
  - **In the rain** (either style) the film of water that mirrors the sky over every wet model
    (`rain_film`) lies on the paint's faces rather than on its normal map's relief, mirrors the
    ground below the horizon as the paint's own reflection does, and is a third as strong as on
    TA's paint (`SURFACED_FILM`), as the selection's lift is: the paint wears it as TA's does,
    darker and with a sheen. Forged Alliance's normal maps are baked from finer models: on 134 of
    the 357 units more than a tenth of the painted texels turn more than 44 degrees off their
    faces (a fifth of the UEF's land factory's; its air factory's are nearly flat), so the film
    on them was grazing, near white, along every bevel and panel line, a building's sides seen
    from above mirrored the bright haze, and over the dark paint it all read as a white frost:
    the whiter as a shower passed and the sky cleared while the paint was still wet, the most at
    dawn and dusk.
- **Texture coordinates** run 0 to 1 (TA Reborn keeps them in 16 bits, and a texture's edge
  clamps): a triangle the mesh paints from a repeat of its texture is moved by whole textures to
  lie within it (the same texels), its corners copied where other triangles share them: 229 of
  them (4 in the far models). A triangle straddling the texture's edge cannot be, and is left as
  it is: 162 (59 in the far models), at most a few hundredths of a model's surface.
- **Pictures:** a unit's build picture (`unitpics/<id>.pcx`, 64 × 64, 24-bit) is its icon (`textures/ui/common/icons/units/<id>_icon.dds`, every unit has one) laid over the frame of its kind (`land_up.dds`, `amph_`, `air_`, `sea_`, by `General.Icon`), both over the dark grey of a build menu's panel as their alphas say (the frame's rounded corners and rim are see-through, white in its texels), as Forged Alliance's build buttons show it: all 357 within a step of the game's own icon over its frame. `--preview <dir>` draws a sheet of them a faction. Both interfaces show these pictures for these units (the modern one draws TA's units' portraits from their models instead): a portrait drawn before its model's paint was read stayed a dark silhouette in the build menu, and portraits drawn elsewhere (the unit viewer, a cockpit's screen) now wait for their paint.
- **Far off:** the second level of detail (339 units; 717,000 vertices in all against 107,000)
  keeps a few bones of the first's skeleton, its root renamed `lod1_<id>`: it is laid onto the
  first's pieces (a bone the piece of its name, or of the nearest of its parents with one), as
  `objects3d/<id>_lod1.3do`, which the first's surface names `far`. It is painted as Forged
  Alliance paints it, with its own level's paint (`<id>_lod1_albedo.dds` and the rest in nearly
  every blueprint, named without a folder: the blueprint's own), its far texture coordinates laid
  out for that paint alone: on the first's paint, as up to version 26, the Triad far off was a
  dark square, and every far model a little wrong. That paint keeps its own side (64 to 512,
  `textures::texture_as_painted`), the game enlarging it as it reads it; a far level naming the
  first's colour map is painted with the first's paint, and one with no colour map of its own is
  left out (the first model drawn far off too).

The 367 units' models come to 66 MB and their paint to 681 MB (375 MB before version 10, every
texture at 512; 27 MB of it the far models' own since version 27), made with their sounds in about
twenty seconds.

## Portraits

The import shows the units before any is made (the wizard's stage and the FACTIONS tab's cards;
docs/SUPCOM_MAPS.md, "The wizard, and UPDATE ALL"): pictures of them made in the launcher from the
player's own copy, kept nowhere (`ta_supcom::portrait`). A `Sitter` is a unit's mesh at rest in its own
paint; `sit` pictures it as high as asked, or as wide as it may be, from any side: a small painter on
the processor's cores, nine samples a texel, with a worn yard's light from the front, the light of its
faction's gate behind it, its own shadow on it, what it mirrors, how glossy it is and what of it glows
read off its paint as above, and the player's colour where that has it. The ground is clear but for the
light of what glows; `foot` tells where the unit stands in the picture and `cell` how large one of the
game's cells is there, so that units can be stood beside each other in their sizes. Some tens of
milliseconds each. To look at some: `TA_PORTRAIT_OUT=<dir> TA_PORTRAIT_UNITS=UEL0001,URL0402
[TA_PORTRAIT_HEIGHT=480] [TA_PORTRAIT_VIEW=<yaw>,<pitch>] cargo test --release -p ta_supcom --lib
portraits_of_the_installed_copy -- --ignored` (raw RGBA, its size in the file's name; pictures of the
game's art, for this computer only).

## Gameplay

Each unit becomes a TA unit (`units/<id>.fbi`, `scripts/<id>.cob`; `ta_supcom::factions::units`,
`script`, `faction`, made whole by `make`), its numbers Forged Alliance's at TA's scale:

- **Name:** its own (`General.UnitName`), else its description (most engineers, factories and
  economy buildings have no name of their own); where another unit of its faction of another tier
  has the same, its tier before it (`units::shown_name`: "T1 Engineer", "T2 Engineer", "T3 Land
  Factory"; a name's article giving way to it, "T2 Kennel", converter 14), as Forged Alliance's
  players say it: its menus tell tiers apart by their pictures'
  frames, TA's menus and cards by name. Units of one tier sharing a name keep it (the Cybran's
  Hives: the game shows an upgrade's step, "The Hive II"). Converter 13 and later; its wreck goes
  by the same name, never its id.
- **Health, costs, sight:** `Defense.Health`, `Economy.BuildCostMass` and `BuildCostEnergy`
  as they are; intel radii × 32 pixels.
- **Build time:** FA builds in `BuildTime / BuildRate` seconds, TA in `BuildTime /
  WorkerTime`: both taken ten times (`units::WORK`), so a unit takes as long as in FA and
  its builders' work stands beside TA's (a commander's 100 against TA's 300).
- **Mending:** a unit that mends itself (`Defense.RegenRate`, 15 of them: the commanders, the
  support commanders, the experimentals) has TA's `HealTime`, 100 / RegenRate (TA Reborn mends
  100 hit points every `HealTime` seconds).
- **Movement:** speeds × 32 / 30 (pixels a tick), turn rates in degrees a second to TA's
  angle units a tick (FA's own, however slow: the Atlantis's 12°), TA's movement classes by how
  it moves and its footprint, and the fields TA reads beside the class (hovercraft hover, ships
  float, submarines keep to deep water). An amphibian takes no class (TA's amphibious ones go
  no deeper than 100): its own `MaxWaterDepth=255` and `MaxSlope`, to the deepest sea bed. Land
  units take square footprints, as TA's do; a ship or a submarine a square of its footprint's
  area (a frigate's 2 by 6 ogrids, 4 by 12 cells, 7 by 7; a battleship 18; TA's ships stand on
  squares less than their length), its wreck blocking nothing, as TA's sea wrecks don't. A
  unit's speed by layer (`Physics.LandSpeedMultiplier`, `WaterSpeedMultiplier`, which its script
  sets as it changes layer) is TA Reborn's keys of those where not 1: the Salem at half speed on
  land (URS0201), the Megalith a quarter faster on the sea bed (XRL0403).
  Structures stand where their build layers let them: on land, afloat (`Floater`), or on the
  sea bed (extractors and hydrocarbon plants on deposits under water as well as on land). A
  structure on land stands on a footprint as wide as what of its model stands on the ground
  (`model::ground_extent`: what lies from a quarter of an ogrid under its foot to half an ogrid
  over it) where that is wider than its blueprint's (`units::fitted_footprint`; walls keep theirs,
  to stand in line): Forged Alliance's footprints are what its units may not cross, often smaller
  than the building (a point defence's 0.6 ogrids under a turret of a whole one), the ground round
  them levelled for them and kept clear (their skirts), while TA Reborn levels the ground drawn
  under a footprint alone, so a model reaching past its footprint ran into the hillside beside
  it, and its neighbours could be built into it. They stand on slopes as steep as TA's buildings
  do (`MaxSlope=10`), the ground drawn under them levelled and the slope taken up round them.
- **Aircraft** fly as FA flies them, at TA's scale (`Air`): their top speed `MaxAirspeed`; to it
  in a second and a half times their `KMoveDamping` over their `KMove` (an interceptor 1.5 s,
  0.36 px a tick², TA's Freedom Fighter's 0.35; a bomber 3, TA's Thunder 3.8; a transport 3.2),
  braking ten times as fast; a winged one turning at its `TurnSpeed` (radians a second: an
  interceptor 86° a second, TA's Freedom Fighter 84°; a bomber 40°), a hovering one at its
  `Physics.TurnRate`, else twice its `KTurn`. Gunships (`GROUNDATTACK`) and the hovering craft
  with guns (the CZAR) hover over what they attack (`HoverAttack`); fighters and bombers make
  passes.
- **Transports:** an air transport's attach bones (`…Attachpoint…`: small ones plain, `_sml` or
  `_Small`, on either side; medium `_Med`, large `_Lrg`) are its slots (TA Reborn's
  `TransportSlots`, docs/MODDING.md, `units::transport_slots`): the small first, then the medium,
  then the large, each class from its front to its back, its left before its right, so that they
  fill from the front side by side. A passenger takes a slot of its class (`Transport.TransportClass`
  as `TransportClass`: the tech 2 land units 2, the tech 3 and the commanders 3, the tech 1 none,
  1) and hangs under it where it is seen; a larger slot overlaps the smaller nearest it, so the T1
  transports carry six small units (eight the Seraphim's), two medium or one large, the T2 10 to 16
  small, the UEF's T3 28, as Forged Alliance's attach points let them. Unloaded, they are set down
  at once round the place, spread out as they rode. Its `TransportSize` is its largest slots' (TA's:
  footprints up to twice it). TA's own air transports, whose files name no slots, carry one, as
  TA's did (its Atlas says 5).
- **Economy:** power generators make energy as in FA; extractors switch on when built, cover a
  metal spot (three cells a side, as TA's), store nothing (as TA's) and extract as TA's (0.001),
  three times that at T2 and nine times at T3 (FA's 2, 6 and 18 mass a second); fabricators
  make metal from energy while on; radar and sonar stations (and sonar platforms) switch on when
  built and pay their upkeep while on, as TA's do. A hydrocarbon plant stands on a vent (the
  converted maps put one at each hydrocarbon point), every cell of its yard map a `G`, as TA's
  geothermal plants. A jammer's and a stealth field generator's upkeep is paid while it is on
  (switchable, on once built), remote viewing's while it views (Abilities, below), and a shield's
  while it is switched on (Shields, below). Upkeep for what TA Reborn does not play yet (a unit's
  own stealth and cloak) is left out with it: a stealthy unit is hidden from radar for nothing, as
  TA's are.
- **Weapons** (`weapons/supcom_<faction>.tdf`): up to eight slots, the most TA Reborn gives a
  unit (TA's three and five more: `Weapon4` to `Weapon8`). A commander's main gun goes first and
  its Overcharge second, as TA's D-gun (`commandfire`); otherwise the most damaging go first, an
  anti-air one kept where there is one. Weapons an enhancement brings, those the unit's script
  switches off as it is made (a toggled second gun keeps the one it starts with), dummies,
  anti-torpedo defences and weapons of a point a shot (the Galactic Colossus's tractor claws)
  are left out; a death weapon is what the unit explodes as. Ranges × 32, muzzle velocities ×
  32 (a missile's its projectile's top speed), splash diameters twice the damage radius × 32
  (FA's blasts deal their damage evenly to their edge: flak's edge 0.9), a nuke's inner damage
  over its outer radius. FA's minimum ranges are TA Reborn's (`minrange`, Abilities, below).
  Each sounds as in Forged Alliance (Sounds, below; TA's of its kind where the copy has none),
  and is drawn as TA Reborn draws its kind, looking as Forged Alliance's own (its muzzle flash,
  its shot's colours, its trail, its impacts, its projectile's own model: [Weapons'
  effects](#weapons-effects)).
- **Firing** as FA's rules fire it (its `lua/sim/defaultweapons.lua`: `units::cycle`): each time
  it fires one rack fires, in turn, or all of them (`RackFireTogether`); a rack fires its
  muzzles one after another `MuzzleSalvoSize` times, or all of them at once (`MuzzleSalvoDelay`
  0); it fires `RateOfFire` times a second, no faster than its muzzles' charges and delays
  allow, waits `RackSalvoReloadTime` and charges `RackSalvoChargeTime` once every rack has
  fired, and fires no faster than its energy comes (`EnergyRequired` at
  `EnergyDrainPerSecond`). A shot deals its `Damage` each of its damage over time's pulses
  (`DoTPulses`), as many times as its projectile splits into pieces, all the way down (the
  Salvation's 36), or as its beam hits (every `BeamCollisionDelay` and a tick for its
  `BeamLifetime`; a beam kept on, `BeamLifetime` 0, every such while it has a target: the CZAR's
  and the Galactic Colossus's). In TA's keys: a burst of the shots it fires each time, a reload
  giving FA's damage a second (in whole ticks, the damage taken a little up or down for them):
  every one of the 308 slots within half a percent of FA's. A shell's pieces land where it does,
  together (TA has no shells that split).
- **Missiles** its launcher builds and stores (`CountedProjectile`: the nukes, the subs' and the
  Hauthuum's strategic missiles, the tactical missile launchers, the anti-nukes) are TA's
  stockpile: each built at its projectile's price (`metalpershot`, `energypershot`) over its build
  time at the launcher's build rate (`reloadtime`: a nuke 300 s, an anti-nuke 240, a tactical
  missile 30), up to TA Reborn's ten. The strategic and tactical launchers' missiles fly as TA's
  strategic ones: upright out of the tube (a nuke for five seconds, topping out some 1,300 px over
  the ground; a tactical missile for three, some 670 px, about as high as TA's own
  `CORTRON_WEAPON`'s 770), then level across the map (`cruise`), half a turn a second, down onto
  their target from above; a nuke, without `tracks`, at the place it is sent (TA's nukes strike a
  place), a tactical missile homing on what it is sent at. A missile leaving its tube upright (an
  anti-nuke's too) leaves at 120 px a second at least, clear of the ground before it arms; where
  its muzzle still lies under the ground as it fires (once its weapon has unpacked: FA's silos
  open and lift their missile, the Aeon's lying 100 px down), from straight above it at the
  ground, the script lifting the muzzle there for the moment the missile leaves. A submarine fires
  its missiles from under the water (`firesubmersed`), from its hatches as they are. A missile flies long enough to reach as far as its range (a nuke's, the whole
  map) half again, with its climb to speed; a nuke at TA's nukes' 350 pixels a second at least
  (FA's leave their silo at a crawl and speed up on the way, which a TA missile cannot).
- **Tactical missiles not stored** (the missile trucks', the Flapjack's, the Viper's, the
  Serpentine's, the Ythisah's, the Spearhead's; the cruisers' and the submarines', `units::lofted`)
  leave upright too, as TA's missile trucks' and ships' rockets (`vlaunch`): FA's leave the
  launchers their trucks raise for them, or hatches in a deck, at a crawl, turning a few degrees a
  second, and their scripts turn them faster and faster as they near their targets
  (`SetTurnRateByDist`): up, over in a high arc and steeply down. In TA Reborn's keys: half a
  second's climb straight up (`weapontimer=0.5`, some 70 px), then an arc as high as its target is
  far (`trajectoryheight=1`, TA Reborn's: it tops out some two fifths as high and comes down at
  75° to 80°), homing on what it is sent at at half a turn a second (`turnrate=32768`: slower, sent
  at a target near its least range, one circled over it), at its projectile's speeds. (Sent off
  straight at their targets, they left the raised launchers level and glided in low.) A missile
  whose muzzle points more than 20° off straight up as it fires (unpacked, where its weapon
  unpacks) climbs along it instead: the Viper's and the Evensong's tilted rails, a launcher raised
  for its salvo (TA Reborn's `[LAUNCHDIRECTIONS]`, docs/MODDING.md: each such muzzle's way at
  rest, which the engine turns as the script has turned it).
- **Where shots leave, and which way:** every shot leaves the muzzle FA makes it at, in FA's
  order (rack by rack, `ta_supcom::factions::script::muzzles`). A turret's barrel aimed at its
  target sends its shot at it; a homing shot (a missile, a torpedo, an anti-air missile) out of a
  tube no turret pitches leaves the way the tube points and comes round onto its target, as FA
  sends every projectile off along its muzzle bone (`[LAUNCHDIRECTIONS]`, `factions::launch`: the
  Monkeylord's torpedo and anti-air tubes on its back, the Megalith's, the battleships',
  destroyers' and submarines' torpedo tubes: 106 muzzles of 31 units). A walker's torpedoes leave
  their tubes so in the water (FA fires them from the sea bed alone, its `FireTargetLayerCapsTable`
  naming nothing from the land; TA Reborn's walkers and amphibious tanks once in the water, wading
  at the shore too: `firesfromland=0`, `units::water_launched`, the Cybran commander's, the
  Wagner's, the Salem's, the Brick's, the Monkeylord's, the Megalith's, the Othuum's and the
  Fatboy's, whose torpedoes on dry land went into the ground beside it and hurt it); the torpedo
  bombers drop theirs at their target as TA's do; missile interceptors leave at their missiles, as
  ever. A missile drawn on its rail
  (`HideMuzzle`: the Viper's, the Evensong's, the Flapjack's, the Ythisah's, the
  Spearhead's and the Torrent's) is hidden as it leaves and drawn again as the next is
  loaded (its reload less its `MuzzleChargeDelay` on). A turret aimed with two barrels
  (`TurretDualManipulators`) pitches the second with the first, and one whose racks are slaved to
  it (`RackSlavedToTurret`) pitches them with it. The Torrent holds its missile tubes 55° up
  (`TurretPitch` with no `TurretPitchRange`). `cargo test --release -p ta_supcom --test
  installed_muzzles -- --ignored --nocapture` fires every weapon of every unit and sets each shot
  against FA's muzzle, posed from the `.scm` and the unpack (`TA_UNITS`, `TA_TEST_MOD`,
  `TA_MUZZLE_JSON`).
- **Arcs:** a turret turns as far as FA's does and no further, and fires within that arc alone
  (`FiringArc<n>`, docs/MODDING.md; `units::arcs`): its `TurretYaw` either side of its
  `TurretYawRange`, widened by its `FiringTolerance`, counted from the way its yaw bone points at
  rest (FA's `weapon.lua` `SetupTurret` gives its aim that arc, `GetTurretYawMinMax`), a positive
  yaw towards +x as TA Reborn counts headings. The Fatboy's front guns rest pointed out over their
  own sides and lean 20° forward of them, its rear guns 30° back (`FiringArc1=70 102`,
  `FiringArc2=120 112`, `FiringArc3=-70 102`, `FiringArc4=-120 112`): at a target off one side the
  two on that side fire and the far pair holds, ahead or astern the pair at that end, and at the
  quarters a third reaches round the bow or the stern, as Forged Alliance's ranges let it; none fires
  across the middle of the hull, and no shell of theirs bursts on the unit on its bay. A ship's rear
  turrets, resting astern, cover what is astern; the Monkeylord's laser turrets, resting forward,
  lean out over their own sides. A weapon slaved to its unit's body (`SlavedToBody`: the ships'
  turrets; the Riptide's guns; the Aurora's, the Blaze's, the Fervor's and the Galactic Colossus's;
  the Selen's, the Zthuee's, the Usha-Ah's and the Ythotha's; the Megalith's) turns its unit,
  standing, to bring its target round (`SlavedToBody<n>`), as near its front as FA's
  `SlavedToBodyArcRange` says (`SlavedToBodyArcRange<n>`: as a rule its `TurretYawRange` less 5;
  the Riptide's 5, the Ythotha's 30, the Megalith's 50, the battleships' 140 to 160): the Ythotha
  faces its target squarely enough for its eye and both arms to bear, not only the arm that turned
  it, and a ship keeps its target off its stern. 61 weapons of 29 units have arcs (40 of
  them slaved); those that turn all round (a `TurretYawRange` of 180) have none, and nor do the
  aircraft's, which fly as TA's do, their guns firing all round. In every unit given arcs some
  weapon reaches any way round from it, so an attack order never leaves one standing unable to fire
  (the ships' and walkers' by turning).
- **Whom shots spare:** no weapon hurts its own unit (`noselfdamage=1`: FA's `DamageSelf`, which
  none of its blueprints gives, is off), and shots pass through friends where FA's
  `CollideFriendly = false` says so, as nearly all do (`collidefriendly=0`: 366 of the 367 weapons
  in slots); friends near where they burst still take their blast, as TA's do. Without them the
  bombers of every faction took their own bombs' blasts, the Fatboy its torpedoes', shells burst
  on the tank beside the gun, and in eight 40-minute battles units hurt themselves 1,755 times.
- **Missile defences** take what FA's take (TA's `interceptor` and `targetable` as classes,
  docs/FORMATS.md): strategic missiles (`STRATEGIC MISSILE` projectiles) `targetable=1`, the
  anti-nukes (`TargetRestrictOnlyAllow = 'STRATEGIC MISSILE'`) `interceptor=1`; tactical missiles
  (`TACTICAL MISSILE`: the launchers', the missile trucks', the cruisers') `targetable=2`, the
  tactical missile defences and ships' point defences (`'TACTICAL MISSILE'`, `'TACTICAL,MISSILE'`)
  `interceptor=2`, at their own rate of fire and unstocked. A defence fires once a missile is
  within its range (`MaxRadius`, as FA's), its shot leaving at full speed: its projectile's, and
  at least the Seraphim's 2,880 px a second (`COUNTERMEASURE_SPEED`): the Cybran zapper is a beam
  and the Aeon's flares draw missiles onto them, which TA Reborn's interceptors do not do (each
  flies at the missile it takes), and at the flares' 160 px a second one never caught a tactical
  missile coming down at 384.
- **Anti-air** homes on its aircraft (TA Reborn's guns lead nothing: an unguided shot at where a
  plane is now misses it), `toairweapon`: missiles at their projectile's speeds and turn (TA's
  missile towers' turn at least), guns and flak as homing shots, flak bursting over its real
  area. Anti-air that takes on aircraft alone in FA (`units::aircraft_alone`: its
  `FireTargetLayerCapsTable` names `Air` from every layer, as the anti-air towers', 2104, 2204 and
  2304 of each faction, mobile and ships' anti-air; or its `TargetRestrictOnlyAllow` is `AIR`, as
  the aircraft's guns and missiles, the interceptors' among them, whose layers name the land as
  well; and the Cybran support commander's missiles in the slot its enhancement fills: all 108
  anti-air weapons, on 66 units) takes none but aircraft in flight on, by order too
  (`OnlyTargetCategory<n>=VTOL`, docs/MODDING.md): told to attack a tank, a ship or the ground, its
  order ends and it holds its fire. `toairweapon` alone kept TA's rule, its own choice of targets
  aircraft but an attack order firing it at anything, and the towers fired on the land units and
  the ground they were told to attack. A missile defence names none (its `Air` the missiles it
  shoots down; TA Reborn's interceptors take nothing else). A weapon that shoots no aircraft in FA
  (its `FireTargetLayerCapsTable` names no `Air`)
  and could hit one in TA Reborn (a straight shot, a laser, a guided missile) takes aircraft
  last (its slot's bad targets, `VTOL`: TA's rule, bad targets last), and a unit none of whose
  weapons shoots aircraft chases none (`NoChaseCategory=VTOL`).
- **Weapons that unpack** before they fire (`WeaponUnpacks`, FA's `lua/sim/defaultweapons.lua`:
  its `WeaponUnpackingState` and `WeaponPackingState`) play their unpack animation
  (`WeaponUnpackAnimation`, at `WeaponUnpackAnimationRate`) in their script, as keys of the model's
  pieces (`factions::anims`, its frames thinned to those a straight line between their neighbours
  misses by more than a quarter of a pixel or half a degree, `script::kept_frames`): told to aim,
  the script raises the launcher (opens the silo's doors, sets the artillery's feet down) and
  answers only once it is done, so the weapon fires no sooner; its target gone (TA Reborn's
  `TargetCleared`, else found so by its restore, which asks every half second after its last aim,
  `TARGET_ID`: the engine says nothing of an ordered target gone), or a counted missile launched,
  it waits its `WeaponRepackTimeout`, turns its turret back to rest and plays the animation back;
  aimed again meanwhile, it unpacks from where it is (an aim waiting on its unpacking declines
  once it starts packing up). In the script, not
  as a clip the game draws: the simulation runs it, so it takes the same time on every computer,
  and what it moves carries the muzzles (the Flapjack's missiles leave its raised launcher) and the
  turrets the weapon aims. Each step moves a piece from one frame's key to the next at the speed
  that takes the step's time, so the pieces start at the first frame's keys, put there as the unit
  is made (`PackedPose`: as Forged Alliance's animator holds them once it has unpacked; the
  Suthanus's first frame has its torso 4 px off the model at rest), and the turns a weapon's aim
  gives its turrets are the aim's, which the animation leaves be (turned back to rest before the
  animation plays back, they would be at none of its keys): from anywhere else, at those speeds, a
  piece would come to its key long after its step, the unit unpacking (and held still) all that
  while. A weapon that locks its unit's motion (`WeaponUnpackLocksMotion`: the
  tech 3 mobile artillery of three factions, the Scathis, the Aeon sniper bot) holds its unit still
  from the moment it starts unpacking until it is packed up (`IMMOBILE`, docs/MODDING.md), declines
  to aim while the unit is on its way, and packs up as soon as the unit is told to go somewhere,
  firing nothing meanwhile, then lets it go (FA's `PackAndMove`). The missile trucks lock nothing:
  told to go, they drive with their launchers raised, firing on a target still in reach, and pack
  up a second after losing it, as in Forged Alliance. 15 weapons unpack so: the Flapjack (UEL0111, 3.3 s) and
  the Spearhead (XEL0306, 1.5 s), the four factions' tactical and strategic launchers but the
  Cybran tactical one, the Aeon tactical defence, the artillery, the Scathis (16.7 s) and the
  sniper bot; the parts a building's own clips move as it works are left to them (the Aeon
  strategic launcher's arm, held open by its opening). Those that unpack without an animation
  (phalanx guns spinning their barrels up, the commanders' missiles) fire at once, as before; the
  Yolona Oss names the Aeon silo's launch sequence, whose bones its mesh has not.
- **Factories' ways out** (`[EXITS]`, docs/MODDING.md; `units::exits`), from their roll-off points
  (`Physics.RollOffPoints`): FA builds a unit on its factory's build platform, at the bone its
  blueprint attaches units to (`BuildAttachBone`, as high as the platform's floor), the bone turned
  by the roll-off point's `UnitSpin` towards the point nearest the factory's rally point, and once
  it is done sends it there, off the platform (`FactoryUnit:CalculateRollOffPoint`,
  `CreateBuildRotator`, `RollOffUnit`). Each point is a way out: where it leads (past the
  footprint, as TA Reborn lets the unit go once out of it: along the way from the pad to 48 px past
  it where FA's point is nearer), the heading a unit built for it faces (the build bone's own at
  rest and the `UnitSpin`: the Cybran quantum gateway's bone rests turned half round), and its ramp,
  measured from the model under the way (`model::floor_under`): how far the platform keeps its
  height, and where the ramp meets the ground. The land factories' units leave to either side, down
  their ramps (the UEF land factory's platform 16 px up, level 36 px out and on the ground 60 px
  out), the naval factories' along their docks, the quantum gateways' out of their front or back.
  A unit whose blueprint forces its spin (`Display.ForcedBuildSpin`: the transports and the UEF's
  gunships, nine aircraft) faces that way while it is built, whichever point it takes
  (`BuildHeading`, docs/MODDING.md; the air factories' build bones all rest facing the front): the
  Star Lifter, longer than the platform is deep, lies along it rather than through the factory's
  back. The factories are solid (`YardMap` all `o`): no other unit walks across their platforms. Before
  version 11 a unit was built facing the factory's front, dropped through the platform to the
  ground as it was done and drove out of the front through the factory's walls, as TA's plants
  send theirs.
- **A crawling bomb** (the Fire Beetle, its `Kamikaze` weapon) is TA's: `Kamikaze=1`, blowing
  itself up as its blast (`SelfDestructAs`) within its weapon's reach of an enemy
  (`KamikazeDistance`).
- **Scripts:** made by an assembler (`ta_formats::cob::Assembler`). A turret turns its yaw bone
  to the target's heading less the heading it rests at, and pitches its pitch bone about the
  axis square to the way it rests (an x turn and a z turn: exact for guns resting ahead,
  behind or to a side, close for the rest; 71 of the 259 turrets rest turned), less the pitch it
  rests at; muzzles take turns, a rack kicking back along its barrel a tick after the shot of its
  last muzzle has left (the engine makes the shot where `Fire` leaves its muzzle up to its first
  wait: kicked first, shots left from 8 px down the barrels; FA's rack recoils after its salvo,
  the Triad's three barrels on one slide once). The first three weapons answer
  TA's functions (`AimPrimary`... `FireTertiary`), the fourth to the eighth the numbered ones
  (`AimWeapon4`... `FireWeapon8`). Each weapon's turrets turn
  back to rest twice the longest reload after its last aim, by a restore of its own that any
  weapon turning the same pieces stops when it aims (a weapon that unpacks packs up instead, its
  target gone: below). Engineers and commanders lift their build
  stance and spray from their build effect bones, and reclaim; a weapon turning the pieces the
  build turns (a commander's torso) declines to aim while it builds, as TA's Commander's does,
  and leaves them to the build; factories open their yards and build on the bone their blueprint
  attaches units to. Fresh units hide what their enhancements show, and all under it. A rack
  kicks back as the last muzzle on it fires, once its shot is away.
- **Builds:** each builder's build lists matched against the units' categories. A commander
  builds its own tier (`BUILTBYCOMMANDER`), not what FA keeps from it until its engineering
  enhancements (`BUILTBYTIER2COMMANDER`, `BUILTBYTIER3COMMANDER`: the Cybran commander's
  Engineering Station), which add it to its menu (below); a factory builds units (the
  buildings its lists name are its own upgrades, in place). A building FA makes only by
  upgrading the one below (no builder's lists reach it: the tech 2 and 3 factories) is on no
  builder's menu: it is made by upgrading, as in FA. A builder's reach is its
  `Economy.MaxBuildDistance` at 32 px an ogrid (the commanders' 10 ogrids, 320 px, five times TA's
  Commander's), and every builder works only on what it has a clear line to over the ground
  (`BuildLineOfSight`, docs/MODDING.md): within its reach, a hill or ridge in the way sends it on
  for its work until it has it in sight (the Commander had built through The Pass's ridge). An
  engineering station (the Kennel, the
  Hive: `ENGINEERSTATION`) works round it by itself whenever it has no orders, as Forged Alliance's
  do (`DefaultMissionType=AssistPatrol`, docs/MODDING.md): it helps build what its player is
  putting up within its reach (a frame, a factory's unit, a building upgrading in place), else
  mends the damaged units of its side and its allies there, else reclaims the wreckage there; the
  player's orders come first. It works with its own beams, at its own build power (the tech 2
  Kennel's 20; the Hives' 15, 25 and 35), as far round it as its drones look for work (the Kennel's
  `AI.GuardScanRadius`, 15 ogrids, 480 px) or its `MaxBuildDistance` (the Hives' 15, 20 and 25
  ogrids). The Kennel's drones (`XEA3204`, its `Economy.EngineeringPods`: one, two on the tech 3)
  are made with it (TA Reborn's `[DRONES]`, docs/MODDING.md; `units::station_drones`): at their
  `PodAttachpoint`, guarding it and helping with what it works on within their 480 px, made again
  after a loss in their build time at the station's build rate and at their price, as Forged
  Alliance's `TPodTowerUnit` makes them, and going to the tech 3 Kennel it upgrades into. Told to help
  a unit where Forged Alliance lets it (`CommandCaps`' guard: the tech 3 Kennel and the Hives). An
  air staging platform repairs the aircraft landed on it, as TA's repair pads do (`IsAirBase`). A
  factory that moves (the Fatboy, the carriers, the Atlantis, the Tempest, the CZAR:
  `units::mobile_factory`) is one in TA Reborn too (`MobileFactory`, docs/MODDING.md): its menu its
  units, built from a factory's queue on itself, at the bone its script builds at (its
  `BuildAttachBone`: the Fatboy's `Build_Attachpoint`, the Cybran carrier's `Attachpoint`, the
  others' their root or theirs), standing still (`BuildStanding`: FA's are busy from a unit's start
  until it rolls off, and its AI parks its Fatboy to build; sent off mid-build, the unit waits on
  it until it stops; it starts a unit and builds on it only with its script's build stance up,
  the Fatboy's once its bay is open; the Fatboy builds nothing on the sea bed, where its script
  restricts it), set
  down behind it once done, or taking off from it and
  flying clear of it, behind it (made inside a carrier's hull, it does not stay there); those that
  are air staging platforms (the carriers, the Atlantis, the CZAR, the Fatboy) repair the aircraft
  landed on them as well (`IsAirBase`). A drone (`POD`) helps and mends with its build power, with
  what its unit builds and mends, and has no menu of its own. The menus (`download/supcom_<faction>.tdf`) put buildings
  before units, the lower tech first, economy, factories, defences, then the rest; the same lists
  are the computer players' (`[CANBUILD]`).
- **Upgrades** (`faction::upgrade_of`): a unit whose `General.UpgradesTo` names a unit of its
  faction that is made, and that has build power to upgrade with (`Economy.BuildRate`), says
  `UpgradesTo` (docs/MODDING.md): the tech 1 factories into the tech 2 and those into the tech 3
  (land, air and naval), the extractors (tech 1 into 2 into 3), the radars (into the omni
  sensor), the sonars (into the tech 3 sonar platform), the shield generators (the UEF's and the
  Seraphim's tech 2 into tech 3, the Cybran's through its four upgrades) and the engineering
  stations (the Kennel of tech 2 into tech 3, the Hive of tech 1 into 2 into 3): 56 in all (what
  the others name is no unit a player makes). One whose next form stands on more ground (the Cybran
  tech 1 land factory's tech 2, a row longer) upgrades while no other building is in the way. A building
  that builds nothing else gets its `BuildRate` as its `WorkerTime` for it; a fabricator, which
  names an upgrade and has none, never upgrades (nor does it in FA). An upgrade takes what FA's
  does: the new unit's build time at the old one's build rate (a tech 1 land factory into the tech
  2 in 80 s, that into the tech 3 in 210 s; a tech 1 extractor into the tech 2 in 90 s, that into
  the tech 3 in about 190 s; the tech 2 Kennel into the tech 3 in 100 s), at the new unit's price. A factory makes nothing while it upgrades,
  an extractor extracts on, a radar watches, as in FA.
- **Enhancements** (`factions::enhance`; the unit file's `[ENHANCEMENTS]`, docs/MODDING.md): the
  commanders' and support commanders' `Enhancements`, each with its slot, prerequisite, price and
  build time (FA's times ten, as a unit's: the UEF's tech 2 suite takes its commander 90 s), and
  its button's picture (`unitpics/<unit>_<id>.pcx`), in the order of their ids. What each does is
  read from its blueprint and from the unit script's `CreateEnhancement` branch for it (as data):
  health and mending (`NewHealth`, `NewRegenRate`; a chain's adding up, as FA's buffs stack, an
  engineering suite's replacing the one before, as its buff does), build power (`NewBuildRate`,
  the difference from the unit's own), the units FA keeps from a commander until then
  (`BuildableCategoryAdds`, a suite past the first keeping the first's), weapons switched on
  (`EnabledByEnhancement`, or the script's `SetWeaponEnabledByLabel`: in slots past the unit's own,
  empty on a fresh unit; switched off by a later one in the chain, as the UEF's Billy takes the
  tactical launcher's place), the main gun changed (`NewMaxRadius`, `NewRateOfFire`, the damage and
  its radius: a weapon of its own in the gun's slot, the Overcharge reaching as far), sight, an
  omni sensor's radius as radar and sonar, sonar, stealth and cloak the script switches on. The
  script shows the bones an enhancement's `ShowBones` names, and all under them, once it is
  installed (`SetEnhancement`). And what TA Reborn's abilities make playable (Abilities, below):
  the radar jammer (`NewJammerRadius`, at its upkeep), the resource allocation systems (what they
  make, their own figures: the advanced system's are the whole, not added to the first's), the
  regeneration auras, the EMP Burst (the gun its script gives its stun, a weapon of its own in the
  gun's slot: installed beside the Disintegrator Amplifier, whichever of the two was installed last
  fires), the Chrono Dampener and the shields (Shields, below: the commanders' and support
  commanders' personal shields, the Aeon's heavy ones, the UEF's Shield Generator Field). 74
  enhancements are played, on the four commanders (the UEF's 12, the Cybran's 9, the Aeon's 11, the
  Seraphim's 12) and their support commanders (8, 8, 7 and 7). The Personal Teleporter (its script's
  `AddCommandCap('RULEUCC_Teleport')`) is TA Reborn's teleport (`CanTeleport`, docs/MODDING.md) at
  Forged Alliance's charge for the unit (`InitiateTeleportThread`: its `BuildCostMass` times its
  `Economy.TeleportMassMod` and its `BuildCostEnergy` times its `TeleportEnergyMod`, that energy
  times its `TeleportTimeMod` in seconds: the Aeon commander's 150,000 energy over 15 s), wherever
  it goes; the pods (what its script makes, `CreateUnitHPR`: the UEF commander's C-D1 and C-D2
  Shoulder Drones, its support commander's Engineering Drone) are TA Reborn's drones (`[DRONES]`),
  made at the bone the enhancement's effects start at, guarding the commander within how far they
  look for work (10 ogrids), made again after a loss in their build time at the commander's build
  rate and at their price (Forged Alliance takes the enhancement back instead), the second over the
  first keeping both. Left out, with what TA Reborn does not play yet: the Sacrificial System: one
  none of whose effects is played is not offered, nor one needing such another. FA's "Remove"
  enhancements are TA Reborn's own removal (at once, for nothing).
- <a id="adjacency"></a>**Adjacency** (`crate::adjacency`; the unit file's `[ADJACENCY]` and `AdjacencySize`,
  docs/MODDING.md): what a structure gives the structures of its player beside it, as Forged
  Alliance's do, read when the factions are made from the player's own copy
  (`lua/sim/AdjacencyBuffs.lua` in `lua.scd`, as data: none of it is kept here). A structure's
  blueprint names a table (`Adjacency = 'T1PowerGeneratorAdjacencyBuffs'`), the table its buffs,
  and each buff the structures it reaches (`EntityCategory = 'STRUCTURE SIZE4'`) and what it adds
  to them (`Affects = { EnergyActive = { Add = -0.0625, Mult = 1.0 } }`): each becomes a bonus of
  the structure's unit file, its `Affects` TA Reborn's name for what it changes, its `Add` the
  game's, its `Size` the size class it reaches, any other category it names (`ARTILLERY`) its
  `Category`, which the structures with it carry in theirs. Every structure with a size class
  (`SIZE4` to `SIZE20`: 183 of them) says it as `AdjacencySize`; the engineering stations, walls
  and pads have none, and take nothing. 44 structures give bonuses, of the game's eleven tables:

  | Table (the structures) | What it gives the structures beside it |
  | --- | --- |
  | Power generators of tech 1, 2 and 3, hydrocarbon plants | Their build energy (`EnergyActive`: builders, upgrading structures and silos), upkeep (`EnergyMaintenance`), weapons' shot energy (`EnergyWeapon`) and, to artillery of size 4, reload (`RateOfFire`) cut: by a share of the receiver's size for tech 1 (−6.25% to size 4 down to −1.25% to size 20: a size 16 factory −1.5625%), −12.5% for tech 2 and hydrocarbon, −18.75% for tech 3 (−5% and −7.5% for weapons) |
  | Mass extractors of tech 1, 2 and 3 | Their build metal (`MassActive`) cut, −10%, −15%, −20% to size 4 down to a fifth of that to size 20 |
  | Mass fabricators of tech 1 and 3 | Their build metal cut, −2.5% to size 4 down; −7.5% |
  | Energy storage | Their energy made (`EnergyProduction`) raised, +12.5% to size 4 down to +2.5% to size 20 |
  | Mass storage | Their metal made (`MassProduction`: extraction, fabrication) raised, +12.5% to size 4 down |

  As Forged Alliance's buffs, every neighbour's share is summed (a factory with nine tech 1
  generators along its sides builds for 14% less energy; an extractor with mass storage on its four
  sides makes 50% more). In TA Reborn two structures touch where their footprints meet along an
  edge (not at a corner alone, nor a cell apart), both finished, of one player; Forged Alliance's
  wider footprints (its skirts) keep as many of its smallest structures round another as its size
  class says (`SIZE4`: four, one a side), TA Reborn's footprints are what of the model stands on the
  ground and pack closer (a tech 3 extractor's three cells a side take two storages on each), so a
  structure takes bonuses from no more neighbours than its size class: those touching it along the
  most of its edge first. Every bonus is paid where Forged Alliance pays it: the time a build takes
  is as long, what it costs less (a frame given up, or a unit taken apart by its side, gives back
  what was paid for it); upkeep, what
  is made, a shot's energy, a reload. Forged Alliance's own quirks are kept: its tech 2 generators'
  build bonus to size 20 is a tenth of the others' (−1.25%), and its generators' reload bonus goes
  to artillery of size 4 alone (the tech 2 artillery and the Salvation), the tables naming no other
  size of it. Not played: the adjacency's effect beams (TA Reborn draws its own link across the
  seam, and the bonus in the hover card, the selection's details and on the information page; and
  its beams since converter version 18: [Weapons' effects](#weapons-effects)).
- **Abilities** (`factions::abilities`; TA Reborn's own, docs/MODDING.md, "Abilities"), from the
  blueprints and the scripts (`crate::abilities`, read as data):
  - **Minimum ranges**: a weapon's `MinRadius` ×32 (`minrange`), 64 weapons: the artillery (the tech
    3 artillery's 150 ogrids, 4,800 px: on TA's smaller maps it reaches far but not near), the
    tactical and strategic missiles (the subs' nukes, 4,096 px), the commanders' guns (an ogrid).
    Not a missile defence's (TA Reborn's interceptors take what comes into their coverage), nor an
    aircraft's (its bombs and passes come as near as its runs take it).
  - **Weapon toggles** (`[TOGGLE]`): the weapons a unit's `OnScriptBitSet` switches on for its
    weapon toggle's bit, in slots of their own after its own and its enhancements', those it
    switches off emptied, each slot with its own targets: the Seraphim sniper bot's Sniper Gun
    (XSL0305), the Cybran Sky Slammer's and Siren's Ground Gun (URL0104, URS0202), named after
    the weapon's label; and the share of its speed the script sets there (`SetSpeedMult`, its
    numbers' product, the blueprint's share by layer counted as one: `abilities::WeaponToggle`'s
    `speed`), the toggle's `SpeedMultiplier`: the sniper walks at three quarters of its speed in
    sniper mode (`SpeedMultiplier=0.75`), as FA's does.
  - **Stealth fields and jamming**: `RadarStealthFieldRadius` and `SonarStealthFieldRadius` ×32
    (`RadarStealthField`, `SonarStealthField`: the four stealth field generators, the Deceiver, the
    Mermaid, the Cybran sonar platform), `JamRadius` (its table's `Max`) ×32 as TA's
    `RadarDistanceJam` (the Thunderhead, the Sparky, the Wailer; the UEF support commander's by its
    enhancement), where the script does not switch them off at birth, their upkeep paid while on.
    Forged Alliance's jammers scatter false blips over the enemy's radar and hide nothing; TA
    Reborn's, as TA's, hide what is near them (a frigate's 70 ogrids, 2,240 px).
  - **Remote viewing**: `Intel.RemoteViewingRadius` ×32 (`RemoteViewRadius`) at its upkeep
    (`RemoteViewEnergy`): the Eye of Rhianne (XAB3301) sees 800 px round any place for 5,000 energy
    a second. Not the Seraphim commander's, whose script switches it off
    (`DisableRemoteViewingButtons`). Its opening drain (`InitialRemoteViewingEnergyDrain`) is not
    played.
  - **Stuns**: a weapon's stun buff (`Buffs`, `BuffType = 'STUN'`) as `paralyzetime` (its
    `Duration`), `paralyzeradius` (its `Radius` ×32; none, the unit hit alone), `paralyzeonfire`
    (`OnFire`) and `paralyzeexempt` (what its `TargetAllow` and `TargetDisallow` leave out, in the
    categories the factions' files carry: `STRUCTURE` for `MOBILE` alone, `LEVEL3` for `TECH3`,
    `EXPERIMENTAL`, `COMMANDER` for `COMMAND`; the factions' structures and experimentals carry
    `STRUCTURE` and `EXPERIMENTAL` for it): the Medusa's shells (3 s), the Shimmer's bombs (1.5 s),
    the Dragon Fly's EMP cannon (2 s), the Cybran nukes (15 s, 3 s the sub's), the EMP Burst (6 s, a
    gun its script switches its stun off at birth and the enhancement back on: `DisableBuff`,
    `ReEnableBuff`), the Chrono Dampener (3.5 s round the commander every 5 s, at 200 energy a
    pulse; a weapon of a point a shot, now played for its stun).
  - **Regeneration auras**: an enhancement's `Radius` ×32 with `RegenPerSecond` (a share of each
    unit's most health a second) and `RegenCeiling` (the most a second): the Seraphim commander's
    Restoration Field (480 px, 0.56%, 75) and Rapid Restoration Field (800 px, 1.1%, 200). Forged
    Alliance's mend the commander's own mobile units; TA Reborn's every unit of its side but itself.
  - **Resource allocation**: an enhancement's `ProductionPerSecondMass` and
    `ProductionPerSecondEnergy` as its `MetalMake` and `EnergyMake`: the commanders' systems (the
    Aeon's 18 and 2,700, advanced 36 and 5,400).
- **Shields** (`factions::shields`; TA Reborn's own, docs/MODDING.md, "Shields"), from a unit's
  `Defense.Shield` (made as it is finished: its `ShieldSize` some, its `StartOn` not false) and a
  shield enhancement's own keys: `ShieldMaxHealth` (`ShieldHealth`), `ShieldRegenRate`
  (`ShieldRegen`) from `ShieldRegenStartTime` seconds after a hit (`ShieldRegenDelay`),
  `ShieldRechargeTime` (Forged Alliance's defaults where one is missing). A personal shield where
  Forged Alliance makes one: `PersonalShield = true` (the Obsidian, the Titan, the UEF commanders'
  enhancements), the units its abilities call a personal shield (the Harbinger's ball, as wide as
  itself, its overkill passed to it) and an enhancement naming no size (the Aeon's and Seraphim's
  commanders'). Else a bubble: Forged Alliance's is a ball `ShieldSize` across, its middle
  `ShieldVerticalOffset` over the unit's foot (under it, for all of the factions'); TA Reborn's is a
  dome round the unit's foot as wide as that ball where it meets the ground and as high as it rises
  over it, ×32 both (`ShieldRadius`, `ShieldHeight`: the UEF's tech 2 generator 405 px across and
  320 high, the Bulwark's flat dome 1,061 px across over its fleet). The unit's upkeep
  (`MaintenanceConsumptionPerSecondEnergy`), which pays for its shield alone, is its
  `ShieldEnergyUse` (an enhancement's own), taken while the shield is switched on; a unit whose
  shield has a switch (`ToggleCaps`' `RULEUTC_ShieldToggle`: every one of the factions') is
  `OnOffable` and on once built, its shield down and costing nothing switched off. 20 units have
  shields of their own: the shield generators (two a faction, the Cybran's five), the mobile shield
  generators (UEF, Aeon, Seraphim), the Bulwark and the Continental (bubbles), the Fatboy (a bubble
  round it as it goes), the Obsidian, the Titan and the Harbinger (personal); and 9 enhancements.
  Forged Alliance's shields come back after a drain in five seconds (`ShieldEnergyDrainRechargeTime`):
  TA Reborn's all do. Not played: their meshes and impact effects (TA Reborn draws its own dome),
  `RegenAssistMult` (engineers speeding a shield's regaining), the anti-artillery shields (none a
  player makes).
- **Sides:** `gamedata/sidedata_supcom.tdf` adds UEF, CYBRAN, AEON and SERAPHIM to the game's
  sides (a side add-on: docs/MODDING.md), each with its commander, drawn in Arm's panels (the UEF
  and the Aeon) or Core's (the Cybran and the Seraphim). They have no interface pages of their
  own: the classic interface lays their build menus out as the pages of the side whose panels they
  wear (its Commander's first build page, six pictures to a page, the page arrows under them), and
  takes its orders and main pages from that side too.
- **Emblems** (`anims/supcomlogos.gaf`, made by `factions::emblem`): each side's emblem in the
  classic interface, where it shows Arm's and Core's (at the top left, and in the unit bar for the
  unit selected), kept as TA keeps its own (`logos.gaf`'s `Arm32Lt`): an entry a side (`UEF32Lt`,
  `CYBRAN32Lt`, `AEON32Lt`, `SERAPHIM32Lt`) of ten frames of 32 × 32, one for each player's colour.
  Each is the game's emblem of the faction (`textures/ui/common/faction_icon-lg/<faction>_ico.dds`,
  60 × 60, its shape in its alpha), its bounds made 28 pixels across or down in the middle of the
  frame: a pixel its shape covers half of or more is the player's colour (TA's own entry of its
  palette for it, as TA fills its emblems), those beside them across and down are the outline
  (dark; mid-grey round the black and navy players' colours), the rest a ground of polished metal
  (light at its top, darkening to its middle, where a brighter band darkens again to its foot),
  these two in the nearest colours of TA's palette (`ta_mapart`'s OKLab with its portable
  arithmetic: the same bytes on every computer), a pixel each with no colour between, as TA draws
  its own. The palette is TA's own, read from the player's copy of TA as the import runs (the
  launcher's and `ta-tools supcom-units`'): without it the emblems are not made, and the sides keep
  TA's plain square of the player's colour. The side add-on names each side's (`logogaf=supcomlogos;
  logo=UEF32Lt;`: docs/MODDING.md, "Sides of a mod's own"). The modern interface shows no side's
  emblem: its top bar names the side (UEF), and a player's picture is their Commander's.
- **Wrecks** (`features/corpses/supcom_<faction>.tdf`): the unit's own model where it fell,
  worth its `Wreckage` share of its mass (`MassMult`), in metal alone (`energy=0`), as TA's wrecks
  are: TA Reborn pays a wreck's metal alone whatever its file says (docs/FORMATS.md), and none of
  Forged Alliance's units' wreckage gives energy anyway (`EnergyMult = 0` in all 504). It is drawn
  burnt out (sooted, its player's colour gone to dark grey, its lights dead: TA's wrecks are
  painted so, these are the units' own paint).
- **Animations** (`objects3d/<id>.anims`, ta_formats' `anims`, made by `factions::anims`): a unit's
  `AnimationWalk` as its `walk` clip and its `AnimationDeath` ones as `death`, `death2`... A frame's
  bones are composed down the skeleton (a bone the animation leaves alone keeps its rest under its
  parent), each piece drawn where its bone has gone, turned by its bone's turn less its turn at rest,
  and kept as a script's move and turn under its parent piece (of the two sets of turns that make
  each, the one nearer the frame before's: a turn past upright about x runs on about x, rather than
  reading as a half turn about y and z, the Soul Ripper's legs folding through 95°). A walk's root
  keeps to where it stands (the unit's own movement carries it; its rise and fall kept), a death's
  goes with it.
  A walk is a cycle, its last frame its first: five of FA's end out of step with their start
  (UEL0106's knees 36° out, URL0107's leg 38°, UAL0106 14°, UEL0303 9°, URL0301 6°), eased back
  over the cycle's last quarter rather than jumping there each step. 102 of the 357 units walk or
  die by clips: 29 walks (the commanders, the support commanders, the bots, the walking
  experimentals) and 93 with deaths; with the buildings' work (below), 156 have clips, 9 MB in
  all. A walker steps with the ground it covers (`apps/ta_game/src/scene/walk.rs`), its script's
  aiming left out of the walk, but not the legs that script moves while the unit is held to its
  place: the Sprite Striker (XAL0305) and the Suthanus (XSL0304) unpack to fire, and slid about on
  stiff legs when that counted as aiming. `TA_TEST_MOD=<the mod's folder> cargo test --release -p
  ta_game on_every_leg -- --ignored --nocapture` checks that every walker moves every leg.
- **Buildings at work** (`factions::work`, from the blueprints and from what each unit's script
  moves, [`motions`]): what Forged Alliance moves on a structure as it works becomes what TA
  Reborn moves on it. Its keyframed animations become clips of its model's (`active`, `open` and
  `upgrade`, played by the game: docs/FORMATS.md), each from what plays it in Forged Alliance:
  - `active`, a loop played while the building works (finished, on, its upkeep paid; a factory
    while it builds), slowing to a stop where it is as it stops: the animation its script plays
    round and round (`PlayAnim(anim, true)`, or again in a loop: every extractor's pump, the
    Seraphim hydrocarbon plant's at the half rate it sets) or its class does (the Cybran land and
    air factories' `AnimationBuild` while they build);
  - `open`, played once as it starts working and held, back as it stops: what its script plays
    once (the Aeon fabricator's opening, the Hive's as it builds, the Aeon nuke silo's arms), its
    `AnimationPermOpen` (played once it is finished: the anti-nukes, the Aeon hydrocarbon plant,
    the Cybran perimeter monitor) and the Seraphim shield generators' `AnimationActivate` (as their
    shields come up). A clip turning a part a weapon aims, or one that carries it, is not made:
    the turrets that unfold before they aim (the Aeon's point defence, artillery, flak and SAMs,
    the Cybran torpedo ambusher) stand as they rest and aim from there, as before;
  - `upgrade`, its `AnimationUpgrade`, posed at the share of its upgrade in place done, as
    Forged Alliance sets the animation's frame from the new building's progress while it hides
    that building: the tech 1 and 2 factories, extractors, radars and sonars and the UEF's shield
    generator. Done, the new building stands in its place and starts its own work.

  The parts its script spins (`CreateRotator`) and slides (`CreateSlider`) become its TA script's
  `spin`s and `move`s (in the simulation: they are the same on every computer), about the model's
  axis the bone's own turns about (spins are signed by the right hand, as the factories'
  `RollOffPoints` turn their units: `UnitSpin` 90 towards +x), at Forged Alliance's speeds and
  accelerations: from the unit's making (`OnCreate`: the Seraphim factories' pods), as it works
  (`OnStopBeingBuilt`, `OnIntelEnabled`, `OnProductionUnpaused`, `OnShieldEnabled` and the states
  they change into; stopped as it is switched off: `Activate` and `Deactivate`, or once its build
  is done where it has no switch), or as it builds (a factory's `StartArmsMoving`: `StartBuilding`
  and `StopBuilding`). Speeds set both ways in a loop make a swing, speeding up one way and
  slowing to a stop, then the same back (the Cybran radars' dishes, tilting out from where they
  rest about their own slanted axes and back, made of turns about x and z; the Aeon fabricator's
  spinner reversing); places set in a loop a shuttle (the factories' gantries); the UEF power
  generator slides its panels out before its drums spin up. A factory's build point slid aside
  (the Aeon, UEF and Seraphim tech 3 and UEF tech 2 naval factories') stays where it was: it is
  where the simulation builds their units. Of the 186 structures a player can make, 66 play clips
  (19 `active`, 13 `open`, 44 `upgrade`) and 46 move parts in their scripts, every part but those
  build points made so (`cargo test --release -p ta_supcom --test installed_units
  buildings_at_work -- --ignored --nocapture` lists them). Units that move play theirs in their
  scripts, as keys of their pieces, so that what they move is where the simulation has it too
  (`factions::states`; the channels a weapon aims left to it): an aircraft's take-off and landing
  (`OnMotionVertEventChange`: the Cybran gunship's and transports' two animations, each from its
  start, a landing interrupted played back from where it is; the UEF transports' one, forward as
  they rise and back as they come down), TA Reborn's `Activate` as it takes off and `Deactivate`
  once it has set down, its height watched between (coming down where it hovers, it lands); a
  constructor's `AnimationBuild` as it builds (at its `AnimationBuildRate`, held at its first
  frame from its making: the UEF engineers' arms folded until then, the stance taken once they are
  open) and the Fatboy's bay and arms (at its `PrepareToBuildAnimRate`, open while a unit waits on
  it, as it drives too, the nano emitters on the open arms); a mobile shield's `AnimationOpen`
  with its shield; and what opens once
  built (`AnimationPermOpen`, and what a script holds from the making or the build's start and
  plays once built: the Continental unfolding, the Dragon Fly's cargo arms, the Monkeylord and the
  Megalith standing up). Their spins too (the ships' radars, the Parashield's spinner), but for
  what a weapon aims. Not yet what they play for another layer (the Salem's legs on land, the
  engineers' on water) or as they are carried, nor what a weapon moves as it fires but its
  unpacking (above: a silo's doors open before its missile goes): not the UEF tactical defence's
  spinning barrels, nor reload animations (the Spearhead's).

The computer players play them (`cargo test --release -p ta_ai --test skirmish` with
`TA_TEST_MOD` and `TA_TEST_SIDES=UEF,CYBRAN`): each builds an economy, land, air and naval
factories, engineers, tanks, artillery, anti-air, bombers, interceptors and frigates and fights,
and climbs the tiers by upgrading its factories in place: a factory's tier is the highest tech of
the engineers it makes, and on the economy the first advanced factory waits for, one factory at
a time is upgraded into the next tier (`SkirmishAi::factory_tier`, `run_upgrades_in_place`; past
the first, once a constructor of the top tier is out), more of them once metal piles up; and it
upgrades its safe extractors, a few at a time as its income and power allow (on Sherwood, UEF
against Cybran: the tech 2 factories at 9 minutes, the UEF's tech 3 at 16, the first tech 2
extractors at 5 and 8). Their commanders install the engineering suites and a gun upgrade (one that
reaches farther, hits harder or fires faster), at home and when the economy allows, its energy
within a minute's income (`run_enhancements`; on Sherwood: the tech 2 suite at 10 to 16 minutes,
the gun at 11 to 18, the tech 3 suite at 17 to 26). They fire a tactical launcher's
missiles at what is worth one in reach (never a wall, nor what a tactical defence covers), and
build anti-nukes against strategic silos alone. Experimentals they do not build yet. They put
their power generators up beside the factories the generators' bonuses reach (along the most of a
side, out of the way out and off the ground the factory's upgrades take), and mass storage beside
their upgraded extractors where the more they make pays for it within eight minutes (on Sherwood
in 20 minutes, UEF against Cybran: 15 tech 1 generators beside the UEF's air and tech 3 land
factories, 15 beside the Cybran's, and storage beside a tech 2 extractor of each). They build no
engineering stations. They put shield generators up by their factories and defences from the eighth
minute, once a third of their energy income carries one's upkeep, one at a time (on Sherwood in 25
minutes: the UEF's by its tech 2 land factories from the twelfth minute and a heavy one at the
nineteenth, the Aeon's by its factories and anti-air from the fifteenth, the Cybran's by its point
defences, where its crowded base has room; the Seraphim's none, its generator's 250 energy a second
more than a third of their income), take a commander's shield enhancement when rich, keep their
tactical missiles off what an enemy's dome covers and turn their long-range guns elsewhere first.
Their air transports take as many passengers as their slots hold (a medium unit the room of the
small ones under its slot: `UnitType::fits`), and their factories that move fight with the army and
make units on the way, the best for the price that their stores and a minute's income pay for
(`run_mobile_factories`).

Not yet in TA Reborn: the units' own effects (an engineer's, an aircraft's exhaust), the
Sacrificial System; its jammers' false blips (TA Reborn's jammers hide what is near them), the
sniper bot's slower walk in sniper mode, the remote viewing's opening drain, the pods docking on
their commander, the carriers storing aircraft inside them, a teleport's charge growing with the
way (Forged Alliance's is the same anywhere, and so is TA Reborn's for these), and the computer
players teleporting.

## Sounds

Each unit sounds as it does in Forged Alliance (converter version 17), its sounds made from the
copy's own banks (`sounds/` and `sounds/Voice/US/`, docs/FORMATS.md, "Supreme Commander's sound
banks"; `factions::sounds`) with TA Reborn's sound keys (docs/MODDING.md, "Sounds"), in the mod's
sound add-on, `gamedata/sound_supcom.tdf`: a category a unit (`SUPCOM_<ID>`, its unit file's
`SoundCategory`), the sides' alerts, and the sound sets. Where the copy has no `sounds` folder the
units keep TA's sounds of their kinds, as before.

| Forged Alliance's (a blueprint's `Audio`) | TA Reborn's |
| --- | --- |
| `UISelection` | `select1` |
| `Destroyed` (else `DeathExplosion`, `Killed`); an aircraft's `Killed` (else `DeathExplosion`) | `death`, in place of its blast's |
| An aircraft's `Destroyed` (else `AirUnitWaterImpact`) | `crash`: its wreck hitting the ground |
| `StartMove`, `StopMove`, `AmbientMove` (the `Sub`, `Land` and `Water` ones where it has none of these) | `startmove`, `stopmove`, `moveloop` |
| `TakeOff` (else `Thruster`), `Landing` | `takeoff`, `landing` |
| `Construct`, `ConstructLoop`, `ConstructStop` | `build`, `buildloop`, `buildstop` |
| `StartReclaim`, `ReclaimLoop`; `CaptureLoop` | `working`, `reclaimloop`; `captureloop` |
| `DoneBeingBuilt` | `donebuilt` |
| `CommanderArrival` (a Commander's warp-in, its `Gate_In` cue) | `arrive`: as it appears at the battle's start, in place of TA's commander's `unitcomplete` (converter version 21) |
| `ActiveLoop`; `Open` and `Close` (else `Unpack`, `Pack`) | `activeloop`; `open`, `close`, as its switch goes on and off |
| A weapon's `Unpack` or `Open` and `Pack` or `Close` (else its unit's), where it unpacks before it fires | Its script's `play-sound` as it starts to unpack and to pack up |
| `ShieldOn`, `ShieldOff` | `shieldon`, `shieldoff`: as its shield comes up and goes down |
| A weapon's `Fire` (else `MuzzleChargeStart`, a beam's `BeamStart`) | `soundstart`: every shot; a beam's start and a salvo leaving together once a burst (`soundtrigger`) |
| `BeamLoop` or `BarrelLoop`; `BeamStop` or `BarrelStop` | `soundloop`; `soundstop` |
| `FireUnderWater` | `soundstartwater` |
| Its projectile's `NukeExplosion`, else `Impact`, else `ImpactTerrain`; `ImpactWater` | `soundhit`; `soundwater` |
| A silo's `NuclearLaunchDetected`; the cue the game's own `lua/aibrain.lua` plays for a commander under attack (read as data) | Each side's alerts (`ALERTS_UEF`...): `nuclearlaunch`, `commanderattacked` |

What a unit's blueprint gives none of, TA's category for its kind gives (`base=ARM_TANK;` and the
like): its replies to orders, its countdown, TA's nano-lathe for a builder without `Construct`.
A key takes a cue that plays as it does: a loop for a loop's key, else one that plays once.

- **A cue a set** (`FA_<BANK>_<CUE>`): its variants the cue's waves; its level the sound's volume
  and its categories' (the global settings', but the one over them all), taken down by the
  weapons' categories' (a weapon at Forged Alliance's 0 dB plays as loud as TA's own sounds do),
  with its clip's and the range its event picks from; a voice (a selection, the announcer) as loud
  as its sound says alone. Its pitch the sound's with the event's range, its cap the cue's
  instance limit (two to four, most of them), no repeats where the cue never plays a wave twice
  running. How far it is heard by the curve its volume follows by distance, against the
  farthest-reaching one (falling 30 dB six tenths as far or more: 1, the weapons and blasts; a
  fifth: 0.8, the units' moves; a tenth: 0.65, buildings at work; less: 0.5, builders' loops; no
  such curve, or one that never falls so far: 1.25, missiles in flight and nukes). A loop fades out
  over a quarter of a second. Whole numbers from tables alone (decibels, semitones): the same text
  on every computer.
- **A cue of several layers** (four of the units', a ship's death among them) plays them mixed into
  a file a variant, each at its loudest against the loudest of them, after its delay, as many
  times as it plays.
- **Files:** a wave a file (`sounds/supcom/<wave bank>/<wave>.wav`; delayed, `_d<ms>`, its delay
  leading silence; mixes in `sounds/supcom/mix/`), IMA ADPCM (`crate::ima`: a quarter of PCM's
  bytes; each nibble the one of its sign whose sample, with the nearest the next can come to after
  it, lies nearest the two, as the game's decoder rebuilds them), stereo made mono so that it pans,
  written once however many cues play it: 1,344 files, 63 MB, in a few seconds. As the game decodes
  them, against the copy's waves (`the_sounds_are_clean`): the noise the codec leaves lies 37 dB
  under the sound (the median file; 15 dB under the noisiest wave, a hiss), no block a twentieth of a
  second long off its wave's level by a decibel, no clip, no file starting or ending loud.

Not played yet: the footsteps (`FootFall…`), refuelling, enhancing, loading and unloading,
diving and surfacing, a commander's arrival, a missile's sound in flight (`ExistLoop`), a
gatling's spin-up (`BarrelStart`), a capture's start; and of XACT's settings, the curves but the
distance's (fades in and out, the camera's distance, the music ducking under voices) and a
sound's place in the pan.

## Weapons' effects

What Forged Alliance shows of its weapons, made TA Reborn's (`factions::effects`, from what [`fx`]
reads; the keys and the effects' files are docs/MODDING.md's "How weapons look, and effects of a
mod's own"), from converter version 18: each faction's weapons look as their own, the UEF's
shells, the Cybran's red lasers, the Aeon's green and white, the Seraphim's yellow and violet.

- **Where it is named.** A weapon's class in its unit's script (`Weapons = { MainGun =
  Class(TDFGaussCannonWeapon) {} }`, the script's own fields over its class's, through its bases
  as Lua looks them up: `lua/terranweapons.lua` and the others, `lua/sim/defaultweapons.lua`)
  names its muzzle flash (`FxMuzzleFlash`, at `FxMuzzleFlashScale`) and, a beam weapon, its beam
  (`BeamType`: its collision beam's `FxBeam`, `FxBeamStartPoint` and `FxBeamEndPoint`). Its
  projectile's script class (beside its blueprint) names what it carries in flight (`FxTrails`, at
  `FxTrailScale`), the ribbons trailing it (`PolyTrail`, `PolyTrails`), the beams drawn on it
  (`BeamName`: a bolt's look, a missile's exhaust) and where it lands (`FxImpactLand`, else
  `FxImpactUnit`, at their scales; `FxImpactWater`). A list is often a template of
  `lua/EffectTemplates.lua` (one named after another, `TableCat`, a prefix's name before a path),
  read for its names alone. Of the 380 weapons of the 364 units (but their death blasts), 366 show
  a muzzle effect, 337 a hit effect, 180 a trail and 206 their shots' own colours; those without
  have none in the game (the tractor claws, the Cybran EMP, the nukes' own blasts).
- **Emitters as bursts.** Each particle emitter (`EmitterBlueprint`) becomes a burst: its kind by
  its picture's name and how it blends (a flare, a glow, plasma glow; a streak or a sparkle flying
  is sparks, standing it glints; smoke painted over is smoke, added it glows; grit and dust in the
  ground's colour; a flat ring runs out over the ground; a distortion, or a ring standing up, is
  not drawn); how many it makes, its rate (a tick) over its life (a tick at least), a trail's its
  rate a second; its particles' lives (ticks, a tenth of a second each), sizes (ogrids, 32 pixels),
  speeds (its velocity, ogrids a tick, times its direction curves, which are not of unit length:
  their length scales it) and directions (the curves' values the way, their ranges the cone), where
  they start (its position curves, their ranges the ball), how they fall (its acceleration, and
  Forged Alliance's gravity where it asks for it) and the air slows them (its resistance). A curve's
  value is the mean over its range of keys, its random range a particle's spread either side. The
  colour is the emitter's picture's on average (the bright and opaque texels counting most)
  through its ramp at a particle's birth, and the colour it turns to its ramp's near its death; a
  glow's brightness the ramp's (a glow, a spark, a flame or a ring its ramp fades in from black
  takes the ramp's colour where it is brightest, which is what shows; one black throughout is left
  out; smoke keeps the black it is born). At most 12 bursts an effect, 48 particles a burst at once (160 an
  effect, thinned alike), 90 a second a trail's. An effect is named after what plays it
  (`UEF_TDFGAUSS02_HIT`, `CYBRAN_CDFLASERHEAVYWEAPON_FIRE`), one of the same text once, a file a
  faction (`effects/supcom_<side>.tdf`).
- **Shots' and beams' colours.** A beam weapon's beam (`BeamBlueprint`) gives its colour (its
  picture's through its start colour), a core whiter than it and its width (`Thickness`, ogrids,
  twice over: the Monkeylord's microwave laser 35 pixels across): `rgbcolor`, `rgbcolor2`,
  `thickness`. A shot takes its bolt's beam (`BeamName`) or its ribbon's colour, then its brightest
  glowing trail's (its colour and size: a shell's glow) or, a shell Forged Alliance draws as a
  glowing mesh (`TMeshGlow`: the UEF's gauss shells), its paint's; a bolt's core is its colour,
  whiter. A ribbon's own width (hundredths of an ogrid) is no bolt's: a bolt keeps TA Reborn's
  width for its damage.
- **Projectiles' own models.** A weapon TA Reborn draws as a model (missiles, torpedoes, bombs,
  nukes, anti-missiles, anti-air missiles) whose projectile has a mesh is drawn with it, in its
  owner's colour: the mesh made a model with its surface and paint as a unit's is
  (`model::convert`, at its blueprint's `UniformScale`; its paint glowing all over where its shader
  glows), 54 projectiles' for 99 weapons. The mesh and paint are those the blueprint's first level
  of detail names, as the game reads them (`effects::projectile_lod`, `unit::display_of`):
  `Display.Mesh.LODs`' `MeshName`, `AlbedoName`, `NormalsName` and `SpecularName`, or another's
  under `MeshBlueprint`, and its own files beside its blueprint (`<name>_lod0.scm`,
  `<name>_albedo.dds`...) for those it names none of. 27 of them are drawn with another's: the
  Flapjack's cruise missile, TIFMissileCruise03, is TIFMissileCruise01's mesh and paint, an ogrid
  long, half the length of the mesh left in its own folder (up to version 20 that larger mesh was
  drawn, and the projectiles whose folder holds no mesh had TA's missile, torpedo or nuke). A shell
  keeps TA Reborn's glow, in its own colours: its mesh, a fraction of an ogrid, would be lost at
  TA's distances.
- **Adjacency beams.** A structure giving bonuses draws its faction's beam to those it helps
  (`AdjacencyBeamColor`, `AdjacencyBeamThickness`), its colour and width the beam the game draws
  between them (`adjacency_<faction>_beam_01_emit.bp`: the UEF's blue, the Cybran's red, the
  Aeon's blue-green); the Seraphim's draw none.
- **Cost.** Made in under half a second; the four effects' files take 285 KB, the projectiles'
  models and paint 46 MB (24 MB up to version 20; the mod 3.5% larger than version 15's then).

Not made: Forged Alliance's decals and camera shakes of its impacts (TA Reborn's scorch and shake
for the blast stay), its explosions of dying units, the units' own effects (an engineer's build
effects, exhausts, ambient effects: TA Reborn's `SfxEffects` hook is there for them), and the
continuous look of its beam weapons, which fly as TA's laser bolts at the converter's speeds
(coloured and as wide as their beams).

## Animations (`.sca`, version 5)

| Bytes | What |
| --- | --- |
| 0 | `ANIM`, version (5), frames, length in seconds (float), bones; where the names are, where the parents are, where the first frame is, how long a frame is (u32 each) |
| names | NUL-ended (after a `NAME` mark) |
| parents | an i32 per bone, -1 the root (after a `LINK` mark) |
| first frame at | the root's place and turn at the start (28 bytes) |
| then the frames | each: its time (float, seconds), flags (u32), then a place and a turn per bone relative to its parent (28 bytes each) |

The bones are named as the mesh's are, not necessarily in its order: an animation is matched to a
mesh by name. A walk loops (its last frame its first: the Hunter's, URL0106, 31 frames in 3
seconds).

## What the game's data gets wrong

Seen across the 357 (the installed test lists them); the conversion steps round them:

- Animations that move bones the mesh has not (a death moving an attach point; the frigate
  UES0202's deaths move 17 bones of an older mesh).
- Weapons naming bones their mesh has not (UAA0203's rack, the Czar's `Right_Turret01_Barrel03`,
  UES0202's missile hatches, XRL0403's missile turret, two Seraphim ships' racks).
- An unpack animation borrowed from another unit whose bones the mesh has not: the Yolona Oss
  (XSB2401) names the Aeon strategic launcher's launch sequence.
- Animations named that are not there (URL0103's and XSL0304's deaths, UAS0103's third, named
  `uas00103`; the UEF hydrocarbon plant's opening, `ueb1102_Aopen`, which its script plays as it
  starts: it opens no hatch; the tech 3 extractors' upgrades, which they never make).
- Five sounds the blueprints name that no bank of the copy holds (a ship's death, a depth charge,
  an aircraft's thruster, a death of the Cybran air, a capture's loop: the installed test lists
  them); TA's of their kinds play in their places.
