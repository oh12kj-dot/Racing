#!/usr/bin/env python3
"""install_slim.py - agent-slim for Claude Code (two hooks) and Codex (one AGENTS.md rule), user-wide.

    python install_slim.py install   [--python EXE] [--slim PATH] [--user-home DIR]
    python install_slim.py uninstall [--user-home DIR]
    python install_slim.py check     [--user-home DIR]

Every file is backed up first (<file>.agentslim-bak-YYYYMMDD-HHMMSS). Only agent-slim's own
entries are touched; loop-guard's and everything else stay. Compaction settings are left at
the official defaults. Running install again replaces agent-slim's entries, never duplicates them.
"""
import argparse
import json
import os
import re
import shutil
import sys
import time

MARK = "agent_slim.py"
MD_BEGIN = "<!-- agent-slim:begin -->"
MD_END = "<!-- agent-slim:end -->"
TOML_BEGIN = "# >>> agent-slim (managed by install_slim.py, do not edit) >>>"
TOML_END = "# <<< agent-slim <<<"
TIMEOUT_S = 20

RULE_CLAUDE = MD_BEGIN + """
## Saving tokens (agent-slim)
- A hook on this PC (agent-slim) shortens the output of a successful Bash/PowerShell command only when it is longer than Claude Code's own inline limit (30,000 characters by default): the whole output is kept in a log file, and you get the first lines, every warning/error/result line and the last lines, with the log path. Failed commands reach you exactly as Claude Code passes them. When you need more, search that log for the error or file name and read only those lines; do not read the whole log and do not run the command again just to see its output. Add the comment `# full-output` to a command only when you truly need all of it inline.
- Read big files in parts (offset/limit or a search) and do not read again a file you already read in this session unless it changed.
- When a prompt is split into stage files (a stages/README.md), follow its README: read the shared rules and the current stage only, and after a summary read those again instead of the whole prompt.
""" + MD_END + "\n"

RULE_CODEX = MD_BEGIN + """
## Saving tokens (agent-slim)
- Codex cuts long command output, and the cut part is lost. For a build, test or script run that may print more than about 200 lines, send the whole output to a log file under the work folder's target\\ (for example `cargo test 2>&1 | Out-File -Encoding utf8 target\\logs\\test-1.log`) and then show only the error/result lines and the last 40 lines (`Select-String -Path <log> -Pattern 'error|FAILED|panicked|test result' | Select-Object -First 40` and `Get-Content <log> -Tail 40`). When you need more, search that log; do not run the command again just to see its output.
- Read big files in parts (a range of lines or a search) and do not read again a file you already read in this session unless it changed.
- When a prompt is split into stage files (a stages/README.md), follow its README: read the shared rules and the current stage only, and after a summary read those again instead of the whole prompt.
""" + MD_END + "\n"

CLAUDE_EVENTS = [("PostToolUse", "Bash|PowerShell", "post"), ("PreCompact", None, "precompact")]


def stamp():
    return time.strftime("%Y%m%d-%H%M%S")


def backup(path, done):
    if os.path.exists(path) and path not in done:
        b = f"{path}.agentslim-bak-{stamp()}"
        shutil.copy2(path, b)
        done[path] = b
        print(f"  backup: {b}")


