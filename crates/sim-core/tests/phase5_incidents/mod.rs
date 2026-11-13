//! Incident classification and overtake counting for the A+B+R acceptance
//! (`docs/phase-5-overtaking-ab.md`, Amendment R, §R3 definitions and Amendment R.1a).
//!
//! Observation only: it reads the world after each tick and writes nothing into it. It is shared
//! by the P5-B fixture runner and the 24-car race runner.
//!
//! # Definitions
//!
//! - **Contact:** the oriented bounding boxes of two cars overlap or touch on a tick.
//! - **Incident:** one contact run between the same pair, with runs merged when they are less
//!   than [`MERGE_TICKS`] (1.0 s) apart.
//! - **Engagement-pair incident:** an incident with at least one contact tick on which one of the
//!   two cars held an attack belief (Attack, Alongside, Complete or Abort) with the other as its
//!   latched opponent.
//! - **Off limits:** the car's centre is outside the track limits (`Track::is_within_limits`).
//! - **Stranded:** a car that stays off limits for [`STRANDED_TICKS`] (60 s) without a break
//!   (it has not rejoined within 60 s). One stranded run counts once.
//! - **Major incident**, evaluated over the window from the first contact tick to
//!   [`MAJOR_WINDOW_TICKS`] (5 s) after the last one: either car has a heading error to the track
//!   tangent above [`MAJOR_HEADING_RAD`] (60 degrees) on some tick of the window, or a wheel
//!   contact point more than [`WHEEL_BEYOND_M`] (1 m) beyond the track limits on some tick of the
//!   window, or either car is stranded by a run that overlaps the window.
//! - **Minor incident:** every other incident.
//! - **Ping-pong:** one pair with more than [`PING_PONG_MAX_SWAPS`] counted overtakes within
//!   [`PING_PONG_WINDOW_TICKS`] (two laps).
//! - **Overtake:** two cars within 100 m on the same lap swap their `(laps, s)` order and the new
//!   order persists for [`OVERTAKE_PERSIST_TICKS`] (10 s). Swaps in which either car is off
//!   limits, in REJOIN, under a blue flag, or in the race start phase, at the moment the swap
//!   began or at the moment it was confirmed, are not counted.

#![allow(dead_code)]

use sim_math::DetMath;
use sim_core::TrackCoord;
use sim_track::Track;
use std::collections::BTreeMap;

/// Contact runs of a pair closer than this are one incident [ticks] (1.0 s at 60 Hz).
pub const MERGE_TICKS: u64 = 60;
/// An incident is judged major over its window plus this many ticks (5 s).
pub const MAJOR_WINDOW_TICKS: u64 = 300;
/// Heading error above which an incident is major [rad] (60 degrees).
pub const MAJOR_HEADING_RAD: f64 = std::f64::consts::FRAC_PI_3;
/// A wheel contact point this far beyond the track limits makes an incident major [m].
pub const WHEEL_BEYOND_M: f64 = 1.0;
/// Continuous off-limits time that makes a car stranded [ticks] (60 s).
pub const STRANDED_TICKS: u64 = 3600;
/// A swap of order must persist this long to be an overtake [ticks] (10 s).
pub const OVERTAKE_PERSIST_TICKS: u64 = 600;
/// Pairs further apart than this are not tracked for overtakes [m].
pub const OVERTAKE_RANGE_M: f64 = 100.0;
/// Two laps at the reference lap time of about 92 s [ticks]: the ping-pong window.
pub const PING_PONG_WINDOW_TICKS: u64 = 11_040;
/// A pair swapping more often than this within the window is ping-pong.
pub const PING_PONG_MAX_SWAPS: u32 = 3;

/// Lateral distance [m] from `c` to the nearest track limit on its side: positive inside the
/// limits, negative outside (bisection over `Track::is_within_limits`).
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

