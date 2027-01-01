from gt3_style1_4_grounded_package import *
for st in (1,4):
 old=json.loads((p/f'gt3-style{st}-paired-pressure-proof.json').read_text())
 d=json.loads((p/f'gt3-style{st}-mounted-pedal-complete-proof.json').read_text());H=np.array(d['H']);dx=0
 U=[{n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q.items()}for q in old['upper_poses']];L={}
 for k,s in enumerate('RL'):
  q=d['records'][str(k)]['rows'][0];A=np.asarray(q['ankle'])+[dx,0,0];a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];h=H+r[a];K,ka=chain(h,A,np.array([.8,-.12 if k==0 else .12,1.]),43.5,43.);L.update({a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],A-K),K),c:(rot_y(-q['pitch']),A)})
 for i,q in enumerate(U):
  v=deform_skin(m,{**q,**L})[m.triangles];ar=v[arms];lo=v[low];pa=TriangleHash(ar,3.).intersection_pairs(lo);pm=np.all(np.sum(np.isin(names,[a+'_'+s for s in 'RL' for a in ('thigh','shin','foot')])*m.weights,axis=1)[m.triangles]>.9999,axis=1);print('PURE LEG',st,i,len(TriangleHash(ar,3.).intersection_pairs(v[pm])));dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ld=dom[m.triangles[low]];ad=dom[m.triangles[arms]];print(st,i,len(pa), 'lower',np.unique(ld[pa[:,0]],return_counts=True)if len(pa)else None,'arms',np.unique(ad[pa[:,1]],return_counts=True)if len(pa)else None,'bounds',[lo[np.unique(pa[:,0])].min((0,1)).tolist(),lo[np.unique(pa[:,0])].max((0,1)).tolist()]if len(pa)else [])
