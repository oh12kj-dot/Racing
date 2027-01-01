//! The dive limit of each heavy braking zone (`docs/overtaking-v3-g2.md`, Amendment 2), baked by
//! `tests/bake_dive_limits.rs` (the data below the marker; the code above it is kept by the bake tool).
//!
//! An entry holds the hashes of the track, the spec, the tyre mode and the racing line it was measured on.
//! A car whose track, spec, tyre or line has no entry gets an error (like `generate_optimal`); a zone
//! without an entry in a table is not limited: 1.00 (the deliverable decel).

use crate::racing_line::{line_hash, spec_hash, track_hash, tyre_hash, RacingLine};
use sim_driver::DiveLimits;
use sim_track::Track;
use sim_vehicle::{CombinedSlip, VehicleParams};

/// Caps on the baked value of a zone (G2 amendment 3 of `docs/overtaking-v3-g2.md`), kept here above the
/// bake marker so a re-bake does not remove them: `(first key, last key, cap)`. Zone keys are the braking
/// point on the 5 m grid. T3 (braking point about 1770-1800 m, keys 350-366): the baked 1.30 is the top of
/// the bake's search range, not a measured limit, so the Dive uses 1.15 (the prototype's value) there until a
/// re-bake with a higher range finds the real limit. The other zones are untouched.
pub(crate) const ZONE_CAPS: &[(i64, i64, f64)] = &[(350, 366, 1.15)];

/// The factor of the zone `key` after the caps of [`ZONE_CAPS`].
fn capped(caps: &[(i64, i64, f64)], key: i64, factor: f64) -> f64 {
    caps.iter()
        .filter(|c| (c.0..=c.1).contains(&key))
        .fold(factor, |f, c| f.min(c.2))
}

/// The baked limits of one track, spec, tyre mode and line.
pub(crate) struct BakedDiveLimits {
    /// [`track_hash`].
    pub track: u64,
    /// [`spec_hash`].
    pub spec: u64,
    /// [`tyre_hash`].
    pub tyre: u64,
    /// [`line_hash`].
    pub line: u64,
    /// `(braking zone key, factor)`.
    pub zones: &'static [(i64, f64)],
}

struct DiveTable<'a> {
    entries: &'a [BakedDiveLimits],
    caps: &'a [(i64, i64, f64)],
    uses_course_spec: bool,
}

const DIVE_TABLES: &[DiveTable<'static>] = &[
    DiveTable {
        entries: LIMITS,
        caps: ZONE_CAPS,
        uses_course_spec: false,
    },
    DiveTable {
        entries: crate::hayakaze_bakes::LIMITS,
        caps: &[],
        uses_course_spec: true,
    },
    DiveTable {
        entries: crate::tsuzura_bakes::LIMITS,
        caps: &[],
        uses_course_spec: true,
    },
    DiveTable {
        entries: crate::akarimachi_bakes::LIMITS,
        caps: &[],
        uses_course_spec: true,
    },
    DiveTable {
        entries: crate::yamabiko_bakes::LIMITS,
        caps: &[],
        uses_course_spec: true,
    },
];

/// Hash for new circuit braking tables. Fuel consumption calibration changes
/// these two coefficients, which do not enter the braking or tyre model.
#[doc(hidden)]
pub fn course_dive_spec_hash(params: &VehicleParams) -> u64 {
    let mut params = params.clone();
    params.fuel.thermal_efficiency = 1.0;
    params.fuel.idle_flow_kg_s = 0.0;
    spec_hash(&params)
}

/// Exactly one entry must match all four hashes.
fn lookup<'a>(
    tables: &[DiveTable<'a>],
    track: u64,
    spec: u64,
    course_spec: u64,
    tyre: u64,
    line: u64,
) -> Result<(&'a BakedDiveLimits, &'a [(i64, i64, f64)]), String> {
    let mut matching = tables.iter().flat_map(|table| {
        let spec = if table.uses_course_spec {
            course_spec
        } else {
            spec
        };
        table
            .entries
            .iter()
            .filter(move |e| e.track == track && e.spec == spec && e.tyre == tyre && e.line == line)
            .map(|entry| (entry, table.caps))
    });
    let found = matching.next().ok_or_else(|| {
        format!(
            "no baked dive limits for track {track:#018x} spec {spec:#018x} tyre {tyre:#018x} line {line:#018x}"
        )
    })?;
    if matching.next().is_some() {
        return Err(format!(
            "duplicate baked dive limits for track {track:#018x} spec {spec:#018x} tyre {tyre:#018x} line {line:#018x}"
        ));
    }
    Ok(found)
}

