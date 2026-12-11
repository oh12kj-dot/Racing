"""Verify the actual exported body triangles do not seal the intended openings."""
from pathlib import Path
import json, struct, sys, numpy as np

def load_glb(path):
    with path.open('rb') as f:
        assert f.read(4)==b'glTF';f.read(8)
        size,tag=struct.unpack('<I4s',f.read(8)); doc=json.loads(f.read(size))
        size,tag=struct.unpack('<I4s',f.read(8)); data=f.read(size)
    def accessor(i):
        a=doc['accessors'][i];b=doc['bufferViews'][a['bufferView']]
        off=a.get('byteOffset',0)+b.get('byteOffset',0)
        dt={5126:'<f4',5125:'<u4',5123:'<u2'}[a['componentType']]
        n={'SCALAR':1,'VEC3':3}[a['type']]
        return np.frombuffer(data,dtype=dt,count=a['count']*n,offset=off).reshape(-1,n).copy()
    def mesh(name,slots=None):
        match=next(x for x in doc['meshes'] if x['name']==name+'_mesh')
        out=[]
        for x in match['primitives']:
            if slots and doc['materials'][x['material']]['name'] not in slots: continue
            pts=accessor(x['attributes']['POSITION'])
            assert 'indices' in x
            out.extend(pts[accessor(x['indices']).reshape(-1,3)])
        return np.array(out).astype(float)
    return mesh
def facing_depth(pts,o,axis,sign):
    a=pts[:,0,:]; E=pts[:,1,:]-a; F=pts[:,2,:]-a
    v=np.zeros(3);v[axis]=-sign
    h=np.cross(v,F); det=(E*h).sum(axis=1)
    mask=np.abs(det)>1e-8
    inv=np.divide(1.,det,out=np.zeros_like(det),where=mask)
    s=o-a; u=(s*h).sum(axis=1)*inv
    q=np.cross(s,E); w=(q*v).sum(axis=1)*inv
    t=(q*F).sum(axis=1)*inv
    good=mask&(u>0)&(w>0)&(u+w<1)&(t>=0)
    return t[good].min() if good.any() else np.inf
def check_openings(d):
    for n in ('crest','flare','ridge','mesa','ion'):
        reader=load_glb(d/f'gt_grid_{n}.glb')
        body=reader('body')
        print(n, 'extent:',np.round(body.reshape(-1,3).min(0),3),np.round(body.reshape(-1,3).max(0),3),flush=True)
        for part,ax,sgn in [('main_grille',0,1),('front_brake_duct',0,1),('bonnet_extractors',1,1),('fender_vents',1,1)]+([('rear_wheel_duct',0,-1)] if n in ('crest','mesa','ridge') else []):
            surf=reader(part+'_core')
            centers=surf.mean(axis=1)
            indices=np.linspace(0,len(centers)-1,min(31,len(centers))).astype(int)
            distances=[]
            for k in indices:
                t=centers[k].copy();t[ax]=5*sgn
                before=facing_depth(body,t,ax,sgn)
                expected=(t[ax]-centers[k][ax])*sgn
                distances.append(before>=expected-.015)
            print('  ',part,sum(distances),len(distances),flush=True)
            assert sum(distances)/len(distances)>=.85,(n,part,distances)


if __name__ == '__main__':
    check_openings(Path(sys.argv[1]).resolve())
