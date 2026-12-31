//! 消耗品モデルのパラメータ（Phase 6A、`docs/phase-6-tyres-fuel.md` §3.2 / §3.3）。
//!
//! - [`TyreCompoundParams`] - タイヤコンパウンド（集中定数の温度・摩耗・グリップ係数）。
//!   タイヤは車ではなくシリーズが供給するため、車両 spec ではなく
//!   `assets/tyres/*.tyre.json` から読む。
//! - [`FuelParams`] - 燃料と質量増分。spec.json の任意の `fuel` セクション。
//! - [`VehicleInit`] - 初期条件。構築時にだけ与える（構築後に状態を書き換える経路は無い）。
//!
//! **決定性**: 乱数も時刻も使わない。演算順序は固定（`+ * / sqrt max min` のみ）。

use crate::params::{need_positive, need_range, VehicleParamsError};
use crate::state::TyreThermalState;

/// タイヤコンパウンドの schema バージョン。
pub const TYRE_SCHEMA_VERSION: u32 = 1;

/// タイヤコンパウンド。既定値は GT スリックの medium（契約 §3.2 の表）。
///
/// すべて serde 既定値つき。`eta_heat` と `k_wear_per_j` は 6A-5 で較正する 2 値だけで、
/// 較正後に凍結する。
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct TyreCompoundParams {
    /// 摩擦係数への倍率。medium = 現行 `mu0`（1.50）そのまま。
    pub mu_scale: f64,
    /// 熱容量 [J/K]（`s_i = 1` の車輪）。タイヤ全体約 10.6 kg x 1.7 kJ/(kg K)（Amendment 2 (B)）。
    pub c_th_j_per_k: f64,
    /// 放熱係数の速度に依らない項 [W/K]。
    pub h0_w_per_k: f64,
    /// 放熱係数の速度比例項 [W/K per m/s]。
    pub h1_w_per_k_per_mps: f64,
    /// ヒステリシス（転がり）発熱係数。`P_flex = c_flex * Fz * |v|`。
    pub c_flex: f64,
    /// スリップ仕事のうちトレッドへ入る割合（**較正値**）。
    pub eta_heat: f64,
    /// 環境温度 [degC]（(気温 25 + 路面 35) / 2。Phase 7 で路面温度プローブへ移る）。
    pub t_env_c: f64,
    /// 最適温度 [degC]。
    pub t_opt_c: f64,
    /// 最適より冷たい側の温度幅 [degC]。
    pub d_t_cold_c: f64,
    /// 最適より熱い側の温度幅 [degC]。
    pub d_t_hot_c: f64,
    /// 温度係数の二次の強さ。
    pub k_t: f64,
    /// 温度係数の下限。
    pub f_t_min: f64,
    /// 摩耗係数 [1/J]（**較正値**）。
    pub k_wear_per_j: f64,
    /// 過熱が摩耗を速める強さ [1/degC]。
    pub k_hot_per_c: f64,
    /// 摩耗に比例するグリップ低下。
    pub d_w: f64,
    /// 摩耗のクリフが始まる摩耗量。
    pub w_cliff: f64,
    /// クリフ以降の二次の強さ。
    pub d_cliff: f64,
}

impl Default for TyreCompoundParams {
    fn default() -> Self {
        TyreCompoundParams {
            mu_scale: 1.00,
            c_th_j_per_k: 18000.0,
            h0_w_per_k: 16.0,
            h1_w_per_k_per_mps: 1.8,
            c_flex: 0.012,
            eta_heat: 0.47,
            t_env_c: 30.0,
            t_opt_c: 90.0,
            d_t_cold_c: 40.0,
            d_t_hot_c: 25.0,
            k_t: 0.12,
            f_t_min: 0.75,
            k_wear_per_j: 0.905e-8,
            k_hot_per_c: 0.04,
            d_w: 0.20,
            w_cliff: 0.80,
            d_cliff: 2.0,
        }
    }
}

impl TyreCompoundParams {
    /// 温度係数 `f_T(T)`。`T_opt` で `1`、`[f_t_min, 1]` に収まり、連続。
    pub fn temp_factor(&self, temp_c: f64) -> f64 {
        let d = temp_c - self.t_opt_c;
        let span = if temp_c < self.t_opt_c {
            self.d_t_cold_c
        } else {
            self.d_t_hot_c
        };
        let x = d / span;
        (1.0 - self.k_t * x * x).max(self.f_t_min)
    }

