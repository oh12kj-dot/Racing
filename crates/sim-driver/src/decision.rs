//! Decision 層 — ドライバーモード（FreeAir / Following / Avoiding）と Avoidance。
//!
//! モード遷移のヒステリシスと最小滞在時間の**仕組み**を持つ。`Following` は縦の
//! 相互作用則の車間調整 `v_G`（[`crate::interaction`]）が効いている状態、`Avoiding` は
//! 緊急回避の横移動（`evaluate_lateral_target`）が効いている状態である。Avoidance は
//! **横だけ**で、速度の規則を持たない（制動は `v_S` が受け持つ。ADR-0011 §4）。

use sim_math::DetMath;

mod hazard;
pub(crate) use hazard::eye::centreline_curvature;
pub(crate) use hazard::{
    bound_pedal, flagged, near_hazard, pedal_cut, queue_cap, EyePass, EyeSteer, NearHazard,
    RetireStop, CRAWL_MPS,
};

use crate::interaction::{
    bumper_gap, look_ahead, predicted_drift, required_decel, GapLaw, Interaction, PathCtx,
    HOLD_EXTRA_MARGIN_M, IN_PATH_MARGIN_M,
};
use crate::lateral::LateralPath;
use crate::model::DriverModel;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::planner::offset_transition_length;
use crate::traffic_gate::projected_half_extents;
use crate::traffic_view::TrafficView;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::{clamp, lerp, saturate, wrap_angle};
use sim_track::Track;

/// `ARCHITECTURE.md` §6 のドライバーモード。判別子は固定（WASM の telemetry と画面の表示名が
/// 番号で対応する）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverMode {
    /// フリーエア（前走車の影響なし）。
    FreeAir = 0,
    /// 追走。
    Following = 1,
    /// 接触回避。
    Avoiding = 5,
    /// コースオフからの復帰。
    Recovering = 6,
}

/// Decision 層の出力。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriverIntent {
    /// 現在のモード。
    pub mode: DriverMode,
    /// 通常の目標車間時間 `h` [s]（`DriverModel` から創発。`Following` かどうかに関わらず
    /// 常に有効な値を持つ。Pressure の時間車間は [`crate::interaction::GapLaw`]）。
    pub target_gap: f64,
    /// 回避要求（TASK-4-7b）。`self.mode == Avoiding` のときだけ `Some`。
    pub avoidance: Option<AvoidanceRequest>,
}

/// モードの最小滞在 tick 数（ヒステリシス）。
const MIN_DWELL_TICKS: u64 = 30;

/// 目標車間時間 [s]。`racecraft`/`risk_tolerance`/`aggression` が低いドライバー
/// （慎重）の値。TASK-3-8: 車間は `DriverModel` から創発させる（`CLAUDE.md` 原則 3・
/// 定数で一律の車間を与えてはならない）ため、これ自体は「能力 0 側の端点」にすぎない。
pub(crate) const TARGET_GAP_TIME_CAUTIOUS_S: f64 = 0.9;
/// 同（能力 1 側・自信のあるドライバーはより短い車間で追走する）。
const TARGET_GAP_TIME_CONFIDENT_S: f64 = 0.4;
/// ブルーフラッグの発動距離（`yielding.rs::follow_exit_range`）の基準車間 [m]。
/// 事前登録済みの authority 値なので値は変えない。Driver の `Following` の目標車間は
/// `D0_M + h v`（`interaction.rs`）で、これとは別の量。ブルーフラッグ専用。
pub(crate) const BLUE_FLAG_INIT_GAP_M: f64 = 6.0;
/// `Following` へ入るしきい値（目標車間に対する倍率）。
const FOLLOW_ENTER_FACTOR: f64 = 1.0;
/// `Following` から抜けるしきい値（`ENTER` より大きいヒステリシス）。
pub(crate) const FOLLOW_EXIT_FACTOR: f64 = 1.5;

// ============================================================= Avoidance
// 緊急回避の述語（純関数群）と Decision の回避状態機械。

/// `s_dot < ratio·v_p` の基準比率（4-1 の対象条件・保持で共有）。
const STOP_RATIO_THRESHOLD: f64 = 0.5;
/// 4-2（スピン）の `yaw_line` しきい値 [rad]。
const YAW_SPIN_THRESHOLD_RAD: f64 = 0.5;
/// 4-2（スピン）の `t_dot_line` しきい値 [m/s]。
const T_DOT_SPIN_THRESHOLD_MPS: f64 = 5.0;
/// 緊急の判定: `v_S` を満たすのに要る減速度が `a_b` のこの割合を超える。
const CLOSING_SAFETY_FACTOR: f64 = 0.9;
/// 横重なり判定のマージン [m]（4-1 / 4-2 後の横目標の重なり判定）。
const OVERLAP_MARGIN_M: f64 = 0.3;
/// 横目標のクリアランスマージン [m]。
const W_CLEAR_MARGIN_M: f64 = 1.0;
/// 横目標評価の後方確認距離 [m]。
const REAR_CLEAR_MARGIN_M: f64 = 10.0;
/// 横目標の実行可能性を走査する刻み [m]（Q2 裁定 4・是正 L）。`planner.rs` の
/// `HORIZON_STEP_M` と同じ値・同じ根拠（層をまたいだ共有定数は作らない方針）。
const LAT_FEAS_STEP_M: f64 = 5.0;
/// 保持側のヒステリシス倍率。
const EXIT_MARGIN: f64 = 1.2;
/// 他の車の横重なりを調べる後方範囲 [m]（横目標の評価）。
const OTHER_CARS_REAR_M: f64 = 20.0;

/// Decision の回避要求（TASK-4-7b A-4）。`Planner` が `lateral_target` を消費する。
/// 速度の規則は持たない（ADR-0011 §4）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvoidanceRequest {
    /// 横目標 [m]（基準線からのオフセット。`None` なら未決定）。
    pub lateral_target: Option<f64>,
}

