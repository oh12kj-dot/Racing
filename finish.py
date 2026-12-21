from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
s=s.replace('    fn record_plan(&mut self, before: &Plan, after: &Plan) {','''    fn prediction_path(&self, plan: &Plan) -> Option<crate::lateral::LateralPath> {
        plan.offset.map(|o| o.lateral)
    }

    fn for_steering<'a>(&mut self, before: &Plan, after: &'a Plan) -> &'a Plan {''')
s=s.replace('        self.steering = SteeringOwner::Planner(self.planned);\n    }','        self.steering = SteeringOwner::Planner(self.planned);\n        after\n    }',1)
s=s.replace('        let committed_offset = self.last_plan.offset.map(|o| o.lateral);','        let committed_offset = route.prediction_path(&self.last_plan);',1)
s=s.replace('        route.record_plan(&self.last_plan, &plan);\n','')
s=s.replace('        let mut input = self.controller.update_with_bounds(\n            &plan,','        let mut input = self.controller.update_with_bounds(\n            route.for_steering(&self.last_plan, &plan),',1)
s += '''
#[cfg(test)]
mod route_transaction_tests {
    use super::*;

    #[test]
    fn exact_reuse_carries_identity_to_steering() {
        let plan = Plan::zeroed();
        let mut route = RouteTransaction::begin(RouteId(8));
        assert!(route.prediction_path(&plan).is_none());
        assert!(std::ptr::eq(route.for_steering(&plan, &plan), &plan));
        assert_eq!(route.steering, SteeringOwner::Planner(RouteId(8)));
        assert!(!route.needs_reassessment());
    }

    #[test]
    fn late_planner_change_and_nonplanner_override_are_distinct_seams() {
        let before = Plan::zeroed();
        let mut after = Plan::zeroed();
        let path = crate::planner::OffsetPath { start_s: 15.0, start_offset: 0.0, target: 1.0, l_trans: 50.0 };
        after.offset = Some(crate::planner::PlanOffset {
            path,
            lateral: crate::lateral::LateralPath::Offset(path),
            owner: PathOwner::SideClearance,
            aim_t: 0.1,
        });
        let mut route = RouteTransaction::begin(RouteId(8));
        assert!(route.prediction_path(&before).is_none());
        assert!(std::ptr::eq(route.for_steering(&before, &after), &after));
        assert_eq!(route.steering, SteeringOwner::Planner(RouteId(9)));
        assert!(route.needs_reassessment());
        for owner in [
            SteeringOwner::Rejoin, SteeringOwner::PitBay, SteeringOwner::PitBypass,
            SteeringOwner::TrackAim, SteeringOwner::PitHold,
        ] {
            let mut same = RouteTransaction::begin(RouteId(9));
            same.for_steering(&after, &after);
            same.steering = owner;
            assert!(same.needs_reassessment());
            assert_eq!(same.planned, RouteId(9)); // Preserve next tick’s legacy committed route.
        }
    }
}
'''
p.write_text(s,encoding='utf-8')

