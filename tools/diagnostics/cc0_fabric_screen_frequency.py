"""Read-only material/UV lineage and camera-space sampling diagnostic for V9."""
from pathlib import Path
import json,io,hashlib,sys
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from road_v2_geometry import _load_glb,_accessor
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
g,b=_load_glb(D/'single-178-clothed-official-revised-v9.glb')
a=np.load(D/'single-178-clothed-official-revised-v9.npz')
ps=json.loads((D/'cc0-crest-native-diagnostic-replay.json').read_text())['samples']['overlap1532']
R=np.array([ps['pose'][n]['rotation_from_reference']for n in a['names']]);Q=np.array([ps['pose'][n]['position_cm']for n in a['names']]);rest=a['rest_positions']
# Exact FigureInspectView and known actual Crest source frame scale.
W=np.array([-.661402,-28.495,87.43165]);S=np.array([1.04562736,1.,1.])
eye=(W+[-7.,63.,10.])*S;target=(W+[-35.,0.,-19.])*S
unit=lambda x:x/np.linalg.norm(x)
F=unit(target-eye);right=unit(np.cross([0,0,1.],F));up=unit(np.cross(F,right));focal=1600*16/23.76
P=[];UV=[];T=[];Mat=[];offset=0;src=[]
for prim in g['meshes'][0]['primitives']:
 k=prim['material'];x=prim['attributes'];v=_accessor(g,b,x['POSITION'])[:,[0,2,1]].astype(float)*100
 for i,c in enumerate([1.,ps['pressure_brake'],ps['pressure_gas']]):v+=_accessor(g,b,prim['targets'][i]['POSITION'])[:,[0,2,1]]*100*c
 j=_accessor(g,b,x['JOINTS_0']).astype(int);w=_accessor(g,b,x['WEIGHTS_0']).astype(float)
 X=((np.einsum('nkij,nkj->nki',R[j],v[:,None,:]-rest[j])+Q[j])*w[:,:,None]).sum(1)
 cam=(X*S-eye)@np.column_stack([right,up,F])
 assert np.isfinite(cam).all()
 P.append(cam);UV.append(_accessor(g,b,x['TEXCOORD_0']).astype(float));t=_accessor(g,b,prim['indices']).reshape(-1,3)+offset;T.append(t);Mat.extend([k]*len(t));offset+=len(cam)
P=np.concatenate(P);UV=np.concatenate(UV);T=np.concatenate(T);Mat=np.asarray(Mat)
# Exact perspective-correct UV across same approximate camera, not UE rendering.
xy=P[:,:2]/P[:,2,None]*focal;xy[:,0]+=800;xy[:,1]=450-xy[:,1]
patches={'chest':(370,265,555,420),'shoulder':(330,235,470,330),'forearm':(825,520,1005,625)}
img=np.array(Image.open(D/'runtime-cc0-final-overlap1532/m3_human.png').convert('RGB'),float)
def fft(q):
 g=q-gaussian_filter(q,8);g*=np.outer(np.hanning(g.shape[0]),np.hanning(g.shape[1]));F=np.abs(np.fft.fftshift(np.fft.fft2(g)))**2
 fy=np.fft.fftshift(np.fft.fftfreq(g.shape[0]));fx=np.fft.fftshift(np.fft.fftfreq(g.shape[1]));xx,yy=np.meshgrid(fx,fy);r=np.sqrt(xx**2+yy**2);F[(r<.025)|(r>.45)]=0
 i=np.argmax(F);y,x=np.unravel_index(i,F.shape)
 return [float(fx[x]),float(fy[y]),float(1/r[y,x])]
res={}
for name,(x0,y0,x1,y1)in patches.items():
 h=y1-y0;ww=x1-x0;buf=np.full((h,ww),np.inf);umap=np.full((h,ww,2),np.nan);mmat=np.full((h,ww),-1)
 for t,k in zip(T,Mat):
  if np.any(P[t,2]<=1):continue
  a0,b0,c0=xy[t];xmin=max(x0,int(np.floor(min(a0[0],b0[0],c0[0]))));xmax=min(x1-1,int(np.ceil(max(a0[0],b0[0],c0[0]))));ymin=max(y0,int(np.floor(min(a0[1],b0[1],c0[1]))));ymax=min(y1-1,int(np.ceil(max(a0[1],b0[1],c0[1]))))
  if xmin>xmax or ymin>ymax:continue
  den=(b0[1]-c0[1])*(a0[0]-c0[0])+(c0[0]-b0[0])*(a0[1]-c0[1])
  if abs(den)<1e-9:continue
  y,x=np.mgrid[ymin:ymax+1,xmin:xmax+1];x=x+.5;y=y+.5
  l=((b0[1]-c0[1])*(x-c0[0])+(c0[0]-b0[0])*(y-c0[1]))/den;m=((c0[1]-a0[1])*(x-c0[0])+(a0[0]-c0[0])*(y-c0[1]))/den;n=1-l-m
  B=np.stack([l,m,n],axis=2)/P[t,2];z=1/B.sum(2);B*=z[:,:,None]
  sl=(slice(ymin-y0,ymax-y0+1),slice(xmin-x0,xmax-x0+1));mask=(l>=0)&(m>=0)&(n>=0)&(z<buf[sl])
  if not mask.any():continue
  buf[sl][mask]=z[mask];umap[sl][mask]=B[mask]@UV[t];mmat[sl][mask]=k
 mask=mmat==0
 # Use only adjacent same garment material; exclude chart seam jumps.
 dx=umap[1:-1,2:]-umap[1:-1,:-2];dy=umap[2:,1:-1]-umap[:-2,1:-1]
 valid=mask[1:-1,1:-1]&mask[1:-1,2:]&mask[1:-1,:-2]&mask[2:,1:-1]&mask[:-2,1:-1]
 valid&=(np.linalg.norm(dx,axis=2)<.5)&(np.linalg.norm(dy,axis=2)<.5)
 jx=dx[valid]/2;jy=dy[valid]/2
 f0=np.sqrt(jx[:,0]**2+jy[:,0]**2);f1=np.sqrt(jx[:,1]**2+jy[:,1]**2)
 # UV gradients give physical 128px tile period screen pixels; 8 yarn repeats per tile.
 report=dict(coverage=float(mask.mean()),valid_derivatives=int(sum(valid.ravel())),actual_image_fft=fft(img[y0:y1,x0:x1].mean(2)),raw_image_mean_rgb=img[y0:y1,x0:x1].mean((0,1)).tolist())
 if len(f0):
  report.update(tile_period_u_px=np.percentile(1/f0,[5,50,95]).tolist(),tile_period_v_px=np.percentile(1/f1,[5,50,95]).tolist(),yarn_period_u_px=np.percentile(1/(8*f0),[5,50,95]).tolist(),yarn_period_v_px=np.percentile(1/(8*f1),[5,50,95]).tolist(),median_du_dx_dy=[float(np.median(jx[:,0])),float(np.median(jy[:,0]))],median_dv_dx_dy=[float(np.median(jx[:,1])),float(np.median(jy[:,1]))])
 res[name]=report
print(json.dumps(dict(camera_eye=eye.tolist(),camera_target=target.tolist(),patches=res,limitation='Perspective from source FigureInspectView and native-compatible pose, not actual GPU UV readback; screen coverage confirms approximate alignment only.'),indent=2))
(D/'cc0-v9-fabric-native-screen-frequency-proof.json').write_text(json.dumps(dict(camera_eye=eye.tolist(),camera_target=target.tolist(),patches=res,limitation='Perspective from source FigureInspectView and native-compatible pose, not actual GPU UV readback.'),indent=2))
