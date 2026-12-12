"""Prospective local terminal feasibility test (read-only)."""
from prospective_transition import *
from scipy.optimize import linprog

def local_bound_gap(cars, ego, lead, n, dt):
    r,l=cars[ego],cars[lead]
    worlds=lambda p,j:world(p[0],p[1],p[3],j)
    gap0,side,sep=body_gap(worlds(r,ego),worlds(l,lead))
    t=n*dt
    # Alternative measured-packet coast versus ordinary track approach
    # decel happens in future even if present speed is steady; no labels.
    d=l[2]*t-1.3*t*t
    return gap0+d, max(0.,l[2]-2.6*t),side

def local_run(cars,td,ego,lead,profile,dt=.20,N=18):
    a=cars[ego]; dest=cars[lead]; v=a[2]
    # Feasibility mode only, no maximum allowed application rate change.
    V=np.array([np.r_[np.ones(k)*dt,np.zeros(N-k),0.] for k in range(N+1)])
    X=np.array([np.r_[np.array([dt*dt*(k-j-.5) for j in range(k)]),np.zeros(N-k),0.] for k in range(N+1)])
    A=[]; B=[]
    def add(row,rhs,allow=False):
        q=row.copy()
        if allow:q[-1]=-1.
        A.append(q); B.append(rhs)
    # Braking already available after current decision/actuator delay; no teleport.
    for i in range(N):
        g=np.zeros(N+1);g[i]=1.
        if i:g[i-1]=-1.
        add(g,.48);add(-g,.48)
    for n in range(1,N+1):
        t=n*dt
        front,lead_v,side=local_bound_gap(cars,ego,lead,n,dt)
        # Unknown future overlap uses conservative longitudinal remaining gap.
        add(X[n],front-v*t-1.,True)
        for p,b in cars.items():
            if p==ego or wrapd(b[0]-a[0])>=0:continue
            sep=body_gap(world(a[0],a[1],a[3],ego),world(b[0],b[1],b[3],p))
            if sep[1]>.15: continue
            # Hold-pace rear alternative: require not transferring reservation room.
            add(-X[n],sep[0]+(v-b[2])*t-1.,True)
    # Triangle-secanted safe upper bound on terminal rolling-stop requirement.
    gap,lv,side=local_bound_gap(cars,ego,lead,N,dt)
    low=v-2.8*N*dt; high=v+1.5*N*dt
    slope=.32+(low+high)/32.
    intercept=-low*high/32.-lv**2/32.
    add(X[N]+slope*V[N],gap-v*(N*dt)-slope*v-intercept-1.,True)
    c=np.r_[-np.ones(N)*1e-6,1.]
    bounds=[((0. if i<2 else -2.8),1.5) for i in range(N)]+[(0.,None)]
    z=linprog(c,A_ub=A,b_ub=B,bounds=bounds,method='highs')
    return None if not z.success else (round(z.x[-1],2), round(float(np.min(z.x[:N])),2))
if __name__=='__main__':
    native,delay=load('pack-packets.txt'); pk=packets('pack-packets.txt')
    refs,_=profiles('pack-packets.txt')
    for t in (637.,639.,640.,641.,642.,643.,644.,645.,645.5,646.,647.):
       k=round((t+2)*60)
       ob=corrected(native,delay,pk,k,18)
       if not ob or 9 not in ob[0]:continue
       print(t,local_run(*ob,18,9,refs[k,18]))
