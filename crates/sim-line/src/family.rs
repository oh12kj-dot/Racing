//! グリップ g × 質量 m の `SpeedProfile` 族（Phase 6A、`docs/phase-6-tyres-fuel.md` §3.5）。
//!
//! 各格子点は [`SpeedProfile::generate`] そのもので作る。基準エンベロープとの差は
//! `mu = mu0 * g`、`mass_kg = m`、および質量変更に伴う `max_brake_decel`
//! （ブレーキ力は一定なので `a = F / m`）だけ。`m == base.mass_kg` のときは
//! 基準エンベロープをそのまま使う（格子点 (1.00, m_dry) が基準プロファイルとビット一致）。

use crate::{PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::Track;

/// グリップ格子 0.60..=1.00、刻み 0.02（21 点）。1.00 は厳密値。
pub fn default_grip_grid() -> Vec<f64> {
    (0..21)
        .map(|i| if i == 20 { 1.0 } else { 0.60 + 0.02 * i as f64 })
        .collect()
}

/// 質量格子 `{m_dry, m_dry + cap/2, m_dry + cap}`。
pub fn default_mass_grid(m_dry: f64, capacity_kg: f64) -> Vec<f64> {
    vec![m_dry, m_dry + 0.5 * capacity_kg, m_dry + capacity_kg]
}

/// `(g, m)` 格子上の速度プロファイル族。`v_at(s, g, m)` は双線形補間（格子外は端にクランプ）。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct ProfileFamily {
    grips: Vec<f64>,
    masses: Vec<f64>,
    /// `profiles[ig * masses.len() + im]`。
    profiles: Vec<SpeedProfile>,
}

impl ProfileFamily {
    /// 格子の全点で `SpeedProfile::generate` を実行する。`grips`・`masses` は狭義昇順で各 1 点以上。
    pub fn generate(
        trajectory: &Trajectory,
        track: &Track,
        base_envelope: &PerformanceEnvelope,
        step_m: f64,
        grips: &[f64],
        masses: &[f64],
    ) -> ProfileFamily {
        Self::generate_with_condition(
            trajectory,
            track,
            base_envelope,
            step_m,
            grips,
            masses,
            None,
            sim_track::surface::SurfaceCondition::Dry,
        )
    }

    /// [`ProfileFamily::generate`] with a station speed cap on every node (Phase 6B pit line).
    pub fn generate_capped(
        trajectory: &Trajectory,
        track: &Track,
        base_envelope: &PerformanceEnvelope,
        step_m: f64,
        grips: &[f64],
        masses: &[f64],
        cap: &dyn Fn(f64) -> Option<f64>,
    ) -> ProfileFamily {
        Self::generate_with_condition(
            trajectory,
            track,
            base_envelope,
            step_m,
            grips,
            masses,
            Some(cap),
            sim_track::surface::SurfaceCondition::Dry,
        )
    }

    /// Surface grip is independent of the mass and tyre-condition interpolation axes.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_with_condition(
        trajectory: &Trajectory,
        track: &Track,
        base_envelope: &PerformanceEnvelope,
        step_m: f64,
        grips: &[f64],
        masses: &[f64],
        cap: Option<&dyn Fn(f64) -> Option<f64>>,
        condition: sim_track::surface::SurfaceCondition,
    ) -> ProfileFamily {
        assert!(!grips.is_empty() && !masses.is_empty());
        assert!(grips.windows(2).all(|w| w[0] < w[1]));
        assert!(masses.windows(2).all(|w| w[0] < w[1]));
        let mut profiles = Vec::with_capacity(grips.len() * masses.len());
        for &g in grips {
            for &m in masses {
                let mut env = *base_envelope;
                env.mu = base_envelope.mu * g;
                if m != base_envelope.mass_kg {
                    env.mass_kg = m;
                    env.max_brake_decel = base_envelope.max_brake_decel * base_envelope.mass_kg / m;
                }
                profiles.push(SpeedProfile::generate_inner(
                    trajectory, track, &env, step_m, cap, condition,
                ));
            }
        }
        ProfileFamily {
            grips: grips.to_vec(),
            masses: masses.to_vec(),
            profiles,
        }
    }

    /// 格子点 `(ig, im)` のプロファイル。
    pub fn node(&self, ig: usize, im: usize) -> &SpeedProfile {
        &self.profiles[ig * self.masses.len() + im]
    }

    /// グリップ格子。
    pub fn grips(&self) -> &[f64] {
        &self.grips
    }

    /// 質量格子。
    pub fn masses(&self) -> &[f64] {
        &self.masses
    }

    /// 区間 `(i0, i1, frac)`。`x` は端にクランプ。
    fn bracket(grid: &[f64], x: f64) -> (usize, usize, f64) {
        let n = grid.len();
        if n == 1 || x <= grid[0] {
            return (0, 0, 0.0);
        }
        if x >= grid[n - 1] {
            return (n - 1, n - 1, 0.0);
        }
        let hi = grid.partition_point(|&v| v <= x);
        let lo = hi - 1;
        (lo, hi, (x - grid[lo]) / (grid[hi] - grid[lo]))
    }

    /// 限界速度 [m/s]（`s` 周期、`g`・`m` は格子内にクランプして双線形補間）。
    pub fn v_at(&self, s: f64, g: f64, m: f64) -> f64 {
        let (g0, g1, fg) = Self::bracket(&self.grips, g);
        let (m0, m1, fm) = Self::bracket(&self.masses, m);
        let lerp = |a: f64, b: f64, f: f64| a + (b - a) * f;
        let at = |ig, im| self.node(ig, im).v_at(s);
        let lo = lerp(at(g0, m0), at(g0, m1), fm);
        let hi = lerp(at(g1, m0), at(g1, m1), fm);
        lerp(lo, hi, fg)
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
