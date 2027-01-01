"""GT3 combined bilateral pressure/steering, measured fixed-cage exterior and skin self screen."""
from gt3_style1_4_grounded_package import *
from road_gtr_operator_full_static import count

def main():
 for st,prof,H,W,angs in [(1,'bilateral',np.array([-15.,-26.49499893,34.27]),np.array([29.,-26.49499893,78.27]),[0.,-49.07707709118721,50.80245474277833])]:
  q=json.loads((p/f'gt3-style{st}-mounted-pedal-deeper-proof.json').read_text());gop=np.load(p/f'gt3-style{st}-mounted-pedals-deeper.npz')
  if not all(len(x['rows'])==21 and all(z is not None and not(z['boot']+z['fixed']+z['other']+z['operator_hard']+z['boot_hard']) and z['gap']<=.3 for z in x['rows']) for x in q['records'].values()):print(st,'pedal stroke proof bad',flush=True);continue
  _,_,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0;profile=json.loads((p/f'gt3-v17-wheel-contact-style{st}-{prof}.json').read_text())['hands'];fh=TriangleHash(np.concatenate([gop[f'{k}_mount']for k in (0,1)]),2.)
  ps={n:(np.eye(3),H+r[n])for n in ('pelvis','spine_lower','spine_upper','chest','neck','head')}; U=[]
  for a in angs:
   Q=axis_rot([1,0,0],a);whole=dict(ps)
   for s in 'RL':
    gp={n:(Q@np.asarray(q['rotation_from_reference']),W+Q@np.asarray(q['position_cm']))for n,q in profile[s]['wheel_local_joints'].items()};wr,w=gp['hand_'+s];aa=arm_pose(r,s,H,np.eye(3),w,wr,0.,.1,-.42);assert aa
    whole.update(aa[0]);whole.update(gp)
   v=deform_skin(m,whole)[m.triangles];U.append(dict(a=a,ps=whole,arms=TriangleHash(v[arms],3.),wheel=TriangleHash(wl@Q.T+W,3.),skin=v[upper]))
  def decode(z):return {k:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for k,x in z['pose'].items()}
  L=[[decode(z)for z in q['records'][str(k)]['rows']]for k in (0,1)]
  pure={s:np.all(np.sum(np.isin(names,[a+'_'+s for a in ('thigh','shin','foot')])*m.weights,axis=1)[m.triangles]>.9999,axis=1)for s in 'RL'}
  def operator(k,i):
   qq=q['layout'][str(k)];P=np.asarray(qq['pv']);return (gop[f'{k}_move']-P)@rot_y(qq['travel']*i/20.).T+P
  states=list(dict.fromkeys([(i,0)for i in range(21)]+[(0,i)for i in range(21)]+[(20,20),(10,10),(20,10),(10,20)]));rows=[];skins=[]
  for i,j in states:
   v=deform_skin(m,{**U[0]['ps'],**L[0][i],**L[1][j]})[m.triangles];vv=v[low];rr=v[pure['R']];ll=v[pure['L']]
   exact_lows=[deform_skin(m,{**u['ps'],**L[0][i],**L[1][j]})[m.triangles][low]for u in U]
   c=dict(hard={k:len(ch.intersection_pairs(vv))for k,ch in hard.items()},wheel=[len(u['wheel'].intersection_pairs(vv))for u in U],arms=[len(u['arms'].intersection_pairs(z))for u,z in zip(U,exact_lows)],legs=count(rr,ll),mount=len(fh.intersection_pairs(vv)),op_hard=[sum(len(h.intersection_pairs(operator(k,ij)))for h in hard.values())for k,ij in enumerate((i,j))],pedals=[len(TriangleHash(operator(k,ij),2.).intersection_pairs(vv))for k,ij in enumerate((i,j))])
   row=dict(pair=[i,j],counts=c);rows.append(row);skins.append(vv.astype(np.float32));bad=any(flat for z in c.values() for flat in (z.values()if isinstance(z,dict)else z if isinstance(z,list)else [z]));print(st,i,j,'bad'if bad else 'pass',c if bad else '',flush=True)
   if bad:break
  # Exact upper and pressure lower meshes retained for downstream seat/trim.
  out=dict(style=st,H=H.tolist(),W=W.tolist(),angles=angs,states=len(states),rows=rows,pass_all=len(rows)==len(states) and all(not any(flat for z in row['counts'].values()for flat in (z.values()if isinstance(z,dict)else z if isinstance(z,list)else [z]))for row in rows),upper_poses=[{n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y) in z['ps'].items()}for z in U])
  (p/f'gt3-style{st}-paired-deeper-outboard-synchronized-proof.json').write_text(json.dumps(out,indent=2));np.savez_compressed(p/f'gt3-style{st}-paired-deeper-outboard-synchronized-skins.npz',lower=np.asarray(skins),upper=np.array([u['skin']for u in U]),neutral=deform_skin(m,{**U[0]['ps'],**L[0][0],**L[1][0]})[m.triangles])
if __name__=='__main__':main()
