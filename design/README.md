# The design system

What TA Reborn looks and sounds like, and everything needed to make more of it: a web page, a trailer, a
thumbnail, a post, a mod's page, an overlay for a stream. Take the files as they are. All of them are made
from the launcher's and the game's own sources, so what you make will match.

**Open [`index.html`](index.html) in a browser first.** It shows every colour, letter, part, logo and picture, and is
itself built with the kit.

| To make | Read | Take |
| --- | --- | --- |
| **A web page** | the ten rules below | [`web/`](web): one folder to copy, one stylesheet to link |
| **A trailer, a short, a video** | [TRAILERS.md](TRAILERS.md) | [`video/`](video): titles, captions, a versus bar, frames, an end card; [`../tools/film`](../tools/film): the game filmed |
| **A thumbnail, a post, a banner** | the ten rules below | [`video/render.py`](video/render.py) with your words, [`social/`](social), [`pictures/`](pictures) |
| **Any text about TA Reborn** | [VOICE.md](VOICE.md) | |
| **Something in another program** | the ten rules below | [`tokens.json`](tokens.json), [`steel/`](steel) with its table [`steel.json`](steel/steel.json), [`logo/`](logo) |

## The look

A machine of 1997, built again. Total Annihilation's menus were bolted steel and dark screens, and TA Reborn's are
too: made anew, sharper, and with nothing on them that has no use. Five things make it up.

