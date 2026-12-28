use super::*;

sim_snapshot::state_record!(DriverModel { 1 => pace, 2 => braking_skill, 3 => cornering_skill, 4 => racecraft, 5 => aggression, 6 => consistency, 7 => overtaking_skill, 8 => defending_skill, 9 => wet_skill, 10 => tyre_management, 11 => risk_tolerance, 12 => reaction_time, 13 => spatial_awareness, 14 => error_rate });

sim_snapshot::state_record!(DriverState { 1 => confidence, 2 => ticks_since_mistake, 3 => mistake_steer_bias, 4 => mistake_brake_bias });
