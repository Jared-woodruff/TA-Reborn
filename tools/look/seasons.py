"""What the crew dresses the steelwork with for a season: real things, modelled and lit here as the steelwork itself is
(steel.py: the same points, the same light from the upper left), hung on it by crates/ta_ui/src/seasonal. Original art.

    "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b --factory-startup \
        -P tools/look/seasons.py -- --season christmas|newyear|halloween --out <folder, given whole> [--logo great|flat] \
        [--samples 256] [--only snow_a,wreath] [--show]

A season has a sheet of its own: `<season>.png`, every part in its own cell over nothing, with the shadow it throws on
the steel and the wall behind it; `<season>_light.png`, the same parts by their own lamps alone, on black: the game adds
as much of that as they burn; and `<season>.txt`, a line a part as steel.txt has them. (`--show`: on steel that is seen,
to judge them by.) With `--logo` it is that cut of the game's logo in the season's dress, `great_<season>.png` or
`flat_<season>.png` and its light, the dress alone. All three rendered into one folder, `python tools/look/pack.py <folder>
--season <season>` writes them into crates/ta_ui/seasons (then `oxipng -o 3` the covers there)."""
import argparse
import math
import os
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir, "branding"))
sys.dont_write_bytecode = True
import letters as LETTERS  # noqa: E402
import render as R  # noqa: E402
import steel as S  # noqa: E402
from steel import V, Nodes, srgb  # noqa: E402

SHOW = False        # the ledges as steel to be seen, not only for what falls on them
LAMPS = []          # what shines by itself, dark in the first picture: (where its strength is set, how strongly)
SHINES = []         # and the light it throws on what is round it: (light, how strongly)


# ---------------------------------------------------------------------------- shapes

def surface(name, rows, mat, closed=False, smooth=True):
    """A skin through rows of points (each as many): quads between them."""
    bm = bmesh.new()
    verts = [[bm.verts.new(p) for p in row] for row in rows]
    for a, b in zip(verts, verts[1:]):
        n = len(a)
        for j in range(n if closed else n - 1):
            k = (j + 1) % n
            if len({tuple(v.co) for v in (a[j], a[k], b[k], b[j])}) >= 3:
                try:
                    bm.faces.new((a[j], a[k], b[k], b[j]))
                except ValueError:
                    pass
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return S.add_mesh(name, bm, mat, 0, 2, 180 if smooth else None)


def wander(x, seed, size):
    """Smooth noise along a line, about -1 to 1."""
    return noise.noise(Vector((x / size, seed * 7.31, seed * 1.7))) * 1.8


def rumpled(ob, by):
    """Moves each vertex out or in by noise: [(how far, how large), ...] in points."""
    me = ob.data
    me.update()
    normals = [v.normal.copy() for v in me.vertices]
    for v, n in zip(me.vertices, normals):
        far = sum(much * noise.noise(v.co * 100 / size) for much, size in by)
        v.co += n * far / 100
    return ob


def fbm(x, y, z, seed, *octaves):
    """Smooth noise in space: (how much, how large in points), ... added up."""
    return sum(much * noise.noise(Vector((x / size + seed * 7.31, y / size - seed * 1.7, z / size + seed * .37))) for much, size in octaves)


def settle(on, x0, x1, deep, seed, patches=None, z1=26.0, step=.45, lean=0.0, lip=1.1, mat=None, rough=1.0, z0=0.0, voxel=.42, top=300.0, ends=(9, 11)):
    """Snow as it falls and stays on what is there (`on`: objects, there or not to be seen): on all that lies open to the
    sky between x0 and x1, as deep as `deep`, sagging a little over the edge in front, thin towards the ends of each patch.
    `patches`: (from, to) shares of the way it lies along; `lean`: how far the wind blew it aside as it fell."""
    bpy.context.view_layer.update()
    trees = []
    for ob in on:
        bm = bmesh.new()
        bm.from_mesh(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh())
        bm.transform(ob.matrix_world)
        trees.append(BVHTree.FromBMesh(bm))
        bm.free()
    down = Vector((lean, -1, 0)).normalized()
    nx, nz = int((x1 - x0) / step) + 1, int((z1 - z0) / step) + 1
    high = np.full((nx, nz), np.nan)
    for i in range(nx):
        for k in range(nz):
            at = Vector(((x0 + i * step) / 100, top / 100, (z0 + k * step + .02) / 100))
            at.x -= down.x / -down.y * top / 100
            best = None
            for tree in trees:
                hit, normal, _, far = tree.ray_cast(at, down)
                if hit is not None and normal.y > .22 and (best is None or far < best[0]):
                    best = (far, hit.y * 100)
            if best:
                high[i, k] = best[1]
    there = ~np.isnan(high)
    # How far each place is from where nothing holds it: as snow slopes away towards an edge.
    inside = np.where(there, 1e3, 0.0)
    for _ in range(2):
        for i in range(nx):
            for k in range(nz):
                if inside[i, k] and i and k:
                    # (A step in height is an edge too.)
                    near = [inside[i - 1, k] + step if there[i - 1, k] and abs(high[i - 1, k] - high[i, k]) < 2.2 else step, inside[i, k - 1] + step]
                    inside[i, k] = min(inside[i, k], *near)
        for i in range(nx - 1, -1, -1):
            for k in range(nz - 1, -1, -1):
                if inside[i, k] and i < nx - 1 and k < nz - 1:
                    near = [inside[i + 1, k] + step if there[i + 1, k] and abs(high[i + 1, k] - high[i, k]) < 2.2 else step, inside[i, k + 1] + step]
                    inside[i, k] = min(inside[i, k], *near)
    thick = np.zeros((nx, nz))
    for i in range(nx):
        px = i * step
        end = 0.0
        for f, t in patches or [(0, 1)]:
            f, t = f * (x1 - x0), t * (x1 - x0)
            if f < px < t:
                end = max(end, min(1.0, (px - f) / ends[0]) ** .5 * min(1.0, (t - px) / ends[1]) ** .5)
        if not end:
            continue
        roll = .86 + fbm(px, 0, 0, seed, (.42, 46), (.26, 19))
        for k in range(nz):
            if there[i, k]:
                slope = min(1.0, inside[i, k] / (deep * .62)) ** .55
                thick[i, k] = max(0.0, deep * end * max(.25, roll) * slope)
    # A closed cell over every place, from its foot to its top; then all of them rounded into one lump.
    bm = bmesh.new()
    sag = [lip * (.55 + .8 * max(0, fbm(i * step, 3, 0, seed + 5, (1.0, 11), (.7, 4)) + .35)) for i in range(nx)]
    for i in range(nx - 1):
        for k in range(nz - 1):
            c = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)]
            if not all(there[p] for p in c) or max(thick[p] for p in c) < .25 or max(high[p] for p in c) - min(high[p] for p in c) > 3:
                continue
            front = k + 2 >= nz or not (there[i, k + 2] and there[i + 1, k + 2])
            lo = [bm.verts.new(((x0 + p[0] * step) / 100, (high[p] - .5 - (sag[p[0]] if front else 0)) / 100, (z0 + p[1] * step + (.7 if front and p[1] == k + 1 else 0)) / 100)) for p in c]
            hi = [bm.verts.new(((x0 + p[0] * step) / 100, (high[p] + max(.05, thick[p])) / 100, (z0 + p[1] * step + (.5 if front and p[1] == k + 1 else 0)) / 100)) for p in c]
            for face in (hi, lo[::-1], *([lo[j], lo[(j + 1) % 4], hi[(j + 1) % 4], hi[j]] for j in range(4))):
                bm.faces.new(face)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = S.add_mesh("snow", bm, mat or SNOW, 0, 2, 180)
    m = ob.modifiers.new("Whole", "REMESH")
    m.mode, m.voxel_size, m.use_smooth_shade = "VOXEL", voxel / 100, True
    m = ob.modifiers.new("Soft", "SMOOTH")
    m.factor, m.iterations = .5, 9
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    ob.modifiers.clear()
    ob.data = me
    for f in me.polygons:
        f.use_smooth = True
    return rumpled(ob, [(.81 * voxel * rough, 13 * voxel), (.48 * voxel * rough, 4.3 * voxel), (.36 * voxel * rough, 1.7 * voxel)]) if len(me.vertices) else ob


def crumbs(x0, x1, y, count, seed, spread=.8):
    """A few grains and lumps lying loose on a conduit's top."""
    dice = random.Random(seed)
    for _ in range(count):
        px, a, r = dice.uniform(x0, x1), math.radians(dice.uniform(48, 112)), dice.uniform(.3, spread)
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=2, radius=r / 100)
        at = V(px, y - (S.R + r * .4) * math.sin(a), S.Z + (S.R + r * .4) * math.cos(a))
        for v in bm.verts:
            v.co = at + v.co * dice.uniform(.8, 1.2)
        rumpled(S.add_mesh("crumb", bm, SNOW, 0, 2, 180), [(.2, .9)])


def icicle(x, y, length, r, seed, z=S.Z):
    """Water that ran down and froze: thick at its root, ringed, a drop's roundness at its tip."""
    rows, n, k = [], 40, 16
    lean = random.Random(seed).uniform(-.05, .05)
    for i in range(n + 1):
        t = i / n
        far = r * (1 - t) ** .72 * (1 + .13 * wander(t * length, seed, 2.1) + .10 * wander(t * length, seed + 9, 5)) + .16 * (1 - t ** 8)
        cx = x + lean * t * length + .25 * wander(t * length, seed + 20, 6) * t
        rows.append([V(cx + far * math.cos(b), y + t * length, z + far * math.sin(b)) for b in (j * math.tau / k for j in range(k))])
    return surface("icicle", rows, ICE, closed=True)


def fringe(x, y, length, seed, most, z=S.Z, r=1.5):
    """Icicles under a ledge, in groups about the places where the water ran: a long one, shorter ones beside it, and
    the thin sheet of ice they grew from."""
    dice = random.Random(seed)
    groups = max(1, round(length / 30))
    for g in range(groups):
        middle = x + length * (g + .5 + dice.uniform(-.24, .24)) / groups
        tall = most * (1.0 if g == dice.randrange(groups) or groups == 1 else dice.uniform(.35, .85))
        px, side = middle, 0
        icicle(px, y - 1.4, tall + 1.4, r * (.7 + .5 * tall / most), seed * 31 + g, z + dice.uniform(-1, 1))
        for side in (-1, 1):
            px, far = middle, tall
            while True:
                px += side * dice.uniform(2.1, 4.4)
                far *= dice.uniform(.38, .86)
                if far < 1.4 or not x < px < x + length:
                    break
                icicle(px, y - 1.4, far + 1.4, r * (.55 + .5 * far / most), seed * 31 + int(px * 10), z + dice.uniform(-1.7, 1.7))
    rows, n, k = [], int(length / .6), 10
    for i in range(n + 1):
        px = x + length * i / n
        end = min(1.0, i / n * length / 6, (n - i) / n * length / 6)
        far = (.25 + .85 * max(0, .5 + .7 * wander(px, seed + 3, 9))) * end ** .6
        rows.append([V(px, y - .5 + far * math.sin(b), z + 2.4 * math.cos(b)) for b in (math.pi * j / (k - 1) for j in range(k))])
    surface("sheet", rows, ICE)


