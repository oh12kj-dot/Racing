"""Offline shadow planner. Only reads past/in-frame state, plus static track/vehicle data.

Nothing in the simulator imports this module; it cannot write steering or pedals.
A candidate passing this screen means "worth re-evaluating", not "safe to deploy".
"""
from dataclasses import dataclass
import numpy as np

DT = .10
LOOK_TIME = 20.0
NEAR_TIME = 3.0
ROAD_M = 415.0
MARGIN = .15
NEAR_LONG = .65
NEAR_LAT = .18
HEADWAY = 1.0
MERGE_TIME = 2.0
SIDE_NAMES = ("left","right","left-fit","right-fit")
TIMED_SIDES = ("left-timed","right-timed")

@dataclass(frozen=True)
class Body:
    length: float
    width: float

@dataclass(frozen=True)
class Car:
    id: int
    s: float
    t: float
    v: float
    heading: float
    body: Body
    lateral_speed: float = 0.0
    longitudinal_accel: float = 0.0

@dataclass(frozen=True)
class Rail:
    length: float
    x: np.ndarray
    t: np.ndarray
    v: np.ndarray
    wl: np.ndarray
    wr: np.ndarray
    k: np.ndarray

    def at(self, field, s):
        return np.interp(np.mod(s, self.length), self.x, getattr(self, field))

def wrapped_diff(a,b,l):
    return (a-b+l*.5)%l-l*.5

def blend(x):
    u=np.clip(x,0.,1.)
    return u**3*(10.+u*(-15.+6.*u))

def halves(body, yaw):
    c, s=np.abs(np.cos(yaw)),np.abs(np.sin(yaw))
    return .5*(body.length*c+body.width*s), .5*(body.width*c+body.length*s)

def extents(body, rail, ds, t, heading):
    # Approximation in curvilinear coordinates: widen the footprint for body yaw.
    positions=np.maximum.accumulate(ds+np.arange(len(ds))*1.e-4)
    slope=np.gradient(t,positions)
    denom=np.maximum(.45,1.-np.abs(rail.at("k",ds)*t))
    yaw=np.arctan(slope/denom)
    yaw[0]=heading
    hl, hw=halves(body,yaw)
    # A nose or tail can enter a narrowing corridor before the centre.
    wl=np.minimum.reduce([rail.at("wl",ds+dx*hl) for dx in [-1,0,1]])
    wr=np.minimum.reduce([rail.at("wr",ds+dx*hl) for dx in [-1,0,1]])
    return hl, hw, np.minimum(wl-t-hw,wr+t-hw)-MARGIN

TT=np.arange(0.,LOOK_TIME+DT*.5,DT)
def advance(car, rail, start, speed_bias=0., cap=None, early=False, tactical=False):
    x=np.empty_like(TT)
    v=np.empty_like(TT)
    x[0]=start
    v[0]=max(0.,car.v)
    for j in range(1,len(x)):
        # Fixed low-cost integration. No future observed state is consulted.
        # A late/early brake forecast is a distinct occupancy hypothesis.
        preview = .12 + (.32 if early else 0.)
        ref_v = float(rail.at("v",x[j-1]+preview*v[j-1]))
        request=min(ref_v+speed_bias,max(0.,car.v)+(4.0 if tactical else 2.5))
        if early and TT[j]<1.1:
            request=min(request,max(0.,car.v)-min(2.5,2.5*TT[j]))
        if cap is not None:
            g=cap[0][j-1]-x[j-1]-(car.body.length+cap[2])*.5
            desired=NEAR_LONG + HEADWAY*v[j-1]
            request=min(request,cap[1][j-1]+.45*(g-desired))
        dv=np.clip(request-v[j-1],-7.*DT,3.0*DT)
        v[j]=max(0.,v[j-1]+dv)
        x[j]=x[j-1]+.5*(v[j-1]+v[j])*DT
    return x,v

