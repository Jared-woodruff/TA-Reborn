"""Paints the world the game's loading screen sees from orbit (`ta_render::orbit`): its weather, its lands and
its cities' lights, original art for TA Reborn, all of it made here from noise carried along by winds.

The ground is a square that repeats without a seam, `SIDE` of the world's radii wide, north (away from the eye) up.
Each picture is one channel, a JPEG of its own:

    clouds_high    how high the clouds stand (0 none, 255 the storm's tops)
    clouds_moon    how the moon lights them, low over the far limb at the left, their shadows on each other with it
    clouds_sun     how the first sun does, just over the limb, ahead and to the right
    land_lit       how the moon lights the lands, their mountains, deserts and woods
    land_shore     how far a place is from the shore (128: on it; over that, inland)
    land_lights    how thick the lights of its towns and roads are (the square root of it)

and `places.txt` has its cities, the largest first: where each is (0..1 across and up the square) and how large.

    python tools/orbit/world.py [--out crates/ta_render/orbit] [--size 4096] [--only clouds|land] [--preview <dir>]
"""
import argparse
import os
import time

import numpy as np
from PIL import Image

TAU = 2.0 * np.pi
SIDE = 0.64
# How high the highest clouds stand, in the world's radii (the shader's own: CLOUDS_HIGH).
HIGH = 0.0017
# How many towns there are.
TOWNS = 5200
# Towards the moon and the sun over the ground (across and north), and how steeply their light falls (its tangent).
MOON = (-0.262, 0.965), 0.30
SUN = (0.165, 0.986), 0.10
N = 4096


# ---- Noise and winds, on a square that repeats -------------------------------------------------


