//! Read-only swept car/wall queries. No vehicle state or world tick is changed.

use super::venue::BarrierStrip;
use sim_math::Vec3;

/// An upright, yaw-oriented collision box translated over one physics step.
/// The heading is held fixed; this first version does not sweep rotation.
#[derive(Clone, Copy, Debug)]
pub struct BodySweep {
    /// Start of sweep, measured at the center of the collision box.
    pub start: Vec3,
    /// End of sweep.
    pub end: Vec3,
    /// Unit heading in XZ (Y is ignored).
    pub heading: Vec3,
    /// Half of the vehicle length in metres.
    pub half_length: f64,
    /// Half of the vehicle width in metres.
    pub half_width: f64,
    /// Half of the vehicle collision height in metres.
    pub half_height: f64,
}

/// Earliest collision with a baked face.
#[derive(Clone, Copy, Debug)]
pub struct BarrierHit<'a> {
    /// Fraction of the input translation, from 0 to 1.
    pub fraction: f64,
    /// Wall identifier from the source file.
    pub barrier_id: &'a str,
    /// Face index along the wall strip, in start-to-end order.
    pub segment: usize,
    /// Horizontal normal pointing toward the track.
    pub inward: Vec3,
}

fn vec(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

fn projected_overlap_time(
    origin: f64,
    speed: f64,
    wall_min: f64,
    wall_max: f64,
    radius: f64,
) -> Option<(f64, f64)> {
    let lo = wall_min - radius;
    let hi = wall_max + radius;
    if speed.abs() < 1e-12 {
        return (lo <= origin && origin <= hi).then_some((0.0, 1.0));
    }
    let a = (lo - origin) / speed;
    let b = (hi - origin) / speed;
    Some((a.min(b), a.max(b)))
}

impl BodySweep {
    /// Return the earliest face hit, including initial overlap; do not resolve it.
    /// Uses continuous SAT in XZ and a conservative vertical bound over each face.
    /// Heading is fixed within a sweep; ties use the authored strip/segment order.
    pub fn first_hit(self, strips: &[BarrierStrip]) -> Option<BarrierHit<'_>> {
        if !self.start.is_finite()
            || !self.end.is_finite()
            || !self.heading.is_finite()
            || ![self.half_length, self.half_width, self.half_height]
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
        {
            return None;
        }
        let heading = Vec3::new(self.heading.x, 0.0, self.heading.z).try_normalize()?;
        let right = Vec3::new(-heading.z, 0.0, heading.x);
        let delta = self.end - self.start;
        let mut nearest: Option<BarrierHit<'_>> = None;
        for strip in strips {
            for (index, p) in strip.stations.windows(2).enumerate() {
                let a = vec(p[0].bottom);
                let b = vec(p[1].bottom);
                let ab = b - a;
                let Some(mut normal) = Vec3::new(-ab.z, 0.0, ab.x).try_normalize() else {
                    continue;
                };
                if normal.dot(vec(p[0].inward)) < 0.0 {
                    normal = -normal;
                }
                let vertices = [a, b, vec(p[0].top), vec(p[1].top)];
                let mut enter: f64 = 0.0;
                let mut exit: f64 = 1.0;
                for axis in [heading, right, normal, Vec3::Y] {
                    // Work relative to one wall vertex, rather than absolute global coordinates.
                    let mut wall_min: f64 = 0.0;
                    let mut wall_max: f64 = 0.0;
                    for v in vertices.iter().skip(1) {
                        let value = (*v - a).dot(axis);
                        wall_min = wall_min.min(value);
                        wall_max = wall_max.max(value);
                    }
                    let radius = self.half_length * heading.dot(axis).abs()
                        + self.half_width * right.dot(axis).abs()
                        + self.half_height * axis.y.abs();
                    let Some((lo, hi)) = projected_overlap_time(
                        (self.start - a).dot(axis),
                        delta.dot(axis),
                        wall_min,
                        wall_max,
                        radius,
                    ) else {
                        enter = 1.0;
                        exit = 0.0;
                        break;
                    };
                    enter = enter.max(lo);
                    exit = exit.min(hi);
                    if enter > exit {
                        break;
                    }
                }
                if enter <= exit && nearest.as_ref().is_none_or(|hit| enter < hit.fraction) {
                    nearest = Some(BarrierHit {
                        fraction: enter,
                        barrier_id: &strip.id,
                        segment: index,
                        inward: normal,
                    });
                }
            }
        }
        nearest
    }
}
