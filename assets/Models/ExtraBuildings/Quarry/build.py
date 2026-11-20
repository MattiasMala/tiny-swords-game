"""Quarry (Extra/Buildings/Quarry.png): stepped rock cliff, wooden crane with hanging
stone block, cut-block pile and a pickaxe.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Quarry/build.py
"""
import math
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _shared as sh  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(11)
rock = sh.light_rock(kit)
rock_top = kit.mat_tex("RockTop", kit.tex_speckle(
    "rocktop", (167, 171, 180), [(184, 193, 195), (184, 193, 195), (140, 150, 149)],
    density=0.14, seed=6))
wood, wend = sh.rwood(kit), sh.rwood_end(kit)
rope = kit.mat_flat("RopeTan", (169, 138, 117))


def rope_cyl(name, p0, p1, r, r1=None):
    o = kit.cyl(name, p0, p1, r, r1=r1, sides=6, mat=rope, cap=rope, outline=False)
    kit.add_outline(o, 0.15)
    return o


# ---- jagged cliff: three tiers of angular hewn blocks, pale tops, steps on the left
tiers = [
    # (x, y, z_bottom, sx, sy, sz, rz)
    (-14.0, -2.0, 0, 7.5, 7.0, 7.4, 8), (-7.0, -5.5, 0, 8.0, 7.0, 6.6, -6),
    (1.0, -4.5, 0, 7.5, 6.5, 7.6, 14), (6.0, -0.5, 0, 7.0, 6.5, 6.2, -10),
    (2.5, 6.0, 0, 8.0, 7.0, 7.2, 4), (-5.0, 8.5, 0, 8.5, 7.0, 7.8, -8),
    (-12.5, 5.0, 0, 7.5, 7.0, 7.0, 12),
    (-10.0, 3.5, 6.2, 7.0, 6.5, 6.8, 6), (-4.0, 2.0, 6.2, 7.5, 6.0, 6.2, -12),
    (-2.0, 7.5, 6.2, 7.0, 6.5, 7.0, 10), (-9.0, 9.0, 6.2, 6.5, 6.0, 6.4, -4),
    (-8.5, 6.5, 12.2, 6.0, 5.5, 6.8, 14), (-4.5, 9.5, 12.2, 5.5, 5.0, 6.0, -10),
    # steps cut on the left
    (-17.5, -3.0, 0, 5.0, 5.0, 3.4, 6), (-15.0, -7.0, 0, 4.5, 4.5, 2.0, -8),
    (-19.5, 1.5, 0, 4.5, 5.0, 5.2, 4),
]
for i, (x, y, zb, sx, sy, sz, rz) in enumerate(tiers):
    sh.faceted_block(kit, f"Cliff{i}", (x, y, zb + sz / 2), (sx, sy, sz), rock,
                     rock_top, rz=rz, seed=i * 9 + 1)
for i in range(4):
    a = math.pi * (0.32 + 0.17 * i)
    x, y = -5 + 17.5 * math.cos(a), 2 - 12.5 * math.sin(a) * 0.9
    kit.blob(f"Boulder{i}", (x, y, 1.6), (2.6 + rng.uniform(-0.5, 0.8), 2.4, 2.2),
             rock, subdiv=1, jitter=0.16, seed=i * 5 + 2)
kit.blob("BoulderR", (18.5, 4.0, 1.8), (4.2, 3.6, 3.2), rock, subdiv=1, jitter=0.15,
         seed=33)

# ---- cut stone blocks at the front + pickaxe
blocks = [(-2.5, -13.0, 0, 14), (1.6, -12.0, 0, -8), (-6.5, -11.5, 0, 20),
          (-0.5, -10.5, 2.8, 4), (4.8, -14.0, 0, -16)]
for i, (x, y, z, rz) in enumerate(blocks):
    s = 3.1 + rng.uniform(-0.3, 0.3)
    kit.box(f"Block{i}", (x - s / 2, y - s / 2, z), (x + s / 2, y + s / 2, z + s * 0.92),
            rock, bevel=0.45, rot=(0, 0, rz))
