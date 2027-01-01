"""FL5 source-ready pedal data from accepted approximation, pressure and mounted geometry proof."""
from road_civic_approx_supported_mounted_endpoints import *
def main():
 p=Path('target/driver-redesign-20261229'); a=json.loads((p/'civic-approx-supported-mounted-endpoints.json').read_text()); b=json.loads((p/'civic-approx-supported-mounted-travel-interior.json').read_text()); c=json.loads((p/'civic-approx-clutch-arc-interior.json').read_text()); mp=json.loads((p/'civic-approx-mounted-pedal-support-proof.json').read_text()); rec=a['records']+[q for q in b['records']if q['pedal']!=0]+c['records'];rec.sort(key=lambda q:(q['pedal'],q['u']));assert len(rec)==63
 p0=np.load(p/'civic-approx-mounted-pedal-geometry.npz');m=load_v15(p/'driver-crest-v17-anatomical.glb');H=np.asarray(a['H']);r=m.rest;_,act,e0=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755').read_text(),r);names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];mh=TriangleHash(np.concatenate([p0['Mount'+str(k)]for k in range(3)]),3.)
 for q in rec:
  if 'ankle' not in q or 'counts' not in q:continue
  s=q['side'];hip,knee,foot=[n+'_'+s for n in ('thigh','shin','foot')];A=np.asarray(q['ankle']);K=np.asarray(q['knee']);h=H+r[hip];ps={'pelvis':(np.eye(3),H+r['pelvis']),hip:(align(r[knee]-r[hip],K-h),h),knee:(align(r[foot]-r[knee],A-K),K),foot:(rot_y(-q['pitch']),A)}
  v=deform_skin(m,ps)[m.triangles];mask=np.all(np.isin(dt,[hip,knee,foot]),axis=1);q['leg_vs_fixed_mount']=len(mh.intersection_pairs(v[mask]))
 def passq(q):
  if 'counts' not in q:return False
  x=q['counts'];return q['true_face_gap']<=.3 and 0<=q['heel_gap']<=.3 and 20<=q['knee_angle']<=160 and not(sum(x['hard'].values())+sum(x['wheel'])+x['active']+sum(x['other'])+sum(q['operator_hard'].values())+q['leg_vs_fixed_mount'])
 per=[]
 for k in range(3):
  rows=[q for q in rec if q['pedal']==k];good=[q for q in rows if passq(q)];per.append(dict(pedal=k,pass_count=len(good),total=len(rows),min_board_clearance=min((q['hard_board_gap']for q in good),default=None),face_gap=[min((q['true_face_gap']for q in good),default=None),max((q['true_face_gap']for q in good),default=None)],heel_gap=[min((q['heel_gap']for q in good),default=None),max((q['heel_gap']for q in good),default=None)],knee=[min((q['knee_angle']for q in good),default=None),max((q['knee_angle']for q in good),default=None)],failed=[q for q in rows if not passq(q)]))
 ok=all(q['pass_count']==21 for q in per) and all(not(sum(z['mount_hard'].values())+sum(z['spindle_hard'].values())+sum(z['moving_vs_mount'])) and z['mount_wall_gap']<=.3 for z in mp)
 print('PASS',ok,per,flush=True);out=dict(pass_all=ok,H=a['H'],W=a['W'],layout=a['layout'],clutch_chord_cm=13.,results=per,records=rec,mounts=mp,approximation=dict(gas_photo_estimate=[98.9,47.7,32.8],approved_candidate=[94.5,47.7,39.],difference=[-4.4,0.,6.2],evidence='OEM stock throttle deeper than brake, suspended sensor module; exact XYZ unpublished, KJ approved approximation. Actual pad travel checked, not real OEM CAD.'),limitations='Discrete 63 each pedal individually and three signed steering angles. Transfer/park, seat and upper coupled proof separate, no native.')
 (p/'civic-approx-mounted-pedal-63-proof.json').write_text(json.dumps(out,indent=2))
 if not ok:return
 def arr(name,t):return [f'static constexpr int32 {name}TriangleCount={len(t)};',f'static const FVector {name}Triangles[]={{']+['    FVector('+','.join(f'{x:.7f}'for x in v)+'),'for v in t.reshape(-1,3)]+['};']
 lines=['// FL5 visual-only measured and KJ-approved approximate suspended controls.']
 for k in range(3):
  cent,pv,t,half,tilt=a['layout'][str(k)];lines+=[f'static const FVector CivicApproxPedal{k}Pivot=FVector('+','.join(f'{x:.7f}'for x in pv)+');',f'static constexpr double CivicApproxPedal{k}Travel={t:.12f};']
  for n in ('Pedal','Mount'):lines+=arr('CivicApprox'+n+str(k),p0[n+str(k)])
 (p/'RoadCivicApproxMountedPedalCandidate.inl').write_text('\n'.join(lines)+'\n')
 lines=['// 21 measured exact supported heel and finite plate pressure samples each.']
 for k in range(3):
  rows=[q for q in rec if q['pedal']==k];lines+=[f'static const FVector CivicApproxAnkle{k}[21]={{']+['    FVector('+','.join(f'{x:.9f}'for x in q['ankle'])+'),'for q in rows]+['};']
  lines+=[f'static const double CivicApproxBootPitch{k}[21]={{'+','.join(f"{q['pitch']:.9f}"for q in rows)+'};']
 for s in ('R','L'):
  q=act['shin_'+s][1]-act['thigh_'+s][1];lines+=['static const FVector CivicApproxKneePole'+s+'=FVector('+','.join(f'{x:.9f}'for x in q)+');']
 (p/'RoadCivicApproxTravelCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
