//! Racecraft v2 (`docs/driving/DESIGN-CONTRACT.md`): one place where the driver compares the
//! lateral options it has among other cars.
//!
//! Every six ticks the driver looks at the cars around it and asks one question for at most
//! seven options: "at the same station a few seconds ahead, how early am I there?". An option is
//! a path it can really steer to a share of the road ([`crate::share`]), the cars on that path are
//! followed, and the answer is reduced by the time spent too close beside somebody and by the cost
//! of changing. The option is then kept until the car is passed, clearly loses, or a higher owner
//! takes the lateral. Beside another car the driver always leaves it its width.
//!
//! It reads only the driver's own delayed view (ADR-0009), draws no random number while driving
//! and asks for a lateral offset only; pedals and steering stay with the Planner and Controller.

use crate::lateral::{LateralPath, SettlingPath};
use crate::perception::PerceivedCar;
use crate::planner::offset_transition_length;
use crate::r5b::R5b;
use crate::share::{self, SharePath, ShareState, Widths};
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
/// ... and the least gap held by a driver who is closer than that now [m].
const FOLLOW_LEAST_M: f64 = 0.5;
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
/// One that comes over towards the ego's lane is taken to go on this long [s].
const COMES_OVER_S: f64 = 1.0;
/// The ego's motion across its own path is seen over this time [s].
const OFF_SEEN_S: f64 = 0.1;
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
/// A target closer than this to the present one is the same target [m].
pub(crate) const RETARGET_M: f64 = 0.1;
/// What a place gained by the common station is worth (counted twice at most) [s].
const PLACE_S: f64 = 0.15;
/// What the line is worth when nobody is left to pass (rubber, the shape of the bend) [s].
const LINE_BONUS_S: f64 = 0.05;
/// Going round somebody begins if the ego gets beside him by the common station or this long after
/// it, and goes on while this holds [s].
const BEGINS_S: f64 = 1.5;
const GOES_ON_S: f64 = 4.0;
/// A path may leave the band kept from the edges by this much on the way [m].
const OUT_M: f64 = 0.15;
/// Bodies side by side come no closer than this on the way, or the car behind gives way [m].
const PASSING_GAP_M: f64 = 0.3;
/// ... by going one of these much slower than the other one [m/s], slowing at this rate [m/s^2]:
/// the least that keeps the bodies apart. Dropping back half a length where the line crosses the
/// road makes it worse, so each is looked at to the end.
const YIELDS_MPS: [f64; 4] = [2.0, 4.0, 6.0, 8.0];
const YIELD_DECEL: f64 = 6.0;
/// ... if that gains at least this much room [m].
const YIELD_GAIN_M: f64 = 0.1;
/// Giving way is a lift; it is braked for if the bodies would touch within this time [s].
const TOUCH_S: f64 = 0.8;
/// How far ahead the room beside a car is watched [s] (in steps).
const WATCH_S: f64 = 2.0;
const WATCH_STEPS: usize = 10;
/// The field is round the car: somebody within this time ahead or behind [s].
const CROWD_AHEAD_S: f64 = 1.0;
const CROWD_BEHIND_S: f64 = 0.5;
/// A car beside is remembered for this long after the overlap [ticks].
const LATCH_TICKS: u64 = 30;
/// Where the line leaves less than this share of the road on a side, nobody goes there.
const SIDE_MIN: f64 = 0.4;
/// An option leaves at most this many car widths free (each with its clearance): a car squeezed to the
/// outside edge cannot turn in as early as the line does and runs wide at speed.
const WIDTHS_MAX: f64 = 2.0;
/// ... and on the straights of the opening lap, where the field is three wide, this many.
const WIDTHS_OPENING: f64 = 3.2;
/// A straight: no bend sharper than this [1/m] for so long ahead [s].
const STRAIGHT_BEND: f64 = 0.002;
const STRAIGHT_S: f64 = 2.5;
/// The driver's own line: at most this far from the racing line [m], from this long before the
/// braking point [s] to this far after the apex [m].
const LINE_MAX_M: f64 = 0.5;
const LINE_LEAD_S: f64 = 2.0;
const LINE_EXIT_M: f64 = 120.0;
/// Covering the inside: looked at this long before the braking point [s], against a car behind
/// within this time and up to as much again for the best defender [s].
const DEFEND_FROM_S: f64 = 4.0;
const DEFEND_SEES_S: f64 = 0.3;
/// The ego goes this much further inside than the car behind [m], which so stays behind its body;
/// a smaller move is not worth it and a larger one comes too late [m].
const COVER_M: f64 = 0.8;
const COVER_MOVE_M: (f64, f64) = (0.4, 2.5);
/// The move is over this long before the braking point [s].
const COVER_DONE_S: f64 = 0.2;
/// What keeping the place is worth, and as much again for the best defender [s].
const COVER_WORTH_S: f64 = 0.2;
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
    /// An offset is held only while it leads past somebody (contract 3.2b, 5).
    pub const PAY: u32 = 16;
    /// Lifts before a limit, and does not brake only to open the gap (contract 3.5, C and D).
    pub const LIFT: u32 = 32;
    /// Attacks are the comparison's alone: the old attack does not start (contract 3.3).
    pub const ATTACK: u32 = 64;
    /// Covers the inside once before a heavy braking zone (contract 3.6).
    pub const DEFEND: u32 = 128;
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
    path: &LateralPath,
    track: &Track,
    trajectory: &Trajectory,
    profile: &SpeedProfile,
    envelope: &PerformanceEnvelope,
    s: f64,
    v: f64,
) -> f64 {
    let mut worst = f64::INFINITY;
    for k in 0..=6 {
        let st = track.wrap_s(s + path.span() * k as f64 / 6.0);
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

/// The path to the constant offset `y` for an owner above that takes over in the middle of a move:
/// the normal transition length, or longer if the tyres need that. It cannot be refused.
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
) -> Option<SettlingPath> {
    // A path that already moves sideways needs the length to straighten up as well.
    let plain = offset_transition_length(y - q.0, v, reaction_time, envelope);
    let turn = (y - q.0).abs().max(STRAIGHTEN * q.1.abs() * plain);
    let base = offset_transition_length(turn, v, reaction_time, envelope);
    let level = q.0 + 0.4 * base * q.1;
    let mut best: Option<(f64, SettlingPath)> = None;
    // Nothing reaches the target within the tyres: straighten up first (the last one).
    for (m, y) in [
        (1.0, y),
        (1.25, y),
        (1.5, y),
        (2.0, y),
        (3.0, y),
        (1.0, level),
    ] {
        let Some(p) = steer_path(s, q, y, base * m) else {
            continue;
        };
        let path = LateralPath::Settling(p);
        let share = path_speed_share(&path, track, trajectory, profile, envelope, s, v);
        if share >= PATH_SPEED_SHARE {
            return Some(p);
        }
        if best.is_none_or(|(b, _)| share > b) {
            best = Some((share, p));
        }
    }
    best.map(|(_, p)| p)
}

/// The road and the car a path is planned for.
#[derive(Clone, Copy)]
pub(crate) struct Ground<'a> {
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    pub corridor: &'a Corridor,
    pub profile: &'a SpeedProfile,
    pub envelope: &'a PerformanceEnvelope,
    pub s: f64,
    pub v: f64,
    pub reaction_time: f64,
}

/// A car beside the ego, as the ego sees it: distance ahead, offset, speed and drift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Neighbour {
    pub ds: f64,
    pub v: f64,
    widths: Widths,
    rest: f64,
    /// Motion across the line [m/s].
    drift: f64,
    /// Both half lengths and both half widths.
    reach: f64,
    wide: f64,
}

impl Neighbour {
    pub(crate) fn new(g: &Ground<'_>, c: &PerceivedCar, ego: (f64, f64)) -> Neighbour {
        let s = g.track.wrap_s(g.s + c.ds);
        let line = |x: f64| g.trajectory.t_at(g.track.wrap_s(s + x));
        let (u, w) = share::place(g.track, g.trajectory, g.corridor, s);
        let (widths, rest) = share::widths_of(c.t - line(0.0), u, w);
        // What the widths already say about the way across.
        let along = |x: f64| {
            let u = share::place(g.track, g.trajectory, g.corridor, g.track.wrap_s(s + x)).0;
            line(x) + share::offset(widths, u)
        };
        let drift = c.t_dot - c.s_dot * (along(4.0) - along(-4.0)) / 8.0;
        Neighbour {
            ds: c.ds,
            v: c.s_dot,
            widths,
            rest,
            drift: if drift.abs() > 0.3 { drift } else { 0.0 },
            reach: ego.0 + c.half_length,
            wide: ego.1 + c.half_width,
        }
    }

    /// Track-local `t` after `tau` [s] if it goes on as it is seen now.
    fn t_at(&self, g: &Ground<'_>, tau: f64) -> f64 {
        let s = g.track.wrap_s(g.s + self.ds + self.v * tau);
        let u = share::place(g.track, g.trajectory, g.corridor, s).0;
        g.trajectory.t_at(s)
            + share::offset(self.widths, u)
            + self.rest
            + self.drift * tau.min(DRIFT_S)
    }

    /// Contract 3.5 E: how far this car will be beside the ego's way `ego_t` (track-local `t` at a
    /// distance ahead) after `tau` [s], and both half widths [m].
    pub(crate) fn beside_path(
        &self,
        g: &Ground<'_>,
        ego_t: impl Fn(f64) -> f64,
        tau: f64,
    ) -> (f64, f64) {
        let at = self.t_at(g, tau) - ego_t(self.ds + self.v * tau);
        // A car that comes over is taken to go on for longer than one that moves away.
        let more = self.drift * (tau.min(COMES_OVER_S) - DRIFT_S).max(0.0);
        let over = (-more * at.signum()).max(0.0);
        (at.signum() * (at.abs() - over).max(0.0), self.wide)
    }

