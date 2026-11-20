"""Leafy tree 3 (Terrain/Resources/Wood/Trees/Tree3.png frame 0): slim white birch trunk
with a small branch fork, fluffy oval canopy of many small leaf clumps: dark green low,
olive sides, yellow-green and golden puffs on the lit top.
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
kit.cyl("Trunk", (0, 0, 0), (0, 0, 15), 1.5, sides=8, r1=1.1, jitter=0.15, seed=7,
        mat=bark, cap=bark, tex_px=(24, 24))
T.tube(kit, "Branch", ((0, 0, 9), (2.6, 0.4, 12.5), (3.8, 0.5, 15.5)), (0.9, 0.55),
       bark, sides=6, seed=8)

mats = {k: kit.mat_flat(f"Leaf_{k}", c) for k, c in
        (("dark", T.T3_DARK), ("mid", T.T3_MID), ("yg", T.T3_YG), ("hi", T.T3_HI))}
# inner oval mass filling gaps between the surface clumps
kit.blob("Core", (0, 0, 26), (8.0, 6.5, 10.0), mats["mid"], subdiv=2, jitter=0.1, seed=50,
         flatten_bottom=False)
# big lit puffs on top (subdiv 2), small clumps around the sides/bottom (subdiv 1)
big = (
    ("hi", (0.0, -2.0, 36.5), (4.5, 4.0, 3.8), 51),
    ("yg", (-4.5, -1.0, 33.5), (4.2, 3.8, 3.5), 52),
    ("yg", (4.5, -0.5, 33.0), (4.0, 3.5, 3.2), 53),
    ("yg", (0.0, -4.5, 29.0), (4.0, 3.5, 3.2), 54),
)
small = (
    ("mid", (-7.0, 0.0, 28.0), (3.5, 3.0, 3.0), 55),
    ("mid", (7.0, 0.0, 27.5), (3.5, 3.0, 3.0), 56),
    ("mid", (-6.5, -2.0, 22.5), (3.5, 3.0, 3.0), 57),
    ("mid", (6.5, -2.0, 22.0), (3.5, 3.0, 3.0), 58),
    ("yg", (0.0, -5.5, 23.5), (3.5, 3.0, 3.0), 59),
    ("dark", (-4.5, -3.0, 17.0), (3.5, 3.0, 2.8), 60),
    ("dark", (4.5, -3.0, 16.5), (3.5, 3.0, 2.8), 61),
    ("dark", (0.0, -4.0, 14.5), (3.3, 3.0, 2.6), 62),
    ("dark", (-7.0, 1.5, 19.0), (3.2, 2.8, 2.6), 63),
    ("dark", (7.0, 1.5, 18.5), (3.2, 2.8, 2.6), 64),
    ("dark", (0.0, 4.0, 20.0), (3.5, 3.0, 3.0), 65),
    ("hi", (2.0, 3.0, 35.0), (3.0, 2.6, 2.4), 66),
)
for i, (k, c, r, seed) in enumerate(big):
    kit.blob(f"Puff{i}", c, r, mats[k], subdiv=2, jitter=0.14, seed=seed, flatten_bottom=False)
for i, (k, c, r, seed) in enumerate(small):
    kit.blob(f"Clump{i}", c, r, mats[k], subdiv=1, jitter=0.12, seed=seed, flatten_bottom=False)

kit.finalize(__file__, "Tree3", views=("front", "q34"))
