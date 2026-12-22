# TA Reborn: status and roadmap

Where TA Reborn stands, and what comes next. [CHANGELOG.md](../CHANGELOG.md) tells what each version
brought, [the tour](tour/README.md) shows it in moving pictures, and
[ARCHITECTURE.md](ARCHITECTURE.md) explains how each part works. This page keeps to three things: what
stands, what is still open, and what is ahead.

*Written for 1.1.6, December 2026.*

## What stands

| | |
| --- | --- |
| **The engine** | TA's rules at 30 ticks a second in fixed-point arithmetic, its unit scripts, weapons, economy and lines of sight; the same battle on every computer, so it can be copied, rewound, replayed and played in lockstep |
| **Platforms** | Windows x64 and ARM64, macOS on Intel and Apple Silicon, Linux x64 and ARM64, the Steam Deck; each tested and packed natively for every release |
| **The original** | Read in place from GOG's or Steam's copy (Heroic, Lutris, Wine and Proton folders too); TA's 1997 view, interface, keys, commands and cheats a setting away |
| **The look** | HDR light, a sun that rises and sets, weather, water, burning woods, ray tracing where the card traces rays, two art styles, 3D trees and ground close up, TA's own paintings from its height |
| **Command** | Formations, duties, a radial menu, the command deck, the strategic view, a companion screen on a second display, orders given while the battle is paused |
| **Perspective** | Eight cockpits; any ground unit, hovercraft or ship of yours driven by hand |
| **Ways to play** | Every campaign of the install, skirmish for ten, Conquest, thirteen scenarios, a spoken tutorial, multiplayer over a network or the internet with spectators and rejoining |
| **Watching** | Replays with seeking and rewinding, the cast, highlights, films and clips as MP4, photo mode |
| **Opponents** | Reborn AI on three levels, TA42 AI, and any a mod brings, each in a sandbox; they see only what their side sees |
| **Mods** | Folders and TA's archives, a catalogue to install from, a check that says what fits; a kit for units and computer players; a map editor; skins; Supreme Commander: Forged Alliance's factions, maps, music and menus made from the player's own copy |
| **The launcher** | Finds the game, sets the graphics up, measures the computer, keeps commanders' careers with 134 achievements, updates itself |
| **Languages** | English and thirteen more, the tutorial spoken in thirteen |

## Open

- **Multiplayer over the internet needs a forwarded port.** The host's router must let players in: there
  is no relay and no hole punching yet. Games on a local network list themselves.
- **Starts in the lobby.** The skirmish page lets you choose who starts where; the multiplayer lobby
  shows the starts but deals them out itself.
- **Signed packages.** Without a paid certificate Windows and macOS warn before the first start.
- **Translations by native speakers.** The thirteen translations were made by machine and have had few
  native readers ([how to help](../tools/i18n/README.md)). Right-to-left and shaped scripts, such as Arabic
  and Hindi, cannot be laid out yet.
- **Playing by screen reader, and battles by keyboard alone.** The menus work with the keyboard or a
  gamepad alone and speak to a screen reader; a battle does so only in part.
  [ACCESSIBILITY.md](ACCESSIBILITY.md) lists what is missing.
- **Beyond 20,000 units.** Movement, shared paths and the drawing's preparation run on every core; orders
  and weapons still run on one, and they are what holds the largest battles back.
- **Computer players and building sites.** Reborn AI looks for clear ground: it does not plan over trees,
  rocks and wrecks as your own builders do, and does not know the unit limit.
- **Testing on real machines.** The build machines have no screen and none of the game's data, so Linux,
  the Steam Deck, macOS and Windows on ARM depend on players' [reports](https://github.com/Jared-woodruff/TA-Reborn/issues).
- **TA's classic interface** has no place yet for the command deck's filters, a factory's reordered queue
  or a silo's missile count.

## What stays sacred

- **Classic stays classic.** TA's rules, TA's camera and TA's 1997 interface stay one click away. New
  rules arrive as options or modes, and new looks are presentation only.
- **Lockstep determinism.** Multiplayer, replays, highlights and the computer players' tests all stand on
  it. Nothing that feeds the simulation may read a clock, a float or a hash map's order.
- **The player's own install.** Nothing of the original game ships. Everything is read from the player's
  copy, derived from it or made on the player's computer.
- **A budget.** Large battles at full speed on a mid-range graphics card. What cannot meet it becomes a
  setting.

## Ahead

