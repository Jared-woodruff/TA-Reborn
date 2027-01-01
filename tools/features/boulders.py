"""TA Reborn's own boulders (original models; `build.py` packs them with the trees): rock as it
breaks. A block is cut out of the stone by three sets of joints and a few planes across them, its
edges and corners chipped, its faces rough or stepped by its beds; a boulder is one block, or two or
three leaning together or split apart, with stones broken off it round its foot.

The shapes are distances from planes, smoothly or sharply joined, meshed by dual contouring: each
cell's vertex is set where the faces crossing the cell meet, so the edges of the rock stay edges at
every level of detail. Their normals are smooth over a face and break at its edges.
"""
import numpy as np

import build


def unit(v):
    return build.unit(v)


def turn(rng, tilt, heading=None):
    """A random rotation: any heading (or one within `heading` radians of its own), leaning up to `tilt` radians."""
    a = rng.uniform(0, build.TAU) if heading is None else rng.uniform(-heading, heading)
    c, s = np.cos(a), np.sin(a)
    yaw = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    axis = unit(np.array([rng.normal(), 0.0, rng.normal()]))
    t = rng.uniform(-tilt, tilt)
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    lean = np.eye(3) + np.sin(t) * k + (1 - np.cos(t)) * (k @ k)
    return lean @ yaw


class Block:
    """A block of stone `half` units from its `centre` along its own axes: the space within its
    planes. `cuts` planes cross its joints anywhere, `chips` take its edges and corners off, `worn`
    (units) rounds what is left, `beds` (units thick, how far they stand out) step its sides. It lies any
    way round, or within `heading` radians of straight; its top slopes about as much as its sides lean, or `slant`."""

    def __init__(self, rng, centre, half, tilt=0.25, cuts=5, chips=12, worn=0.25, rough=0.5, grain=7.0, beds=None, skew=0.16, heading=None, slant=None):
        self.centre = np.asarray(centre, float)
        self.half = np.asarray(half, float)
        axes = turn(rng, tilt, heading)
        self.axes = axes
        normals, offsets = [], []

        def plane(d, reach):
            d = unit(d)
            normals.append(axes @ d)
            offsets.append(np.linalg.norm(self.half * d) * reach)

        # The three joints, their two faces never quite parallel.
        for k in range(3):
            for side in (-1.0, 1.0):
                d = rng.normal(0, skew, 3)
                if slant is not None and k == 1 and side > 0:
                    d = d * (slant / skew)
                d[k] = side
                plane(d, rng.uniform(0.66, 0.84))
        for _ in range(cuts):
            plane(rng.normal(0, 1, 3) * np.array([1.0, 0.7, 1.0]), rng.uniform(0.72, 0.92))
        for _ in range(chips):
            d = rng.choice([-1.0, 1.0], 3) * rng.uniform(0.55, 1.0, 3)
            if rng.random() < 0.6:
                d[rng.integers(3)] *= rng.uniform(0.0, 0.25)
            plane(d, rng.uniform(0.84, 0.97))
        self.normals = np.array(normals)
        self.offsets = np.array(offsets)
        self.worn = worn
        self.rough = rough
        self.grain = grain
        self.beds = beds
        self.seed = int(rng.integers(1 << 30))

    def distance(self, p):
        q = p - self.centre
        d = q @ self.normals.T - self.offsets
        if self.worn > 0.05:
            top = d.max(axis=1)
            d = top + self.worn * np.log(np.exp((d - top[:, None]) / self.worn).sum(axis=1))
        else:
            d = d.max(axis=1)
        if self.beds:
            # (Each stands out or lies back a little, its edge as wide as a cell can show.)
            thick, out = self.beds
            level = (q @ self.axes[:, 1]) / thick + 0.3 * build.value_noise(p / 25.0, self.seed + 9)
            table = np.random.default_rng(self.seed).uniform(-1, 1, 64)
            k = np.floor(level).astype(np.int64)
            edge = build.smoothstep(0.68, 1.0, level - k)
            d = d - out * (table[k % 64] * (1.0 - edge) + table[(k + 1) % 64] * edge)
        if self.rough > 0:
            d = d - self.rough * (build.value_noise(p / self.grain, self.seed + 1) + 0.6 * build.value_noise(p / (self.grain * 0.45), self.seed + 2))
        return d


