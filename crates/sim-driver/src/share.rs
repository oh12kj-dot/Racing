//! A share of the road (racecraft v2, `docs/driving/DESIGN-CONTRACT.md` 3.2).
//!
//! Among other cars the driver does not hold "so many metres from the racing line": where the line
//! crosses the road such a car would leave it, or run into the car beside it. It keeps a width free
//! on the right (`R`) and on the left (`L`) and drives the racing line squeezed into the rest:
//!
//! `t = lo + R + (w - R - L) u`, with `u = (line - lo) / w` and `w = hi - lo`,
//!
//! which as an offset from the line is `q = R (1 - u) - L u`. Inside the road at every station (up to
//! the smoothing of `u` below, a few centimetres); and two cars that each leave the other `d` are
//! exactly `d` apart everywhere.
//!
//! The place `u` is taken smoothed over some 15 m each way. Squeezing the line itself would give back
//! a part of what it straightens out of the road: at a short kink a car beside another one would
//! have to turn as sharply as the road does there, where the line hardly bends at all.
//!
//! `R` and `L` move as quintics (C2 also when they are changed on the way). A third quintic carries
//! what a path taken over from another owner holds and a share cannot.

use crate::r5b::R5b;
use sim_line::{Corridor, Trajectory};
use sim_track::Track;

/// Kept free beside the white lines, over the body width: nobody drives to the centimetre [m].
pub(crate) const EDGE_KEEP_M: f64 = 0.3;
/// Spacing of the line's place on the road [m] (about: the track holds a whole number of them).
const STEP_M: f64 = 8.0;
/// Stations stored: from two behind the car to more than the longest look ahead.
const STATIONS: usize = 64;
const BEHIND: i64 = 2;
/// Two shares closer than this are the same [m].
pub(crate) const SAME_M: f64 = 0.05;

/// The bounds of the body's middle: the white lines less a little, and always the line itself.
pub(crate) fn bounds(corridor: &Corridor, t_line: f64, s: f64) -> (f64, f64) {
    between(corridor.white_bounds(s), t_line)
}

fn between((lo, hi): (f64, f64), t_line: f64) -> (f64, f64) {
    (
        (lo + EDGE_KEEP_M).min(t_line),
        (hi - EDGE_KEEP_M).max(t_line),
    )
}

/// Where the line itself lies between the right (0) and the left (1) edge, and the usable width [m].
pub(crate) fn line_place(trajectory: &Trajectory, corridor: &Corridor, s: f64) -> (f64, f64) {
    let (t, white) = trajectory.t_and_white(corridor, s);
    let (lo, hi) = between(white, t);
    let w = (hi - lo).max(1e-6);
    ((t - lo) / w, w)
}

/// Samples each way of the smoothing, [`STEP_M`] apart.
pub(crate) const SMOOTH: usize = 4;
/// Their weights from the middle outwards: a bell curve with a standard deviation of [`STEP_M`].
/// Written out, as `exp` need not give the same last bit on every platform.
const WEIGHTS: [f64; SMOOTH + 1] = [
    1.0,
    0.6065306597126334,
    0.1353352832366127,
    0.011108996538242306,
    0.00033546262790251185,
];

/// The middle of `2 * SMOOTH + 1` places, [`STEP_M`] apart, smoothed.
pub(crate) fn smoothed(u: impl Fn(usize) -> f64) -> f64 {
    let (mut sum, mut all) = (0.0, 0.0);
    for n in 0..=2 * SMOOTH {
        let w = WEIGHTS[n.abs_diff(SMOOTH)];
        sum += w * u(n);
        all += w;
    }
    sum / all
}

/// The smoothed place of the line on the road, and the usable width [m].
pub(crate) fn place(
    track: &Track,
    trajectory: &Trajectory,
    corridor: &Corridor,
    s: f64,
) -> (f64, f64) {
    let u = smoothed(|n| {
        let s = track.wrap_s(s + (n as f64 - SMOOTH as f64) * STEP_M);
        line_place(trajectory, corridor, s).0
    });
    (u, line_place(trajectory, corridor, s).1)
}

/// The two widths `(right, left)` [m].
pub(crate) type Widths = (f64, f64);

/// The widths that put a car at the offset `q` where the line is at `u` on a road `w` wide, and
/// what they cannot represent (the car is beyond the edge, or beside a line that hugs the edge).
pub(crate) fn widths_of(q: f64, u: f64, w: f64) -> (Widths, f64) {
    if q == 0.0 {
        return ((0.0, 0.0), 0.0);
    }
    let (free, right) = if q > 0.0 { (1.0 - u, true) } else { (u, false) };
    // A line close to that edge leaves the width undefined: at most what the car would need there.
    let size = (q.abs() / free.max(1e-6)).min(w).min(3.0 * q.abs());
    let rest = q - if right { size * free } else { -size * free };
    let rest = if rest.abs() < 1e-9 { 0.0 } else { rest };
    (if right { (size, 0.0) } else { (0.0, size) }, rest)
}

