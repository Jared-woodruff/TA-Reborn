"""The faces of the worlds' walls (original art for TA Reborn; drawn by `detail.py`): broken crag, a
canyon's jointed beds, basalt columns and a metal world's hull, each a tile of relief that the
terrain shader lays on the steep ground, upright, at two sizes at once.

Each is a 512x512 PNG of four channels: R how light or dark it is there (128 as its colour), its
stones' own tones and the dark in its gaps; G and B its relief's slope across and down (128 none,
`SLOPE` at either end: the slopes themselves, because eight bits of height are too coarse for
broad faces); A its height (0 deepest, 255 furthest out of the wall). `RANGE` texels lie between
the deepest and the furthest (`ta_render::terrain_detail` and terrain.wgsl hold both figures).
"""
import numpy as np

from stone import N, XS, YS, blur, bilinear, fbm, occlusion, slabs, wrap

SLOPE = 2.5
RANGE = 176.0


def crag(seed=7):
    """Broken stone: great blocks heaped against the face with black gaps between them, their
    faces plain, small ones fallen on their ledges."""
    r = np.random.default_rng(seed)
    x = np.arange(N) / N
    wander = fbm(r, 3, 3) * 0.12
    down = np.sin((x[None, :] + wander) * 2 * np.pi * 2 + 1.0) + 0.7 * np.sin((x[None, :] + wander) * 2 * np.pi * 5 + 2.0)
    h = down * 11 + fbm(r, 3, 2) * 20
    tone = fbm(r, 3, 4) * 0.8
    slabs(r, h, tone, 34, (56, 105), (0.45, 0.9), 0.5, 0.30, 0.30, 2.0, 16)
    slabs(r, h, tone, 120, (26, 56), (0.45, 1.0), 0.6, 0.34, 0.36, 2.2, 12)
    slabs(r, h, tone, 170, (11, 26), (0.45, 1.0), 0.7, 0.30, 0.40, 2.2, 8)
    slabs(r, h, tone, 260, (5, 11), (0.5, 1.0), 0.9, 0.24, 0.40, 2.0, 5)
    # Its edges worn a little, its faces pitted a little.
    return blur(h, 0.8) + fbm(r, 5, 24, 0.75) * 1.0, tone


