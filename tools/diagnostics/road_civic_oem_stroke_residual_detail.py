"""One exact component lineage for failed FL5 neutral clutch and gas contact."""
from road_civic_oem_upright_mounted_endpoints import *
def main():
 p=Path('target/driver-redesign-20261229');pr=json.loads((p/'civic-oem-supported-stroke-pedal-endpoint-screen.json').read_text());m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.asarray(pr['H']);geo=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'))
 q=pr['records'][0];s=q['side'];a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];A,K=np.asarray(q['ankle']),np.asarray(q['knee']);hp=H+r[a];B=rot_y(-q['pitch']);ps={'pelvis':(np.eye(3),H+r['pelvis']),a:(align(r[b]-r[a],K-hp),hp),b:(align(r[c]-r[b],A-K),K),c:(B,A)}
 n=np.array(m.names);dom=n[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];mask=np.all(np.isin(dom[m.triangles],[a,b,c]),axis=1);v=deform_skin(m,ps)[m.triangles][mask]
 details={}
 for n,t in geo.items():
  hit=TriangleHash(t,4.).intersection_pairs(v)
  if len(hit):
   pts=v[np.unique(hit[:,0])].reshape(-1,3);tp=t[np.unique(hit[:,1])].reshape(-1,3);details[n]=dict(cross=len(hit),body=[pts.min(0).tolist(),pts.max(0).tolist()],source=[tp.min(0).tolist(),tp.max(0).tolist()],source_ids=np.unique(hit[:,1]).tolist())
 print('clutch neutral',details,flush=True)
 q=pr['records'][4];k=2;a,b,c=[x+'_L'for x in ('thigh','shin','foot')];A=np.asarray(q['ankle']);B=rot_y(-q['pitch']);rel,tv,ix=boot_geom(m,'L');shape=(tv@B.T)[ix];c,pv,ang,half,tilt=pr['layout']['2'];c,pv=np.asarray(c),np.asarray(pv);t,face,N=plate(c,half,tilt);moving=np.concatenate([t,rod(pv,c+N*half[2],.48)]);th=TriangleHash(moving,2.);A0=A.copy();A0[0]+=q['retreat']
 def rec(xx):
  P=th.intersection_pairs(shape+xx);return dict(ankle=xx.tolist(),plate=int((P[:,1]<80).sum()),rod=int((P[:,1]>=80).sum()),face=int((P[:,1]<20).sum()),edge=int(((P[:,1]>=40)&(P[:,1]<80)).sum()))
 rows=[rec(A),rec(A+np.array([.07,0,0])),rec(A0)]
 print('gas actual collision boundary',rows,flush=True)
 (p/'civic-oem-supported-stroke-residual-detail.json').write_text(json.dumps(dict(clutch=details,gas=rows),indent=2))
if __name__=='__main__':main()
