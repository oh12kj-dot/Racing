"""One actual heel-pivot transfer alternative after failed backward withdrawal."""
from road_mustang_mounted_final import *

def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[2];_,parts=load_export(b/'cockpit.txt.fit-export.02.bin');newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.)
 prior=json.loads((p/'road-mustang-mounted-coupled-proof.json').read_text());op=json.loads((p/'road-mustang-mounted-pedal-travel-final.json').read_text());mesh=np.load(p/'road-mustang-mounted-pedal-meshes-final.npz');prof=json.loads((b/'exact-glove-v17-mustang-batch.json').read_text())['hands'];kp=json.loads((b/'exact-glove-v17-mustang-knob-reuse.json').read_text())['knob_local_joints'];H=np.array(prior['pelvis']);C=np.array(prior['wheel']);B=np.eye(3);wl=(parts[7]-f['wheel'])@rot_y(14.);knob=parts[8]-f['selector'];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles]
 am=np.all((np.char.startswith(dt,'upperarm')|np.char.startswith(dt,'forearm')|np.char.startswith(dt,'hand')|np.char.startswith(dt,'finger')|np.char.startswith(dt,'thumb')),axis=1)
 lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1) for s in ('R','L')};poles={k:np.array(v) for k,v in prior['poles'].items()}
 ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);ps0['neck']=(np.eye(3),H+B@r['neck']);ps0['head']=(np.eye(3),H+B@r['neck']+r['head']-r['neck'])
 region={}
 for s,ma in lm.items():
  ids,ix=np.unique(m.triangles[ma],return_inverse=True);region[s]=(ids,ix.reshape(-1,3))
 def leg(s,ank,yaw):
  a,b0,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];k,ang=chain(hip,np.array(ank),poles[s],43.5,43.);ps=dict(ps0);ps.update({a:(align(r[b0]-r[a],k-hip),hip),b0:(align(r[c]-r[b0],np.array(ank)-k),k),c:(axis_rot([0,0,1.],yaw),np.array(ank))});ids,ix=region[s];return skin_subset(m,ids,ps)[ix],ang
 wheels=[];armgeom=[]
 for row in prior['cases']:
  roll=row['roll'];gate=row['gate'];Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);wheels.append(TriangleHash(wl@Q.T+C,3.));KC=f['selector'];KQ=np.eye(3)
  if gate is not None:
   base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  ps=dict(ps0)
  for s in ('R','L'):
   ref,qq,cc=(kp,KQ,KC) if gate is not None and s=='L' else (prof[s]['wheel_local_joints'],Q,C);grip={n:(qq@np.asarray(z['rotation_from_reference']),cc+qq@np.asarray(z['position_cm'])) for n,z in ref.items()};wr,w=grip['hand_'+s];o=next(q for q in row['arms'] if q['side']==s);a=arm_pose(r,s,H,B,w,wr,o['pro'],o['pole'],-.42);ps.update(a[0]);ps.update(grip)
  armgeom.append(deform_skin(m,ps)[m.triangles][am])
 ah=TriangleHash(dedup(np.concatenate(armgeom)),3.);fixed=TriangleHash(np.concatenate([mesh[f'Mount{k}'] for k in (0,1,2)]),3.);clutch=[TriangleHash(leg('R',op['samples']['0'][j]['ankle'],0.)[0],3.) for j in (0,20)]
 def operator(k,t):
  z=op['layout'][str(k)];v=np.array(z['pivot']);R=rot_y(z['travel']*t);return (mesh[f'Pedal{k}']-v)@R.T+v,(mesh[f'Face{k}']-v)@R.T+v
 rel,tv,ix=boot_geom(m,'L');rows=[];moving=[]
 for pressure,j in ((0.,0),(1.,20)):
  ga=np.array(op['samples']['2'][j]['ankle']);br=np.array(op['samples']['1'][j]['ankle']);ops=[operator(0,0.),operator(0,1.),operator(1,pressure),operator(2,pressure)];oh=[TriangleHash(q[0],2.) for q in ops]
  for t in np.linspace(0,1,21):
   u=t*t*(3-2*t);yaw=-12.*np.sin(np.pi*t);R=axis_rot([0.,0.,1.],yaw);vv=rel@R.T+np.array([0.,ga[1]+(br[1]-ga[1])*u,ga[2]])
   # Keep heel supported, small lateral slide. Toe rays against actual
   # operator front faces limit ankle depth, not an arbitrary withdrawal.
   # A rotating toe shortens projected fore-aft extent.
   target=ga[0]+(br[0]-ga[0])*u;limits=[]
   for _,face in ops:
    q=ray_first_x(vv,face);hit=np.isfinite(q)
    if hit.any():limits.append(float(np.min(q[hit]-vv[hit,0]))-.06)
   x=min([target]+limits);A=np.array([x,ga[1]+(br[1]-ga[1])*u,ga[2]])
   v,a=leg('L',A,yaw);rr=dict(pressure=pressure,t=float(t),ankle=A.tolist(),yaw=float(yaw),knee=a,hard=len(hard.intersection_pairs(v)),fixed=len(fixed.intersection_pairs(v)),wheel=[len(h.intersection_pairs(v)) for h in wheels],upper=len(ah.intersection_pairs(v)),pedals=[len(o.intersection_pairs(v)) for o in oh],clutch=[len(c.intersection_pairs(v)) for c in clutch],heel_gap=float((rel@R.T+A)[:,2].min()-20.15));rows.append(rr);moving.append(v.astype(np.float32))
  bad=[z for z in rows if z['pressure']==pressure and (z['hard']+z['fixed']+sum(z['wheel'])+z['upper']+sum(z['pedals'])+sum(z['clutch']))];print(pressure,'bad',len(bad),bad[:6],flush=True)
 bad=[z for z in rows if z['hard']+z['fixed']+sum(z['wheel'])+z['upper']+sum(z['pedals'])+sum(z['clutch'])]
 (p/'road-mustang-heel-pivot-transfer-proof.json').write_text(json.dumps(dict(samples=rows,failing=bad,limitation='Static source-model transfer samples only, no native motion'),indent=2))
 if not bad:np.save(p/'road-mustang-heel-pivot-transfer-skins.npy',np.asarray(moving))
if __name__=='__main__':main()