/// ハザード評価に要る読み出し専用コンテキスト（TASK-4-7b A-4）。
pub struct HazardContext<'a> {
    /// トラック幾何。
    pub track: &'a Track,
    /// 目標トラジェクトリ。
    pub trajectory: &'a Trajectory,
    /// 走行可能域。
    pub corridor: &'a Corridor,
    /// 速度プロファイル。
    pub speed_profile: &'a SpeedProfile,
    /// 性能限界。
    pub envelope: &'a PerformanceEnvelope,
    /// 確定済みのオフセット経路（Planner の直近の状態）。
    pub committed_offset: Option<LateralPath>,
    /// シナリオ由来の目標オフセット（回避しない経路）。
    pub scenario_offset: f64,
    /// 自車半長 [m]。
    pub ego_half_length: f64,
    /// 自車半幅 [m]。
    pub ego_half_width: f64,
    /// 予見遅延 [s]。
    pub preview_delay_s: f64,
    /// Avoidance（緊急回避の横移動）を始めてよいか。`false` でも縦の相互作用則は働く。
    pub avoidance_enabled: bool,
    /// Track hazard flags of the race cars, indexed by car id (`docs/stopped-car-on-track.md`;
    /// empty: none). A flagged car is avoided by the flagged variant of Avoidance.
    pub hazards: &'a [bool],
    /// 6B Open 4 (`docs/phase-6b-pit-procedure.md` section 20): the ego is called and on its
    /// way to the box. A car on the pit surface is then not an Avoidance candidate: the ego
    /// queues behind it under the interaction law.
    pub pit_queue: bool,
}

/// ラッチ中の回避対象（TASK-4-7b A-4）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct AvoidLatch {
    id: u32,
    lateral_target: Option<f64>,
}

/// 候補ごとに 1 度だけ計算する共通量（TASK-4-7b A-3）。
struct CandidateGeom {
    s_obj: f64,
    /// 中心間の弧長差。
    gap: f64,
    hl_sum: f64,
    v_p: f64,
    yaw_line: f64,
    t_dot_line: f64,
    t_pred: f64,
}

/// Would this *new* offset finish with the car wholly back on the main side of an
/// already separated pit-entry strip, although its planned pit line fits? Do not
/// extrapolate past the end of the proposed transition or across the pit speed line.
fn detour_misses_pit_entry(
    ctx: &HazardContext<'_>,
    s: f64,
    speed: f64,
    reaction: f64,
    target: f64,
) -> bool {
    if ctx.trajectory.kind() != sim_line::TrajectoryKind::PitIn {
        return false;
    }
    let Some(pit) = ctx.track.pit_lane() else {
        return false;
    };
    let current = ctx.committed_offset.map_or(0.0, |p| p.target());
    let span = offset_transition_length(target - current, speed, reaction, ctx.envelope);
    let end = ctx.track.wrap_s(s + span);
    if ctx.track.signed_delta_s(pit.entry_start_s, end) < 0.0
        || ctx.track.signed_delta_s(end, pit.limit_start_s) < 0.0
    {
        return false;
    }
    let Some(centre) = pit.road_center_t(end, ctx.track.length()) else {
        return false;
    };
    let side = centre.signum();
    let road = ctx.track.frame_at(end);
    let track_edge = if side > 0.0 {
        road.width_left
    } else {
        road.width_right
    };
    let inner = centre.abs() - pit.lane_half_width;
    let (_, half_width) = projected_half_extents(
        ctx.ego_half_length,
        ctx.ego_half_width,
        ctx.trajectory.heading_offset_at(end),
    );
    let nominal = ctx.trajectory.t_at(end);
    // The strip and racing surface must be distinct here. If the default line itself
    // fails the full-body test, leave this ambiguous situation to the existing planner.
    inner > track_edge
        && (nominal + ctx.scenario_offset - centre).abs() + half_width <= pit.lane_half_width
        && side * (nominal + target) + half_width < inner
}

fn candidate_geom(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    ctx: &HazardContext<'_>,
) -> CandidateGeom {
    let s_obj = ctx.track.wrap_s(perceived_s + c.ds);
    let gap = c.ds;
    let hl_sum = ctx.ego_half_length + c.half_length;
    let (t_r, t_l) = ctx.corridor.limit_bounds(s_obj);
    let v_p = ctx.speed_profile.v_at(s_obj);
    let h = ctx.trajectory.heading_offset_at(s_obj);
    let yaw_line = wrap_angle(c.yaw_rel - h);
    let t_dot_line = c.t_dot - c.s_dot * h.dtan();
    // 横予測は in-path 判定と同じ（クランプ付き）ドリフト（`predicted_drift`）。予測が
    // リミットより外へ外挿されることは禁じるが、既に外にいる車は実位置のまま扱う。
    let t_pred = clamp(c.t + predicted_drift(c, v_self), t_r.min(c.t), t_l.max(c.t));
    CandidateGeom {
        s_obj,
        gap,
        hl_sum,
        v_p,
        yaw_line,
        t_dot_line,
        t_pred,
    }
}

/// F-4-7-17（Opus 診断・是正・2026-09-28）: `g.gap > g.hl_sum` を持つ。すでに
/// 縦に重なって並んでいる車（`gap <= hl_sum`）には 4-1 を立てない——そのような車は
/// 減速しても横の接触を防げず、ego をその車の速度へ貼り付けるだけになる。
fn hazard_4_1_entry(c: &PerceivedCar, g: &CandidateGeom, v_self: f64) -> bool {
    g.gap > g.hl_sum
        && c.s_dot < STOP_RATIO_THRESHOLD * g.v_p
        && c.s_dot < STOP_RATIO_THRESHOLD * v_self
}

fn hazard_4_1_hold(c: &PerceivedCar, g: &CandidateGeom) -> bool {
    c.s_dot < EXIT_MARGIN * STOP_RATIO_THRESHOLD * g.v_p
}

fn hazard_4_2_entry(g: &CandidateGeom) -> bool {
    g.yaw_line.abs() > YAW_SPIN_THRESHOLD_RAD || g.t_dot_line.abs() > T_DOT_SPIN_THRESHOLD_MPS
}

fn hazard_4_2_hold(g: &CandidateGeom) -> bool {
    g.yaw_line.abs() > YAW_SPIN_THRESHOLD_RAD / EXIT_MARGIN
        || g.t_dot_line.abs() > T_DOT_SPIN_THRESHOLD_MPS / EXIT_MARGIN
}

/// Whether the stop (4-1) or spin (4-2) entry predicate holds for `c`. One of the anomaly
/// conditions of the predictive safety bound (ADR-0012 §3): the same predicates the
/// Avoidance emergency trigger uses, evaluated for a car the ego sees at `c.ds`.
pub(crate) fn stop_or_spin(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    ctx: &HazardContext<'_>,
) -> bool {
    let g = candidate_geom(c, perceived_s, v_self, ctx);
    hazard_4_1_entry(c, &g, v_self) || hazard_4_2_entry(&g)
}