/// `|heading error|` of a car: its yaw against the track tangent at its station [rad].
pub fn heading_error(track: &Track, e: &sim_core::VehicleEntry) -> f64 {
    let tangent = track.frame_at(track.wrap_s(e.coord.s)).tangent;
    let track_yaw = (-tangent.z).datan2(tangent.x);
    let d = e.vehicle.state().yaw() - track_yaw;
    d.dsin().datan2(d.dcos()).abs()
}

/// Whether some wheel contact point of the car is more than [`WHEEL_BEYOND_M`] beyond the limits.
pub fn wheel_beyond(track: &Track, e: &sim_core::VehicleEntry) -> bool {
    let st = e.vehicle.state();
    let params = e.vehicle.params();
    sim_vehicle::WheelIndex::ALL.into_iter().any(|w| {
        let (centre, _) = e.vehicle.wheel_world_transform(w);
        let contact = centre - st.up() * params.tyre_radius(w);
        let coord = track.world_to_track(contact, Some(e.coord.s));
        !track.is_within_limits(coord) && limit_clearance(track, coord) < -WHEEL_BEYOND_M
    })
}

/// One contact tick between a pair.
#[derive(Clone, Copy, Debug)]
pub struct ContactTick {
    pub a: usize,
    pub b: usize,
    /// `Some((attacker car, its attack_entries))` when one car attacks the other (the key of
    /// the attack episode).
    pub engaged: Option<(usize, u32)>,
    /// The tick lies in an excluded window (race start, Avoiding, blue-flag participants).
    pub excluded: bool,
    /// One car holds the other as its latched engagement opponent (Pressure, Attack, Alongside or
    /// Abort): an engagement pair, whose contacts are judged under the incident bands and not under
    /// criteria 2 and 3 (GT Amendment 1).
    pub pair_following: bool,
}

/// One incident.
#[derive(Clone, Debug)]
pub struct Incident {
    pub a: usize,
    pub b: usize,
    pub start: u64,
    pub last: u64,
    /// The first attack episode key seen on a contact tick of the incident.
    pub engaged: Option<(usize, u32)>,
    /// At least one contact tick was outside the excluded windows.
    pub outside_excluded: bool,
    /// At least one contact tick was between an engagement pair (any phase of the engagement).
    pub pair_any: bool,
    pub heading_major: bool,
    pub wheel_major: bool,
    pub stranded_major: bool,
}

impl Incident {
    /// An engagement-pair incident.
    pub fn is_pair(&self) -> bool {
        self.engaged.is_some() || self.pair_any
    }
    /// Major per the definition above.
    pub fn is_major(&self) -> bool {
        self.heading_major || self.wheel_major || self.stranded_major
    }
}

/// The incidents and the stranded runs of a run.
#[derive(Clone, Debug, Default)]
pub struct IncidentReport {
    pub incidents: Vec<Incident>,
    /// `(car, first tick, ticks)` of every off-limits run of at least [`STRANDED_TICKS`].
    pub stranded: Vec<(usize, u64, u64)>,
}

impl IncidentReport {
    /// `(total, minor, major)` of the engagement-pair incidents.
    pub fn pair_counts(&self) -> (usize, usize, usize) {
        let pair: Vec<&Incident> = self.incidents.iter().filter(|i| i.is_pair()).collect();
        let major = pair.iter().filter(|i| i.is_major()).count();
        (pair.len(), pair.len() - major, major)
    }
    /// Incidents without an engagement pair, outside the excluded windows.
    pub fn non_pair_outside_excluded(&self) -> usize {
        self.incidents
            .iter()
            .filter(|i| !i.is_pair() && i.outside_excluded)
            .count()
    }
    /// The attack episodes that had at least one pair incident.
    pub fn episodes_with_incident(&self) -> usize {
        let keys: std::collections::BTreeSet<(usize, u32)> =
            self.incidents.iter().filter_map(|i| i.engaged).collect();
        keys.len()
    }
}

