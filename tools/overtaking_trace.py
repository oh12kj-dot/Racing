"""Summarize PB2_OVERTAKE_TRACE runs. A sampled blocker is evidence of the active rule,
not evidence that removing it would produce a pass. Use --car and --opponent for a replay.
"""

import argparse
from collections import Counter
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Sample:
    tick: int
    ego: int
    nearest: int
    opponent: int
    station: float
    distance: float
    speed: float
    phase: str
    decision: str
    setup: str
    return_block: str
    raw: str

    @classmethod
    def parse(cls, line: str):
        fields = line.split()
        _, tick, ego, nearest, opponent, _, station, distance, _, speed = fields[:10]
        phase, decision, setup = fields[14:17]
        tail = fields[17:]
        return cls(int(tick), int(ego), int(nearest), int(opponent), float(station),
                   float(distance), float(speed), phase, decision, setup, tail[0] if tail else "-", line.rstrip())


EVENTS = {
    "attack_committed", "setup_committed", "alongside_entered", "pass_completed",
    "abort_anomalous", "abort_turn_in", "abort_conflict", "abort_returned",
    "opponent_lost", "release_checked",
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    parser.add_argument("--car", type=int)
    parser.add_argument("--opponent", type=int)
    parser.add_argument("--station", nargs=2, type=float, metavar=("FROM", "TO"))
    parser.add_argument("--max-time-gap", type=float, metavar="SECONDS",
                        help="Filter by instantaneous center distance divided by ego speed")
    parser.add_argument("--timeline", action="store_true")
    args = parser.parse_args()

    events = Counter()
    decisions = Counter()
    setups = Counter()
    returns = Counter()
    exposure = Counter()
    previous = {}
    rows = 0
    for path in args.logs:
        previous.clear()
        with path.open(encoding="utf-8-sig", errors="replace") as stream:
            for line in stream:
                if not line.startswith("OVERTAKE "):
                    continue
                current = Sample.parse(line)
                rows += 1
                old = previous.get(current.ego)
                previous[current.ego] = current
                if old and matches(old, args):
                    # The runner samples every second and emits transitions between samples.
                    ticks = max(0, min(60, current.tick - old.tick))
                    if ticks:
                        nearby = old.nearest >= 0
                        engaged = old.phase != "None" or old.decision.startswith("release_")
                        exposure["total"] += ticks
                        exposure["nearby"] += ticks if nearby else 0
                        if nearby or engaged:
                            decisions[(old.phase, old.decision)] += ticks
                            if old.setup != "-":
                                setups[old.setup] += ticks
                            if old.return_block != "-":
                                returns[old.return_block] += ticks
                if matches(current, args):
                    if current.decision in EVENTS and (old is None or
                            (old.decision, old.opponent) != (current.decision, current.opponent)):
                        events[current.decision] += 1
                    if args.timeline:
                        print(f"{path.name} {current.raw}")

    if not rows:
        parser.error("No trace rows. Rerun with PB2_OVERTAKE_TRACE=1 and capture stdout as UTF-8.")
    print(f"Trace rows: {rows}")
    print(f"Exposure: {exposure['nearby'] / 60:.1f} of {exposure['total'] / 60:.1f} car-seconds with a nearby car")
    print("Events (transition counts):")
    for event in sorted(EVENTS):
        print(f"  {event:22} {events[event]:8}")
    print("Time with a nearby car or engagement (pair-seconds, summed across cars):")
    for (phase, decision), ticks in decisions.most_common():
        print(f"  {phase:17} {decision:28} {ticks / 60:9.1f}")
    if setups:
        print("Set-up branch refusals (pair-seconds, can precede a regular commit check):")
        for reason, ticks in setups.most_common():
            print(f"  {reason:22} {ticks / 60:9.1f}")
    if returns:
        print("Return blockers (pair-seconds):")
        for reason, ticks in returns.most_common():
            print(f"  {reason:22} {ticks / 60:9.1f}")


def matches(sample: Sample, args) -> bool:
    opponent = sample.opponent if sample.opponent >= 0 else sample.nearest
    gap_matches = args.max_time_gap is None or (
        sample.speed > 0.0 and 0.0 < sample.distance <= sample.speed * args.max_time_gap)
    return (gap_matches and (args.car is None or args.car == sample.ego)
            and (args.opponent is None or args.opponent == opponent)
            and (args.station is None or args.station[0] <= sample.station <= args.station[1]))


if __name__ == "__main__":
    main()
