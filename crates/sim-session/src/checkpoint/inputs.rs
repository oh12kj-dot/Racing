use crate::{mixed::ClassRules, Pb2Config, Resolved, StrategyArm};
use sim_snapshot::{sha256, Encoder, State};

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
}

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

sim_snapshot::state_record!(ResumeInputs {
    1 => track,
    2 => spec,
    3 => pit,
    4 => seed,
    5 => requested,
    6 => effective,
    7 => resolved,
    8 => venue,
    9 => contact_consequence,
    10 => initial_retirements,
    11 => initial_racecraft_parts,
    12 => pool,
    13 => initial_class_rules,
    14 => initial_incident_mode,
});
