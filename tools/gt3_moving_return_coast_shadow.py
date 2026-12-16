"""Check a bounded, non-actuating completed-route coast receipt from native replay."""
import argparse
from pathlib import Path

from gt3_moving_return_full_bound_shadow import assess, full_rows

PULSE_ACCEL = 1.0  # m/s², a single bounded command, not a tuned launch/rejoin limit
PULSE_S = 0.35
ADVANCE = 0.5 * PULSE_ACCEL * PULSE_S**2
GAIN = PULSE_ACCEL * PULSE_S


def coast(vals, receipt, road, advance, gain):
    x = vals.copy()
    x[0] += advance
    x[2] += gain
    # The caller must independently check the native route receipt before
    # treating the OffsetPath's constant extension as an owned continuation.
    x[7] = road[-1, 0] - x[0]
    near = [(cid, gap - advance, *others) for cid, gap, *others in receipt[-1]]
    return assess(x, (*receipt[:-1], near), road, 0.0)


def compare(path):
    gates = {}
    for line in path.read_text(encoding="utf8").splitlines():
        if line.startswith("release_extension,"):
            _, tick, variant, remaining, speed, request, approved, why, stock = line.split(",")
            gates[int(tick), variant] = float(remaining), approved, why, stock
    for tick, ego, vals, owner, _, receipt, road in full_rows(path):
        if ego != 10 or (tick, "pulse") not in gates:
            continue
        base = coast(vals, receipt, road, 0.0, 0.0)
        pulse = coast(vals, receipt, road, ADVANCE, GAIN)
        if base is None or pulse is None:
            continue
        min_peer = min((row[2], row[0]) for row in pulse[-1])
        receipt_owns = owner == "Engagement" and gates[tick, "pulse"][1] == "false"
        print(tick, owner, gates[tick, "native"], gates[tick, "pulse"],
              tuple(round(v, 3) for v in pulse[:5]), tuple(round(v, 3) for v in min_peer),
              receipt_owns)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("log", type=Path)
    compare(parser.parse_args().log)
