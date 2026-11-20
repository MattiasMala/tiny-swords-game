"""Stone circle (Extra/Props/stone_circle.png): ring of 7 sand standing stones with a
gap at the front, moss caps on a few.

blender -b --factory-startup --python assets/Models/Props/stone_circle/build.py
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
sand = sk.sand(kit)

RX, RY = 11.0, 8.8
# (angle deg from the back centre, r, h, seed, lean): no stone at the exact front
STONES = [
    (0, 3.0, 9.6, 11, 0.0),
    (-45, 2.8, 9.2, 5, -3.0),
    (45, 2.8, 9.0, 7, 3.0),
    (-100, 2.8, 8.8, 13, -4.0),
    (100, 2.8, 8.6, 3, 4.0),
    (-150, 2.7, 8.2, 9, -2.0),
    (150, 2.7, 8.4, 17, 2.0),
]
tops = {}
for ang, r, h, seed, lean in STONES:
    a = math.radians(ang)
    x, y = RX * math.sin(a), RY * math.cos(a)
    sk.standing_stone(kit, f"Stone{ang}", (x, y, 0), r, h, seed=seed, mat=sand, lean=lean)
    tops[ang] = (x, y, h)

# moss caps on three stones + a base tuft
for ang, seed in ((0, 2), (-45, 4)):
    x, y, h = tops[ang]
    sk.moss_patch(kit, f"Moss{ang}", (x - 0.2, y - 0.2, h - 0.3), (1.9, 1.5, 1.0), seed=seed)
x, y, h = tops[-150]
sk.moss_patch(kit, "Moss150", (x - 0.1, y - 0.2, h - 0.4), (1.5, 1.2, 0.9), seed=6)
x, y, _ = tops[-100]
sk.moss_patch(kit, "MossTuft", (x + 1.2, y - 2.2, 0.6), (1.2, 1.0, 0.8), seed=8)

kit.finalize(__file__, "StoneCircle", views=("front", "q34"), tilt=38)
