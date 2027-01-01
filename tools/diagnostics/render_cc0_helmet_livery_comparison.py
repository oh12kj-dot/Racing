"""CPU raster of actual old and new helmet meshes, not generated image or product render."""
from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
def unit(x):return x/np.maximum(np.linalg.norm(x,axis=-1,keepdims=True),1e-12)
def load(name):
 a=np.load(D/name);p=a['vertices'];t=a['triangles'];m=a['materials'];H=list(a['names']).index('head')
 mask=np.all((a['joints'][t]==H)|(a['weights'][t]<1e-8),axis=(1,2))
 return p,t[mask],m[mask],a['uv']
textures=[np.asarray(Image.open(D/name).convert('RGB'),float)/255 for name in ['helmet-studio-graphite-twill-v6.png','helmet-studio-crimson-carbon-livery-v7.png']]
W=480;H=480
center=np.array([2.72,0,76.164])
scale=35/W
canvas=Image.new('RGB',(W*4,H*2+46),(38,39,42));draw=ImageDraw.Draw(canvas)
draw.text((8,8),'SAME V6 MESH: graphite (top) | Crimson carbon premium livery (bottom)',fill='white')
for row,name in enumerate(['helmet-studio-realstyle-v6-gear.npz']*2):
 texture=textures[row];p,t,m,UV=load(name);q=p[t];fn=np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0])
 # smooth within material and spatial weld; derive outward geometry normal robustly
 nmap={}
 for f,k,n in zip(t,m,fn):
  for i in f:
   key=(tuple(np.round(p[i],5)),int(k));nmap[key]=nmap.get(key,np.zeros(3))+n
 Ns=np.asarray([[unit(nmap[(tuple(np.round(p[i],5)),int(k))])for i in f]for f,k in zip(t,m)])
 for col,(label,view) in enumerate([('FRONT',(1.,0,.025)),('3/4',(2.,-2.8,.85)),('SIDE',(0.,-1.,.04)),('REAR 3/4',(-2.,-2.0,1.3))]):
  eye=unit(np.array(view));right=unit(np.cross([0,0,1],eye));up=unit(np.cross(eye,right))
  Q=(p-center)@np.column_stack([right,up,eye]);Q[:,:2]/=scale;Q[:,0]+=W/2;Q[:,1]=H/2-Q[:,1]
  yy,xx=np.mgrid[:H,:W];g=np.clip(.23+.065*(1-((xx-W/2)/(W*.85))**2-((yy-H/2)/(H*.85))**2),.19,.295)
  rgb=np.stack([g*.96,g,g*1.06],axis=2)*255;depth=np.full((H,W),-np.inf)
  key=unit(eye*.6+np.array([.45,-.25,1.]));fill=unit(np.array([-.5,.8,.6]));rim=unit(np.array([-.8,-.6,.8]))
  for f,k,normal in zip(t,m,Ns):
   a,b,c=Q[f];x0=max(0,int(np.floor(min(a[0],b[0],c[0]))));x1=min(W-1,int(np.ceil(max(a[0],b[0],c[0]))));y0=max(0,int(np.floor(min(a[1],b[1],c[1]))));y1=min(H-1,int(np.ceil(max(a[1],b[1],c[1]))))
   if x1<x0 or y1<y0:continue
   den=(b[1]-c[1])*(a[0]-c[0])+(c[0]-b[0])*(a[1]-c[1])
   if abs(den)<1e-10:continue
   y,x=np.mgrid[y0:y1+1,x0:x1+1];x=x+.5;y=y+.5
   u=((b[1]-c[1])*(x-c[0])+(c[0]-b[0])*(y-c[1]))/den;v=((c[1]-a[1])*(x-c[0])+(a[0]-c[0])*(y-c[1]))/den;w=1-u-v
   zz=u*a[2]+v*b[2]+w*c[2];buf=depth[y0:y1+1,x0:x1+1];mask=(u>=-1e-7)&(v>=-1e-7)&(w>=-1e-7)&(zz>buf)
   if not mask.any():continue
   B=np.c_[u[mask],v[mask],w[mask]];nn=unit(B@normal);nn=np.where((nn@eye)[:,None]<0,-nn,nn)
   if k==6:
    tex=B@UV[f];i=np.floor(tex[:,0]*1024).astype(int)%1024;j=np.floor(tex[:,1]*1024).astype(int)%1024;color=texture[j,i]
    rough=.24 if row==0 else .20
   elif k==7:color=np.tile([.045,.065,.085] if row==0 else [.027,.037,.055],(len(B),1));rough=.16
   else:color=np.tile([.035,.039,.046],(len(B),1));rough=.5
   # Diffuse and broad softbox reflection lobes, neutral studio light approximation.
   dif=.65+.47*np.maximum(nn@key,0)+.17*np.maximum(nn@fill,0)+.12*np.maximum(nn@rim,0)
   half=unit(key+eye);spec=.55*np.power(np.maximum(nn@half,0),max(5,2/rough**2))
   # extended upper softbox reflection
   h2=unit(unit(eye*.95+np.array([-.15,-.45,.3]))+eye);spec+=.35*np.power(np.maximum(nn@h2,0),max(3,1/rough**2))
   fres=.07*np.power(1-np.maximum(nn@eye,0),2)
   if k==2:spec*=.12;fres*=.35 # dark matte gasket/recess, not polished metal
   cc=np.clip(color*dif[:,None]+(spec+fres)[:,None],0,1)*255
   rgb[y0:y1+1,x0:x1+1][mask]=cc;buf[mask]=zz[mask]
  img=Image.fromarray(np.uint8(np.clip(rgb,0,255)));canvas.paste(img,(col*W,row*H+24))
  draw.text((col*W+8,row*H+H+4),label,fill='white')
canvas.save(D/'helmet-studio-crimson-carbon-livery-v7-before-after.png',optimize=True)
