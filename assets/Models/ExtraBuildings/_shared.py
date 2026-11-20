"""Shared palette + helpers for the neutral Extra buildings (no team colour).

Colours are exact pixels sampled from assets/Extra/Buildings/*.png.
"""
import math
import random

import bmesh
import numpy as np
from mathutils import Vector

# Neutral orange wood (palisade / frames / Outpost).
WOOD_HI = (204, 146, 87)
WOOD_LT = (180, 129, 80)
WOOD_MID = (169, 108, 79)
WOOD_LO = (149, 92, 60)
WOOD_DK = (111, 73, 64)
WOOD_DKR = (78, 55, 58)
# Red-brown structural wood (Sawmill / Quarry crane / Mine timber).
RWOOD_HI = (189, 138, 89)
RWOOD_MID = (152, 105, 78)
RWOOD_LO = (136, 96, 73)
# Rope / sharpened tips.
ROPE_HI = (248, 203, 147)
ROPE_MID = (233, 188, 127)
# Pale sandy stone (Wall base, Sawmill footings).
PSTONE_HI = (232, 206, 145)
PSTONE_MID = (188, 169, 134)
PSTONE_LT = (209, 179, 144)
PSTONE_LO = (151, 123, 107)
# Pink-grey stone (Outpost footings).
GSTONE_HI = (214, 182, 165)
GSTONE_MID = (169, 138, 117)
GSTONE_LO = (132, 102, 85)
# Dark mine rock.
DROCK_HI = (115, 126, 124)
DROCK_TOP = (110, 118, 117)
DROCK_MID = (90, 99, 102)
DROCK_LO = (63, 74, 80)
DROCK_DK = (51, 61, 65)
# Light quarry rock.
LROCK_TOP = (184, 193, 195)
LROCK_HI = (167, 171, 180)
LROCK_MID = (124, 124, 134)
LROCK_LO = (90, 99, 102)
LROCK_DK = (76, 82, 92)
# Gold.
GOLD_HI = (249, 204, 99)
GOLD_MID = (220, 170, 70)
GOLD_LO = (207, 137, 53)
GOLD_DK = (151, 118, 61)
# Steel / iron.
STEEL_HI = (167, 171, 180)
STEEL_MID = (110, 118, 117)
IRON_DK = (51, 61, 65)
DARK = (22, 28, 46)


def wood(kit):
    """Orange neutral wood grain."""
    return kit.mat_tex("NWood", kit.tex_grain(
        "nwood", WOOD_LT, [WOOD_HI, WOOD_HI, WOOD_HI, WOOD_MID, WOOD_LO, WOOD_DK], n=30, seed=9))


def wood_end(kit):
    return kit.mat_tex("NEnd", kit.tex_rings("nend", WOOD_HI, WOOD_MID, WOOD_LO))


def rwood(kit):
    """Red-brown structural wood grain (Sawmill / cranes / Mine timber)."""
    return kit.mat_tex("RWood", kit.tex_grain(
        "rwood", (169, 108, 79), [RWOOD_HI, RWOOD_HI, WOOD_HI, RWOOD_LO, WOOD_DK, WOOD_DKR],
        n=30, seed=4))


def rwood_end(kit):
    return kit.mat_tex("REnd", kit.tex_rings("rend", WOOD_HI, (169, 108, 79), RWOOD_LO))


def rope(kit):
    return kit.mat_tex("Rope", kit.tex_grain(
        "rope", ROPE_MID, [ROPE_HI, ROPE_HI, WOOD_HI], size=(16, 16), n=14, seed=2))


def tip(kit):
    """Pale sharpened log tip."""
    return kit.mat_tex("Tip", kit.tex_grain(
        "tip", ROPE_MID, [ROPE_HI, ROPE_HI, (220, 170, 100)], size=(16, 32), n=10, seed=6))


def pale_stone(kit):
    return kit.mat_tex("PaleStone", kit.tex_speckle(
        "palestone", PSTONE_MID, [PSTONE_LT, PSTONE_HI, PSTONE_LO], density=0.16, seed=12))


