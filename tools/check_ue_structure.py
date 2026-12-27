"""Keep the UE app from growing back into one big file. Reads ue/Source as text; needs neither UE nor packages.

    py -I tools/check_ue_structure.py            check (CI); exit 1 only for the errors listed below
    py -I tools/check_ue_structure.py --update   lower the recorded sizes to today's; they never go up
    py -I tools/check_ue_structure.py --write    also write docs/optimize/overrides.md
    ... --since REF     what was already so at that commit is a warning: a change answers for its own growth only (CI)

Errors: a file or function that was already too big grew; a second place reads the command line; a check-only
option is read outside the QA parts; a part uses or includes a part of its own layer or above; a part writes the state
of another one; the option table has a mistake. A new big file or function is a warning.

Every rule can be waived with a reason, so that it never stops work: `// structure-allow: <reason>` on the line or
right above it (right above a function; within the first five lines for a file), or, for a whole pull request, the
label `structure-override` and the reason in its text (CI passes it in STRUCTURE_OVERRIDE).

docs/ue-structure.json holds the map of the parts, docs/optimize/structure-baseline.json the recorded sizes and the
exceptions of today. docs/ue-architecture.md explains both.
"""
import argparse
import datetime
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ALLOW = re.compile(r"//\s*structure-allow:\s*(\S.*)")
NOT_A_FUNCTION = re.compile(r"^(?:namespace|class|struct|union|enum|extern|UCLASS|USTRUCT|UENUM|typedef|using)\b")
CONTROL = {"if", "for", "while", "switch", "catch", "return", "sizeof", "decltype", "alignas"}
CHANGE = (r"(?:\[[^\]\n]*\])*(?:\.\w+(?:\[[^\]]*\])?)*\s*(?:=(?!=)|[-+|&*/^]=|\+\+|--)"
          r"|\.(?:Add|Append|Reset|Empty|SetNum\w*|Init|Insert|Remove\w*|Emplace|Reserve|Push|Pop)\(")


def blank(text):
    """The text with comments and the inside of strings replaced by spaces: same length, same lines."""
    def cover(m):
        s = m[0]
        if s[0] in "\"'":
            return s[0] + re.sub(r"[^\n]", " ", s[1:-1]) + s[-1]
        return re.sub(r"[^\n]", " ", s)
    return re.sub(r'//[^\n]*|/\*.*?\*/|R"(\w*)\(.*?\)\1"|"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])\'', cover, text, flags=re.S)


def functions(text):
    """([(name, first line, last line)], readable). Line numbers start at 1. A lexical reading, not a parser."""
    code = re.sub(r"(?m)^[ \t]*#(?:[^\n]*\\\n)*[^\n]*", lambda m: re.sub(r"[^\n]", " ", m[0]), blank(text))
    out, stack, start = [], [], 0
    for m in re.finditer(r"[{};]", code):
        i, c = m.start(), m[0]
        inside = any(kind == "function" for kind, *_ in stack)
        if c == "{":
            head = code[start:i]
            flat = re.sub(r"^\s*(?:template\s*<[^{]*?>\s*)?(?:(?:public|private|protected)\s*:\s*)*", "", head).strip()
            kind, name = "other", ""
            if not inside and flat and not NOT_A_FUNCTION.match(flat) and "(" in flat:
                n = re.search(r"([\w:~]+|operator\s*\S+?)\s*\(", flat)
                before = flat[:n.start()] if n else ""
                if n and n[1] not in CONTROL and "=" not in before:
                    kind, name = "function", re.sub(r"\s+", "", n[1])
            elif not inside and NOT_A_FUNCTION.match(flat):
                kind = "scope"
            first = start + len(head) - len(head.lstrip())
            stack.append((kind, name, code.count("\n", 0, first) + 1))
            start = i + 1
        elif c == "}":
            if not stack:
                return out, False
            kind, name, first = stack.pop()
            if kind == "function":
                out.append((name, first, code.count("\n", 0, i) + 1))
            start = i + 1
        elif not inside:
            start = i + 1
    return out, not stack


