"""Wood resource (Terrain/Resources/Wood/Wood Resource/Wood Resource.png): dropped log
pickup, one chunky log lying on the ground with a cut branch stub and ringed end grain."""
import os
import sys

D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(D, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(D, "..", "..", "Nature"))
import tsw  # noqa: E402
import _trees as T  # noqa: E402

kit = tsw.Kit.from_cli(family=None)

bark = kit.mat_tex("LogBark", kit.tex_grain(
    "logbark", T.LOG_L, [T.LOG_M, T.LOG_M, T.LOG_M, T.LOG_D, T.LOG_END], n=30, seed=14))
end = kit.mat_tex("LogEnd", kit.tex_rings("logend", T.LOG_END, T.LOG_L, T.LOG_D, size=24))

kit.cyl("Log", (-4.4, -3.1, 3.5), (4.8, 2.5, 3.3), 3.5, sides=10, r1=3.3, jitter=0.12,
        seed=3, mat=bark, cap=end)
kit.cyl("Stub", (1.6, 0.5, 5.6), (2.4, -0.2, 7.6), 1.2, sides=7, r1=1.05, jitter=0.1,
        seed=4, mat=bark, cap=end)

kit.finalize(__file__, "WoodResource", views=("front", "q34"), tilt=45)
