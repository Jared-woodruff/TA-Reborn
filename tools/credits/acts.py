#!/usr/bin/env python3
"""Writes the credits' scenes (apps/ta_game/credits/*.toml, staged scenes as apps/ta_game/src/stage.rs
describes them, played by credits_show.rs to the song's cue sheet, song.toml beside them).

An act is a battle on one of TA Reborn's own worlds and a row of shots in it, one for every cut the cue
sheet gives its part of the song. A shot has a sign of steel letters on the battlefield (the game deals the
roll of names out to the signs as it opens: a scene never says whose), a camera of its own, and a staging of
its own round it. All of it is given here from the sign: `r` px to its right as one reads it, `u` px up, `o`
px out of it towards who reads it; and in the shot's own time: seconds from its cut, or a share of it for
the camera. What is to land on the music asks the sheet for its beats.

The players are invulnerable, so that the fire never ends and nobody is missing where he is wanted; what is
to die dies on cue (`kill`).

    python tools/credits/acts.py [id ...]       (from the repository root)

The places were found on the maps' heights (flat, dry, open towards the camera), then looked at in the game:
`TA_CREDITS_DIR=apps/ta_game/credits TA_CREDITS_ACT=<n>` plays the scenes from the folder, no rebuild.
The game's test `the_credits_scenes_put_every_unit_where_it_can_stand` holds the units to the ground.
"""
import math
import pathlib
import sys
import tomllib

OUT = pathlib.Path(__file__).resolve().parents[2] / "apps" / "ta_game" / "credits"
SHEET = tomllib.loads((OUT / "song.toml").read_text(encoding="utf-8"))
PARTS = {part["id"]: part for part in SHEET["part"]}
BEATS = SHEET["beats"]


def fmt(v):
    if isinstance(v, bool):
        return str(v).lower()
    if isinstance(v, str):
        return f'"{v}"'
    if isinstance(v, (list, tuple)):
        return "[" + ", ".join(fmt(x) for x in v) + "]"
    if isinstance(v, float):
        text = f"{v:.3f}".rstrip("0").rstrip(".")
        return "0" if text in ("-0", "") else text
    return str(v)


class Act:
    """One world, one part of the song. `lead`: how many seconds of its battle have been fought when the part begins."""

    def __init__(self, name, part, world, title, hours, lead=4.0, seed=1, about="", boards=False, over=None, teams=None, **header):
        self.name, self.part, self.lead, self.boards = name, PARTS[part], lead, boards
        self.cuts = self.part["cuts"]
        self.shots = []
        self.labels = 0
        lines = [f"# The credits' act {part} (tools/credits/acts.py writes it; credits_show.rs plays it): {about}",
                 f'map = "{world}"', f"time = {fmt(hours)}", f"seed = {seed}", 'missing = "skip"']
        lines += [f"{k} = {fmt(v)}" for k, v in header.items()]
        lines += ["", "[act]", f'part = "{part}"', f"lead = {fmt(float(lead))}", f'title = "{title}"']
        lines += [f"over = {fmt(over)}"] if over else []
        lines += [""]
        for side in range(2):
            lines += ["[[player]]", f"index = {side}", "invulnerable = true"] + ([f"team = {teams[side]}"] if teams else []) + [""]
        self.head = lines
        self.body = []

    def clock(self, song):
        """The scene's second at a second of the song."""
        return song - self.cuts[0] + self.lead

    def table(self, kind, **kw):
        self.body += [f"[[{kind}]]"] + [f"{k} = {fmt(v)}" for k, v in kw.items() if v is not None] + [""]

    def clear(self, x, z, radius):
        self.table("clear", at=[round(x), round(z)], radius=radius)

    def shot(self, at, facing, keys, come="gather", go="blast", **kw):
        """The next shot. `keys` the camera's: (share of the shot, eye, look, fov), the eye and what it looks at (r, u, o)."""
        k = len(self.shots)
        shot = Shot(self, k, at, facing, keys, come, go, **kw)
        self.shots.append(shot)
        return shot

    def label(self, name="u"):
        self.labels += 1
        return f"{name}{self.labels}"

    def key(self, t, eye, look, fov, roll=0):
        """A key of the act's own camera, where it has no shots: the scene's second, the eye and what it looks at (x, y over
        the ground, z)."""
        self.table("camera.key", t=float(t), eye=[eye[0], eye[2]], height=float(eye[1]), look=[look[0], look[2]], look_height=float(look[1]), fov=float(fov), roll=float(roll) or None)
        self.own_camera = True

    own_camera = False

    def text(self):
        if len(self.shots) != len(self.cuts) - 1 and not self.own_camera:
            raise SystemExit(f"{self.name}: {len(self.shots)} shots for the part's {self.cuts}")
        return "\n".join(self.head + self.body).rstrip() + "\n"


