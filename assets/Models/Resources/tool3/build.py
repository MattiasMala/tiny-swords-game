"""Tool 3 pickup (Terrain/Resources/Tools/Tool_03.png): short sword lying
diagonally, wide blade (~1/3 of its length) from the lower-left hilt to the
upper-right tip, light upper facet over a darker lower facet, big perpendicular
crossguard, round pommel.

blender -b --factory-startup --python assets/Models/Resources/tool3/build.py
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

steel = kit.mat_flat("Steel", _res.STEEL)
steel_hi = kit.mat_flat("SteelHi", _res.STEEL_HI)
steel_d = kit.mat_flat("SteelEdge", _res.STEEL_D)
dark = kit.mat_flat("Hilt", _res.STEEL_DK)

# blade: ~2x the guard span, a third as wide, near-parallel edges tapering only
# near the point; low centre ridge splits it into a light upper (far) facet and
# a darker lower (near) facet; yawed 40 deg so the tip points upper-right
verts = [(0.4, -1.5, 0.55), (0.4, 1.5, 0.55),            # butt edge
         (5.6, -1.25, 0.55), (5.6, 1.25, 0.55),          # taper start
         (9.2, 0, 0.55),                                 # tip
         (0.4, 0, 1.55), (5.6, 0, 1.45), (9.2, 0, 0.95)]  # ridge line
blade = kit.mesh("Blade", verts,
                 [(0, 2, 4, 3, 1), (0, 5, 6, 2), (2, 6, 7, 4), (1, 3, 6, 5), (3, 4, 7, 6),
                  (0, 1, 5)],
                 [steel_hi, steel_d, steel],
                 face_mats=[2, 1, 1, 0, 0, 2], outline=False)
kit.add_outline(blade, width=0.25)
blade.rotation_euler = (0, 0, math.radians(40))

# big crossguard perpendicular to the blade
kit.log("Guard", (-2.0, 1.5, 1.3), (1.0, -2.3, 1.3), 1.1, 1.0, mat=dark, end=dark,
        jitter=0.04, bevel=0.3)
# grip + round pommel to the lower-left
kit.cyl("Grip", (-0.5, -0.4, 1.2), (-2.3, -2.0, 1.1), 0.7, sides=7, mat=dark, cap=dark)
kit.blob("Pommel", (-3.0, -2.6, 1.2), (1.1, 1.1, 1.0), dark, subdiv=1, jitter=0.04,
         seed=5, flatten_bottom=False)

kit.finalize(__file__, "Tool3", views=("front", "q34"), tilt=48)
