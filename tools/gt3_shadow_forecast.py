"""Local-motion predictor used by the offline GT3 shadow evaluator.

Only time-aligned state and a static speed map are inputs. Extrapolation beyond
the short window is explicitly illustrative; it cannot authorize a maneuver.
"""
import numpy as np

from gt3_shadow_paths import DT, TT, extents

HYPOTHESES=("tracked","early_brake","hold_side")

def forecast(car,rail,start,hypothesis="tracked"):
    x=np.empty_like(TT)
    v=np.empty_like(TT)
    x[0]=start
    v[0]=max(0.,car.v)
    early=(hypothesis=="early_brake")
    q0=float(car.t-rail.at("t",start))
    slope=float((rail.at("t",start+2.)-rail.at("t",start-2.))*.25)
    qdot=float(np.clip(car.lateral_speed-slope*v[0],-2.5,2.5))
    # The recent estimate is bounded and decays; it is not applied for the
    # whole corner. Keep the measured speed residual briefly instead of
    # snapping a slower or faster driver to the nominal line pace.
    v0ref=float(rail.at("v",start+v[0]*.15))
    vdelta=float(np.clip(v[0]-v0ref,-12.,8.))
    a0=float(np.clip(car.longitudinal_accel,-8.,3.5))
    for j in range(1,len(x)):
        time=TT[j]
        preview=.15+(.30 if early else 0.)
        ref=float(rail.at("v",x[j-1]+v[j-1]*preview))
        want=max(0.,ref+vdelta*np.exp(-time/1.7))
        a=(want-v[j-1])/.8
        blend=np.exp(-time/.52)
        observed=min(a0,-2.0) if early else a0
        a=np.clip(a*(1.-blend)+observed*blend,-7.5,3.0)
        v[j]=max(0.,v[j-1]+a*DT)
        x[j]=x[j-1]+.5*(v[j-1]+v[j])*DT
    drift=qdot*.7*(1.-np.exp(-TT/.7))
    # When the traffic car is already offset, do not depend on it yielding.
    # One path keeps its offset, others allow only modest settling.
    settle=1. if hypothesis=="hold_side" else .72+.28*np.exp(-TT/3.6)
    t=rail.at("t",x)+q0*settle+drift
    hl,hw,_=extents(car.body,rail,x,t,car.heading)
    return x,v,t,hl,hw


def hybrid_traffic(car,rails,start,guard=True,braking_guard=False):
    """Use observed acceleration near term, return to baseline by t=2 s.

    Keep time-aligned legacy branches in the traffic envelope after t=1 s.
    They are uncertainty guards, not a second contradictory steering request.
    """
    from gt3_shadow_paths import project, blend
    rail=rails[car.id%3]
    legacy=[project(car,rails,start,e) for e in (False,True)]
    change=blend((TT-1.)/1.)
    def merge(now,then,weight):
        x=now[0]+(then[0]-now[0])*weight
        t=now[2]+(then[2]-now[2])*weight
        v=np.maximum(0.,np.gradient(x,DT))
        v[0]=max(0.,car.v)
        hl,hw,_=extents(car.body,rail,x,t,car.heading)
        return x,v,t,hl,hw
    fast,slow,held=[forecast(car,rail,start,h) for h in HYPOTHESES]
    tracked=merge(fast,legacy[0],change)
    out=[tracked,merge(slow,legacy[1],change),merge(held,legacy[0],change)]
    if guard:
        add=blend((TT-.7)/.5)
        out.extend(merge(tracked,a,add) for a in legacy)
    if braking_guard and car.longitudinal_accel < -3.0 and car.v > 8.:
        out.extend(brake_continuation(car,rail,start,tracked,seconds) for seconds in (.9,1.55))
    return tuple(out)


def brake_continuation(car,rail,start,normal,seconds):
    """Occupancy branch, never the nominal forecast: traffic already braking
    may sustain the brake rather than immediately recover the racing-line pace.
    """
    x=np.empty_like(TT)
    v=np.empty_like(TT)
    x[0]=start
    v[0]=max(0.,car.v)
    braking=float(np.clip(car.longitudinal_accel,-6.5,-3.0))
    for j in range(1,len(TT)):
        # Do not hold the initial measured deceleration for a whole corner.
        a=braking if TT[j]<=seconds else np.clip((normal[1][j]-v[j-1])/.85,-6.5,1.2)
        v[j]=max(0.,v[j-1]+float(a)*DT)
        x[j]=x[j-1]+.5*(v[j-1]+v[j])*DT
    q0=car.t-rail.at("t",start)
    slope=float((rail.at("t",start+2.)-rail.at("t",start-2.))*.25)
    drift=float(np.clip(car.lateral_speed-slope*v[0],-2.5,2.5))*.7*(1.-np.exp(-TT/.7))
    t=rail.at("t",x)+q0+drift
    hl,hw,_=extents(car.body,rail,x,t,car.heading)
    return x,v,t,hl,hw
