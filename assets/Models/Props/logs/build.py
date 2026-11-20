"""Log pile (Extra/Props/logs.png): two logs below, one stacked on top."""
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
rng = random.Random(9)

bark = cw.bark(kit)
rings = cw.rings_gold(kit)

R = 2.75
for k, (xc, zc, y0, y1) in enumerate(((-2.7, R, -6.6, 5.8), (2.7, R, -5.9, 6.4),
                                      (0.0, R + R * 1.68, -6.2, 6.0))):
    kit.cyl(f"Log{k}", (xc + rng.uniform(-0.2, 0.2), y0, zc),
            (xc + rng.uniform(-0.35, 0.35), y1, zc + rng.uniform(-0.1, 0.25)),
            R, sides=11, mat=bark, cap=rings, up=(0, 0, 1), jitter=0.16, seed=k * 5,
            r1=R - rng.uniform(0.1, 0.3))

kit.finalize(__file__, "logs", views=("q34", "front"))
