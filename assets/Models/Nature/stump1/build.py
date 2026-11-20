"""Stump 1 (Terrain/Resources/Wood/Trees/Stump 1.png): wide brown pine stump with a
pointy root flare and a light growth-ring top."""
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
kit.cyl("Body", (0, 0, 0), (0, 0, 9.0), 5.8, sides=12, r1=5.3, jitter=0.2, seed=11,
        mat=bark, cap=rings, tex_px=(32, 32))
T.roots(kit, bark, spread=8.2, z_start=4.2, n=7, r0=2.2, seed=45)

kit.finalize(__file__, "Stump1", views=("front", "q34"), tilt=47)
