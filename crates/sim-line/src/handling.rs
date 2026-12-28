//! The steady handling of one car (`docs/overtaking-v3-s2.md`): the road-wheel steer beyond
//! `L kappa` and the body sideslip a steady turn needs, by speed and lateral acceleration, measured
//! by driving the real [`Vehicle`] in steady circles. No randomness, no global state: the same
//! parameters give the same bits everywhere.

use crate::PerformanceEnvelope;
use sim_math::{DetMath, Vec3};
use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleParams, PHYSICS_DT};

/// Speeds of the table [m/s].
const V_GRID: [f64; 6] = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0];
/// Lateral accelerations as a share of the envelope's limit.
const FRACTIONS: [f64; 9] = [0.15, 0.30, 0.50, 0.65, 0.75, 0.82, 0.87, 0.91, 0.94];
/// Seconds of one steady run, of its ramp and of its averaged end.
const RUN_S: f64 = 14.0;
const RAMP_S: f64 = 4.0;
const MEAN_S: f64 = 4.0;
/// A run ends when the sideslip passes this [rad] (the car is sliding).
const SLIDE_RAD: f64 = 0.4;

#[derive(Clone, Copy, Debug)]
struct Point {
    a: f64,
    us: f64,
    beta: f64,
}

/// Steady steer and sideslip by `(v, a_lat)` (signed by the turn).
#[derive(Clone, Debug)]
pub struct HandlingMap {
    rows: Vec<(f64, Vec<Point>)>,
}

impl HandlingMap {
    /// Measures the map of `params` on flat asphalt (`PHYSICS_DT` steps, no randomness).
    pub fn measure(params: &VehicleParams) -> HandlingMap {
        let env = PerformanceEnvelope::from_params(params);
        let mut rows = Vec::with_capacity(V_GRID.len());
        for &v in &V_GRID {
            let limit = env.max_lat_accel(v, 0.0, 1.0, 1.0);
            let mut pts: Vec<Point> = Vec::new();
            for &f in &FRACTIONS {
                match steady(params, v, f * limit) {
                    // a demand the car does not follow is the end of its linear range
                    Some(p)
                        if (p.a - f * limit).abs() < 0.05 * f * limit
                            && pts.last().is_none_or(|q| p.a > q.a) =>
                    {
                        pts.push(p)
                    }
                    _ => break,
                }
            }
            if pts.is_empty() {
                pts.push(Point {
                    a: 1.0,
                    us: 0.0,
                    beta: 0.0,
                });
            }
            rows.push((v, pts));
        }
        HandlingMap { rows }
    }

    /// Steer beyond `L kappa` [rad] for a turn of lateral acceleration `a = v^2 |kappa|`.
    pub fn steer_beyond(&self, v: f64, a: f64) -> f64 {
        self.at(v, a, |p| p.us)
    }

    /// Steady body sideslip [rad] (the nose toward the inside of the turn).
    pub fn sideslip(&self, v: f64, a: f64) -> f64 {
        self.at(v, a, |p| p.beta)
    }

    /// Number of measured points of each speed row (telemetry).
    pub fn points(&self) -> Vec<usize> {
        self.rows.iter().map(|r| r.1.len()).collect()
    }

    fn at(&self, v: f64, a: f64, f: fn(&Point) -> f64) -> f64 {
        let v = v.clamp(V_GRID[0], V_GRID[V_GRID.len() - 1]);
        let i = self
            .rows
            .iter()
            .rposition(|r| r.0 <= v)
            .unwrap_or(0)
            .min(self.rows.len() - 2);
        let w = (v - self.rows[i].0) / (self.rows[i + 1].0 - self.rows[i].0);
        (1.0 - w) * row(&self.rows[i].1, a, f) + w * row(&self.rows[i + 1].1, a, f)
    }
}

/// Linear interpolation through the origin; beyond the last point its slope, at most 1.5 m/s^2.
fn row(p: &[Point], a: f64, f: fn(&Point) -> f64) -> f64 {
    if a <= p[0].a || p.len() == 1 {
        return f(&p[0]) * a.min(p[0].a) / p[0].a;
    }
    for w in p.windows(2) {
        if a <= w[1].a {
            return f(&w[0]) + (f(&w[1]) - f(&w[0])) * (a - w[0].a) / (w[1].a - w[0].a);
        }
    }
    let (x, y) = (&p[p.len() - 2], &p[p.len() - 1]);
    f(y) + (f(y) - f(x)) / (y.a - x.a) * (a - y.a).min(1.5)
}

