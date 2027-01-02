"""Draws the surfaces of TA Reborn's own city buildings (original art; the models: city.py): concrete, masonry,
plating, rubble and steel as reliefs, and the sheet of their windows' panes.

The reliefs hold no colour, as the rocks' does not (textures.py's `rock`): red how light it is there (0.5 as its
colour), green and blue its slope along u and v (0.5 level, `SLOPE` at either end), all linear once read; alpha how
stained it is (rust on plating and steel, soot and damp on stone). The panes: red how light their glass or their frame
is, green how much of it is glass, blue how bright a lamp behind it shows through (all linear), alpha 0 where it is
broken out.

    python tools/features/city_textures.py [--out crates/ta_render/features/city] [--preview <dir>] [--only masonry]

then `oxipng -o 3` them.
"""
import argparse
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "terrain"))
import stone  # noqa: E402  (slabs, stones and cracks on a torus)

N = stone.N
XS, YS = stone.XS, stone.YS
SLOPE = 1.6  # (`CITY_SLOPE` in city.wgsl)


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def encoded(linear):
    """What an sRGB texture must hold for the shader to read `linear` (0..1)."""
    c = np.clip(linear, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055)


def relief(h, light, stain, deep=1.0):
    """A relief's texels from its height (texels), how light its surface is and how stained."""
    u, v = stone.slope(h)
    steep = np.maximum(np.hypot(u, v) / (SLOPE * 0.98), 1.0)
    light = light * (0.35 + 0.65 * stone.occlusion(h * deep))
    light = light / light.mean()
    return np.dstack([encoded(light * 0.5), encoded(u / steep / SLOPE * 0.5 + 0.5), encoded(v / steep / SLOPE * 0.5 + 0.5), np.clip(stain, 0, 1)])


def running(r, source, length, wander=0.0):
    """What runs down the wall from `source` (0..1), fading over `length` texels: rust, damp, soot."""
    out = np.zeros((N, N))
    col = source.copy()
    fade = 0.5 ** (1.0 / (length * (0.35 + 1.3 * stone.blur(r.random((N, N)), 2.0) * 1.0 + 0.3 * r.random((1, N)))))
    for _ in range(3):  # (Round the torus until it has settled.)
        for y in range(N):
            col_y = np.maximum(source[y], col[y - 1] * fade[y])
            col[y] = col_y
            out[y] = np.maximum(out[y], col_y)
    return stone.blur(out, 1.1)


def grooves(at, width):
    """How deep in a groove (0..1) a texel `at` texels from its middle is."""
    return 1.0 - smoothstep(width * 0.5, width * 0.5 + 1.6, np.abs(at))


def craters(r, h, count, size):
    """Shrapnel's marks: pits with a broken rim. What of it is fresh (0..1)."""
    fresh = np.zeros((N, N))
    for _ in range(count):
        a = size[0] * (size[1] / size[0]) ** (r.random() ** 2.2)
        cx, cy = r.uniform(0, N, 2)
        at, dy, dx = stone.around(cx, cy, int(np.ceil(a * 1.7 + 2)))
        th = np.arctan2(dy, dx)
        ph = r.uniform(0, 6.28, 3)
        d = np.hypot(dx, dy) / (a * (1 + 0.14 * np.sin(3 * th + ph[0]) + 0.10 * np.sin(5 * th + ph[1]) + 0.07 * np.sin(9 * th + ph[2])))
        pit = np.clip(1 - d * d, 0, 1)
        h[at] -= pit * a * 0.55
        fresh[at] = np.maximum(fresh[at], smoothstep(1.15, 0.8, d))
    return fresh


