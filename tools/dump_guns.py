# dump every weapon as triangles in its view-model space (game coords) -> npz
import bpy, numpy as np, math, os
from mathutils import Matrix, Vector
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),"..","assets","")
def T(x,y,z): return np.array(Matrix.Translation((x,y,z)))
def RY(a): return np.array(Matrix.Rotation(a,4,'Y'))
def S(s): return np.array(Matrix.Diagonal((s,s,s,1)))
B2G=np.array([[1,0,0,0],[0,0,1,0],[0,-1,0,0],[0,0,0,1]],float)
NZ=0.07
RG=(0,-0.064,0.121+NZ); PG=(0,-0.0325,-0.132)
classic="base/akm,muzzle/slant,dustcover/akm,handguard/wood,grip/bakelite,stock/wood,mag/steel".split(',')
P=T(0,-0.0785,-0.30+0.156)@RY(math.pi/2)
union=classic+["handguard/lider","grip/rk3"]
G={
 'rifle_rail':('guns/ak_kit.glb',T(0,0,NZ),lambda n:n.split('.')[0] in [q for q in union if q!='handguard/wood']),
 'rifle_foregrip':('guns/ak_kit.glb',T(0,0,NZ),lambda n:n.split('.')[0] in [q for q in union if q!='handguard/wood']+['foregrip/rk1']),
 'rifle':('guns/ak_kit.glb',T(0,0,NZ),lambda n:n.split('.')[0] in classic+['grip/rk3']),
 'ak74m':('guns/ak74m.glb',T(*RG),None),'aks74u':('guns/aks74u.glb',T(*RG),None),'mr133':('guns/mr133.glb',T(*RG),None),'vss':('guns/vss.glb',T(*RG),None),
 'slr':('guns/slr.glb',T(*RG),lambda n:n not in ('furniture/black','Magazine_30')),
 'makarov':('guns/makarov.glb',T(*PG),None),
 'pistol':('models/service_pistol/model.gltf',P,lambda n:n.endswith('_a') or n.endswith('magazine_loaded')),
 'hatchet':('models/hatchet/model.gltf',T(0,.004,0)@RY(math.pi)@S(1.35),None),
 'pickaxe':('models/picke_dirty_01/model.gltf',T(0,.15,0)@RY(math.pi/2)@S(.65),None),
}
import sys
only=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else list(G)
for k in only:
    f,M,flt=G[k]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=R+f); bpy.context.view_layer.update()
    V=[];F=[];n0=0
    for o in bpy.data.objects:
        if o.type!='MESH' or (flt and not flt(o.name)): continue
        me=o.data; me.calc_loop_triangles()
        v=np.empty(len(me.vertices)*3); me.vertices.foreach_get('co',v); v=v.reshape(-1,3)
        W=np.array(o.matrix_world)
        if f.startswith('models'):  # parts_placed uses the node's own transform only
            pass
        m=M@B2G@W
        if o.name.endswith('magazine_loaded'): m=T(*(M[:3,:3]@np.array([.1,0,0])))@m
        v=v@m[:3,:3].T+m[:3,3]
        t=np.empty(len(me.loop_triangles)*3,int); me.loop_triangles.foreach_get('vertices',t)
        t=t.reshape(-1,3)
        if np.linalg.det(m[:3,:3])<0: t=t[:,::-1]
        V.append(v);F.append(t+n0);n0+=len(v)
    V=np.concatenate(V);F=np.concatenate(F)
    np.savez(f'/tmp/hands/{k}.npz',v=V,f=F); print('GUN',k,len(V),len(F),V.min(0).round(3),V.max(0).round(3))
