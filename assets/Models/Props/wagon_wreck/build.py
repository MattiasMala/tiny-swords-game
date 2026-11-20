"""Wagon wreck (Extra/Props/wagon_wreck.png): broken tilted cart, loose wheel, debris."""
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
rng = random.Random(19)

dark = cw.bark_dark(kit)
planks = kit.mat_tex("WreckPlanks", cw.tex_hplanks(
    kit, "wreck_planks", (204, 146, 87), cw.WD3, cw.WD0, cw.WD1))

# tilted broken trough
body = kit.group("Body")
kit.box("Floor", (-5.6, -4.1, 3.0), (5.6, 4.1, 4.0), dark, tex_px=(32, 64), parent=body)
for sy in (-1, 1):
    kit.box(f"Wall{sy}", (-5.5, sy * 3.9 - 0.55, 3.8), (5.5, sy * 3.9 + 0.55, 8.0),
            planks, tex_px=(32, 24), rot=(-sy * 10, 0, 0), parent=body)
kit.box("EndBack", (4.9, -4.1, 3.8), (6.0, 4.1, 8.2), planks, tex_px=(32, 24),
        rot=(0, 9, 0), parent=body)
kit.box("Inside", (-4.8, -3.3, 3.8), (4.8, 3.3, 7.2),
        kit.mat_flat("InsideDark", cw.WD0), outline=False, parent=body)
# splintered planks jutting from the broken front end
for k, (y0, z0, dy, dz) in enumerate(((-3.2, 6.8, -0.6, 2.4), (-0.6, 7.0, 0.3, 3.0),
                                      (2.6, 6.6, 0.8, 2.0))):
    kit.cyl(f"Splinter{k}", (-5.2, y0, z0), (-8.2, y0 + dy, z0 + dz), 0.75, sides=6,
            mat=planks, cap=dark, jitter=0.1, seed=k * 7, r1=0.12, parent=body)
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"Post{sx}{sy}", (sx * 5.7, sy * 4.4, 2.8),
                (sx * 6.0 + rng.uniform(-0.3, 0.3), sy * 4.8, 8.3 + rng.uniform(-1.6, 0.4)),
                1.4, 1.4, seed=rng.randrange(999), jitter=0.16, bevel=0.35, mat=dark,
                parent=body)
body.rotation_euler = (0, math.radians(-5), math.radians(7))

# loose wheel leaning against the right-front corner
wg = kit.group("Wheel")
r = cw.ring_tube(kit, "Rim", 3.4, 4.5, 1.25, dark, sides=12, parent=wg)
r.location = (0, 1.3, 0)
r.rotation_euler = (math.radians(90), 0, 0)
for k in range(3):
    a = math.pi * k / 3 + 0.2
    dx, dz = math.cos(a), math.sin(a)
    kit.log(f"Spoke{k}", (-3.4 * dx, 0.65, -3.4 * dz), (3.4 * dx, 0.65, 3.4 * dz),
            0.85, 0.75, up=(0, 1, 0), seed=k * 3, jitter=0.06, bevel=0.2,
            mat=cw.wood_orange(kit), parent=wg)
h = kit.cyl("Hub", (0, 1.3, 0), (0, -0.1, 0), 1.0, sides=9, mat=cw.wood_orange(kit),
            cap=cw.rings_warm(kit), parent=wg)
wg.location = (6.0, -5.3, 4.4)
wg.rotation_euler = (math.radians(15), 0, math.radians(-12))

# broken shafts on the ground, toward the viewer-left (-Y)
kit.log("Shaft0", (-3.0, -6.0, 0.7), (-3.8, -13.4, 0.6), 1.2, 1.2, seed=41, jitter=0.12,
        bevel=0.3, mat=dark)
kit.cyl("Shaft1", (1.0, -6.2, 0.9), (2.2, -11.5, 2.6), 0.85, sides=7, mat=dark, cap=dark,
        jitter=0.1, seed=8, r1=0.15)

# debris
kit.blob("Debris0", (-0.4, -8.6, 0.4), (0.8, 1.1, 0.45), dark, jitter=0.3, seed=31)
kit.blob("Debris1", (-6.5, -4.4, 0.35), (1.4, 0.9, 0.4), dark, jitter=0.3, seed=32)
kit.blob("Debris2", (-8.2, -1.5, 0.3), (0.8, 0.6, 0.35), dark, jitter=0.3, seed=33)

kit.finalize(__file__, "wagon_wreck", views=("q34", "front"))
