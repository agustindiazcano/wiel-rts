"""Bounded offline RGB565 endpoint refinement of a neutral single-layer WTX1.
Every block retains the original candidate unless decoded errors improve.
The alpha block (roughness or height) is preserved byte-for-byte.
"""
from pathlib import Path
import argparse
import json
import struct
import numpy as np

def blocks(a):
    h,w,_=a.shape
    return a.reshape(h//4,4,w//4,4,4).transpose(0,2,1,3,4).reshape(-1,16,4)[...,:3].astype(np.int32)

def unpack(c):
    r=(c>>11)&31;g=(c>>5)&63;b=c&31
    return np.stack([(r<<3)|(r>>2),(g<<2)|(g>>4),(b<<3)|(b>>2)],axis=1).astype(np.int32)

def palette(c0,c1):
    a,b=unpack(c0),unpack(c1)
    p=np.stack([a,b,(2*a+b+1)//3,(a+2*b+1)//3],axis=1)
    alt=np.stack([a,b,(a+b)//2,np.zeros_like(a)],axis=1)
    return np.where((c0>c1)[:,None,None],p,alt)

def pack565(a):
    a=np.clip(a,0,255)
    z=np.floor(a*np.array([31,63,31])/255+.5).astype(np.uint32)
    return(z[:,0]<<11)|(z[:,1]<<5)|z[:,2]

def normals(x):
    xy=x[...,:2]/127.5-1
    z=np.sqrt(np.maximum(1-np.sum(xy*xy,axis=-1),.01))
    n=np.concatenate([xy,z[...,None]],axis=-1)
    return n/np.linalg.norm(n,axis=-1,keepdims=True)

def angular_sse(n,x):
    return np.sum(np.arccos(np.clip(np.sum(n*normals(x),axis=-1),-1,1))**2,axis=1)

def decode_color(d):
    c0=d[:,8].astype(np.uint32)+(d[:,9].astype(np.uint32)<<8)
    c1=d[:,10].astype(np.uint32)+(d[:,11].astype(np.uint32)<<8)
    bits=sum(d[:,12+i].astype(np.uint32)<<(8*i) for i in range(4))
    idx=((bits[:,None]>>(2*np.arange(16,dtype=np.uint32)))&3).astype(np.int32)
    return c0,c1,idx,palette(c0,c1)[np.arange(len(d))[:,None],idx]

def optimize(a,old,normal=False):
    """Optimize only the color half. Baseline is always an eligible endpoint pair."""
    if a.dtype!=np.uint8 or a.ndim!=3 or a.shape[2]!=4 or a.shape[0]%4 or a.shape[1]%4:
        raise ValueError("Expected block-aligned RGBA8 image")
    x=blocks(a)
    d=np.frombuffer(old,np.uint8).reshape(-1,16).copy()
    count=len(x)
    if len(d)!=count:raise ValueError("BC3 size mismatch")
    row=np.arange(count)[:,None]
    c0,c1,bi,base=decode_color(d)
    best=np.sum((base-x)**2,axis=(1,2));initial=best.copy()
    n=normals(x) if normal else None
    best_angle=angular_sse(n,base) if normal else None
    old_angle=best_angle.copy() if normal else None
    def consider(a,b):
        nonlocal c0,c1,bi,best,best_angle
        q0,q1=pack565(a),pack565(b);q0,q1=np.maximum(q0,q1),np.minimum(q0,q1)
        pal=palette(q0,q1)
        dist=np.sum((x[:,:,None,:]-pal[:,None,:,:])**2,axis=-1)
        ind=np.argmin(dist,axis=2);ind[q0==q1]=0
        pred=pal[row,ind];err=np.sum((pred-x)**2,axis=(1,2));use=err<best
        if normal:
            ae=angular_sse(n,pred);use&=ae<=best_angle+1e-12
            best_angle=np.where(use,ae,best_angle)
        c0=np.where(use,q0,c0);c1=np.where(use,q1,c1)
        bi=np.where(use[:,None],ind,bi);best=np.where(use,err,best)
    mu=x.mean(1);center=x-mu[:,None,:]
    cov=np.einsum('bni,bnj->bij',center,center)
    _,v=np.linalg.eigh(cov);axis=v[:,:,-1]
    proj=np.einsum('bni,bi->bn',center,axis)
    lo,hi=x.min(1),x.max(1)
    inset=(hi-lo)>>4
    consider(hi-inset,lo+inset)
    consider(hi,lo)
    consider(mu+proj.max(1)[:,None]*axis,mu+proj.min(1)[:,None]*axis)
    consider(mu,mu)
    weights=np.array([1.,0.,2/3,1/3])
    # Four bounded alternating least-squares refinements on the currently best indices.
    for _ in range(4):
        a=weights[bi];b=1-a;aa=np.sum(a*a,axis=1);bb=np.sum(b*b,axis=1);ab=np.sum(a*b,axis=1)
        det=aa*bb-ab*ab;ar=np.einsum('bn,bni->bi',a,x);br=np.einsum('bn,bni->bi',b,x)
        ok=det>1e-10;safe=np.where(ok,det,1.)
        p0=(bb[:,None]*ar-ab[:,None]*br)/safe[:,None]
        p1=(aa[:,None]*br-ab[:,None]*ar)/safe[:,None]
        consider(np.where(ok[:,None],p0,mu),np.where(ok[:,None],p1,mu))
    bits=np.bitwise_or.reduce(bi.astype(np.uint32)<<(2*np.arange(16,dtype=np.uint32)),axis=1)
    d[:,8]=c0&255;d[:,9]=c0>>8;d[:,10]=c1&255;d[:,11]=c1>>8
    for i in range(4):d[:,12+i]=(bits>>(8*i))&255
    _,_,_,pred=decode_color(d);err=np.sum((pred-x)**2,axis=(1,2))
    if not np.array_equal(err,best) or np.any(best>initial) or not np.array_equal(d[:,:8],np.frombuffer(old,np.uint8).reshape(-1,16)[:,:8]):
        raise RuntimeError("Compression guardrail failed")
    if normal and np.any(angular_sse(n,pred)>old_angle+1e-12):
        raise RuntimeError("Normal angular guardrail failed")
    return d.tobytes(),dict(old_rmse=float(np.sqrt(initial.sum()/x.size)),new_rmse=float(np.sqrt(best.sum()/x.size)),better=int(np.sum(best<initial)),blocks=count,old_ang=float(np.sqrt(old_angle.sum()/(16*count))*180/np.pi) if normal else None,new_ang=float(np.sqrt(angular_sse(n,pred).sum()/(16*count))*180/np.pi) if normal else None)

def optimize_wall(raw,old):
    expected=lambda flag:struct.pack('<4sHHII',b'WTX1',512,1,flag,0)+struct.pack('<B3x',4)
    if raw[:20]!=expected(0) or old[:20]!=expected(1) or len(raw)!=2097172 or len(old)!=524308:
        raise ValueError("Expected only matched neutral layer 4 WTX1 raw and compressed")
    ar=np.frombuffer(raw[20:1048596],np.uint8).reshape(512,512,4)
    nh=np.frombuffer(raw[1048596:],np.uint8).reshape(512,512,4)
    a,am=optimize(ar,old[20:262164]);n,nm=optimize(nh,old[262164:],True)
    return old[:20]+a+n,{"albedo":am,"normal":nm}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("raw",type=Path);p.add_argument("old",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    data,metrics=optimize_wall(a.raw.read_bytes(),a.old.read_bytes())
    with a.output.open("xb") as f:f.write(data)
    print(json.dumps(metrics,indent=2))
