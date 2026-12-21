use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    let formula = a[1] == "formula";
    let laps: u32 = a[2].parse()?;
    let seed: u64 = a[3].parse()?;
    let wet = a.get(4).is_some_and(|v| v == "wet");
    let mut cfg = (if formula { Pb2Config::app(false, laps) } else { Pb2Config::app_gt3(true, laps) }).with_desktop_pits();
    if wet {cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;}
    let dir = std::path::Path::new(&a[5]);
    let read = |p: &str| std::fs::read_to_string(dir.join(p));
    let mut race = RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json")?,
        &read(if formula {"vehicles/formula_x.spec.json"} else {"vehicles/gt_proto_a.spec.json"})?,
        &read("tracks/aoyama_ring.pit.json")?, seed, StrategyArm::All, &cfg)?;
    race.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    let mut out=io::BufWriter::new(io::stdout().lock());
    writeln!(out,"sec,id,lap,stops,compound,fuel,last_lap,v,fl_wear,fr_wear,rl_wear,rr_wear,fl_wfactor,fr_wfactor,rl_wfactor,rr_wfactor,fl_total,fr_total,rl_total,rr_total,fl_t,fr_t,rl_t,rr_t")?;
    while race.green_tick().is_none() {race.step(1);}
    let green=race.green_tick().unwrap();
    let mut completed=0;
    loop {
        let time=(race.sim_tick()-green) as f64 / 60.;
        let status=race.car_status();
        for (i,car) in race.world().vehicles().iter().enumerate() {
            let x=&status[i];
            let st=car.vehicle.state().consumables.unwrap();
            let comp=car.vehicle.compound().unwrap();
            write!(out,"{time:.2},{},{},{},{},{:.4},{:.5},{:.4}",i+1,x.laps,x.stops,x.compound_id,st.fuel_kg.unwrap(),x.last_lap_s,car.vehicle.state().velocity.length())?;
            for t in st.tyres {write!(out,",{:.8}",t.wear)?;}
            for t in st.tyres {write!(out,",{:.8}",comp.wear_factor(t.wear))?;}
            for t in st.tyres {write!(out,",{:.8}",comp.grip_factor(t.temp_c,t.wear))?;}
            for t in st.tyres {write!(out,",{:.5}",t.temp_c)?;}
            writeln!(out)?;
        }
        if status.iter().map(|x| x.laps).max().unwrap_or_default() >= laps+1 {
            completed+=1;
        }
        if completed>=1 || time>laps as f64*120.+60. {break;}
        race.step(60)
    }
    Ok(())
}

