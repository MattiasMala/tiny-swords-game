"""Mine (Extra/Buildings/Mine.png): dark rocky mound, timber-framed entrance, gold ore,
minecart on rails, hanging lantern.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Mine/build.py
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
rng = random.Random(21)
rock = sh.dark_rock(kit)
gold = sh.gold(kit)
wood, wend = sh.rwood(kit), sh.rwood_end(kit)
dark = kit.mat_flat("CaveDark", sh.DARK)
dirt = kit.mat_tex("Dirt", kit.tex_speckle(
    "dirt", (111, 73, 64), [(136, 96, 73), (136, 96, 73), (85, 64, 69), (78, 55, 58)],
    density=0.22, seed=14))
iron = kit.mat_flat("IronDk", sh.IRON_DK, rough=0.7)

# ---- rock mound: dome of chunky faceted boulders, lighter on top
rock_top = sh.dark_rock_top(kit)
dome = [
    # (x, y, z, rx, ry, rz)
    (-15.5, -3.5, 2.6, 7.5, 6.5, 6.5), (15.5, -3.5, 2.4, 7.0, 6.0, 6.0),
    (-18.0, 4.0, 2.0, 6.5, 6.0, 5.4), (18.0, 4.0, 1.8, 6.0, 6.0, 5.2),
    (-12.5, -8.5, 1.6, 5.8, 5.0, 4.6), (12.0, -8.5, 1.8, 5.6, 5.0, 4.8),
    (-14.0, 9.5, 2.2, 7.0, 6.5, 5.8), (14.0, 9.5, 2.2, 7.0, 6.5, 5.8),
    (0.0, 11.5, 3.0, 9.0, 7.5, 7.0),
    (-9.5, -2.5, 8.5, 7.5, 6.5, 6.2), (9.5, -2.0, 8.5, 7.5, 6.5, 6.0),
    (-10.5, 7.0, 9.0, 7.0, 6.5, 6.0), (10.5, 7.0, 9.0, 7.0, 6.5, 6.0),
    (0.0, 4.0, 10.0, 8.5, 8.0, 7.0),
    (-4.5, 0.5, 15.5, 6.5, 5.5, 5.0), (5.0, 2.5, 15.5, 6.0, 5.5, 4.8),
    (0.5, 6.5, 17.5, 6.5, 6.0, 5.2), (0.0, -7.5, 14.8, 8.0, 5.0, 4.5),
]
for i, (x, y, z, r0, r1, r2) in enumerate(dome):
    sh.boulder(kit, f"Rock{i}", (x, y, z), (r0, r1, r2), rock, rock_top,
               jitter=0.17, seed=i * 7 + 3)
# ---- gold veins embedded in the rock face
for i, (x, y, z, r) in enumerate((
        (-10.5, -6.5, 12.5, 1.3), (-14.5, -2.5, 7.5, 1.1), (9.5, -7.0, 13.5, 1.2),
        (14.5, -3.5, 8.0, 1.0), (-5.5, -9.5, 16.5, 1.0), (16.5, -1.0, 11.0, 0.9))):
    kit.blob(f"Vein{i}", (x, y, z), (r, r * 0.8, r * 0.9), gold, subdiv=1,
             jitter=0.25, seed=i * 11)

# ---- timber-framed entrance with dark mouth
EW, EH = 5.6, 11.2   # half-width of opening, lintel height
kit.prism("Mouth", [(-EW - 0.2, 0.2), (EW + 0.2, 0.2), (EW + 0.2, EH + 0.2),
                    (-EW - 0.2, EH + 0.2)], -14.6, -4.0, dark, axis="y", outline=False)
for sx in (-1, 1):
    kit.log(f"EntPost{sx}", (sx * EW, -15.4, 0), (sx * (EW - 0.4), -14.8, EH), 1.9, 2.2,
            mat=wood, end=wend, jitter=0.1, seed=sx + 5)
    kit.log(f"EntPostIn{sx}", (sx * (EW - 1.2), -12.0, 0), (sx * (EW - 1.4), -11.6, EH - 0.6),
            1.6, 1.8, mat=wood, end=wend, jitter=0.1, seed=sx + 7)
kit.log("EntLintelIn", (-EW - 0.4, -12.2, EH - 0.5), (EW + 0.4, -12.2, EH - 0.5), 2.0, 2.0,
        mat=wood, end=wend, jitter=0.1, seed=15)
kit.log("EntLintel", (-EW - 3.0, -15.6, EH + 0.4), (EW + 3.0, -15.2, EH + 0.8), 2.4, 2.6,
        mat=wood, end=wend, jitter=0.12, seed=16)
kit.log("EntCap", (-EW - 1.6, -15.4, EH + 2.4), (EW + 1.6, -15.0, EH + 2.6), 1.8, 1.6,
        mat=wood, end=wend, jitter=0.12, seed=17)

# ---- dirt apron in front of the entrance
apron = sh.irregular_poly(2.5, -17.5, 15.5, 7.2, n=10, seed=9, jitter=0.2)
kit.prism("Apron", apron, 0.02, 0.5, dirt, axis="z")

# ---- rails + minecart (grouped, rotated toward the front right)
rails = kit.group("Rails", location=(6.5, -16.0, 0))
rails.rotation_euler = (0, 0, math.radians(-33))
for sx in (-1, 1):
    kit.box(f"Rail{sx}", (sx * 2.3 - 0.35, -8.0, 0.5), (sx * 2.3 + 0.35, 8.0, 1.1),
            iron, parent=rails)
for i in range(5):
    y = -7.0 + i * 3.5
    kit.log(f"Sleeper{i}", (-3.6, y, 0.25), (3.6, y, 0.25), 1.5, 0.55, mat=wood,
            end=wend, jitter=0.06, bevel=0.2, seed=20 + i, parent=rails)
cart = [(-2.6, -1.7, 0.0), (2.6, -1.7, 0.0), (2.6, 1.7, 0.0), (-2.6, 1.7, 0.0),
        (-3.7, -2.5, 4.0), (3.7, -2.5, 4.0), (3.7, 2.5, 4.0), (-3.7, 2.5, 4.0)]
cfaces = [(3, 2, 1, 0), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
sq = [(0, 0), (1, 0), (1, 1), (0, 1)]
planks = kit.mat_tex("CartWood", kit.tex_planks(
    "cartwood", sh.RWOOD_HI, sh.RWOOD_MID, sh.WOOD_DK, sh.WOOD_DKR, planks=3, size=(24, 24)))
kit.mesh("Cart", cart, cfaces, [planks], uv=[sq[::-1]] + [sq] * 4,
         location=(0, 0, 1.7), parent=rails)
for ex in (-1, 1):
    kit.log(f"CartRim{ex}", (ex * 3.7, -2.6, 5.8), (ex * 3.7, 2.6, 5.8), 0.95, 0.95,
            mat=wood, end=wend, jitter=0.05, bevel=0.2, seed=30 + ex, parent=rails)
for ey in (-1, 1):
    kit.log(f"CartRimY{ey}", (-3.7, ey * 2.6, 5.8), (3.7, ey * 2.6, 5.8), 0.95, 0.95,
            mat=wood, end=wend, jitter=0.05, bevel=0.2, seed=33 + ey, parent=rails)
for i in range(6):
    kit.blob(f"CartGold{i}", (rng.uniform(-2.0, 2.0), rng.uniform(-1.2, 1.2),
                              5.9 + rng.uniform(0, 0.8)), (1.4, 1.2, 1.1), gold,
             subdiv=1, jitter=0.22, seed=50 + i, parent=rails)
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.cyl(f"Wheel{sx}{sy}", (sx * 2.75, sy * 1.7, 1.15), (sx * 1.95, sy * 1.7, 1.15),
                1.15, sides=10, mat=iron, cap=iron, parent=rails)

# ---- gold ore heap at the front left
heap = [(-12.5, -15.5, 1.0, 1.7), (-10.3, -15.9, 1.0, 1.6), (-11.5, -13.9, 1.0, 1.6),
        (-9.2, -14.2, 0.9, 1.4), (-11.4, -15.0, 2.7, 1.35), (-10.0, -14.7, 2.5, 1.25),
        (-10.8, -15.2, 3.9, 1.05), (-13.2, -17.2, 0.6, 1.0), (-8.6, -16.6, 0.6, 0.95)]
for i, (x, y, z, r) in enumerate(heap):
    kit.blob(f"Pile{i}", (x, y, z), (r, r * 0.9, r * 0.85), gold, subdiv=1,
             jitter=0.2, seed=70 + i)

# ---- lantern hanging from a bracket on the right rock
kit.cyl("LanternArm", (13.0, -6.0, 12.0), (15.8, -9.8, 12.6), 0.6, sides=6,
        mat=wood, cap=wend, seed=61)
LX, LY = 15.6, -9.6
kit.cyl("LanternHook", (LX, LY, 12.4), (LX, LY, 10.9), 0.3, sides=6, mat=iron, cap=iron)
kit.cyl("LanternTop", (LX, LY, 10.9), (LX, LY, 10.3), 1.15, r1=1.35, sides=8,
        mat=iron, cap=iron)
kit.fx("candle", (LX, LY, 7.6), height=2.6)
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.box(f"LanternPost{sx}{sy}", (LX + sx * 1.05 - 0.22, LY + sy * 1.05 - 0.22, 7.4),
                (LX + sx * 1.05 + 0.22, LY + sy * 1.05 + 0.22, 10.4), iron, outline=False)
kit.box("LanternBase", (LX - 1.2, LY - 1.2, 7.0), (LX + 1.2, LY + 1.2, 7.6), iron)

# 2D glints on the ore
kit.fx("sparkle", (-10.8, -15.4, 3.2), name="glint_heap")
kit.fx("sparkle", (-10.5, -7.5, 12.9), name="glint_vein")

kit.finalize(__file__, "Mine", views=("q34", "front"))
