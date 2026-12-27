"""The hangar the launcher's mods stand in (apps/ta_launcher/bay/*.jpg): original art for TA Reborn, a scene
built here and rendered by Cycles.

    blender -b --factory-startup -P tools/launcher/hangar.py -- --out <folder> [--samples 256] [--size 2048]
        [--only dark,flood,glow] [--again]

(about ten minutes on a fast card; `--again` only makes the three JPEG files anew from the pictures rendered
before, for a change of `CURVES`). Then copy the three into apps/ta_launcher/bay/.

One bay of a great steel hangar, seen from the height of a commander's hip: ribbed walls with a gallery,
trusses with floodlights, a door at the far end, haze in the air and a polished floor. Three pictures of it,
each by a part of its light alone, which the launcher lays over one another as it lights the bay
(apps/ta_launcher/src/pages/bay.rs):

- `dark.jpg`: the bay with its lights out: a little sky through the roof, the wall lamps.
- `flood.jpg`: what the floodlights add, white.
- `glow.jpg`: what the lamps at the far end add, white: the launcher colours it as it likes.

The camera is the one the mods' units are pictured by (`Stage` in apps/ta_launcher/src/mod_faces.rs): 3.5
degrees down, 36 degrees from top to foot in the middle half of these pictures' height, which are taken wider
so that a card or a pane of any shape can be cut from them. So what stands in front of them stands on their floor.

Blender's axes, metres: x to the right, y away from the viewer, z up. What stands in the bay stands round the
origin.
"""
import argparse
import math
import os
import random
import sys

import bpy

HALF_TALL = 0.65  # What the pictures show above and below the middle, over the distance.
WIDE = 1.6  # Their shape.
UP = 3.5  # Degrees the camera looks down.
# How wide the pictures are as they are shipped (pixels: the launcher keeps the three in one, `PART` in bay.rs);
# and the curve each is given, a power and a factor: more of the light in the lamps and the beams, less in the
# haze.
SHIPPED = 1536
CURVES = {"dark": (1.0, 1.0), "flood": (1.45, 1.15), "glow": (1.75, 1.15)}


def arguments():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--samples", type=int, default=256)
    parser.add_argument("--size", type=int, default=2048)
    parser.add_argument("--only", default="")
    parser.add_argument("--again", action="store_true")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1:])


