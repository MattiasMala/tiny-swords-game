"""Windmill (Extra/Props/windmill.png): stone tower, wooden cap, red roof, 4 sails.

blender -b --factory-startup --python assets/Models/Props/windmill/build.py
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
masonry = kit.mat_tex("GreyMasonry", kit.tex_bricks(
    "greymasonry", sk.GREY_CREV, [sk.GREY, sk.GREY_L, sk.GREY_M, sk.GREY_D], hi=sk.GREY_HI,
    brick=(10, 6), size=(30, 30)))
wood = sk.wood(kit)
planks = kit.mat_tex("CapPlanks", kit.tex_planks(
    "capplanks", sk.WOOD_L, sk.WOOD, sk.WOOD_D, sk.WOOD_DK))
roofm = kit.mat_tex("RoofPanels", kit.tex_planks(
    "roofpanels", sk.RED_L, sk.RED, sk.RED_D, sk.RED_DK))
canvas = kit.mat_flat("Canvas", sk.CREAM)
dark = kit.mat_flat("DarkWood", sk.WOOD_DK)
crev = kit.mat_flat("Crev", sk.CREV)

# tapered stone tower
kit.lathe("Tower", [(10.0, 0.0), (9.6, 4.0), (9.0, 9.0), (8.2, 14.0), (7.7, 17.2)],
          sides=12, mat=masonry, tex_px=(30, 30))
# wooden belt at the tower top
kit.lathe("Belt", [(7.7, 17.0), (8.7, 17.6), (8.7, 18.8), (7.9, 19.5)], sides=10,
          mat=planks)
# plank cap storey + red cone roof
kit.cyl("Cap", (0, 0, 19.2), (0, 0, 23.2), 7.9, sides=10, mat=planks, cap=planks,
        tex_px=(48, 64))
kit.lathe("Roof", [(9.6, 22.8), (9.3, 23.6), (5.2, 27.6), (1.0, 30.6), (0.0, 31.2)],
          sides=10, mat=roofm, tex_px=(96, 32))

# arched door at the front base
RI, RO, SPRING = 3.2, 5.0, 5.4
kit.arch_ring("DoorFrame", RI, RO, SPRING, -11.2, -9.2, mat=masonry)
door_poly = [(x * 1.03, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -10.6, -9.9, planks,
          uv_fn=lambda co: ((co.x + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)
kit.cyl("DoorKnob", (0.9, -10.6, 3.2), (0.9, -11.3, 3.2), 0.55, sides=6, mat=dark,
        cap=dark, outline=False)

# small dark window on the right side (stone frame + dark inset)
kit.box("WindowFrame", (5.9, -4.1, 8.6), (9.9, -2.3, 11.9), masonry, rot=(0, 0, -112),
        bevel=0.35)
kit.box("Window", (6.85, -4.3, 9.1), (9.55, -2.3, 11.5), crev, rot=(0, 0, -112),
        outline=False, bevel=0.25)

# static axle; hub + 4 sails under a rotatable part pivoted at the hub centre
kit.cyl("Axle", (0, -6.0, 24.4), (0, -10.5, 25.0), 1.3, sides=6, mat=planks, cap=planks)
PV = (0.0, -12.6, 25.0)
pv = kit.part("sails", pivot=PV)
kit.cyl("Hub", (0, 3.1, 0), (0, -0.4, 0), 2.4, sides=8, mat=wood, cap=wood, parent=pv)
kit.cyl("HubNose", (0, -0.4, 0), (0, -1.3, 0), 0.8, sides=6, mat=dark, cap=dark,
        outline=False, parent=pv)

# sails in the sprite's X: wood spar + cream canvas lattice panel (pivot-relative coords)
for k, adeg in enumerate((19, 127, 213, 288)):
    a = math.radians(adeg)
    d = (math.cos(a), math.sin(a))          # along the spar, in XZ
    p = (-math.sin(a), math.cos(a))         # counterclockwise side: canvas

    def at(t, s, dd=d, pp=p):
        return (dd[0] * t + pp[0] * s, dd[1] * t + pp[1] * s)

    s0, s1 = at(1.0, 0.0), at(15.2, 0.0)
    kit.log(f"Spar{k}", (s0[0], 0.0, s0[1]), (s1[0], 0.0, s1[1]), 1.3, 1.2,
            up=(0, -1, 0), mat=wood, end=wood, seed=20 + k, jitter=0.08, bevel=0.3,
            parent=pv)
    poly = [at(4.2, 0.6), at(12.8, 0.6), at(12.8, 4.9), at(5.8, 4.9)]
    kit.prism(f"Sail{k}", poly, 0.6, 1.1, canvas, parent=pv)
    for j, t in enumerate((6.5, 9.5, 12.3)):
        b0, b1 = at(t, -0.6), at(t, 5.1)
        kit.log(f"Bar{k}_{j}", (b0[0], 0.4, b0[1]), (b1[0], 0.4, b1[1]), 0.65, 0.5,
                up=(0, -1, 0), mat=wood, end=wood, seed=30 + 3 * k + j, jitter=0.0,
                bevel=0.0, outline=False, parent=pv)

kit.finalize(__file__, "Windmill", views=("front", "q34"))
