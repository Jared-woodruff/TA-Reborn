"""TA Reborn's own buildings for TA's cities (original models): the fifteen that stand on urban worlds, each as broad
and as tall as the painting it stands in for and of the same make, in its three states: whole (as whole as the war has
left it), wrecked, and its bare steel. Built of citykit.py's walls, floors and beams; their surfaces are
city_textures.py's.

    python tools/features/city.py [--out crates/ta_render/features/city] [--only 6,12]

makes `city.glb` (a minute on sixteen cores). To look at them, in Blender: city_look.py.
"""
import argparse
import json
import math
import os
import struct
import time
from concurrent.futures import ProcessPoolExecutor

import numpy as np

import citykit as K
import city_walls
from citykit import INF, UP, inset, moved, ngon, rect, scaled, turned

SLOT = dict(cols=1, rows=1, w=0.34, h=0.94, lo=0.06, hi=0.9, deep=3.0, kind=2, lit=0.0)


def b01(b):
    """The Foundry: a tower on four great feet, its belly split, a wheel of claws about the crucible at its head."""
    # Its feet: four blocks set askew, leaning in to the tower, a coping on each.
    for k, (x, z, t) in enumerate(((-52, 46, 42), (50, 46, -42), (-50, -44, -42), (52, -44, 42))):
        p = turned(rect(-25, 25, -21, 21), t)
        b.vol(moved(p, x, z), -6, moved(p * 0.94, x * 0.92, z * 0.92), 60, mat="concrete", panes={None: dict(cols=3, rows=2, w=0.5, h=0.34, lo=0.1, hi=0.86, kind=1, lit=0.35, deep=1.4)} if k < 2 else None)
        b.vol(moved(p * 0.99, x * 0.92, z * 0.92), 60, moved(p * 0.99, x * 0.92, z * 0.92), 66, mat="plating")
        b.vol(moved(p * 0.82, x * 0.9, z * 0.9), 66, moved(p * 0.58, x * 0.62, z * 0.62), 122, mat="concrete", edge=3.0)
        b.beam((x * 0.55, 118, z * 0.55), (x * 0.34, 176, z * 0.34), 17, 13, mat="concrete", w2=9, h2=9)
        # (Mains from its foot up to the belly, a valve at the bottom of each.)
        sx = math.copysign(1, x)
        b.pipe([(x * 1.5, 2, z * 0.9), (x * 1.56, 26, z * 0.86), (x * 1.5, 58, z * 0.74), (x * 1.2, 96, z * 0.6), (x * 0.86, 120, z * 0.48)], 2.0)
        b.lathe(x * 1.52, z * 0.88, [(0.5, 2), (4.6, 6), (5.0, 9), (4.6, 12), (0.5, 16)], "metal", sides=(10, 7, 4)[b.lod])
    # A gate between its front feet.
    b.vol(rect(-15, 15, 18, 60), -4, rect(-12, 12, 18, 54), 40, mat="concrete", panes={2: dict(cols=1, rows=1, w=0.5, h=0.7, lo=0.0, hi=0.9, kind=3, lit=0, deep=5)})
    b.vol(rect(-9, 9, 50, 76), -4, rect(-7, 7, 50, 70), 20, mat="plating")
    # Its trunk and belly: eight sides, a collar of plate, the belly in two shells with the mains between.
    b.vol(ngon(8, 47, turn=22.5), -4, ngon(8, 42, turn=22.5), 104, mat="concrete", panes={1: dict(cols=2, rows=3, w=0.55, h=0.4, lo=0.45, hi=0.95, kind=0, lit=0.4)})
    b.vol(ngon(8, 50, turn=22.5), 104, ngon(8, 52, turn=22.5), 116, mat="plating")
    b.vol(ngon(8, 50, turn=22.5), 116, ngon(8, 38, turn=22.5), 158, mat="concrete", panes={i: dict(cols=3, rows=2, w=0.6, h=0.5, lo=0.1, hi=0.9, kind=0, lit=0.45) for i in range(8)})
    b.beam((-8, 130, 46), (14, 152, 52), 40, 17, mat="plating")
    b.lathe(0, 0, [(28, 158), (28, 268)], "metal", sides=(14, 9, 6)[b.lod])
    for side in (-1, 1):
        a = [(-62, 62), (118, 242)][side < 0]
        seg = (9, 6, 3)[b.lod]
        prof = [(33, 158), (43, 176), (46, 206), (44, 236), (36, 258), (26, 268)]
        for s in range(seg):
            a0, a1 = (np.radians(a[0] + (a[1] - a[0]) * (s + e) / seg) for e in (0, 1))
            for (r0, y0), (r1, y1) in zip(prof[:-1], prof[1:]):
                if not b.stands(np.cos(a0) * r0, y1, np.sin(a0) * r0):
                    continue
                q = [(np.cos(a0) * r0, y0, np.sin(a0) * r0), (np.cos(a1) * r0, y0, np.sin(a1) * r0), (np.cos(a1) * r1, y1, np.sin(a1) * r1), (np.cos(a0) * r1, y1, np.sin(a0) * r1)]
                tilt = (r0 - r1) / (y1 - y0)
                ns = [K.F.unit(np.array([np.cos(t), tilt, np.sin(t)])) for t in (a0, a1, a1, a0)]
                b.face("masonry", q, out=ns[0] + ns[1], normals=ns)
        for end in (a[0], a[1]):
            t = np.radians(end)
            for (r0, y0), (r1, y1) in zip(prof[:-1], prof[1:]):
                if b.stands(np.cos(t) * r0, y1, np.sin(t) * r0):
                    b.face("concrete", [(np.cos(t) * 24, y0, np.sin(t) * 24), (np.cos(t) * r0, y0, np.sin(t) * r0), (np.cos(t) * r1, y1, np.sin(t) * r1), (np.cos(t) * 24, y1, np.sin(t) * 24)], out=(-np.sin(t) * (1 if end == a[1] else -1), 0, np.cos(t) * (1 if end == a[1] else -1)), shade=0.8)
    for x in (-9, 0, 9):
        b.pipe([(x, 120, 47), (x, 168, 42), (x * 0.9, 262, 32)], 2.6)
    # The head: a neck, the cradle's ribs, the crucible open to the south, and the claws about it.
    b.lathe(0, 0, [(26, 268), (20, 282), (19, 300), (24, 312), (38, 338), (43, 352), (43, 362)], "concrete")
    for k in range(10):
        t = np.radians(36 * k + 18)
        b.beam((np.cos(t) * 21, 300, np.sin(t) * 21), (np.cos(t) * 48, 362, np.sin(t) * 48), 5.5, 7, mat="plating", w2=7)
    b.ring(0, 362, 0, 46, 4.5, mat="plating")
    b.funnel(0, 2, 362, 424, 38, 25, lip=5, mat="concrete", throat=0.72)
    b.lathe(0, 2, [(16, 384), (13, 408), (8, 408), (0.1, 398)], "metal", sides=(12, 8, 5)[b.lod])
    for k in range(6):
        t = np.radians(60 * k + 30)
        c, s = np.cos(t), np.sin(t)
        path = [(52, 292, 10), (70, 318, 17), (77, 352, 20), (74, 392, 19), (60, 426, 15), (46, 440, 9)]
        if k in (1, 4):
            path = path[:-2]  # (Shot away.)
        for (r0, y0, w0), (r1, y1, w1) in zip(path[:-1], path[1:]):
            b.beam((c * r0, y0, s * r0), (c * r1, y1, s * r1), w0, 9, w2=w1, h2=9, up=(c, 0.0, s), mat="masonry")
        b.beam((c * 24, 306, s * 24), (c * 60, 306, s * 60), 7, 6, mat="concrete")
    if b.state == "wreck":
        # (Its tower burst open like a flower: the shells of its belly stand out to all sides, the mains among them.)
        for k, (turn, out, high, w) in enumerate(((20, 62, 226, 30), (78, 44, 250, 24), (128, 66, 214, 30), (196, 74, 206, 26), (247, 40, 262, 28), (306, 58, 240, 32))):
            c, s = np.cos(np.radians(turn)), np.sin(np.radians(turn))
            p, q, r = (c * 24, 120, s * 24), (c * (24 + out * 0.42), 120 + (high - 120) * 0.66, s * (24 + out * 0.42)), (c * (24 + out), high, s * (24 + out))
            b.fallen((0, 0, 0), UP, lambda: (b.beam(p, q, w, 7, w2=w * 0.95, mat="masonry", up=(c, 0.3, s)), b.beam(q, r, w * 0.95, 6, w2=w * 0.35, h2=3, mat="masonry", up=(c, 0.3, s), shade=0.7)))
            b.fallen((0, 0, 0), UP, lambda: b.pipe([(c * 14 + s * 12, 130, s * 14 - c * 12), (c * 26 + s * 13, 176, s * 26 - c * 13), (c * 44 + s * 12, 196 + 7 * k, s * 44 - c * 12)], 4.4, sides=(8, 6, 4)[b.lod]))