def material(name, colour, metal=0.0, rough=0.5, emit=None, strength=0.0, worn=0.0, scale=1.0):
    """A plain one, its roughness and shade uneven where it is `worn`."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    tree = m.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*colour, 1)
    bsdf.inputs["Metallic"].default_value = metal
    bsdf.inputs["Roughness"].default_value = rough
    if emit:
        bsdf.inputs["Emission Color"].default_value = (*emit, 1)
        bsdf.inputs["Emission Strength"].default_value = strength
    if worn > 0:
        where = tree.nodes.new("ShaderNodeTexCoord")
        noise = tree.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 0.35 * scale
        noise.inputs["Detail"].default_value = 9
        noise.inputs["Roughness"].default_value = 0.62
        tree.links.new(where.outputs["Object"], noise.inputs["Vector"])
        ramp = tree.nodes.new("ShaderNodeMapRange")
        ramp.inputs["From Min"].default_value, ramp.inputs["From Max"].default_value = 0.32, 0.7
        ramp.inputs["To Min"].default_value, ramp.inputs["To Max"].default_value = max(0.03, rough - worn), min(1.0, rough + worn)
        tree.links.new(noise.outputs["Fac"], ramp.inputs["Value"])
        tree.links.new(ramp.outputs["Result"], bsdf.inputs["Roughness"])
        shade = tree.nodes.new("ShaderNodeMix")
        shade.data_type = "RGBA"
        a, b = [s for s in shade.inputs if s.type == "RGBA"][:2]
        a.default_value = (*[c * 0.55 for c in colour], 1)
        b.default_value = (*[min(1, c * 1.35) for c in colour], 1)
        tree.links.new(noise.outputs["Fac"], shade.inputs["Factor"])
        tree.links.new(next(s for s in shade.outputs if s.type == "RGBA"), bsdf.inputs["Base Color"])
    return m


def shipped(folder, name):
    """The picture `name` as it was rendered, smaller and by its curve, as a JPEG file."""
    import numpy
    power, factor = CURVES[name]
    picture = bpy.data.images.load(os.path.join(folder, f"{name}.png"))
    # (As it is stored, not turned into light: it is shown as it is.)
    picture.colorspace_settings.name = "Non-Color"
    if picture.size[0] != SHIPPED:
        picture.scale(SHIPPED, round(SHIPPED / WIDE))
    values = numpy.empty(picture.size[0] * picture.size[1] * 4, dtype=numpy.float32)
    picture.pixels.foreach_get(values)
    values = values.reshape(-1, 4)
    values[:, :3] = numpy.clip(numpy.clip(values[:, :3], 0, 1) ** power * factor, 0, 1)
    values[:, 3] = 1
    made = bpy.data.images.new(f"{name} shipped", picture.size[0], picture.size[1], alpha=False)
    made.colorspace_settings.name = "Non-Color"
    made.pixels.foreach_set(values.ravel())
    made.file_format = "JPEG"
    made.save(filepath=os.path.join(folder, f"{name}.jpg"), quality=86)


class Bay:
    """Boxes and tubes gathered by material, one mesh each."""

    def __init__(self):
        self.parts = {}

    def box(self, mat, lo, hi):
        verts, faces = self.parts.setdefault(mat, ([], []))
        k = len(verts)
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        verts += [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
        faces += [[k + i for i in f] for f in ((0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7))]

    def bar(self, mat, a, b, r, sides=8):
        """A round bar from `a` to `b`."""
        from mathutils import Vector
        a, b = Vector(a), Vector(b)
        along = (b - a).normalized()
        side = along.cross(Vector((0, 0, 1)) if abs(along.z) < 0.9 else Vector((1, 0, 0))).normalized()
        up = along.cross(side)
        verts, faces = self.parts.setdefault(mat, ([], []))
        k = len(verts)
        for end in (a, b):
            for s in range(sides):
                t = 2 * math.pi * s / sides
                verts.append(tuple(end + side * (r * math.cos(t)) + up * (r * math.sin(t))))
        for s in range(sides):
            n = (s + 1) % sides
            faces.append([k + s, k + n, k + sides + n, k + sides + s])
        faces.append([k + s for s in reversed(range(sides))])
        faces.append([k + sides + s for s in range(sides)])

    def plate(self, mat, corners):
        verts, faces = self.parts.setdefault(mat, ([], []))
        k = len(verts)
        verts += corners
        faces.append([k + i for i in range(len(corners))])

    def build(self):
        for mat, (verts, faces) in self.parts.items():
            mesh = bpy.data.meshes.new(mat.name)
            mesh.from_pydata(verts, [], faces)
            mesh.materials.append(mat)
            mesh.update()
            thing = bpy.data.objects.new(mat.name, mesh)
            bpy.context.scene.collection.objects.link(thing)
            if mat.name != "floor" and not mat.name.startswith("paint"):
                bevel = thing.modifiers.new("edges", "BEVEL")
                bevel.width, bevel.segments, bevel.limit_method = 0.04, 1, "ANGLE"


HALF = 25.0  # The walls, either side.
BACK = 46.0  # The far door.
FRONT = -30.0  # Behind the camera.
HIGH = 25.0  # The trusses' feet.


def hall(bay, m):
    rng = random.Random(7)
    # The floor in plates, a hand's breadth between them, and what is painted on it.
    bay.plate(m["floor"], [(-HALF, FRONT, 0), (HALF, FRONT, 0), (HALF, BACK, 0), (-HALF, BACK, 0)])
    for x in range(-24, 25, 6):
        bay.plate(m["seam"], [(x - 0.035, FRONT, 0.004), (x + 0.035, FRONT, 0.004), (x + 0.035, BACK, 0.004), (x - 0.035, BACK, 0.004)])
    for y in range(-26, 46, 6):
        bay.plate(m["seam"], [(-HALF, y - 0.035, 0.004), (HALF, y - 0.035, 0.004), (HALF, y + 0.035, 0.004), (-HALF, y + 0.035, 0.004)])
    ring(bay, m["paint white"], 15.5, 15.9, 0, 360)
    for k in range(24):
        ring(bay, m["paint white"], 14.2 if k % 2 else 13.4, 15.2, k * 15 - 0.45, k * 15 + 0.45)
    ring(bay, m["paint amber"], 16.4, 17.2, 20, 70)
    ring(bay, m["paint amber"], 16.4, 17.2, 110, 160)
    ring(bay, m["paint amber"], 16.4, 17.2, 200, 250)
    ring(bay, m["paint amber"], 16.4, 17.2, 290, 340)
    # The walls: ribs every eight metres, panels between them, a gallery on brackets, pipes.
    for side in (-1, 1):
        wall = side * HALF
        out = lambda d: wall - side * d  # So far out from the wall.
        between = lambda a, b: (min(out(a), out(b)), max(out(a), out(b)))
        bay.box(m["wall"], (min(wall, wall + side), FRONT, 0), (max(wall, wall + side), BACK, HIGH + 6))
        for y in range(-24, 46, 8):
            x0, x1 = between(0, 1.5)
            bay.box(m["rib"], (x0, y - 0.6, 0), (x1, y - 0.42, HIGH + 1))
            bay.box(m["rib"], (x0, y + 0.42, 0), (x1, y + 0.6, HIGH + 1))
            x0, x1 = between(0, 1.2)
            bay.box(m["rib"], (x0, y - 0.45, 0), (x1, y + 0.45, HIGH + 1))
            x0, x1 = between(0, 2.1)
            bay.box(m["dark"], (x0, y - 0.95, 0), (x1, y + 0.95, 1.1))
            # (A knee from the rib to the truss over it.)
            bay.bar(m["rib"], (out(1.2), y, HIGH - 5), (out(5.5), y, HIGH + 0.3), 0.28, 6)
            for z in (3.4, 6.2, 11.6, 14.6, 17.6, 20.6):
                if rng.random() < 0.92:
                    x0, x1 = between(0, 0.22 + 0.16 * rng.random())
                    bay.box(m["panel"], (x0, y + 1.1, z), (x1, y + 6.9, z + 2.5 - 0.35 * rng.random()))
            # (A wall lamp under the gallery.)
            x0, x1 = between(1.5, 1.72)
            bay.box(m["lamp"], (x0, y - 0.09, 6.6), (x1, y + 0.09, 8.0))
        x0, x1 = between(0, 4.2)
        bay.box(m["dark"], (x0, FRONT, 9.0), (x1, BACK, 9.3))
        x0, x1 = between(3.95, 4.2)
        bay.box(m["rib"], (x0, FRONT, 8.75), (x1, BACK, 9.45))
        for z in (9.95, 10.45):
            bay.bar(m["rib"], (out(4.05), FRONT, z), (out(4.05), BACK, z), 0.045, 6)
        for y in range(-28, 46, 2):
            bay.bar(m["rib"], (out(4.05), y, 9.3), (out(4.05), y, 10.45), 0.045, 6)
        for k, (z, r) in enumerate(((12.6, 0.32), (13.5, 0.2), (22.4, 0.42))):
            bay.bar(m["pipe"], (out(1.9 + 0.1 * k), FRONT, z), (out(1.9 + 0.1 * k), BACK, z), r, 12)
        # Stores along the wall, out of the way.
        y = 6.0
        while y < 40:
            w, d, h = 1.6 + 2.2 * rng.random(), 1.8 + 1.4 * rng.random(), 1.2 + 1.8 * rng.random()
            x0, x1 = between(2.6, 2.6 + d)
            bay.box(m["crate"] if rng.random() < 0.6 else m["dark"], (x0, y, 0), (x1, y + w, h))
            if rng.random() < 0.4:
                bay.box(m["crate"], (x0 + 0.2, y + 0.2, h), (x1 - 0.2, y + w - 0.3, h + 0.9))
            y += w + 0.5 + 3.5 * rng.random()
    # The far wall and its door: two leaves in ribs, a brow over them, the frame they run in.
    bay.box(m["wall"], (-HALF, BACK, 0), (HALF, BACK + 1, HIGH + 6))
    for side in (-1, 1):
        for k in range(5):
            x = side * (0.35 + 2.9 * k)
            bay.box(m["door"], (min(x, x + side * 2.7), BACK - 0.7, 0.2), (max(x, x + side * 2.7), BACK - 0.35, 17.2))
        for z in (3.2, 7.4, 11.6, 15.8):
            bay.box(m["rib"], (min(side * 0.35, side * 14.8), BACK - 1.0, z), (max(side * 0.35, side * 14.8), BACK - 0.6, z + 0.5))
        bay.box(m["rib"], (min(side * 14.9, side * 16.6), BACK - 1.8, 0), (max(side * 14.9, side * 16.6), BACK, 19.6))
        # (The lamps at the far end: a tall one in each jamb, and along the door's brow.)
        bay.box(m["far lamp"], (min(side * 15.5, side * 15.95), BACK - 1.95, 1.2), (max(side * 15.5, side * 15.95), BACK - 1.8, 16.8))
        bay.box(m["far lamp"], (min(side * 21.0, side * 21.3), BACK - 0.25, 1.0), (max(side * 21.0, side * 21.3), BACK - 0.05, 14.0))
    bay.box(m["rib"], (-16.6, BACK - 1.8, 17.6), (16.6, BACK, 19.6))
    bay.box(m["far lamp"], (-13.5, BACK - 1.95, 18.3), (13.5, BACK - 1.8, 18.75))
    # Trusses across, and two rails along that a crane runs on.
    for y in range(-24, 46, 8):
        for z in (HIGH + 0.4, HIGH + 3.2):
            bay.bar(m["rib"], (-HALF, y, z), (HALF, y, z), 0.24, 6)
        for k in range(16):
            x = -HALF + k * (2 * HALF / 16)
            step = 2 * HALF / 16
            a, b = (HIGH + 0.4, HIGH + 3.2) if k % 2 else (HIGH + 3.2, HIGH + 0.4)
            bay.bar(m["rib"], (x, y, a), (x + step, y, b), 0.12, 6)
    for x in (-12.0, 12.0):
        bay.box(m["rib"], (x - 0.4, FRONT, HIGH - 0.9), (x + 0.4, BACK, HIGH))
    bay.box(m["crane"], (-12.6, 25.0, HIGH - 2.6), (12.6, 26.6, HIGH - 0.9))
    bay.box(m["crane"], (4.0, 24.4, HIGH - 4.0), (6.8, 27.2, HIGH - 2.4))
    for x in (4.9, 5.9):
        bay.bar(m["dark"], (x, 25.8, HIGH - 4.0), (x, 25.8, HIGH - 8.2), 0.06, 6)
    bay.box(m["crane"], (4.6, 25.3, HIGH - 9.0), (6.2, 26.3, HIGH - 8.1))
    bay.box(m["roof"], (-HALF, FRONT, HIGH + 5.0), (HALF, BACK, HIGH + 5.4))


def ring(bay, mat, inner, outer, start, end):
    """A ring's arc painted on the floor (degrees)."""
    n = max(2, int(abs(end - start) / 3))
    for k in range(n):
        a, b = (math.radians(start + (end - start) * (k + j) / n) for j in (0, 1))
        bay.plate(mat, [(r * math.cos(t), r * math.sin(t), 0.008) for r, t in ((inner, a), (outer, a), (outer, b), (inner, b))])


