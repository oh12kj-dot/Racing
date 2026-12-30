from gt3_style1_4_grounded_package import *
st=1;_,_,W0,A,Sc,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.1.bin');d=json.loads((p/'gt3-style1-paired-final-brake-proof.json').read_text());q=json.loads((p/'gt3-style1-mounted-pedal-final-brake-proof.json').read_text());H=np.asarray(q['H']);W=np.asarray(q['W']);U=[{n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in x.items()}for x in d['upper_poses']];L={}
for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
skins=[deform_skin(m,{**P,**L})[m.triangles] for P in U];h=[TriangleHash(t,4.)for t in skins];groups=list(csv.DictReader((p/'runtime-gt3-allfit-export/cockpit.allfit.1.cabin-groups.csv').open()));trim=g['generated_cabin'];out=[]
for a,b in zip(groups,groups[1:]):
 i,j=int(a['first_triangle']),int(b['first_triangle']);t=trim[i:j];pairs=[hh.intersection_pairs(t)for hh in h];z=dict(group=a['group'],start=i,end=j,crossings=[len(z)for z in pairs],bounds=[t.min((0,1)).tolist(),t.max((0,1)).tolist()]);out.append(z);print(z,flush=True)
(p/'gt3-flare-existing-cabin-group-root.json').write_text(json.dumps(out,indent=2))
