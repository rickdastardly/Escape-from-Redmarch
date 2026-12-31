"""The rest of what your hands can hold: food and drink out of src/goods.rs, field glasses and a
tripwire mine. The shapes are the ones in the inventory pictures (goods_icons.py), each baked down to
one small set of textures.

    xvfb-run -a blender -b --python tools/build_snacks.py -- - <out snacks.glb> [names...]
    python3 tools/mend_tangents.py <out snacks.glb>

With `finds` for the lone `-` it's everything else out of cupboards and garages instead (into
finds.glb), each called what its picture's called and standing on the origin, as it'd be put down;
and to eat out of them, food as above. With `makings`, what a hideout's built with (makings.glb).

One node per thing, in the game's space: metres, +Y up along the thing, its middle at the origin.
"""
import bpy, math, os, sys
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = open(os.path.join(HERE, "goods_icons.py")).read()
args = sys.argv[sys.argv.index("--") + 1:]
TO, ONLY_THESE = args[1], args[2:]
G = {"__name__": "goods", "__file__": os.path.join(HERE, "goods_icons.py")}
exec(compile(SRC[:SRC.index("\nos.makedirs(OUT")], "goods_icons.py", "exec"), G)
SIZE = 512

def one_of(make, keep):
    """Only the first few pieces of a heap."""
    def f():
        make()
        for o in [o for o in bpy.context.scene.objects if o.type in ("MESH", "CURVE")][keep:]:
            bpy.data.objects.remove(o)
    return f

def open_tin(label, colour, name, r=0.30, h=0.66, sub=None, inside=None):
    """A tin with its lid off, so you can see in."""
    make = G["tin"](label, colour, name, r, h, sub, (0.45, 0.45, 0.44))
    def f():
        make()
        syrup = G["mat"]("syrup", inside or tuple(0.25 + 0.6 * c for c in colour), 0, 0.15)
        bpy.ops.mesh.primitive_cylinder_add(radius=r * 0.94, depth=0.006, vertices=40, location=(0, 0, h - 0.018))
        bpy.context.object.data.materials.append(syrup)
    return f

def dark(make):
    """In worn, blackened steel instead of bright."""
    def f():
        was = G["STEEL"]; G["STEEL"] = lambda: G["m"]("dull", (0.15, 0.15, 0.155), 0, 0.5, 0.45, 14)
        make(); G["STEEL"] = was
    return f

def eyepieces(make):
    """Glass in the ends you look through, not only the ends you point."""
    def f():
        make()
        for s in (-1, 1):
            for r, y, c in ((0.150, 0.655, (0.02, 0.02, 0.02)), (0.105, 0.660, (0.05, 0.035, 0.08))):
                bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=0.01, vertices=32, location=(s * 0.36, y, 0.31), rotation=(math.pi / 2, 0, 0))
                bpy.context.object.data.materials.append(G["mat"]("eye", c, 0, 0.2))
    return f

