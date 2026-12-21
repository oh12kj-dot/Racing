from pathlib import Path
import subprocess
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
old=subprocess.check_output(["git","show","06672ac2:ue/Source/RaceSpectator/PitCrewPlayback.cpp"]).decode("utf8").replace(chr(13)+chr(10),chr(10))
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
a=s.index("void FPitCrewPlayback::FormulaService(")
b=s.index("bool FPitCrewPlayback::Camera(",a)
x=old.index("void FPitCrewPlayback::FormulaService(")
y=old.index("bool FPitCrewPlayback::Camera(",x)
s=s[:a]+old[x:y]+s[b:]
x=old.index("FPose FPitCrewPlayback::GaragePose(")
y=old.index("bool FPitCrewPlayback::MainRoadClear(",x)
legacy=old[x:y].replace("FPitCrewPlayback::GaragePose(","FPitCrewPlayback::FormulaLegacyGaragePose(",1)
a=s.index("FPose FPitCrewPlayback::GaragePose(")
s=s[:a]+legacy+s[a:]
r("""FPose FPitCrewPlayback::GaragePose(const FPose& Mark,double BoxS,double Progress,int32 Role,
    bool bLeaving) const
{
    if(Progress>=1.) return Mark;""","""FPose FPitCrewPlayback::GaragePose(const FPose& Mark,double BoxS,double Progress,int32 Role,
    bool bLeaving) const
{
    if(bSingleSeater) return FormulaLegacyGaragePose(Mark,BoxS,Progress,Role,bLeaving);
    if(Progress>=1.) return Mark;""")
r("""            else if(Elapsed>=(bSingleSeater ? FormulaWorkEnd : Gt3WithdrawStart)) ReadyByCar[Car]=2;
            if(ReadyByCar[Car]==2) StageByCar[Car]=RetreatRoute(Elapsed,bSingleSeater);""","""            else if(bSingleSeater ? Elapsed>2.95 : Elapsed>=Gt3WithdrawStart) ReadyByCar[Car]=2;
            if(!bSingleSeater && ReadyByCar[Car]==2) StageByCar[Car]=RetreatRoute(Elapsed,false);""")
r("""                AgeByCar[Car]=(Time-W.Start)/SimFrameHz;
                StageByCar[Car]=RetreatRoute(AgeByCar[Car],bSingleSeater);
                SinceReleaseByCar[Car]=Since;""","""                if(bSingleSeater) StageByCar[Car]=1.-MixStep(.20,CrewReturn,Since);
                else
                {
                    AgeByCar[Car]=(Time-W.Start)/SimFrameHz;
                    StageByCar[Car]=RetreatRoute(AgeByCar[Car],false);
                    SinceReleaseByCar[Car]=Since;
                }""")
a=s.index("        if (bSingleSeater)"+chr(10)+"        {"+chr(10)+"            // Overhead housing")
b=s.index("        // The controller is the one person",a)
s=s[:a]+"""        if (bSingleSeater)
        {
            FormulaService(Crew,Car,Bay,Ready,Age,bOccupied,A,B,Alpha,Staging);
            continue;
        }
"""+s[b:]
a=s.index("                for(int32 K=16;K<19;++K)")
b=s.index("            }",a)
s=s[:a]+s[b:]
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8")
s=s.replace("    bool MainRoadClear(", """    RacePitCrew::FPose FormulaLegacyGaragePose(const RacePitCrew::FPose& Mark,double BoxS,
        double Progress,int32 Role,bool bLeaving) const;
    bool MainRoadClear(""")
p.write_text(s,encoding="utf8")