def write_text(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".agentslim-tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    os.replace(tmp, path)


def read_text(path):
    if not os.path.exists(path):
        return ""
    with open(path, encoding="utf-8-sig") as f:
        return f.read()


def read_json(path):
    t = read_text(path)
    if not t.strip():
        return {}
    data = json.loads(t)  # raises on broken JSON -> stop before changing anything
    if not isinstance(data, dict):
        raise ValueError(f"{path} is not a JSON object")
    return data


def short_dir_path(path):
    if os.name != "nt" or " " not in path:
        return path
    try:
        import ctypes
        d, name = os.path.split(path)
        buf = ctypes.create_unicode_buffer(1024)
        if ctypes.windll.kernel32.GetShortPathNameW(d, buf, 1024):
            return os.path.join(buf.value, name)
    except Exception:
        pass
    return path


def q(path):
    p = short_dir_path(path)
    return f'"{p}"' if " " in p else p


def is_ours(h):
    if not isinstance(h, dict):
        return False
    blob = str(h.get("command", "")) + " " + str(h.get("commandWindows", "")) + " " + \
        " ".join(str(a) for a in h.get("args", []) or [])
    return MARK in blob


def strip_ours(hooks_obj):
    removed = 0
    for event in list(hooks_obj.keys()):
        groups = hooks_obj.get(event)
        if not isinstance(groups, list):
            continue
        new = []
        for g in groups:
            if isinstance(g, dict) and isinstance(g.get("hooks"), list):
                kept = [h for h in g["hooks"] if not is_ours(h)]
                removed += len(g["hooks"]) - len(kept)
                if kept:
                    g = dict(g)
                    g["hooks"] = kept
                    new.append(g)
            else:
                new.append(g)
        if new:
            hooks_obj[event] = new
        else:
            del hooks_obj[event]
    return removed


def add_groups(hooks_obj, events, make):
    for event, matcher, arg in events:
        g = {"hooks": [make(event, arg)]}
        if matcher is not None:
            g = {"matcher": matcher, "hooks": [make(event, arg)]}
        hooks_obj.setdefault(event, []).append(g)


def remove_block(text, begin, end):
    if begin not in text:
        return text
    o = re.sub(r"\n*" + re.escape(begin) + r".*?" + re.escape(end) + r"\n?", "\n", text, flags=re.S)
    return o.strip("\n") + "\n" if o.strip() else ""


def put_md(path, rule, done):
    t = remove_block(read_text(path), MD_BEGIN, MD_END)
    backup(path, done)
    sep = "" if not t or t.endswith("\n\n") else ("\n" if t.endswith("\n") else "\n\n")
    write_text(path, t + sep + rule)
    print(f"  rule added: {path}")


def toml_ok(text):
    try:
        import tomllib
    except ImportError:
        return True
    try:
        tomllib.loads(text)
        return True
    except Exception as ex:
        print(f"  config.toml would be invalid: {ex}")
        return False



def paths(home):
    cd = os.path.join(home, ".claude")
    xd = os.environ.get("CODEX_HOME") or os.path.join(home, ".codex")
    sd = os.path.join(home, ".agent-slim")
    return {"claude_settings": os.path.join(cd, "settings.json"), "claude_md": os.path.join(cd, "CLAUDE.md"),
            "codex_hooks": os.path.join(xd, "hooks.json"), "codex_config": os.path.join(xd, "config.toml"),
            "codex_agents": os.path.join(xd, "AGENTS.md"), "record": os.path.join(sd, "installed.json")}


def install(a):
    P = paths(a.user_home)
    py, slim = os.path.abspath(a.python), os.path.abspath(a.slim)
    if not os.path.exists(slim):
        sys.exit(f"agent_slim.py not found: {slim}")
    settings = read_json(P["claude_settings"])   # read everything first: stop if anything is broken
    codex_hooks = read_json(P["codex_hooks"])
    record = read_json(P["record"])
    done = {}

    print("Claude Code:")
    h = settings.get("hooks") or {}
    if not isinstance(h, dict):
        sys.exit("settings.json 'hooks' is not an object; nothing changed")
    n = strip_ours(h)
    add_groups(h, CLAUDE_EVENTS, lambda ev, arg: {"type": "command", "command": py,
                                                  "args": [slim, "claude", arg], "timeout": TIMEOUT_S})
    settings["hooks"] = h
    backup(P["claude_settings"], done)
    write_text(P["claude_settings"], json.dumps(settings, indent=2, ensure_ascii=False) + "\n")
    print(f"  hooks written: {P['claude_settings']} (replaced {n} old agent-slim handlers)")
    put_md(P["claude_md"], RULE_CLAUDE, done)

    print("Codex (no hooks, one rule in AGENTS.md):")
    ch = codex_hooks.get("hooks")
    if isinstance(ch, dict) and strip_ours(ch):   # entries of an earlier agent-slim draft
        backup(P["codex_hooks"], done)
        codex_hooks["hooks"] = ch
        write_text(P["codex_hooks"], json.dumps(codex_hooks, indent=2, ensure_ascii=False) + "\n")
        print(f"  removed old agent-slim hooks: {P['codex_hooks']}")
    t = read_text(P["codex_config"])
    if TOML_BEGIN in t:
        backup(P["codex_config"], done)
        write_text(P["codex_config"], remove_block(t, TOML_BEGIN, TOML_END))
        print(f"  removed old agent-slim block: {P['codex_config']}")
    put_md(P["codex_agents"], RULE_CODEX, done)

    record["installed_at"] = stamp()
    write_text(P["record"], json.dumps(record, indent=1) + "\n")
    print("Done.")


def uninstall(a):
    P = paths(a.user_home)
    done = {}
    record = {}
    try:
        record = read_json(P["record"])
    except Exception:
        pass
    p = P["claude_settings"]
    if os.path.exists(p):
        s = read_json(p)
        changed = False
        h = s.get("hooks")
        if isinstance(h, dict) and strip_ours(h):
            changed = True
            if h:
                s["hooks"] = h
            else:
                s.pop("hooks", None)
        w = record.get("claude_autoCompactWindow")
        if w is not None and s.get("autoCompactWindow") == w:
            s.pop("autoCompactWindow")
            changed = True
        if changed:
            backup(p, done)
            write_text(p, json.dumps(s, indent=2, ensure_ascii=False) + "\n")
            print(f"  removed agent-slim from {p}")
    p = P["codex_hooks"]
    if os.path.exists(p):
        d = read_json(p)
        ch = d.get("hooks")
        if isinstance(ch, dict) and strip_ours(ch):
            backup(p, done)
            d["hooks"] = ch
            write_text(p, json.dumps(d, indent=2, ensure_ascii=False) + "\n")
            print(f"  removed agent-slim hooks: {p}")
    for k, b, e in (("codex_config", TOML_BEGIN, TOML_END), ("claude_md", MD_BEGIN, MD_END),
                    ("codex_agents", MD_BEGIN, MD_END)):
        p = P[k]
        t = read_text(p)
        if b in t:
            backup(p, done)
            write_text(p, remove_block(t, b, e))
            print(f"  removed agent-slim block: {p}")
    if os.path.exists(P["record"]):
        os.remove(P["record"])
    print("Uninstalled. ~/.agent-slim (the program, logs and saved prompts) is left in place; delete it by hand if wanted.")


def check(a):
    P = paths(a.user_home)
    ok = True
    for k, p in P.items():
        if k == "record":
            continue
        info = ""
        if os.path.exists(p) and p.endswith(".json"):
            try:
                d = read_json(p)
                hk = d.get("hooks") or {}
                info = " agent-slim events: " + ",".join(
                    e for e, gs in hk.items() if isinstance(gs, list)
                    and any(is_ours(h) for g in gs if isinstance(g, dict) for h in g.get("hooks", [])))
            except Exception as ex:
                info, ok = f" INVALID JSON: {ex}", False
        elif os.path.exists(p):
            t = read_text(p)
            info = " agent-slim block: " + ("yes" if (MD_BEGIN in t or TOML_BEGIN in t) else "no")
            if k == "codex_config" and not toml_ok(t):
                ok = False
        print(f"{k}: {p} {'(exists)' if os.path.exists(p) else '(missing)'}{info}")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("action", choices=["install", "uninstall", "check"])
    ap.add_argument("--python", default=sys.executable)
    ap.add_argument("--slim", default=os.path.join(os.path.expanduser("~"), ".agent-slim", "agent_slim.py"))
    ap.add_argument("--user-home", default=os.path.expanduser("~"))
    a = ap.parse_args()
    if a.action == "install":
        install(a)
    elif a.action == "uninstall":
        uninstall(a)
    else:
        sys.exit(check(a))


if __name__ == "__main__":
    main()
