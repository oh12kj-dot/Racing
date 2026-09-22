//! Planner 層 — Decision の意図から `t_target` / `v_target` / 先読み距離を作る。
//!
//! **二重補正の禁止**（Quality Gate 対象）:
//! - バンクによるコーナリング速度の有利/不利は [`SpeedProfile`] に織り込み済み
//!   （`bank_assist = -g·sin(bank)·sign(κ)`）。Planner / Controller で再補正しない。
//! - 標高勾配の along-track 重力成分（Aoyama 最大 ≈ 0.407 m/s²）は [`SpeedProfile`] が
//!   **未考慮**（TASK-2-1 申し送り R8）。下り braking zone がわずかに楽観的だが、
//!   本層で勾配項を足して埋めてはならない（`SpeedProfile` 側と併せて直すべき債務）。
//! - 曲率は必ず [`Trajectory::curvature_at`]。`Track::frame_at().curvature`
//!   （センターライン曲率）は継ぎ目にオーバーシュートが残る（TASK-1A-5 LOW-1）。

use crate::controller::deliverable_brake_decel;
use crate::decision::{DriverIntent, DriverMode};
use crate::model::DriverModel;
use crate::perception::{PerceivedGap, PerceivedSelf};
use crate::SIM_DT;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::{approach_exponential, clamp, lerp};
use sim_track::Track;

/// Planner 1 tick の出力。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// 目標横位置 [m]（トラック局所 `t`。+t が左）。`Corridor` のクランプが唯一の出口。
    pub t_target: f64,
    /// 目標速度 [m/s]。**必ず `0 <= v_target <= speed_profile.v_at(s)`**（T-AI-04）。
    pub v_target: f64,
    /// Pure Pursuit の先読み距離 [m]。
    pub lookahead_m: f64,
    /// 先読み地点の弧長（デバッグ / Engineering View 用）。
    pub aim_s: f64,
}

impl Plan {
    pub(crate) fn zeroed() -> Plan {
        Plan {
            t_target: 0.0,
            v_target: 0.0,
            lookahead_m: LOOKAHEAD_MIN_M,
            aim_s: 0.0,
        }
    }
}

