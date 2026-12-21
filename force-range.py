import sys,collections
sec0=float(sys.argv[1]);sec1=float(sys.argv[2])
for p in sys.argv[3:]:
 episodes=collections.defaultdict(list)
 for l in open(p):
  z=l.split()
  if len(z)!=9 or z[0]!='CONTACT':continue
  try:
   tick,i,j=map(int,z[1:4]); t=tick/240-2; f=float(z[-1]);s0=float(z[4])
  except ValueError:continue
  if not sec0<=t<=sec1:continue
  series=episodes[i,j]
  if not series or t-series[-1][1]>2:series.append([t,t,f,f/240,s0])
  else:
   last=series[-1];last[1]=t;last[2]=max(last[2],f);last[3]+=f/240
 flat=[(a,b,f,ns,s,i,j)for (i,j),g in episodes.items()for a,b,f,ns,s in g]
 print(p,'episodes',len(flat),'>10kN',sum(x[2]>10000 for x in flat),'>100kN',sum(x[2]>100000 for x in flat),'total impulse',round(sum(x[3] for x in flat)),'Ns')
 for a,b,f,ns,s,i,j in sorted(flat):
  print(i,j,'t=[%.3f,%.3f], s=%.1f %.1f kN, %.1f N s'%(a,b,s,f/1000,ns))
