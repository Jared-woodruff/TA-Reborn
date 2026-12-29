"""Draws the ground's detail materials (original art for TA Reborn): tileable maps of surface
structure that the terrain shader lays over TA's painted ground up close, by material.

Each material is a 512x512 PNG with two channels: L its height (0 low, 255 high) and A how much
lighter or darker it makes the painted colour (128 not at all). Everything is made here from
periodic noise (spectral synthesis), periodic cellular noise, shapes drawn on a torus and stones
and slabs laid on it (`stone.py`), so every map tiles without a seam. The order of MATERIALS is
the order of the texture array's layers (`ta_render::terrain_detail`); after them come the faces
of the worlds' walls (`walls.py`), PNGs of four channels.

    python tools/terrain/detail.py [--out crates/ta_render/terrain_detail] [--preview <dir>] [--only rock,crag]
"""
import argparse
import os

import numpy as np
from PIL import Image

import stone
import walls
from stone import cracks, fbm, slabs, stones

N = 512
TAU = 2.0 * np.pi

# ---------------------------------------------------------------------------------------------
# Periodic building blocks
# ---------------------------------------------------------------------------------------------


def spectral(beta, lo=1.0, hi=None, seed=0, aniso=(1.0, 1.0)):
    """Periodic noise by spectral synthesis: random phases, power falling as f^-beta between
    `lo` and `hi` cycles a tile (`aniso` stretches the frequencies along x and y). Mean 0, std 1."""
    rng = np.random.default_rng(seed)
    fx = np.fft.fftfreq(N) * N * aniso[1]
    fy = np.fft.rfftfreq(N) * N * aniso[0]
    f = np.sqrt(fx[:, None] ** 2 + fy[None, :] ** 2)
    amp = np.zeros_like(f)
    nz = f > 0
    amp[nz] = f[nz] ** (-beta / 2.0)
    amp[f < lo] = 0.0
    if hi is not None:
        amp[f > hi] = 0.0
    spec = amp * np.exp(1j * rng.uniform(0, TAU, amp.shape))
    img = np.fft.irfft2(spec, s=(N, N))
    return (img - img.mean()) / (img.std() + 1e-12)


def cells(grid, seed, jitter=0.9):
    """Periodic cellular (Worley) noise on a `grid` x `grid` jittered lattice: the distances to
    the nearest and second nearest points (in cells) and the nearest point's index."""
    rng = np.random.default_rng(seed)
    off = 0.5 + (rng.random((grid, grid, 2)) - 0.5) * jitter
    ys, xs = np.mgrid[0:N, 0:N].astype(np.float64) * grid / N
    cx = np.floor(xs).astype(int)
    cy = np.floor(ys).astype(int)
    f1 = np.full((N, N), 1e9)
    f2 = np.full((N, N), 1e9)
    idx = np.zeros((N, N), dtype=int)
    for oy in (-1, 0, 1):
        for ox in (-1, 0, 1):
            nx = (cx + ox) % grid
            ny = (cy + oy) % grid
            px = cx + ox + off[ny, nx, 0]
            py = cy + oy + off[ny, nx, 1]
            d = np.hypot(xs - px, ys - py)
            closer = d < f1
            f2 = np.where(closer, f1, np.minimum(f2, d))
            idx = np.where(closer, ny * grid + nx, idx)
            f1 = np.where(closer, d, f1)
    return f1, f2, idx


def per_cell(idx, values):
    """A value for each cell, spread over its pixels."""
    return values[idx]


def stamp(canvas, x, y, patch, op=np.maximum):
    """Draws `patch` with its corner at (x, y) onto the torus `canvas`."""
    h, w = patch.shape
    ys = (np.arange(h) + int(y)) % N
    xs = (np.arange(w) + int(x)) % N
    canvas[np.ix_(ys, xs)] = op(canvas[np.ix_(ys, xs)], patch)


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def blur(img, passes=1):
    """A small periodic blur (binomial)."""
    for _ in range(passes):
        img = (np.roll(img, 1, 0) + 2 * img + np.roll(img, -1, 0)) / 4.0
        img = (np.roll(img, 1, 1) + 2 * img + np.roll(img, -1, 1)) / 4.0
    return img


