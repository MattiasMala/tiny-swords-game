"""Siege (Extra/Buildings/<Color>/Siege.png): stone workshop with its long facade to the
camera (ridge along X), arched teal door left-of-centre under a small banner cross-gable,
chimney upper-left on the ridge, big wooden gear on the right (+X) end wall, timber pile
and ram lower-right.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Siege/build.py -- --color Blue
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
import tsw  # noqa: E402
from mathutils import Vector  # noqa: E402

kit = tsw.Kit.from_cli(family="extra")
rng = random.Random(21)

# ---------------------------------------------------------------- materials
XWOOD = kit.mat_tex("XWood", kit.tex_grain(
    "xwood", (204, 146, 87), [(207, 137, 53), (207, 137, 53), (219, 156, 104), (169, 108, 79), (149, 92, 60)]))
XEND = kit.mat_tex("XEnd", kit.tex_rings("xend", (207, 137, 53), (149, 92, 60), (111, 73, 64)))
# flat colours fold into the free palette draw; speckle detail is invisible at game scale
BRIGHT = kit.mat_flat("Bright", (209, 146, 62))
CREAM = kit.mat_tex("CreamStone", kit.tex_bricks(
    "cstone", (194, 164, 103), [(239, 225, 171), (232, 206, 145), (235, 200, 135), (239, 225, 171)],
    hi=(249, 244, 169), brick=(10, 6), size=(40, 30)))
GREY = kit.mat_tex("GreyStone", kit.tex_bricks(
    "gstone", (54, 68, 78), [(110, 118, 117), (126, 134, 131), (110, 118, 117)], brick=(8, 5), size=(32, 30)))
PALE = kit.mat_flat("PaleEnd", (249, 244, 169))
IRON = kit.mat_flat("IronS", (54, 68, 78), rough=0.6)
ARCH = kit.mat_flat("ArchStone", (230, 203, 142))


def slate_mat():
    a = kit._canvas(16, 16, (70, 151, 172))
    li, dk = kit.c((139, 216, 200)), kit.c((72, 88, 132))
    a[0:2, :, :3] = li
    a[2, 1:4, :3] = li
    a[-2:, :, :3] = dk
    a[:, 0, :3] = dk
    a[:, -1, :3] = dk
    a[9, 11, :3] = dk
    a[5, 4, :3] = dk
    return kit.mat_tex("Slate", kit.image("slate", a))


SLATE = slate_mat()

# ---------------------------------------------------------------- body (ridge along X)
GL, HS, WALL_Z, RISE = 16.0, 11.0, 15.0, 8.0   # half length (x), half span (y)
roof = kit.GableRoof(HS, WALL_Z, RISE, -GL, GL, overhang=1.5, axis="x")
kit.prism("Walls", roof.gable_poly(), -GL, GL, CREAM, axis="x", tex_px=(40, 30))

# grey plinth along the facade and the gear end
kit.box("Plinth_S", (-GL - 0.4, -HS - 0.4, 0), (GL + 0.4, -HS + 1.4, 2.6), GREY, tex_px=(32, 30))
kit.box("Plinth_E", (GL - 1.4, -HS - 0.5, 0), (GL + 0.5, HS + 0.4, 3.2), GREY, tex_px=(32, 30))

# timber frame: corner posts, eave beams, end beams, facade post + mid beam, joint cubes
for sx in (-1, 1):
    for sy in (-1, 1):
        x, y = sx * (GL + 0.4), sy * (HS + 0.4)
        kit.log(f"Post_{sx}{sy}", (x + rng.uniform(-0.2, 0.2), y, 0), (x, y, 15.4), 2.6, 2.6,
                up=(0, sy, 0), seed=rng.randrange(999), mat=XWOOD, end=XEND)
        kit.box(f"Joint_{sx}{sy}", (x - 1.7, y - 1.7, 14.6), (x + 1.7, y + 1.7, 17.6), BRIGHT, bevel=0.4)
for sy in (-1, 1):
    kit.log(f"Eave_{sy}", (-GL - 1.2, sy * (HS + 0.6), 14.3), (GL + 1.2, sy * (HS + 0.6), 14.5),
            2.0, 2.4, up=(0, sy, 0), seed=rng.randrange(999), mat=XWOOD, end=XEND)
for sx in (-1, 1):
    kit.log(f"EndBeam_{sx}", (sx * (GL + 0.6), -HS - 0.6, 13.9), (sx * (GL + 0.6), HS + 0.6, 14.1),
            2.0, 2.4, up=(sx, 0, 0), seed=rng.randrange(999), mat=XWOOD, end=XEND)
kit.log("FacadePost", (7.6, -HS - 0.5, 0), (7.6, -HS - 0.4, 14.4), 2.2, 2.2, up=(0, -1, 0),
        seed=rng.randrange(999), mat=XWOOD, end=XEND)
kit.box("JointP", (6.1, -HS - 1.8, 13.6), (9.1, -HS + 0.6, 16.2), BRIGHT, bevel=0.35)
kit.log("MidBeam", (0.8, -HS - 0.5, 9.6), (GL + 0.3, -HS - 0.5, 9.8), 1.7, 2.0, up=(0, -1, 0),
        seed=rng.randrange(999), mat=XWOOD, end=XEND)

# ---------------------------------------------------------------- main roof
kit.roof_tiles(roof, 1, "Roof_N", tile_mat=SLATE, tile_h=5.8, step=4.3, tile_w=6.0, col_step=6.3)
kit.roof_tiles(roof, -1, "Roof_S", tile_mat=SLATE, tile_h=5.8, step=4.3, tile_w=6.0, col_step=6.3)
# barge boards only on the west end; the gear covers the east end
for side, sn in ((1, "N"), (-1, "S")):
    p0 = roof.point(side, -2.8, -(GL + 2.6) + rng.uniform(-0.3, 0.3), 2.1)
    p1 = roof.point(side, roof.L + 0.5, -(GL + 2.6) + rng.uniform(-0.3, 0.3), 1.8)
    kit.log(f"Barge_W_{sn}", p0, p1, 2.6, 2.6, up=roof.normal(side),
            roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999), mat=XWOOD, end=XEND)
kit.log("RidgeBeam", (-GL - 5.0, 0.2, roof.apex + 2.8), (GL + 2.0, -0.2, roof.apex + 2.6),
        3.6, 3.6, roll=math.radians(3), seed=77, mat=XWOOD, end=XEND)
# eave trim board along the hidden back slope
p0 = roof.point(1, roof.L - 0.8, -GL - 2.0, 1.4)
p1 = roof.point(1, roof.L - 0.8, GL + 2.0, 1.4)
kit.log("EaveTrim", p0, p1, 1.6, 2.2, up=roof.normal(1),
        seed=rng.randrange(999), jitter=0.12, mat=XWOOD, end=XEND)

# ---------------------------------------------------------------- chimney upper-left on the ridge
CH = (-9.0, 0.0)
kit.box("ChimBase", (CH[0] - 3.1, CH[1] - 2.8, 20.0), (CH[0] + 3.1, CH[1] + 2.8, 24.0),
        CREAM, tex_px=(40, 30), bevel=0.3)
kit.box("ChimShaft", (CH[0] - 2.4, CH[1] - 2.2, 24.0), (CH[0] + 2.4, CH[1] + 2.2, 29.2),
        CREAM, tex_px=(40, 30))
kit.box("ChimCap", (CH[0] - 3.0, CH[1] - 2.7, 29.2), (CH[0] + 3.0, CH[1] + 2.7, 31.8),
        CREAM, tex_px=(40, 30), bevel=0.4)
kit.box("ChimHole", (CH[0] - 1.6, CH[1] - 1.4, 31.2), (CH[0] + 1.6, CH[1] + 1.4, 32.1),
        kit.mat_flat("Soot", (22, 28, 46)), outline=False)
# chimney smoke is a 2D effect in game, not geometry
kit.fx("smoke", (CH[0], CH[1], 31.8))

# ---------------------------------------------------------------- facade: door + windows
W = HS   # facade wall distance
DX = -6.0  # door centre, left of centre
RI, RO, SPRING = 3.4, 5.6, 6.4
kit.arch_ring("DoorFrame", RI, RO, SPRING, -W - 1.8, -W, mat=ARCH, x=DX)
DOOR = kit.mat_tex("Door", kit.tex_planks("door", (99, 183, 186), (70, 151, 172), (72, 88, 132), (22, 28, 46)))
door_poly = [(x * 1.04 + DX, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -W - 0.7, -W - 0.1, DOOR,
          uv_fn=lambda co: ((co.x - DX + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)
for k, z in enumerate((2.0, 5.6)):
    kit.box(f"DoorStrap{k}", (DX - RI, -W - 1.0, z), (DX + RI, -W - 0.55, z + 0.75), IRON, outline=False)
ring = []
for i in range(8):
    a = 2 * math.pi * i / 8
    ring.append((1.1 * math.cos(a), 1.1 * math.sin(a)))
rp = kit.prism("DoorRing", [(u, v) for u, v in ring], -0.25, 0.25, IRON, axis="y", outline=False)
rp.location = (DX + 0.9, -W - 1.15, 4.6)
kit.box("RingPlate", (DX + 0.1, -W - 1.0, 5.2), (DX + 1.7, -W - 0.5, 6.4), IRON, outline=False)
kit.box("DoorStep", (DX - RO - 0.8, -W - 3.2, 0), (DX + RO + 0.8, -W + 0.4, 1.1), GREY, bevel=0.25)

for wx in (-12.6, 3.4):
    kit.arch_ring(f"Win{wx:.0f}", 1.6, 2.6, 1.8, -W - 1.0, -W, mat=ARCH, x=wx, z=8.8)
    wp = [(x * 1.04 + wx, z + 8.8) for x, z in kit.arch_path(1.6, 1.8)]
    kit.prism(f"WinHole{wx:.0f}", [(u, v) for u, v in wp], -W - 0.5, -W + 0.2,
              kit.mat_flat("Dark", (22, 28, 46)), axis="y", outline=False)
    kit.box(f"Sill{wx:.0f}", (wx - 2.5, -W - 1.4, 7.5), (wx + 2.5, -W - 0.3, 8.8), CREAM, bevel=0.2)

# ---------------------------------------------------------------- cross-gable with the banner
cg = kit.GableRoof(5.5, 14.0, 4.5, -14.6, -4.0, overhang=0.0, axis="y", center=(DX, 0))
kit.roof_tiles(cg, 1, "CGRoof_E", tile_mat=SLATE, margin=0.5, tile_h=4.8, step=3.6,
               tile_w=5.0, col_step=5.3)
kit.roof_tiles(cg, -1, "CGRoof_W", tile_mat=SLATE, margin=0.5, tile_h=4.8, step=3.6,
               tile_w=5.0, col_step=5.3)
for side, sn in ((1, "E"), (-1, "W")):
    p0 = cg.point(side, -1.5, -14.4, 1.8)
    p1 = cg.point(side, cg.L + 0.3, -14.4, 1.5)
    kit.log(f"CGBarge_{sn}", p0, p1, 2.2, 2.2, up=cg.normal(side),
            roll=math.radians(rng.uniform(-4, 4)), seed=rng.randrange(999), mat=XWOOD, end=XEND)
kit.log("CGRidge", (DX, -15.4, cg.apex + 1.1), (DX, -5.0, cg.apex + 0.9), 2.4, 2.4,
        seed=rng.randrange(999), mat=XWOOD, end=XEND)
kit.prism("CGFace", [(DX - 6.2, 13.4), (DX + 6.2, 13.4), (DX, 19.4)], -13.8, -10.8, CREAM,
          axis="y", tex_px=(40, 30))

# banner hanging from the cross-gable over the door
kit.log("BannerBar", (DX - 2.7, -14.3, 17.0), (DX + 2.7, -14.3, 16.9), 1.4, 1.4, seed=15,
        jitter=0.1, bevel=0.3, mat=XWOOD, end=XEND)
BANNER = kit.mat_tex("BannerTex", kit.tex_sprite("banner", "Extra/Buildings/Blue/Siege.png", (48, 90, 75, 116)))
bw, bh = 5.8, 5.4
bpoly = [(-bw / 2, bh), (bw / 2, bh), (bw / 2, 0)]
for i in range(4):
    bpoly.append((bw / 2 - (i + 0.5) * bw / 4, -1.2 if i % 2 == 0 else 0))
bpoly.append((-bw / 2, 0))
ban = kit.prism("Banner", bpoly, -0.35, 0.35, BANNER, axis="y",
                uv_fn=lambda co: (0.5 + co.x / bw, (co.z + 1.2) / (bh + 1.2)))
ban.location = (DX, -14.4, 11.4)
for sx in (-1, 1):
    kit.box(f"Clip{sx}", (DX + sx * 1.9 - 0.8, -15.0, 15.9), (DX + sx * 1.9 + 0.8, -13.6, 17.5),
            kit.mat_flat("Clip", (72, 88, 132)), outline=False)

# ---------------------------------------------------------------- gear on the east end wall
# Static mount (axle, pin, wall plate) authored against a -Y wall at distance GL and turned
# +90 deg about Z (-Y -> +X). The wheel itself lives under kit.part("gear") so the game can
# spin it around the axle; its local origin is the pivot.
gearg = kit.group("GearG")
gearg.rotation_euler = (0, 0, math.radians(90))
GC = Vector((0.0, -20.0, 12.5))
ri, ro, th = 5.0, 7.0, 1.9
kit.cyl("Axle", (GC.x, -GL, GC.z), (GC.x, GC.y - th / 2 - 1.6, GC.z), 0.8, sides=6, mat=XWOOD,
        cap=XEND, parent=gearg)
kit.box("AxlePin", (GC.x - 0.6, GC.y - th / 2 - 2.4, GC.z - 0.6), (GC.x + 0.6, GC.y - th / 2 - 1.2, GC.z + 0.6),
        IRON, outline=False, parent=gearg)
gear_plate = []
for i in range(16):
    px = GC.x + (ro + 1.6) * math.cos(2 * math.pi * i / 16)
    pz = GC.z + (ro + 1.6) * math.sin(2 * math.pi * i / 16)
    gear_plate.append((px, min(pz, 22.0 - abs(px) * RISE / HS)))
kit.contact_plate("GearPlate", gear_plate, -GL + 0.02, parent=gearg)

gear = kit.part("gear", pivot=(20.0, 0.0, GC.z))
gear.rotation_euler = (0, 0, math.radians(90))


def gear_ring(name, r_in, r_out, y0, y1, mat, n=18):
    verts, faces = [], []
    for yy in (y0, y1):
        for rr in (r_out, r_in):
            for i in range(n):
                a = 2 * math.pi * i / n
                verts.append((rr * math.cos(a), yy, rr * math.sin(a)))
    FO, FI, BO, BI = 0, n, 2 * n, 3 * n
    for i in range(n):
        j = (i + 1) % n
        faces.append((FO + i, FO + j, FI + j, FI + i))
        faces.append((BI + i, BI + j, BO + j, BO + i))
        faces.append((FO + i, BO + i, BO + j, FO + j))
        faces.append((FI + j, BI + j, BI + i, FI + i))
    return kit.mesh(name, verts, faces, [mat], parent=gear)


gear_ring("GearRing", ri, ro, -th / 2, th / 2, XWOOD)
for i in range(10):
    a = 2 * math.pi * i / 10 + 0.31
    r = ro + 1.0
    tooth = kit.box(f"Tooth{i}", (-1.5, -th / 2 - 0.1, -1.05), (1.5, th / 2 + 0.1, 1.05), BRIGHT,
                    bevel=0, parent=gear)
    tooth.location = (r * math.cos(a), 0, r * math.sin(a))
    tooth.rotation_euler = (0, -a, 0)
for i in range(5):
    a = 2 * math.pi * i / 5 + 0.6
    kit.log(f"Spoke{i}", (0, 0, 0), ((ri + 0.6) * math.cos(a), 0, (ri + 0.6) * math.sin(a)),
            1.5, th * 0.75, up=(0, -1, 0), seed=rng.randrange(999), jitter=0.08, bevel=0,
            mat=XWOOD, end=XWOOD, parent=gear)
kit.cyl("Hub", (0, -th / 2 - 0.7, 0), (0, th / 2 + 0.4, 0), 2.1, sides=8,
        mat=BRIGHT, cap=BRIGHT, parent=gear)

# ---------------------------------------------------------------- battering ram leaning on the facade
ram = kit.group("Ram", location=(9.5, -14.5, 0))
kit.log("RamArm", (-3.2, -2.6, 0.8), (2.2, 1.4, 10.6), 1.9, 1.9, seed=33, mat=XWOOD, end=XEND, parent=ram)
head = kit.box("RamHead", (-2.6, -1.6, -2.0), (2.6, 1.6, 2.0), BRIGHT, parent=ram, bevel=0.35)
head.location = (2.9, 1.7, 11.3)
head.rotation_euler = (math.radians(-18), math.radians(52), 0)
for k, t in enumerate((-1.3, 1.3)):
    strap = kit.box(f"RamStrap{k}", (-2.75, -1.7, t - 0.45), (2.75, 1.7, t + 0.45), IRON, outline=False)
    strap.parent = ram
    strap.location = (2.9, 1.7, 11.3)
    strap.rotation_euler = (math.radians(-18), math.radians(52), 0)
kit.box("ArmStrap", (-1.9, -1.8, 4.8), (0.4, 1.2, 6.2), IRON, parent=ram, outline=False)
# small trestle under the arm
for sx in (-1, 1):
    kit.log(f"Trestle{sx}", (-3.6 + sx * 1.7, -2.6, 0), (-3.6 + sx * 0.4, -0.6, 4.6), 1.3, 1.3,
            seed=rng.randrange(999), mat=XWOOD, end=XEND, parent=ram)

# ---------------------------------------------------------------- timber pile lower-right
pile = kit.group("Pile", location=(15.5, -15.0, 0))
pile.rotation_euler = (0, 0, math.radians(98))
lays = ((1.5, (-3.2, 0.0, 3.2)), (4.4, (-1.6, 1.6)))
for zi, (z, xs) in enumerate(lays):
    for xi, x in enumerate(xs):
        kit.log(f"Beam_{zi}{xi}", (x, -6.0 + rng.uniform(-0.6, 0.6), z), (x, 6.0 + rng.uniform(-0.6, 0.6), z),
                2.9, 2.8, seed=rng.randrange(999), jitter=0.14, bevel=0.5, mat=XWOOD, end=PALE, parent=pile)
for yy in (-3.4, 3.0):
    kit.box(f"PileStrap{yy:.0f}", (-4.9, yy - 0.7, 0.1), (4.9, yy + 0.7, 3.1), IRON, parent=pile, outline=False)
    kit.box(f"PileStrapT{yy:.0f}", (-3.3, yy - 0.7, 3.1), (3.3, yy + 0.7, 6.0), IRON, parent=pile, outline=False)

# gentle fill from the camera side so fronts are not flat black
import bpy  # noqa: E402
fill_data = bpy.data.lights.new("FillSun", "SUN")
fill_data.energy = 1.0
fill_data.angle = math.radians(40)
fill = bpy.data.objects.new("FillSun", fill_data)
kit.coll.objects.link(fill)
fill.rotation_euler = (math.radians(55), 0, math.radians(30))

kit.finalize(__file__, "Siege", views=("q15", "front"), tilt=64)
