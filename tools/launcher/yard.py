"""The yard TA Reborn's logo is built in, at the head of the launcher's About page (apps/ta_launcher/yard/*, drawn by
apps/ta_launcher/src/pages/yard.rs): original art. The logo's plate (tools/branding/render.py) hangs on a riveted wall
under lamps, and every light that plays over it was rendered here: the launcher adds them up as they come and go.

    python tools/launcher/yard.py prepare <work>     # the letters' metal and the wall's, first
    "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe" -b --factory-startup -P tools/launcher/yard.py -- \\
        render <work> [--only wall,whole,...] [--samples 256] [--draft]
    python tools/launcher/yard.py pack <work> [--out apps/ta_launcher/yard]

`<work>` is a folder given whole (Blender reads a relative one from the drive's root); all of it takes about ten minutes
on a fast card. What there is, on the logo's own page (points: x to the right, y down, the plate about 1240 across):

- `wall`, `far`: the wall by lamplight with the plate's shadow on it, and more of it to the right;
- `whole`: the logo with its last letter whole; `open`: what is about that letter while it is nothing but a lattice;
- `last`: where that letter's metal is, and `hole`: the lattice in the hole of the plate (red and green of one picture);
- `lathe`, `spill`: what the nanolathe's light adds to the logo and to the wall, from each of the places it works at;
- `glint`: what a tube of light adds to the logo, carried across it.

What a light adds is the picture by it less the picture without it, both as they are seen: added up they are exact."""
import argparse
import math
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, "..", "branding"), os.path.join(HERE, "..", "look")]
sys.dont_write_bytecode = True

# The line the last letter is built along: a place on it, and which way there is none of it yet (as in render.py).
LAST, ONWARD = (1262, 470), (.86, -.51)
# How far beyond it the nanolathe is at work, from before the letter to past it; and how far the tube of light has been
# carried. (`LATHE` and `GLINT` in yard.rs.)
LATHE = [-160 + 85 * k for k in range(6)]
GLINT = [-1050 + 150 * k for k in range(15)]
# What each picture shows of the page (`WALL`, `FAR`, `LOGO`, `OPEN` and `SPILL` there), and how many pixels a point of
# it is shipped at.
WALL, FAR, LOGO, OPEN, SPILL = (-300, -120, 1620, 1020), (1620, -120, 2840, 1020), (176, 110, 1436, 790), (1096, 110, 1436, 790), (1000, -60, 2000, 1000)
FINE = {"wall": 2048 / 1920, "far": .7, "whole": 1.3, "open": 1.3, "last": 1.3, "hole": 1.3, "lathe": .54, "glint": .54, "spill": .33}
# How deep the wall stands behind the letters' faces.
DEEP = -235


# ------------------------------------------------------------------------------ the scene

