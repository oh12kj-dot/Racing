#include "VenueCrowdAnimation.h"
#include "ProceduralMeshComponent.h"
#include "RaceSpectator.h"
#include "SimRecording.h"
#include "SimCoords.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include <cmath>
#include <limits>

UVenueCrowdAnimation::UVenueCrowdAnimation()
{
    PrimaryComponentTick.bCanEverTick = false;
}

namespace
{
    constexpr double RiseCm = 40.0;
}

void UVenueCrowdAnimation::SetMesh(UVenueCrowdMesh* InMesh)
{
    Mesh = InMesh;
    bReaction = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoCrowdReaction"));
    bFrozen = FParse::Param(FCommandLine::Get(), TEXT("SimAppFreezeCrowd"));
}

FVenueCrowdStimulus FVenueCrowdStimulus::FromRecording(const FSimRecording& Recording, double PictureSeconds)
{
    FVenueCrowdStimulus Out;
    const int64 Published = Recording.NumPublished();
    if (Published <= 0 || !FMath::IsFinite(PictureSeconds)) return Out;
    for (int32 Bucket = 0; Bucket < Buckets; ++Bucket)
    {
        const double FramePos = FMath::Max(0.0, PictureSeconds - DelaySeconds[Bucket]) * SimFrameHz;
        const int64 F0 = FMath::Clamp<int64>(FMath::FloorToInt64(FramePos), 0, Published - 1);
        const int64 F1 = FMath::Min<int64>(F0 + 1, Published - 1);
        const double Alpha = FMath::Clamp(FramePos - double(F0), 0.0, 1.0);
        const FSimFrame& A = Recording.Get(F0);
        const FSimFrame& B = Recording.Get(F1);
        const int32 Count = FMath::Min3(int32(A.CarCount), int32(B.CarCount), SimMaxCars);
        for (int32 I = 0; I < Count; ++I)
        {
            if (B.Status[I].run_state == SIM_RUN_WITHDRAWN) continue;
            const double Speed = FMath::Lerp(FMath::Abs(double(A.Status[I].speed_mps)), FMath::Abs(double(B.Status[I].speed_mps)), Alpha);
            const FVector Position = FMath::Lerp(SimCoords::ToUeLocation(A.Body[I].position),
                SimCoords::ToUeLocation(B.Body[I].position), Alpha);
            const double Weight = FMath::SmoothStep(5.0, 30.0, Speed);
            if (Weight > 0.0 && !Position.ContainsNaN()) Out.Cars[Bucket].Add({Position, Weight});
        }
    }
    return Out;
}

