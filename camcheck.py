import sys
from pathlib import Path
sys.path.insert(0,str(Path('candidate/tools').resolve()))
import audit_camaro_zl1_fascia as m
import numpy as np
from PIL import Image,ImageDraw
from math import *
from scipy.spatial import cKDTree
im=Image.open(Path(r'C:\Users\oh12k\racing-sol-road-metrology\whole-r8\cam_hold_basis.jpg')).convert('RGB')
photo=np.asarray(im,dtype=float)
ram=m.camera((493.1782348769,-927.1835691961,49.9900408122),(532.8613905881,414.689905903),2225.2054994958,-.9243423355*pi/180)
def shape(new):
 out=[]
 for a in np.arange(1440)*2*pi/1440:
  x,y=cos(a),sin(a); p=.24 if new else .35
  k=(abs(x)**(2/p)+abs(y)**(2/p))**(-p/2)
  x*=k;y*=k;u=.651*x*(.924+.076*y+(.055*exp(-((y+.35)/.75)**2) if new else 0));v=.414+.277*y
  out.append(ram(m.skin(m.NOSE,u,v,True)))
 return np.array(out)
a,b=shape(False),shape(True)
print('projected bboxes',m.box(a),m.box(b))
def scan(y,l,r):
 row=photo[y-1:y+2].mean(axis=0)
 sat=row[:,0]-.5*(row[:,1]+row[:,2])
 def diff(x):return sat[x+1:x+4].mean()-sat[x-3:x].mean()
 return max(range(l,r+1),key=diff)
ys=list(range(427,497,5))
marks=np.array([(scan(y,82,117),y) for y in ys])
print('paint transitions', marks.tolist())
def right(arr,y):
 x=[]
 for (i,j),(u,v) in zip(arr,np.roll(arr,-1,0)):
  if (j<=y<v) or (v<=y<j):x.append(i+(u-i)*(y-j)/(v-j))
 return max(x) if x else np.nan
for name,ar in [('old',a),('new',b)]:print(name,[[y,round(right(ar,y),1)] for y in ys])
draw=ImageDraw.Draw(im)
for arr,col in [(a,'#ffb700'),(b,'#00ffff')]:
 draw.line([tuple(x) for x in arr],fill=col,width=1)
for x,y in marks:draw.ellipse((x-1,y-1,x+1,y+1),fill='pink')
im.crop((15,395,155,520)).resize((490,435)).save('cam_overlay.jpg')