The port is done. What comes next is bigger: for TA Reborn to be the definitive way to play Total
Annihilation, and then the most ambitious open real-time strategy engine there is. These are aims, not
promises, in rough order; each ends with a bar that says when it is met.

### Boneyards reborn: online

TA had Boneyards, Cavedog's online service. TA Reborn should have better.

- **Play anyone from anywhere, with no port forwarding**: hole punching, with a small open-source relay
  behind it that anyone can host.
- **Matchmaking and rankings**: a game browser, quick match, ratings and seasons, friends, and invites
  that open straight into a lobby.
- **Live casting**: today's cast and caster's console over a battle as it is played, with a delay against
  ghosting, and a second fight in a picture of its own.
- **Replay codes**: six letters share a battle, which then opens in the game.

**The bar:** two players behind ordinary home routers are in a game within a minute, and it stays in step.

### Everyone at the table: access

- A battle read aloud: targets, build sites and orders by name, not by aiming.
- Captions for the units' voices and TA's briefings; a high-contrast command deck; a gamepad's buttons
  to choose.
- A community page for translations, and scripts written from right to left.

**The bar:** a whole campaign played on a Steam Deck without touching its screen, and a skirmish won with
a screen reader.

### The General's Table: seeing the war

- **One zoom from a single Peewee to the whole planet.** Far out, the battlefield becomes the sand table
  of the menus: a living relief with the fronts, the territory and the income on it.
- **Ground that remembers.** As a rule to turn on, nukes leave craters that change paths and lines of
  fire.
- **Light, the next step**: one bounce of ray-traced light, HDR displays, a temporal upscaler for 4K, and
  a photo mode that path-traces its picture.
- **Sound**: music in layers that rise and fall with the battle, echoes off cliffs.
- **The table itself, in VR**: lean in to a skirmish, and point to give orders.

**The bar:** a 4K battle of 5,000 units at 60 frames a second on a mid-range card, and a photo of it you
would hang on a wall.

### Every player a Cavedog: making

- **A scenario and campaign editor inside the map editor**: triggers, objectives, waves, briefings,
  cutscenes filmed with the highlights' camera.
- **Worlds from a seed.** The generator behind TA Reborn's own maps, in the skirmish page: a seed typed in
  is a new, fair map for everyone.
- **A unit workshop**: a unit's files edited with a live preview, a script debugger, models brought in
  from glTF, and balance reports from battles between computer players.
- **Publishing** from the launcher, with ratings.

**The bar:** someone new to modding makes a scenario with a twist and shares it in one evening, without
leaving the game.

### A coach in the machine: learning

- **A coach after the battle, from its replay**: where you stalled, the factories you left idle, the
  fights that cost more than they killed, the minutes you went unscouted. Each point opens the replay at
  that moment.
- **A league of computer players**, mods' and the game's own, played out between themselves: a ladder to
  climb, and a balance lab for mods and rules.
- **Challenges**: a daily battle on a shared seed, puzzles ("win with 2,000 metal"), drills.

**The bar:** players say the coach made them better.

### Galactic War: a living universe

- **A persistent war between Arm and Core** over a shared galaxy, in seasons, with worlds that have rules
  of their own.
- **Together**: co-op campaigns and co-op Conquest, clans that hold systems, tournaments run inside the
  game.

**The bar:** a season in which a thousand players decide which capital falls.

### Moonshots

Worth trying, even if not all of them land.

- **TA in a browser** (WebAssembly and WebGPU), reading the player's own files: a link opens a battle.
- **50,000 units** at 30 ticks a second, with orders, weapons and scripts on every core.
- **Voice orders**, recognised on the computer itself ("Fight. Over there.").
- **The companion screen on a phone or tablet** on the same network.
- **A title screen you can drop into**: the battle behind the menu, yours to take over with one click.

## Checks before a release

[RELEASING.md](RELEASING.md) has the whole procedure. What the build machines cannot check, having none of
the game's data:

1. The test suites with the game installed (`cargo test --release --workspace --locked`), once more with
   `TA_UI_FONT=bundled`, the interface as on Linux and macOS.
2. The computer players' soak test on a land map (`Sherwood`), a sea map (`Coast To Coast`, with
   `TA_TEST_MINUTES=20`) and a metal world (`Metal Heck`), and every campaign mission.
3. Pictures of a battle in both cameras and of every page, in English and German, looked at.
4. A two-process multiplayer game (`--host` and `--join`) reaching the same checksums.
5. The setup installed over the last version, played from the Start menu, and a replay opened by
   double-clicking it.
