"""Read-only fail-closed native Formula source lineage vs offline stage0 root counts."""
import argparse
import json
import struct
from pathlib import Path

import numpy as np

ROW = np.dtype([
    ("root", "<i4"), ("source_index", "<i4"), ("tag", "<u4"), ("flags", "<u4"),
    ("source_fnv", "<u8"), ("face_fnv", "<u8"), ("points", "<f4", (3, 3)),
])
SUMMARY = np.dtype([
    ("root", "<i4"), ("input_count", "<i4"), ("output_count", "<i4"),
    ("input_fnv", "<u8"), ("output_fnv", "<u8"),
])


def read_lineage(path):
    raw = Path(path).read_bytes()
    magic, version, stage, n_in, n_out, roots = struct.unpack_from("<IIiiii", raw)
    assert magic == 0x474C4346 and version == 1 and 0 <= stage < 4
    assert all(0 < n < 1_000_000 for n in (n_in, n_out, roots))
    assert len(raw) == 24 + (n_in + n_out) * ROW.itemsize + roots * SUMMARY.itemsize
    a = np.frombuffer(raw, ROW, n_in, 24)
    b = np.frombuffer(raw, ROW, n_out, 24 + n_in * ROW.itemsize)
    summary = np.frombuffer(raw, SUMMARY, roots, 24 + (n_in + n_out) * ROW.itemsize)
    assert np.array_equal(summary["root"], np.arange(roots))
    for rows, field in [(a, "input_count"), (b, "output_count")]:
        assert np.isfinite(rows["points"]).all()
        assert np.all((rows["root"] >= 0) & (rows["root"] < roots))
        assert np.array_equal(np.bincount(rows["root"], minlength=roots), summary[field])
    return stage, a, b, summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("offline", type=Path)
    args = parser.parse_args()
    stage, inp, out, summary = read_lineage(args.native)
    assert stage == 0, "offline comparison expects Stage0 source root IDs"
    data = np.load(args.offline)
    root_ids = data["parent_ids"]
    roots = len(summary)
    assert np.all(summary["input_count"] == 1), "stage0 should have one input per root"
    assert np.all((root_ids >= 0) & (root_ids < roots))
    expected = np.bincount(root_ids, minlength=roots)
    native = summary["output_count"]
    diff = native - expected
    ids = np.flatnonzero(diff)
    source = np.empty(roots, dtype=ROW)
    source[inp["root"]] = inp
    print(json.dumps({
        "native_count": int(len(out)), "offline_count": int(len(root_ids)),
        "missing_native": int(np.sum(np.maximum(-diff, 0))),
        "extra_native": int(np.sum(np.maximum(diff, 0))),
        "root_count_mismatch": int(len(ids)),
        "by_tag": {
            str(int(t)): {
                "roots_mismatch": int(np.count_nonzero(diff[source["tag"] == t])),
                "triangle_delta": int(np.sum(diff[source["tag"] == t])),
            } for t in np.unique(source["tag"])
        },
        "mismatches": [{
            "root": int(i), "source_index": int(source["source_index"][i]),
            "tag": int(source["tag"][i]), "flags": int(source["flags"][i]),
            "expected": int(expected[i]), "native": int(native[i]),
            "delta": int(diff[i]), "source_fnv": f"{source['source_fnv'][i]:016x}",
            "bounds": [source["points"][i].min(axis=0).tolist(),
                       source["points"][i].max(axis=0).tolist()],
        } for i in ids],
    }, indent=2))


if __name__ == "__main__":
    main()
