"""GT3 Flare/Ion: actual shell-grounded floor-hinged pedal fit. Distinct source geometry, exact V17 contact."""
from gt3_style1_4_grounded_package import *
from road_supra_mounted_pedals import plate,rod,box
from road_exact_pedal_face_fit import ray_first_x
from road_gr86_upright_contact_distance import exact_gap

def main():
 for st,H,W,floor,ax,pprof in [(1,np.array([-15.,-26.49499893,34.27]),np.array([29.,-26.49499893,78.27]),21.,46.,'bilateral'),(4,np.array([17.,-28.41160202,24.]),np.array([45.,-28.41160202,65.]),10.5,78.,'plane-separate')]:
  _,_,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};wl=g['wheel_neutral']-W0;angs=[0.,-49.07707709118721,50.80245474277833]if st==1 else [0.,-50.80245474277833,43.746875194804794];wh=[TriangleHash(wl@axis_rot([1,0,0],a).T+W,3.)for a in angs]
  specs={};records={}
  # Preserve source racing pad width and pad height, authored 15/23 degree
  # travel. Ground pivot atop actual shell-clearing floor plate. Source pedal
  # was mislocated and its lever too short for realistic tilted foot.
  for k,s in enumerate('RL'):
   yy=H[1]+(-9.5 if k==0 else 9.5);rel,tv,ix=boots[s];Q=rot_y(-40.);rv=rel@Q.T;az=floor-rv[:,2].min()+.06;boot=(tv@Q.T+np.array([ax,yy,az]))[ix]
   half=(3.05 if k==0 else 1.82,3.8 if k==0 else 4.2,.65);tilt=-50.;c=np.array([ax+15.0,yy,az+8.]);pad,face,N=plate(c,half,tilt);v=rv+np.array([ax,yy,az]);hits=ray_first_x(v,face);good=np.isfinite(hits)
   if not good.any():print(st,k,'no neutral finite face',flush=True);continue
   # Moving plate forward until rear face lies ahead of the actual full boot.
   shift=float(max(v[good,0]-hits[good]))+.06;c[0]+=shift;pad,face,N=plate(c,half,tilt);pivot=np.array([c[0]+2.0,yy,floor+1.8]);lever=rod(pivot,c+N*half[2],.50);op=np.concatenate([pad,lever]);mount=box([pivot[0]-1.5,yy-1.9,floor],[pivot[0]+1.5,yy+1.9,floor+1.25]);specs[k]=dict(c=c,pv=pivot,move=op,face=face,mount=mount,travel=15. if k==0 else 23.)
  if len(specs)!=2:continue
  def op(k,u):
   q=specs[k];rot=rot_y(q['travel']*u);return (q['move']-q['pv'])@rot.T+q['pv'],(q['face']-q['pv'])@rot.T+q['pv']
  fixed=np.concatenate([q['mount']for q in specs.values()]);fh=TriangleHash(fixed,2.)
  for k,s in enumerate('RL'):
   rel,tv,ix=boots[s];hip=H+r['thigh_'+s];yy=H[1]+(-9.5 if k==0 else 9.5);pole=np.array([.8,.12*(-1 if k==0 else 1),1.]);label=['thigh_'+s,'shin_'+s,'foot_'+s];a,b,c=label
   def fit(u,pitch):
    operator,face=op(k,u);th=TriangleHash(operator,2.);Q=rot_y(-pitch);rv=rel@Q.T;z=floor-rv[:,2].min()+.06;vv=rv+np.array([0.,yy,z]);hit=ray_first_x(vv,face);good=np.isfinite(hit)
    if not good.any():return None
    x=float(min(hit[good]-vv[good,0]))-.06;shape=(tv@Q.T)[ix];cross=lambda t:len(th.intersection_pairs(shape+np.array([t,yy,z])))
    if cross(x):
     lo=x-3.;hi=x
     if cross(lo):return None
     for _ in range(14):
      mid=(lo+hi)*.5
      if cross(mid):hi=mid
      else:lo=mid
     x=lo-.06
    T=np.array([x,yy,z]);boot=shape+T;gap=float(exact_gap(boot,face)[3]);sol=chain(hip,T,pole,43.5,43.)
    if not sol:return None
    K,ka=sol;bootcnt=len(th.intersection_pairs(boot));fixedcnt=len(fh.intersection_pairs(boot));oth=len(TriangleHash(op(1-k,0.)[0],2.).intersection_pairs(boot));opcnt=sum(len(h.intersection_pairs(operator))for h in hard.values());bodycnt=sum(len(h.intersection_pairs(boot))for h in hard.values());poses={a:(align(r[b]-r[a],K-hip),hip),b:(align(r[c]-r[b],T-K),K),c:(Q,T)}
    return dict(u=float(u),pitch=pitch,ankle=T.tolist(),knee=K.tolist(),knee_deg=ka,gap=gap,heel_gap=float(z+rv[:,2].min()-floor),boot=bootcnt,fixed=fixedcnt,other=oth,operator_hard=opcnt,boot_hard=bodycnt,pose={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y) in poses.items()})
   opts=[]
   for endpitch in (40.-specs[k]['travel'],40.-specs[k]['travel']*.5,40.):
    q=[fit(u,40.+(endpitch-40.)*u)for u in (0.,1.)]
    if all(q):
     metric=sum(x['boot']+x['fixed']+x['other']+x['operator_hard']+x['boot_hard']+1000*int(x['gap']>.3 or not 20<=x['knee_deg']<=160)for x in q)
     opts.append((metric,endpitch,q))
   if not opts:print(st,k,'no endpoints',flush=True);continue
   score,endpitch,_=min(opts,key=lambda x:x[0]);rows=[fit(u,40.+(endpitch-40.)*u)for u in np.linspace(0.,1.,21)]if score==0 else _
   records[k]=dict(score=score,endpitch=endpitch,rows=rows);print(st,k,'endpoints',score,endpitch,'pivot',specs[k]['pv'],'pad',specs[k]['c'],'samples',len(rows),flush=True)
  out=dict(style=st,H=H.tolist(),W=W.tolist(),floor=floor,layout={str(k):{z:v.tolist()if isinstance(v,np.ndarray)else v for z,v in q.items() if z in ('c','pv','travel')}for k,q in specs.items()},records=records,mount_hard={str(k):sum(len(h.intersection_pairs(q['mount']))for h in hard.values())for k,q in specs.items()});(p/f'gt3-style{st}-mounted-pedal-face-proof.json').write_text(json.dumps(out,indent=2));np.savez(p/f'gt3-style{st}-mounted-pedals-face.npz',**{f'{k}_{z}':q[z]for k,q in specs.items()for z in ('move','face','mount')})
if __name__=='__main__':main()
