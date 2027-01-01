"""The leaves of TA Reborn's trees and bushes: sprays modelled leaf by leaf and photographed from the front (original art).

  "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b --factory-startup -P tools/features/leaves.py -- \
      --out crates/ta_render/features [--only clump,broadleaf] [--samples 96] [--sheet scratch/leaves.png]

then `oxipng -o 3` them. Each picture is 512 x 512 with alpha, one of `foliage.rs`'s cut-out layers:

  clump      a mound of foliage, some fifteen hundred small leaves in tufts: laid like shingles on a crown, seen from above
  broadleaf  a spray on forking twigs: the ragged rim of a crown, against the sky
  jungle     strands of narrow leaves hanging from a twig along the top edge
  smallleaf  a bush's: many small leaves on fine twigs
  tropical   a rosette of long leaves from the middle of the bottom edge

They are lit by a white sky and a little from their top edge, so a spray is lighter at its tips and dark between its leaves; the
game divides a picture by its mean and gives it the colour of the painting it stands in for (foliage.wgsl), so what counts here is
light against dark and one green against another, not the green itself. The same leaves come out at every run (seeded).
"""
import argparse
import pathlib
import sys

import bpy
import numpy as np

SIZE = 512
TAU = 2.0 * np.pi


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def srgb(c):
    c = np.asarray(c, float) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


class Mesh:
    """Faces with a colour each, gathered to be one object."""

    def __init__(self):
        self.verts, self.quads, self.cols, self.count = [], [], [], 0

    def add(self, verts, quads, col):
        self.verts.append(np.asarray(verts, float))
        self.quads.append(np.asarray(quads, int) + self.count)
        self.cols.append(np.repeat(np.asarray(col, float)[None], len(quads), axis=0))
        self.count += len(verts)

    def object(self, name):
        verts, quads, cols = np.concatenate(self.verts), np.concatenate(self.quads), np.concatenate(self.cols)
        me = bpy.data.meshes.new(name)
        me.from_pydata(verts.tolist(), [], quads.tolist())
        layer = me.attributes.new("col", "FLOAT_COLOR", "FACE")
        layer.data.foreach_set("color", np.concatenate([cols, np.ones((len(cols), 1))], axis=1).ravel())
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


# The picture is the square 0..1 (x to the right, y up); z is towards the eye.

def leaf(mesh, base, along, face, length, width, col, rng, shape=0.8, curl=0.35, fold=0.35, steps=5):
    """A leaf from `base` pointing `along`, its upper side towards `face`: folded along its rib, its tip curling down."""
    d = unit(along)
    n = unit(np.asarray(face, float) - d * np.dot(face, d))
    s = np.cross(d, n)
    t = np.linspace(0.0, 1.0, steps + 1)
    # (The curl: the leaf bends away from its upper side towards the tip.)
    ang = curl * t * rng.uniform(0.6, 1.4)
    step = length / steps
    rib = [np.asarray(base, float)]
    for a in ang[1:]:
        rib.append(rib[-1] + (d * np.cos(a) - n * np.sin(a)) * step)
    rib = np.array(rib)
    half = width * 0.5 * np.sin(np.pi * np.clip(t, 0.0, 1.0) ** shape) ** 0.85
    half[0] = width * 0.03
    half[-1] = 0.0
    up = np.array([n * np.cos(a) + d * np.sin(a) for a in ang])
    lift = np.sin(fold) * half
    out = np.cos(fold) * half
    left = rib - s * out[:, None] + up * lift[:, None]
    right = rib + s * out[:, None] + up * lift[:, None]
    verts = np.concatenate([left, rib, right])
    k = steps + 1
    quads = []
    for i in range(steps):
        quads.append((i, k + i, k + i + 1, i + 1))
        quads.append((k + i, 2 * k + i, 2 * k + i + 1, k + i + 1))
    mesh.add(verts, quads, col)


