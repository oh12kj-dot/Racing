//! Pit lane definition (Phase 6B, `docs/phase-6b-pits.md` section 2).
//!
//! The lane lives in the main track's `(s, t)`, so `s_pit -> s_main` is the identity and laps
//! and classification (invariants 6, 7) work unchanged. A track with nothing attached is
//! bitwise unchanged.

/// The approach ramp of [`PitLaneDef::cap_at`] reaches this far before the cap zone [m].
const ENTRY_RAMP_M: f64 = 300.0;

/// Maximum lateral error [m] when a departing pit car returns to lane following.
pub const BAY_HANDBACK_LATERAL_M: f64 = 0.4;

/// Where a car is against its box (`docs/phase-6b-pit-procedure.md` section 5). The one
/// definition, for the Driver and race control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxClass {
    /// On its mark.
    OnMark,
    /// In its own box and clear of the lane, off the mark.
    OffMark,
    /// Neither.
    Outside,
}

/// A pit lane. Distances run along `+s` and may cross start/finish.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PitLaneDef {
    /// Entry road start `s` [m]: the pit line leaves the racing line here.
    pub entry_start_s: f64,
    /// Limit zone start, the end of the entry road `s` [m].
    pub limit_start_s: f64,
    /// Limit zone end, the start of the exit road `s` [m].
    pub limit_end_s: f64,
    /// Exit road end `s` [m]: the pit line is back on the racing line here.
    pub exit_end_s: f64,
    /// `t` of the road strip's entry end [m].
    pub entry_join_t: f64,
    /// `t` of the road strip's exit end [m].
    pub exit_join_t: f64,
    /// Fast lane `t` [m].
    pub lane_t: f64,
    /// Lane half width [m].
    pub lane_half_width: f64,
    /// First box `s` [m].
    pub box_first_s: f64,
    /// Box spacing [m].
    pub box_spacing_m: f64,
    /// Number of boxes.
    pub box_count: u32,
    /// Box stop `t` [m].
    pub box_t: f64,
    /// Bay half width [m].
    pub bay_half_width: f64,
    /// Optional outer edge of the paved garage apron. The racing AI lane,
    /// stop boxes, and legal box positions do not move with this surface.
    #[cfg_attr(feature = "serde", serde(default))]
    pub garage_front_t: Option<f64>,
    /// The bay surface runs this far before the first box and after the last [m].
    pub bay_lead_m: f64,
    /// The regulation speed limit [m/s].
    pub limit_mps: f64,
    /// The pit profile's cap [m/s] (limiter margin).
    pub cap_mps: f64,
    /// The cap starts this far before the zone [m].
    pub cap_lead_m: f64,
    /// The pit line slows to the cap at this rate before the cap zone [m/s^2] (Amendment 3).
    pub entry_decel_mps2: f64,
}

#[inline]
fn smootherstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}

impl PitLaneDef {
    /// Forward distance from `s` to `to`, in `[0, length)` ([`sim_math::wrap_periodic`]).
    #[inline]
    fn ahead(s: f64, to: f64, length: f64) -> f64 {
        sim_math::wrap_periodic(to - s, length)
    }

    /// Length of the whole road, entry start to exit end [m].
    pub fn road_length(&self, length: f64) -> f64 {
        Self::ahead(self.entry_start_s, self.exit_end_s, length)
    }

    /// Whether `s` is on the road.
    pub fn on_road(&self, s: f64, length: f64) -> bool {
        Self::ahead(self.entry_start_s, s, length) <= self.road_length(length)
    }

    /// Whether `s` is in the limit zone.
    pub fn in_limit_zone(&self, s: f64, length: f64) -> bool {
        Self::ahead(self.limit_start_s, s, length)
            <= Self::ahead(self.limit_start_s, self.limit_end_s, length)
    }

    /// Whether `s` is under the pit profile's cap (the zone and `cap_lead_m` before it).
    pub fn in_cap_zone(&self, s: f64, length: f64) -> bool {
        let start = sim_math::wrap_periodic(self.limit_start_s - self.cap_lead_m, length);
        Self::ahead(start, s, length) <= Self::ahead(start, self.limit_end_s, length)
    }

