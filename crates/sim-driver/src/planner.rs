//! Planner 層 — Decision の意図から `t_target` / `v_target` / 先読み距離を作る。
//!
//! **二重補正の禁止**（Quality Gate 対象）:
//! - バンクによるコーナリング速度の有利/不利は [`SpeedProfile`] に織り込み済み
//!   （`bank_assist = -g·sin(bank)·sign(κ)`）。Planner / Controller で再補正しない。
//! - 標高勾配の along-track 重力成分（Aoyama 最大 ≈ 0.407 m/s²）は [`SpeedProfile`] が
//!   **未考慮**（TASK-2-1 申し送り R8）。下り braking zone がわずかに楽観的だが、
//!   本層で勾配項を足して埋めてはならない（`SpeedProfile` 側と併せて直すべき債務）。
//! - 曲率は必ず [`Trajectory::curvature_at`]。`Track::frame_at().curvature`
//!   （センターライン曲率）は継ぎ目にオーバーシュートが残る（TASK-1A-5 LOW-1）。

use crate::controller::deliverable_brake_decel;
use crate::decision::{DriverIntent, DriverMode};
use crate::interaction::{GapLaw, Interaction};
use crate::lateral::{
    engagement_bounds, plan_settling, GeometryCtx, GridLane, LaneMerge, LanePath, LateralPath,
    PathOwner, SettlingOutcome,
};
use crate::lateral_control::LateralGains;
use crate::model::DriverModel;
use crate::perception::PerceivedSelf;
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, ProfileFamily, SpeedProfile, Trajectory};
use sim_math::DetMath;
use sim_math::{approach_exponential, clamp, lerp, saturate};
use sim_track::Track;
use std::sync::Arc;

/// Source that supplied the final Planner target, before the Controller and pedal overrides.
/// On an exact tie, the first restriction in the Planner's evaluation order wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TargetRestriction {
    #[default]
    /// No finite target has been recorded.
    Unavailable,
    /// Current station’s physical speed profile cap.
    Profile,
    /// Driver’s margin below the corner profile.
    CornerMargin,
    /// Look-ahead braking for the upcoming profile.
    BrakingHorizon,
    /// Driver’s requested free pace.
    Pace,
    /// Extra curvature of the actual lateral path.
    PathCurvature,
    /// Hard in-path interaction bound.
    TrafficSafety,
    /// Normal following regulation.
    FollowingGap,
    /// Bounded gap regulation during braking-only avoidance.
    BrakingAvoidanceGap,
    /// Stale-perception fallback.
    StaleTraffic,
    /// Start-phase yield.
    StartYield,
    /// External cap without more specific provenance.
    ExplicitSpeedCap,
    /// Blue-flag yield cap.
    BlueFlag,
    /// Off-track recovery speed cap.
    RejoinSpeed,
    /// Green-flag passing preparation speed cap.
    GreenPreparation,
    /// Pit procedure speed cap.
    PitSpeed,
    /// Abort-feasible engagement speed cap.
    AbortFeasibility,
    /// Projected lead-braking speed cap.
    LeadBraking,
    /// Pit traffic give-way cap.
    GiveWay,
    /// Pit traffic bypass speed cap.
    PitBypass,
    /// Engagement dropping-behind cap.
    EngagementAbort,
    /// Retiring car’s stopping profile.
    Retirement,
    /// Pass-by-eye speed cap.
    HazardEye,
    /// Local hazard approach speed cap.
    LocalHazard,
    /// Queue stand-off speed cap.
    Queue,
    /// Over-slowed corner mistake cap.
    CornerMistake,
    /// Late-braking entry scrub cap.
    EntryScrub,
    /// Nonnegative target clamp.
    ZeroFloor,
}

/// Planner 1 tick の出力。
#[derive(Clone, Copy, PartialEq)]
pub struct Plan {
    /// 目標横位置 [m]（トラック局所 `t`。+t が左）。`Corridor` のクランプが唯一の出口。
    pub t_target: f64,
    /// 目標速度 [m/s]。**必ず `0 <= v_target <= speed_profile.v_at(s)`**（T-AI-04）。
    pub v_target: f64,
    /// Pure Pursuit の先読み距離 [m]。
    pub lookahead_m: f64,
    /// 先読み地点の弧長（デバッグ / Engineering View 用）。
    pub aim_s: f64,
    /// オフセット経路が有効なときの追加情報（TASK-4-4）。`None` は「基準線をそのまま
    /// 追従」——K-14 以前の挙動と等価。
    pub offset: Option<PlanOffset>,
    /// 安全上限 `v_S` を現在速度が超えているときの制動減速度 `a_b` [m/s^2]
    /// （ADR-0011 監査 N1）。Controller はこの減速度を出すペダルをフィードフォワードで
    /// 踏む（タイヤ限界キャップが上限）。`None` は超えていない（単独走行は常に `None`）。
    pub safe_brake_decel: Option<f64>,
    /// Overtaking realistic R1 (ownership on): the Controller's speed loop and the release of the
    /// safety feed-forward use the stabilisation-path speed. `false`: the preview speed, as before.
    pub fast_speed: bool,
    /// The safety bound `v_S` of this plan [m/s] (`+inf` without one).
    pub safe_v: f64,
    /// Overtaking realistic R3 (with `fast_speed`): the gap law alone limits `v_target`; the
    /// Controller does not brake for it (coast).
    pub gap_coast: bool,
    /// Racecraft v2: `(the lowest target to brake for, the limit to lift for)` [m/s]: the gap law
    /// alone is not braked for, and the throttle closes before a limit. `None` with the switch off.
    pub pedals: Option<(f64, f64)>,
}

/// The derived format of the fields before realistic R1; `fast_speed` and `safe_v` only when
/// `fast_speed` is set (the race digests hash this text; off stays the same text).
impl std::fmt::Debug for Plan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Plan");
        d.field("t_target", &self.t_target)
            .field("v_target", &self.v_target)
            .field("lookahead_m", &self.lookahead_m)
            .field("aim_s", &self.aim_s)
            .field("offset", &self.offset)
            .field("safe_brake_decel", &self.safe_brake_decel);
        if self.fast_speed {
            d.field("fast_speed", &self.fast_speed)
                .field("safe_v", &self.safe_v)
                .field("gap_coast", &self.gap_coast);
        }
        d.finish()
    }
}

impl Plan {
    pub(crate) fn zeroed() -> Plan {
        Plan {
            t_target: 0.0,
            v_target: 0.0,
            lookahead_m: LOOKAHEAD_MIN_M,
            aim_s: 0.0,
            offset: None,
            safe_brake_decel: None,
            fast_speed: false,
            safe_v: f64::INFINITY,
            gap_coast: false,
            pedals: None,
        }
    }
}

/// `t_target` の時間平滑化の時定数 [s]（C1 性を保つ。T-AI-03）。
const TAU_T_TARGET: f64 = 0.25;
/// `pace = 0` のときの目標速度スケール（物理限界 `v_cap` に対する割合）。
const PACE_SCALE_MIN: f64 = 0.90;
/// `pace = 1` のときの目標速度スケール。
///
/// TASK-2-3 Part F（Architect 承認）: 元は `1.00`。`ARCHITECTURE.md` §6 の
/// 「`pace` は物理限界より下の v_target 係数」に沿って `1.0` 未満に置く。実物理では
/// SpeedProfile の限界ちょうどを狙うとブレーキング/ターンインの余裕がなく、`v_target`
/// が `v_cap` に張り付いてコーナーで曲がりきれなかった。`v_target <= v_cap` と
/// `pace` 単調性は保たれる。
const PACE_SCALE_MAX: f64 = 0.98;
/// 先読み区間長のマージン [m]。
const LOOKAHEAD_MARGIN_M: f64 = 20.0;
/// 先読み区間長の上限 [m]。
const H_MAX: f64 = 400.0;
/// 先読み区間の走査刻み [m]。
const HORIZON_STEP_M: f64 = 5.0;
/// 計画減速度の下限 [m/s²]（先読み区間長を有限に保つためのフロア）。
pub(crate) const A_BRAKE_FLOOR: f64 = 1.0;
/// コーナー速度天井に対するドライバーモデル由来のマージン（`cornering_skill = 0` 側）。
///
/// TASK-2-5（Architect 契約 2026-09-11・§6-3）。`v_cap` は
/// [`PerformanceEnvelope::max_lat_accel`] で**物理的に正しく**なったが、完璧でない
/// ドライバーは限界より下を走る。これは*補償ではなくドライバーモデル*であり、
/// `ARCHITECTURE.md` §6 の `pace` と同じ性格。曲率で重み付けはしない（κ 形状の補正は
/// 物理側の仕事になった）。**`CORNER_MARGIN_LOW` を 0.90 未満へ下げてはならない** —
/// 下げる必要が出たら物理モデル不足の証拠なので `PROPOSED DESIGN CHANGE` で報告する。
const CORNER_MARGIN_LOW: f64 = 0.93;
/// 同（`cornering_skill = 1` 側）。
const CORNER_MARGIN_HIGH: f64 = 0.99;
/// Pure Pursuit 先読み距離の定数項 [m]。
const LOOKAHEAD_BASE_M: f64 = 3.0;
/// Pure Pursuit 先読み距離の速度係数 [s]。
const LOOKAHEAD_TIME_S: f64 = 0.45;
/// Pure Pursuit 先読み距離の下限 [m]。
const LOOKAHEAD_MIN_M: f64 = 5.0;
/// Pure Pursuit 先読み距離の上限 [m]。
const LOOKAHEAD_MAX_M: f64 = 45.0;
/// コース外復帰で先読み延長を始める基準線からの横ズレ [m]。
pub(crate) const REJOIN_LAT_THRESHOLD_M: f64 = 3.0;
/// コース外復帰の進入勾配（縦 : 横）。`atan(1/3) ≈ 18.4°` の浅い角度で戻す。
const REJOIN_SLOPE: f64 = 3.0;
/// コース外復帰時の先読み上限 [m]。
const REJOIN_LOOKAHEAD_MAX_M: f64 = 150.0;

// --- TASK-4-4: オフセット経路（`docs/phase-4-lateral-authority.md` §2・
// TASK-4-2 Architect ゲート裁定の拘束的是正 1〜11 で確定した式）---

/// 遷移長下限（拘束 (i)・横加速度）の設計マージン。横予算の 4 割を基準線曲率に残す。
const FRAC_LAT: f64 = 0.6;
/// 遷移長下限（拘束 (ii)・最大ヘディング変化）の上限 [rad]。
const HEADING_ADD_MAX_RAD: f64 = 0.15;
/// `v_peak` を上から抑えるための縦加速度の上界 [m/s²]（TASK-4-2 ゲート裁定 是正 2）。
pub(crate) const A_LONG_BOUND_MPS2: f64 = 9.81;
/// 遷移長の下限 [m]。
const L_TRANS_MIN_M: f64 = 10.0;
/// quintic ease `f(u) = 10u³-15u⁴+6u⁵` の 1 階微分の最大値（`u=0.5`）。
const F1_MAX: f64 = 1.875;
/// quintic ease の 2 階微分の絶対値の最大値（`u=(3∓√3)/6`）。`10/√3`。
const F2_MAX: f64 = 5.773_502_691_896_258;
/// spawn 時の横偏差 `e0` をオフセット経路として取り込む下限 [m]。
/// 既存グリッドの恒久制約 `d_lat <= 2.117 m` の上に置く（TASK-4-2 ゲート裁定 是正 3）。
const E_CAPTURE_MIN_M: f64 = 2.5;
/// APP1 fix S5/S10b (Opus 2026-12-09, pre-registered, not tuned): a start lane wants to merge
/// once the car reaches this speed [m/s] ...
const V_LANE_REL_MPS: f64 = 40.0;
/// ... or has run this far from its grid slot [m] at no less than this speed [m/s] (S10b: the
/// lane phase stays short, and no merge starts below 30 m/s).
const D_LANE_MAX_M: f64 = 400.0;
const V_LANE_FLOOR_MPS: f64 = 30.0;

/// APP1 S10b merge trigger at speed `v` [m/s] and lane distance `x` [m].
fn lane_trigger(v: f64, x: f64) -> bool {
    v >= V_LANE_REL_MPS || (x >= D_LANE_MAX_M && v >= V_LANE_FLOOR_MPS)
}
/// A side-clearance transition is re-targeted when the request moves by more than this [m]
/// (Phase 5 Amendment 5 §3).
pub(crate) const SIDE_RETARGET_EPS_M: f64 = 0.5;
/// オフセット経路の横加速度予算利用率（`A_LAT_SAFETY` と同じ系譜の意図的な余裕）。
const A_LAT_PATH_UTIL: f64 = 0.95;
/// 遷移長下限（拘束 (iii)・予見追従）: `L >= N_PREVIEW · d_p(v_pk)`、
/// `d_p(v) = LOOKAHEAD_BASE_M + (LOOKAHEAD_TIME_S + reaction_time)·v`
/// （Pure Pursuit の先読み距離 + 予見遅延中の走行距離＝ドライバーの実効予見距離）。
/// S 字の各半分（`L/2`）を実効予見距離の 1.25 倍以上にする。TASK-4-4 P2 Architect 裁定
/// （2026-09-24）: 拘束 (i)(ii) だけでは `L ∝ |A|` となり小振幅ほど S 字が鋭くなる
/// （ピーク曲率 ∝ 1/|A|）。実測の破綻境界は `N ≈ 2.2`。2.5 は既定ドライバー
/// （`reaction_time = 0.25`）の静止発進で `L` がグリッドの 78 m 予算に収まる最大の
/// 切りのよい値（TASK-3-1b 裁定 §5 の幾何から決まり、P2 の結果から決めていない）。
const N_PREVIEW: f64 = 2.5;

/// オフセット経路（基準線からの横オフセット `Δt(s)`）。`start_offset` から `target` へ
/// quintic ease（C2 連続）で遷移する。`TASK-4-4` A-1。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffsetPath {
    /// 遷移の始点弧長 [m]。
    pub start_s: f64,
    /// 遷移開始時点のオフセット [m]。
    pub start_offset: f64,
    /// 遷移の目標オフセット [m]。
    pub target: f64,
    /// 遷移長 [m]（開始時に 1 回だけ確定・遷移中は固定）。
    pub l_trans: f64,
}

impl OffsetPath {
    /// 正規化パラメータ `u ∈ [0,1]`。
    fn u(&self, track: &Track, s: f64) -> f64 {
        saturate(track.signed_delta_s(self.start_s, s) / self.l_trans)
    }

