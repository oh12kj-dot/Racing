use sim_core::{VehicleId, World};
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_session::Pb2Config;
use sim_vehicle::ControlInput;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_>=std::env::args().collect();
    let (style,s,t,yaw):(usize,f64,f64,f64)=(a[1].parse()?,a[2].parse()?,a[3].parse()?,a[4].parse()?);
    let throttle:f64=a[5].parse()?;
    let steer_cap:f64=a[6].parse()?;
    let def=sim_track::track_from_json_str(&std::fs::read_to_string("assets/tracks/aoyama_ring.track.json")?)?;
    let track=sim_track::Track::build(&def).map_err(|e| format!("{e:?}"))?;
    let mut w=World::new(track);
    let specs=(0..5).map(sim_core::variants::expanded_spectator_gt3_params).collect::<Vec<_>>();
    w.enable_overtaking_foundation();
    w.attach_spectator_gt3_lines(&specs,sim_core::RacingLine::DEFAULT_STEP_M)?;
    Pb2Config::app(true,5).apply_world_settings(&mut w);
    w.set_consumables(Some(sim_core::ConsumablesConfig::race_default()));
    w.configure_venue_walls(Some(&std::fs::read_to_string("assets/tracks/aoyama_ring.venue.json")?))?;
    w.spawn_with_driver_rolling_heading(specs[style].clone(),s,t,DriverModel::balanced(),Rng::from_seed(900),0.0,yaw)?;
    let mut clear=0;
    let mut handoff=false;
    let mut furthest: f64=0.;
    for k in 0..60*80 {
        let e=&w.vehicles()[0];
        let st=e.vehicle.state();
        let tr=w.track();
        let f=tr.frame_at(e.coord.s);
        let side=st.forward().dot(f.lateral);
        let yaw=side.atan2(st.forward().dot(f.tangent));
        let reserve=(f.width_left-e.coord.t).min(f.width_right+e.coord.t);
        if reserve>0.30 && yaw.abs()<0.26 {
            clear+=1;
            if clear==60 {println!("stable returning at {:.2}s",k as f64/60.);}
        } else {clear=0;}
        furthest=furthest.max(-reserve);
        let native=w.last_tick_inputs().first().copied().unwrap_or_default();
        let mut cmd=None;
        if k>=60*3 && !handoff && throttle>0. {
            if reserve>0.0 || (native.brake>0.15 && native.throttle==0.0) {
                handoff=true;
            } else {
                let aim_s=tr.wrap_s(e.coord.s+20.);
                let af=tr.frame_at(aim_s);
                let aim_t=e.coord.t.clamp(-af.width_right+1.5,af.width_left-1.5);
                let dir=tr.track_to_world(sim_track::TrackCoord::new(aim_s,aim_t))-st.position;
                let fwd=st.forward();
                let local_left=f.lateral*yaw.cos()+f.tangent*(-yaw.sin());
                let bearing=dir.dot(local_left).atan2(dir.dot(fwd));
                let speed=st.forward_speed();
                let slip=st.wheels[2].slip_ratio.abs().max(st.wheels[3].slip_ratio.abs());
                let power=if speed>2.5 || slip>0.6 {0.} else {throttle};
                cmd=Some(ControlInput {gear:1,throttle:power,brake:0.,clutch:0.,
                    steer:(-bearing / 0.52).clamp(-steer_cap,steer_cap),..ControlInput::default()});
            }
        }
        if k%120==0 || clear==60 {
            println!("{:.1},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:?},{}",
                k as f64/60.,e.coord.s,e.coord.t,st.forward_speed(),yaw,reserve,native.throttle,
                native.steer,cmd,w.diagnostic_car_contact_force(VehicleId(0)).unwrap());
        }
        if clear>=60 {break;}
        w.step_sim_tick_with_commands(&[cmd]);
    }
    println!("clean={} peak_off={furthest:.3} handoff={handoff}",clear>=60);
    Ok(())
}
