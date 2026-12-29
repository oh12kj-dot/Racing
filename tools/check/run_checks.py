"""One entry to every check of this repository, in three levels.

  py -X utf8 tools/check/run_checks.py --level quick --changed    after each change (minutes)
  py -X utf8 tools/check/run_checks.py --level merge --changed    before master
  py -X utf8 tools/check/run_checks.py --level merge|release      the whole level: an hour or more, only after KJ says yes (CLAUDE.md section 9)
      [--changed]        only the checks whose inputs differ from --base (default origin/master)
      [--only a,b]       only these checks          [--list]  what would run, and why
      [--fresh]          do not reuse a stored result
      [--package DIR]    a finished package (the folder with Windows\\, or a Development + Shipping pair, see below)
  py -X utf8 tools/check/run_checks.py base --dev DIR --ship DIR  records the reference of a base version, once per commit

A check has inputs (files, the packages it runs, the reference it compares with). Its result is stored under
target/check-cache of the main checkout with the hash of those inputs; the same hash is not run again. Only a pass is stored,
and the short text checks always run. When an input changes while a check runs, the check fails. --level merge and release
hold every check of the level; --changed and --only run a part of it, say so, and are no proof.

Packages: --package takes the folder of a Shipping package; Development is looked for in target/app1/package_Development.
Both must be made from the source as it is now (SOURCE_KEY.txt, which package_app.ps1 writes next to Windows\\).
Without --package, the Rust library and the C++ are built and put into a hard-linked copy of the last full package,
which is right as long as no asset, config or shader changed (then it stops and asks for package_app.ps1).

What each level promises is in docs/ue-architecture.md, section 6. The summary is written to target/checks/<time>/.
"""
import argparse
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/worktree"))
import content_lock  # noqa: E402

MAIN = content_lock.main_checkout(REPO)
CACHE = MAIN / "target/check-cache"
VISUAL = "tools/diagnostics/visual_check"
VFX = "tools/diagnostics/course_vfx"
UE = "ue/Source ue/Config ue/Shaders ue/RaceSpectator.uproject tools/ue_build/content-manifest.json"
SIM = "crates assets Cargo.toml Cargo.lock rust-toolchain.toml"
APP = f"{SIM} {UE} {VISUAL} {VFX}"  # the app, and the tools that start it
LEVELS = ("quick", "merge", "release")

# name, first level, lane, inputs in git, packages it runs, what a pass says.
# Lanes: text = side by side at once; cpu = one after another, beside the gpu lane; gpu = one after another;
# alone = last, with nothing beside it (speed). A text check is short and is never taken from the store.
CHECKS = [
    ("structure", "quick", "text", "ue/Source docs/ue-structure.json docs/optimize tools/check_ue_structure.py", "", "no big file or function grew, parts keep their direction"),
    ("options", "quick", "text", "ue/Source docs/simapp-options.md tools/list_simapp_options.py", "", "every start option is in the table and the document"),
    ("budget-form", "quick", "text", "docs/perf/budget.json tools/perf", "", "budget.json is whole"),
    ("content", "quick", "text", "tools/ue_build/content-manifest.json tools/ue_build/check_content.py", "content", "ue/Content is the listed one"),
    ("cpp-tests", "quick", "text", "ue/Source tools/app_math_test.cpp tools/commentary_tests tools/diagnostics", "", "the plain calculations give the recorded values"),
    ("python-tests", "quick", "text", "tools docs assets", "", "the tools work"),
    ("product-digests", "quick", "cpu", SIM + " tools/check", "", "the seven product races are bit for bit the recorded ones"),
    ("rust-changed", "quick", "cpu", SIM, "", "the tests of the changed crates and of those that use them pass"),
    ("digest-s1", "quick", "cpu", APP + " tools/check", "dev", "one whole race of the app gives the recorded digest"),
    ("visual-quick", "quick", "gpu", APP, "ship", "6 fixed views, HUD, cockpit, settings, menu, one garage look the same"),
    ("rust-all", "merge", "cpu", SIM + " tools/test-fast.py", "", "every Rust test passes"),
    ("digests", "merge", "cpu", APP + " tools/check", "dev", "S1 to S4, whole races, give the recorded digests"),
    ("flow", "merge", "cpu", APP, "dev", "the same cuts, cameras and replays at the same moments"),
    ("self-tests", "merge", "gpu", APP, "ship", "the app's own 16 tests pass"),
    ("visual-all", "merge", "gpu", APP, "ship", "18 views dry and wet, the effects of S1 to S4 and every screen look the same"),
    ("sound", "merge", "cpu", APP + " tools/check", "dev", "60 s of S1 and S4: the same samples and the same words"),
    ("speed", "merge", "alone", APP + " tools/perf docs/perf", "ship", "S1 to S5 are within docs/perf/budget.json"),
    ("package", "release", "text", UE + " assets tools/ue_build", "ship", "the package holds the listed files"),
    ("pit-race", "release", "cpu", APP, "dev", "8-lap races with stops: the crews and cars stand where they stood"),
]
SELF_TESTS_WITHOUT_A_PICTURE = "DirectorTest,VenueSightTest,FacilityTest,RoadDetailTest,FieldFinishTest,InstantReplayTest,LiveCameraTest,VenuePATest"