    /// The most the ego may leave free on its other side with this car on the side `side` (`+1`
    /// left), `own` left free on this side and `need` between the two [m].
    fn widest(&self, g: &Ground<'_>, side: f64, own: f64, need: f64) -> f64 {
        [0.0, 0.5, 1.0, 1.5]
            .iter()
            .map(|&tau| {
                let s = g.track.wrap_s(g.s + self.ds + self.v * tau);
                let u = share::place(g.track, g.trajectory, g.corridor, s).0;
                let (here, far) = if side > 0.0 {
                    (u, 1.0 - u)
                } else {
                    (1.0 - u, u)
                };
                let q = side * (self.t_at(g, tau) - g.trajectory.t_at(s));
                (q - need + own * here) / far.max(0.05)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The least the ego may leave free on the side `side` of this car, `other` left free on the
    /// other side: `need` from where the car is seen to go, but no more than what keeps the share
    /// of the road the ego has now at the offset `q` (it does not come closer, it is not pushed).
    fn least(&self, g: &Ground<'_>, side: f64, other: f64, need: f64, q: f64) -> f64 {
        let own = |s: f64, gap: f64| {
            let u = share::place(g.track, g.trajectory, g.corridor, s).0;
            let (here, far) = if side > 0.0 {
                (u, 1.0 - u)
            } else {
                (1.0 - u, u)
            };
            (gap + other * far) / here.max(0.05)
        };
        let most = [0.0, 0.5, 1.0, 1.5]
            .iter()
            .map(|&tau| {
                let s = g.track.wrap_s(g.s + self.ds + self.v * tau);
                own(s, need - side * (self.t_at(g, tau) - g.trajectory.t_at(s)))
            })
            .fold(0.0, f64::max);
        most.min(own(g.s, -side * q)).max(0.0)
    }

    /// The least room between the bodies over the next `time` [s] while they overlap, for an ego
    /// on `path` that is `off` it now and slows to `cap` (`INFINITY`: keeps its speed).
    /// `INFINITY`: no overlap.
    fn room(
        &self,
        g: &Ground<'_>,
        path: Option<&LateralPath>,
        off: Off,
        cap: f64,
        time: f64,
        n: usize,
    ) -> f64 {
        // Distance driven after `tau`.
        let gone = |tau: f64| {
            let lose = (g.v - cap).max(0.0);
            let slowing = tau.min(lose / YIELD_DECEL);
            g.v * tau - 0.5 * YIELD_DECEL * slowing * slowing - lose * (tau - slowing)
        };
        let side = |tau: f64| {
            let s = g.track.wrap_s(g.s + gone(tau));
            let q = path.map_or(0.0, |p| p.dt(g.track, s));
            g.trajectory.t_at(s) + q + off.by - self.t_at(g, tau)
        };
        let now = side(0.0).signum();
        (0..=n)
            .map(|k| time * k as f64 / n.max(1) as f64)
            .filter(|tau| (self.ds + self.v * tau - gone(*tau)).abs() < self.reach + 0.3)
            // Its own motion across the path counts where it brings the two together.
            .map(|tau| side(tau) * now + (off.after(tau) * now).min(0.0) - self.wide)
            .fold(f64::INFINITY, f64::min)
    }
}

/// Where the ego is off its path [m] and how fast that changes [m/s] (`+` left).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Off {
    by: f64,
    rate: f64,
}

impl Off {
    /// How much further off after `tau` [s]: a driver corrects it within [`DRIFT_S`].
    pub(crate) fn after(&self, tau: f64) -> f64 {
        self.rate * tau.min(DRIFT_S)
    }
}

/// The speed `(cap, car)` at which the ego keeps its body clear of the cars beside that are ahead
/// of it, if its own speed does not. One speed for all of them: what clears one car must not lead
/// into the next.
fn give_way(
    g: &Ground<'_>,
    path: Option<&LateralPath>,
    off: Off,
    beside: &[(u32, Neighbour)],
) -> Option<(f64, u32)> {
    let ahead = || beside.iter().filter(|(_, n)| n.ds > 0.0);
    let room = |cap: f64| {
        ahead()
            .map(|(_, n)| n.room(g, path, off, cap, WATCH_S, WATCH_STEPS))
            .fold(f64::INFINITY, f64::min)
    };
    let mut best = (room(f64::INFINITY), None);
    for slower in YIELDS_MPS {
        for (id, n) in ahead() {
            if best.0 >= PASSING_GAP_M {
                return best.1;
            }
            let cap = (n.v - slower).max(0.0);
            let have = room(cap);
            if have > best.0 + YIELD_GAIN_M {
                best = (have, Some((cap, *id)));
            }
        }
    }
    best.1
}

/// The state of the present path in widths of the road. What they cannot represent (a slope, a
/// place beyond the edge) goes into the rest, which fades out over the new path.
pub(crate) fn share_state(g: &Ground<'_>, path: Option<&LateralPath>) -> ShareState {
    match path {
        None => ShareState::default(),
        Some(LateralPath::Share(p)) => p.state(g.track, g.s),
        Some(p) => {
            let (q, q1, q2) = (p.dt(g.track, g.s), p.dt1(g.track, g.s), p.dt2(g.track, g.s));
            let (u, w) = share::place(g.track, g.trajectory, g.corridor, g.track.wrap_s(g.s));
            let ((r, l), _) = share::widths_of(q, u, w);
            // The derivatives of the widths start at zero; the line's own are taken from a path.
            let held = ShareState {
                r: (r, 0.0, 0.0),
                l: (l, 0.0, 0.0),
                e: (0.0, 0.0, 0.0),
            };
            let Some(flat) =
                SharePath::new(g.track, g.trajectory, g.corridor, g.s, held, (r, l), 1.0)
            else {
                return held;
            };
            let have = flat.eval(g.track, g.s);
            ShareState {
                e: (q - have.0, q1 - have.1, q2 - have.2),
                ..held
            }
        }
    }
}

/// The path the Planner starts now for the widths `to`: the normal transition length, or as much
/// longer or shorter as the tyres, the edges of the road and the cars beside ask for. With
/// `forced` the best one there is (a car beside cannot be refused its room), otherwise `None` if
/// it leaves the road or costs more than a tenth of the speed.
pub(crate) fn plan_share(
    g: &Ground<'_>,
    path: Option<&LateralPath>,
    to: Widths,
    beside: &[Neighbour],
    forced: bool,
) -> Option<SharePath> {
    let from = share_state(g, path);
    let long = |d: f64| offset_transition_length(d, g.v, g.reaction_time, g.envelope);
    let mut turn = (to.0 - from.r.0)
        .abs()
        .max((to.1 - from.l.0).abs())
        .max(from.e.0.abs());
    let slope = from.r.1.abs().max(from.l.1.abs()).max(from.e.1.abs());
    turn = turn.max(STRAIGHTEN * slope * long(turn));
    let base = long(turn);
    let spans: &[f64] = if forced {
        &[1.0, 0.75, 0.55, SHORTEST, 1.25, 1.5, 2.0, 3.0]
    } else {
        &SPANS
    };
    let mut best: Option<(f64, SharePath)> = None;
    for m in spans {
        let Some(p) = SharePath::new(g.track, g.trajectory, g.corridor, g.s, from, to, base * m)
        else {
            continue;
        };
        let path = LateralPath::Share(p);
        let share = path_speed_share(
            &path,
            g.track,
            g.trajectory,
            g.profile,
            g.envelope,
            g.s,
            g.v,
        );
        let steps = (p.span() / 4.0).ceil().max(1.0);
        let out = (0..=steps as usize)
            .map(|k| {
                let s = g.track.wrap_s(g.s + p.span() * k as f64 / steps);
                let line = g.trajectory.t_at(s);
                let (lo, hi) = share::bounds(g.corridor, line, s);
                let t = line + p.eval(g.track, s).0;
                (lo - t).max(t - hi).max(0.0)
            })
            // Where the car is now cannot be changed.
            .enumerate()
            .map(|(k, o)| if k == 0 { 0.0 } else { o })
            .fold(0.0, f64::max);
        let time = (p.span() / g.v.max(3.0)).min(4.0);
        let short = beside
            .iter()
            .map(|n| PASSING_GAP_M - n.room(g, Some(&path), Off::default(), f64::INFINITY, time, 8))
            .fold(0.0, f64::max);
        if share >= PATH_SPEED_SHARE && out <= OUT_M && short <= 0.0 {
            return Some(p);
        }
        let bad = 4.0 * (PATH_SPEED_SHARE - share).max(0.0) + out + short;
        if best.is_none_or(|(b, _)| bad < b) {
            best = Some((bad, p));
        }
    }
    best.filter(|_| forced).map(|(_, p)| p)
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
    /// Covering the inside before a braking zone.
    Cover,
}

/// Counters of one driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RacecraftCounters {
    /// Comparisons made.
    pub evals: u32,
    /// Changes chosen: line, beside, beside the next car, covering.
    pub chosen: [u32; 4],
    /// Options refused: off the road, beyond the tyres, into another car.
    pub refused: [u32; 3],
    /// Commitments ended: passed, losing.
    pub ended: [u32; 2],
    /// Ticks holding an offset.
    pub held_ticks: u32,
}

/// What the driver last thought (telemetry; nothing reads it back).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RacecraftTrace {
    /// The present choice: 0 none, 1 line, 2 beside, 3 beside the next car, 4 covering; the car it goes round
    /// (0: none, else id + 1) and the side of it (`+1` left).
    pub kind: u8,
    pub rival: u32,
    pub side: f64,
    /// Widths chosen, and asked for after the room of the cars beside `(right, left)` [m].
    pub chosen: (f64, f64),
    pub asked: (f64, f64),
    /// Last comparison: time to the station and score of going on, time on the line, the best
    /// other option's score and kind (as `kind`), when the present way hits somebody [s].
    pub keep_time: f64,
    pub keep_score: f64,
    pub line_time: f64,
    pub best_score: f64,
    pub best_kind: u8,
    pub hit: f64,
    /// Going on gets beside somebody; cars passed by going on.
    pub meets: bool,
    pub gained: u32,
    /// Options looked at, and refused: road, path, others.
    pub options: u8,
    pub refused: [u8; 3],
    /// Why the last choice began: 1 better, 2 the old one lost, 3 pressed, 4 it did not pay,
    /// 5 the rival is passed.
    pub why: u8,
    /// Cars beside on the right and on the left, the least room to them ahead [m].
    pub beside: (u8, u8),
    pub least_room: f64,
    /// Giving way: speed [m/s] and car (id + 1, 0: not).
    pub give_way: (f64, u32),
    /// The braking the car of the speed limit needs [m/s^2] (-1: the limit itself is braked for).
    pub need: f64,
    /// The observed braking of that car, its expected loss of speed in half a second.
    pub fear: (f64, f64, bool),
    /// The option beside a car that came closest and was dropped because it does not pay: seconds
    /// until it is beside, seconds gained on going on, side of the car, lowest share of the own
    /// speed on the line. All zero: none was dropped.
    pub unpaid: (f64, f64, f64, f64),
    /// Diagnostic: 0 eligible; other values denote the existing cover gate.
    #[cfg(feature = "persona-battle-diagnostics")]
    pub cover_gate: u8,
    /// Best attempted cover option's score, or NaN when not evaluated / refused.
    #[cfg(feature = "persona-battle-diagnostics")]
    pub cover_score: f64,
}

#[derive(Clone, Copy, Debug)]
struct Commit {
    /// The widths of the road left free on the right and on the left [m].
    to: Widths,
    kind: Option_,
    /// The car this option goes round and the side (`+1` left of it).
    rival: Option<(u32, f64)>,
    losing: u8,
    /// Comparisons in a row in which holding on led past nobody.
    idle: u8,
}

/// A car beside the ego: the side it is on (`+1` left) is settled until the overlap is over.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Latch {
    id: u32,
    side: f64,
    until: u64,
    /// The bodies overlap in length.
    beside: bool,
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
    /// Discretionary cost of a legal move around a real rival. None preserves the old comparison.
    pub pass_change_cost: Option<f64>,
    /// `defending_skill`.
    pub defending: f64,
    pub lateral: Option<LateralPath>,
    pub cars: &'a [PerceivedCar],
    /// `(id, deceleration)` as the driver sees it.
    pub decel: &'a dyn Fn(u32) -> f64,
    /// Keep what was chosen without comparing (a flag, a broken-down car, a lost view).
    pub frozen: bool,
    /// A higher owner has the lateral (or it is no racing situation).
    pub blocked: bool,
    /// The opening lap: places are won now, so a driver takes any free lane that is not slower.
    pub opening: bool,
}

