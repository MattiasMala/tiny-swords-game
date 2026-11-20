"""Boulder (assets/Extra/Props/boulder.png): big round sand-stone rock with a moss cap.

blender -b --factory-startup --python assets/Models/Props/boulder/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# main rock: ~17 units wide, ~10 tall, flattened base; darker specks for faceted shading
rock_mat = kit.mat_tex("Boulder", kit.tex_speckle(
    "boulder", sk.SAND, [sk.SAND_L] * 3 + [sk.SAND_HI] + [sk.SAND_M] * 2 + [sk.SAND_D] * 2
    + [(132, 102, 85)], density=0.14, seed=19))
kit.blob("Rock", (0, 0, 2.8), (8.4, 7.7, 7.7), rock_mat, subdiv=2, jitter=0.12, seed=12)

# small irregular moss patches draped on the upper-right surface
moss = sk.moss(kit)
kit.blob("Moss0", (2.1, -1.4, 9.0), (3.1, 2.5, 1.7), moss, subdiv=2, jitter=0.3,
         seed=3, flatten_bottom=False)
kit.blob("Moss1", (5.4, -0.6, 6.6), (2.0, 1.7, 1.4), moss, subdiv=2, jitter=0.3,
         seed=5, flatten_bottom=False)
kit.blob("Moss2", (6.9, -2.1, 3.9), (1.2, 1.0, 0.9), moss, subdiv=2, jitter=0.25,
         seed=7, flatten_bottom=False)

# small stones at the base
sk.rock(kit, "Stone0", (-6.8, -4.6, 0.9), (1.6, 1.3, 1.0), seed=21, mat=sk.sand_dark(kit))
sk.rock(kit, "Stone1", (5.9, -5.0, 0.7), (1.2, 1.0, 0.8), seed=22, mat=sk.sand_dark(kit))

kit.finalize(__file__, "Boulder", views=("front", "q34"))
