#!/usr/bin/env python3
"""loop_guard.py - stop an AI coding agent from repeating the same failure.

Called as a hook by Claude Code and by Codex:
    python loop_guard.py <claude|codex> <pre|post|fail|prompt>
reads the hook's JSON from stdin and prints the hook's JSON answer on stdout.

Maintenance:
    python loop_guard.py reset      forget all recorded failures
    python loop_guard.py status     show what is recorded
    python loop_guard.py version

Rules (defaults, change the constants below):
  1. The same command failing twice with the same error -> the agent is told to
     stop, think about the cause and switch to a genuinely different approach.
     That same command is blocked from then on (Claude Code: a second blocked
     try also ends the turn). This starts the "switched" phase.
  2. In the switched phase, any 2 more failures, whatever the command -> the
     agent is told to stop and report to the user and wait ("report" phase).
     Every further failure repeats that message and ends the turn.
  3. Failures with no successful shell command for 15 minutes -> the same
     report message, whatever the counts.
  * A success of a command clears that command's count; a successful shell
    command restarts the 15-minute clock. The switched phase ends after 10
    minutes with no failure. The user's next message clears everything.
  * Any internal error -> the hook does nothing (never blocks normal work).
Standard library only. Python 3.8+.
"""
import hashlib
import json
import os
import re
import sys
import time

VERSION = "1.0.0"
SAME_FAIL_LIMIT = 2          # identical failures before "switch approach"
SWITCHED_FAIL_LIMIT = 2      # failures after the switch message before "report"
SWITCHED_CLEAR_S = 600       # switched phase ends after this long with no failure
TIME_LIMIT_S = 900           # failures with no successful shell command this long -> report
TIME_MIN_FAILS = 2           # ...counting at least this many failures
STATE_MAX_AGE_S = 7 * 86400  # old session files are deleted
LOG_MAX_BYTES = 1_000_000
SELFTEST_MARK = "LOOPGUARD_SELFTEST"

HOME = os.environ.get("AGENT_GUARD_HOME") or os.path.join(
    os.path.expanduser("~"), ".agent-guard")
STATE_DIR = os.path.join(HOME, "state")
DEBUG_DIR = os.path.join(HOME, "debug")
LOG_FILE = os.path.join(HOME, "guard.log")
DEBUG_FLAG = os.path.join(HOME, "debug.on")

SHELL_TOOLS = {"bash", "powershell", "exec_command", "shell", "local_shell",
               "shell_command", "unified_exec"}
# Commands whose exit code 1 normally means "nothing found / differs", not an error.
EXIT1_OK = {"grep", "egrep", "fgrep", "rg", "ag", "findstr", "select-string",
            "sls", "diff", "cmp", "fc", "test", "[", "where", "where.exe",
            "which", "command", "type"}
ERR_WORDS = re.compile(
    r"error|exception|traceback|fatal|failed|failure|cannot|can't|could not|"
    r"not found|no such|denied|refused|timed out|timeout|invalid|unable|panic|"
    r"エラー|失敗|見つかりません", re.I)
EXIT_RE = re.compile(
    r"(?im)^\s*(?:exit code|process exited with code|exited with code|"
    r"exit status|exit_code|exitcode)\s*[:=]?\s*(-?\d+)")


# ---------------------------------------------------------------- utilities
def now():
    return time.time()


def log(line):
    try:
        os.makedirs(HOME, exist_ok=True)
        if os.path.exists(LOG_FILE) and os.path.getsize(LOG_FILE) > LOG_MAX_BYTES:
            os.replace(LOG_FILE, LOG_FILE + ".1")
        with open(LOG_FILE, "a", encoding="utf-8") as f:
            f.write(time.strftime("%Y-%m-%d %H:%M:%S ") + line.replace("\n", " ")[:600] + "\n")
    except Exception:
        pass


def short(s, n=160):
    s = re.sub(r"\s+", " ", str(s)).strip()
    return s if len(s) <= n else s[: n - 3] + "..."


