"""The wall every page hangs on: etched machine plates, original art, a tile that meets itself on all
sides (crates/ta_ui/steel/wall.jpg), the two sides' signs as they stand out of it (signs.png, light
and shade over nothing), and the same signs cast in steel, as they hang in the launcher's hall (cast.png).
Drawn by crates/ta_ui/src/steel.rs and hall.rs.

    python tools/look/wall.py [--out crates/ta_ui/steel] [--preview scratch/look]

Plain Python with numpy and Pillow. The light rakes across from the upper left, as it does on the parts
tools/look/steel.py renders."""
import argparse
import math
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SIDE = 640       # the tile's side, points
SCALE = 2        # pixels a point
N = SIDE * SCALE


def blur(a, r):
    """A soft blur that goes round the tile's edges."""
    k = max(1, int(round(r)))
    for _ in range(3):
        for axis in (0, 1):
            c = np.cumsum(np.concatenate([np.take(a, range(-k - 1, 0), axis), a, np.take(a, range(0, k), axis)], axis), axis, dtype=np.float64)
            n = a.shape[axis]
            a = ((np.take(c, range(2 * k + 1, 2 * k + 1 + n), axis) - np.take(c, range(0, n), axis)) / (2 * k + 1)).astype(np.float32)
    return a


def clouds(cells, seed, octaves=1):
    """Smooth noise, `cells` across the tile, that meets itself at the edges: 0 to 1."""
    out, amp, total = np.zeros((N, N), np.float32), 1.0, 0.0
    for o in range(octaves):
        c = cells * 2 ** o
        grid = np.random.default_rng(seed * 101 + o).random((c, c)).astype(np.float32)
        at = np.arange(N) / N * c
        i = at.astype(int)
        t = at - i
        t = (t * t * (3 - 2 * t)).astype(np.float32)
        rows = grid[i % c] * (1 - t)[:, None] + grid[(i + 1) % c] * t[:, None]
        out += amp * (rows[:, i % c] * (1 - t) + rows[:, (i + 1) % c] * t)
        total += amp
        amp *= .55
    return out / total


