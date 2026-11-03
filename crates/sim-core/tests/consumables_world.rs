//! Phase 6A-3 — World consumables configuration, the dash sensor and the per-spec
//! `ProfileFamily` cache (`docs/phase-6-tyres-fuel.md` §3.6, §3.8, §10).
//!
//! The off path (`set_consumables(None)`, the default) is covered by the whole existing suite
//! and goldens passing unchanged; `off_path_matches_default_world` below pins it directly.

use std::path::PathBuf;

use sim_core::rng::driver_rng;
use sim_core::{
    variants, ConsumablesConfig, DashReading, DriverModel, RacingLine, VehicleId, World,
    DASH_PERIOD_TICKS, SIM_DT,
};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const GRID_S: f64 = 40.0;
const SEED: u64 = 0x6A03;

fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("spec loads")
}

fn base_world() -> World {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let mut world = World::new(load_track(path).expect("track loads"));
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world
}

fn model() -> DriverModel {
    DriverModel::balanced()
}

fn spawn_solo(world: &mut World, car: usize) -> VehicleId {
    let t = world.racing_line().unwrap().trajectory().t_at(GRID_S);
    let rng = driver_rng(&Rng::from_seed(SEED), VehicleId(car));
    world
        .spawn_with_driver_rolling(params(), GRID_S, t, model(), rng, 20.0)
        .expect("spawn")
}

fn fnv(h: &mut u64, x: u64) {
    *h = (*h ^ x).wrapping_mul(0x100_0000_01b3);
}

/// One solo run; returns (digest, per-step trace of (pre-step sim_tick, truth fuel, held dash,
/// perceived dash)).
type Trace = Vec<(u64, f64, Option<DashReading>, Option<DashReading>)>;

fn run(world: &mut World, id: VehicleId, steps: u64) -> (u64, Trace) {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut trace = Vec::new();
    for _ in 0..steps {
        let pre = world.sim_tick();
        world.step_sim_tick();
        let st = world.vehicles()[id.0].vehicle.state();
        let fuel = st
            .consumables
            .as_ref()
            .and_then(|c| c.fuel_kg)
            .unwrap_or(f64::NAN);
        let dash = world.dash(id);
        let perceived = world.driver(id).unwrap().perceived_dash();
        trace.push((pre, fuel, dash, perceived));
        fnv(&mut h, st.position.x.to_bits());
        fnv(&mut h, st.position.z.to_bits());
        fnv(&mut h, st.velocity.x.to_bits());
        if let Some(c) = &st.consumables {
            fnv(&mut h, c.fuel_kg.unwrap_or(0.0).to_bits());
            for t in &c.tyres {
                fnv(&mut h, t.temp_c.to_bits());
                fnv(&mut h, t.wear.to_bits());
            }
        }
        if let Some(d) = dash {
            fnv(&mut h, d.fuel_kg.to_bits());
            fnv(&mut h, d.tyre_temp_c[0].to_bits());
            fnv(&mut h, d.tyre_temp_c[1].to_bits());
        }
    }
    (h, trace)
}

#[test]
fn off_path_matches_default_world() {
    let mut a = base_world();
    let ida = spawn_solo(&mut a, 0);
    let mut b = base_world();
    b.set_consumables(Some(ConsumablesConfig::race_default()));
    b.set_consumables(None);
    let idb = spawn_solo(&mut b, 0);
    let (ha, ta) = run(&mut a, ida, 600);
    let (hb, _) = run(&mut b, idb, 600);
    assert_eq!(ha, hb);
    assert!(ta.iter().all(|t| t.2.is_none() && t.3.is_none()));
    assert!(a.vehicles()[0].vehicle.state().consumables.is_none());
    assert!(a.dash(ida).is_none());
    assert!(a.profile_family_of(ida).is_none());
    assert_eq!(a.profile_family_count(), 0);
}

