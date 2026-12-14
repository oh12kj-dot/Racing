//! Deterministic replay of #13→#9's approach at seed42, minus all lateral
//! motion and other cars. Not a production controller or race patch.
//
//! Usage: road_two_car_brake [stock | selector | timed | control] [gap_m]
//! Commands only the Nissan Z lead; stock/selector both let the Supra decide.
//! timed is a test-only, force-known timing discriminator, not a recommended law.
use sim_core::{ConsumablesConfig, RacingLine, VehicleId, World};
use sim_math::{Rng,Vec3};
use sim_session::{Pb2Config,RaceSession,StrategyArm};
use sim_track::{Track,TrackDefinition,CrossSection};
use sim_vehicle::{ControlInput,VehicleParams};

const F:VehicleId=VehicleId(0);
const L:VehicleId=VehicleId(1);
const WARM:u64=40;
const DT:f64=1.0/60.0;
const INITIAL_LEAD_SPEED:f64=52.42;
const INITIAL_FOLLOW_SPEED:f64=50.75;
// Measured lead brake at initial brake report grows 0.36→0.447.
// Initial actual centre gap was ~41.92 m. Both physical drifts are removed.
fn cfg(name:&str,gap:f64)->World{
    let def=TrackDefinition {
        name:"Flat longitudinal replay".into(),
        centerline:(0..=12).map(|i| Vec3::new(i as f64*100.0,0.0,0.0)).collect(),
        sections:vec![CrossSection::default();13],
        closed:false,sector_splits:vec![1.0/3.0,2.0/3.0],start_finish:0.0,
    };
    let mut w=World::new(Track::build(&def).unwrap());
    let f=VehicleParams::from_json_str(include_str!("../../../assets/vehicles/road_supra.spec.json")).unwrap();
    let l=VehicleParams::from_json_str(include_str!("../../../assets/vehicles/road_z.spec.json")).unwrap();
    let line=RacingLine::generate(w.track(),&f,RacingLine::DEFAULT_STEP_M);
    w.attach_racing_line(line);
    w.enable_overtaking_foundation();
    Pb2Config::app_road().apply_world_settings(&mut w);
    // Keep real following and safety; remove the unrelated escape/attack
    // situation. The flat reference and both centres are exactly t=0.
    w.set_traffic_avoidance_enabled(false);
    w.set_attack_commits_enabled(false);
    w.set_dive_ownership_enabled(false);
    w.set_aero_wake_enabled(false);
    w.set_consumables(Some(ConsumablesConfig::road_summer()));
    let mut replay_models = {
        let race=RaceSession::new_with_config(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/road_supra.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),42,
            StrategyArm::None,&Pb2Config::app_road()).unwrap();
        [race.world().driver(VehicleId(12)).unwrap().model().clone(),
         race.world().driver(VehicleId(8)).unwrap().model().clone()]
    };
    for (slot,params,speed) in [(0,f,INITIAL_FOLLOW_SPEED),(1,l,INITIAL_LEAD_SPEED)] {
        let d=&mut replay_models[slot as usize];
        d.error_rate=0.0;
        let x=200.0+if slot==1{gap}else{0.0};
        let t=if slot==1 && matches!(name,"adjacent"|"stock_adjacent"){3.5}else{0.0};
        assert_eq!(w.spawn_with_driver_rolling(params,x,t,d.clone(),Rng::from_seed(42+slot),speed).unwrap().0,slot as usize);
    }
    if ["selector","adjacent","selector_control"].contains(&name){ w.enable_road_brake_reach(); }
    w
}
fn main() {
    let name=std::env::args().nth(1).unwrap_or("stock".into());
    assert!(["stock","selector","timed","control","adjacent","stock_adjacent","selector_control"].contains(&name.as_str()));
    let gap=std::env::args().nth(2).map_or(41.92,|v|v.parse::<f64>().unwrap());
    let mut w=cfg(&name,gap);
    let dims=w.vehicles().iter().map(|v|v.vehicle.params().dimensions.length*0.5).sum::<f64>();
    let mut first_brake=None;
    let mut first_wheels=None;
    let mut first_safe=None;
    let mut first_below=None;
    let mut first_pedal_cap=None;
    let mut contact=None;
    let mut contact_g=0.0_f64;
    let mut min_gap=f64::INFINITY;
    let mut drift=0.0_f64;
    let mut start=(0.0,0.0,0.0);
    let mut prev_f=INITIAL_FOLLOW_SPEED;
    let mut prev_l=INITIAL_LEAD_SPEED;
    println!("tick,t,ds,bumper,v_f,v_l,v_f_obs,v_l_obs,a_f,a_l,req_f,applied_f,applied_l,f_wheel_n,l_wheel_n,throttle,gear_f,f_gap,v_target,safe_v,safe_ff,gap_coast,owner_target,owner_brake,owner_throttle,mode,path,age,contact_g");
    for tick in 0..(WARM+360) {
        let dt=tick.saturating_sub(WARM);
        let active=tick>=WARM;
        let cmd_brake=if active && name!="control" && name!="selector_control" {
            (0.360+0.087*(dt as f64/12.0).min(1.0))*(if dt>220{0.85}else{1.0})
        }else{0.0};
        let follower_input=w.driver(F).unwrap().last_input();
        // Before releasing the fixture, cancel drivetrain startup artifacts but
        // continue feeding native Driver/traffic history. Otherwise base D/N
        // first gear would make rolling setup an unintended engine-brake test.
        let warm_cmd=ControlInput{gear:5,throttle:0.12,brake:0.0,clutch:0.0,steer:0.0,drs:false};
        let mut fl_cmd=(tick<WARM).then_some(warm_cmd);
        if name=="timed" && active && dt>=17 && dt<=170 && follower_input.brake<0.445 {
            fl_cmd=Some(ControlInput{gear:if follower_input.gear>1{follower_input.gear}else{5},
                throttle:0.0,brake:0.445,steer:0.0,drs:false,clutch:0.0});
        }
        let ld_cmd=ControlInput{brake:cmd_brake,throttle:if cmd_brake>0.0{0.0}else{0.12},
            gear:if w.vehicles()[1].vehicle.state().forward_speed()>39.0{5}else{4},..warm_cmd};
        w.step_sim_tick_with_commands(&[fl_cmd,Some(ld_cmd)]);
        let f=&w.vehicles()[0];
        let l=&w.vehicles()[1];
        let f_state=f.vehicle.state();
        let l_state=l.vehicle.state();
        let vf=f_state.forward_speed();
        let vl=l_state.forward_speed();
        let af=(vf-prev_f)/DT;
        let al=(vl-prev_l)/DT;
        prev_f=vf;
        prev_l=vl;
        let d=w.driver(F).unwrap();
        let plan=d.plan();
        let pi=d.last_input();
        let input=w.last_tick_inputs()[0];
        let f_force:f64=f_state.wheels.iter().map(|v|v.force_long).sum();
        let l_force:f64=l_state.wheels.iter().map(|v|v.force_long).sum();
        let ds=l.coord.s-f.coord.s;
        let true_gap=ds-dims;
        let g=w.last_vehicle_contact(F).map_or(0.0,|f|f.force.length()/(w.vehicles()[0].vehicle.params().mass.total_kg*9.81));
        let delay=d.traffic().snapshot().age_ticks().unwrap_or_default();
        let vl_obs=d.traffic().car(L.0 as u32,w.track()).map_or(f64::NAN,|x|x.s_dot);
        if active{
            if dt==0{start=(ds,vf,vl);}
            min_gap=min_gap.min(true_gap);
            let lead_center=if matches!(name.as_str(),"adjacent"|"stock_adjacent"){3.5}else{0.0};
            drift=drift.max(f.coord.t.abs().max((l.coord.t-lead_center).abs()));
            if first_brake.is_none() && input.brake>=0.04 { first_brake=Some(dt); }
            if first_wheels.is_none() && f_force < -0.20*f.vehicle.params().mass.total_kg*9.81 {
                first_wheels=Some(dt);
            }
            if first_below.is_none() && plan.v_target+1.0<vf {first_below=Some(dt);}
            if first_safe.is_none() && plan.safe_brake_decel.is_some() { first_safe=Some(dt); }
            if first_pedal_cap.is_none() && input.brake>=0.38{first_pedal_cap=Some(dt);}
            if g>0.0 { contact.get_or_insert(dt);contact_g=contact_g.max(g); }
        }
        println!("{},{:.4},{ds:.4},{true_gap:.4},{vf:.4},{vl:.4},{:.4},{vl_obs:.4},{af:.4},{al:.4},{:.4},{:.4},{cmd_brake:.4},{f_force:.2},{l_force:.2},{:.4},{},{:.4},{:.4},{:.4},{:.4},{},{:?},{:?},{:?},{:?},{:?},{delay},{g:.4}",
            tick,tick as f64*DT-WARM as f64*DT,d.perceived().speed,pi.brake,input.brake,input.throttle,input.gear,
            d.gap_speeds().1,plan.v_target,plan.safe_v,plan.safe_brake_decel.unwrap_or(0.0),
            plan.gap_coast,d.target_restriction(),d.pedal_restrictions().brake,d.pedal_restrictions().throttle,d.intent().mode,plan.offset.as_ref().map(|x| x.owner));
        if contact.is_some_and(|t|dt>t+20){break;}
    }
    let time=|v:Option<u64>|v.map(|k|k as f64*DT);
    println!("RESULT {name} gap0={gap:.3} actual_start={start:?} bumper_min={min_gap:.3} drift={drift:.6} first_target={:?} first_brake={:?} first_wheel={:?} first_safe_ff={:?} first_brake_ge_38={:?} contact={:?} peak_g={contact_g:.3}",
        time(first_below),time(first_brake),time(first_wheels),time(first_safe),time(first_pedal_cap),time(contact));
    assert!(drift<0.1,"fixture was not purely longitudinal");
}
