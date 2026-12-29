"""The benchmark's eight scenes (`apps/ta_game/benchmark/*.toml`, staged scenes as
`apps/ta_game/src/stage.rs` describes them), on TA Reborn's own worlds so every player has them,
each showing off what the game draws there (their lengths and pictures' times are
`apps/ta_game/src/benchmark.rs`'s `SCENES`, their captions `crates/ta_ui/src/benchmark.rs`'s):

* sapphire: Sapphire Reach at dawn, the war `--demo war` stages (battle lines of ships trading
  broadsides down the channel, a landing under a fortress, the Arm's firing lines advancing on
  the Core's on the plateau, Krogoths striding into the gap, bombers and fighters overhead).
* cockpit: Greenmantle in the morning: the camera dives into the lead Stumpy of a column on the
  forest road (`[[ride]]`) and rides it across the ford into the Core's line on the far bank.
* highland: Highland Rift in a thunderstorm, the Arm's army storming the Core's line and towers
  south of the western lake, the woods on fire; its seconds 16 to 22.5 are the tests' (`TEST_FROM`
  in `benchmark.rs`), seen from behind the towers: the battle, the burning woods, the lake.
* space: Lagrange Station: the Arm storms the station rock across its western gantry over the
  void, fighters and bombers over it, the planet far below.
* build: Redstone Mesas at sunset: a base rising under the nano-lathes, the Commander rising out
  of its lattice first.
* war: Reactor Grid at dusk, a war that doubles again and again, 1,250 units to 20,000 (the
  processor's test): the camera rises from the front all the while and each time the reinforcements
  come in just outside the picture, so that it never runs out of war.
* cinder: Cinder Basin from dusk into the night, some 1,800 a side meeting on the eastern plain,
  the lava pool at the end of the front, a nuclear blast on the Core's rear.
* winter: Midnight Square a minute to midnight: the Core storms the town round its clock tower,
  the racks' fireworks going up all round (`fireworks` event).

The output is deterministic and committed (the scores compare runs: every player plays the same
scenes). Units of the expansions (`missing = "skip"`) are left out where they are not installed.

    python tools/benchmark/scenes.py [--heights scratch/bench/maps] [scene ...]   (from the repository root)

`--heights` is a folder with `ta-tools map "Cinder Basin" <folder>`'s and `ta-tools map "Reactor
Grid" <folder>`'s heightmaps (`<map>_height.png`: those armies stand on level ground only; the
maps' whole pictures beside them are not needed). numpy and Pillow. Scouting a scene: `--demo stage` with `TA_STAGE=apps/ta_game/benchmark/<scene>.toml`
(a contact sheet with `TA_SHOTS`, `TA_SHOT_STEP`, `TA_CAPTURE_FPS=30`).
"""
import argparse
import math
import pathlib
import random

import numpy as np
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "apps" / "ta_game" / "benchmark"
PX = 16384


class Scene:
    def __init__(self, header):
        self.lines = [header.strip() + "\n"]
        self.count = [0, 0]

    def w(self, text):
        self.lines.append(text.strip() + "\n")

    def unit(self, kind, side, x, z, heading, label=None, count=1, rows=1, spacing=None, **extra):
        text = f'[[unit]]\ntype = "{kind}"\nside = {side}\nat = [{x:.0f}, {z:.0f}]\nheading = {heading:.0f}\n'
        if label:
            text += f'label = "{label}"\n'
        if count > 1:
            text += f"count = {count}\n"
        if rows > 1:
            text += f"rows = {rows}\n"
        if spacing is not None:
            text += f"spacing = {spacing:.0f}\n"
        for k, v in extra.items():
            text += f"{k} = {fmt(v)}\n"
        self.w(text)
        if side < 2:
            self.count[side] += count

    def line(self, kinds, side, x, z, count, heading, spacing, label):
        """A line abreast of `count`, alternating `kinds` (one entry each, interleaved)."""
        n = len(kinds)
        # Facing east or west the line runs along z; north or south, along x.
        along_z = round(heading) % 180 == 90
        for i, kind in enumerate(kinds):
            k = len(range(i, count, n))
            if k == 0:
                continue
            # Unit j of the whole line stands at (j - (count - 1) / 2) * spacing; this kind's
            # are j = i, i + n, ...: their middle is offset by this much.
            first, last = i, i + (k - 1) * n
            offset = ((first + last) / 2 - (count - 1) / 2) * spacing
            ux, uz = (x, z + offset) if along_z else (x + offset, z)
            self.unit(kind, side, ux, uz, heading, label, count=k, spacing=spacing * n)

    def order(self, t, units, do, **kw):
        text = f'[[order]]\nt = {t}\nunits = {fmt(units)}\ndo = "{do}"\n'
        for k, v in kw.items():
            text += f"{k} = {fmt(v)}\n"
        self.w(text)

    def event(self, t, do, **kw):
        text = f'[[event]]\nt = {t}\ndo = "{do}"\n'
        for k, v in kw.items():
            text += f"{k} = {fmt(v)}\n"
        self.w(text)

    def key(self, t, eye, height, look, look_height=0, fov=46):
        self.w(f"[[camera.key]]\nt = {t}\neye = [{eye[0]:.0f}, {eye[1]:.0f}]\nheight = {height}\nlook = [{look[0]:.0f}, {look[1]:.0f}]\nlook_height = {look_height}\nfov = {fov}\n")

    def track(self, t, eye, height, units, look_height=0, fov=46):
        """A key looking at units as they move."""
        self.w(f'[[camera.key]]\nt = {t}\neye = [{eye[0]:.0f}, {eye[1]:.0f}]\nheight = {height}\ntrack = "{units}"\nlook_height = {look_height}\nfov = {fov}\n')

    def clear(self, at, radius):
        """No trees or rocks within `radius` of a place."""
        self.w(f"[[clear]]\nat = [{at[0]:.0f}, {at[1]:.0f}]\nradius = {radius:.0f}\n")

    def ride(self, t, unit, leave=None, look=None):
        """Into a unit from `t`, looking where `look` says: compass degrees, or keys of [seconds, degrees]."""
        self.w(f'[[ride]]\nt = {t}\nunit = "{unit}"\n' + (f"leave = {leave}\n" if leave is not None else "") + (f"look = {fmt(look)}\n" if look is not None else ""))

    def save(self, name, note):
        text = "".join(self.lines) + f"# {note}: Arm {self.count[0]} units, Core {self.count[1]}\n"
        path = OUT / f"{name}.toml"
        path.write_text(text, encoding="utf-8", newline="\n")
        print(f"{path.relative_to(ROOT)}: Arm {self.count[0]}, Core {self.count[1]}, {sum(self.count)} units")


