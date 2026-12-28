//! エンジン / クラッチ / ギアボックス / LSD。
//!
//! 「エンジン回転数は駆動輪の平均回転から逆算し、クラッチ切断時はエンジン単体で回す」
//! （`docs/phase-1b-vehicle.md` パワートレイン）という方針をそのまま実装する。

#[cfg(feature = "snapshot-tools")]
mod snapshot;

use crate::input::ControlInput;
use crate::params::{Derived, VehicleParams};
use crate::state::WheelIndex;
use sim_math::util::lerp;

/// rpm と rad/s の変換係数。
pub const RPM_TO_RAD_PER_S: f64 = std::f64::consts::TAU / 60.0;
/// rad/s と rpm の変換係数。
pub const RAD_PER_S_TO_RPM: f64 = 60.0 / std::f64::consts::TAU;

/// レブリミッター解除のヒステリシス [rpm]。
pub const LIMITER_HYSTERESIS_RPM: f64 = 200.0;

/// 電子速度リミッター解除のヒステリシス [m/s]（2 km/h）。
pub const SPEED_LIMITER_HYSTERESIS_MPS: f64 = 2.0 / 3.6;

/// トルクカーブを線形補間する。範囲外は端の値で頭打ち。
pub fn torque_at_rpm(curve: &[[f64; 2]], rpm: f64) -> f64 {
    if curve.is_empty() {
        return 0.0;
    }
    if rpm <= curve[0][0] {
        return curve[0][1];
    }
    let last = curve.len() - 1;
    if rpm >= curve[last][0] {
        return curve[last][1];
    }
    for i in 1..=last {
        let (r0, t0) = (curve[i - 1][0], curve[i - 1][1]);
        let (r1, t1) = (curve[i][0], curve[i][1]);
        if rpm <= r1 {
            let u = (rpm - r0) / (r1 - r0);
            return lerp(t0, t1, u);
        }
    }
    curve[last][1]
}

/// パワートレインの持続状態。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Powertrain {
    /// エンジン角速度 [rad/s]。
    pub engine_omega: f64,
    /// 現在のギア。
    pub gear: i8,
    /// 変速の残り時間 [s]。正の間はトルクカット。
    pub shift_timer: f64,
    /// レブリミッター作動中か。
    pub limiter_active: bool,
    /// 電子速度リミッター作動中か（`speed_limiter_mps` が `None` の車では常に `false`）。
    pub speed_limiter_active: bool,
    /// 直近ステップのエンジン機械出力 [W]（燃料モデル有効時のみ更新。無効なら常に `0`）。
    pub engine_power_w: f64,
    /// One-shot coupling on the spectator grid, never a later hairpin.
    launch: Launch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Launch {
    Off,
    Slipping,
    Coupled,
}

impl Powertrain {
    pub fn new(idle_rpm: f64) -> Self {
        Powertrain {
            engine_omega: idle_rpm * RPM_TO_RAD_PER_S,
            gear: 0,
            shift_timer: 0.0,
            limiter_active: false,
            speed_limiter_active: false,
            engine_power_w: 0.0,
            launch: Launch::Off,
        }
    }

    pub(crate) fn arm_grid(&mut self) {
        self.launch = Launch::Slipping;
    }

    /// Effective rotating load per driven wheel during launch. The coupled
    /// share is a calibration, not the full locked flywheel: tyre relaxation,
    /// clutch slip and gearbox compliance leave some motion uncoupled.
    pub(crate) fn launch_inertia(&self, p: &VehicleParams, driven: f64, clutch: f64) -> f64 {
        if self.launch != Launch::Coupled || clutch >= 1.0 || self.limiter_active {
            return 0.0;
        }
        const COUPLED_SHARE: f64 = 0.30;
        let r = self.total_ratio(p);
        COUPLED_SHARE * p.engine.inertia * r * r * p.drivetrain.driveline_efficiency
            * (1.0 - clutch) / driven
    }

    /// 現在ギアの総減速比。ニュートラルは `0.0`。
    pub fn total_ratio(&self, p: &VehicleParams) -> f64 {
        let dt = &p.drivetrain;
        if self.gear > 0 {
            let i = (self.gear as usize) - 1;
            match dt.gear_ratios.get(i) {
                Some(r) => r * dt.final_drive,
                None => 0.0,
            }
        } else if self.gear < 0 {
            -dt.reverse_ratio * dt.final_drive
        } else {
            0.0
        }
    }
}

