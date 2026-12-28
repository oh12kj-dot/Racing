//! 消耗品（タイヤ熱・摩耗、燃料）の World 設定とダッシュセンサ（Phase 6A-3、
//! `docs/phase-6-tyres-fuel.md` §3.6, §3.8）。
//!
//! World は真値（`VehicleState::consumables`）から [`DashReading`] を作る唯一の場所で、
//! Driver はこの読み値だけを（知覚遅延越しに）受け取る。センサ:
//! タイヤ温度は軸平均を 1 degC に量子化、燃料は 0.5 kg に量子化し、いずれも 1 Hz
//! サンプルホールド。乱数を使わない（決定的）。

use sim_driver::{DashReading, SIM_DT};
use sim_vehicle::{TyreCompoundParams, VehicleInit, VehicleState, WheelIndex};

/// コンパウンド ID: `gt_slick_medium`（`assets/tyres/gt_slick_medium.tyre.json`）。
pub const COMPOUND_GT_SLICK_MEDIUM: u32 = 1;
/// GT rain tyre identifier, reported on the race status from the first frame.
pub const COMPOUND_GT_RAIN: u32 = 2;
/// Treaded summer road tyre used only by the production class.
pub const COMPOUND_ROAD_SUMMER: u32 = 3;

/// ダッシュのサンプル周期 [Simulation tick]（1 Hz）。
pub const DASH_PERIOD_TICKS: u64 = (1.0 / SIM_DT + 0.5) as u64;
/// タイヤ温度の量子化幅 [degC]。
pub const DASH_TEMP_STEP_C: f64 = 1.0;
/// 燃料の量子化幅 [kg]。
pub const DASH_FUEL_STEP_KG: f64 = 0.5;

/// `World::set_consumables` の設定。`None`（World の既定）なら消耗品モデルは完全に無効。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsumablesConfig {
    /// 全車に装着するコンパウンド。`None` ならタイヤモデルは無効（燃料のみ。F1/F2 用）。
    pub compound: Option<TyreCompoundParams>,
    /// コンパウンド ID（ダッシュに載る静的な識別子）。
    pub compound_id: u32,
    /// 初期燃料 [kg]。`None` なら燃料モデルは無効（タイヤのみ）。
    /// `compound` と `start_fuel_kg` が共に `None` なら消耗品オフと同じ（`World::set_consumables`
    /// が `None` に正規化する）。
    pub start_fuel_kg: Option<f64>,
    /// 初期タイヤ温度 [degC]。
    pub start_tyre_temp_c: f64,
    /// 初期タイヤ摩耗（`0..=1`、全輪）。新品 `0`。摩耗済みタイヤ（S1-pos・A6）用。
    pub start_tyre_wear: f64,
    /// ダッシュの `stint_laps` に加える装着済み周回数（既定 0、Amendment 3 (E) A6'）。
    /// 実際の周回 `laps_completed` に足すだけで、物理には影響しない。
    pub start_stint_laps: u32,
}

impl ConsumablesConfig {
    /// Starting consumables for the short production race on treaded road tyres.
    /// Light rain reduces road grip through the surface model without refitting race tyres.
    pub fn road_summer() -> Self {
        let file = sim_vehicle::TyreCompoundFile::from_json_str(include_str!(
            "../../../assets/tyres/road_summer.tyre.json"
        ))
        .expect("bundled road summer tyre is valid");
        Self {
            compound: Some(file.params),
            compound_id: COMPOUND_ROAD_SUMMER,
            start_fuel_kg: Some(20.0),
            start_tyre_temp_c: 32.0,
            start_tyre_wear: 0.0,
            start_stint_laps: 0,
        }
    }

    /// Constant light-rain session: scale of contact grip is handled by SurfaceCondition,
    /// while the fitted rain compound has its own temperature window and cooling.
    pub fn race_rain() -> Self {
        let file = sim_vehicle::TyreCompoundFile::from_json_str(include_str!(
            "../../../assets/tyres/gt_rain.tyre.json"
        ))
        .expect("bundled gt_rain.tyre.json is valid");
        Self {
            compound: Some(file.params),
            compound_id: COMPOUND_GT_RAIN,
            start_tyre_temp_c: 38.0,
            ..Self::race_default()
        }
    }

    /// レース既定（契約 §3.8）: 燃料 70 kg、タイヤ 60 degC（フォーメーションラップ後の
    /// ローリングスタート、ブランケットなし）、`gt_slick_medium`。
    pub fn race_default() -> ConsumablesConfig {
        let file = sim_vehicle::TyreCompoundFile::from_json_str(include_str!(
            "../../../assets/tyres/gt_slick_medium.tyre.json"
        ))
        .expect("bundled gt_slick_medium.tyre.json is valid");
        ConsumablesConfig {
            compound: Some(file.params),
            compound_id: COMPOUND_GT_SLICK_MEDIUM,
            start_fuel_kg: Some(70.0),
            start_tyre_temp_c: 60.0,
            start_tyre_wear: 0.0,
            start_stint_laps: 0,
        }
    }

    /// 構築時の初期条件（`Vehicle::new_with_init`）。
    pub(crate) fn vehicle_init(&self) -> VehicleInit {
        VehicleInit {
            compound: self.compound,
            fuel_kg: self.start_fuel_kg,
            start_tyre_temp_c: Some(self.start_tyre_temp_c),
            start_tyre_wear: self.start_tyre_wear,
        }
    }
}

fn quantise(x: f64, step: f64) -> f64 {
    (x / step).round() * step
}

/// 真値からダッシュの読み値を作る（量子化のみ。サンプルホールドは World が管理）。
/// 消耗品が無効な車では `None`。
pub(crate) fn sense_dash(
    state: &VehicleState,
    stint_laps: u32,
    compound_id: u32,
) -> Option<DashReading> {
    let c = state.consumables.as_ref()?;
    let t = |w: WheelIndex| c.tyres[w as usize].temp_c;
    let front = 0.5 * (t(WheelIndex::FrontLeft) + t(WheelIndex::FrontRight));
    let rear = 0.5 * (t(WheelIndex::RearLeft) + t(WheelIndex::RearRight));
    Some(DashReading {
        tyre_temp_c: [
            quantise(front, DASH_TEMP_STEP_C),
            quantise(rear, DASH_TEMP_STEP_C),
        ],
        fuel_kg: quantise(c.fuel_kg.unwrap_or(0.0), DASH_FUEL_STEP_KG),
        stint_laps,
        compound_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn race_default_matches_contract() {
        let c = ConsumablesConfig::race_default();
        assert_eq!(c.start_fuel_kg, Some(70.0));
        assert_eq!(c.start_tyre_temp_c, 60.0);
        assert_eq!(c.compound_id, COMPOUND_GT_SLICK_MEDIUM);
        assert_eq!(c.compound, Some(TyreCompoundParams::default()));
        assert_eq!(DASH_PERIOD_TICKS, 60);
    }

    #[test]
    fn quantise_rounds_to_step() {
        assert_eq!(quantise(60.4, 1.0), 60.0);
        assert_eq!(quantise(60.6, 1.0), 61.0);
        assert_eq!(quantise(69.74, 0.5), 69.5);
        assert_eq!(quantise(69.76, 0.5), 70.0);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
