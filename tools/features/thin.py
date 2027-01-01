"""Fewer triangles for a mesh where they are not missed: its edges drawn together one after another, the least
missed first (Garland and Heckbert's quadric errors), for as long as its surface stays within a distance of where
it was. What a point carries besides its place (how dark it lies) counts as more axes of it, so that a flat face
in the shade of a crack keeps the points the shade needs.
"""
import heapq

import numpy as np


def _quadrics(points, tris):
    """Each triangle's: how far anything is from its plane, in as many axes as `points` have, by its area."""
    p, q, r = points[tris[:, 0]], points[tris[:, 1]], points[tris[:, 2]]
    e1 = q - p
    e1 /= np.maximum(np.linalg.norm(e1, axis=1, keepdims=True), 1e-9)
    e2 = r - p
    e2 -= e1 * (e1 * e2).sum(axis=1, keepdims=True)
    e2 /= np.maximum(np.linalg.norm(e2, axis=1, keepdims=True), 1e-9)
    n = points.shape[1]
    a = np.eye(n)[None] - e1[:, :, None] * e1[:, None, :] - e2[:, :, None] * e2[:, None, :]
    b = e1 * (p * e1).sum(axis=1, keepdims=True) + e2 * (p * e2).sum(axis=1, keepdims=True) - p
    c = (p * p).sum(axis=1) - (p * e1).sum(axis=1) ** 2 - (p * e2).sum(axis=1) ** 2
    area = 0.5 * np.linalg.norm(np.cross((q - p)[:, :3], (r - p)[:, :3]), axis=1)
    return a * area[:, None, None], b * area[:, None], c * area, area


def thinned(points, tris, tolerance, carried=None, weight=1.0):
    """`points` and `tris` with as few triangles as keep the surface within about `tolerance` of itself. `carried`: a number
    a point, of which a difference of 1 counts as `weight` units. Returns the points left and their triangles."""
    p = np.asarray(points, float)
    if carried is not None:
        p = np.hstack([p, np.asarray(carried, float).reshape(-1, 1) * weight])
    dims = p.shape[1]
    a, b, c, area = _quadrics(p, tris)
    count = len(p)
    qa, qb, qc, qw = np.zeros((count, dims, dims)), np.zeros((count, dims)), np.zeros(count), np.zeros(count)
    for k in range(3):
        np.add.at(qa, tris[:, k], a)
        np.add.at(qb, tris[:, k], b)
        np.add.at(qc, tris[:, k], c)
        np.add.at(qw, tris[:, k], area)
    faces = [tuple(int(v) for v in t) for t in tris]
    alive = [True] * len(faces)
    round_ = [set() for _ in range(count)]
    for f, t in enumerate(faces):
        for v in t:
            round_[v].add(f)
    # An edge with one face is where the mesh ends: it is held in place by a wall standing on it.
    sides = {}
    for f, t in enumerate(faces):
        for k in range(3):
            u, v = t[k], t[(k + 1) % 3]
            sides.setdefault((min(u, v), max(u, v)), []).append(f)
    for (u, v), at in sides.items():
        if len(at) != 1:
            continue
        t = faces[at[0]]
        n = np.cross(p[t[1], :3] - p[t[0], :3], p[t[2], :3] - p[t[0], :3])
        out = np.cross(p[v, :3] - p[u, :3], n)
        long = np.linalg.norm(out)
        if long < 1e-9:
            continue
        m = np.zeros(dims)
        m[:3] = out / long
        d = -float(m @ p[u])
        w = float(np.linalg.norm(p[v, :3] - p[u, :3])) ** 2
        for x in (u, v):
            qa[x] += np.outer(m, m) * w
            qb[x] += m * (d * w)
            qc[x] += d * d * w
    version = [0] * count
    hold = np.eye(dims) * 1e-4

    def best(u, v):
        """Where the edge `u`-`v` is best drawn together to, and how far that is from where the surface was."""
        am, bm, cm, w = qa[u] + qa[v], qb[u] + qb[v], qc[u] + qc[v], max(qw[u] + qw[v], 1e-6)
        middle = 0.5 * (p[u] + p[v])
        # (Where the surface leaves it free it stays by the edge's middle.)
        at = middle + np.linalg.solve(am + hold * w, -(bm + am @ middle))
        found = []
        for x in (at, middle, p[u], p[v]):
            found.append((max(float(x @ am @ x + 2.0 * (bm @ x) + cm), 0.0) / w, x))
        long = float(np.linalg.norm(p[u, :3] - p[v, :3]))
        if np.linalg.norm(at - middle) > 1.5 * long + 1e-6:
            found = found[1:]
        return min(found, key=lambda f: f[0])

    heap = []

    def push(u, v):
        e, x = best(u, v)
        if e <= tolerance * tolerance:
            heapq.heappush(heap, (e, u, v, version[u], version[v], tuple(x)))

    for u, v in sides:
        push(u, v)

    def near(v):
        return {x for f in round_[v] for x in faces[f] if x != v}

    def turned(v, other, x):
        """Whether a face about `v` that stays would turn over, or all but vanish, with `v` at `x`."""
        for f in round_[v]:
            t = faces[f]
            if other in t:
                continue
            q = [p[i, :3] for i in t]
            was = np.cross(q[1] - q[0], q[2] - q[0])
            q[t.index(v)] = x[:3]
            e = [q[1] - q[0], q[2] - q[1], q[0] - q[2]]
            now = np.cross(e[0], -e[2])
            now_long = np.linalg.norm(now)
            if float(was @ now) < 0.25 * np.linalg.norm(was) * now_long or now_long < 0.06 * max(float(s @ s) for s in e):
                return True
        return False

    while heap:
        _, u, v, hu, hv, x = heapq.heappop(heap)
        if version[u] != hu or version[v] != hv:
            continue
        shared = round_[u] & round_[v]
        if not shared or len(near(u) & near(v)) != len(shared):
            continue
        x = np.array(x)
        if turned(u, v, x) or turned(v, u, x):
            continue
        p[u] = x
        qa[u] += qa[v]
        qb[u] += qb[v]
        qc[u] += qc[v]
        qw[u] += qw[v]
        for f in shared:
            alive[f] = False
            for y in faces[f]:
                round_[y].discard(f)
        for f in list(round_[v]):
            faces[f] = tuple(u if y == v else y for y in faces[f])
            round_[u].add(f)
        round_[v].clear()
        version[v] += 1
        version[u] += 1
        for y in near(u):
            push(min(u, y), max(u, y))
    left = np.array([faces[f] for f in range(len(faces)) if alive[f]])
    used, slots = np.unique(left, return_inverse=True)
    return p[used, :3], slots.reshape(-1, 3)