    /// `Δt(s)`。
    pub fn dt(&self, track: &Track, s: f64) -> f64 {
        let u = self.u(track, s);
        let a = self.target - self.start_offset;
        let f = 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5);
        self.start_offset + a * f
    }

    /// `Δt'(s)`。`u` が端でクランプされているときは `0.0`。
    pub fn dt1(&self, track: &Track, s: f64) -> f64 {
        let u = self.u(track, s);
        if u <= 0.0 || u >= 1.0 {
            return 0.0;
        }
        let a = self.target - self.start_offset;
        (a / self.l_trans) * 30.0 * u * u * (1.0 - u) * (1.0 - u)
    }

    /// `Δt''(s)`。`u` が端でクランプされているときは `0.0`。
    pub fn dt2(&self, track: &Track, s: f64) -> f64 {
        let u = self.u(track, s);
        if u <= 0.0 || u >= 1.0 {
            return 0.0;
        }
        let a = self.target - self.start_offset;
        (a / (self.l_trans * self.l_trans)) * 60.0 * u * (1.0 - u) * (1.0 - 2.0 * u)
    }

    /// 遷移が完了しているか。
    pub fn is_complete(&self, track: &Track, s: f64) -> bool {
        track.signed_delta_s(self.start_s, s) >= self.l_trans
    }

    /// オフセット経路の曲率（平行オフセット項 + `Δt''`。TASK-4-2 ゲート裁定 是正 4）。
    pub fn kappa_path(&self, track: &Track, trajectory: &Trajectory, s: f64) -> f64 {
        let kappa = trajectory.curvature_at(s);
        let dt = self.dt(track, s);
        kappa / (1.0 - kappa * dt).max(0.5) + self.dt2(track, s)
    }
}

/// Planner の出力に添える追加情報（Controller の aim 点・曲率合成に使う）。`TASK-4-4` A-1。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanOffset {
    /// このオフセット経路。`lateral` が [`LateralPath::Offset`] のときは `lateral` の
    /// 経路そのもの（従来の読み手と同一）。R5B settling のときは同じ始点・端点・長さの
    /// 記述用 [`OffsetPath`]（値の評価には `lateral` を使うこと）。
    pub path: OffsetPath,
    /// 実際に評価される横経路（TASK-4-8 B2-1・owner-aware）。
    pub lateral: LateralPath,
    /// `lateral` の所有者。
    pub owner: PathOwner,
    /// aim 点の横位置（クランプ済み）[m]。
    pub aim_t: f64,
}

/// Length of the constant-offset path that replaces a just-started path on
/// interruption (Opus decision 2, B2) [m].
const CONSTANT_HOLD_SPAN_M: f64 = 1.0;

/// 遷移長 `l_trans`（TASK-4-4 A-2）。`a = target - start_offset`。決定論的に固定 3 回反復。
/// 拘束 (iii)（予見追従・`N_PREVIEW`）は TASK-4-4 P2 Architect 裁定で追加。
fn compute_l_trans(a: f64, v0: f64, reaction_time: f64, envelope: &PerformanceEnvelope) -> f64 {
    compute_l_trans_n(a, v0, reaction_time, envelope, N_PREVIEW)
}

/// [`compute_l_trans`] with the preview constraint at `n_preview`.
fn compute_l_trans_n(
    a: f64,
    v0: f64,
    reaction_time: f64,
    envelope: &PerformanceEnvelope,
    n_preview: f64,
) -> f64 {
    let a_abs = a.abs();
    let mut l = (F1_MAX * a_abs / HEADING_ADD_MAX_RAD.dtan()).max(L_TRANS_MIN_M);
    for _ in 0..3 {
        let v_pk = (v0 * v0 + 2.0 * A_LONG_BOUND_MPS2 * l).sqrt();
        let a_av = envelope.max_lat_accel(v_pk, 0.0, 1.0, 1.0);
        l = l.max((F2_MAX * a_abs * v_pk * v_pk / (FRAC_LAT * a_av)).sqrt());
        let d_preview = LOOKAHEAD_BASE_M + (LOOKAHEAD_TIME_S + reaction_time) * v_pk;
        l = l.max(n_preview * d_preview);
    }
    l
}

/// 新しい遷移を開始する（TASK-4-4 A-3）。
fn start_offset_path(
    s: f64,
    start_offset: f64,
    target: f64,
    v0: f64,
    reaction_time: f64,
    envelope: &PerformanceEnvelope,
    n_preview: f64,
) -> OffsetPath {
    OffsetPath {
        start_s: s,
        start_offset,
        target,
        l_trans: compute_l_trans_n(
            target - start_offset,
            v0,
            reaction_time,
            envelope,
            n_preview,
        ),
    }
}

/// [`compute_l_trans`] の薄いラッパー（TASK-4-7b A-5・是正 7）。`decision.rs` の横目標
/// 評価（手順 4 (iii)）が、実際に経路を開始せずに遷移長だけを見積もるために使う。
pub(crate) fn offset_transition_length(
    delta: f64,
    v0: f64,
    reaction_time: f64,
    envelope: &PerformanceEnvelope,
) -> f64 {
    compute_l_trans(delta, v0, reaction_time, envelope)
}

// その地点で縦（制動）に使える減速度は [`deliverable_brake_decel`]
// （`crate::controller`）が計算する。
//
// TASK-2-3 Part F（PDC-6・Architect 承認 2026-09-09）で導入した従来の
// `plan_brake_decel`（摩擦楕円の残りとブレーキトルク上限の小さい方・タイヤ縦限界の
// 満額）は、TASK-2-28〜31 の計測連鎖と TASK-2-31 監査のソース精読により
// **Controller が構造的に引き渡せる量より約 25% 楽観的**（`tyre_brake_pedal_cap` の
// `A_BRAKE_UTIL` キャップとトレイルブレーキ derate を知らなかった）と判明した
// 自己整合性欠陥だった（TASK-2-32・Architect 承認 2026-09-18）。
// [`deliverable_brake_decel`] はこの 2 つの天井を織り込んだうえで、
// `speed.rs::brake_decel` と同型に drag を独立に加える。

/// The planner's braking look-ahead for the speed `v` and the reference deceleration `a_ref`
/// [m]: `v^2 / (2 a_ref) + LOOKAHEAD_MARGIN_M` within `HORIZON_STEP_M..H_MAX`.
pub(crate) fn braking_horizon(v: f64, a_ref: f64) -> f64 {
    clamp(
        v * v / (2.0 * a_ref) + LOOKAHEAD_MARGIN_M,
        HORIZON_STEP_M,
        H_MAX,
    )
}

/// Largest slipstream factor of the free target (Phase 5 A+B, A1).
pub(crate) const K_TOW_MAX: f64 = 1.06;

/// The factor `k_tow = clamp(cd_mult^(-1/3), 1, K_TOW_MAX)` by which a felt wake (`cd_mult < 1`,
/// the previous tick's `AeroWake`) raises the power-limited speed, or `None` when nothing is felt
/// (`cd_mult == 1.0` exactly: solo cars and cars outside any wake) or the station is not
/// power-limited (a corner or a braking zone). The exponent is that of the power-limited
/// terminal speed, which scales as `Cd^(-1/3)`.
pub(crate) fn tow_factor(cd_mult: f64, power_limited: bool) -> Option<f64> {
    if cd_mult == 1.0 || !power_limited || cd_mult.is_nan() {
        return None;
    }
    let k = cd_mult.dpowf(-1.0 / 3.0).clamp(1.0, K_TOW_MAX);
    (k > 1.0).then_some(k)
}

/// The grip/mass belief as a speed-limit source (Phase 6A-4): the spec's [`ProfileFamily`]
/// read at `(g_plan, m_plan)`.
#[derive(Clone, Copy)]
pub(crate) struct FamilyCap<'a> {
    pub family: &'a ProfileFamily,
    pub g: f64,
    pub m: f64,
}

/// Racecraft v2 (contract 3.5 E): a car is braked for from this share of the plan's braking on, down
/// to that one, with this reserve; from this need on [m/s^2] the throttle is closed.
/// From `NEED_ALL` on all the tyres have is used. A car caught up with quickly is braked for from
/// `NEED_SOON` on, with the plan's braking.
const NEED_ON: f64 = 0.7;
const NEED_ALL: f64 = 0.9;
const NEED_SOON: f64 = 0.15;
const NEED_OFF: f64 = 0.2;
const NEED_RESERVE: f64 = 1.3;
const NEED_LIFT_MPS2: f64 = 2.0;

/// Planner の状態（平滑化のための前 tick 値）。
#[derive(Default)]
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Planner {
    native_hard: Option<(Box<LanePath>, f64, u32)>,
    issued_hard: Option<(f64, u32)>,
    native_follow: Option<(Box<LanePath>, crate::interaction::Lead, GapLaw, u8, f64)>,
    pub(crate) issued_follow: Option<(crate::interaction::Lead, GapLaw, u8)>,

    t_target: f64,
    initialised: bool,
    /// APP1 fix S5: the first update starts a grid [`LanePath`] (standing start). Default
    /// off (bitwise).
    start_lane: bool,
    grid_lane: GridLane,
    /// APP1 S6 telemetry: the merge trigger `(x, v, reason)` (1 speed, 2 distance, 3 window
    /// room / S10 lap-1 hand-over) and the ticks a wanted merge was held off by a car beside.
    lane_merge_debug: Option<(f64, f64, u8)>,
    lane_hold_ticks: u32,
    /// This tick's authorised grid release: None = occupied, Some = terminal
    /// lateral offset. Only consumed when the ordinary trigger actually fires.
    lane_release: Option<f64>,
    /// True only through the uninterrupted hand-off to ordinary side clearance.
    launch_challenge: bool,
    /// Racecraft v2: the present path was started for the racecraft and can be interrupted.
    racecraft_path: bool,
    /// Racecraft v2: this tick's share of the road, and the cars beside.
    share_request: Option<(crate::share::Widths, Vec<crate::racecraft::Neighbour>)>,
    /// Give way to a car beside: `(speed, car)`.
    room_yield: Option<(f64, u32)>,
    /// ... and a lift is not enough for it.
    yield_brakes: bool,
    /// Racecraft v2: braking for a racing car (from a high need down to a low one).
    car_braking: bool,
    /// Racecraft v2: lift before a limit, no brake for the gap law alone.
    lift: bool,
    /// APP1 S9: the start station of the grid lane (kept after the merge) [m].
    start_s0: Option<f64>,
    /// APP1 S10: distance run since the grid lane started [m] and the previous station.
    start_travel: f64,
    start_prev_s: Option<f64>,
    /// APP1 S8: the start-phase yield speed [m/s] (`v_target <= cap`; `None` is no yield).
    start_yield_cap: Option<(f64, u32)>,
    start_yield_coast: bool,
    /// 横経路の状態（TASK-4-4・TASK-4-8 B2-1）。`None` は逐語の基準線追従。
    /// `Some(LateralPath::Offset(_))` は従来の `Option<OffsetPath>` と同一に扱う。
    lateral: Option<LateralPath>,
    /// `lateral` の所有者（タグのみ。値の評価には影響しない）。
    owner: PathOwner,
    /// 次に新規開始する [`OffsetPath`] へ付ける所有者（既定は Scenario）。
    target_owner: PathOwner,
    /// BlueFlag absolute speed cap [m/s] (`v_target <= speed_cap`). `None` is no cap
    /// (the default, bitwise unchanged). Only the B2-3 state machine sets it.
    speed_cap: Option<f64>,
    speed_cap_source: TargetRestriction,
    /// `(v_free, v_gap)` of the latest [`Planner::update`] [m/s]: the free target (profile,
    /// pace, corner margin, offset-path lateral cap and the blue-flag speed cap) and the gap
    /// regulation `v_G` (`+inf` when it is not active). Engagement counts a tick as held up
    /// when `v_gap < v_free`. Read-only telemetry for the engagement machine.
    last_gap_speeds: (f64, f64),
    /// Read-only telemetry: the bounded braking-avoidance gap speed this tick, computed whether
    /// or not the switch applies it (`None` outside a braking-only avoidance with a lead).
    last_avoid_gap: Option<f64>,
    /// `(v_free, v_G_normal)` of the latest update [m/s] (overtaking v3 step 1, the fix
    /// contract 5.1): the gap law at the driver's normal time gap for the interaction lead,
    /// where a driver at that law would be Following (`+inf` otherwise). The engagement
    /// machine reads it as the held-up evidence while in Pressure.
    last_held_up_speeds: (f64, f64),
    /// The felt-slipstream factor `k_tow > 1` of the free target (Phase 5 A+B, A1). `None` (the
    /// default) leaves every expression as it was.
    k_tow: Option<f64>,
    /// The late-braking factor on the planning decel `a_min` on the attack line (Phase 5 A+B
    /// Amendment R1). `None` (the default) changes nothing.
    late_braking: Option<f64>,
    /// Overtaking v3 A1: the tyre-saving level 0..1 (0 is bitwise the previous planner).
    tyre_save: f64,
    /// Overtaking v3 A1 race run (P6): the gap law also holds in an avoidance with no lateral
    /// target (a braking-only avoidance), where the ego cannot go round the car ahead.
    gap_law_braking_avoidance: bool,
    /// Overtaking v3 A2 (`docs/overtaking-v3-step5.md`): a late-braking corner mistake scales
    /// the planned braking above the deliverable (`None`: bitwise the previous planner).
    mistake_brake_scale: Option<f64>,
    /// Overtaking v3 G2 Amendment 2: the dive plans this zone at the baked limit factor times the
    /// deliverable decel (the `mistake_brake_scale` path; the larger of the two when both are set).
    dive_brake_scale: Option<f64>,
    /// Overtaking v3 A2: an over-slowed corner caps the target at this share of the planned
    /// speed (`None`: bitwise the previous planner).
    mistake_speed_scale: Option<f64>,
    /// Late-brake contract LB1 (`docs/overtaking-inventory.md` J): a late-braking mistake, the
    /// braking point misjudged by this many metres. The plan brakes at the car's full deliverable
    /// decel (no driver margin) as if every limit ahead were this much further; the current
    /// station's limit is unchanged (T-AI-04), so the car meets the corner too fast.
    /// `None`: bitwise the previous planner.
    mistake_entry_scale: Option<f64>,
    /// LB1: the hot entry's scrub: the target at most this share of the driver's own planned
    /// speed here (its corner margin and pace; `None`: bitwise the previous planner).
    mistake_scrub: Option<f64>,
    /// Overtaking v3 F1 (`docs/overtaking-v3-step7.md`): the car is at a power-limited station and
    /// the driver is flat out there (`false`: bitwise the previous planner).
    flat_out: bool,
    /// The parts of the free target of the latest update (read-only telemetry, overtaking v2):
    /// `[v_cap_eff, corner margin, v_horizon, v_pace, offset-path cap]` [m/s].
    last_free_parts: [f64; 5],
    last_target_cause: crate::pace_decision::Cause,
    /// Overtaking v2 S4: the gap law's speed is floored at the lead's speed.
    gap_floor_at_lead: bool,
    /// Overtaking realistic R1 (ownership on).
    fast_speed: bool,
    /// The car's own designed lateral gain table (spec, precision). When set,
    /// [`Planner::interrupt_with_settling`] bounds the settling time by its closed-loop
    /// bandwidth above the blend start speed (Amendment 2 item 3). `None` (the default) is
    /// unconstrained.
    settle_bandwidth: Option<Arc<LateralGains>>,
    /// The car's static half width [m] for the body-aware engagement clamp (Phase 5
    /// Amendment 4 §1). `Driver::new` sets it; the default 0 clamps the centre only.
    ego_half_width: f64,
}

