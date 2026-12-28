use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(Planner { 1 => native_hard, 2 => issued_hard, 3 => native_follow, 4 => issued_follow, 5 => t_target, 6 => initialised, 7 => start_lane, 8 => grid_lane, 9 => lane_merge_debug, 10 => lane_hold_ticks, 11 => lane_release, 12 => launch_challenge, 13 => racecraft_path, 14 => share_request, 15 => room_yield, 16 => yield_brakes, 17 => car_braking, 18 => lift, 19 => start_s0, 20 => start_travel, 21 => start_prev_s, 22 => start_yield_cap, 23 => start_yield_coast, 24 => lateral, 25 => owner, 26 => target_owner, 27 => speed_cap, 28 => speed_cap_source, 29 => last_gap_speeds, 30 => last_avoid_gap, 31 => last_held_up_speeds, 32 => k_tow, 33 => late_braking, 34 => tyre_save, 35 => gap_law_braking_avoidance, 36 => mistake_brake_scale, 37 => dive_brake_scale, 38 => mistake_speed_scale, 39 => mistake_entry_scale, 40 => mistake_scrub, 41 => flat_out, 42 => last_free_parts, 43 => last_target_cause, 44 => gap_floor_at_lead, 45 => fast_speed, 46 => settle_bandwidth, 47 => ego_half_width });

sim_snapshot::state_record!(Plan { 1 => t_target, 2 => v_target, 3 => lookahead_m, 4 => aim_s, 5 => offset, 6 => safe_brake_decel, 7 => fast_speed, 8 => safe_v, 9 => gap_coast, 10 => pedals });

impl State for TargetRestriction {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Unavailable => {
                out.u16(1);
            }
            Self::Profile => {
                out.u16(2);
            }
            Self::CornerMargin => {
                out.u16(3);
            }
            Self::BrakingHorizon => {
                out.u16(4);
            }
            Self::Pace => {
                out.u16(5);
            }
            Self::PathCurvature => {
                out.u16(6);
            }
            Self::TrafficSafety => {
                out.u16(7);
            }
            Self::FollowingGap => {
                out.u16(8);
            }
            Self::BrakingAvoidanceGap => {
                out.u16(9);
            }
            Self::StaleTraffic => {
                out.u16(10);
            }
            Self::StartYield => {
                out.u16(11);
            }
            Self::ExplicitSpeedCap => {
                out.u16(12);
            }
            Self::BlueFlag => {
                out.u16(13);
            }
            Self::RejoinSpeed => {
                out.u16(14);
            }
            Self::GreenPreparation => {
                out.u16(15);
            }
            Self::PitSpeed => {
                out.u16(16);
            }
            Self::AbortFeasibility => {
                out.u16(17);
            }
            Self::LeadBraking => {
                out.u16(18);
            }
            Self::GiveWay => {
                out.u16(19);
            }
            Self::PitBypass => {
                out.u16(20);
            }
            Self::EngagementAbort => {
                out.u16(21);
            }
            Self::Retirement => {
                out.u16(22);
            }
            Self::HazardEye => {
                out.u16(23);
            }
            Self::LocalHazard => {
                out.u16(24);
            }
            Self::Queue => {
                out.u16(25);
            }
            Self::CornerMistake => {
                out.u16(26);
            }
            Self::EntryScrub => {
                out.u16(27);
            }
            Self::ZeroFloor => {
                out.u16(28);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Unavailable),
            2 => Ok(Self::Profile),
            3 => Ok(Self::CornerMargin),
            4 => Ok(Self::BrakingHorizon),
            5 => Ok(Self::Pace),
            6 => Ok(Self::PathCurvature),
            7 => Ok(Self::TrafficSafety),
            8 => Ok(Self::FollowingGap),
            9 => Ok(Self::BrakingAvoidanceGap),
            10 => Ok(Self::StaleTraffic),
            11 => Ok(Self::StartYield),
            12 => Ok(Self::ExplicitSpeedCap),
            13 => Ok(Self::BlueFlag),
            14 => Ok(Self::RejoinSpeed),
            15 => Ok(Self::GreenPreparation),
            16 => Ok(Self::PitSpeed),
            17 => Ok(Self::AbortFeasibility),
            18 => Ok(Self::LeadBraking),
            19 => Ok(Self::GiveWay),
            20 => Ok(Self::PitBypass),
            21 => Ok(Self::EngagementAbort),
            22 => Ok(Self::Retirement),
            23 => Ok(Self::HazardEye),
            24 => Ok(Self::LocalHazard),
            25 => Ok(Self::Queue),
            26 => Ok(Self::CornerMistake),
            27 => Ok(Self::EntryScrub),
            28 => Ok(Self::ZeroFloor),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(PlanOffset { 1 => path, 2 => lateral, 3 => owner, 4 => aim_t });

sim_snapshot::state_record!(OffsetPath { 1 => start_s, 2 => start_offset, 3 => target, 4 => l_trans });
