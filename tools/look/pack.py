"""Packs what tools/look/steel.py renders for the game: the parts side by side with nothing lost between
them, their colours a JPEG and how much of each covers what is behind it a PNG of its own (a fifth of the
size of one PNG with both, and no difference to be seen at half the size it is ever drawn at).

    python tools/look/pack.py <folder with steel.png and steel.txt> [--out crates/ta_ui/steel]"""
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


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("folder")
    ask.add_argument("--out", default="crates/ta_ui/steel")
    a = ask.parse_args()
    lines = open(os.path.join(a.folder, "steel.txt"), encoding="utf-8").read().splitlines()
    scale = next(int(l.split()[1]) for l in lines if l.startswith("scale"))
    rows = {l.split()[0]: [int(v) for v in l.split()[1:]] for l in lines if l and not l.startswith(("#", "scale"))}
    sheet = Image.open(os.path.join(a.folder, "steel.png")).convert("RGBA")
    sizes = {n: (r[2], r[3]) for n, r in rows.items()}
    widest = max(w for w, _ in sizes.values()) + GAP
    best = min((shelves(sizes, w) + (w,) for w in range(widest, 560, 4)), key=lambda s: (s[1] * s[2], s[2]))
    at, height, width = best
    out = Image.new("RGBA", (width * scale, height * scale), (0, 0, 0, 0))
    table = [f"# Written by tools/look/pack.py: a part, its cell (x y width height) and its anchor in it, in points.", f"scale {scale}"]
    for name in sorted(rows):
        x, y, w, h, ax, ay = rows[name]
        cell = np.array(sheet.crop((x * scale, y * scale, (x + w) * scale, (y + h) * scale)))
        if name in OPEN:
            left, top, right, bottom = OPEN[name]
            inside = cell[(ay + top) * scale:(ay + bottom) * scale, (ax + left) * scale:(ax + right) * scale]
            inside[(inside[..., :3].max(-1) < 12) & (inside[..., 3] < 247)] = 0
        out.paste(Image.fromarray(cell), (at[name][0] * scale, at[name][1] * scale))
        table.append(" ".join(str(v) for v in (name, *at[name], w, h, ax, ay)))
    # Where nothing is, the colour of what is nearest: the JPEG has no hard edge to ring at.
    rgba = np.asarray(out, np.float32)
    alpha = rgba[..., 3:] / 255
    colour, cover = rgba[..., :3] * alpha, alpha
    for r in (2, 6, 18, 60):
        far = np.stack([np.asarray(Image.fromarray(np.clip(c, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), np.float32) for c in np.moveaxis(colour, -1, 0)], -1)
        near = np.asarray(Image.fromarray((np.clip(cover[..., 0], 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), np.float32)[..., None] / 255
        hole = np.clip(1 - cover * 4, 0, 1)
        colour, cover = colour + hole * far, np.clip(cover + hole * near, 0, 1)
    solid = np.clip(np.where(cover > .004, colour / np.maximum(cover, .004), 40), 0, 255)
    os.makedirs(a.out, exist_ok=True)
    Image.fromarray(solid.astype(np.uint8)).save(os.path.join(a.out, "steel.jpg"), quality=90, subsampling=0, optimize=True)
    out.getchannel("A").save(os.path.join(a.out, "steel_cover.png"), optimize=True)
    open(os.path.join(a.out, "steel.txt"), "w", encoding="utf-8", newline="\n").write("\n".join(table) + "\n")
    print(len(rows), "parts in", width, "x", height, "points;", ", ".join(f"{n} {os.path.getsize(os.path.join(a.out, n)) // 1024} KB" for n in ("steel.jpg", "steel_cover.png")))


main()
