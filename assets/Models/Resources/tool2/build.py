"""Tool 2 pickup (Terrain/Resources/Tools/Tool_02.png): hand axe lying flat, steel
head fanning out to the upper-right with a bright cutting edge, small dark socket
with the handle's tan end poking up, wooden handle to the lower-left.

blender -b --factory-startup --python assets/Models/Resources/tool2/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

wood = _res.tool_wood(kit, "AxeWood", base=_res.WOOD_D, streaks=(_res.WOOD, _res.WOOD_DK))
steel = kit.mat_flat("Steel", _res.STEEL)
steel_hi = kit.mat_flat("SteelHi", _res.STEEL_HI)
socket = kit.mat_flat("Socket", _res.STEEL_DK)

# wooden handle running to the lower-left, lying on the ground
kit.cyl("Handle", (0.8, 0.7, 2.0), (-3.8, -3.3, 0.9), 0.95, sides=8, mat=wood, cap=wood,
        jitter=0.05, seed=4)
# small dark socket block at the top of the handle
kit.box("Socket", (-0.1, -0.3, 1.2), (2.0, 1.8, 3.0), socket, bevel=0.3, rot=(0, 0, -42))
# tan handle end poking out of the socket
kit.cyl("Knob", (0.9, 0.7, 3.0), (1.0, 0.8, 3.8), 0.6, sides=8,
        mat=wood, cap=kit.mat_flat("KnobEnd", _res.WOOD_L))
# steel blade fanning out to the upper-right, lying flat
blade = [(0.7, -1.0), (3.3, 0.3), (4.7, 2.3), (4.3, 4.0), (2.5, 3.6), (0.3, 1.7)]
kit.prism("Blade", blade, 1.3, 2.7, steel, axis="z")
# bright cutting edge along the outer rim
edge = [(4.7, 2.1), (5.15, 2.4), (4.7, 4.4), (4.25, 4.05)]
kit.prism("Edge", edge, 1.4, 2.6, steel_hi, axis="z", outline=False)

kit.finalize(__file__, "Tool2", views=("front", "q34"), tilt=48)
