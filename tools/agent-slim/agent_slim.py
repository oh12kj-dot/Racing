#!/usr/bin/env python3
"""agent_slim.py - cut token use in Claude Code sessions (hooks the user installed on this PC).

    agent_slim.py claude post        PostToolUse (Bash|PowerShell): long output -> full log file
                                     + summary (first lines, error/result lines, last lines, log path)
    agent_slim.py claude precompact  PreCompact: what the summary must keep and what it may drop
    agent_slim.py selftest           quick checks (seconds)

Why not only the official limit: Claude Code passes a successful command's output inline up to
30,000 characters (then a file and a 2,000-character preview), and a failed one up to about
10,000 characters as a head-and-tail excerpt with no file, so the middle of a long failing build
is lost and the command has to be run again to see it. This hook keeps the whole output in a
file and passes the error lines from anywhere in it plus the last lines.

The hook fails open: on any internal error it prints nothing and exits 0.
"""
import datetime
import hashlib
import json
import os
import re
import sys
import time

HOME = os.path.join(os.path.expanduser("~"), ".agent-slim")
CONFIG_PATH = os.path.join(HOME, "config.json")
DEFAULTS = {
    "output_limit_chars": 6000,     # shell output longer than this is summarised
    "head_lines": 15,
    "tail_lines": 30,
    "max_error_lines": 40,
    "log_keep_days": 14,
}
OPT_OUT = ("full-output", "agent-slim:off", "noslim")
# First words of commands whose output is the point of the command (reading files,
# diffs, searches): never summarised.
READ_WORDS = {"cat", "type", "get-content", "gc", "head", "tail", "sed", "awk", "less", "more",
              "grep", "rg", "findstr", "select-string", "sls", "jq", "nl", "wc", "ls", "dir",
              "get-childitem", "gci", "tree", "find", "fd", "echo", "write-output", "printf",
              "git"}
GIT_HEAVY = {"fetch", "clone", "pull", "push", "gc", "lfs", "submodule"}
ERROR_RE = re.compile(
    r"(?i)(\berror\b|\berrors?\[|\bfail(ed|ure|ures|ing)?\b|\bpanick?ed\b|\bexception\b|"
    r"\btraceback\b|\bfatal\b|\bassert(ion)?\b|\bmismatch\b|\bdiffer(s|ent)?\b|"
    r"test result:|\bwarning: unused\b|^\s*-->\s|\bFAILED\b|\bdenied\b|\bnot found\b)")


# ---------------------------------------------------------------- basics
def cfg():
    c = dict(DEFAULTS)
    try:
        with open(CONFIG_PATH, encoding="utf-8-sig") as f:
            c.update(json.load(f))
    except Exception:
        pass
    return c


def ensure(path):
    os.makedirs(path, exist_ok=True)
    return path


def log(line):
    try:
        with open(os.path.join(ensure(HOME), "agent-slim.log"), "a", encoding="utf-8") as f:
            f.write(time.strftime("%Y-%m-%d %H:%M:%S ") + line[:400] + "\n")
    except Exception:
        pass


def write(text):
    """UTF-8 bytes whatever the console code page is (cp932 on a Japanese Windows)."""
    sys.stdout.buffer.write(text.encode("utf-8", "replace"))
    sys.stdout.flush()


def out(obj):
    write(json.dumps(obj, ensure_ascii=False))


def decode(b):
    try:
        return b.decode("utf-8")
    except UnicodeDecodeError:
        import locale
        return b.decode(locale.getpreferredencoding(False) or "utf-8", "replace")


def read_payload():
    raw = sys.stdin.buffer.read().decode("utf-8", "replace")
    return json.loads(raw) if raw.strip() else {}


def prune(days):
    """Delete this tool's own old logs (only its own log folder)."""
    cut = time.time() - days * 86400
    for sub in ("logs",):
        base = os.path.join(HOME, sub)
        if not os.path.isdir(base):
            continue
        for name in os.listdir(base):
            p = os.path.join(base, name)
            try:
                if os.path.getmtime(p) < cut:
                    if os.path.isdir(p):
                        for root, dirs, files in os.walk(p, topdown=False):
                            for fn in files:
                                os.remove(os.path.join(root, fn))
                            for dn in dirs:
                                os.rmdir(os.path.join(root, dn))
                        os.rmdir(p)
                    else:
                        os.remove(p)
            except Exception:
                pass


# ---------------------------------------------------------------- summaries
def summarise(text, c, log_path, exit_code=None):
    lines = text.splitlines()
    n = len(lines)
    h, t = c["head_lines"], c["tail_lines"]
    head = lines[:h]
    tail = lines[max(h, n - t):]
    middle = lines[h:max(h, n - t)]
    errs, seen = [], set()
    for i, ln in enumerate(middle, start=h + 1):
        if ERROR_RE.search(ln):
            key = re.sub(r"\d+", "#", ln.strip())[:200]
            if key in seen:
                continue
            seen.add(key)
            errs.append(f"{i}: {ln[:300]}")
            if len(errs) >= c["max_error_lines"]:
                break
    parts = [f"[agent-slim] {n} lines, {len(text)} chars"
             + (f", exit code {exit_code}" if exit_code is not None else "")
             + f". Full output: {log_path}",
             "[agent-slim] Shown: first lines, lines that look like errors or results, last lines. "
             "Read the log file (search it, or read part of it) if you need more.",
             "----- first lines -----"]
    parts += [ln[:300] for ln in head]
    if errs:
        parts.append(f"----- error/result lines from the middle ({len(errs)}) -----")
        parts += errs
    if middle:
        parts.append(f"----- ({len(middle)} middle lines in the log) -----")
    parts.append("----- last lines -----")
    parts += [ln[:300] for ln in tail]
    return "\n".join(parts)


