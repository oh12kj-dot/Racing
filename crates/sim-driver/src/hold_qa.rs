//! Experimental joint Lane hold; deliberately unavailable with QA flags off.
use crate::driver::DriverObservation;
use crate::lateral::{LanePath,LateralPath};
use crate::perception::PerceivedSelf;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_line::PerformanceEnvelope;

const STEP:f64=0.05;
const JERK:f64=7.0;
const PAINT_PAD:f64=0.18;

#[derive(Clone,Copy)]
struct State { s:f64, y:f64, length:f64, width:f64, edge:f64, kappa:f64, bank:f64 }
#[derive(Clone,Copy)]
pub(crate) struct HoldScreen {
    pub road:f64, pub traffic:f64, pub load:f64, pub first_road:f64, pub peer:Option<u32>,
}
impl HoldScreen {
    pub fn clear(self) -> bool { self.road>0.08 && self.traffic>0.08 && self.load<0.99 }
}

fn sample(o:&DriverObservation<'_>,e:&PerceivedSelf,p:&LateralPath,d:f64)->State {
    let track=o.track;
    let s=track.wrap_s(e.s+d);
    let f=track.frame_at(s);
    let y0=o.trajectory.t_at(e.s)+p.dt(track,e.s);
    let error=(e.t-y0)*(1.0-d/50.0).max(0.0);
    let y=o.trajectory.t_at(s)+p.dt(track,s)+error;
    let yaw=if d==0.0 {e.heading_error+o.trajectory.heading_offset_at(e.s)}
        else { o.trajectory.heading_offset_at(s)+p.dt1(track,s).atan() };
    let (length,width)=projected_half_extents(o.ego_half_length,o.ego_half_width,yaw);
    let mut edge=f64::INFINITY;
    for dx in [-length,0.0,length] {
        let edge_frame=track.frame_at(track.wrap_s(s+dx));
        edge=edge.min((edge_frame.width_left-y).min(edge_frame.width_right+y)-width-PAINT_PAD);
    }
    State {s,y,length,width,edge,kappa:p.kappa_path(track,o.trajectory,s),bank:f.banking}
}

