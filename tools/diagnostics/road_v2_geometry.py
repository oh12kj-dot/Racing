"""Offline road cockpit geometry helpers; centimeters, UE car-local axes.

RFIT uses little-endian floats and separate authored mesh groups. V15 skin
positions are imported GLB coordinates reflected to UE axes, while joint rest
positions are from the actual UE reference skeleton CSV. Pose rotations passed
to deform_skin are *component-space deltas from rest*, not local bone rotations.
Crossings exclude purely coplanar/tangent contact and fully contained solids;
use ray/contact distances as a separate tolerance check, not a collision claim.
"""
from __future__ import annotations

import csv
import itertools
import json
import struct
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

import numpy as np

MAGIC = 0x54494652
VERSION = 1
PARTS = dict(shell=1, trim=2, glass=3, cushion=4, back=5,
             adjusted=6, wheel=7, selector=8, clutch=9, brake=10, gas=11)


def load_export(path):
    """Return family and kind -> triangle array, preserving duplicate chunks."""
    data = Path(path).read_bytes()
    if len(data) < 16:
        raise ValueError("truncated RFIT header")
    magic, version, family, count = struct.unpack_from("<IIii", data)
    if magic != MAGIC or version != VERSION or not 0 <= count <= 4096:
        raise ValueError("invalid RFIT header")
    off = 16
    chunks = defaultdict(list)
    for _ in range(count):
        if off+8 > len(data):
            raise ValueError("truncated RFIT part header")
        kind, ntri = struct.unpack_from("<ii", data, off)
        off += 8
        end = off + ntri*36
        if kind not in PARTS.values() or ntri < 0 or end > len(data):
            raise ValueError("invalid RFIT part")
        arr = np.frombuffer(data, dtype="<f4", count=ntri*9, offset=off).reshape(-1,3,3)
        if not np.isfinite(arr).all():
            raise ValueError("nonfinite RFIT triangle")
        chunks[kind].append(arr)
        off = end
    if off != len(data):
        raise ValueError("unexpected trailing RFIT data")
    return family, {k: np.concatenate(v) for k,v in chunks.items()}


@dataclass
class SkinModel:
    vertices: np.ndarray
    triangles: np.ndarray
    joints: np.ndarray
    weights: np.ndarray
    names: tuple[str, ...]
    rest_positions: np.ndarray
    parent_names: tuple[str, ...]
    materials: np.ndarray

    @property
    def rest(self):
        return dict(zip(self.names,self.rest_positions))


def _load_glb(path):
    data = Path(path).read_bytes()
    magic, version, size = struct.unpack_from("<4sII", data)
    if magic != b"glTF" or version != 2 or size != len(data):
        raise ValueError("invalid GLB")
    off = 12
    chunks = {}
    while off < size:
        length, tag = struct.unpack_from("<I4s",data,off)
        off += 8
        chunks[tag] = data[off:off+length]
        off += length
    if off != size:
        raise ValueError("truncated GLB")
    return json.loads(chunks[b"JSON"]), chunks[b"BIN\0"]


def _accessor(doc, data, index):
    a = doc["accessors"][index]
    v = doc["bufferViews"][a["bufferView"]]
    if "sparse" in a or v.get("buffer",0) != 0:
        raise ValueError("unsupported sparse/external GLB accessor")
    dtype = np.dtype({5120:"i1",5121:"u1",5122:"<i2",5123:"<u2",
                      5125:"<u4",5126:"<f4"}[a["componentType"]])
    n = {"SCALAR":1,"VEC2":2,"VEC3":3,"VEC4":4,"MAT4":16}[a["type"]]
    stride = v.get("byteStride",n*dtype.itemsize)
    arr = np.ndarray((a["count"],n),dtype=dtype,buffer=data,
                  offset=v.get("byteOffset",0)+a.get("byteOffset",0),
                  strides=(stride,dtype.itemsize))
    if a.get("normalized",False):
        if dtype.kind not in "ui":
            raise ValueError("unexpected normalized float")
        arr = np.maximum(arr.astype(float)/np.iinfo(dtype).max,-1)
    return arr


