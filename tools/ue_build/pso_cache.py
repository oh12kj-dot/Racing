"""The list of shader pipeline states (PSOs) the package compiles at its start, so that the first race does not stop to compile them.
  py tools/ue_build/pso_cache.py keys OUT                 keep the stable shader keys of the last cook (ue/Saved) next to the recording
  py tools/ue_build/pso_cache.py record PKG OUT [--only S1,menu]   run every scene once with -logPSO (PKG: Development package of that cook)
  py tools/ue_build/pso_cache.py build OUT                recordings + keys -> ue/Build/Windows/PipelineCaches/RaceSpectator_PCD3D_SM6.spc
Then package again: the cook turns the .spc into Content/PipelineCaches/Windows/*.stable.upipelinecache.
Make it again after a change of materials, shaders or effects. An old list does no harm: entries of shaders that no longer exist
are left out by the cook, and a state that is not in the list is compiled when it is first drawn, as without a list.
"""
import argparse
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ENGINE = Path(r"C:\Program Files\Epic Games\UE_5.8")
KEYS = REPO / "ue/Saved/Cooked/Windows/RaceSpectator/Metadata/PipelineCaches"
SPC = REPO / "ue/Build/Windows/PipelineCaches/RaceSpectator_PCD3D_SM6.spc"
SEED = "1812594824"
WINDOW = ["-windowed", "-ResX=1920", "-ResY=1080", "-ForceRes", "-NoVSync", "-NoSplash", "-unattended", "-RenderOffscreen"]
RACE = [f"-SimAppSeed={SEED}", "-SimAppVenueWalls", "-SimAppAudioSilentDeviceCheck"]
PIP = "waitplay:3;key:P;"
COCKPIT = "waitplay:6;select:5;key:I;waitplay:20;key:I;"
SCENES = {
    "S1": (RACE + ["-SimAppPip", "-SimAppEnableInstantReplay"], PIP + "waitplay:60;quit"),
    "S2": (RACE + ["-SimAppPip", "-SimAppRoad"], PIP + "waitplay:45;quit"),
    "S3": (RACE + ["-SimAppPip", "-SimAppFormula"], PIP + "waitplay:45;quit"),
    "S4": (RACE + ["-SimAppPip", "-SimAppLightRain"], PIP + "waitplay:60;quit"),
    "S5": (RACE + ["-SimAppPip"], PIP + COCKPIT + "waitplay:20;quit"),
    "S5road": (RACE + ["-SimAppRoad"], COCKPIT + "waitplay:5;quit"),
    "S5formula": (RACE + ["-SimAppFormula"], COCKPIT + "waitplay:5;quit"),
    "S5rain": (RACE + ["-SimAppLightRain"], COCKPIT + "waitplay:5;quit"),
    "menu": (["-SimAppAudioSilentDeviceCheck"], "wait:12;quit"),
    "garage_gt3": (["-SimAppGarage=gt3"], "wait:12;quit"),
    "garage_road": (["-SimAppGarage=road"], "wait:12;quit"),
    "garage_formula": (["-SimAppGarage=formula"], "wait:12;quit"),
}


def record(pkg, out, only):
    exe = next(pkg.glob("RaceSpectator/Binaries/Win64/RaceSpectator*.exe"))
    for name in only or SCENES:
        args, script = SCENES[name]
        d = out / name
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
        r = subprocess.run([str(exe), "RaceSpectator", f"-UserDir={d / 'user'}", "-logPSO", *WINDOW, *args, f"-abslog={d / 'run.log'}",
                            f"-SimAppScript={script}"], cwd=exe.parent, timeout=1200)
        got = list(d.rglob("*.rec.upipelinecache"))
        print(name, "exit", r.returncode, "recordings", len(got), sum(f.stat().st_size for f in got), "bytes", flush=True)
        if r.returncode or not got:
            return 8
    return 0


def keys(out):
    got = sorted(KEYS.glob("*PCD3D_SM6*.shk"))
    if not got:
        print(f"no .shk in {KEYS}: [DevOptions.Shaders] NeedsShaderStableKeys=true in DefaultEngine.ini, then package")
        return 2
    d = out / "keys"
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    for f in got:
        shutil.copy2(f, d / f.name)
        print(f.name, f.stat().st_size)
    return 0


def build(out):
    rec, shk = sorted(out.rglob("*.rec.upipelinecache")), sorted((out / "keys").glob("*.shk"))
    if not rec or not shk:
        print("needs the recordings and the keys first")
        return 2
    new = out / "new" / SPC.name
    new.parent.mkdir(exist_ok=True)
    new.unlink(missing_ok=True)
    r = subprocess.run([str(ENGINE / "Engine/Binaries/Win64/UnrealEditor-Cmd.exe"), str(REPO / "ue/RaceSpectator.uproject"), "-run=ShaderPipelineCacheTools",
                        "expand", *map(str, rec), *map(str, shk), str(new), "-unattended", "-nullrhi", f"-abslog={out / 'expand.log'}"], timeout=1800)
    if r.returncode or not new.exists():
        print("expand failed", r.returncode, out / "expand.log")
        return 8
    SPC.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(new, SPC)
    print(SPC, SPC.stat().st_size, "bytes from", len(rec), "recordings")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=("keys", "record", "build"))
    ap.add_argument("paths", type=Path, nargs="+")
    ap.add_argument("--only", default="")
    o = ap.parse_args()
    out = o.paths[-1].resolve()
    if o.what == "record":
        if len(o.paths) != 2:
            ap.error("record PKG OUT")
        return record(o.paths[0].resolve(), out, [x for x in o.only.split(",") if x])
    return (keys if o.what == "keys" else build)(out)


if __name__ == "__main__":
    sys.exit(main())
