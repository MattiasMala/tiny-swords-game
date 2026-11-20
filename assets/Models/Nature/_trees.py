"""Shared helpers for the Nature tree / stump / bush models (Tiny Swords Terrain sprites).

Palette constants are exact sprite pixel values (sampled with PIL from frame 0 of the
animation strips). The sway animation of the tree/bush strips is NOT modelled: the game
applies a vertex-shader sway to the static model.
"""
import math
import random

import numpy as np
from mathutils import Vector

# pine palette (Tree1 / Tree2)
P1_DARK, P1_TEAL = (49, 90, 109), (45, 131, 129)
P1_GREEN, P1_LIGHT = (55, 174, 123), (104, 211, 103)
P2_DARK, P2_TEAL = (65, 109, 109), (68, 160, 121)
P2_GREEN, P2_LIGHT = (57, 205, 106), (104, 253, 106)
PINE_TRUNK = (104, 81, 81)
# brown stumps / wood resource
BARK, BARK_M, BARK_D = (113, 74, 74), (132, 102, 85), (85, 64, 69)
RING_L, RING_D = (206, 167, 123), (169, 138, 117)
LOG_L, LOG_M, LOG_D, LOG_END = (180, 129, 80), (134, 99, 83), (101, 72, 72), (218, 181, 112)
# birch (Tree3/4, Stump3/4)
BIRCH, BIRCH_S, BIRCH_M = (255, 242, 226), (214, 182, 165), (126, 154, 160)
BIRCH_RING_L, BIRCH_RING_D = (248, 203, 147), (220, 170, 144)
OUT = (22, 28, 46)
# Tree3 foliage (yellow-green) / Tree4 (autumn)
T3_DARK, T3_MID, T3_YG, T3_HI = (73, 101, 92), (105, 145, 87), (187, 188, 65), (241, 209, 95)
T4_DARK, T4_OR, T4_AM, T4_HI = (110, 126, 83), (204, 146, 87), (229, 194, 88), (255, 251, 124)


def pine_tier(kit, name, r, z_rim, z_top, top_mat, under_mat, lobes=9, seed=0, droop=None,
              rot=0.0, shoulder=0.72, parent=None):
    """One feathery drooping bough ring of a fir: shallow jagged cone skirt.
    `lobes` spiky points around the rim; lit top faces use top_mat, the underside
    fan uses under_mat (dark teal bough shadow). The cone is truncated by a small
    top ring: a lone apex vertex makes the solidify outline hull spike far above it."""
    droop = r * 0.24 if droop is None else droop
    n = lobes * 2
    rnd = random.Random(seed)
    verts, top, rim = [], [], []
    rt = max(0.5, r * 0.08)
    for i in range(n):
        a = rot + 2 * math.pi * i / n
        top.append(len(verts))
        verts.append((rt * math.cos(a), rt * math.sin(a), z_top))
    for i in range(n):
        a = rot + 2 * math.pi * i / n
        tip = i % 2 == 0
        k = (1.0 if tip else shoulder) * (1 + rnd.uniform(-0.07, 0.07))
        z = z_rim - (droop * rnd.uniform(0.8, 1.3) if tip else droop * rnd.uniform(-0.15, 0.2))
        rim.append(len(verts))
        verts.append((r * k * math.cos(a), r * k * math.sin(a), z))
    bot = len(verts)
    verts.append((0.0, 0.0, z_rim - droop * 0.5))
    faces, fmats = [list(top)], [0]
    for i in range(n):
        j = (i + 1) % n
        faces.append([top[i], rim[i], rim[j], top[j]])
        fmats.append(0)
        faces.append([rim[i], bot, rim[j]])
        fmats.append(1)
    return kit.mesh(name, verts, faces, [top_mat, under_mat], face_mats=fmats, parent=parent)


def tube(kit, name, pts, radii, mat, sides=7, seed=0, jitter=0.06, tip=True, outline=True,
         parent=None):
    """Branch/stem/root tube along a polyline (local copy of the Props/_plants generator).
    tip=True: last point is a sharp tip and radii has len(pts)-1 entries."""
    pts = [Vector(p) for p in pts]
    rnd = random.Random(seed)
    verts, faces, rings = [], [], []
    n_rings = len(pts) - 1 if tip else len(pts)
    prev_x = None
    for i in range(n_rings):
        if i == 0:
            d = (pts[1] - pts[0]).normalized()
        elif i == len(pts) - 1:
            d = (pts[-1] - pts[-2]).normalized()
        else:
            d = (pts[i + 1] - pts[i - 1]).normalized()
        ref = prev_x if prev_x is not None else (
            Vector((0, -1, 0)) if abs(d.z) > 0.7 else Vector((0, 0, 1)))
        x = ref - ref.dot(d) * d
        if x.length < 1e-5:
            x = Vector((1, 0, 0)) - d.x * d
        x.normalize()
        y = d.cross(x)
        prev_x = x
        ring = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            rr = radii[i] * (1 + rnd.uniform(-jitter, jitter))
            ring.append(len(verts))
            verts.append(tuple(pts[i] + x * (rr * math.cos(a)) + y * (rr * math.sin(a))))
        rings.append(ring)
    faces.append(list(reversed(rings[0])))
    for i in range(len(rings) - 1):
        for k in range(sides):
            j = (k + 1) % sides
            faces.append([rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]])
    if tip:
        ti = len(verts)
        verts.append(tuple(pts[-1]))
        for k in range(sides):
            faces.append([rings[-1][k], rings[-1][(k + 1) % sides], ti])
    else:
        faces.append(rings[-1])
    return kit.mesh(name, verts, faces, mat, outline=outline, parent=parent, tex_px=(32, 64))


def birch_bark(kit, name="birchbark", size=(24, 24), seed=5, dashes=9):
    """White birch bark with soft shade runs and short horizontal dark marks."""
    w, h = size
    a = np.zeros((h, w, 4), np.uint8)
    a[:, :, :3] = BIRCH
    a[:, :, 3] = 255
    rnd = random.Random(seed)
    for _ in range(8):
        x, y = rnd.randrange(w), rnd.randrange(h)
        for dx in range(rnd.randrange(2, 6)):
            a[y, (x + dx) % w, :3] = BIRCH_S
    for _ in range(dashes):
        x, y, ln = rnd.randrange(w), rnd.randrange(h), rnd.randrange(2, 6)
        col = BIRCH_M if rnd.random() < 0.45 else OUT
        for dx in range(ln):
            a[y, (x + dx) % w, :3] = col
        if rnd.random() < 0.4:
            a[(y + 1) % h, x, :3] = col
    return kit.mat_tex(name, kit.image(name, a))


def stump_bark(kit, name="stumpbark"):
    return kit.mat_tex(name, kit.tex_speckle(
        name, BARK, [BARK_M] * 3 + [BARK_D] * 2, density=0.12, seed=9))


def roots(kit, mat, spread, z_start, n=7, r0=1.7, seed=40, parent=None):
    """Pointy root flare around the base (deadtree-style skirt)."""
    rnd = random.Random(seed)
    for k in range(n):
        a = 2 * math.pi * k / n + rnd.uniform(-0.25, 0.25)
        x1, y1 = spread * math.cos(a) * rnd.uniform(0.85, 1.15), spread * math.sin(a) * rnd.uniform(0.85, 1.15)
        tube(kit, f"Root{k}", ((x1 * 0.25, y1 * 0.25, z_start), (x1 * 0.7, y1 * 0.7, z_start * 0.3),
                               (x1, y1, 0.05)), (r0, r0 * 0.55), mat, sides=6, seed=seed + k,
             jitter=0.08, parent=parent)
