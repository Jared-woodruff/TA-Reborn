# TA Reborn — architecture

A clean-room engine that plays Total Annihilation from the user's original game files
(the Commander Pack, from GOG or Steam). No original code or assets are shipped.

```
apps/
  ta_game       ta-reborn.exe     — window, input, HUD, client-side presentation
  ta_launcher   ta-launcher.exe   — install detection, mods, settings, play
  ta_tools      ta-tools.exe      — mod makers' tools (make, check, try, pack a mod; every package
                                    ships it) and inspect / convert / validate game data
crates/
  ta_formats    parsers: HPI, TDF, GAF, 3DO, COB, TNT, PCX, palette; TNT and TDF writers
  ta_vfs        layered virtual file system, install discovery (GOG, Steam, Heroic, Wine and
                Proton prefixes), mod ordering
  ta_config     user settings (%APPDATA%\TA Reborn\config.toml; the folder under the name up
                to 1.9, TA Remastered, moves there when either program starts: adopt_old_folder)
  ta_skins      bounded cosmetic skin packs, creator folders and deterministic import/export
  ta_data       typed game data: units, weapons, features, move classes, sides, map info
  ta_fixed      fixed-point numbers, table trigonometry and seeded random numbers (MIT OR
                Apache-2.0: the computer players' kit builds on it; ta_sim re-exports it)
  ta_ai_api     what a computer player reads of a battle and the orders it gives (MIT OR
                Apache-2.0): the catalogue of types made once, a snapshot taken on its turn, the
                `Queries` the simulation answers, together a `Battle` under `Sim`'s names; the
                ids, orders, signals, features and grid arithmetic ta_sim uses and re-exports
  ta_sim        deterministic simulation (fixed point, COB VM, pathfinding, combat, economy)
  ta_ai         deterministic skirmish AI (emits the same commands as a human), reading only a
                `ta_ai_api::Battle`; its default feature `native` reads one from ta_sim's `Sim`
                (`native.rs`: `SkirmishAi::think(&Sim)`, the duty officer's) and adds `soak`, a
                battle of computer players and its measures (the soak test's, `ta-tools soak`'s)
  ta_ai_host    computer players made as mods: WebAssembly components of `sdk/wit`'s contract
                run by wasmtime in a sandbox, in lockstep, answered through ta_ai's own window
  ta_net        lockstep multiplayer: TCP transport, lobby protocol, tick bundles, desync checks
  ta_render     wgpu renderer (terrain, water, units, sprites, beams, lights, shadows, fog of war, HDR/bloom)
  ta_relief     a map read for the sand table (`ta_render::sand_table`), the trees and rocks on it told
                by their paintings (`looks`): the game's pages' and the launcher's
  ta_crew       a few threads kept awake while a frame is worked out, which share its many small passes
  ta_heap       the heap the game runs on: the system's, but that big blocks given back are kept for a
                moment
  ta_audio      audio engine (own mixer on cpal, symphonia MP3, spatial, music moods)
  ta_video      the films' decoders: Smacker (.ZRB, TA's cutscenes) and MPEG-1 (Supreme Commander's,
                behind the menus in its theme and in the launcher's import)
  ta_mp4        MP4 films (H.264 and AAC) through Windows' Media Foundation: replays' export
  ta_ui         the shared look: palette, fonts, egui style, custom widgets, panel chrome
installer/      NSIS script + build scripts (requires the GOG install at setup); `licenses/`
                standard licence texts for the third-party notices
branding/       TA Reborn's own art, drawn from code: the emblem, modelled with the logo in
                `tools/branding/render.py` and cut by `tools/branding/emblem.py` (`emblem.svg` and
                a PNG per size, a cut of its own up to 32 px; the window icons, `ta_ui::icon`), the
                icon and the installer's pictures from it by `ta-tools brand`; embedded in both
                executables by their build scripts (`windows_resources.rs`; the commit a
                build is made from comes from `apps/build_info.rs`)
assets/reborn/  TA Reborn's own maps (`maps/*.tnt, *.ota`), grown by `ta-tools mapgen`
                (`apps/ta_tools/src/mapgen`, docs/MAPS.md): land, water and placement from
                seeded noise (duels and team maps point-symmetric, every base drivable, ramps
                cut where cliffs wall one off), or for the real places from rasters of their
                land, relief and biomes (`apps/ta_tools/geo/`, drawn by `tools/geo/outlines.py`
                from Natural Earth's public-domain outlines; `mapgen/geo.rs`, the painter
                `art/earth.rs`), tracks, the land weathered, art painted in TA's oblique view
                as its artists made theirs (the relief in full detail under one sun, plain ground
                a fine even grain), cut into tiles, plain ground's shared by what their corners
                say, dithered into TA's palette; only the game's own features are named. Mounted over the install and under the mods (`Vfs::mount_builtin`, found
                beside the program or above a build folder, or `TA_REBORN_ASSETS`); the menu's
                battle uses the first three
sdk/            the computer players' kit (a Cargo workspace of its own, built for WebAssembly;
                MIT OR Apache-2.0 but the starter kit, GPL): the contract (`wit/`), the kit's
                crate (`ta-reborn-ai/`), an example, the game's own computer player as a starter
                kit, TA42 AI (`ta42/`, GPL: the module `assets/mods/ta42` ships), `README.md`
docs/           this file, FORMATS.md, ROADMAP.md; media/ the README's pictures, tour/ its chapters
                (filmed from the game: `--screenshot` strips with `TA_CAPTURE_FPS`)
README.md, CHANGELOG.md, LICENSE (GPL-3.0-or-later)
```

## Local player profiles

`ta_config::profiles` owns local identities and career XP. `config_dir()` remains the
shared device content root (mods, skins, cache and logs); `player_data_dir()` and
`config_path()` resolve the profile pinned at startup. The launcher passes that identity
to its child game. Another launcher's selection never redirects an already running
match. Names are display text, not paths; profile directories use validated 32-digit
hex identities. Unknown explicit identities fail instead of selecting another player.

Each `profiles/<id>/` holds `profile.toml` (the name, allegiance, motto and showcase: a
motto or showcase this version cannot show is left out on reading, never the profile), a
full `config.toml`, `portrait.png`, campaign
and Conquest progress, saves/replays, and `career.toml`. The first profile copies legacy
personal files without deleting their originals. Later profiles start with clean
histories. Photos and screenshots default to `Pictures/TA Reborn/profiles/<id>`;
existing pictures remain in their legacy folder. The explicit `TA_PICTURES` capture
location is used unchanged. Shared libraries are never copied. Avatar imports have decode/memory bounds
and become cropped 256-pixel PNGs; linked profile/adoption paths are rejected.

A standard OS file lock serializes profile mutations between launcher and game. Career
XP and match high-water counters are one atomic, bounded ledger, so retries, restart,
reloading an old save and concurrent checkpoints do not duplicate awards. Imported
saves establish a historical baseline before live play resumes. Concluded matches
cannot earn further XP from alternate endings. The gameplay client excludes replays,
benchmarks, attract scenes and demonstrations from awards. A battle with cheats in it is
voided (`ProfileStore::void_match`, as the first cheat is used, once a session): its entry
takes back what it gave the career (its XP and totals; its records, recounted from the battles
left; the missions and achievements it alone gave, from what `MatchEntry::gave` noted at its
checkpoints) and refuses further awards, from any copy of its saves; the history leaves it out.
(The way through a campaign is another matter, kept in `progress.toml`: a mission won with cheats
opens the next one. See Campaigns, **Client**.)
Nothing in the deterministic simulation depends on profile IDs, wall-clock dates or rank.

The game writes a battle's checkpoints (every thirty seconds, and as something is earned) on a
worker, one at a time (`apps/ta_game/src/app/career.rs`): reading, checking, writing and flushing
the ledger of four hundred battles takes a fifth of a second, which the battle stood still for.
What came of one is taken in at the frame it is back, the career as it was written with it
(`Award::career`: the file is not read again for it). Only leaving the battle and closing the game
wait for the one in hand and for the last, and the result's debrief for its record. Each names its
battle and profile, so none counts for another's. A store keeps the ledger it wrote last beside the
file's text (`profiles::Kept`): the next checkpoint makes it out of the file again only where
someone else has written there since.

XP rewards completed units/buildings, kills, captures, produced resources, play time,
completed matches and wins. Cumulative score division preserves progress between
checkpoints. Rank thresholds are `250 * (level - 1) * level`, with levels 1 through 100,
counted on `Career::total_xp`: the battles' XP and the achievements' rewards by tier
(`Tier::reward`, worked out from the unlocks, so nothing more is stored). A title every five
levels (`RANKS`, 21 with a plate each), and past level
100 a service star for each `STAR_XP`. `MatchCounters::xp_breakdown` splits a match's XP by
source for its result's page (`ta_ui::profiles::BattleRecord`).
Counters saturate; one match awards at most 1,000,000 XP. Match identities are never
evicted to make room for new ones (which would make an old save eligible again); a
full or invalid ledger reports an error and preserves the existing career.

Achievements (`ta_config::achievements::ALL`, docs/ACHIEVEMENTS.md) are conditions on the
career: totals, per-mode totals, campaign missions won, a battle's records (`feats`, kept
only for matches tracked from their start), event tallies and the maps and worlds won on.
The game's `profile_progress` counts the tallies from simulation events (enemies destroyed
by class and by the Commander, missiles launched, units carried, features reclaimed, units
built by class) and the battle's peak incomes and army; they score no XP. Each checkpoint
unlocks what the career meets and records where (`Career::unlocks`); between checkpoints
the game asks `Career::with_progress` once a second what the next would unlock, and saves at
once when something is earned. It then draws the battle without its interface at the
window's size (`Renderer::render_image`, the scene's own targets) and keeps it as a JPEG in
the profile's `achievements/` (`ProfileStore::save_achievement_picture`, written on a
worker). `refresh_achievements` unlocks what earlier play met (the launcher and the game
call it on opening a profile); a ledger from before the redone list (version 3) loses the
retired identifiers only. `ta_ui::badges` draws the badges from one atlas, greyed when not
earned; `ta_ui::profiles::CareerNotices` the notices; the dossier's list and pages are
`ta_ui::profiles::AchievementsView`.

The launcher's Profile page (`apps/ta_launcher/src/app/profile_page.rs`) reads the record
(`CareerData`, the campaigns from the mounted game) and every commander's career on a
worker, and shows it on pages of its own: the commander's plate (`pages/plate.rs`) and under it
the last battles and what is within reach (`service.rs`), the case of medals (`medals.rs`), the
campaigns' roads (`campaigns.rs`: beside them the mission looked at, with the best of its victories
and its briefing, read from the game as the page opens, `CampaignSummary::briefings`), the battles
(`annals.rs`) and the commanders (`roster.rs`).
Medals, rank plates, the benchmark's class medals and the emblem are struck by the program, in the
launcher and the game alike (`ta_ui::mint`): the devices come as one picture of dies
(`crates/ta_ui/dies/dies.png`: how far each place lies from a shape's edge, cut by
`tools/profiles/badges.py`), the frames, the metal and the light are worked out at the size a piece
is shown at. `ta_ui::badges` keeps pictures of them, made on worker threads; in the
launcher the lamp goes round a piece once as the pointer comes to it, its relief lit anew
(`foundry.rs`). The game's dossier (`CareerWindow`) draws `ta_ui::profiles::hero`
(the head, sized by `HeroSize`) over the `CareerView`'s tabs.
`ProfileStore::release` lets go of a profile about to be deleted; the launcher moves its
folder to the Recycle Bin. `ta_ui::i18n::grouped` groups a number's digits as the language
in use writes them.

## Data flow

```
GOG/Steam install ──ta_vfs──► bytes ──ta_formats──► parsed files ──ta_data──► GameData
                                                                         │
                          UnitTypes / WeaponTypes (fixed point, per tick)◄┘
                                          │
   input/AI ──Commands──► ta_sim::Sim::step (30 Hz, deterministic) ──► SimEvents
                                          │                                 │
                               state (units, projectiles)            effects, audio
                                          │
                         apps/ta_game::scene (interpolation) ──► ta_render
```

## Simulation (`ta_sim`)

* **Determinism**: fixed point with TA's 16 fractional bits in an `i64` (`Fx`, 48.16;
  products and quotients through `i128`, saturating at `Fx::MAX`/`Fx::MIN` instead of
  wrapping, sums at the `i64` range), table trigonometry generated with pure IEEE
  arithmetic, integer square roots, PCG RNG, slot-ordered iteration. Two runs with the same
  inputs are bit-identical (tested). Wall-clock timing is only used for `SimStats`
  diagnostics.
* **Room to grow**: game data is read as `f64`/`i64` (`ta_data`), so a mod's big numbers
  keep their precision; up to 64 players (`unit::MAX_PLAYERS`; per-player masks such as
  cloak reveals, the unit grid's owners and enemies are `u64`); 256 distinct category tokens
  (`defs::CategorySet`; stock TA uses 54, more log a warning); counters (kills, builds,
  losses, deaths) in `u64`, stockpiles in `u32`, metal per cell in `u32`, starting
  resources in `u64`; movement regions labelled in `u32`; maps up to 16384 cells a side.
  Values handed to COB scripts saturate at the `i32` range instead of wrapping (packed XZ
  keeps TA's own 16-bit fields that wrap, see FORMATS.md).
* **Tick order**: commands → economy begin (stall factors) → unit grid → vision rebuild
  (every 6 ticks) → shared distance fields due brought up to date (on all cores, each its own
  work) → per unit: orders, factory, flight (a ground unit's way to a place is asked for, not
  planned) → the ways asked for, planned together (see Pathfinding) → formations' pace
  (`Sim::pace_formations`, see Formations) → with the rule "units
  give way", each mover's steer round the units ahead of it (`avoid.rs`: from the tick's unit
  grid and a snapshot of every unit's place and motion, the time and distance of their
  nearest approach; half the movers each tick, by slot; not round those it already touches,
  which are the crowd's to push apart) → ground, hover and naval units'
  movement, all at once (`ground_step` changes only the unit it moves; on all cores in big
  battles, identical to one core) and new routes for those that got stuck → per unit:
  weapons, cloak, air pads → every unit's COB animate+run at once (`Sim::run_scripts`, on all
  cores in big battles: a script changes only its own unit and reads the others from a
  snapshot taken before; what it asks of the sim (events, attach/drop) is applied after, in
  slot order, but whether and where a passenger is let go is settled as the script asks, so that
  it can look whether it was) → collision separation (`crowd.rs`: each unit pushed by the mean of
  its overlaps with the others, so a packed crowd settles; summed, it went to and fro every tick) →
  shields (`Sim::update_shields`) → projectiles → deaths → defeat check → economy end →
  removal. Parallel phases give exactly what one core gives (`parallel` off proves it:
  `tests/stress.rs`).
* **Copies** (`copied.rs`): the game steps each tick ahead on a copy of the battle (see Client),
  so a copy is made every tick. `Sim::clone_from` makes it in the memory of the copy before:
  `copied_in_place!` gives a struct a `Clone` that goes field by field over the one that is there,
  written from the struct's own definition, so that no field can be left out (plain data as it lies
  there, the rest by its own `clone_from`: the compiler tells which). The units are copied on all
  cores from 2,048 slots on, beside everything else; what seldom changes is shared (the ground's
  metal, the movement classes, the terrain as sight sees it, the paths kept, the searches' scratch);
  and of the cells' occupants only those written since the two worlds were one are copied
  (`World::copy_of`, from the log of occupancy changes). On the reference computer a copy of 1,200
  units takes 0.2 ms, of 20,000 five: 31 MB of units and some 24 MB that they own are read and
  written again, so that it is memory it waits for, and a unit's size that counts.
  `TA_STRESS_COPY=1` has the stress test play every tick on a copy and time them;
  `ta_ai_host`'s `tests/copies.rs` plays a skirmish so, and compares every checksum.
* **Lean units**: a battle's units are gone through many times a tick and copied once, and those of
  a large one do not fit the processor's caches. So a unit has no room for what it seldom has: the
  states of its weapons past the first are there once something touches them (`WeaponStates`), what it
  knows of where its targets went is in a box of its own (`Trail`), what few units are at any one time
  in another (`Unusual`: driven by hand, at work on itself, viewing a place from afar, teleporting,
  being captured), and its script keeps the motions under way (`CobInstance::moving`) in place of six
  for every piece. Its fields lie in memory by who reads them (`#[repr(C)]`; the test
  `a_units_busiest_fields_lie_together` holds them to it): what every pass over all units looks at in
  its first three lines of 64 bytes, what it is at work with in the ten after them, what is seldom
  touched last. The passes over all units have those they come to next on their way from memory while
  they work on this one (`fetch.rs`): one that reads little of each goes through `Slots::each`, which
  asks for the first lines of the twelfth one ahead.
* **COB VM** (`cob.rs`): cooperative threads, signals, sleeps, wait-for-turn/move, query
  functions via parameters. `host.rs` answers `get`/`set` (PIECE_XZ, BUILD_PERCENT_LEFT,
  INBUILDSTANCE, YARD_OPEN ...). A highest id (`MAX_ID`) that a script keeps in a variable for good
  is read afresh each time (`with_the_latest_id`, as the script is loaded).
* **World** (`world.rs`): 16 px cells, slope = corner height range, per-movement-spec
  passability bitsets, **connected regions** (`u32` labels: unreachable goals resolve
  instantly to the nearest reachable cell), building occupancy, metal map.
* **Pathfinding** (`path.rs`): A* on anchor cells, its scratch eight bytes a cell, marked with the
  search it belongs to, the cells yet to look at in a ring of 32 small heaps by what they promise (no
  step promises less than the cell it is taken from, nor 32 more), deepest-first
  tie breaking, line-of-sight smoothing (a shortcut needs every cell the straight segment
  passes over: units steer along it from wherever they stand). Goals inside buildings are
  retargeted; a goal in a pocket walled in by trees, rocks or buildings (fewer than 256 open
  cells round it) is aimed at from the nearest open cell outside (`path::open_goal`). Units
  share **flow fields** (bucket-queue Dijkstra over the movement spec, covering a window
  around the goal and the units asking, cached for 30 s) and read their routes off them by
  steepest descent (never cutting a blocked corner), smoothed against the field's own record
  of which cells were open; a unit standing where its field doesn't reach steps out to the
  nearest cell it does (4 cells off at most). A field is **brought up to date** with new
  buildings and wrecks instead of built again (`FlowField::repair`, from the world's log of
  occupancy changes: the cells that lost their distance and those that opened are found
  again by Dijkstra from their neighbours; exactly what a new build gives, which a test
  checks), at most every 8 ticks, before the units' orders (on all cores). Ground units'
  ways to a place are **planned together** after every unit has had its orders
  (`Sim::plan_ways`): those of a movement class going to places within 160 cells of each
  other form a group; 12 or more share a field (one kept that covers them, else one to the
  goal nearest the middle of theirs; 12 built a tick at most, on all cores, the groups beyond
  wait a tick), and each leaves the way to it for its own place: at the first cell its goal
  is in a clear line from (looking among the cells near it), else where the way down from
  its own goal joins (`FlowField::route_to`). The routes are read on all cores. A field that
  misses a good part of its group is made again over a wider window; a unit it doesn't reach
  is cut off where it stands, and searches a little way for the nearest point it can get to
  (and plans alone while sent there, `Sim::alone`). Those searches, some twenty a tick in a battle of
  20,000 units, are made side by side ahead of their turns (`Sim::search_ahead`), as many as the
  tick's allowance is sure to have room for; each is used if it is the one that is asked for when its
  turn comes, so the battle is the same as with one made after the other. A goal the field doesn't reach (a
  clearing walled in) is aimed at from the nearest cell it does. Smaller groups plan each
  unit alone: the field to its goal if one is kept, a path cached for its 4×4 block of
  starts (serving another cell of it only if its first waypoint is in a clear line from
  there), else A* within the tick's allowance. A goal in the unit's own region that A* gives
  up on (a long detour round a ridge from its foot floods more than its allowance) gets a field
  over a wide window, then the whole map's, one build a tick. A way may also end near its goal
  (`path::Ends`): in a square round it (a constructor's at its site), or on any cell within so many
  of a place (a transport's alongside), which gets such a field too, to all those cells at once
  (`FlowField::build_to`). A waypoint counts as
  passed only once the next leg is open from where the unit stands (in reach of it but a
  cell short, the line on can graze a tree the route goes round); one the unit has come past
  close by (on the far side of it from the next leg's point of view: a tank whose turning
  circle is too wide to come within reach) is passed too, rather than come round for. A unit
  sliding along an obstacle without getting closer to its waypoint counts as stuck (turning
  on the spot never does), is set back on its cell's middle and plans again from there. In a
  crowd every step succeeds and the crowd pushes the unit back, so a unit counts the ticks
  the crowd has kept it from coming nearer where it is heading (`Unit::approach_*`): on the
  last leg of its route, after a second within twelve times its radius of its goal, it has
  arrived (the place is held: a rally point, a spot many were sent to); on the way, after a
  second short of its next waypoint (others standing on it), it goes on to the one after if
  the way there is open; held up head on for a second and a half by its own side's units
  coming the other way (two meeting in a gap one unit wide, or square on in the open), or
  standing idle in its way and not fighting (an army gathered in a pass), it slips past them
  for three seconds (`Unit::squeeze_until`: the crowd doesn't push such a pair apart). A new
  order (not queued) starts afresh: the last one's way (`Unit::move_request`) is forgotten,
  or an order given again to the same place counted as already as near as it gets.
* **Formations** (`formation.rs`; the rule "modern movement", `Sim::group_formations`, with
  units giving way): a group order to a point (`Command::Order` with several units, or
  `Command::Formation` with a shape: rows facing a given way, the shape the units stand in, the
  points of a line the player drew) is laid out, each ground, hover and naval unit's order
  going to its own place (`Sim::formation_plan`, which the HUD also calls to mark the places):
  in rows by role (`formation::rank`: the short-ranged in front, longer reach, anti-aircraft,
  builders and Commanders behind), each unit taking 9/4 of its size across (the larger of its
  footprint's radius and its model's reach, `ModelDef::reach`) and 12 px, each row keeping the
  order across its units stand in so that their ways don't cross; groups over 400 keep their
  shape, and a line drawn for more than 400 is taken in the order they stand across, its
  crossing ways not swapped (every pair, eight times over, held up the tick it was given
  in). A place a unit can't stand on, out of its region, taken, or where one of the player's
  other units stands goes to the nearest cell that will do. Sent further than twice its depth
  and 320 px, the group first forms up: the formation set down a row ahead of its foremost
  unit, each unit going to its place there (`Sim::formation_goal`) until three quarters are
  there (or the longest walk is over). Then it marches: each unit's way to its place leaves
  the group's shared field as early as it can (`FlowField::route_to_with`, `far`; a formation
  shares a field however small), so from places side by side the ways run side by side, and
  each unit's speed is held to get it there when the slowest gets there, a tenth late
  (`Sim::paces`, never under a quarter of its top speed: it still steers); the time is put
  back for one that would be late, and one hopelessly late, stuck for 2 s or fighting is let go
  at its own pace; an attack-move with a third of it fighting isn't paced. Members come all
  the way to their places (an attack-move's within 8 px, a crowd holding them off within two
  of their sizes, not a crowd's reach), and those that turn standing then face the way the
  formation faces (`Unit::face`). Patrols take places without marching. `Unit::formations`
  records each unit's formation for each group order in its queue; formations that every unit
  has left are dropped every second. Off, a group order sends every unit to the one point, as
  TA did.
* **Steering** (`Sim::ground_step`): TA's `SteeringMode` (see FORMATS.md). Most kbots and
  the Commanders (2) turn standing; tanks, hovercraft, ships and the kbots that build or see
  radar (1) turn only on the move, setting off the way they face and coming round in an arc
  (but one standing where it can't, a building laid over it, turns on the spot to walk
  straight out). A unit slows into turns: at speed v, turning at its turn rate ω, it runs
  round a circle of radius v / ω, so it keeps under the speed whose circle reaches the place
  it steers for, d away and θ off its heading (ω·d / (2 sin θ); behind it a tighter circle,
  down to d / 4), braking at its `BrakeRate`; those that turn standing also slow by how far
  they face from their way, and stop to turn round. Routes never cut a blocked corner, so
  one through a pass running diagonally across the grid zigzags cell by cell: near such a
  zigzag a unit steers for its furthest waypoint (four on at most) that it can drive
  straight to, sliding past corners open on one side (`Sim::carrot`, `path::line_slides`),
  down the pass's middle, and standing on a waypoint past the next it goes on from there.
  With nowhere to go and way still on (told to stop, halted to fight, build or load, at the
  end of its way) a unit sheds speed at its `BrakeRate` and rolls on the way it faces by what
  is left, as TA's did, never turning back; blocked, it slides along what is in its way, as on
  its way, or stops there (`Sim::coast`). A driven unit brakes so too (`Sim::direct_step`).
* **Scripts** run their threads only when one is ready (most sleep most ticks), and walk
  the piece animations only while something moves. Each unit draws its scripts' random
  numbers from its own generator (seeded from the game's seed and its id), so they run in
  any order. Which engine calls a script answers
  (`defs::Callins`) is looked up once per unit type, and the sim makes them as TA does:
  `SetSpeed` to extractors (their draw) and wind generators (with `SetDirection`, whenever
  the wind turns), `SetMaxReloadTime` after `Create`, `MoveRate0..3` for aircraft,
  `RockUnit` on each shot and `HitByWeapon` on each hit (500 × the direction of the push, in
  the unit's frame: a jolt of about 3°), `SetSFXoccupy` (`Sim::occupies`: land, shallow, deep,
  wholly under water, carried: amphibians change form), `TargetCleared`, and `QueryNanoPiece` while building, or while a
  repair pad mends an aircraft (`Unit::mending`; the client sprays from the piece named:
  factories and TA's pads alternate). `tests/animation.rs` checks each
  against the shipped scripts.
* **Placement**: footprint cells must be free, dry or deep enough and flat enough;
  geothermal plants (`G` yard cells) must cover a vent, and vents never block. Extractors
  must cover a metal deposit cell, except on metal worlds (plain ground of 100 metal or more,
  `World::metal_world`); the HUD says so while placing one, and the AI's metal spots follow
  the same rule. Mobile units standing where a building is laid (its builder too) step off
  it (`Sim::step_aside`: a move to the nearest place they can stand, clear of the builder's
  next sites where there is one, ahead of their orders; from inside an obstacle a unit walks
  straight out); an enemy standing there blocks the site. A ground unit left standing in a
  building (a walk out that another building stopped) is put on the nearest free cell
  (`Sim::step_out_of_building`, looked at every eight ticks while it stands still): from in
  there no route leads anywhere, and a Commander building a block of solar collectors was
  walled in by them. Units a falling wreck covers are thrown clear of it, a cell or two, their orders
  untouched (`Sim::throw_clear`: sending each off it and back made thousands of new routes
  in a big battle).
* **Combat** (`combat.rs`): targets via a uniform grid; aiming through the unit's own
  `AimPrimary` script; the muzzle the piece `QueryPrimary` names, where it is once `FirePrimary`
  has run as far as its first wait (see FORMATS.md: tried on a copy of the script,
  `Sim::trial_script` and `host::TrialHost`, which changes nothing; the function itself runs with
  the unit's other threads, as ever); ballistic launch angles solved
  analytically; projectiles swept against unit spheres, and against the faces of an enemy's
  buildings as their pieces stand (`building_entry`; one fired at the building counts as well where
  it passes the middle within the sphere, no higher than the roof; each piece's faces lie in a tree
  of boxes, `PieceShell`, and the few buildings wider than any unit's sphere are listed apart in the
  grid, `UnitGrid::query_hits`, so that no shot looks far round for the rest), going off where they
  meet the first
  unit along the tick's flight, or the ground or the sea (`Sim::spent` keeps those that ended,
  and the explosion event says how far through the tick, for the client to draw the last
  stretch and set the blast off as the drawn shot arrives); TA/Spring edge falloff; deaths run
  `Killed`, spawn wrecks, and trigger `ExplodeAs` blasts (which can chain; a blast no archive
  has is none, as in TA: see FORMATS.md). A piercing shot (`noexplode=1`: the Commanders'
  D-gun) goes off at nothing: it harms each unit it passes through, and each within its area of
  effect of its flight (half its `areaofeffect`, 24 px for the D-gun) once it is that far from
  the gun (never back over the Commander's side, where its builders stand), and hits the
  features in its way as its blast would (trees catch fire by its `firestarter`, 70 for the
  D-gun, the rest are destroyed, a wreck heap and all); meeting the ground or the water it runs
  on along it, to the end of its range (`WeaponType::ends_at_range`: 240 px for the D-gun, as in TA, whose
  `weapontimer` of 4 s would take it 800), or of its `weapontimer` with `noautorange=1`.
  Aiming never kills a script's aim: the script's own `signal` ends the last one when a new
  one starts, and some guard a step from it (see FORMATS.md). A new aim is asked for once
  the last has answered (else after three seconds): after every shot, as soon as the target has
  moved a third of a degree, and after a "no" every 0.2 s; older aims still running are
  `ThreadTag::OldAim`, their answers dropped. An aim whose piece is still turning is asked anew
  too as the target moves, so that a slow turret turns to where its target is by now, but not in
  the tick that turn ends (`CobInstance::turn_wait_ends`): it answers then, and asked anew every
  tick it never would (a gun on the march then fires a tenth as often: judge a change here by
  every gun's rate of fire at what passes, and on the move). A script busy with anything else
  (unpacking, changing state) is left alone. A yes holds while the target stays within the
  weapon's `Tolerance`, 5° at the least, of where it was aimed with it (`combat::aim_holds`);
  gone further, the gun waits for its next answer. (A burst goes on along the aim it began
  with; a driven weapon fires on its script's last answer while its sight moves.)
  A gun fixed to its unit (`turret=0`) fires only at a target within its `Tolerance` of the
  unit's heading (`combat::bearing_within`; about 16° where its file gives none), and its unit,
  standing, turns to it (`Sim::face_to_fire_fixed`). What turns to its target by itself needs no
  bearing: a missile launched upright (`vlaunch=1`), and a homing shot of a unit whose file says
  which way its shots leave (`[LAUNCHDIRECTIONS]`: Supreme Commander's ships' torpedo tubes).
  A turret, or a missile launched upright, that the script has no function to aim never fires
  (`WeaponDef::needs_aim`): it is none of the unit's weapons, but kept aside (`UnitType::unaimed`),
  since mods give one to what is unarmed so that it can be sent along with an attack. An attack
  order brings such a unit as near as the weapon would reach (`Sim::comes_along_to`), or as near as
  a gun beside it needs where that can hit the target. Any other weapon counts as aimed where no
  function aims it.
  Command-fire weapons (D-gun, bombs) fire on `ManualFire` orders, and on attack orders
  when they are the first weapon (bombers; the Phoenix and Hurricane carry an anti-air
  laser beside their bombs, and used to fire only that) or nothing else the unit carries
  can hit the target; the Commanders' D-gun is their third weapon and waits for manual
  fire. A second or third weapon whose own bad targets (`wsec_`/`wspe_badTargetCategory`, not the
  unit's `BadTargetCategory`: `UnitType::own_bad_targets`) name an attack order's target leaves it
  to the others and keeps choosing its own targets as with no order (`Sim::takes_order`,
  `Sim::keeps_to_own_targets`; not a command-fire weapon, nor with `+shootall`): the Skeeter
  lasers the boat it is sent at, its anti-air missiles go for the aircraft about, else the nearest
  enemy, and it closes to its laser's reach. Fire at will takes on only what its
  side sees: a radar or sonar contact in the fog of war is fired on by an order alone
  (long-range guns firing at will on radar alone, at what nobody has spotted, outdo their cost), but for guns
  directed by radar (`Sim::fires_on_radar`): those a scenario sets to be directed by a spotter
  (`Unit::radar_guided`, a placement's `radar_guided = true`), and all of a player with a targeting
  facility at work (`IsTargetingUpgrade`: Core Contingency's Targeting Facility,
  `Player::radar_targeting`, set at the economy's end from the facilities finished, switched on,
  their upkeep paid and not paralysed, as radars count: `Sim::working`; its owner's units only,
  not its allies', though they fire on what the team's radar shows). What a weapon has had in sight
  it stays on out of sight too, in its reach, as TA's guns do (`Sim::keeps_contact`): as long as that stands
  where it was or shows on radar, and through ten seconds of its moving unseen (`WeaponState::contact`, full
  while it is seen, counted down by `Sim::note_contact`; TA's stay on it wherever it goes, ours are not led
  by an army all the way through the fog for a glimpse of it). Return fire answers out of sight as well:
  whoever is hit knows where the shot came from, and nobody beside them does; each hit fills the count. One in
  sight takes its place at the next look round, Stop lets go of it (`Unit::forget_unseen`), and so does its
  cloaking, teleporting or being carried off. An attack order on it stands as long, its unit where it is and
  not a step nearer, and an attack-move halts for it (`Sim::fires_on_unseen`); a gunship fires on at it
  without strafing round it. Not planes, whose runs are about where something was last seen. A plane's
  bombs also find their own targets on patrol and attack-move with fire at will
  (TA's bombers stand on hold fire, `StandingFireOrder=0`): what its side sees
  within its bombs' lead plus 160 px (`Sim::bomber_lookout`; the lead is 460 to 565 px for
  TA's bombers, beyond their 350 px sight), the nearest first. It keeps the target for its runs
  (not cleared after a drop; a building through the turn out of its sight as well,
  `Sim::held_building`) and flies on along its way once the target is gone; a plain move
  bombs nothing. An attack order closes to the reach of the weapons it fires.
  Out of sight and off radar, an attack order goes for an enemy building all the same
  (`Sim::goes_for_unseen`: it stands where it was found; not a cloaked one; a unit that cannot move
  keeps one within its reach), as orders to capture or reclaim one do (`Sim::target_or_building`). What
  can move, and no gun of the unit's is on any more, is lost (`Sim::lose_contact`): a unit that can move goes on by attack-move to where its side
  last saw it, never to where it is by now. The place, and the way it was going, is noted each tick for
  the target attacked (`Unit::quarry`), every eighth for those further down the queue (`Trail::sightings`:
  an area attack's, or those given with Shift, whose turn comes when whoever found them may be gone; the
  lines on the battlefield and the minimap go there, `Game::target_place`). Found on the way, in sight or
  on radar, it is attacked again. Not found, the orders queued behind are next; with none, it is looked
  for further (`Sim::look_further`): by aircraft a sight and a half to either side of the first place
  (`AIR_LOOKS`, three in all), by anything else, unless it holds its position, ten seconds of the
  target's way on. Then an aircraft flies back to where it stood when it was given the order
  (`Trail::post`), and anything else stays. A plane makes for where its target would be by the time it is
  there, going on as it was, and its bombs are let go on that run (`Sim::seek_quarry`): a bomber sees
  nothing that it could still bomb on it. A unit that cannot move ends the order, and so does one told to
  attack what is hidden already: it has no last place to give away. (Planes halted over the enemy's base
  as their run carried them out of sight of a target, and landed there, issue 283.) On an attack-move or a
  patrol of its own a plane comes round once for what it flew past (`Sim::came_upon`, `Sim::come_round`:
  not a bad target of its weapon's, which it fires on in passing): a bomber, free to fire, lets its bombs
  go from farther off than it sees, and dropped none on anything that can move unless another unit had it
  in sight. A mission's script knows what it names, seen or not (docs/FORMATS.md).
  An aircraft fires nothing until it is up (`Sim::clear_of_ground`: a third of its cruise altitude,
  30 px at most, over the ground or water). Shells pick targets
  they carry to (v² / g on level ground, with the height between: `Sim::weapon_reach`).
  A shot fired by hand (`Projectile::by_hand`, its unit driven in first person) meets friend and enemy
  alike. Of the others, direct-fire shots pass through friendly units; shells, bombs, blasts and the D-gun still cause
  friendly fire. A weapon that says `collidefriendly=0` (`WeaponDef::passes_friends`: Supreme
  Commander's, nearly all) sends its shells and missiles through friends too, meeting only what
  they were fired at among them; one that says `noselfdamage=1` (`WeaponDef::no_self_damage`: all
  of Supreme Commander's) spares its own unit its blasts, as its bombers flew into their own
  bombs' and its tanks hit the friend beside them. Flames harm neither the unit that throws them
  nor its side: they pass through friends, and their blasts spare them. Only weapons that can
  engage aircraft hit them in flight: bombs fall past the other bombers of a strike (ten Thunders
  over one target used to shoot each other down) and shells pass under planes overhead; no shot
  strikes a friendly plane in flight, and a plane shot down in the air blows up without touching
  the aircraft flying round it. Only `waterweapon`s reach what is wholly under the water
  (`Sim::submerged`, `Sim::submerged_at`: submarines as deep as they run, TA's underwater buildings
  standing on the sea bed whatever their height, other units, and submarines aground, on the sea bed
  covered by it), by shot or blast, of their
  own accord or by an order (an attack order none of a unit's weapons can reach ends at once; a
  destroyer sent at a submarine closes to its depth charges' reach, not its guns'). Torpedoes reach
  only what reaches into the water (`Sim::in_water`). A unit partly in the water is met where it
  meets the water (`reach_sphere`): by torpedoes at its collision sphere with the middle no higher
  than the surface, by other weapons no lower, which aim at its part out of the water (aimed at its
  middle under the surface, a laser went off on the water in front of an amphibious K-bot). A
  torpedo fired under its target's depth rises to it over its first 48 px and runs level at it
  (`projectiles::torpedo_aim`), as one sent along the straight line up from a submarine ran into
  the sea bed rising to the shallows, and runs at least as far as its range.
  `toairweapon` weapons engage only aircraft, other direct-fire and guided weapons both,
  shells and bombs only the ground; an attack order fires any of them at what it names, but a
  weapon naming its only targets (`OnlyTargetCategory<n>`, `UnitType::weapon_only_masks`,
  `Sim::only_allows`, part of `Sim::takes_order`) takes no other, by order either: Supreme
  Commander's anti-air. A weapon takes its bad targets on last, only when no other
  enemy is in reach, and turns to a better one coming into reach (`Sim::bad_target`,
  `Sim::can_engage`, `Sim::find_target`'s first key): the categories its unit's
  `BadTargetCategory` names, or the weapon's own `wpri_`/`wsec_`/`wspe_badTargetCategory`
  (category tokens are sets, `CategorySet`: a bit for each of up to 256 tokens;
  `UnitType::weapon_bad_masks`). TA's anti-air units name NOTAIR (the AA K-bots, missile trucks
  and towers, flak, fighters take aircraft first, and a tank only with no aircraft about), its
  other armed units VTOL (an aircraft last), the cruisers' and destroyers' depth charges NOTSUB;
  units chase only what they take on first (`Sim::engages`), and an attack order still sends a
  unit at a bad target. A player's `+shootall` (`Player::shoot_all`, `Command::SetShootAll`)
  makes every target alike, the nearest first. (The anti-air hovercraft carry the ground
  hovercraft's tags in TA's files and are read as anti-air: `defs::target_tags`. A weapon whose
  bad targets are every unit a player can field that it could hit would never fire of its own
  accord; TA's own have none, mods' tags of their own make some, Total Mayhem's flak listing
  `ALL`: its bad targets are lifted, `defs::lift_bad_targets_of_everything`. Units nobody builds,
  reached from no side's Commander through the build menus, don't count: Escalation's joke unit
  and mission-only units lack its `ALL`, which kept the Raptor's Starburst Missiles silent.)
  Among the
  rest the unit that hit it in the last two seconds first. Return fire answers only an enemy, seen or not
  (a friend's shell or blast splashing it is not: in a big battle most of the shots had soon
  turned on friends), only with weapons that can hit the attacker (a bad target too), and only
  once the unit is finished; a weapon takes it on when it has no target, or
  from one of its own choosing that can't fight back (no weapons) with the attacker in reach.
  An idle unit that roams or manoeuvres goes after an attacker out of its reach only if one of
  its weapons would take it on and its `NoChaseCategory` does not name it. Hold fire drops
  targets kept from before.
  Line of fire: before a shot, straight weapons trace the line and cannons their arc
  (every 16 px, short of the last 24) against the ground; a target chosen automatically
  that the ground hides is passed over for two seconds (`WeaponState::blocked`), so units
  behind a hill or ships under a bank take on what they can hit. A target named by an
  attack order is fired at regardless, as in TA. Guided missiles and bombs are not
  checked.
  Friends in the way (`Sim::friend_in_the_way`): nor does a unit fire with one of its side in
  the way of a shot that would hurt it: on the line of a missile (launched upright, from the top
  of its climb, `WeaponType::climb`: it goes over what stands round its launcher) or of a piercing
  shot, under the low part of a shell's arc (higher than 120 px over the ground it passes over
  everything), or within half the width of a blast of 48 px or more where it comes down (bombs
  only by their blast). Planes in flight, the shooter and the target don't count, nor does the line
  of a shot that passes through friends (`WeaponType::passes_friends`: lasers, other straight shots
  and flames, which never harm their own side, and what says `collidefriendly=0`): only its blast. An
  automatic target is passed over for two seconds, as one the ground hides; an attack order on an
  enemy waits for a clear shot. Deliberate fire goes as ordered: manual-fire weapons (the D-gun, missiles),
  shots at the ground, at one's own units or at missiles. Only the unit grid's cells with a
  friend in them are searched, and an answer holds for six ticks
  (`WeaponState::friend_check`); at 20,000 units the weapons take about 0.4 ms a tick more.
  In a siege of 600 Peewees against a Core line the line hit its own towers 39 times in 40
  s without it, once with it (`tests/friendly_fire.rs`).
* **Firing arcs** (`FiringArc<n>`, `UnitType::weapon_arcs`, `defs::WeaponArc`): a weapon with an
  arc takes on, aims at and fires at only what lies within it, its heading counted from the unit's
  front and seen from where the weapon aims from (`Sim::arc_allows`; `Sim::find_target` passes
  the rest over, and an attack order's target or an attacker out of it is left to the unit's other
  weapons); the turret that cannot bear neither aims nor fires, so the Fatboy's guns on the far
  side from a target no longer fire through its own hull. One slaved to its unit's body
  (`SlavedToBody<n>`) turns its unit, standing, at its turn rate until the target is in its arc
  and as near its front as `SlavedToBodyArcRange<n>` says, two degrees inside both where they
  leave room (`Sim::face_to_fire`, `WeaponArc::turn_for`, `Sim::turn_to_fire`: the first such
  weapon with a target in reach; not a unit on its way, driven, carried, stunned or held still by
  its script, nor an aircraft). As it turns its turrets fire on, but one the turn has carried more
  than `TURN_DRIFT` (about 5.6°) off the way it last aimed holds its fire and aims afresh: aimed
  before the turn, its shot would leave wide of its barrel. TA's own weapons have no arcs: its
  `turret=0` weapons are not these. A weapon fired from the water alone
  (`firesfromland=0`, `WeaponDef::water_launch_only`) waits for its unit to be in the water
  (`Sim::weapon_can_fire_from`).
* **Paralyzers** (`paralyzer=1`): stun instead of damage; TA's damage number is the stun
  time at 60 per second, extended per hit up to a minute. Stunned units freeze entirely.
  Aircraft and `ImmuneToParalyzer` units are unaffected.
* **Kamikaze** units (mines, the Invader) blow up as `SelfDestructAs` when an enemy ground
  or sea unit comes within `KamikazeDistance` (`Sim::check_kamikaze`). Those that move and carry no weapon
  (`UnitType::walking_bomb`) take attack orders: on one they go past whatever they meet
  (`check_kamikaze` leaves them alone) and go off at their target (`update_attack_order`): within
  their reach of a unit's side, within a cell of a place or as near as the way goes. What flies only
  a bomb that flies gets at; with no way nearer, the order ends.
* **Stockpiles and interception**: `stockpile` weapons (nuclear missiles, anti-nukes) build
  one missile per reload time, paying metal/energy per tick like construction (up to 10 in
  stock); launches draw from the stock. Sent at a unit, a guided missile that does not say
  `tracks` and is no interceptor (TA's nukes, its EMP and tactical missiles, and its rockets
  launched upright: the Merl's, the Diplomat's, the Wombat's, the Nixer's, the Dominator's and the
  missile ships') goes to the ground the unit stands on as it is launched (a unit in flight: where
  it is in the air then) and never follows it, as TA's did: the projectile's target is that place
  from the launch (`Sim::launch_target`, `WeaponType::strikes_a_place`; for a strategic missile
  the radar path, impact marker and countdown show it). So a rocket truck hits buildings and units
  standing still, and misses those that move on meanwhile. Missiles that say `tracks` follow their
  target (TA's anti-air missiles, torpedoes and depth charges, the Krogoth's rockets).
  Interceptors (`interceptor`) fire automatically at enemy `targetable` projectiles headed into
  their `coverage`; the interceptor chases the missile (`Target::Projectile`) and both break up
  without the warhead detonating.
  One of TA's class alone fires from its stock, as TA's anti-nukes do: without a `stockpile` it is
  a mod's range circle (TA: Escalation's `RANGE_*`, `WeaponDef::range_ring`), never fired.
* **Missile timing**: `flighttime` is a missile's lifetime; on vertically launched missiles
  `weapontimer` is the climb before guidance (elsewhere it doubles as the lifetime). The
  climb starts at the weapon's `startvelocity` (none, for most) and gathers speed at its
  `weaponacceleration`: a Merl's rocket rises about 600 px in its five seconds (at full speed
  throughout it rose 2,000 px and ran out of fuel before it came down). A vertically launched
  missile with a `turnrate` is guided whether it says `guidance` or not (TA's own all do; Total
  Mayhem's nine vertical launchers leave it out, and their missiles climbed for ever or, a nuke
  leaving its tube at rest, hung over the silo). At the top of its climb, straight up, it takes
  its target's heading and turns over towards it (taking north's, it hooked round). TA's `cruise`
  missiles launched upright (its strategic ones: both nukes, the EMP and tactical missiles) then
  fly level at the height of their climb, some 650 px up, and dive onto their target once it is
  60° below them (`combat/projectiles.rs`, `cruise_aim`; one under 128 px over the ground climbs
  back to it first): steered straight at the target from the top of the climb they came in a
  few degrees above the ground and went off against the first hill, building or tall unit in
  front of it, 100 to 500 px short (`tests/nuclear.rs`). A missile that flies in an arc
  (`trajectoryheight`, TA Reborn's, `WeaponType::loft`) steers for a point over its target as high
  as its distance across times that (`lofted_aim`), and leaves at it where it is not launched
  upright (`Sim::launch_pitch`): it climbs, turns over and comes down onto its target from above
  (the Supreme Commander factions' tactical missiles, `combat/launch_tests.rs`).
  A missile's speed goes from its `startvelocity` by its `weaponacceleration` towards its
  `weaponvelocity` and stops there (`WeaponType::speed_after`, `speed_limit`): TA's gather speed
  up to their top speed; one launched faster than its top speed is never pulled down to it, and
  with a negative acceleration slows as it flies, no slower than its top speed (and never turned
  about). TA: Escalation makes its vertical missiles so (its missile batteries', the Raptor's,
  battleships', the Abyssal's and Vortex's: 360 to 1,280 px a second out of the tube, a
  `weaponvelocity` of -1 to -10, slowing by 12 to 300 px a second each second); held to their top
  speed from the first tick, half a pixel a tick, they hung over their launchers until their
  flight time was up and went off there, an Abyssal's on itself. Launched upright at a negative
  speed, a missile goes straight down (its pulse bombs). `tests/mod_missiles.rs` (ignored, with
  `TA_TEST_MOD`) fires every missile of a mod at an enemy and reports how far they got and where
  they went off.
* **Vision** (`vision.rs`): per-player line of sight, radar, sonar and jamming on 32 px
  cells, rebuilt from precomputed disc spans every 6 ticks, plus sticky "explored" bits.
  `Sim::seen_by` gives Visible / Radar / Hidden; automatic targeting ignores hidden units
  (radar contacts are engaged by an order, or at will by guns directed by radar). Radar doesn't
  see what is wholly under the water (`Sim::submerged`: submarines, underwater buildings); sonar
  does.
  Deterministic, so the AI and targeting may use it.
  TA's "true" line of sight (`GameRules::true_sight`, `Sim::set_true_sight`): hills hide
  what is behind them. The ground's height at each cell's centre (the sea's surface over
  water) is kept, and line of sight is traced ring by ring out from the eye (the unit's
  height plus its size, 16 to 72 px; a target's top 16 px over its ground): each cell's
  horizon is the steepest rise on the line back to the eye (its own or the cell's before it,
  from a table per radius), seen when its top clears the horizon before it; integer maths,
  each cell once (2,000 units: about 6 ms a rebuild, against 0.4 ms for discs). Radar and
  sonar stay discs.
* **Acid seas** (TA's `waterdoesdamage`, `Sim::water_damage`): once a second, what is in
  the water (ships, and anything on the bottom; hovercraft and aircraft spared) loses the
  map's `waterdamage` in health, without scripts, alerts or a killer's credit. A second
  being the unit, as Spring's TA engine read it.
* **Self-repair** (TA's `HealTime`, its Commanders' 27; `Sim::heal_units`, after the acid seas):
  a finished unit of a type that gives one regains 100 hit points every `HealTime` seconds, a share
  each tick, up to its full health, at no cost (docs/FORMATS.md).
* **Orders**: move, attack, fight (attack-move), patrol (reached points cycle to the back of
  the queue; builders assist, repair and reclaim beside the route), guard (follow; builders
  assist the guarded unit's construction), build, repair, reclaim, capture, load, unload,
  manual fire, stop. Work found automatically that turns out unreachable is remembered and
  skipped.
* **Upgrades in place** (`sim/upgrade.rs`; a unit type's `UpgradesTo`, Supreme Commander's
  factories, extractors and radars): `Order::Upgrade(type)` at the front of a unit's orders builds
  that type on the unit itself (`Unit::self_work`: the job and its work, of the type's
  `build_work`), with its own `work_rate` and that of builders helping it (guard and repair orders
  on it: `Sim::needs_work`, `apply_build_power`), paid by `Economy::spend_work` as construction is,
  so it stalls with the economy. A factory makes nothing meanwhile (`update_factory` returns while
  its first order is an upgrade or an enhancement to install; a factory's orders take both,
  `order_unit`); anything else works on. Its guards help with it, not with the unit on its pad
  (`update_guard_order`; a guard's help with that gives way, `update_repair_order`). A type whose
  footprint is larger than the unit's upgrades only while no other building stands on the ground it
  takes besides (`Sim::room_to_become`: refused, or called off, its metal back). The order taken off the front (Stop, an
  order not queued, `DropOrder`) calls the work off at the unit's next `update_orders`, its metal
  back (`cancel_self_work`); a capture drops it. Done (`finish_upgrade`): the old unit is taken off
  the map as given up (`removed`, its ground released at once) and a unit of the new type spawned
  finished in its place and heading, with the old one's share of health, its orders after the
  upgrade, a factory's queue, route, repeat and the unit on its pad (re-pointed to it), its states
  and experience; builders guarding or mending it go on with the new one, and
  `SimEvent::UnitUpgraded` lets the game carry its selection and control groups over
  (`Game::carry_over`). `UnitTypes::upgrade_chain` lists a type's steps; orders may name a step past
  the next (queued after it), which fails if it reaches the front first.
* **Enhancements** (`sim/enhance.rs`; a unit type's `[ENHANCEMENTS]`, Supreme Commander's
  commanders'): `Order::Enhance { index, remove }` at the front of a unit's orders installs one as
  an upgrade is built (`SelfJob::Enhance`, the same `self_work`, helpers, payment, stall and refund),
  the unit standing; a removal is done at once. `Sim::enhancement_fit` says whether one may be
  installed (its prerequisite installed, not already there). Installed (`set_enhancement`), it
  takes its slot in place of the one there, and the unit's figures are made again from its type's
  and every enhancement installed (`Unit::boost`, a `Boost`: most health, mending, build power,
  sight, radar, sonar, weapon slots, menu, cloak, stealth; none for a unit with none, so TA's units
  read their type's). Whatever reads those reads them through the unit (`Unit::max_health`,
  `weapon_slots`, `work_rate`, `build_options`, `ai_build_options`, `sight`, `radar`, `sonar`,
  `heal_ticks`, `cloak_costs`, `stealthy`), never the type's alone. Health rises with the most and
  falls to it; a slot whose weapon changed starts afresh, and a stockpiling launcher swapped or
  gone takes its missiles and the one under way with it; the script's `SetEnhancement(index, on)`
  is called; `SimEvent::UnitEnhanced` follows. `Unit::enhancements` is in the checksum. The
  interface gives an enhancement chosen from a type's list to the selected units of that type
  alone (`game::enhancement_orders`): the index is the type's.
* **Abilities for mods** (docs/MODDING.md, "Abilities"; Supreme Commander's units use them), each a
  key a unit or weapon may give, compiled into `UnitType::abilities` (`defs::Abilities`: the toggle,
  jamming and stealth fields in whole pixels, remote viewing, the aura) and `WeaponType::min_range`
  and `WeaponType::stun`; with enhancements, read through `Unit::abilities` (the `Boost`'s), with
  their production and upkeep (`Unit::metal_make`, `energy_make`, `enhancement_upkeep`, which
  `economy_end` and `flows.rs` count alike). **Minimum ranges** (`Sim::too_near`, from where the
  unit stands to the target): `update_weapons` passes a target within one over (an automatic one for
  `BLOCKED_TICKS`), `find_target`, `target_valid`, `within_reach` and a driven unit's aim leave such
  targets out, and an attack order whose firing weapons all have one backs its unit off to the middle
  of its band (`Sim::keep_off`). **Weapon toggles** (`sim/toggle.rs`, `Command::SetToggle`,
  `Unit::toggled`): the unit's figures made again as an enhancement's are (`Sim::refit`, the
  toggle's slots over the enhancements' in `enhance::boost`), `SetToggle(on)` told,
  `SimEvent::UnitToggled`. **Stealth fields** stamp `vision::RADAR_STEALTH` and `SONAR_STEALTH` (bits
  64 and 128) for their owner's side, which `Sim::seen_by` reads beside `stealthy()` (missiles are
  not hidden by them: jamming hides those). **Remote viewing** (`sim/remote_view.rs`,
  `Order::RemoteView`): the order pays the viewer's energy each tick it is at work and sets
  `Unit::remote_view`, and `rebuild_vision` adds a line-of-sight sensor there with an eye
  `REMOTE_EYE` over the ground. **Stuns** (`combat/stun.rs`): a stunning weapon's blast (or its
  firing, `paralyzeonfire`) sets `Unit::paralyzed_until` of the enemies in reach, as TA's
  paralyzers do, after its damage. **Regeneration auras** (`sim/aura.rs`, `Sim::mend_round` after
  `heal_units`): once a second, the strongest aura over each of a side's damaged units mends it;
  nothing runs without an aura in the game (`UnitTypes::auras`). `Unit::toggled` and
  `Unit::remote_view` are in the checksum where set; TA's games sum as before.
* **Shields** (`sim/shield.rs`; docs/MODDING.md, "Shields"; Supreme Commander's units use them): a
  unit's or an enhancement's shield keys compiled into `Abilities::shield` (`defs::Shield`: hit
  points, regaining a tick from a delay after a hit, ticks a collapse keeps it down, a bubble's
  radius across and height, its upkeep a tick; an enhancement's in place of the unit's own, `boost`),
  `UnitTypes::shields` saying whether any type has one (none: nothing of it runs). A unit's state is
  `Unit::shield` (`ShieldState`: hit points, up, charge to come, collapsed, last hit), made whole as
  it is first powered, dropped (`refit`) when its make changes. Each tick before the interceptors
  and projectiles (`Sim::update_shields`): it is up while its unit is finished and whole (not
  being taken apart by its side), not carried, switched on as the economy charges upkeep
  (`Sim::shield_switched_on`) and its upkeep paid
  (`economy_end` adds its `energy` while switched on; `flows.rs` likewise); unpowered it goes down
  and charges `RESTART_TICKS` once powered again (its hit points kept), collapsed it charges its
  recharge only while powered and comes back whole; up, it regains; each bubble up is listed where
  its unit stands (`Sim::bubbles`, an ellipsoid round its foot: its height stretched to its radius
  it is a ball, `Bubble::round`). A projectile's sweep meets the first dome of an enemy of its owner
  it comes into from outside (`Sim::bubble_entry`, `segment_entry` in the dome's round space: not a
  strategic missile, an interceptor or a `waterweapon`; an aircraft's shot under a dome at its first
  stretch at once), before the units and the ground (`Impact::shield`), and bursts there
  (`Sim::blast` with `struck`); a missile whose impact was planned with an interceptor's flight
  checks its dome as it reaches it (collapsed by another shot that tick: worked out afresh, and it
  flies on), and a piercing shot's sweep (`noexplode`) stops at the dome and spares what is under an
  enemy's dome it came at from outside (`Sim::shielded_from`). A blast (`Sim::blast`, `explode_at`'s
  body; not a `waterweapon`'s or a strategic missile's, which pass the domes as their shots do)
  first meets the domes up of the source's enemies with its middle outside them and in its reach
  (`Sim::blast_on_bubbles`; how far it is from
  a dome, `Bubble::distance_out`, is the ellipsoid's first-order estimate, never more than the true
  distance): each takes what reaches it as a unit at its surface would (falloff; the struck one
  all), through cheats, perks and mutators, and lets through the share it could not hold
  (`Cover::through`): the units under it take that much of their own damage (a stun nothing:
  `stun_round` asks `Sim::shielded_from`). A personal shield takes `damage_unit`'s damage before the unit's health
  (`shield::absorb`), but its own blast. Events: `ShieldHit` (where, how much), `ShieldChanged` (up,
  down, collapsed). The state is in the checksum where a unit has one: TA's games sum as before.
* **Logistics for mods** (docs/MODDING.md, "Logistics"; Supreme Commander's units use them): air
  transports with slots (above, under Transports), and three more. **Teleporting**
  (`sim/teleport.rs`, `Order::Teleport`; `CanTeleport`, its type's or an installed enhancement's,
  `Sim::teleport_of`): the unit stands and pays its charge (`teleport::Charge` in `Unit::teleport`:
  its energy, a base and so much a pixel of the way, over its ticks, likewise, a tick's work each
  tick through `Economy::spend_work`, so it stalls as construction does short of energy: its pace
  the energy's alone, as a resurrection's), then lands at
  `Sim::teleport_landing` (`drop_spot`'s nearest place to stand; an aircraft at the place, as high
  as it flew), `SimEvent::Teleported` telling the client (`effects_teleport.rs`: the charge's sparks
  and glow, a flash and a ring at each end; TA's cloak sounds). The order gone, `end_teleport` drops
  the charge. **Drones** (`sim/drones.rs`; `[DRONES]`, a type's and its installed enhancements',
  `Sim::wanted_drones`, summed by the drone's type): made at once as their unit is finished or
  enhanced (`make_drones`, from `on_completed` and `set_enhancement`), linked both ways
  (`Unit::drone_of`, `Unit::drones`), guarding it and held to their leash, made again at their
  price after a loss (`update_drones` after the auras, `Unit::drone_work`), dying with their unit
  (taken off the map with one given up or upgraded: `carry_drones_over` hands an upgraded unit's
  to the one it becomes), changing sides with it (`change_owner`'s `drones_following`); nothing of
  it runs without drones in the game (`UnitTypes::drones`). **Factories that move**
  (`sim/mobile_factory.rs`; `MobileFactory`, `BuildPiece`: `UnitType::is_factory` with
  `mobile_factory`): `update_factory` hands them to `update_mobile_factory`, which builds the queue's
  next unit on the factory (`carried_by` and `factory` it, `carry_piece` the build piece:
  `follow_transport` carries it, `apply_build_power` builds it there) as the factory goes about its
  orders, and lets it go done (`release_product`: behind it on the nearest ground, or in flight
  and flying clear of it, its queue's entry for it taken off). A build job of its orders' (an
  assist, a repair, a reclaim) is theirs, the unit on it waiting meanwhile (the handlers' "begun"
  is a job not on it), and `finish_build_job` leaves the job on the unit on it alone
  (`Sim::built_on`): it builds on as it goes to its work. One that builds standing
  (`BuildStanding`, `UnitType::build_standing`: the Supreme Commander factions') holds its
  production while it is not standing still (`Sim::stands_still`: at rest, no way to go and none
  being planned in `way_requests`) or, walking or driving, stands on the sea bed:
  `Unit::build_hold` (`BuildHold::Moving`, `SeaBed`), the unit on it waiting, its script told
  nothing (still at work: the Fatboy's bay open), or `StopBuilding` as the hold begins with
  nothing on it yet, `OrderFailed` said as it comes to stand on the sea bed with work. Free to
  build, its script (one with a `StartBuilding`) is told `StartBuilding` and it holds
  until the script raises its build stance (`BuildHold::Readying`, the Fatboy's bay opening): it
  starts a unit, builds on it and lets it go only with `Unit::in_build_stance` up, as a factory
  starts nothing before its yard is open; the hold logic (`hold_build`) alone tells such a script
  `StartBuilding`. The game's build sounds and spray follow the hold. The computer players park
  one to build (`ta_ai`'s `mobile.rs`, `park`), never in their army. **Speed by layer**
  (`sim/speed.rs`, `top_speed`: a type's
  `land_speed` and `water_speed`, `LandSpeedMultiplier` and `WaterSpeedMultiplier`, and its
  toggle's `speed` while on) sets the top speed `ground_step`, `direct_step` and the formations
  go by; aircraft keep their type's.
  `Unit::carry_slot`, `Unit::teleport`, the drones' links, `drone_work` and `build_hold` are in the
  checksum where set; TA's games sum as before.
* **A unit's making and its end, for mods** (docs/MODDING.md, "A unit's making and its end"). **What comes
  out of the destroyed** (`sim/spawns.rs`; `[DEATHSPAWN]`, `ta_data::SpawnDef`): `process_deaths`
  notes each as it dies (`coming_out`: finished, not carried, not taken off the map; its moves,
  attack-moves and patrol points), and lets all of them out once its rounds of blasts are over
  (`let_out`), in the order they died: finished units on `spots_round` the place, clear of every unit
  standing and all on the ground of the first, within the unit limit (the dead's places counted free),
  before `check_defeat` asks who has nothing left. **Sides' own units**: `Sim::may_build` is the
  battle's restrictions (`is_allowed`) and the type's `OnlySide` (`sides_own`); orders, factories,
  upgrades, every build menu and the computer players' `is_allowed` go by it. **Who can be taken**:
  `Sim::can_be_taken` (`Capturable`, no Commander nor one carrying one).
* **Weapons that take over, for mods** (docs/MODDING.md, "Weapons that take over"; `combat/takeover.rs`,
  `ta_data::CaptureDef`). `damage_unit` is told the weapon and whose shot it was (`Hit`): where the blow
  would end an enemy's finished unit and the weapon takes over, `taken_over` changes its owner as a capture
  does (`change_owner`, with its cargo and drones, all of it within the unit limit), gives it the weapon's share of
  its health and notes in its rare state (`Unusual::taken`: reset by any other change of owner, in the checksum
  where set) which weapon it was, when, and the colours it had where it keeps them. `Sim::wears` says whose
  colours a unit is drawn in (`scene::colour_worn`), `Sim::lets_out` what comes out of it and in how many ticks.
  A shot of a `diesonhit` weapon that harms an enemy destroys the unit that fired it (`used_up`).
* **Units in numbers, for mods** (docs/MODDING.md, "Units in numbers"; `ta_data::SquadDef`, `RaiseDef`).
  **Squads** (`sim/squads.rs`, `SquadSize`): an order stays first in a factory's queue until its squad is
  whole (`order_made`; `Unusual::squad_made` counts), the next one started as soon as the pad is clear;
  `Sim::order_under_way` tells the interface how far all of it has come, `units_to_come` the computer players
  what is still to make, unit by unit. Each unit knows its squad by the first (`Unusual::squad`), for picking
  them together (`whole_squads`). **The unit limit** is asked for places, not units (`Sim::places`,
  `no_room_for`): every squad's worth of a type takes one (`Player::squads` counts those types alone).
  **Loose order** (`LooseOrder`): `crowd.rs` pushes two of one side apart only once both stand, `avoid.rs`
  steers round none of them, and `form` leaves them out of the march. **Weaving** (`Weave`): a bend of its
  course by the tick and its slot, on top of no other (`Sim::weave`). **Wrecks raised by going into them**
  (`sim/raise.rs`, `RaisesWrecks`): in a battle with such units alone, `Sim::raisable` lists the whole wrecks
  by feature, what each was, the colours it fell in and who is on the way to it of its own accord;
  `update_resurrect_order` hands over to `update_raise_order`. All of it is in the checksum where there is any.
* **Standing orders** (`Command::SetStates`, never touching the queue): fire (hold, return,
  at will) and movement. Idle armed units hit from beyond their reach answer by movement
  state: Maneuver advances on the attacker within a 420 px leash and walks back afterwards,
  Roam follows it anywhere, Hold Position stays.
* **Self-destruct** (`Command::SelfDestruct`): a five-second countdown, cancelled by the same
  command; the unit blows up as its `SelfDestructAs` weapon. **Factory repeat** re-queues
  each finished unit. A **unit limit** per player makes factories and builders wait.
  **Factories** start the next unit once the last is out of their footprint (it ignores the
  factory's walls until then, `Unit::factory`; the factory keeps it in its `yard`), whatever
  its route, or has stopped inside it (given another order there: to guard the factory, say),
  and the pad is clear: their own side's units standing still on it are sent off it
  (`Sim::step_aside`) to carry on from there, others are waited for. A factory needs its build
  stance to start a unit, not to keep building it (the mods' buildings leave it to build their
  modules with no spray), and a unit that cannot move is not sent out and holds nothing up
  (ESC's `ALL_L2` stays on its lab's pad). Taking the unit in
  production off the queue takes its frame apart, its metal back; taken off once finished (before
  the factory lets it go), it is let go all the same, and the factory takes off its queue only the
  entry of the unit it lets go (never the next one's). The unit in production rides
  the factory's pad (`QueryBuildInfo`'s piece, `Sim::follow_build_pad`), turned as the pad is
  turned (TA's plants spin it while they build: docs/FORMATS.md; `unit::piece_world_heading`) and
  keeping the heading it was left with when done. A factory with ways out (`[EXITS]`,
  `UnitType::exits`: Supreme Commander's roll-off points) builds it facing the one nearest where it
  goes next (`Sim::choose_exit`), on the pad from its first tick, and sends it to that way's end
  instead of past its front, on the factory's floor as it goes (`Unit::roll_off`, `unit::Way`,
  `Sim::settle`: the pad's height to the ramp's top, down the ramp to the ground); a ship is built at
  the surface, where it floats once done (a shipyard's pad is under the water, the Core's yard
  22 px deep), and a hovercraft on a pad under the water on it too. Construction aircraft at work
  face what they build and sway round it, as TA's do (`Sim::drift_round`, `Unit::drift`): once
  stopped and turned to it, 45 degrees round it sideways and back, smoothly (a cosine), no faster
  round it than three quarters of their turn rate, so they keep facing it; at a distance that
  keeps them within reach all the way round, eased in to over two seconds when they stopped
  further out. The sway is set from the tick it began, so it keeps no speed of its own. On their way
  to it (and anywhere they are sent) they fly as planes do, along their nose, slowing
  down to come round in a tight turn (`UnitType::turning_speed`, `flight_turn_rate`: TA's 90 a tick
  would take them twelve seconds to turn about),
  and glide to a stop within their reach over 40 ticks (`Sim::move_to_work`, `air::GLIDE_TICKS`).
* **A metal maker's own hand on its switch** (`Command::SetAutoSwitch`, `sim/auto_switch.rs`): off
  as its side's metal store is full, on again once a tenth of it is free. It undoes only what it
  did itself: one its owner switched off stays off.
* **Factories' standing orders** (`Command::SetMadeOrder`, `sim/made_orders.rs`): the fire orders,
  move orders and free movement a factory gives the units it makes: its own file's at first (FORMATS.md);
  a computer player's gives none, and its units start with their files'. The interface has
  them where factories alone are selected (`orders::made`).
* **Construction counts whole work**: a type's `build_work` is its `BuildTime` in
  worker-time ticks (× 30, raw 16.16) and a builder does its `work_rate` (`WorkerTime`, raw
  16.16) a tick, so any build takes exactly `BuildTime / WorkerTime` seconds (up to 2^40 and
  beyond; a 16.16 fraction a tick rounded down used to make big builds up to twice as slow,
  and the Vulcan and Buzzsaw never finished). What a tick pays, and the health it adds, is
  what the work done so far is worth less what it was worth before, so a build costs
  exactly its price. Repair, reclaiming (features and own units), resurrection, capture and
  stockpiled missiles count their work the same way; `build_progress` and the other 0..1
  progresses are derived from it. How long reclaiming and capturing take is in
  `sim/work_times.rs`: TA's times, taken from Core Prime's guide to TA
  ([reclaiming](https://guide.coreprime.net/en/ta/mechanics/reclaim/),
  [capture](https://guide.coreprime.net/en/ta/mechanics/capture/)), whose tables its tests check. A
  feature takes (metal + energy) / 60 + 0.5 seconds, whoever does it (aircraft half a second more); a
  unit about 10.7 times its metal / build power; a capture energy / 2000 + metal / 140 + 5 seconds, a
  minute at most, less for a damaged unit and more for one with kills. TA Reborn's own: a campaign's
  Galactic Gate (197,485 metal, and nothing builds it: `UnitType::fieldable`) takes half a minute, not
  a whole one, and builders share a job.
* **Clearing a site** (`sim/site.rs`): a building may be ordered over trees, rocks and wrecks,
  which TA refused. Its builder, come within reach of the site (`update_build_order`), puts an
  `Order::Reclaim` of the nearest thing standing there in front of its build order
  (`Sim::next_to_clear`), which comes round again when that is done, until the site is clear: the
  walking, the work and the pay are those of any reclaiming, several builders share it, and a wreck
  that comes down on the site meanwhile goes too. `Sim::clearing_for` tells a unit at it (a reclaim
  of something on its next order's site); taking the plan back takes the clearing with it
  (`Command::EditQueue`), and where the thing cannot be reached the build order is given up with it,
  said once. What is cleared is decided by definition (`site::clearable`): reclaimable, not marked
  to be taken by order alone (`autoreclaimable=0`: the walls), and with nothing left in the way once
  it and what it leaves have been reclaimed. Anything else on the site bars it, as do an enemy
  standing there and a builder that cannot reclaim. `Sim::placement_error_cleared` judges a site so
  and `Sim::placement_error` as it stands: the computer players choose clear ground by the latter.
* **A clear line to the work** (`Sim::build_line_clear`, `World::line_over_ground`; a unit type's
  `build_line_of_sight`, `BuildLineOfSight`: the Supreme Commander factions' builders): such a
  builder works only on what it has a clear line to over the ground, from its eye (`Sim::eye_lift`,
  as its sight over hills is reckoned) to 16 px over the ground or the water at the middle of the
  work's footprint or at its point nearest the builder, the ground read every half cell along it. `Sim::in_build_range` asks
  both, and every kind of nano work keeps to it (building, helping, repairing, reclaiming,
  resurrecting, capturing). `move_to_work` sends such a builder for the work itself, not for a
  square round it: it stops on its way once in reach and in sight, and where its way ends with the
  ground still in the way (its `move_request` the work's place, no `path_goal`) the work is out of
  its reach, as work too far is. Builders finding their own work round themselves leave such work
  alone (`work_round`, `repair_round`: they look only within their reach), as do those that cannot
  move (a guard's help); builders on patrol pass it by (`patrol_work`), and aircraft look down on
  theirs.
* **Construction under a stall**: each tick a builder's work is scaled by the stall factor
  (what the stores can pay of the demand); the last sliver of a build always gets at least
  one unit of work, so a starved economy still finishes what it builds instead of leaving it
  at 99.99% (and its builder stuck on it).
* **Abandoned construction** (`Sim::decay_abandoned_frames`): a frame nobody has worked on for
  ten seconds (`Unit::worked_at`, set by a builder setting it down or putting work into it, paid
  for or stalled; `FRAME_GRACE`) un-builds, the whole of it in a hundred seconds
  (`FRAME_DECAY`), its metal coming back as the work goes (not its energy), and is gone without
  a wreck when nothing is left; one set down and left at nothing goes at once. A factory's unit
  in its yard does not (the factory's to finish or give up; released when the factory is gone,
  it has its ten seconds from then), nor one a scene or a mission placed unfinished, nor one a
  builder has in hand (`Unit::build`: its arm still turning to it, or stepping off the site to
  come back to it; taken away under it, the builder's order was taken for done).
* **Unit figures** (`flows.rs`): what a unit makes and uses a second now (`Sim::unit_flows`: its
  production, the wind's and the tide's share, the metal under an extractor, upkeep while it
  is on, cloaking, and what its build job draws at full pace; `Sim::type_flows` for a type put
  somewhere), read-only, taken a second at a time from what `economy_end` credits and charges
  each tick, so the figures of all the units add up to the income and spending of the top bar
  (a test holds them to it). The hover card, TA's unit bar and the placement ghost show them.
* **Transports**: air transports hover over their passenger and attach it to the piece
  `QueryTransport` names (`BeginTransport`/`EndTransport` scripts); ships and hovercraft
  run `TransportPickup`/`TransportDrop`, whose `attach-unit`/`drop-unit` calls reach the
  sim as host requests (piece -1 stows the passenger inside). Their booms reach only so
  far, so a scripted transport comes alongside before it loads or unloads (`Sim::draw_near`, in
  `sim/ferry.rs`: to whichever cell in reach its way comes to first, so that a hovercraft on a lake
  stays on it for a unit on the bank; anew, ten times at most, where a crowd held it off, `TRIES`;
  where its way ends farther off than `SHORT`, the order fails and who is aboard stays aboard); a
  loading script that ends without taking its passenger fails the order at once, and an unloading
  one that ends without letting go (the spot is out of the boom's reach) has the passenger set down
  on the spot directly (`ThreadTag::Transport` tells when the script is done). Neither such a script
  nor one it started loads or unloads once the order is gone (`Thread::ordered`). Passengers leave
  collisions, targeting and orders, and die with their transport. An air transport with
  slots (`TransportSlots`, `sim/transport.rs`: compiled with each slot's piece, class and the
  slots it overlaps, the nearest of each larger class at rest) takes each passenger into the first
  free slot of its `TransportClass` (else of the smallest larger class: `transport::slot_for`;
  `Sim::room_for` is the room check everyone asks, `UnitType::fits` the computer players'), hangs it
  under that piece (`Unit::carry_slot`, `Sim::hang`), and sets every passenger down at once round
  the place (`Sim::unload_slotted`: the slots' layout twice as wide, turned with it, each on the
  nearest ground clear of the others); its capacity is how many of the smallest class it takes.
  Without slots an air transport carries one, as TA's.
* **Transports that load by their script** (TA: Escalation's; `sim/ferry.rs`, docs/FORMATS.md).
  `UnitType::loads_by_fire_orders` is told by the script itself (it takes units on, lets them go and
  compares the fire orders with 0 and with 1). To such a unit the fire orders say load, unload or
  carry (`ferry::{LOAD, UNLOAD, CARRY}`; one with a capacity of its own, while it is switched on:
  `ferry::by_script`): it fires at nobody, hovers rather than flies in passes, lands flat with its
  passengers inside, and is told `Deactivate` as it begins to come down, once its `Activate` is
  through. The ordinary orders go by the same script. `Order::Load` brings the transport beside the
  unit (a ship or a hovercraft by `draw_near`, to within the script's reach), sets the fire orders to
  LOAD and grants the script only the units its orders name (one it has no room for is left out, with
  those waiting behind it that are as tall: the script reckons its room by their height);
  `Order::Unload` flies it there and sets UNLOAD; then it carries. The button pressed meanwhile takes
  over (`button_pressed`), and a script that gets nowhere for ten seconds fails the order. The
  interface asks `orders::fire_orders` whose fire orders a selection shows (its guns', else its
  transports', in words of their own, `LOADING`); the classic one draws the unit's own pictures.
* **Commands to a script.** A first weapon that harms nothing, and that only an order fires
  (`commandfire`) or none at all (`interceptor`), is no gun (`UnitType::script_weapon`): an attack
  order aims it alone, at a unit of the player's own too (`takes_attack` in the game), and is over
  with the script's answer or the shot. TA: Escalation's gates are linked so, and Total Mayhem's
  lifters load. An air transport without slots whose script takes units on by itself is unloaded by
  it as well: the engine sets down the one on `QueryTransport`'s piece, `EndTransport` the others,
  while it runs.
* **Modules** (the mods' upgrades, docs/FORMATS.md): a unit that carries none takes on its own
  player's finished, loose units its script attaches (a building the module it made on its pad).
  A module takes no ground and stands where it was made (`UnitDef::takes_no_ground`,
  `UnitDef::cannot_get_going`); on its building it makes and stores what its file says
  (`economy_end` counts only a transport's cargo out; `Sim::unit_flows` shows it in the
  building's figures, none of its own), and it goes with it, captured or killed, whatever shields
  it.
* **Cloak** (`CloakCost`): energy per tick while cloaked (more while moving); cloaked units
  are hidden from enemies unless one is within `MinCloakDistance`; firing reveals them.
* **Veterancy**: kills earn experience (victim value / killer value); veterans reload up to
  30% faster, scatter up to 60% less and take up to 30% less damage.
* **Reclaim and resurrection**: features give their metal and energy, wreckage (a unit's corpse
  and its heap) its metal alone whatever its file says (`Sim::reclaim_value`, `Sim::is_wreckage`:
  docs/FORMATS.md); own units are taken
  apart like construction in reverse, refunding metal, and vanish without a wreck, in time by
  their metal (`work_times::reclaim_pulse`: a metal maker, which costs none, in a moment). Either
  pays when it is done, as TA's reclaiming does: a feature's metal and energy
  when it is reclaimed whole (the work stays on it if left), a unit's metal when it is gone
  (`Unit::reclaim_owed`, kept across goes, lost with it if it dies first). A unit is
  finished once (`Unit::finished`: its `UnitCompleted`, its count in the stats, switched on and
  set to hold fire as it is finished): while its side takes it apart (`Sim::being_taken_apart`,
  a builder took work off it in the last second), other builders' work on it only mends what is
  left of it, as TA's repair does, and the reclaim goes on to the end; patrolling builders pass
  it by, and repairers and guards have nothing to do there once it is mended. One left part
  taken apart is built back up as a construction is, paid for, and is whole again without being
  finished a second time. (A builder helping it was finishing it again every tick, and the
  reclaimer taking it apart again, for ever.)
  `CanResurrect` units (the Necro) pour a unit's energy cost into its wreck at their build
  pace and raise the unit whole (a wreck's unit is the first type whose `Corpse` names it).
* **Alliances**: each player has a team; allies share vision (kept per team), never target
  each other, and win together (`Sim::allied`, `is_enemy`, `vision_slot`). What a player
  shares goes to allies with room, in player order (economy end): by default the metal and
  energy its full storage would waste. `Player::sharing` (`Sharing`, set by
  `Command::SetSharing`: TA's `+sharemetal`, `+shareenergy`, `+setsharemetal N`,
  `+setshareenergy N` and the share panel's switches) stops either, or shares everything
  above a kept amount, which the giver loses as allies take it. `Command::Share` gives an ally resources and `Command::GiveUnits` units (not
  Commanders; passengers go with their transport, a factory finishes the unit in its yard
  for the new owner; `Sim::change_owner`, shared with capture). When a player leaves a
  multiplayer game and doesn't come back within a minute (`ta_net::ABANDON_AFTER`), the
  host issues `Command::Abandon`, and the first surviving ally takes over that player's
  army.
* **Air repair pads** (`IsAirBase`: pads and carriers) mend the friendly aircraft landed on
  their decks at their build pace, shared between them (`Sim::update_air_base`): only those that
  took a deck (`Unit::air_pad`), not those parked on the ground beside one, and none while the
  pad is switched off (TA's are `OnOffable`; switched off, a pad takes no aircraft either, and
  those on it or on their way there leave it). A deck is a model piece the pad's script names
  (`QueryLandingPad`: the Air Repair Pads have one), or the top of its model; one aircraft holds
  one. An idle aircraft takes a free deck within the pad's size and 24 px of it; a plane looks
  that much further again, as far as it flies on from its top speed before it stops (v² / 2 ·
  brake, at most 256 px: the Thunder and the Hurricane, sent onto a pad, stop 70 to 85 px past
  its middle, out of the pad's own reach). An aircraft on a mission (its order a patrol, an
  attack-move or an attack) worn below two-thirds of its health (`REPAIR_TRIP_HEALTH`, the only
  figure given for TA's) goes on a repair trip (`Unit::repair_trip`, `Sim::start_repair_trip`,
  looked at once a second): it takes the nearest free deck, however far (by distance, then the
  pad's id), of an allied pad or carrier that is finished and switched on, and flies there and
  lands as an idle aircraft does, its orders held (`unit_orders` leaves them; its weapons'
  targets don't keep it up). A deck held by an idle aircraft that needs no mending counts as
  free for a damaged one, on a trip or idle, which takes it: the other takes off and lands
  elsewhere. One on a trip, or being mended, keeps its deck; the others carry on with their
  missions and look again a second later. Mended, or its deck lost or switched off, it takes
  off and carries on with its orders (`Sim::end_repair_trip`); a new order (not one queued)
  calls the trip off. Idle aircraft, and those only moved somewhere, don't go looking for a pad.
  A pad at work names the first aircraft it mends that is still worn (`Unit::mending`, by id):
  its nano spray goes to it (`effects_nano.rs`), from the pieces its script names
  (`QueryNanoPiece`, asked as for a builder at work: TA's pads' scripts give their two beams by
  turns, and their files make them builders, `Builder=1`, `WorkerTime=200`), until it is mended;
  one whose script names none sprays nothing (TA's carriers: no `QueryNanoPiece`, no nano
  pieces).
* **The nanolathe's spray** (`effects_nano.rs`) is TA's: squares two of its pixels a side in four
  greens, none of them glowing, straight out of the nozzle at one speed (four pixels a tick) in a
  cone as wide at its end as the work, at most `CONE` of its length; back into the nozzle from what
  is reclaimed. How many follows the builder's worker time (its square root: a Commander's spray
  isn't a solid bar) and what of the work is paid for: none in a stall. From high above there are
  fewer and as much larger, so that none is under `LEAST_PIXELS` of the screen; close to the eye none
  is larger than `NEAR` of its distance; and all the builders in view share `NANO_MAX` squares (as
  the effects' level has it). They are drawn as sprites that are things, not lights
  (`SpriteInstance::solid`: a tint whose alpha is below 0), so they show on snow and sand, where
  light added to the ground is lost; the glow on the work is a light of its own (`nano_lights`).
* **Adjacency** (`sim/adjacency.rs`; a unit type's `[ADJACENCY]` bonuses and `AdjacencySize`,
  Supreme Commander's structures'): a finished building gives the finished buildings of its player
  whose footprints meet its own along an edge (`adjacency::contact`; through `World::building_at`,
  the cells round a footprint) the bonuses they take: of their size class, every token of the
  bonus's category theirs, and something of theirs for it to change (`Sim::takes_affect`). Each
  receiver keeps the shares summed by what they change and who gives them (`Unit::adjacency`, an
  `Adjacency`; none for TA's units), from at most `AdjacencySize` neighbours, those along the most of
  its edge first. Found at the economy's end (`Sim::update_adjacency`): the buildings standing
  otherwise than when last looked at (`Unit::adjacency_key`: finished, alive, of a player, on a
  footprint) are found in one pass, and they and the buildings round where they stood and stand are
  looked at again in slot order; with no type giving a bonus (TA's games) nothing of it runs, the
  game's sums as before. The factor (`Unit::adjacency_factor`: one and the shares, never below none)
  scales what a builder pays for its work (`apply_build_power`, `work_on_self`, `update_stockpile`;
  `Unit::metal_saved`, `SelfWork::metal_saved` keep what it was spared, so a frame or an upgrade
  given up, and a unit its side takes apart (`update_reclaim_unit_order`; an upgraded one keeps its
  upgrade's), gives back what was paid), upkeep and what is made (`economy_end`), a shot's energy
  (`Sim::shot_energy`) and a reload (`Sim::fire`), and the unit figures (`flows.rs`) say the same.
  `Sim::adjacency_given` and `Sim::adjacency_preview` (a building being placed) answer the
  interface, `Sim::adjacency_bonus` the computer players.
* **Repair patrols** (`sim/repair_round.rs`): a builder whose `DefaultMissionType` is
  `RepairPatrol` (TA: Escalation's repair tower upgrades, which its air repair pads make) mends,
  whenever it has no orders, the nearest damaged unit of its side or an ally's whose footprint is
  within its reach (finished, not carried, not being taken apart; aircraft too), looked for every
  half second, an `Order::Repair` put first, standing where it is. A module its pad has taken on (a
  unit carried by one that carries none, `Sim::module_at_work`) works where it rides: its orders and
  its nano-lathe's piece go on, where a transport's passengers' don't. (The mission was read and
  never acted on: the towers, which can neither move, patrol nor guard, stood idle.) A builder
  whose `DefaultMissionType` is `AssistPatrol` (Supreme Commander's engineering stations) works
  round it so (`Sim::work_round`): its player's unfinished units and units upgrading in place
  first (an `Order::Repair` helps build them), then its side's and its allies' damaged units, then
  wreckage but walls (`Order::Reclaim`), the nearest of each within its reach, none it found out of
  reach lately (`Unit::unreachable`). What either finds is marked its own (`Unit::auto_work`): the
  player's next order, queued or not, takes its place (`order_unit`), and its failing is no
  refusal (`give_up`). Neither kind is an idle builder while it waits for work
  (`Sim::works_by_itself`; `Game::idle_builders`).
* **Cheats** (`cheats.rs`): `Command::Cheat { player, cheat }`, taken only when
  `Sim::cheats_allowed` (the client sets it for games with at most one human, so replays of
  them agree). Standing cheats live in `Player::cheats`: double or half damage from the
  player's weapons and god mode for its units (`cheat_damage`, applied in `damage_unit`; a
  unit's own blast is never changed), instant build (`apply_build_power` finishes the job
  at once, free) and unlimited resources (storage filled at the economy's end). One-off
  cheats fill storage, place units (`place_units`: buildings on the nearest free sites,
  others on rings around the spot, aircraft anywhere), destroy, mend or promote units,
  lift a mission's build restrictions and defeat the player's enemies (a mission is won).
  `Cheats::used` marks a player who cheated.
* **Fires**: explosions set flammable features alight with the weapon's `firestarter`
  percent chance (most lasers and missiles); a burning feature spreads to flammable
  neighbours (`spreadchance`) and scorches units nearby with its `burnweapon` every
  `sparktime` seconds, then after `burnmin`..`burnmax` seconds becomes its `featureburnt`
  (`Sim::ignite`, `update_fires`; `FeatureIgnited` events). The client shows the
  `seqnameburn` flame animation. Features are found by square (`features.rs`'s
  `FeatureGrid`, 64-cell squares: blasts, fires, patrols' reclaim and the client's view and
  pointer ask it, `Sim::features_near`; the answers in index order, as a look at every
  feature gives them).
* **Alerts and statistics**: enemy fire on a player's units, or an enemy taking one apart, raises
  `UnderAttack` (at most every 10 s per player: `Sim::alert`). The client keeps the places that happened at (`Game::alerts`, the last
  24, for the alert key: F3 or Backspace looks at the newest, and pressed again within eight
  seconds at the one before, a fight being one stop: `nth_alert`) and puts up a notice that goes
  there when clicked (`Link`); a long fight is told once, not every ten seconds
  (`attack_is_news`: not again within 30 s or 700 points of the last). Players keep totals
  (built, lost, kills, resources produced and spent) and a sample every 30 s (income, army
  value, unit count) for the statistics.
* **Aircraft**: climb to cruise altitude (2 px a tick, rising with the ground at least: never
  under it; a staged scene may give one a height of its own, `Sim::set_cruise_alt`, or put it
  in the air at the start, at speed, `Sim::spawn_airborne`), bank into turns, land when idle
  over land (`Activate`/`Deactivate` scripts), take off when ordered. A transport goes down to its cargo's height only while loading or
  unloading. Like ground units they leave their factory once clear of its yard (a transport
  or bomber out on a long errand no longer holds up the next unit). Coming round in a turn, or
  running out from an attack, they fly past the map's edges, up to `air::BEYOND_EDGES` (1024 px),
  though every order ends on the map; one left out there with nothing to do comes back to land, and
  one destroyed there leaves no wreck (`Sim::spawn_wreck`: nothing on the ground could come to it).
  Between two orders, or two patrol points, a plane has nowhere to go for a tick: under orders it slows
  down gently (`air::glide_brake`), so that it flies on smoothly.
  What is fired from out there, or at an aircraft, goes on past the edge too. Planes attack in passes
  (steer at the target, run out past it by turn radius + bomb lead, come round); bombs
  release when the predicted impact point is on the target; fixed guns fire inside
  `tolerance`. Planes sent at one target together (one attack order) come in on it across a
  front, each from its place in the group (`Unit::fan`: 0, 1, -1, 2, -2..., `FAN_SPACING`
  apart, drawn in over the last stretch to the target), not one behind the other. Gunships
  (`HoverAttack`) close in like ground units, but where their orders would hold them still
  in the air while they fire (an attack order's target in reach, an attack-move or patrol
  stopped to fight, a guard by its ward, nothing to do but fire at will) they strafe round
  their target, nose kept on it (`sim/strafe.rs`): legs between points of a circle round it
  at nine tenths of their reach less 15 px (within their sight of it, 48 px inside), each
  ending 0.6 to 1.2 radians round from where they are, either way at random (the game's
  `Rng`), the next begun 20 px from the end, at top speed, keeping the part of their speed
  along the new leg; legs end 32 px inside the map. Idle on hold position they hover and
  turn, as before; guarding, they keep their nose on their target on the way back to their
  ward too. Landed, they take part in the crowd's separation (on dry ground off obstacles),
  so planes sent to one place spread out.
  **Where they land** (`World::air_landing_height`, `UnitType::landing`): an aircraft sits
  level on its footprint's highest corner (no pad is drawn under it, as under a building), so
  it sets down only where its footprint's cells are free ground on the map (not a space map's
  void), dry, or for a seaplane (TA's `Amphibious=1`) water no deeper than its
  `MaxWaterDepth` (it rests on the surface); the corners under it within 3 px a cell of its
  footprint's longer side of each other (`LANDING_RISE_PER_CELL`: 6 under a fighter's 2 × 2
  cells, 9 under a bomber's 3 × 3, about 10 degrees; TA's own rule for aircraft is a
  building's, `MaxSlope=10` a cell, up to 32 degrees, which still bounds a kind that asks for
  less); and round it, as far as its model reaches (at most 96 px), no ground more than that
  over where it rests (its wings, nose and tail would cut into a hillside or the foot of a
  cliff). An idle aircraft (after 2 s with nothing to do) with nowhere to set down under it,
  or where another has landed, is coming down or is flying to land, looks for the nearest such
  place within 16 cells, ring by ring (the nearest middle to it; of equals the northernmost,
  then the westernmost), clear of the places the others have taken (`Sim::parking_spot`:
  landed, flying to one, or over one past its idle delay; of two over one place, the lower
  keeps it, then the first). Finding none it stays in the air, hovering, and looks again
  every second. An aircraft idle over the sea, where it cannot set down, does not look: it
  circles round where it came to rest (`Unit::orbit`, kept a radius inside the map), as TA's
  planes do, unless it is over a friendly carrier's deck, which it waits over to set down on;
  but a gunship (`HoverAttack`) hovers (`Sim::circles_at_sea`). A plane (armed, without
  `HoverAttack`) circles at three quarters of its top speed, a little wider than it turns at
  that; a hovering one (a scout, a builder, a transport) loiters round a small circle, of radius
  128 px and 32 more for each of the next three slots, centred half its radius to a side of
  where it came to rest (the side its slot's, golden angles apart), so that several sent to one
  place keep apart, as fast as it turns round it (a construction aircraft, turning slowly,
  slowly). Flying to its place (or a repair deck) it keeps over the highest
  ground on the straight way there, climbing first where it stands, and planes move as they
  hover when idle (sliding round to face it: a place nearer than their turning circle they
  circled for ever); it comes straight down at the place. `landing_ground_survey` (ignored,
  `ta_sim`) says, for every installed map, how much of the open ground a fighter and a bomber
  may land on and how much of the land has nowhere within the search.

## Rendering (`ta_render`)

* HDR (`Rgba16Float`) with 4× MSAA → bloom (13-tap down / tent up) → tone map (identity
  below 0.8 so palette art keeps its colours) → swapchain; egui on top.
* **Camera** (`camera.rs`): TA's oblique projection, or the perspective camera orbiting a
  focus (yaw, pitch, a zoom in screen pixels per world unit at the focus, a lift that keeps
  the eye over the ground). `Camera::place` puts the perspective eye anywhere, looking any way
  (straight up and down included: the view's up is square to the yaw's right), with a near
  plane of its own (`Camera::near`) for an eye low over the ground; the view's bounds take in
  what stands and flies round an eye that looks up (staged scenes' free camera). The player's
  camera in a battle (`State::players_view`: not a staged scene's, a film's, the highlights' or
  photo mode's) zooms out only until the whole map is in view (`zoom_out_limit`: its width across
  the part of the window the battle shows in, `State::battle_picture`, its height down the window;
  on the largest maps 0.08 pixels a unit on a window 1,080 high, scaled with the window's height,
  so every screen takes in as much). Where the player puts the view (`Game::place_view`: scrolled, looked
  at on the minimap, zoomed in on, a bookmark) it stays, the edges and corners included. Zooming
  out draws it in over the map evenly, a notch of the wheel like the next whatever the map's size
  (`draw_in`): how far the battle's picture reaches over the ground from the focus (`Reach`: the
  perspective, the interface's bars and the yaw counted, the pitch as TA's where it is lower)
  says when an edge of the map comes into view, and from then on that edge stays where it is on
  the screen; dark beyond it that was in view already goes in step with the way left to the
  farthest zoom, and that part is glided (`Game::view_glide`, `glide_on`). So all the way out
  the whole map is in the middle of the picture, and fills it rather than the dark beyond it.
  The game's own moves (a jump to a unit or an alert, a unit followed, the action camera, the
  result's glide) keep to `view_bounds`: anywhere on the map while the picture takes in less than
  half of it, its middle once it takes in all of it, evenly between (`hold_view`, which eases
  them in as they close).
* **Pass order**: (ray tracing: acceleration structures) →
  (the relief's shadows, when the light moved or heights changed) → (ray tracing: depth prepass, trace and blur) → shadow map → (ray tracing) the 3D features' shadow map → (perspective) cloud shadow map and contact occlusion map
  around the view → particle simulation (compute) → (perspective, close to the ground) what grows
  there (compute, `undergrowth.rs`) → (perspective, water in view) the
  reflection pass → units/3D features → 3D trees and rocks (`foliage.rs`) → billboards (trees)
  → the undergrowth → terrain → world text → decals → features painted lying → sky on the remaining background
  (what stands on the ground before it: the ground's is the costliest shading of the frame,
  and the depth test skips it wherever something stands in front; nothing standing is blended,
  and what lies on the ground is kept off what stands in front by the depth, so the picture is
  the same; about a fifth of the frame on a forest) → (water in view, or names in the
  world: the pass ends, resolving into the water's copy of the opaque scene when there is
  water, and a second pass keeps its depth read-only; on tiled graphics, `Gpu::tiled`, Metal:
  Apple's own chips, the multisampled colour and the depth are stored only for a pass that
  reads them, the last pass resolving and leaving its samples on the chip, as Apple advises)
  the names in the world again over what
  stands on them (world text's second pass, reading the opaque scene's depth) → water (translucent, depth-tested, no
  depth write, reading the opaque scene's depth and colour) → smoke → dust/smoke/grit/spray particles → additive
  effects → spark/ember/fire/glow particles → beams → heat haze's hot air → post (depth of
  field in photo mode, bloom, heat distortion, tone map) → strategic icons → UI. The frame bindings for lights, fog of war and the
  ground and cloud maps are visible to vertex shaders too (particles sample them).
* **World text** (`world_text.rs`, `shaders/world_text.wgsl`): names and signs in the world,
  drawn with the opaque scene right after the terrain and under the decals (the scorch marks
  of the blasts that fall on them), so what stands in front of a letter hides it and units'
  shadows fall across it. The glyphs are cut by the game (`apps/ta_game/src/world_text.rs`: a
  face's outlines drawn four times larger, two exact distance transforms, averaged down) into
  an atlas of signed distance fields (`R8`, 2048², 64 texels to the em, 8 texels of spread
  either side of an outline; a 512² atlas holds one picture, the emblem); a glyph is a quad,
  `GlyphInstance`: its middle and edge vectors, its cell, colour, how hot it glows, how far it
  is revealed, its own light. Draped over the ground (6 × 6 cells, heights from the ground map
  at each corner, a lift over them, over the sea where the ground is under it) or standing
  free (cloth waves along its normal). The styles are in the shader: paint (lit and shadowed as
  a decal is, worn, dark round its edge to read over any ground, `ember` heat for burning
  coals, cracked and breathing), light (projected: lines and a glow, added, a scan crossing
  it), lattice (a nanolathe's work: solid as far as it is built, its frame green above), a
  picture, cloth. A stage's `[[text]]` puts text in a scene (`stage.rs`). The pass writes no depth.
  A second, lighter pass after the opaque scene (`fs_text_over`, in the pass that keeps the depth
  read-only) draws the glyphs again where
  something was drawn in front of them (the depth test the other way round, with the same bias)
  as far as that something stands on the letter's ground: the scene's depth unprojected at the
  nearest sample, over its own ground by more than the ground's own unevenness (not a ridge) and
  within a tank's or kbot's height over the letter (not a building far in front, nor an aircraft):
  so a name reads through the units on it, still the ground's letter, lit as the ground under it
  (`TA_TEXT_OVER=0` leaves it out).
* **Steel letters** (`letters.rs`, `shaders/letters.wgsl`): great words standing on the battlefield,
  the credits' (`apps/ta_game/src/steel_letters.rs`). `ta_ui::mint::armour::pieces` cuts a line out of
  plate, as the great words over a battle's result are cut (the interface's letters, every curve cut
  straight; the system's faces for the scripts those lack; seams across them, rivets), and `Shapes`
  makes each plate solid: its front, its edge taken off, its sides, its rivets' heads
  (`Shapes::plate`), and bars for the frames (`Shapes::bar`). All of a scene's are one mesh and one
  draw a pass, a vertex knowing its part and a storage buffer each part's place, paint, soot and
  glow this frame (`Renderer::{set_letters, place_letters, drop_letters}`). They stand in the
  battle's light as its trees do, cast its shadows, are mirrored in its water, and wear the units'
  worn paint.
* **GPU particles** (`gpu_particles.rs`): the game queues `ParticleBurst`s
  (`Renderer::emit_particles`, 9 kinds from sparks to fireballs); one compute pass emits,
  moves (gravity, drag, wind, swirl), bounces off the heightmap and compacts survivors
  into two alternating buffers. Draw indices for translucent particles are sorted back to
  front by camera depth, with stable ties independent of compaction order; the water's
  reflected camera gets its own order. (The smoke and the effects drawn as sprites likewise, by small
  keys of depth and place: `sprites.rs`'s `BackToFront`.) Pure additive light skips sorting. Each layer is
  drawn in one indexed pass (and once more mirrored in the water's reflection). Pool 32k-262k by effects
  quality (176 bytes per capacity slot, allocated on first use; a particle 64 bytes: its colour and
  the colour it turns to as it ages, `ParticleBurst::end_color`); past half full new particles thin
  out, past 70% old ones age faster; with nothing alive the passes are skipped. Each particle
  varies its burst's size by its own seed (grit most: a few big clods among many small ones);
  sparks and droplets of spray streak along their flight, grit is irregular clods cut from the
  billow shapes, and a fireball is drawn per pixel (domain-warped turbulence: lumpy outline,
  billows hotter than their creases, a white-hot start cooling into soot that thins into
  wisps), so it keeps its detail at any size. A burst marked `speck` (the embers over lava) is
  never drawn wider than a few pixels however near the eye it passes, a little fainter there;
  any other ember or spark than about a hundredth of the screen's height, and a clod than a
  twentieth. A clod some sixteen pixels across is a lump: solid, hardly blurred along its flight,
  lit from where the sun stands (`clod_light`), and crumbling at its life's end where a far one
  fades (from a cockpit they were glowing balls and flat brown discs).
  The recipes live in `apps/ta_game/src/effects_particles.rs`; a mod's own effects
  (`effects/*.tdf`, ta_data's `effect`) are made bursts by `apps/ta_game/src/effects_mods.rs`.
* **Frame bindings** (group 0, shared by every pipeline): frame uniform, shadow map +
  compare sampler, point lights + light grid (storage), fog-of-war texture + sampler, contact
  occlusion, cloud shadows, the ground map (heights, the relief's shadows, ore); with ray
  tracing also its two results (bindings 10 and 11) and the 3D trees' and rocks' own shadow
  map (binding 12: the traced scene holds the models alone, so the surfaces whose sun is traced
  read the features' shadows there, drawn in a pass of their own after the shadow map).
* **Ray tracing** (`raytrace.rs`, `shaders/raytrace.wgsl`; setting `graphics.ray_tracing`,
  taken up at start; `Gpu::ray_tracing` says whether the device opened with wgpu's
  experimental ray queries, `TA_RAY_TRACING=0|1` for captures). Only models are traced
  (the relief keeps `terrain_shadow.rs`): a bottom-level structure per model piece, built the
  first time the piece is drawn, and every frame a top-level one of this frame's pieces
  (`ModelRenderer::traced_pieces`: the draw matrices; cloaked units and placement ghosts
  left out), each instance's custom data its piece's row in a table (first vertex, first
  index; all 24 bits, so 2^24 kinds of piece) and a record by instance of its player colour
  and its treads' travel. Up to 2^21 pieces are traced a frame; a scene exceeding capacity or
  missing a piece's acceleration structure keeps raster shadows for the whole frame.
  A single-sampled depth
  prepass draws terrain and models; a compute pass rebuilds position and normal per pixel
  and traces two rays through the
  light's disc (shadow), two short cosine-weighted ones (ambient occlusion), one to the
  point light that lights the pixel most (explosion and fire shadows; lights marked
  `without_shadows`, as a nano stream's glow inside the building it builds, are left out),
  and on models and wet ground a mirror ray whose hit is shaded from the model's own
  vertices and texture (on models not while all of them are Reborn's steel, too dull to mirror
  anything). A two-pass depth-aware blur smooths the shade, stored with the
  pixel's depth; terrain and model fragments use it (`rt_visibility`, `rt_reflection` in
  `rt_on.wgsl`, appended to `common.wgsl` by `util::with_common` when the device traces)
  only where their depth matches the prepass's (on a silhouette edge, the neighbouring
  pixel's whose depth matches theirs best, `rt_pixel`), else the raster shadows and contact
  occlusion (trees, water, effects). The frame gains texture bindings
  per stage, so the device asks for up to 32 sampled textures per stage (the water's
  pipeline, which reads the scene behind it too, then has 18).
* **Shader size and Direct3D 12**: HLSL compilers inline every function call, so a function
  called in five places is compiled five times over, and everything it calls with it. FXC (the
  compiler every Windows has, d3dcompiler_47.dll, which wgpu's Direct3D 12 backend falls back on
  without a dxcompiler.dll; Vulkan is the default) takes time far worse than in proportion to a
  shader's size: the terrain's and the water's fragment shaders, written out call by call, ran
  to some 225,000 expressions and took FXC minutes each. They are written so each heavy lookup
  appears once: `noise_d` hashes its four lattice corners in one vector pass; octaves of noise
  go through `noise_sum`/`noise_at` (the points computed where the call is, so the values are
  as before); repeated lookups (the far land's heights and coasts, the art's texels and mips,
  a material's detail, the swells, the foam's octaves) run in loops, which FXC keeps as loops;
  and `beyond_ground_from`, `shore_distance` and the like take each lookup once whatever path
  they take. Keep it so: a call inside a function used in many places multiplies. The
  `inlined_sizes` test (ta_render, ignored) lists what each function adds to each entry point
  once inlined (`TA_INLINE_WHO=<function>`: who calls it how often); `dump_hlsl` writes the HLSL
  wgpu hands the compiler, and `tools/shaders/hlsl_times.ps1` times FXC and DXC on it. The
  Windows packages carry Microsoft's DXC (`dxcompiler.dll`, a pinned release: installer/README.md),
  and `gpu::backend_options` has Direct3D 12 compile with it by its full path beside the
  program, else with FXC (never a dxcompiler.dll along the PATH; `WGPU_DX12_COMPILER` still
  overrides). The terrain's, the water's and the models' pipelines are built on threads of their
  own, side by side (`util::side_by_side`, `util::set_side_by_side`), on every backend but
  Direct3D 12 with DXC: FXC is a function keeping nothing between calls, while DXC is one compiler
  object wgpu shares (`TA_PIPELINES_ONE_BY_ONE=1` turns it off). Direct3D 12 keeps no compiled pipelines
  from one start to the next either, so the four that draw the shores, eight to ten seconds beside the
  other pipelines' twenty on the reference computer, are not made at the start there: the worker that
  loads the first map with shores to draw makes them (`Renderer::make_ground`), and until then a frame
  draws shores as TA painted them (the map editor's, if it is opened first). On the other backends they
  are made with the rest, a few hundredths of a second more from the driver's cache. Those that light a
  metal world's plating and the one that draws rocks adrift in space are made by that worker on every backend; where it takes no worker's while (the
  camera or WORLD STYLE changed in a battle, the map editor), a thread beside the frames makes what is
  missing (`Renderer::want_ground`), but on Direct3D 12 with DXC. So are, from a load's end on, the kinds of ground that only draw
  faster what others draw as well; with DXC they are left out, and the others draw it all.
* **Debug layers**: every wgpu instance ta_render opens, the game's windows and the GPU tests
  alike, comes from `gpu::open_instance`. With debug layers on (debug builds and the tests, or
  `WGPU_VALIDATION=1`) and more than one backend to choose from, it chooses the backend first, on
  an instance without them, and opens that one alone. A backend's debug layer, once on, is on
  for the whole process: wgpu's Direct3D 12 backend turned it on even when the adapter came
  from Vulkan, and with it on beside NVIDIA's Vulkan device the game's native tests (hidden
  windows, never drawn on) ended with exit code 2173 as their renderers were dropped. Release
  builds have no debug layers and open the backends one at a time in wgpu's own order (Vulkan,
  Metal, Direct3D 12, GL: `gpu::by_backend`), stopping at the first whose adapter no later one
  could rank before (a discrete card, asked for high performance): the adapter wgpu would take
  of them all at once, without Direct3D 12 opening a device on every card to list it, a quarter
  of a second of the start (`the_adapter_chosen_a_backend_at_a_time_is_wgpus_choice_of_them_all`
  holds it to wgpu's ranking).
* **naga, patched** (`third_party/naga`, in place of the crates.io copy through the root
  `Cargo.toml`'s `[patch.crates-io]`): wgpu 30's shader translator writes the `SampleMask`
  built-in as a scalar in SPIR-V, where Vulkan requires an array of 32-bit integers
  (gfx-rs/wgpu#7311). The billboards, units and 3D trees and rocks write one (`Covered`,
  common.wgsl), and AMD's Vulkan driver failed building the sprites' pipelines, the first that
  do. The patch declares `array<u32, 1>`; `third_party/naga/TA_REBORN_PATCH.md` has the diff,
  and when to drop it; `sample_masks_are_arrays_in_spirv` (ta_render) checks every such entry
  point.
* **Outlines and sample masks**: what is cut out along an outline (billboards, leaves) writes
  the samples of each pixel inside it (`outline_mask`, common.wgsl: the outline's distance and
  its slope at the pixel, at the places graphics cards have their samples; the edge is a
  triangle's, sample for sample, `gpu_a_painted_outline_is_cut_as_a_triangles_edge`), together
  with its share of them where it hands over to a model or fades out before the eye
  (`handover_mask`). It was alpha to coverage up to 1.1.6. WebGPU forbids that in a pipeline
  whose fragments write a sample mask; wgpu 30 does not say so, and just what was drawn with both
  (trees, rocks, whatever else stands painted) was reported missing on an AMD RX 9060 XT. On
  Direct3D 12 the mask put the other out of action: those edges had no antialiasing at all.
  `no_pipeline_turns_alpha_into_coverage` keeps it out.
* **Terrain**: the heightmap, chunk by chunk of 32 cells, in the triangles below; fragment shader resolves the virtual map image
  through a tile-index texture and a deduplicated tile atlas with per-tile box mips
  (exact for 32 px tiles). From a quarter of its size down the painting is put together in one
  texture with mips (`terrain_painting.rs`, `painting`; from an eighth or a sixteenth on maps whose quarter
  would be more than 4096 texels a side), which the card filters by itself: the ground looks at its painting smoothed in a dozen
  places (the material goes by the paint averaged round a place, the walls by the hill's, the sea by the
  coast's), sixteen texels each, and over tiles every one of them was looked up by hand, and its tile before
  it. That was a fifth of the card's time on the ground. Dynamic relighting
  is relative to the painted lighting; sun shadows from a 4096² map fitted to the view.
  * **Its triangles** (`ground_mesh.rs`). A map has a height every sixteen units, and two triangles a cell are its ground
    exactly. Most of it is level, or falls as evenly as a board, for many cells on end. A card shades a pixel once for every
    triangle with a part in it (on most, for every block of two by two pixels), and the ground's shader is the dearest of the
    frame: with a cell four pixels wide, as when a player looks at the whole map, every pixel was worked out several times.
    So each chunk has a list of the triangles it is drawn in, made on every core before the map's first frame, and again where
    its heights change: squares of cells, each in two triangles, or in a fan from its middle where those beside it are smaller.
    Near by the squares are of up to 8 cells, and the ground is what it was to a fifth of a unit; further off of 16 and 32,
    where it may lie 1.5 and 6 units lower, each chunk as far as that shows by no more than half a pixel (`Sight::level`: how
    far off its nearest point is, and how much from the side it is seen). Over every installed map that leaves 56, 41 and 22%
    of the triangles, with 65, 52 and 36% of their edges' length, where a pixel is shaded more than once.
    Never does it lie higher than the ground is, or a runway or a scorch mark would sink into it; its corners are let down
    a little for that (`Level::sunk`), but not at the sea's level, where the water's edge would wander, nor along the map's own
    edges, where the land beyond them begins, every one of its vertices still there. A square is held to the ground as it is
    drawn, with every vertex along its edges, those of smaller squares beside it too, and all along the creases of its fan,
    which cross cells split the other way: where it is not near enough it is parted. Each chunk is made on its own,
    whatever those beside it are drawn in: a hem hangs from its edges, so that a crack shows the ground's own colour, not the
    sky's. What is void on a world in space is a list apart, drawn only where the stars do not show.
    No vertex is stored: an index names the chunk, the level and the vertex, and `vs_main` finds its height in the heightmap.
    What was found at the vertices before is found for each pixel: the normal is a picture beside the heights (the
    fifth layer of `terrain_ao`, `terrain::normals`, sixteen bits a part), and the slow fields of the wind are looked up by
    the materials that move in it. `the_ground_of_every_installed_map` (ignored) surveys what is left of every map's.
  * **Drawn by what it needs** (`ground_places.rs`, `terrain::GroundKind`). A fragment shader is as slow as its longest path
    makes it, however rarely a pixel takes that: the room for what it works with at its worst is kept free for every one. The
    ground's has a shore's surf and wet sand in it, the bed of the deep, the melt of a lava world and every material there is.
    So the ground is told apart, in squares of eight cells: dry land with nothing of the water near, what lies by a shore (or so
    low over the melt that it is lit by it), the bed of shallows, and the bed so deep that the murk hides all that it is made of.
    No triangle lies in two of these. Each is drawn by a shader with only that in it which may show there (the constants
    `SHORES`, `WATER` and `DEEP` at its head), and ground seen from so far off that nothing of its materials shows by one without
    them (`AFAR`, `Sight::afar`). So are the crags on dry land, and the land beyond the edges of a map without a sea. The
    picture is the same. Where its water is drawn (234 of the 304 installed maps have some) 41% of a map's ground is dry on average, 27% deep and 1%
    the bed of shallows; on the others all of it is dry (`where_the_ground_of_every_installed_map_lies`, ignored).
    A kind that only draws faster what another draws as well (`GroundKind::leaner`) is never waited for: the other draws its
    ground until it is there (`GroundKind::instead`).
  * **The ground at large** (`ground_cover.rs`; the third and fourth layers of `terrain_ao`, a texel a
    vertex): worked out once as the map loads, on every core (and again round whatever changes of it: the
    editor's strokes; where a building levels the ground, what lies on it alone), not at every pixel. How it *looks* (`ground_looks`): where the
    world's broad look (below) has drier and darker ground and a band by the water, how its value swings, and
    dry soil along the brinks of cliffs. What it *lies* in (`ground_lies`): how much of it is the
    map's plain ground, where TA painted a hillside of stone, the floor of its woods, and the rubble at
    the feet of its cliffs and round its rocks. The trees and rocks are the features the battle starts with
    (`ta_game::features::standing` → `Renderer::set_standing`); a tree felled leaves its floor.
  The ground is drawn on a smooth surface over TA's heights (`terrain_surface.rs`, in both
  cameras: in TA's oblique projection any height shows the art it covers): smoothed within a
  tolerance (half a unit where units walk, six on the steepest ground, a unit and a half on
  metal and urban worlds, `TerrainGpu::set_built`), pre-sharpened on steep ground, and taken
  at the vertices of a cubic B-spline through those points; vertices whose neighbours all lie
  on one side of the sea stay there. Lone spikes become low mounds, crests and notches round
  off; the heightmap texture (half floats, each rounded down: a half holds a height to 0.12 at
  worst, and rounded to the nearest the ground levelled under a building came up through its
  runway, `terrain::halves`) carries these drawn heights to every shader, the shores
  (`water::shores`) follow them, and `terrain::drawn_height` gives them to what stands on
  the ground (`ta_game::scene::drawn_ground`); the simulation keeps TA's.
  The map editor changes it in place: `TerrainGpu::update_heights` / `update_tiles` upload
  the changed region of every mip level (from CPU copies kept for this; the drawn heights
  27 cells round the change), bake the ambient occlusion again 17 cells around it and
  refresh the chunk bounds; new tiles in the atlas, a new sea level, the water's chunks and
  the ground beyond the edges need `load_map`.
  Buildings level it under them (`terrain_pads.rs`, both cameras): the simulation stands a
  building on the highest ground under its footprint (`World::footprint_top`), so on a slope
  or a dune its flat base hung over the drawn ground downhill (TA's camera never showed it; a
  3D camera low over the ground does). When a building on land is put down (a nanoframe yet), or
  an enemy's first comes into the viewer's sight (a hillside gone flat in the fog would tell of it,
  `Scene::take_pads`), `ta_game::scene` hands the renderer its pad (footprint, base height, tick:
  `Renderer::add_ground_pads`, once a frame): the footprint's vertices are drawn at its base
  (and the building's level faces at and just under its base, an air plant's runway, are lifted
  0.15 over it, `model::lift_ground_pads`, so that the depth buffer tells them from the ground
  however far out the camera is),
  and what that raised (or cut) at each edge vertex is carried out from it and eased away
  over an apron of 2 to 6 cells, wider the more there is to take up (a bank no steeper than
  about 25° more than the ground under it, falling steadily and easing out at its foot), added
  to the ground's own shape (a cliff beside a pad stays a cliff). Where several aprons meet,
  their offsets are averaged by inverse square distance, so the ground between a high pad and a
  low one runs from one to the other; footprints that share an edge share the higher base
  there (the lower building is dug in a little rather than the higher left hanging); a pad
  over an older one it overlaps (a building gone since) is drawn over it. Pads stay when their
  buildings are destroyed (wrecks and rubble lie on them); `forget_ground_pads_after` takes
  up those laid after a tick the game went back to (the highlights). Footprint vertices under
  the sea stay there and the apron keeps the shore where it is; buildings that float or stand
  in the water level nothing, nor does one whose footprint would need more than 40 units of
  fill (a building forced onto a cliff's top by a mission or a staged scene: it overhangs as
  TA showed it). The ground without pads is kept (`Pads::natural`, laid on again when it is
  redrawn: `set_built`, the editor); pads are indexed by blocks of 16 vertices, and a new one
  redraws only the vertices it reaches (whatever rectangle a vertex is drawn in, it comes out
  the same) and pushes them everywhere: the height field and `drawn_height`'s copy (in place),
  the heightmap's levels, the shores round them, the chunk bounds, and the ground map,
  filled again over that area and a shadow's length beyond it
  (`TerrainShadow::heights_changed_in`, its compute pass dispatched over a part of the map).
  Many at once (a game loaded or caught up) are drawn as the one rectangle round them all.
  About 0.15 ms of CPU a pad; 426 at once in 2 ms.
* **Art styles** (`ta_config::ArtStyle`), one for the models and one for the world:
  `graphics.unit_style` (units, buildings, wrecks) and `graphics.world_style` (ground, foliage,
  the colour grade), Reborn by default, both. Each is written to the settings only when it is
  not the default, so that a later version's default reaches whoever never chose; the one
  `graphics.art_style` of 1.1.6 and before is taken apart when it is read
  (`Graphics::part_styles`: Enhanced Classic stays for both, Reborn gives way to the defaults)
  and gone with the next save. They are independent of the Modern/Classic camera and
  of the quality presets. `TA_ART_STYLE=<both>` or `<units>,<world>` (`reborn` or `classic`) is a
  capture override. `Renderer::set_art_style(units, world)` selects the model path;
  `Frame::ao_map.w` carries the models' style to the raster shaders (1 Reborn, 0 Enhanced
  Classic) and the ray-light grid's packed flags to the ray tracing one, `Frame::ao.w` the
  world's. This changes visual geometry and shading, not simulation data or map layout. The
  launcher's pictures of units (the skins' turntables and thumbnails, the mods' faces) follow
  the units' style; the benchmark draws both as the game comes.
* **HD surfaces** (`Lighting::hd_surfaces`, setting `graphics.hd_surfaces`; both
  cameras): once the art is magnified, the ground is sampled with a Catmull-Rom spline through
  the 4×4 art pixels, kept within their own range, less the dither: TA wove its
  colours from pixels of two or three of its palette, and drawn large that is a cloth of dots.
  `hd_ground` takes out what alternates from one pixel to the next, across, down or both ways, where that
  is nearly all that changes there, and leaves all else at its full strength, its light and dark shapes
  with an edge a pixel of the screen wide; single pixels of another hue keep their light and lose their
  colour. (What it weighs over the sixteen pixels is their lightness, but for the two curves themselves:
  with colours in every sum it took another 1.2 ms of a frame at 4K.) (It was smoothed as a whole once, with `unwoven`, a quadratic B-spline whose even and odd weights
  come to a half each. From the height people play at, where a pixel of the art is one and a half of the
  screen's, that took the pebbles, the cracks and the strata with the dither, and the ground looked worse
  than TA's own: **judge the ground at the zoom a battle opens with, beside `TA_ART_STYLE=reborn,classic`**,
  and at every zoom from there to the closest.) Fine grain in
  proportion to the painted speckle fades in octave by octave as it grows past a few screen
  pixels, and the smoothed luminance's slope (plus the grain's) relights the ground as relief.
  Seen grazing,
  as from a unit's own eyes, the art is squeezed along the view, and its dither would lie across
  the ground as streaks of colour: there the colours are the art's averaged over a few pixels
  (`calmed_paint`), over two past the HD surfaces' reach. Rain and moonlight (`weathered`) change
  the paint, these surfaces and the materials below alike, so that a place keeps one colour as the
  camera nears. Models
  mirror the sky and ground on bright metal (Fresnel), and light textures (lamps, beacons,
  glows) shine in HDR for bloom while their unit works (`Sim::working`: switched on, powered,
  not stunned; the scene eases its lights on and out over a third of a second, the flags' bits
  24-31, and its lights by night with them). `TA_HD_TEST=0|1` overrides the setting for A/B captures.
  (Relief from model textures was tried and dropped: TA's noise textures turn it into grain.)
  * **Ground materials** (`terrain_detail.rs`; the maps in `terrain_detail/`, TA Reborn's own
    art drawn by `tools/terrain/detail.py`; the turf and the wood's litter modelled blade by blade and leaf
    by leaf in Blender and photographed from above, `tools/terrain/turf.py`): sand, soil, grass, rock, gravel, snow, ice,
    volcanic rock, worn metal and lunar dust, each a tileable 512² map of height and
    brightness, uploaded as one texture array (brightness, the height's slopes across and down,
    height; the mips fade to level and plain) with the walls' four faces after them (below) and the
    litter last (`LOOSE`), in
    the terrain pipeline's group 2 (the water pipeline shares the terrain group and already
    binds the 16 textures a stage may have). At
    each place the shader takes the two materials whose scores (the art averaged over about
    eight pixels: lightness, saturation and hue; the slope) times the world's weights
    (`world_weights` from the OTA's `planet`, set by `Renderer::set_ground_world`) are highest.
    World priors cover green, desert, water/archipelago, metal, lava, ice, lunar, red/Mars,
    slate, crystal, acid, lush and wet-desert families (urban uses metal) and Earth (TA Reborn's
    real places: every ground from sand to snow), with conservative unknown-world fallbacks. This
    operates over the whole map roster; no map is individually repainted. Detail fades
    with the art's screen footprint and grazing-angle anisotropy. Each material is
    sampled at its own tile (12 to 72 world units) and as a turned copy 3.3 times larger, with
    explicit gradients: the copy evens the tile's repeats out up close, and stands in for it,
    relief and all, where the camera is too far for the tile's own stones (sand's wind ripples
    keep their direction: its copy is unturned, 1.13 times larger, and takes over in patches, so
    crests fork and the tile does not repeat; the ripples lie low in sheltered patches and fade
    out before they are too fine on the screen to draw). Where a material applies, the paint's
    dither gives way to its four-pixel average (light and shade kept), its grain lightens and
    darkens that, the stronger the more speckled the paint is, and its slopes relight it as
    relief. Where two materials meet, whichever stands higher at a place shows there: stones come out of the
    turf, and turf stands between the stones. How much of the ground is TA's painting and how much the material
    goes, in Reborn's look, by how large one of its pixels looks (`seen_rho`): as a battle opens, and from further up,
    the painting is the ground; nearer (`near`, from about twice that zoom) the material's grain takes the place of its
    pixels, sooner on grass, sand, soil and snow than on the rock and gravel TA drew stone by stone, while its larger
    shapes stay drawn (`drawn_shapes`) and a good part of its light and dark shows under the grain, until each of its
    pixels is a blot of five of the screen's (`blotted`); from the closest zooms (`blown_up`), and wherever the eye looks along the ground
    (`low`: a unit's own eyes), the material alone is the ground, in the painting's broad colours: a hillside of rock or
    a road's gravel was blots of black and grey there. TA Reborn's own maps, whose painter gives rock no more than its
    colours, have the material's rock from any height (`set_ground_world`'s `painted_by_ta`). A hillside TA painted as anything but the map's plain ground, its grass or its snow is
    rock from ten degrees or so on, whatever its colours, and gravel where it lies gentler, at its foot and on its
    shoulders (scree). Two things lie loose over whatever the ground is made of (`ground_lies`), none of them on a slope
    they would roll down: on the floor of a wood what falls from its trees, brown and in their shade (`LITTER`,
    `wood_floor`; half as much on worlds with little grass), and under cliffs and round rocks the stones that came
    off them (gravel). Reborn applies more material-specific roughness,
    relief and cavity shading across a wider useful viewing range; Enhanced Classic keeps
    more painted pattern with gentler detail. The mip chain fades brightness, slopes and
    height toward neutral at distance, with slope filtering to control shimmer. The
    expensive material/relief path is gated by HD surfaces in both cameras; a cheap Reborn
    palette adjustment remains when HD is off. `TA_GROUND_DETAIL=0` leaves the materials out and
    `TA_GROUND_DEBUG=1` colours each place by its material; `TA_GROUND_MATERIALS=<folder>` takes
    that folder's PNGs in place of the shipped ones (`sand.png`, `crag.png`...), no rebuild.
  * **Walls** (perspective camera; `wall_face` and `wall_surface` in terrain.wgsl, the faces drawn
    by `tools/terrain/walls.py` with the engine the materials share, `tools/terrain/stone.py`):
    faces edge-on to or hidden from TA's oblique camera, or steep whatever their facing (judged
    from the bilinear heightmap's slope, so a step a cell wide counts at its full slope), and in
    Reborn the painted hillsides of rock from some 25 degrees on, take no top-down material. TA's
    painting has nothing there but a smear of what lay above. They are one of four faces of stone,
    512² each (how light it is, its relief's slope across and down, its height):
    `crag`, broken rock in blocks and ledges, on green, lush, ice, slate, lunar and all other
    worlds; `strata`, a canyon's jointed beds, on deserts and the red planets; `columns`, basalt
    broken off in columns, on lava worlds (their gentler slopes crag); `hull`, plates, pipes and
    ribs, on metal and urban ones (`terrain_detail::world_walls`). A face stands upright on the wall at
    the nearest of four bearings and two leans, a cliff's and a mountainside's, the next mixed in
    where it fits nearly as well, the stones that stand out further showing: it is never
    stretched, and it is drawn at two sizes at once (150 and 43 units on most worlds), the great
    copy's forms leading and the fine one giving them their grain. Where a wall begins and ends its own
    stones say so: the furthest out stand in the grass before the rest of the rock does. The
    ground lies on its ledges, thinning out to their edges (moss, sand, snow; none on a hull). The
    rock's colour is the region's ground with the paint's shade and smears taken out, or a
    hillside's own painting, softened (much less saturated, but on the red planets, whose rock is
    as red as their ground, and on slate and ice worlds, `world_wall_colour`; at least three quarters as
    light as the region's ground, as TA painted the faces towards its camera dark, but on slate
    and ice worlds, whose ridges and crevasses are dark rock and ice, `world_wall_lift`), lit by
    the sun as it falls on them, the half sky they face and the ground's bounce. On Low, without
    HD surfaces, the walls are their great copy alone.
  * **The world's broad look** (Reborn style, `terrain_detail::world_look` per world family,
    `macro_ground` in terrain.wgsl): painted maps are mosaics of a few plain tiles, flat over
    hundreds of units, so the open ground (where the art's tile is close to one of the map's
    most used plain tiles: no features, roads, markings or painted hills) takes on soft
    patches of drier and darker ground (darker in hollows, from a difference of the
    heightmap's mips; winding flows of cooled basalt on lava worlds), wider regions a little
    lighter or darker, and a band by the water or the melt, each a tint and value multiplying
    the ground's own colour, in world space; then each
    world's desaturation. Where each of them lies is worked out for every vertex as the map loads
    (`ground_cover::broad_look`); the ground past the map's edge works it out at each pixel
    (`look_beyond`, the same noises to the bit, so the two meet without a seam). `TA_GROUND_MACRO=0`
    leaves it out.
  * **TA's hatching painted over** (Reborn style, `terrain_strands.rs`): TA drew many hills
    with hair-like strands following the contours, fanning out over the flat ground at their
    foot, which drawn large read as scribbles. When a map of TA's own painting loads (not TA
    Reborn's maps, nor in the editor) on a world of earth, grass and sand
    (`terrain_detail::world_strands`), an oriented line filter finds them in its tiles near
    sloping ground (darker than the pixels either side along some direction, by more than the
    map's own plain ground's dither ever is, grown by hysteresis) and paints them over with the
    ground beside them; the changed tiles go back into the atlas while the perspective camera
    draws (Enhanced Classic, and TA's own camera, whose distance reads them as the shading
    they are, show them as painted). `TA_STRANDS=0` leaves them as painted.
  * **Metal worlds' plating** (Reborn style, `terrain_plating.rs`): TA painted its metal worlds as one
    dense hull, in the pale pinks and greens its palette had for steel, dithered. From its distance they mix
    to worn grey; drawn larger they were a quilt of pastel patches. When such a map loads (its planet is
    Metal, `terrain_detail::world_plated`: TA's, the mods' and TA Reborn's own) its tiles are forged: every
    plate, seam and bolt stays where it was painted, in the greys of steel, the dither gone, with rust where
    the paint is brown and grime along the seams; what is painted on them in a strong and bright colour, as
    none of TA's plating is, is a marking and keeps it (hazard stripes). Each texel is given a height as
    well, in the atlas's alpha. A seam is told from the dither by its run (seven pixels); a light dot is a
    bolt, but where dots lie thick they are the glints TA painted over its sunlit slopes, and go. The palette's
    purest and brightest colours, in which TA painted none of its plating, are lamps (`lamp`): left whole in
    the tile, which tells them from markings, and lit by the shader (`lamp_of`). TA Reborn's own metal maps
    and gantries paint nothing but their lamps in seven of them (`LAMPS`, mapgen/art/hull.rs). That takes
    10 to 80 ms a map on the reference computer's cores. The plates are kept for the battle (4 KB a tile),
    for the classic camera and the Classic world show the painting itself (`TerrainGpu::show_tiles`, some
    10 ms). The ground's shader lights them by their heights (`PLATED`, see the shores' below), with a tight
    highlight on clean steel, of the sun and of blasts and lamps, and none on rust; soot and rust lie over
    all of it in patches (`WorldLook::PLATING`); and its grade is cold, by the light of the forged
    ground (`WorldGrade::PLATING`), and on the whole as light as TA painted it: it was darker by nearly half at first, and
    dark units and every unit's shadow were lost on it. For the same reason its plates differ less than TA's, and the
    most a seam takes of the light is bounded. However near, it stays the plating: its seams keep their edges there
    (`hd_ground`'s `rounded`). Its walls wear their hull's face straight,
    without the bends rock has. Its shores are walls: they get no beach
    and no shelf, and what stands in its channels hardly swells or foams. The sea TA painted stays as painted, told by
    its colour, but only where there is sea beside the tile (`Round::shore`): the walls in the shade are as dark as it
    on most of these maps, and were kept in blots. `TA_PLATING=0` leaves the plating out; the ignored test
    `installed_metal_maps_forged` pictures it (`TA_PLATE_OUT=<dir>`).
  * **The ground in the wind** (perspective camera, `ground_life` in terrain.wgsl; the frame's
    `rain.z`, `Lighting::ground_life`): the painted ground used to stand still. Where the ground's
    material is grass (soil as green as its paint counts as grass: a meadow's dark turf), sand or
    snow, it moves in the map's wind, carried by `frame.drift` as the gusts that bend the trees
    are (the swell crossing a field is the gust bending the trees in it): over grass cat's paws
    run downwind, soft patches some hundred units across (`PAW_SIZE`, two octaves of gradient
    noise turned off the map's axes) where the blades bend over and show their paler, yellower
    undersides, in packets with calm between; sand smokes with thin strands of blown grains, in
    the gusts, and veils of dust; snow drifts as longer, finer powder. (The grass rolled in waves
    seventy units apart at first: rows of crests over a whole field read as a fault of the
    screen, carried fast in a strong wind, and two sets of them crossing while the wind turned,
    the more often the faster the game ran, as moiré.) The strands lie along one of sixteen fixed
    headings, the two nearest the wind's, never along the wind itself: the simulation rolls a new heading every eight seconds
    (`change_wind`), and a pattern laid out along it swings round the map's corner as it is
    eased, however slowly; with the fixed ones a turn of the wind rolls through the map as a
    front, place by place (`wind_heading`), the strands of one heading giving way to the
    next's. It is shaded with the materials (`mat_k`: it fades as the view pulls out, like their
    grain). Grass lightens by 3.5% at the most in a paw and has no tilt (rows of leaning blades
    catching the sun drew bands of light and shade across the field); blown sand covers at most
    15% of a pixel, its fine streaks fading earlier as the view pulls out, so the wind reads as
    gentle movement over the paint. Each pattern fades before it is narrower on screen than a
    pixel or two. There is less motion in Enhanced Classic, none on airless worlds or in the
    water's reflection, and rain keeps the sand and the powder down. The setting:
    `Lighting::ground_life` is 1 with HD surfaces on and
    the effects at High or Ultra (`ground_life_for` in app.rs: Low and Medium, the levels for
    weak graphics cards, leave the ground still) while the player's GROUND IN THE WIND
    (`graphics.ground_life`, Graphics, on by default, outside the levels; every benchmark pass has
    it on) is on, and 0 for those who asked for reduced motion (`ground_life_strength`);
    `TA_GROUND_LIFE=0|1` for captures. Its noise (gusts, the packets of cat's paws, dust), and that of the
    ground's other patterns, is looked up in a picture made as the game starts (`terrain_detail::noise_texels`, the last
    layer of the materials' texture; `gusts_seen` and `noise_seen` in terrain.wgsl): the noise of `gusts` and `noise`, to within
    a fiftieth (a test on the graphics card), which begins again after 64 of its cells. Worked out for each pixel it took a third of a
    millisecond of a 4K frame over grass. The foliage and the painted trees sway in the same wind
    (`wind_bend`; not in TA's own camera).
  * **The world's grade** (Reborn style, `terrain_detail::world_grade`; `world_grade` and
    `world_graded` in common.wgsl, its parameters the frame's `world_grade`): TA painted some
    worlds in a narrow band of dim values (urban, red planets),
    which in 3D read dull and flat whatever the light; lava worlds' basalt is drawn darker,
    so the melt stands out of it. Their ground's whole palette (open
    ground, painted features and markings, walls) is graded before it is lit, and so is all TA
    painted that stands or lies on it, in both cameras: the features' paintings (billboards,
    those laid down, decals) and their 3D stand-ins, so each is in the same light as the
    ground round it and a painting hands over to its model without a step: its value drawn
    towards the world's key from the map's own (the log-average of its land's tiles,
    `terrain::land_key`, so a dim map is lifted more than a bright one of the same world),
    spread about it in stops (easing off towards black and white, lifts easing in under a
    roof), dull colours made richer and the shade and the light tinted apart. A world may
    also draw the map's colour balance (its land's mean colour at luminance 1) part of the way
    towards its own: TA Reborn's Cinder Basin, painted a cooler, mauve grey-brown than TA's
    lava worlds, takes on their warmth (the balance folds into the two tints; the sky's haze
    and the light bounced onto units follow it). Units, sky and water are not graded.
    `TA_WORLD_GRADE=0` leaves it out.
  * Feature sprites magnified past 0.7 texels a pixel (a tree by a unit's eyes) take a
    Catmull-Rom spline through their 4×4 texels mixed with a B-spline (`hd_sprite`), as the
    ground does, instead of bilinear blots; the palette dither's flecks of other hues keep
    their light but take most of the hue of the texels round them. Decals do too.
* **Features kept on the card** (`kept.rs`; the game's `FeatureView::keep`): a map has up to a
  hundred thousand trees, rocks and plants, half of them in view at once, and next to nothing happens
  to them. They are handed over once (`Renderer::keep_features`), laid out by squares of the map 512
  px across: their paintings and painted shadows, the ground cells those lie on, their 3D models and
  their shade on the ground. A frame then draws the stretches of those buffers whose squares are in
  view, in the water or in the ground's contact occlusion (`KeptFeatures::draws`), and picks the
  models that show (`KeptFeatures::see`, by the crew where there are many).
  * **What changes from frame to frame** is worked out where it is drawn: the sprites' shader finds
    how far a painting has handed over to its model (`handed_over`) and which of the pictures shown
    in turn is due, `HandOver::shown` the same for the model, both in 256ths, so the two always
    add up to one. A square whose features have all handed over leaves its paintings out.
  * **What happens to a feature**: the simulation notes every one that catches fire, burns out, is
    felled, cleared, reclaimed or raised (`Sim::feature_changes`, the last 4,096; no part of the
    battle's checksum). Such a one is struck out on the card and drawn frame by frame from then on
    (`FeatureView::loose`), as are what was made during the battle, wrecks with models, what burns
    and the metal deposits as Reborn draws them. What stands on ground levelled since the last frame
    is placed anew (`Renderer::place_features`).
  * **All of them are handed over anew** when the camera or the world's art changes, after a jump in
    the battle, and once 2,048 that were drawn frame by frame could be kept again (a forest burnt
    down).
  * `TA_KEEP_FEATURES=0` draws them all frame by frame, to compare: the pictures are the same.
* **3D trees and rocks** (`foliage.rs`, `shaders/foliage.wgsl`; TA Reborn's own models and
  textures in `features/`, grown by `tools/features/build.py` and drawn by `textures.py`): with
  the perspective camera close enough (the eye's height over what it looks at, as at 1080
  lines: models begin to take over under 780 and have all taken over under 520 with medium
  effects, under 2600 and 1900 with high ones; always in Perspective and the menus' worlds),
  models stand in for TA's painted trees, bushes, ground plants and rocks.
  * **The library**: one GLB of models in three levels of detail (`<model>.lod<k>`: leaf cards
    cut out of a 19-layer texture array by alpha, bark, rock, the gasbags' skin, crystal, the
    Mars plants' tendrils, vehicles' painted metal (`hull`), pipework's steel (`metal`), road
    barriers' concrete (`barrier`) and a second paint (`trim`) opaque, then TA Reborn's festive
    features' own two (`snow`, laid on along the world's axes, and `festive`, an atlas of 8 x 8
    cells of paints, wrapping papers, walls, roofs, lit windows, bulbs: `festive_textures.py`);
    COLOR_0 holds occlusion, how far the wind bends a vertex, how
    much it flutters and a phase). Trees are grown by space colonisation (branches towards points
    scattered through the crown, their ends tapering to points; the trunk tapering from a flared
    foot with low buttress roots) or whorl by whorl (conifers, their sprays folded along their
    middle). A broadleaf's, a jungle giant's or a bush's crown is a number of boughs (`build.py`'s `Boughs`), each
    a small ball of foliage bulging out of it, dark creases between them: clumps of leaves are laid over
    the boughs like shingles, facing out (seen from above, as a battle is, they show their faces; standing on
    the crown, as they used to, they showed their edges, a heap of sticks), and sprays stand out at its rim. The leaves
    themselves are modelled one by one and photographed in Blender (`tools/features/leaves.py`: clump, broadleaf,
    jungle, smallleaf, tropical). The cards' normals lean to the crown's own
    (lit as a whole), and those nearest the sky are drawn first, so that what they cover is never shaded; far levels retain a nested selection of the same cards and their wind
    phases, enlarged about their original centres within the crown's bounds. Every level
    uses the same seeded branch layout and leaf texture, so reducing detail does not regrow
    the tree. The cut-out layers' mips keep their coverage (alpha scaled per level). A rock's
    extras give where it meets the ground (`contact`).
    Boulders and rubble are cut from the solid (`tools/features/boulders.py`): a block or a few
    split apart, given beds, joints, chipped edges and hollows by a field of distances, and meshed from
    that so that its edges stay sharp (dual contouring), 1,500 to 3,000 triangles close up and 100 to 270
    far off: `boulder_round`, `_crag`, `_slab`, `_jag`, `rubble`. The rock's layer holds no
    colour but its relief (`textures.py`'s `rock`: how light it is, its slope, how weathered),
    laid on along the world's axes; the four boulders and the rock of before are
    space's asteroids (`asteroid_*`, `asteroid.png`; an old scene's `boulder_x` is taken for
    one). `TA_FEATURES=<folder>` takes that folder's `features.glb` and layers in place of the
    built-in ones, no rebuild.
  * **Choosing** (the game's `features.rs`): TA Reborn's own features (`rebornmodel`: the
    festive ones) are their own models, as made, turned as painted, in their own colours
    (`FoliageModel::own`: the needles and bark as their textures are, the snow and the festive
    atlas never tinted, ice its own colour with its light within; `FoliageLibrary::own_colours`),
    snow lying on a snowy fir's needles where they turn up to the sky (`FoliageInstance::snow`),
    their lights glowing and twinkling (the festive layer's COLOR_0: alpha how bright, blue the
    phase). For TA's, each feature's painting (its first frame) is
    measured: width, height above its anchor, how narrow its top is, colours of its crown (and
    of the crown's lit three fifths), foot and all. Its kind comes from its world and shape
    (`kind_of`: green worlds' narrow trees are conifers, lush worlds' wide ones jungle giants,
    Oolok trees tubers, archipelago trees tropical; shrubs bushes; lush and tropical foliage
    ground plants, not vines; rocks boulders (tall ones pillars; not rubble), by world as TA
    painted them (`boulders_of`: worn round and flat on deserts, jagged on Mars, worn and broken
    on the moons, blocks broken off the hills elsewhere), the variants stretched least out of
    their shape, spires rock
    spires, slate's fog strata clusters of blades, crystal worlds' spires crystals over a plate,
    ice chunks shards (ice shines; crystals have a material of their own, see Shading); acid gasbags as TA paints them (a round camouflage bag on a braided tether, rooted in a pod: five variants by tether length, the one whose height fits the painting picked and the bag kept round), lava energy
    nodes (crystal tubes, their tips glowing: COLOR_0's alpha on opaque layers), Mars plants as TA paints them (a knot of small bulbs, thin tendrils winding flat over the ground and following its slope: `FoliageInstance::extra.y`),
    charred when burnt); a burnt tree is the burnt form of the tree whose
    `featureburnt` it is. A painting drawn flat (TA's features 4 or less tall: shrubs, ground
    plants, small rocks, ice) sizes its model by its width alone; an upright one stretches it:
    as wide, and as TA's oblique view would show it (`FoliageModel::ta_height`: half its height
    plus the ground behind it), as tall above the anchor; trees then lowered to 0.72 of that (a
    painted crown hides a long trunk: three Commanders tall from TA's height). Leaves take the
    colour of the painting's lit side, bark its trunk's (towards a brown), rocks the painting's
    mean; a crystal its painting's top (the crystals), its rock the foot (a spire's plate), its
    light within the painting's blue (a node's tips); the shader takes each layer's mean colour
    to those. Each plant at its place is a little bigger or smaller, broader or taller, its
    leaves lighter or darker, more olive or bluer (`Variety`: its painting tinted with it in the
    perspective camera). A rock on a slope follows it (sheared, upright still:
    `FoliageInstance::extra.zw`) and sinks by what of the ground falls away under it. Urban
    worlds' cars and trucks (painted lying, see Sprites) get vehicles: a rounded pod on small
    wheels under a glass canopy, a cab and a tank on three axles, as long and broad as painted
    (its lift taken off) and turned as painted, the front where its glass is, in its paint's
    colour with the painting's blue in the glass (`vehicle`); the lying painting fades as the
    model takes over. Metal worlds' pipework and urban worlds' road barriers are laid along their
    paintings' lines (`feature_strokes.rs`: the outline thinned to its skeleton, read as a graph,
    pruned of spurs, smoothed and simplified; each line's half-width from a distance
    transform, even through the junctions it runs straight on through): lengths of pipe as wide
    as painted, a ball at each bend and junction, a bolted collar every so often, a domed cap at
    each free end (`pipework`); Jersey barriers end to end, as many as fit at about their own
    length (`barriers`); TA's lift of their tops taken off. Each piece (`Part`) is set on the
    ground at its ends where it lies (`seat_part`, kept once seen). Transit nodes get a squat
    riveted dome on a plinth, as wide as painted; microwave relays cabinets, a tank and a dish
    on a pad, turned so the main cabinet's roof is where the painting's warm roof is, the roofs
    in a second paint (`trim`, the instance's `leaf` colour). What TA scattered is set where the
    painting's patches lie (`feature_strokes::blobs`; a ruin's blocks and rubble's stones by
    their lit tops, the shaded sides between them dropped): desert ruins' masonry blocks as long
    and broad as painted, low; an urban ruin's broken concrete pillars, rods of steel out of the
    break, standing on their painted feet, twice as tall as their painted lift; rubble's stones
    (`scattered`).
  * **Handover**: each model takes over from its painting at its own point of the camera's way
    down (`FoliageView::close`, 0 to 1 over the band above) and of its size on screen (between
    10 and 16 px), over 6% of the way (`HANDOVER_SPAN`), so the forest turns over tree by tree
    and is never all half drawn; a model mid-way takes that share of each pixel's MSAA samples
    and its painting the rest (`handover_mask`: complementary sample masks, so nothing behind
    shows through), the painted shadow fading with it. The billboard is still submitted when
    hidden: its contact occlusion stays. Adjacent levels of detail blend by size on screen
    (216–264 and 63–77 px), partitioning the model's existing samples rather than changing
    the whole mesh at once; outside those bands only one mesh is drawn. Contact occlusion
    still counts each feature once, and reflections and shadows share the same handover.
    Their batches merge adjacent levels that use the same mesh, so a blended tree does not
    draw the same shadow or reflection twice. A model is drawn when it may show
    (`FoliageView::shows`): in the view's frustum, or its shadow
    (its sphere grown by 1.2 times its height), or its mirror image when the water reflects.
  * **In the water** (the reflection pass): the models at their middle level of detail at the
    finest, leaves cut at half coverage; as one takes over from its painting the two split the
    reflection's pixels by a 4×4 ordered dither (`handover_dither`; the pass has one sample a
    pixel, no coverage to crossfade with). About 0.2 ms more in a jungle by a river. With soft
    shadows (High, Ultra) the coarsest level casts shadows too.
  * **Shading**: hemisphere light as on units, the sun wrapping round crowns and shining through
    leaves (shadowed leaves keep 30% of it, through others), the shadow map, clouds, point lights,
    occlusion near the ground, fog of war, rain and moonlight as on sprites. The wind bends trees
    (`wind_bend`, as it sways the paintings) and leaves flutter: its direction and speed eased
    from the simulation's, which changes every eight seconds (`Effects::wind`), its gusts patches
    carried along by how far it has blown (`Renderer::advance_wind_drift`, as the acid's scum
    is), never laid out along its heading (turning about the map's corner, they swept a forest
    far from it whenever the wind turned); a card turning edge-on fades out,
    and twigs thinner than a pixel show as their mean coverage. Crystal is a dielectric: dark
    and glassy as painted, the sky mirrored at its rims, light through it in its body's hue, a
    sun glint in streaks along its striations, an energy node's tips glowing in its painting's
    blue. Where a rock meets the ground the contact occlusion map darkens the ground under its
    own outline, a mask of its lower half as a unit's (`Footprint::of_rock`,
    `occlusion::rock_occluder`; a square as wide as a cluster's farthest splinter lay round ice
    and spires like a stain), and the ground's own dust lies on it (`weathered`: the painted
    ground's colour at its foot, read from the tiles' mean colours, on what is turned up, where
    it has weathered and round its foot), so that a rock belongs where it lies. A burning tree
    chars and glows,
    its flames in its crown (`FeatureView::flames` → `Effects::tree_flames`).
    Reborn emphasizes leaf transmission and physical crystal sheen; Enhanced Classic uses
    more wrapped crown light and restrained transmission/gloss. Both keep the source-derived
    world palette and the same model library, handover and quality controls. In Reborn's look a green leaf
    comes most of the way from TA's palette, whose woods are a blue-green no leaf has, to a living
    green of the same lightness (`living_green`); another world's leaves, red or blue, stay as painted.
  * **Shadows**: instances at the two finer levels cast, each with its coarsest level's
    triangles (seen from the sun nothing hides any leaf, so every card is drawn: the coarse
    cards cast nearly the same shadow at a fraction of the cost).
  * **Near the eye** foliage within 14-22 units fades; following a unit from behind
    (Perspective's chase view) it gives way round the line from the eye to the unit (34 units).
  * Cost (RTX 3050): nothing measurable in a typical forest view from a unit; about 2.5 ms
    looking low across the densest wood on the largest map (Cavedog Links CC, 10,000 trees).
  `TA_FOLIAGE=0` leaves the models out; `TA_FOLIAGE=1` shows them wherever the perspective
  camera is (to compare with the paintings from TA's height). Setting: Graphics, 3D TREES AND
  ROCKS (off at the Low level).
* **A city's buildings** (`city.rs`, `shaders/city.wgsl`, `features/city/`; original models by `tools/features/city.py`).
  TA's city maps are built of fifteen buildings, each painted whole, as the wreck it leaves and as the bare girders that are
  left of that. Each of the forty-five has a model of ours, as broad as the ground it covers and as tall as painted.
  * **Measured from their paintings.** TA's trees and rocks were painted for its own slanted view (a point's height counts
    half of its depth); its buildings by a camera sixty degrees up, which shows depth at 0.87 and height at 0.5, and their
    front edge was then laid on the footprint's. The models were fitted to that, so in the game they stand where their
    feature stands, at their own size, square to the map, without the stretching a tree gets (`features.rs`'s
    `city_stand_in`). A mod's own painting under one of TA's names stays a painting: it covers other ground or has another
    width.
  * **How they are made** (`citykit.py`): a building is written once, of walls with windows, floors and the steel within; its
    ruin and its frame follow from how high its walls and its steel still stand at each place of its plan. So a ruin shows
    the floors and the girders that were behind the wall. Every wall has its inner side, for who looks in through a gap.
    Three levels of detail; 257,000 triangles in all.
  * **Their surfaces** are six pictures without colour (`city_textures.py`: concrete, masonry, plating, rubble, steel and a
    sheet of windows), reliefs laid on by texture coordinates. Each building has two colours of its own, its stone's and its
    paint's, from its painting. The shader stains them, lays the ground's dust on rubble and up the foot of every wall, and
    lights the windows that still have a lamp behind them by night. What light comes up at a wall from below is its own
    street's, not the whole map's (on Assault on Suburbia that is half sea, and turned every wall blue).
  * **Seen from any height** in perspective (`FoliageView::close_built`), with any effects, as long as 3D TREES AND ROCKS is
    on: a painting of a house stood up before that camera is a card. They keep their finer levels for longer than a tree
    (`kept::BUILDINGS_FINER`). Whole they stand and fall with their feature: shot down, the next state's model takes its
    place, as the next painting does.
  * **On the card only where there is a city** (`Renderer::raise_city`): 27 MB of models and pictures and two pipelines, made as
    such a map loads and let go with the next map that has none. They follow the scenery's models in the same library, and are
    drawn in the same passes from the same lists.
  * Where the ground falls away under a house it is set down until its walls, which go on for four units under its foot, reach
    the ground at its lowest corner (`building_seat`).
  * **Shots go off on their walls** (`ta_sim`'s `walls.rs`), as TA's files have it: on the wall one sees. `walls.bin` holds each
    building's footprint in columns 8 px square, with a bit for every 8 px up that is solid, taken from these very models by
    `tools/features/city_walls.py` (which `city.py` runs; a test holds the one to the other). Left to themselves units hold
    their fire at what a house hides, as behind a hill; under an attack order they shoot the house down first. A hit knocks
    chips and dust out of the wall (`Effects::strikes_a_wall`).
* **What stands on the land dies as TA paints it** (`effects_gone.rs`): shot to pieces (`SimEvent::FeatureDestroyed`'s `shot`), a
  feature whose file names a death goes up in fire, as wide as it is, and its bits fly in its own colours: masonry and rolling
  dust, scraps and sparks, stones, leaves. Our own fireballs and particles do it in perspective, TA's painted blasts with its own
  camera. What is reclaimed, burns down or makes room for a building goes quietly. Of a wood under one great blast
  the first two dozen go in fire in a frame, the others in leaves alone.
* **The rock of the hills** (`crags.rs`, `shaders/crags.wgsl`, `features/crags.glb`; the game's `crags.rs`; perspective
  camera, Reborn's world look, with HD surfaces and 3D TREES AND ROCKS). TA has one height every sixteen units: a cliff of its is a smooth
  slope with rock painted on it. Pieces of rock (original models, `tools/features/crags.py`: walls and ledges of blocks, of
  level beds and of columns, one kind for each face a world's cliffs have, `terrain_detail::world_walls`) are set into those
  slopes as a battle loads. They are the picture's alone: the simulation knows nothing of them, no map is changed, and every
  map has them, the mods' and a player's own too, but the built worlds (metal, urban) and those in space.
  * **Where** (`ta_game::crags::set_into`): on cells steeper than a tank climbs (over 15), where the ground is drawn as bare
    stone, as TA painted it. A look at each such cell finds the hill it is on: which way it falls, its foot and its brink.
    A cliff has walls one beside another, and one over another where it is high; other slopes have a ledge here and there.
    Each takes the piece whose shape is stretched least, lies with its slope (level on worlds of strata), and faces along
    joints that run one way all over a map. None stands higher than a stone (3.5 units) over ground a tank drives on, or
    where a feature stands. It is the same for the same map, and takes 5 to 60 ms.
  * **Drawn by the ground's own shader** (`ROCKWORK` in terrain.wgsl): each place of a piece takes its colour from the hill
    behind it, and its light, its grain and the moss on its ledges from its own shape, so that it is right in every world, at
    every hour, in rain and under the fog of war. The plain ground lies behind it all the same. As the camera rises the pieces
    go back into their hills (`COMES`, and `near_ground` with the trees'), and the cliffs are the painted ones again.
  * **What it costs** is the shading at the edges of small triangles. So the pieces are made of few of them
    (`tools/features/thin.py` draws edges together where nobody sees it), come in three meshes, and are drawn depth first:
    their depth, then the ground, which is not shaded behind them, then they. At 4K that makes most frames sooner done than
    without them, by up to 1.7 ms of 7.
  * **What touches it**: a building laid where a piece stands has it taken out of its hill (`give_way`; TA's missile towers
    and dragon's teeth stand on such slopes). What climbs there, spiders and the Commanders, walks over the rock, and wrecks,
    debris and hits lie on it (`Relief`: how far it stands out over the ground, every eight units; `Rock`: as far as it is out
    of its hill in this view, `CragsSeen`). Units are lifted onto it as they are drawn (`Visual::stands`), not in their ticks'
    poses: the view may come near with the battle stopped.
  * **Its shadows** fall into the picture from out of it as well: `see` lists those pieces apart, for the shadow pass alone.
  * `TA_CRAGS=0` leaves it out, to compare; `TA_FEATURES=<folder>` reads the models from there.
* **The undergrowth** (`undergrowth.rs`, `shaders/undergrowth_grow.wgsl` and `undergrowth.wgsl`; perspective camera,
  Reborn's world look): within 900 units of the eye tufts of grass stand on meadows, straw on dry soil and
  sand, ferns on the floor of a wood, flowers in drifts where a meadow has them, and stones under cliffs and
  on stony ground. The meshes are made in Rust (a tuft is nine blades, and the first four of them, broader, past
  260 units).
  * **Nothing of it is kept anywhere**: the ground says at each place what grows there. The land is cut into patches
    64 units across with 384 places each, in order of rank, the same in every patch but for its turn, its
    mirroring and its shift. A frame lists the patches in view (`patches`), and a compute pass asks at every place
    what the ground is there, by the terrain shader's own functions (`ground_material`, `ground_lies`,
    `macro_ground`: its source stands before the compute shader's), and writes down what stands on it with the
    ground's colour and light there (sun, shadow, clouds, occlusion, lamps and blasts). The scene pass draws that, lit at its
    vertices, its pixels no more than a colour. So it is right on every map, TA's, the mods' and the editor's, at once.
  * **Near and far**: the further off a patch, the fewer of its first places still have anything
    (`share_at`, the same on both sides), and what goes shrinks into the ground first: nothing comes or goes at
    once. Blades are never drawn narrower than a pixel, and a far tuft is one colour, or they would
    sparkle. Nothing stands within ten units of the eye.
  * **Kept bare** (`Spot`): the ground of buildings (the terrain's pads), metal deposits and the melt's
    lodes, and burns, round each blast's mark until that fades (`Renderer::burn_undergrowth`). None grows on a
    beach, on metal worlds or in space, and none shows under water.
  * It bends in the wind as the trees do (`wind_bend`), and stands still with reduced motion.
  * It needs HD surfaces, 3D TREES AND ROCKS and the effects at High or Ultra (`undergrowth_for` in app.rs);
    `TA_UNDERGROWTH=0|1` for captures. On Direct3D 12 with FXC its pipelines are made while the map
    loads (`Renderer::make_ground`), elsewhere beside the first frames.
  * It costs the card nothing: it is drawn before the ground, which it hides and whose shading costs more (at
    3840 × 2160 a frame close to a meadow takes 0.1 to 0.8 ms less with it than without).
* **Models**: one vertex/index buffer for every model and its Reborn detail; per-instance
  piece matrices in a storage buffer (animation = one matrix per piece); team colours via
  10-frame textures, other multi-frame textures (flashing lamps, pulsing glows) animate at 8
  frames a second on the pieces whose script lets them play (TA's `dont-cache`, see
  FORMATS.md: `DrawInstance::playing`, a bit a piece, from `Unit::textures_playing`) and hold
  their first frame elsewhere (a metal maker switched off). Only the textures the models name are loaded (`model::drawn_textures` of
  every model in `objects3d`, read on all cores when the game starts, about 10 ms; a mod's
  GAFs often hold thousands more: TA: Enhanced's models name 1,923 of its 4,663), each entry
  whole, numbered on through up to two arrays (`TEXTURE_BANKS`), each as many layers as the
  card allows in one (2,048): TA: Enhanced's textures take 2,475. The shaders look in the
  second from its first layer on (`SECOND_BANK`, an override constant: 0 and folded away
  when one holds them all; the ray tracing compares with the first's layer count).
  `TA_TEXTURE_BANK=n` holds each bank to n layers, to see the second at work on TA's own.
  What still does not fit, and entries over the packed eight-bit frame count, warn and use a
  fallback layer. Corners where faces meet at less than 45 degrees share a normal (`model/smooth.rs`), so
  barrels, domes and rounded hulls shade as curves. Each face carries its corners' distances to
  its four sharpest edges and how convex each is (`worn_edges`): the unit shader rounds convex
  edges with them (`bevelled`: the normal turned towards the face across over the last half
  unit), wears them bright and darkens creases. Reborn's edges are hard, and its flat faces lit
  on their own plane: only what `smooth::curves` calls a curve (a dome's mesh, a ring that closes
  on itself) is shaded round.
  * **Edge wear**: when a model loads, each face's edges are judged against the face across
    them in the same piece (sharing the edge's corners, or a face the edge lies on: a turret's
    side on a hull): flat joints show nothing, convex folds are lightened like the worn paint
    on a miniature's edges (and shine as bare metal), creases darkened, a plate's free rim
    mildly lightened (`model.rs` `worn_edges`, tested on a box and a step). Each corner carries
    its distance to up to four such edges (half floats) and their sharpness; interpolated,
    they give every pixel its distance to the edges, and a band 1.1 units wide follows them,
    fading where it would be thinner than a pixel. Any model, a mod's included. (So in Enhanced
    Classic; Reborn's edges wear by the same distances, a hair wide: `war_paint`, below.)
  * **Battle damage**: each unit's missing health (`DrawInstance::damage`) spreads soot over it
    in soft patches of a noise field fixed to its pieces (each piece its own), from a few
    patches when lightly hit to a blackened hull, with embers glowing through thin cracks
    beyond 60% (`TA_TEST_DAMAGE=<0..1>` shows every unit so, for captures).
  (The near-ground occlusion now shades once with the metal reflection kept: before, it
  recomputed the colour without it.)
  * **What Reborn's shader is told of a face** (`model/plates.rs`): its own plane, which of its
    edges are folds between two plates, where a big one is cut into plates and along which cuts
    rivets run (`cuts`: across parallel sides, where its paint is calmest, `PaintMap`; none on a
    texture TA painted plates on), whether its paint is a camouflage, whether the model is the
    Core's, and how near a muzzle or a jet and the ground each corner is. All of it lies in bytes
    of `ModelVertex` TA's faces leave unused (a textured face's colour, a plain one's texture
    coordinates, the tread of a face that is no track), so the plates are no geometry: every
    version of a model has them, no silhouette moves, a big battle draws no more triangles, and
    Enhanced Classic, which reads none of it, looks as it did.
  * **Reborn's detail** (`model/kit.rs`, `model/rounded.rs`): the models with tracks or curves
    (83 of the install's 608) get a second version, the same pieces in the same order. The outer
    side of a track (TA's `Tredside` textures on a face looking left or right, away from the
    model's middle; a side's faces in one plane taken together) becomes a relief fitted inside its
    outline: a dark belt, a row of road wheels and the track loop round them standing a little out
    of it, never into the hull; as the unit drives, the loop's links run round it with the ground
    (its uv runs round the loop, a whole number of links to it) and the wheels' hubs turn, a lug nut
    bigger than the rest (the shader rotates the hub's uv by the distance over the wheel's radius);
    marks passing too fast to follow blur away, the fine ones first (the instance's flags carry how
    fast its treads run). A track's side gets a dark back, as its wheels would show through an open
    pod. Wheels have a budget per model. `ModelLibrary::detail_for` picks the detailed version for
    Reborn where the model is at least 56 pixels across on screen (always with no camera: the
    showroom, wallpapers); the colour, shadow, ray tracing and debris passes all draw that choice,
    the water's reflection the original. `TA_REBORN_DETAIL=0` shows Reborn's paint on the original
    shapes. A test fits the kit to every installed model and checks each detailed piece keeps to its
    original's extent; `TA_KIT_DUMP=a,b TA_KIT_OUT=<dir>` with the ignored `dump_kit_models` test
    writes models' detail as OBJ.
  * **Reborn's paint** (`model/remaster.rs`): every texture frame of the install redrawn when the
    game loads, 128 texels a side, in two more arrays: colour (its alpha how dark it is in the
    paint's lines), and a finish (normal XY, roughness, metallic). Each family's shaded variants
    (ArmCam3b to 3d) come up half of the way to its lit ones, since Reborn lights the models
    itself; then palette snapping enlarges it: an edge-keeping smoothing takes the dither out, a
    bicubic enlargement gives each texel its rough colour, and that colour is drawn to the nearest
    of those painted around it in the original, so edges come out crisp and every colour is the
    artist's. Camouflages are painted again in the few paints they stand for
    (`model/camouflage.rs`), a barrel's painted shading runs evenly instead of in bands, bare
    metal is cold steel, the players' colours are matte; the finest of the paint's lines and spots
    become the normal map. Lights and animations keep their paint exactly. About 117 MiB with mips
    for the 704 layers the install's models name, some three seconds of work for one core, made in
    parallel in about 0.2 (the frames read side by side too; the sRGB bytes of its mips looked up,
    `util::ByteSteps`, the same to the bit); Enhanced Classic keeps its 64-texel array (Scale2x
    from TA's pixels).
  * **Reborn's material** (`war_paint` in `shaders/unit.wgsl`, `model/material.rs`): matte paint
    on worn steel, laid over the paint by the place in the piece from two tileable 512² maps of TA
    Reborn's own (`unit_material/*.png`, drawn by `tools/units/material.py`; 2.7 MiB with mips, in
    the model group's last free texture): grain, fading, scratches, stains and streaks, rubbed
    edges, chips and their primer, dirt in the creases, the gaps between plates and their rivets,
    soot, dust. What is finer than a pixel goes over into its average. `TA_UNIT_MATERIAL=<folder>`
    reads the maps from there, `TA_SHADERS=<folder>` the shaders: no rebuild while drawing them.
  * **The launcher's skins** (`apps/ta_launcher`): `pages/skins.rs` is the library (the cards'
    pictures and the details' preview come from one worker with its own graphics device,
    `skin_preview.rs`: a replaceable request first, thumbnails queued behind it and kept as JPEGs
    under `cache/pictures/skins/`). The details show two units on turntables in a dark hall
    (`ta_render::turntable`, `shaders/turntable.wgsl`; how one picture follows another,
    `skin_turntable.rs`), SURPRISE ME draws a whole livery by lot (`skin_surprise.rs`: a scheme
    first, then colours made for it), and SEE IT IN BATTLE starts the game on a staged battle with
    the skin on (`--skin-in-battle`, `apps/ta_game/backdrop/skin_in_battle.toml`). The device is
    the high-performance adapter, as the game's is (`UnitStudio::new`, the adapter it took logged:
    low power took a computer's integrated graphics beside its card), and a device that will not
    open, or whose driver fails as it draws, is not opened again for every thumbnail: each picture
    fails at once until Retry preview (or the worker, idle 20 s, starts afresh) (`State::broken`).
    The angle slider is clamped as edited only (egui's default rounds the value to its whole
    degrees every frame and calls that a change, which paused the turning preview).
    `pages/skin_editor.rs` draws the editor, `skin_editor.rs` holds its skin, undo and saving, and
    `skin_patterns.rs` draws the pattern tiles on the
    processor as `livery.wgsl` does. The editor's preview is `UnitStudio::set_skin_for_editing`
    plus `set_livery`, so a slider moves the paint without new models; `ta_skins::update` saves
    an edited skin in place (the manifest last, read back, rolled back if it does not load).
  * **Unit skins** (`model/skin.rs`, `shaders/livery.wgsl`; packs are `ta_skins`'): a skin's
    mapped PNGs in a bank of their own (one for our side, one for the enemy's when they
    differ), and its livery as numbers in a small uniform buffer the unit shader and the
    ray-traced reflections both read (one shared WGSL file, prepended to each; a test holds
    its struct to `LiveryUniform`'s size). A face takes the livery when its vertex has bit 30
    (eligible armour a mapped texture leaves, and the kit's seams round it), its bank by bit
    31. The paint is a pattern in the piece's own space, shaded by the face's paint against
    its texture's average (the texture's smallest mip), with trim, chips and grime from the
    face's edges; Reborn's normal maps and kit stay. A livery change is one buffer write
    (`TextureLibrary::set_liveries`); `new_for_liveries` gives every unit the livery bits so
    an editor's preview can change it without new models, and without a livery draws
    Reborn's own to the pixel (a GPU test holds it so).
* **Models with surfaces of their own** (`model/surfaced.rs`; `objects3d/<name>.surface`, the
    models made of Supreme Commander's units): `ModelLibrary::add_surfaced` lays a model's
    vertices out with the surface's texture coordinates and normals, shared by the polygons
    round them (a vertex of the library's for each of the 3DO's and its material), none of
    Reborn's kit, caps or rounding. A face's `layer` is its material's slot with no frames (bits
    16-23 zero): bit 9 of the shader's flags. The paint is two arrays of BC3 layers with every
    mip (`SurfaceTextures`; decoded to RGBA8 where the card has no block compression), one of 512²
    and a fine one of 1024² (bindings 11 and 13), each of a material's three textures (colour;
    specular and team colour; normals) a layer of either by its own size: a texture of 1024 or
    more in the fine one while the paint is fine (`set_fine`: with HD surfaces, from the frame's
    lighting; never as plain colour; a change lets the paint go), else its 512 levels in the other
    (`dds::paint_side`). Asked for the first time a model of the material is drawn (`prepare`),
    read and made BC3 levels on workers of their own (`make_paint`; a texture of another size, or
    uncompressed, decoded and encoded again), and put in the arrays by the frames, `FRAME_SHARE`
    (2 ms) of a frame at most (a film on a fixed clock, `set_paint_waits`, waits for all it asks);
    kept for the battle and let go as the next starts (`Renderer::release_surface_paint`). Each
    array grows about 32 MB at a time (`GROWTH_BYTES`: 96 layers of 512, 24 of 1024), what it held
    copied over, in an error scope: the fine one refused, its textures go in the other at 512;
    that refused, the rest are drawn in their colours on average. A storage buffer tells the
    shader where each of a slot's three textures is (three words: a layer, `FINE` the top bit for
    the fine array's; `u32::MAX` until read: the face in its colour on average, the vertex's;
    `surface_texel`), and in two bits of the second word the material's finish (`FINISH_SHIFT`,
    `ta_formats::surface::Finish`; two materials of the same textures and another finish have a slot
    each).
    The shader takes the colour (in sRGB), the player's colour laid on it, in that measure, as far as
    the specular map's alpha says (`laid_on`), lights from its blue (out when the unit's lights are),
    and the normal map's relief through the screen-space tangent frame (`mapped_normal`). What its red
    says mirrors is polished metal in the paint's own tint, brighter than painted (Forged Alliance
    added the mirrored sky over dark paint). A **lustre** (the Seraphim's) is black chrome whose
    marks are the player's colour as light, by how squarely the surface faces the eye (`lustrous`,
    `lustre`); an **energy** hull (the CZAR's) has lights running where its colour map is cut out
    (`running_lights`). The rest by the art style. Enhanced Classic (`surfaced_as_painted`): the paint
    as it is, as glossy as the green, under Forged Alliance's broad, cool sheen as strong as the
    green. Reborn (`surfaced_finish`): cold greys lose most of their
    cast and the paint's painted highlights rise on a shoulder; matte paint as glossy as the green
    over some six texels round (a second lookup of the specular map, its gradients six times
    larger); the green's outlines worn to bright, smoother metal; no
    sheen, lit by the physically based light as every model is; the colour map read through a
    Catmull-Rom spline where it is magnified (`surface_sharp`: from a texel over a pixel and a
    half, five lookups of its first level and four for its nearest texels, which bound it).
    In the rain (either style) the film of water a wet model mirrors the sky in (`rain_film`)
    lies on such a surface's faces (`Surface::rim_normal`) rather than on its normal map's relief,
    mirrors the ground below the horizon, and is a third as strong as on TA's paint
    (`SURFACED_FILM`): on Forged Alliance's normal maps, baked from finer models, it ran grazing
    along every bevel and panel line, and over the dark paint read as a white frost (TA's models
    keep their film as it was, to the bit).
    Ray-traced reflections take the vertex's colour (its material's on average, as Forged
    Alliance's paint, in either art style). A model whose surface names a `far` one is drawn as
    that one under `FAR_PIXELS` across, a unit or a wreck drawn as itself the frame before
    (`DrawInstance::key`) down to `FAR_PIXELS_BACK` (`detail_for`, in either art style; same
    pieces); while the far one's paint is on the way, a model whose own paint is in is drawn as
    itself (`drawn_for`: not in its colours on average for the frames the workers take to enlarge
    a far model's small textures). A surface that does not read or fit leaves its model drawn as
    TA draws its faces (`add_plain`: no kit, caps or halves).
* **Sprites**: shelf-packed atlas, 4096² to begin with, growing 4096 texels at a time (taller,
  then wider: each widening a new column of shelves; a big mod's a little over 8192 × 16384 is
  12288 × 16384, not twice that) up to the largest texture the device takes, a big mod's
  sprites and all; past that, frames are left out and the log says so once. The weapons'
  explosions (`effects_anims.rs`) take at most `gaf::EXPLOSION_TEXELS` of it (128 Mi texels,
  half the atlas on a card taking less): files read once for their frames' sizes, the set
  planned (`gaf::plan`), then each frame decoded on its own (`GafReader`); a set over the
  budget (TA: Escalation's, 1.2 Gi texels painted) has its animations larger than TA's own
  drawn at one density, each frame reduced as its rows are read and drawn as big as painted
  (`SpriteAtlas::add_reduced`: fewer texels, the same `geom`); everything else exactly as
  painted. Every battle loads them anew, so all of it is done on every core: a large file's
  64 KiB chunks are decompressed side by side (`Vfs::read_on_every_core`, never called while
  holding what other work of rayon's may wait for), and each frame's texels are made ready apart
  from the atlas (`ReadyFrame`), then put in in order. TA's own `fx/explode2`-`explode4`, which
  Reborn's own effects use for a dying
  unit, its pieces and its wreck, are used only at TA's sizes (Escalation's are shield
  bubbles 760 to 1140 px across). Camera-facing
  billboards whose depth is flattened to their ground anchor (TA sprites are paintings), what
  is painted above the anchor as near the eye as an upright tree's crown would be (a slope or
  a cliff behind a tree's foot does not cut it); with HD surfaces the standing features'
  paintings are calmed as they load (`model::calm_sprite`: the palette's static mixed as the
  eye does, their light and shade kept);
  decals (their edge colours spread into the transparent texels round them,
  `add_gaf_decal`, so they fade into the ground without a dark rim; with the perspective
  camera draped over the ground in up to 4×4 cells, and faded where seen edge on); additive
  and smoke layers. A magnified effect (TA's explosion art up close) takes a premultiplied cubic
  B-spline through its 4×4 texels, kept to its own frame, instead of bilinear blocks; with the
  perspective camera additive effects fade out over a quarter of their size where their quad
  meets the ground (soft, as the smoke and particles do). TA painted every feature from its
  camera high above: the low ones it stood up (cars, trucks, pipes, barriers, ruins, transit
  nodes: `sprites::painted_lying`, low or no taller than half again their footprint's length
  with their painting round the anchor, and no 3D stand-in; of TA Reborn's own, with 3D trees
  off, those under 20 high: presents, a sleigh, lanterns on the snow, not its cottages) the perspective camera lays on the
  ground as TA showed them, north up, their outlines smooth and lit as the ground they lie on
  (`SpriteLayer::Lying`, `fs_lying`); the classic camera shows them as TA did. They and the decals
  (scorch and tread marks, painted shadows) lie on the ground's own triangles under the perspective
  camera: `SpriteRenderer::lay` lists the heightmap's cells under each picture in view, one
  instance a cell, `vs_laid` puts the cell's corners where the ground's mesh has them
  (`ground_mesh.wgsl`) and finds the picture for them, and what of a cell lies past the picture's
  edge is left out. (Draped by corners of their own they cut into every slope that bends under
  them, a scorch mark on a hillside in hard-edged shards.)
* **The battle's marks on the ground** (`marks.rs`: scorches, tread marks, footprints, up to 12,400 of
  them) stay on the card while they fade. The game says only what is new (`Marks::add`, `fade`,
  `clear`); each one's picture lies in a ring there (`KeptMarks`), and the shader works out how much
  is left of it from when it was made (`faded` in sprite.wgsl). The cells of the ground under each
  are found once, as it is taken in, and a frame picks those in its view, if the view or the marks
  have changed. Made, copied and laid anew for every frame they took longer than all the units of a
  big battle did.
* **Metal deposits** (`ore.rs`, `ore/assay.rs`, `ore/grow.rs`, `shaders/ore.wgsl`; the game's
  `ore.rs`): under the perspective camera, over a world drawn as Reborn draws it, a deposit richer
  than the plain ground is native metal breaking through the ground, grown at load from its own
  painting in the player's install or mod (the classic camera, and a world as TA painted it, show
  the painting, a decal). Nothing of TA's is shipped: no shape or colour is in the program.
  * `assay` tells which of the painting's texels are metal. TA's artists painted metal the same on
    every world, a glitter of steel, white and lavender, and so much lavender in so middling and cool
    a grey is in no world's ground; where they painted it through water, or as a smooth pool, it is
    what is lighter, greyer or cooler than the painting's own rim (`installed_deposits_told_apart`
    pictures all of them, `TA_ORE_OUT=<folder>`, a mod's with `TA_TEST_MOD`). From that come both
    outlines, drawn smooth and told as distances (a texel is a world unit), the stain's colour with
    its dither smoothed out, going on under the metal, and the metal's own light and shade.
  * `grow` makes the metal within the outline a mound of a few grains, each cleft its own two ways
    into blocks as galena is, large and high in its heart, small and low at its edge and broken off
    along it, a grain's tops tilted alike so that whole grains flash together: 300 to 3,600 faces a
    kind, 4 to 15 ms each, on every core beside the rest of the load (`FeatureView::new`).
  * Each deposit in view (`ore::seen`, 68 bytes) is drawn as a bed, the stain and the bare metal, on
    the ground's own cells right after the ground, and the mass, which stands out of it once a world
    unit covers half a pixel or more. A building takes the metal it stands on as it rises
    (`Deposit::taken`, `gone`), as far as the viewer knows of it (`fog::Memory::standing_on`: an
    enemy's extractor nobody has seen is not told by its deposit). Under water the light fades on its way down and takes the water's hue.
  * `ground_mesh.wgsl` has the ground's heights exactly as its mesh is drawn, for what lies on it
    cell by cell (common.wgsl's `ground_height` is a coarser picture of them: what is laid by it
    sinks into the ground at a bend, or hangs over it); `surfaces.wgsl` how what is neither a unit nor
    the ground takes the battle's light (the deposits, the steel letters, the words on the ground).
* **Huge maps**: maps go to 16384 cells a side. `Renderer::map_fits` says when the device's
  largest texture is too small for one (the game refuses the battle with that message), and
  the minimap's fog stays within 1024 texels a side (`minimap/fog.rs`: up to four texels a vision
  cell, spread and made crisp again, so its edges are round; made on a worker once each time the
  sight changes, in whole blocks where it is alike and texel by texel along its edges, and shared by
  the battle's minimap and the companion's, which are in different interfaces: the same pixels, a
  texture each; radar's and sonar's reach traced as lines; whose sight it is goes by the battle's
  number, `Game::number`, the viewer and the sight's version).
* **Beams**: additive ribbons for lasers and lightning.
* **Shields** (`shields.rs`, `shaders/shield.wgsl`): instanced ellipsoids (32 sides round, 16 bands
  down, made in the vertex shader), drawn after the water with the depth test and no depth
  written, both faces (the far one fainter), premultiplied over the picture: faint glass in the
  owner's colour with a brighter rim (`view_dir`), a slow shimmer, a ring running out over the dome
  from each of its last four hits, and a flash as it collapses and comes up; a personal shield a
  fainter shell. The game's `shields.rs` (`ShieldFx`, fed `ShieldHit` and `ShieldChanged` by the
  effects) lists those of units the viewer sees in view; none in a battle without shields.
* **Water** (`water.rs`): one quad per wet terrain chunk at sea level; travelling swells
  and filtered noise, sky-gradient reflection, sun glitter, absorption by depth from the
  heightmap, soft translucent surf along the waterline (on the *painted* shoreline where it
  agrees with the heights, traced coarsely and finely, the bands of the two weighed, never their
  distances; on the ground only up gentle beaches; seen from above, laid thinner as lace; seen
  from low over the sea, a
  broken line of breakers standing at the water's edge), whitecaps where a strong
  wind's sea breaks (perspective camera: on open water, where the waves' crests pile up, fading
  out from about a world unit per pixel; laid out along one of twelve fixed headings at a time,
  crossing over to the next as the wind turns, `turning_whitecaps`: along its own heading, a sea
  far from the map's corner showed new whitecaps every frame while it turned), caustics on the
  shallow sea bed in the terrain shader (soft, curved filaments of light, gone by 26 units
  deep). It reads the opaque scene
  behind it (`WaterScene`: its depth, every sample, and its colour resolved): what lies under
  it is shown shifted by the waves (refraction, the more the deeper; never from what stands
  above the water), and where something stands in it (a hull, a pontoon, a wading unit's
  legs) the water thins out at the contact and a collar of foam lies along it (the model
  draws its own wet waterline, `unit.wgsl`; ships sit a little in the water, `scene.rs`).
  Ships and hovercraft under way leave wakes (`wakes.rs`): the game records each one's way
  (`effects_ambient.rs`), and before the water a ribbon along it is drawn into a wake map half
  the scene's size (foam, the slope of the hull's waves, the slick), whose texels work out a
  bow wave, arms opening at the Kelvin angle in echelon crests, and the churn down the middle
  from where on the ribbon they lie; the water reads it once a pixel. The
  sea's painted colour classifies it as water, lava (glowing crust) or void (no surface).
  Lava's edge follows TA's painted shore within a band of the heightmap's waterline
  (`lava_melt`, shared by the water pass, which leaves painted rock under the level uncovered,
  and the terrain shader, which draws the painted melt above the level as the surface would
  be there, crust, seams and glowing rim and all; `lava_layer`; seen close up the seams stay
  cracks a few pixels wide in grainy basalt glowing beside them, the rim a thin line); the game
  makes acid worlds' water (OTA `waterdoesdamage`) acid: tinted reflections, a murkier body,
  slower waves and drifting scum.
* **Shores as drawn** (`shores_drawn`: the perspective camera on Reborn's worlds, but for lava;
  the classic camera and the Classic world keep the surf above, pixel for pixel): TA painted a coast
  for a camera straight above, one line between a beach and a dark sea, and its beds fall away under
  that like the foot of a cliff. Here the coast is drawn, from what is known of the shore at every
  heightmap vertex, baked at load (`water::shores`, some 20 ms on the largest maps; renewed round whatever
  the editor or a building changes) into the two layers of the terrain's occlusion texture (`terrain_ao`:
  the water's shaders may bind no texture more): the distance from the mesh's waterline to a
  sixteenth of the way close by and to 255 units, how gently the shore lies (0 a cliff, 1 a beach),
  what it is made of (`strand_paint`: the barest low ground painted near it; never the sea TA
  painted over a beach's rim, told by its hue; earth on a meadow's bank; the map's own low land where
  there is nothing else) and how much of what lies round is water. The shaders read it through a cubic
  B-spline (`shore_at`: a bilinear field's contours kink at every cell), and which way the shore lies from
  a cell either way.
  * The water begins a little way out from the mesh's waterline, in points and coves, and never leaves
    that for the land (`tide_at`): so its shader alone draws water and foam, and the ground left dry
    under the sea's level is the ground's to draw, as strand. Waves come in every six seconds or so, a
    stretch of shore after the next, break (`surf`: a white front, lace behind it), run up the beach and
    drain away; against rock they slap; a pond has none, by how open the water is.
  * `ground_color` draws the strand: sand in place of the sea or the meadow painted there, dark and
    shining as far up as the waves reach, its edge inland ragged. What TA painted as beach stays; the
    sea it painted further inland on ground as low as the sea stands there as pools (Luschaven's marsh).
  * Off it lies a shelf, whatever the heights do (`shelf_depth`, `shelf_bed`: the strand's sand, weed and
    stones further out, losing its red and then its green with depth, `shelf_clear`), over up to 100 units
    from a beach and 24 from a cliff. Next to the edge the ground's shader draws it, further out the
    water's, over a bed that has long fallen away (but for what stands in it). TA's own shallows show
    where they are the lighter.
  * Beyond the map's edges the same shore is read at the mirrored place, both shaders by one measure
    (`Shore.out`), and gives way to the far land's coasts (`shore_measured`), which are not measured in
    units: nothing is drawn by the unit along those.
  * The ground's and the water's shaders come with all this and without (`SHORES`, as `FAR_LAND` below;
    `terrain::shader_source_for`), the ground's with a metal world's plating and without as well (`PLATED`),
    and once more for rocks adrift in space (`SPACE`): a pipeline for each `terrain::GroundKind`. Code a fragment shader never runs still costs it: the shores
    in the one shader slowed the ground by a tenth on maps without any water, the plating by a twentieth on
    maps without any. Only what has a shore near is drawn by the shaders that have them, squares of eight cells of the ground
    ("Drawn by what it needs" above) and 512-unit chunks of the water: with land and water within 9 cells of them (nothing
    is drawn by a shore from further off than 128 units), or with low land that has sea painted on it
    (`ground_places::places`, told again round every change; `TerrainGpu::cull` and `WaterSurface::cull` list them
    apart from the others). They join without a seam: by the time the shore's shader reaches
    the end of what it draws it draws what the other does. In it each step is worked out only where it
    tells (the strand's ragged end about where that lies, the coves and the wet as far up as waves run,
    the ground's caustics where the water draws no bed over them).
* **Reflections** (`reflection.rs`, perspective camera, water only): every sea is the plane
  `y = sea level`, so the ground, units, 3D trees and rocks, painted trees, effects, smoke,
  particles and beams are drawn once more
  through the view mirrored about it, into a half- or full-resolution HDR target
  (`Lighting::water_reflections`); `*_reflection` fragment entry points drop what lies below
  the water, and the pipelines count clockwise triangles as front faces. A filter chain then
  halves the target into its mip chain and builds the *reach* beside it (how far beyond the
  surface the mirrored world lies, the nearest over each normalized footprint, including
  odd-sized edges). The water shader bends each
  reflected ray by the wave normal, finds where it meets the mirrored world from the reach
  smoothed over a dozen pixels, and samples the reflection filtered by how fast that look-up
  moves across the screen (anisotropic), widened along the view by the ripples too fine for
  the pixels and the rain's rings, falling back to the sky where nothing is mirrored. About
  0.1 ms at 1080p for a naval skirmish, 0.7 ms with 1,300 units in view (RTX 3050).
* **Point lights** (`lights.rs`): up to 256 per frame, culled to the view and binned into a
  ≤32×32 world-space grid; lit on terrain, units, sprites, smoke and water.
* **Fog of war** (`sight.rs`; presentation only, the rules are `vision.rs`'s): an RGBA8 texture a visibility
  cell, bilinear: how far the cell is in sight, explored and in radar or sonar range (0..1 each),
  kept by `ta_game::fog::FogView`, which eases each from one state to the next as the vision is
  rebuilt (into sight over a third of a second, out of it over a second and a half, explored for
  good, radar in half a second and out in one) and spreads it over the cells round it (1 2 1
  either way) so an edge is a slope a cell or two wide; a fade moves on with the game's clock, ninety
  times a second at most and only in the rows of cells where something still fades, which alone go to
  the card again; a battle's first frame, a new viewer or a clock gone back (a replay's seek) draws the
  sight as it is, and a map of more than 262,144 cells is drawn unfaded and unspread. The shaders read it in
  `fog_state` (common.wgsl): each state shaped into a soft edge and pushed about by a slow noise
  that drifts with the wind (more where a cell is between its states), so edges read as mist, not
  a polygon of cells, and applied inside `apply_fog` to every lit surface. The classic view
  shows it in grey and dimmed, as TA did (in sight 1, explored a half, never seen a fifth, `fog_brightness`), softly
  and fading. The perspective camera drains what is out of sight towards a cool grey (explored
  by 50%, never seen by 88%) and dims it (to 46%, to 24%) under a slow mist; where a radar or sonar reaches
  the shroud lifts a little (never tinted: only what is out of sight changes colour, and what is
  in sight is the plain lit map, byte for byte what `TA_REVEAL=1` draws), a scan climbs it and
  a thin pale line marks the edge of its range. Beams, particles and sprites take the plain brightness, and out of
  sight their light is without colour (`fog_on_light`, `drained`): as in TA, what blows up out of sight over explored
  ground is seen going off in black and white (`effects::how_shown`, near the view alone; the light it casts on the
  ground as grey) and heard half as loud, and nothing of it over ground never seen. What it has done there is not told:
  no scorch, no wreck burning, no pieces flying. The ground beyond
  the map fades into the map's mean state (`ground_beyond.y`).
  What the viewer has seen of the enemy's structures is remembered (`ta_game::fog::Memory`, once a
  tick): each one in sight is kept with its piece matrices as it stands (refreshed every
  third of a second), and drawn as a ghost (`FLAG_REMEMBERED`: a cool grey, a little
  translucent, no shadow, dimmed by the fog on top) where it stood while its place is out of
  sight; it is forgotten when the place is in sight and it is not seen there (what a player
  would know, nothing more: a structure destroyed out of sight stays remembered as it was),
  and when it changes hands. The minimap's fog lifts radar ground the same way.
* **Lighting extras** (perspective camera; each has a setting, the classic camera is
  unchanged): ambient occlusion (`occlusion.rs`: terrain creases baked from the heightmap
  at load, plus a per-frame 1024² top-down map into which every unit, building, wreck and
  tree draws its rasterised footprint), cloud shadows (`clouds.rs`, the sky's own cloud
  function), heat haze (`heat.rs`: the game adds sources over blasts, nukes and burning
  wrecks each frame with `Renderer::add_heat_source`; lava seas add their own), sky light
  on units, soft smoke at the ground, and on lava worlds the melt's glow from below on the
  units, trees, rocks, sprites and smoke near it (`lava_light`: how much of the ground around
  lies under the sea, blurred over 16 cells at load, `terrain_shadow::lava_nearness`, in the
  ground map's alpha), and on the 3D rocks and wood from afar (`melt_glow`: the pall over the
  map's melt lights them warm from below, as much as the map has melt, and more on the side
  facing melt nearby, so a basalt spire's shade shows its form). Terrain faces turned away from the light skip the cast shadow (they get
  no direct light to lose), and shade TA painted near black is spared most of the relighting. Together about 0.15 ms on an RTX 3050;
  `examples/showcase.rs` reproduces the comparison views and `Renderer::set_gpu_timing`
  times each pass.
* **Depth of field** (`post.rs`, `shaders/dof.wgsl`; `PostSettings::dof`, photo mode):
  three passes before bloom, their targets made while it is on. The scene's depth (read
  multisampled) becomes distance from the eye (`Camera::depth_mapping`: perspective, or the
  classic camera's linear depth); each 16 × 16 tile keeps its largest blur; then each pixel
  gathers the picture on golden-angle spirals, over its own circle of confusion and out to
  the largest blur of the tiles around (what a blurred thing in front spreads over it).
  Samples behind reach no farther than the pixel's own blur, so sharp things in front of a
  blur stay sharp; a sample that does not reach stands in for the colour gathered so far
  (Gustafsson's single-pass gather), keeping the result weighed by area. Lens: blur grows
  with |distance − focus| / distance; tilt-shift: with the distance from a band across the
  picture. The blur's radius is a fraction of the picture's height (capped at 64 px), so a
  larger photo blurs alike. Bloom and the composite read the blurred picture.
* **Photos** (`Renderer::render_image`): a frame drawn off-screen at another size (the post
  targets resized, the camera's zoom scaled so it frames the same), without the interface
  or the strategic icons, and read back; inside error scopes, so a size the device cannot
  hold fails the photo, not the game. `render` and `render_image` share `draw`.
* **Frames not drawn** (`Renderer::skip_frame`: no swapchain image to draw into, or a capture
  running on ahead, `TA_RENDER_FROM`): the `prepare_*` calls upload as they go,
  and each upload waits on the queue in staging memory of its own until a submission, so a
  frame not drawn still submits (nothing but its uploads) and drops its heat sources and
  particle bursts (the particle queue, should frames go undrawn otherwise, keeps its newest). The ray-traced scene's structures are made inside an
  out-of-memory error scope: one the card has no room for leaves the scene as it was (the
  rest keep the raster shadows) instead of an invalid one failing every frame after.
* **Strategic icons** (`icons.rs`, `shaders/icon.wgsl`): `Renderer::set_icons` takes
  instances (world position, size in pixels, shape, colour and opacity) drawn in one
  instanced pass over the finished image, after the tone map and before the interface, with
  no depth test (they show over hills and buildings). Each is a screen-aligned quad whose
  fragments evaluate its shape's signed distance (circle, square, triangle, diamond, star,
  hexagon, ring, hollow square and circle), filled flat in the colour with a thin lighter rim
  inside a 1.5 px dark outline: signs, crisp at any size (shaded round, a crowd of them read as
  spheres).
* **The intro's room** (`room.rs`, `shaders/room.wgsl`; the model `room/room.glb`, built by
  `tools/room/build.py`, read by the GLB reader the cockpits share, `glb.rs`): drawn in place
  of the battlefield (`Renderer::render_room`). Materials by name give each surface its role
  (procedural wood grain with wear and an old mug's ring, wall paint, moulded plastic, carpet,
  paper, fabric, glows the game drives, pictures the game painted: one 1024² layer each).
  Cycles baked three vertex colour sets (each channel the square root of the light over a
  scale; the bounced light smoothed over each vertex's neighbours against the bake's noise):
  the moon's bounce and the occlusion, what each quarter of the tube throws round the room at
  unit white (tinted by the picture's quarters at runtime), the lava lamp's light.
  Directly: the moon through an orthographic shadow map fitted to the window's light, filtered
  as wide as the moon's disc makes the penumbra (PCSS), a procedural tree's branches swaying
  across it; the tube as 3×3 patches each the colour of its part of the picture, shadowed by a
  perspective map from the glass's middle (PCSS as wide as the glass), its reflection in glossy
  surfaces the picture itself at Karis's representative point, blurred through its mipmaps by
  roughness; a fill from the seat in the picture's colours (the light the viewer throws back).
  The shadow maps are drawn once (nothing moves). The lava lamp's glass traces its wax (blobs
  as smooth-unioned ellipsoids rising and sinking, glowing hotter low down) through the glowing
  liquid; dust motes (lit by one look at the moon's map) and the coffee's steam are billboards;
  the light in the air is marched at half resolution through the moon's map and laid over the
  picture with weights by depth (its noise fixed per pixel, the soft shadows' per point of a
  surface: re-rolled every frame or keyed on the screen's pixels as the view drifts, they
  flickered). The tube's glass is a bulging grid showing the movie in
  scanlines and phosphor stripes; it undoes the room look's tone curve so the movies show in
  their own colours. The composite's room look (`PostFrame::room`): a toe-and-shoulder curve
  that keeps the dark readable, softer glow, lens fringes, film grain; photo mode's lens depth
  of field focused on the tube (`RoomFrame::dof`).
  For the credits' film it can be morning (`RoomFrame::dawn`: the sun low in the window in the
  moon's place, through the same map, its bounce the moon's bake in the sun's colour) and a battle
  can be on the tube (`tube.rs`, `Renderer::battle_on_tube`): each frame drawn as the window would
  show it, made into a monitor's 640 × 480 of the day with its mipmaps, its ninths' colours read
  back a frame or two later for the light it throws round the room (`Renderer::tube_colours`).
  `RoomFrame::flare` is how white the tube turns as its picture opens or closes (next to nothing
  with reduced flashes).
  The seasons: one model holds three rooms. A node named `season.<name>.<material>` (`christmas`,
  `newyear`) is put up in that season only; `RoomModel::from_glb(bytes, season)` leaves out what
  the season does not show, so a room carries only what it shows (`Season`).
  Cycles baked the room without any season's things, then each season's own standing in it, so
  the ordinary room's light is as it was. What a season lights is not baked: its glowing parts
  (`GLOW_NAMES`: the tree's four colours, the strings, the star), up to three analytic spread
  lights (`RoomFrame::lights`: the tree's twinkling colours, a string's warm light, a party's
  colour turning over the table) added to every surface and to the light in the air, a flash
  that adds the fireworks' colour to the moon's light through the blinds (`RoomFrame::flash`),
  and, drawn in the window's glass and sky, the snow falling in three depths, the frost creeping
  in from the pane's corners (Christmas) and the fireworks' sparks (`RoomFrame::bursts`, New Year).
* **Space** (`space.rs`, `shaders/space_common.wgsl`, `space_worlds.wgsl`, `space.wgsl`): the
  films' space scenes, drawn in place of the battlefield (`Renderer::render_space`) from a
  `SpaceScene` (what is there, made once) and a `SpaceFrame` each frame (the camera, where the
  bodies are). Everything round the eye (camera-relative f32), depth reversed with the far plane
  at infinity. One pass: the sky (nebulae as a few translucent layers of warped fractal noise over
  the sphere of directions, ragged-edged, clumped, with wisps of ridged noise, a core where the
  gas glows white and dust lanes in front; spiral galaxies as an inclined disc with a bulge,
  logarithmic arms in clumps, dust lanes and knots; the sun's disc), the stars (a catalogue from
  the scene's seed: power-law brightness, black-body colours, a band they crowd in; each a
  Gaussian integrated over the pixel, so they cross the pixels without shimmer, dimmed behind
  the dust), the asteroids (`features.glb`'s boulders bulged towards a ball, smoothed, split,
  lumped and cratered on the CPU; the rock texture along their own axes, its cracks as relief
  by screen-space bump mapping; lunar-Lambert; the four biggest in view with a shadow map each
  for their craters' shadows; a fill light, as a film's fill lamp, showing their shadow sides),
  then planets and moons farthest first, each a full-screen
  triangle whose rays meet the sphere: Conquest's world recipes (`planet.rs`, ported to WGSL with
  its hash and noise, gaining octaves past its own sizes), relief by finite differences of the
  ground's height, a cloud layer turning on its own with its shadows, the sea's GGX glint,
  lights by night, eclipses by the other spheres, planetshine (an airless body's light from the
  moon's dusty to Lambert's, its octaves fewer for a calmer face, a fill on its night side), edges
  antialiased by coverage and
  depth tested (not written) against the asteroids; the air round each in two passes (its
  transmittance multiplied, its glow added: single scattering, Rayleigh and Mie, marched in 24
  steps, the sunlight at each step through a Chapman approximation; the ground lit by the beam
  and half what the molecules scatter out of it, as sky light). The sun's glare after the pass,
  over the resolved picture, as much as 32 points of its disc are seen past the spheres (through
  their air) and the depth (the asteroids). Post: `PostFrame::space` (`SpaceLook`): its own
  exposure and glow, Lottes's filmic curve (each channel through it where bright, so the hottest
  light burns to white), a vignette, the scene's fade as a video fades (the sRGB values scaled,
  keys joined by straight lines), and triangular dither of an 8-bit step added in sRGB.
* **Cockpits** (`cockpit.rs`, `shaders/cockpit.wgsl`; the models in `cockpits/*.glb`, built
  by `tools/cockpits/build.py`): a Perspective view's crew station, drawn after the scene
  pass into the same HDR target with its own depth (cleared, discarded; transient, and made before
  the frame is put together), before bloom and the tone map, with the camera's field of view and a
  near plane of 1 cm. Its pipelines, samplers and paint textures are made once for a picture's
  antialiasing (`CockpitKit`), its model's buffers and instrument atlas for each model
  (`CockpitRenderer`), both in error scopes (refused, for want of memory or by a shader that does
  not build, the view goes without a cockpit rather than every frame being refused); its geometry is in the
  eye's space (glTF: x right, y up, looking along -z; metres), moved by the frame's `mount`
  (the seat's give). The GLB reader takes the default scene's triangles (positions, normals,
  the baked masks in COLOR_0, decals' UVs; float or normalised/integer, quantised by the
  builder as `gltfpack` would, the node transforms dequantising), materials (factors, emissive
  strength, their extras `wear` and `grime`) and their roles by name (`Role::of`: `paint`,
  `paint_dark`, `hazard`, `red`: painted steel, `paint` in the side's own paint
  (`CockpitFrame::paint`); `trim`; `steel`, `brass`, `weld`: bare metal; `rubber`, `vinyl`;
  `canvas`; `concrete`; `decal`; `glow_trim`, `screen.<n>`, `lamp.<colour>.<n>`,
  `lamp.alarm.<n>`, `glass`), and moving parts: a node `anim.<part>` and all under it, kept in
  the part's space, with the frame's transform applied after its rest (`CockpitFrame::parts`).
  Its triangles are ordered opaque, then the decals, then the glass: the opaque drawn over what is
  there with the picture's alpha cleared (the heat haze neither shimmers on the cockpit nor takes its
  paint into the window), the decals (over the paint) and the glass blended with the alpha left as it
  is (the battle's heat behind the glass kept). Then, where none of it came nearer than the far plane
  (a picture wider than the cab is modelled for, ultrawide), the cab's walls, its paint in the shadow
  of its far corners (`vs_walls`, fading in as it settles round the eye: `CockpitFrame::walls`).
  `TA_COCKPITS=<folder>` reads `<name>.glb`, `wear.png`, `decals.png` and
  `cockpit.wgsl` from a folder where it has them (the builder's output tried unbuilt). Screens become
  [`cockpit::Screen`]s: the rectangle round the glass in its own plane (middle, half extents
  across and up; not round the vertices' average, which the bake's uneven subdivision pulls
  aside). Each screen has a region of the cockpit's `InstrumentAtlas` (3,200 pixels a metre
  of glass, shelf-packed), which the game paints every frame before the frame is drawn: an
  offscreen egui context of its own (`instruments.rs`) runs
  `perspective_hud::draw_instruments`, laid out in millimetres of glass. The shader maps a
  screen fragment through its glass's frame into the region, four taps across the footprint,
  and lights it as a display: the picture (premultiplied, sRGB) times a phosphor gain, scan
  lines every 1.6 mm that fade before they alias, a darker edge, under the glass's own
  reflections. The ground cockpits' `compass` screen (a heading display above the window)
  replaces the HUD's compass. The cockpits are a crew's stations after years in the field, made
  in the shader from the masks the builder bakes into each vertex (r: occlusion within 35 cm;
  g: the distance to the nearest convex edge of the shapes as built, before their bevels,
  0..1 for 0..3 cm, exact across a face as the distance to a straight edge is linear, a vertex
  added in the middle of a face whose corners all lie on edges; b: occlusion within 3.5 cm;
  a: where hands go) and the shared wear texture (`cockpits/wear.png`, 512² tiling: a chip
  field, scratches, grime clouds, grain; laid on each face along the axis it most nearly
  faces, its gradients the place's own so that mips hold where the axis changes): the paint
  is satin to matte, mottled, chipped where the chip field rises over a threshold that falls
  on edges and where hands go (red-brown primer, bare steel in the cores of the big chips),
  scratched, rubbed lighter along its edges and polished where held; grime and soot gather in
  the seams (b) and corners (r) and run down upright faces in streaks; dust lies on what faces
  up, wiped off where hands go; bare steel and brass are dull, rusting in crevices; rubber is
  worn smooth where held; chips and scratches dent the normal (a height's screen-space slope,
  no tangents). The decals (`cockpits/decals.png`: stencils in TA Reborn's own stencil
  letters, caution, danger and keep-clear plates, data plates, labels; `tools/cockpits/art.py`)
  wear with the paint under them. Lighting: the frame's own sky (`Renderer::cockpit_light`: the
  hour's horizon, greyed and dimmed under rain clouds, a world without air's dark), dimmed, the sun
  on what faces it only through the openings (less when it is behind) and less in the corners, a
  cabin lamp over the eye (hung in the cab: it moves with the mount), every instrument's glow on what is round it (a light at each screen, a wide one's at its
  thirds, facing out of it), a pulsing red alarm and a hit's flash; GGX highlights held to a
  few times the light and widened where the normal turns within a pixel; the gloss reflects
  the cab, dark, and only the window's view where it looks out through it. Every
  opening has its glass (`glass.<opening>`, a sheet just behind the frame's face, larger than
  the opening so its edges are under the lip, added after the occlusion bake so that it does
  not darken the cabin): faint, more at a grazing angle, dust and fine scratches that catch
  the sun and the cabin lamp, and in the rain (`CockpitFrame::rain`, `Effects::rain`) drops on
  it, lensing the sky, some clinging and coming and going, some running down their column
  with a wet trail (blown up and out over a canopy in flight, `CockpitFrame::flies`): on the
  glass alone, under the frame and mullions. The HUD's screen-space drops are only for the
  periscope and the views without a model. The crew's knobs are rubber and brass: the side's
  colour on a ball at the edge of the view read as a stray sphere. The instruments' glass and
  the windows' keep their own lighting (as before the paint's), so the pictures on them are
  unchanged.
* **Time of day** (`daylight.rs`, `Lighting::time_of_day`, perspective camera): the hour sets
  the light (the sun's height and colour, golden and then red low in the sky; after sunset the
  moon, from TA's own direction), the ambient light on units, the sky's horizon and zenith (a
  warm glow along the horizon on the sun's side at dawn and dusk; at night stars and a pale
  moon disc with grey seas; `Lighting::moon_dir` puts the moon elsewhere, for a film's shot) and how the painted ground is lit (`Frame::daylight`: a tint on
  its sunlit term, 1 at noon; `Frame::night`: the night sky's own light, and by moonlight the
  painted colours fade by half). Noon is exactly TA's light (the sun's path passes through
  it) and the sun stays in the northern half of the sky (it rises in the north and sets in
  the west), so painted hills stay lit on the side their painter lit them. Everything that
  reads the sun (shadows, cloud shadows, the frame uniform) reads the frame's light
  (`Renderer::frame_lighting`); `Renderer::daylight` gives the game the time's light (its
  `lamps` come on as the sun sets). The terrain's relighting of slopes is capped so a low sun
  does not glare off them.
* **Sky and beyond the map** (`sky.rs`, perspective camera only): a far-plane sky pass
  (haze-to-zenith gradient tinted by the map's average colour, HDR sun, drifting clouds),
  which water reflects and distance fog fades into; each world its own sky (`world_sky` from
  the OTA's `planet`: tints of the zenith and haze, smoke, ash or smog in the air, cloud cover,
  haze density; the moon's has no air: a black sky with stars by day, no clouds, little haze,
  deep shade; a world in space, `terrain_detail::space_world` (TA Reborn's asteroid maps) or a
  metal world, has no horizon either: the stars all round and below, the galaxy's band, faint
  nebulae and, under an asteroid, a banded planet far beneath the map (`space_backdrop`;
  `WorldSky::planet_below`), no ground beyond the map, and its void
  drawn as nothing (`TerrainGpu::set_space`: the void's vertices are marked in the heightmap's
  second channel, and the terrain's vertex shader leaves out the triangles whose three corners all
  are; by the cell, half a cell of nothing hung under every step of an edge running aslant. The void
  beside the rock is drawn a slab's thickness below it. On a metal world only a patch of void painted
  black, as space is, is open (`open_void`, a cell judged by its own quarter of its tile): TA's designers
  marked the rims of shafts, the slopes of walls and whole lower decks as void too, to keep units off them,
  and painted them in full; next to none of the void of their own metal maps is open (the ignored test
  `the_closed_voids_of_every_installed_map` lists every map's). A metal world's open shafts are cut square
  and drawn by its own shader; on an asteroid map (`TerrainGpu::in_space`) a rock's edge is torn, the
  samples beyond a ragged line left out (`rock_edge` in terrain.wgsl), and ends 22 to 66 units
  down, further here than there (`rock_slab`), while what is built across the void, told by its
  straight and narrow shape (`bridges`: gantries), keeps its edges and has sides of steel. The
  classic view draws the void as painted)), and each map's clouds
  where its own seed puts them (an offset of the cloud field the cloud shadows share); a ring
  of ground around the map: next to it the map's own mirror image (each point shows the
  ground reflected into the map across the nearest edges, under a warp that grows with the
  distance), with the map's art, detail materials, relief and lighting, so whatever crosses
  an edge carries on without a seam; from a few hundred units out (`far_mix`, nearer or
  further along the edges, raggedly) a far land of its own (`far_ground`, `far_color` in
  terrain_common.wgsl): the mirror image ran on to the horizon before, drawing a continent's
  coasts again on every side of it. The far land is made after the map's ground round each
  stretch of its edges (`surroundings.rs`: 128 points round the edges, each measuring the
  ground within 768 units of it, how much is sea, the land's mean height and relief, the sea
  bed's depth, the dry ground's lighter and darker colours and the sea's painted colour, a
  uniform the terrain and water shaders share, measured again after the editor's changes):
  as much of it sea, its coasts wandering by noise where the edge is part land and part sea,
  its land as high and as rugged, in patches of those colours; as the far land takes over,
  the mirror image is read ever more coarsely, so land crossing the edge shrinks back from its
  coasts rather than ending on a line. In a battle this land does not go on to the horizon
  (`SkySettings::beyond`, `Beyond::Clouds`, which the game sets outside its films: the menu's,
  a staged scene's, the credits'; the map editor too; `TA_BEYOND=clouds|land` for captures):
  below the horizon the sky pass draws a sea of dark clouds 160 units under the sea level instead
  (`beyond_void` in sky.wgsl, the frame's `liquid.z`): billows drifting slowly with a slower murk
  under them, band-limited by the pixel footprint as the sky's clouds are, lit faintly from above,
  shaded under the map's edges, a dull glow between them on a lava world, merging far out into an
  even dark that lies along the horizon as a bank. The map stands in it on a shelf (`sky::SHELF`,
  560 units; `shelf` in terrain_common.wgsl): its mirror image, never the far land, ground and sea,
  darker by two fifths from the very edge on, so the battlefield still ends where it ends, and gone
  under tongues of the drifting cloud well before the shelf's own end. It is drawn after the sky,
  blended over it by its alpha (the colour alone: the target's alpha is the heat haze's), and left
  out of the water's reflections; the last of it lies a few hundred units out, too near to shimmer.
  Rain, snow and a lava world's embers stop at the map's edges there (`weather_band` in
  effects_ambient.rs), and go on over the land beyond where it is drawn (the frame's `liquid.w`),
  coming down on it as it lies: `Renderer::land_beyond` gives its height, the extended ground's
  `skirt_height` worked out again on the processor (`land_beyond.rs`; a test on the graphics card
  holds the two together). The shaders' own ground map ends at the edges: what fades out as it
  meets the ground allows for lower land beyond them (`above_ground` in common.wgsl).
  The battlefield stands out, as in Supreme Commander; zoomed out, the land beyond had filled
  most of the screen, shimmering. A metal or urban world's far land is blocks of plating
  and the moon's a field of craters (its regolith's detail map enlarged), lit by the sun
  (`far_surface` in terrain.wgsl). The terrain and water shaders are built with this and without
  (`FAR_LAND`, `terrain::shader_source_for`): the map's own pipelines without any of it, the
  skirt's and the outer water's with it (a fragment shader is as slow as its longest path: the
  map's ground drew a tenth slower for code only the ground beyond it runs). Darker and greyer a
  little, haze thickening towards the horizon; seas, lava and mist run to the horizon. Its land
  and sea follow the water's own per-pixel
  shoreline, judged where the eye's ray meets the water (`beyond_ground_depth`): painted sea
  on dry ground shows the painted beach; ground standing out of the water where that is sea is
  drawn as the water is there (painted sea, mirroring the sky), and the flats it leaves dry
  under its level gleam as wet sand as the view grazes them. The strip along the north edge
  TA never painted shows the art reflected across the image's edge, subdued to the colour of
  its first rows.
  The classic camera renders exactly as before, and like TA's never scrolls past the map
  (the part of the screen the interface leaves free stays on it, `clamp_classic_view`).
* **Sand tables** (`sand_table.rs`, `sand_table.wgsl`; the menus' large pictures of maps, drawn
  into pictures of their own, nothing of the battle's frame): a map as a slab of its own ground on
  a turning plate under a lamp. `Ground::read` reads it off the window's thread, a tenth of a
  second: its relief at up to 257 vertices a side, lifted until TA's low hills read (`LIFT`, never
  steeper than `STEEPEST`), its art, its sea or lava at its level and cut with it at the edges, its
  trees and rocks (a forest's thinned evenly to 6,000). `SandTable::lay` puts it on the card and
  `draw` draws it at the size it is shown at, with 4× multisampling. The shader and `Sight::at`
  share one matrix, so what a page puts on the map stands where the ground is drawn. Until the
  ground is read the map's flat picture lies there as a card, out of which the relief rises
  (`Pose::rise`). `tall_for` says how tall a picture a map of a shape needs for its width. A battle's
  loading screen has it by night: columns of light at the starts, and each side's light running out
  over the land as far as the loading has come (`Gathering`). `sand_table/stance.rs` is how it stands
  under the player's hand; `table_studio.rs` draws it without a window, for the launcher.
* **The world from orbit** (`orbit.rs`, `orbit/`, `shaders/orbit*.wgsl`; the game's own loading
  screen): a world at war by night, the sun coming up over its edge. `View::sunrise` says where
  everything is for how far the loading has come (`Shot`).
  * Its weather, its lands and its cities' lights are six pictures of one channel each, a square that
    repeats (`crates/ta_render/orbit/*.jpg`, 7 MB, original art made by `tools/orbit/world.py`): how high
    the clouds stand, how the moon and the first sun light them, each other's shadows with it, how the
    moon lights the lands, how far the shore is, how thick the lights are; `places.txt` is where the
    towns are. `orbit/art.rs` reads them on threads of their own while the pipelines are made, and packs
    them to four bits a texel (BC4) where the card takes that: the screen waits for neither.
  * `fs_orbit` marches each pixel's ray down through the clouds as high as they stand (fourteen steps,
    and where it comes into one looked for once more between two of them), so that they stand before one
    another and before the limb; the air over them is single scattering along the same ray. Hits light
    the clouds round them, blow them open and send a ring through them.
  * The war (`orbit/war.rs`) follows from the clock alone: `war` says what flies and what has come down
    at a moment, from town to town over ground that goes by. Smoke, flames and warheads are ribbons laid
    out by the processor (`War::ribbons`, `fs_fire`): smoke is a thread in the thick of the air and
    opens into a bell over it, where the sun still has it. Each hit is a cloud marched in a square of its
    own (`fs_burst`).
  * All of that is light, in a picture of its own (`Rgba16Float`). `fs_shown` makes the one that is seen:
    the clouds' edges made even, the sun's glare, the darker corners, the tone curve.

  The clouds the eye falls through at the end
  (`fs_clouds`) are a deck marched in a measure of its own: heaps in the moonlight from over it, then
  the thick of it, then sheets of shreds that part in the light of what is under them (`Under::of` a
  time of day); from `CLOSED` on nothing else is drawn (`shows`). They are the dearer by far, and
  soft: drawn half as large each way, in a picture of their own (`Pictures`), from which a second pass
  takes the grain of the march (`fs_even`). Their pipelines are made
  after the world's picture is up (`make_clouds`). `TA_ORBIT="come,seconds[,dive[,clouds]];..."`
  pictures any moment (`a_world_from_orbit`, an ignored test); `TA_ORBIT_ART=<folder>` reads the pictures
  from there, `TA_SHADERS=<folder>` the shaders.

## Skirmish AI (`ta_ai`)

* A deterministic virtual player: it thinks every 15 ticks on simulation state only and
  issues ordinary `Command`s, so every network peer runs it independently. New records
  also retain those commands; older records regenerate them during playback. The
  players' turns are spread evenly over those ticks (one thinking 5 ticks after the other
  and 10 before won 59% of games between equal AIs: it saw the other's moves sooner), and
  its random choices come from the game's seed (`Sim::seed`), so games differ.
  Unit roles come from properties (extractor, generator, factory, combat value...), never
  names, so mods work. Easy / Normal / Hard differ in `Params` (tech timing, wave sizes,
  factories, towers, production pace, how units are chosen, battle handling).
* What it reads: a `ta_ai_api::Battle` (the crate is MIT OR Apache-2.0, so a computer player of a
  mod's may build on it), never `Sim` itself: the catalogue of unit, weapon and feature types made
  once, a `Snapshot` taken on its turn alone, and `Queries` the simulation answers (ground, sight,
  rules, building, a unit's state beyond the snapshot's). `native.rs` takes the snapshot through
  its side's eyes (`take_snapshot`): its own units and its allies' whole; the enemy's in sight as a
  player sees them (not their orders, queues, rally points, missiles in stock, states, aims,
  self-destruct timers, adjacency bonuses or the units stowed inside them); those on radar or sonar
  alone as `Contact`s (where and whose); nothing of the others; no enemy's economy; its side's
  signals alone. Its questions are answered as much (`SimQueries`, by the same eyes): sight its own
  side's alone; about units, what a player sees of those in sight (standing still, under water,
  being taken apart), what only an owner knows (what a unit makes and uses, what it could become,
  the enhancements that fit it, its adjacency bonuses, what its place would take) of its own side's
  alone, a clear shot (`Sim::clear_shot`: the check automatic targeting makes before it fires, read
  alone) from its own side's units at places and at units in sight, and a mission's rules of those
  it sees or senses; about anything else, as for nothing there. What it may read past the fog of war, as a player learns it too: the map's start spots and
  the setup's starts, every feature (trees, rocks, wrecks), strategic missiles launched
  (`launches`: every player hears one), whether a building fits and the ground's occupants and
  regions (as a builder finds out by trying), who is out of the game; and, for missions without
  start spots, the middle of the enemy's forces at the start (`Queries::enemy_centre`; a module's
  is answered in its `init` alone, never on a think). It played
  so before the window (by `Sim::seen_by`), so the window changed none of its moves: soak battles
  on ten maps kept their checksums. Tests of its insides read the whole battle (`native::w`).
* Personas (`Persona`, as Forged Alliance's computer players had them): Balanced, Rush,
  Turtle, Tech, Air, Naval, or Random, drawn from the game's seed and the player's number as the
  computer player is made (`Persona::resolve`: the same on every machine, and again when a saved
  game is loaded). A persona bends the difficulty's `Params` (`Params::with_persona`), never past
  what Easy allows: Rush attacks sooner and smaller, with more factories, no extra towers and the
  tiers and projects late; Turtle puts up towers before its constructors help at the factories
  (more of them, one every three minutes, the strongest the budget buys), heavy defences,
  anti-nuclear cover and long-range guns early, and attacks late, in force; Tech climbs the tiers
  (its factories' upgrades with them), upgrades its extractors and takes its commander's deeper
  engineering suites and gun as soon as the tech economy allows, and the experimentals and silos
  sooner and more of them (a strategic silo and a tactical launcher more, half its factories
  standing for its projects, ten minutes of income for an experimental); Rush all of them later
  and fewer, with its tech minute (one tactical launcher, 15% standing, six minutes); Turtle a
  tactical launcher and a tactical defence more; Air makes its next two factories air plants and
  builds more planes; Naval its shipyard first, where the sea reaches the enemy, and more ships
  (on dry land it plays as Balanced). Soak (`tests/skirmish.rs`, `TA_TEST_PERSONA`, Normal, 25
  minutes on Painted Desert against Balanced): Rush's army first at an enemy start at minute 7
  (Balanced's 11), Turtle's at 21 with 13 armed buildings (9) and a heavy defence at 17, Air's
  11 armed aircraft (none), Tech a silo at 24 and its army thin. The setup carries each computer
  player's difficulty and persona
  (`setup::Controller::Ai`, saved games and replays from record version 47; older ones play
  Balanced) and a lobby's seat its persona (`ta_net::SlotKind::Ai`, protocol 110); missions,
  Conquest and scenarios keep their own settings, Balanced. The computer players' voices in the
  chat (`chatter.rs`: their names, tempers and taunts, `TA_RIVALS`) are a side of their own and
  do not follow the persona.
* Projects (`projects.rs`): the tech tree's big buildings, each put up by advanced constructors
  one at a time while the others help (`help_project_task`), once the economy can feed it (no
  project while power or metal is short; those saved for, below, on a metal income of 30 or more
  however short the store is): anti-nuclear cover first once an enemy strategic silo is seen (on
  every level, Easy's only project) or from `anti_minute`, and cover against tactical missiles (an
  interceptor of their class alone, `TypeInfo::tactical_cover`: Forged Alliance's tactical
  defences) once an enemy tactical launcher is seen (one, another every eight minutes, at most
  `tactical_covers`); then by the persona's liking a strategic silo (`TypeInfo::strategic_silo`:
  missiles of the class anti-nuclear defences take, TA's every silo; only by a constructor whose
  options hold one, `builds_strategic`: Forged Alliance's tech 3 engineers, a factory turning one
  out when none of ours can; within seven minutes of our metal income), a tactical launcher
  (`TypeInfo::tactical_silo`: Forged Alliance's, by its tech 2 engineers, sited as a long-range gun
  is, at most `tactical` from `tactical_minute`; never in the strategic silo's place), a heavy
  defence on the approach (cost 1,500 or more, `HEAVY_COST`, as many as `heavy_towers` allows,
  one more every 12 minutes, its power to fire four times over in our income) and a long-range
  gun (`TypeInfo::long_range`: reach 2,000 or more) where it reaches the enemy's base, which then
  shells what we know of that base (`run_long_guns`: a building's guns fire of themselves only at
  what their side sees). Strategic missiles go at the richest cluster their salvo gets through the
  cover over; tactical ones at buildings alone, defences and strategic weapons first
  (`strike_value`), what a tactical defence covers left alone; a silo holding missiles with
  nothing known in its reach sends a plane round the enemy's bases (`send_recon`, once in two
  minutes: a scout, else an idle plane or air transport). The strategic silos, standing or going
  up, add what their missiles draw to the power the big plants are put up for
  (`Survey::silo_draw`, `power_wanted`); a strategic silo's first missile, while it costs more
  than two minutes of our income (`first_missile_due`: Forged Alliance's, 12,000 metal and
  1,350,000 energy; never TA's), is a project: the next project waits for it, factories stand for
  it, and the advanced constructors put up power first while our income falls short of it. Experimentals
  (`TypeInfo::experimental`: armed, mobile, costing 5,000 or more, no constructor of buildings:
  the factions' support commanders are constructors, of the third tier once their options hold a
  tech 3 engineer's, `mark_constructors`) go up beside them, built by the constructor that builds
  them or by a factory of them (sited at the back, once it and the cheapest it makes cost ten
  minutes of our income at most), each within eight minutes of our income
  (`experimental_budget`: ten for Tech, six for Rush); where none of our factories turns out a
  constructor that leads there (TA's Core: the Gantry needs the advanced construction kbot's lab),
  that factory and constructor are made from ten minutes before the level's minute
  (`toward_experimentals`). Projects are helped by more hands the longer they take
  (`help_project_task`: one more per 60,000 of build time, six more at most; TA's Krogoth nine on
  Normal), an experimental in a factory's yard at the factory (`Survey::yard_projects`: guards,
  whom the simulation sets to work on what it builds); a factory of experimentals builds at the
  army's size limit; and while an experimental or a strategic silo with more metal left to pay
  than two minutes of our income is under way on short metal, `save_share` of our factories stand
  (`standing_for_projects`: the lowest tier first, none while the enemy's army seen outweighs
  ours). Factories lean to the top tier as the metal income grows (`top_tier_share`, a share of
  their orders: none on Easy; a third more at a factory of three tiers, Forged Alliance's tech 3),
  the army's cap grows a quarter for a player at tech 2 or more, more advanced factories come as
  the economy grows (`adv_factories_wanted`): upgraded where a factory of ours upgrades into one
  (`run_upgrades_in_place`, which also takes first the upgrade into a factory leading to
  experimentals, and once a ground factory of a tier above others stands climbs those below to it,
  `top_factories_wanted`: one more for every 15 metal a second past 15), built where none does; a
  ground factory that climbs in place below the top tier at work makes no army while metal is
  short (`leaves_metal_to_top_tier`: constructors and anti-aircraft still; the metal goes to the
  top tier's factories and the climb; TA's factories climb nothing and make their army as
  before); and more tech 3 engineers as the income grows.
  The way to experimentals (`experimentals_reachable`) follows a factory's upgrades and an
  engineering suite's menu as well as what builds what.
* Ways out of the base (`ways.rs`): every building keeps a lane of three cells round it (`LANE`,
  `SkirmishAi::lane_free`), which lets by what is as wide as TA's vehicles, where there is ground
  beside it to go on. A mod's units may be wider (TA: Escalation's heavier tanks are four and five
  cells across, its experimentals up to thirteen). The lane is not made to their measure, which
  would spread every base over several times the ground: a site is asked besides, last of all and
  of 48 places of a search at most (`TRIES`), whether the building would shut in anything of ours
  (`shuts_nothing_in`: of two places beside it that lead to each other now and would no longer, 40
  cells round it, one leads nowhere and holds neither a unit of ours nor the front of a factory
  that makes one so wide), and of a factory whether all it makes gets away from it (`gets_out`: to
  2,000 places, or where the ground itself has fewer, there and round our start, to half of them,
  followed along lanes and valleys for eight looks of 40 cells each). Units of ours here are those
  that fight or build on the ground, and where these cannot get at the enemy by themselves the
  hovercraft that carry them (they stood in ponds of a few hundred cells, closed by the base's own
  wind generators, extractors and plants, and set out for nowhere): `Ways::of_side`. A yard keeps
  its front clear for such a hovercraft only where no aircraft carries our units (TA: Escalation's
  do so by their scripts, which the computer players do not use), and none makes one that would not
  get away from it (`floats_away`). What stands or is to stand in
  the way besides what the map shows (the factories' yards, the room kept for the advanced factory,
  the free deposits and vents, the sites given out) is noted as each think begins (`note_ground`,
  `plan_site`). A factory for which no such place is found goes on the first that would have done
  but for this: a base is better off with a factory in a corner than with none. Nothing else does:
  a wind generator shut six experimentals in for a quarter of an hour. The ground is read once a
  think, a bit a cell, and what leads to what is found a row at a time, so that a place costs some
  thousands of steps, whatever stands there. On ground that is metal all over
  (`World::metal_world`) the extractors' spots lie a lane apart (`map::find_metal_spots`), and an
  extractor keeps the lane, the factories' ways out and our units' ways like any building
  (`spot_site`), and a better one put in its place our units' ways (`room_for_better`): two cells
  apart they closed the base off, TA's own units with it. `tests/room.rs` (ignored: a report) plays
  long battles and counts the units held up, by type, by size and by what stands in their way.
* Clearing the way (`clear.rs`): a unit whose route stops short of where it was sent though the
  ground leads there (`Unit::path_goal` far from the move's goal), or that has stood stalled on
  its way, has its way searched (`Sim::way_blockers`, `ta_sim`'s `sim/blockers.rs`: an A* back
  from the goal over the static ground, then a search by the ground's own steps through what
  stands there, so the wreckage across a winding pass is found, not the dead end nearest the
  goal). What shuts it is reclaimed by a constructor (it pays its metal), the Commander among them
  when near and safe, and broken up by up to six of the army's guns (not the scouts') when no
  constructor is on it within 20 seconds (a broken wreck leaves a heap, which blocks nothing). The
  searches are rationed (one a look, ways near those searched in the last 30 s skipped, none for
  30 s after one that found nothing). A scenario's waves, which have no constructors, fire on the
  wreckage that shuts their way (`mission.rs`, `Hunter::clearing`), and a route that stopped short
  is looked for again once the ground changes (`CachedPath::short`).
* It knows only what a player in its seat could: what is in its team's sight (`Seen::Visible`: what
  a unit is, its health), where radar shows something (`Seen::Radar`: a contact of a kind not
  known, a threat of an armed unit's worth: `Survey::contacts`), and what it remembers. An enemy
  building seen is remembered (as last seen, finished or not: `enemy_frames`) until its place is in
  sight without it, whatever happened to it out of sight; a tower last seen unfinished counts for
  nothing where their guns are summed up (`opposition`, `defence_at`, `towers_over`, `aa_sites`,
  `dome_guard`), and one not seen for two minutes since (`FRAME_TICKS`) is taken for finished; an
  army seen, three minutes; the
  Commander, until its place is seen without it. Deposits are the enemy's where an extractor of
  theirs was seen (one never looked at is taken as free); missiles go at buildings seen, through
  anti-missile defences seen (each taken as stocked). A player out of the game (as every player is
  told) takes what is remembered of them along: their buildings, army, Commander and deposits
  (`forget_defeated`). Nothing is looked up out of sight. Where the enemy is: the map's start
  positions (`Sim::start_spots`) but its own and its allies', as a player knows them from the lobby
  (`enemy_bases`, not yet seen); a scout (`army::run_scouting`: the factories make a fast unit
  after the first two constructors; a scout plane, or any plane, over water) looks at them nearest
  first. A start with enemy buildings in sight round it is their base (and whose); one looked at
  and found empty is dropped; once every enemy's base is found the others are; an enemy factory far
  from them all is a base found. Waves, the fleet and lifts go for what was seen first, and a start
  not yet looked at only when nothing is known (scouting in force). It is never "dominant" (going
  for the kill) before it has found the enemy.
* Upgrades in place (`upgrade.rs`, `run_upgrades_in_place`): where a factory of ours upgrades into
  a factory of a higher tier (`factory_tier`), the tiers are climbed by upgrading it, the step to a
  tier none of ours has yet alone, on the economy the first advanced factory waits for
  (`builder_task` then builds no factory of the next tier: `climbs_by_upgrading`), the land factory
  first; then the ground factories below the top tier climb to it as the income grows
  (`top_factories_wanted`, the nearest the top first, while power holds); with metal piling up, or
  fewer advanced factories than the economy wants (`adv_factories_wanted`), more of them (toward
  experimentals, first one that upgrades into a factory leading there). Another starts beside those
  under way (three at most) only while what they have left to pay is within 30 seconds of our metal
  income (`FACTORY_UPGRADES_LEFT`). Extractors (from `mex_upgrade_minute`: the persona's, Tech's
  sooner, Rush's later) upgrade into better ones (more `extracts_metal`), the safe ones nearest
  home first, a few at a time as the income allows (another only while those under way have less
  than 45 seconds of it left to pay, `EXTRACTOR_UPGRADES_LEFT`: three of Forged Alliance's costly
  tech 3 extractors at once had starved everything else) and while power holds (the reclaim
  and rebuild of `upgrade_task` leaves those alone). Builders that help factories help one
  upgrading (`factory_to_help`). With no unit of ours that upgrades (TA's games), nothing of it
  runs. Soaks of Forged Alliance's factions against each other (48 games of 30 minutes, Sherwood,
  six seeds, Normal and Hard): of the army finished from minute 20, tech 1 went from 92% to 69%
  (tech 2 2% to 17%, tech 3 6% to 13%) with the climb and `leaves_metal_to_top_tier`, and mobile
  artillery from 39% to 12% of all armed units finished.
* Adjacency (`adjacency.rs`): a power plant whose bonuses reach a factory of ours goes up beside it
  (`plant_beside_factory`, from `plant_task`: the factory nearest the builder first, a site along
  the most of a side, out of the way out and off the ground its upgrades take, the lane round the
  block kept free, `site_beside`), and storage whose bonuses raise what an extractor, plant or
  maker of ours makes beside it (`storage_beside_task`: the best for its price, near home and out of
  danger, where the more it makes pays for it within eight minutes), one at a time. With no unit
  giving a bonus (TA's games), nothing of it runs. Engineering stations are not built.
* Shields (`shields.rs`): `TypeInfo` keeps a type's shield (its hit points, a personal one counted
  in `hp` too), its dome's radius and its upkeep. A shield generator (a building with a dome and no
  gun) goes up by our most valuable factory or defence that no dome of ours covers (`shield_task`,
  after the projects: from the eighth minute on ten metal a second, its upkeep a third of the energy
  income at most, one going up at a time and one for every five minutes of the battle, the widest
  dome within two minutes of metal income, the building's middle within seven eighths of the dome:
  the blasts bursting on it spare what is under it; where a crowded base leaves no room, by the next
  of them). An enemy's dome over a place adds twice its generator's cost to `defence_at`
  (`dome_guard`), tactical missiles leave what an enemy's dome covers alone and long-range guns take
  it at a third of its worth (`under_enemy_dome`); a shield enhancement is armour, taken when rich.
  With no shields in the game (TA's), none of it changes anything.
* Enhancements (`enhance.rs`, `run_enhancements`): the commander, near home and with no enemy
  close, installs an engineering suite once the economy reaches the tech climb's (the next suite
  once a factory of tech 2 stands, or metal piles up; a Tech persona's at once, `tech_eager`), a
  gun upgrade some minutes into the game
  and more armour when rich, one at a time, only into an empty slot or over its prerequisite, when
  it can afford it. Its builders' menus are their own (`Unit::ai_build_options`), the suites' units
  among them. With no unit of ours with enhancements, nothing of it runs.
* Allies (`ally.rs`): players signal their team with `Command::Signal` (a ping with a
  meaning: look, attack, defend, on my way, need metal or energy; the sim keeps the last 32
  for 90 s in `Sim::signals`, the same on every machine, and emits `SimEvent::Signal`). A
  computer ally hears its allies' signals as it thinks: "defend here" goes first among its
  raids to meet (with its whole army in reach, half the strength it would want suffices),
  "attack here" becomes its waves' target for two minutes (and they go sooner), and a call
  for metal or energy is answered with `Command::Share` from what it holds beyond a third of
  its storage. Raiders at an ally's buildings count as threats (half weight), and an ally's
  start and buildings keep the AI off its metal unless nothing else is left. It speaks
  through signals too: raided at its base or buildings with too little at home (worth 300 or
  more, more than four fifths of what is there), it calls "defend here" (once a minute), and a
  wave worth 1,500 calls "attack here" (every two minutes), so computer allies answer each
  other as well as people. Each answer
  (`ta_ai::Answer`: defending, cannot reach, will attack, sent N metal...) is taken by the
  game (`SkirmishAi::take_answers`) and said in the chat in the player's language. The game's
  Alt+click pings, Alt+drag opens the wheel of meanings (`apps/ta_game/src/signals.rs`); with
  no computer ally in a multiplayer game, signals between people stay private chat lines.
  The game shows allies under attack (`SimEvent::UnderAttack` for them too: a notice, F3, a
  ring on the minimap in their colour), resources given (`SimEvent::Shared`), an ally's
  defeat, and, in the modern interface, a card per ally (army worth, Commander's health, an
  alarm while attacked; a click looks there). Computer allies greet the player and say how to
  signal them; a line to allies in single player is answered the same way.
* Team games: `setup::assign_starts` seats allies on neighbouring start spots, the teams
  spread round the map (the spots ordered by angle with integer arithmetic only, so every
  peer deals the same; random starts draw the turn and the teams' order from the seed);
  resigning beside a surviving ally leaves the army to them (`Command::Resign` gives units as
  `Abandon` does, then the rest blows up); a player who keeps watching after a defeat gets
  the team's victory (`Game::watching_team`, "Your team won the battle"); the debrief's table
  adds each team's totals.
* Deposits are the metal features plus, where no feature marks rich metal (metal worlds
  such as Metal Heck, painted patches), the best extractor-sized spots of the metal layer
  (`map::find_metal_spots`); those don't reserve ground, and with storage full the
  builders stop claiming more and spend instead. Deposits on dry land that none of our
  ground constructors can get to (`Deposit::far`: another island) are left to
  constructors that fly or hover (`expanders`: at most one on Easy, two on Normal, three
  on Hard, one per six such deposits), which take them before anything else; with nothing
  to make those, an air plant goes up. An island start that had one extractor at the end
  now takes thirty, and sea maps produce about a fifth more metal.
* `economy.rs`: constructors take extractors (land or underwater, by the deposit), power
  (wind at its average, tides at the map's strength, geothermal vents, fusion later),
  factories, towers, radar, makers and upgrades (an advanced constructor takes the old
  extractor apart, then puts the better one up, only where the better one can stand: a land
  extractor on dry land, one built under water under it; the old one, being taken apart, is no
  unfinished building for the others to finish); factories balance constructors and army.
  Starved of metal with power to spare (`metal_starved`), builders put up makers and reclaim wrecks
  before anything else, then help the factories rather than start projects that would share the
  metal; a project begun keeps two hands meanwhile (`STARVED_HANDS`).
  With the power out and metal in store extractors are switched off, but for those that half the
  income pays for (`run_extractors`: their upkeep is paid before any builder draws, and after a raid
  on the power plants it was all that was made), and after `DARK_TICKS` of it, the metal store over
  half full, a builder leaves what it is at for a power plant. A big or a geothermal plant that the
  income would be more than `BIG_PLANT_ENERGY_MINUTES` paying for (`dear_plant`) is no help then: none
  is begun, and one begun is left for a small one. (The power is out when the store is empty and less
  comes in than is asked for, `Survey::e_wanted`: with nothing in store what is paid is what comes in.
  While the metal is being spent the work goes on, as in an opening.) With power short and the metal
  store over half full, constructors of the first tier put up power before another extractor. An
  upgrade in place, and a unit that costs more than `UNIT_ENERGY` seconds of the energy income (Supreme
  Commander's third tier), waits until the income and the store can pay for it (`UPGRADES_ENERGY`);
  the power for it is put up first (`upgrade_power`). A builder killed on its way to a deposit marks
  it as one that a building was lost at (`at_sites`): the next is not sent after it.
  `army.rs`: raid defence, attack waves on the weakest reachable target (sized against
  the enemy army seen in the last three minutes, `opposition` counting each enemy once),
  reinforcements that join a push in a body, the air wing, the Commander and silos. An
  army far stronger than anything seen (`dominant`) goes for what ends the game:
  factories, the Commander, mined deposits, any building, marking places it found empty.
  With nothing more known of the enemy (`found_empty`: its start looked at and bare) the fastest
  of the idle attackers go out in up to four parties of six (`search_parties`, every two minutes),
  each on a round of eight places at most (`search_rounds`: the deposits out of sight, then the
  middles of a 6×6 grid, the nearest first, none searched in the last eight minutes), and fight
  what they meet; the army goes for what they find. (In a battle that goes on without Commanders
  it used to stand in the loser's empty start to the end.)
  Orders only go where the unit can reach (movement regions).
  The air wing strikes from home in groups (`strike_group`, three against a target with
  no anti-aircraft cover seen: units in sight, and the anti-aircraft buildings seen, where they
  stood, in sight or not) at the enemy's economy, the outskirts before a base's heart
  (whose cover is often unseen): the best building and up to four valuable ones within
  350 px no better covered, in one sortie. Each strike is accounted for when its planes
  are home or gone (worth destroyed against planes lost, older strikes counting half);
  when planes lose more than twice what they destroy, none are built for five minutes.
  Hunting (`hunting`: far stronger and nothing seen of the enemy but a few buildings):
  planes strike in ones and twos, and with nothing known one plane or idle air transport
  goes on such a round; mopping up (`mopping_up`: of the many enemy
  buildings once seen, a quarter or fewer left) also has air plants build bombers before
  more transports. The Commander out of the base (500 px) goes home, its job there left three
  minutes (the wreck, the site), when an armed building of the enemy's in sight reaches it or it is
  hit with no armed unit of theirs in sight about it (a tower or a gun out of sight, bombers): it
  had walked to wrecks under Forged Alliance's point defences and died there. Its fight
  (`run_commander`, `Fight`): at its nano-lathe a unit fires on nothing, so with something armed
  of theirs in reach of its gun it lays its work down and attacks that, the weakest first, and has
  no other job until three seconds after: for ten seconds, and for as long as it, or what stands
  within 400 px of it, is hit (one across a cliff, which none of its shots gets to, does not keep it from
  its work). Its D-gun goes, with the energy for it, at a mobile unit within 120 px, and on Normal
  and Hard at anything armed within five sixths of its reach, as few come closer to fire. Six
  rushes (four to eight K-bots or tanks at two to four and a half minutes, 48 battles each) killed
  it within 90 s in 96 of 288 battles; in 152 without this, and in 119 when units at work still fired.
* Defence against the air (`air.rs`): the threat is the most armed enemy aircraft seen at once
  lately (`air_pressure`: one fewer every 30 s once fewer are in sight), and an enemy air plant
  seen (`air_threat` from then on); heavy (`air_heavy`) from four, or after a raid from the air
  (`air_raids`: our units hurt or buildings lost with armed enemy aircraft in sight over them,
  remembered three minutes). Our cover (`own_aa`: round each anti-aircraft building of ours,
  going up too, three quarters of its reach at aircraft, one for every hundred of its cost) against
  what the enemy's bombers strike (`exposed_to_air`: our buildings as `pick_air_target` weighs
  them, extractors, power and makers three times their cost, factories twice, twice again where
  raided, within 300 px one part, those of 300 or more short of `air_cover_wanted`, one and one
  more for every eight aircraft) says where anti-aircraft goes: towers by the most exposed part not
  planned for this think (`aa_site`), else round the base, as many as `aa_towers_wanted` (a third
  of the aircraft seen, six at most; heavy, two thirds, or one for each exposed part, within what
  the income pays for), the first of them before more of the economy (one builder at a time, a
  third of them under a heavy threat); under a heavy threat one beside an extractor ordered where
  no cover reaches (`aa_beside`, queued after it). Mobile anti-aircraft (`aa_units_wanted`: half
  the aircraft seen; heavy, one for each and two, within a fifth of the army's limit) comes before
  more constructors while short of half of it, a third of it fighters where an air plant of ours
  makes them, and waits at `aa_posts` (the rally point and the three most exposed parts,
  `post_anti_air`); idle fighters patrol between home and the most exposed parts (and keep to it).
  Against the Supreme Commander factions' early bombers (their air plant first, 13-27 tech 1
  bombers in ten minutes) a TA side had put up two or three towers round its base and lost its
  extractors, power and constructors: soaks (Sherwood, 24 seeds each, 10 minutes, Normal and Hard,
  Arm against the UEF and Core against the Seraphim) failed the soak's 8 metal a second at minute
  10 in 31 of 96 games before, 5 after, the Commander lost in 6 and none.
* Unit choice: from a factory whose land units can't all get at the enemy, only those that can
  (when there are any); among them by `TypeInfo::value` (firepower times health per cost, plus
  reach) or, on Hard, by `efficiency` for land units: firepower times health grows with the square
  of the number of units, so per cost^1.5, less for units too slow to keep up. Artillery
  (`TypeInfo::artillery`: a ground unit whose shells or missiles are lobbed 600 px or further),
  rated by its reach, made up whole armies of Forged Alliance's (72-87 a game): it is held to
  `ARTILLERY_SHARE` (30%) of the army on the ground, those under way and queued counted
  (`artillery_full`). Hard also handles its battles (`micro`): badly hurt units fall back to the
  rally point and a builder off factory duty repairs them (free in TA; hurt warships go back off
  the shipyard, where a naval constructor kept for it mends them), and fire is concentrated on the
  enemy in reach whose loss costs the most firepower per point of damage, just enough guns on each
  for a quick kill (by the units given no other order earlier in the think: a retreat, a wave going
  in, a defence keep theirs). In reach by the weapons that would take the order
  (`SkirmishAi::ground_target_range`): those that reach the target where it stands, as the
  simulation has it (`Sim::submerged_at`, `Sim::in_water_at`), and not a second weapon keeping to
  its own targets (`Sim::keeps_to_own_targets`: a Skeeter's missiles on a boat).
* `navy.rs`: when the sea reaches within gun range of an enemy base, a shipyard (put up by a
  builder that has one to build, the Commander first; early if the land army is stranded, first of
  all when there is no room on land), and a second and a third where the war is at sea (the ground
  army can't get across) once the economy feeds them; shipyards build warships and a naval
  constructor or two for underwater deposits. What ships can reach comes from one distance field
  per movement class and sea (`map::Reach`: how far every cell lies from that water), so the fleet
  weighs every enemy building it could shell. It meets enemy ships in our waters; strikes once
  strong enough for the enemy navy seen lately and for whatever drove it back last, at the enemy
  ships, coastal buildings or extractors under water worth the most for the least defence (with
  nothing known, it sails for the enemy's coast to look); ships finished meanwhile join a push that
  is going well; it falls back when outgunned, and gives up for a while a place where it is held
  shooting without wearing anything down (at what it can't hit up a bank).
* `transport.rs`: ground and hover units that can't get from home to the nearest enemy
  start by themselves (`crosses`, per type) are stranded. Factories then make the units
  that do cross (hovercraft, amphibians: an island start puts up a plant for them, and the
  tech plant chosen is one that makes amphibians), and the others only as far as
  transports can carry them; a factory that makes transports goes up. Transports are
  chosen by capacity, speed and cost among those that can carry what is stranded:
  aircraft (they go anywhere), hovercraft and ships only where their class suits (it
  crosses to the enemy, or the sea does) when no air transport is on offer or air lifts
  were shot down lately. A lift picks a target (the enemy building worth the most for the
  least defence, towers and anti-aircraft counted; what ends the game when far stronger;
  with nothing known, an air transport flies over the enemy start for a look first) and a
  landing zone near it that the passengers can fight from, away from anti-aircraft cover
  on the way and at the spot (for a surface transport, a shore it can come close to). It
  goes in waves: the transports pick passengers up together (the most valuable first, or
  the nearest for a hovercraft or ship; one that a hovercraft or a ship could not bring aboard is
  left alone for a minute and a half, `MISSED`), gather, go over together and set their loads down
  around the zone, then come back for more; the units set down over there (where they cannot
  get back by themselves to where they were picked up) fight on, and those set down at home
  again (a lift over with them aboard) are home units again. A lift that loses too many
  transports is called off, and the place avoided for a while.
* Duties (`duty.rs`): the player's own constructors, sent to work with ordinary orders. A
  `DutyOfficer` wraps a `SkirmishAi` made for the local player (Hard's economy: two power plants
  and two extractor upgrades at once, at most ten metal makers) with `helper` set: it goes only
  where the player has explored (`Sim::explored`: unmapped games), and never blows up one of the
  player's buildings for a better one. Each beat (`THINK_TICKS`, the computer players' own) it
  surveys and remembers as they do, and runs the builders on duty and no one else (no factory,
  army, scout, silo or maker switch, no answering allies): `run_builders` is split into the pieces
  both share (`start_builders`: what is in hand; `leave_alone`: the stuck, the fleeing, the ones
  working; `give_task`: a task as orders), so a computer player plays exactly as before (a 10
  minute Hard against Normal ends on the same checksum). A duty is a chain of the economy's task
  functions: **Economy** power when it is short and none is going up, free metal (the Commander
  within 650 px of home, others 2,200), makers and storage, wrecks and rocks when metal is short,
  better extractors for advanced constructors that can reclaim (before free metal that lies
  `UPGRADE_AT_HAND`, 800 px, farther off than the extractor); **Repair** the most damaged
  building or standing unit near the base (movers are not chased, nor are those under fire);
  **Reclaim** wrecks (richest first) then rocks, trees and other features near the base (metal
  four times energy, nothing of a kind the store is full of); **Defence** anti-aircraft once
  planes (or a plant of them) were seen, by the parts of the economy least covered (`air.rs`),
  towers on the approach (2 + minutes / 3, at most 10, only what the economy
  can pay for within a minute) and guard towers at outlying extractors. Repair ends by finishing
  unfinished buildings and heading home, and like the economy leaves a factory it was helping;
  defence helps a busy factory too before it heads home. A helper at a factory (a
  `Guard` among its orders; the simulation puts the repair of the product in front of it) is
  looked at again every `HELPER_LOOK` beats and at once when it is given a duty, so work of its
  duty's own (a hurt building, a power shortage) takes it off the factory; a unit on its way to a
  job, or at it, finishes that first (a duty starts when the unit is free). Each works round its own
  home, not the base at the player's start: the middle of the player's economy buildings within
  1,400 px of the place its duty began at (`Post`: where it stood once through with the orders it
  had, or where a transport set it down), or that place itself with fewer than four of them there.
  `run_duties` puts the home in `SkirmishAi::base`'s place for the unit's turn, so all that is
  measured from the base (free metal, sites, the way home, what is near enough to mend) is measured
  from it. The officer keeps no
  duty of a unit lost, given away or not finished (`DutyOfficer::think`); its state is the
  player's machine's alone, its output ordinary `Command::Order`s, so replays and multiplayer
  need nothing (but that in multiplayer it is not asked again before its orders are back from the
  host and played, `Game::duty_in_flight`: a builder still waiting for its order looks idle, and its
  site refused); a saved game keeps who was on which duty (`DutyOfficer::export`, a few bytes:
  the unit, which of the four duties, the place it works round; `import` checks every unit is still
  ours, finished and able to serve, and starts it fresh, as a new duty). With no one on duty it looks
  at nothing, so what was lost meanwhile is forgotten as the first is put on one (`set`): its places
  are free to build on again. What a player can trust a unit on duty to do (the helper's rules in
  `duty.rs`, `economy.rs` and `lib.rs`, all behind `helper` so a computer player plays as ever):
  it never works two to a hurt unit or a wreck (`Plan::claims`, filled from every builder's
  orders, the player's own too, and as the think hands jobs out); it keeps to ground nearer home than the
  enemy's, the Commander to `COMMANDER_REACH` for wrecks and rocks as for everything else; armed
  buildings once seen stay in the threat grid after they are out of sight (`remember`), and a
  task whose straight way crosses a threat cell is passed over for another (`route_safe`,
  `shun`; the way home too); a builder with armed enemies within `DANGER_RANGE` gets away from
  them and holds back `HOLD_BACK` (`keep_away`; in the base as well; the job it was at is left
  alone for a minute, so that it does not dance at the edge of their guns), and the Commander in that
  case is handed back to the player with a `DutyEvent::Danger` (the game tells the player; it
  was only when the Commander was hit); a constructor that cannot get home (another island, a
  plateau) is not sent there every beat (`go_home`: `unit_reaches` and the `homeless` memory);
  a feature the simulation gives up the reclaim order for after a long walk is remembered as out
  of reach, three minutes, twelve, forty-eight (`feature_strikes`). What it tells the player:
  `DutyOfficer::status` (`DutyStatus`: working, getting away, or idle with an `IdleReason` found
  only for a unit with nothing to do, every two seconds: no free deposit in reach, the economy
  done, an advanced constructor waiting for a metal income, nothing hurt, nothing to reclaim, the
  stores full, the defences done, saving up for a tower, stranded) and `DutyEvent::Idle`, once for
  each duty and reason after a unit has had nothing to do for `IDLE_NOTICE` (twenty seconds), not
  again for that unit until a duty is given anew, and the same duty and reason not again within
  `IDLE_AGAIN` (two minutes) for any unit. Tests: `tests/duty_status.rs` (each reason on real data, the
  notice), `tests/duty.rs` (on
  real data: the economy builds extractors and power, repair mends, reclaim takes wrecks,
  defence puts up towers, a helper at a factory leaves it for work, only units on duty are
  ordered, same commands twice, nothing outside what is explored), `tests/duty_qa.rs` (the
  rules above, a lab not slowed, each duty on both sides, islands and sea; its `Audit` in
  `tests/common` counts orders repeated, two at a job, time under an enemy's guns and the nearest
  approach to the enemy), `tests/duty_explore.rs` (ignored: the by-hand runs that found them) and
  the asset-free ones in `tests.rs`.
* Soak test: `cargo test --release -p ta_ai --test skirmish -- --nocapture` (see the file
  for `TA_TEST_*` options: map, length, difficulty, players, teams, logs, `TA_TEST_UNTIL_DECIDED`, `TA_TEST_COMMANDER`).
  It reports each player's tech tree as used: what it finished of each kind, strategic and tactical
  launches and missiles shot down, the experimentals finished, every five minutes the projects
  under way (how far along, how many at them, the strategic silos' missiles), every ten the army by
  tier, and who won. Ladder:
  `cargo test --release -p ta_ai --test ladder -- --ignored --nocapture` plays one level
  against another (`TA_LADDER_A`, `TA_LADDER_B`) on ten land maps, from both starts and on
  both sides, over every core (`TA_LADDER_MAPS=sea` for ten water and island maps, `all`
  for every map, or a comma-separated list of names); `TA_LADDER_SEEDS=n` plays each game
  under n seeds, the odd ones with B as player 0. A game not decided in
  `TA_LADDER_MINUTES` (25) goes to whoever owns more (Commanders left out: ARM's costs
  6,300 more); it is played to the last unit unless `TA_LADDER_COMMANDER=1` (the skirmish
  default, losing the Commander loses). Undecided games show what the loser keeps; lines
  sum up metal and kills, the warplanes (cost, losses, strikes, kills), what each side owns
  at the end and what its buildings, ground units, ships and aircraft destroyed, and the
  mean points margin with its standard error. Read the margin before the wins: between
  equal AIs, runs of 160 games came out anywhere from 79-81 to 95-65 (margins within
  about 4%). `TA_LADDER_A_TWEAKS=expanders=3,micro=0` (and `_B_`) change one side's
  `Params` (`SkirmishAi::tweak`); `TA_LADDER_GAME=n` plays one game per map,
  `TA_TEST_LOG=1` prints the AIs' debug lines and both armies at the end,
  `TA_LADDER_ORDERS=1` what the ground units are doing. Last runs (320 games each): Hard
  beats Normal 223-97 on land (margin +20%, 15 outright) and 186-134 on the sea maps
  (+3.2% ± 1.4; before island expansion and even turns it did no better than Normal in the
  same seat); Normal beats Easy 80-0. Sea games are economy races: none ends outright in
  25 minutes; given 40 with the Commander rule about a quarter do, mostly after minute 30
  (nukes from minute 18 instead of 24 change nothing). Between equal AIs ARM wins about
  64% of sea games and 42% of land games. `--test transports` checks that lifts carry
  units across (by air, and over three games by hovercraft or ship with air transports
  forbidden).

## Computer players made as mods (`ta_ai_host`, `sdk/`)

* A computer player a mod brings is a WebAssembly component of the contract
  `ta-reborn:computer-player@1.2.0` (`sdk/wit/`): the world `player` imports `battle` (`catalogue`,
  once; `turn`, on its turns; since 1.1 `veterans`, its own units' kills and experience, and `hits`,
  its units hit since its last turn), `queries` (every question `ta_ai_api::Queries` asks, under the
  same names, and since 1.1 `component-row`, a row of the map's regions), `allowances` (`left`: the call's fuel and work, as given and as left), `files` (`paths`,
  `read`: the battle's files under `ai/`), `log`, `debug` (`draw`: marks for its maker) and `voice` (`answer-ally`, `say`: what it says in the battle's chat), and
  exports `init(setup)` (its player and
  options; it may refuse, with a reason) and `think() -> list<command>`. The contract's types are `ta_ai_api`'s, field for field;
  one file of conversions (`sdk/ta-reborn-ai/src/convert.rs`) serves both sides (the kit compiles
  it over wit-bindgen's types, the host `include!`s it over wasmtime's), and `tests/convert.rs`
  sends battles and every command there and back unchanged. A turn's units are sparse (the slots
  in use and the slot count) and its features come whole once, then as they change (185 told in
  ten minutes of the made-up battle). Commands name their player; the host refuses any other.
* The contract's versions (`ta_ai_api::CONTRACT_VERSION`): a later minor version adds functions
  and types (`@since` in the WIT) and changes none, so the game runs modules made for its own
  version and every earlier one of the same major (`validation::computers::runs`; the mod check
  refuses a later one, which may call what the game lacks). wasmtime's linker gives a component's
  imports of `@1.0.0` the host's `@1.2.0`, as semantic versioning has it; `tests/contract.rs`
  plays the example made for 1.0 (`tests/fixtures/example-contract-1.0.wasm`, kept as `ta-tools
  ai build` made it) and the same example made now side by side: the same orders and
  checksums (as the first player, whose turns are the same on both schedules, below). What 1.1 added is told beside 1.0's records, never in them: a unit's kills and
  experience (`ta_ai_api::Unit::kills`, `xp`, `rank()`) come in `battle.veterans` (the player's
  own units alone, as its interface shows ranks: `take_snapshot` leaves the others' at zero), and
  its units hit since its last turn in `battle.hits` (`Snapshot::hits`: the last hit each took,
  its tick, the weapon type, `Unit::last_weapon` in the simulation, set where a hit is recorded
  and left out of its checksum, and the attacker when the player may know it: a unit of its side,
  an enemy's in sight or on its radar, as the player's "under attack" warnings go; those destroyed
  since too, the blow that ended them, from `Sim::lost`, where `remove_dead` keeps a unit's last hit
  two seconds once its slot is empty, read by nothing in the simulation). 1.2 added no call: it
  moved its modules' turns (`ModuleAi::made_for`, the latest version its imports of the contract
  name, `TOGETHER_SINCE`). A module made for 1.2 or later thinks on the half second's first tick
  (`tick % 15 == 0`, `ta_ai::Schedule::Together`), every such module of the battle on the same
  tick, for the game to think side by side (`game/ahead.rs`, below); one made for 1.0 or 1.1
  keeps the turn of its own it had, the players' turns spread over the half second as the game's
  own are (`Schedule::Staggered`, `SkirmishAi::turn`). The host decides a module's turns
  (`ModuleAi::due`) and calls it on them alone; the starter kit's `SkirmishAi::think_on` used to
  check the turn itself, as the game's own (staggered), which would have silenced every module of
  it but the first player's on the shared tick: it no longer does (`SkirmishAi::think`, and
  `think_when` with a schedule, check before), and a module of 1.1 keeps its own check, on its
  own turns. The game's own computer players, and one standing in for a stopped module, keep
  their staggered turns. A new version of the contract bumps `ta_net::PROTOCOL`: an older game
  would not play a module made for it as this one does, out of step with the others (one calling
  what the older game lacks fails to start, the game's own playing in its place; one made for 1.2
  would think on its old turns).
* The kit (`sdk/`, MIT OR Apache-2.0, `sdk/README.md`): `ta-reborn-ai` builds a `ta_ai_api::Battle`
  from the imports (the catalogue kept, the queries answered by the game) behind a
  `ComputerPlayer` trait; `examples/simple`; `starter`, the game's own computer player (`ta_ai`
  without `native`, GPL) as a module, its options the difficulty and persona. `tests/parity.rs`
  plays it against the game's own on a module's turns (`think_when(sim, Schedule::Together)`):
  the same commands every think and the same battle tick for tick. `ta42` (GPL) is the starter
  kit taken further (`ta42/brain`, its `README.md`), built into the mod that comes with the game
  (`ta-tools ai build sdk/ta42 --mod assets/mods/ta42`); `tests/ta42.rs` holds the module shipped
  to its sources (their digest, and the same battle as the module built from them now) and plays
  it in every style, the same twice.
* The host (`ta_ai_host`): wasmtime 48 (the LTS release that builds with Rust 1.95), Cranelift by
  default, Pulley (its interpreter) with `TA_AI_PULLEY=1` or where Cranelift cannot compile.
  Everything that could differ between computers is off or fixed: fuel counts instructions, NaNs
  made canonical, no relaxed SIMD (SIMD itself is on: its whole-number operations are exact alike
  everywhere, Pulley's too; TA42 AI sweeps its distance fields sixteen cells at a time with it), no
  threads, no 64-bit memories; WebAssembly's stack at most
  2 MiB of the thread's (the game's main thread has 16 MiB on Windows, 8 on Linux and macOS, and
  its computer players think on threads of 32; tests run modules on threads of 32;
  `ta-tools soak` on one of 16), its depth counted as below. `Engine`
  refuses a module past `MODULE_MAX` (64 MiB, the mod check's `ComputerPlayer::MODULE_MAX`), counts
  a component's frames and compiles it once for the same bytes, keeping the last 8 in memory and,
  in the game, on disk (`compiled`: `<config>/cache/computer-players`, a file a module under the
  SHA-256 of its counted bytes and wasmtime's compatibility hash, the artifact after its own
  SHA-256, checked before `Component::deserialize`; the 16 last used kept; the starter kit loads
  in about 33 ms where Cranelift takes 360); `ModuleAi` is one player's instance, its
  `Store` holding the `Host` the imports reach: on each turn (`SkirmishAi::turn`'s, as the
  game's own) it takes the battle through `ta_ai::native::Window` with the player's eyes and
  answers the queries through `SimQueries`, as the game's own computer players are answered, so
  a module sees no more than they do.
* Allowances, per call: fuel (`THINK_FUEL` 10^9 a think, `INIT_FUEL` four times that for the
  start) and the game's work (`THINK_WORK` 4x10^7 units of about a cell looked at, `INIT_WORK`
  four times), each about four times the starter kit's heaviest when they were set (227,957,610
  fuel and 9,789,839 work: four hard computer players at 29.6 minutes on Red River; 45,837,789 and
  6,300,781 on Metal Heck; its heaviest start 10,748,244 and 1,007,364; `tests/parity.rs`,
  `the_heaviest_thinks`, which also reports the longest think of each). Since the kit keeps what
  occupies a cell for the rest of a call (`sdk/ta-reborn-ai`'s `queries::new_call`: the game's own
  computer player asks of the same cells some 400,000 times in that think) and `Fx` works in 64
  bits where the exact result fits (i128 is done in software routines on wasm32), it is 127,941,763
  and 2,814,383 on Red River, 47,196,258 and 4,546,045 on Metal Heck, its longest think there 12 ms
  (34 before; the game's own 4.8). The kit keeps the ground's regions for the battle too, a row of
  the map at a time as first asked (`component-row`, charged a call and a unit a cell; the
  battle's regions are worked out from the ground as it loads and never change, so a module
  mapping the ground in zones, as TA42AI does, asks for each row once where it would call
  `component` for each cell, on Red River more than a million times), and answers a cell off the
  map through `component`, so its answers are always the game's; a movement class the battle has
  no regions for (the game makes them all as it loads) has none all battle, every cell 0, asked
  once. `World::component_row` (`Queries::component_row`, by default a call a cell) hands a kept
  row over whole: a sweep of every cell read cell by cell through `component` was most of a
  think's allowance on a map of 1024 by 1024 cells (Supreme Commander's The Great Void, imported),
  each call a few hundred instructions of the module's own; by rows, a hundredth of it. Each
  import is charged before it works: a call, plus the cells a
  search may look at (a ring search to radius r, clamped to the map's reach, (2r + 1)²: the
  simulation's ring searches look at each ring's edge alone, `ta_sim::world::ring`), the ground a
  clear shot looks at (a look every 16 px of the way for each of the unit's weapons,
  `SimQueries::clear_shot_work`; nothing past the call where it may not ask), or the answer's
  length. A way's blockers are the exception, charged what their searches look at as
  they look (`Sim::way_blockers_within`, which stops where the allowance ends, its answer
  otherwise the same). Cells and places further than 2^13 cells off are taken at that distance
  (no overflow, no answer changes). Memory 512 MiB all told, however many memories, and 2^20
  table entries (`Host` is the store's `ResourceLimiter`; at most 4 instances, 4 memories and 16
  tables), counted in the module's own pages as it declares and grows them, the same on every
  computer; a think's commands at most 4,096 naming 65,536 units, their unit types and features
  ones the battle has; 16 MiB handed over a call (wasmtime's hostcall fuel); 64 log lines a call,
  1,024 bytes each, written after it under the target `ta_ai_module`. `allowances.left` reads the
  store's fuel, so it is linked by hand (`link`: wasmtime's generated linking gives a host function
  its data alone), charged as a call; fuel left is the same everywhere because wasmtime saves it
  before every call, on Cranelift and Pulley alike.
* What a module reads besides the battle: the map's keys (`Sim::map_keys`, made as the battle
  starts from `MapInfo::keys` and the chosen schema's `MapSchema::keys`, the keys in lower case,
  in file order, read by nothing in the simulation; `ta_ai_api::MapKeys` in the catalogue, its
  `get` the schema's before the header's) and the battle's files under `ai/` (`AiFiles`: listed
  as the battle starts with their sizes, `mod_ai::ai_files` over the game's VFS, all read as the
  battle's first module starts (`AiFiles::read_all`, never during a think: a read failing on one
  computer mid-battle would set it apart; up to `files::MAX_KEPT`, 64 MiB (two modules' 32), in path order, those
  past it `missing` on every computer alike) and kept for the battle, shared by its modules; a path is taken in
  lower case with `/`, under `ai/` with no empty, `.` or `..` part (`files::under_ai`); a read is
  charged a call and a unit for every 16 bytes of the path and of the file; past 16 MiB a file is
  `too-large`, as a call carries no more; a module reads 32 MiB in a battle at most, each file
  counted once (`files::Reading`; past it `too-much`, decided on the listed size, nothing read),
  so what the game keeps for the modules outside their memories is bounded; a file whose bytes no
  longer match its listed size reads as `missing`). Every computer of a multiplayer battle has the same: `Compatibility::load`'s
  hash covers `ai/`, and a record's mods their files. The game's own computer players are given
  neither (`Queries`' defaults: no files).
* **Mods of computer players alone count only where seated** (`ta_vfs::mods::counts_only_where_seated`:
  a mod bringing computer players and nothing else of a battle's, its `ai/` files only its named
  modules and `ai/<its id>/`). Such a mod is left out of everything every battle goes by: the
  data hash (`Compatibility::load_leaving_out`, through the VFS's reads "without" those layers,
  `Vfs::list_without`/`read_without`/`origin_without`, which fall back on the file a kept layer
  had under it, so a left-out layer is as if never mounted), the network's
  (`InPlay::network_hash` skips it), a record's list of mods (`InPlay::record_for` names it only
  when the battle seats one of its computer players) and the records' mod check
  (`ModCheck::knowing_what_counts_only_where_seated`, the game's `Verdict::of` and the launcher's
  `battles::mod_check`). A battle that seats one mixes its digest into the record's data hash
  (`InPlay::seated_digest`), and its `ai/` files lie beneath the counted layers' (`BattleAiFiles`:
  those seated in id order, never over a counted file, so every computer reads the same whatever
  each has turned on). The lobby asks each person for their copies (`Msg::ComputerPlayers`, sent
  after `Msg::Maps` on the welcome: each mod of computer players alone they have, by its
  `InPlay` digest) and shows per seat who lacks the seated ones or has another version
  (`Lobby::computer_mods`, `MapStatus` by person); the battle starts once everyone has them
  (`Lobby::everyone_has_the_computer_players`), and a player coming back mid-battle is checked
  too (`Session::with_computer_mods`, `Refusal::ComputerPlayer`), as for the map.
* **Mods that come with the game** (`ta_vfs::mods::bundled_dir`: `assets/mods` in the program's
  folder, the macOS bundle's Resources, or a development tree's; `TA_REBORN_BUNDLED_MODS`
  overrides it) are the first of `standard_folders` (`BUNDLED_FOLDER_LABEL`), so their copy wins.
  `ta_config::Mods::adopt` turns each on once per profile (`Mods::offered` remembers it), in the
  launcher's start and profile switch and the game's start; the launcher neither updates nor
  removes them (`ModList::in_game_folder`, `not_updated_here`, `not_removed_here`). The
  packages carry them as part of `assets` (the installer replaces `assets` on an update).
* Fuel is counted the same on every computer from `init` on: instantiating lays the module's
  data into memory a page at a time, and the pages are the compiler's (4 KiB on x86-64, 16 on
  Apple's processors, 64 for Pulley), so instantiating has an allowance of its own and `init`
  starts from a full one. No code of a module runs before `init`: a component whose core module
  has a start function is refused as it loads (`stack::NO_START`, and the mod check's
  `Problem::Start`), so nothing sees that fuel or could run out of it on one computer alone. `tests/sandbox.rs` plays a module and the example on Cranelift and
  Pulley side by side: the same commands, fuel and work left at every think, the same checksums.
* The stack (`stack`): a frame's size is its compiler's, so a module nesting its calls as deep as
  wasmtime lets it would stop at another call on another computer. Before compiling, every core
  module of the component is written again (wasm-encoder's re-encoder): each function that calls
  others (or a leaf of more than 256 slots) adds its frame at the most a compiler lays one out (a
  16-byte slot for each parameter, local and value its operand stack holds at its highest, by the
  validator's count, and 16 slots for the frame itself) to a global of its instance as it starts,
  in a block of the function's results whose end, and every `return` and tail call, takes it off
  again; past 24,576 slots (three quarters of the 2 MiB, divided among a store's 4 instances), it
  calls a function of its own, named `ta-reborn: past the stack allowance`, that traps:
  `Failure::TooDeep`, the same call on every computer, told by the innermost frame's name. The
  starter kit nests 819 slots at the most on the made-up battle (`the_starters_stack`,
  `--ignored`); the counting costs it about 5 to 10% more fuel.
* Failing (`Failure`): a panic (its message reaches the log), running out of fuel or work, memory
  past the limit, calls nested past the stack allowance, a type, weapon, feature definition or
  weapon slot past the battle's lists, an order for another player or too many: the module is
  stopped for good at that tick, its `Store` dropped with its memories and instances
  (`ModuleAi::stop`: what the game still asks of it kept, its figures, last marks and words), and
  `Computer::Module` puts the game's own computer player in its place, thinking from its next
  turn, the same on every computer, at the seat's difficulty (`stand_in_difficulty`: the module's
  option `difficulty`, when it is chosen `easy`, `normal` or `hard`; normal otherwise). A module
  that cannot start, or whose mod is not in play (`Failure::Missing`), leaves the game's own in its
  place from the start.
* Parity: the starter kit plays as the game's own, command for command and checksum for checksum
  (`tests/parity.rs`): on the made-up battle (its checksum after ten minutes is held, so every
  computer must come to it: a change to the simulation or the computer players changes it, and the
  test prints the new one), and (`--ignored`) on Mossvale, Coast To Coast, Shore to Shore,
  Gasplant Plain, and Metal Heck and Red River with four hard players for half an hour (14,400
  thinks each). A think costs the module about five times the game's own with Cranelift (0.1 ms
  against 0.5 on those) and 53 to 67 times with Pulley (0.1 against 5 to 6): the turn's snapshot
  crosses into the module and its questions out of it, and Pulley interprets every instruction
  the counting of frames adds. The starter kit (1.2 MB) compiles in about 0.33 s (0.38 with
  Pulley; its frames counted first, about 30 ms of it) and starts in a millisecond
  (`the_starters_compile_and_start_times`, `--ignored`); wasmtime and the counting add about
  13.5 MiB to the game's executable.
* In the game: a mod names its computer players in its `mod.toml` (`[[computer_player]]`:
  `ta_vfs::mods::ComputerPlayer`, its id, name, description, module under `ai/` and options, each
  with its choices; `complete()` is what the game offers, `settle` what a seat's choices come to).
  `apps/ta_game/src/mod_ai.rs` lists those of the mods on (`offered`), words them and their
  options for the seats, and starts their modules as a battle starts (`start`: the module read
  from its mod's own layer, `Computer::module`); a seat is `setup::Controller::ModAi(ModComputer)`
  (the mod's and the player's ids, its name, the choices made, its bonus), on the wire
  `SlotKind::ModAi` (`ta_net::PROTOCOL` 148, its texts held to 256 bytes and 8 options), in records
  from `RECORD_VERSION` 50. Every computer of a battle starts the same modules from the same mods
  (the lobby's data hash covers `ai/`), and so stops them at the same think; the game says which
  stopped, and why, to every player (`Game::tell_stopped_computers`). A saved game starts them
  again and plays the battle over to where it was saved; a replay keeps their orders and runs
  none. The skirmish page and the lobby offer them after the game's own levels (`menu.rs`'s
  `SlotKind::ModAi`, `lobby/page.rs`); QUICK BATTLE, the campaign, scenarios, Conquest and the
  duty officer keep the game's own. The mod check reads their modules as the engine would
  (`ta_data::validation::computers`, wasmparser with the engine's features: a component,
  importing the contract's interfaces of its version alone, exporting `init` and `think`;
  `the_mod_check_reads_the_kits_modules_as_the_game_runs_them` holds it to the engine on the
  kit's modules). `ta-tools ai new` writes a project (the kit's crates, its lock file and its
  example or starter kit, built into `ta-tools` by `apps/ta_tools/build.rs`, with manifests that
  stand alone), `ai build` builds and componentizes it into its mod, and `soak --ai` plays a mod's
  computer player in its sandbox through `ta_ai::soak::Thinker`, twice, comparing checksums (with
  `--details`, where its thinks' time went: `ModuleAi::time_imports` times each import's answer and
  the battle's snapshot inside the host's own functions (`imports.rs`'s `timed!`, and `link`'s
  `allowances.left`), wasmtime having no call hook built in; what is left is the module's own, and the answers' passage into its
  memory; `--starts 2,0` names the players' start positions).
  A developer's switch also runs any module: `TA_AI_MODULE=<component.wasm>[:k=v,k=v]`
  (`TA_AI_MODULE_PLAYERS=1,2`), `apps/ta_game/src/game/computers.rs`. `Game.ais` holds
  `ta_ai_host::Computer`s (the game's own, or a module with its stand-in), which every loop that
  thinks (live, fast-forward, catch-up) asks alike; a replay that keeps every order
  (`full_commands`) runs no module (`Game::leave_modules_out`): their orders are in it. The
  battle's copies (highlights, the benchmark's, the replay scan's) copy the game's own computer
  players only: a module cannot be copied.
* Marks for a module's maker (`debug.draw`, `ta_ai_api::Mark`: a point, a line, a circle or a
  label, and a colour): the kit gathers a call's marks (`Battle::mark`) and hands them over once
  as it ends; the host keeps the last call's, at most `MARKS_MAX` (1,024), a label's first
  `LABEL_MAX` (64) bytes, cut where a character ends, charged a call, a unit a mark and a unit for
  every 16 bytes of words (`ModuleAi::marks`, `Computer::marks`: none from a stopped module). They
  change nothing in the battle. The game shows them only with `TA_AI_DEBUG=1`
  (`mod_ai::debugging`; `hud/ai_marks.rs`): over the battlefield (lines and circles laid on the
  ground, `ground_line::segment` and `circle`), on the minimap (no words), and in the view's
  corner a line for each module (its thinks, its last think's share of its fuel and work
  allowances, `ModuleAi::allowance`, its memory and marks, or why it stopped), for every module
  alone, and in a multiplayer battle for those whose armies the interface shows the player
  (`Game::debugged`, `may_inspect`). A battle played with the switch counts for no career
  (`profile_progress::ordinary_run`).
* A module's voice (`voice.answer-ally`, `voice.say`; `ta_ai_api::voice`: `Answer`, moved there
  from `ta_ai`, `Line`, `Audience`, `Blank`): the host keeps what it says until the game takes it
  (`ModuleAi::take_answers`, `take_lines`; `Computer::take_answers` adds the stand-in's), at most
  `SAID_A_CALL` (4) things a call and `SAID_A_MINUTE` (12) a minute of battle, counted in ticks
  (`ta_ai_host::voice`), the rest counted (`not_heard`), a line's key and blanks' names held to
  `voice::is_key`; a unit type or a player the battle has not stops it (`Trouble::NoSuch`). The
  game hears them in `Game::hear_answers` as it hears its own computer players' answers: who hears
  a line is `mod_ai::hears` (said to one ally, its allies or everyone; enemies' lines to everyone
  as the ENEMY TRANSMISSIONS setting says, `Game::enemy_transmissions`), its words the voice's
  (`mod_ai::Voice`, from the manifest's `[computer_player.lines]`; with the switch, the manifest
  of the mod the module is in) through `td`, its blanks filled (`mod_ai::fill`, cut at
  `ComputerPlayer::LINE_MAX`). A replay, a catch-up and a fast-forward hear none of it
  (`forget_what_was_said`). `follows_signals` decides whether the game greets allies and hints
  for it (`Game::follows_signals`), and lines of its own keep TA Reborn's enemy personas from
  speaking for it (`Game::speaks_for_itself`, `meet_the_enemy`). Nothing said crosses the network
  or changes the battle.
* Tests: `cargo test -p ta_ai_host` (they build the kit for `wasm32-unknown-unknown` into
  `target/ai-modules`, skipped where the target is not installed unless
  `TA_AI_MODULES_REQUIRED=1`, as CI sets it); `cargo test --release -p ta_ai_host --test parity
  -- --ignored --nocapture` on the installed game (`TA_PARITY_MAPS=a,b`).

## Client (`apps/ta_game`)

The intro (`intro.rs` plays the Smacker movies) is shown in a room when the setting is on: a
bedroom modelled for TA Reborn (`ta_render::room`, see the renderer's notes).
`intro_room.rs` reads the model, paints its pictures from the install's bitmaps, unit
pictures and fonts on a worker thread (`intro_room_art.rs`: posters (the game's own from the
install's art, a film's, a sunset's and a band's drawn in code, original), the game's boxes and
spines, the calendar, the manual, a CD's insert, a sticky note, the turbo and clock displays,
the keys' legends laid out as the model's `anchor.keys` says, a battle planned in pen on a
print of Coast To Coast (`ta_render::map_preview` of the install's map, its starts ringed and
crossed), the computer's case badge with TA Reborn's emblem), and paces it: dark, the camera
coming in to the seat from a step back as the tube warms up from a line and degausses
(`ARRIVE`), the movies, on the interface's clock, so that a capture films them at their pace
(`MoviePlayer::update`; the last, the main intro, watched from closer:
`IntroRoom::focus_on_tube`), the lean-in until the glass fills the view; the mouse pulls the
view a little. It drives the room's lamps (`RoomFrame::glows`: the
computer's, the drive's as the movie streams, the modem's data, the displays), the moon behind
passing clouds, the lava lamp's breathing, and hands the renderer the movie's frames and their
3×3 regional colours (`RoomFrame::glow`). (`TA_ROOM_MODEL=<file.glb>` plays another model in
place of the shipped one: `tools/room/build.py --no-bake` writes one in a minute.)
The room is dressed for the season of the launcher's setting (`intro_room::season`, through
`ta_ui::seasonal::on`, so the seasonal effects off, or a theme the player chose, count):
Christmas through December, New Year on 31 December and 1 January, the ordinary room the rest of
the year and at Halloween.
`TA_ROOM_SEASON=normal|christmas|newyear` overrides it, for captures and tests, and
`tools/room/build.py --preview <dir> --season <name>` renders one in Blender. `IntroRoom::festive`
drives the season's lights and their twinkling and the fireworks' timetable (`fireworks`: four
launchers, a burst every few seconds each, and the light each throws in at the window, none of it
with reduced flashes); the painted art has the season's calendar (December, January) and banner.

`game.rs` owns the sim, local input → commands, the fixed-step loop, AI players and
events → `effects.rs` and `audio.rs` (for films, `TA_SOUND_LOG` mixes the audio offline on the
frames' clock and writes down what plays as the camera hears it, from the engine's record of
what it tells the mixer: `sound_log.rs`, `ta_audio::playlog`). While the player's ears are inside
a unit (`Perspective::inside`), the mixer brings the world's sounds and the wind close
(`ta_audio`'s `dsp::Hull`: lows and highs lifted) before they join the effects, each placed one first
given its own `dsp::Tone`: by its distance the air takes its highs and nearness adds body, and the
unit's own gun (`PlayParams::own`, weighed by its damage) has the most body, in its bang only: it
rings out about as loud as from outside (`Tone::ring`);
the interface, voices and music go round it. Orders the player gives wait for
their tick (single player the next one, multiplayer the host's bundle), and while the battle is
paused that is a while: so meanwhile `Game::sim` shows them given (`Game::show_orders_ahead`: the
game itself held aside, and a copy of it in its place with them applied by `Sim::preview`, every
order given afterwards given to the copy too; what tells units only, `shown_ahead`). Everything the
interface draws and goes by reads the copy (routes, plans, queues, switches; a second building
queued after the first), and the game is put back before anything goes on (`Game::settle`: a tick,
a copy of it taken, another put in its place), so replays, saves and every machine have the orders
at their tick as before; in multiplayer those on their way (`Game::in_flight`, dropped as they come
back in a bundle) are shown until they do. The computer players' turns are thought ahead
(`game/ahead.rs`): a turn reads the battle as the tick before it left it, so once a frame's ticks
are done, those whose turn falls on the next tick think on the computer players' threads (a pool
of the computer's cores but one, at most 8, `TA_AI_THREADS=<n>` that many, with 32 MiB stacks)
from the battle as it really stands (`Game::held` while orders show ahead) while the frame draws,
and their orders wait for their tick (`Computers::think`, which waits for them if they are still
thinking). The turns that fall on one tick are thought side by side there, on the tick or ahead
(`orders`): those of the mods' computer players made for contract 1.2 or later, all on the half
second's first tick, with the game's own first player's; each reads the battle alone and changes
nothing but itself, so they decide as one after another would (`turns_thought_side_by_side_decide_as_one_after_another`,
four of the game's own on that schedule on four threads and on none), and at raised speeds,
where a frame's later ticks think on their tick, the battle waits for the longest turn rather
than for them all (`TA_AI_THREADS=1` thinks them one after another, to compare). `Game::sim` is an `Arc` they share: whatever changes the battle
goes through `Game::sim_mut`, which waits for them first, and whatever reaches the computer
players goes through `Computers` (`get_mut`, `copy`, `restore` wait too). They decide what they
would have on the tick, from the same battle and the same state of their own, so a battle plays
the same either way, frames early or late (`game::ahead::tests`: checksums every second, turns on
their ticks against turns thought ahead at the end of frames of 0 to 3 ticks, the game's own and a
module; `TA_TEST_MAP`, `TA_TEST_PLAYERS`, `TA_TEST_MINUTES` for a longer battle); a copy of the
battle (the highlights', the benchmark's, a replay's scan) takes their orders thought ahead with
it (`AiCopy`). What changes the battle between ticks outside the players' orders (a demo's or a
staged scene's events, the tutorial's) reaches them on their next turn. `TA_THINK_AHEAD=0` thinks
every turn on its tick, as `TA_AI_DEBUG` does (the frame draws their marks).

The next tick itself is stepped ahead as well (`game/next_tick.rs`), on threads of its own while the
frame draws (a pool of three quarters of those the computer runs at once, 16 at most,
`TA_STEP_THREADS=<n>` that many). One of them copies the battle, lets go of it, and steps the copy,
its larger passes shared with the others, with the orders known for the tick: the players' (a
replay's; a multiplayer bundle's as far as it has come, `Session::coming`; those given so far) and
the computer players' as they think them. When the tick comes and its orders are just those, the
copy takes the battle's place, and the battle left behind is the memory the next copy is made in.
When they are not (an order given since, the duty officer's), the battle is stepped then and there,
as it always was; an order that comes early enough has the step begun again with it. Whatever
changes the battle between its ticks waits until it is copied and makes the step unwanted
(`Game::sim_mut`): a scene or a lesson does so only as something is due. And nothing kept from one
frame to the next may know a part of the battle by its place in memory: that is another after every
tick (the minimap's fog did, and was made anew at each). So a battle plays the same either way, and
no version changes with it (`next_tick::tests`: a battle played with frames of three rhythms, orders
known, late or never coming and changes from outside, against the same one stepped on its ticks,
every checksum and every event; `TA_STEP_AHEAD=check` steps each tick both ways as the game plays,
and stops it if they differ). A frame has one tick stepped ahead for it. Where it owes another and
ticks are dear, that one is left to the next frame, if a frame a tick keeps up and the battle is not
two ticks behind its clock (`may_wait`; films run every tick in the picture it belongs to):
otherwise one long frame made the next as long. Where the frames wait for the steps about as long as
the ticks take for two seconds on end, as in a battle of 20,000 units on four processors, the ticks
are stepped in their frames for five seconds, then it is tried again, after a pause twice as long
each time it comes to the same, up to 40 seconds (`Worth`; found out anew at another game speed).
(Two seconds, as one step that comes late makes up to a dozen after it late too.) On a computer of
two processors nothing is stepped ahead (`pays_on`): battles of thousands ran a fifth slower for it,
on three and more a third faster. `TA_STEP_AHEAD=0` steps every tick when it comes, to compare, `=1`
ahead whatever the computer. What a tick takes is then no longer what a frame spends on it:
`last_tick_ms` and the benchmark's `tick_ms` are the tick's own work, on whichever thread,
`Game::frame_held_ms` and the benchmark's `held_ms` the frame's time, which the battle's clock and
`Stats::pace` go by.

**How a frame's work is shared.** What a frame does for every unit, model or picture in view is little
work each time, some 20 to 500 microseconds, a dozen or more times over. Rayon's threads sleep between
two such passes, and waking them costs the thread that asks 90 microseconds with 16 of them and 175
with 32, however little there is to do. So these passes go to a crew (`ta_crew::crew`): threads (half
as many as the computer runs at once, 7 at most) that stay awake for 0.2 ms after a pass, looking for
the next, while the asking thread works along with whoever is awake. A pass then costs
some three microseconds, 17 where they had gone to rest. `Crew::each` does each piece of a pass once;
`map`, `pick`, `parts_mut` and `fill` put what comes of it in the order it was asked for, so that a
frame is the same on any number of cores. `many.rs` has the passes over all of a battle's units with
it: the lamps by night, the icons, what leaves a trail, what is to be heard, what the pointer is on.
A pass over few is done on the spot and wakes nobody. Long work (loading a map or a mod) stays
rayon's. `TA_CREW=<threads>[,<microseconds awake>]` makes it another crew, `0` none, to compare.

The benchmark's scenes show the whole map and no interface. What a frame costs with the fog of war and
the interface as well is timed in a battle: `--demo swarm` (`TA_SWARM=2500`, units a side), every frame's
milliseconds in `TA_FRAME_LOG=<file.csv>`, beside the last released version's.

**The heap** (`ta_heap`, the game's `#[global_allocator]`) is the system's, but that blocks of 16 KB to
32 MB given back lie on a shelf for the next that asks for one as large. A frame makes its lists anew
and lets them go; the system takes each big one back at once and gives out another, whose pages must be
cleared and found again as they are written to. What nobody has needed for a second goes back to the
system, never more than 256 MB is kept, and a computer whose memory is full gets all of it back before
anything is refused. `TA_KEEP_BLOCKS=0` keeps nothing, to compare.

The viewer's fog of war hides enemy units, projectiles
and effects outside sight (but for the blasts over explored ground, in black and white); radar contacts show as blips, and
the enemy structures seen before stand where they were as ghosts (`fog.rs`). `scene.rs` interpolates poses
and the scripts' piece states between ticks and poses only units inside the view (its
visuals kept by unit slot, followed after a tick and posed by the crew in big battles). What
stands on the ground is drawn on the drawn ground (the drawn heights taken once for the whole
pass, `terrain::drawn_field`), vehicles tilted with it as the simulation tilts them with its
own (over a pad's bank they ride the bank); buildings on land stand at their base, on the pads
they lay (`scene::ground_pad`, laid as each is first seen). On top of
the simulation's pose it adds motion for the eye (`Motion`: springs on pitch and roll
chasing the terrain's tilt and the leans of speeding up, braking and turning, per `Body`
kind; the swell and hover bob; submarines drawn as deep as they run (`UnitType::waterline`) and
ships a little in the water (their draft), whole models tinted
as under water by `FLAG_SUBMERGED`). Jolts rock every unit but a building on a lively spring
of their own (`Jolt`, `Scene::jolt`, fed each tick's events after `after_tick`): a gun's
`WeaponFired` kicks its unit back from where it fired, as hard as the shot's damage over the
unit's health (its weight: a Krogoth shrugs off what rocks a Stumpy), shells most, plasma less,
missiles a little, lasers and bombs not at all; a big `Explosion` (a wide area and heavy damage,
the tick's biggest few) shoves the units drawn lately round it away from it, the nearer the
harder. Aircraft in flight ride both out. Walkers step with the ground they cover (`scene/walk.rs`; turning on the spot they step round,
as far as their feet are carried round;
TA's strides cover a fraction of it and its poses hold from keyframe to keyframe, which read
as gliding up close): each walking type's gait is read once, the first time one is drawn, from
its own script run in a sandbox at millisecond steps (`Create`, then `StartMoving`; every
change to a piece recorded in exact time, turns at a speed reckoned from the target and speed
read back from a copy run on; the cycle where the changes repeat), less the channels anything
that aims or fires moves, and a second gait recorded aiming where the script walks otherwise
then (`walklegs`). Its stride is measured on the model: the planted foot is the fastest-going
back of the feet down at the ground, and the cycle is laid out in a table of poses by the
ground that foot covers. A walker big enough on screen is posed from the table by the distance
it covers (blending in as it sets off, out as it stops, at most twice its script's pace or
three cycles a second); the simulation's pieces are untouched. `TA_WALK_SYNC=0` turns it off.
Guns that point themselves kick back as far as they run clear (`scene/recoil.rs`). TA's fire
scripts slide a gun back in the frame of the piece it hangs from, level whatever the gun's own
pitch. Most guns hang from a sleeve their aim pitches or a turret it turns, and so kick back along
themselves; a gun its aim turns itself kicks back out of line with itself, and TA's camera above
never showed what that does: the Core Raider's barrel, pitched up inside a sleeve no script turns,
came up through the sleeve's top as it fired; the Triton's through its turret's. Such a gun (a
piece the fire functions move that the aim functions turn themselves, turned 8 degrees or more out
of its kick's line) is drawn kicked back only as far as it crosses no face, as drawn, of what it is
mounted in (the pieces held fast to the one it hangs from, up to the first a script turns) that it
was clear of where the kick started: faces it backs into head on (within 60 degrees) aside, and
those it was clearly through, its way in (a graze may stay where it was). Along the script's line
while that runs clear for the whole kick, else along the gun as it points if that runs clear
further. Reckoned once for all the units of a type, per whole degree of the gun's own turns, and
only for units big enough on screen; the simulation's pieces are untouched (a shell leaves the
muzzle before the kick). `TA_RECOIL_ROOM=0` turns it off; `cargo test --release -p ta_game
recoil_room_report -- --ignored --nocapture` lists those guns' kicks as drawn, and the animation
scan's `recoil_scan` what every unit's recoils pass through as the scripts move them.
Buildings play their models' clips for their work (`scene/work.rs`; a model's `active`, `open` and
`upgrade` clips, `ta_formats::anims`: the Supreme Commander buildings' own): `Scene::after_tick`
notes each such unit's work at each tick (`work::works`: `Sim::working`, not upgrading, and a
factory or a builder building) and how far its upgrade in place has come
(`Sim::self_work_progress`); posing it, the loop goes on at its pace (easing to a stop as the unit
stops working, held there), the opening forward or back, the upgrade at its share done between the
ticks, the loop and the upgrade fading in and out as an upgrade starts or is called off, each clip
added to the script's states (after the walk, before the recoil). The simulation's pieces are
untouched.
Big walkers stand level (`ta_sim::defs::big_walker`: a kbot, a Commander or a spider 60 px tall
or more; the simulation tilts them no more than `Upright=1` units, so their guns fire from where
they are drawn): those that were not upright (the mods' giants: TA: Enhanced's SpiderBot and
XBot Fury, TA: Escalation's Juggernaut, Total Mayhem's Wolf...) have their feet brought to the
ground as drawn (`scene/footing.rs`): each foot, a piece whose faces come down to the ground at
rest, goes up or down by how far the ground under it lies from the ground under the walker's
middle, its leg bending to reach there (the hip swings and the knee bends, two bones of inverse
kinematics on the leg's own pieces, the knee kept to the side it bends to, the foot to the
attitude its walk gives it; a strut swings, a foot hung straight under the body is lifted), at
most 35% of the leg's length. (`cargo test --release -p ta_sim --test big_walkers -- --ignored
--nocapture` lists every walker of the game or of a mod, `TA_TEST_MOD`, against the rule;
`footing::tests::feet_on_rough_ground` measures how far their feet are off the ground.)
Walkers leave footprints on dry ground (the ambient effects, `effects_ambient.rs`, fading over 45 s as
the tread marks do): each walking type's feet (`scene::walks`) are measured on its model when the
scene loads it (`scene/feet.rs`: the faces' vertices within two units of the model's origin, which
stands on the ground, clustered by face and by touching; the pads that hang from one leg are a
foot, a Krogoth's heel and toes; effect pieces, flares and flashes, never count, nor do the pieces
its script hides once it is built, `still::standing_pose`, TA: Escalation's Commanders carrying the
body they are upgraded to, nor faces lying flat on the ground in a piece with no face rising from
it, plates: the same Commanders' 108-unit `flip`, measured as their one foot, left a black band
behind them), and every stride the next foot comes down where it stands under
the walker, drawn as the rounded rectangle its sole is (a picture of the nearest of nine
proportions, `effects_ambient::FOOT_SHAPES`, its width the sole's), or an oval where the sole is
round (`feet::round`: an outline of eight corners or more that leaves its rectangle's corners
clear and covers about as much of it as a disc does, the Galactic Colossus' discs; TA's faceted
boots, pentagons, diamonds and hexagons, stay rectangles), turned the way the step goes.
A walker's gait (`effects_ambient::Gait`) keeps its prints to soles it could stand on (twice its
footprint either way at most, TA: Enhanced's units, which name no footprint, measured against
their movement class's; else a pair from its footprint), and lengthens its step where a foot's
prints are long, so that no print lies over another of the same foot and each darkens the ground
once. Units gone at a tick stay one
tick as `Remnant`s (as last drawn) for `effects_remains.rs`. Each unit's travel (distance
driven, angle turned) goes to the renderer per instance, and how fast its treads run in its
flags; faces painted with a track (`Tredside*`) carry their tread rate and side per vertex, and
`unit.wgsl` runs their texture by it. `hud.rs` is the egui HUD with portraits of the units
(`ta_render::portrait`: each type's model drawn once per player's colour and size, posed as it
stands finished, `scene::standing_pose`, by the battle's own shader in a studio's light, on a
clear ground the HUD sets on a gunmetal backdrop, or in a build menu on the ground where the unit
goes, `hud/domain.rs`; TA's `unitpics` with the classic panels, for
players' pictures and while a portrait is not drawn yet), order and state buttons, a hover card per unit (after the pointer rests;
more after longer; under its health, a finished unit of ours or an ally's shows what it makes and
uses of metal and energy a second now, `Sim::unit_flows`, and a building's adjacency, what the
buildings beside it give it and how many it helps, as the bar under the battlefield says of one building chosen,
`hud/foot.rs`), adjacency's links (`hud/adjacency.rs`: between
two buildings of ours or our allies that help each other, a line along the seam where their
footprints meet and a chevron for each kind of bonus pointing at the one helped, in energy's or
metal's colour or a warm red for a reload; faint, bright with a spark crossing the seam for the
building under the pointer and the selected; a building being placed shows those it would make,
dashed, and what it would take under its figures; none far out), the time left over what is being built
(`hud/eta.rs`: from the builders working on it, scaled by how the work has really gone, so that a
stall or a builder joining shows; our own and our allies' only, not far out nor in photo mode; with
IDLE over builders that have nothing to do, `hud/idle.rs`, what MARKS OVER UNITS turns off, `gameplay.unit_marks`),
the selection's routes (for a moment after an order, `Game::last_order`,
and while Shift is held), what sensors reach (`hud/ranges.rs`: for the selected buildings and units that
only sense, the building being placed and a unit the pointer rests on: a clean rim, its colour gathered in a
band inside it and only a breath of it over the ground within; a beam sweeping round a radar's, pings from a
sonar's, a jammer's rim dashed, the unit's own sight thin and
dashed beside them, a weapon's reach in red, each captioned (WEAPON 300) once a type, out of the view's reach
beside the unit (the captions wait for the last ring, `ranges::captions`, and stand clear of what is
lettered over the units; the card of what is pointed at, `HoverCard`, is painted over them all); the colours are the sight
overlay's, which outlines what radar and sonar cover together,
and the minimap shows the same discs, a radar's whole coverage at a glance; a unit switched
off dims them and says OFF; `--demo radar`, `TA_RADAR_UNIT`, `TA_RADAR_OFF`; the player's RANGES,
`gameplay.range_overlays`, Alt+O, shows them all, the radar, sonar and jammers' alone or none; a
unit in play shows its own sensors and weapons, as its enhancements have them (`Ranged::unit`,
`Unit::weapon_slots`), one being placed its type's; with TA's `+showranges` on (`Game::show_ranges`,
kept for the session by the app) and Shift held (`Game::shift_down`, wherever the pointer is),
`ranges::showing`: every range of the selected units (the first 24) and of the unit pointed at,
whatever RANGES says (`Ranged::full`, `ranges::full_ranges`: each weapon's reach captioned with
its name, a constructor's `build_distance` plus its radius, sight, the sensors, a missile defence's
cover), each kind captioned once a type, the minimap ringing them too, and round the pointer the
blast of each of the selection's weapons that makes one (`ranges::blast_ranges`, pulsing as a
mine's does; `--demo showranges`); every
rim and ring on the ground, a weapon's reach too, is laid by `hud/ground_line.rs`: only what is in
front of the eye and in the view, a point every few screen points there, a few thousand at most
however far it reaches: a rim of a fixed number of points, cut where the eye's plane met it, ran
millions of points off the screen and was dashed all along, TA: Escalation's Shaper 245,000 dashes a
frame, 13 ms), the
acknowledgements of orders (`Game::order_marks`, pushed by
`Game::mark_order` where orders are given by clicks) and the minimap (fog overlay, alert
pings). The top bar's economy (`hud/economy.rs`) reads each store as a `Store` with its
`StoreState` (stalling from the economy's `build_factor`); `hud/deck.rs` shows a constructor's
build menu by `Purpose` on tabs (`deck::MenuTabs`: each builder's opens at the
economy the first time, then where it was left), each tab, and a factory's list, ordered by
where the units go (`hud/domain.rs`, below). What a picture says is a card at the pointer
(`hud/build_tip.rs`, `ta_ui::tooltip::TooltipExt::hover_card`), clear of the pointer however large
the player has it (`cursor::clearance`): at once, after the other hints' wait, or never (BUILD
TOOLTIPS), its words made for the picture pointed at alone.

* **Version, logs and crashes**: both programs show the version with the commit they were
  built from ("1.0.0 (c752ef7fe)", `TA_BUILD_COMMIT` from the build script), in the main
  menu's corner and the launcher's About page, and write it first into their logs
  (`logs\game.log`, `logs\launcher.log` beside the settings; the launcher's own from the time
  before is kept as `launcher-previous.log`). A panic writes
  `logs\crash.txt` (the launcher `launcher-crash.txt`) and says so in a message box: the
  message, the thread, the address the executable was loaded at and every frame with its
  address. A native crash no panic hook sees (Windows: an access violation in a graphics
  driver) is reported the same way by an unhandled-exception filter naming the module that
  failed, the game's (`report_native_crashes`) and the launcher's (`native_crash.rs`). Installed programs carry no symbols, so their frames read `<unknown>`; the
  build script keeps each release's `.pdb` files in `TA-Reborn-<version>-symbols.zip`,
  and address minus load address is the offset to look up there. The launcher tells a game that
  went wrong on its Play page (`launch.rs`, `pages/play.rs`): a crash's report with the game's
  log kept beside it (`logs\crash-game.log`: a game started again writes `game.log` anew), the
  game's own last error line read from its log, and the ways back in: CONTINUE FROM AUTOSAVE (the
  autosave written in that run), WATCH TO THE CRASH (the replay the game kept as it crashed,
  named at the report's end), TRY WITHOUT MODS (`--no-mods`), SAFE GRAPHICS (`--safe-graphics`:
  a window, Low, no ray tracing, vsync, over the settings for that run, never saved:
  `Config::change_for_this_run`) and, on Windows, the other graphics API (`WGPU_BACKEND` on the
  child: Direct3D 12 where the log says it drew with Vulkan, the game's first choice, and back).
  Starting the game it leaves `logs\game-started`, taken away once it sees the game end: still
  there at its next start (it closed as the game started, "When the game starts: Close"), a crash
  report written since is told then.
* **Maps on the menus' pages** (`sand_table.rs`, `map_preview.rs`): SKIRMISH, SCENARIOS, the
  campaign, the lobby, the briefings and Conquest show a map as a sand table (`ta_render`'s)
  wherever its picture is large enough. `sand_table::show` lays it out in the page's frame
  (`height_for`: as tall as the map asks) and gives back a `Placed`, by which the page puts its
  markers on the ground (`starts`, `mark_mission`, `legend`), as it does on a flat picture
  (`map_preview::show`, for small ones, and where no card draws tables). It sways slowly, turns and
  tips as it is dragged, and holds still under the pointer, under a dialog and with reduced motion.
  `sand_table::window` shows a part of the ground close to, filling a card: the title screen's way
  back into a battle, PAUSED. The app calls `sand_table::draw` between laying the interface out and
  drawing it, so the picture is of the frame it is shown in; nothing is kept a second after a page
  last showed one. A list walked through with the arrow keys lays each map's picture down and stands
  up the one it stops at (`SETTLE`). `TA_SAND_TABLE_OFF=1` shows the flat pictures,
  `TA_SAND_TABLE=<file.wgsl>` reads another shader (no rebuild); `TA_TABLE_OUT=<dir> cargo test
  --release -p ta_render --lib installed_maps_on_the_table -- --ignored` pictures the installed maps
  on it.
* **The menus' scale** (`menu::menus_scale`, `State::menus_zoom`): the title menu and its pages are
  composed for a window 1,080 points tall and drawn larger in a taller one, at most twice (1.33
  times at 1440p, twice at 2160p, Windows at 100%), or at the player's INTERFACE SCALE where that is
  larger; a battle's result, which takes the screen as they do, with them. The options keep the
  player's own scale (it shows there what it does) and a battle's dialogs the battle's. A changed
  scale is laid out twice (`ta_ui::zoom::settle`), and a page going out keeps the size it had.
  `PageFit` (`page_fit.rs`) gives a page the height its panel leaves.
* **The title menu** (`menu.rs`; its page `ta_ui::title`): the great logo on the wall, both sides'
  signs behind it, and under it six plates, three in a row, hung in conduits that run off the window
  (`title::Layout`: where all of it stands, by the window's size alone). Three lists take turns in the
  plates: the main one, SINGLE PLAYER's and EXTRAS', the last two with a way back under them (Escape
  too). The main list's plate in the middle leads on to where the player was (`menu/way_back.rs`:
  CONTINUE, NEXT MISSION, NEXT BATTLE, DEFEND A SYSTEM, REMATCH or TUTORIAL, its lamps alight; SKIRMISH with
  nothing to go back to). What the plate the pointer or the keys are on is for is said over them
  (`title::say`), of the way back while they are on none. A plate that comes in another's place takes no
  click of the press that brought it (`ta_ui::fresh`). At the foot stand the version, the build and the
  mods that are on, by name as far as there is room (`foot_line`), WATCH at the left and the jukebox at
  the right; the commander's plate is at the upper right. MENU BACKDROP (Settings, Interface) says what
  is behind it: WALL, as it comes; FILM or BATTLE. Over a picture (those two, or a menu theme's own:
  `title::Ground::Picture`) the logo stands small at the upper left and the plates along the foot, on a
  shade. The wall is drawn in a pass of its own under everything (`App::wall_shapes`, `interface_pass`),
  so that the sky the game came from lies over it until it has cleared (`loading/arrival.rs`), and the
  battlefield under it is neither drawn nor played on meanwhile.
* **The title menu's film** (`backdrop.rs`): a film of short scenes, each staged live on one of TA
  Reborn's
  worlds, a world a visit to the menu (`Plan::choose`, `worlds_in_turn`: the one after the
  world shown last; in a season with scenes of its own, Halloween, Christmas, the New Year, the
  launcher's seasonal setting's, its world on the first visit, its scene first, its scenes
  joining their world's own). The scenes are `apps/ta_game/backdrop/*.toml` in `--demo stage`'s
  format (`stage.rs`; each plays alone with `--demo stage`), listed in `SHOTS` with their world,
  caption (translatable), length, season and whether the world opens on them. The loading
  worker builds the battle from the world's scenes (`Plan::setup`: the first scene's, players
  enough for them all, watched by nobody) and puts the first scene's cast down
  (`Film::begin`); the menu's frames then run the scene's orders and events on its own clock
  (`StageRun`, whose commands go in as the director's, `Game::direct`, the battle being only
  watched), and at its end cut to the next (`Film::after_update`, shuffled, the opener
  first, never the same twice running): the screen fades through black (`Showing::black`,
  drawn under the menus), the last scene's fires are put out (`Sim::extinguish_fires`), its
  wrecks and heaps cleared (every feature made since the world was loaded), its effects,
  particles and world sounds dropped (`Effects::clear_battle`, `GameAudio::cut_scene`, which
  leaves a narration, the interface and the wind alone), the next scene's cast put down in its
  weather (`Effects::scene_weather`: its rain, else the world's own, timed from the scene's
  start whenever in the battle it comes) with its moon. The camera is the scene's free camera
  (`StageRun::free_view`), its lens focused on what it looks at (a gentle depth of field, `backdrop::lens`); with reduced motion each
  scene holds its first view. The film's battles play under the menu's music
  (`GameAudio::scene_level`, `SOUND_LEVEL` of the effects) and step back only a little behind
  the title menu (`Post::backdrop` at `TITLE_BACKDROP`), fully behind its pages. A caption
  names the world and the moment as each scene comes up (at the right, over the menu's
  plates, a rule before the world's name). Left alone on the title menu 45 seconds, or with
  WATCH at its foot, the menu steps aside (it fades out first, the wall, the foot and the
  commander's plate with it), black bars come in for 2.39:1 and the caption moves into the
  lower bar, a hint at first how to come back; any key, click, wheel or move of the pointer (after a
  moment's grace) brings the menu back (`watch_menu_film`). The battle of old plays instead
  (`attract_setup`, fast-forwarded into its fighting) when chosen, or when no world can play
  (its map missing, or a mod without the scenes' units, `prune_missing`). Changing the setting
  on the menu brings the new backdrop in at once (`RestoreMenuBackdrop`). Captures:
  `TA_BACKDROP=<world>/<scene>` (`highlandrift/crossing`; a world alone: its opener),
  `TA_BACKDROP_WATCH=1`, `TA_BACKDROP_DIR=<dir>` (scenes read from a folder, while writing
  them); `TA_ATTRACT_MAP` plays the battle of old. (With either named its picture is behind the
  menu, whatever MENU BACKDROP says.)
* **Archives** (the title menu; `--open archives`): the unit encyclopaedia and the credits.
  The encyclopaedia (`encyclopaedia.rs`, `--open units`) lists every unit type with a side and
  a name, mods' too, by side and name (filters: side and `Kind` by locomotion and TA's KBOT
  category, each choice with its count, and a search; the arrow keys, Page Up/Down, Home and End
  step along it, Enter or Down in the search picks its first find), with the F1 page's facts
  (`hud::info::head`, `facts`), where the unit comes from (`Vfs::origin` of its FBI: the game,
  The Core Contingency, Battle Tactics or a mod), and links along the build chain: the units
  that build it (BUILT BY) and those it builds (BUILDS), each opening that unit (its filters let
  go if they hide it). Units are shown in their side's colours (`showroom::side_colour`: the
  Arm blue, the Core red, a mod's side one of TA's other colours), in the list's portraits and
  on the stage. The unit stands in a TA world behind the page (`showroom.rs`): the menu's
  backdrop (its film or its battle) gives way to a watched battle with one player and no one else on a map of
  the chosen planet (`worlds`: one per planet), the unit on a level stretch near the middle
  (ships at sea; a ship on a dry world moves to a sea world), every feature in a wide circle
  round it cleared (`Sim::clear_features`), switched on, its stores kept full and its own shots
  harmless to it (`Cheat::Unlimited`, `Invulnerable`). The bar over the stage sets it doing
  something (`showroom::Act`: STAND; MOVE, a patrol to and fro across the view; FIRE, its
  weapons at the ground across the view), turns the camera round it or not, and brings the view
  back to the front left, as TA's build pictures have it (`HOME`; the camera glides the nearer
  way round). The camera frames the unit in the stage the panels leave by a lens shift
  (`Camera::view_offset`; `Frame`), its focus on the unit's middle, which `clamp_camera` leaves
  alone there. The deck along the foot picks the world (arrows or a list) and the time of day.
  WALLPAPER opens its preview: the panels give way to the picture's frame (`preview_rect`, the
  wallpaper's shape over its bar, the screen darkened round it), the camera stops turning (and
  comes round to the front if it was turning on its own) and frames the unit as the wallpaper
  will (`Frame::wallpaper`, `wallpaper_area`: right of the words, or in the middle without
  them), and the words are laid out over it as they will be (`wallpaper_words`, at the
  preview's scale); dragging and the wheel still move the camera. The bar picks the size (the
  screen's own first where it is none of 1080p, 1440p, 4K and 8K), the words or the picture
  alone (a vignette, `wallpaper_vignette`), the world and the light; SAVE WALLPAPER (Enter) draws
  it by `Renderer::render_image_with` with `wallpaper_camera`: the preview's eye, its lens
  narrowed to the preview's share of the window, so the picture is the preview's drawn larger
  (a test holds it to that), its words by an egui of their own at 1080 points; it is saved in
  the pictures folder's Wallpapers, and the notice opens it or its folder. Captures: `TA_UNIT`,
  `TA_UNIT_ACT=move|fire`, `TA_WORLD=<planet>`, `TA_WORLD_TIME=0..3`,
  `TA_WALLPAPER=1080p|1440p|4K|8K|screen` (opens the preview, saves at frame 150 with
  `TA_PICTURES`; `TA_WALLPAPER_SAVE=0` only opens it, `TA_WALLPAPER_WORDS=0` leaves the words
  off).
* **Space scenes** (`space.rs`, `--open space`, `TA_SPACE=<scene.toml>`; `Screen::Space`, its
  frames `State::space_frame`): the films' shots in space, TA's intro movie's opening made in the
  game. A TOML scene (its format at the top of `space.rs`) names the sky (stars, nebulae,
  galaxies), the sun, planets and moons (a TA world each, `planet::World`, with air, clouds,
  sea colours, spin), asteroids (one of the 3D rocks, cratered) and fields of them, the camera's
  keys (a curve through them, Catmull-Rom in time, eased at its ends or not; looking at a point
  or by yaw, pitch and roll) and fades. Its clock is the capture's (`TA_CAPTURE_FPS`), so
  `--screenshot`, `TA_SHOTS` and `tools/film/film.py` film it as a battle; by hand Escape
  leaves, Space pauses, the arrow keys step and the file is read again when it changes.
* **The Galactic War** (`timeline.rs`, `--open timeline`,
  `TA_TIMELINE=chronicle|archive|<campaign>,<n>`, shown whole): the story in three parts. The
  CHRONICLE (`lore::CHAPTERS`, TA Reborn's own words, in five `ERAS`) runs along a ribbon of
  chapters over a painting of the galaxy as each chapter tells it stood (`timeline/galaxy.rs`,
  from the chapter's `lore::Sky`: CORE's space round the middle, the ARM's share of the rim,
  the front, the burned worlds, the fleets, the marked worlds named, all painted in egui and
  eased from one chapter's to the next over `EASE`); its text is told a character at a time
  (`lore::told`) in the room the whole text takes, so nothing moves as it is told (the page as
  tall as its tallest chapter); PLAY THE CHRONICLE reads it through (`dwell`). The ARCHIVE
  (`timeline/archive.rs`, `lore::DOCUMENTS`): documents from both sides, each with its seal,
  heading, tilted stamp and `[[blacked-out]]` words; CORE's intercepts break up now and then.
  The CAMPAIGNS: a track for each campaign with a story (Battle Tactics' are left out), a node
  per mission, coloured by its world (`world_colour` of the mission's `planet`) with a band and
  its planet (`planet::Planets`) over each run on one kind of world. A mission's picture, goals
  and briefing are read from the install when it is shown; PLAY THIS MISSION opens the campaign
  page at it once the campaign has unlocked it. A chapter leads to the campaigns that fight it
  and back (`chapter_of`).
* **Credits** (`credits.rs`, `credits_show.rs`, `app/credits_play.rs`, the title screen's
  footer, `--open credits`): a film. `credits.rs` reads what the credits say: Total Annihilation's
  own credits screen (the texts of `guis/credits.gui`: the name, "Copyright 1997 Cavedog, Inc.",
  "Have a nice day"), the teams of The Core Contingency, Battle Tactics and the editor from the
  readmes in the install's folder (`readme_credits`: what follows the last "Credits" heading up to
  the legal small print, roles on a line of their own or before a colon; `install_root`). Nothing
  of the original is in the repository: it is read when the credits open, and a section whose
  readme is missing is left out. TA Reborn's own cards are written for their shots one by one
  (`cards::reborn`; the names in `ta_ui::credits`, which the launcher's About page shows too), the
  disclaimer stands on the last page (`small_print`).
  * **The story.** A night in 1997: a dark room (the intro's, `room.rs`), Total Annihilation on its
    tube, in TA's own look and from TA's own camera (`Show::in_1997`). As the band comes in the
    picture goes through the glass into the war as it is today, where every name stands on the
    battlefield in letters of steel, blown apart and put together again on the beat: six acts, each
    a battle on a world of TA Reborn's own at an hour of its own, steel doors shutting between
    them, and over the song's one long note the world from orbit (`credits/space.toml`). In the
    finale two armies stop fighting and stand in TA's own last words, seen as TA saw them; then it
    is morning in the room, and the song's last strokes switch the set off. The last page has the
    thanks, the small print and FROM THE TOP.
  * **The song** is Hadal Static's "The War Reborn" in its second recording (`credits_song.rs`;
    `assets/reborn/music/the_war_reborn.ogg`, © Hadal Static, used with permission, not under the
    GPL: `NOTICE.txt` beside it), played once and whole; the film is cut to it. Its cue sheet,
    `credits/song.toml`, written by `tools/credits/song.py` from the recording, has every beat
    (tracked: it was played, not programmed), the song's moments, and the film's parts: for each
    the cuts between its shots and when the doors after it shut and open.
  * **An act** is a staged scene (`stage.rs`; `credits/*.toml`, written by `tools/credits/acts.py`)
    with a `[[shot]]` for each cut of its part: a sign's place, how its letters come and go, the
    camera's keys, all given from the sign and in the shot's own time. A scene never says whose
    name it shows: `cards::deal` deals the roll out to the shots there are, long or short, TA's to
    the acts before the long note and TA Reborn's after it. Both sides are invulnerable, so that
    the fight never ends; what dies, dies on cue.
  * **The signs** (`steel_letters.rs`, `effects_letters.rs`, `app/steel_play.rs`; the renderer's
    steel letters): a card is set out in the way that makes its letters largest
    (`cards::arrangements`), every line on a rail between posts, with riveted boards behind it by
    day. Its plates come (`Come`: leaping together out of the wreckage, slammed down, sprung up,
    built by the nanolathe, risen from the ground or the sea, cooling from red heat) so that the
    last of them locks on a beat, and go (`Go`: blown apart, toppled, dropped, burnt by a D-gun,
    sunk, trampled by what marches through it), by the scene's clock alone; what is knocked loose
    falls and comes to lie on the ground. Presentation only.
  * **`Show`** is where the film is: a second of the song, and what that asks for: which act's
    world has to be there, how far shut the doors are, what the picture is of. A world is made
    (`credits_world`: 0.2 to 0.7 s) while the doors are shut and nothing on the screen moves; late,
    the doors stay shut for it and the battle is moved on to where the song is, a step at a time
    (`Show::catch_up`). The room and the world from orbit are made on threads of their own beside
    the film (`ta_render::workshop`: the driver takes seconds over their pipelines the first time
    it meets them), but where the driver makes one thing at a time. An act whose world cannot be made (its map is not
    there, the graphics card is out of memory, a mod is without the last act's armies) is told on
    the doors: they stay shut for it, its cards on them one after the other (`Show::lose`). The
    clock follows the song as the mixer plays it (`Show::follow`, `AudioEngine::score_position`);
    on a capture's fixed clock, or with no sound, it keeps its own time, and a sound log
    (`TA_SOUND_LOG`) writes the song down as music at its exact time (`sound_log::ScoreLog`). The
    menu's music steps aside as the credits open and comes back as they close.
  * **`credits_show/page.rs`** draws what lies over the picture: the doors (each leaf half of the
    menus' wall, the side's sign or the emblem on it, a riveted plate with the act, its world and
    the hour there, a lamp for each beat till they open), the captions, the last page.
  * Escape (or BACK, which shows with the pointer) leaves, the right arrow skips to the next act.
    With reduced motion the camera stands still, the letters stand there and the doors are cuts;
    with reduced flashes nothing turns white and the set comes on without its flare.
  * The tests hold the scenes to the song (`credits_show/tests.rs`), every unit to ground it can
    stand on and leave, the finale's armies to their letters by the song's last strokes
    (`stage.rs`), and the page's words clear of each other in every language. Captures:
    `TA_CREDITS_ACT=<n>` starts at act n (from 0; the song from its place), `TA_CREDITS_AT=<seconds>`
    at that second of the song, `TA_CREDITS_DIR=<folder>` reads the scenes, the cue sheet and the
    world from orbit from that folder (no rebuild while they are written).
* **Opening files**: a replay (`.tarep`) or saved game (`.tasav`) named on the command line
  (what Explorer passes for the file types the installer registers) opens straight away,
  without the intro; one that can't be read (another version's, say) says why in a message
  box and leaves the player at the main menu.
* **Look** (`ta_ui`, shared with the launcher): Total Annihilation's own, after its screens (the
  main menu, the battle room, the load game dialog, the in-game buttons): a near-black wall etched
  with circuits, screens of dark green glass in thin steel conduits bolted at their corners, buttons
  of glass between two bolted ends, worn grey-green plates for orders and switches, heavy narrow
  letters in worn cream metal, green lamps for what is on, chosen or at work and red ones for what
  is wrong. Nothing is round, nothing is gold, nothing glows without a reason, and no frame stands
  inside a frame.
  `theme` holds the palette by what each colour is for (`CREAM` for words, `TEXT` for sentences,
  `STEEL` for the quieter ones, `LIVE` the green light, `WARN`, `RED`; a `Palette` where a theme has its
  own), the typeface (Sofia Sans, compiled in, in the five cuts `tools/fonts/sofia_sans.py` makes of it:
  `body`, `value`, `label`, `strong` and `display`), the spacing scale (`space`) and the egui style
  (`install` for the launcher's roomy one; the game's `install_compact` keeps the HUD, tooltips and
  drop-downs dense). `steel` is the steelwork: parts modelled and lit in Blender
  (`tools/look/steel.py`, the wall's metal and both sides' signs by `wall.py`, packed by `pack.py` into
  `crates/ta_ui/steel/`), made for each display once, at its own pixels and at the few weights the
  interface uses, and put up one to one by `Works` in a single mesh: a conduit goes into its fitting
  without a step at any scale. A menu theme may bring a make of its own (`Make`: a picture of the same
  parts, and a table of where each is and how they are hung; docs/SUPCOM_MENUS.md, "The steelwork"): while
  it is worn (`set_make`) everything is built of it, laid out as it was. `hall` is the wall that all of it stands on, in the launcher and behind the
  game's own pages: riveted plates, their sizes drawn by lot for the window's (the same each time), in the light
  of a few lamps, the signs cast in the same steel. It is made once for a window and drawn again as it is. No seam
  runs through words that stand straight on it: a page tells where it has some (`Stands`; the game's pages all
  hang on one wall, `title::stands`, which stays as it is while one gives way to another), and a page that fades out
  under a header fades into it (`veil`). `metal` puts the materials up by what they are for, as shapes so that
  panels can paint them behind contents laid out first (`Painter::set` on a `Shape::Noop`): `slab`
  (`Slab`: a plain button, the main one with green light behind its glass, one that ends or deletes
  something, a field, an order's plate), `screen`, `bezel`, `seam`, `lamp`; and the lettering,
  `embossed` and `slab_text`. `screen::Screen` is a great screen in its frame, joined to the next by
  conduits, its steel lighter in a small window, and `panel::open_page` a page of such screens that stand on
  the wall itself, with no panel round them (the skirmish's; `standing_page` with an entrance of its own, the
  result's): laid out for the window, shown smaller where that has less than the page's least room, and what
  runs off it drawn as far as `PAGE_BEYOND`; `logo` the game's name, whole and as far as the
  nanolathe has built it (`great`) or flat for a header (`tools/branding/logo.py`, `render.py`); `mint`
  strikes the medals and insignia from their dies at the size they are shown at, and in `mint::armour` cuts
  great words out of armour plate, whole or scorched, from the letters' own outlines (the system's for the
  scripts Sofia Sans lacks): one word's plates are the same in every size of it asked for at once; `progress`
  is the row of lights. `specimen` draws them all on sheets, for looking at (`TA_LOOK_SEASON=<season>`: the
  loading screen in that season).
  `widgets` has the buttons (`ActionButton`), cards, switches, segmented selectors, drop-downs and the
  navigation (three lamps alight on the page shown); `panel` the chrome: `Panel` (a screen in its
  frame; a header with the title, a subtitle, lamps where something is wrong or wants seeing to, back
  or close, over a bar; its contents use the roomy style; with `max_height` its body scrolls, and
  `show_with_footer` / `modal_with_footer` keep a footer, a dialog's buttons, in sight under it; a body parted
  into bays from conduit to conduit, a picture in one of them, paints them with `bays` and joins their bars to
  the frame with `bolted`, or `bars_across` where they only cross it),
  shown as a `page` over what is behind the menus (which they dim with `page_backdrop`, lighter than
  a modal's; the renderer grades it down too, `Post::backdrop`) or as a `modal` (dimmed backdrop,
  input blocked), plus list rows, the busy bar and the great button a page is for, five
  lamps in it (`hero_button`). `rows` is what a dialog lists, from side to side of its panel: a lamp for
  how each thing stands, its name and a word on it, a line under them (a path on one line, its middle
  left out: `widgets::path_galley`), what can be done with it at the right; `caps` a keyboard's keys and
  a controller's buttons as they look, cut out of steel by `Works::cut_plate` along any outline, for a
  list of what they do. A lamp is a segment or a bar of them (`steel::lamp`, `Works::lamps`), never a
  round dot. Every front-end
  page (title, skirmish, campaign, records, multiplayer, lobby) and battle dialog (pause,
  options, statistics, controls, victory/defeat) is built from them; `--open <page>`
  (records, multiplayer, options, `options-<category>`, `options-search` with
  `TA_SETTINGS_SEARCH`; in a battle pause, stats, controls, victory, defeat) opens one for
  captures.
* **The design system** (`design/`; its guide is `design/README.md`): the same look for whatever is made outside the
  interface. A web kit (`web/ta-reborn.css`, with the faces as WOFF2), the steelwork as pictures with a table of how each
  may be cut, the logo in all its cuts, grounds for words, titles and captions that `design/video/render.py` makes into
  pictures and films with one's own words, design tokens, and guides to the look, the words and to making trailers.
  `tools/design/build.py` writes what comes from the code: the example `design_kit` has the interface paint its parts,
  the hall and the logo being built (`raster::page_over`, no window), and the colours, the lamps' shades, the paces and
  the faces are read from the sources. `tests/design.rs` holds the folder to them and to itself: after a change in
  `theme`, `steel` or `motion` it says what of it to build again. `tools/film/film.py` films a staged scene, or anything
  else the game can show, with its sound (`mix.py`, from the captures' sound log); `tools/film/example.toml` is a scene to
  start from.
* **The seasons** (`ta_ui::seasonal`, shared by the launcher, the loading screens and the game's menus): Christmas,
  New Year and Halloween, by the player's calendar or as SEASONAL THEME has it; none with SEASONAL EFFECTS off. The
  crew has dressed the hall with what it found: real things, modelled and lit in Blender in the steelwork's own scene
  (`tools/look/seasons.py`), packed by `tools/look/pack.py --season` into `crates/ta_ui/seasons/`: a sheet of parts for
  each season with their table, and both cuts of the game's logo in its dress; of each its colours, what it hides of
  what is behind it, and what its lamps add.
  `parts` makes them as `steel` makes its own, at the display's pixels and the size they hang at, on a thread and for
  the season that is on alone. A lamp's light on the wall and on what hangs beside it is light added to what is there,
  as brightly as that lamp burns. The loading screens lend the menus the logo's dress with the logo (`lend`, `borrow`):
  one name from the first frame to the title.
  `hang` puts them up, by the place alone: the same every time, and a larger window shows more of it. Things lie on the
  conduits' upper sides and the buttons' rails, hang from the window's upper edge and stand where the wall is bare: the
  launcher's hall (`hall`, `navigation`, `ledge`, `sign`), the title and the wall's loading screen (`sides`, `signs`,
  `conduits`, `plate`), a loading screen's bar (`rail`), the great screens and the pages' panels (`frame_on`, which
  `Screen::steel` calls; `Screen::steel_under` where words stand over one, `Screen::bolted` where they stand all along
  it) and the button a page is for (`way_on`). What a page holds, dialogs and the battle's own screens stay as they are,
  and so does a menu theme's steelwork (`steel::is_themed`).
  `air` is what falls or drifts before the wall and behind every page: snow, foil, fog and bats; and New Year's shells
  over the land of a battle that loads, beside its words. `board` counts down to midnight on the year's last day, a
  frame a second even in a window at rest, and shows the new year from then on.
  None of it lies over a word, on a control's lower part or behind one, takes a click or follows the pointer. It moves
  thirty times a second at the most and stands still with the window at rest; reduced motion stills it, and with
  reduced flashes the lamps burn steadily and there are no shells. `seasonal::hangs` tells what hangs in a frame that
  was painted and `seasonal::over` which words it is over or behind, and tests hold every page of the launcher, the
  title, the loading screens, the skirmish's page, the lobby and the result to all this, in windows of many sizes.
  `TA_DATE=2026-12-31` (or `2026-12-31T23:59:50`) takes that for now, going on from there, for captures and tests.
* **Moving between pages** (`ta_ui::panel`): a page slides in from the side the player
  went (`set_direction`: the menu compares the pages' depths, deeper from the right, back
  from the left) as it fades in, over 0.24 s; a dialog rises into place growing from 96%
  as the backdrop darkens (`entrance` restarts whenever something was not drawn the frame
  before). The title menu's entries build up one after another (`stagger`). Escape goes
  back from pages with a BACK button, unless it only left a text field (egui drops the
  focus first, so the panel remembers whether the last frame was typing; with a button focused
  it goes back at the first press) or closed a drop-down; it closes the options and the controls
  reference, and the pause menu ignores it while one of those is open. A page under a dialog
  hears nothing of it. The jukebox, a unit's page (F1), CHEATS and SHARE are no dialogs, so they
  have it from one place before the screens' own keys (`State::close_top_panel`): Escape, a
  gamepad's B or Start puts away the one on top, and nothing else that frame. The arrow keys
  focus the title's first entry when nothing has the keyboard, move between entries, and Enter
  picks one. A page with one way on (a briefing's BEGIN MISSION, Conquest's LAUNCH BATTLE) goes
  ahead on Enter while nothing has the focus (`enter_goes_ahead`: a button that has it is what
  Enter clicks).
* **The keyboard's focus** (`ta_ui::pad`): it stays with the player. Out of a dialog or a drop-down
  it comes back to what opened it, and a page come back to has it where it was left
  (`keep_focus`, an egui plugin `theme::install_compact` turns on, so the game's alone). With a
  gamepad in hand a page or dialog (`page_on`; `list_on` for lists that take turns in one place,
  the title's menus) opens with it on its main button (`main_control`: hero and primary buttons
  are one by themselves; the title's first entry, the unit chosen, Conquest's battle to fight and
  their like say so), one with none on its first control, and A does that at once
  (`opened_on_main`), not a click where the pad's pointer rests. Up and down go to what is higher
  or lower on the page however far to the side it lies (egui looks no more than 45 degrees off the
  way), go in among a list's controls rather than to the list as a whole, and scroll a text that has
  the focus to its end before they leave it (`scroll.rs`).
  Whatever can have the focus shows it (`widgets::focus_ring`, drawn within the view), and is
  brought into view whole (`reveal_focus`, `scroll::show`).
  `TA_UI_WALK=<file.jsonl>` writes down, each time that changes, what has it and what the screen's
  controls are called (`ui_walk.rs`), to walk a page with `TA_UI_KEYS` or `TA_UI_PAD` and look for
  what cannot be reached, or has no name.
* **Settings that move their own page** (`ta_ui::settings::when_let_go`): INTERFACE SCALE and the
  window's size are taken as their control is let go (the mouse's button, an arrow key, Enter on a
  typed number), the page standing still under the pointer until then: taken as they moved, the
  slider slid and grew under the pointer, which was then read against the new rail, and the scale
  ran away. The control keeps its focus and stays in sight as the page turns narrow or wide.
  `ta_ui::zoom::keep_pointer`, on both programs' raw input, moves the pointer's place into the new
  scale's points, which egui-winit keeps in the old ones until the mouse next moves; the first
  frame of a new scale is laid out twice (`zoom::settle`, installed with the theme), since what is
  up is placed by the sizes it had the frame before, and a rail's mark is at its page at once where
  its rows are laid out anew (`widgets::nav_marker`): it glides between pages only.
* **Interface sounds** (`ta_ui::sound`): widgets ask for a sound when used (one a frame,
  the last asked for wins: a title entry's own over the button's); the game plays TA's
  sound for the event in `gamedata/allsound.tdf` (`ta_audio::UiSounds`): BIGBUTTON for
  title entries and the call to action, SMLBUTTON for buttons, SMALLBUTTON for switches,
  segments and list rows, PREVIOUS for back, MORE for tabs, and SKIRMISH, MULTI, OPTIONS,
  EXIT for those title entries; SLIDER as a slider moves (`value_slider`, at most a dozen a
  second), PANEL as a dialog opens (`panel::modal_shown`, on its first frame shown),
  SKIRMISHCHEAT (TA's "can't do") for a refusal or a failure, ENDGAMESTATBAR for something
  done. The launcher uses the same events while its sound setting is enabled
  (`sound::enable`), its notices heard as they come by their colour (red a failure, green
  something done, amber a warning).
* **Settings** (`ta_ui::settings`, shared with the launcher's Settings page): categories
  down the side (Gameplay, Controls, Interface, Graphics, Display, Sound) under a search
  that matches every setting's name, description and keywords, in English and translated
  (keys by what they do and by their key); results come under their category's heading,
  which opens it. Each setting is a line: its name on the left, its control on the right; what it
  does is told in one place for all of them (`settings/plaque.rs`), of the row the pointer or the
  keys are on. What the player changed is marked, can be put back alone and is listed under
  CHANGED (`settings/own.rs`; how many of a category's, on a plate clasped round its conduit): changed from
  how it came, which is how the first start set it up
  for this computer (`Config::as_it_came`), and RESTORE DEFAULTS (the shown category; the name and
  the language stay) goes back to that. CONTROLS has the keyboard drawn at its foot
  (`settings/board.rs`), a picture of the list over it for the eye and the mouse.
  In the game (the title's and the pause menu's OPTIONS) changes apply at once
  (`SettingsView::show` returns `Changes`; `State::apply_settings`): volumes, the renderer's
  effects, the window's mode and size and vertical sync, the camera; antialiasing when the
  game next starts. The frame rate limit (vertical sync off) waits in `about_to_wait`.
  Gameplay settings: single-player battles start at the game speed (not replays or the
  lessons), and new battles take their unit limit and HOW UNITS MOVE from the settings
  (`setup::new_rules`, a hosted game's `hosted_rules`; `Menu::take_settings`: the skirmish's page,
  Conquest, the lobby); a skirmish whose movement was changed on its own page keeps it
  (`KeptSkirmish::own_movement`).

* **The experience** (`ta_config::experience`): CLASSIC TA and TA REBORN are no modes but sets of
  ordinary settings, in nine parts (`Part`: the camera, the units' art, the worlds', light and
  effects, the interface, the mouse, the help in battle, movement, the unit limit). Which of them
  is played is told from the settings alone (`Config::experience`), so a setting changed against it,
  anywhere, makes it CUSTOM, and changed back no longer. What is a matter of taste or of the
  computer is not asked for: TA REBORN is any graphics level, skin and unit limit, and of the help
  in battle the icons, the ranges and the radial menu alone; CLASSIC TA is any limit up to 500.
  `choose_experience` goes to one of them, each coming back as it was left (`Experiences`, in the
  settings' file, holds only what differs from how it comes); `switch_part` turns one part, back to
  how the player had it. `note_experience`, after every change, remembers which of the two a mixture
  came from: what the marks of a change and RESTORE DEFAULTS go by (`as_it_came`), kept with the
  mixture while another is played. Chosen in the game's OPTIONS, all of it holds at once, the units'
  skins too (`State::wear_skins`: `Renderer::set_skins`, then `Scene::repaint` makes the units'
  models in them), but for the movement and the unit limit: those are a battle's own, from its
  start. A graphics level leaves a battle in TA's light as it is (`Graphics::unlit`,
  `Preset::apply`), so neither the first start nor the benchmark's advice takes CLASSIC TA apart.
  The benchmark itself always runs as TA REBORN.

* **Graphics levels** (`ta_config::Preset`): Low, Medium, High and Ultra set the options
  together (Low: no extra passes, the scene at 75% of the window's resolution through
  `Renderer::set_render_scale`, the interface drawn over it at full resolution; the composite
  scales a smaller scene up through a Catmull-Rom cubic kept within the four texels round it,
  `upscaled` in post.wgsl). On integrated graphics a level draws the battlefield at no more
  pixels than its budget (`Preset::pixel_budget`: 1080p's, 1440p's at Ultra; twice that on
  Apple's Pro chips, four times on its Max chips, eight on its Ultras):
  `Graphics::fit_render_scale` lowers its render scale on a screen of more pixels, a Mac's
  Retina screen above all (2.7 to 3.7 times 1080p's), when the level is picked (the options know the graphics' kind, `settings::Host::gpu_kind`; the
  launcher from `Hardware::detect`, which on a Mac asks `sysctl` for Apple's chip), and once
  for a settings file as the game starts with its window and device
  (`Graphics::fit_render_scale_once`, `graphics.scale_fitted`; where the scale is still the
  level's own: the launcher picks the first level before the game has a window, and a Mac's
  screen is not known to it). A render scale under the level's own still matches the level. A new
  settings file starts at Auto, and the first start (below) picks the level where the computer
  tells its card. Where it is still Auto (Linux, or AUTO chosen again in the options) the game
  opens the device first (`Gpu::open`), picks a level from its kind and name
  (`Preset::for_gpu`: dedicated cards High, recent integrated graphics and the Steam Deck's
  Medium, older ones and software renderers Low), saves it with the card's name, and only
  then builds the renderer (`Renderer::with_gpu`, `RendererOptions::msaa`: the largest sample
  count up to the setting that the device supports). Settings files from before levels
  existed read as Custom and keep their options. The launcher and the in-game options show
  the level the options match. 2x and 8x antialiasing need the device's adapter-specific
  format features (requested when offered); otherwise 4x is the most.

* **The first start** (`ta_config::hardware`): the launcher's or the game's, whichever comes
  first, while `Config::first_start` (the level Auto, `graphics.set_up` not yet marked).
  `Hardware::detect` looks at the computer: on Windows the graphics card with the most
  memory of its own (DXGI), the memory and the screen; on a Mac `sysctl`'s memory and
  processor, and an Apple chip's graphics; on Linux /proc's memory and processor. It also
  tells a handheld (`Handheld::detect`): a Steam Deck by any one of Steam's `SteamDeck=1`,
  the firmware's maker and model (`/sys/devices/virtual/dmi/id`: Valve's Jupiter or
  Galileo), SteamOS's `ID=steamos` in `/etc/os-release`, or its graphics' name ("AMD Custom
  GPU 0405" or "0932", Mesa's "vangogh"). The variables and files are read on Linux alone;
  the tests give them to `Handheld::detect_with`. `Config::set_up_for` sets the game up from
  it, all of it there: the level for the card (`Hardware::first_level`; Linux knows no card
  before the game opens one, so the level stays Auto for it), the screen's own size, full
  screen; on a handheld also vertical sync, the launcher maximised (`launcher.maximized`, from
  then on kept as the window is left), and under Linux the interface at the largest 5% step
  that leaves the screen the battle's 1024 × 600 points and the launcher's 940 × 600
  (`limits::ui_scale_to_fit`, `GAME_POINTS`, `LAUNCHER_POINTS`; the two share the setting:
  125% at a Deck's 1280 × 800, which the game's cap, `ui_zoom_for`, keeps whole). Windows
  enlarges a small screen's interface itself. Then `graphics.set_up` is marked, and the
  settings are the player's: a level put back to AUTO in the options is picked again as the
  game next starts (`Graphics::pick_level_for`, else from the card), the window left as it
  is; RESET ALL SETTINGS and the graphics' RESTORE DEFAULTS set up again.
  Inside gamescope, SteamOS's Game Mode (`hardware::gamescope`: `GAMESCOPE_WAYLAND_DISPLAY`,
  or `XDG_CURRENT_DESKTOP=gamescope`), the launcher opens full screen whatever its settings,
  pixel for pixel where gamescope would scale a window, and Steam closes it. That is never
  kept: on the desktop, where a launcher full screen could not be closed without a keyboard,
  it is the window it was.

* **A Mac's full screen** (`macos.rs`): the game's full screen is macOS's own (a space of its
  own, winit's `Fullscreen::Borderless`), where the menu bar comes down when the pointer
  touches the top of the screen and the Dock comes up at its edge, over the game, and the
  pointer over them leaves the window (edge scrolling stopped). While the window is in full
  screen the game hides both outright through AppKit's presentation options (`objc2-app-kit`),
  set whenever the window comes into view, takes the keyboard or changes size
  (`WindowEvent::Occluded`, `Focused`, `Resized`), as winit's later "borderless game" option
  does on coming into view: AppKit's own options return when
  the player comes back to the space, and options set before the space opens (as winit 0.30's
  `with_borderless_game` sets them) are those the system restores when it closes, leaving a
  window without its menu bar. Out of full screen, any hiding left over is undone.

* **A Mac's frames and its input** (`event_gap.rs`): winit 0.30 on macOS draws from AppKit's
  run loop's observer just before the loop waits. With frames asked for all the time
  (`ControlFlow::Poll` and `request_redraw` every time round), the loop found its own timer and
  wake-up waiting whenever it came to wait, and the window server's port, which brings the mouse
  and the keys, waited behind them: clicks took one to three seconds, or were lost (issue #154).
  So on macOS the loop waits after each frame (`ControlFlow::WaitUntil`), counted from the
  frame's end: three tenths of the display's refresh, between 1 and 5 ms (5 at 60 Hz). Events
  that come meanwhile are handled at once; captures and the benchmark do without the wait.

* **Colour-blind colours** (`gameplay.colour_blind`; `palette.rs`): player colours from a
  table after Okabe and Ito's palette (TA's red slot orange, green bluish green...),
  health bars blue-yellow-vermillion, the movement map and placement glows blue and
  orange. Units follow: with `detail.w` set, `unit.wgsl` draws a team texture from the
  white team's frame (its greys) tinted with the same table (`team_cb`). Purely what this
  player sees: games, replays and other players are unaffected.

* **Gamepads** (`gamepad.rs`, gilrs; `gameplay.gamepad`): each frame the pad becomes mouse
  and keyboard input before anything reads it. The right stick moves a cursor (from where
  the mouse is; the system cursor follows where the platform allows), A and B are the left
  and right buttons (given to `Input` unless over the interface, and to egui as pointer
  events either way, so menus work), the left stick adds to the arrow keys' pan, the
  triggers to the mouse wheel (zoom towards the cursor), the bumpers hold Shift and Ctrl,
  the d-pad strikes the group keys 1-4, Start Escape, and the other buttons strike actions
  by name (`Input::pad_action`, which `Bindings::pressed` honours whatever the keys are
  bound to). The F1 reference lists the layout (`gamepad::LAYOUT`).
  On the menus and over a battle's dialogs the d-pad, A, B and Start work the interface as
  keys (`ta_ui::pad`, shared with the launcher): arrows move the keyboard focus (Tab first,
  nothing having it), A is Enter on what has it, B and Start are Escape. The left stick is as
  good as the d-pad there, and either held goes on (`pad::Held`, at the launcher's pace; what
  was held as the page opened, the stick that panned the camera, waits to be let go). On a text field,
  which keeps the arrows for its cursor (`Context::text_edit_focused`), the d-pad goes on
  with Tab and Shift+Tab. egui leaves a control the keys move to where it is, out of sight in
  a list that scrolls: `pad::FocusFollow` sees the focus go (egui hands it over a frame after
  the keys) and asks for the control to be scrolled into view with an AccessKit
  `ScrollIntoView` request in the next frame's input, which every scroll area round it takes
  as the control is laid out (`pad::scroll_into_view`), keeping frames coming until the list
  is drawn scrolled.
* **The launcher's gamepad** (`apps/ta_launcher/src/pad.rs`, `gameplay.gamepad`): a thread
  reads the pads (gilrs, `next_event_blocking`) and wakes the window as one is used (an idle
  launcher draws nothing); readings are dropped, and nothing woken, while the window lacks
  the focus or a game runs (`Pad::listen`). `pad::State` turns them into egui's events in the
  input hook (`pad_input`): the d-pad and the left stick (a direction past 0.55, until back
  under 0.35) move the focus as in the game's menus, repeating after 0.42 s every 0.11 s;
  A follows the way the pad last moved (`State::pointing`, as the game's `pad_focus`): it
  clicks where the right stick put the pointer when the stick moved since the d-pad last moved
  the focus (or nothing has the focus), else uses what has the focus, else focuses the first
  control; B and Start go back; LB and RB turn the pages (`pad_pages`, taken by
  `shortcuts` as Ctrl+1 to Ctrl+8 are: not under a dialog); the right stick moves the pointer
  (and the system's, `ViewportCommand::CursorPosition`); the triggers scroll what is under
  it; X is Shift+F10 (a card's menu), Y Ctrl+F (the search), View F1 (the list of keys and
  buttons, with the controller's). Never in captures, films or tests.
  **Hints that follow the focus** (`ta_ui::tooltip::follow_focus`, on in the launcher only): the
  text given to `hover_tip`, `side_tip` and `disabled_tip` is kept for the control with the
  focus (`focus_hint`), and the footer shows it beside F1 while the keys or a pad were used last
  (`pad::note_input`, `keys_in_use`: a key, against a pointer moved over 3 points or a click).
  egui gives up a disabled widget's focus, so a ta_ui button drawn disabled (`ActionButton`,
  `glyph_button`, `play_button_width`) registers a **stand-in** (`tooltip::stand_in`): a widget of
  its own over it, from a `Ui` of its own on the same layer, sensing only the focus, named for
  screen readers as the button; Tab and the d-pad stop on it, Enter does nothing. Off, nothing of
  it happens: the game's menus and HUD are as they were.
  **Steam's on-screen keyboard** (`pad::SteamKeyboard`): in gamescope (SteamOS's Game Mode,
  `hardware::gamescope`) a text field taking the focus opens
  `steam://open/keyboard?XPosition=..&YPosition=..&Width=..&Height=..&Mode=0` (the field's place in
  pixels, as SDL's X11 backend asks for it) and losing it `steam://close/keyboard`; the footer says
  Steam+X brings it up, should that not work.
  **One search**: Ctrl+F on a page with no search of its own (Play, Profile, Benchmark, About)
  opens the Settings page's, whose results list what the launcher finds elsewhere over the settings
  (`ta_ui::settings::SettingsView::set_found`, `pages/settings.rs` `search_elsewhere`): its pages, by
  their names and what is on them, and by name its mods (the catalogue's too), maps and skins,
  three of each and then the rest in their library's own search. The game gives none.

* **Mouse buttons** (`gameplay.order_button`): the right button gives orders (the
  default), or the left one, as in TA's original interface. Then a click on our own unit
  selects it (a nanoframe, or a factory at work, with constructors selected is helped
  instead, and so, with Shift, is any building, which they are to mend: `Game::clicks_select`,
  `clicks::mending`; a click on the unit a factory is building is
  that unit's then, not the factory's round it: `pick_hit`), anywhere else it gives the selection the context order
  (`Game::context_order`, the right button's otherwise), and a right-click clears the
  selection or cancels a pending order. Ctrl+drag with the order button draws formations
  (Ctrl+right-drag orbits with left-button orders). The cursor, the F1 reference
  (`{order_click}`, `{order_drag}`, `{deselect}`), the tips and TA's side panel follow.
  `--demo clicks` clicks through both schemes and prints what happened.
  **On one of our units the right button opens its radial menu** (`gameplay.radial_menu`, on by
  default; `radial::Click::opens_menu`) where the click would not give an order: with the right
  button giving orders, when nothing is selected or the unit is in the selection (a move to where
  it stands); with the left button giving orders, where the right one only clears the selection,
  whatever is selected (a click elsewhere still clears it). Never over an order waiting for its
  click or a building being placed (the click cancels those). Holding the button on one of our
  units, the pointer still for `radial::HOLD` (0.32 s) opens it in every case (`hold_opens`; Ctrl
  and any movement leave the formation line and the camera's orbit alone). The player can keep
  the menu to the hold (`gameplay.radial_opens = "Hold"`, RADIAL MENU OPENS WITH in Controls):
  then a right-click always does what the button did before. Its own key (`radial_menu`, a
  middle click unless the player gives it another) opens it either way, and closes it again; a
  middle click on the open menu is the right button's in a menu not held open (back, a queued
  unit fewer). Watching (spectators, replays) any unit in sight has one: see through its eyes, follow
  it, read about it. A pad's B is the right button, so a tap or a hold does the same. The tips
  and the F1 reference say what the setting does (`tips::When`, `controls::radial_rows`).
  **Settings files**: the menu has been on by default since it came, so a file without
  `radial_menu` (written before it) has it on, a `true` is the default written out, and only a
  `false` is the player's own choice, kept through every load and save; a file without
  `radial_opens` opens it on a click or a hold, as it always did.
  What a click does to a unit under the pointer is worked out in one place
  (`game/clicks.rs`, `click_on`: land on a pad, load, attack, or help: repair or help build,
  guard, help a factory's production), which the click executes and the cursor reads, so
  the two cannot disagree. `--demo assist` (`TA_ASSIST_LEFT=1`) puts the Commander over a
  lab at work, with a constructor guarding it, and prints the cursor and the orders.
* **Turning the view**: `turn_view` (a right-drag) with the mouse, `turn_left` and `turn_right`
  (Ctrl and the arrows) and `tilt_up` and `tilt_down` by keys, Ctrl with the scroll keys or Alt
  with `drag_view` as well unless a binding of the player's has that chord (`App::update_camera`).
  A drag on a mouse button begins a click's few pixels from where that went down
  (`Input::dragged`), so a click never turns it a little; on a key it is the mouse moved with the
  key held. The right button gives orders at its click: while it turns or moves the view a drag
  of it gives none, and once that is on something else it gives them however far the pointer
  went (`Bindings::view_drags_with`). A button goes by the modifiers it went down with
  (`Input::down_modifiers`): Ctrl pressed or let go of while it is held makes no drag of a click,
  nor a click of a drag. The classic camera never turns.
* **Scrolling**: the scroll keys (the arrows), `drag_view` (a middle-drag), and the screen's
  edges (`gameplay.edge_scroll`: the cursor within 3 px of one, the window focused and the cursor
  in it; never in captures), at the scroll speed setting. On macOS over the battlefield, two-finger
  scrolling pans like a middle drag. winit supplies physical pixels, including momentum and the
  system's scroll direction. A pinch zooms about the pointer. Command-scroll keeps wheel zoom on
  devices that send precise scroll events but cannot pinch (a Magic Mouse). A mouse whose driver
  smooths its wheel sends precise events too, but none that begins or ends a gesture, as macOS
  marks a touch surface's (and their momentum's): it zooms as any wheel (`Input::camera_gesture`).
  The classic camera stops at the map's edges as TA's did (the
  part of the screen the interface leaves free shows the map up to its last column and rows
  TA showed, a map smaller than it centred); the perspective camera's focus stays on the
  map, and its eye above the ground: where the ground would reach it the eye rises, looking
  down a little more, just enough (`Camera::lift`, the player's pitch kept), and eases back
  down as the ground falls away.
* **Input**: nearly every key is the player's to change, and so are the mouse buttons but for the
  click that selects and the one that gives orders (`gameplay.order_button`). `ta_config::keys`
  has the actions by kind with what each begins with (`Keys::GROUPS`) and how a binding is
  written (`Chord`: "Ctrl+Alt+Shift+Key", a key by egui's name where a US keyboard has it,
  `MouseMiddle`, `Mouse4`...); the ones changed are kept under `[keys.bindings]` in config.toml,
  "" for no key. The options and the launcher edit them (`ta_ui::settings`). **The wait for a new
  key** is `ta_ui::keys::Capture`: to egui each modifier is a key of its own, pressed before the
  one it goes with, so the wait goes on past them; and egui-winit keeps the presses the clipboard
  answers (Ctrl+C, X and V, Shift+Insert...) to itself, telling the copy, cut or paste instead,
  so those are known by their key coming up, with the modifiers held at that (a paste with no
  text to paste is not told: then those held as the key comes up, or let go of a moment before).
  The right button is taken only where it can be shared (`Keys::takes_right_button`), and the
  game sees none of the wait's keys (`Input::claim_presses`). **In the battle** `keys.rs` has them
  as `Bindings`: an action is asked for with Ctrl and Alt just as its binding has them
  (`pressed`), a key held to scroll or drive whatever else is held (`key_held`), and of two on one
  key the one that asks for more modifiers goes first, where both are listened for
  (`Bound::over`: the app says where the player is each frame, `Bindings::place`, a battle, a
  unit's eyes, photo mode, the highlights, the map editor or the menu, and `Keys::listened_for`
  what is listened for there). On a button that also drags the view the other action is done at
  its click, where the button went down as a drag would (`Bound::drags`). With the classic
  interface a key the player chose goes before its page's own shortcuts (`Bindings::chose`). The
  numeric keypad's keys are the main ones' (`input::main_key`): egui cannot tell them apart.
  **What the game says of its keys** has `{action}` where the key goes and is filled in with the
  player's (`keys::fill`, `tip`, `parts`; `ta_ui::keys::fill` in the settings), without the words
  that name a key where there is none: the F1 reference (whose CHANGE KEYS opens the options at
  Controls), the tips, the cockpit, photo mode, and the tutorial, whose spoken lines are those of
  the default keys (another key, and the line is read, not said; `tutorial::REBOUND`). Not the
  player's to change: Escape, the mouse wheel, what Shift, Ctrl and Alt make of a click, the
  keyboard pointer's keys, the map editor's tools and a gamepad's buttons.
  Defaults: context right-click (attack, repair, guard,
  load, reclaim, move; aircraft on a repair pad land there). TA's own orders on TA's own keys
  (its GUI files' quick keys): M move, A attack, P patrol, G guard, S stop, D D-gun, C capture,
  R repair, L load, U unload, E reclaim, K cloak, F fire orders, V move orders, X on and off;
  TA Reborn's additions on Alt and the letter they would have taken: Alt+F fight, Alt+R
  resurrect, Alt+X extractors over an area, Alt+L the sight map, Alt+D the constructors' duty
  (see Duties). Ctrl+D self-destructs.
  Selecting: Ctrl+0-9 assigns a control group, 0-9 (or TA's Alt+0-9) recalls it (Shift adds,
  a double tap centres the camera), and a factory in a group puts what it builds there (TA
  3.1's squads); double-click selects every unit of that type on screen; Ctrl+A everything,
  Ctrl+C the Commander, Ctrl+Z every unit of the selected types, Ctrl+S everything on screen;
  TA's selections by category: Ctrl+B, F, M, P, R, V, W pick the units whose category says
  CTRL_B... (constructors, factories, mines, armed aircraft, radar, aircraft, armed units: the
  game data decides, so mods' units join in), and a Ctrl+letter no key uses picks a mod's own
  CTRL_ category. Ctrl+click with the order button is TA's force fire: the armed units attack
  whatever is under the cursor, ours included, or the ground (the cursor shows it while Ctrl
  is held); a Ctrl+drag draws a formation line instead. With orders on the right button,
  Ctrl+click with the left takes every unit of that type on screen when it is on one of ours,
  and force-fires elsewhere. Shift over one of our constructors shows every constructor's
  planned buildings, over a unit that cloaks the circle an enemy uncovers it in. `.` and `,`
  cycle idle constructors and factories; Backspace looks at the last attack; Ctrl+F6-F9 store
  camera positions, F6-F9 recall them; Enter chats (Shift+Enter to allies); H shares
  resources and units with an ally; the backtick steps through when health bars show; Space
  or TA's Pause key pauses; Ctrl+Shift+S quick-saves. TA's function keys: F1 tells about the
  selected unit or the one under the pointer (`Game::unit_info`, drawn by `hud/info.rs`: cost,
  build time by its usual builder, health, movement, sensors, weapons, economy, abilities; as tall as
  it needs, in two columns where one would not fit between the bars over and under the battlefield;
  with nothing to tell about, the controls reference, `controls.rs`: a sheet of the keys as they are
  bound and the mouse, its sections side by side in up to four columns, each with a tab), F2 opens the
  menu, F3 looks at the
  last attack (Backspace too); the map overlays are on Alt+F2 (movement), Alt+F3 (heights),
  F4 (metal) and Alt+L (sight). N looks at the next of our units off the screen, in turn (of
  the selection, if any); Delete clears the messages and the chat (TA's F12, which here takes
  a screenshot). Dragging while placing a building lays
  out a row of them. While a building is placed, the cells of the ground it will take show as TA
  showed them, under the ghost and each site of a row and nothing round them (`hud::footprint_cells`:
  each 16 px cell a square on the ground or the sea, a little in from its edges and edged dark, green
  where the building may have it, amber where its builder clears a tree, a rock or a wreck away first
  and red where it may not have it, `palette::allowed_rgba`/`cleared_rgba`/`blocked_rgba`; which is
  which is `Sim::placement_cells`, a `SiteCell` each, all barred where the site will not do as a
  whole, a geothermal plant off a vent, and the game bars those of other constructors' plans:
  `Placement::cells`; what the clearing pays is said over the ghost, `Placement::clears`); Shift's
  squares round the plans are their outlines
  (`hud::plan_on_ground`). T follows a unit, Alt+click pings.
* **Models** are drawn with back faces culled, as TA did (its 3DO models are consistently
  wound; drawn double-sided, the undersides of ground plates and the insides of shells
  showed as black or wrongly textured faces). Shadows and ambient occlusion still use both
  sides. So a piece whose only face is a flat untextured quad facing down is not drawn at all
  when it is the root (the Core Mine's unflagged selection plate) or lies on the ground (TA:
  Escalation's Commanders' `flip`, 108 units square: its shadow fell in black wedges where the
  ground dips and its contact occlusion darkened a square round them), `unflagged_ground_plate`.
  A wreck's (a feature drawn from a 3DO) leaves out the plate among its root's faces too
  (`model::flag_ground_plates`, as `features.rs` loads it): a flat, untextured four-cornered
  face facing straight down, on or under the ground, spanning half the model each way, flagged
  as its piece's selection plate (a copy of a flagged one emptied). 23 of TA's wrecks drew theirs,
  black and footprint-wide: given its back by `halves::give_backs` (debris lies lower than it, so
  it was not at the model's foot), each was a large black square at its wreck's base, and
  darkened the ground round it (`wreck_ground_plates_are_left_out` lists them).
* **Checking every unit**: `--demo gallery` puts every unit type on show, finished and
  switched on (`TA_GALLERY=<page>`, `TA_GALLERY_SIZE`, `TA_GALLERY_UNITS=a,b`);
  `TA_GALLERY_ACTION=produce|patrol|build` sets them working; `TA_GALLERY_TOUR=<dir>`
  photographs each one close up and exits. The `unit_scripts` test runs every script
  through a unit's life and reports script-engine warnings and pieces flung off. The
  `animation_scan` test plays every unit through its animations (built, switched off and
  on, moving, aiming at four headings, building or producing) and judges the pieces against
  the model's geometry: carried across its middle by moves, far out of its footprint, into
  their mirror-image partner, through each other, a hull into the ground, a turret not
  pointing where it was told. It ranks the units and fails on what isn't TA's own; its
  `script_conventions` re-derives the sign of each script axis from the scripts
  (FORMATS.md), and its `recoil_scan` fires every unit's guns near and far, every tick, and
  lists what their recoils pass through as the scripts move them (aims leave guns' recoils
  out of the main scan: a barrel sliding into its turret is what a recoil is).
* **TA's art, enhanced while loading** (nothing is shipped): upright feature sprites
  (trees, rocks) keep the distance to their outline in alpha (`add_gaf_outlined`, pushed a
  third of a texel out so one-texel twigs survive), so their edges stay smooth up close and
  are anti-aliased with MSAA (`outline_mask`, common.wgsl); unit textures smaller than a layer are
  doubled with Scale2x on their palette indices (`model.rs`) instead of blown up into
  blocks, after a stray pinkish edge row many of them have is given the colours inside it
  (`mend_edges`: faces map their texture edge to edge, so it showed as a line).
* **The battle's interface** (`hud.rs`, the modules under `hud/`; TA's own is `hud_classic.rs`) stands round the
  battlefield as TA's does, nothing of it over the ground: a column down the window's left edge and a bar over and
  under the battlefield, steel conduits between them (`Hud::surround`). Where every part goes is worked out in one
  place without drawing (`hud/frame.rs`: `Frame::of(screen, &Asked)`, tested over every window from 1024×576 to
  3840×2160 and every selection): the column a sixth of the window's width at the most (204 to 288 points), and what
  the column holds by what is chosen. The battlefield's own room (`frame::view`) is what the camera is centred on
  (`Hud::free_view`, `App::battle_picture`), what overlays are laid out in (`Clearance`) and clipped to; the column and
  the bars take the pointer from it as TA's panels do.
  * Its ground is the etched wall of the interface's look (`steel::cool_wall`), or a mod's theme's pictures
    (`hud_skin.rs`: `Ground::{Column, Bar, Foot}`, `panel_texture` and `bar_texture`); its screens are dark glass in thin
    conduits (`hud_skin::screen`), its buttons worn steel plates (`hud_skin::plate`, `hud_icons::{standing_plate,
    word_plate}`), what is on lit green under its letters.
  * **The column** (`hud/column.rs`), from its head: the map in a steel frame, its shape the map's; ORDERS and BUILD, two
    plates that turn what stands under them (BUILD dim for what builds nothing; a builder's opens at BUILD, and which
    was left is kept for each kind, `Hud::telling`); what is left of the wall, with the side's sign embossed in it where
    84 points of it are free (`Hud::wall_sign`: the Arm's and the Core's, original drawings); and at its foot the chosen.
  * Under **ORDERS** (`hud/order_block.rs`): the standing orders a plate each across the column (`standing_orders`:
    fire, movement, formation, the switches, duty; the setting in words and a lamp for each setting it has, the one it is
    at alight, one on each for a mixed selection; a click or its key sets the next), and at the foot of the wall the
    orders in words, two across, each with its key (`Hud::order_words`): those the selection can be given
    (`orders::available`), a long name in smaller letters, then on two lines, and its key left out where the
    word has no room beside it. UPGRADE is among them where the selection has a unit that upgrades in place, its tip the
    unit it becomes, its price and time (`orders::upgrade_tip`, `Game::upgrade_selection`, Alt+U, Shift queueing the step
    after; the progress an amber bar under the unit's health). The plates answer what is done with them (`Answers`): one
    lights for a moment as its order goes out, by a click, a key or a click on the battlefield, and one whose setting
    changes lights its words.
  * Under **BUILD** (`hud/deck.rs`): what the selected builder makes, grouped by `Purpose` on plates in rows of two (a
    factory's three abreast), the pictures under them three across at the least and more where that shows them all
    (`BuildGrid::fit`; on pages when they do not all fit), their costs along their feet; a picture fills from its foot as
    its unit is made, and a light crosses it when it is done (`glint`). Under those the orders again, small, each a picture
    and its key: two rows of six where each always has the same place (`orders::places`: an order the selection cannot give
    leaves its place empty, so that the others stay where the hand knows them) and a row of the standing orders. The glyphs
    are `hud_icons.rs`'s (original art drawn by `tools/hud/icons.py` into `apps/ta_game/hud/icons.png`: one row of the
    atlas per pixel size, since egui's wgpu renderer has no mipmaps, the row nearest the size on screen drawn on whole
    pixels); every setting has one of its own (`orders::FIRE`, `MOVEMENT`, `FORMATION`, `CLOAK`, `SWITCH`), which the
    radial menu has too, a mixed selection another.
  * **The chosen** (`hud/chosen.rs`), at the column's foot: one kind's portrait on lit glass, its rank and its F1 key over
    it, its name, how many and what it is doing under it (`activity`, read from its build job and first order); several
    kinds, a picture of each with its count (a click keeps only that kind, Shift+click drops it). Over it, for a factory, a
    constructor or a transport, its queue in a strip (`Hud::queue_strip`): a click builds one next, a right-click drops it.
  * **The bar under the battlefield** (`hud/foot.rs`): the chosen one's name, health, what it makes and uses of metal and
    energy a second now, all of it together (`Sim::unit_flows` summed, as TA's unit bar gives the first unit's), and its
    figures at a glance (`info::summary_figures`); of several kinds, the switches that narrow the selection down, each with
    how many it would keep. What does not fit is left out whole, the least needed first (`card::keep`). At its right end
    the player's units by `Group`, a picture and a count each (the Commander's its health): a click selects them, a
    double-click looks at them. The numbered control groups stand over the bar at its left, the chat over those.
  * **The bar over it** (`Hud::top_bar`, `hud/top_bar.rs`, `hud/economy.rs`) holds the economy: for metal and for
    energy its name, a gauge of what is stored, under it the amount and the store's size or a warning (STALLING, FULL,
    EMPTY IN n S), and beside it what comes in (green) and what is spent (red when it is more), the figures counting
    rather than jumping (`hud::chase`; a rate that only trembles from tick to tick stands still, `economy::settled`);
    then the units, the wind, the clock and how many builders and factories stand idle; at the right end MENU, MAP (the
    overlays), SHARE with allies, the pace and the connection. Each part at the left keeps a place as wide as it can come
    to be (`Says::most`: the widest figures, every warning in the language in use), so that nothing moves as figures
    change, and the bar shows as much as those places leave room for beside the right end (`top_bar::fit`, a test of
    every width, language and unit limit): a narrower one gives up the wind, then the clock, the stores' names and so on,
    in the order of `Tier` (a tip tells what is left out, `Says::left_out`); before those go, the right end says less
    (`Ends::width`, `short`: MAP without its overlay's name, the pace as a figure). A click on either store opens the
    economy's panel under it (`Hud::economy_panel`): the charts (`EconomyTrend`: a sample each game second, the mean of
    that second's frames, three minutes kept, sampled in `Hud::draw`), the battle's tally and what is under
    construction; a click elsewhere closes it.
  * **Watching** (a spectator, a replay) the column has the map, the chosen and the groups, no orders; the replay's or the
    spectator's controls stand in the middle of the battlefield's room over its foot, in as many rows as its width asks
    for (`Hud::controls_at`).
  * **Our allies** (`hud/allies.rs`): a screen of theirs under the top bar's right end, a row each with their colour,
    their army and their Commander's health, or UNDER ATTACK while they are; as many as the battlefield is high for,
    those under attack first, then "+2 MORE"; and SHARE (key `share`, H), beside it: the ally picked once, the amounts and
    one button for the selected units.
  * **Where a unit goes** (`hud/domain.rs`), as Forged Alliance's build icons tell it: every
    portrait in a build menu (the column's, and the radial menu's rings of buildings and units)
    stands on the ground of its `Domain`, in place of the gunmetal: grass for land, water for the
    sea, the two split on the diagonal (land at the top left) for both, sky for aircraft. The
    domain is the simulation's reading of the unit (`Domain::of`, one function): an aircraft
    (`Locomotion::Air`, seaplanes too) the air, a hovercraft both, a ship or a submarine
    (`Locomotion::Naval`, those that go up a beach too: `defs::is_ship`, `defs::goes_ashore`) the sea; a
    unit on the ground both when its movement class (as
    `MoveSpec::for_type` reads it, its own `MaxWaterDepth` with none) lets it go at least
    `DEEP` (50) under the water, else land: TA's wading classes go 12 to 23 deep (the mods' up to
    27), its amphibians' 100 (the Commanders and their decoys, the Triton and the Crock, the
    Pelican and the Gimp, the crawling bombs), the mods' 255; a building as its placement
    (`World::placement_error`) has it: any `MinWaterDepth` the sea (yards, seaplane platforms,
    tidal generators, sonar, floating towers, the underwater extractors, storages and fusion
    plants), a `MaxWaterDepth` of `DEEP` or more both (none of TA's; the mods' mines, storages and
    plants that stand anywhere), else land (the air repair pads and the Core's fusion plant may
    stand in a pixel of water, the mods' buildings in up to 18). A factory goes where it stands,
    whatever it makes (an aircraft plant on grass). `Upright` and the `Amphibious` of TA's seaplanes play no part. The lists are ordered by
    it (`domain::menu_order`, a stable sort): land first, then both, then the sea, then aircraft,
    each group in the menu's own order (TA's pages and download entries, `GameData::build_menus`);
    neither the player nor a mod has another way to order a menu. The list is the unit's own menu
    (`Unit::build_options`: what its enhancements add, ordered with the rest), and a factory that
    upgrades in place offers the unit it becomes first, on its ground, stamped UPGRADE
    (`upgrade_tile`); the ENHANCE tab's pictures keep their own. A picture with a ground of its
    own keeps it: TA's `unitpics` (the classic interface, a portrait not drawn yet) and the Supreme
    Commander factions' build pictures (`own_picture`: their game's icon on its frame). The
    grounds are original art drawn by `tools/hud/grounds.py` into `apps/ta_game/hud/grounds.png`
    (the four side by side at 192 pixels, in the order of `Domain`), brought down to six sizes as
    they are first drawn (no mipmaps in egui's wgpu renderer), each drawn from the smallest at
    least about as large as it is shown.
* **Radial menu** (`radial.rs`, drawn by `hud/radial.rs`): the ring of a unit's choices round the
  pointer, for the mouse, the keys and a pad. What it offers is `radial::entries`, from the same
  list of orders as the command plate (`orders::available`) and the standing orders: a tower's
  attack, stop, Perspective, firing mode and self-destruct; a factory's queue (a ring of the units
  it can make, with their pictures and costs, a click queuing one, Shift five, a right-click one
  fewer), repeat, stop and the routes its units take; a constructor's build (its buildings by
  purpose, then the buildings), repair, reclaim, guard, its duty (a ring of the duties, `Menu::Duties`,
  the one the constructors are on lit); a fighter's move, attack, fight, patrol,
  stop and its fire and move orders; what does not fit the nine places of a ring goes on a page
  after it (MORE). Firing modes and the rest open rings of their own (the middle goes back), and
  self-destruct asks once more on a ring of its own (CANCEL or SELF-DESTRUCT; while the count runs
  it cancels at once). Each choice shows its key, and the key makes it. The menu's choices are the
  selection's, so opening it on a unit that is not selected selects it (in a selection, makes it
  the first). The pointer picks by direction (`radial::pick`: the first choice straight up, the
  rest clockwise, nothing at the middle or well away); held open, letting go over a choice
  makes it; opened by a click, a left click makes it, a right click goes back, then away, or
  takes a queued unit off (`radial::released` is the whole table, tested). A pad's left stick
  lights the choice it points at, the d-pad steps round the ring, A makes it, B (the right
  button) and Start (Escape) go back. It covers the screen's pointer while it is up
  (`Hud::radial_menu`), keeps inside the battlefield the interface leaves free (`Hud::free_view`;
  the cursor moves with it) and goes when its unit does, or when Perspective, photo mode or a
  dialog takes the screen.
  **How it looks** (`hud/radial/shape.rs` cuts the shapes, `hud/radial/paint.rs` paints them; the
  light is from the top left, as the icon atlas's): each sector is tessellated as a grid
  (`shape::Sector`, its sides parallel to the gap between neighbours, its corners round), so every
  vertex has its own light: a dome-shaded face with the interface's grain laid in its own shape, a
  chamfer lit on the sides that face the light, a shadow. The plate under the pointer (or the
  stick) is green glass alight, risen over its neighbours, with a glow and its key lit; what is set
  (`Entry::lit`) has a green line along its inner edge and a lamp; the danger tone (self-destruct) is red;
  a choice that would do nothing now (`Entry::disabled`, with its reason as its hint: nothing to
  stop, nothing loaded) is dull and inert (keys and clicks leave it alone). Round the ring runs a
  steel rim with a rivet between the plates, lit over the plate that is lit; in the middle the
  unit's picture on a seat of steel with its health round it and its name (the selection's, with
  its health summed); in a ring opened from another, a small dial of the ring before with the plate
  it came from lit (`Radial::places`), the ring's name (`radial::ring_name`) and, where a ring has
  more than one page, a dot to each (`radial::paging`). A unit or building is a picture with its two
  costs along its foot, as in the build menu (`Entry::cost`, `paint::Tiles`): one size on every plate of
  its ring, as large as lies on each of them (`tile_side`), a queued count on a roundel in its corner, its
  name in the line under the ring. What leads to another ring has an arrowhead at its outer edge, clear of
  its words (`arrow_turn`). An order's words stand over its glyph round the top of the ring and under it
  elsewhere, in capitals and whole (`words_on`): a little to the side where a slanting plate has more room
  there (`word_box`, `Sector::holds`), smaller, on two or three lines between its words, and broken in a
  word only where nothing else fits (a test of every language's words on every plate). The ring keeps
  under the top bar and inside the window (over the column too: while it is up every click is its own).
  **How it moves** (`radial_motion.rs`: no egui, no drawing; `hud/radial.rs` puts it on the screen):
  everything is a function of the seconds since something began, or a spring moved on by the exact
  solution of its equation (`Spring::step`), never of a count of frames, so a frame every 4 ms and
  every 33 ms draw the same pictures and a capture on `TA_CAPTURE_FPS` draws what the game does. The
  ring unfolds a plate at a time from the top (`coming_in`, `Change::Open`), each swinging in from
  before its place; the plate under the pointer or the stick rises on an underdamped spring, its key
  lit and the rim's lamp with it, and a bead of light rides the rim to wherever the choice has gone
  (`Anim::follow`; the short way round); the line of words under the ring slides and crosses over to
  the new words; a choice made presses its plate in, with a brief flash (a queued unit's count
  pops); one that would do nothing shakes. A ring opened from another unfolds from the plate that
  opened it, the nearest plates first, as the ring before folds into the middle (`Change::Into`,
  `going_out`; the ring before is kept as a `Scene` while it goes), and going back is the reverse
  into the plate it came from (`Change::Back`; a stick keeps its place there: its focus is on that
  plate); the pages of a long ring turn like a dial (`Change::Page`) with the dots of the hub
  following. The menu closes by folding into its middle while it drifts towards the pointer
  (`closing`, `closing_pull`: two fifths of the way, at most 70 points, and not when a stick or the
  keys drove it), or, when a choice was made, that plate swells, flares in a ring of light and goes
  last as the others let go: and the game has its pointer back from the first frame (the menu is
  let go of at once; what it showed is `View::fade`, drawn without taking input). With **reduced
  motion** (`ta_ui::motion::still`) nothing travels, swings, sinks, shakes, swells or slides: plates
  fade in a twelfth of a second, the words cross over, the health figure and the lights are there
  at once (`Timing::REDUCED`: `travel` is 0, and `plate_looks` and `going_looks` scale the press's
  sink, the shake and the count's pop by it), and a refusal is a red tint of the plate in the place
  of the shake (`Look::warn`); with **reduced flashes** (`ta_ui::motion::reduced_flashes`) the ring of
  light, the press flash and the bead's halo are left out and the glow and the tint are dimmer
  (`paint::Space::calm`). The menu asks for frames only while something moves (`Anim::busy`).
  `TA_RADIAL=<unit type>` opens it on a unit in captures (`TA_RADIAL_AT`,
  `TA_RADIAL_RING=fire|move|more|build|buildings|units|confirm|duty`, `TA_RADIAL_HOVER=n`).
  **Adding a choice**: what a unit's ring holds is a list of `radial::Choices`
  functions for its `Role` (factory, defence, builder, fighter; the unit the menu is on says which),
  each an `Option<Entry>` that is `None` where the selection cannot make it, so a new choice is
  one function there and a line in the lists that have it (the ring pages itself past nine); one
  that opens a ring of its own adds a `radial::Menu` (its choices in `radial::entries`, the words
  for the middle in `radial::title`), one that does something adds an `radial::Id` done in
  `Game::radial_pick`.
* **Cursors** (`cursor.rs`): TA's animated cursors from `anims/cursors.gaf`, chosen by
  `Game::cursor_kind` (the pending order's, else what a right-click would do there, from
  `game/clicks.rs`: the wrench over what the selected constructors would repair, help build
  or assist, a factory's production included; the shield for standing guard; TA's air-strike
  sight in place of the attack sight when the units that would attack are all bombers,
  `clicks::bombers_only`); the system cursor is hidden in battle. Over the interface the pointer's
  own, but over a unit's mark on the minimap that an order given there would aim at
  (`Game::minimap_target`, from the same account as the minimap's click: the armed command's unit,
  or the enemy a click with the order button attacks), that order's, the mark ringed in its colour
  (`Game::minimap_aim`, set as the minimap is drawn). Which button looks there and which orders is
  `minimap/buttons.rs`'s, by `gameplay.order_button`: with the right button the left looks (a drag
  with any button scrolls) and the right orders, an armed command taking either; with the left
  button (TA's left-click interface, its manual: the right button finds a location on the
  Mini-Map) the left orders, a click or a drag let go of, and the right looks, the left looking
  too while nothing of ours is selected; the companion's map takes its clicks the same way.
* **Classic interface** (`hud_classic.rs`, its data in `hud_classic_art.rs`; setting
  `gameplay.classic_interface`, hidden `--classic-ui` for captures): TA's own panels in
  place of ours, built from its interface data and scaled from its 640×480 layout to the
  window height (from the taller screen a mod's side pages reach, `Art::layout_height`:
  TA: Escalation's and Total Mayhem's 768, where their twelve build places, page arrows and
  orders fit). The side panel (PANELSIDE of the side's `intgaf`) holds the minimap and
  the selection's GUI page: the builder's build menu (`guis/<unit><page>.gui`, pages and
  places rebuilt with download entries by `Art::menu`, as many places a page as its own
  buttons lay out, `hud_classic_art::Grid`), the orders page
  (`guis/<side>gen.gui`) or, with nothing selected, the main page (score, ALLIES, SHARE,
  OPTIONS). The resource and unit bars put their readouts where `gamedata/sidedata.tdf`
  says, in TA's fonts (`ta_formats::fnt`). Buttons call the same `Game` methods as the
  modern HUD (TA's MOVE, REPAIR and LOAD are `CommandMode`s of their own); fight,
  resurrect, factory repeat and self-destruct get plain buttons in the places a page
  leaves free. Wider windows repeat the bars' plain ends. Its art is made for the screen
  (`hud_classic_scale.rs`, on the player's own files, kept in memory), at the size each
  piece is drawn and on whole screen pixels (egui's renderer has no mipmaps): smooth by
  default, each picture doubled by directional cubic convolution (DCCI: a new pixel
  interpolated along the direction the picture varies least, a direction chosen only at an
  edge, never in the grain of TA's metal), resampled to its size and its edges steepened
  back to about a screen pixel (build pictures, renders, more gently); TA's one-bit letters
  doubled the same way as fields whose half-way line is their outline, drawn anti-aliased at
  the nearest quarter pixel (TA's even spacing at 2.25 screen pixels to one of its); the bars
  smooth ramps. ORIGINAL PIXELS (`gameplay.classic_pixels`; `TA_CLASSIC_PIXELS=0|1` for
  captures) keeps TA's square pixels instead, evenly sized (the screen pixels on a seam
  shared by area).
* **Time of day** (setting `graphics.time_of_day`: TA's day, dawn, dusk, night, or a day and a
  night every twenty minutes of play, from the game's clock so replays and rewinds see the
  same sky, `daylight::cycle_hours`: nights pass three times faster than days;
  `TA_TIME=<hours>` for captures): the renderer's time of day, and at night the lights of
  `night.rs`: a floodlight over every finished building (sized to it), a green glow over
  factories that are building, running lights on units (brighter on the Commander) and a
  red beacon blinking on aircraft, the lanterns, lit windows and decorated firs of TA Reborn's
  festive features (`rebornlight`, `FeatureView::night_lights`), all fading in as the sun sets;
  and over their racks of fireworks (`rebornfireworks`) shells climbing on trails of sparks and
  bursting in colours, their flashes lighting the snow (`effects_fireworks.rs`: seen, not
  simulated). The map editor keeps TA's
  light.
* **Battle highlights** (`highlights.rs`): `Game::tally` notes every unit destroyed (its cost
  in metal plus energy / 60, where and when), nuclear strikes and fallen Commanders (worth
  extra), from live ticks and catch-up alike, and every 600 ticks keeps a copy of the game:
  `Sim` and the `SkirmishAi`s are `Clone` (a copy plays on bit for bit: `ta_ai` test
  `snapshot`), and `World` shares its static terrain tables through `Arc`, so a copy is 2-3 MB
  and takes about a millisecond (a battle of 20,000 units: about 95 MB and 20 ms, its units
  copied on all cores; the searches' scratch is shared with a copy, and the AI's remembered
  answers start afresh in it). Each copy is worth the losses 4 to 30 s after it; beyond a memory budget (160
  MB, 6 to 30 copies, but no more than 384 MB for the 6 and 2 at least) the least worth goes.
  `Tally::moments` picks the costliest fights (losses within 520 units and 15 s of the
  costliest, greedily, at most 7, none under 350 metal; the losses looked at by box of that
  reach), each from 4 s before its first loss (at most 16 s), a strike from 7
  s before it and a Commander's fall from 8 s before, merged and in order.
  `Transition::Highlights` starts the battle's replay (the live battle is archived; a
  multiplayer session is left) with a `Reel`: for each moment `Game::restore` puts back the
  copy before it (the replay's orders from there, effects and particles forgotten), the
  replay fast-forwards to the moment's start behind a title card, and the camera circles
  the fight (perspective, pitch 0.72) while it plays, at 0.35x around a strike or a fall.
  The HUD, overlays and icons step aside for letterbox bars, a caption and NEXT / LEAVE;
  Escape goes to the end panel (WATCH AGAIN, the whole battle, main menu).
* **Chat and cheat codes** (`chat.rs`): Enter opens the chat line in any live game
  (`Game::open_chat`; `chat_fresh` keeps the Enter that opened it from sending it). Lines
  go through the host in multiplayer and straight onto `chat_log` in single player, as
  `ChatLine`s in the speaker's colour. A line starting with `+` is one of TA's commands
  (`ta_command`, any game: the sharing switches, `+contour` the heights, `+sharemapping`,
  `+shootall`, `+switchalt` and `+clock` answering how TA Reborn does what they did, and what
  only changes this computer: `+showranges` (every range with Shift held, `hud/ranges.rs`; for
  the session, as TA kept it nowhere), `+noshake` (for the battle; SCREEN SHAKE in Accessibility,
  `gameplay.screen_shake`, keeps it off for good), the music's `+cd...` (`MusicRequest`) and `+sing`,
  singing acknowledgements, `GameAudio::sing`, a note of the Ode to Joy each) or a cheat code
  (`cheat_code`: TA's `+atm`, `+nowisee`, `+radar`, `+doubleshot`, `+halfshot`, `+view`,
  `+control`, and `+god`, `+instant`, `+unlimited`, `+heal`, `+elite`, `+kill`, `+unlock`,
  `+win`, `+spawn`, `+missions`); the answer goes on the chat in green. Cheats that change the battle are
  `Command::Cheat`s (see the simulation); the others only change this computer's view
  (`ViewCheats`: `Reveal` makes `viewer()` see everything or through another player's eyes,
  or `seen()` put every hidden unit on radar), but for `+missions`, which opens the campaigns'
  missions (`Game::unlock_missions`; the app keeps it with their progress) and is no cheat of
  the battle's. Cheats need `Game::cheats_available` (live, not multiplayer); the
  cheat panel (`hud/cheats.rs`, key `cheats`, Ctrl+Alt+C, or the pause menu) has them all,
  and a spawn tool with a searchable list of every unit type (mods' too) whose clicks
  place units (`spawn_tool_input`), on two tabs, the battle's rules and its units. The end panel says
  CHEATS USED.
* **Computer players talk** (`chatter.rs`, setting `ai_chatter`, ENEMY TRANSMISSIONS): in single-player battles
  but campaign missions, each enemy computer player is a persona: a manner from its side
  (Arm officers correct, Core intelligences cold, a third side or a second of a kind brash),
  a name and a title (`Temper::title`: FIELD COMMANDER, MACHINE INTELLIGENCE, MERCENARY).
  They greet, answer the player's lines (hello, gg, taunts, questions, asked to surrender,
  who they are, where, how they are doing by their kills and losses, what they build, how
  many units they have, truces, compliments, help), cry foul at cheats, and taunt all battle
  long (`look_more` and events): first contact, the player's buildings they destroy and their
  own factories lost (`SimEvent::UnitDestroyed` carries the owner), costly units lost either
  way (700 metal and up, mobile), experimentals finished and destroyed (4000 metal and up),
  units the player captures (`UnitCaptured`), their last stand (factories all gone), the
  player's economy dry two looks running, the player's Commander under their fire below half
  health, armies twice the other's, the minutes (10, 20, 30, 45, 60, 90), Commanders lost,
  big battles, nuclear launches, defeat or victory. Lines with placeholders (`{unit}`,
  `{minutes}`, `{name}`, `{units}`) go through `tf`; a recurring kind of remark waits `AGAIN`
  (150 s), a talker keeps quiet 20 s between unprompted remarks, and an answer waits its turn
  behind one being typed. The personas remember the player (`rivals.rs`: `rivals.toml` in the
  player's folder, battles won and lost by name, the 64 last met): one met before comes back
  one battle in two, greeting the player by who won their last (`RematchWon`, `RematchLost`);
  `Chatter::decided` keeps the record as the battle is decided, in runs that keep records
  (`profile_progress::ordinary_run`; captures set `TA_RIVALS=won|lost`, never kept). Their
  lines come in as transmissions (`hud/comms.rs`): a card at the top left of the battlefield
  (under a goals panel; the messages column keeps clear of it) with their Commander's portrait
  on a little screen (scan lines, a refresh band, static while the link is made and as the
  words begin, a glitch now and then, the signal's bars), their name in their colour, title and
  side, the words typed out at 42 a second and held to be read, the voice's trace under them.
  While a line is "typed" (`Chatter::typing`) the card shows the link being made; one card at
  a time, the rest queued (`Game::transmissions`). A mod's sides may speak in a way of their own
  (`chatter/*.toml`, `ta_data::chatter`: names, a title, lines by the moments' keys; `Manners::read`
  as the battle is set up, `draw` gives each computer player the way heard least so far of those its
  side may have) and come in on a card of their own (`[TRANSMISSION]` in the side data,
  `ta_data::transmission`). The chat keeps the lines in its history but
  not on the screen's log (`ChatLine::title`). The setting off mutes them at once, mid-battle
  too (`Chatter::set_muted`: nothing is queued or said, though they go on watching the battle,
  so turned on again they take it up from there with no late greeting), and takes their cards
  off the screen (`Hud::hush_transmissions`, lines marked `ChatLine::persona`); a scenario's
  story still comes in. A battle begun with it off has them muted from the start, and their
  record is kept only where they said something (`Chatter::heard`). Everything here is local
  and changes nothing in the battle.
* **TA's interface sounds** (`Game::ui_sounds`, events of `gamedata/allsound.tdf` played by
  `GameAudio::play_interface`): ADDBUILD and SUBBUILD (`produce`), OKTOBUILD and
  NOTOKTOBUILD (placing), CREATESQUAD and SELECTSQUAD (groups), SelectMultipleUnits (a box),
  SPECIALORDERS (an order key), SETFIREORDERS, SETMOVEORDERS, IMMEDIATEORDERS (on/off,
  stop), OUTOFRANGE (`OrderFailed` "out of reach"), TREEBURN (`FeatureIgnited`), NOMETAL and
  NOENERGY (`resource_alarms`: a store dry while spending, 30 s apart) and "Victory
  Condition". A frame with one of them drops the widgets' generic click. Shift over a mine
  (`kamikaze`, static) draws its trigger circle (`kamikaze_distance`) and its blast's (the
  `SelfDestructAs`/`ExplodeAs` weapon's area), and over a constructor TA's squares round the
  queued buildings (green: the selection's; blue: the others'). Demos `mine`, `plan-squares`.
* **Jukebox** (`jukebox.rs`, key `jukebox` J, the title footer, `--open jukebox`): TA's tracks
  by their part in the default playlists (`ta_track_name`), the player's own by their tags
  (`ta_audio::tags`: ID3v2, Vorbis comments, RIFF INFO; else the file name), a click plays
  one (`MusicRequest::Track`), back (`MusicPlayer::previous`), stop, play, next, and how the
  player's music plays (`ta_config::UserMusic`: off, mixed into the peace, battle and menu
  playlists, or in their place; victory and defeat stay TA's). The player's files
  (`ta_config::music_files`: MP3, Ogg, FLAC, WAV, M4A in `music` in the settings folder and
  `Audio::music_folder`) play as `file:` paths, which the decoder streams from disk.
  Titles and durations are read on a background worker; rescanning invalidates metadata for
  files changed in place and ignores the old worker's replies. Custom-file duration probes
  seek through the container without reading its entire audio payload. Each soundtrack beside
  TA's (a folder of `music/` with its `soundtrack.toml`, read by `ta_data::soundtrack::read`:
  Supreme Commander's, where its mod is on, docs/SUPCOM_MUSIC.md, `music/supcom/*.flac`; a mod's,
  docs/MODDING.md) has a section of its own under its name (`GameAudio::jukebox_soundtracks`),
  Forged Alliance's tracks by their parts (`fa_track_name`), another's by their files' names.
* **Soundtrack** (`audio.rs`, Options, SOUND: SOUNDTRACK, `ta_config::Soundtrack`): the playlists
  are TA's (`GameAudio::ta_music`: the player's `music.toml`, or the game's, with the parts of the
  soundtracks that play in its place, `replaces_ta`, for the player's side where they name
  sides), or made by `audio::soundtrack_music` with the other soundtracks' tracks (Forged
  Alliance's, mods'): their building themes at peace, their battle themes in battle, their menu
  themes and briefings in the menus (`Mood::Briefing`), their victory and defeat where they have
  them, in TA's place (`ForgedAlliance`, shown as the soundtrack's name, or OTHERS), beside them
  (BOTH), or by side (`GameAudio::set_side`, each frame: those whose list names the side the
  battle's player commands; Forged Alliance's list, which names none, its four factions). TA's
  alone without them. A change goes to the music player at once
  (`apply_soundtrack`), a track playing that its mood's new playlist lacks skipped; the player's
  own music (`UserMusic`) is laid over whichever playlists these are. `ta_audio` lists every
  folder of `music/` beside it (`engine::music_files`, `SoundSource::folders`). The launcher
  moves the setting as the mod is turned on or off: TA to FORGED ALLIANCE and back, BOTH and BY
  SIDE left as chosen (`supcom::Followed`).
* **Menu theme** (`menu_theme.rs`, Options, INTERFACE: MENU THEME, `ta_config::MenuTheme`; the mod
  `supcom-menus`, docs/SUPCOM_MENUS.md): its list (`menus/supcom/theme.toml`) read at the start and
  when the setting changes (`App::apply_menu_theme`); the launcher sets the setting as the mod is
  turned on or off (FORGED ALLIANCE, TA REBORN; `supcom::Followed`). In use it is a `Look`.
  *Behind the menus* (not behind a unit on show, nor the credits' film) it paints on egui's background
  layer its film for the title page and its pictures for the others (`Look::paint`; `Pictures`: one
  decoded on a worker ahead of its turn, two held at most, a film among them by its name), and the frame
  draws the interface alone (`Renderer::render_ui`), the backdrop film's captions and its watching left
  out. A film is `ta_ui::film::Film`: decoded on a thread of its own a few pictures ahead
  (`ta_video::mpeg1`), shown at its own pace and over again, resting while nothing of it is shown; it can
  be handed from one context to another (`carried`, a loading screen's to the menus').
  *What it wears* is a `Suit`: a `Dress` put on before the interface is drawn and taken off after it (its
  make of the steelwork, `ta_ui::steel::set_make`, or an older import's border art, `ta_ui::panel::set_art`;
  its letters, `ta_ui::theme::set_letters`, which stand before the interface's own in the titles', names' and
  buttons' cuts wherever they have the language's letters; the sand table's light; the glass wall's picture,
  `ta_ui::hall::set_picture`), and a `Grade`. In a battle with the modern HUD it is the skin for the
  player's side (`Look::suit`, `battle_in_look`). *Its colours*: the frame's meshes drawn in egui's own
  texture, its shapes and text, the steelwork's (`steel::made_for`) and the orders' icons are graded after
  tessellation (TA Reborn's palette and metal colours as anchors onto the theme's palette made by
  `Palette::themed`, the players' colours, black and white pinned, inverse-square weights fading out past
  `REACH`; lamps, what says that all is well and the stores' shades by rules of their own; pictures,
  previews and portraits, in textures of their own, untouched, and so are faces a make has in colours of
  its own, `Works::own`). Its sounds play for the interface's events (`GameAudio::set_in_menus`), and the
  menus' playlist is its music whatever SOUNDTRACK plays (`GameAudio::set_menu_theme`).
* **Audio transitions** (`audio.rs`, `ta_audio`): scene changes clear old effects, voices and
  combat intensity while keeping music running; loading frames service track sequencing and
  output recovery. Replaying the intro fades out both music decks before the movies. New
  effects use the current frame's listener before distance culling. Narration has priority over
  unit responses. A briefing's (`GameAudio::play_briefing`: the campaign's briefing, the pause
  menu's HEAR IT AGAIN) silences the music, and the menu's film behind the page
  (`GameAudio::briefing_speaking`); the tutorial's lines (`play_narration`) lower the music to
  28% of its chosen level. Both with a quick attack and gentle release; muted narration does not
  lower music. The mixer uses 10 ms gain
  ramps independent of output-buffer size and retries queued volume changes. Startup mute
  applies before the device starts; unavailable outputs are retried every two seconds.
  Crossfades wait for the incoming decoder to buffer, and a song shared by two looping
  playlists continues when the mood changes. Track controls work during playlist gaps.
* **Units heard as they go** (`audio.rs`, `audio/units.rs`; the sound keys and sets in
  docs/MODDING.md, "Sounds"): the sound tables (TA's and the add-ons) are read once, their sets
  handed to the engine (`AudioEngine::set_sound_sets`: any name played through a set picks a
  variant, a level and pitch within its ranges, with the engine's own random numbers; the
  `VoiceManager` merges a set's requests and caps how many are heard, `spatialize_within` hears
  each as far as its radius says). The simulation's events carry what the speakers need and
  nothing reads back (`WeaponFired::burst_start`, `Explosion::death_of`, `UnitExploded::type_id`,
  `ScriptSound`): no simulation version changes with them. Each frame `GameAudio::update_units`
  looks at the units whose categories give a moving, working or building-at-work key (a slot's
  last state beside it: setting off, stopping, taking off, a job ending, switched on and off) and
  keeps the loops of the nearest few, at a low priority, moved with their units, louder and
  higher the faster a unit goes; weapons' loops last while the shots keep coming. Every loop
  stops with its unit, out of sight, out of earshot, while the battle is paused and with the
  scene. The film's sound log takes them as it takes every sound.
* **Chat** (`hud.rs`): lines from others play TA's MessageArrived beep (`Game::chat_beep`)
  and go to the log; every line also goes to `Game::chat_history`, shown (scrollable) while
  the player types. Each speaker's picture is beside their lines and in the players panel
  (`Hud::portrait`): the player's own (`ta_ui::portrait`: `portrait.png` in the settings
  folder, an image chosen in the settings' YOUR PICTURE, its middle square at 256 pixels),
  else their side's Commander from `unitpics`.
* **Photo mode** (`photo.rs`, key `photo_mode`, F11; the pause menu): a single-player battle
  or a replay pauses (multiplayer goes on), the HUD, overlays and icons step aside, and the
  camera gets wider limits (pitch 0.02 to 1.55 rad, zoom 0.04 to 24); leaving restores the
  pause, the camera and the post settings. The panel sets the hour (`Lighting::time_of_day`),
  the depth of field (lens: a multiple of the focus distance, so zooming keeps the focus;
  tilt-shift: the band's centre and height; clicking the picture sets either; the classic
  camera offers tilt-shift only), exposure, saturation and vignette, and the photo's size
  (the window's, or up to twice it within 4K). TAKE PHOTO or F12 renders the photo before
  the frame on screen and saves it on a thread to `ta_config::pictures_dir()` (the Pictures
  known folder from the registry, `TA_PICTURES` to override) as `<map> NNN.png`
  (`ta_config::next_picture`); F12 screenshots go there too.
* **Perspective** (`perspective.rs`, `perspective_hud.rs`, key `perspective`, Q; the eye among
  the order buttons): a view from inside a unit. The unit goes on with its orders and nothing is
  sent to the simulation, so the view is the player's alone, in multiplayer, replays and
  spectating alike, unless the player takes control of one of their own ground units, hovercraft
  or ships (`ride_control`, E; a pad's Y): its input then goes to the battle as
  `Command::DirectControl`, as it changes and once a second besides, until E again or leaving lets
  it go (`sim/possession.rs`: the battle lets go of one it hears nothing from for 90 ticks). Its
  orders wait while its driver only looks round, or turns it on the spot, and it takes them up again
  let go; the first step it is driven gives them up, with the place it would go back to
  (`Sim::direct_step`), so that it stays where it is left (one on duty goes back to its duty:
  `ta_ai`'s officer keeps that, and leaves a driven unit alone). It
  goes where the player looks (`perspective::drive`): `ride_forward` and its like, W, A, S and D
  unless the player changes them (a pad's left stick, its throttle as far as it is pushed), give a
  way, turned by the look, and the battle steers the hull to that course at its turn rate
  and no further (`DirectInput::course`; off its course it slows, by the angle's cosine, and from
  a right angle off turns on the spot; S and its diagonals go astern, the hull facing back up the
  way); a walker, or a unit whose gun cannot turn, comes round to the look standing too. The
  view turns as fast as the mouse (LOOK SENSITIVITY, INVERT LOOK); the guns come round to the
  sight at their scripts' pace, the vehicles' ring marking where the turret points; a click, RB or
  A fires, the battle holding the pull until a gun comes on (`DirectControl::pull`, 0.6 s). The
  right button (B) is a second trigger (`DirectInput::alt`, `Sim::trigger_slots`): each
  weapon is on one of the two, the second having the manual-fire one, else the second of two, else
  of more the one unlike the first that loads slowest; a Commander's D-gun
  instead charges while it is held, a second (`DirectControl::charge`, a ring round the sight's
  middle), and fires as it is let go, or, let go sooner or lost with the window, does not
  (`AltTrigger::Released` is the player's letting go, `Off` anything else: the window losing the
  keys makes the view forget the trigger, `Perspective::window_left`), and cools down for three
  seconds after it (`COOLDOWN_TICKS`; ordered, it loads in its own time). The
  guns fire at what lies on the eye's line, told by its height over the unit (`DirectInput::eye`),
  not on a line as steep from a gun below it, and a shell is lobbed at the ground there. The
  DRIVING setting's TANK CONTROLS drive along the hull and turn it by hand (`DirectInput::turn`). The key takes the first selected unit, else the
  one under the pointer: the player's own or an ally's (a spectator's, anyone's), finished, in
  sight, and mobile or armed (`Perspective::can_enter`). The camera dives into the unit
  (1.1 s) and climbs back out on Escape, or when a transport picks the unit up, over where the
  unit is then; the cursor is held in the window and hidden, and the mouse looks round by its
  raw motion (`Input::raw_delta`; a pad's right stick, and its left one unless it drives: the
  hidden pointer the right stick moves stops at the window's edge, so it is not read); the wheel
  magnifies the sight a step a whole line (a touchpad's and a pad's triggers' fractions add up),
  V (X) looks from behind, rising to see the unit over a ridge between them, N (LB) is the night
  sight (the picture brightened, the cockpit's own light dimmed as much). A narrower picture than
  16:9 sees as far across as 16:9, further up and down (`view_fov`). Riding, the pause and speed
  keys work (said on the glass), a dialog that takes the pointer (the menu, F1's page, the jukebox,
  the window's close asked about) climbs out first, and the keys' hints keep off the sight's marks
  (low, in one row, else high in the window; a pad's buttons while one is in use). The eye sits where the crew would
  (`Cockpit`): in a walker's head, over a turret's gun towards its back (in line with the
  piece under the turret that reaches furthest forward), over an aircraft's nose, high
  amidships on a ship, a periscope at the surface; it is posed from the unit as drawn this
  frame (`Scene::pose`, after the battle's step: the view from behind keeps up with its unit),
  and the unit's pieces the eye is in are not drawn while the camera is close to it, diving in and
  climbing out (`Scene::hide_near`, from each piece's bounds, from `SEAT_AT` of the dive). Ground units look in world yaw and pitch
  (the hull turns under the view); aircraft look round from the nose and roll with the bank
  (`Camera::roll`). The ears are in the unit too: the listener moves to the eye, hearing as
  wide as a 1,000-unit battle view (`audio.rs`, `EAR_WIDTH`; the signal lost, or climbing out,
  where the camera is, as widely). The cockpit is egui painted over
  the picture: the glass's marks over the world (under a modelled cockpit, clipped at its
  window's sill, the highest its own geometry rises into the middle of the view below the eye:
  `Perspective::sill_y`), the painted frame of a cockpit without a model, the instruments, the
  boot and a lost signal (the unit destroyed, or taken by a player the view may not follow); the
  instruments' rectangles are snapped to whole pixels. Up close, and where the view grazes
  level ground (the art squeezed two to three times more one way than the other), the
  terrain shader takes the art's colour averaged over 4×4 pixels (keeping the painted
  brightness as grain, less of it grazing) and sprites within 52 px of the eye thin away,
  dithered. Kinds with a modelled cockpit (all but the periscope) bring it in round the eye
  as the dive ends, straight ahead from behind the eye so that its frame closes in from the
  edges of the view, and take it back out on leaving (`Perspective::seat`), not from behind
  or through the magnified sight (under one, none of the unit's own pieces are drawn); the
  painted frame is only for the periscope, and comes in the same way. The cockpit is drawn
  with its kind's own field of view (`CockpitFrame::fov_y`) while the dive's widens to it; its
  lamps and screens come on once it is in, each screen after a self test, and a heading tape
  under a model without a heading screen of its own (a canopy, a gunship) keeps under its
  window's top (`Perspective::lintel_y`: measured once on the model's triangles, up each of a
  row of lines across the middle of the view, passing over those that meet the model at eye
  level and those beside them, a pillar's and its bolts': `perspective::lintel`). It sways against the
  eye's acceleration (both smoothed, the slightest ignored) and kicks with the gun (`mount`),
  its tillers, sticks and helm follow the unit's speed and turning (with the hull failing its
  cabin lamp stutters, not with flashes reduced), and the instruments are
  painted in the rectangles its screens project to (drive, unit, radar, weapons, heading; the
  Commander's economy; an aircraft's panoramic display). What they read is
  gathered once a frame (`perspective_hud/data.rs`, `Readouts`: hull and hit points, rank, kills
  and veterancy, speed in km/h (a TA pixel taken as a quarter of a metre) and the throttle, the
  hull's heading, pitch and roll as it is drawn (`Perspective::attitude`, from the body's matrix),
  and the environment: the hour the world is lit by (`Perspective::hours`), the wind's strength and
  the bearing it blows to, the weather (`Effects::weather_kind`, the shower's strength) and the
  ground's height over the sea), and drawn with one kit (`perspective_hud/kit.rs`: a `Pen` that
  keeps a unit (a millimetre of glass, or a pixel of a 1080-line picture), a fade and, over the
  world, a dark halo). No display is a car's dial: the drive page (`pages.rs`) is the speed in
  figures with a throttle bar (its stub astern red) over the hull's heading, pitch and roll; the
  unit page is the hull in segments with its hit points, rank, kills and the veterancy against
  where each rank begins. Both are laid out in a box of a set size and so serve the glass of a
  console and a panel painted over the view alike.
  Every fact the cockpit shows is in one place: the glass (the window the crew looks out through:
  `perspective_hud::window`, a modelled cockpit's from its top, `Perspective::lintel_y`, to its sill,
  the periscope's round field, the magnified sight's circle) carries only what the eyes need looking
  out and what is anchored in the world; the unit's own state is on the console's screens, or, where
  none is in view (the periscope, from behind the unit, through the magnified sight), on panels along
  the picture's foot (`Layout`), never both. On the glass (`perspective_hud/sight.rs`, in the
  picture's own pixels, a unit a pixel of a 1080-line picture, with a dark halo): the weapons'
  readiness as arcs hugging each kind's reticle (`sight::readiness`: the first weapon's at the lower
  left, the second's at the lower right, the third's over the top, a lone weapon's on both lower arcs;
  each filling amber as it reloads, green when ready, red while the D-gun lacks the energy for a shot,
  flashing as it fires and pulsing as it comes ready; numbered as the weapons page numbers them, a
  kbot's always); the target bracketed where it stands (`sight::bracket`: corners fitted to its model
  as drawn, each drawn piece's bounds as its script has it, `perspective::drawn_corners`, closing in
  as it is taken, its hull along the bracket's foot, one line by it, its name and range, placed clear of the
  kind's own marks, which each kind's sight returns; out of the window, an amber chevron on the threats'
  ring pointing the way to it with the same line; destroyed, `HudState::destroyed`, the bracket closes
  up where it last stood with DESTROYED); other enemies in small red brackets (blinking while they fire
  at the unit) and friends near by as green carets; threats out of the window (`sight::threats`: enemies
  within 1,400 and any firing at the unit, as red chevrons on an ellipse inside the window's edge
  pointing the way to them on the screen, `View::toward`, behind the eye down, one a bearing, larger the
  nearer, pulsing while they fire; a hit from out of the window flashes the chevron its way and glows the
  edges on that side, `HudState::hits` keeping the attacker's place); one line of messages low in
  the window, the newest, with no plate (`sight::message`, kept clear of the other marks there). Every
  hit flashes the edges red for a moment, harder the harder the blow (`sight::hit_flash`: from the
  picture's edges, the cabin red as with a lamp, fading into the glass, down to the window's foot so the
  console's screens stay as they are; round a round field's rim), not with flashes reduced. The glass
  itself shows damage: a crack for
  each of the hull's halving, quarter and eighth (`perspective::CRACK_AT`, `HudState::crack_to`: the
  same places on the same unit, growing in as the hull falls past them, gone when it is mended, kept to
  the window), and under a quarter sparks falling from the window's top. The heading is shown once: on
  a modelled cockpit's heading screen; on an aircraft's helmet; else (from behind, through the magnified
  sight) a tape over the view; the periscope has its own bearing ring. The environment (`environment.rs`:
  the clock with the sun or the moon, the wind with an arrow from the view's way up, the weather and the
  elevation) is a status line along the foot of the weapons page, or, with no console in view, a strip
  of small plates in the picture's top left corner.
  Aircraft (fighters, bombers, gunships) have a glass panoramic display, one wide screen (`pcd`) of
  three panes (the aircraft's page, the radar, the weapons: `perspective_hud::glass_pcd`), in place of
  the four small instruments, and, after a modern fighter's, the flight symbology projected on the
  helmet (`perspective_hud/air.rs`): a heading tape with the nose and the target marked, a pitch ladder
  drawn on the world (so it banks with the aircraft), the flight path marker (the eye's smoothed
  velocity, `Perspective::velocity`) and a gun cross at the nose with the weapons' readiness round it,
  speed and height on tapes with their figures boxed, and a bank scale with the pitch and roll in
  figures. The flight's figures are on the helmet only, the airframe's on the panel only; from behind
  the aircraft (no ladder there) an attitude ball stands with the panels along the foot.
  Vehicles, ships, hovercraft, gun houses and the periscope have a tank's sight
  (`perspective_hud/armour.rs`): a reticle (the periscope's and the magnified sight's own cross-hairs
  instead) with the readiness arcs round it and a ring on the picture where the gun points
  (`Perspective::gun_dir`, the aim piece's z as it is drawn); beside it, small, the hull seen from above
  under its turret, the view's way up (the hull turned as far as the eye looks off its heading, the gun
  as `Perspective::gun_azimuth` has it: the piece under the root that carries the aim piece; a gun
  house's base square), or, on a ship's bridge, the gun director (the ship from above, its guns' train
  and their bearing off the bow, BRG); and, with nothing bracketed, the range along the line of sight as
  a laser range finder reads it (`data::ground_range`). A low window (a ship's, a gun house's slit) gets
  a smaller sight.
  Kbots (walkers, the Krogoth, the Commander) have a mech's (`perspective_hud/mech.rs`, a little larger):
  a reticle with the weapon groups' readiness round it, numbered, and the torso twist as a short arc
  under it, its middle where the eye looks, the legs marked on it the other way (as far as 120 degrees
  either side, an arrow past that) and the torso's gun where the gun has taken it elsewhere. Their armour
  by section is on the console's unit page in the picture's place (`pages::armour`; `perspective::Armour`,
  presentation only: the simulation knows one hull, and the armour spreads what it loses over eight
  sections by where the blows came from, weighted by each section's share and its facing, and always
  sums to the hull's loss, so repairs and unseen damage settle too). The console's pages: the drive
  (speed, throttle, the hull's heading, pitch and roll), the unit (picture, name, hull, rank, kills,
  experience), the radar (the window's field as a fan, what the guns are on ringed, enemies firing at
  the unit pulsing), the weapons (what the unit is doing as the chosen unit's screen says it, `perspective_hud::doing`,
  without naming the bracketed target again; each weapon numbered, its state, reload and reach; the
  environment along its foot), the heading, the Commander's economy. `TA_PERSPECTIVE_TWIST=<degrees
  right>` and `TA_PERSPECTIVE_PITCH=<degrees>` start a capture looking off the hull's way,
  `TA_PERSPECTIVE_HULL=<share>` with the hull worn down (`--demo perspective`).
* **Strategic zoom** (`strategic.rs`): pulled far back (from 0.5 down to 0.25 screen points
  per world unit, where a light tank is 16 then 8 points long) every unit the viewer sees
  fades into an icon in its owner's colour: the Commander a star, buildings squares
  (factories hollow, armed ones hexagons), land units circles (constructors hollow),
  aircraft triangles, ships and hovercraft diamonds, bigger for costlier units, smaller where
  many stand close together (`Crowd`: the icons' cover of each patch of ground, 36 points across;
  past a third of it they shrink, to half their size at the least, the Commander's star never), so
  that an army of thousands stays an army and not a carpet; unfinished
  buildings are paler, the selection wears white rings (the HUD's selection circles give
  way to them). A click picks the unit whose sphere (round its model) the pointer's ray meets
  first, unless a smaller finished unit the ray meets lies inside that one's sphere, resting on it or
  in it (an aircraft landed on a carrier's deck, which the carrier's sphere takes in): the smaller,
  the big one being picked anywhere else on it (`game::pick_hit`; not a unit being built in a
  factory, whose click stays the factory's). Clicks that miss every unit's sphere pick the icon
  under the pointer (`Game::unit_at_screen`). The player can turn the icons off (STRATEGIC ICONS, Interface,
  `gameplay.strategic_icons`): `strategic::shown` is then nothing, and what the icons stood in
  for comes back at every height (the selection's bars and circles, the markers over the units),
  while what follows the zoom alone (the pick of a unit a pixel wide, the build times' fade) keeps
  `strategic::amount`. A benchmark's scenes keep their own icons whatever the player's. `--camera` now also wins over where a demo moves the camera, for
  captures such as `TA_SWARM=300 --demo swarm --camera 4624,4672,0.16,0,63`.
* **Area orders**: in attack, capture, resurrect or reclaim mode a drag draws a ring;
  everything inside is queued as a nearest-first tour (`Game::area_order`).
* **Placing buildings**: a site must be free on the map, or its trees, rocks and wrecks such as a
  selected builder clears away first (`Game::clears_sites`; "Clearing a site" above), and clear of
  the buildings other constructors have queued but not started (`Game::planned_footprints`).
  Extractors settle on the most metal within two cells, then where there is the least to clear. The
  selection's own
  plans never stand in the way of one building put down (`Game::own_plans_under`): put down
  again on one of them (the same building, the same footprint) it undoes it, with
  `Command::EditQueue`; another over them takes their place (with Shift they are taken out of
  the queue, the rest kept; without, the new order replaces the queue anyway). Other orders are
  taken back as plans are, with Shift: a reclaim of what the selection already has queued for
  reclaim (`Game::take_back_queued`), and a move clicked within 48 px of a waypoint it already
  has (`Game::take_back_move`: each unit drops its own move nearest that waypoint, so a group's
  moves to their places round it go together), with `Command::DropOrder`, matched as the queue
  stands when it runs. A row dragged out with Shift keeps clear of them. A right-click ends the placing; with Shift it also gives the
  right-click's order, queued (a Commander told to build a plant, then sent on). While placing,
  every constructor's queued buildings show as faint ghosts; the ghosts, and the one being
  placed, are drawn where the building will stand (`Sim::resting_pos`, as `Sim::spawn_unit`
  puts it: a shipyard at its waterline, not on the sea floor). Buildings stand on the highest
  ground under their footprint (`World::footprint_top`): TA drew them over a flat picture,
  so on the 3D ground a bump would poke through a pad; the drawn ground is levelled up to
  them once they are put down (see Terrain, `terrain_pads.rs`).
* **Map overlays** (`overlay.rs`; F2 movement, F3 heights, F4 metal, L sight, or the MAP
  chips in the top bar): metal, movement (the selection's `MoveSpec`, buildings included)
  and sight are colours per heightmap cell uploaded to the terrain
  (`TerrainGpu::set_overlay`, rebuilt when vision, buildings or the selection's type
  change); heights are drawn per pixel by the terrain shader (a ramp with contour lines).
  The metal map shows by itself while placing an extractor.
* **Area extractors** (Alt+X, or the order button): drag a circle (a click takes 96 px around
  the cursor); every metal spot in it gets the best extractor the selection builds, richest
  first, each clear of the others, of buildings and of queued plans, none on ground under a
  quarter as rich as the best; queued nearest-first.
* **Queues**: a click on a factory's queued unit builds it next; a constructor's queued
  buildings show in its panel (click: next, right-click: drop). Both are
  `Command::EditQueue`, naming the entry clicked (its index, type and, for a building, its
  place): the simulation finds it in the queue as it stands when the command runs (the
  nearest of that kind, should a unit or a building have finished meanwhile) and, for a
  constructor, gives the rest of its orders again from there. (`QueueFront`, by index alone,
  is kept for old replays.) Alt+drag while placing fills a rectangle, built from the side
  farthest from where the builders will start (`far_side_first`): they stand in what is still
  open and finish at its near edge; COMBAT, BUILDERS,
  DAMAGED and IDLE narrow a selection.
* **Duties** (`game/duty.rs`, key `duty` Alt+D, the DUTY plate among the standing orders and its menu, the
  radial menu's DUTY choice and ring: both read `game::duty::CHOICES` and `Game::duty_control`, so
  they never differ; `ta_ai::DutyOfficer`; off in replays, as a spectator and in lessons): the selected constructors
  (the Commander too) go on one of four duties or back under the player's command (what each
  does: `ta_ai::Duty`; the economy duty keeps to extractors, power plants and metal makers, and
  finishing those, `SkirmishAi::economy_duty`; an advanced constructor that can reclaim also puts
  better extractors in place of ours once the free metal at hand is taken and the metal
  income is `UPGRADE_INCOME`, two at a time, each old one reclaimed, never blown up, and only where
  the better one will stand once it is gone (`Sim::placement_error_without`), the player told of
  each, `DutyEvent::Upgrade`). In single
  player the officer's orders join the tick's commands (`Game::duty_orders`, before
  `tick_orders`), in multiplayer they go through `Session::submit` like any command of the
  player's (not while a client is catching up), so they are recorded and replayed with the
  battle; the duties themselves are client state, kept beside the commands in a saved game
  (`Record::duties`, from `RECORD_VERSION` 44, `Record::with_client_state` at the places
  that save: autosave, quick save, Save game; the control groups beside them, `Record::groups`, from
  51) and put back by `Game::restore_duties` when the save has caught up (`Playback::duties`,
  `Playback::groups`); replays have none. Any `Command::Order`, `Formation`, `EditQueue` or `DropOrder` that comes through `Game::issue`
  takes the units it names off duty (`Game::release_from_duty`: clicks, keys, buttons, the build
  menu, Stop); a Commander on duty that an enemy hits, or that has armed enemies in sight close by
  (`DutyEvent::Danger`, told by `DutyOfficer::take_events`), leaves it at once. Units on duty are left
  out of the idle counters, the forces plate's idle marks, the IDLE filter and alerts, and wear a
  tag on the map (`Hud::duty_tags`) and "ON DUTY · ECONOMY" on the selection card. The card's
  activity line says what a unit on duty is about when its orders do not (`Game::duty_line`: that it
  is getting away from enemies, or has nothing to do, and why: `duty::idle_words`); a tag of a unit
  with nothing to do is dimmer and says IDLE, tags of one duty close together are one tag with their
  number (ECONOMY ×3) and tags that meet are stacked; a group's card counts them ("6 on duty (2
  idle)": `SelectionDuty::idle`) and the hover card over one of ours says ON DUTY and the same
  line; `DutyEvent::Idle` is a notice with LOOK. An
  order of the officer's own that the simulation refuses raises no "Cannot comply" notice and no
  "can't" voice (`Game::run_tick`, the `OrderFailed` events of units on duty are not passed on): it
  looks for another job. Staged scenes have a `duty` event (`stage.rs`) for filming.
* **Extractor placement** snaps onto the richest site within two cells
  (`Sim::best_extraction_site`; Ctrl places exactly), labels the yield and marks the
  deposits around.
* **Panels**: fire and move state buttons, factory queue strip (right-click removes) and
  repeat, rally routes, unit hover card, idle-constructor counter, replay bar (progress,
  speed, skip ahead, whose fog to watch), players panel (hold Tab; other sides' economy
  only for allies, spectators and after the game: `Game::may_inspect`).
* **Factory routes**: move/patrol/fight/guard orders to a factory don't touch production;
  they set `Unit::rally`, the orders each released unit gets (Shift adds waypoints). An armed
  factory (any builder that does not move) keeps the orders its weapons fire on, its production
  going on: attack orders when it has a gun (Escalation's Big Bertha, Guardian and Sentinel are
  builders), manual fire when it has a weapon for it (mods' "buildpad direction" weapon turns a
  factory's pad); Stop takes them back with the route.
* **Effects**: explosions, smoke, projectiles, debris thrown by `explode`, dynamic lights,
  scorch marks, burning wrecks, nuclear blasts (with the perspective camera a fiery explosion
  of TA's, measured when it loads, is drawn as fireballs as big and as long-lived as its
  painting, `AnimLook`, and a splash as a column of spray; the classic camera keeps TA's
  paintings); weather by planet (snow; on lava worlds the odd ember lifting a few pixels off
  the melt, a bubble bursting now and then, the more of them the higher the effects quality;
  dust, spores, glitter; on green, water and Earth worlds showers every few minutes, timed by
  the game clock, with lightning while they pour (a cold double flash from the clouds and over
  the land, `Lighting::lightning`, none with REDUCED FLASHES) and `Lighting::overcast` dimming the
  sun and closing the clouds over the stars and the moon; dry weather asked for (`TA_RAIN=0`, a staged
  scene's or a scenario's `rain = false`) stays dry to the end, and any other weather than rain,
  chosen in photo mode on a world without showers, leaves nothing of the rain behind; it all
  drifts with the simulation's wind, `Sim::wind_heading`, the way the wind generators
  face), the ways of ships and hovercraft for their wakes (drawn on the water, see
  `wakes.rs`), tread marks and footprints (decals), dust behind units on dry
  worlds (`dust_for_planet`) and aircraft vapour trails (`effects_ambient.rs`), and the steam
  over the map's geothermal vents (`steam.rs`: puffs of smoke's shapes, white, each worked out
  from the clock and the wind, nothing kept; thinner as a building over the vent is built, none
  once it stands, as far as the viewer knows of one (`fog::Memory::standing_on`: as it is in
  sight, as last seen out of it); the map editor's vents steam too). Particles and
  debris have soft and hard budgets, so mass destruction thins out instead of stalling.
  What is left of the dead (`effects_remains.rs`, from the scene's `Remnant` minus the
  pieces the death script threw clear, which fly as debris): aircraft crash, ships and
  anything afloat sink, buildings blown to nothing collapse; big units set off later blasts
  (`Pop`). It is shown once: the simulation names the unit a wreck is of
  (`SimEvent::FeatureCreated`'s `wreck_of`), so a building's wreck stands in its place at once
  (lying as its unit faced: a feature's model is turned by its heading, `features.rs`'s
  `model_root`) and the building does not come down beside it, and a wreck under a sinking
  hull (which settles on the bottom) or a falling aircraft is not drawn until they come to rest
  (`Effects::unsettled_wrecks`); a frame killed unfinished leaves no charred model
  (`UnitDestroyed`'s `complete`), and a unit taken off the map (`removed`: reclaimed, given up)
  neither that nor a fire. Every wreck left on land burns, then smoulders, the longer the bigger
  the unit was (`Burning`'s `fire` and `smoulder`, at most `MOST_BURNING`).
  Battle damage on units still fighting (`effects_damage.rs`): below a third of their health
  they burn (flames, embers and a smoke column, their firelight and shimmer for the nearest
  48), below 15% they throw sparks, and a damaged aircraft trails smoke (flame too once it
  burns); lighter damage smokes from TA's own SmokeUnit scripts. Paralysed units carry
  `FLAG_STUNNED` (electric blue bands and arcs in `unit.wgsl`). Health bars keep the health
  just lost as a pale chunk that drains after a moment (`hud::BarTrail`), light their frame
  for a moment when hit, beat red under a quarter (steady with reduced flashes), mark their
  quarters when long enough, and show a paralysis's time left in blue over the bar. All of
  it is limited to what is in view (the nearest `MOST_ABLAZE` burning, 48 lit): a battle of
  twenty thousand costs no more than one of two hundred (the quick benchmark showed no change).
  Weapons and impacts (`effects_impacts.rs`): blasts from 40 px send shockwaves out over the
  ground, a soft band and a hard front (`Ripple`s drawn as ground rings with the selection's,
  `rings.rs`, draped over the ground; the nuke's too, where a camera-facing sprite stood up
  like a hoop); shots that splash down ripple the water; an EMP (any paralyzer of 60 px or
  more) pulses blue with electric sparks and no fireball, scorch or smoke (it was drawn as a
  nuke); a blast is nuclear (flash, shockwaves, mushroom cloud, `nuclear`) by its size from
  240 px, or from 128 px when its data calls it so (nuke, nuclear or atomic in its name, the
  name players see or its explosion's art: Total Mayhem's Orion drops `NUKEBOMB`, 225; TA's own
  Bertha shells burst in art named NUKE1 but are 40 across); lightning bolts crowding one
  another (a line of Tigers' five-bolt bursts, a battery of Zeuses at aircraft) are each drawn
  fainter, their light together growing as the root of their number, and after their first
  stroke in some strokes only (`BoltLook`), so they read as lightning, not a wall of light (a
  lone bolt, or two or three, as it always was); impacts flash and light in the weapon's own colour (`impact_tint`: a laser's,
  lightning's, an EMP's blue, else the warm orange); beams burn small marks; a missile shot
  down flares in the sky and falls in burning pieces; cannons throw their muzzle flash forward
  along the shot with a puff of smoke (`muzzle_blast`, in view only); flamethrower streams
  fill with rolling flame, torpedoes trail bubbles, the D-gun, flames and missile exhausts
  shimmer; TA's `shakemagnitude` shakes the camera, less the further from the middle of the
  view; and smoke drifts on the wind (`SMOKE_WIND`). A missile's model is measured as it loads
  (`WeaponModel`: its body, not TA's `flare` piece, moved onto the line it flies, its tail
  kept), lies along its flight with its top up (no roll; straight up it faces the way it turns
  over), turns smoothly between ticks, and its exhaust (`missile_flame`) runs from the nozzle at
  its tail back along its body, its sparks and smoke from there; TA's flare pieces are hidden
  under it. A side's own strategic missiles and interceptors are drawn in flight out of its
  sight, and their blasts and interceptions seen and heard (`game::nuclear::strategic`). The
  minimap tracks a nuclear missile only where it is seen or on radar: a trail of the last ten
  seconds fading behind a pulsing trefoil, a flash where one followed to its end ended; its own
  side sees the way ahead dashed to the blast's ring and the time left
  (`game::nuclear::time_to_impact`), as the world's NUCLEAR IMPACT ring does (neither for a
  unit target out of sight: the missile homes on it).
  Mods' own looks (`effects_mods.rs`; ta_data's `WeaponLook` and `EffectDef`, docs/MODDING.md):
  a weapon's muzzle flash and trail animations (`firegaf`, `trailgaf`, loaded with the explosions),
  its effects where its shots leave, along their flight and where they hit (each burst a
  `ParticleBurst`, a ring a `Ripple`; a hit's forward the shot's way back, found from the
  simulation's spent shots as the blast's event comes), its true colours and width (`rgbcolor`,
  `rgbcolor2`, `thickness`), TA's `smokedelay` (the smoke trail's pace) and `endsmoke`; a unit's
  own effects by `emit-sfx 1024 + n` (`SfxEffects`); the beams between buildings that help each
  other (`AdjacencyBeamColor`). Projectiles drawn as models take their owner's colour, and their
  paint is asked for as the battle starts (`ModelRenderer::want_paint`). Bounded: 16 bursts an
  effect, 256 particles a burst (a trail's so many a second, emitted a frame at a time), 6,000
  particles of mods' effects a frame at High (thinned past it).
* **Skirmish options** (`ta_sim::GameRules`, part of `GameSetup` and the multiplayer start
  message): starting resources, fog of war / mapped / permanent sight, commander death
  ends the game, unit limit, random start positions (`setup::assign_starts`, drawn from
  the game seed so every peer agrees; the rest under "Who starts where"), movement (`GameRules::give_way`, "Formations, units
  give way": `Sim::local_avoidance` and `Sim::group_formations`; off keeps TA's movement bit
  for bit; missions and scenarios keep it off). In words, on their plates and in their dialog they
  are `menu/rules.rs`'s, the skirmish's and the lobby's alike: `Rule`, what each can be and what that
  comes to; `rule_plate`, one of them, which opens the list of its choices; `mutators_plate`, and the
  lobby's `rules_plate` for all of them; `rules_dialog`, everything at once under two tabs, RULES and
  MUTATORS.
* **Who starts where** (`setup.rs`): a start, once given, stays its player's whatever teams are set, on the
  skirmish's page and in the lobby alike (`ta_net::Start`: its place among the map's, and whether somebody
  chose it; kept in `menu::Slot::start` and `LobbySlot::start`). `settle_starts` is asked before they are
  shown and gives one to whoever has none: the free one nearest to an ally's, or the one farthest from
  everybody where no ally is there yet. `deal_starts` deals all but those chosen, each team a stretch of its
  own round the map (`assign_starts`): on a map just chosen; at a match-up's click (1 V 1, TWO TEAMS) where it
  leaves allies apart (`bring_allies_together`, `allies_apart`); and at the words ALLIES TOGETHER, shown
  while they are, and DEAL AGAIN, shown while somebody chose theirs. In the lobby all of it is the host's to
  work out, before each time the lobby goes out (`NetLobby::with_starts`); a guest asks for a start
  (`Msg::TakeStart`: a free one, or a computer player's, which takes theirs), and every peer begins where the
  host's start message has everyone (`lobby::setup_from`).
* **The skirmish's page** (`menu/skirmish.rs`, `--open-skirmish`), after TA's battle room. Where everything
  stands is worked out without drawing any of it (`skirmish/plan.rs`: `Plan::of(window, rows)`, tested over
  every window and every number of players). The table (`table.rs`) has a row for each start the map has: the
  player's, the computer players' with what each can be in columns of its own, every cell opening its list, and
  the starts nobody has, a click on which adds a computer player; at its foot the usual match-ups and what still
  stands in a battle's way. Under it (`field.rs`) the map on its sand table with everyone's start: a click
  begins there, a drag swaps two, a right-click lets the game deal it again; and what there is to tell of the map.
  CHANGE MAP is the lobby's dialog too (`map_dialog.rs`), ANY MAP draws one with room for everybody
  (`map_dialog::at_random`). At the right the rules, a plate each. The page stands on the wall whatever is behind
  the menus, so the 3D behind it waits (`Menu::walled`). The last setup is kept in the profile's `skirmish.toml`
  (`Menu::keep_skirmish`, `restore_skirmish`: map, players, rules, not the unit limit the settings give;
  `--rematch`, the launcher's REMATCH, starts it again at once: `Menu::rematch`).
* **Mutators** (`ta_sim::Mutators` in `GameRules`, `Sim::set_mutators`, mutators.rs), as
  Supreme Commander: Forged Alliance's lobby offered: income in quarters of TA's (applied per
  unit in the economy's tick), build power so many times (`mutator_work_rate`), damage divided
  by toughness in quarters (`mutator_damage`, after the cheats and perks), a ceasefire (no
  rush, `ceasefire_left`): enemies' weapons do no harm (`ceasefire_spares`, paralysis too), enemy
  units are neither taken apart nor picked up by a transport, and
  nobody may order a building within two fifths of the way to an enemy's start, 1,000 at most
  (`ceasefire_bars`, the start kept in `Player::start`; an `OrderFailed` says why); and kinds
  of unit left out through `Sim::allowed` (aircraft, ships, missile silos with the
  anti-missiles, fixed guns of 3,000 range or more, mobile units of 10,000 metal or more but
  the Commanders; a factory none of whose mobile products are left goes too). The computer
  players respect `allowed` and send no attack (waves, fleets, strikes, lifts, silos) while
  more than 45 s of ceasefire remain (`Survey::peace`). Presets (Blitz, Peacetime, Arms race,
  Ground war, No superweapons, Ironclad, Glass cannons, and the mods' `mutators/*.toml` after
  them under each mod's name: `menu::read_mod_presets`, read once into `InPlay::presets`) set
  several at once; the setup page's plate, the lobby's, the pause menu's card and a HUD strip with the
  ceasefire's clock list what is set.
  `Mutators::parse` reads `resources=8,no_rush=5,no_air` (`TA_MUTATORS` for `--map` captures,
  `TA_TEST_MUTATORS` in the AI soak test).
* **A computer player's bonus** (`ta_sim::AiBonus`, bonus.rs; Forged Alliance's AIx), chosen for
  each computer player of a skirmish (the BONUS column of its page's table,
  `menu/skirmish/table.rs`; the lobby's card of a computer's seat, `lobby/seats.rs`; QUICK BATTLE's ▾,
  `--bonus`): off, +25%, +50% or +100%. `Sim::set_ai_bonus` as the game is made, from
  `GameSetup::bonus_of` (a skirmish's alone: none in missions, scenarios or Conquest, whatever a
  record says). Its units' income in the
  economy's tick and the metal and energy of the features it reclaims are so much more, and its
  build power (`Sim::build_power`, where the perks and the build speed mutator apply: construction,
  repair, factories, upgrades, enhancements, resurrection, air repair pads), in integer arithmetic;
  prices, storage, health, speed and weapons are untouched, and what it takes back from its own
  units is what it paid. `flows.rs` adds it too, so the figures over its buildings still add up to
  its income. The computer player reads its real income and plays on unchanged. The setup carries
  it (`setup::Controller::Ai`'s third field: record version 48, older records read as off), the
  lobby's seat too (`ta_net::SlotKind::Ai::bonus`, protocol 131, its percent on the wire), and
  `skirmish.toml` keeps each seat's (`--rematch`). Never hidden: players are named with it ("AI
  (Hard +50%)", `Game::player_label`, `setup::level_words`), in the result's table too, and the
  statistics page's subtitle lists them (`GameSetup::bonus_words`), as does the list of saved
  games and replays. `TA_TEST_BONUS`
  (`TA_TEST_BONUS2`) in the AI soak test.
* **Statistics** (`stats.rs`): totals (`table`: the best of each figure in white, each team's row with its
  players' colours) and graphs (`OnGlass`: round quarter lines (`rounded_top`), the time along the foot, the key
  moments marked there, every player's reading under the pointer), on the result's page, the pause menu's
  statistics page and the companion screen. A player's colour is put on dark glass by `palette.rs`
  (`line_on_glass`, `bar_on_glass`, `edge_on_glass`): a pale edge round TA's black and dark blue.
* **The battle's result** (`result.rs`, `--open victory|defeat` with `--map`): once `Game::outcome` is set
  the HUD steps aside (the Playing frame draws `result::draw` in its place) and the camera glides to where it
  was decided (the last enemy Commander to fall, or ours, within the last minute: `App::result_glide`) while the
  battle is graded down behind it. `result/show.rs` has the order of things: the word (VICTORY, DEFEAT, a
  mission's, a siege's) struck over the battlefield in armour plate (`ta_ui::mint::armour`, a lost battle's
  scorched; made on a thread of its own at both the sizes it is shown at, in some hundredths of a second, which
  captures wait for), the wall coming down
  before that with the page's screens dark in it, the word going to its place at the top, the screens lit. A key,
  a click or a gamepad's button goes on to the page; with reduced motion all of it is there at once. Behind the
  closed wall only the interface is drawn, the battle's sounds are hushed, and a battle against computer players
  waits (`App::result_walled`; a replay and a multiplayer battle go on).
  * Where the page's parts stand is worked out without drawing (`result/plan.rs`, tested over every window and
    number of players). The great screen has three pages: PLAYERS (`table.rs`: everyone's figures counting up,
    the victorious first and how each came out, the teams' totals after them; under those what decided
    the battle, the best unit and the graph of the armies, as far as there is room), KEY MOMENTS (`moments.rs`,
    the chronicle's, with the best unit's portrait) and GRAPHS. All are frozen at the moment of the result
    (`Debrief`'s summary keeps the players and their last readings).
  * Beside it what the battle did for the career (`career.rs`: the rank's lights filling from where the battle
    began, through a promotion on the way; the points by what earned them, or the medals won), and the ways on
    (`ways.rs`: the main one great, the others two abreast, the way home last): REMATCH for a skirmish of the
    player's own, CONTINUE for a campaign, KEEP WATCHING after a defeat others fight on, WATCH HIGHLIGHTS.
  * The chronicle (`chronicle.rs`, kept in the tally and noted with it, also when fast-forwarding;
    `Game::restore` forgets what came after) keeps each enemy unit destroyed and by which unit, the first blood,
    the Commanders that fell and the nuclear launches.
  * Captures: `TA_RESULT_MINUTES=n` plays the battle's first n minutes with a computer player on the player's side
    too, fast-forwarded, before the result (`TA_BATTLE_RECORD` its career record); `TA_RESULT_AT=<seconds>` holds
    it exactly that far into its show.
* **Tutorial** (`tutorial.rs`, TUTORIAL on the title menu or `--tutorial N`): five lessons
  on Painted Desert against a CORE player with no computer behind it (a non-local
  `Controller::Human` slot): the basics, a first fight, orders like a veteran, defence (a
  tower and radar against a raid, repairs, wrecks) and builders and factories (helping a
  factory, its rally point and Repeat, patrols, standing orders). Each lesson is a list of steps, an instruction and a check
  on the game (selection, units owned, `Game::used` notes of orders given, the overlay
  shown); the panel ticks a step off a moment after it is met, and SKIP passes it. Lesson
  2 sets its scene at tick 0 on the client (squad, lab, an enemy outpost; the enemy
  Commander goes by `Sim::remove_unit`), so lesson games keep no replay, saves or outcome
  (`Game::tutorial`). Markers ride on `Game::objective_areas`. Finished lessons are kept
  in `CampaignProgress::tutorials`. `TA_TUTORIAL_STEP=n` starts at a step (captures);
  `--demo tutorial-fight` plays lesson 2 through.
  Each step is said aloud as it begins, and its hint when that shows (`Tutorial::take_line`;
  the narration channel at the unit voices' volume; Options' SPOKEN TUTORIAL turns it off).
  The clips are TA Reborn's own (`assets/reborn/voice/tutorial/<language>/<id>.ogg`, made by
  `tools/voice/tutorial.py` with Chatterbox Multilingual, MIT, every clip heard back by Whisper):
  a line's id is the start of the SHA-256 of its English words with the keys and mouse buttons
  filled in (`keys::fill_english`), so a reworded line, or one whose key the player rebound,
  has no clip and is not heard; a language without a clip of a line falls back to English's
  (`tutorial::voice_path`). `ta_audio` decodes them (Ogg Vorbis through symphonia). The voice
  says a line a sentence at a time and runs on after a sentence's last word (breaths, clicks,
  mumbles, a hiss, words of its own), so the tool cuts each sentence to its words as it makes it
  (Whisper's word times, then the sentence's sound in bursts: a 150 ms tail kept, only dying
  away, faded) and levels every line to one loudness; `tutorial::tests::every_clip_ends_with_its_words`
  holds every clip's last 120 ms 35 dB under its loudest (the narration ducks the music while it
  plays, so a clip's end is where the music comes back).
  The guide shows the way a click at a time: each step names what it is about (`Aim`: the
  Commander, the squad, building or producing a unit, an order's button, the MAP menu, the
  build queue), and the interface records each frame where it drew what may be pointed at
  (`hud::anchors::Anchors`: the build menu's pictures, tabs and pages, the order buttons, the
  MAP menu, the queue; the modern deck and TA's classic panel alike). The next click gets a
  breathing ring and an arrow: the unit to select on the map (an arrow at the view's edge
  when out of sight), then the tab, the page, the picture or the button; while the building
  is placed or the order armed, the marked place. Steps count as they go ("Ready: 2 of 3",
  "Still standing: 3 of 5"), give a hint after 20 s without progress (`TA_TUTORIAL_STUCK=1`
  at once), SHOW ME brings the camera to the marked place or unit, a step ticking off and the
  lesson's end are heard, and the panel folds away. On the classic interface steps read as it
  is (no tabs, no MAP menu) and the queue step is passed over. `--demo tutorial-select`
  selects everything (captures of the guide's next pointer). A step may set something up as
  it begins (`Enter`): lesson 4's raid (four AK kbots out along the way in, attack-moving on
  it through `Game::direct`, the player's tower in their way) and a building to mend (the most
  damaged, else one wounded with `Sim::set_health`). Lesson 5 starts with a Kbot Lab, two solar
  collectors and three Peewees. `Game::used` notes guard, patrol (a builder's), repair,
  reclaim, rally, repeat and hold-fire orders as they are given.
* **Notices that point somewhere** (`Game::messages`, `Notice`; `Hud::messages`): a notice
  or a piece of the coach's advice about a place or one of our units has a `Link`
  (`Place` or `Unit`) and a LOOK chip (`hint::paint_chip`); a click on it goes there
  (`Game::follow`: the camera to the place, or the unit selected and looked at). Units under
  attack, an ally's attack and signal, reinforcements and waves, a nuclear launch (where it
  will land), an intercepted missile and an order that could not be carried out have one; so has
  the advice about the Commander, an idle factory or builder and a free metal deposit
  (`Game::free_metal_near_commander`). The notices' column is no area to click (it lets the
  battlefield's clicks through): each notice that points somewhere gets an area of its own
  over it. The idle constructors' and factories' alerts (a lamp over those in view, an arrow
  at the view's edge for the rest) come after six seconds idle (`IDLE_ALERT`: a builder that has
  just finished is not forgotten yet) and fade at twenty.
* **Tips** (`tips.rs`): one on the DEPLOYING panel, and one low in the view from two and a
  half seconds into a skirmish to the twelfth, on the hint plate (`hint.rs`: shared with the
  coach: a lamp and caption, the words, the LOOK chip for what points somewhere, a cross, and
  a line that stops hints of its kind for good; it goes pale when the pointer comes near it, so
  that it never hides what the player is working at). `Gameplay::start_tips` (Options ›
  Gameplay: battle tips) turns them off; the tip's own line does too.
* **Coach** (`coach.rs`): in a profile's first five battles (`ta_config::Coach`, Options ›
  Gameplay: first battles, always, off) the coach watches the player's own battles (not
  missions, replays, lessons or scripted runs) for what new players get stuck on: the
  Commander badly hurt, energy or metal running dry, no factory after two minutes, an idle
  factory or idle builders, a full metal store (the advice to build only for a side with
  something that can build: `coach::can_build`; a scenario's army without a Commander or a
  builder hears none of it). Each must last its while (on the battle's
  clock, so a pause waits), after the opening the start tip has; each is said once, one at a
  time with a quiet spell between (forty seconds; the opening is thirty), on the hint plate
  low in the view (with the key that fixes it), gone when its time is up (which stands still
  while the pointer is on it) or soon after it is put right. Advice that points somewhere has
  the LOOK chip (`Advice::link`: the Commander, the idle factory or builder, a metal deposit
  with nothing on it, found as it comes up and looked for again each second while there is
  nowhere yet); the cross puts it away; the line under it
  stops that advice for good (`Gameplay::coach_muted`, advice names; Options › Gameplay:
  hidden advice shows them again). Its timing is a pure step, tested alone. `TA_COACH=1`
  turns it on in any battle, `TA_COACH_SAY=<advice>` says one at once; `--demo hints` stages
  notices and advice to click. In a battle the interface's hover hints wait 0.8 s (0.5 in the
  menus) and a unit's hover card 0.45 s.
* **Map editor** (`editor/`; the title menu's MAP EDITOR, `--editor ["<map>"]`): its own
  screen (`Screen::Editor`, frames in `State::editor_frame`; the menu's battle waits). Round
  the view (`ui.rs`, `status.rs`): the top bar (the map's state, its problems from
  `checks.rs`, the file's buttons, TEST PLAY), the labelled tool palette, a status bar (the
  ground under the pointer, the tool's keys, the KEYS & MOUSE page; Ctrl+Z and the other letters
  are the player's layout's, `Input::letter_pressed`, where the battle's keys go by their places),
  switches over the view
  (grid, height map, features, start positions, void cells) and `navigator.rs`'s miniature
  of the map. TEST PLAY saves the map and keeps the editor in `State::test_editor` while a
  duel is fought on it; leaving the battle (`Transition::ToMenu`) becomes
  `Transition::ResumeEditor`, which loads the map into the renderer again (`Editor::resume`).
  A battle that cannot start while the editor waits (the test, or its replay) goes back to it
  too, the editor saying why (`State::back_to_waiting_editor`).
  A
  new map (size in 512 px steps, sea level, height, the tile set and planet of a stock map)
  or a copy of an existing one (`doc.rs`: TA's TNT grids plus the OTA's properties and
  start positions; heights per cell vertex, tiles in art space, i.e. the tile the art shows
  at ground point (x, y, z) is at (x, z − y/2)). Tools (`tools.rs`, all undoable through
  `history.rs`, which diffs a snapshot taken when the mouse goes down into the smallest
  changed rectangles): raise, lower, smooth, flatten and set level with radius and strength
  (full-precision working heights per stroke); tile blocks from this map (Ctrl+drag) or any
  other (the picker shows a map's art or its whole tile set; imported tiles are deduplicated
  by content), stamped on a grid while dragging; copy and paste of a region's tiles and
  heights (with its features and void cells, `Clip::paste`'s `PasteWith`; heights relative
  to the ground there laid on it by the copy's edge level); features filtered to the
  planet's world (`world_matches`: "Green Planet" → greenworld, "Red Planet" → mars,
  "Lunar" and "Asteroid Belt" → moon; ALL WORLDS lifts it) and to trees, rocks, metal, vents,
  wrecks and the rest (`Editor::count_features`: the groups with none are dim, and on another
  planet's map the panel goes on to one that has some), shown as a grid of pictures, placed (a see-through, tinted ghost under the pointer, its art
  loaded into the view's sprites with `View::load_visual`), scattered (`tools::Scatter`: random
  tries in the brush, kept a density's spacing apart by `MapDoc::feature_near`, on the land or
  the sea as where the stroke began) or erased, and taken from the map with Alt+click
  (`MapDoc::feature_covering`); up to ten numbered start positions, dragged,
  added, removed, renumbered; the properties (name, description, planet, wind, tides,
  gravity, surface and moho metal, sea level). Held strokes and live Properties edits are
  finished before commands or close checks; Properties stays a separate undo step. Undo
  entries retain their before/after revision identities, so returning to the saved revision
  is clean, while a new edit after undo gets a fresh identity. Both the window close button
  and the quit key ask about unsaved edits. Discard permits the requested transition without
  marking the old document saved: a failed replacement keeps its dirty state and history.
  Modal dialogs stop canvas gestures, and a successful map switch clears pending gestures,
  requests and picker state. A failed external tile source is shown as an error and cached
  until Retry/reopen; it never silently substitutes the current map.
  TNT graphic indices use all 65,536 values; an import that needs more rolls back its new
  tiles and reports an error. Startup, map switches and imported tile sets also pass
  `Renderer::map_fits` before GPU upload; a failed switch retains the old document, and a
  rejected import removes appended tiles without replacing the current brush. Feature
  indices keep the format's reserved markers separate from feature names. `view.rs`
  pushes each frame's changes to the terrain in place and
  draws the features as the game does; a changed planet also refreshes world grading and
  fluid selection. H shows the renderer's height overlay (colour ramp and contours).
  Pictures (`import.rs`, the dialog `import_ui.rs`; IMPORT…, a file dropped on the window,
  the system's file chooser through `rfd`): read with `image` (PNG, JPEG; 256 MB and 16,384 px
  a side at most), resampled with a triangle filter a row at a time; heights from brightness
  between two levels; art from colour, matched to TA's palette through a 2¹⁸-entry table of
  nearest colours (redmean distance over 6-bit channels, built once) with optional
  Floyd–Steinberg dithering, then cut into tiles interned by content (alike tiles shared), a
  row at a time, rolled back if the tile set or the GPU's room runs out. The whole map's art
  is one edit; a brush goes to the Tiles tool. EXPORT HEIGHTS… writes a grey PNG.
  Saving (`save.rs`) writes a mod
  of its own to the user's mods folder (`mod.toml`, `maps/<name>.tnt` with unused tiles and
  names dropped and a minimap drawn from the art, `maps/<name>.ota` keeping the source OTA's
  other keys). A library lock covers destination checks and publication. Existing targets
  must be ordinary editor-owned folders; a disabled unrelated mod cannot be overwritten.
  The complete replacement, including retained extra assets/documents, is prepared in a
  private `.installing` folder before the old directory is moved aside (to
  `.editor-<pid>-<n>-<folder>.old`; each rename retried a few seconds where Windows refuses it
  for a file held open). A failed publish restores the old directory, or reports the retained
  backup if restoration also fails; a save stopped between the two renames is put right by the
  next save and by the launcher's start (`ta_vfs::package::restore_editor_backups`). The
  `mod.toml` is written over the earlier one (`ta_vfs::mods::write_manifest`): what was added by
  hand (co-authors, keys TA Reborn does not know, comments) is kept.
  Copying rejects links and bounds depth, entry count and total bytes. The save then enables
  the mod in settings and mounts it over the running game's data (a new VFS with the same
  layers), so the skirmish page lists the map at once. Settings failure remains a save error;
  the document is marked saved only after publication and settings persistence succeed.
  `--editor-open new|open|properties|picker|tileset|heights|tiles|copy|copied|features|starts|import`
  opens a dialog, view or tool for captures (`copied`: a copy ready to paste; `import` with
  `TA_EDITOR_PICTURE=<file>`); `demo` plays every tool through the mouse path with scripted
  input (`demo-save` then saves). `--camera` frames an editor capture, and `TA_UI_HOVER`
  rests the pointer over the map.

## Multiplayer (`ta_net`)

* **Lockstep, host as pacemaker**: every tick the host seals a bundle of the commands it
  received since the last one (its own included) and broadcasts it; every peer, host
  included, steps its own simulation with exactly those bundles, in order. Local orders
  are sent to the host and run when they come back in a bundle (one round trip; while the battle
  is paused, and after it until they are back, the player's own screen shows them given:
  `Game::show_orders_ahead`, see the client's notes). A client
  sends what it ordered since it last read the network together (`Session::flush`, on
  every poll and after the frame's interface), in messages of at most `BATCH_BYTES` (1 MiB):
  a formation move of thousands of units is one message. AI players run on every machine
  from the same state, so they need no traffic.
* **Transport**: TCP with `TCP_NODELAY`, length-prefixed bincode frames (at most 4 MiB),
  reader and writer workers per connection; the game thread never waits on socket reads
  or writes. Both queues are bounded by bytes and frame count; readers share a 256 MiB
  decoding/backlog budget across the host's connections, and decoded messages and game-thread
  poll batches have their own limits. At most 32 connections are kept; uncompleted handshakes
  expire after ten seconds. A frame once begun has ten seconds, and a second more for every
  16 KiB of it, to come whole (`frame_time`): a returning player's history parts come over a
  host's slow uplink, and a peer dribbling bytes is still cut off. Guests are numbered 1 to 254
  (255 is the lobby's for a guest not let in yet). Peers have a 1 MiB/20,000-command allowance
  per tick, including while paused; past it the sender's commands are dropped (not a reason to
  disconnect them). What goes round to everyone (chat, choices in the lobby, the pace) has an
  allowance too, sixty at once and ten a second, past which it is dropped: a flood from one guest
  would fill the queues of the others, and cut off whoever is not reading just then.
  Fixed-int bincode decoding rejects trailing bytes. The host owns a
  nonblocking listener, releasing its port immediately when dropped. Closing the program in a
  battle or lobby says goodbye first (`Session::goodbye`, `NetLobby::goodbye`, after the event
  loop), waiting up to 300 ms for it to be written (`Host::drain`, `Client::drain`), so the
  others hear that someone left rather than that a connection failed.
* **Handshake**: `Hello { name, protocol, data_hash, reconnect, password }` — the host rejects
  peers with a different protocol version or game-data fingerprint
  (`ta_data::Compatibility::network`, `Assets::network_hash`; with the mods' computer players
  when any brings one, `record_mods::InPlay::network_hash`: what a battle goes by of each from
  its `mod.toml`, `ta_vfs::mods::computer_players_identity`, and its module as `mod_ai::start`
  reads it, so copies alike in their files but not there do not play together), unauthenticated joins after the
  game started, and newcomers without the lobby's password when it has one
  (`Host::set_password`; players coming back with their credential need none). `Reject` carries
  a `Refusal` (version, data, started, credential, name, password, map, computer player), which the joining player's
  game words in their own language. A data refusal carries the host's mods in load order
  (`Refusal::Data { mods }`, `Host::set_mods`: each `NetMod`'s id, name, version, the digest of
  its files as records keep it, and whether it gives the game anything besides maps); the
  joining player's game compares them with its own and those installed (`lobby/data.rs`, on
  `ta_config::records::mods::check`) and names each that differs with what to do: turn it on
  in the launcher's Mods page, not installed here, turn it off (the host plays without it),
  another version or other files (you both need the same), another load order; a mod of maps
  alone is never named. When no mod explains it, it says so: other game files, so the installs
  differ. `Hello` and `Refusal::Version` keep their layout (a test holds their bytes), so
  builds of other protocols still tell each other they differ. A joining player waits for the
  answer (`Client::wait_for_answer`, on the connect page's worker thread) before the lobby
  opens, so a refusal is told on the connect page beside what asked for it. Connected names
  are unique ignoring ASCII case; chat senders are assigned from the connection. The
  network's fingerprint covers the winning VFS definitions, sides, build menus, scripts,
  models, AI and campaigns, but not the maps (`maps/`, from protocol 83): a map pack one player
  has and another lacks keeps nobody out, and the lobby checks the battle's own map. It folds
  SHA-256 file digests in canonical path order and keeps 64 bits for the existing wire
  field. Up to four workers read and hash files without caching potentially stale content.
* **Lobby**: host-authoritative slot list (humans by peer id, AI with difficulty, open),
  sides, colours, ready flags, map choice, game options and chat; `Start { map, seed,
  slots, rules }` makes every peer build the same `GameSetup`. In-game chat is relayed by
  the host (`Session::send_chat`); peer-issued cheats and host-only abandonment commands are
  refused at the network boundary. The protocol version (`PROTOCOL`) changes with the wire
  format or simulation behavior. `Client::poll` ends its batch at Start/Resume and retains
  later messages for the new session, including ticks and pace changes in the same read.
  Ally-chat and map-ping envelopes are authenticated to the connected player and relayed
  only to teammates and spectators; enemy clients do not receive those private messages.
  Spectators may send global chat, but cannot impersonate a player in private envelopes.
  The lobby relays no such envelopes (a player still in the last battle would read them), and
  names a lobby line's sender from its seat. New seats are dealt the game data's sides in
  turn (a mod's own, not ARM and CORE).
* **The lobby's page** (`lobby/page.rs`): at the left the battlefield (`field.rs`: the map on its
  sand table, everyone's start a pin with their picture, allies' joined, the host's to move and a guest's
  own to choose; the rules, and the host's address to share; RULES and MUTATORS a plate each, `menu/rules.rs`'s), at the right a plate a seat (`seats.rs`: two across, two teams facing each
  other), the chat and the way into battle always at the bottom right. The plates and the table
  take the room the window leaves, so a low window has a layout of its own rather than a page
  shrunk. The host chooses the map in a dialog (`map_dialog.rs`, the skirmish's too; `maps.rs` tells it who
  lacks which). `staged.rs` fills a lobby with people
  for captures (`TA_LOBBY_PEOPLE`, `TA_LOBBY_COMPUTERS`, `TA_LOBBY_TEAMS`, `TA_LOBBY_SEAT=guest`).
* **The battle's map**: once welcomed, a guest tells the host its maps (`Msg::Maps`: each map's
  file stem with the digest of its `.tnt` and `.ota`, `Compatibility::map_digests`, at most
  16,384), which the host's transport keeps for the connection, battles included
  (`Host::peer_map`), so whichever map the host chooses it knows at once who has it, even of a
  player still in the last battle's result. The host works out each person's state for the
  chosen map (`Lobby::map_status`: checking, ready, missing, another version: the same name
  with other contents) and sends it with the lobby. START BATTLE, and `--auto-start`, wait
  until everyone has the host's copy, spectators too (`Lobby::everyone_has_the_map`); the
  players' rows and the spectators' line say who lacks it, a guest's battlefield tells them
  theirs, the host's map list shows the maps someone lacks (their player count in red, who
  under the pointer) and the chat tells it once per map. `TA_LOBBY_MAP=<map>` chooses the
  battlefield of a lobby hosted from the command line (`--host`).
* **Coming back**: `Welcome` supplies a random 256-bit reconnect secret. After a player leaves,
  a connection must supply that secret and the same name to reclaim the slot (`Host::rejoin`).
  The game stores up to 64 credentials in the user's `reconnect.json`, scoped to resolved host
  endpoint, network data hash and normalized name, so restarting the application preserves rejoin.
  The address is kept among the games joined lately wherever it was joined from (`Keep::Joined`):
  a battle under way announces itself on the network no more.
  Maps are not in that hash, and the lobby's check does not see a returning player again: the
  host's session holds them back (`arriving`) until their maps, told just after the welcome,
  show the battle's map as the host has it (`Session::with_map`, set by the lobby from its own
  digest); with none, another version, or no word within `ARRIVAL_WAIT` (10 s) they are turned
  away (`Refusal::Map`) before anything is restored or sent: their army waits on, nobody is
  told they came or went, the battle goes on (no live ticks reach them meanwhile). Held back as
  their minute runs out, they keep their army: they are back in time. The minute begins with the
  battle's first tick at the earliest, not behind the host's loading screen.
  Secrets are redacted from debug output; this is slot authorization, not encrypted transport.
  The host then sends `Msg::Resume`: the start info, their player and every
  tick's commands so far (the host keeps the non-empty bundles), a long history ahead of it
  in `Msg::History` parts of at most `BATCH_BYTES` that `Client::poll` puts back together.
  The host sends history incrementally as its outbound queue has room, holding live ticks
  for that peer until Resume has been queued. Received history is bounded and checked for
  strictly increasing ticks. Missing empty ticks are synthesized lazily without allocating
  an entry for each elapsed tick. The returning client
  replays them at full speed (`Session::resumed`; the game simulates for most of each frame
  while far behind), the host waits for it as for any slow player, and play goes on in
  lockstep.
  The host retains at most 128 MiB of reconnect history. On reaching that bound it clears
  the history, announces that reconnect is unavailable, and continues the active match;
  transfers in progress are closed rather than handing out incomplete history, and only
  absent players' credentials are forgotten (the next battle's rejoining needs the others').
  A returning player comes back on a new peer number: the host's roster, the lobby to go back
  to and the start it sends on resuming all take it, and `Msg::Returned { old, new }` tells the
  others. A player back before the host noticed their old connection die is let in on their
  credential, the old connection closed (its `Left` first). While a long battle is on its way
  the joining page shows REJOINING THE BATTLE and how much has come
  (`Client::history_received`).
* **Losing the connection**: a client tells apart the host leaving (`Bye`), the host going on
  without it (`Removed`, then `Bye`: `Session::dropped`) and the connection failing (no word:
  `Session::link_failed`). The last two offer a player REJOIN (`Transition::Rejoin` connects
  again to the address kept by `Session::with_rejoin`; the credential lets them in), and the
  failed link's words allow that the host may have stopped too. A spectator is told instead that
  it cannot come back: the host lets only players back into a battle under way. (Removed from the
  lobby while still at the last battle's result is neither: `Session::removed_from_lobby`.)
  A computer without power or network closes no connection, so silence counts as a failed one
  (`Client::poll`; the host pings every `PING_INTERVAL`, 2 s): 45 s of it in a battle that has
  begun (`HOST_SILENT`), three minutes in the lobby and before the battle's first tick
  (`HOST_BUSY`: the host may be loading). A while nobody looked, our own computer asleep or
  loading, counts for a second at most. Before that, and while the host loads the battle still,
  a guest's battle says that it waits for the host (`Session::waiting_for_host`, after
  `HOST_WAITED`, 2.5 s without a tick), as the host says of everyone else who is behind
  (`Msg::Waiting`). Whoever is let go hears why whatever goes out to
  everyone in the same frame: a connection let go is left to its writer, which finishes what it
  was given (`Connection::send_frame`).
* **LAN discovery** (`lan.rs`): a hosting lobby broadcasts a small UDP announcement (port
  7891, `TAR2`: a random lobby number, protocol, data hash, TCP port, host name, map, players,
  open places (the seats that stand open and those the map has room for still, `places_left`),
  the battle's name, its seats and whether it takes a password) once a second, to
  the network and to this PC; the connect page lists what it hears, one card per lobby number
  (a lobby on this PC is heard both ways and joined by its loopback address), so LAN players
  need no address. A game of another version is greyed out (OTHER VERSION); one whose data
  hash (the network's, no maps) differs is tagged OTHER MODS OR DATA, its JOIN left on so its
  refusal says which mods differ. Each poll processes at most 128 announcements and retains
  at most 256 games.
* **Spectators**: `Lobby.spectators` lists people who watch (`SetSpectator`, the lobby's
  "Watch instead" button, or `--join ADDRESS --watch`). Newcomers to a full lobby, and
  players in slots beyond the map's start positions, watch too. They run the same
  simulation with `local_player: None` (full vision, a vision picker like replays), their
  commands are dropped, and the host does not wait for them.
* **Integrity**: peers report `Sim::checksum()` every 15 ticks (`HASH_INTERVAL`); the host
  compares with its own history and broadcasts `Desync`, which every HUD shows as an
  "OUT OF SYNC" banner. Only connected players' hashes of already-produced report ticks count;
  spectators cannot inject desyncs or advance the progress gate. Clients reject out-of-order
  live ticks. Peers may only command their own player.
* **Clients catch up** by stepping several bundles per frame when a backlog builds.
* **Pace**: pause and game speed are the whole game's. Anyone may change them
  (`Session::set_pace`: a client sends `SetPace`, the host applies it and broadcasts
  `Pace` with who did it). The hash reports double as progress reports: while a peer is
  more than `MAX_LEAD` (75) ticks behind, the host stops producing ticks and broadcasts
  `Waiting` so every HUD names the slow player — everyone plays at the pace of the slowest
  machine (or the one still loading), as in the original. After 20 s of waiting the host
  may go on without them (`Session::drop_waiting` tells them so, `Msg::Removed`, and closes
  their connections; they may come back); the others are told it can. Escape opens the
  BATTLE MENU, which says the battle goes on (it pauses nobody). `Session::paused_by` names who paused (the HUD's PAUSED BY banner, with RESUME
  for anyone playing). What the session announces is a `Notice` (paused, resumed, speed, back,
  the reconnect limit) that the game words in the player's language.
* **Who is in the battle**: every session knows its roster from the `StartInfo` (the host's
  own, a client's through `Session::with_roster`): each peer's player and name, so the round
  trips the host measures (`Msg::Pings`, every `PING_INTERVAL`, in the lobby and the battle)
  are shown by player (`Session::player_pings`: the top bar's bars for the slowest, the
  players panel's PING column), and "left the game" names the host. While a player who left
  may come back, the host tells everyone once a second who is away and the seconds left before
  an ally takes over their army (`Msg::Away`, `Session::away`).
* **Back to the lobby**: the host's session keeps the lobby the battle came from
  (`Session::with_lobby`). Once the battle is over for everyone (one team standing), the host's
  result screen offers BACK TO THE LOBBY: `NetLobby::after_battle` turns the session back into
  the host (`Session::into_host`: taking newcomers again, no rejoin list), keeps the seats of
  those still connected (nobody ready, the others' seats open again) and broadcasts
  `Msg::Rematch(Lobby)`. A player's session marks `rematch` and keeps the lobby as it changes;
  `Client::poll` ends the battle on the connection (a later `Start` is a new battle's), and
  their BACK TO THE LOBBY (the result screen, or a banner while watching) turns the session
  into the client (`Session::into_client`), the pictures that went round meanwhile with it. The
  hand-off happens before the menu's warm-up (`App::draw`, `Transition::ToLobby`). A player still on the
  result screen when the host starts the next battle goes straight into it: the session keeps
  the `Start` and leaves the next battle's messages unread (`Session::next_battle`,
  `NetLobby::next_battle`). WATCH HIGHLIGHTS is not offered in multiplayer (it leaves the
  session), and the profile's pages are not opened over a lobby (whose network the menu's
  drawing pumps).
* **While something loads** no frame of a battle or of the menus is drawn, but the loading
  screen's own go on reading the network (`hear_the_others` in `app.rs`): the session of the battle
  that loads, or the lobby the menus load round (`NetLobby::keep_up`; what its page would act on, a
  battle begun or the lobby closed, waits for the page). A spectator, whom nobody waits for, was
  cut off at 2,048 unread ticks otherwise, and a lobby answered nobody while its host's menus
  loaded. So `Session::backlog` says nothing of a player having come back: `Session::resumed_to`
  does.
* Worker socket writes time out after 10 s, each of a piece of at most 16 KiB (`write_frame`):
  Windows' send waits for all it is handed, so a history part of a megabyte in one timed out over
  a slow uplink, however steadily it went. A peer whose live traffic fills its bounded
  outbound queue is disconnected immediately, without waiting on the game thread.
* Tested by `crates/ta_net/tests/lockstep.rs` (two simulations over loopback TCP, four
  minutes of AI play, identical checksums) and two real game processes:
  `--host 7890 --auto-start 2 --net-check-tick 1200` / `--join 127.0.0.1:7890 --net-check-tick 1200`
  (`TA_NET_AIS=2` on the host adds two hard computer players, whose orders every machine
  derives; `TA_NET_MOD_AIS=<mod id>/<id>[:k=v,...];...` mods' computer players, every machine
  running their modules, the mods on in every process)
  (add a third process with `--watch` to check a spectator). `crates/ta_net/tests/hostile_commands.rs`
  has a guest and the host send commands of every kind with any values (others' units, made-up
  types, places off the map, others' players, cheats) through the real session over real data:
  nothing may panic, a player's abandonment and cheats are never bundled, the machines stay
  identical.

## Replays and saved games (`apps/ta_game/src/replay.rs`)

* A game is its `GameSetup` plus the commands of each tick. New records include both
  human and AI orders; legacy records regenerate the AI's decisions. Playback still
  advances AI brains, discarding their replacement orders for a complete stream, so a
  saved game can continue live. Catch-up records the full executed stream, including
  AI-only ticks, when upgrading a legacy save. Every real game is kept as a replay when
  left (`replays/*.tarep` under the active profile), one the player lost and watched on
  (KEEP WATCHING makes them a spectator) included: `Game::keeps_replay` asks whose battle it
  is, not who watches it, and a multiplayer battle is a real one for its spectators too (every
  tick of it reached them; `Game::networked` outlives the session, which goes first as the
  battle is left). It is kept once (`Game::replay_kept`), whichever way the battle is left: when
  the way out fails (the next world short of memory, its load failing), as it fails, the battle
  staying under the menu until something takes its place. "Save game" writes the same record
  as a save (`saves/*.tasav`, single player); a saved game loaded goes on to its next five
  minutes before the rolling autosave takes it.
* **Watching** (`game/watching.rs`): a spectator sees through `view_as`'s eyes (none:
  everything) and the HUD shows their figures (`watching::eyes`); the battle's history tells
  them of every player's units under attack (once a fight, half a minute or 700 units apart, the
  Commander's apart) and their notable losses (`Game::note_kill`'s), the player named, each with
  a place for LOOK and the alert key, while the notices under the top bar stay a player's (a
  spectator's battle window stays clear for a broadcast). A battle between computer players alone
  is told by their personas' names (`chatter::persona_names`, drawn from the battle's seed and
  sides, no rivals of the player's among them: everyone who opens the replay reads the same) in the
  cast, the companion, the statistics, the history and the film's title card, "Reborn AI (Hard)"
  their second line (`Game::player_label`, `player_kind`). A beaten player who keeps watching a
  team game (`Game::watching_team`, `Game::team_bound`) sees what the team sees while it fights
  on (the team shares one sight, `Sim::vision_slot`), the figures of one of the team (the first
  ally still in, or the one picked), of the enemy only who they are (`Game::may_inspect` keeps
  to allies, so the Tab panel, the statistics, the battle's column and the companion do), the team's
  signals and ally chat only, the team's losses and the enemy's only where the team saw them fall,
  no cast, and picks out only what the team sees; everything once
  the team is out or the battle is over. Display only: nothing ordered, simulated or sent
  changes.
* Replays play the orders back to a spectator (speed controls work); saves re-simulate
  their ticks in 14 ms slices per frame behind a progress bar, then continue live.
  Replays seek the same way: ahead by fast-forwarding (`Playback::seek_to`), back by
  starting the record over (`Transition::Rewind`, preserving camera, perspective, speed
  and pause state) and fast-forwarding. Construction preserves the recorded local player
  before switching to spectator view: Conquest resources, Commander XP and veterans
  depend on that identity. Seeking clears old effects, restores wreck heat and refreshes
  the skin perspective. Playback and highlight clips stop at the recorded final tick. The battle's
  history is told all the way through a battle run through fast (`Game::tell_quietly`: a save
  loading, a jump in a replay, a capture's), each event at its own time, with no notice or sound.
* File format (`RECORD_VERSION = 46`) and simulation revision (`SIMULATION_VERSION`) are
  separate. Verified compatible body layouts 36–40 remain readable and have frozen
  fixture coverage; 41 adds bounded compatibility metadata rather than changing commands;
  42 a Conquest battle's reinforcements, 43 the skirmish mutators (older setups read and
  written again in their own layouts: `setup::LegacySetup`, `SetupV42`, `LegacyRules`),
  44 the constructors on duty (a bounded byte list after the setup, empty in a record
  before it, which is written again without it; client state only, so no simulation or
  protocol change), 45 a mission's allowed units in its data hash, 46 the mods it was made
  with (a trailer after the body, docs/FORMATS.md; `Record::mods`, `None` before 46).
  Unsupported layouts and corrupt/trailing data fail validation. The menu reads files on
  workers and keeps summaries rather than all command histories in memory.
* `ta_data::Compatibility` caches content digests when assets load. Network identity is the
  fingerprint of every input but the maps (`Compatibility::network`, from protocol 83; the
  lobby checks the chosen map's own digest, `Compatibility::map_digest`), and which layers give
  anything besides maps (`Compatibility::gives_data`: what a data refusal names); format 41
  records compare shared rules plus the map and mission used in that battle. Adding an
  unrelated map or campaign listing therefore does not invalidate a new save. Legacy records
  still compare the global fingerprint (every input, maps included), which also keys caches.
  Save-time lookups use cached digests without archive reads.
* Saves resume only with a compatible simulation revision and matching data. Readable
  historical replays may be watched with changed data or engine builds; the menu and
  replay controls label this as **Compatibility playback**, with a warning that AI,
  physics and outcomes may differ. Recording AI orders reduces one source of drift; it
  does not make changed physics or missing mod assets equivalent. Replay viewing awards
  no career progress. Files are written atomically through private temporary names.
* **Records and their mods** (`record_mods.rs`, `menu/record_prompt.rs`; shared:
  `ta_config::records::mods`, `ta_ui::record_mods`): every record names the mods mounted
  (`record_mods::InPlay`, made in `main.rs` and remade by the map editor's remount: each mod's
  id, name, version and `ta_vfs::mods::content_digest`, worked out on a thread as the game
  starts; a record written before they are done waits for them). A record whose data hash is
  not today's is asked about as it is opened (the saved games and replays page, Continue, a file
  from Explorer or the launcher): each mod it needs not installed, off, another version or other
  files, each on that it was made without, another load order (`ModCheck`), and what that does
  to a save (played over into another battle) or a replay (it does not show the battle it
  recorded). USE ITS MODS AND RESTART saves its load order (`ModCheck::load_order`: its mods,
  and map packs of the Maps page kept on) and starts the game again on it (`record_mods::restart`:
  the install, profile and a capture's arguments kept); GET IT IN THE LAUNCHER starts the
  launcher with `--mod <id>` (one running already is called to the front and shows it:
  `instance::ask_for_mod`); LOAD ANYWAY opens a save of today's simulation with today's data
  (`Record::opened_anyway`, checked by `validate_anyway`), WATCH ANYWAY a replay as
  Compatibility playback. The list says which mods each record uses, or the first that is not
  as it was. The launcher's Your battles reads the mods from each record's end and asks before
  CONTINUE or WATCH when they differ from those it would start the game with (by version: it
  reads no mod files), offering to turn them on and play, to GET a missing one from the
  catalogue, or to open it anyway (`--anyway`: the game then asks nothing). Records before 46
  name no mods: they are told by their data hash alone, as before.
* Headless tests compare live, legacy and full-command playback checksums and verify
  legacy-save conversion. Native `--net-check-tick` probes can compare a battle, its save
  and its replay at the same tick with matching inputs.
* **The replay's big moments** (`replay_scan.rs`): as a replay opens (`Transition::Play`, not a
  save), a copy of the battle at its first tick (`Sim` and the `SkirmishAi`s, which think along
  as in playback: their orders count when the record has only the humans') runs through the
  whole record on a thread of its own, its losses tallied as the highlights tally them
  (`Tally::note`, `Tally::marks`: `find_moments` over every loss, no copies kept). Every 900
  ticks it shares what it has found (`ScanState`: how far, the marks so far); a 25-minute
  battle takes about 5 s. The replay bar's timeline draws the marks over its track (colour by
  kind, size by worth, a tooltip naming each; a click jumps 3 s before it) and the scan's
  progress along its foot. A rewind hands the scan on (`ReplayScan::is_for` the same record);
  leaving the replay drops it, which stops the thread.
* **The cast** (`hud/cast.rs`, `Game::cast`): a broadcast's view of a replay or of spectating.
  Two players head to head across the top (their colours, names and sides, the clock between,
  the armies' worth as a tug of war: armed mobile units' metal plus energy / 60; income, units,
  kills, the three furthest-along things their factories build), three or more in a table
  with headed columns. Notable kills (`Game::note_kill`: Commanders, mobile units of 200 metal
  and buildings of 400 and up) come into a feed down the right, under the scoreboard where
  the window is too narrow for both, for 8 s, each on a plate as wide as its words (a loss nobody made
  has a cross; what is reclaimed, given up or upgraded in place is none). The groups of units on the bar under the battlefield step aside
  (the scoreboard has those; a selection still shows), and the replay or spectator bar leaves
  the picture after 3 s without the pointer, a key or a click (`Hud::controls_shown`; not
  while paused or pointed at). The action camera directs (`app.rs`): every 2 s it looks at
  `Game::fights` (units seen firing, in 512-unit cells with their neighbours: the middle, how
  many fire, twice their RMS spread); it holds a fight 3 s at least, moves to another more
  than 700 units away once that one is half as busy again (after 5 s) or its own dies down,
  cutting to one over 1,600 away and gliding to one nearer. In the cast it frames the fight
  (`highlights::zoom_for` the spread) in the open picture under the scoreboard. Scrolling,
  a middle drag or (in the cast) the wheel takes back the camera.
* **A replay made into a film** (`film.rs`, `ta_mp4`): the replay bar's EXPORT VIDEO dialog
  chooses what (the whole battle, a stretch dragged out on a track carrying the scan's marks,
  or the ten worthiest big moments one after another, those that meet joined), the picture
  (720p to 4K, 30 or 60 a second, bits a pixel by quality), the camera (the director, a
  cinematic one at pitch 0.72 slowly circling the director's fight, or the view as set; the
  cast's framing is 0.8 of a fight's spread, the cinematic 0.7), the cast's scoreboard and
  kill feed, titles and sound. The film is made on the game's own frames: `State::frame`
  steps the battle 1/fps a frame (`Film::dt`), the player's input ignored; `film_after_update`
  waits for each stretch's start (`seek_replay`: fast-forward, or a rewind), then swaps in an
  offline `GameAudio::film` (the player's balance at 0.9) for the speakers' and rolls;
  `film_picture` runs a second pass of the main egui context at the film's size (ppp the
  picture's height / 600, so it is laid out as the game is: the HUD's unit pictures and
  portraits are that context's textures) for the cast (`Hud::film_overlay`, on the film's
  clock) and the titles (`Film::overlay`: the battle's card, the big moments named at their
  height, fades), draws the picture under it with `Renderer::render_image_with` (the scene's
  targets kept at the film's size meanwhile, `set_film_size`), mixes 48,000 / fps frames of
  sound, faded with the picture, and hands both to `ta_mp4::Mp4Writer`. Because egui takes
  an Area missing from the pass before as newly shown (and fades it in from nothing), the
  film's interface is drawn without Areas fading (`fade_in(false)` on the cast's, layer
  painters for the titles) and the window shows only the film's page, drawn into its root
  Ui (`Film::page`: the latest picture now and then, progress, time left, CANCEL; at the end
  SHOW IN FOLDER, WATCH IT), presented some twenty times a second (`Renderer::render_ui`, else
  `skip_frame`) so that vsync does not hold the film back. A 1080p60 film is made at about 90
  pictures a second here, 720p30 at about 125. Films go to `Videos\TA Reborn`
  (`ta_config::videos_dir`) as `<map> 001.mp4`; a film left unfinished leaves no file.
* **Social media clips** (`clips.rs`, `clip_dialog.rs`, `app/clip_play.rs`): the replay bar's
  EXPORT CLIP makes 30 or 60 seconds of the battle, vertical (9:16, 1080 × 1920) or horizontal
  (16:9, 1920 × 1080), the stretch chosen by the game. The replay's scan also keeps what went on
  second by second and where (`ActionLog`: shots, a fifth of a shot where fired from and the
  rest where aimed; blasts by their area of effect; losses by worth; a nuclear strike's and a
  Commander's fall more; the places it gathered in, 256-unit cells round the busiest, with their
  spread; and every big blast's tick and place). `candidates` scores every stretch of the length:
  how busy each second is against the battle's own busy level (its 90th percentile, above it on a
  log scale, counting more when it is in one place), weighted to count more late in the stretch,
  the climax (the busiest moment, smoothed) placed between a half and most of the way and clear
  of the end tag, the action rising to it, a nuclear strike or a fallen Commander in it, a dead
  start counting against; the best four that do not overlap much or share a climax are offered,
  each started where no big blast went off in view in the second before (`clean_start`). `plan`
  directs the camera: anchored on the climax's busiest place, it follows that fight forward and
  back in time (the busiest place within 760 units), holds where nothing goes on, cuts to the
  busiest elsewhere only after a shot of four seconds, never just after the start or before the
  end, and is smoothed both ways in time (so it moves before the fighting does), a Catmull-Rom
  glide between its keys a second apart. The camera is the perspective one, lower than the
  battle's (pitch 0.9 vertical, 0.84 horizontal), sweeping some twenty degrees across north,
  framing the fight by the picture's narrow side (vertical 1.6 of its spread across, closer),
  its focus in the middle of the part social apps leave clear (`Shape::safe`: vertical 13% top,
  25% bottom, 14% right, 6.5% left, the strictest of TikTok's, Reels' and Shorts'; horizontal a
  player's title and controls). The dialog offers the stretches as cards: a picture of each
  climax (`ClipPreviews`: the replay taken to a moment before it, played up to it, paused and
  drawn in both shapes, the battle quiet behind the dialog; it goes back where it was when the
  dialog closes without a clip), when, what happens and a line of how the action builds; the
  best chosen. The clip is a film (`FilmSettings::clip`, `Film::clip`): it opens on the action
  (apps take the first picture for the cover), the titles over it (`ClipLook`, a point a pixel at
  1,080 across: the map and who fought, a tug of war of the armies' worth across the top of the
  safe part, the worthiest big moments named at their height, an end tag with the emblem
  darkening the picture), its sound lifted 3 dB and held under -1.5 dBFS (`Limiter`), coming in at
  once and going out over the end tag. H.264 High at about 7.5 Mbit/s (0.12 bits a pixel at 30 a
  second: a minute is under 60 MB), AAC 192 kbit/s, the index first (`ta_mp4::faststart`: `moov`
  moved before `mdat`, chunk offsets shifted, done in Rust after Media Foundation, whose own
  moov-first remux wrote a broken file). Clips go to `Videos\TA Reborn\Clips` as
  `<map> <mm-ss> <shape> <n>s 001.mp4`. Captures: `TA_CLIP=30v|30h|60v|60h` (`TA_CLIP_PICK=n`,
  `TA_CLIP_DIALOG=1`, `TA_CLIP_MUSIC=1`, `TA_CLIP_SOUND=0`, `TA_CLIP_TITLES=0`,
  `TA_CLIP_SCOREBOARD=0`).
* **The companion screen** (`companion.rs`, `hud/companion.rs`): a second window, filling a
  display other than the battle's (`other_display`, borderless): the one COMPANION DISPLAY names
  (`gameplay.companion_display`, the system's name for it), else the first other than the
  battle's (`companion::choose`). On a Mac, a second native full-screen transition can hide or
  resize the battle. The companion instead fills the other screen
  as a borderless auxiliary window in the same Space (`macos::place_companion`).
  Nothing keeps such a window to its display but the game: `follow` puts it back over it when its
  resolution changed, or the arrangement of the displays. With the battle in a window the Dock
  and the menu bar stay, over every window: it takes the room they leave. In full screen it covers
  the whole display, the camera housing of a MacBook's own included (a full screen of its own began
  below that): its page is laid out under the housing (`Companion::notch`, egui's safe area).
  Once a second `Companion::follow` looks again: its display
  gone (the system put it on the battle's) or the battle's window come onto it, it moves to
  another; with the battle's display the only one left it closes, saying its key shows the page
  over the battle. It has a surface of its own on the battle's device, and handles of its own
  to the device (the battle's renderer is lent to the loading worker while a battle loads, and
  it is drawn then too) (Fifo, in turn with its display: drawn at most every other refresh of
  it, `pace`, a frame is handed over without waiting; Mailbox, on NVIDIA's Vulkan driver, waited
  a whole refresh in `present` on the battle's thread, the battle's frame p95 33 ms in place of
  9; `companion::Pacing`: three frames in a row over 4 ms, the page's build with its hand-over,
  halve its rate, down to 7.5 a second, and 30 in a row under it double it again, up to its
  display's pace; not drawn while minimised or occluded), its own egui context, input state
  and renderer, and a second `Hud` and `Minimap` whose pictures and side skin are loaded in its
  context; the portraits its panels ask for are drawn by the battle's studio and registered
  with its renderer; its colours are moved by the menus' theme's grade where that is in use
  (`menu_theme::Grade`, as the battle's HUD's). On Windows it is made a window that does not
  activate (`WS_EX_NOACTIVATE`, and `WS_EX_APPWINDOW` to stay on the taskbar), so a click on it
  looks or orders while the keyboard stays the battle's; Alt+F4 pressed over it comes to the
  battle's window, whose close is the companion's while the pointer is over it
  (`Companion::pointer_over`). On other systems a click on it takes the keyboard:
  `companion::route` sends its keys on to the battle's input (a key pressed to the battle alone,
  unless a text field of its own has the keys; a key let go of and the modifiers to both; its
  focus lost lets go of the keys held through it, `Input::let_go_of_keys`, not the pointer's
  buttons), and the battle takes them as its own window's (`State::companion_has_keyboard`).
  `App::window_event` hands it its own window's events first; closing it closes only it. With
  one display, its key (or the pause menu's button) in a battle shows the page over the battle
  window instead (`companion::Overlay`: an area over everything, laid out as a companion screen
  of the window's size, `companion_zoom`, with a `Hud` and a `Minimap` of its own, kept while it
  is put away): it takes the pointer, counts as a dialog over the battle
  (`battle_overlay_open`), hides the battlefield, not drawn under it (the window drawn thirty times
  a second meanwhile, as the companion screen is), and its key, Escape or its
  close button put it away.
  `State::companion_frame` draws it after the battle's frame, some thirty times a second (its
  time in the frame's work and, on its own, in the developer panel's timings), and in the map
  editor and space scenes; `State::companion_loading_frame` while a battle loads:
  `Hud::companion_page` lays out a header (the battle's title, the clock and pace, whose battle,
  a close button: a display it fills has no other; a mission's or a scenario's goals under
  them; over them in red while the Commander is under attack or a nuclear launch is detected,
  the alarm, with LOOK), then the map and the plates by `hud/companion/layout.rs` (pure, tested
  on every screen and map shape): the map beside the plates, as large as two columns of 230
  points at the least (and their 30% of a wide page) leave it, a third column beside a tall
  map, a plate under a wide one; or the map across the top (standing up, 5:4, Shore to Shore),
  the columns under it and a plate beside it: whichever shows the map the larger. The map is
  `hud/companion_map.rs`'s, the minimap in its `MapStyle::Companion`: the units' marks from an
  atlas of the strategic icons' shapes made at start (`minimap/marks.rs`, white in a dark rim,
  tinted per mark, one mesh a layer; what a mark may show is `marks::mark`'s, from `Game::seen`),
  the Commanders' health, idle units pulsing, fights from `game::fights_of` over the units seen
  firing (every ten ticks), found in the same one pass over the units as the marks; the map's own
  trees and rocks laid on its picture as shades, as the map has them (`map_preview::lay`); the
  wheel zooms on the pointer, the middle button pans (`minimap/view.rs`), and once the view keeps
  still the ground in it is drawn sharp on a worker, `map_preview::render_area`; a drag boxes
  units in, a right drag draws a line, `Game::formation_move`; a strip of the selection's orders
  and the layers METAL, SIGHT and RANGES under it, a legend under that; its clicks act on the
  battle: look, send the selection (the click that does which by the order button,
  `minimap/buttons.rs`), ping. Each plate is as tall as what it holds
  (`layout::stack`; the columns split so that each holds its plates whole where it can,
  `layout::partition`): the economy (the stores with income and spending as the top bar has
  them, a stalling store's row red; what spends the most, `Sim::unit_flows` by kind every ten
  ticks; the charts of the last three minutes, started from `PlayerStats::history` when the
  page is new to a battle under way, or of the whole battle with the allies' income; what is
  being built and its time left, `hud/eta.rs`), the forces (the control groups, the selection's card,
  `hud/card.rs`, a mixed one's with its switches under its pictures and as tall as those want,
  `card::height`, and the groups, in lower rows or two columns where the plate is short,
  `group_columns`), production (the factories by kind and what they do, STALLED,
  the time left, scrolling; the idle constructors and factories as `Game::idle_builders` and
  `idle_factories` count them), the allies in a team game (army, income, Commander, UNDER
  ATTACK with LOOK, SHARE, GIVE) and the events (`battle_history::Entry` keeps each notice's
  tone, place and topic, as `game.rs`'s `post_on` puts it up; `post_to`, an attack's, is the
  fighting's, or an alarm in trouble's tone: coloured, filtered, LOOK where there is a place).
  A list that scrolls ends with a whole row (`whole_rows`) and says at the end of its heading how
  many more are below (`more_below`).
  What it counts among the units it counts in one pass a tick (`companion/command.rs`'s
  `Census`). Watching, a column of its own (`hud/companion_watch.rs`) holds a caster's console:
  a replay's time, end and timeline (the scan's marks), transport and speed, or LIVE; SEE ALL
  (no fog), FOLLOW (the action camera) and CAST; a card for every player (`cast::standings`:
  name, side, ARMY worth against the largest, income, units, kills, what they build, the live
  first by army, the defeated after; a click sees through their eyes, `view_as`, again
  everything), and tabs under them: PRODUCTION (every player's factories, alike kinds together),
  MOMENTS (the scan's, SEEK) and ACTION (`Game::fights` twice a second, the notable kills,
  LOOK). The cards scroll before the tabs go (`split`), a card whose figures leave no room for
  its pictures gives them a line of their own (`card_shape`), and the economy's and forces'
  headings name whose figures they are (`companion_watch::heading`, `whose_mark`). The battle
  decided, its result and statistics (`stats.rs`'s table and graphs) take the plates' place. Its zoom
  (`companion_zoom`): the display's own scaling 1.8 times, as far as 1,024 by 600 points (600
  by 1,024 standing up) still fit: a larger screen shows more. Cards take the page's place
  (`hud/companion_cards.rs`, `CompanionView`): outside a battle, a sketch of the page, its key,
  the display it fills and whether every battle opens it; a battle loading, what the loading screen
  tells of it (`LoadingHost::told`: its map as the table has it, `map_preview::painted`, and who starts
  where, its kind and name, the land, who fights, how far the loading is and its stage; no share where
  that has none); a saved game catching up, its
  map, the battle's time played through of the time saved and `Game::catch_up_progress`, the
  battle window's figure. Its key
  (`companion`, Alt+C) or the pause menu opens and closes it (`Game::companion_toggle`); the
  `gameplay.companion` setting opens it with every battle when there is a second display, and
  otherwise a battle with one says once that it can be had (`gameplay.companion_hint_shown`:
  once for good); changed in the options, it is followed
  at once (`companion::follows_setting`: off closes it however it was opened, on opens it in a
  battle as the battle's start would). Captures: `TA_COMPANION=1` (or
  `--open companion`, a battle `TA_RESULT_MINUTES` in) open it hidden and
  `TA_COMPANION_SIZE` large (1920x1080; `TA_COMPANION_NOTCH=<points>` of its top as under a
  MacBook's camera housing), and `TA_COMPANION_SHOT=<file>` at
  `TA_COMPANION_AT=<frame>` saves its picture (drawn again offscreen: a window's surface
  cannot be read back); `TA_COMPANION_MOUSE` works its mouse at given frames, drawing it then
  (`minimap/script.rs`), and `TA_COMPANION_MAP_TIMES=1` logs what its map plate costs;
  watching, `TA_COMPANION_TAB=production|moments|action` opens that tab under the players and
  `TA_COMPANION_WATCH=<n>` sees through player n's eyes, as a click on their card does;
  `TA_COMPANION=overlay` shows the page over the battle window instead, and
  `TA_COMPANION_LOADING_SHOT=<file>` saves its picture `TA_COMPANION_LOADING_AT` seconds (0.5)
  into the next battle's load.
* **`ta_mp4`**: Media Foundation's sink writer on a thread of its own (COM there, its own
  apartment), the graphics card's encoder where Windows offers one, else its own (the writer
  is opened again without hardware transforms when the first will not take the pictures).
  H.264 High at the film's size, rate and bits; NV12 in, converted from RGBA on that thread
  (BT.709, studio range, a band of rows a core; `rgba_to_nv12`), the stream tagged BT.709;
  AAC-LC 48 kHz stereo at 192 kbit/s from 16-bit PCM. Pictures queue three deep, and the sink
  writer holds the thread while the encoder is behind (its throttling, left on), so a game that
  draws faster than the film is encoded waits instead of filling the memory; each
  sample's time is counted in whole pictures and sound frames, so the sound never drifts
  from the pictures. `cargo run --release -p ta_mp4 --example film -- out.mp4 1920 1080 60 5`
  writes colour bars and a tone to try a size (`TA_MP4_SOFTWARE=1`, here and in the game: with
  Windows' own encoder whatever the card has). `Mp4Writer::create_fast_start` (clips) moves the
  finished file's index (`moov`) before its pictures (`faststart.rs`), so it plays as it downloads.

## Campaigns

The briefing (`briefing.rs`) plays before a mission: START MISSION on the campaign page makes
the mission's `GameSetup` and a `Briefing` (the page draws only it while it is open). TA's
MessageArrived beep (`UiSound::Message`), the narration (`camps/briefs/<narration>.wav`;
`wav_envelope` uses the playback decoder to read its length and both channels' loudness
sixty times a second for the trace; unreadable audio falls back to text), the words
revealed in time with it (`Briefing::shown`: over 90% of the recording after a short lead,
30 characters a second without one), the glamour picture, and the theatre of operations: the
map's own minimap with the mission's player-1 units and start pulsing. BEGIN MISSION or
Enter starts it; `--open briefing` (with `TA_BRIEF_AT=<seconds>`) for captures. The pause
menu's briefing replays the narration through `MusicRequest::Narration`.

* **Data** (`ta_data::mission`): `camps/*.tdf` list each campaign's mission OTAs. A mission
  OTA adds briefing keys (`brief`, `narration`, `glamour`, `useonlyunits`) and objective
  keys to the map OTA, and per-difficulty schemas place units with an `InitialMission`
  script (docs/FORMATS.md has the language): `m x z` move, `p x z` patrol (points loop),
  `w n` wait n seconds, `wa [ident]` wait until attacked, `a name` attack a complete ident or
  group before treating it as a unit type, `o move fire` standing orders (move order first),
  `g ident` guard,
  `s` the player may take the unit over from here (below), `i ident` start aboard that
  transport, `b TYPE [n]` a factory builds (`b TYPE x z` a constructor), `bw n` missiles,
  `u [x z]` set one unit down, `d` self-destruct. `ta-tools missions` lists what it can't
  read (TA's own slips). A schema's units are its `[units]`, or where it has none, the section
  whose entries name units (`Unitname`), whatever it is called: TA: Escalation's engine read
  `unitse` for TA's `units` folder, and its copies of TA's missions keep their units in
  `[unitsE]` (all 175 of them). Read only as `[units]`, they placed nothing and were lost at once.
* **Objectives**: every victory goal must be met (TA's rule, `MissionRules::all_victory`;
  scenarios keep any one), any defeat goal loses. Victory: DestroyAllUnits,
  KillAllMobileUnits, KillEnemyCommander, KillUnitType, KillAllOfType, CaptureUnitType,
  BuildUnitType, MoveUnitToRadius (a building named: one finished there; any unit: mobile
  ones), UnitTypePassesX/Z (a line crossed away from the start side,
  `ta_data::mission::Line`), VictoryTimerRunsOut (seconds). Defeat: AllUnitsKilled,
  CommanderKilled, AllUnitsKilledOfType (anyone's), UnitTypeKilled, AnyUnitPassesX/Z (an
  enemy unit), DeathTimerRunsOut, and a `MissionCriticalUnit` of the player's lost
  (`Objective::UnitLost`). A count of 0 means 1. Evaluated in the sim (`ta_sim::mission`)
  every 15 ticks.
* **Setup** (`ta_sim::mission::setup_mission`): TA player n = sim player n-1 (1 = human);
  health %, facing (degrees from south), idents and groups, passengers boarded. No
  commanders are spawned; the mission's own units, resources, `lineofsight`/`mapping`, unit
  whitelist and `maxunits` (`Sim::unit_limit`) apply. Capture targets are exempt from
  automatic fire; units placed with `Immunity=1` take no harm (`Sim::is_immune`, in the
  damage hook `Sim::cheat_damage`). The editor's AI keys: `AiIgnore` (`Sim::ai_ignores`:
  computer players' units never target it automatically, `Sim::find_target`, and `ta_ai`
  leaves it out of its survey), `AiPriorityTarget` (`Sim::is_priority_target`: their
  automatic fire, and `ta_ai`'s waves, air strikes and focused fire, go for it first),
  `BuildPriority` (`Sim::build_priority`: `ta_ai`'s factories make it where they would a
  combat unit). The player's `InitialGroup` digits come back as `MissionSetup::
  control_groups`, which the client makes its control groups. A unit of the player's with a
  script is the mission's until the script reaches an `s` or ends, as TA's editor's notes give
  the rule (`MissionRules::held`, `Sim::held_by_mission`): the player's commands pass it by
  (`Sim::without_held`), no one loads or takes it apart, and the client neither selects it nor
  forgets it from its control group. A patrol never ends, so a patrolling unit with no `s`
  before its patrol (Ambush!'s convoy) stays the mission's. Every computer player of a
  mission has a `SkirmishAi` (`GameSetup::mission`); it sets its placed guns that hold their
  fire (the Big Berthas, Intimidators, Doomsday Machines TA builds on hold fire) going as it
  does its own (`SkirmishAi::arm_defenses`), once no script runs them. The player's placed
  units were never built: `setup_mission` gives them their file's `StandingFireOrder`
  (`sim::file_fire_state`), so I09's and T31's Annihilators fire at will and the Berthas wait
  for the player, as their files say; what anyone builds comes out on TA's hold fire.
* **Playable or not** (`ta_sim::mission::unplayable`): a mission the game's data can't play, the
  mods that are on in it, is said so rather than started to be decided at its first look at its
  goals: one that places no unit for the player (three of Total Mayhem's own missions are maps
  made for skirmishes), none the data has (a total conversion's units in place of TA's), no
  Commander where it is lost with one (`CommanderKilled`, the player's placed under a name the
  data lacks), or whose every victory goal names a unit type the data lacks. The campaign page
  marks it MISSION NOT PLAYABLE, with why, and offers no START (`campaign::not_playable`);
  `Game::new` refuses it (`campaign::MissionNotPlayable`, which the menu says, `--mission` too).
  TA's own all play (`every_campaign_mission_can_be_played`). The game's log says how many units
  a mission placed, and once it is decided, the goals that decided it (`Sim::mission_goals_met`,
  `Objective::describe`). The campaign smoke test plays every mission with a mod's data too
  (`TA_TEST_MOD=<mod folder> cargo test --release -p ta_sim --test mission every_mission --
  --ignored --nocapture`), saying why any is decided early.
* **Scripts** run in the sim (`UnitScript`, every tick from `check_mission`) as steps: runs
  of orders the unit carries out itself (`Move`, `Patrol`, `Wait`, `WaitAttacked`,
  `AttackType`, `Guard`, `SetStates`, a constructor's `Build`), each followed by an end mark
  (a wait of years) whose reaching the front starts the next step; between them what orders
  can't say: a factory's production (its queue) and the way its units leave (its rally), a
  transport setting one unit down (an `Unload` cut short after the first), self-destruct,
  what is chosen when the step comes (`g`/`a` naming a group or a unit type: the nearest;
  `wa` naming a group: any one attacked). Passengers' scripts wait until they are set down,
  their opening waits counted from the start. Boarding checks ownership, cargo size and free
  space; passengers reserve it as they board so a type/group can use the next free transport.
  Explicit `TransportMaxUnits` overrides the legacy capacity (the hovercraft of the last Arm
  Core Contingency mission carries six); air transports still carry one.
  A script ends with its unit, a change of side, or the end mark gone (someone gave
  the unit orders of their own); computer players leave units to their scripts
  (`Sim::runs_mission_script`).
* **Capture**: `CanCapture` units (the Commander) convert enemy units, in a time
  that goes by the unit alone (`work_times::capture_ticks`), and whole again for the next side that
  captures it; it takes its captor's fire order, and so does what came over with it
  (`Sim::side_group`).
* **Client**: campaign page (unlocked missions, glamour art, colour-coded briefing,
  objectives, narration, difficulty), objective rings on the ground and minimap, mission
  outcome screens, progress in `progress.toml` (`ta_config::CampaignProgress`): how many
  missions are won in a row from the first on (`completed`), those won out of turn (`ahead`)
  and the one won last (`last`). A mission is open (`is_open`) when it is the campaign's first,
  has been won, or follows one won; a campaign goes on (`next`) with the first mission not won
  after the one won last. A mission won counts there with cheats too, which cost a battle its
  career alone. `all_missions` (UNLOCK ALL MISSIONS in the cheat panel, `+missions`) opens every
  one and counts none as won.
* `ta-tools missions` validates every campaign mission against the game data.

## Scenarios (`apps/ta_game/src/scenario.rs`, `menu/scenarios.rs`, `hud/scenario.rs`)

* **Files**: TOML (the format, `ta_data::scenario`, shared with the mod check), built in
  (`apps/ta_game/scenarios/*.toml`, `include_str!`), from the settings folder's `scenarios/`
  (the page reads the folder when it opens; a bad file is logged and skipped; one that needs a
  map or unit the game lacks is listed, greyed, with why) and from the mods that are on (each
  mod's own `scenarios/*.toml`, `Vfs::layer_list`, known as `<mod id>/<id>`:
  `ta_data::scenario::mod_id`, `Origin::Mod`; their words shown as written, `scenario::words`).
  A scenario names its map, a `kind` (survive, endless, hold, escort, strike, clock,
  race, battle: the list's tag), a briefing, the player's force and the enemies' (side,
  start, resources, Commander, placed units with `patrol`, `hold`, `xp`, and `from` /
  `until` a difficulty; an enemy's `ai` is a computer player, "chosen" the difficulty
  picked, or none: its units follow their orders), goals and waves. It may add allies
  (`[[ally]]`, forces of the same kind on the player's team, after the enemies in player
  order), a skirmish's mutators (`[mutators]`, `Sim::set_mutators`: a ceasefire, resources,
  kinds of unit left out), the time of day (`time`: hours, or keys of [seconds, hours] eased
  between, going round the clock past 24: `stage::Hours::at`, over the settings' sky, under
  `TA_TIME`), rain (`rain`, under `TA_RAIN`) and transmissions (`[[message]]`: `at`, `from`,
  `text`, `side` "player", "enemy N" or "ally N", `from_difficulty`), which come in on the
  comms card (`hud/comms.rs`) as the AI's chatter does, with the speaker's side's Commander
  on its screen and HEADQUARTERS, ALLIED COMMAND or ENEMY COMMAND under the name.
* **The player's side**: a file is written for one side (`[player] side`) and may offer others
  (`sides`). `ta_data::Scenario::played_as(side, data)` makes of it the scenario as it is on that
  side, before anything else reads it: the player's units and those its goals name stand for their
  counterparts (the file's `[[counterpart]]`s, else `ta_data::counterparts`: the same letters after
  the sides' name prefixes, else a table of TA's pairs; a change of that table changes how old
  records of such scenarios play), the forces that `swaps` exchange sides with it, what is of
  `player_side` alone is kept or left out, and the briefing is that side's. The side chosen is the
  setup's own (`players[0].side`), and the file is kept as written: a saved game or a replay makes
  the same of it again. The page (`Entry::side`), the setup, the mod check and the layout pictures
  all go through it, each side for itself (`without_counterpart` tells the units nothing stands for).
* **Positions** are words that fit any map (`Ground::place`): `start N` (the map's start
  positions), `centre`, compass points, `X% Z%`, `X Z` pixels, then `toward <place> by
  <pixels>` and `+ DX DZ`. Units go on rings round the spot (`Sim::place_units_bound`:
  buildings on the nearest free sites; ground units only where they can reach the other
  side's start, trees included, so none begins in a clearing it can't leave).
* **Goals** become `ta_sim::mission::Objective`s: `survive` (a timer to victory), `hold`
  (`HoldArea`: the player's side alone in the circle, ground units, for so long in all;
  `enemy_holds` the reverse), `reach` (a unit, or the Commander, into a circle), `destroy`
  (the enemy Commanders, everything, the army, or every unit of a type: with the waves
  still bringing one, `KillAllOfTypeToCome`), `metal` /
  `enemy_metal` (made in all), `time` (defeat when it runs out), `lose` (the Commander,
  everything, a unit type). "Destroy everything" waits for the waves still due; once
  none are, the last five or fewer enemy units show on radar (`Game::last_enemies`).
  Distinct hold circles keep separate cumulative friendly/enemy clocks in
  `MissionRules::holds`; the HUD reads the clock for each goal's own position/radius.
  Destroying the Commanders also waits for enemy Commanders scheduled in future waves.
* **Waves** (`Wave`, sent by `check_mission`): units of an enemy appear at a place (several
  split by `|` take turns) and attack-move to a place or the player's nearest forces; or they
  come out of the sender's own units of a type (`out_of`: `Wave::out_of`, `Sim::doors`), dealt
  round those that stand, each kind by the share standing of those the scenario placed, rounded, one
  at the least; once none stands `remnant`'s share comes from the wave's place, or nothing, and
  then the wave is no longer waited for (`wave_to_come`: one being built may send yet);
  `every`/`times` repeat them (`times` 0: until the end, capped at 200), each `grow` times
  bigger; counts scale with the difficulty (Easy 0.6, Hard 1.5) but `boss` units'. Their
  units then hunt (`hunt`, every 2 s): idle ones attack-move to the player's nearest
  forces; ones that have hardly moved for 6 s with somewhere to go (wedged in a crowd)
  each get a point of their own near it. A unit whose every weapon fires on order only (a
  bomber: TA's bombs are `commandfire`, aimed of their own accord only on patrol or
  attack-move with fire at will, and TA's bombers stand on hold fire, so an attack-move only
  flew it over the player's base) is given an attack order on the nearest of the
  player's side its own side sees (in sight or on radar: `Sim::seen_by`, never through the
  fog) that its weapons can hit (`Sim::engages`: not an aircraft in flight, nor a bad
  target), then an attack-move to where that stood; it keeps on it while it stands and is
  seen, then takes the next, and seeing none attack-moves on as the others do (the skirmish
  AI's strikes order their bombers the same way, `Order::Attack`). `stay` keeps a wave where
  it was sent (the hill's defenders). A player that sends waves is `endless` (never defeated for having no
  units). `SimEvent::WaveArrived` puts a notice and an alert up. Reinforcements are waves
  too (`player = true`, or `ally = N`: `Wave::friendly`): they go to `to` or wait where they
  come in, hunt nobody, and are neither counted with the enemy's waves nor waited for by a
  goal; their notice says so.
  Zero-count entries and non-boss repeats after zero growth spawn nothing. Captured or
  transferred friendly hunters leave the hunter list; carried hunters are not retasked.
* **Setup**: `Scenario::setup` makes the `GameSetup` (its `scenario` carries the id, the
  difficulty and the whole file, so saves and replays play the same whatever becomes of
  it); `Game::new` places the forces from the file (`Scenario::apply`) and leaves out the
  computer players of passive enemies. The HUD strip lists the goals with their clocks,
  bars (the hold, metal) and the waves; the pause menu the briefing; the end panel PLAY
  AGAIN / SCENARIOS / MAIN MENU (the title menu: `result::home_page`). Records
  (`CampaignProgress::scenarios`: won per difficulty, best time:
  the fastest win, the longest endless siege) skip games with cheats.
  Shared preflight checks all sides, unit references and destinations before spawning;
  commander resolution retains duplicate-race side keys. Invalid goal fields, difficulty
  words and time keys are rejected. A requested Commander that cannot be placed aborts setup.
  The simulation checksum covers mission goals, per-area progress, waves, hunters,
  scripts, restrictions and goal history. Simulation revision 65 / network protocol 68
  separate the corrected behavior from older peers and saved-game resumes; record layout
  remains 46.
* **Balance** is checked with an ignored test that plays scenarios with a computer player in
  the player's place, or none, or a scripted run (`scenario::tests::autopilot`: `cargo test
  --release -p ta_game autopilot -- --ignored --nocapture`, `TA_SCENARIO=<id>`). One game is
  one seed and swings a lot: judge a change over many (`TA_TEST_SEED=n`, 7 by default; the
  release QA used 21 a scenario and difficulty). `TA_TEST_LOG=1`
  says what fired and killed by kind, what killed the Commander (its last attacker too: the
  killer is often gone by then) and what still stood on hold fire a minute in;
  `TA_TEST_WATCH=CORSHAD,CORINT` when each of the enemy's units of those kinds fell, and how
  often they fired each minute. `TA_PILOT_TO=x,z|x,z` sends the player's side to several
  points in turn (a scripted run: a radar post, then a mesa).
* **TA's targeting rules** shape them: anti-air units never fire at the ground on their own,
  ground units (the Commander's laser, the towers) never at aircraft, and `NoAutoFire` guns
  start on hold fire, which a computer player sets going, or a placement's `hold = true`
  (Iron Rain's Intimidators are their battery's, a second Core force nobody plays: set going
  with `hold`, on stores of their own, and `radar_guided`, they fire at what a radar post in the
  canyon sees of the Arm base, every eight seconds each, as its briefing says; the post falls
  and they see only what the Core's own units see). A wave's gunships go for whatever of the player's they
  meet first, the Commander too; a wave's bombers go for the nearest of the player's units
  their side sees (above). Bombers that bomb left the autopilot's win rates as they were (21
  seeds a scenario and difficulty, Last Stand 42): the Defenders and the player's other
  anti-air bring most Shadows down within a pass or two.

## Modding

* Any TA mod works as data: drop `.ufo/.hpi/.ccx/.gp3` or a folder into `mods/`; the VFS
  layers it over the base game in the enabled order (`mod.toml` for metadata, dependencies,
  load-after).
* **A mod's archive named like one of the install's replaces it** (`ta_vfs::mods::mount`,
  `replaced_archives`): copying a mod into TA's folder overwrote the original's archives of its
  archives' names, so with the mod on the install's archive of that name (in any case:
  `totala1.hpi`, `ccdata.ccx`, `btdata.ccx`, `rev31.gp3`...) is not mounted at all, and nothing of
  it the mod's lacks leaks through; the mod's own is mounted with the mod, over everything of the
  install's. Whatever its archive holds: an empty placeholder blanks the original's. TA: Enhanced
  ships its whole game as `rev31.gp3` with stubs of `totala1.hpi` and `ccdata.ccx` and an empty
  `btdata.ccx`: layered, the install's 125 other unit types (TA's navy, Core Contingency's, Battle
  Tactics') crept into its menus and the computer players' builds, their weapons missing. A mod
  may name archives it takes the place of beyond its own (`mod.toml` `replaces = ["btdata.ccx"]`):
  the installer writes the placeholders it finds beside the content there instead of copying
  them, and an author may name archives a player was told to remove. Mods TA Reborn knows by their
  catalogue id get what their installation removed whatever their manifest says (`mods::KNOWN`:
  TA: Enhanced's `btdata.ccx`, and the six post-release units and the free unit packs its readme
  has removed), so a copy installed before needs no reinstalling. A mod that does not read
  replaces nothing (no mod is mounted then, and the install is whole), and without mods the
  install is mounted as it always was (`Vfs::mount_game_dir`: the same data hash). Every VFS of the
  game's content is built by `mods::mount` (`mount_enabled` resolves the load order first): the
  game, the map editor's remount, the launcher's mod checks, mod details, skin previews, profile
  and maps scan, `ta-tools` (`--mod`, `validate-mod`), and the tests' `TA_TEST_MOD`; what reads
  the install alone (the launcher's banner pictures and interface sounds) mounts it whole.
* All gameplay derives from FBI/TDF/COB data; the AI chooses units by properties, so it
  plays new units without code changes.
* Maps made in the map editor are mods too: `%APPDATA%\TA Reborn\mods\<map name>\`
  with `mod.toml` and `maps\<name>.tnt/.ota`, enabled when saved. New IDs append a stable
  hash of the lowercased file stem to `map-<slug>`, so punctuation and non-Latin names
  that share a slug remain distinct. Existing editor maps keep their legacy IDs.
* **Folders of a mod's own** (`mod.toml` `[rename]`, `ta_vfs::Renames`): many mods came
  with a copy of TA's engine patched to read, say, `guiM` in place of `guis`. Mounting such
  a mod first hides what the layers beneath have in the folders it replaces, then mounts
  its files under TA's names. An archive of a mod that cannot be read (the empty
  placeholders some ship to blank out the original's) is skipped with a warning; named like
  one of the install's, it still replaces that one. A mod without a manifest (an archive
  dropped into a mods folder by hand, a folder of them, loose folders) has its renamed folders
  found from what it holds as the installer finds a package's (`mods::implicit_renames`,
  `package::detected_renames`): before, TA: Escalation dropped in that way played as the original
  game and Total Mayhem without its menus or weapons.
* **Mods in the original game's folder** (`ta_vfs::mods::game_folder_mods`): the patched
  engines' mods were installed into TA's own folder by their installers, their archives beside
  TA's. Mounted with the original game they played neither (TA: Escalation's models and scripts
  in place of TA's own units' with nothing of Escalation's own; Total Mayhem's units with TA's
  menus and no weapons). An archive there that is none of the original releases'
  (`install::ARCHIVES`) and uses folders of its own in place of TA's is a mod's; archives
  sharing such a folder are one mod's, and those TA Reborn knows by name (`KNOWN_ARCHIVES`: TA:
  Escalation's eight, Total Mayhem's two, under the catalogue's ids) are the mod's whatever they
  hold. `mods::mount` always leaves them out of the original game (`Mounted::game_folder_mods`).
  Unit packs and maps with TA's own folders stay, as TA's engine read them. The launcher's Mods
  page offers each one not installed (IN YOUR TOTAL ANNIHILATION FOLDER, ADD AS A MOD:
  `getmods::Source::GameFolder`): its archives are hard-linked into a work folder (copied where a
  link cannot be made, across drives), then published as any install is, the game's folder
  left as it is (`package::game_folder_plan`, `getmods::link_planned`); a catalogue mod keeps the
  catalogue's name, team and page, its version unknown.
* **Installing a downloaded mod** (`ta_vfs::package`, used by the launcher and by
  `ta-tools mod-install`): `Unpacker` unpacks the zip, rar or 7z with 7-Zip when installed,
  else Windows' own tar (bsdtar stops without a word inside some RARs, so an unpacked total
  under half the package's size is an error asking for 7-Zip); `plan` takes the folder
  holding the largest TA archive (found by its `HAPI` header, whatever the extension), the
  valid archives and TA folders beside it and the documents (into `docs/`), leaves out
  programs, settings, placeholders and extras elsewhere in the package (the placeholders beside
  the content are named in the manifest's `replaces`: they blanked the original's archives of
  their names), and finds the
  renamed folders: a folder whose name starts like one of TA's (`unit`, `unitpic`, `weap`,
  `gui`, `game`, `download`), mostly holds that folder's kind of file (`.fbi`, `.pcx`,
  `.tdf`, `.gui`), where the mod has none of TA's own; `install` lays it out as
  `mods/<id>/` with its `mod.toml`, replacing an earlier version.
* **Sides** come from the data (`setup::side_choices`): a mod's third race (Talon's TAL),
  or sides of its own (Total Battletech's Inner Sphere and Clans) are offered in skirmish
  and the lobby. A name several sides share keeps the first; the others get keys of their
  own (`ARM#2`, labelled with their Commander), which `resolve_side` turns back into the
  side and its Commander. The title screen names the mods the game runs with.
* **Testing a mod**: `ta-tools --mod <folder> data` loads its data over the game;
  `ta-tools soak --mod <folder>` (or the AI soak test, `TA_TEST_MOD=<folder>` and
  `TA_TEST_SIDES=TAL,CORE`) has computer players fight with it. Both play `ta_ai::soak`'s
  battle: `Battle::new` sets it up from a `Setup`, `tick` plays a tick, `finish` measures it into a
  `Report` (income, armies by tier, units built and those offered but never built, factories'
  idle time, shortages); a harness, whose wall-clock times and shares are measures, not state.
* **Automatic mod validation** (`ta_data::validation`, launcher `validation.rs` and
  `pages/mod_report.rs`; `ta-tools validate-mod` from the command line): installed and
  discovered mods are checked in a background queue, with persistent reports tied to their
  content, dependencies, base game and the checks' version. Files are decoded in parallel a
  chunk at a time and folded in path order (the same report on any core count). Each
  finding has an origin: the mod's, caused by it (in inherited content, only with the mod:
  `validation::compare` against a baseline of the same content without it, kept by its own
  fingerprint), or inherited (not counted). Fingerprints cover only the files the game reads,
  their digests kept between launches by size and times. Beyond formats and references the
  checks cover TDF structure with line numbers (`tdf::lint`), sounds (WAV codecs, sound
  categories, weapon sounds), duplicate and shadowed definitions, the production pages the
  game reads, packaging (files where the game never looks, nested archives, a wrapping
  folder) and scripts' Query functions. The report groups findings by what they concern
  behind filters with counts and a search. Static findings drive installed badges; curated
  gameplay reviews remain separate. See [MOD_VALIDATION.md](MOD_VALIDATION.md).

## Conquest (`apps/ta_game/src/conquest.rs`, `conquest_ui/`)

* A galaxy of up to 10, 16 or 24 systems (at least four available maps), each a skirmish
  map, laid on a jittered grid from the conquest's seed: our home at the left end of the
  middle row, the enemy capital at the right. Lanes are a minimum spanning tree plus short
  links to near neighbours that cross no other lane. Threat (1 to 3) grows with the jumps
  from home; with the level (Relaxed, Standard, Hard) it sets the enemy's computer players
  (the capital fields two when its map supports three players). Generation reserves a
  suitable capital map before assigning the other systems, if one is available.
* Every system but home and the capital brings a `Reward` to whoever holds it, dealt from the
  seed (`rewards_for`: each kind in turn, shuffled): mines and reactors add to the supply,
  a tank plant or an airfield sends a fresh unit to each battle (`reinforcements`, at most
  four: Stumpy or Raider, Brawler or Rapier), a war college gives the Commander half a point
  of experience after each victory, a sensor array charts two jumps out, a supply depot adds
  a veteran berth (twelve at most). `charted` says which systems are known: ours and their
  neighbours (two jumps with a sensor array), all once the war is won; the rest show only as
  uncharted worlds (the capital keeps its name).
* Each promotion of the Commander (its rank rising to veteran, hardened, elite: `best_rank`,
  kept though a defeat halves its experience) earns a `Perk`, chosen from three offered
  (`perk_offer`, drawn from the seed and the choice's number, never one already taken) and kept
  for the war: Combat Engineer (it builds and repairs half as fast again), Reinforced Armour
  (30% less damage), Marksman (its weapons a quarter harder), Field Instructor (our units' kill
  experience half as much again), Capacitors (its D-gun at half the energy), Quartermaster (a
  quarter more supply). `ConquestStart::perks` names them; `Game::new` gives all but the
  quartermaster's to the simulation (`battle_perks`, `Sim::set_perks`), whose `perks` module
  applies them for that player only, where each changes the rules (build power, damage dealt
  and taken, kill experience, `Sim::shot_energy`). The choice opens after the battle's report
  (or later, from the empire's panel), under the campaign's lock (`choose_perk_at`).
* After a victory (not on Relaxed, nor before the third battle) the enemy may strike back
  (`strike_back`, drawn from the seed and the battle: 40% on Standard, 65% on Hard) at a
  system of ours beside one of theirs, never home: a `Counter` from the strongest enemy
  neighbour, landing `COUNTER_DUE` (2) battles later. It is beaten off by a battle there
  (`defendable`; `setup` makes it a defence, `ConquestStart::defence`, against the attackers'
  strength), broken up by taking the system it comes from, or else it takes the system
  (`fallen`); a lost defence loses it at once. One at a time; the report of the battle that
  began, broke up or ended one says so (`threat`, `broken`, `fell`).
* An enemy system next to one of ours can be attacked: `Conquest::setup` makes the battle's
  `GameSetup` with a `ConquestStart` (bonus metal and energy for the systems held, the
  Commander's experience, the selected veterans up to the slots and the systems'
  reinforcements), or returns `None` when the
  target is invalid or its map no longer has two starts. The page explains unavailable
  battlefields and disables ATTACK. `Game::new` applies it while making the game
  (`deploy_veterans` rings them around the Commander on passable, unoccupied ground,
  `Sim::set_experience`). Each veteran searches independently, and undeployable or unknown
  units are retained for the reserve. Deployment and this retained list are reconstructed
  deterministically for saved games and replays.
* Deployment defaults to the strongest veterans. The Veterans tab can choose a custom
  group or send only the Commander; choices are persisted against the exact displayed
  campaign under the same transaction lock as results. Stale or failed writes preserve
  the visible army and offer Retry/Reload; a pending failed selection blocks ATTACK.
  A battle's recorded starting veterans determine casualties even if the menu selection
  changes while that battle is saved. A completed battle resets selection to automatic.
* When the battle ends, `result_of` lists our ranked mobile units still standing; the
  saved conquest (`conquest.toml` in the active player's data folder) takes the result if
  its seed, battle number and attackable target still match. Won, the system is ours (the
  capital ends the conquest), and survivors join the reserve that stayed home; lost, the
  veterans actually deployed are gone and the Commander keeps half its experience. Units
  that could not deploy stay in reserve and are excluded from casualties. Leaving a battle
  unfinished changes nothing. Each report keeps its details (`ReportDetails`: who came home,
  who was newly ranked, who fell, the Commander's experience before and after) for the
  journal's latest 12 battles; older entries keep only their counts, and validation checks
  the details against the counts: all are counted, the most experienced named (`LISTED`, as
  many as may stay on and be sent; an army of sixty home was refused, and its victory lost). A
  battle taken up from a save older than its conquest (`Standing`: decided there since, or the
  conquest given up) says so as play begins and on its result: it changes nothing there.
* Persistence distinguishes a missing save from an unreadable one. `load_at` accepts only
  an ordinary file of at most 1 MiB and validates topology, indices, finite positions,
  ownership/progress consistency and experience before the UI or game uses them. Format 2
  added rewards and counter-attacks (format 1 saves are dealt their rewards when read).
  Progress holds when every victory took a system or beat off a counter-attack and every
  system lost fell to one (`wins == held - 1 + fallen + defended`); the journal is replayed
  battle by battle (what it says of each system's owner must hold from one battle to the
  next and agree with the galaxy now), and a counter-attack must come from an enemy
  neighbour of one of ours, not home, due within `COUNTER_DUE` battles. Records before
  version 42 laid out `ConquestStart` without reinforcements or defence: `setup::LegacySetup`
  reads them, and writes them again in their own layout. An invalid
  save is retained and shown with Retry/explicit abandonment; it is not silently replaced.
  Creation, result read/merge/write and abandonment share a `SettingsTransaction` file lock.
  Creation refuses any existing save; results reload after locking, and stale/duplicate
  outcomes or retries after abandonment do nothing. Writes are validated and atomic.
  Ordinary abandonment compares the displayed campaign with the current save before deleting
  it; the unreadable-save recovery path also rechecks under the lock and refuses deletion
  once the save is readable again. A failed create/delete keeps the visible page state and
  reports the error. Pending results retain their original player path and frozen outcome.
* The pages (`conquest_ui/`): `setup` chooses a new conquest (side, level, size, and a
  preview of the galaxy its seed makes); `galaxy` paints the map; `panels` the side panel (the
  empire's tabs, or a system); `briefing` the battle's briefing; `report` the debrief after a
  battle and the campaign's end.
* The galaxy map is painted with egui shapes: deep space with nebulae and twinkling stars;
  each side's territory (the systems' cells, circles clipped by the bisectors with their
  neighbours, `territories`), the front line where ours meets theirs; lanes (ours solid, the
  front's in flowing amber dashes, the enemy's dashed); worlds in their planet's colour
  (`planet.rs`, Earth and asteroids among them), ringed in the owner's, the capital crowned,
  home marked, the threat in pips; names placed clear of each other, the rings and the lanes
  (`place_labels`). Systems are buttons with names for screen readers; the arrow keys move
  between neighbours, Enter briefs, a double click too; a card follows the pointer. The route
  to the capital can be shown, and a captured system rings out when the galaxy comes back.
* The side panel shows the empire (the campaign's progress and route, its veterans and the
  journal of the latest 128 battles, each with its report) or a system (its battlefield,
  tags, the enemy's strength, your force and supply, the battles fought there), closing with
  its cross; ATTACK and VETERANS stay in a bar under it however it scrolls. ATTACK opens the
  briefing: the battlefield with each side's start marked and numbered, the objective, the
  enemy, your force; LAUNCH BATTLE (Enter) or BACK. After the battle the debrief tallies who
  came home, who was newly ranked and who fell (with their portraits), what it meant for the
  Commander and the campaign; taking the capital ends in the campaign's own page (its record,
  the veterans, a new conquest). In battle a strip under the top bar (`hud/conquest.rs`)
  shows the system at stake, the enemy, the goals and the veterans standing; the result
  screen says whether the system was taken or held.
* Old campaigns keep their totals and begin a journal with the next result. The completed
  campaign can still be reviewed. Compact layouts put the map in a scroll area and the
  details in a sheet over it rather than reducing the selected text scale; Conquest uses the
  requested interface scale without the legacy menu fit cap, and ordinary wide layouts keep
  the side panel. The floating main-menu profile card shows on the title screen alone
  (`app::shows_identity_card`): over the other pages it lay on their way back (Conquest's MAIN
  MENU and battle reports, the other pages' BACK) and took its clicks. Reduced-motion mode freezes decorative animation, and normal
  animation requests are limited to a 33 ms cadence.
  `--open conquest-demo|conquest-target|conquest-briefing|conquest-defence|conquest-perks|conquest-report|conquest-won|conquest-battle|conquest-victory|conquest-defeat`
  capture a conquest some battles in (its counter-attack under way, its tank plants and
  airfields taken first, its Commander's perks chosen), its briefings, a promotion's choice, a
  debrief, the campaign won, a battle and its result (never saved; `TA_CONQUEST_DEFEND=1` makes
  the battle its defence).

## Interface languages (`ta_ui::i18n`)

* English text is the key: `t("SKIRMISH")` looks it up in the loaded language and falls
  back to the English, so untranslated text still reads. Languages are TOML files
  (`[language] name`, `[strings] "English" = "Translation"`) in `lang/` beside the
  programs, in the settings folder's `lang/` (players' own) and, in debug builds, the
  repository's `lang/`; `gameplay.language` picks one (launcher and in-game options; the
  in-game switch applies at once). `TA_LANG` overrides it; `pseudo` brackets and accents
  whatever passes through `t`, so plain text on screen is text that isn't translatable yet.
* The shared widgets translate their labels themselves (buttons, panels, sections,
  settings, switches, segmented choices, captions, tags, menu entries), which covers most
  of the interface; other text calls `t`, text with values `tf` (`{name}` placeholders),
  and constants (tips, lessons, overlay names) are marked with the no-op `n(..)`.
* `ta-tools notices <file>` writes the third-party notices from `cargo metadata`: the
  libraries compiled into the game and the launcher (normal dependencies from both, for a
  target triple, `--target`, default Windows; procedural macros and build tools left out,
  as their code never reaches the programs), each with its licence and source, and every
  licence text once with the libraries it covers: the files at a package's root
  (LICENSE*, COPYING*, NOTICE*...) and licence-named ones below it (vendored C code, the
  fonts egui embeds). A library without a licence file gets the standard text of the
  licence it is used under (MIT when offered) from `installer/licenses`; a GPL text is left
  out where the library also offers a permissive licence; MPL-2.0 libraries are listed
  with where their source is. The build scripts put it beside the programs.
* `ta-tools i18n lang` scans the game, launcher and `ta_ui` sources for strings whose
  innermost call translates them (looking through tuples, arrays, blocks and `Some`),
  writes `lang/template.toml` grouped by source file, and adds new strings to each
  language (translations kept, unused ones listed at the end).
* Also collected: the built-in scenarios' `title`, `tagline` and `briefing`
  (`apps/ta_game/scenarios/*.toml`, shown through `t`; players' own scenarios stay as
  written), the strings given to `message` (the map editor's translate themselves), and what
  the installers say (below).
* The game's data (units' names and descriptions, weapons' names, features' descriptions,
  sides' names, campaigns' titles, missions' names and briefings) stays in English. The
  interface shows it through `ta_ui::i18n::td`, which takes each text from the first of three
  that has it: a mod in play (`lang/<code>.toml` of its own, `ta_data::lang`, docs/MODDING.md,
  "Translations"); the interface's languages, for the original's plain words
  (`ta_data::game_words`: what a thing is, a "Metal Extractor", an "Infantry Kbot", a "Rock";
  names that are names, Peewee and Big Bertha, are in no list and stay as they are); and the
  player's own copy of the game, whose files have German, French, Spanish and Italian beside the
  English (`ta_data::lang::own`: `GermanName`, `frenchmissionname`; read once a language, as the
  game mounts its data: `set_game_words`). A briefing no mod translates is told whole as the copy
  has it (`camps/briefs-german/...`, `mission::briefing_in`), unless a mod brought another
  briefing of that name. It is a catalogue apart from `t`'s, so a mod's file never changes the
  interface's words. It holds the mods in play's
  translations into the language in use (`set_data_sources`, their folders in load order, a
  later mod's word winning; the game sets them as it mounts the mods, `InPlay::translate`), read
  again with each change of language; `data_generation` counts the changes for what keeps
  translated text (the campaign pages' briefings, the pause menu's). Only display code calls
  it: the simulation, the computer players, the network, saved games and replays read the
  English (ta_sim and ta_ai do not depend on ta_ui), and a mod's `lang/` is in no digest.
  `crates/ta_ai/tests/translations.rs` plays a battle in German with a mod translating every
  text and holds its checksums to the English battle's. The launcher reads a mod's own name and
  description the same way, from its folder (`mod_words.rs`).
* Longer words: menu entries shrink their title and line, then cut them short
  (`widgets::fitted_galley`). The classic interface letters with TA's own bitmap fonts what
  they have every letter of; other text (Cyrillic, Chinese...) is drawn in the interface's
  font at their size (`TaFont::covers`), and TA's own button words ("Options Menu") are
  translated where the template has them.
* The interface's typeface (`theme::ui_face`) is Sofia Sans (SIL Open Font License 1.1,
  `crates/ta_ui/fonts/`), compiled in, the same on every system. Five cuts of it, one for each of
  `theme::Weight`: Semi Condensed for sentences (`Regular`) and values (`Value`), Extra Condensed for
  captions (`Label`), names and buttons (`Strong`) and titles (`Display`). `tools/fonts/sofia_sans.py`
  makes them from Google Fonts' files: each one weight; its letters larger than their em, in lines of
  1.2 em; its capitals set apart as on a machine's plates, in the `kern` feature, so that whatever
  letters or measures a word has it (`RichText::extra_letter_spacing` is not used for it); the figures
  of values and labels all as wide as each other. Sofia Sans draws Cyrillic in its Bulgarian forms by
  default and keeps the Russian ones behind its Russian `locl`, which egui's shaping (no language) never
  asks for: those 30 characters are mapped to their Russian forms (`fonts/README.md` says what else and
  why). The third-party notices carry its licence (`ta-tools notices`). Photo captions take the same
  faces (`ui_face`), and the credits' signs and the words over a battle's result are cut out of
  them (`mint/armour.rs`).
* Chinese, Japanese and Korean (`theme::cjk_faces`): Sofia Sans has none of them, so the
  system's own faces follow it in every family, read at runtime (Windows: Microsoft YaHei UI,
  Microsoft JhengHei UI, Yu Gothic UI, Malgun Gothic, regular and bold; elsewhere Noto Sans
  CJK), never shipped: the interface language's first (its bold in the strong and display
  families), so the characters Chinese and Japanese share take its shapes, then Chinese and
  Korean for names and chat in them. Font files are read once and shared (`font_file`); a
  face is only used when its table directory reads (`has_face`: egui panics on fonts it
  cannot parse). A change of language puts the fonts in again at the next frame
  (`follow_language`, on `i18n::generation`). Their text is set solid
  (`i18n::tracking` zeroes the capitals' letter spacing).
* Shipped: the twenty-five of `ta_data::lang::LANGUAGES` (a file in `lang/` for each and none
  besides, held by a test), machine translations of every string (made one language per agent
  from chunks of the template, each keeping a glossary, checked for placeholders and fitted to
  the buttons' widths; `tools/i18n`: the brief, the glossaries, and the scripts that split the
  template, gather new strings and merge translations; its README says what a new language
  takes). Not there: Arabic and Hebrew (egui lays text out from left to right alone),
  Vietnamese and Thai (Sofia Sans has not all their letters).
  `TA_I18N_MISSING=1` logs each text shown without a translation in the language in use
  (what the template lacks shows up there, names from the game's data among it).
  Translated text put in capitals goes through `i18n::upper` (Turkish i is İ, Greek capitals
  bear no accents), whole numbers through `grouped` (1,250 in English, 1.250 in German, 1 250 in
  Czech); `decimal_comma` says which languages write a comma before the decimals.
* The first start (launcher's or game's) sets the language to the computer's
  (`hardware::system_language`: Windows' display language, `LC_ALL`/`LANG` elsewhere) when
  `i18n::closest` finds a translation: the same tag, else the same language (every Norwegian the
  Bokmål, Portugal's Portuguese Brazil's); Chinese by script (Taiwan's, Hong Kong's and Macao's
  traditional).
* The installers' words are in `installer/texts.toml`, in English, with what the setup fills in
  (`{folder}` is NSIS's `$INSTDIR`, say). `ta-tools i18n lang` puts them in the template among the
  interface's strings, and from their translations writes `installer/texts.nsh` (an NSIS
  `LangString` a text and language, in step with NSIS's own pages in that language) and the
  comments of the Linux desktop entry (`apps/ta_tools/src/i18n/setup.rs`). Both are kept in the
  repository, so packaging needs no tool of ours, and a test holds them to `lang/`. Each button's
  and choice's key (`&`) is picked there, apart from the others' on the page and from NSIS's own
  buttons'. The setup speaks Windows' display language (`PickLanguage` in
  `installer/ta_reborn.nsi`: NSIS alone would take whichever Chinese comes last for every other
  Chinese), and English where it has none of it.

## Launcher (`apps/ta_launcher`)

Sounds (`sounds.rs`): the install's archives are mounted on a thread of their own, then an
`AudioEngine` plays TA's interface sounds (`UiSounds`, `gamedata/allsound.tdf`) for what
the shared widgets ask (`ta_ui::sound`, enabled while `Audio::launcher_sounds` is on);
events are played after the current frame's widgets and audio settings, so clicks and mute
take effect immediately. Captures stay silent. The same engine plays the launcher's music
(`Audio::launcher_music`, at `launcher_music_volume` of the music volume): TA's calmer tracks
(`playlist`: the briefing's drone, 17, and the building music, 11 to 16, shuffled, four
seconds' fades and gaps; the player's own music as the settings have it) on the briefing
mood. `MusicFade` eases its level (1.6 s the whole way) toward its share, or to nothing
while the game runs, the launcher is minimised or nobody has been at the computer for ten
minutes, the playlist asked for as it comes back and stopped once silent. The engine sleeps
while it has nothing to play (`AudioEngine::suspend`: the device paused, its thread waiting),
twenty seconds after the last sound or touch: a device held open keeps Windows from sleeping.
(Minimised, or covered where the system says so, only `LauncherApp::logic` runs, and egui's
clock and events stay those of the last frame drawn: what goes on there needs a clock of its
own, as `Sounds` has.) The header's music control (`music_control.rs`, beside the
profile; in the compact header beside the title): the note turns it on and off (lit, three bars
dancing under it while a track plays; dim and struck through when off), the arrow opens a
panel with the track playing, the volume and NEXT TRACK. `--show music` shows it as if a
track played, its panel open. Motion: pages slide in (`page_since`), the
lamps of the page shown come on one after another in the rail, notices sliding in, and the
deployment on PLAY (`paint_launch`, while the game starts: 1.8 s at the least, then until its
window is in front of the launcher's, which goes down to the taskbar or closes behind it).

* **Navigation**: one ordered list of pages (`app::PAGES`: Play; Mods, Maps, Skins; Profile;
  Settings, Benchmark, About) drives the rail, its groups (a seam between them), Ctrl+1 to
  Ctrl+8 (read even while a search box has the keyboard) and the F1 list. A rail item's
  badge says what needs attention, its tooltip why (`nav_badge`): the game not found or the last
  one gone wrong, a mod that is on with errors, else the updates waiting, the benchmark running.
  In a small window (`compact_layout`) a narrow rail of icons (`nav_compact`,
  `ta_ui::widgets::nav_icon_item`: lamps and badges kept, names and keys in tooltips) replaces it,
  the compact header names the page and carries PLAY beside the profile. The logo (its flat cut,
  `ta_ui::logo::flat`; the emblem and TA REBORN in the compact header) is the website's link: under the pointer or with the keys
  green light comes up behind it and TA-REBORN.COM ↗ stands under it; a click or Enter opens https://ta-reborn.com/
  (`app::WEBSITE_URL`) through `Action::OpenUrl`, as every link opens (`website_link`). The
  project's GitHub page is on About (SOURCE ON GITHUB). Quick start leads a commander yet to finish
  a battle to the tutorial; the recent saves preselect the newest that can still be continued, and
  one that cannot says why in words.
* **The game running** (`LauncherApp::game_running`): its own child (`launch.rs`), or a game it
  did not start, seen by the lock the game holds for as long as it runs (`ta_config::running`:
  `game.lock` in the folder of the launcher's settings, `TA_PROFILE_ROOT`), looked at once a
  second: one running when the launcher was opened, or its own game started again with a
  battle's mods (that game leaves `game.restart` for the launcher, which follows the new one,
  given a few seconds to take the lock). While any runs, mods are not installed, updated or
  removed, maps not imported, profiles not changed, no other game or benchmark started and no
  update run; when a game it follows ends, the launcher does what it does when its own ends
  (`game_ended`): the settings and the mods read again, the player's battles looked at, and what
  went wrong told on the Play page, whichever page was open. A start the launcher refuses itself
  (`Refusal`) is told there until what stood in the way is put right. Mods changed for a battle
  (USE ITS MODS, here or in the game) are offered back in a notice that stays until it is answered.
* **Maps in relief** (`relief.rs`): the sand table in the launcher, whose own interface is drawn by
  OpenGL. A worker draws it on a graphics device of its own (`ta_render::table_studio`), opened when
  the first is wanted, let go twenty seconds after the last, and as a game starts. A page asks each
  frame for its picture as it would have it (`Reliefs::show`) and draws the last one made: a slow
  card makes fewer of them, never late ones. One moving by itself has thirty pictures a second at
  the most and a quarter of the card's time (`rate`), and they stop with the launcher's ambient
  clock. A driver that takes the launcher down with it is found out at the next start (`Latch`) and
  not asked again; then, and with `TA_SAND_TABLE_OFF=1`, the pages have their flat pictures.
  `stills.rs` has the same worker draw each battlefield once, for the cards, and keeps it on disk.
* **The Play page** (`pages/play.rs`): its banner is a battle of the player's own game, and so is the
  picture of each way into the game (`pages/battle_pictures.rs`). TA's units may not come with TA
  Reborn, so the pictures are taken on the player's computer (`scenes.rs`): the game is started for
  them unseen (`--launcher-pictures`, the game's `app/launcher_pictures.rs`: no window shown, no
  sound, no mods), plays a staged scene for each to its moment
  (`apps/ta_game/launcher_pictures/*.toml`, a `[picture]` in `--demo stage`'s format) and photographs
  it in every look asked for. It is started when nothing else has gone on for some seconds, and ended
  as soon as anything does, PLAY above all; what it has made by then stays. A look is a set of
  pictures, named for all that shows in them (`ta_config::pictures`: the experience, the skins and
  which edition of their files, colour-blind mode, and `VERSION`, to be raised with the scenes). Both
  experiences' are taken in one go, so that the switch goes over from one to the other at once; a
  mixture has its own where a picture would show it. A set that came to nothing twice is given up
  until the next version, or until BATTLE PICTURES (Settings, LAUNCHER) is switched off and on.
  Without them the banner is a land in relief (`pages/land.rs`), the map of the last battle or of the
  day (`hero::map_of_the_day`, TA Reborn's own maps only), the last start's picture kept so that it is
  there at once, and the ways into the game are posters (`pages/posters.rs`;
  `apps/ta_launcher/posters/*.jpg`, baked from TA Reborn's own maps and space scenes by
  `tools/launcher/posters.py`). PLAY goes over to the land in any case, brings the night down on it
  and sends the armies' light out of their columns until the game's window is there; and back from a
  battle it is that battle's land, under its words (`pages/debrief.rs`, from the commander's service
  record). YOUR BATTLES is a wall of battlefields (`pages/reels.rs`), each there once: its saved game
  and its replay are told to be one battle's by the match their trailers name
  (`ta_ui::profiles::match_of`).
* **The Experience's switch** stands over PLAY (`pages/experience.rs`), and the banner shows what is
  chosen, whatever the mixture: its battle in that look or, where it is a land, that
  (`relief::Way`): from straight above with TA's camera, flat where TA's worlds are chosen too, by
  day in TA's light; it climbs there and comes down again in a second and a half. CUSTOM opens a
  dialog with both sides of every part and the same land over them.
  It remembers the settings as it opened, so that a part turned there and back is as the player had
  it. Where everything of the page stands is worked out before any of it is drawn
  (`pages/ready_plan.rs`): in a low window the switch gives way only to a battle that waits for the
  player, never to a suggestion.
* **A page left alone** draws next to nothing: `app/rest.rs` holds every page to it, for something
  that asks for the next frame each time it is drawn costs a core for as long as the window is open.
* **One launcher at a time** (`instance.rs`, Windows: a named event): a second calls the first to
  the front and goes, leaving it what it was started for (`instance::Request`: `--mod`, `--go`).
  One that closes with work in hand hides its window at once and ends that work, and says so with
  a second event: a launcher started meanwhile waits and takes its place.
* **No copy of the game found** (`pages/start.rs`): the page is the world from orbit by night
  (`orbit.rs`, a worker with a graphics device of its own drawing the loading screen's world,
  `ta_render::orbit_studio`; the two pictures that ship, `posters/orbit.jpg` and `night.jpg`,
  until its first one is there and where the card has none), with the shops, IT IS ON THIS
  COMPUTER, and the folder dropped anywhere on the window. The game is looked for all the while
  (`detect::Seeker`: every four seconds at first, less often later, at once as the window comes back
  to the front; a copy still being installed counts once it is whole). Found, the sun comes up and
  the page's frame draws in to the Play page's banner; any key ends that, and starts nothing. The
  first commander is made after it, not before.
* **The Play page's banner** says how things stand (`play::Standing`) and has the ways into a
  battle that fit it; from it hangs a strip (`pages/strip.rs`) with one thing at a time, what
  matters most first: what else there is to do after a game went wrong, the first start's settings,
  what is new. Both take fewer lines on a low page: PLAY, and but for a crash the posters, are on
  the first screen at every size and INTERFACE SCALE the window allows (tests hold it to that).
  The maps it shows are `fields::Field`s, a map and the mods a battle on it was fought with: a
  mod's archives are opened for one map at a time and let go at once, as one held open would keep
  the mod from being updated.
* **The Benchmark page** (`pages/benchmark.rs`; what a run measures is **Benchmark** below) has five
  tabs. SCORE is the plate (`pages/score.rs`): the class a medal, the four scales, the road from
  class to class, over the pictures the run took; a run just ended arrives on it once, its scenes
  lighting up and BEST YET stamped on (the climb itself was the game's to show). WHAT IT CAN DO
  (`benchmark/ability.rs`) sets the battle's size against the frame rate, with the graphics levels
  at three screen sizes and the recommendation; THE RUN (`run.rs`) the run in time and each scene's
  figures; HARDWARE (`hardware.rs`) this computer, the scores with their reasons, and the stress
  test; ALL RUNS (`runs.rs`) the run on show and what has come of it since the one before, what all of
  them came to as columns of lamps, the run set against another, and the list. `sheet.rs` lays the
  four out in cells divided by steel, and has the last of them fill the page. SHARE SCORE draws a card of 1600 by 900 (`pages/score/share.rs`)
  without a graphics card (`raster.rs`: egui's own shapes laid out in a context of its own), so that
  it is the same from every window. **The About page** opens on the great logo as it hangs in its
  yard, the nanolathe building its last letter over and over (`pages/yard.rs`): layers rendered by
  `tools/launcher/yard.py`, the wall and the logo and what each light adds to them. Its plaques of
  DEVELOPMENT and QUALITY ASSURANCE open the models' timeline (`pages/shifts.rs`): their times are
  `ta_ui::credits::SHIFTS`, whose newest of each role is the one the credits name, the releases
  beside them the changelog's (`news::releases`).
* **The box for everything** (`pages/finder.rs`; what it finds `pages/finder/found.rs`, how near a
  name comes `matching.rs`): Ctrl+K, Ctrl+F on pages without a search of their own, or the plate in
  the header. It is searched at a key press, not each frame; what can be done with a thing is what
  its own menu in its library has. One dialog, its search in the header's place and under it what was
  found beside the picture of the one chosen.
* **What is new** (`news.rs` reads the changelog that ships with the game, `app/whats_new.rs` shows a
  release's section, after an update and before one alike): its summary under a picture of the
  release's (`posters::release_picture`, the same for a version every time), then its parts, one at
  a time behind a switch with their counts, the first words of each entry strong. Lines are as long
  as they are read well, and in a wide window the picture stands beside them.
* **The button on the taskbar** (Windows): `taskbar.rs` fills it with what the player set going and
  waits for, red once something came to nothing until they look, and calls them once when it is
  done behind another window; `jump_list.rs` puts the ways back into a battle into its menu, each
  the launcher with `--go continue|rematch|map-of-the-day`.
* **An update on offer** is asked about again as the start asks (`UpdateState::asks_again_in`,
  `take_update_again`), and before another try at one that failed: the next version takes its
  place, one taken back is offered no more.
* **Launcher interaction polish**: static labels cannot be selected; text fields keep
  normal editing and selection. Footer
  save indicators are vector marks centred on their first text line. Original
  contextual pointers in worn cream and steel (`cursor.rs`) follow egui hit testing, UI scale, cursor size and
  contrast preferences; they only replace the native pointer inside the focused window.
  Interface settings can disable them to retain the operating system's accessibility
  pointer. `TA_CURSOR_PREVIEW=1` displays an artwork sheet for visual QA. Dossier geometry
  remains stable across loading, tabs and achievement filters; identity/navigation stay
  visible while tab contents scroll. Maps replace placeholder OTA titles using campaign
  metadata or the filename, and select an available playable map by default.
* **A library's head** (`library/head.rs`): one part for Maps, Mods and Skins, in one row where
  the page has the width and in two where it has not: the page's name or its tabs, the search, the
  filters behind one button, the order, the view, the one thing done to the collection most, and
  the rest behind three dots. What gives way in a narrower page or a longer language is worked out
  in one place (`plan`). From the search the keys go on to the first item, from an item to its
  details and back (`library::{needs, leads_on, gone_on, goes_back}`).
* **What is under way** (`pages/tray.rs`): one chip in the footer, with the whole queue's share,
  and the tray it opens: mods coming in, files dropped on the window, imports, the check of the
  mods, the launcher's own update, each with its picture built from the ground up as it comes
  (`pages/lathe.rs`). `getmods::share` is the one way of telling how far a mod's install is.
* **The mod library** (the Mods page: `mod_library.rs` holds its items, filters, order
  and the background work out of what a mod changes, `pages/mods.rs` the library and the
  details, `pages/mod_order.rs` the load order, `pages/loadouts.rs` the mod sets over it; the
  shared grid, cards and pictures are `library.rs`'s). The load order is a rack (`pages/mod_rack.rs`: how
  its screen is shared, and its steel): the game's own plate at its head, a drawer under it for each mod
  that is on, as high as there is room for (`Rack`), and bays as the library's for those that are off. A
  drawer says with whom it shares files and who wins (`shares.rs`); what it says while one is dragged is
  how it would be, were it let go there. A mod stands in a bay of a hangar
  (`pages/mod_wall.rs`, `pages/bay.rs`): the hangar is TA Reborn's own art in three parts laid over
  one another (`bay/*.jpg`, `tools/launcher/hangar.py`), so that a mod turned on has its lights
  come up. Where a mod brings no picture its own units stand there (`mod_faces.rs`,
  `ta_render::preview::parade`), drawn once by a worker with a graphics device of its own and kept
  on disk; its archives are open only while they are read, never while it is being replaced. The
  catalogue's mods and those installed are one list. A mod's changes are counted by mounting it
  alone and looking each of its files up in the game as it would load before it and after it.
  After installs, removals and games `ModValidation::sync_changed` checks only the mods that
  changed and those needing them, however indirectly; F5 checks
  them all, reading every file again.
  Mods can be hidden from the library (`ta_config::Mods::hidden`, ids in lower case, in each
  profile's settings as the maps' favourites are): HIDE FROM LIBRARY in a mod's menu or its
  details. A hidden mod leaves the library's lists and counts (the LIBRARY tab, "n of m mods",
  UPDATE ALL and the rail's update badge) and nothing else: one installed stays installed, and
  one that is on still loads, the load order listing it with a HIDDEN tag (the rail's red
  badge for a mod on with errors still counts it). The toolbar's HIDDEN · n switch (there
  once anything is hidden) lists only the hidden mods, searched and filtered as the library
  is, each card with its ribbon and UNHIDE over its picture, UNHIDE ALL beside the switch;
  leaving it chooses again what was chosen before. The game asking for a hidden mod
  (`--mod`, MANAGE SOURCE IN MODS) opens it there (`show_mod_details`).
  Turning mods on and off goes through `ModList::turn_on` (the installed mods a mod needs,
  those it needs installed nowhere, the mods on it cannot be on with, a newer TA Reborn it
  wants) and `ModList::dependents_on` (the mods on that need one, however indirectly, turned off
  with it); `modlist::Places` keeps where each mod turned off stood, so turned on again it goes
  back there. Mod sets are load orders kept by name in the settings (`ta_config::Mods::sets`).
  A file dropped on the window is told by what it holds on a thread of its own
  (`app/events.rs`, `dropped_kind`: a TA archive opened, a package's listing read with
  `Unpacker::list`, and where it holds only TA archives, unpacked and those opened): maps alone go
  to the Maps page's import, anything else is installed as a mod. An update the launcher installs
  keeps the version it replaced (`ta_vfs::package::install_keeping_previous`, `.<id>.previous`,
  hidden from discovery) until the mod's next update or its removal, for ROLL BACK
  (`package::roll_back`; the version left goes to the Recycle Bin, named as a mod's folder);
  `package::recover` lets go of one whose mod is no longer installed.
* **Context menus** (`library/menu.rs`): a right-click on a card or a list's row of the Mods,
  Maps or Skins library (or the load order's rows) chooses it and opens a plate of what the
  page offers for it, built afresh each frame from what it is now: a vector mark, the action
  in capitals, the page's key for it, and for what cannot be done now the reason under its
  name (what can never apply to it, removal of a built-in skin say, is left out). The plate is
  dark glass in a small steel frame: the item's name and what it is head it; the hovered or focused
  entry has green light behind it (red for removal).
  While open it is egui's top modal layer: the page under it takes no clicks (a click outside
  only closes it) and no keys; Escape, a click outside or the wheel over the page close it.
  Shift+F10 opens it on the card with the keys, its first entry focused; the Menu key comes as
  Shift+F10 (`menu_key` reads VK_APPS as the frame begins: egui has no key for it); Up, Down,
  Tab, Home and End go from entry to entry that can be chosen (egui's own moves of the keys
  held back), Enter chooses, and the keys come back to the card. A right-click outside an open
  menu closes it and, in the next frame, opens the menu of the card or row it was on
  (`hop_id`), as a right-click elsewhere does in Windows; each opening is a popup of its own
  (`Opened::serial`). `--film` steps can right-click (`button = "secondary"`) and press keys
  (`do = "key"`).
* **Community mods** (`catalogue.rs`, `moddb.rs`, `getmods.rs`, `pages/getmods.rs`: a
  catalogue mod's controls and pictures in the library's details): cards credit their creators and show compatibility
  evidence for the tested release, when available. A preferred project page is separate
  from the release provider: `Entry.page()` opens the project, while `source_page()`,
  `source_name()` and `moddb()` retain download resolution and attribution. Total Mayhem
  links [its project site](https://mayhem.tauniverse.com/totalm.htm) while keeping the
  verified 11.3.0 ModDB download and a separate ModDB reference link.
  GET resolves the provider's file, downloads on demand, checks pinned size and digest,
  and safely unpacks/plans/installs it (`ta_vfs::package`). "INSTALL FROM FILE…" applies the
  same verification to local copies of pinned releases. Final Frontier remains a
  verified manual-only import. Each install has a private workspace; publication follows
  successful validation, with the previous install retained on failure.
  [Escalation's official downloads page](https://taesc.tauniverse.com/?p=downloads) is its
  preferred source. Gold 10.2.0 (8 August 2026) is pinned to the supplied official archive's
  exact size and SHA-256 and imported manually through the same checked pipeline. The
  website challenges automated requests, so no obsolete ModDB download is offered.
  Compatibility is `Fit::Plays`: AI factory classification and mod tech-level tags
  allow armies to develop, every unit is painted (only the textures models name, in up to
  two arrays) and every explosion drawn (HD art decoded a frame at a time and drawn
  reduced). What is left is the mod's own: a few wreck models and four weapons it never
  ships. It is the catalogue's spotlight, first in its order, ahead of Total Mayhem. Unpinned `Fit::Unverified` entries still support safe local imports; their
  manifests use the explicit `unverified` version rather than guessing from filenames.
  Every catalogue card displays version, release date and archive size, with explicit
  unknown values when the publisher has not supplied them. Published metadata is separate
  from verified installation files. Sorting by newest/oldest release or smallest/largest
  archive uses this metadata, puts unknown values last and retains deterministic ties.
  Spotlight order is the default; choosing a sort does not pin a featured card above it.
  PLAY starts the game with the installed mod. One conversion at a time: turning one on
  turns the others off. Eligible ModDB feeds and pictures are cached for a day and a month
  (`cache/moddb/`); no project archive is fetched merely by browsing. Creators and download
  hosts remain credited, and files are never re-hosted. `--get-mod <id>` starts a supported
  automatic install (manual entries return instructions), `--offline` prevents network
  access, and `--mods-tab installed` opens the other tab.
* **Finding the game** (`ta_vfs::install`, the launcher's `detect.rs`; `ta-tools` reads the
  settings of the commander chosen in the launcher for it, `profiles::active_config_path`,
  writing nothing): the folder set in the settings (one that is not a copy of the game is said
  so), else in order
  `TA_REBORN_GAME_DIR`, GOG's registry key, the Steam release (its uninstall key, then every
  library's `appmanifest_298030.acf`) and the usual folders. On Linux and macOS GOG's place
  is taken by Heroic's record of its GOG installs (`gog_store/installed.json`, its Flatpak's
  too: the folder of `appName` 1207658880, wherever it was put, an SD card included), then
  the folders a GOG installer or TA's CD makes (`DRIVE_C_FOLDERS`, each name matched whatever
  its case) in Wine, Lutris, Bottles, Heroic and CrossOver prefixes, and Heroic's own
  folders; Steam's libraries are those its `libraryfolders.vdf` lists (the native client's,
  the Flatpak's, a Deck's SD card), and last come the same folders in each library's Proton
  prefixes (`steamapps/compatdata/<id>/pfx/drive_c`: an installer run through Steam as a
  non-Steam game, a Deck's way), only those there are. The store a copy came from is read
  from its files (`identify`: GOG's `goggame-1207658880.info`, Steam's app manifest).
* Pages: Play (install detection, launch), Mods, Settings (everything in config.toml,
  saved as edited: the settings screen of the game's options, `ta_ui::settings`, with
  RESET ALL over it), Benchmark (below), About (the project, the legal position and licences, with buttons
  that open `LICENSE.txt` and `THIRD-PARTY-NOTICES.txt` when they sit beside the launcher,
  as in an installation). The game reloads nothing from the launcher while running; the
  launcher reloads the settings when the game exits (the game may have changed them).
* **Benchmark** (`benchmarks.rs`, `pages/benchmark.rs`; the game's `benchmark.rs`, the
  report's `ta_config::benchmark`; what both show alike `ta_ui::benchmark`): the launcher starts the
  game with `--benchmark <settings>/benchmarks/benchmark-<seconds>.json --no-mods` and goes down to
  the taskbar, never closes: it waits for the report. `--benchmark-mode full` plays eight staged
  scenes and two tests in about five minutes, `quick` the storm to its copy, the settings test and the
  war in a minute and a half, `stress` ten minutes of the storm's heaviest seconds. Vertical sync and
  the frame-rate limit are off, the player's settings stand otherwise, the battle's interface is
  hidden and its input ignored (Esc or the quit key stops it, with no report).
  *The scenes* are `apps/ta_game/benchmark/*.toml`, written by `tools/benchmark/scenes.py` (units of a
  missing expansion left out: `missing = "skip"`): a landing at dawn, a ride in a Stumpy, a storm by
  night, a station in space, a base rising, a war that grows, nightfall over 3,550 units and a nuclear
  strike, midnight's fireworks. A test in `stage.rs` holds them to it that every unit stands where it
  can (`the_benchmarks_battles_put_every_unit_where_it_can_stand`); `benchmark_units_that_never_moved`,
  run by hand, lists those that were sent and never got going.
  *The war* (`war.toml`, the machine's `War`) has 1,250 units, then 2,500, 5,000, 10,000 and 20,000:
  each army comes in (a stage's `arrive`) as the one before has been measured. Each size settles, then
  is measured until just before the next comes; one played at under eight frames or fifteen ticks a
  second, or two and a half times slower than it should be, is the last. `Report::battle(fps)` reads
  from it the largest battle whose nine frames in ten hold that rate, on the line between two sizes:
  SMOOTH BATTLES at 60, the largest at 30.
  (The run's whole average and its histogram leave the war out: its rate is a matter of its size.)
  *The settings test*: the storm is copied at its 16th second (`Sim` and the computer players, as
  the highlights copy it, and the scene's `StageRun`) and played again from the copy at Low,
  Medium, High and Ultra, then at High drawing about 1080p's pixels (the reference pass:
  `reference_scale`), each settling 1.5 s and measured 5 s; MSAA stays as the game started
  (it changes only then), the player's settings come back after. *The effects test* plays the same
  seconds without one effect after another: what each costs the graphics card. *The stress test* plays them
  in rounds of ten seconds: how much of its best pace the computer keeps as it warms
  (`Report::steadiness`: the middle one of three rounds against the best before it).
  Every frame is measured: its time, the processor's work before drawing (`t_update`..`t_render`),
  the graphics card's (the timestamp queries' "frame" pass, taken when a new one comes), the
  simulation's ticks and their time; the memory is measured first (copying on up to 16 threads, a
  chain of random reads through 256 MB). The report (JSON, `FORMAT` and `CONTENT` 3; those of
  earlier benchmarks are still read, and scored as they were: `SCORED_BY` is written into it, the
  reference it goes by, measured anew when what a frame draws costs much more or less) has each part's statistics (average, 1%
  and 0.1% lows, p90, p99), a timeline in quarter seconds, the levels, the effects, the war's sizes,
  the rounds, the reference pass and the computer (`Hardware::detect`, the adapter's name and driver,
  the screen's refresh rate).
  *The scores* (`Report::scores`) compare it with the reference computer's (RTX 4080, Ryzen 9
  5950X, 64 GB: 10,000 each, the average of quick runs at several MSAA levels and window sizes:
  `tools/benchmark/calibrate.sh`, `fit.py`): the graphics card by the reference pass's time, made
  1080p's by a cost model (a fixed part, one per megapixel drawn, one per megapixel shown) and 4x
  MSAA's by a measured factor; the processor by the simulation's tick at ten thousand units and the
  rest of a frame's work (geometric mean); the memory by bandwidth and latency (square roots) and its
  size; overall, their geometric mean weighted 0.5 / 0.35 / 0.15, with a class from Peewee to
  Krogoth.
  What other programs took of the processor meanwhile is written down too (`Report::others`, in threads:
  all the computer's work but the game's own, `hardware::processor_time`; a Mac is not asked). Once it is more than a
  twelfth of the threads (`Report::disturbed`) the page says that the scores are the lower for it, and
  offers the run once more.
  `Report::recommend` takes the highest level whose slowest 1% held 90% of 60 frames
  a second, MSAA no more than tested, vertical sync when the game outruns the screen, and a
  unit limit no higher than the processor keeps up with (two players at it: a tick within 25 ms, and
  its work within a frame at 30 a second, cost growing as units^1.2); `Report::expected` works the levels
  out for screens larger than the one tested. APPLY THESE SETTINGS writes them into config.toml, every
  setting it changes listed before and after (`ta_ui::benchmark::changes`), the player's own kept
  in memory for UNDO until anything it set changes (`Benchmarks::apply`, `undo_offered`), and only
  for a run of the graphics card the game last started on and this version (`benchmarks::stale`).
  *In the game* a panel of steel stands in the corner (`benchmark/panels.rs`) with the scene, the test
  or the war's size, its frame rate and where the milliseconds go; it is part of what is measured, as it is
  on every computer. The end is a result like a battle's (`benchmark/ending.rs`, on `result`'s wall):
  the score climbs through the classes, its medal struck anew at each; after a stress test how much of its
  pace it kept. It closes by itself after a quarter of a minute, or at a key.
  *Kept*: forty runs and ten stress tests, those apart from the runs (`Benchmarks::tests`): they have
  no score. What keeps a run from starting (`LauncherApp::start_waits_for`, as PLAY is told it)
  is said under the buttons, and a run that does not start says why on the page; STOP ends a run
  under way, closing its game. The settings' GRAPHICS shows OPTIMISE FOR THIS PC
  (`ta_ui::benchmark::optimise_card`, given through `settings::Host::optimise`, the launcher's
  alone): the latest run of this computer (`Benchmarks::latest_for`), its changes, APPLY and UNDO,
  or QUICK RUN where there is none. `--autobenchmark` runs it as the launcher starts;
  `--show benchmark-running[:quick|:stress]` shows a run under way for a capture,
  `--show benchmark:score|ability|run|hardware|runs|runs-whole` a tab.
* **The loading screens** (`ta_game::loading`; their words `ta_ui::loading::{battle, opening}`; what
  loads, and where, is **Loading** below). Each is one shot that goes on over the first frames of what
  was loaded (`arrival.rs`): nothing is held back for it, and all it adds to a load is its picture.
  *A battle* has its map on the war room's table (`scene.rs`; `flight.rs` is the shot's time and its
  camera): the map lifts off the page it was chosen on, night falls, a column of light stands at each
  start, and the ground is lit from there as far as the loading has come. Loaded, the camera falls to
  where the player begins, and the table's picture goes over into the battle's own as its camera
  comes down the rest of the way. `told.rs` says what the screen may tell: with random starts no
  enemy's place, and of a mission only the player's own. A battle at this computer waits while the
  shot covers it, and any key or click cuts it short; one over the network goes on for everybody. A
  saved game catches up under it, the light telling how far it is, with CANCEL in the corner.
  *The game's own start*, and its way back to the menus, has the world from orbit (`world.rs`): the
  sun comes up as far as the loading has come, and the game's name (`ta_ui::logo`) is built with it, letter by letter.
  Loaded, the eye falls into the clouds, and they part on the title menu's wall or its film (whose
  camera comes down the last of the way), the intro's room or the battle's table; the title menu
  takes the name to its place, and input from its first frame. Out of a battle the eye climbs from the battlefield's last
  picture (`scene::copy`) through the same clouds. With reduced motion, and where the clouds'
  pipeline is not made yet, one picture fades into the other. In a menu theme with a film the start and
  the way back have that film in the world's place (`world::Of::Film`): the name is built in its air, and
  the title page goes on with it where it is (`World::give_film`, `Look::go_on_with`).
  *The bay* (`ta_ui::loading`) is the benchmark's, a staged scene's, a menu theme's where no film plays,
  and what a graphics card gets that refuses the other two.
  `steps.rs` tells how far a load is by the work done: the light creeps on through a step and waits at
  its end. A graphics driver that holds a start up, compiling every shader, is told of in the field
  note's place.
* **Loading** (`ta_game::loading`, `ta_ui::loading`): the game paints a dark, animated
  loading screen before revealing its native window. Renderer creation, asset loading,
  initial menu warm-up, maps and benchmark scene setup run on a worker; the window's
  event loop keeps painting hints and handling resize, focus, Esc and close requests.
  Only the loading presenter acquires/configures/presents the shared GPU surface while
  work is in flight. At the game's start what needs no graphics (`setup::Assets::begin`: the
  data, the unit types, the maps, the campaigns, the digests and the units' paint, made for
  `gpu::MOST_TEXTURE_LAYERS` and made again in `Assets::finish` for a card holding fewer) is read
  from `app::run` on, below the normal priority, while the window and the device open
  (`Gpu::open`, its surface not configured); the worker then builds the renderer while the
  main thread configures the surface (a third of a second in NVIDIA's driver the first time),
  and waits for it (`Gpu::wait_for_surface`) before anything it does submits work to the
  queue: wgpu fails a configuration that sees another thread submit while it waits. The renderer is returned and resized before normal frames resume.
  * **A window's pictures are never replaced while a pipeline is made** (`ta_render::compiling`). On Vulkan,
    NVIDIA's driver (621.47) now and then never came back from the two at once: the window's thread stood in
    `vkCreateSwapchainKHR`, waiting in the system for the old pictures to go with the driver's lock held, every
    thread making pipelines stood waiting for that lock, and the game stood still for good on its first loading
    screen (3 of 320 starts in full screen; the three stacks the same). A window going into full screen as the
    game starts tells two sizes on the way there, and the loading screen configured the surface for each. Now a
    frame fits the surface to the size the window has as it is drawn, so an ordinary start configures it once
    (0 of 400 starts), and every pipeline is made through `compiling::Pipelines`
    (`make_render_pipeline`, `make_compute_pipeline`; a test finds one that is not). While one is being made,
    `compiling::replacing` says no: the window's thread does not wait, it skips its frame and asks again at the
    next (`Gpu::acquire`), and a pipeline still to be begun waits for it.
  Benchmark scene changes and settings-pass rewinds use the same interstitial; loading
  contributes no simulation ticks or frame-time samples. In season they are dressed as the
  launcher is ("The seasons", below), and `seasonal::notes` gives the season's own field notes,
  their heading and its colour, which `LoadingScreen::note` alternates with the usual tips (the
  season's first).
  Benchmark pointer, touch and
  gamepad input are suppressed before UI picking, and the native cursor stays hidden.
  **Out of graphics memory.** A full card refuses allocations: the buffer or texture comes back
  invalid. Nothing may panic for it. `ta_render::CheckedBufferInit::create_buffer_checked` makes
  buffers with contents as wgpu's `create_buffer_init` does but skips the write to an unmade one
  (wgpu's `expect`s the mapping: a battlefield loading on a full card crashed the game); clippy's
  `disallowed-methods` (clippy.toml) keeps `create_buffer_init` out. The device's uncaptured-error
  handler (`gpu::report_uncaptured`) counts refusals (`out_of_memory_events`) and writes a repeated
  message once a second with its count. A load that saw a refusal fails cleanly
  (`app::short_of_graphics_memory`): a battlefield goes back to the menu with the reason
  (`Loaded::BattleFailed`), the game's own start stops with it. egui-wgpu panics for what it is
  refused too: `ta_render::can_allocate` (a small mapped probe) is asked before each
  `egui_wgpu::Renderer::new` and before a load lends the renderer (the transition then goes back to
  the menu with the reason), and `update_buffers` runs inside `gpu::unless_short_of_memory` (its
  panic caught and only logged by the panic hook; the frame goes without the interface, the
  loading screen without its own for the rest of that load). For trying it: `TA_GPU_BUDGET`,
  `TA_GPU_BALLAST_MB` (CLAUDE.md).
* **Update check** (`update.rs`, `[updates]` in config.toml): at start, a background thread
  runs the system's curl on the update source, a TOML file (`version`, `url`, `notes`) or
  a GitHub latest-release API address (`tag_name`, `html_url`, `name`), and compares the
  version with the build's (numbers first; a pre-release is older than its release). A
  newer one shows as an UPDATE pill in the header and on the About page, which also has
  the switch, CHECK NOW and the source. `update::DEFAULT_SOURCE` is the build's own
  source (empty until a release sets it); captures only check `file:` sources.
