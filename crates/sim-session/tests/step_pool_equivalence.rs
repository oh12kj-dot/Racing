//! A3-3ab-08: the Driver phase and the vehicle step run on a `StepPool` give the same bits as
//! the serial World. Two product-preset sessions (the shipped GT3 field, 24 cars), one serial and
//! one on a pool of 4 threads, run the countdown and the launch; every car's control input and
//! state (position, orientation, velocity, angular velocity, rpm, gear) must be bit-identical
//! after every step. Short on purpose (fast suite): the launch is where all 24 Drivers interact.

use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::sync::Arc;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const CAR: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

/// 120 countdown ticks and 4 s of racing.
const TICKS: u32 = 120 + 240;
const STEP: u32 = 20;

fn bits(race: &RaceSession) -> Vec<u64> {
    let world = race.world();
    let mut out = Vec::new();
    for (entry, input) in world.vehicles().iter().zip(world.last_tick_inputs()) {
        let s = entry.vehicle.state();
        for v in [s.position, s.velocity, s.angular_velocity] {
            out.extend([v.x, v.y, v.z].map(f64::to_bits));
        }
        let q = s.orientation;
        out.extend([q.x, q.y, q.z, q.w].map(f64::to_bits));
        out.push(s.engine_rpm.to_bits());
        out.push(s.gear as u64);
        out.extend([input.steer, input.throttle, input.brake, input.clutch].map(f64::to_bits));
        out.push(entry.coord.s.to_bits());
        out.push(u64::from(entry.laps_completed));
    }
    out
}

#[test]
fn pooled_driver_phase_matches_serial_bits() {
    let config = Pb2Config::app_gt3(true, 5).with_desktop_pits();
    let build = || {
        RaceSession::new_with_config(TRACK, CAR, PIT, 0x6C0A_0051, StrategyArm::All, &config)
            .expect("session builds")
    };
    let mut serial = build();
    let mut pooled = build();
    pooled.set_step_pool(Some(Arc::new(sim_core::pool::StepPool::new(4))));
    assert_eq!(serial.world().vehicles().len(), 24);
    let mut done = 0;
    while done < TICKS {
        serial.step(STEP);
        pooled.step(STEP);
        done += STEP;
        assert_eq!(serial.sim_tick(), pooled.sim_tick());
        assert!(
            bits(&serial) == bits(&pooled),
            "pooled World diverged from the serial one by tick {done}"
        );
    }
    assert!(
        serial.green_tick().is_some(),
        "the race went green within the compared ticks"
    );
}
