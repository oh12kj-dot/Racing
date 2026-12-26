//! A3.5 of `docs/stopped-car-on-track.md`: REJOIN owns the steering. While the off-track rejoin is
//! active the pass by eye ends (no latch, no way back) and the track-frame tracker writes nothing.
//!
//! A kinematic ego creeps toward a standing flagged car on the track, so the pass by eye latches;
//! then it is displaced beyond the limit, so REJOIN starts. Without the rule the pass stays latched
//! and the tracker keeps writing the steering (the FB car 15 of run 3).

mod common;

use common::*;
use sim_driver::*;
use sim_math::{DetMath, Quat, Vec3};
use sim_track::TrackCoord;
use sim_vehicle::{ControlInput, VehicleState, WheelIndex, WheelState};

fn state(yaw: f64, v: f64) -> VehicleState {
    let orientation = Quat::from_euler_yxz(yaw, 0.0, 0.0);
    let forward = orientation * Vec3::X;
    let mut wheels = [WheelState::default(); 4];
    for &w in &WheelIndex::ALL {
        wheels[w as usize].grip_usage = 0.5;
        wheels[w as usize].grounded = true;
    }
    VehicleState {
        position: Vec3::ZERO,
        orientation,
        velocity: forward * v,
        angular_velocity: Vec3::ZERO,
        wheels,
        engine_rpm: 5000.0,
        gear: 4,
        last_input: ControlInput::default(),
        aero_downforce: 0.0,
        recovered_steps: 0,
        consumables: None,
    }
}

#[test]
fn rejoin_ends_the_pass_by_eye_and_the_tracker_writes_nothing() {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);
    let mut d = Driver::new(DriverModel::balanced(), &params, driver_rng(0xA3_05, 0)).unwrap();
    let s0 = track.start_finish_s() + 40.0;
    let v = 2.0_f64;
    let hazard_s = s0 + 26.0;
    let hazards = [false, true];
    let hl = 0.5 * params.dimensions.length;
    let hw = 0.5 * params.dimensions.width;
    let (mut latched_ticks, mut rejoin_ticks, mut tracker_in_rejoin) = (0, 0, 0);
    let mut s = s0;
    for tick in 0..400usize {
        // From tick 150 the ego is displaced beyond the limit: REJOIN starts.
        let t_line = line.trajectory.t_at(track.wrap_s(s));
        let t = if tick < 150 { t_line } else { t_line + 14.0 };
        let frame = track.frame_at(s);
        let yaw = (-frame.tangent.z).datan2(frame.tangent.x) + line.trajectory.heading_offset_at(s);
        let vs = state(yaw, v);
        let neighbours = [NeighbourTruth {
            withdrawn: false,
            s: track.wrap_s(hazard_s),
            t: line.trajectory.t_at(track.wrap_s(hazard_s)),
            speed: 0.0,
            id: 1,
            s_dot: 0.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: hl,
            half_width: hw,
        }];
        let obs = DriverObservation {
            ego_center_x: 0.0,
            sim_tick: tick as u64,
            blue_flag: None,
            track: &track,
            corridor: &line.corridor,
            trajectory: &line.trajectory,
            speed_profile: &line.speed,
            state: &vs,
            coord: TrackCoord::new(track.wrap_s(s), t),
            neighbours: &neighbours,
            ego_id: 0,
            race_car_count: 2,
            target_offset_m: 0.0,
            avoidance_enabled: true,
            ego_half_length: hl,
            ego_half_width: hw,
            own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
            laps_completed: &[],
            dash: None,
            profile_family: None,
            pit: None,
            track_hazards: &hazards,
        };
        d.update(&obs);
        let (phase, wrote) = d.eye_status();
        let (rejoin_active, _) = d.rejoin_status();
        if phase == 1 && wrote && !rejoin_active {
            latched_ticks += 1;
        }
        if rejoin_active {
            rejoin_ticks += 1;
            if phase != 0 || wrote {
                tracker_in_rejoin += 1;
            }
        }
        s += v * SIM_DT;
    }
    assert!(
        latched_ticks > 20,
        "the pass by eye latches on the track: {latched_ticks}"
    );
    assert!(
        rejoin_ticks > 20,
        "REJOIN starts when displaced: {rejoin_ticks}"
    );
    assert_eq!(
        tracker_in_rejoin, 0,
        "with REJOIN active the pass is over and the tracker writes nothing"
    );
}
