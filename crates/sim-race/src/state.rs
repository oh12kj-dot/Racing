//! レース全体の状態遷移とスタート手順。TASK-3-5 契約
//! （`TODO.md`「### TASK-3-5 Architect 裁定」が Scope 2/5 と touch list を確定した）。
//!
//! この crate は `ControlInput` を知らない（`sim-race` の依存は `sim-math`/`sim-track`
//! のみ・TASK-3-3 契約）。よってここでは「車ごとに保持中か否か」という**意味論だけ**を
//! 返し、`Some(sim_core::STATIONARY_HOLD) / None` への翻訳は配線層（`sim-core/tests/**`）
//! が行う。`build_grid` がトラック形状以外を閉包で受け取り配線をテスト側へ置いたのと
//! 同じ形（`grid.rs` のドキュメント参照）。

/// レース全体の進行状態。**全体を先に定義する**（後から形を変えないため）。
/// `SafetyCar` / `RedFlag` は enum に定義だけして Phase 3 では遷移させない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaceState {
    /// グリッド配置前／配置直後の静止状態。フォーメーションラップは走らせない
    /// （TASK-3-5 の `Formation` はこの意味に限定する）。
    Formation,
    /// 全車がグリッド位置で静止。
    Gridded,
    /// スタートシグナルへ向けた決定的な tick カウント中。
    Countdown,
    /// スタート済み。車ごとに `reaction_time` から決まる tick まで保持が続く。
    Green,
    /// 首位が規定周回を完了した。以降の車はチェッカーを受けるまで走り切る
    /// （このタスクでは保持しない。走行の停止は呼び出し側の責務）。
    Finished,
    /// レース中断。全車を保持する。
    Aborted,
    /// セーフティカー。Phase 3 では遷移しない（定義のみ）。
    SafetyCar,
    /// 赤旗。Phase 3 では遷移しない（定義のみ）。
    RedFlag,
}

impl RaceState {
    /// Whether the race runs after the start: `Green` or `Finished` (cars not held by the
    /// state). `Aborted`, `SafetyCar` and `RedFlag` hold or neutralise the field, so the pit
    /// deadlines do not run then (6B Open 10, [`crate::PitControl::update_running`]).
    pub fn race_runs(self) -> bool {
        matches!(self, RaceState::Green | RaceState::Finished)
    }
}

/// [`RaceControl::try_transition`] が許さない遷移を試みた。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionError {
    /// 遷移元。
    pub from: RaceState,
    /// 試みた遷移先。
    pub to: RaceState,
}

impl core::fmt::Display for TransitionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "illegal race state transition: {:?} -> {:?}",
            self.from, self.to
        )
    }
}

impl std::error::Error for TransitionError {}

/// [`RaceControl`] の初期化パラメータ。引数個数を抑えるための束ね役（意味は持たない）。
#[derive(Debug, Clone, Copy)]
pub struct RaceConfig {
    /// 呼び出し側が渡す 1 sim tick の秒数（`sim_driver::SIM_DT` を想定）。
    pub sim_dt: f64,
    /// `Countdown` に入ってから `Green` へ自動遷移するまでの sim tick 数。
    /// **決定的な定数**（乱数を入れない。ばらつかせるなら別途 race RNG を
    /// 原因側に作用させる設計が必要）。
    pub countdown_ticks: u64,
    /// レースの規定周回数。首位がこれを完了した時点で `Finished` へ遷移する。
    pub total_laps: u32,
    /// 弧長 `s` が `retire_stall_ds` 未満しか進まない状態がこの sim tick 数
    /// 続いたら、その車を `Retired` とみなす。
    pub retire_stall_ticks: u64,
    /// 「進んでいない」とみなす弧長の閾値 [m]。
    pub retire_stall_ds: f64,
}

/// 1 tick ぶんの車の状態（読み出し専用スナップショット）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarSnapshot {
    /// 完了ラップ数（`World::vehicles()[i].laps_completed` 相当）。
    pub laps: u32,
    /// 現在のセンターライン弧長。
    pub s: f64,
}

/// `Green` 後の解放 tick を決定的に計算する（`ceil` で切り上げ）。
/// `RaceControl` 内部から使うほか、単体でテストできるよう公開する。
pub fn release_tick(green_sim_tick: u64, reaction_time_s: f64, sim_dt: f64) -> u64 {
    let delay_ticks = (reaction_time_s / sim_dt).ceil().max(0.0) as u64;
    green_sim_tick + delay_ticks
}

/// `from -> to` が Phase 3 で許される遷移か。
fn allowed(from: RaceState, to: RaceState) -> bool {
    use RaceState::*;
    matches!(
        (from, to),
        (Formation, Gridded)
            | (Gridded, Countdown)
            | (Countdown, Green)
            | (Formation, Aborted)
            | (Gridded, Aborted)
            | (Countdown, Aborted)
            | (Green, Aborted)
            | (Green, Finished)
    )
}

