"""Frozen local ROAD strip-clearance contract; no simulator state is changed.

Coordinates: forward s, transverse t, angle from the tangent. Short local
windows are selected where a Frenet approximation is valid. The fixtures use
measured velocities/poses (documented inline) and a local replay, not a claim
of reconstructing solver impulse or exact continuous track trajectory.
"""
from dataclasses import dataclass
from math import cos, sin
import unittest


@dataclass(frozen=True)
class Footprint:
    s: float
    t: float
    yaw: float
    length: float
    width: float

    def axes(self):
        u = (cos(self.yaw), sin(self.yaw))
        return u, (-u[1], u[0])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1]


def overlap(a: Footprint, b: Footprint) -> bool:
    """Same time, two oriented physical rectangular footprints, no merge margin."""
    u, v = a.axes()
    p, q = b.axes()
    separation = (b.s - a.s, b.t - a.t)
    for axis in (u, v, p, q):
        ra = (abs(dot(u, axis)) * a.length + abs(dot(v, axis)) * a.width) / 2.0
        rb = (abs(dot(p, axis)) * b.length + abs(dot(q, axis)) * b.width) / 2.0
        if abs(dot(separation, axis)) >= ra + rb:
            return False
    return True


def first_conflict(ego, peers, seconds=0.75, sample_rate=120):
    """All candidate/occupied volumes are compared at matching clock samples."""
    for step in range(1 + round(seconds * sample_rate)):
        t = min(seconds, step / sample_rate)
        if any(overlap(ego(t), peer(t)) for peer in peers):
            return t
    return None


def move(s0, t0, v, vt, yaw, length=4.65, width=1.91):
    return lambda time: Footprint(s0 + v * time, t0 + vt * time, yaw, length, width)


def choose_route(current, alternatives, competing):
    """The existing occupant keeps its strip; entering uses a certified route.

    No arbitrary pace advantage goes to either actor. If all candidates would
    overlap an existing commitment, route selection does not waive the braking
    solver by pretending one selected lane is free.
    """
    survivors = ((name, route) for name, route in [current, *alternatives]
                 if first_conflict(route, competing) is None)
    return next(survivors, (None, None))[0]


class Contract(unittest.TestCase):
    def test_pulling_ahead_does_not_clear_a_crossover_while_bodies_overlap(self):
        # V15 #10/#11 delayed witness at tick 2400; transverse motion can catch
        # another body even though the car entering is pulling away along s.
        held = move(0.0, -0.02, 26.46, 0.0, 0.0)
        # The next measured frame at impact is 0.40s later (17 ticks of
        # observation lag plus 7 ticks to impact). Relative chord distance is
        # 3.90m and t=-1.39 there. Do not replace that recorded lateral sweep
        # with perfect constant velocities and conclude the footprint is safe.
        def fore_s(seconds):
            return 2.54 + 26.46 * seconds + (3.90 - 2.54) * seconds / 0.40

        def cutin(seconds):
            t = -3.49 + 4.41 * seconds + 2.10 * seconds ** 2
            return Footprint(fore_s(seconds), t, 0.22, 4.65, 1.91)

        def parallel(seconds):
            return Footprint(fore_s(seconds), -3.49, 0.0, 4.65, 1.91)
        self.assertIsNotNone(first_conflict(cutin, [held]))
        self.assertIsNone(first_conflict(parallel, [held]))
        self.assertEqual(choose_route(("nominal", cutin), [("hold", parallel)], [held]), "hold")

    def test_active_crossover_cannot_keep_the_same_right_of_way(self):
        # V17 #18/#21 body trace at tick 2595, then t-dot grows in the existing
        # path. Rotate the newcomer; it can hit a held car at 2.5m of lateral
        # centre distance even though the unrotated half-width sum is ~1.85m.
        def active(time):
            return Footprint(33.884*time - 3.5*time*time,
                             -4.224 + 4.299*time + 1.65*time*time,
                             0.219 + 0.16*time, 4.66, 1.91)
        held = move(5.165, 1.652, 23.596, 0.0, 0.0, 4.39, 1.80)
        # A physically distinct alternative; actual solver must certify the
        # transition and braking constraints before this route can be applied.
        stop_side = lambda t: Footprint(33.884*t - 3.5*t*t, -4.224+min(t,0.4)*1.8,
                                       0.219*max(0.0,1.0-2.0*t), 4.66, 1.91)
        self.assertIsNotNone(first_conflict(active, [held]))
        self.assertIsNone(first_conflict(stop_side, [held]))
        self.assertEqual(choose_route(("continue", active), [("settle", stop_side)], [held]), "settle")

    def test_clear_parallel_remains_free_even_when_reference_is_shared(self):
        ego = move(0.0, -3.10, 32.0, 0.0, 0.0)
        neighbor = move(1.80, 0.0, 29.0, 0.0, 0.0)
        self.assertIsNone(first_conflict(ego, [neighbor]))
        self.assertEqual(choose_route(("current", ego), [], [neighbor]), "current")

    def test_certified_admission_can_leave_a_different_scenario_crossover(self):
        # V19 #12/#13 at tick 2395 through collision tick 2421.
        # #12 has no explicit line owner: the reference itself crosses #13's
        # occupied strip, so checking explicit lane changes alone misses it.
        def scenario(time):
            return Footprint(33.29*time - 3.75*time*time,
                             -4.314 + 4.08*time + 1.83*time*time,
                             0.228+0.24*time, 4.65, 1.91)
        held = move(6.091, 0.216, 23.96, 0.002, 0.0)
        self.assertIsNotNone(first_conflict(scenario, [held]))
        self.assertIsNone(choose_route(("nominal", scenario), [], [held]))

    def test_same_strip_requests_braking_if_there_is_no_clear_alternative(self):
        ego = move(0.0, -3.10, 36.0, 0.0, 0.0)
        leader = move(7.0, -3.05, 24.0, 0.0, 0.0)
        self.assertIsNotNone(first_conflict(ego, [leader]))
        self.assertIsNone(choose_route(("current", ego), [], [leader]))


if __name__ == "__main__":
    unittest.main(verbosity=2)
