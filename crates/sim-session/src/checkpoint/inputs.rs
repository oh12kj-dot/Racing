use crate::strategy_course::CourseStrategy;
use crate::{mixed::ClassRules, Pb2Config, Resolved, StrategyArm};
use sim_snapshot::{
    finish_record, read_field, sha256, write_field, Decoder, Encoder, Error, Kind, State,
};

/// Provenance captured from a constructed simulator, not declared by the
/// caller at save time. Running bodies are never edited to match these inputs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResumeInputs {
    track: [u8; 32],
    spec: [u8; 32],
    pit: [u8; 32],
    seed: u64,
    requested: Vec<u8>,
    effective: Vec<u8>,
    resolved: Option<Vec<u8>>,
    venue: Option<[u8; 32]>,
    contact_consequence: Option<bool>,
    initial_retirements: Vec<(usize, u64)>,
    initial_racecraft_parts: Option<u32>,
    initial_class_rules: (bool, bool),
    initial_incident_mode: (bool, bool),
    pub(super) pool: Option<(usize, u32)>,
    selected_course: Option<SelectedCourseInputs>,
    pub(super) course_strategy: Unsaved<CourseStrategy>,
}

/// Carried along but neither written nor compared: it follows from the circuit rules, whose hash
/// is both. Inputs read from a file hold the default.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Unsaved<T>(pub(super) T);
impl<T> PartialEq for Unsaved<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl<T> Eq for Unsaved<T> {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SelectedCourseInputs {
    id: String,
    rules: [u8; 32],
    first_corner_exit_bits: Option<u64>,
}

sim_snapshot::state_record!(SelectedCourseInputs {
    1 => id,
    2 => rules,
    3 => first_corner_exit_bits,
});

fn encode<T: State>(value: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    value
        .write(&mut Encoder::new(&mut bytes))
        .expect("constructed race settings fit the snapshot schema");
    bytes
}

fn class_rules_bits(rules: ClassRules) -> (bool, bool) {
    let ClassRules {
        flag_moves_aside,
        no_racing_between_classes,
    } = rules;
    (flag_moves_aside, no_racing_between_classes)
}

impl ResumeInputs {
    #[cfg(feature = "snapshot-file-tools")]
    pub(crate) fn file_seed(&self) -> u64 {
        self.seed
    }
    pub(crate) fn capture(
        track: &str,
        spec: &str,
        pit: &str,
        seed: u64,
        requested: (&Pb2Config, StrategyArm),
        effective: (&Pb2Config, StrategyArm),
        resolved: Option<&Resolved>,
    ) -> Self {
        Self {
            track: sha256(track.as_bytes()),
            spec: sha256(spec.as_bytes()),
            pit: sha256(pit.as_bytes()),
            seed,
            requested: encode(&(*requested.0, requested.1)),
            effective: encode(&(*effective.0, effective.1)),
            resolved: resolved.map(encode),
            venue: None,
            contact_consequence: None,
            initial_retirements: Vec::new(),
            initial_racecraft_parts: None,
            initial_class_rules: class_rules_bits(ClassRules::default()),
            initial_incident_mode: (effective.0.incident_log, effective.0.stewards),
            pool: None,
            selected_course: None,
            course_strategy: Unsaved(resolved.map_or_else(Default::default, |r| r.course_strategy)),
        }
    }

    pub(crate) fn for_selected_course(
        mut self,
        id: &str,
        rules: &str,
        first_corner_exit_s: Option<f64>,
    ) -> Self {
        self.selected_course = Some(SelectedCourseInputs {
            id: id.to_owned(),
            rules: sha256(rules.as_bytes()),
            first_corner_exit_bits: first_corner_exit_s.map(f64::to_bits),
        });
        self
    }

    pub(super) fn incident_layout(&self) -> crate::IncidentLayout {
        match &self.selected_course {
            Some(course) => {
                crate::IncidentLayout::Selected(course.first_corner_exit_bits.map(f64::from_bits))
            }
            None => crate::IncidentLayout::Legacy,
        }
    }

    pub(crate) fn set_venue(&mut self, source: &str) {
        self.venue = Some(sha256(source.as_bytes()));
    }

    pub(crate) fn set_contact_consequence(&mut self, enabled: bool) {
        self.contact_consequence = Some(enabled);
    }

    pub(crate) fn schedule_retire(&mut self, car: usize, tick: u64) {
        self.initial_retirements.push((car, tick));
    }

    pub(crate) fn set_racecraft_parts(&mut self, parts: u32) {
        self.initial_racecraft_parts = Some(parts);
    }