def b02(b):
    """The Nave: a hall all roof, its ridge climbing to a pinnacle at its northern end, wings of stone leaning on it."""
    def nave(z0, z1, r0, r1, w0, w1, mat, panes=None):
        for s in (-1, 1):
            a, c = (s * w0, -4, z0), (s * w1, -4, z1)
            d, e = (s * 3.0, r0, z0), (s * 3.0, r1, z1)
            out = np.array([s * r0, w0, 0.0])
            q = (a, c, e, d) if s < 0 else (c, a, d, e)
            b.wall(*q, mat, out, panes=panes)
        b.wall((-w0, -4, z0), (w0, -4, z0), (3, r0, z0), (-3, r0, z0), mat, (0, 0, 1))
        b.wall((w1, -4, z1), (-w1, -4, z1), (-3, r1, z1), (3, r1, z1), mat, (0, 0, -1))
        if b.state == "whole":
            b.face("plating", [(-3, r0, z0), (3, r0, z0), (3, r1, z1), (-3, r1, z1)], out=UP)
        else:
            b.within(np.array([(-w0, z0), (w0, z0), (w1, z1), (-w1, z1)], float), -4, np.array([(-4, z0), (4, z0), (4, z1), (-4, z1)], float), max(r0, r1), 20.0, None)
    grid = dict(cols=7, rows=7, w=0.44, h=0.42, lo=0.08, hi=0.86, edge=0.05, deep=1.6, kind=0, lit=0.3)
    nave(70, -46, 74, 158, 24, 34, "masonry", grid)
    # The ridge's spine: a rib of plate standing on it, stepped, up to the pinnacle.
    for z0, z1, y0, y1 in ((76, 38, 54, 104), (38, 0, 100, 132), (0, -40, 130, 166)):
        b.beam((0, y0, z0), (0, y1, z1), 9, 15, mat="concrete", h2=17)
        b.beam((0, y0 + 9, z0), (0, y1 + 10, z1), 3.6, 4, mat="plating")
    b.vol(rect(-15, 15, -62, -30), -4, rect(-9, 9, -52, -34), 168, mat="masonry", panes={0: dict(cols=2, rows=6, w=0.4, h=0.5, lo=0.1, hi=0.95, kind=0, lit=0.4)})
    b.vol(rect(-9, 9, -52, -34), 168, rect(-4, 4, -46, -38), 200, mat="concrete", edge=1)
    b.mast(0, -42, 200, 214, 0.9)
    # Wings: slabs of stone leaning on the nave, two to a side, buttresses between.
    for s in (-1, 1):
        for z, y, x, w, t in ((34, 84, 62, 50, 14), (-38, 118, 66, 58, -10)):
            a, c, s_ = np.radians(t), np.cos(np.radians(t)), np.sin(np.radians(t))
            base = turned(np.array([(-5, -w / 2), (5, -w / 2), (5, w / 2), (-5, w / 2)]), s * t)
            b.vol(moved(base, s * x, z), -5, moved(base * (1, 0.55), s * 17, z - 6), y, mat="concrete", edge=2.0, roof="concrete")
            b.vol(moved(base * (1.9, 0.8), s * (x - 2), z), -5, moved(base * (1.4, 0.7), s * (x - 9), z), 20, mat="masonry")
        b.vol(moved(rect(-7, 7, -7, 7), s * 42, 2), -4, moved(rect(-4, 4, -4, 4), s * 36, 0), 96, mat="concrete", edge=1)
        b.beam((s * 37, 88, 0), (s * 7, 122, -4), 6, 7, mat="concrete")
        b.vol(moved(turned(rect(-9, 9, -12, 12), s * 24), s * 22, 72), -4, moved(turned(rect(-5, 5, -7, 7), s * 24), s * 13, 64), 58, mat="concrete")
    b.vol(ngon(6, 12, 2, 80, 30), -4, ngon(6, 8, 2, 76, 30), 46, mat="concrete")


def b03(b):
    """The Gatehouse: two towers of block before a great gate, a keep behind them, a crown of pinnacles on it."""
    for s in (-1, 1):
        # The front towers, leaning back, and the shoulders behind them.
        b.vol(moved(rect(-23, 24, -17, 24), s * 62, 52), -5, moved(rect(-15, 17, -13, 12), s * 50, 40), 92, mat="masonry", edge=2.5)
        b.vol(moved(rect(-19, 19, -16, 15), s * 50, 40), 92, moved(rect(-19, 19, -16, 15), s * 50, 40), 100, mat="concrete")
        b.vol(moved(rect(-17, 17, -14, 13), s * 48, 38), 100, moved(rect(-14, 14, -12, 10), s * 44, 34), 146, mat="concrete", panes={2: dict(cols=2, rows=2, w=0.42, h=0.5, lo=0.1, hi=0.9, kind=1, lit=0.5)})
        # (Their roofs, tipped to the gate.)
        p = moved(rect(-16, 16, -15, 14), s * 42, 34)
        st = b.stands(s * 42, 150, 34)
        if st:
            e = [(s * 26, 138, 49), (s * 58, 150, 49), (s * 58, 150, 19), (s * 26, 138, 19)]
            f = [(x, y + 9, z) for x, y, z in e]
            b.face("concrete", f, out=UP)
            for i in range(4):
                j = (i + 1) % 4
                b.face("concrete", [e[i], e[j], f[j], f[i]], out=(np.array(e[i]) + e[j]) / 2 - np.mean(e, axis=0))
        # Great slabs on its shoulders, standing out to either side.
        q = turned(np.array([(-4.5, -30), (4.5, -30), (4.5, 30), (-4.5, 30)], float), s * 24)
        b.vol(moved(q, s * 72, -12), 62, moved(q * (1, 0.62), s * 50, -22), 196, mat="masonry", edge=2.0)
        b.beam((s * 44, 96, -14), (s * 70, 74, -12), 12, 12, mat="concrete")
    # The keep: six sides, floor upon floor, the gate's arch before it.
    keep = np.array([(-40, -62), (40, -62), (58, -18), (38, 22), (-38, 22), (-58, -18)], float)
    b.vol(keep, -5, scaled(keep, 0.94), 150, mat="masonry", panes={i: dict(cols=5, rows=5, w=0.3, h=0.5, lo=0.3, hi=0.95, kind=0, lit=0.35) for i in range(6)}, edge=2)
    b.vol(scaled(keep, 0.97), 150, scaled(keep, 0.97), 158, mat="concrete")
    b.vol(scaled(keep, 0.86), 158, scaled(keep, 0.66), 212, mat="concrete", edge=3, panes={i: dict(cols=4, rows=2, w=0.34, h=0.6, lo=0.15, hi=0.8, kind=1, lit=0.5) for i in range(6)})
    b.vol(rect(-27, 27, 14, 46), -5, rect(-26, 26, 14, 40), 52, mat="concrete", panes={2: dict(cols=1, rows=1, w=0.62, h=0.8, lo=0.0, hi=0.95, kind=3, lit=0, deep=9)})
    b.vol(rect(-30, 30, 12, 52), 52, rect(-30, 30, 12, 50), 74, mat="plating", edge=3)
    b.vol(rect(-22, 22, 16, 38), 74, rect(-17, 17, 16, 30), 128, mat="concrete", panes={2: dict(cols=3, rows=2, w=0.36, h=0.7, lo=0.05, hi=0.95, kind=1, lit=0.6)})
    for y in (128, 135, 142):
        b.vol(rect(-27 + (y - 128) / 2, 27 - (y - 128) / 2, 14, 36 - (y - 128)), y, None, y + 7, mat="concrete", edge=1)
    b.vol(rect(-11, 11, 46, 68), -5, rect(-9, 9, 46, 62), 24, mat="plating", panes={2: dict(cols=1, rows=1, w=0.46, h=0.66, lo=0, hi=0.9, kind=3, lit=0, deep=3)})
    b.beam((0, 128, 30), (0, 196, 6), 9, 8, mat="plating", w2=6)
    # The crown.
    b.vol(ngon(8, 31, 0, -16, 22.5), 212, ngon(8, 34, 0, -16, 22.5), 226, mat="concrete", edge=2)
    b.lathe(0, -16, [(20, 226), (17, 244), (9, 252), (0.1, 254)], "metal", sides=(12, 8, 6)[b.lod])
    for k in range(8):
        t = np.radians(45 * k + 22.5)
        high = (272, 280, 262, 278, 266, 280, 268, 274)[k] - (30 if k == 6 else 0)
        b.spike(np.cos(t) * 29, -16 + np.sin(t) * 29, 224, high, 10.5, lean=(np.cos(t) * 7, np.sin(t) * 7), mat="plating" if k % 2 else "concrete", turn=45 * k)


