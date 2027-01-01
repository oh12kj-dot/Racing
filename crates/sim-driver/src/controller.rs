//! Controller 層 — 横制御（旧則 + モデルベース則のブレンド）+ 逆操舵 + 縦方向 + 変速。
//!
//! 横指令は `docs/lateral-controller-redesign.md`（Amendment 2）の速度スケジュール・ブレンド
//! `δ = (1 − w)·δ_old + w·δ_new`、`w = smoothstep(45, 55, v_stabilise)`。`δ_old` は redesign
//! 前の Pure Pursuit + ヘディング/ヨー減衰（`w = 0` ではビット同一）、`δ_new` は設計モデルの
//! 曲率フィードフォワード + 速度スケジュール LQR（`lateral_control.rs`）。コース外復帰
//! （rejoin）の間は常に旧則。
//!
//! **構造的保証（省略禁止）**: steer / throttle / brake の 3 系統はすべて
//! [`move_towards`] を通してから出力する（T-AI-02 / 受け入れ基準 11）。
//! `v_target` のクランプは [`crate::Planner`]、`t_target` のクランプは
//! [`sim_line::Corridor`] が唯一の出口。ここでは再クランプしない。
//!
//! 符号の規約（内部の road-wheel angle は **+ が左**。`ARCHITECTURE.md` §3 / §6）:
//! - トラジェクトリ曲率は左カーブが正 → `delta_ff = atan(L·κ)` は左カーブで正。
//! - 逆操舵は滑りと逆符号（`beta` + すなわちオーバーステア気味 → road angle は右=負）。
//! - 出力 [`ControlInput::steer`] は **+ が右** なので `steer = -delta_road / max_steer_angle`。

use crate::lateral_control::{LateralGains, SingleTrack, SENSE_DELAY_TICKS};
use crate::model::{DriverModel, DriverState};
use crate::perception::PerceivedSelf;
use crate::planner::Plan;
use crate::SIM_DT;
use sim_line::{HandlingMap, PerformanceEnvelope, Trajectory};
use sim_math::DetMath;
use sim_math::{approach_exponential, clamp, lerp, move_towards, saturate, smoothstep, Rng, Vec3};
use sim_track::Track;
use sim_vehicle::{AeroWake, ControlInput, VehicleParams, AIR_DENSITY};
use std::sync::Arc;

/// 逆操舵が立ち上がる車体スリップ角の基準 [rad]。`cornering_skill` でスケールする。
const BETA_LIMIT_RAD: f64 = 0.12;
/// 逆操舵ゲイン（road wheel angle [rad] / スリップ角 [rad]）。
const K_COUNTERSTEER: f64 = 0.9;
const K_COUNTERSTEER_DIVERGING: f64 = 1.6;
const COUNTERSTEER_BOOST_START_RAD: f64 = 0.15;
const COUNTERSTEER_BOOST_FULL_RAD: f64 = 0.20;
const COUNTERSTEER_BOOST_FULL_YAW_ERROR_RADPS: f64 = 0.10;
const COUNTERSTEER_BOOST_FULL_SPEED_MPS: f64 = 20.0;
/// 逆操舵デッドゾーンの smoothstep 遷移半幅 [rad]（TASK-2-4 Phase 2 step (1)）。
///
/// `beta_lim ± BETA_BLEND_RAD` で `0→1` に二次立ち上がり。閾値近傍のハードな整流
/// （`|beta| − beta_lim` のクリップ）がリミットサイクル周波数でエネルギーを注入して
/// いたので C1 の膝に置き換える。閾値より十分上では現行と漸近的に同一。
const BETA_BLEND_RAD: f64 = 0.04;
/// 逆操舵の位相進み時定数 [s]（TASK-2-4 Phase 2 step (1)）。
///
/// `beta` に `COUNTERSTEER_LEAD_TAU · r_err`（ヨーレート誤差 = 後軸ブレイクアウェイの
/// 最速指標）を足して位相を進める。1.4 Hz（`ω ≈ 8.8 rad/s`）で `atan(τω) ≈ 46°` のリード。
/// `r_err` は buildup 中 `beta` と同符号（T3 診断で実測確認）なので加算で早期立ち上げになる。
/// 微分（`beta_dot` の 1 階差分）を使わないのは決定性 / ノイズ増幅回避 / 新規 state 不要のため。
const COUNTERSTEER_LEAD_TAU: f64 = 0.12;
/// ヘディング誤差フィードバックのゲイン（road wheel angle [rad] / [rad]）。
///
/// `ARCHITECTURE.md` §6 Perception 表の「安定化（Controller の逆操舵・**ヨー減衰**）」。
/// Pure Pursuit は予見経路（`reaction_time` 遅延）に載るため、短遅延の安定化経路で
/// ヘディングとヨーレートを内側ループとして押さえないと weave する。
///
/// TASK-2-3 Part F: 運動学プラント向けの `0.55` は実物理（実タイヤの緩和 + 荷重移動で
/// 実効遅れが増える）では高速直進で `-K_HEADING·he` が共振周波数で正帰還になり、
/// ヨーレートが 1 Hz で発散した（s≈500 以降・50 m/s で観測）。`0.30` へ下げて安定化。
const K_HEADING: f64 = 0.30;
/// 余剰ヨーレート減衰のゲイン（road wheel angle [rad] / [rad/s]）。
const K_YAW_DAMP: f64 = 0.16;
/// ループゲイン速度スケジュールの基準速度 [m/s]（TASK-2-4 Phase 2 Round 3 Step C）。
///
/// 定速ループゲイン形 `S(v) = [(L + K_UNDERSTEER·v²)/v] / [(L + K_UNDERSTEER·V_REF²)/V_REF]`。
/// `K_HEADING` / `K_YAW_DAMP` は運動学的な操舵→ヨー伝達 `≈ v/(L + K_us·v²)` に対して
/// チューニングされているので、その逆数でスケールすると開ループゲインが速度によらず
/// 一定になる。`V_REF` で `S = 1`（現行値を保つ）。**T3（`S(33) ≈ 0.98`・−2%）には
/// ほぼ触れず、ヘアピン（`S(17) ≈ 1.31`・+31% のヘディング権限）で効く**（Architect 裁定 (4)）。
const GAIN_SCHED_V_REF: f64 = 48.0;
/// 速度スケジュールの下限速度 [m/s]（`v → 0` で `S → ∞` になるのを止める）。
const GAIN_SCHED_V_MIN: f64 = 5.0;
/// 速度スケジュール倍率の下限。
const GAIN_SCHED_SCALE_MIN: f64 = 0.9;
/// 速度スケジュール倍率の上限。
const GAIN_SCHED_SCALE_MAX: f64 = 1.6;
/// アンダーステア勾配 [rad / (m/s²)]。要求横加速度に比例して舵角を足す（PDC-5）。
///
/// 実車のアンダーステア勾配は 0.001〜0.003 rad/(m/s²) 程度。ダウンフォース込みの
/// このマシンはやや低めから。TASK-2-3 で実物理に合わせて調整する。
const K_UNDERSTEER: f64 = 0.0018;
/// スロットル全開に達する速度誤差 [m/s]（`docs/controller-throttle-law.md`）。
///
/// Throttle モードで `v_target − v ≥ E_FULL_MS` なら全開、その内側は誤差に線形。
/// 実ドライバーは目標より十分遅いとき全開にする（旧 P 則 `2.2·e/max(v,5)` は
/// 50 m/s で誤差 ~23 m/s が無いと全開にならず、定常速度が目標より大きく下がった）。
/// 既存の速度追従許容（デッドバンド 0.3 m/s）と同オーダーの固定工学値で、結果から調整しない。
const E_FULL_MS: f64 = 2.0;
/// LQR 入力の線形域ガード（`docs/lateral-controller-redesign.md`）: 横偏差 [m]。
/// コース外復帰の閾値（`planner::REJOIN_LAT_THRESHOLD_M`）に合わせる。
const STATE_CLAMP_EY_M: f64 = 3.0;
/// 旧則 → モデルベース則のブレンドが始まる安定化速度 [m/s]（Amendment 2 項目 1・固定値）。
/// これ以下では横指令は旧則のビット同一。
pub(crate) const BLEND_V_LO_MS: f64 = 45.0;
/// ブレンドが完了する（モデルベース則のみ）安定化速度 [m/s]。
const BLEND_V_HI_MS: f64 = 55.0;
/// Overtaking v3 S2 (`docs/overtaking-v3-s2.md`): with the handling map the LQR law takes over from
/// the older law at these speeds [m/s] ...
const TRACK_V_LO_MS: f64 = 10.0;
const TRACK_V_HI_MS: f64 = 14.0;
/// ... the steady sideslip is read this far ahead [s] (the tyre and steering lag) ...
const TRACK_PREVIEW_S: f64 = 0.12;
/// ... and the yaw disturbance is filtered with this time constant [s].
const TRACK_DIST_TAU_S: f64 = 0.2;
/// LQR 入力の線形域ガード: 経路相対ヘディング誤差 [rad]。
const STATE_CLAMP_EPSI_RAD: f64 = 0.6;
/// LQR 入力の線形域ガード: 横偏差変化率 [m/s]。
const STATE_CLAMP_EYD_MPS: f64 = 10.0;
/// LQR 入力の線形域ガード: ヨーレート誤差 [rad/s]。
const STATE_CLAMP_EPSID_RADPS: f64 = 1.5;
/// ブレーキ P ゲイン。
const K_BRAKE: f64 = 1.4;
/// ブレーキ誤差の正規化スケール [m/s]。
const BRAKE_SCALE_MS: f64 = 8.0;
/// ペダル・スロットルのデッドバンド [m/s]（ヒステリシス付き）。
const DEADBAND_MS: f64 = 0.3;
/// Racecraft v2: the foot leaves the brake this much faster than it presses it.
const RELEASE_FACTOR: f64 = 3.0;
/// タイヤ限界ブレーキキャップの利用率係数（TASK-2-22/2-23・(N1) 是正）。
///
/// `tyre_brake_decel` は複合荷重下で実測 3〜6%（TASK-2-22 §2 の `rho_corr(k)`
/// 実測レンジ 0.937〜0.970）楽観（過大評価）であり、キャップをそのまま
/// `a_tyre/a_full` に置くと前輪ロックの崖に近づきすぎる（TASK-2-20 §1
/// `f_cliff(30)=0.988`）。`A_LAT_SAFETY`（`sim-line`・横方向・0.95）に
/// 対称な縦方向の余裕として導入する。**`A_BRAKE_SAFETY` という識別子は
/// 再利用しない**（TASK-2-15/2-17 で「恒久的に不要」と裁定したタイヤモデル誤差
/// 補正とは別物——あちらは前後軸間の配分誤差、こちらは複合荷重下の意図的な
/// 後退——であり、名前を再利用すると監査履歴が混線する）。
pub(crate) const A_BRAKE_UTIL: f64 = 0.95;
/// トレイルブレーキングの最小残し割合。
const TRAIL_MIN: f64 = 0.35;
/// トレイルブレーキングが効き始めるトラジェクトリ曲率 [1/m]。
const KAPPA_TRAIL: f64 = 0.03;
/// 発進クラッチを当てる速度上限 [m/s]。
const LAUNCH_SPEED_MS: f64 = 3.0;
/// 静止発進時のクラッチ値（`0` = 全接続 / `1` = 全切断）。
///
/// `speed = 0` では `1 - speed/LAUNCH_SPEED_MS` が恒等的に `1.0`（全切断）になり
/// `axle_torque ≡ 0` で車が動けない（`sim-vehicle` の `engaged = 1 - clutch`）。
/// 半クラッチのバイト点から始めて `LAUNCH_SPEED_MS` で全接続へ閉じる。
/// TASK-2-3 契約 PDC-1（Architect 承認 2026-09-09）。この値は Part F の
/// 調整対象（範囲 `[0.3, 1.0]`）。エンジン回転は idle にクランプされるため
/// バイト点を上げたときの制約はエンジンのボギングではなく駆動輪のホイールスピン。
const LAUNCH_CLUTCH_BITE: f64 = 0.6;
/// 発進デッドロック検出の速度しきい値 [m/s]。
const LAUNCH_STALL_SPEED_MS: f64 = 0.5;
/// 発進デッドロックと判定するまでの継続時間 [s]。
const LAUNCH_STALL_DWELL_S: f64 = 2.0;
/// デッドロック解除でクラッチを閉じ切るまでのランプ時間 [s]。
const LAUNCH_STALL_RAMP_S: f64 = 1.0;
/// Uphill grade (sine) above which a clutch that has started closing after a stall stays closing
/// up to [`LAUNCH_SPEED_MS`]: reopening at [`LAUNCH_STALL_SPEED_MS`] loses about half the drive,
/// and a road car then never leaves a climb. Every course measured before this rule is less steep.
const LAUNCH_HOLD_GRADE: f64 = 0.042;
/// The same hold on a gentler climb, but only after a release has already failed once.
const LAUNCH_RELAPSE_GRADE: f64 = 0.030;
/// アップシフト回転数割合（`limiter_rpm` に対する）。
///
/// TASK-2-3 Part F: `0.97` からわずかに下げる（`[0.90, 0.97]` の範囲で Architect 承認）。
/// 変速には `shift_time_s` のトルクカット時間があるので、リミッターに当ててから
/// 上げるより少し早めに上げたほうが実効加速がよい。トラクション制限（PDC-3）が
/// 効いたあとは `est_rpm`（車速由来）はほぼ正確で、リミッター当てが残る場合は
/// それ自体が Design Concern 2 の証拠として T-CORE-AI-07 で数値報告する
/// （しきい値を下げて隠さない）。
const UPSHIFT_FRACTION: f64 = 0.95;
/// スライド中にスロットル上限を絞る深さ（`0` = 絞らない / `1` = 全閉）。
///
/// TASK-2-3 PDC-3 随伴（Architect 承認）: 元は式中のリテラル `0.3` で、`beta` しきい値を
/// またぐたびに 1.0↔0.3 のバンバン制御になり縦荷重移動で横方向を揺すっていた。深さを
/// 浅くして名前付き定数にする。実際の絞りはこの後の `move_towards`（`pedal_rate`）で
/// レート制限されるので過渡は滑らか。
const SLIDE_CUT_DEPTH: f64 = 0.5;
/// ダウンシフト後に許す最大回転数割合。
const DOWNSHIFT_TARGET_FRACTION: f64 = 0.92;
/// ダウンシフトを起動する現在ギアの回転数割合（これを下回ると 1 段落とす）。
const DOWNSHIFT_TRIGGER_FRACTION: f64 = 0.60;
/// 変速の最小滞在時間 [s]（ハンチング防止）。
const MIN_GEAR_DWELL_S: f64 = 0.25;
/// 入力精度ノイズの低域通過時定数 [s]。
const PRECISION_NOISE_TAU: f64 = 0.5;
/// `consistency = 0` のときの操舵精度ノイズの標準偏差（正規化操舵 `-1..1` に対して）。
const STEER_NOISE_MAX: f64 = 0.02;

