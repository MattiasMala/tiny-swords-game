"""StoneResource (Extra/Resources/Stone_Resource.png): single cut stone block pickup.

blender -b --factory-startup --python assets/Models/Resources/stone_resource/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "Nature"))
import tsw  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rk.block(kit, "Block", (0, 0), (3.5, 2.5, 1.9), seed=6, bevel=1.1, rot_z=-12)
kit.finalize(__file__, "StoneResource", views=("front", "q34"), tilt=50)
