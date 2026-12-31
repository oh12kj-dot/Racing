//! Pure penalty decisions from already recorded, time-bounded features.
//! The book consumes only complete incident views, never live world state.
use crate::{ContactFeatures, IncidentEvent, IncidentKind, IncidentView, ViewPhase};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Rule {
    WeakContact,
    Rejoin,
    LossOfControl,
    Rear,
    Lateral,
    BlueFlag,
    RacingIncident,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Outcome {
    NoPenalty,
    Warning,
    FiveSeconds,
    TenSeconds,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RejoinEvidence {
    Unknown,
    NotApplicable,
    Fault(usize),
    Both,
}

/// A rule can terminate the evaluation without assigning fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleEvidence {
    Unknown,
    NotApplicable,
    Fault(usize),
    NoFault,
}

#[derive(Clone, Copy, Debug)]
pub struct Thresholds {
    pub force_n: f64,
    pub closing_mps: f64,
}
impl Default for Thresholds {
    fn default() -> Self {
        Self {
            force_n: 30_000.0,
            closing_mps: 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub rule: Rule,
    pub responsible: Option<usize>,
    pub outcome: Outcome,
}

/// Consume warnings in groups of three for one driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WarningCount(u8);

impl WarningCount {
    /// Apply one warning; true requests a separate five-second decision.
    pub(crate) fn record(&mut self) -> bool {
        self.0 += 1;
        if self.0 == 3 {
            self.0 = 0;
            true
        } else {
            false
        }
    }
    pub(crate) fn remaining(self) -> u8 {
        self.0
    }
}

/// Each candidate feature is already evaluated from same-incident evidence.
/// `None` means the required evidence was not recorded, not a negative result.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Features {
    pub cars: [usize; 2],
    pub peak_force_n: f64,
    pub max_closing_mps: f64,
    pub rejoin_fault: RejoinEvidence,
    pub recent_self_loss: Option<bool>,
    pub rear_fault: RuleEvidence,
    pub lateral_fault: RuleEvidence,
    pub blue_fault: RuleEvidence,
    pub first_corner: [Option<bool>; 2],
    pub damage: [Option<bool>; 2],
    pub retired: [Option<bool>; 2],
    pub rank_loss_two: [Option<bool>; 2],
}

/// Decide only from the provided features; no world state or clock is read.
/// The caller must supply evidence fixed to the contract's incident windows.
pub(crate) fn decide(f: &Features, thresholds: Thresholds) -> Decision {
    let unknown = || Decision {
        rule: Rule::RacingIncident,
        responsible: None,
        outcome: Outcome::Unknown,
    };
    if f.cars[0] == f.cars[1]
        || !f.peak_force_n.is_finite()
        || f.peak_force_n <= 0.0
        || !f.max_closing_mps.is_finite()
        || !thresholds.force_n.is_finite()
        || thresholds.force_n < 0.0
        || !thresholds.closing_mps.is_finite()
        || thresholds.closing_mps < 0.0
    {
        return unknown();
    }
    if f.peak_force_n < thresholds.force_n && f.max_closing_mps < thresholds.closing_mps {
        return Decision {
            rule: Rule::WeakContact,
            responsible: None,
            outcome: Outcome::NoPenalty,
        };
    }
    let rejoin = match f.rejoin_fault {
        RejoinEvidence::Unknown => return unknown(),
        RejoinEvidence::NotApplicable => None,
        RejoinEvidence::Fault(car) => Some(car),
        RejoinEvidence::Both => {
            return Decision {
                rule: Rule::Rejoin,
                responsible: None,
                outcome: Outcome::NoPenalty,
            }
        }
    };
    let (rule, car) = if let Some(car) = rejoin {
        if !f.cars.contains(&car) {
            return unknown();
        }
        (Rule::Rejoin, car)
    } else {
        match f.recent_self_loss {
            None => return unknown(),
            Some(true) => {
                return Decision {
                    rule: Rule::LossOfControl,
                    responsible: None,
                    outcome: Outcome::NoPenalty,
                }
            }
            Some(false) => {}
        }
        let mut candidate = None;
        for (rule, feature) in [
            (Rule::Rear, f.rear_fault),
            (Rule::Lateral, f.lateral_fault),
            (Rule::BlueFlag, f.blue_fault),
        ] {
            match feature {
                RuleEvidence::Unknown => return unknown(),
                RuleEvidence::Fault(car) => {
                    if !f.cars.contains(&car) {
                        return unknown();
                    }
                    candidate = Some((rule, car));
                    break;
                }
                RuleEvidence::NoFault => {
                    return Decision {
                        rule,
                        responsible: None,
                        outcome: Outcome::NoPenalty,
                    }
                }
                RuleEvidence::NotApplicable => {}
            }
        }
        match candidate {
            Some(x) => x,
            None => {
                return Decision {
                    rule: Rule::RacingIncident,
                    responsible: None,
                    outcome: Outcome::NoPenalty,
                }
            }
        }
    };
    let opponent = if car == f.cars[0] { 1 } else { 0 };
    let (damage, retired, rank_loss_two) = (
        f.damage[opponent],
        f.retired[opponent],
        f.rank_loss_two[opponent],
    );
    if rule != Rule::Rejoin {
        let harm = match (damage, retired) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        };
        match (f.first_corner[1 - opponent], harm) {
            (Some(true), Some(false)) => {
                return Decision {
                    rule,
                    responsible: None,
                    outcome: Outcome::NoPenalty,
                }
            }
            (None, Some(true)) => {}
            (None, _) | (Some(true), None) => return unknown(),
            _ => {}
        }
    }
    let outcome = match (retired, damage, rank_loss_two) {
        (Some(true), _, _) => Outcome::TenSeconds,
        (Some(false), Some(true), _) | (Some(false), _, Some(true)) => Outcome::FiveSeconds,
        (Some(false), Some(false), Some(false)) => Outcome::Warning,
        _ => Outcome::Unknown,
    };
    Decision {
        rule,
        responsible: (outcome != Outcome::Unknown).then_some(car),
        outcome,
    }
}

fn or(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// Convert a complete incident's recorded evidence once, identically for live and offline.
fn evidence(event: &IncidentEvent, f: &ContactFeatures, threshold: Thresholds) -> Features {
    let a = &f.car[0];
    let b = &f.car[1];
    let cars = [a.car, b.car];
    let rejoin_fault = match (a.rejoin, b.rejoin) {
        (Some(true), Some(true)) => RejoinEvidence::Both,
        (Some(false), Some(false)) => RejoinEvidence::NotApplicable,
        (Some(true), Some(false)) => match b.center_on_track {
            Some(true) => RejoinEvidence::Fault(a.car),
            Some(false) => RejoinEvidence::NotApplicable,
            None => RejoinEvidence::Unknown,
        },
        (Some(false), Some(true)) => match a.center_on_track {
            Some(true) => RejoinEvidence::Fault(b.car),
            Some(false) => RejoinEvidence::NotApplicable,
            None => RejoinEvidence::Unknown,
        },
        _ => RejoinEvidence::Unknown,
    };
    let rear = [a, b].map(|x| {
        x.rear_closing_mps
            .is_some_and(|s| s >= threshold.closing_mps)
    });
    let unsure = [a, b].map(|x| {
        x.rear_unknown_closing_mps
            .is_some_and(|s| s >= threshold.closing_mps)
    });
    let rear_fault = match rear {
        [true, true] => RuleEvidence::NoFault,
        [false, false] if unsure[0] || unsure[1] => RuleEvidence::Unknown,
        [false, false] => RuleEvidence::NotApplicable,
        [true, false] if unsure[1] => RuleEvidence::Unknown,
        [false, true] if unsure[0] => RuleEvidence::Unknown,
        [true, false] | [false, true] => {
            let i = usize::from(!rear[0]);
            let lead = &f.car[1 - i];
            match lead.hard_brake {
                Some(true) => RuleEvidence::NoFault,
                Some(false) => RuleEvidence::Fault(cars[i]),
                None => RuleEvidence::Unknown,
            }
        }
    };
    let lateral_fault = match (a.lateral_towards_m, b.lateral_towards_m) {
        (Some(x), Some(y)) => {
            let candidate = if x >= 0.5 && y <= 0.2 {
                Some(0)
            } else if y >= 0.5 && x <= 0.2 {
                Some(1)
            } else {
                None
            };
            match (candidate, f.initial_signed_delta_s) {
                (None, _) => RuleEvidence::NotApplicable,
                (Some(_), None) => RuleEvidence::Unknown,
                (Some(i), Some(ds)) => {
                    let ahead = if i == 0 { ds < 0.0 } else { ds > 0.0 };
                    if ahead {
                        match f.alongside_30 {
                            Some(true) => RuleEvidence::Fault(cars[i]),
                            Some(false) => RuleEvidence::NoFault,
                            None => RuleEvidence::Unknown,
                        }
                    } else {
                        RuleEvidence::Fault(cars[i])
                    }
                }
            }
        }
        _ => RuleEvidence::Unknown,
    };
    // Behind in S is not itself a rear contact. Require the same incident
    // front-third/rear-third sample (no speed threshold here); its tick must
    // be the initial tick, where the blue flag target was actually observed.
    let blue_candidate = |rear: &crate::IncidentCarFeatures, lead: &crate::IncidentCarFeatures| {
        if !lead.blue_yield_known {
            return RuleEvidence::Unknown;
        }
        if lead.blue_yield_to != Some(rear.car) {
            return RuleEvidence::NotApplicable;
        }
        if rear.rear_unknown_closing_mps.is_some() {
            return RuleEvidence::Unknown;
        }
        if lead.rear_closing_mps.is_some() {
            return RuleEvidence::NoFault;
        }
        match (rear.rear_contact_tick, rear.rear_closing_mps) {
            (Some(t), Some(_)) if t == f.start_tick => RuleEvidence::Fault(rear.car),
            (Some(_), Some(_)) => RuleEvidence::Unknown,
            (None, None) => RuleEvidence::NotApplicable,
            _ => RuleEvidence::Unknown,
        }
    };
    let blue_fault = match f.initial_signed_delta_s {
        Some(ds) if ds > 0.0 => blue_candidate(a, b),
        Some(ds) if ds < 0.0 => blue_candidate(b, a),
        Some(_) => RuleEvidence::NotApplicable,
        None if a.blue_yield_known
            && b.blue_yield_known
            && a.blue_yield_to != Some(b.car)
            && b.blue_yield_to != Some(a.car) =>
        {
            RuleEvidence::NotApplicable
        }
        None => RuleEvidence::Unknown,
    };
    Features {
        cars,
        peak_force_n: event.peak_force_n.unwrap_or(f64::NAN),
        max_closing_mps: event.max_closing_mps.unwrap_or(f64::NAN),
        rejoin_fault,
        recent_self_loss: or(a.recent_self_loss, b.recent_self_loss),
        rear_fault,
        lateral_fault,
        blue_fault,
        first_corner: [a.first_corner, b.first_corner],
        damage: [
            or(a.spin_in_window, a.wheels_off_in_window),
            or(b.spin_in_window, b.wheels_off_in_window),
        ],
        retired: [a.retired_in_window, b.retired_in_window],
        rank_loss_two: [a.rank_loss_two, b.rank_loss_two],
    }
}

/// Every contact has one ruling. Weak contact and insufficient evidence are retained without sanction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ruling {
    pub decision_tick: u64,
    pub incident_id: u64,
    pub cars: [usize; 2],
    pub start_tick: u64,
    pub investigation_tick: Option<u64>,
    pub decision: Decision,
}

/// The sanctions are separate from the ruling list; three consumed warnings generate a second event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PenaltyKind {
    Warning = 1,
    FiveSeconds = 2,
    TenSeconds = 3,
    WarningAccumulation = 4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PenaltyEvent {
    pub decision_tick: u64,
    pub car: usize,
    pub opponent: usize,
    pub incident_id: u64,
    pub kind: PenaltyKind,
    pub seconds: u32,
    pub rule: Rule,
    pub reason: Outcome,
}

#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct StewardBook {
    threshold: Thresholds,
    warnings: Vec<WarningCount>,
    seconds: Vec<u32>,
    rulings: Vec<Ruling>,
    penalties: Vec<PenaltyEvent>,
    cursor: usize,
    investigations: usize,
}
impl StewardBook {
    pub(crate) fn new(
        n: usize,
        threshold: Thresholds,
    ) -> Result<Self, crate::IncidentCaptureError> {
        let mut warnings = Vec::new();
        let mut seconds = Vec::new();
        warnings
            .try_reserve_exact(n)
            .map_err(|_| crate::IncidentCaptureError::Capacity)?;
        seconds
            .try_reserve_exact(n)
            .map_err(|_| crate::IncidentCaptureError::Capacity)?;
        warnings.resize(n, WarningCount::default());
        seconds.resize(n, 0);
        Ok(Self {
            threshold,
            warnings,
            seconds,
            rulings: Vec::new(),
            penalties: Vec::new(),
            cursor: 0,
            investigations: 0,
        })
    }
    pub(crate) fn reserve(&mut self, n: usize) -> Result<(), crate::IncidentCaptureError> {
        self.rulings
            .try_reserve(n)
            .map_err(|_| crate::IncidentCaptureError::Capacity)?;
        self.penalties
            .try_reserve(
                n.checked_mul(2)
                    .ok_or(crate::IncidentCaptureError::Capacity)?,
            )
            .map_err(|_| crate::IncidentCaptureError::Capacity)
    }
    pub(crate) fn observe(&mut self, views: &[IncidentView]) {
        for v in &views[self.cursor..] {
            if v.event.kind != IncidentKind::Contact {
                continue;
            }
            match v.phase {
                ViewPhase::Threshold => self.investigations += 1,
                ViewPhase::Complete => {
                    if v.event.threshold_tick.is_some() {
                        self.investigations =
                            self.investigations.checked_sub(1).expect("known review");
                    }
                    self.apply(v.observed_tick, &v.event);
                }
                _ => {}
            }
        }
        self.cursor = views.len();
    }
    pub(crate) fn pending_investigations(&self) -> usize {
        self.investigations
    }
    fn apply(&mut self, tick: u64, event: &IncidentEvent) {
        let Some(f) = event.contact_features.as_ref() else {
            return;
        };
        let mut decision = decide(&evidence(event, f, self.threshold), self.threshold);
        // Unknown harm or fault cannot become an assigned responsibility or sanction.
        if decision.outcome == Outcome::Unknown {
            decision.responsible = None;
        }
        let cars = [f.car[0].car, f.car[1].car];
        let investigation_tick = event.threshold_tick;
        self.rulings.push(Ruling {
            decision_tick: tick,
            incident_id: event.id,
            cars,
            start_tick: event.start_tick,
            investigation_tick,
            decision,
        });
        let Some(car) = decision.responsible else {
            return;
        };
        let opponent = if car == cars[0] { cars[1] } else { cars[0] };
        let (kind, seconds) = match decision.outcome {
            Outcome::Warning => (PenaltyKind::Warning, 0),
            Outcome::FiveSeconds => (PenaltyKind::FiveSeconds, 5),
            Outcome::TenSeconds => (PenaltyKind::TenSeconds, 10),
            _ => return,
        };
        self.penalties.push(PenaltyEvent {
            decision_tick: tick,
            car,
            opponent,
            incident_id: event.id,
            kind,
            seconds,
            rule: decision.rule,
            reason: decision.outcome,
        });
        self.seconds[car] = self.seconds[car].saturating_add(seconds);
        if kind == PenaltyKind::Warning && self.warnings[car].record() {
            self.seconds[car] = self.seconds[car].saturating_add(5);
            self.penalties.push(PenaltyEvent {
                decision_tick: tick,
                car,
                opponent,
                incident_id: event.id,
                kind: PenaltyKind::WarningAccumulation,
                seconds: 5,
                rule: decision.rule,
                reason: Outcome::Warning,
            });
        }
    }
    pub(crate) fn rulings(&self) -> &[Ruling] {
        &self.rulings
    }
    pub(crate) fn penalties(&self) -> &[PenaltyEvent] {
        &self.penalties
    }
    pub(crate) fn seconds(&self, car: usize) -> u32 {
        self.seconds[car]
    }
    pub(crate) fn warnings(&self, car: usize) -> u8 {
        self.warnings[car].remaining()
    }
}

