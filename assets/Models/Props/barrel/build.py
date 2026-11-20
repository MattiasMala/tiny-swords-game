"""Barrel (Extra/Props/barrel.png): bulging stave barrel, two iron bands, golden lid."""
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

staves = kit.mat_tex("Staves", kit.tex_planks(
    "staves", cw.WH, cw.WO, cw.WR, cw.WD1, planks=4, size=(24, 32)))

profile = [(4.3, 0.0), (4.8, 1.0), (5.1, 2.4), (5.3, 4.3), (5.1, 6.2), (4.8, 7.6), (4.3, 8.9)]
kit.lathe("Body", profile, sides=14, mat=staves, tex_px=(24, 32))

iron = cw.iron(kit)
for nm, zc, r in (("BandLow", 1.5, 4.95), ("BandHigh", 7.4, 4.95)):
    kit.lathe(nm, [(r + 0.25, zc - 0.75), (r + 0.45, zc), (r + 0.25, zc + 0.75)],
              sides=14, mat=iron, tex_px=(32, 32))

kit.cyl("Lid", (0, 0, 8.45), (0, 0, 9.1), 3.95, sides=14, mat=staves,
        cap=cw.rings_warm(kit), tex_px=(24, 32))

kit.finalize(__file__, "barrel", views=("front", "q34"))
