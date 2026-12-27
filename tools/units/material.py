"""Draws the material of Reborn's units (original art for TA Reborn): what matte paint on worn
steel looks like close up, which the unit shader (`war_paint` in unit.wgsl) lays over the paint
TA gave each face, by the place in the piece, so its grain is as fine on a hull's side as on a
hinge whatever TA stretched over them, and runs on from one face to the next.

Two tileable maps of 512 texels a side, the layers of one texture array
(`ta_render::model::material`):

`paint.png`, a tile every 14 units of the model, for what is seen close up:
  R  the grain of matte paint: speckle, a little orange peel and flecks (0.5: as painted);
  G  where paint gives way first: flakes and pits, spread evenly over 0..1, so that taking what
     lies under a share bares just that share of the paint;
  B  scratches: hairlines, most of them along v (down a wall, front to back on a roof);
  A  smudges: where the finish is rougher or smoother (even over 0..1).
`weather.png`, a tile every 56 units, for what is seen of a whole hull:
  R  the paint faded and darkened in broad patches (0.5: as painted);
  G  where wear gathers (even over 0..1);
  B  streaks running down (along v): rust, oil and dust below what they start from;
  A  stains: dried water and soot (0 none).

Everything is made from periodic noise and shapes drawn on a torus, from fixed seeds: the same
files every time, without a seam.

    python tools/units/material.py [--out crates/ta_render/unit_material] [--preview <dir>]

then `oxipng -o 3` the two pictures. The game reads another folder's with `TA_UNIT_MATERIAL=<folder>`,
no rebuild needed while drawing them.
"""
import argparse
import os

import numpy as np
from PIL import Image

N = 512
TAU = 2.0 * np.pi


def spectral(beta, lo=1.0, hi=None, seed=0, aniso=(1.0, 1.0)):
    """Periodic noise by spectral synthesis: random phases, power falling as f^-beta between
    `lo` and `hi` cycles a tile (`aniso` stretches the frequencies along x and y). Mean 0, std 1."""
    rng = np.random.default_rng(seed)
    fy = np.fft.fftfreq(N) * N * aniso[1]
    fx = np.fft.rfftfreq(N) * N * aniso[0]
    f = np.sqrt(fy[:, None] ** 2 + fx[None, :] ** 2)
    amp = np.zeros_like(f)
    nz = f > 0
    amp[nz] = f[nz] ** (-beta / 2.0)
    amp[f < lo] = 0.0
    if hi is not None:
        amp[f > hi] = 0.0
    img = np.fft.irfft2(amp * np.exp(1j * rng.uniform(0, TAU, amp.shape)), s=(N, N))
    return (img - img.mean()) / (img.std() + 1e-12)


def cells(grid, seed, jitter=0.95):
    """Periodic cellular (Worley) noise on a jittered lattice: the distances to the nearest and
    the second nearest point (in cells) and the nearest point's index."""
    rng = np.random.default_rng(seed)
    off = 0.5 + (rng.random((grid, grid, 2)) - 0.5) * jitter
    ys, xs = np.mgrid[0:N, 0:N].astype(np.float64) * grid / N
    cx, cy = np.floor(xs).astype(int), np.floor(ys).astype(int)
    f1, f2 = np.full((N, N), 1e9), np.full((N, N), 1e9)
    idx = np.zeros((N, N), dtype=int)
    for oy in (-1, 0, 1):
        for ox in (-1, 0, 1):
            nx, ny = (cx + ox) % grid, (cy + oy) % grid
            d = np.hypot(xs - (cx + ox + off[ny, nx, 0]), ys - (cy + oy + off[ny, nx, 1]))
            closer = d < f1
            f2 = np.where(closer, f1, np.minimum(f2, d))
            idx = np.where(closer, ny * grid + nx, idx)
            f1 = np.where(closer, d, f1)
    return f1, f2, idx


def even(img):
    """The values spread evenly over 0..1 (each its rank), so a threshold takes that share."""
    order = np.argsort(img, axis=None, kind="stable")
    out = np.empty(img.size)
    out[order] = (np.arange(img.size) + 0.5) / img.size
    return out.reshape(img.shape)


def blur(img, passes=1):
    for _ in range(passes):
        img = (np.roll(img, 1, 0) + 2 * img + np.roll(img, -1, 0)) / 4.0
        img = (np.roll(img, 1, 1) + 2 * img + np.roll(img, -1, 1)) / 4.0
    return img


def lines(count, seed, upright, length, width, strength):
    """Hairlines on the torus: `upright` of them within some ten degrees of v, the rest any way,
    each fading out at its ends. Their brightest over each texel."""
    rng = np.random.default_rng(seed)
    out = np.zeros((N, N))
    ys, xs = np.mgrid[0:N, 0:N].astype(np.float64)
    for _ in range(count):
        x, y = rng.random(2) * N
        turn = rng.normal(0.0, 0.16) if rng.random() < upright else rng.uniform(-np.pi / 2, np.pi / 2)
        long = rng.uniform(*length)
        wide, bright = rng.uniform(*width), rng.uniform(*strength)
        dx, dy = np.sin(turn), np.cos(turn)
        # (Its box alone, wrapped.)
        half = int(long / 2 + 4)
        w = int(abs(dx) * long / 2 + 4)
        h = int(abs(dy) * long / 2 + 4)
        gx, gy = np.meshgrid(np.arange(-w, w + 1), np.arange(-h, h + 1))
        along = gx * dx + gy * dy
        across = np.abs(gx * dy - gy * dx)
        fade = np.clip(1.0 - np.abs(along) / (long / 2), 0.0, 1.0) ** 0.6
        line = bright * fade * np.clip(wide / 2 + 0.5 - across, 0.0, 1.0)
        iy, ix = (int(y) + np.arange(-h, h + 1)) % N, (int(x) + np.arange(-w, w + 1)) % N
        out[np.ix_(iy, ix)] = np.maximum(out[np.ix_(iy, ix)], line)
        del half
    del ys, xs
    return out


