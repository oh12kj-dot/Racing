//! 順位・Gap・Interval・Classification。TASK-3-6 契約。
//!
//! **順位の正は `(laps_completed, s)` の辞書順（降順）だけ**（`CLAUDE.md` 原則 7）。ここでの `s` は
//! S/F ラインからの前進距離（[`sim_track::distance_from_start_finish`]）。
//! `sim-core::World::standings()` と同じ比較規則をこの crate 内で独立に実装する
//! （依存方向が `sim-race -> sim-track/sim-math` のみで `sim-core` を呼べないため。
//! `World::standings()` 自体には触れない——TASK-3-6 契約）。
//!
//! `Gap`（首位との差）/ `Interval`（直前の車との差）は**時間**で表す。
//! 同一ラップの車どうしは「基準車（首位 or 直前車）が、今この車がいる弧長に
//! 到達したのは何 tick 前だったか」を基準車自身の走行履歴から逆引きして求める
//! （実際のタイミングシステムと同じ「タイムギャップ」の定義）。速度の瞬時値を
//! 使わないため、発進直後や速度ゼロの局面でも破綻しない。周回差がある場合は
//! 秒に混ぜず `GapTime::LapsDown` として独立に表現する。

use std::collections::VecDeque;

use crate::lap_timer::LapTime;
use crate::timing::RaceTiming;

/// Gap / Interval の表現。周回遅れは秒に混ぜない（TASK-3-6 Scope 2）。
///
/// 周回遅れの判定は**周回カウンタの差ではなく積算距離の差**
/// （`laps * track_length + distance_from_start_finish(s)`）が 1 周長以上かどうかで行う
/// （Architect 監査 B1: S/F 通過タイミングがずれているだけの同一周回の車を
/// 誤って `LapsDown` にしないため）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GapTime {
    /// 同一ラップ内の時間差 [s]。負値にはならない（クランプ済み）。
    Seconds(f64),
    /// 周回遅れ（基準車との周回差）。
    LapsDown(u32),
}

/// [`Classification::update`] への 1 台ぶんの入力。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarInput {
    /// 完了ラップ数。
    pub laps: u32,
    /// 現在のセンターライン弧長。
    pub s: f64,
    /// リタイア済みなら `true`。リタイア車は順位・Gap から除外する
    /// （`VehicleId` は添字なので配列からは削除しない。TASK-3-5 Scope 4）。
    pub retired: bool,
}

/// 1 台ぶんの順位表エントリ。
#[derive(Debug, Clone, PartialEq)]
pub struct ClassificationEntry {
    /// `CarInput` スライス中の添字（`VehicleId` 相当）。
    pub car: usize,
    /// 順位（1 始まり。リタイア車を除いた中での順位）。
    pub position: usize,
    /// 完了ラップ数。
    pub laps: u32,
    /// 現在のセンターライン弧長。
    pub s: f64,
    /// 首位との差。首位自身は `None`。
    pub gap: Option<GapTime>,
    /// 直前の車との差。首位自身は `None`。
    pub interval: Option<GapTime>,
    /// この車の自己ベストラップ（未計時なら `None`）。
    pub personal_best: Option<LapTime>,
    /// この車が現時点のセッションファステストラップの保持者か。
    pub is_fastest_lap: bool,
}

/// 1 台ぶんの走行履歴（`(tick, total_s)` の tick 昇順列）。`total_s` は
/// `Classification::total_s`（S/F原点の積算距離）——周回をまたいでも単調に増える
/// 「積算距離」で、これを使って基準車の履歴を逆引きする。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
struct History {
    samples: VecDeque<(u64, f64)>,
}

impl History {
    fn new() -> Self {
        Self {
            samples: VecDeque::new(),
        }
    }

    fn push(&mut self, tick: u64, total_s: f64) {
        // `total_s`（S/F原点の積算距離）は周回をまたいでも単調非減少のはず
        // （F3・Opus 5 follow-up 2026-09-22）。ここが破れると Gap/Interval の
        // 逆引き二分探索が誤動作するので、後退が起きた時点で早期に検出する。
        debug_assert!(
            self.samples
                .back()
                .is_none_or(|&(_, prev_total_s)| total_s >= prev_total_s),
            "History::push: total_s が後退した（前回 {:?}, 今回 {total_s}）",
            self.samples.back(),
        );
        self.samples.push_back((tick, total_s));
    }

