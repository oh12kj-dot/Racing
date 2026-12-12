"""Coherent offline joint platoon schedule; archives provide measurements only."""
import itertools
import numpy as np
from scipy.optimize import linprog
from wave_calibrate import load,world,body_gap,wrapd
from wave_calibration_clock import packets,corrected

DT=.20
N=30
ARM_LAG=2
DECEL_BASE=2.8
JERK_STEP=.42
MARGIN=.6

def response_space(vehicles,ego,behind_willing):
    '''Input lists one causal lane/platoon branch in front-to-back order.'''
    nc=len(vehicles)
    def ii(i,j):return i*N+j
    bounds=[]
    for i,(ident,x,v,maxa) in enumerate(vehicles):
        for j in range(N):
            if ident==ego and j<ARM_LAG: lo,hi=0,1.5
            # Unconfirmed rear response is a separate branch, not an IDM claim.
            elif not behind_willing and i>next(k for k,g in enumerate(vehicles) if g[0]==ego):
                lo,hi=0,0
            else:lo,hi=-min(DECEL_BASE,maxa),1.5
            bounds.append((lo,hi))
    return bounds

def model(vehicles,ego,branches,*,behind_willing=True,slack=False):
    n=len(vehicles); D=n*N+int(slack)
    def coords(i,k):
        row=np.zeros(D)
        for j in range(k):row[i*N+j]=DT**2*(k-j-.5)
        return row
    def speeds(i,k):
        row=np.zeros(D); row[i*N:i*N+k]=DT;return row
    A=[]; B=[]
    def bound(x,m):A.append(x);B.append(m)
    for i,(ident,x,v,a) in enumerate(vehicles):
        for k in range(1,N+1):
            u=speeds(i,k)
            bound(-u,v)
            # Refuse to deliver additional acceleration as purported reserve.
            if k<N: bound(u,max(.5,v*.02))
        for j in range(N):
            g=np.zeros(D);g[i*N+j]=1.
            if j:g[i*N+j-1]=-1.
            bound(g,JERK_STEP);bound(-g,JERK_STEP)
    for i in range(1,n):
        ident,x,v,available=vehicles[i]
        front,xf,vf,frontcap=vehicles[i-1]
        for k in range(1,N+1):
            t=k*DT
            dx=coords(i,k)-coords(i-1,k)
            # Respect center-to-bumper world dims and per-participant stopping
            # differences; medium-model relative lag only after motion starts.
            d=branches['gap'][i-1]
            hard=branches['stress'][i-1]
            if slack: dx[-1]=-1.
            bound(dx,d+(vf-v)*t-hard[k-1]-MARGIN)
    # Bias toward preserving distance traveled, never an indefinite park.
    score=np.tile(-np.linspace(1.,.25,N),n)
    bounds=response_space(vehicles,ego,behind_willing)
    if slack:
        score=np.r_[score*.000001,1.]
        bounds.append((0,None))
    reach=linprog(score,A_ub=np.array(A),b_ub=np.array(B),
                  bounds=bounds,method='highs')
    return reach

def stress_curve(vf,v,acfront,acrear,tau,start):
    '''Paired lower-bound gap under sudden physical braking after t=start.'''
    def disp(u,a,t):
        q=min(t,u/a)
        return u*q-.5*a*q*q
    f=[]
    for k in range(1,N+1):
        t=k*DT
        z=max(0.,t-start)
        lf=disp(vf,acfront,z)-vf*z
        rlag=max(0.,z-tau)
        lr=disp(v,acrear,rlag)-v*rlag
        f.append(max(0.,lr-lf))
    return f

def branch(vehicles,tau,start,gaps_world=None):
    gaps=[]; risks=[]
    for (p,x,vf,af),(q,u,v,a) in zip(vehicles,vehicles[1:]):
        # In exact archive cases supplied centers have actual per-pair projected
        # combined half length removed below; test fixtures use same sizes.
        gaps.append(x-u-5. if gaps_world is None else gaps_world[(p,q)])
        risks.append(stress_curve(vf,v,af,a,tau,start))
    return dict(gap=gaps,stress=risks)

def challenge(vehicles,ego,gaps_world=None):
    out=[]
    for lag,soon,coop in itertools.product((.23,.38),(.0,.8),(True,False)):
        s=branch(vehicles,lag,soon,gaps_world)
        q=model(vehicles,ego,s,behind_willing=coop,slack=True)
        fixed=0. if q.success else float('inf')
        if q.success: fixed=float(q.x[-1])
        out.append((lag,soon,coop,fixed<1e-4,round(fixed,2)))
    return out
def common_schedule(vehicles,ego,gaps_world=None):
    scenarios=[branch(vehicles,tau,start,gaps_world) for tau,start in itertools.product((.23,.38),(0.,.8))]
    envelope=dict(gap=scenarios[0]['gap'],stress=np.max([x['stress'] for x in scenarios],axis=0))
    return model(vehicles,ego,envelope,behind_willing=False,slack=True)

if __name__=='__main__':
    truth,view=load('pack-packets.txt'); packet=packets('pack-packets.txt')
    for ego,times in ((18,(631.,634.,637.,640.,642.,644.,645.,647.,650.,654.5)),(13,(654.,654.5,655.,655.5,656.,656.5))):
     for t in times:
       k=round((t+2)*60)
       r=corrected(truth,view,packet,k,ego)
       if r is None:continue
       cars,_=r; state=truth[k]; own=state[ego]
       bodies={i:world(s,lat,y,i) for i,(s,lat,_,y,_) in cars.items()}
       # Causally observed lateral sweep. Do not push stable separated passes into a chain.
       ids=[p for p in cars if p==ego or body_gap(bodies[ego],bodies[p])[1]<0.]
       lane=[(i,own[0]+wrapd(s-own[0]),vel,17. if i!=ego else own[5]) for i in ids for s,lat,vel,y,a in [cars[i]]]
       lane.sort(key=lambda row:row[1],reverse=True)
       gaps={(p[0],q[0]):body_gap(bodies[q[0]],bodies[p[0]])[0] for p,q in zip(lane,lane[1:])}
       vals=challenge(lane,ego,gaps)
       all_q=common_schedule(lane,ego,gaps)
       worst_instant=max(((stress-.6-gap,ij,n) for ij,(gap,row) in enumerate(zip(gaps.values(),branch(lane,.38,0.,gaps)['stress'])) for n,stress in enumerate(row)),default=(0.,0,0))
       print(ego,t, [(i,round(x-own[0],1),round(v,2)) for i,x,v,_ in lane], 'common residual',round(all_q.x[-1],2),'independent branch best residual',min(x[-1] for x in vals),'most exposed pair no control',list(gaps)[worst_instant[1]] if gaps else None)
