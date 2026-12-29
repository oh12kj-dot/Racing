"""Host-side distribution asset build, no Unreal GUI required."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

from distribution import ROOT, load_manifest, validate_glb, content

sys.path.insert(0, str(ROOT / "tools/ue_python"))
import ue_env

sys.path.insert(0, str(ROOT / "tools/worktree"))
import content_lock


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--skip-import",action="store_true",
                        help="reuse an existing expanded grid, but validate it before cook")
    parser.add_argument("--glb-dir",type=Path,default=ROOT/"build/distribution/vehicles")
    parser.add_argument("--ue",type=Path,default=ROOT/"ue",help="isolated Unreal project folder for QA")
    parser.add_argument("--allow-standard-ue-external-files", action="store_true",
                        help="KJ approved the unavoidable UE standard external files for this invocation")
    args=parser.parse_args()
    if not args.allow_standard_ue_external_files:
        parser.error("UE may write unavoidable standard logs/cache outside Racing. Obtain KJ approval and run build_dist.ps1 -RegenerateAssets -AllowStandardUeExternalFiles.")
    main_root = content_lock.main_checkout(ROOT).resolve()
    def local_output(path):
        actual = Path(path).resolve()
        if not actual.is_relative_to(main_root):
            parser.error(f"output is outside Racing: {actual}")
        return actual
    needed = ("RACE_UE_BUILD_RUN", "RACE_UE_USER_DIR", "UE-LocalDataCachePath", "TEMP", "TMP", "UBA_ROOT")
    if any(not os.environ.get(name) for name in needed):
        parser.error("Initialize Racing's scoped build environment through build_dist.ps1")
    scope = {name: local_output(os.environ[name]) for name in needed}
    local_output(args.ue)
    local_output(args.glb_dir.parent)
    glb=args.glb_dir.resolve()
    if not args.skip_import:
        validate_glb(load_manifest(),glb)
    out = glb.parent
    content_lock.require(out)  # shared by all work folders (docs/worktrees.md)
    content_lock.require(args.ue / "Content")
    aggregate=out / "T_AoyamaAggregate.png"
    subprocess.run([sys.executable,str(ROOT/"tools/ue_python/bake_aoyama_aggregate.py"),str(aggregate)],check=True)
    result=ue_env.run_ue_python(ROOT/"tools/ue_python/build_distribution_assets.py",
                              script_args={"glb":str(glb),"aggregate":str(aggregate),"skip_import":args.skip_import},
                              summary_path=out/"editor-result.json",nullrhi=True,
                              project=args.ue/"RaceSpectator.uproject",
                              extra_ue_args=[
                                  "-ddc=InstalledNoZenLocalFallback",
                                  f"-LocalDataCachePath={scope['UE-LocalDataCachePath'].as_posix()}",
                                  "-SharedDataCachePath=None", "-ZenSharedDataCacheHost=None", "-CloudDataCacheHost=None",
                                  f"-UserDir={scope['RACE_UE_USER_DIR'].as_posix()}",
                                  f"-abslog={(scope['RACE_UE_BUILD_RUN'] / 'EditorCommandlet.log').as_posix()}",
                              ],timeout_s=1800)
    (out/"editor.stdout.log").write_bytes(result.stdout)
    (out/"editor.stderr.log").write_bytes(result.stderr)
    print(json.dumps(result.summary,indent=2))
    if not result.ok:
        print(f"Asset generation failed (exit {result.exit_code}); see {out}/editor.stdout.log",file=sys.stderr)
        return 1
    content(load_manifest(),args.ue.resolve())
    return 0


if __name__=="__main__":
    raise SystemExit(main())
