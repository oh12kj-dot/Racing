from gt3_style1_4_grounded_package import *
q=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());U=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());L={}
for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
a=np.load(p/'gt3-v18-branch-cut-uncapped.npz');V=a['vertices'];F=a['triangles'];G=a['groups'];SF=a['sourcefaces'];from road_v2_geometry import SkinModel
model=SkinModel(V,F,a['joints'],a['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(F),int));changed=np.any(F>=14941,axis=1);ff=F[changed];ii=np.flatnonzero(changed)
for u in U:
 P={n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in u['upper_poses'].items()};v=deform_skin(model,{**P,**L});orig=deform_skin(m,{**P,**L});old=np.linalg.norm(V[ff]-np.roll(V[ff],1,axis=1),axis=2);new=np.linalg.norm(v[ff]-np.roll(v[ff],1,axis=1),axis=2);r0=np.divide(new,old,out=np.zeros_like(new),where=old>.2);z,k=np.unravel_index(r0.argmax(),r0.shape);idx=ii[z];print('angle',u['angles'],'worst',G[idx],SF[idx],ff[z].tolist(),'ratio',r0[z,k],'rest',V[ff[z]],'new',v[ff[z]],'weights',[[[m.names[j],float(w)]for j,w in zip(a['joints'][i],a['weights'][i])if w>1e-6]for i in ff[z]])
