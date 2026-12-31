"""Screen an independent real overhung pedal architecture against Ridge native bulkhead.
No original axis adjustment, no shape/vehicle edits. Keep both neutral contact pads.
"""
import sys, json, hashlib, time
from pathlib import Path
import numpy as np
p=Path('target/driver-redesign-20261229')
d=p/'official-base-human-cc0'
sys.path.insert(0,str(p.resolve()))
from gt3_allfit_rest_screen import read_gt3
from road_v2_geometry import TriangleHash
source=p/'runtime-gt3-ridge-mesa-v17-native-fixed/cockpit.v17pairpose.2.bin'
g=read_gt3(source)[-1]
c=g['generated_cabin']
# Existing axis/cheeks replaced, not tested as a collision in the independent architecture.
fixed={k:g[k] for k in ['body','glass','roll_cage','cockpit_floor','cabin_sill_join','wheel_neutral']}
fixed['toe_return']=c[3364:4406]
fixed['other_cabin']=np.concatenate([c[:3364],c[4406:24532],c[24580:26504]])
def turn(a):
    co,si=np.cos(a),np.sin(a)
    return np.array([[co,0,si],[0,1,0],[-si,0,co]])
def cnt(a,b):return len(TriangleHash(a,3.).intersection_pairs(b))
# 900-series overhung drawing gives 7.25in vertical span. Use as approximate
# nominal lever span, not asserted to be an OEM pivot-to-pad specification.
length=7.25*2.54
pads=[g[f'pedal_{i}'][40:] for i in range(2)]
centers=[(a.reshape(-1,3).max(0)+a.reshape(-1,3).min(0))/2 for a in pads]
pivots=[a+[0,0,length] for a in centers]
rows=[];outputs={}
for pressure in [(0,0),(.5,0),(1,0),(0,.5),(0,1)]:
    # Rotation sign reversed compared with the previous floor-mounted axle.
    row={'pressure':pressure,'pads':[]}
    for i,(u,travel) in enumerate(zip(pressure,(15.,23.))):
        x=(pads[i]-pivots[i])@turn(-np.deg2rad(travel*u)).T+pivots[i]
        outputs[f'p{pressure[0]}_{pressure[1]}_pad{i}']=x
        row['pads'].append({'part':i,'bounds_cm':[x.reshape(-1,3).min(0).tolist(),x.reshape(-1,3).max(0).tolist()],'fixed_crossings':{k:cnt(a,x) for k,a in fixed.items()}})
    rows.append(row)
    print(json.dumps(row),flush=True)
    if any(any(v['fixed_crossings'].values()) for v in row['pads']):break
proof={'scope':'Toe-return/hard native geometry screen, no full suspended assembly or native runtime claim; actual neutral pad shape/positions unchanged. Diagnostic 7.25in nominal approximate span from published overall drawing; current visual stroke unchanged. Stop at first hard collision. No actual pressure record.', 'references':['https://tiltonracing.com/product/600-series-overhung-mount-aluminum-pedal-assembly/','https://tiltonracing.com/product/600-series-throttle-pedal/','https://tiltonracing.com/wp-content/uploads/2013/07/98-1206-900-Series-Overhung-Pedal-Assembly.pdf#page=4'], 'source_sha256':hashlib.sha256(source.read_bytes()).hexdigest(),'lever_span_cm':length,'pad_centers_cm':[x.tolist() for x in centers],'pivots_cm':[x.tolist() for x in pivots],'rows':rows}
(d/'cc0-gt3-ridge-overhung-pedal-envelope-proof.json').write_text(json.dumps(proof,indent=2))
np.savez(d/'cc0-gt3-ridge-overhung-pedal-envelope-samples.npz',toe_return=fixed['toe_return'],**outputs)
