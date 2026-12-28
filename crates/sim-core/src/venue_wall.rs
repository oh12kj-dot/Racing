//! Opt-in static barriers. These do not change the normal tire or car/car update.

use sim_math::{Quat, Vec3};
use sim_track::venue::BarrierStrip;
use sim_vehicle::contact::{ChassisConstraint, ChassisMotion, ChassisResolution};

const SKIN: f64 = 0.0002;
const MIN_APPROACH: f64 = 1.0e-5;
const MAX_ADVANCES: usize = 64;
const MAX_IMPACTS: usize = 4;
const RESTITUTION: f64 = 0.08;

#[derive(Clone, Debug)]
struct Face {
    vertices: [Vec3; 4],
    inward: Vec3,
    two_sided: bool,
    lo: Vec3,
    hi: Vec3,
}

fn vec(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn min(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn max(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

fn intersects(al: Vec3, ah: Vec3, bl: Vec3, bh: Vec3) -> bool {
    al.x <= bh.x && ah.x >= bl.x && al.y <= bh.y && ah.y >= bl.y && al.z <= bh.z && ah.z >= bl.z
}

/// Static collision faces baked from the same strips used by the renderer.
#[derive(Clone, Debug)]
pub struct VenueWalls {
    faces: Vec<Face>,
    tree: Option<Box<WallNode>>,
}

// A balanced hierarchy over contiguous face ranges. Visiting left before right
// keeps the historical authoring order as the tie-breaker for simultaneous hits.
#[derive(Clone, Debug)]
struct WallNode {
    lo: Vec3,
    hi: Vec3,
    range: std::ops::Range<usize>,
    children: Option<Box<[WallNode; 2]>>,
}

impl WallNode {
    fn build(faces: &[Face], start: usize) -> Self {
        let range = start..start + faces.len();
        if faces.len() <= 8 {
            let lo = faces.iter().fold(faces[0].lo, |a, f| min(a, f.lo));
            let hi = faces.iter().fold(faces[0].hi, |a, f| max(a, f.hi));
            return Self {
                lo,
                hi,
                range,
                children: None,
            };
        }
        let mid = faces.len() / 2;
        let a = Self::build(&faces[..mid], start);
        let b = Self::build(&faces[mid..], start + mid);
        Self {
            lo: min(a.lo, b.lo),
            hi: max(a.hi, b.hi),
            range,
            children: Some(Box::new([a, b])),
        }
    }

    fn visit(&self, faces: &[Face], lo: Vec3, hi: Vec3, visit: &mut impl FnMut(&Face)) {
        if !intersects(lo, hi, self.lo, self.hi) {
            return;
        }
        if let Some(children) = &self.children {
            for child in children.iter() {
                child.visit(faces, lo, hi, visit);
            }
        } else {
            for face in &faces[self.range.clone()] {
                if intersects(lo, hi, face.lo, face.hi) {
                    visit(face);
                }
            }
        }
    }
}

/// Confirmed contact with a single finite wall face.
#[derive(Clone, Copy, Debug)]
pub struct WallImpact {
    /// Fraction of the proposed motion before contact, in 0..=1.
    pub fraction: f64,
    /// World-space point where the impulse acts.
    pub point: Vec3,
    /// Unit normal into the drivable side.
    pub inward: Vec3,
}

impl VenueWalls {
    /// Construct a query from venue geometry. Ordering breaks equivalent face ties.
    pub fn new(strips: &[BarrierStrip]) -> Self {
        let mut faces: Vec<Face> = Vec::new();
        for strip in strips {
            let first_face = faces.len();
            for pair in strip.stations.windows(2) {
                let a = vec(pair[0].bottom);
                let b = vec(pair[1].bottom);
                let top_a = vec(pair[0].top);
                let top_b = vec(pair[1].top);
                let edge = b - a;
                let Some(mut inward) = Vec3::new(-edge.z, 0.0, edge.x).try_normalize() else {
                    continue;
                };
                if inward.dot(vec(pair[0].inward)) < 0.0 {
                    inward = -inward;
                }
                let face_lo = min(min(a, b), min(top_a, top_b));
                let face_hi = max(max(a, b), max(top_a, top_b));
                if faces.len() > first_face {
                    let prev = faces.last_mut().unwrap();
                    let bottom_span = prev.vertices[1] - prev.vertices[0];
                    let top_span = prev.vertices[2] - prev.vertices[3];
                    if prev.inward.dot(inward) > 1.0 - 1.0e-12
                        && prev.vertices[1] == a
                        && prev.vertices[2] == top_a
                        && bottom_span.cross(b - a).length() < 1.0e-9
                        && top_span.cross(top_b - top_a).length() < 1.0e-9
                    {
                        prev.vertices[1] = b;
                        prev.vertices[2] = top_b;
                        prev.lo = min(prev.lo, face_lo);
                        prev.hi = max(prev.hi, face_hi);
                        continue;
                    }
                }
                faces.push(Face {
                    vertices: [a, b, top_b, top_a],
                    inward,
                    two_sided: strip.two_sided,
                    lo: face_lo,
                    hi: face_hi,
                });
            }
        }
        let tree = (!faces.is_empty()).then(|| Box::new(WallNode::build(&faces, 0)));
        Self { faces, tree }
    }

    /// Near-contact with a real two-sided divider while essentially stationary.
    /// Query the finite chassis and wall face (not an infinitely extended plane).
    /// Limited to the track-facing side and a nearly square-on nose.
    pub(crate) fn at_divider_nose(&self, car: &sim_vehicle::Vehicle) -> bool {
        let state = car.state();
        if state.velocity.length_squared() > 0.15 * 0.15 {
            return false;
        }
        let (half, offset) = car.chassis_box();
        let axes = [state.forward(), state.up(), state.right()];
        let centre = state.position + state.orientation * offset;
        // A few centimetres of rest clearance account for contact skin/bounce.
        const TOUCH_M: f64 = 0.04;
        let extent = Vec3::splat(half.length() + TOUCH_M);
        let mut blocked = false;
        if let Some(tree) = &self.tree {
            tree.visit(&self.faces, centre - extent, centre + extent, &mut |face| {
                if face.two_sided
                    && axes[0].dot(face.inward) < -0.95
                    && (centre - face.vertices[0]).dot(face.inward) > 0.0
                    && face.separation(centre, axes, half) <= TOUCH_M
                {
                    blocked = true;
                }
            });
        }
        blocked
    }

    /// Find the first closing contact. Includes chassis rotation and finite wall height.
    pub fn first_impact(&self, m: ChassisMotion) -> Option<WallImpact> {
        let radius = m.half_extents.length() + m.box_offset.length();
        let extent = Vec3::new(radius + SKIN, radius + SKIN, radius + SKIN);
        let end = m.position + m.velocity * m.dt;
        let lo = min(m.position, end) - extent;
        let hi = max(m.position, end) + extent;
        let tree = self.tree.as_ref()?;
        let speed_bound = (m.velocity.length() + m.angular_velocity.length() * radius) * m.dt;
        if !speed_bound.is_finite() || speed_bound < 1.0e-12 {
            return None;
        }

        let mut nearest: Option<WallImpact> = None;
        tree.visit(&self.faces, lo, hi, &mut |face| {
            // This is an inner face of a barrier, not a return surface for a car
            // that was spawned outside it (e.g. in an editor).
            let reverse;
            let face = if (m.position - face.vertices[0]).dot(face.inward) < 0.0 {
                if face.two_sided {
                    reverse = Face {
                        inward: -face.inward,
                        ..face.clone()
                    };
                    &reverse
                } else if (m.position - face.vertices[0]).dot(face.inward) < -SKIN {
                    return;
                } else {
                    face
                }
            } else {
                face
            };
            let limit = nearest.map_or(1.0, |h| h.fraction);
            if let Some(impact) = face.first_impact(m, speed_bound, limit) {
                if nearest.is_none_or(|h| impact.fraction < h.fraction) {
                    nearest = Some(impact);
                }
            }
        });
        nearest
    }
}

fn advance(q: Quat, w: Vec3, dt: f64) -> Quat {
    let speed = w.length();
    if speed < 1.0e-12 {
        q
    } else {
        (Quat::from_axis_angle(w / speed, speed * dt) * q).normalize()
    }
}

impl Face {
    fn first_impact(&self, m: ChassisMotion, speed_bound: f64, limit: f64) -> Option<WallImpact> {
        let mut time = 0.0;
        for _ in 0..MAX_ADVANCES {
            let elapsed = time * m.dt;
            let position = m.position + m.velocity * elapsed;
            let orientation = advance(m.orientation, m.angular_velocity, elapsed);
            let center = position + orientation * m.box_offset;
            let axes = [
                orientation * Vec3::X,
                orientation * Vec3::Y,
                orientation * Vec3::Z,
            ];
            let gap = self.separation(center, axes, m.half_extents);
            if gap <= SKIN {
                let point = self.clip_contact(center, axes, m.half_extents)?;
                let vn = (m.velocity + m.angular_velocity.cross(point - position)).dot(self.inward);
                // Contact on the starting boundary may already be separating.
                if vn < -MIN_APPROACH {
                    return Some(WallImpact {
                        fraction: time,
                        point,
                        inward: self.inward,
                    });
                }
                return None;
            }
            // The separating axis at the current pose remains a valid test
            // over this interval. Its gap cannot shrink faster than the
            // translational speed plus the maximal angular point speed.
            let next = time + gap / speed_bound;
            if next > limit || next <= time {
                return None;
            }
            time = next;
        }
        None
    }

    fn separation(&self, center: Vec3, axes: [Vec3; 3], h: Vec3) -> f64 {
        let corners = self.vertices.map(|v| v - center);
        let mut most: f64 = f64::NEG_INFINITY;
        let mut test = |n: Vec3| {
            let Some(axis) = n.try_normalize() else {
                return;
            };
            let r = h.x * axes[0].dot(axis).abs()
                + h.y * axes[1].dot(axis).abs()
                + h.z * axes[2].dot(axis).abs();
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for corner in corners {
                let p = corner.dot(axis);
                lo = lo.min(p);
                hi = hi.max(p);
            }
            most = most.max((lo - r).max(-r - hi));
        };
        test(self.inward);
        for axis in axes {
            test(axis);
            for i in 0..4 {
                let edge = self.vertices[(i + 1) % 4] - self.vertices[i];
                test(axis.cross(edge));
            }
        }
        most
    }

    fn clip_contact(&self, center: Vec3, axes: [Vec3; 3], h: Vec3) -> Option<Vec3> {
        // Clip the actual polygon to a narrowly expanded box. This rejects
        // false positives from using a face-wide vertical min/max alone.
        let mut polygon = [Vec3::ZERO; 16];
        polygon[..4].copy_from_slice(&self.vertices);
        let mut len = 4;
        for (axis, radius) in axes.into_iter().zip([h.x, h.y, h.z]) {
            for n in [axis, -axis] {
                let mut clipped = [Vec3::ZERO; 16];
                let mut count = 0;
                for i in 0..len {
                    let a = polygon[i];
                    let b = polygon[(i + 1) % len];
                    let da = (a - center).dot(n) - (radius + 3.0 * SKIN);
                    let db = (b - center).dot(n) - (radius + 3.0 * SKIN);
                    if da <= 0.0 {
                        clipped[count] = a;
                        count += 1;
                    }
                    if (da <= 0.0) != (db <= 0.0) {
                        clipped[count] = a + (b - a) * (da / (da - db));
                        count += 1;
                    }
                }
                if count == 0 {
                    return None;
                }
                polygon = clipped;
                len = count;
            }
        }
        let point = polygon[..len]
            .iter()
            .copied()
            .fold(Vec3::ZERO, |a, b| a + b)
            / len as f64;
        Some(point)
    }
}

fn inverse_inertia(q: Quat, inv_i: Vec3, impulse: Vec3) -> Vec3 {
    let v = q.inverse() * impulse;
    q * Vec3::new(inv_i.x * v.x, inv_i.y * v.y, inv_i.z * v.z)
}

impl ChassisConstraint for VenueWalls {
    fn resolve(&self, mut m: ChassisMotion) -> Option<ChassisResolution> {
        let mut impacted = false;
        for _ in 0..MAX_IMPACTS {
            let Some(hit) = self.first_impact(m) else {
                if !impacted {
                    return None; // exact legacy pose path
                }
                m.position += m.velocity * m.dt;
                m.orientation = advance(m.orientation, m.angular_velocity, m.dt);
                break;
            };
            impacted = true;
            let elapsed = m.dt * hit.fraction;
            m.position += m.velocity * elapsed;
            m.orientation = advance(m.orientation, m.angular_velocity, elapsed);
            m.dt -= elapsed;
            let r = hit.point - m.position;
            let n = hit.inward;
            let vn = (m.velocity + m.angular_velocity.cross(r)).dot(n);
            let angular_delta_per_unit =
                inverse_inertia(m.orientation, m.inverse_inertia, r.cross(n));
            let inverse_mass_at_contact = 1.0 / m.mass + angular_delta_per_unit.cross(r).dot(n);
            if vn < 0.0 && inverse_mass_at_contact > 0.0 {
                let restitution = if vn < -0.5 { RESTITUTION } else { 0.0 };
                let impulse = -(1.0 + restitution) * vn / inverse_mass_at_contact;
                m.velocity += n * (impulse / m.mass);
                m.angular_velocity += angular_delta_per_unit * impulse;
            }
            m.position += n * SKIN;
            if m.dt <= 1.0e-9 {
                break;
            }
        }
        // If too many immediate contacts occur, the remaining motion is
        // deliberately not taken this step, rather than tunneling through.
        Some(ChassisResolution {
            position: m.position,
            orientation: m.orientation,
            velocity: m.velocity,
            angular_velocity: m.angular_velocity,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::venue::{BarrierSide, BarrierStation};
    use sim_vehicle::Vehicle;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn tactile_contact_is_finite_stationary_square_and_track_side_only() {
        let wall = |two_sided| {
            let station = |x| BarrierStation {
                s: x + 5.0,
                bottom: [x, 0.0, 0.0],
                top: [x, 1.1, 0.0],
                inward: [0.0, 0.0, 1.0],
            };
            VenueWalls::new(&[BarrierStrip {
                id: "divider".into(),
                side: BarrierSide::Left,
                two_sided,
                keep_legacy_boards: false,
                stations: vec![station(-5.0), station(5.0)],
            }])
        };
        let p = crate::variants::expanded_spectator_gt3_params(4);
        let body = p.collision_box();
        let nose = body.center_x + body.length * 0.5;
        let rest = Vec3::new(0.0, p.mass.cg_height, nose + 0.01);
        let car = |x, yaw, v| Vehicle::new_with_velocity(p.clone(), x, yaw, v).unwrap();
        let pinned = car(rest, FRAC_PI_2, Vec3::ZERO);
        let w = wall(true);
        assert!(w.at_divider_nose(&pinned));
        assert!(!wall(false).at_divider_nose(&pinned));
        assert!(!w.at_divider_nose(&car(rest, FRAC_PI_2, Vec3::X * 5.0)));
        assert!(!w.at_divider_nose(&car(rest, -FRAC_PI_2, Vec3::ZERO)));
        assert!(!w.at_divider_nose(&car(rest + Vec3::X * 6.3, FRAC_PI_2, Vec3::ZERO)));
        assert!(!w.at_divider_nose(&car(rest + Vec3::Y * 1.5, FRAC_PI_2, Vec3::ZERO)));
        assert!(!w.at_divider_nose(&car(rest + Vec3::Z * 0.06, FRAC_PI_2, Vec3::ZERO)));
        let pit_side = Vec3::new(rest.x, rest.y, -rest.z);
        assert!(!w.at_divider_nose(&car(pit_side, -FRAC_PI_2, Vec3::ZERO)));
    }

    /// Stage 2 V2: nose-first and tail-first, every car meets a wall where its body ends.
    #[test]
    fn off_centre_bodies_meet_a_wall_at_their_own_ends() {
        let station = |x| BarrierStation {
            s: x + 5.0,
            bottom: [x, -1.0, 0.0],
            top: [x, 2.0, 0.0],
            inward: [0.0, 0.0, 1.0],
        };
        let w = VenueWalls::new(&[BarrierStrip {
            id: "wall".into(),
            side: BarrierSide::Left,
            two_sided: false,
            keep_legacy_boards: false,
            stations: vec![station(-9.0), station(9.0)],
        }]);
        for p in crate::contact::tests::bundled() {
            let b = p.collision_box();
            // Yaw +90 degrees points the nose at the wall (-Z).
            for (yaw, reach) in [
                (FRAC_PI_2, b.length * 0.5 + b.center_x),
                (-FRAC_PI_2, b.length * 0.5 - b.center_x),
            ] {
                let hits = |z: f64| {
                    let v = Vec3::new(0.0, 0.0, -0.06);
                    let at = Vec3::new(0.0, p.mass.cg_height, z);
                    let car = Vehicle::new_with_velocity(p.clone(), at, yaw, v).unwrap();
                    let (half_extents, box_offset) = car.chassis_box();
                    w.first_impact(ChassisMotion {
                        position: at,
                        orientation: car.state().orientation,
                        velocity: v,
                        angular_velocity: Vec3::ZERO,
                        mass: p.mass.total_kg,
                        inverse_inertia: Vec3::splat(1.0),
                        half_extents,
                        box_offset,
                        dt: 1.0 / 240.0,
                    })
                    .is_some()
                };
                assert!(!hits(reach + 0.01), "{} yaw {yaw}: early", p.name);
                assert!(hits(reach - 0.001), "{} yaw {yaw}: late", p.name);
            }
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
