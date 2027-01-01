//! [`RacingLine`] — [`Corridor`] / [`Trajectory`] / [`SpeedProfile`] を 1 つの値として束ねる。
//!
//! `Track` と `VehicleParams` から**決定的**に導出される（乱数なし・時刻なし）。
//! [`World`](crate::World) には**生成済み**の `RacingLine` を渡す
//! （`HANDOFF.md` §5 sim-line「`reference` の生成は起動時 1 回」）。
//! `RacingLine::generate` は `World::step_sim_tick` の経路からは呼ばれない。

use crate::baked_lines::BakedLine;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory, TrajectoryKind};
use sim_track::Track;
use sim_vehicle::VehicleParams;

/// 走行計画一式。`Track` と `VehicleParams` から決定的に導出される（乱数なし）。
///
/// **不変**。`&mut self` を取る公開メソッドは無い。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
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
    /// 純 ∫κ² の [`Trajectory::reference`] だけを使う（棄却した実装は Git 履歴にある）。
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

    /// The reference line moved by a cubic B-spline of `offsets` (evenly spaced knots around the lap),
    /// kept 0.3 m inside the white-line bounds of the car's centre, with its speed profile
    /// (`docs/overtaking-v3-s3.md`). Deterministic; the bake tool uses it too.
    pub fn with_offsets(
        track: &Track,
        params: &VehicleParams,
        step_m: f64,
        offsets: &[f64],
        local: &[LocalOffsets<'_>],
    ) -> RacingLine {
        let base = Self::generate(track, params, step_m);
        let l = track.length();
        let n = offsets.len() as isize;
        let trajectory = Trajectory::derived(
            &base.trajectory,
            track,
            TrajectoryKind::Reference,
            |s, t0| {
                let u = s / l * n as f64;
                let i = u.floor() as isize;
                let f = u - i as f64;
                let o = |j: isize| offsets[j.rem_euclid(n) as usize];
                let d = (1.0 - f).powi(3) / 6.0 * o(i - 1)
                    + (3.0 * f.powi(3) - 6.0 * f * f + 4.0) / 6.0 * o(i)
                    + (-3.0 * f.powi(3) + 3.0 * f * f + 3.0 * f + 1.0) / 6.0 * o(i + 1)
                    + f.powi(3) / 6.0 * o(i + 2)
                    + local.iter().map(|z| z.at(s)).sum::<f64>();
                let (lo, hi) = base.corridor.white_bounds(s);
                (t0 + d).clamp(lo + 0.3, hi - 0.3)
            },
        );
        let envelope = PerformanceEnvelope::from_params(params);
        let speed = SpeedProfile::generate(&trajectory, track, &envelope, base.step_m);
        RacingLine {
            corridor: base.corridor,
            trajectory,
            speed,
            step_m: base.step_m,
        }
    }

    /// The baked time-optimal line of this track and spec. An error when there is none (the data is
    /// keyed by the hash of both; there is no fallback).
    pub fn generate_optimal(
        track: &Track,
        params: &VehicleParams,
        step_m: f64,
    ) -> Result<RacingLine, String> {
        Self::from_baked_geometry(track, params, params, step_m)
    }

    /// Keep the accepted route while recomputing the speed/braking envelope for the actual car.
    pub fn from_baked_geometry(
        track: &Track,
        geometry_spec: &VehicleParams,
        params: &VehicleParams,
        step_m: f64,
    ) -> Result<RacingLine, String> {
        let (t, p) = (track_hash(track), spec_hash(geometry_spec));
        let entry = find_baked_line(BAKED_LINE_TABLES, t, p)
            .map_err(|error| format!("{error} ({})", params.name))?;
        let local: Vec<LocalOffsets<'_>> = entry
            .local
            .iter()
            .map(|&(start, step, knots)| LocalOffsets { start, step, knots })
            .collect();
        Ok(Self::with_offsets(
            track,
            params,
            step_m,
            entry.offsets,
            &local,
        ))
    }

    pub(crate) fn with_surface_condition(
        mut self,
        track: &Track,
        params: &VehicleParams,
        condition: sim_track::surface::SurfaceCondition,
    ) -> Self {
        if condition != sim_track::surface::SurfaceCondition::Dry {
            self.speed = SpeedProfile::generate_with_condition(
                &self.trajectory,
                track,
                &PerformanceEnvelope::from_params(params),
                self.step_m(),
                condition,
            );
        }
        self
    }

    /// Nominal sampling interval in metres.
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

/// FNV-1a over the bits of `x` (stable across platforms).
fn fnv(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x0000_0100_0000_01B3)
}