    /// 摩耗係数 `f_w(w)`。`w` について非増加。
    pub fn wear_factor(&self, wear: f64) -> f64 {
        let over = (wear - self.w_cliff).max(0.0);
        1.0 - self.d_w * wear - self.d_cliff * over * over
    }

    /// グリップ係数 `g = mu_scale * f_T * f_w`。
    pub fn grip_factor(&self, temp_c: f64, wear: f64) -> f64 {
        self.mu_scale * self.temp_factor(temp_c) * self.wear_factor(wear)
    }

    /// 初期状態の 1 輪ぶん。`grip_factor` は与えた温度と摩耗から決める。
    pub(crate) fn initial_state(&self, temp_c: f64, wear: f64) -> TyreThermalState {
        TyreThermalState {
            temp_c,
            wear,
            grip_factor: self.grip_factor(temp_c, wear),
            slip_energy_j: 0.0,
        }
    }

    /// 1 輪を 1 物理ステップ（明示オイラー）進める（Amendment 2 (A) のサイズ係数 `s_i` つき）。
    ///
    /// ```text
    /// s C dT/dt = eta P_slip + P_flex - s (h0 + h1 |v|) (T - T_env)
    /// dw/dt     = k_wear (P_slip / s) (1 + k_hot max(0, T - T_opt))
    /// ```
    ///
    /// `size = 1.0` なら `s * C == C`、`s * h == h`、`P / 1.0 == P` でビット単位で §3.2 の旧式と一致する。
    ///
    /// - `size`: タイヤサイズ係数 `s_i`（[`tyre_size_factors`]、平均 1）
    /// - `p_slip_w`: サブステップ平均のスリップ仕事率 [W]
    /// - `load_n`: 垂直荷重 [N]
    /// - `v_abs`: サブステップ平均の `|v_long|` [m/s]
    /// - `grounded`: 接地していなければ発熱は 0（放熱は続く。このとき `v_abs` は 0 を渡す）
    ///
    /// 導関数は更新前の `T` / `w` で評価する。`grip_factor` は更新後の値で、次のステップで使われる。
    pub(crate) fn step_thermal(
        &self,
        s: &mut TyreThermalState,
        size: f64,
        p_slip_w: f64,
        load_n: f64,
        v_abs: f64,
        grounded: bool,
        dt: f64,
    ) {
        let (p_slip, p_flex) = if grounded {
            (p_slip_w, self.c_flex * load_n * v_abs)
        } else {
            (0.0, 0.0)
        };
        let h = self.h0_w_per_k + self.h1_w_per_k_per_mps * v_abs;
        let heat = self.eta_heat * p_slip + p_flex;
        let t_old = s.temp_c;
        let t_new =
            t_old + dt / (size * self.c_th_j_per_k) * (heat - size * h * (t_old - self.t_env_c));

        let hot = (t_old - self.t_opt_c).max(0.0);
        let dw = self.k_wear_per_j * (p_slip / size) * (1.0 + self.k_hot_per_c * hot);
        let w_new = (s.wear + dw * dt).min(1.0);

        s.temp_c = t_new;
        s.wear = w_new;
        s.slip_energy_j += p_slip * dt;
        s.grip_factor = self.grip_factor(t_new, w_new);
    }