# name: (how it's made, turn in degrees about each Blender axis, longest side in metres, roughness,
# metal, and how far up from the hand its middle is)
THINGS = {
    "Chocolate": (G["chocolate"], (0, -90, 90), 0.135, 0.45, 0.0, 0.025),
    "Peaches": (open_tin((0.60, 0.50, 0.34), (0.55, 0.20, 0.03), "PEACHES", sub="IN SYRUP"), (0, 0, 0), 0.108, 0.42, 0.25),
    "Milk": (open_tin((0.66, 0.66, 0.62), (0.03, 0.12, 0.34), "MILK", 0.30, 0.56, "SWEET", inside=(0.80, 0.74, 0.58)), (0, 0, 0), 0.090, 0.42, 0.25),
    "Jerky": (one_of(G["jerky"], 1), (0, 90, 0), 0.150, 0.55, 0.0, 0.045),
    "Honey": (G["honey"], (0, 0, 0), 0.105, 0.22, 0.0),
    "Lemonade": (G["lemonade"], (0, 0, 0), 0.118, 0.32, 0.6),
    "Potato": (one_of(G["potatoes"], 1), (0, 90, 0), 0.085, 0.85, 0.0),
    "Cabbage": (G["cabbage"], (0, 0, 0), 0.170, 0.60, 0.0),
    "Beet": (one_of(G["beetroot"], 11), (0, 0, 0), 0.200, 0.60, 0.0),
    "Glasses": (eyepieces(G["fieldglasses"]), (-90, 0, 0), 0.165, 0.55, 0.1),
    "Mine": (G["tripmine"], (0, 0, 0), 0.240, 0.55, 0.15),
    "Spanner": (dark(G["spanner"]), (0, 0, 0), 0.255, 0.38, 0.45, 0.062),
    "Hammer": (dark(G["hammer"]), (0, 0, 90), 0.310, 0.40, 0.35, 0.085),
}
# How long each is, in metres, and how it's turned if it doesn't lie the way it's pictured.
FINDS = """bolts .09|steelpipe .75|planks 1.2|superglue .11 90|cement .55 90|hose .5|weldingrods .38|powercord .2|relay .06|capacitors .06|fuses .05
solarpanel .6|electricmotor .35|powersupply .16|processor .045|memorysticks .135|coolingfan .12|flashdrive .07|oldcamera .14|gamepad .15|radiovalve .1|militarycable .38
satphone .3 90|thermalcore .11|tapemeasure .1|ratchetset .32|hacksaw .42 90|pipewrench .46|boltcutters .75|solderingiron .24|whetstone .2|fileset .28 90|gunoil .13
cleaningkit .24|airfilter .26|filtercartridge .11|motoroil .28|lampoil .26|gunpowder .16|syringes .13|surgicalspirit .15|peroxide .15|testtubes .2|antibiotics .09
salinebottle .19|reagent .16|microscope .34|stethoscope .34|thermometer .14|rubbergloves .24|defibrillator .32|xrayplates .4|towel .3|bleach .28|washingpowder .26
toothpaste .16 90|razor .12|scissors .18|alarmclock .14|sugar .17|teabox .13|salt .17|writingpaper .3|paperback .18|teapot .25|chinacat .17|playingcards .16|chessset .34
vinylrecord .34|silverspoons .18|pearlnecklace .17|brooch .045|scent .09|enamelegg .11|oilpainting .8 90|photoalbum .28|brasscompass .1|tinglobe .26|prayerbook .17|incense .26
surveymap .22|sealedorders .24|microfilm .07|rubberstamp .12|fishingreel .11|messtin .19|bootpolish .09|raillamp .3|twine .11"""
EATEN = {"sardines": .11, "souptin": .108, "oatbar": .12, "juicecarton": .165, "beer": .23, "gherkins": .125, "rationpack": .20, "energydrink": .125}
SHINY = {"bolts": .7, "steelpipe": .6, "pipewrench": .3, "ratchetset": .4, "silverspoons": .7, "brasscompass": .6, "incense": .6, "messtin": .7, "enamelegg": .5, "flashdrive": .2, "electricmotor": .2, "oldcamera": .3, "brooch": .5}
MATT = "towel twine cement planks surveymap writingpaper airfilter sealedorders weldingrods sugar whetstone".split()
FLOOR = args[0] in ("finds", "makings")
if FLOOR:
    SHAPES = {g[0]: g[2] for g in G["GOODS"]}
    THINGS = {}
    for l in FINDS.replace("\n", "|").split("|"):
        name, long, *turn = l.split()
        # (On its back is on its back: what faced you in the picture faces up.)
        THINGS[name] = (SHAPES[name], (-float(turn[0]) if turn else 0, 0, 0), float(long), 0.85 if name in MATT else 0.42, SHINY.get(name, 0.0))
    for name, _, make, _, long, metal, *turn in G["MORE"]:
        THINGS[name] = (make, (-turn[0] if turn else 0, 0, 0), long, 0.42 if metal or name not in ("woolblanket", "coalsack", "sandpaper", "ryeloaf", "bearerbonds", "banknotes", "greyfolder", "blueprints") else 0.85, metal)
    for name, long in {"noodles": .12, "ryeloaf": .20, "farmcheese": .17, "sausagering": .16, "peatin": .108, "jamjar": .10, "moonshine": .24, "cordial": .25}.items():
        THINGS[name] = (THINGS[name][0], (0, -90, 90) if name == "noodles" else (0, 0, 0), long, 0.42, 0.0); EATEN[name] = long
    for name, long in list(EATEN.items())[:8]:
        THINGS[name] = (SHAPES[name], (0, -90, 90) if name in ("rationpack", "oatbar") else (0, 0, 0), long, 0.42, 0.0)
    SIZE = 256
if args[0] == "makings":
    THINGS = {name: (make, (-turn[0] if turn else 0, 0, 0), long, 0.85 if name in ("fleece", "toolroll", "bakingsoda", "quarrycharge") else 0.42, metal) for name, _, make, _, long, metal, *turn in G["MAKINGS"]}
if ONLY_THESE: THINGS = {k: v for k, v in THINGS.items() if k in ONLY_THESE}

made = []
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = "CYCLES"; sc.cycles.samples = 4; sc.cycles.device = "CPU"; sc.cycles.use_denoising = False

