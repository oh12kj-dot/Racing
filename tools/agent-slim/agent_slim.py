#!/usr/bin/env python3
"""agent_slim.py - cut token use in Claude Code sessions (hooks the user installed on this PC).

    agent_slim.py claude post        PostToolUse (Bash|PowerShell): a successful command whose output is
                                     longer than Claude Code's own inline limit -> full log file + summary
                                     (first lines, every warning/error/result line, last lines, log path)
    agent_slim.py claude precompact  PreCompact: what the summary must keep and what it may drop
    agent_slim.py selftest           quick checks (seconds)

Official behaviour (tools reference, checked 2026-12-31): a valid result is passed inline up to
bashOutputMaxChars (30,000 by default), past that as a file and a 2,000-character preview; a failure
is passed as a head-and-tail excerpt of about 10,000 characters with no file. This hook changes only
valid results past that limit, and only when its summary is shorter than the limit. Failures,
interrupted commands and results it cannot read are left exactly as Claude Code passes them.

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
    "output_limit_chars": None,     # None = Claude Code's own inline limit (bashOutputMaxChars, 30,000)
    "head_lines": 15,
    "tail_lines": 30,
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
WARN_RE = re.compile(r"(?i)(warn|警告|error|エラー|err\[|\bfail|\bpanick?ed\b|\bexception\b|traceback|\bfatal\b|"
                     r"test result:|^\s*-->\s|\bFAILED\b)")


def summarise(text, c, log_path):
    """First lines, every warning/error/result line from the middle (exact repeats once), last lines."""
    lines = text.splitlines()
    n = len(lines)
    h, t = c["head_lines"], c["tail_lines"]
    head = lines[:h]
    tail = lines[max(h, n - t):]
    middle = lines[h:max(h, n - t)]
    errs, seen = [], set()
    for i, ln in enumerate(middle, start=h + 1):
        if WARN_RE.search(ln):
            key = ln.strip()
            if key in seen:
                continue
            seen.add(key)
            errs.append(f"{i}: {ln[:500]}")
    parts = [f"[agent-slim] {n} lines, {len(text)} chars. Full output: {log_path}",
             "[agent-slim] Shown: the first lines, every warning/error/result line from the middle "
             "(exact repeats once) and the last lines. Search the log file if you need more.",
             "----- first lines -----"]
    parts += [ln[:500] for ln in head]
    if errs:
        parts.append(f"----- warning/error/result lines from the middle ({len(errs)}) -----")
        parts += errs
    if middle:
        parts.append(f"----- ({len(middle)} middle lines in the log) -----")
    parts.append("----- last lines -----")
    parts += [ln[:500] for ln in tail]
    return "\n".join(parts)


def official_limit(cwd):
    """Claude Code's inline limit for a successful command (tools reference, checked 2026-12-31):
    bashOutputMaxChars (4,000-128,000) if set in a settings file, else BASH_MAX_OUTPUT_LENGTH,
    else 30,000. Project settings win over user settings."""
    val = None
    files = [os.path.join(os.path.expanduser("~"), ".claude", "settings.json")]
    if cwd:
        files += [os.path.join(cwd, ".claude", "settings.json"), os.path.join(cwd, ".claude", "settings.local.json")]
    for f in files:
        try:
            with open(f, encoding="utf-8-sig") as fh:
                v = json.load(fh).get("bashOutputMaxChars")
            if isinstance(v, int) and v > 0:
                val = min(max(v, 4000), 128000)
        except Exception:
            pass
    if val is None:
        try:
            v = int(os.environ.get("BASH_MAX_OUTPUT_LENGTH", ""))
            if v > 0:
                val = min(v, 150000)
        except ValueError:
            pass
    return val or 30000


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
def exit_code_of(r):
    """The exit code if the result says it, else None."""
    for k in ("exitCode", "exit_code", "returnCode", "return_code", "code"):
        v = r.get(k)
        if isinstance(v, int):
            return v
    return None


def claude_post(p):
    """PostToolUse runs only for a valid result (exit 0, or 1 for grep/find/diff/test); a failure
    goes to PostToolUseFailure, which this hook leaves alone, so failures reach Claude exactly as
    Claude Code passes them. A valid result is shortened only when it is longer than Claude Code's
    own inline limit, and only when the summary is shorter than that limit."""
    c = cfg()
    if p.get("tool_name") not in ("Bash", "PowerShell"):
        return
    ti = p.get("tool_input") or {}
    cmd = str(ti.get("command", ""))
    if ti.get("run_in_background") or opted_out(cmd) or is_read_command(cmd):
        return
    r = p.get("tool_response")
    if not isinstance(r, dict) or "stdout" not in r:
        return                                  # result we cannot read: leave it as it is
    code = exit_code_of(r)
    if r.get("interrupted") or r.get("isImage") or (code is not None and code != 0):
        return                                  # not a clean success: leave it as it is
    so, se = str(r.get("stdout") or ""), str(r.get("stderr") or "")
    limit = c["output_limit_chars"] or official_limit(p.get("cwd"))
    if len(so) + len(se) <= limit:
        return
    full = so + (("\n----- stderr -----\n" + se) if se else "")
    lp = log_file("claude", f"$ {cmd}\n\n{full}")
    summary = summarise(full, c, lp)
    if len(summary) >= limit:
        log(f"claude post: summary not shorter than the limit, left as is, {cmd[:80]}")
        return
    new = dict(r)
    new["stdout"] = summary
    new["stderr"] = ""
    log(f"claude post: {len(full)} -> {len(summary)} chars (limit {limit}), {cmd[:80]}")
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
                       + ["warning: unused variable `a`", "warning: unused variable `a`", "警告: 古い設定",
                          "  --> src/lib.rs:10:5", "test result: ok. 4 passed"] + [f"line {i}" for i in range(100)])
    s = summarise(sample, cfg(), "LOG")
    ok &= "unused variable" in s and s.count("unused variable") == 1 and "警告" in s
    ok &= "test result" in s and "line 99" in s and len(s) < len(sample) / 4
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