def grey_stone(kit):
    return kit.mat_tex("GreyStone", kit.tex_speckle(
        "greystone", GSTONE_MID, [GSTONE_HI, GSTONE_LO, PSTONE_MID], density=0.16, seed=8))


def dark_rock(kit):
    return kit.mat_tex("DarkRock", kit.tex_speckle(
        "darkrock", DROCK_MID, [DROCK_HI, DROCK_TOP, DROCK_LO, DROCK_DK], density=0.14, seed=5))


def light_rock(kit):
    return kit.mat_tex("LightRock", kit.tex_speckle(
        "lightrock", LROCK_MID, [LROCK_HI, LROCK_TOP, LROCK_LO], density=0.13, seed=3))


def gold(kit):
    return kit.mat_tex("Gold", kit.tex_speckle(
        "gold", GOLD_MID, [GOLD_HI, GOLD_HI, GOLD_LO, GOLD_DK], size=(16, 16), density=0.3, seed=7))


def hay(kit):
    return kit.mat_tex("Hay", kit.tex_grain(
        "hay", GOLD_MID, [GOLD_HI, GOLD_HI, (229, 194, 88), GOLD_LO], n=34, seed=10))


def hay_end(kit):
    return kit.mat_tex("HayEnd", kit.tex_rings("hayend", GOLD_HI, GOLD_LO, GOLD_DK))


def pointed_post(kit, name, x, y, z0, h, r, tip_h=3.2, mat=None, tipm=None, seed=0, sides=8):
    """Vertical round log sharpened to a pale point (palisades)."""
    kit.cyl(name, (x, y, z0), (x, y, z0 + h), r, sides=sides,
            mat=mat or wood(kit), cap=mat or wood(kit), jitter=r * 0.07, seed=seed)
    kit.cyl(name + "_Tip", (x, y, z0 + h), (x, y, z0 + h + tip_h), r * 0.98, r1=0.22,
            sides=sides, mat=tipm or tip(kit), cap=tipm or tip(kit), seed=seed)


def rope_band(kit, name, center, r, h=1.3, mat=None, seed=0):
    """Rope lashing wrapped around a post."""
    x, y, z = center
    kit.cyl(name, (x, y, z - h / 2), (x, y, z + h / 2), r, sides=10,
            mat=mat or rope(kit), cap=mat or rope(kit), jitter=0.08, seed=seed)


def crate_mat(kit):
    if ("tex", "Crate") in kit._cache:
        return kit._cache[("tex", "Crate")]
    s = 16
    a = np.zeros((s, s, 4), np.uint8)
    a[:, :, 3] = 255
    a[:, :, :3] = WOOD_HI
    for x in (5, 10):
        a[:, x, :3] = WOOD_MID
    for i in range(2, s - 2):
        for x in (i - 1, i):
            if 2 <= x < s - 2:
                a[i, x, :3] = RWOOD_HI
                a[i, s - 1 - x, :3] = RWOOD_HI
    a[:2, :, :3] = WOOD_LT
    a[-2:, :, :3] = WOOD_MID
    a[:, :2, :3] = WOOD_LT
    a[:, -2:, :3] = WOOD_MID
    a[0, :, :3] = WOOD_LO
    a[-1, :, :3] = WOOD_DK
    a[:, 0, :3] = WOOD_LO
    a[:, -1, :3] = WOOD_DK
    return kit.mat_tex("Crate", kit.image("crate", a))


def crate(kit, name, center, size, rotz=0.0):
    """Cube crate with framed X faces, sitting on its base point."""
    h = size / 2.0
    v = [(-h, -h, 0), (h, -h, 0), (h, h, 0), (-h, h, 0),
         (-h, -h, size), (h, -h, size), (h, h, size), (-h, h, size)]
    f = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    sq = [(0, 0), (1, 0), (1, 1), (0, 1)]
    o = kit.mesh(name, v, f, [crate_mat(kit)], uv=[sq] * 6, location=center)
    o.rotation_euler = (0, 0, math.radians(rotz))
    return o


