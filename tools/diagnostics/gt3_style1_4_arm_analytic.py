from gt3_style1_4_grounded_package import *
for st,prof,hx,hz,wx,lean in [(1,'bilateral',-29,34.27,-3,0),(4,'plane-separate',17,24,51,0)]:
 _,H0,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');profile=json.loads((p/f'gt3-v17-wheel-contact-style{st}-{prof}.json').read_text())['hands'];slot={1:2,4:5}[st]; angles=[0.]
 for turn in ('turnpos','turnneg'):
  cs=next(q for q in csv.DictReader((p/f'runtime-gt3-allpose-export/cockpit.allpose.s{slot}-{turn}.controls.csv').open())if int(q['style'])==st and int(q['kind'])==0);angles.append(np.degrees(2*np.arctan2(float(cs['qx']),float(cs['qw']))))
 rows=[]
 for hx0 in ([hx,hx+4,hx-4]if st==1 else [hx,hx-5,hx+5]):
  for dx in ([34,39,44]if st==1 else [30,34,38]):
   for z in (44,48,52,56):
    for lean in (0,5,-5):
     H=np.array([hx0,W0[1],hz]);W=H+np.array([dx,0,z]);B=rot_y(lean);HH=H+r['spine_lower']-B@r['spine_lower'];best=[]
     if st==4 and W[0]>56:continue
     for a in angles:
      Q=axis_rot([1,0,0],a);valid=[]
      for s in 'RL':
       j=profile[s]['wheel_local_joints']['hand_'+s];wr=Q@np.asarray(j['rotation_from_reference']);w=W+Q@np.asarray(j['position_cm']); opts=[]
       for pro in (0.,5.):
        for pole in (-.7,-.45,-.2,.1,.4):
         aa=arm_pose(r,s,HH,B,w,wr,pro,pole,-.42)
         if aa:opts.append((aa[1],aa[2],aa[3],pro,pole))
       if not opts:break
       valid.append(min(opts))
      if len(valid)!=2:break
      best.append(valid)
     if len(best)==3:rows.append(dict(H=H.tolist(),W=W.tolist(),lean=lean,opts=best,score=sum(x[0]for a in best for x in a)))
 rows.sort(key=lambda q:q['score']);print(st,'legal full',len(rows),'first',rows[:5],flush=True)
 (p/f'gt3-style{st}-grounded-arm-analytic.json').write_text(json.dumps(rows,indent=2))
