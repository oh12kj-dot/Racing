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
check("claude: 2 agent-slim events", all(e in s["hooks"] and "agent_slim.py" in json.dumps(s["hooks"][e])
                                         for e in ("PostToolUse", "PreCompact")))
check("claude: compaction left at the official default", "autoCompactWindow" not in s and s.get("model") == "opus")
cfg = open(os.path.join(home, ".codex", "config.toml")).read()
check("codex: config.toml unchanged", cfg == 'model = "gpt-x"\n\n[features]\nfoo = true\n\n[mcp_servers.a]\ncommand = "a"\n')
hj = os.path.join(home, ".codex", "hooks.json")
check("codex: no agent-slim hooks", not os.path.exists(hj) or "agent_slim.py" not in open(hj).read())
check("codex AGENTS.md: own text kept + rule", "keep me" in open(os.path.join(home, ".codex", "AGENTS.md")).read()
      and "agent-slim:begin" in open(os.path.join(home, ".codex", "AGENTS.md")).read())
s1 = open(os.path.join(home, ".claude", "settings.json")).read()
r = run([inst, "install", "--slim", slim, "--user-home", home], home)
s2 = open(os.path.join(home, ".claude", "settings.json")).read()
check("install twice: no duplicates", s1.count("agent_slim.py") == s2.count("agent_slim.py") == 2)
check("install twice: rule once", open(os.path.join(home, ".claude", "CLAUDE.md")).read().count("agent-slim:begin") == 1)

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
check("uninstall: config.toml untouched", "agent-slim" not in cfg2 and 'model = "gpt-x"' in cfg2 and "[mcp_servers.a]" in cfg2)
check("uninstall: AGENTS.md back", "agent-slim" not in open(os.path.join(home, ".codex", "AGENTS.md")).read()
      and "keep me" in open(os.path.join(home, ".codex", "AGENTS.md")).read())
big = "\n".join(f"   Compiling crate_number_{i} v0.1.0" for i in range(1200)) + "\nwarning: unused import\n" + "\n".join(f"x{i}" for i in range(60))
mid = "\n".join(f"   Compiling c{i}" for i in range(900))   # about 14,000 chars: under the official 30,000
pay = json.dumps({"tool_name": "Bash", "tool_input": {"command": "cargo build"},
                  "tool_response": {"stdout": big, "stderr": "", "interrupted": False, "isImage": False}})
r = run([slim, "claude", "post"], home, pay)
try:
    o = json.loads(r.stdout)["hookSpecificOutput"]["updatedToolOutput"]
    lp = o["stdout"].split("Full output: ", 1)[1].splitlines()[0]
    check("post: over the official limit -> summary + log", len(big) > 30000 and "warning: unused import" in o["stdout"] and "x59" in o["stdout"]
          and len(o["stdout"]) < len(big) / 4 and os.path.exists(lp) and "x59" in open(lp, encoding="utf-8").read())
except Exception as ex:
    check(f"post: long output -> summary + log ({ex})", False)
pay2 = json.dumps({"tool_name": "Bash", "tool_input": {"command": "git diff"}, "tool_response": {"stdout": big, "stderr": ""}})
check("post: file reads untouched", run([slim, "claude", "post"], home, pay2).stdout.strip() == "")
for name, resp in (("under the official limit", {"stdout": mid, "stderr": ""}),
                   ("exit code not 0", {"stdout": big, "stderr": "", "exitCode": 2}),
                   ("interrupted", {"stdout": big, "stderr": "", "interrupted": True}),
                   ("result it cannot read", "Exit code 1\n" + big)):
    pay4 = json.dumps({"tool_name": "Bash", "tool_input": {"command": "cargo build"}, "tool_response": resp})
    check(f"post: {name} -> left as is", run([slim, "claude", "post"], home, pay4).stdout.strip() == "")
pay3 = json.dumps({"tool_name": "Bash", "tool_input": {"command": "cargo build"}, "tool_response": {"stdout": "ok", "stderr": ""}})
check("post: short output untouched", run([slim, "claude", "post"], home, pay3).stdout.strip() == "")
check("precompact prints instructions", "Keep:" in run([slim, "claude", "precompact"], home, "{}").stdout)
print("ALL PASSED" if not fails else f"{fails} FAILED")
sys.exit(1 if fails else 0)
