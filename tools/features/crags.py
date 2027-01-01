"""TA Reborn's own crags (original models; `python tools/features/crags.py` writes them): the rock that
stands out of a map's hills and cliffs. TA's ground is one height every sixteen units, so its cliffs are
smooth slopes with rock painted on them; these are set into those slopes, their backs in the hill and
their fronts (+z) out of it, and give them ledges, joints, a broken edge above and stones below.

Of jointed rock (`crag`), of beds (`bed`) and of basalt (`column`) there are walls (a length of cliff), and
ledges for what breaks through a gentler slope. They are cut with the boulders' tools (boulders.py): blocks
within planes, meshed by dual contouring, and then as few triangles as keep their shape (thin.py): more than
half of what a fine mesh costs the graphics card is the edges of triangles too small to be seen.
"""
import argparse
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.environ.get("TA_FEATURE_TOOLS", HERE)
for folder in (HERE, TOOLS):
    if folder not in sys.path:
        sys.path.insert(0, folder)

import build
from boulders import Block, Union, contour, openness, parted, unit
from thin import thinned

# For a piece 64 units across, at each level of detail: how wide the cells are that it is meshed with, how wide a stone has
# to be (in cells so wide) to be kept, how far the surface may move as the triangles are thinned out, and how many units
# a place in full shade counts from one in the open.
MESHED = (2.4, 2.4, 2.4)
CELLS = (2.7, 5.4, 10.5)
THIN = (0.22, 0.70, 2.0)
SHADE = (1.6, 2.4, 2.6)


class Columns:
    """Basalt: columns `pitch` apart over an oval `half` (x, z) units round `middle`, every one cut off
    at a height of its own, lower towards the front; `top(x, z)` how high they stand about there."""

    def __init__(self, rng, middle, half, pitch, top, uneven):
        pts = []
        rows = int(half[1] / (pitch * 0.866)) + 2
        for j in range(-rows, rows + 1):
            for i in range(-int(half[0] / pitch) - 2, int(half[0] / pitch) + 3):
                at = np.array([(i + 0.5 * (j % 2)) * pitch, j * pitch * 0.866]) + rng.normal(0, pitch * 0.13, 2)
                if (at[0] / half[0]) ** 2 + (at[1] / half[1]) ** 2 < 1.0:
                    pts.append(at + np.array([middle[0], middle[1]]))
        self.pts = np.array(pts)
        self.tops = np.array([top(*p) + rng.normal(0, uneven) for p in pts])
        # (The top of each leans a little its own way.)
        self.lean = rng.normal(0, 0.10, (len(pts), 2))
        gap = np.linalg.norm(self.pts[:, None] - self.pts[None], axis=2)
        self.near = np.argsort(gap, axis=1)[:, 1:8]
        self.outer = np.array([np.sort(g)[1:7].mean() for g in gap])

    def distance(self, p):
        q = p[:, [0, 2]]
        far = ((q[:, None] - self.pts[None]) ** 2).sum(axis=2)
        k = min(4, len(self.pts))
        first = np.argpartition(far, k - 1, axis=1)[:, :k]
        out = np.full(len(p), 1e9)
        rows = np.arange(len(p))
        for c in range(k):
            i = first[:, c]
            fi = far[rows, i]
            side = np.full(len(p), -1e9)
            for n in range(self.near.shape[1]):
                j = self.near[i, n]
                side = np.maximum(side, (fi - far[rows, j]) / (2.0 * np.linalg.norm(self.pts[i] - self.pts[j], axis=1)))
            # (A column on the outside has no neighbour to end it there.)
            side = np.maximum(side + 0.18, np.sqrt(fi) - 0.62 * self.outer[i])
            d = q - self.pts[i]
            out = np.minimum(out, np.maximum(side, p[:, 1] - self.tops[i] - (d * self.lean[i]).sum(axis=1)))
        return out


class swollen:
    """A stone as cells `cell` wide can show it: `grown` to at least four fifths of one each way."""

    def __init__(self, stone, cell):
        self.stone = stone
        self.by = max(0.85 * cell / stone.half.min(), 1.0)

    def distance(self, p):
        return self.stone.distance((p - self.stone.centre) / self.by + self.stone.centre) * self.by


def faces_of(points, tris):
    """Each triangle's normal and area."""
    t = points[tris]
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    return unit(n), 0.5 * np.linalg.norm(n, axis=1)