def spectral(slope, lo, hi, seed, stretch=(1.0, 1.0)):
    """Noise of waves between `lo` and `hi` to the square, each as strong as its number to the power of -`slope`:
    0 on average, 1 from there as a rule. (The same picture at every size that holds its waves.)"""
    half = int(min(hi * 1.02 + 2, N // 2 - 1))
    rng = np.random.default_rng(seed)
    across = np.arange(0, half + 1)
    down = np.concatenate([np.arange(0, half + 1), np.arange(-half, 0)])
    waves = np.hypot(down[:, None] * stretch[1], across[None, :] * stretch[0])
    strength = np.where(waves > 0, np.maximum(waves, 1e-6) ** -slope, 0.0)
    strength *= 1.0 / (1.0 + np.exp(np.clip((waves - hi) / max(hi * 0.02, 0.05), -60, 60)))
    strength *= 1.0 / (1.0 + np.exp(np.clip((lo - waves) / max(lo * 0.05, 0.05), -60, 60)))
    some = strength * (rng.normal(size=waves.shape) + 1j * rng.normal(size=waves.shape))
    whole = np.zeros((N, N // 2 + 1), dtype=np.complex64)
    whole[:half + 1, :half + 1] = some[:half + 1]
    whole[-half:, :half + 1] = some[half + 1:]
    out = np.fft.irfft2(whole, s=(N, N)).astype(np.float32)
    return (out - out.mean()) / (out.std() + 1e-12)


def grid():
    """Where each place is (0..1 across and up)."""
    line = (np.arange(N, dtype=np.float32) + 0.5) / N
    return np.broadcast_to(line[None, :], (N, N)), np.broadcast_to(line[:, None], (N, N))


def at(field, x, y):
    """`field` at the places `x`, `y` (0..1 and beyond: it repeats), between its points."""
    n = field.shape[0]
    fx = x * n - 0.5
    fy = y * n - 0.5
    ix = np.floor(fx)
    iy = np.floor(fy)
    u = (fx - ix).astype(np.float32)
    v = (fy - iy).astype(np.float32)
    ix = ix.astype(np.int32) % n
    iy = iy.astype(np.int32) % n
    jx = (ix + 1) % n
    jy = (iy + 1) % n
    flat = field.ravel()
    a = flat[iy * n + ix] * (1 - u) + flat[iy * n + jx] * u
    b = flat[jy * n + ix] * (1 - u) + flat[jy * n + jx] * u
    return a * (1 - v) + b * v


def smooth(lo, hi, x):
    t = np.clip((x - lo) / (hi - lo), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def blurred(field, wide):
    """`field` blurred by so much of the square (its standard deviation)."""
    n = field.shape[0]
    a = np.fft.rfftfreq(n) * n
    d = np.fft.fftfreq(n) * n
    fall = np.exp(-2.0 * (np.pi * wide) ** 2 * (a[None, :] ** 2 + d[:, None] ** 2))
    return np.fft.irfft2(np.fft.rfft2(field) * fall, s=field.shape).astype(np.float32)


def small(field, by):
    """`field` at `1/by` the size, each of its points the mean of those it stands for."""
    n = field.shape[0] // by
    return field.reshape(n, by, n, by).mean(axis=(1, 3))


def slopes(field):
    """How steeply `field` rises across and north (over the whole square)."""
    n = field.shape[0]
    return (np.roll(field, -1, 1) - np.roll(field, 1, 1)) * (n / 2), (np.roll(field, -1, 0) - np.roll(field, 1, 0)) * (n / 2)


def off(x, y, cx, cy):
    """How far each place is from `cx`, `cy` the short way round (across and north)."""
    return (x - cx + 0.5) % 1.0 - 0.5, (y - cy + 0.5) % 1.0 - 0.5


class Winds:
    """Winds that blow the same for ever: where the air that is at each place now was, so long ago."""

    def __init__(self, streams, step=0.0016):
        self.n = streams.shape[0]
        across, north = slopes(streams)
        self.u, self.v = north, -across
        speed = np.sqrt((self.u ** 2 + self.v ** 2).mean())
        self.u, self.v = self.u / speed, self.v / speed
        self.step = step
        line = (np.arange(self.n, dtype=np.float32) + 0.5) / self.n
        self.dx = np.zeros((self.n, self.n), np.float32)
        self.dy = np.zeros((self.n, self.n), np.float32)
        self.x0 = np.broadcast_to(line[None, :], self.dx.shape)
        self.y0 = np.broadcast_to(line[:, None], self.dx.shape)
        self.gone = 0.0
        self.kept = {0.0: (self.dx.copy(), self.dy.copy())}

    def back(self, long):
        """Where the air was `long` ago (in squares gone by at the wind's mean speed): how far off, across and north,
        at the full size."""
        while self.gone < long - 1e-9:
            dt = min(self.step, long - self.gone)
            x, y = self.x0 + self.dx, self.y0 + self.dy
            u, v = at(self.u, x, y), at(self.v, x, y)
            mx, my = x - u * dt * 0.5, y - v * dt * 0.5
            self.dx -= at(self.u, mx, my) * dt
            self.dy -= at(self.v, mx, my) * dt
            self.gone += dt
        x, y = grid()
        return at(self.dx, x, y), at(self.dy, x, y)


def cells(count, seed, x, y, jitter=0.95):
    """Cells round points strewn over the square, `count` across: how far the places `x`, `y` are from the nearest
    and from the next (in cells), and a number of the nearest's own (0..1)."""
    rng = np.random.default_rng(seed)
    px, py, own = (0.5 + (rng.random((count, count)) - 0.5) * jitter).astype(np.float32), (0.5 + (rng.random((count, count)) - 0.5) * jitter).astype(np.float32), rng.random((count, count)).astype(np.float32)
    fx, fy = x * count, y * count
    cx, cy = np.floor(fx).astype(np.int32), np.floor(fy).astype(np.int32)
    first = np.full(fx.shape, 9.0, np.float32)
    second = np.full(fx.shape, 9.0, np.float32)
    whose = np.zeros(fx.shape, np.float32)
    for oy in (-1, 0, 1):
        for ox in (-1, 0, 1):
            ix, iy = (cx + ox) % count, (cy + oy) % count
            dx = cx + ox + px[iy, ix] - fx
            dy = cy + oy + py[iy, ix] - fy
            d = np.sqrt(dx * dx + dy * dy).astype(np.float32)
            nearer = d < first
            second = np.where(nearer, first, np.minimum(second, d))
            whose = np.where(nearer, own[iy, ix], whose)
            first = np.where(nearer, d, first)
    return first, second, whose


def shaded(high, towards, falls, far=0.030):
    """How much higher than the top of `high` (in squares) the edge of the shade lies that falls on it from `towards`
    (across and north), the light falling as steeply as `falls`."""
    across, north = np.array(towards) / np.hypot(*towards)
    x, y = grid()
    hides = high
    step = 1.0 / N
    # (The highest along the ray, doubled up: each pass looks as far again.)
    while step < far:
        hides = np.maximum(hides, at(hides, x + across * step, y + north * step) - falls * step)
        step *= 2.0
    return hides - high


# ---- The weather -------------------------------------------------------------------------------

# The great storm: where its eye is, and how wide the thick of it (in squares).
STORM = (0.352, 0.235)
STORM_WIDE = 0.043


def clouds():
    """How high the clouds stand (0..1) and how the moon and the first sun light them (0..1)."""
    x, y = grid()

    def streams():
        """The winds of the whole square, a few great eddies (at a quarter of the size)."""
        global N
        whole, N = N, N // 4
        try:
            s = spectral(2.4, 1.0, 6.0, 11)
            gx, gy = grid()
            # The storm turns against the clock, and its like far off; highs between them the other way.
            for cx, cy, wide, turns in ((STORM[0], STORM[1], 0.055, 3.0), (0.83, 0.62, 0.060, 1.7), (0.18, 0.80, 0.075, 1.5), (0.60, 0.30, 0.09, -0.9), (0.45, 0.66, 0.10, -1.0), (0.93, 0.18, 0.08, -0.7)):
                dx, dy = off(gx, gy, cx, cy)
                s = s - turns * np.exp(-(dx * dx + dy * dy) / (2 * wide * wide))
            return s
        finally:
            N = whole

    winds = Winds(streams().astype(np.float32))

    # The damp in the air: great patches drawn out by the winds for long, small ones that have only just come.
    told = ((1.5, 4.0, 0.150, 1.00), (4.0, 9.0, 0.090, 0.80), (9.0, 20.0, 0.045, 0.58), (20.0, 44.0, 0.020, 0.42), (44.0, 96.0, 0.009, 0.31), (96.0, 210.0, 0.003, 0.225), (210.0, 460.0, 0.0, 0.15), (460.0, 1000.0, 0.0, 0.060))
    damp = np.zeros((N, N), np.float32)
    broad = np.zeros((N, N), np.float32)
    for k, (lo, hi, long, much) in reversed(list(enumerate(told))):
        dx, dy = winds.back(long)
        part = at(spectral(1.0, lo, hi, 20 + k), x + dx, y + dy) * much
        damp += part
        if k < 3:
            broad += part
    damp /= damp.std()
    broad /= broad.std()

    # Fibres of ice high up, drawn out along the wind.
    dx, dy = winds.back(0.170)
    veil = at(spectral(1.5, 8.0, 150.0, 41), x + dx, y + dy)
    where = at(spectral(1.8, 1.5, 6.0, 42), x + dx * 0.6, y + dy * 0.6)
    ice = smooth(0.0, 3.0, veil * 0.62 + where * 1.30)

    # Cells: fields of small heaps, closed like a quilt or open like a net, where cold air goes out over warm sea.
    bend_x, bend_y = spectral(1.5, 24.0, 300.0, 51) * 0.0022, spectral(1.5, 24.0, 300.0, 52) * 0.0022
    cx, cy = x + bend_x, y + bend_y
    fine = spectral(0.9, 180.0, 1500.0, 56)
    heaps = spectral(0.55, 110.0, 560.0, 57)
    near, next_, own = cells(170, 53, cx, cy)
    quilt = smooth(0.0, 0.55, next_ - near + 0.07 * fine) * (0.35 + 0.65 * own)
    near, next_, own = cells(92, 54, cx, cy)
    net = smooth(0.42, 0.0, next_ - near + 0.06 * heaps) * smooth(0.1, 1.5, heaps + 1.4 * own)
    dx, dy = winds.back(0.060)
    fields = at(spectral(1.7, 1.5, 9.0, 55), x + dx, y + dy)

    # What there is of it all: sheets and bands where the air is dampest, with crumbling edges; cells between them.
    thick = damp + 0.05 * fine
    sheets = smooth(0.10, 2.60, thick)
    between = smooth(0.95, -0.25, broad)
    quilts = quilt * smooth(0.25, 1.25, fields) * between * 0.20
    nets = net * smooth(-0.55, -1.5, fields) * between * 0.17
    crowds = spectral(1.2, 5.0, 60.0, 58)
    small_ones = spectral(0.8, 90.0, 900.0, 59)
    popcorn = smooth(1.9, 3.6, small_ones * 0.9 + heaps * 0.35 + crowds * 1.15 + fields * 0.30) * smooth(1.2, 0.0, broad) * 0.30
    high = np.maximum(sheets * 0.86, np.maximum(quilts, np.maximum(nets, popcorn)))
    high = high + 0.20 * ice * (1.0 - 0.6 * high)

    # The storm.
    sx, sy = off(x, y, *STORM)
    r = np.sqrt(sx * sx + sy * sy) / STORM_WIDE + 1e-6
    round_ = np.arctan2(sy, sx)
    # (Its bands wind in towards the eye at the same slant all the way: long along that, narrow across it.)
    wound = round_ + np.log(r + 0.04) * 2.3
    rough = at(damp, x, y)
    slant = np.log(r + 0.25) * 0.10 + 0.31
    bands = at(spectral(0.9, 2.0, 9.0, 61), wound / TAU, slant) * 0.85 + at(spectral(0.9, 8.0, 46.0, 62), wound / TAU, slant) * 0.55 + 0.75 * np.cos(wound * 2.0 + 0.6)
    reach = np.exp(-np.maximum(r - 1.1, 0.0) * 0.45)
    shield = smooth(1.28, 0.70, r + 0.07 * rough + 0.10 * bands)
    arms = smooth(-0.30, 1.55, bands * (0.35 + 0.65 * reach) + 0.55 * rough + 0.10 * fine + 0.55 * reach - 0.25) * smooth(0.08, 0.50, reach) * smooth(0.45, 1.1, r)
    top = 0.76 + 0.030 * bands + 0.14 * np.exp(-((r - 0.30) / 0.14) ** 2)
    eye = smooth(0.115, 0.215, r + 0.012 * np.cos(round_ * 5.0 + 1.0) + 0.008 * np.cos(round_ * 9.0))
    # (Ice flung out from the top of it, thinning.)
    skirt = smooth(0.4, 2.4, at(spectral(1.4, 3.0, 60.0, 64), (round_ - np.log(r + 0.2) * 0.8) / TAU, np.log(r + 0.2) * 0.07) + 2.0 * np.exp(-np.maximum(r - 0.9, 0.0) * 0.9)) * smooth(0.7, 1.0, r) * smooth(0.06, 0.45, reach) * 0.26
    storm = np.maximum(np.maximum(shield * np.clip(top, 0.0, 1.0), arms * 0.62), skirt)
    high = high * (1.0 - np.exp(-(r / 2.5) ** 2) * 0.75)
    high = np.maximum(high, storm) * (1.0 - (1.0 - eye) * 0.94)
    # (Heaps on everything thick: the tops of towers.)
    lumps = (1.0 - np.abs(spectral(1.1, 30.0, 420.0, 71))) * 0.8 + spectral(1.0, 40.0, 1100.0, 72) * 0.5
    towers = smooth(-0.8, 1.6, spectral(1.5, 3.0, 40.0, 73))
    high = np.clip(high * (1.0 + (0.08 + 0.26 * towers) * lumps * smooth(0.08, 0.50, high) * (1.0 - 0.72 * shield)), 0.0, 1.0)
    return high, lit(high, *MOON), lit(high, *SUN)


def lit(high, towards, falls):
    """How clouds as `high` as that are lit from `towards`, as the eye sees them: by how squarely the light falls on
    them, and how much cloud it has come through till then, which throws it about."""
    across, north = np.array(towards) / np.hypot(*towards)
    x, y = grid()
    up = high * (HIGH / SIDE)
    begins = up * 0.95 - 0.004 * HIGH / SIDE
    between = np.zeros_like(up)
    far, step = 0.35 / 4096, 0.9 / 4096
    while far < 0.030:
        between += np.clip((at(up, x + across * far, y + north * far) - begins - falls * far) / (0.10 * HIGH / SIDE), 0.0, 1.0) * step
        step *= 1.22
        far += step
    between /= HIGH / SIDE
    through = 0.62 * np.exp(-between * 3.4) + 0.38 * np.exp(-between * 0.55)
    # (How steeply they rise towards the light, in the small and in the large.)
    rises = np.zeros_like(up)
    for wide, much in ((1.3 / 4096, 0.34), (5.0 / 4096, 0.75), (20.0 / 4096, 1.2)):
        gx, gy = slopes(blurred(up, wide))
        rises += (gx * across + gy * north) * much
    squarely = 0.5 - 0.5 * np.tanh(rises / (falls * 1.6 + 0.10))
    return np.clip(through * (0.16 + 1.10 * squarely), 0.0, 1.0)


# ---- The lands ---------------------------------------------------------------------------------


def lands():
    """How the moon lights the lands (0..1), how far each place is from the shore (0..1, a half on it), how thick the
    lights are (0..1), and the cities: where each is and how large, the largest first."""
    x, y = grid()
    bend_x, bend_y = spectral(1.75, 3.0, 500.0, 101) * 0.014, spectral(1.75, 3.0, 500.0, 102) * 0.014
    plain = at(spectral(2.0, 1.0, 14.0, 103), x + bend_x, y + bend_y)
    # (Where there is to be land and where sea: a continent over the right of the picture, islands before it, sea under the storm.)
    for cx, cy, wide, much in ((0.66, 0.26, 0.13, 1.5), (0.86, 0.34, 0.15, 1.1), (0.55, 0.45, 0.10, 1.0), (0.40, 0.22, 0.115, -1.9), (0.30, 0.42, 0.10, 0.9), (0.16, 0.24, 0.10, 0.9), (0.50, 0.12, 0.07, 0.7), (0.50, 0.33, 0.045, -1.1), (0.20, 0.60, 0.12, 1.1), (0.72, 0.72, 0.12, 1.0), (0.45, 0.80, 0.11, -1.2)):
        dx, dy = off(x + bend_x, y + bend_y, cx, cy)
        plain = plain * 1.0 + much * np.exp(-(dx * dx + dy * dy) / (2 * wide * wide))
    rough = at(spectral(1.45, 10.0, 1400.0, 104), x + bend_x * 0.4, y + bend_y * 0.4)
    height = plain * 0.62 + rough * 0.20 - 0.10
    land = height > 0.0
    shore = np.clip(0.5 + (blurred(land.astype(np.float32), 1.3 / 4096) - 0.5) * 0.45 + np.clip(height, -0.5, 0.5) * 0.5, 0.0, 1.0)

    # Mountains, in chains where the lands were pushed together: ridges with valleys worn into their sides.
    chain = at(spectral(1.9, 1.5, 9.0, 111), x + bend_x * 1.5, y + bend_y * 1.5)
    belts = np.exp(-(chain / 0.42) ** 2) * smooth(0.05, 0.60, height)
    ridges = np.zeros((N, N), np.float32)
    weight = np.ones((N, N), np.float32)
    worn_x, worn_y = bend_x * 0.25, bend_y * 0.25
    for k, (lo, hi, much) in enumerate(((14, 34, 1.0), (34, 80, 0.55), (80, 190, 0.30), (190, 440, 0.17), (440, 1000, 0.09))):
        n = 1.0 - np.abs(at(spectral(0.9, lo, hi, 120 + k), x + worn_x, y + worn_y)) * 1.05
        n = np.clip(n, 0.0, 1.0) ** 1.25
        ridges += n * weight * much
        weight = np.clip(n * 1.35, 0.15, 1.0)
    hills = belts * ridges * 0.62 + smooth(0.0, 0.9, height) * (0.16 * ridges + 0.03 * rough)
    up = np.where(land, hills, 0.0).astype(np.float32) * 0.0022
    gx, gy = slopes(up)
    towards, falls = MOON
    facing = (gx * towards[0] + gy * towards[1]) / np.hypot(*towards)
    shade = np.exp(-shaded(up, towards, falls, 0.012) * 2400.0)
    # Woods are dark, deserts and snow are not.
    dry = smooth(-0.6, 1.3, at(spectral(1.8, 1.5, 12.0, 131), x + bend_x, y + bend_y))
    snow = smooth(0.80, 1.25, belts * ridges + rough * 0.05)
    grey = 0.24 + 0.30 * dry + 0.10 * np.clip(rough, -1.5, 1.5) * 0.4
    grey = grey * (1 - snow) + 0.95 * snow
    moonlit = np.clip(grey * np.clip(0.62 - facing * 1.9, 0.05, 1.5) * (0.30 + 0.70 * shade), 0.0, 1.0)

    # Towns: a few great ones, many small, on low land by the sea and in the valleys, thick here and thin there.
    rng = np.random.default_rng(140)
    flat = small(np.where(land, 1.0, 0.0).astype(np.float32), N // 512)
    steep = small((belts * ridges).astype(np.float32), N // 512)
    coast = blurred(flat, 0.012)
    folk = small(at(spectral(1.3, 2.0, 40.0, 141), x, y), N // 512)
    good = np.where(flat > 0.97, 1.0, 0.0) * np.exp(-steep * 6.0) * (0.15 + 4.0 * coast * (1.0 - coast)) * np.exp(folk * 1.25)
    places = []
    chance = (good / good.sum()).ravel()
    free = np.ones_like(chance)
    gx5, gy5 = np.meshgrid((np.arange(512) + 0.5) / 512, (np.arange(512) + 0.5) / 512)
    for k in range(TOWNS):
        size = float((1.0 / (1.0 + k * 0.20)) ** 0.66)
        p = chance * free
        if p.sum() <= 0:
            break
        i = rng.choice(len(p), p=p / p.sum())
        cx, cy = (i % 512 + rng.random()) / 512, (i // 512 + rng.random()) / 512
        places.append((cx, cy, size))
        if k < 160:
            dx, dy = off(gx5, gy5, cx, cy)
            apart = 0.006 + 0.030 * size
            free *= (1.0 - 0.97 * np.exp(-(dx * dx + dy * dy) / (2 * apart * apart))).ravel()
    lights = town_lights(places, land, rng)
    return moonlit, shore, lights, places


def town_lights(places, land, rng):
    """How thick the lights are: streets that run out from each town's middle and branch, the lamps along the roads
    from one to the next, and the glow of it all in the air."""
    seen = np.zeros(N * N, np.float32)

    def lamps(px, py, much):
        ix, iy = np.floor(px * N).astype(np.int64) % N, np.floor(py * N).astype(np.int64) % N
        np.add.at(seen, iy * N + ix, np.broadcast_to(np.asarray(much, np.float32), ix.shape))

    for cx, cy, size in places:
        wide = 0.00036 + 0.0150 * size ** 1.45
        # Its quarters: a middle and the places that have grown into it, each thick in the middle, on streets that
        # cross at right angles.
        quarters = 1 + int(size * 26)
        for q in range(quarters):
            here = 1.0 if q == 0 else 0.16 + 0.55 * rng.random() ** 2
            go, out_ = rng.random() * TAU, 0.0 if q == 0 else wide * (0.25 + 1.15 * rng.random() ** 0.8)
            qx, qy = cx + np.cos(go) * out_, cy + np.sin(go) * out_
            span = wide * (0.50 if q == 0 else 0.10 + 0.26 * rng.random())
            many = int(24 * (0.4 + 1.6 * rng.random() ** 2) + 30000 * size ** 1.5 * here ** 1.6)
            a = rng.random(many) * TAU
            r = span * 0.55 * rng.gamma(1.2, 0.62, many)
            squeeze, tilt = 0.55 + 0.45 * rng.random(), rng.random() * TAU
            u, v = np.cos(a) * r, np.sin(a) * r * squeeze
            street = max(span * 0.085, 0.9 / 4096)
            which = rng.random(many)
            u = np.where(which < 0.40, np.round(u / street) * street, u)
            v = np.where((which > 0.40) & (which < 0.80), np.round(v / street) * street, v)
            lamps(qx + u * np.cos(tilt) - v * np.sin(tilt), qy + u * np.sin(tilt) + v * np.cos(tilt), 0.60)
        # The roads out of it, which bend, thinner lit the farther out.
        spokes = int(8 * size + 1.5) if size > 0.07 else 0
        for spoke in range(spokes):
            go = rng.random() * TAU
            length = wide * (0.9 + 2.2 * rng.random())
            steps = max(int(length * 4096 * 1.1), 6)
            bend = np.cumsum(rng.normal(size=steps) * 0.060)
            px = cx + np.cumsum(np.cos(go + bend)) * length / steps
            py = cy + np.cumsum(np.sin(go + bend)) * length / steps
            keep = rng.random(steps) < np.linspace(0.90, 0.10, steps)
            lamps(px[keep] + rng.normal(size=keep.sum()) * 0.7 / 4096, py[keep] + rng.normal(size=keep.sum()) * 0.7 / 4096, 0.8)
    # The roads between the larger towns that are neighbours (none nearer to both): a thread, broken here and there.
    larger = [p for p in places if p[2] > 0.030]
    px, py, sizes = (np.array([p[k] for p in larger]) for k in range(3))
    for i in range(len(larger)):
        dx, dy = (px - px[i] + 0.5) % 1 - 0.5, (py - py[i] + 0.5) % 1 - 0.5
        d = np.hypot(dx, dy)
        for j in np.argsort(d)[1:8]:
            ex, ey = (px - px[j] + 0.5) % 1 - 0.5, (py - py[j] + 0.5) % 1 - 0.5
            between = np.maximum(d, np.hypot(ex, ey))
            between[[i, j]] = 9.0
            if j < i or d[j] > 0.060 or between.min() < d[j] * 0.98:
                continue
            steps = max(int(d[j] * 4096), 4)
            s = np.linspace(0, 1, steps)
            wander = np.cumsum(rng.normal(size=steps)) / np.sqrt(steps)
            away = (wander - s * wander[-1]) * 0.16 * d[j]
            qx, qy = px[i] + dx[j] * s - dy[j] / d[j] * away, py[i] + dy[j] * s + dx[j] / d[j] * away
            dry = land[np.floor(qy * N).astype(int) % N, np.floor(qx * N).astype(int) % N]
            strong = min(sizes[i], sizes[j])
            there = 0.5 + 0.5 * np.sin(np.cumsum(rng.normal(size=steps)) * 0.16)
            keep = dry & (rng.random(steps) < 0.25 + there * (0.55 + 1.8 * strong))
            lamps(qx[keep], qy[keep], 0.75 + 2.2 * strong)
    seen = seen.reshape(N, N) * (N / 4096.0) ** 2
    seen = np.where(land, seen, seen * 0.02)
    # (None without its glow in the air round it.)
    # (Each lamp on its own over the texels next to it: cut off any sharper it would ring all round.)
    lamp = seen
    for axis in (0, 1):
        lamp = lamp * 0.5 + (np.roll(lamp, 1, axis) + np.roll(lamp, -1, axis)) * 0.25
    soft = lamp * 0.80 + blurred(seen, 2.2 / 4096) * 0.34 + blurred(seen, 11.0 / 4096) * 0.16
    return np.clip(1.0 - np.exp(-np.maximum(soft, 0.0) * 0.62), 0.0, 1.0)


# ---- Written down ------------------------------------------------------------------------------


def write(folder, name, field, quality, by=1):
    picture = np.clip(small(field, by) if by > 1 else field, 0.0, 1.0) * 255.0
    # (A hair of noise before it is cut to whole levels: no steps in what falls off slowly.)
    picture = picture + (np.random.default_rng(5).random(picture.shape) - 0.5) * 0.9
    # North is up in the picture, as in an atlas.
    data = np.clip(np.round(picture), 0, 255).astype(np.uint8)[::-1]
    path = os.path.join(folder, name + ".jpg")
    Image.fromarray(data).save(path, quality=quality, optimize=True)
    print(f"  {name}.jpg {data.shape[0]} across, {os.path.getsize(path) / 1e6:.2f} MB")


def main():
    global N
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--out", default="crates/ta_render/orbit")
    args.add_argument("--size", type=int, default=4096)
    args.add_argument("--only", choices=("clouds", "land"))
    args.add_argument("--preview")
    a = args.parse_args()
    N = a.size
    os.makedirs(a.out, exist_ok=True)
    shown = {}
    begun = time.time()
    if a.only != "land":
        high, moon, sun = clouds()
        print(f"the weather in {time.time() - begun:.1f} s")
        write(a.out, "clouds_high", high, 74)
        write(a.out, "clouds_moon", moon, 70)
        write(a.out, "clouds_sun", sun, 70, 2)
        shown |= {"clouds_high": high, "clouds_moon": moon, "clouds_sun": sun}
    begun = time.time()
    if a.only != "clouds":
        moonlit, shore, lights, places = lands()
        print(f"the lands in {time.time() - begun:.1f} s, {len(places)} towns")
        write(a.out, "land_lit", moonlit, 74, 2)
        write(a.out, "land_shore", shore, 84, 2)
        write(a.out, "land_lights", np.sqrt(lights), 80)
        with open(os.path.join(a.out, "places.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.writelines(f"{x:.4f} {y:.4f} {size:.3f}\n" for x, y, size in places)
        shown |= {"land_lit": moonlit, "land_shore": shore, "land_lights": np.sqrt(lights)}
    if a.preview:
        os.makedirs(a.preview, exist_ok=True)
        for name, field in shown.items():
            Image.fromarray((np.clip(small(field, max(N // 1024, 1)), 0, 1) * 255).astype(np.uint8)[::-1]).save(os.path.join(a.preview, name + ".png"))


if __name__ == "__main__":
    main()
