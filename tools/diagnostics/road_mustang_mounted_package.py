"""Mustang visual mounted three-pedal package: source geometry and signed full skin screen."""
from road_supra_mounted_pedals import *
from road_db11_molded_seat import dedup

def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[2];_,parts=load_export(b/'cockpit.txt.fit-export.02.bin');newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.)
 prof=json.loads((b/'exact-glove-v17-mustang-batch.json').read_text())['hands'];kp=json.loads((b/'exact-glove-v17-mustang-knob-reuse.json').read_text())['knob_local_joints']
 q,act,_=parse_pose((p/'runtime-road-seat-exact-skin/cockpit.txt.skin-export-mustang-turn').read_text(),r);A=rot_y(14.).T@q;peak=abs(np.degrees(np.arctan2(A[2,1],A[1,1])));print('peak',peak,'toe',toe,flush=True)
 names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];am={s:np.all(np.char.endswith(dt,'_'+s)&np.char.startswith(dt,'upperarm')|np.char.endswith(dt,'_'+s)&np.char.startswith(dt,'forearm')|np.char.endswith(dt,'_'+s)&np.char.startswith(dt,'hand')|np.char.endswith(dt,'_'+s)&np.char.startswith(dt,'finger')|np.char.endswith(dt,'_'+s)&np.char.startswith(dt,'thumb'),axis=1) for s in ('R','L')};lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1) for s in ('R','L')};fm={s:am[s]&~np.any(np.char.startswith(dt,'upperarm'),axis=1) for s in ('R','L')};torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1)
 # Source central floor 20, fixed roof/console and factory H6 lever. Low seat
 # needs 12cm adult pelvis clearance above shaped cushion: H=42.35, from
 # actual possible floor/base/foam support, within original 63cm track.
 H=np.array([-28.,-37.,42.35]);B=np.eye(3);C=np.array([6.,-37.,74.]);wl=(parts[7]-f['wheel'])@rot_y(14.);knob=parts[8]-f['selector']
 ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);ps0['neck']=(np.eye(3),H+B@r['neck']);ps0['head']=(np.eye(3),H+B@r['neck']+r['head']-r['neck']);tt=deform_skin(m,ps0)[m.triangles][torso];th=TriangleHash(tt,3.)
 # Ford upper-mounted electronic gas; brake/clutch hanging arms.
 layout={0:(np.array([66.5,-49.,31.]),np.array([70.5,-49.,47.5]),-15.,(3.05,3.1,.82)),1:(np.array([66.5,-37.,31.]),np.array([70.5,-37.,47.5]),-12.,(3.05,3.1,.82)),2:(np.array([67.5,-26.,27.]),np.array([70.5,-26.,47.5]),-9.,(2.55,5.4,.65))}
 legs={};legrec=[]
 for s,roles in [('R',[(0,0),(0,1)]),('L',[(1,0),(1,1),(2,0),(2,1)])]:
  a,bn,c=[k+'_'+s for k in ('thigh','shin','foot')];pole=act[bn][1]-act[a][1]
  for k,j in roles:
   center,piv,ang,half=layout[k];cz=piv+rot_y(ang*j)@(center-piv);target=np.r_[cz,half[2],half[0],half[1]];sol=ankle_for(target,20.);assert sol is not None;_,ank,boot=sol;hi=H+r[a];ke,ka=chain(hi,ank,pole,43.5,43.);ps={a:(align(r[bn]-r[a],ke-hi),hi),bn:(align(r[c]-r[bn],ank-ke),ke),c:(boot,ank)};v=deform_skin(m,ps)[m.triangles][lm[s]];legs[(k,j)]=(ps,v);rec=dict(k=k,j=j,ankle=ank.tolist(),knee=ka,hard=len(hard.intersection_pairs(v)));legrec.append(rec)
 lu=TriangleHash(np.concatenate([v for ps,v in legs.values()]),3.);print('legs',legrec,'interleg',[count(legs[a][1],legs[b0][1]) for a in legs if a[0]==0 for b0 in legs if b0[0]!=0],flush=True)
 # Recorded held gate from source exact frame, in addition to all signed steering.
 # Kinematic lever base matches RoadHumanV2 source.
 tests=[(0.,None),(-peak,None),(peak,None),(7.08,(.281,-4.1))]
 out=[];skins=[]
 for roll,gate in tests:
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);wc=wl@Q.T+C;wh=TriangleHash(wc,3.);KC=f['selector'];KQ=np.eye(3)
  if gate is not None:
   base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  kg=TriangleHash(knob@KQ.T+KC,3.);good={}
  for s in ('R','L'):
   ref,qq,cc=(kp,KQ,KC) if gate is not None and s=='L' else (prof[s]['wheel_local_joints'],Q,C);grip={n:(qq@np.asarray(z['rotation_from_reference']),cc+qq@np.asarray(z['position_cm'])) for n,z in ref.items()};wr,w=grip['hand_'+s];choices=[];allc=[]
   for pro in (0.,5.,8.) if gate is not None and s=='L' else (0.,5.):
    for po in (-.45,-.20,.12,.30):
     a=arm_pose(r,s,H,B,w,wr,pro,po,-.42)
     if a is None:continue
     ps=dict(ps0);ps.update(a[0]);ps.update(grip);v=deform_skin(m,ps)[m.triangles];at=v[am[s]];ff=v[fm[s]];cnt=dict(hard=len(hard.intersection_pairs(at)),wheel=len(wh.intersection_pairs(at)),knob=len(kg.intersection_pairs(at)),legs=len(lu.intersection_pairs(at)),torso=len(th.intersection_pairs(ff)));row=dict(side=s,pro=pro,pole=po,elbow=a[2],wrist=a[3],counts=cnt);allc.append(row)
     if not any(cnt.values()):choices.append((a[1],a[0],grip,at,row))
   print('arm',roll,gate,s,'clear',len(choices),'least',min(allc,key=lambda x:sum(x['counts'].values()),default=None),flush=True);good[s]=choices
  pairs=[(aa[0]+bb[0],aa,bb) for aa in good['R'] for bb in good['L'] if not count(aa[3],bb[3])];row=dict(roll=roll,gate=gate,pairs=len(pairs),full=[])
  if pairs:
   _,aa,bb=min(pairs,key=lambda z:z[0]);base=dict(ps0);base.update(aa[1]);base.update(aa[2]);base.update(bb[1]);base.update(bb[2]);row['arms']=[aa[4],bb[4]]
   for a in legs:
    if a[0]!=0:continue
    for bb0 in legs:
     if bb0[0]==0:continue
     ps=dict(base);ps.update(legs[a][0]);ps.update(legs[bb0][0]);t=deform_skin(m,ps)[m.triangles];cnt=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wh.intersection_pairs(t)),selector=len(kg.intersection_pairs(t)),interleg=count(t[lm['R']],t[lm['L']]),arms_legs=count(t[am['R']|am['L']],t[lm['R']|lm['L']]));row['full'].append(dict(clutch=a,right=bb0,counts=cnt));skins.append(t.astype(np.float32))
  print('full',roll,gate,row['pairs'],row['full'],flush=True);out.append(row)
 proof=dict(pelvis=H.tolist(),wheel=C.tolist(),recline=0,peak=peak,toe=toe,legs=legrec,rows=out,limit='Provisional ankle targets, actual 3 hanging pedal assembly mounting and surface travel remain unverified. Exact source body fixed, actual current wheel and H6 lever.')
 (p/'road-mustang-mounted-package-screen.json').write_text(json.dumps(proof,indent=2))
 if all(x['pairs'] and all(not any(z['counts'].values()) for z in x['full']) for x in out):np.save(p/'road-mustang-mounted-package-screen-skins.npy',np.array(skins))
if __name__=='__main__':main()
