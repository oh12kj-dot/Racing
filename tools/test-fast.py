"""Daily test suite in parallel (docs/sim-speedup.md section 8, tier 1).

Runs exactly what `cargo test --release --workspace` runs, the same binaries with the same
arguments, but the test executables side by side instead of one after another:
  1. `cargo test --release --workspace --no-run --message-format=json` builds every test target
     and lists its executable;
  2. each executable runs in its package directory (as cargo does), with CARGO_MANIFEST_DIR set,
     longest first (durations remembered in target/test-fast-times.json);
  3. the doc-tests run at the same time through `cargo test --release --workspace --doc`.
Exit status 0 only if every binary and the doc-tests pass. A binary with wall-clock budget
asserts (TIMED) that fails under the parallel load is rerun alone afterwards. Extra arguments after `--` go to
every test binary (for example `-- --include-ignored`).

--timeout SECONDS stops any one test binary (or the doc-tests) that runs longer and counts it as
failed (exit 124), so a hung binary fails with its name instead of running into the CI job limit.

--known-failures FILE (CI only, KJ 2026-12-26): the tests listed in FILE (tools/known-failing-tests.txt)
still run and their output is printed, but their failure alone does not fail the run. Any other
failure still does. A listed test that passes, or that no longer exists in a binary that ran,
fails the run, so the list is kept in step with TODO.md "既知の失敗テスト". Without the option
(the local `cargo test --release` and this script by default) every failure counts.

Usage: python -I tools/test-fast.py [-j JOBS] [--timeout SECONDS] [--known-failures FILE]
       [-- test-binary args]
"""
import json
import os
import re
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TIMES = os.path.join(ROOT, "target", "test-fast-times.json")
# Test targets whose tests assert wall-clock budgets (files under crates/*/tests, top level
# only, that contain both `elapsed` and `assert`; 2026-11-13). crates/*/src is not scanned, so
# a wall-clock assert added to a unit test there has to be added here by hand. Keep in step
# when such a test is added; `python -I tools/test-fast.py --check-timed` verifies the sync
# for crates/*/tests in CI.
TIMED = {
    "family/test", "line/test", "world_ai/test", "track/test", "io/test", "perf_budget/test",
    "scenarios/test", "spline/test", "driver/test", "rng_util/test",
    "core/test",
}
# Detected by the elapsed+assert scan but intentionally not TIMED:
# pb2_acceptance only reports wall time (println); its asserts are on digests,
# not on elapsed values, so a parallel-load failure is a real failure.
# snapshot_long_resume is feature-gated. Its long proof is ignored by default;
# elapsed is reporting/optional measurement (and a deadline in that ignored
# gate), not a wall-clock assertion. Its equality failures must not be retried.
# bake_dive_limits / bake_lines are ignored bake tools: elapsed is only printed, never asserted.
TIMED_EXCLUDED = {"pb2_acceptance", "snapshot_long_resume", "bake_dive_limits", "bake_lines"}


def check_timed():
    """Verify TIMED matches the elapsed+assert scan of crates/*/tests/*.rs (top level only).

    Returns 0 when in sync, 1 otherwise. Subdirectory modules (e.g. pb2_scratch/runner.rs)
    belong to their parent test target and are not scanned separately.
    """
    detected = set()
    tests_root = os.path.join(ROOT, "crates")
    for crate in sorted(os.listdir(tests_root)):
        tdir = os.path.join(tests_root, crate, "tests")
        if not os.path.isdir(tdir):
            continue
        for name in sorted(os.listdir(tdir)):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(tdir, name)
            with open(path, encoding="utf-8", errors="replace") as f:
                text = f.read()
            if "elapsed" in text and "assert" in text:
                detected.add(name[:-3])
    timed_stems = {e.split("/")[0] for e in TIMED}
    missing = detected - timed_stems - TIMED_EXCLUDED
    stale = timed_stems - detected
    ok = True
    for stem in sorted(missing):
        print(f"TIMED missing: {stem} (has elapsed+assert but is not in TIMED)")
        ok = False
    for stem in sorted(stale):
        print(f"TIMED stale: {stem} (in TIMED but no elapsed+assert test file)")
        ok = False
    if ok:
        print(f"TIMED in sync: {len(timed_stems)} targets, excluded={sorted(TIMED_EXCLUDED)}")
    return 0 if ok else 1