def b04(b):
    """The Ministry: a domed hall on splayed legs of plate, a tower over it, a ring about the tower, seven spires."""
    b.lathe(0, 0, [(64, -4), (66, 6), (66, 20), (60, 24)], "concrete", sides=(28, 16, 9)[b.lod])
    b.lathe(0, 0, [(60, 24), (62, 30), (57, 46), (45, 60), (31, 68)], "masonry", sides=(28, 16, 9)[b.lod])
    for k in range(8):
        t = np.radians(45 * k + 22.5)
        c, s = np.cos(t), np.sin(t)
        r, zr = (88, 66)
        x, z = c * r, s * zr * 1.06
        b.beam((x, -4, z), (c * 34, 78, s * 30), 19, 15, w2=12, h2=14, mat="plating")
        b.vol(moved(turned(rect(-11, 11, -9, 9), 45 * k + 22.5), x, z), -5, moved(turned(rect(-9, 9, -8, 8), 45 * k + 22.5), x * 0.98, z * 0.98), 7, mat="concrete", edge=1)
    b.vol(rect(-9, 9, 52, 76), -4, rect(-8, 8, 52, 72), 26, mat="concrete", panes={2: dict(cols=1, rows=1, w=0.5, h=0.75, lo=0, hi=0.9, kind=3, lit=0, deep=3)})
    # The tower: storeys stepping in, tall windows, galleries of plate.
    stages = ((40, 34, 66, 138, "concrete"), (37, 31, 144, 214, "masonry"), (32, 27, 220, 292, "concrete"))
    for r0, r1, y0, y1, mat in stages:
        b.vol(ngon(8, r0, turn=22.5), y0, ngon(8, r1, turn=22.5), y1, mat=mat, edge=2, panes={i: dict(cols=2, rows=3, w=0.34, h=0.72, lo=0.06, hi=0.96, kind=2 if i % 2 else 1, lit=0.5) for i in range(8)})
        b.vol(ngon(8, r1 + 6, turn=22.5), y1, ngon(8, r1 + 7, turn=22.5), y1 + 6, mat="plating", edge=1)
    # Stairs of green glass and a bay on its western side; a bay torn open at the north-west.
    b.vol(moved(turned(rect(-13, 13, -12, 12), 20), -38, 16), 96, None, 190, mat="concrete", panes={None: dict(cols=2, rows=5, w=0.6, h=0.5, lo=0.05, hi=0.95, kind=1, lit=0.6)})
    b.vol(moved(turned(rect(-13, 13, -12, 12), 20), -38, 16), 190, moved(turned(rect(-4, 4, -4, 4), 20), -38, 16), 218, mat="plating")
    b.vol(rect(-82, -48, -38, -6), 250, rect(-80, -48, -36, -8), 306, mat="masonry", panes={None: dict(cols=3, rows=3, w=0.5, h=0.5, kind=3, lit=0)})
    b.beam((-50, 262, -22), (-20, 232, -10), 14, 14, mat="concrete")
    b.spike(-72, -14, 306, 356, 15, lean=(2, 0), mat="concrete")
    for x, z in ((24, 30), (-26, 30), (34, -20)):
        b.lathe(x, z, [(7, 68), (7, 128), (4, 134), (0.1, 136)], "pane" if b.state == "whole" else "metal", sides=(10, 7, 4)[b.lod])
    # The ring, on its struts, tipped to the south-west.
    b.ring(0, 214, -2, 74, 8, mat="concrete", tilt=(16, 14), flat=1.5, a0=-70, a1=200)
    b.ring(0, 214, -2, 74, 9.5, mat="plating", tilt=(16, 14), flat=1.1, a0=40, a1=52)
    for t in (-40, 20, 95, 160):
        c, s = np.cos(np.radians(t)), np.sin(np.radians(t))
        y = 214 - 74 * s * np.sin(np.radians(16)) + 74 * c * np.sin(np.radians(14))
        b.beam((c * 30, 222, s * 30), (c * 70, y, s * 70), 6, 7, mat="plating")
    # The spires.
    b.vol(ngon(8, 33, turn=22.5), 298, ngon(8, 26, turn=22.5), 340, mat="concrete", edge=2, panes={i: dict(cols=2, rows=2, w=0.4, h=0.7, kind=1, lit=0.6) for i in range(8)})
    for x, z, y0, y1, w in ((0, 2, 338, 490, 23), (-19, -12, 322, 448, 17), (20, -12, 322, 430, 16), (-24, 12, 306, 402, 15), (24, 14, 306, 392, 15), (-4, 25, 300, 378, 16), (6, -27, 306, 414, 15)):
        b.spike(x, z, y0, y1, w, mat="masonry" if w > 15 else "concrete", turn=45 + x, tip=0.16)
    b.ring(0, 352, 0, 30, 2.6, mat="plating")


def b05(b):
    """The Exchange: a hall of ochre stone under a gable, and the great round tower it leans on, its crown cut aslant."""
    turn = 19.0
    hall = turned(rect(-34, 34, -30, 26), turn)
    hall = moved(hall, -28, 22)
    slots = dict(cols=6, rows=2, w=0.26, h=0.9, lo=0.03, hi=0.96, edge=0.02, deep=4.0, kind=2, lit=0.35)
    b.vol(scaled(hall, 1.05), -5, scaled(hall, 1.03), 16, mat="concrete", edge=2)
    b.vol(hall, 16, scaled(hall, 0.985), 262, mat="masonry", edge=0.0, cap=False, panes={2: slots, 3: dict(slots, cols=4), 1: dict(slots, cols=4)})
    b.vol(scaled(hall, 1.03), 262, scaled(hall, 1.03), 268, mat="concrete", edge=1)
    # Its gable of plate, three lights in it.
    if b.stands(-28, 272, 22):
        h = scaled(hall, 1.0)
        P = lambda q, y: np.array([q[0], y, q[1]])
        r0, r1 = (h[0] + h[3]) / 2, (h[1] + h[2]) / 2
        for a, c, e, f in ((h[3], h[2], r1, r0), (h[1], h[0], r0, r1)):
            out = P((a + c) / 2 - (r0 + r1) / 2, 30.0)
            b.wall(P(a, 268), P(c, 268), P(e, 308), P(f, 308), "plating", out, panes=dict(cols=3, rows=1, w=0.34, h=0.62, lo=0.1, hi=0.9, kind=1, lit=0.7, deep=1.0))
        b.face("masonry", [P(h[0], 268), P(h[3], 268), P(r0, 308)], out=P(r0 - r1, 0))
        b.face("masonry", [P(h[2], 268), P(h[1], 268), P(r1, 308)], out=P(r1 - r0, 0))
    # A balcony across its front, half shot away.
    for k in range(6):
        if k in (2, 3):
            continue
        t = (k + 0.5) / 6
        q = hall[3] * (1 - t) + hall[2] * t
        n = K.F.unit(np.array([hall[3][1] - hall[2][1], hall[2][0] - hall[3][0]]))
        b.beam((q[0], 168, q[1]), (q[0] + n[0] * 8, 168, q[1] + n[1] * 8), 9.5, 3, mat="plating")
        b.beam((q[0], 156, q[1]), (q[0] + n[0] * 7, 167, q[1] + n[1] * 7), 2.4, 2.4, mat="metal")
    # The tower: twelve sides, ribs up it, courses of plate.
    tx, tz = 22, -6
    prof = [(44, -5, 24), (42, 24, 96), (41, 102, 190), (39, 196, 288)]
    for k, (r, y0, y1) in enumerate(prof):
        b.vol(ngon(12, r, tx, tz, 15, rz=r * 0.98), y0, ngon(12, r - 1.5, tx, tz, 15, rz=(r - 1.5) * 0.98), y1, mat="concrete", edge=1.5, smooth=False, panes=None if k == 0 else {i: dict(cols=1, rows=3, w=0.22, h=0.7, kind=0, lit=0.35) for i in (0, 1, 3, 4, 10, 11)})
        if k:
            b.vol(ngon(12, r + 1.5, tx, tz, 15), y0 - 6, None, y0, mat="plating", edge=1)
    for k in range(6):
        t = np.radians(60 * k + 30)
        b.beam((tx + np.cos(t) * 43, -4, tz + np.sin(t) * 43), (tx + np.cos(t) * 38, 284, tz + np.sin(t) * 38), 7, 8, mat="concrete", up=(np.cos(t), 0, np.sin(t)))
    # Its crown: cut aslant, falling to the east, its sides open steel where the cladding went.
    hi = ngon(12, 37, tx - 6, tz - 6, 15)
    b.vol(ngon(12, 39, tx, tz, 15), 288, hi, 326, mat="concrete", edge=0, cap=False)
    if b.state == "whole":
        ys = [326 + max(0.0, 64 - (q[0] - (tx - 42)) * 0.95 - (q[1] - tz) * 0.25) for q in hi]
        P = lambda q, y: np.array([q[0], y, q[1]])
        mid = hi.mean(axis=0)
        for i in range(12):
            j = (i + 1) % 12
            o = P((hi[i] + hi[j]) / 2 - mid, 0)
            b.face("concrete", [P(hi[i], 326), P(hi[j], 326), P(hi[j], ys[j]), P(hi[i], ys[i])], out=o)
            m = P(mid, 326 + 30)
            b.face("plating", [P(hi[i], ys[i]), P(hi[j], ys[j]), m], out=UP)
        for k in range(5):
            q = hi[6] * (1 - k / 4) + hi[9] * (k / 4)
            b.bar((q[0], 380, q[1]), (q[0] + 2, 404 - 6 * abs(k - 1), q[1]), 0.9)
    b.vol(moved(turned(rect(-15, 15, -9, 9), -20), tx - 22, tz - 16), 326, moved(turned(rect(-10, 10, -5, 5), -20), tx - 24, tz - 18), 408, mat="concrete", edge=2)
    b.mast(tx - 26, tz - 18, 406, 420, 1.2)


