from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
r("""    const auto SetProp=[&](int32 J,FVector Pos,FVector Dir,FVector Scale=FVector::OneVector,double Roll=0.)""","""    // The lane-side rear old tyre is already away when the final gun
    // checks finish. That handler doesn't wait at the axle for the green:
    // start clearing while the car is still stationary and keep the
    // withdrawal clock continuous across the actual release frame.
    constexpr double RearOldDone=2.43, WalkHomeSeconds=4.80;
    const auto EarlyRearOld=[&](int32 Role)
    {
        return Role==6 && (bWorking || Ready==2) && Age>=RearOldDone;
    };
    const auto RoleRoute=[&](int32 Role)
    {
        return EarlyRearOld(Role) ?
            1.-FMath::Clamp((Age-RearOldDone)/WalkHomeSeconds,0.,1.) : Staging;
    };
    const auto SetProp=[&](int32 J,FVector Pos,FVector Dir,FVector Scale=FVector::OneVector,double Roll=0.)""")
r("""            if(!bWorking && Staging<1.)
            {
                const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
                const FVector Ground(Pos.X,Pos.Y,Centre.Z);
                const FPose Mark=Walk(Ground,Dir,0.,0.);
                const FPose Carried=GaragePose(Mark,BoxS,Staging,Role,Ready==2);""","""            const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
            const double PropRoute=RoleRoute(Role);
            if((!bWorking || EarlyRearOld(Role)) && PropRoute<1.)
            {
                const FVector Ground(Pos.X,Pos.Y,Centre.Z);
                const FPose Mark=Walk(Ground,Dir,0.,0.);
                const FPose Carried=GaragePose(Mark,BoxS,PropRoute,Role,Ready==2 || EarlyRearOld(Role));""")
r("""    const auto Show=[&](int32 J,FPose P)
    {
        if(!bWorking)
        {
            P=GaragePose(P,BoxS,Route,J,Ready==2);
            if(Route<1.)""","""    const auto Show=[&](int32 J,FPose P)
    {
        const double WorkerRoute=RoleRoute(J);
        const bool bLeaving=Ready==2 || EarlyRearOld(J);
        if(!bWorking || bLeaving)
        {
            P=GaragePose(P,BoxS,WorkerRoute,J,bLeaving);
            if(WorkerRoute<1.)""")
r("""        if(Ready==2 && Route<1. && Route>0.)
        {
            // The anchored route""","""        if(bLeaving && WorkerRoute<1. && WorkerRoute>0.)
        {
            // The anchored route""")
r("            const double Travel=1.-Route;","            const double Travel=1.-WorkerRoute;")
r("""    if(Ready==2 && Route<1. && Route>0.)
        for(int32 J=0;J<16;++J)""","""    if(Ready==2 || EarlyRearOld(6))
        for(int32 J=0;J<16;++J)""")
p.write_text(s,encoding="utf8")
