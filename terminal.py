from pathlib import Path
p=Path("crates/sim-driver/src/start_ownership_witness.rs")
s=p.read_text(encoding="utf-8")
s += r'''

/// A necessary endpoint safe set, conditional on overlapping lateral tubes.
/// A nonempty result is not sufficient: the swept path also has to be clear.
#[cfg(test)]
fn terminal_brake_range(
    lead: Option<(f64, f64, f64)>,
    tail: Option<(f64, f64, f64, f64)>,
    length_clearance: f64,
) -> (f64, f64) {
    let front_max = lead.map_or(f64::INFINITY, |(gap, speed, brake)| {
        gap + speed * speed / (2.0 * brake) - length_clearance
    });
    let rear_min = tail.map_or(0.0, |(gap, speed, brake, wait)| {
        speed * wait + speed * speed / (2.0 * brake) - gap + length_clearance
    });
    (rear_min.max(0.0), front_max)
}

#[test]
fn the_shared_corridor_has_no_terminal_stop_under_the_tested_two_sided_contingency() {
    let (lo, hi) = terminal_brake_range(
        Some((7.1746, 51.7307, 12.0)),
        Some((25.2351, 50.2666, 12.0, 1.0)),
        5.4,
    );
    assert!((lo - 135.7120).abs() < 0.001);
    assert!((hi - 113.2773).abs() < 0.001);
    assert!(lo > hi);
}

#[test]
fn separate_terminal_corridor_requires_a_continuous_lateral_invariant() {
    let rear = Some((25.2351, 50.2666, 12.0, 1.0));
    // A case where a continuously certified alternate strip can exclude the
    // front counterpart; the rear remains in the longitudinal fallback.
    let side_is_clear = swept_affine_fixture(&[(7.17, -4.72), (5.0, -4.2), (4.0, -3.9)]);
    assert!(side_is_clear);
    let (lo, hi) = terminal_brake_range(None, rear, 5.4);
    let travel = 51.8661 * 0.5 + 51.8661_f64.powi(2) / (2.0 * 12.0);
    assert!(travel > lo && travel < hi);
    // If the other path can actually move toward this strip, preserve its
    // forward bound. Stopping feasibility vanishes; do not invent room.
    let side_is_clear = swept_affine_fixture(&[(7.17, -4.72), (5.0, -3.0), (4.0, -1.9)]);
    assert!(!side_is_clear);
    let (lo, hi) = terminal_brake_range(Some((7.1746, 51.7307, 12.0)), rear, 5.4);
    assert!(lo > hi);
}
'''
p.write_text(s,encoding="utf-8")

