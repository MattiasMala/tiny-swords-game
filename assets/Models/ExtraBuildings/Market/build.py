"""Market (Extra/Buildings/<Color>/Market.png): open pavilion on stone-footed posts with a
hipped (pyramid) tiled roof, finial with team pennant, striped awnings on all sides, gold
coin sign and produce crates underneath.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Market/build.py -- --color Blue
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
rng = random.Random(77)
wd, en = X.wood(kit), X.endgrain(kit)
grey, plas = X.greystone(kit), X.plaster(kit)

P, PZ = 15.5, 22.0        # post square half-spacing, post top
E, EZ, APEX = 17.2, 22.0, 34.5  # hip roof: eave half-span / eave z / apex z

# posts on stone plinths
for sx in (-1, 1):
    for sy in (-1, 1):
        px, py = sx * P, sy * P
        kit.box(f"Plinth_{sx}{sy}", (px - 2.5, py - 2.5, -0.2), (px + 2.3, py + 2.4, 3.6),
                grey, bevel=0.7)
        kit.log(f"Post_{sx}{sy}", (px + rng.uniform(-0.3, 0.3), py + rng.uniform(-0.3, 0.3), 3.2),
                (px, py, PZ + 0.5), 3.4, 3.4, up=(0, 1, 0), mat=wd, end=en,
                roll=math.radians(rng.uniform(-5, 5)), seed=rng.randrange(999))

# perimeter eave beams on all four sides
for (dx, dy), fn in (((0, -1), "F"), ((-1, 0), "W"), ((1, 0), "E"), ((0, 1), "B")):
    def w(u, d, z):
        return (u * -dy + dx * d, u * dx + dy * d, z) if dx else (u, dy * d, z)
    kit.log(f"EaveBeam_{fn}", w(-P - 2.4, 17.0, 21.3), w(P + 2.4, 17.0, 21.0), 3.0, 3.0,
            mat=wd, end=en, seed=rng.randrange(999), jitter=0.12, bevel=0.5)

# hipped pyramid roof: 4 tiled slopes, flat dark ceiling underneath, hip rafters
S = math.hypot(E, APEX - EZ)
verts = [(-E, -E, EZ), (E, -E, EZ), (E, E, EZ), (-E, E, EZ), (0, 0, APEX)]
faces = [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4), (3, 2, 1, 0)]
slope_uv = [(0, 0), (2 * E / 5, 0), (E / 5, S / 5)]
kit.mesh("HipRoof", verts, faces, [X.tile(kit), kit.mat_flat("Ceiling", (120, 104, 88))],
         uv=[slope_uv, slope_uv, slope_uv, slope_uv, None], face_mats=[0, 0, 0, 0, 1])
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"HipRafter_{sx}{sy}", (sx * (E + 1.4), sy * (E + 1.4), EZ - 0.8),
                (sx * 0.6, sy * 0.6, APEX + 0.9), 3.0, 3.0, up=(sx, sy, 0.3), mat=wd, end=en,
                roll=math.radians(rng.uniform(-4, 4)), seed=rng.randrange(999))

# finial on the apex: stone block, post, carved tip and the team flag
kit.box("FinialBase", (-2.2, -2.2, APEX - 1.1), (2.2, 2.2, APEX + 2.9), grey, bevel=0.5)
kit.cyl("FinialPost", (0, 0, APEX + 2.5), (0, 0, APEX + 7.9), 1.05, sides=8, mat=wd, cap=en)
kit.lathe("FinialTip", [(0, 0), (1.5, 0.3), (1.8, 1.1), (1.0, 1.9), (0.6, 2.5), (1.2, 3.2),
                        (0.6, 3.9), (0, 5.0)], center=(0, 0, APEX + 7.3), sides=8,
          mat=kit.mat_flat("FinialM", X.PLASTER))
fz = APEX + 9.3
kit.prism("Flag", [(0.9, fz + 1.1), (6.4, fz + 2.0), (5.1, fz + 0.75), (6.4, fz - 0.5),
                   (0.9, fz - 0.1)], -0.25, 0.25, kit.mat_flat("FlagM", X.TEAM))

# gold coin sign hanging from the front awning valance on team-coloured straps
for sx in (-1, 1):
    kit.box(f"SignStrap{sx}", (sx * 2.0 - 0.6, -25.6, 11.3), (sx * 2.0 + 0.6, -24.8, 13.8),
            kit.mat_flat("SignStrapM", X.TEAM), bevel=0.25)
kit.box("SignBoard", (-4.0, -25.8, 6.8), (4.0, -24.8, 11.8), wd, bevel=0.6)
gold = kit.mat_flat("CoinM", (213, 170, 96))
kit.cyl("Coin", (0, -25.6, 9.3), (0, -26.4, 9.3), 2.0, sides=10, mat=gold,
        cap=kit.mat_flat("CoinL", (232, 206, 145)))

# striped awnings on all four sides
aw = kit._canvas(36, 16, X.PLASTER)
for xx in range(36):
    if (xx // 6) % 2:
        aw[:, xx, :3] = kit.c(X.TEAM)
        if xx % 6 == 0:
            aw[:, xx, :3] = kit.c(X.TEAM_D)
    elif xx % 6 == 0:
        aw[:, xx, :3] = kit.c(X.PLASTER_D)
awn = kit.mat_tex("Awning", kit.image("awning", aw))
SL, TH = 5.2, 0.5
GAM = {"F": 0.0, "W": -90.0, "E": 90.0, "B": 180.0}
for (dx, dy), fn in (((0, -1), "F"), ((-1, 0), "W"), ((1, 0), "E"), ((0, 1), "B")):
    g = kit.group(f"Awn_{fn}", location=(20.1 * dx, 20.1 * dy, 15.8))
    g.rotation_euler = (math.radians(20), 0, math.radians(GAM[fn]))
    kit.box(f"AwnTop_{fn}", (-18, -SL, -TH), (18, SL, TH), awn, uv_fit=(0, 1), parent=g)
    kit.box(f"AwnVal_{fn}", (-18, -SL - 0.5, -3.4), (18, -SL + 0.2, -0.2), awn, uv_fit=(0, 2),
            parent=g)

# produce crates, sacks and pots under the canopy
apple = kit.mat_flat("Apple", (204, 80, 80))
apple_l = kit.mat_flat("AppleL", (222, 84, 84))
pear = kit.mat_flat("Pear", (213, 204, 69))
carrot = kit.mat_flat("Carrot", (224, 122, 53))
green = kit.mat_flat("Greens", (125, 161, 71))
green_l = kit.mat_flat("GreensL", (163, 191, 80))
beet = kit.mat_flat("Beet", (164, 111, 134))

g, fill = X.crate(kit, "CrateA", -10.5, -19.0, 7.2, 5.6, 4.6, rng, rot=math.radians(6))
for k in range(5):
    kit.blob(f"AppleF{k}", (-2.2 + (k % 3) * 2.2, -1.3 + (k // 3) * 2.4, fill + 0.6),
             (1.25, 1.25, 1.15), apple if k % 2 else apple_l, jitter=0.06, seed=k, parent=g)
g, fill = X.crate(kit, "CrateP", 0.6, -20.5, 6.8, 5.2, 4.2, rng, rot=math.radians(-4))
for k in range(4):
    kit.blob(f"PearF{k}", (-1.6 + (k % 2) * 3.0, -1.2 + (k // 2) * 2.4, fill + 0.7),
             (1.15, 1.15, 1.45), pear, jitter=0.07, seed=k + 9, parent=g)
g, fill = X.crate(kit, "CrateC", 10.8, -18.6, 7.0, 5.4, 4.4, rng, rot=math.radians(10))
for k in range(4):
    cx, cy = -2.0 + (k % 2) * 2.4, -1.2 + (k // 2) * 2.2
    kit.cyl(f"CarrotF{k}", (cx - 1.6, cy, fill + 0.8), (cx + 1.8, cy, fill + 0.5), 0.95,
            sides=6, r1=0.15, mat=carrot, cap=carrot, up=(0, 0, 1), parent=g)
    kit.blob(f"CarrotT{k}", (cx - 2.0, cy, fill + 1.1), (0.7, 0.7, 0.8), green, jitter=0.2,
             seed=k + 3, parent=g)
g, fill = X.crate(kit, "CrateG", 17.4, -13.2, 6.4, 5.2, 4.2, rng, rot=math.radians(32))
for k in range(4):
    kit.blob(f"GreenF{k}", (-1.5 + (k % 2) * 3.0, -1.2 + (k // 2) * 2.4, fill + 0.8),
             (1.35, 1.35, 1.1), green_l if k % 2 else green, jitter=0.12, seed=k + 5, parent=g)
g, fill = X.crate(kit, "CrateB", -17.0, -13.6, 6.0, 5.0, 4.0, rng, rot=math.radians(-28))
for k in range(4):
    kit.blob(f"BeetF{k}", (-1.4 + (k % 2) * 2.8, -1.1 + (k // 2) * 2.2, fill + 0.7),
             (1.1, 1.1, 1.0), beet, jitter=0.08, seed=k + 11, parent=g)

sack = kit.mat_flat("Sack", (214, 182, 165))
for k, (sx, sy, s) in enumerate(((-4.4, -14.6, 1.0), (-1.2, -13.4, 0.85))):
    kit.lathe(f"Sack{k}", [(0, 0), (2.0 * s, 0), (2.3 * s, 1.2 * s), (2.1 * s, 2.6 * s),
                           (1.4 * s, 3.4 * s), (0.9 * s, 3.8 * s), (1.3 * s, 4.3 * s),
                           (0.9 * s, 4.6 * s), (0, 4.8 * s)], center=(sx, sy, 0), sides=8,
              mat=sack)
kit.lathe("JugBlue", [(0, 0), (1.6, 0), (2.2, 1.0), (2.4, 2.4), (1.8, 3.6), (1.1, 4.0),
                      (1.3, 4.6), (1.8, 4.8), (0, 4.9)], center=(5.6, -14.8, 0), sides=8,
          mat=kit.mat_flat("JugM", X.TEAM))
kit.lathe("PotClay", [(0, 0), (1.5, 0), (2.0, 0.9), (2.1, 2.0), (1.5, 3.0), (1.0, 3.3), (0, 3.4)],
          center=(9.0, -13.6, 0), sides=8, mat=kit.mat_flat("PotM", X.RWOOD))

kit.finalize(__file__, "Market", views=("q15", "front"), tilt=64)
