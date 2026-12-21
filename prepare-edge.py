from pathlib import Path
p=Path('crates/sim-driver/src/rejoin.rs')
s=p.read_text(encoding='utf-8')
s=s.replace('    age: u32,','''    age: u32,
    /// Sustained reversal detector for low-speed, edge-contained recovery.
    edge_weave: (i8, u8, u8, bool),''',1)
s=s.replace('            self.age = 0;','''            self.age = 0;
            self.edge_weave = (0, 0, 0, false);''',1)
s=s.replace('        let mut nearby = false;','''        let mut nearby = false;
        let mut edge_peer = false;
        let edge_candidate = edge_damping_enabled() && self.age >= 6 * TICKS_PER_S_U32;
        let edge_target = clamp(p.t, lo + 0.20, hi - 0.20);''',1)
s=s.replace('        for c in cars {','''        for c in cars {
            if edge_candidate && c.ds.abs() < 130.0 && (c.t - p.t).abs() < 15.0 {
                let (cl,cw)=projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
                let (pl, pw)=projected_half_extents(i.half_length,i.half_width,psi);
                let low=p.t.min(edge_target);
                let high=p.t.max(edge_target);
                edge_peer |= [0.,0.4,0.8,1.2,1.6].into_iter().any(|u| {
                    let x=c.ds+(c.s_dot-p.speed)*u;
                    let y=c.t+c.t_dot*u;
                    x.abs()<cl+pl+3.0+u*u && y>low-pw-cw-0.9-u*u && y<high+pw+cw+0.9+u*u
                });
            }''',1)
m='        self.throttle_cap = if i.rear_slip > REJOIN_TC_SLIP {'
assert s.count(m)==1
s=s.replace(m,'''        if edge_candidate {
            let road=i.track.frame_at(s);
            let edge=(road.width_left-p.t).min(road.width_right+p.t);
            let pavement=i.track.surface_at(TrackCoord::new(p.s,p.t));
            let near_edge=(-1.10..=2.50).contains(&edge)
                && matches!(pavement,SurfaceKind::Asphalt|SurfaceKind::Kerb)
                && (7.0..=11.5).contains(&p.speed) && psi.abs()<0.73 && road.curvature.abs()<0.004;
            let (last, flips, outside, on)=&mut self.edge_weave;
            if near_edge {
                *outside=0;
                let dir=if p.yaw_rate>0.35 {1} else if p.yaw_rate< -0.35 {-1} else {0};
                if dir!=0 {
                    if *last!=0 && *last!=dir {*flips=flips.saturating_add(1);}
                    *last=dir;
                }
                if *flips>=3 && !blocked && !edge_peer && !*on {
                    *on=true;
                    if std::env::var_os("RACING_SLOW_WEAVE_TRACE").is_some() {
                        eprintln!("DAMP_EDGE {} {:.3} {:.3} {:.3} {:.3}",i.tick,s,p.t,psi,p.yaw_rate);
                    }
                }
            } else {
                *outside=outside.saturating_add(1);
                if *outside>18 {*last=0;*flips=0;*on=false;}
            }
            // Same capped recovery, same exit rules and same destination side.
            // Do not use the aid into a peer or on loose/low-grip ground.
            if *on && near_edge && !blocked && !edge_peer {
                let bearing=wrap_angle((edge_target-p.t).datan2(ahead)-psi);
                let rate=p.yaw_rate-p.speed*road.curvature;
                steer=clamp(-bearing/0.95+0.24*rate,-0.62,0.62);
            }
        }
'''+m)
x='impl Rejoin {'
assert s.count(x)==1
s=s.replace(x,'''fn edge_damping_enabled() -> bool {
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(||std::env::var_os("RACING_REJOIN_EDGE_DAMP").is_some())
}

'''+x)
p.write_text(s,encoding='utf-8',newline='\n')
