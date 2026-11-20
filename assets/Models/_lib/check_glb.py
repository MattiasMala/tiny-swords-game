"""Render a game .glb the way the game sees it (backface culling on, no Blender-only data).

blender -b --factory-startup --python assets/Models/_lib/check_glb.py -- <model.glb> <out.png> [yaw] [tilt]
"""
import math
import sys

import bpy
from mathutils import Euler, Vector

args = sys.argv[sys.argv.index("--") + 1:]
src, out = args[0], args[1]
yaw = float(args[2]) if len(args) > 2 else 35.0
tilt = float(args[3]) if len(args) > 3 else 58.0

for o in list(bpy.data.objects):
    bpy.data.objects.remove(o, do_unlink=True)
bpy.ops.import_scene.gltf(filepath=src)
scene = bpy.context.scene
scene.view_settings.view_transform = "Standard"
world = scene.world or bpy.data.worlds.new("World")
scene.world = world
if world.node_tree is not None and world.node_tree.nodes.get("Background"):
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.55, 0.6, 0.7, 1.0)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.9
scene.render.film_transparent = True
sun = bpy.data.objects.new("Sun", bpy.data.lights.new("Sun", "SUN"))
sun.data.energy = 3.5
sun.rotation_euler = (math.radians(40), 0, math.radians(-20))
scene.collection.objects.link(sun)
cam = bpy.data.objects.new("Cam", bpy.data.cameras.new("Cam"))
cam.data.type = "ORTHO"
scene.collection.objects.link(cam)
scene.camera = cam
rot = Euler((math.radians(tilt), 0, math.radians(yaw)))
rinv = rot.to_matrix().inverted()
pts = [rinv @ (o.matrix_world @ Vector(c)) for o in scene.objects if o.type == "MESH" for c in o.bound_box]
xs, ys, zs = [p.x for p in pts], [p.y for p in pts], [p.z for p in pts]
cam.data.ortho_scale = max(max(xs) - min(xs), max(ys) - min(ys)) * 1.08
cam.rotation_euler = rot
cam.location = rot.to_matrix() @ Vector(((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, max(zs) + 5))
scene.render.resolution_x = scene.render.resolution_y = 512
scene.render.filepath = out
bpy.ops.render.render(write_still=True)
fx = [o.name for o in scene.objects if "tsw_fx" in o]
parts = [o.name for o in scene.objects if o.type == "MESH"]
tris = sum(len(p.vertices) - 2 for o in scene.objects if o.type == "MESH" for p in o.data.polygons)
print("GLB_CHECK", {"meshes": parts, "fx": fx, "tris": tris})
