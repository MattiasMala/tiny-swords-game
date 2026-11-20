"""Camp (Extra/Buildings/<Color>/Camp.png): two striped tents, campfire, weapon rack,
crates and a palisade stake fence.

blender -b --factory-startup --python assets/Models/ExtraBuildings/Camp/build.py -- --color Blue
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
import tsw  # noqa: E402
from mathutils import Vector  # noqa: E402

kit = tsw.Kit.from_cli(family="extra")
rng = random.Random(12)

# ---------------------------------------------------------------- materials
WOOD = kit.mat_tex("CWood", kit.tex_grain(
    "cwood", (204, 146, 87), [(207, 137, 53), (219, 156, 104), (169, 108, 79), (152, 105, 78)]))
WEND = kit.mat_tex("CEnd", kit.tex_rings("cend", (207, 137, 53), (152, 105, 78), (111, 73, 64)))
# flat colours are free in the game palette; the dark crates/logs/grips don't need grain
DWOOD = kit.mat_flat("DarkWood", (116, 82, 70))
CANVAS = kit.mat_tex("Canvas", kit.tex_grain(
    "canvas", (239, 225, 171), [(232, 206, 145), (232, 206, 145), (213, 181, 131), (209, 179, 144)], n=24))


def stripes_mat(name, light, body):
    """Two wide vertical gore stripes with dark seams (one texture repeat = 2 gores)."""
    a = kit._canvas(32, 32, body)
    dk = kit.c((72, 88, 132))
    a[:, 0:16, :3] = kit.c(light)
    a[:, 0, :3] = dk
    a[:, 16, :3] = dk
    return kit.mat_tex(name, kit.image(name.lower(), a))


STRIPES_BIG = stripes_mat("StripesBig", (99, 183, 186), (71, 149, 167))
STRIPES_SMALL = stripes_mat("StripesSmall", (239, 225, 171), (71, 149, 167))
NAVY = kit.mat_flat("Navy", (72, 88, 132))
NAVY2 = kit.mat_flat("Navy2", (76, 92, 139))
TEAM = kit.mat_flat("TeamC", (71, 149, 167))
TEAML = kit.mat_flat("TeamL", (99, 183, 186))
IRON = kit.mat_flat("IronC", (124, 124, 134), rough=0.55)
IRONL = kit.mat_flat("IronL", (167, 171, 180), rough=0.5)


# ---------------------------------------------------------------- tents
def scallops(prefix, cx, cy, r, z, n, size=1.5):
    for i in range(n):
        a = 2 * math.pi * i / n
        o = kit.prism(f"{prefix}{i}", [(-size * 0.62, 0.5), (size * 0.62, 0.5), (0, -size)],
                      -0.25, 0.25, NAVY2, axis="y", outline=False)
        o.location = (cx + r * math.cos(a), cy + r * math.sin(a), z)
        o.rotation_euler = (0, 0, a + math.pi / 2)


def tent(prefix, cx, cy, wall_r, wall_z, apex_z, pole_top, flag_len, stripes, sides=12):
    kit.lathe(f"{prefix}Wall", [(wall_r, 0), (wall_r - 0.5, wall_z * 0.4), (wall_r - 1.3, wall_z)],
              center=(cx, cy, 0), sides=sides, mat=CANVAS, tex_px=(32, 64))
    rim = wall_r + 1.3
    cone = [(rim, wall_z - 0.9), (rim + 0.05, wall_z + 0.6), (rim - 0.5, wall_z + 1.0)]
    steps = 4
    for i in range(1, steps + 1):
        t = i / steps
        rr = (rim - 0.5) * (1 - t) ** 1.25
        cone.append((rr, wall_z + 1.0 + (apex_z - wall_z - 1.0) * t))
    # exactly 5 texture repeats around = 10 gores, so the seam tiles cleanly
    circ = 2 * math.pi * (rim + 0.05)
    kit.lathe(f"{prefix}Cone", cone, center=(cx, cy, 0), sides=sides,
              mats=[stripes, NAVY], mat_per_segment=[1, 1] + [0] * steps,
              tex_px=(circ * tsw.DENS / 5, 32))
    scallops(f"{prefix}Scallop", cx, cy, rim - 0.1, wall_z - 0.9, 10)
    # pole, finial cube and pennant flag
    kit.cyl(f"{prefix}Pole", (cx, cy, apex_z - 2.5), (cx, cy, pole_top), 0.75, sides=6,
            mat=WOOD, cap=WEND)
    kit.box(f"{prefix}Knob", (cx - 1.1, cy - 1.1, apex_z - 0.4), (cx + 1.1, cy + 1.1, apex_z + 1.6),
            WOOD, bevel=0.35)
    fl = flag_len
    flag = kit.prism(f"{prefix}Flag", [(0, 0), (0, 2.9), (fl, 3.7), (fl * 0.72, 1.9), (fl * 0.97, 0.3)],
                     -0.22, 0.22, TEAM, axis="y")
    flag.location = (cx + 0.5, cy, pole_top - 3.3)
    flag.rotation_euler = (0, math.radians(6), math.radians(-12))
    kit.box(f"{prefix}Cap", (cx - 0.8, cy - 0.8, pole_top - 0.3), (cx + 0.8, cy + 0.8, pole_top + 0.9),
            WOOD, bevel=0.3)


T1 = (-8.0, 5.0)   # big tent
T2 = (18.5, 8.5)   # small tent
tent("T1", T1[0], T1[1], 11.6, 11.3, 28.6, 34.2, 7.4, STRIPES_BIG)
tent("T2", T2[0], T2[1], 8.4, 8.2, 20.8, 25.6, 5.6, STRIPES_SMALL)

# ---------------------------------------------------------------- big tent entrance
front = T1[1] - 11.3
panel = [(-3.7, 0), (3.7, 0), (3.9, 3.6), (2.1, 6.4), (0, 7.3), (-2.1, 6.4), (-3.9, 3.6)]
kit.prism("DoorHole", [(x + T1[0], z) for x, z in panel], front - 0.05, front + 1.8,
          kit.mat_flat("Dark", (22, 28, 46)), axis="y", outline=False)
# crates just inside the opening
kit.box("InCrate1", (T1[0] - 2.8, front + 2.1, 0), (T1[0] + 1.6, front + 5.4, 3.6), DWOOD)
kit.box("InCrate2", (T1[0] + 0.6, front + 2.5, 0), (T1[0] + 4.0, front + 5.2, 2.8), DWOOD)
# drape rolls either side, tied with team bands
for sx in (-1, 1):
    x = T1[0] + sx * 5.6
    yw = T1[1] - math.sqrt(max(11.3 ** 2 - (x - T1[0]) ** 2, 1)) - 0.6
    kit.cyl(f"Drape{sx}", (x, yw, 10.6), (x + sx * 0.9, yw - 0.3, 0.4), 1.5, sides=9,
            mat=CANVAS, cap=CANVAS, r1=1.0)
    kit.cyl(f"Tie{sx}", (x + sx * 0.6, yw - 0.25, 4.3), (x + sx * 0.7, yw - 0.3, 2.9), 1.25,
            sides=9, mat=TEAM, cap=TEAM, outline=False)

# shield banner over the entrance, hung from a wood bar
bar_y = T1[1] - 10.9
kit.log("BannerBar", (T1[0] - 5.4, bar_y, 15.2), (T1[0] + 5.4, bar_y, 15.0), 1.5, 1.5,
        seed=31, jitter=0.1, bevel=0.3, mat=WOOD, end=WEND)
sh_poly = [(-3.2, 7.0), (3.2, 7.0), (3.2, 2.5), (0, 0), (-3.2, 2.5)]
SHIELD = kit.mat_tex("Shield", kit.tex_sprite("shield", "Extra/Buildings/Blue/Camp.png", (71, 71, 92, 91)))
shield = kit.prism("Banner", sh_poly, -0.35, 0.35, SHIELD, axis="y",
                   uv_fn=lambda co: (0.5 + co.x / 6.4, (co.z + 0.1) / 7.2))
shield.location = (T1[0], T1[1] - 13.75, 8.2)

# ---------------------------------------------------------------- campfire
STONE = kit.mat_tex("FStone", kit.tex_speckle(
    "fstone", (225, 212, 189), [(196, 182, 177), (169, 138, 117), (214, 182, 165)], density=0.18))
FIRE = (3.0, -14.5)
kit.cyl("Hearth", (FIRE[0], FIRE[1], 0), (FIRE[0], FIRE[1], 0.7), 3.8, sides=12,
        mat=kit.mat_flat("Char", (71, 65, 68)), cap=kit.mat_flat("Char2", (47, 45, 49)), outline=False)
for i in range(8):
    a = 2 * math.pi * i / 8 + 0.3
    r = 4.9 + rng.uniform(-0.3, 0.3)
    kit.blob(f"FireStone{i}", (FIRE[0] + r * math.cos(a), FIRE[1] + r * math.sin(a), 1.0),
             (1.8, 1.5, 1.3), STONE, subdiv=1, jitter=0.18, seed=60 + i)
for i, aa in enumerate((0.3, 1.9)):
    kit.cyl(f"FireLog{i}", (FIRE[0] - 2.6 * math.cos(aa), FIRE[1] - 2.6 * math.sin(aa), 1.1),
            (FIRE[0] + 2.6 * math.cos(aa), FIRE[1] + 2.6 * math.sin(aa), 1.5), 0.95, sides=6,
            mat=DWOOD, cap=WEND)
# the flames are a 2D flipbook effect in game, not geometry
kit.fx("fire", (FIRE[0], FIRE[1], 0.6))
import bpy  # noqa: E402

# ---------------------------------------------------------------- weapon rack
rack = kit.group("Rack", location=(16.0, -7.0, 0))
rack.rotation_euler = (math.radians(-7), 0, math.radians(14))
for sx in (-1, 1):
    kit.log(f"RackPost{sx}", (sx * 4.6, 1.4, 0), (sx * 4.6, -0.8, 10.6), 1.5, 1.5,
            seed=rng.randrange(999), parent=rack, mat=WOOD, end=WEND)
    kit.log(f"RackBrace{sx}", (sx * 4.6, -0.9, 10.3), (sx * 5.3, 4.8, 0), 1.3, 1.3,
            seed=rng.randrange(999), parent=rack, mat=WOOD, end=WEND)
kit.log("RackTop", (-5.6, -0.7, 9.9), (5.6, -0.8, 9.7), 1.4, 1.7, seed=8, parent=rack,
        mat=WOOD, end=WEND)
kit.log("RackBot", (-5.4, 0.9, 1.4), (5.4, 0.9, 1.5), 1.3, 2.0, seed=9, parent=rack,
        mat=WOOD, end=WEND)
for i, x in enumerate((-3.3, -1.1, 1.1)):
    kit.cyl(f"Spear{i}", (x, 1.0, 0.8), (x, -0.9, 12.6), 0.45, sides=6, parent=rack,
            mat=WOOD, cap=WEND)
    kit.cyl(f"SpearBand{i}", (x, 0.55, 5.2), (x, 0.4, 6.6), 0.62, sides=6, parent=rack,
            mat=TEAM, cap=TEAM, outline=False)
    kit.lathe(f"SpearHead{i}", [(0, 0), (0.75, 1.3), (0.45, 2.7), (0, 4.1)],
              center=(x, -1.0, 12.4), sides=7, mat=IRONL, parent=rack)
for i, x in enumerate((2.9, 4.4)):
    sw = kit.group(f"Sword{i}", parent=rack, location=(x, -0.6, 8.2))
    sw.rotation_euler = (math.radians(-6), math.radians(5 - 10 * i), 0)
    kit.prism(f"Blade{i}", [(-0.55, -0.4), (0.55, -0.4), (0.55, -6.0), (0, -7.2), (-0.55, -6.0)],
              -0.16, 0.16, IRONL, axis="y", parent=sw)
    kit.prism(f"BladeMid{i}", [(-0.14, -0.6), (0.14, -0.6), (0.14, -6.2), (-0.14, -6.2)],
              -0.22, 0.22, IRON, axis="y", parent=sw, outline=False)
    kit.box(f"Guard{i}", (-1.05, -0.3, -0.5), (1.05, 0.3, 0.1), IRON, parent=sw, outline=False)
    kit.cyl(f"Grip{i}", (0, 0, 0.1), (0, 0, 1.6), 0.35, sides=7, mat=DWOOD, cap=DWOOD, parent=sw)
    kit.box(f"Pommel{i}", (-0.4, -0.4, 1.6), (0.4, 0.4, 2.4), IRON, parent=sw, outline=False)

# ---------------------------------------------------------------- crates
PLANK = kit.mat_tex("CPlank", kit.tex_planks("cplank", (207, 137, 53), (204, 146, 87), (149, 92, 60), (78, 55, 58)))


def crate(prefix, cx, cy, w, d, h, cloth=False, band=False, yaw=0.0):
    g = kit.group(prefix, location=(cx, cy, 0))
    g.rotation_euler = (0, 0, math.radians(yaw))
    kit.box(f"{prefix}Body", (-w / 2, -d / 2, 0), (w / 2, d / 2, h), PLANK, parent=g)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.log(f"{prefix}E{sx}{sy}", (sx * w / 2, sy * d / 2, 0), (sx * w / 2, sy * d / 2, h + 0.2),
                    1.1, 1.1, seed=rng.randrange(999), jitter=0.08, bevel=0, parent=g,
                    mat=WOOD, end=WEND)
    kit.log(f"{prefix}RimF", (-w / 2 - 0.3, -d / 2, h), (w / 2 + 0.3, -d / 2, h), 0.9, 1.1,
            seed=rng.randrange(999), jitter=0.07, bevel=0, parent=g, mat=WOOD, end=WEND)
    kit.log(f"{prefix}RimL", (-w / 2, -d / 2 - 0.3, h), (-w / 2, d / 2 + 0.3, h), 0.9, 1.1,
            seed=rng.randrange(999), jitter=0.07, bevel=0, parent=g, mat=WOOD, end=WEND)
    if cloth:
        kit.box(f"{prefix}Cloth", (-w / 2 - 0.5, -d / 2 - 0.5, h + 0.1), (w / 2 - 0.9, d / 2 + 0.3, h + 1.1),
                TEAM, bevel=0.2)
        flap = kit.prism(f"{prefix}Flap", [(-1.9, 0), (1.9, 0), (1.6, -2.6), (0, -3.8), (-1.6, -2.6)],
                         -0.3, 0.3, TEAM, axis="y")
        flap.parent = g
        flap.location = (-w / 2 + 2.2, -d / 2 - 0.35, h)
    if band:
        kit.box(f"{prefix}Band", (-w / 2 - 0.25, -d / 2 - 0.25, h * 0.35), (w / 2 + 0.25, d / 2 + 0.25, h * 0.62),
                TEAM, outline=False)


crate("CrateA", -16.5, -7.0, 6.6, 6.0, 6.4, cloth=True, yaw=8)
crate("CrateB", -9.0, -12.0, 4.8, 4.4, 3.4, band=True, yaw=-12)
crate("CrateC", -20.5, -0.5, 4.2, 4.0, 3.8, band=True, yaw=18)

# ---------------------------------------------------------------- palisade fence


def stake(x, y, h, lean=0.0, seed=0):
    prof = [(1.32, 0), (1.28, h * 0.50), (1.45, h * 0.58), (0.9, h * 0.72), (0, h)]
    o = kit.lathe(f"Stake_{x:.0f}_{y:.0f}_{seed}", prof, center=(x, y, 0), sides=7, mat=WOOD)
    o.rotation_euler = (math.radians(rng.uniform(-3, 3)), math.radians(rng.uniform(-3, 3)), 0)
    return o


def fence_banner(prefix, x, y, yaw):
    g = kit.group(prefix, location=(x, y, 3.4))
    g.rotation_euler = (0, 0, math.radians(yaw))
    kit.prism(f"{prefix}Cloth", [(-1.7, 0.1), (1.7, 0.1), (1.7, -2.4), (0.85, -3.3), (0, -2.5),
                                 (-0.85, -3.3), (-1.7, -2.4)], -0.25, 0.25, TEAM, axis="y", parent=g)
    kit.box(f"{prefix}Trim", (-1.8, -0.3, -0.5), (1.8, 0.3, 0.3), TEAML, parent=g, outline=False)


chainL = [(-26.0, 3.0), (-23.0, -8.0), (-15.0, -16.5), (-4.5, -20.5)]
chainR = [(10.5, -19.5), (18.0, -14.5), (24.0, -6.5), (26.5, 4.0)]
for cname, chain in (("L", chainL), ("R", chainR)):
    for si in range(len(chain) - 1):
        (x0, y0), (x1, y1) = chain[si], chain[si + 1]
        seg = Vector((x1 - x0, y1 - y0, 0))
        n = max(2, int(seg.length / 3.8))
        for i in range(n + (1 if si == len(chain) - 2 else 0)):
            t = i / n
            h = rng.uniform(6.6, 8.2)
            tall = (i % 3 == 1)
            stake(x0 + seg.x * t + rng.uniform(-0.3, 0.3), y0 + seg.y * t + rng.uniform(-0.3, 0.3),
                  h + (1.3 if tall else 0), seed=rng.randrange(999))
            if tall:
                xx, yy = x0 + seg.x * t, y0 + seg.y * t
                kit.cyl(f"Band_{cname}{si}{i}", (xx, yy, h * 0.62), (xx, yy, h * 0.62 + 1.3), 1.42,
                        sides=7, mat=TEAM, cap=TEAM, outline=False)
        # rail behind the stakes
        inward = Vector((-seg.y, seg.x, 0)).normalized() * 1.1
        kit.log(f"Rail_{cname}{si}", (x0 + inward.x, y0 + inward.y, 3.4), (x1 + inward.x, y1 + inward.y, 3.3),
                1.1, 1.7, seed=rng.randrange(999), jitter=0.1, bevel=0.25, mat=WOOD, end=WEND)

fence_banner("FB1", -10.0, -18.9, -22)
fence_banner("FB2", 13.5, -18.2, 30)

# gentle fill from the camera side so fronts are not flat black
fill_data = bpy.data.lights.new("FillSun", "SUN")
fill_data.energy = 1.0
fill_data.angle = math.radians(40)
fill = bpy.data.objects.new("FillSun", fill_data)
kit.coll.objects.link(fill)
fill.rotation_euler = (math.radians(55), 0, math.radians(30))

kit.finalize(__file__, "Camp", views=("q15", "front"), tilt=64)
