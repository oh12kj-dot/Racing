//! B2-2: the full delayed all-car traffic snapshot, fed by the World.
use sim_core::{DriverModel, RacingLine, SnapshotIssue, VehicleId, World, SIM_DT};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const AI_CARS: usize = 4;

fn world(traffic_avoidance: bool, with_plain_car: bool) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let params = VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .unwrap();
    let mut world = World::new(track);
    world.set_traffic_avoidance_enabled(traffic_avoidance);
    world.attach_racing_line(RacingLine::generate(
        world.track(),
        &params,
        RacingLine::DEFAULT_STEP_M,
    ));
    for i in 0..AI_CARS {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() - 20.0 - i as f64 * 35.0);
        let t = world.racing_line().unwrap().trajectory().t_at(s);
        world
            .spawn_with_driver(
                params.clone(),
                s,
                t,
                DriverModel::balanced(),
                Rng::from_seed(77).derive(&format!("driver:{i}")),
            )
            .unwrap();
    }
    if with_plain_car {
        let s = world.track().wrap_s(world.track().start_finish_s() - 400.0);
        world.spawn(params, s, 0.0).unwrap();
    }
    world
}

/// `(s, t)` of every car as the Driver phase will see them on the next sim tick.
fn truth(world: &World) -> Vec<(u64, u64)> {
    world
        .vehicles()
        .iter()
        .map(|e| {
            (
                world.track().wrap_s(e.coord.s).to_bits(),
                e.coord.t.to_bits(),
            )
        })
        .collect()
}

#[test]
fn snapshot_is_the_exact_delayed_truth_without_the_ego() {
    for (avoidance, plain) in [(true, false), (false, false), (true, true)] {
        let mut w = world(avoidance, plain);
        let cars = w.vehicles().len();
        let delay = (DriverModel::balanced().reaction_time / SIM_DT).ceil() as u64;
        assert!(delay > 0);
        let mut history: Vec<Vec<(u64, u64)>> = Vec::new();
        for tick in 0..40u64 {
            history.push(truth(&w));
            w.step_sim_tick();
            for i in 0..AI_CARS {
                let snap = w.driver(VehicleId(i)).unwrap().traffic_snapshot();
                assert_eq!(snap.now_tick(), tick);
                if tick < delay {
                    assert_eq!(snap.issue(), Some(SnapshotIssue::SampleMissing));
                    assert!(snap.cars().is_empty());
                    continue;
                }
                assert!(snap.is_complete(), "tick {tick}: {:?}", snap.issue());
                assert_eq!(
                    (snap.ego_id(), snap.race_car_count()),
                    (i as u32, cars as u32)
                );
                assert_eq!(snap.sample_tick(), Some(tick - delay));
                assert_eq!(snap.age_ticks(), Some(delay));
                assert_eq!(snap.cars().len(), cars - 1);
                assert!(snap.cars().iter().all(|c| c.id as usize != i));
                assert!(snap.cars().windows(2).all(|w| w[0].id < w[1].id));
                let at_sample = &history[(tick - delay) as usize];
                for c in snap.cars() {
                    let (s, t) = at_sample[c.id as usize];
                    assert_eq!((c.s.to_bits(), c.t.to_bits()), (s, t), "car {}", c.id);
                    assert!(c.half_length > 0.0 && c.half_width > 0.0);
                }
            }
        }
    }
}

/// Building the snapshot must not change anything the existing pipeline outputs:
/// two identical runs (one of which also reads the snapshot every tick) agree
/// bitwise on every state, input and perception output.
///
/// Today `Driver::traffic_snapshot` takes `&self` and the snapshot has no interior
/// mutability, so the compiler already guarantees this and the test cannot fail. It is kept
/// as a guard for a future change that adds a cache or other interior mutability behind the
/// read (audit A3-3c-23).
#[test]
fn reading_the_snapshot_does_not_alter_outputs() {
    fn run(read: bool) -> u64 {
        let mut w = world(true, true);
        let mut hash = 0xcbf29ce484222325u64;
        for _ in 0..300 {
            w.step_sim_tick();
            for (i, e) in w.vehicles().iter().enumerate() {
                let mut sample =
                    format!("{:?}|{:?}|{}", e.vehicle.state(), e.coord, e.laps_completed);
                if let Some(d) = w.driver(VehicleId(i)) {
                    if read {
                        let _ = d.traffic_snapshot();
                    }
                    sample += &format!(
                        "|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
                        d.last_input(),
                        d.intent(),
                        d.plan(),
                        d.perceived(),
                        d.traffic(),
                        d.gap()
                    );
                }
                for b in sample.bytes() {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
            }
        }
        hash
    }
    assert_eq!(run(false), run(true));
}
