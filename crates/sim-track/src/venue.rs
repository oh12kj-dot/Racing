//! Trackside collision geometry, separate from the unchanged driving surface.
use crate::Track;
use sim_math::Vec3;
use std::collections::BTreeSet;

/// The track side, looking in the direction of increasing s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BarrierSide {
    /// Positive track lateral coordinate.
    Left,
    /// Negative track lateral coordinate.
    Right,
}

/// Authored venue data for one track.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VenueSpec {
    schema_version: u32,
    barriers: Vec<BarrierSpec>,
    #[serde(default)]
    surfaces: Vec<crate::venue_surface::SurfaceStripSpec>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BarrierSpec {
    id: String,
    start_s: f64,
    // Null is the exact lap length (rather than a rounded metre value).
    end_s: Option<f64>,
    side: BarrierSide,
    offset_from_white_line_m: f64,
    #[serde(default)]
    end_offset_from_white_line_m: Option<f64>,
    #[serde(default)]
    clamp_inner_radius: bool,
    #[serde(default)]
    keep_legacy_boards: bool,
    base_m: f64,
    height_m: f64,
    #[serde(default)]
    two_sided: bool,
}

/// A point on the modeled face, in sim world metres (Y up).
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct BarrierStation {
    /// Track arc length, in metres.
    pub s: f64,
    /// Base of the face.
    pub bottom: [f64; 3],
    /// Top of the face.
    pub top: [f64; 3],
    /// Horizontal unit vector toward the track.
    pub inward: [f64; 3],
}

/// Contiguous face strip; consecutive stations are joined, with no implicit closing face.
#[derive(Clone, Debug, serde::Serialize)]
pub struct BarrierStrip {
    /// Stable identifier for diagnostics.
    pub id: String,
    /// Side occupied by this strip.
    pub side: BarrierSide,
    /// A divider also has a drivable side behind the primary face.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub two_sided: bool,
    /// Retain the existing trackside board pattern, attached to this wall.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_legacy_boards: bool,
    /// Ordered face vertices used by both the render export and contact tests.
    pub stations: Vec<BarrierStation>,
}

impl VenueSpec {
    /// Parse the source JSON. Geometry is validated against the track when baked.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Build the optional wheel surfaces with validation against this track.
    pub fn bake_surfaces(
        &self,
        track: &Track,
    ) -> Result<crate::venue_surface::VenueSurfaces, String> {
        if self.schema_version != 1 {
            return Err(format!("unsupported venue schema {}", self.schema_version));
        }
        crate::venue_surface::VenueSurfaces::validate(&self.surfaces, track)
    }