def relief(rng):
    """Plates on plates, mostly long and thin, on a machine's grid; then cut lines that turn at right
    angles; heights about 0."""
    h = np.zeros((N, N), np.float32)

    def add(x, y, w, t, amount):
        h[np.ix_(np.arange(y, y + t) % N, np.arange(x, x + w) % N)] += amount

    share = N * N / (3200 * 1800)
    for count, lo, hi, amp in ((260, 80, 520, .55), (1700, 20, 190, .34), (9000, 5, 54, .17)):
        for _ in range(int(count * share)):
            a = int(math.exp(rng.uniform(math.log(lo), math.log(hi))))
            b = max(3, int(a / rng.uniform(1.2, 9)))
            w, t = (a, b) if rng.random() < .62 else (b, a)
            add(int(rng.integers(0, N)) // 4 * 4, int(rng.integers(0, N)) // 4 * 4, w, t, amp * rng.uniform(-1, 1))
    for _ in range(int(1500 * share)):
        x, y = int(rng.integers(0, N)) // 8 * 8, int(rng.integers(0, N)) // 8 * 8
        t, depth, across = int(rng.integers(2, 4)), rng.uniform(.25, .7), rng.random() < .5
        for _ in range(int(rng.integers(1, 5))):
            run = int(rng.integers(2, 22)) * 8 * (1 if rng.random() < .5 else -1)
            a = min(0, run)
            if across:
                add(x + a, y, abs(run) + t, t, -depth)
                x += run
            else:
                add(x, y + a, t, abs(run) + t, -depth)
                y += run
            across = not across
    # Two seams each way, where the plates themselves meet.
    for at in (0, N * 9 // 16):
        add(at, 0, 3, N, -1.1)
        add(0, at, N, 3, -1.1)
    return np.clip(h, -3, 3)


def shade(h, deep=1.0):
    """How the raking light falls on it: about 1 on the flat, a glint on what faces it."""
    soft = .5 * h + .5 * blur(h, 1)
    gx = (np.roll(soft, -1, 1) - np.roll(soft, 1, 1)) * deep
    gy = (np.roll(soft, -1, 0) - np.roll(soft, 1, 0)) * deep
    n = np.stack([-gx, -gy, np.full_like(gx, 1.9)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    sun = np.array([-.55, -.62, .62], np.float32)
    sun /= np.linalg.norm(sun)
    facing = np.clip(n @ sun, 0, 1)
    half = sun + np.array([0, 0, 1], np.float32)
    half /= np.linalg.norm(half)
    glint = np.clip(n @ half, 0, 1) ** 26
    hollow = np.clip(1 + (soft - blur(soft, 7)) * .30, .45, 1.25)
    return (.34 + .86 * facing / sun[2]) * hollow, glint


def wall():
    rng = np.random.default_rng(1997)
    h = relief(rng)
    grit = rng.normal(0, 1, (N, N)).astype(np.float32)
    h = h + .05 * grit + .12 * (clouds(90, 5) - .5)
    light, glint = shade(h, 1.15)
    wear = .80 + .40 * clouds(4, 1, 3) * clouds(11, 2, 2) + .12 * (clouds(40, 3) - .5)
    lift = 1 + .13 * np.clip(h, -1.8, 1.6)
    tone = wear * lift * light * (1 + .06 * grit)
    # Neutral steel: the page's own light colours it (cool above, olive below).
    # (Here a little colder, there browner, as old plates are.)
    warm = (clouds(5, 21, 3) - .5)[..., None] * np.array([.26, .02, -.30], np.float32)
    rgb = tone[..., None] * np.array([34, 34.2, 35.4], np.float32) * (1 + warm)
    rust = np.clip(clouds(6, 8, 3) * clouds(18, 9, 2) - .40, 0, 1)[..., None] * 1.3
    rgb = rgb * (1 - rust) + rust * np.array([42, 30, 22], np.float32) * light[..., None]
    rgb += (glint * wear * 12)[..., None] * np.array([.92, .97, 1.0], np.float32)
    return np.clip(rgb, 0, 255).astype(np.uint8)


def _arc(cx, cy, r, a0, a1, n=20, ry=None):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cy + (ry or r) * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


# The two sides' signs as TA Reborn draws them (crates/ta_ui/src/faction.rs), cut from plate: the Arm's
# diamond between split wings, the Core's domed helmet over its chevron. 720 units across.
ARM = [
    [(365, 185), (470, 345), (365, 500), (262, 345)],
    [(330, 95), (355, 130), (228, 322), (45, 322), (10, 285), (213, 285)],
    [(400, 95), (375, 130), (502, 322), (685, 322), (720, 285), (517, 285)],
    [(10, 397), (45, 360), (232, 360), (365, 555), (497, 360), (685, 360), (720, 397), (545, 397), (365, 680), (185, 397)],
]
CORE = [
    [(303, 165), (532, 382), (465, 655), (447, 480), (303, 338), (159, 480), (141, 655), (74, 382)],
    [(268, 152), (108, 303)] + _arc(303, 330, 205, 190, 254, 14),
    [(338, 152), (498, 303)] + _arc(303, 330, 205, -10, -74, 14),
    [(303, 372), (425, 490)] + _arc(303, 470, 122, 12, 168, 14, 62) + [(181, 490)],
]
SIGN = 640      # a sign's cell, pixels


def sign(shapes, middle):
    """A sign standing a little out of the wall: its face a shade lighter, its edges to the light
    bright, those away from it dark; light and shade over nothing (white or black, and how much)."""
    k = 4
    big = Image.new("L", (SIGN * k, SIGN * k), 0)
    d = ImageDraw.Draw(big)
    u = SIGN * k * .94 / 720
    for s in shapes:
        d.polygon([((x - middle[0]) * u + SIGN * k / 2, (y - middle[1]) * u + SIGN * k / 2) for x, y in s], fill=255)
    a = np.asarray(big.resize((SIGN, SIGN), Image.LANCZOS), np.float32) / 255
    soft = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(.8)), np.float32) / 255
    slope = np.roll(soft, (1, 1), (0, 1)) - np.roll(soft, (-1, -1), (0, 1))
    shadow = np.roll(np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(5)), np.float32) / 255, (7, 7), (0, 1)) * (1 - a)
    light = np.clip(-slope, 0, 1) * .20 + a * .06
    dark = np.clip(slope, 0, 1) * .62 + shadow * .50
    alpha = np.clip(light + dark, 0, 1)
    tone = np.where(alpha > 0, light / np.maximum(light + dark, 1e-4), 0)
    return np.stack([(tone * 235).astype(np.uint8), (alpha * 255).astype(np.uint8)], -1)


