"""Stump 2 (Terrain/Resources/Wood/Trees/Stump 2.png): slightly narrower brown stump,
ragged root skirt, light growth-ring top."""
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, ".."))
import tsw  # noqa: E402
import _trees as T  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = T.stump_bark(kit)
rings = kit.mat_tex("Rings", kit.tex_rings("rings", T.RING_L, T.RING_D, T.BARK_D, size=32))
kit.cyl("Body", (0, 0, 0), (0.7, 0, 8.2), 5.1, sides=11, r1=4.7, jitter=0.2, seed=23,
        mat=bark, cap=rings, tex_px=(32, 32))
T.roots(kit, bark, spread=7.4, z_start=3.8, n=6, r0=2.0, seed=52)

kit.finalize(__file__, "Stump2", views=("front", "q34"), tilt=47)
