"""Validate the opt-in same-state GT3 route witness; never run in the driving loop."""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import re
import sys

def records(path, prefix):
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith(prefix):
            yield dict(re.findall(r"(\w+)=(\S+)", line))

def main(data):
    original = data / "routediag1-G5-40493.csv"
    shadow = data / "shadowage-G5-40493.csv"
    assert sha256(original.read_bytes()).digest() == sha256(shadow.read_bytes()).digest()
    with shadow.open("rb") as f:
        assert sum(1 for _ in f) == 129_601
    log = data / "shadowage.err"
    samples = list(records(log, "settledshadow "))
    physical = {int(r["tick"]): r for r in records(log, "settled_hold ")}
    assert len(samples) == 105
    counts = Counter((s["decision"], s["setup"]) for s in samples)
    assert counts == Counter({
        ("insufficient_run", "distance"): 31, ("setup_committed", "-"): 5,
        ("insufficient_run", "traffic"): 53, ("insufficient_run", "setup_window"): 16,
    })
    gates = {}
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        if not line.startswith("gtaudit_t "):
            continue
        m = re.search(r"s=([\d.]+) gapage=Some\((\d+)\).*cases=\[(.*)]$", line)
        assert m is not None
        alternatives = {
            int(extra): (reason, int(peer) + 1 if peer else None)
            for extra, reason, peer in re.findall(
                r"\((\d+), (Ok|Conflict(?: \{ car: (\d+) \})?),", m.group(3)
            )
        }
        assert set(alternatives) == {0, 1, 2, 3, 5, 8}
        gates[m.group(1)] = (int(m.group(2)), alternatives)
    positives = [s for s in samples if s["decision"] == "setup_committed"]
    assert [int(x["tick"]) for x in positives] == list(range(4755, 4760))
    for x in positives:
        p = physical[int(x["tick"])]
        assert float(x["v"]) - float(x["peer_v"]) < -3.0  # genuine receding original rival
        assert x["requested"] == "Some(3.0)"
        assert float(p["remaining"]) > 105 and float(p["seconds"]) > 1.7
        assert float(p["excursion"]) < .154 and float(p["dyaw"]) < .00218
        assert float(p["dkappa"]) < .000045 and float(p["paint"]) > 1.04
        assert .35 < float(p["realised_error"]) < .42  # retain actual tracking error
        age, v = gates[x["s"]]
        assert age == 16 and all(v[e][0] == "Ok" for e in (0, 1, 2, 3, 5))
        if x is not positives[-1]:
            assert v[8][0] == "Ok"
        else:
            assert v[8][1] == 23  # five windows, fifth alone sensitive to +8 age
    negative = next(s for s in samples if s["tick"] == "4760")
    assert negative["decision"] == "insufficient_run" and negative["setup"] == "traffic"
    assert all(v[1] == 23 for v in gates[negative["s"]][1].values())
    print("GT3 G5/40493: exact read-only parity, five bounded settled-route approvals, next occupied corridor rejected.")

if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/exp"))
