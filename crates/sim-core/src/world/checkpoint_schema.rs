use super::*;

sim_snapshot::owner_record_pair!(pub(super) WorldCheckpointRawCodec, WorldProofRawCodec for World { 1 => blue_flags, 2 => track: sim_snapshot::ValueCodec => sim_snapshot::FrozenMarkerCodec, 3 => surface_condition, 4 => venue_walls, 5 => divider_recovery, 6 => venue_surfaces, 7 => vehicles: sim_snapshot::OwnerSequence<VehicleEntryCheckpointCodec, 24>, 8 => drivers: sim_snapshot::OwnerSequence<sim_snapshot::OptionalOwner<sim_driver::DriverCheckpointCodec>, 24>, 9 => racing_line: sim_snapshot::ValueCodec => sim_snapshot::FrozenMarkerCodec, 10 => spec_lines: sim_snapshot::ValueCodec => sim_snapshot::FrozenMarkerCodec, 11 => car_line, 12 => input_buf, 16 => lap_credit, 17 => lateral_offset_target, 18 => aero_wake_enabled, 19 => wake_drag_reduction, 20 => wake_trail, 21 => last_aero_wakes, 22 => last_vehicle_contact, 23 => contact_consequence, 24 => traffic_avoidance_enabled, 25 => attack_options, 26 => dive_limit_errors, 27 => combined_slip, 28 => line_tracking_enabled, 29 => optimal_lines_enabled, 30 => baked_dive_bonus_disabled, 31 => spectator_planning_grip, 32 => pressure_hold_enabled, 33 => tyre_skill_enabled, 34 => flat_out_straights_enabled, 35 => pit_return_check_enabled, 36 => gap_law_braking_avoidance, 37 => corner_mistakes_enabled, 38 => mistake_press_size_k, 39 => mistake_not_breakdown, 40 => loss_mode, 41 => late_brake_mode, 42 => hot_wide, 43 => pl_by_grip, 44 => abort_ahead_free, 45 => attack_own, 46 => abort_nose_ahead_free, 47 => meet_margin, 48 => meet_jump_guard, 49 => dive_inside_hold, 50 => own_lead_kb, 51 => own_pred_fix, 52 => own_cf, 53 => follow_gap_fix, 54 => start_lanes, 55 => tow_look, 56 => racecraft_parts, 57 => overlap_track, 58 => abort_feasible, 59 => brake_with_lead, 60 => setup_apex_end, 61 => setup_lead_relative, 62 => consumables, 63 => dash_held, 64 => car_compound, 65 => families: sim_snapshot::ValueCodec => sim_snapshot::FrozenMarkerCodec, 66 => car_family, 67 => pit_lines: sim_snapshot::ValueCodec => sim_snapshot::FrozenMarkerCodec, 68 => car_pit_line, 69 => pit_calls, 70 => withdrawn, #[cfg(feature = "test-hooks")] 71 => blind_for_tests, 72 => track_hazards, 73 => track_incidents, 74 => tyre_fit, 75 => tick, 76 => sim_tick, #[cfg(feature = "test-hooks")] 77 => battle_contact_samples }; step_pool = None, override_scratch = Vec::new(), neighbour_scratch = Vec::new(), laps_scratch = Vec::new(), contact_capture = None);

sim_snapshot::owner_record!(VehicleEntryCheckpointCodec for VehicleEntry { 1 => vehicle: sim_vehicle::VehicleCheckpointCodec, 2 => coord, 3 => laps_completed, 4 => line_count, 5 => last_crossing });

sim_snapshot::state_record!(PitLine { 1 => corridor, 2 => trajectory, 3 => speed, 4 => family });

impl World {
    /// Validate indexed owner data before publishing a decoded file.
    #[doc(hidden)]
    pub fn snapshot_validate_structure(&self) -> Result<(), &'static str> {
        let n = self.vehicles.len();
        if n == 0
            || n > 24
            || [
                self.drivers.len(),
                self.blue_flags.len(),
                self.car_line.len(),
                self.lap_credit.len(),
                self.lateral_offset_target.len(),
                self.last_aero_wakes.len(),
                self.dash_held.len(),
                self.car_compound.len(),
                self.car_family.len(),
                self.car_pit_line.len(),
                self.pit_calls.len(),
                self.withdrawn.len(),
                self.tyre_fit.len(),
            ]
            .iter()
            .any(|&len| len != n)
        {
            return Err("World per-car arrays");
        }
        if [
            self.input_buf.len(),
            self.last_vehicle_contact.len(),
            self.track_hazards.len(),
            self.track_incidents.len(),
        ]
        .iter()
        .any(|&len| len != 0 && len != n)
            || self
                .contact_consequence
                .as_ref()
                .is_some_and(|v| v.len() != 0 && v.len() != n)
        {
            return Err("World optional per-car arrays");
        }
        if self
            .car_line
            .iter()
            .flatten()
            .any(|&i| i >= self.spec_lines.len())
            || self
                .car_family
                .iter()
                .flatten()
                .any(|&i| i >= self.families.len())
            || self
                .car_pit_line
                .iter()
                .flatten()
                .any(|&i| i >= self.pit_lines.len())
        {
            return Err("World line/family reference");
        }
        if self
            .blue_flags
            .iter()
            .flatten()
            .any(|f| f.passer as usize >= n)
        {
            return Err("World blue-flag car reference");
        }
        for (i, d) in self.drivers.iter().enumerate() {
            if let Some(d) = d {
                d.snapshot_validate_structure(i, n, self.sim_tick)?;
            }
        }
        Ok(())
    }
}

// Observation history is deliberately not erased by a public owner codec.
// Until a full incident checkpoint is defined, reject that mode while preserving
// all existing disabled-path wire bytes and proof IDs.
macro_rules! guarded_world_codec {
    ($name:ident,$raw:ident) => {
        #[doc(hidden)]
        pub struct $name;
        impl sim_snapshot::OwnerCodec<World> for $name {
            const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Record;
            fn write(
                value: &World,
                output: &mut sim_snapshot::Encoder<'_>,
            ) -> Result<(), sim_snapshot::Error> {
                if value.contact_capture.is_some() {
                    return Err(sim_snapshot::Error::InvalidText);
                }
                <$raw as sim_snapshot::OwnerCodec<World>>::write(value, output)
            }
            fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<World, sim_snapshot::Error> {
                <$raw as sim_snapshot::OwnerCodec<World>>::read(input)
            }
        }
    };
}
guarded_world_codec!(WorldCheckpointCodec, WorldCheckpointRawCodec);
guarded_world_codec!(WorldProofCodec, WorldProofRawCodec);