class Shot:
    def __init__(self, act, k, at, facing, keys, come, go, room=(420, 170), foot=12.0, lean=0.0, whole=0.9, leave=0.43,
                 blast=None, weapon=None, lamps=0.0, shine=0.0, clear=430, boards=None):
        self.act, self.k, self.at, self.facing = act, k, at, facing
        self.song, self.song_end = act.cuts[k], act.cuts[k + 1]
        self.t, self.until = act.clock(self.song), act.clock(self.song_end)
        self.long = self.until - self.t
        h = math.radians(facing)
        self.right, self.out = (-math.cos(h), -math.sin(h)), (math.sin(h), -math.cos(h))
        if clear:
            act.clear(at[0], at[1], clear)
        # (Whole on the beat nearest to `whole` after the cut; going on the one nearest to `leave` before the next.)
        table = dict(t=self.t, until=self.until, at=[round(at[0]), round(at[1])], facing=facing, lean=lean or None, room=list(room), foot=foot,
                     come=come, whole=self.beat(whole), go=go, leave=self.beat(self.long - leave), blast=blast, weapon=weapon,
                     lamps=lamps or None, shine=shine or None, boards=(act.boards if boards is None else boards) or None)
        self.table = table
        act.table("shot", **table)
        # The camera drifts on through the cuts: its keys carried on past the shot's ends at the pace they have there.
        keys = [(k[0], k[1], k[2], k[3] if len(k) > 3 else 40, k[4] if len(k) > 4 else 0) for k in keys]
        if len(keys) > 1:
            (a, b), (y, z) = keys[:2], keys[-2:]
            keys = [beyond(a, b, -0.45)] + keys + [beyond(z, y, 1.45)]
        for share, eye, look, fov, roll in keys:
            act.table("shot.key", t=self.t + share * self.long, eye=[float(v) for v in eye], look=[float(v) for v in look], fov=float(fov), roll=float(roll) or None)

    # ---- where and when ----

    def world(self, r, o):
        return (self.at[0] + r * self.right[0] + o * self.out[0], self.at[1] + r * self.right[1] + o * self.out[1])

    def heading(self, r, o):
        """The compass heading of going `r` to the right and `o` out."""
        x, z = r * self.right[0] + o * self.out[0], r * self.right[1] + o * self.out[1]
        return math.degrees(math.atan2(x, -z)) % 360

    def by(self, r, o):
        return [round(r * self.right[0] + o * self.out[0]), round(r * self.right[1] + o * self.out[1])]

    def beat(self, after):
        """The scene's second of the beat nearest to `after` seconds from the cut."""
        song = self.song + after
        return self.act.clock(min(BEATS, key=lambda b: abs(b - song)))

    def beats(self, first, last, every=1):
        """The scene's seconds of the beats between two seconds of the shot."""
        return [self.act.clock(b) for b in BEATS if self.song + first - 0.05 <= b <= self.song + last + 0.05][::every]

    # ---- who and what ----

    def unit(self, kind, side, r, o, face=(0, 1), at=None, label=None, count=1, rows=1, spacing=None, **extra):
        """`count` of a kind in a line abreast round (r, o), facing `face` (r, o); in the game from `at` seconds after the cut
        (before it as a rule; None: from the start)."""
        x, z = self.world(r, o)
        label = label or self.act.label()
        self.act.table("unit", type=kind, side=side, at=[round(x), round(z)], heading=round(self.heading(*face)), label=label,
                       count=count if count > 1 else None, rows=rows if rows > 1 else None, spacing=spacing,
                       arrive=max(self.t + at, 0.0) if at is not None else None, **extra)
        return label

    def order(self, t, units, do, to=None, by=None, **kw):
        """An order at `t` seconds after the cut: to a place (r, o), or by so much from where each stands."""
        place = {}
        if to is not None:
            x, z = self.world(*to)
            place["at"] = [round(x), round(z)]
        if by is not None:
            place["by"] = self.by(*by)
            kw.setdefault("formation", False)
        self.act.table("order", t=max(self.t + t, 0.0), units=units, do=do, **place, **kw)

    def event(self, t, do, r=None, o=None, **kw):
        """An event at `t` seconds after the cut (`abs(t)` as a scene's second where it is a beat's: give `when`)."""
        when = kw.pop("when", None)
        place = {}
        if r is not None:
            x, z = self.world(r, o)
            place["at"] = [round(x), round(z)]
        self.act.table("event", t=when if when is not None else max(self.t + t, 0.0), do=do, **place, **kw)

    def wreck(self, kind, r, o, heading=0):
        x, z = self.world(r, o)
        self.act.table("feature", type=kind, at=[round(x), round(z)], heading=heading)

    # ---- the stagings ----

    def march(self, kinds, side, start, by, at=-1.5, gap=None, spacing=44, abreast=1, **extra):
        """A column that goes past: `kinds` one behind the other from `start` back, moving by `by` from `at` on."""
        far = math.hypot(*by)
        way = (by[0] / far, by[1] / far)
        for k, kind in enumerate(kinds):
            back = k * (gap or 56)
            label = self.unit(kind, side, start[0] - way[0] * back, start[1] - way[1] * back, way, at=at, count=abreast, spacing=spacing if abreast > 1 else None, **extra)
            self.order(at + 0.04, label, "move", by=by)

    def front(self, o, arm, core, reach=130, deep=1, spacing=46, at=-2.0, r=0.0):
        """Two lines behind the sign (or before it), the Arm on the left and the Core on the right as one reads it, `reach` px
        either side of `r`, running away from the camera from `o` on: their fire crosses the picture."""
        for side, kinds, edge, face in ((0, arm, -1, (1, 0)), (1, core, 1, (-1, 0))):
            for row in range(deep):
                for k, kind in enumerate(kinds):
                    self.unit(kind, side, r + edge * (reach + row * 52 + (k % 2) * 10), o - k * spacing - row * 20, face, at=at)

    def fly(self, kinds, side, start, way, height, at=-1.5, apart=(70, 60), then=None):
        """Aircraft in a wedge over `start` (r, o) at `at`, flying the way `way` (r, o) at `height` px."""
        far = math.hypot(*way)
        way = (way[0] / far, way[1] / far)
        for k, kind in enumerate(kinds):
            rank = (k + 1) // 2
            across = rank * apart[0] * (1 if k % 2 else -1)
            label = self.unit(kind, side, start[0] - way[1] * across - way[0] * rank * apart[1], start[1] + way[0] * across - way[1] * rank * apart[1], way,
                              at=at, airborne=True, altitude=height)
            if then:
                self.order(at + 0.04, label, then[0], to=then[1])

    def guns(self, kinds, side, start, step, face, target, at=-1.5, fire=-0.6, **extra):
        """Pieces in a row from `start` on, shelling a place (r, o)."""
        for k, kind in enumerate(kinds):
            label = self.unit(kind, side, start[0] + step[0] * k, start[1] + step[1] * k, face, at=at, **extra)
            self.order(fire, label, "attack", to=(target[0] + step[0] * k * 0.5, target[1] + step[1] * k * 0.5))

    def salvo(self, places, times, weapon=None, size=None):
        """Blasts at `places` (r, o), one after the other on `times` (the scene's seconds)."""
        for k, when in enumerate(times):
            r, o = places[k % len(places)]
            self.event(0, "explosion", r, o, when=when, weapon=weapon, size=size)


