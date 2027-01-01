"""1970 Charger true clutch visual contact derived only from existing gear-event cue.
Exact current RFIT vs old, actual native hold/neutral/turn bone anchors; deterministic
approach/release and pedal travel. No real clutch channel or physics modification.
"""
from road_knee_clearance import *
from road_exact_pedal_face_fit import nominal,ray_first_x
from road_molded_seat import load_skin
def smooth(t):t=np.clip(t,0,1);return t*t*(3-2*t)
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';old=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';run=p/'runtime-road-db11-civic-gtr-charger';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[16];_,parts=load_export(fresh/'cockpit.txt.fit-export.16.bin');_,orig=load_export(old/'cockpit.txt.fit-export.16.bin');assert all(np.array_equal(parts[k],orig[k])for k in (9,10,11));ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];floor=TriangleHash(parts[2],3.);hard=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f['wheel'])@rot_y(14.)
 # Current RFIT seat6 includes v2 source transformed seat; apply exact validated
 # local lumbar correction from parent as in road_charger_knee_plane.py.
 cushion=parts[6][:len(parts[4])];back=parts[6][len(parts[4]):].astype(float);s=json.loads((p/'road-charger-lumbar-local-proof.json').read_text());lo,hi=map(np.array,s['local_bounds']);d=np.maximum(np.maximum(lo-back,back-hi),0);tt=np.clip(d[:,:,1:].max(2)/s['fade_cm'],0,1);back[:,:,0]-=s['depth_cm']*(1-tt*tt*(3-2*tt));seat=TriangleHash(np.concatenate([cushion,back]),3.)
 rows=json.loads((old/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];cal=next(x for x in rows if x['family_id']==16 and x['pedal']==0);A0=np.array(cal['neutral_ankle_cm']);A1=np.array(cal['full_ankle_cm']);park=np.array([35.941,-46.,36.352640412]);c,half,piv=nominal(f,0);src=parts[9];face=(abs(src.mean(1)[:,1]-c[1])<=half[1]+.7)&(abs(src.mean(1)[:,2]-c[2])<=half[2]+.7);rel=m.vertices[dom=='foot_R']-m.rest['foot_R'];ti=m.triangles[np.all(dom[m.triangles]=='foot_R',axis=1)];ids,ix=np.unique(ti,return_inverse=True);ix=ix.reshape(-1,3);rmesh=m.vertices[ids]-m.rest['foot_R'];heel=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]
 # Actual floor (not nominal FloorTopCm) supports the heel. Use the
 # smallest fixed natural toe-up pitch with both true pedal endpoint contacts.
 # Solve ankle X from exact forward ray to face and Z from all sole floor rays.
 oldrel=rel.copy();oldmesh=rmesh.copy();options=[];chosen=None
 for pitch in (5.,7.5,10.):
  Boot=rot_y(-pitch);rel=oldrel@Boot.T;rmesh=oldmesh@Boot.T;heel=rel[(oldrel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]
  def support(x,y):
   vals=[]
   for q in rel:
    if q[2]>3.:continue
    h=floor.vertical_hits(x+q[0],y+q[1]);h=h[(h>=22)&(h<=34)]
    if len(h):vals.append(float(h.max()-q[2]))
   return max(vals)+.10 if vals else float('nan')
  zz=support(park[0],park[1]);P=park.copy();P[2]=zz;anchors=[]
  for pressure in (0.,1.):
   R=rot_y(-12*pressure);mesh=piv+(src-piv)@R.T;op=TriangleHash(mesh,2.);faceT=mesh[face];x=float((A0 if pressure==0 else A1)[0]);y=-46.
   for _ in range(3):
    z=support(x,y);v=rel+np.array([0.,y,z]);frm=v[:,0]>v[:,0].max()-6;hits=ray_first_x(v[frm],faceT);valid=np.isfinite(hits)
    if not valid.any():break
    x=float(np.min(hits[valid]-v[frm,0][valid]))-.10
   if not valid.any():break
   A=np.array([x,y,support(x,y)]);v=rel+A;bm=rmesh[ix]+A;gap=float(point_surface_dist(v,faceT).min());cr=len(op.intersection_pairs(bm));heelg=[]
   for q in heel:
    h=floor.vertical_hits(A[0]+q[0],A[1]+q[1]);h=h[(h>=22)&(h<=34)]
    if len(h):heelg.append(float(A[2]+q[2]-h.max()))
   anchors.append(dict(pressure=pressure,ankle=A.tolist(),gap=gap,cross=cr,heel_min=min(heelg,default=99.),heel_near=int(np.sum(np.asarray(heelg)<=.3))))
  r=dict(pitch=pitch,park=P.tolist(),anchors=anchors);options.append(r);print('true heel candidate',r,flush=True)
  if len(anchors)==2 and all(not a['cross']and a['gap']<=.3 and 0<=a['heel_min']<=.3 and a['heel_near'] for a in anchors):
   chosen=r;A0=np.array(anchors[0]['ankle']);A1=np.array(anchors[1]['ankle']);park=P;break
 if chosen is None:
  (p/'charger-clutch-true-floor-candidates.json').write_text(json.dumps(options,indent=2));return
 (p/'charger-clutch-true-floor-candidates.json').write_text(json.dumps(options,indent=2))
 def target(cue,retreat=0.):
  approach=smooth(cue/.2);press=smooth((cue-.2)/.8);A=park+(A0-park)*approach+(A1-A0)*press;A[0]-=retreat*approach;return A,press
 def floor_gap(A):
  z=[]
  for q in heel:
   h=floor.vertical_hits(A[0]+q[0],A[1]+q[1]);h=h[(h>=22)&(h<=34)]
   if len(h):z.append(float(A[2]+q[2]-h.max()))
  return dict(min=min(z,default=-999.),near=int(np.sum(np.asarray(z)<=.3)),count=len(z),max=max(z,default=999.))
 other=TriangleHash(merged(parts,(10,11)),3.)
 def op(t):
  R=rot_y(-12*t);o=piv+(src-piv)@R.T;return o,TriangleHash(o,2.)
 reports=[];best=None
 # Exact known face gap; if midpoint crosses, one constant sub-mm retreat
 # calibrated from actual source face, then use same across causal press.
 for retreat in (0.,.05,.10):
  samples=[]
  for cue in np.linspace(0,1,41):
   A,press=target(cue,retreat);o,g=op(press);boot=rmesh[ix]+A;v=rel+A;gap=float(point_surface_dist(v,o[face]).min());rec=dict(cue=float(cue),pressure=float(press),ankle=A.tolist(),face_gap=gap,active=len(g.intersection_pairs(boot)),adjacent=len(other.intersection_pairs(boot)),heel=floor_gap(A));samples.append(rec)
  ok=all(not(r['active']+r['adjacent']) and -.005<=r['heel']['min']<=.30 and (r['cue']<.2-1e-7 or r['face_gap']<=.3)for r in samples);report=dict(retreat=retreat,pass_contact_path=ok,max_active=max(r['active']for r in samples),max_adjacent=max(r['adjacent']for r in samples),max_engaged_gap=max(r['face_gap']for r in samples if r['cue']>=.2),parked_gap=samples[0]['face_gap'],min_heel=min(r['heel']['min']for r in samples),samples=samples);reports.append(report);print('contact path',{k:v for k,v in report.items()if k!='samples'},flush=True)
  if ok:best=report;break
 # Actual recorded pose inputs, no synthetic torso/arm. Recompute fixed hip
 # knee using exact source pole+20; both leg skin/seat/hard and true rotating
 # wheel from actual frame. Partial source pose cannot claim full body.
 results=[]
 if best:
  for st in('neutral','hold','turn'):
   log=(run/f'cockpit.txt.charger-{st}').read_text();Q,pose,err=parse_pose(log,m.rest);assert err<.01
   side='R';a,b,c=['thigh_R','shin_R','foot_R'];h=pose[a][1];cue=float(re.search('clutch_est=([0-9.]+)',log)[1]);A,press=target(cue,best['retreat']);kn,_=chain(h,A,np.array([0,-.12,1.]),43.5,43.);kn=h+axis_rot(unit(A-h),20.)@(kn-h);ps=dict(pose);ps.update({a:(align(m.rest[b]-m.rest[a],kn-h),h),b:(align(m.rest[c]-m.rest[b],A-kn),kn),c:(Boot,A)})
   # Actual UE exposed both leg transforms; only fully corresponding skin
   # triangles, same method previously used for source pose reconstruction.
   _,leg,ids0,ix0,geo,hsh,err,ntri=setup(m,m.rest,parts,f,log,'R');legT=skin_subset(m,ids0,ps)[ix0];origT=skin_subset(m,ids0,pose)[ix0];o,g=op(press);wh=TriangleHash(wl@Q.T+f['wheel'],2.5);counts=dict(hard=len(hard.intersection_pairs(legT)),seat=len(seat.intersection_pairs(legT)),wheel=len(wh.intersection_pairs(legT)),other_leg=len(hsh['other_leg'].intersection_pairs(legT)),clutch=len(g.intersection_pairs(legT)),other_pedals=len(other.intersection_pairs(legT)))
   r=dict(frame=st,cue=cue,pressure=press,old_ankle=pose[c][1].tolist(),new_ankle=A.tolist(),knee_angle=angle(h-kn,A-kn),reference_error_cm=err,counts=counts,original_clutch=len(g.intersection_pairs(origT)),wheel_fixed_roll=[len(TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],r)).T+f['wheel'],2.5).intersection_pairs(legT))for r in (-30.,0.,30.)]);results.append(r);print(r,flush=True)
 result=dict(grounded_profile=chosen,contact_paths=reports,actual_frames=results,pass_static=bool(best)and all(not sum(r['counts'].values()) and not sum(r['wheel_fixed_roll'])for r in results),source='RoadCarGrid actual -12deg pivot; recorded ManualPose.Clutch estimate only; neutral visual parked toe, first .2 cue approaches while pedal stationary, remaining .8 synchronized press, release reverse.')
 (p/'charger-clutch-true-floor-contact-travel-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()