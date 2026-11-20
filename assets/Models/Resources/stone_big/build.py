"""StoneBig (Extra/Resources/Stone_Big.png): largest stone deposit, big boulder mound.

blender -b --factory-startup --python assets/Models/Resources/stone_big/build.py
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
rk.rock(kit, "BaseL", (-12.0, -2.0), (4.6, 3.6, 3.4), seed=2, mats=ga)
rk.rock(kit, "BaseLF", (-5.8, -5.2), (4.3, 3.4, 3.0), seed=7, mats=g)
rk.rock(kit, "BaseRF", (4.4, -5.6), (4.8, 3.6, 3.2), seed=12, mats=ga)
rk.rock(kit, "BaseR", (12.0, -2.4), (4.4, 3.5, 3.2), seed=17, mats=g)
rk.rock(kit, "BaseB", (0.2, 1.8), (5.5, 4.3, 4.0), seed=23, mats=g)
rk.rock(kit, "MidL", (-7.2, 0.6, 5.4), (4.5, 3.6, 3.4), seed=29, mats=g)
rk.rock(kit, "MidR", (6.4, 0.2, 5.6), (4.6, 3.6, 3.4), seed=34, mats=ga)
rk.rock(kit, "TopL", (-3.2, 1.2, 10.6), (4.2, 3.4, 3.2), seed=39, mats=ga)
rk.rock(kit, "TopR", (3.4, 0.8, 10.7), (4.0, 3.3, 3.1), seed=45, mats=g)
rk.rock(kit, "Peak", (0.0, 0.8, 15.6), (4.0, 3.2, 3.2), seed=51, mats=ga)
kit.finalize(__file__, "StoneBig", views=("front", "q34"), tilt=55)
