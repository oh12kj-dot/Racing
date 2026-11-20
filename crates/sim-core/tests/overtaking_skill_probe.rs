//! Overtaking v3 step 4 (report only, `docs/overtaking-v3-step4.md`): how much of the drivers'
//! skill gap survives on worn tyres. One car alone (no traffic) per driver, the race's consumables
//! (`ConsumablesConfig::race_default`), spec A, rolling start, 22 laps: lap times per driver.
//! Read-only probe, `#[ignore]`.

use std::path::PathBuf;

use sim_core::rng::driver_rng;
use sim_core::variants::variant_params;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;

const GRID_S: f64 = 40.0;
const ROLLING_MPS: f64 = 30.0;
const LAPS: u32 = 22;

fn solo_laps(model: DriverModel) -> (Vec<(f64, f64, f64)>, [[f64; 2]; 3]) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let mut w = World::new(load_track(path).expect("track loads"));
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    // `SKILL_ON=1`: the A1 tyre skill on (off by default, as in the World).
    w.set_tyre_skill_enabled(std::env::var("SKILL_ON").is_ok());
    let params = variant_params(0);
    let t = RacingLine::generate(w.track(), &params, RacingLine::DEFAULT_STEP_M)
        .trajectory()
        .t_at(GRID_S);
    // `SKILL_SEED`: the driver's RNG seed (default 7).
    let seed = std::env::var("SKILL_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(7u64);
    let rng = driver_rng(&Rng::from_seed(seed), VehicleId(0));
    let id = w
        .spawn_with_driver_rolling(params, GRID_S, t, model, rng, ROLLING_MPS)
        .expect("spawn");
    let mut out = Vec::new();
    // Slip energy [J], [longitudinal, lateral], by state: braking, full throttle, the rest.
    let mut split = [[0.0f64; 2]; 3];
    let mut last = w.vehicles()[id.0].vehicle.slip_energy_split_j();
    let mut prev = 0u32;
    let mut start = 0u64;
    let mut k = 0u64;
    while w.vehicles()[id.0].laps_completed < LAPS && k < 60 * 60 * 45 {
        w.step_sim_tick();
        k += 1;
        let e = &w.vehicles()[id.0];
        let now = e.vehicle.slip_energy_split_j();
        let u = w.driver(id).unwrap().last_input();
        let state = if u.brake > 0.05 { 0 } else if u.throttle > 0.9 { 1 } else { 2 };
        for wh in 0..4 {
            for c in 0..2 {
                split[state][c] += now[wh][c] - last[wh][c];
            }
        }
        last = now;
        if e.laps_completed != prev {
            prev = e.laps_completed;
            let cs = e.vehicle.state().consumables.expect("consumables");
            let g = cs.tyres.iter().map(|x| x.grip_factor).fold(1.0, f64::min);
            let wear = cs.tyres.iter().map(|x| x.wear).sum::<f64>() / 4.0;
            if std::env::var("SKILL_GPLAN").is_ok() {
                let d = w.driver(id).unwrap();
                eprintln!("GPLAN {:?} lap {} gplan {:?} real_min {g:.3} parts {:?}", model.pace, e.laps_completed, d.perceived_grip(), d.free_parts().map(|x| (x * 10.0).round() / 10.0));
            }
            if std::env::var("SKILL_TEMP").is_ok() {
                let t: Vec<String> = cs.tyres.iter().map(|x| format!("{:.0}", x.temp_c)).collect();
                eprintln!("TEMP {:?} lap {} tyres {}", model.pace, e.laps_completed, t.join(" "));
            }
            out.push(((k - start) as f64 / 60.0, g, wear));
            start = k;
        }
    }
    (out, split)
}

#[test]
#[ignore = "probe: solo lap times by driver skill on fresh and worn tyres (report only)"]
fn probe_skill_gap_on_worn_tyres() {
    let base = DriverModel::balanced();
    let with = |p: f64, tm: f64| DriverModel {
        pace: p,
        braking_skill: p,
        cornering_skill: p,
        tyre_management: tm,
        ..base
    };
    let drivers = [
        ("slow 0.4", with(0.4, 0.4)),
        ("mid 0.65", with(0.65, 0.65)),
        ("fast 0.9", with(0.9, 0.9)),
    ];
    let runs: Vec<(&str, (Vec<(f64, f64, f64)>, [[f64; 2]; 3]))> =
        std::thread::scope(|sc| {
            let hs: Vec<_> = drivers
                .iter()
                .map(|(n, m)| (n, sc.spawn(move || solo_laps(*m))))
                .collect();
            hs.into_iter().map(|(n, h)| (*n, h.join().unwrap())).collect()
        });
    for (n, (_, sp)) in &runs {
        let tot: f64 = sp.iter().map(|x| x[0] + x[1]).sum();
        println!(
            "SLIP {n}: total {:.1} MJ; braking long {:.0}% lat {:.0}%; full throttle long {:.0}% lat {:.0}%; rest long {:.0}% lat {:.0}%",
            tot / 1e6,
            100.0 * sp[0][0] / tot, 100.0 * sp[0][1] / tot,
            100.0 * sp[1][0] / tot, 100.0 * sp[1][1] / tot,
            100.0 * sp[2][0] / tot, 100.0 * sp[2][1] / tot
        );
    }
    let runs: Vec<(&str, Vec<(f64, f64, f64)>)> = runs.into_iter().map(|(n, (l, _))| (n, l)).collect();
    println!("lap | {}", runs.iter().map(|r| r.0).collect::<Vec<_>>().join(" | "));
    for k in 0..LAPS as usize {
        let row: Vec<String> = runs
            .iter()
            .map(|(_, l)| {
                l.get(k)
                    .map_or("-".into(), |(t, g, w)| format!("{t:.2} (g {g:.3} wear {w:.3})"))
            })
            .collect();
        println!("{:>3} | {}", k + 1, row.join(" | "));
    }
    for (n, l) in &runs {
        let early: f64 = l[2..5].iter().map(|x| x.0).sum::<f64>() / 3.0;
        let late: f64 = l[l.len() - 3..].iter().map(|x| x.0).sum::<f64>() / 3.0;
        println!("SUMMARY {n}: laps 3-5 mean {early:.2} s, last 3 laps mean {late:.2} s, fade {:.2} s", late - early);
    }
}
