//! [`SpeedProfile`] — 弧長 `s` ごとの限界速度。物理由来。乱数を使わない。

use crate::{Stations, Trajectory};
use sim_math::DetMath;
use sim_track::surface::SurfaceCondition;
use sim_track::{Track, TrackCoord};
use sim_vehicle::{VehicleParams, AIR_DENSITY, GRAVITY};

/// 速度計画に必要な車両能力の要約。[`VehicleParams`] から一度だけ導出する。
///
/// `sim-line` が `sim-vehicle` に依存する唯一の理由。以降 `sim-vehicle` の型を
/// 持ち回らずに済むよう、必要な量だけをここへ写す。
///
/// **車軸荷重移動モデル（TASK-2-5）**: 点質量では「先に飽和する軸」が見えず、
/// 荷重移動の大きいコーナーで `v_cap` を系統的に過大に許していた（K-6 / K-7 / K-9）。
/// [`PerformanceEnvelope::max_lat_accel`] / [`PerformanceEnvelope::tyre_brake_decel`] /
/// [`PerformanceEnvelope::rear_axle_long_force`] が前後・左右の荷重移動と荷重感度つき
/// 実効 μ を織り込んで律速軸で速度天井を決める。これが本プロジェクトで
/// **グリップ像の唯一の出所**（旧 `MU_LOAD_DERATE` / `LOAD_RATIO_REF` / `MU_TRACTION` は廃止）。
#[derive(Clone, Copy, Debug)]
pub struct PerformanceEnvelope {
    /// 車両総質量 [kg]。
    pub mass_kg: f64,
    /// 基準摩擦係数 `mu0`（`p.tyre.mu0` を素で写す。路面グリップ倍率と荷重感度は
    /// 各メソッド内の [`PerformanceEnvelope::wheel_mu`] が適用する）。
    pub mu: f64,
    /// 抗力係数 × 前面投影面積 [m^2]。`F_drag = 0.5 ρ v² · cd_a`。
    pub cd_a: f64,
    /// 総ダウンフォース係数 × 前面投影面積 [m^2]。`cl_a_front + cl_a_rear` と厳密一致。
    pub cl_a_total: f64,
    /// フロントのダウンフォース係数 × 前面投影面積 [m^2]。
    pub cl_a_front: f64,
    /// リアのダウンフォース係数 × 前面投影面積 [m^2]。
    pub cl_a_rear: f64,
    /// ブレーキトルク上限による最大減速度 [m/s^2]（ダウンフォース・空力抗力を含まない）。
    pub max_brake_decel: f64,
    /// 駆動輪の最大出力 [W]（トルクカーブのピーク × 伝達効率）。
    pub max_power_w: f64,
    /// 抗力と駆動力が釣り合う終端速度 [m/s]。電子速度リミッター
    /// （`engine.speed_limiter_mps`）を持つ車はその値で頭打ち。
    pub v_max: f64,
    // --- 車軸荷重移動モデルの入力（TASK-2-5）---
    /// フロント軸の静的荷重配分 `0..1`。
    pub distribution_front: f64,
    /// 重心高 [m]。
    pub cg_height: f64,
    /// ホイールベース [m]。
    pub wheelbase: f64,
    /// フロントトレッド [m]。
    pub track_front: f64,
    /// リアトレッド [m]。
    pub track_rear: f64,
    /// タイヤ荷重感度係数 `LS`。`mu = mu0·grip / (1 + LS·(Fz/Fz_nom − 1))`。
    pub load_sensitivity: f64,
    /// 荷重感度の基準荷重 `Fz_nominal` [N]。
    pub fz_nominal_n: f64,
    /// 固定ブレーキバイアス = 前軸が受け持つ制動力の割合 `0..1`。
    ///
    /// `p.brakes.bias_front` をそのまま写す（`max_torque_*` の比ではない。
    /// `sim-vehicle` の `params.rs` が各輪トルクを `bias_front/ref_bias` で再スケールするため、
    /// **実現される前軸配分は厳密に `bias_front`**）。
    pub brake_bias_front: f64,
    /// Powered axle layout; used for the forward traction envelope only.
    pub drive_layout: sim_vehicle::DrivetrainLayout,
}

/// 荷重移動の不動点反復の回数（データ依存の打ち切りはしない = 決定性の保証）。
const AXLE_ITERS: u32 = 4;

/// 与えられた荷重移動入力での前後左右 4 分の 1 荷重と軸ごとの横力容量。
#[derive(Clone, Copy)]
struct AxleState {
    /// 全荷重に対するフロント軸の割合 `0..1`。
    frac_f: f64,
    /// 同・リア軸。
    frac_r: f64,
    /// フロント軸が支えられる横力の合計 [N]（外輪 + 内輪）。
    fy_f_max: f64,
    /// 同・リア軸 [N]。
    fy_r_max: f64,
}