/// 横方向インナーループ（`K_HEADING` / `K_YAW_DAMP`）の速度スケジュール倍率。
///
/// TASK-2-4 Phase 2 Round 3 Step C（Architect 裁定 (4)・定数逐語）。**実装は 1 つ**で
/// `delta_hd` の 2 項が共有する。`v` は安定化経路の速度（予見遅延を持ち込まない）。
fn loop_gain_scale(v: f64, wheelbase: f64) -> f64 {
    let vc = v.max(GAIN_SCHED_V_MIN);
    let transfer_at = |u: f64| (wheelbase + K_UNDERSTEER * u * u) / u;
    let s = transfer_at(vc) / transfer_at(GAIN_SCHED_V_REF);
    clamp(s, GAIN_SCHED_SCALE_MIN, GAIN_SCHED_SCALE_MAX)
}

/// 操舵の腕の一次遅れ時定数 [s]（precision 依存）。設計モデルの `τ_s` と共有する。
pub(crate) fn steer_tau_s(precision: f64) -> f64 {
    lerp(0.10, 0.04, precision)
}

/// 操舵レート制限 [1/s]（正規化操舵 `-1..1` に対して。precision 依存）。
pub(crate) fn max_steer_rate_per_s(precision: f64) -> f64 {
    lerp(2.5, 6.0, precision)
}

/// 縦方向のモード（デッドバンドのヒステリシス用）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum LongMode {
    Coast,
    Throttle,
    Brake,
}

/// 縦方向のペダル要求 `(throttle, brake)`（モード別）。`e = v_target − v` [m/s]。
///
/// Throttle: `saturate(e / E_FULL_MS)`（速度に依存しない。全開は目標より 2 m/s 以上遅いとき）。
/// Brake 則・デッドバンド・ヒステリシスは不変（モード遷移は呼び出し側）。
fn longitudinal_demand(mode: LongMode, e: f64) -> (f64, f64) {
    match mode {
        LongMode::Throttle => (saturate(e / E_FULL_MS), 0.0),
        LongMode::Brake => (0.0, saturate(K_BRAKE * (-e) / BRAKE_SCALE_MS)),
        LongMode::Coast => (0.0, 0.0),
    }
}

/// Live only through the first upshift. A stalled rejoin, pit release or
/// later first-gear hairpin must not re-arm a grid launch.
/// A grid engine observation only. Does not arm launch assist, stage the car,
/// change grip, steering, clutch/gear law, or decide whether to pass.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct GridTorqueProbe {
    curve: Vec<[f64; 2]>,
    idle: f64,
    /// Upper bound on free engine RPM rise over one driver step.
    rpm_step: f64,
    shaft_step: f64,
    ground_step: f64,
    observed: Option<(f64, f64)>,
}

fn peak_through_rpm(curve: &[[f64; 2]], rpm: f64) -> f64 {
    let at = sim_vehicle::powertrain::torque_at_rpm(curve, rpm);
    curve
        .iter()
        .filter(|pt| pt[0] <= rpm)
        .map(|pt| pt[1])
        .fold(at, f64::max)
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct StandingStart {
    torque_curve: Vec<[f64; 2]>,
    idle_rpm: f64,
    preview_mps: f64, // [m/s] speed headroom while the clutch closes
    clutch_bite: f64,
    // In a mixed grid the gear-derived estimate may lag a spinning wheel.
    // Use the engine's own tachometer as a second lower bound on peak RPM.
    road: Option<RoadTach>,
}

#[derive(Clone, Copy, Debug)]
struct RoadTach {
    rpm: f64,
    spin: f64,
}

impl StandingStart {
    fn road_weight(&self, speed: f64) -> f64 {
        const FADE_MPS: f64 = 24.0;
        if self.road.is_some() {
            1.0 - smoothstep(0.62 * FADE_MPS, FADE_MPS, speed)
        } else {
            0.0
        }
    }
}

/// Controller 層の状態。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Controller {
    /// Overtaking v3 A1 (`docs/overtaking-v3-step4.md`): the tyre-saving level 0..1 of this tick
    /// (tyre management times how hot the tyres run). 0 is bitwise the previous controller.
    tyre_save: f64,
    trail_braking_lead: bool,
    yaw_brake_reserve: bool,
    start: Option<StandingStart>,
    grid_torque: Option<GridTorqueProbe>,
    // --- 車両定数（`new` で `VehicleParams` から写す）---
    wheelbase: f64,
    max_steer_angle: f64,
    gear_ratios: Vec<f64>,
    final_drive: f64,
    limiter_rpm: f64,
    tyre_radius: f64,
    // --- トラクション制限フィードフォワード（PDC-3 / TASK-2-5）---
    /// 車軸荷重移動込みのグリップ像の唯一の出所（[`PerformanceEnvelope`]）。
    envelope: PerformanceEnvelope,
    /// トルクカーブのピーク値 [Nm]（フルスロットル駆動力の保守的な見積もりに使う）。
    peak_drive_torque: f64,
    /// 駆動系伝達効率 `0..1`。
    driveline_eff: f64,
    // --- ドライバー由来のゲイン ---
    precision: f64,
    cornering_skill: f64,
    braking_skill: f64,
    consistency: f64,
    // --- 内部状態 ---
    prev_steer: f64,
    steer_filt: f64,
    steer_noise: f64,
    prev_throttle: f64,
    prev_brake: f64,
    pedal_restrictions: crate::PedalRestrictions,
    long_mode: LongMode,
    current_gear: i8,
    gear_dwell: u32,
    min_gear_dwell: u32,
    stall_ticks: u32,
    /// A stall release has ended without the car getting away.
    stall_relapsed: bool,
    // --- 横制御（設計モデル + LQR ゲイン表。`lateral_control.rs`）---
    /// spec・precision ごとのゲイン表（プロセス内で共有）。
    lateral: Arc<LateralGains>,
    /// Overtaking v3 S2 (`docs/overtaking-v3-s2.md`): the steady handling of this car's spec;
    /// `None` (default) is bitwise the previous lateral laws.
    handling: Option<Arc<HandlingMap>>,
    /// S2 disturbance observer: the filtered yaw acceleration the model does not explain [rad/s^2]
    /// and the yaw rate of the previous tick.
    yaw_dist: f64,
    yaw_prev: f64,
    /// 舵角推定 `δ̂`（road wheel [rad]、+ が左）。モデルの第 5 状態。
    delta_hat: f64,
    /// `x5 = δ̂ − δ_ff` の履歴（`[0]` が今 tick、`[d]` が `d` tick 前）。
    x5_hist: [f64; SENSE_DELAY_TICKS + 1],
    /// 入力履歴 `u = δ_applied − δ_ff`（`[0]` が 1 tick 前）。
    u_hist: [f64; SENSE_DELAY_TICKS],
}

/// Position is bounded below, but a requested offset can still point out through the
/// edge. Remove only the *excess* outward slope over the settling interval. Flattening
/// the full heading in a single tick can cause a high-speed snap back into traffic.
fn bounded_tracking_slope(
    slope: f64,
    here: Option<(f64, f64)>,
    t: f64,
    velocity_heading: f64,
    speed: f64,
) -> f64 {
    let Some((right, left)) = here else {
        return slope;
    };
    if slope.abs() < 1.0e-6 {
        return slope;
    }
    const SETTLE_S: f64 = 0.48;
    let sign = slope.signum();
    let to_bound = if sign > 0.0 { left - t } else { t - right };
    // The planner's room includes a discretionary margin inside the physical body
    // limit. Keep the positional aim inside that margin; arrest only an actual spill.
    let room = (to_bound + crate::lateral::ENGAGEMENT_LIMIT_MARGIN_M).max(0.0);
    let outward = sign * velocity_heading.dsin() * speed;
    let spill = (outward.max(0.0) * SETTLE_S - room).max(0.0);
    let excess = spill / (speed.max(1.0) * SETTLE_S);
    sign * (slope.abs() - excess).max(0.0)
}

/// The preview may anticipate an upcoming shoulder, but its release must
/// not move the target at the stabilisation station past the local edge.
/// A preview already farther inboard stays intact; this changes neither
/// the active path nor the traffic gate.
fn bounded_tracking_target(raw: f64, preview_shift: f64, here: Option<(f64, f64)>) -> f64 {
    let preview = raw + preview_shift;
    here.map_or(preview, |(lo, hi)| clamp(preview, lo, hi))
}

/// A clipped tangent still needs to be attainable from the perceived
/// position. Keep the smaller of the commanded and observed headroom
/// on its outward side; never reduce an inward correction.
fn held_tangent(slope: f64, (lo, hi): (f64, f64), path: f64, measured: f64, run: f64) -> f64 {
    let right = ((lo - path.min(measured)) / run).min(0.0);
    let left = ((hi - path.max(measured)) / run).max(0.0);
    slope.clamp(right, left)
}

