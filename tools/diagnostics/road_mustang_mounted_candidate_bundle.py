"""Emit Mustang exact verified diagnostic candidate data, no runtime writes."""
from road_mustang_toe_release_transfer import *
def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';prev=json.loads((p/'road-mustang-heel-pivot-transfer-proof.json').read_text());new=json.loads((p/'road-mustang-toe-release-transfer-proof.json').read_text());assert not new['failing'];fixed={(round(r['pressure'],4),round(r['t'],4)):r for r in new['samples']};rows=[]
 for r in prev['samples']:
  k=(round(r['pressure'],4),round(r['t'],4));z=dict(fixed.get(k,r));z.setdefault('pitch',0.);assert not(z['hard']+z['fixed']+sum(z['wheel'])+z['upper']+sum(z['pedals'])+sum(z['clutch']));rows.append(z)
 assert len(rows)==42 and len(fixed)==9
 op=json.loads((p/'road-mustang-mounted-pedal-travel-final.json').read_text());mesh=np.load(p/'road-mustang-mounted-pedal-meshes-final.npz');static=json.loads((p/'road-mustang-mounted-coupled-proof.json').read_text());final=json.loads((p/'road-mustang-mounted-final-coupled-proof.json').read_text())
 assert len(final['full'])==16 and all(not any(r['counts'].values()) for r in final['full'])
 assert len(op['samples'])==3 and all(len(s)==21 for s in op['samples'].values())
 for row in op['samples'].values():
  assert all(z['near'] and z['gap']<=.3 and not sum(z[a] for a in ('active','adjacent','fixed','hard','operator_hard')) for z in row)
 vec=lambda x:'FVector('+','.join(f'{v:.9f}' for v in x)+')'
 lines=['// Mustang GT MT: source measured model-calibrated upper-mounted pedals, 63 contact samples.']
 for k,s in op['layout'].items():
  lines += [f'static const FVector MustangPedal{k}Pivot={vec(s["pivot"])};',f'static constexpr double MustangPedal{k}Travel={s["travel"]};']
 for k in range(3):
  for name in (f'Pedal{k}',f'Mount{k}'):
   t=mesh[name];pref='Mustang'+name;lines += [f'static constexpr int32 {pref}TriangleCount={len(t)};',f'static const FVector {pref}Triangles[]={{']+['    '+vec(x)+',' for x in t.reshape(-1,3)]+['};']
 (p/'RoadMustangMountedPedalCandidate.inl').write_text('\n'.join(lines)+'\n')
 lines=['// Mustang diagnostic calibration: exact pressure endpoint LUTs, 63 travel and 42 transfer samples.',
        '// Source model floor-supported yaw/pitch. Runtime continuous interpolation and actual rendering remain unverified.',
        'struct FMustangTransferCandidateSample { FVector Ankle; double YawDeg; double PitchDeg; };',
        f'static const FVector MustangHumanH={vec(static["pelvis"])};',
        f'static const FVector MustangHumanWheel={vec(static["wheel"])};',
        'static constexpr double MustangHumanReclineDeg=0.;']
 for k in ('R','L'):lines += [f'static const FVector MustangKneePole{k}={vec(static["poles"][k])};']
 for k,v in op['samples'].items():lines += [f'static const FVector MustangPedal{k}Ankle[21]={{']+['    '+vec(q['ankle'])+',' for q in v]+['};']
 for pressure,name in ((0.,'Neutral'),(1.,'Full')):
  rr=[r for r in rows if r['pressure']==pressure];assert len(rr)==21
  lines += [f'static const FMustangTransferCandidateSample MustangTransfer{name}[21]={{']+['    {'+vec(q['ankle'])+f',{q["yaw"]:.9f},{q["pitch"]:.9f}'+ '},' for q in rr]+['};']
 (p/'RoadMustangPedalCalibrationCandidate.inl').write_text('\n'.join(lines)+'\n')
 # Exact source wall identity guard: only relevant FCoach loft data, rather
 # than expecting the complete different cabin to be identical.
 def loft(i):
  _,g=load_export(b/f'cockpit.txt.fit-export.{i:02}.bin');q=g[2][np.all(np.isin(g[2][:,:,0],[55.,73.]),axis=1)];return q
 l0=loft(0);l2=loft(2);same=bool(l0.shape==l2.shape and np.array_equal(l0,l2))
 (p/'road-mustang-mounted-source-candidate-bundle.json').write_text(json.dumps(dict(static_count=32,travel_count=63,transfer_count=42,transpose_note='V17 L skeletal side is physical right in cabin; runtime pitch = rot_y(-pitch), yaw about +Z then pitch local',toe_board_exact_same_FCoach_loft_as_supra=same,loft_faces=len(l2),pelvis=static['pelvis'],wheel=static['wheel'],arm_static=[dict(roll=z['roll'],gate=z['gate'],arms=z['arms']) for z in static['cases']],transfer=rows,limits='Target-only candidate; low seat/mount, clutch resting support and full native runtime still require proof. Continuous intermediate pressure interpolation not independently proven.'),indent=2))
 print('candidate exact 32 static /63 travel /42 transfer, original toe wall exact same',same,'loft faces',len(l2),flush=True)
if __name__=='__main__':main()