/// Racecraft v2 (contract 3.5): moves forward at 15 km/h or more, points forward, does not slide
/// and is not flagged. The road and the braking are checked by the lead model.
pub(crate) fn points_forward(c: &PerceivedCar, perceived_s: f64, ctx: &HazardContext<'_>) -> bool {
    let h = ctx
        .trajectory
        .heading_offset_at(ctx.track.wrap_s(perceived_s + c.ds));
    c.s_dot >= 15.0 / 3.6
        && !flagged(ctx.hazards, c.id)
        && wrap_angle(c.yaw_rel - h).abs() < YAW_SPIN_THRESHOLD_RAD
        // Sliding is moving across the body, not across the line: at speed a change of lane is that.
        && (c.t_dot - c.s_dot * c.yaw_rel.dtan()).abs()
            <= T_DOT_SPIN_THRESHOLD_MPS.max(SLIDE_SHARE * c.s_dot)
}

/// Racecraft v2: a body slip below this share of the speed is not a slide at any speed.
const SLIDE_SHARE: f64 = 0.1;

/// 緊急の進入: `v_S` を満たすのに `0.9 a_b` を超える減速度が要る、または停止車（4-1）・
/// スピン車（4-2）が見える範囲（[`look_ahead`]。`v^2 / (2 * 4 m/s^2) + 20 m`、すなわち
/// 余裕を持った停止距離）の内側にいる（ADR-0011 §4）。範囲を `d0 + v tau + v^2 / (2 a_b)`
/// のぎりぎりの停止距離にすると、低速では横移動に要る遷移長（10 m 以上）が残らず、
/// 停止車の後ろで動けなくなる。
fn emergency_entry(
    c: &PerceivedCar,
    g: &CandidateGeom,
    v_self: f64,
    ego_hl: f64,
    ia: &Interaction,
) -> bool {
    let bumper = bumper_gap(c, ego_hl);
    // The worst-case closing test applies to a car the worst-case bound `v_S` covers: an
    // anomalous one (ADR-0012 §3). Against a normal car the ego follows the predicted
    // bound `v_P`, which keeps a gap far inside the worst-case room by design.
    (ia.worst_case.contains(c.id)
        && required_decel(c.s_dot, bumper, v_self, ia.tau) > CLOSING_SAFETY_FACTOR * ia.a_brake)
        || (c.ds <= look_ahead(v_self)
            && ((!ia.races(c.id) && hazard_4_1_entry(c, g, v_self)) || hazard_4_2_entry(g)))
}

/// 緊急の保持（`EXIT_MARGIN` のヒステリシス）。
fn emergency_hold(
    c: &PerceivedCar,
    g: &CandidateGeom,
    v_self: f64,
    ego_hl: f64,
    ia: &Interaction,
) -> bool {
    let bumper = bumper_gap(c, ego_hl);
    (ia.worst_case.contains(c.id)
        && required_decel(c.s_dot, bumper, v_self, ia.tau)
            > (CLOSING_SAFETY_FACTOR / EXIT_MARGIN) * ia.a_brake)
        || (c.ds <= EXIT_MARGIN * look_ahead(v_self)
            && ((!ia.races(c.id) && hazard_4_1_hold(c, g)) || hazard_4_2_hold(g)))
}

/// 対象車の矩形を基準線の座標で見たときの横方向の半幅（Q3 裁定 3）。`yaw_line = 0`
/// では `c.half_width` とビット同一（`sin(0)=0, cos(0)=1`）。
fn w_obj(c: &PerceivedCar, g: &CandidateGeom) -> f64 {
    c.half_length * g.yaw_line.dsin().abs() + c.half_width * g.yaw_line.dcos().abs()
}

fn lateral_overlap(
    c: &PerceivedCar,
    g: &CandidateGeom,
    ego_hw: f64,
    t_plan: f64,
    extra: f64,
) -> bool {
    (t_plan - g.t_pred).abs() < ego_hw + w_obj(c, g) + OVERLAP_MARGIN_M + extra
}

/// Whether `c` is entirely behind ego: `ds < -(Σ projected half lengths)`
/// (Amendment 9 second correction; the Avoidance latch is released for such a car).
fn entirely_behind(c: &PerceivedCar, ego_half_length: f64) -> bool {
    let (lead_hl, _) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
    c.ds < -(ego_half_length + lead_hl)
}

/// 進入: 前方の in-path 車（確定済み経路上。`PathCtx::relation` の予測 in-path または
/// 現在の横重なり、マージン 0.3 m）で緊急（ADR-0011 §4、監査 N4）。
fn entry_qualifies(
    c: &PerceivedCar,
    g: &CandidateGeom,
    v_self: f64,
    entry_path: &PathCtx<'_>,
    ia: &Interaction,
    ctx: &HazardContext<'_>,
) -> bool {
    let (in_path, overlapping) = entry_path.relation(c);
    // A car race control has flagged is a known hazard: no stop, spin or closing predicate, so
    // a stopped ego can latch too (docs/stopped-car-on-track.md 4.3).
    c.ds >= 0.0
        && (in_path || overlapping)
        && (flagged(ctx.hazards, c.id) || emergency_entry(c, g, v_self, ctx.ego_half_length, ia))
}

/// 保持: 全車の後方に抜け切っておらず、戻り線（回避しない経路）に対する `relation`
/// （マージン 0.3 + 0.2 m のヒステリシス）で in-path または重なりで、並走中か緊急が続く。
fn hold_qualifies(
    c: &PerceivedCar,
    g: &CandidateGeom,
    v_self: f64,
    return_path: &PathCtx<'_>,
    ia: &Interaction,
    ctx: &HazardContext<'_>,
) -> bool {
    if flagged(ctx.hazards, c.id) {
        return hazard::hold_qualifies(c, return_path, ctx.ego_half_length);
    }
    let alongside = bumper_gap(c, ctx.ego_half_length) <= 0.0;
    let (in_path, overlapping) =
        return_path.relation_with_margin(c, IN_PATH_MARGIN_M + HOLD_EXTRA_MARGIN_M);
    (in_path || overlapping) && (alongside || emergency_hold(c, g, v_self, ctx.ego_half_length, ia))
}

