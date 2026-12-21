from pathlib import Path
import subprocess
files=['crates/sim-core/src/world.rs','crates/sim-driver/src/driver.rs','crates/sim-driver/src/controller.rs','crates/sim-session/src/lib.rs']
Path("audit/ablation-instrumentation.patch").write_bytes(subprocess.check_output(['git','diff','--binary','--',*files]))
def src(f):return subprocess.check_output(['git','show','830ace28:'+f]).decode('utf-8')
def edit(f,a,b):
 global s
 if s.count(a)!=1:raise Exception((f,a[:100],s.count(a)))
 s=s.replace(a,b)
p=files[0];s=src(p);edit(p,'''    pub fn prepare_road_grid(&mut self) {
        for (entry, driver) in self.vehicles.iter_mut().zip(&mut self.drivers) {
            if let Some(driver) = driver {
                driver.prepare_road_grid(entry.vehicle.params());
                entry.vehicle.prepare_grid_launch();''','''    pub fn prepare_road_grid(&mut self) {
        self.prepare_road_launch(true);
    }

    /// Stage each real engine once, independently of the dry-only route policy.
    pub fn prepare_road_launch(&mut self, dry_grid_routes: bool) {
        for (entry, driver) in self.vehicles.iter_mut().zip(&mut self.drivers) {
            if let Some(driver) = driver {
                if dry_grid_routes {
                    driver.prepare_road_grid(entry.vehicle.params());
                } else {
                    driver.prepare_road_launch_only(entry.vehicle.params());
                }
                entry.vehicle.prepare_grid_launch();''');Path(p).write_text(s,encoding='utf-8')
p=files[1];s=src(p);a='''        self.controller.prepare_grid(car, true);
    }'''; edit(p,a,a+'''
    /// Arm just the car's launch controls, retaining the current route and brake policies.
    pub fn prepare_road_launch_only(&mut self, car: &sim_vehicle::VehicleParams) {
        self.controller.prepare_launch_actuation(car, true);
    }
''');Path(p).write_text(s,encoding='utf-8')
p=files[2];s=src(p);edit(p,'''        self.yaw_brake_reserve = true;
        self.start = Some(StandingStart {''','''        self.yaw_brake_reserve = true;
        self.prepare_launch_actuation(car, measured);
    }
    /// Arm the clutch and tach feedback without changing normal corner braking.
    pub(crate) fn prepare_launch_actuation(&mut self, car: &VehicleParams, measured: bool) {
        self.start = Some(StandingStart {''')
point='''    #[test]
    fn formula_grid_uses_reachable_torque_once_and_never_rearms_on_a_downshift() {'''
edit(p,point,'''    #[test]
    fn wet_road_launch_feedback_does_not_change_normal_braking_or_rearm() {
        let car = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/road_gr86.spec.json"
        )).unwrap();
        let mut c = Controller::new(&DriverModel::balanced(), &car);
        let braking = (c.trail_braking_lead, c.yaw_brake_reserve);
        c.prepare_launch_actuation(&car, true);
        assert!(c.start.as_ref().unwrap().road.is_some());
        assert_eq!(braking, (c.trail_braking_lead, c.yaw_brake_reserve));
        c.update_gear(55.0);
        assert!(c.start.is_none());
        c.gear_dwell = c.min_gear_dwell;
        c.update_gear(0.0);
        assert!(c.start.is_none(), "a later hairpin must not re-arm the launch");
    }
'''+point);Path(p).write_text(s,encoding='utf-8')
p=files[3];s=src(p);edit(p,'    road_grid: bool,','    road_launch: bool,')
edit(p,'''        let road_grid = config.spectator_road && world.track().name() == "Aoyama Ring"
            && config.real_grid && config.start_lanes && config.total_laps == 5
            && config.surface_condition == sim_track::surface::SurfaceCondition::Dry;''','''        let road_launch = config.spectator_road && world.track().name() == "Aoyama Ring"
            && config.real_grid && config.start_lanes && config.total_laps == 5;
        // Wet races retain their existing line, limits and passing decisions. Both
        // weathers still have the same stationary grid, clutch and tachometer.
        let road_grid = road_launch
            && config.surface_condition == sim_track::surface::SurfaceCondition::Dry;''')
edit(p,'        } else if road_grid {\n            world.prepare_road_grid();','        } else if road_launch {\n            world.prepare_road_launch(road_grid);')
edit(p,'            road_grid,','            road_launch,')
edit(p,'if self.road_grid && self.green_tick','if self.road_launch && self.green_tick')
point='''    fn drive_session(solo: bool) -> RaceSession {'''
edit(p,point,'''    #[test]
    fn wet_road_stages_each_car_but_holds_the_grid_at_the_green() {
        let mut cfg = Pb2Config::app_road().with_desktop_pits();
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
        let spec = include_str!("../../../assets/vehicles/road_supra.spec.json");
        let mut s = RaceSession::new_with_config(AOYAMA, spec, PIT, 8, StrategyArm::None, &cfg).unwrap();
        to_green(&mut s);
        assert!(s.road_launch);
        for entry in s.world().vehicles() {
            let car = &entry.vehicle;
            let ratio = car.state().engine_rpm / car.params().engine.limiter_rpm;
            assert!((0.36..0.46).contains(&ratio), "{} staged at {ratio:.3}", car.params().name);
            assert!(car.state().forward_speed().abs() < 0.1, "no premature roll");
        }
    }

'''+point);Path(p).write_text(s,encoding='utf-8')
