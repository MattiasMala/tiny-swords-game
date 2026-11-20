"""Well (Extra/Props/well.png): round stone drum, posts with a red tile roof, crank + bucket."""
import math
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(HERE, ".."))
import tsw  # noqa: E402
import _stonekit as sk  # noqa: E402

kit = tsw.Kit.from_cli(family=None)
rng = random.Random(9)
WOOD = sk.wood(kit)
WEND = sk.wood_end(kit)
BRICK = kit.mat_tex("WellBrick", kit.tex_bricks(
    "wellbrick", sk.GREY_CREV, [sk.GREY, sk.GREY_M, sk.GREY_L, sk.GREY], hi=sk.GREY_HI))
CREV = kit.mat_flat("WellDark", sk.CREV)

# stone drum with dark water hole
kit.cyl("Drum", (0, 0, 0), (0, 0, 6.2), 7.5, sides=12, mat=BRICK, cap=BRICK, tex_px=(32, 30))
kit.cyl("Hole", (0, 0, 6.0), (0, 0, 6.45), 6.0, sides=12, mat=CREV, cap=CREV, outline=False)

# headframe: ridge along Y, gable end facing the -Y front (q34 camera shows it lower-left)
FRAME = kit.group("Headframe")
kit.log("PostF", (0.3, -8.9, 0), (0, -8.4, 16.5), 2.0, 2.0, mat=WOOD, end=WEND, seed=2,
        parent=FRAME)
kit.log("PostB", (-0.3, 8.9, 0), (0, 8.4, 16.5), 2.0, 2.0, mat=WOOD, end=WEND, seed=4,
        parent=FRAME)

# gabled red tile roof, ridge along the post axis
roof = kit.GableRoof(5.2, 18.0, 3.6, -7.6, 7.6, overhang=0.9, axis="y")
TILE = sk.red_tile(kit)
kit.roof_tiles(roof, 1, "Roof_E", tile_mat=TILE, margin=1.5, parent=FRAME)
kit.roof_tiles(roof, -1, "Roof_W", tile_mat=TILE, margin=1.5, parent=FRAME)
for side, sn in ((1, "E"), (-1, "W")):
    for yb, en in ((-8.9, "F"), (8.9, "B")):
        p0 = roof.point(side, -2.2, yb + rng.uniform(-0.2, 0.2), 1.9)
        p1 = roof.point(side, roof.L + 0.8, yb + rng.uniform(-0.3, 0.3), 1.6)
        kit.log(f"Barge_{en}{sn}", p0, p1, 2.4, 2.4, up=roof.normal(side), mat=WOOD,
                end=WEND, seed=rng.randrange(999), parent=FRAME)

# crank axle with rope coil, crank handle at the back-right
kit.cyl("Axle", (0, -8.4, 12.6), (0, 8.4, 12.6), 0.95, sides=8, mat=WOOD, cap=WEND,
        parent=FRAME)
ROPE = kit.mat_flat("Rope", sk.CREAM_SH)
for k in range(4):
    y = -1.3 + k * 0.78
    kit.cyl(f"Coil{k}", (0, y, 12.6), (0, y + 0.62, 12.6), 1.35, sides=8, mat=ROPE,
            cap=ROPE, outline=False, parent=FRAME)
kit.log("CrankArm", (0, 8.6, 12.6), (2.6, 9.0, 11.1), 1.1, 1.1, mat=WOOD, end=WEND,
        outline=False, seed=6, parent=FRAME)
kit.log("CrankHandle", (2.6, 9.0, 11.1), (2.6, 10.4, 11.1), 1.0, 1.0, mat=WOOD, end=WEND,
        outline=False, seed=8, parent=FRAME)

# bucket hanging from a short rope
DROPE = kit.mat_flat("RopeDown", sk.WOOD_DK)
kit.cyl("RopeDown", (0, 0.3, 12.6), (0, 0.3, 10.4), 0.28, sides=6, mat=DROPE, cap=DROPE,
        outline=False, parent=FRAME)
kit.lathe("Bucket", [(0.0, 0.0), (2.0, 0.12), (2.9, 3.4)], center=(0, 0.3, 7.2), sides=10,
          mat=WOOD, parent=FRAME)
kit.cyl("BucketTop", (0, 0.3, 10.4), (0, 0.3, 10.63), 2.4, sides=10, mat=CREV, cap=CREV,
        outline=False, parent=FRAME)
kit.finalize(__file__, "Well", views=("q34", "front"))
