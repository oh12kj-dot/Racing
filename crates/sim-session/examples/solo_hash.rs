//! One car alone from its grid slot, on the shipped presets: the bit reference of solo driving
//! (`docs/driving/baseline.md`). `solo_hash <F|G|R> <dry|wet> <car from 1> <laps> [CSV] [v2]` hashes the
//! vehicle state and the inputs of every sim tick after green. The other cars are withdrawn at
//! green; race control and the strategist do not tick after that.
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (car, laps): (usize, u32) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let (mut cfg, spec, arm) = match a[1].as_str() {
        "F" => (Pb2Config::app(false, 5), "formula_x", StrategyArm::All),
        "G" => (Pb2Config::app_gt3(true, 5), "gt_proto_a", StrategyArm::All),
        "R" => (Pb2Config::app_road_laps(5), "road_supra", StrategyArm::None),
        _ => panic!("F, G or R"),
    };
    cfg.racecraft_v2 = a.iter().any(|x| x == "v2");
    if a[2] == "wet" {
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let read = |f: &str| std::fs::read_to_string(std::path::Path::new("assets").join(f)).unwrap();
    let mut r = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json"),
        &read(&format!("vehicles/{spec}.spec.json")),
        &read("tracks/aoyama_ring.pit.json"),
        42,
        arm,
        &cfg.with_desktop_pits(),
    )
    .unwrap();
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json"))
        .unwrap();
    while r.green_tick().is_none() {
        r.step(1);
    }
    let mut w = r.into_diagnostic_world();
    let ego = car - 1;
    // The other cars stand on the grid, unseen and untouched, with the brakes on.
    let hold = sim_vehicle::ControlInput {
        brake: 1.0,
        ..Default::default()
    };
    let overrides: Vec<_> = (0..CARS).map(|i| (i != ego).then_some(hold)).collect();
    for i in (0..CARS).filter(|&i| i != ego) {
        w.withdraw(VehicleId(i));
    }
    let mut csv = a.get(5).filter(|p| *p != "v2").map(|p| {
        let mut f = std::io::BufWriter::new(std::fs::File::create(p).unwrap());
        writeln!(f, "tick,lap,s,t,v,vfree,profile").unwrap();
        f
    });
    let mut h = DefaultHasher::new();
    let (mut ticks, start) = (0u64, w.sim_tick());
    let mut crossings = Vec::new();
    while w.vehicles()[ego].laps_completed <= laps && ticks < 60 * 1200 {
        w.step_sim_tick_with_overrides(&overrides);
        ticks = w.sim_tick() - start;
        let e = &w.vehicles()[ego];
        format!("{:?}{:?}", e.vehicle.state(), w.last_tick_inputs()[ego]).hash(&mut h);
        while crossings.len() < e.laps_completed as usize {
            crossings.push(ticks);
        }
        if let (Some(f), 0) = (&mut csv, ticks % 6) {
            let id = VehicleId(ego);
            writeln!(
                f,
                "{ticks},{},{:.3},{:.3},{:.3},{:.3},{:.3}",
                e.laps_completed,
                e.coord.s,
                e.coord.t,
                e.vehicle.state().forward_speed() * 3.6,
                w.driver(id).unwrap().gap_speeds().0 * 3.6,
                w.racing_line_of(id)
                    .unwrap()
                    .speed_profile()
                    .v_at(e.coord.s)
                    * 3.6
            )
            .unwrap();
        }
    }
    println!(
        "{} {} car {car} laps {laps} ticks {ticks} hash {:016x} crossings {crossings:?}",
        a[1],
        a[2],
        h.finish()
    );
}
