<p align="center">
  <img src="docs/media/hero.webp" alt="Total Annihilation Reborn: the emblem and title over a battle of twelve thousand units on Mirage Basin, seen as strategic icons; the camera falls to the front line, runs along it past bombers and a fighter's pass, and rises back to the title" width="100%">
</p>

<h1 align="center">The war you remember. The way you imagined it.</h1>

<p align="center">
  <b>Total Annihilation</b> rewrote the strategy game in 1997. <b>TA Reborn</b> is a new engine for it, written from scratch in Rust.<br>
  Point it at the copy you own and the same units, maps and campaigns fight in a lit, living 3D world.
  Twenty thousand units in one battle. A cockpit in every one of them. The community's mods a click away.<br>
  Own Supreme Commander: Forged Alliance as well? Its four factions, its maps and its music join the war.
</p>

<p align="center">
  <a href="https://github.com/Jared-woodruff/TA-Reborn/releases/latest"><img src="docs/media/btn-download.png" alt="Download TA Reborn: free, for Windows, macOS and Linux" height="48"></a>
  &nbsp;
  <a href="#trailer"><img src="docs/media/btn-trailer.png" alt="Watch the trailer: 3½ minutes, filmed in the game" height="48"></a>
  &nbsp;
  <a href="https://ta-reborn.com/"><img src="docs/media/btn-website.png" alt="ta-reborn.com, the project's home" height="48"></a>
</p>

<p align="center">
  <a href="https://github.com/Jared-woodruff/TA-Reborn/releases/latest"><img src="https://img.shields.io/badge/release-1.1.6-d8b456?style=flat-square&labelColor=1f1e1a" alt="Release 1.1.6"></a>
  <img src="https://img.shields.io/badge/windows%20%C2%B7%20macOS%20%C2%B7%20linux-x64%20%C2%B7%20ARM64-9e998a?style=flat-square&labelColor=1f1e1a" alt="Windows, macOS and Linux, x64 and ARM64">
  <img src="https://img.shields.io/badge/built%20in-rust-9e998a?style=flat-square&labelColor=1f1e1a&logo=rust&logoColor=e2deb6" alt="Built in Rust">
  <a href="#credits"><img src="https://img.shields.io/badge/licence-GPL%20v3-e2deb6?style=flat-square&labelColor=1f1e1a" alt="GNU GPL v3 licence"></a>
  <img src="https://img.shields.io/badge/unofficial-fan%20project-78d65c?style=flat-square&labelColor=1f1e1a" alt="An unofficial fan project">
</p>

<a id="trailer"></a>

https://github.com/user-attachments/assets/f542f141-9ce3-4ba4-aaf9-663affe59809

<p align="center"><sub>The trailer, filmed in the game: the same war in TA's 1997 look, then reborn. Music: “Road to War” by Hadal Static.</sub></p>