/// The per-tick incident tracker.
#[derive(Debug, Default)]
pub struct IncidentTracker {
    incidents: Vec<Incident>,
    /// Latest incident of each pair.
    latest: BTreeMap<(usize, usize), usize>,
    /// Incidents whose window may still be open.
    active: Vec<usize>,
    /// Start tick of the current off-limits run of each car.
    off_since: Vec<Option<u64>>,
    /// Finished off-limits runs `(car, first tick, ticks)`.
    off_runs: Vec<(usize, u64, u64)>,
}

impl IncidentTracker {
    pub fn new(cars: usize) -> Self {
        IncidentTracker {
            off_since: vec![None; cars],
            ..Default::default()
        }
    }

    /// One tick. `contacts` are the pairs in contact now, `off_limits[i]` whether car `i`'s centre
    /// is off the limits, and `flags(i)` gives `(|heading error|, a wheel is beyond the limits)`
    /// for car `i` (called only for the cars of open incident windows).
    pub fn tick(
        &mut self,
        tick: u64,
        contacts: &[ContactTick],
        off_limits: &[bool],
        flags: &mut dyn FnMut(usize) -> (f64, bool),
    ) {
        for c in contacts {
            let key = (c.a.min(c.b), c.a.max(c.b));
            let extend = self.latest.get(&key).copied().filter(|&idx| {
                tick.saturating_sub(self.incidents[idx].last)
                    .saturating_sub(1)
                    < MERGE_TICKS
            });
            let idx = match extend {
                Some(idx) => idx,
                None => {
                    self.incidents.push(Incident {
                        a: key.0,
                        b: key.1,
                        start: tick,
                        last: tick,
                        engaged: None,
                        outside_excluded: false,
                        pair_any: false,
                        heading_major: false,
                        wheel_major: false,
                        stranded_major: false,
                    });
                    let idx = self.incidents.len() - 1;
                    self.latest.insert(key, idx);
                    self.active.push(idx);
                    idx
                }
            };
            let inc = &mut self.incidents[idx];
            inc.last = tick;
            if inc.engaged.is_none() {
                inc.engaged = c.engaged;
            }
            inc.outside_excluded |= !c.excluded;
            inc.pair_any |= c.pair_following;
        }
        // Major evaluation over the open windows.
        let mut cache: BTreeMap<usize, (f64, bool)> = BTreeMap::new();
        let incidents = &mut self.incidents;
        self.active.retain(|&idx| {
            let inc = &mut incidents[idx];
            if tick > inc.last + MAJOR_WINDOW_TICKS {
                return false;
            }
            for car in [inc.a, inc.b] {
                let (h, w) = *cache.entry(car).or_insert_with(|| flags(car));
                inc.heading_major |= h > MAJOR_HEADING_RAD;
                inc.wheel_major |= w;
            }
            true
        });
        // Off-limits runs.
        for (i, &off) in off_limits.iter().enumerate() {
            match (off, self.off_since[i]) {
                (true, None) => self.off_since[i] = Some(tick),
                (false, Some(from)) => {
                    self.off_since[i] = None;
                    self.off_runs.push((i, from, tick - from));
                }
                _ => {}
            }
        }
    }

    /// Ends the run at `end_tick` (exclusive) and resolves the stranded cars.
    pub fn finish(mut self, end_tick: u64) -> IncidentReport {
        for (i, since) in self.off_since.iter().enumerate() {
            if let Some(from) = since {
                self.off_runs.push((i, *from, end_tick - from));
            }
        }
        let stranded: Vec<(usize, u64, u64)> = self
            .off_runs
            .iter()
            .copied()
            .filter(|&(_, _, len)| len >= STRANDED_TICKS)
            .collect();
        for inc in &mut self.incidents {
            let (w0, w1) = (inc.start, inc.last + MAJOR_WINDOW_TICKS);
            inc.stranded_major = stranded.iter().any(|&(car, from, len)| {
                (car == inc.a || car == inc.b) && from <= w1 && from + len >= w0
            });
        }
        IncidentReport {
            incidents: self.incidents,
            stranded,
        }
    }
}