/// `t_target` の時間平滑化の時定数 [s]（C1 性を保つ。T-AI-03）。
const TAU_T_TARGET: f64 = 0.25;
/// `pace = 0` のときの目標速度スケール（物理限界 `v_cap` に対する割合）。
const PACE_SCALE_MIN: f64 = 0.90;
/// `pace = 1` のときの目標速度スケール。
///
/// TASK-2-3 Part F（Architect 承認）: 元は `1.00`。`ARCHITECTURE.md` §6 の
/// 「`pace` は物理限界より下の v_target 係数」に沿って `1.0` 未満に置く。実物理では
/// SpeedProfile の限界ちょうどを狙うとブレーキング/ターンインの余裕がなく、`v_target`
/// が `v_cap` に張り付いてコーナーで曲がりきれなかった。`v_target <= v_cap` と
/// `pace` 単調性は保たれる。
const PACE_SCALE_MAX: f64 = 0.98;
/// 先読み区間長のマージン [m]。
const LOOKAHEAD_MARGIN_M: f64 = 20.0;
/// 先読み区間長の上限 [m]。
const H_MAX: f64 = 400.0;
/// 先読み区間の走査刻み [m]。
const HORIZON_STEP_M: f64 = 5.0;
/// 計画減速度の下限 [m/s²]（先読み区間長を有限に保つためのフロア）。
const A_BRAKE_FLOOR: f64 = 1.0;
/// コーナー速度天井に対するドライバーモデル由来のマージン（`cornering_skill = 0` 側）。
///
/// TASK-2-5（Architect 契約 2026-09-11・§6-3）。`v_cap` は
/// [`PerformanceEnvelope::max_lat_accel`] で**物理的に正しく**なったが、完璧でない
/// ドライバーは限界より下を走る。これは*補償ではなくドライバーモデル*であり、
/// `ARCHITECTURE.md` §6 の `pace` と同じ性格。曲率で重み付けはしない（κ 形状の補正は
/// 物理側の仕事になった）。**`CORNER_MARGIN_LOW` を 0.90 未満へ下げてはならない** —
/// 下げる必要が出たら物理モデル不足の証拠なので `PROPOSED DESIGN CHANGE` で報告する。
const CORNER_MARGIN_LOW: f64 = 0.93;
/// 同（`cornering_skill = 1` 側）。
const CORNER_MARGIN_HIGH: f64 = 0.99;
/// Pure Pursuit 先読み距離の定数項 [m]。
const LOOKAHEAD_BASE_M: f64 = 3.0;
/// Pure Pursuit 先読み距離の速度係数 [s]。
const LOOKAHEAD_TIME_S: f64 = 0.45;
/// Pure Pursuit 先読み距離の下限 [m]。
const LOOKAHEAD_MIN_M: f64 = 5.0;
/// Pure Pursuit 先読み距離の上限 [m]。
const LOOKAHEAD_MAX_M: f64 = 45.0;
/// `Following` の車間距離の下限 [m]（`decision.rs::MIN_GAP_M` と同じ値・同じ根拠。
/// crate 内の他の定数群と同様、層をまたいだ共有定数は作らずファイルごとに持つ）。
/// 安全車間速度モデルでは「車体 1 台ぶんの物理的な下限」として `clearance` の
/// 基準点に使う（`g.gap_s` からこれを差し引いた残りだけが制動に使える距離）。
const FOLLOW_MIN_GAP_M: f64 = 6.0;
// TASK-3-8 監査 Note N3（Stage 3・Architect 承認 2026-09-22）: 定数は統合しない
// （層をまたいだ共有定数を作らない方針は崩さない）が、値が食い違ったらビルドで
// 落ちる静的な突き合わせを 1 箇所だけ置く。
const _: () = assert!(crate::decision::MIN_GAP_M == FOLLOW_MIN_GAP_M);
/// 車間誤差 [m] を目標速度の補正 [m/s] へ変換する比例ゲイン [1/s]。
const FOLLOW_GAP_GAIN: f64 = 0.6;
/// コース外復帰で先読み延長を始める基準線からの横ズレ [m]。
const REJOIN_LAT_THRESHOLD_M: f64 = 3.0;
/// コース外復帰の進入勾配（縦 : 横）。`atan(1/3) ≈ 18.4°` の浅い角度で戻す。
const REJOIN_SLOPE: f64 = 3.0;
/// コース外復帰時の先読み上限 [m]。
const REJOIN_LOOKAHEAD_MAX_M: f64 = 150.0;

// その地点で縦（制動）に使える減速度は [`deliverable_brake_decel`]
// （`crate::controller`）が計算する。
//
// TASK-2-3 Part F（PDC-6・Architect 承認 2026-09-09）で導入した従来の
// `plan_brake_decel`（摩擦楕円の残りとブレーキトルク上限の小さい方・タイヤ縦限界の
// 満額）は、TASK-2-28〜31 の計測連鎖と TASK-2-31 監査のソース精読により
// **Controller が構造的に引き渡せる量より約 25% 楽観的**（`tyre_brake_pedal_cap` の
// `A_BRAKE_UTIL` キャップとトレイルブレーキ derate を知らなかった）と判明した
// 自己整合性欠陥だった（TASK-2-32・Architect 承認 2026-09-18）。
// [`deliverable_brake_decel`] はこの 2 つの天井を織り込んだうえで、
// `speed.rs::brake_decel` と同型に drag を独立に加える。

/// Planner の状態（平滑化のための前 tick 値）。
#[derive(Default)]
pub struct Planner {
    t_target: f64,
    initialised: bool,
}

impl Planner {
    /// 構築する（平滑化状態は最初の update で初期化される）。
    pub fn new() -> Planner {
        Planner::default()
    }

