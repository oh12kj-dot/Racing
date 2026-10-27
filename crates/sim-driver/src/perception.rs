//! Perception 層 — 遅延と認知誤差を入れて「認知された自車状態」を作る。
//!
//! `ARCHITECTURE.md` §6 は単一の `reaction_time` 遅延を書くが、本実装は遅延を
//! **2 系統**に分ける（`TODO.md` TASK-2-2 Deviations 2）:
//!
//! | 経路 | 遅延 | 根拠 |
//! |------|------|------|
//! | 予見（Decision / Planner） | `ceil(reaction_time / SIM_DT)` tick | §6「reaction_time 分のリングバッファ遅延」 |
//! | 安定化（Controller の逆操舵・ヨー減衰） | `ceil(0.08 / SIM_DT)` tick | 前庭反射は視覚より速い。ここまで `reaction_time` で遅らせると限界付近で発散する（TASK-1B-1 C-1 と衝突する） |
//!
//! [`Perception::latest`] は遅延 0 の最新真値を返す（安定化経路の生成元）。
//! 安定化遅延は消費側（[`crate::Driver`]）が [`Perception::stabilisation_delay_ticks`]
//! を使って適用する。

use crate::SIM_DT;
use sim_math::{approach_exponential, clamp, Rng};
use sim_track::Track;
use std::collections::VecDeque;

/// 認知された自車の状態。**真値ではない**（予見経路は遅延 + 認知誤差が入る）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerceivedSelf {
    /// トラジェクトリ基準の弧長 `s` [m]。
    pub s: f64,
    /// 横オフセット `t` [m]（+t が左）。
    pub t: f64,
    /// 前進速度 [m/s]。
    pub speed: f64,
    /// トラジェクトリ接線に対する車体ヨー誤差 [rad]（+ で車体が左を向く）。
    pub heading_error: f64,
    /// 車体スリップ角 `beta` [rad]（+ で速度ベクトルが車体前方の**右**側。
    /// すなわち左コーナーのオーバーステア = 右への逆操舵が要る向き）。
    pub sideslip: f64,
    /// ヨーレート [rad/s]（+ で左旋回）。
    pub yaw_rate: f64,
    /// 4 輪の `grip_usage` の最大値。
    pub grip_usage_max: f64,
    /// トラックリミット内か。
    pub within_limits: bool,
}

impl PerceivedSelf {
    /// 全成分ゼロ・`within_limits = true` の初期値。
    pub fn zeroed() -> PerceivedSelf {
        PerceivedSelf {
            s: 0.0,
            t: 0.0,
            speed: 0.0,
            heading_error: 0.0,
            sideslip: 0.0,
            yaw_rate: 0.0,
            grip_usage_max: 0.0,
            within_limits: true,
        }
    }
}

/// 他車 1 台ぶんの真値（読み出し専用）。呼び出し側（`sim-core`）が同一 tick の
/// 全車から組む。**自車を含めた全車をそのまま渡してよい** — [`Track::signed_delta_s`]
/// の符号フィルタ（`> 0.0`）が自車（差 0）と後方車（差が負）を自然に除外するため、
/// 呼び出し側で自車を除く前処理は不要（TASK-3-8・`docs/phase-3-contact.md` §8.2）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeighbourTruth {
    /// トラック弧長 `s` [m]（[`Track::wrap_s`] 済み）。
    pub s: f64,
    /// トラック局所横位置 `t` [m]（+t が左）。同一レーンかどうかの判定にのみ使う。
    pub t: f64,
    /// 前進速度 [m/s]。
    pub speed: f64,
    /// 車両識別子（`sim-core::World` の `VehicleId` と同じ添字。TASK-4-7b）。
    pub id: u32,
    /// トラック接線方向の物理速度成分 `v·tangent` [m/s]（TASK-4-7b）。
    pub s_dot: f64,
    /// トラック横方向の物理速度成分 `v·lateral` [m/s]（+t が左。TASK-4-7b）。
    pub t_dot: f64,
    /// トラック接線に対する車体ヨー相対角 [rad]（TASK-4-7b）。
    pub yaw_rel: f64,
    /// 車体半長 [m]（`dimensions.length` の半分。TASK-4-7b）。
    pub half_length: f64,
    /// 車体半幅 [m]（`dimensions.width` の半分。TASK-4-7b）。
    pub half_width: f64,
}

