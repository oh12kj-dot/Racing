from pathlib import Path
source=Path("build/pit-path-release-1214/crates/sim-session/src/pit_timing.rs").read_text()
start=source.index("            if ctl.is_called(i) && s.world.track().surface_at(e.coord) == SurfaceKind::PitLane {")
end=source.index("            nan +=",start)
block=source[start:end]
p=Path("build/pit-team-strategy-v3-1214/crates/sim-session/src/pit_timing.rs")
s=p.read_text()
i=s.index("            if ctl.is_called(i) && s.world.track().surface_at(e.coord) == SurfaceKind::PitLane {")
j=s.index("            nan +=",i)
p.write_text(s[:i]+block+s[j:])