def inverse_bind_rest(glb):
    """GLB inverse bind matrices -> exact UE component rest coordinates.
    Verified V15 imported reference CSV residual <5.5e-5cm (all 50 joints).
    MAT4 accessor is column major; UE import position map [X,Z,Y]*100.
    """
    doc,data=_load_glb(glb);node=next(n for n in doc['nodes'] if 'mesh' in n and 'skin' in n);skin=doc['skins'][node['skin']]
    joints=skin['joints'];names=[doc['nodes'][i]['name'] for i in joints];mat=_accessor(doc,data,skin['inverseBindMatrices']).astype(float).reshape(-1,4,4).transpose(0,2,1)
    bind=np.linalg.inv(mat);positions=bind[:,:3,3][:,[0,2,1]]*100.;parent={child:i for i,n in enumerate(doc['nodes']) for child in n.get('children',[])}
    parents=[doc['nodes'][parent[i]]['name'] if i in parent and parent[i] in joints else '' for i in joints];return dict(zip(names,positions)),dict(zip(names,parents))

def load_v15(glb,bones_csv=None):
    doc,data = _load_glb(glb)
    nodes = doc["nodes"]
    mesh_nodes = [x for x in nodes if "mesh" in x and "skin" in x]
    if len(mesh_nodes) != 1:
        raise ValueError("expected one skinned V15 mesh")
    node = mesh_nodes[0]
    if any(k in node for k in ("translation","rotation","scale","matrix")):
        raise ValueError("nonidentity skinned mesh transform")
    names = tuple(nodes[i]["name"] for i in doc["skins"][node["skin"]]["joints"])
    if bones_csv is None:
        pos,parents=inverse_bind_rest(glb)
        rest=np.array([pos[n] for n in names]);parent_names=tuple(parents[n] for n in names)
    else:
        with Path(bones_csv).open(encoding="utf-8-sig",newline="") as f:rows={r["name"]:r for r in csv.DictReader(f)}
        if len(set(names)) != len(names) or not all(n in rows for n in names):raise ValueError("GLB/UE reference joint mismatch")
        rest=np.array([[float(rows[n][axis+"_cm"]) for axis in "xyz"] for n in names]);parent_names=tuple(rows[n]["parent"] for n in names)
        if any(abs(float(rows[n][k])-1)>1e-3 for n in names for k in ("sx","sy","sz")):raise ValueError("unexpected UE reference joint scale")
    if not np.isfinite(rest).all():raise ValueError("unexpected UE reference joint position")
    verts,joints,weights,tris,materials = [],[],[],[],[]
    offset = 0
    for p in doc["meshes"][node["mesh"]]["primitives"]:
        if p.get("mode",4) != 4:
            raise ValueError("nontriangle V15 primitive")
        att = p["attributes"]
        if "JOINTS_1" in att or "WEIGHTS_1" in att:
            raise ValueError("additional V15 influences unsupported")
        pos = _accessor(doc,data,att["POSITION"]).astype(float)
        # Actual UE imported bone coordinates: GLB right-hand vertices and UE
        # hand_R both map to negative Y; do not mirror skin alone.
        verts.append(pos[:,[0,2,1]]*np.array([100.,100.,100.]))
        j = _accessor(doc,data,att["JOINTS_0"]).astype(np.int64)
        w = _accessor(doc,data,att["WEIGHTS_0"]).astype(float)
        if j.shape != w.shape or j.shape != (len(pos),4) or np.any(j>=len(names)):
            raise ValueError("invalid V15 joint influence data")
        if not np.isfinite(w).all() or np.any(w<0) or not np.allclose(w.sum(1),1,atol=1e-4):
            raise ValueError("invalid V15 weight sums")
        joints.append(j);weights.append(w)
        ids = (_accessor(doc,data,p["indices"]).reshape(-1) if "indices" in p
               else np.arange(len(pos))).astype(np.int64)
        if np.any(ids<0) or np.any(ids>=len(pos)):
            raise ValueError("invalid triangle indices")
        # UE reflection reverses winding. Preserve the outward face normal.
        tris.append(ids.reshape(-1,3)[:,[0,2,1]]+offset)
        materials.append(np.full(len(ids)//3,p.get("material",-1),dtype=np.int32))
        offset += len(pos)
    model = SkinModel(np.concatenate(verts),np.concatenate(tris),np.concatenate(joints),
                      np.concatenate(weights),names,rest,parent_names,
                      np.concatenate(materials))
    # V15 actual UE import proof: paired strongly weighted limb vertices and
    # UE joint positions must lie on the same side. A mirror mismatch yields
    # plausible joint angles but invalid deformed clearance/collision results.
    for name in ("hand_R","hand_L","foot_R","foot_L"):
        i = names.index(name)
        mask = ((model.joints==i)*model.weights).sum(axis=1) > .8
        if not mask.any():
            raise ValueError("missing strong V15 limb weights: "+name)
        centroid = model.vertices[mask].mean(axis=0)
        if np.sign(centroid[1]) != np.sign(rest[i,1]) or abs(centroid[1]-rest[i,1])>5.:
            raise ValueError("GLB/UE limb side mismatch: "+name)
    return model


def deform_skin(model,poses):
    """Linear blend skinning with fixed authored weights and component deltas."""
    rots = np.repeat(np.eye(3)[None,:,:],len(model.names),axis=0)
    coords = model.rest_positions.copy()
    idx = {name:i for i,name in enumerate(model.names)}
    for name,(rot,pos) in poses.items():
        i = idx[name]
        rots[i] = rot
        coords[i] = pos
    if not np.isfinite(rots).all() or not np.isfinite(coords).all():
        raise ValueError("nonfinite pose")
    # R maps the UE rest-relative offset to the posed component frame.
    j = model.joints
    off = model.vertices[:,None,:]-model.rest_positions[j]
    moved = np.einsum("nkij,nkj->nki",rots[j],off)+coords[j]
    return np.einsum("nk,nki->ni",model.weights,moved)


def _edges_cross(a,b,eps):
    """Vectorized noncoplanar segment-triangle intersection, either direction."""
    e1=b[:,1]-b[:,0];e2=b[:,2]-b[:,0]
    found=np.zeros(len(a),dtype=bool)
    for i in range(3):
        p=a[:,i];d=a[:,(i+1)%3]-p
        h=np.cross(d,e2);det=np.einsum("ij,ij->i",e1,h)
        ok=np.abs(det)>eps
        inv=np.divide(1.,det,out=np.zeros_like(det),where=ok)
        s=p-b[:,0];u=np.einsum("ij,ij->i",s,h)*inv
        q=np.cross(s,e1);v=np.einsum("ij,ij->i",d,q)*inv
        t=np.einsum("ij,ij->i",e2,q)*inv
        found |= ok & (u>=-eps) & (v>=-eps) & (u+v<=1+eps) & (t>eps) & (t<1-eps)
    return found


class TriangleHash:
    """Spatial hash for AABB-filtered triangle-pair crossings and vertical rays."""
    def __init__(self,triangles,cell=5.):
        self.triangles=np.asarray(triangles,dtype=float).reshape(-1,3,3)
        self.cell=float(cell)
        if self.cell<=0 or not np.isfinite(self.triangles).all():
            raise ValueError("invalid triangles/spatial cell")
        self.lo=self.triangles.min(axis=1);self.hi=self.triangles.max(axis=1)
        self.grid=defaultdict(list)
        self.xy=defaultdict(list)
        self.large=[];self.large_xy=[]
        for i,(lo,hi) in enumerate(zip(self.lo,self.hi)):
            a,b=self._range(lo,hi)
            width=b-a+1
            if int(np.prod(width))>4096:self.large.append(i)
            else:
                for c in self._cells(a,b):self.grid[c].append(i)
            if int(np.prod(width[:2]))>4096:self.large_xy.append(i)
            else:
                for c in self._cells(a[:2],b[:2]):self.xy[c].append(i)

    def _range(self,lo,hi):
        return np.floor(np.asarray(lo)/self.cell).astype(int),np.floor(np.asarray(hi)/self.cell).astype(int)

    @staticmethod
    def _cells(a,b):
        return itertools.product(*(range(x,y+1) for x,y in zip(a,b)))

    def query(self,lo,hi):
        """AABB overlapping triangle indices."""
        a,b=self._range(lo,hi)
        if int(np.prod(b-a+1))>4096:
            ids=np.arange(len(self.triangles))
        else:
            found=set(self.large)
            for c in self._cells(a,b):found.update(self.grid.get(c,()))
            ids=np.array(sorted(found),dtype=int)
        return ids[np.all(self.hi[ids]>=lo,axis=1)&np.all(self.lo[ids]<=hi,axis=1)]

    def intersection_pairs(self,query_triangles,eps=1e-9):
        """Kx2 (query index, indexed triangle index) exact crossing pairs."""
        q=np.asarray(query_triangles,dtype=float).reshape(-1,3,3)
        blocks=[];aidx=[];bidx=[]
        def flush():
            if not aidx:return
            a=np.asarray(aidx,dtype=int);b=np.asarray(bidx,dtype=int)
            x=q[a];y=self.triangles[b]
            hit=_edges_cross(x,y,eps)|_edges_cross(y,x,eps)
            blocks.append(np.column_stack((a[hit],b[hit])))
            aidx.clear();bidx.clear()
        for i,(lo,hi) in enumerate(zip(q.min(1),q.max(1))):
            ids=self.query(lo,hi)
            if len(ids):
                aidx.extend([i]*len(ids));bidx.extend(ids.tolist())
            if len(aidx)>=32768:flush()
        flush()
        return np.concatenate(blocks) if blocks else np.empty((0,2),dtype=int)

    def intersects(self,query_triangles):
        return len(self.intersection_pairs(query_triangles))>0

    def vertical_hits(self,x,y,eps=1e-8):
        """All projected triangle intersections sorted by Z (may be duplicates)."""
        key=tuple(np.floor(np.array([x,y])/self.cell).astype(int))
        ids=np.array(sorted(set(self.xy.get(key,()))|set(self.large_xy)),dtype=int)
        if not len(ids):return np.empty(0)
        t=self.triangles[ids]
        a=t[:,0];u=t[:,1]-a;v=t[:,2]-a
        det=u[:,0]*v[:,1]-u[:,1]*v[:,0]
        valid=np.abs(det)>eps
        inv=np.divide(1.,det,out=np.zeros_like(det),where=valid)
        dx=x-a[:,0];dy=y-a[:,1]
        b=(dx*v[:,1]-dy*v[:,0])*inv
        c=(u[:,0]*dy-u[:,1]*dx)*inv
        valid &= (b>=-eps)&(c>=-eps)&(b+c<=1+eps)
        return np.sort((a[:,2]+b*u[:,2]+c*v[:,2])[valid])

    def vertical_height(self,x,y,which="top",default=np.nan):
        hits=self.vertical_hits(x,y)
        if which not in ("top","bottom"):raise ValueError("which must be top or bottom")
        return (hits[-1] if which=="top" else hits[0]) if len(hits) else default


def _selftest():
    # Analytic fixture: two stacked triangles, a proper crossing, a disjoint
    # face and a coplanar contact. Test no actual vehicle files.
    tri=np.array([[[-2.,-2.,0.],[2.,-2.,0.],[0.,2.,0.]],
                  [[-2.,-2.,4.],[2.,-2.,4.],[0.,2.,4.]]])
    h=TriangleHash(tri)
    np.testing.assert_allclose(h.vertical_hits(0.,0.),[0.,4.])
    assert h.vertical_height(0.,0.,"bottom")==0
    assert h.vertical_height(0.,0.,"top")==4
    q=np.array([[[0.,0.,-1.],[0.,0.,1.],[1.,0.,1.]],tri[0],tri[0]+10])
    np.testing.assert_array_equal(h.intersection_pairs(q),[[0,0]])
    model=SkinModel(np.array([[2.,1.,0.]]),np.empty((0,3),int),np.array([[0,0,0,0]]),
                    np.array([[1.,0.,0.,0.]]),("a",),np.array([[1.,1.,0.]]),("",),np.empty(0))
    np.testing.assert_allclose(deform_skin(model,{}),model.vertices)
    np.testing.assert_allclose(deform_skin(model,{"a":(np.array([[0,-1,0],[1,0,0],[0,0,1]]),
                                   np.array([4.,5.,6.]))}),[[4.,6.,6.]])
    print("road_v2_geometry synthetic fixture PASS")


if __name__=="__main__":
    _selftest()
