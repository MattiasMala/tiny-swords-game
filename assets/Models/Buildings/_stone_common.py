"""Shared helpers for the stone keeps (Barracks, Castle, Tower): blue parapets with
light-teal merlon caps, wooden plank decks, cream masonry walls, grey-green stone bases.
All colours are authored as the BLUE sprite palette so kit.c() remaps per team.
"""
import math
import random
from types import SimpleNamespace

import tsw

NAVY = (64, 65, 86)              # parapet shadow / deck gaps
MINT = (139, 216, 200)           # merlon cap highlight
DW = (208, 152, 98)              # deck wood body
DW_HI = (233, 188, 127)
DW_SH = (155, 114, 96)
DW_DK = (128, 89, 83)
B0, B1, B2 = tsw.B0, tsw.B1, tsw.B2
C0, C1 = tsw.C0, tsw.C1
S0, S1, S2, S3 = tsw.S0, tsw.S1, tsw.S2, tsw.S3


def tex_blocks(kit, name, mortar, bodies, hi, lo, brick=(10, 7), size=(40, 28), seed=7):
    """Cut-stone running bond; every block gets a top/left highlight and bottom shadow."""
    w, h = size
    bw, bh = brick
    a = kit._canvas(w, h, mortar)
    rnd = random.Random(seed)
    cols = [kit.c(b) for b in bodies]
    chi, clo = kit.c(hi), kit.c(lo)
    for row in range(h // bh):
        off = (bw // 2) * (row % 2)
        for bx in range(-1, w // bw + 1):
            col = rnd.choice(cols)
            x0 = bx * bw + off
            for y in range(row * bh + 1, (row + 1) * bh):
                for x in range(x0 + 1, x0 + bw):
                    yy, xx = y % h, x % w
                    if y == row * bh + 1 or x == x0 + 1:
                        a[yy, xx, :3] = chi
                    elif y == (row + 1) * bh - 1 or x == x0 + bw - 1:
                        a[yy, xx, :3] = clo
                    else:
                        a[yy, xx, :3] = col
    return kit.image(name, a)


def mats(kit):
    m = SimpleNamespace()
    m.band = kit.mat_tex("Band", tex_blocks(
        kit, "band", NAVY, [B1, B1, B2], B2, B0, brick=(10, 6), size=(40, 30), seed=3))
    m.b0brick = kit.mat_tex("RimBrick", tex_blocks(
        kit, "b0brick", NAVY, [B0], B1, NAVY, brick=(10, 6), size=(40, 30), seed=4))
    m.cap = kit.mat_tex("Cap", kit.tex_speckle(
        "cap", B2, [MINT, MINT, MINT, B1], density=0.12, seed=9))
    m.deck = kit.mat_tex("Deck", kit.tex_grain(
        "deck", DW, [DW_SH, DW_SH, DW_HI, DW_DK, DW_SH], n=34, seed=15))
    m.cream = kit.mat_tex("Cream", tex_blocks(
        kit, "cream", C0, [C1], C1, C0, brick=(11, 8), size=(44, 32), seed=12))
    m.bigstone = kit.mat_tex("BigStone", tex_blocks(
        kit, "bigstone", S0, [S1, S2, S2], S3, S1, brick=(12, 8), size=(48, 32), seed=6))
    m.navy = kit.mat_flat("Navy", NAVY)
    m.dark = kit.mat_flat("DarkIn", tsw.OUT)
    m.teal = kit.mat_flat("Teal", B1)
    m.teal_hi = kit.mat_flat("TealHi", B2)
    m.mint = kit.mat_flat("Mint", MINT)
    m.creamflat = kit.mat_flat("CreamFlat", C1)
    m.stoneblob = kit.mat_tex("StoneBlob", kit.tex_speckle(
        "stoneblob", S2, [S1, S1, S3], density=0.12, seed=6))
    return m


def merlon(kit, m, name, pos, yaw=0.0, w=6.0, d=3.4, h=4.4, cap_h=1.8, rnd=None,
           parent=None):
    """One crenellation: dark-blue stone body + chunky light-teal cap slab.
    Pass a random.Random as rnd for hand-placed irregularity."""
    x, y, z = pos
    rot = (0.0, 0.0, yaw)
    if rnd is not None:
        w += rnd.uniform(-0.7, 0.7)
        h += rnd.uniform(-0.6, 0.5)
        cap_h += rnd.uniform(-0.2, 0.3)
        rot = (rnd.uniform(-2.5, 2.5), rnd.uniform(-2.5, 2.5), yaw + rnd.uniform(-6, 6))
    kit.box(name, (x - w / 2, y - d / 2, z), (x + w / 2, y + d / 2, z + h), m.b0brick,
            rot=rot, bevel=0.8, parent=parent)
    cw, cd = w + 1.6, d + 1.4
    kit.box(name + "_Cap", (x - cw / 2, y - cd / 2, z + h - cap_h),
            (x + cw / 2, y + cd / 2, z + h + 0.2), m.cap, rot=rot, bevel=0.7,
            parent=parent)


def round_rim(kit, m, name, cx, cy, r_wall, band_top, deck_z, n_merlons=8, flare=3.8,
              merlon_h=5.0, phase=-67.5, rnd=None, parent=None):
    """Flared parapet ring on a round tower + merlons; leaves a navy disc at deck_z."""
    r_out = r_wall + flare
    prof = [(r_wall - 0.4, band_top - 6.5), (r_out - 0.3, band_top - 2.8),
            (r_out, band_top - 0.5), (r_out - 1.0, band_top),
            (r_wall - 1.2, band_top), (r_wall - 1.4, deck_z)]
    kit.lathe(name, prof, center=(cx, cy, 0), sides=16, mats=[m.navy, m.band, m.b0brick],
              mat_per_segment=[1, 2, 2, 1, 0], parent=parent)
    rm = r_wall + flare / 2 - 0.2
    w = max(5.0, 2 * math.pi * rm / n_merlons - 2.8)
    for i in range(n_merlons):
        a = math.radians(phase) + 2 * math.pi * i / n_merlons
        merlon(kit, m, f"{name}_M{i}",
               (cx + rm * math.cos(a), cy + rm * math.sin(a), band_top - 0.8),
               yaw=math.degrees(a) + 90, w=w, h=merlon_h, rnd=rnd, parent=parent)


def deck_disc(kit, m, name, cx, cy, r, z, angle=-35.0, plank_w=5.0, seed=3, parent=None):
    """Round wooden deck from parallel hewn planks clipped to the circle."""
    grp = kit.group(name, location=(cx, cy, 0), parent=parent)
    grp.rotation_euler = (0, 0, math.radians(angle))
    rnd = random.Random(seed)
    v, k = -r + 0.8, 0
    while v < r - 1.6:
        w = plank_w + rnd.uniform(-0.7, 0.7)
        v1 = min(v + w, r - 0.3)
        vc = (v + v1) / 2
        vm = max(abs(v), abs(v1))
        half = math.sqrt(max(r * r - vm * vm, 1.0)) - 0.2
        kit.log(f"{name}_P{k}", (-half, vc, z + 0.8), (half, vc, z + 0.8), v1 - v, 1.7,
                seed=rnd.randrange(999), jitter=0.14, bevel=0.45, mat=m.deck,
                end=m.deck, parent=grp)
        v = v1 + 0.5
        k += 1
    return grp


def deck_rect(kit, m, name, x0, x1, y0, y1, z, plank_w=5.0, seed=5, parent=None):
    """Rectangular wooden deck: staggered planks over a navy base (gaps show navy)."""
    kit.box(name + "_Base", (x0, y0, z - 1.2), (x1, y1, z + 0.2), m.navy,
            outline=False, parent=parent)
    rnd = random.Random(seed)
    v, k = y0 + 0.6, 0
    while v < y1 - 1.4:
        w = plank_w + rnd.uniform(-0.8, 0.8)
        v1 = min(v + w, y1 - 0.4)
        vc = (v + v1) / 2
        if rnd.random() < 0.55 and x1 - x0 > 20:
            xm = rnd.uniform(x0 + 0.3 * (x1 - x0), x1 - 0.3 * (x1 - x0))
            segs = ((x0 + 0.5, xm - 0.4), (xm + 0.4, x1 - 0.5))
        else:
            segs = ((x0 + 0.5, x1 - 0.5),)
        for j, (a, b) in enumerate(segs):
            kit.log(f"{name}_P{k}_{j}", (a, vc, z + 0.8), (b, vc, z + 0.8), v1 - v, 1.7,
                    seed=rnd.randrange(999), jitter=0.15, bevel=0.45, mat=m.deck,
                    end=m.deck, parent=parent)
        v = v1 + 0.5
        k += 1


def rect_rim(kit, m, name, x0, x1, y0, y1, band_bot, band_top, overhang=1.6, parent=None):
    """Overhanging parapet band around a rectangular deck + inner dark-blue lip."""
    ox0, ox1, oy0, oy1 = x0 - overhang, x1 + overhang, y0 - overhang, y1 + overhang
    t = 3.4  # band thickness (plan)
    kit.box(name + "_F", (ox0, oy0, band_bot), (ox1, oy0 + t, band_top), m.band, bevel=0.9,
            parent=parent)
    kit.box(name + "_B", (ox0, oy1 - t, band_bot), (ox1, oy1, band_top), m.band, bevel=0.9,
            parent=parent)
    kit.box(name + "_L", (ox0, oy0 + 1, band_bot), (ox0 + t, oy1 - 1, band_top), m.band,
            bevel=0.9, parent=parent)
    kit.box(name + "_R", (ox1 - t, oy0 + 1, band_bot), (ox1, oy1 - 1, band_top), m.band,
            bevel=0.9, parent=parent)
    lip = 1.4
    kit.box(name + "_LipF", (ox0 + t - 0.8, oy0 + t - 1.6, band_top - 0.4),
            (ox1 - t + 0.8, oy0 + t - 0.2, band_top + lip), m.b0brick, bevel=0.5,
            parent=parent)
    kit.box(name + "_LipB", (ox0 + t - 0.8, oy1 - t + 0.2, band_top - 0.4),
            (ox1 - t + 0.8, oy1 - t + 1.6, band_top + lip), m.b0brick, bevel=0.5,
            parent=parent)
    kit.box(name + "_LipL", (ox0 + t - 1.6, oy0 + t - 0.5, band_top - 0.4),
            (ox0 + t - 0.2, oy1 - t + 0.5, band_top + lip), m.b0brick, bevel=0.5,
            parent=parent)
    kit.box(name + "_LipR", (ox1 - t + 0.2, oy0 + t - 0.5, band_top - 0.4),
            (ox1 - t + 1.6, oy1 - t + 0.5, band_top + lip), m.b0brick, bevel=0.5,
            parent=parent)
