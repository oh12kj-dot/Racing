use sim_track::Track;

/// 1 セクターの確定所要時間。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectorTime {
    /// セクター番号（0 始まり。`Track::sector_of` と同じ規約）。
    pub sector: usize,
    /// 所要 sim tick 数。
    pub ticks: u64,
}

/// 1 周の確定タイム。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LapTime {
    /// 周回番号（1 始まり）。
    pub lap: u32,
    /// 合計 sim tick 数。**`sectors` の `ticks` の総和と厳密に一致する**
    /// （[`LapTimer`] が同じ境界イベント列から両方を構成するため。T-RACE-04）。
    pub ticks: u64,
    /// セクターごとの所要 tick 数。周回順（訪問順）。
    pub sectors: Vec<SectorTime>,
}

impl LapTime {
    /// 秒への変換（出力・表示のみで使う。内部状態は tick 数のまま保持する）。
    pub fn seconds(&self, sim_dt: f64) -> f64 {
        self.ticks as f64 * sim_dt
    }
}

/// 隣接セクター遷移の向き。`None` は 2 区画以上のジャンプ（テレポート等の疑い）。
fn adjacent_step(prev: usize, new: usize, n: usize) -> Option<i64> {
    if new == prev {
        Some(0)
    } else if new == (prev + 1) % n {
        Some(1)
    } else if prev == (new + 1) % n {
        Some(-1)
    } else {
        None
    }
}

/// 周回・セクターの確定器（1 台ぶん）。
///
/// # 設計（D-3 の解決・S/F アンカリング）
///
/// 内部に符号付き「セクター走行距離計」`odometer` を持つ。隣接セクターへの
/// 前進遷移で `+1`、後退遷移で `-1` する（弧長で見て `max_ds` を超える移動は
/// テレポートの疑いとして無視し、`odometer` を動かさず現在位置へ再同期する——
/// `sim_track::detect_lap_crossing` の `Suspect` と同じ考え方）。
///
/// `odometer` の**史上最大値**（high-water mark）が新しい整数へ達したときだけ
/// 「新しいセクター境界へ到達した」というイベントを発生させる。史上最大値を
/// 更新しない限りイベントは発生しないため、S/F ライン上で何度往復しても
/// 二重にラップを加算しない——**Forward-only カウンタが持っていた D-3 の不正
/// （振動 1 往復ごとに +1）を構造的に排除する。**
///
/// **ラップ確定は `Track::start_finish_s` が属するセクター（`sf_sector`）への
/// 前進到達でのみ発火する**（スポーン地点に依存する固定回数のイベントカウントでは
/// ない）。スポーン地点が `sf_sector` でない場合、最初の `sf_sector` 到達は
/// 「アウトラップ」（グリッドから S/F までの半端な区間）としてラップに数えず
/// 破棄し、そこから初めて計時を始める。これにより:
///
/// - 契約の「S1→S2→S3 を順に通過してから S/F を Forward 跨ぎでのみ +1」が
///   文字どおり実装される（`odometer` が隣接遷移でしか動かないため、
///   `sf_sector` へ再到達するには残り全セクターを順に通過するしかない）。
/// - スポーン位置が異なる車どうしでも、`laps_completed` が同じ物理ラインを
///   基準に増える——`CLAUDE.md` 原則 7（`(laps_completed, s)` の辞書順で
///   順位を決める）が、グリッド位置に依らず正しく成立する。
pub struct LapTimer {
    n_sectors: usize,
    sf_sector: usize,
    initialized: bool,
    started: bool,
    last_s: f64,
    last_sector: usize,
    odometer: i64,
    high_water: i64,
    last_event_tick: u64,
    laps_completed: u32,
    current: Vec<SectorTime>,
    last_lap: Option<LapTime>,
    personal_best: Option<LapTime>,
}

impl LapTimer {
    /// 新しい確定器を作る。`track` のセクター数（`sector_boundaries().len() + 1`）を
    /// 固定して使う。
    ///
    /// # Panics
    ///
    /// `track` のセクター数が 3 未満の場合。1 セクター（`sector_splits` が空）では
    /// セクター遷移が一度も起きず検出が機能しない。**2 セクターも不可**——
    /// `adjacent_step` は「隣のセクターへ進んだ」と「隣のセクターから戻った」を
    /// セクター番号の差だけで区別するが、セクターが 2 つしかないと前進と後退が
    /// 同じ遷移（`0<->1`）になり区別できず、後退が前進として誤カウントされて
    /// D-3 の不正（振動の過剰計上）が再発する。
    pub fn new(track: &Track) -> Self {
        let n_sectors = track.sector_boundaries().len() + 1;
        assert!(
            n_sectors >= 3,
            "LapTimer requires at least 3 sectors; with 2 sectors forward and backward \
             transitions between them are indistinguishable by sector index alone"
        );
        let sf_sector = track.sector_of(track.start_finish_s());
        Self {
            n_sectors,
            sf_sector,
            initialized: false,
            started: false,
            last_s: 0.0,
            last_sector: 0,
            odometer: 0,
            high_water: 0,
            last_event_tick: 0,
            laps_completed: 0,
            current: Vec::new(),
            last_lap: None,
            personal_best: None,
        }
    }