def beyond(end, inner, share):
    """A key on past `end`, the way it came from `inner`."""
    k = (share - end[0]) / (end[0] - inner[0])
    on = lambda a, b: tuple(x + (x - y) * k for x, y in zip(a, b))
    return (share, on(end[1], inner[1]), on(end[2], inner[2]), end[3] + (end[3] - inner[3]) * k, end[4] + (end[4] - inner[4]) * k)


# ---- the camera's ways round a sign ------------------------------------------------------------------------------------
#
# Each its keys: (share of the shot, eye, look, fov, roll), for a sign some 250 px wide and 100 high. `m`: from its right (1)
# or its left (-1).

def stand(m=1, d=235, up=15, fov=45):
    """Before it, closing in a little."""
    return [(0, (m * 80, up, d + 10), (0, 58, 0), fov), (1, (m * 10, up + 4, d - 10), (0, 64, 0), fov)]


def hero(m=1, up=7):
    """Low and close, wide: it stands over us."""
    return [(0, (m * 100, up, 182), (0, 60, 0), 60), (1, (m * 34, up + 1, 164), (0, 69, 0), 60)]


def tele(m=1, d=600, up=40):
    """From afar through a long lens: what is behind it close behind it."""
    return [(0, (m * 0.34 * d, up + 6, d), (0, 56, 0), 11400 / d), (1, (m * 0.18 * d, up, d * 0.98), (0, 60, 0), 11000 / d)]


def crane(m=1, high=235):
    """Down from above the battle to before it."""
    return [(0, (m * 160, high, 330), (0, 30, 40), 50), (0.36, (m * 56, 44, 262), (0, 58, 0), 46), (1, (m * 14, 16, 226), (0, 65, 0), 45)]


def orbit(m=1, a0=54, a1=6, d=240, u0=30, u1=15, fov=45):
    """Round it, from its side to before it."""
    keys = []
    for share, part in ((0, 0.0), (0.4, 0.62), (1, 1.0)):
        a = math.radians(a0 + (a1 - a0) * part)
        keys.append((share, (m * math.sin(a) * d, u0 + (u1 - u0) * part, math.cos(a) * d), (0, 58 + 6 * part, 0), fov))
    return keys


def flyby(m=1, roll=5):
    """Past it from one side, banking."""
    return [(0, (-m * 225, 34, 205), (-m * 45, 46, 0), 52, m * roll), (0.42, (-m * 74, 19, 216), (0, 60, 0), 47, m * roll * 0.3), (1, (m * 22, 14, 218), (0, 66, 0), 46, 0)]


def under(m=1):
    """Towards it, and at the end nearly under it into the battle."""
    return [(0, (m * 44, 12, 264), (0, 58, 0), 45), (0.62, (m * 18, 12, 214), (0, 65, 0), 48), (1, (m * 8, 11, 128), (0, 88, 0), 60)]


def whip(r, u, o, m=1, held=0.12):
    """On something beside it first (r, u, o), then round to it as it comes."""
    return [(0, (m * 70, 17, 244), (r, u, o), 34), (held, (m * 66, 17, 243), (r, u, o), 34), (held + 0.13, (m * 56, 16, 238), (0, 58, 0), 46), (1, (m * 12, 18, 222), (0, 65, 0), 45)]


# ---- the acts ---------------------------------------------------------------------------------------------------------