/// The answer of one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct RacecraftOutput {
    /// Cars are close enough: the old start-lane rules do not run.
    pub active: bool,
    /// The widths of the road to leave free (`None`: whatever the lower owners ask).
    pub target: Option<Widths>,
}

/// What the driver drives after the room for the cars beside it is taken into account.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Room {
    /// The widths of the road to leave free (`None`: nothing to ask, the present path stays).
    pub target: Option<Widths>,
    /// The cars beside, for the planner.
    pub beside: Vec<Neighbour>,
    /// Give way to this car: `(speed, id)`.
    pub give_way: Option<(f64, u32)>,
    /// ... and the bodies would touch so soon that a lift is not enough.
    pub urgent: bool,
}

#[derive(Clone, Copy)]
struct Sim {
    x: f64,
    v: f64,
    /// Offset from the line now, the widths it stands for and what they do not cover.
    q: f64,
    widths: Widths,
    rest: f64,
    hl: f64,
    hw: f64,
    pace: f64,
    /// Acceleration as seen, not below zero [m/s^2].
    a: f64,
    id: u32,
}

impl Sim {
    /// Its offset from the line at the station `x`.
    fn at(&self, road: &Road, x: f64) -> f64 {
        share::offset(self.widths, Road::at(&road.u, x)) + self.rest
    }
}

/// The road ahead, tabulated once per comparison.
struct Road {
    /// The place of the line on the road (0 right, 1 left).
    u: Vec<f64>,
    t: Vec<f64>,
    v: Vec<f64>,
    k: Vec<f64>,
    lo: Vec<f64>,
    hi: Vec<f64>,
}

impl Road {
    fn new(i: &RacecraftInput<'_>) -> Road {
        let mut r = Road {
            u: Vec::with_capacity(GRID_N),
            t: Vec::with_capacity(GRID_N),
            v: Vec::with_capacity(GRID_N),
            k: Vec::with_capacity(GRID_N),
            lo: Vec::with_capacity(GRID_N),
            hi: Vec::with_capacity(GRID_N),
        };
        // The grid's spacing is the one the smoothing asks for.
        let raw: Vec<f64> = (0..GRID_N + 2 * share::SMOOTH)
            .map(|n| {
                let x = (n as f64 - share::SMOOTH as f64) * GRID_M - GRID_BACK_M;
                share::line_place(i.trajectory, i.corridor, i.track.wrap_s(i.s + x)).0
            })
            .collect();
        for n in 0..GRID_N {
            let s = i.track.wrap_s(i.s - GRID_BACK_M + n as f64 * GRID_M);
            let t = i.trajectory.t_at(s);
            let (lo, hi) = share::bounds(i.corridor, t, s);
            r.u.push(share::smoothed(|m| raw[n + m]));
            r.t.push(t);
            r.v.push(i.profile.v_at(s));
            r.k.push(i.trajectory.curvature_at(s));
            r.lo.push(lo - t);
            r.hi.push(hi - t);
        }
        r
    }
    fn at(table: &[f64], x: f64) -> f64 {
        let u = ((x + GRID_BACK_M) / GRID_M).clamp(0.0, (table.len() - 1) as f64 - 1e-9);
        let n = u as usize;
        let f = u - n as f64;
        table[n] + f * (table[n + 1] - table[n])
    }
    /// The usable width at `x`.
    fn width(&self, x: f64) -> f64 {
        Self::at(&self.hi, x) - Self::at(&self.lo, x)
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
    /// The ego gets beside a car it was not beside.
    meets: bool,
    /// ... or how long it still takes to get there at this rate [s].
    needs: f64,
    /// Lowest speed its bend allows, as a share of the own speed on the line (telemetry).
    share: f64,
    /// The car that held the ego up first.
    limiter: Option<u32>,
    refused: Option<usize>,
}

impl Outcome {
    /// It gets beside a car or past it: the reason to leave the line.
    fn leads_past(&self, within: f64) -> bool {
        self.meets || self.gained > 0 || self.needs <= within
    }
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
    /// The apex of the zone before which the inside was covered: once for each zone.
    covered: Option<f64>,
    /// The driver's own line in a heavy braking zone: at the braking point, turning in and coming
    /// out, as offsets from the racing line [m].
    line: [f64; 3],
    prev_v: Option<f64>,
    /// The cars beside.
    latched: Vec<Latch>,
    /// Somebody overlaps the ego at this tick, whoever owns the lateral.
    beside_now: bool,
    /// The widths asked for last.
    asked: Widths,
    /// Out of the columns of the grid, not everybody beside has taken its share yet.
    leaving: bool,
    own_accel: f64,
    /// Where the ego was off its path at the tick, for [`Racecraft::see_off`].
    off: Off,
    off_tick: Option<u64>,
    pub counters: RacecraftCounters,
    pub trace: RacecraftTrace,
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
            covered: None,
            line: [0.0; 3],
            prev_v: None,
            latched: Vec::new(),
            beside_now: false,
            asked: (0.0, 0.0),
            leaving: false,
            own_accel: 0.0,
            off: Off::default(),
            off_tick: None,
            counters: RacecraftCounters::default(),
            trace: RacecraftTrace::default(),
        }
    }
}

impl Racecraft {
    pub(crate) fn set_parts(&mut self, parts: u32) {
        self.parts = parts;
        if parts == 0 {
            self.commit = None;
            self.active = false;
            self.latched.clear();
        }
    }

    /// The driver's own line (contract 3.6): drawn once when the driver is made, from its own
    /// stream; the less exact the driver, the further from the racing line.
    pub(crate) fn set_line(&mut self, cornering_skill: f64, mut rng: Rng) {
        let most = LINE_MAX_M * (1.0 - 0.7 * cornering_skill.clamp(0.0, 1.0));
        self.line = [0; 3].map(|_| rng.range_f64(-most, most));
    }

    /// The driver's own line at the present station, as widths of the road.
    fn home(&self, i: &RacecraftInput<'_>) -> Widths {
        if !self.on(part::LINE) {
            return (0.0, 0.0);
        }
        let ahead = |s: f64| i.track.signed_delta_s(i.track.wrap_s(i.s), s);
        let widths = |q: f64| (q.max(0.0), (-q).max(0.0));
        for &(start, apex) in self.zones.iter().flatten() {
            let (to_start, to_apex) = (ahead(start), ahead(apex));
            if to_apex > 0.0 && to_start <= 0.0 {
                return widths(self.line[1]);
            }
            if to_start > 0.0 && to_start < LINE_LEAD_S * i.v {
                return widths(self.line[0]);
            }
            if to_apex <= 0.0 && -to_apex < LINE_EXIT_M {
                return widths(self.line[2]);
            }
        }
        (0.0, 0.0)
    }

    /// The road does not bend for so long ahead [s].
    fn straight(&self, i: &RacecraftInput<'_>, time: f64) -> bool {
        (0..=5).all(|n| {
            let s = i.track.wrap_s(i.s + i.v * time * f64::from(n) / 5.0);
            i.track.frame_at(s).curvature.abs() < STRAIGHT_BEND
        })
    }

    /// How many car widths an option may leave free here.
    fn widths_max(&self, i: &RacecraftInput<'_>) -> f64 {
        if i.opening && self.straight(i, STRAIGHT_S) {
            WIDTHS_OPENING
        } else {
            WIDTHS_MAX
        }
    }

    /// A car is beside the ego, as last seen: the room it needs is a duty.
    pub(crate) fn has_beside(&self) -> bool {
        self.beside_now || self.latched.iter().any(|l| l.beside)
    }

    /// The look for a tow may ask for the lateral: the racecraft asks for nothing itself and nobody
    /// is beside (the owner order of contract 3.1).
    pub(crate) fn leaves_lateral(&self, out: &RacecraftOutput) -> bool {
        out.target.is_none() && !self.has_beside()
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
        self.beside_now = i
            .cars
            .iter()
            .any(|c| c.ds.abs() < c.half_length + i.half_length);
        // Past the apex a cover is over, with or without a car near.
        if let Some(apex) = self.covered {
            if i.track.signed_delta_s(i.track.wrap_s(i.s), apex) <= 0.0 {
                self.covered = None;
                if let Some(c) = self.commit.as_mut().filter(|c| c.kind == Option_::Cover) {
                    c.kind = Option_::Line;
                }
            }
        }
        let front = (FRONT_TIME_S * i.v).min(FRONT_MAX_M);
        let rear = REAR_MIN_M.max(REAR_TIME_S * i.v + 4.0 * i.half_length);
        let near = i
            .cars
            .iter()
            .any(|c| (c.ds > 0.0 && c.ds <= front) || (c.ds <= 0.0 && -c.ds <= rear));
        self.active = near && !i.blocked && i.v >= MIN_SPEED_MPS;
        self.trace.kind = 0;
        if !self.active {
            self.commit = None;
            return RacecraftOutput::default();
        }
        if !i.frozen && (i.tick + u64::from(i.id)).is_multiple_of(EVAL_TICKS) {
            self.compare(i);
        }
        // The driver's own line, when it holds no offset for a rival.
        let home = self.home(i);
        let need = 2.0 * i.half_width + crate::interaction::SIDE_CLEARANCE_M + PASS_ROOM_M;
        let narrow = self.widths_max(i) * need;
        match &mut self.commit {
            Some(c) if c.kind == Option_::Line => c.to = home,
            // Out of the wide lane before the bend.
            Some(c) if c.to.0.max(c.to.1) > narrow => {
                c.to = (c.to.0.min(narrow), c.to.1.min(narrow));
            }
            None if home != (0.0, 0.0) && !i.frozen => {
                self.commit = Some(Commit {
                    to: home,
                    kind: Option_::Line,
                    rival: None,
                    losing: 0,
                    idle: 0,
                });
            }
            _ => {}
        }
        // Back on the line for good: nothing to ask for.
        if self.commit.is_some_and(|c| c.to == (0.0, 0.0)) && i.lateral.is_none() {
            self.commit = None;
        }
        if let Some(c) = self.commit {
            self.counters.held_ticks += 1;
            self.trace.kind = c.kind as u8 + 1;
            (self.trace.rival, self.trace.side) = c.rival.map_or((0, 0.0), |(id, s)| (id + 1, s));
            self.trace.chosen = c.to;
        }
        RacecraftOutput {
            active: true,
            target: self.commit.map(|c| c.to),
        }
    }

    /// Where the ego is off its path and how fast it moves across it, seen over [`OFF_SEEN_S`].
    fn see_off(&mut self, i: &RacecraftInput<'_>, t: f64) {
        let s = i.track.wrap_s(i.s);
        let by = t - i.trajectory.t_at(s) - i.lateral.map_or(0.0, |p| p.dt(i.track, s));
        let next = i.tick > 0 && self.off_tick == Some(i.tick - 1);
        self.off.rate = if next {
            let seen = (by - self.off.by) / crate::SIM_DT;
            self.off.rate + (seen - self.off.rate) * crate::SIM_DT / OFF_SEEN_S
        } else {
            0.0
        };
        self.off.by = by;
        self.off_tick = Some(i.tick);
    }

