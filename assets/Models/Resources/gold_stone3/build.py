"""Gold Stone 3 (Terrain/Resources/Gold/Gold Stones/Gold Stone 3.png): medium ore
deposit, five chunky crystals, two big blocks with a front cluster.

blender -b --factory-startup --python assets/Models/Resources/gold_stone3/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~17 units wide (58 px)
_res.cluster(
    kit,
    nuggets=[
        {"c": (-3.4, 0.4, 3.8), "r": (4.5, 3.8, 3.6), "rot": (6, -6, 14), "seed": 4,
         "hi": 1, "hot": 1},
        {"c": (3.6, -0.2, 3.4), "r": (4.2, 3.6, 3.2), "rot": (-4, 5, -18), "seed": 8,
         "hot": 1},
        {"c": (0.2, -3.6, 2.0), "r": (3.0, 2.5, 2.1), "rot": (0, 0, 28), "seed": 13,
         "hi": 1},
        {"c": (5.8, -3.0, 1.4), "r": (2.2, 1.8, 1.5), "rot": (0, 0, -32), "seed": 15},
        {"c": (-5.9, -2.6, 1.3), "r": (2.0, 1.7, 1.4), "rot": (0, 8, 40), "seed": 19},
    ],
    sparkles=[((-2.4, -3.0, 7.6), 2.6), ((4.2, -2.2, 6.6), 2.2)],
)

kit.finalize(__file__, "GoldStone3", views=("front", "q34"), tilt=48)
