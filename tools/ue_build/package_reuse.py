"""Conservative reuse of a *successfully audited* Windows Shipping archive.

Reuse is only for the same checkout, clean source commit, source-key, compiler/
installed-engine identity, exact DLL/lib, exact listed Content (checked by the
caller), and the actual voice/PA inputs. The previous package must match its
complete post-audit byte manifest (including debug symbols). Missing proof is
a miss, never a reason to skip a build or pass a release gate. No deletion.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import uuid

SCHEMA = 1
RECORD = "REUSE_MANIFEST.json"
ARCHIVE = re.compile(r"package_Shipping_[0-9a-f]{32}\Z")
HEX64 = re.compile(r"[a-f0-9]{64}\Z")


def sha(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def digest(obj) -> str:
    return hashlib.sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def plain(path: Path) -> bool:
    st = path.lstat()
    return not path.is_symlink() and not (
        getattr(st, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0)
    )


def tree(root: Path, *, ignore_saved=False, ignore_readme=False) -> dict[str, list]:
    """Exact file set and bytes; do not follow links within a package/bank."""
    if not root.is_dir() or not plain(root):
        raise ValueError(f"not a plain folder: {root}")
    out = {}
    for directory, dirs, files in os.walk(root, followlinks=False):
        d = Path(directory)
        if ignore_saved:
            dirs[:] = [x for x in dirs if x.lower() != "saved"]
        for name in sorted(dirs + files):
            p = d / name
            if not plain(p):
                raise ValueError(f"linked input/output: {p}")
        for name in sorted(files):
            p = d / name
            rel = p.relative_to(root).as_posix()
            if ignore_readme and rel == "README.txt":
                continue
            st = p.stat()
            h = sha(p)
            end = p.stat()
            if (st.st_size, st.st_mtime_ns) != (end.st_size, end.st_mtime_ns):
                raise ValueError(f"changed while hashing: {p}")
            out[rel] = [st.st_size, h]
    return out


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(repo), *args],
                          capture_output=True, text=True, encoding="utf-8", check=True).stdout


def clean_commit(repo: Path) -> str:
    changes = git(repo, "status", "--porcelain", "-z").split("\0")
    if any(x for x in changes if x):
        # UAT appends only a SecurityToken line to DefaultEngine.ini; source-key
        # explicitly ignores it. Allow that one known generated difference,
        # but no staged changes, deletions or user edits.
        if [x for x in changes if x] != [" M ue/Config/DefaultEngine.ini"]:
            raise ValueError("source is dirty")
        diff = git(repo, "diff", "HEAD", "-U0", "--ignore-space-at-eol", "--", "ue/Config/DefaultEngine.ini")
        rows = [x for x in diff.splitlines() if re.match(r"[-+](?![-+])", x)]
        if not rows or not all(re.fullmatch(r"[-+]\s*(SecurityToken=.*)?", x) for x in rows):
            raise ValueError("source is dirty (not merely UAT's SecurityToken)")
    commit = git(repo, "rev-parse", "HEAD").strip()
    if not re.fullmatch(r"[a-f0-9]{40}", commit):
        raise ValueError("unknown commit")
    return commit


def toolchain(engine: Path, compiler: str) -> dict:
    critical = [
        "Engine/Build/Build.version",
        "Engine/Config/BaseEngine.ini",
        "Engine/Binaries/Win64/UnrealEditor-Cmd.exe",
        "Engine/Binaries/Win64/UnrealPak.exe",
        "Engine/Binaries/DotNET/UnrealBuildTool/UnrealBuildTool.dll",
        "Engine/Binaries/DotNET/AutomationTool/AutomationTool.dll",
    ]
    out = {k: sha(engine / k) for k in critical}
    # If the actual selected compiler cannot be identified unambiguously,
    # fall back to the normal build. Do not rely just on a version label.
    installer = Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "Microsoft Visual Studio/Installer/vswhere.exe"
    # MSVC's toolset folder (14.44.35207 on KJPC) need not have UBT's
    # selected cl.exe version (14.44.35227) verbatim. Include every installed
    # matching toolset, so a compiler install/change invalidates the key.
    found = subprocess.run([str(installer), "-all", "-prerelease", "-products", "*",
                            "-format", "json", "-utf8"],
                           capture_output=True, text=True, encoding="utf-8", check=True).stdout
    candidates = []
    prefix = ".".join(compiler.split(".")[:2]) + "."
    for instance in json.loads(found):
        toolsets = Path(instance["installationPath"]) / "VC/Tools/MSVC"
        if toolsets.is_dir():
            for folder in toolsets.iterdir():
                cl = folder / "bin/Hostx64/x64/cl.exe"
                if folder.name.startswith(prefix) and cl.is_file():
                    candidates.append(cl.resolve(strict=True))
    if not candidates:
        raise ValueError("cannot identify matching compiler installation")
    for cl in sorted(set(candidates)):
        for name in ("cl.exe", "link.exe", "c1xx.dll", "c2.dll"):
            out[str(cl.parent / name)] = sha(cl.parent / name)
    # Windows SDK and the installed build identity may change without the
    # project source. Record available SDK versions and resource compiler.
    kits = Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "Windows Kits/10"
    if not (kits / "Include").is_dir():
        raise ValueError("cannot identify Windows SDK")
    out["sdk_versions"] = sorted(p.name for p in (kits / "Include").iterdir() if p.is_dir())
    for folder in sorted((kits / "bin").glob("10.*")):
        for name in ("rc.exe", "mt.exe"):
            path = folder / "x64" / name
            if path.is_file():
                out[str(path)] = sha(path)
    # Record toolchain config overrides, which otherwise can change a build
    # without a source change. Missing is an explicit part of the identity.
    app = Path(os.environ.get("APPDATA", ""))
    local = Path(os.environ.get("LOCALAPPDATA", ""))
    for path in (app / "Unreal Engine/UnrealBuildTool/BuildConfiguration.xml",
                 local / "UnrealBuildTool/BuildConfiguration.xml",
                 engine / "Engine/Saved/UnrealBuildTool/BuildConfiguration.xml"):
        out[str(path)] = sha(path) if path.is_file() else None
    return out


def bank(path: Path, *, required=False, venue=False) -> dict | None:
    if not path.exists():
        if required:
            raise ValueError(f"missing audio bank: {path}")
        return None
    root = path.resolve(strict=True)  # existing trusted input junctions
    # Only files really staged by package_app, not unrelated reference,
    # source-wave or model files in the bank directory.
    manifest = root / ("pa-manifest.json" if venue else "speech-manifest.json")
    if not plain(manifest):
        raise ValueError(f"linked bank manifest: {manifest}")
    if venue:
        names = [p.name for p in root.iterdir()
                 if re.fullmatch(r"pa-[a-z0-9_-]+\.wav", p.name, re.I)]
    else:
        rows = json.loads(manifest.read_text("utf-8-sig"))
        names = [str(row["file"]) for row in rows]
    if len(set(names)) != len(names) or any(not re.fullmatch(r"[A-Za-z0-9_-]+\.wav", n, re.I) for n in names):
        raise ValueError("invalid bank names")
    files = {manifest.name: sha(manifest)}
    for name in sorted(names):
        path = root / name
        if not plain(path):
            raise ValueError(f"linked bank file: {path}")
        files[name] = sha(path)
    return {"path": str(root), "files": files}


def input_key(repo: Path, engine: Path, compiler: str, source_key: str, pa_state: str) -> str:
    if not HEX64.fullmatch(source_key):
        raise ValueError("missing source-key")
    commit = clean_commit(repo)
    # The caller validates the *actual* ignored UE Content against this list
    # before lookup and after a new build. Source-key alone does not do that.
    paths = [
        "target/release/sim_ffi.dll",
        "target/release/sim_ffi.dll.lib",
        "tools/ue_build/content-manifest.json",
    ]
    files = {p: sha(repo / p) for p in paths}
    # Generated/local config can affect a cook despite an unchanged Git
    # source. Include any existing config files (not logs/runtime Saved).
    local_configs = {}
    for rel in ("ue/Saved/Config", "target/app1/ue-user/Saved/Config"):
        path = repo / rel
        local_configs[rel] = tree(path) if path.is_dir() else None
    voice = Path(os.environ.get("RACE_SPEECH_ASSETS") or repo / "build/race-speech-generated")
    if not (voice / "speech-manifest.json").is_file():
        raise ValueError("speech bank not materialized")
    audio = {"voice": bank(voice, required=True)}
    for var in ("RACE_STRATEGY_SPEECH_ASSETS", "RACE_STEWARD_SPEECH_ASSETS", "RACE_ABILITY_SPEECH_ASSETS"):
        audio[var] = bank(Path(os.environ[var]), required=True) if os.environ.get(var) else None
    venue = Path(os.environ.get("RACE_PA_ASSETS") or repo / "build/venue-pa")
    if (venue / "pa-manifest.json").is_file():
        audio["venue"] = bank(venue, required=True, venue=True)
    elif os.environ.get("RACE_SPEECH_MODEL_DIR"):
        raise ValueError("venue PA bank not materialized")
    else:
        audio["venue"] = None
    if pa_state == "ready":
        # These are materialized input files, not a timestamp or a recipe
        # guess. The PA helper ensures its own cached wave pair is verified.
        audio["local_pa"] = {n: sha(repo / "build/race-pa" / n)
                           for n in ("green.wav", "finish.wav", "pa-cache.json")}
    elif pa_state == "not-installed":
        audio["local_pa"] = None
    else:
        raise ValueError("local PA could not be verified")
    return digest(dict(schema=SCHEMA, repo=str(repo.resolve()), commit=commit,
                       engine=str(engine.resolve()), compiler=compiler,
                       source=source_key, files=files, audio=audio, local_configs=local_configs,
                       toolchain=toolchain(engine, compiler)))


def output_files(archive: Path) -> dict:
    if not plain(archive) or not (archive / "Windows/RaceSpectator.exe").is_file():
        raise ValueError("not a complete plain archive")
    # All immutable game files and symbols. Runtime logs/Saved may be added
    # by a smoke run, and are not a part of the packaged program.
    files = {"windows": tree(archive / "Windows", ignore_saved=True),
             "symbols": tree(archive / "Symbols")}
    if not any(name.lower().endswith(".pdb") for name in files["symbols"]):
        raise ValueError("matching debug symbols are absent (not reusable)")
    return files


def record(archive: Path, key: str, source_key: str, commit: str):
    if not ARCHIVE.fullmatch(archive.name) or not HEX64.fullmatch(key):
        raise ValueError("invalid archive/key")
    if (archive / "SOURCE_KEY.txt").read_text("ascii").strip() != source_key:
        raise ValueError("source key stamp mismatch")
    if (archive / "Windows/SOURCE_COMMIT.txt").read_text("ascii").strip() != commit:
        raise ValueError("commit stamp mismatch")
    if (archive / "Symbols/SOURCE_COMMIT.txt").read_text("ascii").strip() != commit:
        raise ValueError("symbols stamp mismatch")
    data = dict(schema=SCHEMA, input_key=key, source_key=source_key, commit=commit,
                gate="distribution.py package passed", files=output_files(archive))
    tmp = archive / (RECORD + "." + uuid.uuid4().hex + ".tmp")
    with tmp.open("x", encoding="utf-8") as f:
        json.dump(data, f, sort_keys=True, separators=(",", ":"))
    tmp.replace(archive / RECORD)


def match(archive: Path, key: str, source_key: str, commit: str) -> bool:
    try:
        if not ARCHIVE.fullmatch(archive.name) or not plain(archive) or not plain(archive / RECORD):
            return False
        data = json.loads((archive / RECORD).read_text("utf-8"))
        if (data.get("schema"), data.get("input_key"), data.get("source_key"), data.get("commit"), data.get("gate")) != (
                SCHEMA, key, source_key, commit, "distribution.py package passed"):
            return False
        if (archive / "SOURCE_KEY.txt").read_text("ascii").strip() != source_key:
            return False
        if (archive / "Windows/SOURCE_COMMIT.txt").read_text("ascii").strip() != commit:
            return False
        if (archive / "Symbols/SOURCE_COMMIT.txt").read_text("ascii").strip() != commit:
            return False
        return data.get("files") == output_files(archive)
    except (OSError, ValueError, TypeError, AttributeError):
        return False


def find(root: Path, key: str, source_key: str, commit: str) -> Path | None:
    if not root.is_dir() or not plain(root):
        return None
    # Never inspect half-written stages; the record is published last.
    candidates = [p for p in root.iterdir() if ARCHIVE.fullmatch(p.name) and p.is_dir()]
    for p in sorted(candidates, key=lambda p: p.stat().st_mtime_ns, reverse=True):
        if match(p, key, source_key, commit):
            return p
    return None


def compare(source: Path, dist: Path) -> bool:
    # README.txt is installed separately by the deployment script. Saved is
    # intentionally preserved. Everything else must match by exact bytes.
    try:
        return tree(source, ignore_saved=True, ignore_readme=True) == tree(
            dist, ignore_saved=True, ignore_readme=True)
    except (OSError, ValueError):
        return False


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="mode", required=True)
    p = sub.add_parser("key")
    p.add_argument("--repo", type=Path, required=True)
    p.add_argument("--engine", type=Path, required=True)
    p.add_argument("--compiler", required=True)
    p.add_argument("--source-key", required=True)
    p.add_argument("--pa-state", required=True)
    p = sub.add_parser("commit")
    p.add_argument("--repo", type=Path, required=True)
    for mode in ("find", "record"):
        p = sub.add_parser(mode)
        p.add_argument("--archive", type=Path, required=True)
        p.add_argument("--key", required=True)
        p.add_argument("--source-key", required=True)
        p.add_argument("--commit", required=True)
    p = sub.add_parser("compare")
    p.add_argument("--source", type=Path, required=True)
    p.add_argument("--dist", type=Path, required=True)
    o = ap.parse_args(argv)
    try:
        if o.mode == "key":
            print(input_key(o.repo, o.engine, o.compiler, o.source_key, o.pa_state))
        elif o.mode == "commit":
            print(clean_commit(o.repo))
        elif o.mode == "find":
            p = find(o.archive, o.key, o.source_key, o.commit)
            if p is None:
                return 1
            print(p)
        elif o.mode == "record":
            record(o.archive, o.key, o.source_key, o.commit)
        elif o.mode == "compare":
            return 0 if compare(o.source, o.dist) else 1
        return 0
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, TypeError) as exc:
        print(f"Reuse proof unavailable: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
