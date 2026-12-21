//! Speed for a registered route with a neighbouring car. A possible future
//! entry has a deadline, not a required following gap at the current time.
use crate::driver::DriverObservation;
use crate::interaction::{GAP_GAIN, IN_PATH_MARGIN_M};
use crate::lateral::{LanePath,LateralPath};
use crate::perception::{PerceivedCar,PerceivedSelf};
use crate::planner::offset_transition_length;
use crate::traffic_gate::projected_half_extents;
use crate::SIM_DT;
use sim_line::PerformanceEnvelope;
pub(crate) fn gap_due(raw:f64,peer:f64,rel:f64,age:f64,credit:f64)->f64{
    if credit<=0. || peer<=raw{return raw}
    // Reuse the original headway exactly. The forecast for an assumed
    // command u is gap_future=gap_now+(peer-u)*credit; solve the same gap
    // law at that instant. Debit the already-spent response distance, never
    // grant the same headway twice. A true conflict now retains the old cap.
    let deficit=raw-peer+GAP_GAIN*rel.min(0.)*age;
    (peer+deficit/(1.+GAP_GAIN*credit)).max(raw)
}
/// Pairwise timing is valid only on an open continuation. A third driver
/// currently occupying or measurably entering our braking corridor is a
/// multi-car decision, even if the instantaneous speed limit is non-binding.
/// This is not a brake demand or a steering veto: it retains stock arbitration
/// until a joint multi-car proof is available.
pub(crate) fn open_continuation(
    obs:&DriverObservation<'_>,o:&PerceivedSelf,route:LanePath,c:&PerceivedCar,
    observed_age:u64,reaction:f64,brake:f64,
)->bool{
    if !brake.is_finite() || brake<=0. {return false}
    // Measured states share the same epoch. Horizon ends at a controlled stop
    // after the elapsed observation + one command interval and reaction.
    let v=o.speed.max(0.);
    let tau=(observed_age+1) as f64*SIM_DT+reaction;
    let dx=v*tau+v*v/(2.*brake);
    let prior=LateralPath::Lane(route);
    let tr=obs.track;
    let yaw=o.heading_error+obs.trajectory.heading_offset_at(tr.wrap_s(o.s));
    let (el,ew)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
    let (pl,pw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
    if c.ds<=-(el+pl) || c.ds>dx+el+pl {return true}
    let station=tr.wrap_s(o.s+c.ds);
    let path_y=obs.trajectory.t_at(station)+prior.dt(tr,station);
    let path_yaw=obs.trajectory.heading_offset_at(station)+prior.dt1(tr,station).atan();
    let (_,actual_width)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,path_yaw);
    let at=tr.wrap_s(o.s);
    let lat_unc=(o.t-(obs.trajectory.t_at(at)+prior.dt(tr,at))).abs();
    let half=ew.max(actual_width)+pw+lat_unc+IN_PATH_MARGIN_M;
    let ahead=c.ds.max(0.);
    // Sweep the measured incoming yaw/motion to the nominal arrival station,
    // not the hypothesized solo line or an adversarial unobserved steering plan.
    let when=tau+ahead/v.max(1.);
    let hi=c.t.max(c.t+c.t_dot*when).max(c.t+c.s_dot*c.yaw_rel.sin()*when);
    let lo=c.t.min(c.t+c.t_dot*when).min(c.t+c.s_dot*c.yaw_rel.sin()*when);
    path_y+half<lo || path_y-half>hi
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn on_registered_route(obs:&DriverObservation<'_>,o:&PerceivedSelf,c:&PerceivedCar,
     old:LanePath,route:LanePath,env:&PerformanceEnvelope,peer_env:Option<&PerformanceEnvelope>,reaction:f64,age_ticks:u64,brake:f64,
     measured_decel:f64,raw:f64)->(f64,f64){
    let base=(raw,0.);
    let Some(peer_env)=peer_env else {return base};
    if raw<=0. || !o.within_limits || o.speed<=0. || c.s_dot<=1. || measured_decel>0.
       || !brake.is_finite() || brake<=0. || c.ds<=0. {return base}
    let tr=obs.track;let at=tr.wrap_s(o.s);let yawo=o.heading_error+obs.trajectory.heading_offset_at(at);
    let (el,ew)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yawo);
    let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
    let v=o.speed;let ego_yaw=yawo-o.sideslip;
    let own_vx=v*ego_yaw.cos();let own_vy=v*ego_yaw.sin();
    let age=(age_ticks+1) as f64*SIM_DT;
    let near=age+reaction;
    let widths=ew+cw+IN_PATH_MARGIN_M;
    let side=(c.t-o.t).signum();
    let remaining=(c.t-o.t).abs()-widths;
    let closing=(own_vy-c.t_dot)*side;
    if remaining<=0. || closing>0. && remaining<=closing*near
       || c.ds-el-cl+(c.s_dot-own_vx).min(0.)*age<=0. {return base}
    let registered=LateralPath::Lane(route);let prior=LateralPath::Lane(old);
    let y0=obs.trajectory.t_at(at)+prior.dt(tr,at);
    let e=(o.t-y0).abs();
    let peer_at=tr.wrap_s(at+c.ds);
    // A peer *may* decide to join the band. Reserve a C2 path to the
    // public line as well as its observed heading and continuing its lane.
    // It is not treated as present on that line. Its manoeuvre pace is a
    // hypothesis, not a claim to know its private intention.
    let target=obs.trajectory.t_at(peer_at);
    let span=offset_transition_length((c.t-target).abs(),c.s_dot,0.,peer_env);
    let dt=(5./v).min(near/2.).max(SIM_DT);
    let horizon=near+v/brake;
    let mut t=0.;let mut prev_gap=remaining;
    while t<horizon {
        let next=(t+dt).min(horizon);
        let s=tr.wrap_s(at+own_vx*next);
        let active=if next<=age {&prior}else{&registered};
        let path_y=obs.trajectory.t_at(s)+active.dt(tr,s);
        let ky=active.kappa_path(tr,obs.trajectory,s);
        let bank=tr.frame_at(s).banking;
        let(_,w)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,
                     obs.trajectory.heading_offset_at(s)+active.dt1(tr,s).atan());
        let(r,l)=obs.corridor.white_bounds(s);
        let extra=e+(w-obs.ego_half_width).max(0.);
        let peer_s=tr.wrap_s(peer_at+c.s_dot*next);
        let mut sep=f64::INFINITY;
        for py in [
          c.t,
          c.t+c.t_dot*next,
          c.t+c.s_dot*c.yaw_rel.sin()*next,
          {let u=(c.s_dot*next/span).clamp(0.,1.);let f=u*u*u*(10.+u*(6.*u-15.));
           c.t+(obs.trajectory.t_at(peer_s)-c.t)*f}
        ]{sep=sep.min(side*(py-path_y)-w-cw-e-IN_PATH_MARGIN_M);}
        if path_y-extra<r || path_y+extra>l || v*v*ky.abs()>env.max_lat_accel(v,bank,1.,ky.signum()) {return base}
        if sep<=0. {
            if prev_gap>0. {t+=(next-t)*prev_gap/(prev_gap-sep);}
            break
        }
        prev_gap=sep;t=next;
    }
    // Only the future remaining *after* the current observation can count.
    // A neighbour that can enter during reaction keeps the full original cap.
    let credit=(t-near).max(0.);
    (gap_due(raw,c.s_dot,c.s_dot-own_vx,age,credit),credit)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn no_credit_for_immediate_entry(){assert_eq!(gap_due(30.,45.,-2.,0.3,0.),30.);}
 #[test] fn a_later_entry_still_keeps_a_deficit(){let u=gap_due(30.,45.,-2.,0.3,1.);assert!(u>30.&&u<45.);}
 #[test] fn faster_closing_does_not_grant_a_better_cap(){assert!(gap_due(30.,45.,-6.,0.3,1.)<gap_due(30.,45.,-2.,0.3,1.));}
}