def git(*a):
    return subprocess.run(["git", "-C", str(REPO), *a], capture_output=True, text=True, encoding="utf-8", check=True).stdout


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(1 << 20):
            h.update(block)
    return h.hexdigest()


def tree_key(paths):
    """A hash of the files under these paths as they are on disk. The same bytes give the same key, committed or not."""
    here = [p for p in paths.split() if (REPO / p).exists()]
    if not here:
        return "none"
    have = {}
    for row in git("ls-files", "-s", "-z", "--", *here).split("\0"):
        if row:
            info, name = row.split("\t", 1)
            have[name] = info.split()[1]
    edited = git("diff", "--name-only", "-z", "--", *here).split("\0") + git("ls-files", "-z", "--others", "--exclude-standard", "--", *here).split("\0")
    for p in sorted({p for p in edited if p}):
        if not (REPO / p).is_file():
            have.pop(p, None)
        elif p != "ue/Config/DefaultEngine.ini" or not only_the_token(p):
            have[p] = git("hash-object", "--", p).strip()
    return hashlib.sha256("".join(f"{p} {h}\n" for p, h in sorted(have.items())).encode()).hexdigest()


def only_the_token(p):
    """UAT writes a SecurityToken line into this file while it packages; it is never committed and changes nothing."""
    rows = [x for x in git("diff", "HEAD", "-U0", "--ignore-space-at-eol", "--", p).splitlines() if re.match(r"[-+](?![-+])", x)]
    return all(re.match(r"[-+]\s*(SecurityToken=.*)?$", x) for x in rows)


def source_key():
    return tree_key(f"{SIM} {UE}")


def files_of(root):
    return [p for p in sorted(root.rglob("*")) if p.is_file() and "Saved" not in p.relative_to(root).parts]


def stamp(root):
    """Quick to read: tells that a folder did not change since its files were hashed."""
    return hashlib.sha256("".join(f"{p}{(s := p.stat()).st_size}{s.st_mtime_ns}" for p in files_of(root)).encode()).hexdigest()


def package_key(root):
    """Every file by its bytes: a copied package has other times, and a missing speech file changes the sound."""
    with ThreadPoolExecutor(8) as pool:
        files = files_of(root)
        return hashlib.sha256("".join(p.relative_to(root).as_posix() + h for p, h in zip(files, pool.map(sha, files))).encode()).hexdigest()


