use super::{
    checkpoint_schema::{RaceSessionCheckpointCodec, RaceSessionProofCodec},
    IncidentLayout, RaceSession,
};
use sim_snapshot::OwnerCodec;

mod inputs;
mod observation;
pub use inputs::ResumeInputs;
use sim_core::pool::StepPool;
use std::{fmt, sync::Arc};

/// Opaque, reusable, in-memory snapshot taken at a completed simulation tick.
pub struct SessionState {
    state: RaceSession,
    pool_settings: Option<(usize, u32)>,
}

impl SessionState {
    /// Canonical bytes of a snapshot, including its native pool configuration.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, sim_snapshot::Error> {
        use sim_snapshot::State;
        let mut bytes = Vec::new();
        let mut output = sim_snapshot::Encoder::new(&mut bytes);
        self.pool_settings.write(&mut output)?;
        RaceSessionCheckpointCodec::write(&self.state, &mut output)?;
        Ok(bytes)
    }

    /// Read the simulation tick captured by this checkpoint.
    pub fn tick(&self) -> u64 {
        self.state.sim_tick()
    }

    #[cfg(feature = "snapshot-file-tools")]
    pub(super) fn file_inputs(&self) -> Result<ResumeInputs, SnapshotError> {
        let mut inputs = self.state.resume_inputs()?;
        inputs.pool = self.pool_settings;
        Ok(inputs)
    }

    #[cfg(feature = "snapshot-file-tools")]
    pub(super) fn file_construction(
        &self,
    ) -> Result<Vec<sim_snapshot::FrozenBinding>, sim_snapshot::Error> {
        self.state.world.snapshot_construction_bindings()
    }

    #[cfg(feature = "snapshot-file-tools")]
    pub(super) fn validate_file_structure(&self) -> Result<(), &'static str> {
        let race = &self.state;
        let n = race.cars();
        let tick = race.sim_tick();
        if n == 0
            || n > super::CARS
            || [
                race.last_blue.len(),
                race.cross.len(),
                race.hazard_decided.len(),
                race.hazard_latched.len(),
                race.retire_tick.len(),
                race.hold_start.len(),
                race.decision_prev.len(),
                race.pit.fit_temp_c.len(),
                race.pit.refuel_s_per_kg.len(),
                race.pit.held_call.len(),
                race.pit.requested.len(),
                race.pit.retired_on_pit.len(),
            ]
            .iter()
            .any(|&len| len != n)
            || (!race.last_class_flags.is_empty() && race.last_class_flags.len() != n)
            || race.pit.refuel.as_ref().is_some_and(|v| v.len() != n)
        {
            return Err("RaceSession per-car arrays");
        }
        if race.road_grid.start > race.road_grid.end
            || race.road_grid.end > n
            || race.scheduled_retire.iter().any(|(i, _)| *i >= n)
            || race
                .passes
                .iter()
                .any(|p| p.car >= n || p.opponent.is_some_and(|i| i >= n) || p.tick > tick)
            || race
                .last_blue
                .iter()
                .chain(&race.last_class_flags)
                .flatten()
                .any(|f| f.passer as usize >= n)
            || race.green_tick.is_some_and(|t| t > tick)
            || race.results.order.iter().flatten().any(|f| f.tick > tick)
        {
            return Err("RaceSession car/time reference");
        }
        if !race.classes.is_empty() {
            let mut next = 0;
            for c in &race.classes {
                if c.cars.start != next || c.cars.start >= c.cars.end || c.cars.end > n {
                    return Err("RaceSession class ranges");
                }
                next = c.cars.end;
            }
            if next != n {
                return Err("RaceSession class coverage");
            }
        }
        race.world.snapshot_validate_structure()?;
        race.snapshot_validate_incident_structure()?;
        race.rc.snapshot_validate_structure(n, tick)?;
        race.wiring.timing.snapshot_validate_structure(
            n,
            race.world.track().sector_boundaries().len() + 1,
            tick,
        )?;
        race.wiring.authority.snapshot_validate_structure(n, tick)?;
        if let Some(a) = &race.wiring.between_classes {
            a.snapshot_validate_structure(n, tick)?;
        }
        race.pit.ctl.snapshot_validate_structure(n, tick)?;
        if let Some(p) = &race.pit.team_strategy {
            p.snapshot_validate_structure(n)?;
        }
        for p in &race.pit.other_classes {
            p.snapshot_validate_structure(n)?;
        }
        if let Some(s) = &race.strategy {
            if s.mode.len() != n {
                return Err("Strategy mode array");
            }
            s.ai.snapshot_validate_structure(n, tick)?;
        }
        if let Some(p) = &race.pass_watch {
            p.snapshot_validate_structure(n)?;
        }
        Ok(())
    }

    #[cfg(all(test, feature = "snapshot-file-tools"))]
    pub(super) fn test_corrupt_structure(&mut self, index: u8) {
        match index {
            0 => {
                self.state.cross.pop();
            }
            1 => self.state.scheduled_retire.push((usize::MAX, 1)),
            _ => unreachable!(),
        }
    }
    /// Whether this snapshot derives from a compatibility-mode load.
    pub fn is_carry_over(&self) -> bool {
        self.state.snapshot_carry_over
    }

    #[cfg(feature = "snapshot-file-tools")]
    pub(super) fn mark_carry_over(&mut self, enabled: bool) {
        self.state.snapshot_carry_over |= enabled;
    }

    #[cfg(any(test, feature = "snapshot-file-tools"))]
    pub(super) fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, sim_snapshot::Error> {
        use sim_snapshot::State;
        let mut input = sim_snapshot::Decoder::new(bytes);
        let pool_settings: Option<(usize, u32)> = State::read(&mut input)?;
        if pool_settings.is_some_and(|(workers, _)| !(1..=256).contains(&workers)) {
            return Err(sim_snapshot::Error::LengthOutOfRange);
        }
        let mut state = RaceSessionCheckpointCodec::read(&mut input)?;
        let inputs = state
            .snapshot_inputs
            .as_ref()
            .ok_or(sim_snapshot::Error::InvalidText)?;
        // The selected circuit inputs are the wire source for this immutable
        // layout, including the capture's cached copy of the exit.
        state.incident_layout = inputs.incident_layout();
        if let (IncidentLayout::Selected(Some(exit)), Some(capture)) =
            (state.incident_layout, &mut state.incident_capture)
        {
            capture.first_corner_exit_s = exit;
        }
        input.finish()?;
        state
            .snapshot_validate_incident_structure()
            .map_err(|_| sim_snapshot::Error::InvalidText)?;
        Ok(Self {
            state,
            pool_settings,
        })
    }
}
/// A race cannot be captured in the requested snapshot mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// A failed, partially advanced or inconsistent incident capture is not a safe boundary.
    IncidentCaptureIncomplete,
    /// The race has been configured for a human driver.
    PlayerActive,
    /// The pool relies on a worker spawner that is unavailable in a snapshot.
    CustomStepPool,
    /// The session was not built through a supported race constructor.
    MissingInputs,
    /// The checkpoint does not match the caller's separately built race.
    IncompatibleInputs(Vec<&'static str>),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncidentCaptureIncomplete => f.write_str("incident capture/stewards checkpoint is not a completed successful observation boundary"),
            Self::PlayerActive => f.write_str("player sessions are outside the snapshot contract"),
            Self::CustomStepPool => {
                f.write_str("the step pool cannot be recreated from native worker settings")
            }
            Self::MissingInputs => f.write_str("snapshot is missing its construction inputs"),
            Self::IncompatibleInputs(fields) => write!(
                f,
                "snapshot construction inputs differ: {}",
                fields.join(", ")
            ),
        }
    }
}

