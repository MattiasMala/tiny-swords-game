"""Bones (Extra/Props/bones.png): skull, rib fan, crossed long bone, scattered bits."""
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
bone = sk.bone(kit)
crev = kit.mat_flat("Socket", sk.CREV)

# ---- skull: lumpy dome left-of-centre, slightly squashed, with a jaw step
kit.blob("Skull", (-3.6, -0.6, 2.9), (3.0, 2.7, 2.9), bone, subdiv=2, jitter=0.07, seed=3)
kit.blob("Jaw", (-3.6, -2.0, 0.9), (2.2, 1.4, 1.0), bone, subdiv=2, jitter=0.08, seed=5)
# eye sockets + nose inset into the front face
kit.box("EyeL", (-5.3, -3.6, 2.6), (-4.1, -2.0, 4.1), crev, outline=False, bevel=0.2)
kit.box("EyeR", (-3.1, -3.6, 2.6), (-1.9, -2.0, 4.1), crev, outline=False, bevel=0.2)
kit.box("Nose", (-3.9, -3.5, 1.5), (-3.3, -2.4, 2.3), crev, outline=False, bevel=0.1)

# ---- fan of curved ribs rising behind-right of the skull, tips curling left
def rib(nm, base, up, curl, r0):
    """3-segment curved rib: rises along `up`, tip bends by `curl` (x,z)."""
    bx, by, bz = base
    pts = [base]
    for t in (0.45, 0.78, 1.0):
        pts.append((bx + up[0] * t + curl[0] * t * t, by - 0.3 * t,
                    bz + up[1] * t + curl[1] * t * t))
    for i in range(3):
        rr = r0 * (1.0 - 0.28 * i)
        kit.cyl(f"{nm}s{i}", pts[i], pts[i + 1], rr, r1=rr * 0.75, sides=6,
                mat=bone, cap=bone)
for k in range(5):
    base = (-1.2 + k * 1.5, 2.0 - k * 0.3, 0.2)
    reach = 6.6 - abs(k - 1.5) * 0.9
    rib(f"Rib{k}", base, (k * 0.5 - 0.8, reach), (-2.4, -0.8), 0.8 - k * 0.04)
# low bone mass anchoring the rib bases
kit.blob("RibRoot", (1.6, 1.8, 0.7), (3.4, 1.7, 1.0), bone, subdiv=1, jitter=0.1, seed=11)

# ---- long bone lower-right with knobbed ends
p0, p1 = (-0.5, -3.6, 0.9), (6.4, -1.0, 1.1)
kit.cyl("LongBone", p0, p1, 0.65, sides=8, mat=bone, cap=bone)
for nm, p in (("KnobA", p0), ("KnobB", p1)):
    kit.blob(nm, p, (1.1, 1.0, 1.0), bone, subdiv=1, jitter=0.1, seed=rng.randrange(99))

# ---- scattered bits
kit.blob("Bit0", (-7.2, -1.8, 0.5), (1.0, 0.8, 0.6), bone, subdiv=1, jitter=0.12, seed=21)
kit.blob("Bit1", (-6.6, 1.6, 0.5), (0.9, 0.8, 0.6), bone, subdiv=1, jitter=0.12, seed=22)
kit.blob("Bit2", (3.0, -3.8, 0.4), (0.9, 0.7, 0.5), bone, subdiv=1, jitter=0.12, seed=23)

kit.finalize(__file__, "Bones", views=("front", "q34"))