/// 1 物理ステップぶんのパワートレイン更新結果。
pub(crate) struct DriveTorques {
    /// 各車輪へ与える駆動トルク [Nm]。
    pub wheel_torque: [f64; 4],
    /// エンジン回転数 [rpm]。
    pub engine_rpm: f64,
}

/// パワートレインを 1 物理ステップ進め、各車輪の駆動トルクを返す。
///
/// `fuel_kg`: 燃料モデルが無効なら `None`（新しい演算は走らない）。`Some(f)` で `f <= 0` なら
/// エンジントルク出力を 0 にする（燃料切れ）。`Some` のときだけ機械出力
/// `P = max(0, T_engine * omega_engine)` を `pt.engine_power_w` に書く
/// （`omega` はこのステップ開始時のエンジン角速度）。
/// `forward_speed_mps` は電子速度リミッター判定用の符号付き前進速度 [m/s]（駆動輪スピンからの
/// 推定は滑りで偏るため、呼び出し側が `VehicleState::forward_speed()` を渡す）。
pub(crate) fn step_powertrain(
    p: &VehicleParams,
    d: &Derived,
    pt: &mut Powertrain,
    input: &ControlInput,
    wheel_spin: &[f64; 4],
    forward_speed_mps: f64,
    fuel_kg: Option<f64>,
    dt: f64,
    drive_scale: f64,
) -> DriveTorques {
    let throttle = input.throttle;
    let clutch = input.clutch;

    // --- 変速 -------------------------------------------------------------------------
    if input.gear != pt.gear {
        pt.gear = input.gear;
        pt.shift_timer = p.drivetrain.shift_time_s;
    } else if pt.shift_timer > 0.0 {
        pt.shift_timer = (pt.shift_timer - dt).max(0.0);
    }
    let shifting = pt.shift_timer > 0.0;
    if pt.gear != 1 {
        pt.launch = Launch::Off;
    }

    let ratio = pt.total_ratio(p);
    let engaged = 1.0 - clutch;

    // --- 駆動輪の平均回転からドライブライン角速度を求める --------------------------------
    let mut driven_spin_sum = 0.0;
    for w in WheelIndex::ALL {
        if d.driven[w as usize] {
            driven_spin_sum += wheel_spin[w as usize];
        }
    }
    let front_share = coupled_front_share(p.drivetrain.layout, d, wheel_spin);
    let driven_spin_avg = if let Some(share) = front_share {
        let front = (wheel_spin[0] + wheel_spin[1]) * 0.5;
        let rear = (wheel_spin[2] + wheel_spin[3]) * 0.5;
        lerp(rear, front, share)
    } else {
        driven_spin_sum / d.driven_count
    };
    let driveline_omega = driven_spin_avg * ratio;

    // --- エンジン単体の回転 -------------------------------------------------------------
    let idle_omega = p.engine.idle_rpm * RPM_TO_RAD_PER_S;
    let limiter_omega = p.engine.limiter_rpm * RPM_TO_RAD_PER_S;
    let rpm_now = pt.engine_omega * RAD_PER_S_TO_RPM;

    if rpm_now >= p.engine.limiter_rpm {
        pt.limiter_active = true;
    } else if rpm_now < p.engine.limiter_rpm - LIMITER_HYSTERESIS_RPM {
        pt.limiter_active = false;
    }

    if let Some(limiter_mps) = p.engine.speed_limiter_mps {
        if forward_speed_mps >= limiter_mps {
            pt.speed_limiter_active = true;
        } else if forward_speed_mps < limiter_mps - SPEED_LIMITER_HYSTERESIS_MPS {
            pt.speed_limiter_active = false;
        }
    }

    let cut = pt.limiter_active || pt.speed_limiter_active || shifting;
    let drive_torque = if cut {
        0.0
    } else {
        let stock = torque_at_rpm(&p.engine.torque_curve, rpm_now) * throttle;
        if drive_scale == 1.0 { stock } else { stock * drive_scale }
    };
    let brake_torque = p.engine.engine_brake_torque
        * (rpm_now / p.engine.max_rpm).clamp(0.0, 1.5)
        * (1.0 - throttle);
    let engine_torque = match fuel_kg {
        Some(f) if f <= 0.0 => 0.0,
        _ => drive_torque - brake_torque,
    };
    if fuel_kg.is_some() {
        pt.engine_power_w = (engine_torque * pt.engine_omega).max(0.0);
    }

    // 自由回転（クラッチ切断側の挙動）。
    // Until the shafts meet, transfer only the coupled share. Subtract
    // that same torque from acceleration of the engine; applying the old
    // lerp while slipping would collapse the staged revs at first bite.
    let slipping = pt.launch == Launch::Slipping && ratio > 0.0
        && pt.engine_omega > driveline_omega && !shifting;
    let mut clutch_torque = engine_torque * engaged;
    if slipping {
        clutch_torque = clutch_torque.max(0.0);
        pt.engine_omega += (engine_torque - clutch_torque) / p.engine.inertia * dt;
        pt.engine_omega = pt.engine_omega.max(driveline_omega);
    } else {
        pt.engine_omega += engine_torque / p.engine.inertia * dt;
        if pt.launch == Launch::Slipping && engaged > 0.0 && !shifting {
            pt.launch = Launch::Coupled;
        }
    }

    // クラッチ結合。engaged = 1 で完全にドライブラインへ拘束される。
    if ratio != 0.0 && !slipping {
        pt.engine_omega = lerp(pt.engine_omega, driveline_omega, engaged.clamp(0.0, 1.0));
    }
    // アイドル以下には落ちない（エンストは Phase 1B の対象外）。
    pt.engine_omega = pt
        .engine_omega
        .clamp(idle_omega, limiter_omega * 1.05)
        .max(idle_omega);

    // --- 車輪へ配分 --------------------------------------------------------------------
    // clutch_torque = engine_torque * (1 - clutch)
    let axle_torque = clutch_torque * ratio * p.drivetrain.driveline_efficiency;

    let mut wheel_torque = [0.0; 4];
    if ratio != 0.0 {
        distribute_lsd(p, d, axle_torque, wheel_spin, front_share, &mut wheel_torque);
    }

    DriveTorques {
        wheel_torque,
        engine_rpm: pt.engine_omega * RAD_PER_S_TO_RPM,
    }
}