class Scooped:
    """The stone `rock` with `count` broad hollow faces, as stone breaks and the wind wears it: parts
    of a sphere `radius` units round, `depth` deep, their edges uneven. (`reach`: outside it, from
    the `middle` of it.)"""

    def __init__(self, rng, rock, count, radius, depth, middle, reach=50.0):
        self.rock = rock
        d = unit(rng.normal(0, 1, (count, 3)) * np.array([1.0, 0.8, 1.0]) + np.array([0.0, 0.3, 0.0]))
        # (Where each direction leaves the rock: walked in from outside.)
        at = np.asarray(middle, float) + d * reach
        for _ in range(80):
            at = at - d * np.clip(rock.distance(at), 0.0, 2.0)[:, None]
        self.radius = radius * rng.uniform(0.7, 1.25, count)
        self.at = at + gradient(rock, at) * (self.radius - depth * rng.uniform(0.6, 1.2, count))[:, None]
        self.seed = int(rng.integers(1 << 30))

    def distance(self, p):
        hole = np.linalg.norm(p[:, None, :] - self.at[None], axis=2) - self.radius[None]
        uneven = 0.9 * build.value_noise(p / 8.0, self.seed) + 0.5 * build.value_noise(p / 3.6, self.seed + 1)
        return np.maximum(self.rock.distance(p), -hole.min(axis=1) + uneven)


class Union:
    """Several stones: whichever is nearest."""

    def __init__(self, *stones):
        self.stones = stones

    def distance(self, p):
        return np.min([s.distance(p) for s in self.stones], axis=0)

    def shown_by(self, cell):
        """Itself as cells `cell` wide can show it: without the stones too small for them."""
        kept = [s for s in self.stones if not isinstance(s, Block) or s.half.min() > 0.8 * cell]
        return Union(*[s.shown_by(cell) if hasattr(s, "shown_by") else s for s in kept])


class Split:
    """A stone split along the plane through `at` facing `n`, its two halves `gap` units apart, the
    one in front fallen `drop` units and leaning away."""

    def __init__(self, rock, at, n, gap, drop=0.0, lean=0.0):
        self.rock = rock
        self.through = np.asarray(at, float)
        self.n = unit(np.asarray(n, float))
        self.gap = gap
        self.drop = drop
        side = unit(np.cross(self.n, [0.0, 1.0, 0.0]))
        k = np.array([[0, -side[2], side[1]], [side[2], 0, -side[0]], [-side[1], side[0], 0]])
        self.lean = np.eye(3) + np.sin(lean) * k + (1 - np.cos(lean)) * (k @ k)

    def distance(self, p):
        s = (p - self.through) @ self.n
        back = np.maximum(self.rock.distance(p), s + self.gap * 0.5)
        # (The front half brought back to where it broke off.)
        q = (p - self.through - self.n * self.gap * 0.5 + np.array([0.0, self.drop, 0.0])) @ self.lean + self.through
        front = np.maximum(self.rock.distance(q), -((q - self.through) @ self.n))
        return np.minimum(back, front)

    def shown_by(self, cell):
        """Itself as cells `cell` wide can show it: whole, once they step over its gap."""
        return self.rock if cell > 1.6 * self.gap else self


def gradient(shape, p, e=0.04):
    g = np.stack([shape.distance(p + d) - shape.distance(p - d) for d in np.eye(3) * e], axis=1)
    return unit(g)


