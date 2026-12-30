#!/usr/bin/env python3
"""Short tests for agent-slim (seconds). python test_agent_slim.py [folder with the .py files] [loop-guard folder]"""
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(__file__))
LG = sys.argv[2] if len(sys.argv) > 2 else None
PY = sys.executable
fails = 0


def check(name, cond):
    global fails
    print(("PASS " if cond else "FAIL ") + name)
    fails += 0 if cond else 1


def run(args, home, stdin=None):
    env = dict(os.environ, HOME=home, USERPROFILE=home)
    env.pop("CODEX_HOME", None)
    r = subprocess.run([PY] + args, input=stdin, capture_output=True, text=True, env=env, encoding="utf-8")
    return r


home = tempfile.mkdtemp()
slim = os.path.join(HERE, "agent_slim.py")
inst = os.path.join(HERE, "install_slim.py")
check("selftest", run([slim, "selftest"], home).returncode == 0)

os.makedirs(os.path.join(home, ".claude"))
os.makedirs(os.path.join(home, ".codex"))
with open(os.path.join(home, ".claude", "settings.json"), "w") as f:
    json.dump({"model": "opus", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "other.exe"}]}]}}, f)
with open(os.path.join(home, ".codex", "config.toml"), "w") as f:
    f.write('model = "gpt-x"\n\n[features]\nfoo = true\n\n[mcp_servers.a]\ncommand = "a"\n')
with open(os.path.join(home, ".codex", "AGENTS.md"), "w") as f:
    f.write("# mine\nkeep me\n")

if LG:
    r = run([os.path.join(LG, "install_hooks.py"), "install", "--guard", os.path.join(LG, "loop_guard.py"),
             "--user-home", home], home)
    check("loop-guard installed first", r.returncode == 0)

r = run([inst, "install", "--slim", slim, "--user-home", home], home)
check("install runs", r.returncode == 0)
s = json.load(open(os.path.join(home, ".claude", "settings.json")))
check("claude: other hook kept", any("other.exe" in json.dumps(g) for g in s["hooks"]["Stop"]))
check("claude: 4 agent-slim events", all(e in s["hooks"] and "agent_slim.py" in json.dumps(s["hooks"][e])
                                         for e in ("UserPromptSubmit", "PostToolUse", "PreCompact", "SessionStart")))
check("claude: autoCompactWindow set", s.get("autoCompactWindow") == 200000 and s.get("model") == "opus")
cfg = open(os.path.join(home, ".codex", "config.toml")).read()
try:
    import tomllib
    t = tomllib.loads(cfg)
    check("codex: toml valid, key at top level", t["model_auto_compact_token_limit"] == 160000
          and "tool_output_token_limit" not in t and t["model"] == "gpt-x" and "foo" in t["features"])
except ImportError:
    check("codex: toml block at top", cfg.startswith("# >>> agent-slim"))
x = json.load(open(os.path.join(home, ".codex", "hooks.json")))
check("codex: 3 agent-slim events", all("agent_slim.py" in json.dumps(x["hooks"][e])
                                        for e in ("UserPromptSubmit", "PreToolUse", "SessionStart")))
check("codex AGENTS.md: own text kept + rule", "keep me" in open(os.path.join(home, ".codex", "AGENTS.md")).read()
      and "agent-slim:begin" in open(os.path.join(home, ".codex", "AGENTS.md")).read())

r = run([inst, "install", "--slim", slim, "--user-home", home], home)
x2 = json.load(open(os.path.join(home, ".codex", "hooks.json")))
check("install twice: no duplicates", json.dumps(x2).count("agent_slim.py") == json.dumps(x).count("agent_slim.py"))
check("install twice: toml block once", open(os.path.join(home, ".codex", "config.toml")).read().count("# >>> agent-slim") == 1)

if LG:
    r = run([os.path.join(LG, "install_hooks.py"), "install", "--guard", os.path.join(LG, "loop_guard.py"),
             "--user-home", home], home)
    s = json.load(open(os.path.join(home, ".claude", "settings.json")))
    check("loop-guard reinstall keeps agent-slim", "agent_slim.py" in json.dumps(s) and "loop_guard.py" in json.dumps(s))

r = run([inst, "uninstall", "--user-home", home], home)
s = json.load(open(os.path.join(home, ".claude", "settings.json")))
check("uninstall: agent-slim gone", "agent_slim.py" not in json.dumps(s) and "autoCompactWindow" not in s)
check("uninstall: other hook kept", "other.exe" in json.dumps(s) and (not LG or "loop_guard.py" in json.dumps(s)))
cfg2 = open(os.path.join(home, ".codex", "config.toml")).read()
check("uninstall: config.toml back", "agent-slim" not in cfg2 and 'model = "gpt-x"' in cfg2 and "[mcp_servers.a]" in cfg2)
check("uninstall: AGENTS.md back", "agent-slim" not in open(os.path.join(home, ".codex", "AGENTS.md")).read()
      and "keep me" in open(os.path.join(home, ".codex", "AGENTS.md")).read())
print("ALL PASSED" if not fails else f"{fails} FAILED")
sys.exit(1 if fails else 0)
