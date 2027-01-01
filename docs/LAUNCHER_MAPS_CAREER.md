# Maps, commander profiles and achievements

## Launcher controls

The profile control in the top right shows the commander's picture, their name over their rank
and level, and the way to the next level in green lamps. It is as wide as the name and the rank
want, in the room the search box and the music leave it; cut, the rank's line keeps the level
before the title (“Level 45 · Lieutenant Colonel”). A press opens the commander menu: the
dossier with the rank's insignia, the next rank and the level it comes at, and the XP track with
its figures beside it (past the top level, toward the next service star); **View Profile** and
**Achievements**; the commanders of this device to switch between; and **New Profile**, **Edit
Profile** and **Manage Profiles**, which stay in sight under the dossier and the commanders,
which scroll. The career's XP counts the achievements' rewards with the battles' XP. Profile
switching waits for running games and content operations to finish.

Along the window's foot stand **F1**'s key, a bar of lights that fills with what is under way
(a press opens the tray that lists it), whether the settings are saved, and “Total Annihilation
is © its respective owners.”, which gives way to the rest in a small window and stands on the
About page as well. While the keys or a gamepad work the launcher, it also says what the control
with the focus is for, and first why it is off when it is (the mouse keeps its hints under the
pointer); buttons that are off take the focus too.

## Profile page

Open **Profile** or press **Ctrl+5** (the commander menu's **View Profile** and
**Achievements** open it too, **Manage Profiles** at its commanders). Its head names the
commander and holds the parts of their record: **Overview**, **Medals**, **Campaign** and
**Battles**. **Change Commander** goes over to everyone who plays on this device and back; the
menu at the page's edge has **Edit Profile**, **Open Profile Folder** and **New Profile**. Under
the head stands the commander's plate, and under that a screen with what the part holds; beside
them, in a wide page, a second screen with what is chosen of it.

- **The plate:** the rank's insignia, a piece of metal that turns to the pointer, or the
  commander's own picture with the insignia in its corner; the rank, the allegiance, the day the
  profile was made and the motto (up to 60 characters, set in the profile editor); the way to the
  next rank as a row of lights; victories, battles, time played and medals; and up to five medals
  the commander wears. When another commander takes over, the insignia turns round to theirs.
- **Overview:** the latest battles, each on the land it was fought on, and under them the tables
  of the whole career: the battles finished, victories (with the share won), time played,
  achievements and career XP; the share of the XP from each source (kills, construction,
  captures, economy, time, results, achievements); the record by mode; the best battles (enemies
  destroyed, units built, the Commander's kills, the highest incomes and the largest army in one
  battle); favourite units by completed constructions and factions by eligible playing time.
  Beside them the land won on most, and the medals nearly earned. Numbers are grouped as the
  interface's language writes them.
- **Medals:** every achievement as the medal it is, by category; those not earned yet are being
  built, each as far as the commander has come. All of them, those earned, or those in progress
  are shown, and the search looks through them. Under the pointer, or once pressed, a medal
  stands beside the case: what it asks, its progress or the date it was earned, and the picture
  the game kept of that moment. **Wear This One** puts it on the plate, **Take It Off** takes it
  off again.
- **Campaign:** each campaign with the land of the mission to play next and a numbered light for
  every mission: lit once won, starred when won on Hard. Beside them stands the mission under the
  pointer, or the one chosen: the best of the victories in it (its difficulty, how long it took and
  when) and what it is about, in the words of its briefing. **Briefing** opens the chosen mission's
  in the game.
- **Battles:** every recorded battle with the land it was fought on, its mode, map, result,
  length and XP, to filter by victories and defeats and to search. The chosen one shows what was
  destroyed, built and lost in it and the medals earned in it; one whose replay is still in the
  profile's folder has **Watch** (the replays are found by the match their trailer names, the
  newest of a match's), which opens it as the Play page's Watch does, asking first when it was
  made with other mods. Only the rows in sight are laid out, however long the career.
