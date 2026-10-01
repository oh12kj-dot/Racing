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
    /// セクターごとの所要 tick 数。周回順（訪問順）。`start_finish_s` が
    /// セクター境界と一致しない場合、S/F を含むセクターは前半・後半に
    /// 分割されて 2 エントリになりうる（同じ `sector` 番号で 2 回現れる）。
    pub sectors: Vec<SectorTime>,
    /// `false` の場合、このラップ中に `resync`（テレポート／リセット疑いの
    /// ジャンプ）が発生しており、`ticks`/`sectors` はラップ全体ではなく
    /// 再同期後の一部区間のみを表す（不完全な記録）。**`laps_completed` へは
    /// 常に計上される**（`CLAUDE.md` 原則 7 の `(laps_completed, s)` 順位を
    /// 守るため）が、`ticks` を自己ベスト／ファステストラップの比較対象に
    /// 使ってはならない（`RaceTiming`/`LapTimer` は `is_timed == true` の
    /// ラップのみを比較に使う）。
    pub is_timed: bool,
}

impl LapTime {
    /// 秒への変換（出力・表示のみで使う。内部状態は tick 数のまま保持する）。
    pub fn seconds(&self, sim_dt: f64) -> f64 {
        self.ticks as f64 * sim_dt
    }
}

