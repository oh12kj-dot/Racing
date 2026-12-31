"""One measured MC20 left glove-pad contact correction in a private V17 variant.
Original GLB bytes unchanged outside one POSITION triplet (0.8 mm indentation).
Derives correction from actual RFIT wheel rod8 face normals and calibrated
inverse hand rotation; preserves bones, topology, weights, materials, normals,
all nonhand vertices and the exact palm bounding dimensions. No runtime proof.
"""
from road_cross_section_transfer import *
from road_v2_geometry import _load_glb,_accessor
import hashlib,struct

EXPECTED='e96fe09de5f8069ffe3be972d5c52ecd5b545fcde5b9ec5996cf96d36c5c79b4'
VERTEX=17037
DEPTH_CM=.08

def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def checks(model,new,idx):
    delta=new.vertices-model.vertices;changed=np.flatnonzero(np.linalg.norm(delta,axis=1)>1e-9)
    assert np.array_equal(changed,[idx]) and all(np.array_equal(getattr(model,f),getattr(new,f)) for f in ('triangles','joints','weights','rest_positions','materials'))
    assert model.names==new.names and model.parent_names==new.parent_names
    mask=((model.joints==model.names.index('hand_L'))*model.weights).sum(1)>0.99999
    assert mask[idx] and np.array_equal(model.vertices[mask].min(0),new.vertices[mask].min(0)) and np.array_equal(model.vertices[mask].max(0),new.vertices[mask].max(0))
    tri=model.triangles;affected=np.flatnonzero(np.any(tri==idx,axis=1));A=model.vertices[tri[affected]];B=new.vertices[tri[affected]];n0=np.cross(A[:,1]-A[:,0],A[:,2]-A[:,0]);n1=np.cross(B[:,1]-B[:,0],B[:,2]-B[:,0]);dot=(n0*n1).sum(1);lens=np.linalg.norm(n1,axis=1);assert np.all(dot>0) and lens.min()>1e-8
    normal_change=np.degrees(np.arccos(np.clip(dot/(np.linalg.norm(n0,axis=1)*lens),-1,1)));assert len(affected)==6
    local_self=0
    for k in affected:
        other=tri[~np.any(np.isin(tri,tri[k]),axis=1)];g=TriangleHash(new.vertices[other],cell=2.);local_self+=len(g.intersection_pairs(new.vertices[tri[k]][None,:,:]))
    assert local_self==0
    return dict(changed_global_vertices=changed.tolist(),actual_delta_reference_cm=delta[idx].tolist(),actual_displacement_cm=float(np.linalg.norm(delta[idx])),affected_triangles=affected.tolist(),min_area_after_cm2=float(lens.min()/2),max_face_normal_change_deg=float(normal_change.max()),normal_inversion_count=int((dot<=0).sum()),degenerate_count=int((lens<=1e-8).sum()),nonadjacent_local_self_crossings=local_self,palm_reference_bbox_min_cm=model.vertices[mask].min(0).tolist(),palm_reference_bbox_max_cm=model.vertices[mask].max(0).tolist(),skin_weights_and_reference_skeleton_identical=True)

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--glb-out',required=True,type=Path);ap.add_argument('--proof-out',required=True,type=Path);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';src=p/'driver-crest-v17-anatomical.glb';assert sha(src)==EXPECTED
    for out in (a.glb_out,a.proof_out):assert out.resolve().is_relative_to(p.resolve()) and not out.exists()
    original=load_v15(src,None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);row=next(x for x in json.loads((wp/'exact-adjacent-clock-grip-v17.json').read_text())['results'] if x['family_id']==12);id=12;_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');wheel=(parts[7]-fits[id]['wheel'])@Q;S=Solver(original,wheel);poses={s:unpack(h) for s,h in row['hands'].items()};R,W=poses['L']['hand_L'];centre=wheel[320:360].mean((0,1));ns=[]
    assert S.score(S.stats(poses['L'],'L'))==(8,0,0) and S.score(S.stats(poses['R'],'R'))==(0,0,0)
    for k in (343,344):
        q0,q1,q2=wheel[k];n=unit(np.cross(q1-q0,q2-q0));ns.append(n if np.dot(q0-centre,n)>0 else -n)
    outward=unit(sum(ns));delta=R.T@outward*DEPTH_CM;assert np.linalg.norm(delta)<.10 and np.allclose(R@delta,outward*DEPTH_CM,atol=1e-9)
    assert np.allclose(original.vertices[VERTEX],[30.724895000457764,13.190975785255432,54.8325777053833],atol=1e-6)
    assert original.names[original.joints[VERTEX,np.argmax(original.weights[VERTEX])]]=='hand_L' and original.weights[VERTEX].max()==1
    doc,data=_load_glb(src);node=next(n for n in doc['nodes'] if 'mesh' in n and 'skin' in n);offset=0;accessor=None
    for n,prim in enumerate(doc['meshes'][node['mesh']]['primitives']):
        k=prim['attributes']['POSITION'];count=doc['accessors'][k]['count']
        if offset<=VERTEX<offset+count:accessor=k;local=VERTEX-offset;primitive=n;break
        offset+=count
    assert accessor is not None
    acc=doc['accessors'][accessor];view=doc['bufferViews'][acc['bufferView']];assert acc['componentType']==5126 and acc['type']=='VEC3' and not acc.get('sparse')
    v0=_accessor(doc,data,accessor)[local].copy();v1=np.asarray(v0+delta[[0,2,1]]/100,dtype='<f4');assert np.allclose(v0[[0,2,1]]*100,original.vertices[VERTEX],atol=1e-5)
    # Byte-preserving edit: only one float triplet in the BIN chunk. Accessor
    # bounds are preserved (vertex is not extremal). All other JSON/BIN bytes.
    assert all(np.asarray(acc['min'])<=v1) and all(v1<=np.asarray(acc['max']))
    bytein=view.get('byteOffset',0)+acc.get('byteOffset',0)+local*view.get('byteStride',12);binary=src.read_bytes();ix=12
    while ix<len(binary):
        length,tag=struct.unpack_from('<I4s',binary,ix)
        if tag==b'BIN\0':break
        ix+=8+length
    assert tag==b'BIN\0';at=ix+8+bytein;assert binary[at:at+12]==v0.astype('<f4').tobytes();result=binary[:at]+v1.tobytes()+binary[at+12:];assert len(result)==len(binary)
    with a.glb_out.open('xb') as f:f.write(result)
    new=load_v15(a.glb_out,None);proof=checks(original,new,VERTEX);assert proof['actual_displacement_cm']<.10
    after=Solver(new,wheel);hands={s:after.stats(pose,s) for s,pose in poses.items()};assert all(after.score(h)==(0,0,0) for h in hands.values());assert sha(src)==EXPECTED
    out=dict(family='MC20',family_id=id,geometric_pass=True,hands=hands,source_glb=src.name,source_sha256=EXPECTED,variant_glb=a.glb_out.name,variant_sha256=sha(a.glb_out),primitive=primitive,position_accessor=accessor,primitive_vertex=local,absolute_glb_byte_offset=at,changed_byte_count=sum(x!=y for x,y in zip(binary,result)),wheel_normal_bisector=outward.tolist(),requested_reference_delta_cm=delta.tolist(),reference_delta_check_wheel_cm=(R@delta).tolist(),verification=proof,limitations='MC20-specific left glove pad indentation; exact static full wheel/hand skin only. UE import, cuff, arm, cabin, motion and visual proof required; use only MC20 AT V17 hold, no other family.')
    with a.proof_out.open('x',encoding='utf8') as f:json.dump(out,f,indent=2)
    print(json.dumps({k:v for k,v in out.items() if k!='hands'},indent=2));print('both hands exact', {s:after.score(h) for s,h in hands.items()})
if __name__=='__main__':main()