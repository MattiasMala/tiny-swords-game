"""Tool 4 pickup (Terrain/Resources/Tools/Tool_04.png): pickaxe lying flat, curved
steel head arcing over the top, wooden handle running to the lower-right with a
small tan end poking past the head.

blender -b --factory-startup --python assets/Models/Resources/tool4/build.py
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

wood = _res.tool_wood(kit)
steel = kit.mat_flat("Steel", _res.STEEL_D)
steel_hi = kit.mat_flat("SteelHi", _res.STEEL_HI)

# wooden handle: from the upper-left nub down to the lower-right
kit.cyl("Handle", (-2.6, 2.9, 2.6), (3.1, -3.3, 1.0), 0.95, sides=8, mat=wood,
        cap=kit.mat_flat("HandleEnd", _res.WOOD_L), jitter=0.05, seed=6)

# curved pick head lying flat: crescent arc, thick in the middle, pointed tips
cx, cy, R = 0.2, -0.6, 4.1
pts_out, pts_in, rim_out, rim_in = [], [], [], []
n = 7
for i in range(n + 1):
    a = math.radians(165 - (165 - 5) * i / n)
    w = 0.25 + 1.05 * math.sin(math.pi * i / n)      # taper to the tips
    pts_out.append((cx + (R + w) * math.cos(a), cy + (R + w) * math.sin(a)))
    pts_in.append((cx + (R - w) * math.cos(a), cy + (R - w) * math.sin(a)))
    rim_out.append((cx + (R + w + 0.3) * math.cos(a), cy + (R + w + 0.3) * math.sin(a)))
    rim_in.append((cx + (R + w - 0.45) * math.cos(a), cy + (R + w - 0.45) * math.sin(a)))
kit.prism("Head", pts_out + pts_in[::-1], 1.7, 2.9, steel, axis="z")
# bright worn edge along the outer rim of the arc
kit.prism("Rim", rim_out[1:-1] + rim_in[1:-1][::-1], 1.9, 3.0, steel_hi, axis="z",
          outline=False)

kit.finalize(__file__, "Tool4", views=("front", "q34"), tilt=48)
