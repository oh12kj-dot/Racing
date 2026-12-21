from pathlib import Path
p=Path("crates/sim-driver/src/driver.rs")
s=p.read_text(encoding="utf-8")
needle="            assess_with_fix(\n                without_waived"
s=s.replace(needle,"            let assess = |plan: &dyn Fn(f64) -> f64| assess_with_fix(\n                without_waived",1)
s=s.replace("                    planned_t: &planned_t,","                    planned_t: plan,",1)
needle="                gap_fix,\n            )\n        };"
s=s.replace(needle,"""                gap_fix,
            );
            let stock = assess(&planned_t);
            // Observe only before the original 280 m drift begins, on a settled,
            // non-overridden Formula grid guide. Never feed this unlatched shadow
            // into the controls or remove the existing current-overlap cap.
            static EARLY_PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *EARLY_PROBE.get_or_init(|| std::env::var_os("RACING_EARLY_ROUTE_SHADOW").is_some())
                && view_fresh && view.is_complete() && !any_hazard && pit_cmd.is_none()
                && rejoin_cmd.is_none() && retire.is_none() && eye_cmd.is_none()
                && own_waiver.is_none() && obs.sim_tick % 6 == 0
                && self.centre_grid && (230.0..280.0).contains(&s_p) && v_p > 15.0
                && matches!(committed_offset, Some(crate::lateral::LateralPath::Lane(x)) if x.merge.is_none())
            {
                let horizon = 2.4;
                let cfg = crate::start_ownership_witness::Shadow::new(obs.trajectory, committed_offset.unwrap(), obs.track, s_p, v_p, horizon);
                let candidate = |s| {
                    let d = obs.track.signed_delta_s(s_p, s);
                    if (0.0..=horizon * v_p).contains(&d) { cfg.value(d) } else { planned_t(s) }
                };
                let alt = assess(&candidate);
                let (paint, room) = cfg.clearance(obs, view.relative_cars(obs.track).collect());
                let divergence = (1..24).map(|i| {
                    let d = horizon * v_p * i as f64 / 24.0;
                    (cfg.value(d) - planned_t(obs.track.wrap_s(s_p + d))).abs()
                }).fold(0.0, f64::max);
                eprintln!("PREMERGE_SHADOW,{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}", obs.sim_tick, obs.ego_id + 1, s_p, v_p, stock.v_safe, alt.v_safe, paint, room, divergence);
            }
            stock
        };""",1)
p.write_text(s,encoding="utf-8")
p=Path("crates/sim-driver/src/start_ownership_witness.rs")
s=p.read_text(encoding="utf-8")
start=s.index("    pub(crate) fn adversarial")
end=s.index("    pub(crate) fn clearance",start)
s=s[:start]+s[end:]
# Until this is exact consumed by Controller, its horizon test is deliberately probe-only.
s=s.replace("q:a.q+0.15*span*a.dq","q:a.q")
p.write_text(s,encoding="utf-8")

