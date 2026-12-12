"""Summarize retained ABI public trajectories. This is not a flags, force, or path observer."""
import csv,itertools as I,collections as C,sys
L=4139.087092919 # Aoyama frame asset length
for f,lap in zip(sys.argv[1::2],sys.argv[2::2]):
    lap=int(lap); h={}; bouts=[]; pair={}; passing=[]; prev=None; dt=0
    def add(key,t,s,v,g):
        a=h.get(key)
        if not a or (t-a[1]>dt*1.5):
            if a: bouts.append((key,a))
            h[key]=[t,t,s,v,v,g,g]
        else:
            a[1]=t;a[3]=min(v,a[3]);a[4]=max(v,a[4]);a[5]=min(g,a[5]);a[6]=max(g,a[6])
    for _,g in I.groupby(csv.DictReader(open(f)),lambda r:r['tick']):
        try:
            rows=[tuple(float(r[k]) for k in 'car sec s t v kappa heading edge lap run pit'.split()) for r in g]
        except (ValueError,TypeError):break
        if len(rows)!=24:continue
        t=rows[0][1]
        if prev is None:prev=t;continue
        if not dt:dt=t-prev
        prev=t
        if t<3:continue
        def status(r):
            if r[9]==2:return 'withdrawn'
            if r[10]!=0:return 'pit'
            if r[8]>lap:return 'cooldown'
            if r[4]<1 or r[9]!=0:return 'stationary'
            return 'racing'
        for x in rows:
            i,_,s,lat,v,k,yaw,edge,l,run,pit=x
            if status(x)!='racing':continue
            nbr=[(y,(y[2]-s+L/2)%L-L/2) for y in rows if y[0]!=i and status(y) not in ('withdrawn','pit')]
            front=[(d,y) for y,d in nbr if 4<d<38 and abs(y[3]-lat)<2.0]
            if front:
                d,y=min(front)
                if v<22 and y[4]<23:
                    kind=status(y)
                    if kind=='racing' and (abs(y[6])>.27 or y[7]<1):kind='unstable'
                    if abs(k)>.004:kind+='/bend'
                    add((kind,int(i)+1,int(y[0])+1),t,s,v,d)
            for y,g in nbr:
                if status(y)!='racing' or abs(g)>36 or l!=y[8] or l==0: continue
                tag=(int(i)+1,int(y[0])+1)
                p=pair.get(tag)
                if p and t-p[1]>dt*1.5:p=None
                if not p and 5.5<g<30 and min(v,y[4])>12.:
                    pair[tag]=[t,t,None,None,None];continue
                if not p:continue
                p[1]=t
                if abs(g)<4.8 and 2.1<abs(y[3]-lat)<6 and min(edge,y[7])>1.1 and abs(yaw)<.25 and abs(y[6])<.25: p[2]=t;p[3]=s
                if g>5.5: p[4]=None
                if p[2] is not None and g< -6 and min(v,y[4])>10:
                    if p[4] is None:p[4]=t
                    elif t-p[4]>=1.5:
                        passing.append((tag,round(p[2],2),round(t,2),round(p[3],1)));del pair[tag]
                elif p[4] is not None:p[4]=None
    bouts.extend(h.items())
    print(f,'end',t,'kinematic passes',len(passing),passing)
    d=C.defaultdict(list)
    for key,a in bouts:
        dur=a[1]-a[0]+dt
        if dur>=2.:d[key[0]].append((round(dur,2),key[1:],*[round(x,2) for x in a]))
    for k,z in sorted(d.items()):print(k,len(z),sorted(z,reverse=True)[:6])

