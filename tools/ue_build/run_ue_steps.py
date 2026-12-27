"""Host-side distribution asset build, no Unreal GUI required."""
import argparse
import json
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
    args=parser.parse_args()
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
                              extra_ue_args=["-ddc=InstalledNoZenLocalFallback"],timeout_s=1800)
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
