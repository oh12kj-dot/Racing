//! No-signal bitwise guard for the B2-1 planner/path layer.
//!
//! Drives a [`Driver`] through scripted kinematic scenarios (scenario offsets that
//! change while a transition is incomplete, spawn capture, and a slower car ahead
//! that makes Avoidance run) and folds every output bit into a digest. The expected
//! digests were recorded from the unmodified HEAD (before the owner-aware lateral
//! path existed), so equality shows that with no blue-flag maneuver active every
//! Driver output stays bitwise identical to HEAD.

use sim_math::DetMath;
mod common;

use common::*;
use sim_driver::*;
use sim_math::{Quat, Vec3};
use sim_track::TrackCoord;
use sim_vehicle::{ControlInput, VehicleState, WheelIndex, WheelState};

struct Fnv(u64);
impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn put(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn f(&mut self, x: f64) {
        self.put(x.to_bits());
    }
}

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

struct Run {
    digest: u64,
    offset_ticks: usize,
    avoiding_ticks: usize,
    lateral_target_ticks: usize,
}

/// `script(tick)` is the scenario offset; `lateral_error` displaces the spawn;
/// `lead` optionally places a slower car `(gap_m, speed)` ahead in the reference lane.
fn run(
    seed: u64,
    ticks: usize,
    lateral_error: f64,
    script: impl Fn(usize) -> f64,
    lead: Option<(f64, f64)>,
) -> Run {
    run_h(seed, ticks, lateral_error, script, lead, &[])
}

/// [`run`] with the track hazard flags of the observation (`docs/stopped-car-on-track.md`).
fn run_h(
    seed: u64,
    ticks: usize,
    lateral_error: f64,
    script: impl Fn(usize) -> f64,
    lead: Option<(f64, f64)>,
    hazards: &[bool],
) -> Run {
    let track = track();
    let params = params();
    let line = Line::build(&track, &params);
    let mut d = Driver::new(DriverModel::balanced(), &params, driver_rng(seed, 0)).unwrap();
    let mut h = Fnv::new();
    let (mut offset_ticks, mut avoiding_ticks, mut lateral_target_ticks) = (0, 0, 0);
    let s0 = track.start_finish_s() + 40.0;
    let mut s = s0;
    let mut v = 5.0_f64;
    let mut t = line.trajectory.t_at(s) + lateral_error;
    let mut lead_s = lead.map(|(gap, _)| s0 + gap);
    let dt = SIM_DT;
    let delay = (d.model().reaction_time / SIM_DT).ceil().max(0.0) as u64;
    let mut snapshot_ticks = 0usize;
    for tick in 0..ticks {
        let frame = track.frame_at(s);
        let yaw = (-frame.tangent.z).datan2(frame.tangent.x) + line.trajectory.heading_offset_at(s);
        let vs = state(yaw, v);
        let mut neighbours = Vec::new();
        if let (Some(ls), Some((_, lv))) = (lead_s, lead) {
            neighbours.push(NeighbourTruth {
                withdrawn: false,
                s: track.wrap_s(ls),
                t: line.trajectory.t_at(track.wrap_s(ls)),
                speed: lv,
                id: 1,
                s_dot: lv,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: 0.5 * params.dimensions.length,
                half_width: 0.5 * params.dimensions.width,
            });
        }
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
            race_car_count: 1 + neighbours.len() as u32,
            target_offset_m: script(tick),
            avoidance_enabled: true,
            ego_half_length: 0.5 * params.dimensions.length,
            ego_half_width: 0.5 * params.dimensions.width,
            own_aero_wake: sim_vehicle::AeroWake::NEUTRAL,
            laps_completed: &[],
            dash: None,
            profile_family: None,
            pit: None,
            track_hazards: hazards,
        };
        let out = d.update(&obs);
        assert_eq!(
            d.rejoin_status(),
            (false, 0),
            "tick {tick}: the harness stays inside the limits"
        );
        // The full delayed snapshot (B2-2) is built every tick without touching any
        // hashed output: it is complete from `delay` ticks on and exactly that old.
        let snap = d.traffic_snapshot();
        if (tick as u64) < delay {
            assert_eq!(snap.issue(), Some(SnapshotIssue::SampleMissing));
        } else {
            assert!(snap.is_complete(), "tick {tick}: {:?}", snap.issue());
            assert_eq!(snap.sample_tick(), Some(tick as u64 - delay));
            assert_eq!(snap.cars().len(), usize::from(lead.is_some()));
            snapshot_ticks += 1;
        }
        for x in [out.steer, out.throttle, out.brake, out.clutch] {
            h.f(x);
        }
        h.put(out.gear as u64);
        h.put(u64::from(out.drs));
        let plan = *d.plan();
        for x in [plan.t_target, plan.v_target, plan.lookahead_m, plan.aim_s] {
            h.f(x);
        }
        match plan.offset {
            Some(po) => {
                offset_ticks += 1;
                h.put(1);
                for x in [
                    po.path.start_s,
                    po.path.start_offset,
                    po.path.target,
                    po.path.l_trans,
                    po.aim_t,
                ] {
                    h.f(x);
                }
            }
            None => h.put(0),
        }
        let intent = *d.intent();
        h.put(intent.mode as u64);
        // The engagement weight of the removed intent field (always 0.0 when nothing is
        // followed): hashed as a constant so the solo digests stay comparable to HEAD.
        h.f(0.0);
        if intent.avoidance.is_some() {
            avoiding_ticks += 1;
        }
        if intent.avoidance.and_then(|a| a.lateral_target).is_some() {
            lateral_target_ticks += 1;
        }
        // Kinematic plant: follow the planned speed and lateral target.
        let dv = (plan.v_target - v).clamp(-8.0 * dt, 4.0 * dt);
        v = (v + dv).clamp(1.0, 5.0);
        s += v * dt;
        t += (plan.t_target - t) * 0.1;
        if let (Some(ls), Some((_, lv))) = (&mut lead_s, lead) {
            *ls += lv * dt;
        }
    }
    assert_eq!(snapshot_ticks as u64, ticks as u64 - delay);
    Run {
        digest: h.0,
        offset_ticks,
        avoiding_ticks,
        lateral_target_ticks,
    }
}