#[test]
fn solo_run_fuel_dash_quantisation_hold_and_delay() {
    let mut w = base_world();
    let cfg = ConsumablesConfig::race_default();
    w.set_consumables(Some(cfg));
    let id = spawn_solo(&mut w, 0);
    // 20 s of driving.
    let steps = 20 * DASH_PERIOD_TICKS;
    let (_, trace) = run(&mut w, id, steps);

    // Fuel decreases monotonically, strictly overall.
    assert!(
        trace.windows(2).all(|p| p[1].1 <= p[0].1),
        "fuel never rises"
    );
    assert!(trace[0].1 < cfg.start_fuel_kg.unwrap() + 1e-12);
    assert!(trace.last().unwrap().1 < trace[0].1, "fuel is burnt");

    // The dash exists from the first step (a fresh car is sampled at once), is quantised
    // (1 C / 0.5 kg) and is held: it changes only on steps whose pre-step tick is a sample tick.
    assert!(trace.iter().all(|t| t.2.is_some()));
    let mut changed_at_non_sample = 0;
    let mut changes = 0;
    for p in trace.windows(2) {
        let (prev, cur) = (p[0].2.unwrap(), p[1].2.unwrap());
        if prev != cur {
            changes += 1;
            if p[1].0 % DASH_PERIOD_TICKS != 0 {
                changed_at_non_sample += 1;
            }
        }
    }
    assert_eq!(changed_at_non_sample, 0, "dash held between 1 Hz samples");
    assert!(
        changes >= 5,
        "dash does update at 1 Hz (changes: {changes})"
    );
    for t in &trace {
        let d = t.2.unwrap();
        assert_eq!(d.compound_id, cfg.compound_id);
        assert_eq!(d.fuel_kg, (d.fuel_kg * 2.0).round() / 2.0, "0.5 kg steps");
        for c in d.tyre_temp_c {
            assert_eq!(c, c.round(), "1 C steps");
            assert!(c > 0.0 && c < 200.0);
        }
        assert_eq!(d.stint_laps, 0);
    }
    // Sampled from truth: at a sample tick the dash fuel is within half a step of the
    // pre-step truth.
    for (k, t) in trace.iter().enumerate().skip(1) {
        if t.0 % DASH_PERIOD_TICKS == 0 {
            let truth_pre = trace[k - 1].1;
            let d = t.2.unwrap();
            assert!(
                (d.fuel_kg - truth_pre).abs() <= 0.25 + 1e-9,
                "dash {} vs truth {truth_pre}",
                d.fuel_kg
            );
        }
    }

    // The Driver sees it through its perception delay: nothing for `delay` ticks, then the
    // held reading from exactly `delay` ticks earlier.
    let delay = (model().reaction_time / SIM_DT).ceil() as usize;
    assert!(delay > 0);
    for (k, t) in trace.iter().enumerate() {
        if k < delay {
            assert_eq!(t.3, None, "step {k}: delay buffer still filling");
        } else {
            assert_eq!(t.3, trace[k - delay].2, "step {k}");
        }
    }
}

#[test]
fn consumables_on_is_deterministic() {
    let digest = || {
        let mut w = base_world();
        w.set_consumables(Some(ConsumablesConfig::race_default()));
        let id = spawn_solo(&mut w, 0);
        run(&mut w, id, 10 * DASH_PERIOD_TICKS).0
    };
    assert_eq!(digest(), digest());
}

#[test]
fn profile_family_is_cached_once_per_spec() {
    let mut w = base_world();
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    let a0 = spawn_solo(&mut w, 0);
    let a1 = {
        let t = w.racing_line().unwrap().trajectory().t_at(GRID_S);
        let rng = driver_rng(&Rng::from_seed(SEED), VehicleId(1));
        w.spawn_with_driver(params(), GRID_S + 30.0, t, model(), rng)
            .unwrap()
    };
    assert_eq!(
        w.profile_family_count(),
        1,
        "two cars of one spec share one family"
    );
    let f0 = w.profile_family_of(a0).unwrap();
    let f1 = w.profile_family_of(a1).unwrap();
    assert!(std::ptr::eq(f0, f1));

    // The (1.00, m_dry) node is bitwise the reference profile (the family reuses the line's
    // step), so v_family <= v_ref pointwise and T-AI-04 against the reference still holds.
    let line = w.racing_line().unwrap();
    let m_dry = params().mass.total_kg;
    for k in 0..400 {
        let s = k as f64 * 13.7;
        assert_eq!(
            f0.v_at(s, 1.0, m_dry).to_bits(),
            line.speed_profile().v_at(s).to_bits()
        );
        assert!(f0.v_at(s, 0.9, m_dry + 35.0) <= line.speed_profile().v_at(s));
    }
}

#[test]
fn profile_family_per_spec_with_mixed_field() {
    let mut w = base_world();
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    let mut ids = Vec::new();
    for (car, variant) in [0usize, 1, 0, 1].into_iter().enumerate() {
        let p = variants::variant_params(variant);
        let t = w
            .racing_line_of(VehicleId(0))
            .map_or(0.0, |l| l.trajectory().t_at(GRID_S));
        let rng = driver_rng(&Rng::from_seed(SEED), VehicleId(car));
        ids.push(
            w.spawn_with_driver(p, GRID_S + 40.0 * car as f64, t, model(), rng)
                .unwrap(),
        );
    }
    assert_eq!(w.profile_family_count(), 2);
    let f = |i: usize| w.profile_family_of(ids[i]).unwrap();
    assert!(std::ptr::eq(f(0), f(2)));
    assert!(std::ptr::eq(f(1), f(3)));
    assert!(!std::ptr::eq(f(0), f(1)));
}
