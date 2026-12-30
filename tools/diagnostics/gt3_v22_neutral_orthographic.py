"""Actual neutral diagnostic mesh front, side and 3/4 orthographic views."""
from pathlib import Path
import numpy as np
import matplotlib;matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.collections import PolyCollection
p=Path('target/driver-redesign-20261229');z=np.load(p/'v22-single-adult-whole-neutral-diagnostic.npz');v=z['vertices'];T=z['triangles'];materials=z['materials'];j=z['rest_positions'];names=z['names'];H=91.75296823658269
fig,ax=plt.subplots(1,3,figsize=(11,6.7),facecolor='#10161d')
colors=np.array([[.18,.25,.31],[.20,.20,.20],[.14,.16,.19],[.15,.17,.19],[.09,.11,.15],[.04,.05,.07],[.76,.79,.81],[.12,.18,.23]])
for a,theta,label in zip(ax,[0.,90.,35.],['FRONT','SIDE','3/4']):
 t=np.deg2rad(theta);c=np.cos(t);s=np.sin(t);forward=np.array([c,s,0]);side=np.array([-s,c,0]);up=np.array([0,0,1]);q=v[T];depth=q.mean(1)@forward;order=np.argsort(depth);norm=np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0]);norm/=np.maximum(np.linalg.norm(norm,axis=1)[:,None],1e-10);light=.52+.48*np.maximum(0,norm@forward);rgba=np.clip(colors[materials]*light[:,None],0,1);xy=np.stack([q@side,q@up+H],axis=-1);a.add_collection(PolyCollection(xy[order],facecolors=rgba[order],edgecolors='none'));a.set_xlim(-85,85);a.set_ylim(-3,186);a.set_aspect('equal');a.set_facecolor('#10161d');a.set_title(label,color='white');a.axhline(0,color='#667784',lw=.7);a.axhline(178,color='#8d9ba7',lw=.7,ls=':');a.tick_params(colors='#9babb8',labelsize=7)
fig.suptitle('V22 | single 178 cm adult | canonical A-pose (actual diagnostic triangles)',color='white',fontsize=12)
fig.text(.5,.02,'Body scalp marker 178 cm; helmet/boot are separate equipment. No adopted vehicle fit.',ha='center',color='#acb8c5',fontsize=9)
fig.savefig(p/'v22-single-adult-neutral-orthographic.png',dpi=140,facecolor=fig.get_facecolor());plt.close(fig)
