"""AX26 candidate shoulder restraints: actual V17 surface and exact skin.
No engineering homologation; rear anchor & hip support are diagnostic visual geometry.
"""
from formula_ax26_seat_support import *
import collections

def strip(pts):
 tr=[]
 for i in range(len(pts)-1):
  for j in range(len(pts[i])-1):
   a,b,c,d=pts[i,j],pts[i,j+1],pts[i+1,j],pts[i+1,j+1]
   if np.isfinite([a,b,c,d]).all():tr.extend([(a,b,c),(c,b,d)])
 return np.asarray(tr)
def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);pr=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];H,ps,_=pose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,));R=rot_y(-50);v=deform_skin(m,ps);q=(v-H)@R;dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles];local=q[m.triangles];body=TriangleHash(local);torso=local[np.any(np.isin(ns,['pelvis','spine_lower','spine_upper','chest','clavicle_R','clavicle_L']),axis=1)];C=np.array([-15.,0,43.]);gx=TriangleHash(torso[:,:,[1,2,0]],3);allg=TriangleHash(local[:,:,[1,2,0]],3);out={}
 for sign in (-1,1):
  delta=.75
  def fn(z,w):
   y=sign*np.interp(z,[8,12,34,43],[2.,5.,6.5,11.5])+w;hs=[gx.vertical_hits(y+a,z+b) for a in (-.2,0,.2) for b in (-.2,0,.2)];h=[x.max() for x in hs if len(x)];return (max(h)+delta,y,z) if h else (np.nan,y,z)
  pts,front=patch_grid(np.arange(8.,43.01,.5),np.linspace(-1.8,1.8,9),fn);pp=[pts[-1]]
  for a in np.linspace(0,np.pi,37)[1:]:
   A=np.array([np.cos(a),0,np.sin(a)]);B=np.array([-np.sin(a),0,np.cos(a)]);rot=np.stack([[0,1,0],B,A],axis=1);ray=TriangleHash((torso-C)@rot,3);line=[]
   for y in sign*11.5+np.linspace(-1.8,1.8,9):
    hh=[ray.vertical_hits(y+dy,d) for dy in (-.15,0,.15) for d in (-.15,0,.15)];h=[x.max() for x in hh if len(x)];line.append(C+np.array([0,y,0])+A*(max(h)+delta) if h else np.full(3,np.nan))
   pp.append(line)
  rear=np.array(pp[-1])@R.T+H;anchor=np.column_stack([np.full(9,-25.),sign*11.5+np.linspace(-1.8,1.8,9),np.full(9,35.)]);anchor_local=(anchor-H)@R
  pp.append(anchor_local);tr=np.concatenate([front,strip(np.array(pp))]);pa=body.intersection_pairs(tr);print(sign,'shoulder+anchor skin pairs',len(pa),collections.Counter(ns[pa[:,1],0]),'anchor',anchor.mean(0),flush=True)
  # Lap belt follows the full mixed-weight skin on frontal rays and then
  # tensions to a lateral attachment. Local relief only at intersecting corners.
  ys=np.arange(0.,22.01,.25);ws=np.linspace(-1.8,1.8,9);P=np.empty((len(ys),len(ws),3))
  for i,y in enumerate(ys):
   for j,w in enumerate(ws):
    z=np.interp(y,[0,13,22],[8,10,8])+w;yy=sign*y;hh=[allg.vertical_hits(yy+a,z+b) for a in (-.15,0,.15) for b in (-.15,0,.15)];h=[x.max() for x in hh if len(x)];P[i,j]=[max(h)+.4 if h else np.nan,yy,z]
  for j in range(len(ws)):
   valid=np.flatnonzero(np.isfinite(P[:,j,0]));end=valid[-1];P[:,j,0]=np.interp(np.arange(len(ys)),np.r_[valid,len(ys)-1] if end<len(ys)-1 else valid,np.r_[P[valid,j,0],max(13.,P[end,j,0])] if end<len(ys)-1 else P[valid,j,0])
  I=np.array([r for i in range(len(ys)-1) for j in range(len(ws)-1) for r in ((i*9+j,i*9+j+1,(i+1)*9+j),((i+1)*9+j,i*9+j+1,(i+1)*9+j+1))]);Q=P.reshape(-1,3);off=np.zeros(len(Q))
  for _ in range(8):
   qq=Q.copy();qq[:,0]+=off;lap_tr=qq[I];lp=body.intersection_pairs(lap_tr)
   if not len(lp):break
   off[np.unique(I[lp[:,0]])]+=.12
  lap_anchor=(qq[-9:]@R.T+H).mean(0);print(sign,'lap skin pairs',len(lp),'local relief',off.max(),'visual anchor',lap_anchor,flush=True)
  out[str(sign)]=dict(shoulder_triangles=(tr@R.T+H).tolist(),skin_pairs=len(pa),anchor_world_cm=anchor.mean(0).tolist(),lap_triangles=(lap_tr@R.T+H).tolist(),lap_pairs=len(lp),lap_anchor_world_cm=lap_anchor.tolist(),max_lap_relief_cm=float(off.max()),limits='actual visual anchors and anti-submarine straps need further seating/fixture proof')
 (p/'formula-ax26-wheel44-harness.json').write_text(json.dumps(out,indent=2),encoding='utf8')
if __name__=='__main__':main()
