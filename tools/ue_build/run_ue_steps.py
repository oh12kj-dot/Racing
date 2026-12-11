"""Host-side driver for the UE-internal build steps of the distribution build.

Runs each UE Python script headless through ue_env.run_ue_python and fails
(exit 1) on the first step whose summary is not ok. Usage:

    python tools/ue_build/run_ue_steps.py [--skip-import]

Steps, in order (the order matters; see HANDOFF.md "パーツを増減したら"):
  1. import_vehicle.py --grid   (Blender GLBs -> /Game/Spike/Vehicles)
  2. build_scene.py             (level + 24 cars; places parts once)
  3. sync_vehicle_parts.py      (adds/removes part actors to match the meshes)
  4. tune_grid_materials.py     (material tuning; must run after import)
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "tools", "ue_python"))

import ue_env  # noqa: E402


def run_step(label, script, script_args=None):
    print(f"== {label}: {script} {script_args or ''}", flush=True)
    r = ue_env.run_ue_python(
        os.path.join(ROOT, "tools", "ue_python", script),
        script_args=script_args or [],
        nullrhi=True,
        timeout_s=1800,
    )
    print(f"   exit={r.exit_code} ok={r.ok} summary={r.summary}", flush=True)
    if not r.ok:
        print(f"FAILED: {label}", file=sys.stderr)
        return False
    return True


def main():
    args = sys.argv[1:]
    steps = []
    if "--skip-import" not in args:
        steps.append(("import grid vehicles", "import_vehicle.py", ["--grid"]))
    steps += [
        ("build scene", "build_scene.py", []),
        ("sync vehicle parts", "sync_vehicle_parts.py", []),
        ("tune grid materials", "tune_grid_materials.py", []),
    ]
    for label, script, script_args in steps:
        if not run_step(label, script, script_args):
            return 1
    print("all UE steps ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