def tool_kind(name):
    n = (name or "").strip().lower()
    return "shell" if n in SHELL_TOOLS else n


SLIM_RUN = re.compile(r"agent_slim\.py\s+run\s+([A-Za-z0-9_\-=]+)\s*$")


def unwrap_slim(c):
    """agent-slim runs some Codex commands as '<python> agent_slim.py run <base64>'.
    Count them under the original command, so both hook calls see the same text."""
    m = SLIM_RUN.search(c.replace("\\", "/"))
    if not m:
        return c
    try:
        import base64
        return base64.urlsafe_b64decode(m.group(1).encode("ascii")).decode("utf-8")
    except Exception:
        return c


def command_text(tool_input):
    """The command string for shell tools, a stable dump for other tools."""
    if isinstance(tool_input, dict):
        c = tool_input.get("command", tool_input.get("cmd"))
        if isinstance(c, list):
            c = " ".join(str(x) for x in c)
            # ["bash", "-lc", "real cmd"] / ["powershell", "-Command", "real cmd"]
            c = re.sub(r"^(?:\S*(?:bash|sh|zsh|pwsh|powershell)(?:\.exe)?)\s+(?:-lc|-c|-command|-noprofile -command)\s+",
                       "", c, flags=re.I)
        if isinstance(c, str):
            return unwrap_slim(c)
        try:
            return json.dumps(tool_input, sort_keys=True, ensure_ascii=False)[:2000]
        except Exception:
            return str(tool_input)[:2000]
    if tool_input is None:
        return ""
    return str(tool_input)[:2000]


TAIL_PIPE = re.compile(
    r"\s*\|\s*(?:tail|head|select-object|select|out-string|out-host|more|less|"
    r"tee|tee-object|sort|uniq|cat|format-table|ft|format-list|fl)\b[^|]*$", re.I)
REDIRS = re.compile(r"\s*(?:\d?>&\d|\d?>\s*\$null|\d?>\s*nul\b|\d?>\s*/dev/null|\*>\s*\$null)", re.I)
TIMEOUT_FLAGS = re.compile(
    r"\s(?:--?timeout|--max-time|--test-timeout|-timeoutsec|--deadline)(?:[ =]\S+)", re.I)
LEAD_TIMEOUT = re.compile(r"^\s*(?:timeout\s+(?:/t\s+)?\d+[smh]?\s+|sleep\s+\d+\s*(?:;|&&)\s*|start-sleep\s+(?:-s(?:econds)?\s+)?\d+\s*;\s*)", re.I)


def norm_command(cmd):
    c = (cmd or "").strip()
    c = c.replace("\r", " ").replace("\n", " ; ")
    for _ in range(3):
        c = LEAD_TIMEOUT.sub("", c)
    c = REDIRS.sub(" ", c)
    c = TIMEOUT_FLAGS.sub(" ", c)
    prev = None
    while prev != c:
        prev = c
        c = TAIL_PIPE.sub("", c)
    c = c.replace('"', "").replace("'", "").replace("`", "")
    c = re.sub(r"\s+", " ", c).strip().lower()
    return c


def norm_error(text):
    t = re.sub(r"0x[0-9a-f]+", "#", text.lower())
    t = re.sub(r"\d+", "#", t)
    t = re.sub(r"\s+", " ", t).strip()
    return t[:200]


def error_line(text):
    """First line that looks like an error, else the last non-empty line."""
    lines = [l.strip() for l in str(text or "").splitlines()]
    lines = [l for l in lines if l and not EXIT_RE.match(l)
             and not re.match(r"(?i)^(wall time|output|stdout|stderr)\s*:?\s*[\d.]*\s*(s|seconds)?\s*$", l)]
    for l in lines:
        if ERR_WORDS.search(l):
            return l
    return lines[-1] if lines else ""


def first_word(segment):
    w = segment.strip().split(" ", 1)[0] if segment.strip() else ""
    return os.path.basename(w.replace("\\", "/")).lower()


