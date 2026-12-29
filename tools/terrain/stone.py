"""What the ground's materials (`detail.py`) and the walls' faces (`walls.py`) are built of: slabs,
stones and cracks laid one over another on a torus, as rock breaks and gathers. (Noise and
cellular patterns alone read as leather, dried mud or paving.) Heights are in texels, up out of
the ground or out of the wall; every map is N texels a side and tiles.
"""
import numpy as np

N = 512
YS, XS = np.mgrid[0:N, 0:N].astype(float)


def fbm(r, octaves, start=4, gain=0.5):
    """Periodic value noise, `start` waves a tile in its broadest octave; -1..1 or so."""
    out = np.zeros((N, N))
    amp, total, f = 1.0, 0.0, start
    for _ in range(octaves):
        g = r.uniform(-1, 1, (f, f))
        x = np.arange(N) * f / N
        i = x.astype(int)
        t = x - i
        t = t * t * t * (t * (t * 6 - 15) + 10)
        a, b = g[np.ix_(i % f, i % f)], g[np.ix_(i % f, (i + 1) % f)]
        c, d = g[np.ix_((i + 1) % f, i % f)], g[np.ix_((i + 1) % f, (i + 1) % f)]
        ty, tx = t[:, None], t[None, :]
        out += amp * ((a * (1 - tx) + b * tx) * (1 - ty) + (c * (1 - tx) + d * tx) * ty)
        total += amp
        amp *= gain
        f *= 2
        if f > N // 2:
            break
    return out / total


def blur(a, s):
    """`a` softened over `s` texels."""
    f = np.fft.fftfreq(N)
    k = np.exp(-2 * (np.pi * s) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(a) * k))


def wrap(d):
    """A distance along the torus, the short way round."""
    return (d + N / 2) % N - N / 2


def bilinear(t, u, v):
    """`t` at (u, v), in tiles."""
    u, v = (u % 1.0) * N, (v % 1.0) * N
    x0, y0 = np.floor(u).astype(int), np.floor(v).astype(int)
    fx, fy = u - x0, v - y0
    x0, y0 = x0 % N, y0 % N
    x1, y1 = (x0 + 1) % N, (y0 + 1) % N
    return (t[y0, x0] * (1 - fx) + t[y0, x1] * fx) * (1 - fy) + (t[y1, x0] * (1 - fx) + t[y1, x1] * fx) * fy


def around(cx, cy, reach):
    """The texels within `reach` of (cx, cy) on the torus, and how far each lies from it."""
    iy = np.arange(int(cy) - reach, int(cy) + reach + 1)
    ix = np.arange(int(cx) - reach, int(cx) + reach + 1)
    return np.ix_(iy % N, ix % N), (iy - cy)[:, None], (ix - cx)[None, :]


