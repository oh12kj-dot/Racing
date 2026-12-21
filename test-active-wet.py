from pathlib import Path
p=Path('crates/sim-core/tests/contact_consequence.rs')
s=p.read_text(encoding='utf8').replace('[(false,false),(false,true),(true,false)]','[(false,false),(false,true),(true,false),(true,true)]').replace('println!("real severe world contact @ {:.3}s, loss {:.2}%",i as f64*PHYSICS_DT,100.0*v);','println!("real severe world contact wet={wet} @ {:.3}s, loss {:.2}%",i as f64*PHYSICS_DT,100.0*v);')
p.write_text(s,encoding='utf8')
