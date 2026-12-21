//! Shared, sampled motion choices for the optional transition from a grid corridor.
//! A candidate is a steering geometry AND a realizable speed profile. Publishing
//! its longitudinal advice without the assessed path is not permitted.
use crate::{DriverObservation,PerceivedSelf,PerceivedCar,TrafficView,SIM_DT};
use crate::lateral::{LanePath,LaneMerge,LateralPath,LANE_DS_M,LANE_WINDOW_M};
use crate::predictive::{LeadModel,T_KEEP_BRAKING_S,D_PRED_M};
use crate::traffic_gate::projected_half_extents;
use crate::interaction::{IN_PATH_MARGIN_M,GAP_GAIN};
use sim_line::PerformanceEnvelope;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Move{Keep,Join,Left,Right,Continue,Abort,Yield,HoldTangent,LeftAhead,RightAhead,LeftBehind,RightBehind,StepLeftAhead,StepRightAhead,StepLeftBehind,StepRightBehind}
#[derive(Clone,Copy,Debug)]
struct Knot{ t:f64,d:f64,v:f64 }
#[derive(Clone,Debug)]
pub(crate) struct Evidence{
 trace:Vec<Knot>,
 pub time:f64,pub width:f64,pub grip:f64,pub swept:f64,pub first_cap:f64,
 pub leader:Option<u32>,pub first_support:Option<u32>,pub distance:f64,pub view_s:f64,
 pub near_end:f64,pub later_unknown:bool,pub old_peer_gap:f64,pub old_peer_seen:bool,pub peak_load:f64,pub service_ratio:f64,pub exit_v:f64,pub slot_gap:f64,pub ordered:bool,pub rear_room:f64,pub rear_peer:Option<u32>,
}
impl Evidence {
 fn new()->Self {Self{trace:Vec::new(),time:0.,width:f64::INFINITY,grip:f64::INFINITY,swept:f64::INFINITY,
 first_cap:f64::INFINITY,leader:None,first_support:None,distance:0.,view_s:0.,near_end:0.,later_unknown:false,old_peer_gap:f64::INFINITY,old_peer_seen:false,peak_load:0.,service_ratio:1.,exit_v:0.,slot_gap:f64::INFINITY,ordered:false,rear_room:f64::INFINITY,rear_peer:None}}
 fn supported(&self)->bool{self.width>=0. && self.grip>=-1.0e-6 && self.swept>=0. && self.slot_gap>=0.}
}
pub(crate) struct Verdict{pub sponsor:Option<u32>,pub kind:Move,pub path:Box<LanePath>,pub rolls:[Evidence;4]}
pub(crate) struct Record{
 pub foe:u32,pub seen:usize,pub visible:Vec<u32>,pub observation:u64,pub simulation:u64,pub issuer:u32,pub base:Box<LanePath>,pub issuance_s:f64,
 pub old:Option<(f64,u32)>,pub kept:Move,pub oracle:Move,pub pick:usize,pub renew_at:u64,pub options:Vec<Verdict>,pub exit_s:f64,pub latency:f64,
}
impl Record{
 pub fn chosen(&self)->&Verdict{&self.options[self.pick]}
 pub fn lease(&self)->Option<Lease>{
    let choice=self.chosen();let (old,id)=self.old?;
    if self.kept!=Move::Yield || choice.kind!=Move::Continue || !self.safe_prior_obstacle(){return None}
    if !choice.rolls.iter().all(|r|r.trace.len()>2){return None}
    Some(Lease{path:choice.path.clone(),lead:id,from:self.simulation,until:self.renew_at,
      traces:std::array::from_fn(|i|choice.rolls[i].trace.clone()),at_s:self.issuance_s,
      last_bound:old})
 }
 pub fn safe_prior_obstacle(&self)->bool{self.old.is_none()||self.chosen().rolls.iter().all(|r|r.old_peer_seen&&r.old_peer_gap>=0.&&r.swept>=0.&&r.supported())}
 pub fn first_speed(&self)->Option<f64>{let h=self.chosen();let f=h.rolls.iter().map(|r|r.first_cap).fold(f64::INFINITY,f64::min); f.is_finite().then_some(f)}
}
fn step_authority(kind:Move)->bool{
    matches!(kind,Move::StepLeftAhead|Move::StepRightAhead|Move::StepLeftBehind|Move::StepRightBehind)
}
/// Compare the two feasible speed programmes at the last *jointly observed* station,
/// not just an optimistic final ETA beyond the observation window. Interpolate onto
/// the same station, never compare the last raw nodes from unequal simulated times.
fn trusted_gain(base:&Evidence, alternative:&Evidence)->bool{
    let Some(a)=base.trace.iter().rev().find(|n|n.t<=base.near_end) else{return false};
    let Some(b)=alternative.trace.iter().rev().find(|n|n.t<=alternative.near_end) else{return false};
    let station=a.d.min(b.d);
    let cross=|e:&Evidence|e.trace.windows(2).find(|p|p[0].d<=station&&station<=p[1].d&&p[1].d>p[0].d)
       .map(|p|{let f=(station-p[0].d)/(p[1].d-p[0].d);p[0].t+f*(p[1].t-p[0].t)});
    let(Some(bt),Some(at))=(cross(base),cross(alternative))else{return false};
    at+SIM_DT<bt
}
/// Project observed car widths on the ground-plane view. Full geometric
/// occlusion by a nearer observed chassis prevents that car motivating a new
/// trajectory. Does not claim knowledge of mirror lenses, crests or barriers.
fn visible_near(obs:&DriverObservation<'_>,own:&PerceivedSelf,peers:&[Seen])->Vec<u32>{
 let tr=obs.track;let f=tr.frame_at(own.s);let eye=f.position+f.lateral*own.t;
 let yaw=own.heading_error+obs.trajectory.heading_offset_at(own.s);
 let face=f.tangent*yaw.cos()+f.lateral*yaw.sin();
 let side=f.lateral*yaw.cos()-f.tangent*yaw.sin();
 let mut spans:Vec<(f64,u32,f64,f64)>=Vec::new();
 for &p in peers{
    let fr=tr.frame_at(tr.wrap_s(own.s+p.c.ds));
    let world=fr.position+fr.lateral*p.c.t-eye;
    let (x,y)=(world.dot(face),world.dot(side));
    // A forward-windshield check only. Side-by-side detections are retained
    // as vetoes everywhere, never invented as a discretionary opening.
    if x+p.half_l<=0.{continue}
    let mut lo=f64::INFINITY;let mut hi=f64::NEG_INFINITY;
    let fw=fr.tangent*p.c.yaw_rel.cos()+fr.lateral*p.c.yaw_rel.sin();
    let sw=fr.lateral*p.c.yaw_rel.cos()-fr.tangent*p.c.yaw_rel.sin();
    let mut front=f64::INFINITY;
    for sign_a in [-1.,1.]{for sign_b in [-1.,1.]{
      let at=world+fw*(sign_a*p.c.half_length)+sw*(sign_b*p.c.half_width);
      let (a,b)=(at.dot(face),at.dot(side));
      front=front.min(a);let ang=b.atan2(a.max(0.01));lo=lo.min(ang);hi=hi.max(ang);
    }}
    if x<0. && y.abs()<obs.ego_half_width {continue}
    spans.push((front.max(0.),p.c.id,lo,hi));
 }
 spans.sort_by(|a,b|a.0.total_cmp(&b.0).then_with(||a.1.cmp(&b.1)));
 let mut cover:Vec<(f64,f64)>=Vec::new();let mut ids=Vec::new();
 for(_,id,lo,hi)in spans{
   if cover.iter().any(|p|p.0<=lo && hi<=p.1){continue}
   ids.push(id);cover.push((lo,hi));cover.sort_by(|a,b|a.0.total_cmp(&b.0));
   let mut n=0;
   for i in 0..cover.len(){let cur=cover[i];if n>0 && cur.0<=cover[n-1].1{
      cover[n-1].1=cover[n-1].1.max(cur.1)
   }else{cover[n]=cur;n+=1;}}
   cover.truncate(n);
 }
 ids
}
/// The new speed programme belongs to exactly one already-published corridor
/// and a named superseded *inferred* crossing. All other hard constraints remain
/// independent. The fixed path can be inherited; permission to act is per frame.
pub(crate) struct Lease{
    pub path:Box<LanePath>,pub lead:u32,pub from:u64,pub until:u64,
    traces:[Vec<Knot>;4],at_s:f64,last_bound:f64,
}
pub(crate) struct Permission{pub path:Box<LanePath>,pub source:u32,pub speed:f64,pub tick:u64,pub ego:u32}
fn at_time(ns:&[Knot],t:f64)->Option<Knot>{
   if t<0.||t>ns.last()?.t{return None}
   let i=ns.partition_point(|n|n.t<t);
   if i==0{return ns.first().copied()}
   let(a,b)=(ns[i-1],ns[i]);let w=(t-a.t)/(b.t-a.t);
   Some(Knot{t,d:a.d+(b.d-a.d)*w,v:a.v+(b.v-a.v)*w})
}
impl Lease{
 /// Re-evaluate every observed car at one matched epoch along both previously
 /// accepted near-term trajectories. No F1/GT3/Road branch or nominated target
 /// can take priority over a new observed cut-in, stopped car or another lead.
 pub fn confirm(&self,obs:&DriverObservation<'_>,own:&PerceivedSelf,current:&PerceivedSelf,stab:u64,
                view:&TrafficView,reaction:f64,model:&LeadModel,env:&PerformanceEnvelope,b:f64,
                old:(f64,u32))->Option<Permission>{
    if old.1!=self.lead||obs.sim_tick<self.from||obs.sim_tick>=self.until||!view.is_complete(){return None}
    let prior_sample=view.snapshot().sample_tick()?;
    let age=(view.snapshot().age_ticks()?+1) as f64*SIM_DT;
    let span=(obs.sim_tick-self.from) as f64*SIM_DT;
    let tr=obs.track;let s0=tr.wrap_s(own.s);let dt=((stab+1) as f64*SIM_DT).min(age);
    let a=if age-dt>SIM_DT{
        ((current.speed-own.speed)/(age-dt)).clamp(-b,env.drive_accel(own.speed,0.,1.,0.).max(0.))
    }else{0.};
    let now_v=(current.speed+a*dt).max(0.);
    let s=tr.wrap_s(current.s+current.speed*dt+0.5*a*dt*dt);
    let origin=tr.signed_delta_s(s0,s);let path=LateralPath::Lane(*self.path);
    let y0=obs.trajectory.t_at(s)+path.dt(tr,s);
    let e=current.t-(obs.trajectory.t_at(current.s)+path.dt(tr,current.s));
    let peers:Vec<_>=view.relative_cars(tr).map(|c|{
      let (l,w)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
      Seen{c,d:model.decel(c.id),half_l:l,half_w:w,braking:0.}
    }).collect();
    let source=peers.iter().find(|p|p.c.id==self.lead)?;
    // Compare the assumed solo return only in cases where the *observed*
    // source is still physically beside the current path. Actual occupied
    // corridor, even a slow true lead, retains its original yield braking.
    let curr_yaw=obs.trajectory.heading_offset_at(s)+path.dt1(tr,s).atan();
    let(hl,hw)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,curr_yaw);
    let(_,sy,_)=prediction(*source,age,false,false);
    if (sy-(y0+e)).abs()<=hw+source.half_w+IN_PATH_MARGIN_M{return None}
    let mut permit=f64::INFINITY;
    let target_rel=span+reaction;
    for (k,ns) in self.traces.iter().enumerate(){
      let start=at_time(ns,span)?;let forecast=at_time(ns,target_rel)?;
      // Discard rather than silently translating a stale speed/path plan
      // beyond one car footprint. Small observer errors are reconciled by
      // anchoring the new sweep to this freshly observed current pose.
      let expected_s=tr.wrap_s(self.at_s+start.d);
      if tr.signed_delta_s(expected_s,s).abs()>hl{return None}
      let horizon=(target_rel+reaction).min(ns.last()?.t);
      if horizon<span+reaction{return None}
      let stop=at_time(ns,horizon)?;
      let mut prev=start;let mut yprev=y0+e;
      let mut verts:Vec<_>=ns.iter().copied().filter(|n|n.t>span&&n.t<horizon).collect();verts.push(stop);
      for q in verts {
        let t0=age+prev.t-span;let t1=age+q.t-span;
        let x0=origin+prev.d-start.d;let x1=origin+q.d-start.d;
        let sp=tr.wrap_s(s+q.d-start.d);let sp0=tr.wrap_s(s+prev.d-start.d);
        let y=obs.trajectory.t_at(sp)+path.dt(tr,sp)+e*(1.-(q.t-span)/reaction.max(SIM_DT)).max(0.);
        let yaw=obs.trajectory.heading_offset_at(sp)+path.dt1(tr,sp).atan();
        let(hl1,hw1)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
        let(hl0,hw0)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,
           obs.trajectory.heading_offset_at(sp0)+path.dt1(tr,sp0).atan());
        for p in &peers {
          let(px0,py0,_)=prediction(*p,t0,k&2!=0,k&1!=0);
          let(px1,py1,w)=prediction(*p,t1,k&2!=0,k&1!=0);
          let fore0=px0-x0;let fore=px1-x1;
          let wi=hw1.max(hw0)+p.half_w+IN_PATH_MARGIN_M;
          let le=hl1.max(hl0)+p.half_l+IN_PATH_MARGIN_M;
          if crate::route_review::same_time_gap(fore0,fore,le,yprev,y,py0,py0,py1,py1,wi)<=0.{return None}
          if fore>0. && (py1-y).abs()<wi{
             let g=fore-le;let dv=(now_v.max(q.v)-w).max(0.);
             let vg=(w+GAP_GAIN*(g-D_PRED_M-dv*reaction)).max(0.);permit=permit.min(vg);
          }
        }
        prev=q;yprev=y;
      }
      permit=permit.min(forecast.v);
    }
    let _=(prior_sample,self.last_bound);
    if !permit.is_finite()||permit<=old.0{return None}
    Some(Permission{path:self.path.clone(),source:self.lead,speed:permit,tick:obs.sim_tick,ego:obs.ego_id})
 }
}
#[derive(Clone,Copy)]
struct Seen{c:PerceivedCar,d:f64,half_l:f64,half_w:f64,braking:f64}
fn prediction(x:Seen,t:f64,trend:bool,yaw:bool)->(f64,f64,f64){
 let c=x.c;let decel=if trend{x.d.max(0.)}else{0.};
 let stop=if decel>0.{c.s_dot.max(0.)/decel}else{f64::INFINITY};
 let u=t.min(T_KEEP_BRAKING_S).min(stop);let w=(c.s_dot-decel*u).max(0.);
 let dx=c.s_dot*u-0.5*decel*u*u + w*(t-u);
 let vy=if yaw{c.s_dot*c.yaw_rel.sin()}else{c.t_dot};
 (c.ds+dx,c.t+vy*t.min(T_KEEP_BRAKING_S),w)
}
#[derive(Clone,Copy,Debug)]
struct Slot{ begin:f64, span:f64, ahead:bool, wall:f64, pace:Option<f64>, until:f64, id:u32 }
#[allow(clippy::too_many_arguments)]
fn exit_slot(peers:&[Seen],foe:Seen,age:f64,origin:f64,v:f64,drive:f64,brake:f64,
             react:f64,first:f64,last:f64,span:f64,side:f64,ahead:bool,
             dtref:impl Fn(f64)->f64,hl:f64,hw:f64)->Option<Slot>{
 let body=hl+foe.half_l+IN_PATH_MARGIN_M;
 let step=react.max(SIM_DT);
 // Slot stations are proposals, not traffic certificates; actual tyre, pace
 // and 4 crossed peer hypotheses are independently rolled on each path.
 let len=|t:f64|v*t+0.5*drive*t*t;
 let mut t=step;
 while t<react+v/brake{
    let(px0,py0,pv0)=prediction(foe,age+t,false,false);
    let fore=px0-origin; let rel=if ahead{fore+body}else{fore-body};
    let min_d=(v*t-0.5*brake*t*t).max(0.);
    if rel<min_d || rel>len(t){t+=step;continue}
    let pace=((2.*rel/t)-v).clamp(0.,v+drive*t);
    let own_a=(pace-v)/t;
    let travel=|u:f64| (v*u+0.5*own_a*u*u).max(0.);
    let here=travel(t);
    if here<first||here>last{t+=step;continue}
    let last_t=t+span/(v+own_a*t).max(1.);
    let safe=peers.iter().all(|&p|{
       (0..4).all(|m|{
         [t,(last_t+t)*0.5,last_t].iter().all(|&a|{
            let(q,y,ww)=prediction(p,age+a,m&2!=0,m&1!=0);
            let d=if a<=t{travel(a)}else{here+pace*(a-t)};
            let delta=q-origin-d;let room=hl+p.half_l+IN_PATH_MARGIN_M;
            let sep=(y-dtref(d)).abs();
            let closing=if delta>=0.{(pace-ww).max(0.)}else{(ww-pace).max(0.)};
            // A point exactly one body away is not a usable return when a
            // faster rear catches it during the execution/response window.
            sep>hw+p.half_w+IN_PATH_MARGIN_M||delta.abs()+1e-6>=room+react*closing
         })
       })
    });
    if safe {let(_,py1,_)=prediction(foe,age+t,true,true);
      let wall=if side>0.{py0.max(py1)+(hw+foe.half_w+IN_PATH_MARGIN_M)}else{py0.min(py1)-(hw+foe.half_w+IN_PATH_MARGIN_M)};
      let _=pv0;
      return Some(Slot{begin:here,span,ahead,wall,pace:(!ahead).then_some(pace),until:t,id:foe.c.id})
    }
    t+=step;
 }None
}
#[derive(Clone,Copy)]
struct Node{ dist:f64, y:f64, hw:f64, hl:f64, k:f64, bank:f64, road:f64, v_l:f64 }
fn envelope(obs:&DriverObservation<'_>,env:&PerformanceEnvelope,p:&LanePath,start:f64,end:f64,max_brake:f64)->Vec<Node>{
 let tr=obs.track; let route=LateralPath::Lane(*p);
 let n=(end/LANE_DS_M).ceil() as usize;
 let mut nodes=Vec::with_capacity(n+1);
 for j in 0..=n {let dist=end*j as f64/n as f64;let s=tr.wrap_s(start+dist);
  let frame=tr.frame_at(s);let k=route.kappa_path(tr,obs.trajectory,s);
  let yaw=obs.trajectory.heading_offset_at(s)+route.dt1(tr,s).atan();
  let(l,w)=projected_half_extents(obs.ego_half_length,obs.ego_half_width,yaw);
  let y=obs.trajectory.t_at(s)+route.dt(tr,s);let(lo,hi)=obs.corridor.white_bounds(s);
  let extra=(w-obs.ego_half_width).max(0.);
  let mut v=env.v_max;
  // Solve exactly enough for speed-dependent downforce; using the higher
  // entry speed's load throughout a braking segment would overstate grip.
  if k.abs()>1.0e-9 {
    let feasible=|v:f64|v*v*k.abs()<=env.max_lat_accel(v,frame.banking,1.,k.signum());
    if !feasible(v){let mut a=0.;let mut b=v;for _ in 0..20{let m=(a+b)*0.5;if feasible(m){a=m}else{b=m}}v=a;}
  }
  nodes.push(Node{dist,y,hw:w,hl:l,k,bank:frame.banking,road:(y-lo).min(hi-y)-extra,v_l:v})
 }
 // Same segment envelope in both integrations. Bracket at the more demanding
 // curvature endpoint, including lower downforce at the downstream speed.
 for j in (0..n).rev(){let a=nodes[j];let b=nodes[j+1];let ds=b.dist-a.dist;
   let u=b.v_l;
   let attainable=|v:f64|{
     let cap=seg_brake(env,a,b,v,u,max_brake);
     v*v<=u*u+2.*cap*ds
   };
   if a.v_l>u && !attainable(a.v_l){let mut l=u;let mut r=a.v_l;
     for _ in 0..16{let m=(l+r)*0.5;if attainable(m){l=m}else{r=m}}nodes[j].v_l=l
   }
 }
 nodes
}
fn seg_brake(env:&PerformanceEnvelope,a:Node,b:Node,v:f64,u:f64,max:f64)->f64{
    env.tyre_brake_decel(v,a.bank,1.,v*v*a.k.abs())
      .min(env.tyre_brake_decel(u,b.bank,1.,u*u*b.k.abs())).clamp(0.,max)
}
#[allow(clippy::too_many_arguments)]
fn roll(nodes:&[Node],v0:f64,origin:f64,age:f64,react:f64,ey:f64,y_actual:f64,
   pedals:(f64,f64,f64),brake:f64,env:&PerformanceEnvelope,all:&[Seen],trend:bool,yaw:bool,owner:Option<(f64,u32)>,stay_yielded:bool,service:f64,slot:Option<Slot>)->Evidence {
 let mut e=Evidence::new();e.service_ratio=service;let ego0=nodes[0];let mut v=v0;let mut t=age;let mut y0=y_actual;
 let mut last_x=0.;let now_h=age+react;let(mut th,mut br,rate)=pedals;
 // Near occupancy is re-observed; beyond a full response + stopping time we
 // can assess the known road and body but do not claim to know where a peer is.
 let trusted=age+react+v0/brake;
 e.near_end=(trusted-age).max(0.);e.view_s=origin;
 for (i,n) in nodes.iter().copied().enumerate(){
  let d=n.dist;let ds=d-last_x;
  // The stabilization error cannot disappear during the actuator response.
  let y=n.y+ey*(1.-(t-age).max(0.)/react.max(SIM_DT)).max(0.);
  e.width=e.width.min(n.road-(y-n.y).abs());
  let prior=if i>0{nodes[i-1]}else{n};
  let acc=env.drive_accel(v,n.bank,1.,n.k).max(0.);
  let t1=t+if i==0{0.}else{ds/v.max(1.)};
  let soft=|cap:f64|if cap<env.v_max{cap*service}else{cap};
  let mut u=soft(n.v_l);let mut who=None;
  // Look far enough down *this* branch's backward reachable curve to ramp
  // the brake pedal before its binding speed, not into the corner. The
  // future traffic of the other geometries must not limit this one.
  let ramp=v*((1.-br)/rate);
  if i>0 && ramp>0.{
      for later in &nodes[i+1..] {
        let ahead=later.dist-d;if ahead>ramp{break}
        // A future constraint at the very end of the ramp can allow some
        // progress during the part of the brake ramp already delivered.
        let inherited=(soft(later.v_l).powi(2)+2.*br*brake*ahead).sqrt();
        u=u.min(inherited);
      }
  }
  if let Some(slot)=slot{if t-age<slot.until{if let Some(lim)=slot.pace{
     if lim<u{u=lim;who=Some(slot.id)}
  }}}
  if stay_yielded && t<=now_h{
      if let Some((cap,id))=owner{if cap<u{u=cap;who=Some(id)}}
  }
  if t<=trusted {
   for &b in all{
    let(px,py,pv)=prediction(b,t1,trend,yaw);let fore=px-origin-d;
    let bodies=n.hl+b.half_l+IN_PATH_MARGIN_M;let wings=n.hw+b.half_w+IN_PATH_MARGIN_M;
    // Only a body on this route owns a following constraint. Parallel or
    // divergent cars retain the independent body sweep below, not a solo return.
    if fore<=0. || (py-y).abs()>wings {continue}
    let gap=fore-bodies;let close=(v-pv).max(0.);
    let vg=(pv+GAP_GAIN*(gap-D_PRED_M-close*react)).max(0.);
    if vg<u{u=vg;who=Some(b.c.id);}
   }
  } else {e.later_unknown=true;}
  let free=soft(n.v_l).min((v*v+2.*acc*ds).sqrt());
  // A distant target above attainable acceleration isn't a physically active
  // limiter merely because it's below the nominal unconstrained top speed.
  if u>=free {who=None;}
  if t<=now_h && who.is_some() && u<e.first_cap {e.first_cap=u;e.first_support=who;}
  if who.is_some() && e.leader.is_none(){e.leader=who;}
  let aim=free.min(u);
  let (v1,step_s)=if i==0{(v,0.)}else{
     let b=seg_brake(env,prior,n,v,aim.min(v),brake);
     let desired=(aim*aim-v*v)/(2.*ds);
     let need_t=if desired>0. && acc>0.{(desired/acc).clamp(0.,1.)}else{0.};
     let need_b=if desired<0. && b>0.{(-desired/b).clamp(0.,1.)}else{0.};
     let Some((dt,q,th1,br1))=segment(ds,v,(th,br,rate),need_t,need_b,acc,b) else{
         e.grip=f64::NEG_INFINITY;e.time=f64::INFINITY;return e;
     };th=th1;br=br1;(q,dt)
  };
  let grip=env.max_lat_accel(v1,n.bank,1.,n.k.signum());
  let need=v1*v1*n.k.abs();e.peak_load=e.peak_load.max(need/grip.max(1e-8));
  e.grip=e.grip.min(grip-need);
  let nt=t+step_s;
  if t<=trusted {
   for &b in all{
    let(px0,py0,vb0)=prediction(b,t,trend,yaw);let(px1,py1,vb1)=prediction(b,nt,trend,yaw);
    let q0=px0-origin-last_x;let q1=px1-origin-d;
    let body=n.hl.max(if i>0{nodes[i-1].hl}else{ego0.hl})+b.half_l;
    let hw=n.hw.max(if i>0{nodes[i-1].hw}else{ego0.hw})+b.half_w;
    let g=crate::route_review::same_time_gap(q0,q1,body,y0,y,py0,py0,py1,py1,hw);
    e.swept=e.swept.min(g);
    // A candidate cutting across a following car must give it time to lift
    // or brake without an unachievable speed change, even if the two sampled
    // bodies never touch. Evaluate the most constrained admitted observer.
    if y0.min(y)-hw<=py0.max(py1) && y0.max(y)+hw>=py0.min(py1){
       for (rel,ego_v,rear_v) in [(q0,v,vb0),(q1,v1,vb1)]{
        if rel>=0.{continue}
        let closing=(rear_v-ego_v).max(0.);
        // Reaction delay unknown to ego; take the documented domain bound,
        // not the named driver's actual ability. At zero closure, no fabricated
        // penalty for simply being a close but speed-matched side-by-side car.
        let react_bound=0.60;
        let room=if b.braking>0.{-rel-body-closing*react_bound-closing*closing/(2.*b.braking)}else if closing>0.{f64::NEG_INFINITY}else{-rel-body};
        if room<e.rear_room{e.rear_room=room;e.rear_peer=Some(b.c.id);}
       }
    }
    if owner.is_some_and(|(_,id)|id==b.c.id) {
      e.old_peer_seen=true;e.old_peer_gap=e.old_peer_gap.min(g);
    }
   }
  }
  if let Some(slot)=slot{if d>=slot.begin&&d<=slot.begin+slot.span{
     // Slot ordering must hold at the model's actual arrival, not just at
     // its proposing clock. Absence of horizon coverage is not clearance.
     if let Some(p)=all.iter().find(|p|p.c.id==slot.id){
       let(px,_,pv)=prediction(*p,nt,trend,yaw);
       let rel=px-origin-d;let fore=if slot.ahead{-rel}else{rel};
       let closing=if slot.ahead{(pv-v1).max(0.)}else{(v1-pv).max(0.)};
       let gap=fore-(n.hl+p.half_l+IN_PATH_MARGIN_M)-closing*react;
       e.slot_gap=e.slot_gap.min(gap);e.ordered|=nt<=trusted;
     }
  }}
  if t<=trusted{e.trace.push(Knot{t:nt-age,d,v:v1});}
  t=nt;last_x=d;v=v1;y0=y;
 }
 e.distance=last_x;e.time=t-age;e.exit_v=v;e
}
/// End pedal, its time integral (velocity), and the weighted integral
/// (distance) for the *same* piecewise-linear physical input.
fn integrals(from:f64,goal:f64,rate:f64,t:f64)->(f64,f64,f64){
    let slope=(goal-from).signum()*rate;
    let h=t.min((goal-from).abs()/rate);
    let end=if h<t{goal}else{from+slope*h};
    let area=from*h+0.5*slope*h*h+end*(t-h);
    let weighted=from*(t*h-0.5*h*h)+slope*(0.5*t*h*h-h*h*h/3.)+0.5*end*(t-h)*(t-h);
    (end,area,weighted)
}
/// Solve distance by elapsed time, rather than using an unattained target as
/// the clock for the brake pedal. Lack of forward reach is not a clear route.
fn segment(ds:f64,v:f64,p:(f64,f64,f64),t_cmd:f64,b_cmd:f64,drive:f64,brake:f64)->Option<(f64,f64,f64,f64)>{
    let motion=|t:f64|{
        let(th,u,xx)=integrals(p.0,t_cmd,p.2,t);
        let(br,b,yy)=integrals(p.1,b_cmd,p.2,t);
        (v*t+drive*xx-brake*yy,v+drive*u-brake*b,th,br)
    };
    if ds<=0.{return Some((0.,v,p.0,p.1))}
    let mut lo=0.;let mut hi=ds/v.max(1.)*1.5;
    for _ in 0..10{
        let(x,w,_,_)=motion(hi);
        if w<0.{
            let(mut a,mut b)=(lo,hi);for _ in 0..24{
                let m=0.5*(a+b);if motion(m).1>0.{a=m}else{b=m}
            }
            hi=a;if motion(hi).0<ds{return None} break
        }
        if x>=ds{break}
        lo=hi;hi*=2.;
    }
    if motion(hi).0<ds{return None}
    let mut t=(ds/v.max(1.)).clamp(lo,hi);
    for _ in 0..8{
      let(x,w,th,br)=motion(t);let err=x-ds;
      if err.abs()<1e-8{return Some((t,w,th,br))}
      if err>0.{hi=t}else{lo=t}
      let next=t-err/w.max(0.1);t=if next>lo&&next<hi{next}else{0.5*(lo+hi)};
    }
    let(x,w,th,br)=motion(t);(w>0.&&(x-ds).abs()<1e-4).then_some((t,w,th,br))
}
fn slew_average(from:f64,goal:f64,rate:f64,dt:f64)->(f64,f64){
 let delta=goal-from;let to=from+delta.signum()*delta.abs().min(rate*dt);
 let accel_t=(delta.abs()/rate).min(dt);(to,if dt>0.{(0.5*(from+to)*accel_t+to*(dt-accel_t))/dt}else{from})
}
fn old_k(tr:&sim_track::Track,trajectory:&sim_line::Trajectory,prior:&LanePath,s:f64)->f64{
 LateralPath::Lane(*prior).kappa_path(tr,trajectory,s)
}
pub(crate) fn trace17(id:u32,tick:u64)->bool{
 static W:std::sync::OnceLock<Option<(u32,u64,u64)>>=std::sync::OnceLock::new();
 let w=W.get_or_init(||{let f=std::env::var("RACING_TRACE17").ok()?;let p=f.split(':').map(str::parse::<u64>).collect::<Result<Vec<_>,_>>().ok()?;
 (p.len()==3).then(||(p[0]as u32,p[1],p[2]))});w.is_some_and(|(c,lo,hi)|c==id+1&&(lo..=hi).contains(&tick))
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn solve(obs:&DriverObservation<'_>,own:&PerceivedSelf,view:&TrafficView,prior:&LanePath,
    join:bool, published:bool, reaction:f64,env:&PerformanceEnvelope,brake:f64,model:&LeadModel,
    current:&PerceivedSelf, stab_delay:u64, specs:&[PerformanceEnvelope], room:(f64,f64),pedals:(f64,f64,f64),owner:Option<(f64,u32)>)->Option<Record>{
 let live=prior.merge.is_some() || published;
 if !view.is_complete() || !own.within_limits || prior.is_revised() || !(brake>0. && own.speed>0.) {return None}
 let stamp=view.snapshot().sample_tick()?;let age=(view.snapshot().age_ticks()?+1) as f64*SIM_DT;
 let tr=obs.track;let s0=tr.wrap_s(own.s);let v=own.speed;
 let h=(stab_delay+1) as f64*SIM_DT;
 let since=(age-h).max(0.);
 let k0=old_k(tr,obs.trajectory,prior,s0);
 let avail_forward=env.drive_accel(v,tr.frame_at(s0).banking,1.,k0).max(0.);
 // Own proprioceptive measurements until their actual timestamp. Never use a
 // proposed or just-issued command to alter the historical pre-decision trajectory.
 let accel=if since>SIM_DT{((current.speed-v)/since).clamp(-brake,avail_forward)}else{0.};
 let origin=if since>0.{tr.signed_delta_s(s0,current.s)+current.speed*h+0.5*accel*h*h}else{v*age};
 if origin<0.{return None}
 let v0=if since>0.{(current.speed+accel*h).max(0.)}else{v};
 let s=tr.wrap_s(s0+origin);let at_x=prior.x(tr,s);
 let gate=crate::planner::offset_transition_length(prior.g(at_x).0.abs(),v0,reaction,env);
 // Targets at either side are vehicle widths around a real opponent already in range;
 // unlike ground-truth or synthetic scattering, no opponent means no invitation to move.
 let mut peers=Vec::new();
 for c in view.relative_cars(tr) {let(l,w)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
   let cp=tr.wrap_s(own.s+c.ds);let cf=tr.frame_at(cp);
   // Public vehicle limits, not a read of that driver's hidden brake or intent.
   let br=specs.get(c.id as usize).map_or(0.,|p|p.tyre_brake_decel(c.s_dot,cf.banking,1.,c.s_dot*c.s_dot*cf.curvature.abs()).max(0.));
   peers.push(Seen{c,d:model.decel(c.id),half_l:l,half_w:w,braking:br});}
 // Figures are from the delayed observation only; unseen competitors never
 // motivate a fresh move. Existing conservative hard bounds remain untouched.
 let front_visible=visible_near(obs,own,&peers);
 let plausible=|c:&&Seen|front_visible.contains(&c.c.id);
 let foe=peers.iter().filter(plausible).filter(|c|c.c.ds>=-(obs.ego_half_length+c.half_l)
     && c.c.ds<origin+v0*reaction+v0*v0/(2.*brake) && (c.c.t-own.t).abs()<tr.frame_at(s).width_left+tr.frame_at(s).width_right)
     .min_by(|a,b|a.c.ds.abs().total_cmp(&b.c.ds.abs()))?;
 let old=LateralPath::Lane(*prior);
 let yo=obs.trajectory.t_at(s0)+old.dt(tr,s0);
 let actual_y=own.t+(obs.trajectory.t_at(s)+old.dt(tr,s)-yo); // common, not candidate-dependent pre-act path
 let e0=own.t-yo;
 let q=obs.trajectory.t_at(s)+old.dt(tr,s);
 let footprint=obs.ego_half_width+foe.half_w+IN_PATH_MARGIN_M;
 let side_l=foe.c.t+footprint;let side_r=foe.c.t-footprint;
 let left_len=crate::planner::offset_transition_length((side_l-q).abs(),v0,reaction,env);
 let right_len=crate::planner::offset_transition_length((side_r-q).abs(),v0,reaction,env);
 let exit=crate::attack::next_corner_exit(tr,obs.trajectory,obs.speed_profile,s)?;
 let next_ticks=(reaction/SIM_DT).ceil().max(1.) as u64;
 let next_d=(v0*next_ticks as f64*SIM_DT).max(LANE_DS_M);
 // A real Keep decision does not automatically register a merge one reaction
 // later: the stock driver first retests actual side traffic. Predict only its
 // observable constraint; keep the *earliest* physically plausible re-test,
 // not an indefinite never-return straw man. A one-response hold remains our
 // fallback whenever the documented side gate is not the limiting source.
 let (next_d,gate_sponsor)=if !live && !join {
    use crate::driver::start_merge_clear;
    let span=|at:f64,y:f64,v:f64| {
        let x=prior.x(tr,at);let l=crate::planner::offset_transition_length(prior.g(x).0.abs(),v,reaction,env);
        let(mut a,mut b)=(y,y);
        for k in 0..=(l/LANE_DS_M).ceil()as u32 {
            let ny=obs.trajectory.t_at(tr.wrap_s(at+(k as f64*LANE_DS_M).min(l)));a=a.min(ny);b=b.max(ny);
        }(a,b)
    };
    let overlaps=|z:&PerceivedCar,v:f64,a:(f64,f64)|!start_merge_clear(v,obs.ego_half_length,obs.ego_half_width,a,std::iter::once(*z));
    let sp=span(s0,own.t,own.speed);
    let marker=peers.iter().find(|z|overlaps(&z.c,own.speed,sp)).map(|z|z.c.id);
    if marker.is_none(){(next_d,None)}else{
       let horizon=reaction+v0/brake;
       let mut optimistic=f64::INFINITY;
       // Two observed self-continuations + all 4 observable rival continuations.
       for eff in [accel.clamp(-brake,avail_forward),avail_forward] {
         let rounds=(horizon/reaction.max(SIM_DT)).floor()as u32;
         for k in 1..=rounds {
           let delay=(k as u64*next_ticks)as f64*SIM_DT;
           let t=delay+age;if delay>horizon {break}
           let dist=(v0*delay+0.5*eff*delay*delay).max(next_d);
           let at=tr.wrap_s(s+dist);
           let ep_v=(v0+eff*delay).max(0.);
           let y=obs.trajectory.t_at(at)+old.dt(tr,at)+e0;
           let hspan=span(at,y,ep_v);
           let any_clear=(0..4).any(|kind|{
              let rr=peers.iter().map(|&z|{let(px,py,w)=prediction(z,t,kind&2!=0,kind&1!=0);
                  let mut c=z.c;c.ds=px-origin-dist;c.t=py;c.s_dot=w;c});
              start_merge_clear(ep_v,obs.ego_half_length,obs.ego_half_width,hspan,rr)
           });
           if any_clear||k==rounds{optimistic=optimistic.min(dist);break}
         }
       }
       if optimistic.is_finite(){(optimistic,marker)}else{(next_d,marker)}
    }
 }else{(next_d,None)};
 if trace17(obs.ego_id,obs.sim_tick){eprintln!("BASE18\t{}\t{}\t{:?}\t{:.6}\t{:.6}\t{:.6}",obs.sim_tick,obs.ego_id+1,gate_sponsor.map(|z|z+1),next_d,v0*next_ticks as f64*SIM_DT,gate);}

 let maxspan=gate.max(left_len).max(right_len);
 // If the first corner feeds immediately into another braking zone, include
 // the next exit and attainable exit speed, not just reaching the first split.
 let next=crate::attack::next_corner_exit(tr,obs.trajectory,obs.speed_profile,tr.wrap_s(s+exit+LANE_DS_M));
 let continuation=next.map(|x|x+LANE_DS_M).unwrap_or(maxspan).min(v0*reaction+v0*v0/(2.*brake)+2.*maxspan);
 let end=exit.max(gate+next_d+v0*reaction).max(2.*maxspan+2.*LANE_DS_M)+continuation.max(maxspan);
 let side_slot=|side:f64,ahead:bool|{
    // All materially reachable within own response + brake horizon; not
    // always the nearest current centre. Each target has to clear all others.
    peers.iter().filter(plausible).filter(|p|p.c.ds>-(p.half_l+obs.ego_half_length) && p.c.ds<origin+v0*reaction+v0*v0/(2.*brake))
      .filter_map(|p|exit_slot(&peers,*p,age,origin,v0,avail_forward,brake,reaction,
         if side>0.{left_len}else{right_len},end-maxspan,maxspan,side,ahead,
         |dist|obs.trajectory.t_at(tr.wrap_s(s+dist)),obs.ego_half_length,obs.ego_half_width))
     .min_by(|a,b|a.begin.total_cmp(&b.begin))
 };
 let tail=end+at_x+3.*LANE_DS_M>LANE_WINDOW_M;
 if tail{
    if trace17(obs.ego_id,obs.sim_tick){eprintln!("WINDOW17\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",obs.sim_tick,obs.ego_id+1,at_x,end,exit,continuation);}
    // Only use a route beyond its stored spline if the full transition to
    // the known trajectory finishes *before* the last reliable spline knot.
    // For u>=1, blend_zero returns a mathematically constant offset, no mesh
    // extension and no guessed centreline. Non-terminal paths stay ineligible.
    if live || at_x+next_d+gate+3.*LANE_DS_M>LANE_WINDOW_M {return None}
 }
 let slots=[side_slot(1.,true),side_slot(-1.,true),side_slot(1.,false),side_slot(-1.,false)];
 let mut options=Vec::with_capacity(12);
 let actions:&[Move]=if live{&[Move::Continue,Move::Yield,Move::Abort,Move::Left,Move::Right,Move::HoldTangent,Move::LeftAhead,Move::RightAhead,Move::LeftBehind,Move::RightBehind]}
                     else{&[Move::Keep,Move::Join,Move::Left,Move::Right,Move::HoldTangent,Move::LeftAhead,Move::RightAhead,Move::LeftBehind,Move::RightBehind,Move::StepLeftAhead,Move::StepRightAhead,Move::StepLeftBehind,Move::StepRightBehind]};
 for &kind in actions {
   if tail && !matches!(kind,Move::Keep|Move::Join){continue}
   let mut route=Box::new(*prior);let mut slot=None;let mut sponsor=None;
   match kind {
    // Hold for a response interval, then make a *conditional* checked return.
    // An impossible indefinite continuation isn't the alternative to merging now.
    Move::Keep=>route.merge=Some(LaneMerge{x_m:at_x+next_d,l_m:gate,target:0.}),
    Move::Join=>route.merge=Some(LaneMerge{x_m:at_x,l_m:gate,target:0.}),
    Move::Continue|Move::Yield=>{}
    Move::HoldTangent=>{
      // Carry the occupied road ribbon rather than only delaying a return
      // onto the default paired-centre taper.
      let yaw=current.heading_error+obs.trajectory.heading_offset_at(current.s);
      let lat=q+v0*yaw.sin()*reaction;
      let out=crate::planner::offset_transition_length((lat-q).abs(),v0,reaction,env);
      if prior.merge.is_some(){if !route.restart_route(at_x,out,lat,at_x+exit,gate){continue}}
      else{route.make_pass_and_return(at_x,out,lat,at_x+exit,gate);}
    }
    Move::LeftAhead|Move::RightAhead|Move::LeftBehind|Move::RightBehind|Move::StepLeftAhead|Move::StepRightAhead|Move::StepLeftBehind|Move::StepRightBehind=>{
      let left=matches!(kind,Move::LeftAhead|Move::LeftBehind|Move::StepLeftAhead|Move::StepLeftBehind);let side=if left{1.}else{-1.};
      let ahead=matches!(kind,Move::LeftAhead|Move::RightAhead|Move::StepLeftAhead|Move::StepRightAhead);
      let idx=usize::from(!left)+2*usize::from(!ahead);let Some(gap)=slots[idx]else{continue};sponsor=Some(gap.id);
      let out=if left{left_len}else{right_len};
      if !route.corridor_and_join(at_x,out,gap.wall,side,obs.ego_half_width,at_x+gap.begin,gate){continue}
      if matches!(kind,Move::StepLeftAhead|Move::StepRightAhead|Move::StepLeftBehind|Move::StepRightBehind){
        // Only publish a finite move with an already-evaluated withdrawal.
        // Do not claim the car will take an unobserved gap at a later corner.
        if !route.withdraw_to(prior,at_x+out.max(next_d),out,at_x+exit,gate){continue}
      }else{slot=Some(gap);}

    }
    Move::Abort=>{
        // Hold the corridor actually occupied, rather than rewinding the
        // current merge to a never-published original grid guide.
        if !route.restart_route(at_x,gate,q,at_x+gate+next_d,gate){continue}
    }
    Move::Left|Move::Right=>{let(len,y)=if kind==Move::Left{(left_len,side_l)}else{(right_len,side_r)};
       if prior.merge.is_some(){if !route.restart_route(at_x,len,y,at_x+end-len,gate.min(len)){continue}}
       else{route.make_pass_and_return(at_x,len,y,at_x+end-len,gate.min(len));}}
   }
   let a=envelope(obs,env,&route,s,end,brake);
   let run=|sr:f64|std::array::from_fn::<_,4,_>(|k|roll(&a,v0,origin,age,reaction,e0,actual_y,pedals,brake,env,&peers,k&2!=0,k&1!=0,owner,kind==Move::Yield,sr,slot));
   let mut rolls=run(1.);
   // Top tyre utilisation is an option, not the only speed plan. If the
   // nominal trajectory is not attainable with the current pedal state,
   // search only physically slower *corner* profiles on this same path.
   // No relaxation of the actual road, grip, or collision acceptance tests.
   if rolls.iter().all(|z|z.width>=0. && z.time.is_finite()) && rolls.iter().any(|z|z.grip< -1e-6){
      let lr=rolls.iter().map(|z|z.peak_load).fold(1.,f64::max);
      // Min resolution is speed the car can physically exchange within a
      // single integration tick, not a fixed car/class speed discount.
      let mut drop=(1.-1./lr.sqrt()).max((brake*SIM_DT)/v0.max(1.));
      let mut last=1.;
      for _ in 0..5 {
        let service=(1.-drop).max(0.2);
        let trial=run(service);
        if trial.iter().all(Evidence::supported){
           let(mut lo,mut hi)=(service,last);
           rolls=trial;
           for _ in 0..3{let m=(lo+hi)*0.5;let q=run(m);
             if q.iter().all(Evidence::supported){rolls=q;lo=m}else{hi=m}}
           break
        }
        if service<=0.2{break}last=service;drop*=2.;
      }
   }
   // Instantaneous side duty is local, not a constant allowed strip through the exit.
   let duty_s=tr.wrap_s(s+v0*reaction);
   let allowed_here=(room.0-obs.trajectory.t_at(s0),room.1-obs.trajectory.t_at(s0));
   let band=LateralPath::Lane(*route);
   let aa=band.dt(tr,s)+e0;let bb=band.dt(tr,duty_s);
   let local=(aa.min(bb)-allowed_here.0).min(allowed_here.1-aa.max(bb));
   for x in &mut rolls{x.width=x.width.min(local);}
   options.push(Verdict{sponsor,kind,path:route,rolls});
 }
 let default=if live{usize::from(owner.is_some())}else{usize::from(join)};let base=&options[default].rolls;
 let mut pick=default;
 for (i,c) in options.iter().enumerate(){
   if i==default || !c.rolls.iter().all(Evidence::supported){continue}
   // Only a demonstrated encounter, and a gain both if the peer holds pace and
   // if it continues its measured braking. Require more than one actuation tick
   // of gain. 'Unknown' is not a certificate of an empty road at the exit.
   let has_encounter=base.iter().all(|b|b.leader.is_some()||b.swept<0.);
   let gain=(0..4).all(|k|c.rolls[k].time+SIM_DT<options[pick].rolls[k].time);
   if has_encounter && gain {pick=i;}
 }
   let oracle=options[pick].kind;
  // A hypothetical long pass/lane change that we cannot yet publish cannot
  // veto a separately faster, physically withdrawable legal alternative. The
  // actual fallback is the tick's published stock option, not a shadow oracle.
  // Conversely, don't force a deviation when local observed traffic offers
  // no measurable progress before it becomes unknown.
  pick=default;
  let near=base.iter().all(|b|b.leader.is_some()||b.swept<0.);
  for (i,c) in options.iter().enumerate(){
    // The first actionable boundary is an earlier ordinary return between
    // already-executable branches, not an unmodelled future-withdrawal phase.
    // Require real short- and exit-distance evidence and legal room for each
    // affected following observer; keep every actually issued traffic bound.
    if c.kind!=Move::Join||options[default].kind!=Move::Keep || prior.paired_hold(tr,s0)
       || !near || !c.rolls.iter().all(|r|r.supported()&&r.rear_room>=0.){continue}
    if (0..4).all(|k|trusted_gain(&base[k],&c.rolls[k])
       && c.rolls[k].time+SIM_DT<options[pick].rolls[k].time){pick=i;}
  }
  if trace17(obs.ego_id,obs.sim_tick){
     for c in &options { if matches!(c.kind,Move::Keep|Move::Join){
         for(k,e) in c.rolls.iter().enumerate(){eprintln!("TAIL17\t{}\t{}\t{:?}\t{:?}\t{}\t{:?}\t{:.6}\t{:.5}\t{:.5}\t{:.5}\t{:.5}\t{:?}\t{}\t{}",obs.sim_tick,obs.ego_id+1,options[default].kind,c.kind,k,e.leader.map(|v|v+1),e.time,e.width,e.grip,e.swept,e.rear_room,e.rear_peer.map(|v|v+1),trusted_gain(&base[k],e),options[pick].kind==c.kind);}
     }}
  }
  Some(Record{foe:foe.c.id,seen:peers.len(),visible:front_visible,oracle,observation:stamp,simulation:obs.sim_tick,issuer:obs.ego_id,base:Box::new(*prior),issuance_s:s,old:owner,kept:options[default].kind,pick,renew_at:obs.sim_tick+next_ticks,options,exit_s:tr.wrap_s(s+end),latency:age})
}

#[cfg(test)]
mod joint9_tests{
 use super::*;
 #[test]fn trusted_comparison_is_same_station_not_end_tick(){
   let make=|speed:f64,last:f64|{let mut x=Evidence::new();x.near_end=99.;x.trace=vec![
       Knot{t:0.,d:0.,v:speed},Knot{t:last/speed,d:last,v:speed}];x};
   assert!(!trusted_gain(&make(18.,8.),&make(18.,12.)));
   assert!(trusted_gain(&make(18.,8.),&make(21.,12.)));
   assert!(!trusted_gain(&make(20.,8.),&make(18.,12.)));
 }
 #[test]fn pedal_curve_integrates_rise_then_hold(){
    let(a,m)=slew_average(0.,1.,4.,0.5);assert_eq!(a,1.);assert_eq!(m,0.75);
    let(a,m)=slew_average(1.,0.,4.,0.125);assert_eq!(a,0.5);assert_eq!(m,0.75);
 }
 #[test]fn distance_pedals_and_clock_agree_on_braking_while_powered(){
   let(t,q,th,br)=segment(5.,45.,(1.,0.,4.),0.,1.,6.,20.).unwrap();
   assert!((br-4.*t).abs()<1e-12 && (th-(1.-4.*t)).abs()<1e-12);
   let d=45.*t+6.*(t*t/2.-4.*t*t*t/6.)-20.*4.*t*t*t/6.;
   assert!((d-5.).abs()<1e-8);
   assert!((q-(45.+6.*(t-2.*t*t)-40.*t*t)).abs()<1e-10);
 }
 #[test]fn cannot_travel_five_metres_with_full_brake_and_one_metre_per_second(){
   assert!(segment(5.,1.,(0.,1.,4.),0.,1.,0.,10.).is_none());
 }
 #[test]fn shared_observation_epoch_preserves_same_speed_interval(){
   let speed=63.;let ahead=11.;let half=4.75;
   for age in [0.0,0.30,0.46]{let peer=ahead+speed*age;let own=speed*age;
     let g=crate::route_review::same_time_gap(peer-own,peer-own,half,0.,0.,0.,0.,0.,0.,2.);
     assert!((g-(ahead-half)).abs()<1e-10);}
 }
}
