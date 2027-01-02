# Modding Total Annihilation with TA Reborn

TA Reborn plays Total Annihilation's own data, and a mod changes that data: units, weapons, maps,
build menus, sounds, pictures. A mod needs no code. It is a folder of TA's files or one of TA's
archives, laid over the original game in an order the player chooses. The community's big
conversions made for TA (TA: Escalation, Total Mayhem, TA: Enhanced and others) install from the
launcher and play.

This guide has two parts. [Part 1](#part-1-playing-with-mods) is for players: getting mods,
turning them on, the load order, updates, the compatibility report, saved games and multiplayer.
[Part 2](#part-2-making-mods) is for mod makers: the layout TA Reborn expects, the `mod.toml`
manifest, how mods are layered, what TA Reborn reads (the features of TA's later patched engines
among it), and the tools for checking and testing a mod.

It describes the current development version; [CHANGELOG.md](../CHANGELOG.md) says what each
release brought. Every check the launcher runs on a mod is in
[MOD_VALIDATION.md](MOD_VALIDATION.md); TA's file formats, as TA Reborn reads them, in
[FORMATS.md](FORMATS.md).

**Part 1: playing with mods**
[What a mod is](#what-a-mod-is) ·
[The MODS page](#the-mods-page) ·
[Getting mods](#getting-mods) ·
[Turning mods on and off](#turning-mods-on-and-off) ·
[PLAY on a mod](#play-on-a-mod) ·
[Mod sets](#mod-sets) ·
[Load order and dependencies](#load-order-and-dependencies) ·
[Updates](#updates) ·
[Removing and hiding](#removing-and-hiding) ·
[The compatibility report](#the-compatibility-report) ·
[Saved games, replays and multiplayer](#saved-games-replays-and-multiplayer) ·
[Where things live](#where-things-live) ·
[Troubleshooting](#troubleshooting)

**Part 2: making mods**
[A first mod](#a-first-mod) ·
[Folder layout](#folder-layout) ·
[The mod.toml manifest](#the-modtoml-manifest) ·
[Presenting a mod in the launcher](#presenting-a-mod-in-the-launcher) ·
[Theming the interface](#theming-the-interface) ·
[Translations](#translations) ·
[Computer players of a mod's own](#computer-players-of-a-mods-own) ·
[Archives or loose folders](#archives-or-loose-folders) ·
[How mods are mounted](#how-mods-are-mounted) ·
[Replacing the original game's archives](#replacing-the-original-games-archives) ·
[Renamed folders](#renamed-folders) ·
[What TA Reborn reads](#what-ta-reborn-reads) ·
[Checking a mod](#checking-a-mod) ·
[Installing a package as the launcher does](#installing-a-package-as-the-launcher-does) ·
[Testing in the game](#testing-in-the-game) ·
[Publishing a mod](#publishing-a-mod) ·
[Where to look in the code](#where-to-look-in-the-code)

---

## Part 1: playing with mods

### What a mod is

A mod is one of:

- a folder holding TA's folders (`units/`, `objects3d/`, `maps/`…) and TA archives, usually with a
  `mod.toml` file that names it;
- a single TA archive (`.hpi`, `.ufo`, `.ccx`, `.gpf` or `.gp3`), such as a classic unit pack.

The mods that are on are laid over the original game in the load order: where two provide the
same file, the one lower in the order wins. Nothing of the original game changes on disk: TA
Reborn reads TA's files where they are.

The library marks each mod by what it is: the catalogue's by what they do to the game (**OVERHAUL**:
ARM and CORE reworked, hundreds of units added; **NEW RACE**: armies of its own beside them; **TOTAL
CONVERSION**: another setting altogether), **MAP PACK** (maps imported on the **MAPS** page), **TA
ARCHIVE** (a single archive) or **MOD** (anything else, your own included). Maps the map editor
saves are mods too.

### The MODS page

Open **MODS** in the launcher (Ctrl+2). It has two views:

- **LIBRARY · n**: the catalogue's mods and those installed, as cards or as a list. Search
  (Ctrl+F), filter (**ALL**, **INSTALLED**, **ON**, **UPDATES**, **PLAYS WELL**), sort (**ORDER**:
  spotlight, name, release date, download size) and choose **CARDS** or **LIST**. Choosing a mod
  shows its details beside the library, or in its place on a narrow window. A right-click on a
  card or a row (or Shift+F10) opens everything that can be done with that mod.
- **LOAD ORDER · n**: the mods that are on, in the order they load, and the mod sets.

Over them: **INSTALL FROM FILE…**, **MOD FOLDERS…** and **RESCAN** (F5). Mods that could not be
read in the last scan are listed under **PROBLEMS · n**, beside the views' names (folded until
opened). The mods that are on whose check finds errors are told in one notice once the checks are
done, with **SHOW**.

### Getting mods

#### From the catalogue

The library starts with the catalogue: community mods TA Reborn has tested, each with its
picture, its creators, the release tested and a review. At the time of writing it holds TA:
Escalation, Total Mayhem, TA: Enhanced, TA Frenzy, Talon, Devolution, Total Battletech, TA:
Twilight, The Secret Forces and The Final Frontier, and links to two mods with nothing to install
(`apps/ta_launcher/src/catalogue.rs` has the list). How one installs depends on where its creators
publish it:

- **GET · size** downloads the tested release (from ModDB for most), checks it against the size
  and digest the catalogue pins, unpacks it and installs it.
- A mod its creators give out only from their own website (TA: Escalation, The Final Frontier)
  has **WEBSITE ↗** instead: download the file there in your browser, then choose **INSTALL FROM
  FILE…** in the mod's details and pick it. The launcher installs it only if it is the tested
  release (its exact size and digest); any other file is refused, and a copy installed before
  stays as it was.
- **INSTALL FROM FILE…** works for the downloadable ones too, when you have the archive already.

These controls are in a mod's details, and in the menu a right-click on its card opens. A
catalogue mod installed this way for the first time is turned on, and the other catalogue mods are
turned off: each of them changes the whole game. Map packs and mods of your own stay as they are.

Installs need the network for a download, go one at a time with their progress on the mod's card,
and can be cancelled.

#### From a file: INSTALL FROM FILE… or drag and drop

**INSTALL FROM FILE…** picks a file. Dropping a file or a folder on the launcher's window does the
same (on the **MAPS** page a drop imports maps instead).

| You bring | It becomes |
| --- | --- |
| A mod's package: `.zip`, `.7z` or `.rar` | Unpacked, its TA content found and installed as a mod folder |
| A mod's folder | Copied the same way; your folder is left as it was |
| A TA archive: `.ufo`, `.hpi`, `.ccx`, `.gpf` or `.gp3` | Checked that it reads, then copied into your mods folder as it is |

TA Reborn's own downloads (its setup, or the archive of a release) are no mod: the launcher says so
and installs nothing of them. A mod packed together with the game, in its `mods` folder or beside
it, is still found.

What the installer does with a package or a folder:

- It unpacks with 7-Zip when it is installed, else with the system's `tar` (Windows 10 and later
  have one, as does macOS). When it says no program was found, or that only part of a file could
  be unpacked, install 7-Zip from 7-zip.org and try again: some RAR files need it, and on Linux it
  (or `bsdtar`) is needed for any package.
- It finds the content: the folder of a `mod.toml` that stands beside TA's folders (or TA
  Reborn's own: `menus/`, `effects/`, `lang/`, `scenarios/`, `mutators/`, `chatter/`) or archives; else the folder holding the largest TA archive (recognised
  by its contents, whatever its extension); else the shallowest folder holding TA's folders; else
  the folder of a `mod.toml` with an interface theme, pictures or archives it replaces of its own
  (a mod that brings only those).
- It keeps the TA archives there (one with an extension of its own, such as Total Battletech's
  `rev31.mwp`, is installed as a `.gp3`), TA's folders, TA Reborn's own (`menus/`: a menu theme's
  pictures, panel art and list, as the Supreme Commander import makes them; `effects/`: particle
  effects; `lang/`: [translations](#translations)), folders the mod's own
  engine read in place of TA's ([renamed folders](#renamed-folders)) and documents (`.txt`, `.md`,
  `.rtf`, `.pdf`, `.doc`, `.docx`, `.htm`, `.html`, `.nfo`), which go in the mod's `docs/` folder:
  those beside the content, and those at the top of a folder of documents of its own (`Docs/`,
  `Documentation/`, `Manual/`...).
- It leaves out the rest: patched `TotalA.exe` copies, DLLs, settings, archives that do not read,
  and optional extras in other folders. Empty placeholder archives, which a few mods ship to blank
  out one of the original game's, are not copied: the manifest records them instead
  ([below](#replacing-the-original-games-archives)).
- It refuses a package that would unpack to more than 8 GiB or 100,000 files (read from its list
  of contents before anything is unpacked, where the unpacker gives one), or that holds links.
  (What the launcher makes itself, from your copy of Supreme Commander, is not held to that size:
  its links are refused all the same.)
- It writes the mod's `mod.toml`. A package laid out as a mod already keeps its own: its id,
  name, version and dependencies, its comments and keys TA Reborn does not know. Anything else is
  named after its file or folder: its id is the name's letters and digits in lower case
  (`TotalM1130.zip` gives `totalm1130`; the first 64 of them, with `-mod` after a name no mod may
  take: `base.zip` gives `base-mod`), its version unknown.

A TA archive is a mod by itself: its id is its file name without the extension, in lower case.

A mod installed from a file is off: turn it on to play with it. A package that is exactly a
catalogue mod's tested release installs as that catalogue mod, as **INSTALL FROM FILE…** does. One
named as a catalogue mod's releases are, but not the release tested here (`TotalM1140.zip` beside
the tested `TotalM1130.zip`, or `Total Mayhem 11.4.zip`), is asked about first: **UPDATE name?**
where the mod is installed (**INSTALL name?** where it is not), or **AS A MOD OF ITS OWN**
([Updates](#updates)).

A file dropped on the launcher goes where what it holds belongs, whatever the page: a map archive
(maps and what they need alone, loose or in TA archives) is imported as a map pack, as **IMPORT
MAPS…** does; a skin pack (`.taskin`) goes to the skins; anything else is installed as a mod.
Bringing a mod you have installed already replaces that copy (the same id), and the launcher asks
first: **REPLACE name?**, or **KEEP**. It can tell before unpacking for a folder, a TA archive or a
package named like the installed mod; a package whose own `mod.toml` names a mod installed under
another name stops once unpacked, before anything changes, and is asked about the same way.

#### Mods in Total Annihilation's own folder: ADD AS A MOD

Some mods' own installers put their archives in TA's folder, beside TA's, for a patched engine of
their own: TA: Escalation's `TAESC.gp3` and `T*ESC.ufo`, Total Mayhem's `mayhem.gp3` and
`TADemoM.ufo`. TA Reborn recognises such archives by the folders of their own they use, and never
reads them as part of the original game. The **MODS** page lists each such mod under **IN YOUR
TOTAL ANNIHILATION FOLDER**. **ADD AS A MOD** installs it as a mod: its archives are hard-linked
from TA's folder (copied when your mods folder is on another drive), and TA's folder is left as it
is. The catalogue's mods keep their names and pages; which release the folder holds cannot be told,
so the version is unknown.

Unit packs and maps in TA's folder that use TA's own folders are read as part of the original game,
as TA read them.

#### By hand: the mod folders

**MOD FOLDERS…** shows where mods are looked for, in this order:

| Folder | Where | Notes |
| --- | --- | --- |
| COMES WITH TA REBORN | `assets\mods` in TA Reborn's own folder (`Contents/Resources/assets/mods` in the macOS app) | The mods that come with the game, updated with it ([below](#mods-that-come-with-ta-reborn)). The launcher does not update or remove them: turn one off instead. |
| PROGRAM FOLDER | `mods` in TA Reborn's own folder, beside `ta-reborn.exe` (`Contents/Resources/mods` in the macOS app) | Under Program Files it needs an administrator to change. The launcher never creates it, and does not update or remove the mods in it. |
| USER FOLDER | `%APPDATA%\TA Reborn\mods` | Where the launcher installs. |
| EXTRA FOLDER | A folder you choose with **ADD EXTRA FOLDER…** | Optional; **REMOVE EXTRA FOLDER** forgets it. It cannot be TA's own folder, nor one where most of the folders are not mods (a library of games: each would be taken for a mod); an empty one is taken. |

When two folders hold a mod of the same id, the first one in this order wins, and the other is
listed under **PROBLEMS** (beside **LIBRARY** and **LOAD ORDER**, folded until opened). A mod folder
(with or without a `mod.toml`) or a TA archive put in one of these folders is found with
**RESCAN**, or as the launcher comes back to the front. A `.zip`, `.7z` or `.rar` put there is not
read: **PROBLEMS** names it, and **MOD FOLDERS…** lists it under its folder with **INSTALL**.

**REMOVE EXTRA FOLDER** asks first: nothing in the folder is moved or deleted, and the mods in it
that are on go off (with the mods that need them), as the question says.

#### Mods that come with TA Reborn

Mods may come with the game itself. They are in the library marked **COMES WITH TA
REBORN**, and go on once for each commander profile as the launcher or the game first finds them
(the settings' `[mods] offered` lists those turned on so); turned off since, they stay off. They are
updated with the game, so the launcher neither updates nor removes them: a mod of the same id in
another folder is not used while the game's own copy is there. `TA_REBORN_BUNDLED_MODS=<folder>`
makes the game and the launcher take that folder for them instead (empty: none), for tests.

One comes with it now: **TA42 AI** (`assets/mods/ta42`), a computer player of its own offered for
the computers' seats beside Reborn AI, TA Reborn's own ([computer players of a mod's
own](#computer-players-of-a-mods-own); its source and how it is built: `sdk/ta42` in the game's
repository).

### Turning mods on and off

The switch in a mod's details or in its row of the list (or **TURN ON** and **TURN OFF** in its
menu) turns it on or off for the next game: the launcher writes the settings, and the game reads
them as it starts. A mod turned on goes to the bottom of the load order; one turned off and on again
goes back to its place.

Turning a mod on turns on the installed mods it needs (`depends`) with it, each before it, and says
so. A mod that needs a newer TA Reborn (`requires_reborn`), or a mod installed nowhere, stays off and
says why; its switch is held.

Turning on a catalogue mod while another is on asks first (**TURN ON name?**): **SWITCH TO name**
turns the other off, **KEEP BOTH ON** keeps both. Such mods are rarely made to be played together.
A mod that cannot be on with one that is on (its `conflicts`, or theirs) asks the same way, without
**KEEP BOTH ON**. Switching turns off the mods that need those it turns off, and the question says
which.

Turning off a mod turns off the mods that are on and need it (they could not be loaded without it),
and the notice says which. **REMOVE** does the same.

### PLAY on a mod

An installed catalogue mod has **PLAY** in its details and its menu: it turns that mod on, turns
the other catalogue mods off (map packs and your own mods stay as they are) and starts the game. If
the game does not start (a game running already, an install under way, a load order that does not
resolve), the load order is put back as it was. The **PLAY** page plays with the mods that are on,
and names them ("Mods: … → …").

### Mod sets

A mod set is a load order kept by a name. **SAVE AS SET…** on **LOAD ORDER** saves the order on
(saving under a set's name replaces it; the dialog lists your sets, each with a bin to forget it).
The **MOD SET** chooser over the load order, and the same on the **PLAY** page's banner once a set
is saved, makes a set the order on: the mods not in it go off, its own come on in its order, and the
notice's **UNDO** puts the order back. A mod of the set installed nowhere now stays off (on, it
would stop the game), and the notice names it. The chooser names the set the order is, or says
**Unsaved order**. After a battle opened with **USE ITS MODS**, a notice offers to keep its mods as a set.
Sets are kept in the settings (`[[mods.sets]]`, each a `name` and its `mods`).

### Load order and dependencies

**LOAD ORDER** lists the mods that are on, loading from the top down: where two change the same
file, the lower one wins. Drag a row, use its arrow buttons, or press Alt with the arrow keys
(Alt+Home and Alt+End to either end). Each row shows the mod's folder, version and check badge; a
click on the badge opens its report. A mod that is on in the settings but installed nowhere is
marked **NOT FOUND**, with a button to take it out.

Under the list, **EFFECTIVE ORDER** shows the order the game will use ("Base game → …"). It can
differ from the list: a mod's dependencies always load before it, and a mod may ask to load after
others. A mod's manifest can name:

- `depends`: mods that must be on too. They load before it.
- `load_after`: mods it loads after, when they are on. A wish that would close a circle gives way.
- `conflicts`: mods that must not be on with it. With one of them on too, the order does not
  resolve: turn one of them off.
- `requires_reborn`: the oldest TA Reborn it plays in. In an older one the order does not
  resolve: update TA Reborn, or turn the mod off. Its card shows a red lamp.

When the order cannot be resolved, the problem takes the place of the effective order, with what
puts it right: **TURN ON name** for a dependency installed but off, **GET name** for one the
catalogue can download, **SHOW name** for one its card says how to get (its website, a file you
have), **INSTALL FROM FILE…** for one the catalogue does not know, and **TURN OFF name** for the mod
that needs it, for a mod that needs a
newer TA Reborn, and for each of two mods that cannot be on together (turn off either). Until it is
resolved the launcher does not start the game; a game started another way loads no mod at all, and
its title screen says why. A mod that is on and cannot be read (a damaged archive) also leaves every
mod out: the game starts without mods, and its title screen says why.

| Problem | What to do |
| --- | --- |
| "X is on, but it is not installed" | Install X, or take it out of the load order. |
| "X cannot be on with Y" | X's manifest says the two break each other: turn one of them off (**TURN OFF X** or **TURN OFF Y**). |
| "X needs TA Reborn 1.0.7 or later" | Update TA Reborn (the launcher's Play page offers updates), or turn X off (**TURN OFF X**). |
| "X is on, but its manifest … does not read: …" | Fix its `mod.toml` ([troubleshooting](#troubleshooting)). |
| "X needs Y, which is not on" | Turn Y on (**TURN ON Y**), or turn X off (**TURN OFF X**). |
| "X needs Y, which is not installed" | Install Y (**GET Y** where the catalogue has it), or turn X off (**TURN OFF X**). |
| "These mods each need another loaded before them: …" | Their `depends` make a circle: one of the mods is wrong. |
| "These mods need one another more than 64 deep: …" | A chain of dependencies too long: one of the mods is wrong. |
| "X could not be read: …" | Its archive or folder is damaged or unreadable: install it again, or turn it off. |

### Updates

Updates come from the catalogue. A catalogue mod older than its tested release shows **UPDATE ·
size** (beside its switch); the **UPDATES** filter lists them, and **UPDATE ALL · n** installs them
all (hidden mods aside; while the Supreme Commander imports an older TA Reborn made have their own
**UPDATE ALL** over the library, that one alone shows). Where ModDB cannot be reached, the library
says so before **GET** is pressed, with **TRY AGAIN**. An update keeps the mod on or off as it was. One is offered only over a copy whose version
is known and older: never over a newer release you installed yourself. A copy added from TA's
folder has no known version, so it waits for no update, though its details and its menu offer
UPDATE where the catalogue can download the release.

When ModDB lists a release newer than the tested one, the mod's details say so (**Newer on
ModDB: … (not tried here yet)**). **INSTALL FROM FILE…** takes it too: a file that is not the tested
release (by its size) is asked about first (**UPDATE name?**), then installed as the mod, unchecked,
its version its own `mod.toml`'s, else unknown (so no update waits over it). A file dropped on the
window or installed with **INSTALL FROM FILE…** that is named as the mod's releases are is asked
about the same way, with **AS A MOD OF ITS OWN** to install it beside the catalogue's copy.

An update the launcher installs keeps the version it replaced, one at a time, until the mod's next
update or its removal (`.<id>.previous` beside it, which the game and the launcher do not read).
**ROLL BACK TO version** in the mod's details, and **ROLL BACK** in the notice of its update, put it
back after asking: the version installed now goes to the Recycle Bin (or the trash). Put back from
there, it is a second copy of the mod, which the Mods page says it leaves out: remove the other one
to play it.

A mod of your own is updated by installing its new version from its file, which replaces the copy
installed when it is the same mod (the same id).

- A mod kept in the extra folder is updated there (a catalogue update, or a replacement the
  launcher asked about).
- A copy in the program folder is never updated by the launcher: it comes before your mods folder,
  so replace it there.
- Nothing is installed over a mod while a game runs.

### Removing and hiding

**REMOVE** (in a mod's menu, or in its details: a bin for the catalogue's mods) asks first, naming
any mod that needs it, then takes the mod out of the load order. It goes to the Recycle Bin on
Windows (where it cannot, Windows asks before deleting it), to the trash on Linux (the
freedesktop.org trash your file manager shows) and macOS; where it cannot go to the trash there, it
stays where it was, and **SHOW SOURCE FILES** leads to it. The version kept from before its last
update goes with it.
**REMOVE** is unavailable while a game runs, an install is under way or maps are being imported,
and a copy in the program folder must be removed there.

**HIDE FROM LIBRARY** takes a mod out of the library's lists and counts, and changes nothing else:
an installed mod stays installed, and one that is on still loads (the load order lists it, marked
**HIDDEN**). Catalogue mods you never want to see can be hidden as well. **HIDDEN · n** in the
toolbar lists the hidden mods, each with **UNHIDE**; **UNHIDE ALL** puts them all back.

### The compatibility report

Every installed mod is checked in the background. The check decodes the files the game reads and
follows their references, over the original game, TA Reborn's own content and the mods it depends
on, and compares the result with the same content without the mod. It never runs anything from
the mod and never changes its files, and it waits while a game, an install or the **MAPS** page is
at work.

The badge on a mod's details and in its load order row:

| Badge | Meaning |
| --- | --- |
| DATA CHECKS PASSED | Nothing found that counts against the mod. |
| ISSUES FOUND | Warnings count against it: things the game works round, or that show. |
| ERRORS FOUND | Content the game cannot use, in the mod or caused by it. Its card carries a red lamp. |
| CHECK INCOMPLETE | The check could not cover every file (a dependency missing, a limit reached). Never a pass. |
| NOTHING TO CHECK | The mod holds nothing the checks read (documents, music without a soundtrack list). |
| CHECK FAILED | The check itself could not run: run it again. |
| NOT CHECKED, CHECK QUEUED, CHECKING MOD…, RECHECK NEEDED | No current result yet. |

Before a catalogue mod is installed, its badge is the catalogue's review: **REVIEW: PLAYS WELL**,
**REVIEW: KNOWN GAPS**, or **ON MODDB ONLY** for one with nothing to install.

**MOD INFO** opens the report, **MOD COMPATIBILITY**, in three tabs:

- **OVERVIEW**: what the check found in a word and a sentence, with its errors, warnings and notes
  (each opens **FINDINGS** showing only those); what the mod holds of its own (units, weapons,
  features, maps, sounds, files); **HOW TA REBORN PLAYS IT** ([below](#how-ta-reborn-plays-it));
  the findings to fix first; for a catalogue mod, what the project saw of it in play; and which
  version was checked, when, and over what.
- **FINDINGS** groups the findings by what they concern (packaging, files, units, weapons,
  features, maps, scripts, models and textures, animations and effects, sounds, menus and sides,
  and presentation: the mod's pictures, links and interface theme).
  The filters **ERRORS**, **WARNINGS** and **NOTES** show what counts, with how many; notes never
  count against a mod. A search finds findings by their words, file, archive or code. Three or
  more findings of one check with one fix are one card (**N OF ONE KIND**), the first three shown.
  Each finding gives its file, its line, the archive it came from and its code, and **HOW TO FIX**
  opens what to do about it.
- **INHERITED** findings are there without the mod too: the original game's own slips, TA
  Reborn's, a dependency's. They are hidden until asked for and never count against the mod. A
  finding in inherited content that appears only with the mod is marked **CAUSED BY THIS MOD**: a
  mod that replaces a shared file can break units it never mentions.
- **PROJECT REVIEW** (catalogue mods) is what TA Reborn's own testing of the listed release found,
  kept apart from the check of your copy.

**VALIDATE MOD** (**CHECK AGAIN** once there is a report) checks your copy again; a visit to the
**MODS** page also notices files changed by hand and checks those mods again. **COPY FULL REPORT**
copies every finding, the inherited ones included, and how TA Reborn plays the mod, in English:
send it to a mod's author, or attach it to a bug report. A mod's details show the check in brief
under **COMPATIBILITY** (its counts, and how many of the things it uses are played as made or not
used); a click opens the report.

A pass says the data is sound. It does not certify gameplay, balance, multiplayer or looks.

#### How TA Reborn plays it

Many mods were made for patched versions of TA's engine, or brought files and programs of their
own. The check notes what a mod's own files use of them, and how TA Reborn plays each: **PLAYED**,
as the engine the mod was made for played it, or **NOT USED**. These notes never count against the
mod.

| What the mod has | How TA Reborn plays it |
| --- | --- |
| Build lists for the computer players (TA 3.1's `[CANBUILD]`) | Played: the computer players build from them; menus offer what the mod's pages and download lists put there ([build menus](#build-menus)) |
| Side panels laid out for a taller screen than TA's 480 pixels | Played: the classic interface lays them out as the mod does ([below](#side-panels-made-for-768-pixel-screens)) |
| Build buttons sharing a place, or one taking several | Played ([below](#places-shared-by-several-buttons)) |
| Scripts asking TA 3.1's questions about units, or a later patch's cloak | Played: answered ([below](#scripts-and-ta-31s-questions)) |
| Weapon IDs past 255, or shared with another weapon | Played: TA Reborn finds a weapon by its name and never reads its ID |
| Sides and campaigns of its own | Played: offered in skirmish and multiplayer, and on the campaign screen |
| Scenarios, soundtracks and mutator presets of its own | Played: on the Scenarios page, in SOUNDTRACK and the jukebox, on the MUTATORS tab, each under the mod's name ([scenarios](#scenarios), [soundtracks](#soundtracks), [mutator presets](#mutator-presets)) |
| Computer players of its own (`[[computer_player]]`) | Played: offered for the computers' seats of skirmishes and multiplayer battles, after TA Reborn's own ([computer players](#computer-players-of-a-mods-own)) |
| Files for TA's own computer players (`ai/`) | Not used: TA Reborn's computer players are its own (a mod's own are modules, `ai/*.wasm`) |
| Programs and engine patches (`TotalA.exe`, DLLs) | Not used ([below](#what-ta-reborn-does-not-run)) |

[MOD_VALIDATION.md](MOD_VALIDATION.md) lists the codes the copied report and `ta-tools
validate-mod` give them.

A mod's details also say **WHAT IT CHANGES**: how many files it has, which of the original game's,
TA Reborn's or earlier mods' files it replaces, which of its files later mods replace, and which of
the original game's archives it takes the place of. Under that, its **DOCUMENTS**, the folder it is
in and **SHOW SOURCE FILES**.

### Saved games, replays and multiplayer

Saved games and replays keep the mods they were made with, in load order: each mod's id, name,
version and a digest of its files. The lists of saved games and replays say what each needs.
Opening one whose mods are not as they were (missing, off, another version or other files, others
on, another order) asks first (**MADE WITH OTHER MODS**): in the launcher, which compares the mods'
versions, and in the game, which compares their files too.

| In the launcher | In the game | What it does |
| --- | --- | --- |
| USE ITS MODS AND CONTINUE, USE ITS MODS AND WATCH | USE ITS MODS AND RESTART | Turns its mods on in its order and the others off (map packs and mods that give a battle nothing stay on, but those that depend on a mod it turns off, or cannot be on with one of its mods), and opens it |
| GET IT, SHOW IN MODS | GET IT IN THE LAUNCHER | A missing mod: downloads it from the catalogue, or shows how to install it |
| CONTINUE ANYWAY, WATCH ANYWAY | LOAD ANYWAY, WATCH ANYWAY | Opens it with the mods on now |

A saved game is its battle played over from the start to where it was saved, and a replay its
orders played over: with other mods they can lead elsewhere. The digest covers the files the game
reads: a folder's archives, and its files in TA's folders or in folders it renames to them (not a
menu theme's `menus/` nor a mod's translations, `lang/`, which play no part in a battle). Editing
or adding a read-me file, a picture or a program changes nothing; editing a unit makes earlier
records say the mod's files have changed. (Records made by a version whose digest covered every file of the folder still know
the same copy.) Records made before they kept their mods are judged by their game data alone.

A mod that gives a battle nothing is no mod a record needs: one the digest reads no file of, that
renames no folder and replaces nothing of the original game. Such are translations alone
(`lang/`), scenarios and mutator presets (a record carries a scenario's whole file and the
mutators set), a menu theme, particle effects, documents and pictures. Such a mod is still listed, by
its digest, the same for all of them (the digest of nothing). Opening a record made with it,
without it, asks nothing; nor does opening one made without it, with it on. (A record made by a
version whose digest covered every file of the folder names such a mod by that digest, and still
needs it.)

In multiplayer everyone must have the same game data: in practice the same mods, in the same
versions and order. A join that cannot go ahead says which mods differ and what to do (turn one on
or off, install it, get the same version). Maps are the exception: players with different map
packs can play together, as long as each has the battle's map with the same contents; the lobby
shows who lacks it.

### Where things live

| What | Windows | Linux and macOS |
| --- | --- | --- |
| Settings, the `[mods]` section among them | `%APPDATA%\TA Reborn\config.toml`; each commander profile's in `%APPDATA%\TA Reborn\profiles\<id>\config.toml` | `~/.config/ta-reborn/` (`$XDG_CONFIG_HOME/ta-reborn/` when set), the same layout |
| Installed mods (the user folder) | `%APPDATA%\TA Reborn\mods\` | `~/.config/ta-reborn/mods/` |
| The check's reports | `%APPDATA%\TA Reborn\cache\mod-validation\` | `…/cache/mod-validation/` |
| Catalogue pictures, downloads and unpacking | `%APPDATA%\TA Reborn\cache\moddb\` | `…/cache/moddb/` |
| Logs | `%APPDATA%\TA Reborn\logs\launcher.log` (`launcher-previous.log`, the time before) and `game.log` | `…/logs/` |

Each commander profile has settings of its own, so its own load order, hidden mods and extra
folder; installed mods are shared by all of them. The settings' `[mods]` section:

```toml
[mods]
enabled = ["totalmayhem", "naval-additions"]  # the mods that are on, in load order (ids)
hidden = ["czta"]                              # left out of the library
offered = ["ta42"]                             # the mods that come with the game, turned on once
extra_dir = 'D:\TA mods'                       # the extra folder, if one is set
```

Ids are read in lower case. The launcher keeps this section; to edit it by hand, close the
launcher first.

### Troubleshooting

| What you see | What to do |
| --- | --- |
| "No program to unpack archives was found" or "Only part of … could be unpacked" | Install 7-Zip (7-zip.org) and try again. |
| "No Total Annihilation content was found in the package" | It holds no TA archive and none of TA's folders. It may be an installer (`.exe`), or archives inside an archive (some map packs are zips of zips): unpack the outer one and install what is inside. |
| "… does not match the verified release" | Not the catalogue's tested release, or a damaged download. Download it again from the mod's website. |
| "… is in your mods folder already, so it is installed" | Turn it on in the library. |
| "… holds much more than a mod: drop the mod's own folder" | You dropped a drive, or a folder holding the launcher's own folders. |
| "Mod … has a conflicting installation" | That id is installed as a folder and you brought an archive, or the reverse: remove the installed copy first. |
| "Close the game first" | Mods are not installed over, updated or removed while a game runs. |
| "This copy is in TA Reborn's program folder" | Change or remove it there (it needs an administrator). |
| "The manifest … does not read" (under PROBLEMS) | Fix the `mod.toml` (the message points at the line), then **RESCAN**. Common slips: `version = 1.0` (it must be a string, `"1.0"`) and a missing `name`. |
| "Two mods are called …" | Two folders hold mods of one id; the first is used. Remove one. |
| "The id base (or reborn) is that of the original game's or TA Reborn's own content" (under PROBLEMS) | Give the mod another id: rename its folder or archive, or set `id` in its `mod.toml`. |
| "rename …: a folder of the mod's own may stand only for one of TA's" (under PROBLEMS) | Each `[rename]` entry maps a folder of the mod's to one of TA's folders: correct the table ([renamed folders](#renamed-folders)). |
| "… could not go to the trash" (Linux, macOS) | The mod stays where it was: delete its folder yourself (**SHOW SOURCE FILES**). |
| The game plays without the mods | Its title screen says why: a problem of the load order (which **LOAD ORDER** shows too), or a mod that could not be read. |
| A mod's units, menus or weapons are missing | Open its report. Check that it is on, and lower in the load order than the mods it should win over. |

The logs help too: `game.log` names the mods mounted, the original game's archives they replace,
and why mods were not loaded.

---

## Part 2: making mods

### A first mod

Start from the mod `ta-tools` makes. It comes with the game ([checking a mod](#checking-a-mod)
says where to find it):

```text
ta-tools mod new "%APPDATA%\TA Reborn\mods\Naval Additions"
```

(On Linux and macOS the mods folder is `~/.config/ta-reborn/mods/`.) The folder must be new or
empty. It gets:

- `mod.toml`: the mod's name (the folder's, or `--name`), its id made from the name (or `--id`),
  version `0.1`, this version of TA Reborn as the oldest it plays in, and every other key written
  out and commented;
- `README.md`: what goes where, and how to try, check and publish the mod;
- an example unit of the mod's own, the Sprinter, a fast laser kbot on the Arm Kbot Lab's second
  page: `units/sprinter.fbi` (the unit), `weapons/sprinter.tdf` (its laser),
  `download/sprinter.tdf` (its button on the lab's menu) and `unitpics/sprinter.pcx` (the
  button's picture), each commented. It uses the Peewee's model and script from the player's own
  copy of the game by naming them (`Objectname=ARMPW`), so the mod holds nothing of TA's;
- an empty `media/` folder for the launcher's pictures of the mod.

In the launcher's **MODS** page, press **RESCAN**, turn the mod on and play a skirmish as Arm: the
Sprinter is on the Kbot Lab's second page. Change it, or make it a unit of your own.

By hand:

1. Make a folder in your mods folder: `%APPDATA%\TA Reborn\mods\naval-additions\`.
2. Put a `mod.toml` in it:

   ```toml
   id = "naval-additions"
   name = "Naval Additions"
   version = "0.1"
   ```

3. Add your files in TA's folders: `units/navscout.fbi`, `objects3d/navscout.3do`,
   `scripts/navscout.cob`, `unitpics/navscout.pcx`, and a way onto a builder's menu (its menu
   page, or a `download/` entry: [build menus](#build-menus)).
4. In the launcher's **MODS** page, press **RESCAN**, turn the mod on and open **MOD INFO**.
5. Play it, or start a battle with it at once ([testing in the game](#testing-in-the-game)).

### Folder layout

A mod's top level stands for the game's: its `units/` adds to and replaces the game's `units/`.
Paths are read in any case.

| Folder | Holds | Read |
| --- | --- | --- |
| `units/` | `*.fbi` unit definitions | Top level only |
| `objects3d/` | `*.3do` models, and beside one its `<name>.surface` ([its own paint](#models-with-surfaces-of-their-own)) | By the name a unit's `Objectname` (a feature's `object`) gives |
| `scripts/` | `*.cob` unit scripts | `scripts/<UnitName>.cob`, else the model's, `scripts/<Objectname>.cob` |
| `unitpics/` | `<unitname>.pcx` build pictures | |
| `weapons/` | `*.tdf` weapon definitions, any number to a file | Top level only |
| `features/` | `*.tdf` feature definitions | Any depth; a subfolder names the world (`features/<world>/`) |
| `gamedata/` | `sidedata.tdf` (sides, `[CANBUILD]`), `sidedata_<name>.tdf` ([side add-ons](#sides-of-a-mods-own)), `moveinfo.tdf` (movement classes), `sound.tdf` (sound categories), `sound_<name>.tdf` ([sound add-ons](#sounds): categories and sound sets), `icontypes.tdf` ([strategic icons](#strategic-icons)) | |
| `guis/` | `*.gui` pages: builders' menus (`<builder><n>.gui`), the side panel's | Top level only |
| `download/` | `*.tdf` entries putting units on builders' menus | Top level only |
| `anims/` | `*.gaf`: effects, explosions, muzzle flashes and trails ([`firegaf`, `trailgaf`](#how-weapons-look-and-effects-of-a-mods-own)), build buttons' art, sides' emblems ([`logogaf`](#sides-of-a-mods-own)) | |
| `effects/` | `*.tdf` particle effects of the mod's own (TA Reborn's: [below](#how-weapons-look-and-effects-of-a-mods-own)) | Top level only |
| `textures/` | `*.gaf` textures the models paint with; the `*.dds` textures surfaces name (anywhere) | |
| `maps/` | `<map>.ota` with its `<map>.tnt` (the OTA may give the map's [time of day, weather and world](#a-maps-time-of-day-weather-and-world)) | Top level only; a map without its `.tnt` is left out |
| `camps/` | Campaigns and their missions | |
| `sounds/` | `*.wav` sounds (`*.ogg` and `*.flac` too: [sounds](#sounds)) | Any depth: a name with a folder is a path |
| `music/` | Music tracks; a soundtrack of the mod's own in a folder of its own, `music/<folder>/` with its `soundtrack.toml` ([soundtracks](#soundtracks)) | A track named as the install names its own (`music/7.mp3` in GOG's copy) replaces it |
| `scenarios/` | `*.toml` scenarios ([scenarios](#scenarios)) | Top level only; each mod's own, whatever a later mod's file of the same name |
| `mutators/` | `*.toml` mutator presets ([mutator presets](#mutator-presets)) | Top level only; each mod's own, whatever a later mod's file of the same name |
| `chatter/` | `*.toml` names and lines for the computer players of the mod's sides ([their words](#computer-players-names-and-words)) | Top level only |
| `palettes/`, `fonts/`, `bitmaps/` | The palette, fonts, interface pictures | |
| `lang/` | `<code>.toml`: the game's text in other languages ([translations](#translations)) | Top level only; from a mod folder, not an archive |

- A file replaces the one at the same path below it. To change one of TA's units, ship its file at
  its path (`units/armcom.fbi`); to add a unit, a file of a new name.
- Definitions are also known by their names. When two files define the same unit (`UnitName`),
  weapon or feature, the one later in path order wins, and the mod check reports it. Do not rely
  on that: replace a definition by replacing its file.
- Archives are opened only at a mod's top level. One in a subfolder is never read (the check says
  so).
- A mod's loose files win over its own archives.
- Files at a mod's top level, such as a read-me file, are harmless: the game reads nothing there.
- Links (shortcuts, junctions, symbolic links) are passed over. A loose file is read up to 256 MiB,
  and folders up to 64 deep.
- A definition file that does not parse is logged and passed over; it does not stop the game.
- TA Reborn's computer players are its own: they play from the units' data and the side data's
  `[CANBUILD]` lists, and read nothing from TA's `ai/` folder. A mod may bring computer players
  of its own, modules in `ai/` ([computer players](#computer-players-of-a-mods-own)).

### The mod.toml manifest

A `mod.toml` at the top of a mod folder names it:

```toml
id = "naval-additions"
name = "Naval Additions"
version = "1.2"
description = "Three new Arm ships and a floating radar tower."
authors = ["A. Modder", "B. Painter"]
source = "https://example.org/naval-additions"
depends = ["ship-hulls"]      # must be on too; loads before this mod
load_after = ["ship-tweaks"]  # loads before this mod when it is on
conflicts = ["old-navy"]      # must not be on with this mod
requires_reborn = "1.0.7"     # the oldest TA Reborn it plays in
tags = ["units", "naval"]     # found by these in the library, shown on its page

[media]                       # how the launcher presents it (see below)
banner = "media/banner.png"
preview = "media/gameplay.gif"
icon = "media/icon.png"
screenshots = ["media/harbour.jpg", "media/battle.jpg"]

[links]                       # buttons on its page, by their words
"Home page" = "https://example.org/naval-additions"
Discord = "https://discord.gg/example"
```

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `id` | string | required | The mod's identity: the settings' load order, other mods' `depends`, saved games, replays and multiplayer name the mod by it. Read in lower case. Keep it the same from version to version. |
| `name` | string | required | Shown in the launcher and the game. |
| `version` | string | `""`, shown as unknown | Shown, kept in saved games and replays, and named when two copies differ. A string: `"1.2"`, not `1.2`. |
| `description` | string | `""` | Shown in the mod's details. |
| `authors` | list of strings | `[]` | Shown as "by …". |
| `source` | string | `""` | The mod's web page: a **MOD PAGE** link on its page (a catalogue mod's page is the catalogue's). The launcher writes it for catalogue installs. |
| `depends` | list of ids | `[]` | Mods that must be on too; they load before this one. Shown as "requires …". |
| `load_after` | list of ids | `[]` | Mods this one loads after when they are on. |
| `conflicts` | list of ids | `[]` | Mods that must not be on with this one: with one of them on too, no mod is mounted until one is turned off. Shown as "cannot be on with …". |
| `requires_reborn` | string | `""` | The oldest TA Reborn the mod plays in (`"1.0.7"`): in an older one it is not mounted. Shown on its page, in red when this TA Reborn is older. |
| `rename` | table | none | Folders of the mod's own read in place of TA's: see [Renamed folders](#renamed-folders). |
| `replaces` | list of file names | `[]` | Archives of the original game this mod takes the place of, beyond its own archives of their names: see [Replacing the original game's archives](#replacing-the-original-games-archives). |
| `tags` | list of strings | `[]` | Words the library finds the mod by, shown on its page as written. |
| `media` | table | none | Its banner, gameplay preview, icon and screenshots: see [Presenting a mod in the launcher](#presenting-a-mod-in-the-launcher). |
| `links` | table | none | Its web pages, `"Words on the button" = "https://…"`: links on its page, in the order of their words. Only `http://` and `https://` addresses are opened. |
| `theme` | table | none | The colours, pictures and font its battles' HUD is drawn in: see [Theming the interface](#theming-the-interface). |
| `[[computer_player]]` | tables | none | Computer players of the mod's own, offered for the computers' seats: see [Computer players of a mod's own](#computer-players-of-a-mods-own). |

The id must be usable as a folder's name on every system: not empty, not `.` or `..`, without
control characters or any of `< > : " / \ | ? *`, not ending in a dot or a space, and not a name
Windows keeps for devices (`CON`, `PRN`, `AUX`, `NUL`, `COM1`, `LPT1`…). It may not be `base` or
`reborn`, the ids the original game's and TA Reborn's own content go by. The launcher and
`ta-tools mod-install` install ids of at most 64 letters. Lower-case letters, digits and hyphens
are safest.

- The file is TOML, at most 1 MiB, named `mod.toml` in any case (`Mod.toml` is found on Linux
  too). Keys TA Reborn does not know are read past, and kept when the launcher or the map editor
  writes the file again. TOML puts every key below a `[table]` line in that table: the keys above
  (`requires_reborn`, `depends`...) go above the first `[table]` line, or they are read as that
  table's and not as the mod's. **MOD INFO**'s check names the keys read past.
- A value of another kind than its key takes, in a key that only presents the mod (`version`,
  `description`, `authors`, `source`, `tags`, `media`, `links`, `theme`), is left out and the
  rest read (`version = 1.2` gives no version: write `"1.2"`). In a key that decides whether the
  mod is mounted (`id`, `name`, `depends`, `load_after`, `conflicts`, `requires_reborn`, `rename`,
  `replaces`), the manifest does not read. One string where a list is wanted is a list of one
  (`tags = "units"`, `depends = "ship-hulls"`); TA Reborn 1.0.6 and earlier refuse it, so write a
  list for them.
- A `mod.toml` that does not read leaves its mod out (the launcher lists it under **PROBLEMS**,
  with the line); it is never replaced by a made-up manifest.
- Name the folder after the id. The id need not match it, but the launcher installs a mod in a
  folder of its id, and when a mod is not found it looks for a broken manifest in a folder of that
  name to say why.
- Installing a package that has a `mod.toml`, the launcher keeps it as written (comments and keys
  it does not know too), changing only what the install sets: the id and the name it is installed
  as, and any renamed folders and placeholder archives it found. A mod installed from the catalogue
  is named by the catalogue (its id, name, version, description, authors and page), and keeps the
  rest of its package's own `mod.toml`: `depends`, `load_after`, `conflicts`, `requires_reborn`,
  `replaces`, `media`, `links`, `tags` and `theme`.

A mod without a manifest (a folder or an archive put in a mods folder by hand) is given one: its
id is its folder's whole name, or its archive's name without the extension, in lower case
(`TA.Escalation` is `ta.escalation`); its name is as written; it has no version; and the renamed
folders it uses are found from what it holds ([below](#renamed-folders)).

### Presenting a mod in the launcher

The launcher's **MODS** library shows each mod as a card, and the chosen mod's page beside the
cards. A mod installed from a file or a folder looks as good there as one from the catalogue when
its `mod.toml` names pictures of its own, in a `media` folder beside it:

```text
naval-additions/
  mod.toml
  media/
    banner.png        1280 × 640, the card and the top of the page
    gameplay.gif      an animated GIF of the mod in play, played in the banner
    icon.png          256 × 256, beside the mod's name
    harbour.jpg       screenshots, shown on the page
    battle.jpg
  units/ ...
```

```toml
[media]
banner = "media/banner.png"
preview = "media/gameplay.gif"
icon = "media/icon.png"
screenshots = ["media/harbour.jpg", "media/battle.jpg"]
```

| Key | What it is | Best |
| --- | --- | --- |
| `banner` | A wide picture: the mod's card in the library (twice as wide as tall) and the top of its page. A PNG or a JPEG. | 1280 × 640, its subject in the middle: the page shows a little less of its sides |
| `preview` | An animated GIF of the mod in play. It plays in the banner on the mod's page, and on its card while the pointer rests on it (a ▶ in the card's corner tells it has one). | 5 to 15 seconds, about 640 pixels wide, at most 32 MB |
| `icon` | A square picture, beside the mod's name on its page; on a card without a banner, with the name on the mod's own plate. | 256 × 256 |
| `screenshots` | Pictures of the mod in play: a row on its page, each opening on the whole window (the arrow keys step through them). The first 12 are shown. | 1920 × 1080 PNGs or JPEGs |

- Each is named by its path from the mod's folder, with `/` between folders, in any case of its
  letters. A path that leaves the folder (`..`, a drive, a root) is never read.
- Pictures may weigh up to 16 MB each (the preview 32 MB) and be up to 4096 pixels a side. The
  launcher reads them on worker threads and keeps no more of them than are on show: a screenshot
  shown on the whole window is let go as it closes, and the previews as the library is left. One
  that is not there, or does not read, shows a quiet cross in its place.
- A preview's frames are kept in memory as it plays: a long or a large one plays in fewer frames
  (every other one kept, each shown for both, as often as it must), and a frame that asks for no
  time at all shows for a tenth of a second, as in a web browser. On the mod's page, **STOP
  PREVIEW** stops it. It does not play with **REDUCE MOTION** on (its page has a **PLAY PREVIEW**
  button then; a card's never plays), nor while the launcher is in the background or stands idle.
  A still picture, or a GIF of one frame, is no preview: the banner shows as it is.
- Any of them may be left out. A mod without a banner gets a plate of its own: dark metal of a
  colour of its id's, its name lettered on it (and its icon beside the name).
- The installer keeps the `media` folder whole (its PNG, JPEG, GIF, TTF and OTF files, up to 256 MB
  together), and a picture the manifest names elsewhere beside the content (`banner.png` beside
  `mod.toml`). The pictures and the font the manifest names go first: the rest of a large folder
  never crowds them out. The game never reads the `media` folder, and the library's **WHAT IT CHANGES**
  leaves it out.
- The pictures are found again every few seconds: one changed on the disk shows without a
  **RESCAN** (a change to `mod.toml` itself needs one).
- **MOD INFO**'s check tells what would not show as meant, under **PRESENTATION**: a picture that
  is not there or does not read (pictures are read by their content and whole, as the launcher
  reads them), one too small or of the wrong shape, a preview that does not move or that the
  launcher plays choppier than it was made (its frames at the size it is shown take more than the
  96 MB it keeps for a preview), a link that is no web address. These are notes: they never change
  the mod's badge, which is how it plays.

The repository's [example mod](examples/example-mod) has a banner, an icon, a preview and
screenshots of its own, and a `mod.toml` naming them.

### Theming the interface

A mod's `[theme]` draws its battles' HUD in colours of its own, with pictures behind its column and
its bars and a font for its titles: the look of the mod in play as well as in its units. The theme is the
last mod's in the load order that has one; a player may turn mods' themes off (**MODS' INTERFACE
THEMES**, in the game's Interface options).

The theme draws the battle's HUD, and only that:

- **Themed**: the column at the left (the map, the orders, the build menu, the chosen unit), the
  bars over and under the battlefield, the messages and the overlay's legend, the allies' screen,
  the radial menu, the unit cards and health
  bars over the battlefield, the HUD's floating bars (the replay and spectator controls, the chat,
  a scenario's or a Conquest battle's goals, the players' table, the pause banner), the enemy
  Commanders' transmissions, the cast's scoreboard and kill feed (on screen and over a film made of
  the replay), and the companion screen. egui's own controls in them (fields, drop-downs, hints)
  take the theme's colours and font too.
- **TA Reborn's own look, whatever the theme**: the menus and the launcher, the loading screen,
  the battle menu and its pages (options, statistics, controls), the dialogs on TA Reborn's plates
  that the HUD opens (sharing, cheats, a unit's page, the battle's history, a replay's video and
  clip export), the result page, the tutorial's windows, the tips and hints, and the cockpit (its
  view, its glass and instruments).
- **The player's MENU THEME over it**: where the player chose a menu theme (FORGED ALLIANCE, the
  Supreme Commander menus mod's; docs/SUPCOM_MENUS.md), a battle with the modern HUD is drawn in
  that theme's look, its HUD, menus and pages alike, and a mod's interface theme gives way. What a
  menu theme has beyond a mod's `[theme]` (films, a steelwork and letters of its own, a skin for each
  side) is the import's alone: a `[theme]` has the keys below.

```toml
[theme]
accent = "#5ab4ff"                      # titles, the chosen, the light of lamps and of what is on
text = "#dfe7ef"
dim = "#8d9aa8"                         # labels and secondary text
panel = "#18202b"                       # the glass of the HUD's screens
metal = "#a8c4dc"                       # the store of metal: its name and its bar
energy = "#ffd34d"                      # and the energy's
good = "#6fd88a"                        # health, lamps lit
bad = "#ff6b5a"                         # damage, warnings
panel_texture = "media/hud/panel.png"   # behind the column at the left, repeated
bar_texture = "media/hud/bar.png"       # behind the bars over and under the battlefield, stretched to their height
font = "media/hud/MyFont.ttf"           # the HUD's titles, numbers and buttons

[theme.classic]                         # the classic HUD's lettering
text = "#e6eef6"

[theme.sides.core]                      # one side's own, over the rest
accent = "#ff7a4d"
```

| Key | What it colours | TA Reborn's own |
| --- | --- | --- |
| `accent` | Titles and names (the chosen unit's), the chosen, focus, lit keycaps; and the light of the lamps and of what is on, which is green where a theme gives no accent. Its brighter and darker shades are made from it, unless `accent_bright` gives the brighter. | `#dedbb2`, its light `#4be34f` |
| `text` | Text; `text_bright` the headings and values (else made from `text`). | `#c9c9a2` |
| `dim` | Labels and secondary text. | `#9ea278` |
| `panel` | The glass of the HUD's screens (the chosen unit's, the economy's, the allies', the companion screen's) and of its floating bars (the replay bar, the chat, the goals); the background, the raised and the hovered from it, the tint of the etched wall, and the wells and lines unless `inset` and `line` give them. | `#060b04` |
| `inset`, `line` | Wells sunk in the panels (bars, fields); hairlines and borders. | `#0d0b05`, `#262e22` |
| `metal`, `energy` | The stores of metal and energy: the letters of their names and their bars. | `#96b6ff`, `#ffd454` |
| `good`, `bad`, `info` | Health and lamps lit; damage and warnings; radar and allies. | `#4be350`, `#f45a44`, `#7ea6ec` |
| `button_text` | The buttons' lettering. | `#c9c79c` |
| `panel_texture`, `bar_texture` | Pictures (PNG, JPEG or a GIF's first frame, read by their content, up to 2048 pixels a side and 16 MB) in place of the etched wall the HUD stands on: the first behind the column at the left and the companion screen's page, repeated both ways; the second behind the bars over and under the battlefield, repeated across and stretched to their height. Made seamless, a few hundred pixels across; words stand on the bars', so an even one, light or dark enough for `text`. | the etched wall |
| `font` | A TrueType or OpenType font (up to 16 MB) for the HUD's titles, numbers and buttons; TA Reborn's own gives the letters it lacks. It is set on the HUD's lines: scaled so that a line of it is as tall as one of TA Reborn's (1.2 times the size), its capitals in the middle of it, so a font whose line is taller than its letters looks smaller. Body text stays TA Reborn's. | Sofia Sans |
| `classic.text`, `classic.button_text`, `classic.dim`, `classic.pressed` | The classic HUD's lettering: its text, its buttons', dimmed, a button held down. | TA's |

- Colours are written `#rrggbb` (or `#rgb`, `#rrggbbaa`). Anything left out keeps TA Reborn's
  own, so a theme may be a single `accent`.
- `[theme.sides.<side>]` takes the colours (`accent`, `accent_bright`, `text`, `text_bright`,
  `dim`, `panel`, `inset`, `line`, `good`, `bad`, `info`, `button_text`, `metal`, `energy`) and
  the pictures (`panel_texture`, `bar_texture`), for one side (named as `gamedata/sidedata.tdf`
  names it, any case); what it leaves out is the theme's. `font` and `[theme.classic]` are the
  theme's for every side: written under a side, they are not read. A spectator following another
  player sees that player's side's.
- The classic HUD is TA's own art: a mod's interface files (`guis/`, `anims/<side>int.gaf`...)
  change it as they did in TA; the theme gives its lettering.
- Team colours, the units and the map are never themed. Status colours keep their sense: the
  health bars' yellow between `good` and `bad` stays yellow, and the words the HUD sets on its own
  dark backdrops (the messages over the battlefield) are lit until they read there, whatever the
  theme's `text` and `accent`.
- The pictures and the font go in the mod's `media` folder, which the installer keeps; the game
  reads them from the mod's folder (not from its archives).
- The theme draws only in battle, the HUD as listed above. The mod's page in the launcher shows
  a preview of it: a corner of the HUD in its colours and its pictures, and each of its colours
  with its value.
- **MOD INFO**'s check tells under **PRESENTATION** what the game would not draw as meant: a
  colour that is none, a picture or a font that is not there or does not read (both read as the
  game reads them), text or an accent hard to read where it is drawn (on the theme's panels, on
  its pictures behind the column and the bars, and on the etched wall, dark steel, where it gives
  one of those no picture; the theme's own colours and each side's), a font the HUD shows smaller or larger than its size (its
  lines far from 1.2 times its size: the HUD fits it to its own), a side the game has not. A mod of
  its `mod.toml` alone, a theme and nothing else, is checked complete: nothing of the game's data
  to check.

The [example mod](examples/example-mod) has a theme of its own, with its panel and bar pictures.

### Translations

The interface speaks twenty-six languages, and a mod can give its text in them too. Units' names
and descriptions, weapons' names, features' descriptions, sides' names, campaigns' titles and
their missions' names, planets and briefings, and a mod's scenarios, mutator presets and
soundtracks' names are written in English in the data. A mod's `lang/` folder holds that text in
other languages, a file a language, in the format of TA Reborn's own language files:

```toml
# lang/de.toml
[language]
name = "Deutsch"

[strings]
"Sentinel Scout" = "Wächter-Späher"
"Light Recon Tank" = "Leichter Aufklärungspanzer"
"Commander" = "Kommandant"
```

- **The files.** Each is named after a language's code as the game names it, in any case: `de`, `fr`, `es`,
  `it`, `pt-BR`, `nl`, `sv`, `da`, `nb`, `fi`, `pl`, `cs`, `sk`, `hu`, `ro`, `hr`, `bg`, `el`, `ru`, `uk`, `tr`,
  `ja`, `ko`, `zh-Hans` or `zh-Hant`. They are TOML, saved as UTF-8. `[language]` is optional. A translation left empty keeps the English.
- **The key is the English as the game shows it.** A unit's `Name` and `Description` from its FBI
  file, its enhancements' `Name` (their id where they have none) and `Description`, its weapon
  toggle's `Name` ("Weapons" where it gives none), the `name` of a weapon a unit carries, a
  feature's `description`, a campaign's title, a mission's `missionname` and `planet`, and a
  briefing a paragraph (a line of its file) at a time, TA's colour marks and all. A
  [scenario](#scenarios)'s `title`, `tagline` and `briefing` (the whole briefing, one key) and
  each transmission's `from` and `text`; a [mutator preset](#mutator-presets)'s `name` and
  `description`; a [soundtrack](#soundtracks)'s `name` (one with tracks); the `title` and every
  line of [computer players' words](#computer-players-names-and-words), their blanks (`{unit}`)
  kept, and the `Heading` of a side's [transmissions](#a-sides-transmissions). A side's `name`
  is in capitals, as the game shows sides (`NEW FACTION`, whatever its side data's case), and so
  is a unit's `Side` where no side data names it. Spaces before and after are left out.
  `ta-tools i18n mod` writes every key in this form.
- **Any text, whatever data it comes from.** A mod may translate the original game's units as well
  as its own. A mod of translations alone translates the game itself.
- **The mod's own name and description** (in `mod.toml`) translate the same way: the launcher's
  mod library and the mod's page show them in the player's language. So do its
  [computer players](#computer-players-of-a-mods-own)' names, descriptions, options and choices,
  where the seats show them.
- **Load order.** Where two mods in play translate a text, the later in the load order wins.
- **Only the game's data.** The interface's own text (its buttons, menus and messages) is TA
  Reborn's: a mod's file cannot change it.
- **Never in a battle's state.** The data stays in English. The game shows a translation where
  it shows the text, and the simulation, multiplayer, saved games and replays read the English.
  A mod of translations alone keeps nobody out of a multiplayer game, and no saved game or replay
  needs it ([above](#saved-games-replays-and-multiplayer)). Translations are no part of a mod's
  digest: adding or editing them leaves the saved games and replays made with the mod as they
  were.
- **When it shows.** A change of language in the options shows the translations at once, in a
  battle too.
- **Folders, not archives.** The game reads `lang/` from a mod's folder. A mod that is one TA
  archive has none; the launcher installs packages (`.zip`, `.7z`, `.rar`) as folders, so their
  `lang/` is kept.
- **The game's own searches** find a unit by its name in the player's language or in English
  (the encyclopaedia, the chat's unit names).

`ta-tools i18n mod <mod folder>` writes `lang/template.toml`: every text the mod brings, as the
game shows it, grouped by the file it comes from, its `mod.toml`'s words first (its name and
description, its computer players').
Copy it to `<code>.toml` and fill in the translations. Run again after changing the mod: it adds the
new texts (empty) to every language there, keeps the translations, lists after them those of
other texts the game shows with the mod (the original game's, another mod's), and last, as a
comment's heading says, those of no text the game shows. `--all` writes every text the game shows
with the mod, the original game's too, for a mod that translates the game itself; `--mod` mounts
the mods it needs under it.

**MOD INFO**'s check reads the files as the game does. It tells of a file that does not read
(`lang.unreadable`, with the line), a file named for a language the game does not speak
(`lang.language`, with the code it likely meant: `pt` is `pt-BR`), a translation that is no text
(`lang.not_text`) or that loses or adds a placeholder in braces (`lang.placeholders`): warnings.
Strings that match no text the game shows with the mod are notes (`lang.unused`): a unit renamed
since, or a typing slip. The report's **IN THIS MOD** counts the languages, with the strings each
translates.

### Computer players of a mod's own

A mod may bring computer players of its own: programs that play a side as TA Reborn's own
computer players do. Each is offered for every computer's seat when a skirmish or a multiplayer
battle is set up, after TA Reborn's own, with its options. It is a WebAssembly component the game
runs in a sandbox, the same on every computer of the battle.

TA42 AI, the computer player that comes with TA Reborn, is one (`assets/mods/ta42`, built from
`sdk/ta42`, whose README tells how it plays). Its manifest, its `style` option's choices cut short:

```toml
[[computer_player]]
id = "ta42"
name = "TA42 AI"
description = "Charts the map in zones and keeps a ledger of the threats in each; builds what the fighting calls for, recalls its forces to defend home, and pulls its damaged units back to be repaired."
module = "ai/ta42.wasm"
follows_signals = true

[[computer_player.option]]
id = "difficulty"
name = "Difficulty"
choices = [{ id = "easy", name = "Easy" }, { id = "normal", name = "Normal" }, { id = "hard", name = "Hard" }]
default = "normal"

[[computer_player.option]]
id = "style"
name = "Style"
choices = ["general", "rush", "turtle", "tech", "air", "land", "naval", "random"]
default = "general"

[[computer_player.option]]
id = "profile"
name = "Map's unit limits"
description = "Each of TA's maps names an AI profile: how many of each unit its computer player may build, by difficulty (on a sea map, few land units). Kept to, TA42 AI plays the map's theme, as TA's own did; it plays stronger without them."
choices = [{ id = "ignore", name = "Ignore them" }, { id = "keep", name = "Keep to them" }]
default = "ignore"

[computer_player.lines]
ready = "TA42 online. {zones} zones charted, {deposits} metal deposits among them."
push = "Pushing into enemy ground with {count} units."
recall = "Base under threat: {count} units called home to defend it."
```

| Key | What it does |
| --- | --- |
| `id` | Its id among the mod's computer players: letters, digits, `-` and `_`, at most 32. A battle's setup, a saved game and a replay name it by the mod's id and this: keep it from version to version. |
| `name` | Shown on the seats; its id when left out. |
| `description` | Shown with its name. |
| `module` | Its module in the mod: `ai/<name>.wasm` (a folder installs keep), at most 64 MiB. |
| `[[computer_player.option]]` | What a player chooses for it, at most 8, each given to the module as it starts by its id and the id of the choice made: `id`, `name`, `description`, `choices` (at most 32: a string each, its id and name alike, or `{ id = "..", name = ".." }`) and `default` (a choice's id; the first choice when it is none of them). |
| `follows_signals` | `true` when it acts on its allies' signals (Alt+drag on the map: attack, defend, metal, energy) as TA Reborn's own computer players do: the game greets its allies for it at the start, and tells them how to signal it, as it does for its own. Left out, it says nothing for it. |
| `[computer_player.lines]` | What it says in the battle's chat, each line's words in English by the key its module says it by (letters, digits, `-` and `_`, at most 64; none of the computer player's own keys, `id`, `name`, `description`, `module`, `follows_signals`, `option`, `lines`: one of those under this line is taken for the computer player's, written below the wrong line, and left out, the mod's check noting it): `{name}` is a blank the module fills ([its voice](#computer-players-of-a-mods-own), below). |

Their names, descriptions, options, choices and lines translate through the mod's `lang/` as its
data does ([translations](#translations)), a line's translation keeping its blanks as written, and
`ta-tools i18n mod` lists them.

**Making one.** `ta-tools ai new <folder>` makes a Rust project for one, with the mod it plays in:
from the kit's example, a small and complete computer player (extractors, power, a factory, waves
at the enemy), or with `--from starter`, from the starter kit, TA Reborn's own computer player
built as a module, which plays move for move as the game's own until it is changed. A computer
player implements `ComputerPlayer`: `new` sees the battle as it starts, with its options, and may
refuse to play, saying why; `think` gives each turn's orders. `ta-tools ai build <folder>` builds
it (with Rust and its WebAssembly target: `rustup target add wasm32-unknown-unknown`), makes the
module a component of the computer players' contract, loads it as the game does and writes it
into the mod. The kit, [`sdk/`](../sdk/README.md), is MIT OR Apache-2.0; the starter kit is the
game's own computer player, GPL-3.0-or-later, as the game.

**Trying one.** `ta-tools soak --mod <mod folder> --ai <id>[:option=choice,...]` plays a battle
with it against TA Reborn's own (`--against hard`, or another mod's computer player) and tells
how it went: its thinks, how long they took, how much of their allowances they used, and whether
it stopped; with `--details`, which of its questions to the game took the time
([below](#a-battle-of-computer-players-ta-tools-soak)). It plays the battle twice, to
prove it plays the same each time, as multiplayer needs. In the game, turn the mod on and choose
the computer player for a seat on the skirmish page or in a multiplayer lobby: its options show
under it, and an income and build power bonus as for TA Reborn's own.

**In the launcher.** The Mods page shows a mod's computer players in its details, a card each:
its name and description, its options with the choice a seat starts with, FOLLOWS YOUR SIGNALS
(`follows_signals`) and TALKS IN THE CHAT (`[computer_player.lines]`), and whether the game offers
it, or why not (its id, module or options not as the game needs them, its module missing, or one
its check found the game cannot start). PLAY AGAINST IT turns the mod on and opens the game's
skirmish page with the computer player in every computer's seat against the player (the game's
`--skirmish-ai <mod id>/<its id>`). A mod that brings computer players and nothing else a battle
reads (its files all in `ai/`, or translations, documents and pictures besides) is a COMPUTER
PLAYER in the library; one that brings units too is a mod as any other, tagged COMPUTER PLAYER on
its card. The toolbar's COMPUTER PLAYERS lists only the mods that bring them, and the library's
search finds a mod by its computer players' names.

**The rules.**

- **The same on every computer.** Every computer of a battle runs every computer player, in
  lockstep: their orders never cross the network. Nothing outside the battle reaches one: no
  clock, no files but the battle's own under `ai/` (below), no network, no randomness but the
  battle's seed. Its arithmetic is exact, floats too.
- **Its turns.** It thinks every half second of the battle (15 ticks), on the half second's
  first tick, with every other computer player of a mod made with the kit of 1.2 or later
  (TA Reborn's own take turns spread over the half second). The game thinks those turns side by
  side, each on a core of its own, so the battle waits for the longest of their turns rather than
  for them all one after another. Its orders are carried out from the next
  tick on. One made with a kit of 1.0 or 1.1 keeps the turn of its own it had.
- **Its side's view.** It sees its own units and its allies' whole, its enemies as its side sees
  them (in sight, or as radar and sonar contacts), every feature and the map; its questions are
  answered as its side would learn the answers. It gives orders to its own units only. It knows
  its own units' kills and experience, and so their ranks (`Unit::kills`, `xp`, `rank()`; a player
  sees no other's), and which of its units were hit since its last think (`battle.hits`: when,
  by which weapon type, and who fired, where its side may know: a unit of its side, or an enemy's
  in sight or on its radar or sonar, as the player's warnings of units under attack go; those
  destroyed since too, the hit that ended them). An attack
  order is fired whatever the ground in the way, as in TA: `Battle::clear_shot` asks first whether
  a unit of its side has a shot the ground would not stop, at a place or at an enemy in sight.
- **The map's keys and the battle's files.** It is given the map's own keys as its OTA file
  writes them, the header's and those of the battle's schema (`Battle::map_keys`: the profile the
  map names for TA's computer players, `aiprofile`, among them), and may read every file under
  `ai/` of the battle's content, whole: the game's install, TA Reborn's own files and the mods
  turned on, of a file several have the last mod's, as the game reads every file; beneath them, the
  files of the mods of computer players alone whose computer players the battle seats (below), in
  the order of those mods' ids (a file one of the others also has is the other's); a mod of
  computer players alone the battle does not seat brings none. Up to 32 MiB of
  them in a battle, each file counted once however often it is read. TA's AI profiles are there
  (`ai/<profile>.txt`), and so are tables of the mod's own: a computer player can be tuned by files
  its mod, or another mod, brings. Every computer of a multiplayer battle has the same files, as the
  lobby makes sure; the game reads them all as the battle's first computer player of a mod starts,
  never in the middle of the battle (up to 64 MiB of them, in the order of their names: those past
  it are missing on every computer alike).
- **A mod of computer players alone counts only where they play.** A mod that brings computer
  players and nothing else of a battle's (`ta_vfs::mods::counts_only_where_seated`: its files under
  `ai/` only its modules and those in `ai/<its id>/`, a folder for its own tables) changes no
  battle that seats none of its computer players: such a battle is the same with it on as off. So
  a multiplayer lobby asks for it only from those in a lobby that seats one of its computer players
  (each person's seat says when they lack it, or have another version, and the battle waits; a
  player coming back to the battle is checked as well), a saved game or replay names it only when
  its battle seated one (or when another mod it keeps depends on it), and having it on or off never
  keeps anyone out of other battles. Its files are read as it has them, whatever a mod after it
  replaces `ai/` with. A mod that brings anything more (units, a map, a profile under `ai/` any
  computer player may read) counts in every battle, as every mod does.
- **Marks for its maker.** It may draw on the battlefield for you, its maker, what it is about:
  dots, lines and circles laid on the ground, and words (`Battle::mark`, `Mark::point`, `line`,
  `circle`, `label`; up to 1,024 a think, a label's first 64 bytes). The game shows them over the
  battlefield and the minimap when it runs with `TA_AI_DEBUG=1`, each think's until the next, and
  in the view's corner how each computer player of a mod is doing: its thinks, its last think's
  share of its allowances, its memory and marks, or why it stopped. Nothing changes in the battle,
  and nobody sees them without the switch; in a multiplayer battle, a player sees only those of
  the computer players whose armies the interface shows them (their allies', and everyone's once
  the battle is over). A battle played with the switch counts for no career.
- **Its voice.** It may speak in the battle's chat, each player hearing it in their own language.
  It answers its allies' signals as TA Reborn's own do (`Battle::answer`: `Answer::WillAttack`,
  `Defending`, `Sent`...), the game wording them, and says the lines its manifest gives it
  (`Battle::say(Audience::Allies, "retreat", &[("where", Blank::Player(2))])`), to one ally, its
  allies or everyone, their blanks filled with numbers, unit types' names and players' names as
  each player knows them. Lines to everyone from an enemy are heard as the ENEMY TRANSMISSIONS
  setting says; one with lines of its own speaks for itself, and TA Reborn's enemy personas say
  nothing for it. A think (or the start) says at most 4 things, answers and lines together, and a
  computer player 12 in a minute of battle; the rest, a key its manifest does not have, and a line
  past 200 characters once filled (cut there) are not heard as meant, and `ta-tools soak` reports
  them. What it says changes nothing in the battle: every computer runs it and shows its own player
  what they hear; a saved game or a replay plays over none of it.
- **Allowances.** Each think may burn 1,000,000,000 fuel (about as many WebAssembly instructions)
  and ask the game for 40,000,000 units of work; its start, four times as much. It may ask what is
  left (`allowance()`), to stop a search in time. Its memory is held to 512 MiB. One that runs
  past an allowance, panics or gives an order not its own is stopped at the same think on every
  computer: TA Reborn's own computer player plays on in its place, the memory the module held is
  given back, and the players are told. One whose module does not start, or is larger than 64 MiB,
  is replaced so from the start, and so is one whose mod is not in play (turned off since the
  skirmish was set up, or a saved game opened without it). TA Reborn's own plays at the seat's
  difficulty where the computer player has an option `difficulty` chosen `easy`, `normal` or `hard`
  (as TA42 AI's and the starter kit's are), at normal otherwise: name yours so to have it kept.
- **Its speed.** The game compiles a module once and keeps it compiled, in its settings folder's
  `cache/computer-players` (the 16 last used), for later battles and runs. Each question a computer
  player asks the game is a call out of its sandbox, far slower than reading its own memory: ask
  for an area once rather than cell by cell where you can. The kit keeps what occupies a cell
  (`Queries::occupant`) for the rest of the think once asked, and the ground's regions
  (`World::component`) for the battle, a row of the map at a time as first asked: they never
  change once the battle has loaded, so mapping the whole ground costs a call a row.
  `World::component_row` hands a whole row over at once: a sweep of the map's every cell (a
  distance field, zones) read so takes a fraction of what a call to `World::component` a cell
  takes, on the largest maps most of a think's allowance less. A search that asks whether places
  are in a unit's reach (`World::region_within`) may likewise work out a whole area from the rows
  once, as TA42 AI's site searches do (`sdk/ta42/brain/src/map.rs`, `Near`). Fuel counts every
  instruction alike, whatever it works on: a sweep of the largest maps' million cells a byte at a
  time, some seventy instructions a cell, takes a sixth of a think; WebAssembly's SIMD
  (`core::arch::wasm32`: its whole-number operations come out alike on every computer, and relaxed
  SIMD is off) works on sixteen cells at once, as TA42 AI's distance fields and the starter kit's
  do (`Lanes`, in the same file and in the starter's `map.rs`), in a fortieth. The kit's projects
  build with SIMD on (`target-feature=+simd128` in `.cargo/config.toml`), so the compiler uses it
  where it can of its own accord too: TA42 AI thinks on some 6% less fuel for it, deciding the
  same (a project made with an earlier kit can add it to its own `.cargo/config.toml`). A search
  over many places, each asked several things, costs what it asks of the places it turns down:
  ask the cheapest first. Whatever the order, the first place every check holds for is the same,
  but on the largest maps it decides whether a search costs a fraction of a think or a quarter of
  it. TA42 AI's searches for a building's place (`find_site_where`) ask the builder's reach first,
  from a map of it worked out once, then whether the game lets the building go there, then what
  the module keeps itself (planned for something else, under fire, failed there lately), and the
  ground round the place, its lanes and a factory's way out, last; and of a few dozen places at
  most, whether a building there would shut its units in (`sdk/ta42/brain/src/ways.rs`).
  `ta-tools soak --ai` says how long each think took, and with `--details` which questions took it.
- **Versions.** The kit and the game speak a contract (`sdk/wit`), its version in the kit's
  `wit` folder (`ta-reborn:computer-player@1.2.0`). A later version adds to an earlier one and
  changes nothing in it, so the game runs computer players made with an earlier kit of the same
  first number as they were: one made with the kit of 1.0 plays on, on its own turns. One made for
  a later version than the game's is not offered: the mod check says to update TA Reborn. A
  project builds with the kit it was made with, its `kit/` folder: to give a computer player what
  a later version adds (1.1: its units' kills and hits, the ground's regions a row at a time;
  1.2: its turns with the others', above), put the `kit/` of a project a later `ta-tools ai new`
  makes in place of its own (from the starter kit, with your changes to `kit/ta_ai` carried over)
  and build it again. What it did before, it does the same, on the turns of the kit's version.
  From the starter kit, keep the new `kit/ta_ai`'s `SkirmishAi::think_on`, which leaves the turn to
  the game: the one before 1.2 looked at the turn itself, and built with the kit of 1.2 it would
  think only when it plays the battle's first player.
- **Where it plays.** In skirmishes and multiplayer battles. Campaign missions, scenarios,
  Conquest and the launcher's quick battle keep TA Reborn's own. A saved game's computer players
  start again as it loads and play the battle over to where it was saved; a replay needs none
  (it keeps their orders).
- **Everyone has the mod.** In multiplayer every player has the same mods, and so the same
  modules, as the lobby makes sure; it compares the mod's computer players as its manifest names
  them too (ids, modules, options and choices; not their names), so change those with the mod's
  version. Saved games and replays name the mod as they name every mod in play.

**MOD INFO**'s check (and `ta-tools validate-mod`) reads each as the game does. An id, option or
choice that is not sound, or a module missing, larger than 64 MiB, not a component of the
contract the game runs or with a start function (a module's code runs from its `init` on), is an
error (`computer_player.*`): the game would not offer it, or TA
Reborn's own would play in its place. A default that is none of its choices is a warning, and so
is a line nobody would hear as meant (a key its module cannot say it by, no words, braces that make
no blank, more than 8 blanks); a module in `ai/` no computer player names, or a line longer than the
chat shows (200 characters), a note. **HOW TA REBORN PLAYS IT** lists them
(`engine.computer_players`), and the mod's other files under `ai/` as theirs to read
(`engine.ai_files`).

### Archives or loose folders

TA's archives are one format (`HAPI`) under five extensions: `.hpi`, `.ufo`, `.ccx`, `.gpf`,
`.gp3`. A mod may be loose files, archives, or both.

- Loose files are the easiest to work on: change a file, **RESCAN**, try it.
- Archives are how TA's mods were published, and how many players will drop yours in. A single
  archive is a mod by itself, its id its file name.
- Within one mod, archives are layered by extension, `.hpi` under `.ufo` under `.ccx` under
  `.gpf` under `.gp3`; of two with the same extension, the alphabetically first wins, as in TA.
  Loose files are over them all.
- An archive named like one of the original game's (`totala1.hpi`, `rev31.gp3`…) replaces it
  ([below](#replacing-the-original-games-archives)). Name your archives after your mod unless that
  is what you mean.
- In a folder mod, an archive that does not read is passed over (the log says so, the check
  reports an error). A mod that is a single archive that does not read leaves every mod out.

### How mods are mounted

As it starts, the game builds one file system of TA's data, in layers, each over those before:

1. **The original game.** Its archives as TA mounted them (`rev31.gp3` over `btdata.ccx` over
   `ccdata.ccx` over `totala1.hpi`), and the loose files in its folders under all of them. Left
   out: the archives the mods that are on replace, and the archives that mods made for other
   engines put in TA's folder.
2. **TA Reborn's own content**: its maps and the rest of `assets/reborn` beside the program.
3. **The mods that are on**, in the resolved load order.

The load order is resolved from the settings' list: each mod's `depends` come before it (an error
when one is not on, when they make a circle, or when they nest more than 64 deep); then its
`load_after` wishes, where they close no circle; otherwise the player's order. Every mod is read
before any is mounted: if one cannot be read, or the order does not resolve, none is mounted.

Everything that reads the game's data mounts it this way: the game, the map editor, the launcher's
check, previews and maps, `ta-tools` and the tests (`ta_vfs::mods::mount`, in
`crates/ta_vfs/src/mods.rs`).

### Replacing the original game's archives

Mods used to be installed by copying their files into TA's folder, so an archive named like one of
TA's overwrote it. TA Reborn mounts it so: with the mod on, the install's archive of that name (in
any case) is not mounted at all, and the mod's is mounted with the mod. An empty placeholder of
that name (no `HAPI` header, or no file in it) blanks the original's.

`replaces` names more: archives at the top of TA's folder that the mod takes the place of without
shipping one (an archive its read-me told players to remove):

```toml
replaces = ["btdata.ccx"]
```

The names are file names, in any case, without folders. The launcher's installer writes the
placeholders it finds beside a package's content here. TA: Enhanced is the example: its whole game
is in `rev31.gp3`, beside stubs of `totala1.hpi` and `ccdata.ccx` and an empty `btdata.ccx`. (A
copy of TA: Enhanced installed before this rule is known by its catalogue id.)

Use it sparingly: whatever only the replaced archive held is missing with your mod on, TA's own
units among it, and the check tells where that is used.

### Renamed folders

Several mods came with a copy of TA's engine patched to read folders of their own in place of TA's:

| Mod | Its folders | Read as |
| --- | --- | --- |
| Total Mayhem 11.3 | `guim`, `unitpicm`, `weaponm` | `guis`, `unitpics`, `weapons` |
| TA: Escalation | `unitse`, `unitpice`, `guie`, `weapone`, `gamedate`, `downloadse` | `units`, `unitpics`, `guis`, `weapons`, `gamedata`, `download` |
| Talon 1.03 | `unittal`, `guital`, `weaptal`, `gametal`, `downloadtal` | `units`, `guis`, `weapons`, `gamedata`, `download` |
| Total Battletech 1.40 | `unitsbt`, `weapsbt` | `units`, `weapons` |

The manifest's `[rename]` table does the same. Each key is a folder of the mod's (a path within
it, in any case, each of its names an ordinary one), each value the TA folder it is read as (one of
TA's folders, or a folder in one); a manifest with another kind of entry does not read:

```toml
[rename]
"guim" = "guis"
"weaponm" = "weapons"
```

A renamed folder stands for TA's whole folder: whatever the layers below have in `guis/` is
hidden, as the mod's own engine read only its folder. Mods loaded after it can still add to
`guis/`. So do not rename a folder to add a few files: put them in TA's folder.

For a mod without a manifest, the renamed folders are found from what it holds, as the installer
finds them in a package: a top-level folder whose name starts like one of TA's (`unit…`,
`unitpic…`, `weap…`, `gui…`, `game…`, `download…`), more than half of whose files are of
that folder's kind (`.fbi`, `.pcx`, `.tdf`, `.gui`), where the mod has no folder of TA's own
name. A mod with a manifest put in a mods folder gets only the renames it declares; installed from
a package, it gets the folders found so as well. Avoid folder names that start like TA's unless
they stand in for them.

### What TA Reborn reads

TA Reborn reads TA's formats as TA's own data has them; [FORMATS.md](FORMATS.md) has the verified
details. What mod makers ask about most:

#### TA Reborn's own keys, at a glance

Beside TA's own keys, TA Reborn reads keys of its own: TA itself ignores them, so a mod that gives
them still loads in TA, without what they do. Most came with the Supreme Commander factions, each
for any mod to use; the sections below tell them in full (older ones: [Adjacency](#adjacency),
[Units that upgrade in place](#units-that-upgrade-in-place), [Enhancements](#enhancements)).

| Keys | Given by | Section |
| --- | --- | --- |
| `gamedata/sound_<name>.tdf` (a sound add-on), `base`, `[SOUNDSETS]` (`sound<n>`, `weight<n>`, `volume`, `pitch`, `priority`, `radius`, `maxplaying`, `norepeat`, `fadeout`) | The sound tables | [Sounds](#sounds) |
| `death`, `crash`, `sink`, `collapse`, `startmove`, `stopmove`, `moveloop`, `takeoff`, `landing`, `buildloop`, `reclaimloop`, `captureloop`, `buildstop`, `reclaimstop`, `capturestop`, `donebuilt`, `arrive`, `activeloop`, `open`, `close`, `shieldon`, `shieldoff` | A unit's sound category | [Sounds](#sounds) |
| `soundloop`, `soundstop`, `soundstartwater` (and TA's `soundtrigger`, now honoured) | A weapon | [Sounds](#sounds) |
| `alerts` (`commanderattacked`, `nuclearlaunch`) | A side | [Sounds](#sounds) |
| `firegaf`, `fireart`, `trailgaf`, `trailart`, `rgbcolor`, `rgbcolor2`, `thickness`, `fireeffect`, `traileffect`, `hiteffect`, `waterhiteffect` | A weapon | [How weapons look](#how-weapons-look-and-effects-of-a-mods-own) |
| `effects/*.tdf`: effects of bursts (`kind`, `count`, `size`, `life`, `speed`, `direction`, `cone`, `color`, `endcolor` and the rest) | The mod's files | [How weapons look](#how-weapons-look-and-effects-of-a-mods-own) |
| `SfxEffects`, `AdjacencyBeamColor`, `AdjacencyBeamThickness` | A unit | [How weapons look](#how-weapons-look-and-effects-of-a-mods-own) |
| `minrange`, `paralyzetime`, `paralyzeradius`, `paralyzeonfire`, `paralyzeexempt` | A weapon | [Abilities](#abilities) |
| `[TOGGLE]` (`Name`, `Weapon<n>`, `SpeedMultiplier`) | A unit | [Abilities](#abilities) |
| `RadarStealthField`, `SonarStealthField`, `RemoteViewRadius`, `RemoteViewEnergy`, `RegenAuraRadius`, `RegenAuraRate`, `RegenAuraShare` | A unit, or an enhancement | [Abilities](#abilities) |
| `ShieldHealth`, `ShieldRegen`, `ShieldRegenDelay`, `ShieldRechargeTime`, `ShieldRadius`, `ShieldHeight`, `ShieldEnergyUse` | A unit, or an enhancement | [Shields](#shields) |
| `TransportSlots`; `TransportClass` | An aircraft; its passenger | [Logistics](#logistics) |
| `CanTeleport`, `TeleportEnergy`, `TeleportTime` | A unit, or an enhancement | [Logistics](#logistics) |
| `[DRONES]` (`Unit`, `Count`, `RebuildTime`, `RebuildCostMetal`, `RebuildCostEnergy`, `Piece`, `Leash`) | A unit, or an enhancement | [Logistics](#logistics) |
| `MobileFactory`, `BuildPiece`, `BuildStanding` | A unit | [Logistics](#logistics) |
| `[DEATHSPAWN]` (`Unit`, `Count`, `Scatter`), `OnlySide`, `Capturable` | A unit | [A unit's making and its end](#a-units-making-and-its-end) |
| `captureonkill`, `capturehealth`, `captureexempt`, `capturecolors`, `[CAPTURESPAWN]` (`After`, `Unit`, `Count`, `Scatter`), `diesonhit` | A weapon | [Weapons that take over](#weapons-that-take-over) |
| `SquadSize`, `LooseOrder`, `Weave`, `RaisesWrecks`, `RaiseHealth`, `RaiseRange`, `RaiseColors` | A unit | [Units in numbers](#units-in-numbers) |
| `LandSpeedMultiplier`, `WaterSpeedMultiplier` | A unit | [Units, weapons and features](#units-weapons-and-features) |
| `BuildLineOfSight` | A unit | [Units, weapons and features](#units-weapons-and-features) |
| `trajectoryheight` (Spring's name) | A weapon | [Units, weapons and features](#units-weapons-and-features) |
| `FiringArc<n>`, `SlavedToBody<n>`, `SlavedToBodyArcRange<n>` | A unit | [Units, weapons and features](#units-weapons-and-features) |
| `noselfdamage`, `collidefriendly`, `firesfromland` | A weapon | [Units, weapons and features](#units-weapons-and-features) |
| `[LAUNCHDIRECTIONS]` (`<piece>=<x> <y> <z>`) | A unit | [Units, weapons and features](#units-weapons-and-features) |
| `IconType` (Spring's name) | A unit | [Strategic icons](#strategic-icons) |
| `gamedata/icontypes.tdf`: icon types (`shape`, `size`) | The mod's files | [Strategic icons](#strategic-icons) |
| `reborntime`, `rebornweather`, `rebornworld` | A map's OTA (`[GlobalHeader]`) | [A map's time of day, weather and world](#a-maps-time-of-day-weather-and-world) |
| `scenarios/*.toml` (TA Reborn's scenario format: `id`, `title`, `map`, `kind`, `[player]`, `[[enemy]]`, `[[ally]]`, `[[wave]]`, `victory`, `defeat`, `[mutators]` and the rest) | The mod's files | [Scenarios](#scenarios) |
| `sides`, `swaps`, `[[counterpart]]`, `player_side`, `[briefings]` (the player's choice of sides); `out_of`, `remnant` (waves out of buildings); `from_difficulty`, `until_difficulty`; `color` | A scenario's file | [A choice of sides](#a-choice-of-sides), [Waves out of buildings](#waves-out-of-buildings) |
| `music/<folder>/soundtrack.toml` (`name`, `sides`, `replaces_ta`, `[[track]]` with `file` and `part`) | The mod's files | [Soundtracks](#soundtracks) |
| `mutators/*.toml` (`name`, `description`, `[mutators]`) | The mod's files | [Mutator presets](#mutator-presets) |
| `chatter/*.toml` (`names`, `sides`, `title`, `like`, `[lines]`) | The mod's files | [Computer players' names and words](#computer-players-names-and-words) |
| `[TRANSMISSION]` (`Picture`, `Frame`, `Color`, `Heading`); `picture` | A side; a scenario's message | [A side's transmissions](#a-sides-transmissions) |

The mod check (MOD INFO, `ta-tools validate-mod`) reads all of them as the game does, and its report
("How TA Reborn plays what it uses") lists what a mod uses of the abilities, the shields, the
logistics, the keys for a unit's making and its end, the weapons that take over and the units in
numbers, and the scenarios, soundtracks, mutator presets, computer players' words and transmission
cards it brings.

#### Units, weapons and features

- A unit's script is `scripts/<UnitName>.cob`, else its model's, `scripts/<Objectname>.cob`.
- Numbers are read as 64-bit values: a mod's values past 16,777,216 keep their precision.
- Footprints are held to 1 to 256 cells a side (with a warning past that). A unit with
  `FootprintX=0` or `FootprintZ=0`, or one that does not fly and gives a `MaxVelocity` with an
  explicit `Acceleration=0`, takes no ground: it stands where it was made ([upgrade
  modules](#buildings-that-build-their-own-upgrade-modules)).
- **What stands in the way.** A feature blocks units and buildings only where its file says
  `blocking=1`, as in TA: left out, it is walked over and built over (TA's shrubs). What blocks and
  can be reclaimed (`reclaimable=1`), a builder that can reclaim (`CanReclamate=1`) clears from the
  site of a building before it puts it up, unless the feature says `autoreclaimable=0` (TA's
  dragon's teeth): that one is reclaimed by order alone, by builders on patrol and the computer
  players too, and keeps its ground until it is. A feature that leaves another in the way when
  reclaimed (`featurereclamate`) is cleared with what it leaves, up to eight of them one after
  another; one that turns into itself again never clears, and bars the site.
- **A builder's line to its work.** `BuildLineOfSight=1` makes a builder work only on what it has
  a clear line to over the ground: from its eye (about its size over where it stands) to a unit's
  height over the middle of what it works on, or over the point of it nearest the builder. Hills
  and ridges are in the way; water, units, buildings and trees are not. Within its reach
  (`BuildDistance`) with the ground in the way, it goes on for its work, round a ridge if it must,
  and starts as soon as it has it in sight; where its way ends with the ground still in the way,
  the order is given up as one out of reach is. It goes for building, helping to build, repairing,
  reclaiming, resurrecting and capturing alike. One that finds its own work round itself
  (`DefaultMissionType=AssistPatrol` or `RepairPatrol`: an engineering station) or cannot move
  leaves such work alone, one on patrol passes it by, and one that flies looks down on its work:
  the key changes nothing for it. The Supreme Commander factions' builders have it: their reach, five times TA's, went over the
  hills of TA's maps (their Commander built through The Pass's ridge). Without it, a builder works
  on anything within its reach, as TA's do.
- **Speed by where it is.** `LandSpeedMultiplier=` and `WaterSpeedMultiplier=` (shares of its
  `MaxVelocity`; none given, 1: its whole) set a unit's top speed on land and in the water: in the
  water where there is water under it and its waterline is at or under the surface (a walker or a
  vehicle on the sea bed, a hovercraft on the water, a ship always). The Supreme Commander
  factions' Salem walks at half speed on land (`LandSpeedMultiplier=0.50`), their Megalith a
  quarter faster on the sea bed (`WaterSpeedMultiplier=1.25`). A unit someone drives and a
  formation's march go by it too. Aircraft fly at their own speed whatever these say.
- A unit carries up to **eight weapons**, `Weapon1` to `Weapon8` (TA's own carry three at most).
  For each, the engine calls TA's script functions for the first three slots (`AimPrimary`,
  `AimFromPrimary`, `QueryPrimary`, `FirePrimary`, then `...Secondary` and `...Tertiary`), or the
  numbered ones for any slot (`AimWeapon1` to `AimWeapon8`, `AimFromWeapon<n>`, `QueryWeapon<n>`,
  `FireWeapon<n>`, as Spring names them): a script defines one or the other. A weapon's bad
  targets are `wpri_`, `wsec_` or `wspe_badTargetCategory` for the first three, or
  `BadTargetCategory<n>` for any slot (`n` from 1), else the unit's `BadTargetCategory`. TA
  itself never fires a fourth weapon, and the mod check reads the numbered functions too.
- **A weapon that never fires.** A turret (`turret=1`) or a missile launched upright (`vlaunch=1`) with
  an `ID` fires once its aim function has answered 1. A script without that function never lets it, as in
  TA: the unit counts as unarmed, and with `CanAttack=1` it can still be sent to attack, as near as the
  weapon would reach (a radar or a jammer that goes along with an army). Any other weapon needs no aim
  function. The mod check tells of each.
- **A fixed gun's bearing.** A weapon without `turret=1` fires only at targets within its `Tolerance`
  of the way its unit faces, in angle units of 65536 to a circle (`Tolerance=3000`, about 16°, where it
  gives none), and a unit that stands turns to its target for it. `Tolerance=32767` fires all round, as
  TA's torpedoes and depth charges do. Missiles launched upright (`vlaunch=1`) need no bearing, nor do
  homing shots (`tracks=1`) of a unit whose file says which way its shots leave (`[LAUNCHDIRECTIONS]`).
  For a turret `Tolerance` is how far its target may move off the last aim before the gun holds its
  fire for the next (5° at the least).
- **A weapon's only targets.** `OnlyTargetCategory<n>` (Spring's name; `n` the weapon's slot,
  from 1) names the categories of the only units the weapon takes on: of its own accord, firing
  back, and by order too. Told to attack any other unit, or a place on the ground, it does not
  fire (an attack order none of the unit's weapons may take ends at once); nor does it take on a
  unit it names where it cannot hit it (an aircraft landed, for a `toairweapon=1` weapon). TA's
  `toairweapon=1` alone keeps a weapon's own choice of targets to aircraft, an attack order still
  firing it at anything, as TA Reborn plays TA's own units. The Supreme Commander factions'
  anti-air, which shoots aircraft alone in its game, says `OnlyTargetCategory<n>=VTOL` beside it.
- **A turret's arc.** `FiringArc<n>=<heading> <spread>` (degrees; `n` the weapon's slot, from 1)
  keeps the weapon in that slot to an arc: it takes on, aims at and fires at only what lies within
  `<spread>` either side of `<heading>`, counted as a unit's heading is (0 its front, its +z; 90
  towards its +x; -90 towards its -x), as seen from where the weapon aims from
  (`AimFromWeapon<n>`). A target out of it, an attack order's too, is left to the unit's other
  weapons, and the weapon takes on one within it meanwhile. With no arc, or a spread of 180 or
  more, a weapon turns all round, as TA's do. `SlavedToBody<n>=1` beside it turns the unit itself,
  standing, to bring its target into the arc (the first such weapon with a target says which
  way), and `SlavedToBodyArcRange<n>=<degrees>` as near its front as that, either side, where the
  arc reaches so near: facing its target so, its other weapons facing ahead bear as well. A unit
  on its way keeps to its way, and its weapons fire as their arcs meet their targets. The Supreme
  Commander factions' Fatboy fires each of its four guns over its own side (`FiringArc1=70 102`,
  `FiringArc3=-70 102`...), never across the middle of its hull; their Riptide turns to face what
  it fights (`FiringArc1=0 12`, `SlavedToBody1=1`, `SlavedToBodyArcRange1=5`), and their ships
  keep their targets off their sterns.
- **Whom a weapon's shots spare.** `noselfdamage=1` keeps a weapon's blasts off its own unit
  (others near by still take them), as no weapon of Supreme Commander's hurts its own unit;
  `collidefriendly=0` lets its shots pass through the units of its side and its allies, meeting
  only enemies and what they were fired at (friends near where they burst still take their
  blast), and its unit fires it with a friend in the way, minding only its blast, as lasers, other
  straight shots and flames do without it; TA's own shells and missiles burst on the first unit in
  their way. `firesfromland=0` keeps a weapon for its unit in the
  water: an amphibious unit or a hovercraft fires it there, on the sea bed or afloat, and not on
  dry land (the Supreme Commander factions' Fatboy keeps its torpedoes for the sea).
- **Missile defences by class.** A weapon's `interceptor` and a missile's `targetable` are read
  as sets of classes, bits of a number, as the Spring engine reads them: an interceptor shoots
  down a missile whose `targetable` shares a bit with its `interceptor`. TA's own all say 1 (its
  anti-nukes take its nukes, EMP and tactical missiles), so they play as ever; a mod may keep its
  defences apart, say `targetable=1` on its nukes and `interceptor=1` on its anti-nukes,
  `targetable=2` on its tactical missiles and `interceptor=2` on its tactical missile defences
  (as the Supreme Commander factions do: an anti-nuke never wastes itself on a cruise missile,
  and a tactical defence never stops a nuke), and `interceptor=3` takes both. A weapon whose
  number is not 0 is an interceptor (or targetable) as before, but one of TA's class alone
  (`interceptor=1`) fires from its stock, as TA's anti-nukes do: with no `stockpile=1` it never
  fires and shoots nothing down, a range circle (TA: Escalation draws its artillery's reach with
  them): a selected unit carrying one shows its weapons' reach. Give an interceptor that keeps no
  stock a class of its own (`interceptor=2`) and it fires at its reload. An interceptor fires once
  the missile is within its `range` (its `coverage`, where that is larger; with no range, wherever
  it is): TA's anti-nukes reach across TA's maps, and a tactical defence with a range of a few
  hundred px takes the missiles as they come down on what it covers, so give its shot the speed to
  meet them there. The no-nukes mutator leaves out what fires or stops the strategic class (bit
  1), and the computer players build anti-nukes against strategic silos alone and count only the
  defences of a missile's classes in its way.
- **Missile speeds.** A missile leaves at its `startvelocity` (none: at its `weaponvelocity`, or
  launched upright with a `weaponacceleration`, at rest) and its `weaponacceleration` takes its
  speed towards its `weaponvelocity`, stopping there: up to it, or (a negative acceleration) down
  to it. One launched faster than its `weaponvelocity` is never pulled down to it, and with a
  negative acceleration slows as it flies (no slower than half a pixel a tick, never turned
  about): TA: Escalation's vertical missiles say `weaponvelocity=-10` and slow from their start
  speed. Launched upright (`vlaunch=1`) at a negative `startvelocity`, a missile goes straight
  down. Its `flighttime` is its life: give one that slows the time to get where it is sent.
- **A missile's arc.** `trajectoryheight=` (TA Reborn's, under Spring's name; a guided missile:
  `guidance`, `tracks` or `vlaunch` with a `turnrate`) makes it fly in an arc: it steers for a
  point over its target as high as its distance across from it times this, the point coming down
  to the target as the distance closes, so it climbs, turns over and comes down onto its target
  from above. Not launched upright, it leaves at that point too (1: at 45° over level ground).
  At 1, with a climb out of an upright launch (`vlaunch=1`, `weapontimer=0.5`) and half a turn a
  second (`turnrate=32768`), a missile tops out some two fifths as high as its target is far and
  comes down at 75° to 80° (the Supreme Commander factions' missile trucks' and cruisers' tactical
  missiles); turning slower than that, one sent at a target near it may circle over it. None,
  or 0, flies straight at its target (TA's own); at most 4. A `cruise` missile launched upright
  crosses the map level instead, as TA's strategic missiles.
- **Where a shot leaves from.** The piece the weapon's `Query` function names, where it is once
  the weapon's `Fire` function has run as far as its first wait (`sleep`, `wait-for-turn`,
  `wait-for-move`): a fire function may move that piece into place before the shot leaves (as TA:
  Escalation's C.O.R.E. brings its launch points back into its pods), or kick it back, and the shot
  leaves from there. The query is asked first, so a fire function that switches barrels for the
  next shot flashes the barrel the query named. (A fire function that kicks its barrel back before
  its first wait sends the shot off from down the barrel: kick it after a `sleep 1`.)
- **Which way a shot leaves.** A shot sets off at its target (one launched upright, `vlaunch=1`,
  straight up), whichever way its piece points. A unit's file may give a piece a way of its own:
  `[LAUNCHDIRECTIONS]` inside its `[UNITINFO]`, a line a piece, `<piece>=<x> <y> <z>;`, the way the
  piece points with the unit at heading 0 and none of its script's turns (before any unpacking), in
  the unit's frame: x to the unit's left, y up, z ahead, of any length. Every shot of a weapon
  leaving that piece (but a bomb) sets off along it, turned as the fire function has left the
  piece and every piece it hangs from (an aim, an unpacking) and as the unit stands: one launched
  upright climbs along it for its `weapontimer` instead of straight up, then turns over as ever; a
  guided missile or a torpedo comes round onto its target from there at its `turnrate` (a torpedo
  over the water falls into it first; one fired by a unit out of the water, a walker on the shore
  or an aircraft, sets off at its target as ever); a shot that does not steer flies on along it, so give the
  way only to pieces that point at what they fire at, or to shots that steer. A piece the model
  does not have is left out, with a warning in the log. The Supreme Commander factions give it to
  the missile rails off the vertical (the Viper's, the Evensong's, a missile truck's launcher raised
  for its salvo) and to the tubes fixed to a hull that fire homing shots (the Monkeylord's and the
  Megalith's torpedo and anti-air tubes, the ships' and submarines' torpedo tubes), as Forged
  Alliance sends every projectile off along its muzzle:

  ```
  [UNITINFO]
  	{
  	...
  	[LAUNCHDIRECTIONS]
  		{
  		Missile=0 0.5736 0.8192;
  		}
  	}
  ```

#### Sides of a mod's own

A mod adds sides without replacing the game's side data, which would take another mod's sides
away: a `gamedata/sidedata_<name>.tdf` (any name after `sidedata_`) adds its `[SIDE<n>]`
sections after the game's sides (and any other add-on's, in order of their paths), and joins
its `[CANBUILD]` lists to the game's. A side named as one before it is passed over. The sides
are numbered on from the game's. What a side does not lay out of its own for the classic
interface (the places of its resource bars and numbers, its logo, its lettering), it takes box by
box from a side before it drawn in the same panels (its `intgaf`), else from the first side: a side
may name its art and nothing more. The Supreme Commander factions add theirs so
(`gamedata/sidedata_supcom.tdf`).

A side's emblem in the classic interface (at the top left, and in the unit bar for the unit
selected) is where its side section names it, with two keys of TA Reborn's: `logogaf`, a GAF in
`anims/` (TA's `logos` where not given), and `logo`, its entry there (`<side name>32Lt` where not
given). Its frames are the players' colours in their order, as TA keeps Arm's and Core's
(`logos.gaf`'s `Arm32Lt` and `Core32Lt`: ten frames of 32 × 32, drawn into the side's `LOGO` and
`LOGO2` boxes); with fewer, the last serves the colours after it. TA's own sides name none: theirs
are found by their names. Where the entry named is not there, a side has TA's by its name (Arm's
for a name beginning ARM, Core's for one beginning COR), else TA's plain square of the player's
colour (`32xlogos`). The Supreme Commander factions name theirs in their mod's own GAF
(`logogaf=supcomlogos; logo=UEF32Lt;`).

##### A side's transmissions

What a computer player says ([its words](#computer-players-names-and-words)), and what a scenario's
messages say on a side's link, comes in on a card at the top left of the battlefield: the side's
Commander on a little screen, lit in the player's colour, the words beside it. A `[TRANSMISSION]` in
a side's section gives its card another look:

```text
[SIDE0]
{
    name=RAIDERS;
    commander=RAIDBOSS;
    [TRANSMISSION]
    {
        Picture=bitmaps/raiders_chief.png;
        Frame=bitmaps/raiders_frame.png;
        Color=1 0.45 0.1;
        Heading=STOLEN FREQUENCY;
    }
}
```

- **`Picture`** is what the screen shows: a PNG, a JPEG, a GIF (its first frame) or a PCX, by its path
  from the top of the mod, its middle filling the square screen; or a unit's `UnitName`, for that
  unit's portrait. The scan lines, the static and the light fall on it as on any other.
- **`Frame`** is a picture laid over the screen and a little round it, its middle clear, in place of
  the brackets at the screen's corners: of 104 parts a side, the screen has the middle 88 (in a frame
  of 416 × 416 pixels, the middle 352 × 352).
- **`Color`** lights the card in place of the player's colour: red, green and blue, 0 to 1.
- **`Heading`** stands in place of INCOMING TRANSMISSION, translated as the mod's `lang/` has it.

Each may be left out. Pictures of up to 16 MB and 2048 pixels a side are read; one of 400 pixels has
all the card can show. A scenario's message may come with a picture of its own, for a speaker who is no
Commander: `picture` in its `[[message]]`, as `Picture` is given. The check tells of pictures that are
missing or do not read, and of a colour that is not three numbers (`side.transmission`,
`scenario.picture`).

#### Sounds

A unit's `SoundCategory` names a section of the **sound tables**: TA's `gamedata/sound.tdf`, and
after it the **sound add-ons**, `gamedata/sound_<name>.tdf` (any name after `sound_`), read in the
order of their paths. An add-on adds categories without taking TA's table from the other mods:
a category of a name before it is laid over that one key by key (its keys in place of those of
their names, the others kept), so an add-on may give TA's `ARM_TANK` a `death` and leave its
replies alone. A mod's own `gamedata/sound.tdf` still takes the place of TA's whole table.

A category's keys, each with or without a variant number (`select1`, `select2`: one picked at
random each time):

| Key | When it plays | Where |
| --- | --- | --- |
| `select`, `ok`, `arrived`, `cant` | The player selects the unit, gives it an order, it ends a move order it was given (near where it was sent), it cannot do as told. UNIT REPLIES off silences them | Over the battle (voice) |
| `underattack` | One of the player's units under fire (at most one alert every ten seconds) | Over the battle (an alert) |
| `build`, `repair`, `working` | It starts building, mending, reclaiming | Where it is |
| `activate`, `deactivate` | The player switches it on or off | Where it is |
| `unitcomplete` | A factory's unit of the player's done | Over the battle (voice) |
| `cloak`, `uncloak`, `capture` | Its cloak takes effect or drops; the player's commander captures a unit | Over the battle (voice) |
| `count5` … `count0`, `canceldestruct` | Its self-destruct countdown, and the countdown called off | Over the battle (voice) |
| `death` | It dies: in place of its blast's sound (its `ExplodeAs` weapon's `soundhit`, or TA's generic blast without one) | Where it is |
| `crash`, `sink`, `collapse` | What is left of it hits the ground falling out of the sky, starts to sink, a building comes down (TA's `xplomed2` / `xplolrg1`, `xplosml2`, `xplobld1` without them) | Where it is |
| `startmove`, `stopmove`, `moveloop` | It sets off, comes to a stop, and on its way: a loop, louder and higher the faster it goes. An aircraft's loop plays while it flies | Following it |
| `takeoff`, `landing` | An aircraft leaves the ground, sets down (`startmove` and `stopmove` where it gives neither) | Where it is |
| `buildloop`, `reclaimloop`, `captureloop` | While it builds (a factory too), reclaims, captures: a loop | Following it |
| `buildstop`, `reclaimstop`, `capturestop` | As it stops that work | Where it is |
| `donebuilt` | It is done, anyone's in sight | Where it is |
| `arrive` | It comes onto the battlefield, anyone's in sight: a Commander at the battle's start, a frame a builder starts, a unit a staged scene raises on its own. One with an `arrive` says no `unitcomplete` as it is finished (Forged Alliance's Commanders warp in in their own words, not TA's commander's) | Where it is |
| `activeloop`, `open`, `close` | While it is on and at work (finished, its upkeep paid): a loop; as it comes on and goes off | Where it is |
| `shieldon`, `shieldoff` | Its shield comes up and goes down ([Shields](#shields)) | Where it is |
| `base` | The category it takes every key it does not give from (and that one's `base`, in turn): a unit of its own sounds keeps TA's replies and countdown with `base=ARM_TANK;` | |

The loops play for the units nearest the view alone (eight moving, six at work, six buildings at
work), at a low priority, so that a battle of a thousand units leaves the voices to its guns and
blasts; each stops as its unit dies, goes out of sight or out of earshot, and with the scene.

A **sound set** is a section of a sound table's `[SOUNDSETS]` section. Its name goes wherever a
sound's file name does (a category's keys, a weapon's sound keys, a script's sounds): it plays one
of its variants, as the set says. A name no set has names a file, as in TA (`sounds/<name>.wav`;
a name with a folder is a path from the top of the game's files). A set's variants are files.

```text
[SOUNDSETS]
	{
	[TANK_FIRE]
		{
		sound1=tank_fire1;        // its variants: sounds/tank_fire1.wav...
		sound2=tank_fire2;
		weight2=2;                // a variant's chance against the others' (1 where not given)
		volume=0.7 1;             // its level, or a level at random between two (1: as recorded)
		pitch=0.95 1.05;          // its playback rate, or one at random between two (2: an octave up)
		priority=normal;          // low, normal or high: when voices run out, the lower give way
		radius=1.5;               // how far it is heard, against an ordinary sound's 1
		maxplaying=3;             // at most this many heard at once
		norepeat=1;               // never the same variant twice running
		fadeout=0.3;              // a loop of it fades out over so many seconds as it stops
		}
	}
```

A set's requests in one moment and place are one sound, as a file's are (twenty tanks firing in
one tick make one shot's sound, a little louder), whichever variants they pick. Past
`maxplaying`, a new one takes the place of the weakest of the set's (the farthest, the quietest)
where it is louder, and does not play otherwise; a loop past it waits silent for room. A set of
a name before it, in the same table or an earlier one, is replaced whole.

A weapon's sound keys:

| Key | What it plays |
| --- | --- |
| `soundstart` | As a shot leaves: every shot, or once a burst, as its first shot leaves, with `soundtrigger=1` (TA's own EMGs: their sound holds the burst) |
| `soundstartwater` | In place of `soundstart` for a shot leaving from under the water |
| `soundloop`, `soundstop` | On from its first shot while the shots keep coming (a beam's hum, a gatling's barrels), stopped once none has come for its reload and a moment more, or as its unit dies; `soundstop` as it stops |
| `soundhit`, `soundwater` | Where its shot lands, on land and on the water |

A unit's script plays a sound with `play-sound`: its number among the script's sounds, the table
TA: Kingdoms' scripts (COB version 6) carry after the pieces'; TA's own scripts have none. Each
is a sound's name (a set's or a file's), played where the unit is.

**A side's announcer.** A side's alerts are a sound category, named in its side section
(`alerts=MY_ALERTS;`) or, where it names none, the category `ALERTS_<side name>` (`ALERTS_UEF`)
of the sound tables: a sound add-on may give TA's sides theirs. Its keys, played over the battle
for the player of that side: `commanderattacked` (their commander under fire, in place of its
`underattack`) and `nuclearlaunch` (a strategic missile launched by anyone, at most once every
five seconds). TA's sides have none and keep their sounds.

**Formats.** A sound is a RIFF WAVE file (PCM of 8 to 32 bits, float, IMA or Microsoft ADPCM,
A-law or µ-law), an Ogg Vorbis file or a FLAC file; a mono Ogg or FLAC sound of `sounds/` stays
mono, so it pans with where it plays (TA's own are all mono WAVs). The check judges each as the
game's decoder reads it.

**Online,** the sound tables and the sounds are no part of what the players' computers compare:
a mod of sounds alone keeps nobody out of a battle. (A weapon's file holds its sound keys with
its figures: those are compared, as before.)

The check reads the sound add-ons as the game lays them over TA's table: a name naming a set
reaches the set and the set its files; a set that plays nothing (no `sound1=`, every weight 0),
or a key of it the game does not read as written, is told (`sound.set`); so are a category's
`base` and a side's `alerts` that name no category.

#### Campaigns and missions

A mod's `camps/` adds campaigns, and a mission OTA of its own in `maps/` takes the place of TA's of
that name (TA: Escalation and Total Mayhem ship their copies of TA's). A schema's units are read
from its `[units]` section, or, where it has none, from the section whose entries name units
(`Unitname`) whatever it is called: TA: Escalation's patched engine read its missions' units from
`[unitsE]`, as it read `unitse` for `units`. The units are those of the mod's data by name: TA's
missions with a mod that redefines `ARMCOM` place the mod's.

A mission the data with your mod cannot play is not started: the campaign page marks it
**MISSION NOT PLAYABLE**, with why, when it gives the player no units (a map made for skirmishes
listed as a mission), none the data has (a total conversion's units in place of TA's), no Commander
where it is lost with one, or when every way to win it names a unit type the data lacks. `ta-tools
--mod <folder> missions` lists the unit names a mod's data lacks mission by mission; the campaign
smoke test plays every mission with a mod ([Testing in the game](#testing-in-the-game)).

#### Scenarios

A mod's `scenarios/*.toml` adds scenarios to the Scenarios page while the mod is on. They are
written as TA Reborn's own are (`apps/ta_game/scenarios/` in its source: every key in use, with
comments) and as a player's own in the settings folder's `scenarios`:

```toml
id = "last-harbour"
title = "Last Harbour"
tagline = "Hold the docks until the fleet comes."
kind = "survive"          # survive, endless, hold, escort, strike, clock, race or battle
minutes = 15
map = "Coast To Coast"    # a map's title, or its file's name
briefing = "The Core is coming by sea. Hold the harbour for fifteen minutes."

victory = [{ survive = 900 }]
defeat = [{ lose = "commander" }]

[player]
side = "ARM"
start = "start 1"
commander = true
metal = 2000
energy = 4000

[[enemy]]
side = "CORE"
start = "start 2"
ai = "chosen"             # the difficulty the player picks

[[wave]]
at = 120
every = 90
times = 6
from = "start 2"
units = [{ unit = "CORAK", count = 6 }]

[mutators]                # a skirmish's, by the simulation's names
resources = 8
no_air = true
```

- **Where they are listed.** After TA Reborn's own and the player's, under the mod's name, in
  the load order. A scenario that cannot be played here (its map or a unit missing) is listed
  greyed, with why.
- **Their ids.** Each is known by the mod's id and its own: `<mod id>/<id>`
  (`naval-additions/last-harbour`). So none takes the place of TA Reborn's, the player's or
  another mod's, whatever its file is called, and two mods may each have a `siege.toml`. Of two
  of the mod's own files with one `id`, the first by file name is listed. A player's own
  scenario may not have a `/` in its id.
- **Its map** is one Skirmish offers with the mod on: the original game's, TA Reborn's own or
  one in the mod's `maps/`. **Its units and sides** are the game data's with the mod, by name.
- **Its words** (title, tagline, briefing, transmissions) are shown as the file gives them, or
  in the player's language where a mod's `lang/` translates them ([Translations](#translations)).
  A message may come with a `picture` of its speaker ([a side's transmissions](#a-sides-transmissions)).
- **What is kept.** A scenario's results (won at each difficulty, the best time) are kept under
  its id, so a mod's never mixes with one of TA Reborn's. The achievements for winning a
  scenario count a mod's as any other. A saved game or a replay keeps the whole file: it plays
  as it was, with the mods it was made with.
- **What goes by the difficulty.** A placed unit has `from` and `until` (`easy`, `normal`, `hard`):
  it is there from the one up to the other. A wave, one kind of unit in a wave and a transmission
  have them as `from_difficulty` and `until_difficulty` (a wave's `from` is its place).
- **Their colours.** A force's `color` is one of the ten team colours, by name (`blue`, `red`,
  `white`, `green`, `navy`, `purple`, `yellow`, `black`, `sky`, `tan`) or by number from 0.
  Without one the player is blue, the enemies red, green, purple, black and white, the allies sky,
  yellow, navy and tan; where the file gives one of those away, its usual owner takes the next that
  is free. The map on the Scenarios page shows them.
- **Checking them.** The mod check reads each as the game does and names what the game would
  refuse, with the file and the line: a file that does not read (a key it does not know among
  them), two of one id, a map Skirmish does not offer, a side or a unit the game data has not,
  position words that do not read on the map, a unit stood on the metal deposits that
  extracts none, and a `[mutators]` key it passes over (`scenario.*`). A scenario that offers
  several sides is checked on each. Every scenario's forces can be placed and pictured with the
  mod, on each side too ([Testing in the game](#testing-in-the-game)).

##### A choice of sides

A scenario is written for one side. With `sides` the player picks on the Scenarios page which one to
play it on, the commander's allegiance chosen at first:

```toml
briefing = "Your Peewees hold the ridge. Keep it."

[briefings]                       # another briefing for a side (optional)
CORE = "Your A.K.s hold the ridge. Keep it."

[player]
side = "ARM"                      # the side the file is written for
sides = ["ARM", "CORE", "NOVA"]   # the sides the player may take
start = "start 1"
commander = true
units = [
    { unit = "ARMPW", count = 6, at = "start 1 toward centre by 300" },
    { unit = "ARMBRTHA", at = "start 1", player_side = "ARM" },
    { unit = "NOVAGUN", at = "start 1", player_side = "NOVA" },
]

[[enemy]]
side = "CORE"
swaps = true                      # has the Arm when the player takes the Core
start = "start 2"
commander = true

[[counterpart]]                   # what stands for a unit on each side
ARM = "ARMPW"
NOVA = "NOVASCOUT"
```

- **What changes.** On another side than the file's, all that is the player's stands for its
  **counterpart**: the units placed, those of the player's waves, and those the goals name as the
  player's (`lose`, a `reach`'s `unit`). `commander` is the side's own by itself.
- **Counterparts.** TA's two sides are known: units whose names differ in the side's letters alone
  (`ARMSOLAR`, `CORSOLAR`), and TA's other pairs (`ARMPW` and `CORAK`, `ARMBRTHA` and `CORINT`…).
  For a mod's own side, or to have another unit, name them in a `[[counterpart]]`: a unit for each
  of two sides or more. Yours come first. The same unit for two sides keeps it on purpose. A unit
  without a counterpart stays what it is, and the mod check says so (`scenario.counterpart`).
- **Who changes with the player.** An enemy or ally with `swaps = true`: one that has the side the
  player takes gets the file's in exchange, and an ally on the file's side goes along with the
  player. Without it a force keeps its side whatever the player picks. A goal to `destroy` a type of
  unit goes along with the enemy that has it, unless another still has it as the file says.
- **For one side alone.** A placed unit, a wave or a transmission with `player_side` is there on that
  side only, just as it is written: nothing in it is exchanged. So a side can have a force quite its
  own.
- A side is offered where all it needs is in the game data: a scenario for your side and TA's two can
  be played on the two while your mod's units are missing. A scenario's results are kept under its id,
  whatever the side.

##### Waves out of buildings

A wave comes in at its `from`. With `out_of` it comes out of its force's own units of a type, a gate, a
factory or a nest, and the player can do something about it: as they fall, less of every wave comes.

```toml
[[enemy]]
side = "CORE"
start = "north"
units = [
    { unit = "CORGATE", at = "30% 15%" },
    { unit = "CORGATE", at = "50% 12%" },
    { unit = "CORGATE", at = "70% 15%" },
]

[[wave]]
at = 60
every = 60
times = 15
grow = 1.05
out_of = "CORGATE"
units = [
    { unit = "CORAK", count = 9 },
    { unit = "CORCAN", count = 2, from_difficulty = "hard" },
]
```

- **Who comes out where.** The wave is dealt out round those that stand when its time comes, each
  kind of unit in turn, and comes out on the side it goes to. It is as strong as the share of them
  that stands of those the scenario placed: with two of the three gates above, six A.K.s of nine; one
  of each kind at the least. More of them than were placed bring no more. One still being built sends
  nothing yet.
- **When none stands** nothing comes, and the goals that wait for the waves to come
  (`destroy = "everything"`, `"army"`, a type of unit) wait no longer: one to destroy every unit of a
  type is met without any of them, where the waves alone were to bring them and all they come out of
  has fallen. Give `remnant` a share from 0 to 1 and that much of each wave still comes, at the wave's
  `from` (its force's start where it has none).
- **On the screen.** The goals' panel counts how many stand, and says so once no more waves can come.
  The map on the Scenarios page points from where they are placed.
- It works for reinforcements too (`player = true`, `ally = 1`): out of the units of the player's or
  the ally's.

#### Soundtracks

A mod's soundtrack is a folder of `music/` with a list of its tracks, `music/<folder>/soundtrack.toml`.
The launcher's import of Forged Alliance's music is one ([SUPCOM_MUSIC.md](SUPCOM_MUSIC.md)).

```toml
name = "Ashes of the Core"     # shown in the options and the jukebox; the folder's name if none
sides = ["CORE"]               # BY SIDE plays it for these sides (none: for no side)
replaces_ta = false            # true: it plays in TA's place, whatever SOUNDTRACK says

[[track]]
file = "music/ashes/dawn.ogg"  # or "dawn.ogg": a name alone is the folder's file
part = "menu"                  # menu, briefing, building, battle, victory, defeat or film

[[track]]
file = "battle_1.ogg"
part = "battle"
```

- **The parts.** `menu` and `briefing` play in the menus and briefings, `building` while a battle
  is at peace, `battle` in battle, `victory` and `defeat` at its end. `film` tracks are in no
  playlist (the jukebox lists them with the rest). A part a soundtrack has no track of plays
  TA's. A part's tracks play in the list's order, or shuffled as the player has it.
- **The files.** Ogg Vorbis, FLAC, WAV, MP3 or M4A, as the game's own music decoder reads them.
  Only the tracks the list names are played. (The import's lists also give each track's
  `number` in its part and its `seconds`: the game passes them over, and reads a track's length
  from its file.)
- **SOUNDTRACK** (Options, SOUND) chooses whose music plays. **TA**: Total Annihilation's.
  The second choice, the other soundtracks (named after the soundtrack where there is one alone:
  FORGED ALLIANCE with the import; OTHERS, with their names under it, where there are several):
  theirs in TA's place. **BOTH**: TA's and theirs together, a playlist each mood. **BY SIDE**:
  those that list the side the player commands, TA's otherwise.
- **`replaces_ta = true`** makes the soundtrack TA's music: its parts are played where TA's would
  be, whatever SOUNDTRACK says (for its `sides` alone, where it lists any). It is not one of the
  others SOUNDTRACK offers.
- **The jukebox** lists each soundtrack in a section of its own, under its name, each track by
  its file's name. The name shows in the player's language where a mod's `lang/` translates it
  ([Translations](#translations)), in the options and the launcher too.
- **Online,** a soundtrack is no part of what the players' computers compare: each player hears
  their own.
- **Checking them.** The mod check reads each list as the game does: a list that does not read,
  keys it does not read, a track of no part the game plays, a file not there or no kind of sound
  it plays music from, files of the folder the list never names, and sides the game data has
  not (`soundtrack.*`). A soundtrack's files are where the game reads them, whatever their kind.

#### Mutator presets

A mod's `mutators/*.toml` adds presets to the MUTATORS tab of a skirmish and of the multiplayer
lobby, after TA Reborn's own, under the mod's name:

```toml
name = "Long Siege"
description = "Twice the resources, tougher units, and ten minutes to dig in."

[mutators]
resources = 8     # income in quarters of TA's: 2, 4, 6, 8, 12 or 16
toughness = 8     # in quarters: 2, 4, 6, 8 or 12
build_speed = 1   # times TA's: 1, 2, 3 or 4
no_rush = 10      # the ceasefire's minutes: 0, 3, 5, 10, 15, 20 or 30
no_air = true     # and no_naval, no_nukes, no_artillery, no_experimentals
```

- A preset sets the mutators the tab offers, by the names `TA_MUTATORS` takes; those it does not
  give stay as TA has them. It adds no rule of its own.
- Its name and description are shown as the file gives them, or in the player's language where
  a mod's `lang/` translates them ([Translations](#translations)). Choosing one sets the
  mutators, which can then be changed one by one, as with TA Reborn's own.
- **Online,** the host's mutators reach everyone as they are, whichever preset set them: the
  other players need not have the mod. (Where they have it not, their tab shows CUSTOM.)
- **Checking them.** The mod check reads each as the game does: a file that does not read (no
  `name`, a key it does not know), a mutator of no name, a value the game cannot take or the tab
  does not offer, a switch not true or false, and two presets of one name (`preset.*`).

#### Computer players' names and words

In a skirmish, a scenario or a Conquest battle the enemy's computer players talk: they greet the
player, answer the chat and remark on how the battle goes, each under a name and a title. TA
Reborn's own speak in three manners, by their sides. A mod gives those of its sides names and lines
of their own, a way of speaking to a file, `chatter/<any name>.toml`:

```toml
sides = ["RAIDERS"]       # whose computer players speak so
title = "WARLORD"         # what stands under their names
names = ["Old Jack", "Redhand", "The Widow"]
like = "brash"            # whose lines stand in for those left out

[lines]
greeting = ["Nice land you have there. Had.", "{name} sends regards. And tanks."]
lost_unit = "That {unit} was borrowed anyway."
idle = []                 # silence
```

- **`names`** is the one key a file must have. A name the player has met comes back in another
  battle now and then, for a rematch. With more computer players than names, one comes again with a
  number (Redhand 2).
- **`sides`** are named as the side data names them, in any case. The computer players of a side
  some file names speak as that file has them; where several files name it, two of them in one
  battle speak in two ways. A file without `sides` is one more way for the computer players of every
  side no file names, beside TA Reborn's own.
- **`like`** is one of TA Reborn's manners: `proud` (an Arm officer), `cold` (a Core intelligence)
  or `brash` (a mercenary: what a file without the key falls back on). With `none` nothing is said at
  a moment the file leaves out.
- **`[lines]`** gives each moment a line, or a list one of which is drawn, none twice before all
  have been said. A moment given an empty list is let pass in silence. Keep a line under 200
  characters: it is read off a small card in the heat of a battle.
- **Blanks** in braces are filled in: `{name}`, the speaker's own name, in every line, and those the
  moments below have of their own.

| Moment | When | Its blanks |
| --- | --- | --- |
| `greeting` | The battle begins | |
| `rematch_won`, `rematch_lost` | It begins against a player met before, who won the last battle, or lost it | |
| `first_contact` | It and the player first destroy something of each other's | |
| `killed_unit`, `lost_unit` | It destroyed a costly unit (700 metal or more) of the player's, or lost one to them | `{unit}` |
| `killed_experimental`, `lost_experimental` | The same of a unit of 4,000 metal or more | `{unit}` |
| `took_building`, `lost_building` | It destroyed a building of the player's, or lost a factory or another costly one to them | |
| `battle_won`, `battle_lost` | Ten units or more fell on one side within twenty seconds | |
| `captured` | The player captured a unit of its | `{unit}` |
| `experimental`, `enemy_experimental` | It finished a unit of 4,000 metal or more, or the player did | `{unit}` |
| `nuke_launched`, `nuke_incoming` | It launched a strategic missile, or the player did | |
| `outnumber`, `outnumbered` | Its army is twice the player's, or the player's twice its own | |
| `stalling` | The player's metal or energy has run dry | |
| `commander_hit` | The player's Commander is badly hurt, under its fire | |
| `killed_commander`, `lost_commander` | The player's Commander fell, or its own | |
| `last_stand` | Its factories are gone, and it fights on | |
| `milestone` | 10, 20, 30, 45, 60 or 90 minutes have gone by | `{minutes}` |
| `idle` | Nobody has said anything for three minutes | |
| `cheat` | The player cheated | |
| `won`, `defeated` | It won the battle, or was defeated | |
| `hello`, `good_game`, `taunted`, `surrender`, `truce`, `compliment`, `sorry`, `help` | The player wrote that on the chat: a greeting, a "good game", a taunt, their giving up, the offer of a truce, praise, an apology, a cry for help | `{units}`, how many units it has |
| `ask_who`, `ask_where`, `ask_building`, `ask_how_many` | The player asked who it is, where, what it is building, how many units it has | `{units}` |
| `ask_how_winning`, `ask_how_losing` | The player asked how it is doing: it has destroyed more than it has lost, or not | `{units}` |
| `question`, `chat` | The player asked something else, or said something else | `{units}` |

- **Words alone.** Nothing of it plays a part in a battle, and it keeps nobody out of a multiplayer
  game, a saved game or a replay. A player who turns ENEMY TRANSMISSIONS off hears none of it. A
  [computer player](#computer-players-of-a-mods-own) of a mod's that has lines of its own speaks for
  itself, whatever its side; in a mission of a campaign nobody does.
- **In the player's language** where the mod's `lang/` translates the title and the lines
  ([Translations](#translations)). Names stay as they are.
- **Trying it.** `TA_RIVALS=won|lost` makes every persona one the player has met, for the
  rematches. The check reads the files as the game does: one that does not read (no `names`, a key
  it does not know: `chatter.unread`, an error); a moment or a manner there is none of, lines that
  are no words, a blank the game does not fill there, a line too long for the card (`chatter.line`);
  and sides the game data has not (`chatter.sides`, a note).

#### Models with surfaces of their own

A 3DO can be painted beyond TA's palette and 64-pixel textures: with a **surface** beside it,
`objects3d/<name>.surface`, its vertices take texture coordinates and smooth normals, and its
polygons materials of three DDS textures each: a colour map, a specular map (red how much it
mirrors its surroundings, green how glossy, blue where it glows, alpha where it takes the player's
colour) and a normal map (x in alpha, y in green, Direct3D's way). The models TA Reborn makes of
Supreme Commander's units are painted so. The format is in [FORMATS.md](FORMATS.md#model-surfaces-objects3dnamesurface-ta-reborns-own).

- A polygon takes the material its texture name names; one naming no material of the surface is
  drawn as TA draws it. The surface must have the model's pieces in its order and each piece's
  vertices; one that does not (or does not read) is left out, the model drawn as TA draws its
  faces (without Reborn's plates and seams, which would cut a dense mesh up along every
  triangle), and the log and the mod check say so.
- The textures must be DDS; they are drawn BC3 with every mip level, at 512 × 512, or at 1024 ×
  1024 for a texture of 1024 or more a side with HD surfaces (larger ones at their 1024 level; at
  their 512 level without HD surfaces, as small graphics cards want it). Give them so (DXT5, or
  DXT1 for a colour map or DXT3, of 512 × 512 or 1024 × 1024 with every level below it;
  `ta_formats::dds::to_bc3_levels` makes them) and they are read as they are, in about a
  millisecond. Any other is decoded, resized and encoded again the first time it is drawn: tens of
  milliseconds a texture, three to a material (a 1024 × 1024 uncompressed one, about forty); a
  smaller one is enlarged to 512 keeping its edges sharp. That is done on workers of the game's
  own, the model drawn in its colours on average meanwhile, but a battle of many such materials is
  painted seconds late; the mod check notes each such texture. Mip levels past what a texture's
  size halves into, or past the end of its file, are not read (the mod check says so).
- A material's paint is read the first time a model of it is drawn, and kept for the battle (the
  next battle lets it go and reads its own); until then its faces are drawn in its colour on
  average, as they are in ray-traced reflections. Each texture takes a third of a megabyte on the
  graphics card at 512, 1.3 at 1024 (four times that where the card reads no block-compressed
  textures, and never 1024 there), room made about 32 MB at a time; when the card has no more room
  for 1024s, those are drawn at 512, and when it has none at all, the materials left over stay in
  their colours on average.
- A surface may name a lighter model drawn in its place far off (`far`), of the same pieces in the
  same order (the mod check says when it has not): under 48 pixels across on the screen, though a
  model drawn as itself a moment before stays so down to 42 (no swapping back and forth as the
  camera shakes or a walker bobs). Its own surface names its paint, which may be smaller than the
  near model's: while that is being read, the near model is drawn in its place.
- Models with surfaces take no skins, liveries or Reborn's wear and plates: their paint is their
  own, in either art style. Enhanced Classic lights it as Supreme Commander does (the specular
  map's green a broad, cool sheen); Reborn finishes it as it finishes TA's paint (cold greys
  without their cast, painted highlights on a shoulder, matte paint as glossy as the green is round
  about, the green's outlines worn bright; its colour map read sharp where it is magnified): see
  docs/SUPCOM_UNITS.md, "Light".
- A material also has a **finish**, a byte: 0, paint (the player's colour laid on as paint, metal in
  the paint's own tint where the red says it mirrors); 1, a lustre (black chrome where it mirrors,
  the player's colour a play of light over it that changes as the unit turns: Supreme Commander's
  Seraphim); 2, paint with small lights running through it where the colour map's alpha is cut out.
- In TA itself, such a model shows its palette colours.

#### Models that move by clips of their own

A model can have **animations** beside it, `objects3d/<name>.anims`: keyframed movements of its
pieces, played on the screen alone (the simulation, and so multiplayer, never sees them). A clip
named `walk` is played as a ground unit of the model walks, in step with the ground it covers,
instead of its script's walk (the pieces its script aims with keep the script's turns); clips
named `death`, `death2`... play where one dies on the ground, its wreck lying in the pose the
clip ends in. Three more show a unit's work (meant for buildings, played for any unit):

- `active`: played round and round while the unit works: finished, switched on (or with no
  switch), its energy upkeep paid, and, a factory or a unit with `Builder=1`, building something.
  An extractor's pump, a factory's arms at work. It slows to a stop where it is as the unit stops
  working (switched off, out of energy, starting an upgrade), and goes on from there.
- `open`: played once as the unit starts working, held open while it works, and played back as it
  stops: a hatch opening once the building is up, or every time it is switched on.
- `upgrade`: posed by how far an upgrade in place has come ([Units that upgrade in
  place](#units-that-upgrade-in-place)), from its first frame to its last: the building turning
  into the next, which then stands in its place.

These are added to what the unit's script does with the same pieces, so a script can go on
spinning a radar dish that an `active` clip raises and lowers; leave the pieces a weapon aims to
its script. The Supreme Commander units walk and die so, and their buildings pump, open and
upgrade so, their clips made from their game's own animations (their spinning parts are their
scripts' `spin`s). The format is in [FORMATS.md](FORMATS.md#model-animations-objects3dnameanims-ta-reborns-own);
`ta_formats::anims::Anims::to_bytes` writes it. A clip that does not fit its model (it moves pieces
the model has not, or its keys are out of order or past its end) is left out, the others played;
the log and the mod check name it. A death fades into its wreck's look in the moment its last pose
holds.

#### How weapons look, and effects of a mod's own

TA draws a weapon's shots by its `rendertype` (a laser in its palette's `color` and `color2`, a
shell's glow, a missile's model) and its blasts by its `explosiongaf` and `explosionart`; TA Reborn
adds its own flashes, sparks, smoke and light by the same. A mod may give its weapons a look of
their own, and its units effects of their own for their scripts to play. None of it plays a part
in a battle: the simulation never reads it, saved games and replays do not depend on it, and
players whose effects differ play together (the effects' files are no part of the data players
compare, nor of a mod's digest).

A weapon's keys, in its section beside TA's:

| Key | What it does |
| --- | --- |
| `firegaf`, `fireart` | A muzzle flash: an animation in `anims/<firegaf>.gaf` (its entry `fireart`), played where a shot leaves, 20 frames a second. |
| `trailgaf`, `trailart` | A trail: an animation left behind along a shot's flight every `smokedelay` seconds, each playing where it was left. |
| `rgbcolor`, `rgbcolor2` | A shot's true colours, red, green and blue from 0 to 1 (`rgbcolor=1 0.5 0;`, Spring's names): a laser's or lightning bolt's glow and its core, a shell's glow and its tail. They take the place of the palette's `color` and `color2` and of TA Reborn's own; the shot's flash, its light and its impact's flash take the first. |
| `thickness` | How wide a laser or lightning bolt is drawn, or a shell's glow, in pixels across. A beam drawn thinner than TA Reborn draws one of its damage lights the ground less, a thicker one more. |
| `fireeffect` | An effect (below) played where a shot leaves; its forward the way the shot goes. |
| `traileffect` | An effect played along a shot's flight as it goes, every frame; its forward the way it flies. Each of its bursts' `count` is how many particles it leaves a second. |
| `hiteffect`, `waterhiteffect` | An effect played where a shot hits; on the water, the second where it is given. Its forward is back the way the shot came (up where that is not known). |
| `smokedelay` | TA's: the seconds between a smoke trail's puffs (`smoketrail`; TA Reborn's smaller puffs come 2.5 times as often: TA's 0.1, every 0.04) and between a trail's animations. |
| `endsmoke` | TA's: a puff of smoke where a shot ends. |

A weapon with a muzzle flash or a fire effect of its own draws those in place of TA Reborn's own
flash, sparks and smoke for its kind, and one with a hit effect that in place of TA Reborn's own
sparks, flames, grit, smoke and flash where it hits; the light, the scorch mark on the ground, a big
blast's shockwave, the camera's shake and the explosion's animation (`explosiongaf`) stay. A shot
drawn as a model (`rendertype=1` and 6: missiles, torpedoes, bombs) is drawn in its owner's colour,
as the unit that fired it, and its model's paint (a [surface](#models-with-surfaces-of-their-own))
is read as the battle starts, so the first shots fly painted.

**Effects** are files of TA Reborn's own, `effects/*.tdf` at the folder's top (any number of them,
any number of effects to a file; an effect named again in a later file takes the place of the
earlier one, as weapons do). Each top-level section is an effect, named by it (any case), each
section within it a burst of particles, which the graphics card makes, moves and draws:

```
[GAUSS_HIT]
	{
	[FLASH]
		{
		kind=glow;
		size=40 12;
		life=0.1 0.15;
		color=1 0.85 0.6;
		endcolor=1 0.4 0.1;
		intensity=3;
		}
	[SPARKS]
		{
		kind=spark;
		count=12;
		direction=up;
		cone=60;
		speed=60 200;
		life=0.2 0.5;
		}
	}
```

| Key | What it gives |
| --- | --- |
| `kind` | What the particles are (the only key a burst needs): `spark` (white-hot streaks cooling as they fall and bounce; `cold=1` keeps their colour), `ember` (glowing motes rising), `glow` (a soft glow fading out: flashes, flares, plasma), `fire` (flames billowing up), `fireball`, `smoke`, `dust` (low over the ground), `dirt` (grit and clods thrown up), `spray` (droplets), or `ring`: a ring running out over the ground (or the water) from where the effect plays, from nothing to `size`'s second number across, its band as wide as the first; `count` is not read for it. |
| `count` | How many particles (at most 256; 1 if not given); a trail's, how many a second. |
| `size` | How big each is across as it is born and as it dies, in pixels. |
| `life` | How long each lives, seconds: the least and the most. |
| `speed`, `direction`, `cone` | How fast they fly, pixels a second (the least and the most); which way: `forward`, `back`, `up`, `down`, or `out` from the burst's middle every way; how far from it, degrees either side. |
| `radius`, `vertical` | They start at random in a ball this big (pixels), squashed up and down by `vertical` (0 a flat disc, 1 a ball). |
| `offset` | Where the burst's middle is from the effect's place: pixels to the right, up and forward. |
| `color`, `endcolor` | Their colour, linear red, green and blue (0 to 1), and the colour they turn to as they age. Sparks, embers and flames are tinted by it (they cool as hot metal does by themselves); glows, smoke, dust, grit and spray are of it. |
| `intensity` | How bright the glowing kinds are (sparks, embers, glows, flames, fireballs), how opaque the others (0 to 1); a ring's opacity. |
| `gravity`, `drag` | How fast they fall (pixels a second, a second; less than none rises), and how the air slows them (their speed falls by e^-drag a second). |
| `over`, `delay` | Their births spread over so many seconds, and the first of them after so many. |
| `inherit` | The share of the shot's own speed a trail's particles take with them (0 to 1). |
| `collide`, `cold`, `ground` | 1 or 0: bouncing off and resting on the ground (dying in water); sparks keeping their colour; taking the ground's colour where they start, times `color` (dust, grit). |

One number where two are wanted serves for both (`life=0.3;`). Every key but `kind` may be left
out: the kind's own is then taken (a spark's fall, a flame's rise). What an effect costs is
bounded: at most 16 bursts are played of it and 256 particles made by a burst, the effects of the
mods queue at most 6,000 particles a frame at the High effects quality (a quarter at Low, twice at
Ultra), thinned past it, and the particles live in the battle's pool with every other (past half
full new ones thin out, as they always have).

**A unit's own effects:** `SfxEffects=SPARKS STEAM;` in its `[UNITINFO]` names effects, in order;
its script plays the nth of them, counted from 0, with `emit-sfx 1024 + n from <piece>` (Spring's
numbering of its explosion generators: `emit-sfx 1024 from flare` plays the first), where the piece
is, its forward the way the unit faces. TA's own numbers play as ever (`emit-sfx 256 | 1`, white
smoke).

**Adjacency beams:** a building's `AdjacencyBeamColor=0.3 0.6 1;` (and `AdjacencyBeamThickness=3;`,
pixels across, 2.5 where not given) draws a beam from it to each building its
[adjacency](#adjacency) helps, along the ground, a pulse running along it to the one helped, as
Supreme Commander draws its structures' adjacency; two buildings helping each other, one beam. In
the viewer's sight only.

MOD INFO's check (and `ta-tools validate-mod`) reads the effects as the game does, and tells an
effect named that no file gives, a burst of no kind TA Reborn draws, a key that does not read, more
bursts or particles than are played, and a colour or a thickness that is none
([MOD_VALIDATION.md](MOD_VALIDATION.md)'s `effect.*`, `weapon.look`, `unit.look`). The Supreme
Commander factions' weapons look as Forged Alliance's so
([SUPCOM_UNITS.md](SUPCOM_UNITS.md#weapons-effects)).

#### Strategic icons

Far out, each unit the viewer sees shows as an icon in its owner's colour, and the companion
screen's map draws the same. TA Reborn gives an icon its shape by what the unit is (the Commander a
star; buildings squares, factories hollow, armed ones hexagons; land units circles, constructors
hollow; aircraft triangles; ships and hovercraft diamonds) and its size by what the unit costs.
A unit may choose its own: `IconType=` (the Spring engine's key) in its `[UNITINFO]` names one of
the shapes the game draws, or an icon type the mod defines.

The shapes: `circle`, `square`, `triangle`, `diamond`, `star`, `hexagon`, `hollowsquare`,
`hollowcircle`, `cross`, `chevron` (pointing up), `octagon` and `bar` (a bar across). A unit naming
a shape keeps the size the game gives it. The cheapest units' icons are the smallest, and an
octagon that small looks round: give it a `size` above 1.

An icon type is a section of `gamedata/icontypes.tdf`, named as the units name it (any case):

```
[artillery]
{
	shape=cross;
	size=1.3;
}
```

| Key | What it does |
| --- | --- |
| `shape` | One of the shapes above. None: the shape the game gives the unit. |
| `size` | How many times larger than the game's own the unit's icon is drawn, from 0.25 to 4 (held to them). None: 1. A size alone keeps each unit's own shape. |

- A type of the mod's comes before a shape of the same name.
- A unit without the key, or naming nothing there is, keeps the icon the game gives it.
- There is one `gamedata/icontypes.tdf`: a mod's takes the place of one under it (copy the types
  you keep into yours).
- The battle's minimap draws units as dots and buildings as squares, whatever their icon, as it
  always has.

None of it plays a part in a battle: the simulation never reads it. The mod check tells an
`IconType` naming nothing there is (`unit.icon_type`), a shape the game does not draw or a size
that is none (`icon.shape`, `icon.size`), a type giving neither (`icon.empty`), and notes keys it
does not read (`icon.key`: the Spring engine's `bitmap`, `radiusadjust`, `distance`).

#### A map's time of day, weather and world

A map's OTA may say how the map is drawn, with keys of TA Reborn's own in its `[GlobalHeader]` (TA
ignores them):

```
[GlobalHeader]
{
	missionname=Highland Rift;
	planet=Green planet;
	reborntime=night;
	rebornweather=rain;
	rebornworld=Ice;
	...
}
```

| Key | Values | What it does |
| --- | --- | --- |
| `reborntime` | Hours from midnight, 0 to 24 (`reborntime=21.5;`), or `dawn`, `day`, `dusk`, `night`, `cycle` | The time of day the map is drawn at. `day` is TA's own light; `cycle` a day and a night every twenty minutes of play; `dawn`, `dusk` and `night` the settings' own. |
| `rebornweather` | `clear`, `showers`, `rain` | Its weather, in place of its world's. `clear`: no showers and no snow (a world's embers, dust, spores and glitter stay: they are its own). `showers`: showers that come and go, as on green worlds, on any world. `rain`: rain the whole battle, heavier at times, with lightning in the heaviest spells. |
| `rebornworld` | `Green Planet`, `Lush`, `Archipelago`, `Water World`, `Wet Desert`, `Desert`, `Red Planet`, `Lava`, `Metal`, `Urban`, `Ice`, `Slate`, `Lunar`, `Crystal`, `Acid`, `Earth`, `Asteroid Belt` (any case) | The world it is drawn as, where that should differ from its `planet`: its ground's detail and colour, its sky, the ground beyond its edges, its weather and what hangs in the air. Its `planet` still groups it in the lists and decides the features the editor offers; its sea stays what `lavaworld` and `waterdoesdamage` make it. |

What wins:

- **Time of day.** The map's is taken where a player's TIME OF DAY (Options, GRAPHICS) is TA's
  day, the default; a player's own Dawn, Dusk, Night or Day and night wins. A scenario's `time` and
  a staged scene's win over both, and photo mode's while it is open. The modern camera only: the
  classic view keeps TA's light.
- **Weather.** The map's takes its world's place. A scenario's or a staged scene's `rain` wins over
  it (`true`: showers on any world, starting in the middle of one; `false`: no showers at all). A
  player's WEATHER off (Options, GRAPHICS) still shows none, and photo mode's choice
  holds while it is open.

None of it plays a part in a battle: the simulation never reads it. Saved games and replays read
the keys from the map as they open it (nothing of them is kept in the file), and showers and a day
and night follow the game clock, as the world's own do. The map editor's MAP PROPERTIES set all
three (DRAWN AS, WEATHER, TIME OF DAY). The mod check tells a value that reads as none (`map.atmosphere`): the map is then drawn
as though it gave no such key.

#### Build menus

A builder's menu, what its player is offered, comes from two places:

1. **Its own pages**, `guis/<builder>1.gui`, `2`, `3`… up to 16, until one is missing. A button
   (`[COMMON]` with `id=1`) is on the menu when it is named after a unit the data has and is marked
   as a build button (`attribs` including 32), or as unit production (`commonattribs` including 4,
   which a button without the key is) and not as a page tab (`attribs` including 16). The page's
   tabs and orders are not, even when named like a unit.
2. **Download entries**, sections of `download/*.tdf` with `UNITMENU` (the builder), `UNITNAME`
   (the unit), `MENU` and `BUTTON`. As in TA, `MENU` counts the orders menu as menu 1, so `MENU=2`
   is the first build page; `BUTTON` is the place on it, from 0, two across and then down. A taken
   place passes the unit on to the next free one, or to a page added after the builder's own, laid
   out as its first page is.

Units the data does not define are left out. In the classic interface a page's buttons show
`anims/<page>.gaf`'s art of their names, a download entry's `anims/<unit>_gadget.gaf`; without art,
the unit's picture.

The modern interface lays the same menu out on its own tabs (by what each building is for), and
lists each tab, and a factory's units, by where they go: land first, then what goes on both, then
the sea's, then aircraft, in the pages' order within each. Each picture stands on that ground
(grass, grass and water, water, sky). Where a unit goes is read from its data as the game plays
it: an aircraft (`CanFly`) the air; a hovercraft (`CanHover`) both; a ship the sea (see "Ships and
amphibians" below); another unit both when
its `MovementClass` (else its own `MaxWaterDepth`) lets it go 50 or more under the water, else land;
a building the sea when it has a `MinWaterDepth` above 0, both when its `MaxWaterDepth` is 50 or
more, else land. There is no key to order a menu otherwise. A unit with a picture of its own
ground (a model with a surface and a `unitpics` picture, as the Supreme Commander factions' are) is
shown as its picture is.

**Ships and amphibians.** Whether a unit is a ship is decided by its movement class
(`gamedata/moveinfo.tdf`) before its own file:

- A ship needs water: its class or its own file has a `MinWaterDepth` above 0. A `Floater=1` unit with
  neither a `MovementClass` nor a `MaxWaterDepth` is one too.
- `Floater=1` on a class with no `MinWaterDepth` is an amphibian. It drives on land and along the sea
  bed as deep as the class's `MaxWaterDepth`, whatever its own file leaves out. TA: Escalation's Triton
  and Total Mayhem's Mammoth are made so, with `Upright=1` and `Digger=1`. A vehicle so made lies on
  the slopes it climbs in spite of `Upright`; a kbot, or a unit whose model has pieces named for legs
  (`leg`, `foot`, `thigh`), stands upright on them.
- `Floater=1` on a class with a `MinWaterDepth` under 0 is a ship that goes ashore, up to that many
  pixels over the sea and on slopes up to the class's `MaxSlope`: -40 for TA: Escalation's Monitor. On
  land its base lies 2 pixels under the ground, so its script can tell: `GROUND_HEIGHT` at its base less
  the base's `PIECE_Y` is above 0 ashore, and not above 0 on the water.
- A ship without `Floater=1` is a submarine: only sonar finds it and only weapons with `WaterWeapon=1`
  reach it. It runs `WaterLine` pixels under the surface; one that says none, as deep as its
  `MinWaterDepth` and at least wholly under the water, or on the sea bed where that is less deep: with
  its top out of the water there, it is seen and hit like any ship. A
  surface ship needs `Floater=1`; its `WaterLine`, if it has one, is its draft. (`Floater=1` with
  `Upright=1` and a `MinWaterDepth` is a submarine as well: Total Mayhem's Poseidon.)

A script with a `SetSFXoccupy` is told what its unit moves over each time that changes: 4 land or air, 1 on
the water or in it up to 8 px deep, 2 deeper, 3 wholly under the water, 0 carried.

**Build power makes a builder.** A unit with a `WorkerTime` above 0 has a menu and builds what it
offers, whatever its `Builder` flag says: the mods' buildings that build their own upgrades have
`Builder=0`. A unit without `WorkerTime` builds nothing, whatever its pages and lists name (the
mods' missile silos list buttons for their computer players).

**What build power does not hurry.** `WorkerTime` is how fast a builder builds, repairs, raises
wrecks and takes units apart. A tree, a rock or a wreck takes a sixtieth of a second for each metal
and energy in it and half a second besides, whoever reclaims it (an aircraft half a second more),
and capturing a unit takes five seconds and more by the unit's cost, up to a minute, whoever does
it: a mod's own reclaimer is no faster for a larger `WorkerTime`.

**`[CANBUILD]` is the computer players' list, never a menu.** The 3.1 patch's `[CANBUILD]` in
`gamedata/sidedata.tdf` (a section per builder, `canbuild1=UNIT;`…) lists what TA's computer
players build. TA Reborn's computer players build from a builder's menu and this list; a player is
never offered what only the list names. Mods use it for units of their AI alone: The Final
Frontier lists an `AAISOLAR` beside the `ARMSOLAR` its players build.

`ta-tools data --menus` prints every builder's menu, and what the lists add for the computer
players ([checking a mod](#checking-a-mod)).

#### Side panels made for 768-pixel screens

TA's side panel was laid out for a 480-pixel screen: six build places to a page, under the ORDERS
and BUILD tabs. The patched engines of later years read pages laid out for a 768-pixel screen: TA:
Escalation's and Total Mayhem's have twelve build places to a page (two across, six down from the
panel's top), the page arrows under them, and the state buttons and orders on the same page.
TA Reborn's classic interface (**CLASSIC INTERFACE** in the game's options) lays the side panel
out for the screen a side's pages were made for: as far down as its orders page
(`guis/<prefix>gen.gui`, `<prefix>` the side's `nameprefix`), its main page (`<prefix>main.gui`)
and its Commander's first build page reach, and 480 at least. Nothing needs declaring. The modern
interface lays out its own panel from the same menus.

#### Places shared by several buttons

Total Mayhem's build pages lay one place out for several variants of a building, and lay big
buttons over several places. A button no larger than a place and off the grid is a share of the
place its top-left corner is in, and a click goes to the first button in the file that holds the
point. Total Mayhem's long-range guns are four units round one picture, each setting its
`buildangle` in `Create`, so the side of the picture clicked is the way the gun faces; its hover
plants come in halves, for land and for the sea. The classic interface draws such a place as one
picture with its zones, as the file lays them out; the modern interface shows it as one tile, the
variant pointed at shown and built. Units added to a menu (download entries, the rest of its
options) go only to places where a build button of a place's size stands, never where the layout
draws nothing.

#### Scripts and TA 3.1's questions

Scripts read (`get`) and set (`set`) unit values. TA Reborn answers TA's own (1 to 20),
`VETERAN_LEVEL` (32: kills × 100), TA 3.1's questions about units by id, which the later mods'
scripts ask (`exthead.h`), Spring's `TARGET_ID`, `UNIT_CLOAKED` from a later patch, and a value of
its own, `IMMOBILE`:

| Value | Name | Answer |
| --- | --- | --- |
| 69 | `MIN_ID` | 1, the lowest id a unit may have |
| 70 | `MAX_ID` | The highest id a unit may have so far; a variable the script sets to it once, and to nothing else, reads as the latest |
| 71 | `MY_ID` | The unit's own id |
| 72 | `UNIT_TEAM` | The player owning the unit whose id is given (none given: the unit itself) |
| 73 | `UNIT_BUILD_PERCENT_LEFT` | How much of that unit is left to build |
| 74 | `UNIT_ALLIED` | Whether that unit is an ally of the unit asking |
| 75 | `UNIT_IS_ON_THIS_COMP` | Whether that unit is of the same player as the unit asking (every computer plays the whole battle, and each gives the same answer) |
| 83 | `TARGET_ID` | Spring's: the target of the unit's weapon given (from 1): a unit's id, -1 none, -2 a place on the ground, -3 a missile it intercepts, -4 no such weapon |
| 111 | `UNIT_CLOAKED` | Whether the unit is cloaked; setting it cloaks or uncloaks the unit |
| 200 | `IMMOBILE` | TA Reborn's own: whether the script holds its unit still; setting it holds it or lets it go |

Asked about an id no unit has, 72 to 75 read 0. A unit held still (`IMMOBILE` set to 1, as a
weapon of the Supreme Commander factions does while it is unpacked: `WeaponUnpackLocksMotion`)
neither moves nor turns, its orders waiting, and nothing pushes it (a unit on the ground or the
water: aircraft fly on); told to go somewhere meanwhile, its script is told `StartMoving` at once
(once), as though it were setting off, so that it can pack up and let it go, and `StopMoving` if
the way is given up before then. From then until it is let go, its weapons fire nothing, though
they aimed before (Supreme Commander's weapons fire nothing as they pack up). Let go, it sets off
without being told again. Any other value reads 0, and setting it does nothing. The mod check
names such values (`script.value`) where a script names them outright. The answers are in
`crates/ta_sim/src/host.rs`; the check's list, `ANSWERED_VALUES` in
`crates/ta_data/src/validation.rs`, is held to them by a test.

#### Buildings that build their own upgrade modules

Total Mayhem and TA: Escalation upgrade buildings with modules: units a building makes on its own
pad and takes on through its scripts. TA Reborn plays them as those engines did:

- The building has build power and a menu page offering its module (`Builder=0` with a
  `WorkerTime` is enough).
- The module takes no ground (no footprint, or a speed with `Acceleration=0`) and stands where it
  was made.
- The building's script finds the finished module through the values above (by `UNIT_HEIGHT`, near
  one of its pieces) and attaches it (`attach-unit`). A module on its building makes and stores
  what its file says, changes sides with it and is destroyed with it.
- A factory needs its build stance to start a unit, not to keep building it: these scripts leave
  the stance in `StartBuilding`.
- A building that builds only its own upgrade is no factory to the player's idle factories or to
  the computer players.
- A module with build power and `DefaultMissionType=RepairPatrol` (TA: Escalation's repair tower
  upgrades) mends the damaged units of its side and its allies within its `BuildDistance` by
  itself whenever it has no orders, the nearest first, standing loose or on its building. Any
  builder with that mission does the same, standing where it is
  ([below](#buildings-that-work-round-them-by-themselves)).

[FORMATS.md](FORMATS.md) gives the details, mod by mod; `crates/ta_sim/tests/mod_upgrades.rs` plays
every building of a mod that offers an upgrade ([testing](#from-the-source-tree)).

#### Transports that load by their script, and commands to a script

TA: Escalation's air transports load and unload by themselves: their scripts take aboard who stands
round them while the fire orders are at 0, set everyone down at 1 and do neither at 2. TA Reborn
tells such a unit by its script, which takes units on (`attach-unit`), lets them go (`drop-unit`) and
compares `STANDING_FIRE_ORDERS` (3) with both 0 and 1:

- Its button for the fire orders reads LOAD UNITS, UNLOAD UNITS and CARRY UNITS. The classic interface
  shows the unit's own pictures where the mod has them: the entry `<PREFIX>FIREORD` of
  `anims/<unit>1.gaf`, five frames at least (load, unload, neither, mixed, pressed). A selection with
  armed units in it shows and sets those units' fire orders, not its transports'.
- LOAD, UNLOAD and a click on a unit work as with any transport, through the same script: the game
  sends the transport beside the unit, or so that the place is 150 pixels ahead of its nose, and sets
  its fire orders. The script alone reckons what there is room for. A `TransportCapacity` is for one that
  loads by the game's own orders as well, while it is switched off (`OnOffable=1`).
- It fires at nobody of its own accord, so its weapon may be one that does nothing.
- A `drop-unit` where there is no ground for the unit lets nobody go: look a tick later where the unit
  is, as Escalation's scripts do. Only the transport's own player's units are taken aboard.

A first weapon without any damage that is `commandfire=1` or `interceptor=1`, on a unit with
`CanAttack=1`, is a command to its script rather than a gun: the player's attack order, at a place or at
any unit, the player's own as well, runs its `AimPrimary`, and with `commandfire=1` its `FirePrimary` once
it is aimed, and is over with that. Escalation's Galactic Gates are linked with each other so, and
Total Mayhem's Hercules and Raven pick up every unit round the place.

#### Factories' ways out

A factory's units drive out of its front, as TA's do: from its pad (the piece its script's
`QueryBuildInfo` names) to a point just past the front of its footprint, through its walls, which
are their way out until they are clear of it. A factory may name its own ways out instead, as
Supreme Commander's factories roll their units off their build platforms to their sides: an
`[EXITS]` section within its `[UNITINFO]`, a section for each way (any name), in order:

```text
[UNITINFO]
{
    UnitName=UEB0101;
    ...
    [EXITS]
    {
        [EXIT1] { X=128; Z=-4; Heading=90; Ramp=36 60; }
        [EXIT2] { X=-128; Z=-4; Heading=-90; Ramp=36 60; }
    }
}
```

- **`X`, `Z`**: where the way leads, in pixels from the factory's middle as it stands facing south
  (x east, z south), turned with the factory. Lead it past the footprint: the factory lets its unit
  go once it is out of the footprint.
- **`Heading`**: the way the unit faces while it is built, in degrees as a unit's heading is
  counted (0 the factory's front, its +z; 90 towards its +x), turned with the factory and with the
  pad as TA's plants turn theirs.
- **`Ramp`**: two numbers, pixels along the way from the pad: the unit keeps the pad's height (its
  build platform's) as far as the first, and comes down evenly to the ground at the second, tipped
  down the slope as it goes. Without it the unit is on the ground as soon as it is done.

A unit may name the way it faces while such a factory builds it, whichever way out it takes:
`BuildHeading` in its own `[UNITINFO]`, in degrees as a way's `Heading` (from the factory's front,
turned with the pad). The Supreme Commander factions' long transports and gunships say so
(`ForcedBuildSpin`), built along their air factories' platforms rather than across them.

A unit is built facing the way out nearest where it goes next (the first place of the factory's
route, else the factory's front), of those whose end it may stand on (not built over), the first of
equals; done, it rolls off along that way to its end, then follows the route. An aircraft lifts
off its pad, as before (built facing its way), and a unit that never moves (a module) takes no
way: it is made as the pad faces. Such a factory's units stand on its pad from the moment they are
begun. With ways out a factory's `YardMap` may be solid (`o` throughout): its units leave by their
way through its walls, and no other unit walks over its platform. (An open yard, its `c` cells,
keeps other units out only under the rule "modern movement"; with TA's movement they walk over
it, as in TA.) The Supreme Commander factions'
factories name theirs so, from their roll-off points and their models' platforms.

#### Buildings that work round them by themselves

A builder that cannot move (a building with `WorkerTime`, `Builder=1` and a `BuildDistance`)
waits for orders, as TA's do. Its `DefaultMissionType` sets it to work round it by itself whenever
it has no orders, standing where it is, within its `BuildDistance`:

| `DefaultMissionType` | What it does |
| --- | --- |
| `RepairPatrol` | Mends the damaged units of its side and its allies, the nearest first (TA: Escalation's repair towers) |
| `AssistPatrol` | Helps build what its player is putting up (a frame, a factory's unit, a building upgrading in place), else mends the damaged units of its side and its allies, else reclaims wreckage (wrecks and their heaps, not trees or rocks), the nearest of each first: as a builder on patrol does on its way, and as Supreme Commander's engineering stations, the Kennel and the Hive, do |

What it finds itself is its only order, and gives way to its player's: any order, queued or not,
takes its place, and once that is done it goes back to its own work. Something that leaves its reach
while it works on it is let go, without a word, and taken up again once it is back within it;
waiting for work it is no idle builder (the
idle builders' button and the coach pass it over). It needs build power: the mod check tells an
`AssistPatrol` without a `WorkerTime` (`unit.assist_patrol`). Give it `canguard=1` to let players
tell it to help a unit of theirs. The Supreme Commander factions' engineering stations work so
([SUPCOM_UNITS.md](SUPCOM_UNITS.md#gameplay)). None of TA's own units has either mission.

#### Adjacency

A building may give the finished buildings of its player that touch it bonuses, as Supreme
Commander's structures do (power generators cutting what the factories beside them pay to build,
storage raising what the extractors beside it make): an `[ADJACENCY]` section within its
`[UNITINFO]` holds one section for each bonus (named as you like), and `AdjacencySize` gives the
building's size class for the bonuses it takes.

```
[UNITINFO]
	{
	UnitName=MYPLANT;
	AdjacencySize=4;
	...
	[ADJACENCY]
		{
		[CheaperBuilds]
			{
			Affects=BuildEnergy;
			Add=-0.05;
			Size=16;
			}
		[QuickerGuns]
			{
			Affects=ReloadTime;
			Add=-0.1;
			Size=4;
			Category=ARTILLERY;
			}
		}
	}
```

- **Touching:** two buildings touch where their footprints meet along an edge, a cell of it at
  least (corners alone do not, nor buildings a cell apart). Both must be finished and the same
  player's: an ally's building gives nothing. Units that take no ground (the mods' modules) neither
  give nor take.
- **`Affects`**: what of the building beside it the bonus changes. The building must have it for
  the bonus to reach it (and for the link between them to show):

  | `Affects` | What it changes | Who has it |
  | --- | --- | --- |
  | `BuildEnergy`, `BuildMetal` | The energy and metal its building costs it a second: construction, its upgrades in place, its stockpiled missiles. Its builds take as long, for less (or more) | Builders and silos (build power, or a stockpiling weapon) |
  | `EnergyUse` | Its upkeep while it is on | A positive `EnergyUse` |
  | `EnergyPerShot` | The energy its weapons' shots cost (not stockpiled missiles') | A weapon with `energypershot` |
  | `ReloadTime` | Its weapons' reload: below one, it fires faster | A weapon |
  | `EnergyMake` | The energy it makes (`EnergyMake`, the wind's and the tide's share, a solar collector's) | Something that makes energy |
  | `MetalMake` | The metal it makes (`MetalMake`, what it extracts, what it makes of energy) | Something that makes metal |

- **`Add`**: the share it adds to that figure: -0.0625 cuts it by a sixteenth, 0.125 raises it by an
  eighth. The shares of every neighbour giving a figure are summed, and the figure multiplied by
  one and the sum, never below none (four generators of -0.25 beside a factory: it builds for
  nothing). A bonus adding nothing does nothing (the mod check says so, `unit.adjacency`, as it
  does of an `Affects` TA Reborn does not play).
- **`Size`**: the size class of the buildings that take it (their `AdjacencySize`); none, any.
- **`Category`**: tokens a building that takes it must have in its `Category`, every one; none,
  any. A token no unit's `Category` names reaches nothing.
- **`AdjacencySize`**: the building's size class, which `Size` names, and the most neighbours it
  takes bonuses from: as many as touch it where it gives none; else that many, those touching it
  along the most of its edge first. (Supreme Commander names its structures' size classes by how
  many of the smallest fit round them, `SIZE4` to `SIZE20`: its wider footprints keep that many
  there, TA's footprints pack closer.)

A bonus is paid where the economy pays, in every player's game alike (in multiplayer and replays
too): a builder's draw shows it, the figures over a building (the hover card, TA's unit bar) say
what it makes and uses with its bonuses, the hover card, the selection's details and the information
page (F1) say what the buildings beside it give it and how many it helps, and a building being
placed shows the links it would make and what it would take. A frame or an upgrade given up, and a
unit its player takes apart, gives back what was paid for it, not its price. The battlefield shows a
link across the seam between two buildings that help each other, a chevron for each kind of bonus
pointing at the one it helps. The computer players put a generator beside a factory it helps and
storage beside an extractor it raises, where that pays. The Supreme Commander factions' structures
carry Forged Alliance's own adjacency ([SUPCOM_UNITS.md](SUPCOM_UNITS.md#adjacency)). TA's own units
have none.

#### Units that upgrade in place

A unit may become another where it stands, as Supreme Commander's factories, extractors and radars
do: `UpgradesTo=<UnitName>` in its `[UNITINFO]` names the unit it becomes. It is offered UPGRADE
(in the modern interface's orders, with its own key, Alt+U, and a factory's build menu offers the
unit it becomes first among its pictures, as Forged Alliance's do; on the classic interface's
orders page, among the buttons TA has no gadget for), and builds that unit on itself:

- **With its own build power** (`WorkerTime`): give a unit that builds nothing else one for its
  upgrades. The upgrade takes the new unit's `BuildTime` at that power, and builders helping it
  (guarding it, or told to repair it) lend theirs, their side paying for their share.
- **At the new unit's price**, paid as construction pays: a share of its metal and energy for each
  share of the work, slowed by the economy as construction is (short of metal, it waits).
- **While it upgrades** a factory makes nothing: the unit on its pad and its queue wait. Any other
  unit works on: an extractor extracts, a power plant makes power, a radar watches. A mobile unit
  stands still.
- **Called off** by Stop, or by any order not queued after it, the metal paid for the upgrade
  comes back (as a frame given up gives its metal back); its energy is spent. A unit captured
  while it upgrades loses the upgrade.
- **Room for it:** a unit whose next form takes more ground than it stands on (a larger footprint)
  upgrades only while no other building stands on that ground: it is refused ("no room to upgrade
  into that"), or called off, its metal back, if one is put there meanwhile.
- **Done**, the new unit stands where the old one stood, facing as it faced, its owner's and
  finished, with the old one's share of its health; it keeps the orders queued after the upgrade
  (so `UpgradesTo` chains may be queued one step after another, with Shift), a factory's queue,
  route, repeat and the unit on its pad, its fire and move orders and its experience; the rest is
  a fresh unit's (its script starts anew). The old unit is gone without a wreck, a blast or a
  loss; the selection and control groups move to the new one.

The computer players upgrade factories into a higher tier, and extractors into better ones (where
`ExtractsMetal` grows), when their economy allows; they climb the tiers so rather than build the
next tier's factory wherever a factory of theirs upgrades into it. A unit of a type the battle does
not allow (a mission's, the mutators') is no upgrade. `ta-tools data --unit <name>` shows a unit's
`upgrades_to`.

#### Enhancements

A unit may install parts on itself, as Supreme Commander's commanders do: an `[ENHANCEMENTS]`
section within its `[UNITINFO]` holds one section for each, named by its id. The order of the
sections is the order the menus show them in.

```
[UNITINFO]
	{
	UnitName=UEL0001;
	...
	[ENHANCEMENTS]
		{
		[AdvancedEngineering]
			{
			Name=Tech 2 Engineering Suite;
			Description=Builds tech 2 structures, builds faster;
			Slot=LCH;
			BuildCostMetal=720;
			BuildCostEnergy=18000;
			BuildTime=9000;
			WorkerTime=200;
			MaxDamage=3000;
			HealRate=20;
			BuildOptions=UEB0201 UEB0202 UEB1202;
			Picture=uel0001_advancedengineering;
			}
		[T3Engineering]
			{
			Prerequisite=AdvancedEngineering;
			Slot=LCH;
			...
			}
		}
	}
```

- **`Slot`**: one enhancement a slot (any name; the menus show it). One installed in a taken slot
  takes the place of the one there.
- **`Prerequisite`**: the id of one that must be installed first. Installed, this one takes its
  slot (give them the same slot, as Supreme Commander's suites do, so that its numbers stand in
  place of the other's).
- **`BuildCostMetal`, `BuildCostEnergy`, `BuildTime`**: its price and work, as a unit's. The unit
  stands and builds it on itself with its own build power, as an upgrade in place is built:
  paid as construction pays, slowed by the economy, helped by builders guarding or repairing it
  (a factory's guards turn from the unit on its pad to it); called off by Stop or another order,
  its metal comes back. A factory with enhancements makes nothing while it installs one.
- **What it changes** while installed, added to the unit's own: `MaxDamage` (its health rises by as
  much), `HealRate` (hit points a second it mends), `WorkerTime` (build power), `SightDistance`,
  `RadarDistance`, `SonarDistance`, `BuildOptions` (units added to its menu, and to what the
  computer players may build with it), `CloakCost`, `CloakCostMoving` and `MinCloakDistance` (a
  cloak it may switch on), `Stealth=1` (radar does not show it). And TA Reborn's
  [abilities](#abilities): `RadarDistanceJam`, `SonarDistanceJam`, `RadarStealthField`,
  `SonarStealthField`, `RemoteViewRadius` with `RemoteViewEnergy`, `RegenAuraRadius` with
  `RegenAuraRate` or `RegenAuraShare` (the widest and strongest of the unit's and its
  enhancements' count), `MetalMake` and `EnergyMake` (what it makes a second: Supreme Commander's
  resource allocation) and `EnergyUse` (energy a second, paid while it is installed whatever the
  unit's switch: short of it, the unit's radar, sonar, jamming, fields and remote viewing stop). And
  a [shield](#shields) (the shield keys: it takes the place of the unit's own while installed; of
  several, the one of the most hit points).
- **`Weapon1`** to **`Weapon8`**: the weapon a slot fires while it is installed, in place of the
  unit's own there; give the unit's file an empty slot (no `WeaponN`) for a weapon an
  enhancement adds. A launcher that stockpiles its missiles, swapped for another or taken out,
  loses the missiles built and the one under way.
- **`Name`**, **`Description`** and **`Picture`** (`unitpics/<Picture>.pcx`, shown as a unit's) for
  the menus.

The modern interface shows them in the build menu's ENHANCE tab (a click installs one, Shift
queues it, one whose prerequisite is missing comes after it; a right-click takes an installed one
out, at once and for nothing, its health falling to its most); the classic interface, behind an
ENHANCE button among the buttons TA has no gadget for. The information page (F1) lists them, those
installed marked. A unit's script with a function `SetEnhancement(index, on)` is called with an
enhancement's index (in the file's order) as it is installed (`on` 1) or taken out (`on` 0), to show
or hide its parts. The computer players install on their Commander the engineering suites (those
adding units to its menu) and one improving a weapon (reaching farther, hitting harder or firing
faster, or arming an empty slot), near their base and when they can afford it; more health when
rich.

#### Abilities

TA Reborn plays a few abilities of its own that TA's engine never had, as Supreme Commander's units
use them. Each is a key a unit or weapon may give; one that gives none plays as before. TA itself
ignores them.

**A weapon's minimum range.** `minrange=` (in the weapon's section, pixels across the ground from
its unit to the target): it fires on nothing nearer. Of its own accord it takes the nearest target
past it (one that comes nearer is passed over for another); told to attack something nearer than
the minimum ranges of every weapon the order fires, a mobile unit backs off to halfway between them
and its range, and fires from there. A unit someone drives fires only past it too. The computer
players count a tower's guns as guarding none of the ground within it, and fire their missiles and
long-range guns past it.

**A weapon toggle.** A `[TOGGLE]` section within the unit's `[UNITINFO]`, laid out as an enhancement
is: its `Name` (the button's words) and the weapon each slot fires while it is on, in place of the
unit's own there; an empty one (`Weapon1=;`, or `NONE`) fires nothing while it is on.

```text
[UNITINFO]
	{
	UnitName=MYSNIPER;
	Weapon1=MYSNIPER_RIFLE;
	wsec_badTargetCategory=VTOL;
	...
	[TOGGLE]
		{
		Name=Long Rifle;
		Weapon1=;
		Weapon2=MYSNIPER_LONGRIFLE;
		}
	}
```

- Its player switches it on and off: a button in both interfaces (named as `Name` says, in the
  modern interface's standing orders, lit while it is on) and a key, Alt+T. The computer players
  switch it to whichever set does more to the enemies about.
- `SpeedMultiplier=` (a share of its speed, 1 its whole) slows (or speeds) the unit while the
  toggle is on, on top of its share on land or in the water: the Supreme Commander factions'
  Usha-Ah goes at three quarters of its speed in its sniper mode (`SpeedMultiplier=0.75`). A
  toggle may give a speed alone, with no weapons.
- Give each slot the keys of the weapon that fires there (`BadTargetCategory<n>`,
  `OnlyTargetCategory<n>`): a slot's keys go with the slot, whatever fills it. Putting the toggle's
  weapons in slots of their own, the unit's emptied, keeps each weapon's keys its own.
- The toggle goes over what the unit's enhancements put in a slot. A launcher that stockpiles its
  missiles, swapped or emptied, loses the missiles built and the one under way, as an
  enhancement's does.
- A script with a function `SetToggle(on)` is told (1 on, 0 off), to move its parts.

**Stealth fields and jamming.** `RadarStealthField=` and `SonarStealthField=` (pixels): while the
unit is at work (finished, switched on or not switchable, its upkeep paid, not paralysed) its side's
units within them are hidden from enemy radar (and sonar) as `Stealth=1` hides a unit. TA's
`RadarDistanceJam` and `SonarDistanceJam` do the same, and hide missiles from radar besides.
Enhancements may give both. (Supreme Commander's jammers scatter false blips over the enemy's radar
and hide nothing; the factions' jammers are TA's in TA Reborn: they hide what is near them.)

**Remote viewing.** `RemoteViewRadius=` (pixels) and `RemoteViewEnergy=` (energy a second): told
to view a place (REMOTE VIEW in both interfaces, Alt+V, with its own pointer; `Order::RemoteView`),
the unit sees round it as far as `RemoteViewRadius`, as though from 400 pixels over the ground
there, every tick it is at work and pays its energy. Anywhere on the map. It goes on as long as the
order stands: Stop or another order ends it. An enhancement may give it.

**A stun beside a weapon's damage.** `paralyzetime=` (seconds, in the weapon's section): the
enemies its shot hits are stunned for that long, as TA's paralyzers stun theirs (unable to move,
fire or build, their scripts frozen; a longer stun already on is not cut short; none past a
minute), and take its damage too.

| Key | What it does |
| --- | --- |
| `paralyzetime` | Seconds of stun. A TA paralyzer (`paralyzer=1`), whose damage is its stun, plays no `paralyzetime`. |
| `paralyzeradius` | How far round where the shot goes off it stuns (pixels); the unit it hits always. None: as far as its blast (`areaofeffect` / 2). |
| `paralyzeonfire` | `1`: it goes off round the unit firing it as it fires, not where its shot goes off (Supreme Commander's Chrono Dampener). |
| `paralyzeexempt` | `Category` tokens: a unit with any of them is spared (`COMMANDER EXPERIMENTAL`). |

Its own side and its allies are never stunned, nor aircraft, nor `ImmuneToParalyzer` units, nor
what is wholly under the water for a weapon that does not go under it (`waterweapon`). The stunned
show it as TA's paralysed do (a crackle over them, a bar, "Paralyzed" on their card).

**A regeneration aura.** `RegenAuraRadius=` (pixels) with `RegenAuraRate=` (hit points a second)
or `RegenAuraShare=` (a share of each unit's most health a second, held to `RegenAuraRate` where
both are given): once a second, while the unit is at work, it mends its side's and its allies'
other finished units whose middle is within it (and their own size), to their most. A unit within
several takes the strongest alone. An enhancement may give one.

The mod check tells a minimum range no less than its weapon's range, a stun's other keys without
`paralyzetime` (or with a TA paralyzer), half an aura, `RemoteViewEnergy` without a radius and a
toggle naming a weapon nobody defines, and its report lists what the mod uses of them. The
information page (F1) shows them.

#### Shields

A unit may carry a shield, as Supreme Commander's shield generators, shielded units and commanders
do: keys of its `[UNITINFO]`, or of an enhancement's section (its shield then in place of the unit's
own while installed). One shield a unit. TA's own units have none; TA itself ignores the keys.

```text
[UNITINFO]
	{
	UnitName=MYSHIELD;
	OnOffable=1;
	ActivateWhenBuilt=1;
	ShieldHealth=9000;
	ShieldRegen=120;
	ShieldRegenDelay=1;
	ShieldRechargeTime=15;
	ShieldRadius=400;
	ShieldHeight=320;
	ShieldEnergyUse=200;
	...
	}
```

| Key | What it does |
| --- | --- |
| `ShieldHealth` | Its hit points. Without them the other keys do nothing (the mod check says so, `unit.shield`). |
| `ShieldRegen` | Hit points a second it regains while it is up. |
| `ShieldRegenDelay` | Seconds after its last hit before it regains (1 by default). |
| `ShieldRechargeTime` | Seconds a collapse keeps it down; it comes back whole (10 by default). |
| `ShieldRadius` | A bubble's radius across (pixels). None: a personal shield. |
| `ShieldHeight` | A bubble's height over the unit's foot (pixels; as far down, under the ground: an ellipsoid round its foot). None: as high as it is wide. |
| `ShieldEnergyUse` | Energy a second it takes while it is switched on, up or recharging. |

- **A personal shield** takes the damage its unit takes before its health does, as much as it has;
  the rest goes to the unit. Its own blast (a self-destruct) goes through.
- **A bubble** stops its enemies' shots (shells, missiles, lasers, bombs, a Commander's D-gun) that
  come into its dome from outside: they burst on it, and the dome takes their whole damage. A blast
  going off outside the dome (on it, or near it) spares what is under it and the dome takes what of
  it reaches the dome, as a unit there would (its edge falloff); overlapping domes each take what
  reaches them. What a dome cannot hold (it collapses taking it) goes through to what is under it,
  that share of the blast. Not stopped: its own side's and its allies' shots, shots fired from under
  the dome (they go out, an enemy's too: an enemy under it fires freely), a blast going off under
  it, strategic missiles (`targetable` of the strategic class: they go through shields, as Forged
  Alliance's nukes do, and so do their blasts: one going off outside a dome takes nothing off it and
  is held off nothing under it), what runs under the water (`waterweapon`: torpedoes and depth
  charges pass under, and so do their blasts) and interceptors. A paralyzer's shot bursts on it
  too, stunning nothing under it, and takes nothing off it; a piercing shot (`noexplode`) stops at it as well,
  harming nothing under it. Aircraft count as flying over every dome: an aircraft's shot fired from
  under an enemy's dome bursts on it at once (TA's flying heights are low, under a big dome's top).
  A dome flatter than a ball (`ShieldHeight` under `ShieldRadius`) is met by every blast that
  reaches it, wherever on it.
- **Hit points**: run out, a shield collapses, and comes back whole `ShieldRechargeTime` seconds
  later, the time counting only while it is powered. Hit, it regains `ShieldRegen` a second once
  `ShieldRegenDelay` seconds have gone without a hit.
- **Power**: it is up while its unit is finished and whole (not being taken apart by its own side),
  neither carried nor stunned, switched on (or not switchable, as a Commander) and its upkeep paid:
  `ShieldEnergyUse` is part of the unit's upkeep while it is switched
  on, so short of energy it drops as a radar does, and switched off it is down and costs nothing.
  Switched on again, or with its energy again, it comes back up five seconds later with the hit
  points it had. Give a shield generator `OnOffable=1` and `ActivateWhenBuilt=1` for a switch.

The battlefield shows a bubble as a faint dome in its owner's colour, rippling out from where it is
hit and flashing as it collapses and comes back, and a personal shield as a thin shell round its
unit. The unit card shows a shield's hit points under the unit's health (and why it is down), the
classic interface a bar under the health bar, and the information page (F1) its figures. The
computer players put shield generators (buildings with a bubble and no gun) up by their factories
and defences once their economy carries the upkeep, take a commander's shield enhancement when rich,
count a dome in what guards a place, keep their tactical missiles off what a dome covers and turn
their long-range guns elsewhere first. The mod check tells shield keys without `ShieldHealth`, and its report lists what the mod
uses of shields (`engine.shields`). The Supreme Commander factions' shields are made with these
([SUPCOM_UNITS.md](SUPCOM_UNITS.md)).

#### Logistics

Four more of TA Reborn's own, for carrying, moving and making units: air transports with several
slots, teleporting, drones and factories that move. A unit that gives none of their keys plays as
before (TA's own give none); TA itself ignores them.

**Air transports with slots.** TA's air transports carry one unit, whatever their files say (its
Atlas says 5), and so does any that names no slots. One that names them carries a unit in each:

```text
[UNITINFO]
	{
	UnitName=MYLIFTER;
	CanFly=1;
	TransportSize=3;
	TransportSlots=LeftFront RightFront LeftBack RightBack Middle:2;
	...
	}
```

- **`TransportSlots`**: pieces of its model, apart by spaces or commas, each a slot. A passenger
  hangs under its slot's piece (its top there), drawn where it rides. A slot may give its class
  after a colon (`Middle:2`; 1, small, where none is given).
- **`TransportClass`** (the passenger's; 1 where none is given): a passenger takes the first free
  slot of its own class, in the list's order, else one of the smallest larger class that is free.
- **A larger slot overlaps the smaller ones**: each slot is under the nearest slot (at rest) of each
  larger class, and while one of the two holds a unit the other is not free. Lay a medium slot
  between two small ones and a large one over all of them, as Supreme Commander's transports do
  (six small units, two medium or one large).
- How many units it carries (the information page's figure, and the computer players' reckoning)
  is how many of the smallest class it takes at once. `TransportSize` still caps a passenger's
  footprint, and `TransportCapacity` is not read.
- A load order (one after another, with Shift) takes each unit into the next free slot that takes
  it; with none, the order fails. An unload order sets every passenger down at once round the place
  given, each where the layout of the slots puts it (twice as far apart as they ride, turned with
  the transport), on the nearest ground it can stand on, clear of the others.
- The script is told `BeginTransport` and `EndTransport` as TA's transports' are; `QueryTransport`
  is not asked. Slots are read for aircraft alone (the mod check tells them on another unit): ships
  and hovercraft carry as many as `TransportCapacity` says, as before.

**Teleporting.** A unit that can teleport goes to any place on the map: told to (TELEPORT in both
interfaces, Alt+P, with TA's teleport pointer), it stands and pays its charge, as construction is
paid (a share of its energy each tick, slowed when the energy store cannot pay all that is asked of
it, nothing paid while there is none; a shortage of metal does not slow it), then lands on the
nearest spot to the place that it can stand on (within a few cells; an aircraft at the place
itself, as high over the ground as it flew), with a flash at
both ends. Stop, or another order, calls the charge off: what was paid is spent. A place with
nowhere to stand near it fails the order, before the charge and as it lands.

| Key | What it does |
| --- | --- |
| `CanTeleport` | `1`: it can teleport. A building does not, whatever it says. |
| `TeleportEnergy` | The charge's energy: a base, and a second number for so much more a pixel of the way (`TeleportEnergy=20000 4`). None given, it is free. |
| `TeleportTime` | The charge's time in seconds: a base, and so much more a pixel of the way (`TeleportTime=10 0.005`). One second where none is given. |

An enhancement may give the three keys (installed, the unit can teleport at the enhancement's
charge). The computer players do not teleport.

**Drones.** A `[DRONES]` section within the unit's `[UNITINFO]`, or within one of its enhancements'
sections, gives it units of another type that it keeps by it:

```text
[UNITINFO]
	{
	UnitName=MYSTATION;
	...
	[DRONES]
		{
		[PodOne]
			{
			Unit=MYDRONE;
			Count=2;
			RebuildTime=40;
			RebuildCostMetal=250;
			RebuildCostEnergy=2500;
			Piece=PodBay;
			Leash=480;
			}
		}
	}
```

- A section a kind of drone (any name), or the keys straight in `[DRONES]` for one kind.
- **`Unit`** (needed: the mod check tells one nobody defines) and **`Count`** (1 where none is
  given). The kinds of the unit's own and its enhancements' that name the same unit add up.
- **Made** as the unit is finished, or the enhancement installed, at once and for nothing, at
  **`Piece`** (a piece of the unit's model; none: its middle). An aircraft takes off from there; a
  unit that does not fly stands on the nearest ground it can.
- **Guarding it**: whenever a drone has nothing to do it guards its unit (a builder among them helps
  build what its unit builds, mends it, and helps mend what it mends within the leash). Its player
  may give it orders, but sent further from its unit than **`Leash`** (pixels; 512 where none is
  given), it gives them up and comes back.
- **Made again** after a loss, a kind at a time (the kind it is making again goes on while it is
  short: one of another kind lost meanwhile waits for it): its unit pays **`RebuildCostMetal`** and
  **`RebuildCostEnergy`** (none given: the drone's own price) over **`RebuildTime`** seconds (none
  given: the drone's `BuildTime` at the unit's `WorkerTime`, else thirty), as construction is paid,
  while it is finished, not paralysed and not carried.
- **With its unit**: drones die with it (taken off the map with it where it is given up), change
  sides with it, and go to what it becomes when it upgrades in place. An enhancement taken out takes
  its drones away. A drone given away or captured on its own is no longer a drone. A drone keeps no
  drones of its own.

**Factories that move.** `MobileFactory=1` makes a unit that moves (a ship, a walker, an
aircraft) a factory: its player queues the units of its menu as a factory's (the build menu shows
them so, in both interfaces), and it builds them one after another with its own build power,
paid as construction is paid, while it goes about its orders.

- **`BuildPiece`**: the piece of its model each unit is built on (its first piece where none is
  given). The unit rides there, out of the way of collisions and shots, and dies with the factory.
- Done, it is set down behind the factory on the nearest ground it can stand on (on the water for a
  ship), or takes off from it and flies clear of it, behind it, if it flies; then it follows the
  factory's rally orders (if any).
- It makes units that move: a building in its queue is left out of it, and it is given no order to
  build one of its units in the field. It makes nothing while it upgrades or installs an
  enhancement.
- **`BuildStanding=1`** (beside `MobileFactory=1`): it builds only standing still, as the Supreme
  Commander factions' Fatboy, Atlantis, Tempest, CZAR and carriers do. It starts a unit, builds on
  it and lets it go only while it stands; told to move mid-build, it goes at once, the unit waiting
  on it, unfinished, until it stops again, and then it builds on. Its script is told `StartBuilding`
  as it comes to stand with something to build, and `StopBuilding` as it lets a unit go, as the unit
  on it is taken off its queue or lost, and as it sets off (or comes to stand on the sea bed) with
  nothing on it yet. With a unit on it, its script is told nothing as it goes, nor as it builds on
  once stopped: the unit waits on it, the script still building (as Forged Alliance's Fatboy keeps
  its bay open while a unit waits on it). A script with a `StartBuilding` readies it: the factory
  starts a unit, and builds on it, only while the script holds `INBUILDSTANCE` up, as a TA factory
  waits for its yard to open, so its bay can open before anything shows on it (set it once ready,
  drop it as it shuts). One whose script has no `StartBuilding` builds as soon as it stands. One
  that walks or drives builds nothing on the sea bed: there it tells its player it cannot build, as
  a factory with no room does, and builds on once it is back on land. A ship builds on the water as
  ever. Without the key it builds as it goes.
- Its work in the field (helping what a unit it guards builds, mending, reclaiming, capturing) is
  done as any builder does it: the unit on it is built on as it goes there, waits while it works,
  and is built on again once the work is done.
- Give it `IsAirBase=1` as well and it repairs the aircraft landed on it, as a carrier does.
- The computer players make units with theirs, their best for the price that their stores and a
  minute's income pay for, and it fights with their army. One that builds standing is parked to
  build instead, out of their army: one that walks or drives forward from their rally, towards the
  enemy's base but out of the reach of the defences seen there, on dry land (as Supreme
  Commander's own AI parks its Fatboy; they also put such a factory up on dry land only, and one
  whose way is blocked builds where it stopped, out of the sea), a ship at their navy's post, an
  aircraft at their rally.

The information page (F1) shows each of them. The mod check tells slots on a unit that does not
fly, a teleport's charge without `CanTeleport` and a teleport on a building, a `[DRONES]` giving none
and a drone's unit nobody defines, a factory that moves standing or with no build power,
`BuildStanding` on a unit that is no factory that moves, and pieces these keys name that the model
has not, and its report lists what the mod uses of them.

#### A unit's making and its end

Who may build a unit, what comes out of it when it is destroyed, whether an enemy can take it over,
and bombs that go to their target. A unit that gives none of the first three plays as before (TA's
own give none); TA itself ignores them.

**Units that come out of it.** A `[DEATHSPAWN]` section within the unit's `[UNITINFO]` lets units of
other types out as it is destroyed: the crew of a carrier, the brood of a nest, the small ones a
large one falls apart into.

```text
[UNITINFO]
	{
	UnitName=MYCARRIER;
	...
	[DEATHSPAWN]
		{
		[Crew]
			{
			Unit=MYTROOPER;
			Count=5;
			Scatter=200;
			}
		}
	}
```

- A section a kind of unit (any name), or the keys straight in `[DEATHSPAWN]` for one kind: 16 kinds
  at most.
- **`Unit`** (needed: the mod check tells one nobody defines; not the unit itself) and **`Count`** (1
  where none is given, 64 at most).
- They come out finished, its side's, round where it fell, each on free ground of its own that is one
  with the nearest: none across a cliff. An aircraft is in flight, a building goes on the nearest
  site that takes it (one of a kind). Fewer come where there is no room for all.
- They come once every blast of that moment is over, so what it goes up in does them no harm.
- **Where they go**: on with its orders, if it was on its way (moves, attack-moves, patrols).
  Otherwise each goes **`Scatter`** pixels outwards, attack-moving, and stays there; without `Scatter`
  they stay where they came out. Those of a unit of a scenario's wave go for the player, as it did.
- Its side never gets more than the unit limit allows; its own place is free for the first of them.
- It makes no difference who destroyed it: blown up by its own player, it lets them out too. Nothing
  comes out of a unit that was unfinished, being carried, reclaimed or taken off the map, out of one
  that became another (an upgrade in place), or once its side is beaten. A side whose last unit
  lets others out is not beaten yet.

**Units of some sides alone.** `OnlySide=` names the sides that may build the unit, apart by blanks
or commas, as their side data names them (`OnlySide=NOVA;`). The side is the player's whose builder
it is: in a factory that several sides have, each finds its own units, and one that captures
another's factory builds no more in it than its own side may. To the others it is on no build
menu and refused if ordered, and their computer players leave it out. They may still capture one, or
raise it from its wreck. (`Side=` is what it was in TA: where the encyclopaedia files the unit. It
keeps nobody from building it.)

**What nobody can capture.** `Capturable=0`: an order to capture it is refused, its player told so,
and capturing in an area passes it by. (A Commander never can be captured, whatever its file says.)

**Bombs that go to their target.** As in TA, a unit with `Kamikaze=1` blows up, as its
`SelfDestructAs`, when an enemy ground or sea unit comes within `KamikazeDistance` pixels (without
that key, a little more than its own size). One that moves, has no weapon and gives `CanAttack=1` (TA's
Invader and Roach) is also sent at a target as an armed unit is, with ATTACK or a click: it goes past
whatever it meets, and goes off at that one, within `KamikazeDistance` of its side, or right at
the place it was sent to. What is in the air is out of its reach. Where it can get no nearer, it
gives the order up. One that flies itself (`CanFly=1`) gets at what flies as well: it goes there at its
own height, comes down on its target, or up to it, and goes off within that distance of it as the crow
flies; its blast harms aircraft too. The computer players do not build such units.

The information page (F1) shows the first three. The mod check looks for the units that come out and
for the sides, and tells a `[DEATHSPAWN]` that gives no unit, or the unit itself.

#### Weapons that take over

A parasite's bite, a hacker's beam, a boarding party: with `captureonkill=1` the hit that would have
destroyed an enemy's unit leaves it standing, on the side that fired. Until then the weapon harms as any
other. TA itself ignores these keys, and its own weapons give none.

```text
[MY_BITE]
	{
	range=40;
	reloadtime=1;
	...
	captureonkill=1;
	capturehealth=0.5;
	captureexempt=VTOL SHIP;
	capturecolors=1;
	diesonhit=1;
	[CAPTURESPAWN]
		{
		After=60;
		Unit=MYCRAWLER;
		Count=5;
		Scatter=200;
		}
	[DAMAGE]
		{
		default=100;
		}
	}
```

| Key | What it does |
| --- | --- |
| `captureonkill` | `1`: what a hit of it would destroy changes sides instead. |
| `capturehealth` | The share of its most health it has then, 0.01 to 1 (0.5 without the key). |
| `captureexempt` | `Category` tokens: a unit with any of them is destroyed, as by any weapon (`VTOL SHIP`). |
| `capturecolors` | `1`: it keeps the colours it had, on the battlefield. On the minimap and wherever it is named it is its new side's. |
| `[CAPTURESPAWN]` | What comes out of a unit it took once that is destroyed in its turn. It is written as `[DEATHSPAWN]` is ([above](#a-units-making-and-its-end)), with **`After`**: only from so many seconds after it was taken (for all kinds in it, or a kind's own; 0 without). |
| `diesonhit` | `1`: the unit firing it is used up by its first hit on an enemy. It goes with the others or stands alone: a unit that rams, a living shell. |

- **What it takes** is what an order to capture could: an enemy's finished unit or building, with what it
  carries and its drones. It drops its orders and its queue, and holds, returns or opens fire as the unit
  that took it does. What cannot be captured is destroyed as ever: a Commander, what carries one, a unit
  with `Capturable=0`. So is an unfinished one, and one that its new side has no room for under the unit
  limit.
- It is nobody's kill: it gives no experience and counts as captured, in a mission's goals too.
- Every hit counts, a blast's as well: with a wide `areaofeffect` it takes all round it that it would have
  destroyed. One of TA's paralyzers (`paralyzer=1`) destroys nothing, and takes nothing.
- What the weapon left in it, its old colours and what is to come out of it, lasts while it stays with the
  side that took it. Captured or given away it is its new side's through and through; taken over once more,
  it goes by the weapon that took it last, and wears the colours it has kept.
- A unit used up (`diesonhit`) is destroyed by its own hand, and nobody's kill: it goes up in its
  `ExplodeAs` and leaves its `Corpse` as any unit does, so give it none to have it just vanish. A shot that
  hits a friend, the ground or nothing costs it nothing.
- The computer players use such weapons as any others, and reckon one that uses up its unit by a single
  shot.

The information page (F1) tells all of it, and of a unit of yours what would come out of it, and in how many
seconds. The mod check looks for the units that come out, and tells the other keys without `captureonkill`, one
with `paralyzer=1` or no damage, and a `[CAPTURESPAWN]` that gives no unit.

#### Units in numbers

Crawlers, drones, militia: small units that are worth something only as many. These keys in a unit's
`[UNITINFO]` let a click make a whole squad of them, let them run like a swarm, and let them raise the
fallen. TA itself ignores them, and its own units give none.

```text
[UNITINFO]
	{
	UnitName=MYCRAWLER;
	...
	SquadSize=10;
	LooseOrder=1;
	Weave=15;
	RaisesWrecks=1;
	RaiseHealth=0.5;
	RaiseRange=160;
	RaiseColors=1;
	}
```

| Key | What it does |
| --- | --- |
| `SquadSize` | How many an order at a factory makes, 1 to 32 (1 without the key). They count as one under the unit limit and are selected together. |
| `LooseOrder` | `1`: units of one side that say so pass through each other on the move, and march in no formation. |
| `Weave` | How far its course swings to either side of its way, in degrees, up to 45 (0 without the key: it goes straight). |
| `RaisesWrecks` | `1`: it raises a wreck as the unit it was, by going into it. That uses it up. |
| `RaiseHealth` | The share of its most health the unit raised has, 0.01 to 1 (0.5 without the key). |
| `RaiseRange` | How near a wreck it goes for by itself, in pixels, up to 1024 (without the key: only when told). |
| `RaiseColors` | `1`: the unit raised keeps the colours it fell in, on the battlefield. |

- **A squad** (`SquadSize=10`) is made one unit after another, each for the price and in the time its file
  gives: the build menus show what all of it costs. The order stays first in the factory's queue until the
  last one is done. Taken off the queue, or stopped, it leaves those made so far. The next one is started
  as soon as the one before has left the pad.
- Under the unit limit every `SquadSize` of them take one place, whoever made them. A click on one, or a
  box round it, selects its squad, and Shift+click adds all of it or lets it go. One that changes sides is in no squad.
- Units of the kind that come out of another together (`[DEATHSPAWN]`, `[CAPTURESPAWN]`), or that a
  scenario puts down or sends together, are squads too. A constructor makes one at a time, and what does not
  move is always made one by one.
- **Loose order** (`LooseOrder=1`) is for ground, hover and naval units. Once they stand they make room for each
  other as any do, and to all other units they are as solid as the rest. Sent off together, each goes to its
  place at its own speed.
- **Weaving** (`Weave=15`), a unit swings out to one side, over to the other and back in about sixteen times
  its radius, each in a swing of its own. It comes straight out of its factory, and straight up to where it is going.
- **Raising wrecks.** RESURRECT sends it into a wreck, as it sends a unit with `CanResurrect`: of several
  selected the nearest, another into the next wreck, and in an area one into each. What stands up is a
  finished unit of its side, at no cost, which goes on with what the other was at. The unit that went in
  is gone: no blast, no wreck, no loss.
- It raises the whole wreck of a unit that moves, whoever lost it. A Commander's, that of a unit with
  `Capturable=0` and a heap stay where they lie, and so does one for which the unit limit has no room.
- With a `RaiseRange` it goes by itself for the nearest wreck its side sees, one of them to a wreck: with nothing to
  do, on an attack-move or on patrol. Told to hold its position, or on a plain move, it leaves them alone.
- The computer players make and use such units as any others, a squad at a time. They send none into wrecks:
  give theirs a `RaiseRange`.

The information page (F1) tells all but the weaving. The mod check tells a `SquadSize` past 32 or on what does not
move, `LooseOrder` and `Weave` on what flies or stands, and the `Raise` keys without `RaisesWrecks`.

#### What TA Reborn does not run

TA Reborn runs no code from a mod: patched executables (`TotalA.exe` and the like), DLLs and
settings files are left out of installs, and the report notes one a mod folder holds as **NOT
USED**. What such an engine did by itself, beyond what the data and scripts say, does not happen;
the script values it answered that TA Reborn does not are named by the check.

### Checking a mod

`ta-tools`, TA Reborn's tools for mod makers, comes with the game:

| Package | Where it is | How to run it |
| --- | --- | --- |
| Windows, the setup or the portable ZIP | `ta-tools.exe`, beside `ta-reborn.exe` (`C:\Program Files\TA Reborn\` by default) | `& 'C:\Program Files\TA Reborn\ta-tools.exe' --help` in PowerShell |
| Linux, the `.deb` and Arch packages | `/opt/ta-reborn/ta-tools` | `ta-reborn-tools --help` (it is on the PATH under that name) |
| Linux, the portable archive | `ta-tools`, beside `ta-reborn` (in `~/.local/share/ta-reborn/` once `install.sh` has installed it) | `./ta-tools --help` in that folder |
| macOS | Inside the application, `TA Reborn.app/Contents/MacOS/ta-tools` | `"/Applications/TA Reborn.app/Contents/MacOS/ta-tools" --help` |

It is a command-line program: run it in a terminal (PowerShell or the Command Prompt on Windows).
`ta-tools --help` lists its commands, mod makers' first; `ta-tools <command> --help` tells one. Run
it from a folder of your own, not the game's: `mod pack` writes its ZIP in the current folder.

It plays the copy of the original game the launcher plays: the folder chosen on the launcher's
**PLAY** page (**CHANGE…**), read from the launcher's settings (those of the commander chosen
there). It only reads them, and never changes them. With no folder chosen, it looks where the
game looks by itself: `TA_REBORN_GAME_DIR` if set, then the registry, Steam and the usual
folders. `--config <file>` reads another settings file, as the launcher's own `--config` does.
From TA Reborn's source, `cargo build --release -p ta_tools` builds it as
`target/release/ta-tools`.

The launcher checks every installed mod (**MOD INFO**). `ta-tools validate-mod` runs the same check
from the command line:

```text
ta-tools validate-mod "<mod folder or TA archive>" [--mod <dependency>]... [--json] [--fail-on error|warning|never] [--inherited]
```

| Option | What it does |
| --- | --- |
| `--mod <folder or archive>` | A mod this one depends on, and those that one depends on: repeat it. They are mounted in the order the game would mount them together, whatever order they are given in. Without one the mod needs, the check is incomplete. |
| `--json` | The report as JSON instead of text. |
| `--fail-on` | `error` (the default): exit with 1 when an error counts against the mod, or the check is incomplete. `warning`: a warning too. `never`: always 0. |
| `--inherited` | Also list the findings that are there without the mod. |

It prints what counts against the mod, then how TA Reborn plays what it uses
([above](#how-ta-reborn-plays-it)); `--json` gives both. A mod whose `mod.toml` does not read is
refused, as the game leaves it out. It checks folders and TA archives: to check a `.zip`, install
it first with `ta-tools mod-install` into a scratch folder
([below](#installing-a-package-as-the-launcher-does)).

Its other commands read the game with mods over it: `--mod`, repeatable, mounts each in the order
given (without resolving dependencies).

| Command | What it does |
| --- | --- |
| `ta-tools --mod <mod> data` | Loads every unit, weapon, feature, movement class and side; lists reference problems and builders with nothing to build |
| `ta-tools --mod <mod> data --menus` | Every builder's menu, a line each (`menu NAME n: …`), and what the computer players' lists add (`ai menu NAME n: …`) |
| `ta-tools --mod <mod> data --unit ARMCOM` | One unit's definition as read, with its weapons |
| `ta-tools --mod <mod> find units --ext fbi` | The files under a folder, each with the archive or folder it comes from (`-r` for subfolders) |
| `ta-tools --mod <mod> cat units/armcom.fbi` | A file as the game reads it (`--out <file>` saves a binary one) |
| `ta-tools --mod <mod> validate` | Decodes every GAF, 3DO, COB, TNT, PCX and TDF file and reports failures; exits 1 when one of the mod's does not read |
| `ta-tools verify <folder>` | Unpacks every file of every archive in a folder; names an archive that does not open and goes on; exits 1 when anything did not read |
| `ta-tools --mod <mod> cob scripts/armcom.cob` | Disassembles a script |
| `ta-tools --mod <mod> model objects3d/armcom.3do` | A model's pieces (`--obj <dir>` writes it as OBJ) |
| `ta-tools info` | The install found, its folders, and the mods in TA's folder left out of it |
| `ta-tools [--mod <dependency>] i18n mod <mod folder> [--all]` | Writes the mod's `lang/template.toml` and adds new texts to its languages ([translations](#translations)) |
| `ta-tools ai new <folder> [--from example\|starter] [--id <id>] [--name "<name>"]` | Makes a computer player's project, with the mod it plays in ([computer players](#computer-players-of-a-mods-own)) |
| `ta-tools ai build <folder> [--mod <mod folder>]` | Builds it for WebAssembly, makes the module a component, loads it as the game does and writes it into its mod (`--mod`: into that mod's `ai/`, for a project whose mod is elsewhere) |

### Installing a package as the launcher does

```text
ta-tools mod-install <package.zip|.7z|.rar> <mods folder> [--id <id>] [--name <name>]
```

It unpacks the package, picks its content as the launcher does, prints what it chose (archives,
folders, documents, renamed folders, placeholders, the units and maps, what it left out) and
installs it in the mods folder given. A package with a `mod.toml` keeps it (one that does not
read is refused, as the launcher refuses it); `--id` and `--name` choose others, and the id is held
to the launcher's rules. Use it to see what players will get from your package.

### Testing in the game

Keep your tests out of your own settings:

- **Windows:** set `APPDATA` to a scratch folder holding `TA Reborn\config.toml` and
  `TA Reborn\mods\<id>\`, then start the game from that shell:

  ```powershell
  $env:APPDATA = 'D:\ta-test'
  # D:\ta-test\TA Reborn\config.toml holds:
  #   [mods]
  #   enabled = ["naval-additions"]
  & 'C:\Program Files\TA Reborn\ta-reborn.exe' --map "Coast To Coast"
  ```

- **Linux and macOS:** `XDG_CONFIG_HOME` does the same (`$XDG_CONFIG_HOME/ta-reborn/`).
- **The launcher:** `ta-launcher --config D:\ta-test\config.toml` keeps its settings, mods
  (`D:\ta-test\mods`), caches and logs in that folder, and the games it starts use it too.

The game's options for trying a mod:

| Option | What it does |
| --- | --- |
| `--map "<map>"` | Starts a skirmish on that map at once |
| `--open-skirmish`, `--skirmish-map "<map>"` | Opens the skirmish page (with that map chosen) |
| `--skip-intro` | Skips the intro movies |
| `--no-mods` | Plays without the mods that are on, to compare |
| `--classic-ui` | The classic interface whatever the settings say (side panels made for 768-pixel screens, shared places) |
| `--game-dir <folder>` | The original game's folder, when it is not found |
| `--load <file.tasav>`, `--replay <file.tarep>`, with `--anyway` | Opens a saved game or replay; `--anyway` opens it as it is, though made with other mods |
| `--mission "<campaign>:<n>"` | Starts a campaign's mission at once (`"arm campaign:0"`, the first; a campaign by its file's name or its title) |
| `--scenario <id>` | Starts a scenario at once (a mod's by `<mod id>/<id>`; `--side CORE` on a side it offers; `TA_SCENARIO_DIFFICULTY=easy`, `normal` or `hard`) |
| `--open scenarios` | Opens the Scenarios page (`TA_SCENARIO=<id>` with that one chosen, `TA_SCENARIO_SIDE=<side>` on that side) |
| `--screenshot <file.png> --frames <n>` | Saves a picture after n frames and closes |

The game's log (`logs\game.log` in the settings folder) names the mods mounted, and the original
game's archives they replace; for a mission, how many units it placed (and the names it left out,
unknown), and once it is decided, the goals that decided it.

#### A battle of computer players: `ta-tools soak`

```text
ta-tools soak [--mod <mod>]... [--map "<map>"] [--minutes <n>] [--sides <A>,<B>] [--difficulty easy|normal|hard] [--seed <n>] [--players <n>] [--starts <n>,<n>...] [--ai <id>[:<option>=<choice>,...]] [--against easy|normal|hard|<id>[:...]] [--once] [--commander] [--details] [--json]
```

Two computer players fight a battle with the mod on, with no window, as fast as the computer goes
(a twelve-minute battle takes a few seconds). The mods are mounted as the game mounts those
turned on: give each mod yours depends on with `--mod` too, in any order. The battle is on
Mossvale, one of TA Reborn's own maps (`--map` names another), and lasts 12 minutes (`--minutes`,
up to 240). Arm plays Core, or the data's first two sides play. `--sides` names two: P0 plays the
first, P1 the second (`--sides ARM,ARM` plays a side against itself). `--seed` plays another battle
on the same map. `--players` sets more players, up to the map's start positions: the sides take
turns round them. The players start from the map's first start positions, in its order; `--starts`
names one for each player in turn by its number in the map's list, from 0 (`--starts 2,0`: P0
from the map's third, P1 from its first).

A mod's own [computer player](#computer-players-of-a-mods-own) plays P0 (and every other player
from it) with `--ai <id>`, its options after a colon (`--ai ta42:difficulty=hard,zones=on`;
`<mod id>/<id>` where two mods have one of that id). `--against` says who plays P1 (and every
other player from it): TA Reborn's own at a level (`easy`, `normal`, `hard`; else at
`--difficulty`), or a mod's computer player as `--ai` names one. A mod's plays in its sandbox, as
the game runs it, and the battle is played twice, to prove it plays the same each time, as
multiplayer needs (`--once` plays it once).

The battle goes on to its last minute whatever becomes of the Commanders, so that there is more of it
to learn from; with `--commander` a player that loses its Commander is beaten, and the battle ends
with one side left, as a skirmish does by default.

It tells:

- who won, or, when no side was beaten, which is ahead (what each owns, at its cost, unfinished work by the share built);
- when a side lost its Commander, if it fought on without;
- each side's income at 5, 10, 20 and 30 minutes and in all, its army at the end by tier, the
  units it built by type (your mod's by name), and those its menus offer that it never built;
- how long its factories stood idle, and how long it was short of metal and of energy, and out of
  energy with its metal store full (metal thrown away for want of power);
- your mod's units that are on no menu of the sides that played;
- script faults, and the other warnings the game logged;
- a mod's computer players' thinks, how long they took on this computer (on average and at
  most), the most of a think's allowances they used (fuel, the game's work, memory) and, for one
  that stopped, when and why; and whether the battle played the same twice; with `--details`,
  where its thinks' time went: the game answering each of the contract's functions it called (how
  many calls, their share of the time, the time a call), and taking the battle's snapshot for each
  think, the rest its own (`--details` also prints the battle as it goes);
- if the simulation crashes, when, what it was doing, and the battle up to then.

A unit never built is no fault in itself: the computer players choose by their own rules, and a
longer battle, another map or another seed tells more. `--json` gives the whole report as JSON. It
exits with:

| Code | When |
| --- | --- |
| 0 | The battle played to its end |
| 1 | It could not start: no copy of the game found, a mod that does not read, mods the game would not load together, no such map or side, a mod's computer player that does not start |
| 2 | It played, but something went wrong: a side never finished a factory (in a battle of three minutes or more), scripts the simulation had to stop, a unit destroyed or finished twice, a mod's computer player that stopped, a battle that played otherwise the second time |
| 3 | The simulation or a computer player crashed |

#### From the source tree

With TA Reborn's source and a Rust toolchain, the tests play a mod over the game. `TA_TEST_MOD`
names the mod's folder (an absolute path, with its `mod.toml`):

| Test | What it does |
| --- | --- |
| `cargo test --release -p ta_ai --test skirmish -- --nocapture` | Computer players fight a battle with the mod (`TA_TEST_SIDES=TAL,CORE` its sides, P0's first, `TA_TEST_MAP`, `TA_TEST_MINUTES`): the battle `ta-tools soak` plays, with more settings and the battle's details as it goes |
| `cargo test --release -p ta_sim --test animation_scan -- --ignored --nocapture` | Every unit's animations, checked for pieces sunk into the ground, flown off or crossed over, and pieces standing on nothing (`TA_UNITS=a,b` for some) |
| `cargo test --release -p ta_sim --test mod_upgrades -- --ignored --nocapture` | Each building and factory builds the module or upgrade its menu offers, and takes it on |
| `cargo test --release -p ta_sim --test mission every_mission -- --ignored --nocapture` | Every campaign mission with the mod, 30 seconds each with the computer players: those decided early, and the goals that decided them; `every_campaign_mission_can_be_played` (not ignored) lists those the mod's data cannot play, and why |
| `TA_LAYOUT_DIR=<dir> cargo test --release -p ta_game --bin ta-reborn scenario::placement_tests::scenario_layout_maps -- --ignored --nocapture` | Every scenario's layout pictured from above, the mod's own among them, with its faults listed (`TA_SCENARIO=<mod id>/<id>` one); `every_scenario_places_its_forces_by_the_simulations_rules` (not ignored) places each |

### Publishing a mod

- Give it a `mod.toml` with a stable `id` and a `version` string, and raise the version with every
  release. With a `mod.toml`, a new version replaces the old whatever the package's file is called;
  without one, the id comes from the file's name, and a renamed package installs as another mod.
- Put the content at the top of the package, or in one folder holding the `mod.toml` beside TA's
  folders. Read-me files beside the `mod.toml`, and those at the top of a `docs/` folder, are kept
  in the mod's `docs/`; other folders of your own (sources) are left out.
- A ZIP needs no extra program on Windows and macOS; on Linux, and for some RAR files, players need
  7-Zip.
- Ship no executables or DLLs (they are left out), and none of TA's own files: players have the
  game.
- Name your archives after your mod, not after TA's, unless replacing TA's archive is what you mean.
- Declare in `depends` the mods yours needs: players are told, and turn them on with a click.
- Run `ta-tools validate-mod` (with `--mod` for each dependency) until nothing counts against the
  mod, or you know why. `--fail-on error` suits an automated build.
- Pack it with `ta-tools mod pack`:

  ```text
  ta-tools mod pack "<mod folder>" [--mod <dependency>]... [--out <folder>] [--force]
  ```

  It checks the mod as `validate-mod` does and prints the summary. When errors count against the
  mod, or the check is incomplete (give each mod it depends on with `--mod`), it packs nothing;
  `--force` packs it all the same. It writes `<id>-<version>.zip` into `--out`, else the current
  folder (never into the mod's own folder): the `mod.toml` at its top, and what an install of the
  folder keeps (TA's folders, archives, read-me files, the launcher's pictures, and the empty
  placeholders that blank the original game's archives of their names), none of your sources or
  programs. It then unpacks the ZIP and installs it in a scratch folder as the launcher does, and
  checks that the install holds the same files as the folder's own and replaces the same original
  archives. It prints what went in and what it left out, the ZIP's size and its SHA-256, for your
  download page.
- Try the package with `ta-tools mod-install`, then play it.

### Where to look in the code

| Topic | Files |
| --- | --- |
| The manifest, discovery, the mod folders, mounting, the load order, digests | `crates/ta_vfs/src/mods.rs` |
| Layers, archive precedence, renamed folders | `crates/ta_vfs/src/lib.rs` |
| Installing packages | `crates/ta_vfs/src/package.rs` |
| Units, weapons, features, sides, build menus | `crates/ta_data/src/lib.rs`, `crates/ta_data/src/unit.rs` |
| Sound tables, add-ons, sets and keys; the engine's caps and reach; units heard as they go | `crates/ta_audio/src/categories.rs`, `crates/ta_audio/src/voices.rs`, `apps/ta_game/src/audio.rs`, `apps/ta_game/src/audio/units.rs` |
| The mod check | `crates/ta_data/src/validation.rs`, `apps/ta_launcher/src/validation.rs` |
| `ta-tools mod new`, `mod pack` and `soak` | `apps/ta_tools/src/mod_new.rs`, `apps/ta_tools/src/mod_pack.rs`, `apps/ta_tools/src/soak.rs`; the battle and its measures, `crates/ta_ai/src/soak.rs` |
| A mod's presentation: its pictures, preview and links, and their check | `crates/ta_vfs/src/mods.rs` (`Media`), `apps/ta_launcher/src/mod_media.rs`, `crates/ta_data/src/presentation.rs` |
| A mod's interface theme: the palette, applying it in battle (the HUD alone: `hud`, `reborn`), its check | `crates/ta_vfs/src/mods.rs` (`Theme`), `crates/ta_ui/src/theme.rs` (`Palette`, `hud`), `apps/ta_game/src/mod_theme.rs`, `apps/ta_game/src/hud_skin.rs`, `crates/ta_data/src/presentation.rs` |
| Script values | `crates/ta_sim/src/host.rs` |
| Adjacency, buildings working round them | `crates/ta_data/src/adjacency.rs`, `crates/ta_sim/src/sim/adjacency.rs`, `crates/ta_sim/src/sim/repair_round.rs`, `apps/ta_game/src/hud/adjacency.rs` |
| Abilities: minimum ranges, toggles, stealth fields, remote viewing, stuns, auras | `crates/ta_data/src/toggle.rs`, `crates/ta_sim/src/defs.rs` (`Abilities`), `crates/ta_sim/src/combat.rs` (`too_near`), `crates/ta_sim/src/combat/stun.rs`, `crates/ta_sim/src/sim/toggle.rs`, `remote_view.rs`, `aura.rs`, `crates/ta_data/src/validation/abilities.rs`, `apps/ta_game/src/game/abilities.rs`, `apps/ta_game/src/hud/abilities.rs` |
| Weapons' looks and effects of a mod's own, adjacency beams | `crates/ta_data/src/weapon.rs` (`WeaponLook`), `crates/ta_data/src/effect.rs`, `apps/ta_game/src/effects_mods.rs`, `crates/ta_render/src/gpu_particles.rs` |
| Strategic icons (`IconType`, icon types), a map's time of day, weather and world, their check | `crates/ta_data/src/icon.rs`, `crates/ta_data/src/map.rs` (`Atmosphere`), `crates/ta_data/src/validation/looks.rs`, `apps/ta_game/src/strategic.rs`, `crates/ta_render/src/shaders/icon.wgsl`, `apps/ta_game/src/minimap/marks.rs`, `apps/ta_game/src/effects_ambient.rs` (`map_weather`), `apps/ta_game/src/app.rs` (`time_of_day`) |
| Shields | `crates/ta_data/src/shield.rs`, `crates/ta_sim/src/defs.rs` (`Shield`), `crates/ta_sim/src/sim/shield.rs`, `crates/ta_ai/src/shields.rs`, `crates/ta_render/src/shields.rs`, `apps/ta_game/src/shields.rs`, `apps/ta_game/src/hud/shield.rs` |
| Logistics: air transports with slots, teleporting, drones, factories that move | `crates/ta_data/src/transport.rs`, `teleport.rs`, `drones.rs`, `crates/ta_sim/src/sim/transport.rs`, `teleport.rs`, `drones.rs`, `mobile_factory.rs`, `speed.rs`, `crates/ta_data/src/validation/logistics.rs`, `crates/ta_ai/src/mobile.rs`, `apps/ta_game/src/effects_teleport.rs`, `apps/ta_game/src/hud/logistics.rs` |
| A unit's making and its end: what comes out of it, sides' own units, what cannot be captured, bombs that go to their target | `crates/ta_data/src/spawn.rs`, `crates/ta_data/src/unit.rs`, `crates/ta_sim/src/sim/spawns.rs`, `crates/ta_sim/src/mission.rs` (`may_build`), `crates/ta_sim/src/combat.rs` (`update_attack_order`), `crates/ta_data/src/validation/fates.rs`, `apps/ta_game/src/hud/logistics.rs` (`fate_lines`) |
| Weapons that take over, and those that use up their unit | `crates/ta_data/src/capture.rs`, `crates/ta_sim/src/combat/takeover.rs`, `crates/ta_sim/src/sim/spawns.rs` (`lets_out`), `crates/ta_data/src/validation/fates.rs`, `apps/ta_game/src/scene.rs` (`colour_worn`), `apps/ta_game/src/hud/abilities.rs` (`weapon_lines`) |
| Units in numbers: squads, loose order, weaving, and wrecks raised by going into them | `crates/ta_data/src/squad.rs`, `crates/ta_sim/src/sim/squads.rs`, `crates/ta_sim/src/sim/raise.rs`, `crates/ta_sim/src/crowd.rs`, `crates/ta_sim/src/avoid.rs`, `crates/ta_data/src/validation/squads.rs`, `apps/ta_game/src/hud/squads.rs`, `apps/ta_game/src/game/raising.rs` |
| Models' surfaces and clips (walks, deaths, buildings at work) | `crates/ta_formats/src/surface.rs`, `crates/ta_formats/src/anims.rs`, `apps/ta_game/src/scene/walk.rs`, `apps/ta_game/src/scene/work.rs`, `apps/ta_game/src/effects_remains.rs` |
| The classic build pages, 768-pixel layouts, shared places | `apps/ta_game/src/hud_classic_art.rs` |
| The catalogue, installs, the MODS page | `apps/ta_launcher/src/catalogue.rs`, `getmods.rs`, `modlist.rs`, `mod_library.rs`, `pages/mods.rs`, `pages/mod_order.rs`, `pages/mod_rack.rs`, `pages/mod_report.rs` |
| The mods of saved games and replays | `crates/ta_config/src/records/mods.rs` |
| Translations: reading a mod's `lang/`, the data's texts, showing them (`td`), the check, the launcher's mod words, `ta-tools i18n mod` | `crates/ta_data/src/lang.rs`, `crates/ta_ui/src/i18n.rs`, `crates/ta_data/src/validation/translations.rs`, `apps/ta_launcher/src/mod_words.rs`, `apps/ta_tools/src/i18n.rs` |
| Computer players' names and words, a side's transmission card: their formats, who speaks how, the card, their check | `crates/ta_data/src/chatter.rs`, `crates/ta_data/src/transmission.rs`, `apps/ta_game/src/chatter.rs` (`Manners`, `draw`), `apps/ta_game/src/hud/comms.rs`, `crates/ta_data/src/validation/voices.rs` |
| Scenarios, soundtracks and mutator presets: their formats, the game's lists, their check | `crates/ta_data/src/scenario.rs`, `soundtrack.rs`, `mutators.rs`, `crates/ta_data/src/validation/content.rs`, `apps/ta_game/src/scenario.rs` (`catalogue`), `apps/ta_game/src/audio.rs` (`apply_soundtrack`), `apps/ta_game/src/menu.rs` (`read_mod_presets`) |
| Computer players of a mod's own: the manifest's, the seats, the sandbox, their check, `ta-tools ai` and `soak --ai`, the kit | `crates/ta_vfs/src/mods.rs` (`ComputerPlayer`), `apps/ta_game/src/mod_ai.rs`, `apps/ta_game/src/menu.rs`, `apps/ta_game/src/lobby/page.rs`, `crates/ta_ai_host/`, `crates/ta_ai_api/`, `crates/ta_data/src/validation/computers.rs`, `apps/ta_tools/src/ai.rs`, `apps/ta_tools/src/soak.rs`, `sdk/` |
| `ta-tools` | `apps/ta_tools/src/main.rs` |
