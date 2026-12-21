//! Isolated, flags-off Formula start hypothesis. Not a shipping change.
//! The committed lane and its approach pace come from one frozen traffic view.
use crate::driver::DriverObservation;
use crate::lateral::{LanePath,LateralPath};
use crate::perception::{PerceivedCar,PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_line::PerformanceEnvelope;
use sim_track::Track;
include!("joint_qa_generated.rs");
const DT:f64=0.025;
const HORIZON:f64=1.3;
const JOIN_M:f64=58.0;
const JERK:f64=7.0;

#[derive(Clone,Copy)]
pub(crate) struct JointPace {
    pub entry_s:f64,
    pub initial_v:f64,
    pub acceleration:f64,
    pub expires:u64,
}
impl JointPace {
    pub fn cap(self,t:&Track,s:f64,tick:u64)->Option<f64> {
        if tick>self.expires{return None}
        let travelled=t.signed_delta_s(self.entry_s,s);
        if travelled<0.0{return None}
        Some((self.initial_v.powi(2)+2.0*self.acceleration*travelled).max(0.0).sqrt())
    }
}
#[derive(Clone,Copy)]
struct Footprint { peer:PerceivedCar, length:f64, width:f64 }
#[derive(Clone,Copy)]
struct Check { first:f64, threat:Option<u32>, traffic:f64, edge:f64, load:f64, prefix_clear:bool }
impl Check {
    fn score(self)->f64{self.traffic.min(self.edge).min(0.99-self.load)}
}
pub(crate) fn blend(x:f64)->f64{let u=x.clamp(0.0,1.0);u*u*u*(10.0+u*(-15.0+6.0*u))}
pub(crate) fn design(s:f64,left:bool)->Option<f64>{
    let u=(s-FIRST)/STEP;
    if !(0.0..=(DRAFT.len()-1) as f64).contains(&u){return None}
    let i=(u.floor() as usize).min(DRAFT.len()-2);let c=usize::from(left);let f=u-i as f64;
    Some(DRAFT[i][c]+f*(DRAFT[i+1][c]-DRAFT[i][c]))
}
fn check(o:&DriverObservation<'_>,e:&PerceivedSelf,env:&PerformanceEnvelope, lane:&LanePath, peers:&[Footprint],a:f64,wait:f64)->Check {
    let track=o.track;
    let lat_path=LateralPath::Lane(*lane);
    let planned=|d:f64| lane.lane_t(lane.x(track,track.wrap_s(e.s+d)));
    let error=e.t-planned(0.0);
    let mut d=0.0;let mut v=e.speed;let mut out=Check {first:f64::INFINITY,threat:None,traffic:f64::INFINITY,edge:f64::INFINITY,load:0.0,prefix_clear:true};
    for step in 0..=((HORIZON/DT) as u32) {
        let seconds=step as f64*DT;
        let ax=a.signum()*(a.abs().min((seconds-wait).max(0.0)*JERK));
        if step>0 {v=(v+ax*DT).max(0.0); d+=v*DT;}
        let s=track.wrap_s(e.s+d);let f=track.frame_at(s);
        let y=planned(d)+error*(1.0-d/66.0).max(0.0);
        let k=lat_path.kappa_path(track,o.trajectory,s);
        let slope=(planned(d+2.0)-planned(d-2.0))*0.25;
        let yaw=if step==0 {e.heading_error+o.trajectory.heading_offset_at(e.s)} else {slope.atan2((1.0-f.curvature*y).max(0.72))};
        let (length,width)=projected_half_extents(o.ego_half_length,o.ego_half_width,yaw);
        let mut edge=f64::INFINITY;
        for station in [-length,0.0,length] {
            let f=track.frame_at(track.wrap_s(s+station));
            edge=edge.min((f.width_left-y).min(f.width_right+y)-width-0.25);
        }
        let ay=v*v*k.abs();
        let lat_lim=env.max_lat_accel(v,f.banking,1.0,k.signum()).max(1.0);
        let long_lim=if ax<0.0 {env.tyre_brake_decel(v,f.banking,1.0,ay)} else {env.drive_accel(v,f.banking,1.0,k.abs())};
        let load=(ay/lat_lim).powi(2)+(ax/long_lim.max(1.0)).powi(2);
        let mut closest=f64::INFINITY; let mut id=None;
        for b in peers {
            let p=b.peer;
            let ds=p.ds+p.s_dot*seconds-d;
            let drift=(p.t_dot*seconds).clamp(-1.35,1.35);
            let spread=0.70*seconds*seconds;
            let lat=(p.t+drift.min(0.0)-spread-y).max(y-p.t-drift.max(0.0)-spread)-width-b.width-0.20;
            let long=(ds-3.50*seconds*seconds).max(-ds-1.35*seconds*seconds)-length-b.length-0.28;
            let sep=lat.max(long);
            if sep<closest{closest=sep;id=Some(p.id);}
        }
        if seconds<=wait+0.10 && (closest<0.0 || edge<0.0 || load>0.99) {out.prefix_clear=false;}
        out.traffic=out.traffic.min(closest);out.edge=out.edge.min(edge);out.load=out.load.max(load);
        if out.first.is_infinite() && closest<0.0 {out.first=seconds;out.threat=id;}
    }
    out
}
pub(crate) fn choose(o:&DriverObservation<'_>,v:&TrafficView,e:&PerceivedSelf,env:&PerformanceEnvelope,old:LanePath,tau:f64,safe:f64)->Option<(LanePath,JointPace)> {
    if !(175.0..278.0).contains(&e.s) || e.speed<30.0 || o.track.name()!="Aoyama Ring" || old.merge.is_some(){return None;}
    let peers=v.relative_cars(o.track).filter(|p|(-55.0..125.0).contains(&p.ds)).map(|peer| {
        let (length,width)=projected_half_extents(peer.half_length,peer.half_width,peer.yaw_rel);Footprint {peer,length,width}
    }).collect::<Vec<_>>();
    let initial=check(o,e,env,&old,&peers,0.0,tau);
    let trace=matches!(o.ego_id,2|6|18|19|23) && (188.0..276.0).contains(&e.s);
    if trace {
        eprintln!("SOLSTART,check,{},{},{:.5},{:.5},{tau:.3},{safe:.4},{},{:?},{:.4},{:.4},{:.4},{:.4}",o.sim_tick,o.ego_id+1,e.s,e.speed,initial.prefix_clear,initial.threat.map(|id|id+1),initial.first,initial.traffic,initial.edge,initial.load);
    }
    if !initial.prefix_clear || initial.threat.is_none() {return None;}
    let entry=e.s+e.speed*tau;
    let trial=old.joint_qapath(o.track,entry,JOIN_M);
    for a in [1.2,0.5,-1.5,-3.0] {
        let a:f64=a;
        if a>0.0 && e.speed+a*(HORIZON-tau).max(0.0)>safe {continue}
        let alt=check(o,e,env,&trial,&peers,a,tau);
        let control=check(o,e,env,&old,&peers,a,tau);
        if trace {eprintln!("SOLSTART,alt,{},{},{:.5},{a},{},{:.4},{:.4},{:.4},{:?},{:?}",o.sim_tick,o.ego_id+1,e.s,alt.prefix_clear,alt.traffic,alt.edge,alt.load,alt.threat.map(|id|id+1),control.threat.map(|id|id+1));}
        if alt.prefix_clear && alt.score()>0.10 && control.threat.is_some() {
            eprintln!("SOLJOINT,tick={},car={},s={:.4},v={:.4},entry={:.4},a={a},old_threat={:?},old_at={:.2},same_pace_threat={:?},alt_traffic={:.4},alt_edge={:.4},alt_load={:.4},reaction={tau:.3}",
                o.sim_tick,o.ego_id+1,e.s,e.speed,entry,initial.threat.map(|id|id+1),initial.first,control.threat.map(|id|id+1),alt.traffic,alt.edge,alt.load);
            return Some((trial,JointPace {entry_s:entry,initial_v:e.speed,acceleration:a,expires:o.sim_tick+(HORIZON*60.0) as u64}));
        }
    }
    None
}
