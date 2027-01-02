# Changelog

## Unreleased

### Added
- Explosions in the fog of war, in black and white, as in 1997. What goes off on ground you have explored and don't see
  now flares up in grey, lights the grey ground round it, and is heard at half its volume: a Big Bertha's shells landing
  on a base your scout has left, say. Over ground none of yours has ever seen nothing shows.
- The buildings of the city maps (Assault on Suburbia, Eastside Westside, Town & Country, Steel Jungle, Krocark Firebase
  Complex) are 3D models. All fifteen are there, each whole, as the ruin it leaves and as the girders left of that, with
  floors and steel inside where a wall is gone, and lamps in some of their windows at night. Until now they were their
  paintings stood on edge. 3D TREES AND ROCKS turns them on with the trees; the classic camera and the Low level show them as
  painted.
- Trees, rocks, cars, pipes and buildings go up in fire when they are shot to pieces, as they did in 1997, each as big as it
  is, and their leaves, stones, scraps and bricks fly. They just vanished until now. What is reclaimed or burns down
  still goes quietly.
- For mod makers, scenarios can do more ([docs/MODDING.md](docs/MODDING.md), "Scenarios"):
  - The player may choose a side. Write a scenario for one, name the sides it offers, and it is played on any of them: the
    units of the one stand for those of the other, by a table of TA's pairs or by pairs of your own, and the enemy changes
    sides with the player where you say so. A side may have a briefing and forces of its own.
  - Waves can come out of buildings: gates, factories or nests that send each wave between them. Less comes as they
    fall, and nothing once the last is gone. The goals count how many still stand.
  - A wave, a kind of unit in it and a transmission can be for some difficulties only, and each force can be given its team
    colour.
  - The mod check looks at each side a scenario offers, and tells of units nothing stands for and of waves that would never come.
- For mod makers, three new keys for units ([docs/MODDING.md](docs/MODDING.md), "A unit's making and its end"):
  `[DEATHSPAWN]` lets other units out of one as it is destroyed, the crew of a carrier, say, or the brood of a nest;
  `OnlySide` keeps a unit to the sides it names, in factories that others have too; and `Capturable=0` lets nobody take it.
- For mod makers, weapons that take over what they would destroy ([docs/MODDING.md](docs/MODDING.md), "Weapons that take
  over"): with `captureonkill=1` the last hit turns an enemy's unit to your side, worn down, in the colours it had if you
  like, and something of yours may come out of it when it falls in its turn. `diesonhit=1` uses a unit up by its own hit.
- For mod makers, units in numbers ([docs/MODDING.md](docs/MODDING.md), "Units in numbers"): with `SquadSize=10` a click makes
  ten of a unit, which count as one under the unit limit and are selected together. `LooseOrder` lets them run through
  each other, `Weave` swings them from side to side as they go, and a unit with `RaisesWrecks` goes into a wreck and
  raises it again on your side.
- For mod makers, sides that speak for themselves ([docs/MODDING.md](docs/MODDING.md), "Computer players' names and
  words"): a file gives the computer players of your side their names, their title and what they say at forty-five
  moments of a battle, in every language you translate it into; and `[TRANSMISSION]` in the side data gives their card a
  picture, a light, a frame and a heading of its own. A scenario's messages can come with a picture of who is speaking.
- The Invader and the Roach can be sent at a target. Tell one to attack and it walks past whatever it meets on the way,
  up to that unit or place, and blows up there. On any other order they still go off at the first enemy they come near.

### Changed
- The buildings of the city maps stop shots, as in the original: shells, lasers and missiles go off on their walls, knocking
  chips out of them, and no longer fly through. A house is cover. Units left to themselves hold their fire at what it hides;
  ordered to attack, they shoot it down first, then its ruin. Its walls take a hit anywhere, no longer at the
  middle of the house alone.
- A unit that is hit from out of the fog fires back at what hit it, if that is within its guns' reach. It sat still until
  something of yours saw the attacker. Units told to hold their fire hold it.
- Guns stay on a target that slips back into the fog while it is within their reach: for as long as it stands still or
  shows on radar, and for ten seconds while it moves. They let go of it the moment it went out of sight. Something in
  sight comes first, and STOP makes them let go. An attack order goes on as long, the unit firing from where it stands.
- With the classic camera, ground you have explored and don't see now is grey, as it was in 1997, and no longer only darker.
- Christmas ends with December and New Year with 1 January, where SEASONAL THEME (Settings, INTERFACE) goes by the date.
  Christmas came back on 2 January for five days more.

### Fixed
- Metal deposits on TA Reborn's own maps lie apart, on level ground. Many lay side by side or on slopes and cliffs, where
  one extractor took the room of two or none fitted. Half of them have moved, most by a few steps, and nearly all have
  room for a Moho mine now; twelve on shoals and islets had no such ground near them and are gone.
- Assault on Suburbia, Town & Country, Eastside Westside and Steel Jungle are cities: their files name no world, and they
  were drawn as green ones, with grass and earth over their paving. Crater Islands, Crystal Treasure Island, Mounds of
  Mars and Polyp Fields, which name none either, are drawn as what they are too, and so is any map of a mod that leaves
  its world out: by the trees, rocks and buildings standing on it.
- A unit that closes its armour to all damage, as a mod's may, can blow itself up. Its countdown ended and nothing
  happened.

## 1.2.1 — 2027-01-02

The land has what it was painted with: cliffs are made of rock, and close to the ground there is
grass, straw, ferns and flowers. Total Annihilation's own maps are as crisp as they were painted,
metal worlds as light, and the ground takes far less of the graphics card. TA Reborn speaks twelve
more languages, twenty-six in all, with the names of units, weapons and maps in them. The nanolathe
sprays as it did in 1997, and the world the game opens over is at war. Starting places stay put
while you set the teams, and in a multiplayer lobby you choose yours. Turrets follow what moves,
units look for a target that goes out of sight, and nothing drives through lava. Games saved with
1.2.0 can't be resumed, and 1.2.0 and 1.2.1 can't play together; replays recorded with 1.2.0 still
play, but may turn out differently.

### Added
- Twelve more languages: Dutch, Swedish, Danish, Norwegian, Finnish, Czech, Slovak, Hungarian,
  Romanian, Croatian, Bulgarian and Greek. With English that makes twenty-six. TA Reborn starts in
  the computer's own where it has it; LANGUAGE in the settings and in the game's OPTIONS changes it.
- The tutorial is spoken in Dutch, Swedish, Danish, Norwegian, Finnish and Greek too: nineteen
  languages in all.
- Battles read in your language throughout: what Total Annihilation calls a Metal Extractor, an
  Infantry Kbot, a Rock or a Laser is translated into all of them. In German, French, Spanish and
  Italian the missions' names and most briefings are shown as your own copy of the game has them.
  (Names that are names, Peewee and Big Bertha, stay as they are.)
- Maps too: the kind of world is named in your language wherever a map is shown, and TA Reborn's own
  twenty-nine maps describe themselves in it. So are the campaigns; the launcher tells of their missions in
  the same words as the game.
- The Windows setup speaks your language as well, from its first page to the question what to keep
  when TA Reborn is removed.
- Grass: close to the ground with the modern camera, tufts of grass stand on the meadows, straw on dry
  soil and sand, ferns under the trees, flowers here and there and stones at the feet of cliffs. It bends
  in the wind, burns where shells land and grows back, and leaves your buildings their room. It is on every map,
  those of mods and of the map editor too. It comes with 3D TREES AND ROCKS (Settings, GRAPHICS), with HD SURFACES on
  and EFFECTS at High or Ultra.
- Cliffs are made of rock. With the modern camera blocks, ledges and columns of stone stand out of the steep slopes of
  every world but the metal ones, on the maps of mods and your own too: grey crags over the green worlds, level beds in the
  deserts, columns in the lava. They were smooth slopes with rock painted on them. The rock takes the colour and the light of
  its world, lies where the original painted stone, and leaves the ground your units use as it was: battles play the same.
  It comes with 3D TREES AND ROCKS (Settings, GRAPHICS), with HD SURFACES on, and most views are drawn a little sooner with
  it than without.

### Changed
- The nanolathe sprays as it did in 1997: small green squares, opening in a cone from the builder's
  nozzle over what it builds, mends or captures, and flying back into it from what it takes apart.
- Trees and bushes carry leaves, laid over the boughs of their crowns, in the greens leaves have. They were clouds
  of sticks, in the blue-green of a palette of 256 colours.
- The ground up close: turf of blades and clover, leaves lying under the trees, rock and gravel on the hillsides that
  were blots of black and grey, stones come down off the cliffs, dry soil along their brinks. Where grass meets rock,
  stones come out of the grass.
- The ground from the height you play at: every pebble, crack and layer of rock TA painted is as sharp as in the
  painting, without the specks of magenta and blue its 256 colours needed. It was smoothed with them, and looked
  worse than the original's. As you zoom in it turns into the grass, sand and stone of the new ground, with the light
  and dark TA painted still in them.
- Metal worlds are as light as in 1997. Their steel was so dark that units were hard to tell from it; now both sides
  and their shadows stand out. Seams are fine lines and no longer a black net, and stay sharp however near you are.
- On metal worlds the lower decks, the lit floors of the shafts and the feet of the walls are there again. With the
  modern camera they were holes full of stars wherever the original let no unit stand.
- The sun glitters on the sea in points of light. It drew a hard white line round every crest.
- The ground takes far less of the graphics card's time, and looks the same. On an RTX 4080 at 4K a battle of 5,000 units
  runs at 225 to 265 frames a second, where it ran at 127 to 168.
- The launcher's BENCHMARK scores the graphics card against what the reference computer does with this version, whose
  ground is drawn sooner. Runs made with an earlier version keep the scores they had.
- Starting places stay put while you set the teams, in a skirmish and in a multiplayer lobby. Every change of a
  team dealt them all out again. Who joins starts beside their allies, or as far from everybody as can be where
  they have none there yet; a match-up at a click (2 V 2, TWO TEAMS) still puts allies side by side. Where teams
  you set yourself leave allies apart, ALLIES TOGETHER by the map deals the starts again.
- In a multiplayer lobby you choose where you start, as in a skirmish: click a free start, or a computer player's
  to swap with it. The host moves anyone by dragging their picture onto another start. (Everyone in the game needs
  the same version.)
- Battles of thousands run smoother, and play out exactly as before. With 20,000 units in close fight a frame takes
  15.5 ms on average where it took 20.2, and the slowest take 22 where they took 32 (on a Ryzen 9 5950X with an
  RTX 4080). Smaller battles gain in their slowest frames.
- The world the game opens over, and comes back to after a battle, is made anew: a great storm with its
  eye, clouds that stand over each other in the moonlight, the lights of cities and the roads between
  them, and the dawn that reddens the farthest of it first. Missiles climb out of the cities on smoke that
  opens wide in the thin air and catches the sun. Some are met on their way; the warheads of the rest come
  back in as streaks of fire, light the clouds from above, and blow them open where they land. The
  launcher's page for a computer without the game looks out on the same world.
- The launcher's LOAD ORDER is a rack with a drawer for each mod that is on: its picture, its name
  and its number, stamped into the handle it is dragged by. Two mods stand as high as the library's
  rows, a dozen as close as before. A drawer says which other mods change the same files and who
  wins them, and with the pointer on it the lamps of those mods come on in the colour of who wins.
  The mods that are off stand under them, to be turned on from there.
- ALL RUNS of the launcher's BENCHMARK shows your runs as a chart, a column of lamps each in the
  colour of its class. Beside it is the newest with its medal and what it gained or lost against the
  one before; under it is every run with its own medal.
- KEYBOARD SHORTCUTS shows keys as keys and a controller's buttons as they look. A key you hold down
  lights up.
- WHAT'S NEW begins with what a version is about, under a picture of it. ADDED, CHANGED and FIXED are
  parts of their own, each with how many entries it has, in lines short enough to read.
- The launcher's dialogs list folders, mods and mod sets in one way: a lamp for how each stands, its
  name, its path on one line and what you can do with it at the right.
- MOD COMPATIBILITY begins with the mod's picture, how its check ended and what it counted. A count
  leads to its findings.
- On the launcher's MAPS page, the choices for a QUICK BATTLE stand in a panel of their own over the
  button.
- CAMPAIGN on the launcher's PROFILE page tells what each mission is about, in the words of its
  briefing, and the best of your victories in it.
- In the settings, how many of a category's settings you changed is on a plate beside it, which says
  what it counts.
- The launcher's search (Ctrl+K) is one screen: what you typed over what it found, and the picture
  of the one chosen beside that.
- COMMANDERS on the launcher's PROFILE page gives a few commanders higher rows, and their names are
  never cut short.
- In the launcher's smallest window, a skin's picture shows the unit: its buttons stand in one row
  at the foot.

### Fixed
- Turrets follow a target on the move. A gun was aimed at it again every half second at most and fired on
  meanwhile, its barrel pointing where the target had been, and a slow turret finished its turn to an old
  place before it began the next. They follow without a stop now, and hold their fire while the target is out
  of their weapon's `Tolerance` (5° at the least) of where they were aimed. At targets that pass or run, and from
  units on the march, one shot in four left its barrel more than 6° off; one in twenty-five does now. Guns fire as
  often as before, and hit as hard.
- A gun fixed to its unit (`turret=0`) fires only at what lies within its `Tolerance` of the way the unit faces,
  and a unit that stands turns to its target for it. It fired to any side. This is for mods: Total Annihilation's
  own ships and submarines say of their torpedoes that they go all round, and go on so. What is launched upright
  needs no bearing. (Multiplayer needs every player on the same version again; games saved before can't be resumed,
  and replays recorded before may turn out differently.)
- Units drove through glowing lava on two maps, Spire Sports and Capture Hanan Base: their lakes lie, all
  or in part, at the very level of the lava, where the ground counted as dry. Nothing goes, lands or is
  built there now, and those lakes are drawn as lava from shore to shore. They broke off along a
  straight line into flat red paint.
- Units whose target goes out of sight keep at it:
  - Aircraft look for a target that has left in two more places, then fly back to where they came from.
    They stopped over the spot, often in the middle of the enemy's base, and landed there.
  - An area attack, or targets queued with Shift, is seen through to the last, though the scout that found
    them is gone. Those that could move were dropped as soon as nobody saw them.
  - Bombers on an attack-move or a patrol, free to fire, come round for the tanks and lorries they fly
    past. They let their bombs go from farther off than they see, and dropped none on anything that could
    move unless another unit had it in sight.
  - Orders to capture or reclaim an enemy building go on when it is out of sight.
- Shots into the sea of four maps made from Supreme Commander's (Haven Reef, The Great Void, The Scar and
  Varga Pass) threw up molten rock. They splash.
- In the credits' film the letters that reach under their line, a J above all, pass in front of the rail they stand
  on. The two flickered through each other.
- Stars are points of light again wherever the picture is taken through a lens: in the credits' film, the title
  menu's and photo mode's LENS. Each was smeared into a little rosette of dots.
- The launcher's BENCHMARK page had a scroll bar where all of it was in the window, and the button that
  closes a dialog or goes BACK stood higher than the title beside it.
- In some languages the last words of a medal on the launcher's PROFILE page were out of sight, and the
  keyboard drawn in the settings' CONTROLS named its keys in English.
- TA Reborn's own download, dropped on the launcher or picked with INSTALL FROM FILE…, was taken for
  a mod: the computer player that comes with the game was installed out of it a second time. The
  launcher now says that it is the game itself, and installs nothing. (On the MAPS page too.)
- On Linux and macOS, a mod's download that had been broken off could start over instead of going on
  from where it was, if a program was being started at that very moment.
- Coming back to a multiplayer battle:
  - A player who comes back late in a long battle is no longer dropped again and again when the host
    plays on Windows with a slow upload.
  - One who is back just before their minute is up keeps their army. They were turned away, and an ally
    had it.
  - A game joined from the list of games on your network is kept among those joined lately, with the
    name you joined it under. Once a battle has begun its host is on the list no more, so a player whose
    game had stopped had no address to come back to.
- A spectator whose computer loads slowly is no longer cut off before the battle has come up, and a
  lobby lets people in and answers them while its host's menus load after a battle.
- A battle that stands still because its host is loading it still, or has lost its connection, says
  whom it waits for, as it does of everyone else. It said nothing.
- A lobby whose host has lost its power or its network closes after three minutes without a word from
  it. Its guests sat in it for good.
- The list of games on your network says FULL · YOU CAN WATCH only of a lobby that is full. It said so
  of a lobby on a map for eight as soon as its second player was in.
- Whoever is turned away from a lobby, removed from it or left behind by a battle is told why, whatever
  else goes out to everyone at that moment.
- A long line of chat to your allies arrives whole. Its last few letters were cut off.
- After a battle, players without a picture of their own see the others' in the lobby again.
- A map or a mod with a very long name no longer closes the lobby for every guest as the host chooses it.
- One player's game sending far too much, broken or tampered with, no longer cuts off the others.

## 1.2.0 — 2026-12-31

TA Reborn looks like the game it comes from: the launcher, the menus and the battle's screen are
cold steel, dark green screens and letters of scuffed metal. EXPERIENCE sets everything to CLASSIC
TA or to TA REBORN with one click. The land has rock, shores and worlds of metal, and TA Reborn's
own 29 maps are made anew. Large battles run at more than twice the frame rate, and battles with TA:
Escalation load in half the time. Factories give the units they make their standing orders, mods'
transports and amphibians do what their makers meant them to, and a campaign goes on after a mission
won with cheats. Games saved with 1.1.6 can't be resumed, and 1.1.6 and 1.2.0 can't play together;
replays recorded with 1.1.6 still play, but may turn out differently.

### Added
- EXPERIENCE on the launcher's Play page: CLASSIC TA or TA REBORN, in one click. CLASSIC TA is the
  game as it was in 1997: seen from above, in its own art and light, with its interface, its left
  mouse button, its movement and 250 units a player. TA REBORN is all that this project brings. The
  picture beside the switch shows which of them you will get.
- CUSTOM, the switch's third place, takes what you like from both: the camera, the units, the worlds,
  the light, the interface, the mouse, the help in battle, the movement and the size of the armies,
  each by itself. A setting you change against the experience you chose makes it CUSTOM by itself.
  Each of the three comes back as you left it. EXPERIENCE is in the settings and in the game's
  OPTIONS as well, under GAMEPLAY, where a battle under way changes over at once.
- The launcher's Play page shows battles from your own game, on its great screen and over each way
  into the game: in perspective in TA Reborn's art, or from above in TA's, whichever EXPERIENCE you
  choose, and in the skins your units wear. The launcher has the game take these pictures in the
  background while you are not playing, once for each look, and stops it as you press PLAY.
  BATTLE PICTURES (Settings, LAUNCHER) switches them off.
- AUTO STOP, a switch on metal makers: one set to it turns itself off while your metal store is
  full, to save the energy, and on again once a tenth of the store is free. One you switch off
  yourself stays off.
- Factories give the units they make their standing orders. Select a factory and set its fire orders,
  its move orders and FORMATION or FREE MOVEMENT, by the buttons, F and V or the radial menu: every
  unit made there from then on starts so, the one on the pad too. A new factory has the orders of its
  own file: fire at will and maneuver in TA, hold position in most of TA: Escalation's and Total
  Mayhem's. (Thunders, Shadows, Lancers, Titans and Snipers held their fire until told otherwise.)
- HOW UNITS MOVE (Settings, GAMEPLAY): in formation, or as in Total Annihilation. New skirmishes,
  quick battles, Conquest and the games you host go by it, and a skirmish can still have it
  otherwise on its own page.
- The launcher's first page, before Total Annihilation is found, is a world at war seen from orbit.
  It says what is needed in a sentence, has both shops, and takes the game's folder dropped anywhere
  on the window. It finds a copy by itself as soon as it is installed, and then the sun comes up.
- New commanders are offered a first battle on the launcher's Play page: a small map, one easy
  opponent, straight into it.
- Ctrl+K in the launcher finds anything: maps, mods, skins, saved games and replays, settings, pages
  and what the launcher can do. Type what you want done with it as well: "edit coast to coast",
  "turn off naval".
- On Windows the launcher's button on the taskbar shows how far an update, a download or an import
  has got, and flashes once when it is done. A right click on it offers your last saved game, your
  last skirmish again, and a quick battle on the map of the day.
- Each mod in the launcher's library has a picture of its own, its units standing in a hangar or its
  land, and the lights come up as you turn it on.
- One tray in the launcher's footer has everything under way: downloads, installs, checks, imports
  and updates, how far each has got and what comes next. You can play while it comes, and start a
  new mod from there once it is in.
- While you drag a mod through the load order, each mod says whom it would win over and whom it
  would give way to. Ctrl+Z and Ctrl+Y take back and redo changes to the order.
- Unit skins are shown on two turntables: one unit large, its counterpart behind it. Turn them by
  hand, click the other forward, and choose tanks, kbots, Commanders, aircraft or buildings.
- SURPRISE ME on the launcher's Skins page draws a livery by lot. Keep it, change it, or throw
  again.
- SEE IT IN BATTLE on the launcher's Skins page opens the game on a battle with your units in that
  skin. Esc or a click comes back.
- The Supreme Commander import has a stage. It shows what each part brings, from your own copy of the
  game: the four factions' commanders before their gates, the soundtrack's theme, with LISTEN to hear it
  before you import anything, the command centre of the game's main menu, and the maps. While the import
  runs, each faction's units come through its gate as they are made, and each map is painted before you,
  with the time left.
- Achievements are a case of medals in the launcher. One you are still earning is being built in
  green lattice, metal as far as you have come. Beside the case stands what each asks, how far you
  are and when you earned it.
- The match history shows each battle's battlefield and can be searched. A press on a battle watches
  its replay. The campaigns are roads, a plate a mission, and any mission you have reached opens its
  briefing from there.
- The benchmark says how large a battle your computer can take. A war grows before your eyes, from 1,250
  units to 20,000, and SMOOTH BATTLES is the size that still runs at 60 frames a second. The Benchmark
  page shows the frame rate at every size.
- STRESS TEST, on the Benchmark page under HARDWARE, plays the benchmark's heaviest seconds for ten
  minutes and tells how much of its pace the computer keeps as it gets warm.
- A benchmark ends in the game with its result: the score climbs from class to class, a medal struck
  for each. SHARE SCORE in the launcher makes a picture of it to paste or to keep, with the scene you
  like best.
- The Benchmark page has five tabs: the score, what the computer can do (battles, and every graphics
  level at three screen sizes), the run in time, the hardware, and all runs. Any run can be set against
  another, scene by scene, with what was different: the driver, the version, the settings.
- A benchmark notices when other programs were busy beside it, says so, and offers to run again. (On
  Windows and Linux.)
- DEVELOPMENT and QUALITY ASSURANCE on the launcher's About page open a timeline: the AI models that
  have written TA Reborn's code and checked it, each in its time, beside every release there has been.
- Getting into a unit in first person, and climbing back out, is heard: wind flying by, low and
  soft.
- Settings and the game's OPTIONS mark what you have changed, with a way back for each setting
  alone, and CHANGED lists them all. CONTROLS has the keyboard drawn: click a key to find what it
  does, or to give it to the action waiting for one. A volume is heard as you set it.
- Geothermal vents steam (issue 373), in a battle until a plant stands on them, and in the map editor. Some
  have no picture of their own, on TA's green worlds and on Mossvale: the steam shows where they are.
- MARKS OVER UNITS (Settings, INTERFACE) turns off what stands over units in battle to help you: IDLE over
  constructors and factories with nothing to do, and the time left over what is being built. CLASSIC TA has
  it off.
- UNLOCK ALL MISSIONS, a switch among the CHEATS (or `+missions` on the chat line), opens every mission of
  every campaign (issue 341). What you have won stays as it is, a mission you win out of turn counts by
  itself, and the campaign goes on from there. Your battle keeps its XP, and you can switch it off again.
- For those who make videos, pages and mods: TA Reborn's look lies in the repository for everyone to use, in
  `design/`. The logo, the steelwork, titles and captions that take your words, pictures to set words on, a kit
  for web pages, and guides to the look, the words and to filming a battle. `tools/film/film.py` films a scene
  you write in a text file, with its sound.

### Changed
- A campaign mission won with cheats opens the next one (issue 341). It counted for nothing, so the campaign
  stood still. It still earns no XP, no achievements and no place in your statistics.
- What a unit or building costs and does shows as soon as the pointer is on its picture in the build
  menu, the classic interface's too. The pointer had to rest there for most of a second.
- That hint is a card in a steel frame, at the pointer and moving with it: the unit's name, its cost in
  metal's and energy's colours and how long it takes in large figures, what it is good for, and what the
  clicks do. It was a few plain lines under the picture. What a building uses and makes is given a
  second, a store of one kind no longer says that it stores 0 of the other, and nothing its name says
  already is said again.
- BUILD TOOLTIPS (Settings, INTERFACE) has the build menu's hints come at once, once the pointer has rested
  on a picture for 0.8 seconds, as before, or never.
- A unit's information page (F1) has the build time of its file beside how long that takes.
- The benchmark's scenes are staged, lit and filmed anew: a landing under a fortress's guns at dawn, a
  thunderstorm at nightfall, a station high over a planet, a nuclear strike between two armies of
  thousands. While it runs, a panel of steel shows the frame rate and where the time goes. Scores stay
  comparable: the reference computer still scores 10,000, and earlier runs keep the scores they had.
- The credits are a new film, cut to Hadal Static's new recording of "The War Reborn". It begins in a
  dark room in 1997, with Total Annihilation on the screen, and goes through the glass into the war as it
  is today. There the names of everyone who made the game, then and now, stand on the battlefield in
  letters of steel, blown apart and rebuilt on the beat, on six worlds from first light to high noon. The
  armies have the last word. The right arrow skips to the next act, and FROM THE TOP plays it again.
- The credits have a card for those who have contributed code to TA Reborn.
- TA Reborn has a new look, made of what Total Annihilation was made of. The launcher, the title
  menu, the loading screens and the game's pages are cold steel bolted together, with dark green
  screens, segmented lights and letters of scuffed metal. They all stand in one hall: a wall of great
  riveted plates in lamplight, both sides' signs cast in steel on it. The gold, the glow and the round
  corners are gone.
- A new logo: the game's name cut from armour plate with a hole shot through it, the last of it still
  being built by the nanolathes. The icon, the Setup program and the launcher's pointers go with it.
- The title menu is a wall of steel with both sides' signs on it. What you would most likely do next
  stands in its first row: CONTINUE, your next mission, the tutorial, or your last skirmish again.
  Each button says in a line what it opens. MENU BACKDROP (Options, INTERFACE) puts the film or a
  battle behind the menu in place of the wall. WATCH shows the film, and so does a menu left alone
  for a while. The film no longer leans after the pointer.
- The battle's screen is laid out as Total Annihilation's was: a column of steel at the left, a bar
  over the battlefield and one under it, and the battlefield the rest, with next to nothing lying
  over it. The column holds the map, the orders and, at its foot, a screen with the chosen unit
  itself in it. The bar over the battlefield has the stores of metal and energy in letters of light,
  with the menus at its end; the one under it tells of the chosen unit, and shows your forces.
- ORDERS and BUILD are two pages of that column. ORDERS has the standing orders, a lamp for each of
  their settings, and the orders in words with their keys. BUILD has the pictures of what can be
  built, larger than before, with the orders as icons under them. A constructor or a factory opens at
  BUILD, and each kind stays at the page you left it at for the rest of the battle.
- What a factory builds, what a constructor has queued and what a transport carries stand in a strip
  over the chosen unit's picture.
- Your allies are one screen at the corner of the battlefield, a row for each: their army, their
  Commander's health, and a red light on whoever is under attack.
- The companion screen, the economy's charts, the cheats and F1's page on a unit are made of the same
  steel and glass, and the companion's map and plates have more of its page.
- In the radial menu, units and buildings are the build menu's pictures with their costs along their
  feet, larger than before and whole on their plates. The name and what it is stand under the ring.
- The skirmish page is laid out as Total Annihilation's battle room was: a table with a row for each
  player and a column for each thing to choose, side, colour, team, difficulty, character and bonus. A
  click on any of them opens its list. A start nobody has taken is a row too, and a click there adds a
  computer player. The map stands in relief under the table with everyone's start on it, and the usual
  match-ups stand at the table's foot.
- Every rule of a skirmish is in sight on its page, on a plate that says what it is set to and opens
  its choices: losing the Commander, starting places, the map, sight, starting stores, how units move,
  units a player, and the mutators. They were behind a tab. The lobby has plates for them too.
- CHANGE MAP on the skirmish page opens the lobby's list of maps, with the one pointed at in relief
  beside it, and ANY MAP draws one with room for everybody.
- A battle ends on a new page. VICTORY or DEFEAT is struck in armour plate over the battlefield, a
  lost battle's scorched, with plates blown off it; then a wall comes down, and the word hangs on it over
  everyone's figures, the key moments, the graphs, what the battle did for your career and the ways on.
  A click or a key goes straight there. Missions, scenarios, Conquest and multiplayer have it too, and
  the statistics page and the companion screen show the same table.
- A mod's interface theme puts its `panel_texture` behind the whole column and its `bar_texture`
  behind both bars. The launcher's preview of a theme shows a corner of that screen, and a mod's
  check tells when the lettering is hard to read on either picture.
- The interface has the same letters on every platform, those that Linux and the Mac had.
- Reborn's units and buildings are painted anew. The raised plates, seams and bolts are gone: TA's
  own shapes stand in worn, matte paint over cold steel, bare at the edges, scratched and stained,
  with soot at their exhausts and dust about their tracks. Camouflage has sharp patches where it was
  a blur, and domes, globes and barrels are truly round. Their models take a fifth of the graphics
  memory they did.
- Metal deposits are metal: silver, cleft into blocks that flash in the sun, breaks through the
  ground in the shape Total Annihilation painted for each world, veins and nuggets and splashes, with
  the ground stained round it. It was a ring of grey stones with a few crystals. The classic camera and
  the Classic world keep the paintings themselves, and the map editor shows what a battle will.
- Rock is rock. Cliffs, canyon walls and rocky hillsides are drawn in relief, each world in its own
  stone: broken crags with moss or snow on their ledges, a canyon's jointed beds in the desert and
  on Mars, columns of basalt on lava worlds, and plates, pipes and ribs down the walls of a metal
  world. They were smooth, or smeared with stripes. This is what the perspective camera sees; the
  classic camera and TA's paintings are as they were.
- Boulders are broken off those hills: blocks with sharp edges, beds and cracks, worn round in the
  desert, jagged on Mars, with the dust or moss of the ground they lie on. They were rounded lumps.
- The ground has new sand, soil, rock, gravel, snow, ice, lava rock and steel close up. The weave of
  coloured dots that Total Annihilation painted its ground with no longer shows when you zoom in.
- Coasts have shores. Beaches run out under the water in pale shallows; waves come in, break and run up
  the sand, which stays wet where they have been. White water slaps at the foot of cliffs, and ponds lie
  still. An even white line ran along every coast. This is what the perspective camera sees; the classic
  camera and the Classic world are as they were.
- Metal worlds are made of metal. Metal Heck, Core Prime and the rest are a dark, worn hull: steel
  plates with sunken seams and bolts that catch the light, soot, rust, hazard stripes, and gunfire
  flashing back from the deck at night. Every plate lies where Total Annihilation painted it; up close
  they were a quilt of pale pink and green. The classic camera and the Classic world are as they were.
- TA Reborn's own 29 maps have new land and new art, painted as Total Annihilation's artists painted
  theirs. Crags, buttresses and gullies break up the cliffs, coves and points the coasts, roads bend
  from base to base, and in the open lie hills, buttes, pools and craters, and on the worlds of
  fire heaps of lava and pits still burning. The three metal maps are hulls of plates, ducts, fans and
  tanks, with silos, domes, stepped towers and wells of coolant on their decks. The three in space are
  rocks with torn edges, joined by long steel gantries with lamps along them. The land has moved, so games
  saved and battles recorded on these maps before no longer match them: the game says so, and asks before
  it opens one.
- On those maps a tank can drive to every deposit and vent that lies on a base's ground. Forests had
  walled in 137 of them, on 14 of the maps.
- Units and worlds have a style each: UNIT STYLE and WORLD STYLE (Options, GRAPHICS) take the place
  of ART STYLE, so TA's own units can stand on Reborn's ground, or the other way round. If you had
  chosen Enhanced Classic, both stay with it.
- A new loading screen. As a battle loads, its map lies on the war room's table and rises into
  relief: night falls over it, a column of light stands at each start, and each side's light runs
  out over the land until the sides meet. Then the camera flies down to your start and the battle
  opens there, with no cut in between. The map's name, its world and the sides stand beside it. It
  has its own form for a skirmish, a mission, a lesson, a scenario, a Conquest battle, a saved game,
  a replay and a multiplayer battle. A click or a key goes straight to the battle once it is ready.
  With random starts it does not give the enemy's place away, and a mission shows only yours.
- The game opens over the world from orbit: nanolathes build its name in the night sky, and the sun
  comes over the edge as the game gets ready. Then the camera falls through a sea of clouds, and
  they part over the title menu, where the name settles in its place, or over the map you are about
  to fight on. Leaving a battle climbs up through the clouds into orbit, and falls again to the
  menu. The menu takes clicks and keys from its first frame. Escape while the game
  starts leaves out the intro. When the graphics driver holds the first start up, the screen says
  so.
- With REDUCED MOTION the loading screens stand still.
- At Christmas, New Year and Halloween the launcher, the loading screens and the menus are dressed anew,
  with things that could hang there. At Christmas snow lies on the steel and ice hangs under it, lamps of
  every colour are strung along the wall, and the Arm's sign hangs in a wreath of fir and cogwheels. New
  Year brings tinsel, foil and pennants, fireworks over the battlefield as it loads, and a board that
  counts down to midnight on the year's last day. Halloween has carved pumpkins and candles, webs and
  their spider, leaves, fog and bats. The game's name wears something of each. SEASONAL EFFECTS and
  SEASONAL THEME in the settings switch it off or choose a season, as before.
- While a battle loads, the companion screen tells what the loading screen does: the map with who
  starts where, what kind of battle it is, who fights, and how far the loading is.
- A map rises on the menus' table about three times as soon after you choose it.
- The launcher's Play page is new. A battle fills its great screen, and beside it stands what the
  game starts with. PLAY brings up the map of your last battle, or the one of the day, in relief, and
  sends night and light across it until the game's window is there.
- Back from a battle, the launcher's first words are VICTORY or DEFEAT, with the time, the score and
  the XP you earned, and the ways on: a rematch, the next mission, the replay. After a crash the
  ways back into the battle stand there, over its map.
- The launcher's ways into the game (SKIRMISH, CAMPAIGN, SCENARIOS, CONQUEST, MULTIPLAYER, TUTORIAL)
  stand side by side under START A BATTLE, each with a picture of its own: a battle, or a view painted
  from TA Reborn's maps and its skies until your game has taken it. YOUR BATTLES is a wall of battlefields: each saved game and replay with a
  picture of its map in relief, how it came out and when, and your latest photo beside them. Maps
  from mods, map packs and Supreme Commander have their pictures there too.
- What was set up for your computer at the first start, and what is new after an update, hang in a
  strip under the great screen of the launcher's Play page. The ways into the game stay on the first
  screen.
- Battles with large mods load faster: TA: Escalation's explosions, over a gigabyte of them, are read
  on every core of the processor. On our reference computer a battle with it that took 7 seconds to
  load takes 3.5.
- Battles of thousands of units run at more than twice the frame rate. The battle's next step is worked
  out on other cores of the processor while the picture is drawn; every picture that a step fell on used
  to wait for it. What a picture takes for each unit, its pose, its tracks and dust, its lamps, its icon
  and its sounds, is shared between several cores as well, and the fog of war is worked out only where it
  changes. On our reference computer a battle of 5,000 units runs at 370 frames a second, where it ran at
  180, one of 10,000 at 250 instead of 100, and one of 20,000 at 90 instead of 19. The slowest pictures,
  which are those the eye notices, come at least twice as fast there, and a quarter to two thirds faster
  in an ordinary skirmish that has gone on for a while. What happens in a battle is the same either way.
- Maps with many trees and rocks run far smoother. They stay on the graphics card, and each picture only
  says which of them to draw; it used to work out every one in view anew, tens of thousands of them, and
  send them all to the card. On our reference computer a flight over Highland Rift runs at 180 to 230
  frames a second, where it ran at 120 to 170, and a drive through Greenmantle's woods, seen from the
  cockpit, at 170 to 180 instead of 90 to 110. They look as they did.
- The launcher starts a battle while it is still reading your maps, and while it downloads and
  installs mods. PLAY waited for the last of them. An update that is ready while the game runs goes
  in once it has closed, and is not downloaded again.
- The launcher's Maps, Mods and Skins pages have one row of tools: search, filters with the number
  set, order and view, and the rest behind "...". From the search a battle is three keys away: a
  map's name, Enter, Enter. With the keyboard or a gamepad, Right from the last map or skin of a row
  goes to its battle, or to wearing it, and Left comes back.
- On the launcher's Maps page the chosen map stands on a table in relief, each start on a pin, with
  its name and QUICK BATTLE under it. Drag it to turn and tip it; double-click to set it straight.
- In first person the battle sounds close: guns, blasts and the wind have more bass and more edge,
  the unit's own guns most of all, the bigger the gun the deeper, in the bang and not in the
  rumble after it. Near sounds are full and sharp, and
  far ones lose their edge to a dull rumble. The interface, the units' replies and the music are as ever, and
  so is the battle from the view behind the unit.
- Dragging a mod in the launcher's load order lifts it, and the others slide apart to show where it
  will land. The list runs on when you hold it near an edge or turn the wheel, Escape puts it back,
  and on a touch screen a mod is taken by its grip. It could be dragged only among the rows in view,
  and by touch not at all.
- The load order shows about twice as many mods at once, and says only what matters about each: with
  whom a mod shares files, and which of them the game loads elsewhere and why. A problem in the
  order stands over the list with the buttons that put it right. The mods that are off stand under
  it side by side, and a click on one adds it.
- Mod sets are cards with their mods' pictures in place of a list to open: a click puts one on, and
  its PLAY starts the game with it.
- Wherever turning a mod on or off changes others with it, you are told, with UNDO.
- A download of a mod that breaks off goes on from there by itself, for as long as something of it
  comes, and up to a week later when you press GET again, after CANCEL too. It started over from
  nothing.
- A package that holds several mods installs all of them, and the launcher says which. It installed
  one and said nothing of the others.
- When a mod's install ends, the Mods page stays as you have it, and the notice has the button to
  press next: PLAY, TURN ON, ROLL BACK or SHOW.
- MENU THEME's FORGED ALLIANCE is a look of its own. The film of that game's main menu plays behind the
  title page, and the game starts under it and comes back to it from a battle without a cut. Panels,
  plates and buttons are lines of light and dark glass, with that game's own clamps at their corners, and
  titles and buttons are in its lettering. It was TA Reborn's pages in another colour. All of it is made
  from your own copy: UPDATE the Supreme Commander menus on the launcher's Mods page.
- In that look a battle has the light of your side, from the loading screen to the result: pale blue for
  ARM and the UEF, red for CORE and the Cybran, green for the Aeon, gold for the Seraphim. VICTORY and
  DEFEAT hang on a wall of your faction's glass.
- Supreme Commander's maps import four times as fast, and come out the same to the byte: all 54 take
  three minutes on our reference computer, where they took twelve.
- The Supreme Commander import's maps are a wall of pictures, with a search and a filter for those
  not imported yet.
- The launcher's Profile page is a service record: your insignia, the road to your next rank and
  your career's numbers on one screen, with your latest battles under them. Beside it stand the land
  you have won on most, the medals you wear and those you have nearly earned.
- Changing to another commander is a change of command: the insignia turn, the new rank is stamped,
  and the army's colour runs along the pipes.
- The launcher's Settings and the game's OPTIONS show about twice as many at once, and say what each
  does in one place beside them.
- The launcher's About page opens on the yard the logo is built in. The name hangs on a wall of
  plates, cut from armour, its last letter growing under the nanolathe: green lattice first, then
  metal. A press on it takes the letter apart and builds it again.
- A larger INTERFACE SCALE makes the launcher's window larger with it, as far as the screen lets it.
  At 200% it stayed as it was, and showed a quarter of a page in the layout for the smallest
  windows. The footer takes one row, in small windows and at a large scale too.
- The profile editor asks before changes in it are lost, and RESET ALL SETTINGS can be taken back:
  UNDO in the notice that tells of it.
- The launcher's music fades out after ten minutes with nobody at the computer, and comes back with
  the next touch.
- Reclaiming and capturing take TA's times, as Core Prime's guide to TA gives them. A tree, a rock or
  a wreck takes a sixtieth of a second for each metal and energy in it and half a second besides,
  whoever reclaims it (a tree of 250 energy: 4.7 seconds). Large wrecks go far faster than before:
  four times as fast with a Commander, fifteen times with a Construction Kbot. A unit comes apart by
  its metal, a Commander taking about 28 a second, nearly twice as fast as before, and a builder with
  five kills twice as fast again. Capturing takes five seconds and more by the unit's cost, up to a
  minute, whoever does it (a Peewee 5.7 seconds, a Bulldog 9.8): less for a damaged unit, more for one
  with kills. A campaign's Galactic Gate takes half a minute.
- A unit you capture, and what it carries, takes the fire order of the unit that captured it.

### Fixed
- On Linux and macOS a line of chat in the lobby shows your own time, and a season begins and ends at your
  midnight. Both went by universal time.
- Trees, rocks and other scenery could be missing with antialiasing on, on AMD's newest graphics cards: only
  their shadows were to be seen, in battles and in the map editor (issue 373, a Radeon RX 9060 XT). On
  Direct3D 12 their edges were jagged for the same reason; they are as smooth as on Vulkan now.
- The map editor shows its map sharp and at full brightness. After a test battle it was blurred until the
  game was started anew, and a little so when it was opened from the menu (issue 373).
- An explosion leaves a burnt patch with ragged edges on the ground. It was made of small square
  blocks, plain to see from low over the battlefield.
- Burnt patches, tank tracks and all that is painted flat on the ground lie on a hillside whole. They
  broke into shards there.
- Players in black and in dark blue can be told on the statistics' graphs and the allies' and companion
  screens: their lines and bars have a pale edge.
- The D-gun's ball goes as far as in TA: 240 pixels, the D-gun's range, ordered or fired by hand. It
  ran on for more than three times as far, destroying all in its way.
- Seen from a unit's own eyes, the ground in the middle distance is calm: streaks of red, green and
  violet ran across it, plainest on deserts and metal worlds.
- WATCH HIGHLIGHTS shows no fight where nothing was lost: a unit or a building cancelled while it was
  being built, reclaimed or replaced by its upgrade counted as destroyed, at its full price.
- Rain and moonlight change the ground close to the camera as they do farther off. Zooming in on wet
  ground made it look dry, a fifth brighter than the ground round it, and at night gave it back the
  colours that moonlight takes away.
- With `+showranges` and Shift, the ranges' names and the card of the unit under the pointer stand
  over every ring. Rings ran through their words where several units' ranges met, and names lay on the
  tags of units on duty, on "IDLE" and on the words over a building being placed. The name of a shot's
  blast stands over the pointer, which hid it.
- An enemy's building on a hillside no longer levels the ground there before you have seen it: the slope went
  flat in the fog and told you where it stood.
- A building held over the interface, about to be placed, leaves no words at the battlefield's edge. What it
  would make and use stood there, over nothing.
- Ctrl with + or - (or 0) no longer makes the whole screen jump for a moment, in the game and in the
  launcher. INTERFACE SCALE in the settings sets the size of the interface, as before.
- A unit is said to use energy only where it does. The campaigns' Galactic Gate said "Uses 3000 energy
  a second" and takes none; most tanks, Kbots and ships named a small use that is never taken either.
- A constructor's build menu opens at ECONOMY the first time you select it, and after that at the tab
  you left it at. It opened at the tab last looked at with any constructor of its kind.
- The tutorial's last lesson says where the fire order now is, on the screen and spoken, in every
  language.
- The sound of reclaiming, and of a constructor's other work, starts with its spray. It was heard
  while the builder still unfolded its arm.
- An aircraft you send somewhere is heard landing as it starts down. The sound played as it got
  there, seconds before it came down.
- Aircraft with nothing to do hover for one second before they land, not two.
- In the launcher's Settings, GRAPHICS, and on the Benchmark page, the settings that APPLY changes
  stand level with their values.
- A unit you drove in first person no longer turns round and goes back once you leave it: driven
  off, it drops the order it had and stays where you left it. One you only looked round from,
  without moving, goes on with what it was doing (a constructor with its building).
- A factory that is destroyed takes the unit it was building with it. The unfinished unit stood there
  among the wreckage, slowly coming apart. A unit already finished and on its way out lives, and
  reclaiming a factory still leaves its unfinished unit for a constructor to complete.
- A Rocko's wreck slumps a little, its body and launcher drooping. TA's file has the Rocko itself,
  standing whole in a wreck's colours.
- Enemy shots hit a building where its model is, piece by piece as it moves. They went off in the air
  over it and in front of it, and flew through the ends and corners of the wide ones, the Galactic
  Gate's most of all: only a ball round its middle was solid. Shots and bombs that pass over a low
  roof now go on to where they fall. (One fired at the building that passes close beside it, below
  its roof, still hits it: artillery scatters its shells about the towers it is used on.)
- In first person your shots hit whatever they meet, your own and your allies' units and buildings as
  the enemy's: lasers and flames flew through them. Units you are not driving still fire past their
  own side as before.
- Aircraft bank as they turn around. Bombers leaned so little, and transports, gunships and
  construction aircraft hardly at all, that from above they turned flat.
- Aircraft fly on past the edge of the map as they turn or come away from an attack. They slid along
  it, as if along a wall. They still cannot be sent past it, and can be shot at out there.
- Planes fly on smoothly from one patrol point, or one queued order, to the next. Fighters lost half
  their speed for a moment at each.
- The computer's Tritons join the attack on Core's ninth and tenth missions. Half of them never left
  the sea bed they were placed on. Tritons and Crocks climb steeper slopes under water than on land,
  as TA's files give them.
- In a campaign, a wreck's tooltip says what it can be resurrected as only in missions where you can
  build or capture a unit that resurrects.
- Construction aircraft slow down, turn round and fly to where they are sent nose first, and glide to a stop at
  their work. They slid there sideways or backwards, whichever way they pointed, and stopped dead.
- A unit in more than one control group shows the number of each of them beside its health bar; it
  showed only the lowest, so putting it in another group as well seemed to do nothing.
- Saved games keep your control groups. Loading one lost them all. (Saves made before this load as
  they did, without them.)
- Units you are given for free (your Commander, the forces a mission or scenario starts you with) no
  longer count as units you built in your profile: not towards FAVOURITE UNITS, nor the achievements
  for kinds of unit, buildings, aircraft and ships built. Nor do those raised from wrecks, which a
  battle's BUILT total never counted either. What was counted before stays.
- With constructors selected, or REPAIR chosen, a click on the unit a factory is building goes to that
  unit, with Shift and with orders on either button too: it often went to the factory. Click the
  factory beside the unit to help with all it builds.
- With orders on the left button and constructors selected, Shift and a click on a building of yours
  queues its repair, and the cursor over it says so. It added the building to the selection.
- Going through the maps with the arrow keys moves the list one way only. Where the list held an even
  number of rows, it went on past the map and half a row back again at every step up. The same for
  the scenarios, the missions, the lobby's maps, the units and the timeline's archive; the last two
  now move a row at a time as well.
- The skirmish page stays as it is while you go through the maps. At a map described in more or
  fewer lines than the one before, the whole page hopped a few pixels up or down for a moment (other
  pages and dialogs could too), and on a 1920x1080 screen it was shown a little smaller at maps for
  ten players.
- With orders on the left button, a box dragged round nobody keeps the units you have selected. An
  order clicked as the mouse moved drew a small box, and let go of them. A box round units of yours
  selects those as before, and the right button still clears the selection.
- Stone spires stop shots. Lasers, shells and missiles flew through the rock of lava, slate and
  crystal worlds. Units left to themselves hold their fire at what a spire hides, as behind a hill.
  What stops them has the shape of the painted rock and the 3D one together, the same in both views.
- In the classic view a stone spire no longer covers units standing beside it or in front of it, on
  the rock painted lying round its foot: only those behind it.
- Constructors on REPAIR duty no longer help factories build their units, and leave one they were
  helping. They mend what is damaged and finish buildings left unfinished.
- On Linux the game closes at once. With an NVIDIA card it sometimes hung for 5 to 10 seconds first:
  the graphics driver crashed as it shut down while still at work on shaders, and the system wrote
  the whole game's memory to disk.
- FAVOURITE UNITS in a profile counts units of the same name together, whichever faction's they are:
  ARM's and CORE's Metal Extractors, construction Kbots, solar collectors and Kbot labs took a line
  each.
- DEPLOYING COMMANDER stays in the launcher until the game's window is there. It went after two
  seconds, and the page stood there as if PLAY had not been pressed, or the desktop was bare.
- CONTINUE and WATCH offer the battle you played last. An older saved game chosen once stayed there
  for as long as the launcher was open, and CONTINUE went back to before the session just played.
- An open launcher lets the computer go to sleep. It kept the sound device running until it was
  closed, even minimised with its sounds and its music off.
- A game that does not start, or stops with an error, is told of on the Play page with the ways back
  in, whichever page it was started from. After a mod had crashed the game, the Mods page said only
  "Game launched — good hunting, Commander". LAUNCH FAILED goes once what kept it from starting is
  put right.
- A virus scanner or a backup that has one of your profile's files to itself for a moment is waited
  for. The launcher called your service record unreadable then, and would not start the game.
- After a battle opened with USE ITS MODS, the launcher offers your own mods back: UNDO turns them
  on again in their order. They were gone for good.
- Units fire through friends their shots never touch. Lasers and flames pass their own side, and
  missiles launched upright go over it, but a friendly building in the way kept them all from firing.
- An update of the launcher that failed is asked about again before UPDATE NOW tries once more, and
  a launcher left open hears of the version after the one it offers.
- With WHEN THE GAME STARTS: CLOSE the launcher closes although an update has failed. It went to the
  taskbar.
- An error the launcher tells of stays until you dismiss it, however many notices follow.
- The launcher's window goes as soon as you close it, and a launcher started while the last one is
  still ending its work opens once that is done. Nothing opened.
- The launcher keeps its log from the time before, `launcher-previous.log`. Starting it again after
  a fault emptied the log that told of it.
- PLAY was under the edge of the launcher's smallest window at a large INTERFACE SCALE.
- At a large INTERFACE SCALE the page's name in the launcher's header is no longer broken in the
  middle of the word, and a dialog's long title goes on over more lines. It ran under the close
  button.
- A double click no longer answers the question it asks. On RESTORE DEFAULTS, RESTORE DEFAULT KEYS
  or RESET ALL SETTINGS the second click took the RESTORE that came up under the pointer, and your
  settings and keys were gone; on RESIGN it gave up the battle. An answer takes no click in the half
  second after it has come up, in the game's menus and the launcher. Nor does Enter, held a moment
  too long on a dialog, start the game.
- With the keyboard or a gamepad, the launcher goes on from where you were once a dialog or a list
  closes, when a key is set, when a question is answered and while a line comes and goes above the
  page. The way began again at the top of the window. A list opens on what is chosen, and Enter
  chooses and closes it.
- A patrol given with Shift behind a building, an attack or other work goes round between its points
  and where the work left the unit. It went back to where the unit stood when you gave the order.
- Shots told to land on water come down on the mark. They were aimed at the sea bed under it and met
  the water short of it.
- The launcher's side rail keeps the keyboard's or the gamepad's place as you go from Play to another
  page and back. It was lost on the way, and the next arrow began at the top of the window.
- The launcher's libraries go by the arrow keys, and by a gamepad, all the way: an arrow goes to the
  next map, mod or skin, from the one you clicked last, and leaves the list only where it ends. In a
  list, Right goes in to a row's own switch and buttons, and Up and Down go on from the search
  field.
- The arrow keys and a gamepad go up a list row by row to its first. They could jump to the tabs
  over it with rows still to come.
- An arrow key brings the control it goes to into view, in the game's menus and the launcher.
- With several mods on, the foot of the game's title menu names those there is room for and counts the
  rest; pointed at, it lists them all. Their names ran past both sides of the window.
- The keyboard and a gamepad come to every commander on the launcher's Profile page. Those out of
  sight in the list could not be reached, and Enter could ask to delete one you did not see.
- A double click on SWITCH TO switches to one commander, not on to the next. Commanders can be
  switched to and edited while the launcher looks through your maps or your skins.
- F5 looks again on the launcher's pages whatever has the keyboard. After a search it did nothing.
- Hints no longer stay up over a dialog that opens over them.
- Metal makers, and anything else that costs no metal, are built at full pace while you are out of
  metal, and leave no wreck that would give you some.
- Units hold their fire while they build, repair, reclaim or capture. An order to attack still
  interrupts the work.
- A computer player's Commander lays its work down and fights when armed enemies come within reach
  of its gun, in TA42 AI too, and on Normal and Hard it uses its D-gun on those that keep their
  distance. An early raid on it succeeds less often.
- A row of orders given with Shift held is answered once, not at every click.
- A submarine sunk by torpedoes leaves a wreck to reclaim. One such hit was enough to leave nothing.
- The question of RESTORE DEFAULTS no longer moves the page it is on: in the game all of the OPTIONS
  grew smaller while it asked, and in the launcher a scroll bar came and pushed everything aside.
- SHADOWS and EFFECTS in GRAPHICS each open a list of their own in the languages whose words for the
  choices are too long to stand side by side, as Russian's. Opening one opened both.
- RESTORE DEFAULTS in DISPLAY goes back to full screen at your screen's own size, as the game was
  first set up. It left the game in a window of 1920x1080.
- The keys named in the settings' search and in the skin editor are your keyboard's: Strg+F in
  German, ⌘F on a Mac. They were Ctrl everywhere.
- Screen readers are told what each control of the launcher is for: the setting a drop-down, a
  number or a choice belongs to, the order a key gives, the commander a DELETE would remove.
- With the drive of your extra mods folder unplugged, the launcher names the mods that are gone and
  says why, and LOOK AGAIN or TURN THEM OFF gets you playing again; turned on later, each goes back
  to its place in the order. PLAY was refused, and there was no button to put it right.
- A mod's download with a damaged archive in it is no longer installed as if it were whole: the
  launcher says which archive does not read and asks. What else it leaves out of a package it names.
- The buttons that move a mod in the load order go on with the same mod when you press them again;
  the second press moved its neighbour back. After a click on a mod, Alt with the arrow keys moves
  it.
- In the launcher's Mods library a mod's switch stays its own as the list scrolls. Switches slid over
  by themselves as cards came into view, and the keyboard lost the one it was on.
- The south shore of The Gauntlet, and the bottom edge of many other maps, is no longer cut into
  squares, and the modern camera no longer shows square patches of sand there.
- The map editor's red over impassable ground lies evenly. Over the void of a map in space it was full
  of streaks.
- An enemy's metal extractor in sight no longer shows a second, jerking mill over its own.
- A submarine's pieces sink through the water when it is destroyed instead of flying out of it.
- With hundreds of mods installed the load order is drawn faster, and the names of the mods a mod
  shares files with stay as you move mods about.
- Mods of thousands of loose files install many times faster, and the bar shows how far they are
  looked through. A package of thousands of tiny files is no longer refused as half unpacked.
- A mod that is missing is no longer blamed on another mod's broken `mod.toml`, in the launcher and
  in the game.
- A mod is updated, rolled back and removed while skins are looked at. The units' preview held the
  archives of every mod that is on: Windows refused to replace the mod, and its download was thrown
  away.
- An update you rolled back from is not offered again, nor taken by UPDATE ALL, until another
  version is out. A mod set forgotten by mistake can be put back. NOT NOW puts away the offer to add
  the mods in your Total Annihilation folder.
- A GET in the load order shows how far it is there, and why it failed. Cancelling a mod that waits
  for its turn, or that is only connecting, takes effect at once. The time left is told in minutes
  and hours.
- A file dropped on the launcher shows at once that it is being looked into. A mod's download
  installed from your mods folder is no longer listed under PROBLEMS.
- ModDB is asked again when you come back to the launcher if it did not answer before, and the
  pictures missing are fetched then.
- Supreme Commander's maps come into the game as they are made: the first at once, then all made so
  far every minute. They were put there only after the last one, so a power cut, or a mods folder
  that could not be written to, lost them all. An import says before it starts when it cannot write
  to the mods folder. What an import cut short leaves behind (up to 240 MB) goes at the next start.
- SELECT NOT IMPORTED in the Supreme Commander import chooses the maps you do not have yet and those
  an older TA Reborn made. In its list the maps stay where they are as you point at them or tick
  one.
- With large lettering or in a low window the import's introduction no longer pushes its maps out of
  the dialog, and its mods no longer show the converter's version number as their own.
- The units you import from Supreme Commander: Forged Alliance wear the colours they have in that game.
  The Seraphim are black chrome, their lines light in the player's colour that changes as they turn;
  they were a pale silver. The Aeon's armour is silver and its panels are the player's colour, where
  only the panels' outlines were. The Cybran are a warm brown-black instead of a cold grey, the UEF's
  canopies are dark glass, and lights run round the CZAR's hull. The launcher offers to UPDATE the
  factions you imported before, which takes about a minute.
- Supreme Commander's walkers that unpack to fire, the Aeon's Sprite Striker and the Seraphim's
  Suthanus, step as they walk. They slid along on stiff legs.
- Starring or hiding a map keeps your place in the list. The card went to the top and another came
  under the pointer; hiding went back to the start of the list.
- In the skin editor a palette gives all its colours, + COLOUR adds the palette's next one,
  Ctrl+Shift+Z redoes (it undid), undo, redo and Ctrl+S work wherever the keys are, undo after SAVE
  AS keeps the new name, and trim turned off and on keeps its colour.
- Several skins imported at once: those that failed stay named to the end, and closing the launcher
  meanwhile asks first. A paused skin preview turns and changes colour at once, and the preview no
  longer goes blank between two skins.
- On the skirmish page in a narrow window, or at a large INTERFACE SCALE, each computer player's
  list of levels opens. Only the first one's did.
- A key held down since before a battle began is no longer taken for one pressed in it.
- The game no longer stands still for good on its first loading screen now and then (about one start in
  a hundred here, in full screen on an NVIDIA card). It set the window's pictures up anew while the
  graphics driver was compiling shaders, and the driver did not always come back from that. They are
  set up once as the game starts, and never while shaders are compiled.
- When the graphics card stops working in the middle of a frame, the game says so, and where your
  battle was saved. It could end in a crash report instead.
- When the graphics card has no room for the units' models, the game says so. It could leave a black
  window with the battle going on behind it.
- The benchmark leaves your autosave alone. On a computer that ran short of memory in it, it saved
  its own battle over yours and stopped in the middle of the run.
- TA: Escalation's transports load and unload (issue 369). The Atlas, the Valkyrie, the Sky Crane, the
  Emissary, the Hercules and the Dragonfly do it by their fire orders, as the mod means them to: that
  button now reads LOAD UNITS, UNLOAD UNITS and CARRY UNITS, in the classic interface with the mod's own
  pictures. They knew no unit built after themselves, and never let go of the others. The mod's transport
  ships and hovercraft, its Ark and its Courier do the same while they are switched on. The LOAD and
  UNLOAD orders and a click on a unit work with all of them too.
- TA: Escalation's Galactic Gates bring units over: choose ATTACK with one, then click on another of yours,
  and the units standing round that one come through.
- Total Mayhem's Hercules and Raven pick up all the units round the place they are told to ATTACK, set
  every one of them down again and can then load anew. They fired their missiles at the place instead.
- In TA: Escalation and Total Mayhem, scouts, radars, jammers and flak vehicles no longer fire weapons
  their makers gave them only so that they could be sent along with an attack. In TA: Escalation they
  shot glowing missiles that did nothing; in Total Mayhem jammers, radars, flak vehicles and the Truck
  had heavy rockets, or a sniper's gun, for free. Sent to attack, they still go along and keep their
  distance, and no longer run after the enemy by themselves.
- TA: Escalation's towers notice an Aegis that is built after them, and are armoured by it. Its advanced
  plants take on the Level 2 Unit Upgrade they make, which used to stand in their yard.
- Ships and hovercraft go all the way to where you tell them to load or unload. On large maps their way
  could end short, and their passengers were set down at the far place all the same, as far as a whole
  map away. Where they can't get there, they now keep them aboard and say so.
- TA: Escalation's Triton, Croc and Gimp drive on land and along the sea bed, as amphibious tanks do.
  They were taken for ships: they stayed in the water, and one made on dry land never left its plant,
  which made nothing more. So were its Ark and Courier transports, and Total Mayhem's Mammoth and
  amphibious construction subs. TA: Escalation's Monitor, Rancor and Inferno, ships that "walk on low
  terrain", now go up a beach, and new ones no longer hang over the water.
- Mods' amphibians do under water what their makers gave them to do there: TA: Escalation's armour
  themselves, Total Mayhem's Mammoth fires its torpedoes.
- Total Mayhem's submarines dive. They sailed on the surface, in sight of every ship and under every
  gun, the capital submarines standing on top of the water. Its capital ships, on the other hand, were
  taken for submarines: only sonar found them, and no gun could hit them.
- Computer players no longer shut their own units in. What they build leaves every unit, and what each
  of their factories makes, a way out of the base. With TA: Escalation their heavier tanks and
  experimentals, four cells across and more, stood walled in behind their own solar collectors, wind
  generators and metal makers, and on worlds of metal the extractors closed the base off, with the
  original game's units too. Nor do they wall in the hovercraft that carry their units over the sea,
  or make one that could not leave its yard. Both Reborn AI and TA42 AI see to it.

## 1.1.6 — 2026-12-23

The game has a new look from the title menu to the battle screen: every map stands as a lit relief
on a command table, and every page works with the keyboard or a gamepad alone. TA42 AI, a second
computer player after nl-saw's design, joins the game's own, now called Reborn AI, and mods can
bring computer players too. The enemy's scripted attacks in the campaigns now reach the player, so
many missions are harder. Transports pick up enemy units as in TA, a group can move freely instead
of in formation, and the right mouse button fires a driven unit's other weapon. The edge of the map
sinks into the clouds, and metal worlds hang in space. The game opens three times faster, large
battles run more smoothly, and loading no longer freezes now and then on a busy computer. Games
saved with 1.1.5 can't be resumed, and 1.1.5 and 1.1.6 can't play together; replays recorded with
1.1.5 still play, but may turn out differently.

### Added
- The sand table. On the skirmish page, in SCENARIOS, on the CAMPAIGN page, in the multiplayer
  lobby, in a mission's briefing and in Conquest the map is a lit relief on a command table rather
  than a flat picture: its hills and cliffs raised, sea and lava at their level, the sides cut like
  a slab of ground. It sways slowly (still with reduced motion). Drag bare ground to turn and tilt
  it, double-click to set it straight. The starts stand on it on pins, clicked and dragged as
  before. Where the graphics card cannot draw it, the flat picture stays.
- The title menu's first entry is the way back into the war: a card with the map's ground for the
  newest saved game, else the campaign's next mission, Conquest's next battle, a rematch of the last
  skirmish, or the tutorial's next lesson. One click starts it.
- MULTIPLAYER leads with the games on your network: each with its map's picture, its players, your
  ping and whether it has a password, a radar sweeping while it searches. Hosting and joining by
  address are a card each, and your address on the network stands there to copy for friends, with
  what to look for over the internet.
- The multiplayer lobby, laid out anew for windows of every size. At the left the battlefield,
  everyone's picture pinned on their start and allies' starts joined; at the right a plate for each
  player with their picture (a computer player's is its Commander in its colour) and a lamp that
  turns green once they are ready, two teams facing each other across a VS. The host picks the map
  in a dialog of its own (the others are told once it is chosen), sets who sits in a seat and how a
  computer player plays on one card, and deals the teams at a click: FREE FOR ALL, TWO TEAMS or
  PEOPLE VS COMPUTERS. The chat and START BATTLE or READY are always in sight. Whoever takes an open
  seat is on that seat's team.
- SCENARIOS show each battle's map in the list and a medal for every difficulty won.
- BATTLE STATISTICS begins with four instruments (army value, metal and energy income, units: the
  figure now, how it changed in the last minute, its line). A click puts one on the graph, which
  marks what happened and when. The result's GRAPHS mark the key moments the same way.
- The command deck answers you: an order's button lights for a moment as the order goes out, by a
  click, a key or a click on the battlefield; a standing order that changes says what it is set to
  (HOLD FIRE); a build picture fills as its unit is made and a light crosses it when it is done;
  stores, incomes and the selection's figures count to their new values instead of jumping (not with
  REDUCED MOTION).
- The ring round what a tower being placed can hit says so (WEAPON 300).
- A standing order shows its setting at a glance: HOLD FIRE is a round struck through, RETURN FIRE
  one going out and one coming in, FIRE AT WILL three abreast, and a selection of different settings
  lights each it has. An army's stand in rows with their words (FIRE AT WILL, HOLD POSITION,
  FORMATION), and a click on any setting sets it at once.
