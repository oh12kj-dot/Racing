//! Perception 層 — 遅延と認知誤差を入れて「認知された自車状態」と「認知された他車」を作る。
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
//!
//! 他車の認知は **[`crate::TrafficView`] の 1 経路だけ**（ADR-0011 §1）。遅延済みの全車
//! スナップショットに、自車のノイズに続けて同じ乱数系列から車ごとの低域ノイズを足す。

use crate::snapshot::TrafficSnapshot;
use crate::traffic_view::{TrafficNoise, TrafficView};
use crate::SIM_DT;
use sim_math::{approach_exponential, Rng};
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
/// 全車から組む。**自車を含めた全車をそのまま渡してよい**——遅延スナップショットが
/// 自車を ID で除く（[`crate::TrafficSnapshot`]）。
#[derive(Clone, Copy, PartialEq)]
pub struct NeighbourTruth {
    /// Cleared from the pit surface by the marshals: dropped from perception, while the snapshot
    /// stays complete (`docs/phase-6b-pit-procedure.md` section 8).
    pub withdrawn: bool,
    /// トラック弧長 `s` [m]（[`Track::wrap_s`] 済み）。
    pub s: f64,
    /// トラック局所横位置 `t` [m]（+t が左）。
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

// Written out so that a car not withdrawn prints exactly as before: digests of the off path fold
// this output, and they stay bitwise (`docs/phase-6b-pit-procedure.md` section 1).
impl core::fmt::Debug for NeighbourTruth {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut d = f.debug_struct("NeighbourTruth");
        d.field("s", &self.s)
            .field("t", &self.t)
            .field("speed", &self.speed)
            .field("id", &self.id)
            .field("s_dot", &self.s_dot)
            .field("t_dot", &self.t_dot)
            .field("yaw_rel", &self.yaw_rel)
            .field("half_length", &self.half_length)
            .field("half_width", &self.half_width);
        if self.withdrawn {
            d.field("withdrawn", &self.withdrawn);
        }
        d.finish()
    }
}

/// 認知された先行車（in-path の先頭）との関係。読み出し専用の要約
/// （[`crate::Driver::gap`]）で、制御はこれを読まない。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerceivedGap {
    /// 先行車までの中心間の相対弧長 [m]（常に正）。
    pub gap_s: f64,
    /// 先行車との相対速度 [m/s]（正 = 先行車の方が速く、引き離されている）。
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
/// `spatial_awareness = 0` のときの他車の弧長差の認知誤差の標準偏差 [m]。
const SIGMA_DS_MAX: f64 = 2.0;
/// `spatial_awareness = 0` のときの他車の `t_dot` の認知誤差の標準偏差 [m/s]。
const SIGMA_T_DOT_MAX: f64 = 0.2 * SIGMA_V_MAX;
/// `spatial_awareness = 0` のときの他車の `yaw_rel` の認知誤差の標準偏差 [rad]。
const SIGMA_YAW_REL_MAX: f64 = 0.05;

/// 他車 1 台ぶんの認知値（自車からの相対形）。**真値ではない**
/// （[`crate::TrafficView`] が遅延 + 認知誤差を入れる）。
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

/// リングバッファ遅延 + 低域ノイズで [`PerceivedSelf`] と [`TrafficView`] を作る。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Perception {
    buffer: VecDeque<PerceivedSelf>,
    capacity: usize,
    preview_delay: usize,
    stabilisation_delay: usize,
    rng: Rng,
    sigma_t: f64,
    sigma_v: f64,
    noise_t: f64,
    noise_v: f64,
    latest: PerceivedSelf,
    traffic_noise: TrafficNoise,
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
        let unaware = 1.0 - model.spatial_awareness.clamp(0.0, 1.0);
        Perception {
            buffer: VecDeque::with_capacity(capacity),
            capacity,
            preview_delay,
            stabilisation_delay,
            rng,
            sigma_t: unaware * SIGMA_T_MAX,
            sigma_v: unaware * SIGMA_V_MAX,
            noise_t: 0.0,
            noise_v: 0.0,
            latest: PerceivedSelf::zeroed(),
            traffic_noise: TrafficNoise::new([
                unaware * SIGMA_DS_MAX,
                unaware * SIGMA_T_MAX,
                unaware * SIGMA_V_MAX,
                unaware * SIGMA_T_DOT_MAX,
                unaware * SIGMA_YAW_REL_MAX,
            ]),
        }
    }

    /// 真値を 1 tick 押し込み、**予見経路の**認知値（遅延 + 低域ノイズ）を返す。
    ///
    /// 乱数は自車の `t` と `speed` のノイズに各 1 回だけ使う。他車のノイズは
    /// 続けて [`Perception::observe_traffic`] が同じ系列から引く。
    pub fn update(&mut self, truth: &PerceivedSelf) -> PerceivedSelf {
        self.latest = *truth;
        self.buffer.push_front(*truth);
        while self.buffer.len() > self.capacity {
            self.buffer.pop_back();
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
        p
    }

    /// 遅延済みスナップショット `raw` から、自車（認知）の弧長 `ego_s` を基準にした
    /// 他車の認知 [`TrafficView`] を作る（ADR-0011 §1）。自車のノイズの直後に、車 ID
    /// 昇順で車ごとに同じ乱数系列から引く。他車がいない／スナップショットが不完全な
    /// tick は乱数を一切消費しない。
    pub fn observe_traffic(
        &mut self,
        raw: &TrafficSnapshot,
        ego_s: f64,
        track: &Track,
    ) -> TrafficView {
        self.traffic_noise
            .perceive(raw, ego_s, track, &mut self.rng)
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

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