    /// The ego's motion across its path (contract 3.5 E1) at the tick before `tick`; none if
    /// somebody else held the lateral then.
    pub(crate) fn off(&self, tick: u64) -> Off {
        if self.off_tick.is_some_and(|t| t + 1 >= tick) {
            self.off
        } else {
            Off::default()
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

    /// The other cars from now on: each holds its share of the road and its own pace, and follows
    /// the car ahead of it in the same lane. `out[k][n]` is `(x, v)` of car `n` at `k DT`.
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
                let q = c.t - Road::at(&road.t, c.ds) + moving * DRIFT_S;
                let (widths, rest) = share::widths_of(q, Road::at(&road.u, c.ds), road.width(c.ds));
                Sim {
                    x,
                    v: (c.s_dot + a * d).max(0.0),
                    q,
                    widths,
                    rest,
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
                    let reach = cars[m].hl + c.hl;
                    let now = cars[m].x - c.x - reach;
                    w = w.min(follow_speed(prev[m].0 - x - reach, prev[m].1, now));
                }
                let w = w.max(v - BRAKE_MAX * DT).max(0.0);
                next.push((x + 0.5 * (v.min(w + 3.0) + w) * DT, w));
            }
            out.push(next);
        }
        (cars, out)
    }

    /// Drive the ego along `path` among the others until the station `goal` [m ahead]. Once it is
    /// beside a car with the bodies clear, that car is taken to leave its width, as the ego does.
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
    ) -> Outcome {
        let (mut x, mut v) = (0.0, i.v);
        let mut o = Outcome {
            time: f64::NAN,
            risk: 0.0,
            gained: 0,
            hit: None,
            meets: false,
            needs: f64::INFINITY,
            share: 1.0,
            limiter: None,
            refused: None,
        };
        let span = path.map_or(0.0, LateralPath::span);
        let moving = check.then_some(span);
        let clear = crate::interaction::SIDE_CLEARANCE_M;
        let mut beside = [false; MAX_CARS];
        for k in 0..STEPS {
            let q = path.map_or(0.0, |p| p.dt(i.track, i.track.wrap_s(i.s + x)));
            let in_move = moving.is_some_and(|m| x < m);
            let k_line = Road::at(&road.k, x);
            let v_line = Road::at(&road.v, x);
            let mut w = i.own_scale * v_line;
            let k_path = path.map_or(k_line, |p| {
                p.kappa_path(i.track, i.trajectory, i.track.wrap_s(i.s + x))
            });
            if k_path.abs() > k_line.abs() {
                w = w.min((PATH_UTIL * Self::table(&self.grip, v_line) / k_path.abs()).sqrt());
            }
            o.share = o.share.min(w / (i.own_scale * v_line).max(1.0));
            // Speed along the line's stations: the inside is shorter, the outside longer.
            let shape = (1.0 - k_line * q).max(0.5);
            w = w.min(v + self.drive(v, k_path) * DT);
            let (mut left, mut right) = (false, false);
            for (n, c) in cars.iter().enumerate() {
                let (cx, cv) = motion[k][n];
                let dx = cx - x;
                let reach = i.half_length + c.hl;
                let side = c.at(road, cx) - q;
                let mut room = side.abs() - i.half_width - c.hw;
                if dx.abs() >= reach {
                    beside[n] = false;
                } else if room >= 0.0 && !beside[n] {
                    beside[n] = true;
                    o.meets |= k > 0;
                }
                if beside[n] {
                    room = room.max(clear);
                }
                if dx > 0.0 && dx < reach && room < 0.0 && o.hit.is_none() {
                    o.hit = Some(k as f64 * DT);
                    if check {
                        o.refused = Some(2);
                        return o;
                    }
                }
                if dx > 0.0 && room < IN_LANE_SLACK_M && dx - reach > -0.5 {
                    let f = follow_speed(dx - reach, cv, c.x - reach);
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
                o.needs = (0..cars.len())
                    .filter_map(|n| {
                        let reach = i.half_length + cars[n].hl;
                        let (before, after) = (motion[0][n].0 - reach, end(n) - goal - reach);
                        (before > 0.0 && after < before)
                            .then(|| after.max(0.0) / (before - after) * o.time.max(DT))
                    })
                    .fold(f64::INFINITY, f64::min);
                return o;
            }
            x += dx;
            v = w;
        }
        o.time = STEPS as f64 * DT + (goal - x) / v.max(5.0);
        o
    }

    /// The widths really asked for: the chosen ones, and never less than every car beside needs.
    /// This is a duty, not a choice, so it runs at any speed and also while nothing is compared.
    /// `t` is where the ego is, `chosen` what the comparison wants (`None`: nothing).
    pub(crate) fn room(
        &mut self,
        i: &RacecraftInput<'_>,
        ego: &crate::interaction::EgoBody,
        t: f64,
        chosen: Option<Widths>,
    ) -> Room {
        use crate::interaction::{
            SIDE_CLEARANCE_M, SIDE_KEEP_OUT_LONG_MARGIN_M, SIDE_LOOK_CLOSING_MPS, T_SIDE_LOOK_S,
        };
        use crate::traffic_gate::projected_half_extents;
        let (hl, hw) = projected_half_extents(ego.half_length, ego.half_width, ego.yaw_rel);
        self.latched.retain(|l| i.tick <= l.until);
        // (side, distance beside, distance ahead, half length, width needed, too close)
        let mut near: Vec<(f64, f64, f64, f64, f64, bool)> = Vec::new();
        let mut room = Room::default();
        let mut beside = Vec::new();
        self.trace.least_room = f64::INFINITY;
        let g = i.ground();
        self.see_off(i, t);
        let off = self.off;
        for c in i.cars {
            let (cl, cw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let keep = hl + cl + SIDE_KEEP_OUT_LONG_MARGIN_M;
            let closing = i.v - c.s_dot;
            // The ego comes alongside, or the other one does.
            let towards = if c.ds > 0.0 { closing } else { -closing };
            let coming =
                towards > SIDE_LOOK_CLOSING_MPS && c.ds.abs() < keep + towards * T_SIDE_LOOK_S;
            let body = (t - c.t).abs() - hw - cw;
            if c.ds.abs() >= keep && !coming {
                continue;
            }
            let known = self.latched.iter().position(|l| l.id == c.id);
            // Nose to tail is following, not driving side by side.
            if known.is_none() && body < 0.0 && c.ds.abs() >= hl + cl {
                continue;
            }
            let latch = Latch {
                id: c.id,
                side: known.map_or(if c.t > t { 1.0 } else { -1.0 }, |n| self.latched[n].side),
                until: i.tick + LATCH_TICKS,
                beside: c.ds.abs() < hl + cl,
            };
            match known {
                Some(n) => self.latched[n] = latch,
                None => self.latched.push(latch),
            }
            let n = Neighbour::new(&g, c, (hl, hw));
            // The room now, and what is left of it where the line crosses the road.
            let path = i.lateral.as_ref();
            let ahead = n.room(&g, path, off, f64::INFINITY, WATCH_S, WATCH_STEPS);
            self.trace.least_room = self.trace.least_room.min(ahead);
            near.push((
                latch.side,
                (c.t - t) * latch.side,
                c.ds,
                cl,
                hw + cw + SIDE_CLEARANCE_M,
                body < SIDE_CLEARANCE_M || ahead < PASSING_GAP_M,
            ));
            beside.push((c.id, n));
        }
        room.give_way = give_way(&g, i.lateral.as_ref(), off, &beside);
        room.urgent = room.give_way.is_some()
            && beside.iter().any(|(_, n)| {
                n.ds > 0.0 && n.room(&g, i.lateral.as_ref(), off, f64::INFINITY, TOUCH_S, 4) < 0.0
            });
        let on = |side: f64| near.iter().filter(|n| n.0 == side).count() as u8;
        self.trace.beside = (on(-1.0), on(1.0));
        self.trace.give_way = room.give_way.map_or((0.0, 0), |(v, id)| (v, id + 1));
        room.beside = beside.into_iter().map(|(_, n)| n).collect();
        // Cars that are beside each other as well need their widths one next to the other.
        let need = |side: f64| {
            let mut cars: Vec<_> = near.iter().filter(|n| n.0 == side).collect();
            cars.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut most = 0.0_f64;
            for first in &cars {
                let (mut sum, mut at) = (first.4, first);
                for c in cars.iter().filter(|c| c.1 > first.1) {
                    if (c.2 - at.2).abs() < c.3 + at.3 && c.1 - at.1 > 0.6 * c.4 {
                        sum += c.4;
                        at = c;
                    }
                }
                most = most.max(sum);
            }
            most
        };
        let (right, left) = (need(-1.0), need(1.0));
        // A remembered car keeps what it was left until it is forgotten; so does one that does not
        // have its room yet.
        let hold = |side: f64, new: f64, old: f64| {
            let tight = near.iter().any(|n| n.0 == side && n.5);
            let gone = self
                .latched
                .iter()
                .any(|l| l.side == side && l.until < i.tick + LATCH_TICKS);
            if new < old && (tight || gone) {
                old
            } else {
                new
            }
        };
        // Beside the car it goes round, the ego needs that car's width and no more (`hold` waits
        // until the room is there).
        let reached = self
            .commit
            .and_then(|c| c.rival)
            .is_some_and(|(id, _)| self.latched.iter().any(|l| l.id == id && l.beside));
        let asked = match chosen {
            Some(to) if reached => (to.0.min(right), to.1.min(left)),
            Some(to) => to,
            None => (0.0, 0.0),
        };
        // What was chosen for one car must not lead into another one beside: at most as far as leaves
        // that car its width where it is seen to go.
        let most = |side: f64, own: f64| {
            let cars = near.iter().zip(&room.beside).filter(|(n, _)| n.0 == side);
            cars.map(|(n, c)| c.widest(&g, side, own, n.4))
                .fold(f64::INFINITY, f64::min)
        };
        let asked = (
            asked.0.min(most(1.0, left).max(0.0)),
            asked.1.min(most(-1.0, right).max(0.0)),
        );
        // Out of the columns of the grid nobody has taken a share yet: the cars beside keep their
        // room where they are, until everybody is on the share that was asked for (contract 3.4).
        let duty = (asked.0.max(right), asked.1.max(left));
        // The narrowest place ahead.
        let narrowest = || {
            (0..=6)
                .map(|n| {
                    let s = i.track.wrap_s(i.s + 20.0 * f64::from(n));
                    share::line_place(i.trajectory, i.corridor, s).1
                })
                .fold(f64::INFINITY, f64::min)
        };
        self.leaving |= matches!(i.lateral, Some(LateralPath::Lane(_)));
        let duty = if self.leaving {
            let q = t - i.trajectory.t_at(g.s);
            let least = |side: f64, other: f64| {
                let cars = near.iter().zip(&room.beside).filter(|(n, _)| n.0 == side);
                cars.map(|(n, c)| c.least(&g, side, other, n.4, q))
                    .fold(0.0, f64::max)
            };
            let least = (least(-1.0, duty.1), least(1.0, duty.0));
            self.leaving = least.0 > duty.0 || least.1 > duty.1;
            // The road ends this room first: it must not take the width of a car on the other side.
            let w = narrowest();
            (
                duty.0.max(least.0.min(w - duty.1)),
                duty.1.max(least.1.min(w - duty.0)),
            )
        } else {
            duty
        };
        let to = (
            hold(-1.0, duty.0, self.asked.0),
            hold(1.0, duty.1, self.asked.1),
        );
        // A share, or the way back another owner left behind: that one does not know the road.
        let on_share = match i.lateral {
            Some(LateralPath::Share(_)) => true,
            Some(LateralPath::Offset(_) | LateralPath::Settling(_)) => self.active,
            _ => false,
        };
        if chosen.is_none() && to == (0.0, 0.0) && !on_share {
            self.asked = to;
            self.trace.asked = to;
            return room;
        }
        // Too narrow for everybody: share what there is, by the narrowest place ahead.
        let to = if to.0 + to.1 > 4.0 {
            share::fitted(to, narrowest())
        } else {
            to
        };
        self.asked = to;
        self.trace.asked = to;
        room.target = Some(to);
        room
    }

    /// Covering the inside (contract 3.6): the widths that put the ego in front of the car behind,
    /// a little further inside, before the next heavy braking zone. The share of the road then
    /// brings it to the apex and leaves the outside of the exit free.
    fn cover_probe(
        &self,
        i: &RacecraftInput<'_>,
        road: &Road,
        cars: &[Sim],
    ) -> Result<(Widths, f64, f64), u8> {
        if !self.on(part::DEFEND) {
            return Err(1);
        }
        if i.opening {
            return Err(2);
        }
        if self.covered.is_some() {
            return Err(3);
        }
        if !self.latched.is_empty() {
            return Err(4);
        }
        if self.commit.is_some_and(|c| c.rival.is_some()) {
            return Err(5);
        }
        let ahead = |s: f64| i.track.signed_delta_s(i.track.wrap_s(i.s), s);
        let (to, apex) = self
            .zones
            .iter()
            .flatten()
            .map(|&(start, apex)| (ahead(start), apex))
            .filter(|&(to, _)| to > 0.0 && to <= DEFEND_FROM_S * i.v)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .ok_or(6)?;
        // Still on the way to the apex of a zone before that one.
        let zones = self.zones.iter().flatten();
        if zones
            .map(|z| ahead(z.1))
            .any(|x| x > 0.0 && x < ahead(apex))
        {
            return Err(7);
        }
        let behind = cars
            .iter()
            .filter(|c| c.x < 0.0)
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .ok_or(8)?;
        let gap = -behind.x - behind.hl - i.half_length;
        let sees = DEFEND_SEES_S * (1.0 + i.defending.clamp(0.0, 1.0));
        if gap <= 0.0 || gap > sees * i.v || behind.v <= i.v {
            return Err(9);
        }
        let inside = i.trajectory.curvature_at(apex).signum();
        let u = Road::at(&road.u, to);
        let own = i
            .lateral
            .map_or(0.0, |p| p.dt(i.track, i.track.wrap_s(i.s + to)));
        let q = behind.at(road, to) + inside * COVER_M;
        let step = inside * (q - own);
        if step < COVER_MOVE_M.0 || step > COVER_MOVE_M.1 {
            return Err(10);
        }
        let widths = if q > 0.0 {
            (q / (1.0 - u).max(0.05), 0.0)
        } else {
            (0.0, -q / u.max(0.05))
        };
        Ok((widths, to, apex))
    }

    #[cfg(test)]
    fn cover(
        &self,
        i: &RacecraftInput<'_>,
        road: &Road,
        cars: &[Sim],
    ) -> Option<(Widths, f64, f64)> {
        self.cover_probe(i, road, cars).ok()
    }

    /// Compare the options and change the commitment if one is worth it.
    fn compare(&mut self, i: &RacecraftInput<'_>) {
        self.counters.evals += 1;
        let road = Road::new(i);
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
        let goal = if zone > near && zone <= far {
            zone
        } else {
            near
        }
        .max(20.0);

        let current = self.commit;
        let keep = self.drive_option(i, &road, &cars, &motion, i.lateral.as_ref(), goal, false);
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
        if passed {
            if let Some(c) = &mut self.commit {
                c.rival = None;
                c.losing = 0;
                self.counters.ended[0] += 1;
                self.trace.why = 5;
            }
        }

        // One move to cover the inside, held to the apex.
        if !pressed && self.commit.is_some_and(|c| c.kind == Option_::Cover) {
            return;
        }

        let g = i.ground();
        let beside: Vec<Neighbour> = i
            .cars
            .iter()
            .filter(|c| self.latched.iter().any(|l| l.id == c.id))
            .map(|c| Neighbour::new(&g, c, (i.half_length, i.half_width)))
            .collect();
        // What the cars beside need, whatever is chosen.
        let duty = |side: f64| {
            if self.latched.iter().any(|l| l.side == side) {
                2.0 * i.half_width + crate::interaction::SIDE_CLEARANCE_M
            } else {
                0.0
            }
        };
        let duty = (duty(-1.0), duty(1.0));

        // (widths, kind, rival)
        let widest = self.widths_max(i);
        let mut options: Vec<(Widths, Option_, Option<(u32, f64)>)> = Vec::new();
        let home = self.home(i);
        let going_to = match i.lateral {
            None => Some((0.0, 0.0)),
            Some(LateralPath::Share(p)) => Some(p.widths()),
            Some(_) => None,
        };
        let same = |a: Widths, b: Widths, by: f64| (a.0 - b.0).abs() < by && (a.1 - b.1).abs() < by;
        if going_to.is_none_or(|a| !same(a, home, RETARGET_M)) {
            options.push((home, Option_::Line, None));
        }
        if let Some(n) = keep
            .limiter
            .and_then(|id| cars.iter().position(|c| c.id == id))
        {
            let mut add = |m: usize, kind: Option_| {
                let c = &cars[m];
                let need = i.half_width + c.hw + crate::interaction::SIDE_CLEARANCE_M + PASS_ROOM_M;
                // Where the ego may get beside it.
                let x = motion[(1.0 / DT) as usize][m].0;
                let (u, q) = (Road::at(&road.u, x), c.at(&road, x));
                if 1.0 - u >= SIDE_MIN {
                    let r = ((q + need) / (1.0 - u)).max(need);
                    if r <= widest * need {
                        options.push(((r, 0.0), kind, Some((c.id, 1.0))));
                    }
                }
                if u >= SIDE_MIN {
                    let l = ((need - q) / u).max(need);
                    if l <= widest * need {
                        options.push(((0.0, l), kind, Some((c.id, -1.0))));
                    }
                }
            };
            add(n, Option_::Beside);
            let next = (0..n).rev().find(|&m| {
                (cars[m].q - cars[n].q).abs() < cars[m].hw + cars[n].hw + IN_LANE_SLACK_M
                    && cars[m].x - cars[n].x < 40.0
            });
            if let Some(m) = next {
                add(m, Option_::BesideNext);
            }
        }
        if pressed {
            let now = share_state(&g, i.lateral.as_ref());
            options.push(((now.r.0, now.l.0), Option_::Beside, None));
        }
        let cover_probe = self.cover_probe(i, &road, &cars);
        #[cfg(feature = "persona-battle-diagnostics")]
        {
            self.trace.cover_gate = cover_probe.as_ref().err().copied().unwrap_or(0);
            self.trace.cover_score = f64::NAN;
        }
        let cover = cover_probe.ok();
        if let Some((to, _, _)) = cover {
            options.push((to, Option_::Cover, None));
        }
        let width = road.width(0.0).min(road.width(goal.min(120.0)));
        let holding = self.commit.is_some_and(|c| c.rival.is_some());
        let mut best: Option<(f64, Widths, Option_, Option<(u32, f64)>)> = None;
        let mut line_time = None;
        let mut unpaid: Option<(f64, f64, f64, f64)> = None;
        let refused = self.counters.refused;
        self.trace.options = options.len() as u8;
        for (to, kind, rival) in options {
            let to = (to.0.max(0.0).max(duty.0), to.1.max(0.0).max(duty.1));
            if kind != Option_::Line && going_to.is_some_and(|a| same(a, to, 0.3)) {
                continue;
            }
            if to.0 + to.1 > width {
                self.counters.refused[0] += 1;
                continue;
            }
            let Some(p) = plan_share(&g, i.lateral.as_ref(), to, &beside, false) else {
                self.counters.refused[1] += 1;
                continue;
            };
            let path = LateralPath::Share(p);
            if kind == Option_::Cover
                && cover.is_none_or(|(_, start, _)| path.span() > start - COVER_DONE_S * i.v)
            {
                continue;
            }
            let o = self.drive_option(i, &road, &cars, &motion, Some(&path), goal, true);
            if let Some(r) = o.refused {
                self.counters.refused[r] += 1;
                continue;
            }
            // The same reason as for holding on, and stricter: beside somebody or past him by the
            // station or soon after. Between the two the driver keeps what it does.
            if self.on(part::PAY)
                && !i.opening
                && rival.is_some()
                && !(o.time < keep.time && o.leads_past(BEGINS_S))
            {
                if unpaid.is_none_or(|u| o.needs < u.0) {
                    let side = rival.map_or(0.0, |r| r.1);
                    unpaid = Some((o.needs, keep.time - o.time, side, o.share));
                }
                continue;
            }
            if kind == Option_::Line {
                line_time = Some(o.time);
            }
            // Nobody left to pass: the line itself is worth going back to.
            let cost = if kind == Option_::Line && !holding {
                -LINE_BONUS_S
            } else if kind == Option_::Cover {
                i.change_cost - COVER_WORTH_S * (1.0 + i.defending.clamp(0.0, 1.0))
            } else {
                maneuver_cost(kind, rival.is_some(), i.change_cost, i.pass_change_cost)
            };
            let score = -o.time + place(&o) - i.risk_weight * o.risk - cost;
            #[cfg(feature = "persona-battle-diagnostics")]
            if kind == Option_::Cover {
                self.trace.cover_score = score;
            }
            if best.is_none_or(|(b, ..)| score > b) {
                best = Some((score, to, kind, rival));
            }
        }
        self.trace = RacecraftTrace {
            keep_time: keep.time,
            keep_score,
            line_time: line_time.unwrap_or(f64::NAN),
            best_score: best.map_or(f64::NAN, |b| b.0),
            best_kind: best.map_or(0, |b| b.2 as u8 + 1),
            hit: keep.hit.unwrap_or(f64::NAN),
            meets: keep.leads_past(GOES_ON_S),
            unpaid: unpaid.unwrap_or_default(),
            gained: keep.gained,
            refused: [0, 1, 2].map(|n| (self.counters.refused[n] - refused[n]) as u8),
            ..self.trace
        };
        // Holding an offset has to lead past somebody (contract 3.2b, 5). On the opening lap a lane
        // is kept without that, but not where there is no field round the car.
        let crowded = i.opening
            && i.cars
                .iter()
                .any(|c| c.ds < CROWD_AHEAD_S * i.v && c.ds > -CROWD_BEHIND_S * i.v);
        let idle = self.on(part::PAY)
            && !crowded
            && duty == (0.0, 0.0)
            && self.commit.is_some_and(|c| c.kind != Option_::Line)
            && line_time.is_some_and(|t| keep.time >= t || !keep.leads_past(GOES_ON_S));
        if let Some(c) = &mut self.commit {
            c.idle = if idle { c.idle + 1 } else { 0 };
        }
        let unpaid = self.commit.is_some_and(|c| c.idle >= LOSE_EVALS);
        if unpaid && best.is_none_or(|(b, _, kind, _)| kind == Option_::Line || b <= keep_score) {
            self.counters.ended[1] += u32::from(holding);
            self.counters.chosen[Option_::Line as usize] += 1;
            self.trace.why = 4;
            self.commit = Some(Commit {
                to: home,
                kind: Option_::Line,
                rival: None,
                losing: 0,
                idle: 0,
            });
            return;
        }
        let Some((score, to, kind, rival)) = best else {
            return;
        };
        let gain = score - keep_score;
        let take = if holding {
            // Twice the cost, three comparisons in a row.
            let losing =
                gain > maneuver_cost(kind, rival.is_some(), i.change_cost, i.pass_change_cost);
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
            self.trace.why = if !holding {
                1
            } else if pressed {
                3
            } else {
                2
            };
            if kind == Option_::Cover {
                self.covered = cover.map(|c| c.2);
            }
            self.commit = Some(Commit {
                to,
                kind,
                rival,
                losing: 0,
                idle: 0,
            });
        }
    }
}

impl<'a> RacecraftInput<'a> {
    pub(crate) fn ground(&self) -> Ground<'a> {
        Ground {
            track: self.track,
            trajectory: self.trajectory,
            corridor: self.corridor,
            profile: self.profile,
            envelope: self.envelope,
            s: self.track.wrap_s(self.s),
            v: self.v,
            reaction_time: self.reaction_time,
        }
    }
}

