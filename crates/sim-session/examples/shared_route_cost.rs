use sim_session::{Pb2Config,RaceSession,StrategyArm};
use std::{path::Path,io::Write};
fn race(mode: &str, seed: u64, assets: &Path) -> Result<RaceSession, Box<dyn std::error::Error>> {
    let (mut config, spec, arm) = match mode {
        "F5" | "F8" | "X5" | "X8" => (
            Pb2Config::app(false, mode[1..].parse()?),
            "formula_x",
            StrategyArm::All,
        ),
        "G5" | "G8" | "W5" | "W8" => (
            Pb2Config::app_gt3(true, mode[1..].parse()?),
            "gt_proto_a",
            StrategyArm::All,
        ),
        "R5" | "P5" => (Pb2Config::app_road(), "road_supra", StrategyArm::None),
        _ => return Err("Expected F5, F8, G5, G8, W5, W8, or R5".into()),
    };
    if matches!(mode.as_bytes()[0], b'W' | b'X' | b'P') {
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

fn main(){let a:Vec<String>=std::env::args().collect();
 let mut r=race(&a[1],a[2].parse().unwrap(),Path::new(&a[3])).unwrap();
 let limit:u64=a[4].parse().unwrap();let mut buf=String::new();
 for _ in 0..limit{let from=std::time::Instant::now();r.step(1);
   let us=from.elapsed().as_micros();buf.push_str(&format!("{},{}\n",r.sim_tick(),us));}
 let mut w=std::fs::File::create(&a[5]).unwrap();w.write_all(buf.as_bytes()).unwrap();
}
