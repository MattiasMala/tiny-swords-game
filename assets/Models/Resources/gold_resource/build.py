"""Gold resource pickup (Terrain/Resources/Gold/Gold Resource/Gold_Resource.png):
small pile of chunky golden crystals with a white shine seam.

blender -b --factory-startup --python assets/Models/Resources/gold_resource/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# ~7 units across in the sprite (24 px / 3.4)
_res.cluster(
    kit,
    nuggets=[
        {"c": (0, -0.3, 2.5), "r": (2.8, 2.5, 2.4), "rot": (8, -6, 18), "seed": 3,
         "hi": 1, "hot": 1},
        {"c": (2.4, -1.0, 1.1), "r": (1.5, 1.3, 1.1), "rot": (0, 4, -20), "seed": 7},
        {"c": (-2.1, 0.9, 1.3), "r": (1.6, 1.4, 1.2), "rot": (-5, 0, 40), "seed": 11},
    ],
    seams=[((-1.0, -2.0, 3.4), (0.6, -2.4, 2.6), 0.35)],
    sparkles=[((1.2, -2.0, 5.0), 2.2)],
)

kit.finalize(__file__, "GoldResource", views=("front", "q34"), tilt=48)
