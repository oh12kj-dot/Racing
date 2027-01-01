"""Mustang left-foot supported park/approach, exact fixed mounted controls."""
from road_mustang_mounted_final import *
from road_molded_seat_mounts import read_grid
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[2];_,parts=load_export(b/'cockpit.txt.fit-export.02.bin')
 # Actual post-Tuck source candidate, identical aperture to tested raw one.
 source_loft=np.all(np.isin(parts[2][:,:,0],[55.,73.]),axis=1);toe=np.load(p/'road-mustang-toe-pocket-post-tuck-triangles.npy');hard=TriangleHash(np.concatenate([parts[1],parts[3],parts[2][~source_loft],toe]),5.)
 proof=json.loads((p/'road-mustang-mounted-pedal-travel-final.json').read_text());prior=json.loads((p/'road-mustang-mounted-coupled-proof.json').read_text());mesh=np.load(p/'road-mustang-mounted-pedal-meshes-final.npz');H=np.array(prior['pelvis']);C=np.array(prior['wheel']);poles={k:np.asarray(v) for k,v in prior['poles'].items()}
 names=np.array(m.names);nj=names[m.joints];dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];lower=['pelvis']+[a+'_'+s for s in ('R','L') for a in ('thigh','shin','foot')];low=np.any(np.any((m.weights>0)&np.isin(nj,lower),axis=1)[m.triangles],axis=1)
 # Include all affected left mixed weight faces (not just dominant bones).
 leftnames=['thigh_R','shin_R','foot_R'];affected=np.any(np.any((m.weights>0)&np.isin(nj,leftnames),axis=1)[m.triangles],axis=1);leftpure=np.all((np.sum((np.isin(nj,leftnames))*m.weights,axis=1)>.9999)[m.triangles],axis=1);rightnames=['thigh_L','shin_L','foot_L'];rightpure=np.all((np.sum((np.isin(nj,rightnames))*m.weights,axis=1)>.9999)[m.triangles],axis=1)
 am=np.all(np.char.startswith(dt,'upperarm')|np.char.startswith(dt,'forearm')|np.char.startswith(dt,'hand')|np.char.startswith(dt,'finger')|np.char.startswith(dt,'thumb'),axis=1)
 static=np.load(p/'road-mustang-mounted-static-skins.npy',mmap_mode='r');moving=np.load(p/'road-mustang-mounted-moving-lower-skins.npy',mmap_mode='r');labels=json.loads((p/'road-mustang-exact-seat-envelope-labels.json').read_text())['moving'];assert len(labels)==105
 # Opposite foot all established pressure and transfer poses. Restrict
 # intersection hash to actual nearby candidate left limb bounding corridor.
 rightsel=[i for i,q in enumerate(labels) if q['k']!='0'];rightarm=dedup(np.asarray(static[:,am]).reshape(-1,3,3));armh=TriangleHash(rightarm,3.)
 ps0={k:(np.eye(3),H+r[k]) for k in ('pelvis','spine_lower','spine_upper','chest','neck','head')}
 def leg(s,A):
  a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];k,angle0=chain(hip,A,poles[s],43.5,43.);return {a:(align(r[b]-r[a],k-hip),hip),b:(align(r[c]-r[b],A-k),k),c:(np.eye(3),A)},angle0
 base_brake=np.array(proof['samples']['1'][0]['ankle']);psB,_=leg('L',base_brake)
 # Keep a realistic short left-foot ready-rest position, heel planted
 # beside/rear of released clutch face, not pressing or touching the pad.
 contact=np.array(proof['samples']['0'][0]['ankle']);park=contact+[-.90,-1.2,0.]
 poses=[];skins=[];pt=[]
 for t in np.linspace(0.,1.,6):
  u=t*t*(3.-2.*t);A=park+(contact-park)*u;ps=dict(ps0);ps.update(psB);q,a=leg('R',A);ps.update(q);v=deform_skin(m,ps)[m.triangles];poses.append((float(t),A,v,a));skins.append(v[low].astype(np.float32));pt.append(v[leftpure])
 tru=np.concatenate(pt);lo=tru.reshape(-1,3).min(0);hi=tru.reshape(-1,3).max(0);allright=[]
 for i in rightsel:
  t=np.asarray(moving[i])[rightpure[low]];allright.append(t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)])
 rh=TriangleHash(dedup(np.concatenate(allright)),3.)
 wl=(parts[7]-f['wheel'])@rot_y(14.);wheels=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],q['roll'])).T+C,3.) for q in prior['cases']]
 fixed=TriangleHash(np.concatenate([mesh[f'Mount{k}'] for k in (0,1,2)]),3.)
 def op(k,t):
  d=proof['layout'][str(k)];q=np.asarray(d['pivot']);R=rot_y(d['travel']*t);return (mesh[f'Pedal{k}']-q)@R.T+q,(mesh[f'Face{k}']-q)@R.T+q
 ops=[op(0,0.)]+[op(k,t) for k in (1,2) for t in (0.,1.)];oh=[TriangleHash(x[0],2.) for x in ops];boot,_,_=boot_geom(m,'R');seat_src=(p/'RoadMustangLowMountedSeatCandidate.inl').read_text();seats={}
 for n in ('Cushion','Back','Head'):
  pref='MustangLowMolded'+n;g=read_grid(seat_src,pref);d=np.array([-1.,0,0]) if n!='Cushion' else np.array([0,0,-1.]);t=float(re.search(pref+r'Thickness=([0-9.]+)',seat_src)[1]);V,I=closed_grid(g,d,t);seats[n]=TriangleHash(V[I],3.)
 for n in ('BaseRails','UpperBridge','HeadPosts'):
  t=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search('MustangLowMolded'+n+r'Triangles\[\]=\{(.*?)\};',seat_src,re.S)[1]),dtype=float).reshape(-1,3,3);seats[n]=TriangleHash(t,3.)
 rec=[]
 for t,A,v,ang in poses:
  left=v[affected];pure=v[leftpure];gp=point_surface_dist(boot+A,ops[0][1]);z=dict(u=t,ankle=A.tolist(),knees=ang,heel_gap=float((boot+A)[:,2].min()-20.15),clutch_gap=float(gp.min()),hard=len(hard.intersection_pairs(left)),fixed=len(fixed.intersection_pairs(left)),wheel=[len(g.intersection_pairs(left)) for g in wheels],upper=len(armh.intersection_pairs(left)),other_leg_union=len(rh.intersection_pairs(pure)),pedals=[len(g.intersection_pairs(left)) for g in oh],seat={k:len(g.intersection_pairs(left)) for k,g in seats.items()});rec.append(z);print(z,flush=True)
 bad=[q for q in rec if q['hard']+q['fixed']+sum(q['wheel'])+q['upper']+q['other_leg_union']+sum(q['pedals'])]
 out=dict(park=park.tolist(),clutch_contact=contact.tolist(),smooth='u=clamp(clutch_visual_phase/.20,0,1); smoothstep(u); for remaining phase remap pressure=(phase-.2)/.8; inverse on release',poses=rec,hard_bad=bad,seat_bad=[q for q in rec if any(q['seat'].values())],right_pressure_and_transfer_states=len(rightsel),limits='Static sampled candidate; exact runtime causal gear event and pressure sync remain required.')
 (p/'road-mustang-clutch-park-approach-proof.json').write_text(json.dumps(out,indent=2))
 if not bad and rec[0]['clutch_gap']>.3:np.save(p/'road-mustang-clutch-park-mixed-skins.npy',np.asarray(skins))
if __name__=='__main__':main()