def norm01(img):
    lo, hi = np.percentile(img, 0.5), np.percentile(img, 99.5)
    return np.clip((img - lo) / max(hi - lo, 1e-9), 0.0, 1.0)


def coords():
    ys, xs = np.mgrid[0:N, 0:N].astype(np.float64) / N
    return xs, ys


# ---------------------------------------------------------------------------------------------
# The materials: each returns (height 0..1, brightness -1..1)
# ---------------------------------------------------------------------------------------------


# Sand's wind ripples: their wave vector, cycles a tile (integers, so the map tiles). At sand's
# 36-unit tile (MATERIAL_TILE in terrain.wgsl) (19, 4) puts a crest every 1.85 world units, 26
# texels, the wind 12 degrees off x.
RIPPLE_K = (19, 4)


def dislocations(xs, ys, pairs, seed):
    """Phase defects in the ripples: pairs of opposite windings a ripple or few apart along the
    crests. Round each the crests gain or lose one, a Y-shaped fork; the pair's phase jump of one
    whole cycle along the line between them is invisible, and a window brings the field back to
    0 well inside the tile, so the map still tiles. Also the distance to the nearest core."""
    rng = np.random.default_rng(seed)
    kx, ky = RIPPLE_K
    k = np.hypot(kx, ky)
    out = np.zeros((N, N))
    core = np.full((N, N), 1e9)
    along = np.array([-ky, kx]) / k
    lam = 1.0 / k
    for _ in range(pairs):
        cx, cy = rng.random(2)
        sep = rng.uniform(1.5, 4.0) * lam
        tilt = rng.uniform(-0.6, 0.6)
        d = along * np.cos(tilt) + np.array([kx, ky]) / k * np.sin(tilt)
        p1 = np.array([cx, cy]) - d * sep / 2
        p2 = np.array([cx, cy]) + d * sep / 2
        # (Torus distances to the pair's centre, so the window wraps.)
        dx = (xs - cx + 0.5) % 1.0 - 0.5
        dy = (ys - cy + 0.5) % 1.0 - 0.5
        r = np.hypot(dx, dy)
        x = cx + dx
        y = cy + dy
        wind = (np.arctan2(y - p1[1], x - p1[0]) - np.arctan2(y - p2[1], x - p2[0])) / TAU
        wind = (wind + 0.5) % 1.0 - 0.5
        r0 = sep * 1.6
        r1 = min(r0 + rng.uniform(5.0, 9.0) * lam, 0.4)
        for q in (p1, p2):
            ex = (xs - q[0] + 0.5) % 1.0 - 0.5
            ey = (ys - q[1] + 0.5) % 1.0 - 0.5
            core = np.minimum(core, np.hypot(ex, ey))
        out += wind * (1.0 - smoothstep(r0, r1, r)) * (r < r1 * 1.01)
    return out, core


