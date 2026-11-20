"""Campfire (Extra/Props/campfire.png): stone ring, crossed logs, emissive flame."""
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
rng = random.Random(3)
wood = sk.wood(kit)
wend = sk.wood_end(kit)
grey = sk.grey(kit)

# ---- ring of grey stones
N = 9
for k in range(N):
    a = 2 * math.pi * k / N + 0.25
    rr = 5.5 + rng.uniform(-0.3, 0.3)
    c = (rr * math.cos(a), rr * math.sin(a), 0.9 + rng.uniform(-0.1, 0.2))
    s = rng.uniform(1.8, 2.3)
    kit.blob(f"Stone{k}", c, (s, s * rng.uniform(0.8, 1.0), s * 0.75), grey,
             subdiv=1, jitter=0.14, seed=rng.randrange(999))

# ---- crossed logs resting over the stone ring, ends poking out
for k in range(5):
    a = 2 * math.pi * k / 5 + 0.7
    base = (6.4 * math.cos(a), 6.4 * math.sin(a), 2.4 + rng.uniform(-0.2, 0.2))
    tip = (-1.2 * math.cos(a) + rng.uniform(-0.3, 0.3),
           -1.2 * math.sin(a) + rng.uniform(-0.3, 0.3), 4.0 + rng.uniform(-0.3, 0.3))
    kit.log(f"Log{k}", base, tip, 1.7, 1.7, mat=wood, end=wend,
            seed=rng.randrange(999), jitter=0.15, bevel=0.4)

# ---- fire: 2D effect socket (effects are not modelled)
kit.fx("fire", (0, 0, 2.5))
kit.finalize(__file__, "Campfire", views=("front", "q34"))
