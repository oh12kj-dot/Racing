"""Measured outboard elbow-plane correction, fixed V17 grip and grounded deeper pedals."""
from gt3_style1_4_grounded_package import *
def main():
 for st,prof in [(4,'plane-separate')]:
  q=json.loads((p/f'gt3-style{st}-mounted-pedal-deeper-proof.json').read_text());H=np.asarray(q['H']);W=np.asarray(q['W']);angs=[0.,-49.07707709118721,50.80245474277833]if st==1 else [0.,-50.80245474277833,43.746875194804794]
  _,_,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0;profile=json.loads((p/f'gt3-v17-wheel-contact-style{st}-{prof}.json').read_text())['hands'];B=rot_y(-5.);HH=H+r['spine_lower']-B@r['spine_lower'];base={'pelvis':(np.eye(3),H+r['pelvis'])};base.update({n:(B,HH+B@r[n])for n in ('spine_lower','spine_upper','chest')});nk=HH+B@r['neck'];base['neck']=(np.eye(3),nk);base['head']=(np.eye(3),nk+r['head']-r['neck']);rows=[]
  L={}
  for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
  for ang in angs:
   wh=TriangleHash(wl@axis_rot([1,0,0],ang).T+W,3.);Q=axis_rot([1,0,0],ang);options=[]
   for pole,px in [(.1,-.42),(.35,-.42)]:
    ps=dict(base);opts={}
    for s in 'RL':
     gp={n:(Q@np.asarray(z['rotation_from_reference']),W+Q@np.asarray(z['position_cm']))for n,z in profile[s]['wheel_local_joints'].items()};wr,w=gp['hand_'+s];aa=arm_pose(r,s,HH,B,w,wr,0.,pole,px)
     if not aa:break
     ps.update(aa[0]);ps.update(gp);opts[s]=dict(elbow=aa[2],wrist=aa[3],pole=pole,px=px)
    if len(opts)!=2:continue
    v=deform_skin(m,{**ps,**L})[m.triangles];a=v[arms];vv=v[low];ct={k:len(ch.intersection_pairs(v[upper]))for k,ch in hard.items()};ct['wheel']=len(wh.intersection_pairs(a));ct['arm_lower']=len(TriangleHash(a,3.).intersection_pairs(vv));metric=sum(ct.values());rec=dict(angles=ang,counts=ct,opts=opts,upper_poses={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y) in ps.items()});options.append((metric,rec));print(st,ang,pole,px,ct,flush=True)
    if metric==0:break
   if not options:rows.append(dict(angle=ang,failed='arms'));continue
   rows.append(min(options,key=lambda z:z[0])[1])
  (p/f'gt3-style{st}-reclined-outboard-proof.json').write_text(json.dumps(rows,indent=2))
if __name__=='__main__':main()
