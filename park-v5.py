from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
a="""    const auto RoleRoute=[&](int32 Role)
    {
        return EarlyRearOld(Role) ?
            1.-FMath::Clamp((Age-RearOldDone)/WalkHomeSeconds,0.,1.) : Staging;
    };
    const auto SetProp="""
b="""    const auto RoleRoute=[&](int32 Role)
    {
        return EarlyRearOld(Role) ?
            1.-FMath::Clamp((Age-RearOldDone)/WalkHomeSeconds,0.,1.) : Staging;
    };
    // Settle the departing handler onto the nominal bay path before
    // beginning the walk; switching the car phase cannot move that anchor.
    const auto FixRearMark=[&](int32 Role)
    {
        return Role==6 && bWorking ? (Geometry->ToUe(BoxS,BoxT)-Centre)*
            MixStep(2.12,RearOldDone,Age) : FVector::ZeroVector;
    };
    const auto SetProp="""
assert s.count(a)==1
s=s.replace(a,b)
a="            const double PropRoute=RoleRoute(Role);"
assert s.count(a)==1
s=s.replace(a,"            Pos+=FixRearMark(Role);"+chr(10)+a)
a="        const double WorkerRoute=RoleRoute(J);"
assert s.count(a)==1
s=s.replace(a,"        P=RacePitHull::Translate(P,FixRearMark(J));"+chr(10)+a)
p.write_text(s,encoding="utf8")