/// 認知された前走車との関係。前走車が存在しない（他に車がいない）場合は `None`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerceivedGap {
    /// 前走車までの相対弧長 [m]（常に正・[`Track::signed_delta_s`] の最短方向）。
    pub gap_s: f64,
    /// 前走車との相対速度 [m/s]（正 = 前走車の方が速く、引き離されている）。
    pub relative_speed: f64,
}

/// 安定化経路の遅延 [s]。前庭反射の実効遅れ。`reaction_time` とは別系統。
pub(crate) const STABILISATION_DELAY_S: f64 = 0.08;
/// 認知誤差ノイズの低域通過時定数 [s]。白色ノイズを直接足すと操舵が振動して
/// T-AI-02 に落ちるため、必ずこの時定数で低域に落としてから使う。
pub(crate) const PERCEPTION_NOISE_TAU: f64 = 0.5;
/// `spatial_awareness = 0` のときの `t` の認知誤差の標準偏差 [m]。
const SIGMA_T_MAX: f64 = 0.25;
/// `spatial_awareness = 0` のときの `speed` の認知誤差の標準偏差 [m/s]。
const SIGMA_V_MAX: f64 = 1.0;
/// `spatial_awareness = 0` のときの前走車ギャップ距離の認知誤差の標準偏差 [m]。
const SIGMA_GAP_S_MAX: f64 = 2.0;
/// `spatial_awareness = 0` のときの前走車との相対速度の認知誤差の標準偏差 [m/s]。
const SIGMA_GAP_V_MAX: f64 = 1.0;
/// 前走車探索の同一レーン判定の横方向しきい値 [m]。グリッド隣接レーン間隔
/// （`d_lat = 2.117 m`）より狭く取り、**発進直後は別レーンとして扱う**——
/// レースラインへ収束して初めて「前走車」として検出される（TASK-3-8。
/// `d_lat` 自体をここへ持ち込まない——`sim-driver` はグリッド幾何を知らない）。
pub(crate) const SAME_LANE_HALF_WIDTH_M: f64 = 2.5;
/// 前走車探索の距離上限 [m]。**これを超える候補は「前走車」として扱わない**。
///
/// **これは周回差の誤検出を防ぐものではない**（`Track::signed_delta_s` が
/// 返す符号付き最短距離は、周回差の有無に関わらず「物理的に本当に近い」
/// ことを正しく表す——1 周近く遅れた最後尾車が首位車のすぐ前方にいるなら、
/// それは実際に本当のことであり、減速してブルーフラッグ的に振る舞うのは
/// 誤りではない。TASK-3-8 完了報告に書いたこの正当化は Opus 5 監査で
/// 反例により撤回された）。上限の理由は単純に**距離のスケール**——
/// Following はこの距離感（数十 m）でしか意味を持たないため、明らかに
/// 無関係な遠方の車を候補から外すためのものにすぎない。
pub(crate) const FOLLOW_SEARCH_MAX_M: f64 = 120.0;

/// リングバッファ遅延 + 低域ノイズで [`PerceivedSelf`] を作る。
pub struct Perception {
    buffer: VecDeque<PerceivedSelf>,
    gap_buffer: VecDeque<Option<PerceivedGap>>,
    capacity: usize,
    preview_delay: usize,
    stabilisation_delay: usize,
    rng: Rng,
    sigma_t: f64,
    sigma_v: f64,
    sigma_gap_s: f64,
    sigma_gap_v: f64,
    noise_t: f64,
    noise_v: f64,
    noise_gap_s: f64,
    noise_gap_v: f64,
    latest: PerceivedSelf,
}

