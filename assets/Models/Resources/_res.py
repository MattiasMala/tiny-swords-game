"""Shared palette + helpers for the resource pickups (gold, meat, tools).

Colours are sampled from the Tiny Swords resource sprites (Gold Stones 1-6,
Gold_Resource, Gold_Big, Tool_01..04, Meat Resource). Gold deposits are built
from `nugget` crystals: chunky beveled cubes / icospheres whose facets are
flat-coloured by orientation like the sprite shading (sun front-top-left).
"""
import math
import random

import bmesh
from mathutils import Euler, Vector

# gold crystal palette (Gold Stones / Gold_Big sprites)
WHITE = (255, 255, 255)
GOLD_BODY = (255, 220, 0)      # dominant body     #ffdc00
GOLD_LIT = (233, 240, 68)      # top-lit facets    #e9f044
GOLD_HOT = (255, 255, 147)     # hottest facets    #ffff93
GOLD_TAN = (196, 163, 102)     # back-top crown    #c4a366
GOLD_SH = (207, 137, 53)       # away-facing sides #cf8935
GOLD_VEIN = (255, 220, 0)      # Gold_Big vein     #ffdc00
GOLD_DK = (207, 137, 53)       # deep gold shadow  #cf8935

# tool palette (Tool_01..04)
WOOD_L = (218, 181, 112)       # dab570
WOOD = (180, 129, 80)          # b48150
WOOD_D = (134, 99, 83)         # 866353
WOOD_DK = (101, 72, 72)        # 654848
STEEL_HI = (218, 243, 238)     # daf3ee
STEEL = (160, 179, 182)        # a0b3b6
STEEL_D = (105, 119, 127)      # 69777f
STEEL_DK = (76, 82, 92)        # 4c525c

_L = Vector((-0.38, -0.5, 0.78)).normalized()   # sprite sun: front-top-left


def gold_mats(kit):
    """Facet materials indexed by `_facets`: [body, lit, shadow, white, crown, hot].
    All gold slots carry a modest emission so the metal stays bright under the
    scene light; they fold into the glow palette draw, white glints included."""
    e = 0.35
    return [kit.mat_flat("GoldBody", GOLD_BODY, emission=e),
            kit.mat_flat("GoldLit", GOLD_LIT, emission=e),
            kit.mat_flat("GoldShadow", GOLD_SH, emission=e),
            kit.mat_flat("GoldWhite", WHITE, emission=1.0),
            kit.mat_flat("GoldTan", GOLD_TAN, emission=e),
            kit.mat_flat("GoldHot", GOLD_HOT, emission=e)]


def _facets(bm, rng, crown=0.2, hi=0, hot=1):
    """Colour facets like the sprites: #ffdc00 body everywhere the sun grazes,
    #e9f044 on the top-lit facets, #cf8935 on sides facing away, a tan back-top
    crown, plus small #ffff93 hot facets (`hot`) and white cracks (`hi`)."""
    amax = max(f.calc_area() for f in bm.faces)
    cands = []
    for f in bm.faces:
        n = f.normal
        d = n.dot(_L)
        if n.y > crown and n.z > 0.2:
            f.material_index = 4
        elif d > 0.55:
            f.material_index = 1
        elif d < 0.0:
            f.material_index = 2
        else:
            f.material_index = 0
        if d > 0.4 and len(f.verts) == 3 and f.calc_area() < 0.32 * amax:
            cands.append(f)
    rng.shuffle(cands)
    for f in cands[:hot]:
        f.material_index = 5
    for f in cands[hot:hot + hi]:
        f.material_index = 3


def nugget(kit, name, center, radii, seed=0, rot=(0, 0, 0), jitter=0.14, kind="cube",
           hi=0, hot=1, mats=None, crown=0.2, parent=None):
    """Chunky faceted crystal: beveled cube ('cube', ~44 tris) or icosphere
    ('sphere', 80 tris) with direction-coloured facets (+outline hull on export)."""
    rng = random.Random(seed)
    bm = bmesh.new()
    if kind == "cube":
        bmesh.ops.create_cube(bm, size=2.0)
        bmesh.ops.bevel(bm, geom=bm.verts[:] + bm.edges[:], offset=0.55, segments=1,
                        profile=0.5, affect="EDGES", clamp_overlap=True)
    else:
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
    rotm = Euler([math.radians(a) for a in rot]).to_matrix()
    for v in bm.verts:
        k = 1.0 + rng.uniform(-jitter, jitter)
        v.co = rotm @ Vector((v.co.x * radii[0] * k, v.co.y * radii[1] * k,
                              v.co.z * radii[2] * k))
    bm.normal_update()
    _facets(bm, rng, crown=crown, hi=hi, hot=hot)
    kit.planar_uv(bm)
    o = kit.finish(name, bm, mats or gold_mats(kit), True, parent)
    o.location = center
    return o


def seam(kit, name, p0, p1, w=0.5):
    """White glint seam lying in a crevice between crystals."""
    white = kit.mat_flat("GoldWhite", WHITE)
    return kit.log(name, p0, p1, w, w, mat=white, end=white, jitter=0.05, bevel=0.12,
                   outline=False)


def cluster(kit, nuggets, seams=(), sparkles=()):
    """Gold deposit: list of nugget specs (dicts: c, r, and optional seed/rot/kind/
    hi/hot/crown/jitter), white seams [(p0, p1, w)], sparkle fx [(loc, height)]."""
    mats = gold_mats(kit)
    for i, sp in enumerate(nuggets):
        nugget(kit, f"Nug{i}", sp["c"], sp["r"], seed=sp.get("seed", i * 7 + 1),
               rot=sp.get("rot", (0, 0, 0)), kind=sp.get("kind", "cube"),
               hi=sp.get("hi", 0), hot=sp.get("hot", 1), crown=sp.get("crown", 0.2),
               jitter=sp.get("jitter", 0.14), mats=mats)
    for i, (p0, p1, w) in enumerate(seams):
        seam(kit, f"Seam{i}", p0, p1, w)
    for loc, h in sparkles:
        kit.fx("sparkle", loc, height=h)


def ellipse(cx, cy, rx, ry, rot_deg=0.0, n=14, seed=1, jit=0.1):
    """Jittered ellipse polygon in the XY plane (for prism axis='z' slabs)."""
    rng = random.Random(seed)
    a0 = math.radians(rot_deg)
    pts = []
    for i in range(n):
        t = 2 * math.pi * i / n
        r = 1 + rng.uniform(-jit, jit)
        x, y = rx * math.cos(t) * r, ry * math.sin(t) * r
        pts.append((cx + x * math.cos(a0) - y * math.sin(a0),
                    cy + x * math.sin(a0) + y * math.cos(a0)))
    return pts


def tool_wood(kit, name="ToolWood", base=WOOD, streaks=(WOOD_L, WOOD_D, WOOD_DK)):
    return kit.mat_tex(name, kit.tex_grain(name.lower(), base, list(streaks), n=18, seed=7))


def tool_wood_end(kit):
    return kit.mat_tex("ToolWoodEnd", kit.tex_rings("toolwoodend", WOOD_L, WOOD, WOOD_D))
