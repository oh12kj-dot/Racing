from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,a
 s=s.replace(a,b)
r("    SelectedGearCue=0; SelectedCuePhase=INDEX_NONE; SelectedCrewRoute=1.; SelectedController=false;",
"""    SelectedGearCue=0; SelectedCuePhase=INDEX_NONE; SelectedCrewRoute=1.; SelectedController=false;
    SelectedProbeTick=Frame+Alpha; SelectedBox=INDEX_NONE;""")
r("            SelectedCuePhase=int32(T.pit_phase);","""            SelectedCuePhase=int32(T.pit_phase);
            SelectedBox=Bay;""")
r("if(Ready==2 && Route<1. && Route>0.) RecordWithdraw(Hull.PoseGap(P));",
"""if(Ready==2 && Route<1. && Route>0.)
                    RecordWithdraw(Hull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Along);""")
r("            RecordWithdraw(DepartureHull.PoseGap(P));","            RecordWithdraw(DepartureHull.PoseGap(P),P,Centre,Fwd);")
a=r'''    Report+=FString::Printf(TEXT("withdrawal_pose_samples=%d
min_withdrawal_body_clearance_cm=%.3f
withdrawal_body_clips=%d
"),
        WithdrawSamples,MinWithdrawGap,WithdrawClips);'''
a=a.replace(chr(10),chr(10))
if a not in s:
 a=s[s.index('    Report+=FString::Printf(TEXT("withdrawal_pose_samples='):s.index('    Report+=FString::Printf(TEXT("selected_cue=')]
b='    Report+=FString::Printf(TEXT("selected_probe_tick=%.6f'+chr(92)+'nselected_box=%d'+chr(92)+'nwithdrawal_min_bay_margin_cm=%.3f'+chr(92)+'nwithdrawal_outside_bay=%d'+chr(92)+'n"),'+chr(10)+'        SelectedProbeTick,SelectedBox,MinWithdrawBayMargin,WithdrawOutsideBay);'+chr(10)
r(a,a.rstrip()+chr(10)+b)
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8")
a=s.index("    void RecordWithdraw(")
b=s.index("    int32 SelectedGearCue=",a)
s=s[:a]+"""    void RecordWithdraw(double Gap,const RacePitCrew::FPose& P,const FVector& Box,const FVector& Along)
    {
        ++WithdrawSamples;
        MinWithdrawGap=FMath::Min(MinWithdrawGap,Gap);
        if(Gap<-.001) ++WithdrawClips;
        double RadiusExtent=FMath::Abs((P.Pelvis-Box).Dot(Along))+24.;
        for(const auto& Joint:{P.Head,P.Chest,P.Hand[0],P.Hand[1],P.Elbow[0],P.Elbow[1],
            P.Foot[0],P.Foot[1],P.Knee[0],P.Knee[1]})
            RadiusExtent=FMath::Max(RadiusExtent,FMath::Abs((Joint-Box).Dot(Along))+18.);
        const double Margin=50.*BoxSpacing-RadiusExtent;
        MinWithdrawBayMargin=FMath::Min(MinWithdrawBayMargin,Margin);
        if(Margin<0.) ++WithdrawOutsideBay;
    }
    double MinWithdrawGap=1000.,MinWithdrawBayMargin=1000.,SelectedProbeTick=0.;
    int32 WithdrawSamples=0,WithdrawClips=0,WithdrawOutsideBay=0,SelectedBox=INDEX_NONE;
""" +s[b:]
p.write_text(s,encoding="utf8")
p=Path("tools/ue_build/probe_pit_release_crew.ps1")
s=p.read_text(encoding="utf-8-sig").replace("[int]$Bays=5,","[int]$Bays=5,[int]$BayStart=1,").replace("for($i=1;$i -le $Bays;$i++)","for($i=$BayStart;$i -lt ($BayStart+$Bays);$i++)")
p.write_text(s,encoding="utf8")
