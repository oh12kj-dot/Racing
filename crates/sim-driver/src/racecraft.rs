//! Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md`): one place where the driver compares the
//! lateral options it has among other cars.
//!
//! Every six ticks the driver looks at the cars around it and asks one question for at most
//! seven options: "at the same station a few seconds ahead, how early am I there?". An option is
//! a path it can really steer (a quintic from its present offset, slope and bend to a constant
//! offset), the cars on that path are followed, and the answer is reduced by the time spent too
//! close beside somebody and by the cost of changing. The option is then kept until the car is
//! passed, clearly loses, or a higher owner takes the lateral.
//!
//! It reads only the driver's own delayed view (ADR-0009), draws no random number while driving
//! and asks for a lateral offset only; pedals and steering stay with the Planner and Controller.

use crate::lateral::{LateralPath, SettlingPath};
use crate::perception::PerceivedCar;
use crate::planner::offset_transition_length;
use crate::r5b::R5b;
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::Rng;
use sim_track::Track;

/// Ticks between two comparisons of one driver (10 Hz, staggered by the car id).
pub(crate) const EVAL_TICKS: u64 = 6;
/// Below this speed the lateral options are not compared [m/s].
const MIN_SPEED_MPS: f64 = 8.0;
/// Cars this far ahead matter: the distance covered in this time ...
const FRONT_TIME_S: f64 = 5.0;
/// ... but no more than this [m].
const FRONT_MAX_M: f64 = 150.0;
/// Cars behind matter within this distance [m] ...
const REAR_MIN_M: f64 = 20.0;
/// ... or this time plus two car lengths.
const REAR_TIME_S: f64 = 0.6;
/// Step of the comparison [s].
const DT: f64 = 0.25;
/// Shortest and longest comparison [s].
const T_MIN_S: f64 = 4.0;
const T_MAX_S: f64 = 8.0;
/// Steps simulated for the slowest option.
const STEPS: usize = 40;
/// Spacing of the station table [m].
const GRID_M: f64 = 8.0;
/// Stations of the table (covers 8 s at 100 m/s and the cars behind).
const GRID_N: usize = 110;
/// How far behind the ego the table starts [m].
const GRID_BACK_M: f64 = 48.0;
/// Bodies side by side closer than this follow each other [m].
const IN_LANE_SLACK_M: f64 = 0.15;
/// Following distance of the comparison: a fixed part [m] and a time [s].
const FOLLOW_GAP_M: f64 = 1.5;
const FOLLOW_TIME_S: f64 = 0.35;
/// Braking used to get there, and the most a car can brake [m/s^2].
const FOLLOW_DECEL: f64 = 6.0;
/// Running into a car within this time makes the present path worse by this much [s].
const PRESSED_S: f64 = 2.0;
const HIT_COST_S: f64 = 3.0;
const BRAKE_MAX: f64 = 12.0;
/// Lateral room asked beside a car being passed, over the side clearance [m].
const PASS_ROOM_M: f64 = 0.1;
/// How long the measured lateral motion of a car is continued [s].
const DRIFT_S: f64 = 0.5;
/// Largest acceleration used to bring a delayed car up to the present [m/s^2].
const EXTRAPOLATE_MAX: f64 = 6.0;
/// How fast the acceleration of a car may grow from what is seen [m/s^3].
const ACCEL_RAMP: f64 = 4.0;
/// A losing option is dropped after this many comparisons in a row (0.3 s).
const LOSE_EVALS: u8 = 3;
/// The path may ask at most this share of the tyres' lateral limit (the planner's).
const PATH_UTIL: f64 = 0.95;
/// ... and must not cost more than this share of the speed.
const PATH_SPEED_SHARE: f64 = 0.90;
/// Lengths tried for one path (multiples of the normal transition length).
const SPANS: [f64; 3] = [1.0, 1.25, 1.5];
/// Straightening up from a slope over some length counts as a move of this share of `slope * length`.
const STRAIGHTEN: f64 = 0.5;
/// The shortest path as a share of the normal transition length.
const SHORTEST: f64 = 0.4;
/// The share of the normal length a car hurried by the road can count on.
const HURRIED: f64 = 0.6;
/// A target that moves less than this is still the same move [m].
pub(crate) const SAME_MOVE_M: f64 = 1.0;
/// A target closer than this to the present one is the same target [m].
pub(crate) const RETARGET_M: f64 = 0.1;
/// A path may be clipped by the edge of the road by this much while it moves [m].
const CLIP_M: f64 = 0.3;
/// What a place gained by the common station is worth (counted twice at most) [s].
const PLACE_S: f64 = 0.15;
/// What the line is worth when nobody is left to pass (rubber, the shape of the bend) [s].
const LINE_BONUS_S: f64 = 0.05;
/// An offset must fit the road for as long ahead as a move of this size takes [m] ...
const FIT_MOVE_M: f64 = 4.0;
/// ... a new target for this many times as long, and a held one moves in steps of [m].
const FIT_REACH: f64 = 1.6;
const FIT_STEP_M: f64 = 0.25;
/// Kept free beside the white lines: a car does not hold an offset to the centimetre [m].
const EDGE_KEEP_M: f64 = 0.3;
/// An offset smaller than this [m] is given up once nobody needed room for this long [ticks].
const REST_M: f64 = 0.6;
const REST_TICKS: u64 = 30;
/// A car beside may hold its lane on the road for this long [s] (looked at in steps).
const HOLD_S: f64 = 1.5;
const HOLD_STEPS: usize = 5;
/// The driver's own line: at most this far from the racing line [m], from this long before the
/// braking point [s] to this far after the apex [m].
const LINE_MAX_M: f64 = 0.5;
const LINE_LEAD_S: f64 = 2.0;
const LINE_EXIT_M: f64 = 120.0;
/// Most cars simulated.
const MAX_CARS: usize = 14;

/// Parts of the mechanism (tests measure them one by one).
pub(crate) mod part {
    /// The lateral comparison.
    pub const LATERAL: u32 = 1;
    /// A slow but racing car is not a breakdown.
    pub const RUNNING: u32 = 2;
    /// The preferred line.
    pub const LINE: u32 = 4;
    /// The safety limit knows that the brakes weaken as the car slows.
    pub const BRAKES: u32 = 8;
    /// Everything.
    pub const ALL: u32 = u32::MAX;
}

/// A smooth path from the present `(offset, slope, bend)` to the constant offset `y` over `h` [m].
pub(crate) fn steer_path(s: f64, q: (f64, f64, f64), y: f64, h: f64) -> Option<SettlingPath> {
    let c = R5b::build_free(q.0, q.1, q.2, y, h)?;
    SettlingPath::new_handoff(s, c)
}

