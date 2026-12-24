# Supreme Commander menus

TA Reborn can dress its menus in **Supreme Commander: Forged Alliance**'s look: its interface's
colours, its menus' pictures, its panels' border art, its interface sounds and its menu music.
Like the maps ([SUPCOM_MAPS.md](SUPCOM_MAPS.md)), the factions ([SUPCOM_UNITS.md](SUPCOM_UNITS.md))
and the music ([SUPCOM_MUSIC.md](SUPCOM_MUSIC.md)), the look is made on the player's computer from
their own copy of the game (GOG's or Steam's), into a mod in their mods folder. Nothing of Supreme
Commander's is shipped with TA Reborn or kept in this repository. The menus keep their layouts and
their widgets' shapes: only how they are coloured, framed, backed and heard changes.

- **Players:**
  - **Making it.** The Supreme Commander dialog (SUPREME COMMANDER… on the launcher's Maps or Mods
    page) has a MENUS tab. It finds the game as the other tabs do and shows what the copy has of
    the look: its colours, its pictures, its panel art, how many interface sounds, and its menu
    music. IMPORT MENUS makes the mod **Supreme Commander menus** (`supcom-menus`), turned on once
    made, with MENU THEME set to show it (on GOG's Gold Edition, 11 pictures, the panel art, 11
    sounds and the 81-second menu theme: about 19 MB, in a fraction of a second). STOP installs
    nothing. As with the other imports, the mod is made whole each time, replaces the one
    installed only once made, and is marked UPDATE on the Mods page when an older converter made
    it.
  - **Choosing it.** In the game, Options, INTERFACE: MENU THEME, TA REBORN (the default) or FORGED
    ALLIANCE. It follows the mod: turned on (on the launcher's Mods page, or by an import), MENU
    THEME goes to FORGED ALLIANCE; turned off (or removed), back to TA REBORN. In between, the
    player's choice stands (`supcom::Followed`, `supcom_menus::follow`; another commander's
    settings are taken up as they were left). Without the mod installed and on, the row is greyed,
    with a note on where the look comes from. With FORGED ALLIANCE:
    - the menus' colours are Forged Alliance's: its pale cyan lettering, its teal labels, its
      slate panels (see Colours below);
    - its pictures show behind the menus one after another, each for about 24 seconds, growing
      slowly (still with reduced motion), darker at the left where the menu stands, in place of
      the MENU BACKDROP (which is greyed meanwhile);
    - the panels and strips are framed in its panel border art in place of TA Reborn's pipes;
    - its interface sounds play for the menus' clicks: its big buttons', small buttons', tabs',
      the way back, errors;
    - its menu theme comes first in the menus' music, before the soundtrack's own for them
      (SOUNDTRACK's; not twice where Forged Alliance's menu theme is among them, the same music
      from the music's mod: `audio::with_theme_music`); the jukebox names it Menu theme;
    - behind its pictures the menus' film waits, silent: nothing of it is drawn, simulated or
      heard while they cover the window;
    - a list over a panel fades at its ends into the panel art's middle colour (`PanelArt::middle`),
      not into TA Reborn's plate.
    The battle takes the look too, with the modern HUD (`menu_theme::battle_in_look`): its HUD,
    its battle menu, Options, pages and dialogs and its result page are drawn in the theme's
    colours (the grade, over the whole frame's interface) and their panels framed in its art, its
    interface sounds playing for their clicks. A
    mod's own interface theme gives way meanwhile (its colours would be graded from TA Reborn's).
    The classic interface stays TA's own, as it is meant to. The loading screens take the look
    too (`menu_theme::loading_look`, `LoadingHost::set_look`): the theme's colours, and behind the
    bay, darkened, the picture the menus showed (at the game's start, one of its pictures; not a
    benchmark's), carried on by the curtain as it lifts. A unit on show in the units' viewer, and
    the credits' film, show over the battlefield as they do.
- **Developers:** `cargo build --release -p ta_tools`, then `target/release/ta-tools supcom-menus
  <out> [--game <folder>]` makes the mod into `<out>` (mount it as a mod) and prints the palette
  it made of the game's colours. The launcher's dialog for captures: `--page mods --show
  supcom-menus` (`supcom-menus:all` imports it once listed). In the game, with the mod mounted
  and `[gameplay] menu_theme = "ForgedAlliance"` in a scratch profile's settings.

The code:
- `crates/ta_supcom/src/menus.rs`: what the copy has, the palette made of its colours, the mod.
- `apps/ta_launcher/src/supcom_menus.rs` and `pages/supcom.rs`: the tab.
- `apps/ta_game/src/menu_theme.rs`: the theme read, the colours' grade, the pictures.
- `crates/ta_ui/src/panel.rs`: the panel art (`PanelArt`, `set_art`).
- `apps/ta_game/src/audio.rs`: the interface sounds and the menus' music.

## What the game holds

`ta_supcom::menus` reads, from the copy's archives (`gamedata/*.scd`) and its `sounds` folder:

| What | Where | Used as |
|---|---|---|
| The colours | `lua/skins/skins.lua`, the `default` skin's `...Color` fields (`AARRGGBB`) | the palette (below) |
| The pictures | `textures/ui/common/menus02/background*_bmp.dds` (five of space, five paintings, the Colossus), `scx_menu/campaign-select/bg.dds` (the factions' hall) | behind the menus, one after another |
| The panel art | `textures/ui/common/scx_menu/panel-brd/panel_brd_*.dds`, nine pieces | round the panels and strips |
| The sounds | `sounds/Interface.xwb` and `.xsb`: the cues of the menus' clicks (PCM, 32 kHz) | TA Reborn's interface events |
| The menu music | `sounds/Music.xwb` and `.xsb`: `Main_Menu` | the menus' playlist |

The skin's other factions (`uef`, `aeon`, `cybran`, `seraphim`) colour Forged Alliance's own
in-battle screens; the menus take the `default` skin's. Forged Alliance's main menu itself plays a
movie (`movies/main_menu.sfd`), which TA Reborn does not decode: the pictures stand in for it.

## Colours

The skin's colours become TA Reborn's palette as a mod's interface theme's do
(`ta_ui::theme::Palette::themed`, which makes the shades from the few given):

| Palette key | From the skin |
|---|---|
| `text`, `button_text` | `fontColor` (a pale cyan) |
| `text_bright` | `fontOverColor` (white) |
| `dim` | `bodyColor` (a teal) |
| `accent` | half way between `highlightColor` and `fontColor` |
| `panel` | `panelColor` at `transparentPanelColor`'s alpha over black (a dark slate) |
| `line` | `disabledColor` |
| `good` | `dialogButtonColor` (a green) |
| `info` | `tooltipBorderColor`, else `highlightColor` |

In the game the menus are not drawn anew in these colours: what TA Reborn draws them in is moved
onto them after the frame is laid out (`menu_theme::Grade`, on the frame's meshes drawn in egui's
own texture: shapes and text). TA Reborn's palette and the colours of its steel and of the
letters stamped on it (re-hued at their own lightness) are the anchors; any other colour moves as
the anchors nearest it do, weighted by the inverse square of the distance and less the further it is
from the nearest (none past 110 a channel). Its green lights go into the theme's accent by a rule
of their own (`Grade::lit`), and what is green because all is well there (a health bar) into the
theme's green (`Grade::says_well`). The players' colours are kept exactly, as are black
and white; pictures, map previews and portraits, drawn in textures of their own, are untouched.

## The mod

- **`mod.toml`:** id `supcom-menus`, name "Supreme Commander menus", `version` the converter's
  (`menus::VERSION`, 3: version 1's, as the launcher installed it, lacked its `menus/` folder; 2
  showed the colossus's picture too, letterboxed in black bars of its own and painting_1 again),
  `requires_reborn`, a description, the tags `interface`, `theme` and `supreme commander`.
- **`menus/supcom/pictures/<name>.dds`:** the pictures as the game has them (`space_1`…`space_5`,
  `painting_1`…`painting_5`, `factions`; not the colossus, letterboxed in black bars of its own).
- **`menus/supcom/panel/<place>.dds`:** the panel art's nine pieces, named for their places.
- **`sounds/supcom-menus/<cue>.wav`:** each sound once, as WAV.
- **`music/supcom-menus/menu.flac`:** the menu music, lossless.
- **`media/banner.png`:** the picture the launcher's Mods library shows the mod by (its manifest's
  `[media] banner`; `banner::menus`): the game's logo and a panel of its menus holding one of its
  paintings, over the space its menus show (docs/SUPCOM_MAPS.md, "Banners").
- **`menus/supcom/theme.toml`:** what each is for, as the game reads it: `pictures`, `music`,
  `[colours]` (the palette's keys), `[panel]` (the nine places) and `[sounds]` (TA's interface
  events: `BIGBUTTON`, `SMLBUTTON`, `SMALLBUTTON`, `PREVIOUS`, `MORE`, `SKIRMISH`, `MULTI`,
  `OPTIONS`, `EXIT`, `MessageArrived`, `ENDGAMESCORE`, `SLIDER`, `PANEL`, `SKIRMISHCHEAT`,
  `ENDGAMESTATBAR`, each a sound's file).

The panel art's top pieces carry a title bar of Forged Alliance's own; the panels lay their titles
out otherwise, so the frame takes the bottom corners and edge, turned upside down, for its top
too. The mod gives battles no data: online, the other players need not have it.

## Tests

- **`ta_supcom`:** `menus::tests`: the skin's colours read and the palette made of them, what a
  copy has listed, the mod made (its theme, its WAVs, each cue once) and stopped, a wave as WAV;
  on a copy written in the tests.
- **`ta_game`:** `menu_theme::tests`: a theme's list read; the grade (TA Reborn's colours onto the
  theme's exactly, the players' colours kept, a colour between two moved between theirs, a far
  colour kept, alpha kept); a picture that does not read passed over, not decoded again; a theme
  none of whose pictures reads showing none (the battlefield behind the menus again).
- **`ta_launcher`:** `supcom_menus::tests` (the words, the outcome told, a picture made small, MENU
  THEME following the mod, a copy without its theme made again) and
  `pages::supcom::tests::the_menus_tab_shows_the_look_and_imports_it_whole`; the dialog's tests over
  all four tabs; `app::tests::an_import_is_turned_on_and_played_or_shown` (an import, the Mods
  page's switches) and `app::tests::another_commanders_look_and_music_stay_theirs`.
