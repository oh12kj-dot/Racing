from pathlib import Path
import subprocess,difflib
D=Path('crates/sim-driver/src')
def rep(f,a,b):
 p=D/(f+'.rs');s=p.read_text(encoding='utf8');assert s.count(a)==1,(f,a,s.count(a));p.write_bytes(s.replace(a,b).encode())
# Apply the earlier lane-only changes without overwriting this baseline's trace or controller.
subprocess.run(['git','apply','--3way','../f1gt-standing-1216/target/lane.patch'],check=False) if False else None
rep('driver','    start_lanes: bool,','    start_lanes: bool,\n    formula_car: bool,')
rep('driver','            start_lanes: false,','            start_lanes: false,\n            formula_car: params.name == "AX-26",')
rep('driver','self.start_phase = Some(StartPhase { t0: obs.sim_tick });','''self.start_phase = Some(StartPhase {
                t0: obs.sim_tick,
                formula_grid: self.formula_car && obs.state.forward_speed().abs() < 0.2,
            });''')
rep('driver','    t0: u64,\n}\n\nimpl StartPhase','    t0: u64,\n    formula_grid: bool,\n}\n\nimpl StartPhase')
rep('driver','let paired_start = self.green_prep.enabled && obs.track.name() == "Aoyama Ring";','''let paired_start = (self.green_prep.enabled
                || self.start_phase.as_ref().is_some_and(|p| p.formula_grid))
                && obs.track.name() == "Aoyama Ring";''')
rep('driver','''            let r = assess_with_fix(''','''            // Both consumers get one time-aligned geometry. Gating through the
            // farthest searched station excludes the unconfirmed merge.
            let station_held = |s| self.planner.paired_hold(obs.track, s);
            let grid_hold = self.start_phase.as_ref().is_some_and(|p| p.formula_grid)
                && self.start_lanes && station_held(perceived.s)
                && pit_cmd.is_none() && rejoin_cmd.is_none() && !any_hazard
                && truth.within_limits && view.is_complete();
            let r = crate::interaction::assess_with_grid(''')
rep('driver','''                gap_fix,
            );
            if (240''','''                gap_fix,
                grid_hold.then_some(&station_held as &dyn Fn(f64) -> bool),
            );
            if (240''')
rep('driver','    assess_with_fix,','    assess_with_fix,') if False else None
p=D/'driver.rs';s=p.read_text(encoding='utf8')
s=s.replace('assess_with_fix, ', '').replace('    assess_with_fix,\n','')
p.write_bytes(s.encode())
# Grid hold classifies geometry for the same ordinary constraint loop. It does not
# bypass emergency/braking-on-route, bumper gap, contact, flags or true overlap.
rep('interaction','pub(crate) fn assess_with_fix(','pub(crate) fn assess_with_grid(')
rep('interaction','    assess_with_fix(\n','    assess_with_grid(\n')
rep('interaction','''        GapFix::OFF,
    )
}''','''        GapFix::OFF,
        None,
    )
}''')
rep('interaction','''    fix: GapFix,
) -> Interaction {
    let horizon''','''    fix: GapFix,
    grid_hold: Option<&dyn Fn(f64) -> bool>,
) -> Interaction {
    let horizon''')
rep('interaction','''        let (in_path, overlapping) = ctx.relation(&c);''','''        let (in_path, overlapping) = grid_hold
            .and_then(|held| ctx.grid_relation(&c, held))
            .unwrap_or_else(|| ctx.relation(&c));''')