/// The speed from which the following distance of the comparison is still reached by braking.
/// `now` is the gap at the start: a driver who is already closer than that holds what it has, it
/// does not brake to open it.
fn follow_speed(gap: f64, lead: f64, now: f64) -> f64 {
    let wanted = FOLLOW_GAP_M + FOLLOW_TIME_S * lead;
    let room = gap
        - if now > 0.0 {
            wanted.min(now.max(FOLLOW_LEAST_M))
        } else {
            wanted
        };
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

/// A driver skilled at overtaking is not penalized for also having a different general
/// racecraft score. Same discretionary time-cost range, without changing physical refusals.
pub(crate) fn passing_cost(overtaking: f64) -> f64 {
    0.30 - 0.20 * overtaking.clamp(0.0, 1.0)
}

fn maneuver_cost(kind: Option_, has_rival: bool, ordinary: f64, passing: Option<f64>) -> f64 {
    if has_rival && matches!(kind, Option_::Beside | Option_::BesideNext) {
        passing.unwrap_or(ordinary)
    } else {
        ordinary
    }
}

/// The weight of a second spent close to another car.
pub(crate) fn risk_weight(aggression: f64, risk_tolerance: f64) -> f64 {
    0.60 - 0.40 * (0.5 * (aggression + risk_tolerance)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_vehicle::VehicleParams;

    #[test]
    fn passing_skill_does_not_change_other_maneuver_costs() {
        let ordinary = 0.155;
        let passing = passing_cost(0.95);
        assert!(passing < passing_cost(0.80)); // attacker vs tactician
        assert_eq!(
            maneuver_cost(Option_::Beside, true, ordinary, None),
            ordinary
        );
        assert_eq!(
            maneuver_cost(Option_::BesideNext, true, ordinary, Some(passing)),
            passing
        );
        assert_eq!(
            maneuver_cost(Option_::Beside, false, ordinary, Some(passing)),
            ordinary
        );
        assert_eq!(
            maneuver_cost(Option_::Line, true, ordinary, Some(passing)),
            ordinary
        );
        assert_eq!(
            maneuver_cost(Option_::Cover, true, ordinary, Some(passing)),
            ordinary
        );
    }

    struct Bench {
        track: Track,
        corridor: Corridor,
        trajectory: Trajectory,
        profile: SpeedProfile,
        envelope: PerformanceEnvelope,
    }

    fn bench() -> Bench {
        let mut track = sim_track::load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        // The bench has no World to give the course its value.
        track.set_start_turn_exit_m(280.0);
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
                pass_change_cost: None,
                defending: 0.5,
                lateral: None,
                cars,
                decel,
                frozen: false,
                blocked: false,
                opening: false,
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
        let choose =
            |cars: &[PerceivedCar], v: f64| on(part::LATERAL).step(&b.input(0, v, cars, &level));
        let (r, l) = choose(&[slow], 45.0).target.expect("a way round");
        assert!(r.max(l) > 2.0, "beside, not behind: {r} {l}");
        // The same car as fast as the ego: following costs nothing, so nothing changes.
        let same = b.car(1, 60.0, 0.0, 45.0);
        assert_eq!(choose(&[same], 45.0).target, None);
        // Alone, or with everybody far away, it does nothing.
        assert_eq!(choose(&[], 45.0), RacecraftOutput::default());
        assert!(!choose(&[b.car(1, 170.0, 0.0, 30.0)], 45.0).active);
        // A second slow car where it would go: not into that one.
        let need = 2.0 * 1.0 + crate::interaction::SIDE_CLEARANCE_M + PASS_ROOM_M;
        let q = if l > r { -need } else { need };
        let two = [slow, b.car(2, 45.0, q, 30.0)];
        if let Some((r2, l2)) = choose(&two, 45.0).target {
            assert!(
                if l > r {
                    l2 < 0.5 || l2 > l + 1.0
                } else {
                    r2 < 0.5 || r2 > r + 1.0
                },
                "not into the second car: {r2} {l2} after {r} {l}"
            );
        }
    }

    /// Everything a comparison reads wraps at the start line.
    #[test]
    fn a_comparison_is_the_same_across_the_start_line() {
        let b = bench();
        let level = |_: u32| 0.0;
        let len = b.track.length();
        // The ego before the line, the slow car behind it, and the same with the ego's station
        // written one lap further.
        let at = |s: f64| {
            let car = PerceivedCar {
                t: b.trajectory.t_at(b.track.wrap_s(s + 45.0)),
                ..b.car(1, 45.0, 0.0, 20.0)
            };
            let cars = [car];
            let mut i = b.input(0, 45.0, &cars, &level);
            i.s = s;
            on(part::LATERAL).step(&i).target
        };
        let ways: Vec<_> = (1..=15)
            .map(|n| (at(len - 20.0 * n as f64), at(-20.0 * n as f64)))
            .collect();
        assert!(ways.iter().all(|(a, b)| a == b), "{ways:?}");
        assert!(
            ways.iter()
                .any(|(a, _)| a.is_some_and(|(r, l)| r.max(l) > 2.0)),
            "{ways:?}"
        );
        let g = |s: f64| {
            let cars = [b.car(1, 45.0, 0.0, 30.0)];
            let mut i = b.input(0, 45.0, &cars, &level);
            i.s = s;
            let road = Road::new(&i);
            (Road::at(&road.t, 0.0), Road::at(&road.t, 60.0))
        };
        let (now, then) = g(len - 20.0);
        assert!((now - b.trajectory.t_at(len - 20.0)).abs() < 0.05);
        assert!((then - b.trajectory.t_at(40.0)).abs() < 0.05);
    }

    #[test]
    fn a_choice_is_kept_until_the_car_is_passed() {
        let b = bench();
        let level = |_: u32| 0.0;
        let mut r = on(part::LATERAL);
        let to = r
            .step(&b.input(0, 45.0, &[b.car(1, 45.0, 0.0, 30.0)], &level))
            .target
            .expect("a way round");
        // The gain is gone (the car speeds up): two comparisons do not change the choice.
        for n in 1..3 {
            let cars = [b.car(1, 45.0, 0.0, 44.0)];
            assert_eq!(
                r.step(&b.input(n * EVAL_TICKS, 45.0, &cars, &level)).target,
                Some(to)
            );
        }
        // Frozen (a flag, a stopped car): no comparison, the choice stays.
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

    /// The tow look comes after a choice and after the room of a car beside, not before.
    #[test]
    fn a_choice_and_a_car_beside_come_before_the_tow() {
        let b = bench();
        let level = |_: u32| 0.0;
        let mut r = on(part::LATERAL);
        assert!(r.leaves_lateral(&RacecraftOutput::default()));
        let cars = [b.car(1, 45.0, 0.0, 30.0)];
        let out = r.step(&b.input(0, 45.0, &cars, &level));
        assert!(!r.leaves_lateral(&out), "it goes round somebody");
        let mut r = on(part::LATERAL);
        let cars = [b.car(1, 1.0, 2.8, 45.0)];
        let i = b.input(0, 45.0, &cars, &level);
        let ego = crate::interaction::EgoBody {
            half_length: 2.3,
            half_width: 1.0,
            yaw_rel: 0.0,
        };
        r.room(&i, &ego, b.trajectory.t_at(S), None);
        assert!(
            !r.leaves_lateral(&RacecraftOutput::default()),
            "somebody is beside"
        );
    }

    /// An offset that leads past nobody is given up; one that does is held.
    #[test]
    fn an_offset_is_held_only_while_it_leads_past_somebody() {
        let b = bench();
        let level = |_: u32| 0.0;
        let run = |parts: u32, v_other: f64| {
            let mut r = on(part::LATERAL);
            let start = [b.car(1, 45.0, 0.0, 30.0)];
            let to = r
                .step(&b.input(0, 45.0, &start, &level))
                .target
                .expect("a way round");
            r.set_parts(parts);
            let from = ShareState {
                r: (to.0, 0.0, 0.0),
                l: (to.1, 0.0, 0.0),
                ..ShareState::default()
            };
            let held = SharePath::new(&b.track, &b.trajectory, &b.corridor, S - 2.0, from, to, 1.0);
            for n in 1..=6 {
                let cars = [b.car(1, 45.0, 0.0, v_other)];
                let mut i = b.input(n * EVAL_TICKS, 45.0, &cars, &level);
                i.lateral = held.map(LateralPath::Share);
                r.step(&i);
            }
            r.commit.is_some_and(|c| c.kind != Option_::Line)
        };
        let parts = part::LATERAL | part::PAY;
        assert!(run(parts, 30.0), "the car is caught: go on");
        assert!(!run(parts, 45.0), "never caught: back to the line");
    }

    /// One car of the pair test: it drives its path exactly and sees the other one late.
    struct Runner {
        r: Racecraft,
        path: Option<LateralPath>,
        s: f64,
        v: f64,
        /// It does not know the rule (another owner has its lateral).
        deaf: bool,
        changes: Vec<u64>,
        yields: u32,
    }

    /// Where the line goes from one edge of the road to the other within 100 m: `(station, side)`,
    /// `side` +1 where it starts at the right edge.
    fn crossings(b: &Bench) -> Vec<(f64, f64)> {
        let u =
            |s: f64| crate::share::place(&b.track, &b.trajectory, &b.corridor, b.track.wrap_s(s)).0;
        let mut out: Vec<(f64, f64)> = Vec::new();
        for n in 0..(b.track.length() / 10.0) as usize {
            let s = 10.0 * n as f64;
            let side = if u(s) < 0.3 && u(s + 100.0) > 0.8 {
                1.0
            } else if u(s) > 0.7 && u(s + 100.0) < 0.2 {
                -1.0
            } else {
                continue;
            };
            if out.last().is_none_or(|(at, _)| s - at > 150.0) {
                out.push((s, side));
            }
        }
        // From 50 m before: the rule is in force long before the line turns away. Only where there is
        // room beside the line on that side.
        out.iter_mut()
            .for_each(|c| c.0 = b.track.wrap_s(c.0 - 50.0));
        out.retain(|&(s, side)| {
            let (u, w) = crate::share::place(&b.track, &b.trajectory, &b.corridor, s);
            w * if side > 0.0 { 1.0 - u } else { u } > 2.7
        });
        assert!(out.len() >= 6, "{out:?}");
        out
    }

    /// Two cars side by side from `s`: the first at the offset `q0`, the other `ahead` of it.
    fn pair(b: &Bench, s: f64, q0: f64, v: f64, ahead: f64, deaf: bool) -> (f64, Vec<Runner>) {
        group(b, v, &[(s, q0, false), (s + ahead, 0.0, deaf)])
    }

    /// Cars `(station, offset, deaf)` at the speed `v`. Returns the least room between two bodies
    /// that overlap in length (negative also if they change places) and the runners.
    fn group(b: &Bench, v: f64, start: &[(f64, f64, bool)]) -> (f64, Vec<Runner>) {
        const LATE: usize = 9;
        let half = (2.3, 1.0);
        let level = |_: u32| 0.0;
        let make = |s: f64, q: f64, v: f64, deaf: bool| {
            let i = b.input(0, v, &[], &level);
            let mut g = i.ground();
            g.s = b.track.wrap_s(s);
            let (u, w) = crate::share::place(&b.track, &b.trajectory, &b.corridor, g.s);
            let (to, _) = crate::share::widths_of(q, u, w);
            let from = ShareState {
                r: (to.0, 0.0, 0.0),
                l: (to.1, 0.0, 0.0),
                ..ShareState::default()
            };
            let p = SharePath::new(&b.track, &b.trajectory, &b.corridor, s - 2.0, from, to, 1.0);
            Runner {
                r: on(part::LATERAL),
                path: (q != 0.0).then_some(LateralPath::Share(p.unwrap())),
                s: g.s,
                v,
                deaf,
                changes: Vec::new(),
                yields: 0,
            }
        };
        let mut cars: Vec<Runner> = start
            .iter()
            .map(|&(s, q, deaf)| make(s, q, v, deaf))
            .collect();
        let place = |c: &Runner| {
            let q = c.path.map_or(0.0, |p| p.dt(&b.track, c.s));
            (c.s, b.trajectory.t_at(c.s) + q, c.v)
        };
        let mut seen: Vec<Vec<(f64, f64, f64)>> = Vec::new();
        let mut least = f64::INFINITY;
        for tick in 0..600_usize {
            let now: Vec<_> = cars.iter().map(place).collect();
            for (n, a) in now.iter().enumerate() {
                for (m, c) in now.iter().enumerate().skip(n + 1) {
                    if b.track.signed_delta_s(a.0, c.0).abs() < 2.0 * half.0 {
                        let first = &seen.first().unwrap_or(&now);
                        let side = (first[n].1 - first[m].1).signum();
                        least = least.min((a.1 - c.1) * side - 2.0 * half.1);
                    }
                }
            }
            seen.push(now.clone());
            let late = tick.min(LATE);
            let old = &seen[tick - late];
            let was = &seen[tick - tick.min(LATE + 3)];
            let steps = (tick.min(LATE + 3) - late).max(1) as f64;
            for (n, c) in cars.iter_mut().enumerate() {
                let me = now[n];
                let view: Vec<PerceivedCar> = (0..now.len())
                    .filter(|&m| m != n)
                    .map(|m| PerceivedCar {
                        id: m as u32,
                        // Brought up to the present with its speed, as the perception does.
                        ds: b.track.signed_delta_s(me.0, old[m].0)
                            + old[m].2 * late as f64 * crate::SIM_DT,
                        t: old[m].1,
                        s_dot: old[m].2,
                        t_dot: (old[m].1 - was[m].1) / (steps * crate::SIM_DT),
                        yaw_rel: 0.0,
                        half_length: half.0,
                        half_width: half.1,
                    })
                    .collect();
                let mut slower = None;
                if !c.deaf {
                    let mut i = b.input(tick as u64, c.v, &view, &level);
                    (i.s, i.lateral, i.id) = (c.s, c.path, n as u32);
                    let ego = crate::interaction::EgoBody {
                        half_length: half.0,
                        half_width: half.1,
                        yaw_rel: 0.0,
                    };
                    let asked = c.r.room(&i, &ego, me.1, None);
                    slower = asked.give_way;
                    let have = match c.path {
                        Some(LateralPath::Share(p)) => p.widths(),
                        _ => (0.0, 0.0),
                    };
                    if let Some(to) = asked
                        .target
                        .filter(|to| (to.0 - have.0).abs() > 0.05 || (to.1 - have.1).abs() > 0.05)
                    {
                        let p = plan_share(&i.ground(), c.path.as_ref(), to, &asked.beside, true);
                        c.path = p.map(LateralPath::Share);
                        c.changes.push(tick as u64);
                    }
                }
                if let Some(LateralPath::Share(p)) = &mut c.path {
                    p.follow(&b.track, &b.trajectory, &b.corridor, c.s);
                }
                match slower {
                    Some((cap, _)) => {
                        c.yields += 1;
                        c.v = (c.v - 8.0 * crate::SIM_DT).max(cap);
                    }
                    None => c.v = c.v.min(v),
                }
                c.s = b.track.wrap_s(c.s + c.v * crate::SIM_DT);
            }
        }
        (least, cars)
    }

    /// The hairpin and turn 1 (road cars hit there): an option that leaves the right side free is
    /// held while another car comes up on the left. The ego must not move over into it.
    #[test]
    fn a_chosen_side_does_not_lead_into_a_car_on_the_other_side() {
        let b = bench();
        let level = |_: u32| 0.0;
        let s = b.track.wrap_s(S);
        let (u, w) = crate::share::place(&b.track, &b.trajectory, &b.corridor, s);
        let ego = crate::interaction::EgoBody {
            half_length: 2.3,
            half_width: 1.0,
            yaw_rel: 0.0,
        };
        // The ego hugs the right edge; the other one runs 2.8 m to the left of it.
        let ego_q = -u * w + 0.2;
        let cars = [b.car(1, 1.0, ego_q + 2.8, 45.0)];
        let mut i = b.input(0, 45.0, &cars, &level);
        let from = ShareState {
            l: (w - 0.2 / u.max(0.05), 0.0, 0.0),
            ..ShareState::default()
        };
        let held = SharePath::new(
            &b.track,
            &b.trajectory,
            &b.corridor,
            S,
            from,
            (0.0, from.l.0),
            1.0,
        );
        i.lateral = held.map(LateralPath::Share);
        let t = b.trajectory.t_at(s) + ego_q;
        let to = |chosen: f64| {
            let mut r = on(part::LATERAL);
            let (r, l) = r.room(&i, &ego, t, Some((chosen, 0.0))).target.unwrap();
            crate::share::offset((r, l), u)
        };
        assert!(
            to(5.0) < ego_q + 0.4,
            "moves over to {} from {ego_q}",
            to(5.0)
        );
    }

    /// Out of the columns of the grid (contract 3.4): a car that is not on its share yet is not
    /// moved in on, and the room kept to it takes nothing from a car on the other side.
    #[test]
    fn leaving_the_grid_columns_keeps_the_room_where_the_cars_are() {
        let b = bench();
        let level = |_: u32| 0.0;
        let ego = crate::interaction::EgoBody {
            half_length: 2.3,
            half_width: 1.0,
            yaw_rel: 0.0,
        };
        for s in [285.0, 295.0, 310.0, 330.0] {
            let (u, _) = crate::share::place(&b.track, &b.trajectory, &b.corridor, s);
            let (lo, _) = b.corridor.white_bounds(s);
            // The right car keeps 1.6 m from its edge.
            let right = lo + 2.6;
            for (own, third) in [(right + 4.0, None), (right + 2.7, Some(right + 5.4))] {
                let car = |id: u32, t: f64| PerceivedCar {
                    id,
                    ds: 0.5,
                    t,
                    s_dot: 42.0,
                    t_dot: 0.0,
                    yaw_rel: 0.0,
                    half_length: 2.3,
                    half_width: 1.0,
                };
                let cars: Vec<_> = [Some(right), third]
                    .into_iter()
                    .flatten()
                    .zip(1..)
                    .map(|(t, id)| car(id, t))
                    .collect();
                let mut i = b.input(0, 42.0, &cars, &level);
                i.s = s;
                i.lateral = Some(LateralPath::Lane(crate::lateral::LanePath::new(
                    &b.track,
                    &b.trajectory,
                    &b.corridor,
                    s,
                    own,
                    1.0,
                    crate::lateral::GridLane::CentrePaired,
                )));
                let mut r = on(part::LATERAL);
                let to = r.room(&i, &ego, own, None).target.unwrap();
                let t = b.trajectory.t_at(s) + crate::share::offset(to, u);
                assert!(
                    t - right > 2.5,
                    "s {s} own {own}: {to:?} leads to {t}, right {right}"
                );
                if let Some(left) = third {
                    assert!(left - t > 2.0, "s {s}: {to:?} leads to {t}, left {left}");
                }
            }
        }
    }

    /// Three wide where the line crosses the road: everybody keeps the order across the road and
    /// the bodies stay apart; where it gets too narrow the ones behind drop back.
    #[test]
    fn three_wide_keep_their_order_and_their_room() {
        let b = bench();
        let mut scenes = 0;
        for (s, side) in crossings(&b) {
            // Each with the share it needs beside the two others, not with a leap to it.
            let q = |x: f64, right: f64, left: f64| {
                let u = crate::share::place(
                    &b.track,
                    &b.trajectory,
                    &b.corridor,
                    b.track.wrap_s(s + x),
                )
                .0;
                crate::share::offset(
                    if side > 0.0 {
                        (right, left)
                    } else {
                        (left, right)
                    },
                    u,
                )
            };
            let start = [
                (s, q(0.0, 5.2, 0.0), false),
                (s + 1.5, q(1.5, 2.6, 2.6), false),
                (s + 3.0, q(3.0, 0.0, 5.2), false),
            ];
            if start.windows(2).any(|c| (c[0].1 - c[1].1).abs() < 2.3) {
                continue;
            }
            scenes += 1;
            let v = b.profile.v_at(s).min(35.0);
            let (least, cars) = group(&b, v, &start);
            assert!(
                least > 0.0,
                "s {s}: room {least}, {:?}",
                cars.iter().map(|c| c.yields).collect::<Vec<_>>()
            );
        }
        assert!(scenes >= 4, "{scenes}");
    }

    /// Side by side where the line crosses the road: the pair keeps its room, and nobody changes
    /// its mind all the time.
    #[test]
    fn a_pair_keeps_its_room_where_the_line_crosses_the_road() {
        let b = bench();
        for (s, side) in crossings(&b) {
            for ahead in [-1.5, 1.5] {
                let v = b.profile.v_at(s).min(35.0);
                let (least, cars) = pair(&b, s, 2.7 * side, v, ahead, false);
                let yields = cars[0].yields + cars[1].yields;
                assert!(
                    least > 0.25 || (least > 0.0 && yields > 0),
                    "s {s} ahead {ahead}: room {least}, gave way {yields}"
                );
                for c in &cars {
                    assert!(c.changes.len() <= 3, "s {s}: {:?}", c.changes);
                    let (lo, hi) = b.corridor.white_bounds(c.s);
                    let t = b.trajectory.t_at(c.s) + c.path.map_or(0.0, |p| p.dt(&b.track, c.s));
                    assert!(t > lo - 0.2 && t < hi + 0.2);
                }
            }
        }
    }

    /// The other car takes its line as if alone: the ego, behind it, gives way.
    #[test]
    fn a_car_that_leaves_no_room_is_let_go() {
        let b = bench();
        for (s, side) in crossings(&b) {
            let v = b.profile.v_at(s).min(35.0);
            let (least, cars) = pair(&b, s, 2.7 * side, v, 1.5, true);
            assert!(
                least > -0.05,
                "s {s}: bodies meet {least}, gave way {}",
                cars[0].yields
            );
            assert!(cars[0].yields > 0, "s {s}");
        }
    }

    /// Taking over in the middle of a move, or from an offset another owner held, does not jump.
    #[test]
    fn a_path_starts_from_the_present_offset_slope_and_bend() {
        let b = bench();
        let level = |_: u32| 0.0;
        for s0 in [300.0, 940.0, 1010.0, 3340.0] {
            let first = steer_path(s0, (0.0, 0.0, 0.0), -3.0, 80.0).unwrap();
            let s = b.track.wrap_s(s0 + 40.0);
            let mut i = b.input(0, 30.0, &[], &level);
            i.s = s;
            let settling = LateralPath::Settling(first);
            let share = plan_share(&i.ground(), None, (3.0, 0.0), &[], true).unwrap();
            // The start lane as well.
            let lane = LateralPath::Lane(crate::lateral::LanePath::new(
                &b.track,
                &b.trajectory,
                &b.corridor,
                s0,
                b.trajectory.t_at(s0) + 0.5,
                1.0,
                crate::lateral::GridLane::Reference,
            ));
            for old in [settling, LateralPath::Share(share), lane] {
                let g = i.ground();
                let p = plan_share(&g, Some(&old), (0.0, 2.6), &[], true).unwrap();
                let n = LateralPath::Share(p);
                assert!((n.dt(&b.track, s) - old.dt(&b.track, s)).abs() < 1e-6);
                assert!((n.dt1(&b.track, s) - old.dt1(&b.track, s)).abs() < 1e-6);
                assert!((n.dt2(&b.track, s) - old.dt2(&b.track, s)).abs() < 1e-6);
                assert_eq!(p.widths(), (0.0, 2.6));
            }
        }
    }

    /// The jam at the hairpin exit (GT and road cars left the road there): from 4.2 m right of a
    /// line that crosses the road, back to the line, at any speed.
    #[test]
    fn the_way_back_to_a_crossing_line_stays_on_the_road() {
        let b = bench();
        let level = |_: u32| 0.0;
        for v in [3.0, 10.0, 25.0, 30.0] {
            for s0 in [3325.0, 3335.0, 3345.0] {
                let from = -4.2;
                let mut i = b.input(0, v, &[], &level);
                i.s = s0;
                let held = LateralPath::Offset(crate::planner::OffsetPath {
                    start_s: s0 - 10.0,
                    start_offset: from,
                    target: from,
                    l_trans: 1.0,
                });
                let p = plan_share(&i.ground(), Some(&held), (0.0, 0.0), &[], true).unwrap();
                for k in 0..60 {
                    let s = b.track.wrap_s(s0 + 2.0 * f64::from(k));
                    let line = b.trajectory.t_at(s);
                    let (lo, hi) = crate::share::bounds(&b.corridor, line, s);
                    let t = line + p.eval(&b.track, s).0;
                    assert!(
                        t > lo - 0.3 && t < hi + 0.3,
                        "v {v} from {s0}: {t} outside {lo}..{hi} at {s}"
                    );
                }
            }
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

    /// Before a heavy braking zone with a faster car close behind, the inside is covered once, in
    /// one move, and held to the apex (contract 3.6).
    #[test]
    fn the_inside_is_covered_once_before_a_braking_zone() {
        let b = bench();
        let level = |_: u32| 0.0;
        let zones: Vec<(f64, f64)> = crate::dive_limits::heavy_braking_zones(&b.track, &b.profile)
            .iter()
            .map(|z| (z.start, z.apex))
            .collect();
        let v = 60.0;
        // The ego `back` metres before the braking point, with a car `ds` behind it.
        let at = |r: &mut Racecraft,
                  s: f64,
                  tick: u64,
                  ds: f64,
                  dv: f64,
                  change: &dyn Fn(&mut RacecraftInput<'_>)| {
            let t = b.trajectory.t_at(b.track.wrap_s(s + ds));
            let cars = [PerceivedCar {
                t,
                ..b.car(1, ds, 0.0, v + dv)
            }];
            let mut i = b.input(tick, v, &cars, &level);
            i.s = b.track.wrap_s(s);
            change(&mut i);
            r.step(&i).target
        };
        let as_is = |_: &mut RacecraftInput<'_>| {};
        let parts = part::LATERAL | part::DEFEND;
        // Every heavy zone here is a left bend; the first again with a right one for its apex.
        let to_right = (0..2000)
            .map(|n| 2.0 * f64::from(n))
            .find(|&s| b.trajectory.curvature_at(s) < -0.005)
            .expect("a right-hand bend");
        let mut sides = [0, 0];
        for &(start, apex) in &zones {
            let s = start - 3.0 * v;
            // Only where the road before the zone is the straight that leads to it.
            let bends = zones.iter().any(|z| {
                let d = b.track.signed_delta_s(b.track.wrap_s(s), z.1);
                d > 0.0 && d < 3.0 * v
            });
            if bends {
                continue;
            }
            let mut r = on(parts);
            let Some((right, left)) = at(&mut r, s, 0, -20.0, 2.0, &as_is) else {
                continue;
            };
            let inside_left = b.trajectory.curvature_at(apex) > 0.0;
            sides[usize::from(inside_left)] += 1;
            // The width left free is on the other side.
            if !inside_left {
                assert!(left > 0.0 && right == 0.0, "zone {start}: {right} {left}");
            } else {
                assert!(right > 0.0 && left == 0.0, "zone {start}: {right} {left}");
            }
            // The car behind goes to the other side, and then back: no second move.
            for n in 1..8 {
                let on_way = s + v * (n * EVAL_TICKS) as f64 / 60.0;
                let kept = at(&mut r, on_way, n * EVAL_TICKS, -20.0, 2.0, &as_is);
                assert_eq!(kept, Some((right, left)), "zone {start} at {on_way}");
            }
            assert_eq!(r.counters.chosen[3], 1);
            // Past the apex the next zone may be covered again.
            at(&mut r, apex + 5.0, 1000, -200.0, 0.0, &as_is);
            assert!(r.covered.is_none());
            assert!(r.commit.is_none_or(|c| c.kind != Option_::Cover));

            let none = |s: f64, ds: f64, dv: f64, change: &dyn Fn(&mut RacecraftInput<'_>)| {
                let mut r = on(parts);
                at(&mut r, s, 0, ds, dv, change);
                r.counters.chosen[3] == 0
            };
            assert!(none(s, -60.0, 2.0, &as_is), "nobody close");
            assert!(none(s, -20.0, -2.0, &as_is), "nobody faster");
            assert!(none(s, -4.0, 2.0, &as_is), "already overlapped");
            assert!(
                none(start - 40.0, -20.0, 2.0, &as_is),
                "too late to finish it"
            );
            assert!(none(start + 5.0, -20.0, 2.0, &as_is), "braking has begun");
            assert!(none(s, -20.0, 2.0, &|i| i.opening = true), "the first lap");
            let mut off = on(part::LATERAL);
            assert_eq!(at(&mut off, s, 0, -20.0, 2.0, &as_is), None);
        }
        assert!(sides[1] >= 2, "zones covered: {sides:?}");
        let start = zones[0].0;
        for (apex, side) in [(zones[0].1, 1.0), (to_right, -1.0)] {
            let mut r = on(parts);
            r.zones = Some(vec![(start, apex)]);
            let s = start - 3.0 * v;
            let line = |ds: f64| b.trajectory.t_at(b.track.wrap_s(s - 20.0 + ds));
            let cars = [PerceivedCar {
                t: line(0.0),
                t_dot: (line(4.0) - line(-4.0)) / 8.0 * (v + 2.0),
                ..b.car(1, -20.0, 0.0, v + 2.0)
            }];
            let mut i = b.input(0, v, &cars, &level);
            i.s = s;
            r.learn(&i);
            let road = Road::new(&i);
            let (sims, _) = r.others(&i, &road);
            // Not with a car beside, nor while going round somebody, nor once it was done.
            r.latched.push(Latch {
                id: 1,
                side: 1.0,
                until: 30,
                beside: true,
            });
            assert!(r.cover(&i, &road, &sims).is_none(), "a car is beside");
            r.latched.clear();
            r.commit = Some(Commit {
                to: (0.0, 2.0),
                kind: Option_::Beside,
                rival: Some((2, 1.0)),
                losing: 0,
                idle: 0,
            });
            assert!(r.cover(&i, &road, &sims).is_none(), "it goes round a car");
            r.commit = None;
            r.covered = Some(apex);
            assert!(r.cover(&i, &road, &sims).is_none(), "done already");
            r.covered = None;
            // Overlapped from behind, however much faster it is.
            let mut close = sims.clone();
            close[0].x = -4.0;
            assert!(r.cover(&i, &road, &close).is_none(), "overlapped");
            // Before the apex of a zone that has begun, the next zone waits.
            r.zones = Some(vec![(s - 50.0, s + 60.0), (start, apex)]);
            assert!(r.cover(&i, &road, &sims).is_none(), "another zone first");
            r.zones = Some(vec![(start, apex)]);
            let ((right, left), _, _) = r.cover(&i, &road, &sims).expect("a cover");
            assert!((right - left) * side > 0.0, "apex {apex}: {right} {left}");
        }
    }

    /// A car that is already closer than the wanted distance keeps what it has; it neither brakes
    /// to open the gap nor plans to close it further, and never below [`FOLLOW_LEAST_M`].
    #[test]
    fn the_comparison_holds_a_gap_that_is_already_short() {
        let lead = 50.0;
        let wanted = FOLLOW_GAP_M + FOLLOW_TIME_S * lead;
        // At 4 m now: as fast as the car ahead at 4 m, faster while further off, slower when closer.
        assert!((follow_speed(4.0, lead, 4.0) - lead).abs() < 1e-9);
        assert!(follow_speed(6.0, lead, 4.0) > lead);
        assert!(follow_speed(3.0, lead, 4.0) < lead);
        // With more room than wanted it is the wanted distance that counts.
        assert!((follow_speed(wanted, lead, 60.0) - lead).abs() < 1e-9);
        assert!(follow_speed(wanted - 1.0, lead, 60.0) < lead);
        // Nearly touching: it still wants the least gap.
        assert!(follow_speed(0.2, lead, 0.2) < lead);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
