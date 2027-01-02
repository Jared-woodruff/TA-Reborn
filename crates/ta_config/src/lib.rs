//! User configuration, stored as TOML at `%APPDATA%\TA Reborn\config.toml`
//! (`$XDG_CONFIG_HOME/ta-reborn/config.toml` elsewhere). Written by the launcher,
//! read by the game; unknown or missing fields fall back to defaults so old files keep
//! working as settings are added.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub mod achievements;
pub mod benchmark;
mod experience;
pub mod hardware;
pub mod keys;
pub mod maps;
pub mod pictures;
pub mod profiles;
pub mod records;
pub mod running;
mod validation;

pub use experience::{Experience, Experiences, Part};
pub use keys::Keys;

pub const APP_DIR_NAME: &str = "TA Reborn";
/// The folder's name up to 1.9, when the game was called TA Remastered (see
/// [`adopt_old_folder`]).
pub const OLD_APP_DIR_NAME: &str = "TA Remastered";
pub const CONFIG_FILE: &str = "config.toml";
/// Generous headroom for bindings, map preferences and future settings. Reject
/// corrupt/shared files before allocating or parsing them on an application's UI thread.
pub const MAX_CONFIG_BYTES: u64 = 4 * 1024 * 1024;

/// Saved-game/replay file format. Version 41 adds bounded compatibility metadata after
/// the unchanged version 36–40 command-history body; version 42 adds a Conquest battle's
/// reinforcements and defence to its setup (36–41 are read with their own layout); 43 the rules'
/// mutators; 44 the constructors' duties (a few bytes the officer of a saved game reads, after the
/// setup: the duties are the player's machine's own and are in no command); 45, 44's layout, its
/// data hash covering the units a campaign mission allows (`camps/useonly`, which 41 to 44 left
/// out: a mod changing them passed the check); 46, the mods it was made with (`records::RecordMod`,
/// in load order, in a trailer of their own: `records::append_mods`), so a player can be told which
/// to get or turn on; 47, each computer player's persona beside its difficulty (how it plays:
/// Balanced, Rush, Turtle...; 36 to 46 are read as Balanced); 48, each computer player's bonus
/// after its persona (its income and build power so much more: off, +25%, +50% or +100%; 36 to 47
/// are read as off); 49, the second a Conquest battle's aircraft fly in, after its perks (36 to 48
/// are read as 0: with the rest, as they came then); 50, a computer player a mod brings (a
/// controller of its own after the others: the mod's and the computer player's ids, its name, the
/// choices made for its options and its bonus; 36 to 49 have none, and 49's layout is 50's without
/// it); 51, a saved game's control groups, after the duties (the player's own, in no command).
/// Simulation changes no longer imply an unreadable file; update [`SIMULATION_VERSION`] for those
/// instead.
pub const RECORD_VERSION: u32 = 51;
/// Deterministic simulation revision, separate from the record's file layout. Saved
/// games resume only on a matching revision; older replays can be watched with a warning.
/// Revision 40 includes factory ownership, transport recovery and AI cancelled-job fixes; 41,
/// vertically launched missiles (a Merl's rockets, nukes) gathering speed as they climb; 42,
/// signals, and computer players that help their allies; 43, computer players calling their
/// allies for help and to their attacks; 44, resigning in a team game leaves the army to an ally;
/// 45, no captures in a ceasefire, Commanders kept back in transports, units taken apart or
/// frames given up not counted as losses, and the computer players' fixes of the engine and
/// skirmish reviews (upgrades, waves, defeated bases, the D-gun's flight, allies' asks, gifts);
/// 46, a unit captured mid-tick is its new owner's to the target searches still to come in it;
/// 47, a queue's entry moved or dropped as the queue stands when the command runs; 48, the
/// computer players know only what they see (and remember), and look for the enemy; 49,
/// an oversized unit group no longer blocks smaller gifts or inherited units that fit; 50,
/// aircraft receive their activation callback on the first flight as well as later takeoffs;
/// 51, Stop on a factory empties its production queue (the unit in production refunded), and
/// Core builders no longer offer the Hydration Plant (their BUILD tab read as a build button);
/// 52, scripts get `XZ_ATAN` and `ATAN` as TA gives them, 0..65535 (mods' walkers find the
/// ground under their feet); 53, and are called with headings and pitches so too (aims,
/// `StartBuilding`, `SetDirection`: mods' guns keep to their arcs); 54, a vertically launched
/// missile is guided whatever its `guidance` says (Total Mayhem's nine climbed for ever or hung
/// over their silos), and a factory takes the orders its weapons fire on (Escalation's towers
/// are builders; mods' buildpad direction); 55, big walkers stand level whatever the ground (the
/// mods' giants that the ground tilted, `ta_sim::defs::big_walker`: their guns fire from level);
/// 56, submerged units use only underwater-capable weapons and loaded aircraft stay in flight;
/// 57, mission scripts resolve complete target names before types, invalid placed players are
/// skipped, fractional objective timers keep their full duration, and mission passengers
/// respect transport ownership, capacity and cargo size; 58, nuclear defence uses swept
/// missile interception, scripted launch readiness, resource-limited production and
/// visible mobile anti-nuke cover; 59, construction uses exact affordable work, fractional
/// repairs accumulate, guard assists frames, and factory release preserves player orders;
/// 60, aircraft use clear landing footprints and reserved repair decks, carriers repair
/// all aircraft, forward weapons turn into targets, and air transports unload all cargo;
/// 61, ground movement checks swept clearance, preserves exact/failed route endpoints,
/// separates large bodies, follows initial terrain tilt and stops completed firing orders;
/// 62, naval sensors require sonar below water, model/weapon geometry follows WaterLine,
/// torpedoes remain water-bound, underwater launch permissions and draft constrain units;
/// 63, building yards change passability and reserve construction cells, script activation
/// invokes callbacks, and disabled/unpowered buildings stop production or sensor coverage;
/// 64, skirmish AI respects role/order reservations, scripts/cargo and weapon/repair reach,
/// retains outbound strikes, and reconciles friendly intelligence and ally gift capacity;
/// 65, scenarios track distinct hold areas, retire captured hunters, respect zero waves
/// and future commanders, and hash mission objectives, schedules, scripts and progress;
/// 66, strategic (`cruise`) missiles cross the map high and dive onto their target, and missiles
/// at the top of a vertical climb turn over towards their target;
/// 67, idle aircraft land only on level ground (or a seaplane's water) clear of hillsides and
/// of other aircraft's places, the nearest such place, climbing over the ground on the way;
/// 68, a script's `spin ... speed <0>` about an idle axis stops the piece's other spins (the
/// radar vehicles' dishes stop when they are switched off);
/// 69, units placed together (a scenario's waves, spawned units) never inside one another nor
/// all on one spot when no way to their target is found, a wave's aircraft arriving in flight,
/// and scenario buildings square to the grid with their aircraft parked clear of everything;
/// 70, VTOL aircraft (transports, construction aircraft, gunships) slow down at their brake rate
/// and stop over the place they were sent: air transports set their cargo down there instead
/// of circling it;
/// 71, a strategic missile (a nuke, an EMP or tactical missile: stockpiled, guided, no `tracks`)
/// fired at a unit comes down where the unit stood at its launch, not after the unit;
/// 72, a unit never takes on one of its bad targets of its own accord (`BadTargetCategory`, per
/// weapon `wpri_`/`wsec_`/`wspe_badTargetCategory`: anti-air units leave the ground alone,
/// ground units aircraft), nor answers or chases one (`NoChaseCategory`); attack orders still do;
/// 73, `NoAutoFire=1` units (the Big Bertha, Intimidator, Vulcan, Buzzsaw, Doomsday Machine,
/// Annihilator) are set to hold fire on construction, whatever `StandingFireOrder`; the
/// anti-nukes excepted;
/// 74, a mission script's `o` reads its move order first, then its fire order (`o 1 2`:
/// maneuver, fire at will; it was read the other way round);
/// 75, a weapon whose bad targets are every unit it could hit (mods' flak and anti-air missiles
/// listing a tag all their aircraft carry, Total Mayhem's `ALL`) takes on what it can, not
/// nothing;
/// 76, the units a campaign mission places for the player keep their file's fire orders
/// (`StandingFireOrder`): never built, they are not set to hold fire for `NoAutoFire=1` (Com
/// Pattern Five's and A Shortage of Water's Annihilators fire at will);
/// 77, a scenario wave's units whose every weapon fires on order only (bombers) are sent at the
/// nearest of the player's units their side sees, and bomb it, instead of attack-moving;
/// 78, a unit runs its own script (`scripts/<UnitName>.cob`) before its model's: mods' units
/// borrowing another's model (TA: Enhanced's 62, Total Mayhem's 31) ran that unit's, or none;
/// 79, a unit is finished once: other builders' work on one its own side is taking apart only
/// mends it (the reclaim goes on, as in TA), one left part taken apart is built back up without
/// being finished again, and the skirmish AI sends nobody to finish an extractor it is upgrading;
/// 80, a weapon's bad targets are lifted when they are every unit a player can field that it could
/// hit (units nobody builds don't count: Escalation's Raptor fires its Starburst Missiles again);
/// 81, a weapon takes its bad targets on last, when nothing better is in reach (missile towers on
/// tanks with no aircraft about), and turns to a better one coming into reach; a player's
/// `+shootall` makes every target alike; construction left with nobody at it un-builds after ten
/// seconds, its metal coming back; a unit is taken apart in time by its metal (a metal maker at
/// once); a plane idle over the sea circles round its spot; planes sent at one target together
/// come in on it across a front; 82, a bomber on patrol or attack-move with fire at will bombs
/// what its side sees near its way by itself, keeping a building through its turn for the next run;
/// 83, units stepping off a building's site step clear of the builder's next sites, and a unit
/// standing in a building is put on the nearest free cell; 84, a ship is built at the surface (a
/// shipyard's pad is under the water), and construction aircraft drift round what they build;
/// 85, scouts, construction aircraft and transports idle over the sea circle there too, each round
/// a circle of its own; 86, an aircraft on patrol, attack-move or attack worn below two-thirds of
/// its health breaks off for the nearest free repair deck (its orders held until it is mended),
/// pads switched off are not used, pads mend only the aircraft on their decks, and a plane sent
/// onto a pad looks for it as far as it flies on before stopping; 87, scripts asking TA 3.1's
/// questions about units by id (`MIN_ID`, `MAX_ID`, `MY_ID`, `UNIT_TEAM`,
/// `UNIT_BUILD_PERCENT_LEFT`, `UNIT_ALLIED`, `UNIT_IS_ON_THIS_COMP`) are answered, not told 0;
/// 88, mods' buildings make their own upgrade modules: a unit with build power builds what its
/// menu offers whatever its Builder flag, and one without builds nothing; a factory builds on
/// what it has started out of its stance and switched off; a unit with a speed and an
/// acceleration of none stands where it was made, and it or one given no footprint takes no
/// ground; one that cannot move is not sent out of its factory's yard and holds nothing up; a
/// unit that carries none takes on its own finished units its script attaches, which work on it
/// and go with it whatever shields them; only PLANT factories close up when idle, and a mod's other
/// building that builds is switched on when built as its file says; EnergyUse counts
/// only while switched on (Total Mayhem's fusion reactor makes 1,050, not 2,100); scripts cloak
/// their units (`UNIT_CLOAKED`); Core Contingency's mines start cloaked (`init_cloaked`); 89, a
/// building put over what lies loose on the ground clears its footprint of it (the features that
/// do not block and are neither wreckage holding metal nor deposits, vents or indestructible:
/// TA's ferns, fronds, small stones and scars); 90, a builder's build stance is its script's, as in
/// TA, also between jobs (Total Mayhem's construction kbots build a job that comes while their
/// arm is still out from the last), and a job has begun once it is the builder's, whatever the
/// stance; 91, a builder's menu is its GUI pages and download entries, the 3.1 patch's
/// `[CANBUILD]` lists the computer players' (`UnitType::ai_build_options`): a player's
/// constructors on a duty build what their menus offer; 92, a cell a map marks as a cliff
/// (`ta_formats::tnt::CELL_CLIFF`: a map converted from Supreme Commander) is as steep as a
/// slope can be; 93, a piercing shot (TA's `noexplode`: the Commanders' D-gun) harms what stands
/// within its area of effect all along its flight, units and features, from once it is that far
/// from the gun, and runs on along the ground or the water it meets; 94, capturing takes four
/// times the target's cost in work, never more than two minutes of a Commander's (TA's Galactic
/// Gate took 51); 95, fire at will (and return fire) takes on only what its side sees, a radar or
/// sonar contact by order alone; 96, reclaiming pays when it is done, as TA's does: a feature's
/// metal and energy when it is reclaimed whole, a unit's metal when it is gone; 97, guns a
/// scenario sets to be directed by a spotter (`Unit::radar_guided`: Iron Rain's battery) fire at
/// will on radar and sonar contacts as well; 98, an automatic target past a weapon's firing reach
/// no longer holds it: it looks round for one in reach and turns to it (an ordered one is kept),
/// and attack-move and patrol stop for a target only once a weapon can fire on it; 99, a unit
/// carries up to eight weapons (a mod's `Weapon4` to `Weapon8`, its script's `AimWeapon4`...);
/// 100, a player's Targeting Facility at work (`IsTargetingUpgrade`) has its units fire at will
/// on radar contacts; torpedoes hit what reaches into the water where it meets the water, run at
/// their target's depth and as far as their range; surface weapons aim at the part of a unit out
/// of the water, and never take on what is wholly under it (TA's underwater buildings, however
/// tall), by an order either (the order ends); a weapon past the first whose own bad targets name
/// an attack order's target keeps to its own targets; 101, a unit being built turns with its
/// factory's pad (TA's plants spin it while they build), a unit with a `HealTime` (TA's
/// Commanders) mends itself, 100 hit points in that many seconds, and wreckage (a unit's corpse
/// and its heap) pays its metal alone when reclaimed; 102, an interceptor's `interceptor` and a
/// missile's `targetable` are sets of classes (as the Spring engine reads them): an interceptor
/// shoots down only the missiles whose classes it shares (TA's own all class 1), and once they are
/// within its range; the no-nukes mutator leaves out the strategic class alone; 103, a builder whose
/// `DefaultMissionType` is `RepairPatrol` (TA: Escalation's repair tower upgrades) mends the damaged
/// units round it by itself when idle, and works as a module on the pad that took it on; 104, a unit
/// with `UpgradesTo` upgrades in place (`Order::Upgrade`: built on itself with its build power and
/// its helpers', paid and stalled as construction, a factory making nothing meanwhile; called off,
/// its metal back), and the computer players upgrade their factories up the tiers and their
/// extractors; a unit's `[ENHANCEMENTS]` are installed on it (`Order::Enhance`: one a slot, built and
/// paid as an upgrade, its numbers, weapons, menu, sensors and cloak added to the unit's), and the
/// computer players install engineering suites and gun upgrades on their commanders; 105, computer
/// players play their personas (the tiers, upgrades and engineering suites sooner or later as
/// theirs has it), clear the wreckage shutting their ways (and a scenario's waves break up what
/// shuts theirs), put up anti-nuclear cover, silos, heavy defences, long-range guns that shell the
/// enemy's base and experimentals, and build or upgrade more of the top tier as their economy
/// grows; a constructor's unit built in the field goes on with the frame laid for its order's
/// site, however far it was pushed off it, rather than starting another (and a frame laid for
/// another order's site nearby is that order's); 106, computer players tell strategic silos from
/// tactical launchers (the Supreme Commander factions' strategic ones put up by their tech 3
/// engineers, tactical ones beside them striking defences, tactical defences against an enemy
/// launcher seen), help build the experimentals in their factories' yards and hold part of their
/// production back for them and for strategic silos, build them at the army's size limit and only
/// on an income that can pay for them, and lean to tech 3 once its factories stand; 107, a
/// factory with ways out (`[EXITS]`, Supreme Commander's roll-off points) builds its units facing
/// the one nearest where they go (or as a unit's `BuildHeading` says) and sends them out along it,
/// on its floor and down its ramp; a script may hold its unit still (`IMMOBILE`, told
/// `StartMoving` when it has somewhere to go); a weapon naming its only targets
/// (`OnlyTargetCategory<n>`) takes no other, by order too; 108, a building's `[ADJACENCY]` gives
/// the finished buildings of its player touching it its bonuses (Supreme Commander's adjacency:
/// what building costs, upkeep, what is made, a shot's energy, a reload), a frame or an upgrade
/// given up and a unit its side takes apart give back what was paid for them, builders whose
/// `DefaultMissionType` is `AssistPatrol` (the factions' engineering stations) help build, mend and
/// reclaim wreckage round them by themselves, the work a building found itself gives way to its
/// player's next order, and the computer players put their power generators up beside their
/// factories and their storage beside their extractors where that pays; 109, a missile's speed
/// goes from its `startvelocity` by its `weaponacceleration` towards its `weaponvelocity` (one
/// launched faster than its top speed is not pulled down to it: TA: Escalation's vertical
/// missiles slow as they fly instead of hanging over their launchers; launched upright at a
/// negative speed, one drops), and a shot leaves from where its firing piece is once the weapon's
/// fire function has run as far as its first wait.
/// 110: direct unit possession, steering and assisted weapon aiming. 111: a mission's aircraft
/// stand parked where they are placed, and one its script holds (`w`, `wa`) waits parked, no
/// busier than an idle one, rather than climbing off to hang over the spot (`Unit::holding`).
/// 112: driving a unit: it gathers way at its acceleration and sheds it at its brake rate, stops
/// square against a wall, moves astern too (its cloak's cost, the crowd, giving way), leaves its
/// formations and ends its build job when taken over, and is let go however it stands (being
/// taken apart, given away, captured: astern it stops, its turrets go back to rest); with nothing
/// under the sight it fires at the ground the sight looks at, with the weapons that would by order,
/// a burst begun goes on, and nothing fires while it packs up to go; and an idle plane's targets of
/// its own keep it in the air no more (it lands, or circles over the sea). 113: a driven unit
/// steered to a course (the way its driver would go, from where they look): it comes round to it
/// at its turn rate and no further, slower the further it faces from it, turning on the spot from
/// a right angle off; its throttle in hundredths of its top speed (a pad's stick part way); a
/// click held until a weapon fires (a gun still coming round to the sight fires as it comes on);
/// and met square on, a post or a corner slipped round rather than stopping dead. 114: computer
/// players defend their economy from the air in proportion to the armed aircraft the enemy shows
/// (and from an enemy air plant seen): anti-aircraft by what is worth most and least covered,
/// beside extractors put up under bombers and before more of the economy, mobile anti-aircraft
/// posted over it and fighters on patrol; their Commander gets away from guns it cannot fight out
/// of the base; factories that climb the tiers in place (the Supreme Commander factions') climb to
/// the top tier as the income grows, leave the metal to it while metal is short, and upgrades start
/// beside those under way only while what those have left to pay is within the income's reach;
/// artillery held to a share of the army; and an army's worth in the battle's readings leaves the
/// Commanders out. 115: TA Reborn's abilities for mods (docs/MODDING.md, "Abilities"): weapons'
/// minimum ranges (`minrange`, an attack order keeping its unit between them and its range), weapon
/// toggles (`[TOGGLE]`, `Command::SetToggle`), stealth fields (`RadarStealthField`,
/// `SonarStealthField`) and jamming granted by enhancements, remote viewing (`RemoteViewRadius`,
/// `Order::RemoteView`), stuns beside a weapon's damage (`paralyzetime`), regeneration auras
/// (`RegenAuraRadius`), an enhancement's own production and upkeep; the computer players' toggles,
/// resource allocation, and their defences, missiles and long guns held past minimum ranges. 116:
/// shields for mods (docs/MODDING.md, "Shields": `ShieldHealth` and the other shield keys, a unit's
/// or an enhancement's): personal shields taking the damage first, bubbles stopping their enemies'
/// shots from outside and sparing what is under them from blasts outside, their hit points, regaining,
/// collapse and recharge, and their upkeep; the computer players count them in threat and cover, and
/// put shield generators up by their factories and defences.
/// 117: /// logistics for mods (docs/MODDING.md): air transports with slots (`TransportSlots`,
/// `TransportClass`: a unit in each, hanging under its slot, set down at once and spread out),
/// teleporting (`CanTeleport`, `TeleportEnergy`, `TeleportTime`, `Order::Teleport`: a charge paid as
/// construction pays, then a landing on the nearest spot it can stand on), drones (`[DRONES]`: made
/// with their parent and rebuilt after a loss, guarding it within a leash, dying and changing sides
/// with it) and factories that move (`MobileFactory`, `BuildPiece`: a unit built on the factory as it
/// goes, set down beside it or launched). 118: code-review bug fixes (COB dead-thread pruning,
/// two-pass economy upkeep payment, strategic missiles bypassing shield blasts, upgrade cargo/drone
/// carry-over, teleport pad clearing, AI mobile factory/upgrade/transport/enhancement fixes, fuller
/// simulation checksum). 119: a second review's fixes: a destroyed building's wreck holds its
/// ground again, factories that move work in the field and build on on their way, a loaded
/// transport is not taken apart, drones go on with the kind under way, a teleport's charge pays
/// energy alone, a factory takes off its queue only the entry of the unit it lets go, a shield
/// drops while its unit is taken apart, jamming and stealth radii held to a million pixels. 120:
/// computer players' review fixes: Hard's concentrated fire leaves the orders given earlier in its
/// think alone (a retreat, a wave, a defence); extractor upgrades only where the better extractor
/// can stand; a defeated enemy's buildings, army, Commander and deposits forgotten; a unit set down
/// on the ground it was picked up from home, not landed across (across is another movement region,
/// not a distance); anti-aircraft buildings seen counted out of sight too; no scout drafted to fire
/// on wreckage; a shipyard planned from any builder's options, a try counted only with a builder
/// for it. 121: a weapon fires again only once its script has aimed it anew after its last burst
/// (its answer from before counts no more), so a script that holds its aim back until it has
/// reloaded times its weapon (TA: Escalation's missile trucks fired every few ticks). 122: an
/// interceptor of TA's class alone (`interceptor=1`) fires from its stock, as TA's anti-nukes do:
/// with no `stockpile` it shoots down nothing (TA: Escalation's range circles, `RANGE_*`, on its
/// towers, artillery and silos, shot at nukes), and the computer players take it for no anti-nuke.
/// 123: computer players pay for the tier past the advanced, a big power plant and a project with
/// their energy income as well as their metal's, and keep their power up with what their army
/// costs in energy (TA: Escalation's tier 3 labs and advanced fusions had drained their power for
/// many minutes).
/// 124: a unit with nowhere to go and way still on (told to stop, halted to fight, build or load,
/// at the end of its way) rolls on the way it faces as it sheds speed at its brake rate (it stopped
/// dead, its speed run down standing still); a guided missile that does not say `tracks` (no
/// interceptor or torpedo), stockpiled or not, sent at a unit goes to where the unit was at its
/// launch, the ground under it or its place in the air (TA's rockets launched upright, the Merl's,
/// the Diplomat's and others', followed their targets wherever they went); a frame a builder has
/// in hand does not un-build for want of work (taken away as its builder came back to it, its
/// order was taken for done).
/// 125: a computer player's bonus (`ta_sim::AiBonus`, chosen for each computer player of a
/// skirmish): its income (what its units make, the features it reclaims) and its build power so
/// much more, +25%, +50% or +100%; off, every battle plays as before.
/// 126: gunships (`HoverAttack`) strafe round what they fire on, their noses on it, rather than
/// hang still in the air, and come in no farther out than they see it (`sim/strafe.rs`); repair
/// pads name the aircraft they mend and ask their scripts where their nano spray leaves from
/// (`Unit::mending`).
/// 127: computer players take no plant that wants water for a land one (and the next best where
/// the best finds no room), make no ship in a factory on dry land, add advanced factories as their
/// income grows once one stands, send builders to the higher tier's factories first, choose metal
/// makers by what they take from the store, and take a unit no costlier than a factory that turns
/// it out for that factory's army, not an experimental (TA: Escalation's hard computer players had
/// scaled up too slowly).
/// 128: the D-gun order of a unit that can D-gun (`CanDgun`) with no weapon fired on command
/// fires its third weapon, whatever bad targets it names, as TA's button does (TA: Escalation's
/// Olympus and destroyers, Total Mayhem's cruisers), its whole burst, and the unit closes to that
/// weapon's reach; never an interceptor.
/// 129: a guided missile may fly in an arc (`trajectoryheight`, TA Reborn's key under Spring's
/// name): it leaves, and steers, for a point over its target as high as its distance across from
/// it times that, and comes down onto its target from above (the Supreme Commander factions'
/// tactical missiles, which also leave their launchers upright now); without the key, every
/// missile flies as before.
/// 130: computer players hear an enemy's nuclear launch, as every player is told of one, and put
/// up anti-nuclear cover then, whatever their level and economy, its silo seen or not (computer
/// allies that never saw the enemy's silo had gone on being nuked); against missiles known, cover
/// is an advanced constructor's first job, factories standing for it on short metal.
/// 131: in a ceasefire (no rush) nobody fires on an enemy of their own accord, and computer
/// players send no attack until it is over (their waves gather in its last 45 seconds and go
/// in as it ends), answer no raids and launch no strikes, missiles or landings in it.
/// 132: a unit's muzzles may send their shots off along ways of their own (`[LAUNCHDIRECTIONS]`,
/// TA Reborn's key: a piece and the way it points at rest, turned as its script and the unit turn
/// it): a missile launched upright off a tilted rail climbs along the rail, a homing shot out of a
/// tube fixed to the hull leaves the way the tube points and comes round onto its target (the
/// Supreme Commander factions'); without the key, every shot leaves as before.
/// 133: aircraft bank into their turns, as they are drawn: they banked out of them, their guns,
/// bomb bays and slots (and so their shots, bombs and cargo) on the wrong side of a turn.
/// 134: factories that move that build only standing (`BuildStanding`: Forged Alliance's) start,
/// build on and let go of a unit only standing still, the unit on one waiting while it goes, and
/// one that walks builds nothing on the sea bed; computer players park them to build; speed by
/// layer and toggle (`LandSpeedMultiplier`, `WaterSpeedMultiplier`, a toggle's `SpeedMultiplier`).
/// 135: such a factory sent off (or come to stand on the sea bed) with a unit on it leaves its
/// script at work, not told `StopBuilding`: the Fatboy's bay stays open, the unit waiting on it,
/// and it builds on as soon as it stops.
/// 136: weapons that turn so far and no further fire within their arcs alone (`FiringArc<n>`,
/// TA Reborn's: the Fatboy's four guns each over its own side, never across the middle of its
/// hull); a unit whose weapon is slaved to its body (`SlavedToBody<n>`, `SlavedToBodyArcRange<n>`)
/// turns, standing, to bring its target round, a turret the turn carries off its aim aiming afresh
/// before it fires (`TURN_DRIFT`); a weapon may spare its own unit (`noselfdamage`), let its shots
/// pass through friends (`collidefriendly=0`) and fire from the water alone (`firesfromland=0`):
/// Supreme Commander's units no longer shell themselves, nor fire their torpedoes into the ground
/// from dry land.
/// 137: a builder come to its site reclaims what stands there in the way (trees, rocks, wrecks)
/// before it builds, where it failed; a feature without a `blocking` line blocks nothing, as in TA
/// (its shrubs); patrolling builders, repair stations and computer players leave alone what is not
/// to be reclaimed unasked (`autoreclaimable=0`: dragon's teeth).
/// 138: a driven unit's guns go on firing on the move: an aim about to be answered is no longer
/// asked anew every tick as the bearing changes.
/// 139: a builder that needs a clear line to its work (`BuildLineOfSight`: the Supreme Commander
/// factions', whose reach goes over hills) works on nothing with a hill or ridge in the way: it
/// goes on for its work until it has it in sight, and gives up what it has not in sight where its
/// way ends (it had built over the mountains of TA's small maps, The Pass's ridge among them).
/// 140: a unit that stands where it can't and gets nowhere from there is set on the nearest
/// cell it can stand on, as one stuck in a factory's walls is.
/// 141: a driven unit's second trigger (`DirectInput::alt`): the second of two weapons, of more the
/// one unlike the rest, a Commander's D-gun; and its shells lobbed at the place under its sight, its
/// guns firing at what is on the sight's own line (`DirectInput::eye`).
/// 142: a driven Commander's D-gun charged and let go, cooling down after its shot
/// (`COOLDOWN_TICKS`), and its laser flying no farther than it sees, fizzling out there.
/// 143: a builder takes an enemy's unit apart (in sight), its hull worn away while it fights on,
/// its metal to the builder's side, a kill to it.
/// 144: Ambush!'s convoy kept to its scripts, out of the player's hands (`MissionRules::held`).
/// 145: a transport picks up an enemy's unit (in sight) or an ally's, as one of its own side's; a
/// unit carried takes no orders and is told it has stopped; an air transport with cargo lands over
/// it; a boom transport takes aboard a unit alongside its boom falls short of (`BOOM_SLACK`).
/// 146: a player's unit given a mission script is the mission's until the script reaches an `s`
/// or ends, as in TA (`MissionRules::held`); `s` no longer stops it.
/// 147: a lava world's sea (`World::lava`): no unit walks, hovers or sails in it, and nothing is
/// built in it.
/// 148: a torpedo steers for its target only for its `weapontimer` (TA's run), and runs on
/// straight the rest of its way (`WeaponType::guided_ticks`); one with no unit to go for runs
/// straight on from the first.
/// 149: one of a side's own that it was taking apart, left alone a second, is whole again, and an
/// order to it lets it go at once, its reclaimers' work given up (`Sim::whole_again`,
/// `Sim::spare_from_reclaim`).
/// 150: a formation's time to get there set once, as it marches (one late after that goes on
/// alone); under modern movement a factory's open yard is no way through but for its own products
/// (`World::reserved`, `World::closed_yards`); a unit set free of formations
/// (`Command::SetFormation`, `Unit::free_moving`) goes to its place in a group at its own speed.
/// 151: computer players count the radar towers they have ordered with those standing, and put a
/// second one apart from the first.
/// 152: computer players defend their bases only with units that can hit the raiders.
/// 153: attack orders keep enemy buildings out of sight and go on to where anything else was last
/// seen, a mission's scripted attacks for what is out of sight too; the front of a queue left alone
/// by a change behind it; aircraft fire once up; the ceasefire's gaps closed; a D-gun charge refused
/// where the gun would not fire; computer players' economy.
/// 154: a unit driven off from where it stood gives up its orders, and stays where it is let go.
/// 155: an enemy's shot hits a building where its model's faces are, as its script holds them, not
/// within its collision sphere (`combat::building_entry`); one fired by hand hits its own
/// side too.
/// 156: reclaiming and capturing take TA's times, as Core Prime's guide gives them
/// (`sim/work_times.rs`), and a captured unit its captor's fire order.
/// 157: a factory destroyed takes the unit it was building with it.
/// 158: the D-gun's ball ends at its range (`WeaponType::ends_at_range`).
/// 159: aircraft fly past the map's edges, and construction aircraft come round and glide to their work.
/// 160: computer players' bases leave their units a way out.
/// 161: idle aircraft wait a second before they land.
/// 162: units cross the sea bed as steep as their movement class's `MaxWaterSlope` allows.
/// 163: a patrol queued behind work closes where the work left the unit (`Unit::patrol_guess`),
/// and shots at a place on the water are aimed at its surface.
/// 164: what costs no metal is built at full pace without any and leaves no wreck, and a unit
/// at work with its nano-lathe holds its fire.
/// 165: stone spires stop shots (`spires.rs`).
/// 166: what floats on a movement class that asks for no water is no ship but drives on land and along
/// the sea bed, and a ship whose class goes over the sea goes ashore as far (`defs::is_ship`,
/// `defs::goes_ashore`); a ship that does not float is a submarine, and what floats is none, whatever
/// its `WaterLine` (`defs::dives_to`); scripts are told when their unit is wholly under the water, carried
/// or in the air (`Sim::occupies`), and work out more in a tick (`cob::INSTRUCTION_BUDGET`).
/// 167: units load and unload by their fire orders where their script says so (`sim/ferry.rs`), a script
/// that keeps the highest unit id reads the latest (`cob::with_the_latest_id`) and lets go of whom it means
/// to, and an attack order runs the script of a unit whose first weapon harms nothing
/// (`UnitType::script_weapon`); ships and hovercraft load and unload only where they get to
/// (`Sim::draw_near`), and computer players keep the way of those free; a turret, or a missile launched
/// upright, that its unit's script has no function to aim never fires (`UnitType::unaimed`).
/// 168: shots that pass friends are not held back for them (`WeaponType::passes_friends`).
/// 169: metal makers can switch themselves off while the metal store is full (`Command::SetAutoSwitch`,
/// `sim/auto_switch.rs`).
/// 170: factories give the units they make their standing orders (`Command::SetMadeOrder`,
/// `sim/made_orders.rs`).
/// 171: the lava of a lava world begins at its level, not below it (`World::in_lava`), and no aircraft lands on it.
/// 172: what an attack order lost from sight is looked for further, and aircraft fly home after it
/// (`Sim::look_further`); targets further down a queue are gone for where they were last seen
/// (`Unit::sightings`); bombers come round for what they flew past (`Sim::come_round`); orders to capture or
/// reclaim an enemy building go on out of sight.
/// 173: turrets follow a target that moves tick by tick, while they still turn too, and fire only
/// while it is near where they were last aimed (`combat::aim_holds`); guns fixed to their unit fire
/// within their weapon's Tolerance of its heading, a standing unit turning for them
/// (`combat::bearing_within`).
/// 174: a unit hit from out of sight fires back at what hit it, and weapons stay on a target that
/// goes out of sight in their reach (`Sim::keeps_contact`).
/// 175: a city's buildings stop shots, and come down where they are hit (`ta_sim`'s `walls.rs`).
/// 176: bombs that walk go past what they meet to what they were sent at, and off there
/// (`Sim::update_attack_order`); units that come out of a destroyed one, sides' own units and units
/// nobody takes (a mod's: `sim/spawns.rs`, `Sim::may_build`, `Sim::can_be_taken`).
/// 177: weapons that take over what they would destroy, and those that use up their unit (a mod's:
/// `combat/takeover.rs`).
/// 178: units that come by the squad and count as one, go in loose order, weave, or raise wrecks by going
/// into them (a mod's: `sim/squads.rs`, `sim/raise.rs`, `crowd.rs`, `avoid.rs`).
pub const SIMULATION_VERSION: u32 = 178;
/// Records shorter than one year of simulated time are supported. Shared with the
/// launcher's metadata reader so impossible durations cannot start endless save catch-up.
pub const MAX_RECORD_TICKS: u64 = 30 * 3600 * 24 * 365;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Original Total Annihilation install; `None` = auto-detect (GOG registry, Steam, defaults).
    pub game_dir: Option<PathBuf>,
    pub graphics: Graphics,
    pub audio: Audio,
    pub mods: Mods,
    pub maps: maps::Maps,
    pub gameplay: Gameplay,
    pub keys: Keys,
    pub updates: Updates,
    pub launcher: Launcher,
    /// Which of CLASSIC TA and TA REBORN these settings came from, and how each was left (which they are now, the
    /// settings themselves tell: [`Config::experience`]).
    #[serde(rename = "experience", skip_serializing_if = "Experiences::as_it_comes")]
    pub experiences: Experiences,
    /// The last values this instance loaded or saved, used to merge edits from the game
    /// with changes made by the launcher. This is bookkeeping, never part of the file.
    #[serde(skip)]
    #[doc(hidden)]
    pub save_baseline: SaveBaseline,
}

