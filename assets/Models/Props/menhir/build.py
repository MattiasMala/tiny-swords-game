"""Menhir (Extra/Props/menhir.png): tall irregular sand standing stone with carved
runes on the flat front face, moss cap and base rocks.

blender -b --factory-startup --python assets/Models/Props/menhir/build.py
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
sand = sk.sand(kit)
carve = sk.carve(kit)

# ------------------------------------------------------------ the stone
SIDES, SQ, H = 7, 0.6, 23.0
# rotation that puts one flat polygon face toward -Y (front)
ROT = -math.pi / 2 - math.pi / SIDES + 2 * math.pi / SIDES
PROF = [(6.6, 0.0), (8.6, 2.2), (8.3, 7.0), (7.8, 12.0), (6.6, 16.5), (5.2, 19.8),
        (3.4, 21.9), (0.0, H)]
stone = kit.lathe("Menhir", PROF, sides=SIDES, mat=sand)
stone.scale = (1.0, SQ, 1.0)
stone.rotation_euler = (0, 0, ROT)


def ring_r(z):
    """Profile radius at height z (piecewise linear)."""
    for (r0, z0), (r1, z1) in zip(PROF, PROF[1:]):
        if z0 <= z <= z1:
            t = (z - z0) / (z1 - z0)
            return r0 + (r1 - r0) * t
    return PROF[-1][0]


def front_y(z, x):
    """World y of the front face of the squashed, rotated polygon at (x, z)."""
    r = ring_r(z)
    pts = []
    for i in range(SIDES):
        a = 2 * math.pi * i / SIDES
        px, py = r * math.cos(a), r * math.sin(a) * SQ
        pts.append((px * math.cos(ROT) - py * math.sin(ROT),
                    px * math.sin(ROT) + py * math.cos(ROT)))
    # front edge: the two points with the lowest y bracketing x
    pts.sort(key=lambda p: p[1])
    (x1, y1), (x2, y2) = pts[0], pts[1]
    if abs(x2 - x1) < 1e-6:
        return min(y1, y2)
    t = max(0.0, min(1.0, (x - x1) / (x2 - x1)))
    return y1 + (y2 - y1) * t


def rune(name, x0, z0, x1, z1, w=0.85):
    y0 = front_y(z0, x0) - 0.25
    y1 = front_y(z1, x1) - 0.25
    sk.bar(kit, name, (x0, y0, z0), (x1, y1, z1), 1.3, carve, h=w)


# top glyph: diamond outline + centre dot + ticks
rune("GT_tick0", 0, 18.9, 0, 18.0)
rune("GT_d0", 0, 18.1, 1.9, 16.5)
rune("GT_d1", 1.9, 16.5, 0, 14.9)
rune("GT_d2", 0, 14.9, -1.9, 16.5)
rune("GT_d3", -1.9, 16.5, 0, 18.1)
rune("GT_dot", -0.1, 16.5, 0.1, 16.5, w=0.9)
rune("GT_tick1", 0, 14.8, 0, 14.0)
# middle glyph: algiz-like rune
rune("GM_v", 0, 8.6, 0, 13.3)
rune("GM_a0", 0, 11.6, 1.8, 13.4)
rune("GM_a1", 0, 11.6, -1.8, 13.4)
rune("GM_f0", 0, 8.9, 1.3, 7.7)
rune("GM_f1", 0, 8.9, -1.3, 7.7)
# bottom glyph: bowtie
rune("GB_l", -1.9, 4.1, -1.9, 6.4)
rune("GB_r", 1.9, 4.1, 1.9, 6.4)
rune("GB_x0", -1.9, 6.4, 1.9, 4.1)
rune("GB_x1", -1.9, 4.1, 1.9, 6.4)

# ------------------------------------------------------------ moss
moss = sk.moss(kit)
kit.blob("MossCap", (-1.6, 0.3, 21.2), (3.0, 2.4, 1.9), moss, subdiv=1, jitter=0.18, seed=3)
kit.blob("MossL", (-5.4, 0.5, 15.5), (1.5, 1.3, 1.9), moss, subdiv=1, jitter=0.18, seed=5)
kit.blob("MossTuft", (-7.6, -2.4, 0.9), (2.0, 1.5, 1.3), moss, subdiv=1, jitter=0.18, seed=7)

# ------------------------------------------------------------ base rocks
kit.blob("Rock0", (-5.6, -4.3, 0.6), (2.2, 1.6, 1.4), sand, subdiv=1, jitter=0.14, seed=2)
kit.blob("Rock1", (-0.4, -5.1, 0.6), (2.6, 1.8, 1.5), sand, subdiv=1, jitter=0.14, seed=4)
kit.blob("Rock2", (4.7, -4.4, 0.5), (2.0, 1.5, 1.3), sand, subdiv=1, jitter=0.14, seed=6)
kit.blob("Rock3", (7.6, -1.8, 0.4), (1.5, 1.2, 1.0), sand, subdiv=1, jitter=0.14, seed=9)

kit.finalize(__file__, "Menhir", views=("front", "q34"))
