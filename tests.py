from pathlib import Path
p=Path("build/pit-path-release-1214/crates/sim-race/src/pit.rs")
s=p.read_text(encoding="utf-8")
i=s.index("    #[test]\n    fn fast_lane_release_considers")
s=s[:i]+"""    #[test]
    fn swept_release_distinguishes_through_and_working_side_traffic() {
        let mut p = ctl(2, 3);
        p.set_fast_lane_release_forecast(true);
        let (s, _) = p.box_of(0);
        let mut rows = [car(3, s, 20.0, 0.0, 0), car(3, s-30.0, 19.8, 2.0, 0)];
        assert!(p.lane_clear(0, 0, &rows));
        rows[1].t = 15.0;
        rows[1].speed = 15.0;
        assert!(!p.lane_clear(0, 0, &rows));
        rows[1].t = 5.0;
        assert!(p.lane_clear(0, 0, &rows));
        rows[1].t = f64::NAN;
        assert!(!p.lane_clear(0, 0, &rows));
        rows[1] = car(3, s-15.0, 20.0, 0.0, 0);
        assert!(p.lane_clear(0, 0, &rows));
        p.cars[1].state = PitState::Released;
        p.cars[1].released_tick = Some(0);
        assert!(!p.lane_clear(0, 0, &rows));
    }

"""+s[i:]
s=s.replace("tick - r <= RELEASED_ROLLING_TICKS","tick.saturating_sub(r) <= RELEASED_ROLLING_TICKS")
p.write_text(s,encoding="utf-8")
a=Path("build/pit-release-audit-1214/crates/sim-session/src/pit_timing.rs").read_text(encoding="utf-8")
b=Path("build/pit-path-release-1214/crates/sim-session/src/pit_timing.rs")
s=b.read_text(encoding="utf-8")
import difflib
base=__import__("subprocess").check_output(["git","-C","build/pit-release-audit-1214","show","HEAD:crates/sim-session/src/pit_timing.rs"]).decode()
for line in []: pass
for op,i,j,k,l in difflib.SequenceMatcher(a=base.splitlines(True),b=a.splitlines(True),autojunk=False).get_opcodes():
 if op=="insert":
  anchor="".join(base.splitlines(True)[i-3:i])
  assert s.count(anchor)==1
  s=s.replace(anchor,anchor+"".join(a.splitlines(True)[k:l]))
b.write_text(s,encoding="utf-8")
