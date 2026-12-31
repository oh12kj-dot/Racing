"""Retain verified GR86 63-point travel and emit isolated source-ready candidate data."""
from road_gr86_oem_upright_shoe import *
def main():
 p=Path('target/driver-redesign-20261229'); a=json.loads((p/'road-gr86-oem-diagram-upright-finite-contact-screen.json').read_text()); b=json.loads((p/'road-gr86-oem-diagram-upright-finite-travel-interior.json').read_text()); e=json.loads((p/'road-gr86-oem-diagram-upright-finite-exact-face-distance.json').read_text()); mp=json.loads((p/'road-gr86-upright-mounted-pedal-support-proof.json').read_text()); records=a['records']+b['records'];lookup={(q['pedal'],q['u']):q['exact_front_gap'][3]for q in e}
 for r in a['records']:r['true_face_gap']=lookup[r['pedal'],r['u']]
 assert len(records)==63
 records.sort(key=lambda r:(r['pedal'],r['u'])); p0=np.load(p/'road-gr86-upright-mounted-pedal-candidate.npz')
 m=load_v15(p/'driver-crest-v17-anatomical.glb');H=np.asarray(a['H']);rest=m.rest;_,act,e0=parse_pose((p/'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-2').read_text(),rest)
 names=np.array(m.names);d=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=d[m.triangles];mh=TriangleHash(np.concatenate([p0['Mount'+str(k)]for k in range(3)]),3.)
 for q in records:
  s=q['side'];hip,knee,foot=[n+'_'+s for n in ('thigh','shin','foot')];A=np.asarray(q['ankle']);K=np.asarray(q['knee']);h=H+rest[hip];ps={'pelvis':(np.eye(3),H+rest['pelvis']),hip:(align(rest[knee]-rest[hip],K-h),h),knee:(align(rest[foot]-rest[knee],A-K),K),foot:(rot_y(-q['pitch']),A)}
  v=deform_skin(m,ps)[m.triangles];mask=np.all(np.isin(dt,[hip,knee,foot]),axis=1);q['leg_vs_fixed_mount']=len(mh.intersection_pairs(v[mask]))
 def passq(q):
  r=q['counts'];return q['true_face_gap']<=.3 and 0<=q['heel_gap']<=.3 and 20<=q['knee_angle']<=160 and not (sum(r['hard'].values())+sum(r['wheel'])+r['active']+sum(r['other'])+sum(q['operator_hard'].values())+q['leg_vs_fixed_mount'])
 per=[]
 for k in range(3):
  rows=[q for q in records if q['pedal']==k];per.append(dict(pedal=k,pass_count=sum(passq(q)for q in rows),total=len(rows),min_clearance=min(q['pad_to_board_min']for q in rows),face_gap=[min(q['true_face_gap']for q in rows),max(q['true_face_gap']for q in rows)],heel_gap=[min(q['heel_gap']for q in rows),max(q['heel_gap']for q in rows)],knee=[min(q['knee_angle']for q in rows),max(q['knee_angle']for q in rows)],first=rows[0]['ankle'],last=rows[-1]['ankle']))
 ok=all(z['pass_count']==21 for z in per) and per[0]['min_clearance']>=2. and per[1]['min_clearance']>=7.4 and all(not(sum(z['mount_hard'].values())+sum(z['spindle_hard'].values())+sum(z['moving_vs_mount'])) and z['mount_wall_gap']<=.3 for z in mp)
 print('PASS',ok,per,flush=True); out=dict(pass_all=ok,H=a['H'],layout=a['layout'],results=per,records=records,mounts=mp,limitations='Discrete 63 independent pedal pressure states, two actual steering angles. Transfer/clutch park/paired lower and upper/seat handled separately. Not native or actual OEM CAD. Causal clutch visual only.')
 (p/'road-gr86-upright-mounted-pedal-63-proof.json').write_text(json.dumps(out,indent=2))
 if not ok:return
 def arr(name,t):
  return [f'static constexpr int32 {name}TriangleCount={len(t)};',f'static const FVector {name}Triangles[]={{']+['    FVector('+','.join(f'{x:.7f}'for x in v)+'),'for v in t.reshape(-1,3)]+['};']
 lines=['// GR86 RHD visual-only suspended pedal package; source diagram + exact modeled adult fit.']
 for k in range(3):
  c,pv,t,half,tilt=a['layout'][str(k)];lines+=[f'static const FVector GR86UprightPedal{k}Pivot=FVector('+','.join(f'{x:.7f}'for x in pv)+');',f'static constexpr double GR86UprightPedal{k}Travel={t};']
  for n in ('Pedal','Mount'):lines+=arr('GR86Upright'+n+str(k),p0[n+str(k)])
 (p/'RoadGR86UprightMountedPedalCandidate.inl').write_text('\n'.join(lines)+'\n')
 board=np.load(p/'road-gr86-oem-diagram-upright-finite-contact-toeboard.npy');(p/'RoadGR86DeepToeBoardCandidate.inl').write_text('\n'.join(['// Source 70 faces clipped and deformed only driver-side, same passenger exterior edge.']+arr('GR86DeepToeBoard',board))+'\n')
 lines=['// Fixed 55-degree toe-up contact; 21 measured pressure samples each.']
 for k in range(3):
  rows=[q for q in records if q['pedal']==k];lines+=[f'static const FVector GR86UprightAnkle{k}[21]={{']+['    FVector('+','.join(f'{x:.9f}'for x in q['ankle'])+'),'for q in rows]+['};']
 for s in ('R','L'):
  q=act['shin_'+s][1]-act['thigh_'+s][1];lines+=['static const FVector GR86UprightKneePole'+s+'=FVector('+','.join(f'{x:.9f}'for x in q)+');']
 lines+=['static constexpr double GR86UprightBootPitch=55.;']
 (p/'RoadGR86UprightTravelCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