CAST = 2.6      # how much lighter than the metal's own tone a cast sign's lightest places may be


def cast(shapes, middle, tile):
    """A sign cast in steel and hung on the wall: rounded edges that take the light, a face as worn as the
    plates (`tile`) are, its shadow under it. How light each place is (1 / CAST: the metal's own tone), and
    how much it covers; the shadow covers and has no light."""
    k = 4
    big = Image.new("L", (SIGN * k, SIGN * k), 0)
    d = ImageDraw.Draw(big)
    u = SIGN * k * .94 / 720
    for s in shapes:
        d.polygon([((x - middle[0]) * u + SIGN * k / 2, (y - middle[1]) * u + SIGN * k / 2) for x, y in s], fill=255)
    solid = big.resize((SIGN, SIGN), Image.LANCZOS)
    a = np.asarray(solid, np.float32) / 255

    def soft(r):
        return np.asarray(solid.filter(ImageFilter.GaussianBlur(r)), np.float32) / 255

    height = np.clip(sum(soft(r) for r in (1.4, 2.8, 4.4, 6.4)) / 4 * 2 - 1, 0, 1)
    gx, gy = np.gradient(height, axis=1) * 8.5, np.gradient(height, axis=0) * 8.5
    n = np.stack([-gx, -gy, np.ones_like(gx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    sun = np.array([-.52, -.66, .54], np.float32)
    sun /= np.linalg.norm(sun)
    facing = np.clip(n @ sun, 0, 1) / sun[2]
    grain = tile[300:300 + SIGN, 420:420 + SIGN].mean(-1).astype(np.float32)
    grain = .60 + .40 * grain / grain.mean()
    tone = np.clip(grain * (.30 + .70 * facing ** 1.5) / CAST, 0, 1)
    shadow = np.roll(soft(9), (9, 8), (0, 1)) * (1 - a) * .62
    cover = np.clip(a + shadow, 0, 1)
    light = np.where(cover > 0, tone * a / np.maximum(cover, 1e-4), 0)
    return np.stack([(light * 255 + .5).astype(np.uint8), (cover * 255 + .5).astype(np.uint8)], -1)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--out", default="crates/ta_ui/steel")
    ask.add_argument("--preview")
    a = ask.parse_args()
    os.makedirs(a.out, exist_ok=True)
    tile = wall()
    Image.fromarray(tile).save(os.path.join(a.out, "wall.jpg"), quality=86, subsampling=0, optimize=True)
    both = np.concatenate([sign(ARM, (365, 390)), sign(CORE, (303, 400))], 1)
    Image.fromarray(both, "LA").save(os.path.join(a.out, "signs.png"), optimize=True)
    hung = np.concatenate([cast(ARM, (365, 390), tile), cast(CORE, (303, 400), tile)], 1)
    Image.fromarray(hung, "LA").save(os.path.join(a.out, "cast.png"), optimize=True)
    print("wall", tile.shape, "mean", tile.mean().round(1), ", ".join(f"{name} {os.path.getsize(os.path.join(a.out, name)) // 1024} KB" for name in ("wall.jpg", "signs.png", "cast.png")))
    if a.preview:
        os.makedirs(a.preview, exist_ok=True)
        page = np.tile(tile, (2, 3, 1))[:1800, :3200].astype(np.float32)
        v = np.linspace(0, 1, page.shape[0], dtype=np.float32)
        tint = np.stack([np.interp(v, (0, .34, .7, 1), c) for c in ((1.04, 1.0, .97, 1.02), (1.05, .99, .95, .97), (1.14, 1.0, .86, .78))], -1)
        page *= tint[:, None, :]
        view = Image.fromarray(np.clip(page, 0, 255).astype(np.uint8)).convert("RGBA")
        for i, at in enumerate(((200, 1100), (1500, -60))):
            cell = Image.fromarray(both[:, i * SIGN:(i + 1) * SIGN], "LA").convert("RGBA")
            view.alpha_composite(cell, (max(0, at[0]), max(0, at[1])))
        view.convert("RGB").save(os.path.join(a.preview, "wall_page.png"))


if __name__ == "__main__":
    main()
