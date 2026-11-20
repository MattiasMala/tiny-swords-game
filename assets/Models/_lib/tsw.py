"""Tiny Swords 3D kit: shared helpers for rebuilding the 2D sprites as Blender models.

Every model lives in ``assets/Models/<Group>/<Name>/build.py`` and is run headless:

    blender -b --factory-startup --python assets/Models/<Group>/<Name>/build.py -- --color Red

A build script looks like::

    import os, sys
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "_lib"))
    import tsw

    kit = tsw.Kit.from_cli(family="core")   # "core", "extra" or None (no team colour)
    kit.box("Base", (-5, -5, 0), (5, 5, 2), kit.stone)
    kit.finalize(__file__, "Barracks", views=("front", "q34"))

Conventions
- Geometry is authored in *units*: 1 unit = 0.1 m (the root empty is scaled 0.1).
  Front of the model faces -Y, Z is up. Sprites read at ~3.2 px per unit.
- Colours are always written as the **Blue** sprite colour; ``Kit.c`` remaps them
  to the requested team colour using palettes.json (measured from the sprites).
- Every solid gets a dark inverted-hull outline unless ``outline=False``.
- Visual effects (fire, candle flames, gold glints, smoke) are never modelled: place a
  ``Kit.fx`` socket; the game draws the 2D sprite sheet from ``FX/`` there.
- Moving pieces (sails, gears, cranks) go under a ``Kit.part`` pivot so they export as
  their own node.
- ``finalize`` also writes the game asset ``<stem>.glb``: one merged mesh per part, flat
  colours + outline folded into one palette texture, backface culling on (needed by the
  outline hull). build_all.py checks it against the triangle budgets.
"""
import argparse
import json
import math
import os
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

LIB_DIR = os.path.dirname(os.path.abspath(__file__))
MODELS_DIR = os.path.dirname(LIB_DIR)
ASSETS_DIR = os.path.dirname(MODELS_DIR)
COLORS = ("Blue", "Black", "Purple", "Red", "Yellow")

# Blue sprite palette (sRGB 0-255).
OUT = (22, 28, 46)
W0, W1, W2, W3 = (116, 81, 75), (141, 104, 87), (189, 138, 89), (229, 190, 118)
C0, C1 = (187, 174, 147), (225, 220, 163)            # plaster
B0, B1, B2 = (76, 92, 139), (71, 149, 167), (99, 183, 186)   # team colour: shade, body, light
S0, S1, S2, S3 = (63, 74, 80), (84, 114, 111), (128, 158, 148), (164, 185, 170)  # grey-green stone
G0, G1 = (140, 131, 121), (152, 142, 132)            # warm grey stone

DENS = 3.2  # texels per unit

# 2D effect sprite sheets in Models/FX/<kind>.png (horizontal strips, made by FX/make_fx.py).
# height = default size in units (0.1 m).
FX_KINDS = {
    "fire": {"frames": 8, "fps": 10, "height": 9.0,
             "note": "Animated 2D flipbook billboard; add a flickering point light in game."},
    "candle": {"frames": 6, "fps": 8, "height": 3.0,
               "note": "Animated 2D flipbook billboard; small warm point light at night."},
    "sparkle": {"frames": 6, "fps": 8, "height": 3.0,
                "note": "Occasional glint; play at random intervals, not every frame."},
    "smoke": {"frames": 8, "fps": 6, "height": 10.0,
              "note": "Chimney smoke; prefer a small particle emitter in game, this sheet is a fallback."},
}


def rgb_hex(c):
    return "#%02x%02x%02x" % tuple(int(v) for v in c[:3])


def hex_rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def _new_material(name):
    """Node material with an empty tree (use_nodes is implicit from Blender 5)."""
    m = bpy.data.materials.new(name)
    if m.node_tree is None:
        import warnings
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", DeprecationWarning)
            m.use_nodes = True
    m.node_tree.nodes.clear()
    return m


def set_viewport_shading():
    """Open saved files in Material Preview: in Solid mode the inverted-hull outline
    shell is drawn without backface culling and hides the whole model in black."""
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                shading = area.spaces.active.shading
                shading.type = "MATERIAL"
                shading.show_backface_culling = True


def srgb_to_linear(c):
    def f(v):
        v /= 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return (f(c[0]), f(c[1]), f(c[2]), 1.0)


def _palette_map(family, color):
    if family is None or color == "Blue":
        return {}
    with open(os.path.join(LIB_DIR, "palettes.json"), encoding="utf-8") as fh:
        table = json.load(fh)
    return {hex_rgb(k): hex_rgb(v) for k, v in table[family][color].items()}


def cli_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--color", default="Blue", choices=COLORS)
    ap.add_argument("--no-render", action="store_true")
    ap.add_argument("--size", type=int, default=640, help="longest render side in px")
    return ap.parse_args(argv)


def reset_scene():
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for coll in (bpy.data.meshes, bpy.data.materials, bpy.data.images, bpy.data.cameras, bpy.data.lights):
        for block in list(coll):
            if block.users == 0:
                coll.remove(block)