def b06(b):
    """The Powerhouse: two round bastions of cooling towers and the turbine hall between them."""
    n = (18, 12, 7)[b.lod]
    for s in (-1, 1):
        # A bastion: half a drum come to a prow at its front, on a battered foot.
        a = np.radians(np.linspace(-172, 40, n))
        prow = [(np.cos(t) * 47, np.sin(t) * 42) for t in a] + [(16, 44), (-18, 46)]
        prow = np.array([(s * (-x if s < 0 else x) * 1.0, z) for x, z in prow])
        prow = prow if s > 0 else prow
        p = moved(np.array([(x if s > 0 else x, z) for x, z in prow]), s * 53, 0)
        hull = convex(p)
        b.vol(scaled(hull, 1.07), -5, scaled(hull, 1.02), 30, mat="masonry", edge=2.5)
        b.vol(hull, 30, scaled(hull, 0.9), 142, mat="concrete", edge=3.0)
        b.vol(scaled(hull, 0.93), 142, scaled(hull, 0.9), 152, mat="masonry", edge=2.0, roof="concrete")
        # Ribs round its flank.
        m = hull.mean(axis=0)
        ring = [q for q in hull if (q[0] - m[0]) * s > -4]
        for q in ring:
            o = K.F.unit(np.append(q - m, 0.0))
            lo, hi = m + (q - m) * 1.015, m + (q - m) * 0.905
            b.beam((lo[0], 30, lo[1]), (hi[0], 146, hi[1]), 4.0, 5.0, mat="masonry", up=(o[0], 0, o[1]))
        # Its cooling towers.
        b.funnel(s * 56, -12, 150, 192, 23, 13, lip=5.5)
        b.funnel(s * 66, -35, 150, 190, 12.5, 6.5, lip=3.2)
        b.funnel(s * 64, 18, 150, 176, 12, 6, lip=3.2)
        b.funnel(s * 30, -9, 148, 176, 10, 5, lip=2.6)
        b.funnel(s * 38, -28, 148, 166, 5.5, 2.4, lip=1.6)
        b.funnel(s * 38, 6, 148, 163, 5.5, 2.4, lip=1.6)
        b.pipe([(s * 30, 158, -9), (s * 20, 160, -16), (s * 8, 156, -18)], 3.0)
    # The hall: its front of plates between piers, the gallery on its roof.
    b.vol(rect(-42, 42, -40, 26), -5, rect(-42, 42, -40, 24), 28, mat="masonry", edge=2)
    b.vol(rect(-40, 40, -38, 20), 28, rect(-38, 38, -38, 15), 132, mat="concrete", edge=2, panes={2: dict(cols=7, rows=5, w=0.66, h=0.56, lo=0.06, hi=0.94, edge=0.06, kind=0, lit=0.42, deep=2.0)})
    for k in range(6):
        x = -33 + 66 * k / 5
        b.beam((x, 28, 21), (x * 0.96, 134, 16), 4.5, 5, mat="masonry", up=(0, 0, 1))
    b.vol(rect(-30, 30, -40, -22), 132, rect(-29, 29, -39, -24), 148, mat="plating", edge=2)
    b.vol(rect(-15, 15, -16, 4), 132, rect(-14, 14, -15, 3), 146, mat="concrete", edge=2)
    b.pipe([(-26, 138, -12), (-6, 138, -12), (-6, 154, -16), (10, 154, -16), (24, 138, -12)], 3.2)
    b.vol(rect(-20, 20, 20, 42), -5, rect(-17, 17, 20, 36), 20, mat="concrete", edge=2)
    b.vol(rect(-9, 9, 34, 54), -5, rect(-8, 8, 34, 49), 27, mat="concrete", edge=2, panes={2: dict(cols=1, rows=1, w=0.5, h=0.72, lo=0, hi=0.9, kind=3, lit=0, deep=3)})
    b.mast(-20, -32, 148, 176, 0.9)
    if b.state == "frame":
        # (Its cooling towers lie where they came down.)
        for at, along, high, r0, r1, lip in (((38, 54, 16), (0.52, 0.52, -0.66), 62, 17, 11, 4.5), ((62, 40, 20), (0.62, 0.34, -0.5), 46, 11.5, 7, 3.2), ((28, 78, -4), (0.42, 0.62, -0.62), 48, 10.5, 6.5, 3.0), ((-58, 66, -18), (-0.5, 0.4, -0.5), 30, 10, 6, 2.6)):
            b.fallen(at, along, lambda: b.funnel(0, 0, 0, high, r0, r1, lip=lip, throat=0.8))


