"""Perf-row measurement methods side by side (docs/sim-speedup.md section 11).

Runs the two halves of the 6C perf row (`pb2_6c_perf_arm`, PB2_PERF_ARM = none / all) and reports,
per half, the wall time and the CPU time of its process (GetProcessTimes, user + kernel), and the
ratios all / none.

  seq       the current method: none alone, then all alone (no other process of ours).
  together  both halves started at the same time, with LOAD other acceptance races
            (`pb2_6c_run`, PB2_6C_RUN = k,all for k = 2, 3, ...) running beside them, started
            first and stopped once both halves have finished (the load of an acceptance wave).

Usage: python -I tools/speedup/perf-cpu.py <pb2_acceptance exe> seq|together [LOAD]
Prints one line `PERFCPU mode ... wall_ratio X cpu_ratio Y` plus the per-half numbers.
"""
import ctypes
import ctypes.wintypes as W
import os
import subprocess
import sys
import time

k32 = ctypes.WinDLL("kernel32", use_last_error=True)


def cpu_seconds(handle):
    c, e, kt, ut = (W.FILETIME() for _ in range(4))
    if not k32.GetProcessTimes(int(handle), ctypes.byref(c), ctypes.byref(e), ctypes.byref(kt),
                               ctypes.byref(ut)):
        raise OSError(ctypes.get_last_error())
    f = lambda t: ((t.dwHighDateTime << 32) | t.dwLowDateTime) / 1e7
    return f(ut) + f(kt)


def start(exe, test, env_extra):
    env = dict(os.environ, **env_extra)
    env.pop("SIM_THREADS", None)
    env.pop("SIM_THREADS_AUTO", None)
    return subprocess.Popen([exe, test, "--ignored", "--exact", "--nocapture"], env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                            encoding="utf-8", errors="replace")


def finish(p, t0):
    out, _ = p.communicate()
    wall = time.time() - t0
    cpu = cpu_seconds(p._handle)
    line = next((l for l in out.splitlines() if l.startswith("PERFARM")), "PERFARM ? " + out[-300:])
    return wall, cpu, line


def main():
    exe = os.path.abspath(sys.argv[1])
    mode = sys.argv[2]
    load_n = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    res = {}
    if mode == "seq":
        for arm in ("none", "all"):
            t0 = time.time()
            p = start(exe, "pb2_6c_perf_arm", {"PB2_PERF_ARM": arm})
            res[arm] = finish(p, t0)
    elif mode == "together":
        load = [start(exe, "pb2_6c_run", {"PB2_6C_RUN": "%d,all" % (k + 2)}) for k in range(load_n)]
        time.sleep(5)
        t0 = time.time()
        ps = {arm: start(exe, "pb2_6c_perf_arm", {"PB2_PERF_ARM": arm}) for arm in ("none", "all")}
        # Each half's wall time ends when that half ends (a thread per half).
        import threading
        ths = [threading.Thread(target=lambda a=arm, p=p: res.__setitem__(a, finish(p, t0)))
               for arm, p in ps.items()]
        for t in ths:
            t.start()
        for t in ths:
            t.join()
        alive = sum(1 for q in load if q.poll() is None)
        for q in load:
            if q.poll() is None:
                q.kill()
            q.communicate()
        print("load processes %d, still running when both halves ended: %d" % (load_n, alive))
    else:
        raise SystemExit("mode seq|together")
    for arm in ("none", "all"):
        w, c, line = res[arm]
        print("  %s: wall %.1f s cpu %.1f s -- %s" % (arm, w, c, line))
    wr = res["all"][0] / res["none"][0]
    cr = res["all"][1] / res["none"][1]
    print("PERFCPU %s load %d wall_ratio %.4f cpu_ratio %.4f" % (mode, load_n, wr, cr))
    # The perf row (section 10.3 of the 6C contract): gate <= 1.10. Measured on CPU time when the
    # halves ran beside other work (together), on wall time when alone (seq, the old method).
    gated = cr if mode == "together" else wr
    print("PERF none %.1f s, strategy %.1f s, ratio %.3f on %s time (gate <= 1.10): %s" % (
        res["none"][1 if mode == "together" else 0], res["all"][1 if mode == "together" else 0],
        gated, "CPU" if mode == "together" else "wall", "PASS" if gated <= 1.10 else "FAIL"))
    return 0 if gated <= 1.10 else 1


if __name__ == "__main__":
    sys.exit(main())
