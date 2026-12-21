from pathlib import Path
p=Path('field-damage.py')
s=p.read_text(encoding='utf8')
s=s.replace('import ctypes as C, pathlib as P, sys, hashlib','import ctypes as C, pathlib as P, sys, hashlib\nfrom concurrent.futures import ThreadPoolExecutor')
s=s.replace('for i in range(end*5):\n    for lib,r in (stock,variant): assert lib.sim_race_step(r,12)==0','pool=ThreadPoolExecutor(max_workers=2)\ndef step(args):\n    lib,r=args\n    assert lib.sim_race_step(r,12)==0\nfor i in range(end*5):\n    list(pool.map(step,(stock,variant)))')
s=s.replace('for lib,r in (stock,variant):lib.sim_race_destroy(r)','pool.shutdown()\nfor lib,r in (stock,variant):lib.sim_race_destroy(r)')
p.write_text(s,encoding='utf8')
