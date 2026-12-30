"""Raster diagnostic from exact source triangles, not an illustrative avatar."""
from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw
p=Path('target/driver-redesign-20261229');z=np.load(p/'v22-single-adult-whole-neutral-diagnostic.npz');v=z['vertices'];T=z['triangles'];materials=z['materials'];H=91.75296823658269
im=Image.new('RGB',(1540,770),(16,22,29));d=ImageDraw.Draw(im)
colors=np.array([[.18,.25,.31],[.20,.20,.20],[.14,.16,.19],[.15,.17,.19],[.09,.11,.15],[.04,.05,.07],[.76,.79,.81],[.12,.18,.23]])
d.text((25,12),'V22 | single 178 cm adult | canonical A-pose (actual diagnostic triangles)',fill='white')
for index,(theta,label) in enumerate(zip([0.,90.,35.],['FRONT','SIDE','3/4'])):
 t=np.deg2rad(theta);c=np.cos(t);s=np.sin(t);forward=np.array([c,s,0]);side=np.array([-s,c,0]);up=np.array([0,0,1]);q=v[T];depth=q.mean(1)@forward;order=np.argsort(depth);norm=np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0]);norm/=np.maximum(np.linalg.norm(norm,axis=1)[:,None],1e-10);light=.52+.48*np.maximum(0,norm@forward);rgb=np.clip(colors[materials]*light[:,None]*255,0,255).astype(int)
 cx=265+index*505;floor=720;scale=3.6
 d.text((cx-10,38),label,fill='white');d.line([(cx-235,floor),(cx+235,floor)],fill='#667784',width=1);d.line([(cx-235,floor-scale*178),(cx+235,floor-scale*178)],fill='#30404d',width=1)
 xy=np.stack([cx+scale*(q@side),floor-scale*(q@up+H)],axis=-1)
 for k in order:d.polygon([(float(a),float(b))for a,b in xy[k]],fill=tuple(rgb[k]))
d.text((25,746),'Body scalp marker 178 cm; helmet/boot separate equipment. No adopted vehicle fit.',fill='#acb8c5')
im.save(p/'v22-single-adult-neutral-orthographic.png')
