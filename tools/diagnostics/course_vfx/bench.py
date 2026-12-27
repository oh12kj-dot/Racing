"""Launcher and sampler for the course-VFX runs (from the 2026-12 perf study).

Launches one packaged RaceSpectator run and samples it once a second:
working set / commit / CPU per process, CPU per named thread, dedicated VRAM of the
process (PDH "GPU Process Memory"), nvidia-smi memory and utilisation, and every other
UE / race / build process that was alive meanwhile (a run with one is marked contaminated, and
so is a run during which all other programs together used more than two cores).

It never stops a process it did not start.
"""
from __future__ import annotations

import csv
import ctypes as C
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import time
from ctypes import wintypes as W
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
k32 = C.WinDLL("kernel32", use_last_error=True)
psapi = C.WinDLL("psapi", use_last_error=True)
pdh = C.WinDLL("pdh")

CROWD = 200  # percent of one core. Programs that BUSY does not name count too once they use this much together.
BUSY = re.compile(r"^(RaceSpectator|UnrealEditor|UnrealBuildTool|ShaderCompileWorker|cl|link|rustc|cargo|blender|blender-launcher|UnrealPak|ffmpeg|dotnet|AutomationTool|lld-link)(-.*)?\.exe$", re.I)


class PROCESSENTRY32W(C.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("pid", W.DWORD), ("heap", C.c_size_t),
                ("mod", W.DWORD), ("threads", W.DWORD), ("ppid", W.DWORD), ("pri", C.c_long),
                ("flags", W.DWORD), ("name", C.c_wchar * 260)]


class THREADENTRY32(C.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("tid", W.DWORD), ("pid", W.DWORD),
                ("base", C.c_long), ("delta", C.c_long), ("flags", W.DWORD)]


class PMC(C.Structure):
    _fields_ = [("cb", W.DWORD), ("faults", W.DWORD), ("PeakWS", C.c_size_t), ("WS", C.c_size_t),
                ("a", C.c_size_t), ("b", C.c_size_t), ("c", C.c_size_t), ("d", C.c_size_t),
                ("Pagefile", C.c_size_t), ("PeakPagefile", C.c_size_t), ("Private", C.c_size_t)]


class PDH_VALUE(C.Structure):
    _fields_ = [("CStatus", W.DWORD), ("pad", W.DWORD), ("largeValue", C.c_longlong)]


k32.CreateToolhelp32Snapshot.restype = W.HANDLE
k32.OpenProcess.restype = W.HANDLE
k32.OpenThread.restype = W.HANDLE
k32.CloseHandle.argtypes = [W.HANDLE]
k32.Process32FirstW.argtypes = k32.Process32NextW.argtypes = [W.HANDLE, C.c_void_p]
k32.Thread32First.argtypes = k32.Thread32Next.argtypes = [W.HANDLE, C.c_void_p]
k32.GetProcessTimes.argtypes = [W.HANDLE] + [C.c_void_p] * 4
k32.GetThreadTimes.argtypes = [W.HANDLE] + [C.c_void_p] * 4
k32.GetThreadDescription.argtypes = [W.HANDLE, C.POINTER(C.c_void_p)]
k32.LocalFree.argtypes = [C.c_void_p]
psapi.GetProcessMemoryInfo.argtypes = [W.HANDLE, C.c_void_p, W.DWORD]
pdh.PdhOpenQueryW.argtypes = [C.c_void_p, C.c_size_t, C.c_void_p]
pdh.PdhAddEnglishCounterW.argtypes = [W.HANDLE, W.LPCWSTR, C.c_size_t, C.c_void_p]
pdh.PdhCollectQueryData.argtypes = [W.HANDLE]
pdh.PdhGetFormattedCounterValue.argtypes = [W.HANDLE, W.DWORD, C.c_void_p, C.c_void_p]
pdh.PdhExpandWildCardPathW.argtypes = [W.LPCWSTR, W.LPCWSTR, C.c_void_p, C.POINTER(W.DWORD), W.DWORD]
pdh.PdhCloseQuery.argtypes = [W.HANDLE]


