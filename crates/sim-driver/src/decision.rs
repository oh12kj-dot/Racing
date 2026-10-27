//! Decision 層 — Phase 2 は [`DriverMode::FreeAir`] のみを生成する。
//!
//! モード遷移のヒステリシスと最小滞在時間の**仕組み**は Phase 2 でも実装しておく
//! （遷移先が 1 つしかないだけ）。トラジェクトリ重みは必ず時間平滑化して返す
//! （ステップ変化は `ARCHITECTURE.md` §12-8 の禁止アンチパターン）。

use crate::controller::deliverable_brake_decel;
use crate::lateral::LateralPath;
use crate::model::{DriverModel, DriverState};
use crate::perception::{
    PerceivedCar, PerceivedGap, PerceivedSelf, PerceivedTraffic, TRAFFIC_K_FWD,
};
use crate::planner::offset_transition_length;
use crate::traffic_gate::projected_half_extents;
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::{approach_exponential, clamp, lerp, saturate, wrap_angle, Rng};
use sim_track::Track;
use sim_vehicle::AeroWake;

/// `ARCHITECTURE.md` §6 のドライバーモード。**enum は全体を定義する**
/// （後から形式を変えないため）。Phase 2 が生成するのは [`DriverMode::FreeAir`] のみ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverMode {
    /// フリーエア（前走車の影響なし）。
    FreeAir,
    /// 追走。
    Following,
    /// 攻撃（追い抜きを狙う）。
    Attacking,
    /// 防御。
    Defending,
    /// 並走。
    SideBySide,
    /// 接触回避。
    Avoiding,
    /// コースオフからの復帰。
    Recovering,
    /// ピットイン。
    PitIn,
    /// ピットアウト。
    PitOut,
    /// イエロー区間。
    UnderYellow,
    /// セーフティカー。
    SafetyCar,
    /// ブルーフラッグ（周回遅れ）。
    BlueFlag,
}

/// Decision 層の出力。Planner はこの重みを必ず経由して `t_target` を作る。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriverIntent {
    /// 現在のモード。
    pub mode: DriverMode,
    /// 目標車間時間 [s]（`DriverModel` から創発。`Following` かどうかに関わらず常に
    /// 有効な値を持つ——`Planner` が `Following` のときだけ実際に使う）。
    pub target_gap: f64,
    /// 関与度 `0..1`。`Following` で `1.0` へ漸近、それ以外は `0.0` へ漸近。
    pub engagement: f64,
    /// リスク予算 `0..1`。`aggression` / `risk_tolerance` / `confidence` から、平滑化して。
    pub risk_budget: f64,
    /// 基準トラジェクトリの重み。Phase 2 は `1.0`（平滑化して漸近）。
    pub w_reference: f64,
    /// 防御ラインの重み。Phase 2 は `0.0`。
    pub w_defensive: f64,
    /// 追い抜きラインの重み。Phase 2 は `0.0`。
    pub w_overtake: f64,
    /// 回避要求（TASK-4-7b）。`self.mode == Avoiding` のときだけ `Some`。
    pub avoidance: Option<AvoidanceRequest>,
}

/// トラジェクトリ重みとリスク予算の時間平滑化の時定数 [s]。
const TAU_WEIGHT: f64 = 0.4;
/// モードの最小滞在 tick 数（ヒステリシス。Phase 2 は遷移が起きないが仕組みは持つ）。
const MIN_DWELL_TICKS: u64 = 30;