class Run:
    """What the checks share: the packages, the reference and the output folder."""

    def __init__(self, o):
        self.o = o
        self.out = REPO / "target/checks" / datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
        self.dev, self.ship = packages(o)
        self.base = git("merge-base", "HEAD", o.base).strip()
        self.ref = CACHE / "base" / self.base[:12]
        self.keys = {}

    def key(self, name, inputs, needs):
        parts = [name, sha(Path(__file__)), tree_key(inputs), self.base]
        if name in REFERENCE:
            parts.append(stamp(self.ref / REFERENCE[name]) if (self.ref / REFERENCE[name]).is_dir() else "none")
        if needs == "content":
            parts.append(tree_key("ue/Content") if not (REPO / "ue/Content").is_dir() else
                         hashlib.sha256("".join(f"{p.name}{p.stat().st_size}{p.stat().st_mtime_ns}" for p in sorted((REPO / "ue/Content").rglob("*"))).encode()).hexdigest())
        elif needs:
            root = self.dev if needs == "dev" else self.ship
            if root is None:
                return None
            now = stamp(root)
            if self.keys.get(root, ("",))[0] != now:
                self.keys[root] = now, package_key(root)
            parts.append(self.keys[root][1])
        return hashlib.sha256("|".join(parts).encode()).hexdigest()[:20]

    def cmd(self, name, *a, ok=(0,), cwd=REPO, env=None):
        """Runs one command; its output goes to a file of the check. True when the exit code is a good one."""
        d = self.out / name
        tmp = d / "tmp"
        if not tmp.resolve().is_relative_to(MAIN.resolve()):
            raise ValueError("check output is outside Racing")
        d.mkdir(parents=True, exist_ok=True)
        tmp.mkdir(exist_ok=True)
        scoped = {
            "PYTHONIOENCODING": "utf-8", "TEMP": str(tmp), "TMP": str(tmp),
            "CARGO_TARGET_DIR": str(REPO / "target"),
        }
        with open(d / "log.txt", "a", encoding="utf-8") as f:
            f.write("$ " + " ".join(map(str, a)) + "\n")
            f.flush()
            return subprocess.run([str(x) for x in a], cwd=cwd, stdout=f, stderr=subprocess.STDOUT,
                                  env={**os.environ, **scoped, **(env or {})}).returncode in ok

    def py(self, name, *a, **k):
        return self.cmd(name, sys.executable, "-X", "utf8", *a, **k)


def packages(o):
    if o.package:
        p = Path(o.package).resolve()
        ship = p / "Windows" if (p / "Windows").is_dir() else p
        dev = Path(o.dev).resolve() if o.dev else REPO / "target/app1/package_Development/Windows"
        return dev if dev.is_dir() else None, ship
    pair = REPO / "target/checks/package"
    return (pair / "dev", pair / "ship") if (pair / "ship").is_dir() else (None, None)


def made_from_here(*roots):
    """Why these packages cannot stand for the source as it is now, or an empty text."""
    now = source_key()
    for r in filter(None, roots):
        f = r.parent / "SOURCE_KEY.txt"
        if not f.is_file():
            return f"{r} does not say what it was made from (no {f.name}); make it with package_app.ps1"
        if f.read_text("ascii", "replace").strip() != now:
            return f"{r} was made from another source than this one"
    return ""


def recorded(name):
    return json.loads((REPO / "tools/check/digests.json").read_text("utf-8"))[name]


# --- one function per check: (run) -> (passed, words for the summary) --------------------------------------------------------

def structure(r):
    return r.py("structure", "tools/check_ue_structure.py"), ""


def options(r):
    return r.py("options", "tools/list_simapp_options.py", "--check"), ""


def budget_form(r):
    return r.py("budget-form", "tools/perf/check_budget.py", "--form"), ""


def content(r):
    return r.py("content", "tools/ue_build/check_content.py"), ""


