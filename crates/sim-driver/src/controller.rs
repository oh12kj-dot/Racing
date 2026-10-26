//! Controller 層 — Pure Pursuit + 曲率フィードフォワード + 逆操舵 + 縦方向 + 変速。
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

use crate::model::{DriverModel, DriverState};
use crate::perception::PerceivedSelf;
use crate::planner::Plan;
use crate::SIM_DT;
use sim_line::{PerformanceEnvelope, Trajectory};
use sim_math::{approach_exponential, clamp, lerp, move_towards, saturate, smoothstep, Rng, Vec3};
use sim_track::Track;
use sim_vehicle::{AeroWake, ControlInput, VehicleParams, AIR_DENSITY};

/// 逆操舵が立ち上がる車体スリップ角の基準 [rad]。`cornering_skill` でスケールする。
const BETA_LIMIT_RAD: f64 = 0.12;
/// 逆操舵ゲイン（road wheel angle [rad] / スリップ角 [rad]）。
const K_COUNTERSTEER: f64 = 0.9;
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
/// スロットル P ゲイン（速度誤差 [m/s] / 実効速度 [m/s]）。
const K_THROTTLE: f64 = 2.2;
/// ブレーキ P ゲイン。
const K_BRAKE: f64 = 1.4;
/// ブレーキ誤差の正規化スケール [m/s]。
const BRAKE_SCALE_MS: f64 = 8.0;
/// ペダル・スロットルのデッドバンド [m/s]（ヒステリシス付き）。
const DEADBAND_MS: f64 = 0.3;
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

/// 操舵の腕の一次遅れ時定数 [s]（precision 依存）。横制御の設計モデルの `τ_s` と共有する。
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

/// Controller 層の状態。
pub struct Controller {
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
    long_mode: LongMode,
    current_gear: i8,
    gear_dwell: u32,
    min_gear_dwell: u32,
    stall_ticks: u32,
}