/// 前方の候補のうち進入条件を満たす、`ds` 最小（同値なら `id` 最小）の車を探す
/// （ラッチ取得と再割り当てで共有する）。
fn find_best_entry_candidate(
    view: &TrafficView,
    perceived_s: f64,
    v_self: f64,
    entry_path: &PathCtx<'_>,
    ia: &Interaction,
    ctx: &HazardContext<'_>,
) -> Option<PerceivedCar> {
    let horizon = look_ahead(v_self);
    let mut best: Option<PerceivedCar> = None;
    for c in view.relative_cars(ctx.track) {
        let range = if flagged(ctx.hazards, c.id) {
            hazard::hazard_range(v_self)
        } else {
            horizon
        };
        if !(0.0..=range).contains(&c.ds) {
            continue;
        }
        // A flagged car (a stopped car) is still passed (audit note 2).
        if ctx.pit_queue
            && !flagged(ctx.hazards, c.id)
            && on_pit_surface(&c, perceived_s, ctx.track)
        {
            continue;
        }
        let g = candidate_geom(&c, perceived_s, v_self, ctx);
        if entry_qualifies(&c, &g, v_self, entry_path, ia, ctx) {
            let better = match best {
                None => true,
                Some(b) => c.ds < b.ds || (c.ds == b.ds && c.id < b.id),
            };
            if better {
                best = Some(c);
            }
        }
    }
    best
}

/// Whether car `c` is on the pit surface and off the track (6B Open 4, audit note 2): where
/// the strip overlaps the track, a car between the track's edges is ordinary traffic.
fn on_pit_surface(c: &PerceivedCar, perceived_s: f64, track: &Track) -> bool {
    let s = track.wrap_s(perceived_s + c.ds);
    let f = track.frame_at(s);
    // The pit surface counts as within the limits, so the track's own edges decide.
    let on_track = c.t <= f.width_left && c.t >= -f.width_right;
    !on_track
        && track
            .pit_lane()
            .is_some_and(|def| def.contains(s, c.t, track.length()))
}

/// ラッチ中の対象の横目標を評価する（TASK-4-7b A-4 手順 4）。
pub(crate) fn green_preparation_hazard_near(
    view: &TrafficView,
    speed: f64,
    ctx: &HazardContext<'_>,
) -> bool {
    hazard::in_hazard_zone(view, speed, ctx) || hazard::in_yellow_zone(view, ctx)
}

fn evaluate_lateral_target(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    reaction_time: f64,
    ctx: &HazardContext<'_>,
    view: &TrafficView,
) -> Option<f64> {
    let g = candidate_geom(c, perceived_s, v_self, ctx);
    let w_clear = ctx.ego_half_width + w_obj(c, &g) + W_CLEAR_MARGIN_M;
    let cur = ctx.committed_offset.map_or(0.0, |p| p.target());
    let t_ref_obj = ctx.trajectory.t_at(g.s_obj);
    let horizon = look_ahead(v_self);

    let try_side = |target_t: f64| -> Option<f64> {
        let lt = target_t - t_ref_obj;

        // (i) Q2 裁定 4 是正 L: 横目標を「運ぶ」全区間で、Planner が実際に置く位置
        //     t_ref(s) + lt がリミットの内側に ego_hw + W_CLEAR_MARGIN_M 以上の余地を持つ。
        //     区間 = 自車の現在地 → s2（対象の後方確認点）→ さらに復帰遷移の長さ l_ret。
        //     Planner は遷移中の目標変化を無視し、完了後に復帰遷移を張るため
        //     （planner.rs 0. オフセット状態遷移）、lt はこの区間ずっと（一部）運ばれる。
        //     各 s で許される t は区間（凸）であり、経路上の Δt は cur/scenario と lt の間を単調に
        //     動くので、lt の点ごとの判定で経路全体を覆う。
        let s2 = ctx.track.wrap_s(g.s_obj + REAR_CLEAR_MARGIN_M + g.hl_sum);
        let l_ret = offset_transition_length(
            ctx.scenario_offset - lt,
            v_self,
            reaction_time,
            ctx.envelope,
        );
        let span = ctx.track.signed_delta_s(perceived_s, s2).max(0.0) + l_ret;
        let n = (span / LAT_FEAS_STEP_M).ceil() as usize;
        let m = ctx.ego_half_width + W_CLEAR_MARGIN_M;
        for k in 0..=n {
            let s_check = ctx
                .track
                .wrap_s(perceived_s + (k as f64 * LAT_FEAS_STEP_M).min(span));
            let (r, l) = ctx.corridor.limit_bounds(s_check);
            let t_car = ctx.trajectory.t_at(s_check) + lt;
            if !(r + m <= t_car && t_car <= l - m) {
                return None;
            }
        }
        // (ii) 他の車（前方の見える範囲と直後）が目標と横重ならない。
        for other in view.relative_cars(ctx.track) {
            if other.id == c.id || !(-OTHER_CARS_REAR_M..=horizon).contains(&other.ds) {
                continue;
            }
            let og = candidate_geom(&other, perceived_s, v_self, ctx);
            if lateral_overlap(&other, &og, ctx.ego_half_width, target_t, 0.0) {
                return None;
            }
        }
        // (iii) 遷移長が gap に収まる。
        let l_trans = offset_transition_length(lt - cur, v_self, reaction_time, ctx.envelope);
        if g.gap - g.hl_sum - v_self * ctx.preview_delay_s < l_trans {
            return None;
        }
        Some(lt)
    };

    let tl = c.t + w_clear;
    let tr = c.t - w_clear;
    match (try_side(tl), try_side(tr)) {
        (Some(l), Some(r)) => {
            if (l - cur).abs() <= (r - cur).abs() {
                Some(l)
            } else {
                Some(r)
            }
        }
        (Some(l), None) => Some(l),
        (None, Some(r)) => Some(r),
        (None, None) => None,
    }
}

/// 通常の目標車間時間 `h` [s]（`racecraft` / `risk_tolerance` / `aggression` から）。
pub(crate) fn time_gap(model: &DriverModel) -> f64 {
    let confident =
        saturate(0.5 * model.racecraft + 0.3 * model.risk_tolerance + 0.2 * model.aggression);
    lerp(
        TARGET_GAP_TIME_CAUTIOUS_S,
        TARGET_GAP_TIME_CONFIDENT_S,
        confident,
    )
}

/// Decision 層の状態機械。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Decision {
    mode: DriverMode,
    ticks_in_mode: u64,
    /// 回避ラッチ（TASK-4-7b A-4）。
    latch: Option<AvoidLatch>,
    /// The flagged car the Driver passes by eye (A1.3): no lateral target is evaluated for it.
    eye_id: Option<u32>,
    /// Racecraft v2: see `set_path_interruptible`.
    path_interruptible: bool,
}

impl Default for Decision {
    fn default() -> Self {
        Self::new()
    }
}

