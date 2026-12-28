//! Pure penalty decisions from already recorded, time-bounded features.
//! This module is not connected to RaceSession or the user interface yet.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule { WeakContact, Rejoin, LossOfControl, Rear, Lateral, BlueFlag, RacingIncident }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome { NoPenalty, Warning, FiveSeconds, TenSeconds, Unknown }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RejoinEvidence { Unknown, NotApplicable, Fault(usize), Both }

/// A rule can terminate the evaluation without assigning fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuleEvidence { Unknown, NotApplicable, Fault(usize), NoFault }

#[derive(Clone, Copy, Debug)]
pub(crate) struct Thresholds { pub force_n: f64, pub closing_mps: f64 }
impl Default for Thresholds {
    fn default() -> Self { Self { force_n: 30_000.0, closing_mps: 3.0 } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Decision {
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
        if self.0 == 3 { self.0 = 0; true } else { false }
    }
    pub(crate) fn remaining(self) -> u8 { self.0 }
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
    pub first_corner: Option<bool>,
    pub damage: [Option<bool>; 2],
    pub retired: [Option<bool>; 2],
    pub rank_loss_two: [Option<bool>; 2],
}

/// Decide only from the provided features; no world state or clock is read.
/// The caller must supply evidence fixed to the contract's incident windows.
pub(crate) fn decide(f: &Features, thresholds: Thresholds) -> Decision {
    let unknown = || Decision { rule: Rule::RacingIncident, responsible: None, outcome: Outcome::Unknown };
    if f.cars[0] == f.cars[1] || !f.peak_force_n.is_finite() || f.peak_force_n <= 0.0 || !f.max_closing_mps.is_finite() || !thresholds.force_n.is_finite() || thresholds.force_n < 0.0 || !thresholds.closing_mps.is_finite() || thresholds.closing_mps < 0.0 { return unknown(); }
    if f.peak_force_n < thresholds.force_n && f.max_closing_mps < thresholds.closing_mps {
        return Decision { rule: Rule::WeakContact, responsible: None, outcome: Outcome::NoPenalty };
    }
    let rejoin = match f.rejoin_fault {
        RejoinEvidence::Unknown => return unknown(),
        RejoinEvidence::NotApplicable => None,
        RejoinEvidence::Fault(car) => Some(car),
        RejoinEvidence::Both => return Decision {rule:Rule::Rejoin,responsible:None,outcome:Outcome::NoPenalty},
    };
    let (rule, car) = if let Some(car) = rejoin { if !f.cars.contains(&car) { return unknown(); } (Rule::Rejoin, car) } else {
        match f.recent_self_loss {
            None => return unknown(),
            Some(true) => return Decision { rule: Rule::LossOfControl, responsible: None, outcome: Outcome::NoPenalty },
            Some(false) => {}
        }
        let mut candidate = None;
        for (rule, feature) in [(Rule::Rear, f.rear_fault), (Rule::Lateral, f.lateral_fault), (Rule::BlueFlag, f.blue_fault)] {
            match feature {
                RuleEvidence::Unknown => return unknown(),
                RuleEvidence::Fault(car) => { if !f.cars.contains(&car) { return unknown(); } candidate = Some((rule, car)); break; }
                RuleEvidence::NoFault => return Decision {rule,responsible:None,outcome:Outcome::NoPenalty},
                RuleEvidence::NotApplicable => {}
            }
        }
        match candidate {
            Some(x) => x,
            None => return Decision { rule: Rule::RacingIncident, responsible: None, outcome: Outcome::NoPenalty },
        }
    };
    let opponent = if car == f.cars[0] { 1 } else { 0 };
    let (damage, retired, rank_loss_two) = (f.damage[opponent], f.retired[opponent], f.rank_loss_two[opponent]);
    if rule != Rule::Rejoin {
        let harm = match (damage, retired) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        };
        match (f.first_corner, harm) {
            (Some(true), Some(false)) => return Decision { rule, responsible: None, outcome: Outcome::NoPenalty },
            (None, Some(true)) => {},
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
    Decision { rule, responsible: Some(car), outcome }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decide(f: &Features) -> Decision { super::decide(f, Thresholds::default()) }
    fn base() -> Features { Features { cars:[0,1], peak_force_n:30_000.0, max_closing_mps:0.0, rejoin_fault:RejoinEvidence::NotApplicable, recent_self_loss:Some(false), rear_fault:RuleEvidence::Fault(0), lateral_fault:RuleEvidence::NotApplicable, blue_fault:RuleEvidence::NotApplicable, first_corner:Some(false), damage:[Some(false);2], retired:[Some(false);2], rank_loss_two:[Some(false);2] } }
    #[test] fn priority_and_first_corner() {
        let mut f=base(); f.first_corner=Some(true);
        assert_eq!(decide(&f).outcome,Outcome::NoPenalty);
        f.rejoin_fault=RejoinEvidence::Fault(1);
        assert_eq!(decide(&f),Decision {rule:Rule::Rejoin,responsible:Some(1),outcome:Outcome::Warning});
        f.damage[0]=Some(true); assert_eq!(decide(&f).outcome,Outcome::FiveSeconds);
        f.retired[0]=Some(true); assert_eq!(decide(&f).outcome,Outcome::TenSeconds);
    }
    #[test] fn unknown_never_manufactures_a_fault() {
        let mut f=base(); f.recent_self_loss=None;
        assert_eq!(decide(&f).outcome,Outcome::Unknown);
        f.recent_self_loss=Some(true);
        assert_eq!(decide(&f).rule,Rule::LossOfControl);
        f.recent_self_loss=Some(false); f.rear_fault=RuleEvidence::Fault(9);
        assert_eq!(decide(&f).outcome,Outcome::Unknown);
    }
    #[test] fn threshold_is_inclusive_and_weak_contact_is_not_penalised() {
        let mut f=base(); f.peak_force_n=29_999.0; f.max_closing_mps=2.999;
        assert_eq!(decide(&f).rule,Rule::WeakContact);
        f.max_closing_mps=3.0; assert_eq!(decide(&f).rule,Rule::Rear);
        f.max_closing_mps=f64::NAN; assert_eq!(decide(&f).outcome,Outcome::Unknown);
    }
    #[test] fn warning_three_is_consumed_and_next_starts_a_new_group() {
        let mut count=WarningCount::default();
        assert!(!count.record()); assert!(!count.record());
        assert!(count.record()); assert_eq!(count.remaining(), 0);
        assert!(!count.record()); assert_eq!(count.remaining(), 1);
    }
    #[test] fn first_corner_only_counts_the_opponents_harm() {
        let mut f=base(); f.first_corner=Some(true); f.damage[0]=Some(true);
        assert_eq!(decide(&f).outcome,Outcome::NoPenalty);
        f.damage[1]=Some(true); assert_eq!(decide(&f).outcome,Outcome::FiveSeconds);
    }
    #[test] fn decided_priority_does_not_read_later_features() {
        let mut f=base(); f.rejoin_fault=RejoinEvidence::Fault(0); f.rear_fault=RuleEvidence::Fault(99);
        assert_eq!(decide(&f).rule,Rule::Rejoin);
        f.rejoin_fault=RejoinEvidence::Both; assert_eq!(decide(&f).outcome,Outcome::NoPenalty);
        f.rejoin_fault=RejoinEvidence::NotApplicable; f.recent_self_loss=Some(true);
        assert_eq!(decide(&f).rule,Rule::LossOfControl);
        f.recent_self_loss=Some(false); f.rear_fault=RuleEvidence::Fault(0);
        f.first_corner=None; f.damage[1]=Some(true);
        assert_eq!(decide(&f).outcome,Outcome::FiveSeconds);
    }
    #[test] fn exonerating_an_applicable_rule_stops_later_rules() {
        let mut f=base(); f.rear_fault=RuleEvidence::NoFault;
        f.lateral_fault=RuleEvidence::Fault(1);
        assert_eq!(decide(&f),Decision {rule:Rule::Rear,responsible:None,outcome:Outcome::NoPenalty});
    }
    #[test] fn thresholds_can_be_changed_or_rejected_without_replaying() {
        let f=base();
        assert_eq!(super::decide(&f,Thresholds {force_n:30_001.0,closing_mps:3.0}).rule,Rule::WeakContact);
        assert_eq!(super::decide(&f,Thresholds {force_n:f64::NAN,closing_mps:3.0}).outcome,Outcome::Unknown);
        assert_eq!(super::decide(&f,Thresholds {force_n:30_000.0,closing_mps:-1.0}).outcome,Outcome::Unknown);
    }
}
