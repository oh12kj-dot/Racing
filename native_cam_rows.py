from pathlib import Path
from PIL import Image
import numpy as np
D=Path('native-nonzr-8e5a-01')
for arm in ('stock','candidate'):
 f=D/arm/'m3_cam_fascia_axis.png'
 if not f.exists(): continue
 a=np.asarray(Image.open(f).convert('RGB')).astype(float)
 blu=a[:,:,2]-0.5*(a[:,:,0]+a[:,:,1]); print(arm)
 for yf in [178,182,187,193,198,204,211,217,221]:
  y=round(yf*1920/548); row=blu[y-2:y+3].mean(axis=0); sm=np.convolve(row,np.ones(7)/7,'same');dr=sm[5:]-sm[:-5]
  centers=[int(x*1920/548.) for x in (175,222,325,372)]
  l=centers[0]+np.argmin(dr[centers[0]:centers[1]])+2;r=centers[2]+np.argmax(dr[centers[2]:centers[3]])+2
  print(y,l,r,r-l,round(dr[l-2],1),round(dr[r-2],1))
