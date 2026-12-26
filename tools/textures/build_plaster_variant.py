"""Offline, metric-scale neutral plaster WTX1 layer; never writes the default pack."""
from pathlib import Path
import argparse
import hashlib
import json
import struct

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from pack_textures import encode_bc3
from bc3_optimize_wall import optimize_wall

N = 512
SOURCE = "white_plaster_02"
HASHES = {
    "diff": "0ca5245ba70777d3e41ff4566c9f8d363855461891802c55cb7dc0f6f85f084e",
    "height": "7a477010377e267bbf3c650037f0659c9b5b0c7860f8056e0145600145ef66fc",
    "normal": "083579b03a8f31ec1886512e5972f3b893610bf26a2098f97910e0f46745cdc9",
    "rough": "a3dc1911f6e25d88fdb0031fe0cfb602eec5496084c508774c60691bed087417",
}

def periodic_plus_smooth(u):
    """Periodic component using the Fourier solution of the boundary Poisson problem."""
    h,w=u.shape[:2]
    v=np.zeros_like(u)
    v[0]=u[-1]-u[0];v[-1]=u[0]-u[-1]
    v[:,0]+=u[:,-1]-u[:,0];v[:,-1]+=u[:,0]-u[:,-1]
    den=2*np.cos(2*np.pi*np.arange(h)/h)[:,None]+2*np.cos(2*np.pi*np.arange(w)/w)[None,:]-4
    den[0,0]=1
    if u.ndim==3:
        den=den[...,None]
    s=np.fft.fft2(v,axes=(0,1))/den;s[0,0]=0
    return u-np.fft.ifft2(s,axes=(0,1)).real

def linear(s):
    return np.where(s<=.04045,s/12.92,((s+.055)/1.055)**2.4)

def normalized(u):
    return u/np.maximum(np.linalg.norm(u,axis=2,keepdims=True),1e-10)

def code8(a):
    return np.rint(np.clip(a,0,1)*255).astype("u1")

def wrap_ratio(x):
    def rms(v):
        return np.sqrt(np.mean(v*v))
    return [float(rms(x[0]-x[-1])/max(rms(np.diff(x,axis=0)),1e-10)),
            float(rms(x[:,0]-x[:,-1])/max(rms(np.diff(x,axis=1)),1e-10))]

def read(root,k):
    path=root/f"{SOURCE}-{k}.jpg"
    if hashlib.sha256(path.read_bytes()).hexdigest()!=HASHES[k]:
        raise ValueError(f"Unrecognized source map: {path}")
    with Image.open(path) as im:
        if im.size!=(2048,2048):
            raise ValueError("Source has wrong physical sampling dimensions")
        return np.asarray(im.convert("RGB"),dtype="f8")/255

def select_crop(rgb):
    """Predeclared 16-patch ranking: preserve fine contrast; minimize macro tiling signature."""
    y=rgb@np.array([.2126,.7152,.0722])
    candidates=[]
    for row in range(0,2048,512):
        for col in range(0,2048,512):
            patch=y[row:row+512,col:col+512]
            smooth=gaussian_filter(patch,32,mode="wrap")
            fine=np.std(patch-smooth)/patch.mean()
            macro=np.std(smooth)/patch.mean()
            seam=max(wrap_ratio(patch))
            candidates.append((float(fine),float(macro+.012*np.log1p(seam)),col,row))
    cutoff=np.quantile([c[0] for c in candidates],.25)
    _,_,x,y=min((c for c in candidates if c[0]>=cutoff),key=lambda c:(c[1],c[3],c[2]))
    return x,y

def build(root):
    full_rgb=linear(read(root,"diff"))
    # Winner established by independent audit; fail if ranking changes.
    # The source is 1m wide and 2,048 texels, so 512 texels = 0.25m.
    ranking=select_crop(full_rgb)
    if ranking!=(1536,1536):
        raise ValueError("Pinned crop ranking changed")
    x,y=ranking
    def crop(a):
        return a[y:y+N,x:x+N].copy()
    rgb=crop(full_rgb)
    rough=crop(read(root,"rough")[...,0]);height=crop(read(root,"height")[...,0])
    n=normalized(read(root,"normal")*2-1)
    slopes=crop(n[...,:2]/np.maximum(n[...,2:],.05))
    slopes[...,1]*=-1  # source GL tangent Y to engine image-row convention
    before=wrap_ratio(rgb@np.array([.2126,.7152,.0722]))
    rgb,rough,height,slopes=map(periodic_plus_smooth,(rgb,rough,height,slopes))
    rgb=rgb-.70*(gaussian_filter(rgb,sigma=(24,24,0),mode="wrap")-rgb.mean((0,1),keepdims=True))
    lum=rgb@np.array([.2126,.7152,.0722])
    rel=lum/lum.mean();ratio=rgb/rgb.mean((0,1))
    modulation=np.clip(1+.34*(rel[...,None]-1)+.11*(ratio-rel[...,None]),.45,1.55)
    rough=np.clip(rough,.55,.98)
    n=normalized(np.concatenate((slopes*.65,np.ones((*slopes.shape[:2],1))),axis=2))
    height=np.clip(height,0,1)
    ar=code8(np.concatenate((modulation*.5,rough[...,None]),axis=2))
    nh=code8(np.stack([n[...,0]*.5+.5,n[...,1]*.5+.5,np.ones_like(height),height],2))
    header=lambda flag:struct.pack("<4sHHII",b"WTX1",N,1,flag,0)+struct.pack("<B3x",4)
    raw=header(0)+ar.tobytes()+nh.tobytes()
    # Exact existing game encoder, unchanged. Refine only the neutral layer's RGB half afterward.
    stock=header(1)+encode_bc3(ar)+encode_bc3(nh)
    final,metrics=optimize_wall(raw,stock)
    metrics["crop"]={"x":x,"y":y,"width":N,"ranking_xy":list(ranking),
                     "luma_wrap_ratio_before":before,"luma_wrap_ratio_after":wrap_ratio(lum)}
    return final,raw,stock,metrics

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("source_dir",type=Path);p.add_argument("output",type=Path)
    p.add_argument("--raw",type=Path,help="Optional separate diagnostic WTX; never overwrites")
    p.add_argument("--stock",type=Path,help="Optional baseline compressed diagnostic WTX")
    args=p.parse_args();final,raw,stock,metrics=build(args.source_dir)
    with args.output.open("xb") as f:
        f.write(final)
    if args.raw:
        with args.raw.open("xb") as f:
            f.write(raw)
    if args.stock:
        with args.stock.open("xb") as f:
            f.write(stock)
    print(json.dumps(metrics,indent=2))
