"""Stone3 (Extra/Resources/Stone_3.png): tall stone deposit, pyramid pile of boulders.

blender -b --factory-startup --python assets/Models/Resources/stone3/build.py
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
rk.rock(kit, "BaseL", (-5.8, -1.2), (3.9, 3.2, 3.0), seed=3, mats=ga)
rk.rock(kit, "BaseR", (5.6, -1.4), (3.7, 3.1, 2.9), seed=8, mats=g)
rk.rock(kit, "BaseF", (-0.2, -3.0), (4.0, 3.2, 2.8), seed=15, mats=g)
rk.rock(kit, "MidL", (-3.0, 0.8, 4.6), (3.6, 3.0, 2.9), seed=22, mats=g)
rk.rock(kit, "MidR", (3.1, 0.6, 4.4), (3.5, 2.9, 2.8), seed=28, mats=ga)
rk.rock(kit, "Top", (0.0, 0.4, 9.8), (3.4, 2.8, 2.7), seed=33, mats=g)
kit.finalize(__file__, "Stone3", views=("front", "q34"), tilt=55)
