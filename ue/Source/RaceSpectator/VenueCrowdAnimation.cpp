#include "VenueCrowdAnimation.h"
#include "ProceduralMeshComponent.h"
#include "RaceSpectator.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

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
    auto* Mesh = NewObject<UVenueCrowdMesh>();
    auto* Crowd = NewObject<UVenueCrowdAnimation>();
    const TArray<FVector> Vertices = {FVector(0,0,1), FVector(1,0,1), FVector(0,1,1)};
    const TArray<FVector> Normals = {FVector::UpVector, FVector::UpVector, FVector::UpVector};
    const UVenueCrowdAnimation::FMotion Motion{FVector::ZeroVector, FVector(0,0,1), FVector::ForwardVector, FVector::RightVector, 1.2f, 1};
    Mesh->AddSection(0, {0,1,2}, Vertices, Normals);
    Crowd->SetMesh(Mesh);
    Crowd->AddSection(0, Vertices, Normals, {Motion, Motion, Motion});
    auto Sample = [&]() { return Mesh->GetPose()[0].Positions[0]; };
    Crowd->ApplyPictureTime(3.0);
    const FVector AtThree = Sample();
    TestEqual(TEXT("Snapshot contains the section"), Mesh->GetPose().Num(), 1);
    if (Mesh->GetPose().Num() == 1)
    {
        const auto& Pose = Mesh->GetPose()[0];
        TestEqual(TEXT("Snapshot keeps the material section index"), Pose.Index, 0);
        TestEqual(TEXT("Snapshot keeps every position"), Pose.Positions.Num(), Vertices.Num());
        TestEqual(TEXT("Snapshot keeps every normal"), Pose.Normals.Num(), Normals.Num());
    }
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

    // Compare every output against the original per-vertex calculation, including
    // adjacent ranges, both arms and a range with only one vertex.
    const TArray<FVector> Points = {FVector(1,2,3), FVector(2,3,4), FVector(3,4,5), FVector(4,5,6), FVector(5,6,7), FVector(6,7,8)};
    const TArray<FVector> InputNormals = {FVector::UpVector, FVector::RightVector, FVector::ForwardVector, FVector::UpVector, FVector::RightVector, FVector::ForwardVector};
    const UVenueCrowdAnimation::FMotion Left{FVector(1,0,0), FVector(1,1,1), FVector::ForwardVector, FVector::RightVector, 0.3f, -1};
    const UVenueCrowdAnimation::FMotion Right{FVector(2,0,0), FVector(2,1,1), FVector::ForwardVector, FVector::RightVector, 2.1f, 1};
    const UVenueCrowdAnimation::FMotion Body{FVector::ZeroVector, FVector::ZeroVector, FVector::ForwardVector, FVector::RightVector, 1.4f, 0};
    const TArray<UVenueCrowdAnimation::FMotion> Motions = {Left, Left, Right, Body, Body, Left};
    auto* CompareMesh = NewObject<UVenueCrowdMesh>();
    auto* CompareCrowd = NewObject<UVenueCrowdAnimation>();
    CompareMesh->AddSection(0, {0,1,2,3,4,5}, Points, InputNormals);
    CompareCrowd->SetMesh(CompareMesh);
    CompareCrowd->AddSection(0, Points, InputNormals, Motions);
    const FBox ConservativeBounds = CompareCrowd->GetConservativeLocalBounds();
    TestTrue(TEXT("Conservative bounds are valid"), ConservativeBounds.IsValid != 0);
    for (double T : {0.0, 3.0, 120.5, 3.0, -1.0})
    {
        CompareCrowd->ApplyPictureTime(T);
        for (int32 I = 0; I < Points.Num(); ++I)
        {
            const auto& M = Motions[I];
            const double P = M.Phase;
            const double Lean = 0.055 * FMath::Sin(T * (0.37 + 0.07 * FMath::Sin(P)) + P) + 0.035 * FMath::Sin(T * 0.19 + P * 2.3);
            const double Sway = 0.045 * FMath::Sin(T * (0.29 + 0.06 * FMath::Cos(P)) + P * 1.7);
            const FQuat Rotation = FQuat(M.Along, Lean) * FQuat(M.Across, Sway);
            FVector Point = Points[I], Normal = InputNormals[I];
            if (M.Arm != 0)
            {
                const double Angle = 0.16 * FMath::Sin(T * (0.55 + 0.11 * FMath::Sin(P * 1.3)) + P * 3.1 + M.Arm) + 0.08 * FMath::Sin(T * 0.23 + P * 2.0);
                const FQuat ArmRotation(M.Along, Angle);
                Point = M.Shoulder + ArmRotation.RotateVector(Point - M.Shoulder);
                Normal = ArmRotation.RotateVector(Normal);
            }
            const auto& Actual = CompareMesh->GetPose()[0];
            TestTrue(TEXT("Animated vertex remains inside conservative bounds"), ConservativeBounds.IsInsideOrOn(FVector(Actual.Positions[I])));
            TestTrue(TEXT("Position matches per-vertex reference"), FVector(Actual.Positions[I]).Equals(M.Hip + Rotation.RotateVector(Point - M.Hip), 1.e-4));
            TestTrue(TEXT("Normal matches per-vertex reference"), FVector(Actual.Normals[I]).Equals(Rotation.RotateVector(Normal), 1.e-5));
        }
    }
    return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenueCrowdCostTest, "RaceSpectator.Crowd.Cost",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FVenueCrowdCostTest::RunTest(const FString&)
{
    constexpr int32 Count = 48720;
    constexpr int32 Iterations = 30;
    TArray<FVector> Vertices, Normals;
    TArray<int32> Triangles;
    TArray<UVenueCrowdAnimation::FMotion> Motions;
    Vertices.Reserve(Count); Normals.Reserve(Count); Motions.Reserve(Count);
    for (int32 I = 0; I < Count; ++I)
    {
        const int32 Group = I / 24;
        Vertices.Add(FVector(I % 7, I % 11, I % 13));
        Normals.Add(FVector::UpVector);
        Motions.Add({FVector(Group, 0, 0), FVector(Group, 1, 1), FVector::ForwardVector,
            FVector::RightVector, float(Group % 100) * 0.0628f, int8(Group % 3 - 1)});
        Triangles.Add(I);
    }
    auto* Mesh = NewObject<UProceduralMeshComponent>();
    Mesh->CreateMeshSection_LinearColor(0, Vertices, Triangles, Normals, {}, {}, {}, false);
    auto* Crowd = NewObject<UVenueCrowdAnimation>();
    auto* CrowdMesh = NewObject<UVenueCrowdMesh>();
    CrowdMesh->AddSection(0, Triangles, Vertices, Normals);
    Crowd->SetMesh(CrowdMesh);
    Crowd->AddSection(0, Vertices, Normals, Motions);
    auto Baseline = [&](double T)
    {
        TArray<FVector> Positions = Vertices, OutputNormals = Normals;
        for (int32 I = 0; I < Count; ++I)
        {
            const auto& M = Motions[I];
            const double P = M.Phase;
            const double Lean = 0.055 * FMath::Sin(T * (0.37 + 0.07 * FMath::Sin(P)) + P) + 0.035 * FMath::Sin(T * 0.19 + P * 2.3);
            const double Sway = 0.045 * FMath::Sin(T * (0.29 + 0.06 * FMath::Cos(P)) + P * 1.7);
            const FQuat Body = FQuat(M.Along, Lean) * FQuat(M.Across, Sway);
            FVector Point = Positions[I], Normal = OutputNormals[I];
            if (M.Arm != 0)
            {
                const double Angle = 0.16 * FMath::Sin(T * (0.55 + 0.11 * FMath::Sin(P * 1.3)) + P * 3.1 + M.Arm) + 0.08 * FMath::Sin(T * 0.23 + P * 2.0);
                const FQuat Arm(M.Along, Angle);
                Point = M.Shoulder + Arm.RotateVector(Point - M.Shoulder);
                Normal = Arm.RotateVector(Normal);
            }
            Positions[I] = M.Hip + Body.RotateVector(Point - M.Hip);
            OutputNormals[I] = Body.RotateVector(Normal);
        }
        Mesh->UpdateMeshSection_LinearColor(0, Positions, OutputNormals, {}, {}, {});
    };
    Baseline(0.0); Crowd->ApplyPictureTime(0.0);
    const double Start = FPlatformTime::Seconds();
    for (int32 I = 0; I < Iterations; ++I) Baseline(I * 0.1 + 1.0);
    const double Middle = FPlatformTime::Seconds();
    for (int32 I = 0; I < Iterations; ++I) Crowd->ApplyPictureTime(I * 0.1 + 1.0);
    const double End = FPlatformTime::Seconds();
    AddInfo(FString::Printf(TEXT("Crowd CPU microbenchmark vertices=%d iterations=%d baseline_ms=%.3f candidate_ms=%.3f (unregistered mesh; no rendering)"),
        Count, Iterations, (Middle - Start) * 1000.0 / Iterations, (End - Middle) * 1000.0 / Iterations));
    return true;
}
#endif

