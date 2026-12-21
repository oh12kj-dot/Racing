import pathlib,sys,re,statistics,math,collections
import itertools
for folder in sys.argv[1:]:
 print(folder)
 groups=collections.defaultdict(list)
 for p in sorted(pathlib.Path(folder).glob('*.log')):
    ls=p.read_text().splitlines()
    data={k:[dict(x.split('=',1) for x in l.split()[1:] if '=' in x) for l in ls if l.startswith(k+' ')] for k in ['BLOCK','MINHOLD','GT3STOP','TRANSIT']}
    print(next((l for l in ls if l.startswith('GT3RESULT')),'PENDING '+p.name))
    if not data['GT3STOP']: continue
    name=p.stem.rsplit('-',1)[0]
    for stop in data['GT3STOP']:
        car=stop['car']
        stop.update(file=p.stem)
        transit=next((t for t in data['TRANSIT'] if t['car']==car),{})
        stop.update(transit)
        groups[name].append(stop)
    slow=max(data['GT3STOP'],key=lambda s:int(s['total']))
    big=max(data['GT3STOP'],key=lambda s:int(s['wait']))
    for stop in (slow,big) if slow!=big else (slow,):
      car=stop['car']
      blockers=collections.defaultdict(list)
      for block in data['BLOCK']:
        if block['car']==car: blockers[block['by'],block['phase']].append(block)
      ticks={int(v['tick']) for bs in blockers.values() for v in bs}
      counts=collections.Counter()
      for t,bs in itertools.groupby((b for b in data['BLOCK'] if b['car']==car),key=lambda b:b['tick']):
         bs=list(bs); counts['gates']+=1
         criteria=[('all_upstream_call',lambda b:b['phase']=='Called' and float(b['target']) <= -10 and float(b['until_own'])>=-1),('all_over40',lambda b:float(b['ds']) < -40),('all_reserveonly',lambda b:b['reserveonly']=='true'),('all_in_working_side',lambda b: float(b['t']) > 18.5)]
         for c,fn in criteria:
             if all(map(fn,bs)): counts[c]+=1
      print(' SLOW',stop,'holdticks:',len(ticks),sum(a['car']==car for a in data['MINHOLD']), 'sole',dict(counts))
      for key,b in blockers.items():
         print('  by',key,'ticks',len(b),'t',b[0]['tick'],b[-1]['tick'],'ds',b[0]['ds'],b[-1]['ds'],'lateral',b[0]['t'],b[-1]['t'],'target',b[0]['target'],'v',b[0]['v'],b[-1]['v'])
    for mode,fn in [('upstream',(lambda b:b['phase']=='Called' and float(b['target']) <= -10 and float(b['until_own'])>=-1)),('over40',lambda b:float(b['ds']) < -40)]:
      ct=collections.Counter()
      for key,bs in itertools.groupby(sorted(data['BLOCK'],key=lambda b:(b['car'],b['tick'])),key=lambda b:(b['car'],b['tick'])):
        bs=list(bs);ct['all']+=1;ct['sole']+=int(all(map(fn,bs)))
      print(' GLOBAL',mode,dict(ct))
 for name,stops in groups.items():
    print(name,len(stops))
    for t in ['service','wait','total','actual_stop','zone_time']:
      v=sorted(int(s[t])/60 for s in stops if t in s)
      if not v:continue
      print(t,len(v),*(round(k,3) for k in [min(v),statistics.median(v),v[math.ceil(len(v)*.95)-1],max(v)]), 'under1',sum(x<1 for x in v),'over5',sum(x>5 for x in v),'over10',sum(x>10 for x in v),'over15',sum(x>15 for x in v))