def bake(o, kind, colour):
    side = SIZE * 2 if FLOOR and colour else SIZE
    im = bpy.data.images.new(f"{o.name}_{kind}", side, side)
    im.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    for s in o.material_slots:
        nt = s.material.node_tree; n = nt.nodes.new("ShaderNodeTexImage"); n.image = im; nt.nodes.active = n
    if kind == "colour":
        # (Bare metal has no diffuse colour to bake, and glass has less: for this they're neither.)
        for s in o.material_slots:
            for b in [n for n in s.material.node_tree.nodes if n.type == "BSDF_PRINCIPLED"]:
                for what in ("Metallic", "Transmission Weight"):
                    b.inputs[what].default_value = 0.0
                b.inputs["Alpha"].default_value = 1.0
        bpy.ops.object.bake(type="DIFFUSE", pass_filter={"COLOR"}, margin=4, margin_type="EXTEND")
    else:
        bpy.ops.object.bake(type="NORMAL", margin=4, margin_type="EXTEND")
    im.pack()
    return im

for name, (make, turn, long, rough, metal, *up) in THINGS.items():
    # (The finished ones wait outside the scene.)
    for o in list(sc.collection.all_objects): sc.collection.objects.unlink(o)
    make()
    for o in [o for o in sc.collection.all_objects if o.type in ("CURVE", "FONT")]:
        bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.context.view_layer.objects.active = o
        bpy.ops.object.convert(target="MESH")
    dg = bpy.context.evaluated_depsgraph_get(); dg.update()
    meshes = []
    for o in [o for o in sc.collection.all_objects if o.type == "MESH"]:
        me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); me.transform(o.matrix_world); meshes.append(me)
    for o in list(sc.collection.all_objects): bpy.data.objects.remove(o)
    objs = []
    for me in meshes:
        o = bpy.data.objects.new(name, me); sc.collection.objects.link(o); o.select_set(True); objs.append(o)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active; o.name = o.data.name = name
    for a, axis in zip(turn, "XYZ"): o.data.transform(Matrix.Rotation(math.radians(a), 4, axis))
    q = np.array([v.co for v in o.data.vertices]); lo, hi = q.min(0), q.max(0); s = long / (hi - lo).max()
    o.data.transform(Matrix.Translation((0, 0, up[0] if up else 0)) @ Matrix.Scale(s, 4) @ Matrix.Translation(Vector(-(lo + hi) / 2)))
    if FLOOR and name not in EATEN: o.data.transform(Matrix.Translation((0, 0, (hi - lo)[2] * s / 2)))
    tris = sum(len(p.vertices) - 2 for p in o.data.polygons)
    most = 1800 if FLOOR and name not in EATEN else 3000 if name in {m[0] for m in G["MORE"] + G["MAKINGS"]} else 9000
    if tris > most:
        d = o.modifiers.new("fewer", "DECIMATE"); d.ratio = most / tris; bpy.ops.object.modifier_apply(modifier="fewer")
    d = o.modifiers.new("tris", "TRIANGULATE"); bpy.ops.object.modifier_apply(modifier="tris")
    bpy.ops.object.shade_smooth()
    if hasattr(o.data, "use_auto_smooth"): o.data.use_auto_smooth = True; o.data.auto_smooth_angle = math.radians(40)
    while o.data.uv_layers: o.data.uv_layers.remove(o.data.uv_layers[0])
    o.data.uv_layers.new(name="UVMap")
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.012); bpy.ops.object.mode_set(mode="OBJECT")
    colour, bumps = bake(o, "colour", True), bake(o, "bumps", False)
    k = bpy.data.materials.new(name); k.use_nodes = True; nt = k.node_tree; b = nt.nodes["Principled BSDF"]
    t = nt.nodes.new("ShaderNodeTexImage"); t.image = colour; nt.links.new(t.outputs[0], b.inputs["Base Color"])
    t = nt.nodes.new("ShaderNodeTexImage"); t.image = bumps; nm = nt.nodes.new("ShaderNodeNormalMap"); nt.links.new(t.outputs[0], nm.inputs["Color"]); nt.links.new(nm.outputs[0], b.inputs["Normal"])
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough, metal
    o.data.materials.clear(); o.data.materials.append(k)
    for p in o.data.polygons: p.material_index = 0
    print("THING", name, ((hi - lo) * s).round(3), sum(len(p.vertices) - 2 for p in o.data.polygons), "triangles", flush=True)
    made.append(o)
for o in list(sc.collection.all_objects): sc.collection.objects.unlink(o)
for o in made: sc.collection.objects.link(o); o.select_set(True)
bpy.ops.export_scene.gltf(filepath=TO, export_format="GLB", use_selection=True, export_yup=True, export_image_format="JPEG", export_tangents=True, export_animations=False)
