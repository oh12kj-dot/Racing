import csv,collections,statistics,math,sys,json
from pathlib import Path
P=Path("target/exp")
bound=[0,250,500,800,1000,1250,1500,1800,2000]
def calc(m,seed):
 f=P/f"station-{m}-RW5-{seed}.csv"; cars=collections.defaultdict(list); bytick=collections.defaultdict(list)
 with f.open() as stream:
  for r in csv.DictReader(stream):
   try:
    row={k:float(r[k]) for k in ("s","t","v","profile","paint","hit","th","br","safe","target")}; row.update({k:r[k] for k in ('restriction','thSource','brSource','mode','attack')})
    i=int(r['car']);tick=int(r['tick']);row.update(i=i,tick=tick)
   except (ValueError,TypeError):continue
   arr=cars[i]
   if not arr: cycle=-1 if row['s']>2000 else 0
   else:cycle=arr[-1]['cycle']+(arr[-1]['s']-row['s']>1800)-(row['s']-arr[-1]['s']>1800)
   row['cycle']=cycle;row['dist']=row['s']+cycle*4139
   arr.append(row);bytick[tick].append(row)
 def crossing(arr,s):
  for a,b in zip(arr,arr[1:]):
   x,y=a['dist'],b['dist']
   if x<=s<y:
    return (a['tick']+(b['tick']-a['tick'])*(s-x)/(y-x))/60
  return None
 segs=[]
 for lo,hi in zip(bound,bound[1:]):
  times=[(crossing(a,lo),crossing(a,hi)) for a in cars.values()]
  transit=[e-b for b,e in times if b!=None and e!=None];exit_t=[b for a,b in times if b!=None];slow=0;queuetime=0;chainpeak=0;chain_start=None; chainlong=0;peakw=None; witnesses=collections.Counter();sa=collections.Counter()
  for tick,field in sorted(bytick.items()):
   cur=[r for r in field if lo<=r['dist']<hi]; cs=[r for r in cur if r['v']<60 and r['profile']>110 and r['paint']>0.0]
   slow+=len(cs)*0.1
   for r in cs:witnesses[r['restriction']]+=0.1;sa[r['i']]+=0.1
   ordered=sorted(cs,key=lambda x:x['dist'],reverse=True);chains=[]
   for r in ordered:
    longest=max((c for c in chains if 2.8<(c[-1]['dist']-r['dist'])<20.0 and abs(c[-1]['t']-r['t'])<2.3),key=len,default=[])
    chains.append(longest+[r])
   maxc=max(chains,key=len,default=[]);n=len(maxc)
   if n>chainpeak:
    chainpeak=n;peakw=[(r['i'],round(r['dist'],1),round(r['v'],1),r['restriction'],r['brSource']) for r in maxc]
   if n>=3:
    queuetime+=0.1
    if chain_start==None:chain_start=tick
    chainlong=max(chainlong,(tick-chain_start+6)/60)
   else:chain_start=None
  segs.append(dict(lo=lo,hi=hi,n=len(transit),med=round(statistics.median(transit),3) if transit else None,min=round(min(transit),3) if transit else None,max=round(max(transit),3) if transit else None,exit_med=round(statistics.median(exit_t),3) if exit_t else None,slow=round(slow,2),queue_s=round(queuetime,2),long_s=round(chainlong,3),chain=chainpeak,peakw=peakw,causes=witnesses.most_common(4),slowcar=sa.most_common(4)))
 return segs
if __name__=="__main__":
 seed=int(sys.argv[1]) if len(sys.argv)>1 else 8
 a,b=(calc(k,seed) for k in ('stock','both'))
 Path(f"audit/station-comparison-{seed}.json").write_text(json.dumps({'seed':seed,'stock':a,'both':b},indent=1))
 for x,y in zip(a,b):
  print(x['lo'],x['hi'],'n',x['n'],y['n'],'transit',x['med'],y['med'],'to exit',x['exit_med'],y['exit_med'],'slow',x['slow'],y['slow'],'queue_s',x['queue_s'],y['queue_s'],'maxN',x['chain'],y['chain'])
