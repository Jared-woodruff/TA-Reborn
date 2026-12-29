"""TA Reborn's logo and emblem as they stand on everything large: modelled, lit and rendered here, original from the
letters (letters.py) to the last bolt. Run in Blender:

    python tools/branding/logo.py armour <work>        # the metal the letters are cut from, first
    "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b --factory-startup \
        -P tools/branding/render.py -- --work <work> [--only rebuilt,begun,emblem] [--samples 256]

`--work` is a folder given whole (Blender reads a relative one from the drive's root). It writes there:

- `rebuilt.png`: the logo. A plate that was blown apart, REBORN across it in armour, the nanolathe at work on its
  last letter and on the plate;
- `begun.png`: the same before any of it is built, all of it still the nanolathe's lattice. The game's loading
  screens build the one out of the other;
- `emblem.png`: a six-sided plate, bolted at its corners, with two chevrons, the peak of the upper one being built.

Then `python tools/branding/logo.py pack <work>` and `python tools/branding/emblem.py --render <work>/emblem.png`.

Coordinates are points on a page of 1600 x 900 seen from straight above: x to the right, y down, z towards the eye."""
import argparse
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Vector, noise

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import letters  # noqa: E402

CW, CH = 1600, 900


def V(x, y, z=0.0):
    return Vector(((x - CW / 2) / 100, (CH / 2 - y) / 100, z / 100))


def fresh():
    """An empty scene, rendered by Cycles on the graphics card where there is one."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    known = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
        try:
            known.compute_device_type = kind
        except TypeError:
            continue
        known.refresh_devices()
        if any(d.type == kind for d in known.devices):
            for d in known.devices:
                d.use = d.type == kind
            s.cycles.device = "GPU"
            break
    s.cycles.use_denoising = True
    s.cycles.denoiser = "OPENIMAGEDENOISE"
    s.cycles.use_adaptive_sampling = True
    s.cycles.adaptive_threshold = 0.015
    s.world = bpy.data.worlds.new("World")
    s.render.film_transparent = True
    return s


# ---------------------------------------------------------------------------- shapes

def add(name, bm, mat, bevel=0.0, segments=2, smooth=False):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    if mat is not None:
        me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = smooth
    if bevel > 0:
        m = ob.modifiers.new("Bevel", "BEVEL")
        m.width, m.segments, m.limit_method, m.angle_limit = bevel / 100, segments, "ANGLE", math.radians(25)
    return ob


def rounded(ob, angle=40):
    """Smooth but for its sharper edges."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    for f in bm.faces:
        f.smooth = True
    for e in bm.edges:
        e.smooth = len(e.link_faces) == 2 and e.calc_face_angle(0) < math.radians(angle)
    bm.to_mesh(ob.data)
    bm.free()
    return ob