impl PerformanceEnvelope {
    /// [`VehicleParams`] から導出する。
    pub fn from_params(p: &VehicleParams) -> PerformanceEnvelope {
        let mass_kg = p.mass.total_kg;
        let mu = p.tyre.mu0;
        let frontal_area = p.aero.frontal_area;
        let cd_a = p.aero.cd * frontal_area;
        let cl_a_front = p.aero.cl_front * frontal_area;
        let cl_a_rear = p.aero.cl_rear * frontal_area;
        let cl_a_total = cl_a_front + cl_a_rear;

        let tyre_radius = 0.5 * (p.tyre.front.radius + p.tyre.rear.radius);
        let brake_force =
            2.0 * (p.brakes.max_torque_front + p.brakes.max_torque_rear) / tyre_radius;
        let max_brake_decel = brake_force / mass_kg;

        // トルクカーブのピーク出力（Nm × rad/s）。
        let peak_engine_w = p
            .engine
            .torque_curve
            .iter()
            .map(|pt| pt[1] * pt[0] * (std::f64::consts::TAU / 60.0))
            .fold(0.0_f64, f64::max);
        let max_power_w = peak_engine_w * p.drivetrain.driveline_efficiency;

        // power = 0.5 ρ v³ cd_a を v について解く。
        let v_max = if cd_a > 0.0 && max_power_w > 0.0 {
            (2.0 * max_power_w / (AIR_DENSITY * cd_a)).dcbrt()
        } else {
            120.0
        };
        let v_max = if let Some(limiter_mps) = p.engine.speed_limiter_mps {
            v_max.min(limiter_mps)
        } else {
            v_max
        };

        let fz_nominal_n = p.tyre.nominal_load.unwrap_or(mass_kg * GRAVITY * 0.25);

        PerformanceEnvelope {
            mass_kg,
            mu,
            cd_a,
            cl_a_total,
            cl_a_front,
            cl_a_rear,
            max_brake_decel,
            max_power_w,
            v_max,
            distribution_front: p.mass.distribution_front,
            cg_height: p.mass.cg_height,
            wheelbase: p.dimensions.wheelbase,
            track_front: p.dimensions.track_front,
            track_rear: p.dimensions.track_rear,
            load_sensitivity: p.tyre.load_sensitivity,
            fz_nominal_n,
            brake_bias_front: p.brakes.bias_front,
            drive_layout: p.drivetrain.layout,
        }
    }

    /// 1 輪の荷重感度つき実効摩擦係数。
    ///
    /// **`sim_vehicle::tyre::effective_mu` と数式・クランプを逐語で一致させたコピー**
    /// （`sim-vehicle` は凍結のため写す。片方を変えたらもう片方も直すこと）:
    /// ```text
    /// ratio       = fz / fz_nominal_n
    /// denom       = 1 + LS·(ratio − 1)
    /// sensitivity = (1 / denom.max(0.2)).clamp(0.2, 2.0)
    /// mu_wheel    = mu · grip · sensitivity
    /// ```
    fn wheel_mu(&self, fz: f64, grip: f64) -> f64 {
        let ratio = fz / self.fz_nominal_n;
        let denom = 1.0 + self.load_sensitivity * (ratio - 1.0);
        let sensitivity = (1.0 / denom.max(0.2)).clamp(0.2, 2.0);
        self.mu * grip * sensitivity
    }

    /// The `v`/`bank` part of [`Self::axle_state_with`]: `(w_static, df_front, df_rear)`.
    #[inline]
    fn axle_pre(&self, v: f64, bank: f64) -> (f64, f64, f64) {
        let g_n = GRAVITY * bank.dcos(); // 路面法線方向の重力成分
        let w_static = self.mass_kg * g_n; // [N]
        let q = 0.5 * AIR_DENSITY * v * v;
        let df_front = q * self.cl_a_front;
        let df_rear = q * self.cl_a_rear;
        (w_static, df_front, df_rear)
    }

    /// The `a_lat` part of [`Self::axle_state_with`]: `m |a_lat| h / track` per axle.
    #[inline]
    fn axle_lat(&self, a_lat: f64) -> (f64, f64) {
        let a_lat = a_lat.abs();
        (
            self.mass_kg * a_lat * self.cg_height / self.track_front,
            self.mass_kg * a_lat * self.cg_height / self.track_rear,
        )
    }