void UVenueCrowdAnimation::AddSection(int32 Section, const TArray<FVector>& Vertices, const TArray<FVector>& Normals, const TArray<FMotion>& Motions)
{
    check(Vertices.Num() == Motions.Num() && Vertices.Num() == Normals.Num());
    FSection& Added = Sections.Add_GetRef({Section, Vertices, Normals, {}});
    for (int32 I = 0; I < Motions.Num(); ++I)
    {
        const FMotion& M = Motions[I];
        if (!Added.Ranges.IsEmpty())
        {
            FMotionRange& Previous = Added.Ranges.Last();
            const FMotion& P = Previous.Motion;
            if (P.Hip == M.Hip && P.Shoulder == M.Shoulder && P.Along == M.Along &&
                P.Across == M.Across && P.Phase == M.Phase && P.Arm == M.Arm)
            {
                Previous.End = I + 1;
                continue;
            }
        }
        Added.Ranges.Add({I, I + 1, M});
    }
}

FBox UVenueCrowdAnimation::GetConservativeLocalBounds() const
{
    FBox Bounds(ForceInit);
    for (const FSection& Section : Sections)
    {
        for (const FMotionRange& Range : Section.Ranges)
        {
            const FMotion& M = Range.Motion;
            for (int32 I = Range.Begin; I < Range.End; ++I)
            {
                // Both rotations preserve distance. The triangle inequality covers
                // every arm angle before the body rotates around the hip.
                const double Radius = M.Arm == 0
                    ? (Section.Base[I] - M.Hip).Size()
                    : (M.Shoulder - M.Hip).Size() + (Section.Base[I] - M.Shoulder).Size();
                const FVector Extent(Radius);
                Bounds += M.Hip - Extent;
                Bounds += M.Hip + Extent;
            }
        }
    }
    return Bounds;
}