/// Offset of a share at a station where the line is at `u` [m].
pub(crate) fn offset((r, l): Widths, u: f64) -> f64 {
    r * (1.0 - u) - l * u
}

/// Both widths scaled to the road.
pub(crate) fn fitted((r, l): Widths, w: f64) -> Widths {
    let (r, l) = (r.max(0.0), l.max(0.0));
    let f = (w / (r + l).max(1e-9)).min(1.0);
    (r * f, l * f)
}

/// The path; see the module text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SharePath {
    start_s: f64,
    r: R5b,
    l: R5b,
    /// What is left of the path taken over (ends at 0).
    e: R5b,
    /// Index of the first stored station and the spacing.
    first: i64,
    step: f64,
    /// `u` and its first two derivatives by station.
    u: [[f32; 3]; STATIONS],
    /// The offset the widths stand for where the car is now [m].
    here: f64,
}

/// Offset, slope and bend of each part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ShareState {
    pub r: (f64, f64, f64),
    pub l: (f64, f64, f64),
    pub e: (f64, f64, f64),
}

fn table(
    track: &Track,
    trajectory: &Trajectory,
    corridor: &Corridor,
    s: f64,
) -> (i64, f64, [[f32; 3]; STATIONS]) {
    let count = (track.length() / STEP_M).round().max(1.0);
    let step = track.length() / count;
    let first = (track.wrap_s(s) / step).floor() as i64 - BEHIND;
    let raw: [f64; STATIONS + 2 * SMOOTH + 2] = std::array::from_fn(|n| {
        let k = (first + n as i64 - SMOOTH as i64 - 1).rem_euclid(count as i64);
        line_place(trajectory, corridor, k as f64 * step).0
    });
    let at = |n: i64| {
        let n = (n + 1) as usize;
        smoothed(|m| raw[n + m])
    };
    let mut u = [[0.0_f32; 3]; STATIONS];
    let (mut a, mut b) = (at(-1), at(0));
    for (n, out) in u.iter_mut().enumerate() {
        let c = at(n as i64 + 1);
        *out = [
            b as f32,
            ((c - a) / (2.0 * step)) as f32,
            ((c - 2.0 * b + a) / (step * step)) as f32,
        ];
        (a, b) = (b, c);
    }
    (first, step, u)
}

fn constant(y: f64) -> R5b {
    R5b::build_free(y, 0.0, 0.0, y, 1.0).expect("a finite constant")
}

impl SharePath {
    /// From `from` to the widths `to` over `h` [m].
    pub(crate) fn new(
        track: &Track,
        trajectory: &Trajectory,
        corridor: &Corridor,
        s: f64,
        from: ShareState,
        to: Widths,
        h: f64,
    ) -> Option<SharePath> {
        let (first, step, u) = table(track, trajectory, corridor, s);
        let go = |x: (f64, f64, f64), y: f64| R5b::build_free(x.0, x.1, x.2, y, h);
        Some(SharePath {
            start_s: track.wrap_s(s),
            r: go(from.r, to.0)?,
            l: go(from.l, to.1)?,
            e: go(from.e, 0.0)?,
            first,
            step,
            u,
            here: offset(to, f64::from(u[BEHIND as usize][0])),
        })
    }

    /// Move the stored stations along with the car; a finished path also starts here again, so that
    /// it is never half a lap old. The path itself does not change.
    pub(crate) fn follow(
        &mut self,
        track: &Track,
        trajectory: &Trajectory,
        corridor: &Corridor,
        s: f64,
    ) {
        self.here = offset(self.widths(), self.place(track, s).0);
        let n = (track.length() / self.step).round() as i64;
        let here = (track.wrap_s(s) / self.step).floor() as i64;
        if (here - self.first).rem_euclid(n) <= BEHIND + 4 {
            return;
        }
        (self.first, self.step, self.u) = table(track, trajectory, corridor, s);
        if self.is_complete(track, s) {
            let (r, l) = self.widths();
            (self.start_s, self.r, self.l, self.e) = (
                track.wrap_s(s) - 1.0,
                constant(r),
                constant(l),
                constant(0.0),
            );
        }
    }

