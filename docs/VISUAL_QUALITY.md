# Visual quality: the units

TA Reborn draws TA's own unit and building designs from the player's install; nothing of TA's
art is copied into the repository. They come in Reborn's style; Options → Graphics → UNIT
STYLE has Enhanced Classic too (saved as `graphics.unit_style = "classic"`;
`TA_ART_STYLE=reborn|classic` for captures, the world's style after a comma: `classic,reborn`).
Either works with both cameras, independently of the quality presets, and of the world's own
style (WORLD STYLE: `graphics.world_style`, Reborn's ground and colours unless `"classic"`).

## Enhanced Classic

TA's models and TA's paint: textures doubled with Scale2x into 64-texel layers rather than
blown up into blocks, each texel kept crisp when magnified (a sharp bilinear lookup,
`crisp_texels`) as TA drew them, corners where faces meet shallowly sharing a normal (barrels, domes and
rounded hulls shade as curves), every convex edge rounded in the shading as a fine line of
light (`bevelled` in `shaders/unit.wgsl`), edges worn a little and creases darkened. The
painted light and shade TA put into its textures stays. Many of TA's textures have a stray
pinkish-purple row or column at an edge (most often the top), which faces, mapping their
texture edge to edge, would show as a pink line along the edge: where an edge is markedly
pinker than the row inside it, its pink pixels take the colours inside them (`mend_edges`,
for both styles).

## Reborn

The same machines as they would stand in a field: TA's shapes and TA's paint, cold, heavy and
worn. The silhouette, the pattern and the colours are TA's; what they are made of, how they were
put together and how they have worn is Reborn's, made when the game loads from the player's own
install.

- **The paint** (`crates/ta_render/src/model/remaster.rs`): each texture redrawn at 128 texels,
  its pattern, hues and lightness TA's
  (`the_games_paint_keeps_its_light_and_hue_and_has_no_outline` holds every texture of the
  install to them). TA painted its patterns lit and in shade for faces turned to and from its
  fixed light (ArmCam3a to 3d); as Reborn lights the models itself, the shaded ones come up half
  of the way to the lit ones (`family_gains`; all the way, every unit was one pale shade), and
  the brightest paint (white panels) rises on a shoulder rather than to white. The palette's
  noise goes first, its painted detail kept: flecks of other hues (pink, green, blue) take the
  hue round them, lone texels the median round them (lines a texel wide and lamps stay), an
  ordered dither's dots the shade round them, a maroon row strayed to a picture's edge the row
  inside it (a hovercraft's skirts, `unframed`); an edge-keeping smoothing mixes the rest of the
  dither as the eye does, hues more than light and neutral metal more than coloured paint. Then
  palette snapping: a bicubic enlargement gives each texel its rough colour and it is drawn to
  the nearest colour round it, so edges and thin panel lines come out crisp and the colours stay
  the artists'; the rough colour is enlarged along the way the paint's edges run (`along_edges`,
  a structure tensor), so TA's diagonal staircases (a team emblem's diamond, a chevron) come out
  straight lines; a metal's ramp in bands of the palette's greys (`deband`) keeps the smooth
  enlargement, not snapped back into stripes, and one that fills a texture (a barrel's shading:
  `metal1b`, `glass2`, `noise6a`; a player's colour running into shade, `Solgradb`) runs evenly
  from shade to shade (`even_ramp`, `ramped`): its bands were stripes, their dithered edges rows of
  little teeth. The finest of its lines and spots (panel lines, vents, studs) become a normal map,
  cut in or standing a little; its broad shades lie flat (`fine_relief`): as relief they were a
  pillow under every panel.
- **Camouflage** (`model/camouflage.rs`): TA painted each in a few paints, their edges dithered
  into each other in the palette's shades: enlarged, that is static; smoothed, an airbrush's
  smear. Each is painted again as a paint shop would lay it on: its shades gathered into the few
  paints they stand for, each texel given the paint most of those round it wear, the patches'
  edges sharp and wandering a little. Where TA laid it over plate work (the lines between plates,
  a vent's slots) that stays as TA drew it, straight.
- **Metal**: the palette has few true greys, and TA's lean to lavender (near white two pale
  pinks stand for one, a hovercraft's skirts: read as that grey, `palest`). Bare metal is cold
  steel here, a little blue in it and half its painted sheen gone (`cold_steel`), rough, its
  highlight tight; where the artist meant a blue (a Peewee's visor, a window, a solar
  collector's cells) most of it stays (`Steel::of`). The Core's dark steel is a red-brown one
  beside the Arm's (told by the model's name, `plates::is_core`). TA's chrome (`BRUSHED` in
  model.rs: the Core's tanks' skirts) has the sky painted in it, white on pale blue: it is steel
  too, cold on either side's models, darker where TA's is blue (steel shows its bands by their
  light alone), and mirrors Reborn's own sky, its light more than its blue; what stands round it
  it is too dull to mirror (ray traced, units showed in its smoother patches alone, as grain). The
  palette has no ramp of rust either: a girder in it (a battleship's tower) is a pink and a khaki
  dithered into each other, drawn together here round old rust's hue, as strong as they came to
  mixed (`rusted`); nor has it the dark shades of a blue, where a solar collector's cells are edged
  in purples: those are the blue's (`blued`), and the cells' bars and the frames across them even
  and straight (`even_bars`).
- **The players' colours**: matte paint, worn as the rest is, a little darker and greyer than
  TA's, so the light shapes them (`TEAM_GAIN`, `TEAM_CHROMA`), and a little stronger from a
  battle's height, where they tell the sides apart (`TEAM_FAR` in `shaders/unit.wgsl`).
- **The material** (`war_paint` in `shaders/unit.wgsl`; its maps `model/material.rs`): TA
  stretched each small texture over a whole face, a hinge's as coarse as a hull's. What the
  paint is made of and how it has worn is laid over it by the place in the piece instead, as
  fine on every face and running on from one to the next: the grain of matte paint, its fading
  in broad patches (half as much on a pale paint, where the eye sees it best), scratches,
  stains, streaks of rust, oil and dust down the walls, dirt in the creases. Two tileable maps
  of TA Reborn's own hold it (`crates/ta_render/unit_material/*.png`, drawn by
  `tools/units/material.py`), their mips its average: from far off it is plain, matte paint, its
  lights and darks a little further apart (`DEPTH_FAR`: seen small, a smooth paint is flatter
  than TA's crisp dither), and nothing glitters. Steel is uneven in how it shines rather than in
  its colour, and there by less than the paint (all it shows is what it mirrors: with patches worn
  smooth, a cover turned to the sun lit up in specks); a curve in one of TA's plain colours (a
  fusion reactor's globe, a missile) is a glazed cover the rain washes, hardly worn: clean, its
  colour deep under an even gloss.
- **Edges**: hard. A flat face is lit on its own plane, not across its smoothed corners
  (`plates::plane`), and no line is drawn round it. On the real outer edges alone, where two
  plates meet at an angle, the paint is rubbed to the steel in a hair's breadth, here more, there
  not at all, and chipped at the corners, primer showing round the chips.
- **Plates** (`model/plates.rs`): a big face of plating is cut into up to three plates each way,
  about 13 model units long (some three metres), a thin dark gap between them and rivets along
  the gaps across its length. Only across sides that run parallel (gaps fanning across an odd
  quadrilateral would read as cracks), each where the paint is calmest, left out where it would
  cross what is painted there, and none where TA painted plates itself
  (`camouflage::has_plates`), on a picture of its own (`PICTURES` in model.rs: Core's air plant and
  emblem panels) or a functional marking (`MARKINGS`: landing circles, runways, pads). The shader
  draws them from a few bytes TA's faces leave unused: no geometry, no silhouette moved, and the
  same on a unit's plain version as on its detailed one, so nothing pops up as it comes closer.
- **Soot and dust**: soot round the muzzles and an aircraft's jets (the pieces TA's scripts fire
  and blow from); mud and dust in a grey earth leaning to the ground's own colour, up to a
  Kbot's shins, a tank's skirts and the foot of a wall. None on a ship, a trace on a floor (a
  runway is swept), half as much on a player's colour.
- **Tracks** (`model/kit.rs`): the outer sides of tracks (TA's `Tredside` paint on a face looking
  left or right, away from the model's middle) become a relief of road wheels inside a track loop,
  standing a little out of the side and never into the hull; a side's faces in one plane are taken
  together (ARMMART's are two), and the loop and the wheels are fitted inside its outline, a little
  smaller where its ends slope in (three wheels or more, else two, else none: a short wedge of a
  pod keeps TA's paint, in the same dark steel). The inner sides of pods, which face the hull, and
  tread paint facing any other way (a Kbot's, a submarine's tail) stay as TA painted them. TA's
  faces are one-sided and seen through from behind (into an open pod); a track's side gets a dark
  back, as its wheels would otherwise show through; it lies 0.02 in front of the face, so a face
  of the other side in the same plane stays in front of it.
- **TA's palette-colour faces**: their brighter shades come down a little (picked for TA's light,
  they would blow out to white under Reborn's sun: a Moho Mine's dish), and they are of the same
  worn material as the rest. In the detailed version a part TA shaded by hand facet by facet (a
  fusion reactor's globe) takes one colour, the lit half's, so Reborn's light shapes it.
- **Lights** keep their paint's brightness whatever light falls on them, a little over for the
  bloom, their pattern kept.
- **Holograms**: a building being placed, planned or built is lit as a shape (its faces by the
  sun, its outline bright, fine scan lines climbing it); plans and cloaked units are drawn
  translucent through the multisampled pixel's samples (no screen door), and nothing casts a
  shadow until it is half built.

The detailed version (the tracks, the curves rounded as below) is drawn where a unit is at least
56 pixels across on screen (always in the Archives and wallpapers); smaller, the original shape
with the same paint on it, so big battles cost no more triangles than TA's own. The water's
reflection draws the original shapes too: its ripples hide the detail, and from below the tracks'
backs would show.

A unit with a surface of its own (Supreme Commander's, a mod's; docs/MODDING.md) keeps it and takes
none of this. A mod's unit made as TA's are, of its models and textures, is painted and worn as
TA's.

## Forms made whole (both styles)

TA's modellers built each part for a camera high above, and many parts are only the half of a
form that camera saw (`crates/ta_render/src/model/halves.rs`, when a model loads):

- **Halves.** Most of TA's guns, and many of its missile rails and crane booms, are square tubes:
  a top and two sides painted to look round, the underside left out and both ends open; a few
  round ones are the upper facets of a pipe. From the side or below such a barrel was a
  half-pipe with a lip, from in front a lone plate. Before the holes are closed, each open shell
  of a piece that is half of such a form is made whole by mirroring its faces, paint and all: a
  box missing a side gets its top mirrored onto the opening, across the plane halfway between
  them (tilted with a barrel narrowing towards its muzzle, the top's corners set on the
  opening's), so the underside is painted as the top; a round form (three facets or more, every
  corner about as far from the middle of the opening as its edges) is mirrored across the
  opening, its lower half under its upper. Then the caps close what is left, a channel's ends:
  a muzzle shows a dark bore. Only shells open underneath along one plane and at their ends, no
  wider or deeper than 10 units, and long (a channel half as long again as it is across, one
  closed at its ends twice as long), with nothing lying on the opening or where the other half
  goes. A ridged triangle (the Phalanx's guns, whose fire points lie inside the triangle), a
  knee, a turret or a hull's missing underside keeps its cap.
- **Backs.** Faces are drawn from the front alone, and TA built many a part for its camera
  above alone: a wing or a lid as one face facing up (the Construction Seaplane flew without
  its wings), a fin or a petal as one face (gone from its other side), an orb or a silo's shaft
  painted inside, a box with sides it never saw left out where no cap fits. Once the holes are
  closed, each piece is looked at alone from all round as the 3D camera may (60 directions from
  12 degrees under the level to 75 over it, rasterised at about 0.6 units a pixel:
  `crates/ta_render/src/model/sight.rs`), alone because pieces move (a nanolathe's case swings
  open, a turret turns, a door lifts off what it covered), and every face or cap whose back is
  the nearest thing in sight somewhere is given its back: the face again facing the other way,
  painted as it is, cut along the same diagonals so that a face TA built bent and its back are
  one surface. So is every sheet that is a piece of its own (a seaplane's wings lie folded over
  its hull until it flies). A plate lying flat at the model's foot keeps its one side (the
  ground is under it: a pad, a hover's skirt). The Implosion Device's orb is round, the Fark's
  head and the Advanced Construction Kbot's cases solid, fins show from both sides.
- **Rims.** A shallow shell open underneath is closed as the deeper ones are (see below).
- **Joints.** An opening facing up that another piece hid from TA's camera from every side (the
  Commander's hips under its torso, its knees under its thighs, its shoulders under its chest)
  was no doorway TA showed: as a walker steps or a torso turns it showed as a gap. It is capped
  as other holes are (late, as the forms made whole), unless another piece lies in it (a
  carrier's stalls on its deck) or over it as doors over a doorway.

What these add is drawn after TA's own faces, and TA's faces are shaded and fitted as if it
weren't there: their edges' wear, their plates, their smoothed corners and their hand
shading are as they were, to the bit, and so are the model's extent and the
shade it lays on the ground (a test builds every installed model with and without, in both
versions, and compares; but for the 35 pieces where a cap from before gave way to the faces
making a half whole, the Stumpy's middle barrel among them). Nothing added faces TA's camera
above but a muzzle pointing at it, now a dark bore. `TA_FORMS=0` leaves TA's forms as it built
them: barrels half, sheets one-sided, shallow rims open (their other holes capped as before).

## Holes closed (both styles)

TA's models were only seen from TA's camera, high over the battlefield, so many lack faces it
never showed: undersides, the inner sides of track pods, the bottoms of turrets, shoulders and
wings. Faces are one-sided, so in the 3D camera such a hole shows straight through the unit.
When a model loads (`crates/ta_render/src/model/caps.rs`), each piece's open loops (edges only
one face uses, its corners welded and edges split where others' corners lie on them) are closed
with caps wound as the faces round them, before the edge wear, the smoothing and the kit see the
faces, so the original and the detailed version both have them. A loop round several missing
sides of a box is cut along the box's edges, never into parts lying on the faces round it (the
Sentinel's sleeves, two sides and a top open below and at both ends, every corner on the one
loop: closed under them and across their ends), an overhang's missing underside spanned by the
least surface, a frame's underside closed round its middle. A shallow shell open underneath (a
thin hull such as the Flash's or the Crock's, a turret's base, a walker's foot) has its faces as
near the loop's plane as a sheet's would be, but standing up from it for most of its length: it
is closed as a rim (never with caps falling on its own faces, as a fin folded along its length
would get: such a fin is closed under it and across its ends), a late face as the forms made
whole are (see above). Left open: a lone face's or a flat sheet's outline, a hole TA's camera
looked into from above (a Shipyard's basin, an Ambusher's pit; not one another piece hid from
it, see Joints above), one lying on another face of its piece or behind another piece's face (a
doorway behind its doors), and loops whose caps would face into the model, hide its faces or cut
through them (given their backs where they show, see Backs above): a pit painted inside, and one
with a flange round its mouth in the loop's plane, its walls and floor looking at the cap's middle
(TA: Escalation's heavy fusion reactor's glowing core, the Stunner's silo), whose cap's back would
cover the pit. Caps are dark metal
(`CAP_METAL` in model.rs), an underside in shade: the paint of the faces round, stretched over
them, read as a stray picture. Faces wound against all their neighbours are turned round only
where TA's camera saw neither side of them (an Ambusher's pit floor, wound so, is as its artist
left it). Long flat sheets standing alone in a palette colour (the Sea Serpent's frills, no face
meeting them but their own back), which seen edge-on were hairlines broken into dashes running
out of the model, become thin lenses of their outline (`thicken_lone_sheets` in model.rs):
edge-on a slim blade, from above as TA drew them. `TA_MEND=0` shows the models as they were.

## Faces in one plane (both styles)

TA's camera never moved, so where a model has two faces facing the same way in one plane, one
over the other (TA: Escalation's Forge has its dome twice, plain and lit, and its script lights the
painted one over the plain), TA drew one still picture of them. In a camera that moves the depth
buffer takes one face here and the other there, a pattern that crawls and flickers as the view
does. When a model loads (`crates/ta_render/src/model/ties.rs`), of two faces lying in one plane
(within 0.05 units), facing the same way and overlapping, the earlier in the model's order (of an
earlier piece, or earlier among its piece's faces) is set 0.04 units behind the later, along its
normal, as a painter laying the pieces down in their order would have it; a face TA Reborn added
(a half made whole, a back, a cap) goes behind TA's faces, so the back given to the panel round
the Gargant's energy cell never shows through the cell's glow, and what makes forms whole goes
behind the caps closing holes (TA's faces and those caps are the same with `TA_FORMS=0` or not,
`making_forms_whole_leaves_tas_own_faces_as_they_were`). Only those faces move, by a hair:
129 of the 608 models of TA and its expansions have some, none set back further than three gaps
(0.12 units). A stack of TA's faces that would go deeper is pressed into that depth, a smaller gap
each: the frames of an animation laid one over another (TA: Escalation's fusion reactor shield
upgrade has 24 in one plane), copies of a piece lying as one (its Exp. Unit Foundry's clamps,
nine to a side); set back further, a box's faces would part along its edges.
`cargo test --release -p ta_render --lib scan_ties -- --ignored --nocapture` lists the models and
how far each is set back at the most (`TA_TEST_MOD` a mod's).

## Chrome drawn out (both styles)

TA maps a texture's corners onto a quad's corners whatever its shape, so on a long, narrow face
its paint is drawn out along it: the Goliath's track covers (31 units by 6) draw TA's painted
chrome out five times, its reflections smeared into streaks like a blurred photograph. Laid
evenly the paint repeats, laid as a band of it its texels are blown up. A face of TA's chrome
sheet (`BRUSHED` in model.rs: the Core's chrome, its tanks' track covers) whose texels are drawn
out three times or more, its paint changing along the way it is drawn out, is laid instead with
the few lines of its paint across it that draw out best (the most painted along them, the most
alike, nearest the paint's own lightness: `PaintMap::stripe_lines`), running its whole length:
TA's own colours as brushed metal (`brushed_uvs`). TA's painted panels, stone and camouflage
keep their mapping: drawn out, their structure still reads.

## Curves rounded (Reborn)

Where TA drew a curve with a few facets (a dome, a barrel, a globe) its corners take the curve's
normals (smooth.rs), so it is shaded round but its outline stays a polygon. In Reborn's detail
every facet meeting at a corner takes the same normal there (`smooth::round_normals`: on a globe
of eight facets a ring each had its own, and showed its edges), and such facets are cut into
smaller ones (`model/rounded.rs`) laid on the curve the normals describe (Phong tessellation,
drawn towards the corners' tangent planes 0.55 of the way, which puts an octagon's sides on its
circle), so the outline is as round as the shading: the plasma battery's head is a dome, the air
plants' caps are round. Only real curves (`smooth::curves`): a run of facets meeting shallowly
that closes on itself, a dome's mesh of twelve or more or a ring of eight or more, turning most
of the way round. A hull's sides, a turret's, a bomber's back fold as shallowly from plate to
plate and are none: Enhanced Classic shades smoothly across them, Reborn lights each plate on its
own plane, its folds hard (the Reaper's hull, the Bulldog's). A run is cut alike all over (two to
four ways along each edge, by how far it would bow out), and a point on an edge is reckoned from
the edge alone, the same from either side: the facets meet exactly, those of two pieces too (the
Core fusion reactor's globe is two half globes); hard folds stay straight, the curve easing off
towards them. `TA_ROUNDED=0` leaves the curves as drawn.

## Recoils kept clear (both styles)

TA's fire scripts kick a gun back in the frame of the piece it hangs from, level whatever the
gun's own pitch. Most guns hang from a sleeve their aim pitches and kick back along it; a few
pitch themselves, and pitched up to fire they slid back level through what was round their root:
the Core Raider's barrel through the top of its sleeve (a box no script turns), the Triton's
through its turret's top. TA's camera above never showed it, and TA's own faces do it (every layer
above off, the same). The scene draws the kick of a gun that points itself only as far back as it
runs clear of the faces round it as drawn (those it backs into head on and its way in aside), along
the gun as it points where that has more room (`apps/ta_game/src/scene/recoil.rs`, for units big
enough on screen to see it): level, the Raider kicks back its whole six units into its sleeve, as
TA has it; pitched up 17 degrees to lob a shell, under a unit, along itself (the Triton's barrel,
in a narrow channel of its turret's front, hardly at all). `TA_RECOIL_ROOM=0` shows the scripts'
kicks as they are.

## Numbers (stock TA with Core Contingency and Battle Tactics)

- 608 models; 168 halves in 77 of them made whole (48 units' and 29 wrecks'), and in 471 of
  them faces seen from behind given their backs: 7,185 faces mirrored, in about a second for
  them all (the looking round most of it, every piece and direction on a core of its own).
- 4,778 holes in 577 models closed with 6,378 caps (16,500 triangles) and 12 faces turned
  round, in about 110 ms for them all. Left open: 2,859 sheets' outlines, 930 loops lying on
  faces of their pieces, 66 behind other pieces' faces or with one lying in them, 74 openings
  TA's camera looked into, 65 frames' insides and 154 loops a cap would not fit (given backs
  where they show).
- What a 3D camera sees of the models from behind (the x-ray below, averaged over 96
  directions, all 353 of the units' and features' models together): about 7,600 square units
  before the sleeves, joints and backs, under 40 after.
- 83 of them have a detailed version of their own (tracks with wheels, curves rounded): their
  25,792 triangles become 114,004, 37,086 of those the curves'. The plates of all of them are the
  shader's, no triangles.
- Reborn's paint and finish: 704 layers at 128 texels (the textures the models name: 496 of the
  GAFs' 546), 117 MiB with mipmaps, made in parallel in about 0.2 seconds when the game loads
  (some three seconds of work for one core).
- How far that paint is from TA's (each texture's mean, Oklab, all 546, the players' matte colours
  among them): its light by 0.016 in the middle one, 0.074 in one of twenty and 0.120 at most, its
  hue by 0.001, 0.012 and 0.057.
- Reborn's material: two maps of 512 texels, 2.7 MiB with mipmaps, 1.2 MB in the package.
- Enhanced Classic's paint: 704 layers at 64 texels, 15 MiB.

## Looking at it

- The Archives: `--open units` with `TA_UNIT=ARMSTUMP` (and `TA_ART_STYLE`) frames one unit;
  `--width 3840 --height 2160` for a close look. `TA_REBORN_DETAIL=0` shows Reborn's paint on
  the original shapes.
- Drawing the paint or the material: `TA_SHADERS=<folder>` reads the shaders from there (a copy of
  `crates/ta_render/src/shaders`), `TA_UNIT_MATERIAL=<folder>` the material's two maps (`python
  tools/units/material.py --out <folder> --preview <folder>`): no rebuild. `TA_PAINT_OUT=<dir>
  TA_PAINT_NAMES=ArmCam3a,*metal cargo test --release -p ta_render --lib dump_paint -- --ignored`
  writes TA's textures beside what Reborn makes of them (on this computer only: TA's art).
- A battle: `--map "Coast To Coast" --demo battle --camera x,z,zoom,yaw,pitch`.
- The kit's test, over every installed model: `cargo test --release -p ta_render --lib
  the_kit_keeps` (each detailed piece within its original's extent; the triangle total).
- The paint's and the material's: `cargo test --release -p ta_render --lib -- model::
  --include-ignored --skip dump --skip scan_` (every installed texture's light, hue and pattern
  as TA's and no border darker than its middle; and on the graphics card, `no_face_is_outlined`: a
  plate drawn by `war_paint` near and from a battle's height, its edges no darker than its middle).
- The forms, over every installed model: `cargo test --release -p ta_render --lib
  scan_halves -- --ignored --nocapture` (the models made whole, what became of every open
  shell; `TA_SCAN_MODELS=armbull,armstump` lists those models' shells, `TA_SCAN_VERDICT=Neither`
  every shell judged so, `TA_SCAN_VERDICT=Backed` every sheet given its back), and
  `TA_SCAN_MODELS=... TA_FORMS_OUT=<dir> cargo test --release -p ta_render --lib dump_halves --
  --ignored` writes them as OBJ, each piece's own faces, the faces mirrored and the caps in
  objects of their own. `cargo test --release -p ta_render --lib making_forms_whole` checks that
  TA's own faces are as they were.
- What is seen from behind, over every installed model: `cargo test --release -p ta_render --lib
  xray -- --ignored --nocapture` (each model looked at from 96 directions as the game makes it
  whole: the models showing the most, by the faces showing it and why the holes round them
  were left open; `TA_XRAY_SHARE=1` ranks by the share of the model, `TA_SCAN_MODELS=a,b` lists
  those models' faces, `TA_XRAY_OUT=<file>` writes every model's area for comparing runs). In
  the game, `TA_SHOW_BACKS=1` draws every face seen from behind in magenta, and
  `--demo gallery` with `TA_GALLERY_TOUR=<dir> TA_GALLERY_SOLO=1` photographs every unit alone
  (`TA_GALLERY_YAW`, `TA_GALLERY_PITCH`; on a map with level ground for all of them, such as
  Cinder Basin).
- The holes, over every installed model: `cargo test --release -p ta_render --lib scan_holes
  -- --ignored --nocapture` (what became of each loop, the models showing a 3D camera the most
  hole; `TA_SCAN_MODELS=armstump,corcv` lists those models' loops, `all` every model's), and
  `TA_SCAN_MODELS=... TA_HOLES_OUT=<dir> cargo test --release -p ta_render --lib dump_holes --
  --ignored` writes them as OBJ, faces, caps and the loops left open in objects of their own.
- A model in a 3D program: `ta-tools model objects3d/armstump.3do --obj <dir>` (the
  original), or `TA_KIT_DUMP=armstump,corraid TA_KIT_OUT=<dir> cargo test --release -p
  ta_render --lib dump_kit_models -- --ignored` (Reborn's detailed version). Both stay on this
  computer.

Flat skeleton joints are handled by `model/joints.rs`: a small untextured horizontal
plate with solid children attached above and below is extended to their nearby pivots.
This connects the Hammer's and Jethro's torsos and legs without changing original faces
or COB transforms. A nearby pivot outside the plate is accepted only when its child's
projected faces overlap the plate; the outline widens just enough to enclose that pivot
with a small attachment margin. The installed-model regression scan affects only
ARMHAM's and ARMJETH's pelvis pieces. Fins, platforms, remote hinges, separate bodies
and already solid joints are excluded.

## Still to do

- Modelled detail for more of TA's parts: barrels with a bore and a muzzle brake, hatches,
  landing gear, ships' rails.
- The paint's functional markings (runways, landing pads, apertures) checked one by one:
  the smoothing can soften a very faint one. Markings are known by their textures' names
  (`MARKINGS`), so a mod's own plain pads may still be cut into plates.
- A lighter Reborn texture set for small graphics cards (compressed, or only the units in play).

## History

An earlier pass bundled a fleet of independently modelled replacement units (211 MB of GLBs),
then rebuilt TA's models with chamfered edges, inset panels and generated 256-texel paint
with a sheet of AI-generated machinery templates. It was replaced by a kit that laid raised plates
with chamfers, seams and bolts on every flat face, and a paint smoothed clean of TA's dither and
camouflage. Players said it looked like a toy: airbrushed paint, a dark line and a lit bevel round
every polygon, bolts everywhere at one size, player colours like enamel. So the plates became the
shader's, few and where TA painted none, the edges hard, the camouflage TA's again and the paint
that of worn steel, as above.
