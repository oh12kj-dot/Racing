"""Create a true ankle entry opening from the measured suit cuff.

Old boot uppers are closed longitudinal lofts. Preserve exact heel/sole/toe
and every unaltered exterior face; clip only the proximal top aperture bounded
by actual cloth cross-section + 1.2mm construction ease, with an exact floor
height guard. This is a visual shoe, not manufacturer or safety certification.
"""
from pathlib import Path
import argparse,hashlib,json
import numpy as np
from scipy.spatial import ConvexHull
from road_v2_geometry import TriangleHash,SkinModel,deform_skin

def clip(poly,levels):
    if not len(poly):return []
    out=[];a=poly[-1];da=float(a@levels)
    for b in poly:
        db=float(b@levels)
        if (da<=0)!=(db<=0):
            x=da/(da-db);out.append(a+x*(b-a))
        if db<=0:out.append(b)
        a=b;da=db
    return out

def area(poly,T):
    if len(poly)<3:return 0.
    q=np.asarray(poly)@T
    return sum(np.linalg.norm(np.cross(q[k]-q[0],q[k+1]-q[0]))*.5 for k in range(1,len(q)-1))

def signature(x):
    return hashlib.sha256(x.read_bytes()).hexdigest()

def main():
    p=Path('target/driver-redesign-20261229/official-base-human-cc0')
    body=p/'official-male-clothed-body-first-v3-ankle-cuff-bind.npz'
    source=p/'helmet-corrected-gear-v3.npz'
    ap=argparse.ArgumentParser();ap.add_argument('--measured-contact-envelope',action='store_true');a=ap.parse_args()
    out=p/('official-male-gear-measured-open-boots-v3.npz' if a.measured_contact_envelope else 'official-male-gear-first-open-boots-v3.npz');proof=out.with_suffix('.json')
    assert not out.exists() and not proof.exists()
    z=np.load(body,allow_pickle=False);g=np.load(source,allow_pickle=False)
    V=g['vertices'];F=g['triangles'];M=g['materials'];N=g['names'];R=dict(zip(N,g['rest_positions']))
    assert np.array_equal(z['rest_positions'],g['rest_positions'])
    vertices=list(V);uv=list(g['uv']);joints=list(g['joints']);weights=list(g['weights']);sourcevid=list(g['original_source_vertex_ids']);canonicalvid=list(g['original_canonical_vertex_ids'])
    faces=[];mats=[];faceids=[];counts={};removed={};oneface={}
    windows={}
    for s in 'RL':
        name='foot_'+s;idx=tuple(N).index(name);o=R[name];A=(R['shin_'+s]-o);A/=np.linalg.norm(A)
        ids=np.unique(z['triangles'][z['cut_face_labels']=='ankle_'+s]);q=z['vertices'][ids]-o
        q=q[abs(q@A-2.5)<1e-7];assert len(q)>15
        if a.measured_contact_envelope:
            measured=json.loads((p/'cc0-boot-entry-measured-cuff-contact-envelope.json').read_text())[s]
            points=np.concatenate([q,np.asarray(measured['points'])])
            assert points[:,2].min()>=1.5 and points[:,0].max()<6 and points[:,0].min()>-5.2
        else:points=q
        h=ConvexHull(points[:,:2]);planes=h.equations;windows[s]=dict(cuff_ring_vertices=len(q),hull=points[h.vertices,:2].tolist(),minimum_local_height_cm=1.5,aperture_ease_cm=.12,measured_interface_points=len(points)-len(q))
        counts[s]=0;removed[s]=0.
        oneface[idx]=(s,o,planes)
    for i,(f,material) in enumerate(zip(F,M)):
        def keep():
            faces.append(f);mats.append(material);faceids.append(g['original_source_face_ids'][i])
        if material!=4:
            keep();continue
        js=g['joints'][f];ws=g['weights'][f];idx=int(js[0,np.argmax(ws[0])])
        assert idx in oneface and np.all((ws<1e-9)|(js==idx))
        s,o,H=oneface[idx];T=V[f]-o
        # Opening is the real fabric cuff projected onto the rigid boot.
        # No removal below +1.5cm ankle-local height (heel & sole guard).
        levels=[1.5-T[:,2]]+[T[:,:2]@a[:2]+a[2]-.12 for a in H]
        P=list(np.eye(3))
        for lev in levels:P=clip(P,lev)
        ar=area(P,T)
        if ar<1e-10:
            keep();continue
        counts[s]+=1;removed[s]+=ar
        parent=list(np.eye(3));parts=[]
        for lev in levels:
            outside=clip(parent,-lev)
            if area(outside,T)>1e-10:parts.append(outside)
            parent=clip(parent,lev)
        # Keep every visible outside piece with exact barycentric UV and
        # original source primitive/winding; generated UV seams stay explicit.
        for P in parts:
            new=[]
            for b in P:
                if max(b)>1.-1e-10:new.append(int(f[np.argmax(b)]));continue
                new.append(len(vertices));vertices.append(b@V[f]);uv.append(b@g['uv'][f])
                joints.append(np.array([idx,0,0,0]));weights.append(np.array([1.,0.,0.,0.]));sourcevid.append(-1);canonicalvid.append(-1)
            for k in range(1,len(new)-1):
                ff=[new[0],new[k],new[k+1]];q=np.asarray([vertices[x]for x in ff])
                if np.linalg.norm(np.cross(q[1]-q[0],q[2]-q[0]))>1e-9:
                    faces.append(ff);mats.append(4);faceids.append(g['original_source_face_ids'][i])
    A=np.asarray(vertices);F2=np.asarray(faces);M2=np.asarray(mats);J=np.asarray(joints);W=np.asarray(weights)
    assert all(counts[s]>0 for s in 'RL')
    # Every sole, visor, helmet and hand is exactly unchanged, including UVs.
    for k in set(M)-{4}:
        assert np.array_equal(F2[M2==k],F[M==k])
    # Exact same original upper vertices retained. No translational deformation.
    assert np.array_equal(A[:len(V)],V)
    data={k:g[k]for k in ('names','parent_names','rest_positions','canonical_component_axes')}
    data.update(vertices=A,triangles=F2,materials=M2,uv=np.asarray(uv),joints=J,weights=W,original_source_face_ids=np.asarray(faceids),original_source_vertex_ids=np.asarray(sourcevid),original_canonical_vertex_ids=np.asarray(canonicalvid))
    np.savez_compressed(out,**data)
    m=SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],tuple(z['names']),z['rest_positions'],tuple(z['parent_names']),z['materials'])
    gear=SkinModel(A,F2,J,W,tuple(N),g['rest_positions'],tuple(g['parent_names']),M2)
    obs={}
    for label,filename in [('neutral',None),('crest','cc0-crest-upper-neutral-final-v3-proof.json')]:
        if filename:
            raw=json.loads((p/filename).read_text());P={n:(np.asarray(a['rotation_from_reference']),np.asarray(a['position_cm']))for n,a in raw['pose'].items()};q=deform_skin(m,P);gp=deform_skin(gear,P)
        else:q=m.vertices;gp=gear.vertices
        T=q[m.triangles]
        obs[label]={}
        for k in (4,5):
            G=gp[F2[M2==k]];pairs=TriangleHash(G,3.).intersection_pairs(T)
            obs[label][str(k)]=len(pairs)
    pr=dict(body_sha256=signature(body),input_gear_sha256=signature(source),output_sha256=signature(out),clipped_source_boot_faces=counts,removed_surface_area_cm2=removed,windows=windows,
        untouched_non_boot_upper_faces_exact=True,original_vertices_exact=True,actual_cloth_crossings=obs,
        limitation='Candidate actual opening, not released. Physical rim/inner padding and final motion/body/vehicle gates remain.')
    proof.write_text(json.dumps(pr,indent=2));print(json.dumps(pr))
if __name__=='__main__':main()
