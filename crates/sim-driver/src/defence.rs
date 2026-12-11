//! D1 (`docs/attack-defence-contract.md` 2.1): the defender's cover. A car with a follower in its path, on a
//! straight before a heavy braking zone, moves once to the inside before the follower's own set-up window
//! opens, holds that offset to its own braking point and then returns to the line. The state machine
//! only produces a lateral *target offset* (from the reference line, like the engagement's); the lateral
//! arbitration, the side clearance and the planner turn it into a path. It draws no random number and writes
//! no vehicle state.
//!
//! Modes: 0 off (no code runs, bitwise), 1 dry (evaluates and records, never acts: the B0-3 measurement),
//! 2 on.

use crate::attack::{braking_zone_key, corner_ahead};
use crate::engagement::T_SETUP_S;
use crate::lateral::ENGAGEMENT_LIMIT_MARGIN_M;
use crate::attack::KAPPA_STRAIGHT;
use crate::ownership::{cover_eval, heavy_zone_ahead, CoverCtx, COVER_STEPS};
use crate::perception::PerceivedCar;
use crate::planner::offset_transition_length;
use crate::traffic_gate::projected_half_extents;
use crate::SIM_DT;
use sim_line::{Corridor, SpeedProfile, Trajectory};
use sim_track::Track;

/// Amendment 1: the registered drift of the long prediction from the follower's own-window one: the median [m] and
/// the spread (1.4826 MAD) [m] of `M_long - M_window` over the dry run of seeds 1-6. Registered 2026-12-11 (contract amendment 1b) from 45 pairs of the dry run, seeds 1-6: apex median -1.16 / sigma 0.81, meet median -2.71 / sigma 2.51.
pub const COVER_DRIFT_BIAS_APEX_M: f64 = -1.16;
/// See [`COVER_DRIFT_BIAS_APEX_M`] (the meet).
pub const COVER_DRIFT_BIAS_MEET_M: f64 = -2.71;
/// See [`COVER_DRIFT_BIAS_APEX_M`] (spread at the apex).
pub const COVER_DRIFT_SIGMA_APEX_M: f64 = 0.81;
/// See [`COVER_DRIFT_BIAS_APEX_M`] (spread at the meet).
pub const COVER_DRIFT_SIGMA_MEET_M: f64 = 2.51;
/// Amendment 3 (D1'): after the cover the follower's body must still overlap the defender's laterally by this much [m]
/// (a partial cover: the follower stays behind the defender's line, not beside it).
pub const COVER_KEEP_OVERLAP_M: f64 = 0.5;
/// Amendment 3b: the return to the line ends this far before the apex [m].
const RETURN_MARGIN_BEFORE_APEX_M: f64 = 20.0;
/// The largest cover offset from the reference line [m].
pub const COVER_MAX_M: f64 = 4.0;
/// A cover must move the car at least this far further inside than it is [m].
const COVER_MIN_GAIN_M: f64 = 0.8;
/// The width of the decision window beyond its earliest point [s].
const WINDOW_WIDTH_S: f64 = 0.5;
/// The follower is "close" within this time gap (bumper to bumper) [s].
const FOLLOW_GAP_S: f64 = 0.6;
/// The cover is released when the follower falls this far behind [s].
const RELEASE_GAP_S: f64 = 1.0;
/// Lateral slack for "in the defender's path" beyond the two half widths [m].
const IN_PATH_SLACK_M: f64 = 0.5;
/// Cars other than the follower this close along the track make a pull-out unsafe [m].
const TRAFFIC_SPAN_M: f64 = 40.0;
const SAMPLES_MAX: usize = 4096;
const EVENTS_MAX: usize = 512;

/// One cover event, for attribution (the contract's per-event rows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverEvent {
    /// 0 started, 1 released at the braking point, 2 released early (follower gone, blocked).
    pub kind: u8,
    /// Sim tick.
    pub tick: u64,
    /// The follower.
    pub opponent: u32,
    /// Station and speed of the defender.
    pub s: f64,
    /// Speed [m/s].
    pub v: f64,
    /// The cover offset from the line [m].
    pub offset: f64,
    /// Predicted ownership of the follower at the apex / meet, in sigmas (NaN when released).
    pub m_apex_sigma: f64,
    /// The same at the meet.
    pub m_meet_sigma: f64,
    /// Distance to the own braking point at the decision [m].
    pub d_brake: f64,
}