def twig(mesh, pts, r0, r1, col, sides=5):
    """A round twig along `pts`."""
    pts = np.asarray(pts, float)
    n = len(pts)
    radii = np.linspace(r0, r1, n)
    verts, quads = [], []
    for i in range(n):
        d = unit(pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)])
        a = unit(np.cross(d, [0.0, 0.31, 0.95]))
        b = np.cross(d, a)
        for k in range(sides):
            w = k / sides * TAU
            verts.append(pts[i] + (a * np.cos(w) + b * np.sin(w)) * radii[i])
    for i in range(n - 1):
        for k in range(sides):
            quads.append((i * sides + k, i * sides + (k + 1) % sides, (i + 1) * sides + (k + 1) % sides, (i + 1) * sides + k))
    mesh.add(verts, quads, col)


def bezier(a, b, c, n):
    t = np.linspace(0.0, 1.0, n)[:, None]
    return (1 - t) ** 2 * np.asarray(a, float) + 2 * (1 - t) * t * np.asarray(b, float) + t * t * np.asarray(c, float)


WOOD = srgb((86, 68, 52))
GREEN = srgb((92, 132, 58))


def tone(rng, green, young=0.0, light=0.22, warm=0.10):
    """A leaf's own green: lighter or darker, yellower or bluer; `young` (0..1), the fresh yellow-green of a shoot's end."""
    c = np.asarray(green, float) * rng.uniform(1.0 - light, 1.0 + light)
    w = rng.normal(0.0, warm)
    c = c * np.array([1.0 + w, 1.0 + w * 0.25, 1.0 - w])
    fresh = c * np.array([1.55, 1.28, 0.95])
    return np.clip(c * (1.0 - young) + fresh * young, 0.002, 1.0)


def clump(rng):
    """A mound of foliage from above: tufts of small leaves, each a little dome, over a darker inside. Its outline runs out in
    arms and bays: laid over a crown by the dozen, round ones would read as plates."""
    m = Mesh()
    # How far it reaches each way: five or six uneven arms.
    waves = [(k, rng.uniform(0, TAU), w) for k, w in ((2, 0.07), (3, 0.12), (5, 0.17), (8, 0.09))]
    reach = lambda a: 0.325 * (1.0 + sum(w * np.cos(k * a + p) for k, p, w in waves))
    tufts = []
    # The tufts, spread over it (each new one the farthest from the others of a few tries), the middle ones the highest.
    while len(tufts) < 40:
        best, room = None, -1.0
        for _ in range(10):
            a, r = rng.uniform(0, TAU), np.sqrt(rng.random())
            p = np.array([0.5 + np.cos(a) * r * reach(a), 0.5 + np.sin(a) * r * reach(a)])
            near = min((np.hypot(*(p - q[0])) for q in tufts), default=1.0)
            if near > room:
                best, room = (p, r, a), near
        p, r, a = best
        z = 0.22 * np.sqrt(max(1.0 - (r * 0.95) ** 2, 0.0)) + rng.uniform(-0.05, 0.06)
        tufts.append((p, z, rng.uniform(0.060, 0.098) * (1.0 - 0.25 * r * r), rng.uniform(-0.20, 0.16), rng.normal(0.0, 0.06)))
    # And a few sprigs sticking out past them.
    for _ in range(11):
        a = rng.uniform(0, TAU)
        d = np.array([np.cos(a), np.sin(a)])
        root = np.array([0.5, 0.5]) + d * reach(a) * 0.80
        tip = root + (d + rng.normal(0, 0.35, 2)) * rng.uniform(0.10, 0.17)
        tip = np.clip(tip, 0.05, 0.95)
        pts = bezier((*root, 0.02), (*((root + tip) / 2), 0.05), (*tip, 0.0), 8)
        twig(m, pts, 0.0028, 0.0012, WOOD, 4)
        for i in range(1, 8):
            along = unit(pts[i] - pts[i - 1])
            for side in (-1.0, 1.0):
                w = side * rng.uniform(0.5, 1.1)
                c, s = np.cos(w), np.sin(w)
                o = unit(np.array([along[0] * c - along[1] * s, along[0] * s + along[1] * c, rng.uniform(-0.3, 0.3)]))
                size = rng.uniform(0.034, 0.050)
                leaf(m, pts[i], o, unit(np.array([0, 0.1, 1.0]) + rng.normal(0, 0.35, 3)), size, size * rng.uniform(0.44, 0.58), tone(rng, GREEN, 0.4 * rng.random()), rng)
    for p, z, size, bright, warm in tufts:
        green = GREEN * (1.0 + bright) * np.array([1.0 + warm, 1.0, 1.0 - warm])
        for _ in range(58):
            # On the tuft's dome, pointing away from its middle, facing up and out.
            o = unit(rng.normal(0, 1, 3) * np.array([1.0, 1.0, 0.8]) + np.array([0.0, 0.08, 0.75]))
            if o[2] < -0.05:
                continue
            at = np.array([p[0], p[1], z]) + o * np.array([size, size, size * 0.8]) * rng.uniform(0.62, 1.0)
            out = unit(np.array([o[0], o[1], 0.0]) + rng.normal(0, 0.45, 3) * np.array([1.0, 1.0, 0.5]))
            face = unit(o + rng.normal(0, 0.30, 3))
            length = rng.uniform(0.032, 0.050)
            young = 0.6 * max(o[2], 0.0) ** 2 * rng.random()
            leaf(m, at - out * length * 0.35, out, face, length, length * rng.uniform(0.44, 0.58), tone(rng, green, young), rng)
        # Its inside, dark: what is seen between its leaves.
        for _ in range(12):
            at = np.array([p[0], p[1], z - size * 0.6]) + rng.normal(0, 1, 3) * np.array([size, size, size * 0.2]) * 0.42
            a = rng.uniform(0, TAU)
            leaf(m, at, (np.cos(a), np.sin(a), 0.0), (0, 0, 1), 0.060, 0.036, GREEN * 0.32, rng)
    return m


