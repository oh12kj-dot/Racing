from pathlib import Path
import ast,re,collections
def line(x):return dict(re.findall(r'(\w+)=(\d*\.?\d+)',x))
def measure(tag,seed,laps,gate):
 p=Path('target',f'{tag}-F-{seed}-{laps}.txt')
 if not p.is_file():return
 words=p.read_text().splitlines()
 vals=[line(x)for x in words if x.startswith('time=')]
 if not vals:return
 print(p.name)
 for v in vals:
  if v!=vals[-1] and int(v['time'])//60 not in (30,60,90,gate):continue
  t=float(v['time'])/60
  print(f' {t:>7.2f}s: checker {v["finish"]}/24, first {int(v["winner"])/60:.2f}s, passes {v["passes"]}, pit {v["totalStops"]}, dnf-physical {v["dnf"]}, nonfinite {v["invalid"]}')
  print('    centre/box/slow (car-s), contact samples/peak kN/score kNs:',*[round(float(v[k])/f,2)for k,f in [('out',60),('bodyOut10Hz',10),('slow',60),('hit',1),('peak',1000),('impulse',1000)]])
 if words and words[-1].startswith('FINAL'):
  x=words[-1]
  order=ast.literal_eval(x[6:x.index(']')+1])
  ids=[n+1 for n,k in enumerate(re.findall(r'\b(?:None|Some)\b',x)) if k=='None']
  y=x.split(' PIT ')[1].split(' STOPS ')
  print('    final sorted order: ',[n+1 for n in order], 'not classified:',ids)
  print('    pit lap histogram/visit count histogram: ',dict(collections.Counter(ast.literal_eval(y[0]))),dict(collections.Counter(ast.literal_eval(y[1]))))
for seed,laps,gate in [(1812594824,5,330),(42,8,570)]:
 for tag in (('gold','qualify') if seed!=42 else ('verify','verify-near')):measure(tag,seed,laps,gate)
