from pathlib import Path
p=Path("build/pit-team-strategy-v3-1214/crates/sim-session/src/team_pit.rs")
s=p.read_text(encoding="utf8").replace("    visible_lane: f64,\n    wet: bool,","    visible_lane: f64,\n    wet: bool,\n    short_service: bool,",1)
a=s.index("    let cold_traffic =")
b=s.index("    let reason = if o.lap",a)
s=s[:a]+'''    let now_traffic = o.now_traffic + o.visible_lane;
    let (now_cost, wait_cost, confidence_margin) = if o.short_service {
        // A parallel four-wheel service gives fewer seconds to recover from a
        // poor rejoin prediction. Retain the more conservative confidence
        // allowance calibrated for the single-seater, not the GT3 estimate.
        let short_stop_margin = if o.wet { 0.36 } else { 0.62 };
        (now_traffic + short_stop_margin + long_stint,
            o.next_traffic + tyre_benefit + o.follow_loss, 0.28)
    } else {
        let cold_traffic = if o.wet { 0.10 } else { 0.20 };
        // At the first decision a small apparent advantage is not worth acting
        // on a full-lap extrapolation. At lap 4 delaying consumes the final
        // discretionary chance to choose a gap, so take a smaller margin.
        let confidence_margin = if o.lap == o.first { 0.42 } else { 0.20 };
        ((1.0 + cold_traffic) * o.now_traffic + o.visible_lane + long_stint,
            (1.0 + cold_traffic) * o.next_traffic + tyre_benefit + o.follow_loss,
            confidence_margin)
    };
'''+s[b:]
s=s.replace("                wet: self.wet,","                wet: self.wet,\n                short_service: self.min_stop < 6.0,",1)
s=s.replace("            wet: false,","            wet: false,\n            short_service: false,",1)
a=s.index("    #[test]\n    fn public_timing")
s=s[:a]+'''    #[test]
    fn short_parallel_service_keeps_the_verified_formula_margin() {
        let base = Outlook { wear: 0.025, ..neutral() };
        let short = Outlook { short_service: true, ..base };
        assert_eq!(decide(base).reason, Reason::TyreBenefit);
        assert_eq!(decide(short).reason, Reason::Wait);
        let final_chance = Outlook { lap: 5, ..short };
        assert_eq!(decide(final_chance).reason, Reason::Deadline);
    }

'''+s[a:]
p.write_text(s,encoding="utf8")
