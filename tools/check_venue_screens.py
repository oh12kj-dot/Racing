"""Do the spectators' screens show what the recording says?

Reads the file written by -SimAppVenueScreenTrace=<csv> (FVenueScreens, venue-liveliness-2 M). Each second it
holds the ten lines drawn ("shown") and the recorded state of every car in that frame ("raw"). This tool works
the picture out again from the raw lines only: order from the recorded position, the lap from the leader's
laps, retirements and pit visits from the recorded states, and each gap by looking up when the leader was at
that car's place (interpolated between the one-second samples with the recorded speeds). It shares no code with the game.

Usage: py -I tools/check_venue_screens.py <csv> <track length m> <race laps> [gap tolerance s]
"""
import collections
import re
import sys


def main():
    path, length, race_laps = sys.argv[1], float(sys.argv[2]), int(sys.argv[3])
    tolerance = float(sys.argv[4]) if len(sys.argv) > 4 else 0.15
    shown, raw = collections.defaultdict(list), collections.defaultdict(dict)
    with open(path, encoding="utf-8") as f:
        for line in dict.fromkeys(f):  # a run without a renderer writes the same second again on every frame
            p = line.rstrip("\n").split(",")
            if p[0] == "shown":
                shown[int(p[1])].append(dict(header=p[3], pos=int(p[4]), car=int(p[5]), name=p[6], gap=p[7], state=p[8]))
            else:
                raw[int(p[1])][int(p[3])] = dict(pos=int(p[4]), laps=int(p[5]), s=float(p[6]), v=float(p[7]), run=int(p[8]), pit=int(p[9]), green=p[10] == "1")
    seconds = sorted(shown)
    errors, gaps, worst, kinds = [], 0, 0.0, collections.Counter()
    progress = {c: [(t, raw[t][c]["laps"] * length + raw[t][c]["s"], raw[t][c]["v"]) for t in seconds if c in raw[t]] for c in raw[seconds[0]]}

    def when(car, place, now):
        """Last second-sample interval in which this car first reached the place."""
        track = progress[car]
        for (t0, a, va), (t1, b, vb) in zip(track, track[1:]):
            if t1 > now + 1:
                return None
            if a < place <= b:
                # Between two samples the car follows the cubic through both places and both recorded speeds:
                # a straight line is up to 0.2 s wrong while the field accelerates off the grid.
                low, high, d = 0.0, 1.0, t1 - t0
                for _ in range(30):
                    u = 0.5 * (low + high)
                    at = (a * (1 + 2 * u) * (1 - u) ** 2 + b * u * u * (3 - 2 * u)
                          + d * (va * u * (1 - u) ** 2 - vb * u * u * (1 - u)))
                    low, high = (u, high) if at < place else (low, u)
                return t0 + d * 0.5 * (low + high)
        return None

    def bad(t, text):
        errors.append(f"{t} s: {text}")

    for t in seconds:
        rows, cars = shown[t], raw[t]
        if [r["pos"] for r in rows] != list(range(1, len(rows) + 1)) or len(rows) != min(10, len(cars)):
            bad(t, "rows are not 1..10")
        header = rows[0]["header"]
        order = sorted(cars, key=lambda c: cars[c]["pos"])
        if header == "FINAL RESULT":
            kinds["result"] += 1
            if len({r["car"] for r in rows}) != len(rows):
                bad(t, "a car is listed twice")
            # The recorded position still follows the cars after the flag; until the listed cars have finished it is the result.
            if t <= min(k for k in seconds if shown[k][0]["header"] == "FINAL RESULT") + 60 and [r["car"] for r in rows] != order[:len(rows)]:
                bad(t, f"result {[r['car'] for r in rows]} recorded {order[:len(rows)]}")
            continue
        if [r["car"] for r in rows] != order[:len(rows)]:
            bad(t, f"order {[r['car'] for r in rows]} recorded {order[:len(rows)]}")
        leader = cars[order[0]]
        if not leader["green"]:
            kinds["grid"] += 1
            if header != "STARTING GRID":
                bad(t, f"header {header} before the start")
            continue
        kinds["race"] += 1
        m = re.fullmatch(r"LAP (\d+) / (\d+)", header)
        # The recorded lap count goes up at the first crossing after the start as well.
        if not m or int(m[2]) != race_laps or int(m[1]) not in (min(leader["laps"], race_laps), min(leader["laps"] + 1, race_laps)):
            bad(t, f"header {header}, leader laps {leader['laps']}")
        for r in rows:
            c = cars[r["car"]]
            if (r["state"] == "DNF") != (c["run"] != 0):
                bad(t, f"car {r['car']} state {r['state']} recorded run state {c['run']}")
            if c["run"] == 0 and (r["state"] == "PIT") != (c["pit"] in PIT):
                bad(t, f"car {r['car']} state {r['state']} recorded pit phase {c['pit']}")
            g = re.fullmatch(r"\+(\d+\.\d+)", r["gap"])
            if r["pos"] > 1 and g:
                at = when(order[0], c["laps"] * length + c["s"], t)
                if at is not None:
                    gaps += 1
                    off = abs((t - at) - float(g[1]))
                    worst = max(worst, off)
                    if off > tolerance:
                        bad(t, f"car {r['car']} gap {r['gap']} from the recording {t - at:.2f}")
    print(f"{len(seconds)} pictures ({dict(kinds)}), {gaps} gaps compared, largest difference {worst:.3f} s, {len(errors)} errors")
    for e in errors[:25]:
        print(" ", e)
    return 1 if errors or not gaps else 0


PIT = {2, 3, 4}  # SIM_PIT_IN_LANE, SIM_PIT_STATIONARY, SIM_PIT_RELEASED

if __name__ == "__main__":
    sys.exit(main())
