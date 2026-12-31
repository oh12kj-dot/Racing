"""Rebind reduced Blender geometry to the exact ORIGINAL GLB skeleton/material.
Only the new vertex/index accessors change; no new reference bone transforms.
"""
from pathlib import Path
import sys,struct,json,copy,hashlib
import numpy as np
from scipy.spatial.transform import Rotation

from replace_driver_glove import read
COMP={5121:'u1',5123:'<u2',5125:'<u4',5126:'<f4'}
SIZE={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}

def accessor(d,blob,i):
    a=d['accessors'][i];v=d['bufferViews'][a['bufferView']]
    if 'sparse'in a or v['buffer']!=0:raise ValueError('nonlocal/sparse')
    dt=np.dtype(COMP[a['componentType']]);n=SIZE[a['type']];step=dt.itemsize*n
    off=v.get('byteOffset',0)+a.get('byteOffset',0);stride=v.get('byteStride',step)
    return np.ndarray((a['count'],n),dtype=dt,buffer=blob,offset=off,strides=(stride,dt.itemsize)).copy()

def transforms(d):
    parents={}
    for i,n in enumerate(d['nodes']):
        for c in n.get('children',[]):parents[c]=i
    mats={}
    def visit(i):
        if i in mats:return mats[i]
        n=d['nodes'][i]
        if 'matrix'in n:M=np.array(n['matrix']).reshape(4,4).T
        else:
            M=np.eye(4);M[:3,:3]=Rotation.from_quat(n.get('rotation',[0,0,0,1])).as_matrix()@np.diag(n.get('scale',[1,1,1]));M[:3,3]=n.get('translation',[0,0,0])
        mats[i]=visit(parents[i])@M if i in parents else M
        return mats[i]
    for i in range(len(d['nodes'])):visit(i)
    return mats,parents

