from pathlib import Path
p=Path("build/pit-path-release-1214/crates/sim-race/src/pit.rs")
s=p.read_text(encoding="utf-8")
s=s.replace("    anticipate_fast_lane: bool,\n","    anticipate_fast_lane: bool,\n    swept_release_forecast: bool,\n",1)
s=s.replace("            anticipate_fast_lane: false,\n","            anticipate_fast_lane: false,\n            swept_release_forecast: false,\n",1)
k="""    pub fn set_fast_lane_release_forecast(&mut self, enabled: bool) {
        self.anticipate_fast_lane = enabled;
    }"""
s=s.replace(k,k+"""

    /// Select a spatiotemporal bay-exit forecast instead of the gap heuristic.
    /// This switch is independent of the legacy fast-lane headway setting.
    pub fn set_swept_release_forecast(&mut self, enabled: bool) {
        self.swept_release_forecast = enabled;
        self.motion_sample = None;
        self.prior_motion = None;
    }""",1)
s=s.replace("if self.anticipate_fast_lane && running {","if self.swept_release_forecast && running {",1)
s=s.replace("""            if !self.anticipate_fast_lane {
                return !(in_band && (o.speed > STOPPED_MPS || rolling_soon)
                    && d >= -RELEASE_BEHIND_M && d <= RELEASE_AHEAD_M);
            }""","""            if !self.swept_release_forecast {
                let rear = if self.anticipate_fast_lane {
                    RELEASE_BEHIND_M.max(o.speed.min(self.def.limit_mps) * 4.1 + 6.0)
                } else {
                    RELEASE_BEHIND_M
                };
                return !(in_band && (o.speed > STOPPED_MPS || rolling_soon)
                    && d >= -rear && d <= RELEASE_AHEAD_M);
            }""",1)
i=s.index("fn swept_release_distinguishes_through_and_working_side_traffic")
j=s.index("#[test]",i)
s=s[:i]+s[i:j].replace("p.set_fast_lane_release_forecast(true);","p.set_swept_release_forecast(true);")+s[j:]
p.write_text(s,encoding="utf-8")