    pub(crate) fn set_class_rules(&mut self, rules: ClassRules) {
        self.initial_class_rules = class_rules_bits(rules);
    }

    pub(crate) fn set_incident_mode(&mut self, capture: bool, stewards: bool) {
        self.initial_incident_mode = (capture, stewards);
    }

    pub(crate) fn incident_mode(&self) -> (bool, bool) {
        self.initial_incident_mode
    }

    pub(super) fn differences(&self, actual: &Self) -> Vec<&'static str> {
        [
            ("track", self.track == actual.track),
            ("spec", self.spec == actual.spec),
            ("pit", self.pit == actual.pit),
            ("seed", self.seed == actual.seed),
            ("requested settings", self.requested == actual.requested),
            ("effective settings", self.effective == actual.effective),
            ("resolved field", self.resolved == actual.resolved),
            (
                "selected circuit",
                self.selected_course.as_ref().map(|course| &course.id)
                    == actual.selected_course.as_ref().map(|course| &course.id),
            ),
            (
                "circuit rules",
                self.selected_course
                    .as_ref()
                    .map(|course| (course.rules, course.first_corner_exit_bits))
                    == actual
                        .selected_course
                        .as_ref()
                        .map(|course| (course.rules, course.first_corner_exit_bits)),
            ),
            ("venue", self.venue == actual.venue),
            (
                "contact consequence",
                self.contact_consequence == actual.contact_consequence,
            ),
            (
                "initial retirements",
                self.initial_retirements == actual.initial_retirements,
            ),
            (
                "initial racecraft parts",
                self.initial_racecraft_parts == actual.initial_racecraft_parts,
            ),
            (
                "initial class rules",
                self.initial_class_rules == actual.initial_class_rules,
            ),
            (
                "initial incident/stewards mode",
                self.initial_incident_mode == actual.initial_incident_mode,
            ),
            ("step pool", self.pool == actual.pool),
        ]
        .into_iter()
        .filter_map(|(name, same)| (!same).then_some(name))
        .collect()
    }
}

impl State for ResumeInputs {
    const KIND: Kind = Kind::Record;

    fn write(&self, output: &mut Encoder<'_>) -> Result<(), Error> {
        output.sized(|payload| {
            let mut record = payload.record();
            write_field(&mut record, 1, &self.track)?;
            write_field(&mut record, 2, &self.spec)?;
            write_field(&mut record, 3, &self.pit)?;
            write_field(&mut record, 4, &self.seed)?;
            write_field(&mut record, 5, &self.requested)?;
            write_field(&mut record, 6, &self.effective)?;
            write_field(&mut record, 7, &self.resolved)?;
            write_field(&mut record, 8, &self.venue)?;
            write_field(&mut record, 9, &self.contact_consequence)?;
            write_field(&mut record, 10, &self.initial_retirements)?;
            write_field(&mut record, 11, &self.initial_racecraft_parts)?;
            write_field(&mut record, 12, &self.pool)?;
            write_field(&mut record, 13, &self.initial_class_rules)?;
            write_field(&mut record, 14, &self.initial_incident_mode)?;
            // Legacy settings end after field 14 and keep their exact bytes.
            if let Some(course) = &self.selected_course {
                write_field(&mut record, 15, course)?;
            }
            Ok(())
        })
    }

    fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
        let length = usize::try_from(input.u32()?).map_err(|_| Error::LengthOutOfRange)?;
        let mut payload = Decoder::new(input.bytes(length)?);
        let mut record = payload.record();
        let mut value = Self {
            track: read_field(&mut record, 1)?,
            spec: read_field(&mut record, 2)?,
            pit: read_field(&mut record, 3)?,
            seed: read_field(&mut record, 4)?,
            requested: read_field(&mut record, 5)?,
            effective: read_field(&mut record, 6)?,
            resolved: read_field(&mut record, 7)?,
            venue: read_field(&mut record, 8)?,
            contact_consequence: read_field(&mut record, 9)?,
            initial_retirements: read_field(&mut record, 10)?,
            initial_racecraft_parts: read_field(&mut record, 11)?,
            pool: read_field(&mut record, 12)?,
            initial_class_rules: read_field(&mut record, 13)?,
            initial_incident_mode: read_field(&mut record, 14)?,
            selected_course: None,
            course_strategy: Default::default(),
        };
        if let Some(field) = record.next_field()? {
            if field.id != 15 {
                return Err(Error::UnexpectedField {
                    expected: 15,
                    actual: field.id,
                });
            }
            value.selected_course =
                Some(field.decode(SelectedCourseInputs::KIND, SelectedCourseInputs::read)?);
        }
        finish_record(&mut record)?;
        Ok(value)
    }
}
