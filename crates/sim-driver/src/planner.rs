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
use crate::lateral::{plan_settling, GeometryCtx, LateralPath, PathOwner, SettlingOutcome};
use crate::lateral_control::LateralGains;
use crate::model::DriverModel;
use crate::perception::{PerceivedGap, PerceivedSelf};
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::{approach_exponential, clamp, lerp, saturate};
use sim_track::Track;
use sim_vehicle::AeroWake;
use std::sync::Arc;

/// Planner 1 tick の出力。
#[derive(Clone, Copy, Debug, PartialEq)]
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
}

impl Plan {
    pub(crate) fn zeroed() -> Plan {
        Plan {
            t_target: 0.0,
            v_target: 0.0,
            lookahead_m: LOOKAHEAD_MIN_M,
            aim_s: 0.0,
            offset: None,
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
const A_BRAKE_FLOOR: f64 = 1.0;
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
/// `Following` の車間距離の下限 [m]（`decision.rs::MIN_GAP_M` と同じ値・同じ根拠。
/// crate 内の他の定数群と同様、層をまたいだ共有定数は作らずファイルごとに持つ）。
/// 安全車間速度モデルでは「車体 1 台ぶんの物理的な下限」として `clearance` の
/// 基準点に使う（`g.gap_s` からこれを差し引いた残りだけが制動に使える距離）。
const FOLLOW_MIN_GAP_M: f64 = 6.0;
// TASK-3-8 監査 Note N3（Stage 3・Architect 承認 2026-09-22）: 定数は統合しない
// （層をまたいだ共有定数を作らない方針は崩さない）が、値が食い違ったらビルドで
// 落ちる静的な突き合わせを 1 箇所だけ置く。
const _: () = assert!(crate::decision::MIN_GAP_M == FOLLOW_MIN_GAP_M);
/// 車間誤差 [m] を目標速度の補正 [m/s] へ変換する比例ゲイン [1/s]。
const FOLLOW_GAP_GAIN: f64 = 0.6;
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
const A_LONG_BOUND_MPS2: f64 = 9.81;
/// 遷移長の下限 [m]。
const L_TRANS_MIN_M: f64 = 10.0;
/// quintic ease `f(u) = 10u³-15u⁴+6u⁵` の 1 階微分の最大値（`u=0.5`）。
const F1_MAX: f64 = 1.875;
/// quintic ease の 2 階微分の絶対値の最大値（`u=(3∓√3)/6`）。`10/√3`。
const F2_MAX: f64 = 5.773_502_691_896_258;
/// spawn 時の横偏差 `e0` をオフセット経路として取り込む下限 [m]。
/// 既存グリッドの恒久制約 `d_lat <= 2.117 m` の上に置く（TASK-4-2 ゲート裁定 是正 3）。
const E_CAPTURE_MIN_M: f64 = 2.5;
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
    let a_abs = a.abs();
    let mut l = (F1_MAX * a_abs / HEADING_ADD_MAX_RAD.tan()).max(L_TRANS_MIN_M);
    for _ in 0..3 {
        let v_pk = (v0 * v0 + 2.0 * A_LONG_BOUND_MPS2 * l).sqrt();
        let a_av = envelope.max_lat_accel(v_pk, 0.0, 1.0, 1.0);
        l = l.max((F2_MAX * a_abs * v_pk * v_pk / (FRAC_LAT * a_av)).sqrt());
        let d_preview = LOOKAHEAD_BASE_M + (LOOKAHEAD_TIME_S + reaction_time) * v_pk;
        l = l.max(N_PREVIEW * d_preview);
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
) -> OffsetPath {
    OffsetPath {
        start_s: s,
        start_offset,
        target,
        l_trans: compute_l_trans(target - start_offset, v0, reaction_time, envelope),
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

/// Planner の状態（平滑化のための前 tick 値）。
#[derive(Default)]
pub struct Planner {
    t_target: f64,
    initialised: bool,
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
    /// Phase 5 Pressure longitudinal target (Amendment 6, item 2): the close-up time gap
    /// `T_close` [s] while the engagement machine is in Pressure, `None` otherwise (the
    /// default, bitwise unchanged). `Some(c)` replaces the Following term by
    /// `min(F-1 kinematic cap, v_hold)` with `g_close = FOLLOW_MIN_GAP_M + c * v`.
    pressure_hold: Option<f64>,
    /// The Pressure opponent's centre gap and relative speed (Amendment 5, item 2), set
    /// with `pressure_hold`. The Pressure rule uses it (else the perceived `gap`) in every
    /// driver mode, and F-1 also caps against it.
    pressure_lead: Option<PerceivedGap>,
    /// Extra gap added to `g_close` in the Pressure hold [m] (P5-2 exit setup,
    /// `c_corner t_corner`). 0 (the default) is bitwise unchanged.
    pressure_extra_gap: f64,
    /// Pass pace (P5-2): `Some(f1_clear)` while the perceived Following gap is the car being
    /// passed. The Following law is not applied to that gap and, when `f1_clear`, neither is the
    /// F-1 cap. `None` (the default) is bitwise unchanged.
    pass_pace: Option<bool>,
    /// `(v_target_free, v_target_used)` of the latest [`Planner::update`] [m/s]
    /// (Phase 5 Amendment 2). `v_target_used` is the returned `Plan::v_target`;
    /// `v_target_free` is the same target without the Following term. Read-only
    /// telemetry: nothing in the Planner reads it.
    last_target_speeds: (f64, f64),
    /// `(v_target_free, v_target_following)` of the latest update [m/s] (Amendment 6,
    /// item 1): the target with the ordinary Following law of the perceived (or Pressure)
    /// opponent in place of the Pressure rule. Outside Pressure it is bitwise
    /// `last_target_speeds`; in Pressure, where the Following law is replaced, it is what
    /// the Following law would have given, so "held up" stays measurable. Read-only
    /// telemetry.
    last_held_up_speeds: (f64, f64),
    /// The car's own designed lateral gain table (spec, precision). When set,
    /// [`Planner::interrupt_with_settling`] bounds the settling time by its closed-loop
    /// bandwidth above the blend start speed (Amendment 2 item 3). `None` (the default) is
    /// unconstrained.
    settle_bandwidth: Option<Arc<LateralGains>>,
    /// Perceived lead-speed history for the F-1 lead deceleration (race-level regression
    /// ruling): slot 0 is the perceived Following gap, slot 1 the Pressure opponent.
    /// Deterministic ring buffers, no RNG.
    lead_history: [LeadSpeedHistory; 2],
    /// Whether ego is **not** laterally clear of each F-1 source (Amendment 9 correction): slot 0
    /// the perceived Following gap, slot 1 the Pressure opponent. Only the Driver sets it;
    /// `false` (the default) is the behaviour before Amendment 9.
    lead_overlapping: [bool; 2],
}

/// Window of the perceived lead-deceleration estimate [ticks] (0.2 s at 60 Hz).
const LEAD_ACCEL_WINDOW_TICKS: usize = 12;
/// A decelerating lead binds F-1 from this deceleration [m/s^2] (race-level regression ruling).
const F1_LEAD_DECEL_BIND_MPS2: f64 = 2.0;
/// Floor of the net closing deceleration `a_f - a_lead` in the F-1 cap [m/s^2].
const F1_NET_DECEL_FLOOR_MPS2: f64 = 0.5;

/// Ring buffer of the perceived lead speed `v + relative_speed` over the last
/// [`LEAD_ACCEL_WINDOW_TICKS`] ticks. The perceived deceleration of the lead is the drop of
/// that speed over the window, which is the ego perceived acceleration plus the derivative of
/// the relative speed. No estimate (0) until the window is full.
#[derive(Clone, Copy, Debug, Default)]
struct LeadSpeedHistory {
    v_lead: [f64; LEAD_ACCEL_WINDOW_TICKS + 1],
    head: usize,
    len: usize,
}

impl LeadSpeedHistory {
    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// Records this tick's perceived lead speed and returns the perceived lead deceleration
    /// [m/s^2], `>= 0` (a lead that does not slow down gives exactly 0).
    fn push(&mut self, v_lead: f64) -> f64 {
        let n = LEAD_ACCEL_WINDOW_TICKS + 1;
        self.v_lead[self.head] = v_lead;
        self.head = (self.head + 1) % n;
        self.len = (self.len + 1).min(n);
        if self.len < n {
            return 0.0;
        }
        // `head` now points at the oldest sample (LEAD_ACCEL_WINDOW_TICKS ticks ago).
        let oldest = self.v_lead[self.head];
        ((oldest - v_lead) / (LEAD_ACCEL_WINDOW_TICKS as f64 * SIM_DT)).max(0.0)
    }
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

    /// 以後に新規開始する [`OffsetPath`] へ付ける所有者を設定する。タグのみで、
    /// 経路の値・Planner の分岐には影響しない。
    pub fn set_target_owner(&mut self, owner: PathOwner) {
        self.target_owner = owner;
    }

    /// Sets the BlueFlag absolute speed cap [m/s] (B2 Amendment 4). `None` (default) is
    /// no cap; `Some(v)` limits `v_target` to `v` (a `min` with the existing limits;
    /// the final clamp to the speed profile still applies). The ramp of the cap belongs
    /// to the caller (the state machine).
    pub(crate) fn set_speed_cap(&mut self, cap: Option<f64>) {
        self.speed_cap = cap;
    }

    /// Sets the Pressure close-up time gap `T_close` [s] (Amendment 6, item 2). `None`
    /// (default) leaves Following unchanged; `Some(c)` replaces the Following term by the
    /// Pressure hold target (see [`pressure_hold_speed`]) with
    /// `g_close = FOLLOW_MIN_GAP_M + c * v`.
    pub(crate) fn set_pressure_hold(&mut self, time_gap: Option<f64>) {
        self.pressure_hold = time_gap;
    }

    /// Sets the Pressure opponent's gap (Amendment 5, item 2); only read while the Pressure
    /// time gap is set. In Pressure the hold rule applies in every Decision mode and takes
    /// its `v_lead` and gap from this value (the perceived `gap` when `None`).
    pub(crate) fn set_pressure_lead(&mut self, lead: Option<PerceivedGap>) {
        self.pressure_lead = lead;
    }

    /// Sets the extra gap added to `g_close` in the Pressure hold [m] (P5-2 exit setup). 0
    /// leaves the Pressure rule as it was.
    pub(crate) fn set_pressure_extra_gap(&mut self, extra: f64) {
        self.pressure_extra_gap = extra;
    }

    /// Sets whether ego is **not** laterally clear of the Following lead and of the Pressure
    /// opponent (`|dt| < sum(projected half widths) + s_min` against the car). While true, F-1
    /// is min-composed with the responsibility-sensitive safe distance (Amendment 9
    /// correction). When the Pressure opponent is the Following gap itself, the caller passes
    /// the same value for both.
    pub(crate) fn set_lead_overlapping(&mut self, following: bool, pressure: bool) {
        self.lead_overlapping = [following, pressure];
    }

    /// Sets the pass pace (P5-2): `Some(f1_clear)` frees the speed from the Following law of
    /// the perceived gap (the car being passed) and, with `f1_clear`, from its F-1 cap.
    pub(crate) fn set_pass_pace(&mut self, pace: Option<bool>) {
        self.pass_pace = pace;
    }

    /// `(v_target_free, v_target_following)` of the latest `update` [m/s] (Amendment 6,
    /// item 1): `v_target_following` is the target the ordinary Following law would give
    /// (the used target outside Pressure, bitwise; in Pressure the counterfactual with the
    /// Pressure opponent's gap and the Decision target gap). The Following term "binds"
    /// when it is below the free target. `(0, 0)` before the first update.
    pub fn held_up_speeds(&self) -> (f64, f64) {
        self.last_held_up_speeds
    }

    /// `(v_target_free, v_target_used)` of the latest `update` [m/s] (Phase 5 Amendment
    /// 2). `v_target_used` is the actual `Plan::v_target`; `v_target_free` is the target
    /// that every term except the Following gap term would give (the same braking
    /// horizon, pace, corner margin, F-1, Avoidance and speed-cap terms). Always
    /// `v_target_free >= v_target_used`. `(0, 0)` before the first update.
    pub fn target_speeds(&self) -> (f64, f64) {
        self.last_target_speeds
    }

    /// 現在の横経路とその所有者（なければ `None`）。
    pub fn lateral_path(&self) -> Option<(PathOwner, LateralPath)> {
        self.lateral.map(|p| (self.owner, p))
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

    /// 1 tick 分の [`Plan`] を作る。順序（横位置 → 目標速度 → 先読み距離）を変えないこと。
    ///
    /// `gap` は [`crate::Perception::update`] が返す前走車との認知された関係
    /// （TASK-3-8）。`Following` のときだけ `v_target` の下方クランプに使う——
    /// `t_target` はここでは一切調整しない（Scope 契約どおり）。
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
        gap: Option<PerceivedGap>,
        target_offset: f64,
        own_aero_wake: AeroWake,
    ) -> Plan {
        let s = track.wrap_s(perceived.s);
        let t_ref = trajectory.t_at(s);

        // --- 0. オフセット状態遷移（TASK-4-4 A-3。横位置ブロックの前）---
        // `Offset` 経路の分岐は従来と逐語で同じ。R5B settling は完了するまで目標変化を
        // 無視し（遷移中と同じ）、完了したら等価な定数オフセットの完了済み経路として
        // 既存の完了済み経路規則に従う。
        if !self.initialised {
            let e0 = perceived.t - t_ref;
            self.lateral = if e0.abs() > E_CAPTURE_MIN_M {
                Some(LateralPath::Offset(start_offset_path(
                    s,
                    e0,
                    target_offset,
                    perceived.speed.max(0.0),
                    model.reaction_time,
                    envelope,
                )))
            } else if target_offset != 0.0 {
                Some(LateralPath::Offset(start_offset_path(
                    s,
                    0.0,
                    target_offset,
                    perceived.speed.max(0.0),
                    model.reaction_time,
                    envelope,
                )))
            } else {
                None
            };
            self.owner = self.target_owner;
        } else {
            if let Some(LateralPath::Settling(sp)) = self.lateral {
                if sp.is_complete(track, s) {
                    self.lateral = Some(LateralPath::Offset(sp.hold_path()));
                }
            }
            match self.lateral {
                Some(LateralPath::Offset(p)) if p.is_complete(track, s) => {
                    if p.target == 0.0 && target_offset == 0.0 {
                        self.lateral = None;
                    } else if target_offset != p.target {
                        self.lateral = Some(LateralPath::Offset(start_offset_path(
                            s,
                            p.target,
                            target_offset,
                            perceived.speed.max(0.0),
                            model.reaction_time,
                            envelope,
                        )));
                        self.owner = self.target_owner;
                    }
                    // それ以外: 保持する（オフセット p.target を保持）。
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
                        )));
                        self.owner = self.target_owner;
                    }
                }
            }
        }

        // --- 1. 横位置 ---
        // Phase 2 は w_reference が支配的（他は 0 に漸近）。合成点は先に作っておく。
        let w_sum = (intent.w_reference + intent.w_defensive + intent.w_overtake).max(1e-9);
        let t_blend = match &self.lateral {
            None => {
                (intent.w_reference * t_ref
                    + intent.w_defensive * t_ref
                    + intent.w_overtake * t_ref)
                    / w_sum
            }
            Some(p) => {
                let t_path = t_ref + p.dt(track, s);
                (intent.w_reference * t_path
                    + intent.w_defensive * t_path
                    + intent.w_overtake * t_path)
                    / w_sum
            }
        };
        // 最終クランプ（唯一の出口）。防御は white、それ以外は limits（縁石可）。
        let clamped = if intent.mode == DriverMode::Defending {
            corridor.clamp_white(s, t_blend)
        } else {
            corridor.clamp_limits(s, t_blend)
        };
        if !self.initialised {
            self.t_target = clamped;
            self.initialised = true;
        }
        // 平滑化して C1 性を保つ。平滑化の過渡がクランプ域を出ないよう、同じクランプで
        // もう一度囲う（クランプ関数は域内では冪等なので「唯一の出口」を壊さない）。
        let smoothed = approach_exponential(self.t_target, clamped, TAU_T_TARGET, SIM_DT);
        let t_target = if intent.mode == DriverMode::Defending {
            corridor.clamp_white(s, smoothed)
        } else {
            corridor.clamp_limits(s, smoothed)
        };
        self.t_target = t_target;

        // --- 2. 目標速度 ---
        let v = perceived.speed.max(0.0);
        let v_cap = speed_profile.v_at(s); // 物理限界。T-AI-04 の上限。
                                           // TASK-2-5: `v_cap` は車軸荷重移動込みで物理的に正しい。残すのはドライバー
                                           // モデル由来のマージンだけ（低スキルほど大きい・曲率で重み付けはしない）。
        let corner_margin = corner_margin(model);

        // 先読み区間で後退パスを局所再現。ブレーキングポイントは「探さず」に導く。
        // PDC-6: 計画減速度は地点ごとの摩擦楕円の残り（[`plan_brake_decel`]）。
        // 走査中は「走査済み区間の最小値」を使う — 区間平均減速度の保守的な下界であり、
        // `reachable` が進入速度の妥当な上界であり続ける。
        let skill = lerp(0.80, 1.00, model.braking_skill.clamp(0.0, 1.0));
        // 先読み区間長は直線制動（κ = 0）能力で決める（有限に保つため）。
        let a_ref = (deliverable_brake_decel(envelope, v, 0.0, model.braking_skill, 1.0) * skill)
            .max(A_BRAKE_FLOOR);
        let horizon = clamp(
            v * v / (2.0 * a_ref) + LOOKAHEAD_MARGIN_M,
            HORIZON_STEP_M,
            H_MAX,
        );

        let mut v_horizon = v_cap;
        let mut a_min = a_ref;
        let mut d = HORIZON_STEP_M;
        while d <= horizon {
            let s_i = track.wrap_s(s + d);
            let ds_i = track.signed_delta_s(s, s_i).abs().max(d);
            // TASK-4-4 A-4（是正 7）: `Some` のときだけオフセット経路の曲率・速度上限を
            // 使う。`None` は既存の式を逐語で使う（ビット不変）。
            let (v_i, kappa_i) = match &self.lateral {
                Some(p) => {
                    let v_prof_i = speed_profile.v_at(s_i);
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
                None => (speed_profile.v_at(s_i), trajectory.curvature_at(s_i)),
            };
            let a_i = (deliverable_brake_decel(envelope, v_i, kappa_i, model.braking_skill, 1.0)
                * skill)
                .max(A_BRAKE_FLOOR);
            if a_i < a_min {
                a_min = a_i;
            }
            let reachable = (v_i * v_i + 2.0 * a_min * ds_i).sqrt();
            if reachable < v_horizon {
                v_horizon = reachable;
            }
            d += HORIZON_STEP_M;
        }

        let pace_scale = pace_scale(model, confidence);
        let v_pace = v_cap * pace_scale;

        let mut v_target = v_cap.min(v_cap * corner_margin).min(v_horizon).min(v_pace);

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
                v_target = v_target.min(v_path_lat);
            }
        }

        // --- Following: 車間維持のための下方修正のみ（t_target には触れない）---
        //
        // 比例制御則: 目標車間 `desired_gap_m`（`DriverModel` から創発した車間時間 +
        // 車体 1 台ぶんの床）に対する誤差を前走車速度へ加算する。誤差が大きく負
        // （詰まりすぎ）なら前走車速度を大きく下回らせる——合流の瞬間に強く
        // 減速させることが合流時の接触回避に必要（TASK-3-8 実測: 前走車速度未満
        // へ絶対に落とさない安全車間速度モデルだけでは合流時の接触が先に起き
        // T-CORE-GRID-B1 のコリドー逸脱を止められなかった）。
        //
        // **ただし無条件にこの比例則へ従うと 24 台実走で「車間が車体 1 台ぶんより
        // 開いているのに前走車速度未満まで落ち、前走車自身も同じ理由で減速して
        // 二度と速度が回復しない」連鎖デッドロックを起こした**（TASK-3-8 実測）。
        // 実際に衝突が差し迫っている（`gap_s <= FOLLOW_MIN_GAP_M`）ときだけ前走車
        // 速度未満を許し、それ以外（まだ車体 1 台ぶんの余裕がある）は前走車速度を
        // 下回らせない——先頭車（前走車を持たない車）は本ブロックの対象外なので
        // 通常どおり加速し続け、その動きが「前走車速度」として後続へ伝播すること
        // で行列全体が自然に動き出す（実車の渋滞解消と同じ機構）。
        // `v_free` mirrors every `v_target` term except this Following one (Phase 5
        // Amendment 2: read-only, never feeds back into `v_target`).
        let mut v_free = v_target;
        // `v_cf`: the same target with the ordinary Following law (Amendment 6, item 1).
        // Outside Pressure it is `v_target` itself (every later `min` is applied to both).
        let mut v_cf = v_target;
        // Pressure (Amendment 6, item 2; Amendment 5): in every mode the Following term is
        // replaced by the hold target of the latched opponent; the F-1 kinematic cap below
        // keeps the stopping guarantee.
        let pressure_lead = self.pressure_hold.and(self.pressure_lead.or(gap));
        let following_law = |g: PerceivedGap| {
            let desired_gap_m = FOLLOW_MIN_GAP_M + intent.target_gap * v;
            let gap_error = g.gap_s - desired_gap_m;
            let v_lead = (v + g.relative_speed).max(0.0);
            let v_follow_raw = (v_lead + FOLLOW_GAP_GAIN * gap_error).max(0.0);
            if g.gap_s > FOLLOW_MIN_GAP_M {
                v_follow_raw.max(v_lead)
            } else {
                v_follow_raw
            }
        };
        if let (Some(c), Some(g)) = (self.pressure_hold, pressure_lead) {
            let v_lead = (v + g.relative_speed).max(0.0);
            v_target = v_target.min(pressure_hold_speed(
                v_lead,
                g.gap_s,
                c,
                v,
                self.pressure_extra_gap,
            ));
            v_cf = v_cf.min(following_law(g));
        } else {
            if matches!(intent.mode, DriverMode::Following | DriverMode::Avoiding) {
                if let Some(g) = gap {
                    // Pass pace (P5-2): the car being passed is not followed.
                    if self.pass_pace.is_none() {
                        v_target = v_target.min(following_law(g));
                    }
                }
            }
            v_cf = v_target;
        }

        // --- F-1: 運動学的安全速度上限（TASK-4-7c Architect 裁定・Step 1‴）---
        //
        // 直上の Following ブロックは車間距離だけを見た比例則で、前走車との接近速度を
        // 考慮しない。前走車が自分より強く／早く減速したとき、後続車が「まだ車体1台分の
        // 車間がある」と判断したまま反応せず、後で同じ減速度でしか追いつけない
        // （F-4-7-12・機構 M-A、TASK-4-7c D-7 で確認：30件中21件がこの機構）。
        //
        // ここでは mode に関わらず（FreeAir・Following・Avoiding のいずれでも）、
        // 「今の相対速度のまま `tau_f` だけ遅れて自分の制動能力 `a_f` で減速を始めても
        // 前走車の速度 `v_lead` を下回る前に間合いを使い切らないか」を運動学的に検算し、
        // 満たせない場合だけ `v_target` を上から絞る。decision.rs の mode 遷移・
        // `MIN_DWELL_TICKS`・`engagement` は変えない（Decision 側の判断はそのまま）。
        // Pressure では Pressure の相手（`pressure_lead`）に対しても検算する（Amendment 5, 6）。
        // Pass pace (P5-2): while laterally clear of the car being passed, its F-1 cap is dropped.
        let gap_f1 = if self.pass_pace == Some(true) {
            None
        } else {
            gap
        };
        // Perceived lead deceleration per source (race-level regression ruling): updated every
        // tick, cleared while the source is absent.
        let mut a_leads = [0.0_f64; 2];
        for (k, src) in [gap_f1, pressure_lead].into_iter().enumerate() {
            match src {
                Some(g) => a_leads[k] = self.lead_history[k].push((v + g.relative_speed).max(0.0)),
                None => self.lead_history[k].clear(),
            }
        }
        if gap_f1.is_some() || pressure_lead.is_some() {
            let preview_delay_s = (model.reaction_time / SIM_DT).ceil() * SIM_DT;
            let a_f = crate::decision::plan_brake_accel_with_wake(
                envelope,
                v,
                trajectory.curvature_at(s),
                model.braking_skill,
                own_aero_wake,
            )
            .max(A_BRAKE_FLOOR);
            let tau_f = preview_delay_s + 0.5 / crate::decision::PEDAL_RATE_MIN_PER_S;
            for (k, (g, a_lead)) in [gap_f1, pressure_lead].into_iter().zip(a_leads).enumerate() {
                let Some(g) = g else { continue };
                // Responsibility-sensitive safe distance (Amendment 9 correction): while ego is
                // not laterally clear of this lead, ego's reaction-lagged stopping distance must
                // fit in the lead's stopping distance plus the gap, in every section.
                if self.lead_overlapping[k] {
                    let v_rss = rss_safe_speed_cap(v, g.gap_s, g.relative_speed, tau_f, a_f);
                    v_target = v_target.min(v_rss);
                    v_cf = v_cf.min(v_rss);
                    v_free = v_free.min(v_rss);
                }
                // F-1 is a stopping guarantee, not a speed target: it binds only when ego is
                // closing, the gap is already inside the guarantee zone, or the lead is
                // braking hard (`docs/controller-throttle-law.md`, Change 2; race-level
                // regression ruling in `docs/lateral-controller-redesign.md`).
                if !f1_binds(v, g.gap_s, g.relative_speed, tau_f, a_lead) {
                    continue;
                }
                let v_f1 = f1_kinematic_v_cap(v, g.gap_s, g.relative_speed, tau_f, a_f, a_lead);
                v_target = v_target.min(v_f1);
                v_cf = v_cf.min(v_f1);
                v_free = v_free.min(v_f1);
            }
        }

        if let Some(req) = intent.avoidance {
            if let Some(vc) = req.v_cap {
                v_target = v_target.min(vc);
                v_cf = v_cf.min(vc);
                v_free = v_free.min(vc);
            }
        }

        // BlueFlag speed cap (B2 Amendment 4): an absolute speed. `None` does nothing
        // (no-signal stays bitwise).
        if let Some(cap) = self.speed_cap {
            v_target = v_target.min(cap);
            v_cf = v_cf.min(cap);
            v_free = v_free.min(cap);
        }

        v_target = clamp(v_target, 0.0, v_cap); // ★構造的保証・省略禁止（T-AI-04）。
        v_cf = clamp(v_cf, 0.0, v_cap);
        v_free = clamp(v_free, 0.0, v_cap);
        self.last_target_speeds = (v_free, v_target);
        self.last_held_up_speeds = (v_free, v_cf);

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
        let offset = self.lateral.map(|p| {
            let aim_t_raw = trajectory.t_at(aim_s) + p.dt(track, aim_s);
            let aim_t = if intent.mode == DriverMode::Defending {
                corridor.clamp_white(aim_s, aim_t_raw)
            } else {
                corridor.clamp_limits(aim_s, aim_t_raw)
            };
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
        }
    }
}

/// Pressure hold half-width above `g_close` [m] (Amendment 6): the hold acts only when
/// the centre gap is at most `g_close + PRESSURE_HOLD_BAND_M`.
const PRESSURE_HOLD_BAND_M: f64 = 5.0;

/// Pressure longitudinal hold target (Amendment 6, item 2): `v_lead + FOLLOW_GAP_GAIN *
/// (gap - g_close)` when `gap <= g_close + PRESSURE_HOLD_BAND_M` (inclusive), `+inf`
/// otherwise, with `g_close = FOLLOW_MIN_GAP_M + time_gap * v`.
fn pressure_hold_speed(v_lead: f64, gap_s: f64, time_gap: f64, v: f64, extra_gap: f64) -> f64 {
    let g_close = FOLLOW_MIN_GAP_M + time_gap * v.max(0.0) + extra_gap;
    if gap_s <= g_close + PRESSURE_HOLD_BAND_M {
        v_lead + FOLLOW_GAP_GAIN * (gap_s - g_close)
    } else {
        f64::INFINITY
    }
}

/// F-1（TASK-4-7c Architect 裁定・Step 1‴）の運動学的安全速度上限そのもの。
///
/// 「今の相対速度のまま `tau_f` だけ遅れて減速度 `a_f` で制動を始めても、
/// 前走車速度 `v_lead` を下回る前に間合い `gap_s − FOLLOW_MIN_GAP_M` を
/// 使い切らないか」を表す `v_kin`。`gap_s ≥ FOLLOW_MIN_GAP_M` かつ `v ≤ v_lead`
/// （追従が定常）なら `v_kin ≥ v_lead` になる（I-1・`t_f1_u1_...` で検証）。
///
/// 前走車の知覚減速度 `a_lead`（>= 0 [m/s^2]、直近 0.2 s の知覚速度履歴）を織り込む:
/// `v_cap^2 = v_lead^2 + 2 max(a_f - a_lead, 0.5) g_eff`。前走車が自車と同じだけ強く
/// 減速するなら、自車は前走車より速いままではいられない。`a_lead = 0`（前走車が減速
/// しない）では従来式とビット一致（`a_f >= A_BRAKE_FLOOR > 0.5`）。
fn f1_kinematic_v_cap(
    v: f64,
    gap_s: f64,
    relative_speed: f64,
    tau_f: f64,
    a_f: f64,
    a_lead: f64,
) -> f64 {
    let v_lead = (v + relative_speed).max(0.0);
    let g_eff = gap_s - FOLLOW_MIN_GAP_M - (v - v_lead).max(0.0) * tau_f;
    let a_net = (a_f - a_lead).max(F1_NET_DECEL_FLOOR_MPS2);
    (v_lead * v_lead + 2.0 * a_net * g_eff.max(0.0)).sqrt()
}

/// Responsibility-sensitive longitudinal safe-distance cap (Amendment 9 correction):
/// `v_cap^2 = v_lead^2 + 2 a_f (gap - FOLLOW_MIN_GAP_M - v tau_f)`, the bracket clamped at 0.
/// It holds when the lead brakes at `a_f` while ego reacts `tau_f` later. Applied only while
/// ego is not laterally clear of the lead, min-composed with the existing F-1.
fn rss_safe_speed_cap(v: f64, gap_s: f64, relative_speed: f64, tau_f: f64, a_f: f64) -> f64 {
    let v_lead = (v + relative_speed).max(0.0);
    let room = (gap_s - FOLLOW_MIN_GAP_M - v.max(0.0) * tau_f).max(0.0);
    (v_lead * v_lead + 2.0 * a_f * room).sqrt()
}

/// F-1 の保証域の外側余白 [m]（`docs/controller-throttle-law.md`、固定工学値）。
const F1_GUARANTEE_MARGIN_M: f64 = 5.0;

/// F-1 の cap が `v_target` を制限してよいか。接近中（`v > v_lead`）か、間合いが
/// `FOLLOW_MIN_GAP_M + (v − v_lead)⁺·tau_f + 5 m` 以内のときだけ true。
/// それ以外（ego が前走車より遅い/同速で十分離れている）は F-1 は速度目標にならない。
/// 加えて前走車が `F1_LEAD_DECEL_BIND_MPS2` 以上で減速している（知覚）ときも true。
fn f1_binds(v: f64, gap_s: f64, relative_speed: f64, tau_f: f64, a_lead: f64) -> bool {
    let v_lead = (v + relative_speed).max(0.0);
    let closing = (v - v_lead).max(0.0);
    v > v_lead
        || gap_s <= FOLLOW_MIN_GAP_M + closing * tau_f + F1_GUARANTEE_MARGIN_M
        || a_lead >= F1_LEAD_DECEL_BIND_MPS2
}

#[cfg(test)]
mod f1_unit_tests {
    use super::*;
    use sim_vehicle::VehicleParams;

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    /// U-1（TASK-4-7c Step 2）: `gap_s >= FOLLOW_MIN_GAP_M` かつ `v <= v_lead`
    /// （追従が定常）なら `v_kin >= v_lead`——F-1 は定常追従を絞らない（I-1）。
    #[test]
    fn t_f1_u1_steady_following_never_capped_below_lead_speed() {
        for v in [0.0, 10.0, 30.0, 51.96, 70.0] {
            for rel in [0.0, 0.5, 5.0, 20.0] {
                // relative_speed >= 0 なので v_lead = v + rel >= v（定常/開いていく間合い）。
                for gap_s in [FOLLOW_MIN_GAP_M, FOLLOW_MIN_GAP_M + 1.0, 20.0, 100.0, 500.0] {
                    for a_f in [1.0, 5.0, 12.0] {
                        for tau_f in [0.2, 0.4, 0.83] {
                            let v_lead = v + rel;
                            let v_kin = f1_kinematic_v_cap(v, gap_s, rel, tau_f, a_f, 0.0);
                            assert!(
                                v_kin >= v_lead - 1e-9,
                                "v={v} rel={rel} gap_s={gap_s} a_f={a_f} tau_f={tau_f}: \
                                 v_kin={v_kin} < v_lead={v_lead}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// U-3′（TASK-4-7c Step 2 監査・裁定 2）: 正典 60606 相当の数値
    /// （v=51.96, v_lead=40.05, gap_s=38.30）で F-1 が `v_target` を絞ること
    /// （`v_kin < v`）を確認する。`a_f`・`tau_f` は手で選んだ代表値ではなく、
    /// F-1 が実際に使う式（`plan_brake_accel` と `preview_delay_s` の式）から
    /// 導出する——U-3 の「妥当域での検算」から「F-1 の実式での検算」へ強化した。
    #[test]
    fn t_f1_u3_canonical_60606_regression_is_capped() {
        let params = VehicleParams::from_json_str(SPEC_JSON)
            .expect("gt_proto_a.spec.json loads and validates");
        let envelope = PerformanceEnvelope::from_params(&params);

        let v = 51.96_f64;
        let v_lead = 40.05_f64;
        let relative_speed = v_lead - v; // < 0（前走車の方が遅い）
        let gap_s = 38.30_f64;
        let braking_skill = 0.5_f64;
        let reaction_time = 0.25_f64;

        // F-1 が実際に使う式そのもの（curvature=0.0・直線）。
        let a_f =
            crate::decision::plan_brake_accel(&envelope, v, 0.0, braking_skill).max(A_BRAKE_FLOOR);
        let preview_delay_s = (reaction_time / SIM_DT).ceil() * SIM_DT;
        let tau_f = preview_delay_s + 0.5 / crate::decision::PEDAL_RATE_MIN_PER_S;

        let v_kin = f1_kinematic_v_cap(v, gap_s, relative_speed, tau_f, a_f, 0.0);
        assert!(
            v_kin < v,
            "F-1 should cap v_target below v={v} for the canonical 60606-like closing \
             case, got v_kin={v_kin} (a_f={a_f} tau_f={tau_f})"
        );
    }

    /// U-3′（Planner::update を直接叩く回帰試験・TASK-4-7c Step 2 監査・裁定 2）:
    /// 正典 60606 相当の `gap`（`gap_s=38.30`, `relative_speed=40.05-51.96`）を、
    /// **`mode=FreeAir`**（M-A の実際の失敗モード——`Following` の車間比例則がまだ
    /// 効かない段階）で渡すと `Plan::v_target < v` になることを確認する。
    /// `mode=Following` で試すと Following ブロック自身の車間比例則だけで
    /// `v_target` が絞られてしまい F-1 を素通りする（手動確認で発覚——最初の版の
    /// 誤り）ため、M-A を実際に再現する `FreeAir` で確認する。
    /// **F-1 のブロックを一時的に外すと本試験が赤になることを手動で確認済み**
    /// （外した状態は commit していない。TODO「## TASK-4-7c Step 2 監査対応
    /// 完了報告」に記録）——実効の回帰防壁は、この試験に加えて正典の B2 ゲート
    /// （`#[ignore]`、`crates/sim-core/tests/grid_spawn.rs`）である。
    #[test]
    fn t_f1_u3_planner_update_caps_v_target_for_canonical_60606_gap() {
        use crate::decision::{DriverIntent, DriverMode};
        use crate::model::DriverModel;
        use crate::perception::{PerceivedGap, PerceivedSelf};
        use sim_math::Rng;
        use sim_track::load_track;

        let track_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        let track = load_track(track_path).expect("bundled circuit loads and validates");
        let params = VehicleParams::from_json_str(SPEC_JSON)
            .expect("gt_proto_a.spec.json loads and validates");
        let half_w = 0.5 * params.dimensions.width;
        let corridor = Corridor::from_track(&track, 2.0, half_w, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);

        let v = 51.96_f64;
        let v_lead = 40.05_f64;
        let gap = PerceivedGap {
            gap_s: 38.30,
            relative_speed: v_lead - v,
        };
        let model = DriverModel {
            reaction_time: 0.25,
            braking_skill: 0.5,
            ..DriverModel::balanced()
        };
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.4,
            engagement: 1.0,
            risk_budget: 0.5,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            avoidance: None,
        };
        let perceived = PerceivedSelf {
            s: 0.0,
            t: 0.0,
            speed: v,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let mut planner = Planner::new();
        let plan = planner.update(
            &intent,
            &perceived,
            &trajectory,
            &corridor,
            &speed_profile,
            &track,
            &envelope,
            &model,
            0.7,
            Some(gap),
            0.0,
            AeroWake::NEUTRAL,
        );
        let _ = Rng::from_seed(0); // 本試験は RNG を使わない（F-1 は決定的）。
        assert!(
            plan.v_target < v,
            "Planner::update should cap v_target below v={v} for the canonical \
             60606-like gap, got v_target={}",
            plan.v_target
        );
    }

    /// 契約 Change 2: F-1 は接近中、または保証域（`6 + (v−v_lead)⁺·tau_f + 5` m）以内のときだけ binding。
    #[test]
    fn t_f1_binds_only_when_closing_or_inside_the_guarantee_zone() {
        let tau_f = 0.4;
        // 接近中（v > v_lead）は距離によらず binding。
        assert!(f1_binds(50.0, 200.0, -3.0, tau_f, 0.0));
        assert!(f1_binds(50.0, 40.0, -0.01, tau_f, 0.0));
        // 同速/離れていく: 11 m 超なら binding しない（旧 F-1 は 35〜40 m で車間を律速していた）。
        assert!(!f1_binds(50.0, 11.5, 0.0, tau_f, 0.0));
        assert!(!f1_binds(50.0, 38.0, 2.0, tau_f, 0.0));
        assert!(!f1_binds(30.0, 100.0, 5.0, tau_f, 0.0));
        // 保証域（ego が遅い/同速でも gap ≤ 6 + 5 = 11 m）は binding。境界を含む。
        assert!(f1_binds(50.0, 11.0, 0.0, tau_f, 0.0));
        assert!(f1_binds(50.0, 8.0, 3.0, tau_f, 0.0));
        assert!(f1_binds(50.0, FOLLOW_MIN_GAP_M, 4.0, tau_f, 0.0));
    }

    /// 陰性: binding する/しないにかかわらず式 `f1_kinematic_v_cap` は不変
    /// （接近中の cap は従来どおり v を下回れる）。
    #[test]
    fn t_f1_formula_unchanged_and_still_guarantees_when_closing() {
        // v=50, 前走 40, gap 38.3: binds かつ cap < v（正典 60606 型の接近）。
        let (v, rel, gap, tau_f, a_f) = (50.0, -10.0, 38.3, 0.4, 5.0);
        assert!(f1_binds(v, gap, rel, tau_f, 0.0));
        let g_eff = gap - FOLLOW_MIN_GAP_M - 10.0 * tau_f;
        let expect = (40.0_f64 * 40.0 + 2.0 * a_f * g_eff).sqrt();
        assert_eq!(f1_kinematic_v_cap(v, gap, rel, tau_f, a_f, 0.0), expect);
        assert!(expect < v);
    }
    /// Race-level regression ruling: with the lead braking as hard as ego can (`a_lead =
    /// a_f`) at matched speed, the cap is `sqrt(v_lead^2 + 2 * 0.5 * g_eff)`, i.e. about
    /// `v_lead`; the floor `0.5` keeps it from collapsing below `v_lead`.
    #[test]
    fn t_f1_cap_with_lead_braking_at_a_f_is_about_v_lead() {
        let (v, rel, gap, tau_f, a_f) = (50.0, 0.0, 31.0, 0.4, 12.0);
        let cap = f1_kinematic_v_cap(v, gap, rel, tau_f, a_f, a_f);
        let g_eff = gap - FOLLOW_MIN_GAP_M;
        assert_eq!(cap, (v * v + 2.0 * F1_NET_DECEL_FLOOR_MPS2 * g_eff).sqrt());
        assert!(cap >= v && cap < v + 0.3, "cap={cap}");
        // A lead braking harder than ego can brake gives the same floor, not less.
        assert_eq!(f1_kinematic_v_cap(v, gap, rel, tau_f, a_f, 2.0 * a_f), cap);
        // Without the lead deceleration the cap is far above the lead speed (the failure).
        assert!(f1_kinematic_v_cap(v, gap, rel, tau_f, a_f, 0.0) > v + 5.0);
        // A milder lead deceleration lies in between (monotone in a_lead).
        let mid = f1_kinematic_v_cap(v, gap, rel, tau_f, a_f, 6.0);
        assert!(mid > cap && mid < f1_kinematic_v_cap(v, gap, rel, tau_f, a_f, 0.0));
    }

    /// A lead that does not decelerate leaves the formula exactly as it was.
    #[test]
    fn t_f1_cap_with_constant_lead_is_bitwise_the_previous_formula() {
        for v in [10.0_f64, 30.0, 51.96] {
            for rel in [-8.0_f64, -1.0, 0.0, 3.0] {
                for gap in [7.0_f64, 20.0, 38.3, 120.0] {
                    for a_f in [A_BRAKE_FLOOR, 5.0, 17.0] {
                        let v_lead = (v + rel).max(0.0);
                        let g_eff = gap - FOLLOW_MIN_GAP_M - (v - v_lead).max(0.0) * 0.4;
                        let old = (v_lead * v_lead + 2.0 * a_f * g_eff.max(0.0)).sqrt();
                        assert_eq!(f1_kinematic_v_cap(v, gap, rel, 0.4, a_f, 0.0), old);
                    }
                }
            }
        }
    }

    /// The lead deceleration of `>= 2 m/s^2` binds F-1 although ego is neither closing nor
    /// near; just below 2 does not.
    #[test]
    fn t_f1_binds_when_lead_decelerates_at_least_2() {
        let tau_f = 0.4;
        assert!(!f1_binds(50.0, 31.0, 0.0, tau_f, 0.0));
        assert!(!f1_binds(50.0, 31.0, 0.0, tau_f, 1.99));
        assert!(f1_binds(50.0, 31.0, 0.0, tau_f, 2.0));
        assert!(f1_binds(50.0, 100.0, 3.0, tau_f, 8.0));
    }

    /// The history estimates the perceived lead deceleration over exactly 0.2 s and is
    /// zero for a lead that holds or gains speed, before the window is full, and after a clear.
    #[test]
    fn t_lead_speed_history_estimates_deceleration_over_0_2_s() {
        let mut h = LeadSpeedHistory::default();
        let a = 7.5;
        let mut last = 0.0;
        for k in 0..40 {
            let v_lead = 50.0 - a * k as f64 * SIM_DT;
            last = h.push(v_lead);
            if k < LEAD_ACCEL_WINDOW_TICKS {
                assert_eq!(last, 0.0, "k={k}: no estimate before the window is full");
            }
        }
        assert!((last - a).abs() < 1e-9, "estimated {last}");
        h.clear();
        assert_eq!(h.push(10.0), 0.0);
        let mut h = LeadSpeedHistory::default();
        for k in 0..40 {
            assert_eq!(h.push(40.0 + 3.0 * k as f64 * SIM_DT), 0.0);
        }
        let mut h = LeadSpeedHistory::default();
        for _ in 0..40 {
            assert_eq!(h.push(33.3), 0.0);
        }
        assert!((LEAD_ACCEL_WINDOW_TICKS as f64 * SIM_DT - 0.2).abs() < 1e-12);
    }

    /// Planner level: at matched speed and a 31 m gap, a lead braking at ego's own maximum
    /// brake deceleration holds `v_target` at about `v_lead`, while the same state with a
    /// lead that holds its speed is unconstrained by F-1.
    #[test]
    fn t_f1_planner_lead_braking_at_matched_speed_caps_v_target() {
        use crate::decision::{DriverIntent, DriverMode};
        use crate::model::DriverModel;
        use crate::perception::{PerceivedGap, PerceivedSelf};
        use sim_track::load_track;

        let track_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        let track = load_track(track_path).expect("bundled circuit loads and validates");
        let params = VehicleParams::from_json_str(SPEC_JSON)
            .expect("gt_proto_a.spec.json loads and validates");
        let half_w = 0.5 * params.dimensions.width;
        let corridor = Corridor::from_track(&track, 2.0, half_w, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        let model = DriverModel {
            reaction_time: 0.25,
            braking_skill: 0.5,
            ..DriverModel::balanced()
        };
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.4,
            engagement: 1.0,
            risk_budget: 0.5,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            avoidance: None,
        };
        let v0 = 40.0_f64;
        let run = |s: f64, a_brake: f64| -> (f64, f64) {
            let mut planner = Planner::new();
            let mut out = (0.0, 0.0);
            for k in 0..30 {
                let v = (v0 - a_brake * k as f64 * SIM_DT).max(0.0);
                let perceived = PerceivedSelf {
                    s,
                    t: 0.0,
                    speed: v,
                    within_limits: true,
                    ..PerceivedSelf::zeroed()
                };
                let plan = planner.update(
                    &intent,
                    &perceived,
                    &trajectory,
                    &corridor,
                    &speed_profile,
                    &track,
                    &envelope,
                    &model,
                    0.7,
                    Some(PerceivedGap {
                        gap_s: 31.0,
                        relative_speed: 0.0,
                    }),
                    0.0,
                    AeroWake::NEUTRAL,
                );
                out = (v, plan.v_target);
            }
            out
        };
        // The point on the track where the profile leaves the most room above v0.
        let s_star = (0..400)
            .map(|i| i as f64 * 10.0)
            .max_by(|a, b| {
                run(*a, 0.0)
                    .1
                    .partial_cmp(&run(*b, 0.0).1)
                    .expect("finite targets")
            })
            .expect("non-empty scan");
        let (v_hold, t_hold) = run(s_star, 0.0);
        assert!(
            t_hold > v_hold + 2.0,
            "free target {t_hold} vs speed {v_hold}: no room"
        );
        let a_f = crate::decision::plan_brake_accel(&envelope, v0, 0.0, model.braking_skill)
            .max(A_BRAKE_FLOOR);
        let (v_brk, t_brk) = run(s_star, a_f);
        // The cap is sqrt(v^2 + 2 * 0.5 * 25) = about v + 0.3 (v_lead == v, matched speed).
        assert!(
            t_brk <= v_brk + 0.5,
            "lead braking at a_f: v_target {t_brk} should be about v_lead {v_brk}"
        );
    }

    fn rss_world() -> (sim_track::Track, Trajectory) {
        let track_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        let track = sim_track::load_track(track_path).expect("bundled circuit loads and validates");
        let params = VehicleParams::from_json_str(SPEC_JSON)
            .expect("gt_proto_a.spec.json loads and validates");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        (track, trajectory)
    }

    /// Amendment 9 correction: at equal speeds the safe-distance cap binds only when
    /// `gap < FOLLOW_MIN_GAP_M + v tau_f`, and never at a large gap.
    #[test]
    fn t_rss_cap_equal_speeds_binds_only_inside_min_gap_plus_v_tau() {
        let (v, tau_f, a_f) = (40.0_f64, 0.5, 8.0);
        let threshold = FOLLOW_MIN_GAP_M + v * tau_f;
        // Inside: the bracket is clamped at 0, so the cap is exactly the lead speed.
        assert!(rss_safe_speed_cap(v, threshold - 1.0, 0.0, tau_f, a_f) <= v + 1e-9);
        assert!(rss_safe_speed_cap(v, 0.0, 0.0, tau_f, a_f) <= v + 1e-9);
        // Just beyond the threshold the cap rises above the lead speed.
        assert!(rss_safe_speed_cap(v, threshold + 1.0, 0.0, tau_f, a_f) > v);
        // Large gap: far above any plausible speed.
        assert!(rss_safe_speed_cap(v, 300.0, 0.0, tau_f, a_f) > v + 30.0);
    }

    /// The P5-2c case: 29.6 m/s against 22 m/s at a 22 m gap.
    #[test]
    fn t_rss_cap_p5_2c_case_matches_the_closed_form() {
        let (v, v_lead, gap, tau_f, a_f) = (29.6_f64, 22.0_f64, 22.0_f64, 0.5, 8.0);
        let cap = rss_safe_speed_cap(v, gap, v_lead - v, tau_f, a_f);
        let expect =
            (v_lead * v_lead + 2.0 * a_f * (gap - FOLLOW_MIN_GAP_M - v * tau_f).max(0.0)).sqrt();
        assert!((cap - expect).abs() < 1e-12, "{cap} vs {expect}");
        assert!(cap < v, "the cap binds against the faster follower");
        // A negative bracket clamps at 0: exactly the lead speed.
        let clamped = rss_safe_speed_cap(v, 10.0, v_lead - v, tau_f, a_f);
        assert_eq!(clamped.to_bits(), v_lead.to_bits());
    }

    /// Planner level: the cap is applied only while ego is not laterally clear; laterally
    /// clear (the default) leaves F-1 alone.
    #[test]
    fn t_rss_cap_applies_only_when_not_laterally_clear() {
        use crate::decision::{DriverIntent, DriverMode};
        use crate::model::DriverModel;
        use crate::perception::{PerceivedGap, PerceivedSelf};

        let (track, trajectory) = rss_world();
        let params = VehicleParams::from_json_str(SPEC_JSON)
            .expect("gt_proto_a.spec.json loads and validates");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let envelope = PerformanceEnvelope::from_params(&params);
        let speed_profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        let model = DriverModel {
            reaction_time: 0.25,
            braking_skill: 0.5,
            ..DriverModel::balanced()
        };
        let intent = DriverIntent {
            mode: DriverMode::FreeAir,
            target_gap: 0.4,
            engagement: 1.0,
            risk_budget: 0.5,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            avoidance: None,
        };
        let v0 = 40.0_f64;
        let run = |s: f64, overlap: (bool, bool), pressure: bool, gap: f64| -> f64 {
            let mut planner = Planner::new();
            planner.set_lead_overlapping(overlap.0, overlap.1);
            if pressure {
                planner.set_pressure_hold(Some(0.3));
            }
            let mut out = 0.0;
            for _ in 0..30 {
                let perceived = PerceivedSelf {
                    s,
                    t: 0.0,
                    speed: v0,
                    within_limits: true,
                    ..PerceivedSelf::zeroed()
                };
                let plan = planner.update(
                    &intent,
                    &perceived,
                    &trajectory,
                    &corridor,
                    &speed_profile,
                    &track,
                    &envelope,
                    &model,
                    0.7,
                    Some(PerceivedGap {
                        gap_s: gap,
                        relative_speed: 0.0,
                    }),
                    0.0,
                    AeroWake::NEUTRAL,
                );
                out = plan.v_target;
            }
            out
        };
        // A station where the free target leaves room above the lead speed.
        let s0 = (0..400)
            .map(|i| i as f64 * 10.0)
            .find(|&s| run(s, (false, false), false, 100.0) > v0 + 2.0)
            .expect("a station with room above the lead speed");
        // Close gap, matched speed: the cap binds only when not laterally clear.
        let clear = run(s0, (false, false), false, 15.0);
        let overlapping = run(s0, (true, true), false, 15.0);
        assert!(
            overlapping <= v0 + 0.5,
            "overlapping at 15 m: {overlapping} should be about v_lead {v0}"
        );
        assert!(overlapping < clear, "{overlapping} vs {clear}");
        // Pressure: the Pressure flag (slot 1) caps the same way.
        let p_over = run(s0, (true, true), true, 15.0);
        assert!(p_over <= v0 + 0.5, "{p_over}");
        // Large gap: never binds, bitwise equal to the laterally clear run.
        assert_eq!(
            run(s0, (true, true), false, 250.0).to_bits(),
            run(s0, (false, false), false, 250.0).to_bits()
        );
    }

    /// Laterally clear means `|dt| >= sum(projected half widths) + s_min` (Amendment 9).
    #[test]
    fn t_lead_laterally_clear_is_the_half_width_sum_plus_s_min() {
        use crate::engagement::lead_laterally_clear;
        use crate::perception::{NeighbourTruth, PerceivedSelf};

        let (track, trajectory) = rss_world();
        let ego = PerceivedSelf {
            s: 0.0,
            t: 0.0,
            speed: 40.0,
            within_limits: true,
            ..PerceivedSelf::zeroed()
        };
        let lead_at = |t: f64| NeighbourTruth {
            s: 30.0,
            t,
            speed: 40.0,
            id: 1,
            s_dot: 40.0,
            t_dot: 0.0,
            yaw_rel: 0.0,
            half_length: 2.5,
            half_width: 1.0,
        };
        // Both half widths 1.0 (yaw 0, so up to the trajectory heading offset), s_min 0.75:
        // the threshold is about 2.75 m.
        assert!(!lead_laterally_clear(
            &track,
            &trajectory,
            &ego,
            2.5,
            1.0,
            0.75,
            &lead_at(0.0)
        ));
        assert!(!lead_laterally_clear(
            &track,
            &trajectory,
            &ego,
            2.5,
            1.0,
            0.75,
            &lead_at(2.0)
        ));
        assert!(lead_laterally_clear(
            &track,
            &trajectory,
            &ego,
            2.5,
            1.0,
            0.75,
            &lead_at(3.5)
        ));
        assert!(lead_laterally_clear(
            &track,
            &trajectory,
            &ego,
            2.5,
            1.0,
            0.75,
            &lead_at(-3.5)
        ));
    }
}
