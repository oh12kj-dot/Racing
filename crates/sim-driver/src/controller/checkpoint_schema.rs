use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Controller { 1 => tyre_save, 2 => trail_braking_lead, 3 => yaw_brake_reserve, 4 => start, 5 => grid_torque, 6 => wheelbase, 7 => max_steer_angle, 8 => gear_ratios, 9 => final_drive, 10 => limiter_rpm, 11 => tyre_radius, 12 => envelope, 13 => peak_drive_torque, 14 => driveline_eff, 15 => precision, 16 => cornering_skill, 17 => braking_skill, 18 => consistency, 19 => prev_steer, 20 => steer_filt, 21 => steer_noise, 22 => prev_throttle, 23 => prev_brake, 24 => pedal_restrictions, 25 => long_mode, 26 => current_gear, 27 => gear_dwell, 28 => min_gear_dwell, 29 => stall_ticks, 30 => lateral, 31 => handling, 32 => yaw_dist, 33 => yaw_prev, 34 => delta_hat, 35 => x5_hist, 36 => u_hist, 37 => stall_relapsed });

sim_snapshot::state_record!(StandingStart { 1 => torque_curve, 2 => idle_rpm, 3 => preview_mps, 4 => clutch_bite, 5 => road });

sim_snapshot::state_record!(GridTorqueProbe { 1 => curve, 2 => idle, 3 => rpm_step, 4 => shaft_step, 5 => ground_step, 6 => observed });

impl State for LongMode {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Coast => {
                out.u16(1);
            }
            Self::Throttle => {
                out.u16(2);
            }
            Self::Brake => {
                out.u16(3);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Coast),
            2 => Ok(Self::Throttle),
            3 => Ok(Self::Brake),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(RoadTach { 1 => rpm, 2 => spin });
