//! 空力。抗力とダウンフォース。
//!
//! **ダウンフォースは圧力中心に作用させる。** 重心にまとめて作用させると
//! 空力によるピッチ変化が消えてしまう（`docs/phase-1b-vehicle.md` 空力）。

use crate::params::AeroParams;
use crate::AIR_DENSITY;
use sim_math::{Quat, Vec3};

/// 前車のウェイク（スリップストリーム / ダーティエア）が空力係数に与える乗数
/// （TASK-4-6）。`NEUTRAL` は無風扱い。
///
/// 中立値でのビット等価性: `aero_loads` は `p.cd`/`p.cl_front`/`p.cl_rear` の
/// 直後に `* wake.<mult>` を字句的に挿入するだけで、Rust の `*` は左結合なので
/// `((q*cd)*1.0)*A ≡ (q*cd)*A`（IEEE754 の乗算単位元・fast-math 非使用）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AeroWake {
    /// 抗力係数への乗数（スリップストリーム）。
    pub cd_mult: f64,
    /// 前輪ダウンフォース係数への乗数（ダーティエア）。
    pub cl_front_mult: f64,
    /// 後輪ダウンフォース係数への乗数（ダーティエア）。
    pub cl_rear_mult: f64,
}

impl AeroWake {
    /// 無風（ウェイクの影響なし）。
    pub const NEUTRAL: AeroWake = AeroWake {
        cd_mult: 1.0,
        cl_front_mult: 1.0,
        cl_rear_mult: 1.0,
    };
}

/// 空力の合力とモーメント（ワールド座標、重心まわり）。
pub(crate) struct AeroLoads {
    /// 合力 [N]。
    pub force: Vec3,
    /// 重心まわりのモーメント [Nm]。
    pub torque: Vec3,
    /// 総ダウンフォース [N]。テレメトリと T-VEH-09 用。
    pub downforce: f64,
}

/// 動圧 `q = 0.5 * rho * v^2` [Pa]。
pub fn dynamic_pressure(speed: f64) -> f64 {
    0.5 * AIR_DENSITY * speed * speed
}

