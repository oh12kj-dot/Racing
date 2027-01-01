"""Source-of-truth manifest and host-side release guards for the Windows app."""
from __future__ import annotations

import argparse
from collections import Counter
import csv
import hashlib
import json
import re
from pathlib import Path, PurePosixPath
import subprocess
import struct
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = Path(__file__).with_suffix(".json")


def load_manifest():
    m = json.loads(MANIFEST.read_text(encoding="utf-8-sig"))
    assert m["version"] == 1
    models = set(m["models"])
    assert models and len(models) == len(m["models"])
    assert set(m["base_models"]) < models and set(m["grid_cycle"]) == models
    assert m["grid_count"] % len(m["grid_cycle"]) == 0
    return m


def files(m):
    # Match FRaceAudio's runtime lookup casing (esp. on case-sensitive archive viewers).
    result = [(x, ("Audio/" + PurePosixPath(x).name) if x.startswith("audio/") else x)
              for x in m["sim_assets"]]
    return result + [(model_spec(n), model_spec(n)) for n in m["models"]]


def model_spec(name):
    return f"vehicles/gt3_{name}.spec.json"


def model_assets(m, name):
    root = "/Game/Spike/Vehicles" if name in m["base_models"] else "/Game/GT3Expansion"
    return [f"{root}/gt_grid_{name}/StaticMeshes/{part}" for part in m["required_vehicle_parts"]]


def material_packages(m):
    return [f"/Game/Spike/{p}" for group in [m["scene_packages"], *m["materials"].values()] for p in group]