    pub(crate) fn state(&self, track: &Track, s: f64) -> ShareState {
        let x = track.signed_delta_s(self.start_s, s);
        ShareState {
            r: self.r.eval(x),
            l: self.l.eval(x),
            e: self.e.eval(x),
        }
    }

    /// The widths at the end.
    pub fn widths(&self) -> (f64, f64) {
        (self.r.p[5], self.l.p[5])
    }

    pub(crate) fn start_s(&self) -> f64 {
        self.start_s
    }

    pub(crate) fn span(&self) -> f64 {
        self.r.h
    }

    pub(crate) fn is_complete(&self, track: &Track, s: f64) -> bool {
        track.signed_delta_s(self.start_s, s) >= self.r.h
    }

    /// The offset the car is going to, for readers that know constant offsets only: what the widths
    /// stand for at the present station. Zero only for the line.
    pub(crate) fn target(&self) -> f64 {
        if self.widths() == (0.0, 0.0) || self.here != 0.0 {
            self.here
        } else {
            1e-6
        }
    }

    /// The line's place on the road with two derivatives: a quintic between the stations.
    fn place(&self, track: &Track, s: f64) -> (f64, f64, f64) {
        let n = (track.length() / self.step).round() as i64;
        let x = track.wrap_s(s) / self.step;
        let whole = x.floor();
        let k = (whole as i64 - self.first).rem_euclid(n) as usize;
        if k + 1 >= STATIONS {
            // Behind the first station or beyond the last one: nobody looks there.
            let end = if k > n as usize - 8 { 0 } else { STATIONS - 1 };
            return (f64::from(self.u[end][0]), 0.0, 0.0);
        }
        let (a, b, h) = (self.u[k], self.u[k + 1], self.step);
        let g = |i: usize| (f64::from(a[i]), f64::from(b[i]));
        let ((p0, p1), (v0, v1), (a0, a1)) = (g(0), g(1), g(2));
        let (v0, v1, a0, a1) = (v0 * h, v1 * h, a0 * h * h, a1 * h * h);
        let d = p1 - p0;
        let c3 = 10.0 * d - 6.0 * v0 - 4.0 * v1 - 1.5 * a0 + 0.5 * a1;
        let c4 = -15.0 * d + 8.0 * v0 + 7.0 * v1 + 1.5 * a0 - a1;
        let c5 = 6.0 * d - 3.0 * (v0 + v1) - 0.5 * (a0 - a1);
        let f = x - whole;
        (
            p0 + f * (v0 + f * (0.5 * a0 + f * (c3 + f * (c4 + f * c5)))),
            (v0 + f * (a0 + f * (3.0 * c3 + f * (4.0 * c4 + f * 5.0 * c5)))) / h,
            (a0 + f * (6.0 * c3 + f * (12.0 * c4 + f * 20.0 * c5))) / (h * h),
        )
    }

    /// Offset from the line, its slope and its bend.
    pub(crate) fn eval(&self, track: &Track, s: f64) -> (f64, f64, f64) {
        let p = self.state(track, s);
        let (u, u1, u2) = self.place(track, s);
        let ((r, r1, r2), (l, l1, l2)) = (p.r, p.l);
        (
            r * (1.0 - u) - l * u + p.e.0,
            r1 * (1.0 - u) - l1 * u - (r + l) * u1 + p.e.1,
            r2 * (1.0 - u) - l2 * u - 2.0 * (r1 + l1) * u1 - (r + l) * u2 + p.e.2,
        )
    }

