"""Monastery (Buildings/<Color> Buildings/Monastery.png: tall gabled church with a
bell tower, tiled spire with mint finial, round rose window and arched porch door).

blender -b --factory-startup --python assets/Models/Buildings/Monastery/build.py -- --color Blue
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
import tsw  # noqa: E402

kit = tsw.Kit.from_cli(family="core")
rng = random.Random(17)

MINT0, MINT1, MINT2 = (104, 140, 138), (156, 190, 170), (195, 215, 196)
mint = kit.mat_tex("Mint", kit.tex_speckle("mint", MINT1, [MINT2] * 3 + [MINT0], density=0.10),
                   emission=0.35)
dark_in = kit.mat_flat("DarkIn", (33, 40, 62))

# ---------------------------------------------------------------- main body
HW, HD, H, RISE = 12.0, 12.0, 18.0, 20.0
roof = kit.GableRoof(HW, H, RISE, -HD, HD, overhang=2.8)

kit.prism("Walls", roof.gable_poly(), -HD, HD, kit.plaster)
kit.roof_tiles(roof, 1, "Roof_E", tile_h=5.2, step=3.7, tile_w=5.6, col_step=5.2)
kit.roof_tiles(roof, -1, "Roof_W", tile_h=5.2, step=3.7, tile_w=5.6, col_step=5.2)

# splayed corner posts
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "N"), (1, "S")):
        top_z = H - 0.5 * math.tan(roof.th) + 1.5
        p1 = (sx * (HW + 0.6), sy * (HD + 0.6), top_z)
        p0 = (sx * (HW + 0.6 + rng.uniform(1.0, 1.8)), sy * (HD + 0.6 + rng.uniform(0.6, 1.4)), 0)
        kit.log(f"Post_{xn}{yn}", p0, p1, 4.4, 4.4, up=(0, 1, 0),
                roll=math.radians(rng.uniform(-6, 6)), seed=rng.randrange(999))

# barge boards crossing over the apex, front and back
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en in ((-(HD + 2.8), "Front"), ((HD + 2.8), "Back")):
        p0 = roof.point(side, -4.5, yb + rng.uniform(-0.3, 0.3), 2.6)
        p1 = roof.point(side, roof.L + 1.4, yb + rng.uniform(-0.4, 0.4), 2.2 + rng.uniform(-0.3, 0.3))
        kit.log(f"Barge_{en}_{sn}", p0, p1, 3.8, 3.8, up=roof.normal(side),
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))

# big front eave beam across the facade
kit.log("EaveBeam", (-(HW + 2.6), -HD - 1.6, H - 0.6), (HW + 2.6, -HD - 1.6, H - 1.0), 3.2, 3.2,
        seed=23, jitter=0.15)

# rose window on the front gable (texture cropped straight from the sprite)
ROSE_R, ROSE_Z = 5.2, 27.8
rose = kit.mat_tex("Rose", kit.tex_sprite("rose", "Buildings/Blue Buildings/Monastery.png",
                                          (78, 198, 115, 235)))
kit.contact_plate("RoseContact", [(ROSE_R * math.cos(a) , ROSE_Z + ROSE_R * math.sin(a))
                                  for a in [2 * math.pi * i / 12 for i in range(12)]], -HD + 0.1)
kit.cyl("RoseWindow", (0, -HD + 0.6, ROSE_Z), (0, -HD - 0.9, ROSE_Z), ROSE_R, sides=12,
        mat=kit.wood, cap=rose)

# ---------------------------------------------------------------- porch + door
RI, RO, SPRING = 4.2, 6.4, 9.0
kit.arch_ring("DoorFrame", RI, RO, SPRING, -HD - 1.8, -HD)
door_poly = [(u * 1.04, z) for u, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -HD - 0.7, -HD - 0.1, kit.door,
          uv_fn=lambda co: ((co.x + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)
kit.log("DoorStep", (-RO - 0.6, -HD - 2.6, 0.4), (RO + 0.6, -HD - 2.4, 0.45), 2.4, 0.9,
        seed=5, jitter=0.1, bevel=0.25)

# gabled tile hood over the door
hood = kit.GableRoof(7.0, 14.5, 7.5, -HD - 4.6, -HD + 0.5, overhang=0.8)
kit.roof_tiles(hood, 1, "Hood_E", tile_h=3.6, step=2.7, tile_w=3.8, col_step=3.5)
kit.roof_tiles(hood, -1, "Hood_W", tile_h=3.6, step=2.7, tile_w=3.8, col_step=3.5)
kit.prism("HoodGable", [(-7.2, 15.0), (7.2, 15.0), (0, 22.2)], -16.2, -12.0, kit.plaster)
for side, sn in ((1, "E"), (-1, "W")):
    p0 = hood.point(side, -2.4, -HD - 5.6, 1.6)
    p1 = hood.point(side, hood.L + 0.8, -HD - 5.6, 1.4)
    kit.log(f"HoodBarge_{sn}", p0, p1, 2.6, 2.6, up=hood.normal(side),
            roll=math.radians(rng.uniform(-4, 4)), seed=rng.randrange(999))
for sx in (-1, 1):
    kit.log(f"HoodPost_{'E' if sx > 0 else 'W'}",
            (sx * 8.4, -HD - 4.6 + rng.uniform(-0.2, 0.2), 0), (sx * 7.2, -HD - 3.6, 15.7),
            3.0, 3.0, up=(0, 1, 0), seed=rng.randrange(999))

# ---------------------------------------------------------------- bell tower
TW, TB, TT = 5.6, 32.0, 57.0   # half-width, base z, top z
kit.box("Tower", (-TW, -TW, TB), (TW, TW, TT), kit.plaster)
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"TowerTrim_{sx}{sy}", (sx * TW, sy * TW, 41.0), (sx * TW, sy * TW, TT + 0.4),
                1.6, 1.6, up=(sx, 0, 0), seed=rng.randrange(999), jitter=0.12, bevel=0.0)
kit.log("TowerSill", (-TW - 0.8, -TW - 0.5, 45.5), (TW + 0.8, -TW - 0.5, 45.3), 1.6, 1.8,
        seed=41, jitter=0.12, bevel=0.0)
kit.log("TowerLintel", (-TW - 0.8, -TW - 0.5, 55.2), (TW + 0.8, -TW - 0.5, 55.4), 1.6, 1.8,
        seed=42, jitter=0.12, bevel=0.0)

# opening with the bell
kit.box("BellHole", (-3.9, -TW - 0.25, 46.0), (3.9, -TW + 1.0, 54.6), dark_in, bevel=1.0,
        outline=False)
kit.lathe("Bell", [(1.15, 0.0), (2.9, 0.6), (3.4, 2.0), (3.3, 3.2), (2.5, 4.5), (1.3, 5.3),
                   (0.0, 5.6)], center=(0, -TW + 0.7, 46.6), sides=10, mat=mint)

# ---------------------------------------------------------------- spire + finial
spire_body = kit.mat_flat("SpireBody", tsw.B1)
spire_dark = kit.mat_flat("SpireDark", tsw.B0)
hws = [7.2, 5.4, 3.9, 2.4, 1.0]
zs = [TT, TT + 2.4, TT + 4.6, TT + 6.6, TT + 8.4]
prof = [(hws[0] * 1.414, zs[0])]
for k in range(4):
    prof.append(((hws[k + 1] + 0.45) * 1.414, zs[k + 1]))
    if k < 3:
        prof.append((hws[k + 1] * 1.414, zs[k + 1]))
prof.append((0.0, TT + 9.4))
spire = kit.lathe("Spire", prof, sides=4, mats=[spire_body, spire_dark],
                  mat_per_segment=[0, 1, 0, 1, 0, 1, 0, 0])
spire.rotation_euler = (0, 0, math.radians(45))

kit.lathe("Finial", [(0.0, 0.0), (1.2, 0.55), (1.6, 1.6), (1.25, 2.9), (0.55, 4.1), (0.0, 5.0)],
          center=(0, 0, TT + 9.0), sides=8, mat=mint)

kit.finalize(__file__, "Monastery", views=("front", "q34"))
