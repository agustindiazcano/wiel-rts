"""Independent emitted Raptor GLB geometry witness, no Blender dependency.

Checks actual indexed triangles after vertex splits, component-oriented
edge incidence, per-component positive volume, and common-interior ray
cross sections at preregistered rig joins. Does not claim posed or native art.
"""
import collections
import json
import math
import struct
import sys
from pathlib import Path
import numpy as np


def read_glb(path):
    raw=Path(path).read_bytes()
    assert raw[:4]==b'glTF' and struct.unpack_from('<I',raw,4)[0]==2
    assert struct.unpack_from('<I',raw,8)[0]==len(raw)
    n,typ=struct.unpack_from('<II',raw,12); assert typ==0x4e4f534a
    doc=json.loads(raw[20:20+n]); m,typ=struct.unpack_from('<II',raw,20+n);assert typ==0x004e4942
    blob=raw[28+n:28+n+m]
    def get(i):
        a=doc['accessors'][i];v=doc['bufferViews'][a['bufferView']]
        dt={5126:'<f4',5125:'<u4',5121:'u1'}[a['componentType']]
        k={'SCALAR':1,'VEC3':3,'VEC4':4}[a['type']]
        return np.frombuffer(blob,dtype=dt,count=a['count']*k,offset=v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,k)
    out=collections.defaultdict(list)
    for node in doc['nodes']:
        assert node['translation']==[0,0,0]
        assert node['name'].startswith('Raptor.part')
        part=int(node['name'].split('.part')[1]); assert part in range(7)
        for prim in doc['meshes'][node['mesh']]['primitives']:
            a=prim['attributes'];p=get(a['POSITION']);n=get(a['NORMAL']);c=get(a['COLOR_0']);ids=get(prim['indices']).reshape(-1,3)
            out[part].append((p,n,c,ids))
    return out


def topology(p,n,ids):
    assert np.isfinite(p).all() and np.isfinite(n).all()
    # Weld exact f32 world positions, preserving explicit normal/color seams.
    weld, inv=np.unique(p,axis=0,return_inverse=True)
    t=inv[ids]; tri=p[ids].astype(np.float64)
    d=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]); area=np.linalg.norm(d,axis=1)
    assert (area>1e-12).all(),f"degenerate area {area.min()}"
    shaded=n[ids].mean(1)
    dot=np.sum(d*shaded,axis=1)
    assert (dot>0).mean()>.99, f"winding vs normals {(dot>0).mean()}"
    edges=collections.defaultdict(list)
    for j,(a,b,c) in enumerate(t):
        for u,v in ((a,b),(b,c),(c,a)):
            edges[(min(u,v),max(u,v))].append((j,1 if u<v else -1))
    assert all(len(x)==2 and x[0][1]+x[1][1]==0 for x in edges.values()),"unwelded/open/nonoriented edge"
    neighbors=[[] for _ in t]
    for ((a,_),(b,_)) in edges.values(): neighbors[a].append(b);neighbors[b].append(a)
    seen=set(); components=[]
    for i in range(len(t)):
        if i in seen:continue
        work=[i];seen.add(i);cc=[]
        while work:
            j=work.pop();cc.append(j)
            for k in neighbors[j]:
                if k not in seen:seen.add(k);work.append(k)
        a=tri[cc]
        vol=np.einsum('ij,ij->i',a[:,0],np.cross(a[:,1],a[:,2])).sum()/6
        assert vol>1e-10,f"nonpositive component volume {vol}"
        components.append(a)
    return components, float(area.min()/2),float((dot>0).mean())


def ray(q,d,tri):
    e=tri[:,1]-tri[:,0];f=tri[:,2]-tri[:,0]
    p=np.cross(d,f);det=np.einsum('ij,ij->i',e,p)
    ok=np.abs(det)>1e-12
    inv=np.divide(1,det,out=np.zeros_like(det),where=ok)
    v=q-tri[:,0]
    a=np.einsum('ij,ij->i',v,p)*inv
    t=np.cross(v,e); b=t@d*inv
    z=np.einsum('ij,ij->i',f,t)*inv
    hits=np.sort(z[ok&(a>=-1e-9)&(b>=-1e-9)&(a+b<=1+1e-9)&(z>1e-7)])
    if not len(hits):return hits
    return hits[np.r_[True,np.diff(hits)>1e-7]]


def interior(q,parts):
    d=np.array([1.,.173,.291]);d/=np.linalg.norm(d)
    return [tri for tri in parts if len(ray(q,d,tri))%2]


def radial_overlap(comps,a,b,center,axis):
    # 8 axial sections, each measuring 24 directions from shared interior;
    # both shell distances must be positive, not only bounding boxes touching.
    q0=np.asarray(center,dtype=float); dims=[i for i in range(3) if i!=axis]
    distances=[]
    for shift in np.linspace(-.014,.014,8):
        q=q0.copy();q[axis]+=shift
        aa=interior(q,comps[a]);bb=interior(q,comps[b])
        assert aa and bb,f"join {a}/{b} outside common interior at {q.tolist()}"
        for t in np.arange(24)*math.tau/24:
            d=np.zeros(3);d[dims[0]]=math.cos(t);d[dims[1]]=math.sin(t)
            hits=[float(ray(q,d,k)[0]) for k in aa+bb if len(ray(q,d,k))]
            assert len(hits)==len(aa)+len(bb)
            distances.append(min(hits))
    return min(distances)


def main(path):
    groups=read_glb(path); assert sorted(groups)==list(range(7))
    comps={}; bounds={}; count=0; stats={}; glow=0
    for part,pg in sorted(groups.items()):
        cc=[];points=[];areas=[];norms=[]
        for p,n,c,idx in pg:
            count+=len(idx);points.append(p)
            ccs,area,normal=topology(p,n,idx);cc+=ccs;areas.append(area);norms.append(normal)
            if part==1:
                iris=(np.linalg.norm(p*np.array([-1,1,1]) - np.array([.104,1.455,1.035]),axis=1)<=.0201)|(np.linalg.norm(p-np.array([.104,1.455,1.035]),axis=1)<=.0201)
                glow+=int((iris&(c[:,0]>115)&(c[:,1]>45)&(c[:,2]<60)).sum())
        comps[part]=cc;points=np.concatenate(points);bounds[part]=(points.min(0).tolist(),points.max(0).tolist())
        stats[part]={'components':len(cc),'min_area':min(areas),'normal_agreement':min(norms),'bounds':bounds[part]}
    assert count<=8000 # Rust assembly adds independently exact old foot records.
    assert bounds[1][0][2]>=.76
    assert 0<glow<100
    pairs=[(0,1,(0,1.38,.91),2),(0,4,(0,1.02,-.36),2),(4,5,(0,1,-1.25),2),
           (0,6,(.1612,1.04,.5168),1),(0,6,(-.1612,1.04,.5168),1),
           (0,3,(.20,.98,0),1),(0,2,(-.20,.98,0),1)]
    overlap=[{'parts':[a,b],'center':q,'min_common_radius':radial_overlap(comps,a,b,q,axis)} for a,b,q,axis in pairs]
    assert min(x['min_common_radius'] for x in overlap)>.005
    print(json.dumps({'authored_triangles':count,'tiny_iris_vertices':glow,'parts':stats,'rest_join_cross_sections':overlap},indent=2))


if __name__=='__main__':main(sys.argv[1])