#[derive(Default)]
pub struct SaveBaseline(std::sync::Mutex<Option<std::sync::Arc<toml::Value>>>);

impl Clone for SaveBaseline {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()))
    }
}

impl std::fmt::Debug for SaveBaseline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SaveBaseline")
    }
}

// Change detection concerns settings, not when they were loaded or written.
impl PartialEq for SaveBaseline {
    fn eq(&self, _: &Self) -> bool { true }
}

/// Launcher preferences, including the seasonal theme shared by game loading screens.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Launcher {
    /// What the launcher does once the game has started.
    pub on_play: OnPlay,
    /// PLAY goes straight to the game's menus, past TA's intro movies.
    pub skip_intro: bool,
    /// Seasonal decoration is enabled by default in the launcher and loading screens.
    pub seasonal_effects: bool,
    /// Automatic follows the calendar; a named theme can be enjoyed at any time.
    pub seasonal_theme: SeasonalTheme,
    /// Crisp contextual Reborn pointers; off preserves the system accessibility pointer.
    pub themed_cursor: bool,
    /// The Play page shows battles of the player's own game, which it photographs by itself (`pictures`).
    pub battle_pictures: bool,
    /// The window's inside when the launcher last closed (points), and whether it was
    /// maximised (as a handheld's first start puts it: [`Config::set_up_for`]); None: the size
    /// it comes at.
    pub window: Option<[f32; 2]>,
    pub maximized: bool,
    /// The newest version whose news the player has been shown (the launcher shows what is new
    /// once after an update); empty before the first start.
    pub seen_version: String,
    /// The launcher shows the features still being tried out (Settings, LAUNCHER: ENABLE
    /// EXPERIMENTAL FEATURES, shown while there are some); off, they are left out of it, and what
    /// they made before stays as it is. Off by default: they ship before they are ready for
    /// everyone, for testers to try early. (Kept while none is being tried, for the next.)
    pub experimental_features: bool,
}

impl Default for Launcher {
    fn default() -> Self {
        Self {
            on_play: OnPlay::default(),
            skip_intro: false,
            seasonal_effects: true,
            seasonal_theme: SeasonalTheme::default(),
            themed_cursor: true,
            battle_pictures: true,
            window: None,
            maximized: false,
            seen_version: String::new(),
            experimental_features: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SeasonalTheme {
    #[default]
    Automatic,
    Christmas,
    NewYear,
    Halloween,
}

/// What the launcher does once the game has started.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum OnPlay {
    /// Stays as it is (the game comes up in front of it).
    #[default]
    Stay,
    /// Goes down to the taskbar, and comes back up when the game ends.
    Minimise,
    /// Closes.
    Close,
}

/// The launcher's update check.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Updates {
    /// Ask the update source for a newer version when the launcher starts.
    pub check: bool,
    /// The update source (a TOML file with `version` and `url`, or a GitHub "latest
    /// release" API address); empty: the build's own.
    pub url: String,
}

impl Default for Updates {
    fn default() -> Self {
        Updates { check: true, url: String::new() }
    }
}

/// Single-player campaign progress. Kept in its own file (`progress.toml`) so the launcher,
/// which rewrites `config.toml`, can never clobber it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CampaignProgress {
    /// So many missions are won one after another from the first on, per campaign (by campaign file stem).
    pub completed: std::collections::BTreeMap<String, usize>,
    /// Those won beyond them (by their numbers from 0): a campaign may be played out of order.
    pub ahead: std::collections::BTreeMap<String, std::collections::BTreeSet<usize>>,
    /// The mission won last in each campaign: it goes on from there ([`Self::next`]).
    pub last: std::collections::BTreeMap<String, usize>,
    /// Every mission of every campaign is open to play, whatever was won (UNLOCK ALL MISSIONS, among the cheats).
    pub all_missions: bool,
    /// Last difficulty chosen ("Easy", "Medium", "Hard").
    pub difficulty: String,
    /// Tutorial lessons completed (by index).
    pub tutorials: Vec<u8>,
    /// Scenario records, by the scenario's id.
    pub scenarios: std::collections::BTreeMap<String, ScenarioRecord>,
}

/// A scenario's record: the difficulties it was won on, and the best time on each (seconds:
/// the fastest win; for an endless one, the longest held).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScenarioRecord {
    pub won: Vec<String>,
    pub best: std::collections::BTreeMap<String, u32>,
}

impl CampaignProgress {
    /// Whether a campaign's mission (by its number from 0) has been won.
    pub fn is_won(&self, campaign: &str, mission: usize) -> bool {
        self.completed.get(campaign).is_some_and(|&won| mission < won) || self.ahead.get(campaign).is_some_and(|won| won.contains(&mission))
    }

    /// Whether it is open to play: a campaign's first mission is, each one won, and the one after it; all are with
    /// [`Self::all_missions`].
    pub fn is_open(&self, campaign: &str, mission: usize) -> bool {
        self.all_missions || mission == 0 || self.is_won(campaign, mission) || self.is_won(campaign, mission - 1)
    }

    /// How many of a campaign's missions have been won.
    pub fn won(&self, campaign: &str) -> usize {
        self.completed.get(campaign).map_or(0, |&won| won) + self.ahead.get(campaign).map_or(0, |won| won.len())
    }

    /// The mission a campaign of so many goes on with: the first not won after the one won last, else the first not won.
    /// None once all of them are.
    pub fn next(&self, campaign: &str, missions: usize) -> Option<usize> {
        let from = self.last.get(campaign).map_or(0, |last| last + 1).min(missions);
        (from..missions).chain(0..from).find(|&mission| !self.is_won(campaign, mission))
    }

