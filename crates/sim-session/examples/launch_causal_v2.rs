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
    let solo=a.get(6).and_then(|x|x.parse::<usize>().ok());
    if let Some(n)=solo {r.withdraw_others_for_launch_probe(n-1);}
    let mut out = BufWriter::new(std::fs::File::create(&a[5])?);
    writeln!(out,"tick,slot,kmh,s,t,rpm,shaft_rpm,gear,throttle,brake,clutch,steer,rslip,fslip,rforce,ravail,rload,fforce,favail,fload,target,safe,restriction,thsrc,brsrc,hit,invalid")?;
    let mut hits=[[None;4];24];let mut prior=[0.;24];let mut spin=[0u64;24];let mut max_contact=[0.0_f64;24];let mut brake=[0u64;24];
    loop {
        r.step(1);
        let Some(green) = r.green_tick() else {continue};
        let tick = r.sim_tick()-green;
        let w = r.world();
        for (i,c) in w.vehicles().iter().enumerate() {
            if solo.is_some_and(|keep|keep!=i+1){continue;}
            let s=c.vehicle.state();
            let v=s.forward_speed()*3.6;
            for(j,t)in[0.1,20.,50.,100.].iter().enumerate(){
                if hits[i][j].is_none()&&v>=*t&&prior[i]<*t {hits[i][j]=Some((tick as f64-(v-*t)/(v-prior[i]))/60.);}
            }
            prior[i]=v;
            if hits[i][3].is_none()&&v>3. {
                if (s.wheels[2].slip_ratio+s.wheels[3].slip_ratio)*0.5>0.2 {spin[i]+=1;}
                if w.last_tick_inputs()[i].brake>0.1 {brake[i]+=1;}
            }
            max_contact[i]=max_contact[i].max(w.last_vehicle_contact(VehicleId(i)).map_or(0.,|ev|ev.force.length()/1000.0));
            if ![0,1,22,23].contains(&i) {continue}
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
    let mut summary=BufWriter::new(std::fs::File::create(format!("{}.summary",&a[5]))?);
    writeln!(summary,"slot,move,t20,t50,t100,spin20s,brake10s,hit_kn")?;
    for i in 0..24 {let h=hits[i].map(|t|t.unwrap_or(-1.0)); writeln!(summary,"{},{:.5},{:.5},{:.5},{:.5},{:.4},{:.4},{:.3}",i+1,h[0],h[1],h[2],h[3],spin[i] as f64/60.,brake[i] as f64/60.,max_contact[i])?;}
    Ok(())
}
