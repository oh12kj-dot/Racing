
from pathlib import Path
def edit(name,a,b):
 p=Path('ue/Source/RaceSpectator')/name
 s=p.read_text(encoding='utf-8'); assert a in s,(name,a)
 p.write_text(s.replace(a,b,1),encoding='utf-8')
edit('SimRecording.h','struct FSimSurfaceMark','''struct FSimLockSmoke
{
    FVector3f Point,Velocity;
    float Level=0;
};
constexpr int32 SimLockCadence=3;
constexpr int32 SimLockEvents=4;

struct FSimSurfaceMark''')
edit('SimRecording.h','    FSimSurfaceMark SurfaceMarks[SimMarksPerFrame];','''    FSimSurfaceMark SurfaceMarks[SimMarksPerFrame];
    uint8 LockCount=0;
    FSimLockSmoke LockSmoke[SimLockEvents];''')
edit('SimWorker.cpp','#include "SimWorker.h"','#include "SimWorker.h"\n#include "BrakeLockSmoke.h"')
edit('SimWorker.cpp','    F.SurfaceMarkCount=0;','    F.SurfaceMarkCount=0;\n    F.LockCount=0;')
edit('SimWorker.cpp','        auto& A=Grime[C];','''        // No dry smoke in rain; the rain renderer follows contact instead.
        if (!Inputs.CreateWetRace && F.SimTick%SimLockCadence==0 && F.LockCount<SimLockEvents)
        {
            const float Speed=F.Status[C].speed_mps;
            const FVector Direction=SimCoords::ToUeRotation(F.Body[C].orientation).GetForwardVector();
            for (int32 W=0; W<4 && F.LockCount<SimLockEvents; ++W)
            {
                const auto& T=Samples[C].wheel[W];
                if ((T.surface!=1 && T.surface!=2 && T.surface!=5) ||
                    !FMath::IsFinite(T.point[0]) || !FMath::IsFinite(T.point[1]) || !FMath::IsFinite(T.point[2])) continue;
                const float Level=FBrakeLockSmoke::Strength(Speed,F.Pedals[C].brake,T.load,F.BrakeSlip[C][W]/255.f);
                if (Level<=0.f) continue;
                auto& Event=F.LockSmoke[F.LockCount++];
                Event.Point=FVector3f(T.point[0]*100.f,T.point[2]*100.f,T.point[1]*100.f);
                Event.Velocity=FVector3f(Direction)*(Speed*100.f);
                Event.Level=Level;
            }
        }
        auto& A=Grime[C];''')
edit('RaceSpectatorGameMode.h','#include "CoreMinimal.h"','#include "CoreMinimal.h"\n#include "BrakeLockSmoke.h"')
edit('RaceSpectatorGameMode.h','    bool bRaceRain = false;','    bool bRaceRain = false;\n    FBrakeLockSmoke BrakeLockSmoke;')
edit('RaceSpectatorGameMode.cpp','\tGT3Effects.Bind(GetWorld(),CarActors);','\tGT3Effects.Bind(GetWorld(),CarActors);\n    if (!bRaceRain) BrakeLockSmoke.Bind(this);')
edit('RaceSpectatorGameMode.cpp','    if (Perf) { Measure(Perf->Effects); }','''    if (!bRaceRain && BrakeLockSmoke.IsBound())
    {
        const auto* SmokeView=bUseDirector && AppCam ? AppCam.Get() : Camera.Get();
        const int64 SmokeFrame=FMath::Clamp<int64>(FMath::FloorToInt64(PictureSeconds * SimFrameHz),0,Recording->NumPublished()-1);
        if (SmokeView) BrakeLockSmoke.Update(*Recording,SmokeFrame,SmokeView->GetActorLocation());
    }
    if (Perf) { Measure(Perf->Effects); }''')
edit('RaceSpectatorGameMode.cpp','\t\t\t\t\t\t\t\tAlpha, SpeedMps, Binding->TyreRadiusCm),','''                                Alpha, SpeedMps*(1.-FMath::Max(A.BrakeSlip[C][Binding->Corner],B.BrakeSlip[C][Binding->Corner])/255.),
                                Binding->TyreRadiusCm),''')
edit('RaceSpectatorGameMode.cpp','    FString CrewReport;\n    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppPitCrewReport="),CrewReport)) { PitCrew.WriteReport(CrewReport); }','''    FString BrakeReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppBrakeSmokeReport="),BrakeReport))
    {
        int64 First=INDEX_NONE, Count=0, PeakFrame=INDEX_NONE;
        float Peak=0.f;
        for (int64 I=0; I<Recording->NumPublished(); ++I)
        {
            const auto& F=Recording->Get(I);
            if (F.LockCount && First==INDEX_NONE) First=I;
            Count+=F.LockCount;
            for (int32 E=0; E<F.LockCount; ++E)
                if (F.LockSmoke[E].Level>Peak) {Peak=F.LockSmoke[E].Level; PeakFrame=I;}
        }
        FFileHelper::SaveStringToFile(FString::Printf(TEXT("bound=%d events=%lld first=%lld peak=%f peak_frame=%lld"),
            BrakeLockSmoke.IsBound(),Count,First,Peak,PeakFrame),*BrakeReport);
    }
    FString CrewReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppPitCrewReport="),CrewReport)) { PitCrew.WriteReport(CrewReport); }''')