    /// The campaigns a mission has been won of.
    pub fn campaigns(&self) -> impl Iterator<Item = &String> {
        self.completed.keys().filter(|campaign| self.won(campaign) > 0)
    }

    /// Records a mission won. (What was won before stays won, in whatever order.)
    pub fn complete(&mut self, campaign: &str, mission: usize) {
        self.last.insert(campaign.to_string(), mission);
        if self.is_won(campaign, mission) {
            return;
        }
        let won = self.completed.entry(campaign.to_string()).or_insert(0);
        let ahead = self.ahead.entry(campaign.to_string()).or_default();
        ahead.insert(mission);
        // (Those that now follow on from the ones before them.)
        while ahead.remove(won) {
            *won += 1;
        }
        if ahead.is_empty() {
            self.ahead.remove(campaign);
        }
    }

    /// Notes a scenario played to its end on a difficulty ("easy", "normal", "hard"), won or
    /// lost after `secs`: an endless one keeps the longest time held, the others the fastest
    /// win. Returns whether that is a new best.
    pub fn record_scenario(&mut self, id: &str, difficulty: &str, won: bool, secs: u32, endless: bool) -> bool {
        let r = self.scenarios.entry(id.to_string()).or_default();
        if won && !r.won.iter().any(|d| d == difficulty) {
            r.won.push(difficulty.to_string());
        }
        if !won && !endless {
            return false;
        }
        let best = r.best.get(difficulty).copied();
        let better = match best {
            None => true,
            Some(b) if endless => secs > b,
            Some(b) => secs < b,
        };
        if better {
            r.best.insert(difficulty.to_string(), secs);
        }
        better
    }

    /// Records a completed tutorial lesson.
    pub fn complete_tutorial(&mut self, lesson: usize) {
        let lesson = lesson.min(u8::MAX as usize) as u8;
        if !self.tutorials.contains(&lesson) {
            self.tutorials.push(lesson);
            self.tutorials.sort_unstable();
        }
    }

    pub fn path() -> PathBuf {
        player_data_dir().join("progress.toml")
    }

    /// Loads progress; a missing or unreadable file means a fresh start.
    pub fn load() -> CampaignProgress {
        read_patiently(&Self::path()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        write_atomic(&Self::path(), &toml::to_string_pretty(self).map_err(std::io::Error::other)?)
    }

    /// Apply completed activity to the latest progress under a stable file lock.
    /// Callers retain operations rather than a stale whole-file snapshot while retrying.
    /// Unreadable progress is preserved and reported instead of being reset.
    pub fn update_at(path: &Path, update: impl FnOnce(&mut Self)) -> std::io::Result<Self> {
        let _transaction = lock_settings(path)?;
        let mut progress = match read_patiently(path) {
            Ok(text) => toml::from_str::<Self>(&text).map_err(std::io::Error::other)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error),
        };
        update(&mut progress);
        write_atomic(path, &toml::to_string_pretty(&progress).map_err(std::io::Error::other)?)?;
        Ok(progress)
    }
}

/// Writes a file via a temporary name and a rename, so readers never see half a file and a
/// crash mid-write keeps the previous version.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic_bytes(path, text.as_bytes())
}

/// Binary counterpart used by saved battles and map files. Each writer owns its
/// exclusively created temporary file, including across simultaneous game processes.
pub fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let filename = path.file_name().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "settings path has no file name"))?;
    // Launcher and game can save at once. A shared config.tmp lets one writer
    // replace another's unfinished contents or remove its temporary file. Exclusive
    // creation also skips abandoned files from an earlier process with the same PID.
    let (tmp, mut file) = loop {
        let mut name = filename.to_os_string();
        name.push(format!(".{}-{}.tmp", std::process::id(), NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        let tmp = path.with_file_name(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(file) => break (tmp, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // Same-directory rename retains atomic replacement. Windows can briefly deny
        // replacement while another writer or a file scanner has the destination open.
        // Retrying publication keeps this writer's complete, already-synced temp intact.
        publish_atomic(&tmp, path)
    })();
    if result.is_err() { let _ = std::fs::remove_file(&tmp); }
    result
}

/// Puts the finished file `from` in the place of `to`, patient with a program that has `to` open.
pub(crate) fn publish_atomic(from: &Path, to: &Path) -> std::io::Result<()> {
    patiently(|| std::fs::rename(from, to), |error| {
        // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION.
        // Actual permissions and wrong-kind destinations cannot heal by waiting.
        matches!(error.raw_os_error(), Some(5 | 32 | 33)) && !std::fs::metadata(to).is_ok_and(|m| m.is_dir() || m.permissions().readonly())
    })
}

/// Opens `path` to read it, patient with a program that keeps it to itself for a moment: a virus scanner, a
/// backup, the game or the launcher putting a new one in its place. (What waiting cannot mend, a permission
/// too, fails at once.)
pub(crate) fn open_patiently(path: &Path) -> std::io::Result<std::fs::File> {
    // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION.
    patiently(|| std::fs::File::open(path), |error| matches!(error.raw_os_error(), Some(32 | 33)))
}

fn read_patiently(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut text = String::new();
    open_patiently(path)?.read_to_string(&mut text)?;
    Ok(text)
}

/// How long a file that another program holds is waited for. (Longer in the tests: on a busy computer the
/// thread that lets go of it may itself have to wait for a processor.)
const PATIENCE: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 20_000 } else { 500 });

/// Does `act`; on Windows, where a file another program has open can be refused to everyone else, again and
/// again for up to half a second ([`PATIENCE`]) while it fails of what `passes` by itself.
fn patiently<T>(mut act: impl FnMut() -> std::io::Result<T>, passes: impl Fn(&std::io::Error) -> bool) -> std::io::Result<T> {
    use std::time::{Duration, Instant};
    let deadline = Instant::now() + PATIENCE;
    let mut delay = Duration::from_millis(1);
    loop {
        match act() {
            Err(error) if cfg!(windows) && passes(&error) && Instant::now() < deadline => {
                std::thread::sleep(delay.min(deadline.saturating_duration_since(Instant::now())));
                delay = (delay * 2).min(Duration::from_millis(25));
            }
            done => return done,
        }
    }
}

/// Why a config file could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    Missing,
    Unreadable(std::io::Error),
    Invalid(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Missing => write!(f, "no settings file yet"),
            LoadError::Unreadable(e) => write!(f, "settings file unreadable: {e}"),
            LoadError::Invalid(e) => write!(f, "settings file invalid: {e}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum WindowMode {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

/// When units show health bars (selected and hovered units always do).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum HealthBars {
    /// Our damaged units and every nanoframe, when zoomed in.
    #[default]
    Auto,
    /// Every damaged unit in sight, and every nanoframe, at any zoom.
    Damaged,
    /// Only selected and hovered units.
    Selected,
}

/// Which ranges show round the selected units, the building being placed and the unit the
/// pointer rests on (on the battlefield and the minimap).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RangeOverlays {
    /// What they reach with their weapons, sight, radar, sonar, jammers and missile defence.
    #[default]
    All,
    /// Their radar, sonar and jammers' reach only.
    Sensors,
    /// None.
    Off,
}

/// How the game's menus look (Options, INTERFACE: MENU THEME).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum MenuTheme {
    /// TA Reborn's own: its plates and conduits, its wall or its film behind the title menu.
    #[default]
    Reborn,
    /// Supreme Commander: Forged Alliance's: its colours, its pictures behind the menus, its
    /// panels' border art, its interface sounds and its menu music, from the mod
    /// `supcom-menus` the launcher makes of the player's own copy (TA Reborn's own where it is not
    /// installed and on). The layouts and the widgets' shapes stay TA Reborn's.
    ForgedAlliance,
}

/// What stands behind the game's title menu.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum MenuBackdrop {
    /// The wall that both sides' signs stand out of; left alone a while, the menu steps aside and the
    /// film plays.
    #[default]
    Wall,
    /// A film: short scenes staged on TA Reborn's own worlds, cut together.
    Film,
    /// A battle between computer players, as it plays.
    Battle,
}

impl MenuBackdrop {
    /// (Not written down then: whoever never chose follows what the game comes with.)
    fn as_it_comes(&self) -> bool { *self == Self::default() }
}

/// When the coach gives advice in battle (a store running dry, a factory waiting, the
/// Commander in danger).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Coach {
    /// In a profile's first few battles.
    #[default]
    FirstBattles,
    Always,
    Off,
}

/// Whether the cards over the build menu's pictures show, and how soon.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BuildTooltips {
    /// As soon as the pointer is on a picture.
    #[default]
    Instant,
    /// Once it has rested there for as long as every other hint in battle waits (0.8 s).
    Rested,
    /// Never.
    Off,
}

/// Which mouse button gives orders in battle.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum OrderButton {
    /// The left button selects, the right one moves, attacks, repairs... by context.
    #[default]
    Right,
    /// TA's original interface: the left button selects and gives orders, the right one
    /// clears the selection (and cancels a pending order).
    Left,
}

/// How units move in the battles a player sets up (a skirmish's own rules may have it the other way; the campaigns'
/// missions always play as in 1997).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Movement {
    /// Groups march in formation, and units make way for each other.
    #[default]
    Modern,
    /// As in Total Annihilation: each unit finds its own way, and they queue where it is narrow.
    Classic,
}

/// How a unit taken control of in the first-person view (E) is driven.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Driving {
    /// W goes where the player looks, A and D to either side of it and S back from it, the unit
    /// turning itself that way; a walker (and a unit whose guns cannot turn) faces where they look
    /// standing too.
    #[default]
    WhereYouLook,
    /// A tank's: W and S along the hull, A and D turn it; the mouse aims the guns alone.
    Tank,
}

/// How the right button opens the radial menu on one of your units (a middle click on the unit
/// opens it whichever this is, and a controller's B is the right button).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RadialOpens {
    /// A right-click where it would give no order (nothing selected, or the unit in the
    /// selection; with the left button giving orders, any time), or the button held on the unit
    /// with the pointer still.
    #[default]
    ClickOrHold,
    /// Only the button held on the unit, the pointer still: a right-click keeps its other uses.
    Hold,
}

/// The world mirrored in the water (perspective camera), and at what resolution.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Reflections {
    /// The water reflects only the sky.
    Off,
    /// At half the screen resolution.
    #[default]
    Half,
    /// At the full screen resolution.
    Full,
}

/// The time of day over the battlefield (modern camera; the classic view keeps TA's light).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TimeOfDay {
    /// TA's own light, the light its maps are painted for.
    #[default]
    TaDay,
    Dawn,
    Dusk,
    Night,
    /// A day and a night pass every [`TimeOfDay::CYCLE_MINUTES`] minutes of play.
    Cycle,
}

impl TimeOfDay {
    /// Minutes of play a day and a night take in the cycle.
    pub const CYCLE_MINUTES: f32 = 20.0;

