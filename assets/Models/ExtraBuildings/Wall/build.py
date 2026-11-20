"""Wall (Extra/Buildings/Wall.png): one palisade segment of sharpened logs on a stone base.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Wall/build.py
"""
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _shared as sh  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(7)
wood, tipm, rope, stone = sh.wood(kit), sh.tip(kit), sh.rope(kit), sh.pale_stone(kit)

W, N, R = 19.0, 5, 1.75
xs = [-W / 2 + (i + 0.5) * W / N for i in range(N)]

# sharpened logs
for i, x in enumerate(xs):
    sh.pointed_post(kit, f"Log{i}", x, 0, 1.0, 20.0 + rng.uniform(-0.5, 0.5), R,
                    tip_h=3.3, mat=wood, tipm=tipm, seed=i * 7 + 1)

# two rope lashings: a rope line through the posts plus a wrap on every post
for k, z in enumerate((9.2, 16.2)):
    kit.cyl(f"RopeLine{k}", (-W / 2 + 0.3, 0, z), (W / 2 - 0.3, 0, z), 0.5,
            sides=8, mat=rope, cap=rope, up=(0, 0, 1), seed=k)
    for i, x in enumerate(xs):
        sh.rope_band(kit, f"Wrap{k}_{i}", (x, 0, z), R + 0.32, 1.1, rope, seed=k * 9 + i)
# rounded stone base
for i in range(10):
    x = -W / 2 + 0.6 + i * (W - 1.2) / 9 + rng.uniform(-0.3, 0.3)
    kit.blob(f"Stone{i}", (x, rng.uniform(-0.5, 0.5), 0.9),
             (2.0 + rng.uniform(-0.2, 0.4), 2.2, 1.6), stone, subdiv=1,
             jitter=0.14, seed=i * 3)
for i in range(6):
    x = -W / 2 + 1.8 + i * (W - 3.6) / 5 + rng.uniform(-0.4, 0.4)
    kit.blob(f"StoneFront{i}", (x, -1.6 + rng.uniform(-0.3, 0.3), 0.6),
             (1.4, 1.2, 1.0), stone, subdiv=1, jitter=0.18, seed=40 + i * 3)

kit.finalize(__file__, "Wall", views=("front", "q34"))
