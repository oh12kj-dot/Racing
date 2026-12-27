"""One session at a time changes the shared assets (docs/worktrees.md).
  py -I tools/worktree/content_lock.py take "why"     before changing assets, by script or by hand in the editor
  py -I tools/worktree/content_lock.py release        when done
  py -I tools/worktree/content_lock.py status
The mark is build/locks/content.lock of the main checkout. Scripts that write assets call require(path): it stops them when
the path lies in a shared folder and this work folder does not hold the mark. A private copy needs no mark.
Nobody's mark is ever removed here but one's own: an old one is reported, and its session or KJ decides.
"""
import datetime
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parents[2]
OLD_HOURS = 12


def main_checkout(start=HERE):
    """The checkout that owns .git, also when start is a linked worktree of it."""
    dot = start / ".git"
    if dot.is_file():  # "gitdir: <main>/.git/worktrees/<name>"
        admin = Path(dot.read_text("utf-8").split(":", 1)[1].strip())
        if admin.parent.name == "worktrees" and admin.parent.parent.name == ".git":
            return admin.parent.parent.parent.resolve()
    return start


def lock_file(here=HERE):
    return main_checkout(here) / "build/locks/content.lock"


def holder(here=HERE):
    """The mark as a dict, or None when nobody holds it."""
    f = lock_file(here)
    try:
        return json.loads(f.read_text("utf-8"))
    except FileNotFoundError:
        return None
    except (OSError, ValueError):
        return {"worktree": "?", "since": "?", "why": f"unreadable: {f}"}


def is_mine(h, here=HERE):
    return bool(h) and os.path.normcase(h.get("worktree", "")) == os.path.normcase(str(here))


def take(why, here=HERE):
    f = lock_file(here)
    f.parent.mkdir(parents=True, exist_ok=True)
    mark = dict(worktree=str(here), branch=branch(here), since=datetime.datetime.now().isoformat(timespec="seconds"), why=why)
    try:
        with open(f, "x", encoding="utf-8") as out:  # "x": of two sessions at once, only one succeeds
            json.dump(mark, out, ensure_ascii=False, indent=1)
    except FileExistsError:
        return is_mine(holder(here), here)
    return True


def release(here=HERE):
    if not is_mine(holder(here), here):
        return False
    lock_file(here).unlink()
    return True


def shared(path, here=HERE):
    """Whether a path is, or lies behind a junction to, one of the shared folders."""
    real = os.path.normcase(os.path.realpath(path))
    main = main_checkout(here)
    return any(real == r or real.startswith(r + os.sep) for r in
               (os.path.normcase(os.path.realpath(main / p)) for p in ("build/shared", "build/race-speech-generated")))


def require(path=None, here=HERE):
    """Stops the program when it is about to change shared assets without the mark.
    Without a path: for the scripts of tools/ue_python, whose target is ue/Content. Outside UE they only get imported."""
    if path is None:
        if "unreal" not in sys.modules:  # UE adds its module without a spec, so find_spec would raise there
            return
        path = here / "ue/Content"
    if not shared(path, here) or is_mine(holder(here), here):
        return
    h = holder(here)
    who = f"held by {h['worktree']} since {h['since']}: {h['why']}" if h else "held by nobody"
    raise SystemExit(f"{path} is shared by all work folders, and the mark for changing it is {who}.\n"
                     f'Take it first: py -I tools/worktree/content_lock.py take "why" (docs/worktrees.md)')


def branch(here):
    return subprocess.run(["git", "-C", str(here), "rev-parse", "--abbrev-ref", "HEAD"], capture_output=True, text=True, check=False).stdout.strip()


def alive(folder):
    """How many processes run a program from this folder or name it on their command line; None when that cannot be told.
    A shell that merely stands in the folder is not seen (clean_workspaces.py finds that by renaming)."""
    if sys.platform != "win32":
        return None
    r = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command",
                        "@(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and "
                        "(($_.ExecutablePath + '|' + $_.CommandLine + '\\').Replace('/','\\').ToLower() -replace '[\"'']', '').Contains($env:LOCK_FOLDER) }).Count"],
                       capture_output=True, text=True, check=False, env={**os.environ, "LOCK_FOLDER": str(folder).replace("/", "\\").lower() + "\\"})
    return int(r.stdout) if r.stdout.strip().isdigit() else None


def status(here=HERE):
    h = holder(here)
    if not h:
        return "nobody holds the mark"
    text = f"{'this work folder' if is_mine(h, here) else h['worktree']} ({h.get('branch', '?')}) since {h['since']}: {h['why']}"
    try:
        hours = (datetime.datetime.now() - datetime.datetime.fromisoformat(h["since"])).total_seconds() / 3600
    except ValueError:
        return text
    if hours > OLD_HOURS:
        n = alive(h["worktree"])
        text += f"\nOLD: {hours:.0f} hours, {'unknown' if n is None else n} processes of that folder. Ask its session or KJ before removing {lock_file(here)}"
    return text


def main(a):
    if a[:1] == ["take"] and len(a) == 2:
        ok = take(a[1])
    elif a == ["release"]:
        ok = release()
    elif a == ["status"]:
        ok = True
    else:
        print(__doc__)
        return 2
    print(status() if ok or a[0] == "take" else "not held by this work folder: " + status())
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