    /// (3-a)〜(3-c): 与えられた荷重移動入力での軸ごとの容量を組む。
    ///
    /// `a_lat` は定常旋回の横加速度（`>= 0` を想定・`.abs()` で保険）。
    /// `a_long` は縦加速度で **正 = 制動（フロントへ荷重移動）/ 負 = 駆動（リアへ）**。
    /// 契約 (3-a) は制動側のみを書いているが、`rear_axle_long_force` を成立させるため
    /// 符号付きへ拡張した（駆動時はリアが増える）。それ以外は契約の式そのまま。
    ///
    /// The fixed-point loops pass the parts that do not change inside the loop, computed once
    /// by [`Self::axle_pre`] (`v`, `bank`) and [`Self::axle_lat`] (`a_lat`): the same operations
    /// in the same order on the same inputs as the single function before, so the same bits
    /// (`docs/sim-speedup.md` M1; `axle_tests` compares with that function verbatim).
    #[inline]
    fn axle_state_with(
        &self,
        pre: (f64, f64, f64),
        lat: (f64, f64),
        grip: f64,
        a_long: f64,
    ) -> AxleState {
        let (w_static, df_front, df_rear) = pre;

        // 前後（縦）荷重移動。正の a_long（制動）でフロントが増える。
        let dfz_x = self.mass_kg * a_long * self.cg_height / self.wheelbase;

        let fz_front = (w_static * self.distribution_front + df_front + dfz_x).max(0.0);
        let fz_rear = (w_static * (1.0 - self.distribution_front) + df_rear - dfz_x).max(0.0);

        let w_total = (fz_front + fz_rear).max(1.0);
        let frac_f = fz_front / w_total;
        let frac_r = fz_rear / w_total;

        // (3-b) 左右（横）荷重移動。ロール剛性配分は「軸荷重比に比例」と仮定する
        // （= 中立ロール配分。`PerformanceEnvelope` はサスペンションのばね定数を
        //   知らないための意図的な近似。実車 `sim-vehicle` は `k_roll` を持つので
        //   前後で配分が偏る。軸モデルが実測帯を外す場合はここが第一容疑者）。
        let dfz_y_f = lat.0 * frac_f;
        let dfz_y_r = lat.1 * frac_r;

        let fz_f_out = (fz_front * 0.5 + dfz_y_f).max(0.0);
        let fz_f_in = (fz_front * 0.5 - dfz_y_f).max(0.0);
        let fz_r_out = (fz_rear * 0.5 + dfz_y_r).max(0.0);
        let fz_r_in = (fz_rear * 0.5 - dfz_y_r).max(0.0);

        // (3-c) 軸ごとの横力容量（両輪が同時にピーク = 点質量仮定を軸粒度へ落としたもの）。
        let fy_f_max =
            self.wheel_mu(fz_f_out, grip) * fz_f_out + self.wheel_mu(fz_f_in, grip) * fz_f_in;
        let fy_r_max =
            self.wheel_mu(fz_r_out, grip) * fz_r_out + self.wheel_mu(fz_r_in, grip) * fz_r_in;

        AxleState {
            frac_f,
            frac_r,
            fy_f_max,
            fy_r_max,
        }
    }

    /// The share of each axle's lateral capacity a steady turn of lateral acceleration `a_lat` uses,
    /// `(front, rear)`, 1 at the axle's limit (flat road, no drive or brake force; the S2
    /// feed-forward of `docs/overtaking-v3-s2.md`).
    pub fn axle_usage(&self, v: f64, a_lat: f64) -> (f64, f64) {
        let pre = self.axle_pre(v, 0.0);
        let st = self.axle_state_with(pre, self.axle_lat(a_lat), 1.0, 0.0);
        (
            self.mass_kg * a_lat.abs() * st.frac_f / st.fy_f_max.max(1.0),
            self.mass_kg * a_lat.abs() * st.frac_r / st.fy_r_max.max(1.0),
        )
    }

    /// (3-d)+(3-e): 定常旋回でこの地点が支えられる横加速度の上限 [m/s²]。
    ///
    /// 各軸が許す横加速度は `fy_A_max / (mass·frac_A)`、車としての上限は小さいほう。
    /// `a_lat` が (3-b) に現れるので不動点反復（固定 [`AXLE_ITERS`] 回・初期値 0）。
    /// `bank_assist` の加算と `.max(0.5)` フロアは**この中で**行う（呼び出し側で
    /// 二重に足さないこと）。`kappa_sign` はバンク有利/不利の判定にのみ使う。
    pub fn max_lat_accel(&self, v: f64, bank: f64, grip: f64, kappa_sign: f64) -> f64 {
        let mut a_lat = 0.0_f64;
        let pre = self.axle_pre(v, bank);
        for _ in 0..AXLE_ITERS {
            let st = self.axle_state_with(pre, self.axle_lat(a_lat), grip, 0.0);
            let a_f = st.fy_f_max / (self.mass_kg * st.frac_f.max(1e-6));
            let a_r = st.fy_r_max / (self.mass_kg * st.frac_r.max(1e-6));
            a_lat = a_f.min(a_r);
        }
        // バンクが有利（旋回と逆符号）なら重力成分が横加速度を助ける。
        let bank_assist = -GRAVITY * bank.dsin() * kappa_sign;
        (a_lat + bank_assist).max(0.5)
    }