#[test]
fn formula_alignment_tangent_keeps_rack_headroom() {
    for sign in [-1.0, 1.0] {
        let safe = |slope, plan, actual| {
            sign * held_tangent(slope * sign, (-4.0, 4.0), plan * sign, actual * sign, 4.0)
        };
        assert_eq!(safe(0.25, 3.5, 3.0), 0.125);
        assert_eq!(safe(0.25, 3.0, 3.5), 0.125);
        assert_eq!(safe(0.25, 4.1, 3.0), 0.0);
        assert_eq!(safe(-0.25, 4.1, 3.0), -0.25);
    }
}

impl Controller {
    /// Overtaking v3 A1: the tyre-saving level for the next update (0..1).
    /// Overtaking v3 S2 (`docs/overtaking-v3-s2.md`): the car follows its line by the measured
    /// steady handling; `None` is the previous lateral laws, bitwise.
    pub(crate) fn set_handling(&mut self, map: Option<Arc<HandlingMap>>) {
        self.handling = map;
    }

    pub(crate) fn prepare_grid(&mut self, car: &VehicleParams, measured: bool) {
        self.trail_braking_lead = true;
        self.yaw_brake_reserve = true;
        self.start = Some(StandingStart {
            torque_curve: car.engine.torque_curve.clone(),
            idle_rpm: car.engine.idle_rpm,
            preview_mps: if measured { 1.8 } else { 2.4 },
            clutch_bite: 0.23,
            road: measured.then_some(RoadTach {
                rpm: car.engine.idle_rpm,
                spin: 0.0,
            }),
        });
    }

    pub(crate) fn prepare_observed_grid_torque(&mut self, car: &VehicleParams) {
        // A previously calibrated grid retains its own powertrain and grip laws.
        if self.start.is_some() || self.grid_torque.is_some() || car.engine.inertia <= 0.0 {
            return;
        }
        let ratio = self.gear_ratios[0].abs() * self.final_drive;
        let radii = sim_vehicle::WheelIndex::ALL.map(|i| car.tyre_radius(i));
        let min_r = radii.into_iter().fold(f64::INFINITY, f64::min);
        let max_r = radii.into_iter().fold(0.0, f64::max);
        let j = (car.tyre.wheel_inertia_factor * car.mass.unsprung_kg_per_wheel * min_r * min_r)
            .max(1e-3);
        let wheel_step = SIM_DT * (60.0 / std::f64::consts::TAU) * ratio / j;
        self.grid_torque = Some(GridTorqueProbe {
            // Each axle's mean spin is driven by its share of total torque.
            // Its internal differential transfers cancel in this mean; the
            // most accelerated axle bounds any AWD torque weighting.
            shaft_step: 0.5 * wheel_step * ratio * self.driveline_eff * self.peak_drive_torque,
            ground_step: wheel_step * max_r,
            curve: car.engine.torque_curve.clone(),
            idle: car.engine.idle_rpm,
            rpm_step: self.peak_drive_torque / car.engine.inertia
                * SIM_DT
                * (60.0 / (2.0 * std::f64::consts::PI)),
            observed: None,
        });
    }

    pub(crate) fn exit_grid_torque(&mut self) {
        self.grid_torque = None;
    }

    pub(crate) fn observe_grid(&mut self, state: &sim_vehicle::VehicleState) {
        if let Some(probe) = self.grid_torque.as_mut() {
            probe.observed = if state.engine_rpm.is_finite()
                && state.engine_rpm > 0.0
                && state.wheels.iter().all(|w| {
                    w.grounded
                        && w.spin.is_finite()
                        && w.slip_ratio.is_finite()
                        && w.force_long.is_finite()
                }) {
                let wheel = state
                    .wheels
                    .iter()
                    .map(|w| w.spin.abs())
                    .fold(0.0, f64::max);
                let slip = state
                    .wheels
                    .iter()
                    .map(|w| w.slip_ratio.abs())
                    .fold(0.0, f64::max);
                let wheel_rpm = wheel
                    * self.gear_ratios[0].abs()
                    * self.final_drive
                    * (60.0 / (2.0 * std::f64::consts::PI));
                // The tachometer is not a ceiling when the wheels pull the engine up.
                // Charge a complete driver step of shaft acceleration with no
                // tyre resistance, plus any observed ground impulse that assists
                // wheel rotation. A new spin returns to the ordinary peak budget.
                let u =
                    (self.prev_throttle + lerp(3.0, 8.0, self.precision) * SIM_DT).clamp(0.0, 1.0);
                let ground_assist = state
                    .wheels
                    .iter()
                    .map(|w| (-w.force_long).max(0.0))
                    .fold(0.0, f64::max);
                let wheel_hi = wheel_rpm + u * probe.shaft_step + ground_assist * probe.ground_step;
                Some((state.engine_rpm.max(wheel_hi), slip))
            } else {
                None
            };
        }
        if let Some(tach) = self.start.as_mut().and_then(|s| s.road.as_mut()) {
            tach.rpm = state.engine_rpm;
            tach.spin = state
                .wheels
                .iter()
                .map(|wheel| wheel.slip_ratio)
                .fold(0.0, f64::max);
        }
    }

    pub(crate) fn set_tyre_save(&mut self, level: f64) {
        self.tyre_save = level.clamp(0.0, 1.0);
    }
    /// `model` からゲイン、`params` から車両定数を写して構築する。
    pub fn new(model: &DriverModel, params: &VehicleParams) -> Controller {
        let precision = model.precision().clamp(0.0, 1.0);
        Controller {
            tyre_save: 0.0,
            yaw_brake_reserve: false,
            start: None,
            grid_torque: None,
            // Only the five calibrated spectator profiles. Keep prototype and
            // legacy replay inputs on their original steering law.
            trail_braking_lead: matches!(
                params.name.as_str(),
                "GT Crest" | "GT Flare" | "GT Ridge" | "GT Mesa" | "GT Ion"
            ),
            wheelbase: params.dimensions.wheelbase,
            max_steer_angle: params.steering.max_steer_angle,
            gear_ratios: params.drivetrain.gear_ratios.clone(),
            final_drive: params.drivetrain.final_drive,
            limiter_rpm: params.engine.limiter_rpm,
            tyre_radius: 0.5 * (params.tyre.front.radius + params.tyre.rear.radius),
            envelope: PerformanceEnvelope::from_params(params),
            peak_drive_torque: params
                .engine
                .torque_curve
                .iter()
                .map(|pt| pt[1])
                .fold(0.0_f64, f64::max),
            driveline_eff: params.drivetrain.driveline_efficiency,
            precision,
            cornering_skill: model.cornering_skill.clamp(0.0, 1.0),
            braking_skill: model.braking_skill.clamp(0.0, 1.0),
            consistency: model.consistency.clamp(0.0, 1.0),
            prev_steer: 0.0,
            steer_filt: 0.0,
            steer_noise: 0.0,
            prev_throttle: 0.0,
            prev_brake: 0.0,
            pedal_restrictions: crate::PedalRestrictions::default(),
            long_mode: LongMode::Coast,
            current_gear: 1,
            gear_dwell: u32::MAX / 2,
            min_gear_dwell: (MIN_GEAR_DWELL_S / SIM_DT).ceil() as u32,
            stall_ticks: 0,
            stall_relapsed: false,
            handling: None,
            yaw_dist: 0.0,
            yaw_prev: 0.0,
            lateral: LateralGains::shared(
                &SingleTrack::from_params(params, steer_tau_s(precision)),
                SIM_DT,
            ),
            delta_hat: 0.0,
            x5_hist: [0.0; SENSE_DELAY_TICKS + 1],
            u_hist: [0.0; SENSE_DELAY_TICKS],
        }
    }

    /// この車自身の設計済み横ゲイン表（spec・precision ごと、プロセス内共有）。
    pub(crate) fn lateral_gains(&self) -> Arc<LateralGains> {
        Arc::clone(&self.lateral)
    }

    /// Keeps the steering state on the value the pit bay tracker applies, so the hand-back is
    /// no step (`docs/phase-6b-pit-procedure.md` section 6; D2). Used only under a pit call.
    pub(crate) fn sync_steer(&mut self, applied: f64) {
        self.prev_steer = applied;
        self.steer_filt = applied;
        self.delta_hat = -applied * self.max_steer_angle;
    }

    /// The steering state `(prev_steer, steer_filt, delta_hat)` (read-only, for diagnostics).
    pub(crate) fn steer_state(&self) -> (f64, f64, f64) {
        (self.prev_steer, self.steer_filt, self.delta_hat)
    }

    /// Test hook (the realistic two-car test): the gear the shift state machine settles in at
    /// `speed` (the lowest forward gear below the upshift rpm), so a rolling spawn does not climb
    /// from first gear one dwell at a time.
    pub(crate) fn select_gear_for_speed_for_tests(&mut self, speed: f64) {
        let n = self.gear_ratios.len() as i8;
        let mut g = 1;
        while g < n && self.est_rpm(g, speed) > UPSHIFT_FRACTION * self.limiter_rpm {
            g += 1;
        }
        self.current_gear = g;
    }

    /// 現在ギア（読み出し）。
    pub fn gear(&self) -> i8 {
        self.current_gear
    }