/// Corner margin of the driver model (fraction of the profile speed, `cornering_skill`).
pub(crate) fn corner_margin(model: &DriverModel) -> f64 {
    lerp(
        CORNER_MARGIN_LOW,
        CORNER_MARGIN_HIGH,
        model.cornering_skill.clamp(0.0, 1.0),
    )
}

/// Pace scale of the driver model (fraction of the profile speed, `pace` and
/// `confidence`).
pub(crate) fn pace_scale(model: &DriverModel, confidence: f64) -> f64 {
    lerp(PACE_SCALE_MIN, PACE_SCALE_MAX, model.pace.clamp(0.0, 1.0))
        * lerp(0.97, 1.00, confidence.clamp(0.0, 1.0))
}

fn permits_follow_refresh(incumbent: f64, proposed: f64, live: f64) -> bool {
    incumbent.is_finite()
        && proposed.is_finite()
        && live.is_finite()
        && incumbent >= live
        && proposed < live
        && proposed < incumbent
}
fn native_lane_join(
    x: f64,
    g: f64,
    v: f64,
    reaction: f64,
    envelope: &PerformanceEnvelope,
    target: f64,
) -> LaneMerge {
    let l = compute_l_trans_n(0.0 - g, v.max(0.0), reaction, envelope, N_PREVIEW);
    LaneMerge {
        x_m: x,
        l_m: l.max(L_TRANS_MIN_M),
        target,
    }
}

impl Planner {
    /// 構築する（平滑化状態は最初の update で初期化される）。
    pub fn new() -> Planner {
        Planner::default()
    }

    /// settling の所要時間を縛る、この車自身の設計済みゲイン表を設定する
    /// （`Driver::new` が `Controller` の表を渡す。未設定は制約なし）。
    pub(crate) fn set_settle_bandwidth(&mut self, gains: Arc<LateralGains>) {
        self.settle_bandwidth = Some(gains);
    }

    /// APP1 fix S5: start from a grid lane on the first update (see [`LanePath`]).
    pub(crate) fn set_start_lane(&mut self, on: bool) {
        self.start_lane = on;
    }

    pub(crate) fn set_grid_lane(&mut self, grid: GridLane) {
        self.grid_lane = grid;
    }

    pub(crate) fn paired_hold(&self, track: &Track, s: f64) -> bool {
        matches!(self.lateral, Some(LateralPath::Lane(l)) if l.paired_hold(track, s))
    }

    /// Stage the observed clearance and destination as a single decision.
    pub(crate) fn set_lane_release(&mut self, target: Option<f64>) {
        self.lane_release = target;
    }

    pub(crate) fn challenge_offset(&self) -> Option<f64> {
        if let Some(LateralPath::Offset(p)) = self.lateral {
            if self.launch_challenge && self.owner == PathOwner::SideClearance && p.target != 0.0 {
                return Some(p.target);
            }
        }
        None
    }

    /// APP1 S8: the start-phase yield speed (`None`: no yield).
    pub(crate) fn set_start_yield_cap(&mut self, cap: Option<(f64, u32)>) {
        self.start_yield_cap = cap;
    }

    pub(crate) fn set_start_yield_coast(&mut self, on: bool) {
        self.start_yield_coast = on;
    }

    /// APP1 S9: distance run from the grid lane's start [m] (`None` without a start lane).
    pub(crate) fn start_distance(&self, track: &Track, s: f64) -> Option<f64> {
        self.start_s0
            .map(|s0| track.signed_delta_s(s0, track.wrap_s(s)).max(0.0))
    }

    /// APP1 S10b: an unmerged grid lane wants to merge (speed, or distance with a speed floor).
    pub(crate) fn lane_merge_wanted(&self, track: &Track, s: f64, v: f64) -> bool {
        match self.lateral {
            Some(LateralPath::Lane(lp)) if lp.merge.is_none() => {
                !lp.paired_hold(track, s) && lane_trigger(v, lp.x(track, track.wrap_s(s)))
            }
            _ => false,
        }
    }

    /// Actual standard native release, not an independently re-fit approximation.
    pub(crate) fn preview_lane_join(
        &self,
        track: &Track,
        s: f64,
        v: f64,
        reaction: f64,
        envelope: &PerformanceEnvelope,
        target: f64,
    ) -> Option<LanePath> {
        let Some(LateralPath::Lane(mut p)) = self.lateral else {
            return None;
        };
        if self.owner != PathOwner::Scenario || p.merge.is_some() {
            return None;
        }
        let x = p.x(track, track.wrap_s(s));
        p.merge = Some(native_lane_join(x, p.g(x).0, v, reaction, envelope, target));
        Some(p)
    }

    /// Bound assessed before the handoff, usable only for this one exact publication.
    pub(crate) fn stage_native_hard(&mut self, lane: LanePath, speed: f64, car: u32) {
        self.native_hard = Some((Box::new(lane), speed, car));
    }

    pub(crate) fn follow_speed(&self, lead: crate::interaction::Lead, v: f64, law: &GapLaw) -> f64 {
        let g = law.speed(&lead, v).max(0.0);
        if self.gap_floor_at_lead {
            g.max(lead.speed)
        } else {
            g
        }
    }
    pub(crate) fn stage_native_follow(
        &mut self,
        path: LanePath,
        lead: crate::interaction::Lead,
        law: GapLaw,
        kind: u8,
        live: f64,
    ) {
        self.native_follow = Some((Box::new(path), lead, law, kind, live));
    }

    /// Hard traffic cause actually selected by this update, also used for the pedals.
    pub(crate) fn issued_native_hard(&self) -> Option<(f64, u32)> {
        self.issued_hard
    }