    /// タイヤ由来の縦方向（制動）減速度上限 [m/s²]。空力抗力は含めない。
    ///
    /// **軸認識化（TASK-2-17・所見 F/G）**: 軸ごとの摩擦楕円の残り
    /// `sqrt(max(0, fy_max² − fy_req²))` は「両軸が同時にピークに達する」という
    /// 仮定の下では**合計**すれば車全体の制動力になるが、実機は固定ブレーキバイアス
    /// （[`PerformanceEnvelope::brake_bias_front`]）で前後に配分するため、
    /// **先に飽和する軸が車全体を律速する**。`a_brake` は荷重移動に自己参照するので
    /// 固定 [`AXLE_ITERS`] 回反復。
    pub fn tyre_brake_decel(&self, v: f64, bank: f64, grip: f64, a_lat: f64) -> f64 {
        let a_lat = a_lat.abs();
        // 固定ブレーキ配分（share）。params.rs が 0.05..0.95 に検証済みだが防御的にクランプ。
        let share_f = self.brake_bias_front.clamp(1.0e-6, 1.0 - 1.0e-6);
        let share_r = 1.0 - share_f;
        let mut a_brake = 0.0_f64;
        let pre = self.axle_pre(v, bank);
        let lat = self.axle_lat(a_lat);
        for _ in 0..AXLE_ITERS {
            let st = self.axle_state_with(pre, lat, grip, a_brake);
            let fy_f_req = self.mass_kg * a_lat * st.frac_f;
            let fy_r_req = self.mass_kg * a_lat * st.frac_r;
            let fx_f = (st.fy_f_max * st.fy_f_max - fy_f_req * fy_f_req)
                .max(0.0)
                .sqrt();
            let fx_r = (st.fy_r_max * st.fy_r_max - fy_r_req * fy_r_req)
                .max(0.0)
                .sqrt();
            // TASK-2-17: 両軸が同時にピークに達すると仮定して**足す**のではなく、
            // 固定配分の下で**先に飽和する軸**が車全体を律速する。
            a_brake = (fx_f / share_f).min(fx_r / share_r) / self.mass_kg;
        }
        a_brake
    }

    /// リア軸が縦方向（駆動）に使える力 [N]（トラクション制限フィードフォワード用）。
    ///
    /// リア軸の摩擦楕円の残り。駆動加速はリアへ荷重移動するので `a_long` は負で反復。
    pub fn rear_axle_long_force(&self, v: f64, bank: f64, grip: f64, a_lat: f64) -> f64 {
        let a_lat = a_lat.abs();
        let mut fx_r = 0.0_f64;
        let pre = self.axle_pre(v, bank);
        let lat = self.axle_lat(a_lat);
        for _ in 0..AXLE_ITERS {
            let a_drive = fx_r / self.mass_kg;
            let st = self.axle_state_with(pre, lat, grip, -a_drive);
            let fy_r_req = self.mass_kg * a_lat * st.frac_r;
            fx_r = (st.fy_r_max * st.fy_r_max - fy_r_req * fy_r_req)
                .max(0.0)
                .sqrt();
        }
        fx_r
    }

    /// Powered-axle friction-circle limit. Legacy rear-drive vehicles keep
    /// the original evaluation verbatim to preserve their pace/dynamics.
    pub fn driven_axles_long_force(&self, v: f64, bank: f64, grip: f64, a_lat: f64) -> f64 {
        use sim_vehicle::DrivetrainLayout::*;
        if self.drive_layout == Rwd {
            return self.rear_axle_long_force(v, bank, grip, a_lat);
        }
        let a_lat = a_lat.abs();
        let pre = self.axle_pre(v, bank);
        let lat = self.axle_lat(a_lat);
        let mut force = 0.0;
        for _ in 0..AXLE_ITERS {
            let st = self.axle_state_with(pre, lat, grip, -force / self.mass_kg);
            let fy_f = self.mass_kg * a_lat * st.frac_f;
            let fy_r = self.mass_kg * a_lat * st.frac_r;
            let front = (st.fy_f_max * st.fy_f_max - fy_f * fy_f).max(0.0).sqrt();
            let rear = (st.fy_r_max * st.fy_r_max - fy_r * fy_r).max(0.0).sqrt();
            force = match self.drive_layout {
                Fwd => front,
                Awd => 2.0 * front.min(rear),
                AwdCoupled {
                    front_percent,
                    front_max_percent,
                } => {
                    let lo = f64::from(front_percent) * 0.01;
                    let hi = f64::from(front_max_percent) * 0.01;
                    let share = (front / (front + rear).max(1.0)).clamp(lo, hi);
                    if share == 0.0 {
                        rear
                    } else {
                        (front / share).min(rear / (1.0 - share))
                    }
                }
                Rwd => unreachable!(),
            };
        }
        force
    }

    /// 実効駆動加速度 [m/s^2]（パワー制限・リア軸トラクション制限・空力抗力。
    /// 速度プロファイルの前進パスが使うものと同じ式）。負にもなりうる。
    /// 他車の加速能力の予測（ADR-0012）が読む。
    pub fn drive_accel(&self, v: f64, bank: f64, grip: f64, kappa: f64) -> f64 {
        SpeedProfile::drive_accel(self, v, bank, grip, kappa)
    }
}

/// 弧長 `s` ごとの限界速度 [m/s]。コーナリング限界・ブレーキング・トラクション/パワーを
/// 合成した結果。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct SpeedProfile {
    stations: Stations,
    closed: bool,
    v_max: Vec<f64>,
    /// Per station: nothing within the next [`Self::LOW_CELLS`] cells is below this.
    low: Vec<f64>,
}

