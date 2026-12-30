"""The interface's steelwork: original parts modelled and lit here, drawn round every page, dialog and
button by crates/ta_ui/src/steel.rs. Conduits, the bolted fittings where they meet, a button's two ends
and its rails, worn order plates, rings, sleeves, sockets and bolts.

    "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b --factory-startup \
        -P tools/look/steel.py -- --out crates/ta_ui/steel [--samples 384] [--only corner_tl,button]

It writes `steel.png`, every part in its own cell at SCALE pixels a point over nothing, each with the
shadow it throws on the wall behind it, and `steel.txt`, a line a part: its name, its cell in the
picture and its anchor in it, in points. The game resamples each part to the display's own pixels with
its anchor on a pixel's corner (so a conduit meets its fitting exactly), so the picture is only ever
seen smaller than it is here. Afterwards: `oxipng -o 3 crates/ta_ui/steel/steel.png`.

Coordinates here are points, x to the right, y down, z towards the eye; the light falls from the upper
left on every part, as it does on every page."""
import argparse
import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

SCALE = 4        # pixels a point
SHEET = 520      # the sheet's width, points
GAP = 40         # between the cells: no part's shadow falls in another's
BEFORE = 18      # how far a conduit is drawn before its cell: its shadow comes in whole

R = 4.4          # a conduit's radius
Z = 9.0          # its middle over the wall


def V(x, y, z=0.0):
    return Vector((x / 100, -y / 100, z / 100))


# ---------------------------------------------------------------------------- shapes

def add_mesh(name, bm, mat, bevel=0.0, segments=2, smooth_angle=None):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    if smooth_angle is not None:
        for f in bm.faces:
            f.smooth = True
        for e in bm.edges:
            e.smooth = len(e.link_faces) == 2 and e.calc_face_angle(0) < math.radians(smooth_angle)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    me.materials.append(mat)
    if bevel > 0:
        m = ob.modifiers.new("Bevel", "BEVEL")
        m.width, m.segments, m.limit_method, m.angle_limit = bevel / 100, segments, "ANGLE", math.radians(25)
    return ob


def prism(points, z0, z1, mat, bevel=0.0, segments=2, smooth_angle=None):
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
    return add_mesh("prism", bm, mat, bevel, segments, smooth_angle)


def box(x, y, w, h, z0, z1, mat, bevel=0.8, segments=2):
    return prism([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], z0, z1, mat, bevel, segments)


def disc(x, y, r, z0, z1, mat, sides=40, bevel=0.5):
    pts = [(x + r * math.cos(i * math.tau / sides), y + r * math.sin(i * math.tau / sides)) for i in range(sides)]
    return prism(pts, z0, z1, mat, bevel, 2, 40)


def tube(a, b, r, z, mat, sides=32):
    """A pipe from point a to point b, its middle at height z."""
    A, B = V(a[0], a[1], z), V(b[0], b[1], z)
    d = B - A
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=r / 100, radius2=r / 100, depth=d.length)
    turn = Vector((0, 0, 1)).rotation_difference(d.normalized())
    for v in bm.verts:
        v.co = turn @ v.co + (A + B) / 2
    return add_mesh("tube", bm, mat, 0, 2, 40)


