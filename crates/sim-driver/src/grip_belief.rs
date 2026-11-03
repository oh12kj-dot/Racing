//! ドライバーのグリップ・質量の信念 `g_plan` / `m_plan`（Phase 6A-4、
//! `docs/phase-6-tyres-fuel.md` §3.6）。
//!
//! 入力は次の 3 つだけ。**`VehicleState::consumables`・`WheelState::friction_limit`・
//! `grip_usage` は読まない**（U11 のソーステストが検査する）。
//! - 知覚遅延越しのダッシュ表示（[`DashReading`]: 量子化済みのタイヤ温度・燃料・ラップ数）。
//! - シリーズが公表するコンパウンド資料（[`CompoundBrief`]）。
//! - 自車の認知状態（車体スリップ角、横方向の経路誤差）— スライド検知の「感触」。
//!
//! 乱数を引かず、固定順序の四則演算のみ（決定的）。出力は `g_plan` / `m_plan` で、
//! Planner の `v_cap` と縮尺済みエンベロープにだけ効く（制御量は `ControlInput` のみ。原則 1）。

use crate::dash::DashReading;
use crate::SIM_DT;
use sim_vehicle::TyreCompoundParams;

/// `deg_per_lap_nominal` のプレースホルダ値（1 周あたりのグリップ低下の公称値）。
///
/// **PLACEHOLDER: set in 6A-5 calibration.** 契約 §3.6 の「エンジニアのブリーフ」として
/// 較正走行の平均グリップ損失/周に置き換える。それまでは契約 §3.2 の d_w と目標摩耗
/// （60 分 ≈ 39 周で w ≈ 0.6 -> 約 6 % 低下）から 0.06 / 39 ≈ 0.0015 を仮置きする。
pub const DEG_PER_LAP_NOMINAL_PLACEHOLDER: f64 = 0.0015;

/// 公称値に対する安全側のオフセット（`g_plan = c_feel * g_prior - 0.01`）。
const G_PLAN_MARGIN: f64 = 0.01;
/// `g_plan` の範囲（`ProfileFamily` の格子範囲と一致）。
const G_PLAN_MIN: f64 = 0.60;
const G_PLAN_MAX: f64 = 1.00;

/// スライド 1 回あたりの `c_feel` 低下。
const C_FEEL_STEP: f64 = 0.01;
/// `c_feel` の下限。
const C_FEEL_FLOOR: f64 = 0.92;
/// `c_feel` が 1.0 へ戻る時定数 [s]。
const C_FEEL_TAU_S: f64 = 60.0;

/// スライドとみなす車体スリップ角 [rad]（7.0 deg。gt_proto_a の通常のレース中は 4-5 deg）。
const SLIDE_SIDESLIP_RAD: f64 = 7.0 * std::f64::consts::PI / 180.0;
/// スライド条件が連続して成り立つ必要がある tick 数（0.15 s @ 60 Hz）。
const SLIDE_PERSIST_TICKS: u32 = 9;
/// スライドとみなす横方向経路誤差 [m]（拡大中のとき）。
const SLIDE_LAT_ERR_M: f64 = 0.6;
/// スライド事象の不応期 [tick]（1 s）。同じスライドを雑音で数え直さない。
const SLIDE_REFRACTORY_TICKS: u32 = (1.0 / SIM_DT + 0.5) as u32;

/// シリーズが公表するコンパウンド資料（タイヤの温度窓と公称劣化）。
///
/// 摩耗・グリップ係数の真値や熱モデルの内部定数（`eta_heat`・`k_wear` など）は含まない。
/// ドライバーが正当に知っている「カタログ値」だけ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompoundBrief {
    /// 摩擦係数への倍率。
    pub mu_scale: f64,
    /// 最適温度 [degC]。
    pub t_opt_c: f64,
    /// 最適より冷たい側の温度幅 [degC]。
    pub d_t_cold_c: f64,
    /// 最適より熱い側の温度幅 [degC]。
    pub d_t_hot_c: f64,
    /// 温度係数の二次の強さ。
    pub k_t: f64,
    /// 温度係数の下限。
    pub f_t_min: f64,
    /// 1 周あたりの公称グリップ低下（エンジニアのブリーフ）。
    pub deg_per_lap_nominal: f64,
}

