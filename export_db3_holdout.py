from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw,ImageFont
D=Path(__file__).resolve().parent
import db3_hold as q
from audit_db11_door import points
from math import hypot
p=Path(r'C:\Users\oh12k\racing-sol-road-metrology\db11_interior_review\db11-3.jpg')
im=Image.open(p).convert('RGB');d=ImageDraw.Draw(im);q.g.DOC['db3']=q.info
for new,c in [(False,'#ff6f92'),(True,'#20dfcf')]:
 for k in ('aft','fore'):
  a=points(k,new)
  for seg in (a[:401],a[401:]):
   if len(seg)>1:d.line([q.g.project('db3',e) for e in seg],fill=c,width=2)
 x,y=q.g.project('db3',points('handle',new)[0]);d.ellipse((x-3,y-3,x+3,y+3),outline=c,width=2)
for k,pts in q.target.items():
 for x,y in pts:d.ellipse((x-1,y-1,x+1,y+1),fill='#ffcc33')
im.crop((300,375,747,585)).save(D/'db3-heldout-study.jpg')
