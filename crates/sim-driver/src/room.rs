//! The defender's room obligation (Phase 5 A+B, B2, `docs/phase-5-overtaking-ab.md`).
//!
//! A racing rule like the side clearance (D4), for every driver: a car X that has a qualifying
//! overlap on this driver (the defender) and runs beside it keeps the room it needs to the end of
//! the corner. Built only from the defender's perceived view (delayed, noisy); nothing is shared.
//!
//! * **Trigger.** X is perceived with `-ds_X <= sum_hl - Q_OVERLAP_M` (its nose at least 1 m past the
//!   defender's tail), is not yet ahead by `sum_hl + COMPLETE_MARGIN_M`, and is laterally separated
//!   by at least the sum of the projected half widths, on the side `sigma`.
//! * **Obligation.** X's line is its current offset held, `q_X = t_X - t_ref(s_X)`; the defender's
//!   target offset must satisfy `sigma (q_X - q_ego) >= required` ([`room_bound`]), with `required =
//!   sum of the projected half widths + SIDE_CLEARANCE_M`. The caller merges the bound into the
//!   side clearance; the body-aware limit bound still wins.
//! * **Release.** X falls back (`-ds_X > sum_hl + SIDE_KEEP_OUT_LONG_MARGIN_M`), is ahead by
//!   `sum_hl + COMPLETE_MARGIN_M`, is lost from the view, or the defender passes the exit of its
//!   next corner plus `HOLD_PROBE_M`. After the last, X does not trigger again until it has left
//!   the trigger zone.
//!
//! **G1** (`docs/overtaking-v3-g1.md`, behind the ownership switch): the defender gives the corner. A
//! follower whose body the defender perceives clear of its own on the inside, in the set-up window of
//! the zone ahead, is a *candidate*; the defender predicts it at the Dive (the ownership prediction
//! with the roles swapped, [`crate::ownership::defender_eval`]) and gives the corner when the follower
//! is predicted not to be behind by more than `z_d sigma` at the meet. The obligation it starts is the
//! one above (the follower's present offset held, plus 0.3 m), with its own trigger and release:
//! the decision is taken again each update until the cars are in the window (the meet), then kept to the
//! exit or until the follower is fully behind (`sum_hl + 2 m`); before the meet it is released when the
//! follower is predicted behind by more than `2 sigma`, in the path of the defender at the window's
//! entry, no longer a candidate or lost. The mirror-rule trigger stays as the fallback.
//!
//! Nothing here draws a random number or writes a vehicle state.

use crate::attack::HOLD_PROBE_M;
use crate::engagement::{COMPLETE_MARGIN_M, MIRROR_MINUS_AXLE_M};
use crate::interaction::{room_bound, EgoBody, Q_OVERLAP_M, SIDE_KEEP_OUT_LONG_MARGIN_M};
use crate::ownership::G1Eval;
use crate::perception::PerceivedCar;
use crate::traffic_gate::projected_half_extents;
use sim_line::Trajectory;
use sim_track::Track;

/// G1: the defender leaves this much more than the required room beside the follower's path [m].
pub(crate) const G1_EXTRA_M: f64 = 0.3;
/// G1: after the meet a conceded obligation ends once the follower is behind by more than the half
/// lengths plus this [m].
pub(crate) const G1_FULLY_BEHIND_M: f64 = 2.0;
/// G1: the follower's decision is evaluated at most every this many updates; in between the last is held.
pub(crate) const G1_EVAL_UPDATES: u64 = 6;

/// Most simultaneous obligations kept.
/// Overtaking fixes F3: an obligation ends on the mirror rule only once the attacker's front axle is
/// this far behind the mirror [m] (about 5 std of the perceived longitudinal noise).
pub(crate) const ROOM_MIRROR_HYST_M: f64 = 0.5;
const MAX_ENTRIES: usize = 4;

