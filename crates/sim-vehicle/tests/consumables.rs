//! Phase 6A-1 消耗品（タイヤ熱・摩耗・グリップ係数、燃料）の受け入れテスト。
//!
//! 契約: `docs/phase-6-tyres-fuel.md` §3 / §5（U1〜U7, U9）。U1〜U4 はパラメータ単体の
//! テストで `src/consumable.rs`、U5 / U6 は内部状態を見るため `src/vehicle.rs` にある。
//! ここは公開 API だけで検証できるもの（U7, U9、アセット、エンドツーエンドの発熱）。

use sim_math::DetMath;
mod common;

use common::*;
use sim_math::Vec3;
use sim_vehicle::*;

const TYRE_JSON: &str = include_str!("../../../assets/tyres/gt_slick_medium.tyre.json");

fn compound() -> TyreCompoundParams {
    TyreCompoundParams::from_json_str(TYRE_JSON).expect("tyre asset loads")
}

fn car_with(speed: f64, init: VehicleInit) -> Vehicle {
    let p = params();
    let h = p.mass.cg_height;
    Vehicle::new_with_init(
        p,
        Vec3::new(0.0, h, 0.0),
        0.0,
        Vec3::new(speed, 0.0, 0.0),
        init,
    )
    .expect("vehicle builds")
}

fn consumable_bits(s: &VehicleState) -> Vec<u64> {
    let mut out = Vec::new();
    if let Some(c) = &s.consumables {
        for t in &c.tyres {
            out.push(t.temp_c.to_bits());
            out.push(t.wear.to_bits());
            out.push(t.grip_factor.to_bits());
            out.push(t.slip_energy_j.to_bits());
        }
        out.push(c.fuel_kg.map_or(u64::MAX, f64::to_bits));
        out.push(c.mass_kg.to_bits());
    }
    out
}

/// 加速・制動・旋回を混ぜた入力（T-VEH-07 と同形）。
fn mixed_input(i: usize) -> ControlInput {
    let t = i as f64 * PHYSICS_DT;
    ControlInput {
        steer: (t * 1.7).dsin() * 0.6,
        throttle: if (t * 0.9).dsin() > 0.0 { 1.0 } else { 0.0 },
        brake: if (t * 0.9).dsin() > 0.0 { 0.0 } else { 0.8 },
        gear: 3,
        ..Default::default()
    }
}

// --------------------------------------------------------------------------------------
// アセット
// --------------------------------------------------------------------------------------

#[test]
fn tyre_asset_loads_and_matches_contract_table() {
    let c = compound();
    assert_eq!(c, TyreCompoundParams::default());
    assert_eq!(c.mu_scale, 1.00);
    assert_eq!(c.c_th_j_per_k, 18000.0);
    assert_eq!(c.h0_w_per_k, 16.0);
    assert_eq!(c.h1_w_per_k_per_mps, 1.8);
    assert_eq!(c.c_flex, 0.012);
    assert_eq!(c.eta_heat, 0.47);
    assert_eq!(c.t_env_c, 30.0);
    assert_eq!((c.t_opt_c, c.d_t_cold_c, c.d_t_hot_c), (90.0, 40.0, 25.0));
    assert_eq!((c.k_t, c.f_t_min), (0.12, 0.75));
    assert_eq!(c.k_wear_per_j, 0.905e-8);
    assert_eq!(c.k_hot_per_c, 0.04);
    assert_eq!((c.d_w, c.w_cliff, c.d_cliff), (0.20, 0.80, 2.0));
    let file = TyreCompoundFile::from_json_str(TYRE_JSON).unwrap();
    assert_eq!(file.name, "gt_slick_medium");
}

#[test]
fn fuel_section_is_optional_and_overridable() {
    // 既存の spec.json（fuel セクションなし）は既定値になる。
    assert_eq!(params().fuel, FuelParams::default());
    assert_eq!(params().fuel.capacity_kg, 90.0);
    let patched = SPEC_JSON.replace(
        r#""name": "GT Proto A","#,
        r#""name": "GT Proto A", "fuel": { "capacity_kg": 100.0, "tank_gyration_m": 0.4 },"#,
    );
    assert_ne!(patched, SPEC_JSON, "patch did not apply");
    let p = VehicleParams::from_json_str(&patched).expect("spec with fuel loads");
    assert_eq!(p.fuel.capacity_kg, 100.0);
    assert_eq!(p.fuel.tank_gyration_m, 0.4);
    assert_eq!(p.fuel.lhv_j_per_kg, 43.0e6);
}

#[test]
fn invalid_init_is_rejected() {
    let build = |init: VehicleInit| {
        Vehicle::new_with_init(params(), Vec3::new(0.0, 0.42, 0.0), 0.0, Vec3::ZERO, init)
    };
    assert!(build(VehicleInit {
        fuel_kg: Some(-1.0),
        ..Default::default()
    })
    .is_err());
    assert!(build(VehicleInit {
        fuel_kg: Some(1000.0),
        ..Default::default()
    })
    .is_err());
    assert!(build(VehicleInit {
        start_tyre_wear: 1.5,
        ..Default::default()
    })
    .is_err());
    let bad = TyreCompoundParams {
        eta_heat: 2.0,
        ..compound()
    };
    assert!(build(VehicleInit {
        compound: Some(bad),
        ..Default::default()
    })
    .is_err());
}

