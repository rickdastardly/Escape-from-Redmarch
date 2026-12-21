"""Render the character picture for the inventory's character view (Blender, Eevee).

    DISPLAY=:99 blender -b --python tools/render_portrait.py -- assets/characters/soldier_01.glb assets/icons/character.png

The player's own model is the Rocketbox soldier (the same camo as the first-person arms),
standing in its idle pose, lit like the item pictures, on a transparent background.
"""
import bpy, sys, math
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT = argv[0], argv[1]
W, H = 280, 680

bpy.ops.wm.read_factory_settings(use_empty=True)
s = bpy.context.scene
s.render.engine = "BLENDER_EEVEE"
s.eevee.taa_render_samples = 64
s.eevee.use_gtao = True
s.eevee.gtao_distance = 0.3
s.eevee.use_soft_shadows = True
s.render.film_transparent = True
s.render.resolution_x, s.render.resolution_y = W, H
s.render.image_settings.file_format = "PNG"
s.render.image_settings.color_mode = "RGBA"
s.view_settings.view_transform = "Standard"
world = bpy.data.worlds.new("w")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.4, 0.42, 0.45, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
s.world = world

bpy.ops.import_scene.gltf(filepath=SRC)
arm = next(o for o in s.objects if o.type == "ARMATURE")
act = next((a for a in bpy.data.actions if "idle_neutral" in a.name), None) or next(iter(bpy.data.actions))
# The importer adds a bone-shape sphere; only the skinned body is drawn.
body = [o for o in s.objects if o.type == "MESH" and o.parent == arm]
for o in s.objects:
    if o.type == "MESH" and o not in body:
        o.hide_render = True
arm.animation_data_create()
arm.animation_data.action = act
s.frame_set(int(act.frame_range[0]) + 10)

# Fit the camera to the posed body.
dg = bpy.context.evaluated_depsgraph_get()
lo, hi = Vector((1e9, 1e9, 1e9)), Vector((-1e9, -1e9, -1e9))
for o in body:
    ev = o.evaluated_get(dg)
    me = ev.to_mesh()
    for v in me.vertices:
        p = ev.matrix_world @ v.co
        lo = Vector(map(min, lo, p))
        hi = Vector(map(max, hi, p))
    ev.to_mesh_clear()
centre = (lo + hi) * 0.5
height = hi.z - lo.z

cam_data = bpy.data.cameras.new("cam")
cam_data.type = "ORTHO"
cam_data.ortho_scale = height * 1.06
cam = bpy.data.objects.new("cam", cam_data)
s.collection.objects.link(cam)
yaw = math.radians(-18)
d = Vector((math.sin(yaw), -math.cos(yaw), 0.0))
cam.location = centre + d * 6.0
cam.rotation_euler = (math.radians(90), 0, yaw)
s.camera = cam

def light(name, energy, direction, size, color):
    ld = bpy.data.lights.new(name, "SUN")
    ld.energy = energy
    ld.angle = math.radians(size)
    ld.color = color
    lo_ = bpy.data.objects.new(name, ld)
    s.collection.objects.link(lo_)
    lo_.rotation_euler = Vector(direction).normalized().to_track_quat("-Z", "Y").to_euler()

light("key", 3.0, (-0.6, 0.9, -0.7), 8, (1.0, 0.97, 0.92))
light("rim", 2.2, (0.8, -0.9, -0.3), 10, (0.85, 0.9, 1.0))
light("fill", 0.7, (0.9, 0.6, -0.2), 20, (1, 1, 1))

s.render.filepath = OUT
bpy.ops.render.render(write_still=True)
print("rendered", OUT, "height", round(height, 3))
