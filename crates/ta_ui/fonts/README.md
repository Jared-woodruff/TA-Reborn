# Sofia Sans

The interface's typeface, on every system (`ta_ui::theme::ui_face`). The files are compiled into the
game and the launcher.

| File | Cut | Used for |
| --- | --- | --- |
| `SofiaSans-Text.ttf` | Semi Condensed, weight 500 | sentences |
| `SofiaSans-Value.ttf` | Semi Condensed, weight 660 | values: figures that change, names in small letters |
| `SofiaSans-Label.ttf` | Extra Condensed, weight 800 | captions and small labels, in capitals |
| `SofiaSans-Name.ttf` | Extra Condensed, weight 900 | names and buttons, in capitals |
| `SofiaSans-Title.ttf` | Extra Condensed, weight 1000 | titles |

Sofia Sans 4.101 is by Lettersoup (Botio Nikoltchev and Ani Petrova), Copyright 2019 The Sofia
Sans Project Authors (<https://github.com/lettersoup/Sofia-Sans>). It is licensed under the SIL
Open Font License, version 1.1 (`OFL.txt`), which the third-party notices also carry.

## Where the files came from, and what was changed

They are cut from Google Fonts' copies, `ofl/sofiasanssemicondensed/SofiaSansSemiCondensed[wght].ttf`
and `ofl/sofiasansextracondensed/SofiaSansExtraCondensed[wght].ttf` at
<https://github.com/google/fonts> (git blobs `175437b6` and `441286a2`), by

    python tools/fonts/sofia_sans.py <folder holding them> crates/ta_ui/fonts

- Each file is one weight of one width.
- Sofia Sans draws Cyrillic in its Bulgarian forms by default (в, д, и, т like Latin b, g, u, m) and
  keeps the forms used in Russian and Ukrainian behind the `locl` feature of its Russian language
  system, which the interface's text shaping never asks for. The 30 characters that feature changes
  (ЉДЛФвгджзийклптцшщъыьюѓљњќѝџґӣ) are mapped straight to their Russian forms.
- Letters stand apart as they do on a machine's plates: capitals and figures beside one another,
  small letters half as far. It is a lookup of its own in the `kern` feature.
- Letters are drawn larger than their em, by 5 to 22%; the lines stay 1.2 em high.
- In the files for values and labels every figure is as wide as the widest, so that a clock stands
  still as it runs.
- Weights, small capitals, fractions and other features the interface never asks for are left out.

The files' names say which cut they are ("Sofia Sans Semi Condensed Medium"...). The outlines and the
kerning are the original's.
