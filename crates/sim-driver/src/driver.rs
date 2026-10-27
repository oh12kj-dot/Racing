//! [`Driver`] — 4 層を順に回して [`ControlInput`] を 1 つ返す唯一の公開エントリ。
//!
//! `&mut self` を取る公開メソッドは [`Driver::update`] **だけ**
//! （`sim-vehicle` の `Vehicle::step` と同じ規律）。[`sim_vehicle::VehicleState`] は
//! `&` で受け取るのみで、書き換える経路を作らない。

use crate::blue_flag::{BlueFlagSignal, BlueFlagStatus, BlueFlagTransport};
use crate::controller::Controller;
use crate::decision::{Decision, DriverIntent, HazardContext};
use crate::engagement::{
    find_lead, lead_laterally_clear, s_min, EngagementBelief, EngagementInput, EngagementMachine,
    EngagementStatus, PassAttempt,
};
use crate::lateral::PathOwner;
use crate::lock_release::LockRelease;
use crate::model::{DriverModel, DriverModelError, DriverState};
use crate::perception::{
    NeighbourTruth, PerceivedGap, PerceivedSelf, PerceivedTraffic, Perception, TrafficPerception,
    TRAFFIC_K,
};
use crate::planner::{Plan, Planner};
use crate::snapshot::{SnapshotBuffer, TrafficSnapshot};
use crate::yielding::{YieldInput, YieldMachine};
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::{wrap_angle, Rng, Vec3};
use sim_track::{Track, TrackCoord};
use sim_vehicle::AeroWake;
use sim_vehicle::{ControlInput, VehicleParams, VehicleState, WheelIndex};
use std::collections::VecDeque;

/// 車体スリップ角がこの値（[rad]）を超えた tick は「クリーンでない」とみなす。
const CLEAN_SIDESLIP_MAX: f64 = 0.20;
/// `grip_usage_max` がこの値を超えた tick は「クリーンでない」とみなす。
const CLEAN_GRIP_MAX: f64 = 1.05;
/// `error_rate = 1.0` のときのミス発生率 [Hz]。
const MISTAKE_RATE_HZ: f64 = 0.30;
/// ミス発生時の操舵バイアスの標準偏差 [rad]（road wheel angle）。
const MISTAKE_STEER_SIGMA: f64 = 0.010;
/// ミス発生時のブレーキバイアスの標準偏差（`0..1` 相当）。
const MISTAKE_BRAKE_SIGMA: f64 = 0.05;

/// 1 tick の観測。**すべて読み出し専用の借用**。
pub struct DriverObservation<'a> {
    /// Absolute simulation decision tick, shared with authority orchestration.
    pub sim_tick: u64,
    /// Discrete authority refresh; transport only until maneuver policy is frozen.
    pub blue_flag: Option<BlueFlagSignal>,
    /// トラック幾何。
    pub track: &'a Track,
    /// 走行可能域。
    pub corridor: &'a Corridor,
    /// 目標トラジェクトリ。
    pub trajectory: &'a Trajectory,
    /// 速度プロファイル。
    pub speed_profile: &'a SpeedProfile,
    /// 自車の物理状態（読み出しのみ）。
    pub state: &'a VehicleState,
    /// 呼び出し側（TASK-2-3 では `sim-core`）が `world_to_track` で求めた真値。
    pub coord: TrackCoord,
    /// 同一 tick の全車の真値（自車含む・TASK-3-8）。呼び出し側は自車を除く前処理を
    /// 行わず、そのまま渡してよい（[`Perception::update`] のドキュメント参照）。
    pub neighbours: &'a [NeighbourTruth],
    /// This car's identity among the race cars (`NeighbourTruth::id` of the ego).
    /// Used only to exclude the ego from the full delayed traffic snapshot
    /// (TASK-4-8 B2-2); it does not influence any existing output.
    pub ego_id: u32,
    /// Number of cars in the race, the bound and coverage target of the full
    /// delayed traffic snapshot (TASK-4-8 B2-2).
    pub race_car_count: u32,
    /// 基準線からの目標横オフセット [m]（TASK-4-4）。AI 出力の直接操作ではなく、
    /// Planner がこれを起点にオフセット経路の遷移を作る（原則 1 適合）。
    /// Phase 4 では常に `0.0`（TASK-4-7 で Decision 由来の値へ付け替える可能性あり）。
    pub target_offset_m: f64,
    /// 自車の traffic 候補（TASK-4-7b）。`sim-core` の traffic 索引が組む。無効時・
    /// 単独時は空スライス。
    pub traffic_candidates: &'a [NeighbourTruth],
    /// 自車半長 [m]（TASK-4-7b）。
    pub ego_half_length: f64,
    /// 自車半幅 [m]（TASK-4-7b）。
    pub ego_half_width: f64,
    /// 直前の物理 tick で自車へ実際に渡されたウェイク。TASK-4-6b では
    /// 縦方向の制動能力だけがこれを読む。
    pub own_aero_wake: AeroWake,
    /// Confirmed laps of every race car, indexed by `NeighbourTruth::id` (race-public
    /// timing data, Phase 5 Amendment 7). Read only to tell whether an opponent is a lap
    /// down (`laps_completed[id] < laps_completed[ego_id]`); an empty slice or a missing
    /// index means unknown, which counts as not lapped.
    pub laps_completed: &'a [u32],
}

