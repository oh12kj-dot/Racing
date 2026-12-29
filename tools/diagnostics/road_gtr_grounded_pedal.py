"""GT-R actual RFIT pedal faces, true floor and current calibrated seat/wheel.
No source/geometry modification: solve grounded operator at fixed hip and adult limbs.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_exact_pedal_face_fit import nominal
from road_gtr_operator_full_static import readgrids
from road_knee_clearance import parse_pose
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');wp=p/'runtime-road-v2-fit-export-null';cp=p/'runtime-road-seat-supercar-rfit-current';_,parts=load_export(cp/'cockpit.txt.fit-export.06.bin');_,old=load_export(wp/'cockpit.txt.fit-export.06.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[6];H=np.array([-18.,-38.,44.0355]);C=np.array([31.,-38.,83.3]);originalC=np.array([33.,-38.,83.3]);wl=(parts[7]-originalC)@rot_y(14.);wheels=[TriangleHash(wl@(rot_y(14)@axis_rot([1,0,0],a)).T+C,2.5) for a in [-36.72255,0.,36.72255]];hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);seats=readgrids(p)
 # Replace only the current approved revised back and bridge.
 src=(p/'RoadGtrOperatorMoldedBack.inl').read_text();nr,nc=map(int,re.search(r'GtrMoldedBackRows=(\d+), GtrMoldedBackCols=(\d+)',src).groups());g=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'GtrMoldedBackSurface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0],4.);seats['Back']=v[i];src=(p/'RoadGtrOperatorUpperBridge.inl').read_text();seats['UpperBridge']=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',src)]).reshape(-1,3,3);seat=TriangleHash(np.concatenate(list(seats.values())),3.)
 skins=np.load(p/'road-gtr-new-operator-static-skins.npy');ui=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))])*m.weights,axis=1)>.9999;um=np.all(ui[m.triangles],axis=1);upper=[TriangleHash(s[um],2.5) for s in skins]
 _,actual,_=parse_pose((p/'runtime-road-seat-exact-skin/cockpit.txt.skin-export-gtr-neutral').read_text(),rest);actual_park=actual['foot_R'][1];print('actual park',actual_park,'floor table',f['floor'],'source equal pedal',[np.array_equal(parts[k],old[k]) for k in (10,11)],flush=True)
 rel={s:m.vertices[dom=='foot_'+s]-rest['foot_'+s] for s in ('R','L')};tr={};vv={}
 for side in ('R','L'):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ii,ix=np.unique(tri,return_inverse=True);tr[side]=(ii,ix.reshape(-1,3));boottri=m.triangles[np.all(dom[m.triangles]==c,axis=1)];ii,ix=np.unique(boottri,return_inverse=True);vv[side]=(m.vertices[ii]-rest[c],ix.reshape(-1,3))
 def leg(side,A,theta):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=actual[a][1];sol=chain(hip,A,np.array([0.,-.12 if side=='R' else .12,1.]),43.5,43.)
  if sol is None:return None
  k,ang=sol;k=hip+axis_rot(unit(A-hip),theta)@(k-hip);pose={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],A-k),k),c:(np.eye(3),A)};ii,ix=tr[side];t=skin_subset(m,ii,pose)[ix];return t,ang
 def floor_support(side,A):
  r=rel[side];heel=r[(r[:,0]<8)&(r[:,2]<r[:,2].min()+1.2)];zs=[];heights=[]
  for a in heel:
   z=floor.vertical_hits(A[0]+a[0],A[1]+a[1]);z=z[(z>19)&(z<30)]
   if len(z):zs.append(float(z.max()));heights.append(float(A[2]+a[2]-z.max()))
  return dict(samples=len(heights),expected=len(heel),gap_min=min(heights,default=-99.),gap_max=max(heights,default=99.),near=sum(0<=x<=.30 for x in heights),floor_min=min(zs,default=-99.),floor_max=max(zs,default=99.))
 def hit(g,t):
  lo=g.lo.min(0);hi=g.hi.max(0);sel=np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1);return len(g.intersection_pairs(t[sel]))
 def geom(t):return dict(hard=hit(hard,t),seat=hit(seat,t),wheel=[hit(w,t) for w in wheels],upper=[hit(u,t) for u in upper])
 def nok(x):return x['hard']+x['seat']+sum(x['wheel'])+sum(x['upper'])
 def groundok(q):return q['samples']>=.8*q['expected'] and q['gap_min']>=0. and q['near']>0
 data=json.loads((wp/'exact-road-pedal-travel-priority-v17.json').read_text());gtr=next(x for x in data['results'] if x['family_id']==6);P={x['pedal']:x for x in gtr['pedals']};checks={};stages=[]
 # Old exact neutral/full contact anchor proof, verify current RFIT face bytes
 # and actual parked heel floor. Do not move actual pedal/hub, only ankle.
 for k in (1,2):
  for t0 in (0.,1.):
   ep=P[k]['neutral' if t0==0 else 'full'];A=np.asarray(ep['ankle_cm']);q=floor_support('L',A);rows=[]
   for theta in (0.,2.,5.):
    item=leg('L',A,theta)
    if item is None:continue
    t,ang=item;r=geom(t);r.update(theta=theta,knee_angle=ang);rows.append((r,t))
   rows.sort(key=lambda z:(nok(z[0]),abs(z[0]['theta'])));checks[(k,t0)]=(A,q,rows);print('Active endpoint',k,t0,A.tolist(),q, [r for r,t in rows],flush=True)
 # Park on actual flat carpet, no fictional clutch. Current dead pedal can be
 # retained as inactive footrest; don't claim left contact if boot below it.
 parkopts=[]
 for x in (actual_park[0],actual_park[0]-2.):
  for y in (actual_park[1],-56.,-54.):
   A=np.array([x,y,29.652634218280795]);q=floor_support('R',A)
   if q['samples']>=.8*q['expected']: A[2]-=q['gap_min']-.12;q=floor_support('R',A)
   print('Park floor',A.tolist(),q,flush=True)
   if not groundok(q):continue
   for theta in (0.,5.,10.):
    item=leg('R',A,theta)
    if item is None:continue
    t,ang=item;r=geom(t)
    if nok(r):continue
    r.update(ankle=A.tolist(),theta=theta,knee_angle=ang,floor=q);hh=TriangleHash(t,2.5);r['endpoint_interleg']=[min(len(hh.intersection_pairs(tt)) for a,tt in rs if not nok(a)) if any(not nok(a) for a,tt in rs) else 999 for A0,q0,rs in checks.values()];parkopts.append((r,t))
 parkopts.sort(key=lambda z:(sum(z[0]['endpoint_interleg']),abs(z[0]['ankle'][0]-actual_park[0])+abs(z[0]['ankle'][1]-actual_park[1]),abs(z[0]['theta'])));print('Park candidates',[(r['ankle'],r['theta'],r['endpoint_interleg']) for r,t in parkopts[:5]],flush=True)
 proof=dict(source_parts_equal={str(k):bool(np.array_equal(parts[k],old[k])) for k in (10,11)},actual_park=actual_park.tolist(),active={str(k):dict(ankle=A.tolist(),floor=q,options=[r for r,t in rs]) for k,(A,q,rs) in checks.items()},park=[r for r,t in parkopts],limitations='Static current exact RFIT, fixed adult hips, current seat/steering and reconstructed upper body, not runtime. Floor uses actual RFIT rays.')
 (p/'road-gtr-grounded-pedal-endpoints-proof.json').write_text(json.dumps(proof,indent=2));
 if not parkopts or sum(parkopts[0][0]['endpoint_interleg']):return
if __name__=='__main__':main()