def one():
    """Highland Rift at first light: the battle on the tube in the prologue, and we fall into it."""
    # (Its clock is the song's own: it is fought from the first note on. TA's camera scrolls from the Arm's column to where it
    # meets the Core's.)
    x, z = 15096, 2104
    a = Act("one", "one", "Highland Rift", "First light", [[0, 6.2], [16.7, 6.35], [40, 7.6]], lead=PARTS["one"]["cuts"][0], seed=21,
            about="first light over the highlands, the battle that is on the tube in the room", boards=True, rain=False,
            over=[[0, x - 470, z + 30], [3.2, x - 400, z + 30], [6.4, x - 20, z + 6], [9.4, x, z], [40, x, z]])

    # TOTAL ANNIHILATION, out of the wreckage of the battle we have watched: from where TA's camera had it, down into it.
    s = a.shot((x, z), 180, [(0, (0, 1748, 874), (0, 0, 0), 14), (0.36, (46, 26, 285), (0, 68, 0), 44), (1, (10, 20, 250), (0, 74, 0), 42)], "gather", "blast",
               room=(290, 124), foot=30, clear=900, lamps=0.8)
    pace = dict(ARMSTUMP=51, ARMBULL=33, ARMPW=54, ARMROCK=36, ARMHAM=33, ARMFLASH=60, CORRAID=48, CORREAP=36, CORAK=52, CORSTORM=38, CORTHUD=34)
    arm = [("ARMSTUMP", 118, -40), ("ARMPW", 128, 66), ("ARMSTUMP", 140, -112), ("ARMPW", 150, 116), ("ARMBULL", 176, 10), ("ARMROCK", 186, 76), ("ARMBULL", 204, -70),
           ("ARMHAM", 214, 130), ("ARMSTUMP", 168, -176), ("ARMHAM", 246, -20), ("ARMROCK", 236, -140), ("ARMPW", 268, 50), ("ARMFLASH", 150, 178), ("ARMHAM", 280, -90)]
    core = [("CORRAID", 122, 14), ("CORAK", 132, -76), ("CORRAID", 150, 100), ("CORAK", 146, -140), ("CORREAP", 184, -24), ("CORSTORM", 190, 58), ("CORREAP", 212, 84),
            ("CORTHUD", 226, -96), ("CORRAID", 176, 168), ("CORTHUD", 250, 26), ("CORSTORM", 240, -170), ("CORAK", 262, 130), ("CORAK", 170, -200), ("CORTHUD", 286, -50)]
    labels = {}
    for side, ranks, edge in ((0, arm, -1), (1, core, 1)):
        for k, (kind, r, o) in enumerate(ranks):
            far = pace[kind] * (6.6 + (k * 7 % 5) * 0.35)
            labels[side, k] = s.unit(kind, side, edge * (r + far), o, (-edge, 0))
            s.order(0.1 - s.t, labels[side, k], "move", by=(-edge * far, 0))
    # (On the song's low strokes, some of them go up: what the sign is made of.)
    low = [b for b in BEATS if SHEET["moments"]["low"] - 0.05 <= b <= SHEET["moments"]["hush"] + 0.05]
    for b, who in zip(low, [(1, 0), (0, 0), (1, 2), (0, 4), (1, 5), (0, 1)]):
        a.table("event", t=b, do="kill", units=labels[who])
        side, k = who
        kind, r, o = (arm, core)[side][k]
        s.event(0, "explosion", (-r, r)[side], o, when=b, size=60)
    s.salvo([(-90, -40), (110, -90), (-150, -160), (60, -30)], s.beats(0.0, 3.0, 1), size=48)

    # Slammed onto its rails over a column that rolls to the front under it.
    s = a.shot((14584, 1848), 340, flyby(1), "slam", "topple", room=(250, 96), foot=34)
    s.march(["ARMSTUMP", "ARMSTUMP", "ARMBULL", "ARMSTUMP", "ARMSTUMP"], 0, (10, 70), (420, 0))
    s.front(-120, ["ARMHAM", "ARMROCK", "ARMHAM", "ARMROCK"], ["CORTHUD", "CORSTORM", "CORTHUD", "CORSTORM"], reach=150)

    # Up like a range's targets, Peewees running by close to the lens.
    s = a.shot((14328, 1384), 25, hero(-1), "spring", "drop", room=(250, 96), foot=36)
    s.march(["ARMPW"] * 7, 0, (120, 46), (-420, 0), gap=36)
    s.march(["ARMPW"] * 5, 0, (60, 10), (-420, 0), gap=42)
    s.front(-130, ["ARMSTUMP"] * 3, ["CORRAID"] * 3, reach=140)

    # Built by the nanolathe.
    s = a.shot((15352, 1320), 340, orbit(1), "nano", "blast", room=(250, 100), foot=14)
    for side in (-1, 1):
        s.unit("ARMCV", 0, side * 165, 40, (-side, -0.3), at=-1)
        s.unit("ARMCK", 0, side * 150, 88, (-side, -0.7), at=-1)
    s.front(-150, ["ARMGUARD"], ["CORREAP", "CORREAP"], reach=200)

    # Out of the ground, and a Krogoth walks through it.
    s = a.shot((15704, 5176), 20, stand(1, 214, 11, 48), "rise", "trample", room=(250, 90), foot=26, leave=1.5)
    s.unit("CORKROG", 1, 0, -100, (0, 1), label="krogoth", at=-1)
    s.order(-0.9, "krogoth", "move", by=(0, 420))

    # The last of the act: bombers come over.
    s = a.shot((15064, 3064), 340, under(-1), "gather", "blast", room=(250, 96), foot=30)
    s.march(["ARMBULL"] * 4, 0, (60, 60), (300, 0), gap=62)
    return a


