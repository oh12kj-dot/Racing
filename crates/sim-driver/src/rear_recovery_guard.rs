//! Scratch opt-in only: prevent an actively recovering car sliding into a stopped peer.
use super::driver::DriverObservation;
use super::traffic_view::TrafficView;
use sim_math::Vec3;

#[derive(Clone, Copy)]
struct Body {
    id: u32,
    p: [f64; 2],
    f: [f64; 2],
    half: [f64; 2],
    v: [f64; 2],
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: [f64; 2], s: f64) -> [f64; 2] {
    [a[0] * s, a[1] * s]
}
fn right(a: [f64; 2]) -> [f64; 2] {
    [a[1], -a[0]]
}
fn norm(a: [f64; 2]) -> f64 {
    dot(a, a).sqrt()
}
fn xz(v: Vec3) -> [f64; 2] {
    [v.x, v.z]
}
fn normalize(v: [f64; 2]) -> [f64; 2] {
    mul(v, 1. / norm(v).max(1e-9))
}
fn at(p: Body, v: [f64; 2], t: f64) -> Body {
    Body {
        p: add(p.p, mul(v, t)),
        ..p
    }
}

fn gap(a: Body, b: Body) -> f64 {
    let d = sub(b.p, a.p);
    [a.f, right(a.f), b.f, right(b.f)]
        .into_iter()
        .map(|u| {
            let e = |p: Body| dot(u, p.f).abs() * p.half[0] + dot(u, right(p.f)).abs() * p.half[1];
            dot(u, d).abs() - e(a) - e(b)
        })
        .fold(f64::NEG_INFINITY, f64::max)
}
fn rear_threat(a: Body, b: Body, tangent: [f64; 2]) -> bool {
    let d = sub(b.p, a.p);
    dot(d, tangent) < 0.
        && dot(a.v, tangent) < -0.35
        && norm(b.v) < 0.25
        && dot(d, sub(a.v, b.v)) > 0.
        && (0..=32).any(|i| {
            let t = f64::from(i) * 0.025;
            gap(at(a, a.v, t), at(b, b.v, t)) <= 0.12
        })
}
fn future_forward_clear(
    a: Body,
    peers: &[Body],
    tangent: [f64; 2],
    road: impl Fn(Body) -> bool,
) -> bool {
    // Only use existing forward gear/heading, not a novel reverse escape or
    // steering choice. A current rearward velocity does not define the heading.
    if dot(a.f, tangent) < 0.45 {
        return false;
    }
    // An existing steering command may turn, so a straight centre chord
    // alone is insufficient to certify positive release clearance.
    let side = right(a.f);
    for k in [-0.24_f64, -0.12, 0., 0.12, 0.24] {
        for n in 0..=12 {
            let d = f64::from(n) * 0.25;
            let theta = k * d;
            let ego = if k == 0. {
                at(a, a.f, d)
            } else {
                Body {
                    p: add(
                        a.p,
                        add(mul(a.f, theta.sin() / k), mul(side, (1. - theta.cos()) / k)),
                    ),
                    f: add(mul(a.f, theta.cos()), mul(side, theta.sin())),
                    ..a
                }
            };
            if !road(ego)
                || peers.iter().any(|b| {
                    [0., 0.3, 0.6, 1.0, 1.5]
                        .into_iter()
                        .any(|t| gap(ego, at(*b, b.v, t)) < 0.35)
                })
            {
                return false;
            }
        }
    }
    true
}
#[derive(Default)]
pub(crate) struct RearRecoveryGuard {
    held: Option<(u32, u64)>,
    last_skip: Option<u64>,
}
impl RearRecoveryGuard {
    pub(crate) fn reset(&mut self, tick: u64, id: u32) {
        if let Some((p, start)) = self.held.take() {
            eprintln!(
                "REAR_GUARD {tick} {} RESET {} {}",
                id + 1,
                p + 1,
                tick.saturating_sub(start)
            );
        }
    }
    pub(crate) fn brake(&mut self, obs: &DriverObservation<'_>, view: &TrafficView) -> bool {
        let tick = obs.sim_tick;
        let id = obs.ego_id;
        let frame = obs.track.frame_at(obs.coord.s);
        let tangent = normalize(xz(frame.tangent));
        let yaw = obs.state.yaw();
        let ego = Body {
            id,
            p: xz(obs.state.position),
            f: [yaw.cos(), -yaw.sin()],
            half: [obs.ego_half_length, obs.ego_half_width],
            v: xz(obs.state.velocity),
        };
        let peer_id = self.held.map(|q| q.0);
        if peer_id.is_none() && (dot(ego.v, tangent) >= -0.35 || norm(ego.v) > 6.0) {
            return false;
        }
        if !view.is_complete() {
            return peer_id.is_some();
        }
        let mut peers = Vec::with_capacity(8);
        for c in view.cars() {
            let ds = obs.track.signed_delta_s(obs.coord.s, c.s);
            if ds.abs() > 24. && Some(c.id) != peer_id {
                continue;
            }
            let cf = obs.track.frame_at(c.s);
            let alpha = (-cf.tangent.z).atan2(cf.tangent.x) + c.yaw_rel;
            let cv = cf.tangent * c.s_dot + cf.lateral * c.t_dot;
            peers.push(Body {
                id: c.id,
                p: xz(obs
                    .track
                    .track_to_world(sim_track::TrackCoord::new(c.s, c.t))),
                f: [alpha.cos(), -alpha.sin()],
                half: [c.half_length, c.half_width],
                v: xz(cv),
            });
        }
        let road = |b: Body| {
            let side = right(b.f);
            for (u, v) in [(0., 0.), (1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
                let c = add(
                    b.p,
                    add(
                        mul(b.f, u * (b.half[0] + 0.15)),
                        mul(side, v * (b.half[1] + 0.15)),
                    ),
                );
                let pos = Vec3::new(c[0], obs.state.position.y, c[1]);
                let co = obs.track.world_to_track(pos, Some(obs.coord.s));
                if !obs.track.is_within_limits(co) {
                    return false;
                }
            }
            true
        };
        self.decide(tick, ego, &peers, tangent, road)
    }

    fn decide(
        &mut self,
        tick: u64,
        ego: Body,
        peers: &[Body],
        tangent: [f64; 2],
        road: impl Fn(Body) -> bool,
    ) -> bool {
        let id = ego.id;
        if let Some((p, start)) = self.held {
            let elapsed = tick.saturating_sub(start);
            if norm(ego.v) < 0.35 && future_forward_clear(ego, peers, tangent, road) {
                self.held = None;
                eprintln!("REAR_GUARD {tick} {} RELEASE {} {elapsed}", id + 1, p + 1);
                return false;
            }
            if elapsed % 30 == 0 {
                eprintln!(
                    "REAR_GUARD {tick} {} HOLD {} {elapsed} {:.3}",
                    id + 1,
                    p + 1,
                    norm(ego.v)
                );
            }
            return true;
        }
        if let Some(b) = peers.iter().find(|b| rear_threat(ego, **b, tangent)) {
            // Entry requires safe stopping and a known forward escape even under
            // the longer modeled drift: otherwise do not introduce a new hold.
            if [0.24, 0.40, 0.58]
                .into_iter()
                .all(|t| future_forward_clear(at(ego, ego.v, t), peers, tangent, &road))
            {
                self.held = Some((b.id, tick));
                eprintln!(
                    "REAR_GUARD {tick} {} START {} {:.3}",
                    id + 1,
                    b.id + 1,
                    norm(ego.v)
                );
                return true;
            }
            if self.last_skip.is_none_or(|s| tick.saturating_sub(s) >= 30) {
                self.last_skip = Some(tick);
                eprintln!(
                    "REAR_GUARD {tick} {} UNSAFE_EXIT_SKIP {} {:.3}",
                    id + 1,
                    b.id + 1,
                    norm(ego.v)
                );
            }
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn witness() -> (Body, Body) {
        (
            Body {
                id: 19,
                p: [0., 0.],
                f: [-0.96583174245, -0.25916991583],
                half: [2.151462, 1.025],
                v: [-2.198760373, -1.094000217],
            },
            Body {
                id: 14,
                p: [-6.527587685, -1.326293670],
                f: [0.99206253, 0.12574552],
                half: [2.5033165, 1.025],
                v: [0.01999794, -0.00300023],
            },
        )
    }
    #[test]
    fn frozen_recoverer_is_blocked_from_admission_when_no_forward_escape_exists() {
        let (a, b) = witness();
        let f = [1., 0.];
        assert!(rear_threat(a, b, f));
        assert!(!future_forward_clear(a, &[b], f, |_| true));
        assert!(!rear_threat(
            Body {
                v: mul(a.v, -1.),
                ..a
            },
            b,
            f
        ));
    }
    #[test]
    fn forward_aligned_backslide_has_a_positive_clearance_restart() {
        let (a, b) = witness();
        let f = [1., 0.];
        let a = Body { f: [1., 0.], ..a };
        assert!(rear_threat(a, b, f));
        assert!([0.24, 0.40, 0.58].into_iter().all(|t| future_forward_clear(
            at(a, a.v, t),
            &[b],
            f,
            |_| true
        )));
        let forward_block = Body {
            id: 21,
            p: [6., 0.],
            f: [1., 0.],
            half: b.half,
            v: [0., 0.],
        };
        assert!(!future_forward_clear(a, &[b, forward_block], f, |_| true));
        assert!(!future_forward_clear(a, &[b], f, |x| x.p[0] < 1.5));
    }
    #[test]
    fn latch_holds_until_stopped_and_releases_only_after_a_clear_restart() {
        let (a, b) = witness();
        let f = [1., 0.];
        let a = Body { f, ..a };
        let mut guard = RearRecoveryGuard::default();
        assert!(guard.decide(700, a, &[b], f, |_| true));
        assert!(guard.decide(
            719,
            Body {
                v: [-0.50, 0.],
                ..a
            },
            &[b],
            f,
            |_| true
        ));
        let settled = Body {
            v: [0., 0.],
            p: [-0.64, -0.20],
            ..a
        };
        let other = Body {
            id: 31,
            p: [6., 0.],
            f,
            half: b.half,
            v: [0., 0.],
        };
        assert!(guard.decide(728, settled, &[b, other], f, |_| true));
        assert!(!guard.decide(731, settled, &[b], f, |_| true));
        assert_eq!(guard.held, None);
    }
}
