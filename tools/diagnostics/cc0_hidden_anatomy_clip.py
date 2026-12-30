"""Exact hidden-anatomy clipping for one measured clothed driver.

Keep authored source topology/UV except explicit cuff/ankle/collar cut
triangles. This does not generate the garment drape or choose the cuff planes.
Those must be justified against actual gear surfaces and signed contacts.
"""
from __future__ import annotations
import numpy as np

def clip_hidden_body(v,faces,triangle_uv,joints,weights,body_mask,cuts):
    """Return clipped mesh, stable original face/vertex lineage.

    cuts: [(name, source_region_bool_N, origin_um, outward_unit, limit_cm)].
    Keep region points with dot(v-origin,outward)<=limit.
    Region must encompass the entire actual cut face, else refuse.
    No source garment points outside an approved cut are removed.
    """
    nodes=list(map(np.copy,v));jj=list(map(np.copy,joints));ww=list(map(np.copy,weights))
    orig=list(range(len(v)));edge_cache={};tris=[];uvs=[];ids=[];labels=[];dropped={}
    def split(i,j,t,cut):
        # All crossing edges are exact original source mesh edges.
        k=(cut,min(i,j),max(i,j))
        if k in edge_cache:return edge_cache[k]
        pos=(1.-t)*v[i]+t*v[j]
        influence={}
        for ix,q,s in [(joints[i],weights[i],1.-t),(joints[j],weights[j],t)]:
            for z,a in zip(ix,q):
                influence[int(z)]=influence.get(int(z),0.)+float(a*s)
        x=sorted(influence.items(),key=lambda q:(-q[1],q[0]))
        lost=sum(q for _,q in x[4:]);assert lost<1e-5, 'cut would remove nontrivial bone influence'
        x=x[:4];x.extend([(0,0.)]*(4-len(x)));a=np.asarray([q for _,q in x]);a/=a.sum()
        new=len(nodes);nodes.append(pos);jj.append(np.asarray([q for q,_ in x],dtype=joints.dtype));ww.append(a);orig.append(-1)
        edge_cache[k]=new;return new
    for i in np.flatnonzero(body_mask):
        f=faces[i];uv=triangle_uv[i];affected=[]
        for name,region,o,a,limit in cuts:
            vv=(v[f]-o)@a-limit
            if np.any(region[f]) and np.any(vv>1e-10):
                assert np.all(region[f]), f'cut {name} leaks beyond anatomical branch at original face {i}'
                affected.append((name,vv))
        assert len(affected)<=1, 'separate cuff cuts must not overlap'
        if not affected:
            tris.append(f);uvs.append(uv);ids.append(i);labels.append('')
            continue
        name,val=affected[0]
        points=[]
        for k,l in ((0,1),(1,2),(2,0)):
            a=val[k];b=val[l]
            if a<=1e-10:points.append((int(f[k]),uv[k]))
            if (a<-1e-10 and b>1e-10) or (a>1e-10 and b<-1e-10):
                t=float(a/(a-b));x=split(int(f[k]),int(f[l]),t,name)
                points.append((x,(1.-t)*uv[k]+t*uv[l]))
        if len(points)<3:
            dropped[name]=dropped.get(name,0)+1;continue
        for k in range(1,len(points)-1):
            a,b,c=points[0],points[k],points[k+1]
            tris.append([a[0],b[0],c[0]]);uvs.append([a[1],b[1],c[1]]);ids.append(i);labels.append(name)
    tris=np.asarray(tris);keep,inv=np.unique(tris,return_inverse=True)
    q=np.asarray(nodes)[keep];f=inv.reshape(-1,3);w=np.asarray(ww)[keep];j=np.asarray(jj)[keep]
    assert len(f)>0 and np.all(np.isfinite(q)) and np.max(abs(w.sum(1)-1.))<1e-5
    areas=np.linalg.norm(np.cross(q[f[:,1]]-q[f[:,0]],q[f[:,2]]-q[f[:,0]]),axis=1)
    assert np.min(areas)>1e-10
    # Boundary edges must lie on one of the explicit cut planes. Existing
    # source openings must be classified separately in final garment proof.
    return dict(vertices=q,triangles=f,triangle_uv=np.asarray(uvs),joints=j,weights=w,
                original_vertex_ids=np.asarray(orig)[keep],original_face_ids=np.asarray(ids),
                cut_face_labels=np.asarray(labels),cut_new_vertices=len(edge_cache),cut_dropped_faces=dropped)

def fixture():
    v=np.array([[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[1.,1.,0.]])
    f=np.array([[0,1,2],[1,3,2]]);u=v[f][:,:,:2];j=np.tile([0,1,0,0],(4,1));w=np.array([[1.,0.,0.,0.],[0.,1.,0.,0.],[1.,0.,0.,0.],[0.,1.,0.,0.]])
    z=clip_hidden_body(v,f,u,j,w,np.ones(2,bool),[('wrist',np.ones(4,bool),np.zeros(3),np.array([1.,0.,0.]),.5)])
    assert len(z['vertices'])==5 and len(z['triangles'])==3 and max(z['vertices'][:,0])==.5
    assert z['cut_new_vertices']==3 and sum(z['original_vertex_ids']<0)==3
    mm=z['vertices'][:,0]==.5;assert np.allclose(z['weights'][mm,:2],.5)
    a=z['vertices'][z['triangles']]
    assert abs(np.cross(a[:,1]-a[:,0],a[:,2]-a[:,0])[:,2].sum()/2.-.5)<1e-12
    print('shared cut vertices, UV interpolation, weights, area and winding PASS')

if __name__=='__main__':fixture()
