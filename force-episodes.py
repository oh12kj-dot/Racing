import sys,collections
for p in sys.argv[1:]:
 episodes=collections.defaultdict(list)
 for l in open(p):
  z=l.split()
  if len(z)!=9 or z[0]!='CONTACT':continue
  tick,i,j=map(int,z[1:4]); t=tick/240-2
  f=float(z[-1]); series=episodes[i,j]
  if not series or t-series[-1][1]>2:
   series.append([t,t,f,f/240])
  else:
   last=series[-1]; last[1]=t; last[2]=max(last[2],f);last[3]+=f/240
 print(p)
 for (i,j),g in episodes.items():
  for a,b,f,ns in g:
   if 535<a<590:print(i,j, 't=[%.3f,%.3f], %.1f kN, %.1f N s'%(a,b,f/1000,ns))