- A selection box marks what it would take while it is dragged, the strategic icons too, and can be
  dragged down between the deck's plates to the foot of the window.
- MAP OF THE DAY: a button under the launcher's PLAY that opens QUICK BATTLE on that map, another
  each day.
- Battles between computer players are told by their personas: the cast's scoreboard, the companion
  screen, the statistics, the event history and a film's title card say "Marshal Hale" against
  "Overseer Kaan", with what each is ("Reborn AI (Hard)") beside or under the name. The names come
  from the battle itself, so everyone who opens a replay reads the same ones. A battle with a person
  in it names its computer players as before.
- LOADING SAVED GAME has a CANCEL, and a replay's FAST-FORWARDING a WATCH FROM HERE, for a long
  battle that takes a while to play again; Escape, or a gamepad's B or Start, does the same.
- SHADOW DEPTH in the graphics options, in the classic view and the modern camera alike: 0 keeps
  the shadows as they were; more makes them darker, the sky's light kept out of them, and (modern
  camera, where they are soft) their edges sharper. On units, buildings, trees, the ground, wrecks
  and the sea alike, ray traced or not. In the classic view it also grounds the units and buildings
  in a soft shade where they stand (as the modern camera's ambient occlusion does), so a low
  vehicle under TA's high sun no longer stands there with next to no shadow. Not part of the
  graphics levels, and without effect while SHADOWS is on Low, which turns them off.
- TA42 AI, a second computer player that comes with the game, as a mod (turned on in every
  profile once; turn it off on the launcher's Mods page). Choose it for any computer's seat of a
  skirmish or a multiplayer battle beside Reborn AI. It is Reborn AI taken further, by the design
  of nl-saw's TA42 AI (pull request 248): it charts the map in zones and keeps a ledger of the
  threats in each, builds what the fighting calls for, sends its forces at the enemy's richest
  ground (with units that can hit what is there: no tanks at an extractor under a lake) and calls
  them home when the base is threatened, and pulls damaged units back to be repaired. It has
  Reborn AI's difficulties, eight styles (General, Rush, Turtle, Tech, Air, Land, Naval, Random),
  and can keep to the unit limits of the map's AI profile, as TA's own computer
  player did (off by default: it plays stronger without them). It tells its allies what it is
  doing in the chat, in every language the game speaks. It keeps its turns within their limits on
  the largest maps: in an eight-player battle on Supreme Commander's The Great Void, imported, its
  heaviest turns take under a fifth of its allowances. Its source is the example of a whole computer player for
  modders: `sdk/ta42`, built with `ta-tools ai build sdk/ta42 --mod assets/mods/ta42`.
- A FORMATION / FREE MOVEMENT switch among the standing orders (under modern movement): units set to
  free movement still go to their place in a group's shape, but at their own speed, not held to
  the group's pace. A selection of both shows as mixed, both settings lit.
- The up and down arrow keys move through the lists of the menus: the skirmish maps, the
  campaign's missions, the scenarios and the multiplayer lobby's maps (for the host).
- Computer players from mods. A mod can bring computer players of its own, and the skirmish page
  and the multiplayer lobby offer them for any computer's seat after TA Reborn's own, with their
  options and an income and build power bonus. Each runs in a sandbox, sees only what its side
  sees, and plays in step on every computer. If one fails, TA Reborn's own computer player takes
  over its side, and everyone is told which failed and why. Saved games and replays keep them. The
  mod check reads their modules as the game runs them.
- The launcher's Mods page for computer players from mods. A mod that brings only computer players
  is a kind of its own in the library, with a chip-shaped badge; a mod that brings units too is
  tagged on its card. COMPUTER PLAYERS in the toolbar lists only the mods that bring them, and the
  search finds them by their computer players' names. A mod's details show a card for each of its
  computer players: what it plays like, its options with the choice a seat starts with, whether it
  follows your signals or talks in the chat, and whether the game offers it (or why not), then how
  to choose one and what its sandbox keeps it from. PLAY AGAINST IT, there and in the mod's
  right-click menu, turns the mod on and opens the game's skirmish page with that computer player
  in the seats against you (`--skirmish-ai <mod>/<id>`). The notice after installing one names its
  computer players, with TURN ON, and the load order says which mods are computer players.
- For modders: a kit for writing computer players (`sdk/`, MIT OR Apache-2.0), with an example and
  the game's own computer player to start from. `ta-tools ai new` makes a project with its mod,
  `ta-tools ai build` builds it into the mod (with WebAssembly's SIMD instructions on: the same
  decisions on less fuel), and `ta-tools soak --ai` plays a battle with it and
  says how long its turns took, how much of their limits they used, and whether it plays the same
  twice. A computer player can ask whether a unit's shot would clear the ground before it orders
  an attack, read the map's keys for TA's computer players (its `aiprofile` among them) and the
  files under `ai/` of the battle's content, such as TA's AI profiles or tables of the mod's own,
  ask how much of its turn's limits it has left, and draw marks on the battlefield for its maker
  (dots, lines, circles and words), which the game shows with `TA_AI_DEBUG=1` beside a line on
  how each such computer player is doing. It can also speak in the battle's chat: answer its
  allies' signals as TA Reborn's own computer players do, and say lines of its own from its mod's
  `mod.toml`, to one ally, its allies or everyone, translated by the mod's `lang/` and filled in
  with numbers, unit names and player names. The game greets allies on its behalf when its mod
  says it follows signals, and the mod check reviews its lines. See "Computer players of a mod's
  own" in docs/MODDING.md.
- For modders, version 1.1 of the computer players' contract. A computer player knows its own
  units' kills and ranks (as a player sees only their own), and which of its units were hit since
  its last turn, those destroyed since included: when, by which weapon, and by whom where its side
  could know (an enemy in sight or on radar). It can read the ground's regions a row of the map at a time, and the kit keeps them
  for the battle, so mapping the whole ground takes a call a row instead of a call a cell (on Red
  River, 960 calls instead of over half a million for each kind of movement). Computer players
  built with the kit's first version play on unchanged. `ta-tools soak --details` shows where a
  computer player's turns spend their time, question by question, and `--starts 2,0` chooses the
  players' start positions.
- For modders, version 1.2 of the computer players' contract: computer players built with the kit's
  version 1.2 take their turns together, on the first tick of each half second, and the game thinks
  them side by side on the computer's cores, so a battle with several of them waits for the longest
  turn instead of all of them one after another. Late in a battle on Red River with four of them at
  the fastest speed, the time each frame spends running the battle fell by about a sixth against
  the same turns thought one after another, and the frames over 12 ms from nearly a third to one in
  seventeen. Computer players built with an earlier kit play on as before, each on a turn of its own,
  and `ta-tools soak` says which turns a computer player takes.
  A project made with an earlier kit moves to 1.2 by taking the new kit's crates (the starter kit's
  `kit/ta_ai` included: its computer player no longer checks for its own turn).
- Alternate fire for a unit you drive from inside it: the right mouse button, or B on a controller.
  Each weapon has its button: a destroyer's cannon is on the left and its depth charges on the
  right, a Krogoth's Annihilator on the right and its other weapons on the left, a Commander's
  D-gun on the right and its laser on the left.
- Balance, first person only: a Commander you drive charges its D-gun and cools it down. Hold the
  right button for a second and release to fire; let go sooner and nothing is fired or spent, and
  without the energy for the shot it does not charge (the D-gun's name turns red, and asking for it
  then blinks it and sounds the Commander's refusal). A ring round the sight and the D-gun's bar
  fill as it charges, and it hums, higher as it fills. The D-gun then takes three seconds to load
  again, where TA's loads in about one, and a beep tells when it is ready, cooled down and with the
  energy for a shot. The same for every player in a battle, and no setting turns it off. A
  Commander ordered to D-gun from the battle's view fires and loads as in TA.
- `TA_SHADERS=<folder>` reads the renderer's shaders from that folder, for trying a change without
  building the game again.
- `ta-tools soak --commander` plays a battle by the skirmish's default rule: a player that loses
  its Commander is beaten, and the battle ends with one side left. Without it the report now says
  when a player lost its Commander in a battle that went on, and how long each was out of energy
  with its metal store full.

### Changed
- The command deck is slimmer and laid out anew: the forces' plate only as tall as its rows, the
  selected unit's picture as tall as the deck, a picture for each kind of a mixed selection, the
  orders in one grid, each always in the same place, the standing orders under them, and larger
  build pictures with their tabs on the plate's top edge. A tower's or a building's orders take a
  lower plate.
- The top bar holds still as its figures change: the store's size and its warnings stand in its
  gauge, idle builders and factories are counted beside their glyphs, and MAP, MENU and SHARE are
  buttons. A full store says how much it holds beside FULL, and a rate that only trembles stands
  still.
- The radial menu's words are whole in every language, its arrowheads at the rim, and over a mixed
  selection it says how many units take the order (37 units). It keeps under the top bar.
- A replay's and a spectator's controls stand at the foot of the screen, beside a selected unit's
  card, no longer over the middle of the battlefield. The cast's kill feed has plates as wide as
  their words, and a cross for a loss nobody made.
- The companion screen: a mixed selection has a picture of every kind, with COMBAT, BUILDERS,
  DAMAGED and IDLE under them; the events stand under a wide map; a list says beside its heading how
  many more it holds, off its rows; the groups of units always show whole.
- PAUSED shows your forces on the battlefield, the battle in a line of figures, RESUME large, and
  its other entries in three groups with icons and keys. It, STATISTICS and CONTROLS use the whole
  screen's size.
- CONTROLS has its sections side by side and its keys drawn as keycaps, with nothing shrunk at
  1280x720. The F1 page is as tall as what it says, in two columns where one would not fit, and
  keeps off the minimap.
- The commander's page is a dossier: the commander's file at the left, the tabs beside it, the
  achievements' filters in fewer rows (in the launcher too).
- The jukebox is a turntable, its arm crossing the record as the track plays, clear of the
  commander's card, the track's name never cut.
- The menus and a battle's result are larger in windows more than 1080 points tall, laid out as at
  1080p: a third larger at 1440p, twice at 4K (Windows at 100%). They were small in the middle of
  such screens. An INTERFACE SCALE larger than that still counts.
- A battle's result shows the promotion and the achievements it earned without scrolling in a full HD
  window with Windows at 150%: the rank's progress stands beside its name, the achievements in one
  row with their caption, and the title and the margins give way there.
- The menus with the keyboard or a gamepad alone: every control can be reached and is ringed when it
  has the focus, a page opened with a gamepad starts on its main button (BEGIN MISSION on a
  briefing), and closing a dialog or a list goes back to what opened it. The left stick works as the
  d-pad does, and holding either goes on. Up and down find what is further to the side, and scroll a
  long text. In the jukebox left and right go through the track, up and down set the volume.
- Saved games and replays show their battlefield in the list, and the campaign's briefing marks the
  places its orders speak of on a larger map.
- Range rings and the SIGHT overlay are lighter: a clean line with its colour gathered inside it,
  and the land in view. With SIGHT on, the edges of radar and sonar cover are outlined.
- SHARE: pick the ally once, then what to give. The allies' cards keep above the deck, those under
  attack first. CHEATS has two tabs, the battle's rules and its units, and stands whole on a small
  screen.
- The units page shows more units in small windows; the scenarios and the campaign fill their page;
  a lesson's length stands on its title's line; the title menu's shade ends without an edge.
- Photo mode with its panel hidden: the line telling how to get it back fades after three seconds
  and returns when the mouse moves.
- LEAVE THE BATTLE? and QUIT THE GAME? say that the replay so far is kept, and no longer that a
  battle not saved is lost: it cannot be gone on with later.
- WATCH HIGHLIGHTS loads behind the loading screen, as every battle does. Where the graphics card
  has no room for it, the game goes back to the menu and says why; it closed.
- The launcher's Play page. Your last photo, the last battle's map or the map of the day fills the
  banner across its whole width, softened and toned down only behind the words, and drifts very
  slowly while the launcher is in use (not with REDUCED MOTION). After an update, UPDATED TO is a
  slim strip under the banner with the news in two lines, so that every way into the game is on the
  first screen. The mods that are on are a short line ("4 mods on: Ship Hulls, Naval Additions and 2
  more") with the whole order in its tooltip: pressing it opens the load order, and pressing the
  settings line opens the settings.
- The mod check: a weapon that is missing is an error only where it leaves a unit that fights, or a
  commander, with none; a unit with another weapon, or one that builds, plays without it (a
  warning). TA: Escalation and Total Mayhem no longer show as broken. A small texture kept whole to
  its last mip level (a far model's paint) is no longer noted.
- ROLL BACK puts the version it replaces in the Recycle Bin instead of deleting it, and the
  questions before ROLL BACK, REPLACE and REMOVE say what becomes of each version.
- For modders: `ta-tools verify` and `overlaps` name an archive that does not open and go on with
  the rest; `verify`, `overlaps` and `validate` exit with 1 when something did not read (`validate`:
  a file that a `--mod` brings). `validate` takes a quarter of the memory.
- The battlefield's edge with the modern camera. The ground and the sea carry on a little way past
  the edge of the map, darkening as they go, and dissolve into the dark clouds round it, where they
  ended in a cut black cliff. The edge itself still shows, and nothing further out is drawn.
- A calmer sea: from above, a soft sheen where the sun catches it, in place of a hard white glitter
  (harshest in the fog of war). And the fog of war keeps the colours of the ground under it, dimmed
  and half drained, rather than turning it nearly black.
- Explosions light the units round them in the units' own colours. A dozen shots landing together
  bleached everything near them white for a moment; now their light is held short of that, and metal
  glints in the colour of its paint.
- Strategic icons in a crowd. Where thousands of units stand together their icons shrink, so the
  ground and the fighting show between them (a Commander's star never does), and they are flat
  shapes with a light edge rather than shaded balls.
- Blasts seen from a cockpit, or from a camera low beside them: sparks and embers stay sparks
  however near they pass, and the earth thrown up is solid, lumpy and lit from where the sun
  stands. They crossed the glass as glowing balls and flat brown discs the sky showed through.
- Lightning is a cold flash, twice, with the clouds lit from within and the storm dark behind it.
  It used to part the clouds for a moment: warm sunlight and blue sky in the middle of a downpour.
- Rain clouds close over the whole sky: the stars, the moon and the sun no longer shine through a
  shower.
- Metal worlds (Core Prime's maps) have no air: under the modern camera there are no clouds and no
  smog over them, only space and stars round the map, as round an asteroid. Their void cells show
  the stars through them.
- TA Reborn's own computer player is now called Reborn AI. The skirmish page and the multiplayer
  lobby offer it for each computer's seat, then the computer players of the mods turned on, by
  their own names, and a battle names its players so: "Reborn AI (Hard)", or a mod's by its name.
- A mod that brings computer players and nothing else counts only in a battle that seats one of
  them. Having it on or off no longer keeps anyone out of other multiplayer lobbies, and saved
  games and replays name it only when their battle seated one. A lobby that seats one shows, on
  each person's seat, who lacks the mod or has another version of it, and waits for them; a player
  coming back to the battle is checked as well. A mod that brings anything more counts in every
  battle, as before.
- Mods can come with the game: the launcher marks them COMES WITH TA REBORN, turns each on once
  for every commander profile, and neither updates nor removes them (turn one off instead).
- `ta-tools ai build` keeps no path of the computer it ran on in the module it builds: a panic's
  place names the crate's own files, and a module comes out the same wherever it is built.
- The skirmish page, laid out anew to set a battle up at a glance.
  - **Starts:** the battlefield is large, on the sand table, with every player's start marked in
    their colour. Click a start to begin there, or drag any player's start onto another to move
    them there (swapping with whoever starts there); the starts chosen are kept with the
    skirmish. Right-click one to let the game deal it again. Allies' starts are joined by a line.
  - **Players:** each player is a card with their colour, side and team, and a computer's level,
    persona and bonus beneath. A click on its badge changes the colour. Players are added and
    taken away whole, with no closed seats left.
  - **Match-ups:** 1 V 1 up to 5 V 5, FREE FOR ALL and YOU VS ALL set the players and teams in one
    click. A fight card over START BATTLE shows who fights whom.
  - **Rules:** the rules that differ from TA Reborn's own show as tags under the map, and change in
    a dialog of their own.
  - **Fit:** the page fits the screen. The players' list scrolls instead of the whole page
    shrinking, and the map list marks maps with too few starts for the players set up.
- The launcher's Mods page, easier to read at a glance.
  - **Library:** each installed mod's card has a switch of its own, so a mod goes on or off
    without opening it, and the pictures of the mods that are on are marked ON.
  - **Load order:** each mod shows its picture, under a row for the base game (Total Annihilation's
    and TA Reborn's own files, which every mod goes over). A line under each mod names the mods it
    shares files with: those whose files it replaces (green, loaded before it) and those replacing
    its own (amber, loaded after it), with how many files each. Pointing at a mod joins its row to
    theirs.
  - **Mods that are off:** the installed mods that are off wait under the load order, each with its
    switch, to be turned on from there.
- The computer players read a battle through a window of their own, which shows them only what
  their side sees: the groundwork for computer players that mods bring. They play exactly as
  before: they never looked past the fog of war.
- Computer players from mods start sooner: each is compiled once and kept for later battles and
  runs (the starter kit loads in 33 ms instead of compiling for 360 ms). Their longest turns late
  in a large battle are up to three times shorter (34 ms to 12 ms for the starter kit on Red
  River): the kit keeps what occupies each cell for the rest of a turn, and the fixed-point
  arithmetic they share with the simulation works in 64 bits where the result fits, exactly as
  before.
- Computer players think while the frame before draws, on a thread of their own, instead of in the
  middle of the next frame: a turn reads the battle as the tick before left it, so it can start as
  soon as that tick is done, and its orders wait for their tick. They make the same moves as before,
  so replays, saved games and multiplayer are unaffected. Late in a large battle against four
  computer players from a mod, the time each frame spends running the battle fell by about a
  seventh on average and by a third in its slower frames (4.8 ms to 3.3 ms at the 95th
  percentile), and turns that held a frame up for several milliseconds no longer do.
- Reborn AI thinks faster on the largest maps, making the same moves: its constructors' search
  for a place to build rules out the cells a building cannot stand on before it works out the
  ground's height there, and answers whether the builder can get there for a whole square of
  places at once; and charting the sea for a fleet reads the map's regions a row at a time and
  sweeps them a cell at a time. In an eight-player battle on Supreme Commander's The Great Void,
  imported, its turns over thirty minutes took 46% less time in all, and the longest about 4 ms
  instead of 14 to 17 ms. TA42 AI's search for a place asks the game in the same order: its
  heaviest turn there asks for half the work it did.
- Frames are made ready faster where many trees, rocks and wrecks are in view: the features round
  the view are looked over on every core, and once a frame instead of twice. In the benchmark's
  Highland scene, with some 26,000 features round the view, the processor's time for a frame fell
  from 6.3 ms to 4.0 ms. On the reference computer (4K, 8x antialiasing) the reference scene went
  from 100 to 125 frames a second, and the settings test's Low from 185 to 227.
- A large group's move order holds the battle up less: the map of distances to its goal that the
  group shares is worked out about a fifth faster (18 ms instead of 24 ms over a whole 1024 by 1024
  map). It comes out the same, so battles play exactly as before. In a stress battle of 1,500 units
  a side, the slowest ticks, those that work such maps out, fell from 23 ms to 19 ms.
- Such orders hold the battle up less again: where each kind of unit can stand, over the whole map,
  is kept from one map of distances to the next, and brought up to date from the buildings, trees
  and wrecks that came or went since, instead of being looked over afresh for each. Battles play
  exactly as before. In the same stress battle the slowest ticks fell again, from 21 ms to 16 ms;
  with 10,000 units a side, from 51 ms to 45 ms; and as 5,000 units set off across the whole of
  Highland Rift, from 67 ms to 57 ms.
- The game opens and battles load sooner: the work is done on every core, done once, and done while
  the graphics start rather than after them. On the reference computer the game opens on its
  menu's battle in 2.3 seconds instead of 6.8, and a battle on Highland Rift is ready in 0.6
  seconds instead of 3.3. Everything loaded comes out the same as before, so lobbies, saved
  games and replays match as they did.
  - What needs no graphics card (the game's data, its units, the maps, the campaigns, the check of
    its files and the units' paint) is read and made while the graphics start: what is left to do
    after them takes 0.12 seconds instead of 0.83.
  - The check of the game's files that lobbies and records compare reads them on every core, a
    piece at a time, and TA's archives are unpacked with zlib-rs, about twice as fast: 0.2 seconds
    instead of 1.7.
  - The units' models are built on every core before they are added, and so are the wrecks' and
    heaps': 0.3 seconds instead of 1.1 for the units, 0.4 instead of 1.0 for the wrecks and heaps.
  - Which faces of the models a 3D camera sees from behind, to give them backs, is worked out four
    times faster, eight pixels at a time and the same to the bit, and the cores no longer keep one
    another waiting for memory as they do it: the models are built in 0.28 seconds instead of 0.55.
  - The ground's tile pictures are made on every core: Highland Rift's ground in 0.45 seconds
    instead of 1.1.
  - Reborn's paint for the units is worked out a quarter faster, and then in about a third less
    time again: its colours' sRGB values are looked up instead of worked out, its enlargement
    reads the paint from tables made once for each column and row and takes the four samples
    along an edge side by side, and its textures are read on every core instead of one. It comes
    out the same to the bit, in 0.96 seconds instead of 1.49 on eight cores, and 0.42 instead of
    0.59 on the reference computer.
  - The list of maps is read once instead of twice, on every core: 20 ms instead of 290 ms.
  - The pictures of the trees, rocks and wrecks TA painted are made ready on every core:
    Highland Rift's in 0.35 seconds instead of 0.49.
  - The ground's materials and the 3D trees and rocks are unpacked on every core.
  - The ground's heights are smoothed a row at a time: Highland Rift's in 26 ms instead of 115.
  - Where each kind of unit can go is found a run of cells at a time instead of cell by cell:
    Highland Rift's in 18 ms instead of 67.
  - The ground's colours, the shade in its hollows, its shores and the lava's glow are worked out
    on every core, and its pictures no longer make a hundred megabytes of colours only to average
    them: Highland Rift's ground and water in 0.13 seconds instead of 0.38.
  - The wrecks' and heaps' models are built while the trees' and rocks' pictures are made, and the
    explosions' pictures are unpacked on every core: Highland Rift's trees, rocks and wrecks in
    0.14 seconds instead of 0.23.
  - The models' memory is taken at once instead of growing a model at a time, and which of their
    edges no other face meets is found in half the time.
  - The graphics card is looked for with Vulkan first, and with the others only while Vulkan
    offers none as good, instead of with them all at once: Direct3D 12 opens a device on every
    card to list them. The game's graphics are open 0.2 seconds sooner.
  - The game's data and the units' paint are read from the moment the game starts, while the
    window and the graphics card open, on threads that give way to them: on a computer with fewer
    cores the window comes up as soon as it did.
  - The window's picture is set up while the renderer is built instead of before (NVIDIA's driver
    takes a third of a second over it the first time), and on Vulkan and Metal the renderer builds
    its pipelines side by side, as it did on Direct3D 12 with FXC: the menu is ready 0.2 seconds
    sooner.
- The first-person view's keys show as a short CONTROLS card at the left of the picture, one line for
  each thing to do beside its key or button, in place of the row of keys across its middle.
- A Commander's laser fired from inside it flies no farther than the Commander can see (290 px),
  and fizzles out there without a blast: aimed at the sky it ran on to some 450 px and burst as
  if it had struck something. Ordered to fire, it is as it was.
- A D-gun's ball burns a blackened trail on the ground as it tears along it, scorch marks all the
  way that fade as a blast's do. Over water, or flying above the ground, it burns nothing.
- In the missions the enemy's scripted attacks set out again, as TA's own did: units told to attack
  your Commander, a building, a group or a kind of unit go for it across the map, whether their
  side sees it or not. Every such order on something out of sight was dropped the moment it began,
  and the raid never came. Many missions are harder for it.
- The computer players, Reborn AI and TA42 AI, keep their economy going better. With their power
  plants destroyed they switch extractors off until they can build again, and a builder leaves what
  it is at for a new power plant. They no longer send one constructor after another to the deposit
  where the last was killed, nor take an extractor down for a larger one that has no room there.
  Short of metal with power to spare they put up metal makers before anything else, and fewer hands
  at a big project; short of power with metal to spare, power plants before more extractors. They
  wait with an upgrade or a unit that would take all their energy for minutes (Supreme Commander's
  factions), and put up the power for it first.
- In a battle that goes on without Commanders, the computer players send small parties round the
  map to find what is left of a beaten enemy, instead of standing in its empty start. Their attacks
  no longer turn back from towers that are only just laid.

### Fixed
- The loading screen no longer freezes for good, nor closes the game saying "The graphics card
  stopped working", now and then on a busy computer. The window's picture was set up four times over
  while the game loaded, at the size it had, and an NVIDIA driver busy with the shaders could hang
  on it. It is set up once, and again only when the window's size or VSYNC changes.
- The battle no longer stands still for a moment every thirty seconds. Saving the career took longer
  with every battle in it (about 70 ms after 120, 180 ms after 400), between two frames, in
  multiplayer too; it is written on a thread of its own now.
- INTERFACE SCALE can be set with the mouse: a nudge sent it to 190%, the page jumping about under
  the pointer. The new scale is taken as the slider is let go, in the game and in the launcher. A
  window's width and height are taken once typed whole: the first digit shrank the window to 640.
  "150" typed as a percentage is 150%.
- Settings changed in Options are kept when the game is closed, or photo mode opened, with Options
  still up. RESTORE DEFAULTS resets DRIVING, LOOK SENSITIVITY, INVERT LOOK and MENU THEME too.
- Escape, or a gamepad's B or Start, closes the jukebox, a unit's page (F1), CHEATS and SHARE in a
  battle, and the jukebox over the menus. The arrow keys no longer change the map behind an open
  dialog.
- Enter, or a gamepad's A, on BACK, REPLAY, SKIP or MANAGE VETERANS of a briefing, or on the X of a
  page, does what the button says; it started the battle, or saved the wallpaper.
- F10 and the window's X open the battle's menu from photo mode, the options, the event history and
  the statistics, and go to the end of the highlights; nothing was seen to happen, and the menu came
  up later. LEAVE THE BATTLE? closed with Escape no longer comes back by itself, and no page comes
  up after a saved game has loaded for a key struck while it did.
- Conquest: a victory with more than 36 ranked units still standing is recorded; the planet stayed
  the enemy's. Win that battle again (from its save, or fought anew) and it counts. A battle taken
  up from a save older than its conquest says before it is played, and on its result, that it
  changes nothing there. GALAXY CONQUERED asks before NEW CONQUEST clears the finished campaign, and
  Escape and a gamepad's B leave the Conquest pages.
- A saved game loaded has its event history, and the companion screen its events; so has a replay
  for the part skipped over. A game just loaded no longer says that it has not been saved, and its
  enemies do not greet you twice.
- A battle started from the launcher shows its career record on the result page.
- The menu's second try at its own world can no longer replace a battle, the editor or a lobby on a
  card short of memory.
- Multiplayer: a host who closes the game while the battle loads, or whose battle fails to load,
  tells the others that they have left. START BATTLE works at the first click after typing the
  battle's name.
- Replays start at 1x whatever GAME SPEED is set to.
- A film's title card has room for everyone who fought: the names of six players or more ran off
  both sides. The scoreboard comes as the card goes. A replay's picture keeps its shape when the
  window is resized while a film is made.
- First-person view: a line on the glass goes after its time, and KILLS counts the unit's whole
  life.
- The map editor: a copy of a misty slate map, or of Red Planet, keeps ground nothing can cross
  impassable; Ctrl+Z, Y, S, N, O and H, G are the letters of your keyboard's layout; OPEN A MAP
  lists maps saved since; the features' groups show what the map's world has, snow pines and rocks
  and the asteroid maps' moon rock among them.
- Turkish capitals keep their dots. EXPORT CLIP writes its folder as the system does.
- For staged scenes (`--demo stage`): a build paced by the scene no longer finishes everything else
  of its player's, and `seconds` longer than a factory's own time keeps it at work.
- SKIRMISH no longer starts a battle without you in it after a smaller map was chosen.
- A page wider than usual (German, Russian) keeps its way out in the corner, and a lesson's PLAY
  AGAIN fits its button in German. Conquest's REPORT button sits level in its row and the legend no
  longer wraps.
- IDLE BUILDERS ran under MAP and MENU in the top bar (in Russian at 1280x720 MENU was gone). A
  screen reader names the idle builders' and factories' buttons, the settings' sliders, CHEATS'
  switches, an ally's card and a mod's check in the load order; the last two lost the keyboard's
  focus as soon as they had it.
- Right-clicking a unit in a factory's QUEUE took out another of its kind.
- The radial menu opened up to 300 points from the pointer. It opens round it wherever the screen
  has room, over the deck too, and stays round it where the system will not move the pointer
  (Wayland).
- With five or more allies SHARE ran off the screen and their cards went behind the deck. An ally's
  side shows whole, or on the pointer.
- Units reclaimed, given up or upgraded in place no longer show as kills in the cast's feed. The
  scoreboard's pictures keep off its figures in the longer languages.
- A control group of one unit says "1 unit".
- The unit picture's frame was cut at the top, and ENERGY's figures went on to the next line at
  1280x720.
- A stray `.DS_Store`, `Thumbs.db` or `desktop.ini` in a mod's folder (Finder and Explorer leave
  them in folders they show) no longer keeps its player out of battles with others who have the same
  mod, nor their saved games from opening as they were.
- Exporting a film no longer fills the memory where the encoder is slower than the game draws
  (Windows' own encoder, a weak card, 4K): the game waits for it.
- A damaged M4A music file in a mod no longer keeps a processor core busy until the game or the
  launcher is closed, nor keeps the jukebox from showing the other tracks' lengths and titles. NEXT
  pressed again while two tracks cross-fade no longer cuts the first off with a click. The music
  reader's notes about junk in damaged MP3s no longer fill the logs.
- The launcher no longer reads every mod whole again at each start after short visits, and shows
  VALIDATING MODS only while a mod is really being checked.
- OPTIMISE FOR THIS PC shows the level it recommends, not Custom; a graphics level keeps its name
  with less antialiasing, as with a lower RENDER SCALE.
- The Profile page keeps the service record on show while it is read again.
- The Supreme Commander wizard counts the maps still to be made as some of the game's, not as all it
  has.
- The first start: a Mac's language is found when the launcher is opened from Finder or the Dock,
  Linux and Mac players are no longer told their menus are "as Windows is", and the processor's
  threads are named in the player's language.
- A mod whose update was cut off half way is in the launcher's list again at the next start, and the
  version kept to roll back to is no longer deleted while the mod's `mod.toml` does not read. A
  failed update no longer marks a working mod INSTALL FAILED with a red lamp: it says UPDATE FAILED,
  the lamp stays, and the reason can be put away.
- Three in five of the ice chunks on the ice worlds were drawn as the winter maps' glowing ice
  stars, ice trees and lanterns, all year round.
- Ice chunks, pillars, spires and clusters of rock stood in a square dark stain far wider than
  themselves, plainest on snow. Each now darkens the ground under its own outline.
- Rain chosen in photo mode on a world that has none left the battle overcast, dim and wet to its
  end. The clouds now go with it, and the ground dries.
- A scene's or a scenario's `rain = false` keeps it dry to its end; showers came after two and a
  half minutes.
- A black square a third of the screen wide could flash for a frame over a building held for
  placing (and, on Direct3D 12, over other surfaces that looked straight at the camera).
- Pausing the battle with a New Year's firework in the air turned it into a ball of light that
  swelled for as long as the pause lasted, and rockets the view had left behind burst together when
  it came back.
- A seaplane shot down left a fire burning in the air, and a ship or an unfinished building lost at
  sea one on open water, each with a scorch mark. Fires now burn on the ground only.
- With 3D TREES off (as on the Low graphics level) the winter maps' cottages and strings of lanterns
  lay flat on the snow, in battle and behind the title menu in December.
- The instruments in a cockpit greyed over under the cabin's lamp.
- TA42 AI starts one advanced power plant (a fusion reactor and the like) at a time on every
  difficulty. A second could still be ordered by its ordinary power-plant task while the first
  was going up, though the advanced constructors' fusion task kept to one; a second may follow
  once the first is finished, when power still calls for it, with no cap on how many follow.
- Computer players no longer put up two radar towers side by side. Reborn AI did not count a
  tower ordered but not yet begun, so it sent a second constructor to build one while the first
  was still on its way to its own; it counts them now. And the second tower a computer player
  wants from ten minutes went up in front of its base, beside the first: Reborn AI and TA42 AI
  now put it round the base, well apart from the first, a quarter of its radar's reach (500 for
  TA's towers).
- Computer players defend their bases only with units that can hit the raiders. An enemy under
  the water by a base, such as an amphibious unit in a pond, had tanks sent at it that could not
  fire on it: they stood over it, sent again every 25 seconds. (Reborn AI and TA42 AI.)
- The ally cards under the minimap no longer write UNDER ATTACK over a long name, such as a
  computer player's "Reborn AI (Hard)": the name is cut short to leave it room, as on the
  companion screen's cards.
- The top bar's menu for sharing with allies no longer runs under MAP and MENU where the bar is
  narrow (from about 1,000 to 1,400 points wide, such as 1920×1080 at 150% display scaling). It
  stands beside them now, as SHARE ▾, and the bar makes room for it as it does for them, leaving
  out the wind and then the clock first.
- Dragging on the minimap past a unit near the map's edge no longer slides the battle out from
  under the health bars and the duty cards floating over the units (they snapped back when the
  button was let go), nor takes the classic view past the map's edge while the button is held.
- A selection whose units have different fire or move orders shows them as mixed (MIXED FIRE or
  MIXED MOVE, each order among them lit), as TA's panel does; it showed only the first unit's.
- On lava worlds, units no longer walk, hover or sail into the lava, and nothing can be built in
  it. As in TA, the lava is impassable however shallow: kbots waded into it as into water, and
  hovercraft crossed it.
- Depth charges and torpedoes no longer circle. Fired at a spot of water with no enemy to go for
  (or their target gone), they run straight on the way they were fired until their time is up;
  they circled round the spot. Fired at a submarine, they steer for it only as long as their run
  lasted in TA (their `weapontimer`, 3 s for a depth charge), then go on straight.
- One of your own units you have begun reclaiming is no longer stuck as a frame when the reclaim
  stops: left alone a second, it is whole again, free, and back at work, its frame lingering a
  moment and then fading away. Giving it any order lets it go at once and calls its reclaimers
  off. (A constructor reclaimed and then told to build stood frozen.)
- A builder's nanolathe spray thins as your metal or energy runs short while it builds, and stops
  when nothing is being paid for its work. Repairs, which cost nothing, keep their whole spray.
- A building's frame laid on its site flares once as it appears, its wireframe lit up and fading
  over a second, to show where it went.
- With modern movement, a group sent somewhere no longer slows to a crawl behind one of its
  units held up on the way. The group was paced to arrive together, and each time one unit was
  stalled, jostled or turned about, everyone was slowed to wait for it, down to half their speed
  and less. The time is now set once, as the group sets off; one that falls behind catches up at
  its own pace.
- With modern movement, units no longer walk through K-Bot labs, vehicle plants and other
  factories while their doors are open. The open yard is the way out for the units the factory
  builds, and everyone else goes round, as round any other building. With TA's movement an open
  yard stays open ground, as in TA.
- Transports pick up enemy units, as in TA: with Load, or with a right-click on one when the
  selection has nothing that can fire on it. An enemy carried off stays its owner's and is set
  down still theirs.
- An empty transport can be given Load and then Unload, queued, to pick something up and set it
  down as its next job.
- A unit carried is still: it takes no orders, its legs stop and its guns stand down, and it hangs
  square under an air transport as the transport sways, rather than sliding about beneath it.
- An air transport with cargo aboard lands when it has nothing to do, as low as its cargo lets it,
  the cargo still aboard on the ground under it. (It hovered for good.)
- Ship and hovercraft transports load a unit alongside where they lie, on the move or not: within
  their boom's reach and a little more (it is measured from the boom's turret, and the way the
  transport lay to, or a bank the unit stood on, often left it just short). They chased a unit
  until they touched it, and one moving at all they chased about for ever.
- Core campaign, mission 3 (Ambush!): the convoy on Thoroughfare 405 (the transports, trucks and
  builders you start with that go their own way) is no longer yours to command. It keeps to its
  route in your colour while you rescue as many of its transports as you can.
- Campaign missions: a unit you start with that follows a script of the mission's is yours once
  the script lets you take it over or ends, as in TA. Most scripts let you at once. In Core mission
  1 the Commander stays out of the fight while it is reactivated, and in Arm mission 1 the Galactic
  Gate is not yours to pick. Hunting Nhanons' six Hawks join you after six minutes, and the Atlas
  of Cutoff in Sector 6895 after nearly ten. Rock Candy Mountains' construction kbot keeps to its
  patrol, and Prasad Firebase's A.K. keeps guarding The Can. A few transports and scouts finish
  their first flight before they are yours.
- Builders reclaim enemy units, as in TA: Reclaim on an enemy in sight wears its hull away, and its
  metal comes to you as it goes. The enemy fights on meanwhile, moving and firing, until nothing
  of it is left: a kill for you and a loss for its owner. Allies' units are left alone, and so
  are units no weapon can harm (a mission's immune ones).
- With left-click orders, a quick right-click clears the selection even while the mouse is moving.
  Only a longer right-drag turns the view.
- The top bar's metal and energy no longer flash as a store stalls and recovers many times a
  second (metal makers switching on and off as the energy comes and goes): a stall is shown at
  once and held a second and a half after it ends, and the warning (STALLING, FULL, EMPTY IN …)
  and the income and spending figures each have a place kept for them, so the bar keeps one width
  and nothing in it shifts as the figures change.
- A shot striking the water sounds like one. A shell, missile or bomb is heard as its own blast
  dulled, as through the water, under a quieter splash as big as the blast; a laser, lightning
  bolt or flame is heard softened, with no splash. All but two of TA's weapons have no sound of
  their own for the water (`soundwater`) and were heard there as on land. The D-gun's ball tearing
  across the water is heard so too.
- Computer players from mods: the files under `ai/` they read are read as the battle starts, never
  in the middle of it, where a file one computer could not read would set a multiplayer battle
  apart. One that stops gives its memory back at once, rather than at the end of the battle. A
  module larger than 64 MiB is refused as the mod check says it is. `ta-tools soak --ai` runs on a
  thread with the stack the game gives them. Reborn AI, playing in the place of one that stops or
  cannot start, plays at the difficulty chosen for its seat (TA42 AI's and the starter kit's
  option), where it always played at normal. A seat whose mod is turned off, not installed or no
  longer has its computer player is told so in those words, where the notice said its module was
  not one the game can run.
- Computer players from mods, for modders: where the enemy's forces stand, the one read past the
  fog of war, is answered at a computer player's start alone, for the missions without start spots
  it is for. The kit's `World::component_row` reads a row of the ground's regions at once, and the
  kit answers a cell of a kind of movement with no regions without asking the game every turn.
  `ta-tools ai build` takes `--mod` as the other commands do, refuses a computer player the game
  would not offer, and builds with the kit's settings whatever `RUSTFLAGS` says; `ta-tools soak`
  reports a crash in its second playing, and reads a mod's id in any case. The launcher checks a
  mod again when a module in a folder below its `ai/` changes, and shows a module over 64 MiB as
  one the game cannot start. The starter kit no longer runs out of its turns on the largest maps:
  four of it in an eight-player battle on Supreme Commander's The Great Void now play it through,
  where all four stopped within eleven minutes. The modding guide tells how sweeps of the whole map stay within a turn: the
  ground read by rows, and WebAssembly's SIMD, on in the sandbox, sixteen cells at once, as TA42
  AI's distance fields are made.
- The D-gun is heard again as its ball tears along the ground: its blasts sound all the way, where
  it slid in silence after the shot. It goes for every D-gun shot, ordered or fired by hand.
- The Weasel rides on its wheels: up close, as from the first-person view, they were sunk in the
  ground and its hull lay on the grass. A vehicle whose model reaches below where it stands is
  drawn standing on it, as TA showed it; of TA's own, the Weasel alone.
- Build menus list an advanced building after its standard one: the construction ships had the Adv.
  Shipyard before the Shipyard. The classic interface keeps TA's pages as they are.
- A unit that starts a mission with a foot on a cliff walks off it. In the Core campaign's second
  mission, Vermin, one of the Peewees in the north-east corner never moved: every step it tried was
  refused. A unit stuck where it can't stand is now set on the nearest ground it can, as one stuck
  in a factory's walls already was.
- The guns of a unit you drive strike what the crosshair is on. With no enemy under it, a cannon's
  shell set off straight along the line of sight and dropped far short, worst on the destroyers,
  cruisers and battleships, and every gun lower than your eye fired low, most of all the short ones
  such as the Commander's laser and the Warrior's EMG. Shells are now lobbed to land on the spot
  (looking beyond their range, they go to the end of it), and the other shots meet the crosshair. A
  scale beside a cannon's crosshair shows how far the gun is raised, full at the end of its range,
  and red beyond it.
- A shot that flies out of your sight fades out over half a second, with its glow and its light. It
  vanished at once at the edge of the fog of war.
- Aircraft (and all other units) no longer give up an attack when its target goes out of sight. An
  order on a building goes on until the building is gone, its line drawn and the building named on
  the unit's card; after something that can move they go on to where it was last seen, take the
  attack up again if they find it, and then carry on with their next orders. Planes used to make one
  pass, stop and land in the enemy's base (issue 283).
- Aircraft standing on the ground, or just leaving it, no longer fire their weapons.
- In a NO RUSH battle's ceasefire, enemy units can no longer be reclaimed or picked up by
  transports.
- Taking a plan out of a constructor's queue, or moving it to the front, leaves its other orders as
  they were (a patrol got one more leg each time, and a plan could stay in and the rest be
  doubled).
- You are told that you are under attack when an enemy takes one of your units apart.
- Driving a Commander in the first-person view, its D-gun no longer charges under water, where it
  cannot be fired.
- Constructors on a duty work round the place where they were put on it, not the base at your
  start: one at an outpost drove back across the map. On the economy duty, advanced constructors
  upgrade the extractors at hand before they leave for free metal far off, and extractors lost
  while nobody was on duty are put up again at once.
- In a fast or far-off multiplayer battle, a guest's constructors on duty are no longer given a
  second job while the order for the first is still on its way.
- TA42 AI keeps building small power plants past its limit while its power is out and it has metal
  to spare, and its gunships no longer turn back as they set out for a target behind a hill.
- A mod's builder or gun with an enormous reach no longer freezes a battle with computer players.
- A result's key moments no longer call the loss of a single unit the largest battle, and the unit
  viewer no longer warns that a Krogoth's player cannot store the energy for its shots: nobody owns
  the unit on show.
- `ta-tools soak` counts what each side owns with unfinished work by the share built, not at its
  full cost.

## 1.1.5 — 2026-12-18

Far more can be given a key of your own, turning and moving the view among them, and buildings
can be planned over trees, rocks and wrecks, which the constructor reclaims first. On a Mac, two
fingers on the trackpad pan the battlefield, and spreading or pinching them zooms. Supreme
Commander's factions play closer to Forged Alliance: their shots leave the barrels, legs and
landing gear fold in flight, the Fatboy fires only the guns that face its target and builds standing
still, units far off are painted as in Forged Alliance, and builders no longer build through hills;
the launcher offers to UPDATE the factions. Hits throw their sparks on the way the shot was going, a
big blast's shockwave rolls out as a front of dust, and the speed keys gain a 1.25× step. Mods can
set the way each piece's shots leave, how far a weapon turns, factories that build only standing
still and builders that need a clear line to their work. Games saved with 1.1.4 can't be resumed;
replays recorded with it still play, but may turn out differently.

### Added
- Far more can be given a key of the player's own (issue #246), in the options' and the launcher's
  CONTROLS. Turning the view, which took holding the right mouse button, and moving it can each go
  on any key or another mouse button, those at its side too, and the view can be turned and zoomed
  by keys alone. The control groups, the camera positions, the radial menu's middle click, photo
  mode's H and the keys for riding in a unit (taking control, driving, firing, its sight, its
  views) can be changed as well. An action can be left without a key, and goes back to its default
  with one click. The keys are listed by kind, and what else uses the same one is said under it.
  The controls reference, the tips, the tutorial, the cockpit and photo mode name the keys as the
  player has them.
- Buildings can be planned over trees, rocks and wrecks (issue #240): the constructor goes there,
  reclaims what is in the way, the nearest first, and then builds. It is ordinary reclaiming, at the
  same pace and for the same metal and energy. While a building is placed, the cells its constructor
  will clear show amber beside the green ones it may stand on as they are and the red ones it may
  not, and a line over it says what reclaiming them pays. It goes for a single building, a row, a
  filled rectangle and extractors ordered over an area, which had passed over every deposit with a
  rock on it. Dragon's teeth and fortification walls are never cleared away unasked: a site with one
  on it is refused, as is one with anything on it that cannot be reclaimed.
- On a Mac, slide two fingers across the trackpad to pan the battlefield. Spread them to
  zoom in at the pointer and pinch to zoom out. Command-scroll and the mouse wheel zoom too,
  a wheel with smooth scrolling among them. A Magic Mouse pans as the trackpad does, and zooms
  with Command.
- Weapon hits read as pierced from a direction: a hit throws a narrow jet of sparks from where it
  struck on along the way its shot was flying, as if the shot passed through, and its wide shower
  of sparks thins to half, so a burst points the way the shot went rather than spraying like
  fireworks. A unit's death and its falling wreckage still spray every
  way. DIRECTIONAL IMPACTS on the GRAPHICS page, on by default, turns it off.
- The faster and slower keys gained a 1.25 step between TA's own 1× and 1.5×: from normal speed
  the faster key now runs the battle at 1.25× before 1.5×, and the slower key steps back through
  it.
- Mods: a unit may name the way the shots leave each of its pieces, `[LAUNCHDIRECTIONS]` in its
  unit file (docs/MODDING.md): a missile off a tilted rail climbs out along the rail, a torpedo
  out of a tube in the side leaves sideways, each turned as the unit's script turns the piece, and
  a shot that steers comes round onto its target from there. TA's units name none and fire as
  before.
- Mods: a factory that moves may build only standing still, `BuildStanding=1` beside
  `MobileFactory=1` (docs/MODDING.md): it starts a unit, builds on it and lets it go only while it
  stands, the unit on it waiting unfinished while it goes (its script still building), and one
  that walks or drives builds nothing on the sea bed. A unit's speed may differ on land and in the
  water, `LandSpeedMultiplier` and `WaterSpeedMultiplier`, and a weapon toggle may change it,
  `SpeedMultiplier` in its `[TOGGLE]`.
- Mods: a weapon may turn only so far, `FiringArc<n>` in its unit's file (docs/MODDING.md): it
  takes on and fires at only what lies within its arc, the unit's other weapons taking what lies
  outside it, and with `SlavedToBody<n>` its unit turns to bring the target round, as near its
  front as `SlavedToBodyArcRange<n>` says. A weapon may spare its own unit its blasts,
  `noselfdamage=1`, let its shots pass through friendly units, `collidefriendly=0`, and be fired
  from the water alone, `firesfromland=0`. TA's units give none of them and play as before.

### Changed
- The sea of clouds beyond the map takes a little of the map's own colour: the ground below bounces
  its hue back into the clouds overhead, strongest under the map and fading out past its edges, so
  the backdrop belongs to the world it lies under — ice pools white-blue, lava warm — by day and,
  more faintly, by night and under overcast. Space maps draw stars rather than the cloud sea, and
  are as they were.
- A big blast's shockwave, as when a tank, a building or a Commander is destroyed, is a ring of
  dust thrown up off the ground in place of a thin bright line. It rolls out fast from the blast
  in the ground's own colour, lit by the sun and casting a soft shadow, thins behind its front
  into rays and breaks up as it settles, and a skirt of dust billows rides out behind it. With
  the perspective camera and the heat haze on, the air it pushes out shimmers along its front.
  It lies on the ground over hills and stops at the water's edge, where the line floated level
  with the blast over lower ground and ran on over the sea. A nuclear blast's shockwaves are
  made the same way, and an EMP's pulse runs out as a band of blue light.
- Conquest: the aircraft going into a battle, the airfield's gunship and veterans that fly, no
  longer take off with the Commander. They fly in five minutes into the battle, over the edge of
  the map nearest the Commander's start, and the enemy hears of them two minutes before and puts
  up anti-aircraft. A gunship flown straight at the enemy's Commander had won battles before the
  enemy could answer it (issue #213). The airfield's reward and the force going into a battle say
  when the aircraft come, and the battle says when they have. Veteran aircraft still on their way
  when a battle ends go back to the reserve, and games saved before this version keep their
  aircraft with the Commander.
- The numeric keypad's digits select the control groups and its Enter opens the chat, as the main
  keys of the same name do.
- The launcher's pages share one width and margin: Maps, Mods and Skins take the whole width,
  Play, Benchmark, Profile and About a centred column and Settings a narrower one, where a wide
  screen had shown empty bands. The Maps page shows the map's picture first and large, with QUICK
  BATTLE beside SET UP SKIRMISH; a mod without a picture gets a plate with its initials; a list
  with nothing in it says so on a plate of its own; and the profile's overview reads as a service
  record, its XP BY SOURCE a lit gauge beside the latest battles. A failed update or install turns
  its card red and says so first, and the notices stand over the footer, never over a page's last
  rows.

### Fixed
- Supreme Commander's builders no longer build through hills and mountains. Their reach is five
  times TA's, so on TA's maps it went over the ground between them and the site: on The Pass the
  Commander put up a building on the far side of the ridge from where it stood. They now work only
  on what they have a clear line to over the ground: with a hill or ridge in the way they walk on,
  round it if they must, and start once they can see the site. A site they cannot see from
  anywhere they can get to (on a plateau they cannot climb) is given up, as one out of reach is.
  It goes for building, repairing, reclaiming and capturing alike, and the engineering stations
  leave alone what the ground hides from them. TA's builders work as before. The import's units
  say UPDATE: update them to have it. Mods can give their own builders the rule with
  `BuildLineOfSight=1` (docs/MODDING.md).
- Supreme Commander's units far off are painted as Forged Alliance paints them. Its units have a
  lighter model for far off with paint of its own, laid out for that paint, but TA Reborn painted
  them with the near model's: the UEF Triad became a dark square once zoomed out, most often seen
  on small maps such as The Pass, where the view stops before the units turn into icons, and every
  far model was a little wrong. The import's units say UPDATE: update them to have it. A far model
  whose paint is still being read shows the near model in its place, not a flat colour.
- A unit you drive from the first-person view goes on firing on the move. With an enemy under the
  sight it fired once and then held its fire until it stood still, also the units that fire on the
  move by themselves.
- A key can be changed to one with Ctrl, Alt or Shift (issue #246). The wait for the new key ended
  as the first of them went down, so Ctrl+R was kept as Ctrl and Ctrl, which the game did not know:
  the action went back to its default. The wait now shows what is held and goes on to the key, and
  takes Ctrl+C, Ctrl+X and Ctrl+V too, which copy, cut and paste elsewhere.
- The green worlds' shrubs no longer stand in the way of units and buildings (issue #240). Their
  files leave out whether they do, and TA takes that for no, as it does with its metal deposits and
  steam vents; TA Reborn took it for yes, and on Wretched Ridges, which has 7,576 of them, there was
  hardly a way to walk or a place to build. 46 of TA's maps have some. A building put over them
  clears them away as it takes its ground.
- Constructors on patrol, engineering stations, constructors on duty and the computer players leave
  dragon's teeth and fortification walls standing, as TA's files mark them (`autoreclaimable=0`).
  They had taken the player's own walls apart for the metal. Told to reclaim one, a constructor does.
- On Linux the game ends cleanly as its window closes; on Wayland it could crash there, with the
  battle's replay and the settings saved (#239).
- Panning the battle camera reaches the map's edges and corners at every zoom, and the view stays
  where a click or a drag on the minimap puts it. Zoomed out over much of the map it was held to
  the middle: panning towards an edge stopped short of it, the top of the map could lie behind the
  top bar for good, zooming in on a corner slid away from the pointer, and a look on the minimap
  sprang back as soon as the button was let go.
- Zooming out draws the view in over the map evenly, a notch of the wheel like the next. It had
  stayed where it was for the first notches and then swung nearly all the way to the map's middle
  in three of them, up to a fifth of the screen at a time: on a small map, just as one zoomed out
  of a corner to look round. An edge of the map that comes into view now stays where it is on the
  screen, and all the way out the whole map is in the middle of the picture, its top no longer
  behind the top bar.
- Supreme Commander: Forged Alliance's Fatboy fires only the guns that face its target (converter
  version 26: UPDATE on the Mods page). All four of its guns fired at anything, the two on the far
  side shooting across its own hull, and its shells burst on the unit on its bay; on dry land its
  torpedoes went into the ground beside it and hurt it. Each turret of Forged Alliance's units now
  turns as far as it does in Forged Alliance and fires within that arc alone: a ship's rear
  turrets cover what is astern, the Monkeylord's lasers each their own side. The units whose guns
  point the way their hull does, the Riptide, the Aurora, the Blaze, the Ythotha, the Megalith and
  the warships among them, turn to face what they fight. No weapon of Forged Alliance's hurts its
  own unit any more and their shots pass through friendly units, as in Forged Alliance: the
  bombers of every faction took the blast of their own bombs, and shells burst on the tank beside
  the gun. The amphibious units fire their torpedoes only in the water.
- On a Mac, opening or closing the companion screen no longer leaves the battle display black.
  It keeps to its display when that changes resolution, leaves the menu bar clear while the
  battle is in a window, and begins its page below a MacBook's camera housing.
- Long words on small plates and buttons shrink until they fit before they are cut short with "…",
  in the menus and the launcher alike. The space between their letters kept its width as they
  shrank, so some were cut though a smaller size would have done, mostly on Linux and macOS, whose
  lettering is a little wider.
- The launcher's card for a new version shows the release's summary as words: it began with
  the release's name between asterisks, as its notes mark it bold. Its progress rail runs the
  width of the card, with the cross that cancels the download level with the rail rather than
  above it, and keeps its length as the download is checked. The mods' download rails have
  their cross level with them too.
- Photo mode on a short screen (a large INTERFACE SCALE, or a small window): once a photo was
  taken, the row of photos and the notice under TAKE PHOTO took so much of the panel that the
  STYLE tab showed only two rows of looks, GOLDEN HOUR, THERMAL and NIGHT SIGHT out of sight,
  and a band of NIGHT SIGHT's colours showed below them. The row of photos is lower, each photo
  in it the shape of a 16:9 picture and shown nearly whole, and the notice of the last one
  sits beside OPEN FOLDER, so all nine looks stay in sight. The looks keep to the panel's
  width beside its scroll bar instead of running under it.
- Supreme Commander: Forged Alliance's units that move play their animations as they do in
  Forged Alliance (converter version 25: UPDATE on the Mods page). The Soul Ripper, the Dragon
  Fly, the Skyhook and the UEF transports fold their legs and landing gear as they take off and
  put them down as they come in to land, and a landing broken off folds back from where it was;
  the Soul Ripper flew with its legs hanging. The Fatboy opens its bay and swings out its arms
  to build, its build spray leaving from them, and keeps them open while a unit waits on it, as
  it drives too; it built with its bay shut. The UEF engineers raise their arm to build and fold
  it away after, the Aeon engineers play their build animation, the mobile shields open as their
  shields come up and close as they go down, the Continental and the Aluminar open once built,
  and the Monkeylord and the Megalith crouch while they are built and stand up once done. Parts
  that spin on units that move, such as the ships' radars, turn as they do in Forged Alliance.
- Supreme Commander: Forged Alliance's shots leave their weapons as they do in Forged Alliance
  (converter version 25). The missiles of the Cybran Viper, the Aeon Evensong and the other
  launchers on tilted rails, the Ythisah, the Flapjack, the Spearhead and the Torrent, leave along
  their rails, where they climbed straight up out of the middle of the launcher, and the missile
  drawn on a rail disappears as it fires and comes back with the reload. Torpedoes and
  anti-aircraft missiles from tubes fixed to the hull leave the way the tube points before turning
  onto their target: the Monkeylord's and the Megalith's tubes, and the torpedo tubes along the
  warships' and submarines' sides, whose shots had left straight at the target, some of them
  through the hull. The strategic missile submarine's cruise missiles leave from its hatches, not
  the middle of its hull, a turret's second barrel and the racks slaved to it aim with it, and a
  barrel recoils once its shot has left, where shots left from partway down the recoiling barrel.
- Supreme Commander: Forged Alliance's factories that move build standing still, as they do in
  Forged Alliance (converter version 25). The Fatboy, the Atlantis, the Tempest, the CZAR and the
  carriers built as they went and let their units go on the move; sent off now, one leaves the
  unit on it unfinished and builds on once it stops, and the Fatboy builds nothing on the sea bed.
  The Salem walks at half speed on land, the Megalith goes a quarter faster on the sea bed and the
  Usha-Ah slows to three quarters of its speed in its sniper mode. The computer players stop such
  a factory to build, out of their army: a Fatboy towards the enemy's base but out of reach of the
  defences they have seen there, a carrier with their fleet.
- Shots and their flashes leave the muzzle where it is drawn. A unit walking, rocking on the
  swell or banking in a turn is drawn a little off where the game reckons it to be, and its shots
  started from the muzzle in the game's reckoning: up to 26 pixels from the gun on the screen on
  Forged Alliance's experimentals and gunships (the Galactic Colossus's beam started in front of
  its head, the Soul Ripper's shots beside its pods) and a few pixels on TA's Krogoth, gunships
  and ships. The flash, its sparks and light now sit on the gun as drawn and move with it, and
  the shot leaves the drawn muzzle and joins its way within a tenth to three tenths of a second.
- In the game's own reckoning aircraft banked out of their turns, while they are drawn banking
  into them: in a turn, the guns, bays and slots the game fires from and carries cargo on were
  tipped the other way from those drawn. They bank into their turns there too now.
- Rain and snow no longer fall through the void beyond the map's edges: the band they fall in is
  kept to the map on every camera, and the drops fade out past an edge, so a shower stays over the
  map it belongs to and the sea of clouds or space beyond it stays dry. Nor do embers rise there
  where a river of lava runs out over the map's edge. Behind the menus and in filmed scenes, where
  the land goes on past the map's edges, the weather goes on over that land too, and comes down on
  it as it lies: splashes and lightning had stood as high as the map's edge there, over or under
  the land.

## 1.1.4 — 2026-12-14

Mods can bring their own scenarios, soundtracks, mutator presets, strategic icons and
translations, and a map can set its own time of day and weather. On a Mac, clicks no longer wait
seconds or go missing, and advanced constructors on the economy duty replace extractors with moho
mines once the free metal in reach is taken. The mod makers' kit, ta-tools, comes with the game in
every package: it starts a mod that plays at once, has computer players fight a battle with it and
tells what went wrong, and packs it to publish. Saved games and replays no longer ask for mods that
give a battle nothing, such as translations or a menu theme. Players on 1.1.3 and 1.1.4 can play
together, and games saved with 1.1.3 can be resumed.

### Added
- A mod's units can choose their strategic icons. A unit's `IconType` (the Spring engine's key)
  names one of the shapes the game draws, or an icon type the mod defines in
  `gamedata/icontypes.tdf` with a `shape` and a `size` (a multiple of the unit's own icon). Four
  shapes are new: a cross, a chevron, an octagon and a bar. The battlefield and the companion
  screen's map draw them alike. Units without the key keep their icons. The mod check tells an
  `IconType` naming nothing there is, and icon types the game reads otherwise than written.
- A map can name its own time of day, weather and world in its OTA: `reborntime` (hours, or dawn,
  day, dusk, night or cycle), `rebornweather` (clear, showers or rain the whole battle) and
  `rebornworld` (the world it is drawn as, where that differs from its planet). The map's time is
  taken at the TIME OF DAY setting's TA's day; a player's own Dawn, Dusk, Night or Day and night
  wins. Scenarios' and staged scenes' own time and rain win over the map's. The map editor's MAP
  PROPERTIES set all three, and the mod check reads their values.
- Mods can translate the game's text: units' names and descriptions, weapons' names, features'
  descriptions, sides' names, campaigns' titles, missions' names, planets and briefings, and the
  mod's own name and description in the launcher. A mod's `lang/<code>.toml` gives them in the format of TA
  Reborn's own language files, keyed by their English, whatever data they come from: a mod may
  translate the original game's units too. They show at once in the language picked, and never
  reach a battle's state: the simulation, multiplayer, saved games and replays read the English.
  The mod check reads them (files that do not read, languages the game does not speak,
  placeholders lost, strings that match no text) and counts the strings each language
  translates, and `ta-tools i18n mod <folder>` writes a mod's template (docs/MODDING.md,
  "Translations").
- `ta-tools`, TA Reborn's tools for mod makers, comes with the game in every package: beside
  `ta-reborn.exe` on Windows (the setup and the portable ZIP), beside the game in the Linux archive
  and as `ta-reborn-tools` with the `.deb` and Arch packages, and inside the application on macOS
  (`TA Reborn.app/Contents/MacOS/ta-tools`). It used to be built from the source. It plays the
  copy of the game chosen in the launcher, and `ta-tools --help` lists the mod makers' commands
  first (docs/MODDING.md, "Checking a mod").
- `ta-tools mod new <folder>` makes a mod that plays at once: its `mod.toml`, a read-me, and an
  example unit of its own, the Sprinter, a fast laser kbot on the Arm Kbot Lab's second page, with
  its weapon, its button and its picture, each file commented. It uses the Peewee's model and
  script from the player's own copy of the game.
- `ta-tools mod pack <folder>` checks a mod as the launcher does, then packs it as
  `<id>-<version>.zip` with what an install keeps (no sources, no programs). It installs the ZIP
  in a scratch folder as the launcher does to prove it, and prints its size and SHA-256. It refuses
  a mod with errors against it unless given `--force`.
- `ta-tools soak` plays two computer players against each other with mods on, without a window
  and as fast as the computer goes. It tells who won, each side's income, army and the
  units it built, the units its menus offer that it never built, idle factories, shortages of
  metal and energy, and script faults; its exit code says whether the battle went wrong or crashed
  (docs/MODDING.md, "Testing in the game").
- Mods can bring scenarios, soundtracks and mutator presets (docs/MODDING.md).
  - A mod's `scenarios/*.toml` are listed on the Scenarios page under the mod's name while the
    mod is on. Each is known by the mod's id and its own (`<mod id>/<id>`), so it never takes the
    place of TA Reborn's, the player's or another mod's, and its results are kept apart.
  - A mod's soundtrack is a folder of `music/` with a list of its tracks by part
    (`music/<folder>/soundtrack.toml`), as the Forged Alliance import makes. SOUNDTRACK in the
    options offers the soundtracks beside TA's music: the second choice is named after the
    soundtrack where there is one, and is OTHERS where there are several. BY SIDE plays a
    soundtrack for the sides its list names, and one can play in TA's place. The jukebox lists
    each soundtrack under its name, Forged Alliance's under FORGED ALLIANCE.
  - A mod's `mutators/*.toml` are offered on the MUTATORS tab of a skirmish and of the multiplayer
    lobby, after TA Reborn's own presets, under the mod's name. They set the existing mutators.
  - The mod check reads them as the game does and names what the game would refuse or pass over,
    with the file and the line: unknown units, sides, maps and keys, tracks that are missing or
    not a kind of sound the game plays, and mutators of no name or with values the tab does not
    offer.
  - Their words translate as the game's data does: a mod's `lang/<code>.toml` gives a scenario's
    title, tagline, briefing and transmissions, a preset's name and description and a
    soundtrack's name in other languages, and `ta-tools i18n mod` writes them into its template.
  - A downloaded package of them installs whole, a mod of scenarios or presets alone included,
    and `ta-tools mod pack` packs them. They give a battle nothing a saved game or replay needs
    the mod for: the record carries a scenario's whole file and the mutators set.

### Changed
- A saved game or replay no longer needs a mod that gives a battle nothing: translations alone,
  a menu theme, particle effects. Opening one made with such a mod, without it, asks nothing,
  nor does opening one made without it with it on, in the game and in the launcher. When a
  record's mods are put back, such mods stay on, as map packs do, unless they depend on a mod
  that goes off.
- Lists sorted by names shown in the player's language (the Units page, the mods' library) put
  accented letters with their own: "Ä" among the A's.
- Advanced constructors on the economy duty bring the base's mines up to date: once the free
  metal in their reach is taken and the metal income reaches 12 a second, they replace our
  extractors with better ones (moho mines), the nearest first and two at a time. Each old
  extractor is reclaimed for its metal, never blown up, and only where the better one has room to
  stand once it is gone, so no deposit is left bare. Each replacement is told in the events, with
  a link to its place. Until the income is there, an advanced constructor with nothing else to do
  says what it waits for.

### Fixed
- On a Mac, clicks in the game's menus and battles no longer wait one to three seconds, or go
  missing when the pointer moves on: the game now leaves macOS a moment after each frame to
  bring it the mouse and the keys (issue #154; the issue's reporter found and tried the change).

## 1.1.3 — 2026-12-11

Computer players put up anti-nuclear cover as soon as they hear a launch and keep a skirmish's
ceasefire (no rush) to its end, and in a ceasefire nobody's units fire of their own accord. On a
Wayland desktop on Linux the battlefield no longer looks far too dark. Forged Alliance's tactical
missiles fly their high arc, its projectiles look as they do in Forged Alliance, its Commanders
warp in with its own sound, and walkers with round feet leave round prints: the launcher offers to
UPDATE the Supreme Commander factions. Multiplayer needs every player on 1.1.3. Games saved with
1.1.2 can't be resumed; replays recorded with it still play, but may turn out differently.

### Fixed
- On a Wayland desktop on Linux the battlefield could look far too dark while the interface
  looked right (reported on KDE Plasma with NVIDIA's driver). The game took the first plain colour
  format the driver offered for its window. When that one had no sRGB counterpart (a 10-bit or
  16-bit format), the battlefield's colours went to the screen without their sRGB encoding. It now
  takes a format that has one, as the Windows and X11 drivers offer first, and its log names the
  formats offered.
- Computer players keep a skirmish's ceasefire (no rush). Their attack waves used to set out 45
  seconds before it ended and, on a smaller map, came in with time still on the clock. Now the
  waves gather at their rally point in those last seconds and go in as the ceasefire ends. Until
  then they send no air strikes, missiles, fleets or landings, and don't chase the enemy's scouts
  about their base.
- In a ceasefire, nobody's units fire on an enemy of their own accord any more, which fits the
  "weapons free!" at its end. Scouts and towers used to fire away at each other to no harm, which
  looked like an attack. An order to attack still fires, to no harm.
- Computer players put up anti-nuclear cover as soon as they know of the enemy's missiles: on
  seeing the enemy's silo, as before, or on hearing a launch, which every player is told of,
  whatever the difficulty and economy. Cover is then their advanced constructors' first job.
  Computer allies that never found the enemy's silo used to build none and went on being nuked,
  and those that had found it put cover up behind anti-aircraft and an experimental (from a
  player's report).
- Forged Alliance's tactical missiles that their launchers don't store, the Flapjack's, Viper's,
  Serpentine's, Ythisah's and Spearhead's and the cruisers' and submarines', leave their launchers
  upright and fly in a high arc down onto their targets, as in Forged Alliance. They used to leave
  level, along the line to the target, and skim the ground. A mod can give any guided missile such
  an arc with `trajectoryheight` (docs/MODDING.md).
- Forged Alliance's projectiles are drawn with the mesh and paint their blueprints name, as Forged
  Alliance draws them. The Flapjack's missile was a larger mesh left beside it, twice as long, and
  dark. 53 weapons that had TA's missile, torpedo or nuke now have their own, among them the
  Spearhead's missiles, the Aeon and Cybran tactical missile launchers', the Seraphim strategic
  missile launcher's and the missile submarines' nukes, the Monkeylord's anti-air missiles and most
  torpedoes.
- Forged Alliance's Commanders warp in with Forged Alliance's own warp-in sound. They used to say
  TA's commander's lines as the battle began. A mod's unit can sound as it comes onto the
  battlefield with the new sound key `arrive` (docs/MODDING.md).
- Walkers with round feet leave round footprints. The Galactic Colossus and Forged Alliance's other
  walkers that stand on discs left rectangular prints. TA's walkers keep their boots' prints.
- The launcher offers to UPDATE the Supreme Commander factions for all of these.

## 1.1.2 — 2026-12-07

Fixes from players' reports: units told to stop roll to a halt, unguided rockets come down where
their target stood, TA's `+showranges` works, the minimap takes left-button orders in TA's original
interface, gunships strafe, and air repair pads show their spray. A computer player in a skirmish
can be given a bonus, for a harder fight than Hard. In TA: Escalation the hard computer players
build up faster, the Olympus says why it holds its fire and gets its manual-fire button, and the
Forge, the Gargant and the heavy fusion reactor no longer flicker. Multiplayer needs every player
on 1.1.2. Games saved with 1.1.1 can't be resumed; replays recorded with it still play, but may
turn out differently.

### Added
- TA's `+showranges`: typed in the chat, it makes holding Shift show every range of the selected
  units and of the unit under the pointer, on the battlefield and the minimap, with either
  interface: each weapon's reach, captioned with the weapon's name, a nuclear missile's however far
  it goes; how far a constructor builds; sight, radar, sonar and jamming; a missile defence's cover;
  and round the pointer, the blast a shot of the selection's weapons would make there (a nuke's, an
  artillery shell's). As in TA it is a command, not a cheat, so multiplayer takes it too. It stays
  on until the game is closed; `+showranges` again turns it off. `+help` and the controls reference
  (F1) list it.
- A bonus for computer players, for a harder fight than Hard gives (as Forged Alliance's AIx):
  under each computer player's difficulty and persona on the skirmish page, and in a multiplayer
  lobby's computer seats, BONUS chooses OFF (the default), +25%, +50% or +100%. With one, that
  computer player makes so much more metal and energy, from its buildings and from the features
  it reclaims, and its builders and factories build so much faster, at the same prices; its
  storage and its units' health, speed and weapons are unchanged. The launcher's QUICK BATTLE ▾
  gives its opponents one (kept for each commander), and REMATCH keeps each computer player's.
  It is never hidden: the result screen and the battle's statistics say which computer players
  had one, they are named with it in the battle and on the result's players page ("AI (Hard
  +50%)"), and the list of saved games and replays says it too. Campaign missions, scenarios and
  Conquest have none.
- A weapon whose shot costs more energy (or metal) than its side can store says so, in red, on the
  selected unit's card and on the unit information page (F1): a shot is paid for whole from
  storage as it goes, as in TA, so such a weapon never fires. TA: Escalation's Olympus needs
  750,000 energy in storage for each shot of its cannon and stores none itself (a Forge stores
  125,000). A loaded weapon with a target that is waiting for its store to fill says how far it
  has come.

### Fixed
- A unit told to stop slows down at its brake rate and rolls to a halt along the way it faces, as
  in TA, instead of stopping dead: tanks, kbots, amphibians, hovercraft, ships and submarines
  alike, the fast tanks, which brake little, rolling on a good way (a Flash about 100 px). Units
  halting to fight, build or load roll to a halt the same way. Aircraft already slowed down so.
- The Merl's and the Diplomat's rockets, and the other rockets launched straight up (the Wombat's,
  the Nixer's, the Dominator's, the Ranger's and the Missile Frigate's), come down where their
  target stood when they were launched, as in TA, whose manual calls the Merl's and the Diplomat's
  unguided and effective only against buildings and units standing still. They followed their
  target wherever it went: a Diplomat and a Merl hit a Stumpy driving across their line of fire
  with 19 of their 20 rockets, and now with none, while they still hit it standing. Missiles whose
  weapon tracks its target (anti-air missiles, torpedoes, the Krogoth's rockets) still follow it;
  the others, fired at an aircraft, fly to where it was in the air.
  A computer player's units hit and miss exactly as a player's do, shot for shot: shells and these
  rockets miss a target that has moved on by the time they come down, whoever fires them.
- A building a constructor had just laid out could vanish before its first work went in, its
  constructor still at it (stepping off the site to come back to it, or turning its arm to it),
  and the constructor then went on as if it were built: a Commander building a block of solar
  collectors could leave one of them out. A frame a constructor has in hand no longer un-builds.
- With GIVE ORDERS WITH set to LEFT BUTTON (TA's original interface), the left button gives orders
  on the minimap, as it does on the battlefield and as TA's manual has it: a left click on an
  enemy's mark attacks it, anywhere else the selection moves there, and an order waiting for its
  target (Attack, Patrol...) takes it there. The right button looks: a click takes the view there
  and holding it scrolls. With nothing of yours selected the left button still looks. The
  companion screen's map takes its clicks the same way (a left click sends, a right click looks;
  its drags are unchanged), and its legend says so. With RIGHT BUTTON nothing changes. The
  controls reference (F1) has the minimap's buttons as you have them set.
- Gunships (the Brawler, the Rapier, and mods' aircraft that hover to attack) strafe round what
  they fire on, as TA's do, instead of hanging still in the air and only turning (issue #185).
  They slide from point to point of a circle round their target, a little inside where an attack
  order brings them in, now on round one way and now back the other, their noses kept on it so
  that their guns keep firing. They strafe on an attack order, when they stop to fight on a patrol
  or an attack-move, when guarding (back at their ward's side when they stray, still firing), and
  when firing at will with nothing to do; told to hold their position, they hover where they are,
  as before. A gunship also comes in no farther out than it can see its target, so that one whose
  weapons reach past its sight (the Rapier: rockets reaching 450 px, eyes 350) doesn't lose sight
  of it.
- Air Repair Pads show their nanolathe spray while they mend an aircraft on their deck (issue
  #189), from the two beams TA's pad scripts name for it, by turns; the spray stops once the
  aircraft is mended or the pad is switched off.
- TA: Escalation's computer players build up their economy and their army as its units allow,
  from a player's report that its hard computer players scaled up too slowly to be a challenge.
  They took its floating wind generator, which needs water, for a land plant: with no site for it
  on dry land, the Commander's opening put up no power. Now the next best plant goes up where the
  best finds no room, and likewise the next advanced or tier 3 factory. A factory on dry land no
  longer makes the floating amphibians (the Croc, the Seal, the Gimp) that could never leave its
  yard, which had kept Core's advanced kbot lab waiting for good on river maps. Once an advanced
  factory stands, the factories they add as their income grows are advanced ones (they had stood
  up to nine basic factories beside one or two advanced labs by forty minutes); builders help the
  higher tier's factories first; metal makers are chosen by the energy they take from the store;
  and a tier 3 lab's own army is no longer taken for experimentals, which come two at a time.
  Over thirty forty-minute battles on five maps, the hard computer players field a third more
  army by cost and twice the tier 2 units. Base TA's and the Supreme Commander factions' computer
  players play much as before.
- Units that can D-gun but carry no weapon fired only on command get the manual-fire button, and
  it fires their third weapon, as TA's D-gun button does: TA: Escalation gives it to 51 such units
  (the Olympus's Crush of Death, its destroyers' depth charges), Total Mayhem to 37. The unit
  closes to that weapon's reach and fires its whole burst at what was clicked, even a target the
  weapon would leave alone by itself, and the order is done.
- Faces lying in one plane, one over another, no longer flicker as the camera moves: the later in
  the model's order shows steadily over the earlier, as in TA's still picture, and the faces TA
  Reborn adds to models (halves made whole, backs, caps) give way to the model's own. TA:
  Escalation's Forge showed a black checkerboard crawling over its glowing dome (it has the dome
  twice, plain and lit), its Upgrade Center dark patches over its glowing panels, and the energy
  cell at the back of its Gargant flickered against the back given to the panel round it; 129 of
  the 608 models of TA and its expansions have such faces too. (The ringed pads round TA:
  Escalation's B.F.G. and Upgrade Center now show the ground in their rings, as the models do
  without TA Reborn's caps, rather than a dark lid.)
- A pit with a flange round its mouth is no longer closed with a cap across the flange: the cap's
  back covered the pit and fought the flange. TA: Escalation's heavy fusion reactor showed a dark,
  flickering lid over its glowing core and its underwater combined storage a dark disc over the
  middle of its top, and the Stunner (TA: Escalation's Repulsor) a lid in its open silo.

## 1.1.1 — 2026-12-02

A patch for TA: Escalation, from a player's report: its missile trucks fire at the pace their
scripts set, not every few ticks; its range circles no longer shoot down nukes; and the computer
players climb its tiers without running out of power. Multiplayer needs every player on 1.1.1.
Games saved with 1.1.0 can't be resumed; replays recorded with it still play, but may turn out
differently.

### Fixed
- A weapon fires again only once its unit's script has aimed it anew after its last burst, as in
  TA, so a script that times its weapon's reload (holding its aim back until it has reloaded) is
  heeded. TA: Escalation's missile trucks, the Samson and the Slasher, whose missiles reload in an
  eighth of a second and whose scripts hold them to two seconds, fired them every few ticks; other
  mods' units timed the same way fired too fast as well.
- A burst's shots keep their pace (`burstrate`) however short the weapon's reload: with its reload
  done before its burst was, the rest of the burst went out a tick apart.
- TA: Escalation's range circles no longer shoot down nukes. The mod draws the reach of its towers,
  artillery, silos and spies with weapons named Range Ring (`interceptor=1` with no `stockpile`),
  which TA Reborn took for anti-nukes firing at every missile coming down in their circle: a silo's
  covers the whole map, and could take a nuke from the anti-nuke meant to stop it, letting it
  through. An interceptor of TA's class alone now fires from its stock, as TA's anti-nukes do. The
  computer players count those towers (Guardians, Punishers, Annihilators, Big Berthas...) as the
  defences they are, not as anti-nukes; the no-nukes mutator keeps them; and a ring is no weapon on
  the unit information page, in a unit's figures or in a cockpit. A selected unit carrying one shows
  its weapons' reach, as the mod has it, not a missile defence's.
- Computer players climb TA: Escalation's tiers without running out of power. The factory of the
  tier past the advanced (its tier 3 labs: some 17,000 metal and 434,000 energy), a big power plant
  (its advanced fusion: 600,000 energy) and a project (a silo, a launcher, a long-range gun, a heavy
  defence, an experimental) now wait until their income pays for their energy as well as their
  metal within a few minutes, and the power they keep up follows what their army costs in energy
  (TA: Escalation's tier 2 units, 18 energy to the metal; TA's, 6 to 8). One had put up a tier 3
  lab at fourteen minutes on 560 energy a second, then sat out the next ten with its energy store
  empty and 1,800 metal unspent. In forty-minute battles on Red River, Painted Desert and Yerrot
  Mountains, the side that ran out of power now fields two to fourteen times the tier 2 units it
  did. Base TA's computer players are all but unchanged, and the Supreme Commander factions climb
  their tiers when they did.

## 1.1.0 — 2026-12-01

Supreme Commander: Forged Alliance is offered to every player, imported from your own copy in one
go: its maps, its four factions sounding and looking as they do in their own game, with their
shields, logistics and abilities, its soundtrack and its menus' look. Riding in one of your units,
you can take control of it and drive it where you look, its guns on your sight. The launcher gets
you back into a battle after a crash, rematches your last skirmish, sets up a quick battle against
the opponents you choose, tunes the graphics to your computer, and keeps mod sets and the version a
mod's update replaced. The companion screen is made anew: a map that reads at a glance and takes
orders, a page that fits any screen, a caster's console for replays, and with one display its page
over the battle. On a Mac the mouse and keyboard answer at once.

### Added
- OPTIMISE FOR THIS PC at the top of the launcher's Settings, GRAPHICS: what the latest benchmark
  of this computer recommends, each setting it would change, before and after, APPLY and UNDO; a
  QUICK RUN where there is none of this graphics card and version, or the last is another's. The
  first start's card leads there.
- The Benchmark page has STOP while a run is under way: it closes the game the run started, no
  report kept.
- QUICK BATTLE on the launcher's Maps page is a battle of your own: you play your commander's
  side, against as many computer players as you ask for with the ▾ beside it (allied against
  you, as many as the map has room for) at the difficulty you ask for, both kept for each
  commander, everyone starting where chance puts them, a new battle each time. The ▾'s SURPRISE
  ME starts one on one of your favourite maps, chosen at random (any map for battles while you
  have none).
- The maps you star in the launcher come first in the game's skirmish and multiplayer map lists,
  under YOUR FAVOURITES.
- Your own maps, made in the map editor, can be removed from the Maps page (to the Recycle Bin,
  after asking), as imported map packs can.
- IMPORT MAPS… and IMPORT SKIN… take several files at once, and several skins dropped on the
  launcher are all imported, each in turn. The maps imported are named, and the first is chosen
  in the library; a skin imported or saved can be put on your units or the enemy's from what
  says it is done (USE FOR YOUR UNITS, USE FOR ENEMIES), and choosing one says which skin and
  which army.
- [MODDING.md](docs/MODDING.md) has an index of TA Reborn's own keys that came with the Supreme
  Commander factions ("TA Reborn's own keys, at a glance"): the sounds, the weapons' looks and
  effects, the abilities, the shields and the logistics, each key with what gives it and its
  section.
- Supreme Commander: Forged Alliance's factions sound as they do in their game: their guns, beams
  and missiles, the blasts their shots end in, their deaths and wrecks crashing, their engines on
  the move, their builders and buildings at work, their selection, and the announcer telling you
  your commander is under attack or a nuclear launch is detected, all made from your own copy's
  sound banks when the factions are made (63 MB more, a few seconds). Factions made before say
  UPDATE on the Mods page ([SUPCOM_UNITS.md](docs/SUPCOM_UNITS.md), "Sounds").
- Sounds for mods ([MODDING.md](docs/MODDING.md), "Sounds"): sound add-ons
  (`gamedata/sound_<name>.tdf`) laid over TA's sound table rather than replacing it; sound sets
  (variants with weights, a level and pitch picked within ranges, a priority, how far each is
  heard, how many play at once, no repeats) wherever a sound's name goes; a unit's own death,
  crash, sink and collapse sounds, its moves (setting off, stopping, an engine loop following its
  speed), take-off and landing, the loops of its building, reclaiming and capturing, its building
  at work, opening and closing, and its shield's; a category taking the rest from another's
  (`base`); a weapon's loop for beams and gatlings, its sound under the water; a script's sounds
  (`play-sound`); a side's announcer; FLAC sounds, and Ogg sounds kept mono so they pan. Sounds
  keep nobody out of a multiplayer battle.
- Mods can give their weapons a look of their own: a muzzle flash and a trail from a GAF
  (`firegaf`, `trailgaf`), a shot's true colours and width (`rgbcolor`, `rgbcolor2`, `thickness`,
  as Spring names them), and particle effects of their own where a shot leaves, along its flight
  and where it hits (`fireeffect`, `traileffect`, `hiteffect`, `waterhiteffect`), written in a new
  folder of TA Reborn's, `effects/*.tdf`: each effect a few bursts of sparks, embers, glows, flames,
  smoke, dust, grit, spray, fireballs or rings on the ground, with their counts, sizes, lives,
  speeds, directions and colours, a colour to turn to as they age among them. A unit's script plays
  effects of its own with `emit-sfx 1024 + n` (`SfxEffects`), and a building can draw a beam to the
  buildings its adjacency helps (`AdjacencyBeamColor`). TA's own `smokedelay` and `endsmoke` are
  played now, and missiles, torpedoes and bombs are drawn in their owner's colour, their paint read
  as the battle starts. None of it changes how a battle plays: players with other effects play
  together. The mod check reads the effects as the game does ([MODDING.md](docs/MODDING.md)).
- The Supreme Commander factions' weapons look as they do in Forged Alliance, made from your own
  copy of the game with the factions (converter version 18: UPDATE on the Mods page): each weapon's
  muzzle flash, its shot's trail and impacts made from the game's own emitters, its shots and beams
  in their own colours and widths (the UEF's shells, the Cybran's red lasers and microwave beams,
  the Aeon's green and white, the Seraphim's yellow and violet), its missiles, torpedoes and bombs
  drawn with their own models, and the structures' adjacency beams between them
  ([SUPCOM_UNITS.md](docs/SUPCOM_UNITS.md#weapons-effects)).
- Taking control of a unit: riding along in one of your own ground units, hovercraft or ships (the
  perspective key, Q), press E to drive it yourself. It goes where you look: W ahead, A and D to
  either side and S back, still facing what you look at (astern at half speed), the unit coming
  round that way at its own turning speed; walkers (kbots, the Commanders, the Krogoth) turn to face
  where you look standing too, as a person does. The mouse turns the view as far as you move it and
  aims the guns, which come round to the sight at their own turning speed, a ring showing where a
  turret points meanwhile; a click fires them as soon as they come on. With the sight on an enemy
  you can see, the guns lift for its range and height as they would for an order to attack it. A
  tree, a post or a corner met square on is slipped round rather than stopping the unit dead. Its
  orders wait meanwhile, and E again, or leaving, lets it go back to them. Riding along is as it
  was: the unit goes on with its orders until you take control. Options, CONTROLS, RIDING IN A UNIT
  has the look's sensitivity, an inverted look, and tank controls for those who like them (W and S
  along the hull, A and D turn it). Multiplayer and replays need everyone on this build.
- A Minimalist First-Person View (Options, INTERFACE): riding in a unit, only a sight with its
  range, a wireframe of the unit with its turret turning, its health in a bar along the top and a
  radar at the bottom, without the cockpit round them.
- Riding in a unit with a controller: the right stick looks round (and aims, in control), the left
  stick looks round too or, in control, moves the unit where you look, as gently as it is pushed; Y
  takes control and lets go, X looks from behind,
  LB is the night sight, RB or A fires, the triggers magnify the sight and Start leaves. While a
  controller is in use the view's hints show its buttons, and they come up again when one is taken
  up. The pause and speed keys work in a unit too, said on its glass.
- Supreme Commander: Forged Alliance's soundtrack, made from your own copy of the game: the
  Supreme Commander dialog (SUPREME COMMANDER… on the launcher's Maps and Mods pages) has a MUSIC
  tab, whose IMPORT MUSIC makes the game's menu theme, building and battle themes, the campaign's
  briefings and the films' music into lossless tracks of TA Reborn's own (on GOG's Gold Edition 21
  tracks, 44 minutes, 226 MB, made in seconds), in a mod turned on once made, and played: Options,
  SOUND: SOUNDTRACK goes from TA to FORGED ALLIANCE as the mod is turned on, and back as it is
  turned off. SOUNDTRACK chooses whose music plays: Total Annihilation's, Forged Alliance's (its
  building themes while a battle is at peace, its battle themes in battle, its menu theme and
  briefings in the menus), both together, or by side (Forged Alliance's while you command one of
  its factions); TA's victory and defeat stay. The jukebox lists the tracks under SUPREME
  COMMANDER. Nothing of it is shipped, and online the other players need not have it
  ([SUPCOM_MUSIC.md](docs/SUPCOM_MUSIC.md)).
- The game's menus in Supreme Commander: Forged Alliance's look: the Supreme Commander dialog's
  MENUS tab makes, from your own copy of the game, its interface's colours, its menus' pictures,
  its panels' border art, its interface sounds and its menu music into a mod, turned on once made.
  Options, INTERFACE: MENU THEME goes to FORGED ALLIANCE as the mod is turned on (an import's too),
  and back to TA REBORN as it is turned off. It dresses the menus in Forged Alliance's pale cyan
  lettering and slate panels, its pictures behind the menus one after another in place of the
  film, its frames round the panels, its clicks, and its menu theme as the menus' music. The menus
  keep their layout. The loading screens take its colours, with the picture the menus showed
  behind them, and so does the battle with the modern HUD: its HUD, its battle menu, Options and
  pages and its result page in Forged Alliance's colours and frames (the classic interface stays
  TA's own) ([SUPCOM_MENUS.md](docs/SUPCOM_MENUS.md)).
- The Supreme Commander imports' mods have banners in the Mods library in place of a plate with
  their names, each made from your own copy of the game as the mod is: the map pack's pictures of
  its maps as cards in a row, the factions' hall with the emblems of the factions you made, the
  menu theme's loudest moments as a row of bars over one of the game's paintings, and the game's
  logo and a panel of its menus over their space. Mods imported before get theirs when the
  launcher starts, without being made again ([SUPCOM_MAPS.md](docs/SUPCOM_MAPS.md), "Banners").
- The Supreme Commander import in one go: with nothing of the game imported yet, SUPREME
  COMMANDER… opens a wizard rather than the tabs. It shows the copy of the game found (or what is
  needed without one), then the four parts, ticked (the factions, the soundtrack, the menus' look
  and the game's skirmish maps), each with what it takes on the disk and about how long, and the
  total; IMPORT makes them one after another in one view, each part's progress, then what each
  came to, and PLAY A SKIRMISH. STOP ends it once the part in hand is made (the maps once the map
  in hand is), and it goes on with the dialog closed, the launcher's footer showing it. The Mods
  page offers it once where Forged Alliance is installed and nothing of it imported yet (NOT NOW
  puts the offer away). After a first import the dialog opens at its tabs as before, which offer
  the parts not imported yet in one go (IMPORT IN ONE GO…). And when a later TA Reborn makes the
  imports better, one UPDATE ALL, on the Mods page and in the dialog, makes again everything an
  older one made: the maps it made, the factions the mod holds, the music and the menus' look
  ([SUPCOM_MAPS.md](docs/SUPCOM_MAPS.md), "The wizard, and UPDATE ALL"). Parts still waiting their
  turn when the launcher closes (or updates itself) are offered again on the Mods page at its next
  start.
- The Supreme Commander factions show their own emblems in the classic interface, at the top left
  and in the unit bar, in each player's colour as Arm's and Core's are, in place of TA's plain
  square (UPDATE… on the Mods page makes the factions again). A mod's own side can name its emblem
  in its side data the same way ([MODDING.md](docs/MODDING.md), "Sides of a mod's own").
- The Supreme Commander import, from a review of it all:
  - With the menus' Forged Alliance look, the menus' film no longer plays on, heard, behind its
    pictures; its menu music comes first in the menus' music rather than one track over and over,
    the briefings' and the soundtrack's own after it, and the jukebox names it; lists fade into
    its panels at their ends rather than ending in a light band; and its letterboxed picture of
    the colossus is left out (UPDATE… on the Mods page makes the menus again).
  - On the Mods page an import's card shows its kind on its banner (MAPS, FACTIONS, MUSIC, MENUS),
    as its name is cut short there; the factions' page names the factions the mod holds, and no
    longer says four whatever it holds; MOD INFO calls the files its checks read FILES CHECKED (a
    music mod's tracks are none of them).
  - In the Supreme Commander dialog, a mod turned off says so and has TURN ON; one made by an older
    TA Reborn says how to update it; sizes under a gigabyte are in MB; once the map pack holds maps,
    the others are no longer chosen for you (about twenty minutes of work); the words send you to
    Settings, Sound or Interface, which the launcher has too.
  - The engineering stations of the factions are the T2 Kennel and the T3 Kennel, not "T2 The
    Kennel" (UPDATE… makes the factions again).
  - Settings, SOUND: YOUR MUSIC plays with the game's soundtrack or in its place, whichever it is,
    and the jukebox's PLAYS row says THE GAME'S rather than TA'S MUSIC.
  - The mod check no longer notes a building that upgrades itself in place (Forged Alliance's
    extractors and radars) for a missing nano-lathe in its script.
- New abilities for mods, and for the Supreme Commander factions (made again with UPDATE…):
  - Minimum ranges: a weapon may fire no nearer than its `minrange`; told to attack something too
    near, its unit backs off before it fires. The factions' artillery, missiles and long guns
    keep Forged Alliance's.
  - Weapon toggles: a unit may switch to another set of weapons and back with a button of its own
    (Alt+T), in both interfaces: the Seraphim sniper bot's long gun, the Cybran Sky Slammer's and
    Siren's ground guns. The computer players switch them too.
  - Stealth fields hide your units round them from enemy radar and sonar: the factions' stealth
    field generators, the Deceiver, the Mermaid. Jammers now work too, at their upkeep, and
    enhancements can give jamming: the UEF support commander's Radar Jammer. (Forged Alliance's
    jammers scatter false blips; TA Reborn's hide what is near them, as TA's do.)
  - Remote viewing: the Aeon's Eye of Rhianne sees round any place you point it at (REMOTE VIEW,
    Alt+V, with its own pointer), for as long as it pays its energy.
  - Stuns beside damage: the Cybran Medusa's shells, the Shimmer's bombs, the Dragon Fly's EMP
    cannon, the Cybran nukes, the Cybran support commander's EMP Burst and the Aeon commander's
    Chrono Dampener stun what they hit; a stunned unit cannot move, fire or build for a while, and
    shows it as a paralysed one.
  - Regeneration auras mend your units round a unit: the Seraphim commander's Restoration Field
    and Rapid Restoration Field.
  - Enhancements that make metal and energy: the commanders' Resource Allocation Systems.
  - The mod check tells a minimum range past a weapon's range, a stun's parts without its time,
    half an aura and a toggle naming a weapon nobody defines, and lists what a mod uses of these.
  Multiplayer and replays need everyone on this build.
- Shields, for mods and for the Supreme Commander factions (made again with UPDATE…):
  - A bubble is a dome round its unit that stops the enemy's shells, missiles and lasers coming
    into it from outside: they burst on it, and what stands under it is spared. Your own side's
    shots go out through it, and an enemy that gets under it fires freely. It has hit points of
    its own and regains them; run out, it collapses, and comes back whole after a while.
    Overlapping domes each take what of a blast reaches them. Strategic missiles go through, as
    Forged Alliance's nukes do, and torpedoes pass under.
  - A personal shield takes the damage its unit takes before its health does.
  - A shield costs energy while it is switched on: switched off, or short of energy, it is down,
    and comes back up a few seconds after.
  - The factions' shield generators, the mobile shield generators, the Bulwark, the Continental,
    the Fatboy, the Obsidian, the Titan and the Harbinger have theirs, and the commanders' and
    support commanders' shield enhancements (personal shields, and the UEF's Shield Generator
    Field) are offered.
  - Domes are drawn faint in their owner's colour, rippling where they are hit and flashing as
    they collapse and come back; personal shields as a thin shell. The unit card shows a shield's
    hit points under the health (and why it is down), the classic interface a bar under the health
    bar, and the information page (F1) its figures.
  - The computer players put shield generators up by their factories and defences, take a
    commander's shield enhancement when rich, count a dome in what guards a place, keep their
    tactical missiles off what a dome covers, and turn their long-range guns elsewhere first.
  - The mod check tells shield keys without `ShieldHealth`, and lists what a mod uses of shields.
- Logistics for mods, and for the Supreme Commander factions (made again with UPDATE…):
  - Air transports with several slots: an aircraft naming its slots (`TransportSlots`, each a piece
    of its model, small, medium or large) carries a unit in each, hanging under it where you see
    it; each load order takes the next free slot, and an unload order sets them all down at once,
    spread out round the place. A larger unit (`TransportClass`) takes a larger slot, which covers
    the smaller ones round it. The factions' transports carry what Forged Alliance's do (six small
    units, two medium or one large on the small ones), and the computer players load them full. TA's
    Atlas, and every transport naming no slots, carries one unit as before.
  - Teleporting: a unit that can (`CanTeleport`, or an enhancement) stands, pays its charge as
    construction is paid (`TeleportEnergy`, `TeleportTime`), then lands on the nearest ground it
    can stand on there, with a flash at both ends; Stop calls it off. TELEPORT in both interfaces
    (Alt+P), with TA's teleport pointer. The factions' commanders' Personal Teleporter is played, at
    Forged Alliance's charge.
  - Drones (`[DRONES]`): units a unit keeps by it, made with it (or with an enhancement), guarding
    and helping it within a leash, made again at their price after a loss, dying and changing sides
    with it. The UEF Kennels' engineering drones and the UEF commanders' and support commander's
    pods are made and fly.
  - Factories that move (`MobileFactory`, `BuildPiece`): a unit with a factory's menu and queue,
    building each unit on itself as it goes, then setting it down beside it or launching it. The
    Fatboy, the carriers, the Atlantis, the Tempest and the CZAR are such factories (the carriers
    and the other air staging platforms among them repair aircraft too), and the computer players
    make units with them.
  - The mod check tells slots on a unit that does not fly, a teleport's charge without
    `CanTeleport`, drones that are none or of a unit nobody defines, a factory that moves standing
    or without build power, and pieces these keys name that the model has not.
  Multiplayer and replays need everyone on this build.
- Ways back in after the game crashes or does not start, on the Play page: CONTINUE FROM AUTOSAVE
  (the autosave that game wrote), WATCH TO THE CRASH (the replay the game kept as it crashed),
  TRY WITHOUT MODS, SAFE GRAPHICS (in a window, at the Low level, without ray tracing and with
  vsync) and, on Windows, the other graphics API (TRY DIRECT3D 12 or TRY VULKAN), each for that
  start alone: your settings and mods stay as they are. The card shows the game's own last error,
  and a crash's game log is kept beside its report, so that trying again does not write over it.
- YOUR BATTLES gets you back into what you were fighting: REMATCH starts the skirmish you last set
  up straight into battle, NEXT MISSION opens the briefing of your campaign's next mission, and
  ALL SAVES AND REPLAYS opens the game's own list of them.
- Settings, LAUNCHER: SKIP THE INTRO, for PLAY to go straight to the game's menus.
- The launcher's footer says, beside F1, what the control with the keyboard's focus is for, and
  first why it is off when it is, while the keys or a controller work the launcher (the mouse
  keeps its hints under the pointer). Buttons that are off take the focus too, so that Tab and
  the d-pad stop on them.
- On a Steam Deck in Game Mode the launcher brings up Steam's on-screen keyboard as a text field
  takes the focus (CREATE PROFILE's name, a search), and puts it away after; the footer says
  Steam+X brings it up.
- The launcher's Settings search, and Ctrl+F (a controller's Y) on its pages with no search of
  their own, find its pages, and its mods, maps and skins by name, as well as its settings:
  "benchmark" leads to the Benchmark page, "skin" to the Skins page, a map's name to the map.
- The Profile page's MATCH HISTORY has WATCH on a battle whose replay is still in the profile's
  folder, and so has the game's commander dossier.
- Mod sets: a load order saved by a name (LOAD ORDER, SAVE AS SET…) and chosen again in one go,
  on the load order or from the Play page's banner, the mods not in it turned off and UNDO in the
  notice. A battle opened with USE ITS MODS offers to keep its mods as a set.
- Rolling a mod back: an update installed by the launcher keeps the version it replaced (one, until
  the mod's next update or its removal), and the mod's details and the "updated" notice offer ROLL
  BACK TO it, asked first.
- A newer release of a catalogue mod than the one tested here (TotalM1140.zip, from the mod's site)
  installs as that mod, from "Have the file?" or dropped on the window, asked first as its update
  (or installed as a mod of its own instead); its version is its package's own, or unknown, so no
  update waits over it.
- A file dropped on the launcher goes where what it holds belongs, whatever the page: a map
  archive's maps are imported as a map pack, a mod's archive installed as a mod, a skin pack added
  to the skins.
- The Mods library says when ModDB cannot be reached before GET is pressed, with TRY AGAIN, and
  GET and UPDATE wait for it.
- A mod's download left in a mods folder (a .zip, .7z or .rar, which the game cannot read) is said
  in the Mods page's PROBLEMS, and MOD FOLDERS… lists it with INSTALL.
- The Mods library's list has each installed mod's switch in its row, and screen readers are told
  whether a mod is on.
- The companion screen's map marks each unit as the strategic icons do (the Commander a star,
  constructors and factories hollow, defences hexagons, aircraft triangles, ships diamonds), sized
  by cost, in its owner's colour inside a dark rim. Your Commander wears a ring of its health, idle
  constructors and factories pulse, fights in sight glow (a click on one looks at it), and where
  your units were last attacked stays marked for a minute. Pointing at a mark says what it is,
  whose, its health and, yours or an ally's, what it is doing; a radar contact is only that.
- The companion screen's map zooms with the wheel, on the pointer, and moves with the middle
  button; zoomed in, what it shows is drawn sharp. WHOLE MAP under it, or a double-click, goes
  back to the whole map.
- Orders from the companion screen's map: a drag boxes your units in, a drag with the right button
  lines the selection up along it, the selection's orders show as routes, and the strip under the
  map arms MOVE, ATTACK, FIGHT, PATROL or GUARD for its next click (and has STOP). Watching, the
  map only looks.
- The companion screen's map shows what you know: the map's trees and rocks, metal deposits and
  wrecks where you have explored, the enemy's buildings where you last saw them, and the reach of
  your radar and sonar outlined; switches under it lay the METAL and SIGHT layers over it, and
  RANGES, what your defences and sensors reach. A legend under the map says what its marks and
  shades are, and what can be done on it while the pointer is there.
- Watching a replay or spectating, the companion screen is a caster's console, so the battle
  window can be streamed clean: a replay's time and end over its timeline with its big moments
  marked, its transport and speed (LIVE when spectating); SEE ALL, FOLLOW the action and the CAST
  view. Under it a card for every player, and tabs: PRODUCTION (what every player's factories
  build), MOMENTS (a replay's big moments, SEEK jumping to one) and ACTION (the fights now and
  the notable kills, LOOK). A click on a player's card sees through their eyes; again, everything.
- COMPANION DISPLAY in Options, INTERFACE: the display the companion screen fills, kept by its
  name; AUTOMATIC takes one other than the battle's.
- With one display, the companion screen's key (Alt+C), or the pause menu's button, shows its page
  over the whole battle window: the battle goes on under it, and Alt+C, Escape or its close button
  puts it away.
- While a battle loads, the companion screen shows its map and its name with the stage of loading
  the battle's window shows; while a saved game catches up, its map, the battle's time played
  through of the time saved, and the same share as the battle window's LOADING SAVED GAME.

- The companion screen's events are coloured by what they are (trouble red, what was done green,
  the interface's routine word dimmed), keep their place for LOOK (signals, reinforcements, waves,
  missiles intercepted and launched too), and can be narrowed to COMBAT, ECONOMY or ALLIES; a line
  each, the whole of it on the pointer, scrolling. The battle's BATTLE EVENT HISTORY colours them
  too, with LOOK on those that happened somewhere.
- An alarm across the top of the companion screen while your Commander is under attack or a
  nuclear launch is detected, with LOOK.
- The companion screen's economy says what spends the most now, when each thing under
  construction will be done (or that it goes nowhere), and charts the whole battle as well as the
  last three minutes (3 MIN, BATTLE), your allies' income in their colours.
- The companion screen's forces have the control groups (a click selects one, Shift adds it,
  Ctrl+click sets it) and the selection as the deck shows it.
- In a team game the companion screen has your allies: their army, income and Commander's health,
  UNDER ATTACK with LOOK, SHARE and GIVE.
- When the battle is decided the companion screen shows its result (VICTORY, DEFEAT, a
  mission's), the battle's time and your figures, and under them the battle's statistics with
  their graphs, in place of the plates.
- The companion screen's header names the battle as the menus do (a mission's name, the map's
  title), shows the battle's speed beside its clock, and a campaign mission's or a scenario's goals
  under them.

### Changed
- The benchmark's APPLY THESE SETTINGS lists every setting it changes, before and after (the
  level's shadows, effects, water, trees, weather and the rest, not five of them), keeps your own
  for UNDO until anything changes, and is offered only for a run of this graphics card and version
  of TA Reborn (another's says why). RUN AGAIN after a quick run runs a quick run, FULL RUN beside
  it. The score cards' figures take two rows rather than being cut short, and unit counts are
  grouped (20,000).
- The Supreme Commander import's first step fills its window: the factions' commanders on their
  colours and the music's sound drawn as pictures beside the menus' and the maps', each part with
  what it makes of your copy. What to make says that the music and the menus' look switch
  SOUNDTRACK and MENU THEME to Forged Alliance's; the import says which part of how many is being
  made and what all of them take (UPDATE ALL too); PLAY A SKIRMISH at the end opens the skirmish on
  a map it made.
- A map that cannot be played offers what puts it right where QUICK BATTLE would be: TURN ON its
  mod or map pack, OFFER IN BATTLES (one you hid), OPEN THE CAMPAIGN (a campaign's mission: the
  game opens on its campaign's page) or SHOW THE VERSION PLAYED (one another source replaces).
- The map library opens on the maps for battles: the campaigns' missions come after them, under
  CAMPAIGN MISSIONS.
- A map search finds the words that begin with what you type: "ore" no longer finds Forest.
- Maps of one name from different sources say where each comes from on its card.
- The Maps and Skins pages say "Nothing matches" what you searched for, with CLEAR FILTERS under
  it, and Skins no longer shows the skin chosen before beside it; YOUR SKINS with none of your
  own says how to make or import one.
- A map you made in the map editor offers EDIT MAP, not EDIT A COPY: the editor saves over it.
- The jukebox on a short screen (most windows at the interface's usual size) stands in two
  columns, the player beside its tracks, so the tracks are in sight without scrolling its panel;
  which music plays (THE GAME'S, BOTH, YOURS) is then beside its buttons at its foot, a drop-down
  where they would not fit. It keeps clear of the title's lockup.
- The mod check (MOD INFO, `ta-tools validate-mod`) checks a side's art in the classic interface
  where its side data names it: its panels' GAF (`intgaf`) and its emblem (`logogaf`, `logo`)
  ([MOD_VALIDATION.md](docs/MOD_VALIDATION.md)).
- A unit sent somewhere says it has arrived (its `arrived` reply), and its under-attack warning
  picks among its variants. Weapons with `soundtrigger=1` (TA's EMGs) play their sound once a
  burst, as their sound holds the whole burst, rather than over it once a shot.
- The enemy Commanders' transmissions (their greetings, taunts and answers coming in at the top
  left of the battlefield) are turned off with Options, GAMEPLAY: ENEMY TRANSMISSIONS, as COMPUTER
  PLAYERS TALK was called. It now takes effect at once, in a battle under way too: the card on the
  screen goes with them, and turned on again they talk from there. A scenario's story still comes in.
- The Supreme Commander import is no longer an experimental feature: SUPREME COMMANDER… is on the
  launcher's Maps and Mods pages for every player, and its dialog carries no EXPERIMENTAL tag. (The
  launcher's Settings show ENABLE EXPERIMENTAL FEATURES only while some feature is being tried out;
  none is now.) From a review before it was offered to everyone:
  - Without Forged Alliance installed, the dialog says what it needs (your own copy, GOG's Gold
    Edition or Steam's Forged Alliance; the original Supreme Commander alone will not do), that
    TA Reborn downloads and includes none of it, and has both stores' pages, CHOOSE FOLDER… and LOOK
    AGAIN, which looks again for a copy installed with the dialog open.
  - UPDATE… on the map pack, after an update of TA Reborn, chose every map of the game not imported
    yet (about twenty minutes of work); it now chooses the maps to make again, listed first.
  - The maps chosen are said with how long they take to make, as well as the room they take, and
    an import stopped part of the way says so, the maps left over still chosen.
  - The factions' tab says that their mod is turned on once made, where its sides are chosen, and
    that online everyone in a battle needs it, made by the same version of TA Reborn. A player
    turned away from a battle for lacking it is told to make it from their own copy, not to
    install it. With the factions chosen made already, IMPORT FACTIONS becomes MAKE AGAIN.
  - The Maps page's SUPREME COMMANDER… opens while the game runs, as the Mods page's does (the
    dialog says why an import must wait); STOP AFTER THIS MAP is offered once a map is being made;
    the map pack has tags in the library; your own maps' empty folder takes one line.
- Computer players defend their economy from the air. Once enemy bombers or gunships (or an air
  plant of the enemy's) have been seen, their first anti-aircraft goes up before more extractors,
  and the more aircraft the enemy shows at once, or the harder it bombs them, the more of it:
  anti-aircraft towers beside the extractor fields, power plants and factories with the least
  cover, and beside an extractor put up while bombers are about, mobile anti-aircraft waiting over
  them, and fighters on patrol where an air plant of theirs makes them. Against the Supreme
  Commander factions' early bombers a TA side now keeps its extractors, power and constructors
  rather than losing them all by the tenth minute. Their Commander also gets away from enemy
  towers it meets out on the field, and from fire it cannot see, rather than reclaiming wrecks
  under their guns.
- Computer players of the Supreme Commander factions climb the tiers: once a factory of a higher
  tier stands, their other land factories are upgraded to it as their income grows, and while
  metal is short the factories still to climb leave it to the top tier's (they make constructors
  still), so the armies of the late game are of tech 2 and 3 rather than of tech 1. Their
  extractors and factories no longer start costly upgrades three at a time on an income that
  cannot pay for them. Any computer player keeps artillery to under a third of its army.
  Multiplayer and replays need everyone on this build.
- The Play page's banner says what wants seeing to: after a crash or a start that failed it is
  headed THE GAME CRASHED, LAUNCH FAILED or THE GAME STOPPED, not READY FOR DEPLOYMENT, and PLAY's
  lamp is amber. END GAME, while the game runs, is a button of its own beside the time.
- The cards said once (set up for this computer, a new version out, what an update brought) stand
  above the Quick Start tiles, where they are seen.
- Quick Start's tiles grow to three lines where their words need them (in German, in a small
  window) rather than cutting them short, and SCENARIOS and CONQUEST say what they are in fewer.
- UPDATE NOW says that your saved games will most likely not continue after the update (a saved
  battle continues only on the version that made it).
- TA Reborn's version is written one way everywhere: v1.0.9.
- The Play banner names the skins your armies wear; its MAP OF THE DAY (or LAST BATTLE) opens that
  map on the Maps page; the first start's SETTINGS opens on Graphics.
- A launcher left open asks for a new version again every four hours, and looks for Total
  Annihilation again as its window comes back to the front while the game is missing.
- Autosaves are titled by their battle alone, tagged AUTOSAVE in the launcher and in the game's
  list of saved games; the word in their titles was in English whatever the language.
- A replay made by an earlier version is marked so in YOUR BATTLES, with the game's own word that it
  plays back approximately.
- The launcher's profile control grows into the header's free room to show a long name and its
  rank whole; where it must cut the rank's line, the level comes before the title.
- The launcher's questions (closing it, removing or replacing a mod, a skin's unsaved changes,
  resetting the settings) have their buttons in one order: what cannot be undone first, the way
  out last.
- The credits write the team's roles out (DEVELOPMENT, QUALITY ASSURANCE, VOICE), on the About page
  and in the game's credits; About's link to the game's store on GOG is called GOG.
- Turning a mod on turns on the installed mods it needs, each back in its place in the load order;
  one that cannot be on with a mod that is on asks first (TURN OFF the other, or CANCEL), and one
  that needs a newer TA Reborn, or a mod that is not installed, stays off and says why, its switch
  held. A mod turned off and on again keeps its place in the load order.
- The Mods page's heading takes less room: its line under the title is one line, its PROBLEMS are
  beside LIBRARY and LOAD ORDER (folded until asked for), and the Supreme Commander offer is a slim
  bar, so more of the library shows in the launcher's usual window.
- The mods that are on whose data check found errors are told in one amber notice once the checks
  are done ("3 mods that are on have errors", SHOW leading to them), not in a red notice each that
  stayed over every page.
- A mod's details show its banner whole (2:1, between bars where the pane is short) rather than
  cropping its lettering; a long mod name on a plate of its own runs to two or three lines.
- The mod report's counts read ERRORS 1, WARNINGS 0, NOTES 2 (the word first, as its filters do).
- Where the library finds nothing, it says so the same way on every filter, with CLEAR FILTERS
  under its words; and where only mods you hid would match, it says that too, with SHOW HIDDEN.
- The catalogue's mods are called what they are (OVERHAUL, NEW RACE, TOTAL CONVERSION), not all
  TOTAL CONVERSION; a mod's missing dependency is named, and the load order offers to show it in
  the library or to install it from a file as well as to turn the mod off.
- The mod installed is chosen in the library and shown; mods changed by hand in a mods folder are
  found as the launcher comes back to the front.
- The companion screen's fog of war has soft, round edges, and ground never seen is shaded
  lighter, so the land shows through (Metal Heck no longer starts as a black square); the battle's
  minimap shares the picture. On both maps units have dark rims, so pale colours read on pale
  ground, the map's trees and rocks shade the ground as they do on the battlefield, attacks show as
  larger, brighter rings, and the map fades in once drawn rather than TA's small minimap showing
  blown up first.
- A beaten player who keeps watching a team game sees what their team sees while it fights on, in
  the battle and on the companion screen: the team's fog of war, its economy and forces (an
  ally's, the first still in or the one picked), and of the enemy only who they are; everything
  once the team is out or the battle is over. They saw everything at once.
- Watching a replay or spectating, the battle's event history and the companion screen's EVENTS
  tell of every player's units under attack and their notable losses, the player named, with
  LOOK. The notices over the battle stay as they were.
- The companion screen's card in the menus and the map editor shows a sketch of its page, its key,
  the display it fills and whether every battle opens it. Its cards have a close button, as its
  page does.
- The companion screen takes the Forged Alliance menu theme's colours, as the battle's HUD does.
- The companion screen moves to another display when its own is unplugged or the battle's window
  comes onto it; with the battle's display the only one left, it closes and says Alt+C shows its
  page over the battle. It is not drawn while minimised.
- The companion screen is drawn less often only while its frames hold the battle up (its page's
  making counted now), and as often again once they are quick; its time is in the developer
  panel's frame timings.

- The companion screen fits its screen: standing up, and on a 5:4 screen, the map goes across the
  top with the plates under it; a tall map (Rock Alley, Ice Scream) has a narrower panel and a
  third column of plates beside it, a wide one (Shore to Shore) goes across the page; and each
  plate is as tall as what it holds, the events taking what is left. Watching, the players have a
  column of their own.
- A larger companion screen shows more rather than the same larger: its lettering is as large as
  the display's own scaling makes the desktop's (1.8 times), so a 1440p or 4K screen has more room
  for the map and the plates, a 1080p one as before.
- The companion screen's production groups factories of one kind doing one thing in a row with
  their count, says STALLED on those whose build goes nowhere and when the rest will be done,
  scrolls in place of "N more", and counts the idle constructors and factories as the battle does
  (NEXT for each).
- The companion screen's economy shows what comes in and what is spent, as the top bar does, not
  the difference; a store running dry turns its row red, STALLING under its gauge.
- The forces' Commander's health is in its health's colour once it is worn (the deck's and the
  companion screen's).

### Fixed
- While a saved game catches up with its battle, the companion screen shows how far along it is
  instead of every player's economy, units and production from the record. Watching a replay
  or spectating, its map no longer says a right-click sends the selection.
- RUN BENCHMARK looked ready while a mod's install, a map import or a Supreme Commander import
  would refuse it: it says why under the buttons now. A run that does not start says why on the
  Benchmark page rather than going to Play.
- Supreme Commander's UPDATE ALL without Forged Alliance on the computer waited for it forever,
  holding PLAY and the benchmark up until STOP: it looks for the game first, makes nothing without
  it, says what is needed, and holds nothing up. The Mods page's bar says when the game is not
  found, and has NOT NOW (until the next version).
- The Supreme Commander maps the wizard had still to make as the launcher closed were forgotten at
  the next start once the map pack existed: they are offered again with the maps' part, and the
  MAPS tab keeps them chosen.
- The Supreme Commander import's choice said "Tick a part to make." with every box held for want
  of the game: it says why.
- SET UP SKIRMISH on the Maps page played the intro before the skirmish page.
- An overridden map said to "change the mod load order", which could not help TA's or TA Reborn's
  own maps: it names the mod or map pack whose version battles use, and what would play this one.
- A new skin's first SAVE kept the name it was given without asking, and SAVE AS… then offered
  "Desert copy copy": the first SAVE asks for its name, and a copy of a copy is numbered
  ("Desert copy 2").
- Enter in CREATE PROFILE's name makes the profile; with only a side left to choose, the keys go
  on to the sides.
- The launcher's profile menu in its smallest window hid NEW PROFILE, EDIT PROFILE and MANAGE
  PROFILES below its edge: they stay in sight, the dossier is more compact in a short window, and
  a long list of commanders scrolls above them.
- The launcher's library pages (Mods, Maps, Skins, Profile) put their heading's buttons the other
  way round in a wide window: one order at every size, the main action first.
- "D-pad / Left stick" no longer wraps in the launcher's list of keys and buttons.
- From a second review of the simulation:
  - A destroyed building's wreck held none of its ground (since the review fix below to wrecks
    over buildings): tanks drove through it and new buildings went up on it. It takes the building's
    ground again, and still none of a live building's beside it.
  - A factory that moves (a carrier, the Fatboy) given work in the field, helping a builder it
    guards, repairing, reclaiming or capturing, stood frozen with its nano spray flickering and made
    nothing from its queue. It does the work now, building on the unit on it on its way there and
    once the work is done.
  - Reclaiming your own transport with units aboard killed them, wrecks, blasts and all: a loaded
    transport is not taken apart now (unload it first).
  - A unit keeping two kinds of drone lost what it had made of one when the other kind was lost
    meanwhile; it finishes the one under way first now.
  - A teleport's charge, which costs only energy, stopped while your other building was short of
    metal; it goes on now as long as there is energy.
  - Taking a unit off a factory's queue just as it was finished took the next unit queued off too;
    the next one stays queued now.
  - A shield stayed up on a unit its own side was taking apart, holding off hits for nothing; it
    drops now, as it does without power, and comes back once the unit is built back up.
  - A mod's jammer or stealth field of an outlandish radius stopped the game in a debug build and
    hid nothing in a release one; such radii are held to a million pixels now.
  Multiplayer and replays need everyone on this build.
- Making Supreme Commander maps no longer fails once the map pack passes 8 GiB, after every map has
  been made: what the launcher makes from your own copy of the game is not held to a download's
  size, so a large collection of maps, and UPDATE ALL near that size, install whole.
- The room the Supreme Commander maps import looks for counts the maps the pack keeps where they
  are copied rather than linked (your mods folder on another drive): the import no longer runs out
  of room half way.
- A map of the Supreme Commander pack whose folder is gone no longer keeps the pack marked as made
  by an older TA Reborn for good: once the maps that can be made again are, UPDATE ALL is done.
- A list of profiles that cannot be read (damaged, or written by a newer TA Reborn) no longer shuts
  you in CREATE PROFILE with every save failing: PLAY says what is wrong, and the dialog can be
  closed, as it can once a save has failed.
- Deleting the commander in use hands over to the next commander who can take over, not only to
  the first.
- CLOSE ANYWAY while maps are imported no longer leaves the launcher running unseen until the
  import ends (a launcher started meanwhile did nothing): the window stays, says it closes once the
  maps are installed, and then closes.
- Packages dropped together over mods you have are each asked about in turn: a second question no
  longer takes the place of the first, whose package was then never installed.
- An extra mods folder where most of the folders are not mods (a library of games) is refused, and
  a mod without a `mod.toml` is read only where its folders of its own may be: such a folder no
  longer stalls the launcher at every look through the mods, every game in it taken for a mod.
- Making the Supreme Commander music or menus again no longer sets SOUNDTRACK or MENU THEME back to
  Forged Alliance's when you had changed them: they follow the mods only as those are turned on.
- A skin's REMOVE waits while a skin is read or saved: it closed the question and removed nothing.
- Enter in a skin's SAVE AS waits while a skin is read or saved, as its SAVE does: nothing was
  saved, and nothing said.
- PLAY on a mod's card waits for the game to close, and PLAY or USE ITS MODS pressed while the
  game runs no longer leaves the load order changed for the next game.
- A package refused as unsafe, and an archive that cannot be read, are told in your language (the
  check's own words after it).
- Multiplayer: the ten seconds a message was given to come whole (from the review fixes below)
  cut off a player coming back to a battle hosted over a slow connection (about 1 Mbit/s up or
  less), every time: the battle so far comes in parts of a megabyte. A message now has as long as
  a slow link needs for its size, and a connection that stops sending halfway through one is
  still cut off.
- Multiplayer: a spectator's replay of the battle was thrown away when they left it (to the main
  menu, back to the lobby, or on to the next battle): it is kept, as a player's is.
- A battle whose way out failed (the graphics card short of memory, or the next world failing to
  load) lost its replay once something else took its place: it is kept as the battle is left.
- Map editor: a TEST PLAY that could not start left the menu up with the editor still waiting
  for its battle, and every battle after that went back to the editor as its test (no saving,
  BACK TO THE EDITOR). It now goes back to the editor, which says why.
- Multiplayer: a spectator whose connection to the host failed was offered REJOIN, which the host
  always refused (it lets only players back to their armies): the dialog now says a spectator
  cannot come back to a battle under way.
- Multiplayer: a guest numbered 255 (after that many connections to one host) could neither take
  a seat nor switch between playing and watching in the lobby: guests are numbered 1 to 254.
- Loading a saved game more than five minutes in wrote the rolling autosave on its first moment,
  over the autosave of another battle: its first autosave now comes at its next five minutes.
- Replays and saved games of development builds (simulations 110 to 112) with a unit driven from
  its cockpit did not open, or played its input wrongly: they are read as those builds wrote them.
- Full code review fixes across the simulation, computer players, multiplayer networking, MP4 export
  and interface:
  - Simulation: pruned finished synchronous COB script calls so units without sleeping threads (such
    as air repair pads and carriers) never hit the thread limit; credited energy income before
    deducting upkeep each tick so shields, extractors and radars built before later power plants
    never starve; strategic missiles' blasts now pass through shield domes as their flight does;
    piercing shots hitting a dome no longer double-damage swept units or harm the shooter; burning
    trees now respect shields, submerged units, carried cargo and landed aircraft; upgrading a mobile
    factory, transport or building keeps its product, cargo and lost-drone accounting intact and
    refuses footprints overlapping blocking features, void cells or the map edge; wrecks overlapping
    a building no longer leave passable holes once reclaimed; teleporting off an air repair pad
    clears pad state; loading or reclaiming a unit refunds in-progress upgrades/enhancements;
    enhanced and toggled unit stats are honoured by repair pads, upgrades and adjacency; and the
    lockstep checksum covers additional gameplay state.
  - Computer players: mobile factories now pick units by combat value rather than lowest type id;
    in-place factory/extractor upgrades check room and build power and no longer trigger false
    building-loss alerts; armed transports are no longer built as combat/AA units; enhancements no
    longer cancel active Commander builds; upgrading factories are skipped when queueing new units;
    and naval transports outside a lift unload at valid shorelines.
  - Multiplayer: accounted for `Command::SetToggle` in memory limits, bounded per-frame incoming
    budget reservations with a total per-frame deadline, drained queued messages before closing
    failed connections so refusal/kick reasons are never lost, and fixed stale reconnection event
    ordering and arriving-player reconnects.
  - MP4 export & interface: hardened MP4 fast-start box parsing against malformed extended headers
    and overlong chunk tables, skipped empty audio packets in Media Foundation encoding, and hid
    the Remote View button when selecting units you do not own.
  Multiplayer and replays need everyone on this build.
- The computer players, from a review of their code (multiplayer and replays need everyone on this
  build):
  - On Hard, an attack that fell back fought on: the focused fire given at the same moment put an
    attack and the old fight in place of the retreat, and did the same to a wave just sent in and
    to units sent to meet a raid or an ally's call. The retreat, the wave and the defence now stand.
  - An advanced constructor took apart an extractor under water to put its land extractor in its
    place, which cannot stand there, and left the deposit bare. Extractors are now replaced only
    where the better one can stand.
  - What a computer player remembered of an enemy outlived that enemy's defeat: waves marched on
    empty ground, bombers and nuclear missiles went for buildings long blown up, and the metal the
    beaten player had held was left alone. What it remembers of a player out of the game (as
    everyone is told) is now forgotten: their buildings, army, Commander and the deposits they held.
  - Units a transport set down back at home (a lift over with them still aboard) were taken for
    units landed across the water when they had been picked up far from the rally point, and stood
    idle for the rest of the battle. They are home again now: they defend, wait at the posts and
    are lifted again.
  - Bombers flew into anti-aircraft towers they had seen once the towers were out of sight: their
    cover counted only while in view. It now counts where they were seen.
  - The scout could be drafted to fire on wreckage in the army's way, its tour given back and taken
    away again every half second. Scouts are left to their tour.
  - A computer player whose Commander has no shipyard to build never planned a navy, though its
    constructors could build one, and one with no constructor about in its first minutes gave the
    navy up for good. Every builder's options are looked through now, and only a look with a
    builder for the shipyard counts as a try.
- On a Mac, clicks in the game's menus and battles took a second or two to come, and one followed
  at once by a move of the pointer was lost (issue #154): the game made the window's pointer again
  once a second (to keep macOS's arrow off TA's pointer in full screen), which held its mouse and
  keyboard input back. It now does so only as the window comes into view, takes the keyboard or
  changes size, and a few times in the two seconds after. The game's log now tells of a long wait
  between frames that is not the game's own work.
- The Options page's list of settings stopped short of its panel's foot where the list's column is
  too narrow for its title (in the game, at most sizes): it now reaches it, level with the
  categories beside it, showing more settings at once.
- Supreme Commander's factions in play, from a review before the import was offered to everyone
  (make the factions again on the Mods page, UPDATE…, to have the first two):
  - Their tiers had one name: a tech 3 factory's menu offered three Engineers, told apart only by
    price, and so for factories, extractors, generators and more. Where a faction has units of
    different tiers by one name, each now carries its tier: "T1 Engineer", "T2 Engineer", "T3 Land
    Factory".
  - 77 of their wrecks (the factories', engineers', extractors', generators' and the commanders')
    were named by the unit's internal id, "UEB0101 Wreckage"; they now go by the unit's name.
  - The commanders' enhancement slots were shown by Forged Alliance's ids (LCH, RCH); they now read
    Left arm, Right arm and Back.
  - Turned away from a multiplayer game for other mods (the factions' mod on, say), when every mod
    the host plays is installed here, USE THE HOST'S MODS AND RESTART turns them on in the host's
    order (map packs stay on) and joins the game again.
  - A saved game or replay whose map's pack is off offered LOAD ANYWAY, which ended in a file
    error; it now says its map is not installed with the mods on now, and offers only what can open
    it.
- ARMY VALUE in the battle's statistics (its figure and its chart) counted the Commanders: a
  Supreme Commander faction's, priced as a large army, put a player far ahead before anything was
  built. It counts the army alone now, as the allies' cards and the cast's do.
- Riding in a unit (Perspective), from a review of the whole view:
  - The view's key hints covered the sight, the target or the flight figures in the Krogoth's cab,
    on a ship's bridge, in a gun tower and in the aircraft; they now keep clear of them, low in the
    window, in one row, or under its top. On a ship's bridge the top of the window was taken for its
    pillars' bolts at eye level, which put the threats' ring and the messages too low.
  - On an ultrawide screen the battle showed round the cockpit's edges (at 32:9 the cab floated in
    the middle of it); the cab's walls now go on round the view. On a 4:3 or 16:10 screen the dash's
    instruments were cut off at the sides; the view now sees as far across as on 16:9, the whole dash
    in view.
  - The cockpit was lit as if by day at night, in rain storms and on worlds without air; it now
    takes the world's light. Rain ran down its glass with the WEATHER setting off, under the sea, and
    while the battle was paused. The night sight blew its own screens out to white. The heat haze over
    lava and fires dragged the cockpit's frame into the window.
  - The system's pointer could show over the view, and pushed to the window's edge as the view
    turned, it made the map scroll away once the ride was over. It now stays hidden, and is held in
    the window again after switching to another program.
  - Blasts felt in a unit shook the map's camera after leaving it; the battle went nearly silent for
    three seconds when the unit was destroyed or the ride ended; a box being dragged or a formation
    being drawn as the ride began was finished on the first frame back.
  - F10, F1's page, the jukebox and the window's close question opened unseen under the ride and
    showed only once it ended; the ride now climbs out first. E in a unit that cannot be driven now
    says so.
  - The unit was hidden for the whole of the dive, which went at an empty spot, and its inside showed
    as the climb out began. Diving from TA's own top-down view started from far up in the sky, and the
    picture jumped by the interface's share of it at both ends of the dive.
  - The view from behind a unit was a frame behind it, shaking at speed, and could look at it through
    a hill; it now keeps up, and rises to see the unit over the ground between them.
  - The sight turned faster than the gun when the battle ran slow, and the turn needle read double at
    double speed; letting go of a unit driven with the sight high snapped it down; entering counted a
    reload under way as a shot. A touchpad's scroll or a controller's trigger went through the sight's
    magnifications at once. A unit driven astern left no tracks, footprints or trail.
  - The instruments: radar contacts showed what they were and when they fired, the screens' self test
    named them in English, the weapons panel's rows ran together with four kinds of weapon or more,
    the drive and unit pages were too small to read at 720 lines, the periscope's field was an oval
    off the top of the picture, the radar's field of view assumed 16:9, a second D-gun showed the
    first one's cost, long names ran past their panels in Chinese, Japanese and Korean, and the
    distances were in TA's own units beside a speed in km/h; they are now in metres. With reduced
    flashes on, the alarm lamps, the self test, sparks, the weapons' flashes and the night grain still
    blinked; they now hold steady.
  - The minimalist view showed nothing when its unit was destroyed, ignored a hull raised by an
    enhancement, drew its sight over the dive in and behind the unit.
  - Leaving a modelled cockpit's seat (the view from behind, or zooming) could letter its panels at a
    size of nothing or of thousands of pixels, which could crash the game.
  - Getting in held the first frame up while the cockpit's shader was compiled and its eight models
    read; they are now made once and read as wanted.
  - In a walker the view bobbed and swayed jerkily with each step of its walk; the eye now follows its
    head smoothly, the step felt but not shaken.
- A fighter or other plane with nothing to do that took an enemy on the ground for its target of its
  own accord (one its weapons take on only with nothing better about: a Freedom Fighter come to rest
  over a Core Raider, say) hung motionless in the air over it for good, never firing again, and a
  landed one that took such a target took off to hang there too. A plane's own targets no longer
  keep it in the air: with nothing to do it lands, or over the sea circles, as any idle plane does,
  and takes off when given an order. Gunships still hover over their targets and turn to them.
- Driving a unit (E, riding in it): it set off with a lurch, at its braking rate; driven square into
  a wall it ran on the spot at full speed; going astern it counted as standing (its cloak cost what
  a standing one's does, and the units round it shoved it and steered round it as if it stood), and
  let go astern it was slow to set off on its orders again. It now gathers speed at its acceleration
  and sheds it at its braking rate, stops at a wall, counts as moving astern, and comes to a stop
  when let go astern.
- Driving a unit's guns: with nothing under the sight they fired at a point in the air at their
  range, where missiles circled and burst; torpedoes fired on dry land, and anti-air that takes on
  aircraft alone (the Supreme Commander factions') at the ground; a click fired only the first round
  of a burst (the rest went with the next click, skipping the reload); a unit fired while packing up
  to move; and let go, its turrets stayed where you had aimed them. The guns now fire at the ground
  or the water the sight looks at, within their range (looking over it, at their range ahead), with
  only the weapons that would fire there if ordered to attack it; a click fires a whole burst;
  nothing fires while the unit packs up; and let go, its turrets go back to rest as when a target is
  lost.
- Taking control of a unit left the rest of the battle out of step with it: a constructor taken over
  at work kept its nano stream going, one in a formation held the rest up as they formed up, one on
  a duty was sent orders it could not take (and the duty passed over the places it was sent to for
  two minutes after), one captured moved and fired once more on your input, letting go of one being
  reclaimed was missed, and a saved game made while driving loaded with the unit still driven on
  your last input, as did a multiplayer battle you came back to. Taken over, a constructor now stops
  work (it goes back to it when let go), a unit leaves its formation, the duty waits until you let
  it go, a unit given away or captured is let go at once, as is one being reclaimed, and a loaded
  game or a battle you come back to lets your units go.
- In the Arm campaign's The Defense of Larab Harbor, the Core's fighters and bombers waiting along
  the south edge for their turn to attack hung motionless in the air over the spot for up to 28
  minutes. A mission's aircraft now stand parked where the mission places them, as in TA, and one
  its script tells to wait (or to wait until it is attacked) waits parked, taking off once the wait
  is up; over the sea, where it cannot set down, it circles, as an aircraft with nothing to do
  does. Other missions' waiting aircraft wait the same.
- The game speed keys (+ and -) could leave a battle unable to get back to normal speed: each
  press multiplied or divided the speed by 1.5, so once it was held at the slowest, 0.25, pressing
  back up gave 0.84 and then 1.27, never 1.0 again. The keys now step through set speeds (0.25,
  0.5, 0.75, 1, 1.5, 2, 3, 4, 6, 8 and 10), and from a speed between them (a battle started at
  the settings' 1.25, say) go to the next one their way. The GAME SPEED setting is the speed
  single-player battles start at; the keys change the battle under way.
- On TA Reborn's maps in space (Rift Belt, Lagrange Station, Starfall Expanse), a building by a
  rock's edge turned the void round it into ground for the rest of the battle, a dark shelf hiding
  the stars and the planet beneath; raising or lowering the ground by a rock's edge in the map
  editor did the same, and dropped the rock's edge to the void's own depth. The void stays open
  now, and the rock ends in its slab over the stars.
- In the map editor, changing the map's world to or from a metal, urban or space one draws its
  ground again, but the hills' shadows and what is laid over the ground kept the old ground's
  heights until the heights were next edited; they follow the new ground at once now.
- When the graphics driver lost the window's drawing surface, the game set the lost one up again,
  which never works: on Vulkan the window stayed frozen or black. It now makes the window a new
  surface (the loading screen's too, and the companion screen its own) and draws on.
- A map whose stored minimap picture could not be read (a mod's, a map pack's) stopped the game as
  it was chosen on the skirmish page, in the lobby, in a briefing or in the map editor, and as its
  battle began. Such a map now has a picture made from its own art; a mod's cursors with an empty
  frame no longer stop the game either.
- The units' engines, work and weapons went on sounding, and wrecks went on falling, behind the
  single-player game menu and after a replay had played to its end, though the battle stood still.
  They now stop with it, as they do while it is paused.
- Changing a key in Options, CONTROLS, bound another key than the one pressed on an AZERTY or
  QWERTZ keyboard (an AZERTY's A bound its Q), and Shift+1 bound nothing. A key is now bound where
  it is on the keyboard, as the game reads its keys, and a Shift+1 bound before works.
- Two quick changes to what you share with your allies, or to +shootall, made while the battle was
  paused (or in a multiplayer battle before the first had come back from the host) lost the first:
  each change is now made on the last. A weapon toggle switched while paused shows at once, as the
  other switches do.
- Switching to another program (Alt+Tab) while dragging on the minimap or the replay's timeline
  left the drag going: back in the game, the camera followed the pointer, and the replay jumped at
  the next click. The drag now ends where the pointer was, without giving an order.
- A battle could begin with things of the one before: the map editor's test play, after an edit,
  showed the minimap of the map as it was; the last battle's transmissions could still come in; and
  the camera's bookmarks (Ctrl+F6 to F9) pointed at places on the last map. Each battle now starts
  without them. Ctrl+F6 to F9 let go of quickly recalled a bookmark rather than saving it; it saves.
- Exporting a video stopped while the game's window was minimised, with a processor core kept busy;
  it now goes on.
- Saving a map in the map editor changed the map chosen on the skirmish page to another; the map
  chosen stays chosen.
- After WATCH AGAIN, or a replay sought back, snow, dust or spores of the later moment could hang in
  the air as glaring or black specks, and lightning could wait minutes to strike; the weather in the
  air now starts afresh.
- Closing the game as a video was being finished ("Finishing the file…") lost the video and left a
  hidden file in the Videos folder. The game now waits for the video to be finished before it
  closes, and removes what videos cut short before left there.
- Hiding the coach's advice for good, after SHOW AGAIN in Options during the same battle, hid again
  all the advice SHOW AGAIN had brought back; and the coach turned off in Options went on in the
  battle under way. Both now take effect at once, and the coach turned on again comes back in the
  same battle.
- A replay's EXPORT VIDEO offered the stretch chosen in the replay before; it now offers one round
  where this replay is.
- Clicks on the companion screen's map or its LOOK buttons while a video was exported moved the
  video's camera; while a video is made the companion screen only shows the battle.
- A damaged frame in a movie (the intro's, a campaign's) silenced the rest of its sound; only that
  frame's sound is lost now, its place kept in silence so the rest stays in time with the pictures.
- A mod's animation file of a few hundred kilobytes, its frames made of layers of layers, could
  make the mod check and the game take some 17 GB of memory and stop: a frame is now made of at
  most 65,535 layers in all, and one of more is refused before anything of it is read.
- A Supreme Commander map whose deposits, buildings, walls or props stand at places that are no
  numbers or far off the map stopped its import, or held it up without end: they are now left out.
- A Supreme Commander map whose script limits the battle to an area reaching past the map's edges
  (as far as a billion units) never finished importing: the area is now cut at the map's edges.
- A Supreme Commander map with a decal of an outlandish scale stopped its import in a debug build,
  and painted it at no size in a release one: its size is held within what a texture can be.
- A TA archive with a name holding one of Windows' letters ’, –, —, €, ™, Š, š and the like (the
  bytes 0x80 to 0x9F) was refused whole, as though the name held control characters; it is read.
- The mod check took two sides of one name for one and checked only the later. Where the game
  keeps both (in `sidedata.tdf`), it now checks both; where the game passes the later over (a
  side add-on's, of a name taken before it), it says so and checks the one the game keeps.
- The mod check read the build menus' buttons by an older rule than the game's: a button marked
  as a build button counts whatever else it is marked, and a tab marked as unit production does
  not, as in the game.
- Making the Supreme Commander factions could stop on a copy of the game whose `lua/aibrain.lua`
  has a letter of more than one byte where the announcer's line is read from.
- With "When the game starts: Close", a crash was never told: the launcher, closed as the game
  started, now shows it at its next start.
- The Play page said ALL SYSTEMS GO and GAME DATA VERIFIED while the mods that are on could not be
  loaded together, and PLAY then refused: its banner is amber with FIX IT to the load order, PLAY
  says CHECK THE LOAD ORDER, the rail's MODS has a "!" for it, and the LOAD ORDER tab a lamp.
- Turning a mod off, or removing it, left the mods that need it on, so the game refused to start
  ("they are not loaded without it"): they go off with it now, and the notice says which. SWITCH TO
  another total conversion turns off the first one's add-ons with it, so LOAD ORDER's fix no longer
  leads back to the same question.
- An outdated catalogue mod's details had no ON/OFF switch beside UPDATE.
- REMOVE EXTRA FOLDER asked nothing: it asks now, saying which mods there that are on go off (with
  those needing them), so none is left on and "not installed", blamed on another mod's manifest.
- The Mods library said "No mods are on" while mods you hid were on, and its search could not find
  them.
- Only one UPDATE ALL shows at a time over the Mods library.
- The companion screen's economy ran past its plate's edge in narrow columns and in German
  (STALLIN, ENGPAS), and its events were cut mid-line with the next line's tops showing.
- LOOK on the companion screen's events went to the last attack whatever the event (an autosave in
  the same second looked at it); it shows only on events that happened somewhere, and goes there.
- The companion screen's charts were empty when it was opened during a battle: they start from
  the battle's records.
- At the battle's end the companion screen carried on as if nothing had happened, and once your
  forces were wiped out it showed empty plates.
- Watching, the companion screen's players: every player has a card (a defeated one no longer
  hid a live one behind "1 more"), the live first by army; the big number says ARMY; "1 unit"
  and "1 kill" are said so; German keeps the pictures of what is being built; its ECONOMY and
  FORCES say whose they are. Players named alike (computer players of one difficulty) are
  numbered there, in the events and on the cast's scoreboard ("AI (Hard) 2"), which says
  "1 UNIT" and "1 KILL" now.
- On macOS, Linux and the Steam Deck, a click on the companion screen took the keyboard from the
  battle: its keys go on to the battle, so the battle's keys work whichever window has them.
- Alt+F4 over the companion screen opened the battle's leave menu: it closes the companion screen.
- The companion screen froze while a battle loaded (after RESTART or REMATCH, the old battle stood
  on it, its clock stopped), and in the map editor.
- The hint that Alt+C opens the companion screen on a second display came at every start: it comes
  once.
- On Windows, Alt+click on the companion screen's map pinged nothing (its window never has the
  keyboard, so it never heard Alt): its clicks take the keys held in the battle's window, so
  Alt+click pings, Shift+click queues and Ctrl+click sets a control group there.

## 1.0.9 — 2026-11-23

The game no longer crashes when zoomed all the way out on some maps, and a battle it does crash in
is kept as a replay. The Supreme Commander factions are painted at Forged Alliance's full
resolution, no longer turn white in the rain, and move as they work; their factories roll their
units out down their ramps, missile trucks deploy before they fire, anti-air takes on aircraft
alone, adjacency gives its bonuses, and engineering stations upgrade and work round them by
themselves. The computer players use the whole tech tree, strategic missiles and the Krogoth
included. With TA: Escalation its campaign missions play and its vertically launched missiles fly,
and wrecks no longer have a black square at their base.

### Added
- A battle the game crashes in is kept as a replay, as a battle finished or left is, and the crash
  report (`logs\crash.txt`) names its file: watched, it plays up to the moment of the crash, which
  helps tell what went wrong. Attach both to a report.
- Adjacency: the Supreme Commander factions' structures give the structures of their player beside
  them bonuses, as in Forged Alliance. Power generators cut what the factories, upgrading buildings
  and silos beside them pay to build, the upkeep of radars, fabricators and extractors, the energy
  guns' shots cost, and quicken artillery; mass extractors and fabricators cut what the factories
  beside them pay in metal; storage raises what the generators, extractors and fabricators beside it
  make (four mass storages round an extractor: half as much again). The bonuses are Forged
  Alliance's own, read from your copy of the game, by the size of the building that takes them; two
  buildings touch where their footprints meet along an edge. A link shows across the seam between
  two buildings that help each other (bright for the one under the pointer and the selected, and for
  one being placed, before it is put down), the hover card, the selection's details and the
  information page (F1) say what the buildings beside it give a building and how many it helps, and
  the figures over it what it makes and uses with them. What a building was built or upgraded for
  comes back when it is given up unfinished or taken apart, not its price. The computer players put
  their power generators beside their factories and mass storage beside their upgraded extractors.
  Any mod can use it (`[ADJACENCY]`, `AdjacencySize`: see
  [docs/MODDING.md](docs/MODDING.md#adjacency)); make the factions' mod again (UPDATE) to have it.

### Fixed
- The game could crash ("min > max, or either was NaN") when the modern camera was zoomed all the
  way out, often while zooming in and out quickly. It depended on the map's size and the window's:
  at 1920 × 1080, about one map in fourteen, among them Acid Foursome, Aqua Verdigris, Lipar Pass
  and Emerald Seamount. Zoomed out over most of the map the view keeps to it, and the margin it
  keeps from the map's edges, rounded, could come out a hair past the map's middle, so that the far
  edge's margin came before the near one's. It no longer can.
- Five other places that could crash the same way no longer can: the companion screen between
  about 800 and 935 points wide, a walking unit whose thigh is some eighty times as long as its
  shin, a map's start markers on a picture smaller than they are, the command deck on a narrow
  window, and a mod's units whose storage takes a player's below nothing.
- The Kennel and the Hive (the UEF's and the Cybran's engineering stations) offered no upgrade and
  stood idle unless told what to do. Their next tiers, which Forged Alliance makes only by
  upgrading (the tech 3 Kennel, the Hives of tech 2 and 3), were not made at all, nor were the
  Cybran shield generator's four upgrades: they are now, so UPGRADE is offered as in Forged
  Alliance. Left alone, an engineering station now works round it by itself: it helps build what
  is going up within its reach (a frame, a factory's unit, a building upgrading), then mends the
  damaged units of its side and its allies there, then reclaims the wrecks there; any order you
  give it comes first, and waiting for work it is no idle builder. The Kennel works with its own
  beams, as far round it as its drone would go (its drone is not made yet). Any mod can use it
  (`DefaultMissionType=AssistPatrol`: see
  [docs/MODDING.md](docs/MODDING.md#buildings-that-work-round-them-by-themselves)); make the
  factions' mod again (UPDATE) to have it.
- A building upgrading in place into a larger one (the Cybran tech 1 land factory's tech 2, a row
  longer) grew into whatever stood beside it; it now upgrades only with room for what it becomes.
- The Supreme Commander factions' buildings and units looked pixelated and frosty: their paint was
  halved to 512 texels a side, so at a normal battle zoom a factory was drawn from a quarter of
  Forged Alliance's texels, blown up into soft DXT blocks. Their paint is now as large as Forged
  Alliance paints it (most buildings', the commanders' and the large units' 1024 texels a side,
  held with HD surfaces; at the Low level the graphics card holds what it did), smaller textures
  are enlarged keeping their edges sharp, the colour maps' blocks keep their colours, and up close
  the colour is read sharp rather than blurred between texels. In Reborn's art style the paint is
  finished as TA's is: the pale blue-white the UEF's buildings wore and the white specks along
  every panel line (Forged Alliance's sheen, painted into the paint and laid over it again) are
  gone, the greys are gunmetal, the panels matte with their edges worn bright, the Aeon's and the
  Seraphim's chrome polished, the Seraphim's markings glowing in their player's colour. Enhanced
  Classic keeps Forged Alliance's look, at its full resolution. Make the factions' mod again
  (UPDATE) to have it: it takes about 680 MB (440 MB before).
- The Supreme Commander factions' buildings and units turned a glossy, frosty white in the rain,
  the more once a shower had passed and the sky cleared while they were still wet, and the most
  at dawn and dusk (the UEF's land factory more than its air factory: it goes by how much relief
  a model's normal map has). The film of rain water that mirrors the sky over wet models lay on
  their normal maps' relief, which Forged Alliance bakes from finer models, so it ran white along
  every bevel and panel line, and seen from above their sides mirrored the bright haze. On these
  models it now lies on their faces, mirrors the ground below the horizon and is laid on their
  dark paint about as thinly as it shows on TA's: wet, they are darker with a sheen, as TA's units
  are, in either art style. TA's own units look exactly as they did.
- The Supreme Commander factions' buildings move as they work, as in Forged Alliance: extractors
  pump while they extract, stopping where they are when switched off; power generators, mass
  fabricators, radars and shield generators spin, swing and slide their parts; factories' arms
  work as they build (the Cybran's, and the UEF's air and naval ones), the Seraphim's pods turn;
  hatches, silos and antennae open once a building is up. An upgrade in place plays
  the building's own upgrade animation as it goes, a T1 extractor or factory turning into the next
  as the work is done, until the new building stands in its place. Make the factions' mod again
  (UPDATE) to have it. Any mod can use the same: a model's clips named `active`, `open` and
  `upgrade` play as its unit works, opens and upgrades (see
  [docs/MODDING.md](docs/MODDING.md#models-that-move-by-clips-of-their-own)).
- Campaign missions with TA: Escalation on were lost the moment they began: Escalation's copies of
  TA's missions keep their units under a name of their own engine's (`[unitsE]`), which was not
  read, so nothing was placed and every mission failed to "all your units destroyed" half a second
  in. A mission's units are now read wherever its file keeps them, and its log says what decided
  it. A mission the mods that are on cannot play (a total conversion lacking the units it gives
  you or your Commander, a mod's mission that gives you no units: three of Total Mayhem's own) is
  marked MISSION NOT PLAYABLE on the campaign page with the reason, and is not started.
- Some wrecks had a large black square at their base: the ground plate TA's editor laid under
  23 of TA's wrecks (the Sea Serpents', the EMP launcher's, the Thud's...), unflagged in their
  models, was drawn from above, and darkened the ground round them. It is left out, as TA's
  camera never saw it, in both art styles.
- The Supreme Commander factions' buildings that float on water (the air factories, radars,
  anti-air, missile defences and others) drew their pontoons, which Forged Alliance hides on land,
  as dark slabs under the buildings and their wrecks; they are left out, and no longer widen the
  footprints of four of them. Make the factions' mod again (UPDATE) to have it.
- Computer players use the whole tech tree in long games. With the Supreme Commander factions they
  build strategic missile launchers with their tech 3 engineers, making those engineers when they
  have none, and fire them at the enemy's bases: their tactical launchers had taken the launcher's
  place, and no strategic missile was ever built. The first missile is saved for as a project,
  with the power for it built while the launcher goes up, and a plane looks at the enemy's bases
  when a launcher holds a missile and knows of nothing to strike. The tactical launchers are built
  beside them now and strike the enemy's defences and most valuable buildings in reach, and
  tactical missile defences go up once an enemy launcher is seen. TA's Core fields the Krogoth:
  constructors help build it in the Gantry, which had built it alone in half an hour of work, the
  other factories hold back part of their production meanwhile, and the Gantry goes on at the
  army's size limit. Once tech 3 factories stand, production leans to tech 3, and more factories
  are upgraded to it as the economy grows. The Tech persona does the most of this and the Rush
  persona the least; Easy still builds no silos, long-range guns or experimentals.
- The Supreme Commander factions' factories built their units sinking into the build platform as
  they were done, then drove them out through the factory's front wall. A unit is now built on the
  platform facing the way it will leave by, and rolls off as in Forged Alliance: along the factory's
  roll-off lane nearest its rally point, on the platform and down its ramp (the land factories' to
  either side, the naval factories' along their docks, the quantum gateways' to the front or the
  back); the long transports are built along their air factories' platforms, not through the
  factory. Any mod's factory can name its ways out the same (`[EXITS]`, and a unit the way it faces
  as it is built, `BuildHeading`: see [docs/MODDING.md](docs/MODDING.md#factories-ways-out)); TA's
  own factories send their units out of the front as ever.
- The Supreme Commander factions' missile trucks (the Flapjack, the Spearhead), missile launchers,
  silos and heavy artillery fired without deploying. Each weapon that unpacks in Forged Alliance
  now plays its unpack animation first (the launcher raised, the silo's doors opened, the
  artillery's feet set down) and fires once it is done, packing up again a moment after its target
  is gone; the heavy artillery, the Scathis and the Aeon sniper bot hold still while deployed and
  pack up before they move off. A script can hold its unit still so (`IMMOBILE`, see
  [docs/MODDING.md](docs/MODDING.md#scripts-and-ta-31s-questions)).
- The Supreme Commander factions' anti-air towers (and their other anti-air, ships' and
  interceptors' guns) fired on land and sea units, and on the ground, when told to attack them.
  They now take on aircraft alone, by order too. Any mod's weapon can be kept to its targets the
  same (`OnlyTargetCategory<n>`, see [docs/MODDING.md](docs/MODDING.md#units-weapons-and-features));
  TA's own units keep their rules. Make the factions' mod again (UPDATE) to have these three.
- TA: Escalation's vertically launched missiles were invisible and blew up at their launchers: those
  of its missile batteries, the Raptor, the battleships, mobile fortresses and hover battleships,
  the Deluge, Hammerhead, Arbitrator, Talos and others. They leave their tubes faster than their top
  speed and slow down as they fly, and were held to that top speed (which the mod writes as a
  negative number) from the moment they were launched, so they hung inside their launchers until
  their flight time was up and went off there; the Abyssal's and the Vortex's strategic missiles
  went off on the submarine itself. A missile now leaves at its start speed and gathers or loses
  speed towards its top speed, as its weapon's file describes, so these climb out of their
  launchers, turn over and fly at their targets. The C.O.R.E.'s rockets left from far off the map
  and were gone at once, only their launch flashes to be seen: its script moves its launch points
  away as it aims and brings the one firing back as it fires. A shot now leaves from where the
  weapon's fire script puts its firing piece, so the C.O.R.E.'s rockets fly from its pods. TA's own
  units fire as before, except that the few whose fire script kicks the barrel back at once (the
  Guardian, the Punisher, the Sumo, flak and a few more) fire from the kicked-back barrel, where the
  flash shows.

## 1.0.8 — 2026-11-18

Supreme Commander: Forged Alliance's four factions play in TA Reborn, made from your own copy of
the game, as an experimental feature (Settings, LAUNCHER: ENABLE EXPERIMENTAL FEATURES): their
units and buildings with their own models, paint, weapons, walks and deaths, factories upgrading
in place and commanders taking enhancements. The computer players clear wrecks out of their way,
build anti-nukes, silos, long-range guns and experimentals, and each can be given a difficulty and
a persona in skirmish. Units turn with their factory's pad, the Commander mends itself, wrecks keep
their heading and give metal alone, and the modern build menus stand each picture on the ground
where its unit goes.

### Added
- Upgrading in place: the Supreme Commander factions' factories upgrade into the next tier, their
  extractors into richer ones, their radars and sonars into better ones, as in Forged Alliance.
  Select one and press UPGRADE (Alt+U, or a factory's first build picture, the building it
  becomes; with Shift, the step after the one under way): it builds its upgrade on itself with its
  own build power, and builders guarding it help; it pays as construction does, a factory making
  nothing meanwhile; Stop calls it off and gives its metal back. Done, the new building stands in its place, keeping its queue, route, selection and control
  groups. The computer players climb the tiers by upgrading their factories, and upgrade their
  extractors. Any mod can use it (`UpgradesTo`, see [docs/MODDING.md](docs/MODDING.md#units-that-upgrade-in-place));
  make the factions' mod again (UPDATE) to have it.
- Commander enhancements: the Supreme Commander factions' commanders and support commanders
  install Forged Alliance's enhancements on themselves: the engineering suites (tech 2 and 3
  buildings on their menu, more build power and health), the gun upgrades (farther, faster or
  harder), the missile launchers, more armour and mending, sensors, and the Cybran's stealth and
  cloak. The build menu's ENHANCE tab lists them, a slot each, with their price and what they need
  first (the classic interface: an ENHANCE button); a click installs one, built on the commander
  with its own build power as an upgrade is, a right-click takes one out. The information page
  (F1) shows them, those installed marked, and the range overlays show what an enhanced unit
  reaches. The computer players install engineering suites and a gun upgrade. Any mod can use them (`[ENHANCEMENTS]`, see
  [docs/MODDING.md](docs/MODDING.md#enhancements)); make the factions' mod again (UPDATE) to have
  them. Shields, teleporting, drones, resource allocation and the other enhancements TA Reborn
  does not play yet are left out.
- Models can be painted beyond TA's palette and textures: a 3DO with a surface beside it
  (`objects3d/<name>.surface`) takes texture coordinates and smooth normals for its vertices and
  materials for its polygons, each a colour map, a specular map (gloss, mirroring, lights and where
  the player's colour shows) and a normal map, DDS textures drawn at 512 × 512. A material's paint
  is read the first time a model of it is drawn, and a surface can name a lighter model to draw far
  off. The mod check reads surfaces and DDS textures. See
  [docs/MODDING.md](docs/MODDING.md#models-with-surfaces-of-their-own).
- Groundwork for playing Supreme Commander: Forged Alliance's four factions: their units' meshes are
  made into TA models with surfaces, painted with the game's own textures in each player's colour,
  their build icons into TA's build pictures, and their blueprints into TA units with Forged
  Alliance's own numbers, scripts that aim their turrets and build, and the four factions'
  sides, build menus and wrecks; the computer players build and fight with them
  (docs/SUPCOM_UNITS.md).
- Supreme Commander: Forged Alliance's four factions in TA Reborn. With the game installed (GOG's or
  Steam's, or in a folder you choose), the Mods page's SUPREME COMMANDER… (or the FACTIONS tab of
  the Maps page's) counts the UEF's, the Cybran's, the Aeon's and the Seraphim's units and makes
  those of the factions you choose into the mod Supreme Commander factions, turned on: a side each
  to play in skirmish, against each other, the Arm and the Core. Their own sounds come later.
- A mod adds a side without replacing the game's side data: `gamedata/sidedata_<name>.tdf` adds
  its sides and computer players' build lists to the game's. See
  [docs/MODDING.md](docs/MODDING.md#sides-of-a-mods-own).
- Models can move by animations of their own (`objects3d/<name>.anims`): a walk played in step
  with the ground the unit covers, and deaths played where it falls, its wreck lying as the death
  ends. The Supreme Commander factions' Commanders, support Commanders, bots and walking
  experimentals now walk as in their game, and 93 of their units die as they do there (make the
  factions again in the launcher: it offers UPDATE). See
  [docs/MODDING.md](docs/MODDING.md#models-that-move-by-clips-of-their-own).
- The Supreme Commander factions' nukes fly at TA's nukes' speed at least: they left their silo
  at a crawl and took a minute to cross a big map. Their wrecks, their units' own models, are
  drawn burnt out, sooted and without their player's colour, as TA's wrecks are painted.
- A mod's units carry up to eight weapons, `Weapon1` to `Weapon8`: the fourth to the eighth aim
  and fire through the numbered script functions (`AimWeapon4`, `QueryWeapon4`, `FireWeapon4`...),
  each with its own bad targets (`BadTargetCategory4`...). The Supreme Commander factions' 23 units
  with more than three weapons now fire them all: the Fatboy, the CZAR, the Monkeylord and the
  battleships among them (make the factions again in the launcher: it offers UPDATE). See
  [docs/MODDING.md](docs/MODDING.md#units-weapons-and-features).
- **RANGES** (Interface, in the game's options and the launcher's settings) chooses what the
  selected units, the building being placed and the unit under the pointer show of their reach,
  on the battlefield and the minimap: everything (weapons, sight, radar, sonar, jammers and
  missile defence), their radar, sonar and jammers only, or nothing. Alt+O steps through them in
  battle (the key can be changed under Controls).
- The launcher's Settings have **ENABLE EXPERIMENTAL FEATURES** (under LAUNCHER, off by default).
  Features still being tested ship with it off, so testers can try them before they become a
  normal part of the game. With it on, they show in the launcher, each with an EXPERIMENTAL tag.
  The Supreme Commander import is the first: its SUPREME COMMANDER… buttons on the Maps and Mods
  pages, and the Mods page's UPDATE… for what it made, show only with the setting on. Maps and
  factions imported before stay installed and play as any mod, and an import already under way
  can still be watched to its end.
- The modern interface's build menus tell where each unit goes by the ground behind its picture,
  as Supreme Commander: Forged Alliance's do: grass for land, water for the sea, the two split on
  the diagonal for hovercraft, amphibians and what can stand on land or out in the water, sky for
  aircraft (the plants that make them stand on grass). Each tab, and a factory's list, now puts land first, then
  what goes on both, then the sea's, then aircraft, keeping TA's order within each; so do the
  radial menu's rings of buildings and units. The classic interface keeps TA's pages and pictures,
  and the Supreme Commander factions' pictures keep their own game's frames.
- Computer players have personas, as Forged Alliance's had, and play the whole game. Each
  computer seat of a skirmish or a lobby now shows its difficulty plainly, EASY, NORMAL or HARD
  under the seat, and a persona beside it: Balanced, Rush (attacks early and often), Turtle
  (towers, heavy defences, long-range guns), Tech (up the tech tree fast: its factories' and
  extractors' upgrades and its commander's engineering suites sooner, a Rush's later), Air, Naval
  or Random;
  saved games, replays and multiplayer keep the choice, and the battle names it ("AI (Hard,
  Rush)"). On a long game they now put up anti-nuclear defences once they find a silo, nuclear
  silos, heavy defences, long-range guns that shell the bases they have found (the Big Bertha,
  the Intimidator), experimentals (the Core's Krogoth Gantry, Forged Alliance's) and more of the
  top tier as their economy grows (more advanced factories, upgraded where a factory upgrades,
  as the Supreme Commander factions' do); Easy stays gentle. And they clear wreckage out of their way:
  a pass shut by wrecks (Last Stand's, or a skirmish's) is reclaimed by their constructors, the
  Commander too when it is near and safe, or broken up by their army's guns, and a scenario's
  waves break up the wrecks that shut their way instead of piling up behind them.

### Changed
- The modern interface's DETAILS tell what the selection makes and uses of metal and energy a
  second, as the classic interface's unit bar does: a metal extractor the metal it mines, a power
  plant its energy, the Commander both, a factory at work what it spends; several selected, all of
  them together. A factory with a queue or a constructor with plans shows them under its queue.
- While a building is being placed, the cells of the ground it will take show as in TA, under its
  ghost and under each site of a row or block being dragged out: each cell green where the building
  can stand and red where it cannot (a tree, a rock, another building, water, a slope too steep),
  blue and orange with the colour-blind marks, in both interfaces and both cameras, laid over the
  ground and the sea, and gone once the building is put down. No grid is drawn over the cells or
  the ground round them. The squares round the plans that Shift shows follow the ground the same
  way.
- Over the minimap the cursor says what an order given there would do: over an enemy's mark that
  the selection would attack with a right-click, or that the order waiting for its click would aim
  at, it turns into the attack sight (the air-strike sight for bombers), as over the battlefield,
  and the mark is lit and ringed in red round the sight; the same for a unit of ours to guard,
  repair or load.

### Fixed
- Selecting a unit that reaches far, such as TA: Escalation's Shaper (radar 13,440, jammer
  2,688) or a mod's long-range radar, slowed the game down, froze it for a while or crashed it,
  worse the closer the camera: its rims were laid out far beyond the screen and dashed all along,
  up to hundreds of thousands of dashes a frame. Only the part of a rim in view is drawn
  now, whatever its reach (the Shaper's ranges from 13 ms of a frame to 0.1 ms), and the rims follow
  the ground more closely.
- In TA: Escalation, construction planes landed on a flying carrier (or any unit resting on a
  bigger one) were hard to click: the carrier took the click. A click on the plane now selects
  the plane; anywhere else on the carrier, the carrier.
- TA: Escalation's repair tower upgrades, which its air repair pads make ("Automatically repairs
  all nearby units"), did nothing. They now mend the damaged units of their side and its allies in
  their reach by themselves, the nearest first, aircraft too, whether their pad took them on or
  they stand beside it.
- Turning COMPANION SCREEN off in the options did nothing while the companion screen was open: it
  now closes at once, and turning it back on in a battle opens it again on your second display.
- The Supreme Commander factions play as Forged Alliance's (make the factions again in the
  launcher: it offers UPDATE). Their tech 2 and 3 factories, which the game makes only by
  upgrading the one below, are on their engineers' menus, so every unit can now be built, and the
  computer players climb the tiers to tech 3 (TA's own sides, whose factories stop at tech 2,
  play as before). Nukes, anti-nukes and tactical missiles are built one at a time at their price
  (a nuke 12,000 metal and 1,350,000 energy over five minutes); a nuke flies high and comes down
  on its target, a tactical missile at TA's tactical missiles' height. Missile defences take what
  they do in the game: an anti-nuke the nukes, a tactical missile defence or a ship's point
  defence the tactical missiles, and their tactical missiles no longer set off the nuclear
  launch warnings. Anti-air homes on its aircraft, flak bursts over its area, and aircraft gather
  speed, turn and attack as theirs do (only gunships hover to attack). Every weapon deals the
  game's own damage a second, its racks, muzzles, beams, damage over time and splitting shells
  counted. Upkeep is paid only for what TA Reborn plays (no shields yet: the Fatboy's costs
  nothing), weapons and stealth a unit gets only from an enhancement or a toggle are left out,
  hydrocarbon plants stand on the maps' vents, amphibians reach the deepest sea bed, ships
  stand on footprints of their size and leave wrecks that block nothing, the Fire Beetle blows
  itself up among its enemies, engineering stations help build and air staging repairs
  aircraft. Ground weapons take on aircraft last, Commanders keep their guns still while they
  build, walks loop without a jump and the units mend themselves at the game's rate. For mods:
  TA's `interceptor` and `targetable` are now read as classes, as the Spring engine reads them,
  so a mod's missile defences can take different missiles, and a missile defence fires once a
  missile is within its range (TA's own all say 1 and reach across its maps: its nukes and
  anti-nukes play as before; see [docs/MODDING.md](docs/MODDING.md#units-weapons-and-features)).
- The Targeting Facility (Arm and Core, "Automatic Radar Targeting") did nothing. While one of
  yours is finished and switched on, your units set to fire at will now shoot at what your radar
  shows of the enemy as well as at what they see: a Big Bertha shells a radar contact across the
  map. It works as a radar does: short of the energy it uses (1,250 a second), it stops. Units set
  to hold fire (a Big Bertha as it is built) still hold it, and an ally's facility directs its own
  units only.
- Submarines fired at the floating missile towers, the Defender - NS and the Stinger, without ever
  hitting them: their torpedoes ran under the towers. Torpedoes now hit whatever reaches into the
  water where it meets the water (ships, towers and other buildings on the water, units wading or
  standing on the sea bed), climb to their target's depth as they leave the tube instead of
  running into the sea bed rising to the shallows, and run as far as their weapon's range (most
  gave out after 300 px, the advanced torpedo launchers' long before their 600 and 650).
- Skeeters, Searchers and every other unit whose weapons cannot go under the water shot at
  underwater metal extractors (and other underwater buildings) whose tops stood out of shallow
  water, and an order to attack something wholly under the water had them follow it for nothing.
  What is wholly under the water, underwater buildings wherever they stand, is now left to
  torpedoes and depth charges: other weapons never fire at it, and an attack order on it ends at
  once. Like submarines, an enemy's underwater buildings are seen only where sonar reaches them. A
  destroyer sent at a submarine closes to its depth charges' reach instead of stopping at
  its guns'. Units partly out of the water, such as an amphibious K-bot in the shallows, are shot
  where they stand out of it and hit, where the shot used to go off on the water in front of them.
- On an attack order, the Skeeter's and the Searcher's missiles followed the order on to boats
  they are meant to leave for last. A second or third weapon whose own target list puts the
  ordered target last (these missiles, the Panther's and the missile ships' anti-air missiles, the
  Phoenix's and the Hurricane's anti-air lasers, the Doomsday Machine's light laser, the
  destroyers' and cruisers' depth charges and others) now keeps choosing its own targets, aircraft
  first (submarines for depth charges), else the nearest enemy, while the main weapon fires as
  ordered; a Skeeter sent at a boat closes to its laser's reach to do so.
- Orders given while the battle was paused did not show until it went on. Routes, waypoints and
  targets, a constructor's plans, a factory's queue and the route its units take, standing orders
  and switches now show the moment they are given, in multiplayer too, and the interface goes by
  them (a second building queued after the first, Shift taking one back). The battle still takes
  them at its next tick, so replays, saved games and every player's game play them as before.
- The modern interface's ON/OFF button said ON for a selection of metal makers (or radar towers,
  or solar collectors) some on and some off. It now says ON/OFF, its lamp half lit, as the classic
  interface shows both, and a press turns them all off when the first is on and all on otherwise,
  as the classic button and the X key do.
- A unit being built in a factory stood still while the factory's pad turned under it. As in TA,
  it now turns with the pad (the plants, labs and aircraft plants spin it while they build) and
  is finished facing the way the pad left it.
- The Commander now heals itself over time as in TA: 100 hit points every 27 seconds (its
  `HealTime`), up to full health, at no cost.
- Wrecks all lay lined up north to south, whichever way their units had faced. A wreck now lies
  as its unit faced when it died, in every view.
- Reclaiming a wreck gives metal only, as in TA, even where a mod's wreck says it holds energy;
  rocks and trees give what their files say.
- The Supreme Commander factions, and any mod's models with paint or animations of their own: the
  classic interface showed their sides no metal or energy bars, figures or logo (a side that lays
  out nothing takes the boxes of a side in the same panels, else the first side's); a wreck left
  in its death's last pose dropped into the ground as it appeared, and the dying unit turned into
  its dark wreck in one frame (it now fades into it); a texture claiming endless mip levels froze
  the game for seconds, and paint that is not 512 × 512 block-compressed was decoded on the frame,
  stalling it (it is now made on workers, the model in its colours on average meanwhile); the
  paint grows in steps of 32 materials, is let go when the next battle starts, and where the
  graphics card has no room left the rest is drawn in its colours on average; a surface that does
  not fit its model leaves it drawn as TA draws it, without seams along every triangle; a broken
  animation file is told in the log and a clip that does not fit is left out alone; a far model
  no longer swaps back and forth at the edge of its distance; the cockpit shows every weapon, those
  alike as one ("Gauss Cannon x4"); the map editor draws their wrecks in their paint. The mod check
  now reads DDS textures' mip levels and texels, notes paint that is made again as it is read, and
  checks far models' pieces, that surfaces name DDS textures, and each clip.
- Supreme Commander maps look and play more as in their game (make them again: the launcher
  offers to update maps made before). The ground is lit as the game's own terrain shader lights
  it: slopes facing away from the sun were painted black, and maps under a coloured sun took its
  tint (Seraphim Glaciers came out cream, not lavender); the colours of maps twice as wide as
  they are deep are matched to the game's picture of them. The cities' fences and street lights
  no longer stand as palm trees across Flooded Strip Mine and Haven Reef, nor their buses, cars
  and docks as rocks worth 150 metal, and the Cybran's wall segments are walls. A destroyed rock
  no longer cracks into a larger, richer one. Every mass point now takes an extractor, a script's
  call commented out no longer cuts a map down, and a map with a single start is refused. Shared
  tiles meet more smoothly, and the largest maps are made in about a minute with under 1 GB of
  memory (Crossfire Canal took 4 minutes and 4.4 GB). A game whose folders are reached through a
  junction or a link is found.
- The launcher's Supreme Commander dialog, opened again from the Mods page, showed its MAPS tab's
  maps as dark squares, still marked as they were (IMPORTED after REMOVE MAP PACK). Each tab now
  looks for the game again whenever it is shown after the dialog was closed, the factions' too
  while they are being made; and once the map pack is removed, the game's maps are chosen again
  rather than IMPORT 0 MAPS.
- A Supreme Commander import was out of sight once its dialog was closed or showed the other tab.
  It now has its place in the launcher's footer, how far it has got, a click opening the dialog
  at its tab; the dialog opens at the tab whose import is under way; its CLOSE says the import goes
  on; and the other tab says when it has ended.
- UPDATE NOW and INSTALL NOW did not wait for a Supreme Commander import: Setup closed the launcher
  in the middle of one, losing its work. The update now waits for it, as for a mod being installed.
- The Supreme Commander maps and factions made by an older TA Reborn were marked UPDATE only in
  their dialog. The Mods page marks them too (their card, the UPDATES filter and the count on the
  rail), with UPDATE… to make them again.
- A factions import cut short (the launcher killed, the power gone) left about 400 MB behind for
  good; it is now cleared at the next start, as a maps import's is.
- A maps import that could not write a map (the disk full) threw away every map it had made. It
  now checks there is room on the disk before it starts, says what went wrong against that map,
  and installs the maps made so far; and it keeps the maps already in the pack without copying
  them (up to 1.2 GB), so it needs little more room than the maps it makes. The factions' import
  checks the room first too.
- Importing replaced another mod of the same id as the map pack or the factions' mod, its files
  deleted, without a word: it now asks first, as installing a package over a mod does. The
  imports find the pack and the factions' mod wherever the launcher finds mods (one kept in the
  extra mods folder is made again there, and none is made behind a copy in TA Reborn's program
  folder), and the factions' mod can no longer be removed or replaced while it is being made, nor
  checked while an import replaces it.
- CHANGE FOLDER… with a folder that does not hold Forged Alliance said so in a notice hidden under
  the dialog. The folder is now looked through without holding the window up and what it holds is
  said in the dialog; the original Supreme Commander is told apart from Forged Alliance (taken
  first where a folder holds both); and the folder chosen, or the copy switched to (GOG's or
  Steam's), is kept for the next start.
- In the Supreme Commander dialog: STOP AFTER THIS MAP shows it was pressed, the maps' import says
  what it is doing (reading the games' files, making a map, installing them) and STOP is greyed
  while it installs, as the factions' is, with why; why IMPORT cannot be pressed is written beside
  it; the dialog is as tall on either tab, its tabs stay in place, and the maps' list ends between
  two rows instead of leaving an empty band; Shift+Tab and a gamepad go back up the list; one map
  or one faction is told as one, and none chosen as none; the units that could not be made are
  named; the "Still to come" line is up to date; and an error from the system is said once.
- The Supreme Commander factions look as they do in their game (make the factions again in the
  launcher: it offers UPDATE). Their paint was drawn about half as bright as their game lights it,
  the UEF's and the Cybran's units dark as if unpainted, and a selected Commander was a pale haze
  the ground seemed to show through; their metal now has its game's broad sheen, and the player's
  colour is as bright as on TA's units. Their build pictures are their game's own build icons in
  the modern interface too (a mass extractor's was a dark shape, drawn before its paint was read),
  without the white edge each had; the classic interface shows their build menus (it showed none),
  laid out as the pages of the side whose panels they wear. Their buildings stand on footprints as
  wide as what of them meets the ground (a point defence's was a quarter of its turret's: on a
  hillside it ran into the ground beside it, and neighbours were built into it) and on slopes no
  steeper than TA's buildings take.

## 1.0.7 — 2026-11-16

Mods can present themselves in the launcher with a banner, an animated preview, an icon and
screenshots, theme the battle's interface in colours and pictures of their own, and name the mods
they cannot be played with and the oldest TA Reborn they need. Trees and shores no longer flicker
for a few seconds after the camera moves, and in TA's own view metal extractors stand whole on the
Supreme Commander maps' deposits. A turret turns to an enemy in reach rather than holding fire on
one just out of it, and every page of the launcher had a QA pass.

### Added
- Mods present themselves in the launcher's library with pictures of their own, named in their
  `mod.toml`'s new `[media]`: a banner (their card, and the top of their page), an animated GIF of
  the mod in play (played in the banner on their page, and on their card while the pointer rests
  on it), an icon beside their name, and screenshots on their page that open on the whole window.
  A mod installed from a file or a folder now looks as one from the catalogue does. `tags` find a
  mod in the library and show on its page, and `[links]` (and `source`) are links there. The
  installer keeps a mod's `media` folder and the pictures its manifest names; the mod check tells
  under PRESENTATION what would not show as meant (notes: a mod's badge is how it plays). See
  [docs/MODDING.md](docs/MODDING.md#presenting-a-mod-in-the-launcher) and the
  [example mod](docs/examples/example-mod).
- Mods can theme the battle's interface: a `[theme]` in their `mod.toml` draws the HUD, modern
  and classic, in colours of their own (an accent, text, panels, the metal and energy bars, health
  and warnings, a side's own over the rest), with pictures of their own behind the modern HUD's
  plates and top bar and a font for its titles (fitted to the HUD's lines); the classic HUD keeps
  TA's art (a mod's interface files change it) and takes the theme's lettering. The battle's menus,
  dialogs and result pages, the loading screens and the cockpit keep TA Reborn's own look. The
  last mod in the load order with a theme gives it; MODS' INTERFACE THEMES in the Interface options
  turns them off. The launcher shows a
  mod's theme on its page, and the mod check tells what would not draw as meant. Without a theme
  the HUD is drawn as before, to the pixel. See
  [docs/MODDING.md](docs/MODDING.md#theming-the-interface).
- A mod's `mod.toml` can name the mods it must not be on with (`conflicts`) and the oldest TA
  Reborn it plays in (`requires_reborn`): with a conflicting mod on, or in an older TA Reborn, the
  load order does not resolve, and the launcher and the game say why and what to do (its card
  shows a red lamp when it needs a newer TA Reborn).
- `ta-tools mod-new <folder>` makes a new mod's folder: a `mod.toml` naming it, every other key
  written out and commented, a `media` folder and a read-me of what goes where.
- The mod check reads a mod's `mod.toml` as TA Reborn reads it and tells what is read otherwise
  than written: a key it does not know (with the key likely meant, `depends` for `depend`), a key
  written below a `[table]` line, which TOML takes for that table's (a `requires_reborn` after
  `[media]` is never read), a value of the wrong kind, one text where a list is wanted. A key that
  decides what the game mounts, misplaced or mistyped, is a warning: the mod is mounted as if it
  were not given.
- When the load order does not resolve, LOAD ORDER offers to turn off what stops it: a mod that
  needs one not installed or a newer TA Reborn, or either of two that cannot be on together.

### Changed
- A `mod.toml` is read more forgivingly: a value of the wrong kind in what only presents the mod
  (its version, description, authors, tags, pictures, links or theme) is left out and the rest
  read, where the whole mod was left out; one text where a list is wanted is a list of that one
  (`tags = "units"`, `depends = "ship-hulls"`). What decides whether it is mounted is read as
  strictly as before.
- Installing a mod, the launcher and `ta-tools mod-install` keep its `mod.toml` as written,
  comments and keys this TA Reborn does not know too, changing only what the install sets; the map
  editor, saving a map as a mod again, does the same and keeps the map's other authors.

### Fixed
- Trees standing side by side in a wood traded places for a second or two after every pan or zoom
  (the perspective camera): drawn as far from the eye as each other, which was in front came down to
  rounding while the camera came to rest. Each tree's painting now keeps its place in front of or
  behind its neighbours, and the camera comes to rest a moment after a move instead of creeping on
  for seconds.
- A battle started from the menu (a new skirmish, a saved game or replay opened there, a lesson,
  a multiplayer game) and the map editor kept the lens of the menu's film: its field of view,
  its roll and a near plane a few units in front of the camera. Zoomed out over the battlefield
  that left the depth too coarse to tell things apart, and for a few seconds after every pan or
  zoom the trees in a wood traded places and the water along the shores streaked white (a battle
  started straight away, or a saved game resumed from the launcher, never had it). Every battle now
  starts with the game's own camera.
- In the classic camera, what lies on the ground (metal deposits laid as features, scorch marks,
  painted shadows) was drawn over the lower part of what stood on it: a metal extractor or moho
  mine built on one of the Supreme Commander maps' deposits showed only its arms, and a tank on a
  scorch mark sank under it. There, as in TA, the ground and what lies on it are drawn first.
- Installing a mod failed when its manifest named a file in one of TA's folders in other capitals
  than the disk's (`Fonts/hud.ttf` for `fonts/hud.ttf`), when its content folder was called `Base`
  or `Reborn`, when the package's file name made an id the launcher refuses (longer than 64
  letters, `base.zip`) though the package names its own, and when it held only a `mod.toml` that
  blanks archives of the original game. A manifest that does not read is named by its place in the
  package, with what TOML found.
- The map editor saving a map as a mod: a save cut off between its two steps (by an antivirus, a
  crash) could leave the map in a hidden backup folder; the launcher puts it back at its start,
  and the editor at its next save. A `mod.toml` edited by hand that did not read made the editor
  say the folder was not its own: it now says what does not read.
- The launcher checked a mod again at every start when the check stopped at its own limits (a very
  large mod) or found nothing of it to read: such a report is now kept for the same content, as a
  complete one is (a cancelled check never is). The check of the original game without the mod is
  no longer redone when a mod it depends on changes only its name, description, pictures or
  theme.
- A mod's check that could not mount the mod with what it needs said so in English only, with
  advice that did not fit: mods needing each other in a circle, a mod that cannot be on with
  another it is mounted with, and one that needs a newer TA Reborn each have words of their own,
  in the player's language, and what to do, in the launcher and in `ta-tools validate-mod` alike.
- `ta-tools validate-mod` lists its findings in the launcher's order.
- Names listed together on the Mods page ("by …", "requires …") are joined as the player's
  language joins them.
- A turret whose target had moved just out of its reach kept it, held fire and passed over
  another enemy it could hit; it now turns to one in reach, and fires on the first again the moment
  it comes back. Units on attack-move or patrol kept stopping short of a target their weapons could
  not reach yet: they now close until they can fire. An attack order keeps its target as before.
- The launcher, after a QA pass over every page:
  - RESTORE DEFAULTS under Graphics, and RESET ALL SETTINGS, wiped the unit skins chosen on the
    Skins page and said the graphics card had no ray tracing: they keep them now.
  - A damaged profile of another commander stopped every profile from being edited, created or
    renamed, with no way to remove it: it is listed apart, with OPEN FOLDER and MOVE TO RECYCLE
    BIN, and holds nothing else up. A damaged service record (the career file) kept PLAY from
    starting while the Play page said all was well: the Play page and the profile now say so, and
    START A FRESH CAREER sets the damaged file aside (it is kept) and begins anew.
  - Saving an edited skin could fail every time ("destination already exists"); every visit to
    the Skins page read the whole game again; the pattern tiles were redrawn while a slider was
    dragged, holding up the window; the colour picker's hex field could not be typed into.
    Importing a skin you already have offers REPLACE or KEEP BOTH.
  - A game that restarted itself with a saved battle's mods and then crashed was never
    reported; a game that could not start showed a developer's instruction and was not logged;
    the launcher's music kept it redrawing four times a second; "UPDATED TO" showed on a first
    install when the game had been started first.
  - At large interface scales the page list hid SETTINGS, BENCHMARK and ABOUT, and at window
    heights of 640 to 680 points (a 1080p laptop at 150%) PLAY covered ABOUT: every page is in
    reach now. Turning SEASONAL EFFECTS off in the game's Options was undone when the game closed.
    Saving the settings no longer holds up the window, and a rare crash of the footer's "saved"
    timer is gone.
  - The Supreme Commander import's dialog copied every map picture twice a frame (40 ms a frame
    with 450 maps), chose every map not imported after an import, and its failures went unsaid
    once it was closed; closing the launcher while maps were being looked through was refused. A
    map whose terrain cannot be read is no longer offered to play.
  - Screen readers hear the notices, the Play page's state and headings, and the editors' and
    pickers' controls; the gamepad's first press on the Play page reaches PLAY, not the website;
    shortcuts name the keys as the platform and the language do (Ctrl, Strg, ⌘).
  - Messages that were in English only, or raw technical errors, are in the player's language.

## 1.0.6 — 2026-11-15

NVIDIA's graphics driver has more room on the game's main thread, after crashes on some cards, and
with orders on the right button a click no longer turns the 3D view. Orders on the minimap aim at
the units marked there, Shift and a click on a queued reclaim or move takes it back, and the economy
shows by how much you outspend your income. Reclaiming, the D-gun, fire at will and capturing work
more as they do in TA, and edge scrolling keeps working once a battle has loaded.

### Added
- Shift and a click on an order already queued takes it back, as a building put down again on
  its own plan does: a reclaim of a wreck, rock, tree or unit already queued for reclaiming, or a
  move to within a waypoint's mark of one already set (a group's moves there go together).
- A contributing guide, [CONTRIBUTING.md](CONTRIBUTING.md): the project's ground rules, which
  version to bump for which change, tests, the changelog, and how a pull request is written and
  reviewed. The pull request template follows it.
- Orders on the minimap aim at the units marked on it. A right-click on an enemy's mark, in sight
  or on radar, attacks it, and an armed command takes its own kind of unit there: Attack and
  Capture an enemy, Guard, Repair, Load and Reclaim one of yours. A right-click among your own
  units' marks still moves there.

### Fixed
- With a store run dry, the metal or energy used showed only what came in (+8.4 / -8.4), however
  much more was being asked for. The use shown is now what builders, upkeep, cloaks and weapons
  ask for (+8.4 / -20), so you see by how much you outspend your income.
- Edge scrolling stopped working once a battle had loaded, or the profile or career window had
  been open, until the cursor left the window and came back, which in full screen on a single
  display it never could. Any move of the cursor now brings it back. It no longer scrolls while a
  drag is carried out of the window, or while a slider or a scroll bar is dragged to the edge of
  the screen.
- Units and defences on fire at will fired at enemies in the fog of war that radar or sonar
  alone showed, which made long-range guns stronger than their cost. Fire at will, and return
  fire, now takes on only what your side sees; radar and sonar contacts are fired on when you
  order it. (Iron Rain's guns, which a radar post spots for, still shell what it shows.)
- The Commanders' D-gun passed through almost everything: it harmed only what its shot went
  right through, and a shot aimed down at a unit or at the ground went on under the ground
  beyond it. It now runs on along the ground or the water to the end of its flight, destroying
  every unit within its area of effect of its way (sparing those beside the Commander as it
  fires) and the trees, rocks and wrecks in its path; trees catch fire as often as TA's weapon
  file says.
- With orders on the right button, a right-click in the 3D view gave its order and turned the
  view a little as well, whenever the pointer shook. The view now turns only once a right-drag
  has gone further than a click's few pixels, and such a drag never gives an order.
- Reclaiming paid its metal a little at a time as the work went, so its income came at once and
  reclaiming was worth more than in TA. Now, as in TA, a wreck, rock or tree gives all of its
  metal and energy when it is reclaimed whole, and one of your own units its metal when it is
  gone.
- Capturing the most costly units took far longer than meant: a Commander needed 51 minutes to
  capture the Core's Galactic Gate. Capturing a unit still takes four times its cost in work,
  but never more than two minutes of a Commander's.
- The game could crash in the graphics driver on some NVIDIA cards ("the graphics driver
  (nvoglv64.dll) failed", the main thread out of stack): the driver does its work on the
  game's own threads, and Windows gives a program's main thread little room. The game's main
  thread and the one that loads a battle now have 16 MiB.

## 1.0.5 — 2026-11-14

Supreme Commander: Forged Alliance's maps can now be played in skirmish: the launcher makes them
into TA Reborn maps from your own copy of the game, GOG's or Steam's. Every map now shows where it
comes from, in skirmish, the lobby and the launcher, and the lists can show one origin at a time.
Mods install, update and are removed more safely, their compatibility report opens on an overview,
and Total Mayhem's, TA: Escalation's and TA: The Final Frontier's builders and build menus behave
more as in their own engines.

### Added
- Supreme Commander: Forged Alliance's maps in TA Reborn. With the game installed (GOG's or Steam's,
  or in a folder you choose), the Maps page's SUPREME COMMANDER… lists its skirmish maps, and your
  own downloaded and Forged Alliance Forever maps, with the game's pictures of them, and makes the
  ones you choose into TA Reborn maps on your computer, from your copy of the game. Their land, the
  ground as the game paints it, their cliffs (which still stop tanks however low the land became),
  their forests (passable, as in the game) and rocks, their mass points (metal deposits), hydrocarbon
  points (geothermal vents) and starting places come with them, in a map pack shown in the map
  library and in skirmish. The computer players play them. See
  [docs/SUPCOM_MAPS.md](docs/SUPCOM_MAPS.md).
- `ta-tools supcom` makes Supreme Commander's maps into TA's, with pictures of each beside the
  game's own.
- Where each map comes from, in skirmish and in the multiplayer lobby: every map in the list is
  tagged TA, CC (Core Contingency), BT (Battle Tactics), REBORN, SUPCOM (made from Supreme
  Commander's) or MOD, its origin told in full under the pointer. The list shows the maps of one
  origin, or the expansions together, and puts them in order by name, by origin (each origin under
  its name) or by players; the search finds origins too, and a map at random is one of those shown.
- The launcher's map library names the game's own maps by where they come from (Total
  Annihilation, Core Contingency, Battle Tactics), for its SOURCE filter and order, and marks the
  maps made from Supreme Commander's with a SUPREME COMMANDER ribbon and a note in their details.
- With more than one copy of Supreme Commander: Forged Alliance installed (GOG's and Steam's),
  the import shows each, to choose the one it reads; they make the same maps.
- A mod's compatibility report now opens on an OVERVIEW: what the check found, in a word and a
  sentence, with its errors, warnings and notes, each a way into those findings; what the mod
  holds; the findings to fix first; and what the project saw of it in play. A mod's details in
  the library show the check in brief, under COMPATIBILITY.
- The mod check tells how TA Reborn plays what a mod uses of TA's later engines, and of what TA
  left to its own: the computer players' build lists (TA 3.1's `[CANBUILD]`), side panels laid
  out for a 768-pixel screen, build buttons sharing a place or taking several, TA 3.1's script
  questions about units, weapon IDs past 255, and sides and campaigns of its own, all played;
  TA's own AI profiles and the programs a mod brings, not used. The copied report and `ta-tools
  validate-mod` give it too.
- A guide to mods, [docs/MODDING.md](docs/MODDING.md): for players, getting mods, the load order,
  updates, the compatibility report, saved games and multiplayer, where things live and what to do
  when something goes wrong; for mod makers, the layout TA Reborn reads, the `mod.toml` manifest,
  how mods are layered, what TA Reborn plays of TA's later engines, and checking and testing a mod.

### Changed
- In the report's FINDINGS, three or more findings of one check with one fix are one card: the
  first three, the rest a click away, and the fix they share. Each finding takes less room, its
  severity beside its words and HOW TO FIX beside where it is.

### Fixed
- The mod check said units made for the computer players alone had no build picture, though no
  menu shows them (TA: The Final Frontier's AI units), and called their entries in the computer
  players' lists build options. Those lists are now told as the computer players'.
- On Windows, once the Maps page had been opened, updating, replacing or removing a mod kept in an
  archive failed for the rest of the session ("Access is denied"): the map library kept the mods'
  archives open. The launcher now lets go of them before an install or a removal, and stops a check
  reading a mod before it is removed.
- An update stopped while the version it replaced was being deleted (the launcher closed, the power
  cut) could leave that version half deleted under the name kept for it, and every later install of
  the mod was refused. A version replaced is now moved out of the way before it is deleted, and what
  is left of one is cleared at the next start.
- On Linux and macOS, REMOVE deleted a mod (or a skin, a map pack, a profile) for good, though the
  launcher said it went to the Recycle Bin. It now goes to the trash; where it cannot, it stays
  where it was.
- Without 7-Zip, a package named in letters outside Windows' code page (Cyrillic on a Western
  Windows, say), or unpacked in a Windows user folder named so, did not unpack with Windows' own
  `tar`. It now does.
- A package of more than 100,000 files was refused only after minutes of unpacking. It is now
  refused from its list of contents, before anything is unpacked.
- A package whose own `mod.toml` names a mod installed under another name took that mod's place
  without asking, its files deleted for good. The launcher now asks first, as for a package named
  like the installed mod.
- Files marked read-only, as files from a CD often are, could not be written to the disk before an
  update took the installed copy's place, nor replaced by the next update. The mark is now cleared.
- A mod with the id `base` or `reborn` was taken for the original game's content or TA Reborn's
  own (the map library listed its maps as theirs). Such an id is now refused, with what to do.
- On Linux, a manifest named `Mod.toml` or `MOD.TOML` was not read, so the mod had another id there
  and lost its dependencies. It is now found in any case.
- On Linux and macOS, opening the launcher a second time could delete a mod download the first one
  had been making for more than ten minutes. A working folder in use is now left alone.
- The digest of a mod's files kept by saved games and replays covered its documents too, so an
  edited read-me file made them say the mod's files had changed. It now covers the files the game
  reads; records made before still know the same copy.
- A package's folder of documents (`Docs/`, `Documentation/`) was left out of the installed mod.
  Its documents now go into the mod's `docs/` with the rest, and `.nfo` and `.docx` files count as
  documents.
- A mod added from Total Annihilation's folder, whose version is unknown, had UPDATE in its menu
  but not in its details. The details now offer it too.
- `ta-tools mod-install` installed ids longer than the launcher's 64 letters, and passed over a
  package's `mod.toml` that did not read. It now refuses both, as the launcher does. A manifest's
  `[rename]` entries must map a folder of the mod's own to one of TA's folders, or the manifest
  does not read.
- Total Mayhem's construction units (kbots, vehicles, hovercraft and ships) stood still at a
  building ordered while their nano arm was still out from the job before, and never built it:
  it had to be ordered again once the arm had folded away, four or five seconds after a job.
  They now build it at once. As in Total Annihilation, a builder is ready to build when its
  script says so, also between jobs.
- TA: Escalation's Guardian was pictured on a tall red column in the build menu, on its card and
  on its page of facts: the skirt its model reaches 73 high under the ground with, to close the
  gap under it on a slope. Pictures of units that stand on land now leave out what is under the
  ground, as a battle's ground hides it. The skins page's previews too.
- The building being placed, and those queued, were shown as their models are without their
  scripts, so a mod's building could look like another one until it was built: Total Mayhem's
  metal extractors carried the gun turret and the parts of their upgrade, which their scripts
  hide. A building being placed is now shown as it will stand once built, its script having set
  it up: Total Mayhem's long-range guns (Big Bertha, Vulcan, Dora, Intimidator, Buzzsaw and
  Nator) with their guns turned the way the variant chosen faces.
- Buildings that build only their own upgrade, such as TA: Escalation's Guardian and Total
  Mayhem's geothermal plants, were listed as factories: on the build menu's FACTORY tab and in
  the FACTORIES group of the forces panel, with their idle count. They are now with the defences
  or the economy, as what they are.
- Total Mayhem's constructors listed the same building several times. The mod lays one
  place of its build pages out for several variants of a building: its long-range guns (Big
  Bertha, Vulcan, Dora, Intimidator, Buzzsaw, Nator) come in four, one for each way the gun
  faces, round one picture, the side of the picture clicked being the way it faces; its hover
  plants in two halves, for land and for the sea. Each variant took a place of its own, the
  same picture again and again, and in the classic interface they pushed the buildings after
  them (a metal maker among them) onto other pages. Such a place is now one picture, as in the
  mod's own engine: the zone pointed at stands out, the picture in the modern interface turns
  to show that variant (its gun facing that way), and a click builds it. The classic
  interface also keeps the mod's big buttons over several places (a Krogoth's) as they are.
- Mods' build menus offered units made for their computer players alone, beside the ones they
  stand for. TA: The Final Frontier's command cruiser offered 26 buildings for its 11: an AI
  solar collector, extractor, labs and plants beside each of its own, and ground labs the space
  mod gives only its AI; Total Mayhem's and TA: Escalation's menus had such units too (95 and
  27 in all). These lists (the 3.1 patch's `[CANBUILD]` in `sidedata.tdf`) were TA's computer
  players', never on a player's menu: a menu is now the builder's own pages and the units the
  mod adds to them, as in TA, and the computer players still build their own units. A
  player's constructors on a duty build only what their menus offer.
- TA: Escalation's minelayer submarines and spies did not offer their mines, and its decoy
  commander lacked the floating hover plant: their pages mark those buttons as build buttons
  but not as production, the other way to mark one. A build button marked either way is now
  on the menu.

## 1.0.4 — 2026-11-13

The launcher now works with a gamepad, the Steam Deck's controls included, and the first start on
a Steam Deck sets the game up for it. TA: Escalation, Total Mayhem and the other mods made for
TA's later engines now load however they were installed, show their whole build menus, and their
upgrades work. Damaged aircraft repair at pads by themselves, buildings clear the plants under
them, and the mod check judges mods as the game reads them, in the interface's language.

### Added
- The mod check's findings, and what to do about each, are shown in the interface's language,
  as is the rest of the mod's report. The copied report stays in English, for sharing with a
  mod's author.
- The launcher now works with a gamepad, the Steam Deck's controls included: the d-pad or left
  stick moves between controls, A uses them, B goes back, the bumpers turn the pages, the right
  stick moves the pointer and the triggers scroll. X opens a card's menu, Y the search, and View
  the list of keys and buttons, which now shows the controller's too.
- On Linux, `install.sh` also adds *TA Reborn (game only)* to the applications menu: added to
  Steam in place of the launcher, it starts the game straight away with the launcher's settings.
- The Steam Deck is recognised on the first start (by Steam's `SteamDeck=1`, the Deck's
  firmware, SteamOS or its graphics), and the game is set up for it: full screen at 1280 × 800
  with vertical sync, the interface at 125%, as large as the battle's panels allow on its
  screen, the launcher maximised, and the Medium graphics level, which suits the Deck's
  graphics. Whatever you change afterwards is kept.
- In SteamOS's Game Mode (and anywhere else inside gamescope) the launcher now fills the screen,
  drawn pixel for pixel instead of a window scaled up. On the desktop it stays a window, as you
  left it.
- On Linux the launcher now finds Total Annihilation where Heroic installed it, wherever that is
  (another folder, an SD card), as Heroic's own record says; and where GOG's installer or the CD,
  run through Steam as a non-Steam game, put it in that game's Proton prefix, in any Steam
  library. In Wine prefixes it now also looks in `Program Files`, and finds the CD's folders
  whatever the case of their names.
- The mod check now tells when a mod's scripts ask the engine for values TA Reborn does not
  answer, as mods made for later patches of TA's engine can: what such a script does with them
  may not happen as the mod intends. Total Mayhem and TA: Escalation ask for none it lacks.

### Changed
- On Linux, the Steam Deck and macOS, the interface's text is now set in Sofia Sans, a typeface
  close to Windows' Bahnschrift that comes with TA Reborn, instead of a thin fallback font. It
  has Cyrillic and Greek, so Russian and Ukrainian menus read in one typeface, in the letter
  forms those languages use.
- In the game's menus and dialogs, a control the d-pad moves to is scrolled into view, and the
  d-pad now leaves a text field (such as the options' search) instead of moving its cursor.
- On Linux the first start no longer sets every computer to the Medium graphics level. The
  game now picks the level from the graphics card it opens: High on a dedicated card, Medium on
  recent integrated graphics and the Steam Deck, Low on older integrated graphics.
- Choosing AUTO for the graphics level in the options now picks the level again the next time
  the game starts, and leaves the window as it is. Before, the window went back to full screen
  at the screen's size too.

### Fixed
- A building put over ferns, fronds or small stones (on lush and archipelago maps, among
  others) left them standing in it, their 3D models sticking out of the finished building. A
  building now clears its footprint of the plants, stones and scars lying loose there as its
  construction starts, as a mission's buildings do when they are placed. Wreckage keeps its
  metal under it, and the sea floor's anemones and corals stay.
- The mod check's report counted the whole game as the mod's: "6,128 files · 549 units" and "3
  parse/read failures" were the original game's with the mod's. It now gives the mod's own
  files, units, maps and sounds, and says how many files it was checked with.
- A mod changed by hand (a file edited in one of its folders) kept its old badge until the
  launcher was restarted or the mod was checked again by hand. Visiting the Mods page now
  notices the change and checks the mod again.
- The launcher's messages about a mod check that could not run, and the load order's problems
  (a manifest that does not read, two mods of one name in a folder, mods that need each other
  too deeply), were in English whatever the interface's language.
- With the classic interface, TA: Escalation, Total Mayhem and the other mods made for the
  patched engines of later years showed only four of a builder's buildings, the same two
  repeated down the panel, with no page arrows and no orders: most of the tech tree could not
  be reached. Their menus were made for a taller screen (768 pixels), with twelve buildings to
  a page and the orders under them, and were squeezed onto TA's 480. The side panel is now laid
  out on the screen a mod's menus were made for: every page with all twelve places, the arrows
  to turn them and the orders, as in the mods' own engines. TA's own menus are unchanged.
- TA: Escalation, Total Mayhem and the other mods made for patched engines did not load when
  dropped into a mods folder by hand (an archive alone, or a folder without the `mod.toml` the
  launcher writes): their units, menus and weapons are in folders of their own (`unitse`,
  `guim`, `weaponm`...), which were not read. TA: Escalation played as the original game, Total
  Mayhem without its menus or weapons. Such a mod's own folders are now found from what it holds,
  as the launcher's installer finds them.
- Mods installed into Total Annihilation's own folder, as their own installers had you do,
  were loaded as part of the original game: TA: Escalation's models and scripts took the place
  of TA's own units' while Escalation itself did not load, and Total Mayhem's units came
  without their menus or weapons. They are now left out of the original game, and the
  launcher's Mods page lists each one under IN YOUR TOTAL ANNIHILATION FOLDER: ADD AS A MOD
  adds it to your mods, its files linked from there (copied when the mods folder is on
  another drive) and the game's folder left as it is.
- Units' scripts asking TA 3.1's questions about other units (the range of unit ids, a unit's own id,
  another's player, how much of it is left to build, whether it is an ally) were told 0 to each.
  TA: Escalation asks them in most of its scripts and Total Mayhem for its upgrades (a geothermal
  plant finds its upgrade module by them), so what those scripts do never happened. They are now
  answered as TA 3.1 answered them. TA's own scripts never ask them: the original game plays as
  before.
- The upgrades of Total Mayhem and TA: Escalation can now be built, and they work. Total Mayhem's
  geothermal plants and moho mines, and TA: Escalation's towers, reactors, geothermal plants,
  Aegis and repair pads, offer an upgrade in their menus: some offered nothing to build, and the
  others started the upgrade and never finished it. Each now builds its upgrade and takes it on,
  with what it gives, as in the mods' own engines: Total Mayhem's geothermal plant then makes 400
  energy a second instead of 250 and is armoured, TA: Escalation's fusion reactors make 250 more.
  TA: Escalation's advanced and experimental labs make a Level 2 or Level 3 upgrade that stays on
  the lab's pad, and the units the lab makes after it come out at that level.
- Total Mayhem's moho mines and TA: Escalation's repair pads are switched on when they are
  built, as their files say. TA: Escalation's repair pads were switched off as soon as they were
  built, and repaired nothing.
- Buildings whose menus offer only their own upgrade, such as TA: Escalation's towers and
  reactors, were counted among your idle factories (IDLE FACTORIES on the top bar, and the
  coach's advice). They no longer are.
- Total Mayhem's fusion reactors made twice their energy, 2,100 a second instead of 1,050. A
  unit's energy use now counts only while it is switched on, as in Total Annihilation; TA's own
  units are unchanged.
- Total Mayhem's mines now cloak themselves while they wait, as their scripts ask.
- Core Contingency's mines now start cloaked, as their files say: the enemy sees one only when
  a unit comes within a few paces of it. Before, they could be seen from anywhere.
- On the Skins page, at some window widths and interface sizes, "Use the same skin for both
  sides" was squeezed into a column a letter wide, or the search and the skins below it went
  out of reach. It now goes on a line of its own when it does not fit beside the skins.
- Damaged aircraft never used repair pads unless sent to one. Aircraft on patrol, attack-move
  or an attack now break off when worn below two-thirds of their health, fly to the nearest
  free Air Repair Pad or carrier, however far, land on it and are repaired, then carry on with
  what they were doing. A pad takes one aircraft at a time: the others keep on with their
  mission until it is free, and an idle aircraft parked on a pad makes room for a damaged one.
  A new order calls the trip off. Idle aircraft, and aircraft only moved somewhere, still don't
  go looking for a pad.
- Repair pads also repaired aircraft parked on the ground beside them, and went on working
  switched off. They now repair only the aircraft landed on them, and a pad switched off takes
  no aircraft and repairs none.
- Thunder and Hurricane bombers sent to a repair pad flew on past it, landed on the ground
  beyond and were never repaired. They now come back and land on it.
- The Skins page's turning 3D preview stopped on its second frame; it turns again.
- The skin preview now draws on the same graphics card as the game. On a computer with
  integrated graphics beside its graphics card it drew on the integrated graphics, whose driver
  could crash the launcher.
- When the skin preview cannot draw, the Skins page no longer opens a new graphics device for
  every picture; Retry preview tries again.
- If the launcher crashes in a graphics driver, it now saves `launcher-crash.txt` naming the
  driver and says so, as the game does.
- Opening a skin whose scale has more than two decimals no longer marks it as changed.
- The mod check now judges the mods' upgrades as the game plays them. An upgrade module's
  footprint of none is no longer reported as a footprint the game changes, and a building that
  builds only its own upgrade modules is no longer told it lacks a nano-lathe. Menus count only
  for units that can build (Total Mayhem's and TA: Escalation's silos list missile buttons for
  their computer players, which build nothing), and buildings that build without TA's builder
  flag, such as Total Mayhem's geothermal plants, have their menus checked.
- A map whose terrain is missing is now a warning, not an error: the game and the launcher leave
  such a map out of their lists, and nothing else is affected. Total Mayhem lists 9 maps it does
  not ship, and was shown with errors for them.
- When one file names the same missing thing several times (a menu file naming a unit the mod
  does not ship, a builder at a time), the mod check now tells it once, listing who names it,
  and a model's missing textures are told together.
- The original game's own slips no longer count against a mod. A finding that is there without
  the mod, the same in the same place, is shown as inherited even when the mod uses what it is
  about or carries a copy of its file: Total Mayhem and TA: Escalation carry copies of TA's list
  of unit sounds, and the sounds missing from TA's own counted against them. With this and the
  fixes below, Total Mayhem's counted findings fall from 137 to 91, TA: Escalation's from 395
  to 223, each keeping its 4 real errors (units naming weapons the mod does not have).
- A mod that emptied a file its units still use (a model, a script, a sound) passed the mod check
  without a word. Such a file is now told where it is used: the game reads nothing from it.
- Files the game never reads, such as pictures among a mod's documents, are no longer decoded,
  so a mod is no longer marked with errors for them.
- The mod check no longer warns about data the game never acts on: a unit's faction and a menu
  list for a builder that does not exist are notes, and feature animations and sound keys the
  game never plays are not checked. Sounds are judged as the game's decoder reads them: TA's own
  honk and sing sounds, which play, are no longer reported as broken, and sounds the game cannot
  play (IMA ADPCM other than 4-bit, more than 32 channels, an Ogg file of an Opus stream, a
  Humongous sound block without its samples) are.
- A script instruction pointing past a piece, a variable or the end of its code is now a warning
  rather than an error: the game skips it.
- A mod whose check found nothing said "No findings match the filters or the search" in its
  report; it now says no issues were found. Fixes opened in a report no longer stay open on other
  findings after RUN AGAIN.
- When a folder or archive cannot be read during a mod check, the report now says so, instead of
  "Validation cancelled".
- An empty placeholder named like one of Battle Tactics' or Core Contingency's archives is no
  longer reported as unreadable on an install without them, and a link (a shortcut or a junction)
  inside a mod's or the game's folder no longer stops a mod check: it is skipped, as the game
  skips it.
- Mods are checked again after an update of TA Reborn, whose file readers may read them
  differently, and the report's scope line is now in the interface's language.
- The launcher only knew a game was running when it had started that game itself. With a game it
  had not started (one running when the launcher was opened, or one the game had started again
  with a battle's mods), the launcher would update, add or remove mods under it, start a second
  game, or run an update of TA Reborn over it. The game now marks that it is running, and the
  launcher waits for any game as it waits for its own.
- Installing a mod from a file named like one already installed (a mod folder of your own, or an
  archive of Total Mayhem that is not its tested release) replaced the installed copy without a
  word, its files removed for good. The launcher now asks first. A package that would go behind
  the copy in TA Reborn's own mods folder is refused, as an update of that copy is.
- Mods added from Total Annihilation's folder showed an update waiting that nothing could clear
  (TA: Escalation's "Updates waiting: 1"). An update now counts only where the launcher can
  install it, over a copy of a known version. The mod's details still offer UPDATE.
- WHAT IT CHANGES no longer says a mod added from Total Annihilation's folder takes the place of
  its own archives there.
- PLAY on a mod's card and USE ITS MODS no longer change the load order when the game does not
  start (another game running, an install under way, a mod missing one it needs).
- A drag in the load order let go while the order was out of sight no longer moves a mod the next
  time it is shown, and an install finishing during a drag no longer moves the wrong mod.
- The launcher no longer opens every archive in Total Annihilation's folder each time it visits
  the Mods and Maps pages or starts the game: it looks again only when the folder changes, so a
  folder holding many map packs no longer slows it down.
- The REMOVE question no longer promises a GET button for mods that are downloaded by hand.
- An update of TA Reborn asked for while a profile was being edited, or a skin had unsaved
  changes, said STARTING THE UPDATE… and waited without saying why. It now says what it waits for.
- Dropping a mod's file again while it installs now says to wait. The extra mods folder can no
  longer be set to Total Annihilation's own folder, where every one of TA's archives showed as a
  mod. The usual reasons a mod's package cannot be installed (no program to unpack it, an archive
  only partly unpacked, no TA content in it) are now in the interface's language.
- Updating a mod kept in the extra mods folder installed the new version in your own mods folder,
  leaving the old copy behind it as a second mod of the same name, which a later REMOVE brought
  back. A mod folder kept there is now updated where it is, and replacing it with a file of your
  own does the same (a mod that is a single archive is updated in your mods folder, as before).
- A power cut just after a mod's update could leave the new version half written with the
  previous one already gone. The new files are now on the disk before they take its place.
- REMOVE was offered for mods in TA Reborn's program folder, which only an administrator may
  change, and failed. It now says to remove them there. In the Mods page's folders that folder is
  now called the program folder: "game folder" means Total Annihilation's.
- Removing a mod, or turning it off, gave no warning when other mods need it. The REMOVE
  question now names them, and turning it off says they are not loaded without it. The load
  order offers GET for a missing mod that others need, where the catalogue can download it.
- The launcher no longer reads every mod without a manifest (a map pack dropped into the mods
  folder, an archive or a folder of loose files) again at each visit of the Mods and Maps pages:
  it reads one again only when it changes.

## 1.0.3 — 2026-11-12

Battles now end in dark clouds at the map's edge, and the camera zooms out no further than the
whole map. Units fire at lesser targets when nothing better is in range, bombers bomb on patrol,
ships are built at the surface, construction aircraft sway as in TA, and aircraft circle over
the sea instead of stacking up.

### Changed
- In battles, the world beyond the map's edges is now a sea of dark clouds below the map, so
  the battlefield stands out, instead of land and sea carried on to the horizon. Zoomed out,
  that land filled most of the screen and shimmered. The map editor shows the clouds too; the
  menu's film, the credits and staged scenes keep the landscape.
- The battle camera now zooms out only until the whole map is in view, and zoomed out that far
  it keeps the map in view rather than the dark beyond it. On the largest maps it zooms out as
  far as before, and now the same on every screen: a 4K screen used to see twice as far.
- Fire at will: units now fire at their "bad targets" when nothing better is in range, rather
  than never. Missile towers fire on tanks when no aircraft are about, a destroyer's depth
  charges take on an amphibious tank under the water, and a scout ship's missiles a boat. A
  unit firing at a bad target turns to a better one as soon as one comes into range, and units
  still chase only what they are meant for. An attack order works as before.
- `+shootall` in the chat now does what it did in TA: every weapon of your units fires at every
  enemy in range alike, nearest first. Type it again to turn it off.
- Construction left with nobody working on it now un-builds after ten seconds, giving back the
  metal put into it (not the energy), and disappears when nothing is left. A frame placed and
  left before any work went into it goes at once. A factory's unit inside its yard, and
  unfinished buildings a mission or scene places, are left alone.
- Taking one of your own units apart now takes as long as its metal says, as reclaiming a wreck
  does. A Metal Maker, which costs no metal, is reclaimed at once.
- Planes with nothing to do over the sea, where they cannot land, now circle the spot instead
  of hovering in place. New planes sent to a rally point over the water circle there.
- A group of planes ordered onto one target now spread across a front as they come in, instead
  of following each other in single file.
- Putting a building down again where your selected constructor already plans one takes the
  plan back, and putting a different building down over a plan puts it in the plan's place: a
  wind generator instead of a solar collector, or a metal extractor placed in the fog of war
  taken back. Plans of other constructors still keep their ground.
- Shift with the right button while placing a building now ends the placing and queues the
  order there as well, so a Commander told to build a plant can be sent on after it.
- Bombers sent at something show TA's air-strike sight instead of the attack sight.
- Bombers on patrol or attack-move with fire at will now bomb what they come upon near their
  way, then fly on. Before, their bombs dropped only on an attack order, so patrolling bombers
  flew over the enemy and landed at the end of their route. A bomber on its own sees a building
  too late for its first pass and comes round for it; with radar or an ally's sight it lines up
  on targets further ahead. TA's bombers start on hold fire, so set them to fire at will. A
  plain move still bombs nothing.
- The music, and the battle behind the menu, now fall silent while a campaign briefing is read
  out, and come back once it is over. The tutorial's spoken lines still only lower the music.
- Construction aircraft at work now face what they build and sway smoothly round it to one side
  and back, as in TA, instead of hanging still over it. They turn to face it first, never fly
  backwards, stay within reach, and the building goes up as fast as before.
- Constructors on the ECONOMY duty now keep to a few plain jobs: metal extractors on free metal,
  power plants when power runs short (solar collectors, or wind generators where the wind pays
  better), and metal makers when there is power to spare, finishing buildings of those kinds
  left unfinished near them. They no longer build storage or geothermal plants, replace
  extractors with better ones, reclaim, or help at the factories.

### Fixed
- Scouts, construction aircraft and transports with nothing to do over the sea, such as new
  aircraft sent to a rally point on the water, hung still there on top of each other. They now
  circle it as fighters and bombers do, each round its own circle, so they keep apart; slow
  construction aircraft loiter slowly. Gunships still hover.
- Ships were built under the water in their shipyards (most of all the Core's) and only rose to
  the surface once finished. They are now built at the surface.
- A shipyard's ghost, while placing it or queued, showed on the sea floor; it now shows where
  the shipyard will stand.
- Aircraft plants' runways (and other buildings' flat bases, such as solar collectors') could
  flicker, the ground showing through them in lines, most of all zoomed out: the ground under a
  building was drawn up to a fraction of a pixel too high, level with the runway. It is now
  drawn never above where it belongs, and the runway sits a little higher over it.
- A constructor building a block of buildings that touch (Alt+drag while placing) could be
  walled in by them, unable to move again. Units now step off a new building's site clear of
  the builder's next sites, a unit left standing in a building is put on the nearest free
  ground, and a filled rectangle is built from its far side towards the builders.
- On a Mac in full screen, the system's pointer could show on top of the game's own. The game
  now has macOS apply the pointer it wants again whenever it takes the screen and once a second
  while it has the keyboard.

## 1.0.2 — 2026-11-11

Faster on Macs and other integrated graphics, which now draw the battlefield at about 1080p's
pixels. Also a fix for a crash on AMD's newest graphics cards, and a Mac's full screen without
the Dock and the menu bar coming over the game.

### Changed
- Faster on integrated graphics and high-resolution screens. On integrated graphics (Intel,
  AMD and Apple chips) the graphics levels now draw the battlefield at no more than about
  1080p's pixels, and 1440p's at Ultra; Apple's Pro, Max and Ultra chips draw more. The
  interface keeps the screen's full sharpness. A Mac's Retina screen has 2.7 to 3.7 times
  1080p's pixels, and before this an M5 MacBook Air ran well only on Low. The level is fitted
  when it is picked in the options, and once as the game starts: on its first start, or its
  first after this update, where the render scale is still the level's own (a scale set by
  hand is kept). A render scale below the level's own no longer makes the level Custom.
- A render scale below 100% now scales the battlefield up through a sharper filter (a cubic,
  kept from ringing round bright lights), so it loses less detail than it did.
- Units, trees and the painted features are now drawn before the ground, so the ground hidden
  behind them is no longer shaded. On a forest map this saves about a fifth of the frame.
  The picture is the same.
- The ground reads the map's tile table once per tile rather than once per texel (most of all
  for its HD surfaces), and looks up the art's softened colours once where two effects used
  them. The picture is the same.
- On Apple's own chips, the multisampled picture and its depth are stored only for a pass that
  reads them, as Apple advises for its tiled graphics.
- On a Mac, the launcher and the first start now know the computer's chip (an "Apple M5"), its
  memory and processor, and pick its graphics level from them: Medium on the base and Pro
  chips, High on the Max and Ultra.

### Fixed
- On a Mac in full screen, the menu bar and the Dock no longer come over the game when the
  pointer touches the screen's edges. Scrolling the map by the edges brought them up, and with
  the pointer over them the scrolling stopped. They now stay hidden while the game is in full
  screen; Cmd+Tab still switches apps, and they come back when the game leaves full screen.
- On AMD's newest graphics cards (a Radeon RX 9070 XT), the game could crash on Vulkan while
  preparing its graphics, the crash report naming the sprites' pipelines. One value in its Vulkan
  shaders, the sample mask, was written in a form Vulkan's rules do not allow, and AMD's driver
  expects the allowed form; it is now written as the rules require. The picture is the same as
  before.

## 1.0.1 — 2026-11-11

DirectX 12 works: the game no longer stays on its first loading screen there. Also a watch on
the game's memory, and crash reports for graphics drivers.

### Added
- A watch on the game's memory. Every minute of a battle the log records how much memory the
  game holds. Should it climb far past what the battle needs, the game lets go of its highlight
  copies, saves a single-player battle (the autosave) and says so. Near the computer's limit it
  also pauses the battle, rather than let the computer run out and take the battle with it.
- Crash reports give the game's memory at the time, and a game started without the launcher now
  keeps the last words of a crash for want of memory in its log.
- A crash outside the game's own code (a graphics driver failing as it compiles a shader) now
  writes a crash report too, naming the driver and what the game was preparing, and the
  launcher shows it. The log says how long the graphics card took over each of the game's
  shaders, and which it is still on when one takes long.

### Fixed
- On DirectX 12 the game no longer stays on its first loading screen. Windows' own shader
  compiler took many minutes over the ground's and the water's shaders. The game now ships
  Microsoft's DirectX Shader Compiler (DXC), and the shaders are written to compile several times
  faster with either compiler. On the computer it was measured on, the first battle opens on
  DirectX 12 in about half a minute the first time and in about 20 seconds after that (a minute
  and a half without DXC). The picture is the same as before, and Vulkan draws it in the same
  time.
- In a window smaller than 1024×600 points, a battle's first frame after its loading screen was
  laid out for a window of 10,000 points: the classic interface drew its panel and its letters
  dozens of times too large for one frame, which a graphics card could refuse.
- A row of choices (photo mode's tabs and looks, the options' selectors) no longer slides its
  marker in from the side of the screen when the panel it is in moves or first appears.

## 1.0.0 — 2026-11-09

The first public release of Total Annihilation Reborn: an unofficial, clean-room
reimplementation of the Total Annihilation engine in Rust. It plays your own copy of the game
(the Commander Pack from GOG or Steam), reading every unit, map, campaign and sound in place
from your install; everything around them is new.

### The battlefield
- Every world with its own sky, light and colour grade; physically based rendering, ray-traced
  shadows and reflections where the graphics card traces rays.
- Water with surf, bow waves, wakes and caustics; lava that crusts over and glows through its
  cracks; rain that soaks the ground and dries after; dawn, dusk and moonlit nights.
- Fire, smoke, fireballs and nuclear strikes; 3D trees, bushes and rocks; the land beyond the
  map's edge.
- Twenty thousand units in one battle.
- Two art styles: Reborn, which rebuilds TA's designs with armour plates, seams and bolts, and
  Enhanced Classic. Nineteen skins, and an editor for your own.

### Construction
- Nano-lathe beams and build lattices; buildings rising out of the green and sagging into
  rubble; factories that open and roll their units out; reclaim, wrecks and heaps.

### Perspective
- Ride along in any unit, with eight modelled cockpits, live instruments and rain on the glass.

### Command and control
- The command deck, or TA's own 1997 panel; a radial menu on any unit, and builders on duty.
- Formations that march as armies.
- Strategic zoom, and a companion screen for a second display.
- Photo mode.
- All of TA's keys and commands, and gamepads.
- TA's rules of engagement: units leave alone what their files call bad targets unless
  ordered, the long-range guns come out of the factory on hold fire, and strategic missiles
  strike the place their target stood.

### Ways to play
- Skirmish for ten players, with mutators.
- Every campaign of your install.
- Conquest, a galaxy to take battle by battle.
- Thirteen scenarios of TA Reborn's own, and a tutorial in five lessons with a coach, spoken
  in thirteen languages.
- Lockstep multiplayer, with allies, spectators and a lobby. Players with different map packs
  play together, and a join that can't go ahead says which mods differ.
- Replays with a cast view, highlights, MP4 export and social clips; saved games; a debrief
  after every battle.

### Computer players
- Three difficulties that build economies, defences and armies, raid, send waves, air strikes
  and nukes, fight at sea and ferry armies across the water.
- They play fair: they see what their team sees and scout for your base.
- Personas with names and manners talk in transmissions, and remember you.

### The launcher
- Finds GOG and Steam copies of the game.
- Mods from ModDB in a click, checked by a mod validator. Total conversions that replace TA's
  own archives, as TA: Enhanced does, replace them here too.
- A map library, and a skins library with its editor.
- Commander profiles with XP, 21 ranks and 134 achievements.
- A benchmark, music, and updates.

### TA Reborn's worlds
- Twenty-nine maps of its own: forests, deserts, islands, lava, metal, space, winter villages,
  and Australia, the USA and the whole world.
- A map editor that saves maps as mods.

### The Archives
- Every unit on show in a world of your choosing, with wallpapers up to 8K.
- The intro played on a 1997 CRT in a modelled bedroom.
- The Galactic War: the war's chronicle over a living galaxy, an archive of documents from both
  sides, and every campaign's missions.
- A title screen that films TA Reborn's worlds.
- A jukebox, and credits timed to a song of their own.
- Fourteen languages.

### Platforms
- Windows 10 and 11 (x64; ARM64 on Windows 11).
- macOS 13 or later (Intel and Apple Silicon).
- Ubuntu 22.04 or later and Arch Linux (x64 and ARM64).