def fmt(v):
    if isinstance(v, bool):
        return str(v).lower()
    if isinstance(v, str):
        return f'"{v}"'
    if isinstance(v, (list, tuple)):
        return "[" + ", ".join(fmt(x) for x in v) + "]"
    if isinstance(v, float):
        return f"{v:g}"
    return str(v)


HEADER = """# TA Reborn's benchmark: {what}. Written by tools/benchmark/scenes.py (edit that, not this).
map = "{map}"
time = {time}
reveal = true
hud = false
icons = false
unlimited = true
seed = {seed}
missing = "skip"
"""


def sapphire():
    """`--demo war`'s battle (app.rs `war_demo`, places as fractions of the map there), at dawn."""
    s = Scene(HEADER.format(what="Sapphire Reach at dawn", map="Sapphire Reach", time="[[0, 6.15], [28, 7.1]]", seed=7) + "orders_per_tick = 20\n")
    mid, cz, gap, advance = 0.4425 * PX, 0.546 * PX, 280.0, 400.0
    s.w(f"[[clear]]\nat = [{mid - 120:.0f}, {cz:.0f}]\nradius = 1050")
    ranks = [
        (["ARMBULL", "ARMHAM"], ["CORREAP", "CORGOL"], 0.0, 62, "front"),
        (["ARMFIDO", "ARMJETH"], ["CORMORT", "CORCRASH"], 110.0, 48, "kbots"),
        (["ARMMART", "ARMMERL"], ["CORMART", "CORVROC"], 260.0, 64, "art"),
    ]
    for arm, core, back, spacing, name in ranks:
        stand = mid - (gap / 2 + back)
        s.line(arm, 0, stand - advance, cz, 20, 90, spacing, f"arm_{name}")
        # The Core's ranks in two halves, 400 px apart in the middle for the Krogoths.
        stand = mid + (gap / 2 + back)
        reach = (8 * 80 + 400) / 2
        for half in (-1, 1):
            s.line(core, 1, stand, cz + half * reach, 9, 270, 80, f"core_{name}")
    for name in ("front", "kbots", "art"):
        s.order(0.05, f"arm_{name}", "move", by=[advance, 0], formation=False)
    s.unit("CORKROG", 1, mid + 560, cz, 270, "krogoths", count=2, spacing=150)
    s.order(4, "krogoths", "move", by=[-560, 0], formation=False)
    # The battle lines at sea, heading east down the channel.
    for side, z, names in ((0, 0.349 * PX, ["ARMROY"] * 3 + ["ARMCRUS"] * 3 + ["ARMBATS"] * 2), (1, 0.3673 * PX, ["CORROY"] * 3 + ["CORCRUS"] * 3 + ["CORBATS"] * 2)):
        for k, name in enumerate(names):
            s.unit(name, side, 0.262 * PX - k * 170, z, 90, "arm_fleet" if side == 0 else "core_fleet")
        s.order(0.05, "arm_fleet" if side == 0 else "core_fleet", "move", by=[(0.47 - 0.262) * PX, 0], formation=False)
    # The fortress on the northern island's shore, and the landing on it.
    for name, fz, every in (("CORHLT", 0.250, 160), ("CORTOAST", 0.238, 240), ("CORFLAK", 0.232, 320), ("CORDOOM", 0.226, 360), ("CORPUN", 0.214, 300)):
        xs = []
        x = 0.295 * PX
        while x < 0.395 * PX:
            xs.append(x)
            x += every
        s.unit(name, 1, (xs[0] + xs[-1]) / 2, fz * PX, 180, "fort", count=len(xs), spacing=every)
    s.unit("ARMANAC", 0, 0.345 * PX, 0.295 * PX, 0, "landing", count=10, spacing=64)
    s.unit("ARMAH", 0, 0.345 * PX, 0.295 * PX + 72, 0, "landing", count=5, spacing=128)
    s.order(0.05, "landing", "fight", by=[0, (0.19 - 0.295) * PX], formation=False)
    # The air war: bombers in formation on each other's artillery, fighters on patrol.
    s.unit("ARMTHUND", 0, 0.29 * PX, 0.52 * PX, 90, "arm_bombers", count=9, rows=3, spacing=150, airborne=True)
    s.unit("CORSHAD", 1, 0.56 * PX, 0.60 * PX, 270, "core_bombers", count=6, rows=2, spacing=150, airborne=True)
    s.order(2, "arm_bombers", "attack", target="core_art")
    s.order(3, "core_bombers", "attack", target="arm_art")
    # (Then on over the lines, to the end: an aircraft with nothing to do lands.)
    s.order(2.1, "arm_bombers", "patrol", at=[round(mid + 0.05 * PX), round(cz)], queue=True)
    s.order(3.1, "core_bombers", "patrol", at=[round(mid - 0.05 * PX), round(cz)], queue=True)
    s.unit("ARMHAWK", 0, 0.33 * PX, 0.50 * PX, 90, "arm_fighters", count=8, rows=2, spacing=130, airborne=True)
    s.unit("CORVAMP", 1, 0.52 * PX, 0.55 * PX, 270, "core_fighters", count=8, rows=2, spacing=130, airborne=True)
    s.order(0.5, "arm_fighters", "patrol", at=[round(mid + 0.02 * PX), round(cz)])
    s.order(0.5, "core_fighters", "patrol", at=[round(mid - 0.02 * PX), round(cz)])
    # The camera: low over the sea between the fleets; behind the landing as it comes in under the
    # fortress's guns; the plateau, down among the lines, and up over all of it at sunrise.
    s.key(0, (3700, 6520), 38, (3650, 5860), 12, 50)
    s.key(5.5, (4430, 6560), 56, (4570, 5860), 14, 48)
    s.key(5.51, (5760, 4860), 26, (5920, 4400), 22, 52)
    s.key(11, (5640, 4800), 84, (5960, 4260), 14, 50)
    s.key(11.01, (6000, 7500), 300, (7230, 8850), 0, 46)
    s.key(15.5, (6530, 8110), 82, (7330, 8920), 14, 48)
    s.key(20, (6750, 8300), 50, (7400, 8950), 25, 50)
    s.key(24, (7700, 9750), 95, (7200, 8900), 20, 46)
    s.key(28, (5400, 11400), 1500, (6300, 6600), 0, 46)
    s.save("sapphire", "Sapphire Reach")


