"""Write a single measured driver candidate GLB, retaining authored gear material.

Input must be explicitly validated by the geometry/binding pipeline; this
exporter is not a fit/physical/visual approval. Coordinates UE X,Y,Z cm,
outward face winding, glTF UV corner convention. Re-mapped full 50-joint local
matrices and inverse binds, with source gear image pixels retained verbatim.
The new suit uses original self-authored tile images; no old UV-dependent
baked suit details are copied to the CC0 asset.
"""
from __future__ import annotations
import argparse, copy, hashlib, json, struct
from pathlib import Path
import numpy as np
from scipy.spatial.transform import Rotation
from replace_driver_glove import read

def suit_tile_uv(v,f,u,m):
    """Uniform scale per original UV island; keep seam identity/orientation.

    0.8 cm per 128 px tile (16 repeating self-authored yarn periods =
    0.5 mm per repeat) is a garment material design estimate, not OEM
    textile CAD. Old equipment UVs remain byte-identical.
    """
    ids=np.flatnonzero(np.isin(m,[0,1])); u=u.copy()
    parent={int(i):int(i) for i in ids}; edges={}
    def root(i):
        while parent[i]!=i:
            parent[i]=parent[parent[i]];i=parent[i]
        return i
    for i in ids:
        # Mesh edge + exact corner UV means UV seams are not joined.
        corner=[(int(a),*map(float,b)) for a,b in zip(f[i],u[i])]
        for a,b in zip(corner,corner[1:]+corner[:1]):
            key=tuple(sorted((a,b)));prev=edges.setdefault(key,int(i))
            parent[root(int(i))]=root(prev)
    sets={}
    for i in ids:sets.setdefault(root(int(i)),[]).append(i)
    report=[]
    for island in sets.values():
        i=np.array(island)
        p=v[f[i]];t=u[i].astype(float)
        a=.5*np.linalg.norm(np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0]),axis=1)
        s=t[:,1]-t[:,0];r=t[:,2]-t[:,0];b=.5*abs(s[:,0]*r[:,1]-s[:,1]*r[:,0])
        assert b.sum()>1e-12 and a.sum()>0.
        k=float(np.sqrt(a.sum()/b.sum())/.8)
        centroid=t.reshape(-1,2).mean(0)
        u[i]=(t-centroid)*k
        report.append(dict(faces=len(i),area_cm2=float(a.sum()),old_uv_area=float(b.sum()),scale=k,
                           target_tile_cm=.8,zero_uv_triangles=int((b<=1e-12).sum())))
    return u,report