    /// Where a car at `(s, t)` is against the box at `box_s`.
    pub fn box_class(&self, s: f64, t: f64, box_s: f64, length: f64) -> BoxClass {
        let ds = sim_math::signed_delta_periodic(box_s, s, length);
        let dt = t - self.box_t;
        if ds.abs() <= 1.0 && dt.abs() <= 0.75 {
            BoxClass::OnMark
        } else if ds.abs() <= 5.0 && t >= self.box_t - 2.5 && t <= self.box_t + self.bay_half_width
        {
            BoxClass::OffMark
        } else {
            BoxClass::Outside
        }
    }

    /// The pit line's station cap [m/s]: the cap in its zone and an approach ramp at
    /// `entry_decel_mps2` before it, out to the speed no car reaches (Amendment 3).
    pub fn cap_at(&self, s: f64, length: f64) -> Option<f64> {
        if self.in_cap_zone(s, length) {
            return Some(self.cap_mps);
        }
        let start = sim_math::wrap_periodic(self.limit_start_s - self.cap_lead_m, length);
        let d = Self::ahead(s, start, length);
        (d <= ENTRY_RAMP_M)
            .then(|| (self.cap_mps * self.cap_mps + 2.0 * self.entry_decel_mps2 * d).sqrt())
    }

    /// Weight of the lane: 0 off the road, 1 in the zone, a C2 blend on the entry and exit roads.
    pub fn lane_weight(&self, s: f64, length: f64) -> f64 {
        if !self.on_road(s, length) {
            return 0.0;
        }
        let from_entry = Self::ahead(self.entry_start_s, s, length);
        let entry_len = Self::ahead(self.entry_start_s, self.limit_start_s, length);
        if from_entry < entry_len {
            return smootherstep(from_entry / entry_len);
        }
        if self.in_limit_zone(s, length) {
            return 1.0;
        }
        let to_end = Self::ahead(s, self.exit_end_s, length);
        let exit_len = Self::ahead(self.limit_end_s, self.exit_end_s, length);
        smootherstep(to_end / exit_len)
    }

    /// Centre `t` of the road strip; `None` off the road.
    pub fn road_center_t(&self, s: f64, length: f64) -> Option<f64> {
        if !self.on_road(s, length) {
            return None;
        }
        let w = self.lane_weight(s, length);
        let from_entry = Self::ahead(self.entry_start_s, s, length);
        let join = if from_entry < 0.5 * self.road_length(length) {
            self.entry_join_t
        } else {
            self.exit_join_t
        };
        Some(join + w * (self.lane_t - join))
    }

    /// `s` of box `k`.
    pub fn box_s(&self, k: u32, length: f64) -> f64 {
        sim_math::wrap_periodic(self.box_first_s + self.box_spacing_m * f64::from(k), length)
    }

    fn in_bay_span(&self, s: f64, length: f64) -> bool {
        let start = sim_math::wrap_periodic(self.box_first_s - self.bay_lead_m, length);
        let span = self.box_spacing_m * f64::from(self.box_count.saturating_sub(1))
            + 2.0 * self.bay_lead_m;
        Self::ahead(start, s, length) <= span
    }

    /// Outer paved limit beside the garages. Shared by wheel surface
    /// classification and renderer export; the box itself remains unchanged.
    pub fn apron_outer_t(&self) -> f64 {
        self.garage_front_t
            .unwrap_or(self.box_t + self.bay_half_width)
    }

    /// Whether `(s, t)` is on the pit surface (road strip, bay, or garage apron).
    pub fn contains(&self, s: f64, t: f64, length: f64) -> bool {
        if let Some(c) = self.road_center_t(s, length) {
            if (t - c).abs() <= self.lane_half_width {
                return true;
            }
        }
        self.in_bay_span(s, length)
            && t >= self.box_t - self.bay_half_width
            && t <= self.apron_outer_t()
    }

