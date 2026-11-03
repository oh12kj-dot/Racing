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

/// Solo run length [s]. Deliberately short (about one lap): the tyre model's `eta_heat` and
/// `k_wear` are still the uncalibrated placeholders (6A-5), and beyond ~2 laps the car
/// overheats and wears out of the belief's reach. The same off-track happens with the belief
/// disabled, earlier (checked while writing this test).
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
