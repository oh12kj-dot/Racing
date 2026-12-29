"""AX26 seat/back/harness candidate generated from posed human surfaces.
Exact support and belt triangle crossings checked; no physical homologation.
"""
from formula_ax26_adult_candidate import *

def patch_grid(rows, cols, fn):
 pts=np.array([[fn(a,b) for b in cols] for a in rows],float);out=[]
 for i in range(len(rows)-1):
  for j in range(len(cols)-1):
   q=[pts[i,j],pts[i,j+1],pts[i+1,j],pts[i+1,j+1]]
   if np.isfinite(q).all():out.extend([(q[0],q[1],q[2]),(q[2],q[1],q[3])])
 return pts,np.array(out).reshape(-1,3,3)
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--floor',type=float,default=21.);ap.add_argument('--px',type=float,default=144.);ap.add_argument('--out',type=Path,required=True);args=ap.parse_args();p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);proof=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];H,ps,_=pose(m,proof,floor=args.floor,px=args.px);v=deform_skin(m,ps);tri=v[m.triangles];body=TriangleHash(tri,4);ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 torso=v[m.triangles[np.all(np.isin(dom[m.triangles],['pelvis','spine_lower','spine_upper','chest','clavicle_R','clavicle_L']),axis=1)]]
 gz=TriangleHash(tri,3);gx=TriangleHash(tri[:,:,[1,2,0]],3);torso_x=TriangleHash(torso[:,:,[1,2,0]],3)
 def surface(g,a,b,top):
  h=g.vertical_hits(a,b);return (h.max() if top else h.min()) if len(h) else np.nan
 def make(label,rows,cols,g,top,axis,margin=.35):
  for delta in (margin,margin+.3,margin+.6,margin+.9):
   def fn(a,b):
    h=surface(g,a,b,top);
    hs=[surface(g,a+da,b+db,top) for da in (-.25,0.,.25) for db in (-.25,0.,.25)]
    if np.isfinite(h):h=np.nanmax(hs) if top else np.nanmin(hs)
    k=h+(delta if top else -delta)
    return (a,b,k) if axis==2 else (k,a,b)
   pts,t=patch_grid(rows,cols,fn);hit=len(body.intersection_pairs(t))
   if not hit:break
  valid=np.isfinite(pts).all(2);print(label,'margin',delta,'triangles',len(t),'cross',hit,'valid',int(valid.sum()),flush=True)
  return dict(points_cm=[[a.tolist() if np.isfinite(a).all() else None for a in row] for row in pts],triangles=t.tolist(),crossings=hit,margin_cm=delta)
 # Actual pelvis H42.245 and reclined body. Cushion supports butt/thigh
 # underside, back supports the measured posterior torso, not solid ovals.
 cushion=make('cushion',np.arange(32.,60.,1.),np.arange(-12.,13.,1.),gz,False,2)
 # gx query is (Y,Z) rather than (Z,Y).
 back=make('back',np.arange(-10.,10.1,.5),np.arange(27.,44.1,.5),gx,False,0,margin=.15)
 # Local support contact refinement from measured neutral proof. Move only
 # support surface toward skin, undo on exact intersecting corners.
 for label,support,axis,shift in [('cushion',cushion,2,.15),('back',back,0,.10)]:
  if support['crossings']:continue
  base=np.array(support['triangles']);points,ix=np.unique(base.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);off=np.full(len(points),shift)
  for _ in range(3):
   q=points.copy();q[:,axis]+=off;t=q[ix];pair=body.intersection_pairs(t)
   if not len(pair):break
   off[np.unique(ix[pair[:,0]])]=0.
  if not len(pair):
   pts=v[np.all(v>=t.min((0,1))-2,1)&np.all(v<=t.max((0,1))+2,1)];ds=point_surface_dist(pts,t)
   support['triangles']=t.tolist();support['contact_min_cm']=float(ds.min());support['near_le_0_3']=int(sum(ds<=.3));support['crossings']=0
   print(label,'contact',support['contact_min_cm'],'near',support['near_le_0_3'],flush=True)
 belts={}
 for sign in (-1,1):
  # Two broad front straps follow the actual chest surface, spaced away from
  # neck and abdomen centre. Narrow diagnostic path, not accepted harness geometry.
  for delta in (.35,.65,.95,1.25):
   def fn(z,w):
    y=sign*(5.5+(z-29.)*.15)+w
    x=surface(torso_x,y,z,True)
    return (x+delta,y,z)
   pts,t=patch_grid(np.arange(32.,48.,.5),np.array([-1.,0.,1.]),fn);hit=len(body.intersection_pairs(t))
   if not hit:break
  belts[str(sign)]=dict(points_cm=[[a.tolist() if np.isfinite(a).all() else None for a in row] for row in pts],triangles=t.tolist(),crossings=hit,margin_cm=delta);print('belt',sign,'margin',delta,'triangles',len(t),'cross',hit,flush=True)
 # Actual boot toe range; pedal front face placed .15cm beyond foremost skin.
 pedals=[]
 for side,sg in [('R',-1),('L',1)]:
  foot=v[np.isin(dom,['foot_'+side])];top=foot[:,0].max();front=foot[foot[:,0]>top-.7];lo,hi=front.min(0),front.max(0);pedals.append(dict(side=side,face_x=float(top+.15),centre_y=float(sg*9.),centre_z=float((lo[2]+hi[2])/2),toe_min_cm=lo.tolist(),toe_max_cm=hi.tolist()));print('pedal',pedals[-1],flush=True)
 out=dict(cushion=cushion,back=back,belts=belts,pedals=pedals,limitations='exact surfaces neutral candidate; support gap margin sample, no structural or dynamic proof')
 with args.out.open('x',encoding='utf8') as w:json.dump(out,w)
if __name__=='__main__':main()
