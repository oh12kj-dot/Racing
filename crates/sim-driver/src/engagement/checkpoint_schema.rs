use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::state_record!(AttackOptions { 1 => commit, 2 => slow_allowance, 3 => gap_floor_at_lead, 4 => live_abort, 5 => tow_close, 6 => mirror_rule, 7 => ownership });

sim_snapshot::state_record!(EngagementMachine { 1 => refusals, 2 => follow, 3 => belief, 4 => counters, 5 => held_up, 6 => lost_since, 7 => calm_ticks, 8 => corner_closing, 9 => c_corner, 10 => surplus, 11 => attack, 12 => scenario_handoff, 13 => release, 14 => clear_road_release, 15 => production_release, 16 => formula_release, 17 => alignment, 18 => rear_proof, 19 => flank_hold, 20 => decision, 21 => setup_decision, 22 => return_decision, 23 => decision_opponent, 24 => closing, 25 => target, 26 => table, 27 => live_abort, 28 => pressure_hold, 29 => suppressed_run, 30 => abort_cap, 31 => ov_cap, 32 => overlap_track, 33 => odo, 34 => odo_prev_s, 35 => patience, 36 => setup_aborts, 37 => setup_blocked_until, 38 => own_last, 39 => own_prev, 40 => meet_jump_guard, 41 => dive_inside_hold, 42 => own_lead_kb, 43 => own_delay_s, 44 => bwl, 45 => setup_apex_end, 46 => setup_lead_relative, 47 => own_fix, 48 => own_cf, 49 => own_cf_lost, 50 => own_hs, 51 => own_cf_m, 52 => own_cf_gu, 53 => ownership, 54 => own_waiver, 55 => own_dive, 56 => dive_limits, 57 => g1_active, 58 => own_position, 59 => loss_mode, 60 => abort_ahead_free, 61 => attack_own, 62 => abort_nose_ahead_free, 63 => meet_margin, 64 => loss_trace, 65 => loss_gaps, 66 => loss_opp, 67 => loss_until, 68 => loss_now, 69 => ego_sdot, 70 => loss_v_lead });

sim_snapshot::state_record!(Pressure { 1 => opponent });

sim_snapshot::state_record!(CommitRefusal { 1 => tick, 2 => opponent, 3 => s, 4 => v, 5 => kind, 6 => gap, 7 => gap_limit, 8 => drive, 9 => closing, 10 => d_brake, 11 => dive });

sim_snapshot::state_record!(EngagementBelief { 1 => role, 2 => opponent, 3 => phase, 4 => phase_entered_at });

sim_snapshot::state_record!(EngagementCounters { 1 => assess_ticks, 2 => pressure_ticks, 3 => assess_entries, 4 => pressure_entries, 5 => pressure_exits_released, 6 => beliefs_dropped, 7 => suppressed_ticks, 8 => view_incomplete, 9 => attack_entries, 10 => attack_straight_entries, 11 => attack_braking_entries, 12 => alongside_entries, 13 => completions, 14 => aborts, 15 => attacks_suppressed, 16 => attacks_lost, 17 => attack_ticks, 18 => alongside_ticks, 19 => return_blocked_ticks, 20 => side_blocked_geometry, 21 => side_blocked_traffic, 22 => refused_not_in_tow, 23 => refused_no_advantage, 24 => refused_window, 25 => refused_not_two_wide, 26 => refused_bailout_infeasible, 27 => mirror_pair_ticks, 28 => q_reached, 29 => dive_entries, 30 => m_reached, 31 => setup_entries, 32 => setup_refusals, 33 => aborts_turn_in, 34 => ownership_refused, 35 => ownership_go, 36 => ownership_go_dive, 37 => ownership_no_go, 38 => ownership_give_up, 39 => ownership_give_up_late, 40 => ownership_offset_insufficient, 41 => concede, 42 => concede_released, 43 => no_concede, 44 => room_obligation_ticks, 45 => room_conflicts, 46 => v_x_binding_ticks, 47 => abort_min_gap_m, 48 => attack_own_refused, 49 => attack_own_entries, 50 => attack_own_no_go_aborts, 51 => abort_nose_ahead_free_ticks, 52 => meet_jump_kept_ticks });

sim_snapshot::state_record!(HeldUpWindow { 1 => bound, 2 => len, 3 => head, 4 => count });

sim_snapshot::state_record!(AttackState { 1 => kind, 2 => offset, 3 => abort_remaining, 4 => s_x, 5 => d_pred, 6 => k_b, 7 => armed, 8 => m_seen, 9 => setup, 10 => s_d, 11 => ti_abort, 12 => zone_key, 13 => q_seen, 14 => last_s, 15 => returned_at, 16 => own, 17 => own_lead_braking_ticks, 18 => dive_hold });

sim_snapshot::state_record!(ScenarioSetupHandoff { 1 => source, 2 => target, 3 => opponent, 4 => attack });

impl State for EngagementRole {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Attacker => {
                out.u16(1);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Attacker),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for EngagementPhase {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Assess => {
                out.u16(1);
            }
            Self::Pressure => {
                out.u16(2);
            }
            Self::Attack => {
                out.u16(3);
            }
            Self::Alongside => {
                out.u16(4);
            }
            Self::Complete => {
                out.u16(5);
            }
            Self::Abort => {
                out.u16(6);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Assess),
            2 => Ok(Self::Pressure),
            3 => Ok(Self::Attack),
            4 => Ok(Self::Alongside),
            5 => Ok(Self::Complete),
            6 => Ok(Self::Abort),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for AttackKind {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Straight => {
                out.u16(1);
            }
            Self::Braking => {
                out.u16(2);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Straight),
            2 => Ok(Self::Braking),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

impl State for OwnPhase {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::Off => {
                out.u16(1);
            }
            Self::Pending => {
                out.u16(2);
            }
            Self::Go { dive, s_a } => {
                out.u16(3);
                dive.write(out)?;
                s_a.write(out)?;
            }
            Self::NoGo => {
                out.u16(4);
            }
            Self::GaveUp => {
                out.u16(5);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::Off),
            2 => Ok(Self::Pending),
            3 => Ok(Self::Go {
                dive: State::read(input)?,
                s_a: State::read(input)?,
            }),
            4 => Ok(Self::NoGo),
            5 => Ok(Self::GaveUp),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}
