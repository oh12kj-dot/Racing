from pathlib import Path
import numpy as np
for a in ('shadow2','shadow3'):
 for seed in (1,4,1812594824,37):
  p=Path(f'{a}-{seed}.err')
  if not p.exists():continue
  d=np.loadtxt(f'../race-passing-20261212/queueonly-{seed}.csv',delimiter=',',skiprows=1).reshape(-1,24,19)
  z=[l.split() for l in p.read_text().splitlines() if l.startswith("REACH ") and float(l.split()[6])>0]
  print(a,seed,len(z))
  for h in (.3,.5,.8,1.,2.,3.):
   ratios=[];actual=[]
   for l in z:
    tick,ego,lead=map(int,l[1:4]); j=np.searchsorted(d[:,0,0],tick); k=np.searchsorted(d[:,0,0],tick+round(60*h))
    if j>=len(d) or k>=len(d) or d[k,lead,10]>.08:continue
    v=(d[k,lead,7]-d[j,lead,7])/((d[k,0,0]-d[j,0,0])/60);actual.append(v);ratios.append(v/float(l[-2]))
   if ratios:print(h,len(ratios),np.round(np.quantile(ratios,[.50,.90,.95,.99,1.]),3),np.round(np.quantile(actual,[.9,.95,.99,1.]),3))