def _be_gentle():
    """Keep headless builds from starving the desktop: below-normal priority and a few threads.
    TSW_THREADS overrides the thread count (default: a quarter of the cores, at least 2)."""
    if not bpy.app.background:
        return
    if sys.platform == "win32":
        import ctypes
        k32 = ctypes.windll.kernel32
        k32.SetPriorityClass(k32.GetCurrentProcess(), 0x00004000)   # BELOW_NORMAL_PRIORITY_CLASS
    else:
        try:
            os.nice(10)
        except OSError:
            pass
    r = bpy.context.scene.render
    r.threads_mode = "FIXED"
    r.threads = int(os.environ.get("TSW_THREADS", max(2, (os.cpu_count() or 4) // 4)))


def render_slot():
    """Machine-wide limit on concurrent GPU renders (TSW_RENDER_SLOTS, default 2): many parallel
    EEVEE renders crashed the GPU driver. Blocks until one of the slot files can be locked; the
    lock is released when the returned handle is closed or the process exits (also on crashes)."""
    import tempfile
    import time
    slots = max(1, int(os.environ.get("TSW_RENDER_SLOTS", "2")))
    folder = os.path.join(tempfile.gettempdir(), "tsw_render_slots")
    os.makedirs(folder, exist_ok=True)
    while True:
        for i in range(slots):
            fh = open(os.path.join(folder, f"slot{i}.lock"), "a+b")
            try:
                fh.seek(0)
                if sys.platform == "win32":
                    import msvcrt
                    msvcrt.locking(fh.fileno(), msvcrt.LK_NBLCK, 1)
                else:
                    import fcntl
                    fcntl.flock(fh, fcntl.LOCK_EX | fcntl.LOCK_NB)
                return fh
            except OSError:
                fh.close()
        time.sleep(0.5)


class Kit:
    """Material + geometry toolbox bound to one team colour."""

    def __init__(self, color="Blue", family=None, outline_w=0.35, args=None):
        self.color = color
        self.family = family
        self.args = args
        self.cmap = _palette_map(family, color)
        self.outline_w = outline_w
        self._cache = {}
        reset_scene()
        _be_gentle()
        self.coll = bpy.context.scene.collection
        self.root = bpy.data.objects.new("Model", None)
        self.coll.objects.link(self.root)
        self.root.scale = (0.1, 0.1, 0.1)

    @classmethod
    def from_cli(cls, family=None, **kw):
        args = cli_args()
        if family is None:
            args.color = "Blue"
        return cls(args.color, family, args=args, **kw)

    # ------------------------------------------------------------ colours
    def c(self, rgb):
        """Blue-sprite colour -> team colour (tuple or '#hex')."""
        if isinstance(rgb, str):
            rgb = hex_rgb(rgb)
        rgb = tuple(int(v) for v in rgb[:3])
        return self.cmap.get(rgb, rgb)

    # ------------------------------------------------------------ textures
    def image(self, name, rgba_rows):
        """rgba_rows: HxWx4 uint8 array, row 0 = top. Returns a packed, pixel-crisp image."""
        arr = np.asarray(rgba_rows, dtype=np.float32) / 255.0
        h, w = arr.shape[:2]
        img = bpy.data.images.new(name, w, h, alpha=True)
        img.pixels.foreach_set(np.flipud(arr).ravel())
        img.pack()
        return img

    def _canvas(self, w, h, base):
        a = np.zeros((h, w, 4), np.uint8)
        a[:, :, :3] = self.c(base)
        a[:, :, 3] = 255
        return a

    def tex_grain(self, name, base, streaks, size=(32, 64), n=26, seed=11):
        """Tileable vertical grain (wood, straw, bark). Streak colours are picked at random."""
        w, h = size
        a = self._canvas(w, h, base)
        rnd = random.Random(seed)
        cols = [self.c(s) for s in streaks]
        for _ in range(n):
            x, y, ln = rnd.randrange(w), rnd.randrange(h), rnd.randrange(h // 6, int(h * 0.62))
            col, wob = rnd.choice(cols), 0
            for i in range(ln):
                if rnd.random() < 0.12:
                    wob += rnd.choice((-1, 1))
                a[(y + i) % h, (x + wob) % w, :3] = col
        return self.image(name, a)

    def tex_rings(self, name, light, dark, rim, size=16):
        a = self._canvas(size, size, light)
        cc = (size - 1) / 2
        for y in range(size):
            for x in range(size):
                r = math.hypot(x - cc, y - cc)
                if int(r) % 3 == 2:
                    a[y, x, :3] = self.c(dark)
                if x in (0, size - 1) or y in (0, size - 1):
                    a[y, x, :3] = self.c(rim)
        return self.image(name, a)

    def tex_speckle(self, name, base, specks, size=(32, 32), density=0.08, seed=3):
        w, h = size
        a = self._canvas(w, h, base)
        rnd = random.Random(seed)
        cols = [self.c(s) for s in specks]
        for _ in range(int(w * h * density)):
            a[rnd.randrange(h), rnd.randrange(w), :3] = rnd.choice(cols)
        return self.image(name, a)

    def tex_planks(self, name, hi, mid, lo, gap, planks=3, size=(24, 32), seed=5):
        """Vertical planks; rotate the UVs for horizontal boards."""
        w, h = size
        a = self._canvas(w, h, mid)
        pw = w // planks
        for x in range(w):
            k = x % pw
            col = gap if k == 0 else hi if k == 1 else lo if k >= pw - 2 else mid
            a[:, x, :3] = self.c(col)
        rnd = random.Random(seed)
        for _ in range(w * h // 40):
            x, y = rnd.randrange(w), rnd.randrange(h)
            if tuple(a[y, x, :3]) == self.c(mid):
                a[y, x, :3] = self.c(lo)
        return self.image(name, a)

    def tex_bricks(self, name, mortar, faces, hi=None, brick=(8, 5), size=(32, 30), seed=7):
        """Running-bond masonry, tileable when size is a multiple of brick."""
        w, h = size
        bw, bh = brick
        a = self._canvas(w, h, mortar)
        rnd = random.Random(seed)
        cols = [self.c(f) for f in faces]
        for row in range(h // bh):
            off = (bw // 2) * (row % 2)
            for bx in range(-1, w // bw + 1):
                col = rnd.choice(cols)
                x0 = bx * bw + off
                for y in range(row * bh + 1, row * bh + bh):
                    for x in range(x0 + 1, x0 + bw):
                        a[y % h, x % w, :3] = col
                if hi is not None:
                    for x in range(x0 + 1, x0 + bw - 1):
                        a[(row * bh + 1) % h, x % w, :3] = self.c(hi)
        return self.image(name, a)

    def tex_scales(self, name, body, light, shade, size=16):
        """One roof scale tile (mapped 0..1 per tile)."""
        a = self._canvas(size, size, body)
        sh, li = self.c(shade), self.c(light)
        a[-2:, :, :3] = sh
        a[:, 0, :3] = sh
        a[:, -1, :3] = sh
        a[2:4, 3:10, :3] = li
        a[4, 2:5, :3] = li
        for y in range(5, 12):
            a[y, 13, :3] = sh if y % 3 else self.c(body)
        return self.image(name, a)

    def tex_sprite(self, name, rel_path, box):
        """Crop (left, top, right, bottom) of a sprite under assets/."""
        src = bpy.data.images.load(os.path.join(ASSETS_DIR, rel_path), check_existing=True)
        w, h = src.size
        px = np.flipud(np.asarray(src.pixels[:], np.float32).reshape(h, w, 4))
        l, t, r, b = box
        crop = (px[t:b, l:r] * 255).round().astype(np.uint8)
        for y in range(crop.shape[0]):
            for x in range(crop.shape[1]):
                crop[y, x, :3] = self.c(tuple(crop[y, x, :3]))
        return self.image(name, crop)

    # ------------------------------------------------------------ materials
    def mat_tex(self, name, img, rough=1.0, emission=0.0):
        key = ("tex", name)
        if key in self._cache:
            return self._cache[key]
        m = _new_material(name)
        nt = m.node_tree
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = img
        tex.interpolation = "Closest"
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = rough
        if "Specular IOR Level" in bsdf.inputs:
            bsdf.inputs["Specular IOR Level"].default_value = 0.0
        if emission:
            nt.links.new(tex.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = emission
        nt.links.new(bsdf.outputs[0], out.inputs[0])
        avg = np.asarray(img.pixels[:], np.float32).reshape(-1, 4)[:, :3].mean(0)
        m.diffuse_color = (*avg, 1.0)
        self._cache[key] = m
        return m

    def mat_flat(self, name, rgb, rough=1.0, emission=0.0):
        rgb = self.c(rgb)
        key = ("flat", name, rgb)
        if key in self._cache:
            return self._cache[key]
        m = _new_material(name)
        nt = m.node_tree
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        bsdf.inputs["Base Color"].default_value = srgb_to_linear(rgb)
        bsdf.inputs["Roughness"].default_value = rough
        if "Specular IOR Level" in bsdf.inputs:
            bsdf.inputs["Specular IOR Level"].default_value = 0.0
        if emission:
            bsdf.inputs["Emission Color"].default_value = srgb_to_linear(rgb)
            bsdf.inputs["Emission Strength"].default_value = emission
        nt.links.new(bsdf.outputs[0], out.inputs[0])
        m.diffuse_color = srgb_to_linear(rgb)
        self._cache[key] = m
        return m

    def _lazy(self, key, make):
        if key not in self._cache:
            self._cache[key] = make()
        return self._cache[key]

    # Ready-made sprite materials (team-recoloured where the sprites are).
    @property
    def wood(self):
        return self._lazy("wood", lambda: self.mat_tex(
            "Wood", self.tex_grain("wood", W2, [W1, W1, W1, W3, W3, W0])))

    @property
    def endgrain(self):
        return self._lazy("endgrain", lambda: self.mat_tex("EndGrain", self.tex_rings("endgrain", W3, W2, W1)))

    @property
    def plaster(self):
        return self._lazy("plaster", lambda: self.mat_tex(
            "Plaster", self.tex_speckle("plaster", C1, [(214, 206, 152)] * 6 + [C0], density=0.08)))

    @property
    def door(self):
        return self._lazy("door", lambda: self.mat_tex("Door", self.tex_planks("door", B2, B1, B0, OUT)))

    @property
    def tile(self):
        return self._lazy("tile", lambda: self.mat_tex("RoofTile", self.tex_scales("tile", B1, B2, B0)))

    @property
    def team(self):
        return self._lazy("team", lambda: self.mat_flat("Team", B1))

    @property
    def team_dark(self):
        return self._lazy("team_dark", lambda: self.mat_flat("TeamDark", B0))

    @property
    def stone(self):
        return self._lazy("stone", lambda: self.mat_tex(
            "Stone", self.tex_bricks("stone", S0, [S1, S2, S2, S1], hi=S3)))

    @property
    def glass(self):
        return self._lazy("glass", lambda: self.mat_tex(
            "Glass", self.tex_sprite("glass", "Buildings/Blue Buildings/House3.png", (52, 126, 59, 134))))

    @property
    def iron(self):
        return self._lazy("iron", lambda: self.mat_flat("Iron", (40, 46, 70), rough=0.6))

    @property
    def outline_mat(self):
        def make():
            m = _new_material("Outline")
            nt = m.node_tree
            out = nt.nodes.new("ShaderNodeOutputMaterial")
            em = nt.nodes.new("ShaderNodeEmission")
            em.inputs["Color"].default_value = srgb_to_linear(OUT)
            nt.links.new(em.outputs[0], out.inputs[0])
            m.use_backface_culling = True
            m.diffuse_color = srgb_to_linear(OUT)
            return m
        return self._lazy("outline", make)

    # ------------------------------------------------------------ mesh plumbing
    def finish(self, name, bm, mats, outline=True, parent=None, recalc=True):
        """bmesh -> object under the model root (closed solids get recalculated normals)."""
        if recalc:
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        for m in mats:
            me.materials.append(m)
        o = bpy.data.objects.new(name, me)
        self.coll.objects.link(o)
        o.parent = parent or self.root
        if outline:
            self.add_outline(o)
        return o

    def add_outline(self, o, width=None):
        me = o.data
        me.materials.append(self.outline_mat)
        mod = o.modifiers.new("Outline", "SOLIDIFY")
        mod.thickness = width or self.outline_w
        mod.offset = 1.0
        mod.use_flip_normals = True
        mod.use_even_offset = True
        mod.use_quality_normals = True
        mod.use_rim = False
        mod.material_offset = len(me.materials) - 1

    def group(self, name, parent=None, location=(0, 0, 0)):
        e = bpy.data.objects.new(name, None)
        self.coll.objects.link(e)
        e.parent = parent or self.root
        e.location = location
        return e

    def part(self, name, pivot=(0, 0, 0), parent=None):
        """Pivot empty for a piece the game animates (windmill sails, gear, crank, flag).
        Meshes parented under it are exported as a separate glTF node named `part_<name>`
        whose origin is the pivot, instead of being merged into the static body."""
        e = self.group(f"Part_{name}", parent, pivot)
        e["tsw_part"] = name
        return e

    def fx(self, kind, location, height=None, name=None, parent=None):
        """2D visual effect socket (fire, candle, sparkle, smoke): effects are NOT modelled.
        Creates an empty `FX_<name>` carrying glTF extras the game reads (sprite sheet, frames,
        fps, size in metres) plus a camera-facing preview card (frame 0) that only exists in the
        .blend/renders and is never exported. See FX/README.md."""
        spec = FX_KINDS[kind]
        h = height or spec["height"]
        e = self.group(f"FX_{name or kind}", parent, location)
        e.empty_display_type = "SPHERE"
        e.empty_display_size = h * 0.25
        e["tsw_fx"] = kind
        e["sprite"] = f"FX/{kind}.png"
        e["frames"] = spec["frames"]
        e["fps"] = spec["fps"]
        e["height_m"] = round(h * 0.1, 4)
        e["note"] = spec["note"]

        img = bpy.data.images.load(os.path.join(MODELS_DIR, "FX", f"{kind}.png"), check_existing=True)
        img.pack()
        fw, fh = img.size[0] / spec["frames"], img.size[1]
        w = h * fw / fh
        bm = bmesh.new()
        uvl = bm.loops.layers.uv.verify()
        vs = [bm.verts.new(v) for v in ((-w / 2, 0, 0), (w / 2, 0, 0), (w / 2, h, 0), (-w / 2, h, 0))]
        f = bm.faces.new(vs)
        u1 = 1.0 / spec["frames"]
        for lp, t in zip(f.loops, ((0, 0), (u1, 0), (u1, 1), (0, 1))):
            lp[uvl].uv = t
        key = ("fxmat", kind)
        if key not in self._cache:
            m = _new_material(f"FX_{kind}")
            nt = m.node_tree
            out = nt.nodes.new("ShaderNodeOutputMaterial")
            tex = nt.nodes.new("ShaderNodeTexImage")
            tex.image = img
            tex.interpolation = "Closest"
            em = nt.nodes.new("ShaderNodeEmission")
            em.inputs["Strength"].default_value = 1.0
            tr = nt.nodes.new("ShaderNodeBsdfTransparent")
            mix = nt.nodes.new("ShaderNodeMixShader")
            nt.links.new(tex.outputs["Color"], em.inputs["Color"])
            nt.links.new(tex.outputs["Alpha"], mix.inputs[0])
            nt.links.new(tr.outputs[0], mix.inputs[1])
            nt.links.new(em.outputs[0], mix.inputs[2])
            nt.links.new(mix.outputs[0], out.inputs[0])
            self._cache[key] = m
        card = self.finish(f"FX_{name or kind}_Preview", bm, [self._cache[key]], outline=False,
                           parent=e, recalc=False)
        card["tsw_preview"] = True
        card.visible_shadow = False
        return e

    @staticmethod
    def planar_uv(bm, tex_px=(32, 32), long_axis=None, end_index=None, half=(1, 1), dens=DENS):
        """Box projection at `dens` texels/unit; V follows long_axis (wood grain)."""
        uv = bm.loops.layers.uv.verify()
        for f in bm.faces:
            n = f.normal
            a = max(range(3), key=lambda i: abs(n[i]))
            if end_index is not None and a == long_axis:
                f.material_index = end_index
                for lp in f.loops:
                    co = lp.vert.co
                    lp[uv].uv = (0.5 + co.x / (2 * half[0]), 0.5 + co.y / (2 * half[1]))
                continue
            others = [i for i in range(3) if i != a]
            if long_axis in others:
                ua, va = [i for i in others if i != long_axis][0], long_axis
            else:
                ua, va = others
            for lp in f.loops:
                co = lp.vert.co
                lp[uv].uv = (co[ua] * dens / tex_px[0], co[va] * dens / tex_px[1])

    @staticmethod
    def frame(p0, p1, up=(0, 0, 1)):
        """Matrix whose local Z runs p0->p1 and local Y leans toward `up`."""
        p0, p1 = Vector(p0), Vector(p1)
        z = (p1 - p0).normalized()
        upv = Vector(up)
        y = upv - upv.dot(z) * z
        if y.length < 1e-6:
            y = Vector((1, 0, 0)) - Vector((1, 0, 0)).dot(z) * z
        y.normalize()
        x = y.cross(z)
        m = Matrix((x, y, z)).transposed().to_4x4()
        m.translation = p0
        return m

    # ------------------------------------------------------------ primitives
    def log(self, name, p0, p1, w, h, up=(0, 0, 1), roll=0.0, seed=0, jitter=0.22, bevel=0.6,
            mat=None, end=None, outline=True, parent=None):
        """Chunky hand-hewn square beam p0->p1 (w across local X, h toward `up`)."""
        p0, p1 = Vector(p0), Vector(p1)
        length = (p1 - p0).length
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector((v.co.x * w, v.co.y * h, (v.co.z + 0.5) * length))
        bv = min(bevel, 0.3 * min(w, h))
        if bv > 0:
            bmesh.ops.bevel(bm, geom=bm.verts[:] + bm.edges[:], offset=bv, segments=1,
                            profile=0.5, affect="EDGES", clamp_overlap=True)
        rnd = random.Random(seed)
        for v in bm.verts:
            v.co += Vector((rnd.uniform(-1, 1) * jitter, rnd.uniform(-1, 1) * jitter,
                            rnd.uniform(-1, 1) * jitter * 0.5))
        bm.normal_update()
        self.planar_uv(bm, (32, 64), long_axis=2, end_index=1, half=(w / 2, h / 2))
        o = self.finish(name, bm, [mat or self.wood, end or self.endgrain], outline, parent)
        o.matrix_basis = self.frame(p0, p1, up) @ Matrix.Rotation(roll, 4, "Z")
        return o

    def cyl(self, name, p0, p1, r, sides=10, mat=None, cap=None, up=(0, 0, 1), jitter=0.0, seed=0,
            r1=None, outline=True, parent=None, tex_px=(32, 64)):
        """Round log / pillar / barrel stave p0->p1, radius r (r1 = radius at p1 for tapers)."""
        p0, p1 = Vector(p0), Vector(p1)
        length = (p1 - p0).length
        r1 = r if r1 is None else r1
        rnd = random.Random(seed)
        bm = bmesh.new()
        uv = bm.loops.layers.uv.verify()
        rings = []
        for z, rr in ((0.0, r), (length, r1)):
            ring = []
            for i in range(sides):
                a = 2 * math.pi * i / sides
                k = rr + rnd.uniform(-jitter, jitter)
                ring.append(bm.verts.new((k * math.cos(a), k * math.sin(a), z)))
            rings.append(ring)
        circ = 2 * math.pi * max(r, r1)
        for i in range(sides):
            j = (i + 1) % sides
            f = bm.faces.new((rings[0][i], rings[0][j], rings[1][j], rings[1][i]))
            u0, u1 = i / sides * circ * DENS / tex_px[0], (i + 1) / sides * circ * DENS / tex_px[0]
            for lp, (uu, vv) in zip(f.loops, ((u0, 0), (u1, 0), (u1, length), (u0, length))):
                lp[uv].uv = (uu, vv * DENS / tex_px[1])
        for ring, rr in ((rings[0], r), (rings[1], r1)):
            f = bm.faces.new(ring)
            f.material_index = 1
            for lp in f.loops:
                lp[uv].uv = (0.5 + lp.vert.co.x / (2 * rr), 0.5 + lp.vert.co.y / (2 * rr))
        o = self.finish(name, bm, [mat or self.wood, cap or self.endgrain], outline, parent)
        o.matrix_basis = self.frame(p0, p1, up)
        return o

    def lathe(self, name, profile, center=(0, 0, 0), sides=16, mat=None, mats=None, outline=True,
              parent=None, tex_px=(32, 32), mat_per_segment=None):
        """Revolve [(radius, z), ...] (bottom -> top) around Z. r=0 endpoints close the shape.
        mat_per_segment: optional list of material indices per profile segment (into mats)."""
        bm = bmesh.new()
        uv = bm.loops.layers.uv.verify()
        rings = []
        for rr, z in profile:
            if rr <= 1e-6:
                rings.append([bm.verts.new((0, 0, z))])
            else:
                rings.append([bm.verts.new((rr * math.cos(2 * math.pi * i / sides),
                                            rr * math.sin(2 * math.pi * i / sides), z))
                              for i in range(sides)])
        vacc = 0.0
        circ = 2 * math.pi * max(p[0] for p in profile)
        for k in range(len(rings) - 1):
            a, b = rings[k], rings[k + 1]
            seg = math.hypot(profile[k + 1][0] - profile[k][0], profile[k + 1][1] - profile[k][1])
            for i in range(sides):
                j = (i + 1) % sides
                if len(a) == 1:
                    f = bm.faces.new((a[0], b[i], b[j])[::-1])
                elif len(b) == 1:
                    f = bm.faces.new((a[i], a[j], b[0]))
                else:
                    f = bm.faces.new((a[i], a[j], b[j], b[i]))
                if mat_per_segment:
                    f.material_index = mat_per_segment[k]
                for lp in f.loops:
                    co = lp.vert.co
                    ang = (math.atan2(co.y, co.x) / (2 * math.pi)) % 1.0
                    lp[uv].uv = (ang * circ * DENS / tex_px[0],
                                 (vacc + (seg if lp.vert in b else 0)) * DENS / tex_px[1])
            vacc += seg
        if len(rings[0]) > 1:
            bm.faces.new(rings[0])
        if len(rings[-1]) > 1:
            bm.faces.new(rings[-1])
        o = self.finish(name, bm, mats or [mat or self.wood], outline, parent)
        o.location = center
        return o

    def box(self, name, a, b, mat, tex_px=(32, 32), outline=True, uv_fit=None, parent=None,
            rot=(0, 0, 0), bevel=0.0):
        """Axis box a..b. uv_fit=(u_axis, v_axis) stretches the texture once over the box."""
        a, b = Vector(a), Vector(b)
        c, s = (a + b) / 2, b - a
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector((v.co.x * s.x, v.co.y * s.y, v.co.z * s.z))
        if bevel > 0:
            bmesh.ops.bevel(bm, geom=bm.verts[:] + bm.edges[:], offset=min(bevel, 0.3 * min(s)),
                            segments=1, profile=0.5, affect="EDGES", clamp_overlap=True)
        bm.normal_update()
        self.planar_uv(bm, tex_px)
        if uv_fit is not None:
            ua, va = uv_fit
            uvl = bm.loops.layers.uv.verify()
            for f in bm.faces:
                for lp in f.loops:
                    co = lp.vert.co
                    lp[uvl].uv = (co[ua] / s[ua] + 0.5, co[va] / s[va] + 0.5)
        o = self.finish(name, bm, [mat], outline, parent)
        o.location = c
        o.rotation_euler = Euler([math.radians(v) for v in rot])
        return o

    def prism(self, name, poly, a0, a1, mat, axis="y", tex_px=(32, 32), uv_fn=None, outline=True,
              parent=None):
        """Extrude a 2D polygon along `axis` from a0 to a1.
        axis 'y': poly is (x, z); 'z': poly is (x, y); 'x': poly is (y, z)."""
        def p3(u, v, t):
            return {"y": (u, t, v), "z": (u, v, t), "x": (t, u, v)}[axis]
        bm = bmesh.new()
        front = [bm.verts.new(p3(u, v, a0)) for u, v in poly]
        back = [bm.verts.new(p3(u, v, a1)) for u, v in poly]
        bm.faces.new(front)
        bm.faces.new(list(reversed(back)))
        n = len(poly)
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((front[i], front[j], back[j], back[i]))
        bm.normal_update()
        self.planar_uv(bm, tex_px)
        if uv_fn is not None:
            uv = bm.loops.layers.uv.verify()
            for f in bm.faces:
                for lp in f.loops:
                    lp[uv].uv = uv_fn(lp.vert.co)
        return self.finish(name, bm, [mat], outline, parent)

    def blob(self, name, center, radii, mat, subdiv=2, jitter=0.12, seed=0, flatten_bottom=True,
             outline=True, parent=None, tex_px=(32, 32)):
        """Lumpy rock / bush / hay: noisy icosphere with radii (rx, ry, rz)."""
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=1.0)
        rnd = random.Random(seed)
        for v in bm.verts:
            k = 1.0 + rnd.uniform(-jitter, jitter)
            v.co = Vector((v.co.x * radii[0] * k, v.co.y * radii[1] * k, v.co.z * radii[2] * k))
            if flatten_bottom and v.co.z < -radii[2] * 0.35:
                v.co.z = -radii[2] * 0.35
        bm.normal_update()
        self.planar_uv(bm, tex_px)
        o = self.finish(name, bm, [mat], outline, parent)
        o.location = center
        return o

    def mesh(self, name, verts, faces, mats, uv=None, face_mats=None, outline=True, parent=None,
             tex_px=(32, 32), location=(0, 0, 0)):
        """Raw mesh. uv: None -> box projection, or list (per face) of per-loop (u, v)."""
        bm = bmesh.new()
        vs = [bm.verts.new(v) for v in verts]
        fs = [bm.faces.new([vs[i] for i in f]) for f in faces]
        bm.normal_update()
        self.planar_uv(bm, tex_px)
        if uv is not None:
            layer = bm.loops.layers.uv.verify()
            for f, fuv in zip(fs, uv):
                if fuv is not None:
                    for lp, t in zip(f.loops, fuv):
                        lp[layer].uv = t
        if face_mats is not None:
            for f, k in zip(fs, face_mats):
                f.material_index = k
        o = self.finish(name, bm, mats if isinstance(mats, (list, tuple)) else [mats], outline, parent)
        o.location = location
        return o

    # ------------------------------------------------------------ architecture
    @staticmethod
    def arch_path(r, spring, n_arc=12):
        pts = [(r, 0.0), (r, spring)]
        for i in range(1, n_arc):
            a = math.pi * i / n_arc
            pts.append((r * math.cos(a), spring + r * math.sin(a)))
        pts += [(-r, spring), (-r, 0.0)]
        return pts

    def arch_ring(self, name, ri, ro, spring, y_front, y_back, mat=None, x=0.0, z=0.0, outline=True,
                  contact=True, parent=None):
        """Arched door/window frame in the XZ plane (wall at y_back, sticking out to y_front).
        contact=True also lays a dark ring on the wall: the hull cannot outline wall contact."""
        def ring(nm, r_in, r_out, yf, yb, mats, ol):
            bm = bmesh.new()
            outer, inner = self.arch_path(r_out, spring), self.arch_path(r_in, spring)
            of = [bm.verts.new((x + u, yf, z + v)) for u, v in outer]
            inf = [bm.verts.new((x + u, yf, z + v)) for u, v in inner]
            ob = [bm.verts.new((x + u, yb, z + v)) for u, v in outer]
            ib = [bm.verts.new((x + u, yb, z + v)) for u, v in inner]
            for i in range(len(outer) - 1):
                bm.faces.new((of[i], of[i + 1], inf[i + 1], inf[i]))
                bm.faces.new((ib[i], ib[i + 1], ob[i + 1], ob[i]))
                bm.faces.new((of[i + 1], of[i], ob[i], ob[i + 1]))
                bm.faces.new((inf[i], inf[i + 1], ib[i + 1], ib[i]))
            bm.faces.new((of[0], inf[0], ib[0], ob[0]))
            bm.faces.new((inf[-1], of[-1], ob[-1], ib[-1]))
            bm.normal_update()
            self.planar_uv(bm, (32, 64), long_axis=2)
            return self.finish(nm, bm, mats, ol, parent)
        o = ring(name, ri, ro, y_front, y_back + 0.2 * math.copysign(1, y_back - y_front),
                 [mat or self.wood], outline)
        if contact:
            d = math.copysign(0.05, y_back - y_front)
            ring(name + "_Contact", ri, ro + self.outline_w * 1.3, y_back - d, y_back + d,
                 [self.outline_mat], False)
        return o

    def contact_plate(self, name, poly_xz, y, grow=None, parent=None):
        """Dark sliver on a wall (plane y) behind a part, so wall contact shows an outline."""
        g = self.outline_w * 1.3 if grow is None else grow
        cx = sum(p[0] for p in poly_xz) / len(poly_xz)
        cz = sum(p[1] for p in poly_xz) / len(poly_xz)
        grown = []
        for u, v in poly_xz:
            d = Vector((u - cx, v - cz))
            k = (d.length + g) / max(d.length, 1e-6)
            grown.append((cx + d.x * k, cz + d.y * k))
        return self.prism(name, grown, y - 0.05, y + 0.05, self.outline_mat, outline=False, parent=parent)

    # ------------------------------------------------------------ roofs
    class GableRoof:
        """Two slopes meeting at a ridge. Ridge runs along `axis` ('y' or 'x').
        half_span: wall half-width across the ridge; wall_z: wall top; rise: ridge height above it.
        Local roof coords: s = distance down-slope from the ridge, t = along ridge, n = off slope."""

        def __init__(self, half_span, wall_z, rise, t0, t1, overhang=2.5, axis="y", center=(0, 0)):
            self.hs, self.wall_z, self.rise = half_span, wall_z, rise
            self.apex = wall_z + rise
            self.th = math.atan2(rise, half_span)
            self.ls = math.hypot(half_span, rise)
            self.L = self.ls + overhang
            self.t0, self.t1, self.axis, self.center = t0, t1, axis, center

        def point(self, side, s, t, n):
            c, sn = math.cos(self.th), math.sin(self.th)
            across = side * (s * c + n * sn)
            z = self.apex - s * sn + n * c
            if self.axis == "y":
                return Vector((self.center[0] + across, t, z))
            return Vector((t, self.center[1] + across, z))

        def normal(self, side):
            c, sn = math.cos(self.th), math.sin(self.th)
            return Vector((side * sn, 0, c)) if self.axis == "y" else Vector((0, side * sn, c))

        def gable_poly(self):
            """Wall profile (across, z) including the gable triangle, for Kit.prism."""
            h = self.hs
            return [(-h, 0), (h, 0), (h, self.wall_z), (0, self.apex), (-h, self.wall_z)]

    def roof_tiles(self, roof, side, name, tile_mat=None, board_mat=None, margin=3.0, seed=21,
                   tile_h=4.6, step=3.2, tile_w=4.6, col_step=4.2, s_min=-1.2, parent=None,
                   round_seg=2):
        """Board + overlapping scale tiles for one slope (side +1 / -1).
        round_seg: segments per rounded tile corner (game budget: 2 keeps ~22 tris per tile).
        Tile undersides are never visible (they lie on the board / the row below), so they are
        not generated."""
        bm = bmesh.new()
        uv = bm.loops.layers.uv.verify()
        tlo, thi = roof.t0 - margin, roof.t1 + margin

        def add(outline_st, n_lo, n_hi, uv_top, uv_side, mi, bottom):
            bot = [bm.verts.new(roof.point(side, s, t, n_lo(s))) for s, t in outline_st]
            top = [bm.verts.new(roof.point(side, s, t, n_hi(s))) for s, t in outline_st]
            ft = bm.faces.new(top)
            ft.material_index = mi
            for (s, t), lp in zip(outline_st, ft.loops):
                lp[uv].uv = uv_top(s, t)
            if bottom:
                fb = bm.faces.new(list(reversed(bot)))
                fb.material_index = mi
                for lp in fb.loops:
                    lp[uv].uv = uv_side
            k = len(outline_st)
            faces = [ft] + ([fb] if bottom else [])
            for i in range(k):
                j = (i + 1) % k
                f = bm.faces.new((bot[i], bot[j], top[j], top[i]))
                f.material_index = mi
                for lp in f.loops:
                    lp[uv].uv = uv_side
                faces.append(f)
            # open shells: orient explicitly (the cap must face off the slope)
            ft.normal_update()
            if ft.normal.dot(roof.normal(side)) < 0:
                bmesh.ops.reverse_faces(bm, faces=faces, flip_multires=False)
        add([(-0.6, tlo), (roof.L, tlo), (roof.L, thi), (-0.6, thi)], lambda s: 0.0, lambda s: 1.0,
            lambda s, t: (0.5, 0.02), (0.5, 0.02), 1 if board_mat else 0, True)
        rnd = random.Random(seed + side)
        row, s1 = 0, roof.L + 0.2
        while s1 - tile_h > s_min:
            s0 = s1 - tile_h
            t = tlo - (col_step / 2 if row % 2 else 0)
            while t < thi:
                y0 = max(t, tlo) + rnd.uniform(-0.15, 0.15)
                y1 = min(t + tile_w, thi) + rnd.uniform(-0.15, 0.15)
                if y1 - y0 > 1.2:
                    ds = rnd.uniform(-0.3, 0.3)
                    a0, a1 = s0 + ds, s1 + ds
                    r = min((y1 - y0) / 2, 1.8)
                    pts = [(a0, y0), (a0, y1), (a1 - r, y1)]
                    for q in range(1, round_seg):
                        ang = math.pi / 2 * q / round_seg
                        pts.append((a1 - r + r * math.sin(ang), y1 - r + r * math.cos(ang)))
                    pts += [(a1, y1 - r), (a1, y0 + r)]
                    for q in range(1, round_seg):
                        ang = math.pi / 2 * q / round_seg
                        pts.append((a1 - r + r * math.cos(ang), y0 + r - r * math.sin(ang)))
                    pts.append((a1 - r, y0))
                    lift = 0.9 + rnd.uniform(-0.2, 0.2)
                    base = 1.0 + 0.04 * row

                    def n_lo(s, a0=a0, a1=a1, lift=lift, base=base):
                        return base + lift * (s - a0) / (a1 - a0)

                    add(pts, n_lo, lambda s, f=n_lo: f(s) + 0.7,
                        lambda s, tt, a0=a0, a1=a1, y0=y0, y1=y1:
                        ((tt - y0) / (y1 - y0), 1.0 - (s - a0) / (a1 - a0)), (0.5, 0.03), 0, False)
                t += col_step
            s1 -= step
            row += 1
        mats = [tile_mat or self.tile] + ([board_mat] if board_mat else [])
        return self.finish(name, bm, mats, True, parent, recalc=False)

    # ------------------------------------------------------------ output
    def finalize(self, script_file, base_name, views=("q34",), tilt=58.0, size=None):
        """Light, frame, render <base>_<Color>[_view].png previews and save <base>_<Color>.blend
        next to the build script (models without a team colour drop the colour suffix).
        tilt: camera pitch, 0 = straight down, 90 = horizontal. views: front, q15, q34, side, back."""
        scene = bpy.context.scene
        scene.view_settings.view_transform = "Standard"
        scene.view_settings.look = "None"
        scene.render.film_transparent = True
        try:
            scene.render.engine = "BLENDER_EEVEE"
        except TypeError:
            scene.render.engine = "BLENDER_EEVEE_NEXT"
        if hasattr(scene, "eevee"):
            scene.eevee.taa_render_samples = 16
        world = scene.world or bpy.data.worlds.new("World")
        scene.world = world
        if world.node_tree is not None:
            bg = world.node_tree.nodes.get("Background")
            if bg is not None:
                bg.inputs["Color"].default_value = (0.55, 0.6, 0.7, 1.0)
                bg.inputs["Strength"].default_value = 0.9

        sun_data = bpy.data.lights.new("Sun", "SUN")
        sun_data.energy = 3.5
        sun_data.angle = math.radians(8)
        sun = bpy.data.objects.new("Sun", sun_data)
        self.coll.objects.link(sun)
        sun.rotation_euler = (math.radians(40), 0, math.radians(-20))

        cam_data = bpy.data.cameras.new("Camera")
        cam_data.type = "ORTHO"
        cam_data.clip_end = 1000
        cam = bpy.data.objects.new("Camera", cam_data)
        self.coll.objects.link(cam)
        scene.camera = cam
        for o in scene.objects:            # FX preview cards face the render camera
            if o.get("tsw_preview"):
                con = o.constraints.new("TRACK_TO")
                con.target = cam
                con.track_axis = "TRACK_Z"
                con.up_axis = "UP_Y"

        out_dir = os.path.dirname(os.path.abspath(script_file))
        stem = base_name if self.family is None else f"{base_name}_{self.color}"
        # q34 matches the pack's diagonal sprites (House2): camera at the front-right, so the
        # -Y front face lands lower-left and the +X side lower-right. q15 is the gentler turn
        # of the Extra building sprites (front facade with a sliver of the right side).
        yaw = {"front": 0.0, "q15": 15.0, "q34": 35.0, "side": 90.0, "back": 180.0}
        rendered = []
        size = size or (self.args.size if self.args else 640)
        slot = None
        for k, view in enumerate(views):
            self._fit_camera(cam, tilt, yaw[view], size)
            if self.args is not None and self.args.no_render:
                break
            slot = slot or render_slot()
            scene.render.filepath = os.path.join(out_dir, f"{stem}.png" if k == 0 else f"{stem}_{view}.png")
            bpy.ops.render.render(write_still=True)
            rendered.append(scene.render.filepath)
        if slot is not None:
            slot.close()                                    # releases the GPU slot
        self._fit_camera(cam, tilt, yaw[views[0]], size)   # saved file opens on the main view
        set_viewport_shading()
        blend = os.path.join(out_dir, f"{stem}.blend")
        bpy.ops.wm.save_as_mainfile(filepath=blend, compress=True)
        backup = blend + "1"
        if os.path.exists(backup):
            os.remove(backup)
        glb = os.path.join(out_dir, f"{stem}.glb")
        stats = self.export_game(glb)
        print("TSW_OUTPUT", json.dumps({"blend": blend, "glb": glb, "renders": rendered, **stats}))
        return blend, rendered

    # ------------------------------------------------------------ game export
    def export_game(self, path):
        """Write the game asset: per part one merged mesh in metres (body + `part_<name>` nodes),
        modifiers applied (outline hull baked), flat colours folded into a palette texture,
        FX sockets as empties with glTF extras. Preview-only objects are skipped.
        Called after the .blend is saved; the temporary data is never saved."""
        scene = bpy.context.scene
        dg = bpy.context.evaluated_depsgraph_get()

        def part_of(o):
            p = o.parent
            while p is not None:
                if "tsw_part" in p:
                    return p
                p = p.parent
            return None

        def to_srgb8(c):
            def f(v):
                v = max(0.0, min(1.0, v))
                return v * 12.92 if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055
            return tuple(int(round(f(c[i]) * 255)) for i in range(3))

        def classify(m):
            """-> ('img', image, glow) or ('flat', rgb8, glow)."""
            if m is None or m.node_tree is None:
                return ("flat", to_srgb8(m.diffuse_color if m else (0.8, 0.8, 0.8)), False)
            nodes = m.node_tree.nodes
            glow = False
            for n in nodes:
                if n.type == "BSDF_PRINCIPLED" and n.inputs["Emission Strength"].default_value > 0:
                    glow = n.inputs["Emission Color"].is_linked or \
                        max(n.inputs["Emission Color"].default_value[:3]) > 0
            for n in nodes:
                if n.type == "TEX_IMAGE" and n.image is not None and n.outputs["Color"].is_linked:
                    return ("img", n.image, glow)
            for n in nodes:
                if n.type == "BSDF_PRINCIPLED" and not n.inputs["Base Color"].is_linked:
                    return ("flat", to_srgb8(n.inputs["Base Color"].default_value), glow)
            for n in nodes:
                if n.type == "EMISSION" and not n.inputs["Color"].is_linked:
                    return ("flat", to_srgb8(n.inputs["Color"].default_value), False)
            return ("flat", to_srgb8(m.diffuse_color), glow)

        groups = {}
        for o in scene.objects:
            if o.type == "MESH" and not o.get("tsw_preview"):
                groups.setdefault(part_of(o), []).append(o)

        palette, images = {}, {}           # rgb8 -> texel ; (image name, glow) -> slot
        built = []
        for part, objs in groups.items():
            bm = bmesh.new()
            uv = bm.loops.layers.uv.verify()
            pal = bm.faces.layers.int.new("tsw_pal")
            pivot = part.matrix_world.translation.copy() if part else Vector()
            for o in objs:
                ev = o.evaluated_get(dg)
                me = ev.to_mesh()
                src = [classify(m) for m in me.materials] or [("flat", (204, 204, 204), False)]
                me.transform(Matrix.Translation(-pivot) @ o.matrix_world)
                if o.matrix_world.determinant() < 0:
                    me.flip_normals()
                n0 = len(bm.faces)
                bm.from_mesh(me)
                ev.to_mesh_clear()
                bm.faces.ensure_lookup_table()
                uv = bm.loops.layers.uv.verify()
                pal = bm.faces.layers.int.get("tsw_pal")
                for f in bm.faces[n0:]:
                    kind, val, glow = src[min(f.material_index, len(src) - 1)]
                    if kind == "img":
                        f.material_index = 2 + images.setdefault((val.name, glow), len(images))
                        f[pal] = -1
                    else:
                        f.material_index = 1 if glow else 0
                        f[pal] = palette.setdefault(val, len(palette))
            built.append((part, pivot, bm))

        width = max(1, len(palette))
        pal_px = np.zeros((1, width, 4), np.uint8)
        for rgb, i in palette.items():
            pal_px[0, i] = (*rgb, 255)
        pal_img = self.image("Palette", pal_px)

        def game_mat(name, img, glow):
            m = _new_material(name)
            nt = m.node_tree
            out = nt.nodes.new("ShaderNodeOutputMaterial")
            bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
            tex = nt.nodes.new("ShaderNodeTexImage")
            tex.image = img
            tex.interpolation = "Closest"
            nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
            bsdf.inputs["Roughness"].default_value = 1.0
            bsdf.inputs["Metallic"].default_value = 0.0
            if glow:
                nt.links.new(tex.outputs["Color"], bsdf.inputs["Emission Color"])
                bsdf.inputs["Emission Strength"].default_value = 1.0
            nt.links.new(bsdf.outputs[0], out.inputs[0])
            m.use_backface_culling = True          # the outline hull relies on it
            return m

        mats = [game_mat("Palette", pal_img, False), game_mat("PaletteGlow", pal_img, True)]
        for (name, glow), _ in sorted(images.items(), key=lambda kv: kv[1]):
            mats.append(game_mat(f"T_{name}{'_glow' if glow else ''}", bpy.data.images[name], glow))

        export_objs, tris, draws = [], 0, 0
        for part, pivot, bm in built:
            uv = bm.loops.layers.uv.verify()
            pal = bm.faces.layers.int.get("tsw_pal")
            for f in bm.faces:
                if f[pal] >= 0:
                    c = ((f[pal] + 0.5) / width, 0.5)
                    for lp in f.loops:
                        lp[uv].uv = c
            bm.faces.layers.int.remove(pal)
            tris += sum(len(f.verts) - 2 for f in bm.faces)
            draws += len({f.material_index for f in bm.faces})
            name = f"part_{part['tsw_part']}" if part else "body"
            me = bpy.data.meshes.new(name)
            bm.to_mesh(me)
            bm.free()
            for m in mats:
                me.materials.append(m)
            ob = bpy.data.objects.new(name, me)
            scene.collection.objects.link(ob)
            ob.location = pivot
            export_objs.append(ob)

        for o in list(scene.objects):
            if "tsw_fx" in o:
                clean = o.name
                o.name = clean + "_src"
                e = bpy.data.objects.new(clean, None)
                scene.collection.objects.link(e)
                e.location = o.matrix_world.translation
                for k in ("tsw_fx", "sprite", "frames", "fps", "height_m", "note"):
                    e[k] = o[k]
                export_objs.append(e)

        for o in scene.objects:
            o.select_set(False)
        for o in export_objs:
            o.select_set(True)
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True,
                                  export_apply=False, export_yup=True, export_extras=True,
                                  export_cameras=False, export_lights=False,
                                  export_animations=False, export_image_format="AUTO")
        return {"tris": tris, "draws": draws, "palette": width, "textures": len(images)}

    def _fit_camera(self, cam, tilt, yaw, size):
        dg = bpy.context.evaluated_depsgraph_get()
        rot = Euler((math.radians(tilt), 0, math.radians(yaw)))
        rinv = rot.to_matrix().inverted()
        pts = []
        for o in bpy.context.scene.objects:
            if o.type != "MESH":
                continue
            ev = o.evaluated_get(dg)
            mw = ev.matrix_world
            pts += [rinv @ (mw @ Vector(c)) for c in ev.bound_box]
        xs, ys, zs = [p.x for p in pts], [p.y for p in pts], [p.z for p in pts]
        cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
        dx, dy = max(xs) - min(xs), max(ys) - min(ys)
        cam.data.ortho_scale = max(dx, dy) * 1.08
        center = rot.to_matrix() @ Vector((cx, cy, max(zs) + 20))
        cam.rotation_euler = rot
        cam.location = center
        r = bpy.context.scene.render
        if dx >= dy:
            r.resolution_x, r.resolution_y = size, max(16, int(size * dy / dx * 1.0 + 0.5))
        else:
            r.resolution_x, r.resolution_y = max(16, int(size * dx / dy + 0.5)), size