def thin_out(shape, points, tris, tolerance, shade):
    """As few triangles as keep the surface within `tolerance`, and how dark each place of it lies."""
    used, slots = np.unique(tris, return_inverse=True)
    points, tris = points[used], slots.reshape(-1, 3)
    n, area = faces_of(points, tris)
    sum_ = np.zeros_like(points)
    for k in range(3):
        np.add.at(sum_, tris[:, k], n * area[:, None])
    return thinned(points, tris, tolerance, openness(shape, points, unit(sum_ + 1e-9)), shade)


def faceted(points, tris, crease=0.8):
    """The points with their normals, split where the faces about them part by more than the angle whose cosine is `crease`."""
    n, area = faces_of(points, tris)
    return parted(points, tris, np.repeat(n[:, None], 3, axis=1), area, crease)


def piece(name, shape, lod, size, sink, back=None, meshed=MESHED):
    """The model of `shape`, `size` (width, height, depth) with room, its foot `sink` units under the
    ground. `back`: what lies behind the plane that rises by this from the foot's line is in the hill
    and left out (None: all of it may be seen)."""
    large = max(size) / 64.0
    cell = meshed[lod] * large
    if hasattr(shape, "shown_by"):
        kept = shape.shown_by(CELLS[lod] * large)
        # (Of stones all too small to be kept the larger half stays, swollen to what would be.)
        shape = kept if kept.stones else Union(*[swollen(s, CELLS[lod] * large) for s in sorted(shape.stones, key=lambda s: -s.half.min())[: max(len(shape.stones) // 2, 2)]])
    half = np.array([size[0] * 0.62, 0.0, size[2] * 0.62])
    lo = np.array([-half[0], -sink - cell * 1.5, -half[2]]) - cell
    hi = np.array([half[0], size[1] * 1.15, half[2]]) + cell

    class Set:
        """The shape cut off level under the ground, and behind."""

        def distance(self, p):
            return np.maximum(shape.distance(p), -sink - p[:, 1])

    points, tris = contour(Set(), lo, hi, cell)
    t = points[tris]
    flat = unit(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]))[:, 1] < -0.9
    gone = flat & (t[:, :, 1].max(axis=1) < -sink + cell * 0.2)
    if back is not None:
        # (In the hill whatever the slope, from `back` up: all three corners well behind its plane.)
        gone |= (t[:, :, 1] + 3.0 < -t[:, :, 2] * back - size[2] * 0.10).all(axis=1)
    points, tris = thin_out(shape, points, tris[~gone], THIN[lod] * large, SHADE[lod] * large)
    pos, nrm, tris = faceted(points, tris)
    m = build.Model(name)
    ao = openness(shape, pos, nrm)
    zero = np.zeros(len(pos))
    m.part("rock").add(pos, nrm, np.zeros((len(pos), 2)), np.stack([ao, zero, zero, zero], axis=1), tris)
    top = float(pos[:, 1].max())
    reach = np.hypot(pos[:, 0], pos[:, 2])
    m.meta = {"height": top, "width": float(pos[:, 0].max() - pos[:, 0].min()), "crown": [0.0, top * 0.5, 0.0, float(np.percentile(reach, 95))], "contact": 0.0}
    return m


def block(r, x, foot, top, front, width, depth, **kw):
    """A block standing with its front at `front` (z), from `foot` up to `top`, `width` units wide. (A block's planes cut a
    fourth or so off its half sizes.)"""
    return Block(r, (x, (foot + top) * 0.5, front - depth * 0.5), (width * 0.5 / 0.75, (top - foot) * 0.5 / 0.75, depth * 0.5 / 0.75), **kw)


def shares(r, width, count, uneven):
    """`width` split into `count` lengths: their middles and sizes, from -width / 2 on."""
    share = r.uniform(1.0 - uneven, 1.0 + uneven, count)
    share = share / share.sum() * width
    return list(zip(np.cumsum(share) - share * 0.5 - width * 0.5, share))


def loose(r, count, width, near, far, size, **kw):
    """Stones lying about in front: along `width`, from `near` to `far` out."""
    out = []
    for _ in range(count):
        s = size * r.uniform(0.5, 1.25)
        half = s * r.uniform(0.7, 1.2, 3) * np.array([1.0, 0.78, 1.0])
        out.append(Block(r, (r.uniform(-0.5, 0.5) * width, half[1] * r.uniform(0.15, 0.5), r.uniform(near, far)), half, tilt=0.6, cuts=4, chips=6, rough=0.15, **kw))
    return out


# How rock that broke along its joints looks: these run the same way all along a cliff.
JOINTED = dict(heading=0.16, tilt=0.07, cuts=1, chips=9, rough=0.45, grain=8.0, skew=0.07, slant=0.24, worn=0.1)


def crag_wall(r, height, back, front):
    """A cliff of jointed rock: great blocks side by side behind, `back` of them, lower ones stepped before them with room
    between, ledges on all of them, and what has come off at the foot."""
    out = []
    # (It rises to a buttress, and falls away to its ends.)
    peak, fall = r.uniform(-14.0, 14.0), r.uniform(0.3, 0.55)
    swell = lambda x: 1.0 - fall * min(abs(x - peak) / 34.0, 1.2) ** 1.6
    for k, (x, w) in enumerate(shares(r, 66.0, back, 0.34)):
        top = height * r.uniform(0.86, 1.0) * swell(x)
        # (Before its neighbours or behind them, by more than a cell: in one plane with them the joint between was a comb.)
        z = (1.0 if k % 2 else -1.0) * r.uniform(1.5, 3.2)
        out.append(block(r, x, -12.0, top, z, w * 1.04, 20.0, **JOINTED))
        # (Most have split once more: half of it stands a little before or behind the other, and lower.)
        if w > 15.0 and r.random() < 0.8:
            side = r.choice([-1.0, 1.0])
            out.append(block(r, x + side * w * 0.24, -12.0, top * r.uniform(0.62, 0.9), z + r.uniform(3.0, 5.0), w * 0.52, 18.0, **JOINTED))
    for x, w in shares(r, 62.0, front, 0.45):
        if r.random() < 0.2:
            continue
        top = height * r.uniform(0.34, 0.70) * swell(x)
        z = r.uniform(6.0, 11.0)
        out.append(block(r, x + r.uniform(-2.0, 2.0), -12.0, top, z, w * r.uniform(0.7, 1.0), 18.0, **JOINTED))
        if r.random() < 0.55:
            out.append(block(r, x + r.uniform(-0.3, 0.3) * w, -12.0, top * r.uniform(0.3, 0.6), z + r.uniform(2.5, 5.0), w * r.uniform(0.4, 0.6), 14.0, **JOINTED))
    return Union(*out, *loose(r, 4, 54.0, 10.0, 16.0, 3.4))


def ledge(r, height, count, **kw):
    """What breaks through a gentler slope: a long low step of jointed rock, its back in the hill."""
    look = JOINTED | kw
    out = []
    for x, w in shares(r, 64.0, count, 0.5):
        end = 1.0 - 0.5 * (abs(x) / 32.0) ** 2
        top = height * r.uniform(0.62, 1.0) * end
        z = r.uniform(-3.0, 3.0) + 5.0 * end
        out.append(block(r, x, -10.0, top, z, w * 1.02, 18.0, **look))
        if r.random() < 0.5:
            out.append(block(r, x + r.uniform(-0.3, 0.3) * w, -10.0, top * r.uniform(0.35, 0.62), z + r.uniform(3.0, 6.0), w * r.uniform(0.45, 0.75), 14.0, **look))
    return Union(*out, *loose(r, 3, 46.0, 8.0, 14.0, 2.8))


BEDDED = dict(heading=0.07, tilt=0.03, cuts=0, chips=7, rough=0.3, grain=9.0, skew=0.05, slant=0.07, worn=0.1)


def bed_wall(r, height, steps):
    """A cliff of beds: hard ones standing out as ledges over soft ones, each step set back from the one under it, its front
    broken along the joints, some of it fallen out."""
    out = []
    y, front = -12.0, 13.0
    for k in range(steps):
        h = (height + 4.0) / steps * r.uniform(0.82, 1.18) + (8.0 if k == 0 else 0.0)
        soft = h * r.uniform(0.3, 0.42)
        out.append(block(r, r.uniform(-1.5, 1.5), y - 1.0, y + soft + 1.5, front - r.uniform(3.6, 5.0), 62.0, 24.0, **BEDDED))
        # (The hard bed: slabs side by side, some in two courses.)
        for n, (x, w) in enumerate(shares(r, 66.0, int(r.integers(3, 5)), 0.45)):
            out_by = (1.0 if n % 2 else -1.0) * r.uniform(1.3, 2.8)
            low, top = y + soft, y + h + r.uniform(-0.05, 0.05) * h
            if r.random() < 0.14:
                continue
            if h - soft > 7.0 and r.random() < 0.55:
                split = low + (top - low) * r.uniform(0.4, 0.6)
                out.append(block(r, x, low, split + 0.4, front + out_by + r.uniform(-1.4, 1.4), w * 1.02, 24.0, **BEDDED))
                out.append(block(r, x + r.uniform(-0.1, 0.1) * w, split, top, front + out_by + r.uniform(-2.0, 0.6), w * r.uniform(0.86, 1.02), 24.0, **BEDDED))
            else:
                out.append(block(r, x, low, top, front + out_by, w * 1.02, 24.0, **BEDDED))
        y += h
        front -= r.uniform(3.4, 6.6)
    fallen = [Block(r, (r.uniform(-28, 28), r.uniform(0.0, 2.0), r.uniform(14.0, 18.0)), (r.uniform(4.0, 7.0), r.uniform(1.6, 2.6), r.uniform(3.0, 5.0)), heading=0.7, tilt=0.35, cuts=0, chips=5, rough=0.2, worn=0.1) for _ in range(3)]
    return Union(*out, *fallen)


def bed_ledge(r, height, count):
    """A bed that breaks through a gentler slope."""
    return ledge(r, height, count, heading=0.07, tilt=0.03, cuts=0, chips=6, beds=(3.4, 0.7))


def column_wall(r, height, pitch):
    """Basalt columns, lower to the front, a group of them here and there broken off."""
    steps = r.uniform(0.0, build.TAU, 2)
    def top(x, z):
        whole = height * (1.0 - 0.030 * (z + 15.0)) * (1.0 - 0.0004 * x * x)
        return whole * (0.86 + 0.14 * np.sign(np.sin(x * 0.16 + steps[0]) + 0.6 * np.sin(z * 0.3 + x * 0.07 + steps[1])))
    return Columns(r, (0.0, -3.0), (31.0, 15.0), pitch, top, height * 0.06)


def catalogue():
    """The crags: (name, build(lod)), `<stone>_wall_` for what is steep and `<stone>_ledge_` for gentler slopes."""
    out = []

    def add(name, seed, size, sink, back, make, meshed=MESHED):
        shape = make(np.random.default_rng(seed))
        out.append((name, lambda lod: piece(name, shape, lod, size, sink, back, meshed)))

    wall = 0.55
    for k, (height, behind, before) in enumerate(((34.0, 4, 4), (44.0, 3, 4), (27.0, 4, 5), (38.0, 3, 3), (50.0, 4, 3))):
        add(f"crag_wall_{'abcde'[k]}", 1700 + k, (64.0, height, 46.0), 8.0, wall, lambda r, h=height, b=behind, f=before: crag_wall(r, h, b, f))
    for k, (height, count) in enumerate(((13.0, 5), (17.0, 4), (10.0, 6))):
        add(f"crag_ledge_{'abc'[k]}", 1720 + k, (64.0, height, 40.0), 7.0, 0.5, lambda r, h=height, c=count: ledge(r, h, c))
    for k, (height, steps) in enumerate(((30.0, 3), (42.0, 4), (24.0, 2), (36.0, 3))):
        add(f"bed_wall_{'abcd'[k]}", 1740 + k, (64.0, height, 46.0), 8.0, wall, lambda r, h=height, s=steps: bed_wall(r, h, s))
    for k, (height, count) in enumerate(((11.0, 4), (15.0, 5))):
        add(f"bed_ledge_{'ab'[k]}", 1760 + k, (64.0, height, 40.0), 7.0, 0.5, lambda r, h=height, c=count: bed_ledge(r, h, c))
    # (The cracks between columns hold on to their triangles: their coarser meshes are coarse from the first.)
    for k, (height, pitch) in enumerate(((36.0, 9.4), (46.0, 10.4), (26.0, 9.0))):
        add(f"column_wall_{'abc'[k]}", 1780 + k, (72.0, height, 54.0), 8.0, wall, lambda r, h=height, p=pitch: column_wall(r, h, p), (2.4, 4.4, 9.0))
    return out


def one(job):
    """A model's three levels of detail, by its place in the catalogue (made side by side)."""
    name, make = catalogue()[job]
    return [make(lod) for lod in range(3)]


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(HERE, "..", "..", "crates", "ta_render", "features"))
    ap.add_argument("--only")
    args = ap.parse_args(argv)
    wanted = [i for i, (name, _) in enumerate(catalogue()) if not args.only or any(name.startswith(o) for o in args.only.split(","))]
    with ProcessPoolExecutor(max_workers=max((os.cpu_count() or 2) // 2, 1)) as crew:
        models = list(crew.map(one, wanted))
    for levels in models:
        print(f"{levels[0].name}: " + ", ".join(f"lod{k} {m.triangles()}" for k, m in enumerate(levels)) + f"  {levels[0].meta['width']:.0f} x {levels[0].meta['height']:.0f}", flush=True)
    os.makedirs(args.out, exist_ok=True)
    path = os.path.join(args.out, "crags.glb")
    build.write_glb(path, models)
    print(f"wrote {path} ({os.path.getsize(path) / 1e6:.2f} MB)")


if __name__ == "__main__":
    main()
