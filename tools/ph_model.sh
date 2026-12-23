#!/bin/bash
# Fetch a Poly Haven model (1k glTF) into assets/models/<id>/{model.gltf,model.bin,diff,nor,arm.jpg}
id=$1; dst=$(cd "$(dirname "$0")/.." && pwd)/assets/models/$id; mkdir -p "$dst"
curl -s "https://api.polyhaven.com/files/$id" > /tmp/m_$id.json
python3 - "$id" "$dst" <<'PY'
import json,sys,subprocess
id_,dst=sys.argv[1],sys.argv[2]
g=json.load(open(f'/tmp/m_{id_}.json'))['gltf']['1k']['gltf']
def get(url,out): subprocess.run(['curl','-s','-o',out,url],check=True)
get(g['url'],dst+'/model.gltf')
for k,v in g['include'].items():
    n=k.split('/')[-1]
    if n.endswith('.bin'): get(v['url'],dst+'/model.bin')
    elif '_glass_' in n: continue
    elif n.endswith('_diff_1k.jpg'): get(v['url'],dst+'/diff.jpg')
    elif n.endswith('_nor_gl_1k.jpg'): get(v['url'],dst+'/nor.jpg')
    elif n.endswith('_arm_1k.jpg'): get(v['url'],dst+'/arm.jpg')
    elif n.endswith('_emission_1k.jpg'): get(v['url'],dst+'/emission.jpg')
gl=json.load(open(dst+'/model.gltf'))
for b in gl['buffers']: b['uri']='model.bin'
json.dump(gl,open(dst+'/model.gltf','w'))
print(id_, [ (m['name']) for m in gl['meshes']])
PY