/// Counts overtakes: order swaps of two cars on the same lap that persist for 10 s, and reports
/// the most swaps of one pair within two laps (ping-pong).
#[derive(Debug)]
pub struct OvertakeDetector {
    n: usize,
    /// The committed order of each pair `(i < j)`: `+1` when `j` is ahead of `i`.
    committed: Vec<i8>,
    /// A swap in progress: `(new order, tick it began, excluded when it began)`.
    candidate: Vec<Option<(i8, u64, bool)>>,
    pub count: u32,
    /// The counted overtakes: `(i, j, tick)`.
    pub swaps: Vec<(usize, usize, u64)>,
    /// Overtaking v2 (harness): set by the caller before each tick, whether car i is braking.
    pub braking_now: Vec<bool>,
    /// Where each swap began: `(station of car i, either car braking)` per pair.
    cand_at: Vec<(f64, bool)>,
    /// The counted overtakes with where they began: `(i, j, start tick, s, braking)`.
    pub located: Vec<(usize, usize, u64, f64, bool)>,
}

impl OvertakeDetector {
    pub fn new(n: usize) -> Self {
        OvertakeDetector {
            n,
            committed: vec![0; n * n],
            candidate: vec![None; n * n],
            count: 0,
            swaps: Vec::new(),
            braking_now: vec![false; n],
            cand_at: vec![(0.0, false); n * n],
            located: Vec::new(),
        }
    }

    /// The most counted overtakes of one pair within [`PING_PONG_WINDOW_TICKS`].
    pub fn max_pair_swaps_in_window(&self) -> u32 {
        let mut best = 0;
        for &(i, j, t) in &self.swaps {
            let n = self
                .swaps
                .iter()
                .filter(|&&(a, b, u)| a == i && b == j && u >= t && u - t < PING_PONG_WINDOW_TICKS)
                .count() as u32;
            best = best.max(n);
        }
        best
    }

    /// One tick: `laps[i]`, `s[i]` the car's confirmed laps and station, `excluded[i]` whether it
    /// is off limits, in REJOIN, under a blue flag or in the start phase.
    pub fn tick(&mut self, tick: u64, track: &Track, laps: &[u32], s: &[f64], excluded: &[bool]) {
        for i in 0..self.n {
            for j in (i + 1)..self.n {
                let k = i * self.n + j;
                let d = track.signed_delta_s(s[i], s[j]);
                if d.abs() > OVERTAKE_RANGE_M {
                    self.committed[k] = 0;
                    self.candidate[k] = None;
                    continue;
                }
                if laps[i] != laps[j] {
                    self.candidate[k] = None;
                    continue;
                }
                let order: i8 = if d > 0.0 { 1 } else { -1 };
                let ex = excluded[i] || excluded[j];
                if self.committed[k] == 0 || self.committed[k] == order {
                    self.committed[k] = order;
                    self.candidate[k] = None;
                    continue;
                }
                match self.candidate[k] {
                    Some((o, _, _)) if o == order => {}
                    _ => {
                        self.candidate[k] = Some((order, tick, ex));
                        let b = self.braking_now.get(i).copied().unwrap_or(false)
                            || self.braking_now.get(j).copied().unwrap_or(false);
                        self.cand_at[k] = (s[i], b);
                    }
                }
                if let Some((o, since, ex0)) = self.candidate[k] {
                    if tick - since >= OVERTAKE_PERSIST_TICKS {
                        if !ex && !ex0 {
                            self.count += 1;
                            self.swaps.push((i, j, tick));
                            let (at, b) = self.cand_at[k];
                            self.located.push((i, j, since, at, b));
                        }
                        self.committed[k] = o;
                        self.candidate[k] = None;
                    }
                }
            }
        }
    }
}

/// Clopper-Pearson 95 % interval for `k` successes in `n` trials (information only).
pub fn clopper_pearson_95(k: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let lower = if k == 0 {
        0.0
    } else {
        beta_quantile(0.025, k as f64, (n - k + 1) as f64)
    };
    let upper = if k == n {
        1.0
    } else {
        beta_quantile(0.975, (k + 1) as f64, (n - k) as f64)
    };
    (lower, upper)
}