> [!IMPORTANT]
> **Bring your own copy.** TA Reborn contains no original game data: no units, maps, art, sound,
> music or video. It plays a legitimately owned copy of Total Annihilation, such as the
> *Commander Pack* on [GOG.com](https://www.gog.com/game/total_annihilation_commander_pack) or
> [Steam](https://store.steampowered.com/app/298030/), read in place from where you installed it.
> It is an unofficial fan project, not affiliated with or endorsed by the game's owners.

<p align="center">
  <b>
    <a href="#new-in-1-1">New in 1.1</a> ·
    <a href="#the-battlefield">Battlefield</a> ·
    <a href="#construction">Construction</a> ·
    <a href="#perspective">Perspective</a> ·
    <a href="#command">Command</a> ·
    <a href="#ways-to-play">Ways to play</a> ·
    <a href="#the-launcher">Launcher</a> ·
    <a href="#worlds">Worlds</a> ·
    <a href="#mods">Mods</a> ·
    <a href="#the-archives">Archives</a> ·
    <a href="#get-started">Get started</a> ·
    <a href="#faq">FAQ</a> ·
    <a href="#build">Build</a>
  </b>
</p>

<a id="then-and-now"></a>

## One battle, two eras

<p align="center">
  <img src="docs/media/then-now.webp" alt="One battle shown twice in step, a brass divider sweeping across and back between them: on the left, 1997, TA's own top-down view with its classic panel; on the right, the same moment in TA Reborn, late afternoon light on the river. Core Snappers wade across under fire from the Arm's laser towers and tanks, Thunder bombers pass over and the Commander fires its D-gun" width="100%">
</p>

A brass divider sweeps across **one battle, simulated once and drawn twice**: on its left, Total
Annihilation as it has looked since 1997, from its own view with its own panel; on its right, the
same moment in TA Reborn's light. The old view and the old panel are still in the game, a key and a
setting away.

TA Reborn replaces the engine and nothing else. It reads the game's archives where you installed
them and plays what is in them: every unit by its own script, every map, every campaign mission,
every sound. Everything round them is new.

<p align="center">
  <img src="docs/media/numbers.png" alt="20,000 units in one battle · 29 new worlds · 8 cockpits to ride in · 134 achievements · 14 languages · 3 operating systems" width="100%">
</p>

<a id="features"></a>

## Everything at a glance

<table>
  <tr>
    <td width="33%"><a href="#the-battlefield"><img src="docs/media/tile-battlefield.webp" alt="The battlefield: Arm and Core lines firing across a desert at sunset as a fusion plant explodes" width="100%"></a></td>
    <td width="33%"><a href="#the-battlefield"><img src="docs/media/tile-swarm.webp" alt="20,000 units: a front of fire running to the horizon by night, two armies of ten thousand either side" width="100%"></a></td>
    <td width="33%"><a href="#the-battlefield"><img src="docs/media/tile-nukes.webp" alt="Nuclear strikes: a nuclear blast over a Core island base by night" width="100%"></a></td>
  </tr>
  <tr>
    <td><a href="#construction"><img src="docs/media/tile-construction.webp" alt="Construction: a Krogoth's nano-lattice rising in its gantry at dusk" width="100%"></a></td>
    <td><a href="#perspective"><img src="docs/media/tile-cockpits.webp" alt="A cockpit in every unit: from a Hawk's canopy at sunset, missiles streak into a flight of Core bombers, one blows apart and the fighter banks hard over the sea" width="100%"></a></td>
    <td><a href="#perspective"><img src="docs/media/tile-control.webp" alt="Take control: through a Core Goliath's vision port, IN CONTROL, its cannon fires on the sight and Arm tanks burst apart on a red canyon floor at sunset" width="100%"></a></td>
  </tr>
  <tr>
    <td><a href="#command"><img src="docs/media/tile-command.webp" alt="Command: the radial order ring on an Arm constructor turns into its building purposes, then DEFENCE opens a ring of towers with their costs, the light moving over Big Bertha and the Annihilator" width="100%"></a></td>
    <td><a href="#command"><img src="docs/media/tile-companion.webp" alt="Companion screen: the second screen's page of a battle on Twin Reefs, pushed in from its economy, production and forces to the map, where a card follows the unit under the pointer in the fight on the land bridge" width="100%"></a></td>
    <td><a href="#ways-to-play"><img src="docs/media/tile-modes.webp" alt="Campaigns and Conquest: Conquest's galaxy closing in on the front, then a campaign briefing's picture of a Krogoth" width="100%"></a></td>
  </tr>
  <tr>
    <td><a href="#ways-to-play"><img src="docs/media/tile-replays.webp" alt="Replays, casts and MP4: a replay cast's scoreboard over a tank battle on Redstone Mesas" width="100%"></a></td>
    <td><a href="#the-launcher"><img src="docs/media/tile-launcher.webp" alt="Launcher and mods: the launcher's pages in turn, the Mods library with Supreme Commander's factions, Maps with Highland Rift chosen, Skins with two tanks in the player's own paint, and the four parts of the Supreme Commander import" width="100%"></a></td>
    <td><a href="#worlds"><img src="docs/media/tile-worlds.webp" alt="29 new worlds: a rock adrift over a planet, a lava lake at dusk, a snowy village at dawn and red mesas at sunset" width="100%"></a></td>
  </tr>
  <tr>
    <td><a href="#mods"><img src="docs/media/tile-supcom.webp" alt="Supreme Commander: Forged Alliance's Monkeylord and Ythotha in TA Reborn, missiles arcing overhead, until the Monkeylord explodes" width="100%"></a></td>
    <td><a href="#the-battlefield"><img src="docs/media/tile-skins.webp" alt="Skins: an Arm army marching on a meadow is repainted on the move, from tiger stripes to winter white, the stars and stripes and Halloween purple" width="100%"></a></td>
    <td><a href="#the-archives"><img src="docs/media/tile-archives.webp" alt="The archives: the 1997 bedroom's CRT playing Total Annihilation's intro beside a lava lamp" width="100%"></a></td>
  </tr>
</table>

<p align="center"><sub>Every tile is the game itself, and a link to its chapter.</sub></p>

<a id="new-in-1-1"></a>

## New in 1.1

Four patches since 1.1.0, and the next one coming. Here is the newest of it: each loop links to
its chapter, and [CHANGELOG.md](CHANGELOG.md) has the lot.

<table>
  <tr>
    <td width="33%" align="center"><a href="#the-battlefield"><img src="docs/media/new-dust.webp" alt="Dust-front shockwaves: three solar collectors blow up one after another on a grassy river bank at dusk; each blast throws a lit ring of dust rolling out across the ground" width="100%"></a><br><sub>A big blast throws a ring of dust across the land</sub></td>
    <td width="33%" align="center"><a href="#the-battlefield"><img src="docs/media/new-impacts.webp" alt="Directional impacts: a Core Goliath tank is shelled from the left; at each hit the sparks jet on from where the shell struck, the way it was flying" width="100%"></a><br><sub>A hit's sparks fly on the way the shot was going</sub></td>
    <td width="33%" align="center"><a href="#command"><img src="docs/media/new-ranges.webp" alt="+showranges: with a Commander, two Hammers, a constructor and a missile silo selected and Shift held, every one of their ranges is drawn and labelled on the battlefield (the D-gun, lasers, the silo's missile, sight, build), with the range of the enemy kbot under the pointer" width="100%"></a><br><sub>Type <code>+showranges</code>, hold Shift: every range in play (1.1.2)</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="#mods"><img src="docs/media/new-arcs.webp" alt="Tactical missile arcs: Forged Alliance's UEF missile launchers fire at dusk; the missiles climb straight up on their flames, turn over and arc down onto a group of Cybran tanks" width="100%"></a><br><sub>Forged Alliance's missiles go up, then come down on you (1.1.3)</sub></td>
    <td align="center"><a href="#command"><img src="docs/media/new-moho.webp" alt="Moho upgrades on duty, in time-lapse: an advanced construction kbot on the economy duty reclaims a metal extractor and builds a moho mine in its place" width="100%"></a><br><sub>Builders on duty swap the extractors for moho mines (1.1.4)</sub></td>
    <td align="center"><a href="#mods"><img src="docs/media/new-kit.webp" alt="The modder's kit: a terminal types ta-tools mod new, soak and mod pack with their output, over the mod's own Sprinter kbots firing orange lasers" width="100%"></a><br><sub>A mod that plays, a test battle, a ZIP (1.1.4)</sub></td>
  </tr>
</table>

<br>

<a id="the-battlefield"></a>
<p align="center"><img src="docs/media/chapter-battlefield.webp" alt="Chapter 1, The Battlefield: TA's worlds, lit as they never were. Arm tanks and kbots trade fire with a Core line on a desert at sunset, sparks flying toward the camera; the view rises as a Core fusion plant explodes and its dust front rolls over both lines" width="100%"></p>

Every world has a sky and a light of its own. Hills throw long shadows, and steep faces stand as
walls of rock. Surf breaks on the shores and ships leave wakes. Lava crusts over and glows through
its cracks. Rain soaks the ground and stands in puddles that mirror the sky. A big blast throws a
ring of dust across the land, and a shot that strikes home throws its sparks on the way it went.
And from TA's usual height, the art stays exactly as it was painted.

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/sea.webp" alt="Among palm-fringed islands on a bright morning, an Arm destroyer and a Millennium battleship steam past a Core battle line at close range, guns flashing: shells throw up white spouts, bow waves curl along the hulls, and Core ships burn on the water" width="100%"><br><sub><b>War at sea</b>: a morning broadside among the Hundred Isles</sub></td>
    <td width="50%" align="center"><img src="docs/media/thunders.webp" alt="Out of the setting sun over the Painted Desert, a formation of Arm Thunder bombers sweeps onto a Core outpost: bombs walk through it in fire and flying debris while its missile towers and flak answer, and a Thunder breaks apart in the smoke" width="100%"><br><sub><b>The air war</b>: Thunders out of the setting sun</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/rain.webp" alt="A shower sweeps over a tank battle at dusk: as the rain thickens under a darkening sky, Arm tanks roll in on a Core column, lightning strikes among the Core tanks and lights up the wet field, and the fight erupts in fire and sparks" width="100%"><br><sub><b>Weather</b>: a storm breaks over a tank battle on Sherwood</sub></td>
    <td align="center"><img src="docs/media/lava.webp" alt="At night on a lava world, Core laser towers fire across a glowing channel of molten rock at an Arm column of Zeus kbots and Bulldog tanks; the column bursts into fire and sparks while the lava's veins glow under a starry sky" width="100%"><br><sub><b>Lava worlds</b>: lasers across a molten channel by night</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/krogoth.webp" alt="At dusk on a polar snowfield, a Krogoth strides through an Arm outpost with the camera keeping pace at its feet: missiles climb from its back and lasers flash as the towers and tanks around it burst apart" width="100%"><br><sub><b>Experimentals</b>: a Krogoth strides through an outpost on Polar Range</sub></td>
    <td align="center"><img src="docs/media/nukes.webp" alt="A nuclear missile falls past the moon onto a Core island base; the blast's dust front rolls to the shore and the island burns, reflected in the sea" width="100%"><br><sub><b>Nuclear strikes</b>: the dust front rolls to the shore</sub></td>
  </tr>
</table>

<p align="center">
  <img src="docs/media/swarm.webp" alt="Twenty thousand units fight along a front that runs to the horizon by night; the camera climbs from the Arm's ranks until the front is a river of fire across the plain" width="100%">
  <br><sub><b>Twenty thousand units, one battle</b>, by night on Plains and Passes: the camera climbs from the Arm's ranks until the front is a river of fire</sub>
</p>

<p align="center">
  <img src="docs/media/art-styles.jpg" alt="A Bulldog and a Raider side by side in the two art styles: Enhanced Classic on the left with TA's painted tracks, Reborn on the right with plates, bolts and real track wheels" width="100%">
  <br><sub><b>Two art styles</b>, here a Bulldog and a Raider on Metal Heck: Enhanced Classic keeps TA's own models and paint; Reborn rebuilds every unit, mods' too, with armour plates, bolts and road wheels</sub>
</p>

<details>
<summary><b>More about the battlefield</b>: the renderer, water, time and weather, weight, blasts, skins</summary>

<br>

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/ford.webp" alt="At first light, an Arm column of tanks and kbots wades across a shallow ford in single file, seen from downstream as the rising sun over a wooded hill turns the river to gold around them" width="100%"><br><sub><b>Time of day</b>: an Arm column fords the river at first light</sub></td>
    <td width="50%" align="center"><img src="docs/media/wildfire.webp" alt="Under a full moon, Core Pyros stand at the edge of a burning wood with their flamethrowers roaring into the trees; the whole forest is ablaze and sparks stream up into the starry sky" width="100%"><br><sub><b>Fire</b>: Pyros set a wood ablaze under a full moon</sub></td>
  </tr>
</table>

- **A modern renderer for TA's art**: physically based light, soft shadows that harden at the
  contact, ambient occlusion, HD surfaces that wear paint, soot and embers, and the ground's own
  materials (sand, soil, turf, rock, snow, ice, volcanic rock, metal, lunar dust) told from TA's
  painted colours. On cards that trace rays: ray-traced shadows, occlusion and reflections.
- **Worlds of their own**: smoke over lava, smog over cities, violet over crystal, a black, starry
  sky on the moon and all round the metal worlds. Beyond the map's edge the world runs on, in land
  and sea like the map's own, never copies of it.
- **Water**: surf and whitecaps, shallows graded by depth with caustics on the bed, bow waves and
  wakes, hulls and wading legs seen through the water. Lava crusts and glows; acid looks like acid.
- **Time and weather**: dawn, dusk, a moonlit night (bases light up, aircraft blink their beacons)
  or a full day and night; showers that soak the ground and dry, with lightning while they pour;
  gusts running over the grass in soft cat's paws, sand streaming and snow drifting the way the
  wind blows.
- **Battles with weight**: vehicles squat, dip and lean on their suspension, and roll to a halt
  when told to stop; guns kick their units back and big blasts shove the units round them; walkers
  walk in step with the ground and leave prints the shape of their feet; gunships strafe round what
  they fire on; aircraft fall trailing smoke; ships list and go under.
- **Blasts and hits**: a big blast's shockwave is a ring of dust off the ground, in its colour, lit
  by the sun and casting its shadow (a nuke's too); an EMP's pulse is a band of blue light. A hit's
  sparks fly on from where it struck, the way the shot was going (DIRECTIONAL IMPACTS, on the
  Graphics page, turns that off).
- **3D close to the ground**: TA's painted trees, rocks, crystals, ruins, pipework and relays stand
  as models of TA Reborn's own when the camera comes down to them.
- **Skins**: nineteen built in (Reborn's own; Heritage's battle-worn TA as it was; desert, winter,
  woodland, navy, urban, tiger and night camouflage; Christmas, Halloween and parade dress; and the
  colours of seven nations), for your army, the enemy or both, and an editor to make your own.

</details>

<br>

<a id="construction"></a>
<p align="center"><img src="docs/media/chapter-construction.webp" alt="Chapter 2, Construction: everything is built in front of you. At dusk in a walled Core compound, a Krogoth's green nano-lattice climbs inside its gantry until the giant stands finished, its eye lighting up" width="100%"></p>

Everything is built the way TA built it: a constructor plays its nano-lathe on the ground, a green
lattice rises out of the beams and fills in, and the finished building unfolds. Here the beams are
streams of light that arc and splash, wrecks are reclaimed into metal, and a destroyed building
sags into its rubble.

<p align="center">
  <img src="docs/media/timelapse.webp" alt="A time-lapse from dawn to nightfall: Arm builders raise a whole base beside a river, green nano-lattices of solar collectors, factories, fusion plants and towers rising one after another as the sun crosses the sky and the view draws back" width="100%">
  <br><sub><b>Dawn to nightfall in seven seconds</b>: a whole base rising at Evad River Confluence</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/mex.webp" alt="On the moon, under a black and starry sky, the Arm Commander's nano-lathe raises a metal extractor on its deposit; once finished, the extractor's arms begin to turn" width="100%"><br><sub><b>The first extractor</b> rises on its deposit, here on the moon</sub></td>
    <td width="50%" align="center"><img src="docs/media/solars.webp" alt="Four construction aircraft hover over a beach at dawn, raising a field of twelve solar collectors that open their panels one after another as the sun comes up" width="100%"><br><sub><b>A solar field at dawn</b>, raised from the air</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/lab.webp" alt="At dusk on a snowfield, an Arm kbot lab has opened its yard: a Peewee's green nano-lattice fills in, the finished kbot walks out past the camera, and the next one begins" width="100%"><br><sub><b>Factories at work</b>: Peewees walk out of a kbot lab on the ice at dusk</sub></td>
    <td align="center"><img src="docs/media/sunset-base.webp" alt="At sunset on Red Planet, a ring of Core builders, two construction aircraft hovering among them, streams green nano-beams into a Buzzsaw's lattice until the tower stands finished against the sun" width="100%"><br><sub><b>Building at sunset</b>: a ring of Core builders raises a Buzzsaw on Red Planet</sub></td>
  </tr>
</table>

<br>

<a id="perspective"></a>
<p align="center"><img src="docs/media/chapter-perspective.webp" alt="Chapter 3, Perspective: select a unit, press Q, get in. A Core Krogoth strides across a dawn meadow firing its gauss cannon and a rocket barrage into an Arm firebase, then the camera dives into its cab, where the battle burns beyond the armoured window above the giant's dials and radar" width="100%"></p>

Select a unit and press **Q**. The camera dives into it: onto a tank's turret, into a walker's
head, onto a ship's bridge, up a submarine's periscope, into a fighter's canopy. You ride along
while it goes on with its orders: the mouse looks round, the wheel magnifies the sight, and Escape
climbs back out.

**Then take the controls.** In one of your own ground units, hovercraft or ships, press **E** and
it is yours to drive. It goes where you look: W ahead, A and D to either side, S backs away still
facing what you look at. The mouse aims its guns, which come round to the sight at their own speed,
and a click fires them. The right button fires a unit's other weapon, such as a destroyer's depth
charges or a Krogoth's Annihilator; in a Commander, hold it to charge the D-gun and let go to fire. E again hands the
unit back to its orders.

<p align="center">
  <img src="docs/media/drive.webp" alt="Taking the controls of a Core Goliath at sunset on a red canyon floor: IN CONTROL on the vision port, the tank rolls on where its driver looks and its heavy cannon fires on the sight, Arm tanks bursting apart ahead under the mesas while the dials, radar and gun panel glow below" width="100%">
  <br><sub><b>Take control</b>: drive where you look, the guns on your sight</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/cockpit-fighter.webp" alt="From a Hawk's canopy at sunset, low over the sea: the helmet display locks on to a flight of Core bombers, missiles streak in, one bomber blows apart and the fighter banks hard over the glittering water" width="100%"><br><sub><b>A fighter's helmet display</b>: locked on, low over the sea</sub></td>
    <td width="50%" align="center"><img src="docs/media/cockpit-mech.webp" alt="Inside the Arm Commander's helmet on a lava field at dusk: the sight locks on to a Core Goliath, the D-gun's disintegrator ball erupts on it and the tank flies apart, the Commander's energy, weapons and kill count ticking on the dash below" width="100%"><br><sub><b>The Commander's helmet</b>: the D-gun on the sight</sub></td>
  </tr>
</table>

<details>
<summary><b>More about the cockpits</b>: eight of them, their instruments, driving, whose units you can ride</summary>

<br>

- **Eight modelled cockpits**, made in Blender for TA Reborn: a tank's vision port, a kbot's visor,
  the Krogoth's heavy cab, the Commander's helmet, a ship's bridge, a fighter's canopy, a gunship's
  glass, a gun house's slit in concrete. Their dashes are worn working metal, chipped and
  stencilled, and every window has glass: dust that catches the sun, and in the rain, drops that
  cling and run down it.
- **Instruments for each kind**: a fighter's helmet display (the pitch ladder, the heading tape,
  speed, altitude and the flight path); a tank's sight with its range finder, ammunition and
  turret's bearing; a walker's HUD with its armour by section, torso twist, throttle and weapon
  groups. Every cockpit gives its speed, heading, pitch and roll, the weather outside, the radar
  scope and each weapon's reload: the glass keeps what you aim by, the dash the rest.
- **Driving**: a unit taken over gathers speed at its own acceleration and slips round a tree, a
  post or a corner met square on; walkers turn to face where you look, as a person does. It fires
  where the sight is, with the weapons that would fire there if ordered to, the guns lifting for an
  enemy's range. Its orders wait while you only look round; driven off, it gives them up and stays where
  you leave it. A unit in a formation leaves it. Options, Controls has the look's
  sensitivity, an inverted look and tank controls. On a controller the right stick looks and aims,
  the left drives as gently as it is pushed, Y takes control and lets it go, RB or A fires,
  and B is the right click.
- **Yours, an ally's, or anyone's**: ride along with an ally's unit, or any unit in a replay or as a
  spectator. You hear the battle from inside the hull, the glass cracks as it wears, the cabin lamp
  stutters as the hull fails, and a unit lost takes its signal with it.
- **Any screen**: on an ultrawide screen the cab's walls go on round the view, and on a 4:3 or 16:10
  one the whole dash stays in view. A Minimalist First-Person View (Options, Interface) leaves only
  a sight with its range, a wireframe of the unit with its turret turning, its health and a radar.

</details>

<br>

<a id="command"></a>
<p align="center"><img src="docs/media/chapter-command.webp" alt="Chapter 4, Command: give the order, armies move as armies. A Core army stands scattered across a snowfield at dawn, long shadows on the snow; one order, and tanks, kbots and missile trucks shuffle into neat rows, the front line ahead and the anti-air behind, as the camera cranes down to them" width="100%"></p>

A group sent somewhere forms up, the short-ranged in front, and marches at the pace of its slowest
unit. A right-click on a unit rings its orders round the pointer. A constructor put on duty runs
the economy by itself, and an advanced one swaps the extractors for moho mines when the time
comes. And every key and command of TA's is still there: type `+showranges`, hold Shift, and every
range in play is drawn.

<p align="center">
  <img src="docs/media/deck.webp" alt="The radial order ring on an Arm Advanced Construction Vehicle in a base on a tropical island: the light moves over Repair and then BUILD, the ring turns into the building purposes, then DEFENCE opens a ring of towers with their costs (Big Bertha, Annihilator, Protector, Flakker...), the Annihilator is chosen and its ghost, with its range, is set down on the grass, and the constructor drives off and starts building it" width="100%">
  <br><sub><b>The command deck</b>: the minimap top right, the economy in the top bar, the selection and its orders below; the radial menu on any unit</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/duties.webp" alt="Constructors on the repair duty after a fight on Highland Rift: “On duty: REPAIR”, and two FARKs and an Advanced Construction Vehicle, each tagged REPAIR, drive out by themselves to a battered Arm line burning among Core wrecks, mend its tanks and kbots one by one, the health bars filling from red to green and the fires going out, then head home (sped up)" width="100%"><br><sub><b>Duties</b>: give constructors a standing job (economy, repair, reclaim or defence) and they get on with it</sub></td>
    <td width="50%" align="center"><img src="docs/media/fog.webp" alt="The fog of war over Sunscar Dunes at dusk: only the sand our units can see is in colour, the rest is grey; red radar blips creep through the fog towards our base, an Arm Jeffy races out and its sight reveals them as a column of Core Raiders, they destroy it, its light goes out, and the raiders are blips in the fog again, still coming" width="100%"><br><sub><b>The fog of war</b>: drifting edges, radar blips, last-known ghosts</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/strategic.jpg" alt="The strategic zoom over a war on Sapphire Reach: every unit drawn as an icon of its kind, the Arm's blue firing lines facing the Core's red ones across a gap full of explosions, a formation of Arm bombers (triangles) flying in from the west and the Core's from the east, the two fleets (diamonds) trading broadsides in the channel to the north, each Commander a star" width="100%"><br><sub><b>Strategic zoom</b>: pull back and every unit becomes an icon</sub></td>
    <td align="center"><img src="docs/media/classic.jpg" alt="TA's own 1997 interface, side bar, build pictures, order buttons and resource bars, over a fight on Painted Desert: the Arm Commander raises a laser tower while Peewees and Hammers trade fire with Core A.K.s and Thuds at the foot of a mesa, lasers and explosions between them" width="100%"><br><sub><b>Or TA's own 1997 interface</b>, in TA's oblique view, crisp at any size</sub></td>
  </tr>
</table>

**A second screen for the war.** The companion screen (Alt+C) fills another display with the
battle's map, every unit on it marked, beside your economy, your forces, your factories and the
battle's events. Box units in on it, line them up and send them from it. With one display it opens
over the battle; watching a replay, it becomes a caster's console.

<p align="center">
  <img src="docs/media/companion.jpg" alt="The companion screen at 31:16 of a battle on Twin Reefs: the map of the two islands with our army crossing the land bridge into a fight, a card on one of our Warriors (attacking a Snapper), the economy with its charts, what is being spent and produced, our forces and the latest events" width="100%">
  <br><sub><b>The companion screen</b>: the whole battle on a second display, its map taking orders</sub>
</p>

<details>
<summary><b>More about command and control</b>: the deck, the radial menu, duties, formations, TA's controls, the companion screen, accessibility</summary>

<br>

- **The command deck**: the selection's card says what it is doing; beside it the kinds in a mixed
  selection, a factory's or a constructor's queue, or one kind's figures. The orders keep their
  keys, the standing orders show their setting with lamps, and units are pictured by portraits drawn
  from their own models in their owner's colours.
- **The radial menu**: right-click (or hold the button) on one of your units and its orders unfold
  in a ring of gunmetal and brass round the pointer: attack, stop, its fire and move orders,
  perspective, self-destruct; a factory's units with their costs, a builder's buildings by purpose;
  each plate with its key, picked by the mouse, the keys or a gamepad's stick.
- **Duties**: *Economy* (extractors and power, then metal makers; once the free metal in reach is
  taken, an advanced constructor reclaims the extractors and raises moho mines in their place),
  *Repair*, *Reclaim* or *Defence*, from the DUTY button, Alt+D or the radial menu. A constructor on
  duty is tagged on the map, kept in saved games, says what it is waiting for, and is yours again
  with any order.
- **Armies move as armies**: a group order lays its units out in a formation, as in Supreme
  Commander, and they arrive in shape, facing the way they went. The movement rule "As in TA" keeps
  the old way.
- **TA's controls, all of them**: Ctrl+click force fire, the Ctrl+letter selections, TA's order
  keys, F1 on a unit for everything TA told about it, factories that feed their squads, the chat
  commands, and TA's own top-down view (F5). `+showranges` makes Shift show every range of the
  selection and of the unit under the pointer, on the battlefield and the minimap, and round the
  pointer the blast a shot would make there.
- **And modern ones**: area orders, formation lines drawn with Ctrl+drag, factory routes, control
  groups with a bar of their own, camera bookmarks, idle alerts, a battle history (Alt+H), units
  that give way to each other in traffic. A building hovered says what it makes and uses, and an
  attack, an ally's signal or the coach's advice comes with LOOK (F3 steps back through them).
- **TA's rules of engagement**: each weapon picks its targets as TA's files say (anti-air leaves
  tanks and ships alone), and the long-range guns are built holding their fire. A nuke fired at a
  unit comes down where the unit stood at the launch, its radar path counting the seconds.
- **The companion screen** (Alt+C; Options, Interface chooses its display): your Commander ringed by
  its health, idle builders pulsing, fights glowing, the enemy's buildings where you last saw them;
  MOVE, ATTACK, FIGHT, PATROL and GUARD under the map; beside it your economy with charts of the
  whole battle, your control groups, factories and allies (SHARE, GIVE), and the battle's events
  with LOOK. An alarm sounds when your Commander is under attack or a nuke is launched, and a larger
  screen shows more rather than the same larger.
- Rebindable keys, with Ctrl, Alt and Shift, and mouse buttons too (those that turn and move the view
  among them), left- or right-button orders, gamepads (the Steam Deck's too), colour-blind colours,
  interface scaling and reduced motion ([accessibility guide](docs/ACCESSIBILITY.md)).

</details>

<br>

<a id="ways-to-play"></a>
<p align="center"><img src="docs/media/chapter-modes.webp" alt="Chapter 5, Ways to Play: pick your war. The menus as places, one dissolving into the next: a campaign briefing typing out its incoming transmission, Conquest's galaxy, an enemy Commander's taunt over a snowy night battlefield, a replay cast as a broadcast, and a victory counting up" width="100%"></p>

Every campaign of your install, briefed as TA gave them. Skirmish for ten. A galaxy to conquer
system by system. Thirteen scenarios with goals of their own. Multiplayer that stays in step. And
every battle recorded, to watch back as a broadcast, cast from a second screen, or save as a film.

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/skirmish.jpg" alt="The skirmish setup on The World, Earth's map for up to ten players: you and five computer players in two teams, each with its own difficulty, play style (Rush, Air, Tech, Naval, Turtle) and income bonus" width="100%"><br><sub><b>Skirmish</b>: up to ten players in teams on every map of your install</sub></td>
    <td width="50%" align="center"><img src="docs/media/briefing.jpg" alt="A campaign briefing, Krogoth Encounter: the incoming transmission types out its story beside the mission's picture, with the objectives, the theatre of operations and the voice's waveform" width="100%"><br><sub><b>The campaigns</b>, briefed as TA gave them: an incoming transmission</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/conquest.jpg" alt="Conquest's galaxy: the Arm's systems in blue behind their front line, the routes to the systems within reach, and Crystal Cracked chosen to attack, with its map, its enemy, the reactors it brings and the force ready to go" width="100%"><br><sub><b>Conquest</b>: take a galaxy of TA's worlds system by system</sub></td>
    <td align="center"><img src="docs/media/scenarios.jpg" alt="The Scenarios page: thirteen battles set up in advance, each with its own goal; Until Dawn chosen, holding a ridge in Timberline through a night of rain, with its map, briefing and objectives" width="100%"><br><sub><b>Scenarios</b>: thirteen battles with goals of their own</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/victory.webp" alt="The result of an 18-minute win on Highland Rift counting up: VICTORY, the battle's figures, its best unit and key moments, and the service record with the XP by source, a promotion to Captain and two achievements" width="100%"><br><sub><b>The debrief</b>: what decided the battle, your figures, your best unit</sub></td>
    <td align="center"><img src="docs/media/photo.jpg" alt="A photo from photo mode's tilt-shift lens: the Arm's ranks drawn up across a green plateau like toy soldiers as two Core Krogoths stride into the gap amid explosions, the near and far ground blurred" width="100%"><br><sub><b>Photo mode</b>: freeze or slow the battle; lenses, looks, tilt-shift, up to 4K</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/cast.webp" alt="A replay cast as a broadcast: the scoreboard head to head, each side's army a tug of war, over the action camera's view of a tank battle on Redstone Mesas" width="100%"><br><sub><b>The cast view</b>: replays as a tournament's broadcast</sub></td>
    <td align="center"><img src="docs/media/companion-cast.jpg" alt="The companion screen as a caster's console, watching a replay of Kill the Middle: the map with every unit and the fight ringed, the replay's timeline and controls, the players, the battle's big moments to seek to (The biggest battle at 16:53), the followed player's economy and forces, and the events" width="100%"><br><sub><b>The caster's console</b>: a replay run from the second screen</sub></td>
  </tr>
</table>

| Mode | What it is |
| --- | --- |
| **Skirmish** | Up to ten players in teams (free for all, you against all, two teams, or your own), computer players at three levels, each with a play style and a BONUS for a harder fight, starting rules, mutators, TA's line of sight choices; Supreme Commander's four factions as sides once imported |
| **Campaigns** | Every campaign of your install (Arm and Core, The Core Contingency's, Battle Tactics'), with TA's own mission scripts and briefings |
| **Conquest** | A galaxy of TA's worlds taken system by system: rewards for every system held, counter-attacks to beat off, veterans carried from battle to battle, and a Commander who earns perks at each promotion |
| **Scenarios** | Last Stand, King of the Hill, Extraction, Decapitation, Doomsday Clock, Metal Rush, Armageddon, Endless Siege, Until Dawn, Titans, Iron Rain, The Armistice and Brothers in Arms, on three difficulties; your own and mods' as TOML files |
| **Multiplayer** | Lockstep over a local network or the internet: a lobby, spectators, chat, rejoining, an ally taking over a lost player's army |
| **Replays** | Every game recorded: seek, rewind, watch it as a cast or from the caster's console, see its highlights, or **export it as an MP4** (720p to 4K, with its sounds and music); EXPORT CLIP cuts its best 30 or 60 seconds for social media, vertical or horizontal |
| **Tutorial** | Five short lessons, each step spoken aloud in thirteen languages, and field notes on the loading screen |

<a id="computer-players"></a>

### Someone to fight

<p align="center">
  <img src="docs/media/transmission.webp" alt="An enemy transmission: Warden Hex, a Core machine intelligence met before, comes in at the top left with ‘Again, Commander. This time the outcome has been calculated.’ while our Commander builds on snowy Frostfall Hollow at night" width="80%">
</p>

The computer players run their economies and tech, build defences, raid, send attack waves, air
strikes and nukes, fight at sea and ferry armies across the water. **They play fair**: a computer
player knows only what a player in its seat could. It sees what its team's units see, takes a radar
blip for no more than a blip, and sends a scout to find your base before it plans its war. Hard not
hard enough? Give one a **BONUS**, up to twice the income and build power.

**They also talk.** Each enemy is a persona with a name and a title (an Arm field commander, a Core
machine intelligence, a mercenary), and their lines come in as transmissions: static as the link
is made, the words typed out as they speak. They greet you, taunt you, answer what you ask on the
chat line, mourn their experimentals, make a last stand when their factories fall. And they
remember you: an enemy Commander you have fought before greets you by who won last time.

<details>
<summary><b>More about the computer players, highlights and cheats</b></summary>

<br>

- **Hard** pulls hurt units back for repairs, concentrates its fire and fights island wars from the
  air. Every level starts from the map's start positions, as you do, scouts for your base (by air
  across water) and remembers your buildings as it last saw them.
- **BONUS** (OFF, +25%, +50% or +100%, under each computer player on the skirmish page and in a
  lobby's computer seats; QUICK BATTLE ▾ gives its opponents one): more metal and energy from its
  buildings and what it reclaims, and builders and factories that build faster. Its units' health,
  speed and weapons are unchanged, and the battle, its result and the list of saved games and
  replays say who had one ("Reborn AI (Hard +50%)"). Campaign missions, scenarios and Conquest have none.
- **They guard their economy from the air**: once they have seen your bombers or gunships (or an
  air plant of yours), anti-aircraft goes up by their extractors, power and factories, with fighters
  on patrol. Playing Supreme Commander's factions, they climb its tiers, upgrading their factories
  as their income grows.
- **They answer a nuke and keep a truce**: once they know of your missiles (your silo seen, or a
  launch heard, as every player hears one), anti-nuclear cover is their advanced constructors' first
  job. In a skirmish with a ceasefire (no rush), they build behind it, gather at their rally points
  in its last seconds and go in as it ends.
- **Their transmissions** go quiet at once with Options, Gameplay: ENEMY TRANSMISSIONS (a
  scenario's story still comes in).
- **Two to choose from, and more from mods**: each computer's seat plays Reborn AI, TA Reborn's
  own, or **TA42 AI**, which comes with the game as a mod: it charts the map in zones, keeps a ledger
  of the threats in each, sends its forces at your richest ground and calls them home when its base
  is threatened, in eight styles. Mods can bring computer players of their own, each run in a
  sandbox that sees only what its side sees; TA42 AI's source (`sdk/ta42`) is the example to start
  from.
- **Highlights**: after a battle, its decisive moments replay with a circling camera and slow
  motion; WATCH HIGHLIGHTS is a click away on the result page.
- **Cheats** work in single player: TA's codes (`+atm`, `+nowisee`, `+radar`…) and new ones (`+god`,
  `+instant`, `+spawn peewee 10 enemy`), with a panel that places any unit anywhere. A cheat costs
  the battle its career: its XP, records and achievements are taken back.

</details>

<br>

<a id="the-launcher"></a>
<p align="center"><img src="docs/media/chapter-launcher.webp" alt="Chapter 6, The Launcher: mods, maps, skins and your career, a click away. The pointer clicks through the launcher's pages: Play shows a battle photo in its banner, Mods has Supreme Commander's factions chosen, Maps has Highland Rift picked from the favourites, Skins turns two tanks in the player's own paint, and Profile shows a Colonel's service record" width="100%"></p>

The launcher finds your GOG or Steam copy by itself, checks what is there, sets the graphics up for
your computer and tells you when there is a new version. Its Play page puts **your battles** a
click from going on: the last save to continue, the last replay to watch, a REMATCH of the skirmish
you last set up and your campaign's NEXT MISSION. If the game ever crashes, the same page has the
ways back in.

<p align="center">
  <img src="docs/media/launcher-play.jpg" alt="The launcher's Play page shows READY FOR DEPLOYMENT over the player's own battle photo, with the mod set, a quick start to every mode, and the last battle's save and replay. Below them are CONTINUE, WATCH, REMATCH and NEXT MISSION (Arm Campaign, mission 19 of 25)" width="100%">
  <br><sub><b>Play</b>: your battles a click from going on, REMATCH and NEXT MISSION beside them</sub>
</p>

**OPTIMISE FOR THIS PC** tunes the graphics in a click, every change shown before it is made.
**QUICK BATTLE** sets you against as many computer players as you ask for, as hard as you ask, on
any map. **Mod sets** switch a whole load order in one go. And your **service record** keeps the
career: rank, medals and every battle you have fought.

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/launcher-mods.jpg" alt="The Mods page: a library of sixteen mods shown with their pictures, from Talon and TA: Twilight to the four Supreme Commander imports. Supreme Commander factions is chosen: its data checks passed, with no errors or warnings, and it needs TA Reborn 1.1.4" width="100%"><br><sub><b>Mods</b>: the community's conversions and your imports, every one checked</sub></td>
    <td width="50%" align="center"><img src="docs/media/launcher-maps.jpg" alt="The Maps page: the player's favourites and TA Reborn's own maps as cards. Highland Rift is chosen, and the new details pane shows its ten start positions, QUICK BATTLE and SET UP SKIRMISH" width="100%"><br><sub><b>Maps</b>: every map's own terrain and starts, a QUICK BATTLE on any of them</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/launcher-skins.jpg" alt="The Skins page: twenty unit skins as cards, with the player's own Ridge Runner chosen. An Arm Stumpy and a Core Raider stand face to face in its olive and sand splinters" width="100%"><br><sub><b>Skins</b>: nineteen built in, and your own beside them</sub></td>
    <td align="center"><img src="docs/media/launcher-profile.jpg" alt="The Profile page's service record: Vance, a Colonel at level 76 with five showcased achievements and the rank of Brigadier ahead. Below are 268 battles, 191 victories, 334 hours, 93 of 134 achievements, XP by source, battles by mode and best battles" width="100%"><br><sub><b>Your service record</b>: XP, 21 ranks, 134 achievements, every battle</sub></td>
  </tr>
</table>

<details>
<summary><b>More about the launcher</b>: your battles, mods, maps, skins, commander profiles, the benchmark</summary>

<br>

<p align="center">
  <img src="docs/media/launcher-optimise.jpg" alt="Settings, Graphics: OPTIMISE FOR THIS PC reads a benchmark run three minutes earlier and recommends Ultra graphics. It lists each change, among them Ultra shadows and effects, 4x antialiasing and ambient occlusion, beside APPLY THESE SETTINGS" width="100%">
  <br><sub><b>Optimise for this PC</b>: the benchmark's settings, applied with a click</sub>
</p>

- **Your battles**: the newest saves and replays, each naming the mods it needs (and offering to
  turn them on); REMATCH starts the skirmish you last set up straight into battle, NEXT MISSION
  opens your campaign's next briefing, and ALL SAVES AND REPLAYS the game's own list of them.
- **Ways back in**: after a crash, or a start that failed, the Play page says what happened and
  offers CONTINUE FROM AUTOSAVE, WATCH TO THE CRASH (the replay the game kept), TRY WITHOUT MODS,
  SAFE GRAPHICS (a window, Low, no ray tracing) and, on Windows, the other graphics API, each for
  that start alone: your settings and mods stay as they are.
- **Mods**: the catalogue's community conversions (TA: Escalation, Total Mayhem, Talon, Total
  Battletech, The Final Frontier and more) and your own in one library, a plate for any mod without
  a picture of its own. Install in a click, update all, see what each mod changes, drag the load
  order into place and save it as a **mod set**; a mod's dependencies come on with it, and an update
  keeps the version it replaced, to roll back to. Every mod is checked in the background against
  the game without it, so what it breaks counts and what was broken before does not.
- **Maps**: cards with each map's own terrain, filters by players, size, world and source,
  favourites (first in the game's map lists too) and a random pick. The details pane has the
  numbered start positions, QUICK BATTLE (your commander's side against as many computer players as
  you ask, as hard as you ask; SURPRISE ME picks one of your favourites), SET UP SKIRMISH, EDIT A
  COPY and HIDE FROM BATTLES. Map archives import in a click, several at once.
- **Skins**: a skin's preview puts an Arm and a Core unit face to face (tanks, kbots, commanders,
  aircraft or buildings); use it for your army or the enemy's, or **make your own** in the editor (a
  pattern from tiles in your colours, palettes, finish and weathering, pictures of your own on the
  armour, all live, with undo) and share it as a `.taskin` pack ([guide](docs/UNIT_SKINS.md)).
- **Commander profiles**: several people on one device, each with their own settings, saves,
  campaign progress and service record. XP for time, kills, building, captures, economy and
  results; **twenty-one ranks** from Recruit to Commander, service stars past level 100; **134
  achievements** in six categories and four tiers, each with its medallion and a picture of the
  moment ([catalogue](docs/ACHIEVEMENTS.md)); a match history with WATCH on every battle whose replay
  is still kept.
- **Benchmark**: eight staged scenes on TA Reborn's own worlds, up to twenty thousand units at once,
  then the settings and what each effect costs. Scores for your graphics card, processor and memory
  against an RTX 4080 with a Ryzen 9 5950X (10,000 each), and the settings that hold 60 frames a
  second; a quick run takes about a minute and a half.
- **And**: SKIP THE INTRO for PLAY to go straight to the game's menus; TA's calmer music playing
  quietly; seasonal dress at Halloween, Christmas and the New Year; brass pointers that breathe; F1
  for the keys, and Ctrl+F to find a setting, a page, a mod, a map or a skin by name. A right-click
  on any card opens what can be done with it, and a file dropped on the window goes where it
  belongs: maps to the maps, a mod to the mods, skins to the skins. The keys and a controller work
  every page, and on a Steam Deck in Game Mode, Steam's keyboard comes up for typing. The Windows
  setup's copy updates itself in a click; others are shown the new release.

</details>

<br>

<a id="worlds"></a>
<p align="center"><img src="docs/media/chapter-worlds.webp" alt="Chapter 7, New Worlds: twenty-nine maps of its own. Red mesas at sunset, a rock adrift in space over a planet, the Earth's Atlantic and Europe from high, a lava lake glowing at dusk and a snowy village's clock tower at dawn" width="100%"></p>

Twenty-nine maps of TA Reborn's own, grown by its map generator and shipped with the game, beside
every map of your install. The duels and team maps are point-symmetric, every base has level
ground and its metal close by, and on land maps a tank can drive from every base to every other.
The real places are as they are, their bases at their cities. And if you own Supreme Commander:
Forged Alliance, its skirmish maps can join them, made from your copy ([Mods](#mods)).

<p align="center">
  <img src="docs/media/worlds.jpg" alt="Nine of TA Reborn's own worlds: the red mesas of Redstone Mesas, the lava lake of Furnace Caldera at dusk, Greenmantle's rainforest lake in the rain, Starfall Expanse's rocks over a planet, The World's Europe and Greenland from high, Hammerfall Works' metal decks, the Crescent Keys' islands, First Light Peaks' snowy clock-tower village and Timberline's river and lake" width="100%">
</p>

| | |
| --- | --- |
| **Forests** | Mossvale, Timberline, Greenmantle, and Highland Rift's river canyon |
| **Deserts** | Sunscar Dunes, Redstone Mesas, Mirage Basin |
| **Islands** | Twin Reefs, Crescent Keys, Stormbreak Archipelago, Sapphire Reach, and Shore to Shore Reborn's two coasts across a wide ocean |
| **Fire** | Embergate, Furnace Caldera, Obsidian Wastes, Cinder Basin's molten rivers |
| **Metal** | Foundry Deck, Reactor Grid, Hammerfall Works: decks of plating over coolant canals |
| **Space** | Rift Belt, Lagrange Station, Starfall Expanse: rocks adrift over a planet, joined by gantries |
| **Winter** | Frostfall Hollow, Hollyridge, Midnight Square, First Light Peaks: villages lit by night, fireworks at New Year |
| **Real places** | Australia, the United States and the whole world, their coasts and lakes from Natural Earth |

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/australia.webp" alt="A squadron of twelve Arm bombers flies north over TA Reborn's Australia map, crossing the south coast above Spencer Gulf with the whole continent ahead, Cape York and New Guinea on the horizon" width="100%"><br><sub><b>Australia</b>, 28 x 24 for eight players, crossed by a bomber squadron</sub></td>
    <td width="50%" align="center"><img src="docs/media/space.webp" alt="Twelve Arm bombers fly in over a glowing planet towards Lagrange Station, six rocks adrift in space round a central one, joined by gantries, under stars and a violet nebula" width="100%"><br><sub><b>Lagrange Station</b>: six rocks round a station, a planet far below</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/christmas.webp" alt="At dusk in Hollyridge's snowy village, a patrol of Arm Peewees walks into the square and gathers round the great fir, lit with lights and a star, by snowmen, presents and lanterns" width="100%"><br><sub><b>Hollyridge at Christmas</b>: a patrol gathers round the great fir at dusk</sub></td>
    <td align="center"><img src="docs/media/newyear.webp" alt="Fireworks burst in every colour over Midnight Square's clock tower as the camera rises over the snowy town at midnight, the Arm's and the Core's Commanders standing together in the square" width="100%"><br><sub><b>Midnight Square</b>: a truce under the fireworks</sub></td>
  </tr>
</table>

<br>

<a id="mods"></a>
<p align="center"><img src="docs/media/chapter-mods.webp" alt="Chapter 8, Mods and Making: the big conversions play, make your own. TA: Escalation's Zenith command ship beams down into a clash of experimentals, Total Mayhem's artillery walkers shell the Arm's line across a meadow, and Forged Alliance's Monkeylord and Ythotha come up a land bridge as missiles fall on the enemy's shields" width="100%"><br><sub>TA: Escalation, Total Mayhem, then Forged Alliance's Monkeylord and Ythotha</sub></p>

Mods need no code. They load from folders or TA's own archives, and the big conversions install
from the launcher and play with all their units. Then make your own: maps in the editor, skins in
theirs, scenarios as plain files, and units with the modder's kit that comes with the game.

**Supreme Commander, from your own copy.** Own Supreme Commander: Forged Alliance, and the
launcher's SUPREME COMMANDER… brings it in, in one go: its skirmish maps; its four factions, the
UEF, the Cybran, the Aeon and the Seraphim, with their own models, sounds, weapons, shields,
transports and abilities, their tactical missiles climbing and arcing down as in their own game;
its soundtrack; and its menus' look. None of it ships with TA Reborn: it is all made on your
computer, from the game you own.

<p align="center">
  <img src="docs/media/supcom.webp" alt="Forged Alliance's four factions fighting in TA Reborn on Seton's Clutch: behind a Cybran Monkeylord and a Seraphim Ythotha, rows of missile launchers fire tactical missiles in high arcs at UEF and Aeon armies under shield domes, until the Monkeylord explodes" width="100%">
  <br><sub><b>Forged Alliance's factions in a TA Reborn battle</b>: missiles in high arcs, shields, a Monkeylord, all made from your copy</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/supcom-import.jpg" alt="The launcher's Supreme Commander wizard has found the GOG copy of Forged Alliance. It offers four parts, each made into a mod: the factions (4 factions, 367 units), the music (21 tracks), the menus' look and 54 skirmish maps" width="100%"><br><sub><b>One import</b>: the factions, the music, the menus' look and the maps</sub></td>
    <td width="50%" align="center"><img src="docs/media/supcom-menus.jpg" alt="TA Reborn's Single Player menu in Supreme Commander: Forged Alliance's look: its steel panels and colours over its picture of a planet beneath a holographic star map" width="100%"><br><sub><b>MENU THEME</b>: TA Reborn's menus in Forged Alliance's look</sub></td>
  </tr>
</table>

**New powers for every mod.** What the factions needed, any mod can now use: sounds of its own,
weapons with their own flashes, trails and effects, shields, transports with several slots,
teleporters, drones, factories on the move, stealth fields, stuns and more, each a few keys in the
mod's own data ([the keys, at a glance](docs/MODDING.md#ta-reborns-own-keys-at-a-glance)). A mod
can bring its own scenarios, soundtracks, mutator presets, strategic icons and translations too,
and a map its own time of day and weather.

https://github.com/user-attachments/assets/b44fe6a3-aee2-45a2-9089-c0c89a3972f6

<p align="center"><sub>Mod support, filmed in the game: TA: Escalation and Total Mayhem installed by the launcher, Supreme Commander: Forged Alliance made into mods from your own copy, the modder's kit, the map editor and the new powers. The mods are their teams' work: the TA: Escalation Mod Group and Mayhem Inc. Music: “The War Reborn” by Hadal Static.</sub></p>

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/editor.jpg" alt="The map editor on a copy of Crescent Keys: the Raise tool's radius and strength, the islands tinted and contoured by height, six numbered start positions and the minimap" width="100%"><br><sub><b>The map editor</b>: shape the ground, paint, place features and starts, test-play</sub></td>
    <td width="50%" align="center"><img src="docs/media/info.jpg" alt="TA's F1 page on Forged Alliance's Seraphim Ythotha in TA Reborn: an experimental assault bot's health, cost, build time and sight, and its Gatling Plasma Cannon's damage and range" width="100%"><br><sub><b>F1 on any unit</b>: everything TA's data says about it, mods' units too</sub></td>
  </tr>
</table>

<details>
<summary><b>More about mods and making</b>: new powers, what a mod can bring, saved games, the checks, the editor, Supreme Commander, the modder's kit</summary>

<br>

- **How mods load**: later ones over earlier ones, and the rules and the computer players read
  their units' properties. A mod's archive named like one of the game's takes its place, as
  installing it in TA's folder did, and mods made for patched original engines can load their own
  sides.
- **The big conversions play**: TA: Escalation, Total Mayhem and TA: Enhanced install from the
  launcher (or from the file you downloaded) and play with all their units: painted however many
  textures they bring, their walkers and turrets moving as their scripts tell them, their missiles
  guided, their nukes nuclear, their upgrades and modules built.
- **New powers for mods**, each a key TA itself ignores, so a mod that gives them still loads in TA
  ([the keys, at a glance](docs/MODDING.md#ta-reborns-own-keys-at-a-glance)): **sounds** (add-ons
  laid over TA's sound table, sets of variants, a unit's own deaths, engines and work, a side's
  announcer); **how weapons look** (muzzle flashes and trails, a shot's true colours and width,
  missiles that climb and arc down, effects of the mod's own in `effects/*.tdf`); **abilities**
  (minimum ranges, weapon toggles, stealth fields and jammers, remote viewing, stuns, mending auras,
  enhancements that make metal and energy); **shields** (domes that stop the enemy's shots from
  outside, personal shields, at an energy cost); and **logistics** (air transports with several
  slots, teleporting, drones, factories that move). The computer players switch the toggles, raise
  the shields and fill the transports too.
- **What else a mod can bring**: [scenarios](docs/MODDING.md#scenarios), listed on the Scenarios
  page under the mod's name; soundtracks, offered by SOUNDTRACK and in the jukebox; mutator presets
  on the MUTATORS tab; [strategic icons](docs/MODDING.md#strategic-icons) for its units (four
  shapes are new); and [translations](docs/MODDING.md#translations) of its words, and of TA's own
  units, shown at once in the language picked. A map can name
  [its own time of day, weather and world](docs/MODDING.md#a-maps-time-of-day-weather-and-world).
- **Saved games and replays remember their mods**: each keeps the mods it was played with, by name,
  version and contents, and only those that change the battle. Opening one whose mods are missing,
  off or changed offers to turn them on (and to keep them as a mod set), to get them in the
  launcher, or to load it anyway.
- **Every mod is checked** for its files, references, sounds, effects and packaging, against the
  game without it; a readable report says where and how to fix it, and how TA Reborn plays what the
  mod uses of TA's later engines and of its own abilities, shields and logistics
  ([MOD_VALIDATION.md](docs/MOD_VALIDATION.md)). The [modding guide](docs/MODDING.md) covers mods
  for players and their makers.
- **The map editor** works on new maps or copies of existing ones: tools by name, a status bar, the
  map in miniature, a check for problems and TEST PLAY; it takes your pictures as heights, art or
  tile brushes, scatters features, and saves maps as mods the skirmish page lists at once.
- **Supreme Commander, made from your copy** (GOG's Gold Edition or Steam's; the original Supreme
  Commander alone will not do): SUPREME COMMANDER… on the Mods and Maps pages makes its
  [maps](docs/SUPCOM_MAPS.md), [factions](docs/SUPCOM_UNITS.md), [soundtrack](docs/SUPCOM_MUSIC.md)
  and [menus' look](docs/SUPCOM_MENUS.md) into mods of TA Reborn's own, all at once or one at a
  time. The maps keep their land, painted ground and cliffs that still stop tanks, mass points as
  metal (your downloaded and Forged Alliance Forever maps too); the factions keep every unit's own
  model, paint, numbers, sounds and weapons, a side each in skirmish; the soundtrack plays in TA's
  place, beside it or by side; MENU THEME dresses the menus and the modern HUD. When a later TA
  Reborn makes them better, UPDATE ALL makes them again. Online, everyone in a battle with the
  factions needs them, made by the same version of TA Reborn.
- **The modder's kit**: `ta-tools` comes with the game. `mod new` makes a mod that plays at once
  (with a unit of its own, the Sprinter, a fast laser kbot), `validate-mod` checks it as the
  launcher does, `soak` has two computer players fight a battle with it and tells what they built
  and what went wrong, and `mod pack` makes the ZIP to publish ([MODDING.md](docs/MODDING.md#a-first-mod)).
  It also inspects and converts TA's data files (`map`, `gaf`, `model`, `cob`, `cat`, `find`…),
  grows TA Reborn's maps (`mapgen`; [MAPS.md](docs/MAPS.md)) and makes Supreme Commander's maps,
  units, music and menus' look into TA's.

</details>

<br>

<a id="the-archives"></a>
<p align="center"><img src="docs/media/chapter-archives.webp" alt="Chapter 9, The Archives: where it all came from. A bedroom in 1997 at night, a lava lamp glowing beside a beige CRT that warms up and plays Total Annihilation's intro, ending on its logo" width="100%"></p>

TA Reborn keeps what made the original loved. Its intro plays on a 19-inch CRT in a bedroom late
at night in 1997. Its story is told over a living galaxy. Every unit stands on show, and the
credits name everyone who made the game, read from your install.

<p align="center">
  <img src="docs/media/timeline.webp" alt="The Galactic War's chronicle: chapter 11, The Krogoth, told over a 3D galaxy marking the year 4003, then the last chapter, Reborn, with the archive's golden beam sweeping the galaxy" width="75%">
  <br><sub><b>The Galactic War</b>: the war's chronicle over a living galaxy</sub>
</p>

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/media/units.webp" alt="The unit encyclopaedia at night on Metal Heck: the Core's Pyro kbot firing its flamethrower, the only light in the scene, beside its card and the list of units" width="100%"><br><sub><b>Every unit</b>, mods' too; wallpapers up to 8K</sub></td>
    <td width="33%" align="center"><img src="docs/media/menu.webp" alt="The title screen: Total Annihilation Reborn's menu over its film, a Commander raising a fusion reactor on Highland Rift as the sun goes down" width="100%"><br><sub><b>The title screen</b>, a film of TA Reborn's worlds</sub></td>
    <td width="33%" align="center"><img src="docs/media/credits.webp" alt="The credits on the Foundry Deck: the original team's names laid on the steel by nanolathes, among units at work" width="100%"><br><sub><b>The credits</b>, a film timed to their own song</sub></td>
  </tr>
</table>

<details>
<summary><b>More about the archives</b>: the encyclopaedia, the intro's room, the Galactic War, the credits, the languages</summary>

<br>

- **The encyclopaedia** lists every unit by side and kind, in its side's colours, beside everything
  TA's F1 page tells and the build chain that makes it; WALLPAPER saves the very picture you frame.
- **The intro's room** is a modelled bedroom lit by the moon through the blinds. The camera comes in
  to the desk as the CRT warms up and degausses, and the movies light the room in their colours. On
  the desk: a lava lamp, a modem blinking on the tower, a turbo display reading 166, a flight stick,
  and a battle planned in pen on a print of one of your maps. Through December a little tree
  twinkles on the speaker; on New Year's Eve and Day the room holds a party.
- **The Galactic War** tells TA's story in twelve chapters of its own, each over a painting of the
  galaxy as it stood then: CORE's worlds in the middle, the ARM's rim, the front, burned worlds,
  fleets under way. Its archive holds documents from both sides (CORE's edict, the ARM's
  declaration, a clone trooper's letter home, the Krogoth's threat assessment), and every
  campaign's missions lie on their worlds, ready to play.
- **The title screen** is a film of short scenes staged live on TA Reborn's worlds, each with its own
  light, weather and camera; leave it a while (or press WATCH) and the menu steps aside for it.
- **The credits** are a film timed to their own song, Hadal Static's "The War Reborn": a battle
  across six worlds in which the names (Cavedog's teams, read from your install, and TA Reborn's)
  lie on the ground, burn, are projected or built, each card on a bar of the music, a nuke on its
  loudest bar.
- **The loading screen** builds the emblem with two nano-lathes while you wait, and **a jukebox**
  plays TA's soundtrack by its parts with your own music beside it.
- **Fourteen languages**: English, German, French, Spanish, Italian, Brazilian Portuguese, Polish,
  Russian, Ukrainian, Turkish, Japanese, Korean, and Simplified and Traditional Chinese.

</details>

<br>

<a id="get-started"></a>

## Get started

<p align="center">
  <a href="https://github.com/Jared-woodruff/TA-Reborn/releases/latest"><img src="docs/media/btn-download.png" alt="Download TA Reborn: free, for Windows, macOS and Linux" height="48"></a>
</p>

1. **Own Total Annihilation.** The Commander Pack (with The Core Contingency and Battle Tactics),
   from [GOG](https://www.gog.com/game/total_annihilation_commander_pack) or from
   [Steam](https://store.steampowered.com/app/298030/): both ship the same data files. Other copies
   work too.
2. **Download TA Reborn** from [Releases](https://github.com/Jared-woodruff/TA-Reborn/releases/latest),
   for **x64** or **ARM64**:

   | System | Take |
   | --- | --- |
   | **Windows** | the setup (`…-setup.exe`), or the portable ZIP |
   | **macOS** | the disk image (`.dmg`), or the app ZIP |
   | **Linux** | the Ubuntu package (`.deb`), the Arch package (`.pkg.tar.zst`), or the portable archive |
   | **Steam Deck** | the portable archive (x64): run its `install.sh` in Desktop Mode, then add TA Reborn to Steam as a non-Steam game ([how](#steam-deck)) |

3. **Start TA Reborn.** The launcher finds GOG and Steam installs by itself (on Linux also Heroic's,
   and copies in Wine and Proton prefixes), checks what is there and sets the graphics up for your
   computer, a Steam Deck's screen included. Create your commander profile (a name, a picture and an
   allegiance) and press PLAY.
4. **Optimise for your computer** (optional): Settings, Graphics, OPTIMISE FOR THIS PC runs a quick
   benchmark (about a minute and a half) and shows the settings it recommends, applied with a click.
5. **Bring in Supreme Commander** (optional): own Supreme Commander: Forged Alliance, and the Mods
   page's SUPREME COMMANDER… makes its factions, maps, music and menus' look from your copy, in one
   go.

| | Needs | Best with |
| --- | --- | --- |
| **Systems** | Windows 10+ x64 / Windows 11 ARM64; macOS 13+ Intel or Apple Silicon; Ubuntu 22.04+ / Arch Linux x64 / Arch Linux ARM; SteamOS 3 (Steam Deck) | |
| **Graphics** | DirectX 12 or Vulkan on Windows, Vulkan on Linux, Metal on macOS; integrated graphics on Low | 6 GB of video memory for High, 10 GB for Ultra; a card that traces rays for ray tracing |
| **The game** | Total Annihilation, legitimately owned | The Commander Pack, both expansions |

> [!NOTE]
> This page shows the current development build. The latest release is
> [1.1.6](https://github.com/Jared-woodruff/TA-Reborn/releases/latest); [CHANGELOG.md](CHANGELOG.md)
> says what each release brought.

Settings, mods, skins and downloads live in `%APPDATA%\TA Reborn` (each commander's own below
`profiles\<id>`); screenshots and photos in `Pictures\TA Reborn`; videos made from replays in
`Videos\TA Reborn`. See the [release and platform guide](docs/RELEASING.md) for packages and the
[profile and Maps guide](docs/LAUNCHER_MAPS_CAREER.md) for the launcher's pages.

<a id="faq"></a>

## Questions people ask

<details>
<summary><b>Do I need to own Total Annihilation?</b></summary>

<br>

Yes. TA Reborn is an engine. It ships no units, maps, art, sound, music or video; it reads them
from your copy. The Commander Pack from GOG or Steam has everything it can use, and other copies
work too.

</details>

<details>
<summary><b>Is this official?</b></summary>

<br>

No. It is an unofficial fan project, not affiliated with or endorsed by the game's owners. It is a
clean-room reimplementation: written from the community's published research on TA's file formats
and from playing the game, without the original's code. It is free software under the GNU GPL v3.

</details>

<details>
<summary><b>Will it change my Total Annihilation install?</b></summary>

<br>

No. It reads the game's files where they are. Its own settings, saved games, mods and downloads
live in TA Reborn's folder (`%APPDATA%\TA Reborn` on Windows), and the original game goes on
working as it did.

</details>

<details>
<summary><b>Does it play like TA?</b></summary>

<br>

That is the point. The simulation runs at TA's 30 ticks a second, units run TA's own scripts,
weapons pick their targets as TA's files say, and TA's keys, commands and cheat codes work. What is
new is a choice: formations or TA's movement, the command deck or TA's panel, the 3D camera or
TA's view.

</details>

<a id="steam-deck"></a>

<details>
<summary><b>How do I play on a Steam Deck?</b></summary>

<br>

With the Linux build's portable archive (x64). In Desktop Mode, extract it and run its `install.sh`,
then add TA Reborn to Steam with *Add a Non-Steam Game*, so it starts from Game Mode too. It finds
Total Annihilation in Steam's libraries (the SD card's too), in Heroic's GOG install, or in the
Proton prefix of GOG's installer run through Steam; otherwise choose the folder in the launcher.
On its first start it sets itself up for the Deck: full screen at 1280 × 800, the interface at
125%, the Medium graphics level. The Deck's controls work as a gamepad in the launcher (the
bumpers turn the pages, View lists every button), in battle, in a unit's cockpit and in every menu,
and in Game Mode Steam's keyboard comes up for typing. To start the game without the launcher, add
*TA Reborn (game only)* to Steam instead: `install.sh` puts it in the menu too.

</details>

<details>
<summary><b>Do my mods work? Can I make my own?</b></summary>

<br>

Many do, with no code: mods load from folders or TA's own archives. TA: Escalation, Total Mayhem,
TA: Enhanced and five more of the catalogue's conversions install from the launcher and play with
all their units, TA: Escalation's and Total Mayhem's upgrades and modules too. The launcher checks
every mod against the game without it and says, readably, what fits and what does not
([how mods are checked](docs/MOD_VALIDATION.md)).

To make one, start with `ta-tools mod new`, which comes with the game: it makes a mod that plays at
once, with a unit of its own to change. `ta-tools soak` has computer players fight a battle with it
and says what went wrong, and `ta-tools mod pack` makes the ZIP to publish. The
[modding guide](docs/MODDING.md) covers the rest, and the keys TA Reborn adds for sounds, weapons'
looks, shields, logistics and abilities.

</details>

<details>
<summary><b>Do I need Supreme Commander?</b></summary>

<br>

No. It is an extra for those who own Supreme Commander: Forged Alliance (GOG's Gold Edition or
Steam's; the original Supreme Commander alone will not do). The launcher's SUPREME COMMANDER… makes
its four factions, its skirmish maps, its soundtrack and its menus' look into mods, from your copy
and on your computer (all of it in about twenty minutes, the maps taking most of that); TA Reborn
downloads and includes none of it. Online, everyone in a battle with the factions needs them,
made by the same version of TA Reborn.

</details>

<details>
<summary><b>Is Hard hard enough?</b></summary>

<br>

If it is not, give a computer player a BONUS on the skirmish page (or in QUICK BATTLE ▾): +25%,
+50% or +100% to its income and its build power, as Forged Alliance's AIx did. Its units are no
tougher, and the result says who had a bonus. Or set several of them on you at once, allied.

</details>

<details>
<summary><b>Can I play online with people running the original game?</b></summary>

<br>

No. Multiplayer is TA Reborn's own: lockstep over a local network or the internet, with a lobby,
spectators, chat and rejoining. Everyone in a battle runs TA Reborn; players with different map
packs can still play together, and a join that cannot go ahead says which mods differ (and, where
you have the host's mods, offers to turn them on and join again).

</details>

<details>
<summary><b>Will my saved games survive an update?</b></summary>

<br>

Not always, and each release says. When one changes how battles play out, its notes in
[CHANGELOG.md](CHANGELOG.md) say so: games saved with the version before it can't be resumed, and
replays recorded with it still play but may turn out differently. Online, everyone needs the same
version; the lobby tells you if you don't have it.

</details>

<details>
<summary><b>Windows or macOS warns me about the download. Why?</b></summary>

<br>

The packages are not signed with a paid certificate yet, so Windows SmartScreen asks before the
setup's first start, and macOS asks you to approve the app in System Settings › Privacy & Security.
Every release lists SHA-256 sums for its files, so you can check what you downloaded.

</details>

<details>
<summary><b>What does it need to run well?</b></summary>

<br>

Integrated graphics play it on Low. For High, a card with 6 GB of video memory; for Ultra, 10 GB;
for ray tracing, a card that traces rays. The launcher's OPTIMISE FOR THIS PC (Settings, Graphics)
measures your computer with a quick benchmark and applies, with a click, the settings that hold 60
frames a second.

</details>

<details>
<summary><b>How can I help?</b></summary>

<br>

Play it and [report what breaks](https://github.com/Jared-woodruff/TA-Reborn/issues). Correct a
translation: the fourteen languages are plain TOML files in `lang/`
([guide](tools/i18n/README.md)). Try your favourite mod and send its report. Or read
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/ROADMAP.md](docs/ROADMAP.md) and open a
pull request as [CONTRIBUTING.md](CONTRIBUTING.md) describes; contributions are accepted under
the project's licence.

</details>

<a id="build"></a>

## Build from source

With [Rust](https://rustup.rs) 1.95 or newer and the game installed:

```bash
cargo run --release -p ta_game -- --map "Coast To Coast"
```

```bash
cargo run --release -p ta_launcher
```

```bash
cargo test --release --workspace --locked
```

The tests that read game data skip themselves when no install is found; `ta_formats` writes and
re-reads every map of the install. The Windows installer is built with
`powershell -ExecutionPolicy Bypass -File installer\build_installer.ps1` (needs
[NSIS 3](https://nsis.sourceforge.io); see [installer/README.md](installer/README.md)); native Linux and
macOS packages with `installer/build_linux.sh` and `installer/build_macos.sh`. The
[release guide](docs/RELEASING.md) covers all six targets.

<details>
<summary><b>Handy flags for development</b></summary>

<br>

| Flag | What it does |
| --- | --- |
| `--map "<name>"` | Straight into a skirmish on that map |
| `--side ARM --opponents 3 --difficulty hard --bonus 50 --seed <n>` | With `--map`: the launcher's QUICK BATTLE |
| `--rematch` | The skirmish you last set up, straight into battle |
| `--profile <id>` | Launch under a specific commander profile |
| `--classic` | TA's 1997 oblique view instead of the free camera |
| `--mission "arm campaign:0"` | Straight into a campaign mission |
| `--scenario last-stand` | Straight into a scenario |
| `--host PORT` / `--join ADDR` | The multiplayer lobby |
| `--replay x.tarep` / `--load x.tasav` | Watch a replay, continue a saved game |
| `--editor ["<map>"]` | The map editor on a copy of that map, or a new one |
| `--benchmark report.json --benchmark-mode quick` | The launcher's benchmark, its report written there |
| `--demo battle\|nuke\|naval\|swarm\|perspective\|showranges\|stage` | Scripted scenes for captures and testing |
| `--screenshot out.png --frames N` | Capture after N frames, then exit (`TA_SHOTS=n` films a strip) |

</details>

<a id="under-the-hood"></a>

## Under the hood

The simulation runs at TA's 30 ticks a second in fixed-point arithmetic, with table trigonometry and
its own random numbers, so every computer playing a game computes the same battle: that is what
lockstep multiplayer, replays and rewinding stand on. TA's own unit scripts (COB) run in a virtual
machine inside it, and the computer players give the same orders a player does. It is 64-bit
throughout, with room to grow for mods: maps up to 16,384 cells a side, 256 unit categories, 64
players inside the game, and build times exact however long.

```mermaid
flowchart LR
    install[("Your TA install<br/>GOG · Steam")] --> vfs
    fa[("Your Forged Alliance<br/>GOG · Steam")] --> supcom["ta_supcom<br/>the import"] --> mods
    mods[("Mods<br/>folders · archives")] --> vfs
    reborn[("TA Reborn's maps")] --> vfs
    vfs["ta_vfs<br/>one file system"] --> formats["ta_formats<br/>HPI · GAF · 3DO · COB · TNT · TDF"]
    formats --> data["ta_data<br/>typed game data"]
    data --> sim["ta_sim<br/>30 Hz fixed point · COB VM"]
    ai["ta_ai<br/>computer players"] -- orders --> sim
    net["ta_net<br/>lockstep"] -- orders --> sim
    sim --> game{{"ta_game"}}
    render["ta_render<br/>wgpu · ray tracing"] --> game
    audio["ta_audio"] --> game
    video["ta_video<br/>TA's movies"] --> game
    ui["ta_ui<br/>the look"] --> game
    ui --> launcher{{"ta_launcher"}}
```

| Folder | What it is |
| --- | --- |
| `crates/ta_formats` | TA's file formats: HPI archives, GAF, 3DO, COB, TNT, TDF, PCX… |
| `crates/ta_vfs` | Finds the install (GOG, Steam or a folder), mounts the archives, TA Reborn's maps and the mods as one file system |
| `crates/ta_data`, `ta_sim` | Game data, and the deterministic 30 Hz simulation with the COB script VM |
| `crates/ta_ai` | The computer players |
| `crates/ta_render`, `ta_audio`, `ta_video` | The wgpu renderer, sound and music, TA's movies |
| `crates/ta_net`, `ta_config`, `ta_ui`, `ta_skins`, `ta_mp4` | Lockstep multiplayer, settings and careers, the shared interface, unit skins, video export |
| `crates/ta_supcom`, `ta_mapart` | Supreme Commander: Forged Alliance's maps, factions, music and menus made into TA's from the player's copy; the map art they share with the map generator |
| `apps/ta_game`, `ta_launcher`, `ta_tools` | The game, the launcher, the modder's kit and data tools, and the map generator |

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how it all works,
[docs/FORMATS.md](docs/FORMATS.md) the verified facts about TA's formats, and
[docs/ROADMAP.md](docs/ROADMAP.md) what is done and what is open.

<a id="credits"></a>

## Credits and licence

- **Project Lead:** Jared Woodruff ([github.com/Jared-woodruff](https://github.com/Jared-woodruff))
- **DEV:** Claude Opus 5.5 by Anthropic
- **QA:** GPT6 Astra by OpenAI
- **VO:** Kokoro-82M by Hexgrad
- **VO:** Chatterbox by Resemble AI
- **Website:** [ta-reborn.com](https://ta-reborn.com/)
- **Built with:** Rust, wgpu, winit, egui and eframe, symphonia, cpal, glam, rayon, serde and the
  other libraries listed in `THIRD-PARTY-NOTICES.txt`; the original art made with Blender and Python
  (NumPy, Pillow), its models packed with gltfpack; the installer built with NSIS
- **Map data:** coastlines and lakes from [Natural Earth](https://www.naturalearthdata.com)
- **Music:** by Hadal Static, used with permission: "The War Reborn", the credits' song and the
  modding trailer's, and "Road to War", the trailer's
- **Thanks:** the Total Annihilation community, whose decades of file-format research made this
  possible, and everyone who has kept Total Annihilation alive since 1997
- **Total Annihilation:** Cavedog Entertainment, 1997. The game's credits name its teams, read from
  your install

Copyright © 2026 TA Reborn contributors. TA Reborn is free software: you can redistribute it and/or
modify it under the terms of the [GNU General Public License](LICENSE) as published by the Free
Software Foundation, either version 3 of the License, or (at your option) any later version. It is
distributed in the hope that it will be useful, but without any warranty; see the licence for
details. Contributions are accepted under the same terms. The third-party libraries it is built
with keep their own licences; the release
packages list them in `THIRD-PARTY-NOTICES.txt` (`ta-tools notices` writes it).

The music of the credits, "The War Reborn" by Hadal Static, is © Hadal Static, all rights
reserved, and is used with permission: it is not covered by the GPL
(`assets/reborn/music/NOTICE.txt`).

Total Annihilation is © its respective owners. TA Reborn is an unofficial fan project, not
affiliated with or endorsed by them. The pictures on this page are of TA Reborn playing the original
game's data from a legitimately owned copy.

<p align="center"><img src="branding/emblem-512.png" alt="TA Reborn emblem" width="64"></p>
