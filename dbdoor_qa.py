import door_fit as d
from PIL import Image,ImageDraw
import numpy as np
from scipy.spatial import cKDTree
from pathlib import Path
from math import *
g=d.g
src=(Path('candidate')/'ue/Source/RaceSpectator/RoadDb11Door.h').read_text()
rear=g.array(src,'DbDoorRear');front=g.array(src,'DbDoorFront');floorv=g.array(src,'DbDoorFloor')
def newpts(name):
 arr=[]
 for t in np.linspace(0,1,161):
  r,f=g.rows(rear,t)[0],g.rows(front,t)[0]
  if name=='rear':q=r
  elif name=='front':q=f
  elif name=='floor':q=g.lerp(rear[0][1],front[0][1],t)
  else: raise ValueError()
  h=g.rows(floorv,q)[0];v=h if name=='floor' else g.lerp(h,1,t)
  arr.append(d.wall(q,v))
 return arr
def oldpts(name):
 return [d.wall((-82 if name=='rear' else 69)+6.6*t,.14+.81*t) for t in np.linspace(0,1,161)]
def slot(A,T):
 r,f=g.rows(rear,T)[0],g.rows(front,T)[0];q=g.lerp(r,f,A);h=g.rows(floorv,q)[0]
 return d.wall(q,g.lerp(h,1,T))
hold={'rear':[(570,416),(561,429),(553,442),(549,454),(544,468),(540,480),(537,497),(534,520),(533,530)],'front':[(402,424),(395,438),(391,453),(392,465),(394,480),(399,500),(405,525),(407,534)],'handle':[(522.5,452)]}
fit={k:p[2:] for k,p in d.picks.items() if k in ['front','rear']}; fit['floor']=d.picks['floor']; fit['handle']=[(778,454)]
def project(key,pts):return np.array([g.project(key,p) for p in pts])
def score(pred,pt):return np.sqrt(np.mean(cKDTree(pred).query(pt)[0]**2))
for id,cam,data in [(2,'db_side',fit),(4,'db_hold',hold)]:
 pic=Image.open(Path(r'C:\Users\oh12k\racing-sol-road-metrology\db11_interior_review')/f'db11-{id}.jpg').convert('RGB')
 draw=ImageDraw.Draw(pic)
 def line(a,col):draw.line([tuple(p) for p in a],fill=col,width=2)
 for name in ['rear','front','floor','handle']:
  if name not in data:continue
  pt=np.array(data[name]);new=project(cam,[slot(.147,.817)]) if name=='handle' else project(cam,newpts(name))
  old=project(cam,[d.wall(-48,.835)]) if name=='handle' else None if name=='floor' else project(cam,oldpts(name))
  print(id,name,len(pt), 'old',None if old is None else round(score(old,pt),3),'new',round(score(new,pt),3))
  if old is not None and len(old)>1:line(old,'#ff7a59')
  if len(new)>1:line(new,'#00ced1')
  for x,y in pt:draw.ellipse((x-2.,y-2.,x+2.,y+2.),fill='#ffdb15')
  if name=='handle':
   print('centers',(old[0],new[0]),'ends',project(cam,[slot(.147+s,.817+.27*s) for s in [-.062,.062]]))
   for a,c in [(old,'#ff7a59'),(new,'#00ced1')]:
    x,y=a[0];draw.ellipse((x-4,y-4,x+4,y+4),outline=c,width=2)
 pic.crop((400 if id==2 else 350,382,875 if id==2 else 615,620)).resize((760,430)).save(f'door-compare-{id}.jpg')