def broadleaf(rng):
    """A spray: a branch forking into twigs, leaves in two ranks along each, thicker towards the ends."""
    m = Mesh()
    main = bezier((0.5, 0.0, -0.05), (0.47, 0.40, 0.03), (0.52, 0.80, -0.02), 12)
    twig(m, main, 0.0085, 0.003, WOOD)
    shoots = [(main[4:], 1.0)]
    for k in range(12):
        t = 0.16 + 0.066 * k
        at = main[min(int(t * 11), 11)]
        side = 1.0 if k % 2 else -1.0
        reach = 0.40 * np.sin(np.pi * (0.22 + 0.62 * t)) * rng.uniform(0.85, 1.1)
        rise = rng.uniform(0.10, 0.24)
        end = at + np.array([side * reach, rise, rng.uniform(-0.13, 0.13)])
        limb = bezier(at, (at + end) / 2 + np.array([0.0, -0.03, 0.03]), end, 9)
        twig(m, limb, 0.0048, 0.0018, WOOD)
        shoots.append((limb[2:], 1.0))
        for j in (3, 5, 7):
            d = unit(limb[j] - limb[j - 1])
            turn = rng.choice([-1.0, 1.0]) * rng.uniform(0.6, 1.0)
            c, s = np.cos(turn), np.sin(turn)
            o = np.array([d[0] * c - d[1] * s, d[0] * s + d[1] * c, rng.uniform(-0.6, 0.6)])
            end2 = limb[j] + unit(o) * rng.uniform(0.09, 0.15)
            sub = bezier(limb[j], (limb[j] + end2) / 2 + np.array([0, 0.01, 0.01]), end2, 6)
            twig(m, sub, 0.0024, 0.0012, WOOD, 4)
            shoots.append((sub[1:], 1.0))
    for pts, _ in shoots:
        n = len(pts)
        for i in range(n):
            d = unit(pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)])
            for side in (-1.0, 1.0):
                for _ in range(2):
                    turn = side * rng.uniform(0.45, 1.25)
                    c, s = np.cos(turn), np.sin(turn)
                    o = unit(np.array([d[0] * c - d[1] * s, d[0] * s + d[1] * c, d[2] + rng.uniform(-0.55, 0.45)]))
                    length = rng.uniform(0.052, 0.078)
                    face = unit(np.array([0.0, 0.35, 1.0]) + rng.normal(0, 0.40, 3))
                    tip = pts[i] + o * length
                    if not (0.015 < tip[0] < 0.985 and 0.015 < tip[1] < 0.985):
                        continue
                    young = 0.6 * (i / max(n - 1, 1)) ** 2 * rng.random()
                    leaf(m, pts[i] + rng.normal(0, 0.006, 3), o, face, length, length * rng.uniform(0.44, 0.56), tone(rng, GREEN, young), rng)
    return m


