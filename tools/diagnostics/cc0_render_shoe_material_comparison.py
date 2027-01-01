"""Same-light 3D CPU render of exact final V9 footwear, three material choices."""
from pathlib import Path
import hashlib,json,io
import numpy as np
from PIL import Image,ImageDraw
from road_v2_geometry import _load_glb,_accessor
D=Path('target/driver-redesign-20261229/official-base-human-cc0');O=D/'textile-aramid-matte-candidate'
p=D/'single-178-clothed-official-revised-v9.glb';assert hashlib.sha256(p.read_bytes()).hexdigest()=='6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240'
g,b=_load_glb(p);a=np.load(D/'single-178-clothed-official-revised-v9.npz')
W0=a['rest_positions'][list(a['names']).index('foot_R')]
P=[];N=[];UV=[];F=[];M=[];off=0
for t in g['meshes'][0]['primitives']:
 k=t['material']
 if k not in (4,5):continue
 z=t['attributes'];v=_accessor(g,b,z['POSITION'])[:,[0,2,1]]*100;f=_accessor(g,b,t['indices']).reshape(-1,3);f=f[v[f].mean(1)[:,1]<0]
 P.append(v-W0);N.append(_accessor(g,b,z['NORMAL'])[:,[0,2,1]]);UV.append(_accessor(g,b,z['TEXCOORD_0']));F.append(f+off);M.extend([k]*len(f));off+=len(v)
P=np.concatenate(P);N=np.concatenate(N);UV=np.concatenate(UV);F=np.concatenate(F);M=np.array(M)
unit=lambda x:x/np.linalg.norm(x,axis=-1,keepdims=True)
lin=lambda x:np.where(x<=.04045,x/12.92,((x+.055)/1.055)**2.4)
srgb=lambda x:np.where(x<=.0031308,x*12.92,1.055*np.maximum(x,0)**(1/2.4)-.055)
tex=[]
for path in [D/'cc0-shoe-upper-original-color.png',O/'Boot_Suede_MatteCandidate_color.png',O/'Boot_Suede_WhiteCandidate_color.png']:
 tex.append(lin(np.asarray(Image.open(path).convert('RGB'),float)/255))
rub=np.array([[.032,.034,.037],[.050,.053,.057],[.038,.040,.043]])
def render(eye):
 D0=unit(np.asarray(eye));rt=unit(np.cross([0,0,1.],D0));up=unit(np.cross(D0,rt));ctr=np.array([8.7,0.,-1.6]);size=520,330;scale=14.2
 Q=(P-ctr)@np.column_stack([rt,up,D0]);Q[:,:2]*=scale;Q[:,0]+=size[0]/2;Q[:,1]=size[1]/2-Q[:,1]
 W,H=size;dep=np.full((H,W),-np.inf);normal=np.zeros((H,W,3));uv=np.zeros((H,W,2));mat=np.full((H,W),-1);key=unit(D0*.7+np.array([.4,-.3,1.]))
 for i,ix in enumerate(F):
  q=Q[ix];aa,bb,cc=q[:,:2];det=(bb[1]-cc[1])*(aa[0]-cc[0])+(cc[0]-bb[0])*(aa[1]-cc[1])
  if abs(det)<1e-9:continue
  x0=max(0,int(np.floor(q[:,0].min())));x1=min(W-1,int(np.ceil(q[:,0].max())));y0=max(0,int(np.floor(q[:,1].min())));y1=min(H-1,int(np.ceil(q[:,1].max())))
  if x1<x0 or y1<y0:continue
  yy,xx=np.mgrid[y0:y1+1,x0:x1+1];xx=xx+.5;yy=yy+.5
  u=((bb[1]-cc[1])*(xx-cc[0])+(cc[0]-bb[0])*(yy-cc[1]))/det
  v=((cc[1]-aa[1])*(xx-cc[0])+(aa[0]-cc[0])*(yy-cc[1]))/det
  w=1-u-v;dd=u*q[0,2]+v*q[1,2]+w*q[2,2];buf=dep[y0:y1+1,x0:x1+1];mask=(u>=0)&(v>=0)&(w>=0)&(dd>buf)
  if not mask.any():continue
  bary=np.column_stack([u[mask],v[mask],w[mask]]);n=unit(bary@N[ix])
  normal[y0:y1+1,x0:x1+1][mask]=n;uv[y0:y1+1,x0:x1+1][mask]=bary@UV[ix];mat[y0:y1+1,x0:x1+1][mask]=M[i];buf[mask]=dd[mask]
 # Same key and camera directions as prior geometry proof; smooth actual source
 # vertex normals; linear-light diffuse proxy, no Unreal BRDF/exposure claim.
 shade=.35+.85*np.maximum(normal@key,0)
 imgs=[]
 for j in range(3):
  img=np.broadcast_to(lin(np.array([.12,.13,.15])),(H,W,3)).copy()
  mm=mat==4;q=uv[mm];ix=np.clip((q[:,0]*1023).astype(int),0,1023);iy=np.clip((q[:,1]*1023).astype(int),0,1023);img[mm]=tex[j][iy,ix]*shade[mm,None]
  mm=mat==5;img[mm]=rub[j]*shade[mm,None]
  imgs.append(Image.fromarray(np.uint8(np.clip(srgb(img)*255,0,255))))
 return imgs
canvas=Image.new('RGB',(1560,730),(26,28,33));dr=ImageDraw.Draw(canvas)
for i,eye in enumerate([(0,-1,.04),(1.5,-2,1.15)]):
 for j,img in enumerate(render(eye)):
  canvas.paste(img,(j*520,i*360+25))
  dr.text((j*520+12,i*360+7),['CURRENT SHOE','CHARCOAL / CRIMSON','OFF-WHITE / CRIMSON'][j],fill=(220,225,230))
out=O/'actual-v9-shoe-three-color-same-light.png';canvas.save(out)
(O/'actual-v9-shoe-three-color-same-light.json').write_text(json.dumps(dict(source_sha256=hashlib.sha256(p.read_bytes()).hexdigest(),material_slots=[4,5],right_shoe_triangles=len(F),views=['side','three-quarter'],same_geometry_all_3=True,same_lighting_all_3=True,render='CPU raster of actual final GLB position/normal/UV; linear-light diffuse proxy, not native UE BRDF or cockpit illumination'),indent=2))
print(out)
