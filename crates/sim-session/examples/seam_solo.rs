use sim_core::{RacingLine,World};
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_vehicle::VehicleParams;
use sim_session::Pb2Config;
use std::io::{BufWriter, Write};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let root=std::env::args().nth(1).expect("published asset directory");
    let load=|file:&str|std::fs::read_to_string(std::path::Path::new(&root).join(file));
    let definition=sim_track::track_from_json_str(&load("tracks/aoyama_ring.track.json")?)?;
    let track=sim_track::Track::build(&definition).map_err(|x|format!("{x:?}"))?;
    let mut w=World::new(track);
    let spec=VehicleParams::from_json_str(&load("vehicles/formula_x.spec.json")?)?;
    w.enable_overtaking_foundation();
    let line=RacingLine::generate(w.track(),&spec,RacingLine::DEFAULT_STEP_M);
    w.attach_racing_line(line);
    Pb2Config::app(false,5).apply_world_settings(&mut w);
    w.set_start_lanes(true);
    let id=w.spawn_with_driver_rolling_heading(spec.clone(),249.,-2.117,DriverModel::balanced(),Rng::from_seed(88579),47.,0.)?;
    w.prepare_formula_grid(&spec);
    let mut f=BufWriter::new(std::io::stdout().lock());
    for i in 0..1200 {
        w.step_sim_tick();
        let c=&w.vehicles()[id.0];
        let d=w.driver(id).expect("sole driver");
        let p=d.plan();
        let u=w.last_tick_inputs()[id.0];
        let a=d.start_yield_debug();
        assert!(a.0==0 && a.1.is_none(),"no peers by construction");
        let v=[c.coord.s,c.coord.t,c.vehicle.state().forward_speed(),p.t_target,p.v_target,p.safe_v,u.throttle,u.brake,u.steer,u.clutch].map(f64::to_bits);
        writeln!(f,"{i},{v:?},{:?},{:?},{:?}", d.target_restriction(), d.safe_bound(),d.lane_debug())?;
    }
    Ok(())
}
