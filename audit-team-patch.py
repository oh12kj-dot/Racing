from pathlib import Path
p=Path("build/pit-team-strategy-1214/crates/sim-session/src/pit_timing.rs")
s=p.read_text(encoding="utf8").replace("    let mut pit_contact_ticks = 0;","    let mut last_decision = [None; CARS];\n    let mut pit_contact_ticks = 0;",1)
s=s.replace("            let m = &mut mark[i];","""            if let Some(decision) = s.pit.team_strategy.as_ref().and_then(|a| a.decisions[i]) {
                if last_decision[i] != Some(decision.lap) {
                    println!("TEAMDECISION car={} lap={} reason={:?} now={:.3} wait={:.3}",
                        i+1, decision.lap, decision.reason, decision.now_cost, decision.wait_cost);
                    last_decision[i] = Some(decision.lap);
                }
            }
            let m = &mut mark[i];""",1)
s=s.replace("            assert_eq!(ctl.stops(i), 1);","""            assert_eq!(ctl.stops(i), 1);
            if let Some(strategy) = &s.pit.team_strategy {
                let decision = strategy.decisions[i].expect("every stop was a team decision or deadline");
                assert_eq!(Some(decision.lap), ctl.entry_lap(i));
                assert_ne!(decision.reason, super::team_pit::Reason::Wait);
            }""",1)
p.write_text(s,encoding="utf8")