def contour(shape, lo, hi, cell):
    """The surface of `shape` in the box `lo`..`hi`, by dual contouring over cells `cell` wide: its
    points and its triangles, which wind outwards."""
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    n = np.ceil((hi - lo) / cell).astype(int) + 1
    grid = [lo[k] + cell * np.arange(n[k]) for k in range(3)]
    pts = np.stack(np.meshgrid(*grid, indexing="ij"), axis=-1)
    dist = shape.distance(pts.reshape(-1, 3)).reshape(n)
    inside = dist < 0
    cells = n - 1
    total = int(np.prod(cells))
    ata = np.zeros((total, 3, 3))
    atb = np.zeros((total, 3))
    mass = np.zeros((total, 3))
    count = np.zeros(total)
    quads = []
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        first = [slice(None)] * 3
        last = [slice(None)] * 3
        first[a], last[a] = slice(None, -1), slice(1, None)
        s0, s1 = inside[tuple(first)], inside[tuple(last)]
        at = np.argwhere(s0 != s1)
        # (An edge on the box's own side has no four cells round it: the box is given room.)
        at = at[(at[:, b] > 0) & (at[:, b] < n[b] - 1) & (at[:, c] > 0) & (at[:, c] < n[c] - 1)]
        if len(at) == 0:
            continue
        step = np.zeros(3)
        step[a] = cell
        p0 = pts[tuple(at.T)]
        near = np.zeros(len(at))
        far = np.ones(len(at))
        within = s0[tuple(at.T)]
        for _ in range(14):
            mid = (near + far) * 0.5
            same = (shape.distance(p0 + mid[:, None] * step) < 0) == within
            near, far = np.where(same, mid, near), np.where(same, far, mid)
        cross = p0 + ((near + far) * 0.5)[:, None] * step
        normal = gradient(shape, cross)
        corners = []
        for db, dc in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            cell_at = at.copy()
            cell_at[:, b] += db
            cell_at[:, c] += dc
            ids = np.ravel_multi_index(tuple(cell_at.T), tuple(cells))
            corners.append(ids)
            np.add.at(ata, ids, normal[:, :, None] * normal[:, None, :])
            np.add.at(atb, ids, normal * (normal * cross).sum(axis=1, keepdims=True))
            np.add.at(mass, ids, cross)
            np.add.at(count, ids, 1.0)
        quad = np.stack(corners, axis=1)
        quad[~within] = quad[~within][:, ::-1]
        quads.append(quad)
    used = np.flatnonzero(count > 0)
    slot = np.full(total, -1)
    slot[used] = np.arange(len(used))
    middle = mass[used] / count[used][:, None]
    # Where the faces through the cell meet, or, along what they leave free, its middle.
    hold = 0.03 * count[used][:, None, None] * np.eye(3)[None]
    rhs = atb[used] - np.einsum("nij,nj->ni", ata[used], middle)
    points = middle + np.linalg.solve(ata[used] + hold, rhs[:, :, None])[:, :, 0]
    base = lo + cell * np.stack(np.unravel_index(used, tuple(cells)), axis=1)
    points = np.clip(points, base, base + cell)
    quad = slot[np.concatenate(quads)]
    # Each four corners split along the diagonal that lies on the rock.
    q = points[quad]
    one = np.abs(shape.distance((q[:, 0] + q[:, 2]) * 0.5))
    two = np.abs(shape.distance((q[:, 1] + q[:, 3]) * 0.5))
    tris = np.where((one <= two)[:, None, None], quad[:, [[0, 1, 2], [0, 2, 3]]], quad[:, [[1, 2, 3], [1, 3, 0]]]).reshape(-1, 3)
    t = points[tris]
    area = np.linalg.norm(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]), axis=1)
    return points, tris[area > 1e-4]


def creased(shape, points, tris, cell, crease=0.8):
    """Every corner's normal: `shape`'s own a little way into its face, evened out with those round
    the same point that turn from it by less than the angle whose cosine is `crease`. The points
    split where the faces' normals part. (Not the triangles' own normals: slivers' are any way.)"""
    t = points[tris]
    area = np.linalg.norm(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]), axis=1)
    into = t + (t.mean(axis=1, keepdims=True) - t) * 0.4
    own = gradient(shape, into.reshape(-1, 3), 0.16 * cell).reshape(-1, 3, 3)
    return parted(points, tris, own, area, crease)