def highland():
    """The Commander trailer's battle south of the western lake (scratch/cine), larger, in a storm at
    nightfall: the Arm's army north of the Core's line and towers, the woods to the west of it set
    alight."""
    s = Scene(HEADER.format(what="Highland Rift in a thunderstorm", map="Highland Rift", time="[[0, 18.05], [16, 18.3], [30, 18.6]]", seed=11) + "rain = true\norders_per_tick = 20\n")
    s.w("[[clear]]\nat = [5800, 9150]\nradius = 1150")
    # The Arm: ranks facing south, a second wave behind.
    s.line(["ARMBULL", "ARMSTUMP"], 0, 5800, 8640, 20, 180, 52, "arm_front")
    s.line(["ARMHAM", "ARMROCK", "ARMWAR"], 0, 5800, 8555, 24, 180, 40, "arm_kbots")
    s.line(["ARMZEUS", "ARMFIDO"], 0, 5800, 8475, 18, 180, 48, "arm_kbots")
    s.line(["ARMMART", "ARMMERL"], 0, 5800, 8360, 12, 180, 66, "arm_art")
    s.unit("ARMFLASH", 0, 4950, 8600, 160, "arm_flank_w", count=12, rows=2, spacing=44)
    s.unit("ARMFLASH", 0, 6650, 8600, 200, "arm_flank_e", count=12, rows=2, spacing=44)
    s.line(["ARMMAV", "ARMHAM", "ARMJETH"], 0, 5800, 8230, 24, 180, 40, "arm_wave")
    s.unit("ARMLATNK", 0, 5800, 8145, 180, "arm_wave", count=12, spacing=56)
    # The Core: a line before its towers, its artillery behind.
    s.line(["CORGOL", "CORREAP"], 1, 5780, 9450, 16, 0, 56, "core_front")
    s.line(["CORAK", "CORTHUD", "CORSTORM", "CORPYRO"], 1, 5780, 9540, 26, 0, 36, "core_kbots")
    s.unit("CORLLT", 1, 5800, 9660, 0, "core_towers", count=8, spacing=170)
    s.unit("CORHLT", 1, 5800, 9780, 0, "core_towers", count=4, spacing=340)
    s.unit("CORPUN", 1, 5800, 9930, 0, "core_towers", count=3, spacing=420)
    s.line(["CORMART", "CORLEVLR"], 1, 5800, 10060, 10, 0, 80, "core_art")
    # The air: Thunders on the towers, Avengers over the battle.
    s.unit("ARMTHUND", 0, 3600, 7700, 135, "arm_bombers", count=6, rows=2, spacing=150, airborne=True)
    s.unit("CORVENG", 1, 7600, 10500, 315, "core_fighters", count=6, rows=2, spacing=130, airborne=True)
    s.order(4, "arm_bombers", "attack", target="core_towers")
    s.order(4.1, "arm_bombers", "patrol", at=[5800, 9900], queue=True)
    s.order(1.5, "core_fighters", "patrol", at=[5800, 9000])
    # The battle: the Arm advances, the Core's line comes out to meet it, the second wave follows.
    s.order(0.5, ["arm_front", "arm_kbots"], "fight", by=[0, 700], formation=False)
    # The flanks close in on the ends of the Core's line (sent straight on, they drew level with
    # it out of range and stood there on the ridges either side).
    s.order(0.5, "arm_flank_w", "fight", at=[5420, 9470], formation=False)
    s.order(0.5, "arm_flank_e", "fight", at=[6180, 9470], formation=False)
    s.order(9, "core_front", "fight", by=[0, -500], formation=False)
    s.order(18, "arm_wave", "fight", by=[0, 900], formation=False)
    s.event(12, "fire", at=[4950, 8120], size=320)
    s.event(15, "fire", at=[6650, 7900], size=260)
    # Lightning where the camera looks. (None in the tests' seconds, 16 to 22.5.)
    for t, x, z in ((1.3, 5620, 7950), (7.4, 6750, 8900), (12.2, 5480, 8150), (14.6, 6250, 7950), (24.4, 5900, 7700), (27.2, 5150, 7650)):
        s.event(t, "lightning", at=[x, z])
    # The camera: low in the rain on the crest the Arm's ranks come over, lightning behind them; back
    # over the ground between the lines as the Core's open fire; then from behind the Core's towers looking north
    # over the whole battle to the burning woods and the lake beyond (the settings test's and the
    # effects test's seconds, 16 to 22.5: everything at once), and up over the lake.
    s.key(0, (6030, 8815), 13, (5960, 8620), 38, 52)
    s.key(4.5, (5990, 9010), 44, (5920, 8770), 34, 50)
    s.key(9, (5330, 9400), 130, (5860, 9130), 10, 48)
    s.key(15, (5450, 10450), 240, (5800, 8350), 0, 48)
    s.key(23, (6150, 10350), 270, (5700, 8250), 0, 48)
    s.key(30, (6900, 9500), 520, (5600, 7900), 0, 46)
    s.save("highland", "Highland Rift")


