"""Builds the design system's files (`design/`) from the game's own sources: its colours and timings from the interface's
code, its typefaces from the ones compiled in, its steel, its logo and its hall painted by the interface itself.

    python tools/design/build.py [--only tokens,fonts,steel,logo,pictures,video,social] [--kit <folder>]

What is written by hand there stays: the guides (*.md), the web kit's own style (design/web/ta-reborn.css), its page
(index.html) and the templates (design/video/*.html). After a change of the interface's look, its palette or its logo run it
whole and look at design/index.html. `--kit` keeps the painter's pictures there and takes those of an earlier run from there
(`cargo run --release -p ta_ui --example design_kit -- <folder>`); they take some minutes, the film most of them.

Needs numpy, Pillow, fontTools (with brotli, or Node in its place), resvg, oxipng, ffmpeg; `video` and `social` a Chrome or
an Edge (design/video/render.py); `pictures` a graphics card and the installed game, whose palette the maps are painted in
(`--launcher-tests <program>`: the launcher's test program, already built)."""
import argparse
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import types

sys.dont_write_bytecode = True
import numpy as np
from PIL import Image

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "design"
UI = ROOT / "crates" / "ta_ui"

# ---------------------------------------------------------------------------- the painter's pictures


class Kit:
    """The pictures `design_kit` paints, asked for by name; those that are not there yet are painted together."""

    def __init__(self, folder):
        self.keep, self.folder = folder is not None, pathlib.Path(folder or tempfile.mkdtemp(prefix="design-kit-"))

    def paint(self, *names):
        missing = [n for n in names if not (self.folder / f"{n}.png").exists() and not (self.folder / n).is_dir()]
        if missing:
            subprocess.run(["cargo", "run", "--release", "-p", "ta_ui", "--example", "design_kit", "--", str(self.folder), *missing], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)

    def file(self, name):
        self.paint(name)
        return self.folder / f"{name}.png"

    def picture(self, name):
        """As premultiplied light, 0 to 1."""
        self.paint(name)
        a = np.asarray(Image.open(self.folder / f"{name}.png").convert("RGBA"), np.float32) / 255
        return np.dstack([a[..., :3] * a[..., 3:], a[..., 3]])

    def done(self):
        if not self.keep:
            shutil.rmtree(self.folder, ignore_errors=True)


def smaller(a, by):
    """Averaged over squares of `by` pixels."""
    h, w = a.shape[0] // by, a.shape[1] // by
    return a[:h * by, :w * by].reshape(h, by, w, by, -1).mean((1, 3))


def as_image(a):
    """Of premultiplied light: colours of their own beside their cover."""
    cover = a[..., 3:]
    colour = np.where(cover > 0, a[..., :3] / np.maximum(cover, 1e-6), 0)
    return Image.fromarray((np.dstack([colour, cover]).clip(0, 1) * 255 + .5).astype(np.uint8), "RGBA")


def write(path, data):
    path = pathlib.Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, str):
        data = data.encode("utf-8")
    if not path.exists() or path.read_bytes() != data:
        path.write_bytes(data)
    print(f"{path.relative_to(ROOT).as_posix()}: {len(data) / 1024:.0f} KB")


def webp(path, image, quality=88):
    out = io.BytesIO()
    image.save(out, "WEBP", quality=quality, alpha_quality=100, method=6)
    write(path, out.getvalue())


def png(path, image):
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "a.png"
        image.save(file)
        subprocess.run(["oxipng", "-o", "4", "--strip", "safe", "-q", str(file)], check=True)
        write(path, file.read_bytes())


def jpeg(path, image, quality=82, words=False):
    """(With `words` on it, or fine coloured lines, its colours as fine as its light.)"""
    out = io.BytesIO()
    image.convert("RGB").save(out, "JPEG", quality=quality, optimize=True, progressive=True, subsampling=0 if words else 2)
    write(path, out.getvalue())


# ---------------------------------------------------------------------------- the tokens

def first_sentence(doc):
    """What a colour is for: its documentation's first sentence, without what points into the code."""
    text = re.sub(r"\s*\((?:[^()]*\[`[^()]*)\)", "", " ".join(doc))
    text = re.sub(r"\[`(\w+)`\]", lambda m: m[1].lower().replace("_", "-"), text)
    return re.split(r"(?<=\.)\s", text.strip())[0]


