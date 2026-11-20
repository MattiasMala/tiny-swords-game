"""Signpost (Extra/Props/signpost.png): pole with two arrow boards (right up, left down)."""
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

kit.cyl("Pole", (0.6, 0, 0), (0.2, 0, 16.2), 1.3, sides=10, mat=cw.wood_red(kit),
        cap=cw.rings_warm(kit), jitter=0.1, seed=2, r1=1.15)

orange = cw.wood_orange(kit)


def board(name, poly, tilt):
    poly = [(x, z + x * tilt) for x, z in poly]
    kit.prism(name, poly, -2.3, -1.0, orange, axis="y",
              uv_fn=lambda co: (co.z * 3.2 / 32, co.x * 3.2 / 64))


# top arrow points right, bottom arrow points left
board("ArrowR", [(-5.2, 9.9), (4.4, 9.9), (6.9, 11.7), (4.4, 13.5), (-5.2, 13.5)], 0.05)
board("ArrowL", [(-6.9, 6.8), (-4.4, 5.0), (4.6, 5.0), (4.6, 8.6), (-4.4, 8.6)], -0.06)

nail = kit.mat_flat("Nail", cw.WD0)
for z in (11.0, 12.3):
    kit.cyl(f"NailR{z}", (0.6, -2.5, z), (0.6, -2.1, z), 0.4, sides=8, mat=nail, cap=nail,
            outline=False)
for z in (6.2, 7.5):
    kit.cyl(f"NailL{z}", (0.6, -2.5, z), (0.6, -2.1, z), 0.4, sides=8, mat=nail, cap=nail,
            outline=False)

kit.finalize(__file__, "signpost", views=("front", "q34"))