def sand():
    """Sand the wind has been over: ripples here and there, long crests across the wind, nearly
    parallel, gently up the windward side and steeper down the lee, bending a little, forking and
    ending; between them it lies smooth, a little hollowed, coarser grains gathered in the low
    places, a pebble with the wind's hollow before it. (Ripples all over read as corduroy from
    any distance, crests that wander every way as wood grain or fingerprints, and a lee face
    steeper than the shader's relief can light draws hard lines.)"""
    xs, ys = coords()
    kx, ky = RIPPLE_K
    k = np.hypot(kx, ky)
    # Sinuosity: a slow warp whose slope stays well under the ripples' own (crests turn by no
    # more than about 15 degrees, and never fold back into loops).
    bend = spectral(3.6, lo=1, hi=4, seed=11) * 0.5 + spectral(3.0, lo=4, hi=12, seed=12) * 0.09
    defects, core = dislocations(xs, ys, 22, seed=19)
    th = TAU * (xs * kx + ys * ky + bend + defects)
    # (At a fork's core the crest ends: the ripple sinks away there instead of leaving a knot.)
    ends = smoothstep(0.1 / k, 0.5 / k, core)
    # A skewed wave (the first terms of a sawtooth): about twice as steep down the lee as up the
    # windward side, its crest and trough rounded.
    prof = np.sin(th) + 0.38 * np.sin(2 * th) + 0.12 * np.sin(3 * th)
    prof = (prof - prof.min()) / (prof.max() - prof.min())
    # Where there are any: patches a third of a tile and more, their edges running out.
    where = norm01(spectral(2.4, lo=1, hi=7, seed=13))
    strength = smoothstep(0.38, 0.8, where) * (0.7 + 0.3 * ends)
    grains = spectral(0.3, lo=90, hi=256, seed=14)
    hollows = norm01(spectral(2.2, lo=2, hi=20, seed=15))
    # Trodden and blown about where there are none: lumps and dents a hand or two across.
    lumps = spectral(1.2, lo=12, hi=70, seed=20)
    height = 0.5 + (prof - 0.5) * strength * 0.55 + (hollows - 0.5) * 0.3 + grains * 0.012 + lumps * 0.045 * (1.0 - 0.7 * strength)
    # Brightness: crests and lumps a touch lighter, and the grains: coarse dark ones gathered
    # where it lies low.
    coarse = spectral(0.6, lo=24, hi=110, seed=16)
    low = smoothstep(0.55, 0.2, hollows * 0.7 + 0.3 * where)
    shade = (prof - 0.5) * 0.18 * strength + grains * 0.18 + lumps * 0.13 * (1.0 - 0.6 * strength) + spectral(2.0, lo=2, hi=24, seed=17) * 0.1
    shade -= np.clip(coarse - 0.4, 0, 1.6) * (0.16 + 0.26 * low)
    # Pebbles, and what the wind took from round them.
    r = np.random.default_rng(18)
    h, tone = np.zeros((N, N)), np.zeros((N, N))
    stones(r, h, tone, 520, (2.0, 8), 0.8, tonal=1.0, angular=0.3)
    there = h > 0.05
    round_ = np.clip(stone.blur(there * 1.0, 3.5) * 2.2, 0, 1) * ~there
    height += h * 0.035 - round_ * 0.05
    shade = np.where(there, -0.1 + tone * 0.3, shade - round_ * 0.2)
    # (Its height in the middle of the range, so the steepest lee faces' slope, stored per texel,
    # is not clipped.)
    return 0.5 + (norm01(height) - 0.5) * 0.55, np.clip(shade, -1, 1)


def laid(h, tone, tonal=0.12, dark=0.9, level=0.35):
    """The height and the brightness of what `stone.py` laid: the stones' own tones, and the dark
    between them, where little of the sky is seen."""
    ao = stone.occlusion(h)
    shade = tone * tonal + (np.clip(ao / max(np.median(ao), 1e-3), 0, 1.25) - 1) * dark
    return norm01(h), np.clip(shade - shade.mean() * level, -1, 1)


def soil():
    """Earth: clods of it broken down to crumbs, dark and damp in places and dried pale in others,
    pores and gaps between them; a pale stone here and there."""
    r = np.random.default_rng(21)
    h, tone = fbm(r, 5, 4) * 11, np.zeros((N, N))
    stones(r, h, tone, 5200, (2.4, 7), 0.62, tonal=1.0, angular=0.4)
    stones(r, h, tone, 620, (7, 17), 0.5, tonal=1.0, bury=0.25, angular=0.5)
    stones(r, h, tone, 46, (17, 34), 0.32, tonal=0.8, bury=0.3, angular=0.5)
    stones(r, h, tone, 1500, (2, 5), 0.6, tonal=1.0, angular=0.4)
    h = stone.blur(h, 0.7)
    before = h.copy()
    stones(r, h, tone, 120, (3, 10), 0.85, tonal=0.8, angular=0.5)
    pale = (h > before + 0.4) * 1.0
    # (Crumbled all over: smooth clods were melted chocolate.)
    h += fbm(r, 5, 28, 0.85) * 2.4
    height, shade = laid(h, tone, 0.13, 1.15)
    damp = fbm(r, 4, 3)
    return height, np.clip(shade + pale * 0.42 + damp * 0.28, -1, 1)


