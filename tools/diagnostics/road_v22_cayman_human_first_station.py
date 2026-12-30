"""Human-first Cayman station: preserve OE-like actual 360mm rim and old
realistic wheel plane, derive center from actual two-link ergonomics and
source-contained physical collinear shaft route, no arbitrary local sweep.
"""
from road_v22_cayman_true_neutral import *
def circle(a,b,r,s):
 d=float(np.linalg.norm(b-a))
 if d>r+s or d<abs(r-s) or d<1e-9:return []
 u=(b-a)/d;x=(r*r-s*s+d*d)/(2*d);h=np.sqrt(max(0,r*r-x*x));m=a+u*x;v=np.array([-u[1],u[0]]);return [m+h*v,m-h*v]
def ray_hits(tri,o,d):
 a=tri[:,1]-tri[:,0];b=tri[:,2]-tri[:,0];p0=np.cross(d,b);det=np.einsum('ij,ij->i',a,p0);valid=abs(det)>1.e-9;iv=np.divide(1.,det,out=np.zeros_like(det),where=valid);q=o-tri[:,0];u=iv*np.einsum('ij,ij->i',q,p0);r=np.cross(q,a);v=iv*(r@d);t=iv*np.einsum('ij,ij->i',b,r);ok=valid&(u>=0)&(v>=0)&(u+v<=1)&(t>0);return [(float(t[i]),int(i),(o+t[i]*d).tolist())for i in np.flatnonzero(ok)]