def slabs(r, h, tone, count, size, aspect, turn, lift, tilt, fall, spread):
    """Lays `count` slabs over `h`, each a flat broken face: `size` (least, most) half their
    length, `aspect` their width over it, `turn` how far askew they lie (radians), `lift` how far
    they stand out of what is there and `tilt` how far their faces lean (of their size), `fall`
    how steeply their sides drop over `spread` texels. What stands out furthest shows; each
    leaves a tone of its own in `tone`."""
    for _ in range(count):
        a = size[0] * (size[1] / size[0]) ** (r.random() ** 1.6)
        b = a * r.uniform(*aspect)
        cx, cy = r.uniform(0, N, 2)
        ang = r.normal(0, turn)
        ca, sa = np.cos(ang), np.sin(ang)
        at, dy, dx = around(cx, cy, min(int(np.ceil(np.hypot(a, b) + spread + 2)), N // 2 - 1))
        u, v = dx * ca + dy * sa, -dx * sa + dy * ca
        # Its outline: a box out of true, its corners broken off.
        s1, s2 = r.uniform(-0.25, 0.25, 2)
        cut = r.uniform(0.75, 1.25) * (a + b)
        d = np.maximum.reduce([np.abs(u + v * s1) - a, np.abs(v + u * s2) - b, (np.abs(u) + np.abs(v) - cut) * 0.707])
        gx, gy = r.normal(0, tilt, 2)
        here = h[at]
        base = np.median(here[d < 0]) if (d < 0).any() else here.mean()
        z = base + lift * a * r.uniform(0.35, 1.0) + gx * u + gy * v - np.maximum(d, 0) * fall
        over = (d < spread) & (z > here)
        h[at] = np.where(over, z, here)
        tone[at] = np.where(over & (d < 1), r.normal(0, 1), tone[at])


def stones(r, h, tone, count, size, lift, squash=(0.55, 1.0), bury=0.35, tonal=1.0, angular=0.0):
    """Lays `count` stones over `h`: `size` (least, most) half their length, `lift` their height
    over it, `bury` how much of that lies in the ground; `angular`: with flats on them."""
    for _ in range(count):
        a = size[0] * (size[1] / size[0]) ** (r.random() ** 1.7)
        b = a * r.uniform(*squash)
        cx, cy = r.uniform(0, N, 2)
        t = r.uniform(0, np.pi)
        ca, sa = np.cos(t), np.sin(t)
        at, dy, dx = around(cx, cy, int(np.ceil(a * 1.25 + 2)))
        u, v = (dx * ca + dy * sa) / a, (-dx * sa + dy * ca) / b
        # Its outline a little out of round.
        th = np.arctan2(v, u)
        ph = r.uniform(0, 6.28, 3)
        d = np.hypot(u, v) / (1 + 0.07 * np.sin(2 * th + ph[0]) + 0.06 * np.sin(3 * th + ph[1]) + 0.03 * np.sin(5 * th + ph[2]))
        if angular > 0:
            for _k in range(5):
                q = r.uniform(0, 6.28)
                d = np.maximum(d, (u * np.cos(q) + v * np.sin(q)) / r.uniform(0.62, 0.95) * angular + d * (1 - angular))
        dome = np.sqrt(np.clip(1 - d * d, 0, 1))
        if angular > 0:
            dome = np.minimum(dome, r.uniform(0.55, 0.85) + (u * r.normal(0, 0.25) + v * r.normal(0, 0.25)))
        here = h[at]
        inside = d < 1
        if not inside.any():
            continue
        z = np.median(here[inside]) + (dome - bury) * a * lift * r.uniform(0.7, 1.15)
        over = inside & (z > here)
        h[at] = np.where(over, z, here)
        tone[at] = np.where(over, r.normal(0, tonal), tone[at])


def cracks(r, count, width, length, fork=0.5, wander=0.35):
    """Cracks that run, fork and end: how near each place is to one (0..1), the great ones wider."""
    m = np.zeros((N, N))
    todo = [(r.uniform(0, N), r.uniform(0, N), r.uniform(0, 6.28), width, length, 0) for _ in range(count)]
    while todo:
        x, y, a, w, l, deep = todo.pop()
        n = int(l)
        way = a
        next_ = r.uniform(18, 60) / max(fork, 1e-3)
        for i in range(n):
            if r.random() < 0.10:
                way = a + r.normal(0, wander)
            x += np.cos(way) * 1.5
            y += np.sin(way) * 1.5
            ww = w * (1 - i / n) ** 0.6 + 0.35
            at, dy, dx = around(x, y, int(np.ceil(ww + 1.5)))
            m[at] = np.maximum(m[at], np.clip(ww + 0.7 - np.hypot(dy, dx), 0, 1))
            if deep < 2 and i > next_:
                next_ = i + r.uniform(18, 60) / max(fork, 1e-3)
                todo.append((x, y, a + r.choice([-1, 1]) * r.uniform(0.4, 1.1), w * 0.6, l * r.uniform(0.25, 0.5), deep + 1))
    return m


def slope(h):
    """How steeply `h` rises to the right and down (texels a texel)."""
    return (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * 0.5, (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * 0.5


def occlusion(h):
    """How much of the sky each place of `h` sees (0..1): its horizon in eight directions."""
    seen = np.zeros((N, N))
    for a in np.arange(8) * np.pi / 4:
        dx, dy = np.cos(a), np.sin(a)
        top = np.zeros((N, N))
        for s in (1, 2, 3, 5, 8, 12, 18, 27):
            o = np.roll(h, (-int(round(dy * s)), -int(round(dx * s))), (0, 1))
            top = np.maximum(top, (o - h) / s)
        seen += 1 - top / np.sqrt(1 + top * top)
    return seen / 8
