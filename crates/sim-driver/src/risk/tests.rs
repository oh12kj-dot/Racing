//! Unit tests of the risk appetite (Phase 5 A+B Amendment R1).

use super::*;
use crate::interaction::{conflict_speed, side_clearance_target_with_room, EgoBody};
use crate::perception::PerceivedCar;
use crate::planner::Planner;
use crate::predictive::{LeadModel, PredictCtx};
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../../assets/vehicles/gt_proto_a.spec.json");

/// U (R4 1): `r` and every scaled margin at `r` = 0, 0.5 and 1.
#[test]
fn r_and_each_scaled_margin_at_0_half_and_1() {
    // r = saturate(0.6 risk_tolerance + 0.4 aggression).
    assert_eq!(risk_appetite(0.0, 0.0), 0.0);
    assert!((risk_appetite(1.0, 1.0) - 1.0).abs() < 1e-12);
    assert!((risk_appetite(0.5, 0.5) - 0.5).abs() < 1e-12);
    assert!((risk_appetite(1.0, 0.0) - 0.6).abs() < 1e-12);
    assert!((risk_appetite(0.0, 1.0) - 0.4).abs() < 1e-12);
    assert_eq!(risk_appetite(3.0, 3.0), 1.0, "saturates");
    assert_eq!(risk_appetite(-1.0, -1.0), 0.0, "saturates");
    let table = [
        // (r, side, room, q, v_x, two_wide, late braking)
        (0.0, 0.6, 0.6, 1.0, 1.0, 1.4, 1.0),
        (0.5, 0.45, 0.35, 0.7, 0.65, 1.05, 1.025),
        (1.0, 0.3, 0.1, 0.4, 0.3, 0.7, 1.05),
    ];
    for (r, side, room, q, vx, tw, lb) in table {
        let close = |a: f64, b: f64, what: &str| {
            assert!((a - b).abs() < 1e-12, "r {r} {what}: {a} vs {b}");
        };
        close(side_clearance_m(r), side, "side clearance");
        close(room_clearance_m(r), room, "room clearance");
        close(q_overlap_attacker_m(r), q, "attacker Q");
        close(v_x_margin_m(r), vx, "v_X margin");
        close(two_wide_extra_m(r), tw, "two-wide extra");
        close(late_braking_factor(r), lb, "late braking");
    }
    // The room clearance never goes below 0.1 m.
    assert_eq!(room_clearance_m(1.0), 0.1);
    assert_eq!(room_clearance_m(5.0), 0.1);
}

/// At `r = 0` every margin is bitwise the A+B constant.
#[test]
fn at_r_zero_every_margin_is_bitwise_the_a_plus_b_constant() {
    assert_eq!(side_clearance_m(0.0).to_bits(), SIDE_CLEARANCE_M.to_bits());
    assert_eq!(room_clearance_m(0.0).to_bits(), SIDE_CLEARANCE_M.to_bits());
    assert_eq!(q_overlap_attacker_m(0.0).to_bits(), Q_OVERLAP_M.to_bits());
    assert_eq!(v_x_margin_m(0.0).to_bits(), D_PRED_M.to_bits());
    assert_eq!(two_wide_extra_m(0.0).to_bits(), W_TWO_EXTRA_M.to_bits());
    assert_eq!(late_braking_factor(0.0).to_bits(), 1.0_f64.to_bits());
}

struct Fx {
    track: sim_track::Track,
    corridor: Corridor,
    trajectory: Trajectory,
    profile: SpeedProfile,
    envelope: PerformanceEnvelope,
}