impl SpeedProfile {
    /// コーナー速度のダウンフォース反復回数。契約は「3〜5 回」だが、収束の
    /// 頭打ちを確実にするため 6 回に固定した（起動時 1 回・コスト無視できる）。
    const DF_ITERS: u32 = 6;
    /// 直線とみなす曲率の下限 [1/m]。
    const KAPPA_MIN: f64 = 1.0e-5;
    /// 限界速度の下限 [m/s]（停止を計画に入れない）。
    const V_MIN: f64 = 1.0;
    /// コーナー速度天井に掛ける安全率（**横加速度に対する係数**）。
    ///
    /// TASK-2-10（`docs/phase-2-envelope-divergence.md`）の実測:
    /// `rho = a_lat_sus / max_lat_accel` が 6 速度点すべてで **0.92〜0.95**
    /// （判定 = MARGINAL/INCONCLUSIVE）。本定数は**その帯の上端を機械的に採った値**
    /// であり、テストを通すために調整した値ではない（`CLAUDE.md` §15）。
    /// 上端を採るのは、モデル側の楽観を最小限だけ相殺して以降の診断から
    /// 「較正のせいかもしれない」という交絡を取り除くのが目的であって、
    /// K-7 を消すことが目的ではないため。**この値をチューニングノブとして
    /// 動かしてはならない。** 動かす必要が出たら `PROPOSED DESIGN CHANGE` で報告する。
    const A_LAT_SAFETY: f64 = 0.95;

    /// [`Trajectory`] の曲率と [`Track`] のバンク・路面グリップ、[`PerformanceEnvelope`]
    /// から決定的に生成する。
    ///
    /// 手順（`ARCHITECTURE.md` §4「Speed Profile の生成」）:
    /// 1. 各 `s` で横 G 限界から `v_corner`。ダウンフォースが `v` 依存なので反復収束。
    ///    横 G 限界は [`PerformanceEnvelope::max_lat_accel`]（車軸荷重移動込み・律速軸）。
    /// 2. **後退パス**: ブレーキ減速度限界を上流へ伝播（ブレーキングポイントが決まる）。
    /// 3. **前進パス**: トラクション/パワー限界を下流へ伝播（脱出加速が決まる）。
    ///
    /// 閉トラックでは前後パスとも 2 周ぶん回して周回境界で固定点に落とす。
    pub fn generate(
        trajectory: &Trajectory,
        track: &Track,
        envelope: &PerformanceEnvelope,
        step_m: f64,
    ) -> SpeedProfile {
        Self::generate_inner(
            trajectory,
            track,
            envelope,
            step_m,
            None,
            SurfaceCondition::Dry,
        )
    }

    /// [`SpeedProfile::generate`] with a station speed cap `cap(s)` applied after step 1, so the
    /// braking and traction passes respect it (Phase 6B: the pit lane limiter).
    pub fn generate_capped(
        trajectory: &Trajectory,
        track: &Track,
        envelope: &PerformanceEnvelope,
        step_m: f64,
        cap: &dyn Fn(f64) -> Option<f64>,
    ) -> SpeedProfile {
        Self::generate_inner(
            trajectory,
            track,
            envelope,
            step_m,
            Some(cap),
            SurfaceCondition::Dry,
        )
    }

    /// Predict free-air speed with an explicit surface condition.
    /// Dry uses exactly the existing corner, braking, and traction path.
    pub fn generate_with_condition(
        trajectory: &Trajectory,
        track: &Track,
        envelope: &PerformanceEnvelope,
        step_m: f64,
        condition: SurfaceCondition,
    ) -> SpeedProfile {
        Self::generate_inner(trajectory, track, envelope, step_m, None, condition)
    }

    /// Weather-aware profile through a station speed limit such as pit entry.
    pub fn generate_capped_with_condition(
        trajectory: &Trajectory,
        track: &Track,
        envelope: &PerformanceEnvelope,
        step_m: f64,
        cap: &dyn Fn(f64) -> Option<f64>,
        condition: SurfaceCondition,
    ) -> Self {
        Self::generate_inner(trajectory, track, envelope, step_m, Some(cap), condition)
    }

