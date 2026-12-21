from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess as s
def run(q):
 model,laps,seed,wet=q
 exe=Path("target/release/examples/desktop_wear_audit.exe").resolve()
 file=f'{model}-{laps}-{seed}-{wet}.csv'
 with open(file,'w',newline='') as f:
  s.run([str(exe),model,str(laps),str(seed),wet,'assets'],stdout=f,check=True,creationflags=s.BELOW_NORMAL_PRIORITY_CLASS)
 print(file,flush=True)
with ThreadPoolExecutor(2) as e:
 list(e.map(run, [(model,laps,seed,w) for seed in [42,1812594824] for model,laps,w in [('formula',5,'dry'),('gt3',5,'dry'),('gt3',8,'dry'),('gt3',8,'wet'),('formula',8,'dry')]]))