def concrete():
    """Concrete cast in panels (16 units by 8), its joints, the holes of its ties, cracks, pits and places where it has
    come off its steel; damp run down from the joints."""
    r = np.random.default_rng(2101)
    h = stone.fbm(r, 5, 5, 0.55) * 2.2 + stone.fbm(r, 3, 60, 0.7) * 0.8
    tone = np.zeros((N, N))
    joint = np.zeros((N, N))
    ties = np.zeros((N, N))
    for j in range(8):
        y0 = j * 64
        shift = (0, 64)[j % 2] + int(r.integers(-4, 5))
        joint = np.maximum(joint, grooves(stone.wrap(YS - y0), 2.6))
        row = (YS >= y0) & (YS < y0 + 64)
        for i in range(4):
            x0 = (i * 128 + shift) % N
            joint = np.maximum(joint, grooves(stone.wrap(XS - x0), 2.4) * row)
            panel = row & (((XS - x0) % N) < 128)
            tone[panel] = r.normal(0, 0.75)
            h[panel] += r.normal(0, 0.55) + (((XS[panel] - x0) % N) - 64) * r.normal(0, 0.006) + (YS[panel] - y0 - 32) * r.normal(0, 0.010)
            for dx in (32, 96):
                ties = np.maximum(ties, 1 - smoothstep(2.2, 3.8, np.hypot(stone.wrap(XS - x0 - dx), YS - y0 - 32)))
    # The boards it was cast in: their grain along it.
    boards = np.repeat(r.normal(0, 1, N // 16), 16)[:, None]
    grain = stone.blur(r.normal(0, 1, (N, N)), 0.6)
    grain = (np.roll(grain, 1, 1) + np.roll(grain, 2, 1) + np.roll(grain, 3, 1) + grain) * 0.5
    h = h + boards * 0.22 + grain * 0.35 - joint * 3.4 - ties * 4.2
    # Where it has come off: a broken ledge, the stones in it, and its steel.
    off = smoothstep(0.34, 0.40, stone.fbm(r, 5, 4, 0.6) + 0.10 * stone.fbm(r, 2, 40))
    bed, none = np.zeros((N, N)), np.zeros((N, N))
    stone.stones(r, bed, none, 1500, (2.0, 6.5), 0.7, bury=0.3, tonal=0.0)
    h = h * (1 - off) + off * (bed * 0.9 - 7.0 + stone.fbm(r, 3, 20) * 2.0)
    bars = np.maximum(grooves(((XS + 5) % 42.67) - 21.3, 2.2), grooves(((YS + 11) % 51.2) - 25.6, 2.2)) * off * (stone.fbm(r, 2, 8) > -0.2)
    h = h + bars * 3.5
    crack = stone.cracks(r, 2, 0.9, 190, fork=0.3, wander=0.6)
    hair = stone.cracks(r, 6, 0.4, 110, fork=0.2, wander=0.6)
    h = h - crack * 1.8 - hair * 0.7
    fresh = craters(r, h, 46, (2.5, 15.0))
    damp = running(r, np.clip(joint * (stone.fbm(r, 3, 12) > 0.1) * 0.8 + ties * 0.7 + bars * 1.0, 0, 1), 46.0)
    cloud = smoothstep(-0.1, 0.5, stone.fbm(r, 5, 3, 0.6))
    light = (1.0 + 0.085 * tone + 0.05 * stone.fbm(r, 4, 24) + 0.05 * grain + 0.16 * fresh - 0.10 * off) * (1 - 0.28 * joint) * (1 - 0.25 * crack) * (1 - 0.4 * ties)
    return relief(h, light, 0.22 * cloud + 0.8 * damp * (0.5 + 0.5 * cloud) + 0.95 * bars + 0.25 * off * (1 - bars), deep=1.1)


def masonry():
    """Great blocks in courses (10 units high), set close, each its own: its face a little out of true, a corner knocked
    off, some gone in; and where the weather and the war have had them, no face left at all."""
    r = np.random.default_rng(2102)
    h, tone, joint = np.zeros((N, N)), np.zeros((N, N)), np.zeros((N, N))
    gone = np.zeros((N, N))
    rough = stone.fbm(r, 4, 22, 0.65)
    y = 0
    for j, t in enumerate((70, 58, 66, 62, 60, 72, 58, 66)):
        x = int(r.integers(0, 90))
        end = x + N
        widths = []
        left = N
        while left > 0:
            w = int(r.choice([82, 100, 118, 136, 64]))
            if left - w < 60:
                w = left
            widths.append(w)
            left -= w
        for w in widths:
            X, Y = (XS - x) % N, YS - y
            inn = (X < w) & (Y >= 0) & (Y < t)
            e = np.minimum(np.minimum(X, w - 1 - X), np.minimum(Y, t - 1 - Y))[inn]
            # (Its corners knocked off more than its sides.)
            cx, cy = np.minimum(X, w - 1 - X)[inn], np.minimum(Y, t - 1 - Y)[inn]
            k = r.uniform(0.0, 1.0, 4) ** 3 * 26.0
            kx, ky = (X[inn] > w / 2).astype(int), (Y[inn] > t / 2).astype(int)
            e = np.minimum(e, (cx + cy - k[kx + 2 * ky]) * 0.7) + rough[inn] * 2.4
            face = r.normal(0, 1.5)
            if r.random() < 0.06:
                face -= 9.0
                gone[inn] = 1.0
            z = face + (X[inn] - w / 2) * r.normal(0, 0.018) + (Y[inn] - t / 2) * r.normal(0, 0.03)
            z = z - 4.2 * (1 - smoothstep(-0.4, 3.4, e)) ** 1.3
            h[inn] = z
            joint[inn] = 1 - smoothstep(-0.2, 1.7, e)
            tone[inn] = r.normal(0, 1)
            x = (x + w) % N
        y += t
    h = h + rough * 2.0 + stone.fbm(r, 3, 70, 0.7) * 0.9
    worn = smoothstep(0.20, 0.30, stone.fbm(r, 5, 5, 0.6))
    h = h * (1 - 0.8 * worn) + worn * (stone.fbm(r, 5, 14, 0.62) * 9.0 - 4.0)
    joint = joint * (1 - 0.75 * worn)
    crack = stone.cracks(r, 2, 0.8, 150, fork=0.3, wander=0.6)
    h = h - crack * 1.8
    fresh = craters(r, h, 34, (2.5, 13.0))
    damp = running(r, joint * (stone.fbm(r, 4, 8) > 0.12) * 0.7, 40.0)
    cloud = smoothstep(-0.15, 0.5, stone.fbm(r, 5, 3, 0.6))
    light = (1.0 + 0.10 * tone * (1 - worn) + 0.10 * rough + 0.15 * fresh - 0.30 * gone + 0.05 * worn) * (1 - 0.26 * joint) * (1 - 0.25 * crack)
    return relief(h, light, 0.3 * cloud + 0.7 * damp + 0.1 * worn, deep=1.0)


def plating():
    """Sheets of plate (16 units by 21), each lapped over the one under it, riveted along its edges, dented, rusting
    from its seams."""
    r = np.random.default_rng(2103)
    h = np.zeros((N, N))
    tone, seam, rivet = np.zeros((N, N)), np.zeros((N, N)), np.zeros((N, N))
    hp, wp = N // 4, N // 3
    for j in range(4):
        shift = int(r.integers(0, wp))
        for i in range(3):
            x0, y0, w = (i * wp + shift) % N, j * hp, wp if i < 2 else N - 2 * wp
            X, Y = (XS - x0) % N, YS - y0
            inn = (X < w) & (Y >= 0) & (Y < hp)
            lap = 1.6 + r.uniform(-0.3, 0.6)
            z = lap * Y / hp * 1.8 + (X - w / 2) * r.normal(0, 0.006)
            # (Buckled between its rivets.)
            z = z + np.sin(X / w * np.pi) * np.sin(np.clip(Y / hp, 0, 1) * np.pi) * r.normal(0.4, 1.4)
            h[inn] = z[inn]
            tone[inn] = r.normal(0, 1)
            edge = np.minimum(np.minimum(X, w - 1 - X), np.minimum(Y, hp - 1 - Y))
            seam[inn] = np.maximum(seam[inn], (1 - smoothstep(0.3, 2.2, edge))[inn])
            for side in range(4):
                n = (w if side < 2 else hp) // 17
                for k in range(n):
                    q = (k + 0.5) / n
                    px, py = ((q * w, 8), (q * w, hp - 8), (8, q * hp), (w - 8, q * hp))[side]
                    if r.random() < 0.05:
                        continue
                    d = np.hypot(stone.wrap(XS - x0 - px), YS - y0 - py)
                    rivet = np.maximum(rivet, np.sqrt(np.clip(1 - (d / 3.1) ** 2, 0, 1)))
    dents = stone.fbm(r, 3, 6, 0.6)
    h = h + rivet * 2.1 - seam * 1.8 + dents * 3.2
    hole = craters(r, h, 20, (2.0, 9.0))
    source = np.clip(seam * (stone.fbm(r, 4, 9) > 0.0) * 0.9 + rivet * (stone.fbm(r, 3, 14) > 0.22) * 0.8 + hole * 0.9, 0, 1)
    rust = running(r, source, 44.0)
    bloom = smoothstep(0.16, 0.5, stone.fbm(r, 5, 5, 0.62))
    scratch = stone.blur(r.normal(0, 1, (N, N)), 0.5)
    light = (1.0 + 0.10 * tone + 0.05 * scratch + 0.10 * rivet + 0.06 * stone.fbm(r, 4, 20)) * (1 - 0.5 * seam) * (1 - 0.25 * hole)
    soot = smoothstep(-0.2, 0.45, stone.fbm(r, 5, 3, 0.62))
    return relief(h, light, 0.14 + 0.28 * soot + 0.72 * rust + 0.6 * bloom * (0.6 + 0.4 * stone.fbm(r, 3, 40)), deep=1.2)


def rubble():
    """What a wall leaves: blocks and stones of it lying in their own dust, here and there steel."""
    r = np.random.default_rng(2104)
    h = stone.fbm(r, 4, 5, 0.6) * 14.0
    tone = stone.fbm(r, 3, 6) * 0.5
    stone.stones(r, h, tone, 120, (16, 44), 0.55, squash=(0.45, 0.95), bury=0.3, angular=0.95)
    stone.stones(r, h, tone, 420, (6, 17), 0.7, squash=(0.45, 1.0), bury=0.3, angular=0.9)
    stone.stones(r, h, tone, 1500, (2, 6), 0.8, bury=0.3, angular=0.6)
    h = stone.blur(h, 0.7) + stone.fbm(r, 3, 60, 0.7) * 1.0
    light = 1.0 + 0.16 * np.tanh(tone) + 0.07 * stone.fbm(r, 3, 50)
    return relief(h, light, 0.25 * smoothstep(0.0, 0.5, stone.fbm(r, 4, 5)) + 0.3 * (tone > 1.2), deep=1.0)


def steel():
    """A girder's steel: its old paint flaking off the rust, scaled and pitted."""
    r = np.random.default_rng(2105)
    flake = smoothstep(-0.06, 0.02, stone.fbm(r, 6, 6, 0.66))
    h = flake * 1.6 + stone.fbm(r, 4, 12, 0.6) * 2.6 + stone.fbm(r, 3, 64, 0.8) * 1.3 * (1 - flake)
    pits = craters(r, h, 90, (1.5, 5.0))
    light = (1.0 + 0.16 * stone.fbm(r, 4, 16) + 0.07 * stone.fbm(r, 3, 80)) * (1 - 0.3 * pits) * np.where(flake > 0.5, 1.0, 1.08)
    return relief(h, light, (1 - flake) * 0.9 + 0.1 + 0.2 * pits, deep=1.0)


CELL = N // 4


def panes():
    """The sheet of panes, a cell each (four across of each row): windows of four lights; strips of glass; tall slots;
    and windows blown out, or the dark of a doorway."""
    r = np.random.default_rng(2106)
    light, glass, lamp, whole = np.zeros((N, N)), np.zeros((N, N)), np.zeros((N, N)), np.ones((N, N))
    dirt = stone.fbm(r, 5, 10, 0.6)
    for row in range(4):
        for col in range(4):
            s = (slice(row * CELL, (row + 1) * CELL), slice(col * CELL, (col + 1) * CELL))
            x, y = (XS[s] - col * CELL) / CELL, (YS[s] - row * CELL) / CELL
            edge = np.minimum(np.minimum(x, 1 - x), np.minimum(y, 1 - y))
            if row == 0:
                bars = np.minimum.reduce([edge - 0.055, np.abs(x - 0.5) - 0.022, np.abs(y - (0.36 if col % 2 else 0.5)) - 0.022])
                cells = (x > 0.5).astype(int) + 2 * (y > (0.36 if col % 2 else 0.5)).astype(int)
            elif row == 1:
                n = (5, 4, 6, 3)[col]
                bars = np.minimum.reduce([edge - 0.05, np.abs(((x * n + 0.5) % 1.0) - 0.5) / n - 0.012, np.abs(y - 0.5) - (0.016 if col % 2 else -1.0)])
                cells = np.minimum((x * n).astype(int), n - 1) + n * (y > 0.5).astype(int) * (col % 2)
            elif row == 2:
                n = (7, 9, 6, 8)[col]
                bars = np.minimum.reduce([edge - 0.05, np.abs(((y * n + 0.5) % 1.0) - 0.5) / n - 0.008, np.abs(x - 0.5) - 0.03])
                cells = np.minimum((y * n).astype(int), n - 1) + n * (x > 0.5).astype(int)
            else:
                bars = edge - 0.04
                cells = np.zeros_like(x, int)
            g = smoothstep(0.0, 0.012, bars)
            k = r.random(64)
            shade = 0.5 + 0.35 * (k[cells % 64] - 0.5)
            light[s] = np.where(g > 0.5, shade * (0.85 + 0.3 * dirt[s]), 0.75 + 0.2 * dirt[s])
            glass[s] = g * (1 - 0.35 * smoothstep(0.0, 0.5, dirt[s]))
            # A lamp behind it: low in the room, the wall behind it lighter at the top; a blind half down here and there.
            glow = (0.55 + 0.45 * smoothstep(1.0, 0.1, y)) * (0.75 + 0.5 * (k[(cells + 17) % 64] - 0.5))
            if row == 0 and col in (1, 3):
                glow = np.where(y < (0.42, 0.3)[col // 2], glow * 0.45, glow)
            lamp[s] = g * glow
            if row == 3:
                # Blown out: splinters left along its edges, nothing behind.
                th = np.arctan2(y - 0.5, x - 0.5)
                jag = 0.055 + 0.10 * np.abs(((th * (5 + col) / 6.283 * 2 + k[col]) % 1.0) - 0.5) * 2 * (0.4 + k[(np.floor(th * (5 + col) / 3.1416).astype(int) + 20) % 64])
                hole = smoothstep(jag - 0.006, jag + 0.006, edge)
                light[s] = np.where(hole > 0.5, 0.10 + 0.06 * dirt[s], light[s])
                glass[s] = glass[s] * (1 - hole)
                whole[s] = 1 - hole
                lamp[s] = 0.0
    return np.dstack([encoded(np.clip(light, 0, 1)), encoded(glass), encoded(np.clip(lamp, 0, 1)), whole])


LAYERS = [("concrete", concrete), ("masonry", masonry), ("plating", plating), ("rubble", rubble), ("steel", steel), ("panes", panes)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(HERE, "..", "..", "crates", "ta_render", "features", "city"))
    ap.add_argument("--preview")
    ap.add_argument("--only")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for name, make in LAYERS:
        if args.only and name not in args.only.split(","):
            continue
        t = np.round(np.clip(make(), 0, 1) * 255).astype(np.uint8)
        Image.fromarray(t, "RGBA").save(os.path.join(args.out, f"{name}.png"), optimize=True)
        print(name, os.path.getsize(os.path.join(args.out, f"{name}.png")) // 1024, "KB", "mean", [round(float(v), 3) for v in t.reshape(-1, 4).mean(axis=0) / 255], flush=True)
    if args.preview:
        os.makedirs(args.preview, exist_ok=True)
        preview(args.out, args.preview)


def preview(folder, out):
    """Each relief lit from the upper left, in a colour of its own, two tiles across."""
    lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    base = dict(concrete=((116, 117, 108), (66, 58, 46)), masonry=((116, 112, 102), (62, 58, 46)), plating=((120, 104, 80), (70, 44, 30)), rubble=((98, 96, 88), (70, 58, 44)), steel=((84, 86, 84), (88, 46, 26)))
    sheet = []
    for name, _ in LAYERS:
        t = np.asarray(Image.open(os.path.join(folder, f"{name}.png"))).astype(float) / 255
        rgb = lin(t[..., :3])
        if name == "panes":
            g = rgb[..., 1:2]
            c = (np.array([0.22, 0.20, 0.17]) * rgb[..., :1]) * (1 - g) + np.array([0.02, 0.035, 0.04]) * rgb[..., :1] * 2 * g
            night = c * 0.2 + np.array([1.0, 0.62, 0.26]) * rgb[..., 2:3]
            c = np.concatenate([c, night], axis=1)
        else:
            own, stain = (lin(np.array(v) / 255) for v in base[name])
            u, v = (rgb[..., 1] - 0.5) * 2 * SLOPE, (rgb[..., 2] - 0.5) * 2 * SLOPE
            n = np.dstack([-u, v, np.ones_like(u)])
            n /= np.linalg.norm(n, axis=2, keepdims=True)
            l = np.array([-0.5, 0.62, 0.6]) / np.linalg.norm([-0.5, 0.62, 0.6])
            a = t[..., 3:4]
            c = (own * (1 - a) + stain * a) * rgb[..., :1] * 2 * (0.35 + 1.5 * np.clip(n @ l, 0, 1))[..., None]
            c = np.concatenate([c, c], axis=1)
        sheet.append(np.round(encoded(c) * 255).astype(np.uint8))
    rows = [np.concatenate(sheet[i:i + 2], axis=1) for i in range(0, len(sheet), 2)]
    Image.fromarray(np.concatenate(rows, axis=0)).save(os.path.join(out, "city_surfaces.jpg"), quality=92)


if __name__ == "__main__":
    main()
