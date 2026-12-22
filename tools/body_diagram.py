"""The body diagram on the HUD and health screen: a front view of a character model split into the
game's seven body parts by the bones each bit of skin follows.

    DISPLAY=:99 blender -b --python tools/body_diagram.py -- assets/characters/scav_hoodie.glb OUT_DIR

Writes `body_<part>.png` for each part: soft clay shading in RGB (the game tints it), the part's
shape in alpha, with a thin gap where parts meet. All share one canvas, so they stack.
"""
import bpy, sys, math, os
import numpy as np
from mathutils import Vector, Quaternion

SRC, OUT = sys.argv[sys.argv.index("--") + 1:][:2]
W, H = 480, 960
PARTS = ["head", "chest", "belly", "leftarm", "rightarm", "leftleg", "rightleg"]

def part_of(bone):
    b = bone.lower()
    if any(k in b for k in ("head", "neck", "jaw", "eye", "brow", "lip", "tongue", "cheek", "nose", "mouth", "lid", "hair")):
        return 0
    left, right = (" l " in b or "_l_" in b), (" r " in b or "_r_" in b)
    if any(k in b for k in ("clavicle",)):
        return 1
    if any(k in b for k in ("arm", "hand", "finger")):
        return 3 if left else 4
    if any(k in b for k in ("thigh", "calf", "foot", "toe")):
        return 5 if left else 6
    if "spine2" in b or "spine3" in b or "chest" in b:
        return 1
    if "spine1" in b:
        return 1
    return 2

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
s = bpy.context.scene
arm = next(o for o in s.objects if o.type == "ARMATURE")
arm.animation_data_clear()
for b in arm.pose.bones:
    b.rotation_mode = "QUATERNION"
    b.rotation_quaternion = (1, 0, 0, 0)
    b.location = (0, 0, 0)
bpy.context.view_layer.update()

def swing(name, axis_world, deg):
    """Turn a bone about a world axis through its head."""
    b = arm.pose.bones[name]
    m = arm.matrix_world
    head = m @ b.head
    from mathutils import Matrix
    r = Matrix.Translation(head) @ Matrix.Rotation(math.radians(deg), 4, axis_world) @ Matrix.Translation(-head)
    b.matrix = m.inverted() @ r @ m @ b.matrix
    bpy.context.view_layer.update()

meshes = [o for o in s.objects if o.type == "MESH" and o.find_armature()]
print("bones", [b.name for b in arm.pose.bones][:80])
for side in ("L", "R"):
    n = f"Bip01 {side} UpperArm"
    b = arm.pose.bones[n]
    d = (arm.matrix_world.to_3x3() @ (arm.pose.bones[f"Bip01 {side} Hand"].head - b.head)).normalized()
    ang = math.degrees(math.atan2(abs(d.x), -d.z))
    print(side, "arm", d, ang)
    want = 20
    sgn = 1 if d.x > 0 else -1
    swing(n, "Y", sgn * (ang - want))

dg = bpy.context.evaluated_depsgraph_get()
lo, hi = Vector((1e9,) * 3), Vector((-1e9,) * 3)
for o in meshes:
    e = o.evaluated_get(dg)
    for v in e.data.vertices:
        p = o.matrix_world @ v.co
        lo = Vector(map(min, lo, p)); hi = Vector(map(max, hi, p))
print("box", lo, hi)

clay = bpy.data.materials.new("clay"); clay.use_nodes = True
b = clay.node_tree.nodes["Principled BSDF"]
b.inputs["Base Color"].default_value = (0.75, 0.75, 0.75, 1); b.inputs["Roughness"].default_value = 0.85
flat = []
for i in range(7):
    m = bpy.data.materials.new(f"p{i}"); m.use_nodes = True
    nt = m.node_tree; nt.nodes.clear()
    em = nt.nodes.new("ShaderNodeEmission"); out = nt.nodes.new("ShaderNodeOutputMaterial")
    nt.links.new(em.outputs[0], out.inputs[0])
    em.inputs[0].default_value = ((i + 1) / 8, 0, 0, 1)
    flat.append(m)

s.render.engine = "BLENDER_EEVEE"
s.eevee.taa_render_samples = 1
s.eevee.use_gtao = True
s.eevee.gtao_distance = 0.15
s.render.film_transparent = True
s.render.resolution_x, s.render.resolution_y = W, H
s.view_settings.view_transform = "Raw"
s.render.image_settings.file_format = "PNG"; s.render.image_settings.color_mode = "RGBA"
cam = bpy.data.objects.new("c", bpy.data.cameras.new("c")); s.collection.objects.link(cam); s.camera = cam
cam.data.type = "ORTHO"
c = (lo + hi) / 2
cam.data.ortho_scale = (hi.z - lo.z) * 1.03
# Rocketbox faces +Z in glTF: -Y in Blender.
cam.location = (c.x, c.y - 5, c.z); cam.rotation_euler = (math.pi / 2, 0, 0)

def assign(ids):
    for o in meshes:
        me = o.data
        me.materials.clear()
        if ids is None:
            me.materials.append(clay)
            for p in me.polygons: p.material_index = 0; p.use_smooth = True
            continue
        for m in flat: me.materials.append(m)
        names = [g.name for g in o.vertex_groups]
        vp = []
        for v in me.vertices:
            w = [0.0] * 7
            for g in v.groups: w[part_of(names[g.group])] += g.weight
            vp.append(int(np.argmax(w)))
        for p in me.polygons:
            t = [vp[i] for i in p.vertices]
            p.material_index = max(set(t), key=t.count)

def shoot(path):
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(path)
    a = np.array(img.pixels[:], dtype=np.float32).reshape(H, W, 4)[::-1]
    return a

# Which part each pixel is: no anti-aliasing, at 3x, smoothed below.
s.render.resolution_x, s.render.resolution_y = W * 3, H * 3
s.render.filter_size = 0.0
assign(True)
s.render.filepath = "/tmp/body_ids.png"; s.render.image_settings.color_depth = "8"
bpy.ops.render.render(write_still=True)
# Clay.
s.render.resolution_x, s.render.resolution_y = W, H
s.render.filter_size = 1.5; s.eevee.taa_render_samples = 32
assign(None)
w = bpy.data.worlds.new("w"); s.world = w; w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.5, 0.5, 1); w.node_tree.nodes["Background"].inputs[1].default_value = 0.7
sun = bpy.data.objects.new("s", bpy.data.lights.new("s", "SUN")); sun.data.energy = 2.2; sun.rotation_euler = (math.radians(50), 0, math.radians(-25)); s.collection.objects.link(sun)
s.render.filepath = "/tmp/body_clay.png"
bpy.ops.render.render(write_still=True)
