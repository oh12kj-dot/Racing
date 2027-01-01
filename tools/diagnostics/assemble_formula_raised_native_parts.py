"""Exact source-node package for explicit raised AX26 visual preview only."""
import argparse, collections, hashlib, json, struct
from pathlib import Path
import numpy as np
from inspect_formula_raised_origin import read, fnv


def ring_order(p):
    # All measured cowl rings use same centered .55 superellipse.
    center = 0.5*(p[:,2].max()+p[:,2].min())
    y = p[:,1]/max(abs(p[:,1]))
    z = (p[:,2]-center)/max(abs(p[:,2]-center))
    a = np.mod(np.arctan2(np.sign(z)*abs(z)**(1/.55), np.sign(y)*abs(y)**(1/.55)), 2*np.pi)
    a[np.isclose(a,2*np.pi,atol=1e-10)]=0
    k=np.argsort(a)
    return p[k],a[k]


def join_cowl(tris, raw_ring):
    # Exact last original 32-node ring at x158. Keep every earlier new
    # source panel except old final 48->48 strip. Fill angular zipper.
    before=np.max(tris[...,0][tris[...,0]<158-1e-8])
    a,aa=ring_order(np.unique(tris.reshape(-1,3)[tris.reshape(-1,3)[:,0]==before],axis=0))
    b,bb=ring_order(raw_ring)
    assert len(a)==48 and len(b)==32
    i=j=0; out=[]
    while i<len(a) or j<len(b):
        ia=(i+1)%len(a); jb=(j+1)%len(b)
        na=aa[ia] if i+1<len(a) else 2*np.pi
        nb=bb[jb] if j+1<len(b) else 2*np.pi
        if i<len(a) and (j==len(b) or na<=nb):
            out.append([a[i%len(a)],a[ia],b[j%len(b)]]);i+=1
        else:
            out.append([b[j%len(b)],a[i%len(a)],b[jb]]);j+=1
    # Exact boundary points on both source rings, not an invented shell.
    assert len(out)==80
    old=tris[np.max(tris[...,0],axis=1)<158-1e-8]
    return np.concatenate([old,np.asarray(out)]), np.asarray(out)


