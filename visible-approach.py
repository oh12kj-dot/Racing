from pathlib import Path
p=Path("build/pit-team-strategy-v4-1214/crates/sim-session/src/team_pit.rs")
s=p.read_text(encoding="utf8")
s=s.replace("    pub decisions: [Option<Decision>; CARS],","""    pub decisions: [Option<Decision>; CARS],
    last_t: [f64; CARS],
    prior_t: [f64; CARS],""",1)
s=s.replace("            decisions: [None; CARS],","""            decisions: [None; CARS],
            last_t: [0.0; CARS],
            prior_t: [0.0; CARS],""",1)
marker="        let eligible = |i: usize, c: &PitCarInput| {"
s=s.replace(marker,"""        // A half-second public timing sample distinguishes a visible peel-off
        // from a car merely passing near the mouth of the branch.
        let dry_long_service = !self.wet && self.min_stop >= 6.0;
        if dry_long_service && world.sim_tick().is_multiple_of(30) {
            self.prior_t = self.last_t;
            self.last_t = std::array::from_fn(|i| cars[i].t);
        }
"""+marker,1)
s=s.replace("            let mut follow_loss: f64 = 0.0;","""            let mut follow_loss: f64 = 0.0;
            let mut approach_delay: f64 = 0.0;
            let arrival_at_limiter = (self.def.entry_start_s-c.s).rem_euclid(length)
                / own.speed.clamp(20.0,60.0)
                + (self.def.limit_start_s-self.def.entry_start_s).rem_euclid(length)/24.0;""",1)
marker="                let time_to_exit ="
s=s.replace(marker,"""                if dry_long_service {
                    // Predict an experienced queue time only when there's a
                    // visible slowed body near the entry ramp/limiter.
                    approach_delay = approach_delay.max(observed_approach_delay(
                        &self.def, length, *other, self.prior_t[j], arrival_at_limiter,
                    ));
                }
"""+marker,1)
s=s.replace("visible_lane: lane.min(2.0),","visible_lane: lane.min(2.0).max(approach_delay),",1)
a=s.index("fn lap_pace(")
s=s[:a]+'''/// Approximate loss behind an already-visible entry queue, based on the
/// curved ramp itself rather than final-lane t or any private call signal.
fn observed_approach_delay(def: &PitLaneDef, length: f64, other: PublicTiming, old_t: f64, ego_eta: f64) -> f64 {
    let approach = (def.limit_start_s-def.entry_start_s).rem_euclid(length);
    let progress = (other.s-def.entry_start_s).rem_euclid(length);
    if progress > approach+40.0 || other.speed > 0.75*def.cap_mps { return 0.0; }
    let Some(center) = def.road_center_t(other.s,length) else { return 0.0; };
    let outward = (def.lane_t-def.entry_join_t).signum();
    let drift = (other.t-old_t)*outward;
    let gap = (other.t-center).abs();
    let visibly_committed = (other.t-def.entry_join_t)*outward > 1.8 || drift > 0.25;
    let confidence = if gap <= def.lane_half_width && visibly_committed {
        1.00
    } else if gap <= def.lane_half_width+0.85 && drift > 0.35 {
        0.55
    } else {
        return 0.0;
    };
    // For the first 40 m of the limiting lane, estimate when the slow
    // entrant's body is no longer constraining the pinch. Do not infer
    // the next entry from cars still racing or extrapolate a stopped
    // car indefinitely: this score alone is not safety enforcement.
    let observed_speed = other.speed.clamp(4.5,def.cap_mps.max(4.5));
    let eta_clear = (approach+40.0-progress) / observed_speed;
    confidence * (eta_clear - ego_eta).clamp(0.0, 3.5)
}

'''+s[a:]
p.write_text(s,encoding="utf8")
