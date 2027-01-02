"""Renders TA Reborn's city buildings (city.py) in Blender, to look at them as they are made: each from high up, as
TA painted its buildings, and from low before it, with the surfaces crates/ta_render/src/shaders/city.wgsl gives them.

    "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" -b --factory-startup -P tools/features/city_look.py --
        --out <folder, given whole> [--only 06,12b] [--lod 0] [--city <folder, given whole>]
"""
import argparse
import math
import os
import sys

import bpy
from mathutils import Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
# As city.wgsl has them: how steep a relief is at either end, and the colours (linear) of bare steel, of glass, of
# lamplight, and of what each surface is stained with.
SLOPE = 1.6
STEEL = (0.0612, 0.0666, 0.0648)
GLASS = (0.02, 0.032, 0.036)
LAMP = (1.0, 0.66, 0.3)
STAIN = {"plating": (0.0545, 0.0252, 0.0137), "rubble": (0.0482, 0.0356, 0.0232), "steel": (0.0887, 0.0273, 0.0116)}
SOOT = (0.0396, 0.0313, 0.0212)


def arguments():
    p = argparse.ArgumentParser(prog="city_look.py")
    p.add_argument("--out", required=True)
    p.add_argument("--only", default="", help="buildings, as 06 (whole), 06b (its wreck), 06c (its frame)")
    p.add_argument("--lod", type=int, default=0)
    p.add_argument("--city", default=os.path.join(ROOT, "crates", "ta_render", "features", "city"))
    return p.parse_args(sys.argv[sys.argv.index("--") + 1:])


class Nodes:
    """A material's nodes, put together by what they work out."""

    def __init__(self, material):
        material.use_nodes = True
        self.tree = material.node_tree
        self.tree.nodes.clear()

    def new(self, kind, **settings):
        n = self.tree.nodes.new("ShaderNode" + kind)
        for key, value in settings.items():
            setattr(n, key, value)
        return n

    def into(self, value, socket):
        if hasattr(value, "links"):
            self.tree.links.new(value, socket)
        else:
            socket.default_value = value

    def math(self, operation, a, b):
        n = self.new("Math", operation=operation)
        self.into(a, n.inputs[0])
        self.into(b, n.inputs[1])
        return n.outputs[0]

    def mix(self, share, a, b, blend="MIX"):
        n = self.new("Mix", data_type="RGBA", blend_type=blend)
        self.into(share, n.inputs[0])
        self.into(a, n.inputs[6])
        self.into(b, n.inputs[7])
        return n.outputs[2]


def surface(material, kind, folder):
    """The surface `kind`, as city.wgsl draws it. Gives the node that holds its own colour, each building's."""
    n = Nodes(material)
    lit = n.new("BsdfPrincipled")
    n.into(lit.outputs[0], n.new("OutputMaterial").inputs[0])
    vertex = n.new("VertexColor")
    open_sky = n.new("SeparateColor")
    n.into(vertex.outputs["Color"], open_sky.inputs[0])
    picture = n.new("TexImage", image=bpy.data.images.load(os.path.join(folder, kind + ".png"), check_existing=True))
    picture.image.alpha_mode = "CHANNEL_PACKED"
    held = n.new("SeparateColor")
    n.into(picture.outputs[0], held.inputs[0])
    light, second, third, fourth = held.outputs[0], held.outputs[1], held.outputs[2], picture.outputs["Alpha"]
    own = n.new("RGB")
    bright = n.math("MULTIPLY", n.math("MULTIPLY", light, 2.0), open_sky.outputs[0])
    if kind == "panes":
        # (How much is glass, how much of a lamp shows through, whether it is there at all.)
        colour = n.mix(second, own.outputs[0], (*GLASS, 1))
        bright = n.math("MULTIPLY", bright, n.math("ADD", n.math("MULTIPLY", fourth, 0.94), 0.06))
        n.into(n.math("SUBTRACT", 0.75, n.math("MULTIPLY", second, 0.68)), lit.inputs["Roughness"])
        n.into(n.math("MULTIPLY", n.math("MULTIPLY", vertex.outputs["Alpha"], third), 1.6), lit.inputs["Emission Strength"])
        lit.inputs["Emission Color"].default_value = (*LAMP, 1)
    else:
        # (Its slope along u and v, and how stained it is.)
        colour = n.mix(fourth, own.outputs[0], (*STAIN.get(kind, SOOT), 1))
        lit.inputs["Roughness"].default_value = 0.55 if kind in ("plating", "steel") else 0.9
        level = n.new("CombineXYZ")
        n.into(n.math("SUBTRACT", 0.5, n.math("MULTIPLY", n.math("SUBTRACT", second, 0.5), SLOPE)), level.inputs[0])
        n.into(n.math("ADD", 0.5, n.math("MULTIPLY", n.math("SUBTRACT", third, 0.5), SLOPE)), level.inputs[1])
        level.inputs[2].default_value = 1.0
        turned = n.new("NormalMap")
        n.into(level.outputs[0], turned.inputs[1])
        n.into(turned.outputs[0], lit.inputs["Normal"])
    grey = n.new("CombineColor")
    for i in range(3):
        n.into(bright, grey.inputs[i])
    n.into(n.mix(1.0, colour, grey.outputs[0], "MULTIPLY"), lit.inputs["Base Color"])
    return own


