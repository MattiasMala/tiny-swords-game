"""WaterRock3 (Terrain/Decorations/Rocks in the Water/Water Rocks_03.png, frame 0):
Rock3 sunk into the water (base below z=0). The animated foam ring of the sprite
strip is an in-game water effect, not geometry.

blender -b --factory-startup --python assets/Models/Nature/water_rock3/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rk.build_rock3(kit, sink=1.0, wet_z=0.5)
kit.finalize(__file__, "WaterRock3", views=("front", "q34"), tilt=48)