def two():
    """Sapphire Reach towards noon: the sea."""
    a = Act("two", "two", "Sapphire Reach", "Battle stations", [[0, 9.6], [26, 11.4]], lead=5.0, seed=22, about="the war at sea, towards noon", boards=True, rain=False)
    ships = dict(clear=0)

    # Out of the sea between two battleships.
    s = a.shot((8680, 6664), 330, orbit(1, 58), "rise", "blast", room=(260, 100), foot=26, **ships)
    s.unit("ARMBATS", 0, -165, -75, (1, 0.12), at=-4)
    s.unit("CORBATS", 1, 250, -190, (-1, 0.1), at=-4)
    s.unit("ARMCRUS", 0, -250, -210, (1, 0.1), at=-4)
    s.unit("CORCRUS", 1, 330, -330, (-1, 0.2), at=-4)

    # Destroyers in line ahead, close by.
    s = a.shot((2184, 6440), 335, tele(-1), "slam", "drop", room=(250, 92), foot=46, **ships)
    s.march(["ARMROY"] * 4, 0, (30, 78), (420, 0), at=-2, gap=105)
    s.front(-190, ["ARMROY", "ARMCRUS"], ["CORROY", "CORCRUS"], reach=210, spacing=120, at=-4)

    # The landing.
    s = a.shot((5400, 7110), 345, crane(1), "gather", "blast", room=(250, 96), foot=36)
    s.march(["ARMANAC"] * 4, 0, (-70, 210), (10, -420), at=-1.2, gap=66)
    s.march(["ARMSH"] * 4, 0, (75, 250), (-10, -420), at=-1.2, gap=66)
    s.march(["ARMANAC"] * 3, 0, (-200, 160), (10, -420), at=-1.2, gap=70)
    s.unit("CORHLT", 1, -120, -230, (0, 1), at=-3)
    s.unit("CORHLT", 1, 130, -250, (0, 1), at=-3)
    s.unit("CORRAID", 1, 0, -240, (0, 1), at=-3, count=4, spacing=60)
    s.salvo([(-130, 60), (110, 100), (-30, -120), (170, -60)], s.beats(1.0, 3.2, 2), weapon="MEDIUM_UNIT")

    # Fast boats between its posts.
    s = a.shot((9800, 6440), 305, hero(1), "spring", "topple", room=(250, 96), foot=30, **ships)
    s.march(["ARMPT"] * 5, 0, (-60, 60), (460, -90), at=-1.4, gap=70)
    s.march(["CORPT"] * 4, 1, (130, -90), (-460, -40), at=-1.4, gap=80)
    s.salvo([(-60, -60), (90, -110), (20, 40)], s.beats(0.8, 2.6, 2), weapon="MEDIUM_UNIT")

    # A carrier sends its wing out over us.
    s = a.shot((14280, 10696), 335, under(-1), "rise", "drop", room=(250, 96), foot=30, **ships)
    s.unit("ARMCARRY", 0, -40, -120, (1, 0.1), at=-3)
    s.fly(["ARMHAWK"] * 5, 0, (0, -760), (0, 1), 120, at=-1.0)
    s.fly(["ARMHAWK"] * 5, 0, (40, -1150), (0, 1), 95, at=-0.6)

    # The missile ships' salvo.
    s = a.shot((5544, 6440), 330, flyby(-1), "forge", "blast", room=(250, 96), foot=28, **ships)
    s.guns(["ARMMSHIP", "ARMMSHIP"], 0, (-170, -90), (0, -110), (1, 0), (1500, -400), at=-4, fire=-1.2)
    s.guns(["CORMSHIP", "CORMSHIP"], 1, (190, -100), (0, -110), (-1, 0), (-1500, -400), at=-4, fire=-1.2)
    return a


def three():
    """Foundry Deck at dusk: the works."""
    a = Act("three", "three", "Foundry Deck", "The night shift", [[0, 17.0], [14, 17.6], [36, 18.6]], lead=5.0, seed=23, about="the works at dusk")

    s = a.shot((2552, 824), 270, orbit(1, 40), "nano", "topple", room=(250, 96), foot=30)
    s.unit("ARMVP", 0, -190, -70, (0, 1), label="plant", at=-4)
    s.order(-3, "plant", "produce", type="ARMSTUMP", seconds=5.0)
    s.unit("CORVP", 1, 195, -80, (0, 1), label="works", at=-4)
    s.order(-3, "works", "produce", type="CORRAID", seconds=5.0)
    s.unit("ARMCV", 0, -120, 60, (1, -0.5), at=-2)
    s.unit("CORCV", 1, 130, 64, (-1, -0.5), at=-2)

    s = a.shot((1272, 3992), 250, flyby(-1), "forge", "blast", room=(250, 96), foot=30, lamps=0.4)
    s.march(["CORGOL"] * 5, 1, (90, 66), (-380, 0), at=-2, gap=60)

    s = a.shot((3736, 5320), 285, crane(-1, 190), "nano", "drop", room=(250, 100), foot=16, lamps=0.4)
    s.unit("ARMCOM", 0, -150, 34, (1, -0.25), at=-2)
    s.unit("CORCOM", 1, 150, 34, (-1, -0.25), at=-2)

    s = a.shot((4776, 4872), 245, crane(1, 260), "slam", "blast", room=(250, 96), foot=38, lamps=0.5)
    for k in range(5):
        s.march(["ARMPW"] * 7, 0, (-112 + 56 * k, 70), (0, 420), at=-1.6, gap=52)

    s = a.shot((840, 3544), 295, hero(-1), "spring", "drop", room=(250, 96), foot=26, lamps=0.6)
    s.unit("CORHLT", 1, 175, 70, (-1, -0.8), at=-3)
    s.unit("CORLLT", 1, -170, 90, (1, -0.8), at=-3)
    s.march(["ARMFLASH"] * 5, 0, (40, -70), (320, 0), at=-1.4, gap=58)

    s = a.shot((3384, 4904), 270, orbit(1, 62), "rise", "sink", room=(250, 96), foot=30, lamps=0.7)
    s.fly(["ARMCA"] * 3, 0, (-330, -60), (1, 0.05), 60, at=-1.2, apart=(46, 60))
    s.march(["ARMFARK"] * 4, 0, (-60, 70), (330, 0), at=-1.6, gap=48)

    s = a.shot((2824, 5768), 235, under(-1), "gather", "topple", room=(250, 96), foot=40, lamps=0.8)
    s.march(["ARMBULL"] * 5, 0, (-48, 40), (0, 420), at=-1.6, gap=66)
    s.march(["ARMLATNK"] * 6, 0, (52, 70), (0, 420), at=-1.6, gap=54)

    s = a.shot((2760, 3944), 280, whip(-190, 62, -110, 1), "slam", "blast", room=(250, 96), foot=30, lamps=0.9)
    s.guns(["ARMVULC"], 0, (-190, -110), (0, 0), (1, 0), (1500, -300), at=-4, fire=-2)
    s.guns(["CORBUZZ"], 1, (200, -130), (0, 0), (-1, 0), (-1500, -300), at=-4, fire=-2)
    return a


