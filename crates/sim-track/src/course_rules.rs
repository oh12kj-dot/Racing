//! Validated circuit rules. Legacy track files remain at their original schema.

use serde::Deserialize;
use std::sync::OnceLock;

use crate::catalog::{TrackEntry, DEFAULT_TRACK_ID};
use crate::{PitLaneDef, Track};

/// Additional rules for one circuit and revision of its track asset.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CourseRules {
    schema_version: u32,
    track_id: String,
    geometry_fingerprint: String,
    /// Layout and enabled per-class launch paths.
    pub grid: GridRules,
    /// Absolute arc length for the pit call.
    pub pit_call_s: f64,
    /// Absolute incident observation exit station, when explicitly defined.
    pub first_corner_exit_s: Option<f64>,
    /// Legacy-style paired corridor, when explicitly enabled.
    pub start_corridor: Option<StartCorridor>,
    /// Dry asphalt coefficient before weather or tyre-specific adjustments.
    pub asphalt_grip: f64,
    /// Retain the legacy gravel crawl on compatible courses.
    pub gravel_crawl: bool,
    /// Per-class, per-weather race measurements.
    pub calibration: Calibration,
    /// Setup menu default for a new race.
    pub default_laps: u32,
    /// Circuit description shown below Track in the setup menu.
    pub description: String,
}

/// Two-column starting grid inputs and the legacy Road family order.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GridRules {
    /// Track-local lateral offset for session grids.
    pub lateral_m: f64,
    /// Standalone-world grid lateral offset.
    pub world_lateral_m: f64,
    /// Staggered spacing between successive cars.
    pub stagger_m: f64,
    /// A compatible Formula launch corridor is available.
    pub paired_formula: bool,
    /// A compatible Road launch corridor is available.
    pub paired_road: bool,
    /// Family indices for the 24 slots in the production Road field.
    pub road_models: [usize; 24],
}

/// Stations for a paired launch corridor and the optional isolated interval.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StartCorridor {
    /// Distance from the first crossing to the end of the turn.
    pub turn_exit_m: f64,
    /// Length after the turn over which drivers blend back to their normal line.
    pub blend_m: f64,
    /// Distance for which the launch yielding gate remains active.
    pub yield_m: f64,
    /// Lower and upper arc-length stations for isolated continuation.
    pub isolated_s: [f64; 2],
}

/// Existing single-class and mixed-field calibrations.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Calibration {
    /// Nominal tyre life used to normalize wear.
    pub nominal_life_laps: f64,
    /// GT3 model-indexed calibration.
    pub gt3: ClassCalibration<5>,
    /// Formula model-indexed calibration.
    pub formula: ClassCalibration<1>,
    /// Road model-indexed calibration.
    pub road: ClassCalibration<17>,
}

/// Calibration arrays are [dry, wet] and retain the canonical model order.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(bound(deserialize = "[f64; N]: Deserialize<'de>"), deny_unknown_fields)]
pub struct ClassCalibration<const N: usize> {
    /// Tyre life in laps.
    pub life_laps: [[f64; N]; 2],
    /// Fuel usage in kilograms per lap.
    pub fuel_kg_per_lap: [[f64; N]; 2],
    /// Lap time of each model in clean air.
    pub solo_lap_s: [[f64; N]; 2],
    /// Lap time in a full field.
    pub field_lap_s: [f64; 2],
    /// Lap time effect of carrying an extra kilogram of fuel.
    pub seconds_per_kg: f64,
}

const AOYAMA_RULES: &str = include_str!("../../../assets/tracks/aoyama_ring.rules.json");

