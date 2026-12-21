//! Flags-off causal QA. It can raise only the active ROAD Abort's pace ceiling.
//! No traffic, returning, steering, hard safety, or tire path writes.
use crate::{lateral::{LateralPath,PathOwner},perception::PerceivedSelf,
    traffic_gate::projected_half_extents,traffic_view::TrafficView};
use crate::driver::DriverObservation;
use sim_line::PerformanceEnvelope;

const STEP:f64=1.0/60.0;
const HORIZON:f64=1.10;
const JERK:f64=7.0;

pub(crate) fn enabled()->bool { static Q:std::sync::OnceLock<bool>=std::sync::OnceLock::new(); *Q.get_or_init(||std::env::var_os("ROAD_QA_ACTIVE_HELD").is_some()) }

pub(crate) struct HeldQa {
    hist:[Option<(u64,f64)>;13],
    last_sample:Option<u64>,
    ended:bool,
    count:usize,
}
impl Default for HeldQa {
    fn default()->Self { Self {hist:[None;13],last_sample:None,ended:false,count:0} }
}
#[derive(Clone,Copy)]
struct Scan { paint:f64, road:f64, traffic:f64, actor:u32, lat:f64, stop:f64, stop_len:f64 }
impl Scan {
    fn valid(self)->bool {
        self.paint>0.15 && self.road>0.15 && self.traffic>0.30 &&
            self.lat<0.98 && self.stop>0.15 && self.stop_len.is_finite()
    }
}
struct Sample {s:f64,y:f64,hl:f64,hw:f64,paint:f64,road:f64,k:f64,bank:f64,grade:f64}
fn get(o:&DriverObservation<'_>,p:&PerceivedSelf,path:&LateralPath,dist:f64)->Sample{
    let tr=o.track;
    let s=tr.wrap_s(p.s+dist);let frame=tr.frame_at(s);
    let path_y=|s| o.trajectory.t_at(s)+path.dt(tr,s);
    let error=p.t-path_y(p.s);
    let y=path_y(s)+error*(1.-dist/40.).max(0.);
    let psi=if dist==0.0 {p.heading_error+o.trajectory.heading_offset_at(p.s)}
            else {(o.trajectory.heading_offset_at(s).tan()+path.dt1(tr,s)).atan()};
    let (hl,hw)=projected_half_extents(o.ego_half_length,o.ego_half_width,psi);
    let mut paint=f64::INFINITY;
    let mut road=f64::INFINITY;
    for dx in [-hl,0.,hl] {
        let at=tr.wrap_s(s+dx);let f=tr.frame_at(at);let(lo,hi)=o.corridor.limit_bounds(at);
        paint=paint.min((f.width_left-y).min(f.width_right+y)-hw-0.15);
        road=road.min((hi-y).min(y-lo)-hw-0.15);
    }
    Sample{s,y,hl,hw,paint,road,k:path.kappa_path(tr,o.trajectory,s),bank:frame.banking,grade:frame.tangent.y}
}
fn ability(st:&Sample,v:f64,env:&PerformanceEnvelope,g:f64)->(f64,f64,f64){
    let lateral=v*v*st.k.abs();
    let maximum=env.max_lat_accel(v,st.bank,g,st.k.signum()).max(1.);
    let drive=env.drive_accel(v,st.bank,g,st.k.abs())-9.81*st.grade;
    let brake=(env.tyre_brake_decel(v,st.bank,g,lateral)+9.81*st.grade).max(0.);
    (lateral/maximum,drive.max(-brake),brake)
}
#[allow(clippy::too_many_arguments)]
fn scan(o:&DriverObservation<'_>,view:&TrafficView,e:&PerceivedSelf,path:&LateralPath,
    env:&PerformanceEnvelope,grip:f64,a0:f64,response:f64)->Scan{
    let peers=view.relative_cars(o.track).collect::<Vec<_>>();
    let mut out=Scan{paint:f64::INFINITY,road:f64::INFINITY,traffic:f64::INFINITY,actor:0,
        lat:0.,stop:f64::INFINITY,stop_len:f64::INFINITY};
    // Allow physically attainable controller errors to vary above and below a modest
    // nominal hold. The adverse envelope covers these paths, not just one nominal drive.
    for wish in [-5.0,0.0,5.0] {
        let mut v=e.speed;let mut d=0.;let mut a=a0;
        for j in 0..=(HORIZON/STEP).ceil() as usize {
            let t=j as f64*STEP;
            let st=get(o,e,path,d);
            let (lat,drive,brake)=ability(&st,v,env,grip);
            out.paint=out.paint.min(st.paint);out.road=out.road.min(st.road);out.lat=out.lat.max(lat);
            for p in &peers {
                let ds=p.ds+p.s_dot*t-d;
                let drift=(p.t_dot*t*(1.-0.22*t)).clamp(-8.,8.);
                let (pl,pw)=projected_half_extents(p.half_length,p.half_width,p.yaw_rel.abs()+0.05);
                let lon=(ds-4.32*t*t).max(-ds-2.565*t*t)-st.hl-pl-0.33;
                let lat=(p.t+drift.min(0.)-st.y).max(st.y-p.t-drift.max(0.))
                    -0.8775*t*t-st.hw-pw-0.26;
                let sep=lon.max(lat);
                if sep<out.traffic {out.traffic=sep;out.actor=p.id+1;}
            }
            if t>response {a+=(wish-a).clamp(-JERK*STEP,JERK*STEP);}
            v=(v+a.clamp(-brake,drive)*STEP).max(0.);d+=v*STEP;
        }
    }
    // A reachable, speed-varying braking continuation on the SAME held path.
    // This checks full mapped road/tyre support, not every actor to the stopped
    // state: the dense first response sweep checks those and is recertified next tick.
    let mut v=e.speed;let mut dist=0.;let mut a=a0;
    for j in 0..=600 {
        let t=j as f64*STEP;
        let st=get(o,e,path,dist);
        let (lat,drive,brake)=ability(&st,v,env,grip);
        out.stop=out.stop.min(st.road);
        if lat>0.98 {out.stop=f64::NEG_INFINITY;break;}
        // Deliverable normal braking once a failed re-certificate has reached the pedals.
        // Steer remains the original path, and the real controller still owns its brake.
        if t>response+STEP {a+=(-brake.min(7.5)*0.71-a).clamp(-JERK*STEP,JERK*STEP);}
        v=(v+a.clamp(-brake,drive)*STEP).max(0.);
        dist+=v*STEP;
        if v<1.5 {out.stop_len=dist;break;}
    }
    out
}
impl HeldQa {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cap(&mut self,o:&DriverObservation<'_>,view:&TrafficView,own:&PerceivedSelf,
        env:&PerformanceEnvelope,grip:f64,tau:f64,path:Option<(PathOwner,LateralPath)>,
        eligible:bool,original:f64)->Option<f64>{
        static RUN:std::sync::OnceLock<Option<(u32,u64,u64)>>=std::sync::OnceLock::new();
        let selected=RUN.get_or_init(||{
            let s=std::env::var("ROAD_QA_ACTIVE_HELD").ok()?;
            let mut a=s.split(':');
            Some((a.next()?.parse().ok()?,a.next()?.parse().ok()?,a.next()?.parse().ok()?))
        });
        let (car,from,through)=(*selected)?;
        if o.ego_id+1!=car || self.ended {return None;}
        let i=(o.sim_tick%13) as usize;
        let prev=self.hist[((o.sim_tick+1)%13) as usize];
        self.hist[i]=Some((o.sim_tick,own.speed));
        if o.sim_tick<from {return None;}
        if o.sim_tick>through {
            self.ended=true;
            eprintln!("ROADACT,end,{},{car},duration,{}",o.sim_tick,self.count);
            return None;
        }
        let st=view.snapshot().sample_tick();
        let age=view.snapshot().age_ticks().unwrap_or(u64::MAX);
        let usable=eligible && view.is_complete() && (age<=24)
            && st.is_some() && self.last_sample!=st && original.is_finite() && own.within_limits;
        if !usable {
            self.ended=true;
            eprintln!("ROADACT,end,{},{car},authority_or_stale,{eligible},{age},{original:.5},{}",o.sim_tick,self.count);
            return None;
        }
        let Some((PathOwner::Engagement,path))=path else {
            self.ended=true;
            eprintln!("ROADACT,end,{},{car},owner,{}",o.sim_tick,self.count);
            return None;
        };
        if !path.is_complete(o.track,own.s) {
            self.ended=true;
            eprintln!("ROADACT,end,{},{car},moving,{}",o.sim_tick,self.count);
            return None;
        }
        let a0=prev.filter(|(t,_)|*t+12==o.sim_tick).map(|(_,x)|((own.speed-x)/(12.*STEP)).clamp(-11.,7.));
        let Some(a0)=a0 else {self.ended=true;return None;};
        let response=age as f64*STEP+tau;
        let report=scan(o,view,own,&path,env,grip,a0,response);
        if !report.valid() {
            self.ended=true;
            eprintln!("ROADACT,end,{},{car},physical,{:.4},{:.4},{:.4},{},{:.4},{:.4},{:.3},{}",o.sim_tick,
                report.paint,report.road,report.traffic,report.actor,report.lat,report.stop,report.stop_len,self.count);
            return None;
        }
        // A short bounded hold of current pace, not a command to use full throttle.
        let cap=(own.speed+0.22).max(original);
        if cap<=original {
            self.ended=true;
            eprintln!("ROADACT,end,{},{car},nonbinding,{}",o.sim_tick,self.count);
            return None;
        }
        if self.count==0 || self.count%6==0 {
            eprintln!("ROADACT,apply,{},{car},{:.5},{:.5},{original:.5},{cap:.5},{:.4},{:.4},{:.4},{},{:.4},{:.4},{:.3}",
                o.sim_tick,own.s,own.speed,report.paint,report.road,report.traffic,report.actor,
                report.lat,report.stop,report.stop_len);
        }
        self.count+=1;self.last_sample=st;
        Some(cap)
    }
}
