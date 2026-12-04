//! Overtaking v3 G2 (`docs/overtaking-v3-g2-result.md`, "Opus design review after the second P
//! failure"): the speeds a driver has *observed*, per 5 m station of the lap.
//!
//! A driver keeps one table for its own perceived speed (its last lap) and one per car ahead that
//! it has watched (the speed it perceived that car to have at each station, last lap seen). The
//! ownership prediction ([`crate::ownership`]) uses them in place of the models where an entry
//! exists. Everything here is telemetry for that prediction: nothing reads a table to drive, and
//! nothing draws a random number; recording reads the perceived values only.
//!
//! Stations are `5 j` metres, `j = 0..n` with `n = ceil(lap / 5)`; the last cell is shorter than 5 m
//! and wraps to station 0 at the lap line. A station is written when the observed car's perceived
//! `s` crosses it between two ticks, with the speed interpolated linearly at the crossing.

use sim_track::Track;
use std::collections::BTreeMap;

/// Spacing of the stations [m].
pub const OBS_STATION_M: f64 = 5.0;
/// A car is recorded while it is ahead by at most this [m] (the view the driver follows it in).
pub const OBS_RANGE_M: f64 = 200.0;
/// A step of the observed `s` above this [m] is a gap in the record, not motion (no crossings).
const OBS_MAX_STEP_M: f64 = 30.0;

/// Speeds at the stations of one lap (`NaN`: not observed).
#[derive(Clone, Debug, PartialEq)]
pub struct SpeedTable {
    length: f64,
    v: Vec<f32>,
    /// The highest `s` observed in the present run `(s, v)`.
    last: Option<(f64, f64)>,
}

impl SpeedTable {
    /// An empty table for `track`.
    pub fn new(track: &Track) -> SpeedTable {
        let length = track.length();
        let n = (length / OBS_STATION_M).ceil() as usize;
        SpeedTable {
            length,
            v: vec![f32::NAN; n.max(1)],
            last: None,
        }
    }

    /// Number of stations.
    pub fn stations(&self) -> usize {
        self.v.len()
    }

    /// Number of stations with an entry.
    pub fn entries(&self) -> usize {
        self.v.iter().filter(|x| !x.is_nan()).count()
    }

    /// Records the observed speed `v` at the observed station `s`.
    pub fn observe(&mut self, track: &Track, s: f64, v: f64) {
        let s = track.wrap_s(s);
        let v = v.max(0.0);
        let Some((ps, pv)) = self.last else {
            self.last = Some((s, v));
            return;
        };
        let d = track.signed_delta_s(ps, s);
        if d > 0.0 && d <= OBS_MAX_STEP_M {
            self.cross(ps, d, pv, v);
            self.last = Some((s, v));
        } else if d > OBS_MAX_STEP_M || d < -OBS_MAX_STEP_M {
            // A jump (the car left the view and came back): a new run.
            self.last = Some((s, v));
        }
        // Otherwise (no motion, or jitter backwards): keep the high-water mark.
    }

    /// Writes every station in `(a, a + d]` (`a = wrap(ps)`), interpolating the speed.
    fn cross(&mut self, ps: f64, d: f64, pv: f64, v: f64) {
        let a = ps.rem_euclid(self.length);
        let b = a + d;
        let n = self.v.len();
        for base in [0.0, self.length] {
            let lo = (((a - base) / OBS_STATION_M).floor() as i64 + 1).max(0);
            let hi = (((b - base) / OBS_STATION_M).floor() as i64).min(n as i64 - 1);
            for j in lo..=hi {
                let pos = base + j as f64 * OBS_STATION_M;
                if pos > a && pos <= b {
                    self.v[j as usize] = (pv + (pos - a) / d * (v - pv)) as f32;
                }
            }
        }
    }

    /// The speed at station `s`, interpolated between the stations around it; `None` when either
    /// is missing.
    pub fn get(&self, track: &Track, s: f64) -> Option<f64> {
        let s = track.wrap_s(s);
        let n = self.v.len();
        let j = ((s / OBS_STATION_M).floor() as usize).min(n - 1);
        let v0 = self.v[j];
        if v0.is_nan() {
            return None;
        }
        let pos = j as f64 * OBS_STATION_M;
        let seg = if j == n - 1 { self.length - pos } else { OBS_STATION_M };
        let f = (s - pos) / seg;
        if f <= 1.0e-9 {
            return Some(f64::from(v0));
        }
        let v1 = self.v[(j + 1) % n];
        if v1.is_nan() {
            return None;
        }
        Some(f64::from(v0) + f * (f64::from(v1) - f64::from(v0)))
    }
}

/// One driver's observed speeds: its own, and one table per car it has followed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservedSpeeds {
    ego: Option<SpeedTable>,
    opp: BTreeMap<u32, SpeedTable>,
}

impl ObservedSpeeds {
    /// Records the driver's own perceived speed at its perceived station.
    pub fn observe_ego(&mut self, track: &Track, s: f64, v: f64) {
        self.ego
            .get_or_insert_with(|| SpeedTable::new(track))
            .observe(track, s, v);
    }

