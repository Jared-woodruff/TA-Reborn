"""Packs what tools/look/steel.py renders for the game: the parts side by side with nothing lost between
them, their colours a JPEG and how much of each covers what is behind it a PNG of its own (a fifth of the
size of one PNG with both, and no difference to be seen at half the size it is ever drawn at).

    python tools/look/pack.py <folder with steel.png and steel.txt> [--out crates/ta_ui/steel]
    python tools/look/pack.py <folder> --season christmas|newyear|halloween [--out crates/ta_ui/seasons]

(A season's: what `tools/look/seasons.py` renders, its sheet, the logo in its dress, and what the lamps of each add.)"""
import argparse
import os

import numpy as np
from PIL import Image, ImageFilter

GAP = 2     # points between two parts
# Where glass shows through a part (from its anchor, points: left, top, right, bottom): the shade on that is the
# game's own (`Works::glass`), so what shadow falls there is left out.
OPEN = {"button": (15, 8, 165, 40), "slim": (5, 5, 87, 47)}


def shelves(parts, width):
    """The parts set in a sheet `width` wide: each where it leaves the sheet lowest. (name -> x, y), height."""
    tops = [0] * width      # how far down the sheet is taken, a point at a time
    at = {}
    for name, (w, h) in sorted(parts.items(), key=lambda p: (-p[1][1], -p[1][0], p[0])):
        w, h = w + GAP, h + GAP
        y, x = min((max(tops[x:x + w]), x) for x in range(width - w + 1))
        tops[x:x + w] = [y + h] * w
        at[name] = (x, y)
    return at, max(tops)


