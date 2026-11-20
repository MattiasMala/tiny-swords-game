"""Shared materials/helpers for the Extra buildings.

Colours are authored as the BLUE sprite pixels (Extra/Buildings/Blue/*.png).
In the "extra" family only roof tiles, doors/water/banners (#4795a7 group) remap
per team; all wood/stone/plaster/hay colours below stay the same for every colour.
"""

# Blue-sprite palette (sampled from the sprites).
WOOD_HI = (213, 170, 96)    # d5aa60
WOOD_L = (204, 146, 87)     # cc9257
WOOD = (180, 129, 80)       # b48150
WOOD_M = (169, 108, 79)     # a96c4f
WOOD_D = (152, 105, 78)     # 98694e
WOOD_DD = (136, 96, 73)     # 886049
WOOD_SH = (78, 55, 58)      # 4e373a
RWOOD = (192, 109, 80)      # c06d50 (stable door wood)
RWOOD_D = (149, 92, 60)     # 955c3c
RWOOD_DD = (101, 50, 59)    # 65323b
CREAM = (244, 210, 150)     # f4d296 (cut stone)
CREAM_M = (232, 206, 145)   # e8ce91
CREAM_D = (213, 181, 131)   # d5b583
MORTAR = (173, 160, 129)    # ada081
PLASTER = (239, 225, 171)   # efe1ab
PLASTER_M = (225, 220, 163) # e1dca3
PLASTER_D = (209, 179, 144) # d1b390
GREY = (140, 131, 121)      # 8c8379
GREY_D = (110, 118, 117)    # 6e7675
GREY_L = (154, 146, 137)
TILE = (70, 151, 172)       # 4697ac (team)
TILE_L = (99, 183, 186)     # 63b7ba (team)
TILE_D = (72, 88, 132)      # 485884 (team)
TEAM = (71, 149, 167)       # 4795a7 (team)
TEAM_D = (76, 92, 139)      # 4c5c8b (team)
TEAM_L = (139, 216, 200)    # 8bd8c8 (team)
HAY = (220, 170, 70)        # dcaa46
HAY_D = (207, 137, 53)      # cf8935
HAY_L = (249, 204, 99)      # f9cc63
HAY_LL = (249, 226, 121)    # f9e279
IRON = (51, 61, 65)         # 333d41
IRON_L = (88, 108, 123)     # 586c7b


def wood(kit):
    return kit.mat_tex("XWood", kit.tex_grain(
        "xwood", WOOD, [WOOD_M, WOOD_L, WOOD_L, WOOD_D, WOOD_HI, WOOD_DD]))


def endgrain(kit):
    return kit.mat_tex("XEnd", kit.tex_rings("xend", WOOD_HI, WOOD_M, WOOD_DD))


def tile(kit):
    return kit.mat_tex("XTile", kit.tex_scales("xtile", TILE, TILE_L, TILE_D))


def stone(kit):
    return kit.mat_tex("XStone", kit.tex_bricks(
        "xstone", MORTAR, [CREAM, CREAM_M, CREAM, CREAM_D], hi=(248, 233, 178)))


def greystone(kit):
    return kit.mat_tex("XGrey", kit.tex_speckle(
        "xgrey", GREY, [GREY_D] * 3 + [GREY_L] * 2, density=0.12))


def plaster(kit):
    return kit.mat_tex("XPlaster", kit.tex_speckle(
        "xplaster", PLASTER, [PLASTER_M] * 5 + [PLASTER_D], density=0.1))


def hay(kit):
    return kit.mat_tex("XHay", kit.tex_grain(
        "xhay", HAY, [HAY_D, HAY_L, HAY_D, (229, 194, 88), HAY_LL], size=(32, 32), n=38))


def dirt(kit):
    return kit.mat_tex("XDirt", kit.tex_speckle(
        "xdirt", WOOD_HI, [HAY_D, PLASTER, WOOD, HAY], density=0.16, seed=9))


def red_planks(kit):
    return kit.mat_tex("XRedPlanks", kit.tex_planks(
        "xredplanks", WOOD_L, RWOOD, RWOOD_D, RWOOD_DD, planks=4))


def iron(kit):
    return kit.mat_flat("XIron", IRON, rough=0.7)


