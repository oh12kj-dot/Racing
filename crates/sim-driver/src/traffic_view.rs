//! [`TrafficView`] — the one perception channel for other cars (ADR-0011 §1).
//!
//! Built every Driver tick from the delayed all-car [`TrafficSnapshot`]: exactly the
//! perception delay, the ego excluded, and the per-car perception noise of the
//! driver (`spatial_awareness`). Every consumer reads it: the interaction law
//! ([`crate::interaction`]), Avoidance, Engagement, the Yield machine and gates G/T.
//!
//! The noisy cars keep the [`NeighbourTruth`] form (absolute station `s`), so the
//! consumers that already read a snapshot keep their types; the relative form
//! ([`PerceivedCar`], `ds` from the ego) is derived on demand.
//!
//! Noise draws come from the **existing Perception stream** ([`crate::Perception`]):
//! after the ego's own noise of the tick, one low-passed draw of five components per
//! car, in ascending car-id order. A tick without other cars (a solo run, or an
//! incomplete snapshot) draws nothing, so single-car runs are bitwise unchanged.

use crate::perception::{NeighbourTruth, PerceivedCar, PERCEPTION_NOISE_TAU};
use crate::snapshot::TrafficSnapshot;
use crate::SIM_DT;
use sim_math::{approach_exponential, Rng};
use sim_track::Track;

/// Number of noisy components per car: `ds`, `t`, `s_dot`, `t_dot`, `yaw_rel`.
const COMPONENTS: usize = 5;

/// The ego's perceived view of the other cars at one Driver tick.
#[derive(Clone, Debug, PartialEq)]
pub struct TrafficView {
    snapshot: TrafficSnapshot,
    ego_s: f64,
}

impl TrafficView {
    /// A view without data (before the first tick).
    pub fn empty() -> TrafficView {
        TrafficView {
            snapshot: TrafficSnapshot::incomplete(0, crate::SnapshotIssue::SampleMissing),
            ego_s: 0.0,
        }
    }

    /// Every other car is present exactly once and valid (see [`TrafficSnapshot`]).
    pub fn is_complete(&self) -> bool {
        self.snapshot.is_complete()
    }

    /// The perceived cars in the snapshot form (noisy, sorted by id; empty unless complete).
    pub fn snapshot(&self) -> &TrafficSnapshot {
        &self.snapshot
    }

    /// The perceived cars, absolute stations, sorted by id.
    pub fn cars(&self) -> &[NeighbourTruth] {
        self.snapshot.cars()
    }

    /// This view held for one more tick (ADR-0011 audit N3): every car moves on along the
    /// track at its perceived speed (constant-speed dead reckoning, lateral position
    /// held), and the view refers to the ego's current station `ego_s`. The snapshot age
    /// is unchanged, so the gates read it as a view of the same delay.
    pub(crate) fn dead_reckoned_one_tick(&self, ego_s: f64, track: &Track) -> TrafficView {
        TrafficView {
            snapshot: self.snapshot.advanced(1, |c| NeighbourTruth {
                withdrawn: false,
                s: track.wrap_s(c.s + c.s_dot * SIM_DT),
                ..*c
            }),
            ego_s,
        }
    }

    /// The ego's perceived station the relative quantities refer to [m].
    pub fn ego_s(&self) -> f64 {
        self.ego_s
    }

    /// One car in the ego-relative form (`ds` positive ahead).
    pub fn relative(&self, c: &NeighbourTruth, track: &Track) -> PerceivedCar {
        PerceivedCar {
            id: c.id,
            ds: track.signed_delta_s(self.ego_s, c.s),
            t: c.t,
            s_dot: c.s_dot,
            t_dot: c.t_dot,
            yaw_rel: c.yaw_rel,
            half_length: c.half_length,
            half_width: c.half_width,
        }
    }