impl Fx {
    fn new() -> Fx {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        let track = load_track(path).expect("bundled circuit loads");
        let params = VehicleParams::from_json_str(SPEC_JSON).expect("spec loads");
        let corridor = Corridor::from_track(&track, 2.0, 0.5 * params.dimensions.width, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let profile = SpeedProfile::generate(&trajectory, &track, &envelope, 2.0);
        Fx {
            track,
            corridor,
            trajectory,
            profile,
            envelope,
        }
    }
}

fn car(id: u32, ds: f64, t: f64) -> PerceivedCar {
    PerceivedCar {
        id,
        ds,
        t,
        s_dot: 50.0,
        t_dot: 0.0,
        yaw_rel: 0.0,
        half_length: 2.4,
        half_width: 0.95,
    }
}

const EGO: EgoBody = EgoBody {
    half_length: 2.4,
    half_width: 0.95,
    yaw_rel: 0.0,
};
const INF: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

/// The side clearance scales only for the paired car: a third car keeps the full 0.6 m, at any `r`
/// (negative), and `r = 0` is bitwise the unpaired result.
#[test]
fn the_risk_side_clearance_applies_only_to_the_paired_car() {
    let sum_hw = 1.9;
    // The ego (t = 0) between car 1 on its left (t = +2.2, paired) and car 2 on its right
    // (t = -3.0, a third car), both alongside.
    let cars = [car(1, 0.0, 2.2), car(2, 0.0, -3.0)];
    let target = |t_target: f64, pair: &PairClearance| {
        side_clearance_target_with_room(cars.iter().copied(), &EGO, 0.0, 50.0, t_target, INF, pair)
    };
    let mut pair1 = PairClearance::new(1.0);
    pair1.push(1);
    // Toward car 1 (left): the bound is 2.2 - (1.9 + 0.3) with the risk clearance, against
    // 2.2 - (1.9 + 0.6) with the full one.
    assert!((target(1.0, &pair1) - (2.2 - sum_hw - 0.3)).abs() < 1e-12);
    assert!((target(1.0, &PairClearance::NONE) - (2.2 - sum_hw - 0.6)).abs() < 1e-12);
    // Toward the third car (right): its full 0.6 m clearance, whatever the pair's risk.
    let third = -3.0 + sum_hw + 0.6;
    assert!(
        (target(-2.0, &pair1) - third).abs() < 1e-12,
        "third car keeps 0.6 m"
    );
    assert!(
        (target(-2.0, &PairClearance::new(1.0)) - third).abs() < 1e-12,
        "no pair at all"
    );
    // for_car itself.
    assert_eq!(pair1.for_car(1), 0.3);
    assert_eq!(pair1.for_car(2), SIDE_CLEARANCE_M);
    // r = 0: the pair is indistinguishable from none, bitwise, over a sweep of targets.
    let mut pair0 = PairClearance::new(0.0);
    pair0.push(1);
    for k in -40..=40 {
        let t = k as f64 * 0.1;
        assert_eq!(
            target(t, &pair0).to_bits(),
            target(t, &PairClearance::NONE).to_bits(),
            "t {t}"
        );
    }
}

/// `v_X` with `d_pred = v_x_margin_m(0)` is bitwise the A+B conflict speed; at `r = 1` the margin
/// 0.3 m never lowers the bound (a smaller kept gap is easier).
#[test]
fn the_v_x_margin_is_bitwise_at_r_zero_and_never_lowers_the_bound_at_r_one() {
    let fx = Fx::new();
    let model = LeadModel::new();
    let pc = PredictCtx {
        model: &model,
        profile: &fx.profile,
        envelope: &fx.envelope,
        trajectory: &fx.trajectory,
    };
    let mut n = 0;
    for k in 0..30 {
        let ego_s = fx.track.wrap_s(k as f64 * (fx.track.length() / 30.0));
        let v = fx.profile.v_at(ego_s);
        for ds in [6.0, 9.0, 14.0] {
            let c = car(1, ds, 0.0);
            let s_x = fx.track.wrap_s(ego_s + ds + 150.0);
            let at = |d_pred: f64| {
                conflict_speed(
                    &pc, &fx.track, ego_s, 2.4, &c, s_x, v, 8.0, 0.4, d_pred, 0.8,
                )
            };
            let base = at(D_PRED_M);
            assert_eq!(
                base.to_bits(),
                at(v_x_margin_m(0.0)).to_bits(),
                "ego_s {ego_s} ds {ds}"
            );
            let r1 = at(v_x_margin_m(1.0));
            assert!(r1 >= base, "{r1} < {base}");
            n += 1;
        }
    }
    assert_eq!(n, 90);
}

/// Late braking scales the planning decel only: `None` and `Some(1.0)` are bitwise the same, a
/// larger factor can only raise the braking-reach bound, and the T-AI-04 clamp is untouched.
#[test]
fn late_braking_scales_the_planning_decel_only() {
    let fx = Fx::new();
    // A station with a braking zone 150..300 m ahead.
    let s = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| {
            let a = crate::attack::braking_ahead(&fx.track, &fx.profile, s);
            !a.in_zone && a.start.is_some_and(|d| (150.0..300.0).contains(&d))
        })
        .expect("a station before a braking zone");
    let v_cap = fx.profile.v_at(s);
    let target = |f: Option<f64>| {
        let intent = crate::DriverIntent {
            mode: crate::DriverMode::FreeAir,
            target_gap: 0.6,
            avoidance: None,
        };
        let perceived = crate::perception::PerceivedSelf {
            s,
            t: fx.trajectory.t_at(s),
            speed: 0.9 * v_cap,
            within_limits: true,
            ..crate::perception::PerceivedSelf::zeroed()
        };
        let mut pl = Planner::new();
        pl.set_late_braking(f);
        pl.update(
            &intent,
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.profile,
            &fx.track,
            &fx.envelope,
            &crate::DriverModel::balanced(),
            0.7,
            &crate::Interaction::none(8.0, 0.4),
            &crate::GapLaw { h: 0.6 },
            0.0,
        )
        .v_target
    };
    assert_eq!(target(None).to_bits(), target(Some(1.0)).to_bits());
    let late = target(Some(late_braking_factor(1.0)));
    assert!(
        late >= target(None),
        "a larger decel never lowers the reach bound"
    );
    assert!(late <= v_cap, "v_cap is untouched");
}

