//! ダッシュ表示（TPMS・燃料計）の読み値とその知覚遅延線（Phase 6A-3、
//! `docs/phase-6-tyres-fuel.md` §3.6）。
//!
//! `DashReading` はドライバーが消耗品について得られる**唯一の**情報で、World が真値から
//! センサモデル（量子化・1 Hz サンプルホールド）を通して作る。摩耗・`grip_factor`・
//! `friction_limit`・`grip_usage` は観測できない。Driver はこの値を知覚遅延線に通し、
//! `grip_belief` が `g_plan` / `m_plan` を作るのに使う（6A-4）。

use std::collections::VecDeque;

/// ダッシュの読み値。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DashReading {
    /// タイヤ温度 [degC]（前軸平均, 後軸平均）。1 degC 量子化。
    pub tyre_temp_c: [f64; 2],
    /// 燃料 [kg]。0.5 kg 量子化。燃料モデルが無効な車は `0.0`。
    pub fuel_kg: f64,
    /// 装着からの完了ラップ数。
    pub stint_laps: u32,
    /// コンパウンド ID（静的）。
    pub compound_id: u32,
}

/// `DashReading` の知覚遅延線。既存の知覚遅延（`Perception::preview_delay_ticks`）と同じ
/// tick 数だけ遅らせる。まだ遅延分が溜まっていない間は `None`（何も知覚していない）。
/// 乱数を引かない。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct DashDelay {
    delay: usize,
    queue: VecDeque<Option<DashReading>>,
}

impl DashDelay {
    pub(crate) fn new(delay: usize) -> Self {
        Self {
            delay,
            queue: VecDeque::with_capacity(delay + 2),
        }
    }

    /// この tick の観測を積み、`delay` tick 前の観測を返す。
    pub(crate) fn push(&mut self, now: Option<DashReading>) -> Option<DashReading> {
        self.queue.push_back(now);
        while self.queue.len() > self.delay + 1 {
            self.queue.pop_front();
        }
        if self.queue.len() == self.delay + 1 {
            self.queue.front().copied().flatten()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(f: f64) -> DashReading {
        DashReading {
            tyre_temp_c: [f, f],
            fuel_kg: f,
            stint_laps: 0,
            compound_id: 1,
        }
    }

    #[test]
    fn delays_by_exactly_n_ticks() {
        let mut q = DashDelay::new(3);
        let mut out = Vec::new();
        for k in 0..8 {
            out.push(q.push(Some(d(k as f64))));
        }
        assert_eq!(&out[..3], &[None, None, None]);
        for (k, o) in out.iter().enumerate().skip(3) {
            assert_eq!(*o, Some(d((k - 3) as f64)));
        }
    }

    #[test]
    fn zero_delay_is_passthrough_and_none_stays_none() {
        let mut q = DashDelay::new(0);
        assert_eq!(q.push(Some(d(5.0))), Some(d(5.0)));
        assert_eq!(q.push(None), None);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