impl Decision {
    /// 構築する（`FreeAir`・ラッチなし）。
    pub fn new() -> Decision {
        Decision {
            mode: DriverMode::FreeAir,
            ticks_in_mode: 0,
            latch: None,
            eye_id: None,
            path_interruptible: false,
        }
    }

    /// The flagged car being passed by eye this tick (`docs/stopped-car-on-track.md` A1.3), or
    /// `None`. Set by the Driver before [`Decision::update`]; never set without a hazard flag.
    pub(crate) fn set_eye_pass(&mut self, id: Option<u32>) {
        self.eye_id = id;
    }

    /// The perceived car responsible for an active brake-only avoidance.
    /// A lateral avoidance request is a different steering authority.
    /// Racecraft v2: whether the path in progress may be interrupted (an evasion does not wait).
    pub(crate) fn set_path_interruptible(&mut self, on: bool) {
        self.path_interruptible = on;
    }

    pub(crate) fn brake_watch_car(&self) -> Option<u32> {
        self.latch
            .filter(|l| l.lateral_target.is_none())
            .map(|l| l.id)
    }

    /// 現在のモード（読み出し）。
    pub fn mode(&self) -> DriverMode {
        self.mode
    }

    /// 1 tick 進めて [`DriverIntent`] を返す。
    ///
    /// `interaction` は他車との関係（先行車と `v_S`。[`crate::interaction::assess`]）、
    /// `law` は車間調整則、`view` は認知された他車（[`crate::TrafficView`]）。
    pub fn update(
        &mut self,
        model: &DriverModel,
        perceived: &PerceivedSelf,
        view: &TrafficView,
        interaction: &Interaction,
        law: &GapLaw,
        ctx: &HazardContext<'_>,
    ) -> DriverIntent {
        let prev_mode = self.mode;
        let prev_ticks = self.ticks_in_mode;
        let v_self = perceived.speed.max(0.0);
        let target_gap_time = time_gap(model);

        // 横の in-path 判定の文脈（一つの予測器 `PathCtx::relation`、監査 N4）: 進入は
        // 確定済みの経路、保持は戻り線（回避しない経路）に対して測る。
        let committed = ctx.committed_offset;
        let entry_planned =
            |s: f64| ctx.trajectory.t_at(s) + committed.map_or(0.0, |p| p.dt(ctx.track, s));
        let return_planned = |s: f64| ctx.trajectory.t_at(s) + ctx.scenario_offset;
        let transition_len =
            |delta: f64| offset_transition_length(delta, v_self, model.reaction_time, ctx.envelope);
        let racing_line = |s: f64| ctx.trajectory.t_at(s);
        let entry_path = PathCtx {
            track: ctx.track,
            ego_s: perceived.s,
            ego_t: perceived.t,
            ego_speed: v_self,
            ego_half_length: ctx.ego_half_length,
            ego_half_width: ctx.ego_half_width,
            planned_t: &entry_planned,
            line_t: &racing_line,
            transition_len: &transition_len,
            release_predicted: None,
        };
        let return_path = PathCtx {
            planned_t: &return_planned,
            ..entry_path
        };

        // --- モード遷移: 先行車が g_des 圏内なら Following（デッドバンド + 最小滞在）---
        let g_des = law.desired_gap(v_self);
        let desired = match interaction.lead {
            Some(l) if l.gap < g_des * FOLLOW_ENTER_FACTOR => DriverMode::Following,
            Some(l) if self.mode == DriverMode::Following && l.gap < g_des * FOLLOW_EXIT_FACTOR => {
                DriverMode::Following
            }
            _ => DriverMode::FreeAir,
        };
        if desired != self.mode && self.ticks_in_mode >= MIN_DWELL_TICKS {
            self.mode = desired;
            self.ticks_in_mode = 0;
        } else {
            self.ticks_in_mode = self.ticks_in_mode.saturating_add(1);
        }

        // --- 回避の上書き（ADR-0011 §4）---
        if self.latch.is_some() && prev_mode == DriverMode::Avoiding {
            let hold = self
                .latch
                .and_then(|latch| view.car(latch.id, ctx.track))
                .is_some_and(|c| {
                    // A car entirely behind ego is not a forward hazard; its own driver
                    // owns that separation. Release.
                    if entirely_behind(&c, ctx.ego_half_length) {
                        return false;
                    }
                    let g = candidate_geom(&c, perceived.s, v_self, ctx);
                    hold_qualifies(&c, &g, v_self, &return_path, interaction, ctx)
                });
            if hold {
                self.mode = DriverMode::Avoiding;
                self.ticks_in_mode = prev_ticks.saturating_add(1);
            }
            if self.mode != DriverMode::Avoiding {
                self.latch = None;
            }
        }

        if self.latch.is_none() {
            if let Some(c) = ctx
                .avoidance_enabled
                .then(|| {
                    find_best_entry_candidate(
                        view,
                        perceived.s,
                        v_self,
                        &entry_path,
                        interaction,
                        ctx,
                    )
                })
                .flatten()
            {
                self.latch = Some(AvoidLatch {
                    id: c.id,
                    lateral_target: None,
                });
                self.mode = DriverMode::Avoiding;
                self.ticks_in_mode = 0;
            }
        } else if self.mode == DriverMode::Avoiding {
            // 「より近い別の候補」だけに付け替える。`find_best_entry_candidate` は進入条件を
            // 満たす最小 ds の候補を返すだけで、それがラッチ中の対象より遠いことがある。
            let current_ds = self
                .latch
                .and_then(|latch| view.car(latch.id, ctx.track))
                .map(|c| c.ds);
            if let Some(c) =
                find_best_entry_candidate(view, perceived.s, v_self, &entry_path, interaction, ctx)
            {
                let closer = match current_ds {
                    Some(cur) => c.ds < cur,
                    None => true, // ラッチ中の対象がもう見えないなら付け替える。
                };
                if closer {
                    if let Some(latch) = &mut self.latch {
                        latch.id = c.id;
                    }
                }
            }
        }

        if self.mode == DriverMode::Avoiding {
            let committed_ready = match ctx.committed_offset {
                None => true,
                Some(p) => {
                    self.path_interruptible
                        || p.is_complete(ctx.track, ctx.track.wrap_s(perceived.s))
                }
            };
            if committed_ready {
                if let Some(latch) = self.latch {
                    if latch.lateral_target.is_none() {
                        if let Some(c) = view.car(latch.id, ctx.track) {
                            let lt = if flagged(ctx.hazards, c.id) {
                                // A car passed by eye (A1.3) gets no lateral target.
                                if self.eye_id == Some(c.id) {
                                    None
                                } else {
                                    hazard::evaluate_lateral_target(
                                        &c,
                                        perceived.s,
                                        v_self,
                                        model.reaction_time,
                                        ctx,
                                        view,
                                    )
                                }
                            } else if hazard::in_hazard_zone(view, v_self, ctx)
                                && !hazard_4_2_entry(&candidate_geom(&c, perceived.s, v_self, ctx))
                            {
                                // A1.5: no passing round a running car in a yellow zone.
                                None
                            } else {
                                evaluate_lateral_target(
                                    &c,
                                    perceived.s,
                                    v_self,
                                    model.reaction_time,
                                    ctx,
                                    view,
                                )
                            };
                            // Holding an earlier emergency watch does not itself authorize a
                            // new detour off the pit road around a separated car pulling away. Only
                            // recheck first acquisition; keep existing escape paths, flags,
                            // and longitudinal safety decisions unchanged.
                            let lt = lt.filter(|target| {
                                if !ctx.pit_queue
                                    || flagged(ctx.hazards, c.id)
                                    || bumper_gap(&c, ctx.ego_half_length) <= 0.0
                                    || c.s_dot <= v_self
                                    || !detour_misses_pit_entry(
                                        ctx,
                                        perceived.s,
                                        v_self,
                                        model.reaction_time,
                                        *target,
                                    )
                                {
                                    return true;
                                }
                                let g = candidate_geom(&c, perceived.s, v_self, ctx);
                                // Entry and continued danger use different evidence. A live
                                // hold, or another independently qualified hazard, is not stale.
                                entry_qualifies(&c, &g, v_self, &entry_path, interaction, ctx)
                                    || hold_qualifies(
                                        &c,
                                        &g,
                                        v_self,
                                        &return_path,
                                        interaction,
                                        ctx,
                                    )
                                    || find_best_entry_candidate(
                                        view,
                                        perceived.s,
                                        v_self,
                                        &entry_path,
                                        interaction,
                                        ctx,
                                    )
                                    .is_some()
                            });
                            if let Some(l) = &mut self.latch {
                                l.lateral_target = lt;
                            }
                        }
                    }
                }
            }
        }

        let avoidance = if self.mode == DriverMode::Avoiding {
            self.latch.map(|latch| AvoidanceRequest {
                lateral_target: latch.lateral_target,
            })
        } else {
            None
        };

        DriverIntent {
            mode: self.mode,
            target_gap: target_gap_time,
            avoidance,
        }
    }
}

