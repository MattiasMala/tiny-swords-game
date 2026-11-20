"""Fallen log (Extra/Props/fallen_log.png): hollow mossy trunk with a branch stub."""
import math
import os
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(BASE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(BASE, ".."))
import tsw  # noqa: E402
import _common_wood as cw  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = kit.mat_tex("LogBark", kit.tex_grain("log_bark", cw.WD3, [cw.WM, cw.WD0, cw.STR0, cw.WO],
                                            n=30, seed=19))
moss = cw.moss(kit)

R = 3.3
# main trunk along Y, open end toward the viewer-left (-Y), tapered to the branch end
kit.cyl("Trunk", (0, -6.2, R), (0.4, 7.0, R + 0.5), R, sides=12, mat=bark,
        cap=bark, jitter=0.18, seed=3, r1=2.7)

# open end: pale rim ring + dark bore
rim = kit.lathe("Rim", [(2.3, 0), (3.45, 0.15), (3.45, 1.1), (2.3, 1.2)],
                sides=12, mat=cw.plank(kit))
rim.location = (0, -6.4, R)
rim.rotation_euler = (math.radians(90), 0, 0)
bore = kit.cyl("Bore", (0, -7.75, R), (0, -5.2, R), 2.35, sides=12,
               mat=kit.mat_flat("BoreDark", (47, 45, 49)),
               cap=kit.mat_flat("BoreDark", (47, 45, 49)), up=(0, 0, 1), outline=False)

# branch stub near the high end
kit.cyl("Stub", (0.3, 4.6, R + 2.2), (0.0, 6.3, R + 5.0), 1.0, sides=8, mat=bark,
        cap=cw.rings_gold(kit), jitter=0.1, seed=7, r1=0.85)

# moss patches draped on top
kit.blob("Moss1", (-0.4, -2.6, 2 * R - 0.4), (2.0, 2.6, 0.9), moss, jitter=0.2, seed=11)
kit.blob("Moss2", (0.8, 2.8, 2 * R - 0.1), (1.3, 1.7, 0.7), moss, jitter=0.25, seed=12)
kit.blob("Moss3", (-1.9, 0.6, 2 * R - 1.1), (0.9, 1.2, 0.6), moss, jitter=0.25, seed=13)

kit.finalize(__file__, "fallen_log", views=("q34", "front"))