def cpp_tests(r):
    ok = True
    for src in [REPO / "tools/app_math_test.cpp", *sorted((REPO / "tools/commentary_tests").glob("test_*.cpp")),
                *(REPO / "tools/diagnostics" / f for f in ("athlete_kinematics_test.cpp", "crew_motion_test.cpp"))]:
        d = r.out / "cpp-tests" / src.stem
        d.mkdir(parents=True, exist_ok=True)
        ok = r.py("cpp-tests", "tools/check/compile_cpp.py", src, d / "test.exe") and r.cmd("cpp-tests", d / "test.exe") and ok
    return ok, ""


def python_tests(r):
    return all([r.py("python-tests", "-I", "-B", "-m", "unittest", "discover", "-s", d, "-p", "test_*.py") for d in ("tools", "tools/ue_build")]), ""


def product_digests(r):
    d, exe = r.out / "product-digests", REPO / "target/product-digest/release/product_digest.exe"
    if not r.cmd("product-digests", "cargo", "build", "--release", "-q", "--manifest-path", "tools/check/product_digest/Cargo.toml",
                 "--target-dir", "target/product-digest"):
        return False, "does not build"
    want = recorded("product")

    def one(case):
        ticks, digest = want[case]
        t = subprocess.run([str(exe), case, str(ticks)], capture_output=True, text=True).stdout.split()
        return case, digest, t[5] if len(t) > 5 else "no output"
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(one, want))
    (d / "digests.txt").write_text("\n".join(map(str, rows)), "utf-8")
    bad = [c for c, a, b in rows if a != b]
    return not bad, f"different: {', '.join(bad)}" if bad else f"{len(rows)} the same"


def rust_changed(r):
    """The changed crates and all that depend on them. A changed lock file counts for all, an asset for those that name assets/."""
    files = changed_files(r.o.base)
    changed = {Path(p).parts[1] for p in files if p.startswith("crates/")}
    if touches("Cargo.toml Cargo.lock rust-toolchain.toml", files):
        changed |= {p.name for p in (REPO / "crates").iterdir() if (p / "Cargo.toml").is_file()}
    elif touches("assets", files):
        changed |= {p.relative_to(REPO / "crates").parts[0] for p in (REPO / "crates").rglob("*.rs") if "assets" in p.read_text("utf-8", "replace")}
    if not changed:
        return True, "no crate changed"
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=REPO, capture_output=True, text=True, check=True).stdout)
    uses = {p["name"]: {d["name"] for d in p["dependencies"]} for p in meta["packages"]}
    while more := {n for n, d in uses.items() if d & changed} - changed:
        changed |= more
    return r.cmd("rust-changed", "cargo", "test", "--release", *(x for c in sorted(changed & uses.keys()) for x in ("-p", c))), " ".join(sorted(changed))


def rust_all(r):
    ok = r.py("rust-all", "tools/test-fast.py", "--timeout", "1800")
    bad = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", (r.out / "rust-all/log.txt").read_text("utf-8", "replace"), re.M)))
    known = (REPO / "TODO.md").read_text("utf-8")  # a registered failure is still a failure (CLAUDE.md); say which it is
    return ok, "; ".join(f"{t} ({'registered in TODO.md' if t.split('::')[-1] in known else 'NOT registered'})" for t in bad)


def digest(r, name, cases):
    d = r.out / name
    r.py(name, f"{VFX}/scenes.py", "digest", r.dev, d, "--cases", ",".join(cases), "--fast")
    got = json.loads((d / "digests.json").read_text("utf-8")) if (d / "digests.json").exists() else {}
    want = recorded("app")
    bad = [c for c in cases if got.get(c) != want[c]]
    return not bad, f"different: {', '.join(bad)}" if bad else "the same"


def flow(r, name="flow", only=()):
    ref = r.ref / name
    if not ref.is_dir():
        return False, NO_BASE
    d = r.out / name / "run"
    if not r.py(name, f"{VISUAL}/app_checks.py", "flow", r.dev, d, "--jobs", "4", *only):
        return False, "a run failed"
    return r.py(name, f"{VISUAL}/app_checks.py", "flowdiff", ref, d), ""


