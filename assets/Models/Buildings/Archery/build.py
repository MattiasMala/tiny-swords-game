"""Archery (Buildings/<Color> Buildings/Archery.png: gabled house + open shooting
range with two straw targets and a straw-wood fence around the yard).

blender -b --factory-startup --python assets/Models/Buildings/Archery/build.py -- --color Blue
"""
import math
import os
import random
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
import tsw  # noqa: E402

kit = tsw.Kit.from_cli(family="core")
rng = random.Random(9)

# sprite palette (blue team values)
STRAW0, STRAW1, STRAW2, STRAW3 = (158, 127, 96), (209, 179, 144), (229, 190, 118), (242, 231, 160)
YEL, ORG, RED = (255, 255, 147), (246, 112, 62), (204, 80, 80)

straw = kit.mat_tex("Straw", kit.tex_grain("straw", STRAW2, [STRAW3, STRAW3, STRAW1, STRAW0], seed=15))
straw_end = kit.mat_tex("StrawEnd", kit.tex_rings("strawend", STRAW3, STRAW1, STRAW0))
range_wall = kit.mat_tex("RangeWall", kit.tex_planks(
    "rangewall", tsw.W1, tsw.W0, (70, 48, 46), tsw.OUT, planks=3, size=(24, 32)))


def target_face(name):
    s = 32
    a = np.zeros((s, s, 4), np.uint8)
    a[:, :, 3] = 255
    r2 = random.Random(7)
    for y in range(s):
        for x in range(s):
            r = math.hypot(x - 15.5, y - 15.5)
            if r > 15.9:
                c = STRAW1
            elif r > 11.2:
                c = STRAW2 if r2.random() > 0.3 else STRAW1
            elif r > 9.0:
                c = YEL
            elif r > 6.3:
                c = ORG
            elif r > 3.6:
                c = YEL
            elif r > 1.6:
                c = ORG
            else:
                c = RED
            a[y, x, :3] = kit.c(c)
    return kit.image(name, a)


target_mat = kit.mat_tex("TargetFace", target_face("targetface"))

# ---------------------------------------------------------------- house (right)
XC, HW, HD, H, RISE = 10.0, 9.0, 12.0, 8.0, 15.5
roof = kit.GableRoof(HW, H, RISE, -HD, HD, overhang=2.5, center=(XC, 0))

kit.prism("Walls", [(XC + u, v) for u, v in roof.gable_poly()], -HD, HD, kit.plaster)
kit.roof_tiles(roof, 1, "Roof_E", tile_h=4.8, step=3.4, tile_w=4.8, col_step=4.4)
kit.roof_tiles(roof, -1, "Roof_W", tile_h=5.6, step=4.2, tile_w=6.0, col_step=5.6)

# splayed corner posts
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        top_z = H - 0.5 * math.tan(roof.th) + 1.5
        p1 = (XC + sx * (HW + 0.6), sy * (HD + 0.6), top_z)
        p0 = (XC + sx * (HW + 0.6 + rng.uniform(0.8, 1.4)), sy * (HD + 0.6 + rng.uniform(0.5, 1.2)), 0)
        kit.log(f"Post_{xn}{yn}", p0, p1, 3.8, 3.8, up=(0, 1, 0), bevel=0.0,
                roll=math.radians(rng.uniform(-6, 6)), seed=rng.randrange(999))

# barge boards + ridge beam + scroll disc at the front apex
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en in ((-(HD + 2.4), "Front"), ((HD + 2.4), "Back")):
        p0 = roof.point(side, -3.6, yb + rng.uniform(-0.3, 0.3), 2.2)
        p1 = roof.point(side, roof.L + 1.0, yb + rng.uniform(-0.3, 0.3), 1.9 + rng.uniform(-0.3, 0.3))
        kit.log(f"Barge_{en}_{sn}", p0, p1, 3.0, 3.0, up=roof.normal(side),
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))
kit.log("RidgeBeam", (XC + 0.2, -(HD + 4.2), roof.apex + 2.6), (XC - 0.2, HD + 4.5, roof.apex + 2.2),
        3.4, 3.4, roll=math.radians(3), seed=77)
kit.cyl("RidgeScroll", (XC, -(HD + 5.2), roof.apex + 0.2), (XC, -(HD + 3.4), roof.apex + 0.2),
        2.0, sides=8, seed=3)