def frame_at(t, up=Vector((0, 0, 1))):
    """Two directions across `t`."""
    t = t.normalized()
    side = t.cross(up)
    if side.length < 1e-4:
        side = t.cross(Vector((1, 0, 0)))
    side.normalize()
    return side, side.cross(t).normalized()


def along(points, radius, mat, sides=20, name="along", squash=1.0, twist=0.0):
    """A tube through points (Blender's own lengths), as thick at each as `radius(share)` says."""
    rows, n = [], len(points) - 1
    side = None
    for i, p in enumerate(points):
        t = (points[min(n, i + 1)] - points[max(0, i - 1)]).normalized()
        if side is None:
            side, _ = frame_at(t)
        side = (side - t * side.dot(t)).normalized()
        over = side.cross(t).normalized()
        r = radius(i / n)
        turn = twist * i / n
        rows.append([p + (side * math.cos(b + turn) + over * math.sin(b + turn) * squash) * r for b in (j * math.tau / sides for j in range(sides))])
    return surface(name, rows, mat, closed=True)


def turned(x, y, z, profile, mat, axis=Vector((0, -1, 0)), sides=40, name="turned"):
    """A body turned on a lathe: (how far along the axis, how thick) in points, from x, y, z on."""
    side, over = frame_at(axis)
    base = V(x, y, z)
    return surface(name, [[base + (axis.normalized() * far + (side * math.cos(b) + over * math.sin(b)) * max(r, .001)) / 100 for b in (j * math.tau / sides for j in range(sides))] for far, r in profile], mat, closed=True)


def tufts(roots, long, thick, mat, seed, lean=.5, fall=.35, name="fur"):
    """Hair: a thin curved blade from every root (where, which way out), leaning now here, now there."""
    dice = random.Random(seed)
    bm = bmesh.new()
    for at, out in roots:
        out = out.normalized()
        away = Vector((dice.gauss(0, 1), dice.gauss(0, 1), dice.gauss(0, 1)))
        way = (out + away * lean * .45).normalized()
        far, r = long * dice.uniform(.6, 1.15) / 100, thick * dice.uniform(.7, 1.3) / 100
        side, over = frame_at(way)
        last = None
        for j in range(4):
            t = j / 3
            p = at + way * far * t + Vector((0, -1, 0)) * far * fall * t * t + away * far * .12 * t * t
            w = r * (1 - t) ** .7
            ring_ = [bm.verts.new(p + (side * math.cos(b) + over * math.sin(b)) * w) for b in (0, 2.094, 4.189)] if j < 3 else [bm.verts.new(p)]
            if last:
                for k in range(3):
                    bm.faces.new((last[k], last[(k + 1) % 3], ring_[(k + 1) % 3], ring_[k]) if len(ring_) == 3 else (last[k], last[(k + 1) % 3], ring_[0]))
            last = ring_
    return S.add_mesh(name, bm, mat, 0, 2, 180)


def ribbon(points, wide, mat, normal=Vector((0, 0, 1)), turns=0.0, thick=.12, waves=0.0, seed=1, name="ribbon"):
    """A band through points, its flat side to `normal`, turned as it goes."""
    rows, n = [], len(points) - 1
    for i, p in enumerate(points):
        t = (points[min(n, i + 1)] - points[max(0, i - 1)]).normalized()
        across = t.cross(normal)
        if across.length < .05:
            across = t.cross(Vector((0, 1, 0)))
        across.normalize()
        across = Matrix.Rotation(turns * math.tau * i / n, 3, t) @ across
        out = across.cross(t).normalized()
        w = wide(i / n) if callable(wide) else wide
        row = []
        for j in range(9):
            u = j / 8 * 2 - 1
            row.append(p + across * u * w / 200 + out * (waves / 100 * math.sin(u * 2.4 + i * .35 + seed) * (1 - (i / n - .5) ** 2)))
        rows.append(row)
    ob = surface(name, rows, mat)
    m = ob.modifiers.new("Thick", "SOLIDIFY")
    m.thickness, m.offset = thick / 100, 0
    return ob


# ------------------------------------------------------------------------- materials

def skylit(n, lit, dark):
    """How much a place is turned to the sky (1) or to the ground (0), and light of its own by that: over the hall's lamps
    there is a sky that the steelwork's suns do not tell of."""
    g = n.t.nodes.new("ShaderNodeNewGeometry")
    d = n.t.nodes.new("ShaderNodeVectorMath")
    d.operation = "DOT_PRODUCT"
    n.put(d.inputs[0], g.outputs["Normal"])
    d.inputs[1].default_value = (-.22, .92, .32)
    up = n.math("ADD", n.math("MULTIPLY", d.outputs["Value"], .5), .5, True)
    return up, n.mix(up, srgb(dark), srgb(lit))


def snow_stuff(name="snow", lit="#eaf2fa", dark="#c4d3e2", own=.17):
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    lie = n.noise(16, 5, .55)
    b = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    n.put(b.inputs["Base Color"], n.mix(lie, srgb(dark), srgb(lit)))
    b.inputs["Roughness"].default_value = .58
    b.inputs["Specular IOR Level"].default_value = .35
    b.inputs["Subsurface Weight"].default_value = .5
    b.inputs["Subsurface Radius"].default_value = (.55, .85, 1.0)
    b.inputs["Subsurface Scale"].default_value = .022
    up, sky = skylit(n, "#f2f8ff", "#1c3350")
    n.put(b.inputs["Emission Color"], sky)
    n.put(b.inputs["Emission Strength"], n.math("ADD", own * .2, n.math("MULTIPLY", n.math("POWER", up, 3.0), own)))
    bump = n.t.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = .42, .0035
    n.put(bump.inputs["Height"], n.noise(420, 3, .7))
    n.put(b.inputs["Normal"], bump.outputs[0])
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], b.outputs[0])
    return m


def ice_stuff():
    """Clear in its middle, bright where it is seen edge-on, a cloud in it here and there."""
    m = bpy.data.materials.new("ice")
    n = Nodes(m)
    edge = n.t.nodes.new("ShaderNodeLayerWeight")
    edge.inputs["Blend"].default_value = .5
    rim = n.math("POWER", edge.outputs["Facing"], 1.5)
    cloudy = n.math("MULTIPLY", n.math("SUBTRACT", n.noise(60, 4, .6, (1, .25)), .42, True), 1.6, True)
    b = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    n.put(b.inputs["Base Color"], srgb("#d8ebf7"))
    b.inputs["Roughness"].default_value = .07
    b.inputs["Specular IOR Level"].default_value = 1.0
    n.put(b.inputs["Emission Color"], n.mix(rim, srgb("#6f9dbd"), srgb("#e4f4ff")))
    n.put(b.inputs["Emission Strength"], n.math("ADD", .10, n.math("MULTIPLY", rim, .55)))
    n.put(b.inputs["Alpha"], n.math("ADD", n.math("MULTIPLY", rim, .85), n.math("ADD", .22, n.math("MULTIPLY", cloudy, .4)), True))
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], b.outputs[0])
    return m


def cloth(name, colour, dark, weave=260):
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    b = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    n.put(b.inputs["Base Color"], n.mix(n.noise(9, 6, .65), srgb(dark), srgb(colour)))
    b.inputs["Roughness"].default_value = .92
    b.inputs["Specular IOR Level"].default_value = .15
    b.inputs["Sheen Weight"].default_value = .6
    n.put(b.inputs["Sheen Tint"], srgb(colour))
    bump = n.t.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = .5, .003
    n.put(bump.inputs["Height"], n.math("ADD", n.noise(weave, 2, .6), n.noise(28, 5, .7)))
    n.put(b.inputs["Normal"], bump.outputs[0])
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], b.outputs[0])
    return m


def rind():
    """A pumpkin's skin: orange, paler in blots, darker down its grooves."""
    m = bpy.data.materials.new("rind")
    n = Nodes(m)
    col = n.mix(n.noise(9, 8, .72, (1, .45)), srgb("#6e2a08"), srgb("#c96a1c"))
    col = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, n.corners(5)), .95), col, srgb("#2a0f04"))
    col = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", n.noise(26, 7, .75), .56, True), 2.6, True), col, srgb("#7d6a3c"))
    b = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    n.put(b.inputs["Base Color"], col)
    b.inputs["Roughness"].default_value = .55
    b.inputs["Coat Weight"].default_value = .08
    n.put(b.inputs["Emission Color"], col)
    b.inputs["Emission Strength"].default_value = .06
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], b.outputs[0])
    return m


def plain(name, colour, rough=.5, metal=0.0, coat=0.0, own=None):
    """`own`: light of its own (colour, how much), as a soft sky would give it."""
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    b = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    n.put(b.inputs["Base Color"], srgb(colour))
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough, metal
    b.inputs["Coat Weight"].default_value = coat
    b.inputs["Coat Roughness"].default_value = .08
    if own:
        n.put(b.inputs["Emission Color"], srgb(own[0]))
        b.inputs["Emission Strength"].default_value = own[1]
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], b.outputs[0])
    return m


def bulb_glass(name, colour, hot, power=1.0):
    """A lamp's glass: dark as it hangs there unlit, `hot` in its middle and `colour` round that when it burns."""
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    edge = n.t.nodes.new("ShaderNodeLayerWeight")
    edge.inputs["Blend"].default_value = .30
    b = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    n.put(b.inputs["Base Color"], n.mix(.5, srgb(colour), srgb("#050505")))
    b.inputs["Roughness"].default_value = .12
    b.inputs["Specular IOR Level"].default_value = .8
    b.inputs["Coat Weight"].default_value = 1.0
    b.inputs["Coat Roughness"].default_value = .04
    n.put(b.inputs["Emission Color"], n.mix(n.math("POWER", edge.outputs["Facing"], .55), srgb(hot), srgb(colour)))
    b.inputs["Emission Strength"].default_value = 0.0
    LAMPS.append((b.inputs["Emission Strength"], power))
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], b.outputs[0])
    return m