// Digests recorded from the unmodified HEAD.
const GOLDEN_SCENARIO: u64 = 0x76c0_8920_a58a_c964; // re-frozen 2026-11-13: plan B libm (+B4); was 0xe107_d2e6_e309_02cc
                                                    // Re-frozen for REJOIN-1: the spawn error is 3.0 m (4.0 m put the centre beyond the limit and
                                                    // started the rejoin in this kinematic harness); previous 0x2e8b_b6ad_0c83_64ce.
const GOLDEN_CAPTURE: u64 = 0x003b_156c_716e_1da9; // re-frozen 2026-11-13: plan B libm (+B4); was 0x6c80_5189_cc9b_b896
                                                   // Re-frozen 2026-10-26 (controller redesign): the throttle law (`docs/controller-throttle-law.md`)
                                                   // changes the pedal bits when a lead car holds `v_target` near `v` (old 0x4962_3099_6160_40ea;
                                                   // with the old throttle law restored the old digest is reproduced).
                                                   // Re-frozen for the F-1 lead-deceleration and Commit span fixes; previous 0xad6c_69b4_9566_ac2d.
                                                   // Re-frozen for the Avoidance latch release (car entirely behind); previous 0xeee7_627d_153d_2dc1.
                                                   // Re-frozen for ADR-0011 S2 (one perception channel and one longitudinal law; Avoidance
                                                   // without a speed rule); previous 0x5191_e80f_9320_7c3d. The two solo digests above are
                                                   // unchanged: with no car in path the Driver output is bitwise the free-air output.
                                                   // Re-frozen for P5-A side clearance (two cars: the stopped car is a lateral keep-out while
                                                   // alongside); previous 0xe8ff_07a8_52fc_2b2a. The solo digests are unchanged.
                                                   // Re-frozen for Phase 5 Amendment 5 §2(ii)/§3 (a side-clamped Scenario target is limit-bounded
                                                   // and its transition re-targeted; the old digest returns with both bypassed); previous
                                                   // 0x9446_86d1_f2c1_b5d6.
const GOLDEN_AVOIDANCE: u64 = 0xe1d3_d3ea_4b77_4214; // re-frozen 2026-11-13: plan B libm (+B4); was 0xd4c0_442d_d72c_f701

#[test]
fn no_signal_scenario_offsets_match_head() {
    let r = run(
        0xB2_01,
        2400,
        0.0,
        |tick| match tick {
            0..=119 => 0.0,
            120..=199 => 2.4,
            // Changes while the previous transition is still incomplete.
            200..=699 => -1.8,
            700..=1399 => 0.0,
            _ => 3.0,
        },
        None,
    );
    println!(
        "scenario digest={:#018x} offsets={}",
        r.digest, r.offset_ticks
    );
    assert!(r.offset_ticks > 500, "offset path must be exercised");
    assert_eq!(r.digest, GOLDEN_SCENARIO);
}

#[test]
fn no_signal_spawn_capture_matches_head() {
    // 3.0 m (above the 2.5 m capture threshold): at 4.0 m the spawn put the centre beyond the
    // left limit, which starts REJOIN-1 in this kinematic harness.
    let r = run(0xB2_02, 1800, 3.0, |_| 0.0, None);
    println!(
        "capture digest={:#018x} offsets={}",
        r.digest, r.offset_ticks
    );
    assert!(r.offset_ticks > 100, "capture path must be exercised");
    assert_eq!(r.digest, GOLDEN_CAPTURE);
}

#[test]
fn no_signal_avoidance_matches_head() {
    let r = run(
        0xB2_03,
        2400,
        0.0,
        |tick| if tick < 100 { 0.0 } else { -2.2 },
        Some((90.0, 0.0)),
    );
    println!(
        "avoidance digest={:#018x} offsets={} avoiding={} lateral_target={}",
        r.digest, r.offset_ticks, r.avoiding_ticks, r.lateral_target_ticks
    );
    assert!(r.offset_ticks > 0);
    assert_eq!(r.digest, GOLDEN_AVOIDANCE);
}

/// A hazard slice with nothing flagged is the empty slice: every output bit is the same
/// (`docs/stopped-car-on-track.md` 6.1 (e)). The flag of the stopped car (id 1) is not: the
/// ego treats it as a known hazard and the run differs.
#[test]
fn an_unflagged_hazard_slice_changes_nothing_and_a_flag_does() {
    let scenario = |hazards: &[bool]| {
        run_h(
            0xB2_03,
            2400,
            0.0,
            |tick| if tick < 100 { 0.0 } else { -2.2 },
            Some((90.0, 0.0)),
            hazards,
        )
    };
    assert_eq!(scenario(&[false, false]).digest, GOLDEN_AVOIDANCE);
    assert_eq!(scenario(&[false]).digest, GOLDEN_AVOIDANCE);
    let flagged = scenario(&[false, true]);
    assert_ne!(
        flagged.digest, GOLDEN_AVOIDANCE,
        "the flag changes the drive"
    );
    println!(
        "flagged: avoiding={} lateral_target={}",
        flagged.avoiding_ticks, flagged.lateral_target_ticks
    );
}