def colours():
    """The interface's palette: name, red, green and blue, what it is for."""
    source = (UI / "src" / "theme.rs").read_text(encoding="utf-8")
    found = re.findall(r"((?:^///.*\n)+)^pub const (\w+): Color32 = Color32::from_rgb\((\d+), (\d+), (\d+)\);", source, re.M)
    return [(name.lower().replace("_", "-"), tuple(map(int, rgb)), first_sentence([l[3:].strip() for l in doc.splitlines()])) for doc, name, *rgb in found]


def lamps():
    """A lamp's three shades, from its head to its foot."""
    source = (UI / "src" / "steel.rs").read_text(encoding="utf-8")
    body = source[source.index("fn shades("):]
    body = body[:body.index("\n    }\n")]
    out = {}
    for name in ("Green", "Red", "Amber"):
        arm = re.search(rf"Lamp::{name} => \[(.*?)\],\n", body, re.S)
        out[name.lower()] = [tuple(map(int, c)) for c in re.findall(r"\((\d+), (\d+), (\d+)\)", arm[1])]
        assert len(out[name.lower()]) == 3, name
    return out


def pace():
    source = (UI / "src" / "motion.rs").read_text(encoding="utf-8")
    full = re.search(r"pub const FULL: Pace = Pace \{ (.*?) \};", source)[1]
    return {k.replace("_", "-"): float(v) for k, v in re.findall(r"(\w+): ([\d.]+)", full) if k != "travel"}


FACES = {
    "text": ("TA Text", 500, "Sentences"),
    "value": ("TA Value", 660, "Values: figures that change (all equally wide), names in small letters"),
    "label": ("TA Label", 800, "Captions and small labels, in capitals, up to 12 pixels or beside a value"),
    "name": ("TA Name", 900, "Names, headings and buttons, in capitals"),
    "title": ("TA Title", 1000, "Titles and great figures, in capitals"),
}
CURVES = {
    "out": ([0.33, 1, 0.68, 1], "What comes in: fast at first, settling"),
    "in": ([0.32, 0, 0.67, 0], "What goes: slow at first, gathering"),
    "in-out": ([0.65, 0, 0.35, 1], "What moves from one place to another"),
}
STEEL = {
    "conduit": (8.8, "A conduit's thickness at full weight, pixels: a frame's sides"),
    "bar": (7.2, "A bar's, between two bays of a frame"),
    "slim": (5, "The rail round a field, a picture or a small button"),
    "light": (6, "One light of a rail of lights; two pixels stand between them"),
}


