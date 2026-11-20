"""Barracks (Buildings/<Color> Buildings/Barracks.png): rectangular stone keep with a
blue crenellated parapet, wooden plank deck, cream walls, a grey-stone door bay with a
teal plank gate, two framed windows and a crossed-swords shield emblem over the door.

blender -b --factory-startup --python assets/Models/Buildings/Barracks/build.py -- --color Blue
"""
import math
import os
import random
import sys

_here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(_here, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(_here, ".."))
import tsw  # noqa: E402
import _stone_common as sc  # noqa: E402

kit = tsw.Kit.from_cli(family="core")
m = sc.mats(kit)
rng = random.Random(8)

HW, HD = 24.0, 17.0          # wall half extents
WALL_Z = 27.5
BAND_BOT, BAND_TOP = 26.5, 32.0

# cream walls over a rough grey-green stone base
kit.box("Walls", (-HW, -HD, 0), (HW, HD, WALL_Z), m.cream, bevel=0.6)
kit.box("Base", (-HW - 1.2, -HD - 1.2, 0), (HW + 1.2, HD + 1.2, 3.6), m.bigstone,
        bevel=1.0)
for k, (bx, by) in enumerate(((-HW - 0.8, -HD - 0.8), (HW + 0.8, -HD - 0.8),
                              (-HW - 0.8, HD + 0.8), (HW + 0.8, HD + 0.8),
                              (-12.0, -HD - 1.4), (12.0, -HD - 1.4))):
    kit.blob(f"BaseRock{k}", (bx, by, 1.2), (3.0, 2.6, 2.2), m.stoneblob,
             seed=40 + k, jitter=0.18)

# parapet band + deck + merlons
sc.rect_rim(kit, m, "Rim", -23.5, 23.5, -16.3, 16.3, BAND_BOT, BAND_TOP)
sc.deck_rect(kit, m, "Deck", -21.5, 21.5, -14.5, 14.5, BAND_TOP - 1.8, seed=7)
MX, MY = 23.4, 16.2          # band centrelines
for sx in (-1, 1):
    for sy in (-1, 1):
        sc.merlon(kit, m, f"MerlonC_{sx}{sy}", (sx * MX, sy * MY, BAND_TOP - 0.8),
                  w=6.4, d=4.6, h=4.4, rnd=rng)
    sc.merlon(kit, m, f"MerlonB_{sx}", (sx * 8.5, MY, BAND_TOP - 0.8), h=4.4, rnd=rng)
    sc.merlon(kit, m, f"MerlonS_{sx}", (sx * MX, 0, BAND_TOP - 0.8), yaw=90, h=4.4,
              rnd=rng)
    sc.merlon(kit, m, f"MerlonF_{sx}", (sx * 13.0, -MY, BAND_TOP - 0.8), h=2.8,
              cap_h=1.6, rnd=rng)

# grey-stone door bay with arch and teal plank gate
kit.box("Bay", (-8.2, -HD - 1.4, 0), (8.2, -HD + 4, 26.5), m.bigstone, bevel=0.8)
RI, RO, SPRING = 5.4, 8.6, 6.0
kit.arch_ring("DoorArch", RI, RO, SPRING, -HD - 2.6, -HD - 1.0, mat=m.bigstone,
              contact=False)
door_poly = [(x * 1.02, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -HD - 2.0, -HD - 1.2, kit.door,
          uv_fn=lambda co: ((co.x + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)

kit.box("DoorBand", (-5.3, -HD - 2.3, 3.6), (5.3, -HD - 1.6, 4.7), m.navy, outline=False)
for sx in (-1, 1):
    cx = sx * 16.0
    kit.box(f"Win_{sx}", (cx - 3.4, -HD - 0.8, 8.5), (cx + 3.4, -HD + 0.6, 17.5),
            m.dark, bevel=0.8, outline=False)
    kit.box(f"WinLintel_{sx}", (cx - 4.4, -HD - 0.9, 17.3), (cx + 4.4, -HD + 0.4, 19.0),
            m.cream, bevel=0.5)
    kit.box(f"WinSill_{sx}", (cx - 4.6, -HD - 1.3, 6.8), (cx + 4.6, -HD + 0.4, 8.7),
            m.cream, bevel=0.5)
    kit.box(f"WinTrimL_{sx}", (cx - 3.4, -HD - 0.85, 8.5), (cx - 2.2, -HD - 0.5, 17.3),
            m.teal, outline=False)
    kit.box(f"WinTrimB_{sx}", (cx - 3.4, -HD - 0.85, 8.5), (cx + 2.8, -HD - 0.5, 9.6),
            m.teal, outline=False)

# two crossed swords in an X (hilts low, pointed tips high), small shield on top
EY = -HD - 1.0               # emblem plane (proud of the band front)
for s, nm in ((1, "R"), (-1, "L")):
    grp = kit.group(f"Sword_{nm}", location=(0, EY, 25.8))
    grp.rotation_euler = (0, math.radians(-48 * s), 0)
    bx0, bx1 = sorted((s * -1.0, s * 7.6))
    kit.box(f"Blade_{nm}", (bx0, -0.4, -0.55), (bx1, 0.4, 0.55), m.mint, bevel=0.3,
            parent=grp)
    tip = [(7.6, -0.55), (7.6, 0.55), (9.3, 0.0)] if s > 0 else \
          [(-7.6, 0.55), (-7.6, -0.55), (-9.3, 0.0)]
    kit.prism(f"Tip_{nm}", tip, -0.4, 0.4, m.mint, parent=grp)
    gx0, gx1 = sorted((s * -3.6, s * -2.8))
    kit.box(f"Guard_{nm}", (gx0, -0.5, -1.9), (gx1, 0.5, 1.9), m.navy, bevel=0.25,
            parent=grp)
    hx0, hx1 = sorted((s * -6.2, s * -3.6))
    kit.box(f"Hilt_{nm}", (hx0, -0.4, -0.55), (hx1, 0.4, 0.55), m.navy, bevel=0.2,
            parent=grp)
    px0, px1 = sorted((s * -6.9, s * -6.2))
    kit.box(f"Pommel_{nm}", (px0, -0.45, -0.8), (px1, 0.45, 0.8), m.navy, bevel=0.3,
            parent=grp)
shield = [(-4.2, 26.5), (0.0, 21.8), (4.2, 26.5), (3.9, 28.6), (2.5, 27.6),
          (-2.5, 27.6), (-3.9, 28.6)]
kit.prism("Shield", shield, EY - 1.6, EY - 0.4, m.teal)
kit.box("ShieldSq1", (-2.2, EY - 1.8, 23.8), (0.1, EY - 1.3, 26.8), m.teal_hi,
        outline=False)
kit.box("ShieldSq2", (0.1, EY - 1.8, 22.4), (2.2, EY - 1.3, 25.2), m.creamflat,
        outline=False)

kit.finalize(__file__, "Barracks", views=("front", "q34"))