    /// 1 Simulation Tick 分の操作を生成する。**`dt` を引数に取らない**（[`SIM_DT`] 固定）。
    ///
    /// `perceived` は予見経路（遅い）、`stabilise` は安定化経路（短遅延）。
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        plan: &Plan,
        perceived: &PerceivedSelf,
        stabilise: &PerceivedSelf,
        trajectory: &Trajectory,
        track: &Track,
        state: &DriverState,
        rng: &mut Rng,
        own_aero_wake: AeroWake,
    ) -> ControlInput {
        self.update_with_bounds(
            plan,
            perceived,
            stabilise,
            trajectory,
            track,
            state,
            rng,
            own_aero_wake,
            None,
            false,
        )
    }

    /// Driver, steering rack and tyre lag. The controller already compensates
    /// for sensing delay, so do not charge that again as tracking error.
    pub(crate) fn lateral_response_s(&self, speed: f64) -> f64 {
        self.lateral.model.lag_time(speed.max(0.0))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_with_bounds(
        &mut self,
        plan: &Plan,
        perceived: &PerceivedSelf,
        stabilise: &PerceivedSelf,
        trajectory: &Trajectory,
        track: &Track,
        state: &DriverState,
        rng: &mut Rng,
        own_aero_wake: AeroWake,
        tracking_bounds: Option<(f64, f64)>,
        protect_aim: bool,
    ) -> ControlInput {
        // ================= 横方向 =================
        // 設計契約 `docs/lateral-controller-redesign.md`（Amendment 2）: 横指令は
        //   δ = (1 − w)·δ_old + w·δ_new + δ_cs（逆操舵）+ ミスのバイアス + ノイズ、
        //   w = smoothstep(45, 55, v_stabilise)
        // `δ_old` は redesign 前の Pure Pursuit + 曲率 FF + ヘディング/ヨー減衰（`legacy_terms`）、
        // `δ_new` は遅れ補償つき曲率 FF + 速度スケジュール LQR（予測器つき）。`w = 0`（45 m/s 以下・
        // コース外復帰中）の指令は旧則のビット同一。予測器・LQR の状態は `w` によらず毎 tick
        // 更新する（ブレンド域で連続）。

        // 縦方向の制動・トラクション上限用の曲率（予見経路 = 遅延した知覚の `s`）。
        // TASK-4-4 A-5: オフセット経路が有効なら `kappa_path`（平行オフセット項 + `Δt''`）。
        let kappa_path = match &plan.offset {
            None => trajectory.curvature_at(perceived.s),
            Some(po) => po.lateral.kappa_path(track, trajectory, perceived.s),
        };

        // 目標ヨーレート（追従経路基準）と経路相対ヘディング誤差。**安定化経路の s** で評価する
        // （予見遅延を持ち込まない）。`Some` のときは「基準線ヘディング」ではなく
        // 「オフセット経路のヘディング」を 0 とする（TASK-4-4 A-5 是正 9）。
        let (he_stab, desired_yaw_rate) = match &plan.offset {
            None => {
                let kappa_stab = trajectory.curvature_at(stabilise.s);
                (stabilise.heading_error, stabilise.speed * kappa_stab)
            }
            Some(po) => {
                let h = trajectory.heading_offset_at(stabilise.s);
                let slope = bounded_tracking_slope(
                    h.dtan() + po.lateral.dt1(track, stabilise.s),
                    tracking_bounds,
                    stabilise.t,
                    stabilise.heading_error + h - stabilise.sideslip,
                    stabilise.speed,
                );
                // A clipped target can still point straight out of the
                // corridor. Retain a return towards it, not a feed-forward
                // tangent farther out than the rack can follow inside paint.
                let slope = if let (true, Some((lo, hi))) = (protect_aim, tracking_bounds) {
                    let path_t = trajectory.t_at(stabilise.s) + po.lateral.dt(track, stabilise.s);
                    let travel =
                        stabilise.speed.max(1.0) * self.lateral_response_s(stabilise.speed);
                    held_tangent(slope, (lo, hi), path_t, stabilise.t, travel)
                } else {
                    slope
                };
                let dpsi = slope.datan() - h;
                let kappa_path_stab = po.lateral.kappa_path(track, trajectory, stabilise.s);
                (
                    stabilise.heading_error - dpsi,
                    stabilise.speed * kappa_path_stab,
                )
            }
        };
        // ヨーレート誤差 = 後軸ブレイクアウェイの最速指標。LQR の状態 `ė_ψ`、旧則の減衰項、
        // `delta_cs` の位相進み項が共有する。
        let r_err = stabilise.yaw_rate - desired_yaw_rate;

        // 逆操舵（TASK-1B-1 C-1 対策・必須）。安定化経路の beta を使う。
        //
        // TASK-2-4 Phase 2 step (1): (i) 位相進み — `beta` に `LEAD_TAU · r_err` を足して
        // 位相を進める（`r_err` は buildup 中 `beta` と同符号 = T3 診断で実測確認）。
        // (ii) デッドゾーンの膝を smoothstep で C1 化 — 従来の `(|beta| − beta_lim)` の
        // ハードなクリップは閾値跨ぎのたびに bang-bang になり ~1.4 Hz でエネルギーを
        // 注入していた（リミットサイクルのポンプ）。閾値より十分上では従来と漸近同一。
        let beta = stabilise.sideslip;
        let beta_lim = BETA_LIMIT_RAD * lerp(0.8, 1.2, self.cornering_skill);
        let lead = if self.trail_braking_lead {
            braking_slip_lead(beta, r_err, stabilise.speed, self.prev_brake)
        } else {
            0.0
        };
        let beta_lead = beta + (COUNTERSTEER_LEAD_TAU + lead) * r_err;
        let cs_gate = smoothstep(
            beta_lim - BETA_BLEND_RAD,
            beta_lim + BETA_BLEND_RAD,
            beta_lead.abs(),
        );
        let cs_gain = countersteer_gain(beta, beta_lead, beta_lim, r_err, stabilise.speed);
        let delta_cs = -cs_gain * cs_gate * (beta_lead - beta_lead.signum() * beta_lim);
        // スライド中はスロットル上限を絞る（無いと限界付近で素直にスピンする）。生の
        // スライド量 `beta` で計る（step (1) は `delta_cs` のみが対象。throttle は不変）。
        let excess = (beta.abs() - beta_lim).max(0.0);
        let throttle_slide_cap = 1.0 - SLIDE_CUT_DEPTH * saturate(excess / beta_lim);

        // 設計モデルのフィードフォワード: `δ_ff = (L + K_us·v²)·κ`。κ は追従経路の
        // `s + v·τ_δ(v)` での値（`τ_δ = steer_tau + ラック + σ/v` = 操舵・タイヤの遅れを先取り）。
        // 計画経路はドライバー自身の計画なので知覚遅延なしで引ける（Amendment 1 項目 2）:
        // 起点は安定化経路の `s`。
        let v_s = stabilise.speed.max(0.0);
        let s_ff = track.wrap_s(stabilise.s + v_s * self.lateral.model.lag_time(v_s));
        let kappa_ff = match &plan.offset {
            None => trajectory.curvature_at(s_ff),
            Some(po) => po.lateral.kappa_path(track, trajectory, s_ff),
        };
        let delta_ff = clamp(
            match &self.handling {
                None => (self.wheelbase + K_UNDERSTEER * v_s * v_s) * kappa_ff,
                Some(m) => {
                    self.wheelbase * kappa_ff
                        + m.steer_beyond(v_s, v_s * v_s * kappa_ff.abs()) * kappa_ff.signum()
                }
            },
            -self.max_steer_angle,
            self.max_steer_angle,
        );

        // 舵角推定 `δ̂`（モデルの状態）と、それを `δ_ff` 基準に直した状態 `x5 = δ̂ − δ_ff`。
        // 安定化遅延ぶん古い値を使う（観測と同じ時刻）。`w` によらず毎 tick 更新する。
        self.x5_hist.rotate_right(1);
        self.x5_hist[0] = self.delta_hat - delta_ff;

        let rejoin = !perceived.within_limits
            && (perceived.t - plan.t_target).abs() > crate::planner::REJOIN_LAT_THRESHOLD_M;
        let w = if rejoin {
            0.0
        } else {
            let (lo, hi) = match self.handling {
                None => (BLEND_V_LO_MS, BLEND_V_HI_MS),
                Some(_) => (TRACK_V_LO_MS, TRACK_V_HI_MS),
            };
            smoothstep(lo, hi, stabilise.speed)
        };
        let delta_target = if w == 0.0 {
            // 旧則そのもの。加算順も redesign 前と同じ（`pp + ff + cs + hd + bias`）。
            let (delta_pp_ff, delta_hd) = self.legacy_terms(
                plan, perceived, stabilise, trajectory, track, he_stab, r_err, kappa_path,
            );
            delta_pp_ff + delta_cs + delta_hd + state.mistake_steer_bias
        } else {
            // 状態（追従経路基準・+ が左）: `e_y`、`ė_y = v·(e_ψ − β)`、`e_ψ`、`ė_ψ = r − v·κ`。
            // 線形域のガード（コース外復帰より内側の極端な状態でゲイン × 誤差が暴れない）として
            // 状態を飽和させる。
            let mut t_path = trajectory.t_at(stabilise.s);
            if let Some(po) = &plan.offset {
                t_path += po.lateral.dt(track, stabilise.s);
                // 先読み点でコリドーのクランプが効いているときは、その分だけ追従経路をずらす
                // （従来の Pure Pursuit は `aim_t`（クランプ済み）を狙っていた）。
                let aim_s = track.wrap_s(plan.aim_s);
                let shift = po.aim_t - (trajectory.t_at(aim_s) + po.lateral.dt(track, aim_s));
                t_path = bounded_tracking_target(t_path, shift, tracking_bounds);
            }
            let e_y = clamp(stabilise.t - t_path, -STATE_CLAMP_EY_M, STATE_CLAMP_EY_M);
            // S2: in a steady turn the nose points inside the path by the sideslip the turn needs.
            let beta_ss = match &self.handling {
                None => 0.0,
                Some(m) => {
                    let s_b = track.wrap_s(stabilise.s + v_s * TRACK_PREVIEW_S);
                    let k = match &plan.offset {
                        None => trajectory.curvature_at(s_b),
                        Some(po) => po.lateral.kappa_path(track, trajectory, s_b),
                    };
                    m.sideslip(v_s, v_s * v_s * k.abs()) * k.signum()
                }
            };
            let e_psi = clamp(
                he_stab - beta_ss,
                -STATE_CLAMP_EPSI_RAD,
                STATE_CLAMP_EPSI_RAD,
            );
            let e_y_dot = clamp(
                stabilise.speed * (he_stab - stabilise.sideslip),
                -STATE_CLAMP_EYD_MPS,
                STATE_CLAMP_EYD_MPS,
            );
            let e_psi_dot = clamp(r_err, -STATE_CLAMP_EPSID_RADPS, STATE_CLAMP_EPSID_RADPS);
            let x_meas = [
                e_y,
                e_y_dot,
                e_psi,
                e_psi_dot,
                self.x5_hist[SENSE_DELAY_TICKS],
            ];
            let delta_fb = self.lateral.at(v_s).feedback(&x_meas, &self.u_hist);
            let delta_new = delta_ff
                + delta_fb
                + match &self.handling {
                    None => 0.0,
                    Some(_) => self.yaw_disturbance_steer(stabilise, delta_ff, v_s),
                };
            let delta_core = if w >= 1.0 {
                delta_new
            } else {
                let (delta_pp_ff, delta_hd) = self.legacy_terms(
                    plan, perceived, stabilise, trajectory, track, he_stab, r_err, kappa_path,
                );
                (1.0 - w) * (delta_pp_ff + delta_hd) + w * delta_new
            };
            delta_core + delta_cs + state.mistake_steer_bias
        };

        // 4) 合成 → 正規化。road-wheel angle は + が左、steer 出力は + が右。
        let mut steer_raw = clamp(-delta_target / self.max_steer_angle, -1.0, 1.0);

        // 入力精度ノイズ（「原因」にのみ作用。低域に落としてから足す）。
        let noise_target = rng.normal(0.0, STEER_NOISE_MAX * (1.0 - self.consistency).max(0.0));
        self.steer_noise =
            approach_exponential(self.steer_noise, noise_target, PRECISION_NOISE_TAU, SIM_DT);
        steer_raw = clamp(steer_raw + self.steer_noise, -1.0, 1.0);

        // 5) ★構造的保証: レート制限 → 腕の一次遅れ。
        //    max_steer_rate / STEER_TAU は precision に依存（§6）。
        //    VehicleParams::steering.time_constant は「ラックの機構遅れ」であって
        //    「ドライバーの腕」ではない。役割が違うので二重補正ではない。
        let max_steer_rate = max_steer_rate_per_s(self.precision); // [1/s]
        let steer_tau = steer_tau_s(self.precision); // [s]
        let rate_limited = move_towards(self.prev_steer, steer_raw, max_steer_rate * SIM_DT);
        self.steer_filt = approach_exponential(self.steer_filt, rate_limited, steer_tau, SIM_DT);
        let steer = self.steer_filt;
        // Cβ（TASK-4-7c 裁定2・裁定6）: レート制限器自身の出力をその状態へ戻す。
        // 一次遅れ後の値を戻すと、実効レート制限が公称値の約3〜6倍遅くなる（F-4-7-12の主因）。
        self.prev_steer = rate_limited;

        // 設計モデルの状態を進める: 実際に出した（レート制限後の）舵角指令 `δ_applied` が
        // 集中アクチュエータ（腕 + ラック + σ/v）を通って `δ̂` になる。予測用の入力履歴は
        // `δ_ff` 基準（`u = δ_applied − δ_ff`）で保持する。
        let delta_applied = -rate_limited * self.max_steer_angle;
        let lag = (-SIM_DT / self.lateral.model.lag_time(v_s)).dexp();
        self.delta_hat = lag * self.delta_hat + (1.0 - lag) * delta_applied;
        self.u_hist.rotate_right(1);
        self.u_hist[0] = delta_applied - delta_ff;

        // ================= 縦方向 =================
        // Overtaking realistic R1 (ownership on): the stabilisation-path speed (0.08 s) in the
        // speed loop; the preview speed lags by `reaction_time` and overshot every safety braking.
        let v_fb = if plan.fast_speed {
            stabilise.speed
        } else {
            perceived.speed
        };
        let e = plan.v_target - v_fb;
        // デッドバンド + ヒステリシス。
        self.long_mode = match self.long_mode {
            LongMode::Throttle if e < -DEADBAND_MS => LongMode::Brake,
            LongMode::Brake if e > DEADBAND_MS => LongMode::Throttle,
            LongMode::Coast if e > DEADBAND_MS => LongMode::Throttle,
            LongMode::Coast if e < -DEADBAND_MS => LongMode::Brake,
            other => other,
        };
        let (mut throttle_raw, mut brake_raw) = longitudinal_demand(self.long_mode, e);
        use crate::PedalRestriction as P;
        let mut pedal_sources = crate::PedalRestrictions::default();
        // Compare the exact intermediate demand; never influence the controller input.
        let record = |source, before: f64, after: f64, latest: &mut P| {
            if before.to_bits() != after.to_bits() {
                *latest = source;
            }
        };
        // Overtaking realistic R3: no brake for the gap law alone (the safety feed-forward below
        // still brakes).
        // Racecraft v2: the pedals have their own targets; both only ask for less.
        if let Some((v_brake, v_lift)) = plan.pedals {
            let before = (throttle_raw, brake_raw);
            throttle_raw =
                throttle_raw.min(longitudinal_demand(LongMode::Throttle, v_lift - v_fb).0);
            brake_raw = brake_raw.min(longitudinal_demand(LongMode::Brake, v_brake - v_fb).1);
            record(
                P::LiftAhead,
                before.0,
                throttle_raw,
                &mut pedal_sources.throttle,
            );
            record(P::GapCoast, before.1, brake_raw, &mut pedal_sources.brake);
        }
        if plan.gap_coast {
            record(P::GapCoast, brake_raw, 0.0, &mut pedal_sources.brake);
            brake_raw = 0.0;
        }

        // タイヤ限界ブレーキフィードフォワード（TASK-2-18・(M2) 是正）。
        // During a growing slide the tyres are already generating yaw
        // beyond the path demand. Reserve for the larger lateral load
        // before asking the friction ellipse for braking authority.
        let brake_curvature =
            if self.yaw_brake_reserve && stabilise.speed > 15.0 && beta.abs() > 0.075 {
                kappa_path
                    .abs()
                    .max(stabilise.yaw_rate.abs() / stabilise.speed)
            } else {
                kappa_path
            };
        let brake_cap =
            self.tyre_brake_pedal_cap(stabilise.speed, brake_curvature, 1.0, own_aero_wake);
        let before = brake_raw;
        brake_raw = brake_raw.min(brake_cap);
        record(
            P::TyreBrakeLimit,
            before,
            brake_raw,
            &mut pedal_sources.brake,
        );
        let before = brake_raw;

        // トレイルブレーキング（§6）。下手なドライバーは進入で残せない。
        brake_raw *= trail_brake_factor(kappa_path, self.braking_skill);
        brake_raw = saturate(brake_raw + state.mistake_brake_bias);
        record(
            P::TrailOrMistake,
            before,
            brake_raw,
            &mut pedal_sources.brake,
        );

        // 安全上限 `v_S` を超えているときの制動フィードフォワード（ADR-0011 監査 N1）。
        // 比例則（`K_BRAKE·e / BRAKE_SCALE_MS`）は小さな速度誤差では `a_b` を出さないので、
        // 安全距離の保証（`a_b` で止まれる）が成り立たない。`a_b` を出すペダル開度
        // （ペダルは制動トルクに線形）を下限とする。上限は従来どおりタイヤ限界キャップ。
        // `None`（`v <= v_S`、単独走行は常にこちら）では何も変えない。
        let safe_ff = plan
            .safe_brake_decel
            .filter(|_| plan.pedals.is_some() || !plan.fast_speed || stabilise.speed > plan.safe_v);
        if let Some(a_b) = safe_ff {
            let a_full = self.envelope.max_brake_decel;
            if a_full > 1.0e-6 {
                let before = brake_raw;
                brake_raw = brake_raw.max(saturate(a_b / a_full).min(brake_cap));
                record(
                    P::SafetyFeedForward,
                    before,
                    brake_raw,
                    &mut pedal_sources.brake,
                );
            }
        }

        // スライド中のスロットル絞り。
        let before = throttle_raw;
        throttle_raw = throttle_raw.min(throttle_slide_cap);
        record(
            P::SlideThrottleLimit,
            before,
            throttle_raw,
            &mut pedal_sources.throttle,
        );

        // トラクション制限フィードフォワード（PDC-3・Architect 承認 2026-09-09）。
        // フルスロットル要求がリアタイヤのグリップ円（縦方向の残り）を超えるときだけ
        // スロットル上限を絞る。**`v_target` には一切触らない**（Planner + SpeedProfile が
        // 唯一の権限。ここは「いま何割開けてよいか」だけを決める）。
        // バンク / 標高勾配の補正はしない（二重補正禁止。SpeedProfile の担当）。
        // 横需要は経路曲率に加え、知覚した実ヨーレート（`|v·r|`）の大きいほうを使う
        // （docs/controller-throttle-law.md Amendment 3: 計画が予見しない横需要 =
        // 発達中の振動もリア軸の縦グリップから差し引く）。
        // Overtaking v3 A1: a tyre-saving driver uses less of the rear grip on the throttle
        // (less wheelspin). At `tyre_save` 0 the factor is 1.0, bitwise.
        let before = throttle_raw;
        throttle_raw = throttle_raw.min(self.traction_throttle_cap(
            stabilise.speed,
            kappa_path,
            stabilise.yaw_rate,
            1.0 - TRACTION_SAVE * self.tyre_save,
        ));
        record(
            P::TractionLimit,
            before,
            throttle_raw,
            &mut pedal_sources.throttle,
        );

        // ★構造的保証: ペダルもレート制限を通す。
        let pedal_rate = lerp(3.0, 8.0, self.precision); // [1/s]
        let throttle = move_towards(self.prev_throttle, throttle_raw, pedal_rate * SIM_DT);
        // Racecraft v2: off the brake at once where only the gap to a car asks for less speed.
        let coasts = brake_raw == 0.0 && plan.pedals.is_some_and(|(v, _)| v > plan.v_target);
        let brake_rate = if coasts {
            RELEASE_FACTOR * pedal_rate
        } else {
            pedal_rate
        };
        let brake = move_towards(self.prev_brake, brake_raw, brake_rate * SIM_DT);
        if (throttle - throttle_raw).abs() > f64::EPSILON {
            pedal_sources.throttle = P::PedalRateLimit;
        }
        if (brake - brake_raw).abs() > f64::EPSILON {
            pedal_sources.brake = P::PedalRateLimit;
        }
        self.pedal_restrictions = pedal_sources;
        self.prev_throttle = throttle;
        self.prev_brake = brake;

        // ================= ギア / クラッチ =================
        let speed = perceived.speed.max(0.0);
        self.update_gear(speed);
        // 発進デッドロックの解除（TASK-3-8b Stage 2b・Architect 裁定 2026-09-22）。
        // 旧実装は clutch を車速だけの関数にしていたため、speed = 0 では
        // clutch ≡ LAUNCH_CLUTCH_BITE に張り付き、伝達トルクがエンジントルクの
        // 40% に固定される（エンジンもアイドルにクランプされる）。コースアウトして
        // 前輪がフルロックでスクラブしている車では、この 40% の駆動力が前輪の
        // 静止摩擦ばねと厳密に釣り合い、v = 0 の安定固定点へ落ちて二度と動かない
        // （実測: 6 台が 60,000 tick 以上・位置が小数第 3 位まで不変）。
        // 「スロットルを踏み、ブレーキを踏まず、それでも車が動かない」状態が
        // LAUNCH_STALL_DWELL_S 続いたら、クラッチを完全接続まで閉じて固定点を壊す。
        let grade = track.frame_at(perceived.s).tangent.y * perceived.heading_error.dcos();
        launch_stall_step(
            &mut self.stall_ticks,
            &mut self.stall_relapsed,
            speed,
            throttle > 0.1 && brake < 0.05,
            grade,
        );
        let stall_release = saturate(
            (f64::from(self.stall_ticks) * SIM_DT - LAUNCH_STALL_DWELL_S) / LAUNCH_STALL_RAMP_S,
        );
        let clutch = if speed < LAUNCH_SPEED_MS && self.current_gear == 1 {
            // 半クラッチ発進: バイト点から始めて LAUNCH_SPEED_MS で全接続へ閉じる。
            let bite = self
                .start
                .as_ref()
                .map_or(LAUNCH_CLUTCH_BITE, |s| s.clutch_bite);
            bite * (1.0 - saturate(speed / LAUNCH_SPEED_MS)) * (1.0 - stall_release)
        } else {
            0.0
        };

        ControlInput {
            steer,
            throttle,
            brake,
            clutch,
            gear: self.current_gear,
            drs: false, // Phase 2 は常に false。
        }
    }

    pub(crate) fn pedal_restrictions(&self) -> crate::PedalRestrictions {
        self.pedal_restrictions
    }

    /// S2: the steer that cancels the part of the yaw acceleration the nominal single-track model
    /// does not explain (a first-order observer, `TRACK_DIST_TAU_S`).
    fn yaw_disturbance_steer(&mut self, stabilise: &PerceivedSelf, delta_ff: f64, v_s: f64) -> f64 {
        let m = &self.lateral.model;
        let (cf, cr) = m.axle_stiffness(v_s);
        let v = v_s.max(5.0);
        let (beta, r) = (-stabilise.sideslip, stabilise.yaw_rate);
        let delta = self.x5_hist[SENSE_DELAY_TICKS] + delta_ff;
        let model =
            (m.a * cf * (delta - beta - m.a * r / v) - m.b * cr * (-beta + m.b * r / v)) / m.iz;
        let d = ((r - self.yaw_prev) / SIM_DT - model).clamp(-3.0, 3.0);
        self.yaw_prev = r;
        self.yaw_dist += (d - self.yaw_dist) * (SIM_DT / TRACK_DIST_TAU_S);
        -self.yaw_dist * m.iz / (m.a * cf)
    }

    /// 旧則（redesign 前の横指令）の 2 項 `(δ_pp + δ_ff, δ_hd)`。
    ///
    /// Pure Pursuit（幾何の厳密再構成）+ アンダーステア勾配 FF と、ヘディング/ヨーレート
    /// 減衰（安定化経路・速度スケジュール付き）。式は redesign 前のコードの逐語の写しで、
    /// 呼び出し側が `(pp + ff) + cs + hd + bias` の順で足すと旧コードとビット同一になる。
    /// 状態を持たない。
    #[allow(clippy::too_many_arguments)]
    fn legacy_terms(
        &self,
        plan: &Plan,
        perceived: &PerceivedSelf,
        stabilise: &PerceivedSelf,
        trajectory: &Trajectory,
        track: &Track,
        he_stab: f64,
        r_err: f64,
        kappa_path: f64,
    ) -> (f64, f64) {
        // 1) Pure Pursuit。aim 点を車両ローカルへ写して曲率を作る。
        //
        // TASK-2-26 §3: 幾何を厳密に再構成する。トラック系→車両系の回転角は
        // `he + atan(dt_ref/ds)`（トラジェクトリ接線がトラック接線からずれている分）。
        let he = perceived.heading_error;
        let aim_s = track.wrap_s(plan.aim_s);
        let veh_frame = track.frame_at(perceived.s);
        let veh_pos = veh_frame.position + veh_frame.lateral * perceived.t;
        let track_tan_yaw = (-veh_frame.tangent.z).datan2(veh_frame.tangent.x);
        let traj_heading = trajectory.heading_offset_at(perceived.s);
        let veh_yaw = track_tan_yaw + traj_heading + he;
        let forward_v = Vec3::new(veh_yaw.dcos(), 0.0, -veh_yaw.dsin());
        let left_v = Vec3::new(-veh_yaw.dsin(), 0.0, -veh_yaw.dcos());
        let aim_world = match &plan.offset {
            None => trajectory.world_at(aim_s, track),
            Some(po) => {
                let f = track.frame_at(aim_s);
                f.position + f.lateral * po.aim_t
            }
        };
        let diff = aim_world - veh_pos;
        let x_v = diff.dot(forward_v);
        let y_v = diff.dot(left_v);
        let alpha = y_v.datan2(x_v.max(1e-3));
        // 弦長が分母（`δ = atan(2L·sinα / L_chord)`）。
        let chord = (x_v * x_v + y_v * y_v).sqrt().max(1e-3);
        let delta_pp = (2.0 * self.wheelbase * alpha.dsin()).datan2(chord);

        // 2) アンダーステア勾配フィードフォワード（タイヤコンプライアンス項のみ）。
        let a_lat_demand = perceived.speed * perceived.speed * kappa_path;
        let delta_ff = clamp(
            K_UNDERSTEER * a_lat_demand,
            -self.max_steer_angle,
            self.max_steer_angle,
        );

        // 3) ヘディング / ヨーレート安定化（安定化経路）。開ループゲインの速度スケジュール付き。
        let gain_scale = loop_gain_scale(stabilise.speed, self.wheelbase);
        let delta_hd = -K_HEADING * gain_scale * he_stab - K_YAW_DAMP * gain_scale * r_err;
        (delta_pp + delta_ff, delta_hd)
    }

    /// Peak *reachable* torque during launch, not the distant catalog peak.
    /// Cover every intermediate map knot as well as the interpolated upper
    /// endpoint so an RPM increase across a torque hump stays conservative.
    fn drive_torque_bound(&self, speed: f64) -> f64 {
        let Some(start) = &self.start else {
            let Some(probe) = self.grid_torque.as_ref() else {
                return self.peak_drive_torque;
            };
            let Some((tach, slip)) = probe.observed else {
                return self.peak_drive_torque;
            };
            if self.current_gear != 1 || !speed.is_finite() || slip >= 0.06 {
                return self.peak_drive_torque;
            }
            // Bound both engine and coupled-wheel RPM; retain the normal peak
            // conservatism as tyres begin to spin or the car leaves low speed.
            let rpm = tach.max(probe.idle).max(self.est_rpm(1, speed + 1.8)) + probe.rpm_step;
            if !rpm.is_finite() {
                return self.peak_drive_torque;
            }
            let weight =
                (1.0 - smoothstep(0.06, 0.20, slip)) * (1.0 - smoothstep(0.62 * 24.0, 24.0, speed));
            return lerp(
                self.peak_drive_torque,
                peak_through_rpm(&probe.curve, rpm),
                weight,
            );
        };
        let rpm = self
            .est_rpm(1, speed + start.preview_mps)
            .max(start.idle_rpm);
        let rpm = start.road.map_or(rpm, |tach| rpm.max(tach.rpm));
        let reachable = peak_through_rpm(&start.torque_curve, rpm);
        // Ease back to the normal conservative estimate before a tall
        // first gear can reach racing speed. Formula keeps its own mapping.
        if start.road.is_some() {
            lerp(self.peak_drive_torque, reachable, start.road_weight(speed))
        } else {
            reachable
        }
    }

    /// トラクション制限フィードフォワード（PDC-3）。
    ///
    /// フルスロットルで現在ギアが要求する駆動力が、リアタイヤのグリップ円の
    /// 縦方向の残り（横力を摩擦円で差し引いたあと）を超えるとき、その比で
    /// スロットル上限を返す（超えないなら `1.0`）。**グリップは低めに、駆動力は
    /// ピークトルクで高めに見積もる**（保守側）。`v_target` は変えない。
    fn traction_throttle_cap(&self, speed: f64, kappa_path: f64, yaw_rate: f64, mu_s: f64) -> f64 {
        let v = speed.max(0.0);

        // 縦方向に使えるリア軸グリップ [N]。車軸荷重移動 + その地点で横に使う分
        // （`max(v²·|κ_path|, |v·r|)`）を摩擦楕円で差し引いたあとの残り。バンクは [`SpeedProfile`]
        // の担当なので中立値（0.0）で評価する。路面グリップは `mu_s`
        // （TASK-4-4 F1 スロット・Phase 4 では常に 1.0）。
        let a_lat = traction_lateral_accel(v, kappa_path, yaw_rate);
        // A straight launch can spend part of the 20% cornering reserve.
        // Taper from 0.80 * 1.16 = 0.928 down to 0.80, and immediately
        // withdraw up to half the demand as measured wheelspin rises.
        let (scale, cut) = self
            .start
            .as_ref()
            .and_then(|start| {
                let tach = start.road?;
                let w = start.road_weight(v);
                Some((
                    1.0 + w * (1.16 - 1.0),
                    1.0 - 0.5 * smoothstep(0.06, 0.20, tach.spin) * w,
                ))
            })
            .unwrap_or((1.0, 1.0));
        let long_avail = self
            .envelope
            .driven_axles_long_force(v, 0.0, mu_s * scale, a_lat)
            * cut;

        // 現在ギアでフルスロットルが要求する駆動力（ピークトルクで保守的に）。
        let gi = (self.current_gear.max(1) as usize - 1).min(self.gear_ratios.len() - 1);
        let drive_full = self.drive_torque_bound(v)
            * self.gear_ratios[gi]
            * self.final_drive
            * self.driveline_eff
            / self.tyre_radius.max(1e-3);

        if drive_full > long_avail && drive_full > 1.0 {
            saturate(long_avail / drive_full)
        } else {
            1.0
        }
    }

    /// タイヤ限界ブレーキフィードフォワード（TASK-2-18・(M2) 是正）。
    ///
    /// 速度誤差の比例制御だけではペダルが 1.0 に張り付いて前輪をロックさせる。
    /// タイヤが受け止められる減速度 `tyre_brake_decel` を、ペダル全開が発生させる
    /// 減速度 `max_brake_decel` で割ると「タイヤ限界をちょうど使い切る開度」になる
    /// （`sim-vehicle` はブレーキトルクをペダル開度に線形に与えるので、これはモデルの
    /// 反転であってフィットではない）。**`v_target` には一切触らない**
    /// （Planner + SpeedProfile が唯一の権限。ここは「いま何割踏んでよいか」だけを決める）。
    /// バンクは [`SpeedProfile`] の担当なので中立値（0.0）で評価する。路面グリップは
    /// `mu_s`（TASK-4-4 F1 スロット・Phase 4 では常に 1.0）。
    fn tyre_brake_pedal_cap(&self, speed: f64, kappa_traj: f64, mu_s: f64, wake: AeroWake) -> f64 {
        let v = speed.max(0.0);
        let a_lat = v * v * kappa_traj.abs();
        let a_tyre = if wake == AeroWake::NEUTRAL {
            self.envelope.tyre_brake_decel(v, 0.0, mu_s, a_lat)
        } else {
            let adjusted = crate::braking::adjusted_envelope(&self.envelope, wake);
            self.envelope
                .tyre_brake_decel(v, 0.0, mu_s, a_lat)
                .min(adjusted.tyre_brake_decel(v, 0.0, mu_s, a_lat))
        };
        let a_full = self.envelope.max_brake_decel;
        if a_tyre < a_full && a_full > 1.0e-6 {
            saturate(A_BRAKE_UTIL * a_tyre / a_full)
        } else {
            1.0
        }
    }

    /// 現在速度から推定エンジン回転数 [rpm]。`gear` は前進ギア番号（1..=n）。
    fn est_rpm(&self, gear: i8, speed: f64) -> f64 {
        if gear < 1 {
            return 0.0;
        }
        let ratio = self.gear_ratios[(gear as usize - 1).min(self.gear_ratios.len() - 1)];
        let wheel_rps = speed / self.tyre_radius.max(1e-3) / (2.0 * std::f64::consts::PI);
        wheel_rps * ratio * self.final_drive * 60.0
    }

    /// 変速の状態機械（`limiter_rpm` 割合 + 最小滞在時間ヒステリシス）。
    fn update_gear(&mut self, speed: f64) {
        let n = self.gear_ratios.len() as i8;
        if self.gear_dwell >= self.min_gear_dwell {
            let cur = self.est_rpm(self.current_gear, speed);
            if self.current_gear < n && cur > UPSHIFT_FRACTION * self.limiter_rpm {
                self.current_gear += 1;
                self.start = None;
                self.grid_torque = None;
                self.gear_dwell = 0;
            } else if self.current_gear > 1 {
                let post = self.est_rpm(self.current_gear - 1, speed);
                if cur < DOWNSHIFT_TRIGGER_FRACTION * self.limiter_rpm
                    && post < DOWNSHIFT_TARGET_FRACTION * self.limiter_rpm
                {
                    self.current_gear -= 1;
                    self.gear_dwell = 0;
                }
            }
        }
        self.gear_dwell = self.gear_dwell.saturating_add(1);
    }
}

