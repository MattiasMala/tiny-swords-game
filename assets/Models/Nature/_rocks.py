"""Shared faceted-rock helpers: teal nature rocks (Terrain/Decorations/Rocks,
Rocks in the Water) and grey resource stone piles (Extra/Resources/Stone_*).

Flat palette colours only (one draw): facets are shaded by quantising each face
against the sprite light (upper front-left) into light top / mid side / dark
underside colours sampled from the sprites.
"""
import random

import bmesh
from mathutils import Vector

import tsw

# teal rock palette (Rock1-4.png / Water Rocks_0x.png)
TEAL_HI = (140, 195, 196)
TEAL_MID = (102, 157, 157)
TEAL_DK = (80, 106, 105)
TEAL_WET = (69, 133, 151)    # submerged band on water rocks

# grey resource stone palette (Stone_1..Big, Stone_Resource.png)
GREY_HI = (184, 193, 195)
GREY_HI2 = (167, 171, 180)
GREY_MID = (115, 133, 143)
GREY_MID2 = (124, 124, 134)
GREY_DK = (74, 90, 103)
GREY_DK2 = (90, 99, 102)


def teal_mats(kit):
    return [kit.mat_flat("TealHi", TEAL_HI), kit.mat_flat("TealMid", TEAL_MID),
            kit.mat_flat("TealDk", TEAL_DK), kit.mat_flat("TealWet", TEAL_WET)]


def grey_mats(kit, alt=False):
    """Two tonal sets so neighbouring boulders in a pile read as separate stones."""
    if alt:
        return [kit.mat_flat("GreyHi2", GREY_HI2), kit.mat_flat("GreyMid2", GREY_MID2),
                kit.mat_flat("GreyDk2", GREY_DK2)]
    return [kit.mat_flat("GreyHi", GREY_HI), kit.mat_flat("GreyMid", GREY_MID),
            kit.mat_flat("GreyDk", GREY_DK)]


def shade(bm, hi_cut=0.2, dk_cut=-0.2, wet_z=None, zoff=0.0):
    """Quantise faces by upness: normal.z > hi_cut -> 0 light (the whole upper dome),
    normal.z < dk_cut -> 2 dark bottom band, else 1 mid side. Faces fully below
    wet_z (world z, given centre offset zoff) -> 3 (wet band)."""
    bm.normal_update()
    for f in bm.faces:
        z = f.normal.z
        f.material_index = 0 if z > hi_cut else (1 if z > dk_cut else 2)
        if wet_z is not None and all(v.co.z + zoff < wet_z for v in f.verts):
            f.material_index = 3


def rock(kit, name, pos, radii, seed=0, mats=None, subdiv=2, jitter=0.24, flatten=0.35,
         sink=0.0, wet_z=None, hi_cut=0.2, dk_cut=-0.2, parent=None, outline=True):
    """Faceted boulder sitting on z = pos[2] (default 0), lowered by `sink`.
    pos: (x, y) or (x, y, z_base); radii: (rx, ry, rz)."""
    x, y = pos[0], pos[1]
    zc = (pos[2] if len(pos) > 2 else 0.0) + radii[2] * flatten - sink
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=1.0)
    rnd = random.Random(seed)
    for v in bm.verts:
        k = 1.0 + rnd.uniform(-jitter, jitter)
        v.co = Vector((v.co.x * radii[0] * k, v.co.y * radii[1] * k, v.co.z * radii[2] * k))
        if v.co.z < -radii[2] * flatten:
            v.co.z = -radii[2] * flatten
    shade(bm, hi_cut, dk_cut, wet_z, zc)
    o = kit.finish(name, bm, mats or grey_mats(kit), outline, parent)
    o.location = (x, y, zc)
    return o


def block(kit, name, pos, half, seed=0, mats=None, bevel=0.9, jitter=0.14, rot_z=0.0,
          hi_cut=0.2, dk_cut=-0.2, parent=None):
    """Chamfered cut-stone block resting on z = pos[2] (default 0).
    half: (hx, hy, hz) half extents."""
    import math
    from mathutils import Matrix
    x, y = pos[0], pos[1]
    zc = (pos[2] if len(pos) > 2 else 0.0) + half[2]
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co = Vector((v.co.x * 2 * half[0], v.co.y * 2 * half[1], v.co.z * 2 * half[2]))
    bv = min(bevel, 0.4 * min(half))
    bmesh.ops.bevel(bm, geom=bm.verts[:] + bm.edges[:], offset=bv, segments=1,
                    profile=0.5, affect="EDGES", clamp_overlap=True)
    rnd = random.Random(seed)
    rm = Matrix.Rotation(math.radians(rot_z), 3, "Z")
    for v in bm.verts:
        v.co = rm @ (v.co + Vector((rnd.uniform(-1, 1) * jitter, rnd.uniform(-1, 1) * jitter,
                                    rnd.uniform(-1, 1) * jitter * 0.5)))
    shade(bm, hi_cut, dk_cut)
    o = kit.finish(name, bm, mats or grey_mats(kit), True, parent)
    o.location = (x, y, zc)
    return o


# ------------------------------------------------------------ teal rock layouts
# Shared between Nature/rockN (on grass) and Nature/water_rockN (sunk into water;
# the animated foam ring of the sprites is an in-game water effect, never geometry).
def build_rock1(kit, sink=0.0, wet_z=None):
    m = teal_mats(kit)
    rock(kit, "Rock", (0, 0), (4.1, 3.0, 3.9), seed=7, mats=m, sink=sink, wet_z=wet_z)


def build_rock2(kit, sink=0.0, wet_z=None):
    m = teal_mats(kit)
    rock(kit, "Main", (-2.2, 0.3), (4.4, 3.5, 4.1), seed=3, mats=m, sink=sink, wet_z=wet_z)
    rock(kit, "Right", (3.1, -0.4), (3.4, 2.9, 3.2), seed=11, mats=m, sink=sink, wet_z=wet_z)
    rock(kit, "Top", (0.9, 0.9, 2.4), (2.6, 2.2, 2.4), seed=18, mats=m, sink=sink, wet_z=wet_z)


def build_rock3(kit, sink=0.0, wet_z=None):
    m = teal_mats(kit)
    rock(kit, "Main", (-0.6, 0, 0), (4.6, 3.3, 2.9), seed=9, mats=m, sink=sink, wet_z=wet_z)
    rock(kit, "Side", (3.9, -0.9), (1.7, 1.4, 1.4), seed=14, mats=m, sink=sink, wet_z=wet_z)


def build_rock4(kit, sink=0.0, wet_z=None):
    m = teal_mats(kit)
    rock(kit, "Top", (0.4, 0.6, 2.4), (4.3, 3.4, 3.7), seed=5, mats=m, sink=sink, wet_z=wet_z)
    rock(kit, "Left", (-4.4, -0.4), (3.3, 3.0, 3.1), seed=12, mats=m, sink=sink, wet_z=wet_z)
    rock(kit, "Right", (4.6, -0.5), (3.2, 2.8, 2.9), seed=21, mats=m, sink=sink, wet_z=wet_z)
    rock(kit, "Front", (0.2, -2.6), (2.8, 2.2, 2.1), seed=27, mats=m, sink=sink, wet_z=wet_z)
