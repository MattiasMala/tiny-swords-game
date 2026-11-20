"""Sticks (Extra/Props/sticks.png): small criss-cross pile of thin branches."""
import math
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None, outline_w=0.26)
rng = random.Random(12)

wood = cw.wood_orange(kit)
rings = cw.rings_gold(kit)

sticks = [
    # (cx, cy, yaw deg, length, z)
    (0.6, -0.5, 72, 11.5, 1.6),
    (-0.9, 0.8, 104, 10.5, 0.6),
    (-0.4, -1.6, 50, 8.5, 0.6),
    (0.9, 1.8, 85, 9.0, 0.6),
    (1.8, -0.8, 118, 8.0, 1.0),
    (-2.0, 1.2, 65, 7.0, 0.6),
    (-1.6, -2.6, 95, 6.0, 0.55),
]
for k, (cx, cy, yaw, ln, z) in enumerate(sticks):
    a = math.radians(yaw)
    dx, dy = math.cos(a) * ln / 2, math.sin(a) * ln / 2
    r = rng.uniform(0.5, 0.65)
    kit.cyl(f"Stick{k}", (cx - dx, cy - dy, z), (cx + dx, cy + dy, z + rng.uniform(-0.2, 0.3)),
            r, sides=7, mat=wood, cap=rings, up=(0, 0, 1), jitter=0.08, seed=k * 11,
            r1=r - 0.15)

kit.finalize(__file__, "sticks", views=("q34", "front"))
