from pathlib import Path
p=Path('crates/sim-driver/src/rejoin.rs')
s=p.read_text(encoding='utf8')
s=s.replace('app_weave: (i8, u8),','app_weave: (i8, u8, bool),')
s=s.replace('self.app_weave = (0, 0);','self.app_weave = (0, 0, false);')
s=s.replace('        for c in cars {\n            nearby |=','        let mut slow_followers = 0u8;\n        for c in cars {\n            if (-45.0..=-5.0).contains(&c.ds) && c.s_dot > 3.0 && c.s_dot < 23.0 && (c.t-p.t).abs() < 6.0 {\n                slow_followers = slow_followers.saturating_add(1);\n            }\n            nearby |=')
s=s.replace('let (last, flips) = &mut self.app_weave;', 'let (last, flips, assisting) = &mut self.app_weave;')
s=s.replace('''                if *flips >= 2 {
                    steer = clamp(-bearing / 0.82 + 0.19 * p.yaw_rate, -0.75, 0.75);
                }''','''                // Hand off an established queue, not a temporary slowdown after
                // the first movement of a car coming back onto the road.
                if *flips >= 2 && self.age >= 10 * TICKS_PER_S_U32 && slow_followers >= 2 {
                    *assisting = true;
                }
                if *assisting {
                    steer = clamp(-bearing / 0.82 + 0.19 * p.yaw_rate, -0.75, 0.75);
                }''')
p.write_text(s,encoding='utf8')