def contact_x(kit, name, poly_yz, x, grow=0.45):
    """Dark sliver on a wall facing +-X (kit.contact_plate only does Y walls)."""
    cy = sum(p[0] for p in poly_yz) / len(poly_yz)
    cz = sum(p[1] for p in poly_yz) / len(poly_yz)
    grown = []
    for u, v in poly_yz:
        dy, dz = u - cy, v - cz
        ln = max((dy * dy + dz * dz) ** 0.5, 1e-6)
        k = (ln + grow) / ln
        grown.append((cy + dy * k, cz + dz * k))
    return kit.prism(name, grown, x - 0.05, x + 0.05, kit.outline_mat, axis="x", outline=False)


def slat_vent(kit, name, x, yc, z0, z1, w=6.0, rng=None, sign=-1):
    """Slatted hay-loft vent on a wall plane x=const facing sign*X."""
    import random
    rng = rng or random.Random(3)
    hw = w / 2
    wd, en = wood(kit), endgrain(kit)
    up = (sign, 0, 0)
    contact_x(kit, name + "_CP", [(yc - hw - 1.1, z0 - 1.1), (yc + hw + 1.1, z0 - 1.1),
                                  (yc + hw + 1.1, z1 + 1.1), (yc - hw - 1.1, z1 + 1.1)], x)
    kit.prism(name + "_Back", [(yc - hw, z0), (yc + hw, z0), (yc + hw, z1), (yc - hw, z1)],
              min(x + sign * 0.25, x - sign * 0.4), max(x + sign * 0.25, x - sign * 0.4),
              kit.mat_flat("VentDark", (40, 34, 40)), axis="x", outline=False)
    for k, yk in enumerate((yc - w * 0.27, yc, yc + w * 0.27)):
        kit.log(f"{name}_Slat{k}", (x + sign * 0.45, yk, z0 + 0.2), (x + sign * 0.45, yk, z1 - 0.2),
                1.2, 0.8, up=up, mat=wd, end=en, seed=rng.randrange(99), jitter=0.08, bevel=0)
    for nm, zz in ((name + "_Top", z1 + 0.5), (name + "_Bot", z0 - 0.5)):
        kit.log(nm, (x + sign * 0.6, yc - hw - 1.0, zz), (x + sign * 0.6, yc + hw + 1.0, zz),
                1.7, 1.5, up=up, mat=wd, end=en, seed=rng.randrange(99), jitter=0.1, bevel=0.3)
    for nm, yy in ((name + "_L", yc - hw - 0.7), (name + "_R", yc + hw + 0.7)):
        kit.log(nm, (x + sign * 0.55, yy, z0 - 1.1), (x + sign * 0.55, yy, z1 + 1.1), 1.5, 1.3,
                up=up, mat=wd, end=en, seed=rng.randrange(99), jitter=0.1, bevel=0.3)


def footing(kit, name, spans):
    """Half-sunk grey foundation stones. spans: iterable of (a, b) box corners."""
    gs = greystone(kit)
    for k, (a, b) in enumerate(spans):
        kit.box(f"{name}{k}", a, b, gs, bevel=0.45)


def crate(kit, name, cx, cy, w, d, h, rng, rot=0.0):
    """Wooden produce crate; returns the fill height for the contents."""
    import random
    rng = rng or random.Random(1)
    pl = kit.mat_tex("XCrate", kit.tex_planks("xcrate", WOOD_L, WOOD, WOOD_D, WOOD_SH, planks=3))
    wd, en = wood(kit), endgrain(kit)
    g = kit.group(name, location=(cx, cy, 0))
    g.rotation_euler = (0, 0, rot)
    kit.box(name + "_Box", (-w / 2, -d / 2, 0.25), (w / 2, d / 2, h), pl, uv_fit=(0, 2), parent=g)
    for sx in (-1, 1):
        kit.log(f"{name}_Rim{sx}", (sx * w / 2, -d / 2 - 0.3, h - 0.5), (sx * w / 2, d / 2 + 0.3, h - 0.5),
                1.1, 1.0, mat=wd, end=en, seed=rng.randrange(99), jitter=0.08, bevel=0, parent=g)
    for sy in (-1, 1):
        kit.log(f"{name}_RimY{sy}", (-w / 2 - 0.3, sy * d / 2, h - 0.5), (w / 2 + 0.3, sy * d / 2, h - 0.5),
                1.0, 1.1, mat=wd, end=en, seed=rng.randrange(99), jitter=0.08, bevel=0, parent=g)
    kit.box(name + "_Fill", (-w / 2 + 0.4, -d / 2 + 0.4, 0.3), (w / 2 - 0.4, d / 2 - 0.4, h - 0.9),
            kit.mat_flat("CrateDark", (60, 46, 48)), outline=False, parent=g)
    return g, h - 0.9