/// 目標車間時間 [s]。`racecraft`/`risk_tolerance`/`aggression` が低いドライバー
/// （慎重）の値。TASK-3-8: 車間は `DriverModel` から創発させる（`CLAUDE.md` 原則 3・
/// 定数で一律の車間を与えてはならない）ため、これ自体は「能力 0 側の端点」にすぎない。
pub(crate) const TARGET_GAP_TIME_CAUTIOUS_S: f64 = 0.9;
/// 同（能力 1 側・自信のあるドライバーはより短い車間で追走する）。
const TARGET_GAP_TIME_CONFIDENT_S: f64 = 0.4;
/// 車間距離の下限 [m]（`v -> 0` でも車間時間だけに頼らないための床。速度 0 の
/// グリッド発進直後でも隣接車を検出できる——TASK-3-8 Acceptance (A) の要件）。
pub(crate) const MIN_GAP_M: f64 = 6.0;
/// `Following` へ入るしきい値（目標車間に対する倍率）。
const FOLLOW_ENTER_FACTOR: f64 = 1.0;
/// `Following` から抜けるしきい値（`ENTER` より大きいヒステリシス）。
pub(crate) const FOLLOW_EXIT_FACTOR: f64 = 1.5;

// ============================================================= TASK-4-7b A-3/A-4
// ハザード述語（純関数群）と Decision の回避状態機械。

/// `s_dot < ratio·v_p` の基準比率（4-1 / 4-3 の対象条件・保持で共有）。
const STOP_RATIO_THRESHOLD: f64 = 0.5;
/// 正常走行ガードの比率（`normal` 判定）。
const Q3_NORMAL_RATIO: f64 = 0.8;
/// 4-2（スピン）の `yaw_line` しきい値 [rad]。
const YAW_SPIN_THRESHOLD_RAD: f64 = 0.5;
/// 4-2（スピン）の `t_dot_line` しきい値 [m/s]。
const T_DOT_SPIN_THRESHOLD_MPS: f64 = 5.0;
/// 4-3（間に合わない接近）の安全係数。
const CLOSING_SAFETY_FACTOR: f64 = 0.9;
/// 接近ゲートの相対速度しきい値 [m/s]（進入のみ）。
const V_CLOSE_MIN_MPS: f64 = 2.0;
/// 横重なり判定のマージン [m]（進入）。
const OVERLAP_MARGIN_M: f64 = 0.3;
/// 横重なり判定の追加マージン [m]（保持）。
const EXIT_OVERLAP_EXTRA_M: f64 = 0.5;
/// 制動距離マージン [m]（`margin = hl_sum + STOP_BUFFER_M`）。
const STOP_BUFFER_M: f64 = 2.0;
/// 計画制動減速度の安全係数。
///
/// TASK-4-7c F-1（Architect 裁定・Step 1‴）: `planner.rs` の運動学的安全速度上限も
/// 同じ係数を使うため `pub(crate)` にした。値・意味は変えていない。
pub(crate) const BRAKE_PLAN_SAFETY: f64 = 0.9;
/// ペダルレートの下限 [1/s]（`controller.rs` の下限 3 を写した値・`controller.rs` は変更しない）。
///
/// TASK-4-7c F-1（Architect 裁定・Step 1‴）: `planner.rs` からも参照するため `pub(crate)` にした。
pub(crate) const PEDAL_RATE_MIN_PER_S: f64 = 3.0;
/// 横目標のクリアランスマージン [m]。
const W_CLEAR_MARGIN_M: f64 = 1.0;
/// 横目標評価の後方確認距離 [m]。
const REAR_CLEAR_MARGIN_M: f64 = 10.0;
/// 横目標の実行可能性を走査する刻み [m]（Q2 裁定 4・是正 L）。`planner.rs` の
/// `HORIZON_STEP_M` と同じ値・同じ根拠（層をまたいだ共有定数は作らない方針）。
const LAT_FEAS_STEP_M: f64 = 5.0;
/// 保持側のヒステリシス倍率（4-1 / 4-2 / 4-3 の保持で共有）。
const EXIT_MARGIN: f64 = 1.2;

