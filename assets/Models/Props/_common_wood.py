"""Shared palette + materials for the wooden props (sampled from assets/Extra/Props/*.png).

Import from a build.py after adding Models/_lib and Models/Props to sys.path:

    import tsw, _common_wood as cw
    kit = tsw.Kit.from_cli(family=None)
    bark = cw.bark(kit)
"""
import numpy as np

# ---- Blue-sprite palette (sRGB 0-255), sampled from the prop sprites ----
OUT = (22, 28, 46)
WD0 = (78, 55, 58)      # darkest wood
WD1 = (101, 50, 59)     # shadow red-brown
WD2 = (111, 73, 64)     # dark brown
WD3 = (108, 81, 58)     # dark drift/bark brown
WM = (149, 92, 60)      # mid brown
WR = (192, 109, 80)     # warm red-orange (signpost post, scarecrow coat)
WO = (207, 137, 53)     # orange wood
WH = (220, 170, 70)     # highlight
WB = (229, 194, 88)     # bright straw-wood
PLK0, PLK1, PLK2, PLK3 = (169, 108, 79), (180, 129, 80), (204, 146, 87), (213, 170, 96)
GRY0, GRY1, GRY2, GRY3 = (51, 61, 65), (90, 99, 102), (110, 118, 117), (140, 131, 121)
IRODK = (47, 45, 49)
STR0, STR1, STR2, STR3 = (151, 118, 61), (207, 137, 53), (220, 170, 70), (249, 204, 99)
MOS0, MOS1 = (125, 161, 71), (145, 188, 76)
GOLD0, GOLD1, GOLD2 = (220, 170, 70), (241, 209, 95), (255, 220, 0)
SAIL0, SAIL1 = (233, 188, 127), (248, 212, 166)
SCARF0, SCARF1 = (171, 69, 83), (212, 82, 82)
PATCH0, PATCH1 = (115, 133, 143), (126, 154, 160)


# ---- materials (each cached by name inside the kit) ----
def bark(kit):
    """Mid-brown bark / rough beam wood."""
    return kit.mat_tex("PropBark", kit.tex_grain("prop_bark", WM, [WD2, WD1, WO, WD2], n=30, seed=13))


def bark_dark(kit):
    """Dark driftwood / wreck wood."""
    return kit.mat_tex("PropBarkDark", kit.tex_grain("prop_bark_dark", WD3, [WD0, WD1, WM, STR0], n=30, seed=17))


def wood_orange(kit):
    """Bright orange hewn wood (crate frame, signpost boards, sticks)."""
    return kit.mat_tex("PropOrange", kit.tex_grain("prop_orange", WO, [WM, WH, WB, WM], n=26, seed=9))


def wood_red(kit):
    """Warm red-orange wood (signpost pole)."""
    return kit.mat_tex("PropRed", kit.tex_grain("prop_red", WR, [WM, WO, WD1], n=24, seed=21))


def plank(kit):
    """Pale sanded planks (boat seats, dock deck)."""
    return kit.mat_tex("PropPlank", kit.tex_grain("prop_plank", PLK2, [PLK1, PLK0, PLK3, PLK3], n=24, seed=7))


def rings_gold(kit):
    """Bright golden end-grain (log ends, stump top)."""
    return kit.mat_tex("PropRings", kit.tex_rings("prop_rings", WB, STR0, WM))


def rings_warm(kit):
    """Orange end-grain (barrel lid)."""
    return kit.mat_tex("PropRingsWarm", kit.tex_rings("prop_rings_warm", WH, WO, WM))


def iron(kit):
    return kit.mat_tex("PropIron", kit.tex_speckle("prop_iron", GRY1, [GRY2, GRY0, GRY3], density=0.2, seed=4), rough=0.7)


def straw(kit):
    return kit.mat_tex("PropStraw", kit.tex_grain("prop_straw", STR2, [STR1, STR3, STR0, WB], n=34, seed=5))


def straw_end(kit):
    return kit.mat_tex("PropStrawEnd", kit.tex_speckle("prop_straw_end", STR2, [STR1, STR3, STR0, WB], density=0.3, seed=6))


def moss(kit):
    return kit.mat_tex("PropMoss", kit.tex_speckle("prop_moss", MOS0, [MOS1, (187, 188, 65)], density=0.2, seed=8))


def gold(kit):
    return kit.mat_tex("PropGold", kit.tex_speckle("prop_gold", GOLD2, [GOLD1, GOLD0], density=0.15, seed=10))


def sail(kit):
    return kit.mat_tex("PropSail", kit.tex_speckle("prop_sail", SAIL1, [SAIL0, (213, 170, 96)], density=0.12, seed=12))