def parted(points, tris, own, area, crease):
    """`own`, the normal of each corner of each triangle, evened out round each point as above, by their triangles' `area`."""
    round_ = [[] for _ in range(len(points))]
    for f, tri in enumerate(tris):
        for k, v in enumerate(tri):
            round_[v].append((f, k))
    slots, pos, nrm, out = {}, [], [], np.zeros_like(tris)
    for v, corners in enumerate(round_):
        if not corners:
            continue
        n = np.array([own[c] for c in corners])
        w = np.array([area[f] for f, _ in corners]) + 1e-6
        near = (n @ n.T) > crease
        mean = unit((near * w[None, :]) @ n)
        for (f, k), m in zip(corners, mean):
            key = (v, *np.round(m * 24).astype(int))
            if key not in slots:
                slots[key] = len(pos)
                pos.append(points[v])
                nrm.append(m)
            out[f, k] = slots[key]
    return np.array(pos), np.array(nrm), out


def openness(shape, p, n):
    """How open to the sky (0..1) the rock is at `p`, facing `n`: less in its cracks and near the
    ground it lies on; its worn edges and corners lightest."""
    dark = np.zeros(len(p))
    for h, w in ((1.2, 0.34), (3.5, 0.33), (9.0, 0.33)):
        q = p + n * h
        room = np.minimum(shape.distance(q), np.maximum(q[:, 1], 0.0) + 0.25 * h)
        dark += w * np.clip(1.0 - room / h, 0.0, 1.0)
    # (How thin the stone is behind it: an edge's.)
    thin = np.clip(1.0 + shape.distance(p - n * 1.6) / 1.6, 0.0, 1.0)
    return np.clip((0.8 + 0.2 * np.clip(thin * 1.6, 0.0, 1.0)) * (1.0 - 0.72 * dark), 0.12, 1.0)


# How wide the cells are at each level of detail, for a boulder 44 units across.
CELLS = (2.3, 4.4, 7.6)


def boulder(name, shape, lod, size, sink, cells=CELLS):
    """The model of `shape` (centred over the origin, its foot `sink` units under the ground),
    `size` how far it reaches (width, height, depth, with room)."""
    cell = cells[lod] * max(size) / 44.0
    if hasattr(shape, "shown_by"):
        shape = shape.shown_by(cell)
    half = np.array([size[0] * 0.62, 0.0, size[2] * 0.62])
    lo = np.array([-half[0], -sink - cell * 1.5, -half[2]]) - cell
    hi = np.array([half[0], size[1] * 1.1, half[2]]) + cell

    class Set:
        """The shape cut off level under the ground."""

        def distance(self, p):
            return np.maximum(shape.distance(p), -sink - p[:, 1])

    points, tris = contour(Set(), lo, hi, cell)
    # (Its underside is never seen.)
    t = points[tris]
    flat = unit(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]))[:, 1] < -0.9
    tris = tris[~(flat & (t[:, :, 1].max(axis=1) < -sink + cell * 0.2))]
    pos, nrm, tris = creased(shape, points, tris, cell)
    m = build.Model(name)
    ao = openness(shape, pos, nrm)
    zero = np.zeros(len(pos))
    m.part("rock").add(pos, nrm, np.zeros((len(pos), 2)), np.stack([ao, zero, zero, zero], axis=1), tris)
    top = float(pos[:, 1].max())
    reach = np.hypot(pos[:, 0], pos[:, 2])
    m.meta = {"height": top, "width": float(2.0 * np.percentile(reach, 95)), "crown": [0.0, top * 0.5, 0.0, float(np.percentile(reach, 95))]}
    m.meta["contact"] = build.contact(m)
    return m


