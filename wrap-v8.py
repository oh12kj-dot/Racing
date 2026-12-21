from pathlib import Path
p=Path("v8-space-fit.py")
s=p.read_text(encoding="utf-8-sig")
s=s.replace('frames=json.loads((pkg/"SimAssets/tracks/aoyama_ring.frames.json").read_text(encoding="utf-8-sig"))["frames"]','track=json.loads((pkg/"SimAssets/tracks/aoyama_ring.frames.json").read_text(encoding="utf-8-sig")); frames=track["frames"]; lap=track["length"]')
s=s.replace(" def c(u):"," def c(u):"+chr(10)+"  u%=lap")
s=s.replace('eligible=[(abs(car["s"]-sbox)+abs(car["t"]-20)*3,int(k),car)','eligible=[(abs((car["s"]-sbox+lap*.5)%lap-lap*.5)+abs(car["t"]-20)*3,int(k),car)')
s=s.replace("for c in itertools.product(range(10,23,2),range(12,25,2),(0,2,4),(0,2,4)):","for c in itertools.product(range(6,29,2),range(4,31,2),(0,),(0,)):")
s=s.replace(" if g[1]>0 and g[2]>36:"+chr(10)+"  pool.append((min(g[0],g[1],g[2]-37),g,c))"," if g[2]>37:"+chr(10)+"  pool.append((min(g[0],g[2]-37),g,c))")
p.write_text(s,encoding="utf8")