def filled(rgba):
    """A picture's colours, where nothing is that of what is nearest: a JPEG has no hard edge to ring at there."""
    alpha = rgba[..., 3:] / 255
    colour, cover = rgba[..., :3] * alpha, alpha
    for r in (2, 6, 18, 60):
        far = np.stack([np.asarray(Image.fromarray(np.clip(c, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), np.float32) for c in np.moveaxis(colour, -1, 0)], -1)
        near = np.asarray(Image.fromarray((np.clip(cover[..., 0], 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), np.float32)[..., None] / 255
        hole = np.clip(1 - cover * 4, 0, 1)
        colour, cover = colour + hole * far, np.clip(cover + hole * near, 0, 1)
    return np.clip(np.where(cover > .004, colour / np.maximum(cover, .004), 40), 0, 255).astype(np.uint8)


def table_of(path):
    """Its scale, and each part's cell and anchor."""
    lines = open(path, encoding="utf-8").read().splitlines()
    scale = next(int(l.split()[1]) for l in lines if l.startswith("scale"))
    return scale, {l.split()[0]: [int(v) for v in l.split()[1:]] for l in lines if l and not l.startswith(("#", "scale"))}


def written(out, name, rgba, light=None, quality=90):
    """`rgba` as its colours and what it hides, and what its lamps add (`light`), in the folder `out`."""
    os.makedirs(out, exist_ok=True)
    files = [name + ".jpg", name + "_cover.png"]
    Image.fromarray(filled(rgba)).save(os.path.join(out, files[0]), quality=quality, subsampling=0 if quality >= 90 else 2, optimize=True)
    Image.fromarray(rgba[..., 3].astype(np.uint8)).save(os.path.join(out, files[1]), optimize=True)
    if light is not None:
        files.append(name + "_light.jpg")
        Image.fromarray(np.clip(light - 2, 0, 255).astype(np.uint8)).save(os.path.join(out, files[2]), quality=82, optimize=True)
    return ", ".join(f"{n} {os.path.getsize(os.path.join(out, n)) // 1024} KB" for n in files)


def sheet(folder, name, out, seasonal=False):
    """The parts `<name>.txt` lists in `<name>.png`, close beside each other."""
    scale, rows = table_of(os.path.join(folder, name + ".txt"))
    whole = Image.open(os.path.join(folder, name + ".png")).convert("RGBA")
    burning = os.path.join(folder, name + "_light.png")
    burning = Image.open(burning).convert("RGB") if os.path.exists(burning) else None
    sizes = {n: (r[2], r[3]) for n, r in rows.items()}
    widest = max(w for w, _ in sizes.values()) + GAP
    best = min((shelves(sizes, w) + (w,) for w in range(widest, 560, 4)), key=lambda s: (s[1] * s[2], s[2]))
    at, height, width = best
    into = Image.new("RGBA", (width * scale, height * scale), (0, 0, 0, 0))
    light = Image.new("RGB", into.size) if burning else None
    table = ["# Written by tools/look/pack.py: a part, its cell (x y width height) and its anchor in it, in points.", f"scale {scale}"]
    for part in sorted(rows):
        x, y, w, h, ax, ay = rows[part]
        place, to = (x * scale, y * scale, (x + w) * scale, (y + h) * scale), (at[part][0] * scale, at[part][1] * scale)
        cell = np.array(whole.crop(place))
        far = lambda n, over: np.clip(np.minimum(np.arange(n) + .5, n - .5 - np.arange(n)) / (over * scale), 0, 1)
        if seasonal and part not in TILES:
            # (A shadow runs out before its cell does.)
            soft = np.minimum(far(cell.shape[0], 9)[:, None], far(cell.shape[1], 9)[None])
            shadow = np.clip((20 - cell[..., :3].max(-1).astype(np.float32)) / 8, 0, 1)
            cell[..., 3] = cell[..., 3] * (1 - shadow * (1 - soft * soft * (3 - 2 * soft)))
        if part in OPEN and not seasonal:
            left, top, right, bottom = OPEN[part]
            inside = cell[(ay + top) * scale:(ay + bottom) * scale, (ax + left) * scale:(ax + right) * scale]
            inside[(inside[..., :3].max(-1) < 12) & (inside[..., 3] < 247)] = 0
        into.paste(Image.fromarray(cell), to)
        if burning and part.startswith(BURN):
            # (A lamp's light runs out before its cell does. What it throws on the wall round it is made more of, not
            # what is bright already.)
            lit = np.asarray(burning.crop(place), np.float32)
            lit = lit + 1.8 * lit * np.exp(-lit / 36)
            if part.startswith("lamp_"):
                across = lambda n: (np.arange(n) + .5) / n * 2 - 1
                soft = np.clip((1 - np.hypot(across(lit.shape[0])[:, None], across(lit.shape[1])[None])) / .55, 0, 1)
            else:
                soft = np.minimum(far(lit.shape[0], 9)[:, None], far(lit.shape[1], 9)[None])
            light.paste(Image.fromarray((lit * (soft * soft * (3 - 2 * soft))[..., None]).astype(np.uint8)), to)
        table.append(" ".join(str(v) for v in (part, *at[part], w, h, ax, ay)))
    files = written(out, name, np.asarray(into, np.float32), np.asarray(light, np.float32) if light else None)
    open(os.path.join(out, name + ".txt"), "w", encoding="utf-8", newline="\n").write("\n".join(table) + "\n")
    print(name + ":", len(rows), "parts in", width, "x", height, "points;", files)


# Parts that go on where they end: nothing of them runs out before.
TILES = ("bank",)
# Parts with lamps of their own: what falls on the others is their neighbours' in the picture they were rendered in.
BURN = ("lamp_", "wreath", "candle_", "pumpkin_")

# The logo in a season's dress (tools/look/seasons.py): what is kept of its picture, in points of its page, and the pixels
# a point has there and is kept at.
DRESSED = {"great": ((130, 40, 1550, 830), 1.5, 1.5), "flat": ((0, 0, 282, 134), 4, 4)}


def season(folder, name, out):
    """A season's sheet, and the logo dressed for it."""
    sheet(folder, name, out, seasonal=True)
    for which, (box, drawn, kept) in DRESSED.items():
        def picture(more, mode):
            path = os.path.join(folder, f"{which}_{name}{more}.png")
            if not os.path.exists(path):
                return None
            im = Image.open(path).convert(mode).crop(tuple(round(v * drawn) for v in box))
            size = (round((box[2] - box[0]) * kept), round((box[3] - box[1]) * kept))
            return np.asarray(im if im.size == size else im.resize(size, Image.LANCZOS), np.float32)
        dress, light = picture("", "RGBA"), picture("_light", "RGB")
        # (Black where nothing of it burns: the game reads the same three files of each.)
        print("  ", written(out, f"{which}_{name}", dress, np.zeros_like(dress[..., :3]) if light is None else light, 86 if which == "great" else 90))


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("folder")
    ask.add_argument("--season", help="christmas, newyear or halloween, in place of the steelwork")
    ask.add_argument("--out", default=None)
    a = ask.parse_args()
    if a.season:
        season(a.folder, a.season, a.out or "crates/ta_ui/seasons")
    else:
        sheet(a.folder, "steel", a.out or "crates/ta_ui/steel")


if __name__ == "__main__":
    main()
