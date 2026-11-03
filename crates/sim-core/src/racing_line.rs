//! [`RacingLine`] — [`Corridor`] / [`Trajectory`] / [`SpeedProfile`] を 1 つの値として束ねる。
//!
//! `Track` と `VehicleParams` から**決定的**に導出される（乱数なし・時刻なし）。
//! [`World`](crate::World) には**生成済み**の `RacingLine` を渡す
//! （`HANDOFF.md` §5 sim-line「`reference` の生成は起動時 1 回」）。
//! `RacingLine::generate` は `World::step_sim_tick` の経路からは呼ばれない。

use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;
use sim_vehicle::VehicleParams;

/// 走行計画一式。`Track` と `VehicleParams` から決定的に導出される（乱数なし）。
///
/// **不変**。`&mut self` を取る公開メソッドは無い。
pub struct RacingLine {
    corridor: Corridor,
    trajectory: Trajectory,
    speed: SpeedProfile,
    /// 生成に使った（正規化後の）サンプル間隔 [m]。`ProfileFamily` が基準プロファイルと
    /// ビット一致の格子点を作るために同じ値を再利用する（Phase 6A-3）。
    step_m: f64,
}

impl RacingLine {
    /// 既定のサンプル間隔 [m]。TASK-2-1 の生成品質を再現する値。
    pub const DEFAULT_STEP_M: f64 = 2.0;
    /// 白線に対して残す安全マージン [m]（白線の塗り幅 + 縁石への寄り過ぎ防止）。
    pub const DEFAULT_SAFETY_M: f64 = 0.15;

    /// `Track` と `VehicleParams` から走行計画一式を生成する。
    ///
    /// `step_m` は正の有限値。非有限 / 非正なら [`RacingLine::DEFAULT_STEP_M`] を使う。
    ///
    /// 生成順序（変えない）:
    /// [`Corridor::from_track`] → [`Trajectory::reference`] →
    /// [`PerformanceEnvelope::from_params`] → [`SpeedProfile::generate`]。
    ///
    /// **TASK-2-6 / 2-6′（速度重み付き目的関数 `Σw_i·|D²P_i|²`）は Architect 裁定により
    /// 棄却された**（`w ∝ 1/κ_track²` へ退化し、全コーナーの頂点で曲率ペナルティが
    /// 桁落ちして帯行列解が破綻——K-7 だけでなく全周でスイープが 51/51 breach + spin へ
    /// 悪化した。`HANDOFF.md`「TASK-2-6 / 2-6′ 総括」節参照）。`sim-line::Trajectory` は
    /// 純 ∫κ² の [`Trajectory::reference`] へ戻す。`reference_speed_weighted` /
    /// `geometric_weights` は棄却の証拠として `trajectory.rs` に残置されているが
    /// **本番経路からは呼ばない**。
    ///
    /// Phase 2 は全車が同一スペック（`gt_proto_a`）なので `SpeedProfile` は 1 本を
    /// 共有してよい。**車種別プロファイルは Phase 3 以降の課題**であり、ここでは作らない。
    pub fn generate(track: &Track, params: &VehicleParams, step_m: f64) -> RacingLine {
        let step_m = if step_m.is_finite() && step_m > 0.0 {
            step_m
        } else {
            Self::DEFAULT_STEP_M
        };
        let car_half_width = 0.5 * params.dimensions.width;

        let corridor = Corridor::from_track(track, step_m, car_half_width, Self::DEFAULT_SAFETY_M);
        let trajectory = Trajectory::reference(&corridor, track, step_m);

        // TASK-2-5: 荷重感度と車軸荷重移動は [`PerformanceEnvelope`] 内の
        // `wheel_mu` / `max_lat_accel` が織り込む。ここでの `mu` 上書きは廃止した。
        let envelope = PerformanceEnvelope::from_params(params);

        let speed = SpeedProfile::generate(&trajectory, track, &envelope, step_m);

        RacingLine {
            corridor,
            trajectory,
            speed,
            step_m,
        }
    }

    /// 生成時のサンプル間隔 [m]（正規化後）。
    #[inline]
    pub fn step_m(&self) -> f64 {
        self.step_m
    }

    /// 走行可能域。
    #[inline]
    pub fn corridor(&self) -> &Corridor {
        &self.corridor
    }

    /// 目標トラジェクトリ（基準走行ライン）。
    #[inline]
    pub fn trajectory(&self) -> &Trajectory {
        &self.trajectory
    }

    /// 速度プロファイル。
    #[inline]
    pub fn speed_profile(&self) -> &SpeedProfile {
        &self.speed
    }
}
