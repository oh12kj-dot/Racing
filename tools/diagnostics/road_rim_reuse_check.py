"""Read-only RFIT wheel identity and exact calibrated V17 grasp reuse screen.
No fitted transforms are changed; only wheel-local rigid mapping is allowed.
A geometric wheel pass is NOT a car cabin/arm/runtime or visual pass.
"""
from road_exact_glove_fit import *
import hashlib

def canon(t):
    # Ordered triangle vertices can differ by face order/orientation. Sort each
    # triangle's three quantized vertices and then sort entire triangle records.
    return tuple(sorted(tuple(sorted(tuple(np.round(v,4)) for v in tri)) for tri in t))
def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wpath=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
    refs={0:json.loads((wpath/'exact-glove-v17-supra-refined-middle.json').read_text())['hands'],7:json.loads((wpath/'exact-glove-v17-civic-refined.json').read_text())['hands']};wheels=[];rows=[];export={}
    for i in range(17):
        _,parts=load_export(wpath/f'cockpit.txt.fit-export.{i:02}.bin');wheel=(parts[7]-fits[i]['wheel'])@Q;wheels.append(wheel)
    for i,wheel in enumerate(wheels):
        geom=TriangleHash(wheel,cell=2.);record=dict(family=i,name=NAMES[i],triangles=len(wheel),local_aabb_min=wheel.min((0,1)).tolist(),local_aabb_max=wheel.max((0,1)).tolist(),rigid_identity=[],reuse=[]);can=canon(wheel)
        for j,other in enumerate(wheels[:i]):
            if len(other)!=len(wheel):continue
            # Same steering axis, same center; allow a half-turn around axle.
            for phi in (0,180):
                if can==canon(other@axis_rot([1.,0.,0.],phi).T):record['rigid_identity'].append(dict(family=j,angle_about_steering_deg=phi))
        for ref,hands in refs.items():
            candidate={};ok=True
            for side,data in hands.items():
                pose={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in data['wheel_local_joints'].items()};tri=m.triangles[np.all(np.isin(dom[m.triangles],list(pose)),axis=1)];ids,ix=np.unique(tri,return_inverse=True);verts=skin_subset(m,ids,pose);cross=int(len(geom.intersection_pairs(verts[ix.reshape(-1,3)])));contacts={}
                for label,nn in [('palm',['hand_'+side])]+[(name,[f'finger_{j}_{k}_{side}' for k in (1,2,3)]) for j,name in enumerate(('little','ring','middle','index'))]+[('thumb',[f'thumb_{k}_{side}' for k in (1,2,3)])]:
                    vi=np.flatnonzero(np.isin(dom,nn));v=skin_subset(m,vi,pose);near=geom.query(v.min(0)-2,v.max(0)+2);ds=point_surface_dist(v,wheel[near]) if len(near) else np.full(len(v),10.);contacts[label]=dict(near_le_0_3=int((ds<=.3).sum()),min_gap_cm=float(ds.min()))
                # Entire hand skin envelope, not just wheel centreline. A local
                # exact identity is sufficient for reuse only if the local
                # source/target triangles intersecting the same AABB coincide.
                lo,hi=verts.min(0)-.5,verts.max(0)+.5
                def crop(t):return t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]
                ca,cb=crop(wheel),crop(wheels[ref]);same=canon(ca)==canon(cb)
                pass0=cross==0 and all(x['near_le_0_3']>0 for x in contacts.values());ok&=pass0;candidate[side]=dict(wheel_crossings=cross,contacts=contacts,local_patch_identity=same,target_patch_triangles=len(ca),reference_patch_triangles=len(cb),pass0=pass0)
            record['reuse'].append(dict(reference=NAMES[ref],reference_family=ref,both_geometric_pass=ok,hands=candidate))
            if ok and i!=ref:export[str(i)]=dict(reference_family=ref,hands=hands,warning='rigid wheel geometry pass only; cabin and arms not checked')
        rows.append(record);print(NAMES[i], 'exact identity',record['rigid_identity'],'mapped passes',[r['reference'] for r in record['reuse'] if r['both_geometric_pass']],flush=True)
    with a.out.open('x',encoding='utf-8') as w:json.dump(dict(results=rows,reusable_geometry=export,limitations='Same local transforms only; no rescaling/no wheel station or grip retarget; no dynamic arm/body/cabin/visual approval. Exact patch identity uses 0.0001cm quantized triangle geometry.'),w,indent=2)
if __name__=='__main__':main()
