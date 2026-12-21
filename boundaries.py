from pathlib import Path
from PIL import Image
import numpy as np
D=Path('native-nonzr-8e5a-01')
for p in ['stock','candidate']:
 a=np.asarray(Image.open(D/p/'m3_cam_fascia_axis.png').convert('RGB'),dtype=float)
 s=(a[:,:,2]-(a[:,:,0]+a[:,:,1])/2.)[:,897:1023].mean(1)
 print(p,'start',[(y,round(float(s[y]),1)) for y in range(530,635,4)],'end',[(y,round(float(s[y]),1)) for y in range(755,820,5)])