/// What limits a path: the lowest `allowed speed / wanted speed` over its length.
#[allow(clippy::too_many_arguments)]
fn path_speed_share(
    p: &SettlingPath,
    track: &Track,
    trajectory: &Trajectory,
    profile: &SpeedProfile,
    envelope: &PerformanceEnvelope,
    s: f64,
    v: f64,
) -> f64 {
    let path = LateralPath::Settling(*p);
    let mut worst = f64::INFINITY;
    for k in 0..=6 {
        let st = track.wrap_s(s + p.span() * k as f64 / 6.0);
        let kp = path.kappa_path(track, trajectory, st).abs();
        if kp <= trajectory.curvature_at(st).abs() {
            continue;
        }
        let want = v.min(profile.v_at(st)).max(1.0);
        let cap = (PATH_UTIL * envelope.max_lat_accel(want, 0.0, 1.0, 1.0) / kp).sqrt();
        worst = worst.min(cap / want);
    }
    worst
}

/// What may make a path shorter than the normal transition length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Reach {
    /// The road closes in on the present offset after this distance [m].
    pub within: Option<f64>,
    /// A path in progress has this much left and its target moves only a little: it still ends
    /// where it did, or a target that creeps would never be reached [m].
    pub remaining: Option<f64>,
}

/// The path the Planner would really start now for the offset `y`: the normal transition length,
/// or up to 1.5 times it if the tyres need that; shorter if `reach` asks for it and the tyres
/// allow it. `forced` always returns the gentlest one (an
/// interruption cannot be refused), otherwise a path that costs more than a tenth of the speed is
/// `None`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_steer(
    track: &Track,
    trajectory: &Trajectory,
    profile: &SpeedProfile,
    envelope: &PerformanceEnvelope,
    s: f64,
    q: (f64, f64, f64),
    y: f64,
    v: f64,
    reaction_time: f64,
    reach: Reach,
    forced: bool,
) -> Option<SettlingPath> {
    // A path that already moves sideways needs the length to straighten up as well.
    let plain = offset_transition_length(y - q.0, v, reaction_time, envelope);
    let turn = (y - q.0).abs().max(STRAIGHTEN * q.1.abs() * plain);
    let base = offset_transition_length(turn, v, reaction_time, envelope);
    let mut best: Option<(f64, SettlingPath)> = None;
    let extra: &[f64] = if forced { &[2.0, 3.0] } else { &[] };
    let least = SHORTEST * plain;
    let mut short = [f64::INFINITY; 5];
    if let Some(r) = reach.remaining {
        short[0] = r.max(least);
    }
    if let Some(w) = reach.within {
        for (n, m) in [1.0, 1.25, 1.5, 1.75].iter().enumerate() {
            short[n + 1] = (w * m).max(least);
        }
    }
    short.sort_by(f64::total_cmp);
    let lengths = (short.into_iter().filter(|h| *h < base))
        .chain(SPANS.iter().chain(extra).map(|m| base * m));
    for h in lengths {
        let Some(p) = steer_path(s, q, y, h) else {
            continue;
        };
        let share = path_speed_share(&p, track, trajectory, profile, envelope, s, v);
        if share >= PATH_SPEED_SHARE {
            return Some(p);
        }
        if best.is_none_or(|(b, _)| share > b) {
            best = Some((share, p));
        }
    }
    if !forced {
        return None;
    }
    // Nothing reaches the target within the tyres: straighten up first.
    let h = base;
    let level = steer_path(s, q, q.0 + 0.4 * h * q.1, h);
    match (best, level) {
        (Some((b, p)), Some(l)) => {
            let share = path_speed_share(&l, track, trajectory, profile, envelope, s, v);
            Some(if share > b { l } else { p })
        }
        (Some((_, p)), None) => Some(p),
        (None, l) => l,
    }
}

/// Why the driver is where it is (telemetry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Option_ {
    /// Back to (or on) the preferred line.
    Line,
    /// Beside the car that limits the speed.
    Beside,
    /// Beside the car ahead of that one.
    BesideNext,
}

/// Counters of one driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RacecraftCounters {
    /// Comparisons made.
    pub evals: u32,
    /// Changes chosen: line, beside, beside the next car.
    pub chosen: [u32; 3],
    /// Options refused: off the road, beyond the tyres, into another car.
    pub refused: [u32; 3],
    /// Commitments ended: passed, losing.
    pub ended: [u32; 2],
    /// Ticks holding an offset.
    pub held_ticks: u32,
}

#[derive(Clone, Copy, Debug)]
struct Commit {
    y: f64,
    kind: Option_,
    /// The car this option goes round and the side (`+1` left of it).
    rival: Option<(u32, f64)>,
    losing: u8,
}

/// What the comparison reads: the driver's own delayed view and its own plan.
pub(crate) struct RacecraftInput<'a> {
    pub tick: u64,
    pub id: u32,
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    pub corridor: &'a Corridor,
    pub profile: &'a SpeedProfile,
    pub envelope: &'a PerformanceEnvelope,
    pub s: f64,
    pub v: f64,
    pub half_length: f64,
    pub half_width: f64,
    pub reaction_time: f64,
    /// Age of the view [s].
    pub delay: f64,
    /// The driver's own share of the reference speed in a corner.
    pub own_scale: f64,
    /// Weight of the time spent close to a car, and the cost of a change [s].
    pub risk_weight: f64,
    pub change_cost: f64,
    pub lateral: Option<LateralPath>,
    pub cars: &'a [PerceivedCar],
    /// `(id, deceleration)` as the driver sees it.
    pub decel: &'a dyn Fn(u32) -> f64,
    /// Keep what was chosen without comparing (a flag, a broken-down car, a lost view).
    pub frozen: bool,
    /// A higher owner has the lateral (or it is no racing situation).
    pub blocked: bool,
}

/// The answer of one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct RacecraftOutput {
    /// Cars are close enough: the old start-lane rules do not run.
    pub active: bool,
    /// The offset from the racing line to hold (`None`: whatever the lower owners ask).
    pub target: Option<f64>,
}

#[derive(Clone, Copy)]
struct Sim {
    x: f64,
    v: f64,
    q: f64,
    hl: f64,
    hw: f64,
    pace: f64,
    /// Acceleration as seen, not below zero [m/s^2].
    a: f64,
    id: u32,
}

/// The road ahead, tabulated once per comparison.
struct Road {
    /// Stations an offset must fit ahead of the car [grid steps].
    window: usize,
    t: Vec<f64>,
    v: Vec<f64>,
    k: Vec<f64>,
    lo: Vec<f64>,
    hi: Vec<f64>,
    /// `lo` and `hi` over the window ahead of each station.
    fit_lo: Vec<f64>,
    fit_hi: Vec<f64>,
}

