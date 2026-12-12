import collections as C,csv,itertools as I,sys,json,bisect
A=json.load(open('../../dist/RaceSpectator-steady-rejoin-20261212/RaceSpectator/SimAssets/tracks/aoyama_ring.frames.json'));L=A['length'];FS=A['frames'];SS=[f[0] for f in FS]
def analyze(f,laps):
    old={}; bouts=[]; hist={}; t0=None; dt=None
    def add(k,t,s,v,d):
        a=hist.get(k)
        if a is None or t-a[1]>1.5*dt: 
            if a is not None: bouts.append((k,a))
            hist[k]=[t,t,s,v,v,d,d,1]
        else:
            a[1]=t;a[3]=min(a[3],v);a[4]=max(a[4],v);a[5]=min(a[5],d);a[6]=max(a[6],d);a[7]+=1
    for _,gg in I.groupby(csv.DictReader(open(f)),lambda r:r['tick']):
        a=[]
        for r in gg:
            try: a.append((int(r['car'])+1,*[float(r[k]) for k in 's t v kappa heading edge'.split()],*[int(r[k]) for k in ('lap','run','pit')],float(r['sec'])))
            except (ValueError,TypeError): break
        if len(a)!=24: continue
        t=a[0][-1]
        if t0 is None:t0=t
        if dt is None:
            if not old:old={None:t};continue
            dt=t-old.pop(None);old={}
        status=lambda r: 'withdrawn' if r[8]==2 else 'pit' if r[9] else 'cooldown' if r[7]>laps else 'stationary' if r[3]<1 or r[8] else 'active'
        for i,x in enumerate(a):
            if t<15 or status(x)!='active' or abs(x[5])>.12 or x[6]<1.6:continue
            nbr=[((y[1]-x[1]+L/2)%L-L/2,y) for y in a if y is not x and status(y) not in ('withdrawn','pit')]
            for z,y in nbr:
                k=(x[0],y[0])
                dy=y[2]-x[2]
                typ=status(y)
                if abs(z)<6 and 2.1<abs(dy)<5.5 and typ=='active' and min(x[3],y[3])>15 and abs(y[5])<.12:
                    add(('parallel',*k),t,x[1],x[3],z)
                if 7<z<45 and abs(dy)<1.6 and abs(x[4])<.0025 and 9<x[3]<24:
                    if typ=="active" and (abs(x[3]-y[3])>3 or abs(y[5])>.12 or y[6]<1.6):continue
                    # Candidate side only; not a physical, forward-curvature, visibility or flag clearance.
                    for j in (-3.,3.):
                        e=x[2]+j
                        fs=[FS[max(0,bisect.bisect_right(SS,(x[1]+p)%L)-1)] for p in (0,10,20,30)]
                        if any(not (-f[11]+1.15 < e < f[10]-1.15) for f in fs):continue
                        if any(abs(w[2]-x[2]-j)<2.3 and -12<d<32 for d,w in nbr):continue
                        add(('follow-'+typ,*k),t,x[1],x[3],z)
                        break
    bouts.extend(hist.items())
    print(f,t0,t,dt)
    labels=C.defaultdict(list)
    for k,b in bouts:
        dur=b[1]-b[0]+dt
        if dur>=1.95: labels[k[0]].append((round(dur,2),k[1:],*[round(q,2) for q in b[:-1]]))
    for k,items in labels.items():
        print(k,len(items),sorted(items,reverse=True)[:12])
for f,l in zip(sys.argv[1::2],sys.argv[2::2]):analyze(f,int(l))



