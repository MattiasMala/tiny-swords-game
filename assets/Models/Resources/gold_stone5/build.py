"""Gold Stone 5 (Terrain/Resources/Gold/Gold Stones/Gold Stone 5.png): big ore
deposit, six chunky crystals stacked into a tall two-tier cluster.

blender -b --factory-startup --python assets/Models/Resources/gold_stone5/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~22 units wide, tall mound (74x80 px)
_res.cluster(
    kit,
    nuggets=[
        {"c": (-5.6, -1.6, 3.2), "r": (4.2, 3.6, 3.4), "rot": (5, -4, 10), "seed": 2,
         "hot": 1},
        {"c": (0.2, -3.4, 3.0), "r": (3.8, 3.2, 3.0), "rot": (0, 0, -22), "seed": 5,
         "hi": 1},
        {"c": (5.8, -1.8, 3.2), "r": (4.0, 3.5, 3.3), "rot": (-4, 5, 18), "seed": 9,
         "hot": 1},
        {"c": (0, 2.8, 4.0), "r": (5.0, 4.2, 4.2), "rot": (0, 0, 8), "seed": 11},
        {"c": (-2.8, 0.6, 8.6), "r": (3.8, 3.3, 3.2), "rot": (8, -6, 24), "seed": 13,
         "hi": 1, "hot": 1},
        {"c": (3.0, 0.8, 8.8), "r": (4.0, 3.4, 3.4), "rot": (-6, 4, -16), "seed": 17,
         "hot": 1},
    ],
    sparkles=[((-3.0, -2.6, 12.2), 2.8), ((3.8, -2.2, 11.8), 2.4), ((0.6, -5.0, 6.2), 2.2)],
)

kit.finalize(__file__, "GoldStone5", views=("front", "q34"), tilt=48)
