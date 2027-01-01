"""Exact targeted full skin check: grounded heel platform and legal calibrated grip."""
from gt3_style1_4_grounded_package import *
def main():
 rows=[]
 for st,prof,configs in [(1,'bilateral',[(-29,34.27,15,78.27,0),(-25,34.27,19,78.27,0),(-25,34.27,19,78.27,-5)]),(4,'plane-separate',[(17,24,51,74,0),(17,24,55,68,-5),(12,24,50,68,-5)])]:
  _,H0,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0; profile=json.loads((p/f'gt3-v17-wheel-contact-style{st}-{prof}.json').read_text())['hands'];slot={1:2,4:5}[st];angles=[0.]
  for turn in ('turnpos','turnneg'):
   cs=next(q for q in csv.DictReader((p/f'runtime-gt3-allpose-export/cockpit.allpose.s{slot}-{turn}.controls.csv').open())if int(q['style'])==st and int(q['kind'])==0);angles.append(np.degrees(2*np.arctan2(float(cs['qx']),float(cs['qw']))))
  for hx,hz,wx,wz,lean in configs:
   H=np.array([hx,W0[1],hz]);W=np.array([wx,W0[1],wz]);B=rot_y(lean);HH=H+r['spine_lower']-B@r['spine_lower'];ps={'pelvis':(np.eye(3),H+r['pelvis'])};ps.update({n:(B,HH+B@r[n])for n in ('spine_lower','spine_upper','chest')});nk=HH+B@r['neck'];ps['neck']=(np.eye(3),nk);ps['head']=(np.eye(3),nk+r['head']-r['neck']);floor=21.0 if st==1 else 10.5;ankles=[]
   for s,sg in zip('RL',(-1,1)):
    a,b,c=[z+'_'+s for z in ('thigh','shin','foot')];h=H+r[a];rel,_,_=boots[s];pitch=40.;Q=rot_y(-pitch);rv=rel@Q.T;T=np.array([hx+61,H[1]+sg*9.5,floor-rv[:,2].min()+.06]);K,ka=chain(h,T,np.array([.8,sg*.12,1.]),43.5,43.);ps.update({a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],T-K),K),c:(Q,T)});ankles.append(dict(side=s,position=T.tolist(),knee=ka))
   rec=dict(style=st,H=H.tolist(),W=W.tolist(),lean=lean,ankles=ankles,platform_z=floor,boot_pitch=40.,samples=[])
   for a in angles:
    Q=axis_rot([1,0,0],a);wh=TriangleHash(wl@Q.T+W,3.);whole=dict(ps);details={}
    for s in 'RL':
     gp={n:(Q@np.asarray(q['rotation_from_reference']),W+Q@np.asarray(q['position_cm']))for n,q in profile[s]['wheel_local_joints'].items()};wr,w=gp['hand_'+s];opts=[]
     for pro in (0.,5.):
      for pole in (-.7,-.45,-.2,.1):
       aa=arm_pose(r,s,HH,B,w,wr,pro,pole,-.42)
       if aa:opts.append((aa[1],aa,pro,pole))
     if not opts:break
     _,aa,pro,pole=min(opts,key=lambda q:q[0]);whole.update(aa[0]);whole.update(gp);details[s]=dict(elbow=aa[2],wrist=aa[3],pro=pro,pole=pole)
    if len(details)!=2:rec['samples'].append(dict(angle=a,fail='arms'));continue
    t=deform_skin(m,whole)[m.triangles];cnt={k:len(ch.intersection_pairs(t))for k,ch in hard.items()};cnt['wheel']=len(wh.intersection_pairs(t));cnt['wheel_outer']=sum(len(ch.intersection_pairs(wl@Q.T+W))for ch in hard.values());hits={}
    for k in ('body','roll_cage','wheel'):
     ch=wh if k=='wheel' else hard[k]; pair=ch.intersection_pairs(t)
     if len(pair):
      ids=np.unique(pair[:,0]);z=t[ids].reshape(-1,3);hits[k]=dict(bounds=[z.min(0).tolist(),z.max(0).tolist()],lower=int(np.sum(low[ids])),total=len(ids))
    rec['samples'].append(dict(angle=a,counts=cnt,details=details,hits=hits))
   rows.append(rec);print(rec,flush=True);(p/'gt3-style1-4-grounded-package-targeted.json').write_text(json.dumps(rows,indent=2))
   if all('counts'in q and not any(q['counts'].values())for q in rec['samples']):break
if __name__=='__main__':main()
