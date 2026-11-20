"""Open chest (Extra/Props/chest_open.png): lid tipped back, gold heaped inside."""
import math
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(8)

W, D, BH = 5.6, 4.0, 6.0
planks = cw.hplanks(kit)
iron = cw.iron(kit)
gold = cw.gold(kit)

kit.box("Body", (-W, -D, 0), (W, D, BH), planks, tex_px=(32, 24))

# open lid, hinged on the back top edge, tipped back
arc = [(D * math.cos(a) - D, 0.5 + 2.9 * math.sin(a)) for a in [math.pi * i / 10 for i in range(11)]]
lid_poly = [(-2 * D, 0), (0, 0), (0, 0.5)] + arc[1:-1] + [(-2 * D, 0.5)]
lid = kit.prism("Lid", lid_poly, -W, W, planks, axis="x", tex_px=(32, 24))
lid.location = (0, D, BH)
lid.rotation_euler = (math.radians(-152), 0, 0)
# dark interior of the open lid
kit.box("LidInside", (-W + 0.6, -2 * D + 0.6, -0.3), (W - 0.6, -0.6, 0.02),
        kit.mat_flat("LidDark", cw.WD2), outline=False, parent=lid)

# iron straps on the body front/back
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.box(f"Strap{sx}{sy}", (sx * 3.0 - 0.55, sy * (D + 0.3) - 0.3, 0),
                (sx * 3.0 + 0.55, sy * (D + 0.3) + 0.3, BH + 0.2), iron, outline=False)
for sx in (-1, 1):
    xa, xb = sorted((sx * (W + 0.3), sx * (W - 1.5)))
    kit.box(f"Foot{sx}", (xa, -D - 0.3, 0), (xb, D + 0.3, 1.6), iron)

# hasp hanging on the front
kit.box("Lock", (-1.3, -D - 0.55, 3.3), (1.3, -D + 0.4, 5.6), iron, bevel=0.25)

# treasure: domed mound of coins bulging above the rim
RX, RY, RZ = W - 0.5, D - 0.3, 3.1
kit.blob("Heap", (0, 0, BH - 0.9), (RX, RY, RZ), gold, jitter=0.07, seed=5)


def dome_z(x, y):
    t = 1.0 - (x / RX) ** 2 - (y / RY) ** 2
    return BH - 0.9 + RZ * math.sqrt(max(t, 0.0))


coins = [(0.0, 0.0)]
for k in range(7):
    a = 2 * math.pi * k / 7 + 0.4
    coins.append((2.1 * math.cos(a), 1.35 * math.sin(a)))
for k in range(9):
    a = 2 * math.pi * k / 9
    coins.append((3.9 * math.cos(a), 2.6 * math.sin(a)))
for k, (x, y) in enumerate(coins):
    z = dome_z(x, y) - 0.25
    tx = 0.3 * x / RX + rng.uniform(-0.15, 0.15)
    ty = 0.3 * y / RY + rng.uniform(-0.15, 0.15)
    kit.cyl(f"Coin{k}", (x, y, z), (x + tx, y + ty, z + 0.55), 1.2, sides=10,
            mat=gold, cap=gold)
# coins spilling over the front rim
kit.cyl("Spill0", (-2.3, -D - 0.4, BH + 0.1), (-2.5, -D - 0.9, BH + 0.5), 1.15, sides=10,
        mat=gold, cap=gold)
kit.cyl("Spill1", (2.7, -D - 0.2, BH - 0.1), (2.9, -D - 0.75, BH + 0.25), 1.1, sides=10,
        mat=gold, cap=gold)

# occasional glints over the treasure (2D effect sockets, not geometry)
kit.fx("sparkle", (-2.2, -1.4, 8.8), height=2.6)
kit.fx("sparkle", (2.4, 0.6, 8.2), height=2.2)

kit.finalize(__file__, "chest_open", views=("front", "q34"))
