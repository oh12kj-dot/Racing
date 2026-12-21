//! One stationary release, not a recovery aid.  The normal traction estimate
//! assumes the peak of the engine map can reach the road at any shaft speed.
//! At the bite point both engine torque and clutch transmission are lower.
use sim_math::{lerp, smoothstep, DetMath};
use sim_vehicle::{powertrain::torque_at_rpm, VehicleParams, VehicleState, WheelIndex};

pub(super) struct StandingStart {
    torque: Vec<[f64; 2]>,
    peak_rpm: f64,
    slip_peak: f64,
    rear_radius: f64,
    gain: f64,
}

impl StandingStart {
    pub(super) fn new(p: &VehicleParams) -> Option<Self> {
        // Production Formula only. ROAD and every GT3 variant must keep the
        // installed controller and launch model unchanged.
        if p.name != "AX-26" {
            return None;
        }
        let torque = &p.engine.torque_curve;
        let peak_rpm = torque.iter().max_by(|a, b| a[1].total_cmp(&b[1]))?[0];
        Some(Self {
            torque: torque.clone(),
            peak_rpm,
            slip_peak: (std::f64::consts::FRAC_PI_2 / p.tyre.cx).dtan() / p.tyre.bx,
            rear_radius: p.tyre.rear.radius,
            gain: 1.0,
        })
    }

    // True only while this is a normal first-gear launch. Once a moving
    // start, handover or abort has been observed it cannot be rearmed.
    pub(super) fn sample(
        &mut self,
        vehicle: &VehicleState,
        elapsed: u64,
        demand: f64,
        peak: f64,
    ) -> bool {
        let [left, right] =
            [WheelIndex::RearLeft, WheelIndex::RearRight].map(|i| &vehicle.wheels[i as usize]);
        let v = vehicle.forward_speed();
        let rpm = vehicle.engine_rpm;
        if (elapsed == 0 && v.abs() > 0.2)
            || v < -0.2
            || elapsed as f64 * crate::SIM_DT > 5.0
            || (rpm >= self.peak_rpm
                && v > 0.0
                && left.spin.max(right.spin) * self.rear_radius < 1.10 * v)
            || demand <= v
        {
            return false;
        }
        // The tyre's relaxed slip can lag a fast-spinning wheel; check both.
        let slip = left
            .slip_ratio
            .max(right.slip_ratio)
            .max((left.spin.max(right.spin) * self.rear_radius - v) / v.max(3.0));
        let margin = (1.0 - smoothstep(0.45, 0.95, slip / self.slip_peak))
            * smoothstep(2.0, 8.0, demand - v)
            * (1.0 - smoothstep(0.75, 1.0, rpm / self.peak_rpm));
        // Estimate coupling with the clutch law below. Using current, not
        // delayed, speed avoids overcompensating during pedal take-up.
        let engagement =
            1.0 - super::LAUNCH_CLUTCH_BITE * (1.0 - (v / super::LAUNCH_SPEED_MS).clamp(0.0, 1.0));
        let delivered = torque_at_rpm(&self.torque, rpm) * engagement;
        // Fall back to (or below) the original cap as the tyre saturates.
        // This only changes the throttle ceiling before pedal rate limiting.
        self.gain = lerp(1.0, peak / delivered.max(1.0), margin)
            * (1.0 - 0.55 * smoothstep(0.62, 1.22, slip / self.slip_peak));
        true
    }

    pub(super) fn cap(&self, old: f64) -> f64 {
        (old * self.gain).min(1.0)
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;
    use crate::{Controller, DriverModel};
    use sim_math::Vec3;
    use sim_vehicle::Vehicle;

    fn fixture() -> (Controller, VehicleState) {
        let p = VehicleParams::from_json_str(include_str!(
            "../../../../assets/vehicles/formula_x.spec.json"
        ))
        .unwrap();
        let c = Controller::new(&DriverModel::balanced(), &p);
        let v = Vehicle::new(p, Vec3::ZERO, 0.0).unwrap();
        (c, v.state().clone())
    }

    #[test]
    fn old_traction_is_default_and_road_and_prototype_do_not_arm() {
        let (c, _) = fixture();
        assert_eq!(c.standing_start.unwrap().cap(0.31), 0.31);
        for spec in [
            include_str!("../../../../assets/vehicles/road_supra.spec.json"),
            include_str!("../../../../assets/vehicles/gt_proto_a.spec.json"),
        ] {
            let p = VehicleParams::from_json_str(spec).unwrap();
            assert!(StandingStart::new(&p).is_none());
        }
    }

    #[test]
    fn release_adds_demand_only_where_grip_exists_and_backs_off_spin() {
        let (mut c, mut v) = fixture();
        c.sample_release(&v, Some(0), 60.);
        let cap = c.standing_start.as_ref().unwrap().cap(0.36);
        assert!(cap > 0.36 && cap <= 1.0);
        c.sample_release(&v, Some(1), 1.);
        assert_eq!(c.standing_start.as_ref().unwrap().cap(0.36), 0.36);
        v.wheels[WheelIndex::RearRight as usize].spin = 55.;
        c.sample_release(&v, Some(2), 60.);
        assert!(c.standing_start.as_ref().unwrap().cap(0.36) < 0.36);
        v.wheels[WheelIndex::RearRight as usize].spin = 0.;
        v.wheels[WheelIndex::RearLeft as usize].slip_ratio = 0.28;
        c.sample_release(&v, Some(3), 60.);
        assert!(c.standing_start.as_ref().unwrap().cap(0.36) < 0.36);
    }

    #[test]
    fn moving_grid_lift_gear_change_and_expiration_never_rearm() {
        for event in 0..6 {
            let (mut c, mut v) = fixture();
            match event {
                0 => {
                    v.velocity = v.forward() * 22.;
                    c.sample_release(&v, Some(0), 60.);
                }
                1 => c.sample_release(&v, None, 60.),
                2 => {
                    c.current_gear = 2;
                    c.sample_release(&v, Some(45), 60.);
                }
                3 => c.sample_release(&v, Some(301), 60.),
                4 => c.sample_release(&v, Some(60), 0.),
                _ => {
                    v.velocity = v.forward() * (-1.);
                    c.sample_release(&v, Some(4), 60.);
                }
            }
            assert!(c.standing_start.is_none(), "{event}");
            c.current_gear = 1;
            v.velocity = Vec3::ZERO;
            c.sample_release(&v, Some(0), 60.);
            assert!(c.standing_start.is_none());
        }
    }
}
