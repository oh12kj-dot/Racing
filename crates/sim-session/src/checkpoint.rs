use super::RaceSession;
use sim_core::pool::StepPool;
use std::{fmt, sync::Arc};

/// Opaque, reusable, in-memory snapshot taken at a completed simulation tick.
pub struct SessionState {
    state: RaceSession,
    pool_settings: Option<(usize, u32)>,
}

/// A race cannot be captured in the requested snapshot mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// The race has been configured for a human driver.
    PlayerActive,
    /// The pool relies on a worker spawner that is unavailable in a snapshot.
    CustomStepPool,
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PlayerActive => "player sessions are outside the snapshot contract",
            Self::CustomStepPool => "the step pool cannot be recreated from native worker settings",
        })
    }
}

impl std::error::Error for SnapshotError {}

impl RaceSession {
    /// Capture a race at tick zero or after a completed simulation step.
    pub fn save_state(&self) -> Result<SessionState, SnapshotError> {
        if self.player.is_some() {
            return Err(SnapshotError::PlayerActive);
        }
        let pool_settings = match self.world.snapshot_pool_settings() {
            None => None,
            Some(Some(settings)) => Some(settings),
            Some(None) => return Err(SnapshotError::CustomStepPool),
        };
        Ok(SessionState {
            state: self.copy_for_snapshot(),
            pool_settings,
        })
    }

    /// Build a fresh race from a checkpoint and its captured construction data.
    pub fn resume(state: &SessionState) -> Self {
        let mut session = state.state.copy_for_snapshot();
        if let Some((threads, spin)) = state.pool_settings {
            session.set_step_pool(Some(Arc::new(StepPool::with_spin(threads, spin))));
        }
        session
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
        }
    }
}