def orient(name, vertices, faces):
    t=vertices[faces]; cross=np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0])
    if name.startswith("rail_"):
        # UE front-face convention negative cross. Outer away from cabin,
        # inner toward it; source grid has independent mirrored sides.
        want=np.sign(t[:,:,1].mean(1))*(1 if name=="rail_outer" else -1)
        reverse=cross[:,1]*want>0
    elif name in ("cowl_outer","cowl_inner"):
        # Original angular loop: standard triangle cross radial out/ inward.
        reverse=np.ones(len(faces),bool)
    elif name=="cowl_rear_rim" or name.startswith("intake_x37_bridge_"):
        reverse=cross[:,0]<0
    else:
        # Source closed shells: orient winding coherently along shared edges,
        # then outward using signed volume. UE uses opposite of conventional.
        edges=collections.defaultdict(list)
        for i,f in enumerate(faces):
            for a,b in zip(f,np.roll(f,-1)):
                if a==b:continue
                edges[min(a,b),max(a,b)].append((i,a<b))
        adj=collections.defaultdict(list)
        for rows in edges.values():
            if len(rows)==2:
                (i,a),(j,b)=rows
                adj[i].append((j,a==b));adj[j].append((i,a==b))
        reverse=np.zeros(len(faces),bool); seen=np.zeros(len(faces),bool)
        for i in range(len(faces)):
            if seen[i]:continue
            stack=[i]; seen[i]=True; comp=[]
            while stack:
                j=stack.pop();comp.append(j)
                for k,flip in adj[j]:
                    if not seen[k]:
                        seen[k]=True;reverse[k]=reverse[j]^flip;stack.append(k)
            comp=np.array(comp,dtype=int)
            sign=np.where(reverse[comp],-1,1)
            volume=(np.einsum("ij,ij->i",t[comp,0],np.cross(t[comp,1],t[comp,2]))*sign).sum()/6
            # Conventional positive volume = outward; UE wants negative.
            if volume>0:reverse[comp]=~reverse[comp]
    result=faces.copy();result[reverse]=result[reverse][:,[0,2,1]]
    assert np.array_equal(np.sort(result,axis=1),np.sort(faces,axis=1))
    return result, int(reverse.sum())


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("root",type=Path)
    p.add_argument("--closure",action="store_true",help="append independently proved intake seam and column")
    p.add_argument("--rail-terminal",action="store_true",help="include specifically approved minimal terminal rail closure in closure package")
    p.add_argument("--pressure-union",action="store_true",help="separate single-channel pressure geometry")
    args=p.parse_args();z=args.root
    assert not args.pressure_union or (args.closure and args.rail_terminal)
    assert not args.rail_terminal or args.closure
    src=z/"cc0-ax26-photo-higher-open-corridor-uncapped-diagnostic.npz"
    seat=z/"cc0-ax26-photo-higher-seat-tapered-diagnostic.npz"
    pedal=z/"cc0-ax26-raised-pedal-mounted-diagnostic.npz"
    origin=z/"runtime-cc0-formula-raised-origin-neutral/formula-cc0-raised-origin-qa.bin"
    m,meshes=read(origin)
    v,i=meshes[0];r=next(x for x in m["ranges"] if x["role"]=="NoseHull")
    q=v["p"][i[r["first_index"]:r["first_index"]+r["index_count"]]]
    rr=np.unique(q[abs(q[:,0]-158)<1e-8],axis=0)
    a,b,c=np.load(src),np.load(seat),np.load(pedal)
    source_files=[src,seat,pedal,origin]
    cowl,zipper=join_cowl(a["cowl_outer"],rr)
    rail_blend={}
    if args.rail_terminal:
        q=z/"cc0-ax26-raised-rail-terminal-local-diagnostic.npz";blend=np.load(q);source_files.append(q)
        for k in ("rail_outer","rail_inner"):rail_blend[k]=np.concatenate([blend[k+"_R"],blend[k+"_L"]])
    foam=b["foam"]
    if args.pressure_union:
        q=z/"cc0-ax26-raised-gas-pressure-union-local-diagnostic.npz";pressure=np.load(q);source_files.append(q)
        rail_blend["rail_inner"]=np.concatenate([blend["rail_inner_R"],pressure["rail_inner_L"]])
        foam=pressure["foam"]
    pieces=[(k,cowl if k=="cowl_outer" else rail_blend.get(k,a[k]),"paint" if k in ("rail_outer","cowl_outer") else "carbon") for k in ("rail_outer","rail_inner","cowl_outer","cowl_inner","cowl_rear_rim","halo","pillar")]
    pieces += [("seat_"+k,foam if k=="foam" else b[k],{"foam":"foam","shell":"carbon","support":"outsert"}[k])for k in ("foam","shell","support")]
    pieces += [(k,c[k],"pedal_metal_or_pad")for k in c.files]
    if args.closure:
        seam=z/"cc0-ax26-raised-intake-x37-seam-diagnostic.npz";column=z/"cc0-ax26-raised-column-mount-diagnostic.npz"
        source_files +=[seam,column]
        x,y=np.load(seam),np.load(column)
        pieces +=[(k,x[k],"carbon") for k in ("intake_x37_bridge_R","intake_x37_bridge_L")]
        pieces +=[(k,y[k],"carbon" if k=="column_shaft" else "outsert") for k in ("column_shaft","column_bearing","column_stay_R","column_stay_L")]
    data=bytearray(struct.pack("<III",0x52304346,1,len(pieces)));specs=[]
    for k,tris,mat in pieces:
        vertices,ix=np.unique(tris.reshape(-1,3),axis=0,return_inverse=True)
        assert np.array_equal(vertices[ix].reshape(tris.shape),tris)
        faces,flips=orient(k,vertices,ix.reshape(-1,3))
        payload=vertices.astype("<f8").tobytes()+faces.astype("<u4").tobytes()
        name=k.encode();f=fnv(payload)
        data+=struct.pack("<IIIQ",len(name),len(vertices),faces.size,f)+name+payload
        specs.append(dict(name=k,vertices=len(vertices),indices=faces.size,fnv=f"{f:016x}",material=mat,faces=len(faces),winding_flips=flips))
    suffix="-closure" if args.closure else ""
    if args.rail_terminal:suffix+="-rail-terminal"
    if args.pressure_union:suffix+="-pressure-union"
    out=z/f"formula-raised-neutral-parametric-parts{suffix}.fc0r";out.write_bytes(data)
    # New package does not overwrite original evidence or source geometry.
    np.save(z/f"formula-raised-neutral-cowl-zipper{suffix}.npy",zipper)
    meta=dict(path=out.name,sha256=hashlib.sha256(data).hexdigest(),fnv=f"{fnv(data):016x}",bytes=len(data),parts=specs,source_files={x.name:hashlib.sha256(x.read_bytes()).hexdigest() for x in source_files},zipper_triangles=len(zipper),limitation="Source-owned measured indexed fixed smooth components, raw source only for exact terminal seam. No complete vehicle triangle dump. Preview only.")
    (z/f"formula-raised-neutral-parametric-parts{suffix}.json").write_text(json.dumps(meta,indent=2))
    print(json.dumps(meta,indent=2))


if __name__=="__main__":
    main()
