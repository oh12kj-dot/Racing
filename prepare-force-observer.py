from pathlib import Path
p=Path('crates/sim-core/src/contact.rs');s=p.read_text(encoding='utf-8')
anchor='    let n = vehicles.len();'
a=s.index('pub(crate) fn compute_external_forces(')
b=s.index(anchor,a)
s=s[:b]+'''    static ON:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    static TICK:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let force_tick=if *ON.get_or_init(||std::env::var_os("RACING_WEAVE_FORCE_TRACE").is_some()) {
        TICK.fetch_add(1,std::sync::atomic::Ordering::Relaxed)
    } else {0};
'''+s[b:]
a=s.index('        let force_on_j = normal * force_mag;', b)
s=s[:a]+'''        if force_tick>535*240 && force_mag>1.0 {
            eprintln!("CONTACT {} {} {} {:.5} {:.5} {:.5} {:.5} {:.3}",force_tick,i+1,j+1,vehicles[i].coord.s,vehicles[j].coord.s,depth,closing_speed,force_mag);
        }
'''+s[a:]
p.write_text(s,encoding='utf-8',newline='\n')
