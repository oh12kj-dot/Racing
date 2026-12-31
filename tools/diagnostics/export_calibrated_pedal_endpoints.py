"""Emit compact neutral/full Road pedal calibration from exact diagnostics.
Only priority rows with 21-point travel proof are flagged VerifiedTravel;
remaining first-valid endpoints are explicitly candidate-only.
"""
import argparse,json,hashlib
from pathlib import Path

def v(x):return 'FVector('+','.join(format(float(z),'.9g') for z in x)+')'
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229/runtime-road-v2-fit-export-null';a0=p/'exact-road-pedal-travel-priority-v17.json';a1=p/'exact-road-pedal-face-remaining-v17.json';d0=json.loads(a0.read_text());d1=json.loads(a1.read_text());extra=sorted(p.glob('exact-road-pedal-travel-*-v17.json'));extra=[q for q in extra if q!=a0];verified={}
 for c in d0['results']+sum([json.loads(q.read_text())['results'] for q in extra],[]):
  for r in c['pedals']:
   if r['pass_travel']:verified[(c['family_id'],r['pedal'])]=(r['neutral'],r['full'])
 candidates={}
 for c in d1['results']:
  for k in (0,1,2):
   rr=[r for r in c['results'] if r['pedal']==k]
   if len(rr)==2 and all(r['pass_active_contact'] for r in rr):candidates[(c['family_id'],k)]=tuple(r['calibrated'] for r in rr)
 rows=[];lines=['// Exact V17 active pedal face endpoint calibration. Not an arm/leg/cabin/runtime approval.','// Pitch convention source FootPose: FQuat(RightVector, -DegreesToRadians(Pitch)).','// For interpolated pitch, recompute ankle.Z = floor + .15 - rotated_boot_min_Z.','// True VerifiedTravel: 21 fractions, actual source hinge travel, both adjacent and active intersections=0; false: endpoint-only candidate.','struct FRoadCalibratedPedal { int32 Family, Pedal; FVector NeutralAnkle, FullAnkle; double NeutralPitch, FullPitch; bool VerifiedTravel; };','static const FRoadCalibratedPedal CalibratedPedals[]={']
 for pair in sorted(set(verified)|set(candidates)):
  ok=pair in verified;n,f=(verified if ok else candidates)[pair];rows.append(dict(family_id=pair[0],pedal=pair[1],neutral_ankle_cm=n['ankle_cm'],full_ankle_cm=f['ankle_cm'],neutral_pitch_deg=n['pitch_deg'],full_pitch_deg=f['pitch_deg'],verified_travel=ok));lines.append('    {'+f'{pair[0]}, {pair[1]}, '+v(n['ankle_cm'])+', '+v(f['ankle_cm'])+', '+format(n['pitch_deg'],'.9g')+', '+format(f['pitch_deg'],'.9g')+', '+str(ok).lower()+'},')
 lines+=['};','']
 (p/'RoadCalibratedPedals.generated.inl').write_text('\n'.join(lines),encoding='utf8');(p/'road-calibrated-pedal-endpoints-v17.json').write_text(json.dumps(dict(rows=rows,source_sha256={q.name:hashlib.sha256(q.read_bytes()).hexdigest() for q in [a0,a1]+extra},limitations='Only actual pedal/boot contact. No arm, leg, body/cabin/dynamic UE gate.'),indent=2),encoding='utf8');print('rows',len(rows),'21-state verified',len(verified),'endpoint-only',len(set(candidates)-set(verified)))
if __name__=='__main__':main()