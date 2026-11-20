"""Pebbles (Extra/Props/pebbles.png): five flattened grey stones."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
grey = sk.grey(kit)

stones = (
    ("Big",    (0.0, 1.2, 1.3),   (3.2, 2.6, 1.9), 4),
    ("Left",   (-5.2, 0.6, 0.6),  (1.4, 1.1, 0.8), 9),
    ("FrontL", (-2.9, -2.6, 0.8), (1.8, 1.4, 1.1), 2),
    ("FrontR", (2.6, -2.2, 0.9),  (2.2, 1.7, 1.3), 7),
    ("Right",  (5.3, 0.8, 0.6),   (1.5, 1.1, 0.8), 12),
)
for name, c, r, seed in stones:
    kit.blob(name, c, r, grey, subdiv=2, jitter=0.1, seed=seed)

kit.finalize(__file__, "Pebbles", views=("front", "q34"))