impl Perception {
    /// `reaction_time` から遅延段数とバッファ容量を決めて構築する。
    ///
    /// `rng` は `Driver::new` が `derive("perception")` で用意した系列。
    /// バッファ容量は `reaction_time` から計算する（マジックナンバーを埋めない）。
    /// `reaction_time = 0.0` は予見遅延 0 段として正当に動く（T-AI-07 の対照条件）。
    pub fn new(model: &crate::DriverModel, rng: Rng) -> Perception {
        let preview_delay = (model.reaction_time / SIM_DT).ceil().max(0.0) as usize;
        let stabilisation_delay = (STABILISATION_DELAY_S / SIM_DT).ceil() as usize;
        let capacity = preview_delay.max(stabilisation_delay) + 2;
        let aware = model.spatial_awareness.clamp(0.0, 1.0);
        Perception {
            buffer: VecDeque::with_capacity(capacity),
            gap_buffer: VecDeque::with_capacity(capacity),
            capacity,
            preview_delay,
            stabilisation_delay,
            rng,
            sigma_t: (1.0 - aware) * SIGMA_T_MAX,
            sigma_v: (1.0 - aware) * SIGMA_V_MAX,
            sigma_gap_s: (1.0 - aware) * SIGMA_GAP_S_MAX,
            sigma_gap_v: (1.0 - aware) * SIGMA_GAP_V_MAX,
            noise_t: 0.0,
            noise_v: 0.0,
            noise_gap_s: 0.0,
            noise_gap_v: 0.0,
            latest: PerceivedSelf::zeroed(),
        }
    }

    /// 真値を 1 tick 押し込み、**予見経路の**認知値（遅延 + 低域ノイズ）を返す。
    ///
    /// `neighbours` は同一 tick の全車の真値（自車含む・[`NeighbourTruth`] 参照）。
    /// `track` は前走車探索の `signed_delta_s` 計算にのみ使う。
    ///
    /// 返り値は `(自車の認知状態, 前走車との認知された関係)`。**前走車が存在しない
    /// tick は追加の RNG 消費を一切行わない**（TASK-3-8 Acceptance「`FreeAir` のみの
    /// 単独走行が従来とビット一致」を成立させるための構造的な保証。他車ゼロの
    /// 構成では `neighbours` が自車 1 台のみになり `signed_delta_s` が常に `0.0`
    /// を返すため、前走車は恒久的に見つからない）。
    pub fn update(
        &mut self,
        truth: &PerceivedSelf,
        neighbours: &[NeighbourTruth],
        track: &Track,
    ) -> (PerceivedSelf, Option<PerceivedGap>) {
        self.latest = *truth;
        self.buffer.push_front(*truth);
        while self.buffer.len() > self.capacity {
            self.buffer.pop_back();
        }

        // 前走車探索: signed_delta_s が正で最小・かつ同一レーン内の候補
        // （自車・後方車は d<=0 で自然に除外。別レーン＝横に並んでいるだけの車は
        // 「前走車」として扱わない——さもないとグリッド発進直後にまだ合流していない
        // 隣レーンの車まで Following の速度クランプが掛かってしまう）。
        let mut nearest: Option<(f64, f64)> = None;
        for n in neighbours {
            let d = track.signed_delta_s(truth.s, n.s);
            let same_lane = (truth.t - n.t).abs() < SAME_LANE_HALF_WIDTH_M;
            if d > 0.0 && d < FOLLOW_SEARCH_MAX_M && same_lane && nearest.is_none_or(|(g, _)| d < g)
            {
                nearest = Some((d, n.speed));
            }
        }
        let gap_truth = nearest.map(|(gap_s, other_speed)| PerceivedGap {
            gap_s,
            relative_speed: other_speed - truth.speed,
        });
        self.gap_buffer.push_front(gap_truth);
        while self.gap_buffer.len() > self.capacity {
            self.gap_buffer.pop_back();
        }

        // 低域ノイズ: 毎 tick 目標を引き直し、時定数 PERCEPTION_NOISE_TAU で追従させる。
        let target_t = self.rng.normal(0.0, self.sigma_t.max(f64::MIN_POSITIVE));
        let target_v = self.rng.normal(0.0, self.sigma_v.max(f64::MIN_POSITIVE));
        self.noise_t = approach_exponential(self.noise_t, target_t, PERCEPTION_NOISE_TAU, SIM_DT);
        self.noise_v = approach_exponential(self.noise_v, target_v, PERCEPTION_NOISE_TAU, SIM_DT);

        let idx = self.preview_delay.min(self.buffer.len().saturating_sub(1));
        let mut p = self.buffer[idx];
        p.t += self.noise_t;
        p.speed = (p.speed + self.noise_v).max(0.0);

        let gap_idx = self
            .preview_delay
            .min(self.gap_buffer.len().saturating_sub(1));
        let gap = match self.gap_buffer[gap_idx] {
            Some(g) => {
                let target_gap_s = self
                    .rng
                    .normal(0.0, self.sigma_gap_s.max(f64::MIN_POSITIVE));
                let target_gap_v = self
                    .rng
                    .normal(0.0, self.sigma_gap_v.max(f64::MIN_POSITIVE));
                self.noise_gap_s = approach_exponential(
                    self.noise_gap_s,
                    target_gap_s,
                    PERCEPTION_NOISE_TAU,
                    SIM_DT,
                );
                self.noise_gap_v = approach_exponential(
                    self.noise_gap_v,
                    target_gap_v,
                    PERCEPTION_NOISE_TAU,
                    SIM_DT,
                );
                Some(PerceivedGap {
                    gap_s: (g.gap_s + self.noise_gap_s).max(0.0),
                    relative_speed: g.relative_speed + self.noise_gap_v,
                })
            }
            None => None,
        };

        (p, gap)
    }

