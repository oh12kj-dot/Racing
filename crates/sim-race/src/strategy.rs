//! Strategy (Phase 6C, `docs/phase-6c-strategy.md`).
//!
//! Pure logic, like `pit.rs`: no `World`, no `Vehicle`, no `ControlInput`. What a pit wall can see
//! is all it gets: [`PublicCar`] for every car and [`OwnReading`] for the car itself. Truth state
//! has no way in. Each car decides once per lap, at its own line crossing. Random draws act on
//! causes (a planned lap, an aggression), once, at the start.

use sim_math::Rng;

use crate::PitRules;

/// How hard the car runs on this lap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaceMode {
    /// Above the driver's own pace.
    Push,
    /// The driver's own pace.
    Normal,
    /// Below the driver's own pace.
    Save,
}

/// A strategist's decision for one lap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategyCall {
    /// Box at the end of this lap.
    pub box_this_lap: bool,
    /// How hard to run.
    pub pace_mode: PaceMode,
}

/// What the timing screens show about a car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicCar {
    /// Completed laps.
    pub laps: u32,
    /// Seen on the pit lane now.
    pub on_pit: bool,
    /// Has made its stop.
    pub stopped: bool,
    /// Has retired.
    pub retired: bool,
}

/// What a car's own dash adds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnReading {
    /// Laps completed on this set of tyres.
    pub stint_laps: u32,
    /// The colder axle's tyre temperature [degC].
    pub tyre_min_c: f64,
}

/// Why a box was called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxReason {
    /// The car's planned lap has come.
    Plan,
    /// To get ahead of this car, which has not stopped.
    Undercut(usize),
    /// This car behind has come in.
    Cover(usize),
}

/// A box decision, for the record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxDecision {
    /// Decision tick.
    pub tick: u64,
    /// The car.
    pub car: usize,
    /// Laps completed at the decision.
    pub lap: u32,
    /// Why.
    pub reason: BoxReason,
    /// Gap to the rival, or to the car ahead for a plan stop [s]; negative if none is known.
    pub gap_s: f64,
    /// Laps the traffic rule had already delayed it.
    pub delays: u32,
}

/// The strategists' constants (team knowledge, the same for all).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrategyConfig {
    /// Race length [s].
    pub race_s: f64,
    /// A typical lap [s].
    pub lap_prior_s: f64,
    /// Time lost by a stop [s].
    pub pit_loss_s: f64,
    /// Gain on each lap after the out-lap, per second of fade of the old tyres.
    pub warm: [f64; 4],
    /// Laps a rival is assumed to stay out after an undercut.
    pub undercut_laps: usize,
    /// An undercut has to clear the rival's pit exit: the time it must gain beyond the gap [s].
    /// The rival rejoins before its out-lap's loss is taken, and nothing passes it on track.
    pub exit_margin_s: f64,
    /// Fade assumed at least [s].
    pub min_fade_s: f64,
    /// Aggression range: multiplies the gap an undercut or a cover is tried at.
    pub aggression: (f64, f64),
    /// An undercut or a cover moves a car's stop forward at most this many laps (a draw from 1).
    /// Without it the whole train boxes on the window's first lap (exploration).
    pub forward_laps: u32,
    /// Pushing on a car ahead lasts this many laps ...
    pub attack_laps: u32,
    /// ... and needs this many laps of rest before the next attack.
    pub attack_rest_laps: u32,
    /// Rejoining this close behind a car counts as traffic [s].
    pub traffic_gap_s: f64,
    /// A plan stop is delayed by traffic at most this many laps.
    pub max_delays: u32,
    /// Weights of the planned lap, from the window's first lap on.
    pub plan_weights: [f64; 7],
    /// Pushes when closing on a car under this gap [s].
    pub push_close_s: f64,
    /// Pushes in the closing laps with a car within this gap [s].
    pub push_end_s: f64,
    /// Saves with both neighbours further than this [s].
    pub save_gap_s: f64,
    /// Saves from this many laps into a stint.
    pub save_min_stint: u32,
    /// The closing laps.
    pub end_laps: f64,
    /// Below this tyre temperature a car doesn't push: it is warming its tyres [degC].
    pub push_min_tyre_c: f64,
}