impl std::error::Error for SnapshotError {}

impl RaceSession {
    pub(crate) fn with_snapshot_inputs(mut self, inputs: ResumeInputs) -> Self {
        self.snapshot_inputs = Some(inputs);
        self
    }

    /// Capture the construction identity expected when resuming this race.
    pub fn resume_inputs(&self) -> Result<ResumeInputs, SnapshotError> {
        if !self.incident_snapshot_ready() {
            return Err(SnapshotError::IncidentCaptureIncomplete);
        }
        let mut inputs = self
            .snapshot_inputs
            .clone()
            .ok_or(SnapshotError::MissingInputs)?;
        inputs.pool = self.snapshot_pool_settings()?;
        Ok(inputs)
    }

    fn snapshot_pool_settings(&self) -> Result<Option<(usize, u32)>, SnapshotError> {
        match self.world.snapshot_pool_settings() {
            None => Ok(None),
            Some(Some(settings)) => Ok(Some(settings)),
            Some(None) => Err(SnapshotError::CustomStepPool),
        }
    }

    /// Capture a race at tick zero or after a completed simulation step.
    pub fn save_state(&self) -> Result<SessionState, SnapshotError> {
        if !self.incident_snapshot_ready() {
            return Err(SnapshotError::IncidentCaptureIncomplete);
        }
        if self.player.is_some() {
            return Err(SnapshotError::PlayerActive);
        }
        if self.snapshot_inputs.is_none() {
            return Err(SnapshotError::MissingInputs);
        }
        let pool_settings = self.snapshot_pool_settings()?;
        Ok(SessionState {
            state: self.copy_for_snapshot(),
            pool_settings,
        })
    }

