"""V6 independent CPU mesh oracle for the neutral Raptor axial WGSL field.

Actual GLB positions/indices/normals, all primitives and node translations.
No GPU readback, contact on slopes, or locomotor energy/forces claim.
Run only after source and model fixture review; preserve raw JSON on failure.
"""
from __future__ import annotations
import argparse
import hashlib
import itertools
import json
from math import cos, sin, pi
from pathlib import Path
import re
import struct
import subprocess
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
BASE = "9ec7be958bf0996e3190c2d2c6515bcac15c337b"
FRONT = .76
REAR = 2.25
O = np.array([0., .98, 0.])
UP = np.array([0., 1., 0.])
EX = np.array([1., 0., 0.])


def source_guard():
    shader = "src/game/shaders/anim_beast.wgsl"
    old = subprocess.check_output(["git", "show", f"{BASE}:{shader}"], cwd=ROOT, text=True)
    new = (ROOT / shader).read_text()
    # Removing only the scoped helper and actual ordinary Raptor branch must
    # recover the complete baseline exactly, including all leg/action code.
    new = re.sub(r"// Continuous, C2 centerline / C1 axial surface for ordinary Raptor locomotion\..*?(?=fn animate_beast\()", "", new, count=1, flags=re.S)
    new = re.sub(r"        if \(!rex && \(part == 0 \|\| part == 1 \|\| part == 4 \|\| part == 5 \|\| part == 6\)\) \{\n            return animate_raptor_axial\([^\n]+\);\n        \}\n", "", new, count=1)
    assert old == new, "unapproved baseline shader change"
    for path in ["src/game/shaders/anim_xeno.wgsl", "src/game/shaders/creature_gait.wgsl", "src/game/creature_gait.rs"]:
        assert (ROOT / path).read_bytes() == subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=ROOT), path


