//! ドライバーのグリップ・質量の信念 `g_plan` / `m_plan`（Phase 6A-4、
//! `docs/phase-6-tyres-fuel.md` §3.6）。
//!
//! 入力は次の 3 つだけ。**`VehicleState::consumables`・`WheelState::friction_limit`・
//! `grip_usage` は読まない**（U11 のソーステストが検査する）。
//! - 知覚遅延越しのダッシュ表示（[`DashReading`]: 量子化済みのタイヤ温度・燃料・ラップ数）。
//! - シリーズが公表するコンパウンド資料（[`CompoundBrief`]）。
//! - 自車の認知状態（車体スリップ角）— スライド検知の「感触」。
//!
//! 乱数を引かず、固定順序の四則演算のみ（決定的）。出力は `g_plan` / `m_plan` で、
//! Planner の `v_cap` と縮尺済みエンベロープにだけ効く（制御量は `ControlInput` のみ。原則 1）。

use crate::dash::DashReading;
use crate::SIM_DT;
use sim_vehicle::TyreCompoundParams;

/// `deg_per_lap_nominal`（1 周あたりのグリップ低下の公称値、エンジニアのブリーフ）。
///
/// 6A-5 較正（Amendment 2c, eta_heat 0.47 / k_wear 1.81e-8, 60 分 39 周）の 4 輪平均グリップ損失/周
/// `(1 - mean f_w) / 39 = 0.00133`。`docs/phase-6a-calibration.md` "Amendment 2c" 参照。
pub const DEG_PER_LAP_NOMINAL: f64 = 0.00133;

/// 公称値に対する安全側のオフセット（`g_plan = c_feel * g_prior - 0.01 - u`、(W)）。
const G_PLAN_MARGIN: f64 = 0.01;
/// `g_plan` の範囲（`ProfileFamily` の格子範囲と一致）。
const G_PLAN_MIN: f64 = 0.60;
const G_PLAN_MAX: f64 = 1.00;

/// Overtaking v3 A1 (`docs/overtaking-v3-step4.md`): the driver's tyre skill, read by the
/// belief only when the switch is on (`None` is bitwise the previous belief).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TyreSkill {
    /// `DriverModel::tyre_management`, 0..1.
    pub management: f64,
    /// `(braking_skill + cornering_skill) / 2`, 0..1: how well the driver reads the wear.
    pub read: f64,
}

/// A1 tyre management: the hot-side margin over `t_opt` before a driver manages [degC] ...
pub(crate) const MGMT_DT0_C: f64 = 3.0;
/// ... and the most it lowers `g_plan` (at `tyre_management` 1, `d_t_hot` above the margin).
/// Calibration (step 4): a uniform margin cools the tyres but costs more pace than it saves, so
/// it is 0 until management acts on the high-energy phases only.
pub(crate) const MGMT_GAIN: f64 = 0.0;
/// A1 targeted management: the tyre-saving level is `tyre_management * hot * SAVE_SCALE`, where
/// `hot` is the excess over `t_opt + MGMT_DT0_C` in units of `d_t_hot` (0..1). The level scales
/// the throttle and braking savings (`controller::TRACTION_SAVE`, `planner::BRAKE_SAVE`).
pub(crate) const SAVE_SCALE: f64 = 4.0;
/// A1 reading the wear: a less skilled driver loses confidence on worn tyres and assumes more
/// wear than the nominal: the assumed wear is `nominal * (1 + CAUTION * (1 - skill))`.
pub(crate) const CAUTION: f64 = 3.5;

/// スライド 1 回あたりの `c_feel` 低下。
const C_FEEL_STEP: f64 = 0.01;
/// `c_feel` の下限。
const C_FEEL_FLOOR: f64 = 0.92;
/// `c_feel` が 1.0 へ戻る時定数 [s]。
const C_FEEL_TAU_S: f64 = 60.0;

