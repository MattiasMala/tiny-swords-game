"""House (Buildings/<Color> Buildings/House1-3.png: the same house seen front, 3/4 and side).

blender -b --factory-startup --python assets/Models/Buildings/House/build.py -- --color Blue
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
import tsw  # noqa: E402
from mathutils import Vector  # noqa: E402

kit = tsw.Kit.from_cli(family="core")
HW, HD, H, RISE = 10.0, 14.0, 15.0, 16.0
roof = kit.GableRoof(HW, H, RISE, -HD, HD, overhang=2.5)
rng = random.Random(4)

# walls with the gable triangles
kit.prism("Walls", roof.gable_poly(), -HD, HD, kit.plaster)

# corner posts: bottoms splay outward, each a little different
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        top_z = H - 0.5 * math.tan(roof.th) + 1.5
        p1 = (sx * (HW + 0.6), sy * (HD + 0.6), top_z)
        p0 = (sx * (HW + 0.6 + rng.uniform(0.9, 1.6)), sy * (HD + 0.6 + rng.uniform(0.6, 1.4)), 0)
        kit.log(f"Post_{xn}{yn}", p0, p1, 4.2, 4.2, up=(0, 1, 0), roll=math.radians(rng.uniform(-6, 6)),
                seed=rng.randrange(999))

# horizontal base planks on the long sides and the back
for sx, xn in ((-1, "W"), (1, "E")):
    for k, zc in enumerate((1.2, 3.4)):
        kit.log(f"Plank_{xn}{k}", (sx * (HW + 0.5), -HD + 2.0, zc + rng.uniform(-0.2, 0.2)),
                (sx * (HW + 0.5), HD - 2.0, zc + rng.uniform(-0.2, 0.2)), 1.3, 2.1,
                seed=rng.randrange(999), jitter=0.12, bevel=0.3)
for k, zc in enumerate((1.2, 3.4)):
    kit.log(f"Plank_S{k}", (-HW + 2.0, HD + 0.5, zc + rng.uniform(-0.2, 0.2)),
            (HW - 2.0, HD + 0.5, zc + rng.uniform(-0.2, 0.2)), 1.3, 2.1,
            seed=rng.randrange(999), jitter=0.12, bevel=0.3)

# roof slopes, barge boards crossing over the ridge, ridge beam
kit.roof_tiles(roof, 1, "Roof_E")
kit.roof_tiles(roof, -1, "Roof_W")
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en in ((-(HD + 2.6), "Front"), ((HD + 2.6), "Back")):
        p0 = roof.point(side, -4.0, yb + rng.uniform(-0.3, 0.3), 2.4)
        p1 = roof.point(side, roof.L + 1.2, yb + rng.uniform(-0.4, 0.4), 2.0 + rng.uniform(-0.3, 0.3))
        kit.log(f"Barge_{en}_{sn}", p0, p1, 3.4, 3.4, up=roof.normal(side),
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))
kit.log("RidgeBeam", (0.3, -(HD + 6.5), roof.apex + 3.4), (-0.3, HD + 6.5, roof.apex + 3.0), 4.0, 4.0,
        roll=math.radians(4), seed=77)

# door: arched frame, recessed plank door with iron straps, step
RI, RO, SPRING = 3.6, 6.2, 8.0
kit.arch_ring("DoorFrame", RI, RO, SPRING, -HD - 1.8, -HD)
door_poly = [(x * 1.04, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -HD - 0.7, -HD - 0.1, kit.door,
          uv_fn=lambda co: ((co.x + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)
for k, z in enumerate((2.4, 6.6)):
    kit.box(f"DoorStrap{k}", (-RI, -HD - 1.05, z), (RI, -HD - 0.6, z + 0.8), kit.iron, outline=False)
kit.box("DoorHandle", (1.5, -HD - 1.5, 4.4), (2.4, -HD - 0.6, 5.6), kit.iron, outline=False)
kit.log("DoorStep", (-RO - 0.6, -HD - 2.6, 0.4), (RO + 0.6, -HD - 2.4, 0.45), 2.4, 0.9,
        seed=5, jitter=0.1, bevel=0.25)

# windows on both long sides
for side, sn in ((1, "E"), (-1, "W")):
    xw = side * HW
    for k, (y0, y1) in enumerate(((-5.4, -0.7), (0.7, 5.4))):
        xa, xb = sorted((xw - side * 0.3, xw + side * 0.15))
        kit.box(f"Glass_{sn}{k}", (xa, y0, 8.3), (xb, y1, 11.9), kit.glass, uv_fit=(1, 2), outline=False)
    for k, yc in enumerate((-6.3, 0.0, 6.3)):
        kit.log(f"Mullion_{sn}{k}", (xw + side * 0.4, yc + rng.uniform(-0.2, 0.2), 7.4),
                (xw + side * 0.4, yc + rng.uniform(-0.2, 0.2), 12.6), 1.4, 1.1, up=(side, 0, 0),
                seed=rng.randrange(999), jitter=0.1, bevel=0.25)
    kit.log(f"Lintel_{sn}", (xw + side * 0.6, -7.8, 12.5), (xw + side * 0.6, 7.8, 12.7), 1.3, 1.2,
            seed=rng.randrange(999), jitter=0.1, bevel=0.25)
    kit.log(f"Ledge_{sn}", (xw + side * 1.0, -8.4, 7.1), (xw + side * 1.0, 8.4, 6.9), 2.4, 0.9,
            up=(side * 0.12, 0, 1), seed=rng.randrange(999), jitter=0.1, bevel=0.25)

kit.finalize(__file__, "House", views=("q34", "front"))