    /// Curvature of the path: the line's own, what the offset bends by itself, and the difference of
    /// the radius that far beside the line. (The place is smoothed, so its second difference is as
    /// good as the line's own curvature.)
    pub(crate) fn kappa(&self, track: &Track, trajectory: &Trajectory, s: f64) -> f64 {
        let (q, _, bend) = self.eval(track, s);
        let line = trajectory.t_at(s);
        let road = track.frame_at(s).curvature;
        let beside = |t: f64| road / (1.0 - road * t).max(0.5);
        trajectory.curvature_at(s) + beside(line + q) - beside(line) + bend
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_math::DetMath;

    fn road() -> (Track, Corridor, Trajectory) {
        let track = sim_track::load_track(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .unwrap();
        let corridor = Corridor::from_track(&track, 2.0, 1.0, 0.20);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        (track, corridor, trajectory)
    }

    fn held(track: &Track, tr: &Trajectory, co: &Corridor, s: f64, to: Widths) -> SharePath {
        let from = ShareState {
            r: (to.0, 0.0, 0.0),
            l: (to.1, 0.0, 0.0),
            ..ShareState::default()
        };
        SharePath::new(track, tr, co, s, from, to, 1.0).unwrap()
    }

    /// All round the track: inside the road, and two cars that leave each other a width have it
    /// everywhere, also where the line crosses the road (a constant offset has neither).
    #[test]
    fn a_share_stays_on_the_road_and_beside_its_neighbour() {
        let (track, co, tr) = road();
        let d = 2.6;
        let mut wide = [(d, 0.0), (0.0, d), (4.0, 3.0), (0.0, 0.0)]
            .map(|to| (to, held(&track, &tr, &co, 0.0, to)));
        let mut worst = 0.0_f64;
        for n in 0..(track.length() / 2.0) as usize {
            let s = 2.0 * n as f64;
            let line = tr.t_at(s);
            let (lo, hi) = bounds(&co, line, s);
            let q = wide.each_mut().map(|(_, p)| {
                p.follow(&track, &tr, &co, s);
                let e = p.eval(&track, s);
                assert!(e.1.is_finite() && e.2.abs() < 0.2, "at {s}: {e:?}");
                assert!(
                    line + e.0 > lo - 0.1 && line + e.0 < hi + 0.1,
                    "off at {s}: {e:?}"
                );
                e.0
            });
            assert_eq!(q[3], 0.0);
            worst = worst.max((q[0] - q[1] - d).abs());
        }
        assert!(worst < 0.05, "the room between the two changes by {worst}");
    }

    /// The curvature the speed is planned with is the one of the curve on the ground: over every
    /// 40 m the path turns by its integral. Within 10 %: in the hairpin the line's own curvature is
    /// off by 0.05 rad, and a path beside it bends up to 7 % more than planned.
    #[test]
    fn the_curvature_is_that_of_the_path_on_the_ground() {
        let (track, co, tr) = road();
        for to in [(2.6, 0.0), (0.0, 2.6), (4.0, 3.0)] {
            let mut p = held(&track, &tr, &co, 0.0, to);
            let n = (track.length() / 2.0) as usize - 40;
            let at: Vec<_> = (0..n)
                .map(|i| {
                    let s = 2.0 * i as f64;
                    p.follow(&track, &tr, &co, s);
                    let f = track.frame_at(s);
                    let t = tr.t_at(s) + p.eval(&track, s).0;
                    (f.position + f.lateral * t, p.kappa(&track, &tr, s))
                })
                .collect();
            let legs: Vec<_> = at.windows(2).map(|w| w[1].0 - w[0].0).collect();
            let turn = |i: usize| {
                let (a, b) = (legs[i - 1], legs[i]);
                // Left (towards +t) is positive.
                (a.z * b.x - a.x * b.z).datan2(a.x * b.x + a.z * b.z)
            };
            let mut worst = (0.0_f64, 0);
            for i in 1..n - 21 {
                let (mut ground, mut planned) = (0.0, 0.0);
                for k in i..i + 20 {
                    ground += turn(k);
                    planned += at[k].1 * 0.5 * (legs[k - 1].length() + legs[k].length());
                }
                let miss = (ground - planned).abs() - 0.1 * ground.abs();
                if miss > worst.0 {
                    worst = (miss, 2 * i);
                }
            }
            assert!(
                worst.0 < 0.03,
                "{to:?}: off by {} rad at {}",
                worst.0,
                worst.1
            );
        }
    }

    #[test]
    fn a_finished_share_is_not_a_constant_offset() {
        let (track, co, tr) = road();
        let p = held(&track, &tr, &co, 930.0, (2.6, 0.0));
        // The line goes from the right edge to the left one here.
        let q = [940.0, 1040.0].map(|s| p.eval(&track, s).0);
        assert!(q[0] > 2.0 && q[1] < 1.0, "{q:?}");
        assert!(p.is_complete(&track, 940.0));
        // Half a lap later it is still finished.
        let mut p = p;
        for n in 0..4000 {
            p.follow(&track, &tr, &co, track.wrap_s(930.0 + f64::from(n)));
        }
        assert!(p.is_complete(&track, track.wrap_s(930.0 + 3999.0)));
        assert_eq!(p.widths(), (2.6, 0.0));
    }

    #[test]
    fn widths_stand_for_the_offset_they_were_made_from() {
        for u in [0.0, 0.05, 0.3, 0.5, 0.9, 1.0] {
            for q in [-6.0, -0.4, 0.0, 0.3, 5.0] {
                let (to, rest) = widths_of(q, u, 10.0);
                assert!((offset(to, u) + rest - q).abs() < 1e-9);
                assert!(to.0 >= 0.0 && to.1 >= 0.0 && to.0 + to.1 <= 10.0);
            }
        }
        assert_eq!(fitted((8.0, 4.0), 9.0), (6.0, 3.0));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
