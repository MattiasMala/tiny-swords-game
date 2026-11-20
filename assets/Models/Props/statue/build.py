"""Statue (Extra/Props/statue.png): weathered sandstone knight on a stepped base.

blender -b --factory-startup --python assets/Models/Props/statue/build.py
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
worn = kit.mat_tex("SandWorn", kit.tex_speckle(
    "sandworn", sk.SAND_L, [sk.SAND_HI] * 2 + [sk.SAND] * 2, density=0.12, seed=21))
brick = kit.mat_tex("SandBrick", kit.tex_bricks(
    "sandbrick", sk.SAND_DD, [sk.SAND, sk.SAND_L, sk.SAND_M, sk.SAND_W], hi=sk.SAND_HI,
    brick=(8, 5), size=(32, 30)))
crev = kit.mat_flat("Crev", sk.CREV)

# stepped base
kit.box("Base0", (-7.0, -5.5, 0.0), (7.0, 5.5, 3.0), brick, tex_px=(32, 30), bevel=0.5)
kit.box("Base1", (-5.5, -4.5, 3.0), (5.5, 4.5, 5.5), brick, tex_px=(32, 30), bevel=0.45)

# cloak: tapering skirt from the base top to the shoulders
cloak = kit.lathe("Cloak", [(4.5, 5.4), (4.3, 8.0), (3.85, 11.0), (3.45, 14.0),
                            (3.3, 16.4), (2.5, 17.4), (0.0, 17.7)], sides=10, mat=sand)
cloak.scale = (1.0, 0.82, 1.0)

# chest plate + folded arms
kit.box("Chest", (-2.3, -3.0, 14.3), (2.3, -1.5, 17.1), sand, bevel=0.4)
for sx, nm in ((-1, "L"), (1, "R")):
    kit.log(f"Arm_{nm}", (sx * 3.2, -1.2, 16.7), (sx * 0.9, -3.1, 15.4), 1.4, 1.3,
            mat=sand, end=sand, seed=3 + sx, jitter=0.1, bevel=0.35)
    kit.blob(f"Pauldron_{nm}", (sx * 3.1, -0.3, 17.2), (1.7, 1.5, 1.3), sand, subdiv=1,
             jitter=0.08, seed=5 + sx, flatten_bottom=False)
kit.blob("Helmet", (0, 0, 19.9), (2.4, 2.35, 2.55), sand, jitter=0.05, seed=11,
         flatten_bottom=False)
kit.box("Visor", (-1.5, -2.9, 19.4), (1.5, -2.1, 20.3), crev, outline=False, bevel=0.2)
kit.box("Crest", (-0.45, -1.9, 21.9), (0.45, 2.1, 23.0), sand, bevel=0.3)

# sword held point-down in front
kit.log("Blade", (0, -3.6, 13.8), (0, -3.6, 7.2), 1.25, 0.8, mat=worn, end=worn,
        seed=7, jitter=0.05, bevel=0.25)
kit.lathe("BladeTip", [(0.0, 5.9), (0.62, 7.3)], center=(0, -3.6, 0), sides=6, mat=worn)
kit.log("Crossguard", (-2.3, -3.6, 14.0), (2.3, -3.6, 14.0), 0.9, 0.9, mat=sand,
        end=sand, seed=9, jitter=0.06, bevel=0.3)
kit.blob("Pommel", (0, -3.5, 16.3), (0.65, 0.6, 0.6), sand, subdiv=1, jitter=0.05,
         seed=13, flatten_bottom=False)
for sx, nm in ((-1, "L"), (1, "R")):
    kit.blob(f"Gauntlet_{nm}", (sx * 0.85, -3.5, 15.0), (1.0, 0.9, 0.85), sand, subdiv=1,
             jitter=0.08, seed=17 + sx, flatten_bottom=False)

# moss (subdiv=1 blobs: game tri budget)
mossm = sk.moss(kit)
kit.blob("Moss_Helm", (-0.8, 0.3, 22.3), (1.3, 1.1, 0.7), mossm, subdiv=1, jitter=0.18,
         seed=3)
kit.blob("Moss_Shoulder", (3.6, -0.6, 18.3), (1.5, 1.2, 0.7), mossm, subdiv=1,
         jitter=0.18, seed=6)
kit.blob("Moss_Cloak", (-4.0, -0.9, 6.4), (1.2, 1.0, 1.5), mossm, subdiv=1, jitter=0.15,
         seed=8, flatten_bottom=False)
kit.blob("Moss_Base1", (4.2, -3.8, 5.7), (1.6, 1.1, 0.7), mossm, subdiv=1, jitter=0.18,
         seed=12)
kit.blob("Moss_Base0", (-5.6, -4.6, 3.1), (1.4, 1.0, 0.6), mossm, subdiv=1, jitter=0.18,
         seed=15)

kit.finalize(__file__, "Statue", views=("front", "q34"))