def scene(work):
    """The logo and the wall, in groups that are shown and hidden, and the lights by name."""
    import bmesh
    import bpy
    from mathutils import Vector
    import letters
    import render as R
    V = R.V
    stuff = R.Stuff(work)

    def plates():
        n = R.Nodes("wall")
        p = n.coord()

        def tiled(name, data):
            t = n.new("ShaderNodeTexImage")
            t.image = bpy.data.images.load(os.path.join(work, name), check_existing=True)
            if data:
                t.image.colorspace_settings.name = "Non-Color"
            t.extension, t.interpolation = "REPEAT", "Cubic"
            m = n.new("ShaderNodeMapping")
            n.put(m.inputs[0], p)
            m.inputs["Scale"].default_value = (100 / 1900, 100 / 1900, 1)
            m.inputs["Location"].default_value = (.37, .21, 0)
            n.put(t.inputs[0], m.outputs[0])
            return t.outputs[0]
        blot, fine = n.noise(p, .55, 8, .62), n.noise(n.scaled(p, 1.0, 14), 2.0, 6, .7)
        col = n.mix(1.0, tiled("wall.png", False), (1.9, 2.0, 2.2, 1), "MULTIPLY")
        col = n.mix(n.math("MULTIPLY", blot, .55), col, R.srgb("#191817"))
        col = n.mix(n.math("MULTIPLY", n.edges(2.2), 2.4, clamp=True), col, R.srgb("#6d747b"))
        col = n.mix(n.math("SUBTRACT", 1.0, n.ao(26)), col, R.srgb("#060606"))
        rough = n.math("ADD", .34, n.math("MULTIPLY", blot, .32))
        relief = n.math("ADD", n.math("MULTIPLY", tiled("wall_height.png", True), .8), n.math("MULTIPLY", fine, .12))
        return n.finish(col, rough, .7, n.bump(relief, .38, 7))

    def wall():
        """Bays of a few great plates each, no two alike, bolted at their edges; a rib between one bay and the next."""
        mat, lots = plates(), random.Random(12)
        bm = bmesh.new()
        bm.faces.new([bm.verts.new(V(x, y, DEEP - 14)) for x, y in ((-2400, 2100), (4000, 2100), (4000, -1200), (-2400, -1200))])
        bm.normal_update()
        R.add("wall", bm, stuff.gun)

        def plate(x0, y0, x1, y1):
            up, c = lots.choice((0, 0, 0, 5, 9, -5)), 13
            x0, y0, x1, y1 = x0 + 2.5, y0 + 2.5, x1 - 2.5, y1 - 2.5
            R.prism([(x0 + c, y0), (x1 - c, y0), (x1, y0 + c), (x1, y1 - c), (x1 - c, y1), (x0 + c, y1), (x0, y1 - c), (x0, y0 + c)], DEEP - 14, DEEP + up, mat, 2.6)
            n = max(1, round((x1 - x0) / 230))
            for k in range(n + 1):
                for at in (y0 + 24, y1 - 24):
                    x = x0 + 24 + (x1 - x0 - 48) * k / n
                    R.rounded(R.prism([(x + 7 * math.cos(t * math.tau / 14), at + 7 * math.sin(t * math.tau / 14)) for t in range(14)], DEEP + up, DEEP + up + 4.5, stuff.gun, 2.2))
        bay, rib = 860, 64
        for x in range(-1260, 3300, bay + rib):
            y = -1040
            while y < 1900:
                high, cut = lots.choice((250, 330, 330, 420)), lots.choice((None, None, .5, .34, .66))
                for a, b in ((0, 1),) if cut is None else ((0, cut), (cut, 1)):
                    plate(x + bay * a, y, x + bay * b, y + high)
                y += high
            for inset, z0, z1, of, bevel in ((4, -14, 16, mat, 3), (18, 0, 34, stuff.gun, 4)):
                a, b = x + bay + inset, x + bay + rib - inset
                R.prism([(a, -1200), (b, -1200), (b, 2100), (a, 2100)], DEEP + z0, DEEP + z1, of, bevel)
            for at in range(-1000, 1900, 170):
                R.bolt(x + bay + rib / 2, at, 9, DEEP + 34, stuff.steel)

    groups = {}

    def group(name, make):
        before = set(bpy.data.objects)
        make()
        groups.setdefault(name, []).extend(o for o in bpy.data.objects if o not in before)

    wide = 1220 / letters.layout("REBORN", h=336, gap=11)[1]
    word = letters.layout("REBORN", 800 - 610, 306, 336, 11, wide)[0]
    before_it = (V(-400, 470, 0), Vector((*R.BUILT[1], 0)).normalized())
    small = 1030 / letters.layout("TOTAL ANNIHILATION", h=78, gap=74)[1]
    group("letters", lambda: [R.slab(polys, 0, 230, 1.7, stuff) for polys in word[:-1]])
    group("last", lambda: R.slab(word[-1], 0, 230, 1.7, stuff))
    group("lattice", lambda: R.slab(word[-1], 0, 230, 1.7, stuff, before_it, 27))
    group("letters", lambda: R.word("TOTAL ANNIHILATION", 800 - 515, 178, 76, 74, 34, 50, small, 1.1, stuff, None, 19, stuff.small))
    group("plate", lambda: R.torn_plate(stuff))
    group("plate", lambda: R.behind(stuff))
    group("hole", lambda: R.plate_to_come(stuff, R.left_of_it))
    group("wall", wall)

    def lamps():
        """What hangs over the yard, hooded: its light down the wall."""
        for x in range(-950, 3400, 600):
            l = bpy.data.lights.new("Lamp", "SPOT")
            l.energy, l.spot_size, l.spot_blend, l.shadow_soft_size = 2900, math.radians(74), .9, .25
            l.color = (1.0, .90, .74) if (x + 950) // 600 % 2 == 0 else (.86, .94, 1.0)
            ob = bpy.data.objects.new("Lamp", l)
            bpy.context.scene.collection.objects.link(ob)
            ob.location = V(x, -330, 60)
            ob.rotation_euler = (V(x, 420, DEEP) - ob.location).to_track_quat("-Z", "Y").to_euler()

    def lathe(d):
        """The nanolathe `d` beyond the line, and what of its light goes past the plate's edge on to the wall."""
        for x, y, z, power in ((1300, 470, 150, 62), (1220, 690, 120, 34), (1400, 300, 140, 44)):
            x, y = x + ONWARD[0] * d, y + ONWARD[1] * d
            R.area(x, y, z, 60, 60, power, (.25, 1.0, .32), (x - 120, y + 60, -40))
        R.area(1500 + .35 * d, 470 + ONWARD[1] * d * .8, -70, 40, 150, 34, (.25, 1.0, .32), (1620, 560, DEEP))

    def tube(t):
        """A long tube of light close over the letters, along the line, carried across it."""
        l = bpy.data.lights.new("Tube", "AREA")
        l.shape, l.size, l.size_y, l.energy, l.color = "RECTANGLE", 26, .3, 1000, (1.0, .985, .94)
        ob = bpy.data.objects.new("Tube", l)
        bpy.context.scene.collection.objects.link(ob)
        ob.location = V(800 + ONWARD[0] * t, 470 + ONWARD[1] * t * .3, 250)
        ob.rotation_euler = (0, 0, math.atan2(-ONWARD[0], -ONWARD[1]))
        ob.visible_camera = False
    return groups, {"day": lambda: R.light(True, ()), "lamps": lamps, "lathe": lathe, "tube": tube}


