from pathlib import Path
p=Path(__file__).resolve().parent
x=(p.parent/'race-passing-20261212/passing_metrics.py').read_text()
x=x[:x.index('for seed in seeds:')].replace("Path('../gt3-closed-20261212').resolve()","Path('../gt3-closed-20261212').resolve()")
for a,b in [('<=5','<=8'),('race(p,5)','race(p,8)'),('>5','>8'),('laps=5','laps=8')]: 
 if a=='>5':x=x.replace("d['lap'][:,i]>5","d['lap'][:,i]>8")
 else:x=x.replace(a,b)
x='import os\nfrom pathlib import Path\np0=Path(__file__).resolve().parent\nos.chdir(p0)\n'+x
x+='\nfor path in [p0.parent/"eight-queue-20261212/baseline-4.csv",p0/"tactile-8-4.csv"]:\n'
x+=' if path.with_suffix(".hits").exists(): print(path.name,json.dumps(stats(path)),flush=True)\n'
(p/'eight-metrics.py').write_text(x)
