# Aoyama Ring: gravel recovery in the 24-car desktop release

## What changed
A car in the existing powered gravel crawl could stay at idle with 32% throttle, no brake, negligible slip and no net movement. In the warmed production replay, front rolling resistance nearly cancelled its driven rear-wheel force. Reversing demonstrated that the car was not physically pinned, but returning to the original forward crawl recreated the stall. Unconditional extra throttle moved another outward-facing car farther away from the track.

Only an existing gravel crawl on Aoyama Ring can receive one assist per incident. It requires three seconds of a near-zero-speed, low-slip stall, a body already fully outside the white line, the nose directed toward the course, and no blocking/nearby traffic. The aid rises gradually and tapers with speed or wheel slip. Loss of the inward or traffic clearance conditions terminates the attempt. There is no reverse, pose change, extra available tyre grip, or change to the normal line, steering, braking, or drive gearing.

## Verification
Archived five-family production setup: 24 cars, five laps, seeds 1, 4 and 1812594824, identical SimAssets and venue walls. Independently rebuilt stock matched the desktop DLL traces byte-for-byte. One stock car that was beached (seed 1, car #12) re-entered aligned at 343.8 s and finished; the other two races were unchanged. The representative outward-facing beach (seed 4, car #2) was deliberately not altered.

| Measurement (three paired races) | Stock | Candidate |
| --- | ---: | ---: |
| Timed finishes | 69/72 | 70/72 |
| DNF | 2 | 1 |
| Timeouts | 1 | 1 |
| Sustained >0.5 m body-centre departures | 173 | 173 |
| Contact proxies (sampled footprint overlap) | 86 | 86 |
| Sustained pair-order passes | 99 | 99 |
| Sustained passes with both cars stable and in bounds | 47 | 47 |
| Internal AI pass-completed markers (not pair-order passes) | 9 | 8 |

Median finish-time difference was 0.00 s among matched finishers in each seed. The unmatched extra finisher shifts the median of the whole finishing set (+1.23 s in the reported seed-median statistic). The existing general gate deliberately checks for fewer deep excursions and no lost decision markers, so it does not return a pass for this focused recovery-only change; the recovery evidence is the warm re-entry and added finish with stable measured pace, passing and contact results. This is not evidence that the underlying corner-exit excursion is fixed.

The normal-control review included the five family profiles, straight-line steering residuals, brake/throttle transitions, corner entry and exit departures, traffic/contact and clean passing. A generic steering change was rejected after an induced pileup (22 DNFs in one seed). The Windows launcher smoke runs the actual Windows build with five laps and five models. The final DLL replaces only the sim-ffi module; the prior clearcoat assets, screen settings and shortcut arguments are untouched.
