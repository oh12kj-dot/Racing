import csv,sys
a='narrow-v2-force-tail-8-37'
b='../retirement-witness-20261212/retirement-crawl-active-8-37'
c='../active-snake-narrow-20261212/narrow-v2-8-37'
def read(name):return {(r['tick'],r['car']):r for r in csv.DictReader(open(name+'.csv')) if r.get('dnf')}
A=read(a);C=read(c)
print('production mirror',len(A),sum(C.get(k)==r for k,r in A.items()))
def logs(name):
 return [(x,int(x.split()[1])/240-2.,float(x.split()[-1])) for x in open(name+'.err') if x.startswith('OWN_FORCE ') and 765.05<int(x.split()[1])/240-2<=823.60]
for n in (b,a):
 F=logs(n)
 print(n,len(F),'peak',max([x[2] for x in F],default=0), 'impulse_ns',sum(x[2] for x in F)/240,'#2',[(round(t,3),l.split()[2:4],r) for l,t,r in F if '2' in l.split()[2:4]][:12])