/// スライドとみなす車体スリップ角 [rad]（10.0 deg、Amendment 2 (C)。グリップ 1 の通常走行では
/// 認知 |beta| の p99 が 7.44 deg、最大 8.64 deg）。横方向の経路誤差の分岐は無い（通常の追従誤差）。
const SLIDE_SIDESLIP_RAD: f64 = 10.0 * std::f64::consts::PI / 180.0;
/// スライド条件が連続して成り立つ必要がある tick 数（0.15 s @ 60 Hz）。
const SLIDE_PERSIST_TICKS: u32 = 9;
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
    /// `deg_per_lap_nominal` は [`DEG_PER_LAP_NOMINAL`]（6A-5 で較正）。
    pub fn from_series(p: &TyreCompoundParams) -> CompoundBrief {
        CompoundBrief {
            mu_scale: p.mu_scale,
            t_opt_c: p.t_opt_c,
            d_t_cold_c: p.d_t_cold_c,
            d_t_hot_c: p.d_t_hot_c,
            k_t: p.k_t,
            f_t_min: p.f_t_min,
            deg_per_lap_nominal: DEG_PER_LAP_NOMINAL,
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
    refractory: u32,
}

impl GripBelief {
    pub(crate) fn new() -> Self {
        Self {
            c_feel: 1.0,
            slide_events: 0,
            slide_run: 0,
            fired: false,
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
    /// スライド条件 = 認知した車体スリップ角 `|beta| > 10.0 deg`（Amendment 2 (C)）。
    /// 条件が 9 tick（0.15 s）連続したとき 1 事象。事象後 1 s は不応期で、
    /// 次の事象の前に条件が一度解けていなければならない（長いスライドは 1 回）。
    pub(crate) fn feel(&mut self, sideslip: f64) {
        self.c_feel += (1.0 - self.c_feel) * (SIM_DT / C_FEEL_TAU_S);
        let slide = sideslip.abs() > SLIDE_SIDESLIP_RAD;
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

    /// 信念 `g_plan` / `m_plan`（Amendment 3 (W)）。
    /// `u = 1 - min(f_T(T_front), f_T(T_rear))`（ダッシュの軸温度）、
    /// `g_plan = clamp(c_feel * g_prior - 0.01 - u, 0.60, 1.00)`、`m_plan = m_dry + dash.fuel_kg`。
    /// 温度窓の外のタイヤは窓内より大きな余裕を取る（窓内では u ~ 0.009）。
    pub(crate) fn plan(&self, brief: &CompoundBrief, dash: &DashReading, m_dry: f64) -> GripPlan {
        self.plan_with(brief, dash, m_dry, None)
    }

    /// [`GripBelief::plan`] with the A1 tyre skill (`None`: bitwise `plan`).
    pub(crate) fn plan_with(
        &self,
        brief: &CompoundBrief,
        dash: &DashReading,
        m_dry: f64,
        skill: Option<TyreSkill>,
    ) -> GripPlan {
        let f_min = brief
            .temp_factor(dash.tyre_temp_c[0])
            .min(brief.temp_factor(dash.tyre_temp_c[1]));
        let u = 1.0 - f_min;
        let prior = match skill {
            None => brief.g_prior(dash),
            Some(k) => {
                // A1 reading the wear: less skill, more caution on worn tyres.
                let read = 1.0 + CAUTION * (1.0 - k.read.clamp(0.0, 1.0));
                let f = brief
                    .temp_factor(dash.tyre_temp_c[0])
                    .min(brief.temp_factor(dash.tyre_temp_c[1]));
                brief.mu_scale
                    * f
                    * (1.0 - read * brief.deg_per_lap_nominal * dash.stint_laps as f64)
            }
        };
        // A1 tyre management: hot tyres, a better manager plans for less grip.
        let manage = skill.map_or(0.0, |k| {
            let hot = dash.tyre_temp_c[0].max(dash.tyre_temp_c[1])
                - brief.t_opt_c
                - MGMT_DT0_C;
            MGMT_GAIN
                * k.management.clamp(0.0, 1.0)
                * (hot / brief.d_t_hot_c.max(1e-9)).clamp(0.0, 1.0)
        });
        let g = self.c_feel * prior - G_PLAN_MARGIN - u - manage;
        GripPlan {
            g_plan: g.clamp(G_PLAN_MIN, G_PLAN_MAX),
            m_plan: m_dry + dash.fuel_kg,
        }
    }
}

/// コンパウンド資料が無い（タイヤモデル無し）ときの燃料計だけの信念（Amendment 3 (B)）:
/// 一定グリップのタイヤ `g_plan = 1.0`（余裕・感触なし）、`m_plan = m_dry + dash.fuel_kg`。
pub(crate) fn fuel_only_plan(dash: &DashReading, m_dry: f64) -> GripPlan {
    GripPlan {
        g_plan: 1.0,
        m_plan: m_dry + dash.fuel_kg,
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
            gb.feel(beta_deg.to_radians());
        }
    }

    /// One distinct slide event followed by a calm second (clears condition and refractory).
    fn one_event(gb: &mut GripBelief) {
        hold(gb, 11.0, SLIDE_PERSIST_TICKS);
        hold(gb, 0.0, SLIDE_REFRACTORY_TICKS + 1);
    }

    #[test]
    fn a_sustained_slide_counts_once_and_lowers_c_feel_by_one_percent() {
        let mut gb = GripBelief::new();
        hold(&mut gb, 10.5, SLIDE_PERSIST_TICKS);
        assert_eq!(gb.slide_events(), 1);
        assert!((gb.c_feel() - 0.99).abs() < 1e-3, "{}", gb.c_feel());
        // Staying in the slide (well past the 1 s refractory) is still one event.
        hold(&mut gb, 10.5, 3 * SLIDE_REFRACTORY_TICKS);
        assert_eq!(gb.slide_events(), 1);
        // Once the condition clears and the refractory has run out, a new slide counts.
        hold(&mut gb, 0.0, 1);
        hold(&mut gb, 10.5, SLIDE_PERSIST_TICKS);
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
        // Normal racing sideslip (5 deg, the clean-driving maximum 8.64 deg, and 9.9 deg) never
        // counts, however long it persists.
        let mut quiet = GripBelief::new();
        hold(&mut quiet, 5.0, 1200);
        hold(&mut quiet, 8.64, 1200);
        hold(&mut quiet, 9.9, 1200);
        assert_eq!(quiet.slide_events(), 0);
        assert_eq!(quiet.c_feel(), 1.0);
    }

    #[test]
    fn refractory_blocks_a_second_event_until_a_second_has_passed() {
        let mut gb = GripBelief::new();
        hold(&mut gb, 11.0, SLIDE_PERSIST_TICKS);
        assert_eq!(gb.slide_events(), 1);
        // Clear briefly, then slide again inside the refractory: not counted.
        hold(&mut gb, 0.0, 5);
        hold(&mut gb, 11.0, SLIDE_PERSIST_TICKS + 5);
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
            gb.feel(0.0);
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
        hold(&mut hard, 11.0, SLIDE_PERSIST_TICKS);
        assert_eq!(hard.c_feel(), C_FEEL_FLOOR);
    }

    /// Amendment 2 (C): the threshold is 10 deg: 9.9 never counts, 10.1 for 9 ticks counts once.
    #[test]
    fn the_slide_threshold_is_ten_degrees_and_there_is_no_lateral_error_branch() {
        let mut below = GripBelief::new();
        hold(&mut below, 9.9, 3000);
        assert_eq!(below.slide_events(), 0);
        assert_eq!(below.c_feel(), 1.0);
        // Negative sideslip counts the same way (|beta|).
        let mut above = GripBelief::new();
        hold(&mut above, -10.1, SLIDE_PERSIST_TICKS);
        assert_eq!(above.slide_events(), 1);
        // Just above for one tick fewer than the persistence: nothing.
        let mut short = GripBelief::new();
        hold(&mut short, 10.1, SLIDE_PERSIST_TICKS - 1);
        hold(&mut short, 0.0, 1);
        assert_eq!(short.slide_events(), 0);
        // 10.1 deg for 9 ticks, a calm second, then again: two events (refractory + clear).
        let mut two = GripBelief::new();
        one_event(&mut two);
        hold(&mut two, 10.1, SLIDE_PERSIST_TICKS);
        assert_eq!(two.slide_events(), 2);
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
    fn w_margin_equals_old_margin_inside_the_window_and_grows_outside() {
        let b = brief();
        let gb = GripBelief::new();
        // f_T = 1 on both axles (T_opt): u = 0, same as the old constant margin.
        assert_eq!(gb.plan(&b, &dash(90.0, 90.0, 0.0, 0), 1245.0).g_plan, 0.99);
        // Cold lap-1 tyres (66 C): u ~ 0.043 is taken on top of g_prior's own loss.
        let t = 66.0;
        let f = b.temp_factor(t);
        let g = gb.plan(&b, &dash(t, t, 0.0, 0), 1245.0).g_plan;
        assert!((g - (f - 0.01 - (1.0 - f))).abs() < 1e-12, "{g}");
        assert!((1.0 - f - 0.043).abs() < 0.002, "{}", 1.0 - f);
        // Hot rear (120 C), front in the window: u ~ 0.17 from the rear axle alone.
        let hot = gb.plan(&b, &dash(90.0, 120.0, 0.0, 0), 1245.0).g_plan;
        let f120 = b.temp_factor(120.0);
        assert!((hot - (f120 - 0.01 - (1.0 - f120))).abs() < 1e-12);
        assert!((1.0 - f120 - 0.17).abs() < 0.01, "{}", 1.0 - f120);
        // The axle with the lowest f_T decides, either way round.
        assert_eq!(hot, gb.plan(&b, &dash(120.0, 90.0, 0.0, 0), 1245.0).g_plan);
    }

    #[test]
    fn g_plan_is_non_increasing_in_distance_from_t_opt() {
        let b = brief();
        let gb = GripBelief::new();
        let mut prev = f64::INFINITY;
        let mut t = b.t_opt_c;
        while t <= 180.0 {
            let g = gb.plan(&b, &dash(t, t, 0.0, 0), 1245.0).g_plan;
            assert!(g <= prev + 1e-15, "hot side T = {t}");
            prev = g;
            t += 1.0;
        }
        let mut prev = f64::INFINITY;
        let mut t = b.t_opt_c;
        while t >= -20.0 {
            let g = gb.plan(&b, &dash(t, t, 0.0, 0), 1245.0).g_plan;
            assert!(g <= prev + 1e-15, "cold side T = {t}");
            prev = g;
            t -= 1.0;
        }
    }

    #[test]
    fn fuel_only_belief_is_constant_grip_with_the_gauge_mass() {
        let d = dash(f64::NAN, f64::NAN, 70.5, 7);
        let p = fuel_only_plan(&d, 1245.0);
        assert_eq!(p.g_plan, 1.0);
        assert_eq!(p.m_plan, 1245.0 + 70.5);
        let empty = fuel_only_plan(&dash(30.0, 30.0, 0.0, 0), 1245.0);
        assert_eq!((empty.g_plan, empty.m_plan), (1.0, 1245.0));
    }

    #[test]
    fn belief_is_deterministic() {
        let run = || {
            let mut gb = GripBelief::new();
            let mut out = Vec::new();
            for k in 0..2000 {
                let beta = ((k % 300) as f64 - 150.0) * 0.001;
                gb.feel(beta);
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
