"""Pine tree 1 (Terrain/Resources/Wood/Trees/Tree1.png frame 0): squat fir of seven small
feathery drooping-bough tiers, lit tops shading dark teal -> bright green, dark bough
shadow undersides, short brown trunk and a bent bright tip.
Strip sway animation is a game-side vertex shader effect; this is the static frame 0."""
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, ".."))
import tsw  # noqa: E402
import _trees as T  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

trunk = kit.mat_flat("Trunk", T.PINE_TRUNK)
kit.cyl("Trunk", (0, 0, 0), (0, 0, 11), 3.0, sides=9, r1=2.2, jitter=0.25, seed=3,
        mat=trunk, cap=trunk)

# colour ladder: underside of each tier is one palette step darker than its lit top
ladder = (T.OUT, T.P1_DARK, T.P1_TEAL, T.P1_GREEN, T.P1_LIGHT)
mats = [kit.mat_flat(f"Pine{i}", c) for i, c in enumerate(ladder)]
tiers = (
    (16.0, 9.0, 1, 10, 3.4),
    (14.0, 14.5, 1, 10, 3.1),
    (12.2, 20.0, 2, 9, 2.8),
    (10.4, 25.5, 2, 9, 2.5),
    (8.6, 31.0, 3, 8, 2.2),
    (6.8, 36.5, 3, 8, 1.9),
    (5.2, 41.5, 4, 7, 1.6),
)
for i, (r, z_rim, ci, lobes, droop) in enumerate(tiers):
    T.pine_tier(kit, f"Tier{i}", r, z_rim, z_rim + 9.5, mats[ci], mats[ci - 1],
                lobes=lobes, seed=11 + i, rot=i * 0.33, droop=droop)

# bent bright tip
T.tube(kit, "Tip", ((0, 0, 47.0), (0.3, 0, 50.5), (1.2, 0, 54.0)), (1.6, 0.8),
       mats[4], sides=6, seed=21)

kit.finalize(__file__, "Tree1", views=("front", "q34"))
