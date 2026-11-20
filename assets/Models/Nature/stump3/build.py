"""Stump 3 (Terrain/Resources/Wood/Trees/Stump 3.png): tall slim birch stump, white bark
with dark marks, warm tan growth-ring top, small root flare."""
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, ".."))
import tsw  # noqa: E402
import _trees as T  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = T.birch_bark(kit, dashes=18)
rings = kit.mat_tex("Rings", kit.tex_rings("rings", T.BIRCH_RING_L, T.BIRCH_RING_D, T.BIRCH_S, size=24))
kit.cyl("Body", (0, 0, 0), (0.3, 0, 10.0), 3.1, sides=9, r1=2.7, jitter=0.2, seed=31,
        mat=bark, cap=rings, tex_px=(24, 24))
T.roots(kit, bark, spread=4.0, z_start=2.2, n=5, r0=1.1, seed=61)

kit.finalize(__file__, "Stump3", views=("front", "q34"), tilt=50)