def flame_stuff(name, colour, hot, power=1.0):
    """A flame: nothing at all until it burns."""
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    edge = n.t.nodes.new("ShaderNodeLayerWeight")
    edge.inputs["Blend"].default_value = .35
    e = n.t.nodes.new("ShaderNodeEmission")
    n.put(e.inputs["Color"], n.mix(edge.outputs["Facing"], srgb(hot), srgb(colour)))
    e.inputs["Strength"].default_value = 0.0
    LAMPS.append((e.inputs["Strength"], power))
    t, both = n.t.nodes.new("ShaderNodeBsdfTransparent"), n.t.nodes.new("ShaderNodeAddShader")
    n.put(both.inputs[0], t.outputs[0])
    n.put(both.inputs[1], e.outputs[0])
    o = n.t.nodes.new("ShaderNodeOutputMaterial")
    n.put(o.inputs[0], both.outputs[0])
    return m


def shine(x, y, z, colour, power, size=2.0):
    """The light a lamp throws on what is round it, in the picture of the lamps alone."""
    d = bpy.data.lights.new("Lamp", "POINT")
    d.color, d.energy, d.shadow_soft_size = srgb(colour)[:3], 0.0, size / 100
    ob = bpy.data.objects.new("Lamp", d)
    ob.location = V(x, y, z)
    bpy.context.scene.collection.objects.link(ob)
    SHINES.append((ob, power))


# ------------------------------------------------------------------------ what it lies on

def behind(ob):
    """Something of the steelwork, there only for what falls on it (or to be seen, `--show`)."""
    if not SHOW:
        ob.is_shadow_catcher = True
    return ob


def pipe(x, y, length):
    return behind(S.tube((x, y), (x + length, y), S.R, S.Z, S.STEEL))


# ------------------------------------------------------------------------------ parts

SEASONS = {"christmas": {}, "newyear": {}, "halloween": {}}
COLOURS = {"warm": "#ffab4a", "red": "#ff2413", "green": "#22f24a", "blue": "#2468ff", "amber": "#ff7d0a"}


def part(season, name, w, h, ax, ay):
    def keep(draw):
        SEASONS[season][name] = (w, h, ax, ay, draw)
        return draw
    return keep


def on_pipe(length, deep, seed, patches=None, loose=2):
    """Snow along a conduit: its left end at x, the conduit's middle at y."""
    def draw(x, y):
        steel = pipe(x - 24, y, length + 48)
        settle([steel], x, x + length, deep, seed, patches)
        crumbs(x - 6, x + 1, y, loose, seed + 1)
        crumbs(x + length - 1, x + length + 7, y, loose, seed + 2)
    return draw


for tag, length, deep, seed in (("a", 34, 4.6, 3), ("b", 52, 5.6, 8), ("c", 78, 6.6, 14), ("d", 112, 7.4, 21), ("e", 150, 8.0, 29), ("f", 206, 8.6, 37)):
    part("christmas", "snow_" + tag, length + 24, 34, 8, 17)(lambda x, y, a=(length, deep, seed): on_pipe(*a)(x + 8, y + 17))


def on_corner(dx, seed):
    """Snow on a frame's upper corner: on its block and its lugs, and along the conduit from there."""
    def draw(x, y):
        before = set(bpy.data.objects)
        S.fitting(x, y, dx, 1, .92)
        steel = [behind(ob) for ob in set(bpy.data.objects) - before]
        settle(steel, x - 19, x + 19, 5.2, seed, lip=.8)
    return draw


part("christmas", "cap_tl", 50, 50, 22, 28)(lambda x, y: on_corner(1, 51)(x + 22, y + 28))
part("christmas", "cap_tr", 50, 50, 22, 28)(lambda x, y: on_corner(-1, 57)(x + 22, y + 28))


def on_end(right, seed):
    """Snow on one end of a button, over its bolt."""
    def draw(x, y):
        before = set(bpy.data.objects)
        S.button(x, y, 180, 48)
        steel = [behind(ob) for ob in set(bpy.data.objects) - before]
        settle(steel, x + (162 if right else -4), x + (184 if right else 18), 5.4, seed, lip=.7, ends=(5, 6))
        for ob in steel:
            if not SHOW:
                bpy.data.objects.remove(ob)
    return draw


part("christmas", "end_l", 32, 34, 8, 15)(lambda x, y: on_end(False, 61)(x + 8, y + 15))
part("christmas", "end_r", 32, 34, 22, 15)(lambda x, y: on_end(True, 71)(x + 22 - 180, y + 15))


@part("christmas", "bank", 240, 50, 0, 46)
def bank(x, y):
    """Snow blown together along the foot of a wall: goes on where it began."""
    x, y = x, y + 46
    long = 240.0
    round_ = lambda px, size, k: noise.noise(Vector((math.cos(px / long * math.tau) * long / size / math.tau, math.sin(px / long * math.tau) * long / size / math.tau, k)))
    rows = []
    for j in range(61):
        t = j / 60
        row = []
        for i in range(-50, 531):
            px = i * .5
            high = 26 + 17 * round_(px, 74, 1.3) + 9 * round_(px, 31, 4.1)
            far = high * (1 - t ** 1.7) + (5.2 * round_(px, 34, 2 + t * 2.2) + 2.4 * round_(px, 12, 7 + t * 5)) * math.sin(math.pi * t) + 2 * (1 - t)
            row.append(V(x + px, y - far + 3, 2 + 66 * t))
        rows.append(row)
    laid = surface("bank", rows, LAID)
    laid.visible_shadow = False  # (Before everything, at a window's foot: there is nothing below it.)
    rumpled(laid, [(.42, 6), (.26, 2.2), (.14, .8)])


for tag, wide, most, seed in (("a", 26, 15, 5), ("b", 52, 21, 11), ("c", 92, 26, 23), ("d", 150, 23, 31)):
    def hang(x, y, wide=wide, most=most, seed=seed):
        pipe(x - 24, y, wide + 48)
        fringe(x, y + S.R, wide, seed, most)
    part("christmas", "ice_" + tag, wide + 26, most + 20, 4, 6)(lambda x, y, hang=hang: hang(x + 4, y + 6))


def lamp(colour):
    """A lamp of the string the crew hung up: its rubber socket, a wire guard's ring, its glass. (Its anchor is where the
    cable runs through the socket.)"""
    def draw(x, y):
        turned(x, y - 2.6, 11, [(0, .001), (0, 1.2), (.3, 1.7), (1.0, 1.9), (4.6, 2.15), (5.0, 2.5), (5.8, 2.5), (6.1, 2.2), (6.1, .001)], RUBBER)
        turned(x, y + 3.3, 11, [(0, 1.3), (.5, 1.75), (1.6, 2.6), (3.0, 3.35), (4.5, 3.6), (6.0, 3.35), (7.3, 2.55), (8.2, 1.4), (8.6, .001)], GLASS[colour])
        shine(x, y + 8, 19, COLOURS[colour], .26)
    return draw


for colour in ("warm", "red", "green", "blue", "amber"):
    part("christmas", "lamp_" + colour, 72, 76, 34, 30)(lambda x, y, c=colour: lamp(c)(x + 34, y + 30))


def hat(x, y, k=1.0):
    """A cloth hat pulled over a corner, its tip fallen to the right: x, y the middle of its brim's under side."""
    c = lambda px, py, pz: V(x + px * k, y + py * k, pz * k)
    spine = [(0, -4, 12), (.6, -11, 12.4), (2.4, -18, 13), (6.2, -23.6, 13.6), (11.4, -26.0, 14.2), (16.6, -24.6, 14.8), (20.4, -20.2, 15.2), (22.4, -14.6, 15.4), (23.0, -10.2, 15.4)]
    points = smooth_through([c(*p) for p in spine], 64)
    body = along(points, lambda t: k * (.112 * (1 - t) ** .80 * (1 + .10 * math.sin(t * 9)) + .014 + .010 * math.sin(t * 40) * max(0, .5 - abs(t - .45))), WOOL, 72, "hat", squash=.82)
    rumpled(body, [(.9 * k, 9 * k), (.55 * k, 3.6 * k), (.10 * k, .9 * k)])
    # The brim, a thick roll of fur; and the ball at the tip.
    roots, dice = [], random.Random(5)
    n = 96
    for i in range(n):
        a = i * math.tau / n
        for _ in range(58):
            b = dice.uniform(0, math.tau)
            r = 3.1 * (1 + .08 * math.sin(a * 5))
            out = Vector((math.cos(a) * math.cos(b), math.sin(b), math.sin(a) * math.cos(b) * .85))
            roots.append((c((12.4 + r * math.cos(b)) * math.cos(a), -2.6 - r * math.sin(b) + .7 * math.sin(a * 3), 12 + (10.4 + r * math.cos(b)) * math.sin(a)), out))
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=12, v_segments=8, radius=.001)
    bm.free()
    rows = [[c((12.4 + 2.7 * math.cos(b)) * math.cos(a), -2.6 - 2.7 * math.sin(b) + .7 * math.sin(a * 3), 12 + (10.4 + 2.7 * math.cos(b)) * math.sin(a)) for b in (j * math.tau / 14 for j in range(14))] for a in (i * math.tau / 60 for i in range(61))]
    surface("brim", rows, FUR, closed=True)
    tufts(roots, 2.3 * k, .16 * k, FUR, 7, .8, .30)
    ball = c(23.2, -7.2, 15.4)
    roots = []
    for _ in range(2600):
        v = Vector((dice.gauss(0, 1), dice.gauss(0, 1), dice.gauss(0, 1))).normalized()
        roots.append((ball + v * .030 * k, v))
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=3, radius=.031 * k)
    for v in bm.verts:
        v.co += ball
    S.add_mesh("ball", bm, FUR, 0, 2, 180)
    tufts(roots, 1.9 * k, .15 * k, FUR, 11, .8, .25)


def smooth_through(points, n):
    """`n` + 1 points of a curve through these."""
    out, m = [], len(points) - 1
    for i in range(n + 1):
        t = i / n * m
        j = min(m - 1, int(t))
        f = t - j
        a, b, c_, d = points[max(0, j - 1)], points[j], points[j + 1], points[min(m, j + 2)]
        out.append(.5 * ((2 * b) + (c_ - a) * f + (2 * a - 5 * b + 4 * c_ - d) * f * f + (3 * b - a - 3 * c_ + d) * f ** 3))
    return out


part("christmas", "hat", 72, 56, 22, 40)(lambda x, y: hat(x + 22, y + 40))


