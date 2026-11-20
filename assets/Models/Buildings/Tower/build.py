"""Tower (Buildings/<Color> Buildings/Tower.png): squat round watchtower with a wide
flared blue parapet ring, irregular light-teal merlon caps, round wooden deck and a
grey-green stone arch hugging a tall teal plank door.

blender -b --factory-startup --python assets/Models/Buildings/Tower/build.py -- --color Blue
"""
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
rng = random.Random(21)

R_TOP = 13.4          # wall radius at the parapet
WALL_Z = 20.0         # cream wall reaches the rim underside
BAND_TOP = 26.5
DECK_Z = 24.2

# wall: flared grey-green stone bottom, cream masonry above
kit.lathe("Wall", [(16.4, 0.0), (15.4, 2.2), (14.1, 6.5), (R_TOP, WALL_Z + 0.6)],
          sides=16, mats=[m.cream, m.bigstone], mat_per_segment=[1, 1, 0])

# parapet ring, irregular merlons, wooden deck
sc.round_rim(kit, m, "Rim", 0, 0, R_TOP, BAND_TOP, DECK_Z, n_merlons=8, flare=4.0,
             merlon_h=5.0, rnd=rng)
sc.deck_disc(kit, m, "Deck", 0, 0, R_TOP - 0.8, DECK_Z, angle=32.0)

# stone arch surround hugging the door, teal arc band above it
RI, RO, SPRING = 5.0, 8.8, 6.4
kit.arch_ring("DoorArch", RI, RO, SPRING, -15.6, -8.0, mat=m.bigstone, contact=False)
kit.arch_ring("TealArc", RO - 0.4, RO + 2.2, 0.6, -14.0, -6.5, mat=m.teal,
              contact=False, z=SPRING - 0.8)

# tall teal plank door, slightly recessed into the arch
door_poly = [(x * 1.02, z) for x, z in kit.arch_path(RI, SPRING)]
kit.prism("DoorPanel", door_poly, -14.6, -12.0, kit.door,
          uv_fn=lambda co: ((co.x + RI) / (2 * RI), co.z / (SPRING + RI)), outline=False)

kit.finalize(__file__, "Tower", views=("front", "q34"))