def strata(seed=7):
    """A canyon's wall: thick beds broken into blocks along their joints, some fallen out; thin
    beds; and soft ones between, worn back under the hard and sloping out to their feet."""
    r = np.random.default_rng(seed)
    fbm(r, 3, 2)
    x = np.arange(N) / N
    # The wall goes in and out in bays, all its beds together, and a cleft here and there cuts them.
    w1 = fbm(r, 3, 3) * 0.05
    u = x[None, :] + w1
    bays = (np.sin(u * 2 * np.pi * 2 + 0.7) * 0.6 + np.sin(u * 2 * np.pi * 3 + 2.1) * 0.5 + np.sin(u * 2 * np.pi * 5 + 4.0) * 0.2) * 17
    cleft = np.zeros((N, N))
    for cx, wide, deep in ((0.21, 20, 26), (0.68, 30, 30)):
        d = np.abs(wrap(XS - cx * N + w1 * N * 2.0 + fbm(r, 4, 5) * 26))
        cleft = np.maximum(cleft, np.clip(1 - d / wide, 0, 1) ** 0.8 * deep)
    bays = bays - cleft + fbm(r, 4, 4) * 5
    # The beds, from the top down.
    kinds = ["hard", "soft", "thin", "hard", "soft", "hard", "thin", "soft"]
    thick = {"hard": (58, 92), "soft": (34, 56), "thin": (30, 52)}
    raw = [(k, r.uniform(*thick[k])) for k in kinds]
    total = sum(t for _, t in raw)
    beds, y = [], 0.0
    for k, t in raw:
        beds.append((k, y, t * N / total))
        y += t * N / total
    warp = fbm(r, 3, 2) * 9 + fbm(r, 3, 9) * 2.5
    yy = (YS + warp) % N
    h, tone, soft, cut = np.zeros((N, N)), np.zeros((N, N)), np.zeros((N, N)), np.zeros((N, N))

    def rows(top, deep, spacing, out, missing, tonal):
        """One bed of blocks from `top`, `deep` thick, a joint every `spacing` or so."""
        xs, p = [], r.uniform(0, spacing)
        while p < N - spacing * 0.45:
            xs.append(p)
            p += spacing * r.uniform(0.55, 1.6)
        xs = np.array(xs)
        n = len(xs)
        px = (XS + fbm(r, 4, 5) * 12 - xs[0]) % N
        edge = np.append(xs - xs[0], N)
        k = np.clip(np.searchsorted(edge, px, "right") - 1, 0, n - 1)
        r.uniform(-1, 1, n)
        inside = (yy >= top) & (yy < top + deep)
        ds = np.minimum(px - edge[k], edge[k + 1] - px)
        dv = np.minimum(np.maximum(yy - top, 0), np.maximum(top + deep - yy, 0))
        d = np.minimum(ds, dv + 1.5)
        # Each its own way out of the wall and its own lean; some are gone.
        gone = r.random(n) < missing
        o = np.where(gone, -r.uniform(14, 24, n), r.uniform(-1, 1, n) * 5.0) + out
        lean, nod = r.normal(0, 0.10, n), r.normal(0.02, 0.05, n)
        mid = (edge[:-1] + edge[1:]) / 2
        z = o[k] + lean[k] * (px - mid[k]) + nod[k] * (yy - top - deep / 2)
        # Worn at its edges, cracked along them.
        worn = 5.0 + 2.5 * fbm(r, 3, 12)
        z = z - np.clip(1 - d / np.maximum(worn, 1.5), 0, 1) ** 2 * 5.5 - np.clip(1 - ds / 2.2, 0, 1) * 5
        h[:] = np.where(inside, z, h)
        tone[:] = np.where(inside, tonal + r.normal(0, 0.55, n)[k], tone)
        cut[:] = np.where(inside, np.maximum(cut, np.clip(1 - ds / 2.5, 0, 1)), cut)

    for kind, top, deep in beds:
        base = {"hard": 0.9, "soft": -1.3, "thin": 0.1}[kind] + r.normal(0, 0.9)
        if kind == "hard":
            rows(top, deep, deep * 1.7, 9.0, 0.16, base)
        elif kind == "thin":
            p = top
            while p < top + deep - 3:
                t = min(r.uniform(7, 15), top + deep - p)
                rows(p, t, t * 6.5, r.uniform(-3, 7), 0.10, base + r.normal(0, 0.9))
                p += t
        else:
            inside = (yy >= top) & (yy < top + deep)
            f = np.clip((yy - top) / deep, 0, 1)
            z = -13 + 19 * f ** 1.4 + np.sin(yy * 2 * np.pi / 5.5 + fbm(r, 3, 6) * 3) * 0.7 * (1 - f)
            h[:] = np.where(inside, z, h)
            soft[:] = np.where(inside, 1, soft)
            tone[:] = np.where(inside, base, tone)
    h = h + bays
    # The faces' own breaks, few on the soft beds, whose rubble lies at their feet.
    keep, kept = h.copy(), tone.copy()
    slabs(r, h, tone, 150, (12, 34), (0.3, 0.8), 0.10, 0.10, 0.07, 2.6, 6)
    slabs(r, h, tone, 300, (4, 12), (0.35, 0.9), 0.25, 0.17, 0.2, 2.5, 4)
    s = blur(soft, 1.5) * 0.7
    h = h * (1 - s) + (keep * 0.5 + h * 0.5) * s
    tone = tone * (1 - s) + kept * s
    return h - cut * 3 + fbm(r, 5, 32, 0.7) * 0.7, tone


