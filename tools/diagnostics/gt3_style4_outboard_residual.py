from gt3_style1_4_grounded_package import *
for st in (4,):
 q=json.loads((p/f'gt3-style{st}-mounted-pedal-deeper-proof.json').read_text());U=json.loads((p/f'gt3-style{st}-outboard-elbow-proof.json').read_text());H=np.asarray(q['H']);L={}
 for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
 for rec in U:
  P={n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in rec['upper_poses'].items()};v=deform_skin(m,{**P,**L})[m.triangles];pa=TriangleHash(v[arms],3.).intersection_pairs(v[low]);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ld=dom[m.triangles[low]];ad=dom[m.triangles[arms]];print(rec['angles'],len(pa),np.unique(ld[pa[:,0]],return_counts=True),np.unique(ad[pa[:,1]],return_counts=True),[v[low][np.unique(pa[:,0])].min((0,1)),v[low][np.unique(pa[:,0])].max((0,1))])
