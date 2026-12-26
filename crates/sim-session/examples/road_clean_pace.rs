//! Aoyama ROAD SPORT calibration. One driver, no traffic, road summer tyres,
//! common fuel/weather/settings. Discard the out-lap, average 3 flying laps.
//! cargo run --release -p sim-session --example road_clean_pace
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_session::Pb2Config;
use std::path::PathBuf;

fn measure(name: &str) -> f64 {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let track = sim_track::load_track(root.join("tracks/aoyama_ring.track.json")).unwrap();
    let mut w = World::new(track);
    let text =
        std::fs::read_to_string(root.join(format!("vehicles/road_{name}.spec.json"))).unwrap();
    let p = sim_vehicle::VehicleParams::from_json_str(&text).unwrap();
    w.enable_overtaking_foundation();
    w.attach_spectator_road_lines(std::slice::from_ref(&p), RacingLine::DEFAULT_STEP_M)
        .unwrap();
    Pb2Config::app_road().apply_world_settings(&mut w);
    w.set_start_lanes(false);
    w.set_consumables(Some(ConsumablesConfig::road_summer()));
    let start = w.track().start_finish_s();
    let s = w.track().wrap_s(start - 20.);
    let tr = w.racing_line().unwrap().trajectory();
    let line_t = tr.t_at(s);
    let profile = w.racing_line().unwrap().speed_profile();
    let ds = profile.length() / 4096.;
    let estimate: f64 = (0..4096)
        .map(|i| ds / profile.v_at((i as f64 + 0.5) * ds))
        .sum();
    println!("{name} predicted={estimate:.3}s");
    let mut driver = DriverModel::balanced();
    driver.error_rate = 0.;
    driver.aggression *= 0.8;
    driver.risk_tolerance *= 0.75;
    w.spawn_with_driver(
        p,
        s,
        line_t,
        driver,
        sim_core::rng::driver_rng(&Rng::from_seed(3), VehicleId(0)),
    )
    .unwrap();
    w.configure_venue_walls(Some(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    )))
    .unwrap();
    let mut previous = 0;
    let mut crossing = 0;
    let mut laps = Vec::new();
    for tick in 1..=46000 {
        w.step_sim_tick();
        let e = &w.vehicles()[0];
        if e.laps_completed > previous {
            previous = e.laps_completed;
            if previous >= 3 {
                laps.push((tick - crossing) as f64 / 60.);
            }
            crossing = tick;
            if laps.len() == 3 {
                break;
            }
        }
    }
    assert_eq!(laps.len(), 3, "{name} did not finish");
    let mean = laps.iter().sum::<f64>() / 3.;
    println!("{name} clean={laps:.3?} mean={mean:.3}s");
    mean
}

fn main() {
    let names = [
        "supra",
        "z",
        "mustang",
        "m2",
        "718",
        "r8",
        "gtr",
        "fl5",
        "gr86",
        "zr1",
        "camaro_zl1",
        "db11",
        "mc20",
        "296gtb",
        "765lt",
        "revuelto",
        "charger70",
    ];
    let mut times = Vec::with_capacity(names.len());
    for pair in names.chunks(2) {
        std::thread::scope(|scope| {
            let jobs: Vec<_> = pair
                .iter()
                .map(|&name| scope.spawn(move || measure(name)))
                .collect();
            times.extend(jobs.into_iter().map(|job| job.join().unwrap()));
        });
    }
    let mut order: Vec<_> = (0..names.len()).collect();
    order.sort_by(|&a, &b| times[b].total_cmp(&times[a]));
    println!("slowest first {order:?}, times={times:.3?}");
    if std::env::var("ROAD_MEASURE_ONLY").as_deref() == Ok("1") {
        return;
    }
    let mut mapped = Vec::new();
    for slot in 0..sim_session::CARS {
        let family = sim_session::road_family_for_slot(slot).unwrap();
        if mapped.last() != Some(&family) {
            mapped.push(family);
        }
    }
    assert_eq!(
        mapped, order,
        "ROAD SPORT order must match measured clean-air pace"
    );
}
