"""Side-on source mesh diagnostic, not a UE screenshot."""
from pathlib import Path
import numpy as np,hashlib
from PIL import Image,ImageDraw,ImageFont
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
a=np.load(p/'cc0-gt3-ridge-overhung-pedal-envelope-samples.npz')
F=lambda n,b=False:ImageFont.truetype('C:/Windows/Fonts/arial'+('bd' if b else '')+'.ttf',n)
out=Image.new('RGB',(1260,700),'#edf1f5'); D=ImageDraw.Draw(out)
D.text((20,15),'GT Ridge | suspended pedal envelope',font=F(32,True),fill='#152333')
D.text((20,55),'Native source mesh, hypothetical overhung pivot. Same neutral pad and 15 degree stroke.',font=F(20),fill='#43586b')
toe=a['toe_return']
# Crop to the same brake pedal lateral band.
toe=toe[(toe[:,:,1].min(1)<-34.9)&(toe[:,:,1].max(1)>-41.1)&(toe[:,:,0].max(1)>60)]
for i,(key,title,desc) in enumerate([('p0_0_pad0','0% | neutral','0 hard-part crossings'),('p1_0_pad0','100% | nominal travel','23 toe-return crossings')]):
    x=20+i*620; im=Image.new('RGB',(600,514),'#f9fafb'); dr=ImageDraw.Draw(im)
    def proj(v):return np.asarray(v)[...,[0,2]]*np.array([18,-18])+np.array([-58*18,46*18])
    for tri in toe:
        pp=proj(tri);dr.line([tuple(v) for v in np.vstack([pp,pp[0]])],fill='#73828f',width=1)
    # pedal as actual source triangles + top pivot guide (not authored assembly).
    pad=a[key]; center=(pad.reshape(-1,3).min(0)+pad.reshape(-1,3).max(0))/2
    pivot=np.array([68.362,-37.995,39.4868])
    pp=proj(np.stack([pivot,center]));dr.line([tuple(v)for v in pp],fill='#839ab6',width=2)
    pt=proj(pivot);dr.ellipse((pt[0]-5,pt[1]-5,pt[0]+5,pt[1]+5),fill='#27456c')
    for tri in pad:
        pp=proj(tri);dr.polygon([tuple(v)for v in pp],fill='#c65b40' if i else '#4d85b2',outline='#33495f')
    out.paste(im,(x,118));D.text((x,84),title,font=F(22,True),fill='#152333');D.text((x,638),desc,font=F(21,True),fill='#99432c' if i else '#17633b')
D.text((20,670),'Gray wireframe: native toe-return. Pivot guide and pad are diagnostic only; no hardware integration.',font=F(17),fill='#43586b')
dest=p/'cc0-gt3-ridge-overhung-pedal-envelope.png';out.save(dest);print(dest,hashlib.sha256(dest.read_bytes()).hexdigest())
