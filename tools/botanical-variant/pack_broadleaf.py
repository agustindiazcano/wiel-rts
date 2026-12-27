from pathlib import Path
import json,struct
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt
import sys
p=Path(sys.argv[1]).resolve()
root=p/'textures'
a=np.array(Image.open(root/'leaves-alpha.png').convert('L'),dtype=float)/255
leaf=np.array(Image.open(root/'potted_plant_02_leaves_diff_1k.jpg').convert('RGB'),dtype=float)/255
pot=np.array(Image.open(root/'potted_plant_02_pot_diff_1k.jpg').convert('RGB'),dtype=float)/255
dist,idx=distance_transform_edt(a<.5,return_indices=True)
leaf=leaf[idx[0],idx[1]]
def sample(img,uv):
 y=np.clip(uv[1]*img.shape[0]-.5,0,img.shape[0]-1);x=np.clip(uv[0]*img.shape[1]-.5,0,img.shape[1]-1);i=int(x);j=int(y);k=min(i+1,img.shape[1]-1);l=min(j+1,img.shape[0]-1);u=x-i;v=y-j
 return (1-v)*((1-u)*img[j,i]+u*img[j,k])+v*((1-u)*img[l,i]+u*img[l,k])
def lin(c):return np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4)
for tag in ['medium']:
 data=json.load(open(p/(tag+'.json'))); data=[x for x in data if x['kind']=='leaf']+[x for x in json.load(open(p/'high.json')) if x['kind']=='pot']
 allp=np.concatenate([np.asarray(x['triangles'])[:,:,:3].reshape(-1,3)for x in data]);lo=allp.min(0);hi=allp.max(0)
 # Preserve new broadleaf plant / pot aspect as far as possible within existing height and width.
 # Mild nonuniform scale (source .84m tall, catalogue 1.15m) is explicit.
 scale=np.array([.365/max(abs(lo[0]),abs(hi[0])),1.10/(hi[1]-lo[1]),.365/max(abs(lo[2]),abs(hi[2]))]);center=np.array([0.,lo[1],0.])
 verts=[];idxs=[];seen={};stats={}
 for row in data:
  kind=row['kind'];cnt=0
  for tri in np.array(row['triangles']):
   for t in [tri]:
    pos=(t[:,:3]-center)*scale
    if np.linalg.norm(np.cross(pos[1]-pos[0],pos[2]-pos[0]))<1e-7:continue
    ids=[]
    for v,x in zip(t,pos):
     n=v[3:6]/scale;n/=max(np.linalg.norm(n),1e-8)
     rgb=lin(sample(leaf if kind=='leaf' else pot,v[6:8]))
     # Neutral source color with the engine's existing material semantics.
     rgb=np.clip(rgb*1.08,0,1)
     mat=7 if kind=='leaf' else 4
     st=struct.pack('<3f4b4B',*x,*np.rint(n*127).clip(-127,127).astype(int),0,*np.rint(rgb*255).astype(int),mat)
     if st not in seen:seen[st]=len(verts);verts.append(st)
     ids.append(seen[st])
    if len(set(ids))<3:continue
    idxs.extend(ids)
    if kind=='leaf':idxs.extend([ids[0],ids[2],ids[1]])
    cnt+=2 if kind=='leaf' else 1
  stats[kind]=cnt
 # Replace noisy scanned soil collapse with a bounded smooth radial surface,
 # as the original scan is mostly invisible soil triangles.
 def soilvertex(r,k):
  theta=k*2*np.pi/28
  h=.321+.002*np.sin(theta*4)*r+.0015*np.cos(theta*7+0.7)*r
  x=(np.array([r*.195*np.cos(theta),h,r*.195*np.sin(theta)])-center)*scale
  shade=.9+.07*np.sin(theta*5)*r+.045*np.cos(theta*11)*r
  c=np.rint(lin(np.array([.23,.16,.11])*shade)*255).astype(int)
  st=struct.pack('<3f4b4B',*x,0,127,0,0,*c,4)
  i=len(verts);verts.append(st);return i
 mid=soilvertex(0.,0)
 rings=[[soilvertex(r,k) for k in range(28)] for r in [0.5,1.]]
 for k in range(28):
  u=(k+1)%28;idxs.extend([mid,rings[0][u],rings[0][k],rings[0][k],rings[0][u],rings[1][u],rings[0][k],rings[1][u],rings[1][k]])
 stats['soil']=84
 out=struct.pack('<4sII',b'WPA1',len(verts),len(idxs))+b''.join(verts)+np.array(idxs,dtype='<u2').tobytes()

 _plain=bytearray(out)
 for i in range(len(verts)):
  at=12+i*20+19
  if _plain[at]==7:_plain[at]=4
 (p/'noclipplain.wpa').write_bytes(_plain)
 print(tag,'vertices',len(verts),'triangles',len(idxs)//3,'bytes',len(out),'stats',stats)