def own_colour(kind, stone, paint):
    """What a surface's own colour is, of a building of this stone and this paint (linear)."""
    return {"plating": paint, "steel": STEEL, "rubble": [c * 0.83 for c in stone], "panes": [c * 0.45 for c in stone]}.get(kind, stone)


def scene():
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    try:
        cycles = bpy.context.preferences.addons["cycles"].preferences
        cycles.compute_device_type = "OPTIX"
        cycles.get_devices()
        for d in cycles.devices:
            d.use = True
        s.cycles.device = "GPU"
    except (KeyError, TypeError) as e:
        print("rendering on the processor:", e)
    s.cycles.samples = 48
    s.cycles.use_denoising = True
    s.view_settings.view_transform = "Standard"
    sky = bpy.data.worlds.new("sky")
    s.world = sky
    sky.use_nodes = True
    back = next(n for n in sky.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs[0].default_value = (0.55, 0.66, 0.8, 1)
    back.inputs[1].default_value = 0.55
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle = 3.4, 0.02
    sun.rotation_euler = (math.radians(42), 0, math.radians(-40))
    s.collection.objects.link(sun)
    bpy.ops.mesh.primitive_plane_add(size=3000)
    ground = bpy.data.materials.new("ground")
    ground.use_nodes = True
    next(n for n in ground.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (0.12, 0.115, 0.1, 1)
    bpy.context.object.data.materials.append(ground)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.clip_end = 5000
    s.collection.objects.link(camera)
    s.camera = camera
    return s, camera


def main():
    a = arguments()
    os.makedirs(a.out, exist_ok=True)
    only = {"city_" + o for o in a.only.split(",") if o}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(a.city, "city.glb"))
    owns = {m.name.split(".")[0]: surface(m, m.name.split(".")[0], a.city) for m in bpy.data.materials}
    built = {o.name.split(".")[0]: o["built"] for o in bpy.data.objects if "built" in o}
    s, camera = scene()
    buildings = [o for o in bpy.data.objects if o.type == "MESH" and ".lod" in o.name]
    for o in buildings:
        o.hide_render = True
    for o in buildings:
        name, lod = o.name.split(".lod")
        if int(lod) != a.lod or (only and name not in only):
            continue
        # (Its texture coordinates are whole steps, the node's `uv` how much each is. Blender counts v from below.)
        steps = o.data.uv_layers[0].data
        uv = [0.0] * (len(steps) * 2)
        steps.foreach_get("uv", uv)
        for i in range(0, len(uv), 2):
            uv[i], uv[i + 1] = uv[i] * o["uv"], 1.0 - (1.0 - uv[i + 1]) * o["uv"]
        steps.foreach_set("uv", uv)
        for kind, own in owns.items():
            own.outputs[0].default_value = (*own_colour(kind, list(built[name]["stone"]), list(built[name]["paint"])), 1)
        o.hide_render = False
        box = [o.matrix_world @ Vector(c) for c in o.bound_box]
        tall, wide = max(v.z for v in box), max(max(abs(v.x), abs(v.y)) for v in box)
        # From sixty degrees up and far off, as TA's painters had it.
        up, down = tall * 0.5 + wide * 0.9, wide
        camera.data.type = "ORTHO"
        camera.data.ortho_scale = max(2.2 * wide, up + down)
        s.render.resolution_x, s.render.resolution_y = int(6.6 * wide), int(3 * (up + down))
        way = Vector((0, -math.cos(math.radians(60)), math.sin(math.radians(60))))
        camera.location = Vector((0, (up - down) / 2 / way.z, 0)) + way * 1500
        camera.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
        s.render.filepath = os.path.join(a.out, name + "_above.png")
        bpy.ops.render.render(write_still=True)
        # From low, before it and to its right.
        camera.data.type = "PERSP"
        camera.data.angle = math.radians(40)
        s.render.resolution_x, s.render.resolution_y = 760, 640
        middle, way = Vector((0, 0, tall * 0.45)), Vector((0.55, -0.95, 0.5)).normalized()
        camera.location = middle + way * max(tall, wide * 1.7) * 1.95
        camera.rotation_euler = (middle - camera.location).to_track_quat("-Z", "Y").to_euler()
        s.render.filepath = os.path.join(a.out, name + "_low.png")
        bpy.ops.render.render(write_still=True)
        o.hide_render = True


main()