/// トレイルブレーキングによるブレーキ権限の残存割合。
///
/// TASK-2-32（Architect 承認 2026-09-18）: [`Controller::update`] の
/// トレイルブレーキング乗数（旧・インライン計算）と `planner.rs` が使う
/// [`deliverable_brake_decel`] が同一式を共有するための抽出。式そのものは
/// 変えていない（`Controller::update` の出力はビット不変）。
pub(crate) fn trail_brake_factor(kappa_traj: f64, braking_skill: f64) -> f64 {
    let trail = lerp(1.0, TRAIL_MIN, saturate(kappa_traj.abs() / KAPPA_TRAIL));
    let reduction = (1.0 - trail) * lerp(1.0, 0.6, braking_skill);
    1.0 - reduction
}

/// ドライバーが実際に引き渡せる制動減速度 [m/s²]。
///
/// TASK-2-32（Architect 承認 2026-09-18）: `planner.rs::plan_brake_decel`（TASK-2-31
/// 監査が発見した自己整合性欠陥の当事者）が、[`Controller::tyre_brake_pedal_cap`] の
/// `A_BRAKE_UTIL` キャップと [`trail_brake_factor`] のトレイル derate を**知らずに**
/// タイヤ縦限界の満額でブレーキングポイントを計算していた。Planner はこの関数を
/// 呼ぶことで、Controller が構造的に出せる量と整合したブレーキングポイントを計算する。
/// `speed.rs::brake_decel` と同型に drag をペダルとは独立に加える。
pub(crate) fn deliverable_brake_decel(
    env: &PerformanceEnvelope,
    v: f64,
    kappa_traj: f64,
    braking_skill: f64,
    mu_s: f64,
) -> f64 {
    let v = v.max(0.0);
    let a_lat = v * v * kappa_traj.abs();
    let a_tyre = env
        .tyre_brake_decel(v, 0.0, mu_s, a_lat)
        .min(env.max_brake_decel);
    let drag = 0.5 * AIR_DENSITY * v * v * env.cd_a;
    A_BRAKE_UTIL * a_tyre * trail_brake_factor(kappa_traj, braking_skill.clamp(0.0, 1.0))
        + drag / env.mass_kg
}

