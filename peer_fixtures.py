from pathlib import Path
p=Path("crates/sim-driver/src/start_ownership_witness.rs")
s=p.read_text(encoding="utf-8")
s += r'''

/// Exact boxes for piecewise affine relative motions; these deterministic
/// fixtures test time/space coupling, not the production reachability budget.
#[cfg(test)]
fn swept_affine_fixture(nodes: &[(f64, f64)]) -> bool {
    nodes.windows(2).all(|x| {
        let (ds0, dl0) = x[0];
        let (ds1, dl1) = x[1];
        separated([ds0.min(ds1), ds0.max(ds1)], [dl0.min(dl1), dl0.max(dl1)], 5.4, 2.4)
    })
}

#[test]
fn peer_motion_and_ego_convergence_have_to_coincide_in_time() {
    // Lateral paths converge over the next two seconds, but the near-equal
    // speeds do not put the vehicles next to one another in that interval.
    assert!(swept_affine_fixture(&[(7.17, -4.72), (7.035, -3.6), (6.90, -1.14)]));
    // Actually visible inward travel and closure reaches both footprints.
    assert!(!swept_affine_fixture(&[(7.17, -4.72), (5.8, -3.5), (4.7, -1.14)]));
    // A formerly separated car can brake. The nominal result must not bypass
    // a collision reachable under the ordinary stopped/braking-lead fallback.
    assert!(!swept_affine_fixture(&[(7.17, -4.72), (6.5, -3.6), (4.5, -1.14)]));
}
'''
p.write_text(s,encoding="utf-8")