- **Commanders:** everyone who plays on this device with their picture, rank and XP. **Switch
  To** makes the chosen one the active commander; **Edit Profile** changes the active one;
  **Delete** asks first, then moves the profile's folder (its settings, saves, replays, pictures,
  career and achievements) to the Recycle Bin. Deleting the active commander hands over to
  another first; the last commander cannot be deleted. These wait, as switching does, for a
  running game or a mod, map or skin operation to finish. A profile that cannot be read is
  listed too, with its folder and the Recycle Bin.

The service record is also available from the in-game profile menu.

## Maps library

Open **Maps** or press **Ctrl+3**. **Ctrl+F** focuses map search, **Escape** clears that
search while it has focus, and **F5** rescans installed sources. Visiting the page looks
through the sources again only if they changed (new or removed mods and map packs, mods
enabled or disabled, another game folder).

The library lists original, Reborn and installed mod maps, including maps supplied by
disabled sources, on a great screen of cards, or as a list. Each card shows a picture of the map's own terrain
(`ta_render::map_preview`, not TA's stored minimap): pictures are drawn on worker threads,
those on show first, and kept in `cache/pictures/maps/` beside the settings with the
terrain's size, keyed by the terrain file, its palette and how pictures are drawn. Search
by map name, description, world or source (every word must begin a word of them: "for" finds
Forest, "ore" does not; in Chinese and Japanese, anywhere); filter by availability,
players, size, world, source and favourites; order by name, players, size, when the profile
last played it, or source. A map's source is what it comes with, by name: the game's own maps
by where they come from (**Total Annihilation**, **Core Contingency**, **Battle Tactics**;
`ta_data::map::Origin`), an archive a player put in the game's folder by its file's name,
**TA Reborn**, or the mod or map pack (the SOURCE filter goes by these names). Maps of one name
from more than one source say their source first under their name (`Entry::namesake`). The
head has the choices looked through by most, a press each (all of them, TA Reborn's, the
campaigns', the favourites); the other filters, the order, and cards or a list are behind one
button that tells how many are set. The die, or **R**, chooses one of the maps shown at random.
The arrow keys move between cards, choosing each; Enter opens the details on a narrow page.

Whatever the search, filters and order, the library comes in sections, each under its heading
with how many it holds (`library::sections`; one section alone has none): **Your
Favourites** first, then **TA Reborn Maps** (TA Reborn's own maps, `assets/reborn/maps`:
made for its engine and fair to every start), then **More Maps** for battles, and the
campaigns' missions last, under **Campaign Missions**, each in the order chosen
(`Entry::group`). TA Reborn's maps are tagged **REBORN** on their cards (after the
name in the list) wherever no heading says so, and those made from Supreme Commander's
(docs/SUPCOM_MAPS.md) **SUPREME COMMANDER** (`Entry::ribbon`), with a note in their details. In the game, skirmish's and the lobby's map lists tag every map with its
origin (TA, CC, BT, REBORN, SUPCOM, MOD), show one origin or the expansions together, and order
by name, origin or players, the profile's favourites first under **Your Favourites**, the rest
under **More Maps** (or their origins') (`apps/ta_game/src/map_list.rs`; `MapEntry::favourite`,
read from the profile's `[maps] favourites`). The page opens
on the first of them all. A card's star, over its picture's corner (always on a favourite's,
under the pointer on the others'), marks a favourite at once; **F** marks or unmarks the chosen
map.

The selected map shows its land in relief on the war room's table, turning, with numbered start
positions (drag it to turn it by hand), its source and state, its exact size (in the menus' units of 512 pixels, from the terrain's header; 274 of the 275
sizes TA's maps type into their descriptions agree), players, world, wind, tides, gravity,
an acid sea or a lava world, and its description without the typed size.

- **Import Maps** accepts TA map archives and ZIP, 7z or RAR packages, one or several at once
  (each imported in turn). Map-only content is checked before installation, copied into an
  isolated workspace, and installed as a separate pack. Nested archives must be extracted
  individually. Packages containing gameplay modifications belong in Mods. Once in, the maps
  imported are named, and the first is chosen in the library (the filters that hid it
  cleared).
- **Activate / Deactivate** affects new battle choices for the current profile. Preferences
  identify both the map and its source, so a mod replacement and the original have
  separate settings. Campaigns, saved games and original files remain available.
- **Quick Battle** starts a battle on the selected available map: the commander on their
  allegiance's side against computer players allied on the other, as many as its **▾** asks
  (at most the map's starts less one) at the difficulty it asks, both kept in the profile's
  `[maps.quick_battle]`; everyone starts where a seed the launcher draws for that battle puts
  them (`--map <name> --side <ARM|CORE> --opponents <n> --difficulty <easy|normal|hard> --seed
  <n>`; `--map` alone is still the same duel every time, for captures). The **▾** puts its
  choices up in a panel of their own, standing on the button and as wide as the screen over it;
  **Surprise Me** there starts one on one of the favourites that can be played, chosen at random
  (any map for battles while there are none). **Set Up Skirmish** opens the game's skirmish
  page with the map chosen (`--skirmish-map <name> --skip-intro`). **Edit a Copy** opens it in
  the map editor; the editor saves a separate map mod. A map the player made in the editor (its
  mod in their mods folder, its `mod.toml` the editor's) offers **Edit Map** instead: the
  editor saves over it. **New Map** opens the editor for a new map. These use the launcher's
  selected profile and saved settings.
- A map that cannot be played offers what puts it right in **Quick Battle**'s place: **Turn
  On** its mod or map pack, **Offer in Battles** (hidden by this profile), **Open the
  Campaign** (a campaign's map: the game opens on its campaign's page, `--open-campaign
  <campaign>`), or **Show the Version Played** (overridden: the map of its name from the source
  the game loads).
- The star (on the card, in the details, or **F**) marks a favourite map for the current
  profile (whichever source supplies it): the favourites come first in the library.
  **Remove Map Pack** sends an imported map pack to the Recycle Bin after asking, and **Remove
  Map** one of the player's own maps.
  **Manage Source in Mods** opens Mods at the mod or pack a map comes from.
- An overridden map names the source whose version battles use (`Entry::replaced_by`) and
  what would play this one: that source turned off, or, where both are mods, this one loaded
  after it. **Show Source Files** opens the containing folder without modifying the original
  data.

Map visibility only filters new local battle choices and the host's chooser. The full
map catalogue remains authoritative for network setup, campaign, scenario and editor
metadata; another player's local visibility preferences cannot change random start slots.
An empty available-map list prevents starting a new battle until a map is activated.

## Progress and compatibility

The [achievement catalogue](ACHIEVEMENTS.md) has 134 achievements in six categories
(campaign, skirmish, multiplayer, battle, industry, service) and four tiers, a few of them
secret. Conditions come from eligible gameplay, with persistent unlock dates, the place in a
battle each was earned, a picture of the moment, and one-time notices in game. Achievements
of the previous list kept their identifiers and dates; those it dropped are removed, and
whatever earlier play met is earned from the service record when the profile is opened.

Existing XP, ranks and campaign completion are preserved. Details that old releases did
not record are not invented; detailed match history and mode-specific achievements begin
when this release observes eligible play. Imported saves establish a baseline, so another
player's historical actions do not become new rewards. Repeated checkpoints, loading old
saves, reconnecting and alternative endings do not duplicate career awards. Technical
runs, recorded replays and spectators are excluded by the existing career eligibility
rules; a battle with cheats in it gives back what it had earned and earns nothing more.
Multiplayer achievements require a connected human opponent.

Career ledgers migrate from versions 1 to 3 to version 4 on write (event tallies, battle
records, maps and worlds won on, unlock details; battles voided for cheats, and what each
battle gave beyond the totals). Older executables reject the new ledger
instead of silently discarding achievements and detailed history. This is a
local profile format change; simulation, save/replay and network formats are unchanged.