    /// APP1 S8: the lateral span `[lo, hi]` (absolute `t`) a lane merge starting now would sweep
    /// (from `t_now` to the line over the merge length), or `None` without an unmerged lane.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lane_merge_span(
        &self,
        track: &Track,
        trajectory: &Trajectory,
        s: f64,
        t_now: f64,
        v: f64,
        reaction_time: f64,
        envelope: &PerformanceEnvelope,
    ) -> Option<(f64, f64)> {
        let Some(LateralPath::Lane(lp)) = self.lateral else {
            return None;
        };
        if lp.merge.is_some() {
            return None;
        }
        let s = track.wrap_s(s);
        let g = lp.g(lp.x(track, s)).0;
        let l = compute_l_trans_n(0.0 - g, v.max(0.0), reaction_time, envelope, N_PREVIEW);
        let (mut lo, mut hi) = (t_now, t_now);
        let n = (l / 5.0).ceil() as usize;
        for k in 0..=n {
            let t = trajectory.t_at(track.wrap_s(s + (k as f64 * 5.0).min(l)));
            lo = lo.min(t);
            hi = hi.max(t);
        }
        Some((lo, hi))
    }

    /// APP1 S6 telemetry: see `lane_merge_debug` / `lane_hold_ticks`.
    pub(crate) fn lane_debug(&self) -> (Option<(f64, f64, u8)>, u32) {
        (self.lane_merge_debug, self.lane_hold_ticks)
    }

    /// 車の静的半幅 [m] を設定する（engagement 所有目標の車体考慮クランプ用。
    /// `Driver::new` が車両諸元から渡す）。
    pub(crate) fn set_ego_half_width(&mut self, half_width: f64) {
        self.ego_half_width = half_width;
    }

    /// 以後に新規開始する [`OffsetPath`] へ付ける所有者を設定する。タグのみで、
    /// 経路の値・Planner の分岐には影響しない。
    pub fn set_target_owner(&mut self, owner: PathOwner) {
        self.target_owner = owner;
    }

    /// Sets the felt-slipstream factor of the free target for the next update (Phase 5 A+B, A1):
    /// `None` (nothing felt, or not a power-limited station) changes nothing.
    pub(crate) fn set_tow_factor(&mut self, k: Option<f64>) {
        self.k_tow = k;
    }

    /// Sets the late-braking factor for the next update (attack line, Attack and Alongside
    /// only; Amendment R1): `a_min` is scaled, never `v_cap`.
    /// Overtaking v2 S4: floor the gap law's speed at the lead's speed.
    /// Overtaking realistic R1: the fast speed feedback (ownership on).
    pub(crate) fn set_fast_speed(&mut self, on: bool) {
        self.fast_speed = on;
    }

    pub(crate) fn set_gap_floor_at_lead(&mut self, on: bool) {
        self.gap_floor_at_lead = on;
    }

    /// Late-brake contract LB1: see `mistake_scrub`.
    pub(crate) fn set_mistake_scrub(&mut self, scale: Option<f64>) {
        self.mistake_scrub = scale;
    }

    /// Late-brake contract LB1: see `mistake_entry_scale`.
    pub(crate) fn set_mistake_entry_scale(&mut self, scale: Option<f64>) {
        self.mistake_entry_scale = scale;
    }

    /// Overtaking v3 A2: see `mistake_speed_scale`.
    pub(crate) fn set_mistake_speed_scale(&mut self, scale: Option<f64>) {
        self.mistake_speed_scale = scale;
    }

    /// Overtaking v3 A2: whether either mistake scale is set.
    pub(crate) fn mistake_scales_set(&self) -> bool {
        self.mistake_speed_scale.is_some()
            || self.mistake_brake_scale.is_some()
            || self.mistake_entry_scale.is_some()
            || self.mistake_scrub.is_some()
    }

    /// Overtaking v3 G2 Amendment 2: see `dive_brake_scale`.
    pub(crate) fn set_dive_brake_scale(&mut self, scale: Option<f64>) {
        self.dive_brake_scale = scale;
    }

    /// Overtaking v3 A2: see `mistake_brake_scale`.
    pub(crate) fn set_mistake_brake_scale(&mut self, scale: Option<f64>) {
        self.mistake_brake_scale = scale;
    }

    /// Overtaking v3 A1 race run (P6): see `gap_law_braking_avoidance`.
    pub(crate) fn set_gap_law_braking_avoidance(&mut self, enabled: bool) {
        self.gap_law_braking_avoidance = enabled;
    }

    /// Overtaking v3 A1: the tyre-saving level for the next update (0..1).
    pub(crate) fn set_tyre_save(&mut self, level: f64) {
        self.tyre_save = level.clamp(0.0, 1.0);
    }

    /// Overtaking v3 F1: see `flat_out`.
    pub(crate) fn set_flat_out(&mut self, on: bool) {
        self.flat_out = on;
    }

    /// Overtaking v3 G2: the planning skill factor of the braking plan (the factor `skill` of
    /// the look-ahead, before a mistake's scale).
    pub(crate) fn plan_skill(&self, model: &DriverModel) -> f64 {
        lerp(0.80, 1.00, model.braking_skill.clamp(0.0, 1.0)) * (1.0 - BRAKE_SAVE * self.tyre_save)
    }

    pub(crate) fn set_late_braking(&mut self, f: Option<f64>) {
        self.late_braking = f;
    }

    /// Sets the BlueFlag absolute speed cap [m/s] (B2 Amendment 4). `None` (default) is
    /// no cap; `Some(v)` limits `v_target` to `v` (a `min` with the existing limits;
    /// the final clamp to the speed profile still applies). The ramp of the cap belongs
    /// to the caller (the state machine).
    pub(crate) fn set_speed_cap_with_source(
        &mut self,
        cap: Option<f64>,
        source: TargetRestriction,
    ) {
        self.speed_cap = cap;
        self.speed_cap_source = source;
    }

    /// `(v_free, v_gap)` of the latest `update` [m/s]: the free target and the gap
    /// regulation `v_G` of the lead (`+inf` when it is not active). A tick is held up when
    /// `v_gap < v_free`. `(0, +inf)` before the first update.
    pub fn gap_speeds(&self) -> (f64, f64) {
        self.last_gap_speeds
    }

    /// Read-only telemetry: see `last_avoid_gap`.
    pub fn avoid_gap_speed(&self) -> Option<f64> {
        self.last_avoid_gap
    }

    /// `(v_free, v_G_normal)` of the latest `update` [m/s]: the free target and the gap law at
    /// the driver's normal time gap (overtaking v3 step 1, 5.1; `+inf` beyond its Following
    /// reach). The held-up evidence of Pressure.
    pub fn held_up_speeds(&self) -> (f64, f64) {
        self.last_held_up_speeds
    }

    /// `[v_cap_eff, corner margin, v_horizon, v_pace, offset-path cap]` of the latest update
    /// [m/s] (read-only telemetry).
    pub fn free_parts(&self) -> [f64; 5] {
        self.last_free_parts
    }

    /// Read-only provenance for the actual final target (not the engagement feedback signal).
    pub fn target_restriction(&self) -> TargetRestriction {
        self.last_target_cause.restriction
    }

    /// Observed peer actually responsible for the final target, where the
    /// submitting interaction supplies one. A nearby car is not necessarily it.
    pub fn target_restriction_peer(&self) -> Option<u32> {
        self.last_target_cause.peer
    }

    pub(crate) fn set_lift(&mut self, on: bool) {
        self.lift = on;
    }

    /// Racecraft v2: the share of the road asked for in this tick and the cars beside it.
    pub(crate) fn set_share_request(
        &mut self,
        request: Option<(crate::share::Widths, Vec<crate::racecraft::Neighbour>)>,
        give_way: Option<(f64, u32)>,
        urgent: bool,
    ) {
        self.share_request = request;
        self.room_yield = give_way;
        self.yield_brakes = urgent;
    }

    /// Racecraft v2: the path in progress may be interrupted in any tick.
    pub(crate) fn interruptible(&self) -> bool {
        self.racecraft_path
    }

    /// 現在の横経路とその所有者（なければ `None`）。
    pub fn lateral_path(&self) -> Option<(PathOwner, LateralPath)> {
        self.lateral.map(|p| (self.owner, p))
    }

    /// Only a primary-speed challenge may extend a still owned grid lane.
    /// The distance-based fallback exists so slow launches can merge, not
    /// to authorize a new passing attempt.
    pub(crate) fn may_extend_column(&self, track: &Track, s: f64, v: f64) -> bool {
        v >= V_LANE_REL_MPS
            && self.owner == PathOwner::Scenario
            && self.lane_merge_wanted(track, s, v)
    }

    pub(crate) fn extend_grid_lane(&mut self, old: LanePath, next: LanePath) -> bool {
        if self.lateral_path() != Some((PathOwner::Scenario, LateralPath::Lane(old))) {
            return false;
        }
        self.lateral = Some(LateralPath::Lane(next));
        true
    }

    /// Final arbiter supplies the same source route seen during validation.
    pub(crate) fn accept_scenario_handoff(&mut self, old: LateralPath, new: LateralPath) -> bool {
        if self.lateral_path() != Some((PathOwner::Scenario, old)) {
            return false;
        }
        self.lateral = Some(new);
        self.owner = PathOwner::Engagement;
        true
    }

    /// A genuine box hold breaks path continuity: steering is now owned by
    /// the pit tracker, not the overtaking manoeuvre from the racing line.
    /// Retain safety paths and allow all new requests through normal arbitration.
    pub(crate) fn cancel_parked_engagement(&mut self) {
        if self.owner == PathOwner::Engagement {
            self.lateral = None;
        }
    }

    /// 横経路への割り込み（TASK-4-8 B2-1）。`s` は現在の（認知）弧長、`speed` は
    /// 幾何ゲート G の速度。現在の経路が未完で横速度が非ゼロなら、登録された 16 組
    /// `(H, D)` を登録順に試し、R5B 厳密証明と標本化ゲート G を通った最初の組を
    /// R5B settling として採用する（所有者は `owner`）。通る組が無ければ既存経路を
    /// そのまま続け [`SettlingOutcome::SettlingUnavailable`] を返す。
    pub(crate) fn interrupt_with_settling(
        &mut self,
        ctx: &GeometryCtx<'_>,
        s: f64,
        speed: f64,
        owner: PathOwner,
    ) -> SettlingOutcome {
        let Some(active) = self.lateral else {
            return SettlingOutcome::NotNeeded;
        };
        let outcome = plan_settling(ctx, &active, s, speed, self.settle_bandwidth.as_deref());
        match outcome {
            SettlingOutcome::Settling(choice) => {
                self.lateral = Some(LateralPath::Settling(choice.path));
                self.owner = owner;
            }
            SettlingOutcome::Constant { offset } => {
                // The path has just started (d = e = 0): hold the current offset.
                self.lateral = Some(LateralPath::Offset(OffsetPath {
                    start_s: ctx.track.wrap_s(s),
                    start_offset: offset,
                    target: offset,
                    l_trans: CONSTANT_HOLD_SPAN_M,
                }));
                self.owner = owner;
            }
            SettlingOutcome::NotNeeded | SettlingOutcome::SettlingUnavailable => {}
        }
        outcome
    }

    /// Racecraft v2 (contract 3.2): a path started for the racecraft can be interrupted in the same
    /// tick, from its present offset, slope and bend: by a new choice, by the side clearance that
    /// needs other room, or by a higher owner. Nothing runs without such a path or request.
    #[allow(clippy::too_many_arguments)]
    fn racecraft_interrupt(
        &mut self,
        s: f64,
        v: f64,
        trajectory: &Trajectory,
        profile: &SpeedProfile,
        track: &Track,
        corridor: &Corridor,
        envelope: &PerformanceEnvelope,
        reaction_time: f64,
        target: f64,
    ) {
        if !self.initialised {
            return;
        }
        let ground = crate::racecraft::Ground {
            track,
            trajectory,
            corridor,
            profile,
            envelope,
            s,
            v,
            reaction_time,
        };
        if let Some((to, beside)) = self.share_request.take() {
            if let Some(LateralPath::Share(p)) = &mut self.lateral {
                p.follow(track, trajectory, corridor, s);
                self.owner = self.target_owner;
                let have = p.widths();
                if (have.0 - to.0).abs() < crate::share::SAME_M
                    && (have.1 - to.1).abs() < crate::share::SAME_M
                {
                    if to == (0.0, 0.0) && p.is_complete(track, s) {
                        self.lateral = None;
                        self.racecraft_path = false;
                    }
                    return;
                }
            } else if to == (0.0, 0.0) && self.lateral.is_none() {
                return;
            }
            if let Some(p) =
                crate::racecraft::plan_share(&ground, self.lateral.as_ref(), to, &beside, true)
            {
                self.lateral = Some(LateralPath::Share(p));
                self.owner = self.target_owner;
                self.racecraft_path = true;
                self.launch_challenge = false;
            }
            return;
        }
        // Another owner has the lateral: go on from the share to its constant offset, and start
        // that again when it changes on the way.
        if !self.racecraft_path || matches!(self.lateral, Some(LateralPath::Lane(_))) {
            return;
        }
        let on_share = matches!(self.lateral, Some(LateralPath::Share(_)));
        // Finished: the ordinary rules hold the offset, or start the next owner's path from it.
        if !on_share && self.lateral.is_none_or(|p| p.is_complete(track, s)) {
            self.racecraft_path = false;
            return;
        }
        let going_to = self.lateral.map_or(0.0, |p| p.target());
        if !on_share && (target - going_to).abs() < crate::racecraft::RETARGET_M {
            return;
        }
        let q = self.lateral.map_or((0.0, 0.0, 0.0), |p| {
            (p.dt(track, s), p.dt1(track, s), p.dt2(track, s))
        });
        if let Some(p) = crate::racecraft::plan_steer(
            track,
            trajectory,
            profile,
            envelope,
            s,
            q,
            target,
            v,
            reaction_time,
        ) {
            self.lateral = Some(LateralPath::Settling(p));
            self.owner = self.target_owner;
            self.launch_challenge = false;
        }
    }

    /// 1 tick 分の [`Plan`] を作る。順序（横位置 → 目標速度 → 先読み距離）を変えないこと。
    ///
    /// `interaction` は他車との関係（in-path の先行車と安全上限 `v_S`。ADR-0011 §2）、
    /// `law` は車間調整則。`v_target` は自由目標と `v_S` と（`Following` / `Avoiding` の
    /// ときの）`v_G` の最小で、`t_target` はここでは一切調整しない。
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        intent: &DriverIntent,
        perceived: &PerceivedSelf,
        trajectory: &Trajectory,
        corridor: &Corridor,
        speed_profile: &SpeedProfile,
        track: &Track,
        envelope: &PerformanceEnvelope,
        model: &DriverModel,
        confidence: f64,
        interaction: &Interaction,
        law: &GapLaw,
        target_offset: f64,
    ) -> Plan {
        self.update_with_family(
            intent,
            perceived,
            trajectory,
            corridor,
            speed_profile,
            None,
            track,
            envelope,
            model,
            confidence,
            interaction,
            law,
            target_offset,
        )
    }

    /// [`Planner::update`] with the grip/mass belief (Phase 6A-4): with `Some(cap)` every
    /// station speed limit `speed_profile.v_at(x)` is read from the family at the belief
    /// `(g_plan, m_plan)` instead (`envelope` is then the belief-scaled one). `None` is
    /// [`Planner::update`] itself, bitwise.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_with_family(
        &mut self,
        intent: &DriverIntent,
        perceived: &PerceivedSelf,
        trajectory: &Trajectory,
        corridor: &Corridor,
        speed_profile: &SpeedProfile,
        family: Option<FamilyCap<'_>>,
        track: &Track,
        envelope: &PerformanceEnvelope,
        model: &DriverModel,
        confidence: f64,
        interaction: &Interaction,
        law: &GapLaw,
        target_offset: f64,
    ) -> Plan {
        // The station speed limit: the reference profile, or the family at the belief.
        let profile_v_at = |x: f64| match family {
            Some(f) => f.family.v_at(x, f.g, f.m),
            None => speed_profile.v_at(x),
        };
        let s = track.wrap_s(perceived.s);
        let t_ref = trajectory.t_at(s);
        self.racecraft_interrupt(
            s,
            perceived.speed.max(0.0),
            trajectory,
            speed_profile,
            track,
            corridor,
            envelope,
            model.reaction_time,
            target_offset,
        );

        // --- 0. オフセット状態遷移（TASK-4-4 A-3。横位置ブロックの前）---
        // `Offset` 経路の分岐は従来と逐語で同じ。R5B settling は完了するまで目標変化を
        // 無視し（遷移中と同じ）、完了したら等価な定数オフセットの完了済み経路として
        // 既存の完了済み経路規則に従う。
        if !self.initialised {
            let e0 = perceived.t - t_ref;
            self.lateral = if self.start_lane {
                {
                    self.start_s0 = Some(s);
                    Some(LateralPath::Lane(LanePath::new(
                        track,
                        trajectory,
                        corridor,
                        s,
                        perceived.t,
                        self.ego_half_width,
                        self.grid_lane,
                    )))
                }
            } else if e0.abs() > E_CAPTURE_MIN_M {
                Some(LateralPath::Offset(start_offset_path(
                    s,
                    e0,
                    target_offset,
                    perceived.speed.max(0.0),
                    model.reaction_time,
                    envelope,
                    N_PREVIEW,
                )))
            } else if target_offset != 0.0 {
                Some(LateralPath::Offset(start_offset_path(
                    s,
                    0.0,
                    target_offset,
                    perceived.speed.max(0.0),
                    model.reaction_time,
                    envelope,
                    N_PREVIEW,
                )))
            } else {
                None
            };
            self.owner = if self.start_lane {
                PathOwner::Scenario
            } else {
                self.target_owner
            };
        } else {
            // APP1 S5/S10: a grid lane (one of a pair following the line) ignores the requested
            // offset. Once triggered and clear, ease towards the line or a
            // traffic-selected shoulder. Never force a blocked release. A lane still
            // unmerged at the end of lap 1 hands over to the race logic as a side-clearance hold.
            if self.start_s0.is_some() {
                if let Some(prev) = self.start_prev_s {
                    self.start_travel += track.signed_delta_s(prev, s).max(0.0);
                }
                self.start_prev_s = Some(s);
            }
            if let Some(LateralPath::Lane(mut lp)) = self.lateral {
                if !lp.lapped && self.start_travel > 0.75 * track.length() {
                    lp.lapped = true;
                    self.lateral = Some(LateralPath::Lane(lp));
                }
                let x = lp.x(track, s);
                let lap1_end = self.start_s0.map_or(f64::INFINITY, |s0| {
                    let from_line = sim_track::distance_from_start_finish(
                        s0,
                        track.start_finish_s(),
                        track.length(),
                    );
                    let d1 = track.length() - from_line;
                    if d1 < 0.5 * track.length() {
                        d1 + track.length()
                    } else {
                        d1
                    }
                });
                if lp.is_complete(track, s) {
                    // A nonzero endpoint must not teleport to the solo line.
                    // Pass the completed C² endpoint to the ordinary offset
                    // rules below: return now, or give an adjacent car room.
                    self.lateral = lp.completed_offset().map(LateralPath::Offset);
                    self.owner = PathOwner::Scenario;
                } else if lp.merge.is_none() {
                    let v0 = perceived.speed.max(0.0);
                    let g = lp.g(x).0;
                    let wanted = !lp.paired_hold(track, s) && lane_trigger(v0, x);
                    if self.start_travel >= lap1_end {
                        self.lateral = Some(LateralPath::Offset(OffsetPath {
                            start_s: s,
                            start_offset: g,
                            target: g,
                            l_trans: CONSTANT_HOLD_SPAN_M,
                        }));
                        self.owner = PathOwner::SideClearance;
                        self.lane_merge_debug = Some((x, v0, 3));
                    } else if let Some(target) = self.lane_release.filter(|_| wanted) {
                        // Screen and execute against the full original
                        // release duration, even for a nearer shoulder.
                        self.launch_challenge = target != 0.0;
                        lp.merge = Some(native_lane_join(
                            x,
                            g,
                            v0,
                            model.reaction_time,
                            envelope,
                            target,
                        ));
                        self.lateral = Some(LateralPath::Lane(lp));
                        let reason = if v0 >= V_LANE_REL_MPS { 1 } else { 2 };
                        self.lane_merge_debug = Some((x, v0, reason));
                    } else if wanted {
                        self.lane_hold_ticks += 1;
                    }
                }
            }
            if let Some(LateralPath::Settling(sp)) = self.lateral {
                if sp.is_complete(track, s) {
                    self.lateral = Some(LateralPath::Offset(sp.hold_path()));
                }
            }
            match self.lateral {
                Some(LateralPath::Offset(p)) if p.is_complete(track, s) => {
                    if p.target == 0.0 && target_offset == 0.0 {
                        self.lateral = None;
                    } else if target_offset != p.target
                        && !(self.racecraft_path
                            && (target_offset - p.target).abs() < crate::racecraft::RETARGET_M)
                    {
                        self.lateral = Some(LateralPath::Offset(start_offset_path(
                            s,
                            p.target,
                            target_offset,
                            perceived.speed.max(0.0),
                            model.reaction_time,
                            envelope,
                            N_PREVIEW,
                        )));
                        self.owner = self.target_owner;
                    }
                    // それ以外: 保持する（オフセット p.target を保持）。
                }
                Some(LateralPath::Offset(p))
                    if (self.owner == PathOwner::SideClearance
                        && ((target_offset - p.target).abs() > SIDE_RETARGET_EPS_M
                            || self.target_owner != PathOwner::SideClearance))
                        || (self.owner == PathOwner::Scenario
                            && p.target == 0.0
                            && self.target_owner == PathOwner::SideClearance
                            && target_offset.abs() > SIDE_RETARGET_EPS_M
                            && (target_offset - p.dt(track, s)) * target_offset.signum()
                                > SIDE_RETARGET_EPS_M) =>
                {
                    // A side-clearance transition follows its clamp. A new clamp can also
                    // interrupt a return to the racing line when more lateral room is needed.
                    // Restart from the realised offset to keep the planned position continuous.
                    self.lateral = Some(LateralPath::Offset(start_offset_path(
                        s,
                        p.dt(track, s),
                        target_offset,
                        perceived.speed.max(0.0),
                        model.reaction_time,
                        envelope,
                        N_PREVIEW,
                    )));
                    self.owner = self.target_owner;
                }
                Some(_) => {
                    // 遷移中: target_offset の変化を無視する（C2 性の保持）。
                }
                None => {
                    if target_offset != 0.0 {
                        self.lateral = Some(LateralPath::Offset(start_offset_path(
                            s,
                            0.0,
                            target_offset,
                            perceived.speed.max(0.0),
                            model.reaction_time,
                            envelope,
                            N_PREVIEW,
                        )));
                        self.owner = self.target_owner;
                    }
                }
            }
        }

        // --- 1. 横位置 ---
        if !matches!(
            self.lateral,
            Some(LateralPath::Lane(_) | LateralPath::Offset(_))
        ) || !matches!(self.owner, PathOwner::Scenario | PathOwner::SideClearance)
        {
            self.launch_challenge = false;
        }
        // Driver observed the already committed path before this planner selected the
        // lane. Only a stricter, directly observed hard source may enter the first
        // issued frame. No prior soft/hard/coast, rule or visibility cap is erased.
        self.issued_hard = self.native_hard.take().and_then(|(lane, bound, id)| {
            (self.owner == PathOwner::Scenario
                && matches!(self.lateral.as_ref(),Some(LateralPath::Lane(p)) if p==lane.as_ref())
                && bound < interaction.v_safe)
                .then_some((bound, id))
        });
        self.issued_follow = None;
        let pending_follow=self.native_follow.take().filter(|(lane,_,_,_,_)|self.owner==PathOwner::Scenario
            && matches!(self.lateral.as_ref(),Some(LateralPath::Lane(actual)) if actual==lane.as_ref()));
        let mut selected = *interaction;
        if let Some((bound, id)) = self.issued_hard {
            selected.v_safe = bound;
            selected.v_safe_car = Some(id);
            selected.need = None;
            selected.fear.0 = -3.0;
        }
        let interaction = &selected;
        let t_path = match &self.lateral {
            None => t_ref,
            Some(p) => t_ref + p.dt(track, s),
        };
        // 最終クランプ（唯一の出口）。縁石可の limits。
        // Engagement-owned paths (attack, alongside, return) clamp to the limits minus the
        // engagement margin (Phase 5 Amendment 2); every other owner clamps to the limits.
        let engaged = (self.lateral.is_some()
            && (matches!(self.owner, PathOwner::Engagement | PathOwner::Racecraft)
                || matches!(self.lateral, Some(LateralPath::Share(_)))))
        .then_some(self.ego_half_width);
        let clamped = clamp_target(corridor, engaged, s, t_path);
        if !self.initialised {
            self.t_target = clamped;
            self.initialised = true;
        }
        // 平滑化して C1 性を保つ。平滑化の過渡がクランプ域を出ないよう、同じクランプで
        // もう一度囲う（クランプ関数は域内では冪等なので「唯一の出口」を壊さない）。
        let smoothed = approach_exponential(self.t_target, clamped, TAU_T_TARGET, SIM_DT);
        let t_target = clamp_target(corridor, engaged, s, smoothed);
        self.t_target = t_target;

        // --- 2. 目標速度 ---
        let v = perceived.speed.max(0.0);
        let v_cap = profile_v_at(s); // 物理限界。T-AI-04 の上限。
                                     // A+B A1: in a felt wake at a power-limited station the physical limit is `k_tow` higher
                                     // (the profile assumes neutral drag); the T-AI-04 clamp becomes `k_tow v_cap`. Without a
                                     // felt wake this is `v_cap` itself, bitwise.
        let v_cap_eff = self.k_tow.map_or(v_cap, |k| v_cap * k);
        // TASK-2-5: `v_cap` は車軸荷重移動込みで物理的に正しい。残すのはドライバー
        // モデル由来のマージンだけ（低スキルほど大きい・曲率で重み付けはしない）。
        let corner_margin = corner_margin(model);

        // 先読み区間で後退パスを局所再現。ブレーキングポイントは「探さず」に導く。
        // PDC-6: 計画減速度は地点ごとの摩擦楕円の残り（[`plan_brake_decel`]）。
        // 走査中は「走査済み区間の最小値」を使う — 区間平均減速度の保守的な下界であり、
        // `reachable` が進入速度の妥当な上界であり続ける。
        // Overtaking v3 A1: a tyre-saving driver plans its braking a little below the
        // deliverable decel: it brakes earlier and less hard (as a lift-and-coast does). At
        // `tyre_save` 0 the factor is 1.0, bitwise.
        let mut skill = lerp(0.80, 1.00, model.braking_skill.clamp(0.0, 1.0))
            * (1.0 - BRAKE_SAVE * self.tyre_save);
        // Overtaking v3 A2: a late-braking mistake plans this zone at a multiple of the
        // deliverable, beyond the driver's own skill (the car arrives too fast).
        if let Some(f) = self.mistake_brake_scale {
            skill = f;
        }
        if let Some(f) = self.dive_brake_scale {
            skill = self.mistake_brake_scale.map_or(f, |m| m.max(f));
        }
        // 先読み区間長は直線制動（κ = 0）能力で決める（有限に保つため）。
        let a_ref = (deliverable_brake_decel(envelope, v, 0.0, model.braking_skill, 1.0) * skill)
            .max(A_BRAKE_FLOOR);
        let horizon = clamp(
            v * v / (2.0 * a_ref) + LOOKAHEAD_MARGIN_M,
            HORIZON_STEP_M,
            H_MAX,
        );

        let mut v_horizon = v_cap_eff;
        let mut a_min = a_ref;
        let a_deliv = self.late_braking.map(|_| {
            let kappa_now = match &self.lateral {
                Some(p) => p.kappa_path(track, trajectory, s),
                None => trajectory.curvature_at(s),
            };
            deliverable_brake_decel(envelope, v, kappa_now, 1.0, 1.0)
        });
        let mut d = HORIZON_STEP_M;
        while d <= horizon {
            let s_i = track.wrap_s(s + d);
            let ds_i = track.signed_delta_s(s, s_i).abs().max(d);
            // TASK-4-4 A-4（是正 7）: `Some` のときだけオフセット経路の曲率・速度上限を
            // 使う。`None` は既存の式を逐語で使う（ビット不変）。
            let (v_i, kappa_i) = match &self.lateral {
                Some(p) => {
                    let v_prof_i = profile_v_at(s_i);
                    let kappa_path_i = p.kappa_path(track, trajectory, s_i);
                    let kappa_ref_i = trajectory.curvature_at(s_i);
                    let v_i = if kappa_path_i.abs() > kappa_ref_i.abs() {
                        v_prof_i.min(
                            (A_LAT_PATH_UTIL * envelope.max_lat_accel(v_prof_i, 0.0, 1.0, 1.0)
                                / kappa_path_i.abs())
                            .sqrt(),
                        )
                    } else {
                        v_prof_i
                    };
                    (v_i, kappa_path_i)
                }
                None => (profile_v_at(s_i), trajectory.curvature_at(s_i)),
            };
            // Late-brake LB1: the misjudged braking uses the car's full deliverable decel (no
            // driver margin) toward a too-high speed ahead, so the car truly cannot slow in time.
            let a_i = match self.mistake_entry_scale {
                Some(_) => {
                    deliverable_brake_decel(envelope, v_i, kappa_i, 1.0, 1.0).max(A_BRAKE_FLOOR)
                }
                None => (deliverable_brake_decel(envelope, v_i, kappa_i, model.braking_skill, 1.0)
                    * skill)
                    .max(A_BRAKE_FLOOR),
            };
            if a_i < a_min {
                a_min = a_i;
            }
            // Late braking (Amendment R1, capped by G1): the scaled planning decel never exceeds what
            // the car can deliver at its current speed and curvature.
            let a_plan = match (self.late_braking, a_deliv) {
                (Some(f), Some(cap)) => (a_min * f).min(cap),
                _ => a_min,
            };
            // Late-brake LB1: the driver misjudges the braking point by `late_m` metres (it
            // thinks it has that much more road). `None`: bitwise the previous scan.
            let ds_plan = self
                .mistake_entry_scale
                .map_or(ds_i, |late_m| ds_i + late_m);
            let reachable = (v_i * v_i + 2.0 * a_plan * ds_plan).sqrt();
            if reachable < v_horizon {
                v_horizon = reachable;
            }
            d += HORIZON_STEP_M;
        }

        // Overtaking v3 F1: nobody lifts on a straight; the driver's margins act where a corner or
        // a braking zone limits the speed.
        let (pace_scale, corner_margin) = if self.flat_out {
            (1.0, 1.0)
        } else {
            (pace_scale(model, confidence), corner_margin)
        };
        let v_pace = v_cap_eff * pace_scale;

        use TargetRestriction as R;
        let mut pace = crate::pace_decision::PaceDecision::new(v_cap_eff);
        pace.shared(R::CornerMargin, v_cap_eff * corner_margin);
        pace.shared(R::BrakingHorizon, v_horizon);
        pace.shared(R::Pace, v_pace);
        let mut v_path_cap = f64::INFINITY;

        // TASK-4-4 A-4（是正 5）: オフセット経路の曲率が基準線より大きいときだけ、
        // その地点で許される横加速度から `v_target` を絞る。`v_cap` 自体は変えない
        // （T-AI-04 は最終 `clamp` が保つ）。
        if let Some(p) = &self.lateral {
            let kappa_path = p.kappa_path(track, trajectory, s);
            let kappa_ref = trajectory.curvature_at(s);
            if kappa_path.abs() > kappa_ref.abs() {
                let v_path_lat = (A_LAT_PATH_UTIL * envelope.max_lat_accel(v, 0.0, 1.0, 1.0)
                    / kappa_path.abs())
                .sqrt();
                pace.shared(R::PathCurvature, v_path_lat);
                v_path_cap = v_path_lat;
            }
        }
        self.last_free_parts = [
            v_cap_eff,
            v_cap_eff * corner_margin,
            v_horizon,
            v_pace,
            v_path_cap,
        ];

        // --- 他車との相互作用（ADR-0011 §3）---
        //
        // 一つの縦則: `v_target = min(自由目標, v_int, v_G (先行車), 譲り速度 cap)`。
        // `v_int` は in-path の全車の安全上限 `v_S` の最小（hard）。`v_G` は先行車だけの
        // 車間調整（soft）で、`Following`（と回避中）のときだけ効く。in-path の車がいなければ
        // どちらも `+inf` で、`v_target` は単独走行の値とビット一致する。
        // `v_G` は `Following` のときだけ（監査 N5。回避中は安全上限だけが速度を制限する）。
        // 不完全な TrafficView が保持時間を超えたときは `stale_cap`（知覚速度）で頭打ち（監査 N3）。
        // Same braking-only restriction for telemetry and control, including when disabled.
        self.last_avoid_gap = interaction
            .lead
            .filter(|lead| {
                intent.mode == DriverMode::Avoiding
                    && intent.avoidance.is_some_and(|a| a.lateral_target.is_none())
                    && gap_closes_into_corner(lead, v, s, track, speed_profile)
            })
            .map(|lead| {
                law.speed(&lead, v)
                    .max(lead.speed - AVOID_GAP_OPEN_MPS)
                    .max(0.0)
            });
        let applied_avoid_gap = self
            .last_avoid_gap
            .filter(|_| self.gap_law_braking_avoidance);
        let v_gap = match interaction.lead {
            // With the floor set the regular following law never asks below lead speed.
            Some(lead) if intent.mode == DriverMode::Following => self.follow_speed(lead, v, law),
            _ => f64::INFINITY,
        };
        let v_gap = applied_avoid_gap.unwrap_or(v_gap);
        // Compare against the *whole* incumbent command on the published lane. An added
        // following lift must not suppress braking for e.g. flag, corner mistake or entry scrub.
        let finish_pace = |mut pace: crate::pace_decision::PaceDecision,
                           interaction: &Interaction,
                           v_gap: f64,
                           room_yield: Option<(f64, u32)>| {
            pace.commanded(R::TrafficSafety, interaction.v_safe, interaction.v_safe_car);
            let restriction = if applied_avoid_gap.is_some() {
                R::BrakingAvoidanceGap
            } else {
                R::FollowingGap
            };
            pace.commanded(restriction, v_gap, interaction.lead.map(|lead| lead.id));
            pace.commanded(
                R::StaleTraffic,
                interaction.stale_cap.unwrap_or(f64::INFINITY),
                None,
            );
            // APP1 S8: the start-phase yield (`None` with the switch off: bitwise).
            if let Some((cap, car)) = self.start_yield_cap {
                pace.commanded(R::StartYield, cap, Some(car));
            }

            // Racecraft v2: the car behind gives way where two cars come too close.
            if let Some((cap, car)) = room_yield {
                pace.commanded(R::TrafficSafety, cap, Some(car));
            }

            // BlueFlag speed cap (B2 Amendment 4): an absolute speed. `None` does nothing
            // (no-signal stays bitwise).
            if let Some(cap) = self.speed_cap {
                pace.shared(self.speed_cap_source, cap);
            }

            // Preserve the original clamp order. Attribute the finished target using the actual
            // operands rather than the engagement-only approximation (which excludes several caps).
            let mistake_cap = self.mistake_speed_scale.map(|f| v_cap_eff * f);
            if let Some(cap) = mistake_cap {
                pace.commanded(R::CornerMistake, cap, None);
            }
            let scrub_cap = self
                .mistake_scrub
                .map(|f| v_cap_eff.min(v_cap_eff * corner_margin).min(v_pace) * f);
            if let Some(cap) = scrub_cap {
                pace.commanded(R::EntryScrub, cap, None);
            }
            pace.finish()
        };
        let pedals = self.lift.then(|| {
            // Contract 3.5 C1: everything but the gap law; E: a racing car is braked for by the
            // braking it needs, and room is given by a lift.
            let mut hard = *interaction;
            if hard.need.is_some() {
                hard.v_safe = f64::INFINITY;
            }
            let give_way = self.room_yield.filter(|_| self.yield_brakes);
            let brake = finish_pace(pace.clone(), &hard, f64::INFINITY, give_way).0;
            // A small need is a lift already.
            let lift = interaction.need.is_some_and(|n| n >= NEED_LIFT_MPS2);
            (brake, if lift { 0.0 } else { interaction.v_ahead })
        });
        let prior = finish_pace(pace.clone(), interaction, v_gap, self.room_yield);
        let mut follow = *interaction;
        let mut chosen_gap = v_gap;
        let mut result = prior;
        if let Some((_, lead, new_law, kind, live)) = pending_follow {
            let g = self.follow_speed(lead, v, &new_law);
            if permits_follow_refresh(prior.0, g, live) {
                follow.lead = Some(lead);
                let proposed = finish_pace(pace, &follow, g, self.room_yield);
                if proposed.2.restriction == R::FollowingGap && proposed.2.peer == Some(lead.id) {
                    self.issued_follow = Some((lead, new_law, kind));
                    chosen_gap = g;
                    result = proposed;
                } else {
                    follow = *interaction;
                }
            }
        }
        let interaction = &follow;
        let v_gap = chosen_gap;
        let (v_target, v_free, cause) = result;
        let a_b = interaction.a_brake;
        let need = interaction.need.filter(|_| self.lift);
        self.car_braking = need.is_some_and(|n| {
            let from = if self.car_braking { NEED_OFF } else { NEED_ON };
            (n >= from * a_b && (self.car_braking || v > interaction.v_safe))
                || (interaction.need_soon && n >= NEED_SOON * a_b)
        });
        let safe_brake_decel = match need {
            Some(n) => self.car_braking.then(|| {
                if n >= NEED_ALL * a_b {
                    envelope.max_brake_decel
                } else if interaction.need_soon {
                    a_b
                } else {
                    (NEED_RESERVE * n).min(a_b)
                }
            }),
            None => (v > interaction.v_safe).then_some(a_b),
        };
        self.last_target_cause = cause;
        self.last_gap_speeds = (v_free, v_gap);
        // Overtaking realistic R3: the gap law is the binding limit (not the free target, not a
        // safety bound); the Controller coasts instead of braking for it.
        // Only where the free target itself does not brake (`v_free >= v`): in a braking zone the
        // gap law brakes as before.
        // A proven parallel neighbour may call for a lift during the lane
        // handoff, not an emergency brake. Never soften another binding cap.
        let launch_yield_coast = self.start_yield_coast
            && self.start_yield_cap.is_some_and(|(cap, _)| {
                cap < v_gap
                    && cap < interaction.v_safe
                    && cap < v_free
                    && v_free >= v
                    && cap < interaction.stale_cap.unwrap_or(f64::INFINITY)
                    && v_target == cap
            });
        let gap_coast = launch_yield_coast
            || (self.fast_speed
                && v_gap < v_free
                && v_free >= v
                && v_gap < interaction.v_safe
                && v_target == v_gap);
        // Overtaking v3 step 1 (5.1): the counterfactual normal law, read only by Engagement.
        let normal = GapLaw {
            h: crate::decision::time_gap(model),
        };
        let v_gap_normal = match interaction.lead {
            Some(lead)
                if lead.gap < normal.desired_gap(v) * crate::decision::FOLLOW_EXIT_FACTOR =>
            {
                let v_g = normal.speed(&lead, v).max(0.0);
                if self.gap_floor_at_lead {
                    v_g.max(lead.speed)
                } else {
                    v_g
                }
            }
            _ => f64::INFINITY,
        };
        self.last_held_up_speeds = (v_free, v_gap_normal);

        // --- 3. 先読み距離 ---
        // TASK-2-5 Round 2（Architect 裁定 2026-09-11）: Pure Pursuit 弦カット
        // （`LOOKAHEAD_CHORD_K` 案）は測定により **反証済み**。ヘアピン頂点で
        // lookahead を 17→7 m・サジッタを 1.8→0.3 m まで縮めても sweep のトリップ点は
        // < 1 mm しか動かず、トリップ後の顛末（スピン/コースアウト）も変わらなかった。
        // 詳細と数値は `TODO.md`「TASK-2-5 Round 2 — hypothesis (iii) 反証記録」。
        // **弦カットで解ける種類の欠陥ではない**（幾何の弦誤差は原因ではなく随伴）。
        let mut lookahead_m = clamp(
            LOOKAHEAD_BASE_M + LOOKAHEAD_TIME_S * v,
            LOOKAHEAD_MIN_M,
            LOOKAHEAD_MAX_M,
        );
        // コース外復帰（TASK-3-8b Stage 2b・Architect 裁定 2026-09-22）。
        // 基準線から数十 m 外れた車にとって「5 m 先の基準線」はほぼ真横を狙えという
        // 要求であり、Pure Pursuit がフルロックに飽和して前輪が巨大なスクラブ抗力を
        // 出す（実測: steer = ±1.000・前輪実舵角 ±0.500 rad が恒久化）。トラック
        // リミット外にいるときだけ、横ズレに比例して先読みを伸ばし、要求進入角を
        // atan(1/REJOIN_SLOPE) 程度まで浅くする。
        // **`within_limits == true` の間はこの分岐に入らないので、コリドー逸脱ゼロで
        // green な `t_core_grid_b1_...` の挙動はビット不変である。**
        let lat_err = (perceived.t - t_target).abs();
        if !perceived.within_limits && lat_err > REJOIN_LAT_THRESHOLD_M {
            lookahead_m = lookahead_m.max((REJOIN_SLOPE * lat_err).min(REJOIN_LOOKAHEAD_MAX_M));
        }
        let aim_s = track.wrap_s(s + lookahead_m);

        // TASK-4-4 A-4（是正 8）: aim 点の横位置はクランプを迂回しない。
        let owner = self.owner;
        let aim_engaged = matches!(owner, PathOwner::Engagement | PathOwner::Racecraft)
            .then_some(self.ego_half_width);
        let offset = self.lateral.map(|p| {
            let aim_t_raw = trajectory.t_at(aim_s) + p.dt(track, aim_s);
            let engaged = aim_engaged;
            let aim_t = clamp_target(corridor, engaged, aim_s, aim_t_raw);
            PlanOffset {
                path: p.as_offset_path(),
                lateral: p,
                owner,
                aim_t,
            }
        });

        Plan {
            t_target,
            v_target,
            lookahead_m,
            aim_s,
            offset,
            safe_brake_decel,
            fast_speed: self.fast_speed,
            safe_v: interaction.v_safe,
            gap_coast,
            pedals,
        }
    }
}