// Smooth in every car position: nothing selects a "nearest car", so nothing pops.
UVenueCrowdAnimation::FReaction UVenueCrowdAnimation::React(const FPerson& Person, const FVenueCrowdStimulus& Stimulus) const
{
    FReaction Out;
    Out.RaiseSign = ((Person.Along ^ -FVector::UpVector) | Person.Across) >= 0.0 ? 1.0 : -1.0;
    Out.Rise = Person.RiseScale;
    double Total = 0.0, Side = 0.0;
    for (const FVenueCrowdStimulus::FCar& Car : Stimulus.Cars[FMath::Min<int32>(Person.Delay, FVenueCrowdStimulus::Buckets - 1)])
    {
        if (Car.Position.ContainsNaN()) continue;
        const FVector D = Car.Position - Person.Hip;
        const double Along = (D | Person.Along) * 0.01, Across = (D | Person.Across) * 0.01;
        // Only cars passing in front: the far side of the circuit must not excite the stand.
        const double Weight = Car.Weight * FMath::Exp(-FMath::Square(Along / 55.0)) * FMath::SmoothStep(-5.0, 10.0, Across)
            * (1.0 - FMath::SmoothStep(60.0, 120.0, Across));
        Total += Weight;
        Side += Weight * Along / FMath::Max(D.Size() * 0.01, 1.0);
    }
    const double Excitement = Person.Gain * (1.0 - FMath::Exp(-1.5 * Total));
    const double Turn = ((FVector::UpVector ^ Person.Across) | Person.Along) >= 0.0 ? 1.0 : -1.0;
    const double Yaw = Turn * std::tanh(1.6 * Side) * Excitement;
    Out.TorsoYaw = 0.55 * Yaw;
    Out.HeadYaw = 0.80 * Yaw;
    if (Person.bCheers)
        Out.Cheer = FMath::SmoothStep(Person.CheerThreshold - 0.15, Person.CheerThreshold + 0.15, Excitement);
    return Out;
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

namespace
{
    // One stand facing +Y with its hips along X, one vertex each for torso, head and a hand.
    struct FReactionRig
    {
        UVenueCrowdMesh* Mesh = NewObject<UVenueCrowdMesh>();
        UVenueCrowdAnimation* Crowd = NewObject<UVenueCrowdAnimation>();
        TArray<FVector> Vertices, Normals;
        TArray<UVenueCrowdAnimation::FMotion> Motions;
        explicit FReactionRig(int32 Count)
        {
            TArray<UVenueCrowdAnimation::FPerson> People;
            TArray<int32> Triangles;
            for (int32 P = 0; P < Count; ++P)
            {
                const FVector Hip(P * 100.0, 0, 0), Neck = Hip + FVector(0, 3, 50), Shoulder = Hip + FVector(20, 0, 45);
                const uint32 Mood = uint32(P) * 2654435761u;
                People.Add({Hip, FVector::ForwardVector, FVector::RightVector, uint8(P % 3),
                    0.6f + 0.4f * ((Mood >> 8) & 255) / 255.f, 0.45f + 0.5f * ((Mood >> 16) & 255) / 255.f, P % 3 == 0});
                const float Phase = P * 0.7f;
                auto Add = [&](const FVector& V, int8 Arm, int8 Part)
                {
                    Triangles.Add(Vertices.Num());
                    Vertices.Add(V); Normals.Add(FVector::RightVector);
                    Motions.Add({Hip, Shoulder, FVector::ForwardVector, FVector::RightVector, Phase, Arm, Neck, P, Part});
                };
                Add(Hip + FVector(10, 12, 40), 0, 0);
                Add(Neck + FVector(0, 11, 12), 0, 1);
                Add(Shoulder + FVector(0, 0, -28), 1, 0);
            }
            Mesh->AddSection(0, Triangles, Vertices, Normals);
            Crowd->SetMesh(Mesh);
            Crowd->SetReactionEnabled(true);
            Crowd->SetPeople(People);
            Crowd->AddSection(0, Vertices, Normals, Motions);
        }
        TArray<FVector> Pose(double T, const FVenueCrowdStimulus& Stimulus)
        {
            Crowd->ApplyPictureTime(T, Stimulus);
            TArray<FVector> Out;
            for (const auto& V : Mesh->GetPose()[0].Positions) Out.Add(FVector(V));
            return Out;
        }
    };
    FVenueCrowdStimulus Cars(std::initializer_list<FVector> Positions, double Weight = 1.0)
    {
        FVenueCrowdStimulus Out;
        for (auto& Bucket : Out.Cars) for (const FVector& P : Positions) Bucket.Add({P, Weight});
        return Out;
    }
    double MaxDelta(const TArray<FVector>& A, const TArray<FVector>& B)
    {
        double Max = 0.0;
        for (int32 I = 0; I < A.Num(); ++I) Max = FMath::Max(Max, FVector::Dist(A[I], B[I]));
        return Max;
    }
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenueCrowdReactionTest, "RaceSpectator.Crowd.Reaction",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FVenueCrowdReactionTest::RunTest(const FString&)
{
    // Neutral: nothing that should not excite the stand may move it.
    {
        FReactionRig Rig(1);
        const TArray<FVector> Idle = Rig.Pose(3.0, FVenueCrowdStimulus());
        auto Neutral = [&](const TCHAR* What, const FVenueCrowdStimulus& S)
        {
            TestTrue(What, MaxDelta(Rig.Pose(3.0, S), Idle) < 1.e-3);
        };
        Neutral(TEXT("Zero weight (stopped car)"), Cars({FVector(500, 3000, 0)}, 0.0));
        Neutral(TEXT("Car 300 m along the straight"), Cars({FVector(30000, 3000, 0)}));
        Neutral(TEXT("Car behind the stand"), Cars({FVector(500, -600, 0)}));
        Neutral(TEXT("Car far across the circuit"), Cars({FVector(500, 50000, 0)}));
        Neutral(TEXT("Non-finite position"), Cars({FVector(std::numeric_limits<double>::quiet_NaN(), 3000, 0)}));
        const FVenueCrowdStimulus Near = Cars({FVector(1500, 3000, 0)});
        TestTrue(TEXT("A passing car moves the person"), MaxDelta(Rig.Pose(3.0, Near), Idle) > 5.0);
        Rig.Crowd->SetReactionEnabled(false);
        Neutral(TEXT("Switched off"), Near);
    }
    // Direction: hands rise and reach toward the track; torso and head turn toward the car.
    {
        FReactionRig Rig(1);
        const TArray<FVector> Idle = Rig.Pose(3.0, FVenueCrowdStimulus());
        const FVenueCrowdStimulus Pack = Cars({FVector(1500, 3000, 0), FVector(1500, 3000, 0), FVector(1500, 3000, 0)});
        const TArray<FVector> Right = Rig.Pose(3.0, Pack);
        TestTrue(TEXT("Raised hand is higher"), Right[2].Z > Idle[2].Z + 60.0);
        TestTrue(TEXT("A cheering person rises"), Right[1].Z > Idle[1].Z + 25.0);
        TestTrue(TEXT("Raised hand is toward the track"), Right[2].Y > Idle[2].Y);
        TestTrue(TEXT("Head turns toward a car on +Along"), Right[1].X > Idle[1].X + 2.0);
        const TArray<FVector> Left = Rig.Pose(3.0, Cars({FVector(-1500, 3000, 0), FVector(-1500, 3000, 0)}));
        TestTrue(TEXT("Head turns the other way for -Along"), Left[1].X < Idle[1].X - 2.0);
    }
    // Continuity: one car sweeping past, two cars swapping nearest, two pulls cancelling.
    {
        FReactionRig Rig(3);
        TArray<FVector> Previous;
        double Worst = 0.0;
        for (int32 Case = 0; Case < 3; ++Case)
        {
            Previous.Reset();
            for (double X = -4000.0; X <= 4000.0; X += 5.0)
            {
                const FVenueCrowdStimulus S = Case == 0 ? Cars({FVector(X, 3000, 0)})
                    : Case == 1 ? Cars({FVector(X, 3000, 0), FVector(-X, 3100, 0)})
                    : Cars({FVector(X, 3000, 0), FVector(-X, 3000, 0)});
                TArray<FVector> Pose = Rig.Pose(3.0, S);
                if (!Previous.IsEmpty()) Worst = FMath::Max(Worst, MaxDelta(Pose, Previous));
                Previous = MoveTemp(Pose);
            }
        }
        AddInfo(FString::Printf(TEXT("Largest step for 5 cm of car travel: %.4f cm"), Worst));
        TestTrue(TEXT("No pops"), Worst < 1.0);
    }
    // Variety, bounds and time independence across a whole stand.
    {
        FReactionRig Rig(60);
        const FBox Bounds = Rig.Crowd->GetConservativeLocalBounds();
        const TArray<FVector> Idle = Rig.Pose(3.0, FVenueCrowdStimulus());
        const FVenueCrowdStimulus One = Cars({FVector(3000, 3000, 0)});
        const TArray<FVector> Active = Rig.Pose(3.0, One);
        int32 Raised = 0;
        TSet<int32> Turns;
        for (int32 P = 0; P < 60; ++P)
        {
            Raised += Active[P * 3 + 2].Z > Idle[P * 3 + 2].Z + 15.0;
            Turns.Add(FMath::RoundToInt32((Active[P * 3 + 1].X - Idle[P * 3 + 1].X) * 2.0));
        }
        TestTrue(FString::Printf(TEXT("Some, not all, raise their arms (%d of 60)"), Raised), Raised >= 8 && Raised <= 24);
        TestTrue(FString::Printf(TEXT("The stand does not turn in lockstep (%d distinct)"), Turns.Num()), Turns.Num() >= 8);
        for (const double CarX : {-2000.0, 3000.0, 8000.0})
            for (const FVector& V : Rig.Pose(7.0, Cars({FVector(CarX, 1500, 0), FVector(CarX, 1500, 0), FVector(CarX, 1500, 0)})))
                TestTrue(TEXT("Reacting vertex stays inside the motion bounds"), Bounds.IsInsideOrOn(V));
        Rig.Pose(15.0, Cars({FVector(100, 3000, 0)}));
        TestTrue(TEXT("Seeking back restores the identical reacting pose"), MaxDelta(Rig.Pose(3.0, One), Active) < 1.e-6);
        const TArray<FVector> Moved = Rig.Pose(3.0, Cars({FVector(3200, 3000, 0)}));
        TestTrue(TEXT("Same time with a newer stimulus is applied"), MaxDelta(Moved, Active) > 0.01);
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
    // The same vertices with one reacting person per 24 and a full field of cars.
    TArray<UVenueCrowdAnimation::FPerson> People;
    for (int32 I = 0; I < Count; ++I)
    {
        const int32 Group = I / 24;
        Motions[I].Person = Group;
        Motions[I].Part = int8(I % 24 >= 6 && I % 24 < 12 && Motions[I].Arm == 0);
        if (I % 24 == 0) People.Add({FVector(Group, 0, 0), FVector::ForwardVector, FVector::RightVector,
            uint8(Group % 3), 1.f, 0.7f, Group % 3 == 0});
    }
    auto* Reacting = NewObject<UVenueCrowdAnimation>();
    auto* ReactingMesh = NewObject<UVenueCrowdMesh>();
    ReactingMesh->AddSection(0, Triangles, Vertices, Normals);
    Reacting->SetMesh(ReactingMesh);
    Reacting->SetReactionEnabled(true);
    Reacting->SetPeople(People);
    Reacting->AddSection(0, Vertices, Normals, Motions);
    FVenueCrowdStimulus Field;
    for (auto& Bucket : Field.Cars) for (int32 C = 0; C < 24; ++C) Bucket.Add({FVector(C * 500.0, 3000.0, 0), 1.0});
    Reacting->ApplyPictureTime(0.0, Field);
    const double ReactStart = FPlatformTime::Seconds();
    for (int32 I = 0; I < Iterations; ++I) Reacting->ApplyPictureTime(I * 0.1 + 1.0, Field);
    AddInfo(FString::Printf(TEXT("Crowd reaction people=%d cars=24 ms=%.3f"),
        People.Num(), (FPlatformTime::Seconds() - ReactStart) * 1000.0 / Iterations));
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
                P.Across == M.Across && P.Phase == M.Phase && P.Arm == M.Arm &&
                P.Neck == M.Neck && P.Person == M.Person && P.Part == M.Part)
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
                const double Radius = M.Arm != 0
                    ? (M.Shoulder - M.Hip).Size() + (Section.Base[I] - M.Shoulder).Size()
                    : M.Part == 1 ? (M.Neck - M.Hip).Size() + (Section.Base[I] - M.Neck).Size()
                    : (Section.Base[I] - M.Hip).Size();
                const FVector Extent(Radius);
                Bounds += M.Hip - Extent;
                Bounds += M.Hip + Extent + FVector(0, 0, RiseCm);
            }
        }
    }
    return Bounds;
}

