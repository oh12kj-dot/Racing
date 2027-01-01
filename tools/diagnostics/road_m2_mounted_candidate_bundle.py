"""Assemble static M2 independently proved visual candidate files, no production edits."""
from pathlib import Path
import re,json

def main():
 p=Path('target/driver-redesign-20261229');c=(p/'RoadM2MountedCushionCandidate.inl').read_text();b=(p/'RoadM2MountedLumbarCandidate.inl').read_text();body=re.search(r'M2MoldedBackSurface\[\]=\{(.*?)\};',b,re.S)[1];out=re.sub(r'(M2MoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+body+m[2],c,count=1,flags=re.S);(p/'RoadM2MountedSeatCandidate.inl').write_text(out)
 s=Path('ue/Source/RaceSpectator/RoadSupraToePocket.inl').read_text().replace('Supra','M2').replace('X73','X75').replace('RearX=55.,FrontX=73.,Y0=-59.5,Y1=-17.,Z0=20.15,Z1=49.5,FrontY0=-57.','RearX=58.,FrontX=75.,Y0=-62.,Y1=-17.,Z0=17.95,Z1=53.,FrontY0=-62.').replace('{{RearX,71.,15.,64.},{FrontX,60.,15.,67.}},Paint,.25,20','{{RearX,69.,14.,60.},{FrontX,67.,14.,73.}},Paint,.19,18');assert 'RearX=58.,FrontX=75.'in s and 'Paint,.19,18'in s;(p/'RoadM2ToePocketCandidate.inl').write_text(s)
 d=json.loads((p/'road-m2-mounted-pedal-travel-proof.json').read_text());q=json.loads((p/'road-m2-mounted-full-lower-corridor-proof.json').read_text());v=lambda a:'FVector('+','.join(f'{x:.10f}'for x in a)+')';rows=['// Modeled exact M2 three mounted pedal calibration, source-cowl-limited geometry, not OEM CAD.',f'static const FVector M2ParkAnkle={v(q["park"])};',f'static constexpr double M2TransferSafeX={q["safe"]:.10f};','static constexpr double M2ClutchPitch=2.5;','static constexpr double M2BrakePitch=2.5;','static constexpr double M2GasPitch=0.;']
 for k,n in [('0','Clutch'),('1','Brake'),('2','Gas')]:rows+=[f'static const FVector M2{n}Ankle[21]={{']+['    '+v(x['ankle'])+','for x in d['pedals'][k]]+['};']
 (p/'RoadM2MountedPedalCalibrationCandidate.inl').write_text('\n'.join(rows)+'\n')
if __name__=='__main__':main()