    /// Left bound of the pit corridor [m]; `None` off the road.
    pub fn left_bound(&self, s: f64, length: f64) -> Option<f64> {
        let road = self.road_center_t(s, length)?;
        let mut left = road + self.lane_half_width;
        if self.in_bay_span(s, length) {
            left = left.max(self.box_t + self.bay_half_width);
        }
        Some(left)
    }

    /// Validates the values against a track length: every number finite, the widths, spacing,
    /// speeds and rate positive, at least one box, the leads non-negative and both roads of
    /// positive length.
    pub fn is_valid(&self, length: f64) -> bool {
        let finite = [
            self.entry_start_s,
            self.limit_start_s,
            self.limit_end_s,
            self.exit_end_s,
            self.entry_join_t,
            self.exit_join_t,
            self.lane_t,
            self.lane_half_width,
            self.box_first_s,
            self.box_spacing_m,
            self.box_t,
            self.bay_half_width,
            self.bay_lead_m,
            self.limit_mps,
            self.cap_mps,
            self.cap_lead_m,
            self.entry_decel_mps2,
        ]
        .iter()
        .all(|x| x.is_finite());
        finite
            && self.lane_half_width > 0.0
            && self.bay_half_width > 0.0
            && self
                .garage_front_t
                .is_none_or(|t| t.is_finite() && t >= self.box_t + self.bay_half_width)
            && self.box_spacing_m > 0.0
            && self.box_count > 0
            && self.bay_lead_m >= 0.0
            && self.cap_lead_m >= 0.0
            && self.cap_mps > 0.0
            && self.entry_decel_mps2 > 0.0
            && self.cap_mps <= self.limit_mps
            && Self::ahead(self.entry_start_s, self.limit_start_s, length) > 0.0
            && Self::ahead(self.limit_end_s, self.exit_end_s, length) > 0.0
    }
}

#[cfg(feature = "serde")]
impl PitLaneDef {
    /// Reads the asset (unknown keys such as `description` are ignored).
    pub fn from_json_str(s: &str) -> Result<PitLaneDef, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: f64 = 4138.0;

    fn def() -> PitLaneDef {
        PitLaneDef {
            entry_start_s: 3660.0,
            limit_start_s: 3780.0,
            limit_end_s: 120.0,
            exit_end_s: 520.0,
            entry_join_t: 6.0,
            exit_join_t: -6.5,
            lane_t: 15.0,
            lane_half_width: 3.5,
            box_first_s: 3820.0,
            box_spacing_m: 15.0,
            box_count: 24,
            box_t: 20.0,
            bay_half_width: 2.5,
            garage_front_t: None,
            bay_lead_m: 25.0,
            limit_mps: 16.6667,
            cap_mps: 16.0,
            cap_lead_m: 20.0,
            entry_decel_mps2: 8.0,
        }
    }

    #[test]
    fn box_class_at_each_boundary_and_across_start_finish() {
        let d = def();
        let l = 4138.0;
        let c = |s, t, b| d.box_class(s, t, b, l);
        assert_eq!(c(1000.0, d.box_t, 1000.0), BoxClass::OnMark);
        assert_eq!(c(1001.0, d.box_t + 0.75, 1000.0), BoxClass::OnMark);
        assert_eq!(c(1001.01, d.box_t, 1000.0), BoxClass::OffMark);
        assert_eq!(c(1000.0, d.box_t + 0.76, 1000.0), BoxClass::OffMark);
        assert_eq!(c(1005.0, d.box_t, 1000.0), BoxClass::OffMark);
        assert_eq!(c(1005.01, d.box_t, 1000.0), BoxClass::Outside);
        assert_eq!(c(1000.0, d.box_t - 2.5, 1000.0), BoxClass::OffMark);
        assert_eq!(c(1000.0, d.box_t - 2.51, 1000.0), BoxClass::Outside);
        assert_eq!(
            c(1000.0, d.box_t + d.bay_half_width, 1000.0),
            BoxClass::OffMark
        );
        assert_eq!(
            c(1000.0, d.box_t + d.bay_half_width + 0.01, 1000.0),
            BoxClass::Outside
        );
        assert_eq!(c(4137.5, d.box_t, 0.2), BoxClass::OnMark);
        assert_eq!(c(2.0, d.box_t, 4136.0), BoxClass::OffMark);
    }