def grass():
    """Turf: thousands of blades leaning every way, thicker in clumps, soil between."""
    rng = np.random.default_rng(31)
    height = np.zeros((N, N))
    tips = np.zeros((N, N))
    clumps = norm01(spectral(2.4, lo=2, hi=14, seed=32))
    count = 16000
    for _ in range(count):
        x, y = rng.random(2) * N
        if rng.random() > 0.35 + 0.65 * clumps[int(y) % N, int(x) % N]:
            continue
        angle = rng.uniform(0, TAU)
        length = rng.uniform(6.0, 16.0)
        width = rng.uniform(0.9, 1.7)
        dx, dy = np.cos(angle), np.sin(angle)
        size = int(length + 4)
        gy, gx = np.mgrid[-size:size + 1, -size:size + 1].astype(np.float64)
        # Distance to the blade's line, how far along it, and its taper.
        along = gx * dx + gy * dy
        across = np.abs(-gx * dy + gy * dx)
        t = along / length
        inside = (t >= 0.0) & (t <= 1.0)
        w = width * (1.0 - t * 0.8)
        blade = np.where(inside, np.clip(1.0 - across / np.maximum(w, 0.2), 0.0, 1.0), 0.0)
        h = blade * (0.3 + 0.7 * t) * rng.uniform(0.6, 1.0)
        stamp(height, x - size, y - size, h)
        stamp(tips, x - size, y - size, blade * t * t)
    height = blur(height, 1)
    shade = (height - 0.35) * 0.9 + tips * 0.35 - (height < 0.05) * 0.35 + spectral(2.0, lo=2, hi=24, seed=33) * 0.1
    return norm01(height + clumps * 0.25), np.clip(shade, -1, 1)


def rock():
    """Broken rock from above: ledges and slabs of it lying every way, their edges broken off, a
    few cracks through them, stones and grit in the gaps."""
    r = np.random.default_rng(41)
    h, tone = fbm(r, 4, 3) * 22, np.zeros((N, N))
    stones(r, h, tone, 1100, (3, 9), 0.5, angular=0.7)
    slabs(r, h, tone, 46, (40, 92), (0.5, 0.95), 3.0, 0.20, 0.13, 1.5, 12)
    slabs(r, h, tone, 130, (18, 42), (0.5, 1.0), 3.0, 0.24, 0.20, 1.6, 9)
    # (Their outlines bent a little: straight ones read as boxes.)
    ix, iy = stone.XS + fbm(r, 4, 7) * 13, stone.YS + fbm(r, 4, 7) * 13
    h = stone.bilinear(h, ix / N, iy / N)
    tone = tone[np.round(iy).astype(int) % N, np.round(ix).astype(int) % N]
    slabs(r, h, tone, 260, (7, 18), (0.5, 1.0), 3.0, 0.24, 0.30, 1.9, 5)
    h = h - cracks(r, 7, 1.5, 150, fork=1.0, wander=0.6) * 5
    stones(r, h, tone, 500, (3, 8), 0.7, angular=0.7)
    return laid(stone.blur(h, 0.7) + fbm(r, 5, 20, 0.8) * 2.2, tone, 0.18, 1.3)


