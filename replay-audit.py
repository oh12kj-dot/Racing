from pathlib import Path
from collections import Counter
import sys
p=Path(__file__).parent
seed=sys.argv[1] if len(sys.argv)>1 else '4'
pilot=p/f'rear-guard-v2-{seed}.csv'
base=p.parent/'rejoin-asphalt-20261212'/f'release-v7-full-{seed}.csv'
n=0
with pilot.open('rb') as f,base.open('rb') as g:
 for i,(x,y) in enumerate(zip(f,g)):
  if x!=y and x.endswith(b'\n') and y.endswith(b'\n'):
   print('first diff',i,x.strip(),y.strip());break
  n=i
 else:print('byte-identical complete-row prefix',n)
held={}; cap=Counter(); long=[]
with pilot.with_suffix('.err').open() as f:
 for line in f:
  z=line.split()
  if z and z[0]=='REAR_GUARD':
   tick,ego,op=int(z[1]),int(z[2]),int(z[4]); mode=z[3]; cap[mode]+=1
   if mode=='START':held[ego]=(tick,op)
   elif mode in {'RESET','RELEASE'}:
    k,peer=held.pop(ego,(tick,op))
    if tick-k>120: long.append((ego,peer,(tick-k)/60,mode))
   elif mode=='HOLD' and int(z[5])>=120:
    long.append((ego,op,int(z[5])/60,mode))
print('records',dict(cap),'outstanding',held,'potential pins >2s',long)

