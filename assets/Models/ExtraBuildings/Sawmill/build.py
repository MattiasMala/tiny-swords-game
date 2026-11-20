"""Sawmill (Extra/Buildings/Sawmill.png): open timber shed with plank roof, saw bench
with circular blade, log piles and stacked planks.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Sawmill/build.py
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
rng = random.Random(41)
wood, wend = sh.rwood(kit), sh.rwood_end(kit)
stone = sh.pale_stone(kit)
steel = kit.mat_flat("SawSteel", sh.STEEL_MID, rough=0.55)
roof_mat = kit.mat_tex("PlankRoof", kit.tex_planks(
    "plankroof", (204, 146, 87), sh.RWOOD_HI, sh.RWOOD_MID, sh.WOOD_DKR, planks=3, size=(24, 32)))

HW, HD, H, RISE = 10.0, 10.5, 10.0, 7.0
roof = kit.GableRoof(HW, H, RISE, -HD, HD, overhang=2.0)

# ---- posts on pale stone footings, plates, tie beams, mid rails
for sx in (-1, 1):
    for sy in (-1, 1):
        x, y = sx * (HW - 0.6), sy * (HD - 0.8)
        kit.box(f"Foot{sx}{sy}", (x - 1.9, y - 1.9, 0), (x + 1.9, y + 1.9, 2.0),
                stone, bevel=0.55)
        kit.log(f"Post{sx}{sy}", (x + sx * 0.4, y, 2.0), (x, y, H + 0.4), 2.2, 2.2,
                mat=wood, end=wend, jitter=0.1, seed=sx * 3 + sy + 10)
for sx in (-1, 1):   # side plates under the eaves
    kit.log(f"Plate{sx}", (sx * (HW - 0.5), -HD - 1.2, H + 0.6),
            (sx * (HW - 0.5), HD + 1.2, H + 0.8), 1.8, 1.8, mat=wood, end=wend,
            jitter=0.1, seed=20 + sx)
    kit.log(f"SideRail{sx}", (sx * (HW - 0.6), -HD + 0.6, 4.6),
            (sx * (HW - 0.6), HD - 0.6, 4.8), 1.4, 1.6, mat=wood, end=wend,
            jitter=0.08, seed=23 + sx)
for sy, nm in ((-1, "F"), (1, "B")):   # tie beams + king posts + struts (both gables)
    kit.log(f"Tie{nm}", (-HW - 1.0, sy * (HD - 0.8), H + 0.3), (HW + 1.0, sy * (HD - 0.8), H + 0.5),
            1.5, 1.6, mat=wood, end=wend, jitter=0.1, seed=26 + sy)
    kit.log(f"King{nm}", (0, sy * (HD - 0.8), H + 0.5), (0, sy * (HD - 0.8), H + RISE - 0.4),
            1.4, 1.4, mat=wood, end=wend, jitter=0.08, seed=29 + sy)
    for sx in (-1, 1):
        kit.log(f"Strut{nm}{sx}", (sx * 5.6, sy * (HD - 0.8), H + 0.6),
                (sx * 0.9, sy * (HD - 0.8), H + RISE - 1.4), 1.0, 1.0, mat=wood,
                end=wend, jitter=0.05, seed=32 + sx + sy)
kit.log("BackRail", (-HW + 0.6, HD - 0.7, 4.6), (HW - 0.6, HD - 0.7, 4.8), 1.4, 1.6,
        mat=wood, end=wend, jitter=0.08, seed=36)

# ---- plank roof + ridge
sh.plank_slope(kit, roof, 1, "RoofE", roof_mat, margin=1.6)
sh.plank_slope(kit, roof, -1, "RoofW", roof_mat, margin=1.6)
kit.log("Ridge", (0, -HD - 2.6, roof.apex + 1.0), (0, HD + 2.6, roof.apex + 1.2),
        2.0, 1.9, mat=wood, end=wend, jitter=0.1, seed=38)

# ---- saw bench with circular blade and a half-sawn log
BX, BY, BZ = 0.5, -7.5, 4.4
plank = kit.mat_tex("PlankTop", kit.tex_planks(
    "planktop", (204, 146, 87), sh.RWOOD_HI, sh.RWOOD_MID, sh.WOOD_DKR, planks=4, size=(32, 24)))
kit.box("BenchTop", (BX - 5.5, BY - 2.6, BZ - 0.9), (BX + 5.5, BY + 2.6, BZ), plank,
        uv_fit=(0, 1), bevel=0.25)
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"BenchLeg{sx}{sy}", (BX + sx * 4.6, BY + sy * 1.9, 0),
                (BX + sx * 4.2, BY + sy * 1.7, BZ - 0.8), 1.3, 1.3, mat=wood, end=wend,
                jitter=0.06, seed=40 + sx + sy * 2)
saw = kit.part("saw", pivot=(BX + 0.4, BY, BZ + 3.1))
kit.cyl("SawBlade", (0, -0.35, 0), (0, 0.35, 0), 3.4, sides=14,
        mat=kit.mat_flat("SawSteelHi", sh.STEEL_HI),
        cap=kit.mat_flat("SawSteelTop", (184, 193, 195)), parent=saw)
kit.cyl("SawHub", (0, -0.55, 0), (0, 0.55, 0), 0.65, sides=8,
        mat=kit.mat_flat("Hub", sh.IRON_DK), parent=saw)
kit.cyl("SawLog", (BX - 6.5, BY + 1.0, BZ + 1.0), (BX + 5.8, BY + 0.9, BZ + 0.8), 1.5,
        sides=9, mat=wood, cap=wend, jitter=0.1, seed=44)

# ---- log pile under the right bay + big pile outside
def log_row(nm, x0, y, z, n, dx, r=1.7, ln=11.0):
    for i in range(n):
        x = x0 + i * dx
        kit.cyl(f"{nm}{i}", (x, y - ln / 2, z), (x, y + ln / 2 + rng.uniform(-1.2, 0.4), z),
                r + rng.uniform(-0.12, 0.12), sides=9, mat=wood, cap=wend,
                jitter=0.12, seed=rng.randrange(999))

log_row("PileA", 3.6, 4.0, 1.6, 3, 3.5)
log_row("PileB", 5.3, 4.2, 4.3, 2, 3.5)
log_row("PileC", 7.0, 4.4, 7.0, 1, 3.5)
log_row("PileOutA", 14.0, 1.0, 1.6, 3, 3.4, ln=10.0)
log_row("PileOutB", 15.7, 1.2, 4.2, 2, 3.4, ln=10.0)
log_row("PileOutC", 17.4, 1.4, 6.6, 1, 3.4, ln=10.0)

# ---- plank stacks at the front right
for k in range(3):
    w = 7.6 - k * 0.3
    kit.box(f"Planks{k}", (8.0 - w / 2 + rng.uniform(-0.5, 0.5), -14.0 - 1.6,
                           k * 1.1 + 0.02), (8.0 + w / 2, -14.0 + 1.6, k * 1.1 + 1.0),
            plank, uv_fit=(0, 1), rot=(0, 0, 18), bevel=0.2)
kit.finalize(__file__, "Sawmill", views=("q34", "front"))
