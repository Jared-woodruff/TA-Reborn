"""Models two of the ground's detail materials (original art for TA Reborn) piece by piece and photographs them from above.
The turf: a meadow's tussocks blade by blade, thick ones and thin, the matted old grass between them, clover in patches, a
bare place here and there. The litter under trees: fallen leaves of three kinds, curled and flat, twigs, needles and crumbs
over dark earth. Run by Blender:

    "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b --factory-startup -P tools/terrain/turf.py -- --out <folder>
        [--only grass,litter] [--samples 64]

It writes `grass.png` and `litter.png` as `detail.py` writes the others: L the height, A how much lighter or darker it makes
the painted colour (128 not at all), 512 x 512, tiling (what leans over an edge comes in at the other: every piece near one
is laid on both sides). Then `oxipng -o 3` them. The turf is made to be read at two sizes, as the shader lays it
(`material_detail`): blades up close, and four times as large from a playing height, tussocks.
"""
import argparse
import math
import os
import random
import struct
import sys
import zlib

import bpy
import numpy as np

SIZE = 36.0  # The tile's side, world units (`MATERIAL_TILE` in terrain.wgsl).
N = 512
TAU = 2.0 * math.pi


def value_noise(rng, cells):
    """Smooth periodic noise (0..1) over the tile, `cells` lattice points a side."""
    g = rng.random((cells, cells))

    def at(x, y):
        fx, fy = (x / SIZE * cells) % cells, (y / SIZE * cells) % cells
        ix, iy = int(fx), int(fy)
        tx, ty = fx - ix, fy - iy
        tx, ty = tx * tx * (3 - 2 * tx), ty * ty * (3 - 2 * ty)
        a = g[iy % cells, ix % cells] * (1 - tx) + g[iy % cells, (ix + 1) % cells] * tx
        b = g[(iy + 1) % cells, ix % cells] * (1 - tx) + g[(iy + 1) % cells, (ix + 1) % cells] * tx
        return a * (1 - ty) + b * ty

    return at


class Sward:
    """All the blades and leaves of the tile in one mesh, each vertex with its tone."""

    def __init__(self):
        self.verts, self.faces, self.tone = [], [], []

    def around(self, x, y, reach):
        """Where to plant what stands at (x, y) and reaches `reach`: there, and beyond each edge it comes over."""
        for ox in (-SIZE, 0.0, SIZE):
            for oy in (-SIZE, 0.0, SIZE):
                if -reach < x + ox < SIZE + reach and -reach < y + oy < SIZE + reach:
                    yield x + ox, y + oy

    def blade(self, x, y, foot, lean, heading, length, width, tone, tip):
        """A blade of grass: a strip narrowing to its tip, standing at first, then bending over the way it leans."""
        steps = 5
        dx, dy = math.cos(heading), math.sin(heading)
        px, py = -dy, dx
        line = []
        a, along, up = lean * 0.35, 0.0, foot
        for i in range(steps + 1):
            line.append((along, up, i / steps))
            a = min(lean * (0.35 + 1.15 * (i + 1) / steps), 1.75)
            along += math.sin(a) * length / steps
            up += math.cos(a) * length / steps
        for cx, cy in self.around(x, y, length + 0.5):
            base = len(self.verts)
            for along, up, t in line:
                w = width * (1.0 - t ** 1.6) * 0.5 + 0.004
                qx, qy = cx + dx * along, cy + dy * along
                self.verts += [(qx + px * w, qy + py * w, max(up, 0.0)), (qx - px * w, qy - py * w, max(up, 0.0) + width * 0.2)]
                k = tone * (0.72 + (tip - 0.72) * t)
                self.tone += [k, k]
            for i in range(steps):
                b = base + i * 2
                self.faces.append((b, b + 1, b + 3, b + 2))

    def leaf(self, x, y, up, r, heading, tilt, tone):
        """A clover's leaflet: a little round plate, tilted."""
        for cx, cy in self.around(x, y, r):
            base = len(self.verts)
            n = 7
            for i in range(n):
                a = TAU * i / n
                lx, ly = math.cos(a) * r, math.sin(a) * r * 0.86
                self.verts.append((cx + lx * math.cos(heading) - ly * math.sin(heading), cy + lx * math.sin(heading) + ly * math.cos(heading), up + lx * tilt))
                self.tone.append(tone)
            self.faces.append(tuple(range(base, base + n)))


