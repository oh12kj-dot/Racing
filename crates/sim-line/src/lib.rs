//! Racing Line System — `ARCHITECTURE.md` §4 の 3 概念の分離を型で強制する。
//!
//! - [`Corridor`] — **どこを走ってよいか**。各弧長 `s` で横オフセット `t` の下限・上限。
//! - [`Trajectory`] — **どこを走ろうとするか**。横位置 `t(s)` の C1 連続関数。
//! - [`SpeedProfile`] — **どれだけの速度で走れるか**。`s` ごとの限界速度 [m/s]。
//!
//! この crate は **乱数・時刻依存・グローバル状態を一切持たない**。すべての出力は
//! [`sim_track::Track`] と [`sim_vehicle::VehicleParams`] だけから決定的に導出される。
//! `sim-core` / `sim-driver` / Rendering / UI を知らない（依存方向は一方向）。
//!
//! 位置は連続量 `s`（弧長 [m]）でアクセスする。**Waypoint index を公開しない**
//! （`ARCHITECTURE.md` §4「単一 Waypoint 列の禁止」）。

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod corridor;
mod family;
mod handling;
mod speed;
mod trajectory;

pub use corridor::Corridor;
pub use family::{default_grip_grid, default_mass_grid, ProfileFamily};
pub use handling::HandlingMap;
pub use speed::{PerformanceEnvelope, SpeedProfile};
pub use trajectory::{Trajectory, TrajectoryKind};

/// `x.floor() as isize`, the same integer for every `x`: for `x >= 0` (also `-0.0` and `+inf`)
/// truncation is `floor`, so the CRT `floor` call is skipped there; NaN and negatives keep
/// `floor` (`docs/sim-speedup.md` M4).
#[inline]
pub(crate) fn floor_index(x: f64) -> isize {
    if x >= 0.0 {
        x as isize
    } else {
        x.floor() as isize
    }
}

/// ステーション列の共通規約。
///
/// `n = ceil(L / step_m)` 個の**区間**、`m = n` 個の相異なるステーション
/// `s_i = i * L / n`（`i = 0..n`）。閉トラックなので `s_n == s_0`（`wrap_s` により）で
/// あり、格納するのは `i = 0..n-1` の `n` 点。実際の間隔 `h = L / n <= step_m`。
///
/// 3 つの構造体はそれぞれ独自の `step_m` を持ってよい。相互参照はすべて弧長 `s` の
/// 補間で行うため、グリッドが一致している必要はない。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stations {
    length: f64,
    /// 相異なるステーション数（>= 4）。
    count: usize,
    /// ステーション間隔 `length / count`。
    step: f64,
}

impl Stations {
    /// `length > 0`、`step_m > 0` を前提に構築する。ステーション数は最低 4
    /// （C1 補間に 4 点必要）。
    fn new(length: f64, step_m: f64) -> Stations {
        debug_assert!(length.is_finite() && length > 0.0);
        debug_assert!(step_m.is_finite() && step_m > 0.0);
        let count = (length / step_m).ceil().max(4.0) as usize;
        Stations {
            length,
            count,
            step: length / count as f64,
        }
    }

    #[inline]
    fn s_of(&self, i: usize) -> f64 {
        i as f64 * self.step
    }

    /// `i` を `[0, count)` へ巡回で丸める。
    #[inline]
    fn wrap_index(&self, i: isize) -> usize {
        let n = self.count as isize;
        // docs/sim-speedup.md O1: an index already in range is returned as is (same value).
        if i >= 0 && i < n {
            return i as usize;
        }
        (((i % n) + n) % n) as usize
    }

    /// 弧長 `s`（任意の実数）を `[0, length)` へ正規化する。
    #[inline]
    fn wrap_s(&self, s: f64) -> f64 {
        // `r = s % L; if r < 0 { r += L }` is `s.rem_euclid(L)` bit for bit; the shared lap wrap
        // (audit A1-1-24) is `rem_euclid_fast`, which avoids the CRT `fmod` on the common
        // sub-domains (docs/sim-speedup.md O1).
        sim_math::wrap_periodic(s, self.length)
    }

    /// 値列 `values`（`count` 個、周期的）を弧長 `s` で線形補間する。
    fn lerp_periodic(&self, values: &[f64], s: f64) -> f64 {
        let s = self.wrap_s(s);
        let x = s / self.step;
        let i0 = floor_index(x);
        let f = x - i0 as f64;
        let a = values[self.wrap_index(i0)];
        let b = values[self.wrap_index(i0 + 1)];
        a + (b - a) * f
    }
}

#[cfg(test)]
pub(crate) mod stations_regression_tests {
    //! Audit A1-1-18: `Corridor::widened` and `Trajectory::derived` keep the stations of their
    //! source. For this length and step, `Stations::new(L, L / n)` rounds `L / (L / n)` to
    //! `n + 1`, so a recomputed station table would be one longer than the copied data. The
    //! regression tests of the two functions are in `corridor.rs` and `trajectory.rs`.
    use super::Stations;

    pub(crate) const LENGTH_M: f64 = 5189.346442180567;
    pub(crate) const STEP_M: f64 = 2.8527794963678894;

    #[test]
    fn the_recomputed_count_is_one_more_for_this_length_and_step() {
        let st = Stations::new(LENGTH_M, STEP_M);
        assert_eq!(st.count, 1820);
        // The case the copy guards against (the old code path).
        assert_eq!(Stations::new(st.length, st.step).count, 1821);
    }
}

#[cfg(test)]
mod floor_index_tests {
    #[test]
    fn floor_index_is_floor_as_isize() {
        let mut xs = vec![
            0.0,
            -0.0,
            f64::from_bits(1),
            -f64::from_bits(1),
            0.5,
            -0.5,
            1.0,
            -1.0,
            0.999_999_999_999_999_9,
            2.0f64.powi(52) + 0.5,
            2.0f64.powi(53),
            1.0e300,
            -1.0e300,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ];
        let mut rng = sim_math::Rng::from_seed(0x5EED_0008);
        for _ in 0..100_000 {
            xs.push(rng.range_f64(-5_000.0, 5_000.0));
            xs.push(f64::from_bits(rng.next_u64()));
        }
        for x in xs {
            assert_eq!(super::floor_index(x), x.floor() as isize, "x = {x:e}");
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
