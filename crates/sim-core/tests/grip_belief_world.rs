//! Phase 6A-4 — the driver's grip/mass belief in a closed-loop solo run with consumables on
//! (`docs/phase-6-tyres-fuel.md` §3.6). Cold tyres give `g_plan < 1`, it rises as they warm,
//! the car stays on track, and the run is deterministic.

use std::path::PathBuf;

use sim_core::rng::driver_rng;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const GRID_S: f64 = 40.0;
const SEED: u64 = 0x6A04;

fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("spec loads")
}

fn world_with(cfg: Option<ConsumablesConfig>) -> (World, VehicleId) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let mut world = World::new(load_track(path).expect("track loads"));
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world.set_consumables(cfg);
    let t = world.racing_line().unwrap().trajectory().t_at(GRID_S);
    let rng = driver_rng(&Rng::from_seed(SEED), VehicleId(0));
    let id = world
        .spawn_with_driver_rolling(params(), GRID_S, t, DriverModel::balanced(), rng, 20.0)
        .expect("spawn");
    (world, id)
}

fn cold_config() -> ConsumablesConfig {
    ConsumablesConfig {
        start_tyre_temp_c: 35.0,
        ..ConsumablesConfig::race_default()
    }
}

/// Solo run length [s]. Deliberately short (about one lap): when this test was written the tyre
/// model's `eta_heat` and `k_wear` were still the uncalibrated placeholders (6A-5), and beyond
/// ~2 laps the car overheated and wore out of the belief's reach (the same off-track happened
/// with the belief disabled, earlier). Both have been calibrated since
/// (`docs/phase-6-tyres-fuel.md`); the length is kept as registered.
const SOLO_SECONDS: u64 = 100;

struct Sample {
    g_plan: Option<f64>,
    m_plan: Option<f64>,
    truth_min_t: f64,
    on_track: bool,
}

/// Runs `seconds` of simulation; one sample per second plus a digest of the whole trajectory.
fn run(cfg: Option<ConsumablesConfig>, seconds: u64) -> (Vec<Sample>, u64, u64) {
    let (mut w, id) = world_with(cfg);
    let mut samples = Vec::new();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut off_track_ticks = 0u64;
    for k in 0..seconds * 60 {
        w.step_sim_tick();
        let e = &w.vehicles()[id.0];
        let st = e.vehicle.state();
        let on = w.track().is_within_limits(e.coord);
        if !on {
            off_track_ticks += 1;
        }
        for x in [st.position.x, st.position.z, st.velocity.x] {
            h = (h ^ x.to_bits()).wrapping_mul(0x100_0000_01b3);
        }
        if let Some(g) = w.driver(id).unwrap().perceived_grip() {
            h = (h ^ g.to_bits()).wrapping_mul(0x100_0000_01b3);
        }
        if k % 60 == 59 {
            let d = w.driver(id).unwrap();
            let truth_min_t = st.consumables.as_ref().map_or(f64::NAN, |c| {
                c.tyres.iter().map(|t| t.temp_c).fold(f64::MAX, f64::min)
            });
            samples.push(Sample {
                g_plan: d.perceived_grip(),
                m_plan: d.perceived_mass(),
                truth_min_t,
                on_track: on,
            });
        }
    }
    (samples, h, off_track_ticks)
}

#[test]
fn cold_tyres_give_a_low_g_plan_that_rises_as_they_warm_and_the_car_stays_on_track() {
    let (s, _, off) = run(Some(cold_config()), SOLO_SECONDS);
    // The belief exists once the delayed dash has arrived.
    let g: Vec<f64> = s.iter().filter_map(|x| x.g_plan).collect();
    assert!(
        g.len() > 80,
        "belief formed on {} of {} samples",
        g.len(),
        s.len()
    );
    assert!(g.iter().all(|g| (0.60..=1.00).contains(g)), "bounds");
    // Cold start: clearly below the nominal 0.99.
    let early = g[..5].iter().sum::<f64>() / 5.0;
    assert!(early < 0.93, "cold tyres: g_plan {early}");
    // It rises as the tyres warm and, once they sit in the window, approaches 0.99.
    let late = g[g.len() - 30..].iter().sum::<f64>() / 30.0;
    assert!(late > early + 0.04, "early {early} late {late}");
    assert!(late <= 0.99 + 1e-9);
    let t_first = s.first().unwrap().truth_min_t;
    let t_last = s.last().unwrap().truth_min_t;
    assert!(
        t_last > t_first + 10.0,
        "tyres warm up: {t_first} -> {t_last}"
    );
    // Perceived mass = dry + the dash fuel (70 kg minus burn): above dry, below dry + 70.
    let m_dry = params().mass.total_kg;
    for x in s.iter().filter(|x| x.g_plan.is_some()) {
        let m = x.m_plan.expect("mass with the belief");
        assert!(m > m_dry + 55.0 && m <= m_dry + 70.0 + 1e-9, "m_plan {m}");
    }
    // The car stays on the track, the whole run.
    assert_eq!(off, 0, "off-track ticks");
    assert!(s.iter().all(|x| x.on_track));
}