/// レース状態機械（1 レースぶん）。`ControlInput` を知らない・乱数を持たない
/// （`reaction_time` は呼び出し側が `World::driver(id).model().reaction_time` から
/// 集めて [`RaceControl::new`] へ渡す。ここでは乱数を一切消費しない）。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct RaceControl {
    state: RaceState,
    cfg: RaceConfig,
    reaction_times_s: Vec<f64>,
    current_sim_tick: u64,
    countdown_start_tick: Option<u64>,
    green_sim_tick: Option<u64>,
    release_sim_tick: Vec<Option<u64>>,
    retired: Vec<bool>,
    last_progress_s: Vec<f64>,
    last_progress_tick: Vec<u64>,
}

impl RaceControl {
    /// `reaction_times_s[i]` が車 `i`（`VehicleId(i)` と同じ添字）の反応時間。
    pub fn new(reaction_times_s: &[f64], cfg: RaceConfig) -> Self {
        let n = reaction_times_s.len();
        Self {
            state: RaceState::Formation,
            cfg,
            reaction_times_s: reaction_times_s.to_vec(),
            current_sim_tick: 0,
            countdown_start_tick: None,
            green_sim_tick: None,
            release_sim_tick: vec![None; n],
            retired: vec![false; n],
            last_progress_s: vec![0.0; n],
            last_progress_tick: vec![0; n],
        }
    }

    /// 現在の状態。
    pub fn state(&self) -> RaceState {
        self.state
    }

    /// `Green` へ遷移した sim tick（未遷移なら `None`）。
    pub fn green_sim_tick(&self) -> Option<u64> {
        self.green_sim_tick
    }

    /// 車 `i` の解放 tick（`Green` 遷移前は `None`）。
    pub fn release_sim_tick(&self, i: usize) -> Option<u64> {
        self.release_sim_tick.get(i).copied().flatten()
    }

    /// 車 `i` を静止保持すべきか。配線層がこれを見て
    /// `Some(sim_core::STATIONARY_HOLD)`（保持） / `None`（AI の出力をそのまま使う）
    /// を選ぶ。
    ///
    /// - `Formation` / `Gridded` / `Countdown` / `Aborted`: 全車保持
    /// - `Green`: 車 `i` は `current_sim_tick < release_sim_tick[i]` の間だけ保持
    /// - `Finished`: 保持しない（チェッカーまで走り切る）
    /// - `SafetyCar` / `RedFlag`: Phase 3 では遷移しないため未到達だが、
    ///   安全側として保持扱いにする
    /// - リタイア車は状態にかかわらず常に保持する（静止時の後退 creep が
    ///   S/F を逆跨ぎしてラップ数を汚染するのを防ぐ。実測済み・Architect 裁定 §1）
    pub fn is_held(&self, i: usize) -> bool {
        if self.is_retired(i) {
            return true;
        }
        match self.state {
            RaceState::Formation
            | RaceState::Gridded
            | RaceState::Countdown
            | RaceState::Aborted
            | RaceState::SafetyCar
            | RaceState::RedFlag => true,
            RaceState::Green => match self.release_sim_tick(i) {
                Some(release) => self.current_sim_tick < release,
                None => true,
            },
            RaceState::Finished => false,
        }
    }

    /// Retires car `i` (a DNF, Phase 6B: a Beached car). Retired cars are held, leave the
    /// classification and are not blue-flag eligible through the existing paths.
    pub fn retire(&mut self, i: usize) {
        if let Some(slot) = self.retired.get_mut(i) {
            *slot = true;
        }
    }

    /// Marks car `i` as having progressed (Phase 6B): the wiring calls it for a car holding a
    /// pit call, whose deadlines are race control's, so the stall rule does not apply to it.
    pub fn hold_progress(&mut self, i: usize, s: f64, sim_tick: u64) {
        if let (Some(a), Some(b)) = (
            self.last_progress_s.get_mut(i),
            self.last_progress_tick.get_mut(i),
        ) {
            *a = s;
            *b = sim_tick;
        }
    }

    /// 車 `i` がリタイア済みか。
    pub fn is_retired(&self, i: usize) -> bool {
        self.retired.get(i).copied().unwrap_or(false)
    }

    /// 遷移テーブルに従って状態を進める。許されない遷移は状態を変えず `Err` を返す
    /// （T-RACE-07: 不正な状態遷移ゼロ）。
    pub fn try_transition(&mut self, to: RaceState) -> Result<(), TransitionError> {
        if !allowed(self.state, to) {
            return Err(TransitionError {
                from: self.state,
                to,
            });
        }
        if to == RaceState::Countdown {
            self.countdown_start_tick = None;
        }
        self.state = to;
        Ok(())
    }

