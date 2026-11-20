"""Depot (Extra/Buildings/<Color>/Depot.png): open timber shed, slate roof, log stack, ore crate.
Ridge runs along X; the open long side (under the front eave) faces the camera.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Depot/build.py -- --color Blue
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
import tsw  # noqa: E402
from mathutils import Vector  # noqa: E402

kit = tsw.Kit.from_cli(family="extra")
rng = random.Random(9)

# ---------------------------------------------------------------- materials
# The Extra sprites use a brighter, orange-leaning wood than the core houses.
XWOOD = kit.mat_tex("XWood", kit.tex_grain(
    "xwood", (204, 146, 87), [(207, 137, 53), (207, 137, 53), (219, 156, 104), (169, 108, 79), (149, 92, 60)]))
XEND = kit.mat_tex("XEnd", kit.tex_rings("xend", (207, 137, 53), (149, 92, 60), (111, 73, 64)))


def slate_mat():
    """Big squarish slate tile: teal body, light top edge, dark gap."""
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
PAD = kit.mat_flat("Pad", (239, 225, 171))

HW, HD, WALL_Z, RISE = 12.0, 7.2, 14.0, 5.0   # half ridge length (x), half span (y)
roof = kit.GableRoof(HD, WALL_Z, RISE, -HW, HW, overhang=1.2, axis="x")

# ---------------------------------------------------------------- frame
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        p0 = (sx * (11.8 + rng.uniform(0, 0.6)), sy * (7.4 + rng.uniform(0, 0.5)), 0)
        p1 = (sx * 10.6, sy * 6.3, 14.7)
        kit.log(f"Post_{xn}{yn}", p0, p1, 2.8, 2.8, up=(0, 1, 0),
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999), mat=XWOOD, end=XEND)
        kit.box(f"Pad_{xn}{yn}", (p0[0] - 2.1, p0[1] - 2.1, 0), (p0[0] + 2.1, p0[1] + 2.1, 1.5),
                PAD, bevel=0.4)

# wall plates along X under each slope + end beams along Y
for sy, yn in ((-1, "N"), (1, "S")):
    kit.log(f"Plate_{yn}", (-12.3, sy * 6.9, 14.9), (12.3, sy * 6.9, 14.8), 2.4, 2.8,
            seed=rng.randrange(999), mat=XWOOD, end=XEND)
for sx, xn in ((-1, "W"), (1, "E")):
    kit.log(f"EndBeam_{xn}", (sx * 10.8, -6.7, 13.8), (sx * 10.8, 6.7, 13.9), 2.2, 2.4,
            seed=rng.randrange(999), mat=XWOOD, end=XEND)


def arch_poly(span, z_top, z_end, z_mid, n=9):
    pts = [(-span, z_top), (span, z_top), (span, z_end)]
    for i in range(1, n):
        a = math.pi * i / n
        x = span * math.cos(a)
        z = z_end + (z_mid - z_end) * math.sin(a)
        pts.append((x, z))
    pts.append((-span, z_end))
    return pts


# curved braces under the two camera-facing beams
kit.prism("Arch_Front", arch_poly(9.0, 14.7, 11.3, 13.9), -7.7, -6.2, XWOOD, axis="y")
kit.prism("Arch_E", arch_poly(5.9, 14.1, 11.1, 13.2), 10.0, 11.7, XWOOD, axis="x")

# gable truss at the east end: kingpost and diagonals
kit.log("KingPost", (10.9, 0, 13.7), (10.9, 0, 18.7), 2.0, 1.8, seed=4, mat=XWOOD, end=XEND)
for sy in (-1, 1):
    kit.log(f"Strut{sy}", (10.9, sy * 5.7, 14.4), (10.9, sy * 1.0, 18.2), 1.7, 1.6,
            seed=rng.randrange(999), mat=XWOOD, end=XEND)

# ---------------------------------------------------------------- roof
kit.roof_tiles(roof, 1, "Roof_N", tile_mat=SLATE, tile_h=5.6, step=4.2, tile_w=5.8, col_step=6.1)
kit.roof_tiles(roof, -1, "Roof_S", tile_mat=SLATE, tile_h=5.6, step=4.2, tile_w=5.8, col_step=6.1)
for side, sn in ((1, "N"), (-1, "S")):
    for xb, en in ((-(HW + 2.6), "W"), (HW + 2.6, "E")):
        p0 = roof.point(side, -3.5, xb + rng.uniform(-0.3, 0.3), 2.3)
        p1 = roof.point(side, roof.L + 1.0, xb + rng.uniform(-0.3, 0.3), 1.9)
        kit.log(f"Barge_{en}_{sn}", p0, p1, 3.0, 3.0, up=roof.normal(side),
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999), mat=XWOOD, end=XEND)
kit.log("RidgeBeam", (-15.5, 0.2, roof.apex + 2.7), (15.5, -0.2, roof.apex + 2.5), 3.6, 3.6,
        roll=math.radians(3), seed=77, mat=XWOOD, end=XEND)

# hanging clasp at the centre of the front eave
ep = roof.point(-1, roof.L - 0.4, 0.0, 0.0)
kit.box("Clasp", (ep.x - 0.8, ep.y - 0.9, ep.z - 3.2), (ep.x + 0.8, ep.y + 0.7, ep.z + 0.2), XWOOD, bevel=0.3)
kit.box("ClaspPin", (ep.x - 0.3, ep.y - 1.1, ep.z - 2.2), (ep.x + 0.3, ep.y - 0.1, ep.z - 1.2),
        kit.mat_flat("Iron2", (54, 68, 78), rough=0.6), outline=False)

# ---------------------------------------------------------------- log stack (ends face the open front)
rows = ((2.0, (-8.4, -4.2, 0.0)), (5.3, (-6.3, -2.1)), (8.4, (-4.2,)))
for zi, (z, xs) in enumerate(rows):
    for xi, x in enumerate(xs):
        kit.cyl(f"Log_{zi}{xi}", (x, -7.0 + rng.uniform(-0.7, 0.4), z), (x, 5.6 + rng.uniform(-0.8, 0.8), z),
                2.05, sides=9, jitter=0.12, seed=rng.randrange(999), mat=XWOOD, cap=XEND)

# ---------------------------------------------------------------- ore crate + pickaxe
PLANK = kit.mat_tex("Plank", kit.tex_planks("plank", (207, 137, 53), (204, 146, 87), (149, 92, 60), (78, 55, 58)))
cx0, cy0, cx1, cy1, cz = 1.0, -6.6, 9.0, -0.4, 5.2
kit.box("Crate", (cx0, cy0, 0.2), (cx1, cy1, cz), PLANK)
for (x, y) in ((cx0, cy0), (cx1, cy0), (cx0, cy1), (cx1, cy1)):
    kit.log(f"CrateEdge_{x:.0f}{y:.0f}", (x, y, 0.2), (x, y, cz + 0.3), 1.2, 1.2,
            seed=rng.randrange(999), jitter=0.08, bevel=0.3, mat=XWOOD, end=XEND)
kit.log("CrateRimF", (cx0 - 0.4, cy0, cz), (cx1 + 0.4, cy0, cz), 1.0, 1.2, seed=3, jitter=0.08,
        bevel=0.25, mat=XWOOD, end=XEND)
kit.log("CrateRimL", (cx0, cy0 - 0.3, cz), (cx0, cy1 + 0.3, cz), 1.0, 1.2, seed=6, jitter=0.08,
        bevel=0.25, mat=XWOOD, end=XEND)

ROCK = kit.mat_tex("Rock", kit.tex_speckle("rock", (110, 118, 117), [(89, 97, 99), (54, 68, 78)], density=0.2))
GOLD = kit.mat_tex("Gold", kit.tex_speckle("gold", (249, 204, 99), [(220, 170, 70), (229, 194, 88)], density=0.25))
for i, (x, y, r) in enumerate(((3.6, -4.9, 1.6), (5.9, -2.2, 1.4), (3.4, -2.0, 1.2))):
    kit.blob(f"Ore_{i}", (x, y, cz + 0.5), (r, r, r * 0.9), ROCK, jitter=0.2, seed=20 + i)
for i, (x, y, r) in enumerate(((7.6, -4.6, 1.3), (6.4, -5.6, 1.1), (8.3, -2.6, 1.1), (7.2, -3.4, 1.0))):
    kit.blob(f"Nug_{i}", (x, y, cz + 0.4), (r, r, r * 0.9), GOLD, jitter=0.25, seed=40 + i)

# pickaxe leaning on the crate front
kit.cyl("PickHandle", (1.0, -8.4, 0.3), (6.2, -7.0, 6.8), 0.55, sides=7, mat=XWOOD, cap=XEND)
head_pts = []
for i in range(9):
    a = math.pi * (0.12 + 0.76 * i / 8)
    head_pts.append((2.6 * math.cos(a), 1.9 * math.sin(a)))
for i in range(9):
    a = math.pi * (0.88 - 0.76 * i / 8)
    head_pts.append((2.2 * math.cos(a), 1.1 * math.sin(a) + 0.25))
pick = kit.prism("PickHead", head_pts, -0.4, 0.4, kit.mat_flat("PickIron", (54, 68, 78), rough=0.6), axis="y")
pick.location = (6.3, -7.5, 7.0)
pick.rotation_euler = (0, math.radians(-45), 0)

# soft fill so the shed interior reads like the sprite
import bpy  # noqa: E402
fill_data = bpy.data.lights.new("Fill", "POINT")
fill_data.energy = 95.0
fill_data.color = (1.0, 0.9, 0.75)
fill_data.shadow_soft_size = 0.3
fill = bpy.data.objects.new("Fill", fill_data)
kit.coll.objects.link(fill)
fill.parent = kit.root
fill.location = (0, -5.5, 8)

kit.finalize(__file__, "Depot", views=("q15", "front"), tilt=64)