def four():
    """Cinder Basin by night, the longest."""
    a = Act("four", "four", "Cinder Basin", "No man's land", [[0, 20.6], [46, 22.6]], lead=5.0, seed=24, about="the fires of the night", moon=[20, 26])
    night = dict(lamps=1.0, shine=0.12)

    s = a.shot((13368, 8472), 22, crane(1), "gather", "blast", room=(250, 96), foot=30, **night)
    s.front(-80, ["ARMBULL", "ARMHAM", "ARMSTUMP", "ARMZEUS", "ARMBULL"], ["CORREAP", "CORTHUD", "CORRAID", "CORPYRO", "CORREAP"], reach=130, deep=2)
    s.salvo([(-120, -60), (100, -110), (-40, -200), (160, -40), (0, -90)], s.beats(0.0, 3.0), size=52)

    s = a.shot((14040, 9240), 80, stand(-1, 228, 13, 46), "forge", "dgun", room=(250, 96), foot=14, leave=1.3, **night)
    s.unit("ARMCOM", 0, -185, 26, (1, 0), label="burner", at=-2)
    s.order(s.long - 1.75, "burner", "dgun", to=(60, 8))

    s = a.shot((11832, 8088), 335, flyby(-1), "slam", "topple", room=(250, 96), foot=34, **night)
    s.march(["CORGOL"] * 5, 1, (110, 62), (-300, 0), at=-2, gap=58)
    s.front(-150, ["ARMROCK"] * 4, ["CORSTORM"] * 4, reach=170)

    # Out of the lava.
    s = a.shot((12300, 9100), 0, orbit(-1, 50, 6, 262, 22, 26, 44), "rise", "sink", room=(270, 104), foot=18, lamps=0.4, shine=0.12, clear=0)

    s = a.shot((8472, 8856), 190, hero(1), "spring", "drop", room=(250, 96), foot=28, **night)
    s.march(["CORPYRO"] * 6, 1, (140, 60), (-320, 0), at=-1.6, gap=44)
    s.unit("ARMLLT", 0, -170, -30, (1, 0.4), at=-3)
    s.unit("ARMSTUMP", 0, -190, 40, (1, 0.4), at=-3)

    s = a.shot((9144, 8760), 165, crane(-1, 200), "nano", "blast", room=(250, 100), foot=14, **night)
    s.unit("CORACV", 1, -170, 30, (1, -0.2), at=-2)
    s.unit("CORACV", 1, 170, 30, (-1, -0.2), at=-2)
    s.unit("CORNECRO", 1, -140, 74, (1, -0.6), at=-2)
    s.unit("CORNECRO", 1, 140, 74, (-1, -0.6), at=-2)

    s = a.shot((8184, 5496), 340, stand(-1, 214, 10, 48), "gather", "trample", room=(250, 90), foot=26, leave=1.2, **night)
    s.unit("CORKROG", 1, -62, -98, (0, 1), label="krog1", at=-1)
    s.unit("CORKROG", 1, 66, -110, (0, 1), label="krog2", at=-1)
    s.order(-0.4, ["krog1", "krog2"], "move", by=(0, 420))

    s = a.shot((12792, 8088), 20, whip(-190, 60, -60, 1), "slam", "blast", room=(250, 96), foot=30, **night)
    s.guns(["ARMBRTHA"], 0, (-190, -60), (0, 0), (1, 0.3), (1700, 300), at=-5, fire=-4)
    s.guns(["CORINT"], 1, (200, -90), (0, 0), (-1, 0.3), (-1700, 300), at=-5, fire=-4)
    s.guns(["ARMMART"] * 4, 0, (-150, 60), (46, 8), (1, 0.4), (900, 300), at=-3, fire=-1)

    # And out of the next one.
    s = a.shot((8700, 6700), 0, orbit(1, 46, -4, 256, 60, 16, 44), "rise", "blast", room=(270, 104), foot=20, lamps=0.4, shine=0.12, clear=0)

    s = a.shot((13272, 11064), 150, hero(-1), "gather", "drop", room=(250, 96), foot=32, **night)
    s.unit("ARMZEUS", 0, -150, 34, (1, -0.1), at=-3, count=1)
    s.unit("ARMZEUS", 0, -165, -30, (1, 0), at=-3)
    s.unit("ARMZEUS", 0, -140, -90, (1, 0), at=-3)
    s.unit("CORCAN", 1, 90, 30, (-1, 0), at=-3)
    s.unit("CORCAN", 1, 110, -40, (-1, 0), at=-3)
    s.unit("CORSUMO", 1, 130, -100, (-1, 0), at=-3)

    s = a.shot((11928, 11160), 190, stand(1, 232, 14, 46), "forge", "dgun", room=(250, 96), foot=14, leave=1.3, **night)
    s.unit("CORCOM", 1, -185, 26, (1, 0), label="burner2", at=-2)
    s.order(s.long - 1.75, "burner2", "dgun", to=(60, 8))

    s = a.shot((14040, 8568), 45, [(0, (60, 12, 245), (0, 62, 0), 46), (1, (0, 14, 225), (0, 72, 0), 48)], "slam", "blast", room=(260, 100), foot=34, leave=0.9, **night)
    s.front(-90, ["ARMBULL"] * 4, ["CORREAP"] * 4, reach=130, deep=2)
    # (Its size for a mod with arms of its own: their largest.)
    s.event(s.long - 0.95, "explosion", 0, -420, weapon="NUCLEAR_MISSILE", size=256)
    return a


