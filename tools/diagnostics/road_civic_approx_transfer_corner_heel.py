"""FL5 transfer heel-support consistency, exact source floor, no collision rerun."""
from road_civic_approx_coupled_package import *
def main():
 p=Path('target/driver-redesign-20261229');q=json.loads((p/'civic-approx-mounted-pedal-63-proof.json').read_text());m=load_v15(p/'driver-crest-v17-anatomical.glb');geo=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'));floor=TriangleHash(np.concatenate([geo['footwell_extension'],geo['unchanged_before']]),4.);rel,tv,ix=boot_geom(m,'L');ep={(r['pedal'],r['u']):r for r in q['records']if r['u']in(0.,1.)}
 g=np.asarray(ep[(2,0.)]['ankle']);b=np.asarray(ep[(1,0.)]['ankle']);G=np.asarray(ep[(2,1.)]['ankle']);B=np.asarray(ep[(1,1.)]['ankle']);safe=min(g[0],b[0])-3.
 def smooth(t):t=np.clip(t,0.,1.);return float(t*t*(3.-2.*t))
 def supported(x,y,pitch):
  rv=rel@rot_y(-pitch).T;z=[]
  for a in rv[rel[:,0]<=10.]:
   xx=x+a[0];yy=y+a[1]
   if 75<=xx<=104 and abs(yy)<=60:z.append(21.+3.62*np.clip((xx-75.)/9.5,0.,1.)-a[2]+.06)
   elif xx<75:
    hits=floor.vertical_hits(xx,yy);hits=hits[(hits>=14)&(hits<=25.)]
    if len(hits):z.append(float(max(hits)-a[2]+.06))
  return max(z)
 out=[]
 for t in (.125,.25,.5,.75,.875,1.):
  d=smooth((t-.25)/.5);x=g[0]+(safe-g[0])*smooth(t/.25) if t<.25 else safe+(b[0]-safe)*smooth((t-.75)/.25) if t>.75 else safe;y=g[1]+(b[1]-g[1])*d;C=np.array([x,y,supported(x,y,55.)]);C=b.copy()if t==1. else C
  wg=1.-smooth(t*4.);wb=smooth((t-.75)*4.)
  for pb,pg in ((0.,1.),(1.,0.),(1.,1.)):
   T=C+pg*wg*(G-g)+pb*wb*(B-b);pitch=55.+pb*wb*(ep[(1,1.)]['pitch']-55.);z=supported(T[0],T[1],pitch);out.append(dict(t=t,brake=pb,gas=pg,position=T.tolist(),pitch=pitch,heel_gap=T[2]-z+.06,needed_z_correction=z-T[2]))
 print(out,flush=True);(p/'civic-approx-transfer-corner-heel-proof.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()
