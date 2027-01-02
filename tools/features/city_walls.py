"""Where the walls of the city's buildings are, for the shots that meet them (crates/ta_sim/src/walls.bin): each
building's footprint in columns 8 units square, every column's 8-unit steps up that are solid, one bit each, the lowest
first. Taken from the models themselves (city.glb), so that a shot goes off on the wall one sees.

    python tools/features/city_walls.py [--model <city.glb>] [--out <walls.bin>] [--preview <folder>]

city.py runs it after making the models. Plain Python with numpy (Pillow for --preview: each building's solid steps as
a shot from the south and from the east meets them).

A step is solid where what stands in it hides a third of it from some side, or where nothing leads to it from outside (a
building's inside, so that no shot slips in between two samples of a wall): a wall, a floor, a heap; a bare girder thinner
than that lets shots by. What of a building hangs over its footprint, where units stand, does not count."""
import argparse
import json
import os
import struct
import zlib
from concurrent.futures import ProcessPoolExecutor

import numpy as np

STEP, UP = 8.0, 64
# TA's footprints, in its cells of 16 units: east, south.
FOOT = {1: (11, 10), 2: (9, 11), 3: (9, 10), 4: (12, 8), 5: (9, 7), 6: (12, 6), 7: (12, 10), 8: (6, 4), 9: (5, 5), 10: (7, 11), 11: (5, 8), 12: (5, 5), 13: (4, 4), 14: (5, 5), 15: (3, 3)}
HIDES = 0.34
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates")
MODEL, WALLS = os.path.join(HERE, "ta_render", "features", "city", "city.glb"), os.path.join(HERE, "ta_sim", "src", "walls.bin")
FINE = 8  # (Across and up a step, as its sides are looked at.)


def models(path):
    """Each model's triangles at its finest (world units), by its name."""
    b = open(path, "rb").read()
    n = struct.unpack_from("<I", b, 12)[0]
    doc, data = json.loads(b[20:20 + n]), b[28 + n:]

    def read(i, kind, width):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        size = width * np.dtype(kind).itemsize
        stride = v.get("byteStride") or size
        raw = np.frombuffer(data, np.uint8, a["count"] * stride, v["byteOffset"] + a.get("byteOffset", 0)).reshape(a["count"], stride)[:, :size]
        return np.frombuffer(raw.tobytes(), kind).reshape(a["count"], width)

    out = {}
    for node in doc["nodes"]:
        name, lod = node["name"].split(".lod")
        if lod != "0":
            continue
        tris = []
        for p in doc["meshes"][node["mesh"]]["primitives"]:
            pos = read(p["attributes"]["POSITION"], np.int16, 3) * node["scale"][0]
            kind = {5123: np.uint16, 5125: np.uint32}[doc["accessors"][p["indices"]]["componentType"]]
            tris.append(pos[read(p["indices"], kind, 1).reshape(-1, 3)])
        out[name] = np.concatenate(tris)
    return out


def spread(tris, apart):
    """Points all over the triangles, no further than about `apart` from one another."""
    points = []
    edge = np.sqrt(((tris - np.roll(tris, 1, axis=1)) ** 2).sum(axis=2)).max(axis=1)
    rows = np.maximum(np.ceil(edge / apart).astype(int), 1)
    for n in np.unique(rows):
        t = tris[rows == n]
        i, j = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
        low = i + j < n
        u, v = [(i[low] + 1 / 3) / n], [(j[low] + 1 / 3) / n]
        high = i + j < n - 1
        u.append((i[high] + 2 / 3) / n)
        v.append((j[high] + 2 / 3) / n)
        u, v = np.concatenate(u), np.concatenate(v)
        points.append((t[:, None, 0] * (1 - u - v)[None, :, None] + t[:, None, 1] * u[None, :, None] + t[:, None, 2] * v[None, :, None]).reshape(-1, 3))
    return np.concatenate(points)


