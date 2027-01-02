"""What the city's buildings are made of (city.py): walls with windows, floors and the steel within, and what is left
of them once they are wrecked. A building is written once; its three states (`whole`, `wreck`, `frame`: TA's whole
building, its ruin and its bare girders) follow from two surfaces over its plan: how high its walls still stand there
(`shell`) and how high its steel does (`steel`)."""
import math

import numpy as np

import build as F

UP = np.array([0.0, 1.0, 0.0])
INF = 1e9
# World units to a tile of each picture (city.wgsl turns a relief to whichever way its texture coordinates run).
TILES = {"concrete": 64.0, "masonry": 80.0, "plating": 48.0, "metal": 32.0, "rock": 40.0}
PANES = 4  # (kinds of window across and down the sheet of panes)


def h01(*k):
    """A number in 0..1 for these whole numbers, always the same one."""
    h = 0x9E3779B9
    for v in k:
        h ^= (int(v) * 0x85EBCA6B) & 0xFFFFFFFF
        h = (h * 0xC2B2AE35) & 0xFFFFFFFF
        h ^= h >> 15
        h = (h * 0x27D4EB2F) & 0xFFFFFFFF
        h ^= h >> 13
    return (h & 0xFFFFFF) / float(0x1000000)


def noise(x, z, size, seed):
    """Smooth value noise (-1..1) over the plan, `size` units a cell."""
    x, z = x / size, z / size
    i, j = math.floor(x), math.floor(z)
    u, v = x - i, z - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    a, b, c, d = (h01(i, j, seed), h01(i + 1, j, seed), h01(i, j + 1, seed), h01(i + 1, j + 1, seed))
    return ((a * (1 - u) + b * u) * (1 - v) + (c * (1 - u) + d * u) * v) * 2 - 1


def rect(x0, x1, z0, z1):
    return np.array([(x0, z0), (x1, z0), (x1, z1), (x0, z1)], float)


def ngon(n, r, x=0.0, z=0.0, turn=0.0, rz=None):
    """A regular polygon, `turn` degrees about; `rz`: its reach north and south, if not `r`."""
    a = np.radians(turn) + np.arange(n) * 2 * np.pi / n
    return np.stack([x + np.cos(a) * r, z + np.sin(a) * (rz or r)], axis=1)


def turned(poly, deg, about=(0.0, 0.0)):
    c, s = np.cos(np.radians(deg)), np.sin(np.radians(deg))
    p = np.asarray(poly, float) - about
    return np.stack([p[:, 0] * c - p[:, 1] * s, p[:, 0] * s + p[:, 1] * c], axis=1) + about


def moved(poly, x, z):
    return np.asarray(poly, float) + (x, z)


def scaled(poly, k, about=None):
    p = np.asarray(poly, float)
    m = p.mean(axis=0) if about is None else np.asarray(about, float)
    return m + (p - m) * k


def inset(poly, d):
    """A convex polygon drawn in by `d` on every side."""
    p = np.asarray(poly, float)
    n = len(p)
    m = p.mean(axis=0)
    lines = []
    for i in range(n):
        a, b = p[i], p[(i + 1) % n]
        e = b - a
        nn = np.array([e[1], -e[0]]) / max(np.hypot(*e), 1e-9)
        if nn @ (a - m) < 0:
            nn = -nn
        lines.append((nn, nn @ a - d))
    out = []
    for i in range(n):
        (n0, d0), (n1, d1) = lines[i - 1], lines[i]
        det = n0[0] * n1[1] - n0[1] * n1[0]
        if abs(det) < 1e-6:
            out.append(p[i] - n1 * d)
        else:
            out.append(np.array([(d0 * n1[1] - d1 * n0[1]) / det, (n0[0] * d1 - n1[0] * d0) / det]))
    return np.array(out)


def clip(poly, by):
    """`poly` within the convex polygon `by` (none of it: an empty list)."""
    m = np.asarray(by, float).mean(axis=0)
    out = [np.asarray(p, float) for p in poly]
    n = len(by)
    for i in range(n):
        a, b = by[i], by[(i + 1) % n]
        nn = np.array([b[1] - a[1], a[0] - b[0]])
        if nn @ (a - m) < 0:
            nn = -nn
        d = nn @ a
        put = []
        for k in range(len(out)):
            p, q = out[k], out[(k + 1) % len(out)]
            dp, dq = nn @ p - d, nn @ q - d
            if dp <= 1e-9:
                put.append(p)
            if (dp < -1e-9 and dq > 1e-9) or (dp > 1e-9 and dq < -1e-9):
                put.append(p + (q - p) * (dp / (dp - dq)))
        out = put
        if len(out) < 3:
            return []
    return out


def inside(poly, x, z):
    m = np.asarray(poly, float).mean(axis=0)
    n = len(poly)
    for i in range(n):
        a, b = poly[i], poly[(i + 1) % n]
        nn = np.array([b[1] - a[1], a[0] - b[0]])
        if nn @ (a - m) < 0:
            nn = -nn
        if nn @ (np.array([x, z]) - a) > 0:
            return False
    return True