# arched door on the front gable
RI, RO, SPRING = 3.4, 5.6, 7.0
kit.arch_ring("DoorFrame", RI, RO, SPRING, -HD - 1.8, -HD, x=XC)
door_poly = [(XC + u * 1.04, z) for u, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -HD - 0.7, -HD - 0.1, kit.door,
          uv_fn=lambda co: ((co.x - XC + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)
kit.log("DoorStep", (XC - RO - 0.5, -HD - 2.5, 0.4), (XC + RO + 0.5, -HD - 2.3, 0.45), 2.2, 0.9,
        seed=5, jitter=0.1, bevel=0.25)

# ---------------------------------------------------------------- range (left)
RX0, RX1, RYC = -24.0, 4.0, 6.0
rroof = kit.GableRoof(3.5, 15.0, 7.5, RX0 - 2.0, RX1, overhang=1.2, axis="x", center=(0, RYC))
kit.roof_tiles(rroof, -1, "RangeRoof_S", tile_h=3.8, step=2.9, tile_w=4.6, col_step=4.2)
kit.roof_tiles(rroof, 1, "RangeRoof_N", tile_h=6.0, step=4.4, tile_w=8.0, col_step=7.4)

# ridge beam, front eave fascia
kit.log("RangeRidge", (RX0 - 4.0, RYC, rroof.apex + 1.0), (RX1 + 1.5, RYC, rroof.apex + 0.6),
        3.2, 3.2, seed=21)
ec = math.cos(rroof.th) * rroof.L
ez = rroof.apex - math.sin(rroof.th) * rroof.L
kit.log("RangeFascia", (RX0 - 2.5, RYC - ec - 0.4, ez + 1.6), (RX1 + 0.5, RYC - ec - 0.4, ez + 1.3),
        2.6, 2.6, seed=31, jitter=0.15, bevel=0.0)
kit.box("RangeWall", (RX0, 7.4, 0), (RX1, 9.0, 13.6), range_wall, tex_px=(24, 32))
kit.prism("RangeEnd", [(RYC + u, v) for u, v in rroof.gable_poly()], RX0, RX0 + 1.4,
          range_wall, axis="x", tex_px=(24, 32))

# framing posts on the wall front
for k, px in enumerate((-22.6, -12.0, -2.0)):
    kit.log(f"RangePost{k}", (px + rng.uniform(-0.2, 0.2), 6.9, 0), (px, 6.9, 13.2), 2.4, 2.4,
            seed=rng.randrange(999), roll=math.radians(rng.uniform(-4, 4)), bevel=0.0)

# straw targets with ring faces and stuck arrows
shaft_mat = kit.mat_flat("Shaft", (70, 48, 46))
fletch_mat = kit.mat_flat("Fletch", (236, 233, 228))
for k, tx in enumerate((-17.2, -7.0)):
    kit.cyl(f"Target{k}", (tx, 7.6, 6.4), (tx, 4.4, 6.4), 4.3, sides=10, mat=straw,
            cap=target_mat, jitter=0.3, seed=40 + k)
    ax = tx + (0.9 if k else -0.9)
    kit.cyl(f"Arrow{k}", (ax, 5.0, 4.4), (ax + 0.9, 1.9, 0.9), 0.3, sides=6, mat=shaft_mat,
            cap=shaft_mat, outline=False)
    kit.box(f"Fletch{k}", (ax + 0.4, 1.6, 0.6), (ax + 1.5, 2.8, 1.9), fletch_mat, bevel=0.3)

# ---------------------------------------------------------------- fence (straw wood)
def fence_post(name, x, y):
    kit.log(name, (x + rng.uniform(-0.3, 0.3), y + rng.uniform(-0.3, 0.3), 0),
            (x, y, 6.2 + rng.uniform(-0.4, 0.4)), 2.2, 2.2, mat=straw, end=straw_end,
            seed=rng.randrange(999), jitter=0.3, roll=math.radians(rng.uniform(-8, 8)))


def fence_rail(name, p0, p1):
    kit.log(name, p0, p1, 1.2, 2.0, mat=straw, end=straw_end, seed=rng.randrange(999),
            jitter=0.15, bevel=0.0)


# left run (going back) and front run with a gate gap
FWX, FSY = -25.0, -13.8
wy = (3.0, -2.5, -8.0, FSY)
for k, fy in enumerate(wy):
    fence_post(f"FenceW{k}", FWX, fy)
for k in range(len(wy) - 1):
    fence_rail(f"RailW{k}", (FWX + rng.uniform(-0.2, 0.2), wy[k] - 0.6, 3.3),
               (FWX, wy[k + 1] + 0.6, 3.1 + rng.uniform(-0.2, 0.2)))
sx = (-20.0, -15.0)
for k, fx in enumerate(sx):
    fence_post(f"FenceS{k}", fx, FSY)
fence_rail("RailS0", (FWX + 0.6, FSY, 3.3), (sx[0] - 0.6, FSY - 0.1, 3.2))
fence_rail("RailS1", (sx[0] + 0.6, FSY - 0.1, 3.2), (sx[1] - 0.6, FSY, 3.0))
gx = (-7.0, -2.0)
for k, fx in enumerate(gx):
    fence_post(f"FenceG{k}", fx, FSY - 0.4)
fence_rail("RailS2", (gx[0] + 0.6, FSY - 0.5, 3.3), (gx[1] - 0.6, FSY - 0.4, 3.1))

kit.finalize(__file__, "Archery", views=("front", "q34"))