impl StrategyConfig {
    /// The values of the contract's section 4 and section 10.
    pub fn race_default() -> StrategyConfig {
        StrategyConfig {
            race_s: 3600.0,
            lap_prior_s: 91.0,
            pit_loss_s: 62.0,
            warm: [0.7, 1.4, 1.5, 1.7],
            undercut_laps: 4,
            exit_margin_s: 3.0,
            min_fade_s: 0.3,
            aggression: (0.6, 1.2),
            forward_laps: 2,
            attack_laps: 3,
            attack_rest_laps: 5,
            traffic_gap_s: 1.5,
            max_delays: 2,
            plan_weights: [0.22, 0.20, 0.18, 0.15, 0.12, 0.08, 0.05],
            push_close_s: 1.0,
            push_end_s: 2.0,
            save_gap_s: 3.0,
            save_min_stint: 5,
            end_laps: 3.0,
            push_min_tyre_c: 75.0,
        }
    }
}

#[derive(Clone, Debug)]
struct Car {
    active: bool,
    planned_lap: u32,
    aggression: f64,
    forward: u32,
    attack_run: u32,
    attack_rest: u32,
    crossings: Vec<u64>,
    pit_seen_tick: Option<u64>,
    pit_seen_lap: Option<u32>,
    boxed: bool,
    delays: u32,
}

/// The strategists of a field.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct StrategyAi {
    cfg: StrategyConfig,
    rules: PitRules,
    call_fraction: f64,
    cars: Vec<Car>,
    decisions: Vec<BoxDecision>,
}

impl StrategyAi {
    /// Draws each active car's planned lap and aggression from its own series of `race`.
    /// `call_fraction` is `rules.call_s` over the lap length.
    pub fn new(
        cfg: StrategyConfig,
        rules: PitRules,
        call_fraction: f64,
        race: &Rng,
        active: &[bool],
    ) -> StrategyAi {
        let first = first_window_lap(&cfg, &rules, call_fraction);
        let total: f64 = cfg.plan_weights.iter().sum();
        let cars = active
            .iter()
            .enumerate()
            .map(|(i, &active)| {
                let mut r = race.derive(&format!("strategy:{i:02}"));
                let mut x = r.range_f64(0.0, total);
                let mut offset = 0u32;
                for (k, w) in cfg.plan_weights.iter().enumerate() {
                    offset = k as u32;
                    if x < *w {
                        break;
                    }
                    x -= w;
                }
                Car {
                    active,
                    planned_lap: first + offset,
                    aggression: r.range_f64(cfg.aggression.0, cfg.aggression.1),
                    // `range_i64` excludes its upper end: 1..=forward_laps.
                    forward: r.range_i64(1, i64::from(cfg.forward_laps.max(1)) + 1) as u32,
                    attack_run: 0,
                    attack_rest: 0,
                    crossings: Vec::new(),
                    pit_seen_tick: None,
                    pit_seen_lap: None,
                    boxed: false,
                    delays: 0,
                }
            })
            .collect();
        StrategyAi {
            cfg,
            rules,
            call_fraction,
            cars,
            decisions: Vec::new(),
        }
    }

    /// One tick. Returns the decisions of the cars that crossed the line on it.
    pub fn update(
        &mut self,
        tick: u64,
        green: Option<u64>,
        field: &[PublicCar],
        own: &[Option<OwnReading>],
    ) -> Vec<(usize, StrategyCall)> {
        assert_eq!(
            field.len(),
            self.cars.len(),
            "StrategyAi::update: car count mismatch with StrategyAi::new"
        );
        assert_eq!(
            own.len(),
            field.len(),
            "StrategyAi::update: one reading per car"
        );
        let mut crossed = Vec::new();
        for (i, c) in field.iter().enumerate() {
            let car = &mut self.cars[i];
            while (car.crossings.len() as u32) < c.laps {
                car.crossings.push(tick);
                if car.crossings.len() as u32 == c.laps {
                    crossed.push(i);
                }
            }
            if c.on_pit && car.pit_seen_tick.is_none() {
                car.pit_seen_tick = Some(tick);
                car.pit_seen_lap = Some(c.laps);
            }
        }
        let Some(green) = green else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for i in crossed {
            if self.cars[i].active && !field[i].retired {
                let call = self.decide(i, tick, green, field, own[i]);
                out.push((i, call));
            }
        }
        out
    }

    /// Box decisions so far.
    pub fn decisions(&self) -> &[BoxDecision] {
        &self.decisions
    }

