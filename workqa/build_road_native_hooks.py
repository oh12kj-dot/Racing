from pathlib import Path
def change(path,pairs):
 p=Path(path);s=p.read_text(encoding='utf-8')
 for a,b in pairs:
  assert s.count(a)==1,(path,a,s.count(a))
  s=s.replace(a,b)
 p.write_text(s,encoding='utf-8')
F='#[cfg(feature = "road-native-diag")]'
D='crates/sim-driver/src/'
V='crates/sim-vehicle/src/'
change('crates/sim-driver/Cargo.toml',[('grip-belief-override = []','grip-belief-override = []\n# Local replay diagnostic only; not used by the shipped application.\nroad-native-diag = []')])
change('crates/sim-vehicle/Cargo.toml',[('serde = ["dep:serde", "dep:serde_json"]','serde = ["dep:serde", "dep:serde_json"]\n# Local read-only last physics substep torque telemetry.\nroad-native-diag = []')])
p=Path('crates/sim-session/Cargo.toml')
with p.open('a',encoding='utf-8') as f:
 f.write('\n[features]\n# Local example only. Normal playback compiles out every diagnostic hook.\nroad-native-diag = ["sim-driver/road-native-diag", "sim-vehicle/road-native-diag"]\n')
change(D+'planner.rs',[
 ('pub struct Planner {\n    t_target: f64,','pub struct Planner {\n    '+F+'\n    pub(crate) road_preview: Option<(f64, f64, f64, f64, f64, f64)>,\n    t_target: f64,'),
 ('        let mut v_horizon = v_cap_eff;', '        '+F+'\n        { self.road_preview = None; }\n        let mut v_horizon = v_cap_eff;'),
 ('            if reachable < v_horizon {\n                v_horizon = reachable;','            if reachable < v_horizon {\n                '+F+'\n                { self.road_preview = Some((s_i, kappa_i, v_i, a_plan, ds_plan, reachable)); }\n                v_horizon = reachable;')
])
change(D+'controller.rs',[
 ('pub struct Controller {\n','pub struct Controller {\n    '+F+'\n    pub(crate) road_tracking: (f64, f64, f64, f64),\n'),
 ('        Controller {\n','        Controller {\n            '+F+'\n            road_tracking: (f64::NAN, f64::NAN, f64::NAN, 0.0),\n'),
 ('        let delta_target = if w == 0.0 {','        '+F+'\n        { self.road_tracking = (stabilise.s, kappa_path, f64::NAN, w); }\n        let delta_target = if w == 0.0 {'),
 ('            let e_y = clamp(stabilise.t - t_path, -STATE_CLAMP_EY_M, STATE_CLAMP_EY_M);','            '+F+'\n            { self.road_tracking.2 = t_path; }\n            let e_y = clamp(stabilise.t - t_path, -STATE_CLAMP_EY_M, STATE_CLAMP_EY_M);')
])
change(D+'driver.rs',[
 ('    pub fn steer_state(&self) -> (f64, f64, f64) {','    '+F+'\n    /// Actual controller (station, nominal curvature, realised tracking target, tracker blend).\n    pub fn road_tracking_probe(&self) -> (f64, f64, f64, f64) { self.controller.road_tracking }\n\n    '+F+'\n    /// Winning Planner horizon (station, curvature, speed, decel, evaluated distance, reachable speed).\n    /// None means no preview sample beat the initial cap.\n    pub fn road_preview_probe(&self) -> Option<(f64, f64, f64, f64, f64, f64)> { self.planner.road_preview }\n\n    pub fn steer_state(&self) -> (f64, f64, f64) {')
])
change(V+'vehicle.rs',[
 ('    last_wheel_ground: [Option<crate::ground::GroundHit>;4],','    last_wheel_ground: [Option<crate::ground::GroundHit>;4],\n    '+F+'\n    road_torques: ([f64; 4], [f64; 4], [f64; 4]),'),
 ('            last_wheel_ground: [None;4],','            last_wheel_ground: [None;4],\n            '+F+'\n            road_torques: ([0.0; 4], [0.0; 4], [0.0; 4]),'),
 ('    pub fn state(&self) -> &VehicleState {','    '+F+'\n    /// Last physics tick per wheel: drivetrain torque, requested service brake torque,\n    /// actual opposing torque (brake plus rolling resistance) averaged over wheel substeps.\n    pub fn road_actuator_torques(&self) -> ([f64; 4], [f64; 4], [f64; 4]) { self.road_torques }\n\n    pub fn state(&self) -> &VehicleState {'),
 ('        self.state.engine_rpm = drive.engine_rpm;','        self.state.engine_rpm = drive.engine_rpm;\n        '+F+'\n        { self.road_torques = (drive.wheel_torque, self.derived.brake_torque.map(|x| input.brake * x), [0.0; 4]); }'),
 ('                let opposing = (brake + resist).min(spin.abs() * inertia / sub_dt);','                let opposing = (brake + resist).min(spin.abs() * inertia / sub_dt);\n                '+F+'\n                { self.road_torques.2[i] += opposing / substeps; }')
])
