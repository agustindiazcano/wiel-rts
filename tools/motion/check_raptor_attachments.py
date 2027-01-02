"""Fixed real triangle-shell overlap witness for the V6 Raptor.

This tests actual triangulated geometry, not merely equal pivot transforms.
For each joint use a small deterministic seven-point interior sample (center
plus ±10 mm along each axis), three oblique parity rays, and all fixed
phase/stride/cue/breath extrema. All shell samples must remain inside BOTH
parts; the baseline rest inclusion must also pass. Not a Boolean volume
or global self-intersection proof. Run after the exact model is generated.
"""
import argparse
import itertools
import json
from pathlib import Path
import numpy as np
from check_raptor_axial import ROOT,FRONT,load_parts,state,map_skin,map_rigid,map_arm

JOINTS = (
    ("neck-skull",0,1,(0.,1.38,.91)),
    ("tail-root",0,4,(0.,1.02,-.36)),
    ("tail-mid",4,5,(0.,1.,-1.25)),
    ("shoulder-left",0,6,(-.1612,1.04,.5168)),
    ("shoulder-right",0,6,(.1612,1.04,.5168)),
)
OFFSETS=np.concatenate((np.zeros((1,3)),np.eye(3)*.01,-np.eye(3)*.01),axis=0)
RAYS=np.array([[1.,.387,.193],[.231,1.,.419],[-.317,.283,1.]])
RAYS/=np.linalg.norm(RAYS,axis=1,keepdims=True)


def components(p,tri):
    """Exact position weld, then edge-connected face shells. Open decorative
    components are reported but cannot contribute to solid volume membership.
    OR parity of separate closed components, not XOR of overlapping shells.
    """
    _,weld=np.unique(p,axis=0,return_inverse=True)
    welded=weld[tri]
    parent=np.arange(len(tri),dtype=np.int64)
    def root(i):
        while parent[i]!=i:
            parent[i]=parent[parent[i]]
            i=int(parent[i])
        return i
    def union(a,b):
        ra,rb=root(a),root(b)
        if ra!=rb:parent[rb]=ra
    edge_faces={}
    for i,(a,b,c) in enumerate(welded):
        for x,y in ((a,b),(b,c),(c,a)):
            edge_faces.setdefault((min(x,y),max(x,y)),[]).append(i)
    for edges in edge_faces.values():
        if len(edges)==2:union(*edges)
    groups={}
    for i in range(len(tri)):
        groups.setdefault(root(i),[]).append(i)
    good=[];records=[]
    for ids in groups.values():
        idx=np.array(ids,dtype=np.int64)
        t=welded[idx]
        edges=np.sort(np.concatenate((t[:,[0,1]],t[:,[1,2]],t[:,[2,0]])),axis=1)
        _,counts=np.unique(edges,axis=0,return_counts=True)
        degenerate=bool(np.any((t[:,0]==t[:,1])|(t[:,1]==t[:,2])|(t[:,2]==t[:,0])))
        closed=not degenerate and bool(np.all(counts==2))
        records.append({"faces":len(idx),"closed":closed,"boundary_edges":int(np.sum(counts==1)),
                        "nonmanifold_edges":int(np.sum(counts>2)),"degenerate":degenerate})
        if closed:good.append(tri[idx])
    return good,records


def component_inside(points,p,indices):

    tris=p[indices]
    a=tris[:,0];e1=tris[:,1]-a;e2=tris[:,2]-a
    votes=np.zeros(len(points),dtype=np.int32)
    for ray in RAYS:
        h=np.cross(ray,e2)
        det=np.sum(e1*h,axis=1)
        valid=np.abs(det)>1e-12
        inverse=np.divide(1.,det,out=np.zeros_like(det),where=valid)
        for i,point in enumerate(points):
            delta=point-a
            u=np.sum(delta*h,axis=1)*inverse
            q=np.cross(delta,e1)
            v=np.sum(q*ray,axis=1)*inverse
            distance=np.sum(e2*q,axis=1)*inverse
            hits=distance[valid&(u>=-1e-9)&(v>=-1e-9)&(u+v<=1+1e-9)&(distance>1e-8)]
            # Two adjacent triangles can meet at same crossing. Deduplicate
            # actual distances at 1e-7m; authored shell separation much larger.
            hits=np.sort(hits)
            unique=0 if not len(hits) else 1+np.count_nonzero(np.diff(hits)>1e-7)
            votes[i]+=unique%2
    return votes>=2,votes


def inside_union(points,p,shells):
    hits=np.zeros(len(points),dtype=bool)
    vote_rows=[]
    for tri in shells:
        contained,votes=component_inside(points,p,tri)
        hits|=contained
        vote_rows.append(votes.tolist())
    return hits,vote_rows


def main():
    p=argparse.ArgumentParser()
    p.add_argument("--asset",type=Path,default=ROOT/"assets/models/creatures/raptor.glb")
    p.add_argument("--out",type=Path,required=True)
    args=p.parse_args()
    parts,sha=load_parts(args.asset)
    volume_parts=sorted({part for _,first,second,_ in JOINTS for part in (first,second)})
    by_part={part:components(parts[part][0],parts[part][2]) for part in volume_parts}
    witnesses=[];fail=[];minimum=7
    def check(tag,pts,mesh,params):
        nonlocal minimum
        for label,first,second,center in JOINTS:
            samples=pts[label]
            row={"tag":tag,"joint":label,"pose":params,"inside":[],"votes":[]}
            for part in (first,second):
                hits,votes=inside_union(samples,mesh[part],by_part[part][0])
                row["inside"].append(hits.tolist());row["votes"].append(votes)
            shared=int(np.sum(np.logical_and(*row["inside"])))
            row["shared_interior"]=shared;minimum=min(minimum,shared)
            if shared != 7:fail.append(row)
            witnesses.append(row)
    try:
        rest={part:row[0] for part,row in parts.items()}
        points={label:np.array(center)+OFFSETS for label,_,_,center in JOINTS}
        check("rest",points,rest,None)
        # No candidate-dependent selection of pose samples or points.
        for phase,e,ax,ay,breath in itertools.product((0.,.25,.5,.75,1.),(0.,1.),(-1.,1.),(-1.,1.),(-1.,1.)):
            S=state(phase,e,ax,ay,breath)
            mesh={part:map_skin(parts[part][0],S,False) for part in (0,4,5)}
            mesh[1]=map_rigid(parts[1][0],parts[1][1],np.array([0.,.98,FRONT]),S)[0]
            mesh[6]=map_arm(parts[6][0],parts[6][1],S)[0]
            # The seven points follow the actual common axial body. For arms
            # independent V5 local hinge motion can break overlap; real
            # triangle inclusion must then fail, not assume a shared anchor.
            posed={label:map_skin(q,S,False) for label,q in points.items()}
            check("posed",posed,mesh,[phase,e,ax,ay,breath])
    finally:
        result={"asset_sha256":sha,"minimum_shared_interior":minimum,"witness_count":len(witnesses),
                "failed_count":len(fail),"failures":fail,"witnesses":witnesses,
                "shell_components":{part:records for part,(_,records) in by_part.items()}}
        args.out.write_text(json.dumps(result,indent=2))
        print(json.dumps({k:v for k,v in result.items() if k!="witnesses"},indent=2))
    assert len(witnesses)==405 and not fail and all(shells for shells,_ in by_part.values())


if __name__=="__main__":
    main()