/// トラクション上限が差し引く横加速度 [m/s²] = `max(v²·|κ_path|, |v·r|)`。
/// 計画経路の横需要と、知覚した実横加速度（ヨーレート由来）の大きいほう。
/// Overtaking v3 A1: the share of the rear grip a fully tyre-saving driver leaves unused on
/// the throttle.
pub(crate) const TRACTION_SAVE: f64 = 0.12;

fn traction_lateral_accel(speed: f64, kappa_path: f64, yaw_rate: f64) -> f64 {
    let v = speed.max(0.0);
    (v * v * kappa_path.abs()).max((v * yaw_rate).abs())
}

// Under trail braking the rear can break away before steering catches up.
// Anticipate only when slip and excess yaw are growing in the same direction.
fn braking_slip_lead(beta: f64, yaw_error: f64, speed: f64, brake: f64) -> f64 {
    COUNTERSTEER_LEAD_TAU
        * smoothstep(0.10, 0.30, brake)
        * smoothstep(0.06, 0.12, beta.abs())
        * smoothstep(0.10, 0.30, yaw_error * beta.signum())
        * smoothstep(crate::rejoin::REJOIN_SETTLE_SPEED_MPS, 20.0, speed)
}

fn countersteer_gain(beta: f64, beta_lead: f64, beta_lim: f64, r_err: f64, speed: f64) -> f64 {
    if beta == 0.0 {
        return K_COUNTERSTEER;
    }
    // Give the original dead-zone transition its full range at every skill level.
    let slip_weight = smoothstep(
        COUNTERSTEER_BOOST_START_RAD.max(beta_lim + BETA_BLEND_RAD),
        COUNTERSTEER_BOOST_FULL_RAD,
        beta_lead.abs(),
    );
    // Project the yaw error onto the slip sign. Ease out the boost as yaw divergence ends.
    let divergence_weight = smoothstep(
        0.0,
        COUNTERSTEER_BOOST_FULL_YAW_ERROR_RADPS,
        r_err * beta.signum(),
    );
    let speed_weight = smoothstep(
        crate::rejoin::REJOIN_SETTLE_SPEED_MPS,
        COUNTERSTEER_BOOST_FULL_SPEED_MPS,
        speed,
    );
    lerp(
        K_COUNTERSTEER,
        K_COUNTERSTEER_DIVERGING,
        slip_weight
            * divergence_weight
            * speed_weight
            * smoothstep(0.0, BETA_BLEND_RAD, beta.abs()),
    )
}