impl Road {
    fn new(i: &RacecraftInput<'_>, count: usize) -> Road {
        let mut r = Road {
            window: (fit_length(i) / GRID_M).ceil() as usize,
            t: Vec::with_capacity(GRID_N),
            v: Vec::with_capacity(GRID_N),
            k: Vec::with_capacity(GRID_N),
            lo: Vec::with_capacity(GRID_N),
            hi: Vec::with_capacity(GRID_N),
            fit_lo: Vec::with_capacity(GRID_N),
            fit_hi: Vec::with_capacity(GRID_N),
        };
        for n in 0..count {
            let s = i.track.wrap_s(i.s - GRID_BACK_M + n as f64 * GRID_M);
            let t = i.trajectory.t_at(s);
            // Inside the white lines; the kerbs are left for the line itself.
            let (lo, hi) = i.corridor.white_bounds(s);
            r.t.push(t);
            r.v.push(i.profile.v_at(s));
            r.k.push(i.trajectory.curvature_at(s));
            // The line itself always counts as inside.
            r.lo.push((lo + EDGE_KEEP_M - t).min(0.0));
            r.hi.push((hi - EDGE_KEEP_M - t).max(0.0));
        }
        for n in 0..count {
            let m = (n + r.window + 1).min(count - 1);
            let lo = r.lo[n..=m].iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let hi = r.hi[n..=m].iter().copied().fold(f64::INFINITY, f64::min);
            r.fit_lo.push(lo);
            r.fit_hi.push(hi);
        }
        r
    }
    fn at(table: &[f64], x: f64) -> f64 {
        let u = ((x + GRID_BACK_M) / GRID_M).clamp(0.0, (table.len() - 1) as f64 - 1e-9);
        let n = u as usize;
        let f = u - n as f64;
        table[n] + f * (table[n + 1] - table[n])
    }
    /// The offset nearest to `q` that has room on the road from `x` on, for `reach` windows: a
    /// car leaves an offset the road closes in on before it gets there, not at the edge. `left`
    /// and `right` are the widths kept free there for the cars on that side. Where the line
    /// crosses from one edge to the other the two sides cannot both be served at once: the
    /// nearer stations come first.
    fn fit(&self, x: f64, reach: f64, q: f64, left: f64, right: f64) -> f64 {
        let last = self.lo.len() - 1;
        let n = (((x + GRID_BACK_M) / GRID_M).max(0.0) as usize).min(last);
        if left == 0.0 && right == 0.0 && reach == 1.0 {
            return q.clamp(self.fit_lo[n], self.fit_hi[n]);
        }
        let m = (n + (self.window as f64 * reach) as usize + 1).min(last);
        let (mut a, mut b) = (f64::NEG_INFINITY, f64::INFINITY);
        for k in n..=m {
            let (mut lo, mut hi) = (self.lo[k] + right, self.hi[k] - left);
            if lo > hi {
                // Too narrow for everybody: share what there is.
                let mid = self.lo[k] + (self.hi[k] - self.lo[k]) * right / (left + right);
                (lo, hi) = (mid, mid);
            }
            if a.max(lo) > b.min(hi) {
                break;
            }
            (a, b) = (a.max(lo), b.min(hi));
        }
        q.clamp(a, b)
    }
    /// Distance after which the road has no room for the offset `q` any more [m].
    fn leave_within(&self, q: f64) -> Option<f64> {
        let n = (GRID_BACK_M / GRID_M) as usize;
        let m = (n + self.window + 1).min(self.lo.len() - 1);
        (n..=m)
            .find(|&k| q < self.lo[k] - RETARGET_M || q > self.hi[k] + RETARGET_M)
            .map(|k| (k - n) as f64 * GRID_M)
    }
    /// Whether a car can hold its side among neighbours from `x` on: where the road closes in on
    /// one side and then on the other, there must be length enough to move over in between.
    fn holds(&self, i: &RacecraftInput<'_>, x: f64, left: f64, right: f64) -> bool {
        if left == 0.0 && right == 0.0 {
            return true;
        }
        let last = self.lo.len() - 1;
        let n = (((x + GRID_BACK_M) / GRID_M).max(0.0) as usize).min(last);
        let m = (n + self.window + 1).min(last);
        for k in n + 1..=m {
            let (lo, hi) = (self.lo[k] + right, self.hi[k] - left);
            // The nearest earlier station that asks for the other side.
            for j in (n..k).rev() {
                let move_m = (lo - (self.hi[j] - left)).max(self.lo[j] + right - hi);
                if move_m > FIT_STEP_M {
                    let room = (k - j) as f64 * GRID_M;
                    let whole =
                        offset_transition_length(move_m, i.v, i.reaction_time, i.envelope);
                    // A path the road presses into is as short as the tyres allow.
                    if room < HURRIED * whole {
                        return false;
                    }
                    break;
                }
            }
        }
        true
    }
    fn clip(&self, x: f64, q: f64) -> f64 {
        let (lo, hi) = (Self::at(&self.lo, x), Self::at(&self.hi, x));
        if lo > hi {
            0.5 * (lo + hi)
        } else {
            q.clamp(lo, hi)
        }
    }
}

/// How one option turned out.
#[derive(Clone, Copy, Debug)]
struct Outcome {
    /// Time to the common station [s].
    time: f64,
    /// Time spent too close to others [s].
    risk: f64,
    /// Cars ahead now that are behind at the common station.
    gained: u32,
    /// When the body would run into a car ahead [s].
    hit: Option<f64>,
    /// The car that held the ego up first.
    limiter: Option<u32>,
    refused: Option<usize>,
}

/// The lateral decision of one driver.
#[derive(Clone, Debug)]
pub(crate) struct Racecraft {
    parts: u32,
    commit: Option<Commit>,
    active: bool,
    /// Corner pace of each car as seen (share of the reference speed), by id.
    pace: Vec<f64>,
    /// Acceleration on a straight at 0, 10, ... 100 m/s and the lateral limit there.
    accel: [f64; 11],
    grip: [f64; 11],
    accel_tick: Option<u64>,
    zones: Option<Vec<(f64, f64)>>,
    /// The driver's own line in a heavy braking zone: at the braking point, turning in and coming
    /// out, as offsets from the racing line [m].
    line: [f64; 3],
    prev_v: Option<f64>,
    /// The last tick in which a car beside needed room.
    room_tick: u64,
    /// The road closes in on the present offset after this distance [m].
    within: Option<f64>,
    own_accel: f64,
    pub counters: RacecraftCounters,
}

impl Default for Racecraft {
    fn default() -> Self {
        Racecraft {
            parts: 0,
            commit: None,
            active: false,
            pace: Vec::new(),
            accel: [0.0; 11],
            grip: [0.0; 11],
            accel_tick: None,
            zones: None,
            line: [0.0; 3],
            prev_v: None,
            room_tick: 0,
            within: None,
            own_accel: 0.0,
            counters: RacecraftCounters::default(),
        }
    }
}

impl Racecraft {
    pub(crate) fn set_parts(&mut self, parts: u32) {
        self.parts = parts;
        if parts == 0 {
            self.commit = None;
            self.active = false;
        }
    }

    /// The driver's own line (contract 3.6): drawn once when the driver is made, from its own
    /// stream; the less exact the driver, the further from the racing line.
    pub(crate) fn set_line(&mut self, cornering_skill: f64, mut rng: Rng) {
        let most = LINE_MAX_M * (1.0 - 0.7 * cornering_skill.clamp(0.0, 1.0));
        self.line = [0; 3].map(|_| rng.range_f64(-most, most));
    }

