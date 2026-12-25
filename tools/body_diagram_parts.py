"""Second half of body_diagram.py: cut the front view into the seven parts (straight, clean seams
in the picture rather than along polygon edges) and write them as tintable PNGs.

    python3 tools/body_diagram_parts.py OUT_DIR   (reads /tmp/body_ids.png and /tmp/body_clay.png)
"""
import sys
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage as nd
ids=np.array(Image.open('/tmp/body_ids.png').convert('RGBA')).astype(float)
clay=Image.open('/tmp/body_clay.png').convert('RGBA')
h,w=ids.shape[:2]
y,x=np.mgrid[0:h,0:w].astype(float); x/=6.0; y/=6.0   # in 240x480 units
dx=np.abs(x-120)
part=np.full((h,w),2)
part[y>253]=np.where(x>120,5,6)[y>253]          # at the hem of the jacket
part[y<176+7*(1-(dx/45)**2)]=1
arm=np.where(y<143, dx>54-(y-92)*10/51, dx>47.5)&(y<300)&(y>84)
part[arm]=np.where(x>120,3,4)[arm]
part[y<80-5*(dx/22)**2+2]=0
part[ids[...,3]<=128]=-1
names=["head","chest","belly","leftarm","rightarm","leftleg","rightleg"]
L=np.array(clay.convert('L')).astype(float); A=np.array(clay)[...,3]
# keep the clay's luminance in a range the tint reads through
lum=np.array(clay)[...,0].astype(float)
inside=A>200
lo,hi=np.percentile(lum[inside],[3,97]); lum=np.clip((lum-lo)/(hi-lo),0,1)
# folds and pockets drawn out, and a brighter edge, as if lit from behind
lum=lum+1.1*(lum-nd.gaussian_filter(lum,18))
rim=np.exp(-nd.distance_transform_edt(A>128)/9.0)
lum=np.clip(0.34+0.50*np.clip(lum,0,1)+0.30*rim,0,1)
# fill outside by dilation so edges aren't dark
idx=nd.distance_transform_edt(~(A>250),return_distances=False,return_indices=True)
lum=lum[idx[0],idx[1]]
out={}
for i,n in enumerate(names):
    m=(part==i)
    lab,k=nd.label(m)
    if k>1:
        sz=nd.sum(m,lab,range(1,k+1)); m=lab==(1+int(np.argmax(sz)))
    # give stray islands to neighbours is overkill: smooth the outline and open a gap
    f=nd.gaussian_filter(m.astype(float),5)>0.5
    d=nd.distance_transform_edt(f)
    a=np.clip(d-3.5,0,3)/3
    a=np.array(Image.fromarray((a*255).astype('uint8')).resize((480,960),Image.LANCZOS))
    rgb=(np.stack([lum]*3,-1)*255).astype('uint8')
    im=Image.fromarray(np.dstack([rgb,a]),'RGBA'); out[n]=im
bb=[1e9,1e9,0,0]
for im in out.values():
    b=im.getchannel('A').getbbox(); bb=[min(bb[0],b[0]),min(bb[1],b[1]),max(bb[2],b[2]),max(bb[3],b[3])]
# common canvas 240x480
W,H=240,480
for n,im in out.items():
    im=im.crop((int(240-240),0,480,960)).resize((W,H),Image.LANCZOS); im.save(f'{sys.argv[1]}/{n}.png'); out[n]=im
cols=[(120,190,110)]*7,[(120,190,110),(214,170,70),(120,190,110),(200,60,45),(120,190,110),(150,150,60),(60,55,55)]
for k,cs in enumerate(cols):
    for (n,im),c in zip(out.items(),cs):
        a=np.array(im).astype(float); a[...,:3]*=np.array(c)/255
