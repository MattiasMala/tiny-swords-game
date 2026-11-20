"""Shipwreck (Extra/Props/shipwreck.png): a rowboat split in two, leaning mast, torn sail."""
import math
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

dark = cw.bark_dark(kit)
rim = kit.mat_tex("WreckRim", kit.tex_grain(
    "wreck_rim", (180, 129, 80), [(204, 146, 87), (149, 92, 60), (108, 81, 58)], n=22, seed=25))
sail = cw.sail(kit)
hole = kit.mat_flat("BreakDark", (47, 45, 49))

# one rowboat, broken amidships: bow half toward the front-left, break edge raised
bow = cw.hull(kit, "BowHalf", [
    (-1.5, 3.6, 4.4, 0.6),       # break end, cut high
    (1.5, 3.4, 3.6, 0.2),
    (4.5, 2.6, 4.0, 0.7),
    (7.0, 0.65, 5.2, 2.3),       # raked stem
], [dark, rim, hole], thick=0.9, floor=1.0, cap_mat_index=1)
bow.location = (-0.6, -4.6, 0.5)
bow.rotation_euler = (math.radians(-10), 0, math.radians(208))

# stern half toward the right: same half-boat shape mirrored, raised end outward
stern = cw.hull(kit, "SternHalf", [
    (-1.8, 3.6, 4.4, 0.6),       # break end, cut high
    (1.2, 3.4, 3.6, 0.2),
    (4.0, 2.7, 4.2, 0.8),
    (6.2, 0.7, 5.6, 2.4),        # raked stern post
], [dark, rim, hole], thick=0.9, floor=1.0, cap_mat_index=1)
stern.location = (-0.6, 5.2, 0.4)
stern.rotation_euler = (math.radians(-10), 0, math.radians(-7))

# rib stubs beside the stern break edge
for k, (x, y, h) in enumerate(((1.4, 2.7, 2.0), (0.2, 4.0, 2.4))):
    kit.cyl(f"Rib{k}", (x, y, 3.0), (x + 0.2, y + 0.2, 3.0 + h), 0.6, sides=6, mat=dark,
            cap=dark, jitter=0.08, seed=k * 5, r1=0.35)

kit.log("Mast", (-1.4, -2.6, 0.6), (0.0, -5.2, 20.5), 1.6, 1.6, seed=51, jitter=0.14,
        bevel=0.4, mat=dark)
kit.log("Spar", (1.0, -10.8, 13.6), (-1.0, 0.6, 17.0), 1.15, 1.15, seed=52, jitter=0.12,
        bevel=0.3, mat=dark)

sail_poly = [(-10.6, 13.5), (-8.0, 14.3), (-5.6, 15.0), (-5.2, 11.2), (-6.4, 12.4),
             (-7.0, 9.4), (-8.3, 11.9), (-9.3, 8.6), (-10.1, 12.0), (-10.9, 10.6)]
kit.prism("Sail", sail_poly, 0.7, 1.2, sail, axis="x")

kit.log("Flotsam0", (3.6, -1.4, 0.6), (4.2, 2.2, 0.7), 1.0, 0.8, seed=61, jitter=0.12,
        bevel=0.25, mat=dark)
kit.blob("Debris0", (0.9, 0.5, 0.4), (0.9, 1.2, 0.45), dark, jitter=0.3, seed=62)
kit.blob("Debris1", (5.2, -2.8, 0.35), (0.7, 0.9, 0.4), dark, jitter=0.3, seed=63)

kit.finalize(__file__, "shipwreck", views=("q34", "front"))
