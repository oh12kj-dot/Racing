"""Compare same-deployed-ABI telemetry, separating official scoring from physical lifecycle."""
import collections as C,csv,json,sys
def load(name):return {(int(r['tick']),int(r['car'])+1):r for r in csv.DictReader(open(name+'.csv')) if r.get('dnf')}
for old,new,laps in (
 ('../active-snake-narrow-20261212/current-racecraft-8-91','checker-result-8-91',8),
 ('../active-snake-narrow-20261212/narrow-v2-5-1','checker-result-5-1',5),
):
    if len(sys.argv)>1 and str(laps)!=sys.argv[1]: continue
    a,b=load(old),load(new); K=sorted(a.keys()&b.keys())
    p=tuple(k for k in a[K[0]] if k not in ('dnf','position','lap_time'))
    phys=[k for k in K if any(a[k][c]!=b[k][c] for c in p)]
    winner_tick,win=min(k for k in K if int(a[k]['lap'])>laps and a[k]['run']=='0')
    pre=[k for k in K if k[0]<winner_tick and a[k]!=b[k]]
    changes=C.Counter(c for k in K for c in a[k] if a[k][c]!=b[k][c])
    print(new,len(K),len(a),len(b),'physical differences',len(phys),'pre-checker differences',len(pre),'scoring changes',changes)
    assert len(K)==len(a)==len(b) and not phys and not pre
    prev={}; flagged={}
    for k in K:
        tick,car=k;r=a[k]; lap=int(r['lap'])
        if tick>=winner_tick and lap>prev.get(car,lap) and lap>1 and r['run']=='0':
            flagged.setdefault(car,(lap,r['sec'],tick))
        prev[car]=lap
    order=sorted(flagged,key=lambda c:(-flagged[c][0],flagged[c][2],c))
    t=K[-1][0]; terminal=[(c,b[(t,c)]) for c in range(1,25)]
    by_position=sorted(terminal,key=lambda x:int(x[1]['position']))
    actual=[c for c,_ in by_position[:len(order)]]
    assert set(actual)==set(order)
    assert [(flagged[c][0],flagged[c][2]) for c in actual]==[(flagged[c][0],flagged[c][2]) for c in order] # samples cannot resolve within-tick ties
    assert all(r['dnf']=='0' for c,r in terminal if c in flagged)
    print('winner #'+str(win),'sample',a[(winner_tick,win)]['sec'],'ordered results',[(c,flagged[c][0],flagged[c][1]) for c in order])
    print('terminal:',[(c,r['position'],r['lap'],r['run'],r['dnf']) for c,r in by_position])
    for sec in (756.5,808.5,808.6,889.7):
        tick=round((sec+2)*60)
        if (tick,5) in a and (tick,5) in b:
            k=tick,5
            print('#5',sec, {c:(a[k][c],b[k][c]) for c in ('position','lap','run','dnf')})
    j=[json.load(open(f+'.run.json')) for f in (old,new)]
    assert [x['stops'] for x in j[0]['cars']]==[x['stops'] for x in j[1]['cars']]
    assert j[0]['tick']==j[1]['tick'] and j[0]['engagement_pass_events']==j[1]['engagement_pass_events']
    assert open(old+'.hits','rb').read()==open(new+'.hits','rb').read()
    print('same terminal tick/pass markers, stops and list of local OBB hit episodes; not force telemetry')



