"""Write docs/simapp-options.md from the option table of the spectator app, and check the table.

    py -I tools/list_simapp_options.py            write the page
    py -I tools/list_simapp_options.py --check    exit 1 if the page is out of date or the table has a mistake (CI)

ue/Source/RaceSpectator/SimAppOptionTable.inl is the only place that names the options: every column of the
page comes from it. RaceAudio.* still reads its own options, so those are compared with its source here.
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "ue/Source/RaceSpectator"
ROWS = SOURCE / "SimAppOptionTable.inl"
PAGE = ROOT / "docs/simapp-options.md"
TEXT = r'"((?:[^"\\]|\\.)*)"'
ROW = re.compile(rf'^SIMAPP_(SWITCH|VALUE|LINE|AUDIO|ENGINE)\((?:(\w+), )?(?:(\w+), )?{TEXT}, (\w+), (?:{TEXT}, )??{TEXT}, {TEXT}, {TEXT}\)$')
PANEL = re.compile(r"^SIMAPP_PANEL_(SWITCH|FEATURE|NUMBER)\((\w+),")
CLASSES = {"Product": "製品の設定", "Off": "機能を切る（既定は入）", "Revert": "前の動きに戻す", "Check": "検証・計測・撮影", "Other": "そのほか"}
HEAD = """# 観戦アプリの起動オプション（`-SimApp…`）

`py -I tools/list_simapp_options.py` が `ue/Source/RaceSpectator/SimAppOptionTable.inl` から作る。**この文書は手で直さない**（表の行を直して作り直す）。
名前の終わりに `=` が付くものは値、付かないものは有無だけのスイッチ。コマンドラインは起動時に 1 回だけ読む。
「画面」の列に印のあるものは設定画面（F8）にも出る。両方あるときはコマンドラインが勝つ。
`-SimAppVenueWalls` は、会場ありが既定になった 2026-12-23 から受け付けるだけで何もしない（古いショートカットのため）。
"""


def rows():
    out, bad = [], []
    text = ROWS.read_text(encoding="utf-8")
    body = text[text.index("// ---- Settings of the product"):]
    marked = {m[2] for m in map(PANEL.match, body.splitlines()) if m}
    for line in body.splitlines():
        m = ROW.match(line)
        if m:
            kind, member, _, name, group, default, since, until, what = m.groups()
            out.append(dict(kind=kind, member=member, name=name, group=group, default=default or "", since=since, until=until,
                            what=what.replace('\\"', '"').replace("\\\\", "\\"), marked=member in marked))
        elif line.startswith("SIMAPP_") and not line.startswith("SIMAPP_PANEL_"):
            bad.append(f"cannot read this row: {line[:90]}")
    return out, bad, marked


def mistakes(table, marked):
    bad = []
    names = [r["name"].lower() for r in table]
    locked = {"bNoHud", "Garage"}
    for f in SOURCE.glob("*.cpp"):
        for m in re.finditer(r"bool bAutomation =(.*?);", f.read_text(encoding="utf-8"), re.S):
            locked |= set(re.findall(r"Get\(\)\.(\w+)", m[1]))
    for r in table:
        if names.count(r["name"].lower()) > 1:
            bad.append(f"-{r['name']} is listed twice")
        if r["group"] not in CLASSES:
            bad.append(f"-{r['name']}: unknown class {r['group']}")
        if not r["what"] or not re.fullmatch(r"\d{4}-\d\d-\d\d", r["since"]):
            bad.append(f"-{r['name']}: needs a description and the date it was added")
        if r["group"] == "Revert" and not r["until"]:
            bad.append(f"-{r['name']}: a Revert switch must say when it may go")
        if r["kind"] != "ENGINE" and not r["name"].startswith("SimApp"):
            bad.append(f"-{r['name']}: app options start with SimApp")
        if r["kind"] in ("VALUE", "LINE") and not r["name"].endswith("="):
            bad.append(f"-{r['name']}: a value option ends with =")
        if r["kind"] in ("VALUE", "LINE") and not r["default"]:
            bad.append(f"-{r['name']}: needs its default value")
        if r["marked"] and r["group"] != "Product":
            bad.append(f"-{r['name']}: only a Product option may be put on the settings screen")
        if r["marked"] and r["member"] in locked:
            bad.append(f"-{r['name']}: saved, it would skip the start menu or the HUD, so the settings could not be opened again")
    for member in marked - {r["member"] for r in table}:
        bad.append(f"settings screen row for {member}, which is not in the table")
    audio = set()
    for f in SOURCE.glob("RaceAudio.*"):
        audio |= {a + b for a, b in re.findall(r'TEXT\("-?(SimApp\w+)(=?)"\)', f.read_text(encoding="utf-8"))}
    listed = {r["name"] for r in table}
    for n in sorted(audio - listed):
        bad.append(f"RaceAudio reads -{n}, which has no row (add a SIMAPP_AUDIO row)")
    for n in sorted({r["name"] for r in table if r["kind"] == "AUDIO"} - audio):
        bad.append(f"-{n} has a SIMAPP_AUDIO row, but RaceAudio does not read it")
    return bad


def page(table):
    out = [HEAD]
    for group, title in CLASSES.items():
        part = sorted((r for r in table if r["group"] == group), key=lambda r: r["name"].lower())
        until = group == "Revert"
        out.append(f"\n## {title}（{len(part)}）\n\n| オプション | 既定 | 入れた日 | {'消してよい条件 | ' if until else ''}画面 | 説明 |\n|---|---|---|{'---|' if until else ''}---|---|\n")
        for r in part:
            note = "（RaceAudio が読む）" if r["kind"] == "AUDIO" else "（エンジンのオプション）" if r["kind"] == "ENGINE" else ""
            out.append(f"| `-{r['name']}` | {r['default'] if r['kind'] != 'SWITCH' else '切'} | {r['since']} | {r['until'] + ' | ' if until else ''}{'●' if r['marked'] else ''} | {r['what']}{note} |\n")
    return "".join(out)


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    cli.add_argument("--check", action="store_true", help="only compare; do not write")
    args = cli.parse_args()
    table, bad, marked = rows()
    bad += mistakes(table, marked)
    text = page(table)
    if args.check:
        if not PAGE.exists() or PAGE.read_text(encoding="utf-8") != text:
            bad.append("docs/simapp-options.md is out of date: run tools/list_simapp_options.py")
    else:
        PAGE.write_text(text, encoding="utf-8", newline="\n")
    print(f"{len(table)} options, {len(marked)} on the settings screen, {len(bad)} mistakes")
    for b in bad:
        print("  " + b)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
