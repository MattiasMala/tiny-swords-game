"""Smith (Extra/Buildings/<Color>/Smith.png): long stone smithy, front cross-gable with
anvil shield sign, forge arch (2D fire effect), anvil on a stump, barrel, hanging tools,
and a tall stone chimney with a smoke effect socket.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Smith/build.py -- --color Blue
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
rng = random.Random(12)
wd, en = X.wood(kit), X.endgrain(kit)
stone, grey = X.stone(kit), X.greystone(kit)

HL, HD, H, RISE = 21.0, 9.0, 19.0, 11.5   # half-length X, half-depth Y, wall top, rise
roof = kit.GableRoof(HD, H, RISE, -HL, HL, overhang=2.8, axis="x")

kit.prism("Walls", roof.gable_poly(), -HL, HL, stone, axis="x")
kit.roof_tiles(roof, 1, "Roof_B", tile_mat=X.tile(kit), tile_h=5.6, step=4.0, tile_w=5.8,
               col_step=5.2)
kit.roof_tiles(roof, -1, "Roof_F", tile_mat=X.tile(kit), tile_h=5.6, step=4.0, tile_w=5.8,
               col_step=5.2)

# barge boards on both gable ends, ridge beam along the top
for side, sn in ((1, "B"), (-1, "F")):
    for xb, en_ in ((-(HL + 2.6), "W"), ((HL + 2.6), "E")):
        p0 = roof.point(side, -4.0, xb + rng.uniform(-0.3, 0.3), 2.4)
        p1 = roof.point(side, roof.L + 1.2, xb + rng.uniform(-0.4, 0.4), 2.0 + rng.uniform(-0.3, 0.3))
        kit.log(f"Barge_{en_}_{sn}", p0, p1, 3.2, 3.2, up=roof.normal(side), mat=wd, end=en,
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))
kit.log("RidgeBeam", (-HL - 5.5, 0.3, roof.apex + 3.2), (HL + 5.5, -0.3, roof.apex + 2.9),
        4.0, 4.0, mat=wd, end=en, roll=math.radians(3), seed=77)

# corner posts, splayed at the bottom
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        p1 = (sx * (HL + 0.6), sy * (HD + 0.6), H - 0.5)
        p0 = (sx * (HL + 0.6 + rng.uniform(0.9, 1.5)), sy * (HD + 0.6 + rng.uniform(0.6, 1.2)), 0)
        kit.log(f"Post_{xn}{yn}", p0, p1, 4.0, 4.0, up=(0, 1, 0), mat=wd, end=en,
                roll=math.radians(rng.uniform(-6, 6)), seed=rng.randrange(999))

# long dowelled beam across the whole front at the eave + posts flanking the centre bay
kit.log("EaveBeam", (-HL - 2.2, -12.5, 18.6), (HL + 2.2, -12.5, 18.4), 3.2, 3.0,
        mat=wd, end=en, seed=21, jitter=0.12, bevel=0.5)
for k, xd in enumerate((-20.0, -13.8, 13.8, 20.0)):
    kit.cyl(f"Dowel{k}", (xd, -13.2, 18.5), (xd, -14.4, 18.5), 0.95, sides=6, mat=wd, cap=en)
for sx in (-1, 1):
    kit.log(f"BayPost{sx}", (sx * 15.3 + rng.uniform(-0.2, 0.2), -9.9, 0),
            (sx * 15.3, -9.9, 18.1), 2.6, 2.4, mat=wd, end=en, seed=rng.randrange(999))

# front cross-gable: triangle proud of the roof slope, wooden barges, apex block, shield
kit.prism("PorchGable", [(-15.0, 17.7), (15.0, 17.7), (0, 27.9)], -14.4, -11.9, stone)
for sx in (-1, 1):
    kit.log(f"PorchBarge{sx}", (sx * 16.2, -14.6, 16.7), (sx * 0.4, -14.6, 27.7), 3.0, 3.0,
            up=(0, -1, 0), mat=wd, end=en, roll=math.radians(rng.uniform(-4, 4)),
            seed=rng.randrange(999))
kit.box("ApexBlock", (-1.9, -15.2, 26.1), (1.9, -11.2, 29.9), wd, bevel=0.4)
kit.cyl("ApexDowel", (0, -15.1, 28.0), (0, -15.9, 28.0), 1.1, sides=6, mat=wd, cap=en)

# shield sign: straps over the eave beam, panel cropped straight from the sprite
shield_img = kit.tex_sprite("shield", "Extra/Buildings/Blue/Smith.png", (78, 93, 110, 121))
sp = [(-4.7, 19.5), (4.7, 19.5), (4.7, 12.9), (0, 9.9), (-4.7, 12.9)]
kit.prism("Shield", [(x - 0.5, z) for x, z in sp], -14.9, -14.2,
          kit.mat_tex("ShieldM", shield_img),
          uv_fn=lambda co: ((co.x + 5.2) / 9.4, (co.z - 9.8) / 9.8), outline=False)
for sx in (-1, 1):
    kit.box(f"Strap{sx}", (sx * 2.1 - 1.15, -14.75, 18.1), (sx * 2.1 + 0.15, -14.1, 21.7),
            kit.mat_flat("StrapM", X.CREAM), outline=False)

# blue arched door (left) and the forge arch with a 2D fire effect (right)
kit.arch_ring("DoorRing", 4.2, 5.9, 8.6, -10.6, -9.0, mat=grey, x=-7.8)
door_poly = [(x * 1.04 - 7.8, z) for x, z in kit.arch_path(4.2, 8.6)]
kit.prism("DoorPanel", door_poly, -9.7, -9.1, kit.door,
          uv_fn=lambda co: ((co.x + 12.4) / 8.8, co.z / 13.0), outline=False)
kit.box("DoorHandle", (-6.2, -10.1, 5.2), (-5.4, -9.4, 6.4), X.iron(kit), outline=False)
kit.log("DoorStep", (-13.6, -10.7, 0.35), (-2.0, -10.5, 0.4), 2.2, 0.8, mat=grey, end=grey,
        seed=5, jitter=0.1, bevel=0)

kit.arch_ring("ForgeRing", 5.2, 6.8, 5.4, -10.6, -9.0, mat=grey, x=4.6, z=1.8)
mouth_poly = [(x + 4.6, z + 1.8) for x, z in kit.arch_path(4.95, 0.3, n_arc=8)]
kit.prism("ForgeMouth", mouth_poly, -9.5, -9.05, kit.mat_flat("ForgeIn", (74, 34, 32)),
          outline=False)
kit.fx("fire", (4.6, -9.9, 1.9), height=7.0)
kit.box("ForgeSill", (-0.8, -11.0, 0.9), (10.2, -9.3, 2.0), stone, bevel=0.3)

# anvil on a stump in front of the forge
kit.cyl("Stump", (8.2, -12.6, 0), (8.2, -12.6, 3.4), 2.7, sides=8, mat=wd, cap=en,
        jitter=0.15, seed=4)
anv = kit.mat_flat("Anvil", X.IRON_L, rough=0.65)
anvd = kit.mat_flat("AnvilD", (54, 68, 78), rough=0.65)
kit.box("AnvilBase", (6.6, -13.7, 3.2), (9.9, -11.4, 4.4), anvd, bevel=0.3)
kit.box("AnvilWaist", (7.3, -13.2, 4.3), (9.2, -11.9, 5.7), anvd, bevel=0.25)
kit.box("AnvilTop", (5.8, -13.9, 5.6), (10.6, -11.2, 7.1), anv, bevel=0.4)
kit.box("AnvilHorn", (10.4, -13.2, 5.9), (12.4, -11.9, 7.0), anv, bevel=0.5)

# barrel with team-coloured hoops
bar = kit.mat_tex("Barrel", kit.tex_planks("barrel", X.WOOD_L, X.WOOD_M, X.WOOD_D,
                                           X.WOOD_SH, planks=5))
kit.lathe("BarrelBody", [(0, 0), (2.5, 0), (3.0, 0.9), (3.3, 2.6), (3.4, 3.6), (3.3, 4.6),
                         (3.0, 6.0), (2.5, 7.0), (0, 7.0)], center=(19.5, -12.5, 0), sides=9,
          mat=bar)
for k, hz in enumerate((1.1, 5.0)):
    kit.cyl(f"Hoop{k}", (19.5, -12.5, hz), (19.5, -12.5, hz + 0.9), 3.42, sides=9,
            mat=kit.mat_flat("HoopM", X.TEAM), cap=kit.mat_flat("HoopM", X.TEAM))

# hanging tools on the right wing wall
kit.contact_plate("HammerCP", [(16.0, 10.4), (19.0, 10.4), (19.0, 16.6), (16.0, 16.6)], -9.0)
kit.box("HammerHandle", (17.1, -9.8, 10.6), (17.9, -9.1, 15.4), wd, outline=False)
kit.box("HammerHead", (16.0, -10.0, 14.6), (19.0, -9.05, 16.4), X.iron(kit), bevel=0.3)
kit.contact_plate("TongsCP", [(19.9, 10.6), (21.9, 10.6), (21.9, 16.4), (19.9, 16.4)], -9.0)
kit.box("TongsA", (20.0, -9.6, 11.0), (20.7, -9.1, 15.8), X.iron(kit), rot=(0, 5, 0), outline=False)
kit.box("TongsB", (21.1, -9.6, 11.0), (21.8, -9.1, 15.8), X.iron(kit), rot=(0, -5, 0), outline=False)
kit.box("TongsPivot", (20.3, -9.7, 14.5), (21.5, -9.2, 15.3), X.iron(kit), outline=False)

# small window slit on the left wing
kit.box("WinFrame", (-18.3, -9.6, 7.6), (-14.3, -8.9, 12.6), grey, bevel=0.4)
kit.box("WinDark", (-17.5, -9.85, 8.4), (-15.1, -9.4, 11.9), kit.mat_flat("WinD", (40, 34, 40)),
        outline=False, bevel=0.7)

# chimney: stone tower through the right roof slope, smoke socket on top
kit.box("Chimney", (10.0, -2.5, 23.0), (17.0, 4.5, 43.0), stone, bevel=0.4)
kit.box("ChimneyCap", (9.2, -3.3, 42.8), (17.8, 5.3, 46.2), stone, bevel=0.5)
kit.box("ChimneyHole", (10.8, -1.7, 45.6), (16.2, 3.7, 46.5), kit.mat_flat("Soot", (40, 34, 40)),
        outline=False)
kit.fx("smoke", (13.5, 1.0, 45.8))

# grey foundation stones along the visible base
X.footing(kit, "Foot", [
    ((-21.2, -10.0, -0.2), (-15.8, -9.1, 1.7)),
    ((-14.6, -9.9, -0.2), (-11.6, -9.2, 1.2)),
    ((11.8, -9.9, -0.2), (15.6, -9.1, 1.5)),
    ((17.2, -10.0, -0.2), (21.3, -9.2, 2.0)),
    ((21.0, -8.0, -0.2), (21.9, -3.6, 1.6)),
    ((21.0, -1.8, -0.2), (21.8, 3.0, 1.2)),
])

kit.finalize(__file__, "Smith", views=("q15", "front"), tilt=64)