def gravel():
    """A bed of stones of every size, the small in the gaps of the large."""
    r = np.random.default_rng(51)
    h, tone = fbm(r, 3, 4) * 3, np.zeros((N, N))
    stones(r, h, tone, 5200, (3, 7), 0.8)
    stones(r, h, tone, 900, (8, 20), 0.75)
    stones(r, h, tone, 90, (18, 34), 0.62)
    stones(r, h, tone, 1500, (3, 8), 0.8)
    return laid(h + fbm(r, 4, 48, 0.7) * 0.4, tone, 0.16, 0.9)


def snow():
    """Wind-packed snow: soft drifts, and in patches the wind's own carving over them, low ridges
    sharp along one side; glinting crystals."""
    warp = spectral(3.4, lo=1, hi=6, seed=65)
    carve = spectral(2.4, lo=5, hi=40, seed=66, aniso=(1.0, 4.5))
    # (Sheared, which keeps it whole on the torus: the wind blows askew of the map.)
    iy = np.round(stone.YS + warp * 9).astype(int)
    ix = np.round(stone.XS + warp * 5).astype(int) + iy
    ridge = np.maximum(carve[iy % N, ix % N] - 0.1, 0) ** 0.8
    ridge = (ridge + np.roll(ridge, 2, 0) * 0.8 + np.roll(ridge, 4, 0) * 0.6 + np.roll(ridge, 7, 0) * 0.4) / 2.8
    where = smoothstep(0.35, 0.7, norm01(spectral(2.8, lo=1, hi=5, seed=67)))
    h = spectral(3.8, lo=1, hi=8, seed=61) + ridge * (0.1 + 0.9 * where) * 0.36 + spectral(1.0, lo=60, hi=256, seed=63) * 0.012
    glint = (spectral(0.2, lo=160, hi=256, seed=64) > 3.0) * 0.8
    shade = np.clip((h - stone.blur(h, 10)) / 0.5, -1, 1) * 0.10 + glint
    return norm01(stone.blur(h, 0.9)), np.clip(shade - shade.mean(), -1, 1)


def ice():
    """Ice: worn smooth in low swells, cracks that run, fork and end in it, snow blown into its
    hollows, a few trapped bubbles."""
    r = np.random.default_rng(71)
    swell = fbm(r, 4, 2)
    big = cracks(r, 4, 2.0, 300, fork=0.8, wander=0.4)
    fine = cracks(r, 11, 0.6, 110, fork=0.4, wander=0.5)
    drift = smoothstep(0.58, 0.9, norm01(spectral(2.8, lo=2, hi=18, seed=73) - swell * 1.4))
    ledge = np.zeros((N, N))
    slabs(r, ledge, np.zeros((N, N)), 22, (60, 130), (0.4, 0.9), 3.0, 0.02, 0.012, 0.22, 8)
    h = swell * 10 + stone.blur(ledge, 2.0) * 1.6 - big * 1.6 - fine * 0.4 + drift * 2.0 + fbm(r, 4, 32, 0.7) * 0.2
    bubbles = (spectral(0.2, lo=100, hi=256, seed=75) > 2.9) * 0.35
    shade = big * 0.55 + fine * 0.28 + drift * 0.42 + fbm(r, 4, 4) * 0.14
    return norm01(h), np.clip(shade + bubbles - shade.mean(), -1, 1)


def volcanic():
    """Cooled lava: clinker, rough and holed by its gas, with tongues of ropy crust that ran over it."""
    r = np.random.default_rng(81)
    h, tone = fbm(r, 4, 3) * 16, np.zeros((N, N))
    slabs(r, h, tone, 260, (9, 30), (0.5, 1.0), 3.0, 0.30, 0.45, 2.0, 6)
    slabs(r, h, tone, 900, (4, 10), (0.5, 1.0), 3.0, 0.32, 0.5, 2.0, 4)
    f1, _, idx = cells(46, seed=82, jitter=1.0)
    p = per_cell(idx, np.random.default_rng(83).uniform(0.0, 0.5, 46 * 46) * (np.random.default_rng(84).random(46 * 46) < 0.4))
    h = stone.blur(h, 0.8) - np.clip(1 - f1 / np.maximum(p, 1e-6), 0, 1) * (p > 0.12) * 5
    # The tongues, their skin drawn into ropes across the way they ran.
    where = smoothstep(0.52, 0.66, norm01(spectral(3.0, lo=1, hi=5, seed=85)))
    rope = np.abs(np.sin(spectral(3.4, lo=1, hi=5, seed=86) * 5.0 + coords()[1] * TAU * 9)) ** 0.7
    h = h * (1 - where) + np.maximum(h, 20 + rope * 7 + fbm(r, 3, 6) * 4) * where
    return laid(h + fbm(r, 5, 32, 0.75) * 1.2, tone * (1 - where), 0.10, 0.95)