void UVenueCrowdAnimation::ApplyPictureTime(double Seconds, const FVenueCrowdStimulus& Stimulus)
{
    if (bFrozen) return;
    // The stimulus is part of the key: at the live edge it can change for the same time.
    if (!IsValid(Mesh) || !FMath::IsFinite(Seconds) ||
        (bHasPictureTime && Seconds == LastPictureTime && Stimulus == LastStimulus)) return;
    if (!bHasPictureTime)
    {
        int32 Vertices = 0;
        for (const FSection& Section : Sections) Vertices += Section.Base.Num();
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP crowd animation sections=%d vertices=%d picture-clock"), Sections.Num(), Vertices);
    }
    LastPictureTime = Seconds;
    LastStimulus = Stimulus;
    bHasPictureTime = true;
    TArray<FReaction> Reactions;
    Reactions.SetNum(People.Num());
    if (bReaction)
        for (int32 I = 0; I < People.Num(); ++I) Reactions[I] = React(People[I], Stimulus);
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
            const FReaction Reaction = Reactions.IsValidIndex(M.Person) ? Reactions[M.Person] : FReaction();
            FQuat Body = FQuat(M.Along, Lean) * FQuat(M.Across, Sway);
            if (Reaction.TorsoYaw != 0.0) Body = FQuat(FVector::UpVector, Reaction.TorsoYaw) * Body;
            const bool bHead = M.Part == 1 && Reaction.HeadYaw != 0.0;
            const FQuat Head = bHead ? FQuat(FVector::UpVector, Reaction.HeadYaw) : FQuat::Identity;
            FQuat Arm = FQuat::Identity;
            if (M.Arm != 0)
            {
                const double Angle = 0.16 * FMath::Sin(T * (0.55 + 0.11 * FMath::Sin(P * 1.3)) + P * 3.1 + M.Arm)
                                   + 0.08 * FMath::Sin(T * 0.23 + P * 2.0);
                // Raised arms wave.
                const double Raised = (2.6 + 0.35 * FMath::Sin(T * 7.0 + P * 5.0 + M.Arm)) * Reaction.RaiseSign;
                Arm = FQuat(M.Along, FMath::Lerp(Angle, Raised, Reaction.Cheer));
            }
            for (int32 I = Range.Begin; I < Range.End; ++I)
            {
                FVector Point = Positions[I], Normal = Normals[I];
                if (M.Arm != 0)
                {
                    Point = M.Shoulder + Arm.RotateVector(Point - M.Shoulder);
                    Normal = Arm.RotateVector(Normal);
                }
                else if (bHead)
                {
                    Point = M.Neck + Head.RotateVector(Point - M.Neck);
                    Normal = Head.RotateVector(Normal);
                }
                Positions[I] = M.Hip + Body.RotateVector(Point - M.Hip);
                // Rising from the seat: the waist stays, everything above it goes up.
                if (Reaction.Cheer > 0.0 && Reaction.Rise > 0.0 && (M.Arm != 0 || M.Part == 1 || Section.Base[I].Z > M.Hip.Z + 1.0))
                    Positions[I].Z += RiseCm * Reaction.Cheer * Reaction.Rise;
                Normals[I] = Body.RotateVector(Normal);
            }
        }
    }
    Mesh->SetPose(MoveTemp(NewPose));
}