def project(car, rails, start, early=False):
    rail=rails[car.id%3]
    x,v=advance(car,rail,start,early=early)
    offset=car.t-rail.at("t",start)
    # Do not extrapolate a lateral transient at a fixed rate indefinitely.
    drift=np.clip(car.lateral_speed,-1.0,1.0)*(1.-np.exp(-TT))*0.7
    t=rail.at("t",x)+offset+drift
    hl,hw,_=extents(car.body,rail,x,t,car.heading)
    return x,v,t,hl,hw

def choose_end(mask):
    ids=np.flatnonzero(mask)
    return int(ids[0]) if len(ids) else None

def sustained_index(mask, frames):
    """First index at which the whole trailing window was clear (no look-ahead shortcut)."""
    clear=np.convolve(mask.astype(np.int32),np.ones(frames,dtype=np.int32),mode="valid")
    i=choose_end(clear==frames)
    return None if i is None else i+frames-1

def pair_room(ego,rail,x,t,scenarios):
    e_hl,e_hw,_=extents(ego.body,rail,x,t,ego.heading)
    for rx,_,rt,rhl,rhw in scenarios:
        overlap=np.abs(x-rx)<e_hl+rhl+NEAR_LONG
        share=np.abs(t-rt)<e_hw+rhw+NEAR_LAT
        if np.any(overlap & share & (x-ego.s<=ROAD_M)):
            return False
    return True

def road_fit(rail,x,absolute_t,body):
    reserve=body.width*.5+.39
    hi=rail.at("wl",x)-reserve
    lo=-rail.at("wr",x)+reserve
    target=np.minimum(np.maximum(absolute_t,lo),hi)
    return np.convolve(np.pad(target,2,mode="edge"),[1/16,4/16,6/16,4/16,1/16],mode="valid")

def evaluate_path(ego, rail, traffic, x, t):
    hl,hw,road=extents(ego.body,rail,x,t,ego.heading)
    road_check=(x-ego.s)<=ROAD_M
    near=TT<=NEAR_TIME
    collision_min=1000.
    blocker=None
    for j,scenarios in traffic.items():
        for o_x,_,o_t,o_hl,o_hw in scenarios:
            # Uncertainty grows within the short horizon only; we never declare
            # long-distance traffic clear from a constant-speed extrapolation.
            long=np.abs(x-o_x)-hl-o_hl-NEAR_LONG-.12*TT
            lat=np.abs(t-o_t)-hw-o_hw-NEAR_LAT-.04*TT
            k=int(np.argmin(np.maximum(long[near],lat[near])))
            m=float(max(long[k],lat[k]))
            if m<collision_min:
                collision_min=m
                blocker=j if m<=0. else None
    min_i=int(np.argmin(np.where(road_check,road,np.inf)))
    road_m=float(road[min_i])
    early_m=float(np.min(road[near]))
    early_possible=early_m>=0 and collision_min>0
    # This is only a planned conditional return. No certification follows
    # from a predicted longitudinal position beyond the near horizon.
    return {
        "road_margin":round(road_m,4),"road_at":round(float(x[min_i]%rail.length),2),
        "near_road_margin":round(early_m,4),"traffic_margin":round(collision_min,4),
        "blocker":blocker,"near_clear":bool(early_possible),
        "usable":bool(early_possible and road_m>=0),
        "_prefix":(x[near],t[near],hl[near],hw[near]),
    }