def wreath(x, y, big=70.0):
    """A wreath for the wall: fir twigs bound round a ring of cable, ball bearings and cog wheels for baubles, red berries,
    a cloth bow at its foot, small warm lamps, and a little snow."""
    dice = random.Random(19)
    green = []
    # Twigs, each lying along the ring and out of it; needles all round every one.
    twigs = []
    for i in range(230):
        a = i / 230 * math.tau * 5 + dice.uniform(-.08, .08)
        way = dice.uniform(-.95, .95)
        far = big + dice.gauss(0, 4.2)
        z = 9 + dice.uniform(-4, 8)
        p = Vector((x + far * math.cos(a), y + far * math.sin(a), z))
        t = Vector((-math.sin(a) * math.cos(way) + math.cos(a) * math.sin(way), math.cos(a) * math.cos(way) + math.sin(a) * math.sin(way), dice.uniform(-.05, .42))).normalized()
        twigs.append((p, t, dice.uniform(15, 25)))
    bm = [bmesh.new() for _ in range(3)]
    for p, t, long in twigs:
        bend = Vector((dice.uniform(-.3, .3), dice.uniform(-.1, .4), 0))
        n = int(long * 4.4)
        kind = dice.randrange(3)
        for j in range(n):
            s_ = j / n
            at = p + t * long * s_ + bend * long * s_ * s_ * .5
            way = (t + bend * s_).normalized()
            b = j * 2.399 + dice.uniform(-.3, .3)
            side, over = frame_at(way)
            out = (way * .62 + (side * math.cos(b) + over * math.sin(b)) * .9).normalized()
            far = 5.4 * (1 - .45 * s_) * dice.uniform(.75, 1.1) if s_ < .93 else 4.2
            w = .34
            u, v = frame_at(out)
            tip = at + out * far + Vector((0, .35, 0))
            middle = at + out * far * .55
            q = lambda c_, r: [c_ + u * r, c_ + v * r * .6, c_ - u * r]
            P = lambda c_: bm[kind].verts.new(V(c_.x, c_.y, c_.z))
            lo, mi, hi = [P(c_) for c_ in q(at, w * .7)], [P(c_) for c_ in q(middle, w)], P(tip)
            for k_ in range(2):
                bm[kind].faces.new((lo[k_], lo[k_ + 1], mi[k_ + 1], mi[k_]))
                bm[kind].faces.new((mi[k_], mi[k_ + 1], hi))
        along([V(*(p + t * long * s_ + bend * long * s_ * s_ * .5)) for s_ in (0, .33, .66, 1)], lambda s_: .0052 * (1 - .6 * s_), TWIG, 6, "twig")
    for kind, m in enumerate(bm):
        green.append(S.add_mesh("needles", m, FIR[kind], 0, 2, 180))
    # Berries in threes, bearings, cogs.
    ball = lambda px, py, pz, r, mat: turned(px, py - r, pz, [(r - r * math.cos(b), r * math.sin(b)) for b in (i * math.pi / 14 for i in range(15))], mat, sides=24)
    for a in (.35, 1.05, 2.25, 2.95, 3.75, 4.35, 5.05, 5.85):
        for _ in range(3):
            ball(x + (big + dice.uniform(-6, 6)) * math.cos(a + dice.uniform(-.05, .05)), y + (big + dice.uniform(-6, 6)) * math.sin(a + dice.uniform(-.05, .05)), 20 + dice.uniform(0, 3), dice.uniform(1.9, 2.4), BERRY)
    for a, r in ((.68, 6.2), (2.62, 5.4), (3.45, 6.4), (4.05, 4.8), (4.72, 6.6), (5.45, 5.2)):
        ball(x + (big + 1) * math.cos(a), y + (big + 1) * math.sin(a), 21, r, CHROME)
    for a, r in ((.02, 7.0), (3.12, 7.4), (5.16, 6.2), (4.26, 6.6)):
        cog(x + (big - 2) * math.cos(a), y + (big - 2) * math.sin(a), 20, r, 9, dice.uniform(0, 1))
    for i in range(14):
        a = i / 14 * math.tau + dice.uniform(-.1, .1)
        if abs(a - math.pi / 2) < .36:
            continue
        r = big + dice.uniform(-9, 9)
        ball(x + r * math.cos(a), y + r * math.sin(a), 24, 1.7, GLASS["warm"])
        shine(x + r * math.cos(a), y + r * math.sin(a), 29, COLOURS["warm"], .09)
    bow(x, y + big + 1, 27)
    # What has fallen on it.
    ring_ = rumpled(S.ring(x, y, big, 8.5, 11, FIR[0]), [(4, 14), (2.5, 5)])
    settle([ring_], x - big - 12, x + big + 12, 5.0, 77, [(.03, .20), (.27, .46), (.55, .70), (.80, .97)], z1=26, step=.55, lip=.6, rough=2.6)
    bpy.data.objects.remove(ring_)


def cog(x, y, z, r, teeth, turn):
    pts = []
    for i in range(teeth):
        for f, far in ((0, .80), (.22, 1.0), (.50, 1.0), (.72, .80)):
            a = (i + f) / teeth * math.tau + turn
            pts.append((x + r * far * math.cos(a), y + r * far * math.sin(a)))
    S.prism(pts, z, z + 2.6, BRASS, .5)
    S.disc(x, y, r * .36, z + 2.4, z + 3.6, BRASS, 24, .4)
    S.disc(x, y, r * .19, z + 3.4, z + 3.9, S.SOCKET, 18, 0)


def bow(x, y, z, k=1.0):
    """A bow of red cloth: two loops, two ends, the knot."""
    c = lambda px, py, pz: V(x + px * k, y + py * k, z + pz * k)
    for side in (-1, 1):
        loop = [(0, 0, 1), (side * 9, -8, 5), (side * 20, -9.5, 7), (side * 26, -2, 6), (side * 20, 5, 3), (side * 9, 4, 1), (0, 0, 0)]
        ribbon(smooth_through([c(*p) for p in loop], 60), lambda t: k * (6 + 8.5 * math.sin(math.pi * t) ** .8), WOOL, Vector((0, .75, .66)), 0, .35 * k, 1.1 * k, side + 2)
        end = [(side * 1, 1, 1), (side * 6, 9, 2), (side * 10, 19, 2.6), (side * 11.5, 29, 1.6), (side * 16, 38, 2.4)]
        ribbon(smooth_through([c(*p) for p in end], 50), lambda t: k * (5 + 5.5 * t), WOOL, Vector((side * .25, 0, 1)), side * .06, .35 * k, 1.3 * k, side + 5)
    turned(x, y - 4.4 * k, z + 2.6 * k, [(0, .001), (.4, 2.6 * k), (2, 4.2 * k), (4.4, 4.6 * k), (7, 4.1 * k), (8.4, 2.6 * k), (8.8, .001)], WOOL, sides=28)


part("christmas", "wreath", 214, 222, 104, 100)(lambda x, y: wreath(x + 104, y + 100))


# ---- New Year

def scrap(at, size, mat, dice, lie=None):
    """A bit of foil: a small bent leaf of it, lying as `lie` says (which way out) or any way."""
    out = (lie or Vector((dice.gauss(0, 1), dice.gauss(0, 1), dice.gauss(0, 1)))).normalized()
    out = (out + Vector((dice.gauss(0, .34), dice.gauss(0, .34), dice.gauss(0, .34)))).normalized()
    side, over = frame_at(out)
    turn = dice.uniform(0, math.tau)
    u, v = side * math.cos(turn) + over * math.sin(turn), over * math.cos(turn) - side * math.sin(turn)
    w, h, bend = size * dice.uniform(.7, 1.2) / 200, size * dice.uniform(.35, .6) / 200, dice.uniform(-.5, .5)
    rows = [[at + u * w * p + v * h * q + out * (abs(p) ** 2 * w * bend) for q in (-1, 1)] for p in (-1, -.5, 0, .5, 1)]
    return surface("scrap", rows, mat)


def on_ledge(px, y, a, off=.35, r=S.R):
    """A place on a conduit's skin at `a` degrees from its front, and which way is out."""
    a = math.radians(a)
    return V(px, y - (r + off) * math.sin(a), S.Z + (r + off) * math.cos(a)), Vector((0, math.sin(a), math.cos(a)))


for tag, length, seed in (("a", 40, 3), ("b", 76, 8), ("c", 124, 13), ("d", 190, 27)):
    def strewn(x, y, length=length, seed=seed):
        """Foil confetti as it came to lie along a conduit, thickest in its middle."""
        dice = random.Random(seed)
        pipe(x - 24, y, length + 48)
        for i in range(int(length * 1.25)):
            px = x + length * (.5 + dice.gauss(0, .21))
            if x - 2 < px < x + length + 2:
                high = max(0, 1 - abs(px - x - length / 2) / length * 2.2)
                at, out = on_ledge(px, y, dice.triangular(28, 150, 88), dice.uniform(.3, 1.2 + 2.6 * high))
                scrap(at, dice.uniform(3.0, 5.2), FOIL[dice.choice((0, 0, 1, 1, 2, 2, 3, 4))], dice, out + Vector((dice.gauss(0, .4), dice.gauss(0, .3), .5)))
    part("newyear", "foil_" + tag, length + 26, 34, 8, 14)(lambda x, y, draw=strewn: draw(x + 8, y + 14))


for tag, seed in (("a", 5), ("b", 17), ("c", 23)):
    def tinsel(x, y, seed=seed):
        """A length of tinsel: strips of foil out of a twisted wire, to be laid one after another along a line."""
        dice = random.Random(seed)
        along([V(x - 14, y, 10), V(x, y, 10), V(x + 14, y, 10)], lambda t: .0035, FOIL[0], 6)
        for i in range(330):
            px = x + dice.uniform(-13, 13)
            a = i * 2.399 + dice.uniform(-.4, .4)
            out = Vector((dice.gauss(0, .32), math.cos(a), math.sin(a))).normalized()
            far = dice.uniform(3.2, 5.6)
            at = V(px, y, 10)
            side, over = frame_at(out)
            turn, twist = dice.uniform(0, math.tau), dice.uniform(-2.4, 2.4)
            rows = []
            for j in range(5):
                t = j / 4
                b = turn + twist * t
                across = side * math.cos(b) + over * math.sin(b)
                p_ = at + out * far * t / 100 + Vector((0, -1, 0)) * .006 * t * t
                rows.append([p_ - across * .0024, p_ + across * .0024])
            surface("strip", rows, FOIL[dice.choice((0, 0, 0, 1, 1))])
    part("newyear", "tinsel_" + tag, 52, 38, 22, 14)(lambda x, y, draw=tinsel: draw(x + 22, y + 14))


