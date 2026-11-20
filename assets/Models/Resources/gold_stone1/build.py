"""Gold Stone 1 (Terrain/Resources/Gold/Gold Stones/Gold Stone 1.png): smallest
ore deposit, three chunky angular crystals with white glint strips.

blender -b --factory-startup --python assets/Models/Resources/gold_stone1/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~9.4 units wide (32 px)
_res.cluster(
    kit,
    nuggets=[
        {"c": (-0.6, 0, 2.4), "r": (3.0, 2.6, 2.4), "rot": (6, -4, 15), "seed": 7,
         "hi": 1, "hot": 1},
        {"c": (2.9, -0.8, 1.6), "r": (2.0, 1.7, 1.6), "rot": (0, 8, -25), "seed": 11,
         "hot": 1},
        {"c": (-3.3, -1.8, 1.0), "r": (1.4, 1.2, 1.0), "rot": (0, 0, 30), "seed": 15},
    ],
    sparkles=[((0.8, -1.6, 5.6), 2.2)],
)

kit.finalize(__file__, "GoldStone1", views=("front", "q34"), tilt=48)