def log_file(prefix, text, base=None):
    day = datetime.date.today().strftime("%Y%m%d")
    d = ensure(os.path.join(base or os.path.join(HOME, "logs"), day))
    h = hashlib.sha1(text.encode("utf-8", "replace")).hexdigest()[:8]
    p = os.path.join(d, f"{time.strftime('%H%M%S')}-{prefix}-{h}.log")
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    return p


def first_word(cmd):
    s = cmd.strip()
    s = re.sub(r"^(?:&\s*)?(?:\S*(?:bash|sh|pwsh|powershell)(?:\.exe)?)\s+(?:-\w+\s+)*?(?:-lc|-c|-command)\s+",
               "", s, flags=re.I)
    s = s.strip("'\" ")
    s = re.sub(r"^(?:cd\s+\S+\s*(?:&&|;)\s*)", "", s, flags=re.I)
    m = re.match(r"[&\s]*['\"]?([^\s'\"]+)", s)
    if not m:
        return "", s
    w = os.path.basename(m.group(1).replace("\\", "/")).lower()
    for ext in (".exe", ".cmd", ".ps1"):
        if w.endswith(ext):
            w = w[: -len(ext)]
    return w, s


def is_read_command(cmd):
    w, s = first_word(cmd)
    if w == "git":
        sub = re.match(r"git\s+(?:-C\s+\S+\s+)?(\S+)", s, re.I)
        return not (sub and sub.group(1).lower() in GIT_HEAVY)
    if w in ("python", "python3", "py"):
        return re.search(r"\s-c\s", s + " ") is not None   # python -c "..." usually prints a file
    return w in READ_WORDS


def opted_out(cmd):
    low = cmd.lower()
    return any(k in low for k in OPT_OUT)


# ---------------------------------------------------------------- Claude: PostToolUse
def claude_post(p):
    c = cfg()
    if p.get("tool_name") not in ("Bash", "PowerShell"):
        return
    ti = p.get("tool_input") or {}
    cmd = str(ti.get("command", ""))
    if ti.get("run_in_background") or opted_out(cmd) or is_read_command(cmd):
        return
    r = p.get("tool_response")
    if not isinstance(r, dict):
        return
    so, se = str(r.get("stdout") or ""), str(r.get("stderr") or "")
    if r.get("isImage") or len(so) + len(se) <= c["output_limit_chars"]:
        return
    full = so + (("\n----- stderr -----\n" + se) if se else "")
    lp = log_file("claude", f"$ {cmd}\n\n{full}")
    new = dict(r)
    new["stdout"] = summarise(full, c, lp)
    new["stderr"] = ""
    log(f"claude post: {len(full)} -> {len(new['stdout'])} chars, {cmd[:80]}")
    out({"hookSpecificOutput": {"hookEventName": "PostToolUse", "updatedToolOutput": new}})


# ---------------------------------------------------------------- compaction
PRECOMPACT = """Instructions for this summary (agent-slim, a hook the user installed):
- Keep: the user's own requests and standing rules (word for word where short), the current task, the current stage and what is left in it, the branch and work folder, files changed, decisions made and why, measured values that passed or failed, open problems, and the exact next step.
- Keep the paths of saved files instead of their contents: prompt and stage files, progress files, reports, logs (agent-slim logs are under ~/.agent-slim/logs).
- Leave out: command output, build and test logs, diffs and file contents. Name the file where each can be read again.
- If the work follows a prompt split into stage files (a stages/README.md), write that README's path, the current stage file and the progress file, so they can be re-read instead of the whole prompt."""


def claude_precompact(p):
    write(PRECOMPACT)


# ---------------------------------------------------------------- self-test
def selftest():
    ok = True
    sample = "\n".join([f"   Compiling crate{i} v0.1.0" for i in range(400)]
                       + ["error[E0308]: mismatched types", "  --> src/lib.rs:10:5",
                          "test result: FAILED. 3 passed; 1 failed"] + [f"line {i}" for i in range(100)])
    s = summarise(sample, cfg(), "LOG")
    ok &= "error[E0308]" in s and "test result" in s and "line 99" in s and len(s) < len(sample) / 4
    ok &= is_read_command("Get-Content foo.txt") and is_read_command("git diff") and is_read_command("git show x:y")
    ok &= not is_read_command("git fetch origin") and not is_read_command("cargo build")
    ok &= not is_read_command("python tools/test-fast.py") and is_read_command('python -c "print(1)"')
    ok &= opted_out("cargo build # full-output") and not opted_out("cargo build")
    print("selftest:", "OK" if ok else "FAILED")
    return 0 if ok else 1


# ---------------------------------------------------------------- main
def main(argv):
    if len(argv) >= 2 and argv[1] == "selftest":
        return selftest()
    if len(argv) < 3:
        write(__doc__)
        return 0
    tool, event = argv[1], argv[2]
    try:
        p = read_payload()
        if tool == "claude" and event == "post":
            prune(cfg()["log_keep_days"])
            claude_post(p)
        elif tool == "claude" and event == "precompact":
            claude_precompact(p)
    except Exception as ex:  # fail open
        log(f"{tool} {event} internal error: {ex!r}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