    /// 予見（Decision / Planner）経路の遅延段数。
    pub fn preview_delay_ticks(&self) -> usize {
        self.preview_delay
    }

    /// 安定化（Controller の逆操舵）経路の遅延段数。
    pub fn stabilisation_delay_ticks(&self) -> usize {
        self.stabilisation_delay
    }

    /// 遅延なしの最新の真値。安定化経路の生成元（短遅延は消費側が適用する）。
    pub fn latest(&self) -> PerceivedSelf {
        self.latest
    }
}

// ============================================================= TASK-4-7b A-2
// 多車 traffic 知覚。既存の `Perception` / `NeighbourTruth` の選択ロジック
// （前走車 1 台・:186-244）とは完全に独立した新しい経路。

/// 前方 traffic 候補の最大スロット数。
pub(crate) const TRAFFIC_K_FWD: usize = 4;
/// 後方 traffic 候補の最大スロット数。
const TRAFFIC_K_REAR: usize = 2;
/// traffic 候補の総スロット数（前方 + 後方）。
pub const TRAFFIC_K: usize = TRAFFIC_K_FWD + TRAFFIC_K_REAR;
/// 後方候補の探索窓 [m]。
const R_REAR_M: f64 = 20.0;
/// 前方探索窓 `h_haz(v)` の基準減速度 [m/s²]。
const A_HAZ_REF_MPS2: f64 = 4.0;
/// `h_haz(v)` のマージン項 [m]。
const HAZ_MARGIN_M: f64 = 20.0;
/// `h_haz(v)` の下限 [m]。
const H_HAZ_MIN_M: f64 = 50.0;
/// `h_haz(v)` の上限 [m]。
const H_HAZ_MAX_M: f64 = 750.0;
/// `spatial_awareness = 0` のときの `s_dot` 認知誤差の標準偏差 [m/s]。
const SIGMA_S_DOT_MAX: f64 = SIGMA_V_MAX;
/// `spatial_awareness = 0` のときの `t_dot` 認知誤差の標準偏差 [m/s]。
const SIGMA_T_DOT_MAX: f64 = 0.2 * SIGMA_V_MAX;
/// `spatial_awareness = 0` のときの `yaw_rel` 認知誤差の標準偏差 [rad]。
const SIGMA_YAW_REL_MAX: f64 = 0.05;

/// 他車 1 台ぶんの認知値（TASK-4-7b）。**真値ではない**（`TrafficPerception::update`
/// が遅延 + 認知誤差を入れる）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerceivedCar {
    /// 車両識別子（[`NeighbourTruth::id`] と同じ）。ノイズは乗せない。
    pub id: u32,
    /// 自車からの符号付き弧長差 [m]（[`Track::signed_delta_s`]。前方が正）。
    pub ds: f64,
    /// トラック局所横位置 `t` [m]（+t が左）。
    pub t: f64,
    /// トラック接線方向の物理速度 [m/s]。
    pub s_dot: f64,
    /// トラック横方向の物理速度 [m/s]。
    pub t_dot: f64,
    /// トラック接線に対する車体ヨー相対角 [rad]。
    pub yaw_rel: f64,
    /// 車体半長 [m]。ノイズは乗せない。
    pub half_length: f64,
    /// 車体半幅 [m]。ノイズは乗せない。
    pub half_width: f64,
}

