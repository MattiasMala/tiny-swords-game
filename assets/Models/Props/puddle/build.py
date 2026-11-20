"""Puddle (Extra/Props/puddle.png): flat lobed water shape with a grey mud rim."""
import math
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
import tsw  # noqa: E402

kit = tsw.Kit.from_cli(family=None, outline_w=0.3)

rim_mat = kit.mat_tex("Rim", kit.tex_speckle(
    "rim", (167, 171, 180), [(196, 199, 196), (149, 161, 156), (140, 150, 149), (196, 182, 177)],
    density=0.2, seed=31))
water_mat = kit.mat_tex("Water", kit.tex_speckle(
    "water", (70, 151, 172), [(69, 133, 151)], density=0.06, seed=32))
hi_mat = kit.mat_flat("WaterHi", (99, 183, 186))
hi2_mat = kit.mat_flat("WaterHi2", (139, 216, 200))


def lobes(scale, n=30):
    pts = []
    for i in range(n):
        th = 2 * math.pi * i / n
        r = 7.2 * (1 + 0.2 * math.cos(2 * th + 0.5) + 0.12 * math.cos(3 * th + 2.0))
        pts.append((r * math.cos(th) * scale, r * math.sin(th) * 0.62 * scale))
    return pts


kit.prism("Rim", lobes(1.0), 0.0, 0.55, rim_mat, axis="z")
kit.prism("Water", lobes(0.87), 0.18, 0.78, water_mat, axis="z")
# light sheen patches
for k, (x, y, rx, ry, mat) in enumerate(((-2.6, 1.4, 2.6, 1.2, hi_mat),
                                         (2.8, -0.9, 2.0, 0.9, hi_mat),
                                         (-0.2, -1.8, 1.3, 0.6, hi2_mat),
                                         (4.6, 1.2, 1.1, 0.6, hi2_mat))):
    o = kit.blob(f"Sheen{k}", (x, y, 0.78), (rx, ry, 0.12), mat, subdiv=1,
                 jitter=0.1, seed=40 + k, flatten_bottom=False, outline=False)

kit.finalize(__file__, "Puddle", views=("front", "q34"))