// Add each circuit's generated table here; the accepted Aoyama source stays intact.
const BAKED_LINE_TABLES: &[&[BakedLine]] = &[
    crate::baked_lines::LINES,
    crate::hayakaze_bakes::LINES,
    crate::tsuzura_bakes::LINES,
    crate::yamabiko_bakes::LINES,
    crate::akarimachi_bakes::LINES,
];

fn find_baked_line<'a>(
    tables: &[&'a [BakedLine]],
    track: u64,
    spec: u64,
) -> Result<&'a BakedLine, String> {
    let mut matching = tables
        .iter()
        .flat_map(|table| table.iter())
        .filter(|entry| entry.track == track && entry.spec == spec);
    let entry = matching
        .next()
        .ok_or_else(|| format!("no baked line for track {track:#018x} spec {spec:#018x}"))?;
    if matching.next().is_some() {
        return Err(format!(
            "duplicate baked line for track {track:#018x} spec {spec:#018x}"
        ));
    }
    Ok(entry)
}

#[cfg(test)]
mod baked_line_registry_tests {
    use super::*;

    #[test]
    fn finds_an_exact_entry_and_rejects_a_missing_or_duplicate_key() {
        let first = &BAKED_LINE_TABLES[0][0];
        let last = &BAKED_LINE_TABLES[0][1];
        let tables = [&BAKED_LINE_TABLES[0][..1], &BAKED_LINE_TABLES[0][1..]];
        let found = find_baked_line(&tables, last.track, last.spec).unwrap();
        assert!(std::ptr::eq(found, last));
        assert!(find_baked_line(&tables, 0, last.spec).is_err());
        let duplicate = [tables[0], BAKED_LINE_TABLES[0]];
        assert!(matches!(
            find_baked_line(&duplicate, first.track, first.spec),
            Err(message) if message.starts_with("duplicate baked line ")
        ));
    }
}

/// The hash of a track's geometry and limits, sampled every metre (`docs/overtaking-v3-s3.md`).
pub fn track_hash(track: &Track) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325;
    let n = track.length().ceil() as usize;
    for i in 0..n {
        let s = i as f64;
        let f = track.frame_at(s);
        for v in [f.position.x, f.position.y, f.position.z, f.curvature] {
            h = fnv(h, v.to_bits());
        }
    }
    h
}

/// The hash of a spec's parameters. The tyre's combined-slip mode is not part of it (the line is baked
/// with the S1 tyre).
pub fn spec_hash(params: &VehicleParams) -> u64 {
    let mut p = params.clone();
    p.tyre.combined_slip = sim_vehicle::CombinedSlip::Similarity;
    format!("{p:?}")
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325, |h, b| fnv(h, u64::from(b)))
}

/// The hash of a tyre's combined-slip mode (the baked dive limits are measured with one).
pub fn tyre_hash(mode: sim_vehicle::CombinedSlip) -> u64 {
    format!("{mode:?}")
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325, |h, b| fnv(h, u64::from(b)))
}

/// The hash of a racing line as the cars drive it: its lateral position and reference speed every metre
/// (the baked dive limits are measured on one line).
pub fn line_hash(line: &RacingLine, track: &Track) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325;
    let n = track.length().ceil() as usize;
    for i in 0..n {
        let s = i as f64;
        h = fnv(h, line.trajectory().t_at(s).to_bits());
        h = fnv(h, line.speed_profile().v_at(s).to_bits());
    }
    h
}

/// A cubic B-spline of lateral offsets [m] over one stretch of the lap (the S3 polish of a braking zone):
/// knot `j` at `start + j step`, zero beyond both ends (`docs/overtaking-v3-s3.md`).
#[derive(Clone, Copy, Debug)]
pub struct LocalOffsets<'a> {
    /// Station of the first knot [m] (not wrapped across the line).
    pub start: f64,
    /// Knot spacing [m].
    pub step: f64,
    /// Knot values [m].
    pub knots: &'a [f64],
}

impl LocalOffsets<'_> {
    /// The offset at station `s` [m].
    pub fn at(&self, s: f64) -> f64 {
        let u = (s - self.start) / self.step;
        let i = u.floor() as isize;
        let f = u - i as f64;
        let n = self.knots.len() as isize;
        let o = |j: isize| {
            if (0..n).contains(&j) {
                self.knots[j as usize]
            } else {
                0.0
            }
        };
        (1.0 - f).powi(3) / 6.0 * o(i - 1)
            + (3.0 * f.powi(3) - 6.0 * f * f + 4.0) / 6.0 * o(i)
            + (-3.0 * f.powi(3) + 3.0 * f * f + 3.0 * f + 1.0) / 6.0 * o(i + 1)
            + f.powi(3) / 6.0 * o(i + 2)
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