def columns(seed=7):
    """Basalt: rows of columns one behind the other, broken off at every height, jointed across."""
    r = np.random.default_rng(seed)
    n = 18
    wide = N / n
    lean = fbm(r, 2, 2) * 12
    h, tone = np.full((N, N), -60.0), np.zeros((N, N))
    depth = wide * 0.72
    bays = (np.sin(XS / N * 2 * np.pi * 2 + 0.4) * 0.8 + np.sin(XS / N * 2 * np.pi * 3 + 2.0) * 0.7) + fbm(r, 3, 3) * 1.3
    for row in range(5):
        jit, w = r.uniform(-0.16, 0.16, n), r.uniform(0.92, 1.1, n)
        px = (XS + lean) / wide - (row % 2) * 0.5
        best, who, across = np.full((N, N), 1e9), np.zeros((N, N), int), np.zeros((N, N))
        for i in range(n):
            q = (px - i - jit[i] + n / 2) % n - n / 2
            d = np.abs(q) / w[i]
            near = d < best
            best, who, across = np.where(near, d, best), np.where(near, i, who), np.where(near, q / w[i], across)
        # Its faces: a flat one to the front, two turned away.
        turn = r.uniform(-0.22, 0.22, n)[who]
        s = across + turn * 0.35
        front = np.where(np.abs(s) < 0.24, 1.0, 1.0 - (np.abs(s) - 0.24) * 1.75)
        z = row * depth + front * depth * 0.55 + turn * across * 6
        # A stretch of it from a head to a foot; the farther out, the shorter. (The first row is whole.)
        there, head_d = np.ones((N, N), bool), np.full((N, N), 99.0)
        if row > 0:
            there[:] = False
            for _ in range(2):
                head = r.uniform(0, N, n)
                # (Neighbours break off near each other's heights, in steps.)
                head = (head * 0.35 + (np.sin(np.arange(n) / n * 2 * np.pi * r.integers(1, 3) + r.uniform(0, 6)) * 0.3 + r.uniform(0, 1)) * N * 0.65) % N
                long_ = r.uniform(0.18, 0.42, n) * N * (1.15 - row * 0.2)
                tilt = r.uniform(-0.25, 0.25, n)[who] * across * wide * 0.5
                f = (YS + tilt - head[who]) % N
                on = f < long_[who]
                there |= on
                head_d = np.where(on, np.minimum(head_d, f), head_d)
            there &= bays > -1.6 + row * 0.62
        z = z - np.clip(1 - head_d / 3.0, 0, 1) ** 2 * 3
        # Its cross joints: each length of it a little out of line with the next.
        step = r.uniform(26, 60, n)[who]
        lengths = np.round(N / step)
        f = (YS + r.uniform(0, N, n)[who]) / N * lengths
        part = f - np.floor(f)
        # (Counted round, so that the length lying over the tile's edge is one and the same.)
        length = np.floor(f) % lengths
        z = z + np.sin(length * 12.9 + who * 78.2 + row) * 1.6 - np.clip(1 - np.minimum(part, 1 - part) * step / 1.8, 0, 1) * 3.2
        z = z - np.clip(1 - (0.5 - best) * wide / 1.8, 0, 1) * 6
        t = r.normal(0, 0.8, n)[who] + np.sin(length * 7.7 + who * 3.1) * 0.35
        up = there & (z > h)
        h, tone = np.where(up, z, h), np.where(up, t, tone)
    h += fbm(r, 3, 3) * 6
    slabs(r, h, tone, 160, (5, 16), (0.5, 1.2), 0.5, 0.12, 0.25, 2.4, 4)
    return h + fbm(r, 5, 24, 0.75) * 1.3, tone


