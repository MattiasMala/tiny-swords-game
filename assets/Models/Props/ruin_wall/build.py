"""Ruin wall (Extra/Props/ruin_wall.png): stepped block wall collapsing into rubble, mossy."""
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(3)
SAND = sk.sand(kit)
DARK = sk.sand_dark(kit)

BW, BH, BD = 5.6, 4.2, 4.5
courses = [
    (0.0, (-11.2, -5.6, 0.0, 5.6)),
    (1.0, (-8.4, -2.8, 2.8)),
    (2.0, (-11.2, -5.6, 0.0)),
    (3.0, (-8.4, -2.8)),
]
i = 0
for row, xs in courses:
    z0 = row * BH
    for x in xs:
        j = rng.uniform
        kit.box(f"Block{i}", (x - BW / 2 + j(-0.25, 0.25), -BD / 2 + j(-0.25, 0.25), z0),
                (x + BW / 2 + j(-0.25, 0.25), BD / 2 + j(-0.25, 0.25), z0 + BH + j(-0.3, 0.15)),
                SAND if i % 2 else DARK, bevel=0.6)
        i += 1

# tumbled step block at the broken right end
kit.box("StepBlock", (8.2 - BW / 2, -BD / 2, 3.4), (8.2 + BW / 2, BD / 2, 3.4 + BH),
        DARK, bevel=0.6, rot=(3, 0, 7))

# rubble pile of rounded stones at the broken right end (subdiv=1: game budget)
rubble = ((10.6, 0.8, 2.6), (13.6, -0.6, 2.2), (12.0, -2.0, 1.7),
          (15.2, 0.8, 1.5), (11.0, 2.6, 1.6), (14.0, 2.6, 1.3))
for k, (x, y, r) in enumerate(rubble):
    kit.blob(f"Rubble{k}", (x, y, r * 0.62), (r, r * 0.85, r * 0.72), SAND if k % 2 else DARK,
             subdiv=1, jitter=0.14, seed=k + 2)


# moss draped on the top-left blocks and a tuft on the ground at left
def moss(name, center, radii, seed):
    kit.blob(name, center, radii, sk.moss(kit), subdiv=1, jitter=0.18, seed=seed,
             flatten_bottom=True)


moss("MossTop", (-8.2, 0.0, 17.0), (5.2, 3.0, 1.9), seed=4)
moss("MossEdge", (-13.4, -1.0, 12.8), (2.3, 2.0, 1.5), seed=6)
moss("MossGround", (-15.6, 0.6, 0.8), (2.4, 2.0, 1.4), seed=9)

kit.finalize(__file__, "RuinWall", views=("front", "q34"))