impl Controller {
    /// `model` からゲイン、`params` から車両定数を写して構築する。
    pub fn new(model: &DriverModel, params: &VehicleParams) -> Controller {
        Controller {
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
            precision: model.precision().clamp(0.0, 1.0),
            cornering_skill: model.cornering_skill.clamp(0.0, 1.0),
            braking_skill: model.braking_skill.clamp(0.0, 1.0),
            consistency: model.consistency.clamp(0.0, 1.0),
            prev_steer: 0.0,
            steer_filt: 0.0,
            steer_noise: 0.0,
            prev_throttle: 0.0,
            prev_brake: 0.0,
            long_mode: LongMode::Coast,
            current_gear: 1,
            gear_dwell: u32::MAX / 2,
            min_gear_dwell: (MIN_GEAR_DWELL_S / SIM_DT).ceil() as u32,
            stall_ticks: 0,
        }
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
        // ================= 横方向 =================
        // 1) Pure Pursuit。aim 点を車両ローカルへ写して曲率を作る。
        //
        // TASK-2-26 §3: 幾何を厳密に再構成する。旧実装は aim 点のトラック系成分
        // `(lon, lat)`（`lon`=弧長・`lat`=トラック横オフセット差）を `he`（トラジェクトリ
        // 接線基準のヨー誤差）**だけ**で回転していたが、トラック系→車両系の回転角は
        // `he + atan(dt_ref/ds)`（トラジェクトリ接線がトラック接線からずれている分）
        // でなければならない。この項の欠落が直線区間の定常横オフセットと K-7 の
        // 曲率追従不足を同時に生んでいた（Architect 裁定 TASK-2-25/2-26）。
        let he = perceived.heading_error;
        // Planner がクランプ済みの aim_s を渡すが、ラップ済みであることをここでも保証する。
        let aim_s = track.wrap_s(plan.aim_s);

        // 1-1) 車両のワールド位置・ワールドヨーを真値（perceived）から再構成する。
        //      ヨーの再構成は `driver.rs::assemble_truth` の逆演算
        //      （`heading_error = yaw - track_tan_yaw - traj_heading`）。
        let veh_frame = track.frame_at(perceived.s);
        let veh_pos = veh_frame.position + veh_frame.lateral * perceived.t;
        let track_tan_yaw = (-veh_frame.tangent.z).atan2(veh_frame.tangent.x);
        let traj_heading = trajectory.heading_offset_at(perceived.s);
        let veh_yaw = track_tan_yaw + traj_heading + he;
        // 車両ローカル前方/左方向（水平面 XZ・+Y 上・右手系。`sim_vehicle::VehicleState`
        // の `yaw()`＝`atan2(-forward.z, forward.x)` と同じ規約）。
        let forward_v = Vec3::new(veh_yaw.cos(), 0.0, -veh_yaw.sin());
        let left_v = Vec3::new(-veh_yaw.sin(), 0.0, -veh_yaw.cos());

        // 1-2) aim 点のワールド座標。TASK-4-4 A-5: オフセット経路が有効なら Planner が
        // クランプ済みの横位置（`po.aim_t`）を使う。`None` は既存 API を逐語で呼ぶ
        // （トラジェクトリの `t_at` がラップ済み）。
        let aim_world = match &plan.offset {
            None => trajectory.world_at(aim_s, track),
            Some(po) => {
                let f = track.frame_at(aim_s);
                f.position + f.lateral * po.aim_t
            }
        };
        let diff = aim_world - veh_pos;
        let x_v = diff.dot(forward_v);
        let y_v = diff.dot(left_v); // + が左（車両ローカル）
        let alpha = y_v.atan2(x_v.max(1e-3));

        // 1-3) Pure Pursuit の分母は弦長（`δ = atan(2L·sinα / L_chord)` の定義どおり）。
        //      弧長 `plan.lookahead_m` ではない（K-7 のような高曲率区間では両者が
        //      大きく乖離する）。
        let chord = (x_v * x_v + y_v * y_v).sqrt().max(1e-3);
        let delta_pp = (2.0 * self.wheelbase * alpha.sin()).atan2(chord);

        // 2) アンダーステア勾配フィードフォワード（TASK-2-26 Phase B）。
        //
        // 旧: `atan(L·κ) + K_UNDERSTEER·a_lat`。Ackermann 項 `atan(L·κ)` はスリップ角ゼロの
        // プラント（TASK-2-2 の運動学自転車）でだけ正しく、実タイヤでは高速コーナーで
        // 舵不足になる（`δ = L/R + K_us·a_lat`）ため足していた（TASK-2-3 PDC-5）。
        // **TASK-2-26 §3 が Pure Pursuit（`delta_pp`）を厳密な幾何再構成にしたことで、
        // `delta_pp` 自体が完全な運動学的 Ackermann 角 `L·κ` を供給するようになった**
        // （Architect 裁定・TASK-2-26 Phase 2/TASK-2-27 Phase A: K-7 頂点で実測
        // `delta_pp ≈ 1.10·L·κ`）。`atan(L·κ)` をここに残すと**曲率権限が二重供給**され、
        // K-7 全域で +0.1〜0.2 rad（フルロックの 20〜45%）の持続的な切り増しを生み、
        // 51 セル robustness sweep で新規スピン 6 件を引き起こした（TASK-2-26 Phase 1
        // 実装報告）。フィードフォワードに残すのは**タイヤコンプライアンス項のみ**
        // （`delta_pp` が供給しない、要求横加速度に比例したアンダーステア勾配）。
        // TASK-4-4 A-5: オフセット経路が有効なら `kappa_path`（平行オフセット項 +
        // `Δt''`）を使う。`None` は既存の基準線曲率を逐語で使う。
        let kappa_path = match &plan.offset {
            None => trajectory.curvature_at(perceived.s),
            Some(po) => po.lateral.kappa_path(track, trajectory, perceived.s),
        };
        let a_lat_demand = perceived.speed * perceived.speed * kappa_path;
        let delta_ff = clamp(
            K_UNDERSTEER * a_lat_demand,
            -self.max_steer_angle,
            self.max_steer_angle,
        );

        // 目標ヨーレート（レーシングライン基準）。**安定化経路の s** で曲率を評価する。
        //
        // TASK-2-4 Phase 2 step (0): `kappa_traj` は予見経路の `perceived.s`
        // （`reaction_time` 遅延・既定 0.20 s）由来。これはフィードフォワード
        // （`delta_ff`）には適切だが、`delta_hd` / `delta_cs` は安定化ループの一部なので
        // 予見遅延を持ち込むのは誤り（desired yaw rate は decision ではなく stabilisation
        // 量）。Aoyama T3 では両者の差は小さい（基準線が滑らかな R≈90 弧）が、進入曲率
        // ランプが急なヘアピン等では効く。
        //
        // TASK-4-4 A-5（是正 9）: `Some` のときは入力だけを経路相対にする
        // （`delta_hd`/`delta_cs` の式・ゲインは無変更）。`he_stab` は「基準線
        // ヘディング」ではなく「オフセット経路のヘディング」を 0 とする heading_error。
        let (he_stab, desired_yaw_rate) = match &plan.offset {
            None => {
                let kappa_stab = trajectory.curvature_at(stabilise.s);
                (stabilise.heading_error, stabilise.speed * kappa_stab)
            }
            Some(po) => {
                let h = trajectory.heading_offset_at(stabilise.s);
                let dpsi = (h.tan() + po.lateral.dt1(track, stabilise.s)).atan() - h;
                let kappa_path_stab = po.lateral.kappa_path(track, trajectory, stabilise.s);
                (
                    stabilise.heading_error - dpsi,
                    stabilise.speed * kappa_path_stab,
                )
            }
        };
        // ヨーレート誤差 = 後軸ブレイクアウェイの最速指標。buildup 中は `beta` を約 1/4
        // 周期リードする。`delta_hd` の減衰項と `delta_cs` の位相進み項が共有する。
        let r_err = stabilise.yaw_rate - desired_yaw_rate;

        // 3) 逆操舵（TASK-1B-1 C-1 対策・必須）。安定化経路の beta を使う。
        //
        // TASK-2-4 Phase 2 step (1): (i) 位相進み — `beta` に `LEAD_TAU · r_err` を足して
        // 位相を進める（`r_err` は buildup 中 `beta` と同符号 = T3 診断で実測確認）。
        // (ii) デッドゾーンの膝を smoothstep で C1 化 — 従来の `(|beta| − beta_lim)` の
        // ハードなクリップは閾値跨ぎのたびに bang-bang になり ~1.4 Hz でエネルギーを
        // 注入していた（リミットサイクルのポンプ）。閾値より十分上では従来と漸近同一。
        let beta = stabilise.sideslip;
        let beta_lim = BETA_LIMIT_RAD * lerp(0.8, 1.2, self.cornering_skill);
        let beta_lead = beta + COUNTERSTEER_LEAD_TAU * r_err;
        let cs_gate = smoothstep(
            beta_lim - BETA_BLEND_RAD,
            beta_lim + BETA_BLEND_RAD,
            beta_lead.abs(),
        );
        let delta_cs = -K_COUNTERSTEER * cs_gate * (beta_lead - beta_lead.signum() * beta_lim);
        // スライド中はスロットル上限を絞る（無いと限界付近で素直にスピンする）。生の
        // スライド量 `beta` で計る（step (1) は `delta_cs` のみが対象。throttle は不変）。
        let excess = (beta.abs() - beta_lim).max(0.0);
        let throttle_slide_cap = 1.0 - SLIDE_CUT_DEPTH * saturate(excess / beta_lim);

        // 3b) ヘディング / ヨーレート安定化（安定化経路 = 短遅延）。
        //     heading_error + = 車体が目標より左 → 右へ戻す（road angle 負）。
        //     必要ヨーレート ≈ speed·κ_stab。それを超える分（`r_err`）だけ減衰する。
        //     Step C: 開ループゲインを速度によらず一定に保つスケジュール（低速で権限 +）。
        let gain_scale = loop_gain_scale(stabilise.speed, self.wheelbase);
        let delta_hd = -K_HEADING * gain_scale * he_stab - K_YAW_DAMP * gain_scale * r_err;

        // 4) 合成 → 正規化。road-wheel angle は + が左、steer 出力は + が右。
        let delta_target = delta_pp + delta_ff + delta_cs + delta_hd + state.mistake_steer_bias;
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

        // ================= 縦方向 =================
        let e = plan.v_target - perceived.speed;
        // デッドバンド + ヒステリシス。
        self.long_mode = match self.long_mode {
            LongMode::Throttle if e < -DEADBAND_MS => LongMode::Brake,
            LongMode::Brake if e > DEADBAND_MS => LongMode::Throttle,
            LongMode::Coast if e > DEADBAND_MS => LongMode::Throttle,
            LongMode::Coast if e < -DEADBAND_MS => LongMode::Brake,
            other => other,
        };
        let (mut throttle_raw, mut brake_raw) = match self.long_mode {
            LongMode::Throttle => (saturate(K_THROTTLE * e / perceived.speed.max(5.0)), 0.0),
            LongMode::Brake => (0.0, saturate(K_BRAKE * (-e) / BRAKE_SCALE_MS)),
            LongMode::Coast => (0.0, 0.0),
        };

        // タイヤ限界ブレーキフィードフォワード（TASK-2-18・(M2) 是正）。
        brake_raw = brake_raw.min(self.tyre_brake_pedal_cap(
            stabilise.speed,
            kappa_path,
            1.0,
            own_aero_wake,
        ));

        // トレイルブレーキング（§6）。下手なドライバーは進入で残せない。
        brake_raw *= trail_brake_factor(kappa_path, self.braking_skill);
        brake_raw = saturate(brake_raw + state.mistake_brake_bias);

        // スライド中のスロットル絞り。
        throttle_raw = throttle_raw.min(throttle_slide_cap);

        // トラクション制限フィードフォワード（PDC-3・Architect 承認 2026-09-09）。
        // フルスロットル要求がリアタイヤのグリップ円（縦方向の残り）を超えるときだけ
        // スロットル上限を絞る。**`v_target` には一切触らない**（Planner + SpeedProfile が
        // 唯一の権限。ここは「いま何割開けてよいか」だけを決める）。
        // バンク / 標高勾配の補正はしない（二重補正禁止。SpeedProfile の担当）。
        throttle_raw =
            throttle_raw.min(self.traction_throttle_cap(stabilise.speed, kappa_path, 1.0));

        // ★構造的保証: ペダルもレート制限を通す。
        let pedal_rate = lerp(3.0, 8.0, self.precision); // [1/s]
        let throttle = move_towards(self.prev_throttle, throttle_raw, pedal_rate * SIM_DT);
        let brake = move_towards(self.prev_brake, brake_raw, pedal_rate * SIM_DT);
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
        if speed < LAUNCH_STALL_SPEED_MS && throttle > 0.1 && brake < 0.05 {
            self.stall_ticks = self.stall_ticks.saturating_add(1);
        } else {
            self.stall_ticks = 0;
        }
        let stall_release = saturate(
            (f64::from(self.stall_ticks) * SIM_DT - LAUNCH_STALL_DWELL_S) / LAUNCH_STALL_RAMP_S,
        );
        let clutch = if speed < LAUNCH_SPEED_MS && self.current_gear == 1 {
            // 半クラッチ発進: バイト点から始めて LAUNCH_SPEED_MS で全接続へ閉じる。
            LAUNCH_CLUTCH_BITE * (1.0 - saturate(speed / LAUNCH_SPEED_MS)) * (1.0 - stall_release)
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

    /// トラクション制限フィードフォワード（PDC-3）。
    ///
    /// フルスロットルで現在ギアが要求する駆動力が、リアタイヤのグリップ円の
    /// 縦方向の残り（横力を摩擦円で差し引いたあと）を超えるとき、その比で
    /// スロットル上限を返す（超えないなら `1.0`）。**グリップは低めに、駆動力は
    /// ピークトルクで高めに見積もる**（保守側）。`v_target` は変えない。
    fn traction_throttle_cap(&self, speed: f64, kappa_traj: f64, mu_s: f64) -> f64 {
        let v = speed.max(0.0);

        // 縦方向に使えるリア軸グリップ [N]。車軸荷重移動 + その地点で横に使う分
        // （`v²·|κ|`）を摩擦楕円で差し引いたあとの残り。バンクは [`SpeedProfile`]
        // の担当なので中立値（0.0）で評価する。路面グリップは `mu_s`
        // （TASK-4-4 F1 スロット・Phase 4 では常に 1.0）。
        let a_lat = v * v * kappa_traj.abs();
        let long_avail = self.envelope.rear_axle_long_force(v, 0.0, mu_s, a_lat);

        // 現在ギアでフルスロットルが要求する駆動力（ピークトルクで保守的に）。
        let gi = (self.current_gear.max(1) as usize - 1).min(self.gear_ratios.len() - 1);
        let drive_full =
            self.peak_drive_torque * self.gear_ratios[gi] * self.final_drive * self.driveline_eff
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