#[derive(Clone, Copy, Debug)]
struct Entry {
    id: u32,
    /// Side of X (`+1` left).
    sigma: f64,
    /// Distance still to travel to the end of the obligation [m].
    remaining: f64,
    /// The defender's station at the previous update (wrapped) [m].
    last_s: f64,
    /// The obligation ended at the corner; the entry only blocks a new trigger.
    done: bool,
    seen: bool,
    bounds: (f64, f64),
    /// Started by the G1 decision (not the mirror rule).
    g1: bool,
    /// G1: the cars have met (are in the window): the decision is kept.
    kept: bool,
    /// The follower passed (it is ahead by the pass distance): the end is not a release.
    passed: bool,
}

/// What the defender reads from the tracker this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoomOut {
    /// The `(lower, upper)` track-local bounds on the lateral target (infinite without one).
    pub bounds: (f64, f64),
    /// At least one obligation is held.
    pub active: bool,
}

/// The defender's frame.
pub(crate) struct RoomCtx<'a> {
    pub track: &'a Track,
    pub trajectory: &'a Trajectory,
    /// Perceived ego station [m].
    pub ego_s: f64,
    /// Perceived ego lateral position [m].
    pub ego_t: f64,
    /// The ego's body.
    pub ego: EgoBody,
    /// The clearance over the half widths the defender leaves (Amendment R1:
    /// [`crate::risk::room_clearance_m`]; `SIDE_CLEARANCE_M` at risk 0).
    pub room_clearance: f64,
    /// G1 (ownership on): the defender's view of a follower, `None` with the switch off.
    pub g1: Option<&'a dyn Fn(&PerceivedCar) -> G1Eval>,
}

/// G1 counters (drained by the driver into the engagement counters).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct G1Counts {
    /// Concessions made.
    pub concede: u32,
    /// Concessions released before the exit.
    pub released: u32,
    /// Candidates not given the corner.
    pub no_concede: u32,
}

/// The obligations a driver holds as a defender.
#[derive(Default)]
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct RoomTracker {
    entries: Vec<Entry>,
    /// Overtaking v2 6.21 M: room only while the attacker's front axle is at the defender's mirror.
    mirror_rule: bool,
    /// G1 switch.
    g1: bool,
    /// Updates so far (the clock of the G1 evaluation hold).
    calls: u64,
    /// G1: `(id, call, evaluation)` of the followers evaluated, held for [`G1_EVAL_UPDATES`] updates.
    g1_cache: Vec<(u32, u64, G1Eval)>,
    /// G1: the candidates already counted (`concede` or `no_concede`) in their present episode.
    g1_counted: Vec<u32>,
    counts: G1Counts,
}

impl RoomTracker {
    /// G1: the counters since the last call.
    pub(crate) fn take_g1_counts(&mut self) -> G1Counts {
        std::mem::take(&mut self.counts)
    }

    /// G1: a conceded obligation is held now.
    pub(crate) fn g1_active(&self) -> bool {
        self.entries.iter().any(|e| e.g1 && !e.done)
    }

    /// The evaluation of `c`, held for [`G1_EVAL_UPDATES`] updates.
    fn g1_eval(&mut self, f: &dyn Fn(&PerceivedCar) -> G1Eval, c: &PerceivedCar) -> G1Eval {
        if let Some(h) = self.g1_cache.iter().find(|h| h.0 == c.id) {
            if self.calls.saturating_sub(h.1) < G1_EVAL_UPDATES {
                return h.2;
            }
        }
        let ev = f(c);
        self.g1_cache.retain(|h| h.0 != c.id);
        self.g1_cache.push((c.id, self.calls, ev));
        ev
    }

    /// The cars whose room obligation is held now (the defender's engagement pairs).
    /// Overtaking v2 6.21 M (behind the overtaking switch; default off, bitwise).
    pub(crate) fn set_mirror_rule(&mut self, on: bool) {
        self.mirror_rule = on;
    }