    /// The offset of the driver's own line at the present station.
    fn home(&self, i: &RacecraftInput<'_>) -> f64 {
        if !self.on(part::LINE) {
            return 0.0;
        }
        let ahead = |s: f64| i.track.signed_delta_s(i.track.wrap_s(i.s), s);
        // Between the white lines (or on the racing line, where that touches a kerb).
        let inside = |q: f64| {
            (0..=3).fold(q, |q, n| {
                let s = i.track.wrap_s(i.s + 20.0 * f64::from(n));
                let ((lo, hi), t) = (i.corridor.white_bounds(s), i.trajectory.t_at(s));
                q.clamp((lo + EDGE_KEEP_M - t).min(0.0), (hi - EDGE_KEEP_M - t).max(0.0))
            })
        };
        for &(start, apex) in self.zones.iter().flatten() {
            let (to_start, to_apex) = (ahead(start), ahead(apex));
            if to_apex > 0.0 && to_start <= 0.0 {
                return inside(self.line[1]);
            }
            if to_start > 0.0 && to_start < LINE_LEAD_S * i.v {
                return inside(self.line[0]);
            }
            if to_apex <= 0.0 && -to_apex < LINE_EXIT_M {
                return inside(self.line[2]);
            }
        }
        0.0
    }

    pub(crate) fn within(&self) -> Option<f64> {
        self.within
    }

    pub(crate) fn on(&self, part: u32) -> bool {
        self.parts & part != 0
    }

    fn table(t: &[f64; 11], v: f64) -> f64 {
        let u = (v / 10.0).clamp(0.0, 10.0 - 1e-9);
        let n = u as usize;
        t[n] + (u - n as f64) * (t[n + 1] - t[n])
    }

    /// Acceleration available at speed `v` in a bend `k`.
    fn drive(&self, v: f64, k: f64) -> f64 {
        let used = k.abs() * v * v / Self::table(&self.grip, v).max(1.0);
        Self::table(&self.accel, v) * (1.0 - (used * used).min(1.0)).sqrt()
    }

    /// One tick. Without a car near the driver, or with the part off, it does nothing at all.
    pub(crate) fn step(&mut self, i: &RacecraftInput<'_>) -> RacecraftOutput {
        self.learn(i);
        let front = (FRONT_TIME_S * i.v).min(FRONT_MAX_M);
        let rear = REAR_MIN_M.max(REAR_TIME_S * i.v + 4.0 * i.half_length);
        let near = i
            .cars
            .iter()
            .any(|c| (c.ds > 0.0 && c.ds <= front) || (c.ds <= 0.0 && -c.ds <= rear));
        self.active = near && !i.blocked && i.v >= MIN_SPEED_MPS;
        if !self.active {
            self.commit = None;
            return RacecraftOutput::default();
        }
        if !i.frozen && (i.tick + u64::from(i.id)).is_multiple_of(EVAL_TICKS) {
            self.compare(i);
        }
        // The driver's own line, when it holds no offset for a rival.
        let home = self.home(i);
        if let Some(c) = &mut self.commit {
            // Nobody to go round or to leave room for: a small rest is not worth holding.
            if c.rival.is_none() && c.y.abs() < REST_M && i.tick > self.room_tick + REST_TICKS {
                c.kind = Option_::Line;
            }
        }
        match &mut self.commit {
            Some(c) if c.kind == Option_::Line => c.y = home,
            None if home != 0.0 && !i.frozen => {
                self.commit = Some(Commit {
                    y: home,
                    kind: Option_::Line,
                    rival: None,
                    losing: 0,
                });
            }
            _ => {}
        }
        // Back on the line for good: nothing to ask for.
        if self.commit.is_some_and(|c| {
            c.y == 0.0
                && i.lateral
                    .is_none_or(|p| p.target() == 0.0 && p.is_complete(i.track, i.s))
        }) {
            self.commit = None;
        }
        if self.commit.is_some() {
            self.counters.held_ticks += 1;
        }
        RacecraftOutput {
            active: true,
            target: self.commit.map(|c| c.y),
        }
    }

    /// Watch how fast the others go through the bends, and how the ego's own speed changes.
    fn learn(&mut self, i: &RacecraftInput<'_>) {
        let a = self.prev_v.map_or(0.0, |p| (i.v - p) / crate::SIM_DT);
        self.prev_v = Some(i.v);
        self.own_accel += (a - self.own_accel) * 0.15;
        for c in i.cars {
            let n = c.id as usize;
            if self.pace.len() <= n {
                self.pace.resize(n + 1, i.own_scale);
            }
            if c.ds.abs() > FRONT_MAX_M {
                continue;
            }
            let s = i.track.wrap_s(i.s + c.ds);
            let v_ref = i.profile.v_at(s).max(1.0);
            // Only where the bend, not the engine, sets the speed.
            if i.trajectory.curvature_at(s).abs() * v_ref * v_ref > 8.0 {
                let share = (c.s_dot / v_ref).clamp(0.5, 1.05);
                self.pace[n] += (share - self.pace[n]) * (crate::SIM_DT / 1.5);
            }
        }
        if self.accel_tick.is_none_or(|t| i.tick >= t + 600) {
            self.accel_tick = Some(i.tick);
            for n in 0..11 {
                let v = n as f64 * 10.0;
                self.accel[n] = i.envelope.drive_accel(v, 0.0, 1.0, 0.0).max(0.0);
                self.grip[n] = i.envelope.max_lat_accel(v, 0.0, 1.0, 1.0);
            }
        }
        if self.zones.is_none() {
            self.zones = Some(
                crate::dive_limits::heavy_braking_zones(i.track, i.profile)
                    .iter()
                    .map(|z| (z.start, z.apex))
                    .collect(),
            );
        }
    }