/// One steady circle: the mean of `(a, us, beta)` over the end of the run, or `None` when the car
/// slides or slows.
fn steady(params: &VehicleParams, vt: f64, a_goal: f64) -> Option<Point> {
    let wb = params.dimensions.wheelbase;
    let mut car = Vehicle::new_with_velocity(
        params.clone(),
        Vec3::new(0.0, params.mass.cg_height, 0.0),
        0.0,
        Vec3::new(vt, 0.0, 0.0),
    )
    .ok()?;
    let g = FlatGround::asphalt(0.0);
    let gear: i8 = if vt < 24.0 { 3 } else { 4 };
    let n = (RUN_S / PHYSICS_DT) as usize;
    let from = ((RUN_S - MEAN_S) / PHYSICS_DT) as usize;
    let (mut thr, mut integ) = (0.15f64, 0.0f64);
    let (mut a_sum, mut us_sum, mut b_sum, mut k) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let s = car.state();
        let speed = s.velocity.length();
        let body = s.orientation.inverse().rotate_vec3(s.velocity);
        if body.z.datan2(body.x).abs() > SLIDE_RAD || speed < 0.8 * vt {
            return None;
        }
        let r = s.angular_velocity.y;
        let a_d = a_goal * ((i as f64 * PHYSICS_DT) / RAMP_S).min(1.0);
        let e = a_d / vt - r;
        integ = (integ + e * 0.6 * PHYSICS_DT).clamp(-0.25, 0.25);
        let steer = -(0.25 * e + integ + a_d / vt * 0.06).clamp(-0.6, 0.6);
        thr = (thr + (vt - speed) * 1.5 * PHYSICS_DT).clamp(0.0, 1.0);
        car.step(
            &ControlInput {
                steer,
                throttle: thr,
                gear,
                ..Default::default()
            },
            &g,
            &[],
            PHYSICS_DT,
        );
        if i >= from {
            let s = car.state();
            let (v, r) = (s.velocity.length(), s.angular_velocity.y.abs());
            let body = s.orientation.inverse().rotate_vec3(s.velocity);
            a_sum += v * r;
            us_sum += 0.5 * (s.wheels[0].steer_angle + s.wheels[1].steer_angle).abs() - wb * r / v;
            b_sum += body.z.datan2(body.x) * s.angular_velocity.y.signum();
            k += 1.0;
        }
    }
    Some(Point {
        a: a_sum / k,
        us: us_sum / k,
        beta: b_sum / k,
    })
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;

    fn params() -> VehicleParams {
        let mut p = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .expect("spec loads");
        p.tyre.combined_slip = sim_vehicle::CombinedSlip::Similarity;
        p
    }

    /// S2 row 2: the table against a direct measurement at points not in the grid, and the bits.
    #[test]
    fn the_table_holds_between_its_points_and_is_deterministic() {
        let p = params();
        let env = PerformanceEnvelope::from_params(&p);
        let m = HandlingMap::measure(&p);
        for (v, f) in [(35.0, 0.6), (25.0, 0.85)] {
            let q = steady(&p, v, f * env.max_lat_accel(v, 0.0, 1.0, 1.0)).expect("steady");
            let (us, b) = (m.steer_beyond(v, q.a), m.sideslip(v, q.a));
            assert!((us - q.us).abs() < 0.003, "us {us} {}", q.us);
            assert!(
                (b - q.beta).abs() < 0.05 * q.beta.abs(),
                "beta {b} {}",
                q.beta
            );
        }
        let n = HandlingMap::measure(&p);
        for (a, b) in m.rows.iter().zip(&n.rows) {
            for (x, y) in a.1.iter().zip(&b.1) {
                assert_eq!(
                    (x.a.to_bits(), x.us.to_bits(), x.beta.to_bits()),
                    (y.a.to_bits(), y.us.to_bits(), y.beta.to_bits())
                );
            }
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