/// Garwood 95 % interval for a Poisson count `k` over `exposure` (the rate interval).
pub fn garwood_95(k: u64, exposure: f64) -> (f64, f64) {
    let lower = if k == 0 {
        0.0
    } else {
        0.5 * chi2_quantile(0.025, 2.0 * k as f64)
    };
    let upper = 0.5 * chi2_quantile(0.975, 2.0 * (k + 1) as f64);
    (lower / exposure, upper / exposure)
}

/// Regularised incomplete beta `I_x(a, b)` (continued fraction, Numerical Recipes).
fn inc_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let ln_front = ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.dln() + b * (1.0 - x).dln();
    let front = ln_front.dexp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_cf(x, a, b) / a
    } else {
        1.0 - front * beta_cf(1.0 - x, b, a) / b
    }
}

fn beta_cf(x: f64, a: f64, b: f64) -> f64 {
    const TINY: f64 = 1.0e-300;
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < TINY {
        d = TINY;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..400 {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1.0e-14 {
            break;
        }
    }
    h
}

fn ln_gamma(x: f64) -> f64 {
    const G: [f64; 6] = [
        76.18009172947146,
        -86.50532032941677,
        24.01409824083091,
        -1.231739572450155,
        0.1208650973866179e-2,
        -0.5395239384953e-5,
    ];
    let mut y = x;
    let tmp = x + 5.5;
    let tmp = tmp - (x + 0.5) * tmp.dln();
    let mut ser = 1.000000000190015;
    for g in G {
        y += 1.0;
        ser += g / y;
    }
    -tmp + (2.5066282746310005 * ser / x).dln()
}

/// The `p` quantile of Beta(a, b) by bisection.
fn beta_quantile(p: f64, a: f64, b: f64) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if inc_beta(mid, a, b) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Regularised lower incomplete gamma `P(a, x)` (series / continued fraction).
fn inc_gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let (mut sum, mut term, mut ap) = (1.0 / a, 1.0 / a, a);
        for _ in 0..1000 {
            ap += 1.0;
            term *= x / ap;
            sum += term;
            if term.abs() < sum.abs() * 1.0e-15 {
                break;
            }
        }
        sum * (-x + a * x.dln() - ln_gamma(a)).dexp()
    } else {
        const TINY: f64 = 1.0e-300;
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / TINY;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..1000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < TINY {
                d = TINY;
            }
            c = b + an / c;
            if c.abs() < TINY {
                c = TINY;
            }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1.0e-15 {
                break;
            }
        }
        1.0 - (-x + a * x.dln() - ln_gamma(a)).dexp() * h
    }
}

