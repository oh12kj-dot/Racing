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

#[cfg(test)]
mod tests {
    use super::*;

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