// --------------------------------------------------------------------------------------
// off 経路
// --------------------------------------------------------------------------------------

/// `new_with_init(default)` は従来の構築子と同一で、`consumables` は `None` のまま。
#[test]
fn default_init_is_the_legacy_path() {
    let g = FlatGround::asphalt(0.0);
    let h = params().mass.cg_height;
    let mut a = Vehicle::new_with_velocity(
        params(),
        Vec3::new(0.0, h, 0.0),
        0.0,
        Vec3::new(25.0, 0.0, 0.0),
    )
    .unwrap();
    let mut b = car_with(25.0, VehicleInit::default());
    for i in 0..(240 * 8) {
        let inp = mixed_input(i);
        a.step(&inp, &g, &[], PHYSICS_DT);
        b.step(&inp, &g, &[], PHYSICS_DT);
    }
    assert_eq!(state_bits(a.state()), state_bits(b.state()));
    assert!(a.state().consumables.is_none() && b.state().consumables.is_none());
}

// --------------------------------------------------------------------------------------
// U7: 摩擦円（g つき）
// --------------------------------------------------------------------------------------

/// 摩耗・冷間のタイヤでも合力は `mu * load`（g 込み）を超えない。
#[test]
fn u7_friction_circle_holds_with_grip_factor() {
    let g = FlatGround::asphalt(0.0);
    for &(temp, wear) in &[(30.0, 0.0), (60.0, 0.9), (120.0, 0.5), (90.0, 1.0)] {
        let mut v = car_with(
            40.0,
            VehicleInit {
                compound: Some(compound()),
                start_tyre_temp_c: Some(temp),
                start_tyre_wear: wear,
                ..Default::default()
            },
        );
        for i in 0..(240 * 30) {
            v.step(&mixed_input(i), &g, &[], PHYSICS_DT);
            assert_within_friction_circle(&v, i);
            assert_finite(&v, i);
        }
        assert_eq!(v.state().recovered_steps, 0, "temp {temp} wear {wear}");
    }
}

/// g は摩擦円の半径にそのまま効く（`friction_limit` の比 = `grip_factor` の比）。
#[test]
fn u7_friction_limit_scales_with_grip_factor() {
    let g = FlatGround::asphalt(0.0);
    let make = |wear: f64| {
        car_with(
            0.0,
            VehicleInit {
                compound: Some(compound()),
                start_tyre_temp_c: Some(90.0),
                start_tyre_wear: wear,
                ..Default::default()
            },
        )
    };
    let mut fresh = make(0.0);
    let mut worn = make(0.55); // Amendment 3: d_w 0.20 -> f_w(0.55) = 0.89 (was wear 0.9 at d_w 0.10)
    for _ in 0..(240 * 3) {
        fresh.step(&ControlInput::default(), &g, &[], PHYSICS_DT);
        worn.step(&ControlInput::default(), &g, &[], PHYSICS_DT);
    }
    let c = compound();
    for w in WheelIndex::ALL {
        let i = w as usize;
        let tf = fresh.state().consumables.unwrap().tyres[i];
        let tw = worn.state().consumables.unwrap().tyres[i];
        // 状態に保存された g は f_T * f_w * mu_scale そのもの。
        assert_eq!(tw.grip_factor, c.grip_factor(tw.temp_c, tw.wear));
        let expected = tw.grip_factor / tf.grip_factor;
        assert!(expected < 0.9 && expected > 0.85, "g ratio {expected}");
        let ratio = worn.state().wheels[i].friction_limit / fresh.state().wheels[i].friction_limit;
        assert!(
            (ratio - expected).abs() < 1.0e-4,
            "{w:?}: limit ratio {ratio} vs g ratio {expected}"
        );
    }
}

// --------------------------------------------------------------------------------------
// 発熱・摩耗がエンドツーエンドで起きる
// --------------------------------------------------------------------------------------

#[test]
fn driving_heats_and_wears_the_tyres() {
    let g = FlatGround::asphalt(0.0);
    let mut v = car_with(
        30.0,
        VehicleInit {
            compound: Some(compound()),
            fuel_kg: Some(60.0),
            start_tyre_temp_c: Some(50.0),
            ..Default::default()
        },
    );
    let mut prev_wear = [0.0f64; 4];
    let mut prev_energy = [0.0f64; 4];
    for i in 0..(240 * 60) {
        v.step(&mixed_input(i), &g, &[], PHYSICS_DT);
        let c = v.state().consumables.unwrap();
        for k in 0..4 {
            assert!(c.tyres[k].wear >= prev_wear[k], "wear decreased, wheel {k}");
            assert!(c.tyres[k].slip_energy_j >= prev_energy[k]);
            assert!(c.tyres[k].wear <= 1.0);
            assert!(c.tyres[k].temp_c.is_finite());
            prev_wear[k] = c.tyres[k].wear;
            prev_energy[k] = c.tyres[k].slip_energy_j;
        }
    }
    let c = v.state().consumables.unwrap();
    for (k, t) in c.tyres.iter().enumerate() {
        assert!(t.temp_c > 55.0, "wheel {k} did not heat: {} C", t.temp_c);
        assert!(
            t.temp_c < 200.0,
            "wheel {k} unrealistically hot: {}",
            t.temp_c
        );
        assert!(t.wear > 0.0, "wheel {k} did not wear");
        assert!(t.slip_energy_j > 0.0);
        assert!(t.grip_factor > 0.7 && t.grip_factor <= 1.0);
    }
    assert!(c.fuel_kg.unwrap() < 60.0 && c.fuel_kg.unwrap() > 55.0);
    assert_eq!(v.state().recovered_steps, 0);
}

