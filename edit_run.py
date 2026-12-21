from pathlib import Path
p=Path('crates/sim-driver/src/engagement.rs')
s=p.read_bytes()
b=lambda x:x.replace('\n','\r\n').encode() if b'\r\n' in s else x.encode()
a='''        // (1) Close: the bumper gap in `(0, g_pair + 5 m]` with `g_pair = d0 + h_pair v`'''
pos=s.index(b(a))
# Candidacy before straight wake veto: real speed deltas can come from differences in exits.
end=s.index(b('        // Keep-not-present')) if b('Keep-not-present') in s else 0
head='''        // (1) Close:'''
s=s.replace(b('''        if dive.is_none() && !straight_ok && !loss {
            self.decision = "no_dive_or_tow_straight";
            return;
        }
'''),b(''))
begin=s.index(b('        // Earlier pull-out'))
end=s.index(b('        if self.live_abort\n            && dive.is_none()'),begin)
s=s[:begin]+s[end:]
pos=s.index(b('        if !(gap > 0.0 && gap <= g_pair + TOW_MARGIN_M)'))
s=s[:pos]+b('''        // Earlier pull-out for a persistent measured run, even without significant wake.
        // Reserve braking margin and require a genuine straight before releasing the lane.
        let early_straight = !ahead.in_zone && ahead.start.is_some_and(|d| {
            let t = d / v.max(1.0);
            let run = self.closing_05().unwrap_or(0.0).min(v - opp.v);
            v > 30.0 && opp.v > 25.0 && opp.yaw_rel.abs() < 0.10
                && t > T_PULL_S && t <= 7.0
                && env.trajectory.curvature_at(s).abs() < 0.002
                && env.trajectory.curvature_at(track.wrap_s(s + v)).abs() < 0.002
                && run >= 2.5
                && gap + 2.0 * (opp.half_length + env.ego_half_length) + 2.0 <= run * (t - 0.6)
        });
        if dive.is_none() && !straight_ok && !loss && !early_straight {
            self.decision = "no_dive_or_tow_straight";
            return;
        }
''')+s[pos:]
# Keep normal conflict checks and diagnostic labels unchanged on the non-candidate.
p.write_bytes(s)