def self_tests(r):
    d = r.out / "self-tests"
    names = json.loads(subprocess.run([sys.executable, str(REPO / VISUAL / "app_checks.py"), "names"], capture_output=True, text=True, check=True).stdout)["tests"]
    rest = ",".join(n for n in names if n not in SELF_TESTS_WITHOUT_A_PICTURE.split(","))
    a = r.py("self-tests", f"{VISUAL}/app_checks.py", "tests", r.ship, d / "plain", "--jobs", "4", "--x=-nullrhi", "--only", SELF_TESTS_WITHOUT_A_PICTURE)
    b = r.py("self-tests", f"{VISUAL}/app_checks.py", "tests", r.ship, d / "drawn", "--jobs", "2", "--only", rest)
    return a and b, ""


def visual(r, name, which):
    ref = sorted((r.ref / "visual").glob("[1-9]"))
    if len(ref) < 2:
        return False, NO_BASE
    d = r.out / name / "pictures"
    if not r.py(name, f"{VISUAL}/visual_check.py", "take", r.ship, d, "--set", which):
        return False, "a run failed or a picture is missing"
    ok = r.py(name, f"{VISUAL}/visual_check.py", "check", d, *ref, "--set", which, "--sheet", r.out / name / "outside")
    return ok, "" if ok else f"look at {r.out / name / 'outside'}; one retake with a third base is allowed"


def speed(r):
    d = r.out / "speed"
    base = ["--b", r.ref / "ship"] if (r.ref / "ship").is_dir() else []
    # Exit 9 of scenes.py: another build, race or editor ran beside it. That is no measurement.
    if not r.py("speed", f"{VFX}/scenes.py", "timing", d / "timing", "--a", r.ship, *base, "--early"):
        return False, "not measured: another process ran beside it, or a run failed. Try again when the machine is quiet"
    r.py("speed", "tools/perf/startup.py", r.ship, d / "startup")
    ok = r.py("speed", "tools/perf/check_budget.py", d / "timing", "--startup", d / "startup/startup.json", "--package", r.ship)
    return ok, "against the budget; compare with the base in log.txt"


def package(r):
    pak = Path(r.o.engine) / "Engine/Binaries/Win64/UnrealPak.exe"
    # Use the same process-local environment/monitor as actual builds.
    def quote(path):
        return "'" + str(path).replace("'", "''") + "'"
    command = (
        f". {quote(REPO / 'tools/ue_build/build_environment.ps1')}; "
        f"Invoke-RacingScopedCommand {quote(REPO)} {{ param($Paths) "
        f"& {quote(sys.executable)} -I -B {quote(REPO / 'tools/ue_build/distribution.py')} "
        f"package --archive {quote(r.ship)} --unrealpak {quote(pak)}; "
        "if ($LASTEXITCODE -ne 0) {throw 'UnrealPak package gate failed'} }"
    )
    return r.cmd("package", "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", command), ""


def sound(r):
    if not (r.ref / "dev").is_dir():
        return False, NO_BASE
    d = r.out / "sound"
    ok = r.py("sound", "tools/check/listen.py", r.dev, d, "--base", r.ref / "dev")
    return ok, "" if ok else f"different. If that is wanted, KJ listens to the pairs in {d}"


REFERENCE = {"flow": "flow", "pit-race": "pit-race", "visual-quick": "visual", "visual-all": "visual", "sound": "dev", "speed": "ship"}
NO_BASE = "no reference for the base commit: run_checks.py base --dev DIR --ship DIR"
DO = {
    "structure": structure, "options": options, "budget-form": budget_form, "content": content, "cpp-tests": cpp_tests, "python-tests": python_tests,
    "product-digests": product_digests, "rust-changed": rust_changed, "rust-all": rust_all, "flow": flow, "self-tests": self_tests,
    "digest-s1": lambda r: digest(r, "digest-s1", ["S1"]), "digests": lambda r: digest(r, "digests", ["S1", "S2", "S3", "S4"]),
    "pit-race": lambda r: flow(r, "pit-race", ("--only", "pits_gt3,pits_formula,pits_road")),
    "visual-quick": lambda r: visual(r, "visual-quick", "quick"), "visual-all": lambda r: visual(r, "visual-all", "all"),
    "speed": speed, "package": package, "sound": sound,
}