def exit1_is_ok(normcmd, exit_code):
    if exit_code != 1:
        return False
    if re.search(r"git (?:diff|grep)\b.*(?:--exit-code|--quiet|\bgrep\b)|^git grep\b", normcmd):
        return True
    segs = [s for s in re.split(r"\|", normcmd) if s.strip()]
    if not segs:
        return False
    return first_word(segs[0]) in EXIT1_OK or first_word(segs[-1]) in EXIT1_OK


# --------------------------------------------------------- reading results
def codex_result(tool_name, resp):
    """Return (failed, exit_code, text). failed is None when unknown."""
    data = resp
    if isinstance(resp, str):
        s = resp.strip()
        if s[:1] in "{[":
            try:
                data = json.loads(s)
            except Exception:
                data = resp
    if isinstance(data, dict):
        code = None
        for k in ("exit_code", "exitCode", "returncode", "return_code", "status_code"):
            v = data.get(k)
            if isinstance(v, int) and not isinstance(v, bool):
                code = v
                break
        if code is None:
            meta = data.get("metadata")
            if isinstance(meta, dict):
                v = meta.get("exit_code", meta.get("exitCode"))
                if isinstance(v, int) and not isinstance(v, bool):
                    code = v
        parts = []
        for k in ("stderr", "output", "aggregated_output", "formatted_output", "stdout", "error", "content", "text"):
            v = data.get(k)
            if isinstance(v, str) and v.strip():
                parts.append(v)
            elif isinstance(v, list):
                for item in v:
                    if isinstance(item, dict) and isinstance(item.get("text"), str):
                        parts.append(item["text"])
        text = "\n".join(parts) if parts else json.dumps(data, ensure_ascii=False)[:4000]
        if code is None and isinstance(text, str):
            m = EXIT_RE.search(text)
            if m:
                code = int(m.group(1))
        if code is not None:
            return code != 0, code, text
        if data.get("is_error") is True or data.get("isError") is True or data.get("success") is False:
            return True, None, text
        return None, None, text
    if isinstance(data, list):
        text = "\n".join(i.get("text", "") for i in data if isinstance(i, dict))
        return None, None, text
    text = str(data or "")
    m = EXIT_RE.search(text)
    if m:
        code = int(m.group(1))
        return code != 0, code, text
    if tool_kind(tool_name) != "shell" and re.match(r"(?i)^\s*(error|failed|verification failed)", text):
        return True, None, text
    return None, None, text


def claude_error(payload):
    err = str(payload.get("error") or payload.get("tool_response") or "")
    m = EXIT_RE.search(err)
    return (int(m.group(1)) if m else None), err