def hull(seed=5):
    """A metal world's wall: plates of every size at their own depths, riveted; ribs, louvres,
    hatches, openings with pipes in them; and longer pipes clamped over it all, along and down."""
    r = np.random.default_rng(seed)
    h, tone = np.zeros((N, N)), np.zeros((N, N))

    def cuts(n):
        e = np.concatenate([[0], np.cumsum(r.uniform(0.7, 1.3, n))])
        return np.round(e / e[-1] * N).astype(int)

    panels = []

    def split(x0, y0, x1, y1, deep):
        """A bay cut in two, and again."""
        w, t = x1 - x0, y1 - y0
        if deep < 3 and max(w, t) > 44 and r.random() < (1.0, 0.8, 0.5)[deep]:
            if w * r.uniform(0.7, 1.4) > t:
                c = int(x0 + w * r.choice([0.33, 0.5, 0.5, 0.67]))
                split(x0, y0, c, y1, deep + 1)
                split(c, y0, x1, y1, deep + 1)
            else:
                c = int(y0 + t * r.choice([0.33, 0.5, 0.67]))
                split(x0, y0, x1, c, deep + 1)
                split(x0, c, x1, y1, deep + 1)
        else:
            panels.append((x0, y0, x1, y1))

    xs, bays = cuts(4), [cuts(3) for _ in range(4)]
    for i in range(4):
        for j in range(3):
            split(xs[i], bays[i][j], xs[i + 1], bays[i][j + 1], 1)
    for x0, y0, x1, y1 in panels:
        w, t = x1 - x0, y1 - y0
        s = (slice(y0, y1), slice(x0, x1))
        X, Y = XS[s] - x0, YS[s] - y0
        edge = np.minimum(np.minimum(X, w - 1 - X), np.minimum(Y, t - 1 - Y))
        z = np.full((t, w), float(r.choice([-9, -3, 0, 2, 4, 7], p=[0.10, 0.18, 0.24, 0.22, 0.18, 0.08])))
        own = np.full((t, w), r.normal(0, 0.7))
        z -= (1 - np.clip(edge / 3.0, 0, 1)) * 3.4
        inner, kind = edge > 9, r.random()
        if kind < 0.16 and min(w, t) > 34:
            # Louvres.
            z = np.where(inner, z - 5.5 + (Y % 11) / 11.0 * 6.5, z)
            own = np.where(inner, own - 0.6, own)
        elif kind < 0.32 and w > 40:
            # Ribs, upright.
            f = np.abs(((X - 9) % 14) / 14.0 - 0.5) * 2
            z = np.where(edge > 6, z + np.sqrt(np.clip(1 - f * f, 0, 1)) * 4.5 - 2.0, z)
        elif kind < 0.44 and min(w, t) > 44:
            # A hatch: a plate over the opening, its handle.
            z = np.where(inner, z + 3.0, z) - np.clip(1 - np.abs(edge - 9) / 1.8, 0, 1) * 4
            z = np.where((np.abs(X - w * 0.5) < w * 0.16) & (np.abs(Y - t * 0.5) < 2.6), z + 4, z)
            own = np.where(inner, own + 0.35, own)
        elif kind < 0.54 and min(w, t) > 40:
            # An opening with pipes in it.
            f = np.abs((((X - 9) / max(w - 18, 1) * 3) % 1.0) - 0.5) * 2
            z = np.where(inner, z - 13 + np.sqrt(np.clip(1 - f * f, 0, 1)) * 10, z)
            own = np.where(inner, own - 0.8, own)
        elif kind < 0.66:
            # A brace across it.
            z = np.where((np.abs(X / w - Y / t) * min(w, t) * 0.7 < 5) & (edge > 3), z + 3.2, z)
        if kind >= 0.44 or kind < 0.32:
            # Rivets round its edge.
            u = np.where(np.minimum(X, w - 1 - X) < np.minimum(Y, t - 1 - Y), Y, X)
            z = z + np.sqrt(np.clip(1 - (np.hypot(np.abs((u % 13) - 6.5), edge - 6.0) / 2.1) ** 2, 0, 1)) * 1.8
        h[s], tone[s] = z, own

    def pipe(at, wide, down, own):
        nonlocal h, tone
        a, b = (XS, YS) if down else (YS, XS)
        d = np.abs(wrap(a - at)) / wide
        z = np.sqrt(np.clip(1 - d * d, 0, 1)) * wide * 1.15 + 3
        collar = np.abs((b + at * 3.1) % 102.4 - 51.2) < 6
        z = np.where(collar & (d < 1.35), np.sqrt(np.clip(1 - (d / 1.35) ** 2, 0, 1)) * wide * 1.5 + 3, z)
        on = ((d < 1) | (collar & (d < 1.35))) & (z > h)
        h, tone = np.where(on, z, h), np.where(on, own + np.where(collar, -0.5, 0.0), tone)

    for at, wide, down, own in ((92, 8, False, 0.9), (110, 5, False, -0.6), (338, 11, False, 0.2), (205, 6, True, 0.6), (219, 6, True, 0.0), (428, 9, True, -0.4)):
        pipe(at, wide, down, own)
    # (Turned on the torus, so that no plate's edge lies along the tile's.)
    h, tone = np.roll(blur(h, 0.7), (23, 31), (0, 1)), np.roll(tone, (23, 31), (0, 1))
    # What ran down it: grime from under every edge.
    q = np.random.default_rng(seed + 1)
    edge = np.clip((np.roll(h, 2, 0) - h) / 4, 0, 1) * q.uniform(0, 1, (1, N)) ** 2
    grime, run = np.zeros((N, N)), np.zeros(N)
    for _ in range(2):
        for y in range(N):
            run = np.maximum(run * 0.975, edge[y])
            grime[y] = run
    return h, tone * 0.8 - blur(grime, 0.8) * 2.2 + fbm(np.random.default_rng(3), 4, 4) * 0.8