def changed_files(base):
    at = git("merge-base", "HEAD", base).strip()
    return sorted(set(git("diff", "--name-only", at).splitlines()) | {x[3:] for x in git("status", "--porcelain", "-uall").splitlines()})


def touches(inputs, files):
    return any(f == p or f.startswith(p + "/") for p in inputs.split() for f in files)


def build(r):
    """The two executables, in a hard-linked copy of the last full package. (passed, words)"""
    base = MAIN / "target/check-cache/full-package"
    if not (base / "ship").is_dir():
        return False, "no full package to start from: run_checks.py base --dev DIR --ship DIR"
    cooked = json.loads((base / "made-of.json").read_text("utf-8"))
    now = cooked_inputs()
    if differ := [k for k in now if now[k] != cooked.get(k)]:
        return False, f"{', '.join(differ)} changed since the last full package: make one with package_app.ps1 and pass --package"
    if not r.cmd("build", "cargo", "build", "--release", "--locked", "--offline", "-p", "sim-ffi", env={"CARGO_TARGET_DIR": str(REPO / "target")}):
        return False, f"sim-ffi does not build: {r.out / 'build/log.txt'}"
    wrapper = REPO / "tools/ue_build/build_app.ps1"
    pair = REPO / "target/checks/package"
    for kind, config, exe in (("dev", "Development", "RaceSpectator.exe"), ("ship", "Shipping", "RaceSpectator-Win64-Shipping.exe")):
        if not r.cmd("build", "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", wrapper,
                     "-Target", "RaceSpectator", "-Config", config, "-EngineDir", r.o.engine,
                     "-ExtraArgs", "-CompilerVersion=14.44.35227", "-AllowStandardUeExternalFiles"):
            return False, f"{config} does not build: {r.out / 'build/log.txt'}"
        shutil.rmtree(pair / kind, ignore_errors=True)
        shutil.copytree(base / kind, pair / kind, copy_function=os.link)
        inside = pair / kind / "RaceSpectator/Binaries/Win64"
        for name, src in ((exe, REPO / "ue/Binaries/Win64" / exe), ("sim_ffi.dll", REPO / "target/release/sim_ffi.dll")):
            (inside / name).unlink()  # first cut the hard link, or the full package would change with it
            shutil.copy2(src, inside / name)
    r.dev, r.ship = pair / "dev", pair / "ship"
    return True, "Rust library and C++, on the last full package"


def cooked_inputs():
    """What goes into a package besides the C++ and the Rust library."""
    root = REPO / "ue/Content"
    return {"ue/Content": hashlib.sha256("".join(f"{p.relative_to(root)}{p.stat().st_size}{sha(p)}" for p in sorted(root.rglob("*")) if p.is_file()).encode()).hexdigest(),
            **{p: tree_key(p) for p in ("ue/Config", "ue/Shaders", "ue/RaceSpectator.uproject", "assets")}}


