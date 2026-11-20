"""Gold Stone 6 (Terrain/Resources/Gold/Gold Stones/Gold Stone 6.png): biggest ore
deposit, seven chunky crystals in a wide two-tier mound.

blender -b --factory-startup --python assets/Models/Resources/gold_stone6/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~27 units wide (92x81 px)
_res.cluster(
    kit,
    nuggets=[
        {"c": (-9.4, -2.4, 2.8), "r": (3.8, 3.2, 2.9), "rot": (4, -4, 12), "seed": 2},
        {"c": (-3.2, -4.8, 2.6), "r": (3.6, 3.0, 2.7), "rot": (0, 0, -24), "seed": 4,
         "hi": 1},
        {"c": (3.4, -4.6, 2.7), "r": (3.7, 3.1, 2.8), "rot": (0, 5, 30), "seed": 6,
         "hot": 1},
        {"c": (9.2, -2.6, 2.9), "r": (3.9, 3.3, 3.0), "rot": (-5, 0, -14), "seed": 8},
        {"c": (1.6, 3.4, 3.8), "r": (5.4, 4.4, 4.2), "seed": 10},          # back filler
        {"c": (-3.6, -0.4, 7.4), "r": (4.2, 3.6, 3.3), "rot": (7, -5, 18), "seed": 12,
         "hi": 1, "hot": 1},
        {"c": (3.2, -0.2, 7.6), "r": (4.4, 3.7, 3.5), "rot": (-6, 5, -20), "seed": 14,
         "hot": 1},
    ],
    sparkles=[((-4.0, -3.0, 10.8), 2.8), ((5.0, -2.6, 10.6), 2.6), ((-9.0, -5.0, 4.6), 2.2)],
)

kit.finalize(__file__, "GoldStone6", views=("front", "q34"), tilt=48)
