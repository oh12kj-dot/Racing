"""FL5 park exact lineage and one anatomically grounded ready-rest alternative."""
from road_civic_approx_coupled_package import *
def main():
 p=Path('target/driver-redesign-20261229');pr=json.loads((p/'civic-approx-mounted-pedal-63-proof.json').read_text());ups=json.loads((p/'civic-approx-coupled-upper-proof.json').read_text());m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.asarray(pr['H']);geo=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'));geo['console_boot_cups']=np.load(p/'civic-oem-console-flank-candidate.npy');floor=TriangleHash(np.concatenate([geo['footwell_extension'],geo['unchanged_before']]),4.);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin');Q,old,_=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755').read_text(),r);n=np.array(m.names)[m.joints];low=['pelvis']+[a+'_'+s for s in ('R','L')for a in ('thigh','shin','foot')];mask=np.any(np.any((m.weights>1e-8)&np.isin(n,low),axis=1)[m.triangles],axis=1);meshes=dict(np.load(p/'civic-approx-mounted-pedal-geometry.npz'));ph=[TriangleHash(meshes['Pedal'+str(k)],3.)for k in range(3)];fh=TriangleHash(np.concatenate([meshes['Mount'+str(k)]for k in range(3)]),3.);base={k:(np.array(z['rotation_from_reference']),np.array(z['position_cm']))for k,z in ups[0]['upper'].items()};cl=np.asarray(pr['records'][0]['ankle']);ga=np.asarray(next(q['ankle']for q in pr['records']if q['pedal']==2 and q['u']==0));B=rot_y(-55.);rel,tv,ix=boot_geom(m,'R');rv=rel@B.T
 def anchor(x,y):
  zs=[]
  for q in rv[rel[:,0]<=10.]:
   xx=x+q[0];yy=y+q[1]
   if 75<=xx<=104 and abs(yy)<=60:zs.append(21.+3.62*np.clip((xx-75.)/9.5,0.,1.)-q[2]+.06)
   elif xx<75:
    hh=floor.vertical_hits(xx,yy);hh=hh[(hh>=14)&(hh<=25.)]
    if len(hh):zs.append(float(max(hh)-q[2]+.06))
  return np.array([x,y,max(zs)])
 rec=[]
 for tag,x,y in [('original',cl[0]-3.,cl[1]-2.),('same-longitudinal-ready',cl[0]-3.,cl[1])]:
  A=anchor(x,y);ps=dict(base);angles=[]
  for s,T in [('R',A),('L',ga)]:
   a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];K,ang=chain(hip,T,old[b][1]-old[a][1],43.5,43.);ps.update({a:(align(r[b]-r[a],K-hip),hip),b:(align(r[c]-r[b],T-K),K),c:(B,T)});angles.append(ang)
  v=deform_skin(m,ps)[m.triangles][mask];hits={}
  for k,t in geo.items():
   pp=TriangleHash(t,4.).intersection_pairs(v)
   if len(pp):
    z=v[np.unique(pp[:,0])].reshape(-1,3);tt=t[np.unique(pp[:,1])].reshape(-1,3);hits[k]=dict(count=len(pp),body=[z.min(0).tolist(),z.max(0).tolist()],source=[tt.min(0).tolist(),tt.max(0).tolist()])
  q=dict(tag=tag,anchor=A.tolist(),angles=angles,hits=hits,pedals=[len(ch.intersection_pairs(v))for ch in ph],mount=len(fh.intersection_pairs(v)),clutch_gap=exact_gap((tv@B.T+A)[ix],meshes['Pedal0'][:20])[3]);rec.append(q);print(q,flush=True)
 (p/'civic-approx-ready-park-lineage.json').write_text(json.dumps(rec,indent=2))
if __name__=='__main__':main()
