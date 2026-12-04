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
//! Nothing here draws a random number or writes a vehicle state.

use crate::attack::HOLD_PROBE_M;
use crate::engagement::{COMPLETE_MARGIN_M, MIRROR_MINUS_AXLE_M};
use crate::interaction::{room_bound, EgoBody, Q_OVERLAP_M, SIDE_KEEP_OUT_LONG_MARGIN_M};
use crate::perception::PerceivedCar;
use crate::traffic_gate::projected_half_extents;
use sim_line::Trajectory;
use sim_track::Track;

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
}

/// The obligations a driver holds as a defender.
#[derive(Default)]
pub(crate) struct RoomTracker {
    entries: Vec<Entry>,
    /// Overtaking v2 6.21 M: room only while the attacker's front axle is at the defender's mirror.
    mirror_rule: bool,
}

impl RoomTracker {
    /// The cars whose room obligation is held now (the defender's engagement pairs).
    /// Overtaking v2 6.21 M (behind the overtaking switch; default off, bitwise).
    pub(crate) fn set_mirror_rule(&mut self, on: bool) {
        self.mirror_rule = on;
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
        for c in cars {
            let (c_hl, c_hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
            let sum_hl = ego_hl + c_hl;
            let lateral = c.t - ctx.ego_t;
            let required = ego_hw + c_hw + ctx.room_clearance;
            // M: X's front axle at or ahead of this car's mirror (`c.ds` is X relative to the ego).
            let mirror_ds = ego_hl - c_hl - MIRROR_MINUS_AXLE_M;
            let mirror = c.ds >= mirror_ds;
            if let Some(e) = self.entries.iter_mut().find(|e| e.id == c.id) {
                let fell_back = -c.ds > sum_hl + SIDE_KEEP_OUT_LONG_MARGIN_M
                    || (self.mirror_rule && c.ds < mirror_ds - ROOM_MIRROR_HYST_M);
                let passed = c.ds >= sum_hl + COMPLETE_MARGIN_M;
                if fell_back || passed {
                    continue; // not seen: removed below
                }
                e.seen = true;
                let q_x = c.t - ctx.trajectory.t_at(track.wrap_s(ctx.ego_s + c.ds));
                e.bounds = room_bound(e.sigma, q_x, t_ref_ego, required);
                continue;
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
            });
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