def jungle(rng):
    """Strands hanging from a twig along the picture's top edge, narrow leaves in pairs down each, thinner towards their ends."""
    m = Mesh()
    top = bezier((0.05, 0.955, 0.0), (0.5, 0.985, 0.02), (0.95, 0.95, 0.0), 12)
    twig(m, top, 0.0055, 0.0055, WOOD)
    for k in range(27):
        x = 0.06 + 0.0338 * k + rng.uniform(-0.012, 0.012)
        z = rng.uniform(-0.12, 0.12)
        start = np.array([x, 0.965 - rng.uniform(0.0, 0.02), z * 0.3])
        length = rng.uniform(0.42, 0.93) * (1.0 - 0.18 * abs(x - 0.5))
        sway = rng.uniform(-0.05, 0.05)
        strand = bezier(start, start + np.array([sway, -length * 0.5, z * 0.5]), start + np.array([sway * 0.4, -length, z]), 26)
        twig(m, strand, 0.0019, 0.0009, WOOD * 0.9, 4)
        green = GREEN * rng.uniform(0.82, 1.15)
        for i in range(1, len(strand)):
            t = i / (len(strand) - 1)
            for side in (-1.0, 1.0):
                if rng.random() < 0.10 + 0.25 * t * t:
                    continue
                o = unit(np.array([side * rng.uniform(0.35, 0.85), -1.0, rng.uniform(-0.5, 0.6)]))
                size = rng.uniform(0.042, 0.062) * (1.0 - 0.35 * t)
                face = unit(np.array([side * 0.35, 0.45, 1.0]) + rng.normal(0, 0.3, 3))
                leaf(m, strand[i], o, face, size, size * rng.uniform(0.25, 0.34), tone(rng, green, 0.5 * t * rng.random()), rng, shape=0.65, curl=0.6, steps=4)
    return m


def smallleaf(rng):
    """A bush's spray: fine twigs fanning from the bottom edge, small round leaves thick on them."""
    m = Mesh()
    for k in range(23):
        a = (k - 11) * 0.118 + rng.uniform(-0.06, 0.06)
        reach = rng.uniform(0.62, 0.90) * (1.0 - 0.10 * abs(a))
        z = rng.uniform(-0.16, 0.16)
        end = np.array([0.5 + np.sin(a) * reach * 0.54, 0.02 + np.cos(a) * reach, z])
        pts = bezier((0.5 + np.sin(a) * 0.05, 0.0, 0.0), (0.5 + np.sin(a) * 0.16, 0.42 * reach, z * 0.6), end, 15)
        twig(m, pts, 0.0036, 0.0012, WOOD, 4)
        for i in range(3, len(pts)):
            d = unit(pts[i] - pts[i - 1])
            for _ in range(8):
                w = rng.uniform(0, TAU)
                o = unit(d * 0.5 + np.array([np.cos(w), np.sin(w), rng.uniform(-0.4, 0.9)]))
                size = rng.uniform(0.030, 0.045)
                at = pts[i] + rng.normal(0, 0.016, 3)
                tip = at + o * size
                if not (0.012 < tip[0] < 0.988 and 0.0 < tip[1] < 0.988):
                    continue
                leaf(m, at, o, unit(np.array([0.0, 0.4, 1.0]) + rng.normal(0, 0.45, 3)), size, size * rng.uniform(0.52, 0.68), tone(rng, GREEN, 0.5 * (i / 14.0) ** 2 * rng.random()), rng, shape=0.9, steps=4)
    return m