    pub(crate) fn generate_inner(
        trajectory: &Trajectory,
        track: &Track,
        envelope: &PerformanceEnvelope,
        step_m: f64,
        cap: Option<&dyn Fn(f64) -> Option<f64>>,
        condition: SurfaceCondition,
    ) -> SpeedProfile {
        let stations = Stations::new(track.length(), step_m);
        let n = stations.count;
        let h = stations.step;

        // 各ステーションの幾何・路面を先に固定。
        let mut bank = vec![0.0_f64; n];
        let mut kappa = vec![0.0_f64; n]; // 符号付き
        let mut grip = vec![0.0_f64; n]; // 路面グリップ倍率（荷重感度は wheel_mu 内）
        for i in 0..n {
            let si = stations.s_of(i);
            let frame = track.frame_at(si);
            bank[i] = frame.banking;
            kappa[i] = trajectory.curvature_at(si);
            let t_traj = trajectory.t_at(si);
            let kind = track.surface_at(TrackCoord::new(si, t_traj));
            grip[i] = condition.grip(kind) * track.grip_scale(kind);
        }

        // 1. コーナー速度。
        let mut v = vec![0.0_f64; n];
        for i in 0..n {
            let k = kappa[i].abs().max(Self::KAPPA_MIN);
            let sign = kappa[i].signum();
            let mut vi = envelope.v_max;
            for _ in 0..Self::DF_ITERS {
                // 律速軸の横加速度上限（バンク有利/不利と 0.5 フロアは内部で処理済み）。
                // TASK-2-11 Phase 0: 実測 rho 帯（0.92〜0.95）の上端で安全率を掛ける。
                let a_lat = (envelope.max_lat_accel(vi, bank[i], grip[i], sign)
                    * Self::A_LAT_SAFETY)
                    .max(0.5);
                vi = (a_lat / k).sqrt().min(envelope.v_max);
            }
            v[i] = vi;
        }
        if let Some(cap) = cap {
            for (i, vi) in v.iter_mut().enumerate() {
                if let Some(c) = cap(stations.s_of(i)) {
                    *vi = vi.min(c);
                }
            }
        }

        let idx = |i: isize| stations.wrap_index(i);

        // 2. 後退パス（ブレーキング）。閉トラックなので 2 周。
        for _lap in 0..2 {
            for step in 0..n {
                let i = idx(n as isize - 1 - step as isize);
                let j = idx(i as isize + 1);
                let a = Self::brake_decel(envelope, v[j], bank[i], grip[i], kappa[i]);
                let allow = (v[j] * v[j] + 2.0 * a * h).sqrt();
                if allow < v[i] {
                    v[i] = allow;
                }
            }
        }

        // 3. 前進パス（トラクション / パワー）。2 周。
        for _lap in 0..2 {
            for step in 0..n {
                let i = idx(step as isize);
                let j = idx(i as isize + 1);
                let a = Self::drive_accel(envelope, v[i], bank[i], grip[i], kappa[i]);
                let allow = if a > 0.0 {
                    (v[i] * v[i] + 2.0 * a * h).sqrt()
                } else {
                    v[i]
                };
                if allow < v[j] {
                    v[j] = allow;
                }
            }
        }

        for vi in &mut v {
            *vi = vi.clamp(Self::V_MIN, envelope.v_max);
        }

        SpeedProfile {
            stations,
            closed: track.is_closed(),
            low: Self::low_bounds(&v),
            v_max: v,
        }
    }

    /// 実効ブレーキ減速度 [m/s^2]（タイヤ縦グリップの残り + 空力抗力）。
    ///
    /// タイヤ縦グリップは [`PerformanceEnvelope::tyre_brake_decel`]（車軸荷重移動 +
    /// その地点で横に使う分 `v²·|κ|` を摩擦楕円で差し引いたあとの残り）。
    fn brake_decel(env: &PerformanceEnvelope, v: f64, bank: f64, grip: f64, kappa: f64) -> f64 {
        let a_lat = v * v * kappa.abs();
        let drag = 0.5 * AIR_DENSITY * v * v * env.cd_a;
        let tyre_limit = env.tyre_brake_decel(v, bank, grip, a_lat);
        env.max_brake_decel.min(tyre_limit) + drag / env.mass_kg
    }

    /// 実効駆動加速度 [m/s^2]（パワー制限・リア軸トラクション制限・空力抗力）。負にもなりうる。
    fn drive_accel(env: &PerformanceEnvelope, v: f64, bank: f64, grip: f64, kappa: f64) -> f64 {
        let a_lat = v * v * kappa.abs();
        let drag = 0.5 * AIR_DENSITY * v * v * env.cd_a;
        let vv = v.max(5.0);
        let traction = env.driven_axles_long_force(v, bank, grip, a_lat);
        let wheel_force = (env.max_power_w / vv).min(traction);
        (wheel_force - drag) / env.mass_kg
    }

    /// 限界速度 [m/s]。周期線形補間。
    pub fn v_at(&self, s: f64) -> f64 {
        self.stations.lerp_periodic(&self.v_max, s)
    }

    /// Cells a bound of [`Self::low_ahead`] covers.
    const LOW_CELLS: usize = 16;

    fn low_bounds(v_max: &[f64]) -> Vec<f64> {
        // A little less than the lowest station, for the rounding of the interpolation.
        (0..v_max.len())
            .map(|i| {
                (0..=Self::LOW_CELLS)
                    .map(|k| v_max[(i + k) % v_max.len()])
                    .fold(f64::INFINITY, f64::min)
                    * (1.0 - 1.0e-9)
            })
            .collect()
    }

    /// `(bound, reach)`: [`Self::v_at`] is nowhere below `bound` from `s` to `s + reach` [m]. Lets a
    /// search for the lowest speed over a stretch leave out what cannot be the lowest.
    pub fn low_ahead(&self, s: f64) -> (f64, f64) {
        let st = &self.stations;
        let i = st.wrap_index(crate::floor_index(st.wrap_s(s) / st.step));
        (self.low[i], (Self::LOW_CELLS - 1) as f64 * st.step)
    }