/// The `p` quantile of the chi-square distribution with `k` degrees of freedom (bisection).
fn chi2_quantile(p: f64, k: f64) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 10.0 * k + 100.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if inc_gamma_p(0.5 * k, 0.5 * mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(_: usize) -> (f64, bool) {
        (0.0, false)
    }

    #[test]
    fn contact_runs_merge_within_one_second_and_split_beyond() {
        let mut t = IncidentTracker::new(2);
        let c = |engaged| ContactTick {
            a: 0,
            b: 1,
            engaged,
            excluded: false,
            pair_following: false,
        };
        let off = [false, false];
        // Two runs 30 ticks apart: one incident.
        for tick in 10..20 {
            t.tick(tick, &[c(None)], &off, &mut quiet);
        }
        for tick in 50..55 {
            t.tick(tick, &[c(Some((1, 3)))], &off, &mut quiet);
        }
        // A third run 200 ticks later: a second incident.
        for tick in 255..258 {
            t.tick(tick, &[c(None)], &off, &mut quiet);
        }
        let r = t.finish(1000);
        assert_eq!(r.incidents.len(), 2);
        assert_eq!((r.incidents[0].start, r.incidents[0].last), (10, 54));
        assert_eq!(r.incidents[0].engaged, Some((1, 3)));
        assert!(r.incidents[1].engaged.is_none());
        assert_eq!(r.pair_counts(), (1, 1, 0));
        assert_eq!(r.non_pair_outside_excluded(), 1);
        assert_eq!(r.episodes_with_incident(), 1);
        // 59 ticks apart merge, 60 apart do not (the gap is the ticks without contact).
        let mut t = IncidentTracker::new(2);
        t.tick(0, &[c(None)], &off, &mut quiet);
        t.tick(60, &[c(None)], &off, &mut quiet);
        t.tick(121, &[c(None)], &off, &mut quiet);
        let r = t.finish(200);
        assert_eq!(
            r.incidents.len(),
            2,
            "59 ticks without contact merge, 60 do not"
        );
        assert_eq!((r.incidents[0].start, r.incidents[0].last), (0, 60));
    }

    /// GT Amendment 1: a contact between an engagement pair (`pair_following`, e.g. in Pressure,
    /// where there is no attack episode) is a pair incident, judged under the incident bands, and
    /// not a non-pair contact; the same contact without the flag is a non-pair contact. One
    /// flagged tick marks the whole incident.
    #[test]
    fn pair_following_contacts_are_pair_incidents_and_not_non_pair() {
        let c = |pair_following| ContactTick {
            a: 0,
            b: 1,
            engaged: None,
            excluded: false,
            pair_following,
        };
        let off = [false, false];
        let mut t = IncidentTracker::new(2);
        for tick in 0..5 {
            t.tick(tick, &[c(true)], &off, &mut quiet);
        }
        let r = t.finish(1000);
        assert_eq!(r.incidents.len(), 1);
        assert!(r.incidents[0].is_pair() && r.incidents[0].engaged.is_none());
        assert_eq!(r.pair_counts(), (1, 1, 0), "a minor pair incident");
        assert_eq!(r.non_pair_outside_excluded(), 0);
        // The negative: the same contact between cars that are not a pair stays a non-pair contact.
        let mut t = IncidentTracker::new(2);
        for tick in 0..5 {
            t.tick(tick, &[c(false)], &off, &mut quiet);
        }
        let r = t.finish(1000);
        assert!(!r.incidents[0].is_pair());
        assert_eq!(r.pair_counts(), (0, 0, 0));
        assert_eq!(r.non_pair_outside_excluded(), 1);
        // A flagged tick inside a run of unflagged ones makes the incident a pair incident.
        let mut t = IncidentTracker::new(2);
        t.tick(0, &[c(false)], &off, &mut quiet);
        t.tick(1, &[c(true)], &off, &mut quiet);
        t.tick(2, &[c(false)], &off, &mut quiet);
        let r = t.finish(1000);
        assert_eq!(r.incidents.len(), 1);
        assert!(r.incidents[0].is_pair());
        assert_eq!(r.non_pair_outside_excluded(), 0);
        // A major pair incident (heading error beyond 60 degrees) is counted as a major pair one.
        let mut t = IncidentTracker::new(2);
        t.tick(0, &[c(true)], &off, &mut quiet);
        let mut spin = |car: usize| (if car == 1 { 61.0_f64.to_radians() } else { 0.0 }, false);
        t.tick(1, &[], &off, &mut spin);
        assert_eq!(t.finish(400).pair_counts(), (1, 0, 1));
    }

    #[test]
    fn major_by_heading_wheel_or_stranding_and_otherwise_minor() {
        let c = ContactTick {
            a: 0,
            b: 1,
            engaged: Some((0, 1)),
            excluded: false,
            pair_following: false,
        };
        let run = |flags: &mut dyn FnMut(usize) -> (f64, bool), off_len: u64| {
            let mut t = IncidentTracker::new(2);
            t.tick(0, &[c], &[false, false], flags);
            for tick in 1..400 {
                let off = tick < off_len;
                t.tick(tick, &[], &[off, false], flags);
            }
            t.finish(400).pair_counts()
        };
        assert_eq!(run(&mut quiet, 0), (1, 1, 0), "minor");
        // Heading error of 61 degrees within the 5 s window: major; 59 degrees: minor.
        let mut spin = |car: usize| (if car == 1 { 61.0_f64.to_radians() } else { 0.0 }, false);
        assert_eq!(run(&mut spin, 0), (1, 0, 1));
        let mut ok = |_: usize| (59.0_f64.to_radians(), false);
        assert_eq!(run(&mut ok, 0), (1, 1, 0));
        let mut wheel = |_: usize| (0.0, true);
        assert_eq!(run(&mut wheel, 0), (1, 0, 1));
        // Off limits for 60 s: stranded and major; 59.9 s is not.
        assert_eq!(run(&mut quiet, 399), (1, 1, 0));
        let mut t = IncidentTracker::new(2);
        t.tick(0, &[c], &[false, false], &mut quiet);
        for tick in 1..STRANDED_TICKS + 5 {
            t.tick(tick, &[], &[true, false], &mut quiet);
        }
        let r = t.finish(STRANDED_TICKS + 5);
        assert_eq!(r.stranded.len(), 1);
        assert_eq!(r.pair_counts(), (1, 0, 1));
        // A heading error after the 5 s window does not count.
        let mut t = IncidentTracker::new(2);
        t.tick(0, &[c], &[false, false], &mut quiet);
        let mut late = |_: usize| (2.0, false);
        t.tick(MAJOR_WINDOW_TICKS + 1, &[], &[false, false], &mut late);
        assert_eq!(t.finish(400).pair_counts(), (1, 1, 0));
    }

    #[test]
    fn overtakes_need_ten_seconds_and_ping_pong_is_counted_per_pair() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json");
        let track = sim_track::load_track(path).expect("track");
        let mut d = OvertakeDetector::new(2);
        let mut tick = 0u64;
        fn run_ticks(d: &mut OvertakeDetector, track: &Track, tick: &mut u64, s1: f64, n: u64) {
            for _ in 0..n {
                d.tick(*tick, track, &[1, 1], &[1000.0, s1], &[false, false]);
                *tick += 1;
            }
        }
        // Car 1 behind car 0 for a while, then ahead for 599 ticks (not enough), then back.
        run_ticks(&mut d, &track, &mut tick, 990.0, 10);
        run_ticks(&mut d, &track, &mut tick, 1010.0, 599);
        run_ticks(&mut d, &track, &mut tick, 990.0, 700);
        assert_eq!(d.count, 0, "a swap shorter than 10 s is no overtake");
        run_ticks(&mut d, &track, &mut tick, 1010.0, 601);
        assert_eq!(d.count, 1);
        // Excluded swaps are not counted (car 1 off the limits when the swap begins).
        for _ in 0..700 {
            d.tick(tick, &track, &[1, 1], &[1000.0, 990.0], &[false, true]);
            tick += 1;
        }
        assert_eq!(d.count, 1, "excluded");
        // Swapping back and forth every 11 s counts per pair within two laps.
        for k in 0..4 {
            let s1 = if k % 2 == 0 { 1010.0 } else { 990.0 };
            run_ticks(&mut d, &track, &mut tick, s1, 660);
        }
        assert!(d.max_pair_swaps_in_window() >= 3);
    }

    #[test]
    fn intervals_match_known_values() {
        let (lo, hi) = clopper_pearson_95(1, 10);
        assert!(
            (lo - 0.002_5).abs() < 5e-4 && (hi - 0.445_0).abs() < 1e-3,
            "{lo} {hi}"
        );
        let (lo, hi) = clopper_pearson_95(0, 10);
        assert_eq!(lo, 0.0);
        assert!((hi - 0.308).abs() < 1e-3, "{hi}");
        let (lo, hi) = garwood_95(4, 1.0);
        assert!(
            (lo - 1.0898).abs() < 1e-3 && (hi - 10.2416).abs() < 1e-3,
            "{lo} {hi}"
        );
        let (lo, hi) = garwood_95(0, 3.0);
        assert_eq!(lo, 0.0);
        assert!((hi - 3.689 / 3.0).abs() < 1e-3, "{hi}");
    }
}