/// Overtaking v3 A1 race run (5.8): how far ahead the braking-only avoidance looks for the
/// corner's lowest speed [s at the current speed] ...
pub(crate) const AVOID_CORNER_LOOK_S: f64 = 3.0;
/// ... sampled at this step [m].
const AVOID_CORNER_STEP_M: f64 = 5.0;

/// 5.8: whether the gap to `lead` would close at the corner ahead if both cars kept the present
/// time gap down to the lowest planned speed within [`AVOID_CORNER_LOOK_S`] (the centre distance
/// shrinks with the speed while the car lengths do not; the P6 rear-end).
pub(crate) fn gap_closes_into_corner(
    lead: &crate::interaction::Lead,
    v: f64,
    s: f64,
    track: &Track,
    speed_profile: &SpeedProfile,
) -> bool {
    let v = v.max(1.0);
    let n = ((AVOID_CORNER_LOOK_S * v) / AVOID_CORNER_STEP_M).ceil() as usize;
    let v_min = (0..=n)
        .map(|k| speed_profile.v_at(track.wrap_s(s + k as f64 * AVOID_CORNER_STEP_M)))
        .fold(v, f64::min);
    let lengths = lead.ds - lead.gap;
    lead.ds * v_min / v - lengths < crate::interaction::D0_M
}

