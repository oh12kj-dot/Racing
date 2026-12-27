#!/usr/bin/env python3
"""Do the lines a change touches in ue/Source look as ue/Source/.clang-format would write them?

  py -I tools/check_ue_format.py [--base origin/master] [--diff]

Says so, never fails: exit 0 unless clang-format or git does not run. Only changed lines are looked at,
and tabs or spaces follow the file. clang-format comes from CLANG_FORMAT, the PATH, or Visual Studio.
"""
import argparse
import difflib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = "ue/Source"


def find_clang_format():
    for c in (os.environ.get("CLANG_FORMAT"), shutil.which("clang-format")):
        if c:
            return c
    vs = Path("C:/Program Files/Microsoft Visual Studio")
    found = sorted(vs.glob("*/*/VC/Tools/Llvm/x64/bin/clang-format.exe")) if vs.exists() else []
    return str(found[-1]) if found else None


def changed_lines(diff):
    """{path: [(first, last)]} of the lines a `git diff -U0` adds or changes."""
    out, path = {}, None
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:].strip() if line.startswith("+++ b/") else None
        m = re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line)
        if m and path and path.endswith((".cpp", ".h", ".inl")):
            n = int(m[2]) if m[2] is not None else 1
            if n:
                out.setdefault(path, []).append((int(m[1]), int(m[1]) + n - 1))
    return out


def uses_tabs(text):
    lines = text.split("\n")
    return sum(x.startswith("\t") for x in lines) > sum(x.startswith("    ") for x in lines)


def formatted(exe, path, text, ranges):
    config = (ROOT / SRC / ".clang-format").read_text("utf-8")
    style = ", ".join(x.strip() for x in config.splitlines() if x.strip() and not x.startswith("#"))
    if uses_tabs(text):
        style = style.replace("UseTab: Never", "UseTab: ForContinuationAndIndentation")
    cmd = [exe, "--style={" + style + "}", "--assume-filename=" + str(Path(path).with_suffix(".cpp"))]
    cmd += [f"--lines={a}:{b}" for a, b in ranges]
    r = subprocess.run(cmd, input=text.encode("utf-8"), capture_output=True)
    if r.returncode:
        raise SystemExit(r.stderr.decode("utf-8", "replace"))
    return r.stdout.decode("utf-8").replace("\r\n", "\n")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="origin/master")
    ap.add_argument("--diff", action="store_true", help="print the lines as clang-format would write them")
    o = ap.parse_args()
    exe = find_clang_format()
    if not exe:
        print("clang-format not found: set CLANG_FORMAT", file=sys.stderr)
        return 2
    git = ["git", "-C", str(ROOT), "-c", "core.quotepath=off"]
    base = subprocess.run(git + ["merge-base", o.base, "HEAD"], capture_output=True, text=True)
    if base.returncode:
        print(base.stderr.strip(), file=sys.stderr)
        return 2
    diff = subprocess.run(git + ["diff", "-U0", "--no-color", "--diff-filter=AMR", base.stdout.strip(), "--", SRC],
                          capture_output=True).stdout.decode("utf-8", "replace")
    total = 0
    for path, ranges in sorted(changed_lines(diff).items()):
        text = (ROOT / path).read_text("utf-8-sig").replace("\r\n", "\n")
        want = formatted(exe, path, text, ranges)
        if want == text:
            continue
        a, b = text.split("\n"), want.split("\n")

        ops = [x for x in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes() if x[0] != "equal"]
        n = sum(max(i2 - i1, j2 - j1) for _, i1, i2, j1, j2 in ops)
        total += n
        gh = os.environ.get("GITHUB_ACTIONS")
        print(f"::warning file={path},line={ops[0][1] + 1}::{n} changed lines differ from ue/Source/.clang-format"
              if gh else f"{path}:{ops[0][1] + 1}: {n} changed lines differ")
        if o.diff:
            for _, i1, i2, j1, j2 in ops:
                print("\n".join(["-" + x for x in a[i1:i2]] + ["+" + x for x in b[j1:j2]]))
    print(f"format: {total} changed lines differ from ue/Source/.clang-format (a note, not a failure)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