def convex(p):
    """The convex hull of these places."""
    p = sorted(map(tuple, np.round(np.asarray(p, float), 4)))
    def half(ps):
        h = []
        for q in ps:
            while len(h) > 1 and (h[-1][0] - h[-2][0]) * (q[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (q[0] - h[-2][0]) <= 1e-9:
                h.pop()
            h.append(q)
        return h
    a, c = half(p), half(p[::-1])
    return np.array(a[:-1] + c[:-1])


def b07(b):
    """The Monument: a star of plate about a stepped drum, a stair up to three great tablets of stone."""
    b.lathe(0, 2, [(72, -5), (74, 4), (74, 16), (67, 22), (67, 30)], "concrete", sides=(30, 18, 10)[b.lod], cap="concrete")
    b.lathe(0, 2, [(58, 30), (57, 44), (50, 49)], "masonry", sides=(30, 18, 10)[b.lod], cap="concrete")
    for k in range(6):
        t = 60 * k
        c, s = np.cos(np.radians(t)), np.sin(np.radians(t))
        # A point of the star, its heel in the drum; a light in its top.
        tri = turned(np.array([(56, -25), (56, 25), (104, 5), (104, -5)], float), t)
        b.vol(moved(tri, 0, 2), -5, moved(scaled(tri, 0.9, tri[:2].mean(axis=0)), 0, 2), 21, mat="plating", edge=3)
        if b.stands(c * 80, 24, s * 80):
            q = scaled(turned(np.array([(66, -11), (66, 11), (88, 3), (88, -3)], float), t), 1.0)
            b.face("pane", [(x, 21.5, z + 2) for x, z in q], out=UP, emit=0.55 if b.state == "whole" else 0.0, gloss=0.5, uv=[(0.01, 0.74), (0.24, 0.74), (0.24, 0.51), (0.01, 0.51)], shade=0.8)
        # A wedge on the drum between the points.
        w = turned(np.array([(30, -11), (30, 11), (62, 15), (62, -15)], float), t + 30)
        b.vol(moved(w, 0, 2), 30, moved(scaled(w, 0.62, w[:2].mean(axis=0)), 0, 2), 86, mat="plating", edge=3)
    # The pedestal and the stair.
    b.vol(ngon(10, 39, 0, 0, 18), 44, ngon(10, 30, 0, -4, 18), 150, mat="concrete", edge=2, panes={i: dict(cols=2, rows=4, w=0.4, h=0.5, lo=0.1, hi=0.95, kind=0, lit=0.4) for i in (5, 6, 7, 8, 9)})
    b.ring(0, 120, 0, 40, 5, mat="concrete", tilt=(-6, 8), a0=20, a1=200, flat=1.3)
    steps = (12, 7, 3)[b.lod]
    for k in range(steps):
        y0 = 96 + 150 * k / steps
        z = 42 - 44 * k / steps
        b.vol(rect(-9, 9, z - 44 / steps - 1, z), y0 - 10, None, y0 + 150 / steps, mat="masonry", edge=0.6)
    for s in (-1, 1):
        b.beam((s * 12, 92, 42), (s * 11, 262, -2), 6, 15, mat="concrete")
    # Plates slid down off it, lying on the drum.
    b.beam((-46, 92, 26), (-10, 64, 44), 44, 5, mat="masonry", up=(0.3, 1, 0.5))
    # The trunk and the tablets.
    b.vol(rect(-20, 20, -34, 4), 150, rect(-17, 17, -30, 0), 262, mat="masonry", edge=2, panes={0: dict(cols=3, rows=4, w=0.4, h=0.5, kind=0, lit=0.4)})
    b.beam((-16, 236, -14), (-48, 272, -10), 16, 20, mat="concrete", w2=22, h2=24)
    b.beam((16, 236, -14), (50, 272, -12), 16, 20, mat="concrete", w2=22, h2=24)
    slab = lambda x, z, w, d: moved(rect(-w / 2, w / 2, -d / 2, d / 2), x, z)

    def tablet(x, z, w, d, y0, y1, lean, seed):
        """A great block of stone, rough-hewn: three courses, none quite upon the one under it, its corners broken off."""
        plan = np.array([(-0.5, -0.34), (-0.36, -0.5), (0.4, -0.5), (0.5, -0.3), (0.5, 0.36), (0.3, 0.5), (-0.42, 0.5), (-0.5, 0.3)])
        was = None
        for k in range(4):
            jog = np.array([[1 + 0.11 * (K.h01(seed, k, i, 1) - 0.5), 1 + 0.16 * (K.h01(seed, k, i, 2) - 0.5)] for i in range(8)])
            narrow = (0.86, 1.0, 0.97, 0.8)[k]
            now = moved(plan * jog * (w * narrow, d * narrow), x + lean[0] * k / 3, z + lean[1] * k / 3)
            if was is not None:
                b.vol(was, y0 + (y1 - y0) * (0.0, 0.3, 0.68)[k - 1], now, y0 + (y1 - y0) * (0.3, 0.68, 1.0)[k - 1], mat="masonry", edge=5.0 if k == 3 else 0.0, cap=k == 3)
            was = now
        b.face("masonry", [(q[0], y0, q[1]) for q in moved(plan * (w * 0.86, d * 0.86), x, z)], out=-UP, shade=0.5) if b.stands(x, y0, z) else None

    tablet(-62, -6, 64, 38, 246, 352, (3, -3), 3)
    tablet(62, -10, 66, 42, 256, 378, (-2, -6), 7)
    tablet(-8, -26, 42, 34, 262, 448, (-5, -5), 11)
    b.vol(slab(15, 4, 19, 17), 262, slab(14, 1, 15, 14), 350, mat="concrete", edge=3, panes={2: dict(cols=1, rows=4, w=0.45, h=0.5, lo=0.3, kind=1, lit=0.9)})
    for k in range(5):
        if b.stands(-80, 300 + 11 * k, -8):
            b.bar((-84, 284 + 11 * k, -6 - 3 * k), (-97 - 4 * (k % 2), 287 + 13 * k, -8), 1.0, sides=3)
        if b.stands(84, 310 + 12 * k, -12):
            b.bar((86, 300 + 12 * k, -12), (100 + 3 * (k % 3), 303 + 12 * k, -14 + 2 * k), 1.0, sides=3)


def b08(b):
    """The Depot: a low hall of six sides under a dented dome of ochre plate, a well beside it."""
    b.vol(ngon(6, 45, 1, 0, 0, rz=38), -4, ngon(6, 43, 1, 0, 0, rz=36), 9, mat="concrete", edge=1.5)
    b.vol(ngon(6, 41, 1, 0, 0, rz=34), 9, ngon(6, 28, 1, -2, 0, rz=23), 44, mat="plating", edge=2, panes={i: dict(cols=3, rows=1, w=0.72, h=0.5, lo=0.25, hi=0.85, edge=0.12, kind=1, lit=0.55, deep=1.2) for i in range(6)})
    for k in range(6):
        t = np.radians(60 * k)
        b.beam((1 + np.cos(t) * 46, -3, np.sin(t) * 39), (1 + np.cos(t) * 27, 50, -2 + np.sin(t) * 22), 8, 9, mat="concrete", w2=6, h2=6)
    b.vol(ngon(6, 29, 1, -2, 0, rz=24), 44, None, 50, mat="concrete", edge=1)
    # The dome, folded where the blast came down on it.
    n = (12, 8, 6)[b.lod]
    rings = [(27, 50), (26, 58), (20, 66), (11, 71), (0.5, 72)]
    dent = lambda a, r, y: y - (9.0 * K.noise(np.cos(a) * r, np.sin(a) * r, 11.0, 5) ** 2 + 5.0 * max(0.0, K.noise(np.cos(a) * r, np.sin(a) * r, 15.0, 8))) * (r < 26.5)
    if b.stands(1, 58, -2):
        for (r0, y0), (r1, y1) in zip(rings[:-1], rings[1:]):
            for i in range(n):
                a0, a1 = 2 * np.pi * i / n, 2 * np.pi * (i + 1) / n
                P = lambda a, r, y: (1 + np.cos(a) * r, dent(a, r, y), -2 + np.sin(a) * r * 0.84)
                q = [P(a0, r0, y0), P(a1, r0, y0), P(a1, r1, y1), P(a0, r1, y1)]
                for tri in ((0, 1, 2), (0, 2, 3)):
                    b.face("plating", [q[k] for k in tri], out=UP)
    b.vol(ngon(6, 8, -37, 21, 30), -4, ngon(6, 7, -37, 21, 30), 28, mat="concrete", edge=1.5)
    b.funnel(-37, 21, 24, 33, 7, 4.6, lip=1.4)
    b.pipe([(-30, 20, 17), (-22, 20, 12)], 1.8)
    b.mast(-4, -6, 66, 104, 0.9)
    b.mast(2, -7, 66, 110, 0.8, lean=(4, 0))
    b.mast(33, -7, 18, 60, 0.9, lean=(13, -3))


def b09(b):
    """The Exchange Bank: a stepped pyramid of plate, its slopes glazed."""
    b.vol(rect(-38, 38, -38, 38), -4, rect(-37, 37, -37, 37), 8, mat="concrete", edge=1.5)
    glass = dict(cols=7, rows=2, w=0.86, h=0.78, lo=0.16, hi=0.86, edge=0.1, kind=1, lit=0.5, deep=0.8)
    b.vol(rect(-36, 36, -36, 36), 8, rect(-25, 25, -25, 25), 30, mat="plating", edge=1.5, panes={None: glass})
    b.vol(rect(-23, 23, -23, 23), 30, rect(-22, 22, -22, 22), 38, mat="concrete", edge=1)
    b.vol(rect(-21, 21, -21, 21), 38, rect(-14, 14, -14, 14), 54, mat="plating", edge=1.5, panes={None: dict(glass, cols=5, rows=1)})
    b.vol(rect(-14, 14, -14, 14), 54, None, 58, mat="concrete", edge=1, roof="plating")
    for x in (-7, 7):
        for z in (-7, 7):
            b.spike(x, z, 58, 70, 6.5, d=3, lean=(0, -2), mat="metal", tip=0.25, turn=0)
    b.mast(-10, -10, 58, 84, 1.0)
    b.vol(rect(-10, 10, 34, 42), -4, rect(-9, 9, 34, 41), 13, mat="concrete", edge=1, panes={2: dict(cols=1, rows=1, w=0.5, h=0.8, lo=0, hi=0.9, kind=3, lit=0, deep=2)})


def b10(b):
    """The Terminus: a long hall, its roof torn open at the south, five bays down its eastern side."""
    oct_ = np.array([(-14, -86), (16, -86), (30, -66), (30, 66), (14, 86), (-16, 86), (-26, 72), (-26, -66)], float)
    b.vol(scaled(oct_, 1.03), -4, scaled(oct_, 1.01), 9, mat="concrete", edge=1.5)
    b.vol(oct_, 9, scaled(oct_, 0.985), 40, mat="masonry", edge=0.5, panes={i: dict(cols=c, rows=1, w=0.62, h=0.55, lo=0.25, hi=0.85, kind=0, lit=0.5) for i, c in ((1, 2), (3, 2), (4, 2), (5, 2), (7, 9))})
    # The roof: ochre plate, four skylights on a raised spine.
    b.vol(scaled(oct_, 0.99), 40, np.array([(-9, -78), (11, -78), (17, -62), (17, 62), (9, 78), (-10, 78), (-14, 66), (-14, -62)], float), 54, mat="plating", edge=1.5)
    for z, torn in ((-58, 0), (-22, 0), (14, 0), (52, 1)):
        p = rect(-10, 13, z - 14, z + 14)
        b.vol(p, 52, scaled(p, 0.72), 62, mat="plating", edge=1, roof="plating")
        if b.stands(1, 63, z):
            if torn:
                for k in range(7):
                    a = b_ = None
                    x0, z0 = -12 + 26 * K.h01(k, 1), z - 14 + 28 * K.h01(k, 2)
                    b.beam((x0, 60, z0), (x0 + 16 * (K.h01(k, 3) - 0.5), 66 + 6 * K.h01(k, 4), z0 + 18 * (K.h01(k, 5) - 0.5)), 13, 1.6, mat="plating", up=(K.h01(k, 6) - 0.5, 1, K.h01(k, 7) - 0.5))
            else:
                b.pane([(-5, 62.4, z + 7), (8, 62.4, z + 7), (8, 62.4, z - 7), (-5, 62.4, z - 7)], UP, 1, 0, emit=0.7)
    # Its bays.
    for z in (-60, -32, -4, 24, 52):
        p = np.array([(26, z - 11), (44, z - 7), (49, z), (44, z + 7), (26, z + 11)], float)
        b.vol(p, -4, moved(scaled(p, 0.94), -1, 0), 30, mat="concrete", edge=1.5, panes={0: dict(cols=1, rows=1, w=0.6, h=0.5, lo=0.3, hi=0.9, kind=0, lit=0.6), 3: dict(cols=1, rows=1, w=0.6, h=0.5, lo=0.3, hi=0.9, kind=0, lit=0.6)})
        if b.stands(36, 32, z):
            b.pane([(30, 30.5, z + 6), (42, 30.5, z + 4), (42, 30.5, z - 4), (30, 30.5, z - 6)], UP, 1, 1, emit=0.8 if b.state == "whole" else 0)
    b.pipe([(21, 48, -72), (21, 52, -66), (21, 52, 46), (21, 42, 52)], 2.6)
    for z in (-50, -14, 22):
        b.bar((21, 40, z), (21, 51, z), 1.6)
    # The annexe along its western side and the signal tower.
    w = np.array([(-26, -44), (-26, 52), (-44, 34), (-53, 14), (-53, -26)], float)
    b.vol(w, -4, scaled(w, 0.97), 22, mat="masonry", edge=1, panes={2: dict(cols=3, rows=1, w=0.5, h=0.5, lo=0.3, kind=0, lit=0.5), 3: dict(cols=4, rows=1, w=0.5, h=0.5, lo=0.3, kind=0, lit=0.5)})
    b.vol(scaled(w, 0.95), 22, scaled(w, 0.6), 32, mat="plating", edge=1)
    b.vol(ngon(6, 11, -38, -62, 0), -4, ngon(6, 9, -38, -62, 0), 46, mat="concrete", edge=1.5, panes={None: dict(cols=1, rows=2, w=0.44, h=0.4, lo=0.4, hi=0.95, kind=1, lit=0.7)})
    b.funnel(-38, -62, 44, 56, 9, 5, lip=2)
    b.beam((-30, 34, -60), (-20, 34, -58), 5, 5, mat="metal")
    b.mast(2, -72, 54, 126, 1.1, lean=(12, 6))


def b11(b):
    """The Refinery: a long narrow plant pointed at both ends, great vents in its ochre roof."""
    t = -10.0
    plan = np.array([(0, -64), (17, -46), (17, 44), (0, 64), (-17, 46), (-17, -46)], float)
    p = turned(plan, t)
    T = lambda x, z: turned(np.array([(x, z)], float), t)[0]
    b.vol(scaled(p, 1.06), -5, scaled(p, 1.03), 18, mat="concrete", edge=2)
    b.vol(p, 18, scaled(p, 0.99), 96, mat="masonry", edge=0.5, panes={1: dict(cols=9, rows=4, w=0.36, h=0.56, lo=0.1, hi=0.95, kind=0, lit=0.4), 4: dict(cols=9, rows=4, w=0.36, h=0.56, lo=0.1, hi=0.95, kind=0, lit=0.4), 2: dict(cols=2, rows=4, w=0.36, h=0.56, lo=0.1, hi=0.95, kind=0, lit=0.4), 3: dict(cols=2, rows=4, w=0.36, h=0.56, lo=0.1, hi=0.95, kind=0, lit=0.4)})
    b.vol(scaled(p, 1.05), 96, None, 102, mat="concrete", edge=1.2)
    b.vol(scaled(p, 0.98), 102, scaled(p, 0.9), 108, mat="plating", edge=1)
    for z, r in ((-36, 13), (26, 13)):
        q = T(0, z)
        b.funnel(q[0], q[1], 107, 124, r, r * 0.42, lip=2.2)
    for x, z in ((-7, -12), (7, -12), (-7, 4), (7, 4)):
        q = T(x, z)
        b.funnel(q[0], q[1], 107, 116, 5.4, 2.2, lip=1.3)
    q = T(0, -4)
    b.vol(moved(turned(rect(-9, 9, -4, 4), t), *q), 107, None, 116, mat="metal", edge=1)
    # Gantries down its sides, the gas main along the west.
    for z in (-44, -22, 0, 22):
        for s in ((1,) if z > -30 else (1, -1)):
            a, c = T(s * 16, z), T(s * 32, z - 4)
            b.beam((a[0], 74, a[1]), (c[0], 84, c[1]), 8, 7, mat="concrete")
            b.beam((a[0], 48, a[1]), (c[0], 80, c[1]), 3, 3, mat="metal")
            b.mast(c[0], c[1], 84, 104, 1.2)
    a, c = T(-25, -6), T(-25, 52)
    for k in range(3):
        m = T(-25, 2 + 22 * k)
        b.vol(moved(rect(-4, 4, -2, 2), *m), -4, None, 62, mat="metal", edge=0)
    b.pipe([(a[0], 66, a[1]), (c[0], 66, c[1])], 6.5, mat="concrete", sides=(12, 8, 5)[b.lod])
    for e in (a, c):
        b.lathe(e[0], e[1], [(6.6, 58), (6.6, 74)], "concrete", sides=(12, 8, 5)[b.lod], cap="concrete")
    w = moved(turned(rect(-9, 9, -18, 18), t), *T(-26, -28))
    b.vol(w, -4, None, 58, mat="masonry", edge=1.5, panes={None: dict(cols=2, rows=2, w=0.5, h=0.5, lo=0.2, kind=0, lit=0.5)})


def b12(b):
    """The Beacon: a shaft on six splayed feet, a six-sided lantern room, a broken stair to what was above it."""
    for k in range(6):
        t = 60 * k + 30
        c, s = np.cos(np.radians(t)), np.sin(np.radians(t))
        b.beam((c * 36, -5, s * 33), (c * 13, 52, s * 13), 21, 7, mat="concrete", w2=12, h2=9)
        b.vol(moved(turned(rect(-5, 5, -11, 11), t), c * 35, s * 32), -5, None, 5, mat="masonry", edge=1)
    b.vol(ngon(6, 19, turn=0), -4, ngon(6, 15, turn=0), 78, mat="concrete", edge=1.5)
    for k in range(3):
        b.vol(moved(rect(-7, 7, -5, 5), (-9, 3, 13)[k], 17 - 3 * abs(k - 1)), 46, None, (70, 78, 66)[k], mat="masonry", edge=2)
    b.vol(ngon(6, 18, turn=0), 78, None, 84, mat="plating", edge=1)
    b.vol(ngon(6, 15, turn=0), 84, ngon(6, 15, turn=0), 110, mat="masonry", edge=1, panes={None: dict(cols=1, rows=2, w=0.36, h=0.6, kind=0, lit=0.6)})
    b.vol(ngon(6, 18, turn=0), 110, None, 116, mat="plating", edge=1)
    b.vol(ngon(6, 14, turn=0), 116, ngon(6, 18, turn=0), 146, mat="masonry", edge=1)
    # The lantern room, glazed; its cabins.
    b.vol(ngon(6, 24, turn=0), 146, ngon(6, 29, turn=0), 156, mat="concrete", edge=1)
    b.vol(ngon(6, 29, turn=0), 156, ngon(6, 29, turn=0), 168, mat="concrete", edge=1)
    b.vol(ngon(6, 27, turn=0), 168, ngon(6, 26, turn=0), 186, mat="plating", edge=1, panes={None: dict(cols=3, rows=1, w=0.8, h=0.74, edge=0.06, kind=1, lit=0.85, deep=1.0)})
    b.vol(ngon(6, 29, turn=0), 186, ngon(6, 21, turn=0), 200, mat="concrete", edge=2, cap=False)
    if b.stands(0, 199, 0):
        g = ngon(6, 21, turn=0)
        for i in range(6):
            j = (i + 1) % 6
            if i == 4 and b.state == "whole":
                continue
            b.face("pane", [(g[i][0], 199, g[i][1]), (g[j][0], 199, g[j][1]), (0, 207, 0)], out=UP, emit=0.8 if b.state == "whole" else 0.0, gloss=0.55, uv=[(0.01, 0.49), (0.24, 0.49), (0.12, 0.26)])
            b.bar((g[i][0], 199.5, g[i][1]), (0, 207.5, 0), 0.9, mat="concrete")
    for k in (0, 2, 3, 5):
        t = np.radians(60 * k + 30)
        b.vol(moved(turned(rect(-5, 7, -8, 8), 60 * k + 30), np.cos(t) * 29, np.sin(t) * 29), 152, None, 166, mat="concrete", edge=1.5)
    # What is left of its mast: a ladder of plate, bent.
    pts = [(8, 200, -18), (11, 226, -20), (16, 248, -21), (24, 268, -20)]
    for a, c in zip(pts[:-1], pts[1:]):
        b.beam(a, c, 8, 4, mat="plating", w2=7)


def b13(b):
    """The Fountain: four legs of plate about a round pedestal, and the broken bowl it held."""
    for k in range(4):
        t = 90 * k + 45
        c, s = np.cos(np.radians(t)), np.sin(np.radians(t))
        b.beam((c * 41, -4, s * 41), (c * 15, 40, s * 15), 10, 9, mat="plating", w2=7)
        b.vol(moved(turned(rect(-6, 6, -6, 6), t), c * 40, s * 40), -5, None, 4, mat="concrete", edge=1)
    b.vol(ngon(8, 31, turn=22.5), -4, ngon(8, 27, turn=22.5), 18, mat="concrete", edge=2)
    b.lathe(0, 0, [(26, 18), (24, 30), (18, 34)], "masonry")
    b.lathe(0, 0, [(17, 34), (16, 62), (21, 66), (21, 73), (15, 76), (14, 92), (19, 97), (19.5, 99), (10, 100)], "concrete")
    # The bowl, in pieces: shells standing at all angles about a stump.
    b.vol(ngon(7, 13, 0, 0), 96, ngon(7, 9, -2, -3), 122, mat="masonry", edge=2)
    for k, (a, r, y, w, h, lean) in enumerate(((20, 17, 104, 20, 26, 26), (75, 16, 102, 16, 17, 40), (150, 18, 104, 18, 22, 30), (215, 17, 106, 20, 30, 20), (285, 17, 104, 16, 34, 14), (335, 16, 110, 15, 22, 34))):
        t = np.radians(a)
        o = np.array([np.cos(t), 0, np.sin(t)])
        l = np.radians(lean)
        up = o * np.sin(l) + UP * np.cos(l)
        m = o * r + UP * y
        b.beam(m, m + up * h, w, 4, mat="concrete", w2=w * 0.55, h2=2.5, up=o)
    b.beam((14, 116, -12), (22, 140, -16), 15, 3, mat="concrete", w2=17, up=(1, 0.2, 0.4))
    for k in range(4):
        b.bar((3 * k - 4, 118, -3), (5 * k - 9, 136 + 5 * (k % 2), -5), 0.9)


def b14(b):
    """The Arboretum: a six-sided house of glass up on four legs, six pods about it."""
    for k, (x, z) in enumerate(((-26, 34), (26, 34), (-36, -24), (36, -24))):
        b.vol(moved(rect(-6.5, 6.5, -6.5, 6.5), x, z), -5, None, 7, mat="concrete", edge=1.5)
        b.vol(moved(rect(-4.2, 4.2, -4.2, 4.2), x, z), 7, moved(rect(-3.8, 3.8, -3.8, 3.8), x * 0.98, z * 0.97), 54, mat="concrete", edge=0.6)
        b.vol(moved(rect(-7, 7, -7, 7), x * 0.97, z * 0.95), 54, None, 70, mat="plating", edge=2)
        b.beam((x * 0.97, 66, z * 0.95), (x * 0.72, 94, z * 0.66), 9, 9, mat="concrete", w2=12, h2=10)
    b.vol(ngon(6, 27, 0, -2, 0), 76, ngon(6, 38, 0, -2, 0), 92, mat="concrete", edge=1)
    b.vol(ngon(6, 39, 0, -2, 0), 92, ngon(6, 39, 0, -2, 0), 104, mat="plating", edge=1.5, panes={None: dict(cols=5, rows=1, w=0.7, h=0.5, kind=1, lit=0.8, deep=1)})
    b.vol(ngon(6, 37, 0, -2, 0), 104, ngon(6, 34, 0, -2, 0), 110, mat="concrete", edge=1, cap=b.state != "whole")
    # The glass.
    g = ngon(6, 34, 0, -2, 0)
    top, mid = 132.0, ngon(6, 18, 0, -2, 0)
    if b.stands(0, 112, -2):
        for i in range(6):
            j = (i + 1) % 6
            gone = b.state == "whole" and i == 2
            P = lambda q, y: (q[0], y, q[1])
            if not gone:
                b.pane([P(g[i], 110), P(g[j], 110), P(mid[j], 125), P(mid[i], 125)], (np.array(P(g[i], 0)) + P(g[j], 0)) * (1, 0, 1) + UP * 40, 1, i % 4, emit=0.75 if b.state == "whole" and i != 4 else 0.0)
            b.face("pane", [P(mid[i], 125), P(mid[j], 125), (0, top, -2)], out=UP, emit=0.7 if b.state == "whole" else 0.0, gloss=0.55, uv=[(0.01, 0.49), (0.24, 0.49), (0.12, 0.26)])
            b.beam(P(g[i], 110.5), P(mid[i], 125.8), 2.6, 2.2, mat="concrete")
            b.beam(P(mid[i], 125.8), (0, top + 1, -2), 2.2, 2.0, mat="concrete")
            b.beam(P(mid[i], 125.8), P(mid[j], 125.8), 2.2, 2.0, mat="concrete")
        b.vol(ngon(6, 5, 0, -2, 0), top - 1, None, top + 4, mat="concrete", edge=1)
    for k in range(6):
        t = 60 * k + 30
        c, s = np.cos(np.radians(t)), np.sin(np.radians(t))
        p = moved(turned(ngon(6, 14, turn=0), t), c * 45, s * 40 - 2)
        b.beam((c * 30, 96, s * 27 - 2), (c * 42, 98, s * 38 - 2), 12, 10, mat="metal")
        b.vol(p, 86, scaled(p, 1.06), 92, mat="concrete", edge=0.6)
        b.vol(scaled(p, 1.06), 92, None, 108, mat="plating", edge=2, roof="concrete", panes={i: dict(cols=2, rows=1, w=0.6, h=0.46, kind=0, lit=0.6) for i in range(6)})
        b.vol(scaled(p, 0.74), 108, scaled(p, 0.62), 113, mat="concrete", edge=1)
    for x in (-10, 10):
        b.pipe([(x, 78, -2), (x, 40, 0), (x * 0.7, 0, 2)], 2.0)


def b15(b):
    """The Armillary: rings about a column on a six-sided plinth, their axis standing out of the top."""
    hexa = ngon(6, 24, 0, 0, 30)
    b.vol(hexa, -4, scaled(hexa, 0.96), 20, mat="plating", edge=3, roof="concrete")
    for k in range(6):
        t = np.radians(60 * k + 30)
        b.beam((np.cos(t) * 24.5, -3, np.sin(t) * 24.5), (np.cos(t) * 15, 34, np.sin(t) * 15), 5, 5, mat="concrete")
    b.lathe(0, 0, [(15, 20), (14, 40), (11, 44), (10, 60), (13, 64), (13, 70)], "masonry", cap="concrete")
    b.lathe(0, 0, [(11, 70), (10, 92), (12, 95), (12, 100), (8, 103), (7, 124)], "concrete", cap="concrete")
    b.ring(0, 82, 0, 21, 2.6, mat="concrete", tilt=(0, 6))
    for k in range(3):
        t = np.radians(120 * k + 50)
        b.beam((np.cos(t) * 10, 74, np.sin(t) * 10), (np.cos(t) * 20, 82, np.sin(t) * 20), 3, 3, mat="metal")
    b.ring(0, 124, 0, 20, 2.2, mat="plating", tilt=(74, 0), a0=-100, a1=196)
    b.ring(0, 124, 0, 16.5, 1.8, mat="concrete", tilt=(0, 66))
    b.ring(0, 124, 0, 13, 1.5, mat="metal", tilt=(20, -18))
    b.lathe(0, 0, [(0.5, 117), (5, 120), (6.2, 124), (5, 128), (0.5, 131)], "pane" if b.state == "whole" else "metal", sides=(10, 7, 4)[b.lod])
    b.mast(0, 0, 128, 152, 1.1, lean=(4, -3))
    for k in range(4):
        t = np.radians(90 * k + 20)
        b.vol(moved(rect(-3, 3, -3, 3), np.cos(t) * 13, np.sin(t) * 13), 44, None, 62 - 5 * (k % 2), mat="metal", edge=0.8)


# Each: how it is built, its height and its breadth; how high its walls stand when wrecked (of its height, how that leans
# east and south in a hundred units, how rough it is), and when only its steel does; the plan its rubble lies over; how
# much broader, taller and deeper it stands in its painting than it is written down here; and its colours (sRGB): its
# stone, and the paint of its plates.
CITY = {
    1: (b01, 440, 167, dict(wreck=(0.36, (0.0, -0.05), 0.12), frame=(0.1, (0.0, 0.0), 0.12)), rect(-80, 80, -72, 78), (1.0, 0.9, 0.97), ((116, 117, 108), (112, 97, 76))),
    2: (b02, 200, 151, dict(wreck=(0.62, (0.1, -0.12), 0.26), frame=(0.2, (0.0, -0.05), 0.2)), rect(-68, 68, -72, 80), (0.91, 0.96, 0.96), ((100, 97, 88), (116, 105, 74))),
    3: (b03, 280, 160, dict(wreck=(0.66, (0.06, -0.06), 0.2), frame=(0.26, (0.0, -0.06), 0.2)), rect(-74, 74, -70, 76), (0.87, 0.92, 1.04), ((104, 106, 100), (112, 97, 75))),
    4: (b04, 490, 193, dict(wreck=(0.42, (0.05, -0.04), 0.16), frame=(0.11, (0.0, -0.04), 0.1)), rect(-76, 76, -62, 64), (1.02, 1.0, 0.84), ((98, 101, 92), (114, 91, 70))),
    5: (b05, 420, 148, dict(wreck=(0.56, (-0.12, 0.0), 0.16), frame=(0.16, (0.1, 0.0), 0.12)), rect(-64, 66, -50, 52), (1.05, 0.95, 0.9), ((98, 97, 93), (118, 102, 77))),
    6: (b06, 220, 208, dict(wreck=(0.64, (-0.02, 0.0), 0.34), frame=(0.3, (0.05, 0.0), 0.3)), rect(-96, 96, -44, 48), (1.0, 0.95, 0.96), ((122, 119, 107), (110, 96, 76))),
    7: (b07, 460, 205, dict(wreck=(0.5, (0.02, -0.05), 0.24), frame=(0.13, (0.0, -0.04), 0.1)), rect(-84, 84, -70, 76), (1.0, 0.88, 0.9), ((104, 106, 97), (126, 91, 70))),
    8: (b08, 110, 93, dict(wreck=(0.42, (0.0, 0.0), 0.22), frame=(0.12, (0.0, 0.0), 0.16)), rect(-42, 44, -34, 34), (0.92, 1.0, 0.86), ((106, 107, 101), (122, 110, 82))),
    9: (b09, 108, 76, dict(wreck=(0.34, (0.0, 0.0), 0.26), frame=(0.08, (0.0, 0.0), 0.12)), rect(-36, 36, -36, 36), (1.0, 1.0, 0.98), ((112, 105, 93), (134, 112, 84))),
    10: (b10, 104, 111, dict(wreck=(0.42, (0.1, 0.0), 0.34), frame=(0.16, (0.0, 0.0), 0.2)), rect(-48, 44, -82, 82), (1.07, 1.0, 0.99), ((113, 113, 106), (120, 105, 78))),
    11: (b11, 140, 79, dict(wreck=(0.5, (0.1, -0.24), 0.26), frame=(0.3, (0.0, -0.3), 0.22)), rect(-30, 26, -62, 62), (0.98, 1.15, 0.96), ((108, 107, 99), (126, 113, 84))),
    12: (b12, 268, 72, dict(wreck=(0.46, (0.3, 0.0), 0.1), frame=(0.16, (0.0, 0.0), 0.06)), rect(-32, 34, -32, 32), (0.92, 0.93, 0.96), ((116, 119, 107), (114, 98, 74))),
    13: (b13, 140, 65, dict(wreck=(0.42, (0.0, 0.0), 0.14), frame=(0.16, (0.0, 0.0), 0.12)), rect(-32, 32, -30, 32), (0.9, 0.8, 0.9), ((104, 110, 104), (116, 94, 74))),
    14: (b14, 136, 89, dict(wreck=(0.72, (-0.5, 0.0), 0.3), frame=(0.3, (0.3, 0.3), 0.3)), rect(-38, 38, -34, 40), (0.87, 1.12, 0.84), ((102, 105, 104), (104, 96, 78))),
    15: (b15, 168, 49, dict(wreck=(0.3, (0.0, 0.0), 0.1), frame=(0.14, (0.0, 0.0), 0.1)), rect(-22, 22, -22, 22), (1.0, 1.0, 0.92), ((102, 106, 101), (114, 99, 77))),
}
STATES = ("whole", "wreck", "frame")


def name_of(n, state):
    return f"city_{n:02}" + ("", "b", "c")[STATES.index(state)]


def build(n, state, lod):
    make, height, width, cut, plan, fit, _ = CITY[n]
    b = K.Build(name_of(n, state), 4000 + n * 37, state, lod, float(height), cut, fit)
    make(b)
    if state != "whole":
        area = (plan[:, 0].max() - plan[:, 0].min()) * (plan[:, 1].max() - plan[:, 1].min())
        big = state == "frame"
        b.rubble(plan, min(height * (0.16 if big else 0.09), 40.0 if big else 24.0), (area / 260.0) * (1.3 if big else 0.8), size=(3.0, 7.0 + math.sqrt(area) * 0.06), spill=1.02 if big else 1.06, sticks=(area / 700.0) * (2.0 if big else 0.8))
    return b.model(width)


# ---- The file ---------------------------------------------------------------------------------------------------

# The layers by the files of their pictures, in the order of the game's (`city::LAYERS`).
LAYERS = {"concrete": "concrete", "masonry": "masonry", "plating": "plating", "rock": "rubble", "metal": "steel", "pane": "panes"}
# Steps to a tile of a texture coordinate, and to a unit of a position (half as many where a building is too tall).
TILE, UNIT = 2048, 64


def linear(rgb):
    c = np.array(rgb) / 255.0
    return [round(float(v), 4) for v in np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)]


def packed(part, unit):
    """A part's corners in whole numbers, equal ones made one, in the order its triangles ask for them; its triangles."""
    pos, nrm, uv, col, idx = part.arrays()
    key = np.concatenate([np.round(pos * unit), np.round(nrm * 127), np.round(uv * TILE), np.round(col * 255)], axis=1).astype(np.int64)
    assert np.abs(key[:, :3]).max() < 32768 and np.abs(key[:, 6:8]).max() < 32768, part.layer
    every, place = np.unique(key, axis=0, return_inverse=True)
    idx = place.reshape(-1)[idx]
    idx = idx[(idx[:, 0] != idx[:, 1]) & (idx[:, 1] != idx[:, 2]) & (idx[:, 2] != idx[:, 0])]
    used, first = np.unique(idx.reshape(-1), return_index=True)
    order = used[np.argsort(first)]
    new = np.zeros(len(every), np.int64)
    new[order] = np.arange(len(order))
    return every[order], new[idx]


def write_glb(path, models):
    """The models (each a list of its levels of detail) as one GLB in whole numbers (KHR_mesh_quantization), 20 bytes a
    corner: a node's scale gives its positions their units back, its extras' `uv` its texture coordinates."""
    data = bytearray()
    accessors, views, meshes, nodes = [], [], [], []
    names = list(LAYERS)

    def accessor(arr, ctype, kind, stride=None, target=34962, **more):
        while len(data) % 4:
            data.append(0)
        raw = arr.tobytes()
        if stride:
            size = arr.shape[1] * arr.itemsize
            raw = np.pad(np.frombuffer(raw, np.uint8).reshape(len(arr), size), ((0, 0), (0, stride - size))).tobytes()
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(raw), **({"byteStride": stride} if stride else {}), "target": target})
        data.extend(raw)
        accessors.append({"bufferView": len(views) - 1, "componentType": ctype, "count": len(arr), "type": kind, **more})
        return len(accessors) - 1

    corners = triangles = 0
    for levels in models:
        for lod, m in enumerate(levels):
            tall = max(np.abs(np.concatenate(p.pos)).max() for p in m.parts.values())
            unit = UNIT if tall * UNIT < 32767 else UNIT // 2
            prims = []
            for layer in sorted(m.parts, key=names.index):
                v, t = packed(m.parts[layer], unit)
                corners, triangles = corners + len(v), triangles + len(t)
                pos = v[:, :3].astype(np.int16)
                prims.append({
                    "attributes": {
                        "POSITION": accessor(pos, 5122, "VEC3", 8, min=pos.min(axis=0).tolist(), max=pos.max(axis=0).tolist()),
                        "NORMAL": accessor(v[:, 3:6].astype(np.int8), 5120, "VEC3", 4, normalized=True),
                        "TEXCOORD_0": accessor(v[:, 6:8].astype(np.int16), 5122, "VEC2", 4),
                        "COLOR_0": accessor(v[:, 8:12].astype(np.uint8), 5121, "VEC4", 4, normalized=True),
                    },
                    "indices": accessor(t.astype(np.uint16 if len(v) < 65536 else np.uint32).reshape(-1), 5123 if len(v) < 65536 else 5125, "SCALAR", target=34963),
                    "material": names.index(layer),
                })
            meshes.append({"name": f"{m.name}.lod{lod}", "primitives": prims})
            nodes.append({"name": f"{m.name}.lod{lod}", "mesh": len(meshes) - 1, "scale": [1 / unit] * 3, "extras": {"uv": 1 / TILE, **(m.meta if lod == 0 else {})}})
    doc = {
        "asset": {"version": "2.0", "generator": "TA Reborn tools/features/city.py"},
        "extensionsUsed": ["KHR_mesh_quantization"],
        "extensionsRequired": ["KHR_mesh_quantization"],
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": LAYERS[n]} for n in names],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(data) + -len(data) % 4}],
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    data += bytes(-len(data) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, 28 + len(js) + len(data)))
        f.write(struct.pack("<II", len(js), 0x4E4F534A) + js)
        f.write(struct.pack("<II", len(data), 0x004E4942) + data)
    return corners, triangles