    /// `tick_now - max_ticks` より前のサンプルを捨てる。
    fn prune(&mut self, tick_now: u64, max_ticks: u64) {
        let cutoff = tick_now.saturating_sub(max_ticks);
        while let Some(&(t, _)) = self.samples.front() {
            if t < cutoff && self.samples.len() > 1 {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// この履歴が `target_total_s` に到達した tick を線形補間で返す
    /// （実際にサンプル点が刻んだ tick の間を補間するだけで、外挿はしない）。
    ///
    /// - 履歴が空、または `target_total_s` が最古のサンプルより手前
    ///   （＝いつ到達したかが記録範囲より前で分からない）場合は `None`。
    /// - `target_total_s` が最新のサンプルより先（＝まだ到達していない）
    ///   場合も `None`。
    ///
    /// `total_s` は前進走行の下で単調非減少である前提で二分探索する
    /// （呼び出し履歴は `Classification::update` が毎 tick 積むだけの実測列。
    /// 停止・僅かな後退での局所的な非単調はあり得るが、その区間では
    /// 直前の tick を返すだけで安全側に倒れる——下記のクランプ参照）。
    fn tick_at(&self, target_total_s: f64) -> Option<f64> {
        let n = self.samples.len();
        if n == 0 {
            return None;
        }
        let first = self.samples[0];
        let last = self.samples[n - 1];
        if target_total_s < first.1 || target_total_s > last.1 {
            return None;
        }
        // `target_total_s` 以上になる最小の添字を二分探索する。
        let mut lo = 0usize;
        let mut hi = n - 1;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.samples[mid].1 < target_total_s {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo == 0 {
            return Some(self.samples[0].0 as f64);
        }
        let (t0, s0) = self.samples[lo - 1];
        let (t1, s1) = self.samples[lo];
        if s1 <= s0 {
            // 停止／後退区間（進捗なし）。補間不能なので手前の tick を返す。
            return Some(t0 as f64);
        }
        let frac = (target_total_s - s0) / (s1 - s0);
        Some(t0 as f64 + frac * (t1 as f64 - t0 as f64))
    }
}

/// 順位・Gap・Interval の確定器（レース全体で 1 個）。
///
/// 乱数・時刻依存・グローバル状態は一切持たない。`update` は呼び出しごとに
/// 単調増加する `tick` と、その tick の車ごとのスナップショットだけを読む
/// 読み出し専用の計算であり、`World` / `VehicleState` を書き換える経路を持たない。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Classification {
    track_length: f64,
    /// S/Fラインの弧長。積算距離はここを原点にする（監査 A1-1-26:
    /// `start_finish_s != 0` でも Gap の積算距離が壊れないように）。
    start_finish_s: f64,
    history: Vec<History>,
    max_history_ticks: u64,
}

impl Classification {
    /// `car_count` 台ぶんの履歴を保持する確定器を作る。
    ///
    /// `max_history_ticks`: Gap/Interval の逆引きに使う走行履歴をどれだけ
    /// 遡って保持するか（sim tick 数）。これを超える Gap は解決できず
    /// `gap`/`interval` が実際に `None` になる（Architect 監査 B2: 記録開始
    /// 直後や履歴トリムで届かない場合に `Seconds(0.0)` を返すと、実際は
    /// 大きく離れている車がテールに張り付いているように見えてしまう）。
    /// 呼び出し側で妥当な上限を選ぶこと。例えば 5 分ぶんなら
    /// `(300.0 / sim_dt).ceil() as u64`。
    pub fn new(
        track_length: f64,
        start_finish_s: f64,
        car_count: usize,
        max_history_ticks: u64,
    ) -> Self {
        Self {
            track_length,
            start_finish_s,
            history: (0..car_count).map(|_| History::new()).collect(),
            max_history_ticks,
        }
    }

    /// S/F ラインからの前進距離。順位と積算距離の両方がこれを使う。
    fn from_line(&self, s: f64) -> f64 {
        sim_track::distance_from_start_finish(s, self.start_finish_s, self.track_length)
    }

    /// 車 `car` の積算距離（S/F を原点に `laps * track_length + from_line(s)`）。
    /// `start_finish_s == 0` では従来の `laps * track_length + s` とビット一致する。
    /// ラップはS/F跨ぎで数えるため、この形でのみ周回をまたぐ連続した単調積算になる。
    fn total_s(&self, laps: u32, s: f64) -> f64 {
        // Forward distance from the S/F line in [0, L). (The signed shortest
        // delta would fold at the antipode and break monotonicity.)
        laps as f64 * self.track_length + self.from_line(s)
    }

    /// 1 tick ぶん進める。`cars[i]` の添字が `CarInput` の `car` フィールドと
    /// 一致する。`timing` は `PersonalBest`/`FastestLap` の唯一の正（TASK-3-3 の
    /// `RaceTiming`）——このメソッドはそこから読むだけで、`timing` を書き換えない。
    ///
    /// 返り値は**リタイア車を除いた**順位順（先頭が首位）。順位が同着
    /// （同一 `laps`・同一 `s`）のときは `cars` の並び順（スポーン順）を保つ
    /// （安定ソート）。
    pub fn update(
        &mut self,
        tick: u64,
        sim_dt: f64,
        cars: &[CarInput],
        timing: &RaceTiming,
    ) -> Vec<ClassificationEntry> {
        assert_eq!(
            cars.len(),
            self.history.len(),
            "Classification::update: car count mismatch with Classification::new"
        );

        // 1. 履歴を更新する（リタイア車も記録は続ける——復帰の可能性を排除しない。
        //    ただし順位・Gap の出力からは除外する）。
        for (i, car) in cars.iter().enumerate() {
            let total_s = self.total_s(car.laps, car.s);
            self.history[i].push(tick, total_s);
            self.history[i].prune(tick, self.max_history_ticks);
        }

        // 2. 順位（`(laps, s)` の辞書順・降順）。`sim-core::World::standings()` と
        //    同じ比較規則。リタイア車を除く。
        let mut order: Vec<usize> = (0..cars.len()).filter(|&i| !cars[i].retired).collect();
        order.sort_by(|&a, &b| {
            let ca = &cars[a];
            let cb = &cars[b];
            cb.laps.cmp(&ca.laps).then_with(|| {
                self.from_line(cb.s)
                    .partial_cmp(&self.from_line(ca.s))
                    .unwrap_or(core::cmp::Ordering::Equal)
            })
        });

        let fastest_car = timing.fastest_lap().map(|(car, _)| car);

        // 3. Gap（先頭との差）/ Interval（直前との差）。
        let mut out = Vec::with_capacity(order.len());
        for (pos, &car_idx) in order.iter().enumerate() {
            let car = &cars[car_idx];
            let car_total_s = self.total_s(car.laps, car.s);
            let gap = if pos == 0 {
                None
            } else {
                let leader_idx = order[0];
                let leader = &cars[leader_idx];
                self.time_gap(
                    leader_idx,
                    self.total_s(leader.laps, leader.s),
                    car_total_s,
                    sim_dt,
                )
            };
            let interval = if pos == 0 {
                None
            } else {
                let ahead_idx = order[pos - 1];
                let ahead = &cars[ahead_idx];
                self.time_gap(
                    ahead_idx,
                    self.total_s(ahead.laps, ahead.s),
                    car_total_s,
                    sim_dt,
                )
            };
            out.push(ClassificationEntry {
                car: car_idx,
                position: pos + 1,
                laps: car.laps,
                s: car.s,
                gap,
                interval,
                personal_best: timing.timer(car_idx).personal_best().cloned(),
                is_fastest_lap: fastest_car == Some(car_idx),
            });
        }
        out
    }

    /// 基準車（`reference_idx`、積算距離 `reference_total_s`）を基準にした、
    /// 積算距離 `car_total_s` の車の Gap/Interval。
    ///
    /// 周回遅れの判定は積算距離の差が 1 周長以上かどうかで行う（周回カウンタの
    /// 差ではない——S/F 通過タイミングがずれているだけの同一周回の車を誤って
    /// `LapsDown` にしないため。Architect 監査 B1）。1 周長未満なら基準車の
    /// 履歴を逆引きして秒を出す。履歴が届かない場合（記録開始直後・
    /// 履歴トリムで範囲外）は `None` を返す（Architect 監査 B2）。
    fn time_gap(
        &self,
        reference_idx: usize,
        reference_total_s: f64,
        car_total_s: f64,
        sim_dt: f64,
    ) -> Option<GapTime> {
        let diff = reference_total_s - car_total_s;
        if diff >= self.track_length {
            return Some(GapTime::LapsDown((diff / self.track_length).floor() as u32));
        }
        let reference = &self.history[reference_idx];
        match reference.tick_at(car_total_s) {
            Some(reference_tick) => {
                let now_tick = reference
                    .samples
                    .back()
                    .map(|&(t, _)| t as f64)
                    .unwrap_or(reference_tick);
                let gap_ticks = (now_tick - reference_tick).max(0.0);
                Some(GapTime::Seconds(gap_ticks * sim_dt))
            }
            // 履歴が届かない（記録開始直後・履歴トリムで範囲外）: 未解決。
            None => None,
        }
    }
}
