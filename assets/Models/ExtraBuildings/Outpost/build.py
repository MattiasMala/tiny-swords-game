"""Outpost (Extra/Buildings/Outpost.png): raised wooden platform on stone footings with
ladder, sharpened palisade ring, crates and a flagpole.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Outpost/build.py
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
rng = random.Random(51)
wood, wend = sh.wood(kit), sh.wood_end(kit)
tipm, rope = sh.tip(kit), sh.rope(kit)
stone = sh.grey_stone(kit)
deck_mat = kit.mat_tex("Deck", kit.tex_planks(
    "deck", sh.WOOD_HI, sh.WOOD_LT, sh.WOOD_MID, sh.WOOD_DK, planks=4, size=(32, 32)))

S = 11.5          # deck half-size
DZ = 13.0         # deck top height

# ---- stone footings + legs + braces
for sx in (-1, 1):
    for sy in (-1, 1):
        x, y = sx * 8.6, sy * 8.6
        kit.lathe(f"Foot{sx}{sy}", [(3.1, 0), (3.6, 1.0), (3.0, 2.2), (3.3, 3.0),
                                    (2.4, 4.0), (0.0, 4.4)], center=(x, y, 0), sides=9,
                  mat=stone, tex_px=(32, 32))
        kit.log(f"Leg{sx}{sy}", (x, y, 3.6), (sx * 7.2, sy * 7.2, DZ - 1.0), 2.6, 2.6,
                mat=wood, end=wend, jitter=0.12, seed=sx * 3 + sy + 5)
# X braces on the front face and the two side faces
for (p0, p1, nm) in (
    ((-8.0, -8.4, 4.0), (7.2, -7.6, DZ - 2.0), "BrF0"),
    ((8.0, -8.4, 4.0), (-7.2, -7.6, DZ - 2.0), "BrF1"),
    ((-8.4, -8.0, 4.0), (-7.6, 7.2, DZ - 2.0), "BrL0"),
    ((-8.4, 8.0, 4.0), (-7.6, -7.2, DZ - 2.0), "BrL1"),
    ((8.4, -8.0, 4.0), (7.6, 7.2, DZ - 2.0), "BrR0"),
    ((8.4, 8.0, 4.0), (7.6, -7.2, DZ - 2.0), "BrR1"),
):
    kit.log(nm, p0, p1, 1.3, 1.3, mat=wood, end=wend, jitter=0.06, seed=hash(nm) % 99)

# ---- deck with rim beams
kit.box("Deck", (-S, -S, DZ - 1.8), (S, S, DZ), deck_mat, uv_fit=(0, 1))
for sy in (-1, 1):
    kit.log(f"RimY{sy}", (-S - 0.6, sy * (S + 0.2), DZ - 1.0), (S + 0.6, sy * (S + 0.2), DZ - 0.8),
            1.6, 2.0, mat=wood, end=wend, jitter=0.1, seed=60 + sy)
for sx in (-1, 1):
    kit.log(f"RimX{sx}", (sx * (S + 0.2), -S - 0.6, DZ - 1.0), (sx * (S + 0.2), S + 0.6, DZ - 0.8),
            1.6, 2.0, mat=wood, end=wend, jitter=0.1, seed=63 + sx)

# ---- palisade ring: tall corners with rope lashings, tall back/sides, low front
def post(nm, x, y, h, r, seed, bands=0):
    sh.pointed_post(kit, nm, x, y, DZ - 0.4, h, r, tip_h=2.4 + r, mat=wood, tipm=tipm,
                    seed=seed)
    for b in range(bands):
        sh.rope_band(kit, nm + f"_B{b}", (x, y, DZ + 1.6 + b * 3.4), r + 0.45, 1.3,
                     rope, seed=seed + b)

for sx in (-1, 1):
    for sy in (-1, 1):
        post(f"Corner{sx}{sy}", sx * (S - 1.3), sy * (S - 1.3), 8.0, 1.9,
             70 + sx + 2 * sy, bands=2)
k = 0
for t in (-7.2, -4.0, -0.8, 2.4, 5.6, 8.4):
    post(f"Back{k}", t, S - 1.2, 6.2 + rng.uniform(-0.5, 0.5), 1.35, 80 + k)
    k += 1
k = 0
for t in (-7.2, -4.0, -0.8, 2.4, 5.6, 8.4):
    post(f"Left{k}", -S + 1.2, t, 5.6 + rng.uniform(-0.6, 0.6), 1.3, 90 + k)
    post(f"Right{k}", S - 1.2, t, 5.6 + rng.uniform(-0.6, 0.6), 1.3, 95 + k)
    k += 1
k = 0
for t in (-6.6, -4.0, 4.0, 6.6):   # low front posts leave the middle open for the ladder
    post(f"Front{k}", t, -S + 1.2, 2.6 + rng.uniform(-0.3, 0.3), 1.3, 100 + k)
    k += 1

# ---- flagpole with ball top on a bolted base plate
kit.cyl("PoleBase", (0, 1.5, DZ), (0, 1.5, DZ + 1.0), 2.1, r1=1.6, sides=10, mat=wood,
        cap=wend, jitter=0.08, seed=110)
for bx in (-1.0, 1.0):
    kit.box(f"Bolt{bx}", (bx - 0.25, 1.5 - 2.0, DZ + 0.3), (bx + 0.25, 1.5 - 1.5, DZ + 0.8),
            kit.mat_flat("BoltIron", sh.IRON_DK), outline=False)
kit.cyl("Pole", (0, 1.5, DZ + 0.8), (0, 1.5, DZ + 19.5), 1.0, sides=9, mat=wood,
        cap=wend, jitter=0.05, seed=111)
kit.lathe("PoleBall", [(0.0, -2.0), (1.4, -1.4), (1.95, 0.0), (1.4, 1.4), (0.0, 2.0)],
          center=(0, 1.5, DZ + 21.3), sides=12, mat=wood)

# ---- crates on the deck
sh.crate(kit, "CrateA", (-4.8, -2.2, DZ), 4.6, rotz=18)
sh.crate(kit, "CrateB", (5.0, 2.8, DZ), 4.0, rotz=-14)

# ---- ladder up the front
LZ0, LZ1 = 0.0, DZ + 1.6
for sx in (-1, 1):
    kit.log(f"LadderRail{sx}", (sx * 2.2, -S - 3.6, LZ0), (sx * 2.2, -S - 0.6, LZ1),
            1.2, 1.2, mat=wood, end=wend, jitter=0.06, seed=120 + sx)
    sh.rope_band(kit, f"LadderRope{sx}", (sx * 2.2, -S - 0.9, DZ + 0.4), 1.6, 1.2,
                 rope, seed=125 + sx)
n = 6
for i in range(n):
    f = (i + 0.5) / n
    z = LZ0 + f * (LZ1 - 1.2 - LZ0)
    y = -S - 3.6 + f * 3.0
    kit.log(f"Rung{i}", (-2.9, y, z), (2.9, y, z), 1.0, 1.0, mat=wood, end=wend,
            jitter=0.05, bevel=0.3, seed=130 + i)

kit.finalize(__file__, "Outpost", views=("q34", "front"))
