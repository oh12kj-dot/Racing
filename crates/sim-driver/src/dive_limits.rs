//! Overtaking v3 G2, Amendment 2 (`docs/overtaking-v3-g2.md`): the dive goes to the car's limit in the
//! zone. The limit of each heavy braking zone is baked offline (`crates/sim-core/tests/bake_dive_limits.rs`)
//! and handed to the driver by the world as a [`DiveLimits`] table keyed by the braking zone key
//! ([`crate::attack::braking_zone_key`]). A zone without an entry uses [`DIVE_FACTOR_DEFAULT`].
//!
//! The factor is the planner's braking skill while diving: the plan brakes at `f` times the
//! deliverable decel (the `mistake_brake_scale` path of the planner, which already plans beyond the
//! deliverable).

use crate::attack::{braking_zone_key, SCAN_STEP_M};
use crate::engagement::HEAVY_DROP_MPS;
use crate::ownership::apex_station;
use sim_line::SpeedProfile;
use sim_track::Track;

/// The factor of a zone without a baked limit: the deliverable decel (skill 1.0).
pub const DIVE_FACTOR_DEFAULT: f64 = 1.00;

/// A heavy braking zone of a reference profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeavyZone {
    /// [`braking_zone_key`] of the zone's start.
    pub key: i64,
    /// First station of the falling run (the braking point, on the absolute 5 m grid) [m].
    pub start: f64,
    /// The apex ([`apex_station`]) [m].
    pub apex: f64,
}

/// Every heavy braking zone of one lap of `profile`: a falling run of the absolute 5 m grid whose
/// reference speed falls by at least [`HEAVY_DROP_MPS`] between its start and its apex (the set-up
/// attack's test, with the apex of the ownership prediction as the end). Two runs of one corner (a
/// wobbling profile) share the apex.
pub fn heavy_braking_zones(track: &Track, profile: &SpeedProfile) -> Vec<HeavyZone> {
    let count = (track.length() / SCAN_STEP_M).ceil() as i64;
    let falls = |k: i64| {
        let x = k.rem_euclid(count) as f64 * SCAN_STEP_M;
        profile.v_at(track.wrap_s(x + SCAN_STEP_M)) < profile.v_at(track.wrap_s(x)) - 1.0e-6
    };
    let mut out = Vec::new();
    for k in 0..count {
        if !falls(k) || falls(k - 1) {
            continue;
        }
        let start = k as f64 * SCAN_STEP_M;
        let Some(apex) = apex_station(track, profile, start) else {
            continue;
        };
        let reach = track.signed_delta_s(start, apex).rem_euclid(track.length());
        let (v_in, mut v_min) = (profile.v_at(start), profile.v_at(start));
        let mut x = 0.0;
        while x <= reach {
            v_min = v_min.min(profile.v_at(track.wrap_s(start + x)));
            x += SCAN_STEP_M;
        }
        if v_in - v_min >= HEAVY_DROP_MPS {
            out.push(HeavyZone {
                key: braking_zone_key(track, profile, start),
                start,
                apex,
            });
        }
    }
    out
}

/// The baked dive factors of one car: `(braking zone key, factor)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiveLimits {
    entries: Vec<(i64, f64)>,
}

impl DiveLimits {
    /// A table from `(zone key, factor)` pairs.
    pub fn new(entries: Vec<(i64, f64)>) -> Self {
        Self { entries }
    }

    /// The factor of the zone `key`, [`DIVE_FACTOR_DEFAULT`] without an entry.
    pub fn factor(&self, key: i64) -> f64 {
        self.entries
            .iter()
            .find(|e| e.0 == key)
            .map_or(DIVE_FACTOR_DEFAULT, |e| e.1)
    }

    /// The entries (zone key, factor).
    pub fn entries(&self) -> &[(i64, f64)] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_without_an_entry_uses_the_default() {
        let l = DiveLimits::new(vec![(7, 1.15), (9, 1.03)]);
        assert_eq!(l.factor(7), 1.15);
        assert_eq!(l.factor(9), 1.03);
        assert_eq!(l.factor(8), DIVE_FACTOR_DEFAULT);
        assert_eq!(DiveLimits::default().factor(7), 1.00);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
