"""Evaluate first branch-cut external surfaces, fail closed before cap/GLB."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
a=np.load(p/'gt3-v18-lateral-cut-uncapped.npz');V=a['vertices'];J=a['joints'];WT=a['weights'];F=a['triangles'];G=a['groups'];SF=a['sourcefaces'];delta=len(V)-14941
model=SkinModel(np.concatenate([V,m.vertices[14941:]]),np.concatenate([F,m.triangles[25000:]+delta]),np.concatenate([J,m.joints[14941:]]),np.concatenate([WT,m.weights[14941:]]),m.names,m.rest_positions,m.parent_names,np.concatenate([np.zeros(len(F),int),m.materials[25000:]]))
q=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());U=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());L={}
for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.4.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0;W=np.asarray(q['W']);out=[]
for rec in U:
 P={n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in rec['upper_poses'].items()};v=deform_skin(model,{**P,**L});t=v[model.triangles];T=t[:len(F)][G=='T'];R=t[:len(F)][G=='R'];LS=t[:len(F)][G=='L'];wh=TriangleHash(wl@axis_rot([1,0,0],rec['angles']).T+W,3.)
 # Candidate exact visible branch surfaces, cap not yet generated.
 crossing={k:len(h.intersection_pairs(t))for k,h in hard.items()};crossing['wheel']=len(wh.intersection_pairs(t));crossing['R_to_T']=len(TriangleHash(T,3.).intersection_pairs(R));crossing['L_to_T']=len(TriangleHash(T,3.).intersection_pairs(LS));crossing['R_to_L']=len(TriangleHash(LS,3.).intersection_pairs(R))
 # Source affected edge-length ratio, old 17cm stretch no longer allowed.
 changed=np.any(F>=14941,axis=1);oldedges=np.linalg.norm(V[F[changed]]-np.roll(V[F[changed]],1,axis=1),axis=2);newedges=np.linalg.norm(t[:len(F)][changed]-np.roll(t[:len(F)][changed],1,axis=1),axis=2);ratio=np.divide(newedges,oldedges,out=np.zeros_like(newedges),where=oldedges>.2)
 row=dict(angle=rec['angles'],counts=crossing,changed_edge_max_ratio=float(ratio.max()),changed_edge_max_cm=float(newedges.max()));out.append(row);print(row,flush=True)
(p/'gt3-v18-lateral-cut-uncapped-ion-proof.json').write_text(json.dumps(out,indent=2))