def five():
    """Frostfall Hollow, first light: TA Reborn's own roll begins."""
    a = Act("five", "five", "Frostfall Hollow", "A new day", [[0, 5.7], [6, 6.1], [22, 7.0]], lead=5.0, seed=25, about="first light on the snow", boards=True)

    s = a.shot((5272, 712), 15, [(0, (-70, 14, 265), (0, 58, 0), 42), (1, (30, 22, 235), (0, 62, 0), 42)], "nano", "stay", room=(280, 116), foot=12, whole=3.4, lamps=0.5)
    s.unit("ARMCOM", 0, -175, 60, (1, -0.35), at=-3)

    s = a.shot((6888, 5448), 340, flyby(1), "rise", "drop", room=(250, 96), foot=32)
    s.march(["ARMBULL", "ARMSTUMP", "ARMSTUMP", "ARMBULL", "ARMSTUMP"], 0, (0, 64), (420, 0), at=-1.6, gap=60)

    s = a.shot((2744, 7688), 20, orbit(-1, 58), "gather", "blast", room=(250, 96), foot=32)
    s.march(["ARMFIDO"] * 6, 0, (-60, 70), (420, 0), at=-1.6, gap=48)
    s.front(-130, ["ARMHAM", "ARMROCK", "ARMHAM"], ["CORTHUD", "CORSTORM", "CORTHUD"], reach=150)
    return a


def six():
    """Sunscar Dunes at noon, the loudest: everything there is."""
    a = Act("six", "six", "Sunscar Dunes", "High noon", [[0, 11.2], [36, 13.0]], lead=5.0, seed=26, about="everything at once, at noon", boards=True)

    # Bulldogs and Panthers under it, at us.
    s = a.shot((5064, 4888), 300, under(-1), "slam", "blast", room=(260, 100), foot=40)
    for k, r in enumerate((-120, -56, 10, 74, 138)):
        s.march(["ARMBULL" if k % 2 else "ARMLATNK"] * 5, 0, (r, 60 + 24 * (k % 2)), (0, 420), at=-1.6, gap=70)
    s.salvo([(-150, -60), (90, -30), (30, -120), (-60, -40)], s.beats(0.9, 3.2, 1), size=48)

    # Bombers: a carpet of it, on the beat.
    s = a.shot((1080, 1256), 320, hero(1), "gather", "blast", room=(250, 96), foot=28)
    s.fly(["ARMPNIX"] * 5, 0, (60, -520), (-0.1, 1), 150, at=-0.4, apart=(80, 60))
    s.salvo([(-170, -140), (-110, -120), (-50, -140), (10, -120), (70, -140), (130, -120), (190, -140)], s.beats(0.4, 3.0, 1), weapon="LARGE_BUILDINGEX")

    s = a.shot((5432, 5464), 335, flyby(1), "spring", "drop", room=(250, 96), foot=30)
    s.march(["CORAK"] * 8, 1, (110, 78), (-420, 0), at=-1.4, gap=36)
    s.march(["ARMFLASH"] * 5, 0, (-80, -60), (420, 0), at=-1.4, gap=54)

    # An Annihilator's beam across it.
    s = a.shot((3640, 1000), 300, whip(-210, 24, 30, 1, 0.16), "forge", "topple", room=(250, 96), foot=30)
    s.unit("ARMANNI", 0, -210, 30, (1, 0), at=-4)
    s.unit("CORREAP", 1, 250, 20, (-1, 0), at=-4, count=1)
    s.unit("CORREAP", 1, 290, -40, (-1, 0), at=-4, count=1)
    s.unit("CORGOL", 1, 240, -110, (-1, 0), at=-4)

    s = a.shot((1016, 840), 290, stand(1, 214, 10, 48), "rise", "trample", room=(250, 90), foot=26, leave=1.2)
    s.unit("CORKROG", 1, 4, -104, (0, 1), label="krog", at=-1)
    s.order(-0.4, "krog", "move", by=(0, 420))
    s.unit("ARMPW", 0, -90, 120, (0.4, -1), at=-2, count=2, spacing=40)
    s.unit("ARMPW", 0, 100, 130, (-0.4, -1), at=-2, count=2, spacing=40)

    s = a.shot((2504, 5144), 325, crane(-1), "gather", "blast", room=(250, 96), foot=32)
    s.guns(["ARMMART"] * 5, 0, (-120, 66), (58, 4), (1, -0.6), (900, -700), at=-3, fire=-1.4)
    s.guns(["ARMMERL"] * 4, 0, (-190, -60), (0, -56), (1, -0.4), (1000, -900), at=-3, fire=-1.0)

    s = a.shot((4568, 5432), 350, orbit(1, 60), "slam", "drop", room=(250, 96), foot=28)
    s.fly(["ARMBRAWL"] * 5, 0, (-420, -30), (1, 0.08), 62, at=-1.2, apart=(56, 50))
    s.front(-110, ["ARMWAR"] * 3, ["CORTHUD"] * 3, reach=150)

    s = a.shot((712, 1016), 310, hero(-1), "spring", "topple", room=(250, 96), foot=30)
    s.march(["CORSTORM", "CORTHUD"] * 4, 1, (130, 62), (-360, 0), at=-1.6, gap=40)
    s.salvo([(120, -60), (-130, -80), (20, -100)], s.beats(0.4, 2.2, 1), size=48)

    s = a.shot((5128, 5304), 315, under(1), "gather", "blast", room=(260, 100), foot=34)
    s.front(-70, ["ARMBULL", "ARMZEUS", "ARMSTUMP", "ARMHAM"], ["CORREAP", "CORPYRO", "CORRAID", "CORTHUD"], reach=125, deep=2)
    s.march(["ARMBULL"] * 5, 0, (30, 70), (330, 0), at=-1.6, gap=64)
    s.salvo([(-130, -40), (120, -70), (-60, -150), (60, -30)], s.beats(0.2, 2.2, 1), size=60)
    return a


