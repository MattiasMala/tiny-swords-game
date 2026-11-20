"""Ranch (Extra/Buildings/Ranch.png): tall barn with orange plank roof, cream gable with
sheep emblem over an arched barn door, fenced pen with hay bales and a feeding trough.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Ranch/build.py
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
rng = random.Random(31)
wood, wend = sh.wood(kit), sh.wood_end(kit)
hay, hend = sh.hay(kit), sh.hay_end(kit)
cream = kit.mat_tex("Cream", kit.tex_speckle(
    "cream", (246, 226, 202), [(248, 212, 166), (236, 211, 182)], density=0.08, seed=2))
roof_mat = kit.mat_tex("ShingleRoof", kit.tex_planks(
    "shingles", (207, 137, 53), (192, 109, 80), (149, 92, 60), (101, 50, 59),
    planks=3, size=(24, 32)))
gate = kit.mat_tex("Gate", kit.tex_planks(
    "gate", (136, 96, 73), (111, 73, 64), (85, 64, 69), (47, 45, 49), planks=4, size=(32, 16)))

HW, HD, H, RISE = 8.0, 7.0, 14.0, 10.5   # tall cream walls, walls ~1.3x rise
roof = kit.GableRoof(HW, H, RISE, -HD, HD, overhang=1.0)

# walls + plank roof with short overhang + ridge
kit.prism("Walls", roof.gable_poly(), -HD, HD, cream)
sh.plank_slope(kit, roof, 1, "RoofE", roof_mat, margin=1.0)
sh.plank_slope(kit, roof, -1, "RoofW", roof_mat, margin=1.0)
kit.log("Ridge", (0, -HD - 2.2, roof.apex + 1.0), (0, HD + 2.0, roof.apex + 1.2),
        2.2, 2.0, mat=wood, end=wend, jitter=0.1, seed=3)
for side in (1, -1):   # barge boards on the front gable
    p0 = roof.point(side, -1.4, -HD - 1.8, 1.0)
    p1 = roof.point(side, roof.L + 0.8, -HD - 1.8, 0.8)
    kit.log(f"Barge{side}", p0, p1, 1.4, 1.6, up=roof.normal(side), mat=wood, end=wend,
            jitter=0.08, seed=4 + side)
kit.box("ApexKnob", (-1.3, -HD - 2.8, roof.apex + 1.2), (1.3, -HD - 0.4, roof.apex + 3.4),
        wood, bevel=0.5)

# corner posts with square caps framing the facade
for sx in (-1, 1):
    kit.log(f"Post{sx}", (sx * (HW + 0.5), -HD - 0.6, 0), (sx * (HW + 0.3), -HD - 0.4, H + 1.2),
            2.2, 2.2, mat=wood, end=wend, jitter=0.1, seed=6 + sx)
    kit.box(f"PostCap{sx}", (sx * (HW + 0.5) - 1.5, -HD - 1.9, H + 1.2),
            (sx * (HW + 0.5) + 1.5, -HD + 0.9, H + 2.8), wood, bevel=0.45)
# beam across the facade at wall-top height
kit.log("GableBeam", (-HW - 1.2, -HD - 0.7, H - 0.5), (HW + 1.2, -HD - 0.7, H - 0.3),
        1.5, 1.7, mat=wood, end=wend, jitter=0.1, seed=9)

# arched barn door: wooden arch frame + recessed dark plank door
RI, RO, SPRING = 4.2, 5.6, 3.4
kit.arch_ring("DoorFrame", RI, RO, SPRING, -HD - 1.4, -HD, mat=wood)
door_poly = [(x * 1.04, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -HD - 0.5, -HD + 0.1, gate,
          uv_fn=lambda co: ((co.x + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)
kit.log("DoorStep", (-RO - 0.5, -HD - 2.0, 0.35), (RO + 0.5, -HD - 1.8, 0.4), 2.2, 0.8,
        mat=wood, end=wend, seed=5, jitter=0.1, bevel=0.25)

# sheep emblem cropped straight from the sprite, centred on the gable
sheep = kit.mat_tex("Sheep", kit.tex_sprite("sheep", "Extra/Buildings/Ranch.png",
                                            (34, 62, 53, 82)))
kit.box("Emblem", (-3.4, -HD - 0.35, H + 1.6), (3.4, -HD + 0.3, H + 8.4), sheep,
        uv_fit=(0, 2), outline=False)

# side window on the +x wall
dark = kit.mat_flat("BarnDark", (47, 45, 49))
kit.box("Window", (HW - 0.3, -2.2, 6.0), (HW + 0.35, 2.2, 10.0), dark, outline=False)
kit.contact_plate("WindowPlate", [(-2.2, 6.0), (2.2, 6.0), (2.2, 10.0), (-2.2, 10.0)],
                  HW + 0.3)
for z0, z1, nm in ((5.6, 6.0, "Sill"), (10.0, 10.4, "Head")):
    kit.log(f"Window{nm}", (HW + 0.5, -2.9, (z0 + z1) / 2), (HW + 0.5, 2.9, (z0 + z1) / 2),
            1.4, 1.1, up=(1, 0, 0), mat=wood, end=wend, jitter=0.05, seed=23)
for sy in (-1, 1):
    kit.log(f"WindowJamb{sy}", (HW + 0.45, sy * 2.5, 5.9), (HW + 0.45, sy * 2.5, 10.1),
            1.1, 1.0, up=(1, 0, 0), mat=wood, end=wend, jitter=0.05, seed=25 + sy)

# ---- fenced pen to the right (+x), open against the house wall
PX0, PX1, PY0, PY1 = HW, 26.0, -9.0, 7.0
posts = [(PX1, PY0), (PX1, PY1), ((PX0 + PX1) / 2 + 1.0, PY0), ((PX0 + PX1) / 2 + 1.0, PY1),
         (PX1, (PY0 + PY1) / 2)]
for i, (px, py) in enumerate(posts):
    kit.log(f"FencePost{i}", (px, py, 0), (px, py, 4.6), 1.7, 1.7, mat=wood, end=wend,
            jitter=0.1, seed=30 + i)
    kit.box(f"FenceCap{i}", (px - 1.15, py - 1.15, 4.6), (px + 1.15, py + 1.15, 5.8),
            wood, bevel=0.4)
rails = [((PX0 + 0.5, PY0), (PX1, PY0)), ((PX0 + 0.5, PY1), (PX1, PY1)),
         ((PX1, PY0), (PX1, PY1))]
for i, ((ax, ay), (bx, by)) in enumerate(rails):
    for k, z in enumerate((1.8, 3.6)):
        kit.log(f"Rail{i}_{k}", (ax, ay, z + rng.uniform(-0.15, 0.15)),
                (bx, by, z + rng.uniform(-0.15, 0.15)), 1.0, 1.3, mat=wood, end=wend,
                jitter=0.08, bevel=0.3, seed=40 + i * 3 + k)

# hay bales in the pen
for i, (bx, by, bz, ry) in enumerate(((14.5, -4.5, 2.2, 8), (19.2, -2.0, 2.2, -14))):
    o = kit.cyl(f"Bale{i}", (bx, by - 2.3, bz), (bx, by + 2.3, bz), 2.3, sides=10,
                mat=hay, cap=hend, jitter=0.1, seed=55 + i)
    o.rotation_euler = (0, 0, math.radians(ry))

# feeding trough hanging on the back fence
TX, TY = 20.5, PY1 - 1.6
kit.box("TroughBox", (TX - 3.6, TY - 1.5, 2.6), (TX + 3.6, TY + 1.5, 4.8), wood, bevel=0.3)
kit.box("TroughHay", (TX - 3.1, TY - 1.0, 4.5), (TX + 3.1, TY + 1.0, 5.3), hay)
for sx in (-1, 1):
    kit.log(f"TroughLeg{sx}", (TX + sx * 2.8, TY, 0), (TX + sx * 2.8, TY, 2.8), 1.1, 1.1,
            mat=wood, end=wend, jitter=0.05, seed=60 + sx)

kit.finalize(__file__, "Ranch", views=("q34", "front"))