    /// 妥当性を検証する。
    pub fn validate(&self) -> Result<(), VehicleParamsError> {
        need_positive("compound.mu_scale", self.mu_scale)?;
        need_positive("compound.c_th_j_per_k", self.c_th_j_per_k)?;
        need_range("compound.h0_w_per_k", self.h0_w_per_k, 0.0, f64::MAX)?;
        need_range(
            "compound.h1_w_per_k_per_mps",
            self.h1_w_per_k_per_mps,
            0.0,
            f64::MAX,
        )?;
        need_range("compound.c_flex", self.c_flex, 0.0, 1.0)?;
        need_range("compound.eta_heat", self.eta_heat, 0.0, 1.0)?;
        need_range("compound.t_env_c", self.t_env_c, -50.0, 200.0)?;
        need_range("compound.t_opt_c", self.t_opt_c, -50.0, 300.0)?;
        need_positive("compound.d_t_cold_c", self.d_t_cold_c)?;
        need_positive("compound.d_t_hot_c", self.d_t_hot_c)?;
        need_range("compound.k_t", self.k_t, 0.0, 10.0)?;
        need_range("compound.f_t_min", self.f_t_min, 0.0, 1.0)?;
        need_range("compound.k_wear_per_j", self.k_wear_per_j, 0.0, 1.0)?;
        need_range("compound.k_hot_per_c", self.k_hot_per_c, 0.0, 10.0)?;
        need_range("compound.d_w", self.d_w, 0.0, 1.0)?;
        need_range("compound.w_cliff", self.w_cliff, 0.0, 1.0)?;
        need_range("compound.d_cliff", self.d_cliff, 0.0, 10.0)?;
        // f_w(1) must stay positive (a non-positive wear factor would zero or flip the grip).
        need_positive("compound.f_w(1)", self.wear_factor(1.0))?;
        Ok(())
    }

    /// `*.tyre.json` の文字列から読む。スキーマバージョンと妥当性を検証する。
    #[cfg(feature = "serde")]
    pub fn from_json_str(s: &str) -> Result<Self, VehicleParamsError> {
        Ok(TyreCompoundFile::from_json_str(s)?.params)
    }

    /// `*.tyre.json` をファイルから読む。
    #[cfg(feature = "serde")]
    pub fn from_json_file<P: AsRef<std::path::Path>>(path: P) -> Result<Self, VehicleParamsError> {
        let text = std::fs::read_to_string(path).map_err(VehicleParamsError::Io)?;
        Self::from_json_str(&text)
    }
}

/// `*.tyre.json` の最上位構造。
#[cfg(feature = "serde")]
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TyreCompoundFile {
    /// スキーマバージョン。読み込み時に検証する。
    pub schema_version: u32,
    /// コンパウンド名（例: `gt_slick_medium`）。
    #[serde(default)]
    pub name: String,
    /// コンパウンド本体。
    #[serde(flatten)]
    pub params: TyreCompoundParams,
}

#[cfg(feature = "serde")]
impl TyreCompoundFile {
    /// JSON 文字列から読む。
    pub fn from_json_str(s: &str) -> Result<Self, VehicleParamsError> {
        let file: TyreCompoundFile = serde_json::from_str(s).map_err(VehicleParamsError::Parse)?;
        if file.schema_version != TYRE_SCHEMA_VERSION {
            return Err(VehicleParamsError::UnsupportedVersion {
                found: file.schema_version,
                supported: TYRE_SCHEMA_VERSION,
            });
        }
        file.params.validate()?;
        Ok(file)
    }
}

/// タイヤ設計荷重の基準速度 [m/s]（§12b。レース平均速度 44 m/s に対する固定値）。
pub const TYRE_DESIGN_SPEED_MPS: f64 = 50.0;

/// タイヤ設計荷重 `Fz_design_i = static_wheel_load_i + 車軸ダウンフォース(v_ref) / 2`（§12b、乾燥質量）。
///
/// 実車のタイヤサイズは走行中（空力荷重込み）の軸荷重に合わせる。ダウンフォースは仕様の
/// `cl_front` / `cl_rear` で前後に分け、左右は等分する。構築時に一度だけ計算する。
pub fn tyre_design_loads(p: &crate::VehicleParams) -> [f64; 4] {
    let q = crate::aero::dynamic_pressure(TYRE_DESIGN_SPEED_MPS);
    let df_front = q * p.aero.cl_front * p.aero.frontal_area;
    let df_rear = q * p.aero.cl_rear * p.aero.frontal_area;
    std::array::from_fn(|i| {
        let w = crate::WheelIndex::ALL[i];
        let df = if w.is_front() { df_front } else { df_rear };
        p.static_wheel_load(w) + 0.5 * df
    })
}