    /// Whether each undercut worked: `(car, rival, ahead once both have stopped)`. One entry per
    /// attempt whose rival also stopped; two laps after the later stop, both have rejoined.
    pub fn undercut_outcomes(&self) -> Vec<(usize, usize, bool)> {
        let mut out = Vec::new();
        for d in &self.decisions {
            let BoxReason::Undercut(r) = d.reason else {
                continue;
            };
            let (a, b) = (&self.cars[d.car], &self.cars[r]);
            let (Some(la), Some(lb)) = (a.pit_seen_lap, b.pit_seen_lap) else {
                continue;
            };
            let m = la.max(lb) as usize + 2;
            if m == 0 || a.crossings.len() < m || b.crossings.len() < m {
                continue;
            }
            out.push((d.car, r, a.crossings[m - 1] < b.crossings[m - 1]));
        }
        out
    }

    fn decide(
        &mut self,
        i: usize,
        tick: u64,
        green: u64,
        field: &[PublicCar],
        own: Option<OwnReading>,
    ) -> StrategyCall {
        let per_s = self.rules.ticks_per_s;
        let t_s = tick.saturating_sub(green) as f64 / per_s;
        let lap = field[i].laps;
        let ahead = self.car_ahead(i, lap, field);
        let behind = self.car_behind(i, lap, field);
        let fade = self.own_fade(i, own);
        let gain = self.undercut_gain(fade) * self.cars[i].aggression;
        let lap_s = self.own_lap_s(i);
        let gate_t = t_s + self.call_fraction * lap_s;
        let in_window = gate_t >= self.rules.window_open_s && gate_t <= self.rules.window_close_s;
        let waiting = !self.cars[i].boxed && !field[i].stopped && !field[i].on_pit;
        let mut reason = None;
        let may_move = lap + self.cars[i].forward >= self.cars[i].planned_lap;
        if waiting && in_window {
            if let Some((r, gap)) = ahead.filter(|_| may_move) {
                if gap + self.cfg.exit_margin_s < gain && !field[r].stopped && !field[r].on_pit {
                    reason = Some((BoxReason::Undercut(r), gap));
                }
            }
            if reason.is_none() {
                if let Some((r, gap)) = behind.filter(|_| may_move) {
                    let came_in = self.cars[r]
                        .pit_seen_tick
                        .is_some_and(|k| tick.saturating_sub(k) as f64 <= lap_s * per_s);
                    if gap < gain && came_in {
                        reason = Some((BoxReason::Cover(r), gap));
                    }
                }
            }
            let room = t_s + lap_s + self.call_fraction * lap_s
                <= self.rules.window_close_s - LAST_CALL_MARGIN_S;
            // No later lap fits before the last call: a car decides, not the backstop.
            if reason.is_none() && (lap >= self.cars[i].planned_lap || !room) {
                if room
                    && self.cars[i].delays < self.cfg.max_delays
                    && self.rejoins_in_traffic(i, lap, lap_s, field)
                {
                    self.cars[i].delays += 1;
                } else {
                    reason = Some((BoxReason::Plan, ahead.map_or(-1.0, |a| a.1)));
                }
            }
        }
        if let Some((reason, gap_s)) = reason {
            self.cars[i].boxed = true;
            self.decisions.push(BoxDecision {
                tick,
                car: i,
                lap,
                reason,
                gap_s,
                delays: self.cars[i].delays,
            });
        }
        let box_this_lap = reason.is_some();
        // Pace.
        let closing = t_s + self.cfg.end_laps * lap_s >= self.cfg.race_s;
        let gap_a = ahead.map(|a| a.1);
        let gap_b = behind.map(|b| b.1);
        let after_stop = field[i].stopped && own.is_some_and(|o| o.stint_laps <= 2);
        let close = gap_a.is_some_and(|g| g < self.cfg.push_close_s);
        let closing_on = {
            let car = &mut self.cars[i];
            if car.attack_rest > 0 {
                car.attack_rest -= 1;
                false
            } else if close {
                car.attack_run += 1;
                if car.attack_run >= self.cfg.attack_laps {
                    car.attack_run = 0;
                    car.attack_rest = self.cfg.attack_rest_laps;
                }
                true
            } else {
                car.attack_run = 0;
                false
            }
        };
        let end_fight = closing
            && (gap_a.is_some_and(|g| g < self.cfg.push_end_s)
                || gap_b.is_some_and(|g| g < self.cfg.push_end_s));
        let cold = own.is_some_and(|o| o.tyre_min_c < self.cfg.push_min_tyre_c);
        let pace_mode = if cold {
            PaceMode::Normal
        } else if box_this_lap || after_stop || closing_on || end_fight {
            PaceMode::Push
        } else if !closing
            && own.is_some_and(|o| o.stint_laps >= self.cfg.save_min_stint)
            && gap_a.is_none_or(|g| g > self.cfg.save_gap_s)
            && gap_b.is_none_or(|g| g > self.cfg.save_gap_s)
        {
            PaceMode::Save
        } else {
            PaceMode::Normal
        };
        StrategyCall {
            box_this_lap,
            pace_mode,
        }
    }