    /// Build a fresh race only after checking the caller's construction inputs.
    pub fn resume(expected: &ResumeInputs, state: &SessionState) -> Result<Self, SnapshotError> {
        let mut actual = state.state.resume_inputs()?;
        actual.pool = state.pool_settings;
        let differences = expected.differences(&actual);
        if !differences.is_empty() {
            return Err(SnapshotError::IncompatibleInputs(differences));
        }
        let mut session = state.state.copy_for_snapshot();
        session.take_course_strategy(expected);
        if let Some((threads, spin)) = state.pool_settings {
            session.set_step_pool(Some(Arc::new(StepPool::with_spin(threads, spin))));
        }
        Ok(session)
    }

    /// Encode the current continuation into a caller-owned comparison buffer.
    pub fn write_continuation(&self, bytes: &mut Vec<u8>) -> Result<(), sim_snapshot::Error> {
        if !self.incident_snapshot_ready() {
            return Err(sim_snapshot::Error::InvalidText);
        }
        use sim_snapshot::State;
        bytes.clear();
        let mut output = sim_snapshot::Encoder::new(bytes);
        self.snapshot_pool_settings()
            .map_err(|_| sim_snapshot::Error::InvalidText)?
            .write(&mut output)?;
        RaceSessionCheckpointCodec::write(self, &mut output)
    }

    /// Focused proof record: every dynamic field is encoded as before. The
    /// five large World construction payloads are replaced with a marker and
    /// separately returned as their actual canonical bytes, from the owner.
    /// This is not a saved checkpoint or a decodable public format.
    #[doc(hidden)]
    pub fn write_proof_continuation(
        &self,
        bytes: &mut Vec<u8>,
    ) -> Result<Vec<sim_snapshot::FrozenBinding>, sim_snapshot::Error> {
        if !self.incident_snapshot_ready() {
            return Err(sim_snapshot::Error::InvalidText);
        }
        use sim_snapshot::State;
        bytes.clear();
        let mut output = sim_snapshot::Encoder::new(bytes);
        self.snapshot_pool_settings()
            .map_err(|_| sim_snapshot::Error::InvalidText)?
            .write(&mut output)?;
        RaceSessionProofCodec::write(self, &mut output)?;
        self.world.snapshot_construction_bindings()
    }

    /// A saved state holds no circuit values of the strategy; the inputs of the new race do.
    fn take_course_strategy(&mut self, expected: &ResumeInputs) {
        let course = expected.course_strategy;
        if let Some(strategy) = self.pit.strategy_v2.as_mut() {
            strategy.course = course.0;
        }
        if let Some(inputs) = &mut self.snapshot_inputs {
            inputs.course_strategy = course;
        }
    }