    /// The clock (hours) a fixed time of day shows; `None` for TA's own light and the cycle.
    pub fn fixed_hours(self) -> Option<f32> {
        match self {
            TimeOfDay::Dawn => Some(6.4),
            TimeOfDay::Dusk => Some(17.75),
            TimeOfDay::Night => Some(0.0),
            TimeOfDay::TaDay | TimeOfDay::Cycle => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CameraStyle {
    /// Perspective camera with free rotation and tilt.
    #[default]
    Modern,
    /// TA's original oblique projection.
    Classic,
}

/// How units and buildings are drawn, or worlds, each on its own; independent of camera and quality.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArtStyle {
    /// Original TA designs with richer source-faithful geometry and materials.
    Reborn,
    /// Richer detail following the original silhouettes and colours.
    Classic,
}

impl ArtStyle {
    /// How units and buildings come.
    pub const UNITS: ArtStyle = ArtStyle::Reborn;
    /// How worlds come.
    pub const WORLDS: ArtStyle = ArtStyle::Reborn;

    fn as_units_come(&self) -> bool { *self == Self::UNITS }

    fn as_worlds_come(&self) -> bool { *self == Self::WORLDS }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

/// A graphics level: the options it sets together (see [`Preset::apply`]).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Preset {
    /// Picked for the graphics card when the game first starts.
    #[default]
    Auto,
    /// For integrated graphics and older cards: no extra passes, the scene drawn at 75% of
    /// the window's resolution.
    Low,
    Medium,
    High,
    Ultra,
    /// The options were set one by one.
    Custom,
}

/// What kind of graphics device the game runs on (for [`Preset::for_gpu`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuKind {
    /// A software renderer (WARP, llvmpipe).
    Software,
    Integrated,
    Discrete,
    Other,
}

/// How many of Apple's base chips' graphics one named `lowercase` stands for (its Pro chips
/// have about twice their graphics cores, its Max chips four times, its Ultras eight); 1 for
/// any other.
fn apple_class(lowercase: &str) -> f64 {
    if !lowercase.starts_with("apple") {
        1.0
    } else if lowercase.contains("ultra") {
        8.0
    } else if lowercase.contains(" max") {
        4.0
    } else if lowercase.contains(" pro") {
        2.0
    } else {
        1.0
    }
}

impl Preset {
    /// The levels a player picks from.
    pub const LEVELS: [Preset; 4] = [Preset::Low, Preset::Medium, Preset::High, Preset::Ultra];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Auto => "AUTO",
            Preset::Low => "LOW",
            Preset::Medium => "MEDIUM",
            Preset::High => "HIGH",
            Preset::Ultra => "ULTRA",
            Preset::Custom => "CUSTOM",
        }
    }

    /// The level for a graphics device: High on dedicated cards and Apple's Max and Ultra
    /// chips, Medium on recent integrated graphics and the Steam Deck, Low on older ones and
    /// software renderers.
    pub fn for_gpu(kind: GpuKind, name: &str) -> Preset {
        let n = name.to_ascii_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
        match kind {
            GpuKind::Software => Preset::Low,
            // The Steam Deck's graphics, of the Radeon 660M's class, however its driver reports
            // them (Windows on a Deck gives them a gigabyte of their own: a dedicated card's).
            _ if hardware::steam_deck_gpu(&n) => Preset::Medium,
            GpuKind::Integrated if apple_class(&n) >= 4.0 => Preset::High,
            // Iris Xe, Arc and the Radeon 600M-800M series are fast enough for Medium.
            GpuKind::Integrated if has(&["xe graphics", "arc(", "arc graphics", "610m", "660m", "680m", "740m", "760m", "780m", "880m", "890m", "8060s", "apple"]) => Preset::Medium,
            GpuKind::Integrated => Preset::Low,
            // Entry-level dedicated cards of their day.
            GpuKind::Discrete if has(&["geforce gt ", "geforce mx", "geforce 9", "geforce 7", "radeon r5", "radeon r7", "radeon hd"]) => Preset::Medium,
            GpuKind::Discrete => Preset::High,
            GpuKind::Other => Preset::Medium,
        }
    }

    /// On integrated graphics (Intel's, AMD's and Apple's, which share the computer's memory),
    /// the most pixels this level draws the battlefield at: 1080p's (1440p's at Ultra); twice
    /// that on Apple's Pro chips, four times on its Max chips and eight on its Ultras (a level's
    /// own render scale may draw fewer still: Low's 75%). A Mac's Retina screen has 2.7 to 3.7
    /// times 1080p's pixels, more than such graphics draw the battlefield at in time (an M5
    /// MacBook Air played on Low alone); the interface keeps the screen's own sharpness. None
    /// on other graphics, Auto and Custom.
    pub fn pixel_budget(self, kind: GpuKind, name: &str) -> Option<f64> {
        if kind != GpuKind::Integrated {
            return None;
        }
        let pixels = match self {
            Preset::Low | Preset::Medium | Preset::High => 1920.0 * 1080.0,
            Preset::Ultra => 2560.0 * 1440.0,
            Preset::Auto | Preset::Custom => return None,
        };
        Some(pixels * apple_class(&name.to_ascii_lowercase()))
    }

    /// The render scale this level sets ([`Preset::apply`]), before fitting it to a screen.
    pub fn render_scale(self) -> Option<f32> {
        match self {
            Preset::Low => Some(0.75),
            Preset::Medium | Preset::High | Preset::Ultra => Some(1.0),
            Preset::Auto | Preset::Custom => None,
        }
    }

    /// Sets the options of this level (Auto and Custom leave them as they are). A battle in TA's own painted light stays
    /// in it ([`Graphics::unlit`]): a level is how much the computer draws, not what the player wants to see.
    pub fn apply(self, g: &mut Graphics) {
        let (msaa, shadows, effects) = match self {
            Preset::Low => (1, Quality::Low, Quality::Low),
            Preset::Medium => (2, Quality::Medium, Quality::Medium),
            Preset::High => (4, Quality::High, Quality::High),
            Preset::Ultra => (8, Quality::Ultra, Quality::Ultra),
            Preset::Auto | Preset::Custom => return,
        };
        let Some(scale) = self.render_scale() else { return };
        let at_least = |level: Preset| self as u8 >= level as u8;
        g.msaa = msaa;
        g.shadows = shadows;
        g.effects = effects;
        g.render_scale = scale;
        if g.unlit() {
            return;
        }
        g.bloom = at_least(Preset::Medium);
        g.weather = at_least(Preset::Medium);
        g.cloud_shadows = at_least(Preset::Medium);
        g.hd_surfaces = at_least(Preset::Medium);
        g.trees_3d = at_least(Preset::Medium);
        g.ambient_occlusion = at_least(Preset::High);
        g.heat_haze = at_least(Preset::High);
        g.water_reflections = match self {
            Preset::Ultra => Reflections::Full,
            Preset::High => Reflections::Half,
            _ => Reflections::Off,
        };
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Graphics {
    /// The level the options below were last set to; Custom once one was changed on its own.
    /// (Settings files from before presets keep their options: Custom.)
    #[serde(default = "custom_preset")]
    pub preset: Preset,
    /// The graphics card the game last started on (shown in the launcher).
    pub gpu: String,
    pub width: u32,
    pub height: u32,
    pub window_mode: WindowMode,
    pub vsync: bool,
    /// 1, 2, 4 or 8.
    pub msaa: u32,
    pub shadows: Quality,
    /// How deep the shadows are (0..1, both cameras): 0 the soft shade of before, 1 dark
    /// and sharp-edged. Not part of the graphics levels: a matter of taste.
    pub shadow_depth: f32,
    pub effects: Quality,
    pub bloom: bool,
    /// 0 = original art only; up to 1.5 = strong dynamic relighting of slopes.
    pub terrain_relight: f32,
    pub camera: CameraStyle,
    /// How units and buildings are drawn; kept when performance presets or camera mode change. (Written
    /// down only when it is not how the game comes: a version that comes with the other one then brings
    /// it to every player who never chose.)
    #[serde(skip_serializing_if = "ArtStyle::as_units_come")]
    pub unit_style: ArtStyle,
    /// How worlds are: their ground, what grows and lies on it, the colour of it all. (Kept and written
    /// down as `unit_style` is.)
    #[serde(skip_serializing_if = "ArtStyle::as_worlds_come")]
    pub world_style: ArtStyle,
    /// The one style up to 1.1.6, of units and worlds alike: read once ([`Graphics::part_styles`]).
    #[doc(hidden)]
    #[serde(rename = "art_style", skip_serializing_if = "Option::is_none")]
    pub old_art_style: Option<ArtStyle>,
    /// Local cosmetic pack for your units and allies. Loaded on launch; presets keep it.
    pub unit_skin: String,
    /// Enemy pack; empty follows `unit_skin`, preserving older global skin preferences.
    pub enemy_unit_skin: String,
    /// Frame rate cap when vsync is off (0 = unlimited).
    pub fps_limit: u32,
    /// With another window in front the game draws 30 frames a second (minimised, it draws
    /// none either way).
    pub save_power_in_background: bool,
    /// Weather over the battlefield (snow, embers, dust...).
    pub weather: bool,
    /// Soft shading where units, buildings and trees meet the ground, and in the creases
    /// of the terrain.
    pub ambient_occlusion: bool,
    /// The drifting clouds' shadows on the battlefield (perspective camera).
    pub cloud_shadows: bool,
    /// Hot air shimmering over explosions, fires and lava.
    pub heat_haze: bool,
    /// Shores, units, ships and explosions mirrored in the water.
    pub water_reflections: Reflections,
    /// HD surfaces (perspective camera): up close the ground's dithered pixels give way to
    /// smooth colour with fine grain and relief, and units gain worn edges, battle damage,
    /// reflections on metal and glowing lights.
    pub hd_surfaces: bool,
    /// 3D trees and rocks (modern camera): close to the ground TA Reborn's own models of trees,
    /// bushes and rocks stand in for TA's painted ones, swaying in the wind and casting shadows.
    pub trees_3d: bool,
    /// The battlefield is drawn at this fraction of the window's resolution (0.5 to 1) and
    /// scaled up; the interface stays sharp.
    pub render_scale: f32,
    /// The time of day (modern camera): TA's own light, dawn, dusk, night, or a cycle.
    pub time_of_day: TimeOfDay,
    /// Ray-traced shadows and ambient occlusion of units and buildings (modern camera; graphics
    /// cards with hardware ray tracing). Not part of the graphics levels; taken up when the game
    /// starts.
    pub ray_tracing: bool,
    /// Whether the graphics card the game last started on traces rays in hardware.
    pub gpu_ray_tracing: bool,
    /// TA's intro movies play on a CRT in a bedroom at night (off: full screen).
    pub intro_room: bool,
    /// The ground in the wind (modern camera, close up): grass waving, sand streaming, snow
    /// drifting. Only with HD surfaces and High or Ultra effects, and still with reduced motion;
    /// not part of the graphics levels (a matter of taste: those levels have it as their effects
    /// allow).
    pub ground_life: bool,
    /// A hit throws its sparks on along the way its shot was flying, out of the far side of what
    /// it struck, so a burst shows where it came from (off: every blast sprays its sparks every
    /// way, as before). Not part of the graphics levels: a matter of taste.
    pub directional_impacts: bool,
    /// The frame rate, and a frame's milliseconds, in a corner of the battlefield.
    pub show_frame_rate: bool,
    /// The game has fitted the level's render scale to its screen and graphics once
    /// ([`Graphics::fit_render_scale_once`]): at its first start, or the first after the update
    /// that brought the fitting.
    pub scale_fitted: bool,
    /// The first start has set the game up for this computer ([`Config::set_up_for`]: the
    /// screen's size, full screen, on a handheld the interface's scale). The level may be Auto
    /// after it: on Linux, where the first start knows no graphics card, the game picks it from
    /// the card it opens, as it does a level put back to Auto in the options, the rest left as
    /// the player has it. (Files from before the mark have a level of their own.)
    pub set_up: bool,
}

fn custom_preset() -> Preset {
    Preset::Custom
}

impl Graphics {
    /// Older settings' one style taken for what it was: Enhanced Classic, the player's own choice, holds
    /// for units and worlds; Reborn, which is how the game came, gives way to how it comes now.
    fn part_styles(&mut self) {
        if self.old_art_style.take() == Some(ArtStyle::Classic) {
            (self.unit_style, self.world_style) = (ArtStyle::Classic, ArtStyle::Classic);
        }
    }

    pub fn enemy_skin(&self) -> &str {
        if self.enemy_unit_skin.is_empty() { &self.unit_skin } else { &self.enemy_unit_skin }
    }

    /// The options a level sets ([`Preset::apply`]).
    fn level_options(&self) -> [u32; 12] {
        [
            self.msaa,
            self.shadows as u32,
            self.effects as u32,
            self.render_scale.to_bits(),
            self.bloom.into(),
            self.weather.into(),
            self.cloud_shadows.into(),
            self.hd_surfaces.into(),
            self.trees_3d.into(),
            self.ambient_occlusion.into(),
            self.heat_haze.into(),
            self.water_reflections as u32,
        ]
    }

    /// Whether the options a level sets ([`Preset::apply`]) differ between the two.
    pub fn level_options_differ(&self, other: &Graphics) -> bool {
        self.level_options() != other.level_options()
    }

    /// The level whose options are nearest to these: Custom's, the one it was changed from. Auto as long
    /// as none is picked.
    pub fn nearest_level(&self) -> Preset {
        if self.preset == Preset::Auto {
            return Preset::Auto;
        }
        let apart = |level: Preset| {
            let mut g = self.clone();
            level.apply(&mut g);
            self.level_options().into_iter().zip(g.level_options()).filter(|(a, b)| a != b).count()
        };
        Preset::LEVELS.into_iter().min_by_key(|&level| (apart(level), level != self.preset)).unwrap_or(Preset::High)
    }

    /// The level the options match, or Custom. A render scale below the level's own still
    /// matches it: the level fitted to a screen of more pixels than its graphics draw
    /// ([`Graphics::fit_render_scale`]), or lowered for speed alone. So does a lower
    /// antialiasing: the benchmark recommends a level with no more of it than was tested
    /// ([`benchmark::Recommendation`]), and a player who lowers it by hand keeps the level's name.
    /// (The levels differ by their shadows and effects too, so neither takes one for another.)
    pub fn matching_preset(&self) -> Preset {
        Preset::LEVELS
            .into_iter()
            .find(|&p| {
                let mut g = self.clone();
                p.apply(&mut g);
                g.render_scale = self.render_scale.min(g.render_scale);
                g.msaa = self.msaa.min(g.msaa);
                g == *self
            })
            .unwrap_or(Preset::Custom)
    }

    /// The pixels of the game's picture with these settings: the screen's own in full screen
    /// (`native`, when known), else the window's.
    pub fn picture_pixels(&self, native: Option<(u32, u32)>) -> u64 {
        let (w, h) = match (self.window_mode, native) {
            (WindowMode::Borderless | WindowMode::Fullscreen, Some(native)) => native,
            _ => (self.width, self.height),
        };
        w as u64 * h as u64
    }

    /// Sets the render scale of the level the options are at ([`Graphics::preset`]) for a
    /// picture of `pixels` on graphics of `kind` named `name`: the level's own, or as much less
    /// as draws the battlefield at no more than the level's [`Preset::pixel_budget`] there (on
    /// the options' steps of 5%, half at the least). Other levels and graphics: as it is.
    pub fn fit_render_scale(&mut self, kind: GpuKind, name: &str, pixels: u64) {
        let (Some(budget), Some(own)) = (self.preset.pixel_budget(kind, name), self.preset.render_scale()) else { return };
        let fitted = (budget / pixels.max(1) as f64).sqrt() as f32;
        let stepped = (fitted * 20.0 + 1e-3).floor() / 20.0;
        let lo = *limits::RENDER_SCALE.start();
        self.render_scale = stepped.clamp(lo, own);
    }

    /// Once for the settings ([`Graphics::scale_fitted`]), as the game starts with its window
    /// and device: [`Graphics::fit_render_scale`], where the render scale is the level's own (a
    /// scale set by hand, and Custom, are kept). The launcher picks the first level before the
    /// game has a window, and on a Mac without knowing the screen; settings from before the
    /// fitting are fitted too. True when the settings changed (if only the mark).
    pub fn fit_render_scale_once(&mut self, kind: GpuKind, name: &str, pixels: u64) -> bool {
        if self.scale_fitted {
            return false;
        }
        self.scale_fitted = true;
        if self.preset.render_scale() == Some(self.render_scale) {
            self.fit_render_scale(kind, name, pixels);
        }
        true
    }
}

impl Default for Graphics {
    fn default() -> Self {
        Graphics {
            preset: Preset::Auto,
            gpu: String::new(),
            width: 1600,
            height: 900,
            window_mode: WindowMode::Windowed,
            vsync: true,
            msaa: 4,
            shadows: Quality::High,
            effects: Quality::High,
            bloom: true,
            terrain_relight: 0.35,
            shadow_depth: 0.0,
            camera: CameraStyle::Modern,
            unit_style: ArtStyle::UNITS,
            world_style: ArtStyle::WORLDS,
            old_art_style: None,
            unit_skin: "reborn".to_string(),
            enemy_unit_skin: String::new(),
            fps_limit: 0,
            save_power_in_background: true,
            weather: true,
            ambient_occlusion: true,
            cloud_shadows: true,
            heat_haze: true,
            water_reflections: Reflections::Half,
            hd_surfaces: true,
            trees_3d: true,
            render_scale: 1.0,
            time_of_day: TimeOfDay::TaDay,
            ray_tracing: false,
            gpu_ray_tracing: false,
            intro_room: true,
            ground_life: true,
            directional_impacts: true,
            show_frame_rate: false,
            scale_fitted: false,
            set_up: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Audio {
    /// Linear gains in 0..=1.
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub voice: f32,
    /// Maximum simultaneous sound effects.
    pub max_voices: u32,
    /// The player's own music: how it plays with TA's.
    pub user_music: UserMusic,
    /// Another folder of the player's music, besides `music` in the settings folder.
    pub music_folder: Option<PathBuf>,
    /// The launcher plays TA's interface sounds.
    pub launcher_sounds: bool,
    /// The launcher plays TA's calmer music, quietly: at this share of the music volume.
    pub launcher_music: bool,
    pub launcher_music_volume: f32,
    /// The jukebox: the next track at random (else the playlist's next), and each track again
    /// once it has played to its end.
    pub music_shuffle: bool,
    pub music_repeat: bool,
    /// The game is silent while another window is in front.
    pub mute_in_background: bool,
    /// Units answer when selected and given orders (TA's select, ok and can't); off: they keep
    /// quiet, while alerts, the self-destruct count, briefings and the tutorial still speak.
    pub unit_replies: bool,
    /// Whose music plays in the menus and battles: Total Annihilation's, Supreme Commander:
    /// Forged Alliance's (imported from the player's own copy), both, or by the side commanded.
    pub soundtrack: Soundtrack,
}

impl Default for Audio {
    fn default() -> Self {
        Audio {
            master: 0.8,
            music: 0.6,
            effects: 0.9,
            voice: 1.0,
            max_voices: 64,
            user_music: UserMusic::Mixed,
            music_folder: None,
            launcher_sounds: true,
            launcher_music: true,
            launcher_music_volume: 0.45,
            music_shuffle: true,
            music_repeat: false,
            mute_in_background: false,
            unit_replies: true,
            soundtrack: Soundtrack::TotalAnnihilation,
        }
    }
}

/// Whose music plays: TA's own; the other soundtracks' (`ForgedAlliance`, kept by that name in
/// the settings: Forged Alliance's, imported in the launcher from the player's own copy, and the
/// mods', `ta_data::soundtrack`; their menu, building and battle themes and their briefings'
/// music, their victory and defeat where they have them, TA's kept where they have none of a
/// part); both mixed; or by side: those for the side the player commands (Forged Alliance's for
/// its factions, UEF, Cybran, Aeon, Seraphim; a mod's for the sides its list names), TA's
/// otherwise and in the menus. Without another soundtrack installed, TA's plays whatever the
/// choice.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Soundtrack {
    #[default]
    TotalAnnihilation,
    /// The other soundtracks, in TA's place (the settings' name of the days when Forged
    /// Alliance's was the only one).
    ForgedAlliance,
    Both,
    BySide,
}

/// How the player's own music plays (the jukebox): not at all, mixed in with TA's, or in its
/// place. TA's victory and defeat stay.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum UserMusic {
    Off,
    #[default]
    Mixed,
    Only,
}

/// The audio files the player's music is in: MP3, Ogg, FLAC, WAV, M4A.
pub const MUSIC_EXTENSIONS: [&str; 6] = ["mp3", "ogg", "flac", "wav", "m4a", "aac"];

/// The folders the player's music is looked for in: `music` in the settings folder, and the
/// one chosen.
pub fn music_folders(audio: &Audio) -> Vec<PathBuf> {
    let mut out = vec![config_dir().join("music")];
    if let Some(dir) = audio.music_folder.clone().filter(|d| !out.contains(d)) {
        out.push(dir);
    }
    out
}

/// The player's music files, in those folders and the folders inside them (sorted by path).
pub fn music_files(audio: &Audio) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 4 {
                    walk(&p, depth + 1, out);
                }
            } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| MUSIC_EXTENSIONS.iter().any(|m| x.eq_ignore_ascii_case(m))) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for dir in music_folders(audio) {
        walk(&dir, 0, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mods {
    /// Enabled mod ids in user-chosen load order (later entries win), in lower case as mods'
    /// own are read (`ta_vfs::mods::ModManifest::id`), each once.
    #[serde(deserialize_with = "mod_ids")]
    pub enabled: Vec<String>,
    /// Extra folder to scan for mods besides `<app dir>/mods` and `<config dir>/mods`.
    pub extra_dir: Option<PathBuf>,
    /// Mods the player hid from the launcher's Mods library (ids as `enabled`'s): the
    /// catalogue's offers of no interest to them, or any of their own. Hiding only takes a mod
    /// out of the library's lists and counts: one installed stays installed, and one that is on
    /// still loads (the load order lists it).
    #[serde(deserialize_with = "mod_ids")]
    pub hidden: Vec<String>,
    /// Load orders the player saved by name (the Mods page's SAVE AS SET…), to come back to: each
    /// its mods in order, as `enabled`'s.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<ModSet>,
    /// The mods that come with TA Reborn (`ta_vfs::mods::bundled_dir`) these settings have turned
    /// on once already ([`Mods::adopt`]), ids as `enabled`'s: one the player turned off since stays
    /// off.
    #[serde(deserialize_with = "mod_ids", skip_serializing_if = "Vec::is_empty")]
    pub offered: Vec<String>,
    /// Where the mods turned off stood in the load order, by id: turned on again, each goes back
    /// there, after a restart too.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub places: ModPlaces,
    /// The mods on last found in the extra folder ([`Mods::extra_dir`]), by id, with their names:
    /// while the folder is away (its drive unplugged, its share not there) they are told by name,
    /// and where they were.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub in_extra: BTreeMap<String, String>,
    /// The version of a mod the player rolled back from, by its id: that one is no longer counted
    /// as an update waiting, nor installed with the others, until another is out.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rolled_back: BTreeMap<String, String>,
    /// The mods' downloads lying in the mods folders that were installed from there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub downloads: Vec<InstalledDownload>,
    /// The mods found in the original game's folder whose offer to be added the player put away
    /// (ids as `enabled`'s).
    #[serde(deserialize_with = "mod_ids", skip_serializing_if = "Vec::is_empty")]
    pub put_away: Vec<String>,
}

/// Where a mod turned off stood in the load order ([`Mods::places`]): the mod before it then (None:
/// it was first) and its place, so that turned on again it goes back there.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ModPlace {
    pub after: Option<String>,
    pub index: usize,
}

/// The places of the mods turned off, by id.
pub type ModPlaces = BTreeMap<String, ModPlace>;

/// A mod's download in a mods folder that has been installed ([`Mods::downloads`]): the file as it
/// was then (another put in its place is another download), and the mods it brought.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct InstalledDownload {
    pub path: PathBuf,
    pub size: u64,
    /// When it was last written, in seconds since 1970.
    pub modified: u64,
    #[serde(deserialize_with = "mod_ids")]
    pub mods: Vec<String>,
}

impl InstalledDownload {
    /// The file at `path` as it is now, of the mods `mods`. None where there is none.
    pub fn of(path: &Path, mods: Vec<String>) -> Option<InstalledDownload> {
        let file = std::fs::metadata(path).ok()?;
        let modified = file.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |at| at.as_secs());
        Some(InstalledDownload { path: path.to_path_buf(), size: file.len(), modified, mods })
    }

    /// Whether the file at its path is still the one that was installed.
    pub fn still_there(&self) -> bool {
        InstalledDownload::of(&self.path, Vec::new()).is_some_and(|now| (now.size, now.modified) == (self.size, self.modified))
    }
}

impl Mods {
    /// Turns on, at the end of the load order, each of the mods that come with TA Reborn
    /// (`bundled`, their ids, those found) these settings have not turned on before, and notes
    /// them so ([`Mods::offered`]): a mod that comes with the game is on until the player turns it
    /// off, and stays off then, through every later version. Whether anything changed (the
    /// settings are to be saved then).
    pub fn adopt(&mut self, bundled: &[String]) -> bool {
        let mut changed = false;
        for id in bundled {
            let id = id.to_lowercase();
            if self.offered.contains(&id) {
                continue;
            }
            self.offered.push(id.clone());
            if !self.enabled.contains(&id) {
                self.enabled.push(id);
            }
            changed = true;
        }
        changed
    }
}

/// A load order saved by name ([`Mods::sets`]).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ModSet {
    pub name: String,
    /// Its mods in load order (later ones win), in lower case, each once.
    #[serde(deserialize_with = "mod_ids")]
    pub mods: Vec<String>,
}

/// The most mod sets kept, and the longest name one may have (in characters).
pub const MOD_SETS: usize = 64;
pub const MOD_SET_NAME: usize = 48;

impl Mods {
    /// The set named `name` (its letters in any case, spaces round it aside).
    pub fn set(&self, name: &str) -> Option<&ModSet> {
        let name = name.trim().to_lowercase();
        self.sets.iter().find(|set| set.name.trim().to_lowercase() == name)
    }

    /// The set whose mods are `enabled`, in its order, if one is.
    pub fn set_of(&self, enabled: &[String]) -> Option<&ModSet> {
        self.sets.iter().find(|set| set.mods == enabled)
    }

    /// Saves `mods` as the set `name` (trimmed, cut to [`MOD_SET_NAME`] characters), in place of
    /// one of that name, else after the others (the oldest going past [`MOD_SETS`]). False for a
    /// name of nothing.
    pub fn save_set(&mut self, name: &str, mods: &[String]) -> bool {
        let name: String = name.trim().chars().take(MOD_SET_NAME).collect();
        if name.is_empty() { return false; }
        let mut kept: Vec<String> = Vec::new();
        for id in mods.iter().map(|id| id.to_lowercase()) {
            if !kept.contains(&id) { kept.push(id); }
        }
        match self.sets.iter_mut().find(|set| set.name.trim().to_lowercase() == name.to_lowercase()) {
            Some(set) => { set.name = name; set.mods = kept; }
            None => {
                self.sets.push(ModSet { name, mods: kept });
                if self.sets.len() > MOD_SETS { self.sets.remove(0); }
            }
        }
        true
    }

    /// Forgets the set named `name`: where it was among the sets, and what it was, to put back.
    pub fn remove_set(&mut self, name: &str) -> Option<(usize, ModSet)> {
        let name = name.trim().to_lowercase();
        let at = self.sets.iter().position(|set| set.name.trim().to_lowercase() == name)?;
        Some((at, self.sets.remove(at)))
    }

    /// Puts a set forgotten back where it was ([`Mods::remove_set`]). Not over one saved under its
    /// name since.
    pub fn restore_set(&mut self, at: usize, set: ModSet) {
        if self.set(&set.name).is_none() { self.sets.insert(at.min(self.sets.len()), set); }
    }

    /// Whether the mod `id` is hidden from the library.
    pub fn is_hidden(&self, id: &str) -> bool {
        let id = id.to_lowercase();
        self.hidden.iter().any(|hidden| *hidden == id)
    }

    /// Hides the mod `id` from the library (once), or puts it back.
    pub fn set_hidden(&mut self, id: &str, hidden: bool) {
        let id = id.to_lowercase();
        self.hidden.retain(|other| *other != id);
        if hidden {
            self.hidden.push(id);
        }
    }
}