/// 認知された traffic（TASK-4-7b）。スロット `0..TRAFFIC_K_FWD` は前方（`ds` 昇順）、
/// `TRAFFIC_K_FWD..TRAFFIC_K` は後方（`|ds|` 昇順）。存在しないスロットは `None`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerceivedTraffic {
    /// スロット配列。
    pub cars: [Option<PerceivedCar>; TRAFFIC_K],
}

/// `arr`（昇順ソート済み固定長）へ `cand` を `key` の昇順で挿入する。容量を超える分は
/// 捨てる。ヒープ確保なし（挿入ソート・スワップのみ）。
fn insert_sorted(
    arr: &mut [Option<PerceivedCar>],
    cand: PerceivedCar,
    key: impl Fn(&PerceivedCar) -> (f64, u32),
) {
    let cap = arr.len();
    if cap == 0 {
        return;
    }
    let k = key(&cand);
    let mut i = 0;
    while i < cap {
        match arr[i] {
            Some(existing) if key(&existing) <= k => i += 1,
            _ => break,
        }
    }
    if i >= cap {
        return;
    }
    let mut j = cap - 1;
    while j > i {
        arr[j] = arr[j - 1];
        j -= 1;
    }
    arr[i] = Some(cand);
}

/// 前方探索窓 `h_haz(v)`（TASK-4-7b A-2）。
fn h_haz(v: f64) -> f64 {
    clamp(
        v * v / (2.0 * A_HAZ_REF_MPS2) + HAZ_MARGIN_M,
        H_HAZ_MIN_M,
        H_HAZ_MAX_M,
    )
}

/// リングバッファ遅延 + 低域ノイズで [`PerceivedTraffic`] を作る（TASK-4-7b A-2）。
/// 既存の [`Perception`] / [`PerceivedGap`] とは独立の新しい経路——`Perception` には
/// フィールドを足さない。
pub struct TrafficPerception {
    buffer: VecDeque<[Option<PerceivedCar>; TRAFFIC_K]>,
    capacity: usize,
    preview_delay: usize,
    rng: Rng,
    sigma_ds: f64,
    sigma_t: f64,
    sigma_s_dot: f64,
    sigma_t_dot: f64,
    sigma_yaw_rel: f64,
    /// 前 tick のノイズ低域通過状態。`(id, [ds, t, s_dot, t_dot, yaw_rel])`。
    noise: [(u32, [f64; 5]); TRAFFIC_K],
    noise_len: usize,
}

impl TrafficPerception {
    /// `rng` は `Driver::new` が `derive("traffic")` で用意した系列。
    ///
    /// 遅延段数と容量は [`Perception::new`] と同じ式で決める。
    pub fn new(model: &crate::DriverModel, rng: Rng) -> TrafficPerception {
        let preview_delay = (model.reaction_time / SIM_DT).ceil().max(0.0) as usize;
        let stabilisation_delay = (STABILISATION_DELAY_S / SIM_DT).ceil() as usize;
        let capacity = preview_delay.max(stabilisation_delay) + 2;
        let aware = model.spatial_awareness.clamp(0.0, 1.0);
        TrafficPerception {
            buffer: VecDeque::with_capacity(capacity),
            capacity,
            preview_delay,
            rng,
            sigma_ds: (1.0 - aware) * SIGMA_GAP_S_MAX,
            sigma_t: (1.0 - aware) * SIGMA_T_MAX,
            sigma_s_dot: (1.0 - aware) * SIGMA_S_DOT_MAX,
            sigma_t_dot: (1.0 - aware) * SIGMA_T_DOT_MAX,
            sigma_yaw_rel: (1.0 - aware) * SIGMA_YAW_REL_MAX,
            noise: [(0, [0.0; 5]); TRAFFIC_K],
            noise_len: 0,
        }
    }

