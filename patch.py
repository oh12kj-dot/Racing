from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
i=s.index('pub struct Driver {')
i=s.rfind('\n',0,i)
# Place definitions before any Driver docs/attributes instead.
i=s.index('pub struct DriverObservation')
i=s.rfind('\n\n', 0, i)
s=s[:i]+'''

/// Stable for successive ticks while the exact lateral route and its owner are unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RouteId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SteeringOwner {
    Planner(RouteId),
    Rejoin,
    PitBay,
    PitBypass,
    TrackAim,
    PitHold,
}

struct RouteTransaction {
    prediction: RouteId,
    planned: RouteId,
    steering: SteeringOwner,
}

impl RouteTransaction {
    fn begin(id: RouteId) -> Self {
        Self { prediction: id, planned: id, steering: SteeringOwner::Planner(id) }
    }

    fn record_plan(&mut self, before: &Plan, after: &Plan) {
        let exact = |p: &Plan| p.offset.map(|o| (o.owner, o.lateral));
        if exact(before) != exact(after) {
            self.planned = RouteId(self.prediction.0.wrapping_add(1));
        }
        self.steering = SteeringOwner::Planner(self.planned);
    }

    fn needs_reassessment(&self) -> bool {
        self.steering != SteeringOwner::Planner(self.prediction)
    }
}
'''+s[i:]
s=s.replace('    last_plan: Plan,','    last_plan: Plan,\n    route_id: RouteId,')
s=s.replace('            last_plan: Plan::zeroed(),','            last_plan: Plan::zeroed(),\n            route_id: RouteId::default(),')
s=s.replace('        let committed_offset = self.last_plan.offset.map(|o| o.lateral);','        let mut route = RouteTransaction::begin(self.route_id);\n        let committed_offset = self.last_plan.offset.map(|o| o.lateral);')
s=s.replace('        self.controller.observe_grid(obs.state);','        route.record_plan(&self.last_plan, &plan);\n        self.controller.observe_grid(obs.state);')
s=s.replace('                        input.steer = c.steer;', '                        route.steering = SteeringOwner::Rejoin;\n                        input.steer = c.steer;').replace('                        input.steer = 0.0;', '                        route.steering = SteeringOwner::Rejoin;\n                        input.steer = 0.0;')
for stmt,owner in [('input.steer = self.pit.steer_to(aim','PitBay'),('input.steer = self.pit.steer_to_t(target_t','PitBypass'),('input.steer = eye_cmd.and_then','TrackAim')]:
    idx=s.index(stmt); indent=s[s.rfind('\n',0,idx)+1:idx]
    s=s[:idx]+f'route.steering = SteeringOwner::{owner};\n'+indent+s[idx:]
s=s.replace('            pedal_source = PedalRestrictions { throttle: P::PitBoxHold','            route.steering = SteeringOwner::PitHold;\n            pedal_source = PedalRestrictions { throttle: P::PitBoxHold')
s=s.replace('        self.last_plan = plan;', '''        // Checkpoint only: keep legacy timing and caps. A future transactional
        // scheduler must recertify where these two consumers refer to different routes.
        self.route_id = route.planned;
        if route.needs_reassessment() && std::env::var_os("RACING_ROUTE_ID_TRACE").is_some() {
            eprintln!("ROUTEID {} {} {:?} {:?}", obs.sim_tick, route.prediction.0, route.planned, route.steering);
        }
        self.last_plan = plan;''')
p.write_text(s,encoding='utf-8')