/// The table a car of `params` on `line` uses on `track` with the tyre mode `mode`. An error on a hash
/// mismatch (no entry); a zone without an entry in the table is 1.00 ([`DiveLimits::factor`]).
pub fn dive_limits(
    track: &Track,
    params: &VehicleParams,
    mode: CombinedSlip,
    line: &RacingLine,
) -> Result<DiveLimits, String> {
    let track_key = track_hash(track);
    let course_spec = if DIVE_TABLES.iter().any(|table| {
        table.uses_course_spec && table.entries.iter().any(|entry| entry.track == track_key)
    }) {
        course_dive_spec_hash(params)
    } else {
        0
    };
    let (entry, caps) = lookup(
        DIVE_TABLES,
        track_key,
        spec_hash(params),
        course_spec,
        tyre_hash(mode),
        line_hash(line, track),
    )
    .map_err(|m| format!("{m} ({})", params.name))?;
    Ok(DiveLimits::new(
        entry
            .zones
            .iter()
            .map(|&(k, f)| (k, capped(caps, k, f)))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::load_track;
    use std::path::PathBuf;

    static FIXTURE: &[BakedDiveLimits] = &[
        BakedDiveLimits {
            track: 1,
            spec: 2,
            tyre: 3,
            line: 4,
            zones: &[(10, 1.15), (20, 1.03)],
        },
        BakedDiveLimits {
            track: 1,
            spec: 5,
            tyre: 3,
            line: 4,
            zones: &[],
        },
    ];

    const FIXTURE_TABLES: &[DiveTable<'static>] = &[DiveTable {
        entries: FIXTURE,
        caps: &[],
        uses_course_spec: false,
    }];

    #[test]
    fn duplicate_keys_across_tables_are_rejected() {
        let tables = [
            DiveTable {
                entries: FIXTURE,
                caps: &[],
                uses_course_spec: false,
            },
            DiveTable {
                entries: &FIXTURE[..1],
                caps: ZONE_CAPS,
                uses_course_spec: true,
            },
        ];
        assert!(matches!(
            lookup(&tables, 1, 2, 2, 3, 4),
            Err(message) if message.starts_with("duplicate baked dive limits ")
        ));
        let (entry, caps) = lookup(&tables, 1, 5, 5, 3, 4).unwrap();
        assert!(entry.zones.is_empty() && caps.is_empty());
    }

    #[test]
    fn lookup_finds_the_entry_and_its_zones() {
        let e = lookup(FIXTURE_TABLES, 1, 2, 0, 3, 4).expect("an entry").0;
        assert_eq!(e.zones, &[(10, 1.15), (20, 1.03)]);
        let l = DiveLimits::new(e.zones.to_vec());
        assert_eq!(l.factor(10), 1.15);
        assert_eq!(l.factor(20), 1.03);
    }

    #[test]
    fn a_zone_without_an_entry_is_one() {
        let e = lookup(FIXTURE_TABLES, 1, 2, 0, 3, 4).unwrap().0;
        assert_eq!(DiveLimits::new(e.zones.to_vec()).factor(15), 1.00);
        let empty = lookup(FIXTURE_TABLES, 1, 5, 0, 3, 4).unwrap().0;
        assert_eq!(DiveLimits::new(empty.zones.to_vec()).factor(10), 1.00);
    }

    #[test]
    fn any_hash_mismatch_is_an_error() {
        for (t, s, y, l) in [(9, 2, 3, 4), (1, 9, 3, 4), (1, 2, 9, 4), (1, 2, 3, 9)] {
            assert!(
                lookup(FIXTURE_TABLES, t, s, 0, y, l).is_err(),
                "{t} {s} {y} {l}"
            );
        }
    }

    #[test]
    fn course_key_excludes_fuel_burn_calibration_only() {
        let spec = crate::variants::variant_params(0);
        let mut calibrated = spec.clone();
        calibrated.fuel.thermal_efficiency /= 1.25;
        calibrated.fuel.idle_flow_kg_s *= 1.25;
        let key = course_dive_spec_hash(&spec);
        assert_eq!(key, course_dive_spec_hash(&calibrated));
        assert_ne!(spec_hash(&spec), spec_hash(&calibrated));
        let entry = BakedDiveLimits {
            track: 1,
            spec: key,
            tyre: 3,
            line: 4,
            zones: &[(10, 1.15)],
        };
        let tables = &[DiveTable {
            entries: &[entry],
            caps: &[],
            uses_course_spec: true,
        }];
        assert!(lookup(tables, 1, spec_hash(&calibrated), key, 3, 4).is_ok());
        assert!(lookup(tables, 1, spec_hash(&calibrated), key, 3, 5).is_err());
        assert!(lookup(tables, 1, spec_hash(&calibrated), key, 5, 4).is_err());
        calibrated.tyre.mu0 *= 0.99;
        assert_ne!(key, course_dive_spec_hash(&calibrated));
    }

    fn aoyama() -> Track {
        load_track(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .expect("Aoyama loads")
    }

    /// The data is measured on the lines and tyre the races use: every variant spec on its baked line
    /// finds its entry. A stale table (the track, a spec, the line or the tyre changed) fails here, and
    /// the fix is to bake again.
    #[test]
    fn every_race_spec_has_its_baked_limits() {
        let track = aoyama();
        for k in 0..crate::variants::VARIANT_COUNT {
            let p = crate::variants::variant_params(k);
            let line = RacingLine::generate_optimal(&track, &p, RacingLine::DEFAULT_STEP_M)
                .expect("baked line");
            let l = dive_limits(&track, &p, CombinedSlip::Similarity, &line)
                .unwrap_or_else(|e| panic!("spec {k}: {e}"));
            assert!(!l.entries().is_empty(), "spec {k} has no heavy zone");
            assert!(
                l.entries().iter().all(|e| (1.0..=1.3).contains(&e.1)),
                "spec {k}: {:?}",
                l.entries()
            );
        }
    }

    /// Amendment 3: T3 is capped at 1.15 (its baked 1.30 is the top of the bake's range); the other zones
    /// keep their baked values, and a cap never raises a value.
    #[test]
    fn the_t3_zone_is_capped_and_the_others_are_not() {
        assert_eq!(capped(ZONE_CAPS, 358, 1.30), 1.15);
        assert_eq!(capped(ZONE_CAPS, 354, 1.30), 1.15);
        assert_eq!(
            capped(ZONE_CAPS, 358, 1.05),
            1.05,
            "a cap never raises a value"
        );
        assert_eq!(capped(ZONE_CAPS, 276, 1.29), 1.29, "T2");
        assert_eq!(capped(ZONE_CAPS, 633, 1.00), 1.00, "hairpin");
        let track = aoyama();
        for k in 0..crate::variants::VARIANT_COUNT {
            let p = crate::variants::variant_params(k);
            let line = RacingLine::generate_optimal(&track, &p, RacingLine::DEFAULT_STEP_M)
                .expect("baked line");
            let l = dive_limits(&track, &p, CombinedSlip::Similarity, &line).unwrap();
            for &(key, f) in l.entries() {
                if (350..=366).contains(&key) {
                    // 2026-12-10 straight tie: a rebaked limit may already be below the cap (spec 2 is 1.05); a cap never raises.
                    assert!(f <= 1.15, "spec {k} key {key}");
                } else {
                    assert!(f <= 1.30);
                }
            }
            assert!(
                l.entries().iter().any(|e| (350..=366).contains(&e.0)),
                "spec {k} has a T3 zone"
            );
        }
    }

    #[test]
    fn a_different_tyre_or_line_is_an_error() {
        let track = aoyama();
        let p = crate::variants::variant_params(0);
        let line = RacingLine::generate_optimal(&track, &p, RacingLine::DEFAULT_STEP_M).unwrap();
        assert!(dive_limits(&track, &p, CombinedSlip::Scaled, &line).is_err());
        let other = RacingLine::generate(&track, &p, RacingLine::DEFAULT_STEP_M);
        assert!(dive_limits(&track, &p, CombinedSlip::Similarity, &other).is_err());
    }
}

/// Every baked table (`tests/bake_dive_limits.rs`).
pub(crate) const LIMITS: &[BakedDiveLimits] = &[
    // GT Proto A: key 277 start 1385 apex 1525 -> 1.30; key 358 start 1790 apex 1920 -> 1.30; key 634 start 3170 apex 3335 -> 1.09
    BakedDiveLimits {
        track: 0x78e69259156ca31f,
        spec: 0x101aee4c5427d200,
        tyre: 0x2092fd3d77342056,
        line: 0xba94935e021834ba,
        zones: &[(277, 1.30), (358, 1.30), (634, 1.09)],
    },
    // GT Proto B: key 276 start 1380 apex 1515 -> 1.11; key 357 start 1785 apex 1910 -> 1.30; key 633 start 3165 apex 3335 -> 1.09
    BakedDiveLimits {
        track: 0x78e69259156ca31f,
        spec: 0x2d2b4caddc06eec5,
        tyre: 0x2092fd3d77342056,
        line: 0x9f14286042f39a8f,
        zones: &[(276, 1.11), (357, 1.30), (633, 1.09)],
    },
    // GT Proto C: key 277 start 1385 apex 1515 -> 1.28; key 358 start 1790 apex 1940 -> 1.05; key 635 start 3175 apex 3335 -> 1.11
    BakedDiveLimits {
        track: 0x78e69259156ca31f,
        spec: 0x8ed05542ebbd9505,
        tyre: 0x2092fd3d77342056,
        line: 0x8c8bda892c785875,
        zones: &[(277, 1.28), (358, 1.05), (635, 1.11)],
    },
    // GT Proto D: key 277 start 1385 apex 1525 -> 1.30; key 358 start 1790 apex 1940 -> 1.30; key 634 start 3170 apex 3340 -> 1.09
    BakedDiveLimits {
        track: 0x78e69259156ca31f,
        spec: 0xcac2fa398cb68fca,
        tyre: 0x2092fd3d77342056,
        line: 0x3117857fcaf2e1ca,
        zones: &[(277, 1.30), (358, 1.30), (634, 1.09)],
    },
];