/// Driver AI 本体。
pub struct Driver {
    blue_flag: BlueFlagTransport,
    model: DriverModel,
    state: DriverState,
    envelope: PerformanceEnvelope,
    perception: Perception,
    traffic: TrafficPerception,
    /// Full all-car delayed snapshot ring (B2-2). Separate from `traffic`; draws no
    /// random numbers and is read only through [`Driver::traffic_snapshot`].
    snapshots: SnapshotBuffer,
    /// Blue-flag yielding state machine (B2-3). Idle and inert without a signal.
    yielding: YieldMachine,
    /// Phase 5 engagement belief (attacker Assess/Pressure/Setup). Inert (no output, no
    /// state touched) unless the driver is Following a lead.
    engagement: EngagementMachine,
    last_sim_tick: u64,
    decision: Decision,
    planner: Planner,
    controller: Controller,
    /// Front-lock release (tactile delay line + rule). Applied to the finished
    /// Controller brake only; draws no random numbers.
    lock_release: LockRelease,
    stab_buffer: VecDeque<PerceivedSelf>,
    stab_capacity: usize,
    rng_mistake: Rng,
    rng_precision: Rng,
    // --- 読み出しキャッシュ ---
    last_intent: DriverIntent,
    last_plan: Plan,
    last_perceived: PerceivedSelf,
    last_gap: Option<PerceivedGap>,
    last_traffic: PerceivedTraffic,
    last_input: ControlInput,
}

impl Driver {
    /// `VehicleParams` から [`PerformanceEnvelope`] を内部で 1 度だけ導出する。
    ///
    /// `rng` は「このドライバー個体の」系列（呼び出し側が `race.derive("driver:NN")`
    /// などで用意する）。ここから `derive` で 5 本の副系列へ分ける（TASK-4-7b で
    /// `"traffic"` を追加）。**`update` の中では `derive` を呼ばない**（派生順非依存なので
    /// 生成順序を変えても系列は一致する。T-AI-08）。
    pub fn new(
        model: DriverModel,
        params: &VehicleParams,
        rng: Rng,
    ) -> Result<Driver, DriverModelError> {
        model.validate()?;
        let perception = Perception::new(&model, rng.derive("perception"));
        let traffic = TrafficPerception::new(&model, rng.derive("traffic"));
        let decision = Decision::new(rng.derive("decision"));
        let controller = Controller::new(&model, params);
        let mut planner = Planner::new();
        planner.set_settle_bandwidth(controller.lateral_gains());
        let stab_capacity = perception.stabilisation_delay_ticks() + 1;
        let preview_delay = perception.preview_delay_ticks();
        Ok(Driver {
            blue_flag: BlueFlagTransport::new(preview_delay),
            model,
            state: DriverState::initial(),
            envelope: PerformanceEnvelope::from_params(params),
            perception,
            traffic,
            snapshots: SnapshotBuffer::new(preview_delay),
            yielding: YieldMachine::new(),
            engagement: EngagementMachine::new(),
            last_sim_tick: 0,
            decision,
            planner,
            controller,
            lock_release: LockRelease::new(),
            stab_buffer: VecDeque::with_capacity(stab_capacity),
            stab_capacity,
            rng_mistake: rng.derive("mistake"),
            rng_precision: rng.derive("precision"),
            last_intent: DriverIntent {
                mode: crate::DriverMode::FreeAir,
                target_gap: 0.0,
                engagement: 0.0,
                risk_budget: 0.5,
                w_reference: 1.0,
                w_defensive: 0.0,
                w_overtake: 0.0,
                avoidance: None,
            },
            last_plan: Plan::zeroed(),
            last_perceived: PerceivedSelf::zeroed(),
            last_gap: None,
            last_traffic: PerceivedTraffic {
                cars: [None; TRAFFIC_K],
            },
            last_input: ControlInput::default(),
        })
    }

