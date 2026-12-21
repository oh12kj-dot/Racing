import re,sys,pathlib,statistics,json,bisect
p=pathlib.Path(__file__).parent
track=json.load((p/'assets/tracks/aoyama_ring.frames.json').open())
frames=track['frames']; ss=[x[0] for x in frames]
def kappa(s):return frames[max(0,bisect.bisect(ss,s)-1)][-1]
def moves(g,k,eps):
 z=[(1 if x[k]>0 else -1) for x in g if abs(x[k])>eps]
 return sum(a!=b for a,b in zip(z,z[1:]))
for f in map(pathlib.Path,sys.argv[1:]):
 rows={}
 for line in f.open():
  if not line.startswith('WEAVE '):continue
  z=line.split()
  if len(z)<13:continue
  ti,i,lap=map(int,z[1:4]); s,t,v,y,r,d,a,b=map(float,z[4:12])
  if not 5<v<17 or abs(kappa(s))>.012 or ti<2400:continue
  row=(ti/60-2,s,t,v,y,r,d,a,b,lap,' '.join(z[12:]))
  rows.setdefault(i,[]).append(row)
 out=[]
 for i,g in rows.items():
  pieces=[]; cur=[]
  for x in g:
   if cur and x[0]-cur[-1][0]>.21: pieces.append(cur);cur=[]
   cur.append(x)
  for g in pieces+[cur]:
   if len(g)<20:continue
   si=moves(g,6,.09);yi=moves(g,4,.12); w=max(x[2]for x in g)-min(x[2]for x in g)
   if si<2 or (yi<2 and w<1.8):continue
   tags={k:statistics.Counter(re.search(r'\b'+k+r'=([^ ]+)',x[-1]).group(1)for x in g) for k in ['pit','rejoin','flags','yellow','path','release']}
   v=statistics.median(x[3]for x in g)*3.6
   out.append((len(g),i,g[0],g[-1],si,yi,w,v,tags))
 print(f.name)
 for n,i,a,b,si,yi,w,v,k in sorted(out,key=lambda x:-x[0])[:16]:
  print(f'{a[0]:.1f}-{b[0]:.1f} #{i} lap{a[9]} s{a[1]:.0f}->{b[1]:.0f} median {v:.0f} kmh; steer reversals{si}, yaw{yi}, side swing{w:.1f}',{k:dict(x) for k,x in k.items()})

