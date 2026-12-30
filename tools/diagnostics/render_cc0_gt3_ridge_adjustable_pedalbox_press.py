"""Actual source geometry: moved axle neutral versus first recorded-candidate stroke failure."""
from pathlib import Path
import numpy as np,hashlib
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
a=np.load(p/'cc0-gt3-ridge-adjustable-pedalbox-neutral-candidate.npz')
z=np.load(p/'cc0-gt3-ridge-adjustable-pedalbox-press-samples.npz')
def unit(v):return np.asarray(v)/np.linalg.norm(v)
font=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
def render(key):
    skin=z[key+'_skin'];mask=(skin[:,:,0].min(1)>38)&(skin[:,:,1].max(1)<-29)&(skin[:,:,2].max(1)<36)
    mesh=[skin[mask],z[key+'_pedal0'],a['axle'][:40],a['cheek'][:24]]
    m=np.concatenate(mesh);M=np.concatenate([np.full(len(v),i) for i,v in enumerate(mesh)])
    eye=unit([.08,-.98,.18]);right=unit(np.cross([0.,0.,1.],eye));up=unit(np.cross(eye,right))
    transform=np.stack([right,up,eye],1);pv=(m-[58,-38,21])@transform
    W,H=760,590;k=22.;xy=pv[:,:,:2]*[k,-k]+[W/2,H/2]
    n=np.cross(m[:,1]-m[:,0],m[:,2]-m[:,0]);n/=np.maximum(np.linalg.norm(n,axis=1)[:,None],1e-12)
    color=np.uint8(np.array([[230,223,210],[91,120,138],[207,81,53],[114,135,145]],float)[M]*(.65+.35*abs(n@unit([-.5,-.4,1.0])))[:,None])
    img=Image.new('RGB',(W,H),'#f2f4f6');D=ImageDraw.Draw(img)
    for j in np.argsort(pv[:,:,2].mean(1)):D.polygon([tuple(t)for t in xy[j]],fill=tuple(color[j]))
    t=a['tray'];hi=t.reshape(-1,3).max(0);line=(np.array([[42,-38,hi[2]],[hi[0],-38,hi[2]]])-[58,-38,21])@transform
    D.line([tuple(e) for e in line[:,:2]*[k,-k]+[W/2,H/2]],fill='#5e737d',width=3)
    return img
out=Image.new('RGB',(1560,820),'#e2e8ec');D=ImageDraw.Draw(out)
D.text((20,12),'GT Ridge | neutral axle correction fails at half pedal travel',font=font(31,True),fill='#152333')
D.text((20,52),'Exact source shape and human leg geometry. Same 15 mm axle diameter. Heel stays on the tray.',font=font(20),fill='#43586b')
for i,(key,title,desc) in enumerate([('p0_0','0%  |  Neutral source pose','PASS: no shaft / mount / pedal crossing'),('p0.5_0','50%  |  Authored brake stroke: 7.5°','FAIL: 31 shaft + 25 mount crossings')]):
    x=20+i*780;out.paste(render(key),(x,142));D.text((x+10,100),title,font=font(24,True),fill='#152333')
    D.text((x+10,742),desc,font=font(19,True),fill='#17633b' if i==0 else '#99432c')
D.text((20,777),'Orange: fixed axle. 50% foot follows pedal forward by 7.98 mm; actual source model, not a UE capture. Stopped at first failure.',font=font(18),fill='#43586b')
dest=p/'cc0-gt3-ridge-adjustable-pedalbox-press-before-after.png';out.save(dest);print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