#[test]
fn belief_is_absent_with_consumables_off_and_the_run_is_deterministic() {
    let (s, _, _) = run(None, 20);
    assert!(s.iter().all(|x| x.g_plan.is_none() && x.m_plan.is_none()));
    let a = run(Some(cold_config()), 60);
    let b = run(Some(cold_config()), 60);
    assert_eq!(a.1, b.1, "same seed, same trajectory and belief");
}

#[test]
fn config_without_tyres_or_fuel_equals_consumables_off_and_models_switch_independently() {
    let none = ConsumablesConfig {
        compound: None,
        start_fuel_kg: None,
        ..ConsumablesConfig::race_default()
    };
    let off = run(None, 30);
    let empty = run(Some(none), 30);
    assert_eq!(off.1, empty.1, "Some(config) with both models off == off");
    assert!(empty.0.iter().all(|x| x.g_plan.is_none()));

    let fuel_only = ConsumablesConfig {
        compound: None,
        ..ConsumablesConfig::race_default()
    };
    let tyre_only = ConsumablesConfig {
        start_fuel_kg: None,
        ..ConsumablesConfig::race_default()
    };
    let (mut w, id) = world_with(Some(fuel_only));
    for _ in 0..60 * 20 {
        w.step_sim_tick();
    }
    let c = w.vehicles()[id.0].vehicle.state().consumables.unwrap();
    assert!(c.fuel_kg.unwrap() < 70.0, "fuel burns");
    assert!(w.vehicles()[id.0].vehicle.compound().is_none());
    let (mut w, id) = world_with(Some(tyre_only));
    for _ in 0..60 * 20 {
        w.step_sim_tick();
    }
    let c = w.vehicles()[id.0].vehicle.state().consumables.unwrap();
    assert!(c.fuel_kg.is_none(), "no fuel model");
    assert!(w.vehicles()[id.0].vehicle.compound().is_some());
}

/// Result of the S1 solo run (three laps, balanced driver).
struct S1 {
    events: [u32; 3],
    cfeel_mean: [f64; 3],
    cfeel_min: f64,
    off_ticks: [u32; 3],
    ticks: [u32; 3],
    beta_deg: Vec<f64>,
}

/// Amendment 2 (§12) S1 run: solo balanced driver, seed 0x6A05, laps 1-3 from the rolling start.
fn s1_run(cfg: ConsumablesConfig) -> S1 {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let mut w = World::new(load_track(path).expect("track loads"));
    let line = RacingLine::generate(w.track(), &params(), RacingLine::DEFAULT_STEP_M);
    w.attach_racing_line(line);
    w.set_consumables(Some(cfg));
    let t = w.racing_line().unwrap().trajectory().t_at(GRID_S);
    let rng = driver_rng(&Rng::from_seed(0x6A05), VehicleId(0));
    let id = w
        .spawn_with_driver_rolling(params(), GRID_S, t, DriverModel::balanced(), rng, 20.0)
        .expect("spawn");
    let mut out = S1 {
        events: [0; 3],
        cfeel_mean: [0.0; 3],
        cfeel_min: f64::MAX,
        off_ticks: [0; 3],
        ticks: [0; 3],
        beta_deg: Vec::new(),
    };
    let mut prev_events = 0;
    let start_laps = w.vehicles()[id.0].laps_completed;
    for _ in 0..60 * 400 {
        let lap = (w.vehicles()[id.0].laps_completed - start_laps) as usize;
        if lap >= 3 {
            break;
        }
        w.step_sim_tick();
        let d = w.driver(id).unwrap();
        let ev = d.slide_events();
        out.events[lap] += ev - prev_events;
        prev_events = ev;
        out.cfeel_mean[lap] += d.grip_feel();
        out.cfeel_min = out.cfeel_min.min(d.grip_feel());
        out.ticks[lap] += 1;
        // Perceived |beta| (the quantity the detector reads).
        out.beta_deg.push(d.perceived().sideslip.abs().to_degrees());
        out.off_ticks[lap] += u32::from(!w.track().is_within_limits(w.vehicles()[id.0].coord));
    }
    assert!(
        out.ticks.iter().all(|&n| n > 0),
        "3 laps completed: {:?}",
        out.ticks
    );
    for k in 0..3 {
        out.cfeel_mean[k] /= f64::from(out.ticks[k]);
    }
    out
}

