# Supreme Commander menus

TA Reborn can wear **Supreme Commander: Forged Alliance**'s look, in its menus and in its battles:
the film behind the game's main menu, its menus' pictures, its typeface, its panels and buttons in
the light of each of its factions, its interface's colours, its interface sounds and its menu music.
Like the maps ([SUPCOM_MAPS.md](SUPCOM_MAPS.md)), the factions ([SUPCOM_UNITS.md](SUPCOM_UNITS.md))
and the music ([SUPCOM_MUSIC.md](SUPCOM_MUSIC.md)), the look is made on the player's computer from
their own copy of the game (GOG's or Steam's), into a mod in their mods folder. Nothing of Supreme
Commander's is shipped with TA Reborn or kept in this repository. The pages keep their layouts, and
the logo stays TA Reborn's: what changes is what they are built of, lettered in, coloured, backed
and heard.

- **Players:**
  - **Making it.** The Supreme Commander dialog (SUPREME COMMANDER… on the launcher's Maps or Mods
    page) has a MENUS tab, and its wizard a part. The tab finds the game as the other tabs do and
    shows the look: the main menu's film, played from the player's copy, and the light each side
    will have. IMPORT MENUS makes the mod **Supreme Commander menus** (`supcom-menus`), turned on
    once made, with MENU THEME set to show it (on GOG's Gold Edition 64 MB, two thirds of it the
    film, in about a second). STOP installs nothing. As with the other imports, the mod is made whole
    each time, replaces the one installed only once made, and is marked UPDATE on the Mods page when
    an older converter made it; an older one goes on working as it did.
  - **Choosing it.** In the game, Options, INTERFACE: MENU THEME, TA REBORN (the default) or FORGED
    ALLIANCE. It follows the mod: turned on (on the launcher's Mods page, or by an import), MENU
    THEME goes to FORGED ALLIANCE; turned off (or removed), back to TA REBORN. In between, the
    player's choice stands (`supcom::Followed`, `supcom_menus::follow`; another commander's
    settings are taken up as they were left). Without the mod installed and on, the row is greyed,
    with a note on where the look comes from. With FORGED ALLIANCE:
    - **What stands behind the menus.** The title page has the film of the game's own main menu, a
      command centre whose screens change, over and over. The other pages have its menus' pictures
      one after another, each for about 24 seconds, growing slowly; the last of them, the factions'
      hall, is a film as well. They are darkened at the top and the foot, where the names and the
      title's buttons stand, and stand in place of the MENU BACKDROP (greyed meanwhile), whose film
      waits behind them, silent: nothing of it is drawn, simulated or heard. With reduced motion the
      pictures stand still and no film plays, with reduced flashes no film either: the title then
      stands before the pictures.
    - **Frames, plates and buttons** are built of a steelwork of the theme's own (below): lines of
      light with the clamps of the game's own borders at their corners, panes of dark glass, buttons
      that light up under the pointer, their letters dark on them.
    - **Letters.** Titles, names and buttons are set in the game's typeface, their capitals as high
      as TA Reborn's; labels, values and running text stay in TA Reborn's own. So does everything in
      a language that typeface has not the letters of: Turkish, Russian, Ukrainian, Chinese,
      Japanese and Korean (`ta_ui::i18n::letters`, `ta_data::font::has_letters`).
    - **Colours**: its pale cyan lettering, its teal labels, its slates (see Colours below).
    - **Sounds.** Its interface sounds play for the menus' clicks: its big buttons', small buttons',
      tabs', the way back, errors. Its menu theme comes first in the menus' music, before the
      soundtrack's own for them (SOUNDTRACK's; not twice where Forged Alliance's menu theme is among
      them, the same music from the music's mod: `audio::with_theme_music`); the jukebox names it
      Menu theme.
    - **Battles** wear the look too, with the modern HUD (`menu_theme::battle_in_look`): the HUD, the
      battle menu, Options, pages, dialogs and the result page, in the light of the player's side.
      ARM's and the UEF's is the menus' own pale cyan, CORE's and the Cybran's red, the Aeon's green,
      the Seraphim's gold, each with its own steelwork and colours (a theme's skins). The wall that
      comes down over a battle decided is that faction's glass, the light behind the game's own
      results in it. The companion screen is dressed as the battle is, but for pictures, which are
      the textures of the battle's own window (`Dress::abroad`). The classic interface stays TA's
      own, as it is meant to; a mod's own interface theme gives way meanwhile (its colours would be
      graded from TA Reborn's).
    - **Loading screens.** The game starts under the title's film, TA Reborn's logo made in its air,
      and goes on to the title page with the film playing on; so it comes back to the menus after a
      battle (`menu_theme::film_to_start_under`, `Look::go_on_with`). A battle's map stands on the
      table in the light of the player's side (`menu_theme::loading_look`). Where no film plays, and
      for staged scenes, the loading bay is shown in the theme, one of its pictures behind it (not a
      benchmark's: that always looks the same).
    A unit on show in the units' viewer, and the credits' film, show over the battlefield as they do.
- **Developers:** `cargo build --release -p ta_tools`, then `target/release/ta-tools supcom-menus
  <out> [--game <folder>]` makes the mod into `<out>` (mount it as a mod) and prints the palette
  it made of the game's colours. The launcher's dialog for captures: `--page mods --show
  supcom-menus` (`supcom-menus:all` imports it once listed). In the game, with the mod mounted
  and `[gameplay] menu_theme = "ForgedAlliance"` in a scratch profile's settings; `TA_STEEL=<folder>`
  builds it of the steelwork in that folder (`steel.png`, `steel.txt`) instead of the mod's, to try
  one while it is drawn.

The code:
- `crates/ta_supcom/src/menus.rs`: what the copy has, the palette made of its colours, the mod;
  `menus/steelwork.rs`: the factions' steelwork.
- `apps/ta_launcher/src/supcom_menus.rs` and `pages/supcom.rs`: the tab.
- `apps/ta_game/src/menu_theme.rs`: the theme read and worn (`Look`, `Suit`, `Dress`), the colours'
  grade, the pictures.
- `crates/ta_ui/src/steel.rs`: a make of the steelwork (`Make`, `set_make`), `hall.rs` and
  `loading.rs`: what is hung on its glass; `theme.rs`: a theme's letters (`set_letters`); `film.rs`:
  a film in the interface; `panel.rs`: the panel art of an older import (`PanelArt`, `set_art`).
- `crates/ta_video/src/mpeg1.rs`: the films' decoder ([FORMATS.md](FORMATS.md)).
- `apps/ta_game/src/loading/world.rs`: the loading screen before a film, or the world from orbit.
- `apps/ta_game/src/audio.rs`: the interface sounds and the menus' music.

## What the game holds

`ta_supcom::menus` reads, from the copy's archives (`gamedata/*.scd`) and its `sounds` folder:

| What | Where | Used as |
|---|---|---|
| The main menu's film | `movies/main_menu.sfd` (MPEG-1, 1824×1024, 30 pictures a second, 78 seconds) | behind the title page |
| The pictures | `textures/ui/common/menus02/background*_bmp.dds` (five of space, five paintings, the Colossus), `scx_menu/campaign-select/bg.dds` (the factions' hall), `movies/menu_background.sfd` (that hall as a film) | behind the other menus, one after another |
| The typeface | `fonts/zeroes_3.ttf`, as the menus' styles name it | titles, names and buttons |
| The battle's borders | `textures/ui/<faction>/game/options-panel/options_brd_*.dds` | the clamps at the corners of each faction's steelwork |
| The results' pictures | `textures/ui/common/dialogs/score-<faction>/background_bmp.dds` | the light in the wall over a battle decided |
| The colours | `lua/skins/skins.lua`, the `default` skin's `...Color` fields (`AARRGGBB`) | the palette (below) |
| The panel art | `textures/ui/common/scx_menu/panel-brd/panel_brd_*.dds`, nine pieces | round the panels and strips, for a TA Reborn from before the steelwork |
| The sounds | `sounds/Interface.xwb` and `.xsb`: the cues of the menus' clicks (PCM, 32 kHz) | TA Reborn's interface events |
| The menu music | `sounds/Music.xwb` and `.xsb`: `Main_Menu` | the menus' playlist |

What of this a copy does not have there is none of in the mod, and the game does without it: the
pictures stand behind the title page too, TA Reborn's own letters or steelwork are used.

## Colours

The skin's colours become TA Reborn's palette as a mod's interface theme's do
(`ta_ui::theme::Palette::themed`, which makes the shades from the few given):

| Palette key | From the skin |
|---|---|
| `text` | `fontColor` (a pale cyan) |
| `button_text`, `accent_bright` | `fontColor`, 30 and 62 hundredths of the way to white |
| `text_bright` | `fontOverColor` (white) |
| `dim` | `bodyColor` (a teal) |
| `accent` | half way between `highlightColor` and `fontColor` |
| `panel`, `inset` | `panelColor` (a slate), 35 and 14 hundredths of it over black |
| `line` | `disabledColor`, 80 hundredths of it over black |
| `good` | `dialogButtonColor` (a green) |
| `info` | `tooltipBorderColor`, else `highlightColor` |

The other factions' colours, which a battle wears by its player's side (`menus::SKINS`), are TA
Reborn's, by eye: each faction's light, to be read on its dark glass. (The skins `uef`, `aeon`,
`cybran` and `seraphim` of the game's own list colour its battles' screens.)

In the game the menus are not drawn anew in these colours: what TA Reborn draws them in is moved
onto them after the frame is laid out (`menu_theme::Grade`, on the frame's meshes drawn in egui's
own texture, shapes and text, on the steelwork's, and on the orders' icons). TA Reborn's palette and
the colours of its steel and of the letters stamped on it (re-hued at their own lightness) are the
anchors; any other colour moves as the anchors nearest it do, weighted by the inverse square of the
distance and less the further it is from the nearest (none past 110 a channel). Rules of their own go
before that: its green lights into the theme's accent (`Grade::lit`), what is green because all is
well there (a health bar) into the theme's green (`Grade::says_well`), and the shades of the stores'
bars and names along the theme's own (`Grade::stores`). The players' colours are kept exactly, as are
black and white; pictures, map previews and portraits, drawn in textures of their own, are untouched,
and so are the faces a make of the steelwork has in colours of its own.

## The steelwork

Everything TA Reborn's pages and its HUD are built of (frames, plates, buttons, rings, dividers) is
put up from one picture of 25 parts, `crates/ta_ui/steel`. A theme may bring a **make** of its own: a
picture of the same parts (a PNG, up to 8192 pixels a side) and a table of where each is and how
they are hung, `<name>.png` and `<name>.txt`. While it is worn every page is built of it, laid out as
it was. The import makes one for each faction (`menus::steelwork::sheet`): the lines, the glow round
them and the edges of the glass drawn by rule from each texel's distance to a shape, the clamps at a
frame's corners lifted off the game's own borders and enlarged. The table (lines beginning with `#`
and names it does not know are passed over; lengths in points, colours `#rgb`, `#rrggbb` or
`#rrggbbaa`):

| Line | What it says |
|---|---|
| `scale <n>` | The picture's pixels a point (4). |
| `<part> <x> <y> <width> <height> <across> <down>` | A part's cell in the picture, and its anchor in the cell: the place TA Reborn's own has it (`crates/ta_ui/steel/steel.txt`). All 25 are needed: `bar_h bar_v bolt button collar_h collar_v corner_bl corner_br corner_tl corner_tr grip_h grip_v keeper node order pipe_h pipe_v ring_d ring_l ring_r rod_h sleeve_h sleeve_v slim socket`. |
| `shade <n>` | How strong the shade is that its frames throw on what they frame: 1 for steel lit from above, 0 for what is itself a light. |
| `corner <n>`, `round <n>` | How far the glass in a frame is cut off at its corners, straight or round. |
| `pane <top> <foot>` | The glass in a frame, in place of the page's own. |
| `plate <top> <foot>` | The face of a plate, whose picture is then its edges alone. |
| `glass <ends> <rails>`, `cut <n>` | How far in from a button's ends and rails its glass begins, and how far that is cut off at its corners. |
| `rail <n>` | How far along a button its rail is the same all along: from there on more of it goes into a wider one. |
| `keepers <n>`, `turned` | The least height of a button with a keeper at each end; the right one is the left one turned round. |
| `wall <top> <foot> <lines> <apart>` | A wall of glass in place of the riveted one: its colours at a screen's top and foot, the lines ruled on it and how far apart they are (4 to 640). |
| `rest`, `hot`, `down`, `chosen`, `field`, `danger`, each `<middle> <edges>` | The light behind a button's glass: at rest, under the pointer, pressed, the main action's and what is chosen, a field's, and under the pointer on what cannot be undone. All six, or none: TA Reborn's in the theme's colours. |

A make that lacks a part, or does not read, is not worn (the log says why): the theme's colours are
then on TA Reborn's own steelwork.

## The mod

- **`mod.toml`:** id `supcom-menus`, name "Supreme Commander menus", `version` the converter's
  (`menus::VERSION`, 4: version 1's, as the launcher installed it, lacked its `menus/` folder; 2
  showed the colossus's picture too, letterboxed in black bars of its own and painting_1 again; 3
  had the pictures, the colours and the panel art alone), `requires_reborn`, a description, the tags
  `interface`, `theme` and `supreme commander`.
- **`menus/supcom/film.m1v`:** the main menu's film: its video as it is coded, out of its container.
- **`menus/supcom/pictures/<name>.dds`:** the pictures as the game has them (`space_1`…`space_5`,
  `painting_1`…`painting_5`; not the colossus, letterboxed in black bars of its own), and
  `factions.m1v`, the factions' hall as a film (`factions.dds`, the still of it, from a copy without
  the film).
- **`menus/supcom/letters.ttf`:** the typeface.
- **`menus/supcom/steel/<faction>.png`, `.txt`:** each faction's steelwork (`uef`, `cybran`, `aeon`,
  `seraphim`).
