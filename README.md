<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/hero-still.webp">
    <source media="(max-width: 700px)" srcset="docs/media/hero-phone.webp">
    <img src="docs/media/hero.webp" alt="Total Annihilation Reborn: the title over a sand table, a lit relief of a battlefield turning on a brass console; the camera sinks into it, the relief becomes the land, two armies meet on it at sunset, and the view climbs out again to the table and the title" width="100%">
  </picture>
</p>

<h1 align="center">The war you remember. The way you imagined&nbsp;it.</h1>

<p align="center">
  <b>Total Annihilation</b> rewrote the strategy game in 1997. <b>TA Reborn</b> is a new engine for it, written from scratch in Rust.<br>
  Point it at the copy you own, and its units, maps and campaigns fight in a lit, living 3D world.
</p>

<!-- The command deck: one picture cut into plates, each a link. -->
<p align="center"><a href="#get-started"><img align="top" src="docs/media/deck-download.png" width="33.33%" alt="Download 1.1.6: free, for Windows, macOS and Linux"></a><a href="#trailer"><img align="top" src="docs/media/deck-trailer.png" width="33.33%" alt="Watch the trailer: three and a half minutes, filmed in the game"></a><a href="docs/tour/README.md"><img align="top" src="docs/media/deck-tour.png" width="33.33%" alt="Take the tour: ten chapters, in moving pictures"></a><br><a href="#new-in-1-1-6"><img align="top" src="docs/media/deck-new.png" width="25%" alt="New in 1.1.6"></a><a href="docs/tour/mods.md"><img align="top" src="docs/media/deck-mods.png" width="25%" alt="Mods: play them, make them"></a><a href="#faq"><img align="top" src="docs/media/deck-questions.png" width="25%" alt="Questions people ask"></a><a href="#build"><img align="top" src="docs/media/deck-build.png" width="25%" alt="Build it from source"></a></p>

<p align="center"><sub>Free, open source, on Windows, macOS, Linux and Steam Deck · <a href="https://ta-reborn.com/">ta-reborn.com</a> · <a href="https://github.com/Jared-woodruff/TA-Reborn/releases">every release</a> · <a href="CONTRIBUTING.md">lend a hand</a></sub></p>

