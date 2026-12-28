use crate::{CarStatus, RaceSession};
use sim_math::{Quat, Vec3};
use sim_vehicle::WheelIndex;

fn pose(position: Vec3, orientation: Quat) -> [f64; 7] {
    [
        position.x,
        position.y,
        position.z,
        orientation.x,
        orientation.y,
        orientation.z,
        orientation.w,
    ]
}

impl RaceSession {
    /// Bitwise observation fingerprint in RaceView::state_digest field order.
    pub fn snapshot_observation_digest(&self) -> u64 {
        self.snapshot_observation(|_| {})
    }

    /// The same digest, additionally retaining raw bits for checkpoint
    /// diagnostics. The order is the exact observation digest field order.
    #[doc(hidden)]
    pub fn snapshot_observation_bits(&self, out: &mut Vec<u64>) -> u64 {
        out.clear();
        self.snapshot_observation(|word| out.push(word))
    }

    fn snapshot_observation(&self, mut inspect: impl FnMut(u64)) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut fold = |word: u64| {
            inspect(word);
            for byte in word.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        fold(self.sim_tick());
        let mut float = |value: f64| fold(value.to_bits());
        let field = self.world().vehicles();
        for entry in field {
            let state = entry.vehicle.state();
            pose(state.position, state.orientation)
                .into_iter()
                .for_each(&mut float);
        }
        for entry in field {
            for index in WheelIndex::ALL {
                let (position, orientation) = entry.vehicle.wheel_world_transform(index);
                pose(position, orientation).into_iter().for_each(&mut float);
            }
        }
        for entry in field {
            let state = entry.vehicle.state();
            [
                entry.coord.s,
                entry.coord.t,
                f64::from(entry.laps_completed),
                state.forward_speed(),
                state.engine_rpm,
                f64::from(state.gear),
                state.last_input.steer,
                state.last_input.throttle,
                state.last_input.brake,
            ]
            .into_iter()
            .for_each(&mut float);
            for wheel in WheelIndex::ALL {
                let state = &state.wheels[wheel as usize];
                [
                    state.load,
                    state.slip_ratio,
                    state.slip_angle,
                    state.grip_usage,
                ]
                .into_iter()
                .for_each(&mut float);
            }
        }
        for status in self.car_status() {
            status_values(status).into_iter().for_each(&mut float);
        }
        hash
    }
}

fn status_values(status: CarStatus) -> [f64; 19] {
    let CarStatus {
        car,
        position,
        laps,
        s,
        t,
        speed_mps,
        pit_phase,
        stops,
        compound_id,
        stint_laps,
        fuel_kg,
        tyre_temp_front_c,
        tyre_temp_rear_c,
        pace_mode,
        run_state,
        dnf_reason,
        gap_to_leader_s,
        interval_s,
        last_lap_s,
    } = status;
    [
        f64::from(car),
        f64::from(position),
        f64::from(laps),
        s,
        t,
        speed_mps,
        f64::from(pit_phase),
        f64::from(stops),
        f64::from(compound_id),
        f64::from(stint_laps),
        fuel_kg,
        tyre_temp_front_c,
        tyre_temp_rear_c,
        f64::from(pace_mode),
        f64::from(run_state),
        f64::from(dnf_reason),
        gap_to_leader_s,
        interval_s,
        last_lap_s,
    ]
}

impl crate::RaceSession {
    /// Whether a tracked pit procedure returned to the racing line.
    pub fn snapshot_pit_done(&self, car: usize) -> bool {
        car < self.world.vehicles().len() && self.pit.ctl.state(car) == sim_race::PitState::Done
    }
}