    /// The car that crossed lap `lap` last before car `i`, with the gap.
    fn car_ahead(&self, i: usize, lap: u32, field: &[PublicCar]) -> Option<(usize, f64)> {
        let k = (lap as usize).checked_sub(1)?;
        let mine = *self.cars[i].crossings.get(k)?;
        let mut best: Option<(usize, u64)> = None;
        for (j, c) in self.cars.iter().enumerate() {
            if j == i || field[j].retired {
                continue;
            }
            if let Some(&x) = c.crossings.get(k) {
                if x <= mine && best.is_none_or(|b| x > b.1) {
                    best = Some((j, x));
                }
            }
        }
        best.map(|(j, x)| (j, (mine - x) as f64 / self.rules.ticks_per_s))
    }

    /// The car that crossed the previous lap first after car `i`, with the gap: the car behind has
    /// not crossed this lap yet.
    fn car_behind(&self, i: usize, lap: u32, field: &[PublicCar]) -> Option<(usize, f64)> {
        let k = (lap as usize).checked_sub(2)?;
        let mine = *self.cars[i].crossings.get(k)?;
        let mut best: Option<(usize, u64)> = None;
        for (j, c) in self.cars.iter().enumerate() {
            if j == i || field[j].retired {
                continue;
            }
            if let Some(&x) = c.crossings.get(k) {
                if x >= mine && best.is_none_or(|b| x < b.1) {
                    best = Some((j, x));
                }
            }
        }
        best.map(|(j, x)| (j, (x - mine) as f64 / self.rules.ticks_per_s))
    }

    /// The car's own laps [s], last first.
    fn own_laps(&self, i: usize) -> Vec<f64> {
        let c = &self.cars[i].crossings;
        c.windows(2)
            .rev()
            .map(|w| (w[1] - w[0]) as f64 / self.rules.ticks_per_s)
            .collect()
    }

    fn own_lap_s(&self, i: usize) -> f64 {
        self.own_laps(i)
            .iter()
            .copied()
            .find(|&x| x < self.cfg.lap_prior_s * 1.1)
            .unwrap_or(self.cfg.lap_prior_s)
    }

    /// Recent laps against the best of this stint [s], at least the assumed minimum.
    fn own_fade(&self, i: usize, own: Option<OwnReading>) -> f64 {
        let Some(stint) = own.map(|o| o.stint_laps as usize) else {
            return self.cfg.min_fade_s;
        };
        // Lap 1 is the standing start and lap 2 the warm-up: neither says anything of the tyres.
        let laps = self.own_laps(i);
        let n = stint.min(laps.len()).saturating_sub(2);
        if n < 3 {
            return self.cfg.min_fade_s;
        }
        let v = &laps[..n];
        let best = v.iter().copied().fold(f64::INFINITY, f64::min);
        let mut recent: Vec<f64> = v.iter().take(3).copied().collect();
        recent.sort_by(f64::total_cmp);
        (recent[1] - best).max(self.cfg.min_fade_s)
    }

    /// What stopping now is worth against a rival staying out [s].
    fn undercut_gain(&self, fade: f64) -> f64 {
        self.cfg
            .warm
            .iter()
            .take(self.cfg.undercut_laps)
            .map(|a| a * fade)
            .sum()
    }

