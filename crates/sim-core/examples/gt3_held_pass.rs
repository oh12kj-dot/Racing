//! Matched GT3 rolling-start fixtures. Limit *input*, never position or velocity.
//! Compare the stock driver and the trial from the same state. No suspended
//! perception, forced engagement, edited physics, order or car-specific fixes.
//!
//! cargo run --release -p sim-core --example gt3_held_pass -- --check
//! Use --controls for non-asserting A/B runs, or pass:
//! seed station speed centre-gap throttle-cap lead-offset cars [beside|closing|brake]
//! Distances are metres, speeds m/s. Set PASS_TRACE=1 to inspect decisions.
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_session::Pb2Config;
use std::path::PathBuf;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Setup {
    File,
    Beside,
    Closing,
    Brake,
}
#[derive(Debug)]
struct ResultRow {
    hits: u32,
    contacts: u32,
    edge: f64,
    beyond: u32,
    boxed: f64,
    pass: Option<f64>,
    admitted: Option<f64>,
    aborted: bool,
    passed: usize,
    peak_brake: f64,
    rear_clear: bool,
}
#[allow(clippy::too_many_arguments)]
fn trial(
    seed: u64,
    s0: f64,
    v: f64,
    ds: f64,
    cap: f64,
    offset: f64,
    n: usize,
    setup: Setup,
) -> ResultRow {
    assert!((2..=24).contains(&n));
    assert!(!matches!(setup, Setup::Beside | Setup::Closing) || n == 3);
    assert!(setup != Setup::Brake || n == 2);
    let cfg = Pb2Config::app_gt3(true, 5).with_desktop_pits();
    let track = sim_track::load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let mut w = World::new(track);
    w.enable_overtaking_foundation();
    let params = sim_core::variants::expanded_spectator_gt3_params(0);
    w.attach_spectator_gt3_lines(std::slice::from_ref(&params), RacingLine::DEFAULT_STEP_M)
        .unwrap();
    cfg.apply_world_settings(&mut w);
    // This is a rolling straight, not a grid formation.
    w.set_start_lanes(false);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    let race = Rng::from_seed(seed);
    for i in 0..n {
        let (delta, shift, pace) = match (i, setup) {
            (2, Setup::Beside) => (0., 3.3, v),
            (2, Setup::Closing) => (-48., 3.3, v + 8.),
            _ => (ds * (1. - i as f64), if i == 0 { offset } else { 0. }, v),
        };
        let s = w.track().wrap_s(s0 + delta);
        let tr = w.racing_line().unwrap().trajectory();
        let t = tr.t_at(s) + shift;
        let yaw = ((tr.t_at(s + 0.25) - tr.t_at(s - 0.25)) * 2.).atan();
        let id = w
            .spawn_with_driver_rolling_heading(
                params.clone(),
                s,
                t,
                DriverModel::balanced(),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
                pace,
                yaw,
            )
            .unwrap();
        if shift != 0. {
            w.set_lateral_offset_target(id, shift);
        }
    }
    w.set_green_pass_preparation(true);
    w.configure_venue_walls(Some(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    )))
    .unwrap();
    let mut hits = 0;
    let mut contacts = 0;
    let mut impulse = 0.;
    let mut edge = 100_f64;
    let mut commands = vec![None; n];
    let mut out = 0;
    let mut beyond = 0;
    let mut switched = None;
    let mut pass = None;
    let mut minv = 100.0_f64;
    let mut min_ds = 100.0_f64;
    let mut blocked = 0;
    let mut boxed = 0;
    let mut dec = std::collections::BTreeMap::new();
    let mut admitted = None;
    let mut last = String::new();
    let trace = std::env::var_os("PASS_TRACE").is_some();
    let mut end = 0.;
    let mut aborted = false;
    let mut rear_clear = false;
    let mut peak_brake = 0_f64;
    for tick in 0..1800 {
        if tick == 90 {
            w.driver_mut_for_tests(VehicleId(0))
                .unwrap()
                .set_throttle_cap_for_tests(Some(cap));
        }
        if setup == Setup::Beside && tick == 90 {
            w.driver_mut_for_tests(VehicleId(2))
                .unwrap()
                .set_throttle_cap_for_tests(Some(cap));
        }
        commands[0] = if setup == Setup::Brake && (194..234).contains(&tick) {
            let mut cmd = w.driver(VehicleId(0)).unwrap().last_input();
            cmd.throttle = 0.;
            cmd.brake = 0.85;
            Some(cmd)
        } else {
            None
        };
        // Existing observer recomputes solver contact for the follower at each
        // 240 Hz physics tick (>1 N). No solver state is touched.
        let (subhits, delta_impulse) =
            w.fixture_commands_contacts(&commands, VehicleId(1), |track, cars| {
                let b = &cars[1];
                let f = track.frame_at(b.coord.s);
                let yaw = b.vehicle.state().yaw() - (-f.tangent.z).atan2(f.tangent.x);
                let d = &b.vehicle.params().dimensions;
                let hw = 0.5 * (d.width * yaw.cos().abs() + d.length * yaw.sin().abs());
                edge = edge.min((f.width_left - b.coord.t).min(f.width_right + b.coord.t) - hw);
            });
        contacts += subhits;
        impulse += delta_impulse;
        let a = &w.vehicles()[0];
        let b = &w.vehicles()[1];
        let d = w.driver(VehicleId(1)).unwrap();
        let gap = w.track().signed_delta_s(b.coord.s, a.coord.s);
        let x = b.coord.s;
        let speed = b.vehicle.state().forward_speed();
        let frame = w.track().frame_at(x);
        let margin = (frame.width_left - b.coord.t).min(frame.width_right + b.coord.t);
        let reason = d.engagement_status().decision;
        if admitted.is_none() && d.green_preparation_status().0 {
            admitted = Some(x);
            if setup == Setup::Closing {
                let c = &w.vehicles()[2];
                let delta = w.track().signed_delta_s(x, c.coord.s);
                let closing = c.vehicle.state().forward_speed() - speed;
                rear_clear = delta > 7. || (-delta > 12. && closing < 0.5);
                if trace {
                    eprintln!(
                        "Rival at admission: ds={delta:.2}, t={:.2}, closing={closing:.2}",
                        c.coord.t
                    );
                }
            }
        }
        let mode = d.intent().mode;
        aborted |= d.green_preparation_status().2;
        if (194..284).contains(&tick) {
            peak_brake = peak_brake.max(d.last_input().brake);
        }
        if tick >= 90 {
            *dec.entry(reason).or_insert(0_u32) += 1;
            minv = minv.min(speed);
            min_ds = min_ds.min(gap);
            if gap > 0. && gap < 30. && x < s0 + 550. && speed + 8. < d.gap_speeds().0 {
                blocked += 1;
            }
            // Also measure independently of the controller: the raw speed table
            // has no preparation cap. Compare offsets at each car's own station.
            let line = w.racing_line().unwrap();
            let offset_b = b.coord.t - line.trajectory().t_at(x);
            let offset_a = a.coord.t - line.trajectory().t_at(a.coord.s);
            if gap > 0.
                && gap < 30.
                && x < s0 + 550.
                && speed + 8. < line.speed_profile().v_at(x)
                && (offset_a - offset_b).abs() < 2.6
            {
                boxed += 1;
            }
            if switched.is_none() && (b.coord.t - a.coord.t).abs() > 2.6 {
                switched = Some(x);
            }
            if pass.is_none() && gap < -5. {
                pass = Some(x);
            }
        }
        if trace && (tick % 30 == 0 || last != reason) {
            if setup == Setup::Closing {
                let c = &w.vehicles()[2];
                eprintln!(
                    "    peer ds={:.2}, t={:.2}, v={:.2}",
                    w.track().signed_delta_s(x, c.coord.s),
                    c.coord.t,
                    c.vehicle.state().forward_speed()
                );
            }
            eprintln!("{:.2} s={:.1} gap={gap:.1} v={speed:.1}/{:.1} t={:.2}/{:.2} dt={:.2} {mode:?} {reason} {:?} {:.2} {:.2}",tick as f64/60.,x,a.vehicle.state().forward_speed(),b.coord.t,a.coord.t,b.coord.t-w.racing_line().unwrap().trajectory().t_at(x),d.target_restriction(),d.last_input().throttle,d.last_input().brake);
            last = reason.into();
        }
        if w.vehicles().iter().enumerate().any(|(i, _)| {
            w.last_vehicle_contact(VehicleId(i))
                .is_some_and(|c| c.force.length_squared() > 0.)
        }) {
            hits += 1;
        }
        if margin < 0. {
            out += 1;
        }
        if margin < 1. {
            beyond += 1;
        }
        end = x;
        if x > s0 + 600. {
            break;
        }
    }
    if trace {
        eprintln!("admitted={admitted:?}");
    }
    let mut r: Vec<_> = dec.into_iter().collect();
    r.sort_by_key(|p| std::cmp::Reverse(p.1));
    let passed = w.vehicles()[1..]
        .iter()
        .filter(|c| w.track().signed_delta_s(c.coord.s, w.vehicles()[0].coord.s) < -5.)
        .count();
    let boxed = boxed as f64 / 60.;
    let top = r
        .iter()
        .take(3)
        .map(|(reason, ticks)| format!("{reason}:{ticks}"))
        .collect::<Vec<_>>()
        .join(";");
    println!("{seed},{s0},{v},{ds},{cap},{offset},{n},{:.0},{:.0},{min_ds:.1},{hits},{out},{beyond},{:.2},{minv:.1},{end:.1},{:.0},{setup:?},{aborted},{passed},{peak_brake:.3},{contacts},{impulse:.4},{edge:.4},{boxed:.2},{top}",switched.unwrap_or(-1.),pass.unwrap_or(-1.),blocked as f64/60.,admitted.unwrap_or(-1.));
    ResultRow {
        hits,
        contacts,
        edge,
        beyond,
        boxed,
        pass,
        admitted,
        aborted,
        passed,
        peak_brake,
        rear_clear,
    }
}
fn main() {
    println!("seed,start,v,ds,cap,q,cars,aside,pass,min_gap,hits,out,margin_lt_1,held_s,min_v,end,admit,setup,aborted,passed,peak_brake,contact_ticks240,impulse_ns,body_margin,boxed_s,top");
    let args: Vec<_> = std::env::args().collect();
    if args
        .get(1)
        .is_some_and(|a| a == "--check" || a == "--controls")
    {
        let check = args[1] == "--check";
        for setup in [Setup::Beside, Setup::Closing, Setup::Brake] {
            let r = trial(
                3,
                350.,
                25.,
                19.,
                0.1,
                0.,
                if setup == Setup::Brake { 2 } else { 3 },
                setup,
            );
            if check {
                assert_eq!((r.hits, r.beyond, r.contacts), (0, 0, 0), "{r:?}");
                assert!(r.edge > 0., "{r:?}");
                if setup == Setup::Brake {
                    assert!(r.aborted && r.peak_brake > 0.4, "{r:?}");
                } else if setup == Setup::Closing {
                    assert!(r.admitted.is_none() || r.rear_clear, "{r:?}");
                } else {
                    assert!(r.admitted.is_none(), "{r:?}");
                }
            }
        }
        for seed in [3, 8, 11, 42] {
            for (n, offset) in [(2, 0.), (3, 0.), (4, 0.), (2, -0.75), (2, 0.75)] {
                let r = trial(seed, 350., 25., 19., 0.1, offset, n, Setup::File);
                if check {
                    assert_eq!((r.hits, r.beyond, r.contacts), (0, 0, 0), "{r:?}");
                    assert!(r.edge > 0., "{r:?}");
                    assert!(
                        r.pass.is_some_and(|at| at < 750.) && r.boxed < 6. && r.passed > 0,
                        "{r:?}"
                    );
                }
            }
        }
        let control = trial(3, 350., 25., 19., 1., 0., 3, Setup::File);
        if check {
            assert!(
                control.admitted.is_none() && control.hits == 0,
                "{control:?}"
            );
        }
        return;
    }
    if args.len() > 1 {
        assert!(
            (8..=9).contains(&args.len()),
            "expected seed station speed gap cap offset cars [beside|closing|brake]"
        );
        trial(
            args[1].parse().unwrap(),
            args[2].parse().unwrap(),
            args[3].parse().unwrap(),
            args[4].parse().unwrap(),
            args[5].parse().unwrap(),
            args[6].parse().unwrap(),
            args[7].parse().unwrap(),
            match args.get(8).map(String::as_str) {
                Some("beside") => Setup::Beside,
                Some("closing") => Setup::Closing,
                Some("brake") => Setup::Brake,
                None => Setup::File,
                Some(_) => panic!("invalid fixture setup"),
            },
        );
        return;
    }
    for v in [25., 40., 55.] {
        for cap in [0.1, 0.30, 1.] {
            for ds in [12., 19., 29.] {
                trial(3, 350., v, ds, cap, 0., 2, Setup::File);
            }
        }
    }
}
