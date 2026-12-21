from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
a="    const double Route=Staging;"
b="""    const double Route=Staging;
    const auto DepartureHull=ChassisHull(A,B,Car,Alpha,
        CentreForCar(*Geometry,Status,B.Status[Car],Alpha),Left,0.,true);"""
assert s.count(a)==1
s=s.replace(a,b)
a="""        if(!MainRoadClear(P,BoxS)) return;
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17."""
b="""        if(!MainRoadClear(P,BoxS)) return;
        if(Ready==2 && Route<1. && Route>0.)
            RecordWithdraw(DepartureHull.PoseGap(P));
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17."""
assert s.count(a)==1
s=s.replace(a,b)
a="""                if(!MainRoadClear(P,BoxS)) { Rig.SetVisible(false); continue; }
                if(Route<1.) ++GarageMotionSamples;"""
b="""                if(!MainRoadClear(P,BoxS)) { Rig.SetVisible(false); continue; }
                if(Ready==2 && Route<1. && Route>0.) RecordWithdraw(Hull.PoseGap(P));
                if(Route<1.) ++GarageMotionSamples;"""
assert s.count(a)==1
s=s.replace(a,b)
a="""    Report+=FString::Printf(TEXT("selected_cue="""
b=r'''    Report+=FString::Printf(TEXT("withdrawal_pose_samples=%d
min_withdrawal_body_clearance_cm=%.3f
withdrawal_body_clips=%d
"),
        WithdrawSamples,MinWithdrawGap,WithdrawClips);
    Report+=FString::Printf(TEXT("selected_cue='''
assert s.count(a)==1
s=s.replace(a,b)
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("    int32 SelectedGearCue=", """    void RecordWithdraw(double Gap)
    {
        ++WithdrawSamples;
        MinWithdrawGap=FMath::Min(MinWithdrawGap,Gap);
        if(Gap<-.001) ++WithdrawClips;
    }
    double MinWithdrawGap=1000.;
    int32 WithdrawSamples=0,WithdrawClips=0;
    int32 SelectedGearCue=""")
p.write_text(s,encoding="utf8")
p=Path("tools/ue_build/check_pit_release_crew.py")
s=p.read_text(encoding="utf-8-sig").replace("assert int(r[", "assert int(r[",1)
a='assert int(r["main_track_rejected_workers"])==0'
assert s.count(a)==1
s=s.replace(a,a+chr(10)+"assert int(r['withdrawal_pose_samples'])>0"+chr(10)+"assert int(r['withdrawal_body_clips'])==0,r")
p.write_text(s,encoding="utf8")