# TA's own last word on its credits' screen, in letters of five dots by seven.
FONT = {
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "V": ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "N": ["#...#", "##..#", "##..#", "#.#.#", "#..##", "#..##", "#...#"],
    "I": ["###", ".#.", ".#.", ".#.", ".#.", ".#.", "###"],
    "C": [".####", "#....", "#....", "#....", "#....", "#....", ".####"],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
    "Y": ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
}


def dots(lines, apart=1.6, space=3.0, down=9.5):
    """The dots of words in the middle of a page: (to the right, down), a dot apart."""
    out = []
    for k, words in enumerate(lines):
        x = -(sum(space if c == " " else len(FONT[c][0]) + apart for c in words) - apart) / 2
        for c in words:
            if c == " ":
                x += space
                continue
            for j, row in enumerate(FONT[c]):
                out += [(x + i + 0.5, (k - (len(lines) - 1) / 2) * down + j - 3) for i, on in enumerate(row) if on == "#"]
            x += len(FONT[c][0]) + apart
    return out


def finale():
    """Frostfall Hollow at sunset: two armies drawn up against each other in the last long note. They charge, and in place of
    a battle they stand as TA's own last word, on the song's last strokes, under fireworks."""
    m = SHEET["moments"]
    lead, x, z = 4.0, 980, 2400
    song = lambda at: at - m["last_held"] + lead
    a = Act("finale", "finale", "Frostfall Hollow", "Cease fire", [[0, 17.25], [song(184.83), 17.62], [song(m["hits"]), 18.3], [song(m["last"]), 18.5]], lead=lead, seed=57,
            about="two armies, and what they say in the end", teams=(1, 1))
    a.clear(x, z, 1500)
    # (Read looking west, into the sun: `r` px to the right is north, `u` up, `o` towards the reader, east.)
    place = lambda r, o: (x + o, z - r)

    # A row of men for every row of dots, each behind the other as they stand in it: nobody has to pass anybody, and all
    # of them have about as far to go: they are there as the first of the last strokes falls.
    DOT, FRONT, RANK = 32, 290, 34
    charge = song(184.41)
    rows, lines, n = {}, [[], [], []], 0
    for u, v in dots(["HAVE A", "NICE", "DAY"]):
        rows.setdefault((0 if u < 0 else 1, v), []).append(abs(u) * DOT)
    for (side, v), row in sorted(rows.items()):
        edge = 1 if side else -1
        for rank, to in enumerate(sorted(row)):
            # (Uneven by a few px, as men are: no two ranks alike.)
            start = FRONT + rank * RANK + (n * 7 % 5 - 2)
            at, goal = place(edge * start, v * DOT), place(edge * to, v * DOT)
            a.table("unit", type="CORAK" if side else "ARMPW", side=side, at=[round(at[0]), round(at[1])], heading=180 if side else 0, label=f"m{n}", hold=True)
            a.table("order", t=charge + rank * 0.03 + (n * 5 % 7) * 0.02, units=f"m{n}", do="move", at=[round(goal[0]), round(goal[1])], formation=False)
            lines[0 if v < -4 else 1 if v < 5 else 2].append(f"m{n}")
            n += 1

    # Between them, low, the sun ahead; then up out of it as they come, the lens longer and longer, till the world is as
    # flat as it was on the tube.
    low, high = song(185.5), song(190.9)
    steps = 14
    keys = [(0.0, 0.0), (low, 0.02)] + [(low + (high - low) * k / steps, 0.02 + 0.98 * (k / steps) ** 2 * (3 - 2 * k / steps)) for k in range(1, steps + 1)] + [(song(m["stop"]) + 30, 1.03)]
    for t, s in keys:
        on = lambda a, b: a + (b - a) * s
        tilt, fov, across = math.radians(on(-0.7, 63.4)), on(42, 18), math.exp(on(math.log(640), math.log(925)))
        far = across / 2 / math.tan(math.radians(fov) / 2)
        look = on(26, 0)
        eye = place(0, far * math.cos(tilt))
        at = place(0, 0)
        a.key(t, (eye[0], max(look + far * math.sin(tilt), 6), eye[1]), (at[0], look, at[1]), fov)

    # Whoever sits at that desk has them all selected: a line lights up on each of the first three of the last strokes.
    beats = [b for b in BEATS if m["hits"] - 0.05 <= b <= m["last"] + 3.5]
    for k in range(3):
        a.table("event", t=song(beats[k]), do="select", units=[who for line in lines[:k + 1] for who in line])

    # A firework on every one of the last strokes, and on after them on the tube.
    places = [(-650, -260), (650, -180), (-600, 240), (640, 300), (-330, -560), (350, -580), (700, 60), (-700, 20), (0, -640)]
    for k, b in enumerate(beats):
        r, o = places[k % len(places)]
        at = place(r, o)
        a.table("event", t=song(b), do="firework", at=[round(at[0]), round(at[1])], size=230.0 + (k * 37 % 80))
    return a


ACTS = {"one": one, "two": two, "three": three, "four": four, "five": five, "six": six, "finale": finale}


def main():
    ids = sys.argv[1:] or list(ACTS)
    for name in ids:
        if name not in ACTS:
            raise SystemExit(f"no act {name!r}: {', '.join(ACTS)}")
        act = ACTS[name]()
        path = OUT / f"{name}.toml"
        path.write_text(act.text(), encoding="utf-8", newline="\n")
        print(f"{path.name}: {len(act.shots)} shots")


if __name__ == "__main__":
    main()
