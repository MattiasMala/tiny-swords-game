"""Chest (Extra/Props/chest.png): plank box, domed lid, iron straps, lock plate."""
import math
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

W, D, BH = 6.6, 4.0, 5.5     # half-width, half-depth, body height
planks = cw.hplanks(kit)
iron = cw.iron(kit)

kit.box("Body", (-W, -D, 0), (W, D, BH), planks, tex_px=(32, 24))

# domed lid
arc = [(D * math.cos(a), BH + 0.5 + 2.9 * math.sin(a))
       for a in [math.pi * i / 10 for i in range(11)]]
lid_poly = [(-D, BH), (D, BH), (D, BH + 0.5)] + arc[1:-1] + [(-D, BH + 0.5)]
kit.prism("Lid", lid_poly, -W, W, planks, axis="x", tex_px=(32, 24))

# iron straps wrapping body + lid
sarc = [((D + 0.3) * math.cos(a), BH + 0.5 + 3.2 * math.sin(a))
        for a in [math.pi * i / 10 for i in range(11)]]
strap_poly = [(-D - 0.3, 0), (D + 0.3, 0), (D + 0.3, BH + 0.5)] + sarc[1:-1] + [(-D - 0.3, BH + 0.5)]
for sx in (-1, 1):
    kit.prism(f"Strap{sx}", strap_poly, sx * 3.6 - 0.55, sx * 3.6 + 0.55, iron, axis="x")

# iron corner feet
for sx in (-1, 1):
    xa, xb = sorted((sx * (W + 0.3), sx * (W - 1.6)))
    kit.box(f"Foot{sx}", (xa, -D - 0.3, 0), (xb, D + 0.3, 1.7), iron)

# lock plate + keyhole
kit.box("Lock", (-1.6, -D - 0.6, 3.6), (1.6, -D + 0.5, 6.4), iron, bevel=0.3)
kit.box("Keyhole", (-0.4, -D - 0.75, 4.4), (0.4, -D - 0.5, 5.4),
        kit.mat_flat("KeyDark", cw.IRODK), outline=False)

kit.finalize(__file__, "chest", views=("front", "q34"))
