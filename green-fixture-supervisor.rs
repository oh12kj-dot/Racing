use sim_core::{ControlInput, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

fn spec(text: &str) -> VehicleParams { VehicleParams::from_json_str(text).unwrap() }
fn speed(w: &World, j: usize) -> f64 {
    let e = &w.vehicles()[j];
    e.vehicle.state().velocity.dot(w.track().frame_at(e.coord.s).tangent)
}
fn yaw_relative(w: &World, j: usize) -> f64 {
    let e=&w.vehicles()[j];
    let f=w.track().frame_at(e.coord.s);
    let y=e.vehicle.state().yaw() - (-f.tangent.z).atan2(f.tangent.x);
    y.sin().atan2(y.cos())
}
fn body(w:&World,j:usize)->(f64,f64) {
    let c=&w.vehicles()[j].vehicle.params().dimensions;
    let h=yaw_relative(w,j);
    (0.5*(c.length*h.cos().abs()+c.width*h.sin().abs()),
     0.5*(c.width*h.cos().abs()+c.length*h.sin().abs()))
}

#[derive(Debug)]
struct Metric {
    request: Option<f64>, separate: Option<f64>, throttle: Option<f64>,
    durable: Option<f64>, pass: Option<f64>, clear_min: f64,
    contact_ticks:u32, impulse:f64, advance:f64,
}
fn run(prep: bool, emergency: Option<f64>, gap: f64, v0: f64, lead_v: f64, rear: bool) -> Metric {
    let track=load_track(concat!(env!("CARGO_MANIFEST_DIR"),"/../../assets/tracks/aoyama_ring.track.json")).unwrap();
    let mut w=World::new(track);
    let crest=spec(include_str!("../../../assets/vehicles/gt3_crest.spec.json"));
    let flare=spec(include_str!("../../../assets/vehicles/gt3_flare.spec.json"));
    let s0=3696.;
    w.attach_racing_line(RacingLine::generate(w.track(), &crest, RacingLine::DEFAULT_STEP_M));
    w.set_attack_commits_enabled(true);
    w.set_aero_wake_enabled(true);
    w.set_follow_gap_fix(true,true);
    w.configure_venue_walls(Some(include_str!("../../../assets/tracks/aoyama_ring.venue.json"))).unwrap();
    let initial_t=w.racing_line().unwrap().trajectory().t_at(s0);
    let lead_t=w.racing_line().unwrap().trajectory().t_at(s0+gap);
    let model=DriverModel{ reaction_time:0.20, error_rate:0.0, spatial_awareness:1.0,
        consistency:1., ..DriverModel::balanced() };
    let id=w.spawn_with_driver_rolling(crest.clone(),s0,initial_t,model.clone(),Rng::from_seed(21),v0).unwrap();
    w.spawn_with_driver_rolling(flare,s0+gap,lead_t,model.clone(),Rng::from_seed(22),lead_v).unwrap();
    if rear {
        let rear_t=w.racing_line().unwrap().trajectory().t_at(s0-37.);
        w.spawn_with_driver_rolling(crest,s0-37.,rear_t,model,Rng::from_seed(23),v0-1.0).unwrap();
    }
    let mut m=Metric{request:None,separate:None,throttle:None,durable:None,pass:None,clear_min:1e9,contact_ticks:0,impulse:0.,advance:0.};
    let mut run=0;
    let mut cap=None;
    for tick in 0..(60*9) {
        let tm=tick as f64/60.;
        let (e,l)=(w.vehicles()[0].coord,w.vehicles()[1].coord);
        let (ve,vl)=(speed(&w,0).max(0.),speed(&w,1).max(0.));
        let (ea,ew)=body(&w,0);
        let (la,lw)=body(&w,1);
        let ds=w.track().signed_delta_s(e.s,l.s);
        let dy=(e.t-l.t).abs();
        let cleared=dy>=ew+lw+0.35;
        let projection=ds-ea-la;
        if !cleared {m.clear_min=m.clear_min.min(projection);}
        if tm>0.45 && cleared && m.separate.is_none() && ds>=-(ea+la) { m.separate=Some(tm); }
        if ds< -(ea+la+1.) && m.pass.is_none() {m.pass=Some(tm);}
        let rear_ok = if rear {
            let r=w.vehicles()[2].coord;
            let (ra,rw)=body(&w,2);
            let vr=speed(&w,2).max(0.);
            let rg=-w.track().signed_delta_s(e.s,r.s)-ea-ra;
            let reserve=rg+ve*ve/22. - (0.48*vr+0.48*0.48+(vr+0.96).powi(2)/18.);
            let target_t=l.t-3.15;
            reserve>=1.7 && (r.t-target_t).abs()>=rw+ew+0.35
        } else {true};
        if prep && rear_ok && m.request.is_none() && tm>=0.65 && projection>10. && (20.0..=39.0).contains(&ve) && vl<ve-0.5 &&
            projection+vl*vl/(2.*10.5)-ve*0.44-ve*ve/(2.*8.6)>=1.7 && !cleared &&
            (l.t-3.15)>-w.track().frame_at(e.s).width_right+1.3
        {
            m.request=Some(tm);
            cap=Some(ve);
            w.set_lateral_offset_target(id,-3.15);
        }
        if cleared {cap=None;}
        if prep {w.driver_mut_for_tests(id).unwrap().fixture_preparation_cap(cap);}
        let err=lead_v-vl;
        let command=ControlInput{
          steer:(-0.18*(lead_t-l.t)+1.3*yaw_relative(&w,1)).clamp(-0.17,0.17),
          throttle:if emergency.is_none_or(|t| tm<t) { (0.10+err*0.27).clamp(0.,1.) }else{0.},
          brake:if emergency.is_some_and(|t| tm>=t) { if vl>1. { 0.88 } else { 0.25 } } else {(-0.15*err).clamp(0.,0.55)},
          gear:3,..Default::default() };
        let (n,imp)=w.fixture_commands_contacts(&[None,Some(command)],VehicleId(0));
        m.contact_ticks+=n; m.impulse+=imp;
        let inputs=w.last_tick_inputs()[0];
        if m.separate.is_some() && inputs.throttle>=0.45 && inputs.brake<0.05 {
            if m.throttle.is_none(){m.throttle=Some(tm);}
            run+=1;
        } else {run=0;}
        if run>=36 && m.durable.is_none(){m.durable=Some(tm-35./60.);}
        if tick%30==0 && std::env::var_os("GREEN_FIX_TRACE").is_some() {
            println!("{prep} {emergency:?} {tm:0.2} ego={:0.2},{:0.2},{:0.2} lead={:0.2},{:0.2},{:0.2} gap={projection:0.2} clear={cleared} pedal={:0.2}/{:0.2} cap={cap:?} mode={:?}",e.s,e.t,ve,l.s,l.t,vl,inputs.throttle,inputs.brake,w.driver(id).unwrap().engagement_status().decision);
        }
    }
    assert_eq!(w.tick(),60*9*4);
    m.advance=w.track().signed_delta_s(s0,w.vehicles()[0].coord.s);
    m
}

#[test]
fn green_preparation_fixture() {
    for rear in [false,true] {
        for emergency in [None,Some(1.20),Some(2.60)] {
            for prep in [false,true] {
                let m=run(prep,emergency,38.,24.,20.,rear);
                println!("scenario rear={rear} emergency={emergency:?} candidate={prep}: {m:?}");
            }
        }
    }
}




