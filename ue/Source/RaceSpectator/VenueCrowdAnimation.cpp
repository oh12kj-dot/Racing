#include "VenueCrowdAnimation.h"
#include "ProceduralMeshComponent.h"
#include "RaceSpectator.h"

UVenueCrowdAnimation::UVenueCrowdAnimation()
{
    PrimaryComponentTick.bCanEverTick = false;
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenueCrowdPictureTimeTest, "RaceSpectator.Crowd.PictureTime",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FVenueCrowdPictureTimeTest::RunTest(const FString&)
{
    auto* Mesh = NewObject<UProceduralMeshComponent>();
    auto* Crowd = NewObject<UVenueCrowdAnimation>();
    const TArray<FVector> Vertices = {FVector(0,0,1), FVector(1,0,1), FVector(0,1,1)};
    const TArray<FVector> Normals = {FVector::UpVector, FVector::UpVector, FVector::UpVector};
    const UVenueCrowdAnimation::FMotion Motion{FVector::ZeroVector, FVector(0,0,1), FVector::ForwardVector, FVector::RightVector, 1.2f, 1};
    Mesh->CreateMeshSection_LinearColor(0, Vertices, {0,1,2}, Normals, {}, {}, {}, false);
    Crowd->SetMesh(Mesh);
    Crowd->AddSection(0, Vertices, Normals, {Motion, Motion, Motion});
    auto Sample = [&]() { return Mesh->GetProcMeshSection(0)->ProcVertexBuffer[0].Position; };
    Crowd->ApplyPictureTime(3.0);
    const FVector AtThree = Sample();
    Crowd->ApplyPictureTime(3.0);
    TestTrue(TEXT("Paused picture remains unchanged"), Sample().Equals(AtThree, 1.e-6));
    Crowd->ApplyPictureTime(6.0);
    TestFalse(TEXT("Advanced picture changes pose"), Sample().Equals(AtThree, 1.e-5));
    Crowd->ApplyPictureTime(3.0);
    TestTrue(TEXT("Backward seek or replay restores identical pose"), Sample().Equals(AtThree, 1.e-6));
    Crowd->ApplyPictureTime(4.5);
    const FVector AtFourHalf = Sample();
    Crowd->ApplyPictureTime(12.0);
    Crowd->ApplyPictureTime(4.5);
    TestTrue(TEXT("Same picture time after different speed is identical"), Sample().Equals(AtFourHalf, 1.e-6));
    return true;
}
#endif

void UVenueCrowdAnimation::AddSection(int32 Section, const TArray<FVector>& Vertices, const TArray<FVector>& Normals, const TArray<FMotion>& Motions)
{
    check(Vertices.Num() == Motions.Num() && Vertices.Num() == Normals.Num());
    Sections.Add({Section, Vertices, Normals, Motions});
}

void UVenueCrowdAnimation::ApplyPictureTime(double Seconds)
{
    if (!IsValid(Mesh) || !FMath::IsFinite(Seconds) || (bHasPictureTime && Seconds == LastPictureTime)) return;
    if (!bHasPictureTime)
    {
        int32 Vertices = 0;
        for (const FSection& Section : Sections) Vertices += Section.Base.Num();
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP crowd animation sections=%d vertices=%d picture-clock"), Sections.Num(), Vertices);
    }
    LastPictureTime = Seconds;
    bHasPictureTime = true;
    for (const FSection& Section : Sections)
    {
        TArray<FVector> Positions = Section.Base;
        TArray<FVector> Normals = Section.Normals;
        for (int32 I = 0; I < Positions.Num(); ++I)
        {
            const FMotion& M = Section.Motion[I];
            const double P = M.Phase, T = Seconds;
            const double Lean = 0.055 * FMath::Sin(T * (0.37 + 0.07 * FMath::Sin(P)) + P)
                              + 0.035 * FMath::Sin(T * 0.19 + P * 2.3);
            const double Sway = 0.045 * FMath::Sin(T * (0.29 + 0.06 * FMath::Cos(P)) + P * 1.7);
            const FQuat Body = FQuat(M.Along, Lean) * FQuat(M.Across, Sway);
            FVector Point = Positions[I], Normal = Normals[I];
            if (M.Arm != 0)
            {
                const double Angle = 0.16 * FMath::Sin(T * (0.55 + 0.11 * FMath::Sin(P * 1.3)) + P * 3.1 + M.Arm)
                                   + 0.08 * FMath::Sin(T * 0.23 + P * 2.0);
                const FQuat Arm(M.Along, Angle);
                Point = M.Shoulder + Arm.RotateVector(Point - M.Shoulder);
                Normal = Arm.RotateVector(Normal);
            }
            Positions[I] = M.Hip + Body.RotateVector(Point - M.Hip);
            Normals[I] = Body.RotateVector(Normal);
        }
        Mesh->UpdateMeshSection_LinearColor(Section.Index, Positions, Normals, {}, {}, {});
    }
}