pub(crate) fn edge_end(o:&DriverObservation<'_>,e:&PerceivedSelf,lane:&LanePath)->Option<f64> {
    let path=LateralPath::Lane(*lane);
    let look=(e.speed*3.4).clamp(45.0,220.0);
    let here=sample(o,e,&path,0.0);
    if here.edge<0.10 {return None}
    (1..=(look/4.0).ceil() as usize)
        .map(|i|i as f64*4.0)
        .find(|d| sample(o,e,&path,*d).edge < 0.0)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn screen(o:&DriverObservation<'_>,view:&TrafficView,e:&PerceivedSelf,
    envelope:&PerformanceEnvelope,path:&LanePath,horizon:f64,wait:f64,a0:f64,request:f64)->HoldScreen {
    let path=LateralPath::Lane(*path);
    let peers=view.relative_cars(o.track).map(|p| {
        let yaw=p.yaw_rel.abs()+0.045;
        let (l,w)=projected_half_extents(p.half_length,p.half_width,yaw);
        (p,l,w)
    }).collect::<Vec<_>>();
    let mut r=HoldScreen {road:f64::INFINITY,traffic:f64::INFINITY,load:0.0,
        first_road:f64::INFINITY,peer:None};
    let mut speed=e.speed;
    let mut d=0.0;
    for i in 0..=(horizon/STEP).ceil() as usize {
        let t=i as f64*STEP;
        let a=a0+(request-a0).clamp(-JERK*(t-wait).max(0.0),JERK*(t-wait).max(0.0));
        if i>0 {speed=(speed+a*STEP).max(0.0);d+=speed*STEP;}
        let st=sample(o,e,&path,d);
        r.road=r.road.min(st.edge);
        if st.edge<0.0 {r.first_road=r.first_road.min(t);}
        let ay=speed*speed*st.kappa.abs();
        let lat=envelope.max_lat_accel(speed,st.bank,1.0,st.kappa.signum());
        let drive=if a<0.0 {envelope.tyre_brake_decel(speed,st.bank,1.0,ay)}
            else {envelope.drive_accel(speed,st.bank,1.0,st.kappa.abs())};
        r.load=r.load.max((ay/lat.max(1.0)).powi(2)+(a/drive.max(1.0)).powi(2));
        if o.ego_id==19 && horizon<0.51 && (o.sim_tick==2126 ||
            (o.sim_tick%6==0 && (2090..=2150).contains(&o.sim_tick))) {
            eprintln!("SOLHPREFIX,{},{t:.2},{:.3},{speed:.3},{a:.3},{:.6},{ay:.3},{lat:.3},{drive:.3},{:.3}",
                o.sim_tick,st.s,st.kappa,st.edge);
        }
        for (p,length,width) in &peers {
            let ds=p.ds+(p.s_dot*t).max(0.0)-d;
            let dy=(p.t_dot*t*(1.0-0.22*t)).clamp(-8.0,8.0);
            let lon=(ds-2.60*t*t).max(-ds-1.60*t*t)-st.length-length-0.30;
            let lat=(p.t+dy.min(0.0)-st.y).max(st.y-p.t-dy.max(0.0))
                -0.50*t*t-st.width-width-0.25;
            let signed=lon.max(lat);
            if signed<r.traffic {r.traffic=signed;r.peer=Some(p.id);}
        }
    }
    r
}

/// Distance-domain physical curvature limit along the shaped lane, backed into the approach.
/// This is a ceiling, never permission to override the true forward/following/hazard limits.
pub(crate) fn pace_cap(o:&DriverObservation<'_>, e:&PerceivedSelf, env:&PerformanceEnvelope,
    p:&LanePath)->f64 {
    let lp=LateralPath::Lane(*p);
    let mut limit=f64::INFINITY;
    for i in 0..=13 {
        let ds=i as f64 * 6.0;
        let st=sample(o,e,&lp,ds);
        let k=st.kappa.abs();
        if k<0.0002 {continue}
        let vmax=(0.87*env.max_lat_accel(e.speed,st.bank,1.0,st.kappa.signum())/k).sqrt();
        let brake=0.68*env.tyre_brake_decel(e.speed,st.bank,1.0,e.speed*e.speed*k).max(1.0);
        // Reserve roughly one controller update/reaction before the future brake work.
        limit=limit.min((vmax*vmax+2.0*brake*(ds-e.speed*0.20).max(0.0)).sqrt());
    }
    limit
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn candidate(o:&DriverObservation<'_>,view:&TrafficView,e:&PerceivedSelf,
    envelope:&PerformanceEnvelope,old:LanePath,a0:f64,wait:f64,exact:bool)->Option<(LanePath,f64)> {
    let end=edge_end(o,e,&old)?;
    let first=e.speed*wait+0.5*a0*wait*wait;
    if e.speed<24.0 || end < first+52.0 {return None;}
    let bad=sample(o,e,&LateralPath::Lane(old),end);
    let direction=-bad.y.signum();
    if direction==0.0 {return None;}
    let initial=screen(o,view,e,envelope,&old,wait+0.12,wait,a0,a0);
    if !initial.clear() {
        if exact {eprintln!("SOLHOLD,prefixfail,{},{},{:.3},{:.3},{:.3},{:.3},{:?}",o.sim_tick,o.ego_id+1,e.s,initial.road,initial.traffic,initial.load,initial.peer.map(|x|x+1));}
        return None;
    }
    for bias in [1.8_f64,2.4] {
        let p=old.qa_safe_hold(o.track, first, e.s, 70.0, direction*bias, o.ego_half_width);
        let alt=LateralPath::Lane(p);
        // Cover the original bend/edge collapse at least into the narrower section;
        // the fixed geometry is kept beyond it while the merge remains blocked.
        let finish=end+45.0;
        let margin=(0..=(finish/3.0).ceil() as usize)
            .map(|i| sample(o,e,&alt,i as f64*3.0).edge).fold(f64::INFINITY,f64::min);
        let request=-2.5;
        let t=screen(o,view,e,envelope,&p,0.90,wait,a0,request);
        if exact || (margin>0.10 && t.clear()) {
            eprintln!("SOLHOLD,test,{},{},{:.3},{end:.3},{:.3},{bias:.2},{margin:.3},{:.3},{:.3},{:.3},{:.3},{:?}",o.sim_tick,o.ego_id+1,e.s,first,
                t.road,t.traffic,t.load,t.first_road,t.peer.map(|x|x+1));
        }
        if margin>0.10 && t.clear() {
            return Some((p,request));
        }
    }
    None
}