/// G2 Amendment 2: the dive plans at the zone's baked limit (`dive_brake_scale`). `None` is bitwise
/// the plain plan; a factor beyond the planning skill raises the braking-reach bound, and is not capped
/// at the deliverable decel (the late-braking cap does not apply to it).
#[test]
fn the_dive_scale_plans_beyond_the_deliverable_decel_and_none_is_bitwise() {
    let fx = Fx::new();
    // The braking look-ahead's bound at the station `s` (full speed there).
    let bound = |s: f64, dive: Option<f64>| {
        let intent = crate::DriverIntent {
            mode: crate::DriverMode::FreeAir,
            target_gap: 0.6,
            avoidance: None,
        };
        let perceived = crate::perception::PerceivedSelf {
            s,
            t: fx.trajectory.t_at(s),
            speed: fx.profile.v_at(s),
            within_limits: true,
            ..crate::perception::PerceivedSelf::zeroed()
        };
        let mut pl = Planner::new();
        pl.set_dive_brake_scale(dive);
        let _ = pl.update(
            &intent,
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.profile,
            &fx.track,
            &fx.envelope,
            &crate::DriverModel::balanced(),
            0.7,
            &crate::Interaction::none(8.0, 0.4),
            &crate::GapLaw { h: 0.6 },
            0.0,
        );
        pl.free_parts()[2]
    };
    // A station at which the look-ahead binds (inside the braking distance of a heavy zone).
    let s = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| bound(s, None) < fx.profile.v_at(s) - 3.0)
        .expect("a station where the look-ahead binds");
    let (plain, d100, d115, d130) = (
        bound(s, None),
        bound(s, Some(1.00)),
        bound(s, Some(1.15)),
        bound(s, Some(1.30)),
    );
    assert_eq!(plain.to_bits(), bound(s, None).to_bits());
    assert!(
        d100 >= plain,
        "the deliverable at skill 1.0 reaches at least the balanced plan: {d100} {plain}"
    );
    assert!(d115 > d100 && d130 > d115, "{d100} {d115} {d130}");
    assert!(d130 <= fx.profile.v_at(s), "v_cap is untouched");
}

