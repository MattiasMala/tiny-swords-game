"""Shared palette + helpers for the stone/structure props (family=None, Blue palette only).

Colours sampled from assets/Extra/Props/*.png with PIL.
"""
import math
import random

import tsw

# warm sand stone (ruins, menhir, obelisk, boulder, statue)
SAND_HI = (214, 182, 165)
SAND_L = (188, 169, 134)
SAND = (173, 160, 129)
SAND_M = (169, 156, 122)
SAND_W = (169, 138, 117)   # warm brown face
SAND_D = (109, 94, 81)
SAND_DD = (94, 84, 85)
SAND_CARVE = (104, 82, 78)  # carved rune lines
CREV = (47, 45, 49)        # deep seams

# cool grey stone (grave, pebbles, campfire ring, well, windmill tower)
GREY_HI = (214, 182, 165)
GREY_L = (187, 174, 147)
GREY = (152, 142, 132)
GREY_M = (140, 131, 121)
GREY_D = (110, 118, 117)
GREY_DD = (97, 91, 89)
GREY_CREV = (51, 61, 65)

# pinkish marble (column)
MARBLE_HI = (228, 198, 188)
MARBLE_L = (214, 182, 165)
MARBLE = (209, 179, 144)
MARBLE_M = (187, 174, 147)
MARBLE_D = (152, 142, 132)

MOSS_L = (161, 183, 76)
MOSS = (125, 161, 71)
MOSS_D = (110, 126, 83)

# warm wood (shrine, well, windmill, campfire logs)
WOOD_HI = (207, 137, 53)
WOOD_L = (204, 146, 87)
WOOD = (149, 92, 60)
WOOD_D = (108, 81, 58)
WOOD_DK = (78, 55, 58)

# red roof / banner
RED_L = (222, 84, 84)
RED = (204, 80, 80)
RED_D = (141, 72, 72)
RED_DK = (101, 50, 59)

# cream canvas (windmill sails, tent)
CREAM_HI = (246, 226, 202)
CREAM = (248, 212, 166)
CREAM_L = (239, 225, 171)
CREAM_M = (233, 188, 127)
CREAM_D = (218, 181, 112)
CREAM_SH = (208, 152, 98)

BONE_HI = (255, 242, 226)
BONE = (246, 226, 202)
BONE_M = (225, 212, 189)
BONE_SH = (214, 182, 165)

FLAME_Y = (255, 220, 0)
FLAME_O = (246, 112, 62)
FLAME_HI = (253, 224, 134)


# ------------------------------------------------------------ materials
def sand(kit):
    return kit.mat_tex("SandStone", kit.tex_speckle(
        "sandstone", SAND, [SAND_L] * 3 + [SAND_M] * 3 + [SAND_HI, SAND_D], density=0.10, seed=9))


def sand_dark(kit):
    return kit.mat_tex("SandDark", kit.tex_speckle(
        "sanddark", SAND_W, [SAND_D] * 2 + [SAND_M, (132, 102, 85)], density=0.12, seed=13))


def grey(kit):
    return kit.mat_tex("GreyStone", kit.tex_speckle(
        "greystone", GREY, [GREY_L] * 2 + [GREY_M] * 3 + [GREY_D], density=0.10, seed=4))


def marble(kit):
    return kit.mat_tex("Marble", kit.tex_speckle(
        "marble", MARBLE_L, [MARBLE_HI] * 3 + [MARBLE, MARBLE_M], density=0.09, seed=6))


def moss(kit):
    return kit.mat_tex("Moss", kit.tex_speckle(
        "moss", MOSS, [MOSS_L] * 3 + [MOSS_D] * 2, density=0.22, seed=2))


def wood(kit):
    return kit.mat_tex("WarmWood", kit.tex_grain(
        "warmwood", WOOD, [WOOD_HI, WOOD_HI, WOOD_L, WOOD_D, WOOD_D, WOOD_DK], n=30, seed=15))


def wood_end(kit):
    return kit.mat_tex("WarmEnd", kit.tex_rings("warmend", WOOD_HI, WOOD, WOOD_D))


def red_tile(kit):
    return kit.mat_tex("RedTile", kit.tex_scales("redtile", RED, RED_L, RED_DK))


def bone(kit):
    return kit.mat_tex("Bone", kit.tex_speckle(
        "bone", BONE, [BONE_HI] * 2 + [BONE_M] * 3 + [BONE_SH], density=0.09, seed=8))


def carve(kit):
    return kit.mat_flat("Carve", SAND_CARVE)


# ------------------------------------------------------------ helpers
def moss_patch(kit, name, center, radii, seed=1, mat=None):
    """Squashed lumpy moss cap draped on top of a stone."""
    return kit.blob(name, center, radii, mat or moss(kit), subdiv=2, jitter=0.18,
                    seed=seed, flatten_bottom=True)


def rock(kit, name, center, radii, seed=0, mat=None, jitter=0.14):
    return kit.blob(name, center, radii, mat or grey(kit), subdiv=2, jitter=jitter, seed=seed)


def bar(kit, name, p0, p1, w, mat, h=None):
    """Thin carved/painted bar flush on a surface (no outline, no jitter)."""
    return kit.log(name, p0, p1, w, h or w, mat=mat, end=mat, jitter=0.0, bevel=0.12,
                   outline=False)


def standing_stone(kit, name, center, r, h, seed=0, squash=0.62, mat=None, sides=7,
                   tip=0.45, lean=0.0):
    """Irregular tapering megalith: lathe profile, squashed along Y."""
    rnd = random.Random(seed)
    prof = [(r * 0.78, 0.0)]
    for fz, fr in ((0.1, 1.0), (0.32, 0.97), (0.55, 0.88), (0.78, 0.72), (0.93, tip + 0.1)):
        prof.append((r * fr * rnd.uniform(0.9, 1.1), h * fz))
    prof.append((r * tip * rnd.uniform(0.85, 1.1), h * 0.99))
    prof.append((0.0, h))
    o = kit.lathe(name, prof, center=center, sides=sides, mat=mat or sand(kit))
    o.scale = (1.0, squash, 1.0)
    o.rotation_euler = (math.radians(lean), 0, rnd.uniform(0, math.pi))
    return o


def flame(kit, name, center, h, r, parent=None, seed=0):
    """Teardrop fire: orange shell + yellow core, emissive."""
    mo = kit.mat_flat("FlameO", FLAME_O, emission=2.2)
    my = kit.mat_flat("FlameY", FLAME_Y, emission=3.2)
    def drop(nm, rr, hh, zoff, mat):
        prof = [(0.0001, 0), (rr * 0.75, hh * 0.10), (rr, hh * 0.3), (rr * 0.8, hh * 0.55),
                (rr * 0.45, hh * 0.78), (rr * 0.16, hh * 0.93), (0.0, hh)]
        return kit.lathe(nm, [(a, b + zoff) for a, b in prof], center=center, sides=8,
                         mat=mat, parent=parent)
    drop(name + "_O", r, h, 0.0, mo)
    drop(name + "_Y", r * 0.52, h * 0.62, h * 0.06, my)