def pennant(colour, seed):
    """A cloth pennant sewn to a cord: straight cuts, a little wind in it, its hem doubled."""
    def draw(x, y):
        dice = random.Random(seed)
        a, b = dice.uniform(0, 6), dice.uniform(.7, 1.3)
        wide, long = 16.0, 26.0
        rows = []
        for j in range(41):
            t = j / 40
            row = []
            for i in range(25):
                u = i / 24 * 2 - 1
                w = wide / 2 * (1 - t) + .10
                z = 9 + 1.5 * math.sin(u * 2.2 * b + a + t * 2.6) * (.25 + t) + 1.8 * t * t
                row.append(V(x + u * w + .5 * math.sin(t * 3 + a) * t, y + 1.2 + long * t, z))
            rows.append(row)
        ob = surface("pennant", rows, FLAG[colour])
        m = ob.modifiers.new("Thick", "SOLIDIFY")
        m.thickness = .0022
        S.box(x - wide / 2 - .2, y - .4, wide + .4, 2.6, 9.0, 10.6, FLAG[colour], .5)
    return draw


for i, colour in enumerate(("red", "blue", "white", "yellow", "green")):
    part("newyear", "pennant_" + colour, 40, 52, 13, 6)(lambda x, y, c=colour, i=i: pennant(c, i + 3)(x + 13, y + 6))
for colour in ("warm", "red", "green", "blue"):
    part("newyear", "lamp_" + colour, 72, 76, 34, 30)(lambda x, y, c=colour: lamp(c)(x + 34, y + 30))
part("halloween", "lamp_amber", 72, 76, 34, 30)(lambda x, y: lamp("amber")(x + 34, y + 30))


@part("newyear", "board", 236, 116, 20, 30)
def board(x, y):
    """A steel board for four figures of lamps, on two chains: its glass is dark, the game lights the figures."""
    x, y = x + 20, y + 30
    w, h = 186, 62
    S.box(x, y, w, h, 2, 7, S.BAR, 1.2)
    S.box(x + 7, y + 7, w - 14, h - 14, 6.6, 7.4, SCREEN, .4)
    for bar in ((x - 1, y - 1, w + 2, 7), (x - 1, y + h - 6, w + 2, 7), (x - 1, y + 5, 7, h - 10), (x + w - 6, y + 5, 7, h - 10)):
        S.box(*bar, 2, 10.5, S.STEEL, 1.4)
    for bx in (x + 2.6, x + w - 2.6):
        for by in (y + 2.6, y + h - 2.6):
            S.ringbolt(bx, by, 4.0, 10.5)
    for cx in (x + 34, x + w - 34):
        for i in range(6):
            link = S.ring(cx, y - 3 - i * 4.6, 1.9, .62, 9, S.PALE)
            if i % 2:
                for v in link.data.vertices:
                    v.co.x = cx / 100 + (v.co.x - cx / 100) * .34


# ---- Halloween

def thread(points, r=.13):
    along(points, lambda t: r / 100, THREAD, 5, "thread")


def web(x, y, wide, tall, seed, dx=1, spokes=8, turns=9, z=11.0):
    """A web across a corner: x, y the corner, spokes out from it, the turns sagging between them; torn here and there."""
    dice = random.Random(seed)
    P = lambda a, far: Vector((x + dx * math.cos(a) * far * wide, y + math.sin(a) * far * tall, z))
    angles = [math.pi / 2 * (i + (dice.uniform(-.22, .22) if 0 < i < spokes - 1 else 0)) / (spokes - 1) for i in range(spokes)]
    reach = [1.0 if i in (0, spokes - 1) else dice.uniform(.74, 1.0) for i in range(spokes)]
    for a, far in zip(angles, reach):
        thread([V(*P(a, 0)), V(*(P(a, far * .5) + Vector((0, .5, .6)))), V(*P(a, far))], .15)
    for k in range(1, turns + 1):
        t = (k / turns) ** 1.18
        for i in range(spokes - 1):
            if t > min(reach[i], reach[i + 1]) or dice.random() < .09 + .10 * t:
                continue
            a, b = P(angles[i], t * dice.uniform(.985, 1.015)), P(angles[i + 1], t * dice.uniform(.985, 1.015))
            middle = (a + b) / 2
            corner = P(0, 0)
            middle += (corner - middle) * .13 + Vector((0, .02 * tall * t, 0))
            pts = smooth_through([V(*a), V(*middle), V(*b)], 10)
            thread(pts, .085 + .05 * dice.random())
            if dice.random() < .35:
                q = pts[dice.randrange(3, 8)]
                bm = bmesh.new()
                bmesh.ops.create_icosphere(bm, subdivisions=1, radius=dice.uniform(.18, .42) / 100)
                for v in bm.verts:
                    v.co += q
                S.add_mesh("dust", bm, THREAD, 0, 2, 180)


part("halloween", "web_tl", 106, 92, 4, 4)(lambda x, y: web(x + 4, y + 4, 92, 76, 3))
part("halloween", "web_tr", 106, 92, 96, 4)(lambda x, y: web(x + 96, y + 4, 88, 80, 8, -1))
part("halloween", "web_small", 58, 52, 4, 4)(lambda x, y: web(x + 4, y + 4, 46, 40, 21, 1, 6, 6))
part("halloween", "web_great", 224, 196, 6, 6)(lambda x, y: web(x + 6, y + 6, 204, 172, 31, 1, 11, 15))

for tag, wide, deep, seed in (("a", 46, 13, 4), ("b", 88, 20, 9), ("c", 140, 26, 14)):
    def rags(x, y, wide=wide, deep=deep, seed=seed):
        """Old webs under a conduit: threads from one place to another, hanging, others across them, ends torn loose."""
        dice = random.Random(seed)
        pipe(x - 24, y, wide + 48)
        lines = []
        for i in range(max(5, int(wide / 7))):
            a, b = sorted((x + dice.uniform(0, wide), x + dice.uniform(0, wide)))
            if b - a < wide * .16:
                b = min(x + wide, a + wide * dice.uniform(.2, .5))
            low = deep * dice.uniform(.25, 1.0) * min(1, (b - a) / wide * 1.9)
            pts = smooth_through([V(a, y + 3.2, S.Z + 1), V(a + (b - a) * .3, y + 3.2 + low * .8, S.Z + 2), V(a + (b - a) * .62, y + 3.2 + low * .95, S.Z + 2), V(b, y + 3.2, S.Z + 1)], 26)
            thread(pts, dice.uniform(.09, .17))
            lines.append(pts)
        for _ in range(int(wide * .8)):
            one, two = dice.choice(lines), dice.choice(lines)
            i = dice.randrange(3, 23)
            p_ = one[i]
            q = min(two, key=lambda v: (v - p_).length)
            if .008 < (p_ - q).length < .16:
                thread([p_, (p_ + q) / 2 + Vector((0, -.006, 0)), q], .07)
        for _ in range(int(wide / 11)):
            p_ = dice.choice(lines)[dice.randrange(4, 22)]
            far = dice.uniform(3, 9) / 100
            thread([p_, p_ + Vector((dice.uniform(-.01, .01), -far * .5, 0)), p_ + Vector((dice.uniform(-.02, .02), -far, 0))], .08)
    part("halloween", "rags_" + tag, wide + 22, deep + 22, 6, 8)(lambda x, y, draw=rags: draw(x + 6, y + 8))