    /// The other cars from now on: each holds its offset and its own pace, and follows the car
    /// ahead of it in the same lane. `out[k][n]` is `(x, v)` of car `n` at `k DT`.
    fn others(&self, i: &RacecraftInput<'_>, road: &Road) -> (Vec<Sim>, Vec<Vec<(f64, f64)>>) {
        let near = (T_MAX_S * i.v).min(FRONT_MAX_M);
        let mut cars: Vec<Sim> = i
            .cars
            .iter()
            .filter(|c| c.ds <= near && c.ds >= -GRID_BACK_M + 4.0)
            .map(|c| {
                let a = (-(i.decel)(c.id)).clamp(-EXTRAPOLATE_MAX, EXTRAPOLATE_MAX);
                let own = self.own_accel.clamp(-EXTRAPOLATE_MAX, EXTRAPOLATE_MAX);
                let d = i.delay;
                let x = c.ds + (c.s_dot - i.v) * d + 0.5 * (a - own) * d * d;
                let slope = Road::at(&road.t, x + 4.0) - Road::at(&road.t, x - 4.0);
                // Motion across the line, not across the road.
                let across = c.t_dot - c.s_dot * slope / 8.0;
                let moving = if across.abs() > 0.3 { across } else { 0.0 };
                Sim {
                    x,
                    v: (c.s_dot + a * d).max(0.0),
                    q: c.t - Road::at(&road.t, c.ds) + moving * DRIFT_S,
                    hl: c.half_length,
                    hw: c.half_width,
                    pace: self.pace.get(c.id as usize).copied().unwrap_or(1.0),
                    a: a.max(0.0),
                    id: c.id,
                }
            })
            .collect();
        cars.sort_by(|a, b| a.x.abs().total_cmp(&b.x.abs()).then(a.id.cmp(&b.id)));
        cars.truncate(MAX_CARS);
        cars.sort_by(|a, b| b.x.total_cmp(&a.x).then(a.id.cmp(&b.id)));
        // The car each one follows.
        let lead: Vec<Option<usize>> = (0..cars.len())
            .map(|n| {
                (0..n).rev().find(|&m| {
                    (cars[m].q - cars[n].q).abs() < cars[m].hw + cars[n].hw + IN_LANE_SLACK_M
                })
            })
            .collect();
        let mut out = vec![cars.iter().map(|c| (c.x, c.v)).collect::<Vec<_>>()];
        for k in 0..STEPS {
            let prev = &out[k];
            let mut next = Vec::with_capacity(cars.len());
            for (n, c) in cars.iter().enumerate() {
                let (x, v) = prev[n];
                // A car that does not gain speed now is not expected to at once.
                let a = self
                    .drive(v, Road::at(&road.k, x))
                    .min(c.a + ACCEL_RAMP * (k as f64 + 1.0) * DT);
                let mut w = (c.pace * Road::at(&road.v, x)).min(v + a * DT);
                if let Some(m) = lead[n] {
                    w = w.min(follow_speed(prev[m].0 - x - cars[m].hl - c.hl, prev[m].1));
                }
                let w = w.max(v - BRAKE_MAX * DT).max(0.0);
                next.push((x + 0.5 * (v.min(w + 3.0) + w) * DT, w));
            }
            out.push(next);
        }
        (cars, out)
    }

    /// Drive the ego along `path` among the others until the station `goal` [m ahead].
    #[allow(clippy::too_many_arguments)]
    fn drive_option(
        &self,
        i: &RacecraftInput<'_>,
        road: &Road,
        cars: &[Sim],
        motion: &[Vec<(f64, f64)>],
        path: Option<&LateralPath>,
        goal: f64,
        check: bool,
        spare: (f64, f64),
    ) -> Outcome {
        let (mut x, mut v) = (0.0, i.v);
        let mut o = Outcome {
            time: f64::NAN,
            risk: 0.0,
            gained: 0,
            hit: None,
            limiter: None,
            refused: None,
        };
        let span = path.map_or(0.0, LateralPath::span);
        let moving = check.then_some(span);
        let laned = matches!(path, Some(LateralPath::Lane(_)));
        let clear = crate::interaction::SIDE_CLEARANCE_M;
        for k in 0..STEPS {
            let raw = path.map_or(0.0, |p| p.dt(i.track, i.track.wrap_s(i.s + x)));
            let in_move = moving.is_some_and(|m| x < m);
            let q = if in_move || laned {
                road.clip(x, raw)
            } else {
                road.fit(x, 1.0, raw, spare.0, spare.1)
            };
            if in_move && (q - raw).abs() > CLIP_M {
                o.refused = Some(0);
                return o;
            }
            let k_line = Road::at(&road.k, x);
            let v_line = Road::at(&road.v, x);
            let mut w = i.own_scale * v_line;
            let k_path = path.map_or(k_line, |p| {
                p.kappa_path(i.track, i.trajectory, i.track.wrap_s(i.s + x))
            });
            if k_path.abs() > k_line.abs() {
                w = w.min((PATH_UTIL * Self::table(&self.grip, v_line) / k_path.abs()).sqrt());
            }
            // Speed along the line's stations: the inside is shorter, the outside longer.
            let shape = (1.0 - k_line * q).max(0.5);
            w = w.min(v + self.drive(v, k_path) * DT);
            let (mut left, mut right) = (false, false);
            for (n, c) in cars.iter().enumerate() {
                let (cx, cv) = motion[k][n];
                let dx = cx - x;
                let reach = i.half_length + c.hl;
                let side = road.clip(cx, c.q) - q;
                let room = side.abs() - i.half_width - c.hw;
                if dx > 0.0 && dx < reach && room < 0.0 && o.hit.is_none() {
                    o.hit = Some(k as f64 * DT);
                    if check {
                        o.refused = Some(2);
                        return o;
                    }
                }
                if dx > 0.0 && room < IN_LANE_SLACK_M && dx - reach > -0.5 {
                    let f = follow_speed(dx - reach, cv);
                    if f < w {
                        w = f;
                        if o.limiter.is_none() && f < i.own_scale * v_line - 0.5 {
                            o.limiter = Some(c.id);
                        }
                    }
                    continue;
                }
                // Moving in front of or into somebody.
                let ahead_of = 1.0 + 0.5 * (cv - v).max(0.0);
                if in_move && room < IN_LANE_SLACK_M && dx <= 0.0 && -dx < reach + ahead_of {
                    o.refused = Some(2);
                    return o;
                }
                if dx.abs() < reach + 1.0 && room < clear {
                    o.risk += DT * (1.0 - room.max(0.0) / clear);
                }
                if dx.abs() < reach && room < 1.2 {
                    left |= side > 0.0;
                    right |= side <= 0.0;
                }
            }
            left |= q > Road::at(&road.hi, x) - 0.3;
            right |= q < Road::at(&road.lo, x) + 0.3;
            if left && right {
                o.risk += DT;
            }
            let w = w.max(v - BRAKE_MAX * DT).max(0.0);
            let dx = 0.5 * (v.min(w + 3.0) + w) * DT / shape;
            if x + dx >= goal {
                let f = (goal - x) / dx.max(1e-6);
                o.time = (k as f64 + f) * DT;
                let end = |n: usize| motion[k][n].0 + f * (motion[k + 1][n].0 - motion[k][n].0);
                o.gained = (0..cars.len())
                    .filter(|&n| motion[0][n].0 > 0.0 && end(n) < goal)
                    .count() as u32;
                return o;
            }
            x += dx;
            v = w;
        }
        o.time = STEPS as f64 * DT + (goal - x) / v.max(5.0);
        o
    }

