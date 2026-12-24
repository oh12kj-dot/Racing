"""List every -SimApp* option the spectator app reads, as docs/simapp-options.md.

    py -I tools/list_simapp_options.py            write the table
    py -I tools/list_simapp_options.py --check    exit 1 if the table is out of date or a description is missing (CI)

The names, kinds and files come from the source. The description column is written by hand in
the table itself: a rerun keeps it, and prints the options that still have none.
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "ue/Source/RaceSpectator"
TABLE = ROOT / "docs/simapp-options.md"
LITERAL = re.compile(r'TEXT\("-?(SimApp\w+)(=?)"\)')
ROW = re.compile(r"^\| `-(SimApp\w+=?)` \| [^|]* \| [^|]* \| (.*?) \|$")
HEAD = """# 観戦アプリの起動オプション（`-SimApp…`）

`py -I tools/list_simapp_options.py` がソースから作る表。名前・種類・場所は書き換えない（次の実行で消える）。
説明の列だけは手で書き、再実行しても残る。種類は、`=` の付くものが値、付かないものが有無だけのスイッチ。
複数のファイルで使うものと毎フレーム使うものは `SimAppOptions.h` が起動時に1回だけ読む。
`-SimAppVenueWalls` は、会場ありが既定になった2026-12-23から受け付けるだけで何もしない（古いショートカットのため）。

| オプション | 種類 | 読む場所 | 説明 |
|---|---|---|---|
"""


def options():
    found = {}
    for path in sorted(SOURCE.iterdir()):
        if path.suffix not in (".cpp", ".h", ".inl"):
            continue
        for name, equals in LITERAL.findall(path.read_text(encoding="utf-8")):
            found.setdefault(name + equals, set()).add(path.name)
    return found


def descriptions():
    if not TABLE.exists():
        return {}
    rows = (ROW.match(line) for line in TABLE.read_text(encoding="utf-8").splitlines())
    return {m[1]: m[2] for m in rows if m}


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    cli.add_argument("--check", action="store_true", help="only compare; do not write")
    args = cli.parse_args()
    found, known = options(), descriptions()
    text = HEAD + "".join(
        f"| `-{name}` | {'値' if name.endswith('=') else 'スイッチ'} | {', '.join(sorted(files))} | {known.get(name, '')} |\n"
        for name, files in sorted(found.items(), key=lambda item: item[0].lower()))
    if args.check:
        same = TABLE.exists() and TABLE.read_text(encoding="utf-8") == text
        missing = sorted(name for name in found if not known.get(name))
        print(f"{TABLE.relative_to(ROOT).as_posix()}: {'up to date' if same else 'out of date'}, "
              f"{len(found)} options, {len(missing)} without a description")
        for name in missing:
            print("  no description: -" + name)
        if not same or missing:
            print("run tools/list_simapp_options.py, then fill in the empty descriptions in the table")
            return 1
        return 0
    TABLE.write_text(text, encoding="utf-8", newline="\n")
    missing = [name for name in found if not known.get(name)]
    gone = sorted(set(known) - set(found))
    print(f"{len(found)} options, {len(missing)} without a description")
    for name in missing:
        print("  no description: -" + name)
    for name in gone:
        print("  no longer read: -" + name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
