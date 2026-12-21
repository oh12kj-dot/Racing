from pathlib import Path
from PIL import Image
import numpy as np
D=Path('native-nonzr-8e5a-01')
sections=[('../racing-sol-road-metrology/whole-r8/cam_front_basis.jpg',400,range(285,477,5))]+[(D/n/'m3_cam_fascia_axis.png',960,range(540,818,7)) for n in ('stock','candidate')]
for p,x,ys in sections:
 a=np.asarray(Image.open(p).convert('RGB'),dtype=float); color=(a[:,:,0] if isinstance(p,str) else a[:,:,2]); bg=a[:,:,1] if isinstance(p,str) else .5*(a[:,:,0]+a[:,:,1])
 val=color-bg;s=val[:,x-8:x+8].mean(1);print(str(p),[(y,round(s[y],1)) for y in ys])