def ring(x, y, big, r, z, mat):
    bm = bmesh.new()
    n, k, rows = 44, 14, []
    for i in range(n):
        a = i * math.tau / n
        row = []
        for j in range(k):
            b = j * math.tau / k
            far = big + r * math.cos(b)
            row.append(bm.verts.new(V(x + far * math.cos(a), y + far * math.sin(a), z + r * math.sin(b))))
        rows.append(row)
    for i in range(n):
        for j in range(k):
            bm.faces.new((rows[i][j], rows[(i + 1) % n][j], rows[(i + 1) % n][(j + 1) % k], rows[i][(j + 1) % k]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add_mesh("ring", bm, mat, 0, 2, 180)


# ------------------------------------------------------------------------- materials

def srgb(c):
    """'#rrggbb' as linear light."""
    c = c.lstrip("#")
    v = [int(c[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in v) + (1.0,)


class Nodes:
    """A small shorthand for shader node trees."""

    def __init__(self, mat):
        mat.use_nodes = True
        self.t = mat.node_tree
        self.t.nodes.clear()

    def put(self, sock, v):
        if hasattr(v, "links") and hasattr(v, "node"):
            self.t.links.new(v, sock)
        else:
            sock.default_value = v

    def math(self, op, a, b, clamp=False):
        n = self.t.nodes.new("ShaderNodeMath")
        n.operation, n.use_clamp = op, clamp
        self.put(n.inputs[0], a)
        self.put(n.inputs[1], b)
        return n.outputs[0]

    def mix(self, f, a, b):
        n = self.t.nodes.new("ShaderNodeMix")
        n.data_type, n.clamp_factor = "RGBA", True
        self.put(n.inputs[0], f)
        self.put(n.inputs[6], a)
        self.put(n.inputs[7], b)
        return n.outputs[2]

    def ramp(self, f, stops):
        n = self.t.nodes.new("ShaderNodeValToRGB")
        self.put(n.inputs[0], f)
        cr = n.color_ramp
        while len(cr.elements) > 1:
            cr.elements.remove(cr.elements[-1])
        cr.elements[0].position, cr.elements[0].color = stops[0][0], srgb(stops[0][1])
        for p, c in stops[1:]:
            cr.elements.new(p).color = srgb(c)
        return n.outputs[0]

    def place(self):
        return self.t.nodes.new("ShaderNodeNewGeometry").outputs["Position"]

    def noise(self, scale, detail=6, rough=.6, stretch=(1, 1)):
        m = self.t.nodes.new("ShaderNodeMapping")
        self.put(m.inputs[0], self.place())
        m.inputs["Scale"].default_value = (stretch[0], stretch[1], 1)
        n = self.t.nodes.new("ShaderNodeTexNoise")
        self.put(n.inputs["Vector"], m.outputs[0])
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        n.inputs["Roughness"].default_value = rough
        return n.outputs[0]

    def edges(self, radius):
        """1 along edges that stand proud, 0 on the flat: where paint wears off first."""
        b = self.t.nodes.new("ShaderNodeBevel")
        b.samples = 8
        b.inputs[0].default_value = radius / 100
        g = self.t.nodes.new("ShaderNodeNewGeometry")
        d = self.t.nodes.new("ShaderNodeVectorMath")
        d.operation = "DOT_PRODUCT"
        self.put(d.inputs[0], b.outputs[0])
        self.put(d.inputs[1], g.outputs["Normal"])
        return self.math("SUBTRACT", 1.0, d.outputs["Value"], True)

    def corners(self, distance):
        """1 in the open, 0 in the corners where dirt stays."""
        n = self.t.nodes.new("ShaderNodeAmbientOcclusion")
        n.samples = 8
        n.inputs["Distance"].default_value = distance / 100
        return n.outputs["AO"]

    def finish(self, color, rough, metal, height=None, strength=.1, distance=.6):
        b = self.t.nodes.new("ShaderNodeBsdfPrincipled")
        self.put(b.inputs["Base Color"], color)
        self.put(b.inputs["Roughness"], rough)
        self.put(b.inputs["Metallic"], metal)
        if height is not None:
            n = self.t.nodes.new("ShaderNodeBump")
            n.inputs["Strength"].default_value = strength
            n.inputs["Distance"].default_value = distance / 100
            self.put(n.inputs["Height"], height)
            self.put(b.inputs["Normal"], n.outputs[0])
        o = self.t.nodes.new("ShaderNodeOutputMaterial")
        self.put(o.inputs[0], b.outputs[0])


def steel(name, base, dark, rough=.34, wear=1.0):
    """Cold steel, drawn along its length and handled: streaks, stains, dirt in the corners, bare edges."""
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    streak = n.math("MULTIPLY", n.math("ADD", n.noise(3, 6, .7, (26, 2.2)), n.noise(3, 6, .7, (2.2, 26))), .5)
    blot = n.noise(5.5, 8, .68)
    f = n.math("SUBTRACT", n.math("ADD", n.math("MULTIPLY", streak, .9), n.math("MULTIPLY", blot, .7)), .34)
    col = n.mix(f, srgb(dark), srgb(base))
    col = n.mix(n.math("SUBTRACT", 1.0, n.corners(9)), col, srgb("#0c0b0a"))
    col = n.mix(n.math("MULTIPLY", n.edges(1.1), 3.2 * wear, True), col, srgb("#b9c4cc"))
    n.finish(col, n.math("ADD", rough, n.math("MULTIPLY", blot, .22)), 1.0, n.math("ADD", streak, blot))
    return m


def painted(name):
    """An order's plate: grey-green paint, streaked and rubbed, rust where it was knocked."""
    m = bpy.data.materials.new(name)
    n = Nodes(m)
    streak = n.noise(3, 7, .72, (1.2, 22))
    blot = n.noise(3.2, 9, .7)
    f = n.math("ADD", n.math("MULTIPLY", streak, .55), n.math("MULTIPLY", blot, .6))
    col = n.ramp(f, [(.36, "#2f352b"), (.52, "#5d6757"), (.66, "#87927f"), (.80, "#b3bba7")])
    knocked = n.math("MULTIPLY", n.math("SUBTRACT", n.noise(9, 8, .72), .60, True), 7.0, True)
    col = n.mix(n.math("MULTIPLY", knocked, .5), col, srgb("#4a3420"))
    col = n.mix(n.math("SUBTRACT", 1.0, n.corners(6)), col, srgb("#0d0f0b"))
    col = n.mix(n.math("MULTIPLY", n.edges(1.0), 2.4, True), col, srgb("#c8d0be"))
    n.finish(col, n.math("ADD", .42, n.math("MULTIPLY", blot, .25)), .35, f, .22, .9)
    return m


def flat(name, color, rough=.9):
    m = bpy.data.materials.new(name)
    Nodes(m).finish(srgb(color), rough, 0.0)
    return m


# ----------------------------------------------------------------------------- parts

def ringbolt(x, y, r, z):
    """A round cap with a dark socket, as machine fittings have."""
    disc(x, y, r, z, z + r * .75, PALE, 36, r * .28)
    disc(x, y, r * .42, z + r * .70, z + r * .78, SOCKET, 24, 0)


def sleeve_h(x, y, r=6.0, length=6.0, z=Z):
    tube((x - length / 2, y), (x + length / 2, y), r, z, PALE)


def sleeve_v(x, y, r=6.0, length=6.0, z=Z):
    tube((x, y - length / 2), (x, y + length / 2), r, z, PALE)


def fitting(x, y, dx, dy, k=1.0, r=R):
    """Where a conduit turns: a block and three lugs; its arms go by dx and dy (0: it has none that way)."""
    ex, ey = dx or 1, dy or 1
    if dx:
        tube((x, y), (x + dx * 60, y), r, Z, STEEL)
    if dy:
        tube((x, y), (x, y + dy * 60), r, Z, STEEL)
    a = 8.5 * k
    box(x - a, y - a, 2 * a, 2 * a, 1, Z + 5.5, PALE, 1.6)
    for lx, ly in ((ex * 11, -ey * 8), (-ex * 10, ey * 11), (-ex * 10, -ey * 10)):
        disc(x + lx * k, y + ly * k, 5.6 * k, 0, Z + 1.5, STEEL, 28, .9)
        ringbolt(x + lx * k, y + ly * k, 4.2 * k, Z + 1.5)
    if dx:
        sleeve_h(x + dx * 14 * k, y, 6.0 * k, 5 * k)
    if dy:
        sleeve_v(x, y + dy * 14 * k, 6.0 * k, 5 * k)


def button(x, y, w, h):
    """TA Reborn's button: two bolted ends, a rail above and below, room for a dark screen between."""
    tube((x + 8, y + 4), (x + w - 8, y + 4), 3.7, 8, STEEL)
    tube((x + 8, y + h - 4), (x + w - 8, y + h - 4), 3.7, 8, STEEL)
    for ex in (x, x + w - 15):
        box(ex, y - 1, 15, h + 2, 0, 10, BAR, 1.3)
        for by in (y + 6.2, y + h - 6.2):
            ringbolt(ex + 7.5, by, 5.2, 10)


def slim(x, y, w, h):
    """The small controls' frame: four flat bars, a bolt where they meet."""
    t = 5.0
    for bar in ((x, y, w, t), (x, y + h - t, w, t)):
        box(*bar, 0, 4.6, STEEL, 1.2)
    for bar in ((x, y + t - 1, t, h - 2 * t + 2), (x + w - t, y + t - 1, t, h - 2 * t + 2)):
        box(*bar, 0, 4.4, STEEL, 1.2)
    for cx in (x + 4.0, x + w - 4.0):
        for cy in (y + 4.0, y + h - 4.0):
            box(cx - 4.6, cy - 4.6, 9.2, 9.2, 0, 5.8, PALE, 1.1)
            ringbolt(cx, cy, 2.7, 5.8)


# name: (width, height, anchor x, anchor y, draw(x, y) with the cell's corner at x, y; what it draws
# past the cell's edge is cut off: a conduit goes on in the next part). The light falls from the upper left,
# a shadow as far to the right as it is tall (.9 of that) and as far down: a cell has room for all of it.
PARTS = {}


def part(name, w, h, ax, ay):
    def keep(draw):
        PARTS[name] = (w, h, ax, ay, draw)
        return draw
    return keep


for tag, dx, dy in (("tl", 1, 1), ("tr", -1, 1), ("bl", 1, -1), ("br", -1, -1)):
    part("corner_" + tag, 50, 50, 20, 20)(lambda x, y, dx=dx, dy=dy: fitting(x + 20, y + 20, dx, dy, .92))
part("pipe_h", 220, 26, 0, 8)(lambda x, y: tube((x - 30, y + 8), (x + 250, y + 8), R, Z, STEEL))
part("pipe_v", 26, 220, 8, 0)(lambda x, y: tube((x + 8, y - 30), (x + 8, y + 250), R, Z, STEEL))
part("bar_h", 180, 23, 0, 7)(lambda x, y: tube((x - 30, y + 7), (x + 210, y + 7), R * .82, Z - 1.4, BAR))
part("bar_v", 22, 180, 7, 0)(lambda x, y: tube((x + 7, y - 30), (x + 7, y + 210), R * .82, Z - 1.4, BAR))
part("rod_h", 120, 21, 0, 6)(lambda x, y: tube((x - 30, y + 6), (x + 150, y + 6), 2.6, Z, BAR))
part("sleeve_h", 27, 28, 8, 8)(lambda x, y: sleeve_h(x + 8, y + 8))
part("sleeve_v", 27, 29, 8, 8)(lambda x, y: sleeve_v(x + 8, y + 8))
part("collar_h", 23, 24, 7, 7)(lambda x, y: sleeve_h(x + 7, y + 7, 5.2, 6, Z - 1.4))
part("collar_v", 23, 25, 7, 7)(lambda x, y: sleeve_v(x + 7, y + 7, 5.2, 6, Z - 1.4))
part("node", 30, 31, 9, 9)(lambda x, y: disc(x + 9, y + 9, 7.2, 0, Z + 2.6, PALE, 28, 1.0))
part("button", 202, 72, 6, 6)(lambda x, y: button(x + 6, y + 6, 180, 48))
# (On a button's end, not on the wall: its shadow is as long as it stands over that.)
part("keeper", 24, 26, 9, 10)(lambda x, y: box(x + 3, y + 3, 12, 14, 0, 3.2, PALE, 1.2))
part("slim", 112, 74, 6, 6)(lambda x, y: slim(x + 6, y + 6, 92, 52))
part("ring_r", 48, 40, 4, 13)(lambda x, y: (tube((x + 4, y + 13), (x + 14, y + 13), 2.6, Z, BAR), ring(x + 22, y + 13, 8.4, 2.6, Z, STEEL)))
part("ring_l", 44, 40, 36, 13)(lambda x, y: (tube((x + 26, y + 13), (x + 36, y + 13), 2.6, Z, BAR), ring(x + 18, y + 13, 8.4, 2.6, Z, STEEL)))
part("ring_d", 36, 72, 12, 4)(lambda x, y: (tube((x + 12, y + 4), (x + 12, y + 38), 2.6, Z, BAR), ring(x + 12, y + 45, 7.4, 2.4, Z, STEEL)))
part("order", 340, 72, 6, 6)(lambda x, y: box(x + 6, y + 6, 320, 56, 0, 5.4, ORDER, 1.2))
part("socket", 38, 38, 16, 16)(lambda x, y: (disc(x + 16, y + 16, 12, 0, 6, PALE, 44, 1.4), disc(x + 16, y + 16, 7.6, 5.7, 6.3, SOCKET, 36, 0)))
part("grip_v", 34, 98, 12, 6)(lambda x, y: (tube((x + 12, y + 8.5), (x + 12, y + 75.5), 6.2, Z, BAR), [sleeve_v(x + 12, y + q, 7.4, 5) for q in (8.5, 75.5)]))
part("grip_h", 98, 34, 6, 12)(lambda x, y: (tube((x + 8.5, y + 12), (x + 75.5, y + 12), 6.2, Z, BAR), [sleeve_h(x + q, y + 12, 7.4, 5) for q in (8.5, 75.5)]))
part("bolt", 20, 20, 9, 9)(lambda x, y: ringbolt(x + 9, y + 9, 5, 0))


# ------------------------------------------------------------------- light, eye, sheet

def lights(width, height):
    s = bpy.context.scene
    w = s.world
    w.use_nodes = True
    t = w.node_tree
    t.nodes.clear()
    # What the metal mirrors: dark all round, a soft patch of light high on the left.
    geo = t.nodes.new("ShaderNodeNewGeometry")
    out = t.nodes.new("ShaderNodeVectorMath")
    out.operation = "SCALE"
    out.inputs[3].default_value = -1.0
    t.links.new(geo.outputs["Incoming"], out.inputs[0])
    sep = t.nodes.new("ShaderNodeSeparateXYZ")
    t.links.new(out.outputs[0], sep.inputs[0])
    sky = t.nodes.new("ShaderNodeValToRGB")
    t.links.new(sep.outputs["Z"], sky.inputs[0])
    sky.color_ramp.elements[0].position, sky.color_ramp.elements[0].color = .02, srgb("#050608")
    sky.color_ramp.elements[1].color = srgb("#20262c")
    dot = t.nodes.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    t.links.new(out.outputs[0], dot.inputs[0])
    dot.inputs[1].default_value = Vector((-.30, .42, .86)).normalized()
    patch = t.nodes.new("ShaderNodeMapRange")
    patch.interpolation_type = "SMOOTHERSTEP"
    t.links.new(dot.outputs["Value"], patch.inputs[0])
    patch.inputs[1].default_value, patch.inputs[2].default_value = .87, 1.0
    add = t.nodes.new("ShaderNodeMix")
    add.data_type, add.blend_type, add.clamp_result = "RGBA", "ADD", False
    t.links.new(patch.outputs[0], add.inputs[0])
    t.links.new(sky.outputs[0], add.inputs[6])
    add.inputs[7].default_value = srgb("#dfe9f2")
    bg = t.nodes.new("ShaderNodeBackground")
    t.links.new(add.outputs[2], bg.inputs[0])
    end = t.nodes.new("ShaderNodeOutputWorld")
    t.links.new(bg.outputs[0], end.inputs[0])

    def sun(toward, power, color, angle):
        l = bpy.data.lights.new("Sun", "SUN")
        l.energy, l.color, l.angle = power, color, math.radians(angle)
        ob = bpy.data.objects.new("Sun", l)
        s.collection.objects.link(ob)
        ob.rotation_euler = (-Vector(toward)).to_track_quat("-Z", "Y").to_euler()

    # (Suns, not lamps at a place: every part of the sheet is lit alike.)
    sun((-.55, .62, .62), 2.1, (.86, .93, 1.0), 1.2)
    sun((-.35, .60, .72), .55, (.80, .90, 1.0), 50)
    sun((.60, -.50, .55), .22, (1.0, .80, .52), 60)
    # The wall behind them, there only for the shadows on it.
    wall = box(-60, -60, width + 120, height + 120, -6, 0, flat("wall", "#202020"), 0)
    wall.is_shadow_catcher = True


def scene(samples):
    """An empty scene with the steelwork's own metals, rendered on the graphics card where there is one."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.world = bpy.data.worlds.new("World")
    s.render.engine = "CYCLES"
    p = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "METAL"):
        try:
            p.compute_device_type = kind
        except TypeError:
            continue
        p.refresh_devices()
        if any(d.type == kind for d in p.devices):
            for d in p.devices:
                d.use = d.type == kind
            s.cycles.device = "GPU"
            break
    s.cycles.samples = samples
    s.cycles.use_denoising = True
    s.cycles.denoiser = "OPENIMAGEDENOISE"

    global STEEL, PALE, BAR, ORDER, SOCKET
    STEEL = steel("steel", "#a3adb3", "#4a5157")
    PALE = steel("pale", "#c3ccd2", "#6a737b", .27, 1.5)
    BAR = steel("bar", "#8b949a", "#3b4147", .38)
    ORDER = painted("order")
    SOCKET = flat("socket", "#050505")
    return s


def sheet(s, parts, names, out, name, cut=True):
    """Those parts in their cells, tallest first, in rows: `<name>.png` and `<name>.txt` in the folder `out`. (`cut`: what
    a part draws past its cell is cut away, only a conduit goes on there.)"""
    names = sorted(names, key=lambda n: (-parts[n][1], -parts[n][0], n))
    wide = max([SHEET] + [parts[n][0] + 2 * GAP for n in names])
    x, y, row, table = GAP, GAP, 0, []
    for n in names:
        w, h, ax, ay, _ = parts[n]
        if x + w + GAP > wide:
            x, y, row = GAP, y + row + GAP, 0
        table.append((n, x, y, w, h, ax, ay))
        x, row = x + w + GAP, max(row, h)
    height = y + row + GAP
    for n, px, py, w, h, _, _ in table:
        before = set(bpy.data.objects)
        parts[n][4](px, py)
        if not cut:
            continue
        for ob in set(bpy.data.objects) - before:
            bpy.context.view_layer.objects.active = ob
            bm = bmesh.new()
            bm.from_mesh(ob.data)
            for co, no in ((V(px - BEFORE, 0), (-1, 0, 0)), (V(px + w + 4, 0), (1, 0, 0)), (V(0, py - BEFORE), (0, 1, 0)), (V(0, py + h + 4), (0, -1, 0))):
                bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=co, plane_no=no, clear_outer=True)
            bm.to_mesh(ob.data)
            bm.free()
    lights(wide, height)

    cam = bpy.data.cameras.new("Eye")
    eye = bpy.data.objects.new("Eye", cam)
    s.collection.objects.link(eye)
    cam.type, cam.clip_end = "ORTHO", 60
    cam.ortho_scale = max(wide, height) / 100
    eye.location = V(wide / 2, height / 2, 2000)
    s.camera = eye
    s.render.resolution_x, s.render.resolution_y = wide * SCALE, int(height * SCALE)
    s.render.film_transparent = True
    s.view_settings.view_transform = "Standard"
    s.view_settings.exposure = .45
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA"
    os.makedirs(out, exist_ok=True)
    s.render.filepath = os.path.join(out, name + ".png")
    bpy.ops.render.render(write_still=True)
    with open(os.path.join(out, name + ".txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(f"# Written by tools/look/{'steel' if name == 'steel' else 'seasons'}.py: a part, its cell (x y width height) and its anchor in it, in points.\nscale {SCALE}\n")
        for row_ in sorted(table):
            f.write(" ".join(str(v) for v in row_) + "\n")
    print(name.upper(), len(table), "parts,", wide, "x", height, "points", flush=True)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--out", required=True)
    ask.add_argument("--samples", type=int, default=384)
    ask.add_argument("--only", default="")
    a = ask.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    s = scene(a.samples)
    # (Blender takes a relative path from the drive's root.)
    sheet(s, PARTS, [n for n in PARTS if not a.only or n in a.only.split(",")], os.path.abspath(a.out), "steel")


if __name__ == "__main__":
    main()