/// Counters and records of one driver (telemetry).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefenceCounters {
    /// Decisions (a zone's single evaluation that reached the prediction).
    pub decisions: u32,
    /// Covers started / released at the braking point / released early.
    pub started: u32,
    /// Covers released at the own braking point.
    pub released_brake: u32,
    /// Covers released after the hold (the line came, or the apex).
    pub released_end: u32,
    /// Ticks an early release was held because a car was beside on the line side.
    pub return_held: u32,
    /// Returns that had to start with a car beside (D1-1 violation, counted).
    pub return_late: u32,
    /// Covers released early (follower gone, blocked).
    pub released_early: u32,
    /// Refusals: [blocked_or_first_lap, no_heavy_zone, no_follower, no_prediction, below_theta, no_room,
    /// traffic, window_missed, gate_g (the line does not come to the cover before the apex)].
    pub refused: [u32; 9],
    /// The decisions: the follower's Dive prediction at the decision (15 s horizon).
    pub samples: Vec<CoverSample>,
    /// Drift pairs (contract amendment 1): `(m_apex, m_meet)` of the long prediction at the decision minus the same
    /// evaluated with the normal horizon when the follower's own set-up window opens (dry mode only).
    pub drifts: Vec<(f32, f32)>,
    /// Drift pairs lost: [window prediction None, zone gone, follower gone, zone changed].
    pub drift_none: [u32; 4],
    /// Telemetry of refusals without a prediction: the follower's time to the apex [s] by a plain
    /// distance / speed (the cover's horizon is 15 s).
    pub no_pred_t_apex: Vec<f32>,
    /// Cover events (capped).
    pub events: Vec<CoverEvent>,
}

/// One decision's prediction (metres; the sigma is the apex one of `own_sigma_m`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverSample {
    /// `M` at the apex and at the meet [m].
    pub m_apex: f64,
    /// See `m_apex`.
    pub m_meet: f64,
    /// `own_sigma_m` of the prediction [m].
    pub sigma: f64,
    /// The defender's `defending_skill`.
    pub skill: f64,
    /// The paths were already in conflict at the window's entry.
    pub entry_in_path: bool,
    /// The apex step of the prediction (0.1 s each).
    pub k_apex: i32,
}

/// A decision waiting for the follower's own window (dry-mode drift measurement).
#[derive(Clone, Copy, Debug)]
struct Pending {
    key: i64,
    opponent: u32,
    m_apex: f64,
    m_meet: f64,
}

#[derive(Clone, Copy, Debug)]
struct Cover {
    offset: f64,
    opponent: u32,
    /// Station of the own braking point.
    brake_s: f64,
    /// Station of the apex of the zone.
    apex_s: f64,
    /// The inside side (+1 left).
    sign: f64,
    /// After the braking point (contract amendment 2): the absolute lateral position held until the line comes to it.
    hold_t: Option<f64>,
    /// 3c: g = d_apex - l_ret - margin has been positive since the hold began.
    armed: bool,
}

/// The defender's cover (per driver).
#[derive(Clone, Debug, Default)]
pub(crate) struct Defence {
    mode: u8,
    active: Option<Cover>,
    done_key: Option<i64>,
    pending: Option<Pending>,
    odo: f64,
    pub counters: DefenceCounters,
}

pub(crate) struct DefenceInput<'a> {
    pub tick: u64,
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    pub corridor: &'a Corridor,
    pub profile: &'a SpeedProfile,
    pub s: f64,
    pub t: f64,
    pub v: f64,
    pub ego_half_length: f64,
    pub ego_half_width: f64,
    pub defending_skill: f64,
    /// All perceived cars (`ds` relative to the ego, negative behind).
    pub cars: &'a [PerceivedCar],
    pub ctx: &'a CoverCtx<'a>,
    /// Avoidance, yielding, pit, retirement, a hazard, an attack of its own, a rejoin: no cover.
    pub blocked: bool,
    /// The car is lapping, or being lapped (not a fight).
    pub lapping: &'a dyn Fn(u32) -> bool,
    pub apex_end: bool,
}

