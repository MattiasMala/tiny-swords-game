"""Tent (Extra/Props/tent.png): round circus tent, cream canvas, red trim + flag.

blender -b --factory-startup --python assets/Models/Props/tent/build.py
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
from mathutils import Matrix  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
stripes = kit.mat_tex("TentCanvas", kit.tex_planks(
    "tentcanvas", sk.CREAM_HI, sk.CREAM, sk.CREAM_M, sk.CREAM_M, planks=4, size=(32, 32)))
red = kit.mat_flat("TrimRed", sk.RED)
rope = kit.mat_flat("Rope", sk.CREAM_D)
wood = sk.wood(kit)
crev = kit.mat_flat("Crev", sk.CREV)

# body: draped wall + conical roof, subtle vertical panel stripes
kit.lathe("Body", [(10.4, 0.0), (10.0, 2.5), (9.2, 5.5), (8.6, 8.2), (8.3, 10.2),
                   (8.0, 12.2), (6.1, 14.2), (3.9, 16.3), (1.7, 18.0), (0.0, 19.0)],
          sides=14, mat=stripes, tex_px=(64, 32))

# red band + scalloped valance at the roof/wall junction
kit.lathe("Band", [(8.9, 10.2), (9.4, 10.8), (8.8, 11.4)], sides=14, mat=red)
NSC = 18
for i in range(NSC):
    a0, a1 = 2 * math.pi * i / NSC, 2 * math.pi * (i + 1) / NSC
    am = (a0 + a1) / 2
    rt, rb, zt, zb, th = 9.15, 8.95, 10.45, 9.2, 0.6
    outer = [(rt * math.cos(a0), rt * math.sin(a0), zt),
             (rt * math.cos(a1), rt * math.sin(a1), zt),
             (rb * math.cos(am), rb * math.sin(am), zb)]
    kin = (rt - th) / rt
    inner = [(x * kin, y * kin, z) for x, y, z in outer]
    kit.mesh(f"Scallop{i}", outer + inner,
             [(0, 1, 2), (5, 4, 3), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)], red)

# red cap + pole + pennant flag
kit.lathe("Cap", [(2.0, 16.9), (1.5, 18.2), (0.6, 19.1), (0.0, 19.4)], sides=10, mat=red)
kit.cyl("Pole", (0, 0, 19.0), (0, 0, 22.6), 0.35, sides=8, mat=wood, outline=False)
kit.prism("Flag", [(0.4, 22.8), (5.2, 22.3), (4.0, 21.4), (5.0, 20.6), (0.4, 20.9)],
          -0.3, 0.3, red)

# dark arched entrance, slightly proud of the canvas, leaning back with the wall
door = [(2.7, -0.6)] + kit.arch_path(2.7, 2.4) + [(-2.7, -0.6)]
ent = kit.prism("Entrance", door, -10.9, -8.6, crev, outline=False)
ent.matrix_basis = (Matrix.Translation((0, -10, 0)) @
                    Matrix.Rotation(math.radians(-12), 4, "X") @
                    Matrix.Translation((0, 10, 0)))

# guy ropes to wooden stakes, two per side
for sx in (-1, 1):
    for j, (za, xa, ya, xs, ys) in enumerate(((8.8, 7.6, -3.6, 11.6, -5.6),
                                              (8.8, 8.2, -0.9, 12.4, -1.2))):
        kit.cyl(f"Rope{sx}{j}", (sx * xa, ya, za), (sx * xs, ys, 0.9), 0.34, sides=6,
                mat=rope, cap=rope, outline=False)
        kit.log(f"Stake{sx}{j}", (sx * (xs + 0.4), ys, 0.0), (sx * (xs - 0.2), ys, 1.7),
                0.8, 0.8, mat=wood, seed=40 + j + (sx > 0), jitter=0.1, bevel=0.25)

kit.finalize(__file__, "Tent", views=("front", "q34"))
