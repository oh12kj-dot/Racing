"""FL5 corrected floor-supported simultaneous transfer corner transforms for seat union only."""
from road_civic_approx_coupled_package import *
p=Path('target/driver-redesign-20261229');q=json.loads((p/'civic-approx-mounted-pedal-63-proof.json').read_text());m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.asarray(q['H']);Q,act,_=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755').read_text(),r);cl=next(x for x in q['records']if x['pedal']==0 and x['u']==1.);A=np.array(cl['ankle']);cr=json.loads((p/'civic-approx-transfer-corner-heel-proof.json').read_text());rows=[];safe=json.loads((p/'civic-approx-transfer-support-z-safe-proof.json').read_text())['tables']
for v in cr:
 C=np.array(v['position']);C[2]+=v['needed_z_correction'];t=v['t']; C[2]=safe[0][int(round(t*4.*32))][int(round(v['gas']*40))] if t<.25 else safe[1][int(round((t-.75)*4.*32))][int(round(v['brake']*40))] if t>.75 else C[2];ps={}
 for s,T,pitch in [('R',A,cl['pitch']),('L',C,v['pitch'])]:
  a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];h=H+r[a];K,ka=chain(h,T,act[b][1]-act[a][1],43.5,43.);ps.update({a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],T-K),K),c:(rot_y(-pitch),T)})
 rows.append(dict(label=f"corner-{v['t']}-{v['brake']}-{v['gas']}",A=A.tolist(),C=C.tolist(),pitch=[cl['pitch'],v['pitch']],pressure=[1.,v['brake'],v['gas']],lower={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y)in ps.items()}))
(p/'civic-approx-transfer-runtime-corner-seat-input.json').write_text(json.dumps(dict(rows=rows,limitations='Exact floor-supported corner transforms only, paired full physical collision proof pending.'),indent=2));print(len(rows))

