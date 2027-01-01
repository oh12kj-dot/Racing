"""Classify V22 Cayman neutral physical roots; fixed real source H/feet, no
new shape or station adopted. Linked steering-column tilt/reach constraint.
"""
from road_v22_cayman_true_neutral import *
def main():
 P,geo,meta,Q0,W0,local,log=read_road_neutral('cayman');H,roof=roof_h(P['pelvis'][1],geo);N=trunk(H);hd=head_mesh(N);hit=TriangleHash(geo['trim'],4.).intersection_pairs(hd);rows=np.unique(hit[:,1]);ht=geo['trim'][rows];print('HEAD_TRIM',len(hit),len(rows),ht.min((0,1)),ht.max((0,1)),rows[:70].tolist(),flush=True)
 contact,park,op,meshes=boots(geo);foot=[contact('L',2,0.),contact('L',1,1.),park()];print('FEET',[q[2]if q else None for q in foot],flush=True)
 lower={}
 for k,f in [('gas',foot[0]),('brake',foot[1])]:
  if f is None:continue
  O=trunk(H);O.update(legs(O,H,'L',*f[:2],P)[0]);O.update(legs(O,H,'R',*foot[2][:2],P)[0]);v=deform_skin(M22,O)[G[np.isin(tag22,['Rhip','Lhip','Rleg','Lleg'])]];g={key:len(TriangleHash(t,5.).intersection_pairs(v))for key,t in geo.items()if key not in ['wheel','Cushion','Back','Head']}
  try:base=low_base(v,geo)[2]
  except ValueError as e:base={'reject':str(e)}
  print('LOWER',k,g,base,flush=True);lower[k]=(g,base)
 root=np.array([33.,-37.,72.]);L=np.linalg.norm(W0-root);axis=unit(root-W0);profile=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];top=section(local,np.pi/2.)[0]
 def evalt(th):
  B=rot_y(th);Q=B@Q0;a=B@axis;W=root-L*a;gp=old_to_new_grip(profile,Q,W);vals=[];dist=lambda ang:np.sqrt(armL[0]**2+armL[1]**2-2*armL[0]*armL[1]*np.cos(np.radians(ang)))
  for s in 'RL':
   S=N['upperarm_'+s][1];d=gp['hand_'+s][1]-S;u=W+Q@top-S;rr=joint_shift_interval(d,a,dist(95),dist(120));ur=shift_to_distance(u,a,dist(150));vals.append((rr,ur))
  if any(x[0]is None or x[1]is None for x in vals):return -999,None
  lo=max(x[0][0]for x in vals);hi=min(min(x[0][1],x[1])for x in vals);return hi-lo,(lo,hi,W,Q,vals)
 bounds={str(x):evalt(x)[0]for x in (-15.,-10.,-5.,0.,5.,10.,15.)};roots=[]
 for x in (-15.,15.):
  if evalt(x)[0]>=0:
   rt=brentq(lambda a:evalt(a)[0],min(x,0.),max(x,0.));roots.append(rt)
 print('LINKED_COLUMN',bounds,roots,flush=True)
 ans={}
 if roots:
  delta=min(roots,key=abs)+np.sign(min(roots,key=abs))*.1;gap,e=evalt(delta);lo,hi,W1,Q1,vals=e;shift=float(np.clip(0.,lo,hi));a=rot_y(delta)@axis;wn=W1+shift*a;ans=dict(minimum_tilt_deg=delta,shaft_axial_change=shift,new_W=wn.tolist(),new_Q=Q1.tolist(),root=root.tolist(),source_length=L,new_length=float(np.linalg.norm(root-wn)),interval=[lo,hi]);print('LINKED',ans,flush=True)
 out=dict(roof=roof,head_trim_hit_pairs=len(hit),head_trim_face_ids=rows.tolist(),head_trim_bounds=[ht.min((0,1)).tolist(),ht.max((0,1)).tolist()],feet=[q[2]if q else None for q in foot],lower=lower,linked_column_bracket=bounds,linked_column=ans)
 (p/'v22-cayman-true-root-classification.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()
