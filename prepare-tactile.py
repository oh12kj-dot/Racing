from pathlib import Path
p=Path('crates/sim-driver/src/rejoin.rs');s=p.read_text(encoding='utf-8')
s=s.replace('    pub perceived: &\'a PerceivedSelf,','''    pub perceived: &'a PerceivedSelf,
    /// Fresh filtered body cues from the ordinary stabilisation channel.
    pub tactile: &'a PerceivedSelf,''',1)
s=s.replace('let dir=if p.yaw_rate>0.35 {1} else if p.yaw_rate< -0.35 {-1} else {0};','let dir=if i.tactile.yaw_rate>0.35 {1} else if i.tactile.yaw_rate< -0.35 {-1} else {0};')
s=s.replace('                let bearing=wrap_angle((edge_target-p.t).datan2(ahead)-psi);\n                let rate=p.yaw_rate-p.speed*road.curvature;\n                steer=clamp(-bearing/0.95+0.24*rate,-0.62,0.62);','''                let fresh_psi=wrap_angle(i.tactile.heading_error+i.trajectory.heading_offset_at(i.tactile.s));
                let bearing=wrap_angle((edge_target-p.t).datan2(ahead)-fresh_psi);
                let rate=i.tactile.yaw_rate-p.speed*road.curvature;
                steer=clamp(-bearing/0.95+0.24*rate,-0.62,0.62);''')
import re
# Unit fixture has no separate perceptual delay channel; reuse its supplied state.
s=re.sub(r'(                perceived: (&?[A-Za-z_][A-Za-z0-9_]*),\n)',r'\1                tactile: \2,\n',s)
p.write_text(s,encoding='utf-8',newline='\n')
p=Path('crates/sim-driver/src/driver.rs');s=p.read_text(encoding='utf-8')
a=s.index('&RejoinInput {'); b=s.index('                        perceived: &perceived,', a)+len('                        perceived: &perceived,')
s=s[:b]+'\n                        tactile: &stabilise,'+s[b:]
p.write_text(s,encoding='utf-8',newline='\n')
