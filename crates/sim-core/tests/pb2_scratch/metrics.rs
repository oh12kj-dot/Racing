//! Pure metric functions of the TASK-4-9 harness (`identity.rs` holds the definitions).
//!
//! Everything here works on plain numbers or on a `Track`, so that it can be unit-tested on
//! synthetic traces. The closed-loop runner (`runner.rs`) only feeds observations in.

use super::identity as id;
use sim_core::{Track, TrackCoord};
use sim_math::{Vec2, Vec3};
use std::fmt::Write as _;

// ---------------------------------------------------------------------------------------
// Distributions
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub n: usize,
    pub mean: f64,
    pub min: f64,
    pub p05: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
    pub max: f64,
}

/// Linear-interpolated quantile of a sorted slice (`q` in 0..=1).
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    assert!(!sorted.is_empty());
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] + (sorted[hi] - sorted[lo]) * frac
}

/// Summary of the finite values of `v` (sorted in place); `None` when there are none.
pub fn summarize(v: &mut Vec<f64>) -> Option<Summary> {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    Some(Summary {
        n: v.len(),
        mean,
        min: v[0],
        p05: quantile(v, 0.05),
        p25: quantile(v, 0.25),
        p50: quantile(v, 0.50),
        p75: quantile(v, 0.75),
        p95: quantile(v, 0.95),
        max: v[v.len() - 1],
    })
}

impl Summary {
    pub fn describe(&self) -> String {
        format!(
            "n {} mean {:.3} min {:.3} p05 {:.3} p25 {:.3} p50 {:.3} p75 {:.3} p95 {:.3} max {:.3}",
            self.n, self.mean, self.min, self.p05, self.p25, self.p50, self.p75, self.p95, self.max
        )
    }
}

// ---------------------------------------------------------------------------------------
// Footprints, contact kinds, rear-end geometry
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Obb {
    pub c: Vec2,
    pub f: Vec2,
    pub r: Vec2,
    pub hl: f64,
    pub hw: f64,
}

