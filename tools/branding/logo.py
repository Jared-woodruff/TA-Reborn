"""TA Reborn's logo: TOTAL ANNIHILATION small over REBORN, in letters of its own (letters.py) cut from armour
plate, the last of them still being built by the nanolathe.

    python tools/branding/logo.py flat             # the cut for headers: crates/ta_ui/logo/lockup*
    python tools/branding/logo.py armour <work>    # the metal the large logo's letters are cut from
    (Blender: tools/branding/render.py, which see)
    python tools/branding/logo.py pack <work>      # its renders, for the game: crates/ta_ui/logo/{rebuilt,begun}*

Everything here is drawn by these scripts: no part of it is the original game's. Needs numpy, Pillow and resvg on
the PATH; then `oxipng -o 3 crates/ta_ui/logo/*.png`."""
import argparse
import math
import os
import random
import subprocess
import tempfile

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import letters

SMALL, NAME = "TOTAL ANNIHILATION", "REBORN"
OUT = "crates/ta_ui/logo"

# ---------------------------------------------------------------------------- the flat cut

# Points: the lockup as wide as in a 1600-point window, with room round it for its shadow, and pixels a point.
WIDE, ROUND, SCALE = 246, 6, 4
# Where the last letter's build line runs, in shares of the word's width: over its head, and at its foot.
BUILT = (.799, .962)
GREEN, BRIGHT = "#4dff5a", "#d8ffd6"


