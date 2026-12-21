from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw
root=Path.home()/'racing-sol-road-metrology'/'db11_interior_review'
im=Image.open(root/'db11-3.jpg'); d=ImageDraw.Draw(im)
for x in range(0,im.width,25):
 d.line((x,0,x,im.height),fill=(142,116,82),width=1);d.text((x+1,490),str(x),fill='white')
for y in range(450,710,10):
 d.line((0,y,im.width,y),fill=(100,85,75),width=1); d.text((160,y),str(y),fill='white');d.text((720,y),str(y),fill='white')
im.crop((150,450,960,715)).save('wheel-pick.jpg')
