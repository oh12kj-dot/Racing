use sim_core::{RacingLine,World};
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_vehicle::VehicleParams;
use sim_session::Pb2Config;
use std::io::{BufWriter, Write};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let args:Vec<_>=std::env::args().collect();
    let root=&args[1]; let mode=&args[2];
    let side=args[3].parse::<i8>()? > 0;
    let load=|file:&str|std::fs::read_to_string(std::path::Path::new(root).join(file));
    let definition=sim_track::track_from_json_str(&load("tracks/aoyama_ring.track.json")?)?;
    let track=sim_track::Track::build(&definition).map_err(|x|format!("{x:?}"))?;
    let mut w=World::new(track);
    let spec=VehicleParams::from_json_str(&load("vehicles/formula_x.spec.json")?)?;
    let t0=if side {2.117} else {-2.117};
    let fit:Vec<f64>=std::fs::read_to_string(&args[4])?.lines().skip(1).map(|l|l.split(',').nth(if side {2} else {1}).unwrap().parse().unwrap()).collect();
    let q=|s:f64|{
       let u=(s-560.)/2.;
       if !(0.0..405.0).contains(&u) { return t0; }
       let i=u.floor() as isize; let w=u-i as f64;
       let v=|j:isize|fit[j.clamp(0,405) as usize];
       let (a,b,c,d)=(v(i-1),v(i),v(i+1),v(i+2));
       b+0.5*w*(c-a+w*(2.0*a-5.0*b+4.0*c-d+w*(-a+3.0*b-3.0*c+d)))
    };
    let smooth=|u:f64|{let a=u.clamp(0.,1.);a*a*a*(10.+a*(-15.+6.*a))};
    w.enable_overtaking_foundation();
    let line=RacingLine::sol_qa_curve(w.track(),&spec,|s,tref|{
        if mode=="solo" {return tref;}
        let lat=if mode=="balanced"{q(s)} else {t0};
        let blend=smooth((s-360.)/180.)*smooth((1550.-s)/180.);
        tref+(lat-tref)*blend
    });
    let s0=550.0;
    let y0=line.trajectory().t_at(s0);
    let psi=line.trajectory().heading_offset_at(s0);
    w.attach_racing_line(line);
    Pb2Config::app(false,5).apply_world_settings(&mut w);
    // This is a not a replacement start or a RaceSession. Test only the
    // stand-alone pace of each surveyed path at an identical approach speed.
    w.set_start_lanes(false);
    let id=w.spawn_with_driver_rolling_heading(spec.clone(),s0,y0,DriverModel::balanced(),Rng::from_seed(88579),70.0,psi)?;
    let mut f=BufWriter::new(std::io::stdout().lock());
    writeln!(f,"tick,s,y,v,plan,aim,th,br,steer,path_speed,kappa,paint,load_slip,source")?;
    for i in 0..1500 {
        w.step_sim_tick();
        let c=&w.vehicles()[id.0];
        let d=w.driver(id).expect("sole driver");
        let p=d.plan();
        let u=w.last_tick_inputs()[id.0];
        let a=d.start_yield_debug();
        assert!(a.0==0 && a.1.is_none(),"no peers by construction");
        let line=w.racing_line_of(id).unwrap();
        let speed=c.vehicle.state().forward_speed();
        let frame=w.track().frame_at(c.coord.s);
        let edge=(frame.width_left-c.coord.t).min(frame.width_right+c.coord.t);
        let slip=c.vehicle.state().wheels.iter().map(|z|z.slip_ratio.abs()).fold(0.,f64::max);
        writeln!(f,"{i},{:.5},{:.6},{speed:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.8},{edge:.6},{slip:.6},{:?}",c.coord.s,c.coord.t,line.trajectory().t_at(c.coord.s),p.t_target,u.throttle,u.brake,u.steer,line.speed_profile().v_at(c.coord.s),line.trajectory().curvature_at(c.coord.s),d.target_restriction())?;
        if c.coord.s>=1370.0{break;}
    }
    Ok(())
}
