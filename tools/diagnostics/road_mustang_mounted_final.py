"""Mustang exact mounted control movement and final static source-pose envelope."""
from road_mustang_mounted_package import *
from road_db11_molded_seat import dedup

def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[2];_,parts=load_export(b/'cockpit.txt.fit-export.02.bin');newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.)
 prior=json.loads((p/'road-mustang-mounted-coupled-proof.json').read_text());op=json.loads((p/'road-mustang-mounted-pedal-travel-final.json').read_text());mesh=np.load(p/'road-mustang-mounted-pedal-meshes-final.npz');prof=json.loads((b/'exact-glove-v17-mustang-batch.json').read_text())['hands'];kp=json.loads((b/'exact-glove-v17-mustang-knob-reuse.json').read_text())['knob_local_joints'];H=np.array(prior['pelvis']);C=np.array(prior['wheel']);B=np.eye(3);wl=(parts[7]-f['wheel'])@rot_y(14.);knob=parts[8]-f['selector'];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles]
 am={s:np.all(np.char.endswith(dt,'_'+s)&(np.char.startswith(dt,'upperarm')|np.char.startswith(dt,'forearm')|np.char.startswith(dt,'hand')|np.char.startswith(dt,'finger')|np.char.startswith(dt,'thumb')),axis=1) for s in ('R','L')};lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1) for s in ('R','L')};poles={k:np.array(v) for k,v in prior['poles'].items()}
 ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);ps0['neck']=(np.eye(3),H+B@r['neck']);ps0['head']=(np.eye(3),H+B@r['neck']+r['head']-r['neck'])
 def leg(s,ank):
  a,b0,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];k,ang=chain(hip,np.array(ank),poles[s],43.5,43.);ps={a:(align(r[b0]-r[a],k-hip),hip),b0:(align(r[c]-r[b0],np.array(ank)-k),k),c:(np.eye(3),np.array(ank))};q=dict(ps0);q.update(ps);tri=deform_skin(m,q)[m.triangles][lm[s]];return ps,tri,ang
 arms=[];wheels=[];selectors=[];armgeom=[]
 for row in prior['cases']:
  roll=row['roll'];gate=row['gate'];Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);wheels.append(TriangleHash(wl@Q.T+C,3.));KC=f['selector'];KQ=np.eye(3)
  if gate is not None:
   base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  selectors.append(TriangleHash(knob@KQ.T+KC,3.));ps=dict(ps0)
  for s in ('R','L'):
   ref,qq,cc=(kp,KQ,KC) if gate is not None and s=='L' else (prof[s]['wheel_local_joints'],Q,C);grip={n:(qq@np.asarray(z['rotation_from_reference']),cc+qq@np.asarray(z['position_cm'])) for n,z in ref.items()};wr,w=grip['hand_'+s];o=next(q for q in row['arms'] if q['side']==s);a=arm_pose(r,s,H,B,w,wr,o['pro'],o['pole'],-.42);assert a;ps.update(a[0]);ps.update(grip)
  arms.append(ps);armgeom.append(deform_skin(m,ps)[m.triangles][am['R']|am['L']])
 ah=TriangleHash(dedup(np.concatenate(armgeom)),3.);fixed=TriangleHash(np.concatenate([mesh[f'Mount{k}'] for k in (0,1,2)]),3.)
 def operator(k,t):
  z=op['layout'][str(k)];v=np.array(z['pivot']);return TriangleHash((mesh[f'Pedal{k}']-v)@rot_y(z['travel']*t).T+v,2.)
 # exact mixed skin for all changed and unchanged travel samples, pure
 # region mostly dominated by isolated leg; full endpoints checked below.
 rows=[];moving=[];side_rows={'R':[],'L':[]};endpoints={}
 for key,sample in op['samples'].items():
  k=int(key);s='R' if k==0 else 'L'
  for j,z in enumerate(sample):
   ps,v,a=leg(s,z['ankle']);res=dict(k=k,t=z['t'],knee=a,hard=len(hard.intersection_pairs(v)),fixed=len(fixed.intersection_pairs(v)),wheel=[len(h.intersection_pairs(v)) for h in wheels],upper=len(ah.intersection_pairs(v)),active=len(operator(k,z['t']).intersection_pairs(v)),adjacent=sum(len(operator(k2,q).intersection_pairs(v)) for k2 in (0,1,2) if k2!=k for q in (0.,1.)));rows.append(res);moving.append(v.astype(np.float32));side_rows[s].append((res,v))
   if j in (0,20):endpoints[(k,j)]=ps
 # physically retreat foot before crossing brake and gas; pressure endpoints.
 safe=min(z['ankle'][0] for k in ('1','2') for z in op['samples'][k])-1.5;sm=lambda t:np.clip(t,0.,1.)**2*(3-2*np.clip(t,0.,1.))
 for pressure,j in ((0.,0),(1.,20)):
  ga=np.array(op['samples']['2'][j]['ankle']);br=np.array(op['samples']['1'][j]['ankle']);ops=[operator(0,0.),operator(0,1.),operator(1,pressure),operator(2,pressure)]
  for t in np.linspace(0,1,21):
   u=sm((t-.25)/.5);x=ga[0]+(safe-ga[0])*sm(t/.25) if t<.25 else safe+(br[0]-safe)*sm((t-.75)/.25) if t>.75 else safe;ank=np.array([x,ga[1]+(br[1]-ga[1])*u,ga[2]]);ps,v,a=leg('L',ank);rr=dict(k='transfer',t=float(t),pressure=pressure,knee=a,hard=len(hard.intersection_pairs(v)),fixed=len(fixed.intersection_pairs(v)),wheel=[len(h.intersection_pairs(v)) for h in wheels],upper=len(ah.intersection_pairs(v)),active=sum(len(o.intersection_pairs(v)) for o in ops),adjacent=0);rows.append(rr);moving.append(v.astype(np.float32));side_rows['L'].append((rr,v))
 bad=[q for q in rows if q['hard']+q['fixed']+sum(q['wheel'])+q['upper']+q['active']+q['adjacent']]
 print('motion',len(rows),'bad',len(bad),bad[:6],flush=True)
 result=dict(samples=rows,failing=bad,transfer_safe_x=safe,full=[],limit='Clutch parked footrest not yet verified')
 # Whole-skin current source pose output: for unchanged gas rows previous
 # full-body evidence is valid. For changed brake, all full combinations
 # with its exact new shoe anchors must be checked across signed wheel/shift.
 skins=[]
 for j,(upper,wh,kg) in enumerate(zip(arms,wheels,selectors)):
  for a in endpoints:
   if a[0]!=0:continue
   for z in endpoints:
    if z[0]==0:continue
    ps=dict(upper);ps.update(endpoints[a]);ps.update(endpoints[z]);t=deform_skin(m,ps)[m.triangles];skins.append(t.astype(np.float32))
    if z[0]==1:
     cc=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wh.intersection_pairs(t)),selector=len(kg.intersection_pairs(t)),interleg=count(t[lm['R']],t[lm['L']]),arms_legs=count(t[am['R']|am['L']],t[lm['R']|lm['L']]))
     result['full'].append(dict(event=j,clutch=a,right=z,counts=cc))
  print('full changed brake event',j,[sum(x['counts'].values()) for x in result['full'] if x['event']==j],flush=True)
 (p/'road-mustang-mounted-final-coupled-proof.json').write_text(json.dumps(result,indent=2))
 if not bad and all(not any(x['counts'].values()) for x in result['full']):np.save(p/'road-mustang-mounted-static-skins.npy',np.asarray(skins));np.save(p/'road-mustang-mounted-moving-leg-skins.npy',np.asarray(moving))
if __name__=='__main__':main()
