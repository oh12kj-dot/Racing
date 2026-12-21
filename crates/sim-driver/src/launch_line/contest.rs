//! Early grid alternatives. Back off from the single-guide default only when a
//! separately reachable line gives useful progress against visible traffic.
//! This experiments with *where to go*, not with a throttle or brake waiver.
use super::{DriverObservation,LanePath,LateralPath,PerceivedSelf,PerceivedCar,PerformanceEnvelope,TrafficView,
    projected_half_extents,offset_transition_length};
use crate::lateral::LANE_WINDOW_M;
use crate::interaction::SIDE_CLEARANCE_M;
#[derive(Clone,Copy)]
pub(crate) struct Attempt{pub peer:u32,pub side:f64,pub through:f64}
struct Eye<'a>{
    obs:&'a DriverObservation<'a>, env:&'a PerformanceEnvelope,
    s:f64,v:f64,tau:f64,age:f64,error:f64,el:f64,ew:f64, peers:Vec<PerceivedCar>,
}
impl Eye<'_>{
    fn y(&self,p:&LateralPath,d:f64)->f64{
        let s=self.obs.track.wrap_s(self.s+d); self.obs.trajectory.t_at(s)+p.dt(self.obs.track,s)
    }
    /// Same longitudinal and lateral forecasts in both arms. Where actual
    /// steering needs more tyre than available the candidate is refused;
    /// there is no teleport to a new line or prediction of a rival yielding.
    fn score(&self,p:&LateralPath, alt:bool, horizon:f64, peer:&PerceivedCar)->Option<(f64,f64)>{
        let tr=self.obs.track; let line=self.obs.trajectory;
        let n=(horizon/0.09).ceil() as usize;let dt=horizon/n as f64;
        let mut d=0.;let mut v=self.v;let mut lat_at_closest=0.;let mut nearest=f64::INFINITY;
        for i in 1..=n{
            let time=i as f64*dt;let mid=tr.wrap_s(self.s+d+v*dt*0.5);
            let k=p.kappa_path(tr,line,mid);let alat=k.abs()*v*v;
            let limit=self.env.max_lat_accel(v,0.,1.,k.signum());
            if alt && alat>limit {return None}
            let predicted=d+v*dt;
            let y=self.y(p,predicted);
            let yaw=line.heading_offset_at(mid)+p.dt1(tr,mid).atan();
            let (_,projw)=projected_half_extents(self.obs.ego_half_length,self.obs.ego_half_width,yaw);
            let (r,l)=self.obs.corridor.white_bounds(mid);
            let extra=(projw-self.obs.ego_half_width).max(0.)+self.error;
            if alt && (y<=r+extra || y>=l-extra){return None}
            let mut cap=self.obs.speed_profile.v_at(mid).min((limit/k.abs().max(1e-8)).sqrt());
            let b=self.env.tyre_brake_decel(v,0.,1.,alat).max(1.);
            // Start with all information available at the same observed
            // instant. Check a fixed, bounded track-coordinate drift and
            // the rival committing neither to a lane change nor a courtesy.
            for c in &self.peers{
                let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                let ds=c.ds+c.s_dot*time-predicted;
                if ds.abs()>self.el+cl+self.v*(self.tau+0.66){continue}
                let ct=c.t+(c.t_dot*time).clamp(-1.,1.);
                let lateral=(y-c.t.max(ct)).max(c.t.min(ct)-y);
                if c.id==peer.id && ds.abs()<nearest{nearest=ds.abs();lat_at_closest=lateral}
                let sw=self.ew.max(projw)+cw+SIDE_CLEARANCE_M+self.error;
                if lateral>sw {continue}
                // Include the swept safety margin for an oncoming rear
                // vehicle; a new plan must not ask another car to brake.
                if alt && ds<=self.el+cl+0.25 && ds>=-self.el-cl-(c.s_dot-v).max(0.)*(self.age+self.tau){return None}
                if ds>0. {
                    cap=cap.min(crate::interaction::safe_speed(c.s_dot,ds-self.el-cl,v,b,self.tau));
                }
            }
            let drive=self.env.drive_accel(v,0.,1.,k);
            let next=if time<=self.age{v}else{(v+drive*dt).min(cap).max(v-b*dt).max(0.)};
            d+=0.5*(v+next)*dt;v=next;
        }
        Some((d,lat_at_closest))
    }
    fn fits_return(&self,p:&LateralPath,d0:f64,end:f64) ->bool {
        let tr=self.obs.track;let line=self.obs.trajectory;
        (0..=(end/4.).ceil() as usize).all(|i|{let d=(4.*i as f64).min(end);
            let s=tr.wrap_s(self.s+d); let t=self.y(p,d);
            let (r,l)=self.obs.corridor.white_bounds(s);
            let yaw=line.heading_offset_at(s)+p.dt1(tr,s).atan();
            let (_,w)=projected_half_extents(self.obs.ego_half_length,self.obs.ego_half_width,yaw);
            let e=(w-self.obs.ego_half_width).max(0.)+self.error;
            if t<=r+e||t>=l-e{return false}
            // Must be able to continue even if no re-entry is granted. At
            // its exit use at least the current speed where the reference
            // calls for it, not assumed extra braking from another car.
            let k=p.kappa_path(tr,line,s);
            let v=self.v.min(self.obs.speed_profile.v_at(s));
            d<d0 || v*v*k.abs()<self.env.max_lat_accel(v,0.,1.,k.signum())
        })
    }
}
pub(crate) fn propose(obs:&DriverObservation<'_>,view:&TrafficView,own:&PerceivedSelf,lane:LanePath,
    env:&PerformanceEnvelope,reaction:f64)->Option<(LanePath,Attempt)>{
    let tr=obs.track;let s=tr.wrap_s(own.s);let v=own.speed;
    let x=lane.x(tr,s); let error=(own.t-lane.lane_t(x)).abs();
    let yaw=own.heading_error+obs.trajectory.heading_offset_at(s);
    let (el,ew)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
    let age=view.snapshot().age_ticks()? as f64*crate::SIM_DT;
    let tau=crate::interaction::reaction_lag(reaction);
    if !own.within_limits || lane.merge.is_some()||lane.extended||error>0.4*ew||x<=4.*el||v*(age+tau)<2.*el{return None}
    let horizon=2.5; let peers:Vec<_>=view.relative_cars(tr).filter(|c|c.ds.abs()<v*horizon+15.).collect();
    let mut best=None;
    let mut n=[0_u32;9];
    let eye=Eye{obs,env,s,v,tau,age,error,el,ew,peers};
    let old=LateralPath::Lane(lane);
    let mut margin=0.;
    for c in &eye.peers{
        let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
        let gain=v-c.s_dot;let gap=c.ds-el-cl;
        if gap<0.||gain<=0.5||gap>gain*horizon+v*tau||c.s_dot<=0.||c.yaw_rel.abs()>0.16{continue}
        n[0]+=1;let meet=(gap/gain).clamp(tau,horizon);
        let py=c.t+(c.t_dot*meet).clamp(-1.,1.);
        let pad=ew+cw+SIDE_CLEARANCE_M+error;
        // Only challenge if the *unmodified* path will actually converge
        // toward the observed lead, not a car racing on a different line.
        if (eye.y(&old,v*meet)-py).abs()>pad*1.5 {continue}
        n[1]+=1;let (base,_)=eye.score(&old,false,horizon,c)?;
        for side in [-1.,1.]{
            let to=c.t.max(py)*((side+1.)*0.5)+c.t.min(py)*((1.-side)*0.5)+side*(pad+0.45);
            // Never throw away lateral room by moving back inward onto a
            // minimum-clearance trajectory if already outside the rival.
            let aim=side*(side*own.t).max(side*to);
            let width=(aim-own.t).abs();
            let trans=offset_transition_length(width.max(ew),v,reaction,env);
            // Complete a continuously differentiable out + back before
            // leaving the sampled road geometry. No switch to another lane
            // occurs at current position or before the new command reaches it.
            let first=x+v*(age+crate::SIM_DT);
            let end=first+2.*trans+v*(horizon+tau);
            if end+3.*trans>=LANE_WINDOW_M||trans>v*horizon*1.25{continue}
            n[2]+=1;let mut alt=lane;alt.extend_column(first,trans,aim,end,tr,obs.corridor);
            let path=LateralPath::Lane(alt);
            if !eye.fits_return(&path,(first-x).max(0.),end-x+2.*trans){continue}
            n[3]+=1;let Some((advance,lat))=eye.score(&path,true,horizon,c) else {continue};
            n[4]+=1;let improvement=advance-base;
            let required=(gain*crate::SIM_DT+0.5*env.drive_accel(v,0.,1.,0.)*age*age).max(0.25);
            if improvement>required {n[5]+=1;} if lat>=pad {n[6]+=1;} if improvement>required.max(margin) && lat>=pad{n[7]+=1;
                margin=improvement;best=Some((alt,Attempt{peer:c.id,side,through:first+trans+v*horizon}));
            }
        }
    }
    if n[0]>0 {
       use std::{io::Write,sync::{Mutex,OnceLock},fs::File};
       static LOG:OnceLock<Option<Mutex<File>>>=OnceLock::new();
       if let Some(f)=LOG.get_or_init(||std::env::var("GT3_CONTEST_LOCAL_TSV").ok().and_then(|p|File::create(p).ok()).map(Mutex::new)) {
           let _=writeln!(f.lock().unwrap(), "{}	{}	{:.2}	{:.2}	{:?}",obs.sim_tick,obs.ego_id+1,s,v,n);
       }
    }
    best
}
pub(crate) fn racing(attempt:Attempt,obs:&DriverObservation<'_>,view:&TrafficView,own:&PerceivedSelf,lane:&LanePath)->bool{
    let s=obs.track.wrap_s(own.s);
    let Some(c)=view.car(attempt.peer,obs.track) else {return false};
    let x=lane.x(obs.track,s); if x>attempt.through || c.ds< -(c.half_length+obs.ego_half_length){return false}
    let closing=own.speed-c.s_dot;
    let likely=c.ds< (obs.ego_half_length+c.half_length)+0.5*own.speed+2.5*closing.max(0.);
    let side=(own.t-c.t)*attempt.side;
    likely && (closing>0. || c.ds.abs()<obs.ego_half_length+c.half_length) && side>=-0.25
}