def drips(count, seed):
    """Streaks running down from where they start: a blot, then a tail thinning as it runs out."""
    rng = np.random.default_rng(seed)
    out = np.zeros((N, N))
    for _ in range(count):
        x, y = rng.random(2) * N
        long = 24.0 + 190.0 * rng.random() ** 2.2
        wide = rng.uniform(0.9, 3.4)
        bright = rng.uniform(0.25, 1.0)
        h, w = int(long * 1.1) + 6, int(wide * 3) + 4
        gx, gy = np.meshgrid(np.arange(-w, w + 1), np.arange(-5, h))
        t = np.clip(gy / long, 0.0, 1.0)
        sway = np.interp(t, np.linspace(0, 1, 5), np.concatenate([[0.0], np.cumsum(rng.normal(0, 0.5, 4))]))
        here = wide * (1.0 - 0.55 * t) * np.where(gy < 0, np.sqrt(np.clip(1 + gy / 5.0, 0, 1)), 1.0)
        body = np.exp(-(((gx - sway) / np.maximum(here, 0.35)) ** 2))
        tail = np.where(gy < 0, 1.0, (1.0 - t) ** 1.4 * (0.65 + 0.35 * np.exp(-gy / 10.0)))
        streak = bright * body * tail
        iy, ix = (int(y) + np.arange(-5, h)) % N, (int(x) + np.arange(-w, w + 1)) % N
        part = out[np.ix_(iy, ix)]
        out[np.ix_(iy, ix)] = part + streak * (1.0 - part)
    return out


def paint():
    rng = np.random.default_rng(1997)
    # The grain: speckle, orange peel (coarse enough to be seen from a few metres), and flecks and
    # pits in the paint.
    speckle = blur(rng.normal(0, 1, (N, N)), 1)
    speckle /= speckle.std()
    peel = spectral(0.6, 18, 90, seed=3)
    flecks = np.zeros((N, N))
    for size, count in ((1, 1100), (2, 420), (3, 120)):
        spot = np.zeros((N, N))
        for _ in range(count):
            x, y = rng.integers(0, N, 2)
            spot[y, x] = rng.choice([-1.0, -1.0, 1.0]) * rng.uniform(0.4, 1.0)
        spot = blur(spot, size * size)
        flecks += spot / np.abs(spot).max()
    grain = 0.5 + 0.05 * speckle + 0.085 * peel + 0.3 * flecks
    # Where the paint gives way: in flakes, whole cells that go at once, each with its own
    # strength, their edges broken a little; more where it has come loose all round.
    rough = spectral(2.6, 5, 90, seed=11)
    _, _, big = cells(30, 21)
    _, _, small = cells(66, 22)
    flakes = 0.7 * rng.normal(0, 1, 30 * 30)[big] + 0.5 * rng.normal(0, 1, 66 * 66)[small]
    give = even(0.7 * rough + 0.9 * blur(flakes, 3))
    scratches = np.maximum(lines(260, 31, 0.62, (18, 150), (0.5, 1.3), (0.25, 0.8)), lines(90, 32, 0.7, (40, 230), (1.4, 2.8), (0.35, 1.0)))
    smudges = even(spectral(2.3, 2, 60, seed=41) + 0.25 * spectral(1.0, 40, 160, seed=42))
    return np.stack([grain, give, scratches, smudges], axis=-1)


def weather():
    fade = 0.5 + 0.13 * spectral(2.6, 1, 48, seed=51) + 0.035 * spectral(1.4, 30, 160, seed=52)
    gather = even(spectral(2.2, 1, 26, seed=61))
    # (Drips, and a faint streakiness everywhere.)
    veil = np.clip(spectral(1.4, 6, 200, seed=71, aniso=(1.0, 9.0)) * 0.16, 0.0, 1.0)
    streaks = np.clip(drips(230, 72) + veil * 0.6, 0.0, 1.0)
    # Stains: patches with a darker rim, where water stood and dried, and soot blown about.
    field = spectral(2.4, 2, 90, seed=81)
    rim = np.exp(-(((field - 1.05) / 0.09) ** 2))
    patch = np.clip((field - 1.05) / 0.8, 0.0, 1.0)
    soot = np.clip(spectral(2.8, 1, 60, seed=82) - 0.9, 0.0, 1.6) / 1.6
    stains = np.clip(0.55 * rim + 0.5 * patch + 0.6 * soot, 0.0, 1.0)
    return np.stack([fade, gather, streaks, stains], axis=-1)


MAPS = {"paint": paint, "weather": weather}


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--out", default=os.path.join(here, "..", "..", "crates", "ta_render", "unit_material"))
    args.add_argument("--preview", help="a folder for a sheet of the maps' channels, each tiled twice")
    args = args.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for name, draw in MAPS.items():
        img = (np.clip(draw(), 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)
        Image.fromarray(img, "RGBA").save(os.path.join(args.out, f"{name}.png"), optimize=True)
        print(name, "mean", (img.reshape(-1, 4).mean(axis=0) / 255.0).round(3))
        if args.preview:
            os.makedirs(args.preview, exist_ok=True)
            sheet = np.concatenate([np.tile(img[..., k], (1, 1)) for k in range(4)], axis=1)
            Image.fromarray(sheet, "L").save(os.path.join(args.preview, f"material_{name}.png"))


if __name__ == "__main__":
    main()
