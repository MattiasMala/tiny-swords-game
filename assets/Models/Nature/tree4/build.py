"""Leafy tree 4 (Terrain/Resources/Wood/Trees/Tree4.png frame 0): autumn birch, slim white
trunk with a branch fork, fluffy oval canopy of many small clumps: olive-dark low,
orange sides, amber upper and bright yellow lit top.
Strip sway animation is a game-side vertex shader effect; this is the static frame 0."""
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, ".."))
import tsw  # noqa: E402
import _trees as T  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = T.birch_bark(kit)
kit.cyl("Trunk", (0, 0, 0), (0, 0, 13), 1.4, sides=8, r1=1.0, jitter=0.15, seed=17,
        mat=bark, cap=bark, tex_px=(24, 24))
T.tube(kit, "Branch", ((0, 0, 8), (-2.2, 0.3, 11.0), (-3.4, 0.4, 13.5)), (0.85, 0.5),
       bark, sides=6, seed=18)

mats = {k: kit.mat_flat(f"Leaf_{k}", c) for k, c in
        (("dark", T.T4_DARK), ("or", T.T4_OR), ("am", T.T4_AM), ("hi", T.T4_HI))}
kit.blob("Core", (0, 0, 22), (7.5, 6.0, 8.5), mats["or"], subdiv=2, jitter=0.1, seed=70,
         flatten_bottom=False)
big = (
    ("hi", (0.0, -1.5, 30.5), (4.2, 3.8, 3.5), 71),
    ("am", (-4.0, -1.0, 28.0), (4.0, 3.5, 3.2), 72),
    ("am", (4.0, -0.5, 27.5), (3.8, 3.4, 3.0), 73),
    ("am", (0.0, -4.0, 24.5), (3.8, 3.4, 3.0), 74),
)
small = (
    ("or", (-6.5, 0.0, 23.5), (3.4, 3.0, 2.8), 75),
    ("or", (6.5, 0.0, 23.0), (3.4, 3.0, 2.8), 76),
    ("or", (-6.0, -2.0, 19.0), (3.3, 2.9, 2.7), 77),
    ("or", (6.0, -2.0, 18.5), (3.3, 2.9, 2.7), 78),
    ("or", (0.0, -5.0, 19.5), (3.4, 3.0, 2.8), 79),
    ("dark", (-4.0, -2.5, 14.5), (3.3, 2.9, 2.6), 80),
    ("dark", (4.0, -2.5, 14.0), (3.3, 2.9, 2.6), 81),
    ("dark", (0.0, -3.5, 12.5), (3.1, 2.8, 2.4), 82),
    ("dark", (-6.0, 1.5, 16.0), (3.1, 2.8, 2.5), 83),
    ("dark", (6.0, 1.5, 15.5), (3.1, 2.8, 2.5), 84),
    ("dark", (0.0, 3.5, 16.5), (3.4, 3.0, 2.8), 85),
    ("hi", (1.8, 2.5, 29.5), (2.8, 2.5, 2.2), 86),
)
for i, (k, c, r, seed) in enumerate(big):
    kit.blob(f"Puff{i}", c, r, mats[k], subdiv=2, jitter=0.14, seed=seed, flatten_bottom=False)
for i, (k, c, r, seed) in enumerate(small):
    kit.blob(f"Clump{i}", c, r, mats[k], subdiv=1, jitter=0.12, seed=seed, flatten_bottom=False)

kit.finalize(__file__, "Tree4", views=("front", "q34"))