def pumpkin(x, y, r, face, seed, z=S.Z):
    """A carved pumpkin on a ledge, x the middle of its foot and y where it stands: a hollow shell, its face cut through,
    a candle's light in it."""
    dice = random.Random(seed)
    tall, ribs = r * .80, 11
    middle = Vector((x, y - tall * .94, z + 1))
    back = min(1.0, (z - .2) / r)  # (Flat behind, where there is no room for it before the wall.)
    def skin(k):
        rows = []
        for i in range(27):
            a = math.pi * i / 26
            out = max(0.0, math.sin(a))
            row = []
            for j in range(132):
                b = j * math.tau / 132
                groove = abs(math.sin(b * ribs / 2 + .4)) ** .45
                rr = r * k * (.90 + .10 * groove * out ** .5) * out ** .82
                yy = -math.cos(a) * tall * k * (1 - .16 * math.exp(-(out / .30) ** 2))
                deep = rr * math.sin(b)
                row.append(V(middle.x + rr * math.cos(b), middle.y + yy, middle.z + deep * (back if deep < 0 else 1)))
            rows.append(row)
        return rows
    outer, inner = surface("shell", skin(1.0), SKIN, closed=True), surface("hollow", skin(.84), FLESH, closed=True)
    m = outer.modifiers.new("Hollow", "BOOLEAN")
    m.operation, m.object, m.solver = "DIFFERENCE", inner, "EXACT"
    outer.data.materials.append(FLESH)
    cutters = []
    for shape in FACES[face]:
        c = S.prism([(middle.x + px * r, middle.y + py * tall) for px, py in shape], middle.z + 1, middle.z + r * 1.4, FLESH)
        cutters.append(c)
        m = outer.modifiers.new("Cut", "BOOLEAN")
        m.operation, m.object, m.solver = "DIFFERENCE", c, "EXACT"
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(outer.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    outer.modifiers.clear()
    outer.data = me
    for f in me.polygons:
        f.use_smooth = f.material_index == 0
    for ob in (inner, *cutters):
        bpy.data.objects.remove(ob)
    top = middle.y - tall * .84
    along(smooth_through([V(x, top + 1, middle.z), V(x + r * .03, top - r * .14, middle.z), V(x + r * .12, top - r * .28, middle.z + r * .04), V(x + r * .26, top - r * .36, middle.z + r * .08)], 16),
          lambda t: r * (.115 - .035 * t + .05 * math.exp(-t * 9)) / 100, STALK, 9, "stalk", twist=1.2)
    shine(x, middle.y + tall * .34, middle.z - r * .30 * back, "#ffa336", r * r * .0100, r * .14)
    shine(x, middle.y - tall * .30, middle.z - r * .10 * back, "#ff8a1e", r * r * .0120, r * .2)
    shine(x, middle.y + tall * .10, middle.z + r * 1.9, "#ff7a14", r * r * .0011, r * .5)


def zigzag(x0, x1, y0, y1, teeth, bow, bite=.46):
    """A grin: its upper and its lower lip, teeth left standing in both."""
    up, down, n = [], [], 24
    for i in range(n + 1):
        t = i / n
        u = 2 * t - 1
        px = x0 + (x1 - x0) * t
        tooth = lambda k: 1.0 if (t * k) % 1 < .42 and .08 < t < .92 else 0.0
        up.append((px, y0 + bow * (1 - u * u) + (y1 - y0) * bite * tooth(teeth)))
        down.append((px, y1 + bow * 1.35 * (1 - u * u) - (y1 - y0) * bite * tooth(teeth + .5) - (y1 - y0) * .62 * abs(u) ** 4))
    return up + down[::-1]


FACES = {
    "grin": [[(-.58, -.10), (-.16, -.02), (-.40, -.52)], [(.16, -.02), (.58, -.10), (.40, -.52)], [(-.09, .14), (.09, .14), (0, -.04)], zigzag(-.70, .70, .18, .42, 5, .18)],
    "scowl": [[(-.62, -.44), (-.14, -.12), (-.20, .02), (-.52, -.06)], [(.62, -.44), (.14, -.12), (.20, .02), (.52, -.06)], zigzag(-.60, .60, .36, .66, 4, -.10, .30)],
    "gape": [[(-.46 + .16 * math.cos(a), -.22 + .21 * math.sin(a)) for a in (i * math.tau / 18 for i in range(18))], [(.46 + .16 * math.cos(a), -.22 + .21 * math.sin(a)) for a in (i * math.tau / 18 for i in range(18))],
             [(.20 * math.cos(a), .40 + .25 * math.sin(a)) for a in (i * math.tau / 18 for i in range(18))]],
}
for tag, r, face, seed in (("a", 13.5, "grin", 3), ("b", 10.5, "scowl", 5), ("c", 17.0, "grin", 8), ("d", 8.0, "gape", 12)):
    def stand(x, y, r=r, face=face, seed=seed):
        pipe(x - 60, y + S.R, 120)
        pumpkin(x, y, r, face, seed)
    part("halloween", "pumpkin_" + tag, int(r * 2 + 58), int(r * 2.1 + 44), int(r + 24), int(r * 2.1 + 16))(lambda x, y, draw=stand, r=r: draw(x + int(r + 24), y + int(r * 2.1 + 16)))


def candle(x, y, r, tall, seed):
    """A stub of a candle that has run down its own side and over the ledge."""
    dice = random.Random(seed)
    body = turned(x, y + 1.5, S.Z, [(0, r * 1.5), (.6, r * 1.35), (1.8, r * 1.05), (tall * .5, r), (tall - .8, r * .97), (tall, r * .82), (tall - .5, r * .5), (tall - .7, .001)], WAX, axis=Vector((0, 1, 0)), sides=48)
    rumpled(body, [(.5, 4), (.22, 1.5)])
    for i in range(5):
        a, long = math.radians(dice.uniform(10, 170)), dice.uniform(.35, 1.0) * tall
        px, pz = x + math.cos(a) * r * .98, S.Z + math.sin(a) * r * .98
        top = y + 1.5 - tall + dice.uniform(.2, 1.4)
        along(smooth_through([V(px, top, pz), V(px, top + long * .4, pz + .2), V(px, top + long * .8, pz + .3), V(px, top + long, pz + .2)], 14), lambda t: (.42 + .5 * t ** 3) / 100, WAX, 8, "run")
    flame_at = y + 1.5 - tall - .4
    along([V(x, flame_at + .9, S.Z), V(x + .1, flame_at - .4, S.Z), V(x + .35, flame_at - 1.5, S.Z)], lambda t: .0024, WICK, 6, "wick")
    turned(x + .2, flame_at - .3, S.Z + .3, [(0, .3), (.8, 1.05), (2.0, 1.35), (3.6, 1.05), (5.4, .55), (7.2, .18), (8.0, .001)], FLAME, axis=Vector((.02, 1, 0)), sides=20)
    shine(x + .2, flame_at - 3, S.Z + 5, "#ff9a35", .075, 1.4)


for tag, stubs in (("a", ((0, 2.6, 12, 3),)), ("b", ((-5, 2.7, 9, 7), (3.4, 2.4, 15, 9))), ("c", ((-8, 2.4, 13, 11), (0, 3.0, 8, 13), (7.6, 2.3, 17, 15)))):
    def burn(x, y, stubs=stubs):
        pipe(x - 50, y + S.R, 100)
        for px, r, tall, seed in stubs:
            candle(x + px, y, r, tall, seed)
    part("halloween", "candle_" + tag, 82, 66, 38, 40)(lambda x, y, draw=burn: draw(x + 38, y + 40))


@part("halloween", "hat", 84, 66, 32, 48)
def witch(x, y):
    """A tall felt hat, broken at its tip, on a wide brim; a band and a buckle."""
    x, y = x + 32, y + 48
    pts = smooth_through([V(x + px, y + py, pz) for px, py, pz in ((0, -3, 11), (.4, -10, 11.4), (1.6, -18, 12), (4.4, -26, 12.6), (9.6, -32, 13.2), (15.4, -33.6, 13.8), (19.6, -31.4, 14))], 60)
    body = along(pts, lambda t: (.115 * (1 - t) ** .92 + .008 + .006 * math.sin(t * 34) * max(0, .5 - abs(t - .55))), FELT, 72, "hat", squash=.80)
    rumpled(body, [(1.0, 8), (.5, 3.4)])
    band = along(smooth_through([V(x + .0, y - 3.4, 11.1), V(x + .2, y - 6.2, 11.2), V(x + .45, y - 9.0, 11.4)], 8), lambda t: .1165 - .0145 * t, BAND, 72, "band", squash=.82)
    rumpled(band, [(.35, 8)])
    rows = []
    for i in range(97):
        a = i * math.tau / 96
        lift = 1.6 * math.sin(a * 2 + .6) + .8 * math.sin(a * 3)
        rows.append([V(x + far * math.cos(a), y - 2.6 + (far - 11) / 15 * lift + .16 * abs(math.cos(a)) * (far - 11) / 4, 11 + far * .80 * math.sin(a)) for far in (9.5, 13, 17, 21, 25, 26.4)])
    brim = surface("brim", rows, FELT)
    rumpled(brim, [(.5, 7), (.2, 2.4)])
    m = brim.modifiers.new("Thick", "SOLIDIFY")
    m.thickness = .010
    for bx, by, bw, bh in ((-3.6, -9.6, 7.6, 1.5), (-3.6, -4.2, 7.6, 1.5), (-3.6, -9.6, 1.5, 6.9), (2.5, -9.6, 1.5, 6.9)):
        S.box(x + bx, y + by, bw, bh, 20.2, 21.4, BRASS, .4)


@part("halloween", "spider", 52, 50, 21, 20)
def spider(x, y):
    """A spider seen from above, on its thread, head down."""
    x, y, z = x + 21, y + 20, 8
    dice = random.Random(6)
    for cy, rx, ry, rz in ((-3.4, 4.3, 5.4, 4.0), (4.0, 2.7, 3.0, 2.4)):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1)
        roots = []
        for v in bm.verts:
            out = Vector((v.co.x / rx, v.co.y / ry, v.co.z / rz))
            v.co = V(x, y + cy, z) + Vector((v.co.x * rx, v.co.y * ry, v.co.z * rz)) / 100
            if v.co.z > z / 100 - .01 and dice.random() < .8:
                roots.append((v.co.copy(), out))
        S.add_mesh("body", bm, HIDE, 0, 2, 180)
        tufts(roots, 1.5, .07, HAIR, 3, .5, .1)
    for side in (-1, 1):
        for i, (a, up, reach) in enumerate(((-58, 5, 17), (-22, 6, 15.5), (16, 6, 15), (52, 5, 18))):
            a = math.radians(a)
            hip = Vector((x + side * 2.2, y + 3.2 + (i - 1.5) * 1.2, z + .6))
            knee = hip + Vector((side * math.cos(a) * reach * .45, math.sin(a) * reach * .45, up))
            shin = hip + Vector((side * math.cos(a) * reach * .84, math.sin(a) * reach * .80, 1.2))
            foot = hip + Vector((side * math.cos(a * 1.1) * reach, math.sin(a * 1.1) * reach + 1.4, -5))
            leg = smooth_through([V(*q) for q in (hip, knee, shin, foot)], 26)
            along(leg, lambda t: (.0072 * (1 - t) + .0026), HIDE, 8, "leg")
            tufts([(leg[j], Vector((dice.gauss(0, 1), dice.gauss(0, 1), dice.uniform(0, 1)))) for j in range(3, 25) for _ in range(5)], 1.0, .045, HAIR, i + 9, .4, .1)


def leaf(at, out, size, mat, dice):
    """A dry maple leaf: five points, curled, a stalk."""
    side, over = frame_at(out)
    turn = dice.uniform(0, math.tau)
    u, v = side * math.cos(turn) + over * math.sin(turn), over * math.cos(turn) - side * math.sin(turn)
    k, curl = size / 100, dice.uniform(.25, .7)
    outline = [(0, -.42), (.14, -.30), (.46, -.44), (.40, -.20), (.86, -.10), (.58, .10), (.70, .42), (.36, .34), (.28, .52), (.16, .46), (0, 1.0)]
    outline += [(-px, py) for px, py in outline[-2:0:-1]]
    bm = bmesh.new()
    P = lambda px, py: at + (u * px + v * py) * k * .5 + out * (k * .5 * curl * (px * px + .5 * py * py) + k * .05 * dice.uniform(-1, 1))
    hub = bm.verts.new(P(0, .05))
    rim = [bm.verts.new(P(*q)) for q in outline]
    for i in range(len(rim)):
        bm.faces.new((hub, rim[i], rim[(i + 1) % len(rim)]))
    ob = S.add_mesh("leaf", bm, mat, 0, 2, 180)
    m = ob.modifiers.new("Thick", "SOLIDIFY")
    m.thickness = .0016
    along([P(0, -.40), P(.03, -.62), P(.10, -.86)], lambda t: .0016, mat, 5, "stalk")


for tag, length, seed in (("a", 38, 3), ("b", 74, 8), ("c", 122, 13)):
    def fallen(x, y, length=length, seed=seed):
        """Dry leaves blown against a conduit."""
        dice = random.Random(seed)
        pipe(x - 24, y, length + 48)
        for i in range(int(length * .30)):
            px = x + length * min(1, max(0, .5 + dice.gauss(0, .26)))
            at, out = on_ledge(px, y, dice.triangular(35, 140, 82), dice.uniform(.5, 2.8))
            out = (out + Vector((dice.gauss(0, .5), dice.gauss(0, .35), dice.gauss(0, .5) + .5))).normalized()
            leaf(at, out, dice.uniform(6.5, 11), LEAF[dice.randrange(4)], dice)
    part("halloween", "leaves_" + tag, length + 32, 42, 10, 20)(lambda x, y, draw=fallen: draw(x + 10, y + 20))