def merged(src,reduced,out):
    d,blob=read(src);g,raw=read(reduced)
    assert len(d['meshes'])==len(g['meshes'])==len(d['skins'])==len(g['skins'])==1
    orig=copy.deepcopy(d);old_names=[d['nodes'][i]['name'] for i in d['skins'][0]['joints']];new_names=[g['nodes'][i]['name']for i in g['skins'][0]['joints']]
    assert len(old_names)==50 and set(old_names)==set(new_names) and len(new_names)==50
    remap=np.array([old_names.index(n) for n in new_names],dtype=np.int64)
    W,P=transforms(d);V,Q=transforms(g);oi={d['nodes'][i]['name']:i for i in d['skins'][0]['joints']};ni={g['nodes'][i]['name']:i for i in g['skins'][0]['joints']}
    errors=[]
    for name,i in oi.items():
        j=ni[name];errors.append(float(np.linalg.norm(W[i][:3,3]-V[j][:3,3]))*100.)
        op=d['nodes'][P[i]]['name'] if i in P else None;np_=g['nodes'][Q[j]]['name'] if j in Q else None
        if op in oi or np_ in ni:
            if op!=np_:raise ValueError('parent changed '+name)
    if max(errors)>.005:raise ValueError(f'joint position drift {max(errors)}cm')
    om=next(i for i,n in enumerate(d['nodes'])if 'mesh'in n);nm=next(i for i,n in enumerate(g['nodes'])if 'mesh'in n)
    md=float(np.max(abs(W[om]-V[nm])))
    if md>1.e-5:raise ValueError(f'mesh transform changed {md}')
    buf=bytearray(blob);original_binary_prefix=len(buf)
    def append(a,val,target):
        aa=copy.deepcopy(a);aa.pop('byteOffset',None)
        aa.pop('min',None);aa.pop('max',None)
        aa['count']=len(val)
        if aa['type']=='VEC3' and aa['componentType']==5126 and target==34962:
            aa['min']=val.min(0).astype(float).tolist();aa['max']=val.max(0).astype(float).tolist()
        while len(buf)%4:buf.append(0)
        payload=np.ascontiguousarray(val).tobytes()
        d['bufferViews'].append({'buffer':0,'byteOffset':len(buf),'byteLength':len(payload),'target':target});buf.extend(payload)
        aa['bufferView']=len(d['bufferViews'])-1;d['accessors'].append(aa)
        return len(d['accessors'])-1
    mats={m['name']:i for i,m in enumerate(d['materials'])}
    prim=[];tris=0;stats={};weight_error=0.
    for q in g['meshes'][0]['primitives']:
        name=g['materials'][q['material']]['name'];assert name in mats
        attrs=q['attributes'];assert set(attrs)=={'POSITION','NORMAL','TEXCOORD_0','JOINTS_0','WEIGHTS_0'}
        a={k:accessor(g,raw,i) for k,i in attrs.items()}
        assert all(np.isfinite(v).all() for v in a.values())
        assert len(a['JOINTS_0'])==len(a['WEIGHTS_0'])==len(a['POSITION'])
        assert int(a['JOINTS_0'].max())<50
        a['JOINTS_0']=remap[a['JOINTS_0']].astype(a['JOINTS_0'].dtype)
        w=a['WEIGHTS_0'];ww=w.astype(float)
        if np.issubdtype(w.dtype,np.integer):ww/=np.iinfo(w.dtype).max
        err=float(np.max(abs(ww.sum(1)-1.)));weight_error=max(weight_error,err)
        if err>1.e-4 or ww.min()<0:raise ValueError('invalid weights')
        ix=accessor(g,raw,q['indices']);assert len(ix)%3==0 and int(ix.max())<len(a['POSITION'])
        newq={'material':mats[name],'mode':4,'attributes':{k:append(g['accessors'][attrs[k]],v,34962)for k,v in a.items()},'indices':append(g['accessors'][q['indices']],ix,34963)}
        prim.append(newq);tris+=len(ix)//3;stats[name]={'triangles':len(ix)//3,'vertices':len(a['POSITION'])}
    # Keep exact source material list and order of the surviving material
    # sections, not the Blender exporter order; Unreal LOD slots use names.
    order={q['material']:i for i,q in enumerate(orig['meshes'][0]['primitives'])};prim.sort(key=lambda q:order[q['material']]);d['meshes'][0]['primitives']=prim
    assert d['nodes']==orig['nodes'] and d['skins']==orig['skins'] and d['materials']==orig['materials'] and d['images']==orig['images'] and d['textures']==orig['textures'] and buf[:len(blob)]==blob
    while len(buf)%4:buf.append(0)
    d['buffers'][0]['byteLength']=len(buf);js=json.dumps(d,separators=(',',':'),ensure_ascii=True).encode();js+=b' '*((-len(js))%4)
    binary=struct.pack('<4sII',b'glTF',2,12+8+len(js)+8+len(buf))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(buf),b'BIN\0')+buf
    if out.exists():raise ValueError('would overwrite')
    out.write_bytes(binary)
    return {'output':str(out),'source_sha256':hashlib.sha256(src.read_bytes()).hexdigest(),'output_sha256':hashlib.sha256(binary).hexdigest(),
            'triangles':tris,'joints':50,'materials':stats,'joint_world_position_max_cm_before_rebind':max(errors),'mesh_world_matrix_delta':md,
            'max_weight_error':weight_error,'original_binary_prefix_bytes':original_binary_prefix,'exact_original_rig_material_images':True}

def main():
    p=Path(sys.argv[1]).resolve();root=Path(__file__).resolve().parents[2]
    if not p.is_relative_to(root/'target'):raise ValueError('target-only source proposal')
    r=json.loads((p/'blender-lod-summary.json').read_text());assert r['ok'];rows=[]
    for x in r['rows']:
        src=Path(x['source']).resolve();reduced=Path(x['raw_export']).resolve();out=p/(src.stem+f"-lod{x['level']}.glb")
        if not src.is_relative_to(root/'target') or not reduced.is_relative_to(p):raise ValueError('source outside target')
        y=merged(src,reduced,out)
        if y['triangles']>(10000 if x['level']==1 else 2000):raise ValueError('LOD budget')
        rows.append({**x,**y});print(out.name,y['triangles'],y['joint_world_position_max_cm_before_rebind'],flush=True)
    (p/'lod-source-proof.json').write_text(json.dumps({'ok':True,'rows':rows},indent=2))
if __name__=='__main__':main()
