"""True inner roof and parked source foot geometry; no speculative trim cut."""
from road_v22_cayman_true_neutral import *
def main():
 P,geo,meta,Q0,W0,local,log=read_road_neutral('cayman');Hout,roof=roof_h(P['pelvis'][1],geo);N=trunk(Hout)
 h=TriangleHash(np.concatenate([geo['shell'],geo['glass'],geo['trim']]),4.)
 vals=[]
 for q in head_mesh(N).reshape(-1,3)[::3]:
  a=h.vertical_hits(q[0],q[1]);a=a[a>=105.]
  if len(a):vals.append((float(a.min()-q[2]),q.tolist(),a.tolist()))
 witness=min(vals,key=lambda x:x[0]);H=Hout+np.array([0.,0.,min(0,witness[0]-.3)]);N=trunk(H);hd=head_mesh(N)
 head={k:len(TriangleHash(geo[k],4.).intersection_pairs(hd))for k in ('shell','glass','trim')}
 print('INNER',H.tolist(),witness,head,flush=True)
 contact,park,op,meshes=boots(geo)
 # The real parked toe was obstructed only after corrected gear length; move
 # resting ankle rearwards by the exact toe-box extension so old toe position
 # is preserved, actual floor remains, not pedal repositioning.
 Ank,Q,old=park();Ank=Ank-np.array([1.739511184651498,0.,0.]);v,ix=foot_block('R');vv=v@Q.T+Ank;t=vv[ix];fhash=TriangleHash(geo['trim'],3.);gaps=[]
 for x in vv[(v[:,0]<8)&(v[:,2]<v[:,2].min()+1.2)]:
  z=fhash.vertical_hits(x[0],x[1]);z=z[(z>=13.)&(z<=22.)]
  if len(z):gaps.append(float(x[2]-max(z)))
 parkproof=dict(ankle=Ank.tolist(),hard=len(TriangleHash(np.concatenate([geo['shell'],geo['glass'],geo['trim']]),5.).intersection_pairs(t)),pedals=sum(len(TriangleHash(op(j,0.),2.).intersection_pairs(t))for j in (0,1,2)),heel_gap=min(gaps,default=999.),heel_near=sum(0.<=g<=.3 for g in gaps))
 print('PARK',parkproof,flush=True)
 lo={}
 for name,k,t0 in [('gas',2,0.),('brake',1,1.)]:
  L=contact('L',k,t0);O=trunk(H);aa,aj=legs(O,H,'L',*L[:2],P);bb,bj=legs(O,H,'R',Ank,Q,P);O.update(aa);O.update(bb);v=deform_skin(M22,O)[G[np.isin(tag22,['Rhip','Lhip','Rleg','Lleg'])]]
  try:b0=low_base(v,geo)[2]
  except ValueError as e:b0={'reject':str(e)}
  row=dict(legs=[aj,bj],hard={s:len(TriangleHash(geo[s],5.).intersection_pairs(v))for s in ('shell','glass','trim','FloorTracks','UpperBridge')},base=b0)
  lo[name]=row;print(name,row,flush=True)
 # Diagnostic absolute upper straight reach, not operational acceptance.
 root=np.array([33.,-37.,72.]);shaft=unit(root-W0)
 profile=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];gp=old_to_new_grip(profile,Q0,W0);top=section(local,np.pi/2.)[0];dist=lambda e:np.sqrt(armL[0]**2+armL[1]**2-2*armL[0]*armL[1]*np.cos(np.radians(e)));ss=[]
 for s in 'RL':
  G0=N['upperarm_'+s][1];r0=joint_shift_interval(gp['hand_'+s][1]-G0,shaft,dist(95.),dist(120.));upper=W0+Q0@top-G0;bounds=[shift_to_distance(upper,shaft,x)for x in (dist(150.),sum(armL)-.005,sum(armL))]
  ss.append(dict(side=s,neutral_range=r0,top_elbow150_max=bounds[0],top_near_straight_max=bounds[1],top_absolute_max=bounds[2],upper_distance=float(np.linalg.norm(upper)),GH=G0.tolist()))
 print('STRAIGHT',ss,flush=True)
 out=dict(outer_roof=roof,inner_roof=dict(witness=witness,H=H.tolist(),exact_head=head),park=parkproof,lower=lo,stock_axis_upper_diagnostic=ss)
 (p/'v22-cayman-inner-roof-true-park-proof.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()