def metal():
    """Worn steel: a fine grain, scuffs and scratches that keep mostly to two ways, stains and
    grime. (No plates: TA paints its own plating, which the detail must not cross.)"""
    rng = np.random.default_rng(91)
    grain = spectral(0.7, lo=40, hi=256, seed=92, aniso=(1.0, 5.0)) * 0.5 + spectral(0.6, lo=60, hi=256, seed=96) * 0.5
    scratches = np.zeros((N, N))
    for _ in range(420):
        x, y = rng.random(2) * N
        a = (rng.choice([0.15, 1.65]) + rng.normal(0, 0.18)) if rng.random() < 0.75 else rng.uniform(0, 6.28)
        length = rng.uniform(6, 46)
        size = int(length + 2)
        gy, gx = np.mgrid[-size:size + 1, -size:size + 1].astype(np.float64)
        along = gx * np.cos(a) + gy * np.sin(a)
        across = np.abs(-gx * np.sin(a) + gy * np.cos(a))
        line = ((along >= 0) & (along <= length)) * np.clip(1.0 - across / 0.7, 0.0, 1.0) * rng.uniform(0.2, 1.0) ** 1.5
        stamp(scratches, x - size, y - size, line)
    grime = spectral(2.4, lo=1, hi=24, seed=94)
    blot = norm01(spectral(2.6, lo=3, hi=30, seed=95))
    stain, ring = smoothstep(0.6, 0.75, blot), np.exp(-((blot - 0.62) / 0.02) ** 2)
    height = grain * 0.006 - scratches * 0.03 + spectral(3.2, lo=1, hi=8, seed=97) * 0.25 - stain * 0.012
    shade = grain * 0.07 + scratches * 0.40 - np.clip(grime, 0, None) * 0.20 - stain * 0.16 - ring * 0.12
    return norm01(height), np.clip(shade - shade.mean(), -1, 1)


def regolith():
    """Lunar dust: fine and soft, pocked with craters of every size, a few stones."""
    xs, ys = coords()
    rng = np.random.default_rng(101)
    height = spectral(2.2, lo=2, hi=256, seed=102) * 0.06
    shade = spectral(1.4, lo=8, hi=256, seed=103) * 0.15
    for _ in range(46):
        cx, cy = rng.random(2)
        r = rng.uniform(0.008, 0.07) ** 1.0
        dx = np.abs(xs - cx)
        dx = np.minimum(dx, 1 - dx)
        dy = np.abs(ys - cy)
        dy = np.minimum(dy, 1 - dy)
        d = np.hypot(dx, dy) / r
        bowl = -np.clip(1.0 - d * d, 0.0, 1.0) * 0.9
        rim = np.exp(-((d - 1.0) / 0.22) ** 2) * 0.35
        crater = (bowl + rim) * min(1.0, r / 0.03)
        height += crater * 0.5
        shade += rim * 0.4 + bowl * 0.15
    f1, _, idx = cells(40, seed=104, jitter=1.0)
    stone_r = per_cell(idx, rng.uniform(0.0, 0.35, 40 * 40) * (rng.random(40 * 40) < 0.12))
    stone = np.sqrt(np.clip(1.0 - (f1 / np.maximum(stone_r, 1e-6)) ** 2, 0.0, 1.0)) * (stone_r > 0.08)
    height += stone * 0.25
    shade += stone * 0.35
    return norm01(height), np.clip(shade, -1, 1)