void UVenueCrowdAnimation::ApplyPictureTime(double Seconds)
{
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppFreezeCrowd"))) return;
    if (!IsValid(Mesh) || !FMath::IsFinite(Seconds) || (bHasPictureTime && Seconds == LastPictureTime)) return;
    if (!bHasPictureTime)
    {
        int32 Vertices = 0;
        for (const FSection& Section : Sections) Vertices += Section.Base.Num();
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP crowd animation sections=%d vertices=%d picture-clock"), Sections.Num(), Vertices);
    }
    LastPictureTime = Seconds;
    bHasPictureTime = true;
    auto NewPose = MakeShared<FVenueCrowdPose, ESPMode::ThreadSafe>();
    NewPose->Reserve(Sections.Num());
    for (const FSection& Section : Sections)
    {
        FVenueCrowdSectionPose& Pose = NewPose->Add_GetRef({Section.Index, Section.Base, Section.Normals});
        TArray<FVector>& Positions = Pose.Positions;
        TArray<FVector>& Normals = Pose.Normals;
        for (const FMotionRange& Range : Section.Ranges)
        {
            const FMotion& M = Range.Motion;
            const double P = M.Phase, T = Seconds;
            const double Lean = 0.055 * FMath::Sin(T * (0.37 + 0.07 * FMath::Sin(P)) + P)
                              + 0.035 * FMath::Sin(T * 0.19 + P * 2.3);
            const double Sway = 0.045 * FMath::Sin(T * (0.29 + 0.06 * FMath::Cos(P)) + P * 1.7);
            const FQuat Body = FQuat(M.Along, Lean) * FQuat(M.Across, Sway);
            FQuat Arm = FQuat::Identity;
            if (M.Arm != 0)
            {
                const double Angle = 0.16 * FMath::Sin(T * (0.55 + 0.11 * FMath::Sin(P * 1.3)) + P * 3.1 + M.Arm)
                                   + 0.08 * FMath::Sin(T * 0.23 + P * 2.0);
                Arm = FQuat(M.Along, Angle);
            }
            for (int32 I = Range.Begin; I < Range.End; ++I)
            {
                FVector Point = Positions[I], Normal = Normals[I];
                if (M.Arm != 0)
                {
                    Point = M.Shoulder + Arm.RotateVector(Point - M.Shoulder);
                    Normal = Arm.RotateVector(Normal);
                }
                Positions[I] = M.Hip + Body.RotateVector(Point - M.Hip);
                Normals[I] = Body.RotateVector(Normal);
            }
        }
    }
    Mesh->SetPose(MoveTemp(NewPose));
}
