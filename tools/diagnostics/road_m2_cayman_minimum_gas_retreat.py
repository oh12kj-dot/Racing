from road_m2_cayman_gas_contact import *
p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));data=json.loads((p/'road-m2-cayman-gas-contact-proof.json').read_text());ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];tri=m.triangles[np.all(dom[m.triangles]=='foot_L',axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);tv=m.vertices[ids]-m.rest['foot_L'];_,a=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin');src=a[11];c,half,piv=nominal(fits[3],2);mask=(abs(src.mean(1)[:,1]-c[1])<=half[1]+.7)&(abs(src.mean(1)[:,2]-c[2])<=half[2]+.7);adj=TriangleHash(merged(a,(9,10)),3.);cs=[(.10,.17),(.11,.16),(.12,.16),(.13,.14),(.14,.14),(.15,.15),(.12,.18),(.10,.20)]
valid=[]
for a0,b0 in cs:
 rows=[]
 for rr in data['travel']:
  t=rr['pressure'];A=np.array(rr['ankle'])+[.15+.15*t-a0-b0*t,0,0];o=piv+(src-piv)@rot_y(8*t).T;tt=tv[ix]+A;rows.append(dict(t=t,gap=float(point_surface_dist(tv+A,o[mask]).min()),cross=len(TriangleHash(o,2.).intersection_pairs(tt))+len(adj.intersection_pairs(tt))))
 if max(r['cross']for r in rows)==0 and max(r['gap']for r in rows)<=.3:valid.append((a0,b0,rows))
print('valid',[(a,b,max(r['gap']for r in rs))for a,b,rs in valid],flush=True);records=[]
for rr in data['actual']:
 if 'pressure' not in rr:continue
 name=rr['family'];fam=3 if name=='M2' else 4;f=fits[fam];_,parts=load_export(p/f'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.{fam:02}.bin');log=(p/f'runtime-road-molded-seat-group/cockpit.txt.{name.lower()}-{rr["event"]}').read_text();Q,act,e=parse_pose(log,m.rest);h,k,A=[act[n+'_L'][1]for n in ('thigh','shin','foot')];_,leg,ii,jj,geo,hs,er,ntri=setup(m,m.rest,parts,f,log,'L');wheel=hs['wheel'];t=rr['pressure'];opts=[]
 for a,b,_ in valid:
  ank=A-[a+b*t,0,0];kn,ang=chain(h,ank,np.array([0,.12,1.]),43.5,43.);ps=dict(act);ps.update({'thigh_L':(align(m.rest['shin_L']-m.rest['thigh_L'],kn-h),h),'shin_L':(align(m.rest['foot_L']-m.rest['shin_L'],ank-kn),kn),'foot_L':(act['foot_L'][0],ank)});tt=skin_subset(m,ii,ps)[jj];opts.append((a,b,len(wheel.intersection_pairs(tt))))
 print(name,rr['event'],rr['body_before']['wheel'],opts,flush=True);records.append(dict(name=name,event=rr['event'],baseline=rr['body_before']['wheel'],options=opts))
(p/'road-m2-cayman-minimum-gas-retreat-proof.json').write_text(json.dumps(dict(valid=valid,actual=records),indent=2))