/// タイヤサイズ係数 `s_i = Fz_i / mean_j(Fz_j)`（Amendment 2 (A) / §12b、平均 1）。
///
/// 実車は車軸の荷重に合わせたサイズのタイヤを履く（後輪の方が幅広）ので、トレッド質量・放熱面・
/// 摩耗可能なゴムは設計荷重（[`tyre_design_loads`]）に比例する。構築時に一度だけ決まるパラメータで、
/// 状態ではない。
pub fn tyre_size_factors(load_n: [f64; 4]) -> [f64; 4] {
    let mean = (load_n[0] + load_n[1] + load_n[2] + load_n[3]) / 4.0;
    load_n.map(|l| l / mean)
}

/// 燃料と質量増分（契約 §3.3）。spec.json の任意の `fuel` セクション。
///
/// [`VehicleInit::fuel_kg`] が `Some` でない限り不活性（質量・慣性・消費に影響しない）。
/// タンクは乾燥重心に置く（重心位置と静的荷重配分は動かない）。
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct FuelParams {
    /// タンク容量 [kg]（約 120 L）。
    pub capacity_kg: f64,
    /// 低位発熱量 [J/kg]。
    pub lhv_j_per_kg: f64,
    /// 熱効率。`dm/dt = P_eng / (eta * LHV)`。
    pub thermal_efficiency: f64,
    /// アイドル流量 [kg/s]。
    pub idle_flow_kg_s: f64,
    /// 密度 [kg/L]（L 換算の表示用）。
    pub density_kg_per_l: f64,
    /// 燃料の回転半径 [m]。慣性増分は `fuel_kg * k^2` を 3 軸に加える。
    pub tank_gyration_m: f64,
}

impl Default for FuelParams {
    fn default() -> Self {
        FuelParams {
            capacity_kg: 90.0,
            lhv_j_per_kg: 43.0e6,
            thermal_efficiency: 0.33,
            idle_flow_kg_s: 0.0004,
            density_kg_per_l: 0.745,
            tank_gyration_m: 0.35,
        }
    }
}

impl FuelParams {
    /// 妥当性を検証する。
    pub fn validate(&self) -> Result<(), VehicleParamsError> {
        need_positive("fuel.capacity_kg", self.capacity_kg)?;
        need_positive("fuel.lhv_j_per_kg", self.lhv_j_per_kg)?;
        need_range(
            "fuel.thermal_efficiency",
            self.thermal_efficiency,
            0.01,
            1.0,
        )?;
        need_range("fuel.idle_flow_kg_s", self.idle_flow_kg_s, 0.0, 1.0)?;
        need_positive("fuel.density_kg_per_l", self.density_kg_per_l)?;
        need_range("fuel.tank_gyration_m", self.tank_gyration_m, 0.0, 5.0)?;
        Ok(())
    }

    /// 1 ステップの燃料消費 [kg]。`(P / (eta * LHV) + idle) * dt`。
    pub(crate) fn burn_kg(&self, engine_power_w: f64, dt: f64) -> f64 {
        (engine_power_w / (self.thermal_efficiency * self.lhv_j_per_kg) + self.idle_flow_kg_s) * dt
    }
}

/// 構築時の消耗品の初期条件。初速と同じく初期条件であり、構築後に変える手段は無い。
///
/// `compound` も `fuel_kg` も `None`（既定）なら [`crate::VehicleState::consumables`] は `None` で、
/// 新しい演算は一切走らない。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleInit {
    /// タイヤモデルを有効にするコンパウンド。`None` ならタイヤは従来どおり（熱・摩耗なし）。
    pub compound: Option<TyreCompoundParams>,
    /// 初期燃料 [kg]。`None` なら燃料モデル無効（質量一定）。
    pub fuel_kg: Option<f64>,
    /// 初期タイヤ温度 [degC]。`None` ならコンパウンドの `t_env_c`。
    pub start_tyre_temp_c: Option<f64>,
    /// 初期摩耗（`0..=1`）。摩耗済みタイヤの装着（A6 fixture）用。既定 `0`。
    pub start_tyre_wear: f64,
}

/// Pit service request (Phase 6B, `docs/phase-6b-pits.md` section 5). An input to
/// `Vehicle::step`: it progresses only while the car is stationary with the brake held, and
/// only inside the step, so `VehicleState` keeps its single writer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServiceRequest {
    /// Time to change all four tyres [s]. `None` changes no tyres.
    pub tyre_time_s: Option<f64>,
    /// Fuel to add [kg], at [`REFUEL_RATE_KG_S`], up to the tank capacity.
    pub refuel_kg: f64,
    /// Temperature of the fitted tyres [degC].
    pub fit_temp_c: f64,
    /// Optional replacement compound; None fits the current compound unchanged.
    pub compound: Option<TyreCompoundParams>,
}

