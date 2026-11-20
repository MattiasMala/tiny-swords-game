"""Pine tree 2 (Terrain/Resources/Wood/Trees/Tree2.png frame 0): tall slim fir of nine
small feathery drooping-bough tiers, grey-teal base to vivid green crown, dark bough
shadow undersides and a long bent bright tip.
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
kit.cyl("Trunk", (0, 0, 0), (0, 0, 12), 2.9, sides=9, r1=2.0, jitter=0.25, seed=5,
        mat=trunk, cap=trunk)

ladder = (T.OUT, T.P2_DARK, T.P2_TEAL, T.P2_GREEN, T.P2_LIGHT)
mats = [kit.mat_flat(f"Pine{i}", c) for i, c in enumerate(ladder)]
tiers = (
    (13.5, 10.0, 1, 10, 2.8),
    (12.3, 16.0, 1, 10, 2.6),
    (11.1, 22.0, 2, 9, 2.4),
    (9.9, 28.0, 2, 9, 2.2),
    (8.7, 34.0, 3, 9, 2.0),
    (7.5, 40.0, 3, 8, 1.8),
    (6.3, 46.0, 3, 8, 1.6),
    (5.1, 51.5, 4, 7, 1.4),
    (4.0, 57.0, 4, 7, 1.2),
)
for i, (r, z_rim, ci, lobes, droop) in enumerate(tiers):
    T.pine_tier(kit, f"Tier{i}", r, z_rim, z_rim + 8.5, mats[ci], mats[ci - 1],
                lobes=lobes, seed=31 + i, rot=i * 0.29, droop=droop)

# long bent bright tip
T.tube(kit, "Tip", ((0, 0, 60.0), (0.5, 0, 64.5), (1.8, 0, 69.0)), (1.8, 0.9),
       mats[4], sides=6, seed=41)

kit.finalize(__file__, "Tree2", views=("front", "q34"))
