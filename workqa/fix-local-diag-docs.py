from pathlib import Path
for fn,old,nxt in [
 ('crates/sim-driver/src/driver.rs','    /// The Controller\'s steering state `(rate-limited, filtered, delta_hat)` (read-only).\n','    pub fn steer_state(&self) -> (f64, f64, f64) {'),
 ('crates/sim-vehicle/src/vehicle.rs','    /// 現在の状態。\n','    pub fn state(&self) -> &VehicleState {')]:
 p=Path(fn);s=p.read_text(encoding='utf-8')
 assert s.count(old)==1
 s=s.replace(old,'').replace(nxt,old+nxt)
 p.write_text(s,encoding='utf-8')
p=Path('crates/sim-session/examples/road_native_eye.rs')
s=p.read_text(encoding='utf-8').replace('actual_lat_est','nominal_lat_demand_at_actual_speed')
p.write_text(s,encoding='utf-8')