def run_one(r, row):
    name, _, lane, inputs, needs, says = row
    key = r.key(name, inputs, needs)
    if needs in ("dev", "ship") and key is None:
        return dict(name=name, passed=False, seconds=0, note="no package", says=says)
    store = CACHE / "results" / f"{name}-{key}.json"
    if lane != "text" and store.exists() and not r.o.fresh:
        old = json.loads(store.read_text("utf-8"))
        return {**old, "seconds": 0, "note": f"same inputs passed on {old['when']} ({old['seconds']:.0f} s)"}
    t = time.time()
    try:
        ok, note = DO[name](r)
    except Exception as e:  # one broken check must not hide the results of the others
        ok, note = False, f"{type(e).__name__}: {e}"
    if ok and r.key(name, inputs, needs) != key:
        ok, note = False, "an input changed while it ran; run it again"
    res = dict(name=name, passed=bool(ok), seconds=round(time.time() - t, 1), note=note, says=says, when=datetime.datetime.now().isoformat(timespec="minutes"))
    if ok and lane != "text":
        store.parent.mkdir(parents=True, exist_ok=True)
        store.write_text(json.dumps(res, ensure_ascii=False, indent=1), "utf-8")
    print(f"{'pass' if ok else 'FAIL'}  {name:16} {res['seconds']:7.0f} s  {note}", flush=True)
    return res