    /// トラック全長 [m]。
    pub fn length(&self) -> f64 {
        self.stations.length
    }

    /// 閉トラックか。
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// プロファイル中の最小速度 [m/s]。
    pub fn min_v(&self) -> f64 {
        self.v_max.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// プロファイル中の最大速度 [m/s]。
    pub fn max_v(&self) -> f64 {
        self.v_max.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }
}

#[cfg(test)]
mod wheel_mu_tests {
    //! Audit A1-1-20: [`PerformanceEnvelope::wheel_mu`] is a copy of the frozen
    //! `sim_vehicle::tyre::effective_mu` (`pub(crate)` there). This test drives a real
    //! [`sim_vehicle::Vehicle`] and checks that every grounded wheel's friction limit
    //! `effective_mu(load, grip) * load` is `wheel_mu(load, grip) * load`, across load
    //! sensitivities, nominal loads that reach both clamps of the sensitivity, and two grips. A
    //! change of the vehicle's formula that the copy does not follow fails here.
    use super::PerformanceEnvelope;
    use sim_math::Vec3;
    use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleParams, PHYSICS_DT};

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    /// `(load sensitivity, nominal load)` variants; `None` keeps the spec's values.
    fn variants() -> Vec<(Option<f64>, Option<f64>)> {
        vec![
            (None, None),
            (Some(0.0), None),
            (Some(0.9), Some(500.0)),
            (Some(0.9), Some(30_000.0)),
        ]
    }

    #[test]
    fn wheel_mu_is_the_vehicles_effective_mu() {
        let base = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
        let (mut lo_clamp, mut hi_clamp) = (false, false);
        let mut compared = 0usize;
        for (ls, nominal) in variants() {
            let mut p = base.clone();
            if let Some(ls) = ls {
                p.tyre.load_sensitivity = ls;
            }
            if nominal.is_some() {
                p.tyre.nominal_load = nominal;
            }
            let env = PerformanceEnvelope::from_params(&p);
            for grip in [1.0, 0.7] {
                let g = FlatGround {
                    grip,
                    ..FlatGround::asphalt(0.0)
                };
                let mut car = Vehicle::new_with_velocity(
                    p.clone(),
                    Vec3::new(0.0, p.mass.cg_height, 0.0),
                    0.0,
                    Vec3::new(30.0, 0.0, 0.0),
                )
                .expect("vehicle builds");
                for k in 0..1200u32 {
                    let phase = k / 300;
                    let input = ControlInput {
                        steer: [0.04, -0.06, 0.0, 0.08][phase as usize % 4],
                        throttle: if phase % 2 == 0 { 0.8 } else { 0.0 },
                        brake: if phase == 1 { 0.9 } else { 0.0 },
                        gear: 3,
                        ..Default::default()
                    };
                    car.step(&input, &g, &[], PHYSICS_DT);
                    for w in &car.state().wheels {
                        if !(w.load > 0.0 && w.friction_limit > 0.0) {
                            continue;
                        }
                        let mu = env.wheel_mu(w.load, grip);
                        let want = mu * w.load;
                        assert!(
                            (w.friction_limit - want).abs() <= 1e-12 * want,
                            "ls {ls:?} nominal {nominal:?} grip {grip} tick {k}: vehicle limit {} \
                             vs wheel_mu * load {want}",
                            w.friction_limit
                        );
                        let sensitivity = mu / (env.mu * grip);
                        lo_clamp |= sensitivity == 0.2;
                        hi_clamp |= sensitivity == 2.0;
                        compared += 1;
                    }
                }
            }
        }
        assert!(
            compared > 10_000,
            "too few grounded wheels compared: {compared}"
        );
        assert!(
            lo_clamp && hi_clamp,
            "both sensitivity clamps must be reached"
        );
    }
}

#[cfg(test)]
mod axle_tests {
    //! docs/sim-speedup.md M1: the split axle model gives the bits of the single
    //! `axle_state` it replaced (copied verbatim below as the reference).
    use super::*;