/// Counts the ticks a car has pulled against the clutch without getting away. On a climb the
/// count survives a crawl above [`LAUNCH_STALL_SPEED_MS`], so the clutch does not reopen.
fn launch_stall_step(ticks: &mut u32, relapsed: &mut bool, speed: f64, pulling: bool, grade: f64) {
    let releasing = f64::from(*ticks) * SIM_DT > LAUNCH_STALL_DWELL_S;
    let hold =
        releasing && (grade > LAUNCH_HOLD_GRADE || (*relapsed && grade > LAUNCH_RELAPSE_GRADE));
    let stall_limit = if hold {
        LAUNCH_SPEED_MS
    } else {
        LAUNCH_STALL_SPEED_MS
    };
    if pulling && speed < stall_limit {
        *ticks = ticks.saturating_add(1);
    } else {
        *relapsed |= releasing;
        *ticks = 0;
    }
    if !pulling || speed >= LAUNCH_SPEED_MS {
        *relapsed = false;
    }
}

#[cfg(test)]
mod launch_stall_tests {
    use super::*;

    /// Stall long enough to release, then crawl: returns whether the count survives the crawl.
    fn release_then_crawl(ticks: &mut u32, relapsed: &mut bool, grade: f64) -> bool {
        for _ in 0..200 {
            launch_stall_step(ticks, relapsed, 0.0, true, grade);
        }
        launch_stall_step(ticks, relapsed, 0.8, true, grade);
        *ticks > 0
    }

    #[test]
    fn the_hold_depends_on_grade_and_on_an_earlier_failure() {
        let (mut ticks, mut relapsed) = (0, false);
        assert!(release_then_crawl(&mut ticks, &mut relapsed, 0.05));

        let (mut ticks, mut relapsed) = (0, false);
        assert!(!release_then_crawl(&mut ticks, &mut relapsed, 0.035));
        assert!(relapsed);
        assert!(release_then_crawl(&mut ticks, &mut relapsed, 0.035));

        // A lift or the brake clears both.
        launch_stall_step(&mut ticks, &mut relapsed, 0.8, false, 0.035);
        assert_eq!((ticks, relapsed), (0, false));

        // A gentle climb never holds, however often it fails.
        for _ in 0..3 {
            assert!(!release_then_crawl(&mut ticks, &mut relapsed, 0.02));
        }
    }
}

#[cfg(test)]
mod countersteer_tests {
    use super::*;

    #[test]
    fn near_edge_outward_slope_is_reduced_only_by_the_projected_excess() {
        let bounds = Some((-5.0, 5.0));
        for d in [-1.0, 1.0] {
            let cap =
                |s, t, heading| bounded_tracking_slope(s * d, bounds, t * d, heading * d, 30.0);
            assert_eq!(cap(0.16, 2.0, 0.10), 0.16 * d, "room to settle");
            assert_eq!(cap(-0.16, 5.4, 0.10), -0.16 * d, "inward recovery");
            assert_eq!(cap(0.16, 5.4, -0.10), 0.16 * d, "already moving inboard");
            let correction = d * cap(0.16, 5.0, 0.10);
            assert!(correction > 0.08 && correction < 0.12);
            assert_eq!(
                cap(0.02, 5.6, 0.10),
                0.0,
                "never reverse the requested heading"
            );
        }
        assert_eq!(bounded_tracking_slope(0.2, None, 9.0, 0.5, 30.0), 0.2);
    }

    #[test]
    fn preview_may_tighten_but_cannot_reopen_the_current_edge() {
        let bounds = Some((-7.05, 7.05));
        for sign in [-1.0, 1.0] {
            let aim = |q, shift| bounded_tracking_target(q * sign, shift * sign, bounds);
            assert_eq!(aim(8.6, 0.0), 7.05 * sign);
            assert_eq!(aim(8.6, -0.4), 7.05 * sign);
            assert_eq!(aim(7.0, -0.5), 6.5 * sign);
            assert_eq!(aim(8.5, -2.0), 6.5 * sign);
            assert_eq!(aim(3.0, 1.0), 4.0 * sign);
        }
        assert_eq!(bounded_tracking_target(9.0, -0.5, None), 8.5);
    }

    #[test]
    fn braking_lead_requires_divergence_and_fades_out_at_low_speed() {
        for sign in [-1.0, 1.0] {
            let lead = |b, r, v, pedal| braking_slip_lead(sign * b, sign * r, v, pedal);
            assert_eq!(lead(0.12, 0.30, 25.0, 0.30), COUNTERSTEER_LEAD_TAU);
            assert_eq!(lead(0.12, -0.30, 25.0, 0.30), 0.0);
            assert_eq!(lead(0.12, 0.30, 25.0, 0.0), 0.0);
            assert_eq!(lead(0.06, 0.30, 25.0, 0.30), 0.0);
            assert_eq!(lead(0.12, 0.30, 10.0, 0.30), 0.0);
            let partial = lead(0.09, 0.20, 25.0, 0.20);
            assert!(partial > 0.0 && partial < COUNTERSTEER_LEAD_TAU);
        }
    }