    /// 完了ラップ数。
    pub fn laps_completed(&self) -> u32 {
        self.laps_completed
    }

    /// 直近に確定したラップタイム。
    pub fn last_lap(&self) -> Option<&LapTime> {
        self.last_lap.as_ref()
    }

    /// 自己ベストラップタイム。
    pub fn personal_best(&self) -> Option<&LapTime> {
        self.personal_best.as_ref()
    }

    /// トラック局所座標のスナップショットで状態を進める。**読み出し専用**——
    /// `track` / 呼び出し元の車両状態を一切書き換えない。
    ///
    /// - `s`: 現在のセンターライン弧長。
    /// - `tick`: 現在の sim tick（呼び出しごとに単調増加させること）。
    /// - `max_ds`: 前回呼び出しからの移動として正当とみなす最大弧長 [m]。
    ///   これを超える移動は `Track::signed_delta_s` で検出し、テレポートの
    ///   疑いとして再同期する。**進行中のセクター計時は破棄し（`current` を
    ///   空にする）、次に S/F へ到達するまでを新しいアウトラップとして扱う**
    ///   （テレポート跨ぎの区間はどのセクターの実測にもならない）。
    ///
    /// 新しいラップが確定した場合、その [`LapTime`] を返す。
    pub fn update(&mut self, track: &Track, s: f64, tick: u64, max_ds: f64) -> Option<LapTime> {
        let new_sector = track.sector_of(s);

        if !self.initialized {
            self.initialized = true;
            self.started = new_sector == self.sf_sector;
            self.last_s = s;
            self.last_sector = new_sector;
            self.last_event_tick = tick;
            return None;
        }

        let delta = track.signed_delta_s(self.last_s, s);
        self.last_s = s;

        if delta.abs() > max_ds {
            self.resync(new_sector, tick);
            return None;
        }

        match adjacent_step(self.last_sector, new_sector, self.n_sectors) {
            Some(0) => None,
            Some(1) => {
                let exited_sector = self.last_sector;
                self.odometer += 1;
                self.last_sector = new_sector;
                self.on_forward_progress(exited_sector, new_sector, tick)
            }
            Some(-1) => {
                self.odometer -= 1;
                self.last_sector = new_sector;
                None
            }
            _ => {
                // 1 呼び出しで 2 セクター以上ジャンプ（`max_ds` チェックを通過するほど
                // セクターが短い場合）。テレポート同様、静かに再同期する。
                self.resync(new_sector, tick);
                None
            }
        }
    }

    /// テレポート／リセットの疑いがある移動を受けて再同期する。
    /// **ラップ計上には一切影響させない**——`odometer`/`high_water`/
    /// `laps_completed`/`personal_best` は不変。進行中のセクター計時
    /// （`current`）だけを破棄し、次の S/F 到達をアウトラップとして扱い直す
    /// （そうしないと、テレポート跨ぎで欠落した区間の時間が次のラップに
    /// 混入し、T-RACE-04 のセクター内訳が意味的に破損する）。
    fn resync(&mut self, new_sector: usize, tick: u64) {
        self.last_sector = new_sector;
        self.last_event_tick = tick;
        self.current.clear();
        self.started = new_sector == self.sf_sector;
    }

    fn on_forward_progress(
        &mut self,
        exited_sector: usize,
        entered_sector: usize,
        tick: u64,
    ) -> Option<LapTime> {
        if self.odometer <= self.high_water {
            // 既に到達済みの高水準点まで戻ってきただけ（振動）。二重加算しない。
            return None;
        }
        self.high_water = self.odometer;
        let ticks = tick.saturating_sub(self.last_event_tick);
        self.last_event_tick = tick;

        if entered_sector == self.sf_sector {
            if !self.started {
                // アウトラップ完了。ここから計時を始める（時間は破棄・ラップ扱いしない）。
                self.started = true;
                self.current.clear();
                return None;
            }
            // S/F への前進到達 = ラップ確定。直前セクター（`exited_sector`）の
            // 所要時間を最後に積んでから確定する。
            self.current.push(SectorTime {
                sector: exited_sector,
                ticks,
            });
            self.laps_completed += 1;
            let total: u64 = self.current.iter().map(|s| s.ticks).sum();
            let lap = LapTime {
                lap: self.laps_completed,
                ticks: total,
                sectors: std::mem::take(&mut self.current),
            };
            if self
                .personal_best
                .as_ref()
                .is_none_or(|pb| lap.ticks < pb.ticks)
            {
                self.personal_best = Some(lap.clone());
            }
            self.last_lap = Some(lap.clone());
            return Some(lap);
        }

        if self.started {
            self.current.push(SectorTime {
                sector: exited_sector,
                ticks,
            });
        }
        None
    }
}
