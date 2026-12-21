import csv,json
from pathlib import Path
p=Path('target/exp')
marks={'stock':('exactLiveReserve',4020,4188),'old_trial':('wetInitialStop',4077,4240)}
out={}
for mode,(tag,first,last) in marks.items():
 selected=[]
 for r in csv.DictReader((p/(tag+'-W5-547197.csv')).open()):
  tick=int(r['tick'])+120
  if first<=tick<=last and r['car'] in ('22','23'):
   selected.append({'tick':tick,**{k:float(r[k]) for k in ('car','s','t','v','heading','th','br','steer','target','paint','hit')}})
 state=[]
 for line in p.joinpath(tag+'.err').read_text(encoding='utf8').splitlines():
  s=line.split(',',11)
  if s[0]=='wet_life' and s[2]=='23' and first<=int(s[1])<=last:
   state.append({'tick':int(s[1]),'s':float(s[3]),'y':float(s[4]),'speed':float(s[5]),'decision':s[6],'owner':s[9],'target_q':float(s[10]),'details':s[11]})
 out[mode]={'drive':selected,'lifecycle':state}
Path('tools/fixtures/gt3_wet_native_route_pair.json').write_text(json.dumps(out,separators=(',',':')),encoding='utf8')