    #[test]
    fn high_yaw_does_not_switch_gain_at_zero_slip() {
        for sign in [-1.0, 1.0] {
            for beta in [-1e-9, 0.0, 1e-9] {
                let yaw = sign * 2.0;
                let lead = beta + COUNTERSTEER_LEAD_TAU * yaw;
                let gain = countersteer_gain(beta, lead, 0.12, yaw, 45.0);
                assert!((gain - K_COUNTERSTEER).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn boost_is_symmetric_and_respects_the_slip_and_dead_zone_boundaries() {
        for beta_lim in [0.096, 0.12, 0.144] {
            let start = COUNTERSTEER_BOOST_START_RAD.max(beta_lim + BETA_BLEND_RAD);
            for sign in [-1.0, 1.0] {
                let gain =
                    |slip| countersteer_gain(sign * 0.13, sign * slip, beta_lim, sign * 0.1, 45.0);
                assert_eq!(gain(start), K_COUNTERSTEER);
                assert_eq!(gain(0.20), K_COUNTERSTEER_DIVERGING);
                let middle = gain((start + 0.20) * 0.5);
                assert!((middle - 1.25).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn boost_eases_out_during_recovery_or_as_yaw_divergence_ends() {
        let gain = |r_err, speed| countersteer_gain(0.21, 0.22, 0.12, r_err, speed);
        assert_eq!(gain(0.2, 15.0), K_COUNTERSTEER);
        assert_eq!(gain(0.2, 20.0), K_COUNTERSTEER_DIVERGING);
        assert!((gain(0.2, 17.5) - 1.25).abs() < 1e-12);
        assert_eq!(gain(-0.2, 45.0), K_COUNTERSTEER);
        assert_eq!(gain(0.0, 45.0), K_COUNTERSTEER);
        assert!((gain(0.05, 45.0) - 1.25).abs() < 1e-12);
        assert_eq!(
            countersteer_gain(0.0, 0.22, 0.12, 2.0, 45.0),
            K_COUNTERSTEER
        );
    }
}

#[cfg(all(test, feature = "serde"))]
mod traction_cap_tests {
    use super::*;

    #[test]
    fn formula_grid_uses_reachable_torque_once_and_never_rearms_on_a_downshift() {
        let car = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/formula_x.spec.json"
        ))
        .unwrap();
        let mut c = Controller::new(&DriverModel::balanced(), &car);
        let default_limit = c.traction_throttle_cap(0.0, 0.0, 0.0, 1.0);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        c.prepare_grid(&car, false);
        let idle =
            sim_vehicle::powertrain::torque_at_rpm(&car.engine.torque_curve, car.engine.idle_rpm);
        assert_eq!(c.drive_torque_bound(0.0), idle);
        assert!(c.traction_throttle_cap(0.0, 0.0, 0.0, 1.0) > default_limit);
        for v in 0..50 {
            let bound = c.drive_torque_bound(v as f64);
            assert!(bound <= c.peak_drive_torque);
            assert!(bound <= c.drive_torque_bound(v as f64 + 1.0));
        }
        c.update_gear(50.0);
        assert_eq!(c.gear(), 2);
        c.gear_dwell = c.min_gear_dwell;
        c.update_gear(0.0);
        assert_eq!(c.gear(), 1);
        assert_eq!(c.traction_throttle_cap(0.0, 0.0, 0.0, 1.0), default_limit);
    }

    #[test]
    fn measured_launch_obeys_tachometer_and_fades_to_ordinary_peak() {
        let car = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        let mut c = Controller::new(&DriverModel::balanced(), &car);
        c.prepare_grid(&car, true);
        let idle = c.drive_torque_bound(0.0);
        let mut state = sim_vehicle::Vehicle::new(car.clone(), sim_math::Vec3::ZERO, 0.0)
            .unwrap()
            .state()
            .clone();
        state.engine_rpm = car.engine.limiter_rpm;
        c.observe_grid(&state);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        assert!(c.peak_drive_torque > idle);
        state.engine_rpm = car.engine.idle_rpm;
        c.observe_grid(&state);
        assert_eq!(c.drive_torque_bound(24.0), c.peak_drive_torque);
        let free = c.traction_throttle_cap(12.0, 0.0, 0.0, 1.0);
        state.wheels[2].slip_ratio = 0.20;
        c.observe_grid(&state);
        assert!(c.traction_throttle_cap(12.0, 0.0, 0.0, 1.0) < free);
        c.update_gear(55.0);
        assert!(c.start.is_none());
        c.observe_grid(&state);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
    }

    #[test]
    fn observed_grid_uses_tach_without_arming_clutch_or_grip_aids() {
        let car = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        let mut c = Controller::new(&DriverModel::balanced(), &car);
        c.prepare_observed_grid_torque(&car);
        assert!(c.start.is_none());
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        c.grid_torque.as_mut().unwrap().observed = Some((car.engine.idle_rpm, 0.0));
        assert!(c.drive_torque_bound(0.0) < c.peak_drive_torque);
        c.grid_torque.as_mut().unwrap().observed = Some((car.engine.idle_rpm, 0.25));
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        c.grid_torque.as_mut().unwrap().observed = Some((car.engine.limiter_rpm, 0.0));
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        c.update_gear(50.0);
        assert!(c.grid_torque.is_none());
    }

    #[test]
    fn observed_grid_sensors_and_exit_do_not_override_grip_or_rearm() {
        let car = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/road_m2.spec.json"
        ))
        .unwrap();
        let mut c = Controller::new(&DriverModel::balanced(), &car);
        c.prepare_observed_grid_torque(&car);
        let mut s = sim_vehicle::Vehicle::new(car.clone(), sim_math::Vec3::ZERO, 0.0)
            .unwrap()
            .state()
            .clone();
        s.engine_rpm = car.engine.idle_rpm;
        for w in &mut s.wheels {
            w.grounded = true;
            w.slip_ratio = 0.0;
            w.spin = 0.0;
        }
        c.observe_grid(&s);
        let low = c.drive_torque_bound(0.0);
        assert!(
            (low - car.engine.torque_curve[0][1]).abs() < c.peak_drive_torque
                && low < c.peak_drive_torque
        );
        let cap = c.traction_throttle_cap(0.0, 0.0, 0.0, 1.0);
        let expected = c.envelope.driven_axles_long_force(0.0, 0.0, 1.0, 0.0)
            / (low * c.gear_ratios[0] * c.final_drive * c.driveline_eff / c.tyre_radius);
        assert!((cap - expected.min(1.0)).abs() < 1e-10);
        s.wheels[0].spin = 200.0;
        c.observe_grid(&s);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        s.wheels[0].spin = 0.0;
        s.wheels[1].grounded = false;
        c.observe_grid(&s);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        s.wheels[1].grounded = true;
        s.wheels[2].slip_ratio = 0.10;
        c.observe_grid(&s);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        s.wheels[2].slip_ratio = 0.0;
        s.engine_rpm = f64::NAN;
        c.observe_grid(&s);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
        s.engine_rpm = car.engine.idle_rpm;
        c.exit_grid_torque();
        c.observe_grid(&s);
        assert_eq!(c.drive_torque_bound(0.0), c.peak_drive_torque);
    }

    fn controller() -> Controller {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("gt_proto_a loads");
        let mut c = Controller::new(&DriverModel::balanced(), &params);
        c.current_gear = 6;
        c
    }

    /// `|v·r| ≤ v²|κ|` のとき旧式（`v²|κ|` のみ）と一致する。
    #[test]
    fn equals_old_cap_when_yaw_demand_is_not_larger() {
        let c = controller();
        let (v, kappa) = (60.0, 0.004);
        let r = 0.5 * v * kappa; // |v·r| = 0.5·v²κ
        for r in [0.0, r, -r, v * kappa, -v * kappa] {
            let old = {
                let a = v * v * f64::abs(kappa);
                let avail = c.envelope.rear_axle_long_force(v, 0.0, 1.0, a);
                let gi = c.current_gear as usize - 1;
                let full =
                    c.peak_drive_torque * c.gear_ratios[gi] * c.final_drive * c.driveline_eff
                        / c.tyre_radius;
                if full > avail {
                    saturate(avail / full)
                } else {
                    1.0
                }
            };
            assert_eq!(c.traction_throttle_cap(v, kappa, r, 1.0), old, "r={r}");
        }
    }

    /// `|v·r|` が大きければ上限は下がり（sign 対称）、上げることはない。
    #[test]
    fn lowers_cap_when_yaw_demand_is_larger_and_never_raises() {
        let c = controller();
        let (v, kappa) = (60.0, 0.0);
        let base = c.traction_throttle_cap(v, kappa, 0.0, 1.0);
        let mut prev = base;
        for r in [0.02, 0.05, 0.1, 0.2, 0.4] {
            let cap = c.traction_throttle_cap(v, kappa, r, 1.0);
            assert!(cap <= prev + 1e-12, "r={r} cap={cap} prev={prev}");
            assert_eq!(
                cap,
                c.traction_throttle_cap(v, kappa, -r, 1.0),
                "sign symmetric"
            );
            prev = cap;
        }
        assert!(
            prev < base,
            "large |v·r| must lower the cap: {prev} vs {base}"
        );
        // 経路曲率が支配する側でも、ヨーレートが小さければ値は変わらない。
        for (k, r) in [(0.01, 0.1), (0.005, 0.0)] {
            let with = c.traction_throttle_cap(v, k, r, 1.0);
            let kappa_only = c.traction_throttle_cap(v, k, 0.0, 1.0);
            assert_eq!(with, kappa_only, "k={k} r={r}");
        }
    }

    #[test]
    fn lateral_accel_is_the_larger_of_the_two_terms() {
        assert_eq!(traction_lateral_accel(50.0, 0.002, 0.0), 5.0);
        assert_eq!(traction_lateral_accel(50.0, 0.002, 0.2), 10.0);
        assert_eq!(traction_lateral_accel(50.0, -0.002, -0.2), 10.0);
        assert_eq!(traction_lateral_accel(-5.0, 0.01, 0.3), 0.0);
    }
}

#[cfg(test)]
mod longitudinal_law_tests {
    use super::*;

    /// 契約 `docs/controller-throttle-law.md` 検証 1: 目標より `E_FULL_MS` 以上遅ければ
    /// 速度によらず全開（旧 P 則は 50 m/s で e ≥ 23 m/s が必要だった）。
    #[test]
    fn throttle_is_flat_out_when_two_ms_or_more_below_target() {
        for e in [2.0, 2.5, 10.0, 50.0] {
            assert_eq!(
                longitudinal_demand(LongMode::Throttle, e),
                (1.0, 0.0),
                "e={e}"
            );
        }
    }

    /// (DEADBAND, E_FULL) の内側は誤差に線形（傾き 1/E_FULL、速度に依存しない）。
    #[test]
    fn throttle_is_linear_inside_the_last_two_ms() {
        for e in [0.31, 0.5, 1.0, 1.5, 1.99] {
            let (thr, brk) = longitudinal_demand(LongMode::Throttle, e);
            assert!((thr - e / 2.0).abs() < 1e-12, "e={e} thr={thr}");
            assert_eq!(brk, 0.0);
            assert!(thr < 1.0);
        }
        // 負の誤差（モードがまだ Throttle の履歴域内）は 0 に飽和。
        assert_eq!(longitudinal_demand(LongMode::Throttle, -0.2).0, 0.0);
    }

    /// Brake 経路・Coast は不変（`saturate(K_BRAKE·(−e)/BRAKE_SCALE_MS)`）。
    #[test]
    fn brake_path_and_coast_are_unchanged() {
        for e in [-0.4, -1.0, -4.0, -8.0, -30.0] {
            let (thr, brk) = longitudinal_demand(LongMode::Brake, e);
            assert_eq!(thr, 0.0);
            assert_eq!(brk, saturate(1.4 * (-e) / 8.0), "e={e}");
        }
        assert_eq!(longitudinal_demand(LongMode::Coast, 5.0), (0.0, 0.0));
    }

    /// 不変条件（陰性）: e の小さい高速域で旧 P 則と違い、`e = 1 m/s` は速度に関わらず 0.5。
    #[test]
    fn throttle_demand_does_not_depend_on_speed() {
        // 旧則 2.2·1/50 = 0.044、新則 0.5。
        assert!((longitudinal_demand(LongMode::Throttle, 1.0).0 - 0.5).abs() < 1e-12);
    }
}

#[cfg(test)]
mod blend_tests {
    use super::*;

    /// ブレンド重み `w = smoothstep(45, 55, v)`: 45 m/s 以下で厳密に 0、55 m/s 以上で厳密に 1、
    /// 間は単調で `(0, 1)`（Amendment 2 項目 1 の固定定数）。
    #[test]
    fn blend_weight_is_exactly_zero_below_45_and_one_above_55() {
        assert_eq!((BLEND_V_LO_MS, BLEND_V_HI_MS), (45.0, 55.0));
        for v in [-3.0, 0.0, 20.0, 44.999, 45.0] {
            assert_eq!(smoothstep(BLEND_V_LO_MS, BLEND_V_HI_MS, v), 0.0, "v={v}");
        }
        for v in [55.0, 55.001, 70.0, 90.0] {
            assert_eq!(smoothstep(BLEND_V_LO_MS, BLEND_V_HI_MS, v), 1.0, "v={v}");
        }
        let mut prev = 0.0;
        for i in 1..100 {
            let w = smoothstep(BLEND_V_LO_MS, BLEND_V_HI_MS, 45.0 + 0.1 * f64::from(i));
            assert!(w > prev && w < 1.0, "i={i} w={w}");
            prev = w;
        }
        assert!((smoothstep(BLEND_V_LO_MS, BLEND_V_HI_MS, 50.0) - 0.5).abs() < 1e-12);
    }
}

#[cfg(all(test, feature = "serde"))]
mod safe_brake_tests {
    use super::*;
    use sim_line::{Corridor, SpeedProfile};
    use sim_track::load_track;

    /// A nearly straight stretch of Aoyama (about 350 m to 900 m).
    const STRAIGHT_S: f64 = 500.0;

    struct Fx {
        controller: Controller,
        track: Track,
        trajectory: Trajectory,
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
        // Only to prove the line builds; the Controller does not read the profile.
        let envelope = PerformanceEnvelope::from_params(&params);
        let _ = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        Fx {
            controller: Controller::new(&DriverModel::balanced(), &params),
            track,
            trajectory,
        }
    }

    /// Runs 90 ticks at speed `v` with the target `v - 0.1` (inside the dead band, so the
    /// proportional law asks for no brake) and returns the last brake pedal.
    fn settle_brake(fx: &mut Fx, v: f64, safe_brake_decel: Option<f64>) -> f64 {
        let perceived = PerceivedSelf {
            s: STRAIGHT_S,
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        let mut plan = Plan::zeroed();
        plan.v_target = v - 0.1;
        plan.safe_brake_decel = safe_brake_decel;
        let mut rng = Rng::from_seed(7);
        let state = DriverState::initial();
        let mut brake = 0.0;
        for _ in 0..90 {
            brake = fx
                .controller
                .update(
                    &plan,
                    &perceived,
                    &perceived,
                    &fx.trajectory,
                    &fx.track,
                    &state,
                    &mut rng,
                    AeroWake::NEUTRAL,
                )
                .brake;
        }
        brake
    }

    #[test]
    fn without_a_violated_bound_the_brake_law_is_unchanged() {
        let mut f = fx();
        assert_eq!(settle_brake(&mut f, 50.0, None), 0.0);
    }

    /// N1: `v > v_S` commands the pedal that yields `a_b` even when the speed error is
    /// inside the dead band, and never more than the tyre cap.
    #[test]
    fn a_violated_bound_commands_the_pedal_for_a_b() {
        let mut f = fx();
        let v = 50.0;
        let a_full = f.controller.envelope.max_brake_decel;
        let cap = f
            .controller
            .tyre_brake_pedal_cap(v, 0.0, 1.0, AeroWake::NEUTRAL);
        let a_b = 0.5 * a_full * cap;
        let brake = settle_brake(&mut f, v, Some(a_b));
        assert!(
            (brake - a_b / a_full).abs() < 1e-9,
            "brake {brake} vs a_b/a_full {}",
            a_b / a_full
        );
        assert!(brake > 0.2, "a clearly positive pedal: {brake}");
    }

    /// N1: the tyre brake cap stays the ceiling of the feed-forward.
    #[test]
    fn the_feed_forward_never_exceeds_the_tyre_cap() {
        let mut f = fx();
        let v = 50.0;
        let cap = f
            .controller
            .tyre_brake_pedal_cap(v, 0.0, 1.0, AeroWake::NEUTRAL);
        // A deceleration far above anything the tyres deliver.
        let brake = settle_brake(&mut f, v, Some(1.0e3));
        assert!(brake <= cap + 1e-12, "brake {brake} > cap {cap}");
        assert!((brake - cap).abs() < 1e-9, "saturates at the cap: {brake}");
    }

    /// N1: the feed-forward is a floor; a harder proportional demand is kept.
    #[test]
    fn the_proportional_law_still_wins_when_it_asks_for_more() {
        let mut f = fx();
        let v = 50.0;
        let perceived = PerceivedSelf {
            s: STRAIGHT_S,
            speed: v,
            ..PerceivedSelf::zeroed()
        };
        let mut plan = Plan::zeroed();
        plan.v_target = v - 12.0; // e = -12: K_BRAKE e / 8 saturates the pedal
        plan.safe_brake_decel = Some(1.0);
        let mut rng = Rng::from_seed(7);
        let state = DriverState::initial();
        let mut brake = 0.0;
        for _ in 0..90 {
            brake = f
                .controller
                .update(
                    &plan,
                    &perceived,
                    &perceived,
                    &f.trajectory,
                    &f.track,
                    &state,
                    &mut rng,
                    AeroWake::NEUTRAL,
                )
                .brake;
        }
        let floor = 1.0 / f.controller.envelope.max_brake_decel;
        assert!(brake > floor + 0.3, "{brake} vs feed-forward floor {floor}");
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