def cinder(heights_dir):
    """The scale trailer's battle (scratch/scale/stages/gen_cinder.py), some 1,800 a side on the
    eastern plain, from dusk into the night, a nuclear blast at the end."""
    rng = random.Random(7)
    heights = np.asarray(Image.open(pathlib.Path(heights_dir) / "Cinder Basin_height.png").convert("L")).astype(int)
    cell = PX / heights.shape[0]

    def level(x0, x1, z0, z1):
        """Whether the ground of a block is level: no pit in it, no heap of pillows, no slope."""
        x0, x1 = (int(np.clip(v // cell, 0, heights.shape[1] - 1)) for v in (min(x0, x1), max(x0, x1)))
        z0, z1 = (int(np.clip(v // cell, 0, heights.shape[0] - 1)) for v in (z0, z1))
        h = heights[z0:z1 + 1, x0:x1 + 1]
        return h.max() - h.min() <= 7

    pool = (11000, 13600, 8450, 10700)

    def in_pool(x, z):
        return pool[0] - 120 < x < pool[1] + 120 and pool[2] - 120 < z < pool[3] + 120

    s = Scene(HEADER.format(what="Cinder Basin at nightfall", map="Cinder Basin", time="[[0, 17.55], [10, 17.85], [25, 18.6]]", seed=7) + "orders_per_tick = 800\n")
    s.w("[[clear]]\nat = [13700, 4800]\nradius = 4200")
    per_side, z_lo, z_hi, across = 2900, 1500, 8100, 10
    arm = [(["ARMBULL", "ARMSTUMP"], 42, 0.17), (["ARMZEUS", "ARMHAM", "ARMJETH"], 34, 0.22), (["ARMFIDO", "ARMROCK"], 36, 0.16), (["ARMLATNK", "ARMFLASH"], 40, 0.12), (["ARMMART", "ARMMERL"], 46, 0.21), (["ARMSAM", "ARMYORK"], 46, 0.12)]
    core = [(["CORREAP", "CORRAID"], 42, 0.17), (["CORPYRO", "CORTHUD", "CORAK"], 34, 0.22), (["CORMORT", "CORSTORM"], 36, 0.16), (["CORGOL", "CORLEVLR"], 50, 0.12), (["CORMART", "CORVROC"], 46, 0.21), (["CORSENT", "CORMIST"], 46, 0.12)]

    def rank(side, kinds, spacing, share, x_front, sign, heading):
        blocks = int((z_hi - z_lo) / (across * spacing * 1.08))
        rows = max(1, round(per_side * share / (blocks * across)))
        z = z_lo + rng.uniform(0, spacing)
        k = 0
        while z + across * spacing <= z_hi:
            sp = spacing * rng.uniform(0.92, 1.12)
            width = across * sp
            stagger = rng.uniform(-0.6, 0.6) * spacing
            zc = z + width / 2
            turn = rng.uniform(-5, 5)

            def block(r0, r1, c0, c1):
                """The rows r0 to r1 of the block (0 the foremost), its places c0 to c1 along the front, where they have
                level ground."""
                xc = x_front + sign * ((r0 + r1 - 1) * sp / 2 + stagger)
                zz = zc + ((c0 + c1) - across) * sp / 2
                dx, dz = (r1 - r0) * sp / 2, (c1 - c0) * sp / 2
                if in_pool(xc, zz) or in_pool(xc + sign * dx, zz) or not level(xc - dx, xc + dx, zz - dz, zz + dz):
                    return False
                s.unit(kinds[k % len(kinds)], side, xc, zz, heading + turn, "arm" if side == 0 else "core", count=(r1 - r0) * (c1 - c0), rows=r1 - r0, spacing=sp)
                return True

            # Whole where the plain is open; in small parts round its pits and heaps.
            if not block(0, rows, 0, across):
                for r in range(0, rows, 2):
                    for c in range(0, across, 2):
                        block(r, min(r + 2, rows), c, c + 2)
            z += width + rng.uniform(0.15, 1.2) * spacing
            k += 1
        return rows * spacing * 1.12 + 30

    for side, ranks, x0, sign, heading in ((0, arm, 13300, -1, 90), (1, core, 14000, 1, 270)):
        x = x0
        for kinds, spacing, share in ranks:
            x += sign * rank(side, kinds, spacing, share, x, sign, heading)
    for i in range(8):
        z = z_lo + 500 + i * (z_hi - z_lo - 1000) / 7
        s.unit("CORKROG", 1, 14000 - 240, z, 270, "krogoths")
    for i in range(12):
        z = z_lo + 300 + i * (z_hi - z_lo - 600) / 11
        s.unit("ARMBRTHA", 0, 11300, z, 90, "berthas")
    # (Each straight ahead at its own pace: in one formation of them all they first formed up.)
    s.order(0.3, "arm", "fight", by=[1500, 0], formation=False)
    s.order(0.3, "core", "fight", by=[-1500, 0], formation=False)
    s.order(2, "krogoths", "fight", by=[-2200, 0], formation=False)
    # A nuclear strike on the Core's rear, on cue: the Retaliator's blast, seen and heard (it harms
    # nothing: the battle plays the same whatever the computer).
    s.event(19.2, "explosion", at=[14080, 4930], weapon="NUCLEAR_MISSILE")
    # The camera: low over the Arm's ranks as they set off at dusk, along the front from the north
    # as the lines meet, south to the lava pool glowing at its end, then from the west for the
    # strike, and up over all of it in the night.
    s.key(0, (12700, 4350), 70, (13700, 4950), 20, 50)
    s.key(6, (13250, 3500), 120, (13750, 4700), 10, 50)
    s.key(13, (13450, 5750), 110, (13500, 8800), 0, 50)
    s.key(13.01, (13330, 6380), 96, (13760, 5350), 20, 52)
    s.key(18.8, (13470, 5400), 120, (14080, 4930), 120, 52)
    s.key(25, (12650, 5950), 620, (14100, 4850), 70, 48)
    s.save("cinder", "Cinder Basin")


def heading_to(a, b):
    """TA's heading from `a` to `b` (degrees: 0 north, 90 east)."""
    return math.degrees(math.atan2(b[0] - a[0], -(b[1] - a[1]))) % 360


# Greenmantle's road through the ford, from the south-west to the meadow past the far bank (a point every 60 to 100 px along
# it, as a picture from straight above shows it). After the map is remade, look at it again: the road, the ford and the
# forest move with the land.
FOREST_ROAD = [(8760, 10290), (8850, 10185), (8940, 10080), (9000, 10010), (9050, 9960), (9100, 9890), (9150, 9820), (9200, 9750),
               (9260, 9690), (9310, 9630), (9370, 9570), (9462, 9470), (9550, 9395), (9610, 9345), (9660, 9320), (9720, 9265),
               (9780, 9200), (9820, 9140), (9860, 9070), (9890, 9010), (9910, 8960), (9930, 8900), (9950, 8820), (9975, 8720),
               (9995, 8640), (10015, 8560), (10040, 8480)]
FORD = (9462, 9470)


class Road:
    """A road by its points: places by how far along it they are from `zero` (one of them), and how far to its right."""

    def __init__(self, points, zero):
        self.points = points
        d = [0.0]
        for p, q in zip(points, points[1:]):
            d.append(d[-1] + math.dist(p, q))
        self.d = [v - d[points.index(zero)] for v in d]

    def heading(self, d):
        """Which way it goes there (degrees: 0 north, 90 east)."""
        k = max(0, min(len(self.d) - 2, sum(1 for v in self.d[1:] if v <= d)))
        return heading_to(self.points[k], self.points[k + 1])

    def at(self, d, right=0.0):
        k = max(0, min(len(self.d) - 2, sum(1 for v in self.d[1:] if v <= d)))
        (x, z), h = self.points[k], math.radians(self.heading(d))
        ahead = d - self.d[k]
        return x + math.sin(h) * ahead + math.cos(h) * right, z - math.cos(h) * ahead + math.sin(h) * right


def cockpit():
    """Greenmantle in the morning: an Arm column comes up the forest road from the south-west to the ford, the camera
    dives into its lead Stumpy and rides it along the forest, across the river under the Core's fire and up the far bank
    into the meadow, where a Krogoth waits; Thunders go over, the Lugers' shells too."""
    s = Scene(HEADER.format(what="Greenmantle, riding in a Stumpy", map="Greenmantle", time="[[0, 8.4], [25, 8.7]]", seed=21))
    # The Arm takes no harm: the tank ridden rides to the end on every computer.
    s.w('[[player]]\nindex = 0\nfaction = "ARM"\ninvulnerable = true')
    road = Road(FOREST_ROAD, FORD)
    rnd = lambda p: [round(p[0]), round(p[1])]
    # The road's own verges, clear of trees all the way the column goes.
    for d in range(-1040, 1181, 60):
        s.clear(road.at(d), 60)
    # Two Stumpies ahead, first into the water and under the Core's fire; the one ridden, two more at its shoulders (all as
    # fast: nobody overtakes it); the Bulldogs and the Lugers falling behind.
    start = -460
    for side in (-1, 1):
        s.unit("ARMSTUMP", 0, *road.at(start + 250, 42 * side), road.heading(start + 250), "left" if side < 0 else "right")
    s.order(0.3, "left", "move", at=rnd(road.at(880, -80)), formation=False)
    s.order(0.3, "right", "move", at=rnd(road.at(560, 170)), formation=False)
    s.unit("ARMSTUMP", 0, *road.at(start), road.heading(start), "lead")
    s.order(0.3, "lead", "move", at=rnd(road.at(1000)), formation=False)
    for side in (-1, 1):
        s.unit("ARMSTUMP", 0, *road.at(start - 80, 40 * side), road.heading(start - 80), "wing")
    s.order(0.3, "wing", "fight", at=rnd(road.at(800)), formation=False)
    for k in range(6):
        d = start - 190 - 60 * (k // 2)
        s.unit("ARMBULL", 0, *road.at(d, 30 if k % 2 else -30), road.heading(d), "column")
    s.order(0.3, "column", "fight", at=rnd(road.at(700)), formation=False)
    for k in range(3):
        d = start - 420 - 60 * k
        s.unit("ARMMART", 0, *road.at(d), road.heading(d), "lugers")
    s.order(3, "lugers", "fight", at=rnd(road.at(-150)), formation=False)
    # The Core holds the far bank: tanks across the road along the forest's edge and in the glade beside it, two light
    # towers behind them, a heavy one where the road comes out into the meadow.
    back = lambda d: (road.heading(d) + 180) % 360
    s.unit("CORRAID", 1, *road.at(430, 70), back(430), "core_line", count=5, spacing=62)
    s.unit("CORREAP", 1, *road.at(580, 40), back(560), "core_line", count=4, spacing=72)
    s.unit("CORLLT", 1, *road.at(660, 80), back(660), "core_towers")
    s.unit("CORLLT", 1, *road.at(700, -60), back(700), "core_towers")
    s.unit("CORHLT", 1, *road.at(900, 80), back(900), "core_towers")
    # And what they were there to hold the way for: a Krogoth, down the road out of the meadow, to meet the ride at its end.
    s.unit("CORKROG", 1, *road.at(1180), back(1180), "krogoth")
    s.order(9, "krogoth", "move", at=rnd(road.at(960)), formation=False)
    # Thunders over the column at treetop height, on the towers.
    s.unit("ARMTHUND", 0, *road.at(start - 1000), road.heading(start), "thunders", count=5, spacing=60, airborne=True, altitude=150)
    s.order(4, "thunders", "attack", target="core_towers")
    s.order(4.1, "thunders", "patrol", at=rnd(road.at(700)), queue=True)
    # The camera: low on the road ahead of the column, looking back at it as it comes up along the trees, then into the lead
    # tank (from 3 s) to the end, looking up the road as it bends round the forest, and at the Krogoth.
    s.track(0, road.at(start + 190, 16), 9, "lead", 9, 50)
    s.track(2.5, road.at(start + 165, 14), 8, "lead", 9, 48)
    s.ride(3, "lead", look=[[3, 41], [8, 44], [12, 48], [16, 40], [19, 27], [22, 16], [25, 5]])
    s.save("cockpit", "Greenmantle")


def space():
    """Lagrange Station in the void: the Arm storms the station rock across its western gantry,
    its vanguard already on the ledge under the Core's guns on the terrace, the column strung out
    over the void, fighters and bombers over it; the planet far below and the stars."""
    s = Scene(HEADER.format(what="Lagrange Station, the void", map="Lagrange Station", time="[[0, 15.6], [25, 15.9]]", seed=31))
    gz = 4968
    # The Arm: a vanguard on the station's western ledge, a column on the gantry, more behind on
    # the western rock; all on to the middle of the station.
    s.unit("ARMZEUS", 0, 3850, gz, 90, "arm", count=6, rows=2, spacing=34)
    s.unit("ARMHAM", 0, 3770, gz, 90, "arm", count=6, rows=2, spacing=30)
    for k, kind in enumerate(["ARMSTUMP", "ARMBULL", "ARMSTUMP", "ARMROCK", "ARMSTUMP", "ARMBULL", "ARMROCK", "ARMSTUMP"]):
        s.unit(kind, 0, 3600 - k * 115, gz + (-26 if k % 2 else 26), 90, "arm")
    s.unit("ARMSTUMP", 0, 2620, gz, 90, "arm", count=6, rows=2, spacing=44)
    s.unit("ARMMART", 0, 2480, gz, 90, "arm", count=4, spacing=60)
    s.order(0.3, "arm", "fight", at=[5100, gz], formation=False)
    # The Core: towers and a line of tanks and kbots on the ledge where the gantry comes in, its
    # heavy towers, rockets and mortars on the terrace above them.
    s.unit("CORLLT", 1, 4060, gz - 150, 270, "core_towers")
    s.unit("CORLLT", 1, 4060, gz + 150, 270, "core_towers")
    s.unit("CORHLT", 1, 4300, gz + 90, 270, "core_towers")
    s.unit("CORHLT", 1, 4310, gz + 250, 270, "core_towers")
    s.unit("CORPUN", 1, 4440, gz - 110, 270, "core_towers")
    s.unit("CORREAP", 1, 4110, gz, 270, "core", count=4, spacing=60)
    s.unit("CORRAID", 1, 4110, gz + 330, 300, "core", count=4, spacing=52)
    s.unit("CORAK", 1, 4030, gz, 270, "core", count=10, rows=2, spacing=32)
    s.unit("CORSTORM", 1, 4300, gz + 170, 270, "core_terrace", count=6, spacing=38)
    s.unit("CORMART", 1, 4460, gz + 120, 270, "core_terrace", count=4, spacing=70)
    s.order(1, "core", "fight", at=[3860, gz], formation=False)
    # The air over the void: fighters at each other, Thunders on the towers, Shadows on the gantry.
    s.unit("ARMHAWK", 0, 2600, gz - 700, 90, "arm_fighters", count=8, rows=2, spacing=120, airborne=True)
    s.unit("CORVENG", 1, 5600, gz + 700, 270, "core_fighters", count=8, rows=2, spacing=120, airborne=True)
    s.order(0.5, "arm_fighters", "patrol", at=[4200, gz])
    s.order(0.5, "core_fighters", "patrol", at=[3600, gz])
    s.unit("ARMTHUND", 0, 1600, gz - 300, 90, "arm_bombers", count=6, rows=2, spacing=140, airborne=True)
    s.order(3, "arm_bombers", "attack", target="core_towers")
    s.order(3.1, "arm_bombers", "patrol", at=[4400, gz], queue=True)
    s.unit("CORSHAD", 1, 6800, gz + 400, 270, "core_bombers", count=4, rows=2, spacing=140, airborne=True)
    s.order(5, "core_bombers", "attack", target="arm")
    s.order(5.1, "core_bombers", "patrol", at=[3500, gz], queue=True)
    # The camera: high over the station, the planet far below it, and down to the gantry's side, the
    # column crossing over the void; round the terrace's fight, close; and away up over it all.
    s.key(0, (3500, gz + 1150), 2500, (4250, gz - 60), 60, 50)
    s.key(5.5, (3330, gz + 270), 122, (3900, gz - 30), 100, 52)
    s.key(11, (3700, gz + 300), 128, (4060, gz - 30), 112, 52)
    s.key(18, (4250, gz + 420), 190, (4010, gz - 60), 105, 50)
    s.key(25, (4500, gz + 1500), 2100, (4300, gz - 100), 60, 48)
    s.save("space", "Lagrange Station")


def build():
    """Redstone Mesas at sunset: a base rising on the desert pavement under the mesas. The
    Commander rises out of its lattice and lathes a vehicle plant; constructors put extractors on
    the deposits, solar collectors, towers and a fusion plant up; a construction aircraft builds
    the radar from the air; the kbot lab sends Peewees out."""
    s = Scene(HEADER.format(what="Redstone Mesas, a base rising", map="Redstone Mesas", time="[[0, 17.55], [25, 17.9]]", seed=41))
    # Close together, so that the camera among them sees every lattice and beam at once.
    # The Commander arrives, then lathes the vehicle plant beside it.
    s.unit("ARMCOM", 0, 4940, 2950, 270, "com", built=0.0, build_seconds=2.8, rise_at=0.3)
    s.order(3.4, "com", "build", at=[4810, 2990], type="ARMVP", seconds=14, label="plant")
    # The fusion plant, the advanced constructor's, north of it; solar collectors to the south,
    # unfolding as each is done; a tower and a Guardian to the east.
    s.unit("ARMACK", 0, 5150, 2860, 250, "ack")
    s.unit("ARMACK", 0, 5000, 2860, 70, "ack")
    s.unit("ARMFUS", 0, 5080, 2800, 180, "fusion", built=0.05, builder="ack", build_seconds=18)
    s.unit("ARMCK", 0, 4880, 3110, 330, "ck3")
    s.order(4.5, "ck3", "repair", target="plant")
    s.unit("ARMCK", 0, 5150, 3020, 200, "ck1")
    s.unit("ARMSOLAR", 0, 5110, 3100, 180, "solar", built=0.2, builder="ck1", build_seconds=6)
    s.order(6.5, "ck1", "build", at=[5200, 3100], type="ARMSOLAR", seconds=6, label="solar")
    s.order(13, "ck1", "build", at=[5020, 3180], type="ARMSOLAR", seconds=6, label="solar")
    s.unit("ARMCK", 0, 5190, 2940, 90, "ck2")
    s.unit("ARMLLT", 0, 5250, 2890, 90, "towers", built=0.2, builder="ck2", build_seconds=7)
    s.order(8, "ck2", "build", at=[5300, 2990], type="ARMGUARD", seconds=10, label="towers")
    # Extractors on the deposits round it.
    s.unit("ARMCV", 0, 5220, 2790, 30, "cv1")
    s.unit("ARMMEX", 0, 5272, 2728, 180, "mex", built=0.1, builder="cv1", build_seconds=7)
    s.order(8, "cv1", "build", at=[4808, 2616], type="ARMMEX", seconds=7, label="mex")
    s.unit("ARMCV", 0, 5250, 3040, 150, "cv2")
    s.unit("ARMMEX", 0, 5304, 3112, 180, "mex", built=0.05, builder="cv2", build_seconds=8)
    s.order(9, "cv2", "build", at=[5112, 3272], type="ARMMEX", seconds=7, label="mex")
    # The radar, from the air; then solar collectors and towers to the north-west through to the
    # scene's end (each a few seconds' work for it), and the Commander to guard after (with
    # nothing to do it patrolled to and fro, doing nothing; idle, it would land).
    s.unit("ARMCA", 0, 4900, 2800, 90, "ca", airborne=True, altitude=70)
    s.unit("ARMRAD", 0, 4950, 2730, 180, "radar", built=0.1, builder="ca", build_seconds=9)
    for k, (kind, at) in enumerate([("ARMSOLAR", [4840, 2770]), ("ARMRL", [5020, 2680]), ("ARMSOLAR", [4740, 2850]), ("ARMLLT", [4950, 2640]), ("ARMSOLAR", [4880, 2620])]):
        s.order(0.5 + 0.1 * k, "ca", "build", at=at, type=kind, label="ca_builds", queue=True)
    s.order(1.1, "ca", "guard", target="com", queue=True)
    # The kbot lab, finished, makes Peewees; they gather east of the base.
    s.unit("ARMLAB", 0, 5390, 3270, 180, "lab")
    s.order(1, "lab", "produce", type="ARMPW", count=6, seconds=2.6)
    s.order(1, "lab", "move", at=[5470, 3000])
    # The camera: low before the Commander as it rises, the radar and the plants rising behind it;
    # round to the south-east to see its beam on the vehicle plant's lattice; past the solar
    # collectors and the fusion plant's lattice; then up over the whole base, looking east to the
    # mesas the sun lights.
    s.key(0, (4862, 3030), 8, (4962, 2920), 30, 50)
    s.key(3.2, (4900, 3090), 16, (4930, 2950), 24, 50)
    s.key(5.5, (5010, 3110), 20, (4880, 2985), 14, 50)
    s.key(9, (5200, 3240), 18, (5130, 3070), 15, 50)
    s.key(15, (4960, 3250), 30, (5080, 2830), 20, 48)
    s.key(25, (4640, 3460), 240, (5360, 2870), 0, 46)
    s.save("build", "Redstone Mesas")


# The growing war: units (both sides together) from the start and from each arrival on, the second of
# the scene they arrive at, and how far from the middle of the front they stand (half the side of a
# square). `crates/ta_config/src/benchmark.rs`'s `WAR` has the sizes, and the game reads the seconds
# from the scene: a step is measured once its army marches, till the next one comes.
WAR = [(1_250, 0.0, 1150), (2_500, 6.0, 1650), (5_000, 12.0, 2520), (10_000, 18.0, 3620), (20_000, 24.0, 1e9)]
WAR_ENDS = 32


def war(heights_dir):
    """Reactor Grid at dusk: the Arm on the west and the Core on the east of a wavy front through the
    middle, every unit attack-moving across, twice as many again every six seconds. Each time the new
    armies stand in a ring round those already there, just outside what the camera sees of it; it
    rises all the while, so that each fills the picture before the next is needed. At the end the
    whole map is one battle in strategic icons."""
    rng = random.Random(1997)
    heights = np.asarray(Image.open(pathlib.Path(heights_dir) / "Reactor Grid_height.png").convert("L")).astype(int)
    cells = heights.shape[0]
    size = cells * 16
    s = Scene(HEADER.format(what="Reactor Grid, a war that grows to twenty thousand", map="Reactor Grid", time=f"[[0, 17.1], [12, 17.45], [{WAR_ENDS}, 18.3]]", seed=51).replace("icons = false", "icons = true") + "orders_per_tick = 2500\n")
    across, rows, sp = 4, 2, 40.0
    bw, bd = across * sp, rows * sp
    mid = size / 2

    def level(x, z, heading):
        """The block's ground: one deck (64 or 128), not by its edge."""
        w, d = (bd, bw) if heading in (90, 270) else (bw, bd)
        x0, x1 = int((x - w / 2) // 16) - 1, int((x + w / 2) // 16) + 1
        z0, z1 = int((z - d / 2) // 16) - 1, int((z + d / 2) // 16) + 1
        if x0 < 2 or z0 < 2 or x1 >= cells - 2 or z1 >= cells - 2:
            return False
        block = heights[z0:z1 + 1, x0:x1 + 1]
        return block.max() - block.min() <= 2 and int(block.mean()) in (64, 128)

    def front(z):
        return mid + 260 * math.sin(z / 1500.0) + 140 * math.sin(z / 610.0 + 1.3)

    tiers = {
        0: [(0.30, ["ARMPW", "ARMFLASH", "ARMHAM", "ARMSTUMP", "ARMWAR"]), (0.65, ["ARMSTUMP", "ARMROCK", "ARMHAM", "ARMBULL", "ARMZEUS"]), (1.01, ["ARMSAM", "ARMMART", "ARMBULL", "ARMMERL"])],
        1: [(0.30, ["CORAK", "CORGATOR", "CORTHUD", "CORRAID", "CORPYRO"]), (0.65, ["CORRAID", "CORSTORM", "CORTHUD", "CORREAP", "CORCAN"]), (1.01, ["CORMIST", "CORMART", "CORREAP", "CORVROC"])],
    }
    for side, heading in ((0, 90), (1, 270)):
        rings = [[] for _ in WAR]
        for z in np.arange(bw / 2 + 64, size - bw / 2 - 64, bw + 14):
            for x in np.arange(bd / 2 + 64, size - bd / 2 - 64, bd + 12):
                d = x - front(z)
                if (d < -70 if side == 0 else d > 70) and level(x, z, heading):
                    far = max(abs(d), abs(z - mid))
                    ring = next(k for k, (_, _, reach) in enumerate(WAR) if far <= reach)
                    rings[ring].append((x + rng.uniform(-8, 8), z + rng.uniform(-8, 8), abs(d)))
        for k, (units, arrive, _) in enumerate(WAR):
            spots = rings[k]
            rng.shuffle(spots)
            need = (units - (WAR[k - 1][0] if k else 0)) // 2
            for x, z, d in spots:
                if need <= 0:
                    break
                depth = min(d / mid, 1.0)
                kinds = next(names for edge, names in tiers[side] if depth <= edge)
                n = min(across * rows, need)
                extra = dict(arrive=arrive) if arrive > 0 else {}
                s.unit(rng.choice(kinds), side, x, z, heading + rng.uniform(-6, 6), f"{'arm' if side == 0 else 'core'}{k + 1}", count=n, rows=rows if n == across * rows else 1, spacing=sp, **extra)
                need -= n
            if need > 0:
                print(f"war: side {side} short by {need} of its army {k + 1}")
    # (An army of ten thousand is in the game within two thirds of a second.)
    for k, (_, arrive, _) in enumerate(WAR):
        t = arrive + 0.9 if arrive > 0 else 0.3
        s.order(t, f"arm{k + 1}", "fight", by=[7000, 0], formation=False)
        s.order(t, f"core{k + 1}", "fight", by=[-7000, 0], formation=False)

    # The camera: low between the lines as they meet; over them; then steeply down on the middle of
    # the front, rising and slowly turning, each army's edge out of the picture till the next is in.
    def over(t, height, yaw, tilt, fov, at=(front(mid), mid)):
        back = height / math.tan(math.radians(tilt))
        a = math.radians(yaw)
        s.key(t, (at[0] - math.sin(a) * back, at[1] + math.cos(a) * back), height, at, 0, fov)

    s.key(0, (front(mid + 820), mid + 820), 26, (front(mid + 100), mid + 100), 20, 50)
    s.key(2.6, (front(mid + 700) - 30, mid + 760), 90, (front(mid + 60), mid + 60), 10, 50)
    over(6, 0.33 * 2 * WAR[0][2], -10, 58, 50)
    over(12, 0.33 * 2 * WAR[1][2], -4, 60, 50)
    over(18, 0.33 * 2 * WAR[2][2], 3, 60, 50)
    over(24, 0.33 * 2 * WAR[3][2], 10, 58, 50)
    over(WAR_ENDS, 6400, 18, 50, 50, (mid, mid))
    s.save("war", "Reactor Grid")


def winter():
    """Midnight Square, a minute to midnight: the Core storms the town from the north, Pyros'
    flames lighting the snow, the Arm holding the square round the clock tower; gunships over the
    roofs, their beacons blinking; the town's fireworks going up all round."""
    s = Scene(HEADER.format(what="Midnight Square at midnight", map="Midnight Square", time="[[0, 23.9], [25, 23.99]]", seed=61) + "moon = [200, 34]\n")
    tower = (4072, 4072)
    # The Arm: the square's defenders round the tower and in the street to the north of it.
    s.unit("ARMZEUS", 0, 4072, 3880, 0, "arm", count=5, spacing=38)
    s.unit("ARMHAM", 0, 4072, 3930, 0, "arm", count=7, spacing=30)
    s.unit("ARMWAR", 0, 3900, 3950, 20, "arm", count=4, spacing=36)
    s.unit("ARMSTUMP", 0, 4250, 3960, 340, "arm", count=4, spacing=40)
    s.unit("ARMLLT", 0, 3880, 3880, 0, "arm_towers")
    s.unit("ARMLLT", 0, 4290, 3870, 0, "arm_towers")
    s.unit("ARMHLT", 0, 4072, 3790, 0, "arm_towers")
    # The Core comes down from the north, its flamethrowers in front.
    s.unit("CORPYRO", 1, 4072, 3420, 180, "core", count=8, rows=2, spacing=34)
    s.unit("CORAK", 1, 4072, 3340, 180, "core", count=12, rows=2, spacing=30)
    s.unit("CORTHUD", 1, 4000, 3260, 180, "core", count=6, spacing=38)
    s.unit("CORSTORM", 1, 4160, 3250, 180, "core", count=6, spacing=36)
    s.unit("CORRAID", 1, 4072, 3160, 180, "core", count=6, spacing=44)
    s.order(0.5, "core", "fight", at=[4072, 4100], formation=False)
    s.order(6, "arm", "fight", at=[4072, 3500], formation=False)
    # Gunships over the roofs: the Arm's Brawlers on patrol, the Core's Rapiers coming in.
    s.unit("ARMBRAWL", 0, 4072, 4300, 0, "arm_gunships", count=4, spacing=90, airborne=True, altitude=110)
    s.order(0.3, "arm_gunships", "patrol", at=[4072, 3600])
    s.unit("CORAPE", 1, 4072, 2700, 180, "core_gunships", count=4, spacing=90, airborne=True, altitude=120)
    s.order(1.5, "core_gunships", "fight", at=[4072, 4000])
    # Midnight: every rack round the square sends its shells up, one after another.
    # (They go on over the scene's end, and the camera with them, while the run's result comes in over it.)
    s.event(15.5, "fireworks", at=list(tower), size=700, seconds=16)
    # The camera: low in the square south of the clock tower, looking up at it and the fireworks;
    # past the tower into the street fight to the north; up over the roofs, the fireworks at eye
    # level; and away up over the town.
    s.key(0, (4040, 4330), 10, (4072, 4072), 70, 52)
    s.key(5, (4200, 4300), 26, (4072, 3950), 40, 52)
    s.key(11, (4380, 4020), 70, (4060, 3620), 10, 50)
    s.key(18, (4300, 4250), 200, (4072, 3850), 60, 48)
    s.key(25, (4620, 4820), 480, (4072, 3900), 120, 46)
    s.key(32, (4860, 5180), 640, (4072, 3950), 170, 46)
    s.save("winter", "Midnight Square")


SCENES = {"sapphire": sapphire, "cockpit": cockpit, "highland": highland, "space": space, "build": build, "war": war, "cinder": cinder, "winter": winter}

if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--heights", default=str(ROOT / "scratch" / "bench" / "maps"))
    ap.add_argument("only", nargs="*", help="the scenes to write (all when none)")
    a = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    for name in a.only or list(SCENES):
        if name in ("cinder", "war"):
            SCENES[name](a.heights)
        else:
            SCENES[name]()