def render(a):
    import bpy
    import render as R
    if not os.path.isabs(a.work):
        raise SystemExit("the work folder: its whole path")
    R.fresh()
    random.seed(7)
    groups, lights = scene(a.work)
    eye = R.camera(24 if a.draft else a.samples, .15)
    eye.data.type, eye.data.lens = "PERSP", 40
    eye.location = (0, 0, 40 / 36 * 16)
    s, built = bpy.context.scene, set(bpy.data.objects)

    def shoot(name, view, fine, seen, by, held=(), behind=()):
        """What `view` shows of the page: the groups `seen`, with those `held` cut out of it and those `behind` only casting
        their shadows on it, `by` those lights."""
        for which, obs in groups.items():
            for ob in obs:
                ob.hide_render = which not in (*seen, *held, *behind)
                ob.is_holdout, ob.visible_camera = which in held, which not in behind
        for ob in [o for o in bpy.data.objects if o not in built]:
            bpy.data.objects.remove(ob)
        if "day" not in by:
            R.sky("#000000", "#000000", "#000000", (0, 0, 1), .1, 0.0)
        for light in by:
            lights[light[0]](light[1]) if isinstance(light, tuple) else lights[light]()
        (x0, y0, x1, y1), wide = view, view[2] - view[0]
        high = y1 - y0
        # (The same eye for every picture: only what of its film is kept changes.)
        eye.data.sensor_fit, eye.data.sensor_width = "HORIZONTAL", 36 * wide / 1600
        eye.data.shift_x, eye.data.shift_y = ((x0 + x1) / 2 - 800) / wide, -((y0 + y1) / 2 - 450) / wide
        fine = fine * (.4 if a.draft else 1)
        s.render.resolution_x, s.render.resolution_y = round(wide * fine), round(high * fine)
        s.render.filepath = os.path.join(a.work, "yard", name + ".png")
        bpy.ops.render.render(write_still=True)
        print("RENDERED", name, flush=True)

    logo, open_ = ("letters", "last", "plate"), ("letters", "lattice", "plate")
    wanted = a.only.split(",") if a.only else ["wall", "far", "whole", "open", "plain", "lathe", "glint", "spill", "hole", "last"]
    for what in wanted:
        if what in ("wall", "far"):
            shoot(what, {"wall": WALL, "far": FAR}[what], FINE[what] * 1.25, ("wall",), ("day", "lamps"), behind=logo)
        elif what in ("whole", "open"):
            shoot(what, LOGO, 2.0, {"whole": logo, "open": open_}[what], ("day",))
        elif what == "plain":
            shoot("plain", LOGO, .81, logo, ("day",))
            shoot("bare", SPILL, .5, ("wall",), ("day", "lamps"), behind=logo)
        elif what == "lathe":
            for k, d in enumerate(LATHE):
                shoot(f"lathe_{k}", LOGO, .81, logo, ("day", ("lathe", d)))
        elif what == "glint":
            for k, t in enumerate(GLINT):
                shoot(f"glint_{k:02d}", LOGO, .81, logo, ("day", ("tube", t)))
        elif what == "spill":
            for k, d in enumerate(LATHE):
                shoot(f"spill_{k}", SPILL, .5, ("wall",), ("day", "lamps", ("lathe", d)), behind=logo)
        elif what == "hole":
            shoot("hole", LOGO, 2.0, ("hole",), (), held=logo)
        elif what == "last":
            for ob in groups["last"]:
                ob.data.materials.clear()
                ob.data.materials.append(R.Nodes("there").light("#ffffff", 1.0))
            shoot("last", LOGO, 2.0, ("last",), (), held=("letters", "plate"))
        else:
            raise SystemExit(f"{what}: no such picture")


# ------------------------------------------------------------------------ before and after

