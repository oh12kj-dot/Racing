"""Camaro fixed-column, contact-first alternate rim station, exact actual hand and native neutral leg pose."""
from road_adjacent_clock_grip import *
from road_sleeve_clearance import arm_pose
from road_knee_clearance import parse_pose
from road_roof_seat_audit import load_profile
from road_palm_constrained_fit import correct_palm
def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[10];_,parts=load_export(p/'runtime-road-camaro-gr86-partition/cockpit.txt.fit-export.10.bin');C=f['wheel'];H=np.array([-48.,-37.,45.2999789]);B=np.eye(3);wheel=(parts[7]-C)@rot_y(14.);S=Solver(m,wheel);src=load_profile(rf,10);hands={};out={};start=time.monotonic()
 def arms(x,s):
  rows=[]
  for r in (0,-30,30):
   for pp,rr in ((0,0),(-1.8,-1.8),(-1.8,1.8),(1.8,-1.8),(1.8,1.8)):
    Q=rot_y(14.)@axis_rot([1.,0.,0.],r);wR,w=x['hand_'+s];A=rot_y(-pp)@axis_rot([1.,0.,0.],-rr);h=H+m.rest['spine_lower']-A@m.rest['spine_lower'];opts=[a for pro in(0.,5.) for pole in(-.45,-.2,.12)if(a:=arm_pose(m.rest,s,h,A,C+Q@w,Q@wR,pro,pole,-.42))is not None]
    if not opts:return None
    a=min(opts,key=lambda a:a[1]);rows.append([r,pp,rr,a[2],a[3],a[4]])
  return rows
 for s in ('R','L'):
  seed=unpack(src[s]);sg=1 if s=='R' else -1;pool=[];rows=[]
  for off in (0,10,20,30,40):
   x,d=clock_map(seed,wheel,wheel,s,sg*off);a=arms(x,s)
   if not a:rows.append(dict(offset=sg*off,reach=False));continue
   st=S.stats(x,s);sc=S.score(st);pool.append((sc,x,st,sg*off,a));rows.append(dict(offset=sg*off,reach=True,score=sc,worst_elbow=max(q[3]for q in a)));print(s,rows[-1],flush=True)
  pool.sort(key=lambda q:(q[0][0]+3*q[0][1],q[0][2],abs(q[3])))
  if not pool:out[s]=dict(rows=rows,status='no arm station');continue
  best=pool[0]
  if best[0]!=(0,0,0):
   for sc,x,st,off,a in pool[:2]:
    if time.monotonic()-start>60:break
    for wanted in (.20,.26):
     y,met,d=correct_palm(S,x,s,wanted,1.)
     if y is None:continue
     aa=arms(y,s)
     if not aa:continue
     st0=S.stats(y,s);ss=S.score(st0)
     if ss<best[0]:best=ss,y,st0,off,aa
     if ss==(0,0,0):break
    if best[0]==(0,0,0):break
  hands[s]=best[2];out[s]=dict(rows=rows,status='PASS'if best[0]==(0,0,0)else'no exact grip',score=best[0],offset=best[3],arm=best[4]);print(s,'final',out[s]['status'],best[0],best[3],flush=True)
 ok=all(out.get(s,{}).get('status')=='PASS'for s in('R','L'))
 result=dict(hands=hands,details=out,static_grip_arm_pass=ok)
 if ok:
  # Native actual neutral limb transformation, source fixed torso and exact alternate hands.
  log=(p/'runtime-road-camaro-gr86-partition/cockpit.txt.camaro-neutral').read_text();_,base,err=parse_pose(log,m.rest)
  for n in('pelvis','spine_lower','spine_upper','chest','neck','head'):base[n]=(B,H+m.rest[n])
  names=np.array(m.names);w=lambda ns:np.sum(np.isin(names[m.joints],ns)*m.weights,axis=1)
  # Include mixed weighted triangles at limb joins, exclude anatomical shared surface
  # from arm-vs-leg and opposite-leg-only collisions.
  R=['thigh_R','shin_R','foot_R'];L=['thigh_L','shin_L','foot_L'];U=[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_'))];rw,lw,uw=w(R),w(L),w(U);ut=m.triangles[np.any(uw[m.triangles]>1e-6,axis=1)];lt=m.triangles[np.any(lw[m.triangles]>1e-6,axis=1)];rt=m.triangles[np.any(rw[m.triangles]>1e-6,axis=1)];ro=m.triangles[np.all(rw[m.triangles]>.9999,axis=1)];lo=m.triangles[np.all(lw[m.triangles]>.9999,axis=1)];hard=TriangleHash(merged(parts,(1,2,3)),5.);tests=[]
  for roll in(-30.,0.,30.):
   Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(base);aout={}
   for s in('R','L'):
    grip={n:(Q@R,C+Q@v)for n,(R,v)in unpack(hands[s]).items()};wr,wp=grip['hand_'+s];opts=[a for pro in(0.,5.)for pole in(-.45,-.2,.12)if(a:=arm_pose(m.rest,s,H,B,wp,wr,pro,pole,-.42))is not None];a=min(opts,key=lambda a:a[1]);ps.update(a[0]);ps.update(grip);aout[s]=[a[2],a[3],a[4]]
   v=deform_skin(m,ps);t=v[m.triangles];uh=TriangleHash(v[ut],3.);counts=dict(hard=len(hard.intersection_pairs(t)),wheel=len(TriangleHash(wheel@Q.T+C,3.).intersection_pairs(t)),seat=len(TriangleHash(parts[6],3.).intersection_pairs(t)),arm_left_leg=len(uh.intersection_pairs(v[lt])),arm_right_leg=len(uh.intersection_pairs(v[rt])),legleg=len(TriangleHash(v[ro],3.).intersection_pairs(v[lo])));tests.append(dict(roll=roll,arms=aout,counts=counts));print(tests[-1],flush=True)
   if any(counts.values()):break
  result['native_neutral_leg_static_whole_body']=tests;result['rest_error_cm']=err
 (p/'road-camaro-contact-first-rim-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()