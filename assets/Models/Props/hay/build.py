"""Hay bale (Extra/Props/hay.png): long rectangular golden bale, two thin dark bands.

The long axis lies ~27 deg off the q34 camera's screen-right direction, so the render
shows the bale lying lengthwise with its left end face visible, like the sprite.
"""
import math
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# warm orange-gold straw, sampled from the sprite
GOLD = [(207, 137, 53), (207, 137, 53), (241, 209, 95), (229, 201, 84), (151, 118, 61)]
straw = kit.mat_tex("HayStraw", kit.tex_grain("hay_straw", (220, 170, 70), GOLD, n=46, seed=4))
straw_end = kit.mat_tex("HayStrawEnd", cw.tex_hgrain(
    kit, "hay_straw_end", (220, 170, 70), GOLD, size=(32, 32), n=26, seed=6))

# long axis ~27 deg off the q34 screen-right direction, so the left end face shows (3/4 view)
dx, dy = math.cos(math.radians(62)), math.sin(math.radians(62))
L, W, H = 13.4, 6.6, 6.1
ZC = H / 2 + 0.15
kit.log("Bale", (-L / 2 * dx, -L / 2 * dy, ZC), (L / 2 * dx, L / 2 * dy, ZC), W, H,
        seed=4, jitter=0.15, bevel=0.4, mat=straw, end=straw_end)

# two thin dark bands around the short girth at 1/3 and 2/3 of the length
strap = kit.mat_tex("Strap", kit.tex_grain("strap", (101, 50, 59),
                                           [(141, 72, 72), (78, 55, 58)], n=18, seed=3))
oct_poly = [(-2.9, 0.1), (2.9, 0.1), (3.55, 0.9), (3.55, 5.5),
            (2.9, 6.3), (-2.9, 6.3), (-3.55, 5.5), (-3.55, 0.9)]
for k, t in enumerate((-L / 6, L / 6)):
    band = kit.prism(f"Strap{k}", oct_poly, -0.4, 0.4, strap, axis="y")
    band.rotation_euler = (0, 0, math.radians(-28))
    band.location = (t * dx, t * dy, 0)

kit.finalize(__file__, "hay", views=("q34", "front"))
