#[path = "common/formula_wall_fixture.rs"]
mod fixture;

#[test]
fn formula_narrow_outward_wall_can_recover_when_clear() {
    let mut outcome = [false; 2];
    for (idx, enabled) in [false, true].into_iter().enumerate() {
        let mut world = fixture::build(0.0, 0.0, enabled);
        let mut reversals = 0;
        let mut was_rev = false;
        let mut max_rev_speed: f64 = 0.0;
        for tick in 0..60 * 110 {
            world.step_sim_tick();
            let e = &world.vehicles()[0];
            let body = e.vehicle.state();
            let reversing = body.gear < 0;
            if reversing && !was_rev {
                eprintln!(
                    "enabled={enabled} rev_started={tick} s={:.3} t={:.3}",
                    e.coord.s, e.coord.t
                );
                reversals += 1;
            }
            if reversing {
                max_rev_speed = max_rev_speed.max(-body.forward_speed());
            }
            was_rev = reversing;
            if fixture::recovered(&world) {
                outcome[idx] = true;
                break;
            }
        }
        let e = &world.vehicles()[0];
        eprintln!(
            "enabled={enabled} allowed={reversals} max-speed={max_rev_speed:.3} end=({:.3},{:.3})",
            e.coord.s, e.coord.t
        );
        if enabled {
            assert!((1..=2).contains(&reversals));
            assert!(max_rev_speed < 1.6);
        }
    }
    assert_eq!(outcome, [false, true]);
}

/// The same nose-in stop from 25 starts 10 cm apart: before the collision boxes reached the
/// real nose every one recovered, so every one has to (docs/driving/notes.md, stage 1b).
#[test]
fn formula_narrow_outward_wall_recovers_from_every_nearby_start() {
    let starts: Vec<(f64, f64)> = (-2..=2)
        .flat_map(|i| (-2..=2).map(move |j| (0.1 * f64::from(i), 0.1 * f64::from(j))))
        .collect();
    let failed: Vec<(f64, f64)> = std::thread::scope(|scope| {
        let runs: Vec<_> = starts
            .iter()
            .map(|&(ds, dt)| (ds, dt, scope.spawn(move || recovers(ds, dt))))
            .collect();
        runs.into_iter()
            .filter_map(|(ds, dt, run)| (!run.join().unwrap()).then_some((ds, dt)))
            .collect()
    });
    assert!(
        failed.is_empty(),
        "{} of 25 stayed: {failed:?}",
        failed.len()
    );
}

fn recovers(ds: f64, dt: f64) -> bool {
    let mut world = fixture::build(ds, dt, true);
    (0..60 * 110).any(|_| {
        world.step_sim_tick();
        fixture::recovered(&world)
    })
}
