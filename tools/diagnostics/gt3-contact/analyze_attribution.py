import csv
import itertools
from pathlib import Path
from collections import defaultdict
import sys

folder = Path(__file__).parent
for name in sys.argv[1:]:
    pairs = defaultdict(list)
    with (folder / (name + "-attribution.csv")).open() as stream:
        for row in csv.DictReader(stream):
            pairs[(int(row["first"]), int(row["second"]))].append(
                (int(row["tick"]), float(row["depth"]), float(row["normal_closing"])))
    for stride in (1, 3):
        intervals = []
        for pair, rows in pairs.items():
            by_tick = {row[0]: row for row in rows}
            above = [row[0] for row in rows if row[0] % stride == 0 and row[1] > .05]
            for _, seq in itertools.groupby(enumerate(above), key=lambda entry: entry[1] - stride * entry[0]):
                ticks = [tick for _, tick in seq]
                start, end = ticks[0], ticks[-1]
                body_start, body_end = start, end
                while by_tick.get(body_start - 1, (0, 0))[1] > 0:
                    body_start -= 1
                while by_tick.get(body_end + 1, (0, 0))[1] > 0:
                    body_end += 1
                peak = max((by_tick[tick] for tick in ticks), key=lambda row: row[1])
                intervals.append((start, end, *pair, peak[1], peak[0], by_tick[start][2], body_start, body_end, by_tick[body_start][2]))
        intervals.sort()
        bodies = sorted({(bs,be,a,b) for _,_,a,b,_,_,_,bs,be,_ in intervals})
        print(name, "stride", stride, "threshold starts", len(intervals), "continuous body contacts", len(bodies))
        print("pair start..end | peak cm @ time | duration ms | normal closing at 5cm and body start m/s | body contact bounds")
        for start,end,a,b,depth,peak,closing,bs,be,bc in intervals:
            print(f"{a:2}-{b:2} {start/60:8.3f}..{end/60:8.3f} {100*depth:6.2f} @{peak/60:8.3f} {(end-start+stride)*1000/60:6.1f} {closing:7.3f} {bc:7.3f} {bs/60:8.3f}..{be/60:8.3f}")
        print("positive seconds:", sum(row[0]%stride==0 and row[1]>0 for rows in pairs.values() for row in rows)*stride/60)
        print("threshold seconds:", sum(row[0]%stride==0 and row[1]>.05 for rows in pairs.values() for row in rows)*stride/60)
        last_body = {}
        for bs,be,a,b in bodies:
            previous = last_body.get((a,b))
            if previous is not None:
                gap = bs - previous - 1
                if gap <= 60:
                    print(f"repeat pair {a}-{b} separated by {gap/60:.3f}s at {bs/60:.3f}s")
            last_body[(a,b)] = be