/// Decision の回避要求（TASK-4-7b A-4）。`Planner` が `v_cap` / `lateral_target` を
/// 消費する。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvoidanceRequest {
    /// 速度上限 [m/s]（`None` なら制限しない）。
    pub v_cap: Option<f64>,
    /// 横目標 [m]（基準線からのオフセット。`None` なら減速のみ）。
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
    /// 自車に実適用されたウェイク（TASK-4-6b）。制動能力だけに用いる。
    pub own_aero_wake: AeroWake,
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
    gap: f64,
    hl_sum: f64,
    v_p: f64,
    yaw_line: f64,
    t_dot_line: f64,
    in_limits: bool,
    normal: bool,
    margin: f64,
    a_plan: f64,
    v_haz: f64,
    t_pred: f64,
    /// 是正 3 (i): ラッチ中の車がまだ抜けていない
    /// （`signed_delta_s(s_self, s_obj) >= -(REAR_CLEAR_MARGIN_M + hl_sum)`）。
    rear_clear_ok: bool,
}

/// 計画制動減速度 `a_plan`（TASK-4-7c F-1・Architect 裁定 Step 1‴・[`candidate_geom`] から抽出）。
///
/// 摩擦楕円の残り（[`deliverable_brake_decel`]）に、スキル由来のマージンと
/// [`BRAKE_PLAN_SAFETY`] を掛けたもの。`candidate_geom` と `planner.rs` の F-1 が
/// 同じ式を共有する（ビット不変のリファクタ・式そのものは変えていない）。
#[cfg(test)]
pub(crate) fn plan_brake_accel(
    envelope: &PerformanceEnvelope,
    v: f64,
    curvature: f64,
    braking_skill: f64,
) -> f64 {
    plan_brake_accel_with_wake(envelope, v, curvature, braking_skill, AeroWake::NEUTRAL)
}

/// TASK-4-6b: 自車に実適用されたウェイクを制動能力だけへ反映する版。
pub(crate) fn plan_brake_accel_with_wake(
    envelope: &PerformanceEnvelope,
    v: f64,
    curvature: f64,
    braking_skill: f64,
    wake: AeroWake,
) -> f64 {
    crate::braking::deliverable_brake_decel(envelope, v, curvature, braking_skill, 1.0, wake)
        * lerp(0.80, 1.00, braking_skill)
        * BRAKE_PLAN_SAFETY
}

#[cfg(test)]
mod plan_brake_accel_tests {
    use super::*;
    use sim_vehicle::VehicleParams;

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    fn envelope() -> PerformanceEnvelope {
        let params = VehicleParams::from_json_str(SPEC_JSON)
            .expect("gt_proto_a.spec.json loads and validates");
        PerformanceEnvelope::from_params(&params)
    }

    /// U-4（TASK-4-7c Step 2）: `plan_brake_accel` は、抽出前に `candidate_geom` に
    /// インラインで書かれていた式（`deliverable_brake_decel(...) *
    /// lerp(0.80,1.00,braking_skill) * BRAKE_PLAN_SAFETY`）とビット単位で一致する。
    #[test]
    fn t_f1_u4_plan_brake_accel_matches_inlined_formula_bit_for_bit() {
        let env = envelope();
        for v in [0.0, 5.0, 20.0, 30.0, 51.96, 80.0] {
            for curvature in [0.0, 0.01, -0.02, 0.05] {
                for skill in [0.0, 0.3, 0.5, 0.8, 1.0] {
                    let extracted = plan_brake_accel(&env, v, curvature, skill);
                    let inlined = deliverable_brake_decel(&env, v, curvature, skill, 1.0)
                        * lerp(0.80, 1.00, skill)
                        * BRAKE_PLAN_SAFETY;
                    assert_eq!(
                        extracted.to_bits(),
                        inlined.to_bits(),
                        "v={v} curvature={curvature} skill={skill}: \
                         extracted={extracted} != inlined={inlined}"
                    );
                }
            }
        }
    }
}