/// Refuelling rate [kg/s].
pub const REFUEL_RATE_KG_S: f64 = 2.5;

#[cfg(test)]
mod tests {
    use super::*;

    fn c() -> TyreCompoundParams {
        TyreCompoundParams::default()
    }

    #[test]
    fn validate_rejects_a_non_positive_wear_factor_at_full_wear() {
        let mut p = c();
        p.d_w = 1.0; // f_w(1) = 1 - 1 - d_cliff * (1 - w_cliff)^2 <= 0
        assert!(p.wear_factor(1.0) <= 0.0);
        assert!(p.validate().is_err());
    }

    #[test]
    fn default_compound_and_fuel_validate() {
        c().validate().unwrap();
        FuelParams::default().validate().unwrap();
    }

    /// U1: f_T は T_opt で 1、[f_T_min, 1] に収まり、連続。
    #[test]
    fn u1_temp_factor_is_one_at_opt_bounded_and_continuous() {
        let p = c();
        assert_eq!(p.temp_factor(p.t_opt_c), 1.0);
        let mut prev = p.temp_factor(-50.0);
        let mut t = -50.0;
        while t <= 300.0 {
            let f = p.temp_factor(t);
            assert!(f >= p.f_t_min && f <= 1.0, "T={t}: f_T={f}");
            // 0.01 degC 刻みで跳ばない（最大傾き ~ 2 k_T / dT）。
            assert!((f - prev).abs() < 1.0e-3, "T={t}: jump {prev} -> {f}");
            prev = f;
            t += 0.01;
        }
        // T_opt の左右極限が 1 に収束する（二次の頂点）。
        let eps = 1.0e-9;
        assert!((p.temp_factor(p.t_opt_c - eps) - 1.0).abs() < 1.0e-12);
        assert!((p.temp_factor(p.t_opt_c + eps) - 1.0).abs() < 1.0e-12);
        // 谷の下限で頭打ち、反対側は上がる（頂点が最大）。
        assert_eq!(p.temp_factor(-1000.0), p.f_t_min);
        assert_eq!(p.temp_factor(1000.0), p.f_t_min);
        assert!(p.temp_factor(p.t_opt_c - 10.0) < 1.0);
        assert!(p.temp_factor(p.t_opt_c + 10.0) < 1.0);
    }

    /// U2: f_w は非増加。摩耗は非減少で [0, 1]。
    #[test]
    fn u2_wear_factor_is_non_increasing() {
        let p = c();
        let mut prev = p.wear_factor(0.0);
        assert_eq!(prev, 1.0);
        let mut w = 0.0;
        while w <= 1.0 {
            let f = p.wear_factor(w);
            assert!(f <= prev + 1.0e-15, "w={w}: {prev} -> {f}");
            assert!(f > 0.0);
            prev = f;
            w += 0.001;
        }
    }

    #[test]
    fn u2_wear_is_non_decreasing_and_clamped() {
        let mut p = c();
        p.k_wear_per_j = 1.0e-3; // 1 ステップで大きく進めて頭打ちを確認する。
        let mut s = p.initial_state(90.0, 0.0);
        let mut prev = 0.0;
        for i in 0..5000 {
            // 入力は毎ステップ変える（0 を含む）。摩耗は決して戻らない。
            let power = if i % 7 == 0 {
                0.0
            } else {
                3000.0 + (i % 13) as f64 * 500.0
            };
            p.step_thermal(&mut s, 1.0, power, 4000.0, 50.0, true, 1.0 / 240.0);
            assert!(s.wear >= prev, "wear decreased at {i}");
            assert!(s.wear <= 1.0);
            prev = s.wear;
        }
        assert_eq!(s.wear, 1.0, "should have hit the clamp");
    }

