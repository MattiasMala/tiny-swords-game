"""Broken classical column (Extra/Props/column.png): round fluted pink-marble shaft with
a jagged broken top on a square stepped base, marble rubble and moss.

blender -b --factory-startup --python assets/Models/Props/column/build.py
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
marble = sk.marble(kit)

# ---------------------------------------------------------------- square stepped base
kit.box("Base0", (-7.0, -7.0, 0.0), (7.0, 7.0, 2.2), marble, bevel=0.6)
kit.box("Base1", (-5.5, -5.5, 2.2), (5.5, 5.5, 4.0), marble, bevel=0.5)
# round torus foot between base and shaft
kit.lathe("Foot", [(5.0, 4.0), (5.2, 4.8), (4.6, 5.6), (4.2, 6.1)], sides=14, mat=marble)

# ---------------------------------------------------------------- round fluted shaft
# real geometric flutes: radius alternates out/in around the ring -> vertical facets
N, R_OUT, R_IN = 18, 4.3, 3.8
rng = random.Random(7)
radii = [(R_OUT if i % 2 == 0 else R_IN) * (1.0 + rng.uniform(-0.02, 0.02)) for i in range(N)]
top_z = []
for i in range(N):
    a = 2 * math.pi * i / N
    z = 9.9 - math.cos(a) * 1.3 + math.sin(a) * 0.7   # break plane high back-left
    z += rng.uniform(-0.3, 0.3) + (0.6 if i % 2 else -0.6)
    top_z.append(z)
verts = []
for i in range(N):
    a = 2 * math.pi * i / N
    verts.append((radii[i] * math.cos(a), radii[i] * math.sin(a), 0.0))
for i in range(N):
    a = 2 * math.pi * i / N
    verts.append((radii[i] * math.cos(a), radii[i] * math.sin(a), top_z[i]))
faces = [[i, (i + 1) % N, N + (i + 1) % N, N + i] for i in range(N)]
faces.append(list(range(N)))             # bottom
faces.append([N + i for i in range(N)])  # jagged break cap
shaft = kit.mesh("Shaft", verts, faces, [marble], location=(-0.4, 0.2, 5.9))
shaft.rotation_euler = (0, math.radians(-3.0), 0)
# the hull cannot outline the slanted break cap from above: dark plate under its rim
pv = [((radii[i] + 0.5) * math.cos(2 * math.pi * i / N),
       (radii[i] + 0.5) * math.sin(2 * math.pi * i / N), top_z[i] - 0.3) for i in range(N)]
pv += [(x, y, z - 0.12) for x, y, z in pv]
pfaces = [[i, (i + 1) % N, N + (i + 1) % N, N + i] for i in range(N)]
pfaces += [list(range(N)), [N + i for i in range(N)]]
kit.mesh("BreakContact", pv, pfaces, [kit.outline_mat], outline=False, parent=shaft)

# ---------------------------------------------------------------- rubble
kit.box("Chunk0", (6.8, -3.4, 0), (10.2, -0.3, 2.3), marble, bevel=0.5, rot=(0, 6, 25))
kit.blob("Rock0", (9.0, 1.9, 0.9), (1.7, 1.4, 1.1), marble, subdiv=1, jitter=0.14, seed=3)
kit.blob("Rock1", (5.6, -6.2, 0.7), (1.3, 1.1, 0.9), marble, subdiv=1, jitter=0.14, seed=5)
kit.blob("Rock2", (-7.4, -4.4, 0.6), (1.1, 1.0, 0.8), marble, subdiv=1, jitter=0.14, seed=8)
kit.blob("Rock3", (1.8, -7.8, 0.5), (0.9, 0.8, 0.7), marble, subdiv=1, jitter=0.14, seed=11)

# ---------------------------------------------------------------- moss
moss = sk.moss(kit)
kit.blob("MossTop", (-3.6, -0.4, 14.6), (2.2, 1.8, 1.5), moss, subdiv=1, jitter=0.28,
         seed=2, flatten_bottom=False)
kit.blob("MossShaft", (-3.3, -2.6, 9.5), (1.3, 1.1, 1.6), moss, subdiv=1, jitter=0.28,
         seed=4, flatten_bottom=False)
kit.blob("MossBaseR", (4.6, -4.6, 4.1), (1.6, 1.3, 1.0), moss, subdiv=1, jitter=0.18, seed=4)
kit.blob("MossFront", (1.4, -7.9, 0.6), (1.0, 0.8, 0.6), moss, subdiv=1, jitter=0.18, seed=6)
kit.blob("MossBL", (-7.2, -3.1, 0.8), (1.1, 0.9, 0.7), moss, subdiv=1, jitter=0.18, seed=9)

kit.finalize(__file__, "Column", views=("front", "q34"))
