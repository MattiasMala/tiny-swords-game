"""Dock (Extra/Props/dock.png): plank deck on legs, four mooring posts with rope wraps."""
import os
import random
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(11)

bark = cw.bark(kit)
plank = cw.plank(kit)
rope = kit.mat_tex("Rope", cw.tex_hgrain(kit, "rope", (229, 190, 118),
                                         [(213, 170, 96), (249, 204, 99)], n=24, seed=3))
DZ = 4.4   # deck top height
# deck planks run along Y (lower-left to upper-right on screen)
for k, xc in enumerate((-5.4, -3.2, -1.0, 1.2, 3.4, 5.5)):
    kit.log(f"Plank{k}", (xc + rng.uniform(-0.1, 0.1), -7.2, DZ),
            (xc + rng.uniform(-0.15, 0.15), 7.2, DZ + rng.uniform(-0.15, 0.15)),
            2.05, 0.9, seed=rng.randrange(999), jitter=0.1, bevel=0.25, mat=plank)
# frame beams under the planks
for sy in (-1, 1):
    kit.log(f"Beam{sy}", (-6.2, sy * 6.2, DZ - 1.3), (6.2, sy * 6.2, DZ - 1.3),
            1.6, 1.4, seed=rng.randrange(999), jitter=0.1, bevel=0.3, mat=bark)

# mooring posts with rope wraps
for k, (px, py) in enumerate(((-6.6, -5.8), (6.6, -5.8), (-6.6, 5.8), (6.6, 5.8))):
    top = 8.6 + rng.uniform(-0.4, 0.5)
    kit.cyl(f"Post{k}", (px * 1.06, py * 1.06, 0), (px, py, top), 1.5, sides=9, mat=bark,
            cap=cw.rings_gold(kit), jitter=0.12, seed=k * 7, r1=1.35)
    wrap = kit.lathe(f"Rope{k}", [(1.6, 0), (2.0, 0.45), (2.0, 1.15), (1.6, 1.6)],
                     sides=9, mat=rope, tex_px=(64, 32))
    wrap.location = (px, py, top - 2.6)

kit.finalize(__file__, "dock", views=("q34", "front"))
