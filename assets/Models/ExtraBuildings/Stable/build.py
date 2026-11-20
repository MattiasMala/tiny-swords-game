"""Stable (Extra/Buildings/<Color>/Stable.png): wide timber-framed stable, open stall with
a horse looking over the half gate, doors swung open, horseshoe sign, hay inside and a
strapped hay bale by the corner.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Stable/build.py -- --color Blue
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
rng = random.Random(55)
wd, en = X.wood(kit), X.endgrain(kit)
plas = X.plaster(kit)
redp = X.red_planks(kit)
hay = X.hay(kit)

HW, HD, H, RISE = 16.0, 10.0, 13.0, 12.0   # half-width X, half-depth Y, wall top, rise
OW, OH = 8.0, 11.0                          # stall opening half-width / height
roof = kit.GableRoof(HW, H, RISE, -HD - 1.0, HD + 1.0, overhang=2.6)

# walls: sides + back + front pieces around the stall opening
kit.box("Wall_W", (-HW, -HD, 0), (-HW + 1.4, HD, H - 1), plas, outline=True)
kit.box("Wall_E", (HW - 1.4, -HD, 0), (HW, HD, H - 1), plas, outline=True)
kit.prism("Wall_B", roof.gable_poly(), HD - 1.0, HD, plas)
for sx, nm in ((-1, "FL"), (1, "FR")):
    kit.prism(f"Wall_{nm}", [(sx * HW, 0), (sx * OW, 0), (sx * OW, H), (sx * HW, H)],
              -HD, -HD + 1.0, plas)
kit.prism("Wall_FT", [(-OW - 0.2, OH), (OW + 0.2, OH), (OW + 0.2, H), (-OW - 0.2, H)],
          -HD, -HD + 1.0, plas)
kit.prism("Wall_FG", [(-HW, H), (HW, H), (0, roof.apex)], -HD, -HD + 1.0, plas)

kit.roof_tiles(roof, 1, "Roof_E", tile_mat=X.tile(kit), tile_h=5.6, step=4.0, tile_w=5.8,
               col_step=5.2)
kit.roof_tiles(roof, -1, "Roof_W", tile_mat=X.tile(kit), tile_h=5.6, step=4.0, tile_w=5.8,
               col_step=5.2)

# barge boards, ridge beam, apex block
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en_ in ((-(HD + 3.6), "F"), ((HD + 3.6), "B")):
        p0 = roof.point(side, -4.0, yb + rng.uniform(-0.3, 0.3), 2.4)
        p1 = roof.point(side, roof.L + 1.2, yb + rng.uniform(-0.4, 0.4), 2.0 + rng.uniform(-0.3, 0.3))
        kit.log(f"Barge_{en_}_{sn}", p0, p1, 3.2, 3.2, up=roof.normal(side), mat=wd, end=en,
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))
kit.log("RidgeBeam", (0.3, -HD - 5.4, roof.apex + 3.0), (-0.3, HD + 5.4, roof.apex + 2.7),
        3.8, 3.8, mat=wd, end=en, roll=math.radians(2), seed=19)
kit.box("ApexBlock", (-1.8, -HD - 4.4, roof.apex - 4.6), (1.8, -HD - 0.4, roof.apex + 1.0),
        wd, bevel=0.4)
kit.cyl("ApexDowel", (0, -HD - 4.3, roof.apex - 1.8), (0, -HD - 5.1, roof.apex - 1.8), 1.0,
        sides=8, mat=wd, cap=en)

# corner posts + dowelled beam across the gable base + braces in the gable
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        p1 = (sx * (HW + 0.6), sy * (HD + 0.6), H - 0.8)
        p0 = (sx * (HW + 0.6 + rng.uniform(0.9, 1.5)), sy * (HD + 0.6 + rng.uniform(0.5, 1.1)), 0)
        kit.log(f"Post_{xn}{yn}", p0, p1, 4.2, 4.2, up=(0, 1, 0), mat=wd, end=en,
                roll=math.radians(rng.uniform(-6, 6)), seed=rng.randrange(999))
kit.log("GableBeam", (-HW - 2.6, -HD - 1.8, H - 0.3), (HW + 2.6, -HD - 1.8, H - 0.6), 3.2, 3.2,
        mat=wd, end=en, seed=23, jitter=0.12, bevel=0.5)
for k, xd in enumerate((-HW + 1.6, HW - 1.6)):
    kit.cyl(f"Dowel{k}", (xd, -HD - 2.4, H - 0.45), (xd, -HD - 3.6, H - 0.45), 0.95, sides=8,
            mat=wd, cap=en)
for sx in (-1, 1):
    kit.log(f"GableBrace{sx}", (sx * 10.6, -HD - 1.4, H + 0.4), (sx * 3.0, -HD - 1.4, roof.apex - 2.8),
            1.8, 1.2, up=(0, -1, 0), mat=wd, end=en, seed=rng.randrange(999), jitter=0.1)
# big lintel over the stall opening + posts at its sides
kit.log("Lintel", (-OW - 1.6, -HD - 1.3, OH + 0.8), (OW + 1.6, -HD - 1.3, OH + 0.6), 2.6, 2.4,
        mat=wd, end=en, seed=31, jitter=0.1, bevel=0.4)
for sx in (-1, 1):
    kit.log(f"JambPost{sx}", (sx * (OW + 0.6), -HD - 1.0, 0), (sx * (OW + 0.6), -HD - 1.0, OH + 0.8),
            2.4, 2.0, mat=wd, end=en, seed=rng.randrange(999), jitter=0.1)

# horseshoe sign on the gable, cropped from the sprite (stays silver for all teams)
shoe_img = kit.tex_sprite("shoe", "Extra/Buildings/Blue/Stable.png", (65, 53, 96, 87))
pp = [(-4.4, 13.4), (4.4, 13.4), (4.4, 19.6), (0, 22.6), (-4.4, 19.6)]
kit.prism("Shoe", pp, -HD - 2.3, -HD - 1.8, kit.mat_tex("ShoeM", shoe_img),
          uv_fn=lambda co: ((co.x + 4.55) / 9.1, (co.z - 13.1) / 10.0), outline=False)

# dark stall interior, hay and the horse
kit.box("Interior", (-10.5, -6.0, 0), (12.0, 4.0, OH + 0.4),
        kit.mat_flat("StallDark", (52, 40, 44)), outline=False)
kit.blob("HayIn", (-4.0, -7.4, 2.0), (4.6, 2.6, 3.4), hay, subdiv=1, jitter=0.15, seed=3)
kit.blob("HayIn2", (5.2, -7.8, 1.2), (3.0, 2.0, 2.4), hay, subdiv=1, jitter=0.2, seed=8)
for sx in (-1, 1):
    kit.blob(f"HaySide{sx}", (sx * 5.6, -9.0, 3.9), (2.3, 1.5, 2.1), hay, subdiv=1,
             jitter=0.18, seed=12 + sx)

horse = kit.group("Horse", location=(0.3, -5.6, 3.2))
horse.scale = (1.12, 1.12, 1.12)
horse.rotation_euler = (math.radians(25), 0, 0)
BODY = kit.mat_flat("HorseB", X.RWOOD)
MANE = kit.mat_flat("HorseMane", (235, 200, 135))
kit.box("Neck", (-2.1, -1.0, 3.8), (2.1, 2.2, 9.2), BODY, parent=horse, bevel=0.5, rot=(10, 0, 0))
kit.box("Head", (-2.4, -5.0, 6.4), (2.4, -0.6, 11.0), BODY, parent=horse, bevel=0.5, rot=(8, 0, 0))
kit.box("Muzzle", (-1.5, -6.8, 6.1), (1.5, -4.4, 8.2), kit.mat_flat("HorseMz", (235, 200, 135)),
        parent=horse, bevel=0.5, rot=(8, 0, 0))
kit.box("Blaze", (-0.55, -5.45, 8.1), (0.55, -4.75, 10.7), kit.mat_flat("HorseW", (255, 250, 186)),
        parent=horse, outline=False, rot=(8, 0, 0))
kit.box("Mane", (-0.75, -0.6, 8.4), (0.75, 2.6, 10.4), MANE, parent=horse, bevel=0.4, rot=(10, 0, 0))
kit.box("Forelock", (-0.8, -3.6, 9.8), (0.8, -1.2, 11.2), MANE, parent=horse, bevel=0.4)
for sx in (-1, 1):
    kit.box(f"Ear{sx}", (sx * 1.4 - 0.55, -1.8, 10.6), (sx * 1.4 + 0.55, -0.6, 12.0), BODY,
            parent=horse, bevel=0.3)
    kit.box(f"Eye{sx}", (sx * 1.3 - 0.45, -5.4, 7.8), (sx * 1.3 + 0.45, -4.8, 8.9),
            kit.mat_flat("HorseE", (22, 28, 46)), parent=horse, outline=False)

# half gate across the opening
gx = OW - 0.9
kit.log("GateBot", (-gx, -HD - 1.1, 0.9), (gx, -HD - 1.1, 0.8), 1.7, 1.5, mat=wd, end=en,
        seed=41, jitter=0.1, bevel=0.3)
kit.log("GateTop", (-gx, -HD - 1.15, 4.7), (gx, -HD - 1.15, 4.6), 1.8, 1.6, mat=wd, end=en,
        seed=42, jitter=0.1, bevel=0.3)
for k in range(5):
    xv = -gx + 1.4 + k * (2 * gx - 2.8) / 4
    kit.log(f"GateSlat{k}", (xv, -HD - 1.05, 0.3), (xv, -HD - 1.05, 5.2), 1.5, 1.0,
            up=(0, -1, 0), mat=wd, end=en, seed=rng.randrange(999), jitter=0.08, bevel=0)

# doors swung open against the front
for sx, ang in ((-1, -134.0), (1, 128.0)):
    g = kit.group(f"Door{sx}", location=(sx * (OW + 1.4), -HD - 1.2, 0))
    g.rotation_euler = (0, 0, math.radians(ang))
    x0, x1 = (0.4, 7.6) if sx < 0 else (-7.6, -0.4)
    kit.box(f"DoorPanel{sx}", (x0, -0.4, 0.3), (x1, 0.4, OH - 0.4), redp, uv_fit=(0, 2), parent=g)
    kit.log(f"DoorBrace{sx}", (x0 + 0.5, -0.75, 1.4), (x1 - 0.5, -0.75, OH - 1.6), 1.6, 0.8,
            up=(0, -1, 0), mat=wd, end=en, seed=rng.randrange(999), jitter=0.08, bevel=0, parent=g)
    for zz in (2.2, OH - 2.6):
        kit.box(f"DoorStrap{sx}{zz}", (x0 + 0.3, -0.65, zz), (x1 - 0.3, -0.42, zz + 1.0),
                X.iron(kit), outline=False, parent=g)

# hay bale with light straps by the east corner (sprite's right side = +X)
bale = kit.group("Bale", location=(20.0, -11.5, 0))
bale.rotation_euler = (0, 0, math.radians(-14))
kit.box("BaleBox", (-3.6, -2.6, 0), (3.6, 2.6, 5.0), hay, bevel=0.6)
for k, bx in enumerate((-1.7, 1.7)):
    kit.box(f"BaleStrap{k}", (bx - 0.55, -2.75, -0.05), (bx + 0.55, 2.75, 5.15),
            kit.mat_flat("StrapM", X.HAY_LL), outline=False)
for o in (kit.coll.objects["BaleBox"], *[kit.coll.objects[f"BaleStrap{k}"] for k in range(2)]):
    o.parent = bale

# framing + vent on the east wall
for k, zc in enumerate((4.8, 9.6)):
    kit.log(f"SideRail{k}", (HW + 0.4, -HD + 1.8, zc + rng.uniform(-0.2, 0.2)),
            (HW + 0.4, HD - 1.8, zc + rng.uniform(-0.2, 0.2)), 1.4, 2.0,
            mat=wd, end=en, seed=rng.randrange(999), jitter=0.1, bevel=0.3)
X.slat_vent(kit, "Vent", HW + 0.05, 1.0, 6.4, 10.6, w=6.0, rng=rng, sign=1)

# grey foundation stones
X.footing(kit, "Foot", [
    ((HW - 2.2, -HD - 0.8, -0.2), (HW + 0.8, -HD + 1.6, 1.6)),
    ((-HW - 0.8, -HD - 0.8, -0.2), (-HW + 2.2, -HD + 1.6, 1.4)),
    ((HW - 1.8, HD - 2.2, -0.2), (HW + 0.8, HD + 0.7, 1.5)),
])

kit.finalize(__file__, "Stable", views=("q15", "front"), tilt=64)