FLOODS = [(-15.0, 12.0), (0.0, 12.0), (15.0, 12.0), (-15.0, 28.0), (0.0, 28.0), (15.0, 28.0), (-9.0, -4.0), (9.0, -4.0)]


def lights(bay, m):
    """The floodlights in the trusses, those at the far end, the sky: each set apart by its name."""
    from mathutils import Vector
    for k, (x, y) in enumerate(FLOODS):
        z = HIGH - 1.4
        bay.bar(m["dark"], (x, y, z), (x, y, z + 1.0), 0.85, 20)
        bay.bar(m["flood lamp"], (x, y, z - 0.05), (x, y, z), 0.72, 20)
        lamp = bpy.data.lights.new(f"flood {k}", "SPOT")
        lamp.energy, lamp.spot_size, lamp.spot_blend, lamp.shadow_soft_size = 105000, math.radians(30), 0.35, 0.35
        lamp.color = (1.0, 0.95, 0.86)
        thing = bpy.data.objects.new(lamp.name, lamp)
        thing.location = (x, y, z - 0.2)
        aim = Vector((x * 0.42, y * 0.55 + 0.5, 0)) - thing.location
        thing.rotation_euler = aim.to_track_quat("-Z", "Y").to_euler()
        bpy.context.scene.collection.objects.link(thing)
    for side in (-1, 1):
        lamp = bpy.data.lights.new(f"glow {side}", "AREA")
        lamp.shape, lamp.size, lamp.size_y, lamp.energy = "RECTANGLE", 0.6, 15.5, 9000
        thing = bpy.data.objects.new(lamp.name, lamp)
        thing.location = (side * 15.7, BACK - 2.1, 9)
        thing.rotation_euler = (math.radians(90), 0, 0)
        bpy.context.scene.collection.objects.link(thing)
    lamp = bpy.data.lights.new("glow brow", "AREA")
    lamp.shape, lamp.size, lamp.size_y, lamp.energy = "RECTANGLE", 27.0, 0.5, 8000
    thing = bpy.data.objects.new(lamp.name, lamp)
    thing.location = (0, BACK - 2.1, 18.5)
    thing.rotation_euler = (math.radians(80), 0, 0)
    bpy.context.scene.collection.objects.link(thing)
    # The night sky, through the roof's lights.
    lamp = bpy.data.lights.new("sky", "AREA")
    lamp.shape, lamp.size, lamp.size_y, lamp.energy, lamp.color = "RECTANGLE", 34.0, 60.0, 5200, (0.42, 0.62, 1.0)
    thing = bpy.data.objects.new(lamp.name, lamp)
    thing.location = (0, 10, HIGH + 4.6)
    bpy.context.scene.collection.objects.link(thing)
    # A little from behind the viewer, so that the near walls are not lost.
    lamp = bpy.data.lights.new("sky near", "AREA")
    lamp.shape, lamp.size, lamp.size_y, lamp.energy, lamp.color = "RECTANGLE", 30.0, 12.0, 900, (0.5, 0.66, 1.0)
    thing = bpy.data.objects.new(lamp.name, lamp)
    thing.location = (0, -27, 14)
    thing.rotation_euler = (math.radians(70), 0, 0)
    bpy.context.scene.collection.objects.link(thing)