def branch_retreat(ego, rival, rail, traffic, x, v, q, switch_time=1.7, adaptive=False):
    # Switch before the short forecast expires, keeping position, speed and
    # lateral rate continuous. The forecast includes only prior samples and maps.
    mid=int(round(switch_time/DT))
    x2=x.copy()
    v2=v.copy()
    opposing_x=np.minimum.reduce([h[0] for h in traffic[rival.id]])
    opposing_v=np.minimum.reduce([h[1] for h in traffic[rival.id]])
    half_pair=.5*(ego.body.length+rival.body.length)
    for k in range(mid+1,len(TT)):
        gap=opposing_x[k-1]-x2[k-1]-half_pair
        # Fall behind until the swept pair has a clear longitudinal gap.
        want=min(float(rail.at("v",x2[k-1]+v2[k-1]*.12)),
            max(0.,opposing_v[k-1]+.65*(gap-(4.+.5*v2[k-1]))))
        v2[k]=max(0.,v2[k-1]+np.clip(want-v2[k-1],-5.5*DT,2.0*DT))
        x2[k]=x2[k-1]+.5*(v2[k-1]+v2[k])*DT
    q2=q.copy()
    rate=(q[mid]-q[mid-1])/DT
    age=TT[mid:]-TT[mid]
    q2[mid:]=q[mid]+rate*age*(1.-blend(age/.7))
    steady=(TT>=TT[mid]+.45)&(opposing_x-x2>=half_pair+4.+v2*.20)
    dep=sustained_index(steady,4) if adaptive else choose_end(steady)
    if adaptive:
        ref=rail.at("t",x2)
        fit=road_fit(rail,x2,ref+q2,ego.body)-ref
        join=blend((TT-TT[mid])/MERGE_TIME)
        q2=q2+(fit-q2)*join
    if dep is not None:
        q2*=1.-blend((TT-TT[dep])/MERGE_TIME)
    y=rail.at("t",x2)+q2
    ev=evaluate_path(ego,rail,traffic,x2,y)
    if adaptive:
        ev["modeled_pair_room"]=bool(pair_room(ego,rail,x2,y,traffic[rival.id]))
        ev["usable"]=bool(ev["usable"] and ev["modeled_pair_room"])
    ev["_trajectory"]=(x2,v2,y)
    ev["from_sec"]=round(float(TT[mid]),2)
    ev["retreat_sec"]=None if dep is None else round(float(TT[dep]),2)
    ev["complete_geometry"]=bool(dep is not None and ev["usable"])
    return ev

def candidate(kind, ego, rival, rails, traffic, legacy_offset=None):
    rail=rails[ego.id%3]
    r_start=ego.s+wrapped_diff(rival.s,ego.s,rail.length)
    r_x,r_v,_,_,_=traffic[rival.id][0]
    following=kind in ("follow","retreat")
    adaptive=kind in TIMED_SIDES
    side=kind in SIDE_NAMES or adaptive
    x,v=advance(ego,rail,ego.s,.7 if not following else 0.,
        cap=(r_x,r_v,rival.body.length) if following else None,tactical=kind!="follow")
    ref=rail.at("t",x)
    q0=ego.t-ref[0]
    q_other=rival.t-rails[rival.id%3].at("t",r_start)
    q_gap=(ego.body.width+rival.body.width)*.5+.47
    q_goal=q0 if kind=="retreat" else 0.
    if side:
        direction=1 if kind.startswith("left") else -1
        target_side=rails[rival.id%3].at("t",x)+q_other+direction*q_gap
        if adaptive:
            # During potential overlap use the other car's time-aligned path,
            # not its static line sampled where our car happens to be.
            other_s=np.array([h[0] for h in traffic[rival.id]])
            other_t=np.array([h[2] for h in traffic[rival.id]])
            threat=np.min(np.abs(other_s-x),axis=0)
            near=blend(np.clip((28.-threat)/18.,0.,1.))
            other_bound=direction*np.max(direction*other_t,axis=0)
            target_side=target_side*(1.-near)+(other_bound+direction*q_gap)*near
        if kind.endswith("-fit") or adaptive:
            target_side=road_fit(rail,x,target_side,ego.body)
        q_track=target_side-ref
        # Start from the observed position, not a snap to the candidate line.
        q=q0+(q_track-q0)*blend(TT/MERGE_TIME)
    elif kind=="legacy":
        q=q0+(legacy_offset-q0)*blend(TT/MERGE_TIME)
    else:
        q=q0+(q_goal-q0)*blend(TT/MERGE_TIME)

    # A pass candidate must explicitly expose a fallback to tuck behind.
    # This checks geometry for the long portion, not traffic beyond NEAR_TIME.
    # Retreat holds the side when close and only draws toward the reference
    # when a conservative rear clearance opens in both forecasts.
    retirement=None
    if kind=="retreat":
        ahead_worst=np.minimum.reduce([h[0] for h in traffic[rival.id]])-x
        clear=(ahead_worst>=.5*(ego.body.length+rival.body.length)+4.0+v*.20) & (TT>=.6)
        retirement=choose_end(clear)
        if retirement is not None:
            q=q0*(1.-blend((TT-TT[retirement])/MERGE_TIME))
    pass_return=None
    if side:
        rival_front=np.maximum.reduce([h[0] for h in traffic[rival.id]])
        clear=(x-rival_front>=.5*(ego.body.length+rival.body.length)+4.0+v*.20) & (TT>=MERGE_TIME)
        pass_return=sustained_index(clear,4) if adaptive else choose_end(clear)
        if pass_return is not None:
            q=q*(1.-blend((TT-TT[pass_return])/MERGE_TIME))

    stats=evaluate_path(ego,rail,traffic,x,ref+q)
    if kind.endswith("-fit") or adaptive:
        clear=pair_room(ego,rail,x,ref+q,traffic[rival.id])
        stats["modeled_pair_room"]=bool(clear)
        stats["usable"]=bool(stats["usable"] and clear)
    result={"kind":kind,**stats,
        "return_sec":None if pass_return is None else round(float(TT[pass_return]),2),
        "retreat_sec":None if retirement is None else round(float(TT[retirement]),2),
    }
    result["_trajectory"]=(x,v,ref+q)
    if side and result["near_clear"]:
        fallbacks=[branch_retreat(ego,rival,rail,traffic,x,v,q,t0,adaptive) for t0 in ((.8,1.2,1.7,2.2) if adaptive else (1.2,1.7,2.2))]
        # A viable explicit branch outranks a failure even if it has less raw road space.
        # Stable tie-breaking deliberately prefers the earlier decision.
        result["fallback"]=max(fallbacks, key=lambda f:(f["complete_geometry"],
                                      min(f["road_margin"],f["traffic_margin"]),-f["from_sec"]))
        result["fallback_trials"]=[{"from_sec":f["from_sec"],"complete_geometry":f["complete_geometry"]}
                                   for f in fallbacks]
    return result

