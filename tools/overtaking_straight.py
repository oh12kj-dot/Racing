"""Main-straight followers from PB2_FIELD_TRACE output (read-only; see docs/overtaking-v3-step7.md)."""
import sys, bisect, statistics as st
L=4139.087
for m in ('off','on'):
    S={}
    for l in open(f'target/diag-strand/straight_{m}.txt'):
        p=l.split(); t=int(p[1])/60
        for q in p[2:]:
            i,r=q.split(':'); s,tt,v,lap=r.split(',')
            S.setdefault(int(i),[]).append((int(lap)*L+float(s),t,float(v),float(tt)))
    def at(c,D):
        a=S[c]; lo=bisect.bisect_left(a,(D,))
        if lo==0 or lo>=len(a): return None
        x0,x1=a[lo-1],a[lo]
        if not (x0[0]<D<=x1[0]) or x1[0]-x0[0]>15: return None
        f=(D-x0[0])/(x1[0]-x0[0]); return tuple(x0[k]+f*(x1[k]-x0[k]) for k in range(1,4))
    def pos(c,t):
        a=S[c]; lo=bisect.bisect_left([0]*0,0) if 0 else None
        # time-sorted too
        lo=bisect.bisect_left(T[c],t)
        if lo==0 or lo>=len(a): return None
        x0,x1=a[lo-1],a[lo]; f=(t-x0[1])/(x1[1]-x0[1]); return tuple(x0[k]+f*(x1[k]-x0[k]) for k in (0,2,3))
    T={c:[x[1] for x in a] for c,a in S.items()}
    ST=list(range(220,1101,40))
    rows=[]
    for lap in range(3,15):
        for c in S:
            base=at(c,lap*L+250)
            if not base: continue
            best=None
            for d in S:
                if d==c: continue
                z=at(d,lap*L+250)
                if z and 0<base[0]-z[0]<0.8 and (best is None or base[0]-z[0]<best[0]): best=(base[0]-z[0],d)
            if not best: continue
            d=best[1]; r=[]
            for s in ST:
                a=at(c,lap*L+s)
                if not a: break
                b=pos(d,a[0])
                if not b: break
                r.append((b[0]-lap*L-s, a[1], b[1], abs(a[2]-b[2])))
            if len(r)==len(ST): rows.append((best[0],r))
    print(m,'pairs',len(rows))
    for lo,hi in ((0,.3),(.3,.45),(.45,.8)):
        R=[r for g,r in rows if lo<=g<hi]
        if not R: continue
        print(f' time gap at s250 {lo}-{hi}: n {len(R)}  [s: bumper gap m, follower v, dv, lateral sep]')
        print('  '+' | '.join(f'{s}: {st.mean(x[i][0] for x in R)-4.6:.1f} v{st.mean(x[i][1] for x in R):.0f} {st.mean(x[i][1]-x[i][2] for x in R):+.2f} {st.median(x[i][3] for x in R):.1f}' for i,s in enumerate(ST) if i%2==0))
        k=ST.index(900); print('  min bumper gap at s900: %.1f, closest anywhere %.1f'%(min(x[k][0] for x in R)-4.6, min(y[0] for x in R for y in x)-4.6))