def solid(tris, cells):
    """Its solid steps: [east, south, up]."""
    nx, nz = cells[0] * 2, cells[1] * 2
    size = np.array([nx, UP, nz])
    p = spread(tris, 0.8) / STEP + np.array([nx / 2, 0.0, nz / 2])
    at = np.floor(p).astype(int)
    here = ((at >= 0) & (at < size)).all(axis=1)
    p, at = p[here], at[here]
    fine = np.minimum(((p - at) * FINE).astype(int), FINE - 1)
    box = (at[:, 0] * nz + at[:, 2]) * UP + at[:, 1]
    hides = np.zeros(nx * nz * UP)
    for a, b in ((1, 2), (0, 2), (0, 1)):  # (From the east, from above, from the south.)
        seen = np.unique(((box * FINE) + fine[:, a]) * FINE + fine[:, b])
        hides = np.maximum(hides, np.bincount(seen // FINE**2, minlength=len(hides)) / FINE**2)
    walls = (hides >= HIDES).reshape(nx, nz, UP)
    # What nothing leads to from outside (from the sides, or from above; the ground is closed).
    open_ = np.zeros((nx + 2, nz + 2, UP + 1), bool)
    free = np.ones_like(open_)
    free[1:-1, 1:-1, :-1] = ~walls
    open_[0], open_[-1], open_[:, 0], open_[:, -1], open_[:, :, -1] = True, True, True, True, True
    while True:
        more = open_.copy()
        more[1:] |= open_[:-1]
        more[:-1] |= open_[1:]
        more[:, 1:] |= open_[:, :-1]
        more[:, :-1] |= open_[:, 1:]
        more[:, :, 1:] |= open_[:, :, :-1]
        more[:, :, :-1] |= open_[:, :, 1:]
        more &= free
        more |= open_
        if (more == open_).all():
            break
        open_ = more
    return ~open_[1:-1, 1:-1, :-1]


def ta_name(name):
    return name.replace("city_", "building")


def of_one(job):
    name, tris = job
    cells = FOOT[int(name[5:7])]
    return name, cells, solid(tris, cells)


def write(model, out, preview=None):
    """The walls of the buildings in `model`, into `out` (which begins with the model's checksum, for the test that
    they are its)."""
    made = sorted(models(model).items())
    with open(model, "rb") as f:
        data = bytearray(struct.pack("<IH", zlib.adler32(f.read()), len(made)))
    with ProcessPoolExecutor() as pool:
        walls = list(pool.map(of_one, made))
    for name, cells, s in walls:
        bits = (s.astype(np.uint64) << np.arange(UP, dtype=np.uint64)).sum(axis=2, dtype=np.uint64)
        tall = int(np.nonzero(s.any(axis=(0, 1)))[0].max()) + 1
        data += struct.pack("<12sBBBB", ta_name(name).encode(), cells[0], cells[1], tall, 0)
        # (As many bytes a column as its height takes.)
        wide = (tall + 7) // 8
        for column in bits.T.reshape(-1):  # (Row after row from the north, each from the west.)
            data += int(column).to_bytes(8, "little")[:wide]
        print(f"{ta_name(name)}: {tall * STEP:.0f} tall, {100 * s[:, :, :tall].mean():.0f}% of its block solid", flush=True)
        if preview:
            from PIL import Image
            south, east = s.any(axis=1).T[::-1], s.any(axis=0).T[::-1]
            Image.fromarray((np.concatenate([south, np.zeros((UP, 2), bool), east], axis=1) * 255).astype(np.uint8)).resize(((south.shape[1] + 2 + east.shape[1]) * 6, UP * 6), 0).save(os.path.join(preview, ta_name(name) + ".png"))
    with open(out, "wb") as f:
        f.write(data)
    print(f"{out}: {len(made)} buildings, {len(data) / 1000:.0f} kB")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default=MODEL)
    ap.add_argument("--out", default=WALLS)
    ap.add_argument("--preview")
    a = ap.parse_args()
    if a.preview:
        os.makedirs(a.preview, exist_ok=True)
    write(a.model, a.out, a.preview)