/// Overtaking v3 A1 race run (5.7): the most a braking-only avoidance asks below the lead's
/// speed to reopen the gap [m/s].
pub(crate) const AVOID_GAP_OPEN_MPS: f64 = 3.0;

/// Overtaking v3 A1: the share of the deliverable braking a fully tyre-saving driver gives up.
pub(crate) const BRAKE_SAVE: f64 = 0.10;

/// The final lateral clamp: the corridor's track limits, or (for an engagement-owned path,
/// `engaged = Some(half_width)`) the body-aware engagement bounds.
pub(crate) fn clamp_target(corridor: &Corridor, engaged: Option<f64>, s: f64, t: f64) -> f64 {
    if let Some(half_width) = engaged {
        let (right, left) = engagement_bounds(corridor, s, half_width);
        clamp(t, right, left)
    } else {
        corridor.clamp_limits(s, t)
    }
}

#[cfg(all(test, feature = "serde"))]
mod interaction_law_tests {
    use super::*;
    use crate::interaction::Lead;
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    struct Fx {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        envelope: PerformanceEnvelope,
        speed_profile: SpeedProfile,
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
            envelope,
            speed_profile,
        }
    }

    const S: f64 = 500.0;
    const V: f64 = 40.0;

    fn plan(fx: &Fx, mode: DriverMode, interaction: &Interaction) -> Plan {
        let intent = DriverIntent {
            mode,
            target_gap: 0.6,
            avoidance: None,
        };
        let perceived = PerceivedSelf {
            s: S,
            t: fx.trajectory.t_at(S),
            speed: V,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        Planner::new().update(
            &intent,
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.speed_profile,
            &fx.track,
            &fx.envelope,
            &DriverModel::balanced(),
            0.7,
            interaction,
            &GapLaw { h: 0.6 },
            0.0,
        )
    }

    /// Contract 3.5 E2: braking for a car starts late and strongly enough, and ends late.
    #[test]
    fn a_car_is_braked_for_by_the_braking_it_needs() {
        let fx = fx();
        let a_b = 8.0;
        let perceived = PerceivedSelf {
            s: S,
            t: fx.trajectory.t_at(S),
            speed: V,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let mut planner = Planner::new();
        planner.lift = true;
        let mut brake = |share: Option<f64>, v_safe: f64, soon: bool| {
            let mut i = Interaction::none(a_b, 0.4);
            i.v_safe = v_safe;
            i.v_safe_car = Some(1);
            i.need = share.map(|n| n * a_b);
            i.need_soon = soon;
            planner
                .update(
                    &DriverIntent {
                        mode: DriverMode::FreeAir,
                        target_gap: 0.6,
                        avoidance: None,
                    },
                    &perceived,
                    &fx.trajectory,
                    &fx.corridor,
                    &fx.speed_profile,
                    &fx.track,
                    &fx.envelope,
                    &DriverModel::balanced(),
                    0.7,
                    &i,
                    &GapLaw { h: 0.6 },
                    0.0,
                )
                .safe_brake_decel
                .map(|a| a / a_b)
        };
        let near = |got: Option<f64>, want: f64| {
            let got = got.expect("brakes");
            assert!((got - want).abs() < 1e-9, "{got} for {want}");
        };
        let (over, under) = (V - 1.0, V + 1.0);
        assert_eq!(brake(Some(0.6), over, false), None, "a lift is enough");
        assert_eq!(brake(Some(0.75), under, false), None, "below the limit");
        near(brake(Some(0.75), over, false), 0.975);
        near(brake(Some(0.3), under, false), 0.39);
        assert_eq!(brake(Some(0.15), over, false), None, "it is over");
        assert_eq!(
            brake(Some(0.3), over, false),
            None,
            "and does not start again so low"
        );
        assert!(
            brake(Some(0.95), over, false).unwrap() > 1.0,
            "all the tyres have"
        );
        assert_eq!(brake(Some(0.1), over, true), None);
        near(brake(Some(0.2), under, true), 1.0);
        // A car that has stopped or spun is braked for by its limit.
        near(brake(None, over, false), 1.0);
        assert_eq!(brake(None, under, false), None);
    }

    #[test]
    fn native_handoff_is_exact_one_tick_and_cannot_remove_a_stricter_cap() {
        let f = fx();
        let model = DriverModel::balanced();
        let state = PerceivedSelf {
            s: S,
            t: f.trajectory.t_at(S),
            speed: V,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.6,
            avoidance: None,
        };
        let run = |preview, actual, prior, stale| {
            let mut p = Planner::new();
            p.initialised = true;
            p.owner = PathOwner::Scenario;
            p.lateral = Some(LateralPath::Lane(LanePath::new(
                &f.track,
                &f.trajectory,
                &f.corridor,
                S - 350.0,
                f.trajectory.t_at(S - 350.0) + 2.0,
                1.0,
                GridLane::Reference,
            )));
            let path = p
                .preview_lane_join(&f.track, S, V, model.reaction_time, &f.envelope, preview)
                .unwrap();
            p.stage_native_hard(path, 18.0, 9);
            p.set_lane_release(Some(actual));
            let mut original = Interaction::none(8.0, 0.4);
            original.v_safe = prior;
            original.v_safe_car = prior.is_finite().then_some(4);
            original.stale_cap = stale;
            let step = |p: &mut Planner| {
                p.update(
                    &intent,
                    &state,
                    &f.trajectory,
                    &f.corridor,
                    &f.speed_profile,
                    &f.track,
                    &f.envelope,
                    &model,
                    0.7,
                    &original,
                    &GapLaw { h: 0.6 },
                    0.0,
                )
            };
            let one = step(&mut p);
            let wanted = p.issued_native_hard();
            let _ = step(&mut p);
            assert_eq!(
                p.issued_native_hard(),
                None,
                "a prior tick cannot silently renew authority"
            );
            (wanted, one.v_target)
        };
        let (ok, v) = run(0.0, 0.0, f64::INFINITY, None);
        assert_eq!(ok, Some((18.0, 9)));
        assert_eq!(v, 18.0);
        assert_eq!(
            run(1.0, 0.0, f64::INFINITY, None).0,
            None,
            "different corridor"
        );
        assert_eq!(
            run(0.0, 0.0, 12.0, None),
            (None, 12.0),
            "real prior safety brake"
        );
        assert_eq!(
            run(0.0, 0.0, f64::INFINITY, Some(9.0)),
            (Some((18.0, 9)), 9.0),
            "stale independent"
        );
    }

    /// A+B U1: `k_tow = clamp(m^(-1/3), 1, 1.06)`, nothing at `m == 1.0` or off the power-limited
    /// stations.
    #[test]
    fn tow_factor_follows_the_cube_root_and_is_absent_without_a_felt_wake_or_off_a_straight() {
        let k = tow_factor(0.85, true).expect("felt wake on a straight");
        assert!((k - 1.0557).abs() < 1e-4, "{k}");
        assert_eq!(tow_factor(1.0, true), None, "m == 1.0: nothing runs");
        assert_eq!(tow_factor(0.85, false), None, "corner or braking zone");
        assert_eq!(tow_factor(0.5, true), Some(K_TOW_MAX), "clamped");
        assert_eq!(tow_factor(1.2, true), None, "never above 1.0");
        assert_eq!(tow_factor(f64::NAN, true), None);
    }

    /// Overtaking v3 F1: flat out, the driver's pace scale and corner margin leave the target at
    /// the profile, for every driver, and never above it (T-AI-04); off is bitwise unchanged.
    #[test]
    fn flat_out_takes_the_drivers_margins_off_and_off_is_bitwise_unchanged() {
        let fx = fx();
        let s = (0..(fx.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .filter(|&s| {
                crate::attack::power_limited(&fx.track, &fx.trajectory, &fx.speed_profile, s)
            })
            .max_by(|a, b| {
                fx.speed_profile
                    .v_at(*a)
                    .total_cmp(&fx.speed_profile.v_at(*b))
            })
            .expect("a straight");
        let v_cap = fx.speed_profile.v_at(s);
        let target = |pace: f64, on: Option<bool>| {
            let mut pl = Planner::new();
            if let Some(on) = on {
                pl.set_flat_out(on);
            }
            let p = pl.update(
                &DriverIntent {
                    mode: DriverMode::FreeAir,
                    target_gap: 0.6,
                    avoidance: None,
                },
                &PerceivedSelf {
                    s,
                    t: fx.trajectory.t_at(s),
                    speed: 0.8 * v_cap,
                    within_limits: true,
                    ..PerceivedSelf::zeroed()
                },
                &fx.trajectory,
                &fx.corridor,
                &fx.speed_profile,
                &fx.track,
                &fx.envelope,
                &DriverModel {
                    pace,
                    cornering_skill: pace,
                    ..DriverModel::balanced()
                },
                0.7,
                &Interaction::none(8.0, 0.4),
                &GapLaw { h: 0.6 },
                0.0,
            );
            (p.v_target, pl.free_parts())
        };
        for pace in [0.0, 0.4, 1.0] {
            let (off, parts_off) = target(pace, None);
            assert_eq!(off.to_bits(), target(pace, Some(false)).0.to_bits());
            assert!(
                parts_off[3] < v_cap * 0.99,
                "the pace scale binds: {parts_off:?}"
            );
            let (on, parts) = target(pace, Some(true));
            assert_eq!(parts[3].to_bits(), v_cap.to_bits());
            assert_eq!(parts[1].to_bits(), v_cap.to_bits());
            assert!(on > off && on <= v_cap, "{on} {off} {v_cap}");
        }
    }

    /// A+B U1: the free target scales with `k_tow` only at the stations the driver marks
    /// power-limited; without it the Planner is bitwise unchanged; the T-AI-04 clamp is
    /// `k_tow v_cap`.
    #[test]
    fn the_free_target_uses_k_tow_and_without_it_is_bitwise_unchanged() {
        let fx = fx();
        let s = (0..(fx.track.length() / 5.0) as usize)
            .map(|k| k as f64 * 5.0)
            .filter(|&s| {
                crate::attack::power_limited(&fx.track, &fx.trajectory, &fx.speed_profile, s)
            })
            .max_by(|a, b| {
                fx.speed_profile
                    .v_at(*a)
                    .total_cmp(&fx.speed_profile.v_at(*b))
            })
            .expect("a straight");
        let v_cap = fx.speed_profile.v_at(s);
        let target = |k: Option<f64>, touch: bool| {
            let intent = DriverIntent {
                mode: DriverMode::FreeAir,
                target_gap: 0.6,
                avoidance: None,
            };
            let perceived = PerceivedSelf {
                s,
                t: fx.trajectory.t_at(s),
                speed: v_cap,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            let mut pl = Planner::new();
            if touch {
                pl.set_tow_factor(k);
            }
            let p = pl.update(
                &intent,
                &perceived,
                &fx.trajectory,
                &fx.corridor,
                &fx.speed_profile,
                &fx.track,
                &fx.envelope,
                &DriverModel::balanced(),
                0.7,
                &Interaction::none(8.0, 0.4),
                &GapLaw { h: 0.6 },
                0.0,
            );
            (p.v_target, pl.gap_speeds().0)
        };
        let base = target(None, false);
        assert_eq!(
            target(None, true),
            base,
            "None is the unset planner, bitwise"
        );
        let k = 1.0557;
        let (v, v_free) = target(Some(k), true);
        // Higher, never more than `k` times, and within the raised T-AI-04 clamp. (The braking
        // reach `v_horizon` is unchanged and caps the gain near a corner.)
        assert!(v > base.0 && v <= base.0 * k + 1e-9, "{v} vs {}", base.0);
        assert!(v <= k * v_cap + 1e-9 && v_free <= k * v_cap + 1e-9);
        assert!(v_free > base.1);
    }

    /// One Planner tick at `s` with the request `(owner, offset)`; returns the path held after it.
    fn step(
        fx: &Fx,
        pl: &mut Planner,
        s: f64,
        owner: PathOwner,
        offset: f64,
    ) -> Option<(PathOwner, OffsetPath)> {
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.6,
            avoidance: None,
        };
        let perceived = PerceivedSelf {
            s,
            t: fx.trajectory.t_at(s),
            speed: V,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        pl.set_target_owner(owner);
        pl.update(
            &intent,
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.speed_profile,
            &fx.track,
            &fx.envelope,
            &DriverModel::balanced(),
            0.7,
            &Interaction::none(8.0, 0.4),
            &GapLaw { h: 0.6 },
            offset,
        );
        pl.lateral_path().map(|(o, p)| (o, p.as_offset_path()))
    }

    /// Amendment 5 §3 T1: a clamp-made transition follows the clamp's release within one
    /// tick, from the realised offset.
    #[test]
    fn a_side_clearance_transition_is_retargeted_when_the_clamp_releases() {
        let fx = fx();
        let mut pl = Planner::new();
        let (o, p) = step(&fx, &mut pl, S, PathOwner::SideClearance, -2.67).unwrap();
        assert_eq!((o, p.target), (PathOwner::SideClearance, -2.67));
        step(&fx, &mut pl, S + 5.0, PathOwner::SideClearance, -2.67);
        let s1 = S + 10.0;
        let (_, before) = pl.lateral_path().unwrap();
        assert!(!before.is_complete(&fx.track, s1), "still in transition");
        let realised = before.dt(&fx.track, s1);
        let (o, after) = step(&fx, &mut pl, s1, PathOwner::Scenario, 0.0).unwrap();
        assert_eq!((o, after.target), (PathOwner::Scenario, 0.0));
        assert_eq!(after.start_s, s1);
        assert!((after.dt(&fx.track, s1) - realised).abs() < 1e-9);
        // The Scenario-owned path it became keeps the ordinary rule: a new request is ignored.
        let (_, held) = step(&fx, &mut pl, s1 + 5.0, PathOwner::Scenario, -1.0).unwrap();
        assert_eq!(held, after);
    }

    /// T2: the re-target threshold `SIDE_RETARGET_EPS_M` = 0.5 m.
    #[test]
    fn a_side_clearance_transition_moves_only_beyond_half_a_metre() {
        let fx = fx();
        let mut pl = Planner::new();
        let (_, p0) = step(&fx, &mut pl, S, PathOwner::SideClearance, -2.0).unwrap();
        let (_, p1) = step(&fx, &mut pl, S + 5.0, PathOwner::SideClearance, -2.4).unwrap();
        assert_eq!(p1, p0, "0.4 m: not re-targeted");
        let (o, p2) = step(&fx, &mut pl, S + 10.0, PathOwner::SideClearance, -2.6).unwrap();
        assert_eq!(
            (o, p2.target, p2.start_s),
            (PathOwner::SideClearance, -2.6, S + 10.0)
        );
    }

    #[test]
    fn side_clearance_interrupts_a_scenario_return_when_more_room_is_needed() {
        let fx = fx();
        for direction in [-1.0, 1.0] {
            let mut pl = Planner::new();
            let (_, outbound) = step(&fx, &mut pl, S, PathOwner::SideClearance, direction).unwrap();
            let return_s = S + outbound.l_trans;
            let (owner, returning) =
                step(&fx, &mut pl, return_s, PathOwner::Scenario, 0.0).unwrap();
            assert_eq!((owner, returning.target), (PathOwner::Scenario, 0.0));

            let s = return_s + 5.0;
            assert!(!returning.is_complete(&fx.track, s));
            let realised = returning.dt(&fx.track, s);
            let (owner, held) = step(&fx, &mut pl, s, PathOwner::SideClearance, direction).unwrap();
            assert_eq!((owner, held), (PathOwner::Scenario, returning));

            let request = 1.76 * direction;
            let (owner, revised) =
                step(&fx, &mut pl, s, PathOwner::SideClearance, request).unwrap();
            assert_eq!(
                (owner, revised.target, revised.start_s),
                (PathOwner::SideClearance, request, s)
            );
            assert!((revised.start_offset - realised).abs() < 1e-9);
        }
    }

    #[test]
    fn holding_in_the_box_discards_only_the_previous_racing_path() {
        let fx = fx();
        for offset in [-1.05, 3.0] {
            let mut pl = Planner::new();
            let (_, p) = step(&fx, &mut pl, S, PathOwner::Engagement, offset).unwrap();
            // A held line can survive past half a lap. Make both ends of the
            // path non-zero: neither end may be inherited by the pit exit.
            let held_s = S + p.l_trans + 1.0;
            let (_, held) =
                step(&fx, &mut pl, held_s, PathOwner::Engagement, offset * 0.5).unwrap();
            assert_eq!(held.start_offset, offset);
            let later = fx.track.wrap_s(held_s + 0.75 * fx.track.length());
            pl.cancel_parked_engagement();
            assert!(pl.lateral_path().is_none());
            assert!(step(&fx, &mut pl, later, PathOwner::Scenario, 0.0).is_none());
            // A fresh clearance request after service can still take ownership.
            let (owner, p) = step(&fx, &mut pl, later, PathOwner::SideClearance, 1.0).unwrap();
            assert_eq!(
                (owner, p.start_offset, p.target),
                (PathOwner::SideClearance, 0.0, 1.0)
            );
        }
        for owner in [
            PathOwner::Avoidance,
            PathOwner::BlueFlag,
            PathOwner::SideClearance,
            PathOwner::Scenario,
        ] {
            let mut pl = Planner::new();
            step(&fx, &mut pl, S, owner, 1.0).unwrap();
            let prior = pl.lateral_path().unwrap();
            pl.cancel_parked_engagement();
            assert_eq!(pl.lateral_path(), Some(prior));
        }
    }

    /// T3 (negative): Engagement, BlueFlag and Scenario transitions still ignore a changed
    /// request while they run.
    #[test]
    fn other_owners_still_ignore_a_changed_request_during_a_transition() {
        let fx = fx();
        for owner in [
            PathOwner::Engagement,
            PathOwner::BlueFlag,
            PathOwner::Scenario,
        ] {
            let mut pl = Planner::new();
            let (_, p0) = step(&fx, &mut pl, S, owner, -2.0).unwrap();
            let (o1, p1) = step(&fx, &mut pl, S + 5.0, owner, 1.5).unwrap();
            assert_eq!((o1, p1), (owner, p0), "{owner:?}");
            // Even when the next request is tagged SideClearance.
            let (o2, p2) = step(&fx, &mut pl, S + 10.0, PathOwner::SideClearance, 1.5).unwrap();
            assert_eq!((o2, p2), (owner, p0), "{owner:?} vs SideClearance request");
        }
    }

    fn with_lead() -> Interaction {
        Interaction {
            lead: Some(Lead {
                id: 1,
                gap: 30.0,
                ds: 34.8,
                speed: 20.0,
            }),
            ..Interaction::none(8.0, 0.4)
        }
    }

    /// Overtaking v3 step 1 (5.1): `held_up_speeds` holds the normal law's `v_G` for the lead
    /// whatever the mode, `+inf` without a lead or beyond `FOLLOW_EXIT_FACTOR` times its gap.
    #[test]
    fn the_normal_law_speed_is_kept_for_the_lead_within_its_following_reach() {
        let fx = fx();
        let run = |mode: DriverMode, inter: &Interaction| {
            let intent = DriverIntent {
                mode,
                target_gap: 0.6,
                avoidance: None,
            };
            let perceived = PerceivedSelf {
                s: S,
                t: fx.trajectory.t_at(S),
                speed: V,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            let mut pl = Planner::new();
            pl.update(
                &intent,
                &perceived,
                &fx.trajectory,
                &fx.corridor,
                &fx.speed_profile,
                &fx.track,
                &fx.envelope,
                &DriverModel::balanced(),
                0.7,
                inter,
                &GapLaw { h: 0.2 },
                0.0,
            );
            (pl.gap_speeds(), pl.held_up_speeds())
        };
        let model = DriverModel::balanced();
        let normal = GapLaw {
            h: crate::decision::time_gap(&model),
        };
        let lead = with_lead();
        let l = lead.lead.unwrap();
        assert!(l.gap < normal.desired_gap(V) * crate::decision::FOLLOW_EXIT_FACTOR);
        // FreeAir (as in Pressure, where the short gap does not make it Following).
        let ((vf, vg), (vf2, vn)) = run(DriverMode::FreeAir, &lead);
        assert_eq!(vg, f64::INFINITY, "the active law is not on in FreeAir");
        assert_eq!(vf, vf2);
        assert_eq!(vn, normal.speed(&l, V).max(0.0));
        assert!(vn < vf, "this lead would hold the ego at the normal gap");
        // No lead, and a lead beyond the reach.
        assert_eq!(
            run(DriverMode::FreeAir, &Interaction::none(8.0, 0.4)).1 .1,
            f64::INFINITY
        );
        let far = Interaction {
            lead: Some(Lead {
                gap: normal.desired_gap(V) * crate::decision::FOLLOW_EXIT_FACTOR + 1.0,
                ..l
            }),
            ..lead
        };
        assert_eq!(run(DriverMode::FreeAir, &far).1 .1, f64::INFINITY);
    }

    /// N5: the gap regulation `v_G` limits the speed only in Following. In Avoiding (and
    /// FreeAir) the safety bound alone limits it.
    #[test]
    fn gap_regulation_applies_only_in_following() {
        let fx = fx();
        let ia = with_lead();
        let law = GapLaw { h: 0.6 };
        let lead = ia.lead.unwrap();
        let v_g = law.speed(&lead, V);
        assert!(v_g < V, "the scenario is binding: v_G = {v_g}");
        let following = plan(&fx, DriverMode::Following, &ia).v_target;
        assert!((following - v_g).abs() < 1e-9, "{following} vs {v_g}");
        let free = plan(&fx, DriverMode::FreeAir, &Interaction::none(8.0, 0.4)).v_target;
        for mode in [DriverMode::Avoiding, DriverMode::FreeAir] {
            let v = plan(&fx, mode, &ia).v_target;
            assert_eq!(v.to_bits(), free.to_bits(), "{mode:?}: no v_G, no v_S");
        }
    }

    /// Overtaking v3 A1 race run (P6): with the switch on, the gap law also holds in an
    /// avoidance with no lateral target (braking only), and not in one with a side to go to.
    #[test]
    fn the_gap_law_holds_in_a_braking_only_avoidance_with_the_switch_on() {
        let fx = fx();
        // 5.8: a lead 1.5 m ahead closes at any corner speed; the far lead of `with_lead` does
        // not (its gap would close only below about 8 m/s).
        let near = Interaction {
            lead: Some(Lead {
                id: 1,
                gap: 1.5,
                ds: 6.3,
                speed: 38.0,
            }),
            ..Interaction::none(8.0, 0.4)
        };
        let far = with_lead();
        let run = |on: bool, lateral_target: Option<f64>, ia: &Interaction| {
            let intent = DriverIntent {
                mode: DriverMode::Avoiding,
                target_gap: 0.6,
                avoidance: Some(crate::decision::AvoidanceRequest { lateral_target }),
            };
            let perceived = PerceivedSelf {
                s: S,
                t: fx.trajectory.t_at(S),
                speed: V,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            let mut p = Planner::new();
            p.set_gap_law_braking_avoidance(on);
            let target = p
                .update(
                    &intent,
                    &perceived,
                    &fx.trajectory,
                    &fx.corridor,
                    &fx.speed_profile,
                    &fx.track,
                    &fx.envelope,
                    &DriverModel::balanced(),
                    0.7,
                    ia,
                    &GapLaw { h: 0.6 },
                    0.0,
                )
                .v_target;
            (target, p.avoid_gap_speed(), p.target_restriction())
        };
        assert!(gap_closes_into_corner(
            &near.lead.unwrap(),
            V,
            S,
            &fx.track,
            &fx.speed_profile
        ));
        assert!(!gap_closes_into_corner(
            &far.lead.unwrap(),
            V,
            S,
            &fx.track,
            &fx.speed_profile
        ));
        let free = plan(&fx, DriverMode::FreeAir, &Interaction::none(8.0, 0.4)).v_target;
        let lead = near.lead.unwrap();
        let want = GapLaw { h: 0.6 }
            .speed(&lead, V)
            .max(lead.speed - AVOID_GAP_OPEN_MPS);
        assert!(want < free, "the scenario binds");
        let active = run(true, None, &near);
        assert!(
            (active.0 - want).abs() < 1e-9,
            "braking only: the bounded v_G binds"
        );
        assert_eq!(
            active.1.unwrap().to_bits(),
            active.0.to_bits(),
            "same applied and observed cap"
        );
        assert_eq!(active.2, TargetRestriction::BrakingAvoidanceGap);
        let lateral = run(true, Some(1.0), &near);
        assert_eq!(
            lateral.0.to_bits(),
            free.to_bits(),
            "a side to go to: no v_G"
        );
        assert_eq!(lateral.1, None);
        let disabled = run(false, None, &near);
        assert_eq!(
            disabled.0.to_bits(),
            free.to_bits(),
            "switch off: bitwise N5"
        );
        assert_eq!(
            disabled.1, active.1,
            "switch does not disable the diagnostic"
        );
        assert_ne!(disabled.2, TargetRestriction::BrakingAvoidanceGap);
        let distant = run(true, None, &far);
        assert_eq!(
            distant.0.to_bits(),
            free.to_bits(),
            "the gap does not close: no v_G"
        );
        assert_eq!(distant.1, None);
        let hard = run(
            true,
            None,
            &Interaction {
                v_safe: 10.0,
                ..near
            },
        );
        assert_eq!(hard, (10.0, active.1, TargetRestriction::TrafficSafety));
    }

    #[test]
    fn final_target_reports_start_pit_and_stale_winners_not_the_free_speed() {
        let fx = fx();
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.0,
            avoidance: None,
        };
        let perceived = PerceivedSelf {
            s: S,
            t: fx.trajectory.t_at(S),
            speed: V,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let mut p = Planner::new();
        p.set_start_yield_cap(Some((17.0, 6)));
        p.set_speed_cap_with_source(Some(18.0), TargetRestriction::PitSpeed);
        let run = |p: &mut Planner, interaction| {
            let plan = p.update(
                &intent,
                &perceived,
                &fx.trajectory,
                &fx.corridor,
                &fx.speed_profile,
                &fx.track,
                &fx.envelope,
                &DriverModel::balanced(),
                0.7,
                &interaction,
                &GapLaw { h: 0.6 },
                0.0,
            );
            (plan.v_target, p.target_restriction())
        };
        assert_eq!(
            run(&mut p, Interaction::none(8.0, 0.4)),
            (17.0, TargetRestriction::StartYield)
        );
        assert_eq!(p.target_restriction_peer(), Some(6));
        p.set_start_yield_cap(None);
        assert_eq!(
            run(&mut p, Interaction::none(8.0, 0.4)),
            (18.0, TargetRestriction::PitSpeed)
        );
        assert_eq!(
            run(
                &mut p,
                Interaction {
                    stale_cap: Some(14.0),
                    ..Interaction::none(8.0, 0.4)
                }
            ),
            (14.0, TargetRestriction::StaleTraffic)
        );
    }

    /// N3: the fail-open cap keeps the speed target at or below the perceived speed.
    #[test]
    fn the_stale_cap_limits_the_target_to_the_perceived_speed() {
        let fx = fx();
        let free = plan(&fx, DriverMode::FreeAir, &Interaction::none(8.0, 0.4)).v_target;
        assert!(free > V + 1.0, "the free target is above the speed: {free}");
        let capped = Interaction {
            stale_cap: Some(V),
            ..Interaction::none(8.0, 0.4)
        };
        let v = plan(&fx, DriverMode::FreeAir, &capped).v_target;
        assert!(v <= V, "{v}");
    }

    /// N1: the plan carries `a_b` exactly when the speed is above the safety bound.
    #[test]
    fn the_plan_requests_the_safe_brake_only_above_the_bound() {
        let fx = fx();
        let at = |v_safe: f64| {
            let ia = Interaction {
                v_safe,
                ..Interaction::none(7.5, 0.4)
            };
            plan(&fx, DriverMode::FreeAir, &ia).safe_brake_decel
        };
        assert_eq!(at(f64::INFINITY), None);
        assert_eq!(at(V + 0.01), None);
        assert_eq!(at(V), None, "at the bound: not above it");
        assert_eq!(at(V - 0.01), Some(7.5));
    }
}

#[cfg(all(test, feature = "serde"))]
mod family_tests {
    use super::*;
    use crate::driver::scaled_envelope;
    use sim_line::{default_grip_grid, default_mass_grid};
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    /// Phase 6A-4: with the family at the nominal node the planner is the reference planner
    /// (bitwise); a lower grip or a heavier car lowers the target speed and never raises it.
    #[test]
    fn the_family_cap_is_bitwise_at_the_nominal_node_and_lowers_the_target_otherwise() {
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
        let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        let family = ProfileFamily::generate(
            &trajectory,
            &track,
            &envelope,
            2.0,
            &default_grip_grid(),
            &default_mass_grid(envelope.mass_kg, params.fuel.capacity_kg),
        );
        let model = DriverModel::balanced();
        let plan_at = |s: f64, v: f64, cap: Option<(f64, f64)>| {
            let perceived = PerceivedSelf {
                s,
                t: trajectory.t_at(s),
                speed: v,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            let intent = DriverIntent {
                mode: DriverMode::FreeAir,
                target_gap: 0.6,
                avoidance: None,
            };
            let env = match cap {
                Some((g, m)) => scaled_envelope(&envelope, g, m),
                None => envelope,
            };
            Planner::new().update_with_family(
                &intent,
                &perceived,
                &trajectory,
                &corridor,
                &profile,
                cap.map(|(g, m)| FamilyCap {
                    family: &family,
                    g,
                    m,
                }),
                &track,
                &env,
                &model,
                0.7,
                &Interaction::none(8.0, 0.4),
                &GapLaw { h: 0.6 },
                0.0,
            )
        };
        let mut lower = 0;
        for k in 0..60 {
            let s = 20.0 + 67.0 * k as f64;
            let v = 0.8 * profile.v_at(s);
            let base = plan_at(s, v, None);
            let nominal = plan_at(s, v, Some((1.0, envelope.mass_kg)));
            assert_eq!(
                base.v_target.to_bits(),
                nominal.v_target.to_bits(),
                "s {s}: nominal node = reference"
            );
            let worn = plan_at(s, v, Some((0.80, envelope.mass_kg)));
            let heavy = plan_at(s, v, Some((1.0, envelope.mass_kg + 70.0)));
            assert!(worn.v_target <= base.v_target + 1e-12, "s {s}");
            assert!(heavy.v_target <= base.v_target + 1e-12, "s {s}");
            if worn.v_target < base.v_target - 1e-6 {
                lower += 1;
            }
        }
        assert!(
            lower > 10,
            "worn tyres lower the target at {lower} of 60 stations"
        );
    }

    #[test]
    fn the_scaled_envelope_matches_the_family_node_rules() {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        let base = PerformanceEnvelope::from_params(&params);
        let dry = scaled_envelope(&base, 1.0, base.mass_kg);
        assert_eq!(dry.mu.to_bits(), base.mu.to_bits());
        assert_eq!(
            dry.max_brake_decel.to_bits(),
            base.max_brake_decel.to_bits()
        );
        let e = scaled_envelope(&base, 0.9, base.mass_kg + 50.0);
        assert!((e.mu - 0.9 * base.mu).abs() < 1e-12);
        assert_eq!(e.mass_kg, base.mass_kg + 50.0);
        assert!(
            (e.max_brake_decel * e.mass_kg - base.max_brake_decel * base.mass_kg).abs() < 1e-9,
            "constant brake force"
        );
        assert_eq!(
            e.fz_nominal_n, base.fz_nominal_n,
            "tyre nominal load stays dry"
        );
    }
}

#[cfg(all(test, feature = "serde"))]
mod start_lane_tests {
    use super::*;
    use sim_track::load_track;
    use sim_vehicle::VehicleParams;

    /// Drives a start-lane planner along the track at a fixed speed with a fixed request.
    fn run(owner: PathOwner, request: f64, v: f64, metres: f64) -> Planner {
        run_with(owner, request, v, metres, true)
    }

    fn run_with(owner: PathOwner, request: f64, v: f64, metres: f64, clear: bool) -> Planner {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        run_on(&track, 50.0, owner, request, v, metres, clear).0
    }

    /// The planner and the station where the lane was handed over at the end of lap 1.
    fn run_on(
        track: &Track,
        s0: f64,
        owner: PathOwner,
        request: f64,
        v: f64,
        metres: f64,
        clear: bool,
    ) -> (Planner, Option<f64>) {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        let corridor = Corridor::from_track(track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let speed_profile = SpeedProfile::generate(&trajectory, track, &envelope, 2.0);
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.6,
            avoidance: None,
        };
        let mut pl = Planner::new();
        pl.set_start_lane(true);
        pl.set_target_owner(owner);
        pl.set_lane_release(clear.then_some(0.0));
        let mut handed = None;
        let t0 = trajectory.t_at(s0) + 3.0;
        let mut s = s0;
        while s < s0 + metres {
            let perceived = PerceivedSelf {
                s: track.wrap_s(s),
                t: t0,
                speed: v,
                within_limits: true,
                ..PerceivedSelf::zeroed()
            };
            pl.update(
                &intent,
                &perceived,
                &trajectory,
                &corridor,
                &speed_profile,
                track,
                &envelope,
                &DriverModel::balanced(),
                0.7,
                &Interaction::none(10.0, 0.3),
                &GapLaw { h: 0.6 },
                request,
            );
            if handed.is_none() && pl.lane_debug().0.map(|d| d.2) == Some(3) {
                handed = Some(track.wrap_s(s));
            }
            s += 1.0;
        }
        (pl, handed)
    }

    /// APP1 S6: the merge eases onto the line (never the request of that tick) and hands over
    /// with nothing pending.
    #[test]
    fn s6_merge_ends_on_the_line_with_nothing_pending() {
        let pl = run(PathOwner::Scenario, -5.0, 45.0, 1.5);
        let Some(LateralPath::Lane(lp)) = pl.lateral else {
            panic!("lane")
        };
        assert_eq!(lp.merge.map(|m| m.target), Some(0.0), "target is the line");
        assert_eq!(pl.lane_debug().0.map(|d| d.2), Some(1), "speed trigger");
        let pl = run(PathOwner::Scenario, 0.0, 45.0, 700.0);
        assert!(
            pl.lateral.is_none(),
            "handed over: {:?}",
            pl.lateral.map(|l| l.target())
        );
    }

    /// APP1 S10: a triggered merge waits while a car is beside, with no cap (still a lane after
    /// 1500 m); with the zone clear it starts at once.
    #[test]
    fn s10_merge_waits_while_a_car_is_beside_without_a_cap() {
        let pl = run_gap(false, 1500.0);
        let Some(LateralPath::Lane(lp)) = pl.lateral else {
            panic!("lane")
        };
        assert!(lp.merge.is_none(), "held");
        assert!(pl.lane_debug().1 > 1400, "held ticks {}", pl.lane_debug().1);
        assert!(pl.lane_debug().0.is_none(), "no forced merge");
        let pl = run_gap(true, 1.5);
        assert_eq!(
            pl.lane_debug().0.map(|d| d.2),
            Some(1),
            "clear: merges at once"
        );
    }

    /// APP1 S10: a lane still blocked at the end of lap 1 hands over (reason 3) from its own
    /// offset.
    #[test]
    fn s10_blocked_lane_hands_over_at_the_end_of_lap_1() {
        let pl = run_gap(false, 4800.0);
        assert_eq!(pl.lane_debug().0.map(|d| d.2), Some(3));
        assert!(!matches!(pl.lateral, Some(LateralPath::Lane(_))));
    }

    /// Test b3: the end of lap 1 is the start/finish line, not the zero of the arc length.
    #[test]
    fn the_lane_ends_at_the_line_after_lap_1_for_any_arc_length_origin() {
        let mut def = sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .expect("bundled circuit loads");
        def.start_finish = 0.3;
        let track = Track::build(&def).expect("builds");
        let line = track.start_finish_s();
        // A slot just after the line and one before it, as on a real grid.
        for from_line in [50.0, -50.0] {
            let s0 = track.wrap_s(line + from_line);
            let (_, handed) = run_on(&track, s0, PathOwner::Scenario, 0.0, 45.0, 4800.0, false);
            let past = track.signed_delta_s(line, handed.expect("handed over"));
            assert!(
                past.abs() <= 5.0,
                "slot {from_line} m: handed over {past} m past the line"
            );
        }
    }

    /// APP1 S10b: past 400 m a merge is wanted only at v >= 30; below it, never.
    #[test]
    fn s10b_distance_trigger_has_a_speed_floor() {
        let pl = run(PathOwner::Scenario, 0.0, 29.0, 900.0);
        let Some(LateralPath::Lane(lp)) = pl.lateral else {
            panic!("lane")
        };
        assert!(lp.merge.is_none(), "no merge below 30 m/s at x 900");
        assert!(pl.lane_debug().0.is_none());
        assert_eq!(pl.lane_debug().1, 0, "not wanted, so never held");
        let pl = run(PathOwner::Scenario, 0.0, 30.0, 420.0);
        assert_eq!(
            pl.lane_debug().0.map(|d| d.2),
            Some(2),
            "distance trigger at v 30"
        );
        let pl = run(PathOwner::Scenario, 0.0, 30.0, 390.0);
        assert!(pl.lane_debug().0.is_none(), "not before 400 m");
        assert!(!lane_trigger(29.9, 500.0) && lane_trigger(30.0, 400.0) && lane_trigger(40.0, 0.0));
    }

    fn run_gap(clear: bool, metres: f64) -> Planner {
        run_with(PathOwner::Scenario, 0.0, 45.0, metres, clear)
    }
}

#[cfg(test)]
mod scenario_handoff_tests {
    use super::*;
    use crate::lateral::SettlingPath;
    use crate::r5b::R5b;

    #[test]
    fn handoff_needs_exact_active_scenario_authority() {
        let mut planner = Planner::new();
        let scenario = LateralPath::Offset(OffsetPath {
            start_s: 100.0,
            start_offset: 0.17,
            target: 0.0,
            l_trans: 149.0,
        });
        let alternate = LateralPath::Offset(OffsetPath {
            start_s: 101.0,
            start_offset: 0.17,
            target: 0.0,
            l_trans: 149.0,
        });
        let c2 =
            R5b::build_handoff(0.152606, -0.001320, -0.000043, 3.0, 145.0, 400.0, 0.16).unwrap();
        let proposed = LateralPath::Settling(SettlingPath::new_handoff(140.0, c2).unwrap());
        assert!(!planner.accept_scenario_handoff(scenario, proposed));
        planner.lateral = Some(scenario);
        planner.owner = PathOwner::SideClearance;
        assert!(!planner.accept_scenario_handoff(scenario, proposed));
        assert_eq!(
            planner.lateral_path(),
            Some((PathOwner::SideClearance, scenario))
        );
        planner.owner = PathOwner::Scenario;
        assert!(!planner.accept_scenario_handoff(alternate, proposed));
        assert_eq!(
            planner.lateral_path(),
            Some((PathOwner::Scenario, scenario))
        );
        assert!(planner.accept_scenario_handoff(scenario, proposed));
        assert_eq!(
            planner.lateral_path(),
            Some((PathOwner::Engagement, proposed))
        );
        assert!(!planner.accept_scenario_handoff(scenario, proposed));
    }
}

#[cfg(test)]
mod published_follow_tests {
    use super::{permits_follow_refresh, TargetRestriction as R};
    use crate::pace_decision::PaceDecision;
    #[test]
    fn independent_mistake_and_scrub_braking_are_never_replaced_with_coasting() {
        for source in [
            R::EntryScrub,
            R::CornerMistake,
            R::StartYield,
            R::TrafficSafety,
            R::FollowingGap,
        ] {
            let mut pace = PaceDecision::new(50.0);
            pace.commanded(source, 34.8, None);
            let (target, free, cause) = pace.finish();
            assert_eq!(free, 50.0);
            assert_eq!(cause.restriction, source);
            assert!(!permits_follow_refresh(target, 33.7, 35.2));
        }
        assert!(permits_follow_refresh(43.0, 33.7, 35.2));
        assert!(!permits_follow_refresh(43.0, 36.0, 35.2));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
