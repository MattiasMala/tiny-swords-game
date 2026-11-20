"""Farm (Extra/Buildings/<Color>/Farm.png): tall plastered barn with a big arched blue
double door, golden wheat emblem on the gable, and a fenced hay pen with a water trough.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Farm/build.py -- --color Blue
"""
import math
import os
import random
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, ".."))
import tsw  # noqa: E402
import _common as X  # noqa: E402

kit = tsw.Kit.from_cli(family="extra")
rng = random.Random(31)
wd, en = X.wood(kit), X.endgrain(kit)
plas, grey = X.plaster(kit), X.greystone(kit)

HW, HD, H, RISE = 13.5, 11.0, 19.0, 11.0   # half-width X, half-depth Y, wall top, rise
roof = kit.GableRoof(HW, H, RISE, -HD, HD, overhang=2.8)

kit.prism("Walls", roof.gable_poly(), -HD, HD, plas)
kit.roof_tiles(roof, 1, "Roof_E", tile_mat=X.tile(kit), margin=2.4, tile_h=5.6, step=4.0,
               tile_w=5.8, col_step=5.2)
kit.roof_tiles(roof, -1, "Roof_W", tile_mat=X.tile(kit), margin=2.4, tile_h=5.6, step=4.0,
               tile_w=5.8, col_step=5.2)

# barge boards, ridge beam, apex post with a dowel
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en_ in ((-(HD + 3.0), "F"), ((HD + 3.0), "B")):
        p0 = roof.point(side, -4.0, yb + rng.uniform(-0.3, 0.3), 2.4)
        p1 = roof.point(side, roof.L + 1.2, yb + rng.uniform(-0.4, 0.4), 2.0 + rng.uniform(-0.3, 0.3))
        kit.log(f"Barge_{en_}_{sn}", p0, p1, 3.4, 3.4, up=roof.normal(side), mat=wd, end=en,
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))
kit.log("RidgeBeam", (0.3, -HD - 4.5, roof.apex + 3.0), (-0.3, HD + 4.5, roof.apex + 2.7),
        3.8, 3.8, mat=wd, end=en, roll=math.radians(3), seed=19)
kit.box("ApexBlock", (-1.8, -HD - 3.4, roof.apex - 4.4), (1.8, -HD + 0.4, roof.apex + 1.2),
        wd, bevel=0.4)
kit.cyl("ApexDowel", (0, -HD - 3.3, roof.apex - 1.6), (0, -HD - 4.1, roof.apex - 1.6), 1.0,
        sides=8, mat=wd, cap=en)

# corner posts, splayed at the bottom
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        p1 = (sx * (HW + 0.6), sy * (HD + 0.6), H - 0.8)
        p0 = (sx * (HW + 0.6 + rng.uniform(0.9, 1.5)), sy * (HD + 0.6 + rng.uniform(0.6, 1.2)), 0)
        kit.log(f"Post_{xn}{yn}", p0, p1, 4.0, 4.0, up=(0, 1, 0), mat=wd, end=en,
                roll=math.radians(rng.uniform(-6, 6)), seed=rng.randrange(999))

# dowelled beam across the gable base
kit.log("GableBeam", (-HW - 2.4, -HD - 1.6, H - 0.4), (HW + 2.4, -HD - 1.6, H - 0.7), 3.0, 3.0,
        mat=wd, end=en, seed=23, jitter=0.12, bevel=0.5)
for k, xd in enumerate((-HW + 1.2, HW - 1.2)):
    kit.cyl(f"Dowel{k}", (xd, -HD - 2.2, H - 0.5), (xd, -HD - 3.3, H - 0.5), 0.95, sides=8,
            mat=wd, cap=en)

# wheat emblem on the gable, cropped from the sprite
wheat_img = kit.tex_sprite("wheat", "Extra/Buildings/Blue/Farm.png", (44, 64, 80, 101))
wp = [(-4.7, 19.5), (4.7, 19.5), (4.7, 25.7), (0, 29.3), (-4.7, 25.7)]
kit.prism("Wheat", wp, -HD - 0.85, -HD - 0.35, kit.mat_tex("WheatM", wheat_img),
          uv_fn=lambda co: ((co.x + 4.8) / 9.6, (co.z - 19.2) / 10.4), outline=False)

# big arched barn door: wood ring, blue planks, X-braces, hinges, stone step
kit.arch_ring("DoorRing", 6.2, 8.4, 8.2, -HD - 1.8, -HD, mat=wd)
door_poly = [(x * 1.04, z) for x, z in kit.arch_path(6.2, 8.2)]
kit.prism("DoorPanel", door_poly, -HD - 0.9, -HD - 0.3, kit.door,
          uv_fn=lambda co: ((co.x + 6.5) / 13.0, co.z / 14.6), outline=False)
kit.box("DoorSplit", (-0.45, -HD - 1.1, 0.2), (0.45, -HD - 0.4, 13.0), wd, outline=False)
for sx in (-1, 1):
    kit.log(f"Brace{sx}", (sx * 5.2, -HD - 1.2, 1.8), (sx * 1.0, -HD - 1.2, 12.2), 1.3, 0.8,
            up=(0, -1, 0), mat=wd, end=en, seed=rng.randrange(999), jitter=0.08, bevel=0.3)
    kit.log(f"BraceLow{sx}", (sx * 5.4, -HD - 1.15, 7.2), (sx * 0.8, -HD - 1.15, 7.0), 1.5, 0.9,
            up=(0, -1, 0), mat=wd, end=en, seed=rng.randrange(999), jitter=0.08, bevel=0.3)
    for zz in (3.4, 10.8):
        kit.box(f"Hinge{sx}{zz}", (sx * 6.1 - 0.7, -HD - 1.25, zz), (sx * 6.1 + 0.7, -HD - 0.5, zz + 1.1),
                X.iron(kit), outline=False)
