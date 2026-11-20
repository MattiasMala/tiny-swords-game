"""Rock4 (Terrain/Decorations/Rocks/Rock4.png): big multi-lobe teal rock.

blender -b --factory-startup --python assets/Models/Nature/rock4/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rk.build_rock4(kit)
kit.finalize(__file__, "Rock4", views=("front", "q34"), tilt=48)