def tex_hgrain(kit, name, base, streaks, size=(64, 32), n=30, seed=11):
    """Tileable horizontal grain (coiled straw, wrapped rope)."""
    import random
    w, h = size
    a = np.zeros((h, w, 4), np.uint8)
    a[:, :, 3] = 255
    a[:, :, :3] = kit.c(base)
    rnd = random.Random(seed)
    cols = [kit.c(s) for s in streaks]
    for _ in range(n):
        x, y, ln = rnd.randrange(w), rnd.randrange(h), rnd.randrange(w // 6, int(w * 0.62))
        col, wob = rnd.choice(cols), 0
        for i in range(ln):
            if rnd.random() < 0.12:
                wob += rnd.choice((-1, 1))
            a[(y + wob) % h, (x + i) % w, :3] = col
    return kit.image(name, a)


BRIGHT_STRAW = [(241, 209, 95), (249, 204, 99), (220, 170, 70), (207, 137, 53), (151, 118, 61)]


def straw_bright(kit):
    """Bright coiled straw (beehive skep, scarecrow)."""
    return kit.mat_tex("PropStrawBright", tex_hgrain(
        kit, "prop_straw_bright", (229, 201, 84), BRIGHT_STRAW, n=42, seed=5))


def tex_hplanks(kit, name, hi, mid, lo, gap, planks=3, size=(32, 24), seed=5):
    """Horizontal plank rows (seams run along U), for chest/cart sides."""
    import random
    w, h = size
    a = np.zeros((h, w, 4), np.uint8)
    a[:, :, 3] = 255
    a[:, :, :3] = kit.c(mid)
    ph = h // planks
    for y in range(h):
        k = y % ph
        col = gap if k == 0 else hi if k == 1 else lo if k >= ph - 2 else mid
        a[y, :, :3] = kit.c(col)
    rnd = random.Random(seed)
    for _ in range(w * h // 40):
        x, y = rnd.randrange(w), rnd.randrange(h)
        if tuple(a[y, x, :3]) == kit.c(mid):
            a[y, x, :3] = kit.c(lo)
    return kit.image(name, a)


def hplanks(kit):
    """Horizontal mid-brown planks (chest body, cart walls)."""
    return kit.mat_tex("PropHPlanks", tex_hplanks(kit, "prop_hplanks", WO, WM, WD2, WD1))


def hull(kit, name, stations, mats, thick=0.8, floor=1.0, cap_mat_index=None,
         parent=None):
    """Loft an open rowboat trough along Y.

    stations: list of (y, half_w, z_top, z_bot), stern first. Both ends are capped;
    for a pointed bow finish with a narrow last station (half_w ~0.6, raised z).
    mats: face material 0 = hull, 1 = gunwale rim strips, cap_mat_index for the end caps.
    """
    verts, faces, fmats = [], [], []

    def ring(y, w, zt, zb):
        wi = max(w - thick, 0.35)
        zf = zb + floor
        pts = [(-w, zt), (-w * 0.85, zb + (zt - zb) * 0.3), (0.0, zb),
               (w * 0.85, zb + (zt - zb) * 0.3), (w, zt),
               (wi, zt), (wi * 0.6, zf), (0.0, zf - 0.15), (-wi * 0.6, zf), (-wi, zt)]
        base = len(verts)
        verts.extend((x, y, z) for x, z in pts)
        return list(range(base, base + 10))

    rings = [ring(*s) for s in stations]
    n = 10
    for a, b in zip(rings, rings[1:]):
        for k in range(n):
            j = (k + 1) % n
            faces.append((a[k], a[j], b[j], b[k]))
            fmats.append(1 if k in (4, 9) else 0)   # rim strips lighter
    # stern cap (closed 10-gon, reversed so it faces -y)
    faces.append(tuple(reversed(rings[0])))
    fmats.append(cap_mat_index if cap_mat_index is not None else 0)
    faces.append(tuple(rings[-1]))
    fmats.append(cap_mat_index if cap_mat_index is not None else 0)
    return kit.mesh(name, verts, faces, mats, face_mats=fmats, parent=parent, tex_px=(32, 64))


def ring_tube(kit, name, r_in, r_out, width, mat, sides=12, parent=None):
    """Annulus tube along +Z (wheel rims, open hoops); caller orients it."""
    import math
    verts, faces = [], []
    for i in range(sides):
        a = 2 * math.pi * i / sides
        c, s = math.cos(a), math.sin(a)
        verts += [(r_out * c, r_out * s, 0), (r_out * c, r_out * s, width),
                  (r_in * c, r_in * s, 0), (r_in * c, r_in * s, width)]
    for i in range(sides):
        A, B = 4 * i, 4 * ((i + 1) % sides)
        faces += [(A, B, B + 1, A + 1), (A + 2, A + 3, B + 3, B + 2),
                  (A, A + 2, B + 2, B), (A + 1, B + 1, B + 3, A + 3)]
    return kit.mesh(name, verts, faces, [mat], parent=parent)