def processes():
    s = k32.CreateToolhelp32Snapshot(2, 0)
    e = PROCESSENTRY32W(); e.dwSize = C.sizeof(e)
    out = []
    ok = k32.Process32FirstW(s, C.byref(e))
    while ok:
        out.append((e.pid, e.ppid, e.name))
        ok = k32.Process32NextW(s, C.byref(e))
    k32.CloseHandle(s)
    return out


class USTR(C.Structure):
    _fields_ = [("len", W.USHORT), ("max", W.USHORT), ("buf", C.c_void_p)]


def cmdline_of(pid):
    """Command line of a process (ProcessCommandLineInformation, needs only QUERY_LIMITED). Local logs only."""
    h = k32.OpenProcess(0x1000, False, pid)
    if not h:
        return ""
    try:
        buf = C.create_string_buffer(65536); n = W.ULONG()
        if C.WinDLL("ntdll").NtQueryInformationProcess(W.HANDLE(h), 60, buf, len(buf), C.byref(n)):
            return ""
        u = USTR.from_buffer(buf)
        return C.wstring_at(u.buf, u.len // 2) if u.buf else ""
    finally:
        k32.CloseHandle(h)


def busy(own=()):
    return sorted(f"{p}:{n}" for p, pp, n in processes() if BUSY.match(n) and p not in own and pp not in own)


def system_busy():
    """Busy CPU seconds of the whole machine (all cores), from GetSystemTimes."""
    i, k, u = W.FILETIME(), W.FILETIME(), W.FILETIME()
    k32.GetSystemTimes(C.byref(i), C.byref(k), C.byref(u))
    return ft(k) + ft(u) - ft(i)


def crowd(seconds=3):
    """CPU use of everything on the machine now, in percent of one core, as a list that is empty below CROWD."""
    a, t = system_busy(), time.perf_counter()
    time.sleep(seconds)
    use = (system_busy() - a) / (time.perf_counter() - t) * 100
    return [f"load:{use:.0f}%"] if use > CROWD else []


def free_commit_gb():
    """Memory Windows can still promise (RAM and page file) to all programs together."""
    m = (C.c_ulonglong * 8)(); C.cast(m, C.POINTER(W.DWORD))[0] = 64
    k32.GlobalMemoryStatusEx(C.byref(m))
    return m[4] / 2**30


def room(gb=6, wait=1800):
    """Waits until there is memory for one more run (a race uses up to about 5 GB). When it runs out, any program of any session
    dies, not only the last one to start. Starts of the last minute count too: they have not taken their share yet."""
    f = Path(tempfile.gettempdir()) / "racespectator-starts.txt"
    said, end = False, time.monotonic() + wait
    while True:
        try:
            recent = [t for t in map(float, f.read_text().split()) if 0 <= time.time() - t < 60]
        except (OSError, ValueError):
            recent = []
        if free_commit_gb() >= gb * (1 + len(recent)) or time.monotonic() > end:
            try:
                f.write_text(" ".join(map(str, [*recent, time.time()])))
            except OSError:
                pass
            return
        if not said:
            print(f"waiting for memory: {free_commit_gb():.0f} GB free", file=sys.stderr, flush=True)
            said = True
        time.sleep(3 + os.getpid() % 5)


def proc_times():
    out = {}
    for pid, _, name in processes():
        h = k32.OpenProcess(0x1000, False, pid)
        if h:
            t = times(h, k32.GetProcessTimes)
            if t is not None:
                out[pid] = (name, t)
            k32.CloseHandle(h)
    return out


def ft(f):
    return (f.dwHighDateTime << 32 | f.dwLowDateTime) / 1e7


def times(handle, fn):
    a, b, c, d = (W.FILETIME() for _ in range(4))
    if not fn(handle, C.byref(a), C.byref(b), C.byref(c), C.byref(d)):
        return None
    return ft(c) + ft(d)


def threads(pid):
    s = k32.CreateToolhelp32Snapshot(4, 0)
    e = THREADENTRY32(); e.dwSize = C.sizeof(e)
    out = {}
    ok = k32.Thread32First(s, C.byref(e))
    while ok:
        if e.pid == pid:
            h = k32.OpenThread(0x0800 | 0x0040, False, e.tid)  # QUERY_LIMITED | QUERY
            if h:
                p = C.c_void_p()
                name = ""
                if k32.GetThreadDescription(h, C.byref(p)) >= 0 and p.value:
                    name = C.wstring_at(p.value); k32.LocalFree(p)
                t = times(h, k32.GetThreadTimes)
                if t is not None:
                    out[e.tid] = (name or f"tid", t)
                k32.CloseHandle(h)
        ok = k32.Thread32Next(s, C.byref(e))
    k32.CloseHandle(s)
    return out


class Vram:
    """Dedicated GPU memory of one pid, through PDH (nvidia-smi reports N/A per process on WDDM)."""
    def __init__(self, pid):
        self.pid, self.q, self.cs = pid, None, []

    def read(self):
        if self.q is None:
            n = W.DWORD(0)
            path = f"\\GPU Process Memory(pid_{self.pid}_*)\\Dedicated Usage"
            pdh.PdhExpandWildCardPathW(None, path, None, C.byref(n), 0)
            if not n.value:
                return None
            buf = C.create_unicode_buffer(n.value + 2)
            if pdh.PdhExpandWildCardPathW(None, path, buf, C.byref(n), 0):
                return None
            paths = [p for p in C.wstring_at(buf, n.value).split("\0") if p]
            q = W.HANDLE()
            pdh.PdhOpenQueryW(None, 0, C.byref(q))
            for p in paths:
                c = W.HANDLE()
                if pdh.PdhAddEnglishCounterW(q, p, 0, C.byref(c)) == 0:
                    self.cs.append(c)
            if not self.cs:
                pdh.PdhCloseQuery(q); return None
            self.q = q
        if pdh.PdhCollectQueryData(self.q):
            return None
        tot = 0
        for c in self.cs:
            v = PDH_VALUE()
            if pdh.PdhGetFormattedCounterValue(c, 0x400, None, C.byref(v)) == 0:
                tot += v.largeValue
        return tot


def smi_reader(proc, rows):
    for line in proc.stdout:
        p = [x.strip() for x in line.split(",")]
        if len(p) == 3 and p[0].isdigit():
            rows.append((time.perf_counter(), int(p[0]), int(p[1]), float(p[2])))


def run(exe_dir, out, args, script, timeout=600, watch=None, userdir=None, env=None, detailed_threads=True):
    """One run. `watch`: {label: Path} files whose first appearance / growth is time-stamped (startup)."""
    out = Path(out).resolve(); out.mkdir(parents=True, exist_ok=True)
    udir = Path(userdir).resolve() if userdir else out / "user"
    game = next(Path(exe_dir).glob("RaceSpectator/Binaries/Win64/RaceSpectator*.exe"))
    a = [str(game), "RaceSpectator", f"-UserDir={udir}", f"-SimAppOut={out}"] + list(args)
    if script:
        a.append(f"-SimAppScript={script}")
    room()
    before = busy() or crowd(1)
    smi_rows = []
    smi = subprocess.Popen(["nvidia-smi", "--query-gpu=memory.used,utilization.gpu,clocks.sm", "--format=csv,noheader,nounits", "-lms", "1000"],
                           stdout=subprocess.PIPE, text=True, creationflags=0x08000000)
    threading.Thread(target=smi_reader, args=(smi, smi_rows), daemon=True).start()
    time.sleep(1.2)
    t0 = time.perf_counter(); wall0 = time.time()
    cmdline = subprocess.list2cmdline(a)
    # UE parses -Key="a b" itself, so quote the value rather than the whole token.
    cmdline = re.sub(r'"-(\w+)=([^"]*)"', r'-\1="\2"', cmdline)
    p = subprocess.Popen(cmdline, cwd=game.parent, env={**os.environ, **(env or {})})
    h = k32.OpenProcess(0x1000 | 0x0010, False, p.pid)
    vram = Vram(p.pid)
    rows, last_thr, thr_rows, other, seen = [], {}, [], set(), {}
    watch = {k: Path(v) for k, v in (watch or {}).items()}
    lines_seen = {}
    nxt = t0
    killed = False
    spans = {}; heavy = {}
    prev_cpu = 0.0; prev_t = t0; prev_sys = system_busy()
    prev_all = proc_times(); top_rows = []
    while p.poll() is None:
        now = time.perf_counter()
        for label, f in watch.items():
            try:
                n = f.read_text("utf-8", "replace").splitlines() if f.exists() else []
            except OSError:
                n = []
            for i in range(lines_seen.get(label, 0), len(n)):
                seen[f"{label}:{i}:{n[i].split(' ')[0].split(chr(9))[0]}"] = round(now - t0, 3)
            lines_seen[label] = max(len(n), lines_seen.get(label, 0))
        if now >= nxt:
            nxt = now + 1.0 if now - nxt > 1 else nxt + 1.0
            m = PMC(); m.cb = C.sizeof(m)
            psapi.GetProcessMemoryInfo(h, C.byref(m), m.cb)
            cpu = times(h, k32.GetProcessTimes) or 0.0
            dt = max(now - prev_t, 1e-6); sysb = system_busy()
            own = (cpu - prev_cpu) / dt * 100
            rows.append([round(now - t0, 3), m.WS, m.Private, round(own, 1), vram.read() or 0, round(max((sysb - prev_sys) / dt * 100 - own, 0), 1)])
            prev_sys = sysb
            al = proc_times()
            tops = sorted(((round((t - prev_all[q][1]) / dt * 100, 1), n, q) for q, (n, t) in al.items() if q in prev_all and q not in (p.pid, os.getpid(), smi.pid)), reverse=True)[:5]
            prev_all = al
            top_rows += [[round(now - t0, 3), n, c, q] for c, n, q in tops if c >= 5]
            new = [q for c, n, q in tops if c >= 30 and q not in heavy]
            if new:
                tab = {a: (b, n) for a, b, n in processes()}
                for q in new:
                    pp, n = tab.get(q, (0, al[q][0]))
                    heavy[q] = dict(t=round(now - t0, 1), name=n, cmd=cmdline_of(q)[:300], ppid=pp, parent=tab.get(pp, (0, "gone"))[1], parent_cmd=cmdline_of(pp)[:200])
            if detailed_threads:
                cur = threads(p.pid)
                agg = {}
                for tid, (name, t) in cur.items():
                    d = t - last_thr.get(tid, (name, t))[1]
                    g = re.sub(r"[\s_#]*\d+$", "", name)
                    agg[g] = agg.get(g, 0.0) + d
                last_thr = cur
                for g, d in agg.items():
                    if d > 0:
                        thr_rows.append([round(now - t0, 3), g, round(d / max(now - prev_t, 1e-6) * 100, 2)])
            prev_cpu, prev_t = cpu, now
            for b in busy((p.pid, os.getpid())):
                other.add(b); t = round(now - t0, 1)
                spans.setdefault(b, [t, t])[1] = t
        if now - t0 > timeout:
            p.kill(); killed = True; break   # our own child only
        time.sleep(0.01 if watch else 0.1)
    p.wait()
    wall = time.perf_counter() - t0
    smi.terminate()
    k32.CloseHandle(h)
    rest = sorted(r[5] for r in rows)
    if rest and rest[len(rest) // 2] > CROWD:
        other.add(f"load:{rest[len(rest) // 2]:.0f}%")
    with open(out / "samples.csv", "w", newline="") as f:
        w = csv.writer(f); w.writerow(["t", "ws", "commit", "cpu_pct", "vram_proc", "other_cpu_pct"]); w.writerows(rows)
    with open(out / "threads.csv", "w", newline="") as f:
        w = csv.writer(f); w.writerow(["t", "thread", "cpu_pct"]); w.writerows(thr_rows)
    with open(out / "smi.csv", "w", newline="") as f:
        w = csv.writer(f); w.writerow(["t", "mem_mib", "util", "sm_mhz"]); w.writerows([(round(t - t0, 3), a, b, c) for t, a, b, c in smi_rows])
    with open(out / "others.csv", "w", newline="") as f:
        w = csv.writer(f); w.writerow(["t", "process", "cpu_pct", "pid"]); w.writerows(top_rows)
    meta = dict(cmd=cmdline, exit=p.returncode, killed=killed, wall=round(wall, 2), start=wall0,
                busy_before=before, others=sorted(other), other_spans=spans, heavy=heavy, self_excluded=True, contaminated=bool(before or other),
                events=seen, smi_before=smi_rows[0][1] if smi_rows else None)
    (out / "meta.json").write_text(json.dumps(meta, indent=1, ensure_ascii=False), "utf-8")
    return meta


if __name__ == "__main__":
    print("busy:", busy() or crowd())