    #[test]
    fn weight_is_zero_off_road_one_in_the_lane_and_continuous() {
        let d = def();
        assert_eq!(d.lane_weight(3000.0, L), 0.0);
        assert_eq!(d.lane_weight(600.0, L), 0.0);
        assert_eq!(d.lane_weight(3900.0, L), 1.0);
        assert_eq!(d.lane_weight(50.0, L), 1.0);
        let mut prev = d.lane_weight(3600.0, L);
        let mut s = 3600.5;
        while s < L + 600.0 {
            let w = d.lane_weight(s % L, L);
            assert!((w - prev).abs() < 0.02, "jump at s {s}: {prev} -> {w}");
            prev = w;
            s += 0.5;
        }
    }

    #[test]
    fn zones_wrap_across_the_line() {
        let d = def();
        assert!(d.in_limit_zone(4100.0, L));
        assert!(d.in_limit_zone(10.0, L));
        assert!(!d.in_limit_zone(200.0, L));
        assert!(!d.in_limit_zone(3770.0, L));
        assert!(d.in_cap_zone(3770.0, L));
        assert!(!d.in_cap_zone(3750.0, L));
    }

    #[test]
    fn contains_the_road_and_bays_only() {
        let d = def();
        assert!(d.contains(3900.0, 15.0, L));
        assert!(d.contains(3900.0, 21.0, L));
        assert!(!d.contains(3900.0, 23.0, L));
        assert!(!d.contains(3900.0, 11.0, L));
        assert!(!d.contains(1000.0, 15.0, L));
        assert!(d.box_s(23, L) < 100.0);
    }

    /// Audit A1-1-10: every number must be finite, a lane needs a box and the leads are not
    /// negative (a NaN `box_first_s` made every box `Outside`).
    #[test]
    fn is_valid_rejects_non_finite_values_no_boxes_and_negative_leads() {
        assert!(def().is_valid(L));
        let bad = [
            PitLaneDef {
                entry_join_t: f64::NAN,
                ..def()
            },
            PitLaneDef {
                exit_join_t: f64::INFINITY,
                ..def()
            },
            PitLaneDef {
                box_first_s: f64::NAN,
                ..def()
            },
            PitLaneDef {
                bay_lead_m: f64::NAN,
                ..def()
            },
            PitLaneDef {
                cap_lead_m: f64::NAN,
                ..def()
            },
            PitLaneDef {
                lane_half_width: f64::INFINITY,
                ..def()
            },
            PitLaneDef {
                bay_half_width: f64::INFINITY,
                ..def()
            },
            PitLaneDef {
                box_spacing_m: f64::INFINITY,
                ..def()
            },
            PitLaneDef {
                entry_decel_mps2: f64::INFINITY,
                ..def()
            },
            PitLaneDef {
                box_count: 0,
                ..def()
            },
            PitLaneDef {
                bay_lead_m: -1.0,
                ..def()
            },
            PitLaneDef {
                cap_lead_m: -1.0,
                ..def()
            },
        ];
        for (i, d) in bad.iter().enumerate() {
            assert!(!d.is_valid(L), "case {i} must be invalid: {d:?}");
        }
        assert!(PitLaneDef {
            bay_lead_m: 0.0,
            cap_lead_m: 0.0,
            ..def()
        }
        .is_valid(L));
    }

    #[test]
    fn the_asset_reads_and_is_valid() {
        let d =
            PitLaneDef::from_json_str(include_str!("../../../assets/tracks/aoyama_ring.pit.json"))
                .unwrap();
        assert!(d.is_valid(L));
        // garage_front_t=28.0 entered the asset with fa11bfee (pit garages open);
        // def() is the generic sample without it, so the asset expectation adds it.
        assert_eq!(
            d,
            PitLaneDef {
                garage_front_t: Some(28.0),
                ..def()
            }
        );
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
