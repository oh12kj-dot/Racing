//! Overtaking v3 S3 rows (`docs/overtaking-v3-s3.md`): the baked time-optimal lines.

use sim_core::{spec_hash, track_hash, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::{load_track, Track};
use std::path::PathBuf;

fn track() -> Track {
    load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

/// Rows 1 and 2: no entry is an error; the same inputs give the same bits.
#[test]
fn optimal_lines_are_keyed_and_deterministic() {
    let t = track();
    let mut p = sim_core::variants::variant_params(0);
    assert_eq!(track_hash(&t), track_hash(&track()));
    assert_eq!(
        spec_hash(&p),
        spec_hash(&sim_core::variants::variant_params(0))
    );
    let a = RacingLine::generate_optimal(&t, &p, RacingLine::DEFAULT_STEP_M)
        .expect("baked line of spec A");
    let b = RacingLine::generate_optimal(&t, &p, RacingLine::DEFAULT_STEP_M)
        .expect("baked line of spec A");
    for i in 0..4000 {
        let s = i as f64;
        assert_eq!(
            a.trajectory().t_at(s).to_bits(),
            b.trajectory().t_at(s).to_bits()
        );
        assert_eq!(
            a.speed_profile().v_at(s).to_bits(),
            b.speed_profile().v_at(s).to_bits()
        );
    }
    p.mass.total_kg += 1.0;
    assert!(RacingLine::generate_optimal(&t, &p, RacingLine::DEFAULT_STEP_M).is_err());
}

/// Row 6: 24 grid slots on every spec's line.
#[test]
fn the_grid_fits_on_every_optimal_line() {
    let t = track();
    for k in 0..sim_core::variants::VARIANT_COUNT {
        let p = sim_core::variants::variant_params(k);
        let line = RacingLine::generate_optimal(&t, &p, RacingLine::DEFAULT_STEP_M).expect("baked");
        let spec = GridSpec {
            n: 24,
            car_length: p.dimensions.length,
            car_width: p.dimensions.width,
            d_lat: 2.117,
            start_finish_s: t.start_finish_s(),
        };
        build_grid(
            &t,
            spec,
            |s| line.trajectory().t_at(s),
            |s| line.corridor().white_bounds(s),
        )
        .unwrap_or_else(|e| panic!("spec {k}: {e:?}"));
    }
}

fn model(pace: f64) -> DriverModel {
    DriverModel {
        pace,
        braking_skill: 1.0,
        cornering_skill: 1.0,
        error_rate: 0.0,
        aggression: 1.0,
        overtaking_skill: 1.0,
        risk_tolerance: 0.5,
        ..DriverModel::balanced()
    }
}

/// Row 4 (measurement): a constant offset of 2, 3, 4 m inside from 180 m before the braking zone to the
/// apex, against the line, time 300 m after the apex; T2, T3, hairpin; S1 tyre, S2 law, optimal lines.
#[test]
#[ignore = "S3 row 4 measurement"]
fn no_constant_inside_offset_is_faster() {
    // zones: (start of the straight, end of the zone) as in docs/overtaking-v3-prototype.md
    let zones = [(1250.0, 1560.0), (1680.0, 1920.0), (3000.0, 3330.0)];
    let lap = |offset: f64, zone: usize| -> (Vec<(f64, f64, f64, f64, f64)>, f64, f64) {
        let mut w = World::new(track());
        w.set_corner_mistakes_enabled(false);
        w.set_flat_out_straights_enabled(true);
        w.set_similarity_tyre_enabled(true);
        w.set_line_tracking_enabled(true);
        w.set_optimal_lines_enabled(true);
        w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
        let race = Rng::from_seed(0x0E20_5000);
        let s0 = w.track().wrap_s(w.track().start_finish_s() - 52.0);
        let t0 = w.racing_line().unwrap().trajectory().t_at(s0);
        w.spawn_with_driver(
            sim_core::variants::variant_params(0),
            s0,
            t0,
            model(0.65),
            sim_core::rng::driver_rng(&race, VehicleId(0)),
        )
        .expect("spawn");
        let tr = w.racing_line().unwrap().trajectory();
        let (a, b) = zones[zone];
        // the inside: the sign of the largest curvature in the zone
        let (mut kmax, mut x) = (0.0f64, a);
        while x < b {
            let k = tr.curvature_at(x);
            if k.abs() > kmax.abs() {
                kmax = k;
            }
            x += 1.0;
        }
        let side = kmax.signum();
        let mut trace = Vec::new();
        let mut on = false;
        for tick in 0..60 * 400u64 {
            let e = &w.vehicles()[0];
            let s = e.coord.s;
            if e.laps_completed == 2 {
                let st = w.vehicles()[0].vehicle.state();
                let g = st.wheels.iter().map(|x| x.grip_usage).fold(0.0, f64::max);
                trace.push((s, tick as f64 / 60.0, st.forward_speed(), g, e.coord.t));
                on = s > a + 150.0 - 180.0 && s < b;
            }
            w.set_lateral_offset_target(VehicleId(0), if on { offset * side } else { 0.0 });
            w.step_sim_tick();
            if w.vehicles()[0].laps_completed == 3 {
                break;
            }
        }
        (trace, a, b)
    };
    let at = |t: &[(f64, f64, f64, f64, f64)], s: f64| {
        t.iter().find(|x| x.0 >= s).map_or(f64::NAN, |x| x.1)
    };
    for (zi, name) in ["T2", "T3", "hairpin"].iter().enumerate() {
        let (base, a, b) = lap(0.0, zi);
        // the apex: the slowest point of the zone on the line
        let mut apex = a;
        let mut vmin = f64::INFINITY;
        for w in base.windows(2) {
            if w[0].0 > a && w[0].0 < b + 20.0 {
                let v = (w[1].0 - w[0].0) / (w[1].1 - w[0].1);
                if v < vmin {
                    vmin = v;
                    apex = w[0].0;
                }
            }
        }
        let t_base = at(&base, apex + 300.0) - at(&base, a - 200.0);
        let mut line = format!("S3ROW4 {name} apex {apex:.0}:");
        for off in [2.0, 3.0, 4.0] {
            let (tr, _, _) = lap(off, zi);
            let d = at(&tr, apex + 300.0) - at(&tr, a - 200.0) - t_base;
            line += &format!(" offset {off}: {d:+.3} s");
            if std::env::var("S3TRACE").is_ok() {
                let mut sb = apex - 260.0;
                while sb < apex + 80.0 {
                    let x = *base.iter().find(|q| q.0 >= sb).unwrap();
                    let q = *tr.iter().find(|q| q.0 >= sb).unwrap();
                    println!("   {name} off {off} s {sb:.0}: v {:.1}/{:.1} grip {:.2}/{:.2} t {:+.1}/{:+.1} time {:+.3}", x.2, q.2, x.3, q.3, x.4, q.4, (q.1 - at(&tr, a - 200.0)) - (x.1 - at(&base, a - 200.0)));
                    sb += 15.0;
                }
            }
        }
        println!("{line}");
    }
}