> [!IMPORTANT]
> **Bring your own copy.** TA Reborn contains no original game data: no units, maps, art, sound,
> music or video. It plays a legitimately owned copy of Total Annihilation, such as the
> *Commander Pack* on [GOG.com](https://www.gog.com/game/total_annihilation_commander_pack) or
> [Steam](https://store.steampowered.com/app/298030/), read in place from where you installed it.
> It is an unofficial fan project, not affiliated with or endorsed by the game's owners.

<a id="trailer"></a>

https://github.com/user-attachments/assets/f542f141-9ce3-4ba4-aaf9-663affe59809

<p align="center"><sub>The trailer, filmed in the game: the same war in TA's 1997 look, then reborn. Music: “Road to War” by Hadal Static.</sub></p>

<a id="then-and-now"></a>

## One battle, two eras

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/then-now-still.webp">
    <source media="(max-width: 700px)" srcset="docs/media/then-now-phone.webp">
    <img src="docs/media/then-now.webp" alt="One battle shown twice in step, a brass divider sweeping across and back between them: on the left, 1997, TA's own top-down view with its classic panel; on the right, the same moment in TA Reborn, late afternoon light on the river. Core Snappers wade across under fire from the Arm's laser towers and tanks, Thunder bombers pass over and the Commander fires its D-gun" width="100%">
  </picture>
</p>

**One battle, simulated once and drawn twice.** TA Reborn replaces the engine and nothing else: every
unit runs its own 1997 script, on every map, in every campaign mission, with every sound. Everything
round them is new, and the old view and the old panel are still there, a key and a setting away.

<a id="new-in-1-1-6"></a>
<a id="new-in-1-1"></a>

## New in 1.1.6

<table>
  <tr>
    <td width="50%" align="center" valign="top"><img src="docs/media/new-table.webp" alt="The skirmish page: the chosen map as a brass-framed relief turning on its table, the players' starts standing on it as flags" width="100%"><br><sub><b>The sand table.</b> Every battlefield is a lit relief on a turning table: skirmish, campaign, scenarios, Conquest, the lobby</sub></td>
    <td width="50%" align="center" valign="top"><img src="docs/media/new-deck.webp" alt="The command deck along the foot of the battle: units boxed on the field, their pictures and orders coming up on brass plates" width="100%"><br><sub><b>The command deck, redrawn.</b> Slimmer, a picture for every kind you select, orders that say what they are set to</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/media/new-lobby.webp" alt="The multiplayer lobby on a map of the world: nine players' pictures stand on their starts as it turns, then a plate for each of them, and the last one's lamp goes green" width="100%"><br><sub><b>A lobby with the battlefield in it.</b> Everyone's picture on their start, a plate a player, computer players from mods in any seat</sub></td>
    <td align="center" valign="top"><img src="docs/media/new-ta42.webp" alt="A seat's list of computer players opens: Reborn AI is changed for TA42 AI, whose difficulty and styles appear, and Rush is chosen" width="100%"><br><sub><b>Computer players from mods.</b> TA42 AI comes with the game; make your own with one command</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/media/new-edge.webp" alt="The camera flies over a coast to the map's edge, where the land runs on a little way and sinks into dark clouds" width="100%"><br><sub><b>A battlefield that ends in weather.</b> The land runs on past the map's edge and sinks into the clouds; the metal worlds hang in space</sub></td>
    <td align="center" valign="top"><img src="docs/media/new-opponents.webp" alt="Two computer players at war in a desert: a column of Core tanks breaks into the Arm's base and blows up its wind generators one after another" width="100%"><br><sub><b>Opponents that finish the job.</b> Fords, blockades, home defence, raids that reach their target</sub></td>
  </tr>
</table>

These are six of the 167 things that are new, changed or mended in this version. [CHANGELOG.md](CHANGELOG.md) has them all.

<a id="features"></a>
<a id="tour"></a>

## The tour

Ten chapters, each a page of moving pictures. Pick one, or [start at the first](docs/tour/battlefield.md)
and go on from plate to plate.

<table>
  <tr>
    <td width="50%" valign="top"><a id="the-battlefield"></a><a href="docs/tour/battlefield.md"><img src="docs/media/card-battlefield.webp" alt="1, The Battlefield" width="100%"></a><br><b>TA's worlds, lit as they never were.</b> Suns that rise and set, storms, surf, burning woods, lava, and twenty thousand units along one front.</td>
    <td width="50%" valign="top"><a id="construction"></a><a href="docs/tour/construction.md"><img src="docs/media/card-construction.webp" alt="2, Construction" width="100%"></a><br><b>Everything is built in front of you.</b> A green lattice rises out of streams of light, fills in and unfolds.</td>
  </tr>
  <tr>
    <td valign="top"><a id="perspective"></a><a href="docs/tour/perspective.md"><img src="docs/media/card-perspective.webp" alt="3, Perspective" width="100%"></a><br><b>Select a unit, press <kbd>Q</kbd>, get in.</b> Eight cockpits. Press <kbd>E</kbd> and it is yours to drive.</td>
    <td valign="top"><a id="command"></a><a href="docs/tour/command.md"><img src="docs/media/card-command.webp" alt="4, Command" width="100%"></a><br><b>Give the order; armies move as armies.</b> Formations, duties, a radial menu, a second screen, and every key TA had.</td>
  </tr>
  <tr>
    <td valign="top"><a id="ways-to-play"></a><a href="docs/tour/ways-to-play.md"><img src="docs/media/card-modes.webp" alt="5, Ways to Play" width="100%"></a><br><b>Pick your war.</b> Campaigns, skirmish for ten, a galaxy to conquer, thirteen scenarios, multiplayer, replays cast like a tournament.</td>
    <td valign="top"><a id="computer-players"></a><a href="docs/tour/computer-players.md"><img src="docs/media/card-opponents.webp" alt="6, Someone to Fight" width="100%"></a><br><b>They scout, they raid, they talk back.</b> And they play fair: they know only what their own units see.</td>
  </tr>
  <tr>
    <td valign="top"><a id="the-launcher"></a><a href="docs/tour/launcher.md"><img src="docs/media/card-launcher.webp" alt="7, The Launcher" width="100%"></a><br><b>Mods, maps, skins and your career, a click away.</b> It finds your copy by itself and tunes the graphics for your computer.</td>
    <td valign="top"><a id="worlds"></a><a href="docs/tour/worlds.md"><img src="docs/media/card-worlds.webp" alt="8, New Worlds" width="100%"></a><br><b>Twenty-nine maps of its own.</b> Mesas, lava lakes, winter villages, rocks adrift in space, and the whole Earth.</td>
  </tr>
  <tr>
    <td valign="top"><a id="mods"></a><a href="docs/tour/mods.md"><img src="docs/media/card-mods.webp" alt="9, Mods and Making" width="100%"></a><br><b>The big conversions play. Make your own.</b> TA: Escalation, Total Mayhem and, from the copy you own, Supreme Commander: Forged Alliance.</td>
    <td valign="top"><a id="the-archives"></a><a href="docs/tour/archives.md"><img src="docs/media/card-archives.webp" alt="10, The Archives" width="100%"></a><br><b>Where it all came from.</b> TA's intro on a 1997 CRT, every unit on show, the war told over a living galaxy.</td>
  </tr>
</table>

<p align="center">
  <img src="docs/media/numbers.png" alt="20,000 units in one battle · 29 new worlds · 8 cockpits to ride in · 134 achievements · 14 languages · 3 operating systems" width="100%">
</p>

<a id="get-started"></a>

## Get started

**1. Own Total Annihilation.** The Commander Pack has everything, both expansions included:
[GOG](https://www.gog.com/game/total_annihilation_commander_pack) or
[Steam](https://store.steampowered.com/app/298030/). Other copies work too.

**2. Take the file for your computer.** Free, version 1.1.6:

| Your computer | Take this | Or |
| --- | --- | --- |
| **Windows** 10, 11 | [the setup](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-windows-x64-setup.exe) | [portable ZIP](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-windows-x64.zip) · [ARM64 setup](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-windows-arm64-setup.exe) |
| **Mac**, Apple Silicon | [the disk image](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-macos-arm64.dmg) | [app ZIP](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-macos-arm64.zip) |
| **Mac**, Intel | [the disk image](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-macos-x64.dmg) | [app ZIP](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-macos-x64.zip) |
| **Steam Deck** | [the portable archive](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-x64.tar.gz) | [how to set it up](#steam-deck) |
| **Ubuntu**, Debian | [the .deb](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-x64-ubuntu.deb) | [ARM64 .deb](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-arm64-ubuntu.deb) |
| **Arch** | [the package](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-x64-arch.pkg.tar.zst) | [ARM64](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-arm64-arch.pkg.tar.zst) |
| **Other Linux** | [the portable archive](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-x64.tar.gz) | [ARM64](https://github.com/Jared-woodruff/TA-Reborn/releases/download/v1.1.6/TA-Reborn-1.1.6-linux-arm64.tar.gz) |

**3. Press PLAY.** The launcher finds your copy by itself, checks it and sets the graphics up for your
computer. New to TA, or rusty? The tutorial is five short lessons, spoken aloud.

> [!TIP]
> Settings, Graphics, **OPTIMISE FOR THIS PC** measures your computer in a minute and a half and shows
> the settings it recommends. Own Supreme Commander: Forged Alliance too? **SUPREME COMMANDER…** on the
> Mods page brings in its factions, maps, music and menus, made on your computer from your copy.

<details>
<summary><b>What it needs, and where it keeps things</b></summary>

<br>

| Part | Needs | Best with |
| --- | --- | --- |
| **Systems** | Windows 10+ x64 / Windows 11 ARM64; macOS 13+ Intel or Apple Silicon; Ubuntu 22.04+ / Arch Linux x64 / Arch Linux ARM; SteamOS 3 (Steam Deck) | |
| **Graphics** | DirectX 12 or Vulkan on Windows, Vulkan on Linux, Metal on macOS; integrated graphics on Low | 6 GB of video memory for High, 10 GB for Ultra; a card that traces rays for ray tracing |
| **The game** | Total Annihilation, legitimately owned | The Commander Pack, both expansions |

Settings, saves, mods, skins and downloads live in `%APPDATA%\TA Reborn` on Windows and
`~/.config/ta-reborn` on macOS and Linux (each commander's own below `profiles`); screenshots and photos in `Pictures\TA Reborn`; videos made from replays in
`Videos\TA Reborn`. The [release and platform guide](docs/RELEASING.md) has every package, and the
[profile and Maps guide](docs/LAUNCHER_MAPS_CAREER.md) the launcher's pages.

</details>

## First orders

| Key or mouse | What it does |
| --- | --- |
| Right-click | Move, attack, repair, guard: whatever fits what is under the pointer |
| <kbd>Q</kbd> | Get into the selected unit; <kbd>E</kbd> takes its controls, <kbd>Esc</kbd> climbs out |
| <kbd>F5</kbd> | TA's own view of 1997, and back |
| Hold <kbd>Shift</kbd> | Queue orders; see everyone's plans |
| Wheel, all the way out | The strategic view: the whole war in icons |
| <kbd>Alt</kbd>+<kbd>C</kbd> | The companion screen, on your second display |
| <kbd>F1</kbd> on a unit | Everything TA's data says about it |

## Make something

<p align="center">
  <img src="docs/media/kit.webp" alt="The modder's kit: a terminal in brass and gunmetal types ta-tools mod new, soak and mod pack, with what each one answers, while the new mod's own Sprinters race over the dunes below it, firing at Core Kbots" width="100%">
</p>

| To make | Do this |
| --- | --- |
| **A unit** | `ta-tools mod new my-mod` makes a mod that plays at once, with a unit of its own to change ([a first mod](docs/MODDING.md#a-first-mod)) |
| **A computer player** | `ta-tools ai new my-ai` makes a whole opponent in Rust, sandboxed, the same on every computer ([how](docs/MODDING.md#computer-players-of-a-mods-own)) |
| **A battlefield** | The [map editor](docs/tour/mods.md#the-map-editor), in EXTRAS: shape, paint, test, and it is a mod |
| **A scenario** | A battle with goals and events, in one text file ([scenarios](docs/MODDING.md#scenarios)) |
| **A skin** | Your army's paint, live in the launcher, shared as one file ([skins](docs/UNIT_SKINS.md)) |
| **A video, a page, a post** | The [design system](design/README.md): the logo, titles and captions with your words, a web kit, and how to film a battle ([trailers](design/TRAILERS.md)) |

<a id="faq"></a>

## Questions people ask

<details>
<summary><b>Do I need to own Total Annihilation?</b></summary>

<br>

Yes. TA Reborn is an engine: it ships no units, maps, art, sound, music or video of TA's, and reads
them from your copy. The Commander Pack from GOG or Steam has everything it can use.

</details>

<details>
<summary><b>Is this official?</b></summary>

<br>

No. It is an unofficial fan project, not affiliated with or endorsed by the game's owners: a clean-room
reimplementation, written from the community's published research on TA's file formats and from playing
the game, without the original's code. It is free software under the GNU GPL v3.

</details>

<details>
<summary><b>Will it change my Total Annihilation install?</b></summary>

<br>

No. It reads the game's files where they are, and the original goes on working as it did. Its own
settings, saved games, mods and downloads live in TA Reborn's folder.

</details>

<details>
<summary><b>Does it play like TA?</b></summary>

<br>

That is the point. The simulation runs at TA's 30 ticks a second, units run TA's own scripts, weapons
pick their targets as TA's files say, and TA's keys, commands and cheat codes work. What is new is a
choice: formations or TA's movement, the command deck or TA's panel, the 3D camera or TA's view.

</details>

<a id="steam-deck"></a>

<details>
<summary><b>How do I play on a Steam Deck?</b></summary>

<br>

1. In Desktop Mode, extract the portable archive (x64) and run its `install.sh`.
2. Add TA Reborn to Steam with *Add a Non-Steam Game*, so it starts from Game Mode too. (*TA Reborn
   (game only)* starts the game without the launcher.)
3. It finds Total Annihilation in Steam's libraries, the SD card's too, in Heroic's GOG install, or in
   the Proton prefix of GOG's installer; otherwise choose the folder in the launcher.

It sets itself up for the Deck: full screen at 1280 × 800, the interface at 125%, Medium graphics. The
Deck's controls work in the launcher (View lists every button), in battle, in a cockpit and in every
menu, and Steam's keyboard comes up for typing.

</details>

<details>
<summary><b>Do my mods work?</b></summary>

<br>

Many do: mods load from folders or TA's own archives. TA: Escalation, Total Mayhem, TA: Enhanced and
five more of the catalogue's conversions install from the launcher and play with all their units. Every
mod is checked against the game without it, and a readable report says what fits and what does not
([how](docs/MOD_VALIDATION.md)).

</details>

<details>
<summary><b>Do I need Supreme Commander?</b></summary>

<br>

No. It is an extra for those who own Supreme Commander: Forged Alliance (GOG's Gold Edition or Steam's;
the original Supreme Commander alone will not do). TA Reborn makes its factions, maps, music and menus'
look into mods on your computer, from your copy, in about twenty minutes. It downloads and includes
none of it.

</details>

<details>
<summary><b>Is Hard hard enough?</b></summary>

<br>

If it is not, give a computer player a BONUS: +25%, +50% or +100% to its income and build power. Or
seat [TA42 AI](docs/tour/computer-players.md), or several of them on you at once, allied.

</details>

<details>
<summary><b>Can I play online with people running the original game?</b></summary>

<br>

No. Multiplayer is TA Reborn's own: lockstep over a local network or the internet, with a lobby,
spectators, chat and rejoining. Everyone in a battle runs the same version of TA Reborn, on Windows,
macOS or Linux; a join that cannot go ahead says which mods differ and offers to turn them on.

</details>

<details>
<summary><b>Will my saved games survive an update?</b></summary>

<br>

Not always, and each release says. When one changes how battles play out, games saved with the version
before it can't be resumed, and replays recorded with it still play but may turn out differently.

</details>

<details>
<summary><b>Windows or macOS warns me about the download. Why?</b></summary>

<br>

The packages are not signed with a paid certificate yet, so Windows SmartScreen asks before the setup's
first start, and macOS asks you to approve the app in System Settings › Privacy & Security. Every
release lists SHA-256 sums for its files, so you can check what you downloaded.

</details>

<details>
<summary><b>How can I help?</b></summary>

<br>

Play it and [report what breaks](https://github.com/Jared-woodruff/TA-Reborn/issues). Correct a
translation: the fourteen languages are plain TOML files in `lang/` ([guide](tools/i18n/README.md)). Try
your favourite mod and send its report. Or open a pull request, as [CONTRIBUTING.md](CONTRIBUTING.md)
describes.

</details>

<a id="build"></a>

## Build it from source

With [Rust](https://rustup.rs) 1.95 or newer and the game installed:

```bash
cargo run --release -p ta_game -- --map "Coast To Coast"
```

```bash
cargo run --release -p ta_launcher
```

The tests (`cargo test --release --workspace --locked`) skip what needs game data when no install is
found. [installer/README.md](installer/README.md) builds the packages, and the
[release guide](docs/RELEASING.md) covers all six targets.

<a id="under-the-hood"></a>

**Under the hood.** The simulation runs in fixed-point arithmetic, with table trigonometry and its own
random numbers, so every computer playing a game computes the same battle: that is what lockstep
multiplayer, replays and rewinding stand on. TA's unit scripts (COB) run in a virtual machine inside it,
and the computer players give the same orders a player does.

```mermaid
flowchart LR
    install[("Your TA install<br/>GOG · Steam")] --> vfs
    fa[("Your Forged Alliance<br/>GOG · Steam")] --> supcom["ta_supcom<br/>the import"] --> mods
    mods[("Mods<br/>folders · archives")] --> vfs
    reborn[("TA Reborn's maps")] --> vfs
    vfs["ta_vfs<br/>one file system"] --> formats["ta_formats<br/>HPI · GAF · 3DO · COB · TNT · TDF"]
    formats --> data["ta_data<br/>typed game data"]
    data --> sim["ta_sim<br/>30 Hz fixed point · COB VM"]
    ai["ta_ai<br/>Reborn AI"] -- orders --> sim
    mods -- "computer players" --> host["ta_ai_host<br/>WebAssembly sandbox"] -- orders --> sim
    net["ta_net<br/>lockstep"] -- orders --> sim
    sim --> game{{"ta_game"}}
    render["ta_render<br/>wgpu · ray tracing"] --> game
    audio["ta_audio"] --> game
    video["ta_video<br/>TA's movies"] --> game
    ui["ta_ui<br/>the look"] --> game
    ui --> launcher{{"ta_launcher"}}
```

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how it all works,
[docs/FORMATS.md](docs/FORMATS.md) the verified facts about TA's formats, and
[docs/ROADMAP.md](docs/ROADMAP.md) what is done and what is open.

<details>
<summary><b>What is in which folder</b></summary>

<br>

| Folder | What it is |
| --- | --- |
| `crates/ta_formats` | TA's file formats: HPI archives, GAF, 3DO, COB, TNT, TDF, PCX… |
| `crates/ta_vfs` | Finds the install (GOG, Steam or a folder), mounts the archives, TA Reborn's maps and the mods as one file system |
| `crates/ta_data`, `ta_sim`, `ta_fixed` | Game data, the deterministic 30 Hz simulation with the COB script VM, and its fixed-point arithmetic |
| `crates/ta_ai`, `ta_ai_api`, `ta_ai_host` | Reborn AI, what a computer player may see and order, and the WebAssembly sandbox the mods' ones think in |
| `sdk/` | The kit for computer players of your own, with an example, a starter and the whole of TA42 AI (its interface MIT or Apache-2.0) |
| `crates/ta_render`, `ta_audio`, `ta_video` | The wgpu renderer, sound and music, TA's movies |
| `crates/ta_net`, `ta_config`, `ta_ui`, `ta_skins`, `ta_mp4` | Lockstep multiplayer, settings and careers, the shared interface, unit skins, video export |
| `crates/ta_supcom`, `ta_mapart` | Supreme Commander: Forged Alliance's maps, factions, music and menus made into TA's from the player's copy; the map art they share with the map generator |
| `apps/ta_game`, `ta_launcher`, `ta_tools` | The game, the launcher, the modder's kit and data tools, and the map generator |

</details>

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
| `--benchmark report.json --benchmark-mode quick` | The launcher's benchmark, its report written there (`full`, `quick`, or `stress` for ten minutes) |
| `--demo battle\|nuke\|naval\|swarm\|perspective\|showranges\|stage` | Scripted scenes for captures and testing |
| `--screenshot out.png --frames N` | Capture after N frames, then exit (`TA_SHOTS=n` films a strip) |

</details>

<a id="credits"></a>

## Credits and licence

- **Project Lead:** Jared Woodruff ([github.com/Jared-woodruff](https://github.com/Jared-woodruff))
- **DEV:** Claude Opus 5.5 and 5.6 by Anthropic
- **QA:** GPT-6 Astra and GPT-6.3 Astra by OpenAI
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