/// 空力荷重を計算する。
pub(crate) fn aero_loads(
    p: &AeroParams,
    orientation: Quat,
    velocity: Vec3,
    wake: AeroWake,
) -> AeroLoads {
    let speed = velocity.length();
    let q = dynamic_pressure(speed);

    let drag_magnitude = q * p.cd * wake.cd_mult * p.frontal_area;
    let drag = match velocity.try_normalize() {
        Some(dir) => dir * (-drag_magnitude),
        None => Vec3::ZERO,
    };

    // ダウンフォースは車体の下方向へ。圧力中心に作用させることでピッチにも効く。
    let down = orientation * Vec3::new(0.0, -1.0, 0.0);
    let df_front = q * p.cl_front * wake.cl_front_mult * p.frontal_area;
    let df_rear = q * p.cl_rear * wake.cl_rear_mult * p.frontal_area;

    let arm_front = orientation * Vec3::new(p.cop_front_x, 0.0, 0.0);
    let arm_rear = orientation * Vec3::new(p.cop_rear_x, 0.0, 0.0);
    let force_front = down * df_front;
    let force_rear = down * df_rear;

    AeroLoads {
        force: drag + force_front + force_rear,
        // 抗力は重心に作用させる（モーメント寄与なし）。
        torque: arm_front.cross(force_front) + arm_rear.cross(force_rear),
        downforce: df_front + df_rear,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> AeroParams {
        AeroParams {
            frontal_area: 1.95,
            cd: 0.62,
            cl_front: 1.05,
            cl_rear: 1.55,
            cop_front_x: 1.20,
            cop_rear_x: -1.35,
        }
    }

    #[test]
    fn downforce_scales_with_speed_squared() {
        let p = params();
        let a = aero_loads(
            &p,
            Quat::IDENTITY,
            Vec3::new(20.0, 0.0, 0.0),
            AeroWake::NEUTRAL,
        );
        let b = aero_loads(
            &p,
            Quat::IDENTITY,
            Vec3::new(40.0, 0.0, 0.0),
            AeroWake::NEUTRAL,
        );
        assert!((b.downforce / a.downforce - 4.0).abs() < 1.0e-9);
    }

    #[test]
    fn drag_opposes_velocity() {
        let p = params();
        let a = aero_loads(
            &p,
            Quat::IDENTITY,
            Vec3::new(30.0, 0.0, 0.0),
            AeroWake::NEUTRAL,
        );
        assert!(a.force.x < 0.0);
        assert!(a.force.y < 0.0);
    }

    #[test]
    fn zero_speed_produces_no_load() {
        let p = params();
        let a = aero_loads(&p, Quat::IDENTITY, Vec3::ZERO, AeroWake::NEUTRAL);
        assert_eq!(a.force, Vec3::ZERO);
        assert_eq!(a.downforce, 0.0);
    }

    /// TASK-4-6 参照実装（`wake` 引数導入前の `aero_loads` 本体をそのまま複製）。
    /// `wake` を追加しない古い演算列と比較するためだけに存在する。
    fn aero_loads_reference(p: &AeroParams, orientation: Quat, velocity: Vec3) -> AeroLoads {
        let speed = velocity.length();
        let q = dynamic_pressure(speed);

        let drag_magnitude = q * p.cd * p.frontal_area;
        let drag = match velocity.try_normalize() {
            Some(dir) => dir * (-drag_magnitude),
            None => Vec3::ZERO,
        };

        let down = orientation * Vec3::new(0.0, -1.0, 0.0);
        let df_front = q * p.cl_front * p.frontal_area;
        let df_rear = q * p.cl_rear * p.frontal_area;

        let arm_front = orientation * Vec3::new(p.cop_front_x, 0.0, 0.0);
        let arm_rear = orientation * Vec3::new(p.cop_rear_x, 0.0, 0.0);
        let force_front = down * df_front;
        let force_rear = down * df_rear;

        AeroLoads {
            force: drag + force_front + force_rear,
            torque: arm_front.cross(force_front) + arm_rear.cross(force_rear),
            downforce: df_front + df_rear,
        }
    }

    fn assert_bits_eq(a: &AeroLoads, b: &AeroLoads, label: &str) {
        assert_eq!(a.force.x.to_bits(), b.force.x.to_bits(), "{label}: force.x");
        assert_eq!(a.force.y.to_bits(), b.force.y.to_bits(), "{label}: force.y");
        assert_eq!(a.force.z.to_bits(), b.force.z.to_bits(), "{label}: force.z");
        assert_eq!(
            a.torque.x.to_bits(),
            b.torque.x.to_bits(),
            "{label}: torque.x"
        );
        assert_eq!(
            a.torque.y.to_bits(),
            b.torque.y.to_bits(),
            "{label}: torque.y"
        );
        assert_eq!(
            a.torque.z.to_bits(),
            b.torque.z.to_bits(),
            "{label}: torque.z"
        );
        assert_eq!(
            a.downforce.to_bits(),
            b.downforce.to_bits(),
            "{label}: downforce"
        );
    }

    /// U1 — 中立値でのビット等価性（TASK-4-6）。
    #[test]
    fn t_veh_u1_neutral_wake_is_bit_identical_to_reference() {
        let p = params();
        let orientations = [
            Quat::IDENTITY,
            Quat::from_axis_angle(Vec3::Y, 0.7),
            // ピッチ/ロールの小角複合（Y 軸・X 軸・Z 軸の合成回転）。
            Quat::from_axis_angle(Vec3::Y, 0.7)
                * Quat::from_axis_angle(Vec3::X, 0.05)
                * Quat::from_axis_angle(Vec3::Z, 0.03),
        ];
        let speeds = [0.0, 0.5, 13.7, 42.0, 88.8];
        let directions = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.6, 0.0, 0.8)];

        for &orientation in &orientations {
            for &speed in &speeds {
                for &dir in &directions {
                    let velocity = dir.try_normalize().unwrap_or(Vec3::X) * speed;
                    let reference = aero_loads_reference(&p, orientation, velocity);
                    let neutral = aero_loads(&p, orientation, velocity, AeroWake::NEUTRAL);
                    assert_bits_eq(
                        &reference,
                        &neutral,
                        &format!("orientation={orientation:?} speed={speed} dir={dir:?}"),
                    );
                }
            }
        }
    }

    /// U2 — 各ウェイク乗数が独立に抗力・前後ダウンフォース・トルクへ正しく効く
    /// （TASK-4-6）。`wake.<mult>` で 1 系統だけ動かした結果が、同じ効果を
    /// `AeroParams` 側を直接スケールして得た参照値（力・トルクとも）と
    /// 一致することを確認する——引数の取り違え（front/rear の入れ替わり等）も
    /// 検出できる粒度。
    #[test]
    fn t_veh_u2_wake_multipliers_scale_forces_and_moments() {
        let p = params();
        let velocity = Vec3::new(40.0, 0.0, 0.0);
        let orientation = Quat::from_axis_angle(Vec3::Y, 0.3); // 非自明な姿勢でトルクも検証。

        let rel_err =
            |actual: f64, expected: f64| (actual - expected).abs() / expected.abs().max(1e-9);

        for &m in &[0.85_f64, 0.9, 0.8] {
            // cd_mult だけ動かす: `AeroParams.cd` を直接 m 倍した参照値と一致するはず。
            let mut p_cd = p;
            p_cd.cd *= m;
            let reference = aero_loads_reference(&p_cd, orientation, velocity);
            let wake_cd = AeroWake {
                cd_mult: m,
                cl_front_mult: 1.0,
                cl_rear_mult: 1.0,
            };
            let scaled = aero_loads(&p, orientation, velocity, wake_cd);
            assert!(
                rel_err(scaled.force.x, reference.force.x) < 1e-12,
                "cd_mult={m}: force.x"
            );
            assert!(
                rel_err(scaled.downforce, reference.downforce) < 1e-12,
                "cd_mult={m}: downforce"
            );

            // cl_front_mult だけ動かす。
            let mut p_front = p;
            p_front.cl_front *= m;
            let reference = aero_loads_reference(&p_front, orientation, velocity);
            let wake_front = AeroWake {
                cd_mult: 1.0,
                cl_front_mult: m,
                cl_rear_mult: 1.0,
            };
            let scaled = aero_loads(&p, orientation, velocity, wake_front);
            assert!(
                rel_err(scaled.downforce, reference.downforce) < 1e-12,
                "cl_front_mult={m}: downforce"
            );
            assert!(
                rel_err(scaled.torque.z, reference.torque.z) < 1e-12,
                "cl_front_mult={m}: torque.z"
            );

            // cl_rear_mult だけ動かす。
            let mut p_rear = p;
            p_rear.cl_rear *= m;
            let reference = aero_loads_reference(&p_rear, orientation, velocity);
            let wake_rear = AeroWake {
                cd_mult: 1.0,
                cl_front_mult: 1.0,
                cl_rear_mult: m,
            };
            let scaled = aero_loads(&p, orientation, velocity, wake_rear);
            assert!(
                rel_err(scaled.downforce, reference.downforce) < 1e-12,
                "cl_rear_mult={m}: downforce"
            );
            assert!(
                rel_err(scaled.torque.z, reference.torque.z) < 1e-12,
                "cl_rear_mult={m}: torque.z"
            );
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
