//! Decision 層 — Phase 2 は [`DriverMode::FreeAir`] のみを生成する。
//!
//! モード遷移のヒステリシスと最小滞在時間の**仕組み**は Phase 2 でも実装しておく
//! （遷移先が 1 つしかないだけ）。トラジェクトリ重みは必ず時間平滑化して返す
//! （ステップ変化は `ARCHITECTURE.md` §12-8 の禁止アンチパターン）。

use crate::model::{DriverModel, DriverState};
use crate::perception::{PerceivedGap, PerceivedSelf};
use crate::SIM_DT;
use sim_math::{approach_exponential, lerp, saturate, Rng};

/// `ARCHITECTURE.md` §6 のドライバーモード。**enum は全体を定義する**
/// （後から形式を変えないため）。Phase 2 が生成するのは [`DriverMode::FreeAir`] のみ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverMode {
    /// フリーエア（前走車の影響なし）。
    FreeAir,
    /// 追走。
    Following,
    /// 攻撃（追い抜きを狙う）。
    Attacking,
    /// 防御。
    Defending,
    /// 並走。
    SideBySide,
    /// 接触回避。
    Avoiding,
    /// コースオフからの復帰。
    Recovering,
    /// ピットイン。
    PitIn,
    /// ピットアウト。
    PitOut,
    /// イエロー区間。
    UnderYellow,
    /// セーフティカー。
    SafetyCar,
    /// ブルーフラッグ（周回遅れ）。
    BlueFlag,
}

/// Decision 層の出力。Planner はこの重みを必ず経由して `t_target` を作る。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriverIntent {
    /// 現在のモード。
    pub mode: DriverMode,
    /// 目標車間時間 [s]（`DriverModel` から創発。`Following` かどうかに関わらず常に
    /// 有効な値を持つ——`Planner` が `Following` のときだけ実際に使う）。
    pub target_gap: f64,
    /// 関与度 `0..1`。`Following` で `1.0` へ漸近、それ以外は `0.0` へ漸近。
    pub engagement: f64,
    /// リスク予算 `0..1`。`aggression` / `risk_tolerance` / `confidence` から、平滑化して。
    pub risk_budget: f64,
    /// 基準トラジェクトリの重み。Phase 2 は `1.0`（平滑化して漸近）。
    pub w_reference: f64,
    /// 防御ラインの重み。Phase 2 は `0.0`。
    pub w_defensive: f64,
    /// 追い抜きラインの重み。Phase 2 は `0.0`。
    pub w_overtake: f64,
}

/// トラジェクトリ重みとリスク予算の時間平滑化の時定数 [s]。
const TAU_WEIGHT: f64 = 0.4;
/// モードの最小滞在 tick 数（ヒステリシス。Phase 2 は遷移が起きないが仕組みは持つ）。
const MIN_DWELL_TICKS: u64 = 30;

/// 目標車間時間 [s]。`racecraft`/`risk_tolerance`/`aggression` が低いドライバー
/// （慎重）の値。TASK-3-8: 車間は `DriverModel` から創発させる（`CLAUDE.md` 原則 3・
/// 定数で一律の車間を与えてはならない）ため、これ自体は「能力 0 側の端点」にすぎない。
const TARGET_GAP_TIME_CAUTIOUS_S: f64 = 0.9;
/// 同（能力 1 側・自信のあるドライバーはより短い車間で追走する）。
const TARGET_GAP_TIME_CONFIDENT_S: f64 = 0.4;
/// 車間距離の下限 [m]（`v -> 0` でも車間時間だけに頼らないための床。速度 0 の
/// グリッド発進直後でも隣接車を検出できる——TASK-3-8 Acceptance (A) の要件）。
pub(crate) const MIN_GAP_M: f64 = 6.0;
/// `Following` へ入るしきい値（目標車間に対する倍率）。
const FOLLOW_ENTER_FACTOR: f64 = 1.0;
/// `Following` から抜けるしきい値（`ENTER` より大きいヒステリシス）。
const FOLLOW_EXIT_FACTOR: f64 = 1.5;

