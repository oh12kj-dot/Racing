"""One Ridge adjustable pedal-box neutral geometry candidate, no runtime claim."""
import sys,json,hashlib,time
from pathlib import Path
import numpy as np
p=Path('target/driver-redesign-20261229'); d=p/'official-base-human-cc0'
sys.path.insert(0,str(p.resolve()))
from gt3_allfit_rest_screen import read_gt3
from road_v2_geometry import TriangleHash
source=p/'runtime-gt3-ridge-mesa-v17-native-fixed/cockpit.v17pairpose.2.bin'
asset=d/'single-178-clothed-official-revised-v9.npz'
pose=d/'cc0-gt3-ridge-mesa-supported-neutral-lower-source-poses.npz'
g=read_gt3(source)[-1]; c=g['generated_cabin']
assert len(c)==26584 and len(g['pedal_0'])==len(g['pedal_1'])==484
z=np.load(asset); V=np.load(pose)['2']; f=z['triangles']; j=z['joints']; w=z['weights']
q=(w*np.isin(j,[0,44,45,46,47,48,49])).sum(1)
low=V[f[np.any(q[f]>1e-10,axis=1)]]
shift=np.array([1.1,0,0]); P=np.array([[68.46707687377929,-37.994998931884766,15.671808624267577],[68.46707687377929,-18.994998931884766,15.671808624267577]])
old_ax=c[26504:26584];old_cheek=c[24532:24580];tray=c[24520:24532]
new_ax=old_ax+shift;new_cheek=old_cheek+shift
new={}
for i in range(2):
    old=g[f'pedal_{i}']; stem=old[:40].copy()
    base=P[i]+[.28,0,-1]; top=P[i]+[.45,0,7.4]; axis=top-base
    f0=(stem-base)@axis/(axis@axis)
    assert np.all((abs(f0)<.01)|(abs(f0-1)<.01))
    stem[f0<.5]+=shift
    new[i]=np.concatenate([stem,old[40:]])
    assert np.array_equal(new[i][40:],old[40:])
# all relevant sources, preserve all noncandidate geometry exactly.
c2=c.copy();c2[24532:24580]=new_cheek;c2[26504:26584]=new_ax
rest=np.concatenate([c[:24532],c[24580:26504]])
def cnt(a,b):return len(TriangleHash(a,3.).intersection_pairs(b))
oldparts={'axles':old_ax,'cheeks':old_cheek,'pedal0':g['pedal_0'],'pedal1':g['pedal_1']}
parts={'axles':new_ax,'cheeks':new_cheek,'pedal0':new[0],'pedal1':new[1]}
# Tray intersections with adjacent metal are expected, plus original bearing engagement.
hard={k:g[k] for k in ['body','glass','roll_cage','cockpit_floor','cabin_sill_join','wheel_neutral']}
safe={};joins={}
for name,a in parts.items():
    safe[name]={'lower':cnt(a,low),**{k:cnt(a,v) for k,v in hard.items()},'unchanged_generated_except_tray':cnt(a,np.concatenate([c[:24520],c[24580:26504]]))}
    joins[name]={'tray':cnt(a,tray)}
joins['shaft-cheeks']=cnt(new_ax,new_cheek)
joins['pedal0-shaft']=cnt(new[0],new_ax[:40])
joins['pedal1-shaft']=cnt(new[1],new_ax[40:])
oldcols={k:cnt(x,low) for k,x in oldparts.items()}
newpair={f'{a}-{b}':cnt(parts[a],parts[b]) for a,b in [('pedal0','pedal1'),('pedal0','cheeks'),('pedal1','cheeks')]}
# Exact top bounds, tray overlap; physical attachment is still examined separately.
plot={'axle':new_ax,'cheek':new_cheek,'pedal0':new[0],'pedal1':new[1],'tray':tray,'old_axle':old_ax,'old_cheek':old_cheek,'old_pedal0':g['pedal_0'],'old_pedal1':g['pedal_1'],'lower':low}
sha=lambda x:hashlib.sha256(x.read_bytes()).hexdigest()
out=dict(scope='One 11mm forward visual axle/support package; existing exact neutral shoes/body and pedal pads unchanged; no dynamic actuation, runtime, safety validation or OEM CAD claim.',reference={'BMW':'https://www.bmwusa.com/motorsport/bmw-m4-gt3.html','AP':'https://apracing.com/race-car/pedal-boxes/sliding-floor-mounted-reversed-pull-type/cp5548-sliding-reversed-pull-type-family'},inputs={str(x):sha(x) for x in (source,asset,pose)},shift_cm=shift.tolist(),old_pivots=P.tolist(),new_pivots=(P+shift).tolist(),shaft_radius_cm=.75,source_lever_radius_cm=[.61,.52],old_lower_crossings=oldcols,new_lower_and_hard=safe,new_pair_crossings=newpair,joins=joins,tray_bounds=tray.reshape(-1,3).min(0).tolist()+tray.reshape(-1,3).max(0).tolist(),cheeks_new_bounds=new_cheek.reshape(-1,3).min(0).tolist()+new_cheek.reshape(-1,3).max(0).tolist(),unchanged_pad_triangles_per_pedal=444,body_vertices_unchanged=True)
np.savez(d/'cc0-gt3-ridge-adjustable-pedalbox-neutral-candidate.npz',**plot)
(d/'cc0-gt3-ridge-adjustable-pedalbox-neutral-proof.json').write_text(json.dumps(out,indent=2));print(json.dumps(out,indent=2))