    fn copy_for_snapshot(&self) -> Self {
        let Self {
            world,
            rc,
            wiring,
            pit,
            strategy,
            pit_def,
            rules,
            arm,
            green_tick,
            road_grid,
            classes,
            class_rules,
            last_class_flags,
            last_blue,
            cross,
            results,
            compound_id,
            strategy_v2,
            scheduled_retire,
            hazard_decided,
            hazard_latched,
            retire_tick,
            hold_start,
            last_hazards,
            decision_prev,
            passes,
            pass_watch,
            incident_flags,
            spectator_stall_review,
            player: _,
            incident_capture,
            incident_layout,
            snapshot_carry_over,
            snapshot_inputs,
        } = self;
        Self {
            world: world.copy_for_snapshot(),
            rc: rc.clone(),
            wiring: wiring.clone(),
            pit: pit.clone(),
            strategy: strategy.clone(),
            pit_def: *pit_def,
            rules: *rules,
            arm: *arm,
            green_tick: *green_tick,
            road_grid: road_grid.clone(),
            classes: classes.clone(),
            class_rules: *class_rules,
            last_class_flags: last_class_flags.clone(),
            last_blue: last_blue.clone(),
            cross: cross.clone(),
            results: results.clone(),
            compound_id: *compound_id,
            strategy_v2: *strategy_v2,
            scheduled_retire: scheduled_retire.clone(),
            hazard_decided: hazard_decided.clone(),
            hazard_latched: hazard_latched.clone(),
            retire_tick: retire_tick.clone(),
            hold_start: hold_start.clone(),
            last_hazards: *last_hazards,
            decision_prev: decision_prev.clone(),
            passes: passes.clone(),
            pass_watch: pass_watch.clone(),
            incident_flags: *incident_flags,
            spectator_stall_review: *spectator_stall_review,
            player: None,
            incident_capture: incident_capture.clone(),
            incident_layout: *incident_layout,
            snapshot_carry_over: *snapshot_carry_over,
            snapshot_inputs: snapshot_inputs.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pb2Config, StrategyArm};

    #[test]
    fn incident_snapshot_modes_and_incomplete_capture() {
        let make = || {
            RaceSession::new_with_config(
                include_str!("../../../assets/tracks/aoyama_ring.track.json"),
                include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
                include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
                42,
                StrategyArm::All,
                &Pb2Config::default(),
            )
            .unwrap()
        };
        let mut race = make();
        let off = race.resume_inputs().unwrap();
        assert!(race.save_state().is_ok());
        race.enable_contact_observation().unwrap();
        assert!(race
            .resume_inputs()
            .unwrap()
            .differences(&off)
            .contains(&"initial incident/stewards mode"));
        let saved = race.save_state().unwrap();
        assert!(matches!(
            RaceSession::resume(&off, &saved),
            Err(SnapshotError::IncompatibleInputs(_))
        ));
        let mut other = make();
        other.enable_incident_logging(true).unwrap();
        assert!(matches!(
            RaceSession::resume(&other.resume_inputs().unwrap(), &saved),
            Err(SnapshotError::IncompatibleInputs(_))
        ));
        let restored = RaceSession::resume(&race.resume_inputs().unwrap(), &saved).unwrap();
        assert!(!restored.stewards_enabled());
        assert_eq!(restored.contact_observation_status(), Ok(()));
        // Failure is not a completed observation boundary, even if no tick advanced.
        race.incident_capture.as_mut().unwrap().failure =
            Some(crate::IncidentCaptureError::InvalidEvidence);
        assert!(matches!(
            race.save_state(),
            Err(SnapshotError::IncidentCaptureIncomplete)
        ));
        let mut bytes = vec![42];
        assert!(race.write_continuation(&mut bytes).is_err());
        assert_eq!(bytes, vec![42]);
        assert!(race.write_proof_continuation(&mut bytes).is_err());
        assert_eq!(bytes, vec![42]);
    }

    #[test]
    fn incident_snapshot_rejects_future_history_and_wrong_cursor() {
        let mut race = RaceSession::new_with_config(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            42,
            StrategyArm::All,
            &Pb2Config {
                incident_log: true,
                stewards: true,
                ..Pb2Config::default()
            },
        )
        .unwrap();
        race.try_step_with_contact_observation(3).unwrap();
        let saved = race.save_state().unwrap();
        let bytes = saved.canonical_bytes().unwrap();
        let decoded = SessionState::from_canonical_bytes(&bytes).unwrap();
        assert_eq!(decoded.canonical_bytes().unwrap(), bytes);
        for corrupt in [0, 1] {
            let mut bad = SessionState::from_canonical_bytes(&bytes).unwrap();
            let cap = bad.state.incident_capture.as_mut().unwrap();
            if corrupt == 0 {
                cap.log.snapshot_corrupt_future_for_test();
            } else {
                cap.book
                    .as_mut()
                    .unwrap()
                    .snapshot_corrupt_cursor_for_test();
            }
            let raw = bad.canonical_bytes().unwrap();
            assert!(SessionState::from_canonical_bytes(&raw).is_err());
        }
    }

    #[test]
    fn incident_snapshot_official_result_boundary_fixture() {
        // Explicit checker-result fixture, not a claim of a full real race.
        let mut race = RaceSession::new_with_config(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            42,
            StrategyArm::All,
            &Pb2Config {
                incident_log: true,
                stewards: true,
                ..Pb2Config::app_gt3(true, 5).with_desktop_pits()
            },
        )
        .unwrap();
        race.try_step_with_contact_observation(3).unwrap();
        assert_eq!(race.pending_contact_count(), 0);
        let n = race.cars();
        let finish = super::super::CheckerFinish {
            laps: race.results.distance,
            tick: race.sim_tick(),
            within_tick: 0.5,
        };
        let mut rows = [None; super::super::CARS];
        rows[..n - 1].fill(Some(finish));
        race.results.observe(rows, |_, _| true);
        assert_eq!(race.official_status(), crate::OfficialStatus::Pending);
        let saved = race.save_state().unwrap();
        let raw = saved.canonical_bytes().unwrap();
        let decoded = SessionState::from_canonical_bytes(&raw).unwrap();
        let mut restored = RaceSession::resume(&race.resume_inputs().unwrap(), &decoded).unwrap();
        assert_eq!(
            race.official_classification(),
            restored.official_classification()
        );
        rows.fill(None);
        rows[n - 1] = Some(finish);
        race.results.observe(rows, |_, _| true);
        restored.results.observe(rows, |_, _| true);
        assert_eq!(race.official_status(), crate::OfficialStatus::Final);
        assert_eq!(
            race.official_classification(),
            restored.official_classification()
        );
        let final_bytes = race.save_state().unwrap().canonical_bytes().unwrap();
        assert_eq!(
            restored.save_state().unwrap().canonical_bytes().unwrap(),
            final_bytes
        );
        let decoded = SessionState::from_canonical_bytes(&final_bytes).unwrap();
        let final_restored = RaceSession::resume(&race.resume_inputs().unwrap(), &decoded).unwrap();
        assert_eq!(
            final_restored.official_classification(),
            race.official_classification()
        );
    }

    #[test]
    fn persona_wire_roundtrip_keeps_effective_policy_and_roster() {
        let mut race = RaceSession::new_with_config(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            0x6C0A_0051,
            StrategyArm::All,
            &Pb2Config {
                personas: Some(31),
                abilities: true,
                ..Pb2Config::app_gt3(true, 5).with_desktop_pits()
            },
        )
        .unwrap();
        race.step(180);
        let bytes = race.save_state().unwrap().canonical_bytes().unwrap();
        let decoded = SessionState::from_canonical_bytes(&bytes).unwrap();
        assert_eq!(decoded.canonical_bytes().unwrap(), bytes);
        let mut restored = RaceSession::resume(&race.resume_inputs().unwrap(), &decoded).unwrap();
        assert!((0..restored.cars()).all(|i| restored
            .world()
            .driver(sim_core::VehicleId(i))
            .unwrap()
            .persona_battle_enabled()));
        race.step(12);
        restored.step(12);
        assert_eq!(
            race.save_state().unwrap().canonical_bytes().unwrap(),
            restored.save_state().unwrap().canonical_bytes().unwrap()
        );
    }

    #[test]
    fn codec_roundtrip_can_resume_a_warm_gt3_race() {
        let mut race = RaceSession::new_with_config(
            include_str!("../../../assets/tracks/aoyama_ring.track.json"),
            include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
            include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
            0x6C0A_0051,
            StrategyArm::All,
            &Pb2Config::app_gt3(true, 5).with_desktop_pits(),
        )
        .unwrap();
        race.step(230);
        let bytes = race.save_state().unwrap().canonical_bytes().unwrap();
        let decoded = SessionState::from_canonical_bytes(&bytes).unwrap();
        assert_eq!(decoded.tick(), 230);
        assert!(decoded.canonical_bytes().unwrap() == bytes);
        let mut branch = RaceSession::resume(&race.resume_inputs().unwrap(), &decoded).unwrap();
        for _ in 0..30 {
            race.step(1);
            branch.step(1);
            assert_eq!(
                race.save_state().unwrap().canonical_bytes().unwrap(),
                branch.save_state().unwrap().canonical_bytes().unwrap(),
                "tick {}",
                race.sim_tick(),
            );
        }
    }
}

impl RaceSession {
    // Cheap admission check; no history scan on each proof tick. Failed
    // captures are not valid completed simulation boundaries.
    fn incident_snapshot_ready(&self) -> bool {
        let mode = (self.incident_capture.is_some(), self.stewards_enabled());
        let bound_layout = self
            .snapshot_inputs
            .as_ref()
            .map_or(IncidentLayout::Legacy, ResumeInputs::incident_layout);
        let exit = match (self.incident_layout, bound_layout) {
            (IncidentLayout::Legacy, IncidentLayout::Legacy) => {
                Some(super::LEGACY_FIRST_CORNER_EXIT_S)
            }
            (IncidentLayout::Selected(None), IncidentLayout::Selected(None)) => None,
            (IncidentLayout::Selected(Some(exit)), IncidentLayout::Selected(Some(bound)))
                if exit.to_bits() == bound.to_bits()
                    && exit.is_finite()
                    && (0.0..self.world.track().length()).contains(&exit)
                    && exit != self.world.track().start_finish_s() =>
            {
                Some(exit)
            }
            _ => return false,
        };
        if self
            .snapshot_inputs
            .as_ref()
            .is_some_and(|x| x.incident_mode() != mode)
        {
            return false;
        }
        match &self.incident_capture {
            None => !self.world.snapshot_contact_capture_present(),
            Some(c) => {
                exit.is_some_and(|exit| exit.to_bits() == c.first_corner_exit_s.to_bits())
                    && c.failure.is_none()
                    && if self.sim_tick() == 0 {
                        !self.world.snapshot_contact_capture_present()
                    } else {
                        self.world.snapshot_contact_capture_completed()
                    }
                    && c.log.snapshot_boundary(self.cars(), self.sim_tick())
            }
        }
    }