    /// 1 sim tick ぶん進める。**`sim_tick` は呼び出しごとに単調増加させること**
    /// （`World::sim_tick()` をそのまま渡す想定）。
    ///
    /// - `Countdown`: 突入した tick を基準に `countdown_ticks` 経過したら `Green` へ
    ///   自動遷移し、全車の `release_sim_tick` を確定する（唯一の自動遷移。
    ///   これが Scope 2 の「決定的な tick カウント」シグナル）。
    /// - `Green`: 弧長 `s` が `retire_stall_ds` 未満しか進まない状態が
    ///   `retire_stall_ticks` 続いた車を `Retired` にする。首位が `total_laps` を
    ///   完了したら `Finished` へ遷移する（他車は呼び出し側がチェッカーまで走らせる）。
    pub fn update(&mut self, sim_tick: u64, cars: &[CarSnapshot]) {
        self.update_with_queue_wait(sim_tick, cars, |_| false);
    }

    /// A race-session policy may excuse an otherwise due stall if there is a
    /// currently confirmed queue. Only the mechanical stall timer is renewed.
    pub fn update_with_queue_wait(
        &mut self,
        sim_tick: u64,
        cars: &[CarSnapshot],
        mut waiting: impl FnMut(usize) -> bool,
    ) {
        self.current_sim_tick = sim_tick;

        if self.state == RaceState::Countdown {
            let start = *self.countdown_start_tick.get_or_insert(sim_tick);
            if sim_tick.saturating_sub(start) >= self.cfg.countdown_ticks {
                self.state = RaceState::Green;
                self.green_sim_tick = Some(sim_tick);
                for (i, release) in self.release_sim_tick.iter_mut().enumerate() {
                    let rt = self.reaction_times_s.get(i).copied().unwrap_or(0.0);
                    *release = Some(release_tick(sim_tick, rt, self.cfg.sim_dt));
                }
                // last_progress は Green 遷移の瞬間の位置を起点にする
                // （Gridded/Countdown 中は s が動かないので Retired 判定の基準を汚さない）。
                // Cars beyond the configured field are skipped, as the retire check below
                // skips them (audit A1-1-30: the index panicked on a longer input).
                for ((last_s, last_tick), car) in self
                    .last_progress_s
                    .iter_mut()
                    .zip(self.last_progress_tick.iter_mut())
                    .zip(cars)
                {
                    *last_s = car.s;
                    *last_tick = sim_tick;
                }
            }
        }

        if self.state != RaceState::Green {
            return;
        }

        for (i, car) in cars.iter().enumerate() {
            if self.retired.get(i).copied().unwrap_or(true) {
                continue;
            }
            if (car.s - self.last_progress_s[i]).abs() >= self.cfg.retire_stall_ds {
                self.last_progress_s[i] = car.s;
                self.last_progress_tick[i] = sim_tick;
            } else if sim_tick.saturating_sub(self.last_progress_tick[i])
                >= self.cfg.retire_stall_ticks
            {
                if waiting(i) {
                    self.last_progress_tick[i] = sim_tick;
                } else {
                    self.retired[i] = true;
                }
            }
        }

        if cars.iter().any(|c| c.laps >= self.cfg.total_laps) {
            // `try_transition` を経由する（Green -> Finished は許可済みの遷移）。
            // 遷移不可のときは state を変えない（到達しない想定: Green からのみ呼ぶ）。
            let _ = self.try_transition(RaceState::Finished);
        }
    }

    /// Continue the ordinary progress timer after the winner takes the flag, for unfinished
    /// obstructions confirmed by the caller. Only checked obstructions can be retired;
    /// this never retires followers merely for standing in a queue or changes race state.
    pub fn retire_confirmed_post_finish_stalls(
        &mut self,
        cars: &[CarSnapshot],
        obstructing: &[bool],
    ) {
        if self.state != RaceState::Finished {
            return;
        }
        let tick = self.current_sim_tick;
        for (i, car) in cars.iter().enumerate() {
            if self.retired.get(i).copied().unwrap_or(true) || car.laps >= self.cfg.total_laps {
                continue;
            }
            if (car.s - self.last_progress_s[i]).abs() >= self.cfg.retire_stall_ds {
                self.last_progress_s[i] = car.s;
                self.last_progress_tick[i] = tick;
            } else if obstructing.get(i).copied().unwrap_or(false)
                && tick.saturating_sub(self.last_progress_tick[i]) >= self.cfg.retire_stall_ticks
            {
                self.retired[i] = true;
            }
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use checkpoint_schema::RaceControlCheckpointCodec;