/// Decision 層の状態機械。
pub struct Decision {
    mode: DriverMode,
    ticks_in_mode: u64,
    risk_budget: f64,
    w_reference: f64,
    w_defensive: f64,
    w_overtake: f64,
    engagement: f64,
    rng: Rng,
}

impl Decision {
    /// `rng` は `Driver::new` が `derive("decision")` で用意した系列。
    pub fn new(rng: Rng) -> Decision {
        Decision {
            mode: DriverMode::FreeAir,
            ticks_in_mode: 0,
            risk_budget: 0.5,
            w_reference: 1.0,
            w_defensive: 0.0,
            w_overtake: 0.0,
            engagement: 0.0,
            rng,
        }
    }

    /// 現在のモード（読み出し）。
    pub fn mode(&self) -> DriverMode {
        self.mode
    }

    /// 1 tick 進めて [`DriverIntent`] を返す。
    ///
    /// `perceived` は自車の認知状態（速度の参照に使う）、`gap` は
    /// [`crate::Perception::update`] が返す前走車との認知された関係
    /// （TASK-3-8・生の他車真値をここへ直接渡してはならない）。
    pub fn update(
        &mut self,
        model: &DriverModel,
        state: &DriverState,
        perceived: &PerceivedSelf,
        gap: Option<PerceivedGap>,
    ) -> DriverIntent {
        // --- 目標車間（DriverModel から創発。定数で一律の車間を与えない）---
        let confident =
            saturate(0.5 * model.racecraft + 0.3 * model.risk_tolerance + 0.2 * model.aggression);
        let target_gap_time = lerp(
            TARGET_GAP_TIME_CAUTIOUS_S,
            TARGET_GAP_TIME_CONFIDENT_S,
            confident,
        );
        let desired_gap_m = MIN_GAP_M + target_gap_time * perceived.speed.max(0.0);

        // --- モード遷移: 前走車が desired_gap_m 圏内なら Following（デッドバンド + 最小滞在）---
        let desired = match gap {
            Some(g) if g.gap_s < desired_gap_m * FOLLOW_ENTER_FACTOR => DriverMode::Following,
            Some(g)
                if self.mode == DriverMode::Following
                    && g.gap_s < desired_gap_m * FOLLOW_EXIT_FACTOR =>
            {
                DriverMode::Following
            }
            _ => DriverMode::FreeAir,
        };
        if desired != self.mode && self.ticks_in_mode >= MIN_DWELL_TICKS {
            self.mode = desired;
            self.ticks_in_mode = 0;
        } else {
            self.ticks_in_mode = self.ticks_in_mode.saturating_add(1);
        }

        let engagement_target = if self.mode == DriverMode::Following {
            1.0
        } else {
            0.0
        };
        self.engagement =
            approach_exponential(self.engagement, engagement_target, TAU_WEIGHT, SIM_DT);

        // --- リスク予算: 能力値 + 自信 + 判断のゆらぎ ---
        let base =
            saturate(0.5 * model.aggression + 0.3 * model.risk_tolerance + 0.2 * state.confidence);
        let jitter = self
            .rng
            .normal(0.0, 0.03 * (1.0 - model.consistency).max(0.0));
        let risk_target = saturate(base + jitter);
        self.risk_budget =
            approach_exponential(self.risk_budget, risk_target, TAU_WEIGHT, SIM_DT).clamp(0.0, 1.0);

        // --- トラジェクトリ重み: Phase 2 は Reference=1 へ漸近（ステップ変化禁止）---
        self.w_reference = approach_exponential(self.w_reference, 1.0, TAU_WEIGHT, SIM_DT);
        self.w_defensive = approach_exponential(self.w_defensive, 0.0, TAU_WEIGHT, SIM_DT);
        self.w_overtake = approach_exponential(self.w_overtake, 0.0, TAU_WEIGHT, SIM_DT);

        DriverIntent {
            mode: self.mode,
            target_gap: target_gap_time,
            engagement: self.engagement,
            risk_budget: self.risk_budget,
            w_reference: self.w_reference,
            w_defensive: self.w_defensive,
            w_overtake: self.w_overtake,
        }
    }
}
