//! Completed passes read from the cars' movement (`docs/driving/DESIGN-CONTRACT.md` 3.2c).
//!
//! With racecraft v2 on, a car goes past on a side path and the old engagement, whose decision
//! [`crate::RaceSession::passes`] used to read, stays idle. This watches the race distance
//! instead: a pass is complete when a car whose body was clear behind another has been clear ahead
//! of it for [`HELD_S`]. Read-only: nothing here reaches a driver, race control or the physics.

/// The passer has to stay clear ahead this long [s].
const HELD_S: f64 = 1.0;
/// Sorting-out right after the start is not a list of passes [s] (as `tools/driving_metrics.py`).
const OPENING_S: f64 = 60.0;
/// Going past a car slower than this is not a pass [m/s].
const LEAST_MPS: f64 = 10.0 / 3.6;
/// The sim ticks between two looks.
const EVERY: u64 = 6;
/// No car drives this far between two looks [m]: its lap count and its place disagree, because it
/// has gone back over the line (the count never goes down) or over it again.
const JUMP_M: f64 = 100.0;

/// One car as the watch sees it.
#[derive(Clone, Copy)]
pub(crate) struct Seen {
    /// Race distance: laps and the distance from the line [m].
    pub distance: f64,
    /// Half the body length [m].
    pub half: f64,
    /// Forward speed [m/s].
    pub speed: f64,
    /// Racing: on the track, not retired, not called to the pits or in the lane.
    pub racing: bool,
}

/// What one pair of cars has settled on. `true` is the car with the lower number.
#[derive(Clone, Copy, Default)]
struct Pair {
    /// The car that was last clear ahead for [`HELD_S`].
    settled: Option<bool>,
    /// The car clear ahead now, and since which tick.
    ahead: Option<(bool, u64)>,
}

/// The state of every pair.
#[derive(Default)]
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct PassWatch {
    pairs: Vec<Pair>,
    /// Race distance of every car at the last look [m].
    last: Vec<f64>,
}

impl PassWatch {
    /// One look at the field; returns the passes completed now as `(passer, passed)`.
    pub fn look(
        &mut self,
        tick: u64,
        since_green: u64,
        hz: f64,
        cars: &[Seen],
    ) -> Vec<(usize, usize)> {
        let mut done = Vec::new();
        if tick % EVERY != 0 {
            return done;
        }
        let n = cars.len();
        self.pairs.resize(n * n, Pair::default());
        self.last.resize(n, f64::NAN);
        let jumped: Vec<bool> = (cars.iter().zip(&mut self.last))
            .map(|(c, last)| (c.distance - std::mem::replace(last, c.distance)).abs() > JUMP_M)
            .collect();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (cars[i], cars[j]);
                let pair = &mut self.pairs[i * n + j];
                let ahead = a.distance - b.distance;
                if !a.racing || !b.racing || jumped[i] || jumped[j] || !ahead.is_finite() {
                    *pair = Pair::default();
                    continue;
                }
                if ahead.abs() < a.half + b.half {
                    pair.ahead = None; // side by side: nothing is settled anew
                    continue;
                }
                let first = ahead > 0.0;
                let since = match pair.ahead {
                    Some((who, since)) if who == first => since,
                    _ => tick,
                };
                pair.ahead = Some((first, since));
                if pair.settled == Some(first) || ((tick - since) as f64) < HELD_S * hz {
                    continue;
                }
                let new = pair.settled.replace(first).is_some();
                let (passer, passed) = if first { (i, j) } else { (j, i) };
                if new && cars[passed].speed > LEAST_MPS && since_green as f64 >= OPENING_S * hz {
                    done.push((passer, passed));
                }
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(path: impl Fn(u64) -> (f64, bool), start: u64) -> Vec<(usize, usize, u64)> {
        let mut w = PassWatch::default();
        let mut out = Vec::new();
        for tick in 0..1200 {
            let (gap, racing) = path(tick);
            let car = |distance, racing| Seen {
                distance,
                half: 2.3,
                speed: 50.0,
                racing,
            };
            let cars = [car(1000.0 + gap, racing), car(1000.0, true)];
            for (i, j) in w.look(tick, start + tick, 60.0, &cars) {
                out.push((i, j, tick));
            }
        }
        out
    }

    #[test]
    fn a_pass_is_reported_once_and_only_when_held() {
        // Behind, level, clear ahead from tick 300 on.
        let clean = |t: u64| (-10.0 + 0.05 * t as f64, true);
        let got = run(clean, 3600);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].0, got[0].1), (0, 1));
        assert!((350..380).contains(&got[0].2), "{got:?}");
        // In the opening minute, or through the pits, it is not in the list.
        assert!(run(clean, 0).is_empty());
        assert!(run(|t| (clean(t).0, t < 200 || t > 280), 3600).is_empty());
        // Ahead for half a second and level again: not completed.
        assert!(run(
            |t| (if (300..330).contains(&t) { 6.0 } else { -6.0 }, true),
            3600
        )
        .is_empty());
    }

    /// The lap count never goes down, so a car that rolls back over the line jumps almost a lap
    /// ahead of the field by its race distance, and back when it crosses again.
    #[test]
    fn rolling_back_over_the_line_passes_nobody() {
        let back = |t: u64| {
            (
                if (300..700).contains(&t) {
                    4130.0
                } else {
                    -8.0
                },
                true,
            )
        };
        assert!(run(back, 3600).is_empty(), "{:?}", run(back, 3600));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