// --------------------------------------------------------------------------------------
// U9: 決定性
// --------------------------------------------------------------------------------------

#[test]
fn u9_two_identical_runs_have_bit_identical_consumables() {
    let run = || {
        let g = FlatGround::asphalt(0.0);
        let mut v = car_with(
            20.0,
            VehicleInit {
                compound: Some(compound()),
                fuel_kg: Some(70.0),
                start_tyre_temp_c: Some(60.0),
                start_tyre_wear: 0.1,
            },
        );
        let mut trace = Vec::new();
        for i in 0..(240 * 20) {
            v.step(&mixed_input(i), &g, &[], PHYSICS_DT);
            if i % 240 == 0 {
                let mut bits = state_bits(v.state());
                bits.extend(consumable_bits(v.state()));
                trace.push(bits);
            }
        }
        let mut bits = state_bits(v.state());
        bits.extend(consumable_bits(v.state()));
        trace.push(bits);
        trace
    };
    let a = run();
    let b = run();
    assert_eq!(a, b);
    assert!(
        a.last().unwrap().len()
            > state_bits(&car_with(0.0, VehicleInit::default()).state().clone()).len()
    );
}

// --------------------------------------------------------------------------------------
// Debug 出力（既存 golden が `{:?}` をハッシュするため、off 経路は 6A 以前と同一であること）
// --------------------------------------------------------------------------------------

/// 6A 以前の `#[derive(Debug)]` と同じフィールド構成の鏡。
#[derive(Debug)]
#[allow(dead_code)]
struct LegacyVehicleState {
    position: Vec3,
    orientation: sim_math::Quat,
    velocity: Vec3,
    angular_velocity: Vec3,
    wheels: [WheelState; 4],
    engine_rpm: f64,
    gear: i8,
    last_input: ControlInput,
    aero_downforce: f64,
    recovered_steps: u64,
}

#[test]
fn debug_output_without_consumables_is_byte_identical_to_pre_6a() {
    let g = FlatGround::asphalt(0.0);
    let mut v = car(25.0);
    for i in 0..600 {
        v.step(&mixed_input(i), &g, &[], PHYSICS_DT);
    }
    let s = v.state().clone();
    assert!(s.consumables.is_none());
    let legacy = LegacyVehicleState {
        position: s.position,
        orientation: s.orientation,
        velocity: s.velocity,
        angular_velocity: s.angular_velocity,
        wheels: s.wheels,
        engine_rpm: s.engine_rpm,
        gear: s.gear,
        last_input: s.last_input,
        aero_downforce: s.aero_downforce,
        recovered_steps: s.recovered_steps,
    };
    let renamed = |t: String| t.replacen("LegacyVehicleState", "VehicleState", 1);
    assert_eq!(format!("{s:?}"), renamed(format!("{legacy:?}")));
    assert_eq!(format!("{s:#?}"), renamed(format!("{legacy:#?}")));

    // 有効なら consumables が末尾に出る。
    let on = car_with(
        25.0,
        VehicleInit {
            fuel_kg: Some(10.0),
            ..Default::default()
        },
    );
    assert!(format!("{:?}", on.state()).contains("consumables"));
}

/// Amendment 2b (§12b) pre-check: size factors come from the design load (static + aero downforce at
/// 50 m/s split by cl_front / cl_rear, L/R equal), have mean 1; r_s = s_rear / s_front >= 1.23.
#[test]
fn tyre_size_factors_come_from_the_design_load() {
    for name in ["a", "b", "c", "d"] {
        let json = std::fs::read_to_string(format!(
            "{}/../../assets/vehicles/gt_proto_{name}.spec.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let p = VehicleParams::from_json_str(&json).unwrap();
        let v = Vehicle::new(p.clone(), Vec3::new(0.0, 0.6, 0.0), 0.0).unwrap();
        let s = v.tyre_size_factors();
        assert!((s.iter().sum::<f64>() / 4.0 - 1.0).abs() < 1.0e-15);
        assert_eq!(s[0], s[1]);
        assert_eq!(s[2], s[3]);
        assert_eq!(s, tyre_size_factors(tyre_design_loads(&p)));
        let r_s = s[2] / s[0];
        println!(
            "PRECHECK gt_proto_{name} s_front {} s_rear {} r_s {}",
            s[0], s[2], r_s
        );
        assert!(r_s >= 1.23, "gt_proto_{name}: r_s {r_s}");
    }
}