impl CompoundBrief {
    /// シリーズ公表値（コンパウンド資産の温度窓の項目だけ）から作る。
    /// `deg_per_lap_nominal` は [`DEG_PER_LAP_NOMINAL_PLACEHOLDER`]（6A-5 で較正）。
    pub fn from_series(p: &TyreCompoundParams) -> CompoundBrief {
        CompoundBrief {
            mu_scale: p.mu_scale,
            t_opt_c: p.t_opt_c,
            d_t_cold_c: p.d_t_cold_c,
            d_t_hot_c: p.d_t_hot_c,
            k_t: p.k_t,
            f_t_min: p.f_t_min,
            deg_per_lap_nominal: DEG_PER_LAP_NOMINAL_PLACEHOLDER,
        }
    }

    /// 温度係数 `f_T(T)`（`TyreCompoundParams::temp_factor` と同じ式）。
    pub fn temp_factor(&self, temp_c: f64) -> f64 {
        let d = temp_c - self.t_opt_c;
        let span = if temp_c < self.t_opt_c {
            self.d_t_cold_c
        } else {
            self.d_t_hot_c
        };
        let x = d / span;
        (1.0 - self.k_t * x * x).max(self.f_t_min)
    }

    /// ダッシュ表示からの事前グリップ（Amendment 1 (a)）
    /// `g_prior = mu_scale * min(f_T(T_front), f_T(T_rear)) * (1 - deg_per_lap_nominal * stint_laps)`。
    /// `f_T` は両側（冷・熱）で下がるので、制約になる軸は「最も冷たい」ではなく f_T が最小の軸。
    pub fn g_prior(&self, dash: &DashReading) -> f64 {
        let f = self
            .temp_factor(dash.tyre_temp_c[0])
            .min(self.temp_factor(dash.tyre_temp_c[1]));
        self.mu_scale * f * (1.0 - self.deg_per_lap_nominal * dash.stint_laps as f64)
    }
}

/// 1 tick の信念。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GripPlan {
    /// 計画に使うグリップ係数（`0.60..=1.00`）。
    pub g_plan: f64,
    /// 計画に使う質量 [kg]（`m_dry + dash.fuel_kg`）。
    pub m_plan: f64,
}

/// `g_plan` の信念状態（`c_feel` とスライド検知）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct GripBelief {
    c_feel: f64,
    slide_events: u32,
    /// スライド条件が連続して成り立っている tick 数。
    slide_run: u32,
    /// 現在の連続区間でもう事象を数えたか（条件が解けるまで次を数えない）。
    fired: bool,
    prev_lat_err: Option<f64>,
    refractory: u32,
}

impl GripBelief {
    pub(crate) fn new() -> Self {
        Self {
            c_feel: 1.0,
            slide_events: 0,
            slide_run: 0,
            fired: false,
            prev_lat_err: None,
            refractory: 0,
        }
    }

    /// 感触の係数 `c_feel`（`0.92..=1.0`）。
    pub(crate) fn c_feel(&self) -> f64 {
        self.c_feel
    }

    /// これまでに数えたスライド事象の数。
    pub(crate) fn slide_events(&self) -> u32 {
        self.slide_events
    }

    /// 感触チャネルを 1 tick 進める: `c_feel` を 1.0 へ緩和し、スライド事象で下げる。
    ///
    /// スライド条件 = 認知した車体スリップ角 `|beta| > 7.0 deg`、または横方向の経路誤差
    /// `> 0.6 m` かつ拡大中（`lat_err` は `|認知 t - 前 tick の目標 t|`、初回は `None`）。
    /// 条件が 9 tick（0.15 s）連続したとき 1 事象。事象後 1 s は不応期で、
    /// 次の事象の前に条件が一度解けていなければならない（長いスライドは 1 回）。
    pub(crate) fn feel(&mut self, sideslip: f64, lat_err: Option<f64>) {
        self.c_feel += (1.0 - self.c_feel) * (SIM_DT / C_FEEL_TAU_S);
        let growing = match (lat_err, self.prev_lat_err) {
            (Some(e), Some(p)) => e > SLIDE_LAT_ERR_M && e > p,
            _ => false,
        };
        self.prev_lat_err = lat_err;
        let slide = sideslip.abs() > SLIDE_SIDESLIP_RAD || growing;
        self.refractory = self.refractory.saturating_sub(1);
        if slide {
            self.slide_run = self.slide_run.saturating_add(1);
            if self.slide_run >= SLIDE_PERSIST_TICKS && !self.fired && self.refractory == 0 {
                self.slide_events += 1;
                self.c_feel = (self.c_feel - C_FEEL_STEP).max(C_FEEL_FLOOR);
                self.refractory = SLIDE_REFRACTORY_TICKS;
                self.fired = true;
            }
        } else {
            self.slide_run = 0;
            self.fired = false;
        }
    }

