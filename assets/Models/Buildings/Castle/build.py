"""Castle (Buildings/<Color> Buildings/Castle.png): squat keep with two fat round
towers bulging forward, a curved gatehouse stepping out between them, three stepped
parapet levels (towers > gatehouse > centre), wooden plank decks and a grey-stone
arch with a teal barred gate and stone steps.

blender -b --factory-startup --python assets/Models/Buildings/Castle/build.py -- --color Blue
"""
import math
import os
import random
import sys

_here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(_here, "..", "..", "_lib"))
sys.path.insert(0, os.path.join(_here, ".."))
import tsw  # noqa: E402
import _stone_common as sc  # noqa: E402

kit = tsw.Kit.from_cli(family="core")
m = sc.mats(kit)
rng = random.Random(5)

TX, TY, TR = 27.5, -6.0, 14.6       # tower centres / top radius
T_BAND, T_DECK = 27.5, 25.0
C_WALL, C_BAND_BOT, C_BAND_TOP = 17.0, 16.0, 20.5
G_TOP = 19.5                         # gatehouse bay height

# central block + stone base course
kit.box("Walls", (-TX, -10, 0), (TX, 16, C_WALL), m.cream, bevel=0.6)
kit.box("Base", (-TX - 2, -12, 0), (TX + 2, 18, 3.5), m.bigstone, bevel=1.0)
for k, (bx, by) in enumerate(((-16, -11.6), (16, -11.6), (-27, 17.2), (27, 17.2),
                              (0, 17.6))):
    kit.blob(f"BaseRock{k}", (bx, by, 1.2), (3.2, 2.6, 2.2), m.stoneblob,
             seed=60 + k, jitter=0.18)

# fat round corner towers, parapet rings, diagonal plank decks, teal trim
for s, nm in ((-1, "W"), (1, "E")):
    cx = s * TX
    kit.lathe(f"Tower_{nm}", [(17.2, 0.0), (16.2, 2.5), (15.2, 7.0), (TR, 21.6)],
              center=(cx, TY, 0), sides=16, mats=[m.cream, m.bigstone],
              mat_per_segment=[1, 1, 0])
    kit.lathe(f"Trim_{nm}", [(TR + 0.35, 19.2), (TR + 0.5, 20.0), (TR + 0.35, 20.8)],
              center=(cx, TY, 0), sides=16, mats=[m.teal], outline=False)
    sc.round_rim(kit, m, f"Rim_{nm}", cx, TY, TR, T_BAND, T_DECK, n_merlons=8,
                 flare=4.0, merlon_h=5.0, rnd=rng)
    sc.deck_disc(kit, m, f"Deck_{nm}", cx, TY, TR - 1.0, T_DECK, angle=s * 35.0,
                 seed=3 + s)

# central parapet + deck between the towers (lowest level)
sc.rect_rim(kit, m, "Rim", -22, 22, -9.5, 14.5, C_BAND_BOT, C_BAND_TOP)
sc.deck_rect(kit, m, "Deck", -20, 20, -8.2, 13.2, C_BAND_TOP - 1.8, seed=11)
for sx in (-1, 1):
    sc.merlon(kit, m, f"MerlonB_{sx}", (sx * 12.0, 15.4, C_BAND_TOP - 0.8), h=4.2,
              rnd=rng)
    sc.merlon(kit, m, f"MerlonCF_{sx}", (sx * 16.0, -9.4, C_BAND_TOP - 0.8), h=2.6,
              cap_h=1.5, rnd=rng)
sc.merlon(kit, m, "MerlonB_0", (0, 15.4, C_BAND_TOP - 0.8), h=4.2, rnd=rng)

# curved gatehouse bay stepping out, with its own band + merlons (middle level)
bay = [(-10.8, -9.0), (10.8, -9.0), (10.8, -13.5)]
for q in range(1, 10):
    t = math.pi * q / 10
    bay.append((10.8 * math.cos(t), -13.5 - 6.8 * math.sin(t)))
bay.append((-10.8, -13.5))
kit.prism("Bay", bay, 0.0, G_TOP, m.cream, axis="z")
gband = [(-12.3, -8.5), (12.3, -8.5), (12.3, -13.8)]
for q in range(1, 10):
    t = math.pi * q / 10
    gband.append((12.3 * math.cos(t), -13.8 - 8.0 * math.sin(t)))
gband.append((-12.3, -13.8))
kit.prism("GateBand", gband, G_TOP - 0.3, G_TOP + 3.6, m.band, axis="z")
for ang, gx, gy in ((35, -8.6, -18.0), (0, 0.0, -20.4), (-35, 8.6, -18.0)):
    sc.merlon(kit, m, f"MerlonG_{ang}", (gx, gy, G_TOP + 3.0), yaw=ang, w=5.4, h=3.2,
              cap_h=1.6, rnd=rng)

# grey-stone arch, teal arc, dark tunnel with barred gate
RI, RO, SPRING = 6.6, 10.6, 4.5
kit.arch_ring("GateArch", RI, RO, SPRING, -21.6, -17.0, mat=m.bigstone, contact=False)
gate_poly = [(x * 1.02, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("GateHole", gate_poly, -20.0, -14.0, m.dark, outline=False)
kit.arch_ring("TealArc", RO - 0.2, RO + 2.0, 0.6, -20.8, -16.0, mat=m.teal,
              contact=False, z=SPRING - 0.3)
for k, z in enumerate((1.5, 4.6, 7.7)):
    kit.box(f"GateBar{k}", (-5.4, -21.0, z), (5.4, -19.8, z + 2.4), m.teal, bevel=0.5)
    kit.box(f"GateBarHi{k}", (-5.4, -21.05, z + 1.8), (5.4, -20.3, z + 2.4), m.teal_hi,
            outline=False)
for k, (bx, bz) in enumerate(((-2.6, 9.3), (0.0, 10.1), (2.6, 9.3))):
    kit.blob(f"GateStone{k}", (bx, -19.6, bz), (1.9, 1.2, 1.7), m.navy, seed=20 + k,
             outline=False, flatten_bottom=False)

# stone steps out the front
kit.box("Step1", (-5.0, -24.6, 0), (5.0, -21.0, 1.5), m.bigstone, bevel=0.6)
kit.box("Step2", (-3.4, -27.0, 0), (3.4, -24.7, 0.9), m.bigstone, bevel=0.5)

kit.finalize(__file__, "Castle", views=("front", "q34"))
