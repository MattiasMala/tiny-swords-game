"""Ruin arch (Extra/Props/ruin_arch.png): two block pillars joined by a stone arch, mossy."""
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
rng = random.Random(7)
SAND = sk.sand(kit)
DARK = sk.sand_dark(kit)


def m(i):
    return SAND if i % 2 == 0 else DARK


def slab(name, cx, z0, z1, w, d, i):
    j = rng.uniform
    kit.box(name, (cx - w / 2 + j(-0.3, 0.3), -d / 2 + j(-0.2, 0.2), z0),
            (cx + w / 2 + j(-0.3, 0.3), d / 2 + j(-0.2, 0.2), z1 + j(-0.2, 0.2)),
            m(i), bevel=0.55)


def pillar(cx, name, shaft_top, cap_top):
    slab(f"{name}_Base0", cx, 0, 2.8, 11.5, 9.0, 0)
    slab(f"{name}_Base1", cx, 2.8, 5.2, 10.0, 7.8, 1)
    for k, dx in enumerate((-3.3, 0.0, 3.3)):
        kit.box(f"{name}_Shaft{k}", (cx + dx - 1.55, -3.3, 5.2),
                (cx + dx + 1.55, 3.3, shaft_top + rng.uniform(-0.4, 0.2)), SAND)
    slab(f"{name}_Cap", cx, shaft_top, cap_top, 11.0, 8.4, 0)


# left pillar taller, right shorter with a block tower + broken stub on top
pillar(-10.0, "PillarL", 13.0, 15.5)
pillar(10.0, "PillarR", 10.5, 13.0)
slab("PillarR_Block0", 10.0, 13.0, 16.2, 7.0, 6.5, 1)
slab("PillarR_Block1", 10.2, 16.2, 19.4, 6.0, 5.8, 0)
slab("PillarR_Stub", 9.5, 19.4, 21.9, 3.5, 3.4, 1)

# arch of voussoir blocks on a circular arc between the pillar tops
C, R, N = (0.0, 13.0), 12.4, 7
a0, a1 = math.radians(159), math.radians(27)
pts = []
for i in range(N + 1):
    a = a0 + (a1 - a0) * i / N
    pts.append((C[0] + R * math.cos(a), 0.0, C[1] + R * math.sin(a)))
for i in range(N):
    p0, p1 = pts[i], pts[i + 1]
    up = ((p0[0] + p1[0]) / 2 - C[0], 0.0, (p0[2] + p1[2]) / 2 - C[1])
    kit.log(f"Arch{i}", p0, p1, 4.6, 3.2, up=up, mat=m(i), end=m(i), jitter=0.15,
            bevel=0.5, seed=i + 20)

# moss: draped over the arch top-left and at the pillar bases (subdiv=1: game budget)
def moss(name, center, radii, seed):
    kit.blob(name, center, radii, sk.moss(kit), subdiv=1, jitter=0.18, seed=seed,
             flatten_bottom=True)


moss("MossArch", (-4.0, 0.0, 25.8), (5.2, 3.0, 2.0), seed=3)
moss("MossArchL", (-9.8, -0.5, 19.6), (3.0, 2.6, 1.8), seed=5)
moss("MossBaseL", (-13.2, -2.0, 3.0), (3.0, 2.2, 2.0), seed=8)
moss("MossBaseR", (12.6, 2.2, 1.4), (2.4, 2.0, 1.5), seed=11)

kit.finalize(__file__, "RuinArch", views=("front", "q34"))