fn s1_report(label: &str, r: &S1) {
    let mut b = r.beta_deg.clone();
    b.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let q = |f: f64| b[((b.len() - 1) as f64 * f) as usize];
    println!(
        "{label}: events/lap {:?} lap-mean c_feel {:?} min c_feel {:.4} off-track ticks {:?} ticks/lap {:?} |beta| p50 {:.2} p90 {:.2} p99 {:.2} max {:.2} deg",
        r.events, r.cfeel_mean, r.cfeel_min, r.off_ticks, r.ticks, q(0.5), q(0.9), q(0.99), q(1.0)
    );
}

/// The constant-grip compound of §12: no slip heating, no flex heating, no wear, `T_env = T0 = 90 C`,
/// so the true grip factor is exactly `f_w(start_wear)` for the whole run. Fuel off (as in the
/// `diag-slide-const-grip` evidence).
fn const_grip_config(start_wear: f64) -> ConsumablesConfig {
    let base = ConsumablesConfig::race_default();
    let mut c = base.compound.expect("tyre model on");
    c.eta_heat = 0.0;
    c.c_flex = 0.0;
    c.k_wear_per_j = 0.0;
    c.t_env_c = 90.0;
    ConsumablesConfig {
        compound: Some(c),
        start_fuel_kg: None,
        start_tyre_temp_c: 90.0,
        start_tyre_wear: start_wear,
        ..base
    }
}

/// Amendment 2 S1-neg (before calibration): constant-grip compound, new tyres (g = 1) ->
/// at most one slide event per lap, lap-mean `c_feel` >= 0.98 each lap, 0 off-track.
#[test]
#[ignore = "Amendment 2 S1-neg instrument; run with --ignored --nocapture"]
fn s1_neg_constant_grip_new_tyres_give_few_slide_events() {
    let r = s1_run(const_grip_config(0.0));
    s1_report("S1-neg", &r);
    assert!(
        r.events.iter().all(|&e| e <= 1),
        "events/lap {:?}",
        r.events
    );
    assert!(
        r.cfeel_mean.iter().all(|&m| m >= 0.98),
        "{:?}",
        r.cfeel_mean
    );
    assert!(r.off_ticks.iter().all(|&n| n == 0), "{:?}", r.off_ticks);
}

/// Amendment 2 S1-pos: start wear 1.0 (true g = f_w(1.0) = 0.82, belief g_prior = 1.0) -> at least
/// 3 events over laps 1-3 and min `c_feel` <= 0.97. Off-track is allowed (and printed).
#[test]
#[ignore = "Amendment 2 S1-pos instrument; run with --ignored --nocapture"]
fn s1_pos_constant_grip_worn_tyres_are_felt() {
    let r = s1_run(const_grip_config(1.0));
    s1_report("S1-pos", &r);
    assert!(
        r.events.iter().sum::<u32>() >= 3,
        "events/lap {:?}",
        r.events
    );
    assert!(r.cfeel_min <= 0.97, "min c_feel {}", r.cfeel_min);
}

/// Original S1 re-run after calibration (Amendment 2): tyres started in the window (90 C), no wear,
/// calibrated compound -> the S1-neg limits.
#[test]
#[ignore = "S1 re-run after the Amendment 2 calibration (calibrated since, docs/phase-6-tyres-fuel.md); not run by CI, run by hand with --ignored --nocapture"]
fn s1_in_window_tyres_give_few_slide_events_and_a_calm_c_feel() {
    let cfg = ConsumablesConfig {
        start_tyre_temp_c: 90.0,
        ..ConsumablesConfig::race_default()
    };
    let r = s1_run(cfg);
    s1_report("S1", &r);
    assert!(
        r.events.iter().all(|&e| e <= 1),
        "events/lap {:?}",
        r.events
    );
    assert!(
        r.cfeel_mean.iter().all(|&m| m >= 0.98),
        "{:?}",
        r.cfeel_mean
    );
    assert!(r.off_ticks.iter().all(|&n| n == 0), "{:?}", r.off_ticks);
}