    /// **1 Simulation Tick（[`SIM_DT`] 固定）進める。`dt` を引数に取らない。**
    ///
    /// 内部順序（決定性のため固定）:
    /// 真値の組み立て → `Perception::update` → Decision → Planner → Controller
    /// → confidence / ミス更新 → 返却。
    pub fn update(&mut self, obs: &DriverObservation<'_>) -> ControlInput {
        self.blue_flag.update(obs.sim_tick, obs.blue_flag);
        // Full delayed traffic snapshot (B2-2): store-only, no RNG, no output effect.
        self.snapshots
            .push(obs.sim_tick, obs.ego_id, obs.race_car_count, obs.neighbours);
        self.last_sim_tick = obs.sim_tick;
        let truth = self.assemble_truth(obs);

        // Perception: 予見経路（遅延 + 低域ノイズ）。前走車の認知（TASK-3-8）も
        // ここで一緒に生成する——decision/planner には認知後の `gap` だけを渡し、
        // `obs.neighbours`（生の他車真値）を直接渡さない（原則 4・5・§8.2 承認範囲）。
        let (perceived, gap) = self.perception.update(&truth, obs.neighbours, obs.track);
        // Traffic 知覚（TASK-4-7b）: 既存の Perception/gap とは独立の新しい経路。
        let traffic = self
            .traffic
            .update(truth.s, truth.speed, obs.traffic_candidates, obs.track);
        // 安定化経路: 遅延 0 の最新真値を短いバッファに通す（0.08 s 相当）。
        self.stab_buffer.push_front(self.perception.latest());
        while self.stab_buffer.len() > self.stab_capacity {
            self.stab_buffer.pop_back();
        }
        let stab_idx = self
            .perception
            .stabilisation_delay_ticks()
            .min(self.stab_buffer.len().saturating_sub(1));
        let stabilise = self.stab_buffer[stab_idx];

        // Decision → Planner → Controller。
        let hazard_ctx = HazardContext {
            track: obs.track,
            trajectory: obs.trajectory,
            corridor: obs.corridor,
            speed_profile: obs.speed_profile,
            envelope: &self.envelope,
            committed_offset: self.last_plan.offset.map(|o| o.lateral),
            scenario_offset: obs.target_offset_m,
            ego_half_length: obs.ego_half_length,
            ego_half_width: obs.ego_half_width,
            preview_delay_s: self.perception.preview_delay_ticks() as f64 * SIM_DT,
            own_aero_wake: obs.own_aero_wake,
        };
        let intent = self.decision.update(
            &self.model,
            &self.state,
            &perceived,
            gap,
            &traffic,
            &hazard_ctx,
        );
        // BlueFlag yielding state machine (B2-3). Without a signal it is Idle and
        // returns `YieldOutput::NONE` without touching anything.
        let snapshots = &self.snapshots;
        let sim_tick = obs.sim_tick;
        let snapshot_fn = move || snapshots.snapshot(sim_tick);
        let yield_out = self.yielding.step(
            &YieldInput {
                tick: obs.sim_tick,
                signal: self.blue_flag.status(),
                delay_ticks: self.perception.preview_delay_ticks(),
                avoidance_active: intent.avoidance.is_some(),
                track: obs.track,
                corridor: obs.corridor,
                trajectory: obs.trajectory,
                speed_profile: obs.speed_profile,
                envelope: &self.envelope,
                perceived: &perceived,
                snapshot: &snapshot_fn,
                reaction_time: self.model.reaction_time,
                ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width,
                scenario_offset: obs.target_offset_m,
            },
            &mut self.planner,
        );
        // Phase 5 engagement (P5-1g): attacker Assess/Pressure/Setup. Suppressed whenever a
        // higher-priority lateral owner is active or could become so (Avoidance, any
        // non-Idle blue-flag state).
        let engagement_out = self.engagement.step(
            &EngagementInput {
                tick: obs.sim_tick,
                mode: intent.mode,
                suppressed: intent.avoidance.is_some() || self.yielding.is_active(),
                gap,
                perceived: &perceived,
                snapshot: &snapshot_fn,
                track: obs.track,
                corridor: obs.corridor,
                trajectory: obs.trajectory,
                speed_profile: obs.speed_profile,
                envelope: &self.envelope,
                model: &self.model,
                ego_half_length: obs.ego_half_length,
                ego_half_width: obs.ego_half_width,
                held_up_speeds: self.planner.held_up_speeds(),
                opponent_laps_down: &|id| match (
                    obs.laps_completed.get(obs.ego_id as usize),
                    obs.laps_completed.get(id as usize),
                ) {
                    (Some(ego), Some(other)) => other < ego,
                    _ => false,
                },
                scenario_offset: obs.target_offset_m,
            },
            &mut self.planner,
        );
        // 調停（R8）: Avoidance > BlueFlag > Engagement > Scenario。いずれも非活性なら
        // `obs.target_offset_m` がそのまま通る（原則 1 適合・AI 出力の直接操作ではない）。
        let (target_offset, target_owner) = arbitrate_lateral(
            intent.avoidance.and_then(|a| a.lateral_target),
            yield_out.target,
            engagement_out.target,
            obs.target_offset_m,
        );
        // 新規開始する横経路の所有者タグ（値・分岐には影響しない。TASK-4-8 B2-1）。
        self.planner.set_target_owner(target_owner);
        // The abort cap of an engagement pass is min-composed with the blue-flag cap.
        self.planner
            .set_speed_cap(match (yield_out.cap, engagement_out.speed_cap) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            });
        // Pressure close-up (Phase 5 Amendment 6): the Pressure longitudinal rule replaces Following.
        self.planner.set_pressure_hold(engagement_out.pressure_hold);
        self.planner.set_pressure_lead(engagement_out.pressure_lead);
        self.planner
            .set_pressure_extra_gap(engagement_out.pressure_extra_gap);
        self.planner.set_pass_pace(engagement_out.pass_pace);
        // Safe-distance cap (Amendment 9 correction): is ego laterally clear of the
        // Following lead (the delayed snapshot's car by the perception rule)? Unknown counts
        // as not clear.
        let following_overlapping = gap.is_some() && {
            let snapshot = snapshot_fn();
            snapshot.issue().is_some()
                || find_lead(
                    &snapshot,
                    obs.track,
                    obs.track.wrap_s(perceived.s),
                    perceived.t,
                )
                .is_none_or(|lead| {
                    !lead_laterally_clear(
                        obs.track,
                        obs.trajectory,
                        &perceived,
                        obs.ego_half_length,
                        obs.ego_half_width,
                        s_min(self.model.risk_tolerance),
                        lead,
                    )
                })
        };
        self.planner.set_lead_overlapping(
            following_overlapping,
            if engagement_out.pressure_lead.is_some() {
                engagement_out.pressure_overlapping
            } else {
                following_overlapping
            },
        );
        let plan = self.planner.update(
            &intent,
            &perceived,
            obs.trajectory,
            obs.corridor,
            obs.speed_profile,
            obs.track,
            &self.envelope,
            &self.model,
            self.state.confidence,
            gap,
            target_offset,
            obs.own_aero_wake,
        );
        let mut input = self.controller.update(
            &plan,
            &perceived,
            &stabilise,
            obs.trajectory,
            obs.track,
            &self.state,
            &mut self.rng_precision,
            obs.own_aero_wake,
        );
        // Front-lock release (docs/phase-4-lock-release.md): the driver feels a front
        // lock-up (true slip, read-only from the state, 3-tick tactile delay) and lifts
        // the pedal. Applied after every Controller cap / rate limit; only lowers.
        let front_slip = obs.state.wheels[WheelIndex::FrontLeft as usize]
            .slip_ratio
            .abs()
            .max(
                obs.state.wheels[WheelIndex::FrontRight as usize]
                    .slip_ratio
                    .abs(),
            );
        input.brake = self
            .lock_release
            .apply(front_slip, stabilise.speed, input.brake);