    /// U3: 温度は [min(T0, T_env), max(T0, T_env) + 積算発熱 / C] に収まり（T0 が T_env より低いと
    /// 環境からも受熱するため上限の基準は大きい方）、入力 0 なら T_env へ減衰する。
    #[test]
    fn u3_temperature_bounded_by_start_env_and_heat_integral() {
        let p = c();
        let dt = 1.0 / 240.0;
        for &t0 in &[10.0, 30.0, 60.0, 90.0, 140.0] {
            let mut s = p.initial_state(t0, 0.0);
            let lo = t0.min(p.t_env_c) - 1.0e-9;
            let mut heat_integral = 0.0;
            for i in 0..60_000 {
                let v = 5.0 + (i % 400) as f64 * 0.2;
                let p_slip = if i % 3 == 0 {
                    0.0
                } else {
                    8000.0 + (i % 17) as f64 * 900.0
                };
                let load = 3000.0 + (i % 29) as f64 * 40.0;
                heat_integral += (p.eta_heat * p_slip + p.c_flex * load * v) * dt;
                p.step_thermal(&mut s, 1.0, p_slip, load, v, true, dt);
                let hi = t0.max(p.t_env_c) + heat_integral / p.c_th_j_per_k + 1.0e-9;
                assert!(
                    s.temp_c >= lo && s.temp_c <= hi,
                    "t0={t0} i={i}: T={} not in [{lo}, {hi}]",
                    s.temp_c
                );
            }
        }
    }

    #[test]
    fn u3_zero_input_decays_monotonically_to_env() {
        let p = c();
        let dt = 1.0 / 240.0;
        for &t0 in &[5.0, 140.0] {
            let mut s = p.initial_state(t0, 0.3);
            let mut prev_gap = (t0 - p.t_env_c).abs();
            for _ in 0..(240 * 1125 * 12) {
                // 接地していない車輪: 発熱 0、放熱のみ（v は 0）。
                p.step_thermal(&mut s, 1.0, 0.0, 0.0, 0.0, false, dt);
                let gap = (s.temp_c - p.t_env_c).abs();
                assert!(gap <= prev_gap + 1.0e-12);
                prev_gap = gap;
            }
            assert!(prev_gap < 1.0e-3, "gap after 12 tau = {prev_gap}");
            assert_eq!(s.wear, 0.3, "no slip power -> no wear");
        }
    }

    /// U4: 入力一定なら定常温度 `T_env + (eta P_slip + P_flex) / h` に 1e-6 で収束する。
    #[test]
    fn u4_constant_input_reaches_closed_form_steady_state() {
        let p = c();
        let dt = 1.0 / 240.0;
        for &(p_slip, load, v) in &[
            (20_000.0, 5000.0, 50.0),
            (0.0, 3000.0, 30.0),
            (6000.0, 2500.0, 12.0),
        ] {
            let h = p.h0_w_per_k + p.h1_w_per_k_per_mps * v;
            let expected = p.t_env_c + (p.eta_heat * p_slip + p.c_flex * load * v) / h;
            let tau = p.c_th_j_per_k / h;
            let steps = (30.0 * tau / dt) as usize;
            let mut s = p.initial_state(p.t_env_c, 0.0);
            for _ in 0..steps {
                p.step_thermal(&mut s, 1.0, p_slip, load, v, true, dt);
            }
            assert!(
                (s.temp_c - expected).abs() < 1.0e-6,
                "P_slip={p_slip}: T={} expected {expected}",
                s.temp_c
            );
        }
    }

    /// Amendment 2 (A): `s_i` の平均は 1、荷重に比例する。
    #[test]
    fn size_factors_have_mean_one_and_follow_the_load() {
        let s = tyre_size_factors([4000.0, 4000.0, 6000.0, 6000.0]);
        assert!((s.iter().sum::<f64>() / 4.0 - 1.0).abs() < 1.0e-15);
        assert_eq!(s[0], 0.8);
        assert_eq!(s[2], 1.2);
        assert!((s[2] / s[0] - 1.5).abs() < 1.0e-15);
        // 荷重が等しければ全輪 1（旧 §3.2 の形）。
        assert_eq!(tyre_size_factors([3000.0; 4]), [1.0; 4]);
    }

