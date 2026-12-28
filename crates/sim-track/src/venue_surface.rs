//! Optional trackside wheel surfaces authored with the static venue.

use crate::{surface::SurfaceKind, venue::BarrierSide, Track, TrackCoord, TrackFrame};
use sim_math::Vec3;

// At each lateral station use exactly the same piecewise linear profile for
// the ground probe and render-strip vertices.
const PROFILE: [(f64, f64); 5] = [
    (0.0, 0.0),
    (0.22, 0.65),
    (0.55, 1.0),
    (0.83, 0.65),
    (1.0, 0.0),
];

/// Kerb plus run-off strip on one side of one interval.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceStripSpec {
    id: String,
    side: BarrierSide,
    start_s: f64,
    end_s: f64,
    kerb_width_m: f64,
    kerb_height_m: f64,
    taper_m: f64,
    gravel_outer_m: f64,
    // Width from the white line, including the kerb.
    #[serde(default)]
    paved_outer_m: Option<f64>,
}

/// Validated collection of trackside strips. It does not change track limits.
#[derive(Clone, Debug)]
pub struct VenueSurfaces(Vec<SurfaceStripSpec>);

/// One local contact with a venue surface.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceSample {
    /// Surface properties selected for this wheel.
    pub kind: SurfaceKind,
    /// Surface height above the base track plane along the ground frame normal.
    pub height: f64,
    /// Surface normal used by both the track export and the wheel probe.
    pub normal: Vec3,
}

/// A rendered quad in sim-world metres, ordered as inner/outer at A, then inner/outer at B.
#[derive(Debug, serde::Serialize)]
pub struct SurfaceQuad {
    /// Material tag consumed by UE.
    pub material: &'static str,
    /// Positions in sim world (Y up).
    pub vertices: [[f64; 3]; 4],
    /// Per-vertex normals in sim coordinates.
    pub normals: [[f64; 3]; 4],
}

/// Mesh and masking information exported for one shoulder.
#[derive(Debug, serde::Serialize)]
pub struct SurfaceMesh {
    /// Stable strip id.
    pub id: String,
    /// Side whose legacy drawing is masked inside this interval.
    pub side: BarrierSide,
    /// Start arc coordinate.
    pub start_s: f64,
    /// End arc coordinate.
    pub end_s: f64,
    /// Overlays leave legacy shoulders in place.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overlay: bool,
    /// Renderable quads.
    pub quads: Vec<SurfaceQuad>,
}

impl SurfaceStripSpec {
    fn sign(&self) -> f64 {
        if self.side == BarrierSide::Left {
            1.0
        } else {
            -1.0
        }
    }

    fn width(&self, f: TrackFrame) -> f64 {
        if self.side == BarrierSide::Left {
            f.width_left
        } else {
            f.width_right
        }
    }

    fn kind(&self, outward_m: f64) -> Option<SurfaceKind> {
        if outward_m <= 0.0 || outward_m > self.gravel_outer_m {
            None
        } else if outward_m <= self.kerb_width_m {
            Some(SurfaceKind::Kerb)
        } else if self.paved_outer_m.is_some_and(|edge| outward_m <= edge) {
            Some(SurfaceKind::Asphalt)
        } else {
            Some(SurfaceKind::Gravel)
        }
    }

    fn taper(&self, s: f64) -> (f64, f64) {
        let a = (s - self.start_s) / self.taper_m;
        let b = (self.end_s - s) / self.taper_m;
        let u = a.min(b).clamp(0.0, 1.0);
        let slope = if a <= b { 1.0 } else { -1.0 };
        (
            u * u * (3.0 - 2.0 * u),
            slope * 6.0 * u * (1.0 - u) / self.taper_m,
        )
    }

    fn kerb_sample(&self, s: f64, d: f64, f: TrackFrame) -> SurfaceSample {
        let u = (d / self.kerb_width_m).clamp(0.0, 1.0);
        let j = PROFILE
            .windows(2)
            .position(|p| u <= p[1].0)
            .unwrap_or(PROFILE.len() - 2);
        let (x0, h0) = PROFILE[j];
        let (x1, h1) = PROFILE[j + 1];
        let m = (h1 - h0) / (x1 - x0);
        let profile = h0 + m * (u - x0);
        let (amp, slope) = self.taper(s);
        let grad_d = self.kerb_height_m * amp * m / self.kerb_width_m;
        let grad_s = self.kerb_height_m * slope * profile;
        SurfaceSample {
            kind: SurfaceKind::Kerb,
            height: self.kerb_height_m * amp * profile,
            normal: (f.normal - f.lateral * (self.sign() * grad_d) - f.tangent * grad_s)
                .try_normalize()
                .unwrap_or(f.normal),
        }
    }
}

