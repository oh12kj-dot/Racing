"""Grounded fore-aft GT3 race pedal-box adjusted against arm/thigh envelope."""
from gt3_style1_4_grounded_package import *
from road_gtr_operator_full_static import count
def main():
 for st,dx,prof in [(1,8.,'bilateral'),(4,12.,'plane-separate')]:
  q=json.loads((p/f'gt3-style{st}-mounted-pedal-complete-proof.json').read_text());old=np.load(p/f'gt3-style{st}-mounted-pedals-complete.npz');up=json.loads((p/f'gt3-style{st}-paired-pressure-proof.json').read_text());H=np.asarray(q['H']);W=np.asarray(q['W']);_,_,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0
  U=[];L=[]
  for ang,ps in zip(up['angles'],up['upper_poses']):
   P={n:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for n,x in ps.items()};v=deform_skin(m,P)[m.triangles];U.append(dict(arms=TriangleHash(v[arms],3.),wheel=TriangleHash(wl@axis_rot([1,0,0],ang).T+W,3.),ps=P))
  trans=np.array([dx,0.,0.]);geo={k:old[k]+trans for k in old.files};fixed=TriangleHash(np.concatenate([geo[f'{k}_mount']for k in (0,1)]),2.)
  for k,s in enumerate('RL'):
   spec=q['layout'][str(k)];spec['c']=(np.asarray(spec['c'])+trans).tolist();spec['pv']=(np.asarray(spec['pv'])+trans).tolist();a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];h=H+r[a];l=[]
   for z in q['records'][str(k)]['rows']:
    T=np.asarray(z['ankle'])+trans;pole=np.array([.8,(-.12 if k==0 else .12),1.]);sol=chain(h,T,pole,43.5,43.)
    if not sol:raise ValueError('no leg reach')
    K,ka=sol;P={a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],T-K),K),c:(rot_y(-z['pitch']),T)};z.update(ankle=T.tolist(),knee=K.tolist(),knee_deg=ka,pose={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y) in P.items()});l.append(P)
   L.append(l)
  pure={s:np.all(np.sum(np.isin(names,[a+'_'+s for a in ('thigh','shin','foot')])*m.weights,axis=1)[m.triangles]>.9999,axis=1)for s in 'RL'}
  def operator(k,i):
   qq=q['layout'][str(k)];P=np.asarray(qq['pv']);return (geo[f'{k}_move']-P)@rot_y(qq['travel']*i/20.).T+P
  rows=[]
  for i,j in [(0,0),(20,0),(0,20),(20,20)]:
   v=deform_skin(m,{**U[0]['ps'],**L[0][i],**L[1][j]})[m.triangles];vv=v[low];rr=v[pure['R']];ll=v[pure['L']]
   c=dict(hard={k:len(ch.intersection_pairs(vv))for k,ch in hard.items()},wheel=[len(u['wheel'].intersection_pairs(vv))for u in U],arms=[len(u['arms'].intersection_pairs(vv))for u in U],legs=count(rr,ll),mount=len(fixed.intersection_pairs(vv)),pedals=[len(TriangleHash(operator(k,ij),2.).intersection_pairs(vv))for k,ij in enumerate((i,j))],op_hard=[sum(len(h.intersection_pairs(operator(k,ij)))for h in hard.values())for k,ij in enumerate((i,j))])
   row=dict(pair=[i,j],counts=c);rows.append(row);print(st,dx,row,flush=True)
  q['fore_aft_cm']=dx;q['corner_checks']=rows;q['mount_hard']={str(k):sum(len(h.intersection_pairs(geo[f'{k}_mount']))for h in hard.values())for k in (0,1)}
  (p/f'gt3-style{st}-mounted-pedal-deeper-proof.json').write_text(json.dumps(q,indent=2));np.savez(p/f'gt3-style{st}-mounted-pedals-deeper.npz',**geo)
if __name__=='__main__':main()
