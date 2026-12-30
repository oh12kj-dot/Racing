"""Check permitted source corner UV/linear RGBA affine lineage in shadow-only proof."""
import argparse
import json
import struct
from pathlib import Path

import numpy as np

from inspect_formula_native_stage_lineage import read_lineage

CORNER = np.dtype([("normal", "<f8", (3,)), ("color", "<f4", (4,)), ("uv", "<f8", (2,))])
ROW = np.dtype([("ordinal", "<i4"), ("root", "<i4"), ("source_index", "<i4"), ("corner", CORNER, (3,))])


def read_attributes(path, geometry):
    raw = Path(path).read_bytes()
    magic, version, stage, n_in, n_out = struct.unpack_from("<IIiii", raw)
    assert magic == 0x414C4346 and version == 1 and stage == geometry[0]
    assert len(raw) == 20 + (n_in + n_out) * ROW.itemsize
    a = np.frombuffer(raw, ROW, n_in, 20)
    b = np.frombuffer(raw, ROW, n_out, 20 + n_in * ROW.itemsize)
    for data, g in [(a, geometry[1]), (b, geometry[2])]:
        ordinals = data["ordinal"]
        assert np.all((ordinals >= 0) & (ordinals < len(g)))
        assert len(np.unique(ordinals)) == len(ordinals)
        assert np.array_equal(data["root"], g["root"][ordinals])
        assert np.array_equal(data["source_index"], g["source_index"][ordinals])
        for field in ("normal", "color", "uv"):
            assert np.isfinite(data["corner"][field]).all()
    return a, b


def values(rows, geometry):
    # X/Z remain fixed by all source-local stages. Y may be changed by the
    # known width field, so it is not a valid interpolation coordinate.
    xy = geometry["points"][rows["ordinal"]][..., [0, 2]].astype(float)
    return np.concatenate([xy, rows["corner"]["color"], rows["corner"]["uv"]], axis=-1)


def check(geometry, attributes):
    a, b = read_attributes(attributes, geometry)
    ai, bi = values(a, geometry[1]), values(b, geometry[2])
    roots = np.unique(a["root"])
    # Tolerances: binary positions f32 in cm, RGBA f32, UV f64.
    limits = np.array([2e-5, 2e-5, 2e-6, 2e-6, 2e-6, 2e-6, 2e-7, 2e-7])
    # Fit an affine source triangle to X,Z and UV/RGBA jointly.  The latter
    # disambiguates source lines with a degenerate XZ projected area.  Test
    # the reconstructed weighted source values, no extrapolation.
    max_res = np.zeros(8)
    failed = []
    n = 0
    for root in roots:
        original = ai[a["root"] == root]
        targets = bi[b["root"] == root].reshape(-1, 8)
        if not len(targets):
            continue
        best = np.full(len(targets), np.inf)
        best_res = np.full((len(targets), 8), np.inf)
        for t in original:
            m = ((t[1:] - t[0]) / limits).T
            betas = ((targets - t[0]) / limits) @ np.linalg.pinv(m).T
            weights = np.c_[1 - betas.sum(axis=1), betas]
            # Minimise the constrained least-squares distance on the
            # simplex: either the unconstrained interior or one of its
            # three closed edges (including vertex endpoints). This also
            # gives a valid chart for rank-deficient / skinny triangles.
            candidates = [weights]
            for i, j in ((0, 1), (1, 2), (2, 0)):
                delta = (t[j] - t[i]) / limits
                norm = delta @ delta
                u = np.clip(((targets - t[i]) / limits) @ delta / max(norm, 1e-30), 0, 1)
                w = np.zeros((len(targets), 3))
                w[:, i] = 1 - u
                w[:, j] = u
                candidates.append(w)
            for w in candidates:
                res = np.abs(w @ t - targets)
                score = np.max(res / limits, axis=1)
                score[np.min(w, axis=1) < -2e-5] = np.inf
                take = score < best
                best[take] = score[take]
                best_res[take] = res[take]
        bad = np.flatnonzero(best > 1)
        if len(bad):
            failed.append({"root": int(root), "failed_corners": len(bad),
                           "max_normalized_error": float(np.max(best[bad])) if np.isfinite(best[bad]).all() else None})
        finite = np.isfinite(best)
        if finite.any():
            max_res = np.maximum(max_res, best_res[finite].max(axis=0))
        n += len(targets)
    normals = b["corner"]["normal"]
    return {"stage": geometry[0], "input_rows": len(a), "output_rows": len(b),
            "roots": len(roots), "output_corners": n, "failed_roots": failed,
            "max_abs_residual_xz_rgba_uv": max_res.tolist(),
            "normal_length_minmax": [float(np.linalg.norm(normals, axis=-1).min()),
                                     float(np.linalg.norm(normals, axis=-1).max())] if len(b) else [],
            "passed_affine_attributes": not failed,
            "limitation": "source corner normals finite/length only, final generated flat normal not yet installed; common material source unchanged"}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("geometry", type=Path)
    p.add_argument("attributes", type=Path)
    args = p.parse_args()
    print(json.dumps(check(read_lineage(args.geometry), args.attributes), indent=2))


if __name__ == "__main__":
    main()
