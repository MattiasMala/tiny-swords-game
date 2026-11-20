"""Gold Big (Extra/Resources/Gold_Big.png): tall rounded mound of grey boulders
(three stacked tiers + peak, like the Stone_Big pile) with bright gold veins
running over the boulders and nuggets wedged into the crevices.

blender -b --factory-startup --python assets/Models/Resources/gold_big/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "..", "Nature"))
import tsw  # noqa: E402
import _res  # noqa: E402
import _rocks as rk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
g, ga = rk.grey_mats(kit), rk.grey_mats(kit, alt=True)

# boulder mound ~36 units wide, peak ~19 high (sprite 134x108 px)
rk.rock(kit, "BaseL", (-12.5, -2.5), (4.8, 3.8, 3.5), seed=2, mats=ga)
rk.rock(kit, "BaseLF", (-6.2, -5.8), (4.5, 3.5, 3.2), seed=7, mats=g)
rk.rock(kit, "BaseRF", (4.8, -6.0), (4.9, 3.7, 3.3), seed=12, mats=ga)
rk.rock(kit, "BaseR", (12.2, -2.8), (4.6, 3.6, 3.3), seed=17, mats=g)
rk.rock(kit, "BaseB", (0.4, 2.2), (5.8, 4.5, 4.2), seed=23, mats=g, subdiv=1)
rk.rock(kit, "MidL", (-7.4, -1.4, 5.4), (4.7, 4.0, 3.6), seed=29, mats=g)
rk.rock(kit, "MidC", (0.2, -2.8, 5.2), (4.4, 3.6, 3.3), seed=31, mats=ga)
rk.rock(kit, "MidR", (7.2, 0.0, 5.8), (4.8, 3.7, 3.5), seed=34, mats=ga)
rk.rock(kit, "TopL", (-3.4, 0.2, 10.8), (4.3, 3.5, 3.3), seed=39, mats=ga)
rk.rock(kit, "TopR", (3.6, 0.0, 11.0), (4.1, 3.4, 3.2), seed=45, mats=g)
rk.rock(kit, "Peak", (0.0, 0.2, 15.9), (4.1, 3.3, 3.3), seed=51, mats=ga)

# gold nuggets wedged into the crevices between boulders
gmats = _res.gold_mats(kit)
_res.nugget(kit, "Gold0", (-0.6, -7.0, 1.6), (2.4, 2.0, 1.8), seed=21, hi=1, mats=gmats)
_res.nugget(kit, "Gold1", (5.4, -3.6, 8.6), (2.2, 1.8, 1.6), seed=23, hi=1, mats=gmats)
_res.nugget(kit, "Gold2", (-8.2, -4.8, 3.2), (1.4, 1.2, 1.1), seed=25, kind="sphere",
            mats=gmats)

# gold veins draped down the front of the mound, half-sunk into the boulders
vein = kit.mat_flat("GBVein", _res.GOLD_VEIN, emission=0.35)
paths = [
    [(0.6, -1.6, 17.8), (1.8, -2.4, 14.2), (0.5, -2.6, 11.4), (2.4, -4.8, 7.8),
     (1.2, -6.6, 4.4), (3.2, -8.2, 1.2)],
    [(0.5, -2.6, 11.4), (-2.8, -3.6, 8.4), (-1.8, -6.4, 4.4), (-4.4, -8.0, 1.2)],
    [(1.8, -2.4, 14.2), (6.0, -2.6, 9.4), (7.8, -6.0, 3.8)],
]
k = 0
for path in paths:
    for p0, p1 in zip(path, path[1:]):
        kit.log(f"Vein{k}", p0, p1, 1.4, 0.6, mat=vein, end=vein, jitter=0.06,
                bevel=0.0, outline=False)
        k += 1

kit.fx("sparkle", (-2.0, -3.4, 18.6), height=2.8)
kit.fx("sparkle", (6.5, -4.5, 10.4), height=2.6)
kit.fx("sparkle", (-7.5, -6.0, 4.6), height=2.2)

kit.finalize(__file__, "GoldBig", views=("front", "q34"), tilt=55)
