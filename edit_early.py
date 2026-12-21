from pathlib import Path
p=Path('crates/sim-driver/src/engagement.rs')
s=p.read_bytes().decode()
a='''        if self.live_abort
            && dive.is_none()
            && !loss
            && ahead.start.is_none_or(|d| d > v * T_PULL_S)
'''
b='''        // Earlier pull-out is only warranted on a true run with time to get entirely
        // past before braking. Keep the existing geometry, traffic and bailout gates.
        let early_straight = straight_ok && !ahead.in_zone && ahead.start.is_some_and(|d| {
            let t = d / v.max(1.0);
            let run = closing_05.unwrap_or(0.0);
            t <= 6.0
                && run >= 2.5
                && gap + 2.0 * (opp.half_length + env.ego_half_length) + 2.0 <= run * (t - 0.4)
        });
        if self.live_abort
            && dive.is_none()
            && !loss
            && !early_straight
            && ahead.start.is_none_or(|d| d > v * T_PULL_S)
'''
a = a.replace(chr(10),chr(13)+chr(10)) if chr(13) in s else a
b = b.replace(chr(10),chr(13)+chr(10)) if chr(13) in s else b
assert a in s
p.write_bytes(s.replace(a,b).encode())

