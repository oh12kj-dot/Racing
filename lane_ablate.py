from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_bytes()
d=b'grid_hold.then_some(&station_held as &dyn Fn(f64) -> bool),'
assert s.count(d)==1
Path('target/shared-driver.rs').write_bytes(s)
p.write_bytes(s.replace(d,b'None, // matched lane-only diagnostic'))
