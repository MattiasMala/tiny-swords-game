"""Shrine (Extra/Props/shrine.png): stone pedestal, wooden gabled house with a candle niche."""
import math
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(5)
GREY = sk.grey(kit)
WOOD = sk.wood(kit)
WEND = sk.wood_end(kit)

# stone pedestal
kit.box("Ped0", (-9.0, -6.5, 0.0), (9.0, 6.5, 3.2), GREY, bevel=0.7)
kit.box("Ped1", (-7.6, -5.6, 3.2), (7.6, 5.6, 6.2), GREY, bevel=0.7)
def moss(name, center, radii, seed):
    kit.blob(name, center, radii, sk.moss(kit), subdiv=1, jitter=0.18, seed=seed,
             flatten_bottom=True)


moss("MossPed0", (-6.6, -4.6, 6.35), (2.2, 1.6, 1.1), seed=2)
moss("MossPed1", (6.0, -5.0, 3.45), (1.9, 1.5, 1.0), seed=7)

# wooden gabled house
HW, HD, WZ, RISE = 6.3, 4.0, 14.2, 3.6
roof = kit.GableRoof(HW, WZ, RISE, -HD, HD, overhang=1.8)
kit.prism("Walls", [(-HW, 6.2), (HW, 6.2), (HW, WZ), (0, roof.apex), (-HW, WZ)],
          -HD, HD, WOOD)
for sx, xn in ((-1, "W"), (1, "E")):
    for sy, yn in ((-1, "F"), (1, "B")):
        kit.log(f"Post_{xn}{yn}", (sx * (HW + 0.5 + rng.uniform(0.3, 0.7)), sy * (HD + 0.4), 6.0),
                (sx * (HW + 0.4), sy * (HD + 0.4), WZ + 0.6), 2.3, 2.3, up=(0, 1, 0),
                roll=math.radians(rng.uniform(-5, 5)), mat=WOOD, end=WEND, bevel=0,
                seed=rng.randrange(999))

# red tile roof with barge boards and ridge beam
TILE = sk.red_tile(kit)
kit.roof_tiles(roof, 1, "Roof_E", tile_mat=TILE, margin=2.6)
kit.roof_tiles(roof, -1, "Roof_W", tile_mat=TILE, margin=2.6)
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en in ((-(HD + 2.8), "F"), (HD + 2.8, "B")):
        p0 = roof.point(side, -3.0, yb + rng.uniform(-0.2, 0.2), 2.2)
        p1 = roof.point(side, roof.L + 1.0, yb + rng.uniform(-0.3, 0.3), 1.9)
        kit.log(f"Barge_{en}{sn}", p0, p1, 2.7, 2.7, up=roof.normal(side),
                roll=math.radians(rng.uniform(-4, 4)), mat=WOOD, end=WEND,
                bevel=0 if en == "B" else 0.6, seed=rng.randrange(999))
kit.log("Ridge", (0.2, -(HD + 3.0), roof.apex + 2.1), (-0.2, HD + 3.0, roof.apex + 1.9),
        2.6, 2.6, mat=WOOD, end=WEND, seed=31)
kit.cyl("Peg", (0, -(HD + 3.7), roof.apex + 0.3), (0, -(HD + 2.6), roof.apex + 0.3), 0.9,
        sides=6, up=(0, 0, 1), mat=WOOD, cap=WEND)

# arched niche: dark recessed panel framed by a grey stone arch
RI, RO, SPRING, Z0 = 3.0, 4.1, 4.2, 6.5
kit.arch_ring("NicheFrame", RI, RO, SPRING, -HD - 1.6, -HD, mat=GREY, z=Z0)
panel = [(x, z + Z0) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("NichePanel", panel, -HD - 0.6, -HD - 0.1, kit.mat_flat("Niche", sk.CREV),
          outline=False)
kit.box("Sill", (-4.1, -HD - 1.2, 6.1), (4.1, -HD + 0.3, 6.9), GREY, bevel=0.3)

# candle with 2D flame effect
kit.cyl("Candle", (0, -HD - 0.8, 6.85), (0, -HD - 0.8, 9.9), 1.3, sides=8,
        mat=kit.mat_flat("Candle", sk.CREAM_HI), cap=kit.mat_flat("CandleTop", sk.CREAM_M))
kit.fx("candle", (0, -HD - 0.8, 9.9))

kit.finalize(__file__, "Shrine", views=("front", "q34"))
