"""Rowboat (Extra/Props/boat.png): dark hull, pale gunwale rim, two plank seats."""
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

hull_dark = kit.mat_tex("HullDark", kit.tex_grain(
    "hull_dark", cw.WD2, [cw.WD0, cw.WM, cw.WD1], n=26, seed=23))
rim = kit.mat_tex("Gunwale", kit.tex_grain(
    "gunwale", (213, 170, 96), [(229, 190, 118), (180, 129, 80), (204, 146, 87)], n=20, seed=24))
plank = cw.plank(kit)

# stern (flat transom) -> bow (pointed), lofted trough
stations = [
    (-8.0, 2.7, 3.3, 0.7),
    (-5.0, 3.4, 2.9, 0.25),
    (0.0, 3.65, 2.8, 0.0),
    (4.0, 3.35, 3.0, 0.2),
    (7.0, 2.3, 3.6, 0.8),
    (9.0, 0.65, 4.3, 2.4),
]
cw.hull(kit, "Hull", stations, [hull_dark, rim], thick=0.9, floor=1.1, cap_mat_index=1)

# seats
for k, yc in enumerate((-2.6, 2.2)):
    kit.box(f"Seat{k}", (-3.0, yc - 0.9, 1.9), (3.0, yc + 0.9, 2.7), plank, tex_px=(32, 64))
# small bow deck
kit.prism("BowDeck", [(-2.3, 5.0), (2.3, 5.0), (0.3, 8.6), (-0.3, 8.6)], 3.0, 3.8, rim, axis="z")
# stern bollard
kit.cyl("Bollard", (-1.6, -6.6, 3.0), (-1.6, -6.8, 4.7), 0.95, sides=8, mat=rim, cap=rim)

kit.finalize(__file__, "boat", views=("q34", "front"))