    /// The offset the driver really asks for: the chosen one (or the line) with room for every car
    /// beside it. The room is judged against the racing line, where both cars will be a moment
    /// later, and never pushes the car off the road ahead: there the other one has to give way.
    /// `room` are the track-local bounds of the room obligation at the present station.
    pub(crate) fn beside(
        &mut self,
        i: &RacecraftInput<'_>,
        ego: &crate::interaction::EgoBody,
        t: f64,
        room: (f64, f64),
        wanted: Option<f64>,
    ) -> Option<f64> {
        use crate::interaction::{
            SIDE_CLEARANCE_M, SIDE_KEEP_OUT_LONG_MARGIN_M, SIDE_LOOK_CLOSING_MPS, T_SIDE_LOOK_S,
        };
        use crate::traffic_gate::projected_half_extents;
        let (hl, hw) = projected_half_extents(ego.half_length, ego.half_width, ego.yaw_rel);
        let near: Vec<(&PerceivedCar, f64)> = i
            .cars
            .iter()
            .filter_map(|c| {
                let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let keep = hl + cl + SIDE_KEEP_OUT_LONG_MARGIN_M;
                let closing = i.v - c.s_dot;
                // The ego comes alongside, or the other one does.
                let towards = if c.ds > 0.0 { closing } else { -closing };
                let coming = towards > SIDE_LOOK_CLOSING_MPS
                    && c.ds.abs() < keep + towards * T_SIDE_LOOK_S
                    && (t - c.t).abs() >= hw + cw;
                (c.ds.abs() < keep || coming).then_some((c, hw + cw + SIDE_CLEARANCE_M))
            })
            .collect();
        if near.is_empty() && room.0 == f64::NEG_INFINITY && room.1 == f64::INFINITY {
            return wanted;
        }
        let window = (fit_length(i) * FIT_REACH + 2.0 * GRID_BACK_M) / GRID_M;
        let road = Road::new(i, (window as usize + 2).min(GRID_N));
        self.within = road.leave_within(i.lateral.map_or(0.0, |p| p.dt(i.track, i.s)));
        let line = Road::at(&road.t, 0.0);
        let (mut lo, mut hi) = (room.0 - line, room.1 - line);
        // The width the cars on each side need at the edges ahead.
        let stack = |sign: f64| {
            let mut side: Vec<(f64, f64)> = near
                .iter()
                .filter(|(c, _)| (c.t - t) * sign > 0.0)
                .map(|(c, need)| ((c.t - t) * sign, *need))
                .collect();
            side.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut width, mut at) = (0.0, f64::NEG_INFINITY);
            for (d, need) in side {
                if d - at > 1.5 {
                    width += need;
                    at = d;
                }
            }
            width
        };
        let (left, right) = (stack(1.0), stack(-1.0));
        for (c, need) in near {
            // The other car may follow the line or hold its lane on the road; where the line
            // crosses the road the two differ, so there is room for both.
            let q = c.t - Road::at(&road.t, c.ds);
            let (mut q_lo, mut q_hi) = (q, q);
            for k in 1..=HOLD_STEPS {
                let tau = HOLD_S * k as f64 / HOLD_STEPS as f64;
                let x = c.ds + c.s_dot.max(0.0) * tau;
                let held = c.t + c.t_dot * tau.min(DRIFT_S) - Road::at(&road.t, x);
                let held = road.fit(x, 1.0, held, 0.0, 0.0);
                q_lo = q_lo.min(held);
                q_hi = q_hi.max(held);
            }
            if t >= c.t {
                lo = lo.max(q_hi + need);
            } else {
                hi = hi.min(q_lo - need);
            }
        }
        let going = match i.lateral {
            Some(p @ LateralPath::Lane(_)) if wanted.is_none() => p.dt(i.track, i.s),
            _ => wanted.unwrap_or(0.0),
        };
        let q = if lo > hi {
            0.5 * (lo + hi)
        } else {
            going.clamp(lo, hi)
        };
        let q = road.fit(0.0, 1.0, q, left, right);
        if (q - going).abs() < RETARGET_M {
            return wanted;
        }
        self.room_tick = i.tick;
        if self.commit.is_none() {
            // Room was needed: from here on the way back to the line is a choice as well.
            self.commit = Some(Commit {
                y: q,
                kind: Option_::Beside,
                rival: None,
                losing: 0,
            });
        }
        Some(q)
    }

    /// Compare the options and change the commitment if one is worth it.
    fn compare(&mut self, i: &RacecraftInput<'_>) {
        self.counters.evals += 1;
        let road = Road::new(i, GRID_N);
        let (cars, motion) = self.others(i, &road);
        // The common station: 4 s on, or the end of the next heavy braking zone (at most 8 s).
        let free = |t_end: f64| {
            let (mut x, mut v, mut t) = (0.0, i.v, 0.0);
            while t < t_end {
                v = (i.own_scale * Road::at(&road.v, x))
                    .min(v + self.drive(v, Road::at(&road.k, x)) * DT);
                x += v * DT;
                t += DT;
            }
            x
        };
        let zone = self
            .zones
            .iter()
            .flatten()
            .map(|&(_, apex)| {
                i.track
                    .signed_delta_s(i.track.wrap_s(i.s), apex)
                    .rem_euclid(i.track.length())
            })
            .fold(f64::INFINITY, f64::min);
        let (near, far) = (free(T_MIN_S), free(T_MAX_S));
        let goal = if zone > near && zone <= far { zone } else { near }.max(20.0);

        let current = self.commit;
        let q_now = i.lateral.map_or((0.0, 0.0, 0.0), |p| {
            let s = i.track.wrap_s(i.s);
            (p.dt(i.track, s), p.dt1(i.track, s), p.dt2(i.track, s))
        });
        self.within = road.leave_within(q_now.0);
        // The offset held for a rival leaves the rival its width, exactly like a new option.
        let spare = current
            .and_then(|c| c.rival)
            .map_or((0.0, 0.0), |r| spare_width(i, r));
        let keep = self.drive_option(
            i,
            &road,
            &cars,
            &motion,
            i.lateral.as_ref(),
            goal,
            false,
            spare,
        );
        // The way ahead leads into a car (it slows, or the path comes back to its lane): the
        // present offset is an option as well, and waiting is not.
        let pressed = keep.hit.is_some_and(|t| t <= PRESSED_S);
        let place = |o: &Outcome| PLACE_S * f64::from(o.gained.min(2));
        let keep_score = -keep.time + place(&keep)
            - i.risk_weight * keep.risk
            - if pressed { HIT_COST_S } else { 0.0 };

        // The commitment ends once the rival is behind.
        let passed = current.and_then(|c| c.rival).is_some_and(|(id, _)| {
            i.cars
                .iter()
                .find(|c| c.id == id)
                .is_none_or(|c| c.ds < -(c.half_length + i.half_length + 1.0))
        });
        // The road closes in on the offset: move in before it does.
        if let Some(c) = &mut self.commit {
            let (l, r) = c
                .rival
                .map_or((0.0, 0.0), |r| spare_width(i, r));
            let (l, r) = if road.holds(i, 0.0, l, r) {
                (l, r)
            } else {
                (0.0, 0.0)
            };
            if (road.fit(0.0, 1.0, c.y, l, r) - c.y).abs() > FIT_STEP_M {
                c.y = road.fit(0.0, FIT_REACH, c.y, l, r);
            }
        }
        if passed {
            if let Some(c) = &mut self.commit {
                c.rival = None;
                c.losing = 0;
                self.counters.ended[0] += 1;
            }
        }

        // (offset, kind, rival)
        let mut options: Vec<(f64, Option_, Option<(u32, f64)>)> = Vec::new();
        let home = self.home(i);
        let on_line = q_now == (0.0, 0.0, 0.0) && i.lateral.is_none_or(|p| p.target() == 0.0);
        let going_to = i.lateral.map_or(0.0, |p| p.target());
        let laned = matches!(i.lateral, Some(LateralPath::Lane(_)));
        if !on_line && (laned || (going_to - home).abs() > RETARGET_M) {
            options.push((home, Option_::Line, None));
        }
        if let Some(n) = keep
            .limiter
            .and_then(|id| cars.iter().position(|c| c.id == id))
        {
            let mut add = |c: &Sim, kind: Option_| {
                let room = i.half_width + c.hw + crate::interaction::SIDE_CLEARANCE_M + PASS_ROOM_M;
                for side in [1.0, -1.0] {
                    options.push((c.q + side * room, kind, Some((c.id, side))));
                }
            };
            add(&cars[n], Option_::Beside);
            let next = (0..n).rev().find(|&m| {
                (cars[m].q - cars[n].q).abs() < cars[m].hw + cars[n].hw + IN_LANE_SLACK_M
                    && cars[m].x - cars[n].x < 40.0
            });
            if let Some(m) = next {
                add(&cars[m], Option_::BesideNext);
            }
        }
        if pressed {
            options.push((q_now.0, Option_::Beside, None));
        }
        let holding = self.commit.is_some_and(|c| c.rival.is_some());
        let mut best: Option<(f64, f64, Option_, Option<(u32, f64)>)> = None;
        for (y, kind, rival) in options {
            if !laned && (y - going_to).abs() < 0.3 {
                continue;
            }
            // An offset the road has no room for ends beside nobody.
            let spare = rival.map_or((0.0, 0.0), |r| spare_width(i, r));
            let y_fit = road.fit(0.0, FIT_REACH, y, spare.0, spare.1);
            if (y_fit - y).abs() > CLIP_M || !road.holds(i, 0.0, spare.0, spare.1) {
                self.counters.refused[0] += 1;
                continue;
            }
            let y = y_fit;
            let Some(p) = plan_steer(
                i.track,
                i.trajectory,
                i.profile,
                i.envelope,
                i.track.wrap_s(i.s),
                q_now,
                y,
                i.v,
                i.reaction_time,
                Reach::default(),
                false,
            ) else {
                self.counters.refused[1] += 1;
                continue;
            };
            let path = LateralPath::Settling(p);
            let o = self.drive_option(i, &road, &cars, &motion, Some(&path), goal, true, spare);
            if let Some(r) = o.refused {
                self.counters.refused[r] += 1;
                continue;
            }
            // Nobody left to pass: the line itself is worth going back to.
            let cost = if kind == Option_::Line && !laned && !holding {
                -LINE_BONUS_S
            } else {
                i.change_cost
            };
            let score = -o.time + place(&o) - i.risk_weight * o.risk - cost;
            if best.is_none_or(|(b, ..)| score > b) {
                best = Some((score, y, kind, rival));
            }
        }
        let Some((score, y, kind, rival)) = best else {
            self.follow_rival(i, &road, &cars);
            return;
        };
        let gain = score - keep_score;
        let take = if holding {
            // Twice the cost, three comparisons in a row.
            let losing = gain > i.change_cost;
            let c = self.commit.as_mut().expect("holding");
            c.losing = if losing { c.losing + 1 } else { 0 };
            c.losing >= LOSE_EVALS || (losing && pressed)
        } else {
            gain > 0.0
        };
        if take {
            if holding {
                self.counters.ended[1] += 1;
            }
            self.counters.chosen[kind as usize] += 1;
            self.commit = Some(Commit {
                y,
                kind,
                rival,
                losing: 0,
            });
        } else {
            self.follow_rival(i, &road, &cars);
        }
    }

    /// The rival comes closer to the chosen side: move with it (never towards it).
    fn follow_rival(&mut self, i: &RacecraftInput<'_>, road: &Road, cars: &[Sim]) {
        let Some(c) = &mut self.commit else { return };
        let Some((id, side)) = c.rival else { return };
        let Some(r) = cars.iter().find(|r| r.id == id) else {
            return;
        };
        if c.kind == Option_::Line {
            return;
        }
        let room = i.half_width + r.hw + crate::interaction::SIDE_CLEARANCE_M + PASS_ROOM_M;
        let (left, right) = spare_width(i, (id, side));
        let y = road.fit(0.0, FIT_REACH, r.q + side * room, left, right);
        if (y - c.y) * side > 0.3 {
            c.y = y;
        }
    }
}