def plank_slope(kit, roof, side, name, mat, margin=2.0, thick=1.1, s0=-0.8, tex=(24, 32)):
    """One gable-roof slope as a plank-textured slab (planks run down-slope)."""
    import tsw
    t0, t1 = roof.t0 - margin, roof.t1 + margin
    corners = [(s0, t0), (roof.L, t0), (roof.L, t1), (s0, t1)]
    vb = [tuple(roof.point(side, s, t, 0.0)) for s, t in corners]
    vt = [tuple(roof.point(side, s, t, thick)) for s, t in corners]
    f = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    d = tsw.DENS

    def uvst(s, t):
        return (t * d / tex[0], (roof.L - s) * d / tex[1])

    top = [uvst(s, t) for s, t in corners]
    bot = [uvst(s, t) for s, t in reversed(corners)]
    flat = [(0.45, 0.5)] * 4
    o = kit.mesh(name, vb + vt, f, [mat], uv=[bot, top, flat, flat, flat, flat])
    return o


def irregular_poly(cx, cy, rx, ry, n=9, seed=0, jitter=0.18):
    import random
    rnd = random.Random(seed)
    pts = []
    for i in range(n):
        a = 2 * math.pi * i / n + rnd.uniform(-0.1, 0.1)
        k = 1.0 + rnd.uniform(-jitter, jitter)
        pts.append((cx + rx * k * math.cos(a), cy + ry * k * math.sin(a)))
    return pts


def dark_rock_top(kit):
    return kit.mat_tex("DarkRockTop", kit.tex_speckle(
        "darkrocktop", DROCK_TOP, [DROCK_HI, DROCK_HI, (128, 158, 148), DROCK_MID],
        density=0.15, seed=11))


def light_rock_top(kit):
    return kit.mat_tex("LightRockTop", kit.tex_speckle(
        "lightrocktop", LROCK_HI, [LROCK_TOP, LROCK_TOP, (140, 150, 149)],
        density=0.14, seed=6))


def boulder(kit, name, center, radii, mat, top_mat, subdiv=1, jitter=0.18, seed=0,
            flatten=True):
    """Lumpy faceted boulder whose upward faces use a lighter material."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=1.0)
    rnd = random.Random(seed)
    for v in bm.verts:
        k = 1.0 + rnd.uniform(-jitter, jitter)
        v.co = Vector((v.co.x * radii[0] * k, v.co.y * radii[1] * k, v.co.z * radii[2] * k))
        if flatten and v.co.z < -radii[2] * 0.35:
            v.co.z = -radii[2] * 0.35
    bm.normal_update()
    kit.planar_uv(bm, (32, 32))
    for f in bm.faces:
        if f.normal.z > 0.45:
            f.material_index = 1
    o = kit.finish(name, bm, [mat, top_mat])
    o.location = center
    return o


def faceted_block(kit, name, center, size, mat, top_mat, rz=0.0, seed=0, bevel=0.9,
                  jitter=0.3):
    """Angular hewn rock block (bevelled, jittered cube) with a lighter top."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co = Vector((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2]))
    bv = min(bevel, 0.3 * min(size))
    if bv > 0:
        bmesh.ops.bevel(bm, geom=bm.verts[:] + bm.edges[:], offset=bv, segments=1,
                        profile=0.5, affect="EDGES", clamp_overlap=True)
    rnd = random.Random(seed)
    for v in bm.verts:
        v.co += Vector((rnd.uniform(-1, 1) * jitter, rnd.uniform(-1, 1) * jitter,
                        rnd.uniform(-1, 1) * jitter))
    bm.normal_update()
    kit.planar_uv(bm, (32, 32))
    for f in bm.faces:
        if f.normal.z > 0.5:
            f.material_index = 1
    o = kit.finish(name, bm, [mat, top_mat])
    o.location = center
    o.rotation_euler = (0, 0, math.radians(rz))
    return o