    /// 1 tick 分の [`Plan`] を作る。順序（横位置 → 目標速度 → 先読み距離）を変えないこと。
    ///
    /// `gap` は [`crate::Perception::update`] が返す前走車との認知された関係
    /// （TASK-3-8）。`Following` のときだけ `v_target` の下方クランプに使う——
    /// `t_target` はここでは一切調整しない（Scope 契約どおり）。
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        intent: &DriverIntent,
        perceived: &PerceivedSelf,
        trajectory: &Trajectory,
        corridor: &Corridor,
        speed_profile: &SpeedProfile,
        track: &Track,
        envelope: &PerformanceEnvelope,
        model: &DriverModel,
        confidence: f64,
        gap: Option<PerceivedGap>,
    ) -> Plan {
        let s = track.wrap_s(perceived.s);

        // --- 1. 横位置 ---
        // Phase 2 は w_reference が支配的（他は 0 に漸近）。合成点は先に作っておく。
        let t_ref = trajectory.t_at(s);
        let w_sum = (intent.w_reference + intent.w_defensive + intent.w_overtake).max(1e-9);
        let t_blend =
            (intent.w_reference * t_ref + intent.w_defensive * t_ref + intent.w_overtake * t_ref)
                / w_sum;
        // 最終クランプ（唯一の出口）。防御は white、それ以外は limits（縁石可）。
        let clamped = if intent.mode == DriverMode::Defending {
            corridor.clamp_white(s, t_blend)
        } else {
            corridor.clamp_limits(s, t_blend)
        };
        if !self.initialised {
            self.t_target = clamped;
            self.initialised = true;
        }
        // 平滑化して C1 性を保つ。平滑化の過渡がクランプ域を出ないよう、同じクランプで
        // もう一度囲う（クランプ関数は域内では冪等なので「唯一の出口」を壊さない）。
        let smoothed = approach_exponential(self.t_target, clamped, TAU_T_TARGET, SIM_DT);
        let t_target = if intent.mode == DriverMode::Defending {
            corridor.clamp_white(s, smoothed)
        } else {
            corridor.clamp_limits(s, smoothed)
        };
        self.t_target = t_target;

        // --- 2. 目標速度 ---
        let v = perceived.speed.max(0.0);
        let v_cap = speed_profile.v_at(s); // 物理限界。T-AI-04 の上限。
                                           // TASK-2-5: `v_cap` は車軸荷重移動込みで物理的に正しい。残すのはドライバー
                                           // モデル由来のマージンだけ（低スキルほど大きい・曲率で重み付けはしない）。
        let corner_margin = lerp(
            CORNER_MARGIN_LOW,
            CORNER_MARGIN_HIGH,
            model.cornering_skill.clamp(0.0, 1.0),
        );

        // 先読み区間で後退パスを局所再現。ブレーキングポイントは「探さず」に導く。
        // PDC-6: 計画減速度は地点ごとの摩擦楕円の残り（[`plan_brake_decel`]）。
        // 走査中は「走査済み区間の最小値」を使う — 区間平均減速度の保守的な下界であり、
        // `reachable` が進入速度の妥当な上界であり続ける。
        let skill = lerp(0.80, 1.00, model.braking_skill.clamp(0.0, 1.0));
        // 先読み区間長は直線制動（κ = 0）能力で決める（有限に保つため）。
        let a_ref = (deliverable_brake_decel(envelope, v, 0.0, model.braking_skill) * skill)
            .max(A_BRAKE_FLOOR);
        let horizon = clamp(
            v * v / (2.0 * a_ref) + LOOKAHEAD_MARGIN_M,
            HORIZON_STEP_M,
            H_MAX,
        );

        let mut v_horizon = v_cap;
        let mut a_min = a_ref;
        let mut d = HORIZON_STEP_M;
        while d <= horizon {
            let s_i = track.wrap_s(s + d);
            let ds_i = track.signed_delta_s(s, s_i).abs().max(d);
            let v_i = speed_profile.v_at(s_i);
            let a_i = (deliverable_brake_decel(
                envelope,
                v_i,
                trajectory.curvature_at(s_i),
                model.braking_skill,
            ) * skill)
                .max(A_BRAKE_FLOOR);
            if a_i < a_min {
                a_min = a_i;
            }
            let reachable = (v_i * v_i + 2.0 * a_min * ds_i).sqrt();
            if reachable < v_horizon {
                v_horizon = reachable;
            }
            d += HORIZON_STEP_M;
        }

        let pace_scale = lerp(PACE_SCALE_MIN, PACE_SCALE_MAX, model.pace.clamp(0.0, 1.0))
            * lerp(0.97, 1.00, confidence.clamp(0.0, 1.0));
        let v_pace = v_cap * pace_scale;

        let mut v_target = v_cap.min(v_cap * corner_margin).min(v_horizon).min(v_pace);

        // --- Following: 車間維持のための下方修正のみ（t_target には触れない）---
        //
        // 比例制御則: 目標車間 `desired_gap_m`（`DriverModel` から創発した車間時間 +
        // 車体 1 台ぶんの床）に対する誤差を前走車速度へ加算する。誤差が大きく負
        // （詰まりすぎ）なら前走車速度を大きく下回らせる——合流の瞬間に強く
        // 減速させることが合流時の接触回避に必要（TASK-3-8 実測: 前走車速度未満
        // へ絶対に落とさない安全車間速度モデルだけでは合流時の接触が先に起き
        // T-CORE-GRID-B1 のコリドー逸脱を止められなかった）。
        //
        // **ただし無条件にこの比例則へ従うと 24 台実走で「車間が車体 1 台ぶんより
        // 開いているのに前走車速度未満まで落ち、前走車自身も同じ理由で減速して
        // 二度と速度が回復しない」連鎖デッドロックを起こした**（TASK-3-8 実測）。
        // 実際に衝突が差し迫っている（`gap_s <= FOLLOW_MIN_GAP_M`）ときだけ前走車
        // 速度未満を許し、それ以外（まだ車体 1 台ぶんの余裕がある）は前走車速度を
        // 下回らせない——先頭車（前走車を持たない車）は本ブロックの対象外なので
        // 通常どおり加速し続け、その動きが「前走車速度」として後続へ伝播すること
        // で行列全体が自然に動き出す（実車の渋滞解消と同じ機構）。
        if intent.mode == DriverMode::Following {
            if let Some(g) = gap {
                let desired_gap_m = FOLLOW_MIN_GAP_M + intent.target_gap * v;
                let gap_error = g.gap_s - desired_gap_m;
                let v_lead = (v + g.relative_speed).max(0.0);
                let v_follow_raw = (v_lead + FOLLOW_GAP_GAIN * gap_error).max(0.0);
                let v_follow = if g.gap_s > FOLLOW_MIN_GAP_M {
                    v_follow_raw.max(v_lead)
                } else {
                    v_follow_raw
                };
                v_target = v_target.min(v_follow);
            }
        }

        v_target = clamp(v_target, 0.0, v_cap); // ★構造的保証・省略禁止（T-AI-04）。

        // --- 3. 先読み距離 ---
        // TASK-2-5 Round 2（Architect 裁定 2026-09-11）: Pure Pursuit 弦カット
        // （`LOOKAHEAD_CHORD_K` 案）は測定により **反証済み**。ヘアピン頂点で
        // lookahead を 17→7 m・サジッタを 1.8→0.3 m まで縮めても sweep のトリップ点は
        // < 1 mm しか動かず、トリップ後の顛末（スピン/コースアウト）も変わらなかった。
        // 詳細と数値は `TODO.md`「TASK-2-5 Round 2 — hypothesis (iii) 反証記録」。
        // **弦カットで解ける種類の欠陥ではない**（幾何の弦誤差は原因ではなく随伴）。
        let mut lookahead_m = clamp(
            LOOKAHEAD_BASE_M + LOOKAHEAD_TIME_S * v,
            LOOKAHEAD_MIN_M,
            LOOKAHEAD_MAX_M,
        );
        // コース外復帰（TASK-3-8b Stage 2b・Architect 裁定 2026-09-22）。
        // 基準線から数十 m 外れた車にとって「5 m 先の基準線」はほぼ真横を狙えという
        // 要求であり、Pure Pursuit がフルロックに飽和して前輪が巨大なスクラブ抗力を
        // 出す（実測: steer = ±1.000・前輪実舵角 ±0.500 rad が恒久化）。トラック
        // リミット外にいるときだけ、横ズレに比例して先読みを伸ばし、要求進入角を
        // atan(1/REJOIN_SLOPE) 程度まで浅くする。
        // **`within_limits == true` の間はこの分岐に入らないので、コリドー逸脱ゼロで
        // green な `t_core_grid_b1_...` の挙動はビット不変である。**
        let lat_err = (perceived.t - t_target).abs();
        if !perceived.within_limits && lat_err > REJOIN_LAT_THRESHOLD_M {
            lookahead_m = lookahead_m.max((REJOIN_SLOPE * lat_err).min(REJOIN_LOOKAHEAD_MAX_M));
        }
        let aim_s = track.wrap_s(s + lookahead_m);

        Plan {
            t_target,
            v_target,
            lookahead_m,
            aim_s,
        }
    }
}
