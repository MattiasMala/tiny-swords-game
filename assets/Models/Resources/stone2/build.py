"""Stone2 (Extra/Resources/Stone_2.png): mid stone deposit, four grey boulders.

blender -b --factory-startup --python assets/Models/Resources/stone2/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "Nature"))
import tsw  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
g, ga = rk.grey_mats(kit), rk.grey_mats(kit, alt=True)
rk.rock(kit, "Top", (0.5, 1.4, 2.4), (4.2, 3.4, 3.2), seed=5, mats=g)
rk.rock(kit, "Left", (-6.2, -0.8), (3.7, 3.0, 2.8), seed=13, mats=ga)
rk.rock(kit, "Right", (6.0, -0.6), (3.5, 2.9, 2.7), seed=20, mats=ga)
rk.rock(kit, "Front", (0.2, -3.3), (3.1, 2.5, 2.2), seed=26, mats=g)
kit.finalize(__file__, "Stone2", views=("front", "q34"), tilt=50)
