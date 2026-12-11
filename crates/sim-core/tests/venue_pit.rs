#[path = "phase6b/mod.rs"]
mod phase6b;

use phase6b::{fixture_rules, pit_def, PitWiring};
use sim_core::{
    rng::driver_rng, variants::variant_params, venue_wall::VenueWalls, ConsumablesConfig,
    DriverModel, RacingLine, VehicleId, World,
};
use sim_math::{Quat, Rng, Vec3};
use sim_race::{PitPlan, StopOutcome};
use sim_track::{venue::VenueSpec, Track};
use sim_vehicle::contact::ChassisMotion;

const SOURCE: &str = include_str!("../../../assets/tracks/aoyama_ring.venue.json");

fn track() -> Track {
    let def = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    Track::build(&def).unwrap()
}

#[test]
fn divider_rebounds_from_both_sides_across_start_finish() {
    let track = track();
    let strips = VenueSpec::from_json(SOURCE).unwrap().bake(&track).unwrap();
    let walls = VenueWalls::new(&strips);
    for s in [3790.0, track.length() - 0.1, 0.0, 0.1, 150.0] {
        let frame = track.ground_frame_at(s);
        let positive = frame.lateral.xz().normalize();
        let outward = Vec3::new(positive.x, 0.0, positive.y);
        let wall = frame.position + frame.lateral * (frame.width_left + 2.25);
        for side in [-1.0, 1.0] {
            let n = outward * side;
            let hit = walls
                .first_impact(ChassisMotion {
                    position: wall + Vec3::Y * 0.55 + n * 3.5,
                    velocity: -n * 16.0,
                    orientation: Quat::default(),
                    angular_velocity: Vec3::ZERO,
                    mass: 1300.0,
                    inverse_inertia: Vec3::new(0.001, 0.0005, 0.0006),
                    half_extents: Vec3::new(1.0, 0.45, 1.0),
                    box_offset: Vec3::ZERO,
                    dt: 0.25,
                })
                .unwrap_or_else(|| panic!("missed divider at s={s}, side={side}"));
            assert!(hit.inward.dot(n) > 0.95, "wrong face at {s}: {hit:?}");
        }
    }
}

fn make_world(enabled: bool) -> (World, PitWiring) {
    let mut w = World::new(track());
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(ConsumablesConfig::race_default()));
    let pit = pit_def();
    let spec = variant_params(0);
    w.enable_pit_lane(pit, std::slice::from_ref(&spec));
    let mut source: serde_json::Value = serde_json::from_str(SOURCE).unwrap();
    if !enabled {
        // Keep the prior hairpin/run-off geometry and all prior wheel surfaces.
        source["barriers"]
            .as_array_mut()
            .unwrap()
            .retain(|b| b["id"] == "hairpin_outside" || b["id"] == "fast_left_outside");
    }
    w.configure_venue_walls(Some(&source.to_string())).unwrap();
    // Start near the pit-call checkpoint, already up to speed.
    let s = 3260.0;
    let t = w
        .racing_line_of_spec(&spec.name)
        .unwrap()
        .trajectory()
        .t_at(s);
    let id = VehicleId(0);
    let rng = driver_rng(&Rng::from_seed(0x6B00_0001), id);
    w.spawn_with_driver_rolling(spec, s, t, DriverModel::balanced(), rng, 30.0)
        .unwrap();
    let mut rules = fixture_rules();
    rules.min_stationary_s = 3.0;
    let wiring = PitWiring::new(
        &w,
        pit,
        rules,
        PitPlan {
            stop_lap: vec![0],
            tyre_time_s: vec![3.0],
            box_index: vec![23], // on the far side of start/finish
        },
    );
    (w, wiring)
}

#[test]
fn pit_in_service_and_merge_match_the_same_stop_without_straight_barriers() {
    let (mut open, mut p0) = make_world(false);
    let (mut boxed, mut p1) = make_world(true);
    let pit = pit_def();
    let length = boxed.track().length();
    let mut saw_call = false;
    let mut saw_lane = false;
    let mut saw_wrap = false;
    let mut saw_service = false;
    let mut previous = boxed.vehicles()[0].coord.s;
    for _ in 0..9500 {
        p0.update(&mut open, Some(0), &|_| false);
        p1.update(&mut boxed, Some(0), &|_| false);
        open.step_sim_tick();
        boxed.step_sim_tick();
        let a = &open.vehicles()[0];
        let b = &boxed.vehicles()[0];
        // Any phantom wall or loss of existing pit grip changes the trace.
        assert_eq!(
            a.vehicle.state().position,
            b.vehicle.state().position,
            "diverged at tick {} s={:.2}, t={:.2}",
            boxed.sim_tick(),
            a.coord.s,
            a.coord.t
        );
        assert_eq!(a.vehicle.state().velocity, b.vehicle.state().velocity);
        assert_eq!(b.vehicle.state().recovered_steps, 0);
        let c = p1.ctl.is_called(0);
        saw_call |= c;
        saw_lane |=
            c && pit.in_limit_zone(b.coord.s, length) && (b.coord.t - pit.lane_t).abs() < 2.0;
        saw_wrap |= c && previous > 4100.0 && b.coord.s < 40.0;
        saw_service |= b.vehicle.services_done() > 0;
        previous = b.coord.s;
        if saw_service && b.coord.s > pit.exit_end_s && b.coord.s < 940.0 && !c {
            assert!(matches!(
                p1.ctl.outcome(0),
                Some(StopOutcome::Served | StopOutcome::ServedOffMark)
            ));
            assert!(
                saw_call && saw_lane && saw_wrap,
                "{saw_call} {saw_lane} {saw_wrap}"
            );
            return;
        }
    }
    panic!("stop incomplete: call={saw_call}, lane={saw_lane}, wrap={saw_wrap}, service={saw_service}, outcome={:?}",p1.ctl.outcome(0));
}