rep('interaction','''    /// Diagnostic only.''','''    /// Near-field controlled grid hold, not a pass or a merge. Return None
    /// when the fixed-path premise cannot be verified for the full query.
    fn grid_relation(&self, c: &PerceivedCar, held: &dyn Fn(f64)->bool) -> Option<(bool, bool)> {
        let time = closing_time(c, self.ego_speed);
        let now_overlap = self.relation(c).1;
        // Farther targets, reversing/stopped cars, and off-axis incidents keep
        // the legacy reaction/braking route tests. Never clear a current overlap.
        if !(0.0 < c.ds && c.ds <= 24.0) || c.s_dot <= 1.0 || c.yaw_rel.abs() > 0.25
            || self.release_predicted.is_some() || now_overlap
        { return None; }
        let s_at = |ds| self.track.wrap_s(self.ego_s + ds);
        // Use an acceleration allowance only for *eligibility*, not as a
        // speed command or future input from the other car's AI.
        let reserve = 4.0 * time * time;
        let end = (self.ego_speed.max(0.0) * time).max(c.ds + c.s_dot * time);
        if !held(s_at(0.0)) || !held(s_at(c.ds)) || !held(s_at(end + reserve)) { return None; }
        let (_, hw) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        let reach = self.ego_half_width + hw + IN_PATH_MARGIN_M;
        // Check nominal motion through the entire window, not a hypothetical
        // meeting at different times. Unseen lane movement widens the corridor
        // linearly to the ordinary 1m uncertainty at the 2s predictor horizon.
        let side = (c.t - self.ego_t).signum();
        let predicted = (0..=8).any(|i| {
            let t = time * f64::from(i) * 0.125;
            let uncertainty = (t/PREDICT_TIME_MAX_S) * PREDICT_DRIFT_MAX_M;
            let ego_t = self.predicted_ego_t(self.ego_speed.max(0.0) * t);
            side * (c.t + c.t_dot * t - ego_t) <= reach + uncertainty
        });
        Some((predicted, now_overlap))
    }

    /// Diagnostic only.''')
rep('interaction','''    #[test]
    fn grid_columns_are_not_in_path_of_each_other()''','''    #[test]
    fn grid_forecast_preserves_conflicts_in_both_directions() {
        let track = track();
        for sign in [-1.0, 1.0] {
            // The reference line joins the other column but the actual plan doesn't.
            let line = |s: f64| -sign * ((s - 1010.0) / 10.0).clamp(0.0, 2.3);
            let ctx = PathCtx {
                track: &track, ego_s: 1000.0, ego_t: 0.0, ego_speed: 20.0,
                ego_half_length: EGO_HL, ego_half_width: EGO_HW, planned_t: &|_| 0.0,
                line_t: &line, transition_len: &|_| 5.0, release_predicted: None,
            };
            let legacy = |c| assess_with_grid([c].into_iter(),20.0,8.0,8.0,0.4,&ctx,None,None,None,GapFix::OFF,None);
            let probe = |c,held| assess_with_grid([c].into_iter(),20.0,8.0,8.0,0.4,&ctx,None,None,None,GapFix::OFF,Some(held));
            let held = |s| s <= 1080.0;
            let parallel = car(5, 7.0, 4.2 * sign, 19.7);
            assert!(ctx.relation(&parallel).0);
            assert_eq!(ctx.grid_relation(&parallel, &held), Some((false,false)));
            assert_eq!(probe(parallel,&held).v_safe_car,None);
            assert!(probe(parallel,&held).lead.is_none());
            assert_eq!(probe(parallel,&|s|s<1010.0).v_safe_car,legacy(parallel).v_safe_car);

            let crossing = PerceivedCar { t_dot: -sign*1.6, ..parallel };
            let cross = probe(crossing,&held);
            assert_eq!(cross.v_safe_car,Some(5));
            assert_eq!(cross.lead.unwrap().id,5);

            for lead in [car(5, 7.0, sign * 0.2, 12.0), car(5, 5.0, 0.0, 0.0)] {
                let r = probe(lead,&held);
                assert_eq!(r.v_safe_car,Some(5));
                assert_eq!(r.lead.unwrap().id,5);
                assert_eq!(r.v_safe.to_bits(),legacy(lead).v_safe.to_bits());
            }
        }
    }

    #[test]
    fn grid_columns_are_not_in_path_of_each_other()''')