MATERIALS = [
    ("sand", sand),
    ("soil", soil),
    ("grass", grass),
    ("rock", rock),
    ("gravel", gravel),
    ("snow", snow),
    ("ice", ice),
    ("volcanic", volcanic),
    ("metal", metal),
    ("regolith", regolith),
]


def check_tiles(img, name):
    """The map tiles: its edges continue each other as its middle does."""
    inner = np.abs(np.diff(img, axis=1)).mean()
    seam = np.abs(img[:, 0] - img[:, -1]).mean()
    assert seam < inner * 3.0 + 1e-3, f"{name}: seam {seam:.4f} against {inner:.4f} inside"


def preview(height, shade, base):
    """A lit swatch: the height's relief under a low sun, the brightness over a base colour, 2x2."""
    gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 8.0
    gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * 8.0
    n = np.dstack([-gx, -gy, np.ones_like(height)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    light = np.array([-0.6, -0.5, 0.62])
    light /= np.linalg.norm(light)
    lit = np.clip(n @ light, 0.0, 1.0) * 0.85 + 0.3
    col = np.array(base)[None, None, :] / 255.0 * (1.0 + shade[..., None] * 0.35) * lit[..., None]
    img = (np.clip(col, 0, 1) ** (1 / 1.0) * 255).astype(np.uint8)
    return np.tile(img, (2, 2, 1))


BASES = {"sand": (205, 170, 120), "soil": (120, 92, 64), "grass": (70, 120, 45), "rock": (120, 115, 108), "gravel": (140, 132, 120),
         "snow": (225, 230, 238), "ice": (170, 200, 220), "volcanic": (60, 52, 50), "metal": (120, 124, 128), "regolith": (150, 148, 145)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "..", "..", "crates", "ta_render", "terrain_detail"))
    ap.add_argument("--preview")
    ap.add_argument("--only")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    only = args.only.split(",") if args.only else [name for name, _ in MATERIALS + walls.WALLS]
    sheets = []
    for name, make in MATERIALS:
        if name not in only:
            continue
        height, shade = make()
        check_tiles(height, name)
        la = np.dstack([np.round(height * 255), np.round(np.clip(shade * 0.5 + 0.5, 0, 1) * 255)]).astype(np.uint8)
        Image.fromarray(la, "LA").save(os.path.join(args.out, f"{name}.png"), optimize=True)
        print(f"{name}: height {height.mean():.2f}±{height.std():.2f}, brightness {shade.mean():+.2f}±{shade.std():.2f}")
        if args.preview:
            sheets.append(preview(height, shade, BASES[name]))
    if args.preview and sheets:
        os.makedirs(args.preview, exist_ok=True)
        cols = 5
        rows = (len(sheets) + cols - 1) // cols
        h, w, _ = sheets[0].shape
        sheet = np.zeros((rows * h, cols * w, 3), np.uint8)
        for i, s in enumerate(sheets):
            sheet[(i // cols) * h:(i // cols + 1) * h, (i % cols) * w:(i % cols + 1) * w] = s
        Image.fromarray(sheet).save(os.path.join(args.preview, "materials.png"))
    faces = []
    for name, make in walls.WALLS:
        if name not in only:
            continue
        height, tone = make()
        check_tiles(height, name)
        map_ = walls.texels(height, tone)
        Image.fromarray(map_, "RGBA").save(os.path.join(args.out, f"{name}.png"), optimize=True)
        print(f"{name}: height {height.min():.0f} to {height.max():.0f} texels, {height.std():.1f} about its mean")
        if args.preview:
            faces.append(walls.preview(name, map_))
    if faces:
        os.makedirs(args.preview, exist_ok=True)
        Image.fromarray(np.concatenate(faces, 0)).save(os.path.join(args.preview, "walls.png"))


if __name__ == "__main__":
    main()