def load_parts(path):
    raw = path.read_bytes()
    magic, version, size, n, typ = struct.unpack_from("<4sIII4s", raw, 0)
    assert (magic, version, size, typ) == (b"glTF", 2, len(raw), b"JSON")
    doc = json.loads(raw[20:20+n])
    bn, btyp = struct.unpack_from("<I4s", raw, 20+n)
    assert btyp == b"BIN\0"
    buf = memoryview(raw)[28+n:28+n+bn]
    def read(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        assert not a.get("sparse") and "byteStride" not in v
        dt = {5126:"<f4",5125:"<u4",5123:"<u2"}[a["componentType"]]
        cols = {"SCALAR":1,"VEC3":3}[a["type"]]
        arr = np.frombuffer(buf, dtype=dt, count=a["count"]*cols, offset=v.get("byteOffset",0)+a.get("byteOffset",0))
        return arr.reshape(-1,cols) if cols > 1 else arr
    parts={}
    for node in doc["nodes"]:
        m = re.fullmatch(r"Raptor\.part([0-6])", node.get("name",""))
        assert m is not None, node.get("name")
        part=int(m.group(1))
        assert not any(k in node for k in ("matrix","rotation","scale","children"))
        trans=np.array(node.get("translation",[0,0,0]), dtype=float)
        rows=parts.setdefault(part,[])
        for primitive in doc["meshes"][node["mesh"]]["primitives"]:
            p=read(primitive["attributes"]["POSITION"]).astype(float)+trans
            n=read(primitive["attributes"]["NORMAL"]).astype(float)
            faces=read(primitive["indices"]).astype(np.int64).reshape(-1,3)
            assert np.isfinite(p).all() and np.isfinite(n).all() and np.max(faces)<len(p)
            rows.append((p,n,faces))
    assert set(parts)==set(range(7)), parts.keys()
    out={}
    for part,rows in parts.items():
        positions=[]; normals=[]; indices=[]; offset=0
        for p,n,f in rows:
            positions.append(p);normals.append(n);indices.append(f+offset);offset+=len(p)
        out[part]=(np.concatenate(positions),np.concatenate(normals),np.concatenate(indices))
    return out,hashlib.sha256(raw).hexdigest()


def unit(v):
    return v/np.linalg.norm(v,axis=-1,keepdims=True)


def ud(v,n,d):
    return (d-n*np.sum(n*d,axis=-1,keepdims=True))/np.linalg.norm(v,axis=-1,keepdims=True)


def frame(z,d,span,bend,roll):
    # d,span,bend,roll may be broadcast arrays for combined front/rear skin.
    s=np.clip(d*z/span,0,1)
    h=3*s*s-2*s*s*s
    hd=6*s*(1-s)
    H=s**3-.5*s**4
    I=s**5*(1.8-2*s+4*s*s/7)
    a=np.sqrt(1-np.sum(bend*bend,axis=-1))-1
    bz=d[...,None]*bend*h[...,None]
    C=np.concatenate((span[...,None]*bend*H[...,None],(d*span*(s+a*I))[...,None]),axis=-1)
    Cz=np.concatenate((bz,(1+a*h*h)[...,None]),axis=-1)
    C=C+np.where(d*z>span,z-d*span,0)[...,None]*Cz
    Czz=np.concatenate((bend*hd[...,None],(2*d*a*h*hd)[...,None]),axis=-1)/span[...,None]
    t=unit(Cz);td=ud(Cz,t,Czz)
    rraw=np.cross(np.asarray(UP,dtype=z.dtype),t);r=unit(rraw)
    rd=ud(rraw,r,np.cross(np.asarray(UP,dtype=z.dtype),td))
    u=np.cross(t,r);u_d=np.cross(td,r)+np.cross(t,rd)
    sn=np.sin(roll*h)[...,None];cs=np.cos(roll*h)[...,None]
    roll_d=(roll*d*hd/span)[...,None]
    R=r*cs+u*sn;U=u*cs-r*sn
    Rd=rd*cs+u_d*sn+roll_d*U;Ud=u_d*cs-rd*sn-roll_d*R
    return C,Cz,R,Rd,U,Ud,t


def body_transform(twist,bank,dtype):
    st,ct=np.sin(twist),np.cos(twist);sb,cb=np.sin(bank),np.cos(bank)
    return np.array([[cb*ct,-sb,cb*st],[sb*ct,cb,sb*st],[-st,0,ct]],dtype=dtype)


def pellet(cycle,e,travel,dtype):
    k=dtype
    load=k(.5)*(k(1)-np.cos(k(4)*k(pi)*cycle))
    return e*(travel*(k(.21)-load*(k(.74)+k(.26)*load))-k(.012))


def state(cycle,e,ax,ay,breath_sign,dtype=float):
    k=dtype
    cycle,e,ax,ay,breath_sign=map(k,(cycle,e,ax,ay,breath_sign))
    theta=k(2)*k(pi)*cycle;load=np.sin(theta)*e;twist=k(.14)*np.cos(theta)*e;bank=-k(.082)*load-k(.10)*ay*e
    pitch=k(.14)*ax+k(.042)*load*np.cos(theta);look=ay*(k(1)-k(.62)*e)
    breath=k(.026)*(k(1)-e)*breath_sign
    lag=pellet(cycle-k(.042),e,k(.10),k)-pellet(cycle,e,k(.10),k)
    fy=-twist+k(.42)*look;fp=k(.55)*pitch+k(.64)*lag+breath
    ry=-k(1.45)*twist-k(.23)*ay+k(.09)*load;rp=-k(.5)*pitch+k(.04)*np.cos(k(2)*theta)*e
    front=np.array([np.sin(fy)*np.cos(fp),-np.sin(fp)],dtype=dtype)
    rear=-np.array([np.sin(ry)*np.cos(rp),-np.sin(rp)],dtype=dtype)
    R=body_transform(twist,bank,dtype)
    corr=np.array([1,bank,-twist],dtype=dtype)-R[:,0]
    shift=np.array([k(.036)*load,pellet(cycle,e,k(.135),k),0],dtype=dtype)
    return (R,corr,shift,front,rear,-.78*bank,twist,bank,theta,e)


def choose(z,S,front_only=False):
    R,corr,shift,front,rear,roll,*_=S
    positive=(z>=0) if not front_only else np.ones_like(z,dtype=bool)
    d=np.where(positive,1.,-1.).astype(z.dtype)
    span=np.where(positive,FRONT,REAR).astype(z.dtype)
    b=np.where(positive[...,None],front,rear)
    phi=np.where(positive,roll,0.).astype(z.dtype)
    return frame(z,d,span,b,phi)


def map_skin(p,S,jac=True):
    R,corr,shift,*_=S; O0=O.astype(p.dtype)
    x,y,z=p[:,0],p[:,1]-O0[1],p[:,2]
    C,Cz,r,rd,u,ud,t=choose(z,S)
    s=np.minimum(np.abs(z)/.30,1)
    w=1-s*s*(3-2*s);wd=-np.sign(z)*6*s*(1-s)/.30
    v=C+x[:,None]*r+y[:,None]*u
    f=O0+shift+v@R.T+w[:,None]*x[:,None]*corr
    if not jac:return f
    jx=r@R.T+w[:,None]*corr;jy=u@R.T
    jz=(Cz+x[:,None]*rd+y[:,None]*ud)@R.T+x[:,None]*wd[:,None]*corr
    return f,np.stack((jx,jy,jz),axis=-1)


def norm_cofactor(n,J):
    jx,jy,jz=J[:,:,0],J[:,:,1],J[:,:,2]
    q=n[:,0,None]*np.cross(jy,jz)+n[:,1,None]*np.cross(jz,jx)+n[:,2,None]*np.cross(jx,jy)
    return unit(q)


def map_rigid(p,n,anchor,S):
    R,*_=S
    _,_,right,_,up,_,t=choose(np.array([anchor[2]],dtype=p.dtype),S,True)
    base=map_skin(anchor[None,:],S,False)[0]
    frame_mat=R@np.stack((right[0],up[0],t[0]),axis=1)
    return base+(p-anchor)@frame_mat.T,n@frame_mat.T,frame_mat


def rotate_x(v,angle):
    c=np.cos(angle);s=np.sin(angle)
    return np.stack((v[:,0],v[:,1]*c-v[:,2]*s,v[:,1]*s+v[:,2]*c),axis=-1)


def turn_x(p,pivot,angle):
    return pivot+rotate_x(p-pivot,angle)


def smooth(lo,hi,a):
    t=np.clip((a-lo)/(hi-lo),0,1)
    return t*t*(3-2*t)


def map_arm(p,n,S):
    theta,e=S[-2:]
    out=np.empty_like(p);nn=np.empty_like(n)
    for side in (-1,1):
        mask=(p[:,0]<0) if side<0 else (p[:,0]>=0)
        q=p[mask]
        shoulder=np.array([side*.1612,1.04,.5168],dtype=p.dtype)
        wrist=np.array([side*.2112,.82,.71],dtype=p.dtype)
        elbow=np.array([side*.2112,.84,.6168],dtype=p.dtype)
        a=sin(theta*2-1.46)*.15*e*smooth(.70,.78,q[:,2])
        local=turn_x(q,wrist,a)
        local_n=rotate_x(n[mask],a)
        a=(-.05+sin(theta*2-1.03)*.13*e)*(1-smooth(.805,.875,local[:,1]))
        local=turn_x(local,elbow,a);local_n=rotate_x(local_n,a)
        a=sin(theta*2-.48)*.105*e
        local=turn_x(local,shoulder,a);local_n=rotate_x(local_n,a)
        # Exact same V5 relative normal turns, then common rigid frame.
        # Legacy weighted-normal approximation remains local to arm hinges.
        out[mask],nn[mask],mat=map_rigid(local,local_n,shoulder,S)
        assert np.max(np.abs(mat.T@mat-np.eye(3)))<1e-5
        assert np.max(np.abs(map_rigid(shoulder[None,:],n[:1],shoulder,S)[0]-map_skin(shoulder[None,:],S,False)))<1e-6
    return out,nn


def singular_extrema(J):
    # Independent closed form eigenvalue extrema of symmetric Gram matrix.
    # The near-isotropic case uses the exactly equal trace/3 limit.
    G=np.swapaxes(J,1,2)@J
    diag=np.diagonal(G,axis1=1,axis2=2);q=np.mean(diag,axis=1)
    off=G[:,0,1]**2+G[:,0,2]**2+G[:,1,2]**2
    p=np.sqrt((np.sum((diag-q[:,None])**2,axis=1)+2*off)/6)
    B=(G-q[:,None,None]*np.eye(3))/np.maximum(p,1e-14)[:,None,None]
    r=np.linalg.det(B)*.5
    phi=np.arccos(np.clip(r,-1,1))/3
    low=np.where(p>1e-14,q+2*p*np.cos(phi+2*pi/3),q)
    high=np.where(p>1e-14,q+2*p*np.cos(phi),q)
    return np.sqrt(np.maximum(low,0)),np.sqrt(np.maximum(high,0))


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--asset",type=Path,default=ROOT/"assets/models/creatures/raptor.glb")
    parser.add_argument("--out",type=Path,required=True)
    args=parser.parse_args()
    source_guard()
    parts,asset_sha=load_parts(args.asset)
    head,hn,_=parts[1]
    assert head[:,2].min()>=FRONT, ("actual skull rear behind terminal frame",head[:,2].min(),FRONT)
    pp=[];nn=[];ff=[];offset=0
    for i in (0,4,5):
        p,n,f=parts[i];pp.append(p);nn.append(n);ff.append(f+offset);offset+=len(p)
    p,n,faces=np.concatenate(pp),unit(np.concatenate(nn)),np.concatenate(ff)
    tri=p[faces];raw_face=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0])
    valid=np.linalg.norm(raw_face,axis=1)>1e-10
    faces=faces[valid];face_n=unit(raw_face[valid])
    edges=np.unique(np.sort(np.concatenate((faces[:,[0,1]],faces[:,[1,2]],faces[:,[2,0]])),axis=1),axis=0)
    lengths=np.linalg.norm(p[edges[:,1]]-p[edges[:,0]],axis=1)
    edges=edges[lengths>1e-8];lengths=lengths[lengths>1e-8]
    # All vertices/edges/faces for every pose. Fixed spatial sample + exact
    # analytic boundary probes for central finite difference derivatives.
    sorted_indices=np.argsort(p[:,2],kind="stable")
    sampled=p[sorted_indices[np.linspace(0,len(p)-1,32,dtype=int)]]
    boundary=np.array([[x,y,z] for x,y,z in itertools.product((-.20,.20),(.80,1.18),(-REAR,-.30,0,.30,FRONT))])
    samples=np.concatenate((sampled,boundary))
    head_samples=head[np.linspace(0,len(head)-1,min(48,len(head)),dtype=int)]
    head_lengths=np.linalg.norm(head_samples[:,None,:]-head_samples[None,:,:],axis=-1)
    metrics={"det_min":float("inf"),"det_max":-float("inf"),"singular_min":float("inf"),"singular_max":0.,"edge_min":float("inf"),"edge_max":0.,"edge_p95_max":0.,"normal_fd_min":1.,"jacobian_error":0.,"hip_error":0.,"head_rigidity_error":0.,"float32_pos_error":0.,"float32_normal_error":0.,"nonleg_min_y":float("inf"),"centerline_strain_bound":0.,"flipped":0}
    poses=0;failure=[]
    try:
        for phase,e,ax,ay,breath in itertools.product(np.linspace(0,1,101),[0,.25,.5,.75,1],[-1,0,1],[-1,0,1],[-1,1]):
            S=state(float(phase),e,ax,ay,breath)
            posed,J=map_skin(p,S);norm=norm_cofactor(n,J)
            det=np.sum(J[:,:,0]*np.cross(J[:,:,1],J[:,:,2]),axis=1)
            lo,hi=singular_extrema(J)
            ratio=np.linalg.norm(posed[edges[:,1]]-posed[edges[:,0]],axis=1)/lengths
            t=posed[faces];raw=np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0])
            # Average vertex-J transformed *geometric* source face normal;
            # don't classify by smoothed authored lighting normals.
            j=J[faces].mean(axis=1);fn=norm_cofactor(face_n,j)
            flips=int(np.sum(np.sum(raw*fn,axis=1)<=0))
            pf,Jf=map_skin(p.astype(np.float32),state(float(phase),e,ax,ay,breath,np.float32));nf=norm_cofactor(n.astype(np.float32),Jf)
            _,Js=map_skin(samples,S)
            fd=np.empty_like(Js);eps=1e-5
            for k in range(3):
                dq=np.zeros(3);dq[k]=eps
                fd[:,:,k]=(map_skin(samples+dq,S,False)-map_skin(samples-dq,S,False))/(2*eps)
            normal_probe=unit(np.broadcast_to(np.array([.31,.79,.52]),(len(samples),3)))
            nfd=norm_cofactor(normal_probe,fd);na=norm_cofactor(normal_probe,Js)
            hips=np.array([[-.2,.98,0],[.2,.98,0]])
            exact=O+S[2]+hips[:,0,None]*np.array([1,S[7],-S[6]])
            hiperr=float(np.max(np.abs(map_skin(hips,S,False)-exact)))
            hpose,_,_=map_rigid(head,hn,np.array([0.,.98,FRONT]),S)
            hs=hpose[np.linspace(0,len(head)-1,len(head_samples),dtype=int)]
            headerr=float(np.max(np.abs(np.linalg.norm(hs[:,None,:]-hs[None,:,:],axis=-1)-head_lengths)))
            # Skin extension and rigid skull share exactly the same terminal map.
            headerr=max(headerr,float(np.max(np.abs(hpose-map_skin(head,S,False)))))
            arms,_,_=parts[6];ap,an=map_arm(arms,parts[6][1],S)
            for value in (posed,J,norm,ratio,pf,nf,hpose,ap,an):
                assert np.isfinite(value).all()
            m=metrics
            m["det_min"]=min(m["det_min"],float(det.min()));m["det_max"]=max(m["det_max"],float(det.max()))
            m["singular_min"]=min(m["singular_min"],float(lo.min()));m["singular_max"]=max(m["singular_max"],float(hi.max()))
            m["edge_min"]=min(m["edge_min"],float(ratio.min()));m["edge_max"]=max(m["edge_max"],float(ratio.max()))
            m["edge_p95_max"]=max(m["edge_p95_max"],float(np.quantile(np.abs(ratio-1),.95)))
            m["normal_fd_min"]=min(m["normal_fd_min"],float(np.sum(nfd*na,axis=1).min()))
            m["jacobian_error"]=max(m["jacobian_error"],float(np.max(np.abs(fd-Js))))
            m["hip_error"]=max(m["hip_error"],hiperr);m["head_rigidity_error"]=max(m["head_rigidity_error"],headerr)
            m["float32_pos_error"]=max(m["float32_pos_error"],float(np.max(np.abs(pf-posed))))
            m["float32_normal_error"]=max(m["float32_normal_error"],float(np.max(np.abs(nf-norm))))
            m["nonleg_min_y"]=min(m["nonleg_min_y"],float(min(posed[:,1].min(),hpose[:,1].min(),ap[:,1].min())))
            for b in (S[3],S[4]):
                A=np.sqrt(1-np.dot(b,b))-1
                m["centerline_strain_bound"]=max(m["centerline_strain_bound"],float(1-np.sqrt(1-A*A/4)))
            m["flipped"]+=flips;poses+=1
            bad=not (.5<=det.min() and det.max()<=1.5 and .45<=lo.min() and hi.max()<=1.55
                and .5<=ratio.min() and ratio.max()<=1.5 and np.quantile(np.abs(ratio-1),.95)<=.20
                and not flips and m["normal_fd_min"]>=.9999 and m["jacobian_error"]<=2e-5
                and hiperr<=1e-6 and headerr<=1e-5 and m["nonleg_min_y"]>=0 and m["centerline_strain_bound"]<.01
                and m["float32_pos_error"]<=2e-5 and m["float32_normal_error"]<=5e-5)
            if bad and len(failure)<100:failure.append([float(phase),e,ax,ay,breath,dict(metrics)])
    finally:
        row={"asset_sha256":asset_sha,"parts":{i:{"vertices":len(v[0]),"triangles":len(v[2])} for i,v in parts.items()},
            "skull_min_z":float(head[:,2].min()),"front":FRONT,"rear":REAR,"poses":poses,"skin_vertices":len(p),"edges":len(edges),
            "faces":len(faces),"fd_samples":len(samples),"metrics":metrics,"first_failures":failure}
        args.out.write_text(json.dumps(row,indent=2))
        print(json.dumps(row,indent=2))
    assert poses==9090 and not failure


if __name__=="__main__":
    main()