    /// G1 (overtaking v3, behind the ownership switch; default off, bitwise).
    pub(crate) fn set_g1(&mut self, on: bool) {
        self.g1 = on;
        if !on {
            self.entries.retain(|e| !e.g1);
            self.g1_cache.clear();
            self.g1_counted.clear();
        }
    }

    pub(crate) fn g1_enabled(&self) -> bool {
        self.g1
    }

    pub(crate) fn held_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.iter().filter(|e| !e.done).map(|e| e.id)
    }

    /// One update from the view (`cars` in any order). `corner_exit` is the distance from the ego
    /// to the exit of its next corner; it is called at most once, when an obligation starts.
    pub(crate) fn update(
        &mut self,
        cars: impl Iterator<Item = PerceivedCar>,
        ctx: &RoomCtx<'_>,
        corner_exit: &dyn Fn() -> Option<f64>,
    ) -> RoomOut {
        let track = ctx.track;
        self.calls += 1;
        let s_ego = track.wrap_s(ctx.ego_s);
        let (ego_hl, ego_hw) =
            projected_half_extents(ctx.ego.half_length, ctx.ego.half_width, ctx.ego.yaw_rel);
        for e in &mut self.entries {
            e.seen = false;
            let advance = track.signed_delta_s(e.last_s, s_ego);
            e.last_s = s_ego;
            e.remaining -= advance;
            if e.remaining <= 0.0 {
                e.done = true;
            }
        }
        let t_ref_ego = ctx.trajectory.t_at(s_ego);
        let mut exit_cache: Option<Option<f64>> = None;
        let mut candidates: Vec<u32> = Vec::new();
        let g1 = ctx.g1.filter(|_| self.g1);
        for c in cars {
            let (c_hl, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let sum_hl = ego_hl + c_hl;
            let lateral = c.t - ctx.ego_t;
            let required = ego_hw + c_hw + ctx.room_clearance;
            // M: X's front axle at or ahead of this car's mirror (`c.ds` is X relative to the ego).
            let mirror_ds = ego_hl - c_hl - MIRROR_MINUS_AXLE_M;
            let mirror = c.ds >= mirror_ds;
            // G1: the meet is reached when the follower is within the fully-behind distance of the
            // defender (bumper gap under 2 m, or beside it) and not yet passed.
            let met = c.ds >= -(sum_hl + G1_FULLY_BEHIND_M) && c.ds < sum_hl + COMPLETE_MARGIN_M;
            if let Some(i) = self.entries.iter().position(|e| e.id == c.id) {
                let (is_g1, kept) = (self.entries[i].g1, self.entries[i].kept);
                let mut released = false;
                if is_g1 {
                    if met {
                        // The cars have met: the decision is kept from here.
                        self.entries[i].kept = true;
                    } else if !kept {
                        // Before the meet it is decided again.
                        released = match g1 {
                            Some(f) => {
                                let ev = self.g1_eval(f, &c);
                                candidates.push(c.id);
                                !ev.candidate || ev.release
                            }
                            None => true,
                        };
                    }
                }
                let fell_back = if is_g1 {
                    released || (self.entries[i].kept && -c.ds > sum_hl + G1_FULLY_BEHIND_M)
                } else {
                    -c.ds > sum_hl + SIDE_KEEP_OUT_LONG_MARGIN_M
                        || (self.mirror_rule && c.ds < mirror_ds - ROOM_MIRROR_HYST_M)
                };
                let passed = c.ds >= sum_hl + COMPLETE_MARGIN_M;
                let e = &mut self.entries[i];
                if passed {
                    e.passed = true;
                }
                if fell_back || passed {
                    continue; // not seen: removed below
                }
                e.seen = true;
                let q_x = c.t - ctx.trajectory.t_at(track.wrap_s(ctx.ego_s + c.ds));
                let extra = if e.g1 { G1_EXTRA_M } else { 0.0 };
                e.bounds = room_bound(e.sigma, q_x, t_ref_ego, required + extra);
                continue;
            }
            // G1: a follower clear on the inside in the window of the zone ahead; the corner is given
            // when it is predicted to own it.
            if let Some(f) = g1 {
                let ev = self.g1_eval(f, &c);
                if ev.candidate {
                    candidates.push(c.id);
                    if ev.give && !ev.release && self.entries.len() < MAX_ENTRIES {
                        if let Some(exit) = *exit_cache.get_or_insert_with(corner_exit) {
                            let sigma = if lateral > 0.0 { 1.0 } else { -1.0 };
                            let q_x = c.t - ctx.trajectory.t_at(track.wrap_s(ctx.ego_s + c.ds));
                            self.entries.push(Entry {
                                id: c.id,
                                sigma,
                                remaining: exit + HOLD_PROBE_M,
                                last_s: s_ego,
                                done: false,
                                seen: true,
                                bounds: room_bound(sigma, q_x, t_ref_ego, required + G1_EXTRA_M),
                                g1: true,
                                kept: met,
                                passed: false,
                            });
                            self.counts.concede += 1;
                            if !self.g1_counted.contains(&c.id) {
                                self.g1_counted.push(c.id);
                            }
                            continue;
                        }
                    }
                    if !self.g1_counted.contains(&c.id) {
                        self.g1_counted.push(c.id);
                        self.counts.no_concede += 1;
                    }
                }
            }
            let reached = if self.mirror_rule {
                mirror
            } else {
                -c.ds <= sum_hl - Q_OVERLAP_M
            };
            let in_zone = reached && c.ds < sum_hl + COMPLETE_MARGIN_M;
            if !(in_zone && lateral.abs() >= ego_hw + c_hw) || self.entries.len() >= MAX_ENTRIES {
                continue;
            }
            let Some(exit) = *exit_cache.get_or_insert_with(corner_exit) else {
                continue;
            };
            let sigma = if lateral > 0.0 { 1.0 } else { -1.0 };
            let q_x = c.t - ctx.trajectory.t_at(track.wrap_s(ctx.ego_s + c.ds));
            self.entries.push(Entry {
                id: c.id,
                sigma,
                remaining: exit + HOLD_PROBE_M,
                last_s: s_ego,
                done: false,
                seen: true,
                bounds: room_bound(sigma, q_x, t_ref_ego, required),
                g1: false,
                kept: false,
                passed: false,
            });
        }
        // G1 bookkeeping: an episode ends with the candidate; a concession that ended without a pass
        // or its exit was released (the follower predicted behind, no longer a candidate, or lost).
        if g1.is_some() || !self.g1_counted.is_empty() {
            self.g1_counted.retain(|id| candidates.contains(id));
            self.g1_cache
                .retain(|h| self.calls.saturating_sub(h.1) < G1_EVAL_UPDATES);
        }
        for e in &self.entries {
            if !e.seen && e.g1 && !e.done && !e.passed {
                self.counts.released += 1;
            }
        }
        self.entries.retain(|e| e.seen);
        let mut out = RoomOut {
            bounds: (f64::NEG_INFINITY, f64::INFINITY),
            active: false,
        };
        for e in self.entries.iter().filter(|e| !e.done) {
            out.bounds.0 = out.bounds.0.max(e.bounds.0);
            out.bounds.1 = out.bounds.1.min(e.bounds.1);
            out.active = true;
        }
        out
    }
}

/// Whether the lateral target `t` breaks the room `bounds` (beyond a 1 nm tolerance): after the
/// body-aware limit bound has had its say, this is a room conflict (the limit bound won).
pub(crate) fn room_violated(t: f64, bounds: (f64, f64)) -> bool {
    t < bounds.0 - 1e-9 || t > bounds.1 + 1e-9
}

#[cfg(test)]
mod tests;

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
