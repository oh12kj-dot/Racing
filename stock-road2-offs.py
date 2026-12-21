from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import frames,starts,read
for f in ['stock-force390','stockspin-road2']:
 x=read(p/f'{f}-37.csv')
 s,t,v,tm,lap,hd=(x[k] for k in 's t v sec lap heading'.split())
 e=np.minimum(np.interp(s,frames[:,0],frames[:,10])-t,np.interp(s,frames[:,0],frames[:,11])+t)
 ok=(lap>=1)&(lap<=5)&(tm>=345)&(tm<=390.05)&(x['pit']==0)&(x['run']==0)
 a=starts((e<0)&ok,6)
 print(f,[(round(tm[i,j],2),j+1,round(s[i,j]),round(3.6*v[i,j]),round(e[i,j],2),round(hd[i,j],2)) for i,j in zip(*np.where(a))])
