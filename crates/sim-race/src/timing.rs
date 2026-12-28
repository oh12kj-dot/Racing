use sim_track::Track;

use crate::lap_timer::{LapTime, LapTimer};

/// N 台ぶんの [`LapTimer`] をまとめて保持し、フィールド全体のファステストラップを追跡する。
///
/// 車両の識別は生成時の挿入順インデックス（`usize`）で行う。`sim-core` の
/// `VehicleId` を知らない（依存方向は `sim-race -> sim-track/sim-math` のみ）。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct RaceTiming {
    timers: Vec<LapTimer>,
    fastest: Option<(usize, LapTime)>,
}

impl RaceTiming {
    /// `car_count` 台ぶんの [`LapTimer`] を同じトラックに対して作る。
    pub fn new(track: &Track, car_count: usize) -> Self {
        Self {
            timers: (0..car_count).map(|_| LapTimer::new(track)).collect(),
            fastest: None,
        }
    }

    /// 台数。
    pub fn car_count(&self) -> usize {
        self.timers.len()
    }

    /// `car` 番目の [`LapTimer`]。
    pub fn timer(&self, car: usize) -> &LapTimer {
        &self.timers[car]
    }

    /// `car` 番目の車両位置スナップショットで状態を進める。**読み出し専用**。
    /// 新しいラップが確定した場合、その [`LapTime`] を返す。
    pub fn update(
        &mut self,
        car: usize,
        track: &Track,
        s: f64,
        tick: u64,
        max_ds: f64,
    ) -> Option<LapTime> {
        let lap = self.timers[car].update(track, s, tick, max_ds)?;
        // `is_timed == false` のラップ（`resync` を挟んだ部分区間）はファステスト
        // ラップの比較対象にしない（`LapTimer::personal_best` と同じ規約）。
        let is_fastest = lap.is_timed
            && match &self.fastest {
                Some((_, best)) => lap.ticks < best.ticks,
                None => true,
            };
        if is_fastest {
            self.fastest = Some((car, lap.clone()));
        }
        Some(lap)
    }

    /// フィールド全体のファステストラップ（車両インデックスと合わせて）。
    pub fn fastest_lap(&self) -> Option<(usize, &LapTime)> {
        self.fastest.as_ref().map(|(car, lap)| (*car, lap))
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
