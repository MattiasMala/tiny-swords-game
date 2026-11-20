"""Scarecrow (Extra/Props/scarecrow.png): straw man, hat, red scarf, patched tunic."""
import math
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = cw.bark(kit)
straw = cw.straw_bright(kit)
straw_end = kit.mat_tex("StrawEnd", kit.tex_speckle(
    "straw_end", (229, 201, 84), cw.BRIGHT_STRAW, density=0.3, seed=6))
tunic = kit.mat_tex("Tunic", kit.tex_speckle(
    "tunic", cw.WR, [(169, 108, 79), (149, 92, 60)], density=0.1, seed=9))
scarf = kit.mat_flat("Scarf", cw.SCARF1)
hat = kit.mat_tex("Hat", cw.tex_hgrain(kit, "hat", (229, 194, 88),
                                       [(220, 170, 70), (249, 204, 99), (207, 137, 53)],
                                       n=30, seed=11))

# post
kit.cyl("Post", (0, 0, 0), (0, 0, 5.6), 0.95, sides=8, mat=bark, cap=bark)

# straw skirt + tunic torso
kit.lathe("Skirt", [(3.3, 4.6), (2.9, 5.4), (2.2, 7.6)], sides=11, mat=straw)
kit.lathe("Torso", [(3.1, 7.0), (2.9, 9.5), (2.35, 12.8)], sides=10, mat=tunic)

# arms: tunic sleeves with straw hands
kit.cyl("Arms", (-7.5, 0, 11.6), (7.5, 0, 11.6), 1.3, sides=8, mat=tunic, cap=tunic,
        up=(0, 0, 1), jitter=0.08, seed=4)
for sx in (-1, 1):
    kit.cyl(f"Hand{sx}", (sx * 7.3, 0, 11.6), (sx * 9.3, 0, 11.3), 1.05, sides=8,
            mat=straw, cap=straw_end, up=(0, 0, 1), jitter=0.12, seed=5 + sx, r1=0.8)

# scarf: ring + hanging tail
kit.lathe("ScarfRing", [(1.9, 12.6), (2.6, 13.3), (1.8, 13.9)], sides=10, mat=scarf)
kit.box("ScarfTail", (0.5, -2.7, 10.4), (2.2, -1.9, 12.9), scarf, rot=(0, 8, 0))

# head + eyes
kit.blob("Head", (0, 0, 15.3), (2.55, 2.4, 2.5), straw, jitter=0.07, seed=3,
         flatten_bottom=False)
eye = kit.mat_flat("Eye", cw.WD0)
for sx in (-1, 1):
    kit.cyl(f"Eye{sx}", (sx * 0.95, -2.5, 15.5), (sx * 0.95, -1.9, 15.5), 0.36, sides=8,
            mat=eye, cap=eye, outline=False)

# hat: brim disc + crown dome with an orange band
hz = 16.9
brim = kit.lathe("Brim", [(2.6, 0.0), (4.3, 0.1), (4.3, 0.75), (2.5, 0.85)],
                 center=(0, 0, hz), sides=12, mat=hat, tex_px=(64, 32))
kit.lathe("Band", [(2.62, 0.8), (2.62, 1.6)], center=(0, 0, hz), sides=12,
          mat=kit.mat_flat("BandOrange", cw.WO))
kit.lathe("Crown", [(2.55, 0.8), (2.3, 2.3), (1.5, 3.2), (0.0, 3.5)],
          center=(0, 0, hz), sides=12, mat=hat, tex_px=(64, 32))

# patch on the tunic
kit.box("Patch", (0.7, -3.2, 8.1), (2.5, -2.5, 9.9), kit.mat_flat("Patch", cw.PATCH1),
        outline=False, rot=(0, -10, 0))

kit.finalize(__file__, "scarecrow", views=("front", "q34"))
