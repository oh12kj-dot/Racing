from pathlib import Path
p=Path('crates/sim-driver/src/rejoin.rs')
s=p.read_text(encoding='utf-8')
s=s.replace('fn edge_damping_enabled() -> bool {\n    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();\n    *ENABLED.get_or_init(||std::env::var_os("RACING_REJOIN_EDGE_DAMP").is_some())\n}', '''#[derive(Clone, Copy)]
struct DampingProbe { center:bool, edge:bool, after:u64 }
fn damping_probe() -> DampingProbe {
    static OPT:std::sync::OnceLock<DampingProbe> = std::sync::OnceLock::new();
    *OPT.get_or_init(||DampingProbe {
        center:std::env::var_os("RACING_REJOIN_CENTER_DAMP").is_some(),
        edge:std::env::var_os("RACING_REJOIN_EDGE_DAMP").is_some(),
        after:std::env::var("RACING_REJOIN_DAMP_AFTER").ok().and_then(|x|x.parse().ok()).unwrap_or(0),
    })
}''')
s=s.replace('        let edge_candidate = edge_damping_enabled() && self.age >= 6 * TICKS_PER_S_U32;', '''        let damping=damping_probe();
        let edge_candidate = (damping.edge || damping.center) && i.tick>=damping.after && self.age >= 6 * TICKS_PER_S_U32;''')
s=s.replace('            let near_edge=(-1.10..=2.50).contains(&edge)\n                && matches!(pavement,SurfaceKind::Asphalt|SurfaceKind::Kerb)', '''            let edge_zone=damping.edge && (-1.10..=2.50).contains(&edge)
                && matches!(pavement,SurfaceKind::Asphalt|SurfaceKind::Kerb);
            let center_zone=damping.center && edge>=ext+0.65 && pavement==SurfaceKind::Asphalt;
            let near_edge=(edge_zone || center_zone)''')
s=s.replace('if *flips>=3 && !blocked', 'if *flips>=if center_zone {4}else{3} && !blocked')
s=s.replace('eprintln!("DAMP_EDGE {} {:.3} {:.3} {:.3} {:.3}",i.tick,s,p.t,psi,p.yaw_rate);', 'eprintln!("DAMP_STEER {} {:.3} {:.3} {:.3} {:.3} center={center_zone}",i.tick,s,p.t,psi,p.yaw_rate);')
p.write_text(s,encoding='utf-8',newline='\n')
