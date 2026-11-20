"""Stone1 (Extra/Resources/Stone_1.png): smallest stone deposit, two grey boulders.

blender -b --factory-startup --python assets/Models/Resources/stone1/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "Nature"))
import tsw  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rk.rock(kit, "Back", (2.7, 1.4, 0.8), (3.7, 3.0, 2.9), seed=4, mats=rk.grey_mats(kit, alt=True))
rk.rock(kit, "Front", (-2.9, -1.0), (3.5, 2.9, 2.5), seed=9, mats=rk.grey_mats(kit))
kit.finalize(__file__, "Stone1", views=("front", "q34"), tilt=50)
