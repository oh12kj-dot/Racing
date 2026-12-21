from pathlib import Path
from PIL import Image,ImageDraw
import numpy as np
D=Path('native-nonzr-8e5a-01');q=Path('../racing-sol-road-metrology/whole-r8/cam_front_basis.jpg')
for n,p,b,s in [('photo',q,(25,207,270,300),(490,186)),('old',D/'stock/m3_cam_fascia_axis.png',(435,448,705,578),(486,234)),('new',D/'candidate/m3_cam_fascia_axis.png',(435,448,705,578),(486,234))]:
 im=Image.open(p).convert('RGB').crop(b).resize(s)
 if n!='photo':im=Image.fromarray((255*(np.asarray(im)/255.)**.60).astype(np.uint8))
 d=ImageDraw.Draw(im)
 for x in range(0,im.width,25):d.line((x,0,x,5),fill='yellow');d.text((x,4),str(x),fill='yellow')
 for y in range(25,im.height,25):d.line((0,y,6,y),fill='yellow');d.text((0,y),str(y),fill='yellow')
 im.save(D/f'light-{n}.jpg',quality=82)
