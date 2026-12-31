"""New FHR-attached head-yaw screen using existing Formula recording, no simulation/build.
20Hz observations reconstructed to 60Hz, then old trailing gaze filter. Visual only.
"""
import csv,time,hashlib
from pathlib import Path
start=time.perf_counter()
p=Path('target/driver-redesign-20261229')
# Reuse exact approved morphed neutral model, proven head/neck law, and original collider kernel.
s=(p/'cc0_ax26_raised_head_neck_envelope.py').read_text(encoding='utf-8-sig')
exec(s[:s.index('out=[]\nfor yaw')])
rows=[r for r in csv.DictReader(open(p/'formula-steering-20s.csv')) if int(r['slot0'])==22]
t=np.array([int(r['tick']) for r in rows]);w=np.array([float(r['legacy_actual_wheel_deg']) for r in rows]);sp=np.array([float(r['speed_mps']) for r in rows]);f=np.arange(t[0],t[-1]+1)
raw=17*np.tanh(np.interp(f,t,w)/415.*118./17.);u=np.clip((np.interp(f,t,sp)-.7)/4.3,0,1);raw*=u*u*(3-2*u)
yaw=np.convolve(np.pad(raw,(6,0),mode='edge'),[1,2,3,4,3,2,1],'valid')/16
# Latest actual native geometry includes attached visible FHR (rather than earlier bare collar screen).
path=D/'runtime-cc0-formula-raised-fhr-visible-pedal/formula-cc0-raised-qa.raised-neutral-pedal.frame2.geometry.bin';data=path.read_bytes();off=16;native={}
for _ in range(struct.unpack_from('<IIii',data)[3]):
 k,n=struct.unpack_from('<ii',data,off);off+=8;native[k]=np.frombuffer(data,'<f4',n*9,off).reshape(-1,3,3).astype(float);off+=n*36
assert off==len(data)
meta=json.loads((D/'formula-raised-visible-fhr-package.json').read_text());fhr={126+i:q['name'] for i,q in enumerate(meta['parts'])};assert all(len(native[k])==meta['parts'][k-126]['faces'] for k in fhr)
# Tether source endpoints, fixed collar and helmet-fixed end; no arbitrary elasticity.
endpoints=json.loads((D/'cc0-ax26-raised-fhr-tether-connected-post-proof.json').read_text())['rows']
# Post pieces and tether endpoints must move together: diagnose gap if tether is static.
fixed={k:TriangleHash(a,3.) for k,a in native.items() if k not in {133,134,135,136,137,138}}
result=[]; meshes={}
for label,frame,theta in [('neutral',0,0.),('negative',int(f[yaw.argmin()]),float(yaw.min())),('positive',int(f[yaw.argmax()]),float(yaw.max()))]:
 P,Q=pose(theta,0.,0.,0.);Vn=deform_skin(M,P);T=Vn[F];h=Vn[hv];lin=97.7+(69.7-97.7)*(h[:,0]+37)/(66.05+37)
 hard={k:len(ob.intersection_pairs(T[affected])) for k,ob in fixed.items()};hard={str(k):v for k,v in hard.items() if v}
 # Rigid post points move with helmet, preserving relative helmet placement; collar stays on actual shoulders.
 end={}
 for side,v in endpoints.items():
  a=np.array(v['collar_eye']);b=np.array(v['post_end']);m=head+Q@(b-head)
  end[side]={'fixed_tether_endpoint_gap_cm':float(np.linalg.norm(m-b)), 'new_chord_cm':float(np.linalg.norm(m-a)), 'old_chord_cm':float(np.linalg.norm(b-a)), 'original_tether_curve_length_cm':v['tether_length_cm'], 'post_end_moved_cm':m.tolist(), 'post_end_original_cm':b.tolist(),'collar_eye_cm':a.tolist()}
 row={'label':label,'tick':frame,'yaw_deg':theta,'hard_hits_fixed':hard,'line_margin_cm':float(min(lin-h[:,2])),'neck_head_length_cm':float(np.linalg.norm(P['head'][1]-P['neck'][1])),'tethers':end,'unaffected_vertex_max_delta_cm':float(np.max(np.abs(Vn[np.flatnonzero(~np.any(head_bones*W>1e-8,axis=1))]-ref_target[np.flatnonzero(~np.any(head_bones*W>1e-8,axis=1))])))}
 result.append(row);meshes[label]=T[helmet];print(json.dumps(row),flush=True)
proof={'scope':'Source-only head yaw using previously captured 20Hz physical wheel and speed, slot22, interpolated to 60Hz; yaw not a measured human head angle, no lateral/longitudinal G in CSV. Existing neutral full head/neck unchanged; attached actual native FHR obstacles added for first time. Static tethers would detach and must not be released; no UE motion or safety certification claimed.', 'actual_input_sha256':hashlib.sha256((p/'formula-steering-20s.csv').read_bytes()).hexdigest(),'actual_native_geometry_sha256':hashlib.sha256(data).hexdigest(),'source_yaw_range_deg':[float(yaw.min()),float(yaw.max())],'rows':result,'seconds':time.perf_counter()-start}
(D/'cc0-ax26-actual-yaw-fhr-screen-proof.json').write_text(json.dumps(proof,indent=2),encoding='utf8');np.savez(D/'cc0-ax26-actual-yaw-fhr-screen-samples.npz',**meshes,collar=native[130],tether_R=native[135],tether_L=native[138])