    fn snapshot_validate_incident_structure(&self) -> Result<(), &'static str> {
        if !self.incident_snapshot_ready() {
            return Err("incident capture incomplete or configuration differs");
        }
        let Some(c) = &self.incident_capture else {
            return Ok(());
        };
        let n = self.cars();
        let tick = self.sim_tick();
        self.world.snapshot_validate_contact_capture()?;
        c.log
            .snapshot_validate(n, tick, self.world.track().length())?;
        if c.first_corner.len() != n
            || c.first_corner.iter().any(|f| !f.snapshot_valid())
            || c.vehicles.len() != if tick == 0 { 0 } else { n }
            || c.ranks.len() != c.vehicles.len()
            || c.ranks.iter().any(|id| id.0 >= n)
            || c.ranks
                .iter()
                .enumerate()
                .any(|(i, id)| c.ranks[..i].contains(id))
            || !c.log.snapshot_latest_batch(&c.contacts, &c.vehicles)
        {
            return Err("incident capture last batch or car references");
        }
        // The world and session records come from the same last four solver
        // substeps. Cross-check their complete evidence mapping, not a peak.
        let mut last = self
            .world
            .last_contact_substeps()
            .iter()
            .map(|item| {
                let p = item.pair;
                crate::incidents::ContactSample {
                    a: p.a,
                    b: p.b,
                    substep: item.substep,
                    force_n: p.force_n,
                    closing_mps: p.closing_mps,
                    depth_m: p.depth_m,
                    point: [p.point.x, p.point.y, p.point.z],
                    normal: [p.normal.x, p.normal.y, p.normal.z],
                    force_a: [p.wrench_a.force.x, p.wrench_a.force.y, p.wrench_a.force.z],
                    force_b: [p.wrench_b.force.x, p.wrench_b.force.y, p.wrench_b.force.z],
                    local_x_a: p.local_x_a,
                    local_x_b: p.local_x_b,
                    length_a: p.length_a,
                    length_b: p.length_b,
                    signed_delta_s: p.signed_delta_s,
                }
            })
            .collect::<Vec<_>>();
        last.sort_unstable_by_key(|s| (s.a, s.b, s.substep));
        if last != c.contacts {
            return Err("incident world/session contact batch mismatch");
        }
        if let Some(book) = &c.book {
            book.snapshot_validate(n, c.log.incident_views())?;
        }
        Ok(())
    }
}