def bat(x, y, beat):
    """A bat from before and below it, its wings at `beat` (-1 down, 1 up)."""
    z = 30
    for cy, rx, ry in ((0, 1.9, 3.4), (-3.4, 1.5, 1.6)):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=3, radius=1)
        for v in bm.verts:
            v.co = V(x, y + cy, z) + Vector((v.co.x * rx, v.co.y * ry, v.co.z * rx)) / 100
        S.add_mesh("body", bm, HIDE, 0, 2, 180)
    for side in (-1, 1):
        S.prism([(x + side * .5, y - 4.4), (x + side * 1.5, y - 4.0), (x + side * 1.35, y - 6.9)], z - .3, z + .3, HIDE)
        lift = lambda t: -beat * 9.5 * math.sin(min(1, t) * 1.45) + 2.2 * t * t
        wrist, tip = (8.4, .40), (20.5, 1.0)
        top = lambda t: (side * (1.2 + 19.3 * t), -1.6 - 2.6 * math.sin(math.pi * min(1, t / .42 * .5)) * (1 if t < .42 else 1 - (t - .42) / .58) + lift(t))
        rows, n = [], 40
        for i in range(n + 1):
            t = i / n
            px, py = top(t)
            # The trailing edge, scalloped between the fingers.
            deep = (7.4 * (1 - t) ** .62 + .2) * (1 - .34 * abs(math.sin(math.pi * (t * 3.6 + .1))))
            rows.append([V(x + px, y + py + deep * j / 5, z - 1.4 * math.sin(math.pi * j / 5) - 3 * t) for j in range(6)])
        surface("wing", rows, HIDE)
        for far in (.34, .58, .80, 1.0):
            a, b = top(.40), top(far)
            deep = 7.4 * (1 - far) ** .62 + .2
            along([V(x + a[0], y + a[1], z + .3), V(x + (a[0] + b[0]) / 2, y + (a[1] + b[1]) / 2 + deep * .3, z + .2), V(x + b[0], y + b[1] + deep * .9, z - 2.4)], lambda t: (.0040 - .002 * t), HIDE, 6, "finger")
        along([V(x + side * 1.2, y - 1.6 + lift(0), z), V(x + top(.2)[0], y + top(.2)[1], z), V(x + top(.42)[0], y + top(.42)[1], z)], lambda t: .0058, HIDE, 6, "arm")


for i, beat in enumerate((1.0, .55, 0.0, -.55, -.9)):
    part("halloween", "bat_" + str(i), 50, 40, 24, 21)(lambda x, y, beat=beat: bat(x + 24, y + 21, beat))


# ---------------------------------------------------------------------- the logo, dressed

def placed(draw, x, y, z=0.0, k=1.0, turn=0.0):
    """What `draw(0, 0)` makes, put at x, y, z (points), `k` times as large and turned (degrees, clockwise); its lamps with
    it, as bright for their size."""
    before = set(bpy.data.objects)
    draw(0, 0)
    bpy.context.view_layer.update()
    m = Matrix.Translation(V(x, y, z)) @ Matrix.Rotation(math.radians(-turn), 4, "Z") @ Matrix.Scale(k, 4)
    lights = dict(SHINES)
    new = [ob for ob in bpy.data.objects if ob not in before]
    for ob in new:
        ob.matrix_world = m @ ob.matrix_world
        if ob in lights:
            ob.data.shadow_soft_size *= k
            SHINES[[l for l, _ in SHINES].index(ob)] = (ob, lights[ob] * k * k)
    return new


def bulb(colour):
    """A lamp hanging from where its cable goes through it, without anything behind it."""
    return lambda x, y: lamp(colour)(x, y)


def swag(a, b, sag, n=24):
    """A cable's way from a to b, `sag` lower in its middle: places along it, as far from each other."""
    pts = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t + sag * 4 * t * (1 - t)) for t in (i / n for i in range(n + 1))]
    return pts


class Page:
    """The logo's letters as `letters.py` has them, on the page they stand on: what the season is hung on."""

    def __init__(self, words, matter):
        self.blocks = {}
        for name, (text, x, y, h, gap, wide, z0, z1) in words.items():
            across = LETTERS.layout(text, h=h, gap=gap)[1]
            outlines, _ = LETTERS.layout(text, x, y, h, gap, wide / across)
            self.blocks[name] = [self.block(polys, z0, z1, matter) for polys in outlines if polys]

    def block(self, polys, z0, z1, matter):
        """A letter: its outline and its holes, from z0 up to z1."""
        c = bpy.data.curves.new("letter", "CURVE")
        c.dimensions, c.fill_mode, c.extrude = "2D", "BOTH", (z1 - z0) / 200
        for poly in polys:
            line = c.splines.new("POLY")
            line.points.add(len(poly) - 1)
            line.use_cyclic_u = True
            for q, (x, y) in zip(line.points, poly):
                v = V(x, y)
                q.co = (v.x, v.y, 0, 1)
        ob = bpy.data.objects.new("letter", c)
        bpy.context.scene.collection.objects.link(ob)
        ob.location = (0, 0, (z0 + z1) / 200)
        bpy.context.view_layer.update()
        me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        me.transform(ob.matrix_world)
        bpy.data.objects.remove(ob)
        ob = bpy.data.objects.new("letter", me)
        bpy.context.scene.collection.objects.link(ob)
        me.materials.clear()
        me.materials.append(matter)
        return behind(ob)


# The great logo's page (tools/branding/render.py): its middle is where the eye looks. Lengths are its points.
GREAT = {"REBORN": ("REBORN", 190 - 800, 306 - 450, 336, 11, 1220, -230, 0), "small": ("TOTAL ANNIHILATION", 285 - 800, 178 - 450, 76, 74, 1030, -16, 34)}
# What its pictures show of that page: left, top, right, bottom.
GREAT_SHOWN = (130, 40, 1550, 830)
# The flat cut (tools/branding/logo.py: `lockup`): 246 points wide, its letters from its upper left corner on.
FLAT_SHOWN = (-18, -24, 264, 110)


def flat_words():
    k, small = 246 / LETTERS.layout("REBORN", gap=11)[1], 246 / LETTERS.layout("TOTAL ANNIHILATION", gap=62)[1]
    top = 200 * small + 200 * k * .1125
    return {"REBORN": ("REBORN", 0, top, 200 * k, 11, 246, 0, 6), "small": ("TOTAL ANNIHILATION", 0, 0, 200 * small, 62, 246, 0, 5)}, top, 200 * k


def great_christmas(page):
    P = lambda x, y: (x - 800, y - 450)
    settle(page.blocks["REBORN"], -616, 372, 19, 5, [(.0, .118), (.135, .30), (.335, .51), (.53, .66), (.685, .985)], z0=-62, z1=1, step=2.0, voxel=1.5, lip=4.2, ends=(20, 26))
    settle(page.blocks["small"], -520, 520, 8, 9, [(.0, .16), (.22, .40), (.43, .62), (.68, .81), (.86, 1.0)], z0=-14, z1=35, step=1.2, voxel=.9, lip=1.8, ends=(8, 10))
    # Ice under the letters' arms and along their feet.
    for x, y, long, most, seed in ((190, 641, 66, 34, 3), (400, 641, 150, 46, 5), (583, 641, 170, 40, 8), (832, 641, 110, 30, 11), (1004, 641, 68, 38, 14), (476, 365, 66, 30, 17), (476, 497, 76, 34, 19)):
        placed(lambda _x, _y, long=long, most=most, seed=seed: fringe(0, 0, long / 3, seed, most / 3, 0), *P(x, y), -14, 3)
    # Lamps on a cable, from letter to letter.
    anchors = [(196, 314), (418, 316), (640, 314), (842, 316), (1060, 314), (1206, 330)]
    colours, k = ("warm", "red", "green", "blue", "amber"), 0
    for i, (a, b) in enumerate(zip(anchors, anchors[1:])):
        way = swag(a, b, 58 - 5 * (i % 2), 60)
        along([V(px - 800, py - 450, 9) for px, py in way], lambda t: .020, RUBBER, 8, "cable")
        n = max(3, round((b[0] - a[0]) / 44))
        for j in range(n):
            px, py = way[round((j + .5) / n * 60)]
            placed(bulb(colours[k % 5]), px - 800, py - 450, 9 - 11 * 2.5, 2.5, random.Random(k).uniform(-9, 9))
            k += 1
    placed(lambda x, y: hat(x, y), 290 - 800, 180 - 450, -14, 2.8, -11)


def great_newyear(page):
    P = lambda x, y: (x - 800, y - 450)
    dice = random.Random(4)
    bpy.context.view_layer.update()
    # Foil on every ledge.
    for name, many, size, z in (("REBORN", 620, 13, (-46, 2)), ("small", 200, 8, (-12, 34))):
        for ob in page.blocks[name]:
            xs = [v.co.x * 100 for v in ob.data.vertices]
            top = max(v.co.y * 100 for v in ob.data.vertices)
            for _ in range(int(many * (max(xs) - min(xs)) / 1150)):
                px = dice.uniform(min(xs), max(xs))
                if name == "REBORN" and px > 385:
                    continue
                at = Vector((px, top + abs(dice.gauss(0, size * .45)), dice.uniform(*z))) / 100
                scrap(at, size * dice.uniform(.8, 1.3), FOIL[dice.choice((0, 0, 1, 1, 2, 2, 3, 4))], dice, Vector((dice.gauss(0, .5), 1, dice.gauss(.6, .5))))
    # Tinsel from letter to letter, and warm lamps on it.
    anchors, k = [(196, 316), (418, 318), (640, 316), (842, 318), (1060, 316), (1206, 334)], 0
    for i, (a, b) in enumerate(zip(anchors, anchors[1:])):
        way = swag(a, b, 62 - 6 * (i % 2), 60)
        length = sum(math.dist(p_, q) for p_, q in zip(way, way[1:]))
        n = round(length / 46)
        for j in range(n):
            at = (j + .5) / n * 60
            px, py = way[int(at)]
            qx, qy = way[min(60, int(at) + 1)]
            tag = "abc"[(i + j) % 3]
            draw, ax, ay = SEASONS["newyear"]["tinsel_" + tag][4], *SEASONS["newyear"]["tinsel_" + tag][2:4]
            placed(lambda x, y: draw(x - ax, y - ay), px - 800, py - 450, 0, 1.9, math.degrees(math.atan2(qy - py, qx - px)))
        for j in range(max(2, round((b[0] - a[0]) / 74))):
            m = max(2, round((b[0] - a[0]) / 74))
            px, py = way[round((j + .5) / m * 60)]
            placed(bulb("warm"), px - 800, py - 450, 14 - 11 * 2.4, 2.4, dice.uniform(-8, 8))