    fn axle_state_ref(
        e: &PerformanceEnvelope,
        v: f64,
        bank: f64,
        grip: f64,
        a_lat: f64,
        a_long: f64,
    ) -> AxleState {
        let a_lat = a_lat.abs();
        let g_n = GRAVITY * bank.dcos();
        let w_static = e.mass_kg * g_n;
        let q = 0.5 * AIR_DENSITY * v * v;
        let df_front = q * e.cl_a_front;
        let df_rear = q * e.cl_a_rear;
        let dfz_x = e.mass_kg * a_long * e.cg_height / e.wheelbase;
        let fz_front = (w_static * e.distribution_front + df_front + dfz_x).max(0.0);
        let fz_rear = (w_static * (1.0 - e.distribution_front) + df_rear - dfz_x).max(0.0);
        let w_total = (fz_front + fz_rear).max(1.0);
        let frac_f = fz_front / w_total;
        let frac_r = fz_rear / w_total;
        let dfz_y_f = e.mass_kg * a_lat * e.cg_height / e.track_front * frac_f;
        let dfz_y_r = e.mass_kg * a_lat * e.cg_height / e.track_rear * frac_r;
        let fz_f_out = (fz_front * 0.5 + dfz_y_f).max(0.0);
        let fz_f_in = (fz_front * 0.5 - dfz_y_f).max(0.0);
        let fz_r_out = (fz_rear * 0.5 + dfz_y_r).max(0.0);
        let fz_r_in = (fz_rear * 0.5 - dfz_y_r).max(0.0);
        let fy_f_max = e.wheel_mu(fz_f_out, grip) * fz_f_out + e.wheel_mu(fz_f_in, grip) * fz_f_in;
        let fy_r_max = e.wheel_mu(fz_r_out, grip) * fz_r_out + e.wheel_mu(fz_r_in, grip) * fz_r_in;
        AxleState {
            frac_f,
            frac_r,
            fy_f_max,
            fy_r_max,
        }
    }

    fn max_lat_ref(e: &PerformanceEnvelope, v: f64, bank: f64, grip: f64, ks: f64) -> f64 {
        let mut a_lat = 0.0_f64;
        for _ in 0..AXLE_ITERS {
            let st = axle_state_ref(e, v, bank, grip, a_lat, 0.0);
            let a_f = st.fy_f_max / (e.mass_kg * st.frac_f.max(1e-6));
            let a_r = st.fy_r_max / (e.mass_kg * st.frac_r.max(1e-6));
            a_lat = a_f.min(a_r);
        }
        let bank_assist = -GRAVITY * bank.dsin() * ks;
        (a_lat + bank_assist).max(0.5)
    }

    fn brake_ref(e: &PerformanceEnvelope, v: f64, bank: f64, grip: f64, a_lat: f64) -> f64 {
        let a_lat = a_lat.abs();
        let share_f = e.brake_bias_front.clamp(1.0e-6, 1.0 - 1.0e-6);
        let share_r = 1.0 - share_f;
        let mut a_brake = 0.0_f64;
        for _ in 0..AXLE_ITERS {
            let st = axle_state_ref(e, v, bank, grip, a_lat, a_brake);
            let fy_f_req = e.mass_kg * a_lat * st.frac_f;
            let fy_r_req = e.mass_kg * a_lat * st.frac_r;
            let fx_f = (st.fy_f_max * st.fy_f_max - fy_f_req * fy_f_req)
                .max(0.0)
                .sqrt();
            let fx_r = (st.fy_r_max * st.fy_r_max - fy_r_req * fy_r_req)
                .max(0.0)
                .sqrt();
            a_brake = (fx_f / share_f).min(fx_r / share_r) / e.mass_kg;
        }
        a_brake
    }

    fn rear_ref(e: &PerformanceEnvelope, v: f64, bank: f64, grip: f64, a_lat: f64) -> f64 {
        let a_lat = a_lat.abs();
        let mut fx_r = 0.0_f64;
        for _ in 0..AXLE_ITERS {
            let a_drive = fx_r / e.mass_kg;
            let st = axle_state_ref(e, v, bank, grip, a_lat, -a_drive);
            let fy_r_req = e.mass_kg * a_lat * st.frac_r;
            fx_r = (st.fy_r_max * st.fy_r_max - fy_r_req * fy_r_req)
                .max(0.0)
                .sqrt();
        }
        fx_r
    }

    fn same(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits()
    }

    #[test]
    fn split_axle_model_matches_the_single_function_bitwise() {
        let p = sim_vehicle::VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        let base = PerformanceEnvelope::from_params(&p);
        let mut rng = sim_math::Rng::from_seed(0x5EED_0005);
        for case in 0..200_000u32 {
            let mut e = base;
            if case % 3 == 1 {
                e.mass_kg *= rng.range_f64(0.8, 1.3);
                e.mu *= rng.range_f64(0.6, 1.1);
            }
            let v = if case % 50 == 0 {
                0.0
            } else {
                rng.range_f64(-5.0, 110.0)
            };
            let bank = rng.range_f64(-0.3, 0.3);
            let grip = rng.range_f64(0.3, 1.2);
            let a_lat = match case % 7 {
                0 => 0.0,
                1 => -0.0,
                2 => -rng.range_f64(0.0, 40.0),
                _ => rng.range_f64(0.0, 40.0),
            };
            let ks = [-1.0, 0.0, 1.0][(case % 3) as usize];
            assert!(same(
                e.max_lat_accel(v, bank, grip, ks),
                max_lat_ref(&e, v, bank, grip, ks)
            ));
            assert!(same(
                e.tyre_brake_decel(v, bank, grip, a_lat),
                brake_ref(&e, v, bank, grip, a_lat)
            ));
            assert!(same(
                e.rear_axle_long_force(v, bank, grip, a_lat),
                rear_ref(&e, v, bank, grip, a_lat)
            ));
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