    /// Every perceived car in the ego-relative form, in id order.
    pub fn relative_cars<'a>(
        &'a self,
        track: &'a Track,
    ) -> impl Iterator<Item = PerceivedCar> + 'a {
        self.snapshot.cars().iter().map(|c| self.relative(c, track))
    }

    /// The perceived car `id` in the ego-relative form.
    pub fn car(&self, id: u32, track: &Track) -> Option<PerceivedCar> {
        self.snapshot
            .cars()
            .iter()
            .find(|c| c.id == id)
            .map(|c| self.relative(c, track))
    }
}

/// Low-passed perception noise of the other cars, one state per car id.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct TrafficNoise {
    sigma: [f64; COMPONENTS],
    state: Vec<[f64; COMPONENTS]>,
}

impl TrafficNoise {
    /// `sigma` is the standard deviation of `[ds, t, s_dot, t_dot, yaw_rel]` at
    /// `spatial_awareness = 0` scaled by `1 - spatial_awareness` (a zero standard
    /// deviation still consumes its draws, like the ego's own noise).
    pub(crate) fn new(sigma: [f64; COMPONENTS]) -> TrafficNoise {
        TrafficNoise {
            sigma,
            state: Vec::new(),
        }
    }

    /// The noisy view of `raw` for an ego at station `ego_s`. An incomplete snapshot
    /// gives an empty (incomplete) view and forgets every noise state.
    pub(crate) fn perceive(
        &mut self,
        raw: &TrafficSnapshot,
        ego_s: f64,
        track: &Track,
        rng: &mut Rng,
    ) -> TrafficView {
        if !raw.is_complete() {
            for st in &mut self.state {
                *st = [0.0; COMPONENTS];
            }
            return TrafficView {
                snapshot: raw.clone(),
                ego_s,
            };
        }
        let sigma = self.sigma;
        let state = &mut self.state;
        let snapshot = raw.map_cars(|c| {
            let id = c.id as usize;
            if state.len() <= id {
                state.resize(id + 1, [0.0; COMPONENTS]);
            }
            let st = &mut state[id];
            for (k, x) in st.iter_mut().enumerate() {
                let target = rng.normal(0.0, sigma[k].max(f64::MIN_POSITIVE));
                *x = approach_exponential(*x, target, PERCEPTION_NOISE_TAU, SIM_DT);
            }
            NeighbourTruth {
                withdrawn: false,
                s: track.wrap_s(c.s + st[0]),
                t: c.t + st[1],
                speed: (c.speed + st[2]).max(0.0),
                id: c.id,
                s_dot: c.s_dot + st[2],
                t_dot: c.t_dot + st[3],
                yaw_rel: c.yaw_rel + st[4],
                half_length: c.half_length,
                half_width: c.half_width,
            }
        });
        TrafficView { snapshot, ego_s }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::SnapshotBuffer;
    use sim_track::load_track;
    use std::path::PathBuf;

    fn track() -> Track {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        load_track(path).expect("bundled circuit loads")
    }

    fn car(id: u32, s: f64) -> NeighbourTruth {
        NeighbourTruth {
            withdrawn: false,
            s,
            t: 0.3 * id as f64,
            speed: 40.0 + id as f64,
            id,
            s_dot: 40.0 + id as f64,
            t_dot: 0.1,
            yaw_rel: 0.02,
            half_length: 2.4,
            half_width: 0.95,
        }
    }

    fn raw(n: u32) -> TrafficSnapshot {
        let mut b = SnapshotBuffer::new(0);
        let list: Vec<_> = (0..n).map(|i| car(i, 100.0 + 10.0 * i as f64)).collect();
        b.push(0, 0, n, &list);
        b.snapshot(0)
    }

    #[test]
    fn zero_sigma_is_the_delayed_snapshot_but_still_consumes_draws() {
        let track = track();
        let raw = raw(4);
        let mut noise = TrafficNoise::new([0.0; COMPONENTS]);
        let mut rng = Rng::from_seed(5);
        let mut probe = Rng::from_seed(5);
        let view = noise.perceive(&raw, 100.0, &track, &mut rng);
        assert!(view.is_complete());
        assert_eq!(view.cars().len(), 3);
        for (a, b) in view.cars().iter().zip(raw.cars()) {
            assert_eq!(a.s.to_bits(), b.s.to_bits());
            assert_eq!(a.t.to_bits(), b.t.to_bits());
            assert_eq!(a.s_dot.to_bits(), b.s_dot.to_bits());
        }
        // 3 cars x 5 components x 2 uniforms.
        for _ in 0..30 {
            probe.next_f64();
        }
        assert_eq!(rng.next_f64().to_bits(), probe.next_f64().to_bits());
    }

    #[test]
    fn a_tick_without_other_cars_or_data_draws_nothing() {
        let track = track();
        let mut noise = TrafficNoise::new([1.0; COMPONENTS]);
        let mut rng = Rng::from_seed(9);
        let mut probe = Rng::from_seed(9);
        // Solo race: complete, no cars.
        let solo = raw(1);
        assert!(solo.is_complete() && solo.cars().is_empty());
        let view = noise.perceive(&solo, 100.0, &track, &mut rng);
        assert!(view.is_complete() && view.cars().is_empty());
        // Incomplete snapshot.
        let none = TrafficSnapshot::incomplete(3, crate::SnapshotIssue::SampleMissing);
        let view = noise.perceive(&none, 100.0, &track, &mut rng);
        assert!(!view.is_complete() && view.cars().is_empty());
        assert_eq!(rng.next_f64().to_bits(), probe.next_f64().to_bits());
    }

    #[test]
    fn noise_is_deterministic_low_passed_and_per_car_in_id_order() {
        let track = track();
        let raw = raw(5);
        let sigma = [2.0, 0.25, 1.0, 0.2, 0.05];
        let run = |seed: u64| {
            let mut noise = TrafficNoise::new(sigma);
            let mut rng = Rng::from_seed(seed);
            (0..200)
                .map(|_| noise.perceive(&raw, 100.0, &track, &mut rng))
                .collect::<Vec<_>>()
        };
        let a = run(11);
        let b = run(11);
        assert_eq!(a, b, "same seed, same view");
        assert_ne!(a, run(12), "a different seed changes the noise");
        // Perceived ds differs from the truth, stays bounded and is continuous (low-passed).
        let mut max_step: f64 = 0.0;
        let mut max_err: f64 = 0.0;
        for w in a.windows(2) {
            let d0 = w[0].car(1, &track).unwrap().ds;
            let d1 = w[1].car(1, &track).unwrap().ds;
            max_step = max_step.max((d1 - d0).abs());
            max_err = max_err.max((d1 - 10.0).abs());
        }
        assert!(max_err > 0.05, "noise is applied ({max_err})");
        assert!(max_err < 10.0);
        assert!(max_step < 1.5, "low-passed, not white ({max_step})");
        // Identity and dimensions carry no noise.
        for c in a[100].cars() {
            assert_eq!((c.half_length, c.half_width), (2.4, 0.95));
        }
    }

    #[test]
    fn an_incomplete_snapshot_forgets_the_noise_state() {
        let track = track();
        let raw = raw(3);
        let sigma = [2.0, 0.25, 1.0, 0.2, 0.05];
        let mut noise = TrafficNoise::new(sigma);
        let mut rng = Rng::from_seed(1);
        for _ in 0..50 {
            noise.perceive(&raw, 100.0, &track, &mut rng);
        }
        let none = TrafficSnapshot::incomplete(0, crate::SnapshotIssue::Missing);
        noise.perceive(&none, 100.0, &track, &mut rng);
        assert!(noise.state.iter().all(|s| *s == [0.0; COMPONENTS]));
    }

    #[test]
    fn relative_form_is_signed_ahead_positive() {
        let track = track();
        let raw = raw(3);
        let mut noise = TrafficNoise::new([0.0; COMPONENTS]);
        let mut rng = Rng::from_seed(2);
        let view = noise.perceive(&raw, 115.0, &track, &mut rng);
        let ds: Vec<_> = view.relative_cars(&track).map(|c| (c.id, c.ds)).collect();
        assert_eq!(ds, vec![(1, -5.0), (2, 5.0)]);
        assert!(view.car(7, &track).is_none());
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