/// The legal result is independent of the race's live classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum OfficialStatus {
    Disabled = 0,
    Pending = 1,
    Final = 2,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OfficialRow {
    pub car: usize,
    pub original_position: u32,
    pub position: u32,
    pub laps: u32,
    pub checker_tick: Option<u64>,
    pub within_tick: Option<f64>,
    pub penalty_seconds: u32,
    pub remaining_warnings: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct OfficialClassification {
    pub status: OfficialStatus,
    pub rows: Vec<OfficialRow>,
}

pub(crate) fn sort_official(rows: &mut [OfficialRow]) {
    let adjusted = |r: &OfficialRow| {
        let fraction = r.within_tick.unwrap_or(0.0);
        let carry = if fraction == 1.0 { 1 } else { 0 };
        (
            r.checker_tick
                .unwrap_or(0)
                .saturating_add(r.penalty_seconds as u64 * 60)
                .saturating_add(carry),
            if carry == 1 || fraction == 0.0 {
                0.0
            } else {
                fraction
            },
        )
    };
    rows.sort_unstable_by(|a, b| match (a.checker_tick, b.checker_tick) {
        (Some(_), Some(_)) => {
            let (x, xf) = adjusted(a);
            let (y, yf) = adjusted(b);
            b.laps
                .cmp(&a.laps)
                .then(x.cmp(&y))
                .then(xf.total_cmp(&yf))
                .then(a.car.cmp(&b.car))
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.original_position.cmp(&b.original_position),
    });
    for (i, r) in rows.iter_mut().enumerate() {
        r.position = i as u32 + 1;
    }
}

fn optional<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or(String::new(), |x| x.to_string())
}
/// CSV rows used verbatim by the live and offline evaluator.
pub fn write_rulings(mut out: impl std::io::Write, rows: &[Ruling]) -> std::io::Result<()> {
    writeln!(out,"incident_id,start_tick,investigation_tick,decision_tick,car_a,car_b,responsible,rule,outcome")?;
    for r in rows {
        writeln!(
            out,
            "{},{},{},{},{},{},{},{:?},{:?}",
            r.incident_id,
            r.start_tick,
            optional(r.investigation_tick),
            r.decision_tick,
            r.cars[0],
            r.cars[1],
            optional(r.decision.responsible),
            r.decision.rule,
            r.decision.outcome
        )?;
    }
    Ok(())
}
/// CSV of warning and time-addition events.
pub fn write_penalties(mut out: impl std::io::Write, rows: &[PenaltyEvent]) -> std::io::Result<()> {
    writeln!(
        out,
        "decision_tick,car,opponent,incident_id,kind,seconds,rule,reason"
    )?;
    for r in rows {
        writeln!(
            out,
            "{},{},{},{},{:?},{},{:?},{:?}",
            r.decision_tick, r.car, r.opponent, r.incident_id, r.kind, r.seconds, r.rule, r.reason
        )?;
    }
    Ok(())
}

/// Offline replay of the same decision book from Stage 2 exported CSVs.
pub mod rejudge {
    use super::*;
    use crate::IncidentCarFeatures;
    use std::{
        collections::{BTreeMap, BTreeSet},
        io::{self, BufRead},
        str::FromStr,
    };
    fn bad(s: impl std::fmt::Display) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, s.to_string())
    }
    struct Header(BTreeMap<String, usize>);
    impl Header {
        fn parse(line: &str) -> io::Result<Self> {
            let mut map = BTreeMap::new();
            for (i, c) in line.split(',').enumerate() {
                if map.insert(c.to_string(), i).is_some() {
                    return Err(bad("duplicate column"));
                }
            }
            Ok(Self(map))
        }
        fn row<'a>(&self, line: &'a str) -> io::Result<Row<'a, '_>> {
            let v = line.split(',').collect::<Vec<_>>();
            if v.len() != self.0.len() {
                return Err(bad("column count"));
            }
            Ok(Row {
                header: self,
                cells: v,
            })
        }
    }
    struct Row<'a, 'h> {
        header: &'h Header,
        cells: Vec<&'a str>,
    }
    impl Row<'_, '_> {
        fn cell(&self, k: &str) -> io::Result<&str> {
            self.header
                .0
                .get(k)
                .and_then(|&i| self.cells.get(i))
                .copied()
                .ok_or_else(|| bad(format!("missing column {k}")))
        }
        fn get<T: FromStr>(&self, k: &str) -> io::Result<T> {
            self.cell(k)?
                .parse()
                .map_err(|_| bad(format!("invalid value {k}")))
        }
        fn opt<T: FromStr>(&self, k: &str) -> io::Result<Option<T>> {
            let s = self.cell(k)?;
            if s.is_empty() {
                Ok(None)
            } else {
                s.parse()
                    .map(Some)
                    .map_err(|_| bad(format!("invalid optional {k}")))
            }
        }
        fn car(&self, p: &str, id: usize) -> io::Result<IncidentCarFeatures> {
            macro_rules! opt {
                ($name:ident) => {
                    self.opt(&format!("{p}_{}", stringify!($name)))?
                };
            }
            Ok(IncidentCarFeatures {
                car: id,
                before_tick: opt!(before_tick),
                before_s: opt!(before_s),
                before_t: opt!(before_t),
                before_rank: opt!(before_rank),
                rejoin: opt!(rejoin),
                center_on_track: opt!(center_on_track),
                blue_yield_to: opt!(blue_yield_to),
                blue_yield_known: self.get(&format!("{p}_blue_yield_known"))?,
                first_corner: opt!(first_corner),
                lateral_towards_m: opt!(lateral_towards_m),
                max_braking_drop_mps: opt!(max_braking_drop_mps),
                hard_brake: opt!(hard_brake),
                rear_contact_tick: opt!(rear_contact_tick),
                rear_contact_substep: opt!(rear_contact_substep),
                rear_unknown_closing_mps: opt!(rear_unknown_closing_mps),
                rear_closing_mps: opt!(rear_closing_mps),
                recent_self_loss: opt!(recent_self_loss),
                spin_in_window: opt!(spin_in_window),
                wheels_off_in_window: opt!(wheels_off_in_window),
                retired_in_window: opt!(retired_in_window),
                worst_rank: opt!(worst_rank),
                worst_rank_tick: opt!(worst_rank_tick),
                rank_loss_two: opt!(rank_loss_two),
            })
        }
        fn event(&self) -> io::Result<Option<IncidentEvent>> {
            if self.cell("kind")? != "contact" {
                return Ok(None);
            }
            let a: usize = self.get("car")?;
            let b: usize = self.get("opponent")?;
            let start = self.get("detected_start_tick")?;
            let end: u64 = self.get("end_tick")?;
            let features = ContactFeatures {
                car: [self.car("a", a)?, self.car("b", b)?],
                start_tick: start,
                damage_end_tick: self.get("damage_end_tick")?,
                alongside_30: self.opt("alongside_30")?,
                initial_signed_delta_s: self.opt("initial_signed_delta_s")?,
            };
            let e = IncidentEvent {
                id: self.get("id")?,
                kind: IncidentKind::Contact,
                car: a,
                opponent: Some(b),
                start_tick: start,
                earliest_start_tick: self.opt("earliest_start_tick")?,
                end_tick: Some(end),
                latest_end_tick: self.opt("latest_end_tick")?,
                uncertain: self.get("uncertain")?,
                peak_force_n: self.opt("peak_force_n")?,
                max_closing_mps: self.opt("max_closing_mps")?,
                threshold_tick: self.opt("threshold_tick")?,
                initial_substep: self.opt("initial_substep")?,
                peak_tick: self.opt("peak_tick")?,
                peak_substep: self.opt("peak_substep")?,
                fastest_tick: self.opt("fastest_tick")?,
                fastest_substep: self.opt("fastest_substep")?,
                contact_features: Some(features),
            };
            if a >= b
                || b >= crate::CARS
                || end < start
                || features.damage_end_tick
                    != start.checked_add(600).ok_or_else(|| bad("tick overflow"))?
                || e.threshold_tick.is_some_and(|x| x < start || x > end)
                || end.checked_add(61).is_none()
            {
                return Err(bad("invalid event identity/time"));
            }
            Ok(Some(e))
        }
    }
    /// All complete contact rulings and sanctions, ordered by decision tick.
    pub struct Rejudged {
        pub rulings: Vec<Ruling>,
        pub penalties: Vec<PenaltyEvent>,
    }
    /// Adjusted thresholds require raw same-substep samples to find their first crossing;
    /// default thresholds use the recorded investigation start without speculation.
    pub fn evaluate(
        events: impl BufRead,
        raw: Option<impl BufRead>,
        threshold: Thresholds,
    ) -> io::Result<Rejudged> {
        if !threshold.force_n.is_finite()
            || threshold.force_n < 0.0
            || !threshold.closing_mps.is_finite()
            || threshold.closing_mps < 0.0
        {
            return Err(bad("invalid thresholds"));
        }
        let mut lines = events.lines();
        let header = Header::parse(&lines.next().ok_or_else(|| bad("missing header"))??)?;
        let mut all = Vec::new();
        let mut ids = BTreeSet::new();
        for line in lines {
            if let Some(e) = header.row(&line?)?.event()? {
                if !ids.insert(e.id) {
                    return Err(bad("duplicate incident id"));
                }
                all.push(e);
            }
        }
        let adjusted = threshold.force_n != Thresholds::default().force_n
            || threshold.closing_mps != Thresholds::default().closing_mps;
        if adjusted && raw.is_none() {
            return Err(bad("adjusted thresholds require contacts.csv"));
        }
        // Every recorded maximum and default threshold must be consistent even
        // if raw is not supplied. When raw is available, independently prove
        // episode endpoints, gaps, maxima and the first qualifying sample.
        let default = Thresholds::default();
        for e in &all {
            let peak = e
                .peak_force_n
                .filter(|x| x.is_finite() && *x > 0.0)
                .ok_or_else(|| bad("invalid peak force"))?;
            let close = e
                .max_closing_mps
                .filter(|x| x.is_finite())
                .ok_or_else(|| bad("invalid max closing"))?;
            if (peak >= default.force_n || close >= default.closing_mps)
                != e.threshold_tick.is_some()
            {
                return Err(bad("recorded threshold/maximum mismatch"));
            }
        }
        if let Some(raw) = raw {
            #[derive(Clone, Copy, Default)]
            struct Seen {
                first: Option<u64>,
                last: Option<u64>,
                force: Option<f64>,
                close: Option<f64>,
                default_t: Option<u64>,
                target: Option<u64>,
            }
            let mut stats = vec![Seen::default(); all.len()];
            let mut by_pair: BTreeMap<(usize, usize), Vec<(u64, u64, usize)>> = BTreeMap::new();
            for (i, e) in all.iter().enumerate() {
                by_pair
                    .entry((e.car, e.opponent.unwrap()))
                    .or_default()
                    .push((e.start_tick, e.end_tick.unwrap(), i));
            }
            for es in by_pair.values_mut() {
                es.sort_by_key(|e| e.0);
                if es.windows(2).any(|w| w[1].0.saturating_sub(w[0].1) <= 60) {
                    return Err(bad("overlapping/unseparated complete events"));
                }
            }
            let mut rows = raw.lines();
            let h = Header::parse(&rows.next().ok_or_else(|| bad("missing raw header"))??)?;
            let mut previous = None;
            for line in rows {
                let line = line?;
                let r = h.row(&line)?;
                let t: u64 = r.get("tick")?;
                let a: usize = r.get("a")?;
                let b: usize = r.get("b")?;
                let sub: u8 = r.get("substep")?;
                let force: f64 = r.get("force_n")?;
                let close: f64 = r.get("closing_mps")?;
                let key = (t, a, b, sub);
                if previous.is_some_and(|p| p >= key)
                    || sub >= 4
                    || !force.is_finite()
                    || !close.is_finite()
                    || force <= 0.0
                    || a >= b
                    || b >= crate::CARS
                {
                    return Err(bad("invalid raw sample/order"));
                }
                previous = Some(key);
                if let Some(es) = by_pair.get(&(a, b)) {
                    for &(start, end, i) in es {
                        if start <= t && t <= end {
                            let v = &mut stats[i];
                            if v.last.is_some_and(|x| t - x > 60) {
                                return Err(bad("missing raw sample interval"));
                            }
                            v.first.get_or_insert(t);
                            v.last = Some(t);
                            v.force =
                                Some(v.force.map_or(force, |x| if force > x { force } else { x }));
                            v.close =
                                Some(v.close.map_or(close, |x| if close > x { close } else { x }));
                            if force >= default.force_n || close >= default.closing_mps {
                                v.default_t.get_or_insert(t);
                            }
                            if force >= threshold.force_n || close >= threshold.closing_mps {
                                v.target.get_or_insert(t);
                            }
                            break;
                        }
                    }
                }
            }
            for (e, v) in all.iter_mut().zip(stats) {
                if v.first != Some(e.start_tick)
                    || v.last != e.end_tick
                    || v.force.map(f64::to_bits) != e.peak_force_n.map(f64::to_bits)
                    || v.close.map(f64::to_bits) != e.max_closing_mps.map(f64::to_bits)
                    || v.default_t != e.threshold_tick
                {
                    return Err(bad(format!("raw/complete event mismatch id {}", e.id)));
                }
                e.threshold_tick = v.target;
            }
        }
        all.sort_by_key(|e| {
            (
                e.start_tick
                    .saturating_add(600)
                    .max(e.end_tick.unwrap().saturating_add(61)),
                e.start_tick,
                e.car,
                e.opponent,
            )
        });
        let mut book = StewardBook::new(crate::CARS, threshold).map_err(|_| bad("capacity"))?;
        book.reserve(all.len()).map_err(|_| bad("capacity"))?;
        for e in all {
            book.apply(
                e.start_tick
                    .saturating_add(600)
                    .max(e.end_tick.unwrap().saturating_add(61)),
                &e,
            );
        }
        Ok(Rejudged {
            rulings: book.rulings,
            penalties: book.penalties,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decide(f: &Features) -> Decision {
        super::decide(f, Thresholds::default())
    }
    fn car(id: usize) -> crate::IncidentCarFeatures {
        crate::IncidentCarFeatures {
            car: id,
            before_tick: Some(100),
            before_s: Some(10.0),
            before_t: Some(0.0),
            before_rank: Some(id as u32 + 1),
            rejoin: Some(false),
            center_on_track: Some(true),
            blue_yield_to: None,
            blue_yield_known: true,
            first_corner: Some(false),
            lateral_towards_m: Some(0.0),
            max_braking_drop_mps: Some(0.0),
            hard_brake: Some(false),
            rear_contact_tick: None,
            rear_contact_substep: None,
            rear_unknown_closing_mps: None,
            rear_closing_mps: None,
            recent_self_loss: Some(false),
            spin_in_window: Some(false),
            wheels_off_in_window: Some(false),
            retired_in_window: Some(false),
            worst_rank: Some(id as u32 + 1),
            worst_rank_tick: Some(101),
            rank_loss_two: Some(false),
        }
    }
    fn contact() -> IncidentEvent {
        IncidentEvent {
            id: 1,
            kind: IncidentKind::Contact,
            car: 0,
            opponent: Some(1),
            start_tick: 101,
            earliest_start_tick: Some(101),
            end_tick: Some(101),
            latest_end_tick: Some(101),
            uncertain: false,
            peak_force_n: Some(30_000.0),
            max_closing_mps: Some(3.0),
            threshold_tick: Some(101),
            initial_substep: Some(0),
            peak_tick: Some(101),
            peak_substep: Some(0),
            fastest_tick: Some(101),
            fastest_substep: Some(0),
            contact_features: Some(ContactFeatures {
                car: [car(0), car(1)],
                start_tick: 101,
                damage_end_tick: 701,
                alongside_30: Some(true),
                initial_signed_delta_s: Some(1.0),
            }),
        }
    }
    fn eval(e: &IncidentEvent) -> Decision {
        let f = e.contact_features.as_ref().unwrap();
        decide(&evidence(e, f, Thresholds::default()))
    }
    #[test]
    fn adapter_rules_positive_and_negative_controls() {
        let mut e = contact();
        assert_eq!(eval(&e).rule, Rule::RacingIncident);
        let f = e.contact_features.as_mut().unwrap();
        f.car[0].rejoin = Some(true);
        assert_eq!(eval(&e).responsible, Some(0));
        e.contact_features.as_mut().unwrap().car[1].rejoin = Some(true);
        assert_eq!(eval(&e).responsible, None);
        e = contact();
        e.contact_features.as_mut().unwrap().car[0].recent_self_loss = Some(true);
        assert_eq!(eval(&e).rule, Rule::LossOfControl);
        e = contact();
        e.contact_features.as_mut().unwrap().car[0].rear_closing_mps = Some(3.0);
        assert_eq!(eval(&e).responsible, Some(0));
        e.contact_features.as_mut().unwrap().car[1].hard_brake = Some(true);
        assert_eq!(eval(&e).responsible, None);
        e.contact_features.as_mut().unwrap().car[1].hard_brake = Some(false);
        e.contact_features.as_mut().unwrap().car[1].rear_unknown_closing_mps = Some(3.0);
        assert_eq!(eval(&e).outcome, Outcome::Unknown);
        e = contact();
        e.contact_features.as_mut().unwrap().car[0].lateral_towards_m = Some(0.5);
        e.contact_features.as_mut().unwrap().car[1].lateral_towards_m = Some(0.2);
        assert_eq!(eval(&e).rule, Rule::Lateral);
        assert_eq!(eval(&e).responsible, Some(0));
        e.contact_features.as_mut().unwrap().initial_signed_delta_s = Some(-1.0);
        e.contact_features.as_mut().unwrap().alongside_30 = Some(false);
        assert_eq!(eval(&e).responsible, None);
        e = contact();
        e.contact_features.as_mut().unwrap().car[1].blue_yield_to = Some(0);
        assert_eq!(eval(&e).rule, Rule::RacingIncident);
        {
            let a = &mut e.contact_features.as_mut().unwrap().car[0];
            a.rear_contact_tick = Some(101);
            a.rear_contact_substep = Some(0);
            a.rear_closing_mps = Some(2.0);
        }
        assert_eq!(eval(&e).rule, Rule::BlueFlag);
        assert_eq!(eval(&e).responsible, Some(0));
        e.contact_features.as_mut().unwrap().car[1].blue_yield_to = Some(2);
        assert_eq!(eval(&e).rule, Rule::RacingIncident);
        e = contact();
        e.contact_features.as_mut().unwrap().car[0].rear_closing_mps = Some(3.0);
        e.contact_features.as_mut().unwrap().car[0].first_corner = Some(true);
        e.contact_features.as_mut().unwrap().car[0].spin_in_window = Some(true);
        assert_eq!(eval(&e).responsible, None);
        e.contact_features.as_mut().unwrap().car[1].spin_in_window = Some(true);
        assert_eq!(eval(&e).outcome, Outcome::FiveSeconds);
        e.contact_features.as_mut().unwrap().car[1].retired_in_window = Some(true);
        assert_eq!(eval(&e).outcome, Outcome::TenSeconds);
    }
    #[test]
    fn book_only_decides_complete_and_three_warnings_generate_one_extra() {
        let mut b = StewardBook::new(2, Thresholds::default()).unwrap();
        b.reserve(3).unwrap();
        let mut all = Vec::new();
        for i in 0..3 {
            let mut e = contact();
            e.id = i + 1;
            e.contact_features.as_mut().unwrap().car[0].rear_closing_mps = Some(3.0);
            all.push(IncidentView {
                observed_tick: 101 + i * 1000,
                phase: ViewPhase::Threshold,
                event: e,
            });
            b.observe(&all);
            #[cfg(feature = "snapshot-tools")]
            {
                use sim_snapshot::{Decoder, Encoder, OwnerCodec};
                let mut raw = Vec::new();
                StewardBookCheckpointCodec::write(&b, &mut Encoder::new(&mut raw)).unwrap();
                let mut d = Decoder::new(&raw);
                let restored = StewardBookCheckpointCodec::read(&mut d).unwrap();
                d.finish().unwrap();
                restored.snapshot_validate(2, &all).unwrap();
                let mut again = Vec::new();
                StewardBookCheckpointCodec::write(&restored, &mut Encoder::new(&mut again))
                    .unwrap();
                assert_eq!(raw, again);
                b = restored;
            }

            assert_eq!(b.pending_investigations(), 1);
            assert_eq!(b.rulings().len(), i as usize);
            all.push(IncidentView {
                observed_tick: 701 + i * 1000,
                phase: ViewPhase::Complete,
                event: e,
            });
            b.observe(&all);
            assert_eq!(b.pending_investigations(), 0);
        }
        b.observe(&all);
        assert_eq!(b.rulings().len(), 3);
        assert_eq!(b.penalties().len(), 4);
        assert_eq!(b.warnings(0), 0);
        assert_eq!(b.seconds(0), 5);
        assert_eq!(b.penalties()[3].kind, PenaltyKind::WarningAccumulation);
        assert_eq!(b.penalties()[3].incident_id, 3);
    }
    #[test]
    fn official_result_never_moves_lap_or_unfinished_group() {
        let row = |car, place, laps, tick, add| OfficialRow {
            car,
            original_position: place,
            position: place,
            laps,
            checker_tick: tick,
            within_tick: tick.map(|_| 0.5),
            penalty_seconds: add,
            remaining_warnings: 0,
        };
        let mut rows = vec![
            row(0, 1, 5, Some(100), 5),
            row(1, 2, 5, Some(200), 0),
            row(2, 3, 4, Some(50), 0),
            row(3, 4, 4, None, 10),
            row(4, 5, 5, None, 0),
        ];
        sort_official(&mut rows);
        assert_eq!(
            rows.iter().map(|r| r.car).collect::<Vec<_>>(),
            vec![1, 0, 2, 3, 4]
        );
        assert_eq!(rows[0].original_position, 2);
        assert_eq!(rows[0].position, 1);
        let mut ties = vec![row(2, 1, 5, Some(100), 5), row(1, 2, 5, Some(400), 0)];
        sort_official(&mut ties);
        assert_eq!(ties[0].car, 1);
        let mut boundary = vec![row(2, 1, 5, Some(100), 0), row(1, 2, 5, Some(101), 0)];
        boundary[0].within_tick = Some(1.0);
        boundary[1].within_tick = Some(0.0);
        sort_official(&mut boundary);
        assert_eq!(boundary[0].car, 1);
    }

    #[test]
    fn offline_rejudge_rejects_missing_raw_threshold_and_keeps_valid_same_ids() {
        let columns="id,kind,car,opponent,detected_start_tick,earliest_start_tick,end_tick,latest_end_tick,uncertain,peak_force_n,max_closing_mps,threshold_tick,initial_substep,peak_tick,peak_substep,fastest_tick,fastest_substep,damage_end_tick,alongside_30,initial_signed_delta_s";
        let names="before_tick,before_s,before_t,before_rank,rejoin,center_on_track,blue_yield_to,blue_yield_known,first_corner,lateral_towards_m,max_braking_drop_mps,hard_brake,rear_contact_tick,rear_contact_substep,rear_unknown_closing_mps,rear_closing_mps,recent_self_loss,spin_in_window,wheels_off_in_window,retired_in_window,worst_rank,worst_rank_tick,rank_loss_two";
        let mut csv = columns.to_string();
        for side in ["a", "b"] {
            for n in names.split(',') {
                csv.push_str(&format!(",{side}_{n}"));
            }
        }
        csv.push_str("\n1,contact,0,1,101,101,101,101,false,30000,3,101,0,101,0,101,0,701,true,1");
        for side in [0, 1] {
            let rear = if side == 0 { "101,0,,3" } else { ",,," };
            csv.push_str(&format!(",100,10,0,{},false,true,,true,false,0,0,false,{rear},false,false,false,false,{},101,false",side+1,side+1));
        }
        csv.push('\n');
        let header = "tick,a,b,substep,force_n,closing_mps\n";
        assert!(rejudge::evaluate(
            csv.as_bytes(),
            Some(header.as_bytes()),
            Thresholds::default()
        )
        .is_err());
        let bad = format!("{header}101,0,1,0,20000,3\n");
        assert!(
            rejudge::evaluate(csv.as_bytes(), Some(bad.as_bytes()), Thresholds::default()).is_err()
        );
        let raw = format!("{header}101,0,1,0,30000,3\n");
        let checked =
            rejudge::evaluate(csv.as_bytes(), Some(raw.as_bytes()), Thresholds::default()).unwrap();
        assert_eq!(checked.rulings[0].incident_id, 1);
        assert_eq!(checked.rulings[0].decision_tick, 701);
        assert_eq!(checked.rulings[0].decision.outcome, Outcome::Warning);
        let changed = rejudge::evaluate(
            csv.as_bytes(),
            Some(raw.as_bytes()),
            Thresholds {
                force_n: 31_000.0,
                closing_mps: 4.0,
            },
        )
        .unwrap();
        assert_eq!(changed.rulings[0].investigation_tick, None);
        assert_eq!(changed.rulings[0].decision.rule, Rule::WeakContact);
    }

    fn base() -> Features {
        Features {
            cars: [0, 1],
            peak_force_n: 30_000.0,
            max_closing_mps: 0.0,
            rejoin_fault: RejoinEvidence::NotApplicable,
            recent_self_loss: Some(false),
            rear_fault: RuleEvidence::Fault(0),
            lateral_fault: RuleEvidence::NotApplicable,
            blue_fault: RuleEvidence::NotApplicable,
            first_corner: [Some(false); 2],
            damage: [Some(false); 2],
            retired: [Some(false); 2],
            rank_loss_two: [Some(false); 2],
        }
    }
    #[test]
    fn priority_and_first_corner() {
        let mut f = base();
        f.first_corner = [Some(true); 2];
        assert_eq!(decide(&f).outcome, Outcome::NoPenalty);
        f.rejoin_fault = RejoinEvidence::Fault(1);
        assert_eq!(
            decide(&f),
            Decision {
                rule: Rule::Rejoin,
                responsible: Some(1),
                outcome: Outcome::Warning
            }
        );
        f.damage[0] = Some(true);
        assert_eq!(decide(&f).outcome, Outcome::FiveSeconds);
        f.retired[0] = Some(true);
        assert_eq!(decide(&f).outcome, Outcome::TenSeconds);
    }
    #[test]
    fn unknown_never_manufactures_a_fault() {
        let mut f = base();
        f.recent_self_loss = None;
        assert_eq!(decide(&f).outcome, Outcome::Unknown);
        f.recent_self_loss = Some(true);
        assert_eq!(decide(&f).rule, Rule::LossOfControl);
        f.recent_self_loss = Some(false);
        f.rear_fault = RuleEvidence::Fault(9);
        assert_eq!(decide(&f).outcome, Outcome::Unknown);
    }
    #[test]
    fn threshold_is_inclusive_and_weak_contact_is_not_penalised() {
        let mut f = base();
        f.peak_force_n = 29_999.0;
        f.max_closing_mps = 2.999;
        assert_eq!(decide(&f).rule, Rule::WeakContact);
        f.max_closing_mps = 3.0;
        assert_eq!(decide(&f).rule, Rule::Rear);
        f.max_closing_mps = f64::NAN;
        assert_eq!(decide(&f).outcome, Outcome::Unknown);
    }
    #[test]
    fn warning_three_is_consumed_and_next_starts_a_new_group() {
        let mut count = WarningCount::default();
        assert!(!count.record());
        assert!(!count.record());
        assert!(count.record());
        assert_eq!(count.remaining(), 0);
        assert!(!count.record());
        assert_eq!(count.remaining(), 1);
    }
    #[test]
    fn first_corner_only_counts_the_opponents_harm() {
        let mut f = base();
        f.first_corner = [Some(true); 2];
        f.damage[0] = Some(true);
        assert_eq!(decide(&f).outcome, Outcome::NoPenalty);
        f.damage[1] = Some(true);
        assert_eq!(decide(&f).outcome, Outcome::FiveSeconds);
    }
    #[test]
    fn decided_priority_does_not_read_later_features() {
        let mut f = base();
        f.rejoin_fault = RejoinEvidence::Fault(0);
        f.rear_fault = RuleEvidence::Fault(99);
        assert_eq!(decide(&f).rule, Rule::Rejoin);
        f.rejoin_fault = RejoinEvidence::Both;
        assert_eq!(decide(&f).outcome, Outcome::NoPenalty);
        f.rejoin_fault = RejoinEvidence::NotApplicable;
        f.recent_self_loss = Some(true);
        assert_eq!(decide(&f).rule, Rule::LossOfControl);
        f.recent_self_loss = Some(false);
        f.rear_fault = RuleEvidence::Fault(0);
        f.first_corner = [None; 2];
        f.damage[1] = Some(true);
        assert_eq!(decide(&f).outcome, Outcome::FiveSeconds);
    }
    #[test]
    fn exonerating_an_applicable_rule_stops_later_rules() {
        let mut f = base();
        f.rear_fault = RuleEvidence::NoFault;
        f.lateral_fault = RuleEvidence::Fault(1);
        assert_eq!(
            decide(&f),
            Decision {
                rule: Rule::Rear,
                responsible: None,
                outcome: Outcome::NoPenalty
            }
        );
    }
    #[test]
    fn thresholds_can_be_changed_or_rejected_without_replaying() {
        let f = base();
        assert_eq!(
            super::decide(
                &f,
                Thresholds {
                    force_n: 30_001.0,
                    closing_mps: 3.0
                }
            )
            .rule,
            Rule::WeakContact
        );
        assert_eq!(
            super::decide(
                &f,
                Thresholds {
                    force_n: f64::NAN,
                    closing_mps: 3.0
                }
            )
            .outcome,
            Outcome::Unknown
        );
        assert_eq!(
            super::decide(
                &f,
                Thresholds {
                    force_n: 30_000.0,
                    closing_mps: -1.0
                }
            )
            .outcome,
            Outcome::Unknown
        );
    }
}

#[cfg(feature = "snapshot-tools")]
#[path = "stewards_checkpoint.rs"]
mod checkpoint_schema;
#[cfg(feature = "snapshot-tools")]
pub(crate) use checkpoint_schema::StewardBookCheckpointCodec;