impl Defence {
    pub(crate) fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
    }

    pub(crate) fn mode(&self) -> u8 {
        self.mode
    }

    fn record(&mut self, kind: u8, i: &DefenceInput<'_>, opponent: u32, offset: f64, m: (f64, f64), d_brake: f64) {
        if self.counters.events.len() < EVENTS_MAX {
            self.counters.events.push(CoverEvent {
                kind,
                tick: i.tick,
                opponent,
                s: i.s,
                v: i.v,
                offset,
                m_apex_sigma: m.0,
                m_meet_sigma: m.1,
                d_brake,
            });
        }
    }

    /// A car beside on the line side of the cover (an early return would move toward it).
    fn return_blocked(&mut self, i: &DefenceInput<'_>, c: &Cover) -> bool {
        let t_line = i.trajectory.t_at(i.track.wrap_s(i.s));
        let (lo, hi) = (i.t.min(t_line), i.t.max(t_line));
        let busy = i.cars.iter().any(|x| {
            x.ds.abs() < x.half_length + i.ego_half_length + 2.0 && x.t > lo - x.half_width - 0.6 && x.t < hi + x.half_width + 0.6 && x.id != u32::MAX
        });
        let _ = c;
        if busy {
            self.counters.return_held += 1;
        }
        busy
    }

    /// One tick: the lateral target offset the cover asks for, if any.
    pub(crate) fn step(&mut self, i: &DefenceInput<'_>) -> Option<f64> {
        if self.mode == 0 {
            return None;
        }
        let track = i.track;
        self.odo += i.v.max(0.0) * SIM_DT;
        let v = i.v.max(1.0);
        if let Some(c) = self.active {
            let d_b = track.signed_delta_s(track.wrap_s(i.s), c.brake_s);
            let f = i.cars.iter().find(|x| x.id == c.opponent);
            let behind_gap = f.map(|f| -f.ds - f.half_length - i.ego_half_length);
            let gone = match behind_gap {
                None => true,
                Some(g) => !(f.is_some_and(|f| f.ds < 0.0)) || g > RELEASE_GAP_S * v || (i.lapping)(c.opponent),
            };
            if i.blocked {
                self.active = None;
                self.counters.released_early += 1;
                self.record(2, i, c.opponent, c.offset, (f64::NAN, f64::NAN), d_b);
                return None;
            }
            if c.hold_t.is_some() {
                // Amendment 3b: past the braking point the constant offset is held (the planner keeps a completed
                // path); the return starts so that it ends 20 m before the apex, never toward an overlapping car.
                let d_a = track.signed_delta_s(track.wrap_s(i.s), c.apex_s);
                let l_ret = offset_transition_length(c.offset, i.v.max(1.0), i.ctx.reaction_time, i.ctx.envelope);
                let g = d_a - l_ret - RETURN_MARGIN_BEFORE_APEX_M;
                let armed = c.armed || g > 0.0;
                if armed != c.armed {
                    self.active = Some(Cover { armed, ..c });
                }
                if (armed && g <= 0.0) || (!armed && d_a <= l_ret) {
                    let held = self.return_blocked(i, &c);
                    if !held || d_a <= l_ret {
                        if held || !armed {
                            self.counters.return_late += 1;
                        }
                        self.active = None;
                        self.counters.released_end += 1;
                        self.record(3, i, c.opponent, c.offset, (f64::NAN, f64::NAN), d_b);
                        return None;
                    }
                }
                return Some(c.offset);
            }
            if gone && !self.return_blocked(i, &c) {
                self.active = None;
                self.counters.released_early += 1;
                self.record(2, i, c.opponent, c.offset, (f64::NAN, f64::NAN), d_b);
                return None;
            }
            if d_b <= 0.0 {
                // The braking point: hold the lateral position (no return toward the follower).
                self.active = Some(Cover { hold_t: Some(i.t), armed: false, ..c });
                self.counters.released_brake += 1;
                self.record(1, i, c.opponent, c.offset, (f64::NAN, f64::NAN), d_b);
                return Some(c.offset);
            }
            return Some(c.offset);
        }
        if let Some(p) = self.pending {
            // Dry mode: the same prediction at the follower's own window, for the drift constants.
            let s0 = track.wrap_s(i.s);
            let zone = heavy_zone_ahead(track, i.profile, s0, i.apex_end);
            let f = i.cars.iter().find(|x| x.id == p.opponent && x.ds < 0.0);
            match (zone, f) {
                (Some((d0, d1)), Some(f)) if braking_zone_key(track, i.profile, s0 + d0) == p.key => {
                    if d0 - f.ds <= f.s_dot.max(1.0) * T_SETUP_S {
                        let sign = if corner_ahead(track, i.trajectory, s0, d0, d1).inside_sign < 0.0 { -1.0 } else { 1.0 };
                        match cover_eval(i.ctx, f, sign, d0, crate::ownership::OWN_STEPS_PUB) {
                            Some(o) => self.counters.drifts.push(((p.m_apex - o.m_apex) as f32, (p.m_meet - o.m_meet) as f32)),
                            None => self.counters.drift_none[0] += 1,
                        }
                        self.pending = None;
                    }
                }
                (None, _) => {
                    self.counters.drift_none[1] += 1;
                    self.pending = None;
                }
                (_, None) => {
                    self.counters.drift_none[2] += 1;
                    self.pending = None;
                }
                _ => {
                    self.counters.drift_none[3] += 1;
                    self.pending = None;
                }
            }
        }
        if i.blocked || self.odo < track.length() {
            self.counters.refused[0] += 1;
            return None;
        }
        let s = track.wrap_s(i.s);
        if i.trajectory.curvature_at(s).abs() >= KAPPA_STRAIGHT {
            self.counters.refused[1] += 1;
            return None;
        }
        let Some((d0, d1)) = heavy_zone_ahead(track, i.profile, s, i.apex_end) else {
            self.counters.refused[1] += 1;
            return None;
        };
        let key = braking_zone_key(track, i.profile, s + d0);
        if self.done_key == Some(key) {
            return None;
        }
        // The follower: the nearest car behind within the following gap, overlapping the defender's path.
        let (_, own_hw) = projected_half_extents(i.ego_half_length, i.ego_half_width, 0.0);
        let follower = i
            .cars
            .iter()
            .filter(|c| c.ds < 0.0 && !(i.lapping)(c.id))
            .filter(|c| {
                let gap = -c.ds - c.half_length - i.ego_half_length;
                let (_, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                gap <= FOLLOW_GAP_S * v && (c.t - i.t).abs() < own_hw + c_hw + IN_PATH_SLACK_M
            })
            .max_by(|a, b| a.ds.total_cmp(&b.ds));
        let Some(f) = follower else {
            self.counters.refused[2] += 1;
            return None;
        };
        let corner = corner_ahead(track, i.trajectory, s, d0, d1);
        let sign = if corner.inside_sign < 0.0 { -1.0 } else { 1.0 };
        // Room: the inside limit along the straight to the braking point, less the body and the margin.
        let mut room = f64::INFINITY;
        let mut x = 0.0;
        while x <= d0 {
            let e = track.wrap_s(s + x);
            let (right, left) = i.corridor.limit_bounds(e);
            let bound = if sign > 0.0 { left } else { right };
            room = room.min(sign * (bound - i.trajectory.t_at(e)));
            x += 20.0;
        }
        let room = room - (i.ego_half_width + ENGAGEMENT_LIMIT_MARGIN_M);
        let q_l = i.t - i.trajectory.t_at(s);
        // Amendment 3: a partial cover. The defender moves only as far as keeps the follower's body overlapping its own
        // by COVER_KEEP_OVERLAP_M, so the follower stays behind the defender's line.
        let (_, f_hw) = projected_half_extents(f.half_length, f.half_width, f.yaw_rel);
        let q_f = f.t - i.trajectory.t_at(s);
        let keep = sign * q_f + own_hw + f_hw - COVER_KEEP_OVERLAP_M;
        let mag = room.min(COVER_MAX_M).min(keep);
        let target = sign * mag;
        if sign * (target - q_l) < COVER_MIN_GAIN_M {
            self.counters.refused[5] += 1;
            return None;
        }
        // The window: the move is complete before the follower's own set-up window opens.
        let l = offset_transition_length(target - q_l, v, i.ctx.reaction_time, i.ctx.envelope);
        let earliest = v * T_SETUP_S + l;
        if d0 > earliest + WINDOW_WIDTH_S * v {
            return None; // not yet
        }
        if d0 < earliest {
            self.done_key = Some(key);
            self.counters.refused[7] += 1;
            return None;
        }
        // Gate G (3b): the return from the held offset, started at the planner's own length, ends 20 m before the apex.
        let apex_s = crate::ownership::apex_station(track, i.profile, track.wrap_s(s + d0)).unwrap_or(track.wrap_s(s + d1));
        {
            let brake_s = track.wrap_s(s + d0);
            let d_apex = track.signed_delta_s(brake_s, apex_s).rem_euclid(track.length());
            let mut ok = false;
            let mut x = 0.0;
            while x <= d_apex {
                let v_x = i.profile.v_at(track.wrap_s(brake_s + x)).max(1.0);
                let l_ret = offset_transition_length(target, v_x, i.ctx.reaction_time, i.ctx.envelope);
                if d_apex - x - l_ret - RETURN_MARGIN_BEFORE_APEX_M > 0.0 {
                    ok = true;
                    break;
                }
                x += 1.0;
            }
            if !ok {
                self.done_key = Some(key);
                self.counters.refused[8] += 1;
                return None;
            }
        }
        // Traffic: nobody else (not the follower) on the way to the inside.
        let lo = q_l.min(target) - 2.0 * i.ego_half_width - 0.6;
        let hi = q_l.max(target) + 2.0 * i.ego_half_width + 0.6;
        let busy = i.cars.iter().any(|c| {
            c.id != f.id && c.ds.abs() < TRAFFIC_SPAN_M && {
                let q_c = c.t - i.trajectory.t_at(track.wrap_s(s + c.ds));
                q_c >= lo && q_c <= hi
            }
        });
        if busy {
            self.counters.refused[6] += 1;
            return None;
        }
        let Some(o) = cover_eval(i.ctx, f, sign, d0, COVER_STEPS) else {
            self.done_key = Some(key);
            self.counters.refused[3] += 1;
            if self.counters.no_pred_t_apex.len() < SAMPLES_MAX {
                let t_apex = crate::ownership::apex_station(track, i.profile, s)
                    .map_or(f64::NAN, |a| (track.signed_delta_s(track.wrap_s(s + f.ds), a)) / f.s_dot.max(1.0));
                self.counters.no_pred_t_apex.push(t_apex as f32);
            }
            return None;
        };
        self.counters.decisions += 1;
        self.done_key = Some(key);
        let skill = i.defending_skill.clamp(0.0, 1.0);
        if self.counters.samples.len() < SAMPLES_MAX {
            self.counters.samples.push(CoverSample {
                m_apex: o.m_apex,
                m_meet: o.m_meet,
                sigma: o.sigma,
                skill,
                entry_in_path: o.entry_in_path,
                k_apex: o.dbg.k_apex,
            });
        }
        if self.mode == 1 {
            self.pending = Some(Pending { key, opponent: f.id, m_apex: o.m_apex, m_meet: o.m_meet });
        }
        // Amendment 1: the follower's own-window prediction is the long one less the registered drift bias, with
        // the drift spread added to the sigma. theta = lerp(+1 sigma_c, -2 sigma_c, defending_skill).
        let sigma_a = (o.sigma * o.sigma + COVER_DRIFT_SIGMA_APEX_M * COVER_DRIFT_SIGMA_APEX_M).sqrt();
        let sigma_m = (o.sigma * o.sigma + COVER_DRIFT_SIGMA_MEET_M * COVER_DRIFT_SIGMA_MEET_M).sqrt();
        let (m_apex_c, m_meet_c) = (o.m_apex - COVER_DRIFT_BIAS_APEX_M, o.m_meet - COVER_DRIFT_BIAS_MEET_M);
        let m = (m_apex_c / sigma_a, m_meet_c / sigma_m);
        if o.entry_in_path || m_apex_c < (1.0 - 3.0 * skill) * sigma_a || m_meet_c < (1.0 - 3.0 * skill) * sigma_m {
            self.counters.refused[4] += 1;
            return None;
        }
        if self.mode < 2 {
            return None;
        }
        self.active = Some(Cover { offset: target, opponent: f.id, brake_s: track.wrap_s(s + d0), apex_s, sign, hold_t: None, armed: false });
        self.counters.started += 1;
        self.record(0, i, f.id, target, m, d0);
        Some(target)
    }
}
