"""Beehive (Extra/Props/beehive.png): straw skep with coil ridges on a wooden table."""
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(14)

bark = cw.bark(kit)
straw = cw.straw_bright(kit)

# low stand, narrower than the skep
TZ = 2.2
kit.box("StandTop", (-4.6, -3.4, TZ), (4.6, 3.4, TZ + 0.9), bark, tex_px=(32, 64))
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"Leg{sx}{sy}", (sx * 4.0, sy * 2.6, 0), (sx * 3.3, sy * 2.1, TZ + 0.2),
                1.6, 1.6, seed=rng.randrange(999), jitter=0.12, bevel=0.4, mat=bark)

# skep: stacked coils as a bumpy lathe profile
coils = [(4.1, 0.0, 1.7), (4.65, 1.7, 3.3), (4.3, 3.3, 4.6), (3.5, 4.6, 5.7), (2.4, 5.7, 6.5)]
profile = [(2.9, 0.0)]
for r, z0, z1 in coils:
    profile += [(r, z0 + 0.3), (r, z1 - 0.25), (r - 0.8, z1)]
profile += [(1.2, 6.9), (0.0, 7.1)]
hive = kit.lathe("Skep", [(r, z + TZ + 1.2) for r, z in profile], sides=14, mat=straw,
                 tex_px=(64, 32))

# top knob
kit.lathe("Knob", [(0.01, 0), (0.85, 0.3), (1.05, 0.9), (0.7, 1.5), (0.0, 1.75)],
          center=(0, 0, TZ + 7.85), sides=10, mat=straw)

# dark entrance arch at the front of the bottom coil
hole = kit.mat_flat("Hole", (47, 45, 49))
EZ = TZ + 1.5
kit.prism("Entrance", [(-1.1, EZ), (1.1, EZ), (1.1, EZ + 1.1), (0.55, EZ + 1.75),
                       (-0.55, EZ + 1.75), (-1.1, EZ + 1.1)],
          -5.0, -3.0, hole, axis="y", outline=False)

kit.finalize(__file__, "beehive", views=("front", "q34"))
