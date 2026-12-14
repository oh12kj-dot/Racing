use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::path::Path;
const TRACK:&str=include_str!("../../../assets/tracks/aoyama_ring.track.json");
const VENUE:&str=include_str!("../../../assets/tracks/aoyama_ring.venue.json");
const PIT:&str=include_str!("../../../assets/tracks/aoyama_ring.pit.json");
fn spec(name:&str)->String {
    let asset=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/vehicles");
    std::fs::read_to_string(asset.join(format!("{name}.spec.json"))).unwrap()
}
fn collect(w:&World, elapsed:u64, targets:&mut [[Option<u64>;3]], max_lane:&mut f64) {
    for (i,car) in w.vehicles().iter().enumerate(){
        let speed=car.vehicle.state().velocity.length()*3.6;
        for (j,tgt) in [20.0,50.0,100.0].into_iter().enumerate(){
            if targets[i][j].is_none() && speed >= tgt { targets[i][j]=Some(elapsed); }
        }
        let c=w.racing_line().unwrap().corridor();
        let (lo,hi)=c.white_bounds(car.coord.s);
        let t=car.coord.t;
        *max_lane=(*max_lane).max((lo-t).max(t-hi));
        if elapsed%60==0 && [0,1,11,15,20].contains(&i) && elapsed<=960 {
            let d=w.driver(VehicleId(i)).unwrap();
            let p=d.last_input();
            println!("T,{},{},{:.4},{:.4},{:.3},{:.1},{:.4},{:.4},{:.4},{},{:?},{:?},{:.2}",elapsed/60,i+1,car.coord.s,car.coord.t,speed,car.vehicle.state().engine_rpm,p.throttle,p.brake,p.clutch,p.gear,d.pedal_restrictions().throttle,d.target_restriction(),d.gap_speeds().1*3.6);
            if [0,11].contains(&i) && elapsed<=240 {
                let length=w.track().length();
                let lead=w.vehicles().iter().enumerate().filter_map(|(j,other)|{
                    let ds=(other.coord.s-car.coord.s).rem_euclid(length);
                    let laterally_overlapping=(other.coord.t-car.coord.t).abs()
                        < (other.vehicle.params().dimensions.width+car.vehicle.params().dimensions.width)/2.;
                    (j!=i && ds<100.0 && laterally_overlapping).then_some((j+1,ds))
                }).min_by(|a,b| a.1.total_cmp(&b.1));
                println!("LEAD,{},{},same_strip_approx={lead:?}",elapsed/60,i+1);
            }
        }
    }
}
fn grid(name:&str,seed:u64){
    let (config,spec_name,arm) = match name {
        "road"=>(Pb2Config::app_road(),"road_supra",StrategyArm::None),
        "gt3"=>(Pb2Config::app_gt3(true,5),"gt_proto_a",StrategyArm::All),
        "ax"=>(Pb2Config::app(false,5),"formula_x",StrategyArm::All),
        _=>panic!("unknown grid"),
    };
    let mut r=RaceSession::new_with_config(TRACK,&spec(spec_name),PIT,seed,arm,&config.with_desktop_pits()).unwrap();
    r.configure_venue_walls(VENUE).unwrap();
    let mut times=[[None;3];24];
    let mut max_out=0.0; let mut contacts=0; let mut starts=0; let mut prev=false; let mut launch_contacts=0; let mut early_out=0.0_f64; let mut strong_ticks=0; let mut max_contact_g=0.0_f64;
    loop{
        r.step(1);
        if let Some(green)=r.green_tick(){
            let t=r.sim_tick().saturating_sub(green);
            let w=r.world();
            collect(w,t,&mut times,&mut max_out);
            let severity = (0..24).filter_map(|i| w.last_vehicle_contact(VehicleId(i)).map(|force| {
                force.force.length() / (9.81*w.vehicles()[i].vehicle.params().mass.total_kg)
            })).fold(0.0_f64,f64::max);
            max_contact_g=max_contact_g.max(severity);
            strong_ticks+=u32::from(severity>1.2);
            let touched=(0..24).filter(|&i|w.last_vehicle_contact(VehicleId(i)).is_some()).collect::<Vec<_>>();
            if !touched.is_empty() && !prev {
                starts += 1;
                for &i in &touched {
                    let c=&w.vehicles()[i]; let d=w.driver(VehicleId(i)).unwrap();
                    println!("CONTACT,{:.3},{},{:.2},{:.2},{:.2},{:?},{:.3}",t as f64/60., i+1, c.coord.s,c.coord.t,c.vehicle.state().velocity.length()*3.6,d.target_restriction(),d.last_input().brake);
                }
            }
            prev=!touched.is_empty();
            contacts+=u32::from(prev);
            if t <= 600 {
                launch_contacts += u32::from(prev);
                early_out=early_out.max(max_out);
            }
            if t==600 {
                println!("EARLY,contacts={launch_contacts},max_center_beyond_white={early_out:.3}");
            }
            if t==2400 {println!("SUMMARY,starts={starts} dnf={}",r.car_status().iter().filter(|c|c.dnf_reason!=0).count());}
            if t==3600 || (t>2400 && w.vehicles().iter().all(|c| c.laps_completed>0 && c.coord.s>=0.34*w.track().length())) {break;}
        }
    }
    println!("GRID,{name},{seed}, contacts={contacts},strong_ticks={strong_ticks},peak_contact_g={max_contact_g:.2}, max_center_beyond_white={max_out:.3}, times={times:?}");
}
fn solo(name:&str, straight:bool){
    let track=sim_track::track_from_json_str(TRACK).unwrap();
    let mut w=World::new(sim_track::Track::build(&track).unwrap());
    let p=sim_vehicle::VehicleParams::from_json_str(&spec(name)).unwrap();
    w.enable_overtaking_foundation();
    if name.starts_with("road_"){
        w.attach_spectator_road_lines(std::slice::from_ref(&p),RacingLine::DEFAULT_STEP_M).unwrap();
        Pb2Config::app_road().apply_world_settings(&mut w);
        w.set_consumables(Some(ConsumablesConfig::road_summer()));
    } else {
        w.attach_spectator_gt3_lines(std::slice::from_ref(&p),RacingLine::DEFAULT_STEP_M).unwrap();
        Pb2Config::app(false,5).apply_world_settings(&mut w);
        w.set_consumables(Some(ConsumablesConfig::race_default()));
    }
    w.set_start_lanes(false);
    let s=if straight {
        let trajectory=w.racing_line().unwrap().trajectory();
        let track=w.track();
        (0..track.length() as u32)
            .step_by(8)
            .map(|s| f64::from(s))
            .min_by(|&a,&b| {
                let peak=|s| (0..260).step_by(4).map(|j| trajectory.curvature_at(track.wrap_s(s+f64::from(j))).abs()).fold(0.0_f64, f64::max);
                peak(a).total_cmp(&peak(b))
            }).unwrap()
    } else {
        w.track().wrap_s(w.track().start_finish_s()-13.)
    };
    let trajectory=w.racing_line().unwrap().trajectory();
    println!("FIXTURE,start_s={s:.3},max_abs_curvature_next_260m={:.6}",
        (0..260).step_by(4).map(|j| trajectory.curvature_at(w.track().wrap_s(s+f64::from(j))).abs()).fold(0.0_f64, f64::max));
    let t=w.racing_line().unwrap().trajectory().t_at(s);
    let mut driver=DriverModel::balanced();
    driver.error_rate=0.0;
    w.spawn_with_driver(p,s,t,driver,sim_core::rng::driver_rng(&Rng::from_seed(3),VehicleId(0))).unwrap();
    w.configure_venue_walls(Some(VENUE)).unwrap();
    use sim_vehicle::powertrain::RoadStart;
    let measure_launch=name.starts_with("road_");
    if measure_launch {
        // Enable the exact race gate even in this deliberately empty fixture.
        w.enable_road_opening_protection();
        w.set_road_start_modes(&[RoadStart::Staging]);
        for _ in 0..120 {
            w.step_sim_tick_with_overrides(&[Some(sim_core::STATIONARY_HOLD)]);
        }
    }
    let mut targets=[[None;3];1];
    let mut max_out=0.0;
    for tick in 1..=2400 {
        if measure_launch {
            w.set_road_start_modes(&[if tick<=420 { RoadStart::Released } else { RoadStart::Off }]);
        }
        w.step_sim_tick();
        collect(&w,tick,&mut targets,&mut max_out);
        if targets[0][2].is_some(){break}
    }
    println!("SOLO,{name}, max_center_beyond_white={max_out:.3}, times={targets:?}");
}
fn main(){
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args[0]=="grid" {grid(&args[1],args[2].parse().unwrap());}
    else {solo(&args[1],args[0]=="straight");}
}


