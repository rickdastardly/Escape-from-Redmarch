"""Build assets/guns/ak_kit.glb: a modular AKM from suspensy's AKMN and AKMN ZENITCO (CC-BY-4.0).

blender -b -P tools/build_ak_kit.py -- <akmn/scene.gltf> <akmn_zenitco/scene.gltf> <out.glb>

Both source models share the same receiver, barrel and dust cover in the same place, so every
attachment from either lines up on one base. Each output node is one swappable part, named
"<slot>/<option>" (base/akm is the fixed receiver group). The kit's frame: origin at the rear
sight notch, sight line along -Z, Y up, metres.
"""
import bpy, sys, math
from mathutils import Matrix, Vector

argv = sys.argv[sys.argv.index("--") + 1:]
AKMN, ZEN, OUT = argv

bpy.ops.wm.read_factory_settings(use_empty=True)

def load(path, tag):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        o["src"] = tag
    return new

def flatten(objs):
    bpy.context.view_layer.update()
    for o in objs:
        if o.type == 'MESH':
            mw = o.matrix_world.copy(); o.parent = None; o.matrix_world = mw
    for o in objs:
        if o.type != 'MESH':
            bpy.data.objects.remove(o)

a = load(AKMN, "akmn"); flatten(a)
z = load(ZEN, "zen"); flatten(z)

def slot_of(o):
    n, src = o.name, o["src"]
    if src == "akmn":
        if n.startswith("comp"): return "muzzle/slant"
        if n.startswith("akmDc"): return "dustcover/akm"
        if n.startswith("wHg"): return "handguard/wood"
        if n.startswith("bGrip"): return "grip/bakelite"
        if n.startswith("wStock"): return "stock/wood"
        if n.startswith("akmMag"): return "mag/steel"
        return "base/akm"
    if n.startswith(("lider", "npn2", "rp5")): return "handguard/lider"
    if n.startswith("rl1"): return "foregrip/rk1"
    if n.startswith("b13"): return "mount/b13"
    if n.startswith("gripB"): return "grip/rk3"
    if n.startswith("pt1"): return "stock/pt1"
    if n.startswith("uspalm"): return "mag/uspalm"
    return None  # shared receiver parts: already in base/akm

groups = {}
for o in [o for o in bpy.data.objects if o.type == 'MESH']:
    s = slot_of(o)
    if s is None:
        bpy.data.objects.remove(o)
    else:
        groups.setdefault(s, []).append(o)

# Kit frame: rear sight notch at the origin, sight line (notch -> front post tip) along -Z.
notch = Vector((0.0, 0.144, 0.117))
post = Vector((0.0, -0.31, 0.136))
d = post - notch
alpha = math.atan2(d.z, -d.y)   # tip the muzzle down so the sight line is level
K = Matrix.Rotation(math.pi, 4, 'Z') @ Matrix.Rotation(alpha, 4, 'X') @ Matrix.Translation(-notch)

def gl(v):
    """Kit point in glTF/game coordinates."""
    p = K @ Vector(v)
    return (round(p.x, 4), round(p.z, 4), round(-p.y, 4))

for s, objs in groups.items():
    bpy.ops.object.select_all(action='DESELECT')
    for o in objs: o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.matrix_world = K @ o.matrix_world
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    o.name = s; o.data.name = s
    print("PART", s, len(o.data.polygons), "tris")

# Key points for the game code (kit frame, glTF axes).
print("POINT muzzle", gl((0, -0.351, 0.0855)))
print("POINT grip_top", gl((0, 0.236, 0.040)), "grip_bottom", gl((0, 0.298, -0.050)))
print("POINT handguard_bottom", gl((0, -0.03, 0.052)))
print("POINT butt", gl((0, 0.538, 0.04)))
print("POINT mag_well", gl((0, 0.09, 0.06)))
bpy.ops.object.select_all(action='SELECT')
bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', export_image_format='JPEG', export_jpeg_quality=90, export_apply=True)
