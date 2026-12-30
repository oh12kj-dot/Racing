#!/usr/bin/env python3
"""agent_slim.py - cut token use in Claude Code and Codex sessions automatically.

Hook entry points (stdin = the hook's JSON, stdout = the hook's answer):
    agent_slim.py claude prompt        UserPromptSubmit: save a long prompt as stage files
    agent_slim.py claude post          PostToolUse (Bash|PowerShell): long output -> log + summary
    agent_slim.py claude precompact    PreCompact: what the summary must keep
    agent_slim.py claude start         SessionStart (compact|resume): bring back stage + progress
    agent_slim.py codex  prompt        UserPromptSubmit: same as claude
    agent_slim.py codex  pre           PreToolUse (Bash): build/test commands run through `run`
    agent_slim.py codex  start         SessionStart (compact|resume)
Tools:
    agent_slim.py run <b64>            run a command, full log to a file, print a summary
    agent_slim.py split <file> <dir>   split a prompt file into stage files (same as the hook)
    agent_slim.py selftest             quick checks

Every hook fails open: on any internal error it prints nothing and exits 0,
so a bug here never blocks or changes normal work.
"""
import base64
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import time

HOME = os.path.join(os.path.expanduser("~"), ".agent-slim")
CONFIG_PATH = os.path.join(HOME, "config.json")
DEFAULTS = {
    "output_limit_chars": 6000,     # shell output longer than this is summarised
    "head_lines": 15,
    "tail_lines": 30,
    "max_error_lines": 40,
    "prompt_min_chars": 6000,       # prompts longer than this are saved as stage files
    "context_limit_chars": 9000,    # what a hook may add back after compaction
    "codex_shell": "auto",          # auto | powershell | pwsh | cmd | bash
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
# Codex: only these single commands are wrapped (first word, lower case, no extension).
HEAVY_WORDS = {"cargo", "msbuild", "dotnet", "cmake", "ninja", "make", "nmake", "ctest",
               "npm", "pnpm", "yarn", "npx", "pytest", "gradle", "gradlew", "mvn",
               "build.bat", "runuat.bat", "runuat", "build", "unrealbuildtool", "ubt",
               "unrealeditor-cmd", "unrealeditor"}
HEAVY_PY = re.compile(r"(?i)\b(test|tests|check|checks|build|bench|measure|run_|digest|ci)[\w\-]*\.py\b")
# Codex: a Python script or pytest run (python x.py ..., py -3 tools/x.py ..., python -m pytest ...)
PY_SCRIPT = re.compile(r"(?i)^\S*?(?:python3?|py)(?:\.exe)?(?:\s+-[0-9.]+)?(?:\s+-[uBOE]+)*\s+"
                       r"(?:[^\s'\"]+\.py\b|-m\s+(?:pytest|unittest)\b)")
CHAIN = re.compile(r"(;|&&|\|\||\||>|<|`|\$\(|\r|\n|\^)")
ERROR_RE = re.compile(
    r"(?i)(\berror\b|\berrors?\[|\bfail(ed|ure|ures|ing)?\b|\bpanick?ed\b|\bexception\b|"
    r"\btraceback\b|\bfatal\b|\bassert(ion)?\b|\bmismatch\b|\bdiffer(s|ent)?\b|"
    r"test result:|\bwarning: unused\b|^\s*-->\s|\bFAILED\b|\bdenied\b|\bnot found\b)")
STAGE_RE = re.compile(
    r"^#{2,3}\s*(第\s*[0-9０-９]+\s*段|(stage|phase|step|段階)\s*[0-9０-９]+|[0-9０-９]+\s*段目)",
    re.I)
START_RE = re.compile(r"^#{2,3}\s*(準備|最初に読むもの|setup|preparation|first read)", re.I)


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


def state_path(session_id):
    sid = re.sub(r"[^A-Za-z0-9_.-]", "_", str(session_id or "nosession"))[:80]
    return os.path.join(ensure(os.path.join(HOME, "sessions")), sid + ".json")


def load_state(session_id):
    try:
        with open(state_path(session_id), encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {}


def save_state(session_id, st):
    p = state_path(session_id)
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(st, f, ensure_ascii=False, indent=1)
    os.replace(tmp, p)


def prune(days):
    """Delete this tool's own old logs, saved prompts and session files."""
    cut = time.time() - days * 86400
    for sub in ("logs", "sessions", "prompts"):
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
        return not HEAVY_PY.search(s)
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


# ---------------------------------------------------------------- Codex: PreToolUse rewrite
def py_cmd():
    exe = sys.executable.replace("\\", "/")
    me = os.path.abspath(__file__).replace("\\", "/")
    return exe, me


def short_path(path):
    if os.name != "nt" or " " not in path:
        return path
    try:
        import ctypes
        buf = ctypes.create_unicode_buffer(1024)
        if ctypes.windll.kernel32.GetShortPathNameW(path, buf, 1024):
            return buf.value.replace("\\", "/")
    except Exception:
        pass
    return path


def wrap_command(cmd):
    exe, me = py_cmd()
    exe, me = short_path(exe), short_path(me)
    if " " in exe or " " in me:
        return None  # cannot write a form that every shell reads the same way
    b = base64.urlsafe_b64encode(cmd.encode("utf-8")).decode("ascii")
    return f"{exe} {me} run {b}"


def is_wrapped(cmd):
    return "agent_slim.py run " in cmd.replace("\\", "/")


def should_wrap(cmd):
    if not cmd.strip() or is_wrapped(cmd) or opted_out(cmd) or CHAIN.search(re.sub(r"\s2>&1\b", " ", cmd)):
        return False
    w, s = first_word(cmd)
    if w in HEAVY_WORDS:
        return True
    if w in ("python", "python3", "py") and PY_SCRIPT.match(s.replace("\\", "/")):
        return True
    return False


def codex_pre(p):
    if str(p.get("tool_name", "")).lower() not in ("bash", "shell", "exec_command", "local_shell",
                                                   "unified_exec", "shell_command"):
        return
    ti = p.get("tool_input")
    if not isinstance(ti, dict):
        return
    key = "command" if "command" in ti else ("cmd" if "cmd" in ti else None)
    if key is None or not isinstance(ti[key], str) or not should_wrap(ti[key]):
        return
    new_cmd = wrap_command(ti[key])
    if not new_cmd:
        return
    upd = dict(ti)
    upd["command"] = new_cmd
    if key == "cmd":
        upd["cmd"] = new_cmd
    log(f"codex pre: wrapped {ti[key][:120]}")
    out({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow",
                                "permissionDecisionReason": "agent-slim: output goes to a log, summary shown",
                                "updatedInput": upd}})


def shell_argv(cmd, c):
    sh = c.get("codex_shell", "auto")
    if sh == "auto":
        import shutil
        sh = ("pwsh" if shutil.which("pwsh") else "powershell") if os.name == "nt" else "bash"
    if sh == "pwsh":
        return ["pwsh", "-NoProfile", "-NonInteractive", "-Command", cmd]
    if sh == "powershell":
        return ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", cmd]
    if sh == "cmd":
        return ["cmd.exe", "/d", "/s", "/c", cmd]
    return ["bash", "-lc", cmd]


def run(b64):
    c = cfg()
    cmd = base64.urlsafe_b64decode(b64.encode("ascii")).decode("utf-8")
    base = None
    for cand in (os.path.join(HOME, "logs"), os.path.join(tempfile.gettempdir(), "agent-slim-logs"),
                 os.path.join(os.getcwd(), "target", "agent-slim-logs")):
        try:
            ensure(cand)
            probe = os.path.join(cand, ".w")
            open(probe, "w").close()
            os.remove(probe)
            base = cand
            break
        except Exception:
            continue
    t0 = time.time()
    try:
        proc = subprocess.run(shell_argv(cmd, c), stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        text = decode(proc.stdout)
        code = proc.returncode
    except FileNotFoundError as ex:
        text, code = f"agent-slim: could not start the shell: {ex}", 127
    secs = time.time() - t0
    if len(text) <= c["output_limit_chars"] or base is None:
        write(text)
        if base is None and len(text) > c["output_limit_chars"]:
            write("\n[agent-slim] no writable log folder, output not shortened\n")
    else:
        lp = log_file("codex", f"$ {cmd}\n(exit {code}, {secs:.0f} s)\n\n{text}", base)
        write(summarise(text, c, lp, code) + "\n")
    return code


# ---------------------------------------------------------------- prompts as stage files
def split_sections(text, fences=True):
    """[(heading or '', body_with_heading)] split at '## ' lines (outside code fences if fences)."""
    secs, cur, head, fence = [], [], "", False
    for ln in text.splitlines(keepends=True):
        if fences and ln.lstrip().startswith("```"):
            fence = not fence
        if not fence and re.match(r"^##\s", ln) and not ln.startswith("###"):
            if cur:
                secs.append((head, "".join(cur)))
            cur, head = [ln], ln.strip()
        else:
            cur.append(ln)
    if cur:
        secs.append((head, "".join(cur)))
    return secs


def classify(secs):
    """Each section -> 'shared', 'start' or 'stage-N' (N in order of appearance)."""
    kinds, n = [], 0
    for head, _ in secs:
        if head and STAGE_RE.match(head):
            kinds.append(f"stage-{n}")
            n += 1
        elif head and START_RE.match(head):
            kinds.append("start")
        else:
            kinds.append("shared")
    return kinds, n


def stage_label(head):
    m = re.search(r"第\s*([0-9０-９]+)\s*段|(?:stage|phase|step|段階)\s*([0-9０-９]+)", head, re.I)
    return (m.group(1) or m.group(2)) if m else ""


LOADER_JA = """# 段ごとの読み方（agent-slim が自動で作った。中身は元のプロンプトと同じで、何も削っていない）

- 全文: {full}
- この決まりは全部の段で守る: {shared}
- 始める前に 1 回だけ読む（準備と最初に読むもの）: {start}
- 段のファイル（今の段のものだけを読む）:
{stages}
- 進み具合: {progress}

読み方:
1. いまは 00-shared.md と、今の段のファイルだけを読んで進める。全文や前の段のファイルは読み直さない（前の段の一節が要るときは、その節だけを読む）。
2. 段を 1 つ終えるたびに、進み具合のファイルを書き直す（今の段、終わった段と報告の場所、作業フォルダとブランチ、次にすること、測った値の要点を合わせて 30 行まで）。それから次の段のファイルを読む。
3. 会話が要約されたあとや、新しい会話で続けるときは、00-shared.md、進み具合、今の段のファイルの 3 つを読んで続ける。
"""


def write_stage_files(text, d, label=""):
    """Write full.md, 00-shared.md, 01-start.md, stage-N.md, README.md, progress.md, manifest.json.
    Returns (n_stages, files) or (0, None) when the text has fewer than 2 stages."""
    fences = True
    secs = split_sections(text)
    kinds, n = classify(secs)
    if n < 2:  # e.g. the whole prompt pasted inside one ```text fence
        fences = False
        secs = split_sections(text, fences=False)
        kinds, n = classify(secs)
    if n < 2:
        return 0, None
    ensure(d)
    groups = {}
    order = []
    for (head, body), k in zip(secs, kinds):
        groups.setdefault(k, []).append(body)
        order.append({"kind": k, "heading": head, "sha1": hashlib.sha1(body.encode()).hexdigest()})
    files = {}

    def w(name, content):
        p = os.path.join(d, name)
        with open(p, "w", encoding="utf-8", newline="\n") as f:
            f.write(content)
        files[name] = p
        return p

    w("full.md", text)
    w("00-shared.md", "".join(groups.get("shared", [])))
    if groups.get("start"):
        w("01-start.md", "".join(groups["start"]))
    stage_names = []
    for i in range(n):
        body = "".join(groups[f"stage-{i}"])
        head = body.splitlines()[0] if body else ""
        lab = stage_label(head) or str(i)
        name = f"stage-{i:02d}.md"
        w(name, body)
        stage_names.append((name, lab, head.lstrip("# ").strip()))
    prog = os.path.join(d, "progress.md")
    if not os.path.exists(prog):
        w("progress.md", "# 進み具合\n\n- 今の段: まだ始めていない\n")
    else:
        files["progress.md"] = prog
    j = lambda n_: os.path.join(d, n_).replace("\\", "/")
    stages_list = "\n".join(f"  - {j(nm)} : {title}" for nm, lab, title in stage_names)
    w("README.md", LOADER_JA.format(full=j("full.md"), shared=j("00-shared.md"),
                                    start=j("01-start.md") if "01-start.md" in files else "（無し）",
                                    stages=stages_list, progress=j("progress.md")))
    with open(os.path.join(d, "manifest.json"), "w", encoding="utf-8") as f:
        json.dump({"label": label, "fences": fences, "sha1_full": hashlib.sha1(text.encode()).hexdigest(),
                   "order": order, "stages": [s[0] for s in stage_names]}, f, ensure_ascii=False, indent=1)
    return n, files


def reassemble(d):
    """Rebuild the text from the stage files in the original order (to prove nothing was dropped)."""
    with open(os.path.join(d, "manifest.json"), encoding="utf-8") as f:
        man = json.load(f)
    pools = {}
    for k in set(o["kind"] for o in man["order"]):
        name = ({"shared": "00-shared.md", "start": "01-start.md"}[k] if k in ("shared", "start")
                else f"stage-{int(k.split('-')[1]):02d}.md")
        with open(os.path.join(d, name), encoding="utf-8") as f:
            pools[k] = split_sections(f.read(), fences=man.get("fences", True))
    idx = {k: 0 for k in pools}
    outp = []
    for o in man["order"]:
        k = o["kind"]
        outp.append(pools[k][idx[k]][1])
        idx[k] += 1
    return "".join(outp)


def prompt_hook(p, tool):
    c = cfg()
    text = str(p.get("prompt") or "")
    if len(text) < c["prompt_min_chars"]:
        return
    h = hashlib.sha1(text.encode("utf-8", "replace")).hexdigest()[:10]
    d = os.path.join(HOME, "prompts", datetime.date.today().strftime("%Y%m%d") + "-" + h)
    n, files = write_stage_files(text, d, label=tool)
    sid = p.get("session_id")
    st = load_state(sid)
    if not files:
        # long but without stages: keep a copy so a later summary can point at it
        ensure(d)
        fp = os.path.join(d, "full.md")
        with open(fp, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        st["prompt"] = {"dir": d, "stages": 0}
        save_state(sid, st)
        msg = (f"[agent-slim] この長い指示は {fp.replace(chr(92), '/')} にも保存した。"
               "あとで決まりを確かめるときは、会話をさかのぼらず、このファイルの必要な節だけを読むこと。")
    else:
        st["prompt"] = {"dir": d, "stages": n}
        save_state(sid, st)
        with open(files["README.md"], encoding="utf-8") as f:
            readme = f.read()
        msg = ("[agent-slim] この指示には段が " + str(n) + " つあるので、段ごとのファイルにも分けて保存した"
               "（中身は同じ）。次の読み方で進めると、要約のあとも今の段だけを読み直せる。\n\n" + readme)
    log(f"{tool} prompt: {len(text)} chars, {n} stages -> {d}")
    out({"hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "additionalContext": msg}})


# ---------------------------------------------------------------- compaction
PRECOMPACT = """Instructions for this summary (agent-slim, a hook the user installed):
- Keep: the user's own requests and standing rules (word for word where short), the current task, the current stage and what is left in it, the branch and work folder, files changed, decisions made and why, measured values that passed or failed, open problems, and the exact next step.
- Keep the paths of saved files instead of their contents: stage files, progress files, reports, logs (agent-slim logs are under ~/.agent-slim/logs).
- Leave out: command output, build and test logs, diffs, file contents and long pasted prompts. Name the file where each can be read again.
- If a long prompt was saved as stage files, write its README path and the current stage file path."""


def find_progress(cwd):
    """Stage progress files that a prompt's loader asked for, newest first (in cwd and its worktrees)."""
    hits = []
    roots = [cwd]
    b = os.path.join(cwd, "build")
    if os.path.isdir(b):
        roots += [os.path.join(b, x) for x in os.listdir(b) if x.startswith("wt-")]
    for r in roots:
        sp = os.path.join(r, "target", "stage-progress")
        if os.path.isdir(sp):
            for fn in os.listdir(sp):
                if fn.endswith(".md"):
                    fp = os.path.join(sp, fn)
                    hits.append((os.path.getmtime(fp), fp))
    hits.sort(reverse=True)
    return [h[1] for h in hits if time.time() - h[0] < 7 * 86400][:2]


def read_head(path, limit):
    try:
        with open(path, encoding="utf-8-sig") as f:
            return f.read(limit)
    except Exception:
        return ""


def start_hook(p, tool):
    c = cfg()
    prune(c["log_keep_days"])
    if p.get("source") not in ("compact", "resume"):
        return
    st = load_state(p.get("session_id"))
    parts = []
    pr = st.get("prompt")
    if pr and os.path.isdir(pr.get("dir", "")):
        d = pr["dir"]
        if pr.get("stages"):
            parts.append(read_head(os.path.join(d, "README.md"), 3000))
            parts.append("今の進み具合（" + os.path.join(d, "progress.md").replace("\\", "/") + "）:\n"
                         + read_head(os.path.join(d, "progress.md"), 2500))
        else:
            parts.append("最初の長い指示は " + os.path.join(d, "full.md").replace("\\", "/")
                         + " にある。決まりを確かめるときはその必要な節だけを読む。")
    for fp in find_progress(p.get("cwd") or os.getcwd()):
        parts.append("段の進み具合のファイル（" + fp.replace("\\", "/") + "）:\n" + read_head(fp, 2500))
    if not parts:
        return
    msg = ("[agent-slim] 会話が要約された（または再開した）。下の進み具合から続け、決まりは保存したファイルの"
           "必要な節だけを読み直すこと（全文を読み直さない）。\n\n" + "\n\n".join(parts))
    msg = msg[: c["context_limit_chars"]]
    log(f"{tool} start({p.get('source')}): {len(msg)} chars")
    out({"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": msg}})


def claude_precompact(p):
    write(PRECOMPACT)
    st = load_state(p.get("session_id"))
    pr = st.get("prompt")
    if pr:
        write(f"\n- Saved prompt folder for this session: {pr['dir'].replace(chr(92), '/')}")


# ---------------------------------------------------------------- self-test
def selftest():
    ok = True
    sample = "\n".join([f"   Compiling crate{i} v0.1.0" for i in range(400)]
                       + ["error[E0308]: mismatched types", "  --> src/lib.rs:10:5",
                          "test result: FAILED. 3 passed; 1 failed"] + [f"line {i}" for i in range(100)])
    s = summarise(sample, cfg(), "LOG")
    ok &= "error[E0308]" in s and "test result" in s and len(s) < len(sample) / 4
    ok &= should_wrap("cargo test --release -p sim-session")
    ok &= should_wrap("python tools/test-fast.py --known-failures")
    ok &= should_wrap("py -3 tools\\compare_runs.py a b") and should_wrap("python noisy_test.py")
    ok &= not should_wrap("python -c \"print(1)\"") and not should_wrap("python -m pip install x")
    ok &= not should_wrap("cargo test && rm -rf x") and should_wrap("cargo test 2>&1")
    ok &= not should_wrap("cargo test 2>&1 | tail -n 40")
    ok &= not should_wrap("git status")
    ok &= not should_wrap("cargo build # full-output")
    ok &= is_read_command("Get-Content foo.txt") and is_read_command("git diff")
    ok &= not is_read_command("git fetch origin") and not is_read_command("cargo build")
    w = wrap_command("cargo build")
    if w:
        b = w.split(" run ", 1)[1]
        ok &= base64.urlsafe_b64decode(b).decode() == "cargo build"
    doc = ("intro\n## 検証の決まり\nrule\n## 準備\nprep\n## 第0段: a\nA\n```text\n## 第9段: in fence\n```\n"
           "## 合格の基準\ncrit\n## 第1段: b\nB\n### 第1段の細目\nb2\n## 報告の書き方\nrep\n")
    d = tempfile.mkdtemp()
    n, files = write_stage_files(doc, d)
    ok &= n == 2 and reassemble(d) == doc
    ok &= "## 合格の基準" in open(files["00-shared.md"], encoding="utf-8").read()
    ok &= "第9段" in open(files["stage-00.md"], encoding="utf-8").read()
    d2 = tempfile.mkdtemp()
    fenced = "```text\n" + doc.replace("```text\n## 第9段: in fence\n```\n", "") + "```\n"
    n2, f2 = write_stage_files(fenced, d2)
    ok &= n2 == 2 and reassemble(d2) == fenced
    print("selftest:", "OK" if ok else "FAILED")
    return 0 if ok else 1


# ---------------------------------------------------------------- main
def main(argv):
    if len(argv) >= 2 and argv[1] == "run":
        return run(argv[2])
    if len(argv) >= 2 and argv[1] == "split":
        n, files = write_stage_files(open(argv[2], encoding="utf-8-sig").read(), argv[3])
        print(f"{n} stages -> {argv[3]}" if files else "fewer than 2 stages; nothing written")
        if files:
            same = reassemble(argv[3]) == open(argv[2], encoding="utf-8-sig").read()
            print("reassembled == original:", same)
            return 0 if same else 1
        return 0
    if len(argv) >= 2 and argv[1] == "selftest":
        return selftest()
    if len(argv) < 3:
        print(__doc__)
        return 0
    tool, event = argv[1], argv[2]
    try:
        p = read_payload()
        if event == "prompt":
            prompt_hook(p, tool)
        elif tool == "claude" and event == "post":
            claude_post(p)
        elif tool == "claude" and event == "precompact":
            claude_precompact(p)
        elif tool == "codex" and event == "pre":
            codex_pre(p)
        elif event == "start":
            start_hook(p, tool)
    except Exception as ex:  # fail open
        log(f"{tool} {event} internal error: {ex!r}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
