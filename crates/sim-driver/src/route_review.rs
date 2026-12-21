//! Compare alternative *steering geometry*, at the observation epoch, before a
//! voluntary merge. No truth positions, car numbers, grid types or weather labels.
//! A veto of one route is not a request to brake on the other route.
use crate::driver::DriverObservation;
use crate::interaction::{IN_PATH_MARGIN_M, SIDE_CLEARANCE_M};
use crate::lateral::{LaneMerge, LanePath, LateralPath};
use crate::perception::PerceivedSelf;
use crate::planner::offset_transition_length;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_line::PerformanceEnvelope;

const STEP_M:f64=5.0;
#[derive(Clone,Copy,Debug)]
pub(crate) struct Assessment {
    pub(crate) room:f64,
    pub(crate) grip:f64,
    pub(crate) clearance:f64,
    pub(crate) conflict_s:f64,
    pub(crate) first_peer:Option<u32>,
    pub(crate) progress:f64,
}
impl Assessment {
    fn empty()->Self{Self{room:f64::INFINITY,grip:f64::INFINITY,clearance:f64::INFINITY,conflict_s:f64::INFINITY,first_peer:None,progress:0.}}
    fn valid(self)->bool{self.room>=0. && self.grip>=0.}
}
#[derive(Clone,Copy,Debug)]
pub(crate) struct Choice {
    pub(crate) observation:u64,
    pub(crate) before:LanePath,
    pub(crate) after:LanePath,
    pub(crate) hold:Assessment,
    pub(crate) join:Assessment,
    pub(crate) trial_hold:bool,
    pub(crate) exit_distance:f64,
}
fn interval_gap(a:f64,lo:f64,hi:f64)->f64{(lo-a).max(a-hi)}
/// Give the other car the whole envelope between continuing its observed
/// road-frame drift and continuing its present lane, not a return to our
/// ideal line. For the whole interval reserve both coordinates, not a sampled
/// point distance; a cut-in between samples counts.
pub(crate) fn same_time_gap(ds0:f64,ds1:f64,front_size:f64,y0:f64,y1:f64,l0:f64,h0:f64,l1:f64,h1:f64,width:f64)->f64{
    let coarse=interval_gap(0.,ds0.min(ds1),ds0.max(ds1))-front_size;
    let across=(l0.min(l1)-y0.max(y1)).max(y0.min(y1)-h0.max(h1))-width;
    if coarse.max(across)>0. {return coarse.max(across);}
    // The cheap interval box overlaps. Find the minimum over the *same*
    // fractional time of the maximum axis margin (piecewise-linear convex).
    let lines=[(ds0-front_size,ds1-front_size),(-ds0-front_size,-ds1-front_size),
               (l0-y0-width,l1-y1-width),(y0-h0-width,y1-h1-width)];
    let at=|u:f64|lines.iter().map(|(a,b)|a+(b-a)*u).fold(f64::NEG_INFINITY,f64::max);
    let mut best=at(0.).min(at(1.));
    for i in 0..lines.len(){for b in &lines[i+1..]{
        let a=lines[i];let slope=(a.1-a.0)-(b.1-b.0);
        if slope!=0. {let u=(b.0-a.0)/slope;if u>0. && u<1.{best=best.min(at(u));}}
    }}best
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn compare(obs:&DriverObservation<'_>,own:&PerceivedSelf,view:&TrafficView,lane:LanePath,
    reaction:f64,env:&PerformanceEnvelope,brake:f64,room:(f64,f64),model:&crate::predictive::LeadModel)->Option<Choice>{
    if lane.merge.is_some() || !own.within_limits || !view.is_complete() || brake<=0. {return None}
    let observation=view.snapshot().sample_tick()?;
    let age=view.snapshot().age_ticks()? as f64*crate::SIM_DT;
    let s=obs.track.wrap_s(own.s);let v=own.speed;
    if !v.is_finite() || v<=0. {return None}
    let x=lane.x(obs.track,s); let span=offset_transition_length(lane.g(x).0.abs(),v,reaction,env);
    let mut merged=lane;merged.merge=Some(LaneMerge{x_m:x,l_m:span,target:0.});
    // Assess past the lane transition, not just the first actuator interval.
    // Both actors start at the same delayed epoch. The extension includes a
    // full braking distance at the outlet and travel in the observation delay.
    let exit=crate::attack::next_corner_exit(obs.track,obs.trajectory,obs.speed_profile,s)?;
    let end=exit.max(span+v*(reaction+age)+v*v/(2.*brake));
    let n=(end/STEP_M).ceil() as usize;if n==0 || end+x>crate::lateral::LANE_WINDOW_M{return None}
    let act_after=age+crate::SIM_DT;
    let act_d=act_after*v;
    let peers: Vec<_>=view.relative_cars(obs.track).map(|c|{
        let a=model.raw_decel_pace(c.id).map_or(0.,|(decel,_)|-decel);
        (c,a)
    }).collect();
    let candidates=[LateralPath::Lane(lane),LateralPath::Lane(merged)];
    let mut result=[Assessment::empty();2];
    for (p,out) in candidates.iter().zip(result.iter_mut()){
        let mut travel=0.;let mut t=0.;let mut speed=v;
        let error=own.t-(obs.trajectory.t_at(s)+p.dt(obs.track,s));
        let mut prev_y=own.t;let mut prev_l=obs.ego_half_length;let mut prev_w=obs.ego_half_width;
        let relative_room=(room.0-obs.trajectory.t_at(s),room.1-obs.trajectory.t_at(s));
        // Local geometry determines its own pace; a rule/pit cap is not baked
        // into a different line's curve speed. Compute braking *backward* then
        // acceleration forward, with the banked combined-grip envelope.
        let at_d=|d:f64|obs.track.wrap_s(s+d);
        let route=|d:f64|if d<=act_d {&candidates[0]} else {p};
        let mut local=Vec::with_capacity(n+1);
        for j in 0..=n{
            let d=end*j as f64/n as f64;let at=at_d(d);let k=route(d).kappa_path(obs.track,obs.trajectory,at);
            let bank=obs.track.frame_at(at).banking;
            let mut u=env.v_max;
            for _ in 0..4{let a=env.max_lat_accel(u,bank,1.,k.signum());u=(a/k.abs().max(1e-10)).sqrt().min(u);}
            local.push((k,bank,u));
        }
        for j in (0..n).rev(){
            let(k,b,u)=local[j+1];let decel=env.tyre_brake_decel(u,b,1.,u*u*k.abs()).min(brake).max(0.);
            local[j].2=local[j].2.min((u*u+2.*decel*end/n as f64).sqrt());
        }
        for j in 0..=n {
            let d=end*j as f64/n as f64;let p=route(d);let at=obs.track.wrap_s(s+d);
            let frame=obs.track.frame_at(at);let line=obs.trajectory.t_at(at);
            let yaw=obs.trajectory.heading_offset_at(at)+p.dt1(obs.track,at).atan();
            let (l,w)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
            let (k,_,limit)=local[j];
            let a=env.drive_accel(speed,frame.banking,1.,k).max(0.);
            let ap=(speed*speed+2.*a*(d-travel)).sqrt();
            let decel=env.tyre_brake_decel(speed,frame.banking,1.,speed*speed*k.abs()).min(brake).max(0.);
            let reachable_braking=(speed*speed-2.*decel*(d-travel)).max(0.).sqrt();
            let next=if j==0 {v} else {ap.min(limit).max(reachable_braking)};
            let grip=env.max_lat_accel(next,frame.banking,1.,k.signum());
            let step=if j==0 {0.} else {2.*(d-travel)/(next+speed).max(0.1)};
            let nt=t+step;
            let ey=line+p.dt(obs.track,at);
            let e=error*(1.-nt/(reaction+age).max(crate::SIM_DT)).max(0.);
            let y=ey+e;
            let (lo,hi)=obs.corridor.white_bounds(at);
            let pad=(w-obs.ego_half_width).max(0.);
            out.room=out.room.min(y-lo-pad).min(hi-y-pad);
            // A live duty is a guard *now*. Future duty depends on relative
            // motion at future times; a static world-space bound is not proof.
            if nt<=act_after+reaction{out.room=out.room.min(y-line-relative_room.0).min(relative_room.1-y+line);}
            out.grip=out.grip.min(grip-next*next*k.abs());
            for (c,a_peer) in &peers {
                let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                // Current pace and measured acceleration are separate hypotheses.
                // Extrapolate measured acceleration only over an immediate
                // response, then taper to a constant pace; never use peer plans.
                let movement=|tt:f64|{let t_acc=tt.min(act_after+reaction);let accel=(*a_peer).max(-c.s_dot.max(0.)/t_acc.max(crate::SIM_DT)); accel*(t_acc*tt-0.5*t_acc*t_acc)};
                let ds0=c.ds+c.s_dot*t-travel;let ds1=c.ds+c.s_dot*nt-d;
                // Values share the observation epoch. Body-forward velocity and
                // measured velocity disagree for a sliding rival: reserve both.
                let bounds=|tt:f64|{
                    let q=c.t+c.t_dot*tt;
                    let z=c.t+c.s_dot*c.yaw_rel.sin()*tt;
                    (c.t.min(q).min(z),c.t.max(q).max(z))
                };
                let (lo0,hi0)=bounds(t);let (lo1,hi1)=bounds(nt);
                let scan=|da:f64,db:f64|same_time_gap(ds0+da,ds1+db,cl+l.max(prev_l)+IN_PATH_MARGIN_M,prev_y,y,lo0,hi0,lo1,hi1,cw+w.max(prev_w)+SIDE_CLEARANCE_M+IN_PATH_MARGIN_M);
                let steady=scan(0.,0.);let accelerating=scan(movement(t),movement(nt));
                let clearance=steady.min(accelerating);
                let both=steady.max(accelerating);
                out.clearance=out.clearance.min(clearance);
                if both<=0. && out.first_peer.is_none(){out.first_peer=Some(c.id);out.conflict_s=travel;}
            }
            travel=d;t=nt;speed=next;prev_y=y;prev_l=l;prev_w=w;
        }
        out.progress=end/t.max(crate::SIM_DT);
    }
    let [hold,join]=result;
    // Comparing progress is only meaningful on two physically usable routes.
    // No additional throttle or brake authority is implicit in choosing one.
    let trial_hold=hold.valid() && hold.clearance>0. && join.first_peer.is_some() && hold.progress>=join.progress;
    Some(Choice{observation,before:lane,after:merged,hold,join,trial_hold,exit_distance:end})
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn a_parallel_body_does_not_return_to_our_lane(){assert!(same_time_gap(0.,0.,4.,-3.,-3.,2.,2.,2.,2.,2.3)>0.);}
 #[test] fn a_real_cut_in_between_samples_is_not_clear(){assert!(same_time_gap(1.,0.,4.,-3.,-3.,2.,2.,-4.,-4.,2.3)<0.);}
 #[test] fn a_stopped_car_must_not_be_skipped(){assert!(same_time_gap(9.,-9.,4.,0.,0.,0.,0.,0.,0.,2.3)<0.);}
 #[test] fn crossing_axes_at_different_times_do_not_collide(){assert!(same_time_gap(0.,20.,2.,0.,0.,10.,10.,0.,0.,2.)>0.);}
 #[test] fn shared_epoch_does_not_create_a_closing_gap(){let dv:f64=44.-44.;let f=|t:f64|same_time_gap(7.+dv*t,7.+dv*(t+0.2),4.,1.,1.,1.,1.,1.,1.,2.3);assert_eq!(f(0.0),f(0.4));}
}
