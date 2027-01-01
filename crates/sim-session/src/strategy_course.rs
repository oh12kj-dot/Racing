//! What the team strategy counts with on the circuit of the race.
//!
//! The strategy's constants and wear curves were measured on Aoyama. Another circuit takes its own
//! values from its rules; on Aoyama, and in a race without selected rules, every number is the old
//! one and every factor is exactly 1.
use crate::race_setup::RaceClass;
use sim_track::course_rules::{ClassCalibration, CourseRules};

/// The values of one class, each `[dry, wet]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClassStrategy {
    /// Time a stop costs against staying out [s].
    pub pit_loss_s: f64,
    /// Seconds a lap for one more kilogram of fuel. 0: the class plans no fuel.
    pub sec_per_kg: f64,
    /// Usual lap in the field [s].
    pub lap_s: [f64; 2],
    /// A lap alone against the same on Aoyama: how far the measured wear curves stretch.
    pub lap_scale: [f64; 2],
    /// Wear of one lap against the same on Aoyama.
    pub wear_ratio: [f64; 2],
}

const GT3: ClassStrategy = ClassStrategy {
    pit_loss_s: 44.05,
    sec_per_kg: 0.0158,
    lap_s: [86.1, 95.6],
    lap_scale: [1.0; 2],
    wear_ratio: [1.0; 2],
};
const FORMULA: ClassStrategy = ClassStrategy {
    pit_loss_s: 39.392,
    sec_per_kg: 0.0,
    lap_s: [71.4, 81.4],
    ..GT3
};
const ROAD: ClassStrategy = ClassStrategy {
    pit_loss_s: 42.65,
    sec_per_kg: 0.0077,
    lap_s: [116.7, 138.6],
    ..GT3
};

/// Per class, for one circuit. The default is Aoyama.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CourseStrategy {
    gt3: ClassStrategy,
    formula: ClassStrategy,
    road: ClassStrategy,
}

impl Default for CourseStrategy {
    fn default() -> Self {
        Self {
            gt3: GT3,
            formula: FORMULA,
            road: ROAD,
        }
    }
}

fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn of_class<const N: usize>(
    base: ClassStrategy,
    course: &ClassCalibration<N>,
    aoyama: &ClassCalibration<N>,
) -> ClassStrategy {
    let weather = |w: usize| {
        (
            median(&course.solo_lap_s[w]) / median(&aoyama.solo_lap_s[w]),
            median(&aoyama.life_laps[w]) / median(&course.life_laps[w]),
        )
    };
    let (dry, wet) = (weather(0), weather(1));
    ClassStrategy {
        pit_loss_s: course.pit_loss_s.unwrap_or(base.pit_loss_s),
        sec_per_kg: if base.sec_per_kg > 0.0 {
            course.seconds_per_kg
        } else {
            0.0
        },
        lap_s: course.field_lap_s,
        lap_scale: [dry.0, wet.0],
        wear_ratio: [dry.1, wet.1],
    }
}

impl CourseStrategy {
    pub(crate) fn of(rules: Option<&CourseRules>) -> Self {
        let Some(rules) = rules else {
            return Self::default();
        };
        let (own, aoyama) = (
            &rules.calibration,
            &CourseRules::aoyama_legacy().calibration,
        );
        Self {
            gt3: of_class(GT3, &own.gt3, &aoyama.gt3),
            formula: of_class(FORMULA, &own.formula, &aoyama.formula),
            road: of_class(ROAD, &own.road, &aoyama.road),
        }
    }

    pub(crate) fn class(&self, class: RaceClass) -> ClassStrategy {
        match class {
            RaceClass::Formula => self.formula,
            RaceClass::Road => self.road,
            RaceClass::Gt3 | RaceClass::Mixed => self.gt3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::catalog::{TrackCatalog, TrackFileKind};

    fn rules(id: &str) -> CourseRules {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
        let catalog = TrackCatalog::bundled().unwrap();
        let entry = catalog.select(id).unwrap();
        let read = |kind| std::fs::read_to_string(entry.file(&dir, kind)).unwrap();
        CourseRules::from_json(
            entry,
            &read(TrackFileKind::Geometry),
            Some(&read(TrackFileKind::Rules)),
        )
        .unwrap()
    }

    #[test]
    fn aoyama_keeps_every_number_to_the_bit() {
        let selected = CourseStrategy::of(Some(&rules("aoyama_ring")));
        assert_eq!(selected, CourseStrategy::default());
        assert_eq!(CourseStrategy::of(None), CourseStrategy::default());
    }

    #[test]
    fn every_other_circuit_brings_its_own_values() {
        for id in [
            "hayakaze_speedway",
            "tsuzura_park",
            "akarimachi_street",
            "yamabiko_ridge",
        ] {
            let r = rules(id);
            let c = &r.calibration;
            assert!(c.gt3.pit_loss_s.is_some(), "{id}");
            assert!(c.formula.pit_loss_s.is_some(), "{id}");
            assert!(c.road.pit_loss_s.is_some(), "{id}");
            let s = CourseStrategy::of(Some(&r));
            assert_eq!(s.class(RaceClass::Gt3).sec_per_kg, c.gt3.seconds_per_kg);
            assert_eq!(s.class(RaceClass::Road).lap_s, c.road.field_lap_s);
            assert_eq!(s.class(RaceClass::Formula).sec_per_kg, 0.0);
            assert_ne!(s, CourseStrategy::default(), "{id}");
        }
    }
}

#[cfg(test)]
mod race_tests {
    use super::*;
    use crate::race_setup::{resolve_for_course, MixPair, PitChoice, RaceSetup};
    use sim_track::catalog::{TrackCatalog, TrackFileKind};

    #[test]
    fn a_race_of_two_classes_takes_the_circuit_of_its_rules() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
        let catalog = TrackCatalog::bundled().unwrap();
        let entry = catalog.select("yamabiko_ridge").unwrap();
        let read = |kind| std::fs::read_to_string(entry.file(&dir, kind)).unwrap();
        let rules = CourseRules::from_json(
            entry,
            &read(TrackFileKind::Geometry),
            Some(&read(TrackFileKind::Rules)),
        )
        .unwrap();
        let setup = RaceSetup {
            class: RaceClass::Mixed,
            mix: MixPair::Gt3Road,
            laps: 10,
            pit: PitChoice::Mandatory,
            strategy_v2: true,
            ..RaceSetup::default()
        };
        let race = resolve_for_course(&setup, 1, None, &rules, true).unwrap();
        assert_eq!(race.course_strategy, CourseStrategy::of(Some(&rules)));
        assert_eq!(
            race.course_strategy.class(RaceClass::Road).pit_loss_s,
            47.217
        );
    }
}
