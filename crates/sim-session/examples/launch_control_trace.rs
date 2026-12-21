use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::io::{BufWriter, Write};
use std::path::Path;
fn race(mode: &str, seed: u64, assets: &Path, wet: bool) -> Result<RaceSession, Box<dyn std::error::Error>> {
    let (mut config, spec, arm) = match mode {
        "F5" | "F8" => (
            Pb2Config::app(false, mode[1..].parse()?),
            "formula_x",
            StrategyArm::All,
        ),
        "G5" | "G8" | "W5" | "W8" => (
            Pb2Config::app_gt3(true, mode[1..].parse()?),
            "gt_proto_a",
            StrategyArm::All,
        ),
        "R5" => (Pb2Config::app_road(), "road_supra", StrategyArm::None),
        _ => return Err("Expected F5, F8, G5, G8, W5, W8, or R5".into()),
    };
    if wet {
        config.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let read = |path: &str| std::fs::read_to_string(assets.join(path));
    let mut session = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read(&format!("vehicles/{spec}.spec.json"))?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        arm,
        &config.with_desktop_pits(),
    )?;
    session.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    Ok(session)
}


fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    let wet = a[2] == "wet";
    let mut r = race(&a[1], a[3].parse()?, Path::new(&a[4]), wet)?;
    if let Some(x) = a.get(6) { r.withdraw_others_for_launch_probe(x.parse::<usize>()?-1); }
    let mut out = BufWriter::new(std::fs::File::create(&a[5])?);
    writeln!(out,"tick,slot,kmh,s,t,rpm,shaft_rpm,gear,throttle,brake,clutch,steer,rslip,fslip,rforce,ravail,rload,fforce,favail,fload,target,safe,restriction,thsrc,brsrc,hit,invalid")?;
    loop {
        r.step(1);
        let Some(green) = r.green_tick() else {continue};
        let tick = r.sim_tick()-green;
        let w = r.world();
        for (i,c) in w.vehicles().iter().enumerate() {
            if ![0,1,22,23].contains(&i) {continue}
            let s=c.vehicle.state();
            let p=c.vehicle.params();
            let u=w.last_tick_inputs()[i];
            let d=w.driver(VehicleId(i)).unwrap();
            let ws=&s.wheels;
            let shaft_rpm=(ws[2].spin+ws[3].spin)*0.5*60.0/std::f64::consts::TAU*p.drivetrain.gear_ratios[(s.gear.max(1)-1) as usize]*p.drivetrain.final_drive;
            let plan=d.plan();
            let pedals=d.pedal_restrictions();
            writeln!(out,"{tick},{},{:.4},{:.4},{:.4},{:.1},{:.1},{},{:.4},{:.4},{:.4},{:.4},{:.5},{:.5},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.2},{:.2},{:?},{:?},{:?},{:.1},{}",i+1,s.forward_speed()*3.6,c.coord.s,c.coord.t,s.engine_rpm,shaft_rpm,s.gear,u.throttle,u.brake,u.clutch,u.steer,(ws[2].slip_ratio+ws[3].slip_ratio)*0.5,(ws[0].slip_ratio+ws[1].slip_ratio)*0.5,ws[2].force_long+ws[3].force_long,ws[2].friction_limit+ws[3].friction_limit,ws[2].load+ws[3].load,ws[0].force_long+ws[1].force_long,ws[0].friction_limit+ws[1].friction_limit,ws[0].load+ws[1].load,plan.v_target*3.6,plan.safe_v*3.6,d.target_restriction(),pedals.throttle,pedals.brake,w.last_vehicle_contact(VehicleId(i)).map_or(0.,|ev|ev.force.length()),s.recovered_steps)?;
        }
        if tick>=1380 {break;}
    }
    Ok(())
}
