//! Risk appetite (Phase 5 A+B Amendment R1, `docs/phase-5-overtaking-ab.md`).
//!
//! `r = saturate(0.6 risk_tolerance + 0.4 aggression)` is fixed per driver. It scales margins
//! only **inside an engagement pair**: the attacker and its latched opponent, or a defender and a
//! car that triggers its room obligation. Every other car keeps the full margins. There is no
//! new randomness: the uncertainty that turns a thin margin into contact is the existing seeded
//! perception noise and mistake bias.
//!
//! Every function goes from the unchanged A+B value at `r = 0` (bitwise: each factor is exactly
//! `1.0` there) to the smallest risk margin at `r = 1`.

use crate::attack::W_TWO_EXTRA_M;
use crate::interaction::{Q_OVERLAP_M, SIDE_CLEARANCE_M};
use crate::predictive::D_PRED_M;

/// The risk appetite from the driver model, in `[0, 1]`.
pub(crate) fn risk_appetite(risk_tolerance: f64, aggression: f64) -> f64 {
    (0.6 * risk_tolerance + 0.4 * aggression).clamp(0.0, 1.0)
}

/// Side clearance to a paired car: `0.6 m (1 - 0.5 r)` (0.3 m at `r = 1`).
pub(crate) fn side_clearance_m(r: f64) -> f64 {
    SIDE_CLEARANCE_M * (1.0 - 0.5 * r)
}

/// The defender's room clearance over the half widths: `max(0.1, 0.6 - 0.5 r_def)` (0.1 m at
/// `r = 1`); the defender may squeeze.
pub(crate) fn room_clearance_m(r_def: f64) -> f64 {
    (SIDE_CLEARANCE_M - 0.5 * r_def).max(0.1)
}

/// The attacker's own qualifying-overlap threshold: `1.0 m (1 - 0.6 r_att)` (0.4 m at `r = 1`).
/// The defender's room trigger keeps `Q_OVERLAP_M`; the mismatch is the dive misjudgement.
pub(crate) fn q_overlap_attacker_m(r_att: f64) -> f64 {
    Q_OVERLAP_M * (1.0 - 0.6 * r_att)
}

/// The margin of the conflict bound `v_X` in place of `D_PRED_M`: `1.0 m (1 - 0.7 r_att)`
/// (0.3 m at `r = 1`).
pub(crate) fn v_x_margin_m(r_att: f64) -> f64 {
    D_PRED_M * (1.0 - 0.7 * r_att)
}

/// The extra width of `two_wide_ok`: `1.4 m (1 - 0.5 r_att)` (0.7 m at `r = 1`).
pub(crate) fn two_wide_extra_m(r_att: f64) -> f64 {
    W_TWO_EXTRA_M * (1.0 - 0.5 * r_att)
}

/// The desired time gap behind the engagement opponent (Phase 5 GT-style design, G2):
/// `0.20 s - 0.10 s r` (0.10 s at `r = 1`), in Pressure, Attack, Alongside and Abort.
pub(crate) fn pair_time_gap(r: f64) -> f64 {
    0.20 - 0.10 * r
}

/// The mirror braking factor `k_b = 0.8 + 0.2 r` of the expectation of the opponent (G1): at
/// `r = 0` the lead is assumed to brake like the earliest-braking driver, at `r = 1` at the
/// latest physically planned point.
pub(crate) fn pair_k_b(r: f64) -> f64 {
    0.8 + 0.2 * r
}

/// The predicted gap kept to the pair opponent: `D_PRED_M (1 - 0.7 r)`, 1.0 to 0.3 m (G1).
pub(crate) fn pair_d_pred(r: f64) -> f64 {
    v_x_margin_m(r)
}

/// The factor on the planner's braking decel `a_min` on the attack line (Attack and Alongside
/// only): `1 + 0.05 r_att` (1.05 at `r = 1`). It never touches `v_cap`.
pub(crate) fn late_braking_factor(r_att: f64) -> f64 {
    1.0 + 0.05 * r_att
}

/// The cars a driver is paired with this tick (an attacker's latched opponent, the cars whose
/// room obligation it holds as a defender) and its side clearance to them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PairClearance {
    /// Side clearance to a paired car [m].
    pub clearance: f64,
    ids: [u32; PairClearance::CAP],
    len: usize,
}

impl PairClearance {
    /// Most paired cars kept (one opponent and the room entries).
    pub(crate) const CAP: usize = 5;

    /// No pair: every car keeps the full clearance.
    #[cfg(test)]
    pub(crate) const NONE: PairClearance = PairClearance {
        clearance: SIDE_CLEARANCE_M,
        ids: [0; PairClearance::CAP],
        len: 0,
    };

    /// A pair set with the clearance of risk appetite `r`.
    pub(crate) fn new(r: f64) -> PairClearance {
        PairClearance {
            clearance: side_clearance_m(r),
            ids: [0; PairClearance::CAP],
            len: 0,
        }
    }

    /// Adds a paired car (ignored beyond the capacity).
    pub(crate) fn push(&mut self, id: u32) {
        if self.len < Self::CAP && !self.ids[..self.len].contains(&id) {
            self.ids[self.len] = id;
            self.len += 1;
        }
    }

    /// The side clearance to car `id`: the risk clearance for a paired car, the full
    /// `SIDE_CLEARANCE_M` otherwise.
    pub(crate) fn for_car(&self, id: u32) -> f64 {
        if self.ids[..self.len].contains(&id) {
            self.clearance
        } else {
            SIDE_CLEARANCE_M
        }
    }
}

#[cfg(test)]
mod tests;