/// Stable fingerprint of the track file, with CRLF and LF mapped identically.
/// It binds positions in a sidecar to a particular revision of the geometry.
pub fn geometry_fingerprint(geometry_json: &str) -> String {
    let hash = geometry_json
        .bytes()
        .filter(|&byte| byte != b'\r')
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("{hash:016x}")
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

impl<const N: usize> ClassCalibration<N> {
    fn valid(&self) -> bool {
        // Bound the scale of downstream wear, fuel and mixed-field lap arithmetic.
        self.life_laps
            .iter()
            .flatten()
            .all(|x| (1e-3..=1e6).contains(x))
            && self
                .fuel_kg_per_lap
                .iter()
                .flatten()
                .all(|x| (1e-4..=100.0).contains(x))
            && self
                .solo_lap_s
                .iter()
                .flatten()
                .chain(&self.field_lap_s)
                .all(|x| (1.0..=3600.0).contains(x))
            && (1e-6..=10.0).contains(&self.seconds_per_kg)
    }
}

impl CourseRules {
    /// Built-in rules used by legacy callers without a selected-course sidecar.
    pub fn aoyama_legacy() -> &'static Self {
        static RULES: OnceLock<CourseRules> = OnceLock::new();
        RULES.get_or_init(|| serde_json::from_str(AOYAMA_RULES).expect("bundled Aoyama rules"))
    }

    /// The paired launch corridor used by legacy driver modes.
    pub fn aoyama_launch_corridor() -> &'static StartCorridor {
        Self::aoyama_legacy()
            .start_corridor
            .as_ref()
            .expect("bundled Aoyama launch corridor")
    }

    /// Parse a sidecar for a selected track. A missing sidecar has a fallback for Aoyama only.
    /// Pass the original geometry JSON to check coordinates against the authored revision.
    pub fn from_json(
        entry: &TrackEntry,
        geometry_json: &str,
        rules_json: Option<&str>,
    ) -> Result<Self, String> {
        let json = match rules_json {
            Some(json) => json,
            None if entry.id() == DEFAULT_TRACK_ID => AOYAMA_RULES,
            None => return Err(format!("missing rules for {}", entry.id())),
        };
        let rules: Self = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if rules.schema_version != 1
            || rules.track_id != entry.id()
            || rules.geometry_fingerprint != geometry_fingerprint(geometry_json)
        {
            return Err(format!("rules do not match the revision of {}", entry.id()));
        }
        if entry.id() == DEFAULT_TRACK_ID && rules_json.is_some() && rules != *Self::aoyama_legacy()
        {
            return Err("Aoyama rules must match the bundled legacy rules".into());
        }
        let definition =
            crate::track_from_json_str(geometry_json).map_err(|error| error.to_string())?;
        let track = Track::build(&definition).map_err(|error| format!("{error:?}"))?;
        rules.validate(entry, &track)?;
        Ok(rules)
    }

    fn validate(&self, entry: &TrackEntry, track: &Track) -> Result<(), String> {
        let on_track = |s| (0.0..track.length()).contains(&s);
        let grid = &self.grid;
        let calibration = &self.calibration;
        if !track.is_closed()
            || track.name() != entry.name()
            || !(3..=30).contains(&self.default_laps)
            || self.description.trim().is_empty()
            || !on_track(self.pit_call_s)
            || self
                .first_corner_exit_s
                .is_some_and(|s| !on_track(s) || s == track.start_finish_s())
            || !positive(grid.lateral_m)
            || !positive(grid.world_lateral_m)
            || !positive(grid.stagger_m)
            || grid.stagger_m >= track.length() * 0.5
            || grid.road_models.iter().any(|&model| model >= 17)
            || (0..17).any(|model| !grid.road_models.contains(&model))
            || !(0.05..=3.0).contains(&self.asphalt_grip)
            || !(1e-3..=1e6).contains(&calibration.nominal_life_laps)
            || !calibration.gt3.valid()
            || !calibration.formula.valid()
            || !calibration.road.valid()
        {
            return Err(format!("invalid rules for {}", entry.id()));
        }
        if let Some(corridor) = &self.start_corridor {
            let [first, last] = corridor.isolated_s;
            if !positive(corridor.turn_exit_m)
                || !positive(corridor.blend_m)
                || corridor.turn_exit_m + corridor.blend_m >= track.length()
                || !on_track(corridor.yield_m)
                || corridor.yield_m < corridor.turn_exit_m
                || !on_track(first)
                || !on_track(last)
                || first > last
            {
                return Err(format!("invalid launch corridor for {}", entry.id()));
            }
        } else if grid.paired_formula || grid.paired_road {
            return Err(format!(
                "paired grid has no launch corridor for {}",
                entry.id()
            ));
        }
        Ok(())
    }

    /// Validate station ordering for a new pit asset after ordinary pit validation.
    /// Aoyama continues to use the legacy pit definition contract.
    pub fn validate_pit(&self, pit: &PitLaneDef, length: f64) -> Result<(), String> {
        if !pit.is_valid(length) {
            return Err("invalid pit definition".into());
        }
        if self.track_id == DEFAULT_TRACK_ID {
            return Ok(());
        }
        let forward = |s: f64| (s - pit.entry_start_s).rem_euclid(length);
        let limit_start = forward(pit.limit_start_s);
        let first_box = forward(pit.box_first_s);
        let last_box = first_box + 23.0 * pit.box_spacing_m;
        let limit_end = forward(pit.limit_end_s);
        let exit = forward(pit.exit_end_s);
        let call = forward(self.pit_call_s);
        if pit.box_count != 24
            || pit.box_spacing_m != 15.0
            || !(0.0 < limit_start
                && limit_start < first_box - pit.bay_lead_m
                && last_box + pit.bay_lead_m < limit_end
                && limit_end < exit
                && exit < call)
        {
            return Err(
                "pit limit, box approaches, release area and merge are out of order".into(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::TrackCatalog;

    const GEOMETRY: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");

    #[test]
    fn legacy_rules_bind_to_the_bundled_geometry() {
        let catalog = TrackCatalog::bundled().unwrap();
        let entry = catalog.select(DEFAULT_TRACK_ID).unwrap();
        let rules = CourseRules::from_json(entry, GEOMETRY, None).unwrap();
        assert_eq!(rules.pit_call_s.to_bits(), 3300.0_f64.to_bits());
        assert_eq!(rules.grid.lateral_m.to_bits(), 2.117_f64.to_bits());
        assert_eq!(
            rules.first_corner_exit_s.unwrap().to_bits(),
            273.0_f64.to_bits()
        );
        assert_eq!(rules.default_laps, 8);
        assert!(
            CourseRules::from_json(entry, &GEOMETRY.replace("Aoyama Ring", "Edited"), None)
                .is_err()
        );
        assert!(CourseRules::from_json(entry, GEOMETRY, Some("{}")).is_err());
        let changed = AOYAMA_RULES.replace("3300.0", "10.0");
        assert!(CourseRules::from_json(entry, GEOMETRY, Some(&changed)).is_err());
    }

    #[test]
    fn rejects_calibration_that_would_overflow_race_arithmetic() {
        let mut rules: CourseRules = serde_json::from_str(AOYAMA_RULES).unwrap();
        assert!(rules.calibration.gt3.valid());
        rules.calibration.gt3.life_laps[0][0] = 1e-310;
        assert!(!rules.calibration.gt3.valid());
        rules.calibration.gt3.life_laps[0][0] = 100.0;
        rules.calibration.gt3.field_lap_s[0] = 1e-310;
        assert!(!rules.calibration.gt3.valid());
    }
}