def sow(seed):
    rng = random.Random(seed)
    npr = np.random.default_rng(seed)
    s = Sward()
    thick = value_noise(npr, 5)
    patch = value_noise(npr, 3)
    bare = value_noise(npr, 7)
    # The old grass, matted: short blades lying every way, thin where the ground is bare; and on the bare places grit.
    for _ in range(34000):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        if bare(x, y) < 0.24 and rng.random() < 0.75:
            continue
        s.blade(x, y, rng.uniform(0.0, 0.25), rng.uniform(0.8, 1.5), rng.uniform(0, TAU), rng.uniform(0.6, 1.5), rng.uniform(0.05, 0.10), rng.uniform(0.62, 1.0), 1.05)
    for _ in range(2600):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        if bare(x, y) < 0.3:
            s.leaf(x, y, rng.uniform(0.02, 0.10), rng.uniform(0.05, 0.16), rng.uniform(0, TAU), rng.uniform(-0.5, 0.5), rng.uniform(0.6, 1.25))
    # Tufts: blades springing from a hand's breadth of ground and falling the way the wind and their neighbours have
    # them lie, each tuft its own; great ones and small, thick and thin, run into each other. (Falling outwards all
    # round, each was a star, and a meadow of them a bed of palms seen from an aeroplane.)
    lie = value_noise(npr, 4)
    for want, r0, r1 in ((60, 1.3, 2.3), (260, 0.7, 1.3), (620, 0.35, 0.7)):
        for _ in range(want * 40):
            if want <= 0:
                break
            x, y, r = rng.uniform(0, SIZE), rng.uniform(0, SIZE), rng.uniform(r0, r1)
            if rng.random() > 0.3 + 0.7 * thick(x, y) or bare(x, y) < 0.2:
                continue
            want -= 1
            tone = rng.uniform(0.84, 1.14)
            blow = TAU * lie(x, y) + rng.gauss(0, 0.7)
            fan = rng.uniform(0.35, 0.95)
            squash, turn = rng.uniform(0.45, 1.0), rng.uniform(0, math.pi)
            for _ in range(int(34 * r * r + 22 * r)):
                gx, gy = rng.gauss(0, 0.36 * r), rng.gauss(0, 0.36 * r) * squash
                bx, by = gx * math.cos(turn) - gy * math.sin(turn), gx * math.sin(turn) + gy * math.cos(turn)
                out = math.atan2(by, bx)
                hx = math.cos(blow) + 0.55 * fan * math.cos(out) + rng.gauss(0, 0.5 * fan)
                hy = math.sin(blow) + 0.55 * fan * math.sin(out) + rng.gauss(0, 0.5 * fan)
                length = r * rng.uniform(0.55, 1.2)
                s.blade(x + bx, y + by, 0.10 + r * 0.14 * rng.random(), rng.uniform(0.35, 1.15), math.atan2(hy, hx), length, rng.uniform(0.06, 0.13), tone * rng.uniform(0.76, 1.18), rng.uniform(1.1, 1.45))
    # Clover, in patches where the tussocks leave it room.
    for _ in range(5200):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        if patch(x, y) < 0.62:
            continue
        up, tone = rng.uniform(0.35, 0.75), rng.uniform(0.9, 1.15)
        turn = rng.uniform(0, TAU)
        for i in range(3):
            a = turn + TAU * i / 3
            s.leaf(x + math.cos(a) * 0.13, y + math.sin(a) * 0.13, up, 0.13, a, rng.uniform(-0.4, 0.1), tone)
    # A few dry stalks over it all, pale.
    for _ in range(420):
        s.blade(rng.uniform(0, SIZE), rng.uniform(0, SIZE), 0.3, rng.uniform(0.7, 1.3), rng.uniform(0, TAU), rng.uniform(1.6, 3.0), 0.05, 1.45, 1.3)
    return s


