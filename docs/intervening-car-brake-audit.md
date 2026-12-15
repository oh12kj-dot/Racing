# Formula intervening-car brake timing causal witness

Build 766c86da and a separately rejected attack-paint perturbation, F8
seed57631, projected Aoyama drivetrain/track assets. This is not a
claim that the published baseline experiences the same contact. No
changes to the user's package or routine simulation.

## Inclusion and the binding bound

The reported lead and v_safe_car are different selections. The
analysis prints each candidate while retaining native min aggregation.
In the reproduced contact between #17 and intermediate #15, #15 is
admitted as in-path and overlapping in the delayed lateral model.
Internal tick4107 (+66.45 s): adjusted bumper gap is -0.121 m,
observed leading deceleration 14.346 m/s², nearest cap58.225 km/h.
#14, farther ahead, participates by projected motion with a cap
52.880 km/h and genuinely wins the ordinary minimum. At tick4070
#15 already participates with cap89.406, #14 wins at74.480. There was
no missing-car/nearest-ID fix to make here.

The issue is earlier timing under actual braking: at tick3951 (+63.85)
ordinary expected bounds on both cars were infinite. The adapted
#15 bumper gap was42.644 m and smoothed leading deceleration34.859
m/s²; #14 ahead also braked. Ego was at full accelerator in the
native sample. The old forecast represents one response of constant
velocity followed by immediate available braking, while the controller
actually builds pedal rate from its previous value. This is a likely
timing-model mismatch, not proof that all earlier braking is safe.

## Causal A/B (targeted fixture only)

For #17/#15 within the observed phase only, compound the ordinary
minimum with a conservative bound using one further response of
observed braking on that same path. No steering, chosen control force,
grip or emergency behavior was replaced. First change at +63.85:
target315.783→220.510 km/h; final brake0→.1113. At +64.00 the brake
was.2225→.9164. At +66.45 the station gap was5.485→13.594 m.
The original +66.467 221.08 kN collision disappears. Another pair
#23/#24 later collided at +71.050 (115.87 kN), so this probe
is neither generalized safety nor release code.

## Independent clean source trials (rejected)

- V1 required two independently observed braking cars on the actual and
  predicted same lane, excluded unrelated engagement/pair exceptions,
  and retained ordinary fallback. F8/57631 by +180s true high-profile
  <60 vehicle-s 6.0→55.2; F8/42 +120s severe0→2,
  max44.25→107.31 kN; G8/66231 contact rows110→296 at +120.
- V2 acted only before existing v_safe requested braking. Both cars
  had to brake above 65% of estimated own delivery capacity, with the
  nearer car shedding at least the current excess speed in one response.
  F8/57631 stayed native through +120. F8/42 still added a
  +63.983 #12/#13 70.11 kN hit vs native max44.25 and no severe
  hits through +120; low exposure5.0→9.9 vehicle-s. Reject.

A better follow-up must account for actual brake build-up and multiple
simultaneous response envelopes; do not change peer priority to
nearest-only, remove escape maneuvers, inject a forced pedal,
or combine the unqualified policy with the paint gate.