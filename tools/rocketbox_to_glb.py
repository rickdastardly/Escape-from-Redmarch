# Blender script: converts a Microsoft Rocketbox character FBX plus animation FBXs into one glb.
# Usage: blender -b -P tools/rocketbox_to_glb.py -- <character.fbx> <out.glb> <anim1.fbx> [anim2.fbx ...]
import bpy, sys, os, glob
argv = sys.argv[sys.argv.index("--") + 1:]
char, out, anims = argv[0], argv[1], argv[2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=char)
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
arm.animation_data_create()
scene = bpy.context.scene
roots = [b.name for b in arm.data.bones if b.parent is None]
print("ROOTS", roots)
ROOT = next(n for n in roots if 'Footsteps' not in n) if any('Footsteps' not in n for n in roots) else roots[0]
for a in anims:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=a)
    new = [o for o in bpy.data.objects if o not in before]
    src = next(o for o in new if o.type == 'ARMATURE')
    act = src.animation_data.action
    name = os.path.basename(a).split('.')[0]
    f0, f1 = int(act.frame_range[0]), int(act.frame_range[1])
    # Retarget by copying each bone's world rotation; the root only copies its height, which
    # strips the forward root motion so walk and run play in place.
    for pb in arm.pose.bones:
        if pb.name not in src.pose.bones: continue
        c = pb.constraints.new('COPY_ROTATION'); c.target = src; c.subtarget = pb.name
        if pb.name == ROOT:
            l = pb.constraints.new('COPY_LOCATION'); l.target = src; l.subtarget = pb.name; l.use_x = False; l.use_y = False
    bpy.context.view_layer.objects.active = arm
    for o in bpy.context.selected_objects: o.select_set(False)
    arm.select_set(True)
    bpy.ops.object.mode_set(mode='POSE')
    bpy.ops.pose.select_all(action='SELECT')
    arm.animation_data.action = None
    bpy.ops.nla.bake(frame_start=f0, frame_end=f1, only_selected=True, visual_keying=True, clear_constraints=True, use_current_action=False, bake_types={'POSE'})
    bpy.ops.object.mode_set(mode='OBJECT')
    baked = arm.animation_data.action
    baked.name = name
    tr = arm.animation_data.nla_tracks.new(); tr.name = name
    tr.strips.new(name, f0, baked)
    arm.animation_data.action = None
    for pb in arm.pose.bones:
        pb.location = (0, 0, 0); pb.rotation_quaternion = (1, 0, 0, 0); pb.rotation_euler = (0, 0, 0)
    print("ANIM", name, f0, f1)
    for o in new: bpy.data.objects.remove(o, do_unlink=True)
for act in list(bpy.data.actions):
    if act.name not in [t.name for t in arm.animation_data.nla_tracks]:
        bpy.data.actions.remove(act)
texdir = os.path.join(os.path.dirname(os.path.dirname(char)), 'Textures')
for mat in bpy.data.materials:
    col = sorted(glob.glob(os.path.join(texdir, mat.name + '_color*.tga')))
    nor = glob.glob(os.path.join(texdir, mat.name + '_normal.tga'))
    mat.use_nodes = True
    nt = mat.node_tree
    for n in list(nt.nodes): nt.nodes.remove(n)
    mout = nt.nodes.new('ShaderNodeOutputMaterial')
    bsdf = nt.nodes.new('ShaderNodeBsdfPrincipled')
    nt.links.new(bsdf.outputs['BSDF'], mout.inputs['Surface'])
    bsdf.inputs['Roughness'].default_value = 0.8
    if col:
        t = nt.nodes.new('ShaderNodeTexImage'); t.image = bpy.data.images.load(col[0])
        nt.links.new(t.outputs['Color'], bsdf.inputs['Base Color'])
        if 'opacity' in mat.name:
            # Hair and lashes are cut out of strips.
            nt.links.new(t.outputs['Alpha'], bsdf.inputs['Alpha'])
            mat.blend_method, mat.alpha_threshold = 'CLIP', 0.4
    if nor:
        t = nt.nodes.new('ShaderNodeTexImage'); t.image = bpy.data.images.load(nor[0]); t.image.colorspace_settings.name = 'Non-Color'
        nm = nt.nodes.new('ShaderNodeNormalMap')
        nt.links.new(t.outputs['Color'], nm.inputs['Color']); nt.links.new(nm.outputs['Normal'], bsdf.inputs['Normal'])
# Body and head keep 2k maps (set MAX_TEX to change); gear and props drop to 1k.
lim = int(os.environ.get('MAX_TEX', '2048'))
for img in bpy.data.images:
    cap = lim if ('_body_' in img.name or '_head_' in img.name) else min(lim, 1024)
    if img.size[0] > cap:
        img.scale(cap, cap * img.size[1] // img.size[0])
# Check: idle hand should hang near the hip, not out to the side.
for t in arm.animation_data.nla_tracks:
    arm.animation_data.action = t.strips[0].action
    scene.frame_set(int(t.strips[0].frame_start) + 5)
    h = arm.matrix_world @ arm.pose.bones['Bip01 R Hand'].head; s = arm.matrix_world @ arm.pose.bones['Bip01 R UpperArm'].head
    r = arm.matrix_world @ arm.pose.bones[ROOT].head
    print("POSE", t.name, "hand", [round(x,2) for x in h], "shoulder", [round(x,2) for x in s], "root", [round(x,2) for x in r])
arm.animation_data.action = None
bpy.ops.export_scene.gltf(filepath=out, export_format='GLB', export_animations=True, export_nla_strips=True,
    export_image_format='JPEG', export_jpeg_quality=88, export_skins=True, export_morph=False)
print("WROTE", out, os.path.getsize(out))