def strew(seed):
    """What lies under trees: earth heaved a little by their roots, and over it what falls from them, most of it lately."""
    rng = random.Random(seed)
    npr = np.random.default_rng(seed)
    s = Sward()
    heave, thick = value_noise(npr, 4), value_noise(npr, 5)
    root = value_noise(npr, 9)

    def ground(x, y):
        return 0.9 * heave(x % SIZE, y % SIZE) + 0.35 * root(x % SIZE, y % SIZE)

    side = 128
    for j in range(-4, side + 5):
        for i in range(-4, side + 5):
            x, y = i * SIZE / side, j * SIZE / side
            s.verts.append((x, y, ground(x, y)))
            s.tone.append(0.34 + 0.16 * root((x * 1.7) % SIZE, (y * 1.7) % SIZE))
    w = side + 9
    s.faces += [(j * w + i, j * w + i + 1, (j + 1) * w + i + 1, (j + 1) * w + i) for j in range(w - 1) for i in range(w - 1)]

    def outline(kind, n=7):
        """Half a leaf's edge from its stalk to its tip: how far along it, and how far out."""
        for i in range(n + 1):
            t = i / n
            if kind == 0:
                yield t, 0.30 * math.sin(math.pi * t ** 0.8)
            elif kind == 1:
                yield t, 0.30 * math.sin(math.pi * t ** 0.9) * (0.72 + 0.34 * math.cos(t * 5 * math.pi))
            else:
                yield t, 0.14 * math.sin(math.pi * t ** 0.7)

    def leaf(x, y, up, length, kind, heading, pitch, roll, curl, fold, tone):
        """A fallen leaf: two halves folded along the middle, its ends curled up."""
        ch, sh, cr, sr = math.cos(heading), math.sin(heading), math.cos(roll), math.sin(roll)
        for cx, cy in s.around(x, y, length):
            base, rows = len(s.verts), 0
            for t, out in outline(kind):
                for side_of in (-1.0, 0.0, 1.0):
                    a, b = (t - 0.5) * length, side_of * out * length
                    z = curl * length * (2 * t - 1) ** 2 * 0.5 + fold * abs(b) + a * math.sin(pitch)
                    b, z = b * cr - z * sr, b * sr + z * cr
                    s.verts.append((cx + a * ch - b * sh, cy + a * sh + b * ch, max(up + z, 0.0)))
                    s.tone.append(tone * (1.18 if side_of == 0.0 else 1.0))
                rows += 1
            for r in range(rows - 1):
                k = base + 3 * r
                s.faces += [(k, k + 1, k + 4, k + 3), (k + 1, k + 2, k + 5, k + 4)]

    def twig(x, y, up, length, width, heading, bend, tone):
        """A twig: a strip with a ridge along it, crooked."""
        for cx, cy in s.around(x, y, length):
            base, px, py, a = len(s.verts), cx, cy, heading
            steps = 5
            for i in range(steps + 1):
                w = width * (1.0 - 0.6 * i / steps)
                nx, ny = -math.sin(a), math.cos(a)
                z = up + 0.25 * width * math.sin(i * 1.9)
                s.verts += [(px + nx * w, py + ny * w, max(z, 0.0)), (px, py, max(z, 0.0) + w * 1.1), (px - nx * w, py - ny * w, max(z, 0.0))]
                s.tone += [tone * 0.8, tone * 1.15, tone * 0.8]
                px, py = px + math.cos(a) * length / steps, py + math.sin(a) * length / steps
                a += bend * (1 if i % 2 else -0.6)
            for i in range(steps):
                k = base + 3 * i
                s.faces += [(k, k + 1, k + 4, k + 3), (k + 1, k + 2, k + 5, k + 4)]

    # Needles and crumbs right on the earth; then leaves, the old ones dark and flat, the last ones pale and curled.
    for _ in range(9000):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        s.blade(x, y, ground(x, y) + 0.02, 1.5, rng.uniform(0, TAU), rng.uniform(0.25, 0.8), rng.uniform(0.03, 0.06), rng.uniform(0.4, 1.1), 1.0)
    count = 7600
    for i in range(count):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        late = i / count
        if rng.random() > 0.45 + 0.75 * thick(x, y):
            continue
        tone = rng.choice((0.45, 0.6, 0.75, 0.95)) * rng.uniform(0.8, 1.2) + 0.55 * late * rng.random()
        leaf(x, y, ground(x, y) + 0.05 + 0.16 * late, rng.uniform(0.55, 1.25), rng.choice((0, 0, 1, 1, 2)), rng.uniform(0, TAU),
             rng.gauss(0, 0.16), rng.gauss(0, 0.22), rng.uniform(-0.05, 0.5) * late, rng.uniform(-0.2, 0.45), tone)
    for _ in range(210):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        twig(x, y, ground(x, y) + 0.24, rng.uniform(1.2, 4.6), rng.uniform(0.05, 0.13), rng.uniform(0, TAU), rng.uniform(-0.3, 0.3), rng.uniform(0.65, 1.2))
    return s