#[cfg(test)]
mod entirely_behind_tests {
    use super::*;

    fn car(ds: f64, yaw_rel: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds,
            t: 0.0,
            s_dot: 0.0,
            t_dot: 0.0,
            yaw_rel,
            half_length: 2.36,
            half_width: 1.0,
        }
    }

    /// The latch releases only once the car is clear behind ego by the summed half
    /// lengths; alongside (overlapping) and ahead cars keep it.
    #[test]
    fn t_a9_latch_release_entirely_behind_boundary() {
        let ego_hl = 2.36;
        let sum = ego_hl + 2.36;
        assert!(!entirely_behind(&car(10.0, 0.0), ego_hl), "ahead");
        assert!(!entirely_behind(&car(0.0, 0.0), ego_hl), "alongside");
        assert!(
            !entirely_behind(&car(-(sum - 0.01), 0.0), ego_hl),
            "still overlapping"
        );
        assert!(
            entirely_behind(&car(-(sum + 0.01), 0.0), ego_hl),
            "just clear behind"
        );
        // Yawed car projects a different half length onto the track axis.
        let (hl, _) = projected_half_extents(2.36, 1.0, 1.2);
        assert!(!entirely_behind(&car(-(ego_hl + hl - 0.01), 1.2), ego_hl));
        assert!(entirely_behind(&car(-(ego_hl + hl + 0.01), 1.2), ego_hl));
    }
}

#[cfg(test)]
mod emergency_tests {
    use super::*;
    use crate::interaction::{WorstCase, D0_M};

    const EGO_HL: f64 = 2.36;