def prepare(a):
    import numpy as np
    from PIL import Image
    import logo
    import wall
    os.makedirs(os.path.join(a.work, "yard"), exist_ok=True)
    logo.armour(a.work)
    rng = np.random.default_rng(1997)
    height = wall.relief(rng) + .12 * (wall.clouds(90, 5) - .5)
    Image.fromarray((np.clip((height + 3) / 6, 0, 1) * 65535).astype(np.uint16)).save(os.path.join(a.work, "wall_height.png"))
    Image.fromarray(wall.wall()).save(os.path.join(a.work, "wall.png"))


def pack(a):
    import numpy as np
    from PIL import Image

    def there(name):
        """A picture as light over nothing: its colours by as much as there is of it, and that."""
        p = np.asarray(Image.open(os.path.join(a.work, "yard", name + ".png")).convert("RGBA"), np.float32) / 255
        return np.concatenate([p[..., :3] * p[..., 3:], p[..., 3:]], 2)

    def made(p, view, fine):
        size = (round((view[2] - view[0]) * fine), round((view[3] - view[1]) * fine))
        return np.clip(np.stack([np.asarray(Image.fromarray(p[..., k], "F").resize(size, Image.LANCZOS)) for k in range(p.shape[2])], 2), 0, 1)

    def part(p, of, view):
        """What of a picture of `of` shows `view`."""
        k = p.shape[1] / (of[2] - of[0])
        x0, y0, x1, y1 = (round((v - of[i % 2]) * k) for i, v in enumerate(view))
        return p[y0:y1, x0:x1]

    def save(name, picture, quality=88):
        path = os.path.join(a.out, name)
        how = {"optimize": True} if name.endswith(".png") else {"quality": quality, "subsampling": 0, "optimize": True}
        picture = (np.clip(picture, 0, 1) * 255 + .5).astype(np.uint8)
        Image.fromarray(picture[..., 0] if picture.shape[2] == 1 else picture).save(path, **how)
        print(f"{name}: {picture.shape[1]} x {picture.shape[0]}, {os.path.getsize(path) // 1024} KB")

    def sheet(cells, across):
        high, wide, deep = cells[0].shape
        whole = np.zeros((high * math.ceil(len(cells) / across), wide * across, deep), np.float32)
        for k, cell in enumerate(cells):
            whole[k // across * high:][:high, k % across * wide:][:, :wide] = cell
        return whole
    os.makedirs(a.out, exist_ok=True)
    for name, view, quality in (("wall", WALL, 84), ("far", FAR, 80)):
        save(f"{name}.jpg", made(there(name)[..., :3], view, FINE[name]), quality)
    whole, lattice = there("whole"), there("open")
    # (What is about the letter goes over into the rest of the logo towards its left, where the two differ by a shade.)
    k = whole.shape[1] / (LOGO[2] - LOGO[0])
    mix = np.clip((np.arange(whole.shape[1]) / k + LOGO[0] - OPEN[0] - 4) / 50, 0, 1).astype(np.float32)[None, :, None]
    lattice = whole * (1 - mix) + lattice * mix
    for name, p, view in (("whole", whole, LOGO), ("open", part(lattice, LOGO, OPEN), OPEN)):
        p = made(p, view, FINE[name])
        save(f"{name}.jpg", np.minimum(p[..., :3], p[..., 3:]), 90)
        save(f"{name}_cover.png", p[..., 3:])
    marks = np.stack([there("last")[..., 3], there("hole")[..., :3].max(2), np.zeros(whole.shape[:2], np.float32)], 2)
    save("marks.jpg", made(marks, LOGO, FINE["last"]), 86)
    plain, bare = there("plain"), there("bare")
    adds = lambda name, less: np.clip(there(name)[..., :3] - less[..., :3], 0, 1)
    save("lathe.jpg", sheet([made(adds(f"lathe_{k}", plain), LOGO, FINE["lathe"]) for k in range(len(LATHE))], 3), 86)
    save("spill.jpg", sheet([made(adds(f"spill_{k}", bare), SPILL, FINE["spill"]) for k in range(len(LATHE))], 3), 86)
    save("glint.jpg", sheet([made(adds(f"glint_{k:02d}", plain), LOGO, FINE["glint"]).mean(2, keepdims=True) for k in range(len(GLINT))], 3), 82)


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("what", choices=["prepare", "render", "pack"])
    ask.add_argument("work", help="the folder it is made in, its whole path")
    ask.add_argument("--only", help="these pictures alone")
    ask.add_argument("--samples", type=int, default=256)
    ask.add_argument("--draft", action="store_true", help="small and grainy, to try something")
    ask.add_argument("--out", default="apps/ta_launcher/yard")
    a = ask.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else None)
    {"prepare": prepare, "render": render, "pack": pack}[a.what](a)


if __name__ == "__main__":
    main()
