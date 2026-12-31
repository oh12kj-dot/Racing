use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::owner_record!(pub DriverCheckpointCodec for Driver { 1 => blue_flag, 2 => model, 3 => pace_base, 4 => state, 5 => envelope, 6 => perception, 7 => snapshots, 8 => yielding, 9 => engagement, 10 => green_prep, 11 => centre_grid, 12 => passing_release, 13 => road_grid, 14 => pressure, 15 => opp_bound, 16 => last_v_safe, 17 => grid_peer_power, 18 => safe_hs, 19 => safe_diag, 20 => follow_gap_fix, 21 => start_lanes, 22 => look, 23 => racecraft, 24 => race_over, 25 => start_phase, 26 => diag_side, 27 => diag_yield, 28 => diag_gate, 29 => start_yield_over, 30 => abort_feasible, 31 => af_hist, 32 => last_af_cap, 33 => brake_with_lead, 34 => bwl_hist, 35 => last_bwl, 36 => last_v_hard, 37 => last_law, 38 => last_p_debug, 39 => last_limiter, 40 => attack_commits_enabled, 41 => script_attack_without_gap_for_tests, 42 => tow_close, 43 => brake_scale_for_tests, 44 => late_brake_mode, 45 => hot_wide, 46 => pit_call_keeps_room, 47 => hot_wide_offset, 48 => hot_wide_cur, 49 => pl_by_grip, 50 => cm_force_for_tests, 51 => entry_scale_for_tests, 52 => throttle_cap_for_tests, 53 => own_probe_for_tests, 54 => own_probe_last, 55 => own_probe_onset, 56 => own_probe_zones, 57 => safety_off_for_tests, 58 => room, 59 => risk, 60 => lead_model, 61 => last_sim_tick, 62 => decision, 63 => planner, 64 => controller, 65 => lock_release, 66 => rear_lock, 67 => rear_spin, 68 => rejoin, 69 => pit, 70 => retire_stop, 71 => eye, 72 => back_off, 73 => eye_steer, 74 => diag_eye, 75 => stab_buffer, 76 => stab_capacity, 77 => rng_mistake, 78 => pressure_level, 79 => mistake_press_size_k, 80 => corner_mistakes_enabled, 81 => rng_corner, 82 => cm_prev_zone, 83 => cm_active, 84 => corner_mistakes, 85 => pressure_hold_enabled, 86 => tyre_skill_enabled, 87 => flat_out_straights_enabled, 88 => pit_return_check_enabled, 89 => rng_precision, 90 => last_intent, 91 => last_plan, 92 => last_perceived, 93 => last_gap, 94 => last_view, 95 => last_input, 96 => last_pedal_restrictions, 97 => view_seen_complete, 98 => view_lost_ticks, 99 => dash_delay, 100 => last_dash, 101 => compound_brief, 102 => grip, 103 => last_grip, #[cfg(feature = "grip-belief-override")] 104 => forced_g_plan, 105 => persona_battle });

sim_snapshot::state_record!(StartPhase { 1 => t0 });

impl State for CornerMistake {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Overslow(v0) => {
                out.u16(1);
                v0.write(out)?;
            }
            Self::LateBrake(v0) => {
                out.u16(2);
                v0.write(out)?;
            }
            Self::HotEntry { late_m, scrub } => {
                out.u16(3);
                late_m.write(out)?;
                scrub.write(out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Overslow(State::read(input)?)),
            2 => Ok(Self::LateBrake(State::read(input)?)),
            3 => Ok(Self::HotEntry {
                late_m: State::read(input)?,
                scrub: State::read(input)?,
            }),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(PedalRestrictions { 1 => throttle, 2 => brake });

impl State for PedalRestriction {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Controller => {
                out.u16(1);
            }
            Self::GapCoast => {
                out.u16(2);
            }
            Self::TyreBrakeLimit => {
                out.u16(3);
            }
            Self::TrailOrMistake => {
                out.u16(4);
            }
            Self::SafetyFeedForward => {
                out.u16(5);
            }
            Self::SlideThrottleLimit => {
                out.u16(6);
            }
            Self::TractionLimit => {
                out.u16(7);
            }
            Self::PedalRateLimit => {
                out.u16(8);
            }
            Self::LiftAhead => {
                out.u16(9);
            }
            Self::FlaggedHazard => {
                out.u16(10);
            }
            Self::OverlapSafety => {
                out.u16(11);
            }
            Self::GreenPreparation => {
                out.u16(12);
            }
            Self::FrontLockRelease => {
                out.u16(13);
            }
            Self::Rejoin => {
                out.u16(14);
            }
            Self::PitLimiter => {
                out.u16(15);
            }
            Self::PitBoxHold => {
                out.u16(16);
            }
            Self::TestThrottleCap => {
                out.u16(17);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Controller),
            2 => Ok(Self::GapCoast),
            3 => Ok(Self::TyreBrakeLimit),
            4 => Ok(Self::TrailOrMistake),
            5 => Ok(Self::SafetyFeedForward),
            6 => Ok(Self::SlideThrottleLimit),
            7 => Ok(Self::TractionLimit),
            8 => Ok(Self::PedalRateLimit),
            9 => Ok(Self::LiftAhead),
            10 => Ok(Self::FlaggedHazard),
            11 => Ok(Self::OverlapSafety),
            12 => Ok(Self::GreenPreparation),
            13 => Ok(Self::FrontLockRelease),
            14 => Ok(Self::Rejoin),
            15 => Ok(Self::PitLimiter),
            16 => Ok(Self::PitBoxHold),
            17 => Ok(Self::TestThrottleCap),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl Driver {
    /// Validate capacity and delayed-frame references before file restoration.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(
        &self,
        ego: usize,
        n: usize,
        tick: u64,
    ) -> Result<(), &'static str> {
        if self.stab_capacity == 0 || self.stab_buffer.len() > self.stab_capacity {
            return Err("Driver stabilisation queue capacity");
        }
        self.snapshots.snapshot_validate_structure(ego, n, tick)?;
        Ok(())
    }
}