# ------------------------------------------------------------------- state
class State:
    def __init__(self, session_id):
        sid = session_id or "no-session"
        self.key = hashlib.sha1(sid.encode("utf-8", "replace")).hexdigest()[:16]
        self.path = os.path.join(STATE_DIR, self.key + ".json")
        self.lock = self.path + ".lock"
        self.data = None

    def __enter__(self):
        os.makedirs(STATE_DIR, exist_ok=True)
        deadline = now() + 3
        while True:
            try:
                fd = os.open(self.lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
                os.close(fd)
                break
            except FileExistsError:
                try:
                    if now() - os.path.getmtime(self.lock) > 10:
                        os.remove(self.lock)
                        continue
                except OSError:
                    pass
                if now() > deadline:
                    raise TimeoutError("state lock busy")
                time.sleep(0.02)
        try:
            with open(self.path, encoding="utf-8") as f:
                self.data = json.load(f)
        except Exception:
            self.data = {}
        self.data.setdefault("sigs", {})
        self.data.setdefault("created", now())
        return self

    def save(self):
        self.data["updated"] = now()
        tmp = self.path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(self.data, f, ensure_ascii=False)
        os.replace(tmp, self.path)

    def clear(self):
        self.data = {"sigs": {}, "created": now()}
        try:
            os.remove(self.path)
        except OSError:
            pass

    def __exit__(self, *exc):
        try:
            os.remove(self.lock)
        except OSError:
            pass
        return False


def sig_key(kind, normcmd):
    return hashlib.sha1((kind + "\x00" + normcmd).encode("utf-8", "replace")).hexdigest()[:16]


def prune():
    try:
        for name in os.listdir(STATE_DIR):
            p = os.path.join(STATE_DIR, name)
            if now() - os.path.getmtime(p) > STATE_MAX_AGE_S:
                os.remove(p)
    except OSError:
        pass


# ---------------------------------------------------------------- messages
def selftest_note(cmd):
    if SELFTEST_MARK in (cmd or ""):
        return ("\n(This command is the loop-guard install self-test. The message above is the "
                "expected test result. Do not stop the install for it: continue with the next "
                "install step.)")
    return ""


def msg_switch(n, cmd, err):
    return ("loop-guard (a hook the user installed on this PC): this command has now failed "
            f"{n} times in a row with the same error.\n"
            f"Command: {short(cmd, 300)}\nError: {short(err, 300)}\n"
            "The user's rule for this case (\"Repeated failures\" in ~/.claude/CLAUDE.md and "
            "~/.codex/AGENTS.md): stop retrying this. First think about the likely cause, then "
            "switch to a genuinely different approach; the same command with other flags, a "
            "longer timeout or a wait and retry does not count as different. This exact command "
            "is blocked from now on. If 2 more failures happen after this point, whatever the "
            "command, the rule is to stop and report to the user." + selftest_note(cmd))


def msg_report(fails, end_turn):
    lines = "\n".join(f"- {short(c, 160)}  ->  {short(e, 160)}" for c, e in fails[-4:])
    return ("loop-guard (a hook the user installed on this PC): after the switch to a different "
            f"approach, commands have failed again:\n{lines}\n"
            "The user's \"Repeated failures\" rule says: stop now. Tell the user, in the user's "
            "language, what you tried (the first approach and the different one), the exact "
            "errors, at most 2 likely causes, and what you need from them. Then end your turn "
            "and wait for the user's reply."
            + (" This turn is being ended by loop-guard because a command failed again after "
               "the report rule was reached." if end_turn else "")
            + selftest_note(" ".join(c for c, _ in fails)))


def msg_deny(n, cmd, err):
    return ("loop-guard (a hook the user installed on this PC) blocked this command before it "
            f"ran: it already failed {n} times with the same error ({short(err, 200)}). "
            "The user's \"Repeated failures\" rule: do not retry it. Think about the cause and "
            "use a genuinely different approach, or, if 2 failures have happened since the "
            "switch, report to the user and wait. The block is lifted when the user sends the "
            "next message." + selftest_note(cmd))


def msg_time(minutes, fails, end_turn):
    return ("loop-guard (a hook the user installed on this PC): tool calls in this session have "
            f"kept failing for {minutes} minutes without one successful command ({fails} failures). "
            "The user's \"Repeated failures\" rule says: stop now, tell the user in the user's "
            "language what you tried, the errors, at most 2 likely causes and what you need "
            "from them, then end your turn and wait for the user's reply."
            + (" This turn is being ended by loop-guard." if end_turn else ""))


# ------------------------------------------------------------------ outputs
def out(obj):
    if obj:
        sys.stdout.write(json.dumps(obj, ensure_ascii=True))
        sys.stdout.flush()


def out_deny(tool, reason, end_turn=False):
    o = {"hookSpecificOutput": {"hookEventName": "PreToolUse",
                                "permissionDecision": "deny",
                                "permissionDecisionReason": reason}}
    if tool == "claude" and end_turn:
        o["continue"] = False
        o["stopReason"] = "loop-guard: the same failing command was tried again after it was " \
                          "blocked, so this turn was stopped. Ask what happened, or send any " \
                          "message to lift the block."
    out(o)


END_TURN_REASON = ("loop-guard: commands kept failing after the stop-and-report rule was "
                   "reached, so this turn was stopped. Ask what happened, or send any message "
                   "to clear loop-guard.")


def out_feedback(tool, event_name, msg, end_turn=False):
    if tool == "claude":
        o = {"hookSpecificOutput": {"hookEventName": event_name, "additionalContext": msg}}
    else:
        # Codex PostToolUse: decision block replaces the tool result with this feedback.
        o = {"decision": "block", "reason": msg}
    if end_turn:
        o["continue"] = False
        o["stopReason"] = END_TURN_REASON
    out(o)


# ------------------------------------------------------------------ handlers
def on_failure(tool, st, kind, cmd, ncmd, exit_code, err_text, event_name):
    if exit1_is_ok(ncmd, exit_code):
        log(f"{tool} neutral exit1 cmd={short(cmd, 120)}")
        return
    line = error_line(err_text)
    nerr = (f"exit={exit_code} " if exit_code is not None else "") + norm_error(line)
    k = sig_key(kind, ncmd)
    e = st.data["sigs"].get(k)
    t = now()
    d = st.data
    # The switched phase ends after a long enough time with no failure.
    if d.get("phase") == "switched" and t - d.get("last_fail", t) >= SWITCHED_CLEAR_S:
        d["phase"] = None
        d["switched_fails"] = []
    if e and e.get("err") == nerr:
        e["count"] += 1
    else:
        e = {"count": 1, "err": nerr, "first": t, "denied": 0}
    e.update({"last": t, "cmd": short(cmd, 300), "line": short(line, 300), "kind": kind})
    d["sigs"][k] = e
    d["fails"] = d.get("fails", 0) + 1
    d["last_fail"] = t
    if not d.get("streak_start"):
        d["streak_start"] = t
        d["streak_fails"] = 0
    d["streak_fails"] = d.get("streak_fails", 0) + 1
    log(f"{tool} fail#{e['count']} sig={k} phase={d.get('phase') or 'normal'} exit={exit_code} "
        f"cmd={short(cmd, 120)} err={short(line, 120)}")
    phase = d.get("phase")
    msg, end_turn = None, False
    if phase == "report":
        d.setdefault("switched_fails", []).append([short(cmd, 160), short(line, 160)])
        msg, end_turn = msg_report(d["switched_fails"], True), True
        log(f"{tool} REPORT-AGAIN end-turn")
    elif phase == "switched":
        d.setdefault("switched_fails", []).append([short(cmd, 160), short(line, 160)])
        if len(d["switched_fails"]) >= SWITCHED_FAIL_LIMIT:
            d["phase"] = "report"
            msg = msg_report(d["switched_fails"], False)
            log(f"{tool} REPORT after {len(d['switched_fails'])} failures since switch")
    if msg is None and e["count"] >= SAME_FAIL_LIMIT and phase is None:
        d["phase"] = "switched"
        d["switched_fails"] = []
        msg = msg_switch(e["count"], cmd, line)
        log(f"{tool} SWITCH sig={k}")
    age = t - d["streak_start"]
    if (msg is None and age >= TIME_LIMIT_S and d["streak_fails"] >= TIME_MIN_FAILS):
        end_turn = d.get("phase") == "report"
        d["phase"] = "report"
        d.setdefault("switched_fails", [])
        msg = msg_time(int(age // 60), d["streak_fails"], end_turn)
        log(f"{tool} TIME streak={int(age)}s fails={d['streak_fails']}")
    st.save()
    if msg:
        out_feedback(tool, event_name, msg, end_turn)


def on_success(tool, st, kind, ncmd):
    k = sig_key(kind, ncmd)
    changed = False
    if k in st.data["sigs"]:
        del st.data["sigs"][k]
        changed = True
    if kind == "shell" and st.data.get("streak_start"):
        st.data["streak_start"] = None
        st.data["streak_fails"] = 0
        changed = True
    if changed:
        st.save()


def handle(tool, event, payload):
    sid = str(payload.get("session_id") or "")
    with State(sid) as st:
        if event == "prompt":
            if st.data.get("sigs") or st.data.get("streak_start"):
                log(f"{tool} reset by user message")
            st.clear()
            prune()
            return
        tool_name = payload.get("tool_name") or ""
        kind = tool_kind(tool_name)
        cmd = command_text(payload.get("tool_input"))
        ncmd = norm_command(cmd)
        if event == "pre":
            e = st.data["sigs"].get(sig_key(kind, ncmd))
            if e and e.get("count", 0) >= SAME_FAIL_LIMIT:
                e["denied"] = e.get("denied", 0) + 1
                st.save()
                log(f"{tool} DENY#{e['denied']} cmd={short(cmd, 120)}")
                out_deny(tool, msg_deny(e["count"], cmd, e.get("line", "")),
                         end_turn=e["denied"] >= 2)
            return
        if event == "fail":  # Claude Code PostToolUseFailure
            if payload.get("is_interrupt") is True:
                return
            code, err = claude_error(payload)
            on_failure(tool, st, kind, cmd, ncmd, code, err, "PostToolUseFailure")
            return
        if event == "post":
            if tool == "codex":
                failed, code, text = codex_result(tool_name, payload.get("tool_response"))
                if failed:
                    on_failure(tool, st, kind, cmd, ncmd, code, text, "PostToolUse")
                    return
                if failed is None and kind == "shell":
                    log(f"codex unknown-result cmd={short(cmd, 80)} resp={short(payload.get('tool_response'), 120)}")
                    return
            on_success(tool, st, kind, ncmd)
            return


def debug_dump(tool, event, raw):
    try:
        if not os.path.exists(DEBUG_FLAG):
            return
        os.makedirs(DEBUG_DIR, exist_ok=True)
        files = sorted(os.listdir(DEBUG_DIR))
        if len(files) >= 200:
            return
        name = time.strftime("%Y%m%d-%H%M%S") + f"-{int(now()*1000)%1000:03d}-{tool}-{event}.json"
        with open(os.path.join(DEBUG_DIR, name), "w", encoding="utf-8") as f:
            f.write(raw[:16000])
    except Exception:
        pass


def maintenance(cmd):
    if cmd == "version":
        print("loop-guard " + VERSION)
    elif cmd == "reset":
        n = 0
        if os.path.isdir(STATE_DIR):
            for name in os.listdir(STATE_DIR):
                try:
                    os.remove(os.path.join(STATE_DIR, name))
                    n += 1
                except OSError:
                    pass
        print(f"loop-guard: cleared {n} state files")
    elif cmd == "status":
        if not os.path.isdir(STATE_DIR):
            print("loop-guard: nothing recorded")
            return
        for name in sorted(os.listdir(STATE_DIR)):
            if not name.endswith(".json"):
                continue
            try:
                with open(os.path.join(STATE_DIR, name), encoding="utf-8") as f:
                    d = json.load(f)
            except Exception:
                continue
            print(f"session {name[:-5]}: phase={d.get('phase') or 'normal'}, "
                  f"{len(d.get('sigs', {}))} failing commands")
            for e in d.get("sigs", {}).values():
                print(f"  x{e.get('count')} denied={e.get('denied', 0)} {e.get('cmd')}  -> {e.get('line')}")
    else:
        print(__doc__)


def main(argv):
    if len(argv) >= 2 and argv[1] in ("version", "reset", "status", "help", "--help"):
        maintenance(argv[1])
        return 0
    if len(argv) < 3 or argv[1] not in ("claude", "codex") or argv[2] not in ("pre", "post", "fail", "prompt"):
        return 0
    tool, event = argv[1], argv[2]
    try:
        raw = sys.stdin.buffer.read().decode("utf-8", "replace")
    except Exception:
        return 0
    debug_dump(tool, event, raw)
    try:
        payload = json.loads(raw) if raw.strip() else {}
        if not isinstance(payload, dict):
            return 0
        handle(tool, event, payload)
    except Exception as ex:  # fail open: never block normal work
        log(f"{tool} {event} INTERNAL ERROR {type(ex).__name__}: {ex}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