def tropical(rng):
    """A rosette of long leaves arching out of the bottom edge's middle, ribbed, split and frayed towards their tips."""
    m = Mesh()
    base = np.array([0.5, 0.03, 0.0])
    order = np.linspace(-1.32, 1.32, 11)
    order = order[np.argsort(-np.abs(order))]
    for j, a0 in enumerate(order):
        a = a0 + rng.uniform(-0.06, 0.06)
        length = rng.uniform(0.70, 0.92) * (1.0 - 0.17 * abs(a))
        z = 0.02 * j
        d = np.array([np.sin(a), np.cos(a), 0.0])
        side = np.array([np.cos(a), -np.sin(a), 0.0])
        rib = bezier(base, base + d * length * 0.55 + np.array([0, 0, 0.12 + z]), base + d * length + np.array([0, -0.02, -0.06 + z]), 40)
        twig(m, rib, 0.0065, 0.0016, srgb((126, 132, 70)), 5)
        green = GREEN * rng.uniform(0.80, 1.12)
        # The blade: leaflets close along the rib on both sides, touching near the rib, their tips apart.
        for i in range(6, len(rib)):
            t = i / (len(rib) - 1)
            half = length * 0.145 * np.sin(np.pi * (0.10 + 0.86 * t)) ** 0.8
            for s in (-1.0, 1.0):
                o = unit(side * s + d * (0.55 + 0.75 * t) + np.array([0, 0, -0.10]))
                size = half * rng.uniform(0.92, 1.08) + 0.012
                leaf(m, rib[i], o, unit(np.array([0, 0, 1.0]) + side * s * 0.25), size, length / 40.0 * 2.1, tone(rng, green, 0.15 * rng.random(), light=0.10, warm=0.04), rng, shape=0.7, curl=0.5, fold=0.25, steps=4)
    return m


KINDS = {"clump": (clump, 707), "broadleaf": (broadleaf, 101), "jungle": (jungle, 303), "smallleaf": (smallleaf, 505), "tropical": (tropical, 404)}


def material():
    mat = bpy.data.materials.new("leaf")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    col = nt.nodes.new("ShaderNodeAttribute")
    col.attribute_name = "col"
    diffuse = nt.nodes.new("ShaderNodeBsdfDiffuse")
    through = nt.nodes.new("ShaderNodeBsdfTranslucent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    mix.inputs[0].default_value = 0.22
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    nt.links.new(col.outputs["Color"], diffuse.inputs["Color"])
    nt.links.new(col.outputs["Color"], through.inputs["Color"])
    nt.links.new(diffuse.outputs[0], mix.inputs[1])
    nt.links.new(through.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])
    return mat