def model_count(m):
    return Counter(m["grid_cycle"] * (m["grid_count"] // len(m["grid_cycle"])))


def nonempty(path):
    return path.is_file() and path.stat().st_size > 0


def require_paths(paths, context):
    missing = [str(p) for p in paths if not nonempty(p)]
    if missing:
        raise RuntimeError(f"{context}: missing/empty:\n" + "\n".join(missing))


def preflight(m):
    require_paths([ROOT / "assets" / src for src, _ in files(m)], "runtime source assets")
    require_paths([ROOT / "tools/ue_python" / script for script in m["materials"]], "material producers")
    default_engine = (ROOT / "ue/Config/DefaultEngine.ini").read_text(encoding="utf-8-sig")
    default_game = (ROOT / "ue/Config/DefaultGame.ini").read_text(encoding="utf-8-sig")
    if f'GameDefaultMap={m["play_map"]}' not in default_engine.splitlines():
        raise RuntimeError("GameDefaultMap differs from distribution manifest")
    for k in ("base_map", "play_map"):
        if f'+MapsToCook=(FilePath="{m[k]}")' not in default_game.splitlines():
            raise RuntimeError(f"MapsToCook is missing {m[k]}")
    cook_dirs = re.findall(r'^\+DirectoriesToAlwaysCook=\(Path="([^"]+)"\)', default_game, re.M)
    for package_name in material_packages(m):
        if not any(package_name.startswith(folder.rstrip("/")+"/") for folder in cook_dirs):
            raise RuntimeError(f"Runtime material {package_name} is outside all always-cook directories")


def validate_glb(m, folder):
    for name in m["models"]:
        stem = folder / f"gt_grid_{name}"
        glb, report = stem.with_suffix(".glb"), stem.with_suffix(".summary.json")
        require_paths([glb, report], f"{name} Blender outputs")
        summary = json.loads(report.read_text(encoding="utf8"))
        missing = set(m["required_vehicle_parts"]) - set(summary.get("parts", []))
        spec = json.loads((ROOT/"assets"/model_spec(name)).read_text(encoding="utf8"))
        wb = summary.get("dimensions_m", {}).get("wheelbase")
        if not summary.get("ok") or missing or wb != spec["dimensions"]["wheelbase"]:
            raise RuntimeError(f"{name} invalid Blender output (wheelbase={wb}, missing parts={sorted(missing)})")
        with glb.open("rb") as raw:
            header = raw.read(20)
            if len(header)!=20:
                raise RuntimeError(f"truncated GLB header: {glb}")
            magic,version,length,chunk_length,chunk_type=struct.unpack("<4sIII4s",header)
            if (magic,version,chunk_type)!=(b"glTF",2,b"JSON") or length!=glb.stat().st_size or chunk_length>length-20:
                raise RuntimeError(f"invalid GLB v2 header: {glb}")
            nodes=json.loads(raw.read(chunk_length)).get("nodes",[])
        present={part.get("name") for part in nodes if "mesh" in part}
        if not set(m["required_vehicle_parts"]) <= present:
            raise RuntimeError(f"{name} required nodes missing from {glb}: "
                               f"{sorted(set(m['required_vehicle_parts'])-present)}")


def generate(m, target, skip):
    if not skip:
        sys.path.insert(0, str(ROOT / "tools/worktree"))
        import content_lock
        content_lock.require(target)  # build/distribution is one for all work folders (docs/worktrees.md)
        target.mkdir(parents=True, exist_ok=True)
        for name in m["models"]:
            stem = target / f"gt_grid_{name}"
            glb, report = stem.with_suffix(".glb"), stem.with_suffix(".summary.json")
            glb.unlink(missing_ok=True)
            report.unlink(missing_ok=True)
            subprocess.run([sys.executable, str(ROOT/"tools/blender/generate.py"),
                            "--variant", name, "--spec", str(ROOT/"assets"/model_spec(name)),
                            "--out", str(glb), "--summary", str(report)], cwd=ROOT, check=True)
    validate_glb(m, target)


def cooked_targets(m, include_models=True):
    maps = [m[key].removeprefix("/Game/") + ".umap" for key in ("base_map","play_map")]
    assets = [p.removeprefix("/Game/") + ".uasset" for p in material_packages(m)]
    if include_models:
        assets.extend(p.removeprefix("/Game/") + ".uasset"
                      for name in m["models"] for p in model_assets(m,name))
    return maps+assets


def content(m, ue):
    require_paths([ue/"Content"/p for p in cooked_targets(m)], "editor asset preflight (run build_dist)")


# Accepted English speech bank sizes (FRaceAudio clips). Keep in step with
# the same list in package_app.ps1 (the "Voice bank must contain" check).
# 78 = the bank before immersion idea 7; 166 = quiet-spell cue, extra
# wordings and car callouts; 1136 = December 2026 variations; 1200 = 1136
# plus the opening deck; 1306 = callouts split into car-number and surname
# pieces; 1328 = surname pool balanced to four per nation; 1676 = 1328 plus
# radio variety; 1928 = 1676 plus incident, composed, wrap-up and hot calls;
# 1936 = 1928 plus the on-screen battle line; 2292 = 1936 plus the
# common-gaps cues; 2780 = 2292 plus driver backstories; 3000 = 2780 plus
# cues 124-145; 3428 = the bank the current render_race_speech.py writes
# (its --count): 3000 plus cues 146-160 and cast slots 233-238.
SPEECH_BANK_SIZES = (78, 166, 1136, 1200, 1306, 1328, 1676, 1928, 1936, 2292, 2780, 3000, 3238, 3428, 3500, 3522, 3530, 3536, 3538, 3544, 3552, 3560, 3566, 3574)


def package(m, archive, unrealpak):
    game = archive / "RaceSpectator"
    require_paths([archive/"RaceSpectator.exe",game/"Binaries/Win64/sim_ffi.dll"],"packaged executables")
    paths = [game/"SimAssets"/dst for _,dst in files(m)]
    require_paths(paths, "packaged simulation assets")
    for (src,_),path in zip(files(m),paths):
        def sha(p):
            return hashlib.sha256(p.read_bytes()).digest()
        if sha(ROOT/"assets"/src) != sha(path):
            raise RuntimeError(f"packaged simulation asset differs from source: {path}")
    # The English speech bank (commentary, team radio, subtitle timings) is
    # generated outside the git tree and staged by package_app.ps1. A missing
    # or partial bank ships a silently speechless build, so the packaged
    # archive itself must carry a complete, bilingual bank.
    audio = game / "SimAssets" / "Audio"
    speech_manifest = audio / "speech-manifest.json"
    require_paths([speech_manifest], "packaged English speech bank")
    speech = json.loads(speech_manifest.read_text(encoding="utf8"))
    if len(speech) not in SPEECH_BANK_SIZES:
        raise RuntimeError(f"packaged speech bank has {len(speech)} clips, expected "
                           + ", ".join(map(str, SPEECH_BANK_SIZES[:-1])) + f" or {SPEECH_BANK_SIZES[-1]}")
    require_paths([audio / str(entry["file"]) for entry in speech], "packaged speech bank clips")
    for entry in speech:
        lines = entry.get("lines") or []
        if not lines or any(not line.get("text") or not line.get("ja") for line in lines):
            raise RuntimeError(f"packaged speech bank clip {entry.get('file')} lacks bilingual captions")
    require_paths([unrealpak], "container analyzer")
    containers = sorted((game/"Content/Paks").glob("*.utoc"))
    pakfiles = sorted((game/"Content/Paks").glob("*.pak"))
    entries = set()
    with tempfile.TemporaryDirectory(prefix="race-package-check-") as tmp:
        def record(path):
            pieces = path.strip().replace("\\","/").lower().split("/racespectator/content/",1)
            if len(pieces)==2:
                entries.add(pieces[1])
        for utoc in containers:
            require_paths([utoc.with_suffix(".ucas")], "IoStore companion")
            csvfile = Path(tmp) / f"{utoc.stem}.csv"
            subprocess.run([str(unrealpak), f"-ListContainer={utoc}", f"-CSV={csvfile}"],
                           check=True,capture_output=True,text=True,errors="replace")
            with csvfile.open(encoding="utf-8-sig",newline="") as reader:
                for row in csv.DictReader(reader,skipinitialspace=True):
                    record(row["Filename"])
        for pak in pakfiles:
            report = subprocess.run([str(unrealpak),str(pak),"-List"],
                        check=True,capture_output=True,text=True,errors="replace").stdout
            mount = re.search(r'Mount point (?:is )?"([^"]+)"',report,re.I)
            for path in re.findall(r'"([^"]+\.(?:umap|uasset))"',report,re.I):
                # UnrealPak may report relative to the archive's common mount prefix.
                record(path)
                if mount:
                    record(mount[1].rstrip("/") + "/" + path)
    missing = [p for p in cooked_targets(m, include_models=False) if p.lower() not in entries]
    # Materials and maps have exact packages; finished mesh variants may live
    # under several import roots depending on which parts got the wheel-fit pass.
    mesh_members = {"/".join(p.rsplit("/",3)[-3:]) for p in entries}
    for name in m["models"]:
        for part in m["required_vehicle_parts"]:
            suffix=f"gt_grid_{name}/staticmeshes/{part}.uasset"
            if suffix not in mesh_members:
                missing.append(f"(any import root)/{suffix}")
    if missing:
        raise RuntimeError("Release has missing cooked packages:\n" + "\n".join(missing))


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("command",choices=("preflight","generate","content","package"))
    ap.add_argument("--glb-dir",type=Path,default=ROOT/"build/distribution/vehicles")
    ap.add_argument("--skip",action="store_true")
    ap.add_argument("--ue",type=Path,default=ROOT/"ue")
    ap.add_argument("--archive",type=Path)
    ap.add_argument("--unrealpak",type=Path)
    a=ap.parse_args()
    try:
        m=load_manifest()
        if a.command=="preflight": preflight(m)
        if a.command=="generate": generate(m,a.glb_dir.resolve(),a.skip)
        if a.command=="content": content(m,a.ue.resolve())
        if a.command=="package":
            if not a.archive or not a.unrealpak:
                ap.error("package requires --archive and --unrealpak")
            package(m,a.archive.resolve(),a.unrealpak.resolve())
    except (RuntimeError,ValueError,AssertionError,OSError,subprocess.CalledProcessError) as e:
        print(f"distribution: {e}",file=sys.stderr)
        return 1
    print(f"distribution {a.command}: OK")
    return 0


if __name__=="__main__":
    raise SystemExit(main())