class Check:
    def __init__(self, root=ROOT, override=""):
        self.root, self.override = Path(root), " ".join(override.split())[:300]
        self.source = self.root / "ue/Source/RaceSpectator"
        self.map = json.loads((self.root / "docs/ue-structure.json").read_text(encoding="utf-8"))
        self.base_file = self.root / "docs/optimize/structure-baseline.json"
        self.fresh = not self.base_file.exists()  # the first --update records today's state
        self.base = dict(files={}, functions={}, command_line={}, check_options={}) if self.fresh else json.loads(self.base_file.read_text(encoding="utf-8"))
        self.errors, self.warnings, self.waived, self.lower = [], [], [], []
        self.text = {p.name: p.read_text(encoding="utf-8-sig") for p in sorted(self.source.rglob("*"))
                     if p.suffix in (".cpp", ".h", ".inl") and not any(p.match(g) for g in self.map["generated"])}
        self.lines = {f: t.splitlines() for f, t in self.text.items()}

    def reason(self, file, line, whole_file=False):
        """The reason written at a line, in the comment right above it, or at the top of the file."""
        rows = self.lines.get(file, [])
        if whole_file:
            look = rows[:5]
        else:
            look, i = rows[line - 1:line], line - 2
            while i >= 0 and re.match(r"\s*(?://|/\*|\*)", rows[i]):
                look.append(rows[i])
                i -= 1
        return next((m[1].strip() for m in map(ALLOW.search, look) if m), "")

    def fail(self, rule, file, line, what, whole_file=False):
        why = self.reason(file, line, whole_file) or self.override
        if why:
            self.waived.append((rule, file, what, why))
        else:
            self.errors.append((file, line, f"[{rule}] {what}"))

    def forgive(self, before):
        """Errors that the source had before, at least as badly, become warnings."""
        def key(e):
            return e[0], re.sub(r"\d+", "#", e[2])

        def size(e):
            return int((re.search(r"has (\d+) lines", e[2]) or ["", "0"])[1])
        had = {}
        for e in before.errors:
            had.setdefault(key(e), []).append(size(e))
        mine, self.errors = self.errors, []
        for e in sorted(mine, key=size, reverse=True):
            room = had.get(key(e), [])
            if any(n >= size(e) for n in room):
                room.remove(max(room))
                self.warnings.append((e[0], e[1], e[2] + " (it was so before this change)"))
            else:
                self.errors.append(e)

    def sizes(self):
        limit, old, now = self.map["limits"], self.base["files"], {}
        for f, rows in self.lines.items():
            n = len(rows)
            if f in old:
                if n > old[f]:
                    self.fail("size", f, 1, f"{f} has {n} lines, {old[f]} are recorded; put new code into a part of its own", True)
                elif n < old[f]:
                    self.lower.append(f"{f}: {old[f]} -> {n}")
            elif n > limit["file"] and not self.reason(f, 1, True):
                self.warnings.append((f, 1, f"{n} lines; a new file should stay under {limit['file']}"))
            if n > limit["file"]:
                now[f] = min(n, old.get(f, n))
        funcs, was = {}, self.base["functions"]
        for f, t in self.text.items():
            found, readable = functions(t)
            if not readable:
                self.warnings.append((f, 1, "the braces cannot be matched, so its functions were not measured"))
                funcs.update({k: n for k, n in was.items() if k.startswith(f + ":")})
                continue
            seen = {}
            # Functions of one name are told apart by size, the largest first: their order in the file may change.
            for name, first, last in sorted(found, key=lambda x: x[1] - x[2]):
                seen[name] = seen.get(name, 0) + 1
                key = f"{f}:{name}" + (f"#{seen[name]}" if seen[name] > 1 else "")
                n = last - first + 1
                if key in was:
                    if n > was[key]:
                        self.fail("size", f, first, f"{name} has {n} lines, {was[key]} are recorded; split it by task")
                    elif n < was[key]:
                        self.lower.append(f"{key}: {was[key]} -> {n}")
                elif n > limit["function"] and not self.reason(f, first):
                    self.warnings.append((f, first, f"{name} has {n} lines; a new function should stay under {limit['function']}"))
                if n > limit["function"]:
                    funcs[key] = min(n, was.get(key, n))
        for key in was:
            if key not in funcs and not any(x.startswith(key + ": ") for x in self.lower):
                self.lower.append(f"{key}: gone")
        return dict(files=now, functions=funcs)

    def options(self):
        """Who reads the command line, and who reads a check-only option."""
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import list_simapp_options as table
        table.SOURCE, table.ROWS = self.source, self.source / "SimAppOptionTable.inl"
        rows, bad, marked = table.rows()
        for b in bad + table.mistakes(rows, marked):
            self.fail("options", "SimAppOptionTable.inl", 1, b, True)
        group = {r["member"]: r["group"] for r in rows if r["member"]}
        qa, known, now, reads = set(self.map["qa_files"]), self.base["check_options"], {}, {}
        for f, t in self.text.items():
            if f.startswith("SimAppOption"):
                continue
            code = blank(t)
            direct = [code.count("\n", 0, m.start()) + 1 for m in re.finditer(r"\bFCommandLine::|\bFParse::(?:Param|Value|Bool)\b", code)]
            for line in direct:
                if why := self.reason(f, line):
                    self.waived.append(("command line", f, f"line {line}", why))
            direct = [line for line in direct if not self.reason(f, line)]
            if direct:
                reads[f] = len(direct)
            if len(direct) > self.base["command_line"].get(f, 0):
                line = direct[-1]
                self.fail("command line", f, line, f"{f} reads the command line itself; add a row to SimAppOptionTable.inl and read FSimAppOptions::Get()")
            if f in qa:
                continue
            names = set(re.findall(r"^\s*(?:const\s+)?(?:FSimAppOptions|auto)\s*&\s*(\w+)\s*=\s*FSimAppOptions::Get\(\)", code, re.M))
            uses = [(m[1], m.start()) for n in names for m in re.finditer(rf"\b{n}\.(\w+)", code)]
            uses += [(m[1], m.start()) for m in re.finditer(r"FSimAppOptions::Get\(\)\.(\w+)", code)]
            for member, at in uses:
                if group.get(member) == "Check":
                    now.setdefault(f, set()).add(member)
                    if member not in known.get(f, []):
                        self.fail("check option", f, code.count("\n", 0, at) + 1, f"{f} reads {member}, a check-only option; only {', '.join(sorted(qa))} may")
        today = datetime.date.today()
        for r in rows:
            if r["group"] == "Revert" and re.fullmatch(r"\d{4}-\d\d-\d\d", r["since"]):
                age = (today - datetime.date.fromisoformat(r["since"])).days
                if age > self.map["limits"]["revert_days"]:
                    self.warnings.append(("SimAppOptionTable.inl", 1, f"-{r['name']} brings former behaviour back since {r['since']} ({age} days). May it go? {r['until']}"))
        return dict(check_options={f: sorted(v) for f, v in sorted(now.items())}, command_line=reads)

    def parts(self):
        """A part may use the parts of the layers below it, and writes only its own state."""
        parts = {p["name"]: p for p in self.map["parts"]}
        stem = {p["file"]: p for p in self.map["parts"]}
        for p in self.map["parts"]:
            for f in (p["file"] + ".h", p["file"] + ".cpp"):
                if f not in self.text:
                    if f.endswith(".h"):
                        self.fail("parts", "RaceSpectatorGameMode.h", 1, f"docs/ue-structure.json names {f}, which is not there", True)
                    continue
                code = blank(self.text[f])
                for m in re.finditer(r"\bHost\.(\w+)\b", code):
                    q = parts.get(m[1])
                    if not q or q is p:
                        continue
                    line = code.count("\n", 0, m.start()) + 1
                    if q["layer"] >= p["layer"]:
                        self.fail("parts", f, line, f"{p['name']} (layer {p['layer']}) uses {q['name']} (layer {q['layer']}); only lower layers may be used")
                    elif re.match(r"\.\w+(?:" + CHANGE + ")", code[m.end():m.end() + 200]) or re.search(r"(?:\+\+|--)\s*$", code[:m.start()][-6:]):
                        if p["name"] not in q.get("writers", []):
                            self.fail("parts", f, line, f"{p['name']} writes the state of {q['name']}; call a function of {q['name']} instead")
        for f, t in self.text.items():
            me = stem.get(Path(f).stem)
            for m in re.finditer(r'^\s*#\s*include\s*"([^"]+)"', t, re.M):
                target, line = Path(m[1]).name, t.count("\n", 0, m.start()) + 1
                other = stem.get(Path(target).stem) if target.endswith(".h") else None
                if target == "RaceSpectatorGameMode.h":
                    if f in ("RaceSpectatorGameMode.cpp", "RacePart.cpp") or (me and f.endswith(".cpp")) or f in self.map["may_include_game_mode"]:
                        continue
                    self.fail("include", f, line, f"{f} includes the game mode; only the .cpp files of the parts may")
                elif other and other is not me and f != "RaceSpectatorGameMode.h":
                    if me and f.endswith(".cpp") and other["layer"] < me["layer"]:
                        continue
                    self.fail("include", f, line, f"{f} includes {target}, a part it may not know")

    def run(self):
        now = self.sizes()
        now.update(self.options())
        self.parts()
        return now

    def update(self, now):
        """Take over smaller sizes and fewer exceptions. Nothing is ever raised or added."""
        for k in ("files", "functions", "command_line"):
            old = now[k] if self.fresh else self.base[k]
            self.base[k] = {f: min(n, old[f]) for f, n in sorted(now[k].items()) if f in old}
        old = now["check_options"] if self.fresh else self.base["check_options"]
        both = {f: [m for m in v if m in old.get(f, [])] for f, v in now["check_options"].items()}
        self.base["check_options"] = {f: v for f, v in both.items() if v}
        self.base_file.write_text(json.dumps(self.base, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")

    def overrides(self):
        """Every waiver in force, as a page: those found by a rule and those merely written in the source."""
        rows = []
        for f, lines in self.lines.items():
            for i, row in enumerate(lines):
                if m := ALLOW.search(row):
                    code = row[:m.start()].strip() or next((x.strip() for x in lines[i + 1:] if x.strip() and not re.match(r"\s*(?://|/\*|\*)", x)), "")
                    rows.append((f, "`" + code[:70].replace("|", "\\|").replace("`", "'") + "`", m[1].strip().replace("|", "\\|")))
        # Let through once by the label of a pull request: there is no reason in the source, so it stays visible here.
        rows += [(f, what.replace("|", "\\|"), "ソースに理由が無い（PR のラベルで通したもの）") for f, _, what in self.errors]
        rows += [(f, what.replace("|", "\\|"), why) for _, f, what, why in self.waived if why == self.override]
        out = ["# 構造の検査を外している所\n\n`py -I tools/check_ue_structure.py --write` が書く。月に 1 回見直す手順は [../ue-architecture.md](../ue-architecture.md)。\n"]
        if not rows:
            out.append("\n今は無い。\n")
        else:
            out.append("\n| ファイル | 何を | 理由 |\n|---|---|---|\n" + "".join(f"| `{f}` | {w} | {r} |\n" for f, w, r in sorted(set(rows))))
        return "".join(out)


def at_commit(root, ref):
    """The source as it was at a commit, judged by today's rules and records. None when git does not have it."""
    with tempfile.TemporaryDirectory() as d:
        tar = subprocess.run(["git", "-C", str(root), "archive", "--format=tar", ref, "ue/Source/RaceSpectator"], capture_output=True)
        if tar.returncode:
            return None
        with tarfile.open(fileobj=io.BytesIO(tar.stdout)) as t:
            t.extractall(d, filter="data")
        for p in ("docs/ue-structure.json", "docs/optimize/structure-baseline.json"):
            (Path(d) / p).parent.mkdir(parents=True, exist_ok=True)
            if (Path(root) / p).exists():
                (Path(d) / p).write_bytes((Path(root) / p).read_bytes())
        if not (Path(d) / "ue/Source/RaceSpectator/SimAppOptionTable.inl").exists():
            return None  # older than these rules
        before = Check(d)
        before.run()
        return before


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    cli.add_argument("--update", action="store_true")
    cli.add_argument("--write", action="store_true")
    cli.add_argument("--since", default="", metavar="REF")
    args = cli.parse_args()
    check = Check(override=os.environ.get("STRUCTURE_OVERRIDE", ""))
    now = check.run()
    if args.since and check.errors:
        before = at_commit(check.root, args.since)
        if before:
            check.forgive(before)
        else:
            print(f"{args.since} has no such source; every error counts")
    if args.update:
        check.update(now)
        if check.fresh:
            check = Check(override=os.environ.get("STRUCTURE_OVERRIDE", ""))
            check.run()
    page = check.root / "docs/optimize/overrides.md"
    if args.write:
        page.write_text(check.overrides(), encoding="utf-8", newline="\n")
    elif not page.exists() or page.read_text(encoding="utf-8") != check.overrides():
        check.warnings.append((str(page.name), 1, "docs/optimize/overrides.md is out of date: run tools/check_ue_structure.py --write"))
    ci = os.environ.get("GITHUB_ACTIONS") == "true"

    def show(level, file, line, what):
        path = f"ue/Source/RaceSpectator/{file}" if file in check.text else "docs/optimize/" + file
        what = what.replace("\r", " ").replace("\n", " ")
        print(f"::{level} file={path},line={line}::{what}" if ci else f"{level}: {path}:{line}: {what}")
    for e in check.errors:
        show("error", *e)
    for w in check.warnings:
        show("warning", *w)
    for rule, f, what, why in check.waived:
        print(f"waived [{rule}] {f}: {what} -- {why}")
    if check.lower and not args.update:
        head = "::notice::" if ci else ""
        print(f"{head}{len(check.lower)} recorded sizes can go down (tools/check_ue_structure.py --update): " + "; ".join(check.lower[:12]))
    print(f"{len(check.text)} files, {len(check.errors)} errors, {len(check.warnings)} warnings, {len(check.waived)} waived")
    return 1 if check.errors else 0


if __name__ == "__main__":
    sys.exit(main())