def assess(ego,rival,others,rails,legacy_offset,model="baseline",witness=False):
    rail=rails[ego.id%3]
    ids={c.id:c for c in [rival,*others] if c.id!=ego.id}
    traffic={}
    for id_,c in sorted(ids.items()):
        start=ego.s+wrapped_diff(c.s,ego.s,rail.length)
        if c.id==rival.id or abs(start-ego.s)<155.:
            if model in ("hybrid","guarded"):
                from gt3_shadow_forecast import hybrid_traffic
                traffic[id_]=hybrid_traffic(c,rails,start,braking_guard=model=="guarded")
            elif model in ("forecast","adaptive"):
                from gt3_shadow_forecast import HYPOTHESES, forecast
                traffic[id_]=tuple(forecast(c,rails[c.id%3],start,h) for h in HYPOTHESES)
            else:
                traffic[id_]=tuple(project(c,rails,start,early) for early in (False, True))
    sides=SIDE_NAMES+TIMED_SIDES if model in ("adaptive","hybrid","guarded") else SIDE_NAMES
    rows={name:candidate(name,ego,rival,rails,traffic,legacy_offset)
          for name in ("legacy","follow",*sides,"retreat")}
    available=[r["kind"] for r in rows.values() if r["kind"] in sides and r["usable"]]
    conditional=[r["kind"] for r in rows.values() if r["kind"] in sides
                 and r["near_clear"] and r.get("fallback",{}).get("complete_geometry",False)]
    if not witness:
        for r in rows.values():
            r.pop("_prefix",None)
            r.pop("_trajectory",None)
            if "fallback" in r:
                r["fallback"].pop("_prefix",None)
                r["fallback"].pop("_trajectory",None)
    return {
        "candidates":rows,
        "usable_sides":available,
        "conditional_sides_with_fallback":conditional,
        "escape_geometry_exists":rows["retreat"]["usable"] and rows["retreat"]["retreat_sec"] is not None,
        "status": "side_candidate_requires_replan" if available or conditional else
                  "wait_and_follow" if rows["follow"]["usable"] else "no_screened_candidate",
    }
