"""Rock3 (Terrain/Decorations/Rocks/Rock3.png): flat squashed teal rock.

blender -b --factory-startup --python assets/Models/Nature/rock3/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rk.build_rock3(kit)
kit.finalize(__file__, "Rock3", views=("front", "q34"), tilt=48)