def stage(samples):
    """The camera straight on, a white sky, a soft light from the picture's top."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        for kind in ("OPTIX", "CUDA", "HIP", "METAL"):
            try:
                prefs.compute_device_type = kind
            except TypeError:
                continue
            prefs.get_devices()
            if any(d.type == kind for d in prefs.devices):
                for d in prefs.devices:
                    d.use = d.type == kind
                sc.cycles.device = "GPU"
                break
    except KeyError:
        pass
    sc.cycles.samples = samples
    sc.cycles.use_denoising = False
    sc.cycles.seed = 0
    sc.cycles.max_bounces = 4
    sc.render.film_transparent = True
    sc.render.resolution_x = sc.render.resolution_y = SIZE * 2
    sc.render.image_settings.file_format = "OPEN_EXR"
    sc.render.image_settings.color_mode = "RGBA"
    sc.view_settings.view_transform = "Raw"
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    next(n for n in world.node_tree.nodes if n.type == "BACKGROUND").inputs[0].default_value = (1.0, 1.0, 1.0, 1.0)
    next(n for n in world.node_tree.nodes if n.type == "BACKGROUND").inputs[1].default_value = 0.62
    sc.world = world
    cam = bpy.data.cameras.new("eye")
    cam.type = "ORTHO"
    cam.ortho_scale = 1.0
    eye = bpy.data.objects.new("eye", cam)
    eye.location = (0.5, 0.5, 5.0)
    sc.collection.objects.link(eye)
    sc.camera = eye
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = 2.2
    sun.angle = 0.9
    lamp = bpy.data.objects.new("sun", sun)
    # (From the front, a little from the top: its -Z towards the picture.)
    lamp.rotation_euler = (-0.55, 0.10, 0.0)
    sc.collection.objects.link(lamp)
    return sc


def bleed(rgb, a):
    """The colours of what is covered carried out into the empty round it (a mip's edge does not go dark)."""
    rgb = rgb.copy()
    have = a > 0.02
    for _ in range(96):
        if have.all():
            break
        acc, cnt = np.zeros_like(rgb), np.zeros(a.shape)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            near = np.roll(have, (dy, dx), (0, 1))
            acc += np.roll(rgb, (dy, dx), (0, 1)) * near[..., None]
            cnt += near
        grow = ~have & (cnt > 0)
        rgb[grow] = acc[grow] / cnt[grow][:, None]
        have |= grow
    if not have.all():
        rgb[~have] = rgb[have].mean(axis=0)
    return rgb


def picture(sc, name, tmp):
    """Renders the scene and returns it as linear colour and coverage, SIZE x SIZE."""
    path = str(tmp / f"{name}.exr")
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(path)
    im.colorspace_settings.name = "Non-Color"
    w, h = im.size
    px = np.empty(w * h * 4, np.float32)
    im.pixels.foreach_get(px)
    px = px.reshape(h, w, 4)[::-1].astype(np.float64)
    bpy.data.images.remove(im)
    px = px.reshape(SIZE, 2, SIZE, 2, 4).mean(axis=(1, 3))
    a = np.clip(px[..., 3], 0.0, 1.0)
    rgb = px[..., :3] / np.maximum(a, 1e-3)[..., None]
    return rgb, a


def finish(rgb, a):
    """Its mean where the painted ones' was (a leaf lit whole is well under white), empty texels coloured like their neighbours."""
    lum = rgb @ np.array([0.2126, 0.7152, 0.0722])
    mean = (lum * a).sum() / a.sum()
    rgb = np.clip(rgb * (0.17 / mean), 0.0, 1.0)
    rgb = bleed(rgb, a)
    out = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-9) ** (1 / 2.4) - 0.055)
    return (np.clip(np.dstack([out, a]), 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)


def write_png(path, px):
    import struct
    import zlib
    h, w, c = px.shape
    raw = b"".join(b"\0" + px[y].tobytes() for y in range(h))
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    kind = {3: 2, 4: 6}[c]
    pathlib.Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, kind, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", required=True)
    p.add_argument("--only", default="")
    p.add_argument("--samples", type=int, default=96)
    p.add_argument("--sheet", default="", help="the pictures side by side on grey-green, to look at")
    a = p.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    tmp = pathlib.Path(bpy.app.tempdir)
    only = [k for k in a.only.split(",") if k]
    shown = []
    for name, (build, seed) in KINDS.items():
        if only and name not in only:
            continue
        sc = stage(a.samples)
        mesh = build(np.random.default_rng(seed))
        ob = mesh.object(name)
        ob.data.materials.append(material())
        rgb, cover = picture(sc, name, tmp)
        px = finish(rgb, cover)
        write_png(out / f"{name}.png", px)
        shown.append(px)
        print(f"LEAVES {name}: {sum(len(q) for q in mesh.quads)} faces, {cover.mean() * 100:.0f}% covered", flush=True)
    if a.sheet and shown:
        ground = np.array([62, 72, 60], float)
        tiles = [np.clip(px[..., :3] * (px[..., 3:] / 255.0) + ground * (1 - px[..., 3:] / 255.0), 0, 255).astype(np.uint8) for px in shown]
        write_png(a.sheet, np.concatenate(tiles, axis=1))


main()
