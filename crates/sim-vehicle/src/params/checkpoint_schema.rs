use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

impl State for CombinedSlip {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Scaled => {
                out.u16(1);
            }
            Self::Similarity => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Scaled),
            2 => Ok(Self::Similarity),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(VehicleParams { 1 => name, 2 => dimensions, 3 => mass, 4 => tyre, 5 => engine, 6 => drivetrain, 7 => aero, 8 => brakes, 9 => suspension, 10 => steering, 11 => fuel, 12 => collision });

sim_snapshot::state_record!(Derived { 1 => mass, 2 => inertia, 3 => inv_inertia, 4 => mount_local, 5 => static_load, 6 => rest_length, 7 => tyre_radius, 8 => wheel_inertia, 9 => spring_rate, 10 => damper_bump, 11 => damper_rebound, 12 => arb, 13 => brake_torque, 14 => driven, 15 => driven_count, 16 => kappa_peak, 17 => alpha_peak, 18 => nominal_load, 19 => corner_mass });

impl State for DrivetrainLayout {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Rwd => {
                out.u16(1);
            }
            Self::Fwd => {
                out.u16(2);
            }
            Self::Awd => {
                out.u16(3);
            }
            Self::AwdCoupled {
                front_percent,
                front_max_percent,
            } => {
                out.u16(4);
                front_percent.write(out)?;
                front_max_percent.write(out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Rwd),
            2 => Ok(Self::Fwd),
            3 => Ok(Self::Awd),
            4 => Ok(Self::AwdCoupled {
                front_percent: State::read(input)?,
                front_max_percent: State::read(input)?,
            }),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(Dimensions { 1 => length, 2 => width, 3 => height, 4 => wheelbase, 5 => track_front, 6 => track_rear, 7 => front_overhang, 8 => rear_overhang, 9 => ride_height_front, 10 => ride_height_rear });

sim_snapshot::state_record!(MassParams { 1 => total_kg, 2 => distribution_front, 3 => cg_height, 4 => unsprung_kg_per_wheel, 5 => k_roll, 6 => k_pitch, 7 => k_yaw });

sim_snapshot::state_record!(TyreParams { 1 => front, 2 => rear, 3 => mu0, 4 => load_sensitivity, 5 => nominal_load, 6 => bx, 7 => cx, 8 => by, 9 => cy, 10 => relaxation_length, 11 => stick_stiffness_per_n, 12 => stick_damping_ratio, 13 => wheel_inertia_factor, 14 => combined_slip });

sim_snapshot::state_record!(EngineParams { 1 => idle_rpm, 2 => max_rpm, 3 => limiter_rpm, 4 => speed_limiter_mps, 5 => torque_curve, 6 => inertia, 7 => engine_brake_torque });

sim_snapshot::state_record!(DrivetrainParams { 1 => layout, 2 => gear_ratios, 3 => final_drive, 4 => reverse_ratio, 5 => shift_time_s, 6 => lsd_power_ratio, 7 => lsd_coast_ratio, 8 => driveline_efficiency, 9 => lsd_torque_per_rad, 10 => lsd_preload });

sim_snapshot::state_record!(AeroParams { 1 => frontal_area, 2 => cd, 3 => cl_front, 4 => cl_rear, 5 => cop_front_x, 6 => cop_rear_x });

sim_snapshot::state_record!(BrakeParams { 1 => max_torque_front, 2 => max_torque_rear, 3 => bias_front, 4 => disc_radius_front, 5 => disc_radius_rear });

sim_snapshot::state_record!(SuspensionParams { 1 => spring_rate_front, 2 => spring_rate_rear, 3 => damper_bump_front, 4 => damper_rebound_front, 5 => damper_bump_rear, 6 => damper_rebound_rear, 7 => arb_front, 8 => arb_rear, 9 => travel_up, 10 => travel_down, 11 => progressive, 12 => rest_length });

sim_snapshot::state_record!(SteeringParams { 1 => max_steer_angle, 2 => time_constant });

sim_snapshot::state_record!(CollisionSpec { 1 => center_x, 2 => length, 3 => width, 4 => height });

sim_snapshot::state_record!(TyreSize { 1 => radius, 2 => width, 3 => rim_diameter_in });
