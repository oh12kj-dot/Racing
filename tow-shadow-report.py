from pathlib import Path
import csv,sys,collections,statistics as st
def abi(p,q):
    R=lambda x:{(z['tick'],z['car']):z for z in csv.DictReader(Path(x).open())}
    a,b=R(p),R(q); k=a.keys()&b.keys()
    return sum(a[x]==b[x] for x in k),len(k)
def shadow(path,base):
    P=Path(path); print(P,abi(P.with_suffix('.csv'),base))
    rows=[]
    for l in P.open():
      s=l.split()
      if not s or s[0]!='TOW_PERMISSION':continue
      k,e,f=map(int,s[1:4]); q=dict(r.split('=',1) for r in s[4:])
      for i in ('old','proposed','gap','deficit','rear','cap'):q[i]=float(q[i])
      q.update(t=k/60-2,e=e,f=f);rows.append(q)
    S=collections.Counter(q['kind'] for q in rows)
    active=[q for q in rows if q['proposed']-q['old']>.01]
    print('rows by live law',S,'proposed change',len(active),'actors',sorted({q['e'] for q in active}))
    if active:
      print('first, min/max headway deltas',active[0]['t'],min(q['proposed']-q['old'] for q in active),max(q['proposed']-q['old'] for q in active))
    for q in rows:
      if q['e']==18 and q['f']==9 and round(q['t']*10)%5==0:
        print(q)
if __name__=='__main__':shadow(*sys.argv[1:])
