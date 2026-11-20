"""Gold Stone 4 (Terrain/Resources/Gold/Gold Stones/Gold Stone 4.png): medium-big
ore deposit, six chunky crystals, broad twin blocks over a scattered base.

blender -b --factory-startup --python assets/Models/Resources/gold_stone4/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~18.5 units wide (63 px)
_res.cluster(
    kit,
    nuggets=[
        {"c": (-3.4, 0.6, 4.2), "r": (4.8, 4.0, 3.8), "rot": (6, -5, -12), "seed": 6,
         "hi": 1, "hot": 1},
        {"c": (4.0, 0.2, 3.8), "r": (4.6, 3.8, 3.4), "rot": (-5, 4, 16), "seed": 10,
         "hot": 1},
        {"c": (0.4, -4.0, 2.2), "r": (3.2, 2.6, 2.3), "rot": (0, 0, -26), "seed": 14,
         "hi": 1},
        {"c": (-6.3, -2.8, 1.4), "r": (2.2, 1.8, 1.5), "rot": (0, 6, 34), "seed": 18},
        {"c": (6.5, -3.2, 1.5), "r": (2.4, 2.0, 1.6), "rot": (0, 0, -40), "seed": 22},
        {"c": (8.6, -0.6, 1.1), "r": (1.6, 1.4, 1.1), "seed": 26},
    ],
    sparkles=[((-1.8, -3.4, 8.4), 2.6), ((5.4, -2.6, 6.8), 2.2)],
)

kit.finalize(__file__, "GoldStone4", views=("front", "q34"), tilt=48)