    /// Records the perceived speed of car `id` at its perceived station.
    pub fn observe_opp(&mut self, track: &Track, id: u32, s: f64, v: f64) {
        self.opp
            .entry(id)
            .or_insert_with(|| SpeedTable::new(track))
            .observe(track, s, v);
    }

    /// Diagnostic split: the record without the driver's own table (test hook use).
    #[doc(hidden)]
    pub fn without_ego(mut self) -> ObservedSpeeds {
        self.ego = None;
        self
    }

    /// Diagnostic split: the record without the followed cars' tables (test hook use).
    #[doc(hidden)]
    pub fn without_opponents(mut self) -> ObservedSpeeds {
        self.opp.clear();
        self
    }

    /// The driver's own table.
    pub fn ego(&self) -> Option<&SpeedTable> {
        self.ego.as_ref()
    }

    /// The table of car `id`.
    pub fn opp(&self, id: u32) -> Option<&SpeedTable> {
        self.opp.get(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_track::load_track;

    fn track() -> Track {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        load_track(path).expect("bundled circuit loads")
    }

    #[test]
    fn a_crossing_writes_the_interpolated_speed() {
        let tr = track();
        let mut t = SpeedTable::new(&tr);
        t.observe(&tr, 101.0, 40.0);
        t.observe(&tr, 111.0, 50.0);
        // Stations 105 and 110 are crossed: 41 * ... speed 40 + (s - 101) 1 m/s per m.
        assert!((t.get(&tr, 105.0).unwrap() - 44.0).abs() < 1e-4);
        assert!((t.get(&tr, 110.0).unwrap() - 49.0).abs() < 1e-4);
        assert!(t.get(&tr, 100.0).is_none(), "an unobserved station has no entry");
        assert!((t.get(&tr, 107.5).unwrap() - 46.5).abs() < 1e-4, "between stations: linear");
        assert!(t.get(&tr, 112.0).is_none(), "next to a missing station");
        assert_eq!(t.entries(), 2);
    }

    #[test]
    fn stations_wrap_at_the_lap_line() {
        let tr = track();
        let len = tr.length();
        let mut t = SpeedTable::new(&tr);
        let n = t.stations();
        let last = (n - 1) as f64 * OBS_STATION_M;
        assert!(last < len && len <= last + OBS_STATION_M);
        // Cross the lap line: stations n-1 (a short cell) and 0 are both written.
        t.observe(&tr, last - 2.0, 30.0);
        t.observe(&tr, last + 1.0, 33.0);
        t.observe(&tr, len + 3.0, 40.0 + 0.0);
        assert!(t.get(&tr, last).is_some(), "the last station is written");
        assert!(t.get(&tr, 0.0).is_some(), "station 0 is written by the crossing of the line");
        // Between the last station and station 0 the value is interpolated over the short cell.
        let v_last = t.get(&tr, last).unwrap();
        let v0 = t.get(&tr, 0.0).unwrap();
        let mid = t.get(&tr, last + 0.5 * (len - last)).unwrap();
        assert!((mid - 0.5 * (v_last + v0)).abs() < 1e-4, "{mid} vs {v_last} {v0}");
        // The same asked from the other side of the line.
        assert_eq!(t.get(&tr, len + 0.0).map(|x| (x * 1e4).round()), Some((v0 * 1e4).round()));
    }

    #[test]
    fn a_jump_is_a_gap_not_motion_and_jitter_does_not_rewrite() {
        let tr = track();
        let mut t = SpeedTable::new(&tr);
        t.observe(&tr, 100.0, 40.0);
        t.observe(&tr, 500.0, 40.0);
        assert_eq!(t.entries(), 0, "a jump writes nothing");
        t.observe(&tr, 507.0, 40.0);
        assert!(t.get(&tr, 510.0).is_none() && t.get(&tr, 505.0).is_some());
        t.observe(&tr, 506.0, 10.0);
        t.observe(&tr, 509.0, 40.0);
        assert!((t.get(&tr, 505.0).unwrap() - 40.0).abs() < 1e-4, "no rewrite from a step back");
    }

    #[test]
    fn the_latest_lap_replaces_the_earlier() {
        let tr = track();
        let mut t = SpeedTable::new(&tr);
        t.observe(&tr, 100.0, 20.0);
        t.observe(&tr, 110.0, 20.0);
        t.observe(&tr, 100.0 + 2000.0, 30.0);
        t.observe(&tr, 110.0 + 2000.0, 30.0);
        assert!((t.get(&tr, 105.0).unwrap() - 20.0).abs() < 1e-4);
        let mut u = SpeedTable::new(&tr);
        for lap in 0..2 {
            let v = if lap == 0 { 20.0 } else { 30.0 };
            u.observe(&tr, 100.0, v);
            u.observe(&tr, 110.0, v);
            u.observe(&tr, 3000.0, v); // away
        }
        assert!((u.get(&tr, 105.0).unwrap() - 30.0).abs() < 1e-4);
    }
}
