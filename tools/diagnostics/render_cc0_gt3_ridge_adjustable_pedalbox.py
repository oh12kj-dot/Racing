"""Render exact before/after Ridge neutral candidate, flat diagnostic cutaway."""
from pathlib import Path
import numpy as np, json,hashlib
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
z=np.load(p/'cc0-gt3-ridge-adjustable-pedalbox-neutral-candidate.npz')
def unit(v):return np.array(v)/np.linalg.norm(v)
# isolate nearest boot, actual source lower faces, right pedal and fixed shaft/cheeks only.
skin=z['lower'];mask=(skin[:,:,0].min(1)>39)&(skin[:,:,1].max(1)<-29)&(skin[:,:,2].max(1)<36)
skin=skin[mask]; assert len(skin)>100
font=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
def draw_case(old):
    pre='old_' if old else ''
    mesh=[skin,z[pre+'pedal0'],z[pre+'axle'][:40],z[pre+'cheek'][:24]]
    a=np.concatenate(mesh);M=np.concatenate([np.full(len(v),i)for i,v in enumerate(mesh)])
    eye=unit([.08,-.98,.18]);right=unit(np.cross([0.,0.,1.],eye));up=unit(np.cross(eye,right))
    p=(a-[58,-38,21])@np.stack([right,up,eye],axis=1); W,H=760,590;k=22.0
    xy=p[:,:,:2]*[k,-k]+[W/2,H/2]
    n=np.cross(a[:,1]-a[:,0],a[:,2]-a[:,0]);n/=np.maximum(np.linalg.norm(n,axis=1)[:,None],1e-12)
    col=np.array([[230,223,210],[91,120,138],[207,81,53],[114,135,145]],float)[M]
    col=np.uint8(col*(.65+.35*abs(n@unit([-.5,-.4,1.0])))[:,None])
    im=Image.new('RGB',(W,H),'#f2f4f6');D=ImageDraw.Draw(im)
    for j in np.argsort(p[:,:,2].mean(1)):D.polygon([tuple(e) for e in xy[j]],fill=tuple(col[j]))
    # exact tray top line, clipped reference cutaway
    t=z['tray'];lo=t.reshape(-1,3).min(0);hi=t.reshape(-1,3).max(0)
    line=(np.array([[42,-38,hi[2]],[hi[0],-38,hi[2]]])-[58,-38,21])@np.stack([right,up,eye],axis=1)
    D.line([tuple(e) for e in line[:,:2]*[k,-k]+[W/2,H/2]],fill='#5e737d',width=3)
    return im
out=Image.new('RGB',(1560,820),'#e2e8ec');D=ImageDraw.Draw(out)
D.text((20,12),'GT Ridge | supported pedal axle moved forward 11 mm',font=font(31,True),fill='#152333')
D.text((20,52),'Measured source geometry only. Same adult foot, pedal face, original axle diameter and mount tray.',font=font(20),fill='#43586b')
for i,old in enumerate((True,False)):
    x=20+i*780;out.paste(draw_case(old),(x,142)); D.text((x+12,100),'BEFORE: original shaft / shoe conflict' if old else 'AFTER: alternative axle + support position',font=font(23,True),fill='#152333')
    D.text((x+12,742),'58 axle + 25 mount lower crossings (both sides)' if old else '0 axle / 0 mount / 0 pedal lower crossings',font=font(19,True),fill='#99432c' if old else '#17633b')
D.text((20,777),'Orange: axle (diameter 15 mm retained). Neutral source mesh only; dynamic actuation and full driver remain unverified.',font=font(18),fill='#43586b')
dest=p/'cc0-gt3-ridge-adjustable-pedalbox-neutral-before-after.png';out.save(dest)
print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