def load_known_failures(path):
    """{binary name: {test name}} from FILE: `binary test` per line, `#` starts a comment."""
    known = {}
    with open(path, encoding="utf-8") as f:
        for n, raw in enumerate(f, 1):
            line = raw.split("#", 1)[0].strip()
            if not line:
                continue
            words = line.split()
            if len(words) != 2:
                raise ValueError("%s:%d: expected `binary test`, got %r" % (path, n, raw.strip()))
            known.setdefault(words[0], set()).add(words[1])
    return known


TEST_LINE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)")


def classify(code, out, listed):
    """How a binary's run reads against its known failures (`listed`, a set of test names).

    Returns (bad, notes): bad is True when the run must fail; notes are lines to print.
    A failure is excused only when the binary exited 101 (libtest's test failure), every
    FAILED test is listed, and the summary count matches the FAILED lines. A crash, timeout
    or any unlisted failure stays bad. A listed test that passed or is missing is bad too.
    """
    state = {}
    for line in out.splitlines():
        m = TEST_LINE.match(line)
        if m:
            state[m.group(1)] = m.group(2)
    failed = {t for t, st in state.items() if st == "FAILED"}
    counted = 0
    for line in out.splitlines():
        if line.startswith("test result:"):
            counted += int(line.replace(";", "").split()[5])
    notes = []
    bad = False
    for t in sorted(listed):
        st = state.get(t)
        if st == "FAILED":
            notes.append("known failure (still failing, not counted): %s" % t)
        elif st == "ok":
            notes.append("known failure now PASSES: %s (remove it from the list and TODO.md)" % t)
            bad = True
        elif st == "ignored":
            notes.append("known failure was ignored, not run: %s" % t)
        else:
            notes.append("known failure not found in this binary: %s (stale list entry)" % t)
            bad = True
    if code == 0:
        return bad, notes
    if code != 101 or not failed or failed - set(listed) or counted != len(failed):
        return True, notes
    return bad, notes


