from pathlib import Path
import sys
from math import *
import numpy as np
from scipy.optimize import least_squares
sys.path.insert(0,str(Path('camaro-only/tools').resolve()));import audit_camaro_zl1_fascia as F
A=F.camera((1000,0,105),(400,295),2830,mirror=True)
H=F.camera((493.1782348769,-927.1835691961,49.9900408122),(532.8613905881,414.689905903),2225.2054994958,-.9243423355*pi/180)
def P(uv,cam=A):return np.array(cam(F.skin(F.NOSE,*uv,True)))
cur=np.array([P((u,v)) for u,v in F.rims(0,True)])
print('old projected bbox',cur.min(0),cur.max(0))
for x in (100,120,140,160,180,200,210):
 ys=cur[np.abs(cur[:,0]-x)<1,1]; print(x, (ys.min(),ys.max()) if len(ys) else '')
marks=[(88,245),(93,241),(110,241.5),(135,243),(160,244.5),(185,246),(211,247),(220,252),(226,262),(225,272),(211,276),(197,279),(169,287),(154,288),(135,286),(113,283),(102,279),(95,272),(91,260)]
ring=[]
for x,y in marks:
 b=least_squares(lambda uv:P(uv)-[x,y],[-.78,.88],bounds=([-1,.72],[-.545,1.]));ring.append(b.x); print((x,y),[round(float(z),4) for z in b.x], 'res',round(np.linalg.norm(b.fun),1))
print('projected hold bbox',np.min([P(t,H) for t in ring],axis=0),np.max([P(t,H) for t in ring],axis=0))
