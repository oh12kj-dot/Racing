from gt3_style1_4_grounded_package import *
q=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());U=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());res=json.loads((p/'gt3-ion-reclined-self-depth-area-proof.json').read_text());L={}
for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
for rr,rec in zip(U,res):
 P={n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in rr['upper_poses'].items()};v=deform_skin(m,{**P,**L})[m.triangles]
 for name,x in rec['categories'].items():
  print('case',rr['angles'],name)
  for i in x['worst_pair']:
   aa=m.vertices[m.triangles[i]];bb=v[i];edges=lambda a:np.linalg.norm(a-np.roll(a,1,axis=0),axis=1);ar=lambda a:float(np.linalg.norm(np.cross(a[1]-a[0],a[2]-a[0]))*.5)
   print(i,'rest edge',edges(aa),'pose edge',edges(bb),'area',ar(aa),ar(bb),'weights',[[[m.names[j],round(float(w),4)]for j,w in zip(m.joints[k],m.weights[k])if w>1e-6]for k in m.triangles[i]])