fn candidate_geom(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    braking_skill: f64,
    ctx: &HazardContext<'_>,
) -> CandidateGeom {
    let s_obj = ctx.track.wrap_s(perceived_s + c.ds);
    let gap = c.ds;
    let hl_sum = ctx.ego_half_length + c.half_length;
    let (t_r, t_l) = ctx.corridor.limit_bounds(s_obj);
    let v_p = ctx.speed_profile.v_at(s_obj);
    let h = ctx.trajectory.heading_offset_at(s_obj);
    let yaw_line = wrap_angle(c.yaw_rel - h);
    let t_dot_line = c.t_dot - c.s_dot * h.tan();
    let in_limits = t_r <= c.t && c.t <= t_l;
    let normal = in_limits && c.s_dot >= Q3_NORMAL_RATIO * v_p;
    let margin = hl_sum + STOP_BUFFER_M;
    let a_plan = plan_brake_accel_with_wake(
        ctx.envelope,
        v_self,
        ctx.trajectory.curvature_at(perceived_s),
        braking_skill,
        ctx.own_aero_wake,
    );
    let d_delay = v_self * ctx.preview_delay_s + 0.5 * v_self / PEDAL_RATE_MIN_PER_S;
    // 前車が出しうる制動減速度の上限（Q3 裁定で追加）。全車同一車種なので自車の
    // envelope（直線・skill 1）で代用する。`a_plan` 未満にはしない（旧式より緩くしない）。
    let a_lead = deliverable_brake_decel(ctx.envelope, c.s_dot.max(0.0), 0.0, 1.0, 1.0).max(a_plan);
    let v_haz = ((a_plan / a_lead) * (c.s_dot.max(0.0)).powi(2)
        + 2.0 * a_plan * (gap - margin - d_delay).max(0.0))
    .sqrt();
    // Q3 裁定で改訂: 予測がリミットより外へ外挿されることは禁じるが、既に外にいる車は
    // 実位置のまま扱う（リミット内の車には旧式とビット同一）。
    let t_pred = clamp(
        c.t + c.t_dot * gap / v_self.max(1.0),
        t_r.min(c.t),
        t_l.max(c.t),
    );
    let rear_clear_ok =
        ctx.track.signed_delta_s(perceived_s, s_obj) >= -(REAR_CLEAR_MARGIN_M + hl_sum);
    CandidateGeom {
        s_obj,
        gap,
        hl_sum,
        v_p,
        yaw_line,
        t_dot_line,
        in_limits,
        normal,
        margin,
        a_plan,
        v_haz,
        t_pred,
        rear_clear_ok,
    }
}

/// 接近ゲート（是正 2・進入のみ）。
fn approach_gate(v_self: f64, c: &PerceivedCar) -> bool {
    v_self - c.s_dot > V_CLOSE_MIN_MPS
}

/// F-4-7-17（Opus 診断・是正・2026-09-28）: `g.gap > g.hl_sum` を追加した。すでに
/// 縦に重なって並んでいる車（`gap <= hl_sum`）には 4-1 を立てない——そのような車は
/// 減速しても横の接触を防げず、ego をその車の速度へ貼り付けるだけになる
/// （発進直後、千鳥配置のグリッドで隣接車と縦に並んだ瞬間に誤って `Avoiding` へ
/// 入り、7 秒の追い越し窓内で追い越せなくなっていた）。4-3 にはすでに同じ原則が
/// `g.gap > g.margin` として適用されている（Q3 裁定）が、4-1 には抜けていた。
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

fn hazard_4_3_entry(c: &PerceivedCar, g: &CandidateGeom, v_self: f64) -> bool {
    let slow_or_off_in = !g.in_limits || c.s_dot < STOP_RATIO_THRESHOLD * g.v_p;
    let a_needed = (v_self - c.s_dot).max(0.0).powi(2) / (2.0 * (g.gap - g.margin).max(0.1));
    // Q3 裁定で追加: 停止余裕の内側（縦に重なって並んでいる車）には 4-3 を立てない
    // （a_needed の分母の下限 0.1 が「並んでいる」を無限大の制動要求に変換していた）。
    g.gap > g.margin && slow_or_off_in && a_needed > CLOSING_SAFETY_FACTOR * g.a_plan
}