        // confidence / ミス更新（次 tick 以降に効く。真値で判定する）。
        let clean = truth.within_limits
            && truth.grip_usage_max < CLEAN_GRIP_MAX
            && truth.sideslip.abs() < CLEAN_SIDESLIP_MAX;
        self.maybe_make_mistake();
        self.state.advance(clean);

        self.last_intent = intent;
        self.last_plan = plan;
        self.last_perceived = perceived;
        self.last_gap = gap;
        self.last_traffic = traffic;
        self.last_input = input;
        input
    }

    /// [`sim_vehicle::VehicleState`] と `coord` から「真値の [`PerceivedSelf`]」を組む。
    fn assemble_truth(&self, obs: &DriverObservation<'_>) -> PerceivedSelf {
        let s = obs.track.wrap_s(obs.coord.s);
        let speed = obs.state.forward_speed();

        // 車体ヨー誤差 = 車体ヨー − トラック接線ヨー − トラジェクトリ接線オフセット。
        let frame = obs.track.frame_at(s);
        let track_tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
        // TASK-2-26 §3-6: `Trajectory::heading_offset_at` に一本化（Controller の
        // Pure Pursuit 変換と定義を共有する）。旧・逐語インライン式とビット一致。
        let traj_heading = obs.trajectory.heading_offset_at(s);
        let heading_error = wrap_angle(obs.state.yaw() - track_tan_yaw - traj_heading);

        // 車体スリップ角 beta。+ で「速度ベクトルが車体前方の右側」= 逆操舵は右（road angle 負）。
        let v: Vec3 = obs.state.velocity;
        let sideslip = if speed.abs() < 0.5 {
            0.0
        } else {
            let v_fwd = v.dot(obs.state.forward());
            let v_right = v.dot(obs.state.right());
            v_right.atan2(v_fwd.max(1e-3))
        };

        let grip_usage_max = WheelIndex::ALL
            .iter()
            .map(|&w| obs.state.wheels[w as usize].grip_usage)
            .fold(0.0_f64, f64::max);

        PerceivedSelf {
            s,
            t: obs.coord.t,
            speed,
            heading_error,
            sideslip,
            yaw_rate: obs.state.angular_velocity.y,
            grip_usage_max,
            within_limits: obs.track.is_within_limits(obs.coord),
        }
    }

    /// `error_rate` の確率でミスバイアスを発生させる（「原因」への作用）。
    fn maybe_make_mistake(&mut self) {
        let p_tick =
            (self.model.error_rate.clamp(0.0, 1.0) * MISTAKE_RATE_HZ * SIM_DT).clamp(0.0, 1.0);
        if p_tick > 0.0 && self.rng_mistake.bool_with_probability(p_tick) {
            let spread = (1.0 - self.model.consistency).clamp(0.0, 1.0) + 0.25;
            self.state.mistake_steer_bias =
                self.rng_mistake.normal(0.0, MISTAKE_STEER_SIGMA * spread);
            self.state.mistake_brake_bias =
                self.rng_mistake.normal(0.0, MISTAKE_BRAKE_SIGMA * spread);
            self.state.ticks_since_mistake = 0;
        }
    }

    /// 能力値（読み出し）。
    pub fn model(&self) -> &DriverModel {
        &self.model
    }
    /// Latest discrete authority perception; no yielding/compliance assertion.
    pub fn blue_flag_status(&self) -> BlueFlagStatus {
        BlueFlagStatus {
            yielding: self.yielding.status(),
            ..self.blue_flag.status()
        }
    }
    /// 動的状態（読み出し）。
    pub fn driver_state(&self) -> &DriverState {
        &self.state
    }
    /// 直近の意図（読み出し）。
    pub fn intent(&self) -> &DriverIntent {
        &self.last_intent
    }
    /// 直近の計画（読み出し）。
    pub fn plan(&self) -> &Plan {
        &self.last_plan
    }
    /// 直近の認知自車状態（読み出し）。
    pub fn perceived(&self) -> &PerceivedSelf {
        &self.last_perceived
    }
    /// 直近の認知された前走車との関係（読み出し・TASK-3-8）。
    pub fn gap(&self) -> Option<PerceivedGap> {
        self.last_gap
    }
    /// 直近の認知された traffic（読み出し・TASK-4-7b）。ラッチ中の `id` は
    /// `intent().avoidance` と `intent().mode` から読める。
    pub fn traffic(&self) -> PerceivedTraffic {
        self.last_traffic
    }
    /// The full delayed all-car traffic snapshot for the latest decision tick
    /// (TASK-4-8 B2-2): every other car as it was exactly `preview_delay` ticks
    /// earlier, with explicit completeness. Read-only; independent of
    /// [`Driver::traffic`].
    pub fn traffic_snapshot(&self) -> TrafficSnapshot {
        self.snapshots.snapshot(self.last_sim_tick)
    }
    /// 直近の出力（読み出し）。
    pub fn last_input(&self) -> ControlInput {
        self.last_input
    }
    /// `(v_target_free, v_target_used)` of the latest Planner update [m/s] (Phase 5
    /// Amendment 2): the target without the Following gap term, and the actual target.
    /// Read-only.
    pub fn target_speeds(&self) -> (f64, f64) {
        self.planner.target_speeds()
    }

    /// This driver's engagement belief (Phase 5, ADR-0009), if any. Read-only; built
    /// only from this driver's delayed perception.
    pub fn engagement(&self) -> Option<EngagementBelief> {
        self.engagement.belief()
    }
    /// Engagement telemetry: the belief, the latest gain estimate, the issued offset
    /// target and the counters. Read-only.
    pub fn engagement_status(&self) -> EngagementStatus {
        self.engagement.status()
    }
    /// The straight-line pass attempts of this driver so far (Phase 5 P5-2). Read-only
    /// telemetry; nothing reads it back.
    pub fn pass_attempts(&self) -> &[PassAttempt] {
        self.engagement.attempts()
    }
}

