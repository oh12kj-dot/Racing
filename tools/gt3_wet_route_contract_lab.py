"""Diagnostic examples of an ownership split with paired steering/progress.

No simulation hooks. Certificates rely on snapshots only, not future truth.
A successful previously authorized fallback is necessary, not sufficient to
switch an attack; this fixture also retains the ordinary live safety gate.
"""
from dataclasses import dataclass
import numpy as np

from gt3_wet_rolling_prefix import certify, ease

@dataclass(frozen=True)
class Reservation:
    """Single sampled contract for actuator (path and speed at the same ds)."""
    source: str
    x: np.ndarray
    centre: np.ndarray
    initial_speed: float
    brake: float
    terminal_station: float | None # Authorized geometry endpoint, not time expiry.

@dataclass(frozen=True)
class PairedCommand:
    source: str
    age: float
    station: float
    lateral_m: float
    speed_mps: float

def resolve_command(reservation, dt):
    # One read/version and one time mapping. A released or expired
    # reservation must not continue to emit commands.
    if dt < 0 or reservation.terminal_station is None:
        return None
    v=max(0.,reservation.initial_speed-reservation.brake*dt)
    station=reservation.x[0]+.5*(v+reservation.initial_speed)*dt
    if station > reservation.terminal_station or station > reservation.x[-1]:
        return None
    return PairedCommand(reservation.source,dt,station,float(np.interp(station,reservation.x,reservation.centre)),v)

@dataclass(frozen=True)
class Decision:
    transient_source: str
    reserved_source: str | None
    reason: str

def same_initial_kinematics(left,right):
    if not np.array_equal(left.x,right.x):return False
    def jet(p):
        d=np.gradient(p.centre,p.x,edge_order=2)
        return np.array([p.centre[0],d[0],np.gradient(d,p.x,edge_order=2)[0],p.initial_speed])
    # The analytic source would compare exact stored derivatives. Small
    # tolerances here account only for the metre-grid differentiation.
    return np.allclose(jet(left),jet(right),atol=.002,rtol=0.)

def choose(committed, proposed, *, action_margin, proposed_prefix, fallback_prefix,
           terminal_valid, physical_emergency):
    # Physical local steering obligation is applied on its own authority. It
    # must never rewrite the durable racecraft target. Retaining planned
    # source here is not permission to steer into an occupied footprint.
    if physical_emergency:
        return Decision('side_or_brake', committed.source, 'live safety owns actuators')
    if not action_margin:
        return Decision('stock', committed.source, 'ordinary exclusion remains')
    if (not proposed_prefix or not fallback_prefix or not terminal_valid
        or proposed.terminal_station is None or not same_initial_kinematics(committed,proposed)):
        return Decision('stock', committed.source, 'no full independent continuation')
    return Decision('stock', proposed.source, 'qualified joint reservation')

def direct_lawful_pass():
    """Positive replay fixture: stable separated path, then return behind no one.

    There is a single coherent speed schedule. Each origin has an age-correct
    observed car; straight hold remains a safe abort independently of the
    smooth return. No transfer based on knowledge of future peer motion.
    """
    v=20.; peer_v=8.; start_gap=15.; yside=6.5; age=.1; react=.2
    h=.4; first_return=65.; end=145.
    statuses=[]; closest=100.
    ds_track=np.arange(0.,171.)
    full_y=yside*(1.-ease((ds_track-first_return)/75.))
    for station in np.arange(0.,end+1.,4.):
        t=station/v
        x=np.arange(0.,18.)
        y=np.interp(station+x,ds_track,full_y)
        yaw=float(np.arctan2(np.gradient(y,x)[0],1.))
        r=np.full_like(x,-8.5); l=-r
        g=np.full_like(x,8.0); k=np.zeros_like(x)
        lagged_ds=start_gap+peer_v*(t-age)-station
        peer=[[7,lagged_ds,0.,peer_v,0.,2.3,1.,0.]]
        pass_result=certify(x,y,k,r,l,g,peer,v,yaw,2.3,1.,age,react,h,ordinary=True)
        # Separate fallback, equal local pose and tangent. When the return
        # starts, the authorized committed return remains the safe fallback.
        fallback=y if station>=first_return else np.full_like(x,yside)
        fallback_result=certify(x,fallback,k,r,l,g,peer,v,yaw,2.3,1.,age,react,h,ordinary=True)
        statuses.append((station,pass_result,fallback_result))
        closest=min(closest,pass_result[-1] if pass_result[0]=='prefix only' else -1.)
    return statuses,closest,end-(start_gap+peer_v*end/v),float(full_y[int(end)])

