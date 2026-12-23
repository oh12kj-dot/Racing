//! 車種差（ADR-0010、`docs/phase-5-car-variation.md`）。
//!
//! `assets/vehicles/gt_proto_{a,b,c,d}.spec.json` の 4 車種と、混合フィールドの決定的な
//! 割り当て（`car_index mod 4` → A, B, C, D）。乱数なし。

use sim_vehicle::VehicleParams;

/// 車種数。
pub const VARIANT_COUNT: usize = 4;

const VARIANT_JSON: [&str; VARIANT_COUNT] = [
    include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
    include_str!("../../../assets/vehicles/gt_proto_b.spec.json"),
    include_str!("../../../assets/vehicles/gt_proto_c.spec.json"),
    include_str!("../../../assets/vehicles/gt_proto_d.spec.json"),
];

/// 車種 `index`（0=A, 1=B, 2=C, 3=D）の [`VehicleParams`]。
///
/// # Panics
/// `index >= VARIANT_COUNT`、または同梱 spec が不正（テストで検証済み）なら panic。
pub fn variant_params(index: usize) -> VehicleParams {
    VehicleParams::from_json_str(VARIANT_JSON[index]).expect("bundled variant spec is valid")
}

/// 混合フィールドで `car_index` の車が使う車種（`index mod 4`、A, B, C, D の順）。
#[inline]
pub fn mixed_field_variant(car_index: usize) -> usize {
    car_index % VARIANT_COUNT
}

/// 混合フィールドで `car_index` の車の [`VehicleParams`]。
pub fn mixed_field_params(car_index: usize) -> VehicleParams {
    variant_params(mixed_field_variant(car_index))
}

/// Fictional spectator GT3 families, in the same order as the cooked body's style.
pub const SPECTATOR_GT3_COUNT: usize = 3;
const SPECTATOR_GT3_JSON: [&str; SPECTATOR_GT3_COUNT] = [
    include_str!("../../../assets/vehicles/gt3_crest.spec.json"),
    include_str!("../../../assets/vehicles/gt3_flare.spec.json"),
    include_str!("../../../assets/vehicles/gt3_ridge.spec.json"),
];
/// The [`VehicleParams`] of spectator GT3 style `style` (0 = Crest, 1 = Flare, 2 = Ridge).
///
/// # Panics
/// `style >= SPECTATOR_GT3_COUNT`, or a bundled spec is invalid (checked by a test).
pub fn spectator_gt3_params(style: usize) -> VehicleParams {
    VehicleParams::from_json_str(SPECTATOR_GT3_JSON[style]).expect("validated GT3 profile")
}
/// The spectator GT3 style of car `car_index` in the three-style field (`car_index mod 3`).
pub fn spectator_gt3_style(car_index: usize) -> usize {
    car_index % SPECTATOR_GT3_COUNT
}

/// Spectator roster with the two additional styles.
pub const EXPANDED_SPECTATOR_GT3_COUNT: usize = 5;

/// Load a physics specification from the expanded roster.
pub fn expanded_spectator_gt3_params(style: usize) -> VehicleParams {
    let json = match style {
        0..=2 => return spectator_gt3_params(style),
        3 => include_str!("../../../assets/vehicles/gt3_mesa.spec.json"),
        4 => include_str!("../../../assets/vehicles/gt3_ion.spec.json"),
        _ => panic!("invalid expanded GT3 style"),
    };
    VehicleParams::from_json_str(json).expect("validated expanded GT3 profile")
}

/// The expanded field's repeating style pattern by car index (six cars: Crest, Flare, Ridge,
/// Mesa, Ion, Ridge), so a 24-car grid has eight Ridges and four of each other style.
const EXPANDED_GRID_STYLES: [usize; 6] = [0, 1, 2, 3, 4, 2];

/// Car index to GT3 style, preserving every part of the old three-style order when disabled.
pub fn spectator_gt3_grid_style(index: usize, expanded: bool) -> usize {
    if expanded {
        EXPANDED_GRID_STYLES[index % EXPANDED_GRID_STYLES.len()]
    } else {
        spectator_gt3_style(index)
    }
}

#[test]
fn expanded_spectator_specs_and_roster() {
    let set: Vec<_> = (0..EXPANDED_SPECTATOR_GT3_COUNT)
        .map(expanded_spectator_gt3_params)
        .collect();
    for p in &set {
        p.validate().unwrap();
    }
    let n: Vec<_> = (0..5)
        .map(|s| {
            (0..24)
                .filter(|&i| spectator_gt3_grid_style(i, true) == s)
                .count()
        })
        .collect();
    assert_eq!(n, [4, 4, 8, 4, 4]);
    assert!((0..24).all(|i| spectator_gt3_grid_style(i, false) == i % 3));
    assert_ne!(set[3].name, set[4].name);
}

#[test]
fn spectator_gt3_profiles_validate_and_use_distinct_drivetrains() {
    let p = (0..SPECTATOR_GT3_COUNT)
        .map(spectator_gt3_params)
        .collect::<Vec<_>>();
    for (i, spec) in p.iter().enumerate() {
        spec.validate().unwrap();
        assert_eq!(spectator_gt3_style(i + 21), i);
        assert_eq!(spec.drivetrain.gear_ratios.len(), 6);
    }
    assert!(p[1].mass.distribution_front < p[0].mass.distribution_front);
    assert!(p[1].engine.limiter_rpm > p[0].engine.limiter_rpm);
    assert!(p[2].dimensions.wheelbase - p[1].dimensions.wheelbase > 0.40);
}