def export(candidate, source, out, proof, material_specs=()):
    z=np.load(candidate,allow_pickle=False); d0,b0=read(source)
    v=z['vertices']; f=z['triangles']; j=z['joints']; w=z['weights']; u=z['triangle_uv']; m=z['materials']
    names=tuple(z['names'].tolist()); parents=tuple(z['parent_names'].tolist()); pos=z['rest_positions']; axes=z['canonical_component_axes']
    morph=z['morph_positions'] if 'morph_positions' in z.files else np.empty((0,len(v),3))
    morph_names=tuple(z['morph_names'].tolist()) if len(morph) else ()
    assert morph.shape==(len(morph_names),len(v),3) and np.isfinite(morph).all()
    assert len(names)==50 and len(set(names))==50 and parents.count('')==1
    assert v.shape==(len(v),3) and f.shape==(len(f),3) and f.size>0 and f.min()>=0 and f.max()<len(v)
    assert j.shape==w.shape==(len(v),4) and j.min()>=0 and j.max()<50
    assert u.shape==(len(f),3,2) and m.shape==(len(f),) and m.min()>=0 and m.max()<8
    assert all(np.isfinite(a).all() for a in (v,w,u,pos,axes)) and np.all(w>=0) and np.max(abs(w.sum(1)-1))<1e-5
    assert pos.shape==(50,3) and axes.shape==(50,3,3)
    assert np.max(abs(axes@axes.transpose(0,2,1)-np.eye(3)))<1e-5 and np.min(np.linalg.det(axes))>.99999
    # Source geometry outward orientation must be valid. Winding flips under
    # the UE -> glTF reflection, matching existing actual UE import.
    C=np.array([[1.,0.,0.],[0.,0.,1.],[0.,1.,0.]])
    vg=v@C.T*.01
    fn=np.cross(v[f[:,1]]-v[f[:,0]],v[f[:,2]]-v[f[:,0]])
    zero=np.linalg.norm(fn,axis=1)<=1e-10
    # Old Helmet_Trim has 32 exactly collinear zero-area triangles. They
    # contain no geometric surface; report and omit only that known type.
    # Degenerate suit, glove, boots or other geometry fail closed.
    assert np.all(m[zero]==2) and np.all(np.linalg.norm(fn[zero],axis=1)==0.)
    omitted=np.flatnonzero(zero).tolist(); f=f[~zero]; u=u[~zero]; m=m[~zero]; fn=fn[~zero]
    assert len(f)>0
    vn=np.zeros_like(v)
    for k in range(3): np.add.at(vn,f[:,k],fn)
    used=np.unique(f); assert np.min(np.linalg.norm(vn[used],axis=1))>1e-10
    vn[used]/=np.linalg.norm(vn[used],axis=1)[:,None]
    vn=vn@C.T
    d={k:copy.deepcopy(d0[k]) for k in ('materials','textures','images','samplers','extensionsUsed') if k in d0}
    d.update(asset=dict(version='2.0',generator='Racing single measured adult export'),scene=0,scenes=[],nodes=[],meshes=[],skins=[],accessors=[],bufferViews=[],buffers=[])
    b=bytearray()
    def append_view(data,target=None):
        while len(b)%4:b.append(0)
        vv=dict(buffer=0,byteOffset=len(b),byteLength=len(data))
        if target:vv['target']=target
        d['bufferViews'].append(vv);b.extend(data);return len(d['bufferViews'])-1
    def acc(a,kind,ctype,target=None,limits=False):
        a=np.ascontiguousarray(a); x=dict(bufferView=append_view(a.tobytes(),target),componentType=ctype,count=len(a),type=kind)
        if limits:x.update(min=a.min(0).tolist(),max=a.max(0).tolist())
        d['accessors'].append(x);return len(d['accessors'])-1
    # Copy image buffers exactly; no dead old geometry buffers in the result.
    for image in d['images']:
        old=d0['bufferViews'][image['bufferView']];start=old.get('byteOffset',0)
        image['bufferView']=append_view(b0[start:start+old['byteLength']])
    # Official source's UV layout differs from old suit unwrap. Use our own
    # periodic tile color/normal images, not prior model-specific baked seams.
    lookup={a['name']:i for i,a in enumerate(d['images'])}
    def tex(name):
        im=lookup[name]
        return next(i for i,t in enumerate(d['textures']) if t['source']==im)
    for k,base in [(0,'Graphite_Aramid'),(1,'Scarlet_Aramid')]:
        a=d['materials'][k];a['normalTexture']['index']=tex(base+'_fabric_normal')
        a['normalTexture']['scale']=.65
        a['pbrMetallicRoughness']['baseColorTexture']['index']=tex(base+'_woven')
        a['doubleSided']=False
    material_sources=[]
    for spec in material_specs:
        cfg=json.loads(spec.read_text())
        for key,x in cfg.items():
            if not isinstance(x,dict):continue
            mid=x.get('material_id',int(key[8:]) if key.startswith('material') and key[8:].isdigit() else None)
            if mid is None:continue
            mid=int(mid);assert mid in (2,4,5,6,7)
            mat=d['materials'][mid];mat.pop('normalTexture',None);mat.pop('occlusionTexture',None);mat.pop('extensions',None)
            pbr={k:x[k]for k in ('baseColorFactor','roughnessFactor','metallicFactor')if k in x}
            if 'baseColorTexture'in x:
                path=(spec.parent/x['baseColorTexture']).resolve();assert path.is_relative_to(spec.parent.resolve()) and path.suffix.lower()=='.png'
                raw=path.read_bytes();assert raw[:8]==b'\x89PNG\r\n\x1a\n'
                ii=len(d['images']);d['images'].append(dict(bufferView=append_view(raw),mimeType='image/png',name=path.stem))
                jj=len(d['textures']);d['textures'].append(dict(source=ii,sampler=0));pbr['baseColorTexture']=dict(index=jj)
                material_sources.append(dict(id=mid,image_sha256=hashlib.sha256(raw).hexdigest(),image=path.name))
            mat['pbrMetallicRoughness']=pbr
            if 'clearcoatFactor'in x:
                d.setdefault('extensionsUsed',[])
                if 'KHR_materials_clearcoat' not in d['extensionsUsed']:d['extensionsUsed'].append('KHR_materials_clearcoat')
                mat['extensions']={'KHR_materials_clearcoat':{k:x[k]for k in ('clearcoatFactor','clearcoatRoughnessFactor')if k in x}}
            material_sources.append(dict(id=mid,spec_sha256=hashlib.sha256(spec.read_bytes()).hexdigest(),spec=spec.name))
    u,garment_uv_density=suit_tile_uv(v,f,u,m)
    # Component axes are absolute in the proven UE canonical body frame.
    G=np.zeros((50,4,4));G[:,3,3]=1.;G[:,:3,:3]=C@axes@C.T;G[:,:3,3]=pos@C.T*.01
    byname={s:i for i,s in enumerate(names)}
    for i,(name,parent) in enumerate(zip(names,parents)):
        local=G[i] if not parent else np.linalg.solve(G[byname[parent]],G[i])
        d['nodes'].append(dict(name=name,rotation=Rotation.from_matrix(local[:3,:3]).as_quat().tolist(),
                               translation=local[:3,3].tolist()))
    for i,parent in enumerate(parents):
        if parent:d['nodes'][byname[parent]].setdefault('children',[]).append(i)
    root=parents.index('')
    # Matrix accessor in glTF column-major order, inverse bind in mesh space.
    ib=acc(np.linalg.inv(G).transpose(0,2,1).reshape(50,16).astype('<f4'),'MAT4',5126)
    d['skins']=[dict(name='DriverRig',joints=list(range(50)),skeleton=root,inverseBindMatrices=ib)]
    prim=[]
    for mat in np.unique(m):
        idx=np.flatnonzero(m==mat)
        ff=f[idx][:,[0,2,1]]
        uu=u[idx][:,[0,2,1]].astype('<f4')
        # Stable vertex splits only at exact corner UV seams. Match the input
        # shared skin index across split UV copies, no nearest-palette rebind.
        corners=np.column_stack([ff.ravel(),uu.reshape(-1,2).astype('<f4').view('<u4')])
        rows,inv=np.unique(corners,axis=0,return_inverse=True)
        ids=rows[:,0].astype(np.int64); uv=rows[:,1:].astype('<u4').view('<f4')
        # Smooth only exact geometric duplicate seam vertices with similar
        # normals within one material; keep the real protective opening edges
        # and material boundaries hard. This changes shading, not geometry.
        vv=v[ids];nn=vn[ids].copy();_,wi=np.unique(np.round(vv,5),axis=0,return_inverse=True)
        for grp in np.unique(wi):
            ii=np.flatnonzero(wi==grp)
            if len(ii)<2:continue
            for i in ii:
                a=nn[ii][nn[ii]@vn[ids[i]]>.7071].sum(0);ln=np.linalg.norm(a)
                if ln>1.e-9:nn[i]=a/ln
        aa=dict(POSITION=acc(vg[ids].astype('<f4'),'VEC3',5126,34962,True),
                NORMAL=acc(nn.astype('<f4'),'VEC3',5126,34962),
                TEXCOORD_0=acc(uv,'VEC2',5126,34962),
                JOINTS_0=acc(j[ids].astype('u1'),'VEC4',5121,34962),
                WEIGHTS_0=acc(w[ids].astype('<f4'),'VEC4',5126,34962))
        pp=dict(attributes=aa,indices=acc(inv.astype('<u4'),'SCALAR',5125,34963),material=int(mat),mode=4)
        if morph_names:
            pp['targets']=[dict(POSITION=acc((q[ids]@C.T*.01).astype('<f4'),'VEC3',5126,34962,True)) for q in morph]
        prim.append(pp)
    d['meshes']=[dict(name='DriverAdult',primitives=prim)]
    if morph_names:
        d['meshes'][0]['weights']=[0.]*len(morph_names);d['meshes'][0]['extras']=dict(targetNames=list(morph_names))
    meshnode=len(d['nodes']);d['nodes'].append(dict(name='DriverAdult',mesh=0,skin=0))
    d['scenes']=[dict(nodes=[root,meshnode])]
    while len(b)%4:b.append(0)
    d['buffers']=[dict(byteLength=len(b))]
    js=json.dumps(d,separators=(',',':'),ensure_ascii=True).encode();js+=b' '*((-len(js))%4)
    raw=struct.pack('<4sII',b'glTF',2,12+8+len(js)+8+len(b))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(b),b'BIN\0')+b
    out.write_bytes(raw)
    sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
    report=dict(candidate_sha256=sha(candidate),materials_source_sha256=sha(source),output_sha256=sha(out),
                input_vertices=len(v),input_faces=len(f)+len(omitted),export_faces=len(f),omitted_exact_zero_area_helmet_trim_faces=omitted,export_vertices=sum(d['accessors'][p['attributes']['POSITION']]['count'] for p in prim),
                bones=50,morph_names=list(morph_names),morph_default_weights_zero=True,revised_gear_material_sources=material_sources,garment_uv_density=garment_uv_density,gear_source_image_bytes_preserved=True,source_suit_baked_texture_reused=False,
                limitation='Exporter only; exact imported component transforms, body/controls, LOD and runtime confirmation remain separate.')
    proof.write_text(json.dumps(report,indent=2),encoding='utf8');print(json.dumps(report))

def main():
    ap=argparse.ArgumentParser();ap.add_argument('candidate',type=Path);ap.add_argument('material_source',type=Path);ap.add_argument('output',type=Path);ap.add_argument('proof',type=Path);ap.add_argument('--material-spec',type=Path,action='append',default=[]);a=ap.parse_args()
    project=Path(__file__).resolve().parents[2]
    assert all(q.resolve().is_relative_to(project) for q in (a.candidate,a.material_source,a.output,a.proof,*a.material_spec))
    assert not a.output.exists() and not a.proof.exists()
    export(a.candidate,a.material_source,a.output,a.proof,a.material_spec)
if __name__=='__main__':
    main()