kit.log("DoorStep", (-9.2, -HD - 2.6, 0.35), (9.2, -HD - 2.4, 0.4), 2.4, 0.9, mat=grey, end=grey,
        seed=5, jitter=0.1, bevel=0.25)

# wood framing on the visible side wall + hay-loft vent (sprite's right side = +X)
for k, zc in enumerate((6.0, 12.6)):
    kit.log(f"SideRail{k}", (HW + 0.5, -HD + 1.6, zc + rng.uniform(-0.2, 0.2)),
            (HW + 0.5, HD - 1.6, zc + rng.uniform(-0.2, 0.2)), 1.4, 2.0,
            mat=wd, end=en, seed=rng.randrange(999), jitter=0.1, bevel=0.3)
kit.log("SideStud", (HW + 0.45, 3.2, 0.2), (HW + 0.45, 3.2, 17.2), 2.2, 1.2, up=(1, 0, 0),
        mat=wd, end=en, seed=rng.randrange(999), jitter=0.1, bevel=0.3)
X.slat_vent(kit, "Vent", HW + 0.1, -4.2, 11.0, 15.8, w=6.4, rng=rng, sign=1)

# grey foundation stones
X.footing(kit, "Foot", [
    ((HW - 2.6, -HD - 0.9, -0.2), (HW + 0.9, -HD + 2.2, 1.8)),
    ((-HW - 0.8, -HD - 0.8, -0.2), (-HW + 2.4, -HD + 2.0, 1.5)),
    ((HW - 1.8, HD - 2.6, -0.2), (HW + 0.9, HD + 0.8, 1.6)),
    ((HW - 0.4, -3.0, -0.2), (HW + 0.8, 0.4, 1.2)),
])

# fenced hay pen on the east side
PX0, PX1, PY0, PY1 = HW + 0.3, 31.0, -10.5, 8.0
kit.box("PenGround", (PX0 - 1.0, PY0, 0.02), (PX1, PY1, 0.5),
        kit.mat_flat("PenDirt", X.WOOD_HI))
hay = X.hay(kit)
for k, (hx, hy, r) in enumerate(((26.5, -5.5, 2.8), (21.0, 1.0, 3.4), (27.5, 2.5, 2.2),
                                 (18.5, -6.5, 2.4))):
    kit.blob(f"Hay{k}", (hx, hy, 0.4), (r, r * 0.8, 1.1), hay, subdiv=1, jitter=0.18,
             seed=k * 7 + 1)

post_xy = [(PX1 - 0.7, PY0 + 0.7), (PX1 - 0.7, -1.4), (PX1 - 0.7, PY1 - 0.7),
           (24.5, PY0 + 0.7), (17.5, PY0 + 0.7), (PX0 + 0.4, PY0 + 0.7),
           (24.5, PY1 - 0.7), (17.5, PY1 - 0.7), (PX0 + 0.4, PY1 - 0.7)]
for k, (px, py) in enumerate(post_xy):
    kit.log(f"PenPost{k}", (px + rng.uniform(-0.2, 0.2), py + rng.uniform(-0.2, 0.2), 0),
            (px, py, 5.6 + rng.uniform(-0.4, 0.4)), 1.9, 1.9, mat=wd, end=en, bevel=0,
            roll=math.radians(rng.uniform(-8, 8)), seed=rng.randrange(999))
for k, zc in enumerate((2.2, 4.5)):
    kit.log(f"RailE{k}", (PX1 - 0.7, PY0 + 0.9, zc + rng.uniform(-0.2, 0.2)),
            (PX1 - 0.7, PY1 - 0.9, zc + rng.uniform(-0.2, 0.2)), 1.3, 1.1,
            mat=wd, end=en, seed=rng.randrange(999), jitter=0.1, bevel=0)
    kit.log(f"RailS{k}", (PX0 - 0.3, PY0 + 0.7, zc + rng.uniform(-0.2, 0.2)),
            (PX1 - 0.9, PY0 + 0.7, zc + rng.uniform(-0.2, 0.2)), 1.3, 1.1,
            mat=wd, end=en, seed=rng.randrange(999), jitter=0.1, bevel=0)
    kit.log(f"RailN{k}", (PX0 - 0.3, PY1 - 0.7, zc + rng.uniform(-0.2, 0.2)),
            (PX1 - 0.9, PY1 - 0.7, zc + rng.uniform(-0.2, 0.2)), 1.3, 1.1,
            mat=wd, end=en, seed=rng.randrange(999), jitter=0.1, bevel=0)

# raised water trough in the pen
tr = wd
for k, (lx, ly) in enumerate(((28.6, 2.6), (28.6, 6.0), (24.4, 2.6), (24.4, 6.0))):
    kit.log(f"TroughLeg{k}", (lx, ly, 0), (lx, ly, 2.6), 1.3, 1.3, mat=wd, end=en, bevel=0,
            seed=rng.randrange(999))
kit.box("TroughBox", (23.4, 1.8, 2.4), (29.6, 6.8, 5.6), tr, uv_fit=(0, 2), bevel=0.3)
kit.box("TroughWater", (24.0, 2.4, 5.1), (29.0, 6.2, 5.65), kit.mat_flat("Water", X.TEAM),
        outline=False)
kit.box("TroughGlint", (26.6, 2.8, 5.66), (28.4, 3.6, 5.7), kit.mat_flat("WaterL", X.TEAM_L),
        outline=False)

kit.finalize(__file__, "Farm", views=("q15", "front"), tilt=64)
