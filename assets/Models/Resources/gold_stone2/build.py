"""Gold Stone 2 (Terrain/Resources/Gold/Gold Stones/Gold Stone 2.png): small ore
deposit, a tall crystal ringed by three smaller angular chunks.

blender -b --factory-startup --python assets/Models/Resources/gold_stone2/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~10 units wide (33 px)
_res.cluster(
    kit,
    nuggets=[
        {"c": (0, 0.3, 3.2), "r": (3.0, 2.7, 3.1), "rot": (5, -5, 20), "seed": 5,
         "hi": 1, "hot": 1},
        {"c": (-2.7, -1.4, 1.3), "r": (1.8, 1.5, 1.3), "rot": (0, 6, -30), "seed": 9},
        {"c": (2.8, -1.6, 1.4), "r": (1.9, 1.6, 1.4), "rot": (-4, 0, 35), "seed": 12,
         "hot": 1},
        {"c": (0.4, -2.9, 0.9), "r": (1.3, 1.1, 0.9), "seed": 17},
    ],
    sparkles=[((1.4, -1.8, 6.4), 2.2)],
)

kit.finalize(__file__, "GoldStone2", views=("front", "q34"), tilt=48)
