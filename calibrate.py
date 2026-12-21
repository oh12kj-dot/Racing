from pathlib import Path
p=Path("build/pit-team-strategy-v2-1214/crates/sim-session/src/team_pit.rs")
s=p.read_text(encoding="utf8")
a=s.index("    let warmup = if o.wet")
b=s.index("    } else if o.follow_loss",a)
s=s[:a]+'''    let long_stint = if o.lap == o.first { 0.52 } else { 0.04 };
    // Both alternatives include a cold out-lap. Its common cost cancels.
    // The differential is having to merge/defend on those tyres in traffic.
    let cold_traffic = if o.wet { 0.10 } else { 0.20 };
    let now_traffic = o.now_traffic + o.visible_lane;
    let now_cost = (1.0 + cold_traffic) * o.now_traffic + o.visible_lane + long_stint;
    let wait_cost = (1.0 + cold_traffic) * o.next_traffic + tyre_benefit + o.follow_loss;
    // At the first decision a small apparent advantage is not worth acting on
    // a full-lap traffic projection. At lap 4, delaying consumes our last
    // discretionary chance to choose a gap, so use a smaller confidence margin.
    let confidence_margin = if o.lap == o.first { 0.42 } else { 0.20 };
    let reason = if o.lap == o.last {
        Reason::Deadline
    } else if now_cost + confidence_margin >= wait_cost {
        Reason::Wait
'''+s[b:]
p.write_text(s,encoding="utf8")
