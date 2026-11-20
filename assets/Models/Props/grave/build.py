"""Grave (Extra/Props/grave.png): round-top headstone with cross, rock mound, moss."""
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
rng = random.Random(5)
grey = sk.grey(kit)
dark = kit.mat_flat("GraveCarve", sk.GREY_CREV)
moss = sk.moss(kit)

# ---- headstone: rectangle with a semicircular top, extruded along Y, at back-centre
HW, TOP, R = 2.6, 8.0, 2.6     # half-width, shoulder height, cap radius
poly = [(HW, 0.0), (HW, TOP)]
for i in range(1, 12):
    a = math.pi * i / 12
    poly.append((R * math.cos(a), TOP + R * math.sin(a)))
poly += [(-HW, TOP), (-HW, 0.0)]
stone = kit.prism("Headstone", poly, -1.3, 1.3, grey)
stone.location = (0.3, 2.6, 0.0)
stone.rotation_euler = (0, math.radians(-3), math.radians(2))

# carved cross slightly proud of the front face (front of slab = y 2.6-1.3 = 1.3)
YF = 1.05
sk.bar(kit, "CrossV", (0.3, YF, 5.2), (0.3, YF, 9.4), 0.75, dark, h=0.5)
sk.bar(kit, "CrossH", (-1.2, YF, 7.9), (1.8, YF, 7.9), 0.75, dark, h=0.5)

# ---- mound of rounded rocks piled in front
rocks = (
    ((-4.6, -1.0, 1.2), (2.3, 1.9, 1.6)),
    ((-1.4, -2.6, 1.3), (2.5, 2.0, 1.7)),
    ((2.0, -2.2, 1.2), (2.4, 1.9, 1.6)),
    ((4.8, -0.2, 1.1), (2.1, 1.7, 1.4)),
    ((-3.0, 0.8, 3.2), (2.4, 1.9, 1.6)),
    ((0.5, 0.2, 3.5), (2.6, 2.1, 1.7)),
    ((3.4, 1.2, 3.0), (2.2, 1.8, 1.5)),
    ((-0.9, 1.4, 5.4), (2.2, 1.8, 1.4)),
)
for k, (c, r) in enumerate(rocks):
    kit.blob(f"Rock{k}", c, r, grey, subdiv=1, jitter=0.1, seed=rng.randrange(999))

# ---- moss tufts (subdiv-1 budget versions of sk.moss_patch)
def tuft(nm, c, r, seed):
    kit.blob(nm, c, r, moss, subdiv=1, jitter=0.18, seed=seed, flatten_bottom=True)
tuft("MossL", (-4.4, -1.4, 2.6), (1.5, 1.2, 0.8), 2)
tuft("MossR", (4.2, 0.4, 2.3), (1.3, 1.1, 0.7), 4)
tuft("MossTop", (2.2, 1.0, 4.4), (1.2, 1.0, 0.7), 6)
tuft("MossGround", (5.9, -1.8, 0.35), (1.1, 0.9, 0.5), 8)

kit.finalize(__file__, "Grave", views=("front", "q34"))