    /// `s = 1` は旧 §3.2 の式にビット単位で一致する。
    #[test]
    fn unit_size_reduces_to_the_original_update() {
        let p = c();
        let dt = 1.0 / 240.0;
        let mut s = p.initial_state(60.0, 0.1);
        let (mut t, mut w) = (60.0f64, 0.1f64);
        for i in 0..20_000 {
            let p_slip = 2000.0 + (i % 23) as f64 * 311.0;
            let load = 3000.0 + (i % 31) as f64 * 53.0;
            let v = 10.0 + (i % 211) as f64 * 0.21;
            // 旧式（Amendment 2 以前）をそのまま書く。
            let h = p.h0_w_per_k + p.h1_w_per_k_per_mps * v;
            let heat = p.eta_heat * p_slip + p.c_flex * load * v;
            let t_new = t + dt / p.c_th_j_per_k * (heat - h * (t - p.t_env_c));
            let hot = (t - p.t_opt_c).max(0.0);
            let w_new = (w + p.k_wear_per_j * p_slip * (1.0 + p.k_hot_per_c * hot) * dt).min(1.0);
            t = t_new;
            w = w_new;
            p.step_thermal(&mut s, 1.0, p_slip, load, v, true, dt);
            assert_eq!(s.temp_c.to_bits(), t.to_bits(), "T at {i}");
            assert_eq!(s.wear.to_bits(), w.to_bits(), "w at {i}");
        }
    }

    /// 同じ入力ならサイズが大きい車輪ほど dT/dt も dw/dt も小さく、定常温度は `T_env + heat / (s h)`。
    #[test]
    fn larger_size_lowers_heating_and_wear_rate_for_equal_input() {
        let p = c();
        let dt = 1.0 / 240.0;
        let mut small = p.initial_state(60.0, 0.0);
        let mut big = p.initial_state(60.0, 0.0);
        p.step_thermal(&mut small, 0.9, 12_000.0, 4000.0, 40.0, true, dt);
        p.step_thermal(&mut big, 1.1, 12_000.0, 4000.0, 40.0, true, dt);
        assert!(big.temp_c - 60.0 > 0.0 && small.temp_c - 60.0 > 0.0);
        assert!(big.temp_c - 60.0 < small.temp_c - 60.0);
        assert!(big.wear < small.wear);
        assert!((big.wear * 1.1 - small.wear * 0.9).abs() < 1.0e-18);
        // 閉形式の定常温度。
        let (p_slip, load, v) = (12_000.0, 4000.0, 40.0);
        let h = p.h0_w_per_k + p.h1_w_per_k_per_mps * v;
        for &size in &[0.9, 1.1] {
            let expected = p.t_env_c + (p.eta_heat * p_slip + p.c_flex * load * v) / (size * h);
            let tau = size * p.c_th_j_per_k / (size * h);
            let mut s = p.initial_state(p.t_env_c, 0.0);
            for _ in 0..((30.0 * tau / dt) as usize) {
                p.step_thermal(&mut s, size, p_slip, load, v, true, dt);
            }
            assert!((s.temp_c - expected).abs() < 1.0e-6, "{size}: {}", s.temp_c);
        }
    }

    #[test]
    fn hot_tyre_wears_faster_than_optimal_tyre() {
        let p = c();
        let dt = 1.0 / 240.0;
        let mut opt = p.initial_state(p.t_opt_c, 0.0);
        let mut hot = p.initial_state(p.t_opt_c + 40.0, 0.0);
        // 同じスリップ仕事を一度だけ与える（温度の差だけが効く）。
        p.step_thermal(&mut opt, 1.0, 10_000.0, 3000.0, 40.0, true, dt);
        p.step_thermal(&mut hot, 1.0, 10_000.0, 3000.0, 40.0, true, dt);
        assert!(hot.wear > opt.wear);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn json_overrides_and_rejects_bad_version() {
        let p =
            TyreCompoundParams::from_json_str(r#"{"schema_version":1,"eta_heat":0.4}"#).unwrap();
        assert_eq!(p.eta_heat, 0.4);
        assert_eq!(p.c_th_j_per_k, 18000.0);
        assert!(TyreCompoundParams::from_json_str(r#"{"schema_version":2}"#).is_err());
        assert!(
            TyreCompoundParams::from_json_str(r#"{"schema_version":1,"eta_heat":3.0}"#).is_err()
        );
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
