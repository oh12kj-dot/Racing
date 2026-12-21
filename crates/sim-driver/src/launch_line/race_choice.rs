//! An open merge is permission, not a requirement: compare a near-side
//! race corridor and the solo merge using the same perceived neighbours.
//! No route can claim the other driver's private intent or remove a
//! longitudinal control, even after the opportunity is taken.
use super::{DriverObservation,LaneMerge,LanePath,LateralPath,OffsetPath,PerformanceEnvelope,
            PerceivedSelf,TrafficView,projected_half_extents,offset_transition_length,
            A_LONG_BOUND_MPS2,SIDE_CLEARANCE_M,TRACKING_RESERVE_M};
use crate::interaction::{D0_M, SIDE_LOOK_CLOSING_MPS};
use sim_math::DetMath;

pub(crate) fn compete(obs:&DriverObservation<'_>,view:&TrafficView,own:&PerceivedSelf,
    lane:&LanePath,env:&PerformanceEnvelope,reaction:f64)->Option<f64>{
    if !own.within_limits || lane.merge.is_some() || !view.is_complete() || own.speed<=1. {return None}
    let s=obs.track.wrap_s(own.s);
    let v=own.speed;
    let x=lane.x(obs.track,s);
    let g=lane.g(x).0;
    let span=offset_transition_length(g.abs(),v,reaction,env);
    let age=view.snapshot().age_ticks()? as f64*crate::SIM_DT;
    let observed=own.t;
    let error=(observed-lane.lane_t(x)).abs();
    let base=|st:f64|obs.trajectory.t_at(obs.track.wrap_s(st));
    let ego_heading=own.heading_error+obs.trajectory.heading_offset_at(s);
    let (el,ew)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,ego_heading);
    let plan=|target:f64| {
        let mut a=*lane; a.merge=Some(LaneMerge{x_m:x,l_m:span,target}); LateralPath::Lane(a)
    };
    let solo=plan(0.);
    // The decision horizon is a manoeuvre and a response, not the identity
    // of the circuit, the car's grid slot, or an artificial survival timer.
    let h=(span/v+reaction+age).min(2.5);
    let peek=(v*h).max(span);
    let accel=env.drive_accel(v,0.,1.,solo.kappa_path(obs.track,obs.trajectory,s)).max(0.);
    let mut best=None;
    let mut credit=0.;
    for lead in view.relative_cars(obs.track) {
        let (ll,lw)=projected_half_extents(lead.half_length,lead.half_width,lead.yaw_rel);
        let ahead=lead.ds-el-ll;
        let closing=v-lead.s_dot;
        if lead.ds<=0. || lead.s_dot<1. || closing<=SIDE_LOOK_CLOSING_MPS || ahead>v*h
          || ahead < -el || ahead > closing*h+0.5*accel*(h-reaction).max(0.).powi(2) {continue;}
        // Occupied side only: do not cross another car to manufacture space.
        let side=(observed-lead.t).signum();
        if side==0. || g*side<0. || (observed-lead.t).abs() < ew+lw+SIDE_CLEARANCE_M {continue;}
        let q=lead.t-base(s+lead.ds)+side*(ew+lw+SIDE_CLEARANCE_M+TRACKING_RESERVE_M+error);
        // Counter-steering across the whole width during the existing merge
        // is not a recovery. Compare only within one body width of our slot.
        if q*side<=0. || (q-g).abs()>2.*ew || q.abs()>g.abs()+2.*ew {continue;}
        let alt=plan(q);
        let back=offset_transition_length(q.abs(),v,reaction,env);
        let return_path=LateralPath::Offset(OffsetPath{start_s:obs.track.wrap_s(s+span),start_offset:q,target:0.,l_trans:back});
        let feasible=(0..=((span+back)/3.).ceil() as usize).all(|k|{
            let d=(k as f64*3.).min(span+back);
            let st=obs.track.wrap_s(s+d);
            let path=if d<=span{&alt}else{&return_path};
            let y=base(st)+path.dt(obs.track,st);
            let yaw=obs.trajectory.heading_offset_at(st)+path.dt1(obs.track,st).datan();
            let (_,width)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
            let (r,l)=obs.corridor.white_bounds(st);
            let reserve=error+(width-obs.ego_half_width).max(0.);
            let vmax=(v*v+2.*A_LONG_BOUND_MPS2*d).sqrt().min(obs.speed_profile.v_at(st));
            y>r+reserve && y<l-reserve && vmax*vmax*path.kappa_path(obs.track,obs.trajectory,st).abs()
                <=env.max_lat_accel(vmax,0.,1.,1.)
        });
        if !feasible{continue;}
        let mut advantage=0.;
        let mut free=true;
        for c in view.relative_cars(obs.track){
            let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
            // Cover coast and natural positive drive. Any alternative still
            // passes through the ordinary traffic/braking arbiter every tick.
            for acc in [0.,accel]{
                for k in 0..=16{
                    let tm=h*k as f64/16.;
                    let d=(v*tm+0.5*acc*(tm-reaction).max(0.).powi(2)).min(peek+span);
                    let st=obs.track.wrap_s(s+d);
                    let delta=c.ds+c.s_dot*tm-d;
                    if delta.abs()>el+cl+D0_M+(c.s_dot-v).abs()*age {continue}
                    let cy=c.t+c.t_dot*tm;
                    let width=ew+cw+error+SIDE_CLEARANCE_M + c.t_dot.abs()*age;
                    let y=base(st)+alt.dt(obs.track,st);
                    let y0=base(st)+solo.dt(obs.track,st);
                    if (cy-y).abs()<width {free=false;break}
                    if c.id==lead.id {
                        advantage=f64::max(advantage,width-(cy-y0).abs());
                    }
                }
                if !free{break}
            }
            if !free{break}
        }
        if free && advantage>credit {credit=advantage;best=Some(q);}
    }
    best
}
