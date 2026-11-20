"""Tool 1 pickup (Terrain/Resources/Tools/Tool_01.png): wooden mallet lying on the
ground, head toward the upper-right, dark handle toward the lower-left.

blender -b --factory-startup --python assets/Models/Resources/tool1/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

wood = _res.tool_wood(kit)
end = _res.tool_wood_end(kit)
dark = kit.mat_flat("Haft", _res.WOOD_DK)

# head lying flat, light end-grain face toward the lower-right front
kit.cyl("Head", (-2.1, 2.0, 2.1), (2.5, -2.1, 2.0), 2.1, sides=10, mat=wood, cap=end,
        jitter=0.08, seed=3)
# dark handle running to the lower-left, resting on the ground
kit.cyl("Handle", (0.4, 0.4, 2.2), (-3.4, -3.3, 1.0), 0.95, sides=8, mat=dark, cap=dark,
        jitter=0.05, seed=5)

kit.finalize(__file__, "Tool1", views=("front", "q34"), tilt=48)