def stones(rng, count, inner, outer, size, **kw):
    """Stones lying round a boulder's foot."""
    out = []
    for _ in range(count):
        a = rng.uniform(0, build.TAU)
        r = rng.uniform(inner, outer)
        s = size * rng.uniform(0.55, 1.15)
        half = s * rng.uniform(0.7, 1.15, 3) * np.array([1.0, 0.75, 1.0])
        out.append(Block(rng, (np.cos(a) * r, half[1] * 0.35, np.sin(a) * r), half, tilt=0.5, cuts=4, chips=6, rough=0.15, **kw))
    return out


def stone(seed, size, cells=(9.0, 9.0, 9.0), lod=0, name="stone"):
    """One stone `size` (width, height, depth), broken off and lying where it fell, a quarter of it
    in the ground."""
    half = np.array(size) * np.array([0.56, 0.72, 0.56])
    shape = Block(np.random.default_rng(seed), (0.0, half[1] * 0.4, 0.0), half, tilt=0.4, cuts=4, chips=7, rough=0.02 * max(size), grain=0.3 * max(size))
    return boulder(name, shape, lod, size, size[1] * 0.25, cells)


def catalogue():
    """The boulders: (name, build(lod)). `boulder_round_` weathered ones, `boulder_crag_` broken
    ones, `boulder_slab_` flat ones in their beds, `boulder_jag_` jagged ones; `rubble_` the single
    stones of what a building left."""
    out = []

    def add(name, seed, size, sink, make):
        # (Made once: every level of detail is the same shape.)
        shape = make(np.random.default_rng(seed))
        out.append((name, lambda lod: boulder(name, shape, lod, size, sink)))

    for name, seed, size in (("rubble_a", 441, (40.0, 26.0, 32.0)), ("rubble_b", 442, (42.0, 20.0, 34.0)), ("rubble_c", 443, (38.0, 30.0, 28.0))):
        out.append((name, lambda lod, name=name, seed=seed, size=size: stone(seed, size, (5.6, 9.0, 13.0), lod, name)))

    add("boulder_round_a", 401, (46.0, 29.0, 38.0), 4.0, lambda r: Union(
        Scooped(r, Union(
            Block(r, (-4.0, 8.5, 0.0), (20.0, 20.0, 17.5), tilt=0.3, cuts=7, chips=16, worn=0.6, rough=1.3, grain=12.0),
            Block(r, (11.0, 5.5, 4.0), (13.5, 13.5, 13.0), tilt=0.45, cuts=6, chips=14, worn=0.5, rough=1.0, grain=9.0)), 5, 21.0, 3.2, (-1.0, 7.0, 1.0)),
        *stones(r, 3, 18.0, 21.5, 3.8, worn=0.5)))
    add("boulder_round_b", 402, (48.0, 23.0, 38.0), 4.0, lambda r: Union(
        Scooped(r, Block(r, (0.0, 6.0, 0.0), (26.0, 17.5, 19.5), tilt=0.22, cuts=7, chips=18, worn=0.6, rough=1.4, grain=12.0), 5, 24.0, 3.2, (0.0, 5.0, 0.0)),
        *stones(r, 2, 19.0, 22.0, 4.0, worn=0.5)))
    add("boulder_round_c", 403, (42.0, 34.0, 38.0), 5.0, lambda r: Union(
        Scooped(r, Block(r, (-2.0, 11.0, -1.0), (19.5, 24.5, 18.0), tilt=0.35, cuts=7, chips=16, worn=0.6, rough=1.3, grain=12.0), 5, 20.0, 3.2, (-2.0, 9.0, -1.0)),
        Block(r, (10.0, 2.5, 9.0), (8.0, 7.5, 7.5), tilt=0.5, cuts=6, chips=10, worn=0.6, rough=0.7),
        *stones(r, 2, 17.0, 20.0, 3.8, worn=0.5)))

    add("boulder_crag_a", 411, (42.0, 31.0, 37.0), 5.0, lambda r: Union(
        Block(r, (-3.0, 10.0, 0.0), (20.0, 23.0, 18.0), tilt=0.35, cuts=5, chips=14, rough=0.55),
        Block(r, (11.0, 5.0, 6.0), (12.0, 13.0, 11.0), tilt=0.5, cuts=4, chips=10, rough=0.45),
        *stones(r, 4, 17.0, 21.0, 4.0)))
    add("boulder_crag_b", 412, (46.0, 25.0, 38.0), 5.0, lambda r: Union(
        Split(Block(r, (0.0, 7.0, 0.0), (24.0, 19.5, 19.0), tilt=0.3, cuts=6, chips=16, rough=0.6), (3.0, 0.0, 0.0), (0.93, 0.0, 0.36), 3.0, drop=2.4, lean=0.13),
        *stones(r, 4, 18.0, 22.0, 3.6)))
    add("boulder_crag_c", 413, (40.0, 37.0, 36.0), 5.0, lambda r: Union(
        Block(r, (0.0, 12.0, -2.0), (17.0, 27.0, 16.0), tilt=0.3, cuts=6, chips=14, rough=0.6),
        Block(r, (-9.0, 5.0, 6.0), (12.0, 15.0, 11.0), tilt=0.6, cuts=4, chips=10, rough=0.5),
        Block(r, (11.0, 3.5, 3.0), (9.5, 10.0, 11.0), tilt=0.6, cuts=4, chips=8, rough=0.4),
        *stones(r, 3, 17.0, 20.0, 3.8)))
    add("boulder_crag_d", 414, (44.0, 28.0, 36.0), 5.0, lambda r: Union(
        Block(r, (3.0, 8.5, 0.0), (21.0, 21.0, 17.0), tilt=0.4, cuts=6, chips=15, rough=0.6, beds=(6.8, 1.5)),
        *stones(r, 5, 17.0, 21.5, 4.2)))

    add("boulder_slab_a", 421, (50.0, 16.0, 42.0), 4.0, lambda r: Union(
        Block(r, (0.0, 3.0, 0.0), (25.0, 11.0, 21.0), tilt=0.16, cuts=6, chips=14, rough=0.45, beds=(5.2, 1.5)),
        Block(r, (-5.0, 8.5, 3.0), (16.0, 6.5, 14.0), tilt=0.26, cuts=5, chips=10, rough=0.4, beds=(4.6, 1.0)),
        *stones(r, 3, 20.0, 23.0, 3.8)))
    add("boulder_slab_b", 422, (52.0, 19.0, 38.0), 4.0, lambda r: Union(
        Split(Block(r, (0.0, 4.5, 0.0), (26.0, 13.5, 19.0), tilt=0.22, cuts=6, chips=14, rough=0.45, beds=(6.0, 1.6)), (-6.0, 0.0, 0.0), (0.96, 0.0, -0.28), 3.0, drop=1.8, lean=0.1),
        *stones(r, 4, 19.0, 23.0, 3.6)))

    add("boulder_jag_a", 431, (42.0, 34.0, 38.0), 4.0, lambda r: Union(
        Block(r, (0.0, 8.0, 0.0), (15.5, 27.0, 13.0), tilt=0.45, cuts=5, chips=9, rough=0.7, skew=0.3),
        Block(r, (7.0, 6.0, 5.0), (21.0, 10.0, 8.0), tilt=0.6, cuts=4, chips=8, rough=0.6, skew=0.35),
        Block(r, (-8.0, 5.0, -4.0), (18.0, 11.0, 8.5), tilt=0.7, cuts=4, chips=8, rough=0.6, skew=0.35),
        *stones(r, 3, 16.0, 20.0, 3.6)))
    add("boulder_jag_b", 432, (46.0, 24.0, 36.0), 4.0, lambda r: Union(
        Block(r, (2.0, 6.0, 0.0), (23.0, 14.0, 12.0), tilt=0.5, cuts=5, chips=9, rough=0.7, skew=0.32),
        Block(r, (-7.0, 8.0, 3.0), (10.0, 20.0, 9.0), tilt=0.7, cuts=4, chips=8, rough=0.6, skew=0.35),
        *stones(r, 3, 17.0, 21.0, 3.8)))
    return out
