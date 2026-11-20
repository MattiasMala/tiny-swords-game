"""Meat resource pickup (Terrain/Resources/Meat/Meat Resource/Meat Resource.png):
marbled steak with a bone cross-section, lying on a tan fat/bone slab.

blender -b --factory-startup --python assets/Models/Resources/meat_resource/build.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _res  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

# sprite palette
MEAT = (239, 81, 92)       # ef515c red top
MEAT_L = (249, 133, 108)   # f9856c marbling
MEAT_HI = (255, 188, 136)  # ffbc88 light streaks
CRUST = (144, 78, 124)     # 904e7c dark rim
CRUST_L = (180, 80, 118)   # b45076
FAT = (213, 181, 131)      # d5b583 tan slab
BONE = (239, 225, 171)     # efe1ab pale bone

# ~14 units wide (47x36 px), slanted upper-left -> lower-right like the sprite
marble = kit.mat_tex("Marbled", kit.tex_grain(
    "marbled", MEAT, [MEAT_L] * 3 + [MEAT_HI] + [CRUST_L] * 2, n=22, seed=9))

# tan fat/bone slab underneath, peeking out lower-right
kit.prism("Slab", _res.ellipse(0.8, -0.9, 6.6, 4.4, rot_deg=-18, n=14, seed=3), 0, 1.4,
          kit.mat_flat("Fat", FAT), axis="z")
# dark crust band, then the marbled red steak on top, shifted up-left
kit.prism("Crust", _res.ellipse(-0.4, 0.5, 5.9, 3.9, rot_deg=-18, n=14, seed=4), 1.3, 2.5,
          kit.mat_flat("Crust", CRUST), axis="z")
kit.prism("Steak", _res.ellipse(-0.5, 0.6, 5.6, 3.7, rot_deg=-18, n=14, seed=5), 2.5, 3.5,
          marble, axis="z")

# bone cross-section poking through the steak
bone = kit.mat_flat("Bone", BONE)
kit.cyl("Bone", (-3.1, 1.6, 1.4), (-3.1, 1.6, 4.1), 1.3, sides=9, mat=bone, cap=bone)
kit.cyl("BoneHole", (-3.1, 1.6, 4.1), (-3.1, 1.6, 4.18), 0.55, sides=7,
        mat=kit.mat_flat("BoneHole", tsw.OUT), cap=kit.mat_flat("BoneHole", tsw.OUT),
        outline=False)

kit.finalize(__file__, "MeatResource", views=("front", "q34"), tilt=48)