fn hazard_4_3_hold(c: &PerceivedCar, g: &CandidateGeom, v_self: f64) -> bool {
    let slow_or_off_hold = !g.in_limits || c.s_dot < EXIT_MARGIN * STOP_RATIO_THRESHOLD * g.v_p;
    let a_needed = (v_self - c.s_dot).max(0.0).powi(2) / (2.0 * (g.gap - g.margin).max(0.1));
    // Q3 裁定で追加（進入と同じ前方条件）。
    g.gap > g.margin
        && slow_or_off_hold
        && a_needed > (CLOSING_SAFETY_FACTOR / EXIT_MARGIN) * g.a_plan
}

/// 対象車の矩形を基準線の座標で見たときの横方向の半幅（Q3 裁定 3）。`yaw_line = 0`
/// では `c.half_width` とビット同一（`sin(0)=0, cos(0)=1`）。
fn w_obj(c: &PerceivedCar, g: &CandidateGeom) -> f64 {
    c.half_length * g.yaw_line.sin().abs() + c.half_width * g.yaw_line.cos().abs()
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

/// 進入述語（ガード・接近ゲート・3 類型・横重なり=確定済み経路の合成。TASK-4-7b A-3/A-4）。
fn entry_qualifies(
    c: &PerceivedCar,
    g: &CandidateGeom,
    v_self: f64,
    ego_hw: f64,
    t_plan_committed: f64,
) -> bool {
    !g.normal
        && approach_gate(v_self, c)
        && (hazard_4_1_entry(c, g, v_self) || hazard_4_2_entry(g) || hazard_4_3_entry(c, g, v_self))
        && lateral_overlap(c, g, ego_hw, t_plan_committed, 0.0)
}

/// 保持述語（ガード・是正 3 (i)(ii)(iii)・3 類型・横重なり=回避しない経路の合成。
/// TASK-4-7b A-4 是正 3）。
fn hold_qualifies(
    c: &PerceivedCar,
    g: &CandidateGeom,
    v_self: f64,
    ego_hw: f64,
    t_plan_scenario: f64,
) -> bool {
    !g.normal
        && g.rear_clear_ok // 是正 3 (i)
        && (hazard_4_1_hold(c, g) || hazard_4_2_hold(g) || hazard_4_3_hold(c, g, v_self)) // 是正 3 (ii)
        && lateral_overlap(c, g, ego_hw, t_plan_scenario, EXIT_OVERLAP_EXTRA_M) // 是正 3 (iii)
}

/// 前方スロットのうち進入条件を満たす、`gap` 最小（同値なら `id` 最小）の候補を探す
/// （TASK-4-7b A-4・ラッチ取得と再割り当てで共有する）。
fn find_best_entry_candidate<'a>(
    traffic: &'a PerceivedTraffic,
    perceived_s: f64,
    v_self: f64,
    braking_skill: f64,
    ctx: &HazardContext<'_>,
) -> Option<&'a PerceivedCar> {
    let mut best: Option<(f64, &PerceivedCar)> = None;
    for c in traffic.cars[..TRAFFIC_K_FWD].iter().flatten() {
        let g = candidate_geom(c, perceived_s, v_self, braking_skill, ctx);
        let t_plan = ctx.trajectory.t_at(g.s_obj)
            + ctx
                .committed_offset
                .map_or(0.0, |p| p.dt(ctx.track, g.s_obj));
        if entry_qualifies(c, &g, v_self, ctx.ego_half_width, t_plan) {
            let better = match best {
                None => true,
                Some((best_gap, best_c)) => {
                    g.gap < best_gap || (g.gap == best_gap && c.id < best_c.id)
                }
            };
            if better {
                best = Some((g.gap, c));
            }
        }
    }
    best.map(|(_, c)| c)
}

