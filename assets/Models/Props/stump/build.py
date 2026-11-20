"""Stump (Extra/Props/stump.png): wide trunk, golden ring top, root flares, moss."""
import math
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(5)

bark = kit.mat_tex("StumpBark", kit.tex_grain("stump_bark", cw.WM, [cw.WD3, cw.WO, cw.WD1],
                                              n=28, seed=15))
rings = kit.mat_tex("StumpRings", kit.tex_rings("stump_rings", cw.STR3, cw.STR0, cw.WO, size=24))
moss = cw.moss(kit)

kit.cyl("Trunk", (0, 0, 0), (0, 0.3, 6.2), 5.6, sides=14, mat=bark, cap=rings,
        jitter=0.22, seed=2, r1=5.0, tex_px=(32, 32))

# root flares splaying out around the base
for k, ang in enumerate((-150, -105, -60, -15, 55, 125)):
    a = math.radians(ang)
    dx, dy = math.sin(a), -math.cos(a)
    r0 = 4.4
    kit.cyl(f"Root{k}", (dx * r0, dy * r0, 1.9 + rng.uniform(-0.3, 0.3)),
            (dx * (r0 + 3.1), dy * (r0 + 2.6), 0.4), 1.8, sides=8, mat=bark, cap=bark,
            jitter=0.15, seed=k * 3, r1=0.9)

# moss patches
kit.blob("Moss1", (-4.2, -2.6, 2.6), (1.5, 1.1, 1.2), moss, jitter=0.25, seed=21)
kit.blob("Moss2", (3.9, -2.9, 1.6), (1.6, 1.2, 1.1), moss, jitter=0.25, seed=22)
kit.blob("Moss3", (0.6, -4.6, 0.7), (1.2, 0.8, 0.7), moss, jitter=0.25, seed=23)

kit.finalize(__file__, "stump", views=("front", "q34"))