/// Mod ids as read from the settings: in lower case, each once, in the order first given.
fn mod_ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let mut ids: Vec<String> = Vec::new();
    for id in <Vec<String> as Deserialize>::deserialize(d)? {
        let id = id.to_lowercase();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

/// A multiplayer game joined lately: its address, and the battle's name as last seen.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RecentGame {
    pub address: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Gameplay {
    /// Per-player unit cap (TA: 250; TA Reborn supports far more).
    pub unit_limit: u32,
    /// How units move in new battles.
    pub movement: Movement,
    /// Game speed multiplier applied at start (1.0 = TA's 30 ticks per second).
    pub speed: f32,
    /// Edge-of-screen scrolling.
    pub edge_scroll: bool,
    pub scroll_speed: f32,
    pub player_name: String,
    /// Size of the interface (menus, HUD) relative to the system scale.
    pub ui_scale: f32,
    /// Single-player games save themselves every five minutes of game time.
    pub autosave: bool,
    pub health_bars: HealthBars,
    /// Which ranges the selected units (the building being placed, the unit pointed at) show.
    pub range_overlays: RangeOverlays,
    /// Whether the cards over the build menu's pictures show, and how soon.
    pub build_tooltips: BuildTooltips,
    /// Far out, each unit also shows as an icon in its owner's colour (strategic zoom); off: the
    /// units alone at every height.
    pub strategic_icons: bool,
    /// What stands over units in battle to help: IDLE over constructors and factories with nothing to do (an arrow to
    /// those out of view), the time left over what is being built.
    pub unit_marks: bool,
    /// TA's own animated cursors in battle (off: the system cursor).
    pub ta_cursors: bool,
    /// TA's 1997 in-game interface (side panel, resource bar, build menus) in place of
    /// the modern HUD.
    pub classic_interface: bool,
    pub minimalist_first_person: bool,
    /// How a unit taken control of in the first-person view is driven.
    pub driving: Driving,
    /// How fast the mouse turns the view in a unit (1: the game's own).
    pub look_sensitivity: f32,
    /// In a unit, the mouse (and a controller's right stick) pushed forward looks down.
    pub invert_look: bool,
    /// The classic interface's art and lettering in TA's own square pixels, enlarged as they
    /// are (off: smoothed for the screen, sharp at any size).
    pub classic_pixels: bool,
    /// A mod's interface theme in its battles: the HUD in the colours (and pictures and font) the
    /// mod gives it (off: TA Reborn's own always).
    pub mod_themes: bool,
    /// Player colours, health bars and map marks in colours that stay apart with colour
    /// blindness (units tinted to match).
    pub colour_blind: bool,
    /// Add colour-independent player numbers and relation marks to visible units.
    pub team_markers: bool,
    /// Navigate and click the battlefield pointer with the keyboard.
    pub keyboard_pointer: bool,
    /// Let an active screen reader announce selection changes and battle notices.
    pub screen_reader_announcements: bool,
    /// The tutorial reads its instructions and hints aloud.
    pub tutorial_voice: bool,
    /// Reduce decorative motion, camera shake and cockpit movement.
    pub reduced_motion: bool,
    /// Reduce bright combat flashes and pulsing warnings (not a photosensitivity guarantee).
    pub reduced_flashes: bool,
    /// Big blasts shake the view (TA's `+noshake` stops it for one battle; reduced motion leaves
    /// it out too).
    pub screen_shake: bool,
    /// Size of TA's battle cursor, independent of interface scaling.
    pub cursor_scale: f32,
    /// A black-and-white marker around the battle cursor's hotspot.
    pub high_contrast_cursor: bool,
    /// Multiplier for the time battle notices stay visible.
    pub message_duration: f32,
    /// The interface's language: a `lang/<code>.toml` file's code, "" for English.
    pub language: String,
    /// The address last typed and joined on the Multiplayer page ("" none yet).
    pub join_address: String,
    /// The port last hosted on (0: the game's own), and the battle's name then ("": the
    /// player's own, "Name's battle").
    pub host_port: u16,
    pub host_title: String,
    /// The games joined lately, the latest first.
    pub recent_games: Vec<RecentGame>,
    /// Gamepads (read at start).
    pub gamepad: bool,
    pub gamepad_deadzone: f32,
    pub gamepad_sensitivity: f32,
    /// Which mouse button gives orders.
    pub order_button: OrderButton,
    /// The radial menu: a ring of a unit's orders round the pointer, opened on one of your units
    /// (by the right button as [`Gameplay::radial_opens`] says, a middle click, a controller's B).
    /// On by default, as it has been since it came: a settings file without the key (written
    /// before it, or never changed) has it on, and only a `false` the player chose turns it off,
    /// for good.
    pub radial_menu: bool,
    /// How the right button opens the radial menu; a settings file from before the choice keeps
    /// what the button always did (a click or a hold).
    pub radial_opens: RadialOpens,
    /// In single-player battles the enemy's computer players talk: their greetings, taunts
    /// and answers come in as transmissions at the top left and stay on the chat (the ENEMY
    /// TRANSMISSIONS setting; off, they keep quiet from that moment, mid-battle too).
    pub ai_chatter: bool,
    /// When the coach gives advice in battle.
    pub coach: Coach,
    /// A tip at the start of each battle (a tip can be put away, and turns tips off from itself).
    pub start_tips: bool,
    /// The coach's advice the player asked never to hear again (the names it keeps them by).
    pub coach_muted: Vec<String>,
    /// Battles open the companion screen (the map and intel) on a second display, when there
    /// is one.
    pub companion: bool,
    /// The display the companion screen fills, by the name the system gives it (on Windows
    /// `\\.\DISPLAY2`); "" (or one not there, or the battle's own): another display than the
    /// battle's.
    pub companion_display: String,
    /// The player has been told once that a second display can show the companion screen (its
    /// key), at a battle's start: not again.
    pub companion_hint_shown: bool,
    /// What stands behind the title menu. (Written down when it is not what the game comes with.)
    #[serde(rename = "title_backdrop", skip_serializing_if = "MenuBackdrop::as_it_comes")]
    pub menu_backdrop: MenuBackdrop,
    /// What played there up to 1.1.6, before there was the wall: read once
    /// ([`Gameplay::take_old_backdrop`]).
    #[serde(rename = "menu_backdrop", skip_serializing_if = "Option::is_none")]
    pub old_menu_backdrop: Option<MenuBackdrop>,
    /// How the menus look.
    pub menu_theme: MenuTheme,
}

impl Gameplay {
    /// The battle behind the title menu, chosen before there was the wall, stays the player's; the film was how the
    /// game came then, and what it comes with now takes its place.
    fn take_old_backdrop(&mut self) {
        if self.old_menu_backdrop.take() == Some(MenuBackdrop::Battle) && self.menu_backdrop.as_it_comes() {
            self.menu_backdrop = MenuBackdrop::Battle;
        }
    }
}

impl Default for Gameplay {
    fn default() -> Self {
        Gameplay {
            unit_limit: 1500,
            movement: Movement::Modern,
            speed: 1.0,
            edge_scroll: true,
            scroll_speed: 1.0,
            player_name: "Commander".into(),
            ui_scale: 1.0,
            autosave: true,
            health_bars: HealthBars::Auto,
            range_overlays: RangeOverlays::All,
            build_tooltips: BuildTooltips::Instant,
            strategic_icons: true,
            unit_marks: true,
            ta_cursors: true,
            classic_interface: false,
            minimalist_first_person: false,
            driving: Driving::WhereYouLook,
            look_sensitivity: 1.0,
            invert_look: false,
            classic_pixels: false,
            mod_themes: true,
            colour_blind: false,
            team_markers: false,
            keyboard_pointer: false,
            screen_reader_announcements: true,
            tutorial_voice: true,
            reduced_motion: false,
            reduced_flashes: false,
            screen_shake: true,
            cursor_scale: 1.0,
            high_contrast_cursor: false,
            message_duration: 1.0,
            language: String::new(),
            join_address: String::new(),
            host_port: 0,
            host_title: String::new(),
            recent_games: Vec::new(),
            gamepad: true,
            gamepad_deadzone: 0.18,
            gamepad_sensitivity: 1.0,
            order_button: OrderButton::Right,
            radial_menu: true,
            radial_opens: RadialOpens::ClickOrHold,
            ai_chatter: true,
            coach: Coach::FirstBattles,
            start_tips: true,
            coach_muted: Vec::new(),
            companion: false,
            companion_display: String::new(),
            companion_hint_shown: false,
            menu_backdrop: MenuBackdrop::default(),
            old_menu_backdrop: None,
            menu_theme: MenuTheme::Reborn,
        }
    }
}

/// Value ranges the settings screens offer. Loaded values are clamped to the same ranges
/// (see [`Config::sanitize`]), so that merely showing a slider never changes a value.
pub mod limits {
    use std::ops::RangeInclusive;
    pub const GAMEPAD_DEADZONE: RangeInclusive<f32> = 0.0..=0.5;
    pub const GAMEPAD_SENSITIVITY: RangeInclusive<f32> = 0.25..=3.0;

    pub const WIDTH: RangeInclusive<u32> = 640..=16384;
    pub const HEIGHT: RangeInclusive<u32> = 480..=16384;
    pub const FPS_LIMIT: RangeInclusive<u32> = 0..=480;
    pub const MSAA: [u32; 4] = [1, 2, 4, 8];
    pub const RENDER_SCALE: RangeInclusive<f32> = 0.5..=1.0;
    pub const TERRAIN_RELIGHT: RangeInclusive<f32> = 0.0..=1.5;
    pub const SHADOW_DEPTH: RangeInclusive<f32> = 0.0..=1.0;
    pub const VOLUME: RangeInclusive<f32> = 0.0..=1.0;
    pub const MAX_VOICES: RangeInclusive<u32> = 8..=256;
    pub const UNIT_LIMIT: RangeInclusive<u32> = 50..=20_000;
    pub const UI_SCALE: RangeInclusive<f32> = 0.75..=2.0;
    /// The least room (points, width and height) the battlefield and the game's menus are laid
    /// out for: the game shows its interface no larger than leaves them this much.
    pub const GAME_POINTS: (f32, f32) = (1024.0, 600.0);
    /// The least the game's options and Conquest are laid out for (they reflow and scroll, so
    /// they keep a larger scale than the rest).
    pub const OPTIONS_POINTS: (f32, f32) = (800.0, 480.0);
    /// The least the launcher's window and pages are laid out for.
    pub const LAUNCHER_POINTS: (f32, f32) = (940.0, 600.0);
    pub const CURSOR_SCALE: RangeInclusive<f32> = 1.0..=2.5;
    pub const MESSAGE_DURATION: RangeInclusive<f32> = 1.0..=4.0;
    pub const SPEED: RangeInclusive<f32> = 0.25..=4.0;
    pub const SCROLL_SPEED: RangeInclusive<f32> = 0.25..=4.0;
    pub const LOOK_SENSITIVITY: RangeInclusive<f32> = 0.25..=3.0;
    pub const PLAYER_NAME_CHARS: usize = 24;

    /// The largest interface scale on the settings' 5% steps at which a screen of `pixels` (at
    /// the system's own scale) still leaves `points` of room ([`GAME_POINTS`],
    /// [`LAUNCHER_POINTS`]); 100% where it leaves less, and no more than the settings offer.
    pub fn ui_scale_to_fit(pixels: (u32, u32), points: (f32, f32)) -> f32 {
        let fit = (pixels.0 as f32 / points.0).min(pixels.1 as f32 / points.1);
        let stepped = (fit * 20.0 + 1e-3).floor() / 20.0;
        stepped.clamp(1.0, *UI_SCALE.end())
    }
}

/// The folder under the game's old name, in use for this run because it could not be moved
/// (see [`adopt_old_folder`]).
static OLD_IN_USE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Per-user configuration directory. (Looking it up changes nothing: the folder under the
/// game's old name moves only when a program starts, by [`adopt_old_folder`].)
pub fn config_dir() -> PathBuf {
    if let Some(root) = profiles::context_root() { return root; }
    match OLD_IN_USE.get() {
        Some(old) => old.clone(),
        None => config_dirs().0,
    }
}

/// The game was called TA Remastered up to 1.9: moves the folder kept under that name
/// (settings, campaign progress, saved games, replays, mods, logs) to the new one, unless that
/// exists already. The launcher and the game call it first thing. While the folder cannot be
/// moved (a file in it held open), it is used where it is for this run. Returns what was done,
/// for the log (not open yet when it runs).
pub fn adopt_old_folder() -> Option<String> {
    let (dir, old) = config_dirs();
    let old = old?;
    match move_folder(&old, &dir) {
        Ok(false) => None,
        Ok(true) => Some(format!("moved {} to {}", old.display(), dir.display())),
        Err(e) => {
            let note = format!("could not move {} to {} ({e}); using it where it is", old.display(), dir.display());
            let _ = OLD_IN_USE.set(old);
            Some(note)
        }
    }
}

/// The configuration directory under the game's name, and under its old one.
fn config_dirs() -> (PathBuf, Option<PathBuf>) {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let base = PathBuf::from(appdata);
            return (base.join(APP_DIR_NAME), Some(base.join(OLD_APP_DIR_NAME)));
        }
    }
    let base = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(xdg)
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join(".config")
    } else {
        return (PathBuf::from("."), None);
    };
    (base.join("ta-reborn"), Some(base.join("ta-remastered")))
}

/// Moves `old` to `dir` if only `old` exists; true when it did.
fn move_folder(old: &Path, dir: &Path) -> std::io::Result<bool> {
    if dir.exists() || !old.is_dir() {
        return Ok(false);
    }
    std::fs::rename(old, dir).map(|()| true)
}

/// The pinned local player's personal files; legacy storage until onboarding completes.
pub fn player_data_dir() -> PathBuf {
    profiles::context_data_dir().unwrap_or_else(config_dir)
}

pub fn config_path() -> PathBuf {
    player_data_dir().join(CONFIG_FILE)
}

/// Photos and screenshots belong to the pinned player under
/// `Pictures/TA Reborn/profiles/<id>`. Legacy pictures remain in the flat app folder.
/// An explicit `TA_PICTURES` override is used exactly as supplied, including captures.
pub fn pictures_dir() -> PathBuf {
    pictures_path(user_pictures().join(APP_DIR_NAME), std::env::var_os("TA_PICTURES").map(PathBuf::from),
        profiles::current_profile_id().as_deref())
}

/// Films made from replays: `Videos/TA Reborn`, where they are found to be shared (`TA_VIDEOS`
/// overrides it, exactly as supplied).
pub fn videos_dir() -> PathBuf {
    match std::env::var_os("TA_VIDEOS").map(PathBuf::from).filter(|d| !d.as_os_str().is_empty()) {
        Some(dir) => dir,
        None => user_videos().join(APP_DIR_NAME),
    }
}

fn pictures_path(legacy: PathBuf, override_dir: Option<PathBuf>, profile_id: Option<&str>) -> PathBuf {
    if let Some(dir) = override_dir.filter(|dir| !dir.as_os_str().is_empty()) { return dir; }
    profile_id.map_or_else(|| legacy.clone(), |id| legacy.join("profiles").join(id))
}

#[cfg(windows)]
fn user_pictures() -> PathBuf {
    user_folder("My Pictures", "Pictures")
}

#[cfg(windows)]
fn user_videos() -> PathBuf {
    user_folder("My Video", "Videos")
}

/// One of the user's own folders as Explorer has it (`value` among its shell folders), else
/// `fallback` in the user's home.
#[cfg(windows)]
fn user_folder(value: &str, fallback: &str) -> PathBuf {
    use winreg::HKCU;
    // "User Shell Folders" holds the folder as set (with %VARIABLES%), "Shell Folders" the
    // older copy, spelt out.
    let shell = r"Software\Microsoft\Windows\CurrentVersion\Explorer";
    for key in ["User Shell Folders", "Shell Folders"] {
        if let Ok(k) = HKCU.open_subkey(format!("{shell}\\{key}")) && let Ok(path) = k.get_value::<String, _>(value) {
            let path = expand_variables(&path);
            if !path.is_empty() && Path::new(&path).is_absolute() {
                return PathBuf::from(path);
            }
        }
    }
    std::env::var_os("USERPROFILE").map_or_else(|| PathBuf::from("."), |home| PathBuf::from(home).join(fallback))
}

#[cfg(not(windows))]
fn user_videos() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_VIDEOS_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), |home| PathBuf::from(home).join("Videos"))
}

#[cfg(not(windows))]
fn user_pictures() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_PICTURES_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), |home| PathBuf::from(home).join("Pictures"))
}

/// `%NAME%` in `text` replaced by the environment variable (left as it is when unset).
#[cfg_attr(not(windows), allow(dead_code))]
fn expand_variables(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) if !name.is_empty() => out.push_str(&value),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The first `<stem> 001.png`, `<stem> 002.png`... not yet in `dir` (characters a file name
/// cannot hold become `_`).
pub fn next_picture(dir: &Path, stem: &str) -> PathBuf {
    let stem: String = stem.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let stem = stem.trim();
    let stem = if stem.is_empty() { "TA Reborn" } else { stem };
    (1..).map(|n| dir.join(format!("{stem} {n:03}.png"))).find(|p| !p.exists()).unwrap_or_else(|| dir.join(format!("{stem}.png")))
}

impl Config {
    /// Loads the user config; a missing or unreadable file yields defaults (logged).
    pub fn load() -> Config {
        Self::load_from(&config_path())
    }

    pub fn load_from(path: &Path) -> Config {
        Self::try_load_from(path).unwrap_or_else(|e| {
            if !matches!(e, LoadError::Missing) {
                log::warn!("config {}: {e}; using defaults", path.display());
            }
            Config::default()
        })
    }

    /// Like [`Config::load_from`] but reports why defaults would be used, so a front end
    /// can warn before overwriting a broken file.
    pub fn try_load_from(path: &Path) -> Result<Config, LoadError> {
        match read_settings(path) {
            Ok(text) => {
                let mut config: Config = toml::from_str(&text).map_err(|e| LoadError::Invalid(e.to_string()))?;
                *config.save_baseline.0.lock().unwrap_or_else(|e| e.into_inner()) = toml::Value::try_from(&config).ok().map(std::sync::Arc::new);
                // (After the baseline: the next save writes down what this finds, and leaves the old key out.)
                config.graphics.part_styles();
                config.gameplay.take_old_backdrop();
                Ok(config)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(LoadError::Missing),
            Err(e) => Err(LoadError::Unreadable(e)),
        }
    }

    /// Saves to the settings file (the game's way: [`Config::save_keeping_launcher`]).
    pub fn save(&self) -> std::io::Result<()> {
        self.save_keeping_launcher(&config_path())
    }

    /// Saves only this instance's edits since its last load/save over the latest file.
    /// The launcher may have changed other settings while the game was running. Its own
    /// section is always kept (but for the seasons, which both show: [`SHARED_LAUNCHER_KEYS`]),
    /// and unknown file keys survive as well.
    pub fn save_keeping_launcher(&self, path: &Path) -> std::io::Result<()> {
        // Atomic replacement protects readers, but the read/merge/write transaction
        // also needs serialization or two running games can discard each other's edits.
        let _transaction = lock_settings(path)?;
        let mine = toml::Value::try_from(self).map_err(std::io::Error::other)?;
        let base = match self.save_baseline.0.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            Some(base) => base,
            None => std::sync::Arc::new(toml::Value::try_from(Config::default()).map_err(std::io::Error::other)?),
        };
        let mut merged = match read_settings(path) {
            Ok(text) => toml::from_str::<toml::Value>(&text).unwrap_or_else(|_| mine.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => mine.clone(),
            Err(e) => return Err(e),
        };
        let launcher = merged.get("launcher").cloned();
        put_changes(&base, &mine, &mut merged);
        if let (Some(mut launcher), Some(table)) = (launcher, merged.as_table_mut()) {
            // (But for the seasons, which the game's options show too: what the game changed of
            // those is the game's.)
            let shared = |config: &toml::Value, key: &str| config.get("launcher").and_then(|l| l.get(key)).cloned();
            for key in SHARED_LAUNCHER_KEYS {
                if let (Some(value), Some(section)) = (shared(&mine, key), launcher.as_table_mut())
                    && shared(&base, key).as_ref() != Some(&value)
                {
                    section.insert(key.into(), value);
                }
            }
            table.insert("launcher".into(), launcher);
        }
        let text = toml::to_string_pretty(&merged).map_err(std::io::Error::other)?;
        check_settings_size(text.len() as u64)?;
        write_atomic(path, &text)?;
        // Track our own view, not merged values this instance has never adopted: a later
        // unrelated save must not put those stale values back over the launcher's edits.
        *self.save_baseline.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::sync::Arc::new(mine));
        Ok(())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        SettingsTransaction::open(path)?.save(self)
    }

    /// Changes this run's settings without making them the player's: what `change` sets is taken
    /// as saved already, so that no save ([`Config::save_keeping_launcher`]) writes it over the
    /// file (the game's safe graphics, for one start). What the player changes after it is saved
    /// as ever.
    pub fn change_for_this_run(&mut self, change: impl FnOnce(&mut Config)) {
        let before = toml::Value::try_from(&*self).ok();
        change(self);
        let (Some(before), Ok(after)) = (before, toml::Value::try_from(&*self)) else { return };
        let mut baseline = self.save_baseline.0.lock().unwrap_or_else(|e| e.into_inner());
        // (The values as loaded, or the defaults a save compares with when none were.)
        let Some(mut base) = baseline.as_deref().cloned().or_else(|| toml::Value::try_from(Config::default()).ok()) else { return };
        put_changes(&before, &after, &mut base);
        *baseline = Some(std::sync::Arc::new(base));
    }

    fn write_to(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        check_settings_size(text.len() as u64)?;
        write_atomic(path, &text)?;
        *self.save_baseline.0.lock().unwrap_or_else(|e| e.into_inner()) = toml::Value::try_from(self).ok().map(std::sync::Arc::new);
        Ok(())
    }
}

/// The launcher's settings that the game's options show too (Interface: the seasons, which deck
/// the game's loading screens and title menu as well as the launcher): the game saves its own
/// changes to them, though it keeps the rest of the launcher's section as the file has it.
const SHARED_LAUNCHER_KEYS: [&str; 2] = ["seasonal_effects", "seasonal_theme"];

impl Launcher {
    /// Takes from `other` the settings of this section the game's options change too
    /// ([`SHARED_LAUNCHER_KEYS`]: the seasons); the rest stay this one's (the launcher keeping its
    /// own section as it has it, but for what the game saved of those).
    pub fn take_shared(&mut self, other: &Launcher) {
        self.seasonal_effects = other.seasonal_effects;
        self.seasonal_theme = other.seasonal_theme;
    }
}

fn check_settings_size(bytes: u64) -> std::io::Result<()> {
    if bytes > MAX_CONFIG_BYTES {
        Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "settings file exceeds the 4 MiB limit"))
    } else { Ok(()) }
}