kit.log("PickHandle", (-2.8, -16.4, 0.7), (3.6, -12.4, 4.2), 0.9, 0.9, mat=wood,
        end=wend, jitter=0.05, bevel=0.2, seed=3)
pick_head = [(-3.6, 0.0), (-2.2, 1.6), (0.0, 2.3), (2.2, 1.6), (3.6, 0.0),
             (2.3, 1.0), (0.0, 1.5), (-2.3, 1.0)]
head = kit.prism("PickHead", pick_head, -0.6, 0.6, kit.mat_flat("Steel", sh.STEEL_HI),
                 axis="y")
head.location = (3.2, -12.6, 3.8)
head.rotation_euler = (math.radians(-12), math.radians(4), math.radians(28))

# ---- crane tower (right side)
CX, CY = 11.5, -1.0
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"CraneLeg{sx}{sy}", (CX + sx * 4.4, CY + sy * 4.0, 0),
                (CX + sx * 1.6, CY + sy * 1.5, 14.2), 1.5, 1.5, mat=wood, end=wend,
                jitter=0.08, seed=sx * 2 + sy + 10)
# X braces on the front and left faces
for (p0, p1, nm) in (
    ((CX - 4.0, CY - 3.6, 1.2), (CX + 2.0, CY - 1.9, 12.0), "BrF0"),
    ((CX + 4.0, CY - 3.6, 1.2), (CX - 2.0, CY - 1.9, 12.0), "BrF1"),
    ((CX - 4.2, CY - 3.4, 1.4), (CX - 1.9, CY + 1.7, 12.0), "BrL0"),
    ((CX - 4.2, CY + 3.4, 1.4), (CX - 1.9, CY - 1.7, 12.0), "BrL1"),
):
    kit.log(nm, p0, p1, 0.95, 0.95, mat=wood, end=wend, jitter=0.05, seed=hash(nm) % 99)
# platform, mast, jib swung toward the front left
kit.cyl("CranePlatform", (CX, CY, 14.0), (CX, CY, 15.2), 4.0, sides=10, mat=wood,
        cap=wend, jitter=0.1, seed=6)
kit.log("Mast", (CX, CY, 14.6), (CX, CY, 18.0), 2.0, 2.0, mat=wood, end=wend, seed=8)
JTX, JTY = CX - 14.5, CY - 10.5    # jib tip swung toward the viewer
kit.log("Jib", (CX + 3.4, CY + 2.0, 17.0), (JTX, JTY, 17.6), 1.6, 1.9,
        mat=wood, end=wend, jitter=0.1, seed=9)
kit.log("JibBrace", (CX - 7.8, CY - 5.6, 16.8), (CX - 1.6, CY - 0.5, 13.2), 1.1, 1.1,
        mat=wood, end=wend, jitter=0.05, seed=12)
rope_cyl("StayRope", (CX + 3.2, CY + 1.9, 17.0), (CX + 2.4, CY + 1.2, 13.6), 0.4)

# ---- hanging stone block on a rope claw
HX, HY = JTX + 1.6, JTY + 1.0
rope_cyl("HangRope", (HX, HY, 17.2), (HX, HY, 11.2), 0.42)
for i, ang in enumerate((0.4, 2.5, 4.4)):
    dx, dy = 1.6 * math.cos(ang), 1.6 * math.sin(ang)
    rope_cyl(f"Claw{i}", (HX, HY, 11.4), (HX + dx, HY + dy, 9.3), 0.45, r1=0.3)
kit.box("HangBlock", (HX - 1.75, HY - 1.65, 6.2), (HX + 1.75, HY + 1.65, 9.5), rock,
        bevel=0.5, rot=(0, 0, 10))

kit.finalize(__file__, "Quarry", views=("q34", "front"))
