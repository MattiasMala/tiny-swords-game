"""Fence (Extra/Props/fence.png): two round posts, two round rails, iron studs."""
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(6)

bark = cw.bark(kit)
rings = cw.rings_gold(kit)

for k, px in enumerate((-7.2, 7.2)):
    kit.cyl(f"Post{k}", (px, 0, 0), (px + rng.uniform(-0.3, 0.3), 0, 11.3), 1.75,
            sides=10, mat=bark, cap=rings, jitter=0.12, seed=k * 7, r1=1.6)
for k, zr in enumerate((3.5, 7.7)):
    kit.cyl(f"Rail{k}", (-9.6, 1.2, zr), (9.6, 1.2, zr + rng.uniform(-0.25, 0.25)), 1.25,
            sides=9, mat=bark, cap=rings, up=(0, 1, 0), jitter=0.1, seed=10 + k)

iron = cw.iron(kit)
for px in (-7.2, 7.2):
    for zr in (3.6, 7.8):
        kit.cyl(f"Stud{px}{zr}", (px, -1.85, zr), (px, -1.35, zr), 0.55, sides=8,
                mat=iron, cap=iron)

kit.finalize(__file__, "fence", views=("front", "q34"))