/// The width to leave at the road's `(left, right)` edge for a rival the ego goes round on `side`.
fn spare_width(i: &RacecraftInput<'_>, (id, side): (u32, f64)) -> (f64, f64) {
    let Some(c) = i.cars.iter().find(|c| c.id == id) else {
        return (0.0, 0.0);
    };
    let need = i.half_width + c.half_width + crate::interaction::SIDE_CLEARANCE_M;
    if side > 0.0 {
        (0.0, need)
    } else {
        (need, 0.0)
    }
}

/// How far ahead an offset must have room: a car that has to leave it needs that long [m].
fn fit_length(i: &RacecraftInput<'_>) -> f64 {
    (offset_transition_length(FIT_MOVE_M, i.v, i.reaction_time, i.envelope) + 10.0 + i.v * i.delay)
        .clamp(40.0, 240.0)
}

/// The speed from which the following distance of the comparison is still reached by braking.
fn follow_speed(gap: f64, lead: f64) -> f64 {
    let room = gap - FOLLOW_GAP_M - FOLLOW_TIME_S * lead;
    if room > 0.0 {
        lead + (2.0 * FOLLOW_DECEL * room).sqrt()
    } else {
        (lead + room).max(0.0)
    }
}

/// The cost of a change [s]: small for a driver who is good at passing and in traffic.
pub(crate) fn change_cost(overtaking: f64, racecraft: f64) -> f64 {
    0.30 - 0.20 * (0.5 * (overtaking + racecraft)).clamp(0.0, 1.0)
}