def prism(points, z0, z1, mat, bevel=0.0, segments=2):
    """A plate: a polygon (points, in order round) from z0 up to z1."""
    bm = bmesh.new()
    lo = [bm.verts.new(V(x, y, z0)) for x, y in points]
    hi = [bm.verts.new(V(x, y, z1)) for x, y in points]
    n = len(points)
    bm.faces.new(hi)
    bm.faces.new(list(reversed(lo)))
    for i in range(n):
        bm.faces.new((lo[i], lo[(i + 1) % n], hi[(i + 1) % n], hi[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add("plate", bm, mat, bevel, segments)


def ring(outer, inner, z0, z1, mat, bevel):
    """A plate with a hole: both polygons with as many corners, in the same order."""
    bm = bmesh.new()
    n = len(outer)
    ol, oh, il, ih = ([bm.verts.new(V(x, y, z)) for x, y in pts] for pts, z in ((outer, z0), (outer, z1), (inner, z0), (inner, z1)))
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((oh[i], oh[j], ih[j], ih[i]))
        bm.faces.new((ol[j], ol[i], il[i], il[j]))
        bm.faces.new((ol[i], ol[j], oh[j], oh[i]))
        bm.faces.new((il[j], il[i], ih[i], ih[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add("ring", bm, mat, bevel, 1)


def bolt(x, y, r, z, mat, turn=None):
    """A hexagon-headed bolt on its washer."""
    t = turn if turn is not None else (x * 12.9 + y * 7.3) % 1.05
    around = lambda r, sides, turn: [(x + r * math.cos(turn + i * math.tau / sides), y + r * math.sin(turn + i * math.tau / sides)) for i in range(sides)]
    rounded(prism(around(r * 1.32, 32, 0.0), z, z + r * .22, mat, r * .06))
    prism(around(r, 6, t), z + r * .2, z + r * .85, mat, r * .12)


def pipe(a, b, r, z, mat):
    A, B = V(a[0], a[1], z), V(b[0], b[1], z)
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=28, radius1=r / 100, radius2=r / 100, depth=(B - A).length)
    turn = Vector((0, 0, 1)).rotation_difference((B - A).normalized())
    for v in bm.verts:
        v.co = turn @ v.co + (A + B) / 2
    return rounded(add("pipe", bm, mat))


# ------------------------------------------------------------------------- materials

def srgb(c):
    """'#rrggbb' as linear light."""
    c = c.lstrip("#")
    v = [int(c[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in v) + (1.0,)


class Nodes:
    """A small shorthand for shader node trees."""

    def __init__(self, name):
        self.mat = bpy.data.materials.new(name)
        self.mat.use_nodes = True
        self.t = self.mat.node_tree
        self.t.nodes.clear()

    def new(self, kind):
        return self.t.nodes.new(kind)

    def put(self, sock, v):
        if hasattr(v, "links") and hasattr(v, "node"):
            self.t.links.new(v, sock)
        else:
            sock.default_value = v

    def math(self, op, a, b, clamp=False):
        n = self.new("ShaderNodeMath")
        n.operation, n.use_clamp = op, clamp
        self.put(n.inputs[0], a)
        self.put(n.inputs[1], b)
        return n.outputs[0]

    def mix(self, f, a, b, blend="MIX"):
        n = self.new("ShaderNodeMix")
        n.data_type, n.blend_type, n.clamp_factor = "RGBA", blend, True
        self.put(n.inputs[0], f)
        self.put(n.inputs[6], a)
        self.put(n.inputs[7], b)
        return n.outputs[2]

    def ramp(self, f, stops):
        n = self.new("ShaderNodeValToRGB")
        self.put(n.inputs[0], f)
        steps = n.color_ramp.elements
        while len(steps) > 1:
            steps.remove(steps[-1])
        steps[0].position, steps[0].color = stops[0][0], srgb(stops[0][1])
        for at, c in stops[1:]:
            steps.new(at).color = srgb(c)
        return n.outputs[0]

    def noise(self, coord, scale, detail=6, rough=.6):
        n = self.new("ShaderNodeTexNoise")
        self.put(n.inputs["Vector"], coord)
        n.inputs["Scale"].default_value, n.inputs["Detail"].default_value, n.inputs["Roughness"].default_value = scale, detail, rough
        return n.outputs[0]

    def scaled(self, coord, sx, sy):
        n = self.new("ShaderNodeMapping")
        self.put(n.inputs[0], coord)
        n.inputs["Scale"].default_value = (sx, sy, 1.0)
        return n.outputs[0]

    def coord(self):
        return self.new("ShaderNodeNewGeometry").outputs["Position"]

    def image(self, path, data=False):
        """A picture laid over the whole page."""
        n = self.new("ShaderNodeTexImage")
        n.image = bpy.data.images.load(path, check_existing=True)
        if data:
            n.image.colorspace_settings.name = "Non-Color"
        n.interpolation, n.extension = "Cubic", "EXTEND"
        m = self.new("ShaderNodeMapping")
        self.put(m.inputs[0], self.coord())
        m.inputs["Location"].default_value = (.5, .5, 0)
        m.inputs["Scale"].default_value = (100 / CW, 100 / CH, 1)
        self.put(n.inputs[0], m.outputs[0])
        return n.outputs[0]

    def edges(self, radius):
        """1 along edges that stand proud, 0 on the flat: where paint wears off first."""
        b = self.new("ShaderNodeBevel")
        b.samples, b.inputs[0].default_value = 6, radius / 100
        d = self.new("ShaderNodeVectorMath")
        d.operation = "DOT_PRODUCT"
        self.put(d.inputs[0], b.outputs[0])
        self.put(d.inputs[1], self.new("ShaderNodeNewGeometry").outputs["Normal"])
        return self.math("SUBTRACT", 1.0, d.outputs["Value"], clamp=True)

    def ao(self, distance):
        n = self.new("ShaderNodeAmbientOcclusion")
        n.samples, n.inputs["Distance"].default_value = 6, distance / 100
        return n.outputs["AO"]

    def bump(self, height, strength, distance):
        n = self.new("ShaderNodeBump")
        n.inputs["Strength"].default_value, n.inputs["Distance"].default_value = strength, distance / 100
        self.put(n.inputs["Height"], height)
        return n.outputs[0]

    def out(self, shader):
        self.put(self.new("ShaderNodeOutputMaterial").inputs[0], shader)
        return self.mat

    def finish(self, color, rough, metal, normal=None):
        b = self.new("ShaderNodeBsdfPrincipled")
        self.put(b.inputs["Base Color"], color)
        self.put(b.inputs["Roughness"], rough)
        self.put(b.inputs["Metallic"], metal)
        if normal is not None:
            self.put(b.inputs["Normal"], normal)
        return self.out(b.outputs[0])

    def light(self, color, strength, there=1.0):
        """Light of its own, only so much of it `there`."""
        e = self.new("ShaderNodeEmission")
        e.inputs[0].default_value, e.inputs[1].default_value = srgb(color), strength
        if there >= 1.0:
            return self.out(e.outputs[0])
        mix = self.new("ShaderNodeMixShader")
        mix.inputs[0].default_value = there
        self.put(mix.inputs[1], self.new("ShaderNodeBsdfTransparent").outputs[0])
        self.put(mix.inputs[2], e.outputs[0])
        return self.out(mix.outputs[0])


class Stuff:
    """What everything is made of."""

    def __init__(self, work):
        self.slab = self.armour("armour", work)
        self.small = self.armour("small", None)
        self.torn = self.blown()
        self.steel = self.metal("steel", "#a3adb3", "#4a5157")
        self.pale = self.metal("pale", "#c3ccd2", "#6a737b", .27, 1.5)
        self.bar = self.metal("bar", "#8b949a", "#3b4147", .38)
        self.gun = self.metal("gun", "#5c6d7d", "#141a22", .35)
        n = Nodes("pipe")
        self.pipe = n.finish(n.ramp(n.noise(n.scaled(n.coord(), 6, 1.2), 2, 8, .7), [(.3, "#2d2618"), (.6, "#84765a"), (.8, "#b3a689")]), .5, .5)
        n = Nodes("glass")
        self.glass = n.finish(srgb("#041006"), .35, 0.0)
        # The nanolathe's: its lines, where metal is being laid, what is a little of it only.
        self.nano = Nodes("nano").light("#35ff4a", 1.35)
        self.hot = Nodes("hot").light("#b8ffb0", 3.2)
        self.dim = Nodes("dim").light("#25c838", .8)
        self.ghost = Nodes("ghost").light("#1fd83a", 1.0, .11)
        self.faint = Nodes("faint").light("#14a528", .8, .045)

    def armour(self, name, work):
        """The letters' plate; with a `work` folder its seams and scratches from the pictures there."""
        n = Nodes(name)
        p = n.coord()
        if work:
            c, h = n.image(os.path.join(work, "armour.png")), n.image(os.path.join(work, "armour_height.png"), data=True)
        else:
            c, h = n.ramp(n.noise(p, 2.2, 8, .7), [(.3, "#8d8c78"), (.55, "#cfcdb2"), (.75, "#f4f3e2")]), None
        lift = 1.32 if work else 1.30
        sep = n.new("ShaderNodeSeparateXYZ")
        n.put(sep.inputs[0], n.new("ShaderNodeNewGeometry").outputs["Normal"])
        side = n.math("LESS_THAN", sep.outputs["Z"], .35)
        fine, blot = n.noise(p, 9, 7, .72), n.noise(p, 1.7, 7, .66)
        col = n.mix(1.0, c, (lift, lift, lift, 1), "MULTIPLY")
        col = n.mix(n.math("MULTIPLY", n.edges(1.7), 2.6, clamp=True), col, srgb("#fdfbe9"))
        col = n.mix(side, col, n.ramp(fine, [(.3, "#141b26"), (.55, "#36465c"), (.75, "#7288a2")]))
        rough = n.math("ADD", .20, n.math("MULTIPLY", blot, .30))
        return n.finish(col, rough, n.math("ADD", .78, n.math("MULTIPLY", side, .2)), n.bump(h, 1.0, 14.0) if work else n.bump(fine, .12, 1.0))

    def blown(self):
        n = Nodes("torn")
        p = n.coord()
        blot, fine = n.noise(p, 1.4, 9, .66), n.noise(n.scaled(p, 34, 1.6), 2, 5, .7)
        col = n.ramp(blot, [(.28, "#26374b"), (.50, "#7a94ad"), (.72, "#d3e2ee")])
        col = n.mix(n.math("MULTIPLY", n.edges(1.6), 2.0, clamp=True), col, srgb("#eef6fc"))
        return n.finish(col, n.math("ADD", .22, n.math("MULTIPLY", fine, .26)), 1.0, n.bump(n.math("ADD", blot, n.math("MULTIPLY", fine, .1)), .30, 5))

    def metal(self, name, base, dark, rough=.34, wear=1.0):
        n = Nodes(name)
        p = n.coord()
        streak = n.math("ADD", n.math("MULTIPLY", n.noise(n.scaled(p, 26, 2.2), 3, 6, .7), .5), n.math("MULTIPLY", n.noise(n.scaled(p, 2.2, 26), 3, 6, .7), .5))
        blot = n.noise(p, 5.5, 8, .68)
        f = n.math("SUBTRACT", n.math("ADD", n.math("MULTIPLY", streak, .9), n.math("MULTIPLY", blot, .7)), .34)
        col = n.mix(f, srgb(dark), srgb(base))
        col = n.mix(n.math("SUBTRACT", 1.0, n.ao(9)), col, srgb("#0c0b0a"))
        col = n.mix(n.math("MULTIPLY", n.edges(1.4), 3.0 * wear, clamp=True), col, srgb("#cfd9e0"))
        return n.finish(col, n.math("ADD", rough, n.math("MULTIPLY", blot, .22)), 1.0, n.bump(n.math("ADD", streak, blot), .12, .8))


# --------------------------------------------------------------- whole, or still being built

def block(polys, z1, depth, bevel):
    """A mesh of a letter (its outline and its holes), `depth` deep under z1."""
    c = bpy.data.curves.new("block", "CURVE")
    c.dimensions, c.fill_mode, c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = "2D", "BOTH", depth / 200, bevel / 100, 0, -bevel / 100
    for poly in polys:
        line = c.splines.new("POLY")
        line.points.add(len(poly) - 1)
        line.use_cyclic_u = True
        for q, (x, y) in zip(line.points, poly):
            v = V(x, y)
            q.co = (v.x, v.y, 0, 1)
    ob = bpy.data.objects.new("block", c)
    bpy.context.scene.collection.objects.link(ob)
    ob.location = (0, 0, (z1 - depth / 2) / 100)
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    me.transform(ob.matrix_world)
    bpy.data.objects.remove(ob)
    return me


def show(me, *mats):
    ob = bpy.data.objects.new("shown", me)
    bpy.context.scene.collection.objects.link(ob)
    me.materials.clear()
    for mat in mats:
        me.materials.append(mat)
    return ob


def lattice(ob, thick, mat):
    """Nothing left of it but its edges, as lines of light."""
    ob.data.materials.clear()
    ob.data.materials.append(mat)
    m = ob.modifiers.new("Wire", "WIREFRAME")
    m.thickness, m.use_even_offset, m.use_replace, m.use_boundary = thick, False, True, True
    ob.visible_shadow = False


def slab(polys, z1, depth, bevel, stuff, plane=None, cell=26, mat=None):
    """A letter or a chevron: steel; with a `plane` (a point of it, which way is not built yet) steel on this side of
    that, and beyond it the lattice, its lines `cell` points apart."""
    mat = mat or stuff.slab
    me = block(polys, z1, depth, bevel)
    if plane is None:
        show(me, mat)
        return
    co, no = plane
    away = [(v.co - co).dot(no) for v in me.vertices]
    if max(away) <= 0:
        show(me, mat)
        return
    if min(away) < 0:
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
        r = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=co, plane_no=no, clear_outer=True)
        rim = [e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
        for f in bmesh.ops.holes_fill(bm, edges=rim)["faces"]:
            f.material_index = 1
        built = bpy.data.meshes.new("built")
        bm.to_mesh(built)
        lines = [(e.verts[0].co.copy(), e.verts[1].co.copy()) for e in rim if e.is_valid]
        bm.free()
        ob = show(built, mat, stuff.hot)
        for f in ob.data.polygons:
            f.material_index = min(f.material_index, 1)
        for A, B in lines:
            if (B - A).length < 1e-4:
                continue
            bm = bmesh.new()
            bmesh.ops.create_cone(bm, cap_ends=True, segments=8, radius1=.022, radius2=.022, depth=(B - A).length)
            turn = Vector((0, 0, 1)).rotation_difference((B - A).normalized())
            for v in bm.verts:
                v.co = turn @ v.co + (A + B) / 2
            add("line", bm, stuff.hot).visible_shadow = False
    # The lattice: the plain block again, cut on a grid.
    bm = bmesh.new()
    bm.from_mesh(block(polys, z1, depth, .01))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-3)
    bmesh.ops.dissolve_limit(bm, angle_limit=.02, verts=bm.verts, edges=bm.edges)
    reach = [(min(v.co[axis] for v in bm.verts), max(v.co[axis] for v in bm.verts)) for axis in range(3)]
    for axis, step in ((0, cell), (1, cell), (2, max(60, depth / 2.01))):
        lo, hi = reach[axis]
        at = lo + step / 100
        while at < hi - step / 300:
            way, on = Vector((0, 0, 0)), Vector((0, 0, 0))
            way[axis], on[axis] = 1, at
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=on, plane_no=way)
            at += step / 100
    if min(away) < 0:
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=co, plane_no=no, clear_inner=True)
    me = bpy.data.meshes.new("lattice")
    bm.to_mesh(me)
    bm.free()
    show(me.copy(), stuff.ghost).visible_shadow = False
    lattice(show(me, stuff.nano), .024, stuff.nano)


def word(text, x, y, h, gap, z1, depth, wide, bevel, stuff, plane=None, cell=26, mat=None):
    for polys in letters.layout(text, x, y, h, gap, wide)[0]:
        if polys:
            slab(polys, z1, depth, bevel, stuff, plane, cell, mat)


# -------------------------------------------------------------------- the plate that was blown apart

PLATE = (800, 450, 660, 352)


def outline(u, v):
    return min(1 - abs(u), 1 - abs(v), 1.86 - abs(u) * 1.0 - abs(v) * .95)


def left_of_it(u, v):
    """Where the plate is still there (over 0): whole at its left and its corners, its middle and right blown out."""
    x = u - .17
    r = math.hypot((x - .34) / .86, (v + .10) / .92)
    q = noise.fractal(Vector((x * 3.0, v * 2.1, 5.3)), 1.0, 2.1, 6) * .44 + noise.noise(Vector((x * 11, v * 8, 2.2))) * .17
    return (r - .80) * .9 + q + max(0, -v - .40) * 2.6 * min(1, max(0, (.66 - u) * 3))


def torn_plate(stuff):
    cx, cy, hw, hh = PLATE
    nx, ny, z = 360, 200, -120
    bm, grid = bmesh.new(), {}
    for j in range(ny):
        for i in range(nx):
            u, v = i / (nx - 1) * 2 - 1, j / (ny - 1) * 2 - 1
            q = left_of_it(u, v)
            if q > 0 and outline(u, v) > 0:
                # (Curled up along the tear, dented near it.)
                curl = max(0, .16 - q) * 210
                dent = noise.fractal(Vector((u * 5, v * 4, 9)), 1.0, 2.0, 4) * 30 * min(1, max(0, 1 - q * 5.0))
                grid[i, j] = bm.verts.new(V(cx + u * hw, cy + v * hh, z + curl + dent))
    for j in range(ny - 1):
        for i in range(nx - 1):
            four = [grid.get(q) for q in ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))]
            if all(four):
                bm.faces.new(four)
            elif sum(q is not None for q in four) == 3:
                bm.faces.new([q for q in four if q is not None])
    # (Not the crumbs that hang on nothing.)
    seen = set()
    for first in list(bm.verts):
        if first in seen:
            continue
        todo, part = [first], [first]
        seen.add(first)
        while todo:
            for e in todo.pop().link_edges:
                for q in e.verts:
                    if q not in seen:
                        seen.add(q)
                        todo.append(q)
                        part.append(q)
        if len(part) < 700:
            bmesh.ops.delete(bm, geom=part, context="VERTS")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    ob = add("sheet", bm, stuff.torn, smooth=True)
    m = ob.modifiers.new("Solid", "SOLIDIFY")
    m.thickness, m.offset = .07, -1
    m = ob.modifiers.new("Sub", "SUBSURF")
    m.levels = m.render_levels = 1


def plate_to_come(stuff, there):
    """Where the plate is not (`there` under .02): the lattice of the plate it will be."""
    cx, cy, hw, hh = PLATE
    nx, ny = 44, 24
    bm, g = bmesh.new(), {}
    for j in range(ny + 1):
        for i in range(nx + 1):
            g[i, j] = bm.verts.new(V(cx + (i / nx * 2 - 1) * hw, cy + (j / ny * 2 - 1) * hh, -118))
    for j in range(ny):
        for i in range(nx):
            u, v = (i + .5) / nx * 2 - 1, (j + .5) / ny * 2 - 1
            if there(u, v) < .02 and outline(u, v) > 0:
                a, b, c, d = g[i, j], g[i, j + 1], g[i + 1, j + 1], g[i + 1, j]
                for f in ((a, b, c), (a, c, d)) if (i + j) % 2 else ((a, b, d), (b, c, d)):
                    bm.faces.new(f)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    ob = add("to come", bm, stuff.nano)
    show(ob.data.copy(), stuff.faint).visible_shadow = False
    lattice(ob, .016, stuff.dim)


def sparks(co, no, count, spread, z, x, y, stuff):
    """The spray along the line where metal is laid."""
    k = 0
    while k < count:
        at = V(random.uniform(*x), random.uniform(*y), random.uniform(*z))
        d = (at - co).dot(no)
        if not (-.05 < d < spread) or random.random() > math.exp(-d * 2.4 / spread):
            continue
        r = random.uniform(1.2, 3.6) * (1 - .5 * d / spread)
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=r / 50)
        for q in bm.verts:
            q.co = q.co + at
        add("spark", bm, stuff.hot if random.random() < .5 else stuff.nano).visible_shadow = False
        k += 1


# --------------------------------------------------------------------- light and camera

def area(x, y, z, sx, sy, power, color, look):
    l = bpy.data.lights.new("Area", "AREA")
    l.shape, l.size, l.size_y, l.energy, l.color, l.spread = "RECTANGLE", sx / 100, sy / 100, power, color, math.radians(180)
    ob = bpy.data.objects.new("Area", l)
    bpy.context.scene.collection.objects.link(ob)
    ob.location = V(x, y, z)
    ob.rotation_euler = (V(*look) - ob.location).to_track_quat("-Z", "Y").to_euler()
    ob.visible_camera = False


def sky(zenith, horizon, glint, way, size, strength):
    """What metal mirrors: dark at the horizon, a soft patch of light overhead."""
    w = bpy.context.scene.world
    w.use_nodes = True
    t = w.node_tree
    t.nodes.clear()
    new, link = t.nodes.new, t.links.new
    geo, sep, inv = new("ShaderNodeNewGeometry"), new("ShaderNodeSeparateXYZ"), new("ShaderNodeVectorMath")
    inv.operation, inv.inputs[3].default_value = "SCALE", -1.0
    link(geo.outputs["Incoming"], inv.inputs[0])
    link(inv.outputs[0], sep.inputs[0])
    ramp = new("ShaderNodeValToRGB")
    link(sep.outputs["Z"], ramp.inputs[0])
    lo, hi = ramp.color_ramp.elements
    lo.color, hi.color, lo.position = srgb(horizon), srgb(zenith), .02
    dot = new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    link(inv.outputs[0], dot.inputs[0])
    dot.inputs[1].default_value = Vector(way).normalized()
    patch = new("ShaderNodeMapRange")
    patch.interpolation_type = "SMOOTHERSTEP"
    link(dot.outputs["Value"], patch.inputs[0])
    patch.inputs[1].default_value, patch.inputs[2].default_value = 1 - size, 1.0
    both = new("ShaderNodeMix")
    both.data_type, both.blend_type, both.clamp_result = "RGBA", "ADD", False
    link(patch.outputs[0], both.inputs[0])
    link(ramp.outputs[0], both.inputs[6])
    both.inputs[7].default_value = srgb(glint)
    bg, out = new("ShaderNodeBackground"), new("ShaderNodeOutputWorld")
    link(both.outputs[2], bg.inputs[0])
    bg.inputs[1].default_value = strength
    link(bg.outputs[0], out.inputs[0])


def light(warm, green):
    """The light from the upper left as everywhere, cold from above; the green ones are the nanolathe's own."""
    sky("#20272f", "#050608", "#f2f7ff", (-.25, .5, .83), .2, 1.1)
    l = bpy.data.lights.new("Sun", "SUN")
    l.energy, l.color, l.angle = 3.3, (1.0, .97, .90), math.radians(1.5)
    ob = bpy.data.objects.new("Sun", l)
    bpy.context.scene.collection.objects.link(ob)
    ob.rotation_euler = (-Vector((-.5, .75, .85))).to_track_quat("-Z", "Y").to_euler()
    area(200, -300, 700, 900, 500, 430, (.75, .87, 1.0), (800, 400, -80))
    if warm:
        area(1300, 1100, 300, 700, 300, 150, (1.0, .62, .30), (850, 600, -140))
    for x, y, z, power in green:
        area(x, y, z, 60, 60, power, (.25, 1.0, .32), (x - 120, y + 60, -40))


def camera(samples, exposure):
    s = bpy.context.scene
    cam = bpy.data.cameras.new("Cam")
    ob = bpy.data.objects.new("Cam", cam)
    s.collection.objects.link(ob)
    s.camera, cam.clip_end = ob, 60
    s.cycles.samples = samples
    s.view_settings.view_transform, s.view_settings.look, s.view_settings.exposure = "AgX", "AgX - Medium High Contrast", exposure
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    return ob


# ------------------------------------------------------------------------- the pictures

# Where the last letter is being built, and which way there is none of it yet.
BUILT = ((1262, 470), (.86, .51))


def behind(stuff):
    """The plate's bolts, and what ran behind it, seen through the hole; none of it sticks out over its edges."""
    for x, y in ((190, 148), (1410, 148), (190, 752), (1410, 752)):
        bolt(x, y, 16, -112, stuff.pale)
    for x, y in ((190, 300), (190, 600), (520, 126), (520, 774), (880, 774)):
        bolt(x, y, 11, -112, stuff.pale)
    for x, r, a, b, mat in ((900, 24, 100, 800, stuff.gun), (996, 30, 100, 800, stuff.pipe), (1090, 20, 120, 780, stuff.gun), (1180, 27, 100, 800, stuff.gun)):
        pipe((x, a), (x + 6, b), r, -190, mat)
        for k in range(3):
            y = a + (b - a) * (.2 + .3 * k)
            pipe((x, y - 7), (x, y + 7), r + 5, -190, mat)


def logo(stuff, samples, begun):
    way = Vector((*BUILT[1], 0)).normalized()
    plane = (V(-400, 470, 0) if begun else V(*BUILT[0], 0), way)
    wide = 1220 / letters.layout("REBORN", h=336, gap=11)[1]
    word("REBORN", 800 - 1220 / 2, 306, 336, 11, 0, 230, wide, 1.7, stuff, plane, 27)
    wide = 1030 / letters.layout("TOTAL ANNIHILATION", h=78, gap=74)[1]
    word("TOTAL ANNIHILATION", 800 - 515, 178, 76, 74, 34, 50, wide, 1.1, stuff, plane if begun else None, 19, stuff.small)
    if begun:
        plate_to_come(stuff, lambda u, v: -1.0)
    else:
        torn_plate(stuff)
        plate_to_come(stuff, left_of_it)
        behind(stuff)
    if not begun:
        sparks(plane[0], way, 420, 1.3, (-20, 70), (900, 1600), (170, 720), stuff)
    light(True, ((1300, 470, 150, 62), (1220, 690, 120, 34), (1400, 300, 140, 44)))
    eye = camera(samples, .15)
    eye.data.type, eye.data.lens, eye.data.sensor_width = "PERSP", 40, 36
    eye.location = (0, 0, 40 / 36 * 16)
    bpy.context.scene.render.resolution_x, bpy.context.scene.render.resolution_y = 3200, 1800


def hexagon(cx, cy, r):
    return [(cx + r * math.cos(math.radians(-90 + 60 * k)), cy + r * math.sin(math.radians(-90 + 60 * k))) for k in range(6)]


def emblem(stuff, samples):
    cx, cy, R = 800, 450, 430
    k = R / 400
    ring(hexagon(cx, cy, R), hexagon(cx, cy, R * .80), -60 * k, 0, stuff.bar, 5 * k)
    ring(hexagon(cx, cy, R * .945), hexagon(cx, cy, R * .855), -10 * k, 13 * k, stuff.steel, 5 * k)
    prism(hexagon(cx, cy, R * .815), -62 * k, -44 * k, stuff.glass)
    for x, y in hexagon(cx, cy, R * .90):
        prism(hexagon(x, y, 46 * k), -2, 22 * k, stuff.pale, 4 * k, 1)
        bolt(x, y, 19 * k, 21 * k, stuff.pale, .2)

    def chevron(y):
        half, drop, thick = 180 * k, 130 * k, 93 * k
        return [(cx, y), (cx + half, y + drop), (cx + half, y + drop + thick), (cx, y + thick), (cx - half, y + drop + thick), (cx - half, y + drop)]
    slab([chevron(cy - 8 * k)], 18 * k, 56 * k, 3 * k, stuff)
    # The upper one is still being built: its arms' feet in steel, its peak in the lattice.
    slab([chevron(cy - 186 * k)], 18 * k, 56 * k, 3 * k, stuff, (V(cx, cy - 74 * k, 0), Vector((0, 1, 0))), 24 * k)
    sparks(V(800, 370, 0), Vector((0, 1, 0)), 90, 1.3, (0, 50), (580, 1020), (170, 400), stuff)
    light(False, ((800, 330, 200, 46),))
    eye = camera(samples, .2)
    eye.data.type, eye.data.ortho_scale, eye.location = "ORTHO", 9.0, (0, 0, 20)
    bpy.context.scene.render.resolution_x = bpy.context.scene.render.resolution_y = 2048


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--work", required=True)
    ask.add_argument("--only", default="rebuilt,begun,emblem")
    ask.add_argument("--samples", type=int, default=256)
    a = ask.parse_args(sys.argv[sys.argv.index("--") + 1:])
    if not os.path.isabs(a.work):
        raise SystemExit("--work: the whole path of a folder")
    for what in a.only.split(","):
        fresh()
        random.seed(7)
        stuff = Stuff(a.work)
        if what == "emblem":
            emblem(stuff, a.samples)
        else:
            logo(stuff, a.samples, what == "begun")
        bpy.context.scene.render.filepath = os.path.join(a.work, what + ".png")
        bpy.ops.render.render(write_still=True)
        print("RENDERED", what, flush=True)


if __name__ == "__main__":
    main()