/// The two-wide threshold shrinks by 0.7 m at `r = 1` and is bitwise at `r = 0`.
#[test]
fn the_two_wide_threshold_follows_the_attackers_risk() {
    use crate::attack::two_wide_width;
    let w = |r: f64| two_wide_width(0.95, 0.95, SIDE_CLEARANCE_M, two_wide_extra_m(r));
    assert_eq!(
        w(0.0).to_bits(),
        two_wide_width(0.95, 0.95, SIDE_CLEARANCE_M, W_TWO_EXTRA_M).to_bits()
    );
    assert!((w(0.0) - w(1.0) - 0.7).abs() < 1e-12);
}

/// U3 (GT-style): the pair time gap, the mirror factor and the predicted gap kept at `r` = 0,
/// 0.5 and 1.
#[test]
fn the_pair_gap_k_b_and_d_pair_follow_the_risk() {
    let table = [
        (0.0, 0.20, 0.8, 1.0),
        (0.5, 0.15, 0.9, 0.65),
        (1.0, 0.10, 1.0, 0.3),
    ];
    for (r, h, k_b, d) in table {
        assert!((pair_time_gap(r) - h).abs() < 1e-12, "h at r {r}");
        assert!((pair_k_b(r) - k_b).abs() < 1e-12, "k_b at r {r}");
        assert!((pair_d_pred(r) - d).abs() < 1e-12, "d_pair at r {r}");
    }
    // At r = 1 the bumper gap at 58 m/s is 2 + 0.1 * 58 = 7.8 m; at r = 0.5, 10.7 m.
    assert!((2.0 + pair_time_gap(1.0) * 58.0 - 7.8).abs() < 1e-9);
    assert!((2.0 + pair_time_gap(0.5) * 58.0 - 10.7).abs() < 1e-9);
    // d_pair is the v_X margin of Amendment R.
    assert_eq!(pair_d_pred(0.37).to_bits(), v_x_margin_m(0.37).to_bits());
}

/// U4: the late-braking scan decel is capped by what the car can deliver at its speed and
/// curvature: a huge factor gives the same bound as a larger one (the cap binds), a factor of
/// 1.05 is below the cap and differs from 1.0.
#[test]
fn the_late_braking_cap_never_exceeds_the_deliverable_decel() {
    let fx = Fx::new();
    let s = (0..(fx.track.length() / 5.0) as usize)
        .map(|k| k as f64 * 5.0)
        .find(|&s| {
            let a = crate::attack::braking_ahead(&fx.track, &fx.profile, s);
            !a.in_zone && a.start.is_some_and(|d| (150.0..300.0).contains(&d))
        })
        .expect("a station before a braking zone");
    let v_cap = fx.profile.v_at(s);
    let target = |f: Option<f64>| {
        let intent = crate::DriverIntent {
            mode: crate::DriverMode::FreeAir,
            target_gap: 0.6,
            avoidance: None,
        };
        let perceived = crate::perception::PerceivedSelf {
            s,
            t: fx.trajectory.t_at(s),
            speed: 0.9 * v_cap,
            within_limits: true,
            ..crate::perception::PerceivedSelf::zeroed()
        };
        let mut pl = Planner::new();
        pl.set_late_braking(f);
        pl.update(
            &intent,
            &perceived,
            &fx.trajectory,
            &fx.corridor,
            &fx.profile,
            &fx.track,
            &fx.envelope,
            &crate::DriverModel::balanced(),
            0.7,
            &crate::Interaction::none(8.0, 0.4),
            &crate::GapLaw { h: 0.6 },
            0.0,
        )
        .v_target
    };
    let capped_a = target(Some(50.0));
    let capped_b = target(Some(500.0));
    assert_eq!(
        capped_a.to_bits(),
        capped_b.to_bits(),
        "the cap binds, not the factor"
    );
    let r1 = target(Some(late_braking_factor(1.0)));
    assert!(r1 >= target(None) && r1 <= capped_a, "1.0 <= 1.05 <= cap");
}
