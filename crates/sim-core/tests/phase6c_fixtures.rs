//! Phase 6C fixtures (`docs/phase-6c-strategy.md` section 7.3). Bands in section 10.
//! Run: cargo test --release -p sim-core --test phase6c_fixtures -- --ignored --nocapture

#[path = "phase6b/mod.rs"]
mod phase6b;

use phase6b::{fixture_rules, pit_def, PitWiring, PACE_BIAS_PUSH, PACE_BIAS_SAVE};
use sim_core::rng::driver_rng;
use sim_core::variants::variant_params;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_race::PitPlan;
use sim_track::load_track;

const SEED: u64 = 0x6C00_0001;
const NEVER: u32 = 1_000_000;

fn world() -> World {
    let track = load_track(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let mut w = World::new(track);
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    let specs: Vec<_> = (0..4).map(variant_params).collect();
    w.enable_pit_lane(pit_def(), &specs);
    w
}

fn spawn(w: &mut World, s: f64) -> VehicleId {
    let params = variant_params(0);
    let t = w
        .racing_line_of_spec(&params.name)
        .expect("line")
        .trajectory()
        .t_at(s);
    let id = VehicleId(w.vehicles().len());
    let rng = driver_rng(&Rng::from_seed(SEED), id);
    w.spawn_with_driver_rolling(params, s, t, DriverModel::balanced(), rng, 40.0)
        .unwrap()
}

/// Mean lap and wear per lap of a solo car on a pace bias, over laps 4..=`laps`.
fn solo(bias: f64, laps: u32) -> (f64, f64) {
    let mut w = world();
    spawn(&mut w, 500.0);
    w.set_pace_bias(VehicleId(0), bias);
    let (mut marks, mut last) = (Vec::new(), 0);
    let mut wear_at_3 = 0.0;
    while w.vehicles()[0].laps_completed < laps && w.sim_tick() < 60 * 60 * 60 {
        w.step_sim_tick();
        let n = w.vehicles()[0].laps_completed;
        if n != last {
            last = n;
            marks.push(w.sim_tick());
            if n == 3 {
                wear_at_3 = wear(&w, 0);
            }
        }
    }
    let n = marks.len();
    let lap = (marks[n - 1] - marks[2]) as f64 / 60.0 / (n - 3) as f64;
    (lap, (wear(&w, 0) - wear_at_3) / (n - 3) as f64)
}

fn wear(w: &World, i: usize) -> f64 {
    let c = w.vehicles()[i].vehicle.state().consumables.expect("tyres");
    (0..4).map(|k| c.tyres[k].wear).fold(0.0, f64::max)
}

/// F-P: the pace modes.
#[test]
#[ignore = "preregistered fixture"]
fn f_p_pace_modes() {
    let (push, normal, save) = std::thread::scope(|s| {
        let a = s.spawn(|| solo(PACE_BIAS_PUSH, 18));
        let b = s.spawn(|| solo(0.0, 18));
        let c = s.spawn(|| solo(PACE_BIAS_SAVE, 18));
        (a.join().unwrap(), b.join().unwrap(), c.join().unwrap())
    });
    println!(
        "F-P lap [s], wear/lap: push {:.3} {:.5}; normal {:.3} {:.5}; save {:.3} {:.5}",
        push.0, push.1, normal.0, normal.1, save.0, save.1
    );
    println!(
        "F-P push {:+.3} s, save {:+.3} s; wear push {:+.1} %, save {:+.1} %",
        push.0 - normal.0,
        save.0 - normal.0,
        (push.1 / normal.1 - 1.0) * 100.0,
        (save.1 / normal.1 - 1.0) * 100.0
    );
    let (lo, hi) = F_P_LAP_BAND_S;
    assert!(push.0 < normal.0 && normal.0 < save.0);
    assert!((lo..=hi).contains(&(normal.0 - push.0)));
    assert!((lo..=hi).contains(&(save.0 - normal.0)));
    assert!(save.1 < normal.1);
}

/// Lap-time difference of a mode from normal [s] (contract section 10).
const F_P_LAP_BAND_S: (f64, f64) = (0.2, 1.5);

/// Two equal cars with the given road gap; A (behind) stops on `lap_a`, B on `lap_b`. Returns the
/// gap A - B [s] before the first stop and after both, positive when A is behind.
fn duel(road_gap_m: f64, lap_a: u32, lap_b: u32) -> (f64, f64) {
    let mut w = world();
    spawn(&mut w, 800.0);
    spawn(&mut w, 800.0 - road_gap_m);
    let mut p = PitWiring::new(
        &w,
        pit_def(),
        fixture_rules(),
        PitPlan {
            stop_lap: vec![lap_b, lap_a],
            tyre_time_s: vec![24.0, 24.0],
            box_index: vec![3, 6],
        },
    );
    let mut cross: [Vec<u64>; 2] = [Vec::new(), Vec::new()];
    let end = lap_a.max(lap_b) + 4;
    while w.vehicles()[1].laps_completed < end && w.sim_tick() < 60 * 60 * 90 {
        p.update(&mut w, Some(0), &|_| false);
        w.step_sim_tick();
        for i in 0..2 {
            while (cross[i].len() as u32) < w.vehicles()[i].laps_completed {
                cross[i].push(w.sim_tick());
            }
        }
    }
    let gap = |lap: usize| (cross[1][lap] as f64 - cross[0][lap] as f64) / 60.0;
    let before = lap_a.min(lap_b) as usize - 2;
    (gap(before), gap(end as usize - 2))
}

/// F-U: the undercut in the physics: (road gap [m], laps apart, whether the order changes).
const F_U_CASES: [(f64, u32, bool); 5] = [
    (100.0, 3, false),
    (100.0, 5, true),
    (200.0, 3, false),
    (200.0, 8, true),
    (400.0, 3, false),
];

/// F-U: the undercut in the physics. Nothing passes on track, so the stop has to clear the
/// rival's pit exit: close and few laps apart it does not, and more laps apart it does.
#[test]
#[ignore = "preregistered fixture"]
fn f_u_undercut_in_the_physics() {
    let rows: Vec<(f64, f64)> = std::thread::scope(|s| {
        let hs: Vec<_> = F_U_CASES
            .iter()
            .map(|&(g, n, _)| s.spawn(move || duel(g, 15, 15 + n)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (&(g, n, flip), (before, after)) in F_U_CASES.iter().zip(&rows) {
        println!("F-U road {g} m, {n} laps apart: before {before:.2} s after {after:.2} s");
        assert!(*before > 0.0);
        assert_eq!(*after < 0.0, flip, "{g} m, {n} laps");
    }
    // On open road, 3 laps apart gains in the band.
    let gain = rows[4].0 - rows[4].1;
    println!("F-U open road gain, 3 laps apart: {gain:.2} s");
    assert!((F_U_GAIN_BAND_S.0..=F_U_GAIN_BAND_S.1).contains(&gain));
}

/// Gain of stopping 3 laps earlier on open road [s] (contract section 10).
const F_U_GAIN_BAND_S: (f64, f64) = (1.5, 5.0);

/// Exploration: the undercut's reach by how many laps apart the stops are.
#[test]
#[ignore = "exploration"]
fn x_duel_laps_apart() {
    let cases: Vec<(f64, u32)> = [50.0, 100.0, 200.0]
        .iter()
        .flat_map(|&g| [2u32, 3, 4, 5, 6, 8].map(|n| (g, n)))
        .collect();
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = cases
            .chunks(3)
            .map(|c| {
                s.spawn(move || {
                    c.iter()
                        .map(|&(g, n)| {
                            let d = duel(g, 15, 15 + n);
                            format!("X road {g} m, {n} laps apart: before {:.2} after {:.2}", d.0, d.1)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}

/// F-H (`docs/phase-6c-hold-bound.md`): a flagged car with a car on its tail that doesn't pass.
/// Returns the leader's mean speed over the last 60 s, and its yield state then.
fn tail(start_s: f64, gap_m: f64) -> (f64, String) {
    let mut w = world();
    spawn(&mut w, start_s);
    spawn(&mut w, start_s - gap_m);
    const FLAG_FROM: u64 = 600;
    const END: u64 = FLAG_FROM + 60 * 240;
    let (mut s0, mut lap0) = (0.0, 0);
    let mut beyond = 0u32;
    while w.sim_tick() < END {
        let tick = w.sim_tick();
        if tick == END - 3600 {
            s0 = w.vehicles()[0].coord.s;
            lap0 = w.vehicles()[0].laps_completed;
        }
        let flag = (tick >= FLAG_FROM).then_some(sim_driver::BlueFlagSignal {
            passer: 1,
            episode: 1,
            issue_tick: FLAG_FROM,
            valid_tick: tick,
        });
        w.set_blue_flags(&[flag, None]).unwrap();
        w.step_sim_tick();
        beyond += u32::from(phase6b::wheels_vs_limits(w.track(), &w.vehicles()[0]).1);
    }
    let e = &w.vehicles()[0];
    let dist = f64::from(e.laps_completed - lap0) * w.track().length() + e.coord.s - s0;
    let y = w
        .driver(VehicleId(0))
        .unwrap()
        .blue_flag_status()
        .yielding;
    (
        dist / 60.0,
        format!(
            "state {:?} note {:?} cap {:?} started {} ticks beyond {beyond}",
            y.state, y.note, y.cap_speed, y.counters.episodes_started
        ),
    )
}

/// F-H: the leader gets its pace back with the flag alive and the car still behind it.
#[test]
#[ignore = "preregistered fixture"]
fn f_h_hold_with_a_car_on_the_tail() {
    let cases = [(3400.0, 15.0), (3400.0, 25.0), (600.0, 15.0), (1500.0, 15.0)];
    let rows: Vec<(f64, f64, f64, String)> = std::thread::scope(|s| {
        let hs: Vec<_> = cases
            .iter()
            .map(|&(a, g)| {
                s.spawn(move || {
                    let (v, st) = tail(a, g);
                    (a, g, v, st)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut worst = f64::INFINITY;
    for (a, g, v, st) in rows {
        println!("F-H start {a} gap {g}: mean speed in the last 60 s {v:.1} m/s; {st}");
        worst = worst.min(v);
    }
    // Free running on this circuit is about 45 m/s. Before the fix the first two run at 16-18.
    assert!(worst >= 30.0, "worst {worst:.1} m/s");
}

/// Exploration: where a flagged car with a car on its tail gets trapped.
#[test]
#[ignore = "exploration"]
fn x_tail_sweep() {
    let mut cases = Vec::new();
    let mut a = 0.0;
    while a < 4100.0 {
        cases.push((a, 15.0));
        cases.push((a, 25.0));
        a += 200.0;
    }
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = cases
            .chunks(cases.len() / 10 + 1)
            .map(|c| {
                s.spawn(move || {
                    c.iter()
                        .map(|&(a, g)| {
                            let (v, st) = tail(a, g);
                            format!("X start {a} gap {g}: {v:.1} m/s; {st}")
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}