def base(o):
    """Pictures twice, flows and pit races of a base version, and its package as the start of quick builds."""
    at = git("rev-parse", o.commit).strip()
    cooked = ("ue/Config", "ue/Shaders", "assets")
    if differ := [p for p in git("diff", "--name-only", at, "--", *cooked).splitlines() if p != "ue/Config/DefaultEngine.ini" or not only_the_token(p)]:
        print(f"STOP: {differ[0]} is not as in {at[:12]}; run this from a checkout of that commit")
        return 2
    ref, dev, ship = CACHE / "base" / at[:12], Path(o.dev).resolve(), Path(o.ship).resolve()
    say = lambda *a: subprocess.run([sys.executable, "-X", "utf8", *map(str, a)], cwd=REPO, env={**os.environ, "PYTHONIOENCODING": "utf-8"})
    full = CACHE / "full-package"
    for kind, src in (("dev", dev), ("ship", ship)):
        # Copied, not linked: the next package may be written over the files of this one. The two copies share theirs.
        for frm, to, how in ((src, ref / kind, shutil.copy2), (ref / kind, full / kind, os.link)):
            shutil.rmtree(to, ignore_errors=True)
            shutil.copytree(frm, to, copy_function=how, ignore=shutil.ignore_patterns("Saved"))
    (full / "made-of.json").write_text(json.dumps(cooked_inputs(), indent=1), "utf-8")
    runs = [(ref / "visual" / i, ("visual_check.py", "take", ship), ("--set", "all")) for i in ("1", "2")]
    runs += [(ref / "flow", ("app_checks.py", "flow", dev), ("--jobs", "4")),
             (ref / "pit-race", ("app_checks.py", "flow", dev), ("--jobs", "4", "--only", "pits_gt3,pits_formula,pits_road"))]
    bad = 0
    for to, cmd, more in runs:
        if to.is_dir():
            continue
        part = to.parent.parent / "unfinished" / to.name  # it gets its name when it is whole
        shutil.rmtree(part, ignore_errors=True)
        if say(REPO / VISUAL / cmd[0], *cmd[1:], part, *more).returncode:
            print(f"FAILED: {to.name}, see {part}")
            bad = 1
            continue
        to.parent.mkdir(parents=True, exist_ok=True)
        part.rename(to)
    print(f"reference of {at[:12]}: {ref}{' (not whole)' if bad else ''}")
    return bad


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("mode", nargs="?", choices=("run", "base", "source-key"), default="run")
    ap.add_argument("--level", choices=LEVELS, default="quick")
    ap.add_argument("--changed", action="store_true")
    ap.add_argument("--only", default="")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--fresh", action="store_true")
    ap.add_argument("--base", default="origin/master")
    ap.add_argument("--commit", default="HEAD", help="base: which commit the packages were made from")
    ap.add_argument("--package", default="")
    ap.add_argument("--dev", default="")
    ap.add_argument("--ship", default="")
    ap.add_argument("--engine", default=r"C:\Program Files\Epic Games\UE_5.8")
    ap.add_argument("--allow-standard-ue-external-files", action="store_true",
                    help="Compatibility option; unavoidable standard UE files are permitted by default")
    o = ap.parse_args()
    if o.mode == "base":
        return base(o)
    if o.mode == "source-key":
        print(source_key())
        return 0
    if wrong := [n for n in o.only.split(",") if n and n not in DO]:
        ap.error(f"no such check: {', '.join(wrong)} (there are {', '.join(DO)})")
    files = changed_files(o.base)
    rows, left = [], []
    for row in CHECKS:
        name, level, _, inputs, _, _ = row
        if o.only:
            why = "" if name in o.only.split(",") else "not asked for"
        elif LEVELS.index(level) > LEVELS.index(o.level):
            why = f"belongs to {level}"
        elif o.changed and not touches(inputs, files):
            why = "its inputs did not change"
        elif o.level != "quick" and name in ("rust-changed", "digest-s1", "visual-quick"):
            why = "the full one runs instead"
        else:
            why = ""
        (left.append((name, why)) if why else rows.append(row))
    if o.list:
        for row in rows:
            print(f"run   {row[0]:16} {row[5]}")
        for name, why in left:
            print(f"skip  {name:16} {why}")
        return 0
    if not REPO.resolve().is_relative_to(MAIN.resolve()):
        print("STOP: use a worktree inside the main Racing checkout (docs/worktrees.md)")
        return 2
    r = Run(o)
    r.out.mkdir(parents=True)
    res, t = [], time.time()
    if o.package and any(row[4] in ("dev", "ship") for row in rows):
        if why := made_from_here(r.dev, r.ship):
            res.append(dict(name="package-source", passed=False, seconds=0, note=why, says="the packages are made from this source"))
            print(f"FAIL  package-source {why}", flush=True)
            r.dev = r.ship = None
    elif any(row[4] in ("dev", "ship") for row in rows):
        t1 = time.time()
        ok, note = build(r)
        res.append(dict(name="build", passed=ok, seconds=round(time.time() - t1, 1), note=note, says="the app builds"))
        print(f"{'pass' if ok else 'FAIL'}  build            {res[0]['seconds']:7.0f} s  {note}", flush=True)
        if not ok:
            r.dev = r.ship = None
    lane = lambda k: [row for row in rows if row[2] == k]
    with ThreadPoolExecutor(8) as pool:
        jobs = [pool.submit(run_one, r, row) for row in lane("text")]
        jobs += [pool.submit(lambda k=k: [run_one(r, row) for row in lane(k)]) for k in ("cpu", "gpu")]
        for j in jobs:
            v = j.result()
            res += v if isinstance(v, list) else [v]
    res += [run_one(r, row) for row in lane("alone")]
    bad = [x["name"] for x in res if not x["passed"]]
    what = f"only {o.only}" if o.only else f"{o.level}, only what --changed picked" if o.changed else o.level
    head = f"{what}: {'FAIL ' + ', '.join(bad) if bad else 'pass'}, {time.time() - t:.0f} s"
    state = f"commit {git('rev-parse', '--short', 'HEAD').strip()}{' with uncommitted changes' if git('status', '--porcelain').strip() else ''}, base {r.base[:8]}"
    lines = [f"# {head}", "", state, ""] + (["A part of the level: this is no proof for a merge or a release.", ""] if o.only or o.changed else [])
    lines += ["| check | result | s | note | a pass says |", "|---|---|---|---|---|"]
    lines += [f"| {x['name']} | {'pass' if x['passed'] else '**FAIL**'} | {x['seconds']:.0f} | {x['note']} | {x['says']} |" for x in res]
    lines += ["", "Not run: " + "; ".join(f"{n} ({w})" for n, w in left)] if left else []
    (r.out / "summary.md").write_text("\n".join(lines) + "\n", "utf-8")
    (r.out / "summary.json").write_text(json.dumps(dict(level=o.level, changed=o.changed, state=state, results=res, not_run=left), ensure_ascii=False, indent=1), "utf-8")
    print(f"{head}\n{r.out / 'summary.md'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
