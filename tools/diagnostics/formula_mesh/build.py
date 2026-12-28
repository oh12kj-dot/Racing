"""Run the car's own mesh code (ue/Source/RaceSpectator/Formula*Body.h) without the engine and write the parts as text.

    py tools/diagnostics/formula_mesh/build.py OUT_DIR          tub/helm/wheels of the AX-26 and of every team table

Each file: "vertices triangles", then x y z r g b a per vertex (cm, +X nose, +Y right), then three indices per triangle.
UeShim.h stands in for the few engine types the code uses.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SRC = ROOT / "ue/Source/RaceSpectator"
TEAMS = {"w17": "FormulaTeam::W17()", "mcl40": "FormulaTeam::MCL40()", "rb22": "FormulaTeam::RB22()", "sf26": "FormulaTeam::SF26()", "fw48": "FormulaTeam::FW48()", "vcarb03": "FormulaTeam::VCARB03()", "amr26": "FormulaTeam::AMR26()", "vf26": "FormulaTeam::VF26()", "r26": "FormulaTeam::R26()", "a526": "FormulaTeam::A526()", "mac26": "FormulaTeam::MAC26()"}
MAIN = r'''
using SpectatorBody::FMesh;
static void Dump(const FMesh& M,const char* Name){ char p[512]; std::snprintf(p,512,"%s/%s.txt",OUT,Name); FILE* f=std::fopen(p,"w"); std::fprintf(f,"%d %d\n",M.P.Num(),M.I.Num()/3);
 for(int i=0;i<M.P.Num();++i) std::fprintf(f,"%.4f %.4f %.4f %d %d %d %d\n",M.P[i].X,M.P[i].Y,M.P[i].Z,int(M.C[i].R*255+.5),int(M.C[i].G*255+.5),int(M.C[i].B*255+.5),int(M.C[i].A*255+.5));
 for(int i=0;i<M.I.Num();i+=3) std::fprintf(f,"%d %d %d\n",M.I[i],M.I[i+1],M.I[i+2]); std::fclose(f); std::printf("%s vertices=%d triangles=%d\n",Name,M.P.Num(),M.I.Num()/3); }
int main(){ using namespace FormulaArt; const FColor P(31,78,180,74); Dump(Chassis(P,Flash,3),"tub"); Dump(Controls(Flash),"controls"); Dump(Instruments(0,0),"panel"); Dump(RaceDriver::ShellHelmet(P,Flash,false),"helm");
 Dump(MakeWheel(true,-1),"wheel_fl"); Dump(MakeWheel(true,1),"wheel_fr"); Dump(MakeWheel(false,-1),"wheel_rl"); Dump(MakeWheel(false,1),"wheel_rr");
 TEAMS }
'''


def main():
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    read = lambda name: re.sub(r"(?m)^#(?:pragma once|include).*$", "", (SRC / name).read_text("utf-8"))
    body = read("SpectatorBodyMesh.h")
    body = body[:body.index("        UProceduralMeshComponent* Install")] + "    };\n}\n"
    wear = read("DriverWear.h")
    start = wear.index("    inline FMesh ShellHelmet")
    wear = "namespace RaceDriver{ using SpectatorBody::FMesh;\n" + wear[start:wear.index("\n    }\n", start) + 7] + "}\n"
    code = [body, wear] + [read(n) for n in ("FormulaAx26Body.h", "FormulaTeamBody.h", "FormulaMarks.h", *(f"Formula{t.upper()}.h" for t in TEAMS))]
    dumps = "".join(f'Dump(FormulaTeam::Chassis({table},nullptr,3),"tub_{team}"); ' for team, table in TEAMS.items())
    shim = Path(__file__).with_name("UeShim.h").as_posix()
    (out / "dump.cpp").write_text(f'#include "{shim}"\n#define OUT "{out.as_posix()}"\n' + "\n".join(code) + MAIN.replace("TEAMS", dumps), "utf-8")
    subprocess.run([sys.executable, "-I", str(ROOT / "tools/check/compile_cpp.py"), str(out / "dump.cpp"), str(out / "dump.exe")], check=True)
    subprocess.run([str(out / "dump.exe")], check=True)


if __name__ == "__main__":
    main()
