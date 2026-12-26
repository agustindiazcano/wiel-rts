"""Convert a packed neutral asset witness into a glTF 2.0 GLB with vertex colors."""
from pathlib import Path
import json, struct, sys
import numpy as np
src,out=map(Path,sys.argv[1:3]);b=src.read_bytes()
magic,nv,ni=struct.unpack_from('<4sII',b);assert magic==b'WPA1' and len(b)==12+20*nv+2*ni
v=np.frombuffer(b[12:12+20*nv],dtype=np.dtype([('p','<f4',(3,)),('n','i1',(4,)),('c','u1',(4,))]))
assert np.all(v['c'][:,3]==4)
idx=np.frombuffer(b[12+20*nv:],dtype='<u2');assert idx.max()<nv and ni%3==0
pos=v['p'].copy();nor=v['n'][:,:3].astype('f4')/127;norm=np.linalg.norm(nor,axis=1);assert np.all(norm>0)
nor/=norm[:,None]
color=v['c'].copy();color[:,3]=255
payload=bytearray();views=[];access=[]
def add(a,ctype,typ,target,normalized=False,limits=False):
 while len(payload)%4:payload.append(0)
 at=len(payload);raw=a.tobytes();payload.extend(raw)
 views.append({'buffer':0,'byteOffset':at,'byteLength':len(raw),'target':target})
 ac={'bufferView':len(views)-1,'componentType':ctype,'count':len(a),'type':typ}
 if normalized:ac['normalized']=True
 if limits:ac.update(min=np.min(a,axis=0).tolist(),max=np.max(a,axis=0).tolist())
 access.append(ac);return len(access)-1
p=add(pos,5126,'VEC3',34962,limits=True);n=add(nor,5126,'VEC3',34962);c=add(color,5121,'VEC4',34962,normalized=True);i=add(idx,5123,'SCALAR',34963)
while len(payload)%4:payload.append(0)
doc={'asset':{'version':'2.0','generator':'Neutral botanical scan witness; Poly Haven CC0 / Rico Cilliers'},'scene':0,'scenes':[{'nodes':[0]}],'nodes':[{'name':'potted_plant_broadleaf','mesh':0}],'meshes':[{'name':'potted_plant_broadleaf','primitives':[{'attributes':{'POSITION':p,'NORMAL':n,'COLOR_0':c},'indices':i,'material':0,'mode':4}]}],'materials':[{'name':'plain.botanical','pbrMetallicRoughness':{'baseColorFactor':[1,1,1,1],'metallicFactor':0,'roughnessFactor':0.8},'doubleSided':False}],'buffers':[{'byteLength':len(payload)}],'bufferViews':views,'accessors':access}
j=json.dumps(doc,separators=(',',':')).encode();j+=b' '*(-len(j)%4)
glb=struct.pack('<4sII',b'glTF',2,12+8+len(j)+8+len(payload))+struct.pack('<I4s',len(j),b'JSON')+j+struct.pack('<I4s',len(payload),b'BIN\0')+payload
out.write_bytes(glb);print(len(glb),nv,ni//3)
