use super::*;
use sim_snapshot::{Decoder, Encoder, Error, Kind, State};

sim_snapshot::owner_record_pair!(pub(super) RaceSessionCheckpointCodec, RaceSessionProofCodec for RaceSession { 1 => world: sim_core::WorldCheckpointCodec => sim_core::WorldProofCodec, 2 => rc: sim_race::RaceControlCheckpointCodec, 3 => wiring, 4 => pit: PitWiringCheckpointCodec, 5 => strategy: sim_snapshot::OptionalOwner<StrategyWiringCheckpointCodec>, 6 => pit_def, 7 => rules, 8 => arm, 9 => green_tick, 10 => road_grid, 11 => classes, 12 => class_rules, 13 => last_class_flags, 14 => last_blue, 15 => cross, 16 => results, 17 => compound_id, 18 => scheduled_retire, 19 => hazard_decided, 20 => hazard_latched, 21 => retire_tick, 22 => hold_start, 23 => last_hazards, 24 => decision_prev, 25 => passes, 26 => pass_watch, 27 => incident_flags, 28 => spectator_stall_review, 29 => snapshot_carry_over, 30 => snapshot_inputs, 31 => incident_capture: sim_snapshot::OptionalOwner<IncidentCaptureCheckpointCodec>, 32 => strategy_v2 }; player = None, incident_layout = IncidentLayout::Legacy);

sim_snapshot::state_record!(Pb2Config { 1 => surface_condition, 2 => pit_call_policy, 3 => mixed, 4 => foundation, 5 => attack, 6 => mistake_press_size, 7 => mistake_not_breakdown, 8 => loss_mode, 9 => late_brake_mode, 10 => hot_wide, 11 => power_limited_by_grip, 12 => wake_trail, 13 => abort_ahead_free, 14 => attack_ownership, 15 => abort_nose_ahead_free, 16 => meet_margin, 17 => meet_jump_guard, 18 => flat_out_straights, 19 => pit_return_check, 20 => follow_gap_dr, 21 => follow_gap_geom, 22 => total_laps, 23 => real_grid, 24 => start_lanes, 25 => seeded_field, 26 => spectator_gt3, 27 => spectator_gt3_expanded, 28 => spectator_road, 29 => incident_flags, 30 => racecraft_v2, 31 => tow_look, 32 => green_pass_preparation, 33 => brisk_pit, 34 => team_pits, 35 => length_rules, 36 => personas, 37 => incident_log, 38 => stewards, 39 => strategy_v2, 40 => abilities, 41 => quali_session });

sim_snapshot::state_record!(StageCWiring { 1 => timing, 2 => authority, 3 => between_classes, 4 => errors });

sim_snapshot::owner_record!(PitWiringCheckpointCodec for PitWiring { 1 => ctl: sim_race::PitControlCheckpointCodec, 2 => call_policy, 3 => team_strategy, 4 => other_classes, 5 => fit_temp_c, 6 => refuel_kg, 7 => refuel, 8 => refuel_s_per_kg, 9 => held_call, 10 => requested, 11 => retired_on_pit, 12 => race_running, 13 => strategy_v2 });

sim_snapshot::owner_record!(StrategyWiringCheckpointCodec for StrategyWiring { 1 => ai: sim_race::StrategyAiCheckpointCodec, 2 => mode });

impl State for StrategyArm {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            Self::None => {
                out.u16(1);
            }
            Self::All => {
                out.u16(2);
            }
            Self::Odd => {
                out.u16(3);
            }
            Self::Even => {
                out.u16(4);
            }
        }
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u16()? {
            1 => Ok(Self::None),
            2 => Ok(Self::All),
            3 => Ok(Self::Odd),
            4 => Ok(Self::Even),
            tag => Err(Error::InvalidVariant(tag)),
        }
    }
}

sim_snapshot::state_record!(CheckerResults { 1 => distance, 2 => mandatory, 3 => started, 4 => order, 5 => seen });

sim_snapshot::state_record!(PassEvent { 1 => tick, 2 => car, 3 => opponent });

sim_snapshot::state_record!(CheckerFinish { 1 => laps, 2 => tick, 3 => within_tick });

// Only legacy sessions have resume inputs. Restore the implicit default
// rather than changing their existing checkpoint bytes.
sim_snapshot::owner_record!(IncidentCaptureCheckpointCodec for IncidentCapture {
    1 => log: incidents::IncidentLogCheckpointCodec,
    2 => contacts,
    3 => vehicles,
    4 => ranks,
    5 => first_corner,
    6 => failure,
    7 => book: sim_snapshot::OptionalOwner<stewards::StewardBookCheckpointCodec>
}; first_corner_exit_s = LEGACY_FIRST_CORNER_EXIT_S);

impl State for IncidentCaptureError {
    const KIND: Kind = Kind::Variant;
    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        out.u8(match self {
            Self::Disabled => 1,
            Self::Capacity => 2,
            Self::InvalidEvidence => 3,
            Self::AlreadyStarted => 4,
            Self::UnsupportedTrack => 5,
            Self::AlreadyConfigured => 6,
            Self::StewardsNeedLog => 7,
        });
        Ok(())
    }
    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        match input.u8()? {
            1 => Ok(Self::Disabled),
            2 => Ok(Self::Capacity),
            3 => Ok(Self::InvalidEvidence),
            4 => Ok(Self::AlreadyStarted),
            5 => Ok(Self::UnsupportedTrack),
            6 => Ok(Self::AlreadyConfigured),
            7 => Ok(Self::StewardsNeedLog),
            v => Err(Error::InvalidVariant(u16::from(v))),
        }
    }
}
