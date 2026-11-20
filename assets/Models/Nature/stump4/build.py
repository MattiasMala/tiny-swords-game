"""Stump 4 (Terrain/Resources/Wood/Trees/Stump 4.png): short birch stump, white bark with
dark marks, tan growth-ring top, small root flare."""
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, ".."))
import tsw  # noqa: E402
import _trees as T  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = T.birch_bark(kit, dashes=18, seed=8)
rings = kit.mat_tex("Rings", kit.tex_rings("rings", T.BIRCH_RING_L, T.BIRCH_RING_D, T.BIRCH_S, size=24))
kit.cyl("Body", (0, 0, 0), (-0.3, 0, 7.2), 3.3, sides=9, r1=2.9, jitter=0.2, seed=37,
        mat=bark, cap=rings, tex_px=(24, 24))
T.roots(kit, bark, spread=4.3, z_start=2.0, n=5, r0=1.2, seed=67)

kit.finalize(__file__, "Stump4", views=("front", "q34"), tilt=47)
