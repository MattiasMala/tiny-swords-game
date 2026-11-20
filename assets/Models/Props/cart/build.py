"""Cart (Extra/Props/cart.png): plank trough on one axle, spoked wheels, shafts down.

Wheels sit on the +X/-X sides (visible one lower-right in q34), shafts run toward -Y.
"""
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
rng = random.Random(7)

planks = cw.hplanks(kit)
bark = cw.bark(kit)
orange = cw.wood_orange(kit)


def wheel(name, xw, sgn):
    """Wheel at x=xw; sgn=+1 on the +X side. Disc lies in the Y-Z plane."""
    g = kit.group(name)
    r = cw.ring_tube(kit, f"{name}_Rim", 3.5, 4.6, 1.3, bark, sides=12, parent=g)
    r.rotation_euler = (0, math.radians(-90 * sgn), 0)
    for k in range(3):
        a = math.pi * k / 3 + 0.26
        dy, dz = math.cos(a), math.sin(a)
        kit.log(f"{name}_Spoke{k}", (-sgn * 0.65, -3.5 * dy, -3.5 * dz),
                (-sgn * 0.65, 3.5 * dy, 3.5 * dz), 0.85, 0.75, up=(sgn, 0, 0),
                seed=k * 3, jitter=0.06, bevel=0.2, mat=orange, parent=g)
    kit.cyl(f"{name}_Hub", (-sgn * 0.1, 0, 0), (sgn * 1.35, 0, 0), 1.05, sides=9,
            mat=orange, cap=cw.rings_warm(kit), parent=g)
    g.location = (xw, 2.3, 4.6)
    return g


# body: floor, flared walls, dark interior (length along Y)
kit.box("Floor", (-4.3, -5.8, 3.6), (4.3, 5.8, 4.6), bark, tex_px=(32, 64))
for sx in (-1, 1):
    kit.box(f"Wall{sx}", (sx * 4.1 - 0.55, -5.7, 4.4), (sx * 4.1 + 0.55, 5.7, 9.0),
            planks, tex_px=(32, 24), rot=(0, sx * 9, 0))
for sy in (-1, 1):
    kit.box(f"End{sy}", (-4.3, sy * 5.4 - 0.55, 4.4), (4.3, sy * 5.4 + 0.55, 9.0),
            planks, tex_px=(32, 24), rot=(-sy * 9, 0, 0))
kit.box("Inside", (-3.6, -4.9, 4.4), (3.6, 4.9, 8.1),
        kit.mat_flat("InsideDark", cw.WD0), outline=False)
# corner posts
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"Post{sx}{sy}", (sx * 4.6, sy * 5.9, 3.4), (sx * 5.0, sy * 6.3, 9.6),
                1.5, 1.5, seed=rng.randrange(999), jitter=0.12, bevel=0.35, mat=orange)

# axle + wheels
kit.log("Axle", (-5.2, 2.3, 4.6), (5.2, 2.3, 4.6), 1.3, 1.3, seed=31, jitter=0.08, mat=bark)
wheel("WheelR", 5.5, 1)
wheel("WheelL", -5.5, -1)

# shafts resting on the ground, toward the viewer-left (-Y)
for sx in (-1, 1):
    kit.log(f"Shaft{sx}", (sx * 2.9, -4.6, 4.0), (sx * 3.4, -13.2, 1.0),
            1.25, 1.25, seed=rng.randrange(999), jitter=0.1, bevel=0.3, mat=bark)

kit.finalize(__file__, "cart", views=("q34", "front"))