def lockup():
    """The flat lockup's parts as SVG, each a drawing of its own the same size: the letters that stand, the ones
    still to be built, and the lattice they are built from. And how high it is, in points."""
    whole, across = letters.layout(NAME, gap=11)
    over, small = letters.layout(SMALL, gap=62)
    k, s = WIDE / across, WIDE / small
    top = 200 * s + 200 * k * .1125
    high = top + 200 * k
    a, b = BUILT[0] * across, BUILT[1] * across
    size = (WIDE + 2 * ROUND, round(high + 2 * ROUND))
    name = f'transform="translate({ROUND} {ROUND + top:.3f}) scale({k:.6f})"'
    left = f'<clipPath id="a"><polygon points="-5,-5 {a:.1f},-5 {b:.1f},205 -5,205"/></clipPath>'
    right = f'<clipPath id="b"><polygon points="{a:.1f},0 {across + 5:.1f},0 {across + 5:.1f},200 {b:.1f},200"/></clipPath>'
    inside = f'<clipPath id="l"><path clip-rule="evenodd" d="{letters.path(whole)}"/></clipPath>'
    step = 21
    grid = "".join(f"M{x} 0V200" for x in range(int(a / step) * step, int(across) + step, step)) + "".join(f"M{a:.0f} {y}H{across:.0f}" for y in range(step // 2, 200, step))
    page = lambda inner: f'<svg xmlns="http://www.w3.org/2000/svg" width="{size[0]}" height="{size[1]}" viewBox="0 0 {size[0]} {size[1]}"><defs>{left}{right}{inside}</defs>{inner}</svg>'
    stands = page(f'<path transform="translate({ROUND} {ROUND}) scale({s:.6f})" fill-rule="evenodd" d="{letters.path(over)}" fill="#fff"/>'
                  f'<g {name}><path clip-path="url(#a)" fill-rule="evenodd" d="{letters.path(whole)}" fill="#fff"/></g>')
    lattice = page(f'<g {name}><g clip-path="url(#b)"><path fill-rule="evenodd" d="{letters.path(whole)}" fill="{GREEN}" fill-opacity=".14"/>'
                   f'<g clip-path="url(#l)"><path d="{grid}" stroke="{GREEN}" stroke-width="{.62 / k:.2f}" stroke-opacity=".7" fill="none"/></g>'
                   f'<path d="{letters.path(whole)}" fill="none" stroke="{GREEN}" stroke-width="{1.1 / k:.2f}"/></g>'
                   f'<path d="M{a:.1f} 0L{b:.1f} 200" stroke="{BRIGHT}" stroke-width="{1.3 / k:.2f}" clip-path="url(#l)"/></g>')
    solid = page(f'<g {name}><path clip-path="url(#b)" fill-rule="evenodd" d="{letters.path(whole)}" fill="#fff"/></g>')
    return stands, lattice, solid, size


def draw(svg, scale):
    with tempfile.TemporaryDirectory() as folder:
        source, target = os.path.join(folder, "a.svg"), os.path.join(folder, "a.png")
        with open(source, "w", encoding="utf-8", newline="\n") as f:
            f.write(svg)
        subprocess.run(["resvg", "--zoom", str(scale), source, target], check=True)
        return np.asarray(Image.open(target).convert("RGBA"), np.float32) / 255


def clouds(size, cell, seed):
    """Soft blots about `cell` pixels across."""
    w, h = size
    small = np.random.default_rng(seed).random((int(h / cell) + 3, int(w / cell) + 3)).astype(np.float32)
    grown = Image.fromarray((small * 255).astype(np.uint8)).resize((int(small.shape[1] * cell), int(small.shape[0] * cell)), Image.BICUBIC)
    return np.asarray(grown, np.float32)[:h, :w] / 255


def cream(size, k):
    """Worn cream metal, `k` pixels a point."""
    w, h = size
    m = .5 * clouds(size, 8.3 * k, 1) + .3 * clouds(size, 2.8 * k, 2) + .2 * clouds(size, max(1.0, .5 * k), 3)
    m = (m - m.min()) / (m.max() - m.min())
    t = np.clip(m * 1.35 - .05, 0, 1)[..., None]
    return (np.array([126, 124, 84], np.float32) * (1 - t) + np.array([232, 230, 190], np.float32) * t) / 255


def blurred(a, r):
    return np.asarray(Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), np.float32) / 255


def shifted(a, x, y):
    return np.pad(a, ((y, 0), (x, 0)))[:a.shape[0], :a.shape[1]]


def save(name, colour, cover, quality=92):
    """`colour` (over black, as much of it as it covers) a JPEG, how much of what is behind it `cover`s a PNG."""
    os.makedirs(OUT, exist_ok=True)
    Image.fromarray((np.clip(colour, 0, 1) * 255 + .5).astype(np.uint8)).save(f"{OUT}/{name}.jpg", quality=quality, subsampling=0, optimize=True)
    Image.fromarray((np.clip(cover, 0, 1) * 255 + .5).astype(np.uint8)).save(f"{OUT}/{name}_cover.png", optimize=True)
    print(name, colour.shape[1], "x", colour.shape[0], *(f"{os.path.getsize(f'{OUT}/{name}{end}') // 1024} KB" for end in (".jpg", "_cover.png")))


def flat():
    stands, lattice, solid, size = lockup()
    stands, lattice, solid = (draw(svg, SCALE) for svg in (stands, lattice, solid))
    high, wide = stands.shape[:2]
    metal = cream((wide, high), SCALE)
    steel, green = stands[..., 3], lattice[..., 3]
    # A dark line and a soft shadow round it, so it reads on whatever it stands on.
    round_ = np.maximum(steel, np.maximum(green, solid[..., 3] * .5))
    dark = 1 - (1 - blurred(round_, .5 * SCALE)) * (1 - blurred(round_, 1.0 * SCALE)) * (1 - .9 * blurred(shifted(round_, SCALE, 2 * SCALE), 1.0 * SCALE))
    dark = np.clip(dark, 0, 1)
    # The last letter glows a little where it is still light.
    halo = blurred(solid[..., 3], 2.2 * SCALE) * .22
    # Plate: the light along its upper edges, its thickness in shade along the lower ones.
    thick = .55 * SCALE
    lit = np.clip(steel - shifted(steel, 0, round(thick)), 0, 1)
    under = np.clip(steel - np.pad(steel, ((0, round(thick)), (0, 0)))[round(thick):], 0, 1)
    metal = metal + (np.array([255, 253, 232], np.float32) / 255 - metal) * (.62 * lit[..., None])
    metal = metal * (1 - .52 * under[..., None])
    colour = metal * steel[..., None]
    colour = colour + (np.array([77, 255, 90], np.float32) / 255 * halo[..., None]) * (1 - steel[..., None])
    colour = lattice[..., :3] * green[..., None] + colour * (1 - green[..., None])
    cover = 1 - (1 - dark) * (1 - steel) * (1 - green)
    save("lockup", np.minimum(colour, cover[..., None]), cover)


# ---------------------------------------------------------------------------- the large one

# The armour: the page the render is laid out on (points), and pixels a point.
PAGE, FINE = (1600, 900), 2.5


def across(points):
    return abs(sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(points, points[1:] + points[:1]))) / 2