def every_level(job):
    """One building in one state, at all its levels of detail (and how long it took)."""
    t = time.time()
    levels = [build(*job, lod) for lod in range(3)]
    stone, paint = CITY[job[0]][-1]
    levels[0].meta["built"] = {"stone": linear(stone), "paint": linear(paint)}
    return levels, time.time() - t


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(here, "..", "..", "crates", "ta_render", "features", "city"))
    ap.add_argument("--only", help="numbers of buildings")
    args = ap.parse_args()
    only = [int(v) for v in args.only.split(",")] if args.only else list(CITY)
    models = []
    with ProcessPoolExecutor() as pool:
        for levels, took in pool.map(every_level, [(n, st) for n in only for st in STATES]):
            print(f"{levels[0].name}: " + ", ".join(str(m.triangles()) for m in levels) + f" triangles, {levels[0].meta['height']:.0f} tall ({took:.0f} s)", flush=True)
            models.append(levels)
    os.makedirs(args.out, exist_ok=True)
    path = os.path.join(args.out, "city.glb")
    corners, triangles = write_glb(path, models)
    print(f"{path}: {len(models)} models, {corners} corners, {triangles} triangles, {os.path.getsize(path) / 1e6:.1f} MB")
    if os.path.samefile(path, city_walls.MODEL):
        # (The walls shots meet are those of the models.)
        city_walls.write(path, city_walls.WALLS)


if __name__ == "__main__":
    main()
