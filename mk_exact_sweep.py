from pathlib import Path
p=Path('mc_static_tire_sweep.py');s=p.read_text(encoding='utf-8-sig')
s=s.replace('for new in (False,True):','for new in (True,):')
s=s.replace('centre=84.05 if front else 82.45','''centre=84.05 if front else 82.45
 wa=w-.05;L=25.26
 prof=np.array([[-wa+.66,L],[-wa,r-3.58],[-wa+.44,r-1.53],[-wa+1.9,r-.17],[-wa+3.31,r],[-7.63,r],[-7.44,r-.57],[-6.73,r-.57],[-6.54,r],[-.61,r],[-.40,r-.59],[.40,r-.59],[.61,r],[6.54,r],[6.73,r-.57],[7.44,r-.57],[7.63,r],[wa-2.9,r],[wa-1.34,r-.71],[wa,r-2.66],[wa+.05,L+1.41],[wa-.33,L]])
 def profile_dist(l,z):
  result=np.full(len(l),np.inf);inside=np.zeros(len(l),bool)
  for a,b in zip(prof,np.roll(prof,1,0)):
   l0,z0=a;l1,z1=b;dl,dz=l1-l0,z1-z0
   u=np.clip(((l-l0)*dl+(z-z0)*dz)/(dl*dl+dz*dz),0,1)
   result=np.minimum(result,np.hypot(l-(l0+u*dl),z-(z0+u*dz)))
   if z0!=z1:inside ^= ((z0>z)!=(z1>z))&(l < l0+(z-z0)*dl/(z1-z0))
  return np.where(inside,-result,result)''')
s=s.replace('d=np.minimum(np.maximum(inner,lat),0.)+np.sqrt(np.maximum(inner,0.)**2+np.maximum(lat,0.)**2)','d=profile_dist(yy,rr)')
# Narrow evaluation to the plausible owning surface and toe on the stalk.
s=s.replace('41 if front else 1','25 if front else 1').replace('for dz in (0.,1.5,3.0):','for dz in (0.,1.5,3.):')
Path('mc_tire_exact_sweep.py').write_text(s,encoding='utf8')