/// Lateral target arbitration (Phase 5): Avoidance > BlueFlag > Engagement >
/// Scenario. The first present target wins; the scenario target is the fallback.
pub(crate) fn arbitrate_lateral(
    avoidance: Option<f64>,
    blue_flag: Option<f64>,
    engagement: Option<f64>,
    scenario: f64,
) -> (f64, PathOwner) {
    match avoidance {
        Some(lt) => (lt, PathOwner::Avoidance),
        None => match blue_flag {
            Some(t) => (t, PathOwner::BlueFlag),
            None => match engagement {
                Some(t) => (t, PathOwner::Engagement),
                None => (scenario, PathOwner::Scenario),
            },
        },
    }
}

#[cfg(test)]
mod arbitration_tests {
    use super::*;

    #[test]
    fn priority_is_avoidance_blue_flag_engagement_scenario() {
        let all = arbitrate_lateral(Some(1.0), Some(2.0), Some(3.0), 4.0);
        assert_eq!(all, (1.0, PathOwner::Avoidance));
        let no_avoidance = arbitrate_lateral(None, Some(2.0), Some(3.0), 4.0);
        assert_eq!(no_avoidance, (2.0, PathOwner::BlueFlag));
        let engagement = arbitrate_lateral(None, None, Some(3.0), 4.0);
        assert_eq!(engagement, (3.0, PathOwner::Engagement));
        let scenario = arbitrate_lateral(None, None, None, 4.0);
        assert_eq!(scenario, (4.0, PathOwner::Scenario));
    }

    #[test]
    fn lower_owners_never_override_higher_ones() {
        // Every present subset: the winner is the highest-priority present one.
        for mask in 0u8..8 {
            let a = (mask & 1 != 0).then_some(10.0);
            let b = (mask & 2 != 0).then_some(20.0);
            let e = (mask & 4 != 0).then_some(30.0);
            let (t, owner) = arbitrate_lateral(a, b, e, 40.0);
            let expect = if a.is_some() {
                (10.0, PathOwner::Avoidance)
            } else if b.is_some() {
                (20.0, PathOwner::BlueFlag)
            } else if e.is_some() {
                (30.0, PathOwner::Engagement)
            } else {
                (40.0, PathOwner::Scenario)
            };
            assert_eq!((t, owner), expect, "mask {mask:03b}");
        }
    }
}