fn read_settings(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    // Check before open too: named pipes/devices are not settings files. Recheck
    // the opened handle, and cap the actual read in case another writer grows it.
    let ordinary = |metadata: std::fs::Metadata| -> std::io::Result<()> {
        if !metadata.is_file() { return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "settings path is not a regular file")); }
        check_settings_size(metadata.len())
    };
    ordinary(std::fs::metadata(path)?)?;
    let file = open_patiently(path)?;
    ordinary(file.metadata()?)?;
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1).read_to_string(&mut text)?;
    check_settings_size(text.len() as u64)?;
    Ok(text)
}

/// A settings read/merge/write operation sharing the game's save lock. Keep this
/// guard through validation and merging, then use `save` rather than `Config::save_to`
/// to avoid trying to lock the same file twice. Dropping it releases the OS lock.
pub struct SettingsTransaction {
    path: PathBuf,
    _lock: std::fs::File,
}

impl SettingsTransaction {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        Ok(Self { path: path.to_path_buf(), _lock: lock_settings(path)? })
    }

    pub fn load(&self) -> Result<Config, LoadError> { Config::try_load_from(&self.path) }

    pub fn save(&self, config: &Config) -> std::io::Result<()> { config.write_to(&self.path) }
}

/// A separate stable file survives atomic replacement of the settings themselves.
/// Keep it after unlocking: removing it could give a waiting writer and a new writer
/// different locks. The OS releases the lock automatically after a crash or error.
fn lock_settings(path: &Path) -> std::io::Result<std::fs::File> {
    let filename = path.file_name().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "settings path has no file name"))?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) { std::fs::create_dir_all(parent)?; }
    let mut name = filename.to_os_string();
    name.push(".lock");
    let lock_path = path.with_file_name(name);
    match std::fs::symlink_metadata(&lock_path) {
        Ok(meta) => {
            #[cfg(windows)]
            let linked = { use std::os::windows::fs::MetadataExt; meta.file_attributes() & 0x400 != 0 };
            #[cfg(not(windows))]
            let linked = meta.file_type().is_symlink();
            if linked || !meta.is_file() { return Err(std::io::Error::other("settings lock must be an ordinary file")); }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
        Err(e) => return Err(e),
    }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(lock_path)?;
    file.lock()?;
    Ok(file)
}

/// Three-way merge of settings: take fields changed by this writer, keep the rest of
/// the current file. Tables merge recursively; arrays are one setting.
fn put_changes(base: &toml::Value, mine: &toml::Value, theirs: &mut toml::Value) {
    match (base, mine, theirs) {
        (toml::Value::Table(base), toml::Value::Table(mine), toml::Value::Table(theirs)) => {
            for (key, value) in mine {
                match (base.get(key), theirs.get_mut(key)) {
                    (Some(old), _) if old == value => {}
                    (Some(old), Some(slot)) => put_changes(old, value, slot),
                    _ => { theirs.insert(key.clone(), value.clone()); }
                }
            }
            for key in base.keys().filter(|k| !mine.contains_key(*k)) {
                theirs.remove(key);
            }
        }
        (_, mine, theirs) => *theirs = mine.clone(),
    }
}

#[cfg(test)]
mod preset_tests {
    use super::*;

    /// What the launcher takes of its own section from the file after a game is exactly what the
    /// game saves of it: every key of [`SHARED_LAUNCHER_KEYS`], and nothing else.
    #[test]
    fn the_launcher_takes_the_shared_keys_and_only_those() {
        // (Every field set apart from its default: a new one has to be set here too.)
        let other = Launcher { on_play: OnPlay::Close, skip_intro: true, seasonal_effects: false, seasonal_theme: SeasonalTheme::Halloween, themed_cursor: false, battle_pictures: false,
            window: Some([800.0, 600.0]), maximized: true, seen_version: "9.9.9".into(), experimental_features: true };
        let mut mine = Launcher::default();
        mine.take_shared(&other);
        let value = |launcher: &Launcher| toml::Value::try_from(launcher).unwrap();
        let (mine, other, default) = (value(&mine), value(&other), value(&Launcher::default()));
        for (key, theirs) in other.as_table().unwrap() {
            let expected = if SHARED_LAUNCHER_KEYS.contains(&key.as_str()) { Some(theirs) } else { default.get(key) };
            assert_eq!(mine.get(key), expected, "{key}");
            assert!(SHARED_LAUNCHER_KEYS.contains(&key.as_str()) || default.get(key) != Some(theirs), "{key} is set apart from its default");
        }
    }