    fn car(ds: f64, s_dot: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds,
            t: 0.0,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.36,
            half_width: 1.0,
        }
    }

    fn geom(c: &PerceivedCar, v_p: f64, yaw_line: f64) -> CandidateGeom {
        CandidateGeom {
            s_obj: 10.0,
            gap: c.ds,
            hl_sum: EGO_HL + c.half_length,
            v_p,
            yaw_line,
            t_dot_line: 0.0,
            t_pred: 0.0,
        }
    }

    fn ia() -> Interaction {
        Interaction {
            lead: None,
            v_safe: f64::INFINITY,
            a_brake: 8.0,
            tau: 0.4,
            stale_cap: None,
            // The tests below describe the worst-case closing test: every car is covered
            // by the worst-case bound.
            worst_case: WorstCase::ALL,
            v_x: f64::INFINITY,
            v_safe_car: None,
            racing: 0,
            mirror_pair: false,
            v_ahead: f64::INFINITY,
            need: None,
            need_soon: false,
            fear: (0.0, 0.0, false),
        }
    }

    /// F-4-7-17: すでに縦に重なって並んでいる低速車（`gap <= hl_sum`）には
    /// 4-1 を立てない。境界を越えれば通常どおり入る。
    #[test]
    fn t_f_4_7_17_overlapping_slow_car_does_not_enter_4_1() {
        let hl_sum = EGO_HL + 2.36;
        let c = car(hl_sum - 0.5, 1.0);
        assert!(!hazard_4_1_entry(&c, &geom(&c, 10.0, 0.0), 20.0));
        let c = car(hl_sum + 0.5, 1.0);
        assert!(hazard_4_1_entry(&c, &geom(&c, 10.0, 0.0), 20.0));
        // 4-2 (spin) is independent of the overlap guard.
        let c = car(hl_sum - 0.5, 1.0);
        assert!(hazard_4_2_entry(&geom(&c, 10.0, 0.8)));
    }

    /// A car ahead that is closing at a rate the ego can still follow is not an
    /// emergency; the same car close enough that `v_S` needs more than 0.9 a_b is.
    #[test]
    fn emergency_needs_more_than_ninety_percent_of_the_braking() {
        let ia = ia();
        let v = 40.0;
        let v_c = 25.0; // not a stopped car (4-1 needs v_c < 0.5 v)
        let far = car(300.0, v_c);
        assert!(!emergency_entry(
            &far,
            &geom(&far, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
        // At the room where exactly 0.9 a_b is needed, and a bit inside / outside it.
        let room = (v * v - v_c * v_c) / (2.0 * 0.9 * ia.a_brake);
        let edge = room + D0_M + v * ia.tau + EGO_HL + 2.36;
        let inside = car(edge - 3.0, v_c);
        let outside = car(edge + 3.0, v_c);
        assert!(emergency_entry(
            &inside,
            &geom(&inside, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
        assert!(!emergency_entry(
            &outside,
            &geom(&outside, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
        // A faster car ahead never needs braking.
        let fast = car(15.0, 45.0);
        assert!(!emergency_entry(
            &fast,
            &geom(&fast, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
        // Hysteresis: the hold margin keeps a case the entry would no longer take.
        assert!(emergency_hold(
            &outside,
            &geom(&outside, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
    }

    /// ADR-0012 §3: the worst-case closing test belongs to an anomalous car. Against a
    /// normal car (not in the worst-case set) the same geometry is no emergency, since the
    /// ego follows the predicted bound there; the stop and spin predicates stay.
    #[test]
    fn the_worst_case_closing_test_applies_to_anomalous_cars_only() {
        let normal = Interaction {
            worst_case: WorstCase::NONE,
            ..ia()
        };
        let v = 40.0;
        let v_c = 25.0;
        let room = (v * v - v_c * v_c) / (2.0 * 0.9 * normal.a_brake);
        let edge = room + D0_M + v * normal.tau + EGO_HL + 2.36;
        let inside = car(edge - 3.0, v_c);
        // A profile speed of 40 m/s here: the car is no stop (4-1) in entry or hold.
        let g = geom(&inside, 40.0, 0.0);
        assert!(emergency_entry(&inside, &g, v, EGO_HL, &ia()), "worst case");
        assert!(!emergency_entry(&inside, &g, v, EGO_HL, &normal));
        assert!(!emergency_hold(&inside, &g, v, EGO_HL, &normal));
        // Only that car: a set holding another id leaves this one unflagged.
        let mut other = WorstCase::NONE;
        other.insert(9);
        let other = Interaction {
            worst_case: other,
            ..ia()
        };
        assert!(!emergency_entry(&inside, &g, v, EGO_HL, &other));
        let mut this = WorstCase::NONE;
        this.insert(inside.id);
        let this = Interaction {
            worst_case: this,
            ..ia()
        };
        assert!(emergency_entry(&inside, &g, v, EGO_HL, &this));
        // A stopped car stays an emergency through the 4-1 predicate for a normal car.
        let stopped = car(60.0, 0.0);
        assert!(emergency_entry(
            &stopped,
            &geom(&stopped, 60.0, 0.0),
            v,
            EGO_HL,
            &normal
        ));
    }

    /// A stopped car is an emergency anywhere in the look-ahead (it is no longer one beyond).
    #[test]
    fn a_stopped_car_in_the_look_ahead_is_an_emergency() {
        let ia = ia();
        let v = 40.0;
        let horizon = look_ahead(v);
        let inside = car(horizon - 5.0, 0.0);
        assert!(emergency_entry(
            &inside,
            &geom(&inside, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
        let beyond = car(horizon + 5.0, 0.0);
        assert!(!emergency_entry(
            &beyond,
            &geom(&beyond, 60.0, 0.0),
            v,
            EGO_HL,
            &ia
        ));
        // At crawling speed the look-ahead still leaves room for a lateral move.
        let slow = car(40.0, 0.0);
        assert!(emergency_entry(
            &slow,
            &geom(&slow, 10.0, 0.0),
            5.0,
            EGO_HL,
            &ia
        ));
    }

    /// A spinning car in the look-ahead is an emergency even when the speed law alone
    /// would not call it one (it moves with the ego).
    #[test]
    fn a_spinning_car_in_the_look_ahead_is_an_emergency() {
        let ia = ia();
        let v = 40.0;
        let c = car(60.0, 40.0);
        assert!(!emergency_entry(&c, &geom(&c, 60.0, 0.0), v, EGO_HL, &ia));
        assert!(emergency_entry(&c, &geom(&c, 60.0, 0.9), v, EGO_HL, &ia));
        // Beyond the look-ahead the spin is not yet an emergency.
        let c = car(look_ahead(v) + 10.0, 40.0);
        assert!(!emergency_entry(&c, &geom(&c, 60.0, 0.9), v, EGO_HL, &ia));
    }
}

/// Avoidance entry and hold use the same lateral predictor as the interaction law
/// (`PathCtx::relation`, ADR-0011 audit N4): entry 0.3 m, hold 0.3 + 0.2 m, and the
/// lateral-target check drifts the other car by the same clamped prediction.
#[cfg(all(test, feature = "serde"))]
mod avoidance_path_tests {
    use super::*;
    use crate::perception::NeighbourTruth;
    use crate::snapshot::SnapshotBuffer;
    use crate::traffic_view::TrafficNoise;
    use sim_math::Rng;
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    const S: f64 = 500.0;
    const V: f64 = 40.0;
    const STOPPED_DS: f64 = 80.0;
    const CAR_HW: f64 = 0.95;

    struct Fx {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        speed_profile: SpeedProfile,
        envelope: PerformanceEnvelope,
        half_length: f64,
        half_width: f64,
    }

    fn fx() -> Fx {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        Fx {
            track,
            corridor,
            trajectory,
            speed_profile,
            envelope,
            half_length: 0.5 * params.dimensions.length,
            half_width: 0.5 * params.dimensions.width,
        }
    }

    impl Fx {
        fn ctx(&self) -> HazardContext<'_> {
            HazardContext {
                track: &self.track,
                trajectory: &self.trajectory,
                corridor: &self.corridor,
                speed_profile: &self.speed_profile,
                envelope: &self.envelope,
                committed_offset: None,
                scenario_offset: 0.0,
                ego_half_length: self.half_length,
                ego_half_width: self.half_width,
                preview_delay_s: 0.0,
                avoidance_enabled: true,
                hazards: &[],
                pit_queue: false,
            }
        }

        /// The ego on the reference line at `S`, and a view with one car `STOPPED_DS`
        /// ahead at the lateral offset `dt` from the line (stopped, `t_dot` as given).
        fn view(&self, dt: f64, t_dot: f64) -> (PerceivedSelf, TrafficView) {
            let t_line = self.trajectory.t_at(S);
            let ego = PerceivedSelf {
                s: S,
                t: t_line,
                speed: V,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            let s_car = self.track.wrap_s(S + STOPPED_DS);
            let car = NeighbourTruth {
                withdrawn: false,
                s: s_car,
                t: self.trajectory.t_at(s_car) + dt,
                speed: 0.0,
                id: 1,
                s_dot: 0.0,
                t_dot,
                yaw_rel: 0.0,
                half_length: 2.4,
                half_width: CAR_HW,
            };
            let mut buf = SnapshotBuffer::new(0);
            buf.push(1, 0, 2, &[car]);
            let view = TrafficNoise::new([0.0; 5]).perceive(
                &buf.snapshot(1),
                S,
                &self.track,
                &mut Rng::from_seed(1),
            );
            (ego, view)
        }

        fn step(&self, d: &mut Decision, dt: f64) -> DriverMode {
            let (ego, view) = self.view(dt, 0.0);
            let ia = Interaction::none(8.0, 0.4);
            let law = GapLaw { h: 0.6 };
            d.update(
                &DriverModel::balanced(),
                &ego,
                &view,
                &ia,
                &law,
                &self.ctx(),
            )
            .mode
        }
    }

    /// The lateral clearance at which the stopped car leaves the in-path relation.
    fn edge(fx: &Fx) -> f64 {
        fx.half_width + CAR_HW
    }

    /// Entry: 0.3 m clearance (the old static test used 0.5 m).
    #[test]
    fn entry_uses_the_relation_clearance() {
        let fx = fx();
        let e = edge(&fx);
        let mode = |dt: f64| fx.step(&mut Decision::new(), dt);
        assert_eq!(mode(e + IN_PATH_MARGIN_M - 0.02), DriverMode::Avoiding);
        assert_eq!(mode(-(e + IN_PATH_MARGIN_M - 0.02)), DriverMode::Avoiding);
        // Between 0.3 m and the old 0.5 m: not in path, no emergency move.
        assert_eq!(mode(e + IN_PATH_MARGIN_M + 0.05), DriverMode::FreeAir);
        assert_eq!(mode(e + 0.45), DriverMode::FreeAir);
    }

    /// Hold: 0.3 + 0.2 m. A car between the entry and the hold clearance keeps an
    /// engaged Avoidance; beyond the hold clearance releases it.
    #[test]
    fn hold_has_a_hysteresis_of_the_extra_margin() {
        let fx = fx();
        let e = edge(&fx);
        let engaged = || {
            let mut d = Decision::new();
            assert_eq!(fx.step(&mut d, 0.0), DriverMode::Avoiding);
            d
        };
        // The mode dwell (30 ticks) delays a release, so run well past it.
        let run = |d: &mut Decision, dt: f64| {
            let mut m = DriverMode::Avoiding;
            for _ in 0..(MIN_DWELL_TICKS + 5) {
                m = fx.step(d, dt);
            }
            m
        };
        // In the band between the entry and the hold clearance the car is still held.
        let mut d = engaged();
        assert_eq!(
            run(&mut d, e + IN_PATH_MARGIN_M + 0.5 * HOLD_EXTRA_MARGIN_M),
            DriverMode::Avoiding,
            "inside the hold clearance"
        );
        // Beyond 0.3 + 0.2 m: released.
        let mut d = engaged();
        assert_ne!(
            run(&mut d, e + IN_PATH_MARGIN_M + HOLD_EXTRA_MARGIN_M + 0.05),
            DriverMode::Avoiding,
            "outside the hold clearance"
        );
    }

    /// The lateral-target check drifts the other car by the shared clamped prediction.
    #[test]
    fn the_lateral_target_drift_is_the_clamped_prediction() {
        let fx = fx();
        let ctx = fx.ctx();
        let t_line = fx.trajectory.t_at(S);
        for t_dot in [-50.0, -0.2, 0.0, 0.3, 50.0] {
            let (ego, view) = fx.view(0.0, t_dot);
            let c = view.car(1, &fx.track).unwrap();
            let g = candidate_geom(&c, ego.s, V, &ctx);
            let drift = g.t_pred - c.t;
            assert!(
                (drift - predicted_drift(&c, V)).abs() < 1e-12,
                "t_dot {t_dot}"
            );
            assert!(drift.abs() <= 1.0 + 1e-12, "t_dot {t_dot}: drift {drift}");
        }
        // 50 m/s sideways does not extrapolate to the limit any more (the old drift
        // was t_dot * gap / v = 100 m, clipped only by the limits).
        let (ego, view) = fx.view(0.0, -50.0);
        let c = view.car(1, &fx.track).unwrap();
        let g = candidate_geom(&c, ego.s, V, &ctx);
        assert!(
            (g.t_pred - (c.t - 1.0)).abs() < 1e-9,
            "{} vs {}",
            g.t_pred,
            t_line
        );
    }
}

/// 6B Open 4 (`docs/phase-6b-pit-procedure.md` section 20, audit note 2): which cars the pit
/// queue rule skips.
#[cfg(all(test, feature = "serde"))]
mod pit_queue_tests {
    use super::*;
    use sim_track::{load_track, PitLaneDef};

    fn track() -> Track {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
        let mut t = load_track(dir.join("aoyama_ring.track.json")).expect("bundled circuit loads");
        let def = PitLaneDef::from_json_str(
            &std::fs::read_to_string(dir.join("aoyama_ring.pit.json")).expect("pit asset"),
        )
        .expect("pit asset parses");
        t.attach_pit_lane(def);
        t
    }

    fn at(track: &Track, ego_s: f64, s: f64, t: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds: track.signed_delta_s(ego_s, s),
            t,
            s_dot: 10.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.3,
            half_width: 0.95,
        }
    }

    #[test]
    fn only_cars_on_the_pit_surface_beyond_the_track_edges_are_skipped() {
        let tr = track();
        let ego = 3600.0;
        // In the lane in the zone, and on the entry strip past the track's edge: skipped.
        assert!(on_pit_surface(&at(&tr, ego, 3800.0, 15.0), ego, &tr));
        assert!(on_pit_surface(&at(&tr, ego, 3745.0, 13.0), ego, &tr));
        // On the track where the entry strip overlaps it (s 3690, t 6), and on the racing
        // line elsewhere: ordinary traffic.
        assert!(!on_pit_surface(&at(&tr, ego, 3690.0, 6.0), ego, &tr));
        assert!(!on_pit_surface(&at(&tr, ego, 3745.0, 0.0), ego, &tr));
        // Without a pit lane: never.
        let plain = load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        assert!(!on_pit_surface(&at(&plain, ego, 3800.0, 15.0), ego, &plain));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