def tokens():
    hexed = lambda rgb: "#%02x%02x%02x" % rgb
    colour = lambda rgb, doc=None: {"$value": {"colorSpace": "srgb", "components": [round(c / 255, 4) for c in rgb], "hex": hexed(rgb)}, **({"$description": doc} if doc else {})}
    palette, lit, times = colours(), lamps(), pace()
    file = {
        "$description": "TA Reborn's design tokens, in the W3C community group's format (2025.10). Written by tools/design/build.py from the interface's own code: change them there.",
        "color": {"$type": "color", **{name: colour(rgb, doc) for name, rgb, doc in palette},
                  "lamp": {"$description": "A lamp's light from its head to its foot", **{name: {part: colour(rgb) for part, rgb in zip(("head", "middle", "foot"), shades)} for name, shades in lit.items()}}},
        "font": {"family": {"$type": "fontFamily", **{k: {"$value": [face, "Sofia Sans Extra Condensed" if weight >= 800 else "Sofia Sans Semi Condensed", "sans-serif"], "$description": use} for k, (face, weight, use) in FACES.items()}},
                 "weight": {"$type": "fontWeight", **{k: {"$value": weight} for k, (_, weight, _) in FACES.items()}}},
        "steel": {"$type": "dimension", **{k: {"$value": {"value": v, "unit": "px"}, "$description": doc} for k, (v, doc) in STEEL.items()}},
        "time": {"$type": "duration", **{k: {"$value": {"value": round(v * 1000), "unit": "ms"}} for k, v in times.items()}},
        "curve": {"$type": "cubicBezier", **{k: {"$value": v, "$description": doc} for k, (v, doc) in CURVES.items()}},
    }
    write(OUT / "tokens.json", re.sub(r"\[\s+([^\[\]{}]*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m[1]) + "]", json.dumps(file, indent=2, ensure_ascii=False)) + "\n")
    lines = [f"  --ta-{name}: {hexed(rgb)}; /* {doc} */" for name, rgb, doc in palette]
    lines += [f"  --ta-lamp-{name}: linear-gradient({', '.join(hexed(c) for c in shades)});" for name, shades in lit.items()]
    lines += [f"  --ta-font-{k}: \"{face}\", \"{'Sofia Sans Extra Condensed' if weight >= 800 else 'Sofia Sans Semi Condensed'}\", sans-serif; /* {use} */" for k, (face, weight, use) in FACES.items()]
    lines += [f"  --ta-{k}: {v}px; /* {doc} */" for k, (v, doc) in STEEL.items()]
    lines += [f"  --ta-time-{k}: {round(v * 1000)}ms;" for k, v in times.items()]
    lines += [f"  --ta-curve-{k}: cubic-bezier({', '.join(f'{c:g}' for c in v)}); /* {doc} */" for k, (v, doc) in CURVES.items()]
    write(OUT / "web" / "tokens.css", "/* TA Reborn's design tokens. Written by tools/design/build.py from the interface's own code: do not change them here. */\n:root {\n" + "\n".join(lines) + "\n}\n")


# ---------------------------------------------------------------------------- the typefaces

def brotli_there():
    """fontTools packs WOFF2 with `brotli`; where that is not installed, with Node's."""
    try:
        import brotli  # noqa: F401
    except ImportError:
        stand_in = types.ModuleType("brotli")
        stand_in.MODE_FONT = 2
        stand_in.compress = lambda data, mode=2, quality=11, **_: subprocess.run(
            ["node", "-e", "const z=require('zlib'),c=z.constants;const b=[];process.stdin.on('data',d=>b.push(d)).on('end',()=>{const i=Buffer.concat(b);process.stdout.write(z.brotliCompressSync(i,{params:{[c.BROTLI_PARAM_MODE]:c.BROTLI_MODE_FONT,[c.BROTLI_PARAM_QUALITY]:11,[c.BROTLI_PARAM_LGWIN]:22,[c.BROTLI_PARAM_SIZE_HINT]:i.length}}))})"],
            input=data, capture_output=True, check=True).stdout
        sys.modules["brotli"] = stand_in


def fonts():
    """The interface's own typefaces, packed for the web. Those that stand in capitals have the middle of a line where the
    middle of a capital is (theirs is a tenth of the letters' size higher), so that they sit in the middle of a button."""
    brotli_there()
    from fontTools.ttLib import TTFont
    for name in FACES:
        font = TTFont(UI / "fonts" / f"SofiaSans-{name.capitalize()}.ttf", recalcTimestamp=False)
        if name in ("label", "name", "title"):
            line, capital = font["hhea"], font["OS/2"]
            whole = line.ascent - line.descent
            up = (whole + capital.sCapHeight) // 2
            line.ascent = capital.sTypoAscender = capital.usWinAscent = up
            line.descent = capital.sTypoDescender = up - whole
            capital.usWinDescent = whole - up
        font.flavor = "woff2"
        out = io.BytesIO()
        font.save(out)
        write(OUT / "web" / "fonts" / f"ta-{name}.woff2", out.getvalue())
    write(OUT / "web" / "fonts" / "OFL.txt", (UI / "fonts" / "OFL.txt").read_text(encoding="utf-8"))


# ---------------------------------------------------------------------------- the steel

def rows(*parts):
    return np.concatenate(parts, 0)


def columns(*parts):
    return np.concatenate(parts, 1)


def middle_mirrored(a, x0, x1):
    """The columns from x0 to x1 twice, the second time turned round, so that the stretch meets itself."""
    return columns(a[:, :x0], a[:, x0:x1], a[:, x0:x1][:, ::-1], a[:, x1:])


def worn():
    """How light worn metal is over 260 by 130 points, meeting itself on every side: what `ta_ui::metal::embossed` lays over
    its letters, to be multiplied with their colour. Two pixels a point."""
    wide, high = 520, 260
    x, y = np.meshgrid(np.arange(wide) + .5, np.arange(high) + .5)

    def noise(across, down, seed):
        grid = np.random.default_rng(seed).random((down, across))
        u, v = x / wide * across, y / high * down
        i, j = np.floor(u).astype(int), np.floor(v).astype(int)
        s, t = u - i, v - j
        s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
        at = lambda a, b: grid[b % down, a % across]
        return (at(i, j) * (1 - s) + at(i + 1, j) * s) * (1 - t) + (at(i, j + 1) * (1 - s) + at(i + 1, j + 1) * s) * t

    n = .52 * noise(10, 10, 61) + .30 * noise(29, 22, 62) + .18 * noise(87, 43, 63)
    k = 1 - .40 * (1 - ((n - .24) / .5).clip(0, 1))
    return Image.fromarray((np.dstack([k, k, k * (1 - .16 * (1 - k))]) * 255 + .5).astype(np.uint8), "RGB")


# What there is to know of each part to draw it at another size: where it may be cut (top, right, bottom, left: the corners
# stay as they are, the sides between them repeat), how far in from the picture's edges its own edge lies (beyond it are its
# bolts and its shade), and what it is for. In pixels of the PNG, four to a pixel of the web kit.
PARTS = {
    "frame": ((208, 208, 208, 208), (70, 110, 110, 70), "The frame round one thing: conduits with a bolted fitting at each corner. Its glass is not in it"),
    "button": ((92, 184, 140, 144), (24, 64, 72, 24), "A button: two sockets with rails between them, its glass dark. Drawn out sideways alone"),
    "slim": ((72, 104, 112, 72), (24, 56, 64, 24), "A thin rail: round a field, a picture, a small button"),
    "plate": ((36, 80, 64, 36), (24, 56, 40, 24), "A weathered plate: an order, a notice, a caption"),
    "divider-h": ((0, 120, 0, 136), None, "A bar between two bays, one over the other, with the fittings that hold it to the frame"),
    "divider-v": ((136, 0, 120, 0), None, "A bar between two bays side by side"),
    "conduit-h": (None, None, "A length of conduit, level. It repeats without a seam"),
    "conduit-v": (None, None, "A length of conduit, upright. It repeats without a seam"),
    "ring-right": (None, None, "A rod that ends in an eye: a rule's right end"),
    "ring-left": (None, None, "A rod that ends in an eye: a rule's left end"),
    "ring-down": (None, None, "A rod with an eye at its foot: what hangs from a frame hangs on two of them"),
    "joint": (None, None, "A stud: where a bar meets a conduit"),
    "socket": (None, None, "A round seat: a knob, a switch's end, a medal's place"),
    "bolt": (None, None, "A bolt"),
    "keeper": (None, None, "A square clamp: every so often along a rail, or a slider's handle"),
    "collar-h": (None, None, "A collar round a level conduit: where it is held"),
    "collar-v": (None, None, "A collar round an upright one"),
    "grip-v": (None, None, "A scroll bar's grip"),
    "lamps-green": (None, None, "Three lights that are on: what is on, chosen, under way"),
    "lamps-amber": (None, None, "Three lights: something to see to"),
    "lamps-red": (None, None, "Three lights: a problem"),
    "lamps-out": (None, None, "Three lights that are off"),
}


def steel(kit):
    """The web kit's parts, two pixels a point; and the same parts by themselves at four, for whoever builds with them
    elsewhere, with a table of what may be drawn out."""
    kit.paint(*PARTS)
    two = lambda name: smaller(kit.picture(name), 2)
    web = OUT / "web" / "steel"
    webp(web / "frame.webp", as_image(two("frame")))
    webp(web / "button.webp", as_image(middle_mirrored(two("button"), 72, 192)[:, :]))
    slim = two("slim")
    slim = middle_mirrored(slim, 36, 104)
    slim = rows(slim[:36], slim[36:64], slim[36:64][::-1], slim[64:])
    webp(web / "slim.webp", as_image(slim))
    plate = two("plate")
    face = plate[18:112, 18:640]
    face = columns(face, face[:, ::-1])
    webp(web / "plate.webp", as_image(rows(face, face[::-1])).convert("RGB"), 82)
    edge = plate.copy()
    edge[18:112, 18:640] = 0
    webp(web / "plate-edge.webp", as_image(edge))
    for name in ("divider-h", "divider-v", "conduit-h", "conduit-v", "ring-right", "ring-left", "ring-down", "joint", "socket", "bolt", "keeper"):
        webp(web / f"{name}.webp", as_image(two(name)))
    out = io.BytesIO()
    worn().save(out, "WEBP", quality=80, method=6)
    write(web / "worn.webp", out.getvalue())
    table = {}
    for name, (cut, edge, use) in PARTS.items():
        picture = as_image(kit.picture(name))
        png(OUT / "steel" / f"{name}.png", picture)
        table[name] = {"file": f"{name}.png", "size": list(picture.size), "use": use, **({"cut": list(cut)} if cut else {}), **({"edge": list(edge)} if edge else {})}
    about = ("TA Reborn's steelwork, four pixels to a pixel of the web kit. cut: how far in from the top, right, bottom and left a part may be cut, so that its corners "
             "stay as they are while the sides between them repeat. edge: how far in its own edge lies; beyond it are bolts and shade. Written by tools/design/build.py.")
    write(OUT / "steel" / "steel.json", re.sub(r"\[\s+([^\[\]{}]*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m[1]) + "]", json.dumps({"about": about, "scale": 4, "parts": table}, indent=2)) + "\n")


# ---------------------------------------------------------------------------- the logo

def copied(source, target):
    write(target, pathlib.Path(source).read_bytes())


def drawn(svg, wide):
    """An SVG drawn `wide` pixels across."""
    with tempfile.TemporaryDirectory() as folder:
        source, target = pathlib.Path(folder) / "a.svg", pathlib.Path(folder) / "a.png"
        source.write_text(svg, encoding="utf-8", newline="\n")
        subprocess.run(["resvg", "-w", str(wide), str(source), str(target)], check=True, stdout=subprocess.DEVNULL)
        return Image.open(target).convert("RGBA")


def flat_logos():
    """The flat cut as drawings: for dark and light grounds, with its last letter still being built; and whole, in the one
    colour of the text beside it."""
    sys.path.insert(0, str(ROOT / "tools" / "branding"))
    import logo as cut
    stands, lattice, _, _ = cut.lockup()
    head, inner = stands[:stands.index("</defs>") + 7], lambda svg: svg[svg.index("</defs>") + 7:-len("</svg>")]
    in_cream, in_ink = "#%02x%02x%02x" % dict((n, c) for n, c, _ in colours())["cream"], "#22251f"
    page = lambda what, *parts: head.replace("<defs>", f"<title>Total Annihilation Reborn</title><desc>{what}</desc><defs>") + "".join(parts) + "</svg>\n"
    built = lambda ink, green, bright: (inner(stands).replace("#fff", ink), inner(lattice).replace(cut.GREEN, green).replace(cut.BRIGHT, bright))
    return {
        "logo-flat": page("On dark grounds", *built(in_cream, cut.GREEN, cut.BRIGHT)),
        "logo-flat-light": page("On light grounds", *built(in_ink, "#0f8f22", "#0f8f22")),
        "logo-one-colour": page("In one colour, that of the text round it", inner(stands).replace(' clip-path="url(#a)"', "").replace("#fff", "currentColor")),
    }


def one_colour_emblem():
    corners = lambda r: " ".join(f"{50 + r * np.cos(np.radians(-90 + 60 * k)):.2f},{50 + r * np.sin(np.radians(-90 + 60 * k)):.2f}" for k in range(6))
    chevron = lambda y: f"M50 {y}L71 {y + 15}V{y + 26}L50 {y + 11}L29 {y + 26}V{y + 15}Z"
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><title>TA Reborn</title><desc>In one colour, that of the text round it</desc>'
            f'<polygon points="{corners(45)}" fill="none" stroke="currentColor" stroke-width="6.4"/><path d="{chevron(26)}{chevron(46)}" fill="currentColor"/></svg>\n')


def logo(kit):
    at = OUT / "logo"
    great = Image.open(kit.file("logo")).convert("RGBA")
    webp(at / "logo.webp", great)
    for name, wide in (("logo", 2048), ("logo-1024", 1024), ("logo-512", 512)):
        a = np.asarray(great, np.float32) / 255
        png(at / f"{name}.png", great if wide == great.width else as_image(smaller(np.dstack([a[..., :3] * a[..., 3:], a[..., 3]]), great.width // wide)))
    png(at / "logo-flat.png", Image.open(kit.file("logo-flat")).convert("RGBA"))
    for name, svg in flat_logos().items():
        write(at / f"{name}.svg", svg)
        if name == "logo-flat-light":
            png(at / f"{name}.png", drawn(svg, 1032))
        if name == "logo-one-colour":
            png(at / "logo-black.png", drawn(svg, 1032))
            png(at / "logo-white.png", drawn(svg.replace("currentColor", "#fff"), 1032))
    copied(ROOT / "branding" / "emblem.svg", at / "emblem.svg")
    copied(ROOT / "branding" / "emblem-512.png", at / "emblem-512.png")
    copied(ROOT / "branding" / "emblem-32.png", at / "favicon.png")
    write(at / "emblem-one-colour.svg", one_colour_emblem())


# ---------------------------------------------------------------------------- pictures

def pictures(kit, launcher_tests):
    """The hall, and our own land: maps on the war room's table (pictures.toml beside this), and the launcher's posters."""
    at = OUT / "pictures"
    for name in ("hall", "hall-upright", "logo-hall"):
        jpeg(at / f"{name}.jpg", Image.open(kit.file(name)), 80)
    for name, size in (("hall", (2560, 1440)), ("hall-upright", (1080, 1920))):
        webp(OUT / "web" / f"{name}.webp", Image.open(kit.file(name)).convert("RGB").resize(size, Image.Resampling.LANCZOS), 84)
    if not launcher_tests:
        sys.path.insert(0, str(ROOT / "tools" / "launcher"))
        from posters import test_program
        launcher_tests = test_program("ta_launcher")
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([launcher_tests, "bake_the_table_posters", "--ignored"], check=True, cwd=ROOT / "apps" / "ta_launcher", stdout=subprocess.DEVNULL,
                       env=os.environ | {"TA_POSTERS": str(HERE / "pictures.toml"), "TA_POSTERS_OUT": folder, "TA_POSTERS_SIZE": "1920x1080"})
        for file in sorted(pathlib.Path(folder).glob("*.png")):
            jpeg(at / f"{file.stem}.jpg", Image.open(file))
    for name in ("skirmish", "campaign", "scenarios", "conquest", "multiplayer", "orbit"):
        copied(ROOT / "apps" / "ta_launcher" / "posters" / f"{name}.jpg", at / f"{name}.jpg")


# ---------------------------------------------------------------------------- the templates without their words, and films

FRAMES = {"frame-16x9": (1920, 1080), "frame-4x3": (1440, 1080), "frame-1x1": (1080, 1080), "frame-9x16": (1080, 1920)}


def rendered(template, **how):
    """A template of design/video as a picture."""
    sys.path.insert(0, str(OUT / "video"))
    from render import render
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "a.png"
        render(template, file, **how)
        return Image.open(file).convert("RGBA")


def video(kit):
    at = OUT / "video" / "ready"
    for name in ("lower-third", "caption", "chapter", "versus", "upright"):
        png(at / f"{name}.png", rendered(name, blank=True))
    png(at / "thumbnail.png", rendered("thumbnail", blank=True, words={"picture": ""}))
    jpeg(at / "end-card.jpg", rendered("end-card", blank=True), 86, True)
    for name, size in FRAMES.items():
        png(at / f"{name}.png", rendered("frame", size=size, words={"title": ""}))
    kit.paint("film", "film-hall")
    film = lambda name, out, *coded: subprocess.run(["ffmpeg", "-v", "error", "-y", "-framerate", "60", "-i", str(kit.folder / name / "f_%04d.png"), *coded, str(at / out)], check=True)
    film("film", "logo-rebuilt.webm", "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-crf", "33", "-b:v", "0", "-auto-alt-ref", "0", "-row-mt", "1", "-fflags", "+bitexact", "-flags", "+bitexact")
    film("film-hall", "logo-rebuilt.mp4", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "veryslow", "-crf", "21", "-movflags", "+faststart")
    for file in ("logo-rebuilt.webm", "logo-rebuilt.mp4"):
        print(f"design/video/ready/{file}: {(at / file).stat().st_size / 1024:.0f} KB")


def social():
    at = OUT / "social"
    jpeg(at / "repository-1280x640.jpg", rendered("card", size=(1280, 640), scale=2).convert("RGB").resize((1280, 640), Image.Resampling.LANCZOS), 90, True)
    jpeg(at / "link-1200x630.jpg", rendered("card", size=(1200, 630), scale=2).convert("RGB").resize((1200, 630), Image.Resampling.LANCZOS), 90, True)
    jpeg(at / "banner-2560x1440.jpg", rendered("banner"), 86, True)
    jpeg(at / "avatar-800.jpg", rendered("avatar"), 92)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--only", default="")
    p.add_argument("--kit")
    p.add_argument("--launcher-tests")
    a = p.parse_args()
    kit = Kit(a.kit)
    parts = {"tokens": tokens, "fonts": fonts, "steel": lambda: steel(kit), "logo": lambda: logo(kit), "pictures": lambda: pictures(kit, a.launcher_tests), "video": lambda: video(kit), "social": social}
    wanted = [w for w in a.only.split(",") if w] or list(parts)
    if unknown := set(wanted) - set(parts):
        p.error(f"no such part: {', '.join(sorted(unknown))} (there are {', '.join(parts)})")
    for w in wanted:
        parts[w]()
    kit.done()


if __name__ == "__main__":
    main()