- **`menus/supcom/results/<faction>.dds`:** the light in the wall over a battle decided (the
  Seraphim's, whom the game has none for, the Aeon's in gold).
- **`menus/supcom/panel/<place>.dds`:** the panel art's nine pieces, named for their places.
- **`sounds/supcom-menus/<cue>.wav`:** each sound once, as WAV.
- **`music/supcom-menus/menu.flac`:** the menu music, lossless.
- **`media/banner.png`:** the picture the launcher's Mods library shows the mod by (its manifest's
  `[media] banner`; `banner::menus`): the game's logo and a panel of its menus holding one of its
  paintings, over the space its menus show (docs/SUPCOM_MAPS.md, "Banners").
- **`menus/supcom/theme.toml`:** what each is for, as the game reads it: `film`, `pictures`, `music`,
  `font`, `steel` (a make's two files, without their `.png` and `.txt`) and `result`, `[colours]` (the
  palette's keys), `[panel]` (the nine places), `[sounds]` (TA's interface events: `BIGBUTTON`,
  `SMLBUTTON`, `SMALLBUTTON`, `PREVIOUS`, `MORE`, `SKIRMISH`, `MULTI`, `OPTIONS`, `EXIT`,
  `MessageArrived`, `ENDGAMESCORE`, `SLIDER`, `PANEL`, `SKIRMISHCHEAT`, `ENDGAMESTATBAR`, each a
  sound's file), and a `[[skin]]` for each of the other factions: its `sides` (as `sidedata.tdf` names
  them), `steel`, `result` and `[skin.colours]`; what it leaves out is as the theme has it.