WALLS = [("crag", crag), ("strata", strata), ("columns", columns), ("hull", hull)]


def texels(h, tone):
    """The PNG's four channels, and the relief's height (texels) as they give it."""
    ao = occlusion(h)
    # How light it is: its stones' tones, and the dark where little of the sky is seen; as light
    # as its colour on average.
    light = (1 + tone * 0.16) * np.clip(ao / np.median(ao), 0.08, 1.2)
    light = light / light.mean()
    sx, sy = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2, (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / 2
    # (Too steep a place is limited by its slope's length: per axis, the steepest all lie on the
    # diagonals.)
    k = np.minimum(1.0, SLOPE / np.maximum(np.hypot(sx, sy), 1e-6))
    up = np.clip((h - np.median(h)) / RANGE + 0.5, 0, 1)
    byte = lambda v: np.clip(np.round(v * 127 + 128), 0, 255)
    return np.dstack([np.clip(np.round(light * 128), 0, 255), byte(sx * k / SLOPE), byte(sy * k / SLOPE), np.round(up * 255)]).astype(np.uint8)


# What each is shown in by the preview: its colour, and what lies on its ledges.
SHOWN = {"crag": ((0.25, 0.24, 0.22), (0.09, 0.16, 0.035)), "strata": ((0.42, 0.2, 0.1), (0.62, 0.42, 0.2)), "columns": ((0.12, 0.095, 0.08), None), "hull": ((0.16, 0.165, 0.17), None)}


def preview(name, map_, px=3.0, wide=340, high=110, big=150.0, small=43.0, fine=0.45):
    """`wide` × `high` world units of a wall at `px` pixels a unit, much as the game draws it."""
    colour, cover = SHOWN[name]
    if name == "hull":
        fine = 0.2
    y, x = np.mgrid[0:int(high * px), 0:int(wide * px)] / px

    def at(size, dx, dy):
        k = 2 ** max(0, int(np.floor(np.log2(max(N / size / px, 1)))))
        t = map_.astype(float)
        t = np.repeat(np.repeat(t.reshape(N // k, k, N // k, k, 4).mean((1, 3)), k, 0), k, 1)
        return [bilinear(t[..., c], x / size + dx, y / size + dy) for c in range(4)]

    a, b = at(big, 0.0, 0.0), at(small, 0.37, 0.11)
    slope = [((a[c] - 128) + (b[c] - 128) * fine) / 127 * SLOPE for c in (1, 2)]
    n = np.dstack([-slope[0], slope[1], np.ones_like(y)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    light = a[0] / 128 * (1 + (b[0] / 128 - 1) * fine)
    img = np.array(colour)[None, None, :] * light[..., None]
    if cover is not None:
        k = np.clip((n[..., 1] - 0.45) / 0.25, 0, 1) * np.clip((light - 0.45) / 0.35, 0, 1) * 0.8
        img = img * (1 - k[..., None]) + np.array(cover)[None, None, :] * (k * light)[..., None]
    sun = np.array([-0.45, 0.65, 0.6]) / np.linalg.norm([-0.45, 0.65, 0.6])
    img = img * (0.42 * (0.75 + 0.25 * n[..., 1]) + 1.15 * np.clip(n @ sun, 0, 1))[..., None]
    return (np.clip(img, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)