/// The weight of a second spent close to another car.
pub(crate) fn risk_weight(aggression: f64, risk_tolerance: f64) -> f64 {
    0.60 - 0.40 * (0.5 * (aggression + risk_tolerance)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_vehicle::VehicleParams;

    struct Bench {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        profile: SpeedProfile,
        envelope: PerformanceEnvelope,
    }

    fn bench() -> Bench {
        let track = sim_track::load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        Bench {
            track,
            corridor,
            trajectory,
            profile,
            envelope,
        }
    }

    /// Station on the straight where the options are compared [m].
    const S: f64 = 300.0;

    impl Bench {
        fn input<'a>(
            &'a self,
            tick: u64,
            v: f64,
            cars: &'a [PerceivedCar],
            decel: &'a dyn Fn(u32) -> f64,
        ) -> RacecraftInput<'a> {
            RacecraftInput {
                tick,
                id: 0,
                track: &self.track,
                trajectory: &self.trajectory,
                corridor: &self.corridor,
                profile: &self.profile,
                envelope: &self.envelope,
                s: S,
                v,
                half_length: 2.3,
                half_width: 1.0,
                reaction_time: 0.2,
                delay: 0.1,
                own_scale: 0.97,
                risk_weight: 0.4,
                change_cost: 0.2,
                lateral: None,
                cars,
                decel,
                frozen: false,
                blocked: false,
            }
        }
        fn car(&self, id: u32, ds: f64, q: f64, v: f64) -> PerceivedCar {
            PerceivedCar {
                id,
                ds,
                t: self.trajectory.t_at(self.track.wrap_s(S + ds)) + q,
                s_dot: v,
                t_dot: 0.0,
                yaw_rel: 0.0,
                half_length: 2.3,
                half_width: 1.0,
            }
        }
    }

    fn on(parts: u32) -> Racecraft {
        let mut r = Racecraft::default();
        r.set_parts(parts);
        r
    }

    #[test]
    fn a_slower_car_ahead_is_gone_round_on_the_side_that_is_free() {
        let b = bench();
        let slow = b.car(1, 45.0, 0.0, 30.0);
        let level = |_: u32| 0.0;
        let choose = |cars: &[PerceivedCar], v: f64| {
            on(part::LATERAL).step(&b.input(0, v, cars, &level))
        };
        let y = choose(&[slow], 45.0).target.expect("a way round");
        assert!(y.abs() > 2.0, "beside, not behind: {y}");
        // The same car as fast as the ego: following costs nothing, so nothing changes.
        let same = b.car(1, 60.0, 0.0, 45.0);
        assert_eq!(choose(&[same], 45.0).target, None);
        // A car already in that lane sends the ego to the other side or keeps it behind.
        let wall = [slow, b.car(2, 1.0, y, 45.0)];
        let other = choose(&wall, 45.0).target;
        assert!(other.is_none_or(|q| q * y < 0.0), "into car 2: {other:?}");
        // Alone, or with everybody far away, it does nothing.
        assert_eq!(choose(&[], 45.0), RacecraftOutput::default());
        assert!(!choose(&[b.car(1, 170.0, 0.0, 30.0)], 45.0).active);
    }

    #[test]
    fn a_choice_is_kept_until_the_car_is_passed() {
        let b = bench();
        let level = |_: u32| 0.0;
        let mut r = on(part::LATERAL);
        let y = r
            .step(&b.input(0, 45.0, &[b.car(1, 45.0, 0.0, 30.0)], &level))
            .target
            .expect("a way round");
        // The gain is gone (the car speeds up): two comparisons do not change the choice.
        for n in 1..3 {
            let cars = [b.car(1, 45.0, 0.0, 44.0)];
            let q = r.step(&b.input(n * EVAL_TICKS, 45.0, &cars, &level)).target;
            assert!(q.is_some_and(|q| (q - y).abs() < 0.5), "{y} -> {q:?}");
        }
        // Frozen (a flag, a stopped car): no comparison, the offset stays.
        let cars = [b.car(1, 45.0, 0.0, 30.0)];
        let mut i = b.input(3 * EVAL_TICKS, 45.0, &cars, &level);
        i.frozen = true;
        let evals = r.counters.evals;
        assert!(r.step(&i).target.is_some());
        assert_eq!(r.counters.evals, evals);
        // A higher owner takes the lateral: the choice is over.
        i.blocked = true;
        assert_eq!(r.step(&i), RacecraftOutput::default());
    }

    #[test]
    fn a_path_starts_from_the_present_offset_slope_and_bend() {
        let b = bench();
        let first = steer_path(S, (0.0, 0.0, 0.0), 3.0, 120.0).unwrap();
        let s = b.track.wrap_s(S + 50.0);
        let p = LateralPath::Settling(first);
        let q = (p.dt(&b.track, s), p.dt1(&b.track, s), p.dt2(&b.track, s));
        assert!(q.1 > 0.01, "in the middle of the move: {q:?}");
        // Turned round in the middle, away from a car: no jump in offset, slope or bend.
        let next = plan_steer(
            &b.track, &b.trajectory, &b.profile, &b.envelope, s, q, -1.0, 45.0, 0.2,
            Reach::default(), true,
        )
        .unwrap();
        let n = LateralPath::Settling(next);
        assert!((n.dt(&b.track, s) - q.0).abs() < 1e-9);
        assert!((n.dt1(&b.track, s) - q.1).abs() < 1e-9);
        assert!((n.dt2(&b.track, s) - q.2).abs() < 1e-9);
        let end = b.track.wrap_s(s + n.span() + 1.0);
        assert!((n.dt(&b.track, end) - n.target()).abs() < 1e-9);
        assert!(n.target() < q.0, "it goes the way it was asked to");
    }

    #[test]
    fn room_is_kept_beside_a_car_without_leaving_the_road() {
        let b = bench();
        let level = |_: u32| 0.0;
        // The line is in the middle of the road here.
        let s = 2250.0;
        let t = b.trajectory.t_at(s);
        for side in [1.0, -1.0] {
            // Another car close to the ego's door.
            let mut car = b.car(1, 0.5, 0.0, 45.0);
            car.t = t + side * 2.2;
            let cars = [car];
            let mut i = b.input(1, 45.0, &cars, &level);
            i.s = s;
            let mut r = on(part::LATERAL);
            r.step(&i);
            let ego = crate::interaction::EgoBody {
                half_length: 2.3,
                half_width: 1.0,
                yaw_rel: 0.0,
            };
            let q = r
                .beside(&i, &ego, t, (f64::NEG_INFINITY, f64::INFINITY), None)
                .expect("moves over");
            // A clearance with the wrong sign would close in on the other car.
            assert!(q * side < 0.0, "towards the car: {q} for side {side}");
            let (lo, hi) = b.corridor.white_bounds(s);
            assert!((lo..=hi).contains(&(t + q)), "off the road: {q}");
        }
    }

    #[test]
    fn the_own_line_is_small_and_belongs_to_the_driver() {
        let draw = |skill: f64, seed: u64| {
            let mut r = Racecraft::default();
            r.set_line(skill, Rng::from_seed(seed).derive("line_pref"));
            r.line
        };
        let size = |skill: f64| {
            (0..200)
                .flat_map(|n| draw(skill, n))
                .fold(0.0_f64, |m, q| m.max(q.abs()))
        };
        assert!(size(0.0) <= LINE_MAX_M && size(1.0) < 0.5 * size(0.0));
        assert_eq!(draw(0.5, 7), draw(0.5, 7));
        assert_ne!(draw(0.5, 7), draw(0.5, 8));
    }
}