def halves(points, middle, angle):
    """A plate cut in two by a straight line through `middle`."""
    n = (math.cos(angle), math.sin(angle))
    off = [(x - middle[0]) * n[0] + (y - middle[1]) * n[1] for x, y in points]
    a, b = [], []
    for i, p in enumerate(points):
        q, d, e = points[(i + 1) % len(points)], off[i], off[(i + 1) % len(points)]
        (a if d >= 0 else b).append(p)
        if (d >= 0) != (e >= 0):
            t = d / (d - e)
            at = (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
            a.append(at)
            b.append(at)
    return a, b


def plates(chance):
    """The page cut into plates, each of a few hundredths of it."""
    w, h = PAGE
    todo, done = [[(0, 0), (w, 0), (w, h), (0, h)]], []
    while todo:
        p = todo.pop()
        if across(p) < chance.uniform(21000, 58000):
            done.append(p)
            continue
        xs, ys = [q[0] for q in p], [q[1] for q in p]
        wide, high = max(xs) - min(xs), max(ys) - min(ys)
        middle = (min(xs) + wide * chance.uniform(.34, .66), min(ys) + high * chance.uniform(.34, .66))
        angle = chance.choices([0, 90, 33, -33, 57, -57], [wide * 1.7, high * 1.7, 60, 60, 30, 30])[0]
        a, b = halves(p, middle, math.radians(angle + chance.choice((0, 0, 0, 4, -4))))
        if len(a) > 2 and len(b) > 2 and min(across(a), across(b)) > 4200:
            todo += [a, b]
        else:
            done.append(p)
    return done


def armour(folder):
    """A few large plates fitted together with straight seams, each its own tone, worn: `armour.png`, and how high it
    stands everywhere, `armour_height.png`."""
    chance, k = random.Random(11), FINE
    w, h = int(PAGE[0] * k), int(PAGE[1] * k)
    all_plates = plates(chance)
    layer = lambda v: Image.new("L", (w, h), v)
    tone, hue, seam, rivet = layer(128), layer(128), layer(0), layer(0)
    draw_tone, draw_hue, draw_seam, draw_rivet = (ImageDraw.Draw(i) for i in (tone, hue, seam, rivet))
    lean = np.zeros((h, w), np.float32)
    for p in all_plates:
        q = [(x * k, y * k) for x, y in p]
        draw_tone.polygon(q, fill=chance.randint(84, 176))
        draw_hue.polygon(q, fill=chance.randint(70, 190))
        x0, y0 = int(max(0, min(x for x, _ in q))), int(max(0, min(y for _, y in q)))
        x1, y1 = int(min(w, max(x for x, _ in q) + 1)), int(min(h, max(y for _, y in q) + 1))
        if x1 > x0 and y1 > y0:
            # (Each lies a little askew, and is a little domed.)
            here = Image.new("L", (x1 - x0, y1 - y0), 0)
            ImageDraw.Draw(here).polygon([(x - x0, y - y0) for x, y in q], fill=255)
            here = np.asarray(here) > 127
            yy, xx = np.mgrid[y0:y1, x0:x1].astype(np.float32)
            ta, tb = chance.gauss(0, 1), chance.gauss(0, 1)
            ux, uy = xx - (x0 + x1) / 2, yy - (y0 + y1) / 2
            dome = ((ux / ((x1 - x0) / 2)) ** 2 + (uy / ((y1 - y0) / 2)) ** 2) * chance.uniform(.5, 2.4)
            lean[y0:y1, x0:x1][here] = (np.clip((ux * ta + uy * tb) * .034 / k, -4, 4) - dome)[here]
        draw_seam.line(q + [q[0], q[1]], fill=255, width=int(1.7 * k), joint="curve")
        cx, cy = sum(x for x, _ in p) / len(p), sum(y for _, y in p) / len(p)
        if chance.random() < .42:
            for x, y in p:
                d = math.hypot(cx - x, cy - y)
                if d > 22:
                    rx, ry, r = (x + (cx - x) / d * 13) * k, (y + (cy - y) / d * 13) * k, 2.7 * k
                    draw_rivet.ellipse((rx - r, ry - r, rx + r, ry + r), fill=255)

    def rough(first, octaves, seed):
        out, much, total = np.zeros((h, w), np.float32), 1, 0
        for i in range(octaves):
            n = max(2, int(first * 2 ** i))
            small = np.random.default_rng(seed + i).random((n + 1, int(n * w / h) + 2)).astype(np.float32)
            out += much * np.asarray(Image.fromarray((small * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC), np.float32) / 255
            total += much
            much *= .55
        return out / total
    share = lambda i: np.asarray(i, np.float32) / 255
    soft = lambda i, r: share(i.filter(ImageFilter.GaussianBlur(r)))
    tones, hues = share(tone) - .5, share(hue) - .5
    line, near = soft(seam, .9), soft(seam, 7 * k)
    heads, round_heads = soft(rivet, 1.0), soft(rivet, 5)
    big, fine, grit = rough(3, 7, 3), rough(26, 5, 40), rough(120, 3, 70)
    streaks = (np.random.default_rng(5).random((int(h / 1.2), 160)) * 255).astype(np.uint8)
    streaks = share(Image.fromarray(streaks).resize((w, h), Image.BICUBIC))
    scratched = layer(0)
    draw = ImageDraw.Draw(scratched)
    for _ in range(520):
        x, y, angle, long = chance.uniform(0, w), chance.uniform(0, h), chance.gauss(-.6, .5), chance.expovariate(1 / 60) * k
        draw.line((x, y, x + long * math.cos(angle), y + long * math.sin(angle)), fill=chance.randint(60, 220), width=chance.choice((1, 1, 2)))
    scratched = soft(scratched, .6)

    v = np.clip(.76 + tones * .36 + (big - .5) * .52 + (fine - .5) * .10 + (streaks - .5) * .24 + (grit - .5) * .05 - near * .24 * (.4 + 1.2 * big), 0, 1)[..., None]
    rgb = lambda *c: np.array(c, np.float32)
    lo, mid, hi = rgb(62, 63, 54), rgb(186, 185, 158), rgb(255, 254, 236)
    c = np.where(v < .55, lo + (mid - lo) * (v / .55), mid + (hi - mid) * ((v - .55) / .45)) + hues[..., None] * rgb(8, 3, -10)
    over = lambda c, colour, much: c * (1 - much[..., None]) + colour * much[..., None]
    c = over(c, rgb(96, 66, 36), .55 * np.clip((rough(5, 7, 90) - .66) * 5, 0, 1) * np.clip(near * 2.4 + .1, 0, 1))
    c = over(c, rgb(18, 18, 14), .86 * line)
    worn = np.clip(soft(seam, 2.2 * k) * 2.2 - line * 1.6, 0, 1) * np.clip((rough(14, 5, 130) - .36) * 4, 0, 1)
    c += worn[..., None] * 34
    chipped = np.clip((rough(44, 4, 150) - .60) * 14, 0, 1) * np.clip(near * 3 - .25, 0, 1)
    c = over(c, rgb(48, 50, 50), .72 * chipped)
    c *= 1 - .6 * np.clip(round_heads - heads, 0, 1)[..., None]
    c += scratched[..., None] * 40 * (1 - line[..., None])
    height = .5 + (lean + tones * 1.6 + (big - .5) * 1.6 + (fine - .5) * .16 + (streaks - .5) * .10 - line * 2.6 + heads * 1.9 - scratched * .5 - chipped * .25) / 14
    os.makedirs(folder, exist_ok=True)
    Image.fromarray(np.clip(c, 0, 255).astype(np.uint8)).save(f"{folder}/armour.png")
    Image.fromarray((np.clip(height, 0, 1) * 65535).astype(np.uint16)).save(f"{folder}/armour_height.png")
    print(len(all_plates), "plates")


# How wide the large logo is kept, both its pictures cut alike to what there is on either.
KEPT = 2048


def pack(folder):
    """`rebuilt` as its colours and what it hides; `begun`, which is all light, as how bright it is (its green goes by
    that: ta_ui::logo)."""
    names = ("rebuilt", "begun")
    pictures = [Image.open(f"{folder}/{name}.png").convert("RGBA") for name in names]
    boxes = [p.getbbox() for p in pictures]
    box = tuple(f(b[k] for b in boxes) for k, f in enumerate((min, min, max, max)))
    size = (KEPT, round(KEPT * (box[3] - box[1]) / (box[2] - box[0])))
    for name, picture in zip(names, pictures):
        a = np.asarray(picture.crop(box), np.float32) / 255
        # (Made smaller as light over nothing, so that no edge takes a colour from what is not there.)
        a = np.concatenate([a[..., :3] * a[..., 3:], a[..., 3:]], axis=2)
        small = np.stack([np.asarray(Image.fromarray(a[..., k], "F").resize(size, Image.LANCZOS)) for k in range(4)], axis=2)
        if name == "begun":
            light = Image.fromarray((np.clip(small[..., 1], 0, 1) * 255).astype(np.uint8))
            light.save(f"{OUT}/begun.jpg", quality=80, optimize=True)
            continue
        cover = np.clip(small[..., 3], 0, 1)
        save(name, np.minimum(np.clip(small[..., :3], 0, 1), cover[..., None]), cover, 90)
    print("of the page", [round(v / 2, 1) for v in box])


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("what", choices=["flat", "armour", "pack"])
    ask.add_argument("work", nargs="?", help="the folder the large one is made in")
    a = ask.parse_args()
    if a.what != "flat" and not a.work:
        raise SystemExit(f"{a.what}: which folder?")
    {"flat": flat, "armour": lambda: armour(a.work), "pack": lambda: pack(a.work)}[a.what]()


if __name__ == "__main__":
    main()