impl Obb {
    /// `f` is the (unit) forward direction.
    pub fn new(c: Vec2, f: Vec2, hl: f64, hw: f64) -> Obb {
        Obb {
            c,
            f,
            r: f.perp(),
            hl,
            hw,
        }
    }
    pub fn radius(&self, axis: Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
    /// The front (`sign = 1`) or rear (`sign = -1`) half of the footprint.
    pub fn half(&self, sign: f64) -> Obb {
        Obb {
            c: self.c + self.f * (sign * 0.5 * self.hl),
            f: self.f,
            r: self.r,
            hl: 0.5 * self.hl,
            hw: self.hw,
        }
    }
}

/// SAT: the minimum penetration depth and the index of its axis (0 `a.f`, 1 `a.r`,
/// 2 `b.f`, 3 `b.r`); `None` when the footprints do not overlap (or a value is not finite).
pub fn sat_min(a: &Obb, b: &Obb) -> Option<(f64, usize)> {
    let delta = b.c - a.c;
    let mut best: Option<(f64, usize)> = None;
    for (k, axis) in [a.f, a.r, b.f, b.r].into_iter().enumerate() {
        let overlap = a.radius(axis) + b.radius(axis) - delta.dot(axis).abs();
        if overlap.is_nan() || overlap <= 0.0 {
            return None;
        }
        if best.is_none_or(|(m, _)| overlap < m) {
            best = Some((overlap, k));
        }
    }
    best
}

/// The follower's front-half rectangle overlaps the lead's rear-half rectangle.
pub fn halves_overlap(follower: &Obb, lead: &Obb) -> bool {
    sat_min(&follower.half(1.0), &lead.half(-1.0)).is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactKind {
    Start,
    RearEnd,
    Side,
    Other,
}

impl ContactKind {
    pub const ALL: [ContactKind; 4] = [
        ContactKind::Start,
        ContactKind::RearEnd,
        ContactKind::Side,
        ContactKind::Other,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            ContactKind::Start => "start-phase",
            ContactKind::RearEnd => "rear-end",
            ContactKind::Side => "side",
            ContactKind::Other => "other",
        }
    }
}

/// The kind of one contact: start phase first, then rear-end, then side (the minimum
/// penetration axis is a lateral axis of either car), then other.
pub fn contact_kind(start_phase: bool, rear_end: bool, min_axis: usize) -> ContactKind {
    if start_phase {
        ContactKind::Start
    } else if rear_end {
        ContactKind::RearEnd
    } else if min_axis == 1 || min_axis == 3 {
        ContactKind::Side
    } else {
        ContactKind::Other
    }
}

#[derive(Default, Clone, Debug)]
pub struct ContactStats {
    pub ticks_by_kind: [u64; 4],
    pub runs_by_kind: [u64; 4],
    /// Contact ticks / runs whose pair tick is inside an excluded window, by kind.
    pub excluded_ticks_by_kind: [u64; 4],
    pub excluded_runs_by_kind: [u64; 4],
    /// Criterion 2: rear-end contact ticks outside the excluded windows.
    pub rear_end_ticks_outside: u64,
    pub rear_end_runs_outside: u64,
    /// Sensitivity: only the follower's own exclusion applies.
    pub rear_end_ticks_outside_follower_only: u64,
    pub log: Vec<String>,
}

impl ContactStats {
    pub fn record(
        &mut self,
        kind: ContactKind,
        new_run: bool,
        excluded: bool,
        excluded_follower_only: bool,
    ) {
        let k = kind.index();
        self.ticks_by_kind[k] += 1;
        if new_run {
            self.runs_by_kind[k] += 1;
        }
        if excluded {
            self.excluded_ticks_by_kind[k] += 1;
            if new_run {
                self.excluded_runs_by_kind[k] += 1;
            }
        }
        if kind == ContactKind::RearEnd {
            if !excluded {
                self.rear_end_ticks_outside += 1;
                if new_run {
                    self.rear_end_runs_outside += 1;
                }
            }
            if !excluded_follower_only {
                self.rear_end_ticks_outside_follower_only += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Follow intervals
// ---------------------------------------------------------------------------------------

/// Index of the 10 m/s speed band of `speed` (capped at the last band).
pub fn speed_band(speed: f64) -> usize {
    ((speed.max(0.0) / id::SPEED_BAND_MPS) as usize).min(BANDS - 1)
}

pub const BANDS: usize = 12;

/// The Decision's exit range of Following: `(MIN_GAP_M + target_gap_time * speed) * 1.5`.
pub fn exit_range_m(target_gap_time: f64, perceived_speed: f64) -> f64 {
    (id::MIN_GAP_M + target_gap_time * perceived_speed.max(0.0)) * id::FOLLOW_EXIT_FACTOR
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndClass {
    /// The lead id changed while Following (a new interval starts at once).
    LeadChange,
    /// Following without a ground-truth lead (the perception lags the truth).
    LeadNone,
    /// The car went into `Avoiding`.
    Avoiding,
    /// Left Following with the perceived gap above the exit range.
    ExitRange,
    /// Left Following with no perceived gap; the old lead's true centre gap is above the
    /// exit range.
    GapNoneBeyondExit,
    /// Left Following with no perceived gap; the old lead is within the exit range.
    GapNoneNear,
    /// Left Following with a perceived gap inside the exit range (another mode).
    OtherInRange,
    /// The run ended inside the interval.
    RunEnd,
}

impl EndClass {
    pub fn name(self) -> &'static str {
        match self {
            EndClass::LeadChange => "lead-change",
            EndClass::LeadNone => "lead-none",
            EndClass::Avoiding => "avoiding",
            EndClass::ExitRange => "exit-range",
            EndClass::GapNoneBeyondExit => "gap-none-beyond-exit",
            EndClass::GapNoneNear => "gap-none-near",
            EndClass::OtherInRange => "other-in-range",
            EndClass::RunEnd => "run-end",
        }
    }
    pub const ALL: [EndClass; 8] = [
        EndClass::LeadChange,
        EndClass::LeadNone,
        EndClass::Avoiding,
        EndClass::ExitRange,
        EndClass::GapNoneBeyondExit,
        EndClass::GapNoneNear,
        EndClass::OtherInRange,
        EndClass::RunEnd,
    ];
}

/// The old lead as seen at the tick that ends an interval.
#[derive(Clone, Copy, Debug)]
pub struct OldLead {
    pub centre_gap_m: f64,
    pub speed: f64,
}

/// One tick of one follower.
#[derive(Clone, Copy, Debug)]
pub struct TickObs {
    pub tick: u64,
    pub s: f64,
    pub following: bool,
    pub avoiding: bool,
    /// Ground-truth lead (nearest ahead, same lane, within range).
    pub lead: Option<usize>,
    /// Bumper-to-bumper gap to `lead` [m] (meaningful when `lead` is `Some`).
    pub gap_m: f64,
    /// Centre-to-centre arc gap to `lead` [m] (the perception `gap_s` definition; the
    /// corrected criterion 3 compares this with `MIN_GAP_M`).
    pub centre_gap_m: f64,
    pub speed: f64,
    pub excluded: bool,
    pub excluded_follower_only: bool,
    pub cl_front_mult: f64,
    /// The Decision's own view: `Some(perceived gap > exit range)`, `None` without a
    /// perceived gap.
    pub perceived_beyond_exit: Option<bool>,
    /// The Decision's exit range at this tick [m].
    pub exit_range_m: f64,
    /// The lead of the open interval (if any) as seen now.
    pub old_lead: Option<OldLead>,
}

#[derive(Clone, Debug)]
pub struct Interval {
    pub follower: usize,
    pub lead: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_s: f64,
    pub end_s: f64,
    pub ticks: u64,
    pub samples: u64,
    pub mean_gap: f64,
    pub std_gap: f64,
    pub min_gap: f64,
    pub end: EndClass,
    /// Drop-off candidate (see `identity::DEFINITIONS`).
    pub drop_off: bool,
    pub end_gap_hint: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Bunch {
    pub follower: usize,
    pub lead: usize,
    pub start_tick: u64,
    pub start_s: f64,
    pub ticks: u64,
}

/// Corrected criterion 3 predicate: the centre-to-centre arc gap is below `MIN_GAP_M`
/// (`MIN_GAP_M` of `decision.rs` is compared with perception's centre `gap_s`).
pub fn centre_below_min_gap(centre_gap_m: f64) -> bool {
    centre_gap_m < id::MIN_GAP_M
}

#[derive(Default, Clone, Copy, Debug)]
struct RunCounter {
    run: u64,
    idx: Option<usize>,
}

impl RunCounter {
    fn tick(&mut self, below: bool, who: (usize, usize), tick: u64, s: f64, list: &mut Vec<Bunch>) {
        if !below {
            *self = RunCounter::default();
            return;
        }
        self.run += 1;
        let max_ticks = (id::BUNCHING_MAX_S * id::TICKS_PER_S as f64) as u64;
        if self.run > max_ticks {
            match self.idx {
                None => {
                    list.push(Bunch {
                        follower: who.0,
                        lead: who.1,
                        start_tick: tick + 1 - self.run,
                        start_s: s,
                        ticks: self.run,
                    });
                    self.idx = Some(list.len() - 1);
                }
                Some(i) => list[i].ticks = self.run,
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Open {
    lead: usize,
    start_tick: u64,
    start_s: f64,
    last_s: f64,
    ticks: u64,
    n: u64,
    mean: f64,
    m2: f64,
    min_gap: f64,
    run: RunCounter,
    run_fo: RunCounter,
    run_c: RunCounter,
    run_c_fo: RunCounter,
    cstat: CentreStat,
}

/// Centre-gap statistics of one Follow interval (non-excluded ticks), reported for the
/// corrected criterion 3.
#[derive(Clone, Copy, Debug)]
pub struct CentreStat {
    pub follower: usize,
    pub lead: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_s: f64,
    pub n: u64,
    pub centre_sum: f64,
    pub centre_min: f64,
    pub speed_sum: f64,
    /// Bumper gap over follower speed (speed above 1 m/s), summed.
    pub timegap_sum: f64,
    pub timegap_n: u64,
    /// Centre gap over follower speed (speed above 1 m/s), summed.
    pub centre_timegap_sum: f64,
}

/// Results shared by the trackers of all followers.
#[derive(Clone, Debug)]
pub struct Aggregates {
    /// Time gaps (gap/v) of non-excluded Follow ticks by 10 m/s band of the follower.
    pub timegap_by_band: Vec<Vec<f64>>,
    pub timegap_excluded_ticks: u64,
    pub intervals: Vec<Interval>,
    /// Criterion 3 violations (pair-based exclusion).
    pub bunches: Vec<Bunch>,
    /// Sensitivity: follower-only exclusion.
    pub bunches_follower_only: Vec<Bunch>,
    /// Corrected criterion 3 (centre gap, pair-based exclusion).
    pub centre_bunches: Vec<Bunch>,
    /// Corrected criterion 3, sensitivity: follower-only exclusion.
    pub centre_bunches_follower_only: Vec<Bunch>,
    /// Centre-gap statistics of every closed Follow interval.
    pub centre_stats: Vec<CentreStat>,
    pub follow_ticks: u64,
    pub follow_ticks_excluded: u64,
    pub wake_all: (u64, f64, f64),
    pub wake_free: (u64, f64, f64),
}

impl Default for Aggregates {
    fn default() -> Self {
        Aggregates {
            timegap_by_band: vec![Vec::new(); BANDS],
            timegap_excluded_ticks: 0,
            intervals: Vec::new(),
            bunches: Vec::new(),
            bunches_follower_only: Vec::new(),
            centre_bunches: Vec::new(),
            centre_bunches_follower_only: Vec::new(),
            centre_stats: Vec::new(),
            follow_ticks: 0,
            follow_ticks_excluded: 0,
            wake_all: (0, 0.0, f64::INFINITY),
            wake_free: (0, 0.0, f64::INFINITY),
        }
    }
}

fn add_wake(w: &mut (u64, f64, f64), v: f64) {
    w.0 += 1;
    w.1 += v;
    w.2 = w.2.min(v);
}

pub struct FollowTracker {
    follower: usize,
    open: Option<Open>,
}

impl FollowTracker {
    pub fn new(follower: usize) -> FollowTracker {
        FollowTracker {
            follower,
            open: None,
        }
    }

    /// The lead of the open interval.
    pub fn lead(&self) -> Option<usize> {
        self.open.as_ref().map(|o| o.lead)
    }

    fn close(&mut self, end_tick: u64, end: EndClass, drop_off: bool, agg: &mut Aggregates) {
        let o = self.open.take().expect("an open interval");
        let mut cs = o.cstat;
        cs.end_tick = end_tick;
        agg.centre_stats.push(cs);
        agg.intervals.push(Interval {
            follower: self.follower,
            lead: o.lead,
            start_tick: o.start_tick,
            end_tick,
            start_s: o.start_s,
            end_s: o.last_s,
            ticks: o.ticks,
            samples: o.n,
            mean_gap: if o.n > 0 { o.mean } else { f64::NAN },
            std_gap: if o.n > 1 {
                (o.m2 / (o.n - 1) as f64).sqrt()
            } else {
                f64::NAN
            },
            min_gap: o.min_gap,
            end,
            drop_off,
            end_gap_hint: None,
        });
    }

    pub fn step(&mut self, o: &TickObs, agg: &mut Aggregates) {
        let in_interval = o.following && o.lead.is_some();
        if let Some(open) = &self.open {
            let same = in_interval && o.lead == Some(open.lead);
            if !same {
                if in_interval {
                    self.close(o.tick, EndClass::LeadChange, false, agg);
                } else {
                    let (class, drop_off) = self.classify_end(o);
                    self.close(o.tick, class, drop_off, agg);
                }
            }
        }
        if !in_interval {
            return;
        }
        let lead = o.lead.expect("in interval");
        if self.open.is_none() {
            self.open = Some(Open {
                lead,
                start_tick: o.tick,
                start_s: o.s,
                last_s: o.s,
                ticks: 0,
                n: 0,
                mean: 0.0,
                m2: 0.0,
                min_gap: f64::INFINITY,
                run: RunCounter::default(),
                run_fo: RunCounter::default(),
                run_c: RunCounter::default(),
                run_c_fo: RunCounter::default(),
                cstat: CentreStat {
                    follower: self.follower,
                    lead,
                    start_tick: o.tick,
                    end_tick: o.tick,
                    start_s: o.s,
                    n: 0,
                    centre_sum: 0.0,
                    centre_min: f64::INFINITY,
                    speed_sum: 0.0,
                    timegap_sum: 0.0,
                    timegap_n: 0,
                    centre_timegap_sum: 0.0,
                },
            });
        }
        let open = self.open.as_mut().expect("open");
        open.ticks += 1;
        open.last_s = o.s;
        agg.follow_ticks += 1;
        add_wake(&mut agg.wake_all, o.cl_front_mult);
        let who = (self.follower, lead);
        let below = o.gap_m < id::MIN_GAP_M;
        open.run_fo.tick(
            below && !o.excluded_follower_only,
            who,
            o.tick,
            o.s,
            &mut agg.bunches_follower_only,
        );
        let below_c = centre_below_min_gap(o.centre_gap_m);
        open.run_c_fo.tick(
            below_c && !o.excluded_follower_only,
            who,
            o.tick,
            o.s,
            &mut agg.centre_bunches_follower_only,
        );
        if o.excluded {
            agg.follow_ticks_excluded += 1;
            open.run = RunCounter::default();
            open.run_c = RunCounter::default();
            if o.speed > 1.0 {
                agg.timegap_excluded_ticks += 1;
            }
            return;
        }
        open.run.tick(below, who, o.tick, o.s, &mut agg.bunches);
        open.run_c
            .tick(below_c, who, o.tick, o.s, &mut agg.centre_bunches);
        open.cstat.n += 1;
        open.cstat.centre_sum += o.centre_gap_m;
        open.cstat.centre_min = open.cstat.centre_min.min(o.centre_gap_m);
        open.cstat.speed_sum += o.speed;
        if o.speed > 1.0 {
            open.cstat.timegap_sum += o.gap_m / o.speed;
            open.cstat.centre_timegap_sum += o.centre_gap_m / o.speed;
            open.cstat.timegap_n += 1;
        }
        open.n += 1;
        let delta = o.gap_m - open.mean;
        open.mean += delta / open.n as f64;
        open.m2 += delta * (o.gap_m - open.mean);
        open.min_gap = open.min_gap.min(o.gap_m);
        add_wake(&mut agg.wake_free, o.cl_front_mult);
        if o.speed > 1.0 {
            agg.timegap_by_band[speed_band(o.speed)].push(o.gap_m / o.speed);
        }
    }

    fn classify_end(&self, o: &TickObs) -> (EndClass, bool) {
        if o.following {
            return (EndClass::LeadNone, false);
        }
        if o.avoiding {
            return (EndClass::Avoiding, false);
        }
        let lead_ok = |old: Option<OldLead>| {
            old.is_some_and(|l| l.speed - o.speed <= id::DROP_OFF_LEAD_SPEED_MARGIN_MPS)
        };
        match o.perceived_beyond_exit {
            Some(true) => (EndClass::ExitRange, lead_ok(o.old_lead)),
            Some(false) => (EndClass::OtherInRange, false),
            None => {
                let beyond = o.old_lead.is_some_and(|l| l.centre_gap_m > o.exit_range_m);
                if beyond {
                    (EndClass::GapNoneBeyondExit, lead_ok(o.old_lead))
                } else {
                    (EndClass::GapNoneNear, false)
                }
            }
        }
    }

    /// Closes the interval that is still open at the end of the run.
    pub fn finish(&mut self, end_tick: u64, agg: &mut Aggregates) {
        if self.open.is_some() {
            self.close(end_tick, EndClass::RunEnd, false, agg);
        }
    }
}

/// Text report of the Follow-gap items (distributions, durations, std, drop-offs, wake).
pub fn follow_report(agg: &mut Aggregates, ticks_per_s: f64) -> String {
    let mut s = String::new();
    writeln!(
        s,
        "follow ticks {} (excluded {}); intervals {}",
        agg.follow_ticks,
        agg.follow_ticks_excluded,
        agg.intervals.len()
    )
    .unwrap();
    writeln!(
        s,
        "time gap (bumper gap / follower speed, s) of non-excluded Follow ticks by follower speed band:"
    )
    .unwrap();
    for b in 0..BANDS {
        let lo = b as f64 * id::SPEED_BAND_MPS;
        let hi = lo + id::SPEED_BAND_MPS;
        let label = if b == BANDS - 1 {
            format!("{lo:.0}+ m/s")
        } else {
            format!("{lo:.0}-{hi:.0} m/s")
        };
        match summarize(&mut agg.timegap_by_band[b]) {
            Some(sm) => writeln!(s, "  {label}: {}", sm.describe()).unwrap(),
            None => writeln!(s, "  {label}: no samples").unwrap(),
        }
    }
    let mut durations: Vec<f64> = agg
        .intervals
        .iter()
        .map(|i| i.ticks as f64 / ticks_per_s)
        .collect();
    match summarize(&mut durations) {
        Some(sm) => writeln!(s, "Follow interval duration (s): {}", sm.describe()).unwrap(),
        None => writeln!(s, "Follow interval duration (s): no intervals").unwrap(),
    }
    let bins: [(f64, f64); 7] = [
        (0.0, 1.0),
        (1.0, 3.0),
        (3.0, 10.0),
        (10.0, 30.0),
        (30.0, 100.0),
        (100.0, 300.0),
        (300.0, f64::INFINITY),
    ];
    write!(s, "  duration histogram (s):").unwrap();
    for (lo, hi) in bins {
        let n = durations.iter().filter(|d| **d >= lo && **d < hi).count();
        write!(s, " [{lo},{hi}) {n};").unwrap();
    }
    writeln!(s).unwrap();
    let mut stds: Vec<f64> = agg
        .intervals
        .iter()
        .filter(|i| i.samples >= 2)
        .map(|i| i.std_gap)
        .collect();
    match summarize(&mut stds) {
        Some(sm) => writeln!(
            s,
            "per-interval bumper-gap standard deviation (m; intervals with >= 2 samples): {}",
            sm.describe()
        )
        .unwrap(),
        None => writeln!(s, "per-interval gap std: no intervals").unwrap(),
    }
    let mut long_stds: Vec<f64> = agg
        .intervals
        .iter()
        .filter(|i| i.samples as f64 / ticks_per_s >= 10.0)
        .map(|i| i.std_gap)
        .collect();
    match summarize(&mut long_stds) {
        Some(sm) => writeln!(
            s,
            "  same, intervals with >= 10 s of samples: {}",
            sm.describe()
        )
        .unwrap(),
        None => writeln!(s, "  same, intervals >= 10 s: none").unwrap(),
    }
    writeln!(s, "interval ends by class:").unwrap();
    for class in EndClass::ALL {
        let n = agg.intervals.iter().filter(|i| i.end == class).count();
        writeln!(s, "  {}: {n}", class.name()).unwrap();
    }
    let drops: Vec<&Interval> = agg.intervals.iter().filter(|i| i.drop_off).collect();
    writeln!(
        s,
        "drop-off candidates (gap above the exit range, lead not faster by > {} m/s): {}",
        id::DROP_OFF_LEAD_SPEED_MARGIN_MPS,
        drops.len()
    )
    .unwrap();
    for d in drops.iter().take(200) {
        writeln!(
            s,
            "  car {} lead {} ended tick {} at s={:.1} (interval {} ticks from tick {}, class {})",
            d.follower,
            d.lead,
            d.end_tick,
            d.end_s,
            d.ticks,
            d.start_tick,
            d.end.name()
        )
        .unwrap();
    }
    write!(s, "  drop-off locations by 250 m of s:").unwrap();
    let mut bins_s = std::collections::BTreeMap::<i64, u32>::new();
    for d in &drops {
        *bins_s.entry((d.end_s / 250.0).floor() as i64).or_default() += 1;
    }
    for (k, n) in bins_s {
        write!(s, " [{}, {}) {n};", k * 250, (k + 1) * 250).unwrap();
    }
    writeln!(s).unwrap();
    let (n, sum, min) = agg.wake_all;
    if n > 0 {
        writeln!(
            s,
            "cl_front_mult in Follow (all ticks): n {n} mean {:.6} min {min:.6}",
            sum / n as f64
        )
        .unwrap();
    }
    let (n, sum, min) = agg.wake_free;
    if n > 0 {
        writeln!(
            s,
            "cl_front_mult in Follow (non-excluded ticks): n {n} mean {:.6} min {min:.6}",
            sum / n as f64
        )
        .unwrap();
    }
    s
}

// ---------------------------------------------------------------------------------------
// Passing detection
// ---------------------------------------------------------------------------------------

/// Detects position swaps of near pairs with a hysteresis around zero separation.
pub struct PassDetector {
    n: usize,
    last: Vec<i8>,
    near_m: f64,
    hysteresis_m: f64,
}

impl PassDetector {
    pub fn new(n: usize, near_m: f64, hysteresis_m: f64) -> PassDetector {
        PassDetector {
            n,
            last: vec![0; n * n],
            near_m,
            hysteresis_m,
        }
    }

    /// `a < b`; `d = signed_delta_s(a.s, b.s)` (positive: `b` ahead). Returns
    /// `(passer, passed)` when the order of the pair flips.
    pub fn update(&mut self, a: usize, b: usize, d: f64) -> Option<(usize, usize)> {
        let k = a * self.n + b;
        if d.abs() >= self.near_m {
            self.last[k] = 0;
            return None;
        }
        if d.abs() <= self.hysteresis_m {
            return None;
        }
        let sign: i8 = if d > 0.0 { 1 } else { -1 };
        let prev = self.last[k];
        self.last[k] = sign;
        if prev != 0 && prev != sign {
            Some(if sign > 0 { (b, a) } else { (a, b) })
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------------------
// Integrity helpers
// ---------------------------------------------------------------------------------------

/// Lateral distance [m] from the track coordinate `c` to the nearest track limit on its
/// side: positive inside the limits, negative outside (bisection over `is_within_limits`).
pub fn limit_clearance(track: &Track, c: TrackCoord) -> f64 {
    let sign = if c.t >= 0.0 { 1.0 } else { -1.0 };
    let inside = |a: f64| track.is_within_limits(TrackCoord::new(c.s, sign * a));
    let a0 = c.t.abs();
    let (mut lo, mut hi);
    if inside(a0) {
        lo = a0;
        hi = a0 + 1.0;
        while inside(hi) {
            lo = hi;
            hi += 1.0;
            if hi > a0 + 100.0 {
                return f64::INFINITY;
            }
        }
    } else {
        lo = 0.0;
        hi = a0;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo - a0
}

/// The residual `g = (frame(s).position - p) . tangent` of the projection `coord` of `p`
/// (what `Track::world_to_track_checked` compares with its 1e-9 tolerance).
pub fn projection_residual(track: &Track, p: Vec3, coord: TrackCoord) -> f64 {
    let f = track.frame_at(coord.s);
    (f.position - p).dot(f.tangent)
}

/// A wheel contact point is more than `id::WHEEL_BEYOND_LIMITS_M` beyond the limits;
/// returns the signed clearance in that case.
pub fn wheel_beyond_limits(track: &Track, coord: TrackCoord) -> Option<f64> {
    if track.is_within_limits(coord) {
        return None;
    }
    let cl = limit_clearance(track, coord);
    (cl < -id::WHEEL_BEYOND_LIMITS_M).then_some(cl)
}

// ---------------------------------------------------------------------------------------
// Unit tests on synthetic traces
// ---------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::load_track;

    fn obs(tick: u64) -> TickObs {
        TickObs {
            tick,
            s: 100.0 + tick as f64,
            following: true,
            avoiding: false,
            lead: Some(7),
            gap_m: 20.0,
            centre_gap_m: 25.0,
            speed: 30.0,
            excluded: false,
            excluded_follower_only: false,
            cl_front_mult: 0.9,
            perceived_beyond_exit: Some(false),
            exit_range_m: 60.0,
            old_lead: Some(OldLead {
                centre_gap_m: 25.0,
                speed: 30.0,
            }),
        }
    }

    fn run_gaps(gaps: &[f64], excluded_at: &[u64]) -> Aggregates {
        let mut agg = Aggregates::default();
        let mut tr = FollowTracker::new(3);
        for (i, g) in gaps.iter().enumerate() {
            let mut o = obs(i as u64);
            o.gap_m = *g;
            o.excluded = excluded_at.contains(&(i as u64));
            tr.step(&o, &mut agg);
        }
        tr.finish(gaps.len() as u64, &mut agg);
        agg
    }

    fn run_centre_gaps(gaps: &[f64], excluded_at: &[u64]) -> Aggregates {
        let mut agg = Aggregates::default();
        let mut tr = FollowTracker::new(3);
        for (i, g) in gaps.iter().enumerate() {
            let mut o = obs(i as u64);
            o.centre_gap_m = *g;
            o.excluded = excluded_at.contains(&(i as u64));
            tr.step(&o, &mut agg);
        }
        tr.finish(gaps.len() as u64, &mut agg);
        agg
    }

    #[test]
    fn centre_gap_bunching_needs_more_than_1_s_below_6_m_of_centre_gap() {
        let mut gaps = vec![20.0; 10];
        gaps.extend(vec![5.9; 60]);
        gaps.extend(vec![20.0; 10]);
        assert!(run_centre_gaps(&gaps, &[]).centre_bunches.is_empty());
        let mut gaps = vec![20.0; 10];
        gaps.extend(vec![5.9; 61]);
        gaps.extend(vec![20.0; 10]);
        let agg = run_centre_gaps(&gaps, &[]);
        assert_eq!(agg.centre_bunches.len(), 1);
        assert_eq!(agg.centre_bunches[0].ticks, 61);
        assert_eq!(agg.centre_bunches[0].start_tick, 10);
        // The bumper-gap metric (gap_m = 20 throughout) is independent.
        assert!(agg.bunches.is_empty());
    }

    #[test]
    fn centre_gap_of_exactly_6_m_is_not_below_and_exclusion_breaks_the_run() {
        assert!(!centre_below_min_gap(6.0));
        assert!(centre_below_min_gap(5.999));
        assert!(run_centre_gaps(&vec![6.0; 500], &[])
            .centre_bunches
            .is_empty());
        let gaps = vec![5.0; 100];
        assert_eq!(run_centre_gaps(&gaps, &[]).centre_bunches.len(), 1);
        let agg = run_centre_gaps(&gaps, &[50]);
        assert!(agg.centre_bunches.is_empty());
        assert_eq!(agg.centre_bunches_follower_only.len(), 1);
    }

    #[test]
    fn a_bumper_violation_is_not_a_centre_violation_when_the_centre_gap_is_large() {
        // Bumper gap 5 m (below 6) but centre gap 10 m: original fails, corrected passes.
        let mut agg = Aggregates::default();
        let mut tr = FollowTracker::new(3);
        for i in 0..100u64 {
            let mut o = obs(i);
            o.gap_m = 5.0;
            o.centre_gap_m = 10.0;
            tr.step(&o, &mut agg);
        }
        tr.finish(100, &mut agg);
        assert_eq!(agg.bunches.len(), 1);
        assert!(agg.centre_bunches.is_empty());
        assert_eq!(agg.centre_stats.len(), 1);
        assert_eq!(agg.centre_stats[0].n, 100);
        assert!((agg.centre_stats[0].centre_min - 10.0).abs() < 1e-12);
    }

    #[test]
    fn a_gap_below_6_m_for_more_than_1_s_is_bunching_and_exactly_1_s_is_not() {
        // 60 ticks (exactly 1.0 s) below 6 m: no violation; 61 ticks: violation.
        let mut gaps = vec![20.0; 10];
        gaps.extend(vec![5.9; 60]);
        gaps.extend(vec![20.0; 10]);
        assert!(run_gaps(&gaps, &[]).bunches.is_empty());
        let mut gaps = vec![20.0; 10];
        gaps.extend(vec![5.9; 61]);
        gaps.extend(vec![20.0; 10]);
        let agg = run_gaps(&gaps, &[]);
        assert_eq!(agg.bunches.len(), 1);
        assert_eq!(agg.bunches[0].ticks, 61);
        assert_eq!(agg.bunches[0].start_tick, 10);
        assert_eq!((agg.bunches[0].follower, agg.bunches[0].lead), (3, 7));
    }

    #[test]
    fn a_gap_of_exactly_6_m_is_not_below_and_a_gap_above_breaks_the_run() {
        let mut gaps = vec![5.0; 40];
        gaps.push(6.0);
        gaps.extend(vec![5.0; 40]);
        assert!(run_gaps(&gaps, &[]).bunches.is_empty());
        assert!(run_gaps(&vec![6.0; 500], &[]).bunches.is_empty());
    }

    #[test]
    fn an_excluded_tick_breaks_the_bunching_run() {
        let gaps = vec![5.0; 100];
        assert_eq!(run_gaps(&gaps, &[]).bunches.len(), 1);
        // The exclusion at tick 50 splits it into 50 + 49 ticks: neither exceeds 1 s.
        let agg = run_gaps(&gaps, &[50]);
        assert!(agg.bunches.is_empty());
        // The follower-only variant ignores the pair exclusion.
        assert_eq!(agg.bunches_follower_only.len(), 1);
    }

    #[test]
    fn a_long_run_is_one_violation_with_its_full_length() {
        let agg = run_gaps(&vec![4.0; 200], &[]);
        assert_eq!(agg.bunches.len(), 1);
        assert_eq!(agg.bunches[0].ticks, 200);
    }

    #[test]
    fn a_lead_change_splits_the_interval_and_is_not_a_drop_off() {
        let mut agg = Aggregates::default();
        let mut tr = FollowTracker::new(1);
        for t in 0..10u64 {
            let mut o = obs(t);
            o.lead = Some(if t < 5 { 7 } else { 8 });
            tr.step(&o, &mut agg);
        }
        tr.finish(10, &mut agg);
        assert_eq!(agg.intervals.len(), 2);
        assert_eq!(agg.intervals[0].end, EndClass::LeadChange);
        assert_eq!((agg.intervals[0].lead, agg.intervals[1].lead), (7, 8));
        assert_eq!(agg.intervals[0].ticks, 5);
        assert_eq!(agg.intervals[1].end, EndClass::RunEnd);
        assert!(agg.intervals.iter().all(|i| !i.drop_off));
    }

    fn end_with(mutate: impl Fn(&mut TickObs)) -> Interval {
        let mut agg = Aggregates::default();
        let mut tr = FollowTracker::new(2);
        for t in 0..5u64 {
            tr.step(&obs(t), &mut agg);
        }
        let mut o = obs(5);
        o.following = false;
        o.lead = None;
        mutate(&mut o);
        tr.step(&o, &mut agg);
        assert_eq!(agg.intervals.len(), 1);
        agg.intervals[0].clone()
    }

    #[test]
    fn a_drop_off_needs_the_gap_above_the_exit_range_and_a_lead_that_is_not_much_faster() {
        // Perceived gap above the exit range, lead as fast as the follower: candidate.
        let i = end_with(|o| o.perceived_beyond_exit = Some(true));
        assert_eq!(i.end, EndClass::ExitRange);
        assert!(i.drop_off);
        // The lead is 5 m/s faster: the gap grows naturally, no candidate.
        let i = end_with(|o| {
            o.perceived_beyond_exit = Some(true);
            o.old_lead = Some(OldLead {
                centre_gap_m: 70.0,
                speed: o.speed + 5.0,
            });
        });
        assert_eq!(i.end, EndClass::ExitRange);
        assert!(!i.drop_off);
        // Exactly 1 m/s faster is still a candidate ("not above by more than 1 m/s").
        let i = end_with(|o| {
            o.perceived_beyond_exit = Some(true);
            o.old_lead = Some(OldLead {
                centre_gap_m: 70.0,
                speed: o.speed + 1.0,
            });
        });
        assert!(i.drop_off);
        // A perceived gap inside the exit range is not a drop-off.
        let i = end_with(|o| o.perceived_beyond_exit = Some(false));
        assert_eq!(i.end, EndClass::OtherInRange);
        assert!(!i.drop_off);
    }

    #[test]
    fn with_no_perceived_gap_the_old_lead_decides() {
        let i = end_with(|o| {
            o.perceived_beyond_exit = None;
            o.old_lead = Some(OldLead {
                centre_gap_m: 130.0,
                speed: o.speed,
            });
        });
        assert_eq!(i.end, EndClass::GapNoneBeyondExit);
        assert!(i.drop_off);
        let i = end_with(|o| {
            o.perceived_beyond_exit = None;
            o.old_lead = Some(OldLead {
                centre_gap_m: 20.0,
                speed: o.speed,
            });
        });
        assert_eq!(i.end, EndClass::GapNoneNear);
        assert!(!i.drop_off);
    }

    #[test]
    fn going_into_avoidance_is_not_a_drop_off() {
        let i = end_with(|o| {
            o.avoiding = true;
            o.perceived_beyond_exit = Some(true);
        });
        assert_eq!(i.end, EndClass::Avoiding);
        assert!(!i.drop_off);
    }

    #[test]
    fn the_gap_std_and_the_time_gap_bands_are_computed_from_non_excluded_ticks() {
        let mut agg = Aggregates::default();
        let mut tr = FollowTracker::new(0);
        // Gaps alternate 10 and 20 m at 25 m/s (band 2): mean 15, sample std ~5.03.
        for t in 0..100u64 {
            let mut o = obs(t);
            o.gap_m = if t % 2 == 0 { 10.0 } else { 20.0 };
            o.speed = 25.0;
            o.excluded = t >= 90;
            tr.step(&o, &mut agg);
        }
        tr.finish(100, &mut agg);
        let i = &agg.intervals[0];
        assert_eq!((i.ticks, i.samples), (100, 90));
        assert!((i.mean_gap - 15.0).abs() < 1e-9);
        let expected = (90.0f64 * 25.0 / 89.0).sqrt();
        assert!(
            (i.std_gap - expected).abs() < 1e-9,
            "{} {}",
            i.std_gap,
            expected
        );
        assert_eq!(agg.timegap_by_band[2].len(), 90);
        assert!((agg.timegap_by_band[2][0] - 0.4).abs() < 1e-9);
        assert_eq!(agg.follow_ticks, 100);
        assert_eq!(agg.follow_ticks_excluded, 10);
        assert!((agg.wake_free.1 / agg.wake_free.0 as f64 - 0.9).abs() < 1e-12);
    }

    #[test]
    fn speed_bands_are_10_m_per_s_wide() {
        assert_eq!(speed_band(0.0), 0);
        assert_eq!(speed_band(9.99), 0);
        assert_eq!(speed_band(10.0), 1);
        assert_eq!(speed_band(59.0), 5);
        assert_eq!(speed_band(500.0), BANDS - 1);
        assert_eq!(speed_band(-3.0), 0);
    }

    #[test]
    fn the_exit_range_follows_the_decision_formula() {
        // (6 + 0.9 * 40) * 1.5 = 63
        assert!((exit_range_m(0.9, 40.0) - 63.0).abs() < 1e-12);
        assert!((exit_range_m(0.4, 0.0) - 9.0).abs() < 1e-12);
        assert!((exit_range_m(0.4, -5.0) - 9.0).abs() < 1e-12);
    }

    #[test]
    fn quantiles_and_summaries() {
        let mut v = vec![5.0, 1.0, 3.0, 2.0, 4.0, f64::NAN];
        let s = summarize(&mut v).unwrap();
        assert_eq!(s.n, 5);
        assert_eq!((s.min, s.p50, s.max), (1.0, 3.0, 5.0));
        assert!((s.mean - 3.0).abs() < 1e-12);
        assert!((quantile(&[0.0, 10.0], 0.25) - 2.5).abs() < 1e-12);
        assert!(summarize(&mut vec![]).is_none());
    }

    fn car(x: f64, z: f64, heading: Vec2) -> Obb {
        // 4.6 m long, 2.0 m wide.
        Obb::new(Vec2::new(x, z), heading, 2.3, 1.0)
    }

    #[test]
    fn a_follower_nosing_into_the_lead_rear_is_a_rear_end_contact() {
        let lead = car(10.0, 0.0, Vec2::X);
        // Follower centre 4.0 m behind: front half spans 1.15..3.45+... it overlaps.
        let follower = car(6.0, 0.0, Vec2::X);
        assert!(sat_min(&follower, &lead).is_some());
        assert!(halves_overlap(&follower, &lead));
        // Barely touching (bumpers 0.1 m overlap): front half still reaches the rear half.
        let follower = car(10.0 - 4.5, 0.0, Vec2::X);
        assert!(halves_overlap(&follower, &lead));
        // No contact at all.
        let follower = car(2.0, 0.0, Vec2::X);
        assert!(sat_min(&follower, &lead).is_none());
        assert!(!halves_overlap(&follower, &lead));
    }

    #[test]
    fn a_side_by_side_overlap_is_not_a_rear_end_contact() {
        let lead = car(10.0, 0.0, Vec2::X);
        // Alongside, 1.9 m to the side (width 2.0: overlap 0.1 m laterally).
        let beside = car(10.0, 1.9, Vec2::X);
        let (depth, axis) = sat_min(&beside, &lead).expect("overlap");
        assert!(depth > 0.0);
        assert!(axis == 1 || axis == 3, "lateral axis, got {axis}");
        assert!(!halves_overlap(&beside, &lead));
        assert_eq!(contact_kind(false, false, axis), ContactKind::Side);
        // Offset by half a car length forward, still overlapping beside: the bodies touch,
        // but the follower's front half is clear of the lead's rear half (beside, not
        // behind). (Half a length *behind* with this 0.1 m lateral overlap would put the
        // front half on the rear half, so that offset is not a beside case.)
        let beside_ahead = car(10.0 + 2.3, 1.9, Vec2::X);
        assert!(sat_min(&beside_ahead, &lead).is_some());
        assert!(!halves_overlap(&beside_ahead, &lead));
    }

    #[test]
    fn the_rear_end_geometry_is_directional() {
        let lead = car(10.0, 0.0, Vec2::X);
        let behind = car(6.0, 0.0, Vec2::X);
        // Swapping the roles (the car behind as "lead") must not be a rear-end contact.
        assert!(halves_overlap(&behind, &lead));
        assert!(!halves_overlap(&lead, &behind));
    }

    #[test]
    fn the_contact_kind_precedence_is_start_rear_end_side_other() {
        assert_eq!(contact_kind(true, true, 1), ContactKind::Start);
        assert_eq!(contact_kind(false, true, 1), ContactKind::RearEnd);
        assert_eq!(contact_kind(false, false, 1), ContactKind::Side);
        assert_eq!(contact_kind(false, false, 3), ContactKind::Side);
        assert_eq!(contact_kind(false, false, 0), ContactKind::Other);
        assert_eq!(contact_kind(false, false, 2), ContactKind::Other);
    }

    #[test]
    fn rear_end_contacts_count_only_outside_the_excluded_windows() {
        let mut c = ContactStats::default();
        c.record(ContactKind::RearEnd, true, false, false);
        c.record(ContactKind::RearEnd, false, false, false);
        c.record(ContactKind::RearEnd, true, true, false); // excluded by the lead only
        c.record(ContactKind::RearEnd, true, true, true);
        c.record(ContactKind::Side, true, false, false);
        c.record(ContactKind::Start, true, true, true);
        assert_eq!(c.rear_end_ticks_outside, 2);
        assert_eq!(c.rear_end_runs_outside, 1);
        assert_eq!(c.rear_end_ticks_outside_follower_only, 3);
        assert_eq!(c.ticks_by_kind, [1, 4, 1, 0]);
        assert_eq!(c.runs_by_kind, [1, 3, 1, 0]);
        assert_eq!(c.excluded_ticks_by_kind, [1, 2, 0, 0]);
    }

    #[test]
    fn a_swap_of_a_near_pair_is_one_pass_and_jitter_near_zero_is_not() {
        let mut p = PassDetector::new(4, 50.0, 3.0);
        assert_eq!(p.update(1, 2, 10.0), None); // 2 is ahead of 1
        assert_eq!(p.update(1, 2, 1.0), None); // inside the hysteresis
        assert_eq!(p.update(1, 2, -1.0), None);
        assert_eq!(p.update(1, 2, 2.0), None);
        assert_eq!(p.update(1, 2, -5.0), Some((1, 2))); // 1 passed 2
        assert_eq!(p.update(1, 2, -6.0), None);
        assert_eq!(p.update(1, 2, 4.0), Some((2, 1))); // 2 passed 1 back
                                                       // Leaving the near range forgets the order (a lap-down pass far away is not seen).
        assert_eq!(p.update(1, 2, 80.0), None);
        assert_eq!(p.update(1, 2, -10.0), None);
    }

    #[test]
    fn the_projection_residual_of_an_on_track_point_is_tiny() {
        let track = load_track(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .expect("Aoyama loads");
        for k in 0..50 {
            let c = TrackCoord::new(37.0 + 61.3 * k as f64, ((k % 5) as f64 - 2.0) * 0.8);
            let p = track.track_to_world(c);
            let (got, ok, _) = track.world_to_track_checked(p, Some(c.s + 0.5));
            assert!(ok);
            assert!(projection_residual(&track, p, got).abs() <= id::PROJECTION_G_M);
            assert!(wheel_beyond_limits(&track, got).is_none());
        }
        // A point 60 m to the side is far beyond the limits.
        let c = TrackCoord::new(500.0, 60.0);
        let p = track.track_to_world(c);
        let (got, _, _) = track.world_to_track_checked(p, Some(500.0));
        let beyond = wheel_beyond_limits(&track, got).expect("beyond the limits");
        assert!(beyond < -id::WHEEL_BEYOND_LIMITS_M);
    }

    #[test]
    fn the_limit_clearance_is_signed() {
        let track = load_track(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .expect("Aoyama loads");
        let centre = limit_clearance(&track, TrackCoord::new(500.0, 0.0));
        assert!(centre > 1.0, "{centre}");
        let out = limit_clearance(&track, TrackCoord::new(500.0, 80.0));
        assert!(out < 0.0, "{out}");
    }
}
