import sys,numpy as np
p=sys.argv[1]; i=int(sys.argv[2]); a0,b0=map(float,sys.argv[3:5])
g=[]
for l in open(p):
 z=l.split()
 if len(z)<14 or z[0]!='WEAVE':continue
 q=int(z[1])/60-2
 if int(z[2])==i and a0<=q<=b0 and 'rejoin=true' in l:
  g.append([float(z[x]) for x in [7,8,9,6]])
a=np.array(g)
for lag in range(0,6):
 y=a[:-lag,0] if lag else a[:,0]; d=a[lag:,2]
 print('yaw->steer clock lag',lag*.2, np.corrcoef(y,d)[0,1])
print('rms yaw/steer', np.sqrt(np.mean(a[:,[0,2]]**2,axis=0)), 'mean speed',np.mean(a[:,3]))