    /// Whether a stop this lap would rejoin just behind a car, by the timing and the pit-loss
    /// prior: two laps on, against each car's own time.
    fn rejoins_in_traffic(&self, i: usize, lap: u32, lap_s: f64, field: &[PublicCar]) -> bool {
        let per_s = self.rules.ticks_per_s;
        let Some(&mine) = self.cars[i].crossings.last() else {
            return false;
        };
        let me_then = mine as f64 / per_s + 2.0 * lap_s + self.cfg.pit_loss_s;
        for (j, c) in self.cars.iter().enumerate() {
            if j == i || field[j].retired {
                continue;
            }
            let Some(&x) = c.crossings.last() else {
                continue;
            };
            let to_go = i64::from(lap) + 2 - c.crossings.len() as i64;
            let other = x as f64 / per_s + to_go as f64 * self.own_lap_s(j);
            let gap = me_then - other;
            if gap > 0.0 && gap < self.cfg.traffic_gap_s {
                return true;
            }
        }
        false
    }
}

/// `pit.rs`'s last call comes this long before the window closes [s] (the one constant, audit
/// A1-1-32).
const LAST_CALL_MARGIN_S: f64 = crate::pit::WINDOW_LAST_CALL_MARGIN_S;

/// The first lap count whose call gate can fall inside the window, by a typical lap. The grid
/// crossing counts as a lap, so the gate of count L comes `L - 1 + call_fraction` laps after green.
fn first_window_lap(cfg: &StrategyConfig, rules: &PitRules, call_fraction: f64) -> u32 {
    (rules.window_open_s / cfg.lap_prior_s - call_fraction + 1.0)
        .ceil()
        .max(1.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> PitRules {
        PitRules {
            window_open_s: 1500.0,
            window_close_s: 2100.0,
            min_stationary_s: 25.0,
            call_s: 3300.0,
            ticks_per_s: 60.0,
        }
    }

    fn ai_of(n: usize, f: impl Fn(&mut StrategyConfig)) -> StrategyAi {
        let mut cfg = StrategyConfig::race_default();
        f(&mut cfg);
        let mut a = StrategyAi::new(cfg, rules(), 0.8, &Rng::from_seed(7), &vec![true; n]);
        for c in &mut a.cars {
            c.aggression = 1.0;
            c.forward = 2;
            c.planned_lap = 18;
        }
        a
    }

    fn ai(n: usize) -> StrategyAi {
        ai_of(n, |_| {})
    }

    fn public(laps: u32) -> PublicCar {
        PublicCar {
            laps,
            on_pit: false,
            stopped: false,
            retired: false,
        }
    }

    /// Lap `k` of every car, `offsets` seconds after the line time; each lap 91 s from green at 0.
    fn drive_to(a: &mut StrategyAi, laps: u32, offsets: &[f64]) {
        for c in &mut a.cars {
            c.crossings.clear();
        }
        for (i, off) in offsets.iter().enumerate() {
            for k in 1..=laps {
                let fade = 0.05 * f64::from(k) * f64::from(k + 1) / 2.0;
                a.cars[i]
                    .crossings
                    .push(((f64::from(k - 1) * 91.0 + 10.0 + fade + off) * 60.0) as u64);
            }
        }
    }

    fn decide_at(a: &mut StrategyAi, i: usize, field: &[PublicCar], stint: u32) -> StrategyCall {
        let tick = *a.cars[i].crossings.last().unwrap();
        a.decide(
            i,
            tick,
            0,
            field,
            Some(OwnReading {
                stint_laps: stint,
                tyre_min_c: 90.0,
            }),
        )
    }

    #[test]
    fn the_same_seed_draws_the_same_plans_and_each_car_its_own() {
        let cfg = StrategyConfig::race_default();
        let r = Rng::from_seed(5);
        let a = StrategyAi::new(cfg, rules(), 0.8, &r, &[true; 24]);
        let b = StrategyAi::new(cfg, rules(), 0.8, &r, &[true; 24]);
        let la: Vec<u32> = a.cars.iter().map(|c| c.planned_lap).collect();
        assert_eq!(la, b.cars.iter().map(|c| c.planned_lap).collect::<Vec<_>>());
        assert!(la.iter().any(|&l| l != la[0]));
        let first = first_window_lap(&cfg, &rules(), 0.8);
        assert_eq!(first, 17);
        assert!(la.iter().all(|&l| (first..first + 7).contains(&l)));
    }

    #[test]
    fn the_forward_draw_reaches_every_value_from_one_to_the_limit() {
        let a = StrategyAi::new(
            StrategyConfig::race_default(),
            rules(),
            0.8,
            &Rng::from_seed(5),
            &[true; 24],
        );
        let f: Vec<u32> = a.cars.iter().map(|c| c.forward).collect();
        assert!(f.contains(&1) && f.contains(&2), "{f:?}");
        assert!(f.iter().all(|&x| (1..=2).contains(&x)));
    }

    #[test]
    fn an_inactive_car_makes_no_call_and_is_still_on_the_timing() {
        let mut a = StrategyAi::new(
            StrategyConfig::race_default(),
            rules(),
            0.8,
            &Rng::from_seed(5),
            &[false, true],
        );
        let out = a.update(100, Some(0), &[public(1), public(1)], &[None, None]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, 1);
        assert_eq!(a.cars[0].crossings, vec![100]);
    }

    #[test]
    fn it_decides_only_at_its_own_crossing() {
        let mut a = ai(1);
        assert!(a.update(10, Some(0), &[public(0)], &[None]).is_empty());
        assert_eq!(a.update(20, Some(0), &[public(1)], &[None]).len(), 1);
        assert!(a.update(21, Some(0), &[public(1)], &[None]).is_empty());
    }

    #[test]
    fn nothing_before_green() {
        let mut a = ai(1);
        assert!(a.update(20, None, &[public(1)], &[None]).is_empty());
        assert_eq!(a.cars[0].crossings, vec![20], "the timing still runs");
    }

    #[test]
    fn the_plan_boxes_in_the_window_and_not_before_it() {
        let mut a = ai(1);
        a.cars[0].planned_lap = 5;
        drive_to(&mut a, 10, &[0.0]);
        assert!(!decide_at(&mut a, 0, &[public(10)], 10).box_this_lap);
        let mut a = ai(1);
        a.cars[0].planned_lap = 5;
        drive_to(&mut a, 17, &[0.0]);
        let c = decide_at(&mut a, 0, &[public(17)], 17);
        assert!(c.box_this_lap);
        assert_eq!(c.pace_mode, PaceMode::Push);
        assert_eq!(a.decisions()[0].reason, BoxReason::Plan);
    }

    #[test]
    fn a_box_is_called_once() {
        let mut a = ai(1);
        a.cars[0].planned_lap = 5;
        drive_to(&mut a, 17, &[0.0]);
        assert!(decide_at(&mut a, 0, &[public(17)], 17).box_this_lap);
        assert!(!decide_at(&mut a, 0, &[public(17)], 17).box_this_lap);
        assert_eq!(a.decisions().len(), 1);
    }

    #[test]
    fn past_the_window_no_box_is_called_here() {
        let mut a = ai(1);
        a.cars[0].planned_lap = 5;
        drive_to(&mut a, 25, &[0.0]);
        assert!(!decide_at(&mut a, 0, &[public(25)], 25).box_this_lap);
    }

    #[test]
    fn a_car_close_behind_one_not_stopped_undercuts_and_far_behind_it_does_not() {
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 0.05]);
        assert!(decide_at(&mut a, 1, &[public(17), public(17)], 17).box_this_lap);
        assert_eq!(a.decisions()[0].reason, BoxReason::Undercut(0));
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 9.0]);
        assert!(!decide_at(&mut a, 1, &[public(17), public(17)], 17).box_this_lap);
    }

    #[test]
    fn no_undercut_on_a_stopped_rival_or_one_in_the_lane() {
        for (on_pit, stopped) in [(true, false), (false, true)] {
            let mut a = ai(2);
            drive_to(&mut a, 17, &[0.0, 1.0]);
            let r = PublicCar {
                on_pit,
                stopped,
                ..public(17)
            };
            assert!(!decide_at(&mut a, 1, &[r, public(17)], 17).box_this_lap);
        }
    }

    #[test]
    fn no_undercut_on_a_retired_car_or_a_car_not_on_this_lap() {
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 1.0]);
        let r = PublicCar {
            retired: true,
            ..public(17)
        };
        assert!(!decide_at(&mut a, 1, &[r, public(17)], 17).box_this_lap);
        // The other car is a lap down: it has not crossed lap 17.
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 1.0]);
        a.cars[0].crossings.pop();
        assert!(!decide_at(&mut a, 1, &[public(16), public(17)], 17).box_this_lap);
    }

    #[test]
    fn the_leader_has_nobody_to_undercut() {
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 1.0]);
        assert!(!decide_at(&mut a, 0, &[public(17), public(16)], 17).box_this_lap);
    }

    #[test]
    fn a_car_covers_one_behind_that_comes_in_and_only_when_close() {
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 1.0]);
        let tick = *a.cars[0].crossings.last().unwrap();
        a.cars[1].pit_seen_tick = Some(tick - 60);
        assert!(decide_at(&mut a, 0, &[public(17), public(16)], 17).box_this_lap);
        assert_eq!(a.decisions()[0].reason, BoxReason::Cover(1));
        // Far behind.
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 9.0]);
        let tick = *a.cars[0].crossings.last().unwrap();
        a.cars[1].pit_seen_tick = Some(tick - 60);
        assert!(!decide_at(&mut a, 0, &[public(17), public(16)], 17).box_this_lap);
        // Long ago.
        let mut a = ai(2);
        drive_to(&mut a, 17, &[0.0, 1.0]);
        let tick = *a.cars[0].crossings.last().unwrap();
        a.cars[1].pit_seen_tick = Some(tick - 60 * 200);
        assert!(!decide_at(&mut a, 0, &[public(17), public(16)], 17).box_this_lap);
    }

    #[test]
    fn neither_an_undercut_nor_a_cover_moves_a_stop_further_than_its_forward_laps() {
        let mut a = ai(2);
        a.cars[1].planned_lap = 20;
        drive_to(&mut a, 17, &[0.0, 0.05]);
        assert!(!decide_at(&mut a, 1, &[public(17), public(17)], 17).box_this_lap);
        let mut a = ai(2);
        a.cars[0].planned_lap = 20;
        drive_to(&mut a, 17, &[0.0, 1.0]);
        let tick = *a.cars[0].crossings.last().unwrap();
        a.cars[1].pit_seen_tick = Some(tick - 60);
        assert!(!decide_at(&mut a, 0, &[public(17), public(16)], 17).box_this_lap);
    }

    #[test]
    fn an_attack_on_a_car_ahead_lasts_three_laps_then_rests_five() {
        let mut a = ai(2);
        drive_to(&mut a, 8, &[0.0, 0.5]);
        let f = [public(8), public(8)];
        let modes: Vec<PaceMode> = (0..10)
            .map(|_| decide_at(&mut a, 1, &f, 3).pace_mode)
            .collect();
        let pushes: Vec<bool> = modes.iter().map(|m| *m == PaceMode::Push).collect();
        assert_eq!(
            pushes,
            [true, true, true, false, false, false, false, false, true, true]
        );
    }

    #[test]
    fn a_plan_past_the_last_call_boxes_on_the_last_lap_that_fits() {
        let mut a = ai(1);
        a.cars[0].planned_lap = 23;
        drive_to(&mut a, 20, &[0.0]);
        assert!(!decide_at(&mut a, 0, &[public(20)], 20).box_this_lap);
        let mut a = ai(1);
        a.cars[0].planned_lap = 23;
        drive_to(&mut a, 21, &[0.0]);
        assert!(decide_at(&mut a, 0, &[public(21)], 21).box_this_lap);
        assert_eq!(a.decisions()[0].reason, BoxReason::Plan);
    }

    #[test]
    fn traffic_delays_a_plan_stop_twice_at_most() {
        let mut a = ai_of(2, |c| c.undercut_laps = 0);
        a.cars[1].planned_lap = 5;
        // Car 0 will be just ahead of car 1's rejoin: the pit loss less a second.
        drive_to(&mut a, 17, &[61.0, 0.0]);
        let f = [public(17), public(17)];
        assert!(!decide_at(&mut a, 1, &f, 17).box_this_lap);
        assert!(!decide_at(&mut a, 1, &f, 17).box_this_lap);
        assert!(decide_at(&mut a, 1, &f, 17).box_this_lap);
        assert_eq!(a.decisions()[0].delays, 2);
    }

    #[test]
    fn the_traffic_rule_does_not_delay_a_stop_past_the_last_call() {
        let mut a = ai_of(2, |c| c.undercut_laps = 0);
        a.cars[1].planned_lap = 5;
        drive_to(&mut a, 22, &[61.0, 0.0]);
        assert!(decide_at(&mut a, 1, &[public(22), public(22)], 22).box_this_lap);
    }

    #[test]
    fn pace_saves_alone_pushes_after_a_stop_and_near_the_end_in_a_fight() {
        let mut a = ai(3);
        drive_to(&mut a, 8, &[0.0, 10.0, 20.0]);
        let f = [public(8), public(8), public(7)];
        assert_eq!(decide_at(&mut a, 1, &f, 8).pace_mode, PaceMode::Save);
        // Too early in the stint.
        assert_eq!(decide_at(&mut a, 1, &f, 3).pace_mode, PaceMode::Normal);
        // After its stop.
        let s = PublicCar {
            stopped: true,
            ..public(8)
        };
        assert_eq!(
            decide_at(&mut a, 1, &[f[0], s, f[2]], 1).pace_mode,
            PaceMode::Push
        );
        // On a car.
        let mut a = ai(2);
        drive_to(&mut a, 8, &[0.0, 0.5]);
        let f = [public(8), public(8)];
        assert_eq!(decide_at(&mut a, 1, &f, 8).pace_mode, PaceMode::Push);
        // The closing laps.
        let mut a = ai(2);
        drive_to(&mut a, 38, &[0.0, 1.5]);
        let s = PublicCar {
            stopped: true,
            ..public(38)
        };
        assert_eq!(decide_at(&mut a, 1, &[s, s], 18).pace_mode, PaceMode::Push);
        let mut a = ai(2);
        drive_to(&mut a, 38, &[0.0, 8.0]);
        assert_eq!(
            decide_at(&mut a, 1, &[s, s], 18).pace_mode,
            PaceMode::Normal
        );
    }

    #[test]
    fn on_cold_tyres_a_car_does_not_push_even_just_after_its_stop() {
        let mut a = ai(2);
        drive_to(&mut a, 8, &[0.0, 0.5]);
        let s = PublicCar {
            stopped: true,
            ..public(8)
        };
        let tick = *a.cars[1].crossings.last().unwrap();
        let own = |c| {
            Some(OwnReading {
                stint_laps: 1,
                tyre_min_c: c,
            })
        };
        let cold = a.decide(1, tick, 0, &[s, s], own(60.0));
        assert_eq!(cold.pace_mode, PaceMode::Normal);
        let warm = a.decide(1, tick, 0, &[s, s], own(80.0));
        assert_eq!(warm.pace_mode, PaceMode::Push);
    }

    #[test]
    fn fade_is_recent_laps_against_the_best_of_the_stint_and_at_least_the_minimum() {
        let mut a = ai(1);
        drive_to(&mut a, 17, &[0.0]);
        // 0.05 s per lap: the median of the last three laps is 12 laps on from the stint's best.
        let f = a.own_fade(
            0,
            Some(OwnReading {
                stint_laps: 17,
                tyre_min_c: 90.0,
            }),
        );
        assert!((f - 0.6).abs() < 0.04, "{f}");
        assert_eq!(a.own_fade(0, None), 0.3);
        assert_eq!(
            a.own_fade(
                0,
                Some(OwnReading {
                    stint_laps: 2,
                    tyre_min_c: 90.0,
                })
            ),
            0.3
        );
    }

    #[test]
    fn an_undercut_is_scored_two_laps_after_the_later_stop() {
        let mut a = ai(2);
        drive_to(&mut a, 25, &[0.0, 1.0]);
        a.cars[1].pit_seen_lap = Some(17);
        a.cars[0].pit_seen_lap = Some(20);
        a.decisions.push(BoxDecision {
            tick: 0,
            car: 1,
            lap: 16,
            reason: BoxReason::Undercut(0),
            gap_s: 1.0,
            delays: 0,
        });
        assert_eq!(a.undercut_outcomes(), vec![(1, 0, false)]);
        a.cars[1].crossings[21] -= 120;
        assert_eq!(a.undercut_outcomes(), vec![(1, 0, true)]);
        // The rival never stopped: no score.
        a.cars[0].pit_seen_lap = None;
        assert!(a.undercut_outcomes().is_empty());
    }

    #[test]
    fn the_output_depends_only_on_the_inputs() {
        let run = || {
            let mut a = ai(2);
            drive_to(&mut a, 17, &[0.0, 1.0]);
            decide_at(&mut a, 1, &[public(17), public(17)], 17)
        };
        assert_eq!(run(), run());
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;

#[cfg(feature = "snapshot-tools")]
#[doc(hidden)]
pub use checkpoint_schema::StrategyAiCheckpointCodec;
