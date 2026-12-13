//! Paired launch: test a proposed path and the vehicles around it on one clock.
use crate::{perception::PerceivedCar, traffic_gate::projected_half_extents};

const STEP: f64 = 0.10;
const STEPS: usize = 15;
const HORIZON: f64 = STEP * STEPS as f64;
const PAD: f64 = 0.30;

#[derive(Clone, Copy, Debug)]
struct Pose {
    t: f64,
    length: f64,
    width: f64,
}

pub(crate) struct Sweep {
    speed: f64,
    poses: [Pose; STEPS + 1],
}

// Intersect an axis' linear passage through the slab with the portion of
// the current segment during which the other axis overlaps.
fn clip(a: f64, b: f64, radius: f64, enter: &mut f64, leave: &mut f64) -> bool {
    let delta = b - a;
    if delta.abs() < 1e-8 {
        return a.abs() <= radius;
    }
    let t0 = (-radius - a) / delta;
    let t1 = (radius - a) / delta;
    *enter = enter.max(t0.min(t1));
    *leave = leave.min(t0.max(t1));
    *enter <= *leave
}

impl Sweep {
    pub(crate) fn new(
        speed: f64,
        half_length: f64,
        half_width: f64,
        mut path: impl FnMut(f64) -> (f64, f64),
    ) -> Self {
        let poses = std::array::from_fn(|k| {
            let (t, yaw) = path(k as f64 * STEP * speed);
            let (length, width) = projected_half_extents(half_length, half_width, yaw);
            Pose { t, length, width }
        });
        Self { speed, poses }
    }

    pub(crate) fn conflict(&self, c: &PerceivedCar, decel: f64) -> Option<f64> {
        let (length, width) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
        // No assumed braking by a fast car arriving from the rear.
        let braking = if c.ds > 0.0 {
            decel.clamp(0.0, c.s_dot.max(0.0) / HORIZON)
        } else {
            0.0
        };
        let dv = c.s_dot - self.speed;
        let mut x = c.ds;
        let mut y = c.t - self.poses[0].t;
        for k in 1..=STEPS {
            let (a, b) = (self.poses[k - 1], self.poses[k]);
            let time = k as f64 * STEP;
            let xx = c.ds + time * (dv - 0.5 * braking * time);
            let yy = c.t + c.t_dot * time - b.t;
            // Body margin and uncertain acceleration grow with prediction time.
            let rx = length + a.length.max(b.length) + PAD + time * time;
            let ry = width + a.width.max(b.width) + PAD + 0.4 * time * time;
            let (mut enter, mut leave) = (0.0, 1.0);
            if clip(x, xx, rx, &mut enter, &mut leave) && clip(y, yy, ry, &mut enter, &mut leave) {
                return Some(time - STEP + enter * STEP);
            }
            (x, y) = (xx, yy);
        }
        None
    }

    pub(crate) fn permits_lift(
        &self,
        fresh: bool,
        lead: u32,
        cars: impl Iterator<Item = PerceivedCar>,
        decel: impl Fn(u32) -> f64,
    ) -> bool {
        if !fresh {
            return false;
        }
        let mut opening = false;
        for c in cars {
            let braking = decel(c.id);
            if self.conflict(&c, braking).is_some() {
                return false;
            }
            if c.id == lead {
                let (l, w) = projected_half_extents(c.half_length, c.half_width, c.yaw_rel);
                let ego = self.poses[0];
                opening = c.ds > l + ego.length
                    && c.s_dot >= self.speed
                    && (c.t - ego.t).abs() > w + ego.width + PAD
                    && braking < crate::predictive::OWN_BRAKING_DECEL_MPS2;
            }
        }
        opening
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(ds: f64, t: f64, speed: f64, drift: f64) -> PerceivedCar {
        PerceivedCar {
            id: 5,
            ds,
            t,
            s_dot: speed,
            t_dot: drift,
            yaw_rel: 0.,
            half_length: 2.5,
            half_width: 1.0,
        }
    }

    #[test]
    fn reflected_parallel_pair_needs_no_brake_but_crossing_or_braking_is_not_waived() {
        for side in [1., -1.] {
            let q = Sweep::new(43., 2.5, 1., |_| (-2.5 * side, 0.));
            let open = car(7.9, 2.6 * side, 47., -side);
            assert!(q.permits_lift(true, 5, [open].into_iter(), |_| 0.));
            assert!(!q.permits_lift(false, 5, [open].into_iter(), |_| 0.));
            assert!(!q.permits_lift(true, 5, [open].into_iter(), |_| 10.));
            let cross = car(7.9, 2.6 * side, 39., -3. * side);
            assert!(q.conflict(&cross, 0.).is_some());
            let overlap = car(3., -1.4 * side, 45., 0.);
            assert_eq!(q.conflict(&overlap, 0.), Some(0.));
            let third = PerceivedCar { id: 6, ..overlap };
            assert!(!q.permits_lift(true, 5, [open, third].into_iter(), |_| 0.));
        }
    }

    #[test]
    fn reflected_rear_arrival_depends_on_where_both_bodies_will_be() {
        for side in [1., -1.] {
            let q = Sweep::new(31., 2.5, 1., |ds| (side * (-3. + ds * 0.04), 0.04 * side));
            let rear = car(-13., 0.4 * side, 49., 0.);
            let first = q.conflict(&rear, 0.).unwrap();
            assert!(first > 0.2 && first < 1.);
            let other = car(-13., 4. * side, 49., 0.);
            assert_eq!(q.conflict(&other, 0.), None);
            let slow = car(-13., 0.4 * side, 28., 0.);
            assert_eq!(q.conflict(&slow, 0.), None);
            let lead = car(10., -1.5 * side, 31., 0.);
            assert_eq!(q.conflict(&lead, 0.), None);
            assert!(q.conflict(&lead, 10.).is_some());
        }
    }

    #[test]
    fn overlap_must_occur_at_the_same_time_even_inside_a_sample() {
        let q = Sweep::new(42., 2.5, 1., |_| (0., 0.));
        let simultaneous = car(-5.45, 2.15, 52., 4.);
        let staggered = car(-6.25, 2.15, 52., 4.);
        let t = q.conflict(&simultaneous, 0.).unwrap();
        assert!(t > 0.0 && t < STEP);
        assert_eq!(q.conflict(&staggered, 0.), None);
    }
}