/// ラッチ中の対象の横目標を評価する（TASK-4-7b A-4 手順 4）。
#[allow(clippy::too_many_arguments)]
fn evaluate_lateral_target(
    c: &PerceivedCar,
    perceived_s: f64,
    v_self: f64,
    reaction_time: f64,
    braking_skill: f64,
    ctx: &HazardContext<'_>,
    traffic: &PerceivedTraffic,
) -> Option<f64> {
    let g = candidate_geom(c, perceived_s, v_self, braking_skill, ctx);
    let w_clear = ctx.ego_half_width + w_obj(c, &g) + W_CLEAR_MARGIN_M;
    let cur = ctx.committed_offset.map_or(0.0, |p| p.target());
    let t_ref_obj = ctx.trajectory.t_at(g.s_obj);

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
        // (ii) 他の候補（ラッチ以外の全スロット）が目標と横重ならない。
        for other in traffic.cars.iter().flatten() {
            if other.id == c.id {
                continue;
            }
            let og = candidate_geom(other, perceived_s, v_self, braking_skill, ctx);
            if lateral_overlap(other, &og, ctx.ego_half_width, target_t, 0.0) {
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

/// Decision 層の状態機械。
pub struct Decision {
    mode: DriverMode,
    ticks_in_mode: u64,
    risk_budget: f64,
    w_reference: f64,
    w_defensive: f64,
    w_overtake: f64,
    engagement: f64,
    rng: Rng,
    /// 回避ラッチ（TASK-4-7b A-4）。
    latch: Option<AvoidLatch>,
}

impl Decision {
    /// `rng` は `Driver::new` が `derive("decision")` で用意した系列。
    pub fn new(rng: Rng) -> Decision {
        Decision {
            mode: DriverMode::FreeAir,
            ticks_in_mode: 0,
            risk_budget: 0.5,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            engagement: 0.0,
            rng,
            latch: None,
        }
    }

    /// 現在のモード（読み出し）。
    pub fn mode(&self) -> DriverMode {
        self.mode
    }

    /// 1 tick 進めて [`DriverIntent`] を返す。
    ///
    /// `perceived` は自車の認知状態（速度の参照に使う）、`gap` は
    /// [`crate::Perception::update`] が返す前走車との認知された関係
    /// （TASK-3-8・生の他車真値をここへ直接渡してはならない）。
    pub fn update(
        &mut self,
        model: &DriverModel,
        state: &DriverState,
        perceived: &PerceivedSelf,
        gap: Option<PerceivedGap>,
        traffic: &PerceivedTraffic,
        ctx: &HazardContext<'_>,
    ) -> DriverIntent {
        let prev_mode = self.mode;
        let prev_ticks = self.ticks_in_mode;

        // --- 目標車間（DriverModel から創発。定数で一律の車間を与えない）---
        let confident =
            saturate(0.5 * model.racecraft + 0.3 * model.risk_tolerance + 0.2 * model.aggression);
        let target_gap_time = lerp(
            TARGET_GAP_TIME_CAUTIOUS_S,
            TARGET_GAP_TIME_CONFIDENT_S,
            confident,
        );
        let desired_gap_m = MIN_GAP_M + target_gap_time * perceived.speed.max(0.0);

        // --- モード遷移: 前走車が desired_gap_m 圏内なら Following（デッドバンド + 最小滞在）---
        let desired = match gap {
            Some(g) if g.gap_s < desired_gap_m * FOLLOW_ENTER_FACTOR => DriverMode::Following,
            Some(g)
                if self.mode == DriverMode::Following
                    && g.gap_s < desired_gap_m * FOLLOW_EXIT_FACTOR =>
            {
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

        // --- 回避の上書き（TASK-4-7b A-4・`engagement` の計算の前）---
        let v_self = perceived.speed.max(0.0);
        let braking_skill = model.braking_skill;

        if self.latch.is_some() && prev_mode == DriverMode::Avoiding {
            let hold = self
                .latch
                .and_then(|latch| {
                    traffic
                        .cars
                        .iter()
                        .flatten()
                        .find(|c| c.id == latch.id)
                        .map(|c| (latch, c))
                })
                .is_some_and(|(_latch, c)| {
                    // Amendment 9 second correction: a car entirely behind ego is not a
                    // forward hazard; its own driver owns that separation. Release.
                    if entirely_behind(c, ctx.ego_half_length) {
                        return false;
                    }
                    let g = candidate_geom(c, perceived.s, v_self, braking_skill, ctx);
                    let t_plan_scenario = ctx.trajectory.t_at(g.s_obj) + ctx.scenario_offset;
                    hold_qualifies(c, &g, v_self, ctx.ego_half_width, t_plan_scenario)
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
            if let Some(c) =
                find_best_entry_candidate(traffic, perceived.s, v_self, braking_skill, ctx)
            {
                self.latch = Some(AvoidLatch {
                    id: c.id,
                    lateral_target: None,
                });
                self.mode = DriverMode::Avoiding;
                self.ticks_in_mode = 0;
            }
        } else if self.mode == DriverMode::Avoiding {
            // 是正 3 契約: 「より近い別の候補」だけに付け替える。`find_best_entry_candidate`
            // は進入条件を満たす最小 gap の候補を返すだけで、それがラッチ中の対象より
            // 遠いことがある（ラッチ中の対象は保持のゆるい閾値でまだ有効なのに、
            // 進入水準を満たさなくなっている場合）。そのケースで無条件に付け替えると、
            // 実際に一番近いハザードから目を離してしまう（v_cap/横目標が遠い方の車に
            // 向いてしまう）——これが B2-4 で観測された接触の原因だった。
            let current_gap = self
                .latch
                .and_then(|latch| traffic.cars.iter().flatten().find(|c| c.id == latch.id))
                .map(|c| c.ds);
            if let Some(c) =
                find_best_entry_candidate(traffic, perceived.s, v_self, braking_skill, ctx)
            {
                let closer = match current_gap {
                    Some(cur) => c.ds < cur,
                    None => true, // ラッチ中の対象がもう traffic に見えないなら付け替える。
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
                Some(p) => p.is_complete(ctx.track, ctx.track.wrap_s(perceived.s)),
            };
            if committed_ready {
                if let Some(latch) = self.latch {
                    if latch.lateral_target.is_none() {
                        if let Some(c) = traffic.cars.iter().flatten().find(|c| c.id == latch.id) {
                            let lt = evaluate_lateral_target(
                                c,
                                perceived.s,
                                v_self,
                                model.reaction_time,
                                braking_skill,
                                ctx,
                                traffic,
                            );
                            if let Some(l) = &mut self.latch {
                                l.lateral_target = lt;
                            }
                        }
                    }
                }
            }
        }

        let avoidance = if self.mode == DriverMode::Avoiding {
            self.latch.map(|latch| {
                let v_cap = traffic
                    .cars
                    .iter()
                    .flatten()
                    .find(|c| c.id == latch.id)
                    .and_then(|c| {
                        let g = candidate_geom(c, perceived.s, v_self, braking_skill, ctx);
                        let t_plan_committed = ctx.trajectory.t_at(g.s_obj)
                            + ctx
                                .committed_offset
                                .map_or(0.0, |p| p.dt(ctx.track, g.s_obj));
                        if lateral_overlap(c, &g, ctx.ego_half_width, t_plan_committed, 0.0) {
                            Some(g.v_haz)
                        } else {
                            None
                        }
                    });
                AvoidanceRequest {
                    v_cap,
                    lateral_target: latch.lateral_target,
                }
            })
        } else {
            None
        };

        let engagement_target = if self.mode == DriverMode::Following {
            1.0
        } else {
            0.0
        };
        self.engagement =
            approach_exponential(self.engagement, engagement_target, TAU_WEIGHT, SIM_DT);

        // --- リスク予算: 能力値 + 自信 + 判断のゆらぎ ---
        let base =
            saturate(0.5 * model.aggression + 0.3 * model.risk_tolerance + 0.2 * state.confidence);
        let jitter = self
            .rng
            .normal(0.0, 0.03 * (1.0 - model.consistency).max(0.0));
        let risk_target = saturate(base + jitter);
        self.risk_budget =
            approach_exponential(self.risk_budget, risk_target, TAU_WEIGHT, SIM_DT).clamp(0.0, 1.0);

        // --- トラジェクトリ重み: Phase 2 は Reference=1 へ漸近（ステップ変化禁止）---
        self.w_reference = approach_exponential(self.w_reference, 1.0, TAU_WEIGHT, SIM_DT);
        self.w_defensive = approach_exponential(self.w_defensive, 0.0, TAU_WEIGHT, SIM_DT);
        self.w_overtake = approach_exponential(self.w_overtake, 0.0, TAU_WEIGHT, SIM_DT);

        DriverIntent {
            mode: self.mode,
            target_gap: target_gap_time,
            engagement: self.engagement,
            risk_budget: self.risk_budget,
            w_reference: self.w_reference,
            w_defensive: self.w_defensive,
            w_overtake: self.w_overtake,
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
mod hazard_4_1_entry_tests {
    use super::*;

    fn car(s_dot: f64) -> PerceivedCar {
        PerceivedCar {
            id: 1,
            ds: 10.0,
            t: 0.0,
            s_dot,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.36,
            half_width: 1.0,
        }
    }

    fn geom(gap: f64, hl_sum: f64, v_p: f64, yaw_line: f64) -> CandidateGeom {
        CandidateGeom {
            s_obj: 10.0,
            gap,
            hl_sum,
            v_p,
            yaw_line,
            t_dot_line: 0.0,
            in_limits: true,
            normal: false,
            margin: hl_sum + 2.0,
            a_plan: 6.0,
            v_haz: v_p,
            t_pred: 0.0,
            rear_clear_ok: true,
        }
    }

    /// F-4-7-17: すでに縦に重なって並んでいる低速車（`gap <= hl_sum`）には
    /// 4-1 を立てない——減速しても横の接触を防げず、ego をその速度へ貼り付ける
    /// だけになるため（発進直後、グリッド千鳥配置の隣接車と並んだ瞬間の誤検出）。
    #[test]
    fn t_f_4_7_17_u1_overlapping_slow_car_does_not_enter() {
        let c = car(1.0); // v_p=10 の 0.5 未満で 4-1 条件自体は満たす
        let g = geom(4.72 - 0.5, 4.72, 10.0, 0.0); // gap < hl_sum
        assert!(
            !hazard_4_1_entry(&c, &g, 20.0),
            "gap <= hl_sum の低速車は 4-1 に入ってはならない（F-4-7-17）"
        );
    }

    /// 境界: `gap` が `hl_sum` をわずかに超えれば、4-1 は通常どおり入る。
    #[test]
    fn t_f_4_7_17_u2_just_clear_slow_car_enters() {
        let c = car(1.0);
        let g = geom(4.72 + 0.5, 4.72, 10.0, 0.0); // gap > hl_sum
        assert!(
            hazard_4_1_entry(&c, &g, 20.0),
            "gap > hl_sum まで回復すれば 4-1 は通常どおり入る"
        );
    }

    /// F-4-7-17 の変更は 4-2（スピン）には影響しない: 縦に重なっていても
    /// （`gap <= hl_sum`）、大きな `yaw_line` を持つ車には 4-2 が立つ。
    #[test]
    fn t_f_4_7_17_u3_overlapping_spin_car_still_enters_via_4_2() {
        let g = geom(4.72 - 0.5, 4.72, 10.0, 0.8); // gap < hl_sum, yaw 0.8 > しきい値
        assert!(
            hazard_4_2_entry(&g),
            "4-2（スピン）は gap <= hl_sum でも通常どおり入るべき（F-4-7-17は4-1のみを変更）"
        );
    }
}