    /// Settings changed for one run (the game's safe graphics) are never saved over the player's:
    /// a save after them writes what the player changed since, not them.
    #[test]
    fn settings_changed_for_this_run_are_not_saved() {
        let dir = std::env::temp_dir().join(format!("ta_config_this_run_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut theirs = Config::default();
        theirs.graphics.window_mode = WindowMode::Fullscreen;
        theirs.graphics.ray_tracing = true;
        theirs.graphics.msaa = 8;
        theirs.save_to(&path).unwrap();
        let mut run = Config::load_from(&path);
        run.change_for_this_run(|c| {
            c.graphics.window_mode = WindowMode::Windowed;
            c.graphics.ray_tracing = false;
            c.graphics.msaa = 1;
        });
        assert_eq!((run.graphics.window_mode, run.graphics.ray_tracing, run.graphics.msaa), (WindowMode::Windowed, false, 1));
        run.audio.music = 0.25;
        run.save_keeping_launcher(&path).unwrap();
        let saved = Config::load_from(&path);
        assert_eq!((saved.graphics.window_mode, saved.graphics.ray_tracing, saved.graphics.msaa), (WindowMode::Fullscreen, true, 8), "the player's own");
        assert_eq!(saved.audio.music, 0.25, "what the player changed in the run");
        // (Changed again by the player in the run: that is theirs, and saved.)
        run.graphics.msaa = 2;
        run.save_keeping_launcher(&path).unwrap();
        assert_eq!(Config::load_from(&path).graphics.msaa, 2);
        // (Settings never read from a file: the defaults stay what a save over one compares with.)
        let mut fresh = Config::default();
        fresh.change_for_this_run(|c| c.graphics.vsync = !c.graphics.vsync);
        fresh.audio.music = 0.5;
        fresh.save_keeping_launcher(&path).unwrap();
        assert_eq!((Config::load_from(&path).graphics.vsync, Config::load_from(&path).audio.music), (Config::default().graphics.vsync, 0.5));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn alternating_game_and_launcher_edits_merge_by_field() {
        let dir = std::env::temp_dir().join(format!("ta_config_alternating_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        Config::default().save_to(&path).unwrap();
        let mut game = Config::load_from(&path);
        let mut launcher = Config::load_from(&path);
        launcher.mods.enabled.push("new_mod".into());
        launcher.updates.check = false;
        launcher.audio.effects = 0.2;
        launcher.graphics.width = 1600;
        launcher.keys.set("attack", "Z");
        launcher.save_to(&path).unwrap();
        // Unknown future fields should survive, too.
        let mut file: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        file["audio"].as_table_mut().unwrap().insert("future_option".into(), toml::Value::Boolean(true));
        std::fs::write(&path, toml::to_string(&file).unwrap()).unwrap();

        game.audio.music = 0.3;
        game.save_keeping_launcher(&path).unwrap();
        let saved = Config::load_from(&path);
        assert_eq!(saved.mods.enabled, ["new_mod"]);
        assert!(!saved.updates.check);
        assert_eq!((saved.audio.music, saved.audio.effects, saved.graphics.width), (0.3, 0.2, 1600));
        assert_eq!(saved.keys.get("attack"), "Z");
        let file: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(file["audio"]["future_option"].as_bool(), Some(true));

        // The launcher edits a field the game previously saved. A later unrelated game
        // save must leave it alone, despite the game's in-memory value still being 0.3.
        let mut launcher = Config::load_from(&path);
        launcher.audio.music = 0.6;
        launcher.save_to(&path).unwrap();
        game.gameplay.player_name = "Game Commander".into();
        game.save_keeping_launcher(&path).unwrap();
        let saved = Config::load_from(&path);
        assert_eq!(saved.audio.music, 0.6);
        assert_eq!(saved.gameplay.player_name, "Game Commander");
        assert_eq!(saved.mods.enabled, ["new_mod"]);

        // A deliberate edit to that field wins, then can be reset on a later save.
        game.audio.music = 0.8;
        game.save_keeping_launcher(&path).unwrap();
        game.audio.music = 0.3;
        game.save_keeping_launcher(&path).unwrap();
        assert_eq!(Config::load_from(&path).audio.music, 0.3);
        let file: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(!file.as_table().unwrap().contains_key("save_baseline"));
        let clone = game.clone();
        *clone.save_baseline.0.lock().unwrap() = None;
        assert_eq!(game, clone, "bookkeeping does not trigger settings change detection");
        assert!(game.save_baseline.0.lock().unwrap().is_some(), "clones keep independent baselines");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn simultaneous_settings_writers_merge_after_the_previous_transaction() {
        use std::sync::mpsc;
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("ta_config_transaction_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        Config::default().save_to(&path).unwrap();
        let mut first = Config::load_from(&path);
        let mut second = Config::load_from(&path);
        first.audio.effects = 0.2;
        second.audio.music = 0.3;
        let held = lock_settings(&path).unwrap();
        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let other_path = path.clone();
        let writer = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            done_tx.send(second.save_keeping_launcher(&other_path)).unwrap();
        });
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(done_rx.recv_timeout(Duration::from_millis(100)), Err(mpsc::RecvTimeoutError::Timeout)), "a second writer must wait before reading the settings it will merge");
        // Complete the first transaction while retaining its lock.
        write_atomic(&path, &toml::to_string(&first).unwrap()).unwrap();
        drop(held);
        done_rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        writer.join().unwrap();
        let saved = Config::load_from(&path);
        assert_eq!((saved.audio.music, saved.audio.effects), (0.3, 0.2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn progress_updates_serialize_and_merge_completions_and_scenario_records() {
        use std::sync::mpsc;
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("ta_progress_transaction_{}", profiles::new_id()));
        let path = dir.join("progress.toml");
        CampaignProgress::update_at(&path, |p| {
            p.complete("arm", 0);
            p.record_scenario("fixed", "hard", true, 200, false);
            p.record_scenario("endless", "hard", false, 200, true);
        }).unwrap();
        let held = lock_settings(&path).unwrap();
        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let other_path = path.clone();
        let writer = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            done_tx.send(CampaignProgress::update_at(&other_path, |p| {
                p.complete("core", 1);
                p.complete_tutorial(2);
                p.record_scenario("fixed", "hard", true, 175, false);
                p.record_scenario("endless", "hard", false, 250, true);
            })).unwrap();
        });
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(done_rx.recv_timeout(Duration::from_millis(100)), Err(mpsc::RecvTimeoutError::Timeout)), "a second writer must wait before reading current progress");
        let mut first: CampaignProgress = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        first.complete("arm", 3);
        first.complete_tutorial(1);
        first.record_scenario("fixed", "hard", true, 150, false);
        first.record_scenario("endless", "hard", false, 300, true);
        write_atomic(&path, &toml::to_string(&first).unwrap()).unwrap();
        drop(held);
        let merged = done_rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        writer.join().unwrap();
        assert_eq!((merged.completed["arm"], merged.is_won("arm", 3), merged.won("arm")), (1, true, 2));
        assert_eq!((merged.completed["core"], merged.is_won("core", 1), merged.won("core")), (0, true, 1));
        assert_eq!(merged.tutorials, [1, 2]);
        assert_eq!(merged.scenarios["fixed"].best["hard"], 150);
        assert_eq!(merged.scenarios["endless"].best["hard"], 300);
        assert_eq!(merged, toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A mission won opens the one after it. Won out of order it is that one alone that is won, and the campaign goes on
    /// from there; once the ones before it are won too, they are one row.
    #[test]
    fn a_campaign_may_be_won_in_any_order() {
        const ALL: usize = 6;
        let mut p = CampaignProgress::default();
        let open = |p: &CampaignProgress| (0..ALL).filter(|&mission| p.is_open("arm", mission)).collect::<Vec<_>>();
        let won = |p: &CampaignProgress| (0..ALL).filter(|&mission| p.is_won("arm", mission)).collect::<Vec<_>>();
        assert_eq!((open(&p), won(&p), p.next("arm", ALL), p.campaigns().count()), (vec![0], vec![], Some(0), 0));
        p.complete("arm", 0);
        p.complete("arm", 1);
        assert_eq!((open(&p), won(&p), p.next("arm", ALL), p.won("arm")), (vec![0, 1, 2], vec![0, 1], Some(2), 2));
        assert!(p.ahead.is_empty(), "won in order there is nothing ahead: {p:?}");
        // One played again leads nowhere else.
        p.complete("arm", 0);
        assert_eq!((won(&p), p.next("arm", ALL)), (vec![0, 1], Some(2)));
        // Every one opened: none of them won by that.
        p.all_missions = true;
        assert_eq!((open(&p), won(&p), p.next("arm", ALL)), ((0..ALL).collect(), vec![0, 1], Some(2)));
        assert!(p.is_open("core", 40) && p.won("core") == 0);
        p.complete("arm", 4);
        assert_eq!((won(&p), p.won("arm"), p.next("arm", ALL)), (vec![0, 1, 4], 3, Some(5)), "that one alone, and on from it");
        // No longer opened: what was won, and what follows each.
        p.all_missions = false;
        assert_eq!(open(&p), [0, 1, 2, 4, 5]);
        // Its last won, the campaign goes back to what it left out.
        p.complete("arm", 5);
        assert_eq!(p.next("arm", ALL), Some(2));
        p.complete("arm", 2);
        assert_eq!((p.completed["arm"], p.next("arm", ALL)), (3, Some(3)));
        let kept: CampaignProgress = toml::from_str(&toml::to_string_pretty(&p).unwrap()).unwrap();
        assert_eq!(kept, p);
        p.complete("arm", 3);
        assert_eq!((p.completed["arm"], p.ahead.is_empty(), p.won("arm"), p.next("arm", ALL)), (6, true, 6, None), "all of them, in one row");
        assert_eq!(p.campaigns().collect::<Vec<_>>(), ["arm"]);
    }

    /// The progress of a version before missions could be won out of order.
    #[test]
    fn progress_from_before_reads_as_it_stood() {
        let p: CampaignProgress = toml::from_str("difficulty = \"Hard\"\n[completed]\n\"arm campaign\" = 7\n\"core campaign\" = 0\n").unwrap();
        assert_eq!((p.won("arm campaign"), p.next("arm campaign", 25), p.next("arm campaign", 7)), (7, Some(7), None));
        assert_eq!((6..10).map(|mission| p.is_open("arm campaign", mission)).collect::<Vec<_>>(), [true, true, false, false]);
        assert!(!p.all_missions && p.is_open("core campaign", 0) && !p.is_open("core campaign", 1));
        assert_eq!(p.campaigns().collect::<Vec<_>>(), ["arm campaign"], "nothing is won of the other");
    }

    #[test]
    fn progress_update_preserves_a_malformed_existing_file() {
        let dir = std::env::temp_dir().join(format!("ta_progress_corrupt_{}", profiles::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("progress.toml");
        let original = "[completed\narm = 8\n";
        std::fs::write(&path, original).unwrap();
        assert!(CampaignProgress::update_at(&path, |_| panic!("must not apply activity to a reset ledger")).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_game_keeps_the_launchers_section() {
        let dir = std::env::temp_dir().join(format!("ta_config_launcher_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut launcher = Config::default();
        launcher.launcher.window = Some([1300.0, 800.0]);
        launcher.save_to(&path).unwrap();
        // The game, started before that, saves its options.
        let game = Config { audio: Audio { music: 0.3, ..Default::default() }, ..Default::default() };
        game.save_keeping_launcher(&path).unwrap();
        let file = Config::load_from(&path);
        assert_eq!((file.audio.music, file.launcher.window), (0.3, Some([1300.0, 800.0])));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn presets_are_recognised_after_applying() {
        for p in Preset::LEVELS {
            let mut g = Graphics::default();
            p.apply(&mut g);
            assert_eq!(g.matching_preset(), p);
        }
        let mut g = Graphics::default();
        Preset::High.apply(&mut g);
        g.bloom = false;
        assert_eq!(g.matching_preset(), Preset::Custom);
    }

    /// A level with less antialiasing than its own is that level still, as one drawn at a lower
    /// render scale is; with more of it, it is the player's own mix.
    #[test]
    fn a_level_with_less_antialiasing_keeps_its_name() {
        for p in Preset::LEVELS {
            let mut g = Graphics::default();
            p.apply(&mut g);
            let own = g.msaa;
            for msaa in [1, 2, 4, 8] {
                g.msaa = msaa;
                assert_eq!(g.matching_preset(), if msaa <= own { p } else { Preset::Custom }, "{p:?} with {msaa}x");
            }
        }
    }

    /// On integrated graphics a level draws the battlefield at no more pixels than its budget
    /// (on the options' steps, half at the least); elsewhere at its own render scale. The level
    /// is still recognised.
    #[test]
    fn levels_fit_their_render_scale_to_the_screen_on_integrated_graphics() {
        let fitted = |level: Preset, kind: GpuKind, name: &str, (w, h): (u64, u64)| {
            let mut g = Graphics::default();
            level.apply(&mut g);
            g.preset = level;
            g.fit_render_scale(kind, name, w * h);
            assert_eq!(g.matching_preset(), level, "{level:?} {name} {w}x{h}");
            g.render_scale
        };
        let integrated = GpuKind::Integrated;
        // A 1080p laptop: as the levels have always been.
        for level in Preset::LEVELS {
            assert_eq!(fitted(level, integrated, "Intel(R) Iris(R) Xe Graphics", (1920, 1080)), level.render_scale().unwrap());
        }
        // A 13-inch MacBook Air (its Retina picture is 2940 x 1912 by default) and a 15-inch one.
        assert_eq!(fitted(Preset::Medium, integrated, "Apple M5", (2940, 1912)), 0.6);
        assert_eq!(fitted(Preset::High, integrated, "Apple M5", (2940, 1912)), 0.6);
        assert_eq!(fitted(Preset::Low, integrated, "Apple M5", (2940, 1912)), 0.6);
        assert_eq!(fitted(Preset::Ultra, integrated, "Apple M5", (2940, 1912)), 0.8);
        assert_eq!(fitted(Preset::Medium, integrated, "Apple M5", (3420, 2224)), 0.5);
        // A 14-inch MacBook Pro's Pro and Max chips draw more of it.
        assert_eq!(fitted(Preset::Medium, integrated, "Apple M4 Pro", (3024, 1964)), 0.8);
        assert_eq!(fitted(Preset::High, integrated, "Apple M4 Max", (3024, 1964)), 1.0);
        // A dedicated card draws the whole picture.
        assert_eq!(fitted(Preset::Ultra, GpuKind::Discrete, "NVIDIA GeForce RTX 4080", (3840, 2160)), 1.0);
        // A render scale under the level's own, set by itself, is still the level.
        let mut g = Graphics::default();
        Preset::High.apply(&mut g);
        g.render_scale = 0.7;
        assert_eq!(g.matching_preset(), Preset::High);
        // Once, as the game starts: where the scale is the level's own (left as the level set
        // it); a scale set by hand is kept, and the next start leaves it.
        let retina = 2940 * 1912;
        let mut untouched = Graphics { preset: Preset::Medium, ..Default::default() };
        Preset::Medium.apply(&mut untouched);
        assert!(untouched.fit_render_scale_once(integrated, "Apple M5", retina));
        assert_eq!(untouched.render_scale, 0.6);
        untouched.render_scale = 1.0;
        assert!(!untouched.fit_render_scale_once(integrated, "Apple M5", retina), "once only");
        assert_eq!(untouched.render_scale, 1.0);
        let mut by_hand = Graphics { preset: Preset::Medium, ..Default::default() };
        Preset::Medium.apply(&mut by_hand);
        by_hand.render_scale = 0.85;
        assert!(by_hand.fit_render_scale_once(integrated, "Apple M5", retina));
        assert_eq!(by_hand.render_scale, 0.85);
        // (Settings from before it read as not yet fitted.)
        let older: Config = toml::from_str("[graphics]\npreset = \"Medium\"\nrender_scale = 1.0\n").unwrap();
        assert!(!older.graphics.scale_fitted);
        // The full screen's pixels are the screen's own; a window's, its own.
        g.window_mode = WindowMode::Fullscreen;
        assert_eq!(g.picture_pixels(Some((2940, 1912))), 2940 * 1912);
        g.window_mode = WindowMode::Windowed;
        assert_eq!(g.picture_pixels(Some((2940, 1912))), g.width as u64 * g.height as u64);
    }

    /// The Steam Deck's graphics are of the Radeon 660M's class: Medium, however its driver
    /// names and reports them, and at that level its 1280 × 800 pixels are drawn whole.
    #[test]
    fn the_steam_decks_graphics_are_medium() {
        for (kind, name) in [
            (GpuKind::Integrated, "AMD Custom GPU 0405 (RADV VANGOGH)"),
            (GpuKind::Integrated, "AMD Custom GPU 0932 (RADV VANGOGH)"),
            (GpuKind::Discrete, "AMD Custom GPU 0405"),
            (GpuKind::Other, "AMD Custom GPU 0405 (radeonsi, vangogh, LLVM 15.0.7, DRM 3.54)"),
        ] {
            assert_eq!(Preset::for_gpu(kind, name), Preset::Medium, "{name}");
        }
        assert_eq!(Preset::for_gpu(GpuKind::Integrated, "AMD Radeon 660M"), Preset::Medium, "its class");
        assert_eq!(Preset::for_gpu(GpuKind::Integrated, "AMD Radeon(TM) Graphics"), Preset::Low, "not every AMD chip");
        assert_eq!(Preset::for_gpu(GpuKind::Software, "llvmpipe (LLVM 15.0.7, 256 bits)"), Preset::Low);
        let mut g = Graphics::default();
        Preset::Medium.apply(&mut g);
        g.preset = Preset::Medium;
        assert!(g.fit_render_scale_once(GpuKind::Integrated, "AMD Custom GPU 0405 (RADV VANGOGH)", 1280 * 800));
        assert_eq!(g.render_scale, 1.0);
        assert_eq!(g.matching_preset(), Preset::Medium);
    }

    /// The interface's scale for a screen: the largest 5% step that leaves the layout its room,
    /// never under 100% nor over the settings' most.
    #[test]
    fn the_interface_scale_fills_a_screen_as_far_as_its_layout_allows() {
        use limits::{GAME_POINTS, LAUNCHER_POINTS, ui_scale_to_fit};
        assert_eq!(ui_scale_to_fit((1280, 800), GAME_POINTS), 1.25);
        assert_eq!(ui_scale_to_fit((1280, 800), LAUNCHER_POINTS), 1.3, "4/3, on the steps");
        assert_eq!(ui_scale_to_fit((1920, 1200), GAME_POINTS), 1.85);
        assert_eq!(ui_scale_to_fit((1920, 1080), GAME_POINTS), 1.8);
        assert_eq!(ui_scale_to_fit((1024, 600), GAME_POINTS), 1.0);
        assert_eq!(ui_scale_to_fit((800, 480), GAME_POINTS), 1.0, "never smaller than it comes");
        assert_eq!(ui_scale_to_fit((7680, 4320), GAME_POINTS), *limits::UI_SCALE.end());
    }

    #[test]
    fn old_settings_files_keep_their_options() {
        let old: Config = toml::from_str("[graphics]\nmsaa = 8\n").unwrap();
        assert_eq!(old.graphics.preset, Preset::Custom);
        assert_eq!(old.graphics.msaa, 8);
        assert_eq!(Config::default().graphics.preset, Preset::Auto);
    }

    #[test]
    fn art_styles_are_independent_of_camera_and_quality_presets() {
        use ArtStyle::{Classic, Reborn};
        for (unit_style, world_style) in [(Reborn, Reborn), (Reborn, Classic), (Classic, Reborn), (Classic, Classic)] {
            for camera in [CameraStyle::Modern, CameraStyle::Classic] {
                for preset in Preset::LEVELS {
                    let mut graphics = Graphics { unit_style, world_style, camera, ..Default::default() };
                    preset.apply(&mut graphics);
                    assert_eq!((graphics.unit_style, graphics.world_style), (unit_style, world_style));
                    assert_eq!(graphics.camera, camera);
                    assert_eq!(graphics.matching_preset(), preset);
                    let other_art = Graphics { unit_style: world_style, world_style: unit_style, ..graphics.clone() };
                    assert!(!graphics.level_options_differ(&other_art));
                    assert_eq!(other_art.matching_preset(), preset, "a style never turns a quality level into Custom");
                    graphics.hd_surfaces = !graphics.hd_surfaces;
                    assert_eq!((graphics.unit_style, graphics.world_style), (unit_style, world_style));
                }
            }
        }
    }

    #[test]
    fn graphics_cards_get_sensible_levels() {
        assert_eq!(Preset::for_gpu(GpuKind::Software, "Microsoft Basic Render Driver"), Preset::Low);
        assert_eq!(Preset::for_gpu(GpuKind::Integrated, "Intel(R) UHD Graphics 620"), Preset::Low);
        assert_eq!(Preset::for_gpu(GpuKind::Integrated, "Intel(R) Iris(R) Xe Graphics"), Preset::Medium);
        assert_eq!(Preset::for_gpu(GpuKind::Integrated, "AMD Radeon 780M Graphics"), Preset::Medium);
        assert_eq!(Preset::for_gpu(GpuKind::Discrete, "NVIDIA GeForce RTX 3070"), Preset::High);
        assert_eq!(Preset::for_gpu(GpuKind::Discrete, "NVIDIA GeForce MX450"), Preset::Medium);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Enabled mods are read in lower case, as mods' own ids are, each once.
    #[test]
    fn enabled_mod_ids_read_in_lower_case_once() {
        let config: Config = toml::from_str("[mods]\nenabled = [\"MyMod\", \"other\", \"mymod\"]\n").unwrap();
        assert_eq!(config.mods.enabled, ["mymod", "other"]);
    }

    /// A mod that comes with TA Reborn is turned on once, at the end of the load order, for new
    /// settings and old alike; turned off since, it stays off; and the settings keep what they
    /// turned on (an older file has none).
    #[test]
    fn mods_that_come_with_the_game_are_turned_on_once() {
        let mut old: Config = toml::from_str("[mods]\nenabled = [\"escalation\"]\n").unwrap();
        assert!(old.mods.offered.is_empty());
        assert!(old.mods.adopt(&["TA42".into()]));
        assert_eq!(old.mods.enabled, ["escalation", "ta42"]);
        assert!(!old.mods.adopt(&["ta42".into()]), "once only");
        old.mods.enabled.retain(|id| id != "ta42");
        assert!(!old.mods.adopt(&["ta42".into()]) && old.mods.enabled == ["escalation"], "turned off, it stays off");
        let mut fresh = Config::default();
        assert!(fresh.mods.adopt(&["ta42".into(), "other".into()]));
        assert_eq!((fresh.mods.enabled.as_slice(), fresh.mods.offered.as_slice()), (["ta42".to_string(), "other".to_string()].as_slice(), ["ta42".to_string(), "other".to_string()].as_slice()));
        let mut on = Config::default();
        on.mods.enabled = vec!["ta42".into()];
        assert!(on.mods.adopt(&["ta42".into()]) && on.mods.enabled == ["ta42"], "on already: noted, not twice");
        let written = toml::to_string(&old).unwrap();
        let read: Config = toml::from_str(&written).unwrap();
        assert_eq!(read.mods.offered, ["ta42"]);
        assert!(!toml::to_string(&Config::default()).unwrap().contains("offered"), "none: not written");
    }

    /// Mods hidden from the library are kept as the enabled ones are (lower case, once), are
    /// written and read back, and an older file without them hides nothing. Hiding is apart from
    /// being on.
    #[test]
    fn hidden_mods_are_kept_once_in_lower_case_and_roundtrip() {
        let old: Config = toml::from_str("[mods]\nenabled = [\"escalation\"]\n").unwrap();
        assert!(old.mods.hidden.is_empty(), "an older settings file hides nothing");
        let read: Config = toml::from_str("[mods]\nhidden = [\"TotalMayhem\", \"secretforces\", \"totalmayhem\"]\n").unwrap();
        assert_eq!(read.mods.hidden, ["totalmayhem", "secretforces"]);
        let mut config = Config::default();
        config.mods.enabled = vec!["escalation".into()];
        config.mods.set_hidden("Escalation", true);
        config.mods.set_hidden("escalation", true);
        config.mods.set_hidden("battletech", true);
        assert_eq!(config.mods.hidden, ["escalation", "battletech"]);
        assert!(config.mods.is_hidden("ESCALATION") && !config.mods.is_hidden("totalmayhem"));
        assert_eq!(config.mods.enabled, ["escalation"], "hiding never turns a mod off");
        let dir = std::env::temp_dir().join(format!("ta-config-hidden-{}", profiles::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONFIG_FILE);
        config.save_to(&path).unwrap();
        let loaded = Config::load_from(&path);
        assert_eq!(loaded.mods.hidden, ["escalation", "battletech"]);
        config.mods.set_hidden("escalation", false);
        assert_eq!(config.mods.hidden, ["battletech"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Mod sets are kept by name (any case of its letters the same name), each its mods in order
    /// as the enabled ones are kept (lower case, once); a set of the same name is replaced; they
    /// are written and read back, and a file without them, or a player with none, has none.
    #[test]
    fn mod_sets_are_kept_by_name_and_roundtrip() {
        let old: Config = toml::from_str("[mods]\nenabled = [\"escalation\"]\n").unwrap();
        assert!(old.mods.sets.is_empty(), "an older settings file has no sets");
        assert!(!toml::to_string(&Config::default()).unwrap().contains("sets"), "none written for a player with none");
        let mut mods = Mods::default();
        let order = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert!(!mods.save_set("   ", &order(&["a"])), "a name of nothing");
        assert!(mods.save_set(" Escalation night ", &order(&["Escalation", "escaddon", "escalation"])));
        assert!(mods.save_set("Naval", &order(&["ship-hulls", "naval-additions"])));
        assert_eq!(mods.sets[0], ModSet { name: "Escalation night".into(), mods: order(&["escalation", "escaddon"]) });
        assert!(mods.save_set("ESCALATION NIGHT", &order(&["escalation"])));
        assert_eq!((mods.sets.len(), mods.sets[0].name.as_str(), mods.sets[0].mods.clone()), (2, "ESCALATION NIGHT", order(&["escalation"])), "the same name: replaced");
        assert_eq!(mods.set("escalation night").map(|set| set.mods.len()), Some(1));
        assert_eq!(mods.set_of(&order(&["ship-hulls", "naval-additions"])).map(|set| set.name.as_str()), Some("Naval"));
        assert_eq!(mods.set_of(&order(&["naval-additions", "ship-hulls"])), None, "another order is another set");
        let mut config = Config { mods: mods.clone(), ..Default::default() };
        let read: Config = toml::from_str(&toml::to_string_pretty(&config).unwrap()).unwrap();
        assert_eq!(read.mods.sets, mods.sets);
        // (Forgotten, and put back where it was; but not over one of its name saved since.)
        let (at, gone) = config.mods.remove_set("Escalation night").expect("a set of that name");
        assert_eq!((at, config.mods.sets.len()), (0, 1));
        config.mods.restore_set(at, gone.clone());
        assert_eq!(config.mods.sets, mods.sets, "as before");
        config.mods.restore_set(at, gone);
        assert_eq!(config.mods.sets, mods.sets, "once");
        assert_eq!(config.mods.remove_set("no such set"), None);
        config.mods.remove_set("naval");
        assert_eq!(config.mods.sets.len(), 1);
        for n in 0..MOD_SETS + 3 { config.mods.save_set(&format!("Set {n}"), &order(&["a"])); }
        assert_eq!(config.mods.sets.len(), MOD_SETS, "the oldest go");
    }

    /// What the launcher keeps of the mods beside those on (where those off stood, those of the
    /// extra folder, the version rolled back from, the downloads installed, the offers put away)
    /// is written and read back; a player with none has none of it in the file, and an older file
    /// reads as before.
    #[test]
    fn what_is_kept_of_the_mods_roundtrips_and_is_not_written_where_there_is_none() {
        let old: Config = toml::from_str("[mods]\nenabled = [\"escalation\"]\n").unwrap();
        assert_eq!(old.mods, Mods { enabled: vec!["escalation".into()], ..Mods::default() });
        let written = toml::to_string_pretty(&Config::default()).unwrap();
        for key in ["places", "in_extra", "rolled_back", "downloads", "put_away"] {
            assert!(!written.contains(key), "{key}: {written}");
        }
        let mut config = Config::default();
        config.mods.places.insert("first".into(), ModPlace { after: None, index: 0 });
        config.mods.places.insert("later".into(), ModPlace { after: Some("first".into()), index: 1 });
        config.mods.in_extra.insert("usb-tanks".into(), "Usb Tanks".into());
        config.mods.rolled_back.insert("escalation".into(), "11.3.0".into());
        config.mods.downloads.push(InstalledDownload { path: PathBuf::from("mods/Pack.zip"), size: 1 << 33, modified: 1_700_000_000, mods: vec!["pack".into()] });
        config.mods.put_away = vec!["taesc".into()];
        let read: Config = toml::from_str(&toml::to_string_pretty(&config).unwrap()).unwrap();
        assert_eq!(read.mods, config.mods);
    }

    #[test]
    fn oversized_settings_never_replace_the_existing_file() {
        let dir = std::env::temp_dir().join(format!("ta-config-bounds-{}", profiles::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONFIG_FILE);
        let mut config = Config::default();
        config.save_to(&path).unwrap();
        std::fs::File::create(&path).unwrap().set_len(MAX_CONFIG_BYTES + 1).unwrap();
        assert!(matches!(Config::try_load_from(&path), Err(LoadError::Unreadable(error)) if error.kind() == std::io::ErrorKind::InvalidData));
        config.audio.music = 0.25;
        assert!(config.save_keeping_launcher(&path).is_err(), "game merge must not overwrite an unread oversized file");
        assert_eq!(std::fs::metadata(&path).unwrap().len(), MAX_CONFIG_BYTES + 1);
        std::fs::remove_file(&path).unwrap();
        config.save_to(&path).unwrap();
        let original = std::fs::read(&path).unwrap();
        config.updates.url = "x".repeat(MAX_CONFIG_BYTES as usize);
        assert!(config.save_to(&path).is_err(), "writers must not produce settings their readers reject");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(config.save_keeping_launcher(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(matches!(Config::try_load_from(&dir), Err(LoadError::Unreadable(_))), "directories are not settings files");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unit_skins_default_round_trip_and_survive_performance_presets() {
        for text in ["", "[graphics]\npreset = \"Low\"\n"] {
            let config: Config = toml::from_str(text).unwrap();
            assert_eq!(config.graphics.unit_skin, "reborn");
        }
        let mut config = Config::default();
        config.graphics.unit_skin = "my-armour".into();
        assert_eq!(config.graphics.enemy_skin(), "my-armour");
        config.graphics.enemy_unit_skin = "desert".into();
        for preset in Preset::LEVELS {
            preset.apply(&mut config.graphics);
            assert_eq!(config.graphics.unit_skin, "my-armour");
            assert_eq!(config.graphics.enemy_skin(), "desert");
        }
        let text = toml::to_string(&config).unwrap();
        let restored: Config = toml::from_str(&text).unwrap();
        assert_eq!(restored.graphics.unit_skin, "my-armour");
        assert_eq!(restored.graphics.enemy_skin(), "desert");
        let old: Config = toml::from_str("[graphics]\nunit_skin = 'christmas'\n").unwrap();
        assert_eq!(old.graphics.enemy_skin(), "christmas");
    }

    #[test]
    fn launcher_cursor_defaults_and_system_pointer_opt_out_round_trip() {
        for source in ["", "[launcher]", "[launcher]\non_play = 'Minimise'"] {
            let config: Config = toml::from_str(source).unwrap();
            assert!(config.launcher.themed_cursor);
        }
        let config: Config = toml::from_str("[launcher]\nthemed_cursor = false").unwrap();
        assert!(!config.launcher.themed_cursor);
        let restored: Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert!(!restored.launcher.themed_cursor);
    }

    /// Experimental features are off until the player turns them on, settings written before the
    /// switch included, and stay on once turned on.
    #[test]
    fn experimental_features_are_off_until_turned_on() {
        for source in ["", "[launcher]", "[launcher]\nthemed_cursor = false"] {
            let config: Config = toml::from_str(source).unwrap();
            assert!(!config.launcher.experimental_features, "{source:?}");
        }
        let config: Config = toml::from_str("[launcher]\nexperimental_features = true").unwrap();
        assert!(config.launcher.experimental_features);
        let restored: Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert!(restored.launcher.experimental_features);
    }

    #[test]
    fn seasonal_defaults_follow_the_calendar_and_preserve_an_explicit_opt_out() {
        for source in ["", "[launcher]", "[launcher]\non_play = 'Minimise'"] {
            let config: Config = toml::from_str(source).unwrap();
            assert!(config.launcher.seasonal_effects);
            assert_eq!(config.launcher.seasonal_theme, SeasonalTheme::Automatic);
        }
        assert!(Config::default().launcher.seasonal_effects);
        let disabled: Config = toml::from_str("[launcher]\nseasonal_effects = false\nseasonal_theme = 'NewYear'").unwrap();
        assert!(!disabled.launcher.seasonal_effects);
        assert_eq!(disabled.launcher.seasonal_theme, SeasonalTheme::NewYear);
        let restored: Config = toml::from_str(&toml::to_string(&disabled).unwrap()).unwrap();
        assert_eq!(restored, disabled, "saving must not re-enable an explicit opt-out");
        let spooky: Config = toml::from_str("[launcher]\nseasonal_theme = 'Halloween'").unwrap();
        assert_eq!(spooky.launcher.seasonal_theme, SeasonalTheme::Halloween);
    }

    #[test]
    fn units_and_worlds_come_as_reborns() {
        for text in ["", "[graphics]\n", "[graphics]\ncamera = \"Classic\"\nhd_surfaces = false\npreset = \"Low\"\n"] {
            let config: Config = toml::from_str(text).unwrap();
            assert_eq!((config.graphics.unit_style, config.graphics.world_style), (ArtStyle::Reborn, ArtStyle::Reborn));
        }
    }

    /// A style is written down when the player chose another than the game comes with, and only then.
    #[test]
    fn art_styles_are_saved_when_chosen() {
        use ArtStyle::{Classic, Reborn};
        let dir = std::env::temp_dir().join(format!("ta_art_style_{}", std::process::id()));
        let path = dir.join(CONFIG_FILE);
        for (unit_style, world_style, written) in [(Reborn, Reborn, [None, None]), (Classic, Reborn, [Some("classic"), None]), (Reborn, Classic, [None, Some("classic")]), (Classic, Classic, [Some("classic"), Some("classic")])] {
            let config = Config {
                graphics: Graphics { unit_style, world_style, camera: CameraStyle::Classic, hd_surfaces: false, ..Default::default() },
                ..Default::default()
            };
            config.save_to(&path).unwrap();
            let file: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(["unit_style", "world_style"].map(|key| file["graphics"].get(key).and_then(|v| v.as_str())), written);
            assert_eq!(Config::try_load_from(&path).unwrap(), config);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// What played behind the title menu in the versions before the wall: the battle, which was the player's choice,
    /// stays theirs; the film was how the game came, and the wall takes its place. The first save leaves the old key
    /// out, and what is chosen after it holds, the wall written down by neither.
    #[test]
    fn the_title_menus_backdrop_of_older_settings_is_taken_once() {
        use MenuBackdrop::{Battle, Film, Wall};
        let dir = std::env::temp_dir().join(format!("ta_old_menu_backdrop_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONFIG_FILE);
        for (old, taken) in [("Film", Wall), ("Battle", Battle)] {
            let text = format!("[gameplay]\nmenu_backdrop = \"{old}\"\nunit_limit = 750\nsomething_newer = 3\n");
            std::fs::write(&path, &text).unwrap();
            let mut config = Config::try_load_from(&path).unwrap();
            assert_eq!((config.gameplay.menu_backdrop, config.gameplay.old_menu_backdrop), (taken, None), "{old}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "reading it writes nothing");
            config.save_keeping_launcher(&path).unwrap();
            let file = || toml::from_str::<toml::Value>(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert!(file()["gameplay"].get("menu_backdrop").is_none(), "{:?}", file());
            assert_eq!(file()["gameplay"]["something_newer"].as_integer(), Some(3), "what this version does not know stays");
            assert_eq!(Config::try_load_from(&path).unwrap().gameplay.menu_backdrop, taken, "{old}");
            // Chosen anew, in the game and in the launcher.
            for launcher in [false, true] {
                for backdrop in [Film, Battle, Wall] {
                    config.gameplay.menu_backdrop = backdrop;
                    if launcher { config.save_to(&path).unwrap() } else { config.save_keeping_launcher(&path).unwrap() }
                    assert_eq!(Config::try_load_from(&path).unwrap().gameplay.menu_backdrop, backdrop);
                    assert_eq!(file()["gameplay"].get("title_backdrop").is_some(), backdrop != Wall);
                }
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The one style of the versions before: Enhanced Classic, which was the player's choice, stays theirs
    /// for units and worlds; Reborn was how the game came, and what it comes with now takes its place. The
    /// first save leaves the old key out, and what is chosen after it holds.
    #[test]
    fn the_one_style_of_older_settings_is_taken_apart_once() {
        use ArtStyle::{Classic, Reborn};
        let dir = std::env::temp_dir().join(format!("ta_old_art_style_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONFIG_FILE);
        for (old, style) in [("reborn", Reborn), ("classic", Classic)] {
            let text = format!("[graphics]\nart_style = \"{old}\"\nmsaa = 8\nsomething_newer = 3\n");
            std::fs::write(&path, &text).unwrap();
            let mut config = Config::try_load_from(&path).unwrap();
            assert_eq!((config.graphics.unit_style, config.graphics.world_style, config.graphics.old_art_style), (style, style, None), "{old}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "reading it writes nothing");
            config.save_keeping_launcher(&path).unwrap();
            let file: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert!(file["graphics"].get("art_style").is_none(), "{file:?}");
            assert_eq!(file["graphics"]["something_newer"].as_integer(), Some(3), "what this version does not know stays");
            let read = Config::try_load_from(&path).unwrap().graphics;
            assert_eq!((read.unit_style, read.world_style), (style, style), "{old}");
            // Chosen anew, both ways, in the game and in the launcher.
            for launcher in [false, true] {
                for (unit_style, world_style) in [(Reborn, Classic), (Classic, Reborn)] {
                    (config.graphics.unit_style, config.graphics.world_style) = (unit_style, world_style);
                    if launcher { config.save_to(&path).unwrap() } else { config.save_keeping_launcher(&path).unwrap() }
                    let read = Config::try_load_from(&path).unwrap().graphics;
                    assert_eq!((read.unit_style, read.world_style), (unit_style, world_style));
                }
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_folder_under_the_old_name_moves_to_the_new_one() {
        let base = std::env::temp_dir().join(format!("ta_config_move_{}", std::process::id()));
        let (new, old) = (base.join(APP_DIR_NAME), base.join(OLD_APP_DIR_NAME));
        std::fs::create_dir_all(old.join("saves")).unwrap();
        std::fs::write(old.join(CONFIG_FILE), "[audio]\n").unwrap();
        // Only the old one: it moves, with everything in it.
        assert!(move_folder(&old, &new).unwrap());
        assert!(new.join(CONFIG_FILE).is_file() && new.join("saves").is_dir() && !old.exists());
        // Both (an older version run since): the new one is used, the old one left alone.
        std::fs::create_dir_all(&old).unwrap();
        assert!(!move_folder(&old, &new).unwrap());
        assert!(old.is_dir());
        // Neither: nothing to do (the new one is made when something is written there).
        std::fs::remove_dir_all(&base).unwrap();
        assert!(!move_folder(&old, &new).unwrap());
        assert!(!new.exists());
    }

    #[test]
    fn pictures_are_personal_unless_explicitly_overridden() {
        let legacy = PathBuf::from("Pictures").join(APP_DIR_NAME);
        let first = "00000000000000000000000000000001";
        let second = "00000000000000000000000000000002";
        assert_eq!(pictures_path(legacy.clone(), None, None), legacy);
        assert_eq!(pictures_path(legacy.clone(), None, Some(first)), legacy.join("profiles").join(first));
        assert_ne!(pictures_path(legacy.clone(), None, Some(first)), pictures_path(legacy.clone(), None, Some(second)));
        let capture = PathBuf::from("custom-capture-folder");
        assert_eq!(pictures_path(legacy.clone(), Some(capture.clone()), Some(first)), capture);
        assert_eq!(pictures_path(legacy.clone(), Some(capture.clone()), None), capture);
        assert_eq!(pictures_path(legacy.clone(), Some(PathBuf::new()), Some(first)), legacy.join("profiles").join(first));
    }

    #[test]
    fn picture_names_count_up_and_stay_valid() {
        let dir = std::env::temp_dir().join(format!("ta_pictures_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = next_picture(&dir, "Coast To Coast");
        assert_eq!(first.file_name().unwrap(), "Coast To Coast 001.png");
        std::fs::write(&first, b"").unwrap();
        assert_eq!(next_picture(&dir, "Coast To Coast").file_name().unwrap(), "Coast To Coast 002.png");
        assert_eq!(next_picture(&dir, "What? A:B").file_name().unwrap(), "What_ A_B 001.png");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn variables_expand_in_folder_paths() {
        // SAFETY: tests in this module do not read this variable elsewhere.
        unsafe { std::env::set_var("TA_TEST_PICTURES_HOME", r"C:\Users\Someone") };
        assert_eq!(expand_variables(r"%TA_TEST_PICTURES_HOME%\Pictures"), r"C:\Users\Someone\Pictures");
        assert_eq!(expand_variables("100% sure"), "100% sure");
        assert_eq!(expand_variables("%TA_UNSET_VARIABLE_XYZ%\\x"), "%TA_UNSET_VARIABLE_XYZ%\\x");
    }

    #[test]
    fn round_trips_and_tolerates_partial_files() {
        let c = Config {
            game_dir: Some(PathBuf::from(r"C:\GOG Games\Total Annihilation")),
            mods: Mods { enabled: vec!["escalation".into()], ..Default::default() },
            ..Default::default()
        };
        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back, c);

        let partial: Config = toml::from_str("[graphics]\nvsync = false\n").unwrap();
        assert!(!partial.graphics.vsync);
        assert_eq!(partial.audio, Audio::default());
        // Settings files from before the classic interface keep the modern HUD, and those
        // from before the order button setting give orders with the right button.
        let older: Config = toml::from_str("[gameplay]\nta_cursors = false\n").unwrap();
        assert!(!older.gameplay.ta_cursors && !older.gameplay.classic_interface);
        // ...and those from before its art was smoothed see it smoothed.
        let classic: Config = toml::from_str("[gameplay]\nclassic_interface = true\n").unwrap();
        assert!(classic.gameplay.classic_interface && !classic.gameplay.classic_pixels);
        assert_eq!(older.gameplay.order_button, OrderButton::Right);
        assert!(!older.gameplay.reduced_motion && !older.gameplay.reduced_flashes && !older.gameplay.high_contrast_cursor);
        assert_eq!(older.gameplay.build_tooltips, BuildTooltips::Instant);
        assert_eq!(older.gameplay.cursor_scale, 1.0);
        assert_eq!(older.gameplay.message_duration, 1.0);
        assert!(!older.gameplay.team_markers && !older.gameplay.keyboard_pointer);
        assert!(older.gameplay.screen_reader_announcements);
        assert!(older.gameplay.start_tips && older.gameplay.coach_muted.is_empty(), "tips on and nothing hidden, as before");
        assert_eq!(older.gameplay.gamepad_deadzone, 0.18);
        assert_eq!(older.gameplay.gamepad_sensitivity, 1.0);
        let left: Config = toml::from_str("[gameplay]\norder_button = \"Left\"\n").unwrap();
        assert_eq!(left.gameplay.order_button, OrderButton::Left);
    }

    /// The radial menu is on in a new settings file and in every file that never chose: one from
    /// before the menu, one saved since with the default written out. A player's `false` stays off
    /// through loads and saves, the game's and the launcher's, and so does how it opens.
    #[test]
    fn the_radial_menu_is_on_unless_the_player_turned_it_off() {
        let fresh = Config::default();
        assert!(fresh.gameplay.radial_menu);
        assert_eq!(fresh.gameplay.radial_opens, RadialOpens::ClickOrHold);
        for never_chosen in ["", "[gameplay]\norder_button = \"Left\"\n", "[gameplay]\nradial_menu = true\n"] {
            let config: Config = toml::from_str(never_chosen).unwrap();
            assert!(config.gameplay.radial_menu, "{never_chosen:?}");
            assert_eq!(config.gameplay.radial_opens, RadialOpens::ClickOrHold, "{never_chosen:?}");
        }
        let off: Config = toml::from_str("[gameplay]\nradial_menu = false\n").unwrap();
        assert!(!off.gameplay.radial_menu, "a deliberate off stays off");
        let hold: Config = toml::from_str("[gameplay]\nradial_opens = \"Hold\"\n").unwrap();
        assert!(hold.gameplay.radial_menu && hold.gameplay.radial_opens == RadialOpens::Hold);

        // Through the files: the launcher writes the player's choice, the game saves something else
        // of its own, and the choice is still there (and the other way round).
        let dir = std::env::temp_dir().join(format!("ta_config_radial_{}", profiles::new_id()));
        let path = dir.join(CONFIG_FILE);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "[gameplay]\nplayer_name = \"Old\"\n").unwrap();
        let game = Config::load_from(&path);
        assert!(game.gameplay.radial_menu, "a file from before the menu: on");
        let mut launcher = Config::load_from(&path);
        launcher.gameplay.radial_menu = false;
        launcher.gameplay.radial_opens = RadialOpens::Hold;
        launcher.save_to(&path).unwrap();
        let mut game = game;
        game.audio.music = 0.25;
        game.save_keeping_launcher(&path).unwrap();
        let saved = Config::load_from(&path);
        assert!(!saved.gameplay.radial_menu, "the game's save keeps the player's off");
        assert_eq!(saved.gameplay.radial_opens, RadialOpens::Hold);
        assert_eq!(saved.audio.music, 0.25);
        let mut game = saved;
        game.gameplay.radial_menu = true;
        game.save_keeping_launcher(&path).unwrap();
        assert!(Config::load_from(&path).gameplay.radial_menu, "and turned on again, it is on");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The switches added for what used to be fixed keep it as it was in files from before them
    /// (icons, shake, the ground in the wind, directional impacts and units' replies on; no frame
    /// rate in the corner), and the player's choices round-trip.
    #[test]
    fn new_switches_keep_what_older_files_had() {
        for older in ["", "[gameplay]\nreduced_motion = true\n", "[graphics]\npreset = \"Low\"\n[audio]\nvoice = 0.5\n"] {
            let config: Config = toml::from_str(older).unwrap();
            assert!(config.gameplay.strategic_icons && config.gameplay.screen_shake, "{older:?}");
            assert!(config.graphics.ground_life && config.graphics.directional_impacts && !config.graphics.show_frame_rate, "{older:?}");
            assert!(config.audio.unit_replies, "{older:?}");
        }
        let mut config = Config::default();
        config.gameplay.strategic_icons = false;
        config.gameplay.screen_shake = false;
        config.graphics.ground_life = false;
        config.graphics.directional_impacts = false;
        config.graphics.show_frame_rate = true;
        config.audio.unit_replies = false;
        let back: Config = toml::from_str(&toml::to_string_pretty(&config).unwrap()).unwrap();
        assert_eq!(back, config);
        // The graphics levels leave them alone (a matter of taste, not of the card).
        for level in Preset::LEVELS {
            let mut g = config.graphics.clone();
            level.apply(&mut g);
            assert!(!g.ground_life && !g.directional_impacts && g.show_frame_rate);
            assert_eq!(g.matching_preset(), level);
        }
    }

    #[test]
    fn minimalist_first_person_defaults_off_and_round_trips() {
        for source in ["", "[gameplay]\nclassic_interface = true\n"] {
            let config: Config = toml::from_str(source).unwrap();
            assert!(!config.gameplay.minimalist_first_person);
        }
        let mut config = Config::default();
        config.gameplay.minimalist_first_person = true;
        let saved = toml::to_string_pretty(&config).unwrap();
        let restored: Config = toml::from_str(&saved).unwrap();
        assert_eq!(restored, config);
    }

    /// Driving a unit goes where the player looks unless they chose a tank's controls, the look
    /// at the game's own pace and the right way up, in files from before the choices too; the
    /// choices round-trip, and a sensitivity out of its bounds is held to them.
    #[test]
    fn the_first_person_drive_and_look_default_and_round_trip() {
        for source in ["", "[gameplay]
minimalist_first_person = true
"] {
            let config: Config = toml::from_str(source).unwrap();
            assert_eq!(config.gameplay.driving, Driving::WhereYouLook);
            assert_eq!(config.gameplay.look_sensitivity, 1.0);
            assert!(!config.gameplay.invert_look);
        }
        let mut config = Config::default();
        config.gameplay.driving = Driving::Tank;
        config.gameplay.look_sensitivity = 2.25;
        config.gameplay.invert_look = true;
        let saved = toml::to_string_pretty(&config).unwrap();
        let restored: Config = toml::from_str(&saved).unwrap();
        assert_eq!(restored, config);
        config.gameplay.look_sensitivity = 40.0;
        assert!(config.sanitize());
        assert_eq!(config.gameplay.look_sensitivity, *limits::LOOK_SENSITIVITY.end());
    }

    /// The seasons are the launcher's settings, but the game's options show them too: what the
    /// game changes of them is saved, while the rest of the launcher's section stays as the file
    /// has it, and a season the launcher changed meanwhile is not put back by the game.
    #[test]
    fn the_game_saves_its_own_changes_to_the_seasons() {
        let dir = std::env::temp_dir().join(format!("ta_config_seasons_{}", profiles::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONFIG_FILE);
        Config::default().save_to(&path).unwrap();
        let mut game = Config::load_from(&path);
        let mut launcher = Config::load_from(&path);
        launcher.launcher.window = Some([1200.0, 760.0]);
        launcher.launcher.seasonal_theme = SeasonalTheme::Halloween;
        launcher.save_to(&path).unwrap();
        game.launcher.seasonal_effects = false;
        game.save_keeping_launcher(&path).unwrap();
        let saved = Config::load_from(&path);
        assert!(!saved.launcher.seasonal_effects, "the game's change is kept");
        assert_eq!(saved.launcher.seasonal_theme, SeasonalTheme::Halloween, "the launcher's change is not undone");
        assert_eq!(saved.launcher.window, Some([1200.0, 760.0]), "the rest of the launcher's section stays");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hidden_hints_survive_a_settings_round_trip() {
        let mut config = Config::default();
        config.gameplay.start_tips = false;
        config.gameplay.coach_muted = vec!["metal_full".into(), "builders_idle".into()];
        let text = toml::to_string_pretty(&config).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
        assert!(!back.gameplay.start_tips && back.gameplay.coach_muted.len() == 2);
    }

    /// The companion screen's display, and the hint of its key once given, are kept; a settings
    /// file from before them has the companion on another display than the battle's, and the
    /// hint still to give.
    #[test]
    fn the_companion_screens_display_and_hint_are_kept() {
        let mut config = Config::default();
        config.gameplay.companion_display = r"\\.\DISPLAY2".into();
        config.gameplay.companion_hint_shown = true;
        let text = toml::to_string_pretty(&config).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.gameplay.companion_display, r"\\.\DISPLAY2");
        assert!(back.gameplay.companion_hint_shown);
        let old: Config = toml::from_str("[gameplay]\ncompanion = true\n").unwrap();
        assert!(old.gameplay.companion && old.gameplay.companion_display.is_empty() && !old.gameplay.companion_hint_shown);
    }

    #[test]
    fn accessibility_preferences_survive_a_settings_round_trip() {
        let mut config = Config::default();
        config.gameplay.reduced_motion = true;
        config.gameplay.reduced_flashes = true;
        config.gameplay.high_contrast_cursor = true;
        config.gameplay.cursor_scale = 2.5;
        config.gameplay.message_duration = 4.0;
        config.gameplay.team_markers = true;
        config.gameplay.keyboard_pointer = true;
        config.gameplay.screen_reader_announcements = false;
        config.gameplay.gamepad_deadzone = 0.3;
        config.gameplay.gamepad_sensitivity = 2.5;
        let text = toml::to_string_pretty(&config).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), config);
    }
}

#[cfg(test)]
mod atomic_write_tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    #[test]
    fn concurrent_writers_publish_complete_files_without_sharing_temporary_names() {
        let dir = std::env::temp_dir().join(format!("ta_config_atomic_concurrent_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let legacy_tmp = dir.join("config.tmp");
        std::fs::write(&legacy_tmp, "unrelated recovery data").unwrap();
        let payloads: Vec<_> = (0..8).map(|id| format!("writer = {id}\n# {}\n", char::from(b'a' + id).to_string().repeat(32 * 1024))).collect();
        write_atomic(&path, &payloads[0]).unwrap();
        let barrier = Arc::new(Barrier::new(payloads.len()));
        std::thread::scope(|scope| {
            for payload in &payloads {
                let barrier = barrier.clone();
                let path = &path;
                scope.spawn(move || {
                    barrier.wait();
                    for _ in 0..16 { write_atomic(path, payload).unwrap(); }
                });
            }
        });
        let final_file = std::fs::read_to_string(&path).unwrap();
        assert!(payloads.contains(&final_file), "one complete writer's contents are published");
        assert_eq!(std::fs::read_to_string(&legacy_tmp).unwrap(), "unrelated recovery data");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "successful writes leave no temporary files");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn atomic_replacement_waits_for_a_temporary_windows_sharing_conflict() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::mpsc;
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("ta_config_atomic_sharing_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("record.bin");
        std::fs::write(&path, b"previous complete record").unwrap();
        // A reader such as a scanner can allow reads/writes while denying deletion,
        // which Windows needs when replacing this file with the completed temp file.
        let reader = std::fs::OpenOptions::new().read(true).share_mode(0x1 | 0x2).open(&path).unwrap();
        let payload = vec![73u8; 32 * 1024];
        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let output = path.clone();
        let expected = payload.clone();
        let writer = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            done_tx.send(write_atomic_bytes(&output, &payload)).unwrap();
        });
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(done_rx.recv_timeout(Duration::from_millis(75)), Err(mpsc::RecvTimeoutError::Timeout)), "publication must wait for a transient sharing conflict");
        assert_eq!(std::fs::read(&path).unwrap(), b"previous complete record");
        drop(reader);
        done_rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        writer.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), expected);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "successful retry cleans up its owned temp file");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The settings and the progress are read all the same while another program has their file to itself for a
    /// moment; one that is not there is said to be missing at once.
    #[cfg(windows)]
    #[test]
    fn a_file_held_for_a_moment_is_read_all_the_same() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::{Duration, Instant};
        let dir = std::env::temp_dir().join(format!("ta_config_held_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (settings, progress) = (dir.join("config.toml"), dir.join("progress.toml"));
        let mut config = Config::default();
        config.gameplay.player_name = "Kestrel".into();
        config.save_to(&settings).unwrap();
        CampaignProgress::update_at(&progress, |p| (0..4).for_each(|mission| p.complete("arm campaign", mission))).unwrap();
        let held = |path: &Path, read: &mut dyn FnMut()| {
            let holder = std::fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
            assert_eq!(std::fs::File::open(path).unwrap_err().raw_os_error(), Some(32), "nobody else may read it");
            std::thread::scope(|scope| {
                scope.spawn(move || { std::thread::sleep(Duration::from_millis(60)); drop(holder); });
                read();
            });
        };
        held(&settings, &mut || assert_eq!(Config::try_load_from(&settings).unwrap().gameplay.player_name, "Kestrel"));
        held(&progress, &mut || assert_eq!(CampaignProgress::update_at(&progress, |_| {}).unwrap().completed["arm campaign"], 4));
        let began = Instant::now();
        assert!(matches!(Config::try_load_from(&dir.join("none.toml")), Err(LoadError::Missing)));
        assert!(open_patiently(&dir.join("none.toml")).is_err() && began.elapsed() < PATIENCE / 2, "nothing to wait for");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_atomic_replacement_cleans_up_its_own_temporary_file() {
        let dir = std::env::temp_dir().join(format!("ta_config_atomic_failure_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&path).unwrap();
        assert!(write_atomic(&path, "contents").is_err(), "a directory cannot be replaced by settings");
        assert!(path.is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "failure removes only its temporary file");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