    /// 信念 `g_plan` / `m_plan`。`g_plan = clamp(c_feel * g_prior - 0.01, 0.60, 1.00)`、
    /// `m_plan = m_dry + dash.fuel_kg`。
    pub(crate) fn plan(&self, brief: &CompoundBrief, dash: &DashReading, m_dry: f64) -> GripPlan {
        let g = self.c_feel * brief.g_prior(dash) - G_PLAN_MARGIN;
        GripPlan {
            g_plan: g.clamp(G_PLAN_MIN, G_PLAN_MAX),
            m_plan: m_dry + dash.fuel_kg,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief() -> CompoundBrief {
        CompoundBrief::from_series(&TyreCompoundParams::default())
    }

    fn dash(t_front: f64, t_rear: f64, fuel: f64, laps: u32) -> DashReading {
        DashReading {
            tyre_temp_c: [t_front, t_rear],
            fuel_kg: fuel,
            stint_laps: laps,
            compound_id: 1,
        }
    }

    #[test]
    fn temp_factor_matches_the_compound_formula() {
        let p = TyreCompoundParams::default();
        let b = brief();
        for t in [-20.0, 25.0, 60.0, 89.0, 90.0, 91.0, 110.0, 140.0, 300.0] {
            assert_eq!(b.temp_factor(t), p.temp_factor(t), "T = {t}");
        }
    }

    #[test]
    fn g_prior_uses_the_colder_axle_and_the_nominal_degradation() {
        let b = brief();
        // Warm window, new tyres: 1.0.
        assert_eq!(b.g_prior(&dash(90.0, 90.0, 0.0, 0)), 1.0);
        // Colder axle decides.
        let cold_rear = b.g_prior(&dash(90.0, 50.0, 0.0, 0));
        let cold_front = b.g_prior(&dash(50.0, 90.0, 0.0, 0));
        assert_eq!(cold_rear, cold_front);
        assert!(cold_rear < 1.0 && cold_rear >= b.f_t_min);
        // Stint laps lower it linearly.
        let g10 = b.g_prior(&dash(90.0, 90.0, 0.0, 10));
        assert!((g10 - (1.0 - 10.0 * b.deg_per_lap_nominal)).abs() < 1e-12);
    }

    #[test]
    fn g_plan_is_bounded_and_carries_the_margin() {
        let b = brief();
        let gb = GripBelief::new();
        let at_opt = gb.plan(&b, &dash(90.0, 90.0, 0.0, 0), 1245.0);
        assert!((at_opt.g_plan - 0.99).abs() < 1e-12, "{}", at_opt.g_plan);
        // Never above 1.0 (a hot-window compound with mu_scale > 1).
        let hot = CompoundBrief { mu_scale: 1.2, ..b };
        assert_eq!(
            gb.plan(&hot, &dash(90.0, 90.0, 0.0, 0), 1245.0).g_plan,
            G_PLAN_MAX
        );
        // Never below 0.60 (stone-cold tyres, huge stint).
        let g = gb.plan(&b, &dash(-40.0, -40.0, 0.0, 400), 1245.0).g_plan;
        assert_eq!(g, G_PLAN_MIN);
        // Monotone in temperature below the window.
        let cold = gb.plan(&b, &dash(30.0, 30.0, 0.0, 0), 1245.0).g_plan;
        let warm = gb.plan(&b, &dash(70.0, 70.0, 0.0, 0), 1245.0).g_plan;
        assert!(cold < warm && warm < at_opt.g_plan);
    }

    #[test]
    fn m_plan_adds_the_dash_fuel_to_the_dry_mass() {
        let b = brief();
        let gb = GripBelief::new();
        assert_eq!(
            gb.plan(&b, &dash(90.0, 90.0, 70.5, 3), 1245.0).m_plan,
            1315.5
        );
        assert_eq!(
            gb.plan(&b, &dash(90.0, 90.0, 0.0, 3), 1245.0).m_plan,
            1245.0
        );
    }

    #[test]
    fn quantised_inputs_move_the_plan_in_steps_only() {
        let b = brief();
        let gb = GripBelief::new();
        // A 1 degC quantised temperature gives a piecewise-constant plan: the same dash
        // reading always gives the same plan, and a 1 degC step moves it by a small amount.
        let a = gb.plan(&b, &dash(60.0, 60.0, 70.0, 2), 1245.0);
        assert_eq!(a, gb.plan(&b, &dash(60.0, 60.0, 70.0, 2), 1245.0));
        let c = gb.plan(&b, &dash(61.0, 61.0, 70.0, 2), 1245.0);
        assert!(c.g_plan > a.g_plan && c.g_plan - a.g_plan < 0.01);
        assert_eq!(a.m_plan, c.m_plan);
    }

    /// Feeds `n` ticks of constant sideslip.
    fn hold(gb: &mut GripBelief, beta_deg: f64, n: u32) {
        for _ in 0..n {
            gb.feel(beta_deg.to_radians(), None);
        }
    }

    /// One distinct slide event followed by a calm second (clears condition and refractory).
    fn one_event(gb: &mut GripBelief) {
        hold(gb, 8.0, SLIDE_PERSIST_TICKS);
        hold(gb, 0.0, SLIDE_REFRACTORY_TICKS + 1);
    }

    #[test]
    fn a_sustained_slide_counts_once_and_lowers_c_feel_by_one_percent() {
        let mut gb = GripBelief::new();
        hold(&mut gb, 7.5, SLIDE_PERSIST_TICKS);
        assert_eq!(gb.slide_events(), 1);
        assert!((gb.c_feel() - 0.99).abs() < 1e-3, "{}", gb.c_feel());
        // Staying in the slide (well past the 1 s refractory) is still one event.
        hold(&mut gb, 7.5, 3 * SLIDE_REFRACTORY_TICKS);
        assert_eq!(gb.slide_events(), 1);
        // Once the condition clears and the refractory has run out, a new slide counts.
        hold(&mut gb, 0.0, 1);
        hold(&mut gb, 7.5, SLIDE_PERSIST_TICKS);
        assert_eq!(gb.slide_events(), 2);
    }

    #[test]
    fn eight_ticks_do_not_count_and_five_degrees_never_do() {
        let mut gb = GripBelief::new();
        hold(&mut gb, 12.0, SLIDE_PERSIST_TICKS - 1);
        hold(&mut gb, 0.0, 1);
        assert_eq!(gb.slide_events(), 0);
        // Interrupted runs never accumulate.
        for _ in 0..50 {
            hold(&mut gb, 12.0, SLIDE_PERSIST_TICKS - 1);
            hold(&mut gb, 0.0, 1);
        }
        assert_eq!(gb.slide_events(), 0);
        // Normal racing sideslip (5 deg, and just under 7 deg) never counts.
        let mut quiet = GripBelief::new();
        hold(&mut quiet, 5.0, 1200);
        hold(&mut quiet, 6.9, 1200);
        assert_eq!(quiet.slide_events(), 0);
        assert_eq!(quiet.c_feel(), 1.0);
    }

    #[test]
    fn refractory_blocks_a_second_event_until_a_second_has_passed() {
        let mut gb = GripBelief::new();
        hold(&mut gb, 8.0, SLIDE_PERSIST_TICKS);
        assert_eq!(gb.slide_events(), 1);
        // Clear briefly, then slide again inside the refractory: not counted.
        hold(&mut gb, 0.0, 5);
        hold(&mut gb, 8.0, SLIDE_PERSIST_TICKS + 5);
        assert_eq!(gb.slide_events(), 1);
    }

    #[test]
    fn c_feel_never_falls_below_the_floor_and_relaxes_to_one() {
        let mut gb = GripBelief::new();
        // 50 distinct slides (each separated by a calm second).
        for _ in 0..50 {
            one_event(&mut gb);
            assert!(gb.c_feel() >= C_FEEL_FLOOR - 1e-12);
        }
        assert!(gb.slide_events() >= 10);
        // Relaxation: after a few time constants it is back near 1.0, monotonically.
        let mut prev = gb.c_feel();
        for _ in 0..(5.0 * C_FEEL_TAU_S / SIM_DT) as usize {
            gb.feel(0.0, None);
            assert!(gb.c_feel() >= prev - 1e-15 && gb.c_feel() <= 1.0);
            prev = gb.c_feel();
        }
        // 0.08 * e^-5 ~ 5e-4 at most.
        assert!(1.0 - gb.c_feel() < 1e-3, "{}", gb.c_feel());
    }

    #[test]
    fn floor_is_reached_exactly_by_back_to_back_events() {
        let mut gb = GripBelief::new();
        for _ in 0..20 {
            one_event(&mut gb);
        }
        assert!(gb.c_feel() >= C_FEEL_FLOOR);
        let mut hard = GripBelief::new();
        hard.c_feel = 0.925;
        hold(&mut hard, 8.0, SLIDE_PERSIST_TICKS);
        assert_eq!(hard.c_feel(), C_FEEL_FLOOR);
    }

    #[test]
    fn lateral_error_counts_only_when_large_growing_and_sustained() {
        let mut gb = GripBelief::new();
        gb.feel(0.0, Some(0.7)); // first sample: nothing to compare with
                                 // Large and growing for 9 ticks -> one event on the 9th.
        for k in 1..=SLIDE_PERSIST_TICKS {
            assert_eq!(gb.slide_events(), 0);
            gb.feel(0.0, Some(0.7 + 0.01 * k as f64));
        }
        assert_eq!(gb.slide_events(), 1);
        // Growing for only 8 ticks: nothing.
        let mut short = GripBelief::new();
        short.feel(0.0, Some(0.7));
        for k in 1..SLIDE_PERSIST_TICKS {
            short.feel(0.0, Some(0.7 + 0.01 * k as f64));
        }
        short.feel(0.0, Some(0.0));
        assert_eq!(short.slide_events(), 0);
        // Large but shrinking, and growing but small: never.
        let mut shrinking = GripBelief::new();
        let mut small = GripBelief::new();
        for k in 0..60 {
            shrinking.feel(0.0, Some(2.0 - 0.01 * k as f64));
            small.feel(0.0, Some(0.2 + 0.005 * k as f64));
        }
        assert_eq!(shrinking.slide_events(), 0);
        assert_eq!(small.slide_events(), 0);
    }

    #[test]
    fn g_prior_is_limited_by_the_axle_with_the_lowest_temp_factor() {
        let b = brief();
        // Overheated rear (130 C) lowers g_prior although the front is in the window.
        let hot_rear = b.g_prior(&dash(90.0, 130.0, 0.0, 0));
        assert!(hot_rear < 1.0, "{hot_rear}");
        assert_eq!(hot_rear, b.g_prior(&dash(130.0, 90.0, 0.0, 0)));
        assert_eq!(hot_rear, b.mu_scale * b.temp_factor(130.0));
        // A hot axle beyond a cold one decides when its f_T is lower, and vice versa.
        let (cold, hot) = (b.temp_factor(50.0), b.temp_factor(130.0));
        assert_eq!(
            b.g_prior(&dash(50.0, 130.0, 0.0, 0)),
            b.mu_scale * cold.min(hot)
        );
        // Strictly worse than the old "coldest axle" rule for a hot axle.
        assert!(hot_rear < b.mu_scale * b.temp_factor(90.0));
    }

    #[test]
    fn belief_is_deterministic() {
        let run = || {
            let mut gb = GripBelief::new();
            let mut out = Vec::new();
            for k in 0..2000 {
                let beta = ((k % 300) as f64 - 150.0) * 0.001;
                gb.feel(beta, Some((k % 97) as f64 * 0.01));
                out.push(
                    gb.plan(
                        &brief(),
                        &dash(60.0 + (k / 100) as f64, 60.0, 50.0, 1),
                        1245.0,
                    )
                    .g_plan
                    .to_bits(),
                );
            }
            out
        };
        assert_eq!(run(), run());
    }
}