impl VenueSurfaces {
    pub(crate) fn validate(specs: &[SurfaceStripSpec], track: &Track) -> Result<Self, String> {
        let knots = track.geometry_knots();
        for (i, spec) in specs.iter().enumerate() {
            let dims = [
                spec.start_s,
                spec.end_s,
                spec.kerb_width_m,
                spec.kerb_height_m,
                spec.taper_m,
                spec.gravel_outer_m,
            ];
            if spec.id.is_empty()
                || !dims.iter().all(|x| x.is_finite())
                || !(0.0 <= spec.start_s
                    && spec.start_s < spec.end_s
                    && spec.end_s < track.length())
                || spec.kerb_width_m <= 0.0
                || spec.kerb_height_m < 0.0
                || spec.kerb_height_m > 0.12
                || spec.taper_m <= 0.0
                || spec.taper_m * 2.0 > spec.end_s - spec.start_s
                || spec.gravel_outer_m <= spec.kerb_width_m
                || spec.gravel_outer_m > 40.0
                || spec.paved_outer_m.is_some_and(|edge| {
                    !edge.is_finite() || edge <= spec.kerb_width_m || edge >= spec.gravel_outer_m
                })
                || ![spec.start_s, spec.end_s]
                    .iter()
                    .all(|s| knots.iter().any(|k| (*s - *k).abs() < 1.0e-7))
                || specs[..i].iter().any(|other| {
                    other.id == spec.id
                        || (other.side == spec.side
                            && other.start_s < spec.end_s
                            && spec.start_s < other.end_s)
                })
            {
                return Err(format!("invalid or overlapping venue surface {}", spec.id));
            }
            for s in knots
                .iter()
                .copied()
                .filter(|s| *s >= spec.start_s && *s <= spec.end_s)
            {
                let f = track.ground_frame_at(s);
                if f.curvature * spec.sign() * (spec.width(f) + spec.gravel_outer_m) >= 0.85 {
                    return Err(format!("venue surface {} folds at s={s:.3}", spec.id));
                }
            }
        }
        Ok(Self(specs.to_vec()))
    }

    /// Resolve only the authored shoulder; the white line and beyond its opposite side are unchanged.
    pub fn sample(&self, coord: TrackCoord, f: TrackFrame) -> Option<SurfaceSample> {
        for spec in &self.0 {
            if coord.s < spec.start_s || coord.s >= spec.end_s {
                continue;
            }
            let d = spec.sign() * coord.t - spec.width(f);
            match spec.kind(d) {
                Some(SurfaceKind::Kerb) => return Some(spec.kerb_sample(coord.s, d, f)),
                Some(kind) => {
                    return Some(SurfaceSample {
                        kind,
                        height: 0.0,
                        normal: f.normal,
                    })
                }
                None => continue,
            }
        }
        None
    }

    /// Generate the UE draw mesh directly from the validated wheel surface profile.
    pub fn mesh(&self, track: &Track) -> Vec<SurfaceMesh> {
        let knots = track.geometry_knots();
        let array = |p: Vec3| [p.x, p.y, p.z];
        self.0
            .iter()
            .map(|spec| {
                let mut quads = Vec::new();
                let s_knots: Vec<_> = std::iter::once(spec.start_s)
                    .chain(
                        knots
                            .iter()
                            .copied()
                            .filter(|s| *s > spec.start_s && *s < spec.end_s),
                    )
                    .chain(std::iter::once(spec.end_s))
                    .collect();
                for pair in s_knots.windows(2) {
                    let frame = pair
                        .iter()
                        .map(|s| track.ground_frame_at(*s))
                        .collect::<Vec<_>>();
                    let stripe = (((pair[0] + pair[1]) * 0.5 - spec.start_s) / 1.5) as u64;
                    let kerb_material = if stripe % 2 == 0 {
                        "kerb_red"
                    } else {
                        "kerb_white"
                    };
                    let mut widths: Vec<_> =
                        PROFILE.iter().map(|(d, _)| d * spec.kerb_width_m).collect();
                    widths.extend(spec.paved_outer_m);
                    widths.push(spec.gravel_outer_m);
                    for w in widths.windows(2) {
                        let kind = spec.kind((w[0] + w[1]) * 0.5).expect("validated band");
                        let material = match kind {
                            SurfaceKind::Gravel => "gravel",
                            SurfaceKind::Asphalt => "paved_runoff",
                            _ => kerb_material,
                        };
                        let mut vertices = [[0.0; 3]; 4];
                        let mut normals = [[0.0; 3]; 4];
                        for i in 0..2 {
                            let f = frame[i];
                            for j in 0..2 {
                                let sample = if kind != SurfaceKind::Kerb {
                                    SurfaceSample {
                                        kind,
                                        height: 0.0,
                                        normal: f.normal,
                                    }
                                } else {
                                    spec.kerb_sample(pair[i], w[j], f)
                                };
                                let at = f.position
                                    + f.lateral * (spec.sign() * (spec.width(f) + w[j]))
                                    + f.normal * sample.height;
                                vertices[i * 2 + j] = array(at);
                                normals[i * 2 + j] = array(sample.normal);
                            }
                        }
                        quads.push(SurfaceQuad {
                            material,
                            vertices,
                            normals,
                        });
                    }
                }
                SurfaceMesh {
                    id: spec.id.clone(),
                    side: spec.side,
                    start_s: spec.start_s,
                    end_s: spec.end_s,
                    overlay: false,
                    quads,
                }
            })
            .collect()
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
