import re,pathlib
p=pathlib.Path(__file__).parent
cases=[(4,21,17,372.7),(4,17,15,373.2),(4,19,21,374.8),(4,15,20,374.4),(1812594824,17,15,103.0),(1,24,22,122.8)]
for seed,i,j,time in cases:
 print('\n',seed,i,j,time)
 with (p/f'green-trace-{seed}.err').open() as f:
  for line in f:
   z=line.split()
   if len(z)<7 or z[0]!='GREEN' or int(z[2])!=i:continue
   tick=int(z[1]); sec=tick/60-2
   if not time-5<=sec<=time+1:continue
   if tick%24:continue
   peers=[(int(k),float(ds),float(y),float(v),b) for k,ds,y,v,b in re.findall(r'\((\d+), ([-\d.]+), ([-\d.]+), ([-\d.]+), (true|false)\)',line)]
   lead=next((o for o in peers if o[0]==j),None)
   print(round(sec,2), ' '.join(z[3:13]),'lead',lead)