/// スポーン／再同期の着地点が「S/F ちょうど」とみなせる許容誤差 [m]。
/// 実車の寸法よりはるかに小さく、弧長スプラインの評価誤差よりは大きい値
/// （`ARCHITECTURE.md`/`docs` に記録された実測誤差上界は高々 `3.83e-8 m` 級）。
const ON_LINE_EPS_M: f64 = 1e-6;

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
/// **2 つの独立した符号付き odometer（それぞれに history-water mark による
/// 振動免疫を持つ）を持つ。**
///
/// 1. `sector_odometer`/`sector_high_water`: `Track::sector_of` の隣接セクター
///    遷移で `±1`。史上最大値が更新されたときだけ「セクター内の実測進捗」
///    イベントを発生させ、`current` へ所要時間を積む（純粋な内部計時用。
///    ラップの確定はしない）。
/// 2. `sf_odometer`/`sf_high_water`: **`Track::start_finish_s` そのものの
///    前進跨ぎ**（`sim_track::detect_lap_crossing` と同じ `signed_delta_s` に
///    よる相対位置判定）で `±1`。史上最大値が更新されたときだけ「S/F を
///    前進で跨いだ」イベントが発生し、**これだけがラップ確定のトリガー**。
///
/// どちらの odometer も history-water mark 方式なので、S/F ライン上・
/// セクター境界上のどちらで振動しても二重に加算しない
/// （Forward-only カウンタが持っていた D-3 の不正を構造的に排除する）。
///
/// **`sf_odometer` は `Track::sector_of` を経由しない直接判定**なので、
/// `start_finish_s` がセクター境界と一致しない一般のトラックでも正しく
/// 動作する。S/F を跨いだ瞬間に `current` の中身（そこまでに蓄積した
/// セクター時間）をそのままラップとして確定する——**「S/F を跨ぐこと自体」が
/// 確定条件であって、`sector_of` のどの値に到達したかではない**ため、
/// スポーン位置が異なる車どうしでも `laps_completed` は同じ物理ラインを
/// 基準に増える（`CLAUDE.md` 原則 7 の `(laps_completed, s)` 辞書順比較が
/// グリッド位置に依らず正しく成立する）。
pub struct LapTimer {
    n_sectors: usize,
    sf_s: f64,
    initialized: bool,
    started: bool,
    last_s: f64,
    last_sector: usize,
    sector_odometer: i64,
    sector_high_water: i64,
    sf_odometer: i64,
    sf_high_water: i64,
    /// `false` のとき、`current` に積んだ区間は `resync` を挟んでおり
    /// 次に確定するラップの `ticks`/`sectors` はラップ全体を表さない
    /// （Round 3 監査 N5: 以前は `resync` が `started` を巻き戻すことで
    /// ラップ確定自体を 1 回落としており `laps_completed` の順位を壊していた。
    /// `started`＝「一度でも S/F を跨いだか」は `resync` で変更しない不変量に
    /// 分離し、こちらの `timing_valid` だけを「直近の時間内訳が信頼できるか」
    /// の状態として `resync` が管理する）。
    timing_valid: bool,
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
    /// セクター遷移が一度も起きず内部進捗の計時が機能しない。**2 セクターも不可**——
    /// `adjacent_step` は「隣のセクターへ進んだ」と「隣のセクターから戻った」を
    /// セクター番号の差だけで区別するが、セクターが 2 つしかないと前進と後退が
    /// 同じ遷移（`0<->1`）になり区別できない。
    pub fn new(track: &Track) -> Self {
        let n_sectors = track.sector_boundaries().len() + 1;
        assert!(
            n_sectors >= 3,
            "LapTimer requires at least 3 sectors; with 2 sectors forward and backward \
             transitions between them are indistinguishable by sector index alone"
        );
        Self {
            n_sectors,
            sf_s: track.start_finish_s(),
            initialized: false,
            started: false,
            last_s: 0.0,
            last_sector: 0,
            sector_odometer: 0,
            sector_high_water: 0,
            sf_odometer: 0,
            sf_high_water: 0,
            timing_valid: true,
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

    /// Whether the existing timing epoch has started: initialization/resync
    /// on S/F, or completion of the initial outlap. This is read-only and
    /// does not imply a confirmed complete lap or a valid lap time.
    pub fn has_started(&self) -> bool {
        self.started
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
    ///   空にする）、次に S/F を跨ぐまでを新しいアウトラップとして扱う**
    ///   （テレポート跨ぎの区間はどのセクターの実測にもならない）。
    ///
    /// 新しいラップが確定した場合、その [`LapTime`] を返す。
    pub fn update(&mut self, track: &Track, s: f64, tick: u64, max_ds: f64) -> Option<LapTime> {
        let new_sector = track.sector_of(s);

        if !self.initialized {
            self.initialized = true;
            // スポーン地点が S/F ちょうど（`|rel| <= ON_LINE_EPS_M`）のときだけ、
            // 出走の時点で既にラインへ到達済みとみなし、アウトラップの破棄
            // なしに直ちに計時を始める。**`rel >= 0.0`（線から先の半周まるごと）
            // にしてはならない**——それだと S/F の直前後にわずか数 m ずれて
            // spawn した 2 台の一方だけがアウトラップを免除され、
            // `laps_completed` が物理的な前後関係と逆転したまま恒久的にずれる
            // （2 回目の Architect 監査で検出。手前（`rel < -eps`。実運用の
            // グリッドは常にこちら）なら `started = false` のままとし、
            // 最初に S/F を前進で跨いだ時点をアウトラップの終わりとして扱う。
            self.started = track.signed_delta_s(self.sf_s, s).abs() <= ON_LINE_EPS_M;
            self.last_s = s;
            self.last_sector = new_sector;
            self.last_event_tick = tick;
            return None;
        }

        let prev_s = self.last_s;
        let prev_sector = self.last_sector;
        let delta = track.signed_delta_s(prev_s, s);

        if delta.abs() > max_ds {
            self.resync(track, new_sector, s, tick);
            return None;
        }

        // 1. セクター隣接遷移（内部計時の記録のみ・ラップは確定しない）。
        match adjacent_step(prev_sector, new_sector, self.n_sectors) {
            Some(0) => {}
            Some(1) => {
                self.sector_odometer += 1;
                if self.sector_odometer > self.sector_high_water {
                    self.sector_high_water = self.sector_odometer;
                    if self.started {
                        let ticks = tick.saturating_sub(self.last_event_tick);
                        self.current.push(SectorTime {
                            sector: prev_sector,
                            ticks,
                        });
                        self.last_event_tick = tick;
                    }
                }
            }
            Some(-1) => {
                self.sector_odometer -= 1;
            }
            None => {
                // 1 呼び出しで 2 セクター以上ジャンプ（`max_ds` チェックを通過するほど
                // セクターが短い場合）。テレポート同様、静かに再同期する。
                self.resync(track, new_sector, s, tick);
                return None;
            }
            Some(_) => unreachable!("adjacent_step only ever returns -1, 0, or 1"),
        }
        self.last_sector = new_sector;
        self.last_s = s;

        // 2. S/F 線そのものの前進跨ぎ（唯一のラップ確定トリガー）。
        //    `sim_track::detect_lap_crossing` と同じ「`rel_prev + delta` を
        //    巻き戻しなしの相対位置として使う」手法——`delta` は `max_ds` で
        //    抑えた 1 tick ぶんの小さな移動量なので、対蹠点（線から半周先）を
        //    跨いでも `signed_delta_s` の折り返しに巻き込まれない。
        //    （`signed_delta_s(sf, s)` を毎回独立に計算すると、対蹠点で
        //    +L/2 から −L/2 へ不連続に折り返り、そこを普通に前進で通過した
        //    だけで「後退跨ぎ」を誤検出する——実際にこの実装で試して確認済み。）
        //
        //    「ちょうど線上」を一貫して「線上または先」側に帰属させる
        //    （`rel_prev < 0.0` → 前進側の始点、`rel_prev >= 0.0` → 後退側の
        //    始点、の 2 値で排他的に分岐する）。`sector_of` が境界を
        //    `s >= b` で「先」側に帰属させる規約とも揃う。これにより
        //    線をまたいで往復しても前進・後退が対称に検出される
        //    （非対称だと往復のたびに前進側だけ誤検出し、振動免疫が壊れる）。
        let rel_prev = track.signed_delta_s(self.sf_s, prev_s);
        let raw = rel_prev + delta;
        let crossed_forward = rel_prev < 0.0 && raw >= 0.0;
        let crossed_backward = rel_prev >= 0.0 && raw < 0.0;

        if crossed_forward {
            self.sf_odometer += 1;
        } else if crossed_backward {
            self.sf_odometer -= 1;
        }

        if self.sf_odometer <= self.sf_high_water {
            // 既に到達済みの高水準点まで戻ってきただけ（S/F 上の振動）。
            return None;
        }
        self.sf_high_water = self.sf_odometer;

        if !self.started {
            // アウトラップ完了。ここから計時を始める（時間は破棄・ラップ扱いしない）。
            self.started = true;
            self.current.clear();
            self.last_event_tick = tick;
            self.timing_valid = true;
            return None;
        }

        // ラップ確定。S/F がセクター境界と一致しない場合、直前のセクター
        // 遷移イベント（上記 1.）では拾えていない「S/F までの残り区間」が
        // あるので、ここで最後の断片を積んでから確定する
        // （境界が一致する場合はこの断片は 0 tick になり、実質何もしない）。
        let ticks = tick.saturating_sub(self.last_event_tick);
        if ticks > 0 {
            // `start_finish_s` がセクター境界と一致しない場合の「S/F までの
            // 残り断片」。境界と一致する場合はここで積む量は常に 0 tick
            // （上記 1. の遷移イベントが同じ tick で既に確定させているため）。
            self.current.push(SectorTime {
                sector: new_sector,
                ticks,
            });
        }
        self.last_event_tick = tick;

        self.laps_completed += 1;
        let total: u64 = self.current.iter().map(|s| s.ticks).sum();
        let is_timed = self.timing_valid;
        let lap = LapTime {
            lap: self.laps_completed,
            ticks: total,
            sectors: std::mem::take(&mut self.current),
            is_timed,
        };
        // 次のラップは（さらに `resync` が起きない限り）ここから改めて信頼できる。
        self.timing_valid = true;
        if is_timed
            && self
                .personal_best
                .as_ref()
                .is_none_or(|pb| lap.ticks < pb.ticks)
        {
            self.personal_best = Some(lap.clone());
        }
        self.last_lap = Some(lap.clone());
        Some(lap)
    }

    /// テレポート／リセットの疑いがある移動を受けて再同期する。
    /// **`laps_completed` の将来のカウントアップ自体には影響させない**——
    /// `started`（一度でも S/F を前進で跨いだか）は不変量として扱い、
    /// ここでは変更しない。以前は着地点次第で `started` を `false` へ
    /// 巻き戻すことがあり、次に本物の S/F 通過が来てもそれを「アウトラップの
    /// 終わり」として握り潰してラップ確定を丸ごと 1 回落としていた
    /// （Round 3 監査 N5・`(laps_completed, s)` の順位が車ごとにずれる
    /// CRITICAL 回帰）。**ただし進行中のセクター計時（`current`）は破棄し、
    /// `timing_valid` を `false` にする**——テレポート跨ぎで欠落した区間の
    /// 時間が次のラップに混入すると T-RACE-04 のセクター内訳が意味的に
    /// 破損するため、次に確定するラップは `is_timed = false`（部分区間のみの
    /// 記録）として計上はするが自己ベスト／ファステストラップの比較には使わない。
    fn resync(&mut self, track: &Track, new_sector: usize, s: f64, tick: u64) {
        self.last_sector = new_sector;
        self.last_s = s;
        self.last_event_tick = tick;
        self.current.clear();
        self.timing_valid = false;
        if !self.started {
            // 一度も S/F を跨いでいない状態でのテレポートのみ、初期化と同じ
            // 規約（着地点が S/F ちょうどのときだけアウトラップ不要）を適用する。
            // 既に `started == true` の車には適用しない（上記コメント参照）。
            self.started = track.signed_delta_s(self.sf_s, s).abs() <= ON_LINE_EPS_M;
        }
    }
}
