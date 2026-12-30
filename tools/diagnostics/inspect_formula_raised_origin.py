"""Validate typed AX26 source origin export and emit exact range metadata."""
import argparse
import json
from pathlib import Path
import struct

import numpy as np

ROLES = ("NoseHull", "Cowl", "LowerPod", "UpperPod", "IntakeLip", "IntakeInner",
         "Rail", "Liner", "LegacyCushion", "LegacyBack", "LegacyShoulder",
         "LegacyHarness", "Column", "HaloRearRod", "HaloRing", "HaloPillar",
         "HaloAccent", "RollLight", "RearTub", "EngineCover", "DorsalTrim",
         "AirboxLip", "AirboxSkin", "AirboxMouth", "AirboxBrace", "RollSupport",
         "RollAccent")
KINDS = ("Loft", "Rod", "Skin", "Mouth", "Patch", "Oval", "Group")
VERT = np.dtype([("p", "<f8", (3,)), ("n", "<f8", (3,)),
                 ("uv", "<f8", (2,)), ("color", "<f4", (4,))])
ATTR = np.dtype([("index", "<i4"), ("n", "<f8", (3,)),
                 ("color", "<f4", (4,)), ("uv", "<f8", (2,))])
FNV_INIT = 0xcbf29ce484222325


def fnv(raw):
    h = FNV_INIT
    for b in memoryview(raw).cast("B"):
        h = ((h ^ b) * 0x100000001b3) & 0xffffffffffffffff
    return h


def hashes(vertices, indices):
    points = vertices["p"][indices].astype("<f4")
    attrib = np.empty(len(indices), dtype=ATTR)
    attrib["index"] = indices
    for k in ("n", "color", "uv"):
        attrib[k] = vertices[k][indices]
    return fnv(points), fnv(attrib)


def read(path):
    raw = Path(path).read_bytes()
    magic, version, slot, n_ranges, hard_p, hard_a, wheel_p, wheel_a = struct.unpack_from("<IIii4Q", raw)
    assert magic == 0x4f524346 and version == 1 and slot == 22 and 0 < n_ranges < 100
    off = struct.calcsize("<IIii4Q")
    ranges = []
    for _ in range(n_ranges):
        role, kind, side, i0, ic, v0, vc, ph, ah, pc = struct.unpack_from("<IIiiiiiQQi", raw, off)
        off += struct.calcsize("<IIiiiiiQQi")
        assert 0 <= role < len(ROLES) and 0 <= kind < len(KINDS) and side in (-1, 0, 1)
        assert i0 >= 0 and i0 % 3 == 0 and ic > 0 and ic % 3 == 0 and v0 >= 0 and vc > 0 and 0 <= pc < 1000
        params = np.frombuffer(raw, dtype="<f8", offset=off, count=pc).copy()
        off += pc * 8
        assert np.isfinite(params).all()
        ranges.append({"role": ROLES[role], "kind": KINDS[kind], "side": side,
                       "first_index": i0, "index_count": ic, "first_vertex": v0, "vertex_count": vc,
                       "position_fnv": f"{ph:016x}", "attribute_fnv": f"{ah:016x}", "parameters": params.tolist()})
    meshes = []
    for _ in range(2):
        nv, ni = struct.unpack_from("<ii", raw, off)
        off += 8
        assert 0 < nv < 1_000_000 and 0 < ni < 3_000_000 and ni % 3 == 0
        v = np.frombuffer(raw, VERT, nv, off)
        off += nv * VERT.itemsize
        i = np.frombuffer(raw, "<i4", ni, off)
        off += ni * 4
        assert np.all((i >= 0) & (i < nv))
        for k in VERT.names:
            assert np.isfinite(v[k]).all()
        meshes.append((v, i))
    assert off == len(raw)
    hv, hi = meshes[0]
    used = np.zeros(len(hi), dtype=bool)
    roles = set()
    for r in ranges:
        start, count, v0, vc = (r[k] for k in ("first_index", "index_count", "first_vertex", "vertex_count"))
        assert start + count <= len(hi) and v0 + vc <= len(hv)
        assert not used[start:start + count].any()
        used[start:start + count] = True
        ident = r["role"], r["side"]
        assert ident not in roles
        roles.add(ident)
        indices = hi[start:start + count]
        assert np.all((indices >= v0) & (indices < v0 + vc))
        ph, ah = hashes(hv, indices)
        assert f"{ph:016x}" == r["position_fnv"] and f"{ah:016x}" == r["attribute_fnv"]
        xyz = hv["p"][indices]
        r["bounds_cm"] = [xyz.min(0).tolist(), xyz.max(0).tolist()]
        r["first_face"] = start // 3
        r["face_count"] = count // 3
    all_hash = [hashes(v, i) for v, i in meshes]
    assert all_hash == [(hard_p, hard_a), (wheel_p, wheel_a)]
    manifest = {
        "version": version, "slot": slot, "source_path": str(path),
        "hard": {"vertices": len(hv), "faces": len(hi) // 3,
                 "position_fnv": f"{hard_p:016x}", "attribute_fnv": f"{hard_a:016x}"},
        "wheel": {"vertices": len(meshes[1][0]), "faces": len(meshes[1][1]) // 3,
                  "position_fnv": f"{wheel_p:016x}", "attribute_fnv": f"{wheel_a:016x}"},
        "typed_range_count": len(ranges), "typed_faces": int(used.sum()) // 3,
        "unselected_faces": int((~used).sum()) // 3,
        "ranges": ranges,
    }
    return manifest, meshes


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("source", type=Path)
    args = p.parse_args()
    manifest, _ = read(args.source)
    print(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    main()
