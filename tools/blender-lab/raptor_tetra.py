"""Deterministic Raptor-only SDF extraction when OpenVDB Python is absent.

Each Cartesian cell uses the same six Freudenthal tetrahedra along the
(0,0,0)--(1,1,1) diagonal. Shared grid edges (including face diagonals)
share one interpolated vertex. No external mesh or data dependency.
"""
import math
import bmesh
import numpy as np
from lab import modify, outward

CORNERS = np.array([(0,0,0),(1,0,0),(0,1,0),(1,1,0),
                    (0,0,1),(1,0,1),(0,1,1),(1,1,1)], dtype=np.int64)
TETS = ((0,1,3,7),(0,1,5,7),(0,2,3,7),(0,2,6,7),(0,4,5,7),(0,4,6,7))


def tetra_mesh(shape, lo, hi, step, faces=None):
    # Exactly the requested spatial resolution; extend only to the next grid
    # coordinate. Fail closed if the shape reaches any domain boundary.
    dims = tuple(int(math.ceil((b-a)/step))+1 for a,b in zip(lo,hi))
    axes = [a+np.arange(n,dtype=np.float32)*step for a,n in zip(lo,dims)]
    field = np.empty(dims,dtype=np.float32)
    yz = np.stack(np.meshgrid(axes[1],axes[2],indexing="ij"),-1).reshape(-1,2)
    block = max(1, 65536//len(yz))
    for first in range(0,dims[0],block):
        xx=axes[0][first:first+block]
        pts=np.column_stack((np.repeat(xx,len(yz)),np.tile(yz,(len(xx),1))))
        field[first:first+len(xx)] = shape(pts).reshape((len(xx),dims[1],dims[2]))
    if not np.isfinite(field).all():
        raise ValueError("Nonfinite signed distance field")
    border = min(float(np.take(field,i,axis).min()) for axis in range(3) for i in (0,-1))
    if border <= 0:
        raise ValueError(f"Clipped signed field: {lo}..{hi}, boundary minimum {border}")
    # A 0.1%-voxel field magnitude floor avoids intersections numerically
    # indistinguishable from a grid endpoint after Float32 storage. Preserve
    # every nonzero sign; exact zero is outside. This is a field regularization,
    # not a claimed uniform geometric displacement bound.
    eps = np.float32(step * 1e-3)
    tiny = np.abs(field) < eps
    field[tiny] = np.where(field[tiny] < 0, -eps, eps)
    inside = field < 0
    shape_cells = tuple(n-1 for n in dims)
    count = np.zeros(shape_cells,dtype=np.uint8)
    for i,j,k in CORNERS:
        count += inside[i:i+shape_cells[0],j:j+shape_cells[1],k:k+shape_cells[2]]
    active = np.argwhere((count>0)&(count<8))
    bm = bmesh.new()
    edge_cache = {}
    stride = np.array((dims[1]*dims[2],dims[2],1),dtype=np.int64)
    origin = np.array(lo,dtype=np.float64)

    for cell in active:
        ids = (cell+CORNERS) @ stride
        xyz = cell+CORNERS
        values = field[tuple(xyz.T)]
        negative = values < 0
        def cross(a,b):
            ia,ib=int(ids[a]),int(ids[b])
            key=(min(ia,ib),max(ia,ib))
            v=edge_cache.get(key)
            if v is None:
                # Use canonical endpoint order for identical Float32 positions
                # independent of traversal/neighbor.
                if ia>ib: a,b=b,a
                da,db=float(values[a]),float(values[b])
                t=da/(da-db)
                p=origin+step*(xyz[a]+t*(xyz[b]-xyz[a]))
                v=bm.verts.new(p.tolist())
                edge_cache[key]=v
            return v

        for tet in TETS:
            inn=[i for i in tet if negative[i]]
            out=[i for i in tet if not negative[i]]
            if not inn or not out: continue
            if len(inn)==1:
                bm.faces.new([cross(inn[0],j) for j in out])
            elif len(out)==1:
                bm.faces.new([cross(i,out[0]) for i in inn])
            else:
                a,b=inn; c,d=out
                q=[cross(a,c),cross(a,d),cross(b,d),cross(b,c)]
                bm.faces.new((q[0],q[1],q[2]))
                bm.faces.new((q[0],q[2],q[3]))
    outward(bm)
    if not bm.faces or any(len(e.link_faces)!=2 for e in bm.edges):
        raise ValueError("Tetrahedral isosurface is not a closed 2-manifold")
    original=len(bm.faces)
    if faces and original>faces:
        bm=modify(bm,"DECIMATE",ratio=faces/original)
        outward(bm)
    if any(len(e.link_faces)!=2 for e in bm.edges) or bm.calc_volume(signed=True)<=0:
        raise ValueError("Decimated isosurface lost its closed oriented shell")
    print(f"Raptor tetra {dims}, boundary {border:.6f}m, {original} -> {len(bm.faces)} tri",flush=True)
    return bm