    /// Bake explicit wall ends and all the existing ground frame knots between them.
    /// Documents crossing S/F must be split into two authored strips.
    pub fn bake(&self, track: &Track) -> Result<Vec<BarrierStrip>, String> {
        if self.schema_version != 1 {
            return Err(format!("unsupported venue schema {}", self.schema_version));
        }
        let knots = track.geometry_knots();
        let mut ids = BTreeSet::new();
        let mut out = Vec::new();
        for b in &self.barriers {
            let end_s = b.end_s.unwrap_or(track.length());
            let end_offset = b
                .end_offset_from_white_line_m
                .unwrap_or(b.offset_from_white_line_m);
            if !ids.insert(&b.id)
                || b.id.is_empty()
                || ![
                    b.start_s,
                    end_s,
                    b.offset_from_white_line_m,
                    end_offset,
                    b.base_m,
                    b.height_m,
                ]
                .iter()
                .all(|n| n.is_finite())
                || !(0.0 <= b.start_s && b.start_s < end_s && end_s <= track.length())
                || b.offset_from_white_line_m <= 0.0
                || end_offset <= 0.0
                || b.height_m <= 0.0
            {
                return Err(format!("invalid barrier {}", b.id));
            }
            let range = b.start_s..end_s;
            if self.barriers.iter().any(|other| {
                other.id != b.id
                    && other.side == b.side
                    && other.two_sided == b.two_sided
                    && other.start_s < range.end
                    && other.end_s.unwrap_or(track.length()) > range.start
            }) {
                return Err(format!("overlapping barriers on the same side: {}", b.id));
            }
            let sign = if b.side == BarrierSide::Left {
                1.0
            } else {
                -1.0
            };
            let mut fitted = Vec::new();
            for s in std::iter::once(b.start_s)
                .chain(
                    knots
                        .iter()
                        .copied()
                        .filter(|s| *s > b.start_s && *s < end_s),
                )
                .chain(std::iter::once(end_s))
            {
                let f = track.ground_frame_at(sim_math::wrap_periodic(s, track.length()));
                let white_line = if sign > 0.0 {
                    f.width_left
                } else {
                    f.width_right
                };
                let u = (s - b.start_s) / (end_s - b.start_s);
                let mix = u * u * (3.0 - 2.0 * u);
                let mut offset = white_line
                    + b.offset_from_white_line_m
                    + (end_offset - b.offset_from_white_line_m) * mix;
                // Stay inboard of the focal radius on the inside of the tight hairpin.
                // Other authored strips still reject geometry that would fold.
                let inward_curvature = f.curvature * sign;
                if inward_curvature * offset >= 0.85 {
                    if !b.clamp_inner_radius {
                        return Err(format!("barrier {} folds at s={s:.3}", b.id));
                    }
                    offset = 0.85 / inward_curvature;
                }
                fitted.push((s, f, white_line, offset));
            }
            if b.clamp_inner_radius {
                // Smooth the approach to the constrained offset in both directions;
                // a per-knot radius clamp alone produces sharp lateral kinks.
                const MAX_OFFSET_SLOPE: f64 = 0.10;
                for i in 1..fitted.len() {
                    let limit =
                        fitted[i - 1].3 + (fitted[i].0 - fitted[i - 1].0) * MAX_OFFSET_SLOPE;
                    fitted[i].3 = fitted[i].3.min(limit);
                }
                for i in (0..fitted.len() - 1).rev() {
                    let limit =
                        fitted[i + 1].3 + (fitted[i + 1].0 - fitted[i].0) * MAX_OFFSET_SLOPE;
                    fitted[i].3 = fitted[i].3.min(limit);
                }
            }
            let mut stations = Vec::with_capacity(fitted.len());
            for (s, f, white_line, offset) in fitted {
                if b.clamp_inner_radius && offset < white_line + 2.0 {
                    return Err(format!(
                        "barrier {} pinches the racing surface at s={s:.3}",
                        b.id
                    ));
                }
                let p = f.position + f.lateral * (sign * offset);
                let inward = (f.lateral.xz() * -sign)
                    .try_normalize()
                    .ok_or_else(|| format!("barrier {} has no horizontal normal", b.id))?;
                let array = |p: Vec3| [p.x, p.y, p.z];
                // A control point can fall a few nanometres from a frame knot (a straight whose
                // points repeat on an exact multiple of the frame spacing). Keep one of the two.
                if stations.last().is_some_and(|q: &BarrierStation| {
                    let (dx, dz) = (q.bottom[0] - p.x, q.bottom[2] - p.z);
                    dx * dx + dz * dz < 1e-12
                }) {
                    continue;
                }
                stations.push(BarrierStation {
                    s,
                    bottom: array(p + Vec3::Y * b.base_m),
                    top: array(p + Vec3::Y * (b.base_m + b.height_m)),
                    inward: [inward.x, 0.0, inward.y],
                });
            }
            if stations.len() < 2
                || stations.windows(2).any(|p| {
                    let dx = p[0].bottom[0] - p[1].bottom[0];
                    let dz = p[0].bottom[2] - p[1].bottom[2];
                    dx * dx + dz * dz < 1e-12
                })
            {
                return Err(format!("degenerate barrier segment: {}", b.id));
            }
            out.push(BarrierStrip {
                id: b.id.clone(),
                side: b.side,
                two_sided: b.two_sided,
                keep_legacy_boards: b.keep_legacy_boards,
                stations,
            });
        }
        Ok(out)
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