/// LSD によるアクスルトルクの左右配分。
///
/// `T_left = T/2 + bias * (spin_right - spin_left) * k_lsd`
/// （`docs/phase-1b-vehicle.md`）。ロックトルクは
/// `bias * |T| + preload` で頭打ちにする（差回転に比例したまま無制限にすると発散する）。
fn coupled_front_share(
    layout: crate::DrivetrainLayout, d: &Derived, spin: &[f64; 4],
) -> Option<f64> {
    let crate::DrivetrainLayout::AwdCoupled { front_percent, front_max_percent } = layout
        else { return None; };
    // Compare circumferential speeds, not raw angular speeds: staggered tyres
    // otherwise make a non-slipping car look like it has an overspeeding axle.
    let front = ((spin[0]*d.tyre_radius[0]+spin[1]*d.tyre_radius[1])*0.5).abs();
    let rear = ((spin[2]*d.tyre_radius[2]+spin[3]*d.tyre_radius[3])*0.5).abs();
    let overspeed = (rear-front) / front.max(rear).max(4.0);
    let transfer = ((overspeed-0.025)/0.15).clamp(0.0,1.0);
    Some(lerp(f64::from(front_percent)*0.01, f64::from(front_max_percent)*0.01, transfer))
}

fn distribute_lsd(
    p: &VehicleParams,
    d: &Derived,
    axle_torque: f64,
    wheel_spin: &[f64; 4],
    front_share: Option<f64>,
    out: &mut [f64; 4],
) {
    let dt = &p.drivetrain;
    let bias = if axle_torque >= 0.0 {
        dt.lsd_power_ratio
    } else {
        dt.lsd_coast_ratio
    };

    // 駆動軸ごとに配分する（AWD は前後 50:50）。
    let axles: &[(WheelIndex, WheelIndex)] = &[
        (WheelIndex::FrontLeft, WheelIndex::FrontRight),
        (WheelIndex::RearLeft, WheelIndex::RearRight),
    ];
    let driven_axles = axles
        .iter()
        .filter(|(l, _)| d.driven[*l as usize])
        .count()
        .max(1) as f64;

    for (left, right) in axles {
        if !d.driven[*left as usize] {
            continue;
        }
        let t_axle = if let Some(share) = front_share {
            axle_torque * if left.is_front() { share } else { 1.0 - share }
        } else {
            axle_torque / driven_axles
        };
        let half = t_axle * 0.5;
        let delta_spin = wheel_spin[*right as usize] - wheel_spin[*left as usize];
        let max_lock = bias * t_axle.abs() + dt.lsd_preload;
        // The R8 and Premium GT-R center clutch does not imply a front LSD;
        // retain the configured mechanical locking only at their rear axle.
        let lock = if front_share.is_some() && left.is_front() { 0.0 }
            else { (bias * delta_spin * dt.lsd_torque_per_rad).clamp(-max_lock, max_lock) };
        out[*left as usize] = half + lock;
        out[*right as usize] = half - lock;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn torque_curve_interpolates_and_clamps() {
        let curve = [[1000.0, 380.0], [3000.0, 520.0], [5000.0, 560.0]];
        assert_eq!(torque_at_rpm(&curve, 500.0), 380.0);
        assert_eq!(torque_at_rpm(&curve, 6000.0), 560.0);
        assert_eq!(torque_at_rpm(&curve, 1000.0), 380.0);
        assert!((torque_at_rpm(&curve, 2000.0) - 450.0).abs() < 1.0e-9);
        assert!((torque_at_rpm(&curve, 4000.0) - 540.0).abs() < 1.0e-9);
    }

    #[test]
    #[cfg(feature = "serde")]
    fn road_drive_torque_is_conserved_and_uses_the_correct_axles() {
        use crate::DrivetrainLayout::*;
        for (spec, kind) in [
            (include_str!("../../../assets/vehicles/road_r8.spec.json"),
             AwdCoupled { front_percent: 20, front_max_percent: 50 }),
            (include_str!("../../../assets/vehicles/road_gtr.spec.json"),
             AwdCoupled { front_percent: 8, front_max_percent: 50 }),
            (include_str!("../../../assets/vehicles/road_fl5.spec.json"), Fwd),
            (include_str!("../../../assets/vehicles/road_gr86.spec.json"), Rwd),
            (include_str!("../../../assets/vehicles/road_zr1.spec.json"), Rwd),
            (include_str!("../../../assets/vehicles/road_camaro_zl1.spec.json"), Rwd),
            (include_str!("../../../assets/vehicles/road_db11.spec.json"), Rwd),
            (include_str!("../../../assets/vehicles/road_mc20.spec.json"), Rwd),
        ] {
            let p = VehicleParams::from_json_str(spec).unwrap();
            assert_eq!(p.drivetrain.layout, kind);
            let d = Derived::new(&p);
            let spin = d.tyre_radius.map(|r| 15.0/r); // staggered sizes, identical ground speed
            let share = coupled_front_share(kind, &d, &spin);
            let mut out = [0.0;4];
            distribute_lsd(&p, &d, 900.0, &spin, share, &mut out);
            let front=out[0]+out[1];
            assert!((out.iter().sum::<f64>()-900.0).abs()<1e-8);
            match kind {
                Fwd => assert_eq!(front, 900.0),
                Rwd => assert_eq!(front, 0.0),
                AwdCoupled { front_percent, front_max_percent } => {
                    assert!((front/900.0-f64::from(front_percent)*0.01).abs()<1e-8);
                    let slipping=[spin[0],spin[1],spin[2]*1.3,spin[3]*1.3];
                    let transfer=coupled_front_share(kind,&d,&slipping).unwrap();
                    assert_eq!(transfer, f64::from(front_max_percent)*0.01);
                    distribute_lsd(&p,&d,900.0,&slipping,Some(transfer),&mut out);
                    assert!((out[0]+out[1]-900.0*transfer).abs()<1e-8);
                    assert!((out.iter().sum::<f64>()-900.0).abs()<1e-8);
                }
                Awd => unreachable!(),
            }
        }
    }

    #[test]
    #[cfg(feature = "serde")]
    fn staging_only_drives_at_bite_and_never_rearms_after_lock() {
        for json in [
            include_str!("../../../assets/vehicles/road_gr86.spec.json"),
            include_str!("../../../assets/vehicles/road_fl5.spec.json"),
            include_str!("../../../assets/vehicles/road_gtr.spec.json"),
        ] {
            let p = VehicleParams::from_json_str(json).unwrap();
            let d = Derived::new(&p);
            let mut pt = Powertrain::new(p.engine.idle_rpm);
            pt.gear = 1;
            pt.arm_grid();
            let dt = 1.0 / 60.0;
            let held = ControlInput { gear: 1, throttle: 0.50, clutch: 1.0, brake: 1.0,
                                      ..ControlInput::default() };
            let rev = step_powertrain(&p, &d, &mut pt, &held, &[0.0; 4], 0.0, None, dt, 1.0);
            assert_eq!(rev.wheel_torque, [0.0; 4]);
            assert!(rev.engine_rpm > p.engine.idle_rpm);
            let bite = ControlInput { gear: 1, throttle: 1.0, clutch: 0.23,
                                      ..ControlInput::default() };
            let available = torque_at_rpm(&p.engine.torque_curve, rev.engine_rpm);
            let rpm_free = pt.engine_omega;
            let pull = step_powertrain(&p, &d, &mut pt, &bite, &[0.0; 4], 0.0, None, dt, 1.0);
            let engine = (pt.engine_omega - rpm_free) * p.engine.inertia / dt;
            let wheels = pull.wheel_torque.iter().sum::<f64>()
                / (pt.total_ratio(&p) * p.drivetrain.driveline_efficiency);
            assert!(wheels > 0.0 && pull.engine_rpm >= rev.engine_rpm);
            assert!((available - engine - wheels).abs() < 1e-8);
            assert_eq!(pt.launch_inertia(&p, d.driven_count, 0.0), 0.0);
            let spin = 1.1 * pt.engine_omega / pt.total_ratio(&p);
            step_powertrain(&p, &d, &mut pt, &bite, &[spin; 4], 0.0, None, dt, 1.0);
            assert_eq!(pt.launch, Launch::Coupled);
            step_powertrain(&p, &d, &mut pt, &bite, &[0.0; 4], 0.0, None, dt, 1.0);
            assert_eq!(pt.launch, Launch::Coupled);
        }
    }

    #[test]
    #[cfg(feature = "serde")]
    fn reflected_load_is_shared_only_until_first_upshift() {
        let p = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        )).unwrap();
        let d = Derived::new(&p);
        let mut pt = Powertrain::new(p.engine.idle_rpm);
        pt.gear = 1;
        let load = |pt: &Powertrain, clutch| pt.launch_inertia(&p, d.driven_count, clutch);
        assert_eq!(load(&pt, 0.0), 0.0);
        pt.launch = Launch::Coupled;
        assert_eq!(load(&pt, 1.0), 0.0);
        assert!(load(&pt, 0.0) > 0.0);
        assert_eq!(load(&pt, 0.5), load(&pt, 0.0) * 0.5);
        for gear in [2, 1] {
            let input = ControlInput { gear, ..ControlInput::default() };
            step_powertrain(&p, &d, &mut pt, &input, &[0.0; 4], 0.0, None, 0.01, 1.0);
            assert_eq!(load(&pt, 0.0), 0.0);
        }
    }

    #[test]
    #[cfg(feature = "serde")]
    fn speed_limiter_hysteresis_and_reverse() {
        let base = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        )).unwrap();
        let input = ControlInput { gear: 1, throttle: 1.0, clutch: 0.0, ..ControlInput::default() };
        let torque_sum = |p: &VehicleParams, pt: &mut Powertrain, speed: f64| {
            let d = Derived::new(p);
            step_powertrain(p, &d, pt, &input, &[0.0; 4], speed, None, 0.01, 1.0)
                .wheel_torque.iter().sum::<f64>()
        };

        // No limiter fitted: high forward speed never activates the cut.
        let mut pt = Powertrain::new(base.engine.idle_rpm);
        pt.gear = 1;
        assert!(!pt.speed_limiter_active);
        assert!(torque_sum(&base, &mut pt, 200.0) > 0.0);
        assert!(!pt.speed_limiter_active);

        // Fitted limiter (155 mph): cuts at the limit, holds through the
        // 2 km/h hysteresis band, releases below it. Reverse never cuts.
        let limiter = 155.0 * 1609.344 / 3600.0;
        let mut p = base.clone();
        p.engine.speed_limiter_mps = Some(limiter);
        let mut pt = Powertrain::new(p.engine.idle_rpm);
        pt.gear = 1;
        assert_eq!(torque_sum(&p, &mut pt, -10.0) > 0.0, true);
        assert!(!pt.speed_limiter_active);
        assert_eq!(torque_sum(&p, &mut pt, limiter), 0.0);
        assert!(pt.speed_limiter_active);
        assert_eq!(torque_sum(&p, &mut pt, limiter - 0.3), 0.0);
        assert!(pt.speed_limiter_active);
        assert!(torque_sum(&p, &mut pt, limiter - 1.0) > 0.0);
        assert!(!pt.speed_limiter_active);
    }

    #[test]
    fn empty_curve_is_zero() {
        assert_eq!(torque_at_rpm(&[], 3000.0), 0.0);
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