The panel art frames the panels where a theme has no steelwork (an older import). Its top pieces carry
a title bar of Forged Alliance's own; the panels lay their titles out otherwise, so the frame takes the
bottom corners and edge, turned upside down, for its top too. The mod gives battles no data: online, the
other players need not have it.

## Tests

- **`ta_supcom`**, on a copy written in the tests:
  - `menus::tests`: the skin's colours read and the palette made of them, what a copy has listed,
    the mod made (its theme, its film, letters and steelwork, the light behind its results, its WAVs,
    each cue once) and stopped, what does not read left out, words that read on every glass of
    every faction, a wave as WAV.
  - `menus::steelwork::tests`: every faction's sheet one the interface reads, no part over another,
    the same twice; the distances the parts are drawn by, a clamp lifted off its glass and enlarged,
    a beam its faction's light.
  - From the player's copy: `cargo test --release -p ta_supcom --test installed
    the_steelwork_of_the_installed_copy -- --ignored --nocapture` makes the four sheets
    (`TA_STEEL_OUT=<dir>`: written there, a folder each, for `TA_STEEL`).
- **`ta_video`:** `mpeg1::tests`: a small film of our own (`tests/data/disc.m1v`) read as it was
  drawn, out of its packs too, a broken one ending where it breaks.
- **`ta_ui`:**
  - `film::tests`: a film at its own pace and over again, at rest, in another window's hands, broken.
  - `steel::tests`: a make's table read, what it lacks said, sheets of its own, its glass in its own
    colours, hung as its table says, its wall; `metal::tests`, `hall::tests` and `theme::tests` the
    titles of light, the buttons, the wall in the hall's place and the letters; `tests/i18n.rs` the
    letters in the languages they can write, and the interface's in those they cannot.
- **`ta_game`:**
  - `menu_theme::tests`: a theme's list read, its skins by the player's side, all it is dressed in put
    on and taken off again, its pictures staying in their window; the grade (TA Reborn's colours onto the theme's exactly, the players'
    colours kept, a colour between two moved between theirs, a far colour kept, alpha kept, a make's
    own colours and other pictures left as they are, METAL's and ENERGY's shades); the film behind the
    title page, the one the game started under going on; a picture that does not read passed over, not
    decoded again; a theme none of whose pictures reads showing none (the battlefield behind the menus
    again).
  - The film in the place of the world from orbit (`loading::world::tests`), the great word of a
    result in light (`result::show::tests`), the table in its page's light (`sand_table::tests`).
- **`ta_launcher`:** `supcom_menus::tests` (the words, the outcome told, a picture made small, MENU
  THEME following the mod, a copy without its theme made again) and
  `pages::supcom::tests::the_menus_tab_shows_the_look_and_imports_it_whole`; the dialog's tests over
  all four tabs; `app::tests::an_import_is_turned_on_and_played_or_shown` (an import, the Mods
  page's switches) and `app::tests::another_commanders_look_and_music_stay_theirs`.
