from pathlib import Path
p=Path('crates/sim-driver/src/rejoin.rs')
s=p.read_bytes()
a=b'        let control_yaw=short_yaw.unwrap_or(psi);'
b=b'''        let control_yaw=short_yaw.unwrap_or(psi);
        if short_yaw.is_some() && (control_yaw-psi).abs()>1.0e-8 {
            eprintln!("ATTITUDE_DIFF {} s={:.6} t={:.6} v={:.5} yaw={:.6} short={:.6} age={} clear={}",
                i.tick,s,p.t,p.speed,psi,control_yaw,self.age,self.clear_ticks);
        }'''
assert a in s
p.write_bytes(s.replace(a,b,1))