    /// 真値を 1 tick 押し込み、遅延 + 低域ノイズを入れた [`PerceivedTraffic`] を返す。
    ///
    /// `self_s` / `self_speed` は自車の認知（予見経路）状態から呼び出し側が渡す真値。
    /// `candidates` は呼び出し側（`sim-core`）の traffic 索引が組んだ、その tick の
    /// 自車の候補（traffic avoidance が無効・または単独時は空）。
    pub fn update(
        &mut self,
        self_s: f64,
        self_speed: f64,
        candidates: &[NeighbourTruth],
        track: &Track,
    ) -> PerceivedTraffic {
        // 1. 選択（真値）。
        let h = h_haz(self_speed);
        let mut fwd: [Option<PerceivedCar>; TRAFFIC_K_FWD] = [None; TRAFFIC_K_FWD];
        let mut rear: [Option<PerceivedCar>; TRAFFIC_K_REAR] = [None; TRAFFIC_K_REAR];
        for c in candidates {
            let ds = track.signed_delta_s(self_s, c.s);
            let car = PerceivedCar {
                id: c.id,
                ds,
                t: c.t,
                s_dot: c.s_dot,
                t_dot: c.t_dot,
                yaw_rel: c.yaw_rel,
                half_length: c.half_length,
                half_width: c.half_width,
            };
            if ds >= 0.0 && ds <= h {
                insert_sorted(&mut fwd, car, |p| (p.ds, p.id));
            } else if (-R_REAR_M..0.0).contains(&ds) {
                insert_sorted(&mut rear, car, |p| (-p.ds, p.id));
            }
        }
        let mut selected: [Option<PerceivedCar>; TRAFFIC_K] = [None; TRAFFIC_K];
        selected[..TRAFFIC_K_FWD].copy_from_slice(&fwd);
        selected[TRAFFIC_K_FWD..].copy_from_slice(&rear);

        // 2. リングバッファへ push_front し、preview_delay 段遅れのスナップショットを取る。
        self.buffer.push_front(selected);
        while self.buffer.len() > self.capacity {
            self.buffer.pop_back();
        }
        let idx = self.preview_delay.min(self.buffer.len().saturating_sub(1));
        let snapshot = self.buffer[idx];

        // 3. スロット順にノイズを適用。ノイズ状態は今回のスナップショットの並びで置き換える。
        let mut new_noise: [(u32, [f64; 5]); TRAFFIC_K] = [(0, [0.0; 5]); TRAFFIC_K];
        let mut new_noise_len = 0usize;
        let mut out: [Option<PerceivedCar>; TRAFFIC_K] = [None; TRAFFIC_K];
        for (slot, maybe_car) in snapshot.iter().enumerate() {
            let Some(car) = maybe_car else { continue };
            let mut state = self.noise[..self.noise_len]
                .iter()
                .find(|(id, _)| *id == car.id)
                .map(|(_, s)| *s)
                .unwrap_or([0.0; 5]);

            let targets = [
                self.rng.normal(0.0, self.sigma_ds.max(f64::MIN_POSITIVE)),
                self.rng.normal(0.0, self.sigma_t.max(f64::MIN_POSITIVE)),
                self.rng
                    .normal(0.0, self.sigma_s_dot.max(f64::MIN_POSITIVE)),
                self.rng
                    .normal(0.0, self.sigma_t_dot.max(f64::MIN_POSITIVE)),
                self.rng
                    .normal(0.0, self.sigma_yaw_rel.max(f64::MIN_POSITIVE)),
            ];
            for k in 0..5 {
                state[k] = approach_exponential(state[k], targets[k], PERCEPTION_NOISE_TAU, SIM_DT);
            }

            out[slot] = Some(PerceivedCar {
                id: car.id,
                ds: car.ds + state[0],
                t: car.t + state[1],
                s_dot: car.s_dot + state[2],
                t_dot: car.t_dot + state[3],
                yaw_rel: car.yaw_rel + state[4],
                half_length: car.half_length,
                half_width: car.half_width,
            });

            new_noise[new_noise_len] = (car.id, state);
            new_noise_len += 1;
        }
        self.noise = new_noise;
        self.noise_len = new_noise_len;

        PerceivedTraffic { cars: out }
    }
}
