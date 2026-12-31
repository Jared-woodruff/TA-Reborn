# Trailers, shorts and videos

How to film TA Reborn and cut it into something people watch to the end. Written down from the trailers made so far, mistakes
included. The look of titles and captions is in the [guide](README.md), the words in [VOICE.md](VOICE.md).

## Before anything else

- **Pictures** of the game being played are fine: it is what TA Reborn looks like on your computer, with your own copy of Total
  Annihilation. No movies of the original's, none of its box art, no other game's footage.
- **Sounds**: Total Annihilation's own effects, as the game plays them from your copy. Not its music, nor Supreme
  Commander's. No made-up stand-ins either: a synthesized boom is heard at once.
- **Music** only with its maker's yes. The songs of our own trailers and credits are Hadal Static's: ask before using them.
- **What it says** must be true of the version people can download the day it comes out. Show nothing that is not in it.
- **It ends** with where to get it and what it needs: the [end card](#titles-and-captions) has both lines.
- A film that is to last names no version. A film about a version says which.

## Getting the footage

### By playing

The game has cameras of its own; nothing needs to be installed.

- **A replay as a film** (on Windows). Every battle is recorded. Open one under REPLAYS: EXPORT VIDEO makes an MP4 of the whole battle, a
  stretch of it or its big moments, up to 4K and with its sound, by a camera that goes where the fighting is. EXPORT CLIP cuts its best
  30 or 60 seconds, wide or upright.
- **The cast** (CAST in a replay, on any system) shows it as a broadcast, with both sides' names and armies, for a recorder of your own.
- **Photo mode** (F11, or the pause menu): a free camera, lenses, looks, the time of day, with the battle frozen, in slow motion or going
  on, and photos up to 4K. H hides its panel too: then a recorder gets the battle with nothing over it.

### Staged scenes

For a trailer you want the same shot ten times, a little better each time. A **scene** is a text file: which units stand where, what
they do and when, the light, the blasts on cue, and where the camera goes. The game plays it by itself, and
[`tools/film/film.py`](../tools/film/film.py) films it, every picture drawn in full however slow the computer (it needs Python 3.11 and
ffmpeg; the rest stands at its top):

```
python tools/film/film.py tools/film/example.toml --seconds 11 --sheet
```

makes `example.mp4` with its sound, and `example-sheet.jpg`, a dozen of its pictures side by side. Copy
[`example.toml`](../tools/film/example.toml) and change it. Everything a scene can say is at the top of
[`stage.rs`](../apps/ta_game/src/stage.rs). Useful besides:

| | |
| --- | --- |
| `--from 3 --seconds 5` | that stretch of the scene |
| `--slow 2` | half speed, the sounds in step at their own pace; `--fast 8` a time-lapse |
| `--still --size 3840x2160` | one picture, for a thumbnail |
| `--size 1080x1920` | upright. The camera's `fov` is its height, so an upright shot wants a camera of its own |
| `--over 1.5` | drawn larger and scaled down: finer edges on far-off units |
| `--set TA_TIME=6.3`, `--set TA_RAIN=1` | the light and the weather tried without touching the scene |
| `-- --map "Coast To Coast" --demo battle` | no scene, but anything else the game can show |

**Scenes to start from**, each a shot that works:

| Scene | What it shows |
| --- | --- |
| [`backdrop/highland_crossing.toml`](../apps/ta_game/backdrop/highland_crossing.toml) | first light, a column wading a river towards the camera |
| [`backdrop/sapphire_raid.toml`](../apps/ta_game/backdrop/sapphire_raid.toml) | eight bombers in low out of the sunset over a base |
| [`backdrop/sapphire_broadside.toml`](../apps/ta_game/backdrop/sapphire_broadside.toml) | two battle lines at sea by moonlight |
| [`backdrop/cinder_siege.toml`](../apps/ta_game/backdrop/cinder_siege.toml) | an assault on towers across a river of lava, by night |
| [`backdrop/cinder_titan.toml`](../apps/ta_game/backdrop/cinder_titan.toml) | a Krogoth walking into the lens |
| [`backdrop/highland_base.toml`](../apps/ta_game/backdrop/highland_base.toml) | a base being built in low gold light |
| [`benchmark/war.toml`](../apps/ta_game/benchmark/war.toml) | a war that grows from 1,250 units to 20,000 |

(The credits' acts in [`credits/`](../apps/ta_game/credits) are scenes as well, with their cameras cut to a song: for reading, since only the
credits play those.)

### The launcher

`ta-launcher --film script.toml` films the launcher itself, a pointer moving by a script; the format is at the top of
[`film.rs`](../apps/ta_launcher/src/film.rs).

## A shot that works

- **One thing happens in it**, and it is happening already when the shot begins. Four to six seconds; two in a quick run; ten for the one
  the film is about.
- **Low light.** The best hours are 6.2 to 7 and 17.4 to 18.5 (`time` in a scene). Noon is flat. By night every shot fired
  lights the ground: use it for battles, not for armies standing about.
- **Low camera, long lens.** 7 to 30 pixels over the ground with a `fov` of 28 to 46 makes a tank as large as it is: every scene above
  is filmed so. Climb to 150 and more to show how many there are. In the thick of a great army stay at 45 to 110: lower down, the
  nearest tank is all there is to see.
- **Something near, something far.** A tree, a wreck or a wing at the edge of the picture, the battle in the middle, a skyline behind.
- **The camera goes slower than you think**, along with the units or towards them. A Stumpy covers 51 pixels a second at the most
  (`MaxVelocity` 1.7, thirty times a second), and stops to fight; a camera that outruns it looks at empty grass.
- **Sides to be told apart.** The Arm blue and coming from the left, the Core red and from the right, for the whole film.
- **Room for the words**, if there will be any: a quiet stretch of sky or ground on the side they come.

## Cutting it together

- **Begin with the game**, not with a logo. The first three seconds decide, and a site shows the very first picture as the poster: make
  that one good by itself.
- **Cut on the music's bars.** Find the song's hits first, lay the great moments on them (the blast, the title, the one long shot after
  the quiet part), and fill in between: a shot a bar in the fast parts, one every two or four in the others.
- **Quiet before loud.** The largest moment needs two or three seconds of nearly nothing before it.
- **Order**: the war at its best, then what it is in one line; the world, the armies, what the player does; what is new; a last
  climb; the logo and the end card. Sixty to ninety seconds. A short has one idea and 15 to 28.
- **Join like with like**: from a barrel's flash to a blast, from a turn to the right to one to the right. A hard cut is right nine times
  in ten; a cross-fade says that time has gone by.
- **Loudness** −14 LUFS over the whole, no peak over −1 dBTP. The battle's sounds lie under the music and lift it by 1 to 2 dB, but for the
  few hits that are meant to be heard.

## Titles and captions

[`video/`](video) has them as pages that [`render.py`](video/render.py) turns into pictures or films with your words, their ground
transparent:

```
python design/video/render.py lower-third --title "Kestrel" --words "Commander, Arm" --film 4 --out kestrel.webm
python design/video/render.py thumbnail --picture my-battle.png --title "One base left" --words "" --out thumbnail.png
```

| Template | For |
| --- | --- |
| `lower-third` | who is speaking, what is seen |
| `caption` | a sentence under the picture |
| `chapter` | what comes next |
| `versus` | who plays whom, along the top of a cast |
| `frame` | steel round the picture, at any size |
| `upright` | a phone's 1080 × 1920 with a window for a wide film |
| `thumbnail` | 1280 × 720, a picture and five words |
| `end-card` | where to get it, what it needs, two places for the films to see next |

[`video/ready/`](video/ready) has the same without words, for an editor that sets its own, and the logo being built.

- A caption is up as long as it takes to read twice, and never less than two seconds. At most seven words; one caption a shot.
- In a battle with its interface the captions go to the top left: the minimap is at the top right, the orders at the foot. Over a page
  of the menus they go to the foot.
- Leave 5 % at the sides, 7 % at the top and 13 % at the foot of a wide picture, where a player has its title and its bar. Of an upright
  one the apps cover the top 13 %, the lowest quarter and 14 % at the right. (These are the figures the game's own clips keep to.)

| For | Size | |
| --- | --- | --- |
| YouTube, the README | 1920 × 1080 or larger, 60 pictures a second | thumbnail 1280 × 720 |
| Shorts, Reels, TikTok | 1080 × 1920, 60 | nothing that matters in the lowest quarter |
| X, Reddit, Discord | 1920 × 1080; under 10 MB for Discord | [`social/link-1200x630.jpg`](social/link-1200x630.jpg) for a link |
| A channel's head | 2560 × 1440, what matters in the middle 1546 × 423 | [`social/banner-2560x1440.jpg`](social/banner-2560x1440.jpg) |

## What has gone wrong before

Go through these with the finished film, at the seconds that matter picture by picture.

- **Units inside one another.** Ships want 340 pixels between them. Send a group with `formation = true` and it keeps its places.
- **A blast in front of everything.** Put it behind the lines, or beside the lens.
- **Nothing happens for a second** at a shot's head or foot: the units had not started, or the camera had stopped. Cut later in, earlier out.
- **A tower that never fires.** Those that open up first (Annihilator, Doomsday Machine) take some ten seconds from the order to the
  shot, and want a full store of energy for it.
- **A flash nobody sees.** A Big Bertha's lasts five pictures at 60 a second: a sheet of stills misses it, and so does a cut that comes
  a moment late.
- **Trees that have burnt down** before the camera gets there: they burn for 5 to 15 seconds. Light them just before.
- **A pointer in the corner**, drawn over whatever lies there. Park it off the picture (`--set "TA_UI_HOVER=1:960,-100000"`).
- **Interface that cannot be read.** Film it at 1920 × 1080 with a larger interface scale, and move in on the part that matters.
- **Words that promise too much**: “one click”, “every mod”, a figure without its computer. [What may be claimed](VOICE.md#what-may-be-claimed).
- **A feature shown before it is named**, or named before its version has it.