def main():
    args = sys.argv[1:]
    if "--check-timed" in args:
        return check_timed()
    extra = []
    if "--" in args:
        i = args.index("--")
        args, extra = args[:i], args[i + 1:]
    # --skip-timed: every binary but the TIMED ones (and the doc-tests); --only-timed: the TIMED
    # binaries alone, one after another. tools/accept-run.sh runs the first beside the races and
    # the second after them, so a wall-clock budget is measured on an idle machine. The asserts
    # are the same either way; only the condition of the measurement changes.
    skip_timed = "--skip-timed" in args
    only_timed = "--only-timed" in args
    args = [a for a in args if a not in ("--skip-timed", "--only-timed")]
    timeout = None
    if "--timeout" in args:
        i = args.index("--timeout")
        timeout = float(args[i + 1])
        args = args[:i] + args[i + 2:]
    known = {}
    if "--known-failures" in args:
        i = args.index("--known-failures")
        known = load_known_failures(args[i + 1])
        args = args[:i] + args[i + 2:]
    jobs = max(1, (os.cpu_count() or 2) // 2)
    if len(args) >= 2 and args[0] == "-j":
        jobs = int(args[1])
    if only_timed:
        jobs = 1
    t0 = time.time()
    build = subprocess.run(
        ["cargo", "test", "--release", "--workspace", "--no-run", "--message-format=json"],
        cwd=ROOT, capture_output=True, text=True,
                           encoding="utf-8", errors="replace")
    if build.returncode != 0:
        sys.stderr.write(build.stderr)
        print("BUILD FAILED")
        return 1
    tests = []
    for line in build.stdout.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") == "compiler-artifact" and m.get("executable") and \
                m.get("profile", {}).get("test"):
            name = "%s/%s" % (m["target"]["name"], "+".join(m["target"]["kind"]))
            tests.append((name, m["executable"], os.path.dirname(m["manifest_path"])))
    # Results are keyed by name: two packages with a test target of the same name would
    # overwrite each other. Such names get the package directory in front ("sim-core:x/test");
    # unique names stay as they are (TIMED and target/test-fast-times.json use them).
    counts = {}
    for name, _, _ in tests:
        counts[name] = counts.get(name, 0) + 1
    tests = [(name if counts[name] == 1 else "%s:%s" % (os.path.basename(cwd), name), exe, cwd)
             for name, exe, cwd in tests]

    def timed(name):
        return name.split(":", 1)[-1] in TIMED
    t_build = time.time() - t0
    try:
        with open(TIMES, encoding="utf-8") as f:
            past = json.load(f)
    except (OSError, ValueError):
        past = {}
    tests.sort(key=lambda t: -past.get(t[0], 1.0e9))
    if skip_timed:
        tests = [t for t in tests if not timed(t[0])]
    if only_timed:
        tests = [t for t in tests if timed(t[0])]

    results = {}
    lock = threading.Lock()

    def execute(cmd, **kwargs):
        """(exit code, output); a run past --timeout is killed and reported as exit 124."""
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8",
                               errors="replace", timeout=timeout, **kwargs)
            return p.returncode, p.stdout + p.stderr
        except subprocess.TimeoutExpired as e:
            def text(x):
                return x.decode("utf-8", "replace") if isinstance(x, bytes) else (x or "")
            return 124, text(e.stdout) + text(e.stderr) + "\nTIMEOUT: killed after %.0f s\n" % timeout

    def run(t):
        name, exe, cwd = t
        env = dict(os.environ, CARGO_MANIFEST_DIR=cwd)
        s = time.time()
        code, out = execute([exe] + extra, cwd=cwd, env=env)
        d = time.time() - s
        with lock:
            results[name] = (code, d, out)
        return name

    def doc():
        s = time.time()
        code, out = execute(["cargo", "test", "--release", "--workspace", "--doc"], cwd=ROOT)
        with lock:
            results["doc-tests"] = (code, time.time() - s, out)

    t1 = time.time()
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futs = ([] if only_timed else [pool.submit(doc)]) + [pool.submit(run, t) for t in tests]
        for f in futs:
            f.result()
    t_run = time.time() - t1

    # Binaries with wall-clock budget asserts: a failure under the parallel load is run again,
    # alone and one after another (the condition `cargo test` gives them). A failure alone is a
    # failure; every rerun is printed.
    by_name = {t[0]: t for t in tests}
    reruns = [n for n in sorted(results) if timed(n) and results[n][0] != 0]
    for n in reruns:
        print("rerun alone (wall-clock budget test under parallel load): " + n)
        run(by_name[n])
    t_run = time.time() - t1

    passed = failed = ignored = 0
    bad = []
    excused = []
    for name, (code, d, out) in sorted(results.items()):
        for line in out.splitlines():
            if line.startswith("test result:"):
                w = line.replace(";", "").split()
                passed += int(w[3])
                failed += int(w[5])
                ignored += int(w[7])
        listed = known.get(name.split(":", 1)[-1], set())
        if listed:
            is_bad, notes = classify(code, out, listed)
        else:
            is_bad, notes = code != 0, []
        if code != 0 or notes:
            sys.stdout.write("==== %s (exit %d)\n%s\n" % (name, code, out[-6000:]))
        for note in notes:
            print("  " + note)
        if is_bad:
            bad.append(name)
        elif code != 0:
            excused.append(name)
    ran = {n.split(":", 1)[-1] for n in results}
    for name in sorted(set(known) - ran):
        if not (skip_timed or only_timed):
            print("known-failures list names a binary that did not run: %s (stale list entry)"
                  % name)
            bad.append(name)
    past.update({n: r[1] for n, r in results.items() if n != "doc-tests"})
    os.makedirs(os.path.dirname(TIMES), exist_ok=True)
    with open(TIMES, "w", encoding="utf-8") as f:
        json.dump(past, f, indent=0, sort_keys=True)
    slow = sorted(results.items(), key=lambda kv: -kv[1][1])[:3]
    print("slowest: " + ", ".join("%s %.1f s" % (n, r[1]) for n, r in slow))
    if only_timed:
        print("timed binaries alone, after the races")
    print("binaries %d + doc-tests; passed %d failed %d ignored %d; build %.0f s, run %.0f s "
          "(-j %d)" % (len(tests), passed, failed, ignored, t_build, t_run, jobs))
    if excused:
        print("KNOWN FAILURES (listed in the --known-failures file, not counted): "
              + " ".join(excused))
    if bad:
        print("FAILED: " + " ".join(bad))
        return 1
    print("ALL PASSED" + (" except the known failures above" if excused else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
