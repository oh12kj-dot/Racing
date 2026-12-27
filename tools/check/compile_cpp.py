"""Builds one C++17 file that needs no engine:  py -I tools/check/compile_cpp.py SRC EXE
Uses g++ or clang++ when there is one (CI), else the newest Visual C++ of this PC, found through its installer.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

INCLUDE = Path(__file__).resolve().parents[2] / "ue/Source/RaceSpectator"


def newest(folder):
    return max((p for p in folder.iterdir() if p.name[0].isdigit()), key=lambda p: [int(x) for x in p.name.split(".")])


def visual_c():
    """(cl.exe, environment)"""
    pf = Path(os.environ["ProgramFiles(x86)"])
    found = subprocess.run([str(pf / "Microsoft Visual Studio/Installer/vswhere.exe"), "-all", "-prerelease", "-products", "*", "-property", "installationPath"],
                           capture_output=True, text=True, check=True).stdout.splitlines()
    tools = [newest(d) for p in found if (d := Path(p) / "VC/Tools/MSVC").is_dir()]
    vc = max(tools, key=lambda p: [int(x) for x in p.name.split(".")])
    kit = newest(pf / "Windows Kits/10/Include")
    lib = pf / "Windows Kits/10/Lib" / kit.name
    env = {**os.environ, "INCLUDE": ";".join(map(str, [vc / "include", *(kit / k for k in ("ucrt", "um", "shared"))])),
           "LIB": ";".join(map(str, [vc / "lib/x64", lib / "ucrt/x64", lib / "um/x64"]))}
    return vc / "bin/Hostx64/x64/cl.exe", env


def main(src, exe):
    gcc = shutil.which("g++") or shutil.which("clang++")
    if gcc:
        return subprocess.run([gcc, "-O2", "-std=c++17", "-I", str(INCLUDE), "-o", exe, src]).returncode
    cl, env = visual_c()
    return subprocess.run([str(cl), "/nologo", "/O2", "/std:c++17", "/permissive-", "/utf-8", "/EHsc", "/I", str(INCLUDE), src, f"/Fe:{exe}", f"/Fo:{exe}.obj"], env=env).returncode


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
