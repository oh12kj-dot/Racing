import csv,pathlib,sys
p=pathlib.Path(__file__).parent.parent/'rejoin-asphalt-20261212'
seed,root,ego,lead=int(sys.argv[1]),float(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4])
with open(p/f'release-v7-full-{seed}.csv') as f:
 for r in csv.DictReader(f):
  u=float(r['sec'])
  if u>root+4:break
  if u<root-2.5 or round(u*20)%10 or (i:=int(r['car'])+1) not in (ego,lead):continue
  print(u,i,*[r[k] for k in ['lap','s','t','v','heading','throttle','brake','edge','leadgap','run','pit']])