def material():
    """What every blade is made of: matt, a little light coming through, as light as its tone."""
    m = bpy.data.materials.new("turf")
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    tone = nt.nodes.new("ShaderNodeAttribute")
    tone.attribute_name = "tone"
    scale = nt.nodes.new("ShaderNodeMath")
    scale.operation = "MULTIPLY"
    scale.inputs[1].default_value = 0.42
    nt.links.new(tone.outputs["Fac"], scale.inputs[0])
    diffuse = nt.nodes.new("ShaderNodeBsdfDiffuse")
    through = nt.nodes.new("ShaderNodeBsdfTranslucent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    mix.inputs[0].default_value = 0.28
    nt.links.new(scale.outputs[0], diffuse.inputs["Color"])
    nt.links.new(scale.outputs[0], through.inputs["Color"])
    nt.links.new(diffuse.outputs[0], mix.inputs[1])
    nt.links.new(through.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])
    return m


def photograph(s, folder, name, samples):
    """The sward from straight above under an even sky and a soft high sun: its light, and its heights."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    mesh = bpy.data.meshes.new("sward")
    mesh.from_pydata(s.verts, [], s.faces)
    layer = mesh.attributes.new("tone", "FLOAT", "POINT")
    layer.data.foreach_set("value", np.asarray(s.tone, dtype=np.float32))
    mat = material()
    mesh.materials.append(mat)
    ob = bpy.data.objects.new("sward", mesh)
    scene.collection.objects.link(ob)
    ground = bpy.data.meshes.new("earth")
    e = SIZE * 2
    ground.from_pydata([(-e, -e, 0), (e + SIZE, -e, 0), (e + SIZE, e + SIZE, 0), (-e, e + SIZE, 0)], [], [(0, 1, 2, 3)])
    layer = ground.attributes.new("tone", "FLOAT", "POINT")
    layer.data.foreach_set("value", np.full(4, 0.32, dtype=np.float32))
    ground.materials.append(mat)
    scene.collection.objects.link(bpy.data.objects.new("earth", ground))
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (1, 1, 1, 1)
    bg.inputs["Strength"].default_value = 0.75
    scene.world = world
    cam = bpy.data.cameras.new("above")
    cam.type = "ORTHO"
    cam.ortho_scale = SIZE
    cam.clip_end = 100
    co = bpy.data.objects.new("above", cam)
    co.location = (SIZE / 2, SIZE / 2, 50)
    scene.collection.objects.link(co)
    scene.camera = co
    scene.render.engine = "CYCLES"
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = d.type != "CPU"
        scene.cycles.device = "GPU"
    except Exception as e:  # noqa: BLE001 (a computer without such a card: its processor does it)
        print("on the processor:", e)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 4
    scene.render.resolution_x = scene.render.resolution_y = N * 2
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth = "32"
    light = os.path.join(folder, f"{name}_light.exr")
    scene.render.filepath = light
    bpy.ops.render.render(write_still=True)
    # (The heights: the same meshes shining as bright as they stand high.)
    nt = mat.node_tree
    out = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL")
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    glow = nt.nodes.new("ShaderNodeEmission")
    nt.links.new(geo.outputs["Position"], sep.inputs[0])
    nt.links.new(sep.outputs["Z"], glow.inputs["Color"])
    nt.links.new(glow.outputs[0], out.inputs["Surface"])
    bg.inputs["Strength"].default_value = 0.0
    scene.cycles.samples = 16
    scene.cycles.max_bounces = 0
    high = os.path.join(folder, f"{name}_height.exr")
    scene.render.filepath = high
    bpy.ops.render.render(write_still=True)
    return load(light), load(high)


def load(path):
    """An EXR's red channel, its top row first, halved to N texels."""
    img = bpy.data.images.load(path)
    img.colorspace_settings.name = "Non-Color"
    w, h = img.size
    px = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(px)
    a = px.reshape(h, w, 4)[::-1, :, 0].astype(np.float64)
    return a.reshape(N, h // N, N, w // N).mean(axis=(1, 3))


def write_png(path, la):
    """Eight bits of L and of A a texel. (Blender's Python has no Pillow, and its own images are kept multiplied by their alpha.)"""
    h, w, _ = la.shape
    rows = b"".join(b"\0" + la[y].tobytes() for y in range(h))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 4, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


# Each material: how it is laid, from which seed, and how much of its light and shade is kept.
KINDS = {"grass": (sow, 31, 0.62), "litter": (strew, 57, 0.5)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--only", default=",".join(KINDS))
    ap.add_argument("--samples", type=int, default=64)
    args = ap.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    args.out = os.path.abspath(args.out)  # (Blender has a place of its own that a relative path begins at.)
    os.makedirs(args.out, exist_ok=True)
    for name in args.only.split(","):
        lay, seed, contrast = KINDS[name]
        s = lay(seed)
        light, high = photograph(s, args.out, name, args.samples)
        # The height over its range; the light as so much lighter or darker than the middle of it (its darkest gaps
        # held: the painted colour is what the ground is seen as, on the whole).
        lo, hi = np.percentile(high, 0.5), np.percentile(high, 99.8)
        height = np.clip((high - lo) / (hi - lo), 0, 1)
        shade = np.log2(np.maximum(light, 1e-4) / np.median(light))
        # (What of it is wider than a third of the tile goes: it would only show the tiling.)
        f = np.hypot(np.fft.fftfreq(N)[:, None] * N, np.fft.rfftfreq(N)[None, :] * N)
        shade = np.fft.irfft2(np.fft.rfft2(shade) * np.clip((f - 1.5) / 3.0, 0.0, 1.0), s=(N, N))
        shade = np.clip(shade * contrast, -1, 1)
        shade -= shade.mean() * 0.6
        write_png(os.path.join(args.out, f"{name}.png"), np.dstack([np.round(height * 255), np.round(np.clip(shade * 0.5 + 0.5, 0, 1) * 255)]).astype(np.uint8))
        for part in ("light", "height"):
            os.remove(os.path.join(args.out, f"{name}_{part}.exr"))
        print(f"{name}: {len(s.faces)} faces, height {height.mean():.2f}, brightness {shade.mean():+.2f}±{shade.std():.2f}")


if __name__ == "__main__":
    main()