def great_halloween(page):
    P = lambda x, y: (x - 800, y - 450)
    # Candles in the letters' openings, a pumpkin on the E's lower arm, webs in its corners.
    def stubs(*of):
        return lambda x, y: [candle(x + px, y, r, tall, seed) for px, r, tall, seed in of]
    placed(stubs((-3.2, 2.6, 13, 3), (4.0, 2.4, 9, 5)), *P(286, 453), -62, 3.0)
    placed(stubs((0, 3.4, 12, 7)), *P(679, 446), -62, 3.0)
    placed(stubs((-3.6, 2.4, 11, 9), (3.4, 2.7, 17, 11)), *P(679, 586), -62, 3.0)
    placed(stubs((-3.4, 2.5, 26, 13), (3.4, 2.6, 17, 15)), *P(888, 586), -62, 3.0)
    placed(stubs((-.6, 3.2, 15, 17)), *P(1097, 453), -62, 3.0)
    placed(lambda x, y: pumpkin(x, y, 13.5, "grin", 3), *P(520, 582), -58, 2.75)
    placed(lambda x, y: web(x, y, 24, 24, 21, 1, 7, 7, 0), *P(474, 366), -8, 3.0)
    placed(lambda x, y: web(x, y, 30, 40, 5, -1, 8, 9, 0), *P(1001, 330), -30, 3.0)
    placed(lambda x, y: witch(x - 32, y - 48), 294 - 800, 178 - 450, -10, 2.7, -10)


def flat_christmas(page, top, high):
    settle(page.blocks["REBORN"], -2, 198, 3.6, 5, [(.0, .16), (.18, .40), (.44, .64), (.70, .98)], z0=0, z1=7, step=.5, voxel=.40, lip=.9, ends=(4, 5))
    settle(page.blocks["small"], -1, 247, 1.7, 9, [(.08, .24), (.30, .44), (.52, .70), (.78, .97)], z0=0, z1=6, step=.4, voxel=.30, lip=.4, ends=(2, 3))
    placed(lambda x, y: hat(x, y), 3.6, 1.6, -4, .66, -11)


def flat_newyear(page, top, high):
    dice, k = random.Random(9), 0
    anchors = [(1, top + 1.6), (47, top + 2.2), (92, top + 1.6), (133, top + 2.2), (176, top + 1.8), (206, top + 5)]
    for i, (a, b) in enumerate(zip(anchors, anchors[1:])):
        way = swag(a, b, 11.5 - 1.4 * (i % 2), 60)
        n = round(sum(math.dist(p_, q) for p_, q in zip(way, way[1:])) / 9.2)
        for j in range(n):
            at = (j + .5) / n * 60
            (px, py), (qx, qy) = way[int(at)], way[min(60, int(at) + 1)]
            draw, ax, ay = SEASONS["newyear"]["tinsel_" + "abc"[(i + j) % 3]][4], *SEASONS["newyear"]["tinsel_" + "abc"[(i + j) % 3]][2:4]
            placed(lambda x, y: draw(x - ax, y - ay), px, py, 4.5, .38, math.degrees(math.atan2(qy - py, qx - px)))
        for t in (.24, .76) if i % 2 else (.18, .5, .82):
            px, py = way[round(t * 60)]
            placed(bulb("warm"), px, py, 5, .52, dice.uniform(-8, 8))


def flat_halloween(page, top, high):
    k = high / 200
    x = lambda letter, px: (sum(LETTERS.L[c][0] + 11 for c in "REBORN"[:letter]) + px) * k
    placed(lambda _x, _y: (candle(-3.1, 0, 2.5, 30, 13), candle(3.1, 0, 2.5, 19, 15)), x(3, 53), top + 167 * k + .4, -2.6, .56)
    for letter, foot in ((0, 88), (2, 84), (2, 167), (4, 88)):
        placed(lambda _x, _y, s=letter + foot: candle(0, 0, 3.2, 12, s), x(letter, 54), top + foot * k + .4, -2.6, .56)
    for ob in placed(lambda _x, _y: web(0, 0, 40, 36, 21, -1, 7, 8, 0), 246, top + .5, 6.4, 1.0):
        ob.visible_shadow = False
    placed(lambda _x, _y: witch(-32, -48), 4.6, 1.6, -4, .60, -11)


def dressed(s, season, great, out, samples):
    """The season's dressing of the logo, seen as the logo itself is: `<great|flat>_<season>.png`, and `_light` by its lamps
    alone."""
    matter = plain("armour", "#c9c7ae", .34, .82)
    if great:
        page = Page(GREAT, matter)
        globals()["great_" + season](page)
        R.light(True, ())
        eye = R.camera(samples, 0)
        eye.data.type, eye.data.lens, eye.data.sensor_width = "PERSP", 40, 36
        eye.location = (0, 0, 40 / 36 * 16)
        s.render.resolution_x, s.render.resolution_y = 2400, 1350
        s.view_settings.look = "None"
        exposure = -.35
    else:
        words, top, high = flat_words()
        page = Page(words, matter)
        globals()["flat_" + season](page, top, high)
        S.lights(260, 110)
        x0, y0, x1, y1 = FLAT_SHOWN
        cam = bpy.data.cameras.new("Eye")
        eye = bpy.data.objects.new("Eye", cam)
        s.collection.objects.link(eye)
        cam.type, cam.clip_end, cam.ortho_scale = "ORTHO", 60, max(x1 - x0, y1 - y0) / 100
        eye.location = V((x0 + x1) / 2, (y0 + y1) / 2, 2000)
        s.camera = eye
        s.render.resolution_x, s.render.resolution_y = (x1 - x0) * S.SCALE, (y1 - y0) * S.SCALE
        s.cycles.samples = samples
        exposure = .45
    s.render.film_transparent = True
    s.view_settings.view_transform, s.view_settings.exposure = "Standard", exposure
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    name = ("great_" if great else "flat_") + season
    s.render.filepath = os.path.join(out, name + ".png")
    bpy.ops.render.render(write_still=True)
    if SHINES:
        by_their_own_light(s, os.path.join(out, name + "_light.png"))
    print("DRESSED", name, flush=True)


# ------------------------------------------------------------------------- the pictures

def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--season", required=True, choices=sorted(SEASONS))
    ask.add_argument("--out", required=True)
    ask.add_argument("--samples", type=int, default=256)
    ask.add_argument("--only", default="")
    ask.add_argument("--show", action="store_true")
    ask.add_argument("--logo", choices=("great", "flat"), help="the logo in that season's dress, in place of the sheet")
    a = ask.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    global SHOW, SNOW, ICE, RUBBER, GLASS, WOOL, FUR, FIR, TWIG, BERRY, CHROME, BRASS
    global FOIL, FLAG, THREAD, SKIN, FLESH, STALK, WAX, WICK, FLAME, FELT, BAND, LEAF, HIDE, HAIR, LAID, SCREEN
    SHOW = a.show
    s = S.scene(a.samples)
    SNOW, ICE = snow_stuff(), ice_stuff()
    LAID = snow_stuff("laid", "#ccd8e6", "#91a5bd", .06)
    SCREEN = plain("screen", "#050805", .18, own=("#22351f", .05))
    RUBBER = plain("rubber", "#15161a", .55, own=("#8fa4b8", .02))
    GLASS = {name: bulb_glass(name, COLOURS[name], hot) for name, hot in (("warm", "#fff0cf"), ("red", "#ff9a86"), ("green", "#c4ffc0"), ("blue", "#a9d0ff"), ("amber", "#ffdc9a"))}
    WOOL, FUR = cloth("wool", "#b5191b", "#6e0c10"), plain("fur", "#eef2f6", .9, own=("#cfe2f5", .10))
    FIR = [plain("fir" + str(i), c, .55, own=(c, .16)) for i, c in enumerate(("#1d4a26", "#2c6231", "#17402c"))]
    TWIG, BERRY = plain("twig", "#3a2a1c", .8), plain("berry", "#b30d12", .22, coat=1.0, own=("#ff2a1c", .05))
    CHROME, BRASS = plain("chrome", "#dfe6ec", .10, 1.0), S.steel("brass", "#c09a58", "#5a4320", .30)
    FOIL = [plain("foil" + str(i), c, .24, .9, own=(c, .26)) for i, c in enumerate(("#e9eef4", "#9fc3e8", "#f0c56a", "#e2554a", "#5fd08a"))]
    FLAG = {n: cloth("flag" + n, c, d, 320) for n, c, d in (("red", "#ac3527", "#66170f"), ("blue", "#3f5fae", "#1e3068"), ("white", "#cfcdbc", "#7f7e73"), ("yellow", "#c39c3c", "#735718"), ("green", "#477f50", "#22442a"))}
    THREAD = plain("thread", "#c4ccd2", .6, own=("#c9d4dc", .34))
    SKIN, FLESH, STALK = rind(), plain("flesh", "#e2933c", .6), plain("stalk", "#5f6434", .75, own=("#5f6434", .06))
    WAX, WICK, FLAME = plain("wax", "#ded3b4", .42, own=("#ded3b4", .05)), plain("wick", "#151210", .9), flame_stuff("flame", "#ff7a14", "#fff0c0", 1.35)
    FELT, BAND = cloth("felt", "#7a63a2", "#3f2d5a"), cloth("band", "#d0691b", "#7d3809")
    LEAF = [plain("leaf" + str(i), c, .72, own=(c, .08)) for i, c in enumerate(("#a8481a", "#c07f24", "#7d2f16", "#8c6a25"))]
    HIDE, HAIR = plain("hide", "#34323f", .5, own=("#6a7894", .16)), plain("hair", "#1c1712", .7, own=("#5a5044", .06))
    if a.logo:
        dressed(s, a.season, a.logo == "great", os.path.abspath(a.out), a.samples)
        return
    parts = SEASONS[a.season]
    names = [n for n in parts if not a.only or n in a.only.split(",")]
    S.sheet(s, parts, names, os.path.abspath(a.out), a.season, cut=False)
    if SHINES:
        by_their_own_light(s, os.path.join(os.path.abspath(a.out), a.season + "_light.png"))


def by_their_own_light(s, path):
    """The same once more with the lamps lit and every other light put out: what they add to the picture. The wall and the
    steelwork behind take their light as the hall's own do."""
    lamps = dict(SHINES)
    for ob in list(bpy.data.objects):
        if ob.type == "LIGHT" and ob in lamps:
            ob.data.energy = lamps[ob]
        elif ob.type == "LIGHT":
            ob.hide_render = True
        elif ob.is_shadow_catcher:
            ob.is_shadow_catcher = False
    for m in bpy.data.materials:
        for node in m.node_tree.nodes if m.node_tree else []:
            if node.type == "BSDF_PRINCIPLED" and not any(node.inputs["Emission Strength"] == socket for socket, _ in LAMPS):
                for link in list(node.inputs["Emission Strength"].links):
                    m.node_tree.links.remove(link)
                node.inputs["Emission Strength"].default_value = 0.0
    for socket, power in LAMPS:
        socket.default_value = power
    s.world.node_tree.nodes.clear() if s.world.node_tree else None
    s.world.color = (0, 0, 0)
    s.render.film_transparent = False
    s.view_settings.exposure = 0
    s.render.image_settings.color_mode = "RGB"
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