class Build:
    """One building in one state at one level of detail."""

    def __init__(self, name, seed, state, lod, height, cut=None, fit=(1.0, 1.0, 1.0)):
        """`fit`: how much broader, taller and deeper it stands than it is written down (as its painting has it)."""
        self.name, self.seed, self.state, self.lod, self.height = name, seed, state, lod, height
        self.fit = np.asarray(fit, float)
        self.faces = {}
        self.cut = cut or {}
        self.vols = []
        self.glow = True  # (its windows may be alight)
        self.lying = None  # (how what is being built lies, where it has fallen: `fallen`)

    # ---- What still stands ----------------------------------------------------------------------

    def shell(self, x, z):
        """How high the walls stand at (x, z)."""
        if self.state == "whole":
            return INF
        c = self.cut
        base, lean, rough = (c.get("wreck", (0.62, (0.0, 0.0), 0.16)) if self.state == "wreck" else c.get("frame", (0.1, (0.0, 0.0), 0.1)))
        t = base + lean[0] * x / 100.0 + lean[1] * z / 100.0
        t += rough * (noise(x, z, 46.0, self.seed + 1) * 0.75 + noise(x, z, 17.0, self.seed + 2) * 0.45)
        return max(t, 0.015) * self.height

    def jag(self, x, z):
        """The ragged edge of a broken wall on top of that."""
        return (noise(x * 1.0, z * 1.0, 7.3, self.seed + 3) * 0.6 + noise(x, z, 3.7, self.seed + 4) * 0.4) * min(0.045 * self.height, 11.0)

    def steel(self, x, z):
        """How high the steel does."""
        if self.state == "whole":
            return 0.0
        up = (0.12, 0.16) if self.state == "wreck" else (0.34, 0.26)
        return self.shell(x, z) + max(up[0] + up[1] * noise(x, z, 31.0, self.seed + 5) + 0.10 * noise(x, z, 9.0, self.seed + 6), 0.0) * self.height

    def stands(self, x, y, z):
        return y < self.shell(x, z)

    def sound(self, pts):
        """Whether what has these for its corners still stands whole: no break comes near any of them."""
        if self.state == "whole":
            return True
        p = np.asarray(pts, float)
        m = p.mean(axis=0)
        every = [*p, m, *((p + np.roll(p, 1, axis=0)) / 2), *((p + m) / 2)]
        return all(q[1] < self.shell(q[0], q[2]) + self.jag(q[0], q[2]) - 1.0 for q in every)

    # ---- Faces ----------------------------------------------------------------------------------

    def face(self, mat, pts, out=None, shade=1.0, emit=0.0, gloss=0.0, uv=None, normals=None, both=False):
        """A flat convex face of three corners or more. `out`: a way it faces (its corners are put in that order);
        `shade`: how much of the light comes to it, for each corner or all (the occlusion is baked over it)."""
        p = np.asarray(pts, float)
        if self.lying is not None:
            M, o = self.lying
            p = o + p @ M.T
            out = None if out is None else M @ np.asarray(out, float)
            normals = None if normals is None else [M @ np.asarray(v, float) for v in normals]
        p = p * self.fit
        n = np.zeros(3)
        for i in range(1, len(p) - 1):
            n += np.cross(p[i] - p[0], p[i + 1] - p[0])
        size = np.linalg.norm(n)
        if size < 1e-5:
            return
        n = n / size
        out = None if out is None else np.asarray(out, float) / self.fit
        sh = np.broadcast_to(np.asarray(shade, float), (len(p),)).copy()
        uv = None if uv is None else np.asarray(uv, float)
        ns = None if normals is None else np.array([F.unit(np.asarray(v, float) / self.fit) for v in normals])
        if out is not None and n @ out < 0:
            p, n, sh = p[::-1], -n, sh[::-1]
            uv = None if uv is None else uv[::-1]
            ns = None if ns is None else ns[::-1]
        if uv is None:
            uv = self.laid(mat, p, n)
        if ns is None:
            ns = np.tile(n, (len(p), 1))
        self.faces.setdefault(mat, []).append((p, ns, uv, sh, emit, gloss))
        if both:
            self.faces[mat].append(other_side((p, ns, uv, sh * 0.7, emit, gloss)))

    @staticmethod
    def frame_of(n):
        """Which way a face's texture runs: across, level, and up it (foliage.wgsl's `laid_frame`)."""
        across = np.cross(UP, n)
        k = np.linalg.norm(across)
        if k < 0.08:
            return np.array([1.0, 0.0, 0.0]), np.array([0.0, 0.0, -1.0])
        across = across / k
        return across, np.cross(n, across)

    def laid(self, mat, p, n):
        tile = TILES.get(mat)
        if tile is None:
            return np.zeros((len(p), 2))
        a, u = self.frame_of(n)
        return np.stack([p @ a / tile, -(p @ u) / tile], axis=1)

    def quad(self, mat, a, b, c, d, **kw):
        self.face(mat, [a, b, c, d], **kw)

    # ---- Walls ----------------------------------------------------------------------------------

    def wall(self, a, b, c, d, mat, out, thick=4.0, panes=None, smooth=None, step=None):
        """A wall: `a` to `b` along its foot, `d` to `c` along its top. `panes`: its windows (see `windows`).
        Wrecked, it stands as high as `shell` has it, its edge ragged, its inner side and its broken edge shown."""
        a, b, c, d = (np.asarray(v, float) for v in (a, b, c, d))
        out = np.asarray(out, float)
        at = lambda u, v: (a * (1 - u) + b * u) * (1 - v) + (d * (1 - u) + c * u) * v
        ns = None
        if smooth is not None:
            ns = lambda u: F.unit(smooth[0] * (1 - u) + smooth[1] * u)
        if self.state == "whole":
            if panes:
                self.windows(at, mat, out, panes)
            elif ns is not None:
                self.face(mat, [a, b, c, d], out=out, normals=[ns(0), ns(1), ns(1), ns(0)])
            else:
                self.face(mat, [a, b, c, d], out=out)
            return
        if self.sound([at(u, 1.0) for u in np.linspace(0.0, 1.0, max(2, int(np.linalg.norm(b - a) / 6.0) + 1))]):
            self.face(mat, [a, b, c, d], out=out, normals=None if ns is None else [ns(0), ns(1), ns(1), ns(0)])
            if panes and self.lod < 2:
                self.holes(at, out, panes, [1.0, 1.0], [0.0, 1.0])
            return
        length = np.linalg.norm(b - a)
        k = max(1, int(round(length / (step or (8.0, 15.0, 34.0)[self.lod]))))
        us = [0.0]
        for i in range(1, k):
            us.append((i + (h01(i, int(a[0] * 7), int(a[2] * 7), self.seed) - 0.5) * 0.5) / k)
        us.append(1.0)
        y0, y1 = a[1], d[1]
        tops = []
        for u in us:
            p = at(u, 0.5)
            y = self.shell(p[0], p[2]) + self.jag(p[0], p[2])
            tops.append(min(max((y - y0) / max(y1 - y0, 1e-6), 0.0), 1.0))
        inn = -out / max(np.linalg.norm(out), 1e-9) * thick
        rows = 14.0 / max(y1 - y0, 1e-6)
        for i in range(k):
            (u0, u1), (t0, t1) = (us[i], us[i + 1]), (tops[i], tops[i + 1])
            if max(t0, t1) < 0.01:
                continue
            o0, o1, i0, i1 = at(u0, t0), at(u1, t1), at(u0, t0) + inn, at(u1, t1) + inn
            cut0, cut1 = t0 < 0.999, t1 < 0.999
            lo0, lo1 = max(t0 - rows, 0.0), max(t1 - rows, 0.0)
            soot0 = 0.38 + 0.3 * h01(i, 5, self.seed) if cut0 else 1.0
            soot1 = 0.38 + 0.3 * h01(i + 1, 5, self.seed) if cut1 else 1.0
            n0, n1 = (None, None) if ns is None else (ns(u0), ns(u1))
            nn = None if ns is None else [n0, n1, n1, n0]
            if lo0 > 0.0 or lo1 > 0.0:
                self.face(mat, [at(u0, 0), at(u1, 0), at(u1, lo1), at(u0, lo0)], out=out, normals=nn)
            self.face(mat, [at(u0, lo0), at(u1, lo1), o1, o0], out=out, shade=[1.0, 1.0, soot1, soot0], normals=nn)
            # Its inner side, in the dark, and what broke.
            if cut0 or cut1:
                deep0, deep1 = max(t0 - rows * 2.2, 0.0), max(t1 - rows * 2.2, 0.0)
                self.face(mat, [at(u0, deep0) + inn, at(u1, deep1) + inn, i1, i0], out=-out, shade=[0.25, 0.25, 0.5, 0.5])
                self.face("rock", [o0, o1, i1, i0], out=UP, shade=0.8)
        if panes and self.lod < 2:
            self.holes(at, out, panes, tops, us)

    def windows(self, at, mat, out, panes):
        """A wall with windows: `cols` by `rows` of them, each `w` by `h` of its cell, `deep` behind the wall, from
        `lo` to `hi` of its height (shares), `lit` of them alight by night; `kind`: glass of the pane sheet's row."""
        cols, rows = panes["cols"], panes["rows"]
        w, h = panes.get("w", 0.5), panes.get("h", 0.6)
        lo, hi = panes.get("lo", 0.0), panes.get("hi", 1.0)
        edge = panes.get("edge", 0.0)
        deep = panes.get("deep", 1.6)
        inn = -out / np.linalg.norm(out) * deep
        kind, lit = panes.get("kind", 0), panes.get("lit", 0.3)
        U = lambda k: edge + (1 - 2 * edge) * k / cols
        V = lambda k: lo + (hi - lo) * k / rows
        key = int(abs(at(0, 0)).sum() * 13)
        if self.lod == 2:
            self.face(mat, [at(0, 0), at(1, 0), at(1, 1), at(0, 1)], out=out)
            for r in range(rows):
                v0, v1 = V(r + (1 - h) / 2), V(r + (1 + h) / 2)
                some = sum(h01(c, r, key, self.seed) < lit for c in range(cols)) / cols
                e = -inn / deep * 0.35
                self.pane([at(U(0), v0) + e, at(U(cols), v0) + e, at(U(cols), v1) + e, at(U(0), v1) + e], out, kind, 3, emit=some * 0.55 * w, across=cols)
            return
        flat = self.lod == 1
        if flat:
            self.face(mat, [at(0, 0), at(1, 0), at(1, 1), at(0, 1)], out=out)
        else:
            # Piers between its columns of windows, whole; the spandrels over and under each.
            xs = [0.0] + [x for c in range(cols) for x in (U(c + (1 - w) / 2), U(c + (1 + w) / 2))] + [1.0]
            for i in range(0, len(xs), 2):
                self.face(mat, [at(xs[i], 0), at(xs[i + 1], 0), at(xs[i + 1], 1), at(xs[i], 1)], out=out)
        for c in range(cols):
            u0, u1 = U(c + (1 - w) / 2), U(c + (1 + w) / 2)
            if not flat:
                ys = [0.0] + [y for r in range(rows) for y in (V(r + (1 - h) / 2), V(r + (1 + h) / 2))] + [1.0]
                for i in range(0, len(ys), 2):
                    if ys[i + 1] - ys[i] > 1e-4:
                        self.face(mat, [at(u0, ys[i]), at(u1, ys[i]), at(u1, ys[i + 1]), at(u0, ys[i + 1])], out=out)
            for r in range(rows):
                v0, v1 = V(r + (1 - h) / 2), V(r + (1 + h) / 2)
                q = [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)]
                on = self.glow and h01(c, r, key, self.seed) < lit
                which = int(h01(c, r, key, 77) * PANES)
                if flat:
                    self.pane([p - inn / deep * 0.3 for p in q], out, kind, which, emit=0.5 + 0.5 * h01(c, r, key, 9) if on else 0.0)
                    continue
                i = [p + inn for p in q]
                mid = (q[0] + q[2]) / 2
                for j in range(4):
                    e, f = (j, (j + 1) % 4)
                    self.face(mat, [q[e], q[f], i[f], i[e]], out=mid - (q[e] + q[f]) / 2, shade=[0.9, 0.9, 0.5, 0.5])
                self.pane(i, out, kind, which, emit=0.5 + 0.5 * h01(c, r, key, 9) if on else 0.0)

    def pane(self, q, out, kind, which, emit=0.0, across=1):
        """A window's glass: cell (`which`, `kind`) of the sheet."""
        s = 1.0 / PANES
        e = 0.004
        u0, u1, v0, v1 = which * s + e, (which + 1) * s - e, (kind + 1) * s - e, kind * s + e
        self.face("pane", q, out=out, emit=emit, gloss=0.55, uv=[(u0, v0), (u1, v0), (u1, v1), (u0, v1)])

    def holes(self, at, out, panes, tops, us):
        """A wrecked wall's windows: blown out, dark."""
        cols, rows = panes["cols"], panes["rows"]
        w, h = panes.get("w", 0.5), panes.get("h", 0.6)
        lo, hi, edge = panes.get("lo", 0.0), panes.get("hi", 1.0), panes.get("edge", 0.0)
        off = out / np.linalg.norm(out) * 0.3
        for c in range(cols):
            u0, u1 = (edge + (1 - 2 * edge) * (c + s) / cols for s in ((1 - w) / 2, (1 + w) / 2))
            top = min(np.interp(u0, us, tops), np.interp(u1, us, tops))
            for r in range(rows):
                v0, v1 = (lo + (hi - lo) * (r + s) / rows for s in ((1 - h) / 2, (1 + h) / 2))
                if v1 < top - 0.02:
                    self.pane([at(u0, v0) + off, at(u1, v0) + off, at(u1, v1) + off, at(u0, v1) + off], out, 3, int(h01(c, r, 5) * PANES))

    # ---- Solids ---------------------------------------------------------------------------------

    def vol(self, p0, y0, p1=None, y1=None, mat="concrete", roof=None, edge=1.4, panes=None, floor=22.0, smooth=False, cap=True, hollow=True, lid=None):
        """A storey, a tower, a plinth: a convex plan `p0` at `y0` up to `p1` at `y1`. `edge`: how far its top edge is
        worn off; `panes`: {side: its windows}, side None all of them; `floor`: from floor to floor within (wrecked)."""
        p0 = np.asarray(p0, float)
        p1 = p0 if p1 is None else np.asarray(p1, float)
        n = len(p0)
        mid = p0.mean(axis=0)
        roof = roof or mat
        edge = min(edge, (y1 - y0) * 0.4) if self.lod < 2 else 0.0
        over = y1 - edge
        t = (over - y0) / max(y1 - y0, 1e-6)
        pe = p0 * (1 - t) + p1 * t
        top = inset(p1, edge) if edge > 0 else p1
        P = lambda q, y: np.array([q[0], y, q[1]])
        normals = []
        for i in range(n):
            j = (i + 1) % n
            e = p0[j] - p0[i]
            nn = np.array([e[1], 0.0, -e[0]])
            if nn[0] * (p0[i][0] - mid[0]) + nn[2] * (p0[i][1] - mid[1]) < 0:
                nn = -nn
            m = (p1[i] + p1[j] - p0[i] - p0[j]) / 2
            lean = (m[0] * nn[0] + m[1] * nn[2]) / max(np.hypot(nn[0], nn[2]), 1e-9)
            nn = nn / max(np.linalg.norm(nn), 1e-9)
            normals.append(F.unit(np.array([nn[0], -lean / max(y1 - y0, 1e-6), nn[2]])))
        ends = [F.unit(normals[i - 1] + normals[i]) for i in range(n)]
        for i in range(n):
            j = (i + 1) % n
            if np.hypot(*(p0[j] - p0[i])) < 0.05 and np.hypot(*(pe[j] - pe[i])) < 0.05:
                continue
            w = None if panes is None else panes.get(i, panes.get(None))
            sm = (ends[i], ends[j]) if smooth else None
            self.wall(P(p0[i], y0), P(p0[j], y0), P(pe[j], over), P(pe[i], over), mat, normals[i], panes=w, smooth=sm)
            if edge > 0 and self.stands(*P((pe[i] + pe[j]) / 2, over)):
                self.face(mat, [P(pe[i], over), P(pe[j], over), P(top[j], y1), P(top[i], y1)], out=normals[i] + UP)
        if y0 > 2.0 and self.sound([P(q, y0) for q in p0]):
            # (Its underside, where it stands out over what carries it.)
            self.face(mat, [P(q, y0) for q in p0], out=-UP, shade=0.55)
        closed = self.sound([P(q, y1) for q in top])
        if cap and closed:
            self.face(roof, [P(q, y1) for q in top], out=UP)
        if hollow and not closed:
            self.within(p0, y0, p1, y1, floor, roof if cap else None)

    def within(self, p0, y0, p1, y1, floor, roof):
        """What a wreck shows of a storey's inside: its floors where they still hang, and its steel."""
        level = lambda y: p0 + (p1 - p0) * ((y - y0) / max(y1 - y0, 1e-6))
        k = max(1, int(round((y1 - y0) / floor)))
        ys = [y0 + (y1 - y0) * i / k for i in range(1, k + 1)]
        g = (13.0, 24.0, 48.0)[self.lod]
        for y in ys:
            poly = inset(level(min(y, y1)), 3.0)
            lo, hi = poly.min(axis=0), poly.max(axis=0)
            there = {}
            nx, nz = max(1, int(round((hi[0] - lo[0]) / g))), max(1, int(round((hi[1] - lo[1]) / g)))
            gx, gz = (hi - lo) / (nx, nz)
            for i in range(nx):
                for j in range(nz):
                    x, z = lo[0] + (i + 0.5) * gx, lo[1] + (j + 0.5) * gz
                    s = self.shell(x, z) + self.jag(x * 1.7, z * 1.7)
                    there[i, j] = s - y
            for (i, j), over in there.items():
                if over <= 0 or over > floor * (1.6 if y < y1 - 1 else 9.0):
                    continue
                cell = rect(lo[0] + i * gx, lo[0] + (i + 1) * gx, lo[1] + j * gz, lo[1] + (j + 1) * gz)
                c = clip(cell, poly)
                if len(c) < 3:
                    continue
                mat = roof if roof and y > y1 - 1 else "concrete"
                sh = 0.75 if y > y1 - 1 else 0.45 + 0.2 * h01(i, j, int(y))
                self.face(mat, [(q[0], y - (0 if y < y1 - 1 else 0.6), q[1]) for q in c], out=UP, shade=sh)
                for di, dj, e in ((-1, 0, (0, 3)), (1, 0, (1, 2)), (0, -1, (0, 1)), (0, 1, (3, 2))):
                    if there.get((i + di, j + dj), 1.0) <= 0:
                        q0, q1 = cell[e[0]], cell[e[1]]
                        if inside(poly, *q0) and inside(poly, *q1):
                            self.face("rock", [(q0[0], y - 2.6, q0[1]), (q1[0], y - 2.6, q1[1]), (q1[0], y, q1[1]), (q0[0], y, q0[1])], out=(di, 0, dj), shade=0.7)
        self.skeleton(level, y0, y1, ys)

    def skeleton(self, level, y0, y1, ys):
        """The columns and beams of a storey's steel, where they stand out of what is left of its walls."""
        gap = (19.0, 27.0, 48.0)[self.lod]
        foot = inset(level(y0), 2.5)
        posts = []
        n = len(foot)
        size = np.hypot(*(foot.max(axis=0) - foot.min(axis=0)))
        ring = []
        for i in range(n):
            a, b = foot[i], foot[(i + 1) % n]
            k = max(1, int(round(np.hypot(*(b - a)) / gap)))
            for s in range(k):
                ring.append((i, s / k))
        mid = foot.mean(axis=0)
        inner = []
        if size > gap * 2.4:
            lo, hi = foot.min(axis=0), foot.max(axis=0)
            small = inset(foot, gap * 0.6)
            nx, nz = max(1, int((hi[0] - lo[0]) / gap)), max(1, int((hi[1] - lo[1]) / gap))
            for i in range(1, nx):
                for j in range(1, nz):
                    q = lo + (hi - lo) * (i / nx, j / nz)
                    if inside(small, *q):
                        inner.append((i, j, q))
        bar = max(0.9, min(1.7, size * 0.011)) * (1.0, 1.15, 1.9)[self.lod]

        def at(which, y):
            if which[0] == "r":
                _, i, s = which
                p = inset(level(y), 2.5)
                return p[i] * (1 - s) + p[(i + 1) % n] * s
            q = which[1]
            return mid + (q - mid) * (np.hypot(*(level(y)[0] - level(y).mean(axis=0))) / max(np.hypot(*(level(y0)[0] - mid)), 1e-6))

        posts = [("r", i, s) for i, s in ring] + [("i", q) for _, _, q in inner]
        tops = {}
        for k, w in enumerate(posts):
            q = at(w, y0)
            top = min(self.steel(q[0], q[1]), y1)
            low = max(min(self.shell(q[0], q[1]) - 8.0, y1), y0)
            tops[k] = (top, low)
            if top <= low + 2.0 or h01(k, int(y0), self.seed, 3) < 0.12:
                tops[k] = (0.0, 0.0)
                continue
            if top > y1 - 0.5:
                # (It goes on in the storey over it.)
                a, c = at(w, low), at(w, top)
                self.bar((a[0], low, a[1]), (c[0], top, c[1]), bar, ends=False)
                continue
            # (Bent over at its top.)
            bend = np.array([noise(q[0], q[1], 13.0, self.seed + 11), noise(q[0], q[1], 13.0, self.seed + 12)]) * (top - low) * 0.22
            kink = low + (top - low) * (0.45 + 0.35 * h01(k, 9))
            a, b, c = at(w, low), at(w, kink), at(w, top) + bend
            self.bar((a[0], low, a[1]), (b[0], kink, b[1]), bar, ends=False)
            self.bar((b[0], kink, b[1]), (c[0], top, c[1]), bar, ends="b")
        m = len(ring)
        for y in ys:
            if y > y1 - 0.5:
                y = y1 - 1.0
            links = [(k, (k + 1) % m) for k in range(m)]
            for a_, (i, j, q) in enumerate(inner):
                for b_, (i2, j2, _) in enumerate(inner):
                    if (i2, j2) in ((i + 1, j), (i, j + 1)):
                        links.append((m + a_, m + b_))
                near = min(range(m), key=lambda k: np.hypot(*(at(posts[k], y0) - q)))
                if h01(a_, 4) < 0.6:
                    links.append((m + a_, near))
            for a_, b_ in links:
                r = h01(a_, b_, int(y), self.seed)
                up = [tops[k][0] > y and tops[k][1] < y + 4.0 for k in (a_, b_)]
                if not any(up) or r < 0.2:
                    continue
                pa, pb = at(posts[a_], y), at(posts[b_], y)
                ya, yb = y, y
                if not all(up) or r > 0.86:
                    # (Torn off at one end, hanging.)
                    drop = (0.35 + 0.6 * h01(a_, b_, 8)) * np.hypot(*(pb - pa))
                    short = 0.35 + 0.5 * h01(a_, b_, 7)
                    if up[0]:
                        pb, yb = pa + (pb - pa) * short, y - drop * short
                    else:
                        pa, ya = pb + (pa - pb) * short, y - drop * short
                self.bar((pa[0], ya, pa[1]), (pb[0], yb, pb[1]), bar * 0.9, sides=3, ends=False)

    def bar(self, a, b, r, mat="metal", shade=0.9, sides=None, taper=1.0, ends=True):
        """A beam from `a` to `b`, `r` half its breadth."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        d = b - a
        L = np.linalg.norm(d)
        if L < 0.3:
            return
        d = d / L
        s = np.cross(d, UP)
        if np.linalg.norm(s) < 0.05:
            s = np.array([1.0, 0.0, 0.0])
        s = F.unit(s)
        t = np.cross(s, d)
        sides = sides or (4, 4, 3)[self.lod]
        ang = np.pi / sides + np.arange(sides) * 2 * np.pi / sides
        k = r * (1.3 if sides <= 4 else 1.0)
        ra = [a + (s * np.cos(x) + t * np.sin(x)) * k for x in ang]
        rb = [b + (s * np.cos(x) + t * np.sin(x)) * k * taper for x in ang]
        for i in range(sides):
            j = (i + 1) % sides
            m = (ra[i] + ra[j]) / 2 - a
            if sides > 4:
                ni, nj = (ra[i] - a) / k, (ra[j] - a) / k
                self.face(mat, [ra[i], ra[j], rb[j], rb[i]], out=m, shade=shade, normals=[ni, nj, nj, ni])
            else:
                self.face(mat, [ra[i], ra[j], rb[j], rb[i]], out=m, shade=shade)
        if ends and self.lod < 2:
            self.face(mat, rb, out=d, shade=shade)
            if ends is True:
                self.face(mat, ra, out=-d, shade=shade)

    def beam(self, a, b, w, h, mat="concrete", w2=None, h2=None, up=None, shade=1.0):
        """A great beam, a leg, a buttress: `w` across and `h` deep at `a`, `w2` and `h2` at `b`; broken off where it
        stands over what is left."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        w2, h2 = (w if w2 is None else w2), (h if h2 is None else h2)
        broken = False
        if self.state != "whole":
            ts = np.linspace(0, 1, 25)
            over = [not self.stands(*(a + (b - a) * t)) for t in ts]
            if over[0]:
                return
            if any(over):
                t = ts[over.index(True)]
                b = a + (b - a) * t
                w2, h2 = w + (w2 - w) * t, h + (h2 - h) * t
                broken = True
        d = F.unit(b - a)
        ref = UP if up is None else np.asarray(up, float)
        s = np.cross(d, ref)
        s = np.array([1.0, 0, 0]) if np.linalg.norm(s) < 0.05 else F.unit(s)
        t = np.cross(s, d)
        sig = ((-1, -1), (1, -1), (1, 1), (-1, 1))
        ca = [a + s * x * w / 2 + t * y * h / 2 for x, y in sig]
        cb = [b + s * x * w2 / 2 + t * y * h2 / 2 for x, y in sig]
        if broken:
            cb = [q + d * (h01(i, int(a[0]), int(a[2]), self.seed) - 0.7) * max(w2, h2) * 0.5 for i, q in enumerate(cb)]
        for i in range(4):
            j = (i + 1) % 4
            self.face(mat, [ca[i], ca[j], cb[j], cb[i]], out=(ca[i] + ca[j]) / 2 - a, shade=[shade, shade, shade * (0.5 if broken else 1), shade * (0.5 if broken else 1)])
        self.face("rock" if broken else mat, cb, out=d, shade=0.7 if broken else shade)
        self.face(mat, ca, out=-d, shade=shade)

    def spike(self, x, z, y0, y1, w, lean=(0.0, 0.0), d=None, mat="concrete", tip=0.12, turn=45.0):
        """A tapering pinnacle."""
        if not self.stands(x, y0 + (y1 - y0) * 0.25, z):
            return
        d = d or w
        p = turned(rect(-w / 2, w / 2, -d / 2, d / 2), turn)
        st, self.state = self.state, "whole"
        self.vol(moved(p, x, z), y0, moved(p * tip, x + lean[0], z + lean[1]), y1, mat=mat, edge=0.0)
        self.state = st

    def lathe(self, x, z, prof, mat="concrete", sides=None, inner=False, hollow=False, cap=None, squash=1.0):
        """A round thing about the vertical at (x, z): `prof` its (radius, height)s from the foot up; `inner`: seen from
        within (a funnel's throat)."""
        sides = sides or (20, 12, 7)[self.lod]
        for (r0, y0), (r1, y1) in zip(prof[:-1], prof[1:]):
            if self.state != "whole" and not self.stands(x, max(y0, y1), z):
                if self.stands(x, min(y0, y1), z) and y1 > y0 and not inner:
                    self.vol(ngon(sides, r0, x, z), y0, ngon(sides, max(r1, 0.01), x, z), y1, mat=mat, edge=0.0, smooth=True, cap=False, hollow=hollow)
                continue
            dy, dr = y1 - y0, r1 - r0
            L = math.hypot(dy, dr)
            if L < 1e-6:
                continue
            nr, ny = dy / L, -dr / L
            if inner:
                nr, ny = -nr, -ny
            for i in range(sides):
                a0, a1 = (2 * np.pi * (i + k) / sides for k in (0, 1))
                c0, s0, c1, s1 = np.cos(a0), np.sin(a0), np.cos(a1), np.sin(a1)
                p = [(x + c0 * r0, y0, z + s0 * r0), (x + c1 * r0, y0, z + s1 * r0), (x + c1 * r1, y1, z + s1 * r1), (x + c0 * r1, y1, z + s0 * r1)]
                ns = [(c0 * nr, ny, s0 * nr), (c1 * nr, ny, s1 * nr), (c1 * nr, ny, s1 * nr), (c0 * nr, ny, s0 * nr)]
                tile = TILES.get(mat, 48.0)
                round_ = max(1, round(2 * np.pi * max(r0, r1) / tile * 2)) / 2
                v0, v1 = -y0 * self.fit[1] / tile, -(y0 + L) * self.fit[1] / tile
                uv = [(-(i) / sides * round_, v0), (-(i + 1) / sides * round_, v0), (-(i + 1) / sides * round_, v1), (-(i) / sides * round_, v1)]
                mm = (i + 0.5) / sides * 2 * np.pi
                self.face(mat, p, out=(np.cos(mm) * nr, ny, np.sin(mm) * nr), normals=ns, uv=uv)
        if cap:
            r, y = prof[-1]
            if self.state == "whole" or self.stands(x, y, z):
                self.face(cap, [(x + np.cos(t) * r, y, z + np.sin(t) * r) for t in np.arange(sides) * 2 * np.pi / sides], out=UP)

    def funnel(self, x, z, y0, y1, r0, r1, lip=None, mat="concrete", throat=0.5):
        """A cooling tower, a vent: its flaring wall, its lip and its dark throat."""
        lip = lip or max(r1 * 0.22, 1.2)
        self.lathe(x, z, [(r0, y0), (r0 * 0.55 + r1 * 0.45, y0 + (y1 - y0) * 0.45), (r1 + lip, y1 - lip * 0.5), (r1 + lip, y1), (r1, y1)], mat)
        if self.lod < 2 and (self.state == "whole" or self.stands(x, y1, z)):
            self.lathe(x, z, [(r1 * 0.8, y1 - (y1 - y0) * throat), (r1, y1)], mat, inner=True)
        if self.state == "whole" or self.stands(x, y1, z):
            sides = (20, 12, 7)[self.lod]
            deep = y1 - ((y1 - y0) * throat if self.lod < 2 else 0.2)
            r = r1 * (0.8 if self.lod < 2 else 1.0)
            self.face("metal", [(x + np.cos(t) * r, deep, z + np.sin(t) * r) for t in np.arange(sides) * 2 * np.pi / sides], out=UP, shade=0.06)

    def ring(self, x, y, z, R, r, a0=0.0, a1=360.0, tilt=(0.0, 0.0), mat="concrete", sides=None, seg=None, flat=1.0):
        """A ring, or an arc of one from `a0` to `a1` degrees, `r` thick (`flat`: its height over that), tipped."""
        seg = seg or max(3, int((28, 16, 9)[self.lod] * abs(a1 - a0) / 360.0))
        sides = sides or (7, 5, 4)[self.lod]
        tx, tz = np.radians(tilt[0]), np.radians(tilt[1])
        Rx = np.array([[1, 0, 0], [0, np.cos(tx), -np.sin(tx)], [0, np.sin(tx), np.cos(tx)]])
        Rz = np.array([[np.cos(tz), -np.sin(tz), 0], [np.sin(tz), np.cos(tz), 0], [0, 0, 1]])
        M = Rz @ Rx
        o = np.array([x, y, z], float)
        rows = []
        for i in range(seg + 1):
            a = np.radians(a0 + (a1 - a0) * i / seg)
            rad = np.array([np.cos(a), 0.0, np.sin(a)])
            row = []
            for j in range(sides):
                b = 2 * np.pi * (j + 0.5) / sides
                nn = rad * np.cos(b) + UP * np.sin(b)
                row.append((o + M @ (rad * (R + r * np.cos(b)) + UP * r * flat * np.sin(b)), M @ nn))
            rows.append(row)
        for i in range(seg):
            m = (rows[i][0][0] + rows[i + 1][0][0]) / 2
            if self.state != "whole" and not self.stands(*m):
                continue
            for j in range(sides):
                k = (j + 1) % sides
                q = [rows[i][j], rows[i + 1][j], rows[i + 1][k], rows[i][k]]
                tile = TILES.get(mat, 48.0)
                L = R * np.radians(a1 - a0) / tile
                uv = [(L * i / seg, j / sides * r * 6 / tile), (L * (i + 1) / seg, j / sides * r * 6 / tile), (L * (i + 1) / seg, (j + 1) / sides * r * 6 / tile), (L * i / seg, (j + 1) / sides * r * 6 / tile)]
                self.face(mat, [p for p, _ in q], out=q[0][1] + q[2][1], normals=[nn for _, nn in q], uv=uv)
        if abs(a1 - a0) < 359.0:
            for end, s in ((0, -1), (seg, 1)):
                m = np.mean([p for p, _ in rows[end]], axis=0)
                if self.state == "whole" or self.stands(*m):
                    a = np.radians(a0 if end == 0 else a1)
                    self.face(mat, [p for p, _ in rows[end]], out=M @ np.array([-np.sin(a), 0, np.cos(a)]) * s * np.sign(a1 - a0))

    def pipe(self, pts, r, mat="metal", sides=None):
        """A pipe or a cable through these places."""
        for a, b in zip(pts[:-1], pts[1:]):
            m = (np.asarray(a, float) + np.asarray(b, float)) / 2
            if self.state == "whole" or self.stands(*m):
                self.bar(a, b, r, mat=mat, sides=sides or (7, 5, 3)[self.lod], shade=0.95, ends=False)

    def mast(self, x, z, y0, y1, r=0.8, lean=(0.0, 0.0)):
        if self.lod < 2 and self.stands(x, y0 + 1, z):
            self.bar((x, y0, z), (x + lean[0], y1, z + lean[1]), r, taper=0.35, sides=4)

    # ---- What has fallen ------------------------------------------------------------------------

    def fallen(self, at, along, make):
        """What `make` builds upright about its own foot, lying `at` a place with its top pointing `along`; whole,
        whatever became of the rest."""
        up = F.unit(np.asarray(along, float))
        x = np.cross(up, UP)
        x = np.array([1.0, 0.0, 0.0]) if np.linalg.norm(x) < 0.05 else F.unit(x)
        state, self.state = self.state, "whole"
        self.lying = (np.stack([x, up, np.cross(x, up)], axis=1), np.asarray(at, float))
        make()
        self.lying, self.state = None, state

    def rubble(self, poly, high, count, size=(3.0, 9.0), spill=1.0, sticks=0):
        """A heap over the plan `poly` (drawn out `spill` times), up to `high`, blocks and bent steel on it."""
        poly = scaled(poly, spill)
        lo, hi = poly.min(axis=0), poly.max(axis=0)
        mid = (lo + hi) / 2
        half = (hi - lo) / 2
        n = (11, 7, 4)[self.lod]

        def up(x, z):
            r = max(abs(x - mid[0]) / half[0], abs(z - mid[1]) / half[1]) * 0.55 + math.hypot((x - mid[0]) / half[0], (z - mid[1]) / half[1]) * 0.45
            k = max(1.0 - r, 0.0) ** 0.7
            return max(k * high * (0.75 + 0.45 * noise(x, z, 23.0, self.seed + 21) + 0.25 * noise(x, z, 9.0, self.seed + 22)), 0.0) - 1.2

        xs, zs = np.linspace(lo[0], hi[0], n + 1), np.linspace(lo[1], hi[1], n + 1)
        H = np.array([[up(x, z) for x in xs] for z in zs])
        for j in range(n):
            for i in range(n):
                p = [(xs[i], H[j, i], zs[j]), (xs[i + 1], H[j, i + 1], zs[j]), (xs[i + 1], H[j + 1, i + 1], zs[j + 1]), (xs[i], H[j + 1, i], zs[j + 1])]
                if max(q[1] for q in p) < -1.0:
                    continue
                for tri in ((0, 1, 2), (0, 2, 3)) if (i + j) % 2 else ((0, 1, 3), (1, 2, 3)):
                    self.face("rock", [p[k] for k in tri], out=UP, shade=0.55 + 0.35 * h01(i, j, tri[1], self.seed))
        keep = (0.62, 0.3, 0.08)[self.lod]
        for k in range(int(count)):
            if h01(k, 91) > keep:
                continue
            x, z = mid[0] + (h01(k, 1, self.seed) * 2 - 1) * half[0] * 1.02, mid[1] + (h01(k, 2, self.seed) * 2 - 1) * half[1] * 1.02
            s = size[0] * (size[1] / size[0]) ** (h01(k, 3, self.seed) ** 1.5)
            self.block(x, max(up(x, z), 0.0), z, s * (0.6 + 0.9 * h01(k, 4)), s * (0.25 + 0.45 * h01(k, 5)), s * (0.5 + 0.7 * h01(k, 6)), k, mat="concrete" if h01(k, 7) < 0.55 else "rock")
        for k in range(int(sticks)):
            if h01(k, 92) > (0.7, 0.4, 0.0)[self.lod]:
                continue
            x, z = mid[0] + (h01(k, 11, self.seed) * 2 - 1) * half[0] * 0.8, mid[1] + (h01(k, 12, self.seed) * 2 - 1) * half[1] * 0.8
            y = max(up(x, z), 0.0)
            a = h01(k, 13) * 6.28
            L = 9.0 + 22.0 * h01(k, 14)
            e = 0.15 + 0.9 * h01(k, 15) ** 1.6
            self.bar((x - np.cos(a) * 3, y - 2, z - np.sin(a) * 3), (x + np.cos(a) * L * np.cos(e), y + L * np.sin(e), z + np.sin(a) * L * np.cos(e)), 1.0 + 0.5 * h01(k, 16), sides=3, ends="b")

    def block(self, x, y, z, sx, sy, sz, key, mat="concrete"):
        """A broken piece lying about, askew."""
        a, b, c = (h01(key, 31) * 6.28, (h01(key, 32) - 0.5) * 0.9, (h01(key, 33) - 0.5) * 0.9)
        Ry = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
        Rx = np.array([[1, 0, 0], [0, np.cos(b), -np.sin(b)], [0, np.sin(b), np.cos(b)]])
        Rz = np.array([[np.cos(c), -np.sin(c), 0], [np.sin(c), np.cos(c), 0], [0, 0, 1]])
        M = Ry @ Rx @ Rz
        o = np.array([x, y + sy * 0.25, z])
        c8 = {}
        for i, sxn in enumerate((-1, 1)):
            for j, syn in enumerate((-1, 1)):
                for k, szn in enumerate((-1, 1)):
                    jog = 1.0 - 0.3 * h01(key, i * 4 + j * 2 + k, 41)
                    c8[i, j, k] = o + M @ (np.array([sxn * sx, syn * sy, szn * sz]) * 0.5 * jog)
        for axis in range(3):
            for s in (0, 1):
                idx = [(s, 0, 0), (s, 1, 0), (s, 1, 1), (s, 0, 1)]
                idx = [tuple(np.roll(q, axis)) for q in idx]
                pts = [c8[q] for q in idx]
                m = np.mean(pts, axis=0) - np.mean(list(c8.values()), axis=0)
                if m[1] < -0.55 * np.linalg.norm(m):
                    continue  # (The side it lies on.)
                self.face(mat, pts, out=m, shade=0.85)

    # ---- Done -----------------------------------------------------------------------------------

    def let_fall(self):
        """Takes away what hangs in the air, the faces that nothing carries down to the ground; how many they were."""
        every = [(mat, f) for mat, fs in self.faces.items() for f in fs]
        tris, of = [], []
        for k, (_, f) in enumerate(every):
            p = f[0]
            for i in range(1, len(p) - 1):
                tris.append((p[0], p[i], p[i + 1]))
                of.append(k)
        tris, of = np.array(tris), np.array(of)
        lo = tris.min(axis=(0, 1)) - 4
        s = max((tris.max(axis=(0, 1)) - lo).max() / 180.0, 1.5)
        size = np.ceil((tris.max(axis=(0, 1)) + 4 - lo) / s).astype(np.int64) + 2
        cells, owner = [], []
        a, e1, e2 = tris[:, 0], tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0]
        longest = np.maximum(np.linalg.norm(e1, axis=1), np.linalg.norm(e2, axis=1))
        steps = np.clip(np.ceil(longest / (s * 0.6)).astype(int), 1, 400)
        for k in np.unique(steps):
            w = np.where(steps == k)[0]
            i, j = np.meshgrid(np.arange(k + 1), np.arange(k + 1), indexing="ij")
            ok = i + j <= k
            u, v = i[ok] / k, j[ok] / k
            for part in np.array_split(w, max(1, len(w) * len(u) // 2000000)):
                q = a[part, None] + e1[part, None] * u[None, :, None] + e2[part, None] * v[None, :, None]
                c = ((q - lo) / s).astype(np.int64)
                cells.append((c[..., 0] * size[1] * size[2] + c[..., 1] * size[2] + c[..., 2]).reshape(-1))
                owner.append(np.repeat(of[part], len(u)))
        cells, owner = np.concatenate(cells), np.concatenate(owner)
        full, at = np.unique(cells, return_inverse=True)
        # Cells that touch hold on to one another.
        pairs = []
        for dx in (0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    if (dx, dy, dz) <= (0, 0, 0):
                        continue
                    other = full + dx * size[1] * size[2] + dy * size[2] + dz
                    i = np.searchsorted(full, other)
                    i[i == len(full)] = 0
                    hit = full[i] == other
                    pairs.append(np.stack([np.where(hit)[0], i[hit]], axis=1))
        pairs = np.concatenate(pairs)
        label = np.arange(len(full))
        while True:
            low = np.minimum(label[pairs[:, 0]], label[pairs[:, 1]])
            new = label.copy()
            np.minimum.at(new, pairs[:, 0], low)
            np.minimum.at(new, pairs[:, 1], low)
            np.minimum.at(new, label, new)
            new = new[new]
            if (new == label).all():
                break
            label = new
        height = (full // size[2]) % size[1] * s + lo[1]
        ground = np.zeros(len(full), bool)
        ground[np.unique(label[height < 2.5])] = True
        held = np.zeros(len(every), bool)
        np.logical_or.at(held, owner, ground[label[at]])
        if held.all():
            return 0
        self.gone = [(mat, f) for (mat, f), keep in zip(every, held) if not keep]
        self.faces = {}
        for (mat, f), keep in zip(every, held):
            if keep:
                self.faces.setdefault(mat, []).append(f)
        return int((~held).sum())

    def mend(self):
        """Gives every face that is seen from behind somewhere (the inside of a wall through a gap in another) its other
        side: the game draws none, and one looked right through the building there. How many."""
        every = [(mat, k) for mat, fs in self.faces.items() for k in range(len(fs))]
        behind = seen_from_behind([self.faces[mat][k][0] for mat, k in every])
        for mat, k in (every[i] for i in behind):
            p, ns, uv, sh, _, gloss = self.faces[mat][k]
            self.faces[mat].append(other_side((p, ns, uv, sh * 0.8, 0.0, gloss)))
        return len(behind)

    def model(self, width, crown=None, contact=None, reach=90.0):
        """The faces as a model of build.py's, its occlusion baked."""
        m = F.Model(self.name)
        self.fell = self.let_fall()
        self.mended = self.mend()
        every = [(mat, f) for mat, fs in self.faces.items() for f in fs]
        ao = occlusion(every, self.height, reach)
        k = 0
        tallest = 0.0
        for mat, fs in self.faces.items():
            part = m.part(mat)
            pos, nrm, uv, col, tri = [], [], [], [], []
            for p, ns, t, sh, emit, gloss in fs:
                b = len(pos)
                for i in range(len(p)):
                    pos.append(p[i])
                    nrm.append(ns[i])
                    uv.append(t[i])
                    col.append((min(ao[k] * sh[i], 1.0), 0.0, gloss, emit))
                    tallest = max(tallest, p[i][1])
                    k += 1
                tri += [(b, b + i, b + i + 1) for i in range(1, len(p) - 1)]
            part.add(pos, nrm, uv, col, tri)
        m.meta = {"height": float(tallest), "width": float(width), "crown": crown or [0.0, float(tallest * 0.5), 0.0, float(max(width, tallest) * 0.5)], "contact": float(contact or width * 0.45)}
        return m


def other_side(face):
    """The same face from behind. (Its corners go the other way about from the same one, so that a warped face is folded
    along the same line on both sides.)"""
    p, ns, uv, sh, emit, gloss = face
    back = np.r_[0, np.arange(len(p) - 1, 0, -1)]
    return p[back], -ns[back], uv[back], sh[back], emit, gloss


def seen_from_behind(faces, pixels=300):
    """Which of these (flat, convex, each its corners in order) show their backs to somebody who looks at them all from
    about them or from above: each drawn from thirty-two sides, the nearest at every pixel looked at."""
    tris = np.array([(p[0], p[i], p[i + 1]) for p in faces for i in range(1, len(p) - 1)])
    whose = np.array([k for k, p in enumerate(faces) for _ in range(1, len(p) - 1)])
    normal = np.cross(tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0])
    lo, hi = tris.min(axis=(0, 1)), tris.max(axis=(0, 1))
    middle, scale = (lo + hi) / 2, pixels / np.linalg.norm(hi - lo)
    seen = np.zeros(len(faces), int)
    for k in range(32):
        up, about = np.radians((4, 24, 46, 72)[k // 8]), np.radians(45 * (k % 8) + 11 * (k // 8) + 7)
        way = np.array([np.cos(up) * np.sin(about), np.sin(up), np.cos(up) * np.cos(about)])
        right = np.array([np.cos(about), 0.0, -np.sin(about)])
        at = (tris - middle) * scale
        x, y, z = at @ right + pixels / 2, at @ np.cross(way, right) + pixels / 2, at @ way
        front = normal @ way > 0
        x0, x1 = np.ceil(x.min(axis=1) - 0.5).astype(int), np.floor(x.max(axis=1) - 0.5).astype(int)
        y0, y1 = np.ceil(y.min(axis=1) - 0.5).astype(int), np.floor(y.max(axis=1) - 0.5).astype(int)
        across = np.maximum(x1 - x0 + 1, 0)
        many = across * np.maximum(y1 - y0 + 1, 0)
        t = np.repeat(np.arange(len(tris)), many)
        step = np.arange(len(t)) - np.repeat(np.cumsum(many) - many, many)
        px, py = x0[t] + step % across[t], y0[t] + step // across[t]
        # (Where in its triangle each pixel's middle is, if it is in it at all.)
        ax, ay, bx, by = x[:, 1] - x[:, 0], y[:, 1] - y[:, 0], x[:, 2] - x[:, 0], y[:, 2] - y[:, 0]
        area = ax * by - bx * ay
        area = np.where(np.abs(area) < 1e-9, np.inf, area)
        cx, cy = px + 0.5 - x[t, 0], py + 0.5 - y[t, 0]
        u, v = (cx * by[t] - bx[t] * cy) / area[t], (ax[t] * cy - cx * ay[t]) / area[t]
        within = (u >= 0) & (v >= 0) & (u + v <= 1) & np.isfinite(area[t])
        t, u, v, place = t[within], u[within], v[within], (py * (pixels + 2) + px)[within]
        # (Of two sides in one place the one that faces here.)
        near = z[t, 0] + u * (z[t, 1] - z[t, 0]) + v * (z[t, 2] - z[t, 0]) + np.where(front[t], 0.05, 0.0)
        order = np.argsort(-near)
        _, first = np.unique(place[order], return_index=True)
        nearest = t[order[first]]
        seen += np.bincount(whose[nearest[~front[nearest]]], minlength=len(faces))
    return np.flatnonzero(seen > 3)


def occlusion(every, height, reach):
    """How much of the sky every corner of these faces sees (0..1), by marching rays through the building cut into cells."""
    pts, nrm = [], []
    tris = []
    for mat, (p, ns, *_rest) in every:
        m = p.mean(axis=0)
        for i in range(len(p)):
            # (A little in from its corner: the corner itself lies in the wall beside it.)
            pts.append(p[i] + (m - p[i]) * min(0.25, 2.5 / max(np.linalg.norm(m - p[i]), 1e-6)))
            nrm.append(ns[i])
        for i in range(1, len(p) - 1):
            tris.append((p[0], p[i], p[i + 1]))
    pts, nrm, tris = np.array(pts), np.array(nrm), np.array(tris)
    lo, hi = tris.min(axis=(0, 1)) - 6, tris.max(axis=(0, 1)) + 6
    s = max((hi - lo).max() / 110.0, 1.3)
    size = np.ceil((hi - lo) / s).astype(int) + 1
    full = np.zeros(size, bool)
    a, e1, e2 = tris[:, 0], tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0]
    longest = np.maximum(np.linalg.norm(e1, axis=1), np.linalg.norm(e2, axis=1))
    steps = np.clip(np.ceil(longest / (s * 0.6)).astype(int), 1, 300)
    for k in np.unique(steps):
        w = np.where(steps == k)[0]
        i, j = np.meshgrid(np.arange(k + 1), np.arange(k + 1), indexing="ij")
        ok = i + j <= k
        u, v = i[ok] / k, j[ok] / k
        for part in np.array_split(w, max(1, len(w) * len(u) // 2000000)):
            q = a[part, None] + e1[part, None] * u[None, :, None] + e2[part, None] * v[None, :, None]
            c = ((q - lo) / s).astype(int).reshape(-1, 3)
            full[c[:, 0], c[:, 1], c[:, 2]] = True
    # Forty ways about each corner's normal, the more the nearer it.
    n = 40
    g = (np.arange(n) + 0.5) / n
    th = np.arange(n) * 2.39996
    r, z = np.sqrt(g), np.sqrt(1 - g)
    t = np.cross(nrm, np.where(np.abs(nrm[:, :1]) < 0.9, [[1.0, 0, 0]], [[0, 0, 1.0]]))
    t = t / np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
    b = np.cross(nrm, t)
    seen = np.zeros(len(pts))
    o = pts + nrm * s * 1.6
    for k in range(n):
        d = t * (r[k] * np.cos(th[k])) + b * (r[k] * np.sin(th[k])) + nrm * z[k]
        block = np.zeros(len(pts))
        dist = 0.0
        while dist < reach:
            q = o + d * dist
            c = ((q - lo) / s).astype(int)
            within = ((c >= 0) & (c < size)).all(axis=1)
            hit = np.zeros(len(pts), bool)
            ci = c[within]
            hit[within] = full[ci[:, 0], ci[:, 1], ci[:, 2]]
            hit |= q[:, 1] < -1.0
            block = np.maximum(block, hit * (1.0 - dist / reach) ** 0.7)
            dist += s * (1.0 if dist < s * 12 else 2.0)
        seen += 1.0 - block
    return np.clip(0.12 + 0.95 * (seen / n) ** 0.9, 0.0, 1.0)
