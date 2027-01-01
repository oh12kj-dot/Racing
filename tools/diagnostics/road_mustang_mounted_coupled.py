"""Mustang exact whole skin screen with mounted boot targets and pure region masks."""
from road_mustang_mounted_package import *
from road_db11_molded_seat import dedup

def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[2];_,parts=load_export(b/'cockpit.txt.fit-export.02.bin');newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.)
 prior=json.loads((p/'road-mustang-mounted-package-screen.json').read_text());op=json.loads((p/'road-mustang-mounted-pedal-travel-proof.json').read_text());mesh=np.load(p/'road-mustang-mounted-pedal-meshes.npz')
 prof=json.loads((b/'exact-glove-v17-mustang-batch.json').read_text())['hands'];kp=json.loads((b/'exact-glove-v17-mustang-knob-reuse.json').read_text())['knob_local_joints'];_,act,_=parse_pose((p/'runtime-road-seat-exact-skin/cockpit.txt.skin-export-mustang-turn').read_text(),r)
 H=np.array(prior['pelvis']);C=np.array(prior['wheel']);B=np.eye(3);wl=(parts[7]-f['wheel'])@rot_y(14.);knob=parts[8]-f['selector'];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles]
 am={s:np.all(np.char.endswith(dt,'_'+s)&(np.char.startswith(dt,'upperarm')|np.char.startswith(dt,'forearm')|np.char.startswith(dt,'hand')|np.char.startswith(dt,'finger')|np.char.startswith(dt,'thumb')),axis=1) for s in ('R','L')};fm={s:am[s]&~np.any(np.char.startswith(dt,'upperarm'),axis=1) for s in ('R','L')};lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1) for s in ('R','L')};torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1)
 ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);ps0['neck']=(np.eye(3),H+B@r['neck']);ps0['head']=(np.eye(3),H+B@r['neck']+r['head']-r['neck']);tt=deform_skin(m,ps0)[m.triangles][torso];th=TriangleHash(tt,3.)
 # Need exact mixed-weight pelvis transforms, unlike the provisional partial
 # screen. Leg and arm regions evaluated using component transforms of the
 # whole adult, not undeformed default bones.
 poles={s:act['shin_'+s][1]-act['thigh_'+s][1] for s in ('R','L')}
 def leg(s,ank):
  a,b0,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];k,ang=chain(hip,np.array(ank),poles[s],43.5,43.);ps={a:(align(r[b0]-r[a],k-hip),hip),b0:(align(r[c]-r[b0],np.array(ank)-k),k),c:(np.eye(3),np.array(ank))};return ps,ang
 endpoints={};allleg={}
 for k,rows in op['samples'].items():
  s='R' if k=='0' else 'L'
  for j in (0,20):
   ps,ka=leg(s,rows[j]['ankle']);pose=dict(ps0);pose.update(ps);t=deform_skin(m,pose)[m.triangles][lm[s]];endpoints[(int(k),j)]=ps;allleg[(int(k),j)]=t
 # True other-leg placement used for all region checks by combining both leg
 # poses. Precompute exact endpoint union used to select arms; no repeated
 # full body skin solves per tested pole.
 leg_full=[]
 for a,ar in endpoints.items():
  if a[0]!=0:continue
  for z,zr in endpoints.items():
   if z[0]==0:continue
   ps=dict(ps0);ps.update(ar);ps.update(zr);t=deform_skin(m,ps)[m.triangles];leg_full.append((a,z,t[lm['R']],t[lm['L']]))
 print('exact leg endpoint self',[count(a,b) for _,_,a,b in leg_full],flush=True)
 union=dedup(np.concatenate([np.concatenate([t,u]) for _,_,t,u in leg_full]));lh=TriangleHash(union,3.);out=[];skins=[]
 for old in prior['rows']:
  roll=old['roll'];gate=old['gate'];Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);wh=TriangleHash(wl@Q.T+C,3.);KC=f['selector'];KQ=np.eye(3)
  if gate is not None:
   base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  kg=TriangleHash(knob@KQ.T+KC,3.);leg_wheel=[len(wh.intersection_pairs(np.concatenate([v,w]))) for a,z,v,w in leg_full];print('leg wheel',roll,gate,leg_wheel,flush=True);goods={}
  for s in ('R','L'):
   ref,qq,cc=(kp,KQ,KC) if gate is not None and s=='L' else (prof[s]['wheel_local_joints'],Q,C)
   grip={n:(qq@np.asarray(z['rotation_from_reference']),cc+qq@np.asarray(z['position_cm'])) for n,z in ref.items()};wr,w=grip['hand_'+s];choices=[];res=[]
   # First take original proven arm pole; only if its new leg interaction
   # actually fails, select from already bounded arm candidate space.
   oldsel=next(a for a in old['arms'] if a['side']==s)
   opts=[(oldsel['pro'],oldsel['pole'])]+[(a,b) for a in (0.,5.) for b in (-.45,-.2,.12,.3) if (a,b)!=(oldsel['pro'],oldsel['pole'])]
   for pro,po in opts:
    a=arm_pose(r,s,H,B,w,wr,pro,po,-.42)
    if a is None:continue
    ps=dict(ps0);ps.update(a[0]);ps.update(grip);v=deform_skin(m,ps)[m.triangles];at=v[am[s]];cnt=dict(hard=len(hard.intersection_pairs(at)),wheel=len(wh.intersection_pairs(at)),knob=len(kg.intersection_pairs(at)),legs=len(lh.intersection_pairs(at)),torso=len(th.intersection_pairs(v[fm[s]])));rr=dict(side=s,pro=pro,pole=po,elbow=a[2],wrist=a[3],counts=cnt);res.append(rr)
    if not any(cnt.values()):choices.append((a[1],a[0],grip,at,rr));break
   goods[s]=choices;print('arm',roll,s,'zero',len(choices),'least',min(res,key=lambda x:sum(x['counts'].values()),default=None),flush=True)
  row=dict(roll=roll,gate=gate,leg_wheel=leg_wheel,arms={},full=[])
  if goods['R'] and goods['L']:
   ar,al=goods['R'][0],goods['L'][0];pose=dict(ps0);pose.update(ar[1]);pose.update(ar[2]);pose.update(al[1]);pose.update(al[2]);row['arms']=[ar[4],al[4]]
   for a,z,vr,vl in leg_full:
    ps=dict(pose);ps.update(endpoints[a]);ps.update(endpoints[z]);t=deform_skin(m,ps)[m.triangles];cnt=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wh.intersection_pairs(t)),selector=len(kg.intersection_pairs(t)),interleg=count(t[lm['R']],t[lm['L']]),arm_leg=count(t[am['R']|am['L']],t[lm['R']|lm['L']]),opposite_arms=count(t[am['R']],t[am['L']]),foreR_torso=count(t[fm['R']],t[torso]),foreL_torso=count(t[fm['L']],t[torso]));row['full'].append(dict(clutch=a,right=z,counts=cnt));skins.append(t.astype(np.float32))
  out.append(row);print('full',roll,gate,[(x['clutch'],x['right'],sum(x['counts'].values())) for x in row['full']],flush=True)
 proof=dict(cases=out,pelvis=H.tolist(),wheel=C.tolist(),poles={k:(v/np.linalg.norm(v)).tolist() for k,v in poles.items()},limits='Exact mounted endpoint full body, not yet transfer or seat. No changes to factory exterior/physics.')
 (p/'road-mustang-mounted-coupled-proof.json').write_text(json.dumps(proof,indent=2))
 if all(x['arms'] and len(x['full']) and all(not any(q['counts'].values()) for q in x['full']) for x in out):np.save(p/'road-mustang-mounted-static-skins.npy',np.asarray(skins))
if __name__=='__main__':main()