def main():
 P,geo,meta,Q0,W0,local,log=read_road_neutral('cayman');pr=json.loads((p/'v22-cayman-inner-roof-true-park-proof.json').read_text());H=np.array(pr['inner_roof']['H']);N=trunk(H);gp=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];zero=old_to_new_grip(gp,Q0,np.zeros(3));top=Q0@section(local,np.pi/2.)[0];sg='R';GH=N['upperarm_'+sg][1];hp=zero['hand_'+sg][1];gz=np.array([0,2]);Cn=(GH-hp)[gz];Ct=(GH-top)[gz];dy=W0[1]+hp[1]-GH[1];ty=W0[1]+top[1]-GH[1];ell=lambda a:np.sqrt(armL[0]**2+armL[1]**2-2*armL[0]*armL[1]*np.cos(np.radians(a)));ra=np.sqrt(ell(95.)**2-dy*dy);rb=np.sqrt(ell(120.)**2-dy*dy);rt=np.sqrt(ell(150.)**2-ty*ty)
 o=W0[gz]
 cand=[Cn+ra*unit(o-Cn)]+circle(Cn,Ct,ra,rt)+circle(Cn,Ct,rb,rt)
 def ok(q):return np.linalg.norm(q-Cn)>=ra-.001 and np.linalg.norm(q-Cn)<=rb+.001 and np.linalg.norm(q-Ct)<=rt+.001
 cand=[q for q in cand if ok(q) and q[0]>GH[0] and 49.<q[1]<90.]
 if not cand:return dict(status='REJECT authentic wheel plane no sagittal operating station',circles=[Cn.tolist(),Ct.tolist(),ra,rb,rt])
 q=min(cand,key=lambda x:np.linalg.norm(x-o));W=np.array([q[0],W0[1],q[1]]);newgp=old_to_new_grip(gp,Q0,W);print('ERGONOMIC CENTER',W.tolist(),'delta',(W-W0).tolist(),'neutral/top',[(s,float(np.linalg.norm(newgp['hand_'+s][1]-N['upperarm_'+s][1])),float(np.linalg.norm(W+top-N['upperarm_'+s][1])))for s in 'RL'],flush=True)
 # Source original rod is geometrically inconsistent with wheel shaft normal;
 # replace only that visual rod after exact face lineage match. True local
 # steering wheel remains same OE 36cm rim and same source Q plane.
 root=np.array([33.,-37.,72.]);oldshaft=source_rod(root,W0,4.59,16,1.);err,ix=match(oldshaft,geo['trim']);assert max(err)<.001
 keep=np.ones(len(geo['trim']),bool);keep[ix]=False;trim=geo['trim'][keep];a=Q0[:,0];cross=sorted(ray_hits(trim,W,a));print('COLUMN RAY',cross[:15],flush=True)
 # Only actual instrument/dash envelope x20..45 may anchor column; do not
 # mount arbitrary on body shell, and need exact attachment in generated dash.
 candidates=[p for t,i,p in cross if 20.<=p[0]<=45. and 8.<t<60.]
 if not candidates:return dict(status='REJECT no physical steering column source attachment',newW=W.tolist(),trimray=cross[:20])
 newroot=np.asarray(candidates[0]);sh=source_rod(newroot,W,4.59,16,1.);wheel=local@Q0.T+W;hard={k:len(TriangleHash(geo[k],4.).intersection_pairs(wheel))for k in ('shell','glass')};hard['trim']=len(TriangleHash(trim,4.).intersection_pairs(wheel));mount=dict(shaft_outer=len(TriangleHash(np.concatenate([geo['shell'],geo['glass']]),4.).intersection_pairs(sh)),shaft_trim_contacts=len(TriangleHash(trim,4.).intersection_pairs(sh)),wheel_shaft_contacts=len(TriangleHash(wheel,4.).intersection_pairs(sh)),root=newroot.tolist(),shaft_length=float(np.linalg.norm(newroot-W)))
 print('WHEEL',hard,'MOUNT',mount,flush=True)
 # Natural arm in actual neutral. No extra pose parameter search.
 arm={}
 for s in 'RL':
  a0=natural_arm(N,s,newgp)
  if a0 is None:return dict(status='REJECT natural arm neutral reach',new_W=W.tolist(),wheel_hard=hard,mount=mount,side=s)
  N.update(a0[1]);arm[s]=a0[2]
 N.update(newgp);print('ARM',arm,flush=True)
 contact,park,op,meshes=boots(geo);L=contact('L',2,0.);Ap,Qp,_=park();Ap[0]-=1.739511184651498
 # Physically source-contained parked left foot: use actual clutch side plane
 # plus boot inner-most transverse edge and 0.3cm separation. No arbitrary
 # lateral offsets, preserve heel floor.
 _,ixp=foot_block('R');vp,_=foot_block('R');vv=vp@Qp.T;clutch=op(0,0.);Ap[1]=min(Ap[1],float(clutch[:,:,1].min()-vv[:,1].max()-.3));boot=(vv+Ap)[ixp];fh=TriangleHash(geo['trim'],3.);hh=[]
 for q0 in (vv+Ap)[(vp[:,0]<8)&(vp[:,2]<vp[:,2].min()+1.2)]:
  z=fh.vertical_hits(q0[0],q0[1]);z=z[(z>=13.)&(z<=22.)]
  if len(z):hh.append(float(q0[2]-max(z)))
 park0=dict(ankle=Ap.tolist(),hard=len(TriangleHash(np.concatenate([geo['shell'],geo['glass'],geo['trim']]),4.).intersection_pairs(boot)),pedals=sum(len(TriangleHash(op(i,0.),2.).intersection_pairs(boot))for i in (0,1,2)),heel=min(hh,default=999.))
 if L is None:return dict(status='REJECT gas contact',new_W=W.tolist(),arm=arm,wheel_hard=hard,mount=mount,park=park0)
 knees={}
 for s,foot in [('L',L[:2]),('R',(Ap,Qp))]:
  po,ka=legs(N,H,s,*foot,P);N.update(po);knees[s]=ka
 g={k:v for k,v in geo.items()if k not in ('Cushion','Back','Head','Base','BaseRails','trim','wheel')};g.update(trim=trim,shaft=sh,wheel=wheel);g=controls('cayman',g,dict(gas=0.,brake=0.))
 rr,skin=assess(N,g);print('FULL',rr,flush=True)
 try:base=low_base(skin[:len(G)][np.isin(tag22,['Rhip','Lhip','Rleg','Lleg'])],geo)[2]
 except ValueError as e:base={'reject':str(e)}
 data=dict(status='CANDIDATE DIAGNOSTIC ONLY',H=H.tolist(),new_W=W.tolist(),old_W=W0.tolist(),new_Q=Q0.tolist(),mount=mount,wheel_hard=hard,arms=arm,knees=knees,park=park0,gas=L[2],exact=rr,base=base,pose=enc(N))
 np.savez_compressed(p/'v22-cayman-human-first-body-witness.npz',skin=skin,wheel=wheel,shaft=sh);return data
if __name__=='__main__':
 try:q=main()
 except Exception as e:
  import traceback;traceback.print_exc();q=dict(status='REJECT input/geometry',error=repr(e))
 (p/'v22-cayman-human-first-station-proof.json').write_text(json.dumps(q,indent=2));print(q['status'],flush=True)
