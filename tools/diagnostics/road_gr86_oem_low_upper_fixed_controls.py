"""GR86 OEM H-point low package: stationary original steering/selector upper feasibility."""
from road_gr86_oem_upright_finite_contact import *
from road_sleeve_clearance import arm_pose
from road_exact_glove_fit import skin_subset
from scipy.spatial.transform import Rotation,Slerp
import re

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[8];_,parts=load_export(p/'runtime-road-camaro-gr86-partition/cockpit.txt.fit-export.08.bin');orig=parts[2]
 u=orig[:,:,1]/78.22;h=(orig[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(orig[:,:,0]-xx),axis=1)<.002
 ids0=np.arange(len(orig));cap=(ids0>=24116)&(ids0<=24133);sel=fas|((ids0>=24116)&(ids0<=24203))|((ids0>=25340)&(ids0<=25385));ease=lambda x:np.clip(x,0,1)**2*(3-2*np.clip(x,0,1))
 def bump(v):
  v=v.copy();x,y,z=v.transpose(2,0,1);v[:,:,0]+=12.*ease((y-10)/7)*ease((68-y)/11)*ease((72-z)/4)*ease((42-x)/10);return v
 def radial(src):
  out=[]
  for a,b,c in src:
   for j in range(16):
    t0=j/16;t1=(j+1)/16;v=a+(b-a)*t0;w=a+(c-a)*t0;v1=a+(b-a)*t1;w1=a+(c-a)*t1;out.append([v,v1,w1]);out.append([v,w1,w])if j else None
  return np.array(out)
 tr=orig.copy();tr[sel]=bump(tr[sel]);current=np.concatenate([tr[~cap],bump(radial(orig[cap]))]);tags=np.concatenate([ids0[~cap],np.repeat(ids0[cap],31)]);assert len(tags)==len(current);dashids=((tags>=24116)&(tags<=24203))|((tags>=25340)&(tags<=25800))|np.isin(tags,ids0[fas]);p0=current[dashids].copy();yy=p0[:,:,1];zz=p0[:,:,2];w=ease((yy-10.)/6.)*ease((66.-yy)/8.);dz=np.where((zz>=42.)&(zz<70.),60.+(zz-42.)*10./28.-zz,0.);p0[:,:,2]+=w*dz;current[dashids]=p0
 # Use exact delivered candidate mesh, not the stale earlier function depth.
 wall=np.all(np.isin(current[:,:,0],[62.,64.]),axis=1);assert wall.sum()==70;toe=np.load(p/'road-gr86-oem-diagram-upright-finite-contact-toeboard.npy');newtrim=np.concatenate([current[~wall],toe])
 hard={k:TriangleHash(v,5.)for k,v in [('shell',parts[1]),('trim',newtrim),('glass',parts[3])]}
 H=np.array([-18.,36.15,39.2]);recline=26.;seat=rot_y(-recline);wheel=f['wheel'];wl=(parts[7]-wheel)@rot_y(14.);selector=f['selector'];kn=parts[8]-selector;wp=json.loads((rf/'exact-glove-v17-gr86-batch.json').read_text())['hands'];kp=json.loads((rf/'exact-glove-v17-gr86-knob-reuse.json').read_text())['knob_local_joints'];names=np.array(m.names)[m.joints];upper_names=[n for n in m.names if not n.startswith(('thigh_','shin_','foot_'))];mask=np.sum(np.isin(names,upper_names)*m.weights,axis=1)>.99999;faces=m.triangles[np.all(mask[m.triangles],axis=1)];ids,ix=np.unique(faces,return_inverse=True);ix=ix.reshape(-1,3)
 scenes=[('neutral',0.,0.,[0.,0.],np.zeros(3)),('deep-peak-negative',-31.068239,0.,[0.,0.],np.zeros(3)),('deep-peak-positive',31.068239,0.,[0.,0.],np.zeros(3))]
 for car in (1,2):
  log=(p/f'runtime-road-deep-and-wrist-diagnostic/cockpit.txt.deep-{car}').read_text();load=np.array([float(re.search('load_'+k+r'=([-\d.]+)',log)[1])for k in 'xyz']);gate=[float(x)for x in re.search(r'gate=([-\d.]+),([-\d.]+)',log).groups()];roll=float(re.search(r'wheel_roll_deg=([-\d.]+)',log)[1]);reach=float(re.search(r' reach=([-\d.]+)',log)[1]);scenes.append((f'actual-held-{car}',roll,reach,gate,load))
 scenes +=[(f'held-corner-{x}-{y}',0.,1.,[x,y],np.zeros(3))for x in (-2.7,2.7)for y in (-4.1,4.1)]
 rows=[]
 for label,roll,reach,gate,load in scenes:
  pp=float(np.clip(load[0]*(.024 if load[0]>=0 else .12),-1.8,.36));rr=float(np.clip(-load[1]*.12,-1.8,1.8));B=rot_y(-pp+3.*reach)@axis_rot([1,0,0],-rr)@seat;hp=H+seat@r['spine_lower']-B@r['spine_lower'];ps={n:(B,hp+B@r[n])for n in ('spine_lower','spine_upper','chest')};ps['pelvis']=(np.eye(3),H+r['pelvis']);look=rot_y(-3.*reach);nk=hp+B@r['neck'];ps['neck']=(look,nk);ps['head']=(look,nk+look@(r['head']-r['neck']))
  Q=rot_y(14.)@axis_rot([1,0,0],-roll);stem=np.array([1.1,0.,-10.]);a=np.r_[np.array(gate)-stem[:2],0.];a[2]=np.sqrt(stem.dot(stem)-a.dot(a));KC=selector+stem+a;KQ=align(-stem,a);arms={}
  for s in ('R','L'):
   j=wp[s]['wheel_local_joints'];G={n:(Q@np.array(v['rotation_from_reference']),wheel+Q@np.array(v['position_cm']))for n,v in j.items()};D,W=G['hand_'+s]
   if s=='R' and reach:
    KG={n:(KQ@np.array(v['rotation_from_reference']),KC+KQ@np.array(v['position_cm']))for n,v in kp.items()}
    if reach==1.:G=KG;D,W=G['hand_R']
    else:
     # Source wrist support interpolation approximation, without partial digit
     # blend/palm compensation. No closed hand geometry claim at partial reach.
     DD,WW=KG['hand_R'];pad=r['hand_R']+unit(r['finger_2_1_R']-r['hand_R'])*5.265
     RV=unit(r['finger_3_1_R']-r['finger_0_1_R']);RU=unit(r['finger_2_1_R']-r['hand_R']);N=np.cross(RU,RV);pad-=N*1.815
     P0=W+D@(pad-r['hand_R']);P1=WW+DD@(pad-r['hand_R']);D=Slerp([0.,1.],Rotation.from_matrix(np.stack([D,DD])))([reach]).as_matrix()[0];W=(1.-reach)*P0+reach*P1+np.array([-6.5,-4.,4.1])*(4.*reach*(1.-reach))+D@(r['hand_R']-pad)
     G={n:(D@R.T@A,W+D@R.T@(v-w0))for n,(A,v)in KG.items() for R,w0 in [KG['hand_R']]}
   opts=[a for pro in(0.,5.)for pole in(-.45,-.2,.12)if(a:=arm_pose(r,s,hp,B,W,D,pro,pole,-.42)) is not None]
   if not opts:
    cl=hp+B@r['clavicle_'+s];sh=hp+B@r['upperarm_'+s];sign=1 if s=='L'else -1;vals=[]
    for pro in(0.,5.):
     S=cl+axis_rot(B@[0.,0.,1.],-sign*pro)@(sh-cl)
     for po in(-.45,-.2,.12):
      root,e,el,err=bounded_chain(S,W,np.array([-.42,sign*po,-1.]),33.9,27.2);wr=angle(W-e,D@unit(r['finger_2_1_'+s]-r['hand_'+s]));vals.append([el,wr,err,pro,po])
    arms[s]={'valid':False,'min_elbow':min(q[0]for q in vals),'closest':min(vals,key=lambda q:max(q[0]-150,0)+max(q[1]-60,0)+100*q[2]),'wrist':W.tolist()};continue
   aa=min(opts,key=lambda q:q[1]);ps.update(aa[0]);ps.update(G);arms[s]=dict(valid=True,elbow=aa[2],wrist=aa[3],err=aa[4],options=len(opts))
  row=dict(label=label,roll=roll,gate=gate,reach=reach,arms=arms)
  if all(x['valid']for x in arms.values()):
   t=skin_subset(m,ids,ps)[ix];row['upper']={k:len(g.intersection_pairs(t))for k,g in hard.items()};row['upper']['wheel']=len(TriangleHash(wl@Q.T+wheel,3.).intersection_pairs(t));row['upper']['selector']=len(TriangleHash(kn@KQ.T+KC,3.).intersection_pairs(t));row['head_max_z']=float(t[np.all(np.isin(np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]] [faces],['head','neck']),axis=1),:,2].max());row['head_gaze_approx']=True
  rows.append(row);print(row,flush=True)
 (p/'road-gr86-oem-low-upper-fixed-controls-proof.json').write_text(json.dumps(dict(H=H.tolist(),recline=recline,wheel=wheel.tolist(),selector=selector.tolist(),results=rows,limits='Source upper skin and fixed operator controls; new OEM-supported lower package used in hard geometry; 26deg OEM neutral recline. Leg/seat/mixed lower and exact partial reach finger transition separate.'),indent=2))
if __name__=='__main__':main()