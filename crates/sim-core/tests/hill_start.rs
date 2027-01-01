//! Road cars must pull away from rest on a climb, and the rule that does it must not reach the
//! courses that were measured without it.

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;

/// `LAUNCH_HOLD_GRADE` of `sim-driver`'s launch.
const HOLD_GRADE: f64 = 0.042;
/// `LAUNCH_RELAPSE_GRADE`. Aoyama is steeper in places, so the rule can act there after a failed
/// first release; none of the product digest races reaches that state.
const RELAPSE_GRADE: f64 = 0.030;

fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn track(id: &str) -> Track {
    load_track(assets().join(format!("tracks/{id}.track.json"))).unwrap()
}

#[test]
fn earlier_courses_stay_below_the_hold_grade() {
    for id in [
        "aoyama_ring",
        "hayakaze_speedway",
        "tsuzura_park",
        "akarimachi_street",
    ] {
        let t = track(id);
        let steepest = (0..t.length() as u32)
            .map(|s| t.frame_at(f64::from(s)).tangent.y)
            .fold(0.0f64, f64::max);
        let limit = if id == "aoyama_ring" {
            HOLD_GRADE
        } else {
            RELAPSE_GRADE
        };
        assert!(steepest < limit, "{id}: {steepest}");
    }
}

#[test]
fn road_cars_pull_away_from_rest_on_every_climb_of_yamabiko() {
    let mut specs: Vec<_> = std::fs::read_dir(assets().join("vehicles"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("road_")
        })
        .collect();
    specs.sort();
    assert_eq!(specs.len(), 17);
    let t = track("yamabiko_ridge");
    let starts: Vec<f64> = (0..t.length() as u32)
        .step_by(50)
        .map(f64::from)
        .filter(|&s| t.frame_at(s).tangent.y > 0.02)
        .collect();
    assert!(starts.len() > 20, "{}", starts.len());
    let jobs: Vec<(PathBuf, f64)> = specs
        .iter()
        .flat_map(|p| starts.iter().map(move |&s| (p.clone(), s)))
        .collect();
    let failed = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some((path, s0)) = jobs.get(i) else { break };
                let p =
                    VehicleParams::from_json_str(&std::fs::read_to_string(path).unwrap()).unwrap();
                if !pulls_away(&p, *s0) {
                    let name = path.file_name().unwrap().to_string_lossy().into_owned();
                    failed.lock().unwrap().push((name, *s0));
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        failed.is_empty(),
        "{} of {} standing starts failed: {failed:?}",
        failed.len(),
        jobs.len()
    );
}

/// One car from rest: above 3 m/s within 40 s (a weak car may need a second attempt).
fn pulls_away(p: &VehicleParams, s0: f64) -> bool {
    let mut w = World::new(track("yamabiko_ridge"));
    w.attach_field_racing_lines(std::slice::from_ref(p), RacingLine::DEFAULT_STEP_M);
    w.set_corner_mistakes_enabled(false);
    // The product's road class plans with 80 % of the grip, which also lowers the launch throttle.
    w.set_planning_grip(Some(0.8));
    let id = VehicleId(0);
    let t0 = w.racing_line().unwrap().trajectory().t_at(s0);
    w.spawn_with_driver_rolling(
        p.clone(),
        s0,
        t0,
        DriverModel {
            pace: 0.65,
            cornering_skill: 0.65,
            ..DriverModel::balanced()
        },
        sim_core::rng::driver_rng(&Rng::from_seed(0xA1), id),
        0.0,
    )
    .expect("spawn");
    (0..60 * 40).any(|_| {
        w.step_sim_tick();
        w.vehicles()[0].vehicle.state().forward_speed() > 3.0
    })
}
