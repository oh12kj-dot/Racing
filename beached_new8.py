import csv,sys
for fn in ('production-5-1','../stall-queue-entitlement-20261212/queue-eye-full5-1'):
 r={float(q['sec']):q for q in csv.DictReader(open(fn+'.csv')) if q['car']=='7'}
 dn=next((t for t,q in r.items() if q['dnf']!='0'),None)
 print(fn,'dnf',dn, 'final',r[max(r)])
 if dn:
  for t in (dn-85,dn-75,dn-65,dn-55,dn-45,dn-35,dn-25,dn-15,dn-6,dn-3,dn-1,dn):
   q=r[min(r,key=lambda f:abs(f-t))]; print(tuple(q[x] for x in ('sec','s','t','v','heading','brake','throttle','edge','run','dnf')))
