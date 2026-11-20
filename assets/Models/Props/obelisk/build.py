"""Obelisk (Extra/Props/obelisk.png): tapering carved sand shaft with pyramid tip
on a two-step base, moss tufts.

blender -b --factory-startup --python assets/Models/Props/obelisk/build.py
"""
import math
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
sand = sk.sand(kit)
sand_d = sk.sand_dark(kit)
carve = sk.carve(kit)
rng = random.Random(3)

# ------------------------------------------------------------ base steps
kit.box("Step0", (-7.0, -5.5, 0.0), (7.0, 5.5, 2.5), sand_d, bevel=0.55, rot=(0, 0, 2))
kit.box("Step1", (-5.6, -4.5, 2.4), (5.6, 4.5, 6.3), sand, bevel=0.5, rot=(0, 0, -2))

# ------------------------------------------------------------ shaft frustum
BX0, BY0, BX1, BY1, SH = 4.2, 3.4, 2.45, 1.95, 15.8
Z0 = 6.0


def quad(hx, hy, z):
    return [(-hx, -hy, z), (hx, -hy, z), (hx, hy, z), (-hx, hy, z)]


def jit(v, k=0.1):
    return tuple(c + rng.uniform(-k, k) for c in v)


sv = ([jit(v) for v in quad(BX0, BY0, 0.0)] +
      [jit(v, 0.06) for v in quad(BX1, BY1, SH)] +
      [jit(v, 0.06) for v in quad(2.8, 2.25, SH + 0.45)] +
      [(0.0, 0.0, SH + 4.1)])
sf = ([[0, 1, 2, 3],
       [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7],
       [4, 5, 9, 8], [5, 6, 10, 9], [6, 7, 11, 10], [7, 4, 8, 11]] +
      [[8, 9, 12], [9, 10, 12], [10, 11, 12], [11, 8, 12]])
kit.mesh("Shaft", sv, sf, sand, location=(0, 0, Z0))
# dark ring where the shaft meets the plinth (the hull cannot outline contact)
kit.box("ShaftContact", (-4.75, -3.95, 6.16), (4.75, 3.95, 6.36), kit.outline_mat,
        outline=False)

# ------------------------------------------------------------ carved glyphs
def fp(x, z):
    """Point just proud of the tapering front face."""
    hy = BY0 - (BY0 - BY1) * (z - Z0) / SH
    return (x, -hy - 0.24, z)


def rune(name, x0, z0, x1, z1):
    sk.bar(kit, name, fp(x0, z0), fp(x1, z1), 1.0, carve, h=0.8)


# double chevron (pointing down) near the top
rune("C0a", -1.8, 20.0, 0, 18.9)
rune("C0b", 0, 18.9, 1.8, 20.0)
rune("C1a", -1.8, 18.0, 0, 16.9)
rune("C1b", 0, 16.9, 1.8, 18.0)
# diamond outline, centre
rune("D0", 0, 14.9, 2.0, 13.0)
rune("D1", 2.0, 13.0, 0, 11.1)
rune("D2", 0, 11.1, -2.0, 13.0)
rune("D3", -2.0, 13.0, 0, 14.9)
# double arch near the bottom
rune("A0l", -2.1, 7.7, -2.1, 9.5)
rune("A0r", 2.1, 7.7, 2.1, 9.5)
rune("A0dl", -2.1, 9.5, -0.8, 10.5)
rune("A0dr", 2.1, 9.5, 0.8, 10.5)
rune("A0t", -0.9, 10.5, 0.9, 10.5)
rune("A1l", -1.0, 7.7, -1.0, 8.7)
rune("A1r", 1.0, 7.7, 1.0, 8.7)
rune("A1dl", -1.0, 8.7, 0, 9.5)
rune("A1dr", 1.0, 8.7, 0, 9.5)

# ------------------------------------------------------------ moss
sk.moss_patch(kit, "MossL", (-6.3, -3.6, 1.6), (2.0, 1.6, 1.3), seed=4)
sk.moss_patch(kit, "MossR", (5.9, -4.4, 0.8), (1.2, 1.0, 0.8), seed=6)

kit.finalize(__file__, "Obelisk", views=("q34", "front"))