- **The wall.** Worn plates, near black, cool above and warm below. Everything hangs on it and nothing competes with it.
- **Steel.** Cold grey conduits with bolted corners. Steel goes round one thing and says: this belongs together.
- **Glass.** Green-black screens inside the steel. Words and pictures stand on glass, not on the wall.
- **Lamps.** Small upright lights in a row. They say that something is on, chosen or under way, and how far it has got.
- **Letters.** Cream capitals, narrow and heavy, worn like the paint on a machine. Sentences are set in a quieter cut of the
  same family, [Sofia Sans](https://fonts.google.com/specimen/Sofia+Sans).

If a design feels like a toy, a dashboard or a neon sign, it has left the look. Heavier, plainer, and take something away.

## Ten rules

1. **No frame inside a frame.** One steel frame holds one thing. Inside it, bays are parted by a bar (`ta-bays`), lines by a
   hairline, and what is chosen by the glass behind it.
2. **Straight cuts.** Nothing has a round corner, not even a little one. Corners are cut at an angle or left square.
3. **Green is a state.** On, chosen, busy, the keyboard's place: `live`. Never a decoration, never a heading. Red is for
   what is wrong, amber for what wants seeing to, blue (`sky`) for links and information. Nothing else has a colour.
4. **No light without a lamp.** No glow round a box, no rays, no flare, no gold. Light falls from above left; so do not turn
   the parts round or mirror them: their shade would fall upwards.
5. **Words stand on glass** or, a few large ones, on the bare wall. On `panel`, `text` has a contrast of 11.7 to 1 and `steel`
   7.5. `steel-dim` has 4.4: only for what cannot be used at the moment.
6. **Capitals for names, sentences for sentences.** Titles, headings, buttons and labels are capitals; write them in ordinary
   letters and let the style set them. Figures that change take the value cut, whose digits are all equally wide. No italics, no
   underlining but in links.
7. **Worn metal is for large words.** `ta-title` from 28 pixels up, and the words of a great button. Smaller ones are plain cream.
8. **One great button.** The one thing the page is for. The others are ordinary buttons, two or three words each, saying what
   happens: “Take the tour”, not “Learn more”.
9. **Steel moves like steel.** It comes in fast and settles, in a quarter of a second, and goes faster still. Nothing bounces,
   blinks, floats or follows the pointer. With `prefers-reduced-motion` nothing moves at all (the kit sees to it).
10. **Show the game.** One large picture of a battle says more than three small ones and a paragraph. Never put a filter over
    it, nor words across its middle.

## The logo

| File | Use it | Least width |
| --- | --- | --- |
| [`logo/logo.png`](logo/logo.png), [`.webp`](logo/logo.webp) | titles, covers, the end of a film; it brings its own plate and stands on any dark ground | 300 px |
| [`logo/logo-flat.svg`](logo/logo-flat.svg), [`.png`](logo/logo-flat.png) | heads of pages, corners of pictures, on dark | 120 px |
| [`logo/logo-flat-light.svg`](logo/logo-flat-light.svg) | the same on paper and light pages | 120 px |
| [`logo/logo-one-colour.svg`](logo/logo-one-colour.svg), [black](logo/logo-black.png), [white](logo/logo-white.png) | where there is only one colour | 120 px |
| [`logo/emblem.svg`](logo/emblem.svg), [`emblem-512.png`](logo/emblem-512.png) | square places: icons, avatars. Up to 32 px use [`favicon.png`](logo/favicon.png), which has a cut of its own | 16 px |
| [`video/ready/logo-rebuilt.webm`](video/ready/logo-rebuilt.webm), [`.mp4`](video/ready/logo-rebuilt.mp4) | the logo being built, for a film | |

Its last letter is still being built: green lattice, not a mistake. Leave a letter's height of room all round it. Do not
stretch, tilt, recolour, outline or shadow it, do not take it apart, and do not set another name in its letters. The original
game's logo and its two emblems are not ours: they are not here, and do not belong in anything that speaks for TA Reborn.

## The web kit

Copy `web/` whole into your site, link `ta-reborn.css`, and give the body the class `ta`:

```html
<link rel="stylesheet" href="ta/ta-reborn.css">
<body class="ta">
  <main class="ta-page">
    <h1 class="ta-title">Rebuilt plate by plate</h1>
    <p>A new engine for the game you own.</p>
    <a class="ta-button ta-button--great" href="/download"><span class="ta-metal">Download</span></a>
    <section class="ta-frame">
      <h2 class="ta-name">New in this version</h2>
      <p>Words on glass, in steel.</p>
    </section>
  </main>
</body>
```

- No script, no build step, nothing loaded from elsewhere: fonts, steel and the wall are in the folder (half a megabyte, and a page
  loads what it uses).
- Everything is in the cascade layer `ta`, so any rule of your own wins over it.
- `--ta-w` on a frame or a button is how heavy its steel is: 1 for the page's great ones, `.86`, `.74`, `.62` for smaller ones. One
  weight for the things of one kind.
- The colours, fonts, measures and times are custom properties, all listed in [`tokens.css`](web/tokens.css). For design tools the
  same are in [`tokens.json`](tokens.json), in the Design Tokens Community Group's format (2025.10).
- It works with the keyboard, in forced-colours mode, with reduced motion, and from 320 pixels up. Keep it so: every control needs a
  name, every picture an `alt`.

## Pictures

[`pictures/`](pictures) are free of the game's art: TA Reborn's own maps on the launcher's sand table, its own planets, the wall.
They are grounds for words and fill for a page. For the game itself take your own: photo mode, a replay's film, or
[`tools/film`](../tools/film) ([how](TRAILERS.md#getting-the-footage)).

## What belongs to whom

- **This folder** is part of TA Reborn and under its licence, the [GNU GPL, version 3 or later](../LICENSE).
- **The typeface** is Sofia Sans, under the [SIL Open Font License](web/fonts/OFL.txt). Cut into five weights here, as `TA Text`,
  `TA Value`, `TA Label`, `TA Name` and `TA Title`.
- **Nothing here is Total Annihilation's**, or Supreme Commander's, and nothing of theirs may be added: no texture, model, sound,
  map, movie, logo or screenshot. A picture *of the game being played* shows the units of whoever's copy played it. That is
  how the game is shown everywhere, and it belongs beside your words, not in this folder.
- **The songs** of the credits and the trailers are Hadal Static's, all rights reserved, and not under the GPL. Ask before using them.
- Say what TA Reborn is wherever you present it, in the words [VOICE.md](VOICE.md#what-has-to-be-said) has for it.

## If you are an AI

Or if you hand this to one: this folder is the whole brief.

1. Read this file, then [VOICE.md](VOICE.md); for a film [TRAILERS.md](TRAILERS.md) too. Look at `index.html` rendered, not only at its
   source.
2. Use the classes, tokens, parts and pictures there are. Where you need something that is not here, make it out of what is, and
   say so. Do not paint steel with CSS gradients, and do not generate pictures “in the style of” the game.
3. Never recreate anything of the original's: its logo, its emblems, its units, its fonts, its music. Never call TA Reborn a
   remaster or a remake.
4. Write only what you can point at: in this repository, its [changelog](../CHANGELOG.md), its [documents](../docs). No made-up
   feature, figure, quote or review.
5. Look at your work before you hand it over. A page: photograph it at 390, 1280 and 1920 pixels, tab through it, read it without
   its styles. A picture: at full size, not only small. A film: `--sheet` puts a dozen of its pictures on one, and then watch the
   seconds that matter frame by frame.
6. Hold it against the ten rules, one by one. The two most often broken are the first and the fourth.

## Where it comes from

Nothing here is drawn by hand, so do not change it by hand:

```
python tools/design/build.py [--only tokens,fonts,steel,logo,pictures,video,social]
```

writes the folder anew from the interface's code ([`crates/ta_ui`](../crates/ta_ui)), its steelwork and its logo; what the builder needs is
at its top. `web/ta-reborn.css`, `index.html`, the templates in `video/` and these guides are written by hand.
`cargo test -p ta_ui --test design` fails when a token is no longer the code's, a file named here is missing, or a page uses a class the kit
does not have.
