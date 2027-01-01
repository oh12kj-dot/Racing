"""Cayman 6MT source-grounded true toe pocket and distinct mounted pedal components."""
from road_supra_mounted_pedals import plate,box,rod,boot_geom,ray_first_x
from road_supra_z_toeboard_package import clip1,tri
from road_m2_cayman_gas_contact import *

def make_pocket(g):
    y0,y1,z0,z1=-62.,-17.,17.95,53.;cap=np.all(abs(g[:,:,0]-58.)<1e-5,axis=1)&np.all((abs(g[:,:,1])<=69.001)&(g[:,:,2]>=13.999)&(g[:,:,2]<=60.001),axis=1);idx=np.where(cap)[0];assert np.array_equal(idx,np.arange(41179,41197)),(len(idx),idx)
    pieces=[g[~cap]]
    for q in g[cap]:
        l=clip1(q,1,y0,False);rr=clip1(q,1,y1,True);mid=clip1(clip1(q,1,y0,True),1,y1,False)
        for z in (l,rr,clip1(mid,2,z0,False),clip1(mid,2,z1,True)):
            if len(z)>=3:pieces.append(tri(z))
    rear=np.array([[58,y0,z0],[58,y1,z0],[58,y1,z1],[58,y0,z1]]);front=rear.copy();front[:,0]=85.;t=[]
    for i in range(4):
        j=(i+1)%4;t.extend([[rear[i],rear[j],front[i]],[rear[j],front[j],front[i]]])
    pieces.append(np.asarray(t));return np.concatenate(pieces),dict(original_rear_faces=idx.tolist(),terminal_x=85.,opening_y=[y0,y1],opening_z=[z0,z1],returns=t)

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.04.bin');trim,pocket=make_pocket(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],trim]),5.);floor=TriangleHash(trim,3.);spec={};fixed={}
 for k,y in [(0,-48.),(1,-37.),(2,-26.)]:
  c=np.array([77.5 if k==2 else 76.5 if k==1 else 74.5,y,25. if k==2 else 31.]);pv=np.array([81.5,y,18.45 if k==2 else 45.]);a=8. if k==2 else -12.;pad,face,N=plate(c,(3.0 if k==2 else 3.24,5.8 if k==2 else 3.5,.65 if k==2 else .82),29. if k==2 else 0.);moving=np.concatenate([pad,rod(pv,c+N*(.65 if k==2 else .82),.48 if k==2 else .5)]);spec[k]=dict(c=c,pv=pv,a=a,moving=moving,face=face);fixed[k]=box([80.1,y-2.,18.05 if k==2 else 44.3],[84.95,y+2.,18.5 if k==2 else 45.7])
 fh=TriangleHash(np.concatenate(list(fixed.values())),3.);boots={s:boot_geom(m,s)for s in ('R','L')};out={}
 def op(k,t):
  z=spec[k];R=rot_y(z['a']*t);return (z['moving']-z['pv'])@R.T+z['pv'],(z['face']-z['pv'])@R.T+z['pv']
 def fit(k,t,pitch):
  rel,tv,ix=boots['R' if k==0 else 'L'];operator,face=op(k,t);Q=rot_y(-pitch);v=rel@Q.T;z=18.05-float(v[:,2].min());y=spec[k]['c'][1];vv=v+[0,y,z];fr=v[:,0]>v[:,0].max()-5.;hit=ray_first_x(vv[fr],face);good=np.isfinite(hit)
  if not good.any():return None
  A=np.array([float(np.min(hit[good]-vv[fr,0][good]))-.055,y,z]);boot=(tv@Q.T+A)[ix];vb=v+A;gap=float(point_surface_dist(vb,face).min());he=vb[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)];gaps=[]
  for pt in he:
   q=floor.vertical_hits(pt[0],pt[1]);q=q[(q>=13)&(q<=22)]
   if len(q):gaps.append(float(pt[2]-max(q)))
  others=np.concatenate([op(j,0.)[0]for j in spec if j!=k]);return dict(t=float(t),pitch=pitch,ankle=A.tolist(),gap=gap,active=len(TriangleHash(operator,2.).intersection_pairs(boot)),adjacent=len(TriangleHash(others,2.).intersection_pairs(boot)),fixed=len(fh.intersection_pairs(boot)),hard=len(hard.intersection_pairs(boot)),operator_hard=len(hard.intersection_pairs(operator)),heel_min=min(gaps,default=-999),heel_near=sum(0<=g<=.3 for g in gaps),heel_count=len(gaps))
 def valid(q):return q and q['gap']<=.3 and q['heel_min']>=-.005 and q['heel_min']<=.3 and not sum(q[x]for x in ('active','adjacent','fixed','hard','operator_hard'))
 for k in spec:
  choices=[]
  for pitch in ((0.,2.5,-2.5) if k==2 else (2.5,0.,5.)):
   ends=[fit(k,t,pitch)for t in (0.,1.)];print('end',k,pitch,ends,flush=True)
   if all(valid(q)for q in ends):choices.append((max(q['gap']for q in ends)+abs(pitch)*.002,pitch))
  chosen=None
  for _,pitch in sorted(choices):
   rows=[fit(k,t,pitch)for t in np.linspace(0,1,21)]
   if all(valid(q)for q in rows):chosen=rows;break
  out[k]=chosen;print('pedal',k,'PASS',bool(chosen),flush=True)
 proof=dict(pocket={k:v for k,v in pocket.items()if k!='returns'},mount_hard={str(k):len(hard.intersection_pairs(v))for k,v in fixed.items()},pedals=out,layout={k:{'center':v['c'].tolist(),'pivot':v['pv'].tolist(),'travel':v['a']}for k,v in spec.items()},limitations='Source-constrained modeled control dimensions; distinct OEM mount topology, not OEM CAD; no whole leg or seat proof yet.')
 (p/'road-cayman-mounted-pedal-brake-forward-proof.json').write_text(json.dumps(proof,indent=2))
 if not all(out.values())or any(proof['mount_hard'].values()):return
 groups={f'Pedal{k}':v['moving']for k,v in spec.items()};groups.update({f'Mount{k}':v for k,v in fixed.items()});np.savez(p/'road-cayman-mounted-pedal-brake-forward-meshes.npz',**groups);lines=['// Cayman source-confined mounted pedal art candidate; not OEM dimensions.']
 for k,v in spec.items():
  lines +=[f'static const FVector CaymanPedal{k}Pivot=FVector('+','.join(f'{x:.7f}'for x in v['pv'])+');',f'static constexpr double CaymanPedal{k}Travel={v["a"]};']
 for name,t in groups.items():lines +=[f'static constexpr int32 Cayman{name}TriangleCount={len(t)};',f'static const FVector Cayman{name}Triangles[]={{']+['    FVector('+','.join(f'{x:.7f}'for x in q)+'),'for q in t.reshape(-1,3)]+['};']
 (p/'RoadCaymanMountedPedalBrakeForwardCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()



