"""Crate (Extra/Props/crate.png): framed cube, dark panels, X braces, plank top."""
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
rng = random.Random(3)

S, H = 4.7, 9.4          # panel half-width, panel height
E = S + 0.45             # frame edge offset
orange = cw.wood_orange(kit)
panel = cw.bark(kit)

kit.box("Panels", (-S, -S, 0.3), (S, S, 0.3 + 2 * S), panel)

# frame: 4 vertical + 2x4 horizontal edge beams
for sx in (-1, 1):
    for sy in (-1, 1):
        kit.log(f"Post{sx}{sy}", (sx * E, sy * E, -0.2), (sx * E, sy * E, H + 0.75),
                1.9, 1.9, seed=rng.randrange(999), jitter=0.14, bevel=0.45, mat=orange)
for z, zn in ((0.6, "B"), (H, "T")):
    for sy in (-1, 1):
        kit.log(f"RailX{zn}{sy}", (-E - 0.4, sy * E, z), (E + 0.4, sy * E, z),
                1.9, 1.9, seed=rng.randrange(999), jitter=0.12, bevel=0.45, mat=orange)
    for sx in (-1, 1):
        kit.log(f"RailY{zn}{sx}", (sx * E, -E - 0.4, z), (sx * E, E + 0.4, z),
                1.9, 1.9, seed=rng.randrange(999), jitter=0.12, bevel=0.45, mat=orange)

# X braces on the four side faces
for ax, sgn in (("x", -1), ("x", 1), ("y", -1), ("y", 1)):
    off = sgn * (S + 0.55)
    for k, (a, b) in enumerate(((-1, 1), (1, -1))):
        p0 = (a * (S - 1.1), off, 1.6) if ax == "y" else (off, a * (S - 1.1), 1.6)
        p1 = (b * (S - 1.1), off, H - 1.1) if ax == "y" else (off, b * (S - 1.1), H - 1.1)
        up = (0, sgn, 0) if ax == "y" else (sgn, 0, 0)
        kit.log(f"Brace_{ax}{sgn}_{k}", p0, p1, 1.25, 1.0, up=up,
                seed=rng.randrange(999), jitter=0.1, bevel=0.0, mat=orange)

# top planks
for k, yc in enumerate((-3.0, 0.0, 3.0)):
    kit.log(f"Top{k}", (-E - 0.2, yc, H + 0.55), (E + 0.2, yc, H + 0.55),
            2.8, 0.9, seed=rng.randrange(999), jitter=0.1, bevel=0.3, mat=orange)

kit.finalize(__file__, "crate", views=("q34", "front"))