def haze():
    cube = bpy.data.meshes.new("air")
    x, y0, y1, z = HALF + 2, FRONT + 1, BACK + 2, HIGH + 5
    cube.from_pydata([(-x, y0, -1), (x, y0, -1), (x, y1, -1), (-x, y1, -1), (-x, y0, z), (x, y0, z), (x, y1, z), (-x, y1, z)], [],
                     [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
    m = bpy.data.materials.new("air")
    m.use_nodes = True
    tree = m.node_tree
    tree.nodes.clear()
    out = tree.nodes.new("ShaderNodeOutputMaterial")
    air = tree.nodes.new("ShaderNodeVolumeScatter")
    air.inputs["Density"].default_value = 0.0062
    air.inputs["Anisotropy"].default_value = 0.35
    tree.links.new(air.outputs[0], out.inputs["Volume"])
    cube.materials.append(m)
    thing = bpy.data.objects.new("air", cube)
    bpy.context.scene.collection.objects.link(thing)


def camera(scene):
    data = bpy.data.cameras.new("eye")
    data.sensor_fit = "VERTICAL"
    data.angle_y = 2 * math.atan(HALF_TALL)
    data.clip_end = 400
    thing = bpy.data.objects.new("eye", data)
    thing.location = (0, -21.5, 4.9)
    thing.rotation_euler = (math.radians(90 - UP), 0, 0)
    scene.collection.objects.link(thing)
    scene.camera = thing


def main():
    args = arguments()
    os.makedirs(args.out, exist_ok=True)
    only = [name for name in args.only.split(",") if name] or list(CURVES)
    if args.again:
        for name in only:
            shipped(args.out, name)
        return
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    scene = bpy.context.scene
    m = {
        "floor": material("floor", (0.035, 0.037, 0.04), 0.55, 0.26, worn=0.15, scale=1.4),
        "seam": material("seam", (0.004, 0.004, 0.005), 0.0, 0.8),
        "paint white": material("paint white", (0.34, 0.34, 0.33), 0.0, 0.42, worn=0.2, scale=6),
        "paint amber": material("paint amber", (0.50, 0.29, 0.05), 0.0, 0.42, worn=0.2, scale=6),
        "wall": material("wall", (0.05, 0.053, 0.058), 0.6, 0.55, worn=0.2),
        "panel": material("panel", (0.085, 0.09, 0.098), 0.75, 0.45, worn=0.25, scale=2),
        "rib": material("rib", (0.11, 0.115, 0.12), 0.85, 0.4, worn=0.2, scale=3),
        "pipe": material("pipe", (0.13, 0.12, 0.10), 0.9, 0.35, worn=0.2, scale=4),
        "dark": material("dark", (0.022, 0.023, 0.025), 0.6, 0.5, worn=0.2),
        "door": material("door", (0.10, 0.106, 0.115), 0.8, 0.42, worn=0.25, scale=1.5),
        "crate": material("crate", (0.075, 0.08, 0.06), 0.2, 0.6, worn=0.2, scale=3),
        "crane": material("crane", (0.36, 0.22, 0.05), 0.3, 0.45, worn=0.25, scale=2),
        "roof": material("roof", (0.03, 0.03, 0.033), 0.4, 0.7),
        "lamp": material("lamp", (0.2, 0.2, 0.2), 0, 0.5, (1.0, 0.62, 0.25), 3.2),
        "far lamp": material("far lamp", (0.2, 0.2, 0.2), 0, 0.5, (1, 1, 1), 16.0),
        "flood lamp": material("flood lamp", (0.2, 0.2, 0.2), 0, 0.5, (1.0, 0.95, 0.86), 60.0),
    }
    bay = Bay()
    hall(bay, m)
    lights(bay, m)
    bay.build()
    haze()
    camera(scene)
    # (The roof lets the sky's light in: it is there for the eye alone.)
    bpy.data.objects["roof"].visible_shadow = False
    bpy.data.objects["roof"].visible_diffuse = False
    scene.world = bpy.data.worlds.new("dark")
    scene.world.use_nodes = True
    next(n for n in scene.world.node_tree.nodes if n.type == "BACKGROUND").inputs[1].default_value = 0

    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
            for device in prefs.devices:
                device.use = device.type == kind
            scene.cycles.device = "GPU"
            break
        except TypeError:
            continue
    scene.cycles.samples = args.samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.015
    scene.cycles.use_denoising = True
    scene.cycles.volume_bounces = 1
    scene.cycles.max_bounces = 8
    scene.cycles.sample_clamp_indirect = 6
    scene.render.resolution_x, scene.render.resolution_y = args.size, round(args.size / WIDE)
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "Standard"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_depth = "16"

    # Each picture: the lights it is lit by, and the lamps seen burning in it. (The far lamps in the floods'
    # white too: whatever colour the launcher gives their light, they burn white at the heart.)
    sets = {"dark": ("sky",), "flood": ("flood",), "glow": ("glow",)}
    burning = {"dark": {"lamp": 3.2}, "flood": {"flood lamp": 60.0, "far lamp": 0.55}, "glow": {"far lamp": 16.0}}
    for name, on in sets.items():
        if name not in only:
            continue
        for thing in bpy.data.objects:
            if thing.type == "LIGHT":
                thing.hide_render = not thing.name.startswith(on)
        for mat in ("lamp", "flood lamp", "far lamp"):
            bsdf = next(n for n in m[mat].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            bsdf.inputs["Emission Strength"].default_value = burning[name].get(mat, 0.0)
        scene.render.filepath = os.path.join(args.out, f"{name}.png")
        bpy.ops.render.render(write_still=True)
        shipped(args.out, name)
        print("made", scene.render.filepath, flush=True)


main()