/// Overtaking v3 step 1 (`docs/overtaking-v3-step1.md`): the BoP set, four specs with the same
/// planned lap and different strengths (A, Straight, Corner, Light). Opt-in only.
pub const BOP_COUNT: usize = 4;

const BOP_JSON: [&str; BOP_COUNT] = [
    include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
    include_str!("../../../assets/vehicles/gt_bop_straight.spec.json"),
    include_str!("../../../assets/vehicles/gt_bop_corner.spec.json"),
    include_str!("../../../assets/vehicles/gt_bop_light.spec.json"),
];

/// BoP spec `index` (0 = A, 1 = Straight, 2 = Corner, 3 = Light).
///
/// # Panics
/// `index >= BOP_COUNT`, or a bundled spec is invalid (checked by a test).
pub fn bop_params(index: usize) -> VehicleParams {
    VehicleParams::from_json_str(BOP_JSON[index]).expect("bundled BoP spec is valid")
}

/// The BoP field: car `car_index` is BoP spec `car_index mod 4`.
pub fn bop_field_params(car_index: usize) -> VehicleParams {
    bop_params(car_index % BOP_COUNT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bop_spec_loads_and_differs_from_a_only_in_its_factors() {
        let a = bop_params(0);
        // (torque x, cd x, cl x, mass): tools/make_bop_specs.py
        let table = [
            (0.9959, 0.88, 0.90, 1245.0),
            (0.9939, 1.10, 1.12, 1245.0),
            (0.9598, 1.00, 1.00, 1195.0),
        ];
        let near = |x: f64, y: f64| (x - y).abs() < 1e-5 * y.abs().max(1.0);
        for (k, (tq, cd, cl, mass)) in table.into_iter().enumerate() {
            let p = bop_params(k + 1);
            p.validate().unwrap();
            assert!(near(p.mass.total_kg, mass), "mass {k}");
            assert!(near(p.aero.cd, a.aero.cd * cd), "cd {k}");
            assert!(near(p.aero.cl_front, a.aero.cl_front * cl), "clf {k}");
            assert!(near(p.aero.cl_rear, a.aero.cl_rear * cl), "clr {k}");
            for (pt, pt_a) in p
                .engine
                .torque_curve
                .iter()
                .zip(a.engine.torque_curve.iter())
            {
                assert!(near(pt[1], pt_a[1] * tq), "torque {k}");
            }
            assert_eq!(p.dimensions.length, a.dimensions.length);
            assert_eq!(p.brakes.max_torque_front, a.brakes.max_torque_front);
        }
        let names: Vec<_> = (0..BOP_COUNT).map(|k| bop_params(k).name).collect();
        for i in 0..names.len() {
            for j in i + 1..names.len() {
                assert_ne!(names[i], names[j], "spec names are the cache key");
            }
        }
    }

    #[test]
    fn every_variant_loads_and_validates_with_expected_factors() {
        let a = variant_params(0);
        // (torque ×, cd ×, cl ×, mass)
        let table = [
            (1.00, 1.00, 1.00, 1245.0),
            (1.03, 0.95, 0.94, 1250.0),
            (0.99, 1.05, 1.07, 1240.0),
            (0.98, 1.00, 1.02, 1225.0),
        ];
        for (k, (tq, cd, cl, mass)) in table.into_iter().enumerate() {
            let p = variant_params(k);
            p.validate().unwrap();
            assert!(!p.name.is_empty());
            let near = |x: f64, y: f64| (x - y).abs() < 1e-9 * y.abs().max(1.0);
            assert!(near(p.mass.total_kg, mass), "mass {k}");
            assert!(near(p.aero.cd, a.aero.cd * cd), "cd {k}");
            assert!(near(p.aero.cl_front, a.aero.cl_front * cl), "clf {k}");
            assert!(near(p.aero.cl_rear, a.aero.cl_rear * cl), "clr {k}");
            let pa = a.engine.torque_curve.iter();
            for (pt, pt_a) in p.engine.torque_curve.iter().zip(pa) {
                assert!(near(pt[1], pt_a[1] * tq), "torque {k}");
                assert!(near(pt[0], pt_a[0]), "rpm {k}");
            }
            // unchanged groups
            assert_eq!(p.dimensions.length, a.dimensions.length);
            assert_eq!(p.dimensions.width, a.dimensions.width);
            assert_eq!(p.drivetrain.gear_ratios, a.drivetrain.gear_ratios);
            assert_eq!(p.tyre.front.radius, a.tyre.front.radius);
            assert_eq!(p.brakes.max_torque_front, a.brakes.max_torque_front);
        }
        let names: Vec<_> = (0..VARIANT_COUNT).map(|k| variant_params(k).name).collect();
        for i in 0..names.len() {
            for j in i + 1..names.len() {
                assert_ne!(names[i], names[j], "spec names are the cache key");
            }
        }
    }

    #[test]
    fn mixed_field_is_index_mod_four() {
        for i in 0..24 {
            assert_eq!(mixed_field_variant(i), i % 4);
        }
        assert_eq!(mixed_field_variant(4), 0);
        assert_eq!(mixed_field_variant(23), 3);
    }
}
