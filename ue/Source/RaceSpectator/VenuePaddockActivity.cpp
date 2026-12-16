#include "VenuePaddockActivity.h"

#include "AthleteKinematics.h"
#include "TrackMesh.h"
#include "VenueScene.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

namespace PaddockPlan
{
namespace
{
    // A closed loop walked at constant speed, optionally waiting at two points.
    struct FRoute
    {
        TArray<FVector2D> Points; // sampled, rounded corners
        TArray<double> Distance;  // cumulative, same count, plus the closing length
        double Length = 0.;
        TArray<double> Stops;     // distances along the loop
        double Wait = 0., Period = 1., Phase = 0.;

        FVector2D At(double D) const
        {
            D = FMath::Fmod(D, Length);
            if (D < 0.) D += Length;
            int32 Lo = 0, Hi = Points.Num() - 1;
            while (Lo < Hi)
            {
                const int32 Mid = (Lo + Hi + 1) / 2;
                if (Distance[Mid] <= D) Lo = Mid; else Hi = Mid - 1;
            }
            const int32 Next = (Lo + 1) % Points.Num();
            const double End = Next ? Distance[Next] : Length;
            return FMath::Lerp(Points[Lo], Points[Next], End > Distance[Lo] ? (D - Distance[Lo]) / (End - Distance[Lo]) : 0.);
        }

        // Where the walker is at a time, how far it has walked and how much it is striding.
        void Sample(double Seconds, double& D, double& Walked, double& Stride) const
        {
            const double Moving = Period - Wait * Stops.Num(), Speed = Length / Moving;
            const double Total = Seconds + Phase;
            const double Loops = FMath::FloorToDouble(Total / Period);
            double Left = Total - Loops * Period, Here = 0.;
            Stride = 1.;
            for (const double Stop : Stops)
            {
                const double Travel = (Stop - Here) / Speed;
                if (Left < Travel) break;
                Left -= Travel;
                Here = Stop;
                if (Left < Wait)
                {
                    D = Stop;
                    Walked = Loops * Length + Stop;
                    Stride = 1. - FMath::SmoothStep(0., 0.4, FMath::Min(Left, Wait - Left));
                    return;
                }
                Left -= Wait;
            }
            D = Here + Left * Speed;
            Walked = Loops * Length + D;
        }
    };

    FRoute Loop(std::initializer_list<FVector2D> Corners, double Period, double Phase, double Wait, std::initializer_list<int32> WaitAt)
    {
        const TArray<FVector2D> C(Corners);
        FRoute R;
        R.Period = Period;
        R.Phase = Phase;
        R.Wait = Wait;
        TArray<int32> CornerSample;
        for (int32 I = 0; I < C.Num(); ++I)
        {
            const FVector2D P = C[I], In = C[(I + C.Num() - 1) % C.Num()], Out = C[(I + 1) % C.Num()];
            const double Radius = FMath::Min3(1.0, (P - In).Size() * 0.5, (Out - P).Size() * 0.5);
            const FVector2D A = P + (In - P).GetSafeNormal() * Radius, B = P + (Out - P).GetSafeNormal() * Radius;
            for (int32 K = 0; K <= 8; ++K)
            {
                const double U = K / 8.;
                R.Points.Add(FMath::Lerp(FMath::Lerp(A, P, U), FMath::Lerp(P, B, U), U));
                if (K == 4) CornerSample.Add(R.Points.Num() - 1);
            }
        }
        for (int32 I = 0; I < R.Points.Num(); ++I)
        {
            R.Distance.Add(R.Length);
            R.Length += (R.Points[(I + 1) % R.Points.Num()] - R.Points[I]).Size();
        }
        for (const int32 Corner : WaitAt) R.Stops.Add(R.Distance[CornerSample[Corner]]);
        return R;
    }

    const TArray<FRoute>& Routes()
    {
        static const TArray<FRoute> Built = {
            // Tyre trolley between the empty bay and the racks, pausing at each end.
            Loop({{3886.0, 58.5}, {3904.8, 58.5}, {3904.8, 64.5}, {3886.0, 64.5}}, 40., 0., 6., {1, 3}),
            // Trolley loading behind the transporter.
            Loop({{3862.0, 67.6}, {3879.5, 67.6}, {3879.5, 68.9}, {3862.0, 68.9}}, 44., 11., 8., {1}),
            Loop({{3862.0, 57.2}, {3871.0, 57.2}, {3871.0, 63.0}, {3862.0, 63.0}}, 26., 3., 0., {}),
            Loop({{3886.0, 66.4}, {3903.0, 66.4}, {3903.0, 68.8}, {3886.0, 68.8}}, 34., 19., 0., {}),
            Loop({{3907.0, 63.5}, {3915.0, 63.5}, {3915.0, 68.5}, {3907.0, 68.5}}, 22., 7., 0., {}),
        };
        return Built;
    }

    constexpr double TrolleyAheadM = 1.0;
}

FAgent Person(int32 Index, double Seconds)
{
    FAgent Out;
    if (Index < 5)
    {
        const FRoute& R = Routes()[Index];
        double D = 0.;
        R.Sample(Seconds, D, Out.Walked, Out.Stride);
        Out.At = R.At(D);
        Out.Facing = (R.At(D + 0.35) - R.At(D - 0.35)).GetSafeNormal();
        return Out;
    }
    // Stationary workers: transporter rear door, beside the cab, at the racks.
    const int32 W = Index - 5;
    static const FVector2D Stand[] = {{3880.0, 66.5}, {3875.6, 58.0}, {3910.0, 58.6}};
    static const FVector2D Look[] = {{0., -1.}, {1., 0.}, {0., -1.}};
    static const double Period[] = {9., 7., 11.};
    Out.Work = FMath::Sin(Seconds * 2. * UE_PI / Period[W] + W * 2.1);
    Out.At = Stand[W] + FVector2D(W == 0 ? 0.4 * FMath::Sin(Seconds * 2. * UE_PI / 18.) : 0., 0.);
    Out.Facing = Look[W];
    return Out;
}

FVector2D TrolleyCentre(int32 Trolley, double Seconds)
{
    const FRoute& R = Routes()[Trolley];
    double D = 0., Walked = 0., Stride = 0.;
    R.Sample(Seconds, D, Walked, Stride);
    return R.At(D + TrolleyAheadM);
}

TArray<FBox2D> Obstacles()
{
    // Mirrors the yard built in VenueFacilities.cpp: bay 4 transporter, bay 6 racks and cart,
    // and the perimeter wall behind the team offices, which crosses the near side of the yard.
    return {
        FBox2D({3877.4, 55.8}, {3882.6, 65.8}),
        FBox2D({3906.6, 56.6}, {3913.4, 57.8}),
        FBox2D({3909.0, 61.6}, {3911.0, 62.5}),
        FBox2D({3857.0, 55.5}, {3918.0, 56.1}),
    };
}
}

namespace
{
    constexpr double YardS0 = 3857.0, YardS1 = 3918.0, YardT0 = 52.6, YardT1 = 70.0, GridStep = 1.0;
    enum EPaint { Overall, Shirt, Hair, Skin, Metal, HiVis, Paints };
    const FLinearColor PaintColor[Paints] = {
        {0.05f, 0.07f, 0.13f}, {0.45f, 0.08f, 0.04f}, {0.012f, 0.012f, 0.014f},
        {0.55f, 0.30f, 0.20f}, {0.14f, 0.15f, 0.16f}, {0.85f, 0.45f, 0.02f}};
}

FVector UVenuePaddockActivity::FGround::At(double S, double T) const
{
    const int32 NS = FMath::RoundToInt32((YardS1 - YardS0) / GridStep), NT = FMath::CeilToInt32((YardT1 - YardT0) / GridStep);
    const double X = FMath::Clamp((S - YardS0) / GridStep, 0., double(NS)), Y = FMath::Clamp((T - YardT0) / GridStep, 0., double(NT));
    const int32 I = FMath::Min(FMath::FloorToInt32(X), NS - 1), J = FMath::Min(FMath::FloorToInt32(Y), NT - 1);
    auto H = [&](int32 A, int32 B) { return Height[B * (NS + 1) + A]; };
    FVector P = Origin + Along * ((S - YardS0) * 100.) + Across * (T * 100.);
    P.Z = FMath::Lerp(FMath::Lerp(H(I, J), H(I + 1, J), X - I), FMath::Lerp(H(I, J + 1), H(I + 1, J + 1), X - I), Y - J) + 2.;
    return P;
}

void UVenuePaddockActivity::Build(const FTrackGeometry& Track, const FVenueScene& Scene, USceneComponent* Parent, UMaterialInterface* Master)
{
    bFrozen = FParse::Param(FCommandLine::Get(), TEXT("SimAppFreezeCrowd"));
    Ground.Origin = Track.ToUe(YardS0, 0., 0.);
    Ground.Along = (Track.ToUe(YardS1, 0., 0.) - Ground.Origin).GetSafeNormal2D();
    Ground.Across = (Track.ToUe(YardS0, 1., 0.) - Ground.Origin).GetSafeNormal2D();
    const int32 NS = FMath::RoundToInt32((YardS1 - YardS0) / GridStep), NT = FMath::CeilToInt32((YardT1 - YardT0) / GridStep);
    double Low = TNumericLimits<double>::Max(), High = -TNumericLimits<double>::Max();
    for (int32 J = 0; J <= NT; ++J)
        for (int32 I = 0; I <= NS; ++I)
        {
            const FVector P = Track.ToUe(YardS0 + I * GridStep, YardT0 + J * GridStep, 0.);
            const double Z = Scene.Height(P.X, P.Y);
            Ground.Height.Add(Z);
            Low = FMath::Min(Low, Z);
            High = FMath::Max(High, Z);
        }

    Mesh = NewObject<UVenueCrowdMesh>(GetOwner(), TEXT("PaddockStaff"));
    Mesh->SetupAttachment(Parent);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    TArray<FVenueCrowdSectionPose> Sections;
    TArray<TArray<int32>> Indices;
    Emit(0., Sections, &Indices);
    FBox Bounds(ForceInit);
    for (const double S : {YardS0, YardS1})
        for (const double T : {YardT0, YardT1})
        {
            FVector P = Ground.At(S, T);
            P.Z = Low - 10.;
            Bounds += P;
            P.Z = High + 240.;
            Bounds += P;
        }
    for (int32 I = 0; I < Sections.Num(); ++I)
    {
        Mesh->AddSection(Sections[I].Index, Indices[I], Sections[I].Positions, Sections[I].Normals);
        UMaterialInstanceDynamic* M = UMaterialInstanceDynamic::Create(Master, Mesh);
        M->SetVectorParameterValue(TEXT("BaseColor"), PaintColor[Sections[I].Index]);
        M->SetScalarParameterValue(TEXT("Roughness"), 0.85f);
        M->SetScalarParameterValue(TEXT("Metallic"), 0.0f);
        Mesh->SetMaterial(Sections[I].Index, M);
    }
    Mesh->SetMotionBounds(Bounds.ExpandBy(50.));
    Mesh->RegisterComponent();
    ApplyPictureTime(0.);
}

// Fixed topology: every call emits the same parts in the same order, only moved.
void UVenuePaddockActivity::Emit(double Seconds, TArray<FVenueCrowdSectionPose>& Sections, TArray<TArray<int32>>* Indices) const
{
    Sections.Reset();
    for (int32 I = 0; I < Paints; ++I) Sections.Add({I, {}, {}});
    if (Indices) Indices->SetNum(Paints);

    // A tapered six-sided limb from A to B (cm).
    auto Limb = [&](int32 Paint, const FVector& A, const FVector& B, double R0, double R1)
    {
        const FVector Axis = (B - A).GetSafeNormal();
        FVector X = FVector::CrossProduct(Axis, FMath::Abs(Axis.Z) < .9 ? FVector::UpVector : FVector::ForwardVector).GetSafeNormal();
        const FVector Y = FVector::CrossProduct(Axis, X);
        auto Ray = [&](int32 I) { return X * FMath::Cos(I * UE_PI / 3.) + Y * FMath::Sin(I * UE_PI / 3.); };
        auto Quad = [&](const FVector& P, const FVector& Q, const FVector& R, const FVector& S, const FVector& N)
        {
            FVenueCrowdSectionPose& Out = Sections[Paint];
            const int32 Base = Out.Positions.Num();
            Out.Positions.Append({P, Q, R, S});
            Out.Normals.Append({N, N, N, N});
            if (Indices) (*Indices)[Paint].Append({Base, Base + 1, Base + 2, Base, Base + 2, Base + 3,
                Base, Base + 2, Base + 1, Base, Base + 3, Base + 2});
        };
        for (int32 I = 0; I < 6; ++I)
        {
            const FVector L = Ray(I), R = Ray(I + 1);
            Quad(A + L * R0, A + R * R0, B + R * R1, B + L * R1, (L + R).GetSafeNormal());
        }
        for (int32 I = 0; I < 6; I += 2)
        {
            Quad(A, A + Ray(I) * R0, A + Ray(I + 1) * R0, A + Ray(I + 2) * R0, -Axis);
            Quad(B, B + Ray(I) * R1, B + Ray(I + 1) * R1, B + Ray(I + 2) * R1, Axis);
        }
    };

    for (int32 Index = 0; Index < PaddockPlan::People; ++Index)
    {
        const PaddockPlan::FAgent Agent = PaddockPlan::Person(Index, Seconds);
        const FVector Foot = Ground.At(Agent.At.X, Agent.At.Y);
        const FVector Face = (Ground.Along * Agent.Facing.X + Ground.Across * Agent.Facing.Y).GetSafeNormal2D();
        const FVector Side = FVector::CrossProduct(FVector::UpVector, Face), Up = FVector::UpVector;
        const bool bPush = Index < PaddockPlan::Trolleys;
        // The racks worker bends and lifts; the others shift and reach.
        const double Bend = Index == 7 ? 0.5 + 0.5 * Agent.Work : 0.;
        const RaceAnatomy::FStride Gait[2] = {
            RaceAnatomy::Footstep(Agent.Walked * 100., 0, Agent.Stride),
            RaceAnatomy::Footstep(Agent.Walked * 100., 1, Agent.Stride)};
        const FVector Hip = Foot + Up * (86. - 18. * Bend + Gait[0].Rise * 0.5) - Face * (12. * Bend);
        const FVector Chest = Hip + Up * (50. - 16. * Bend) + Face * (3. + 38. * Bend + (bPush ? 9. : 0.));
        for (int32 Leg = 0; Leg < 2; ++Leg)
        {
            const double S = Leg ? 1. : -1.;
            const FVector Ankle = Foot + Side * (S * 11.) + Face * Gait[Leg].Reach + Up * (9. + Gait[Leg].Lift);
            const FVector Knee = (Hip + Side * (S * 9.) + Ankle) * 0.5 + Face * (7. + 0.4 * Gait[Leg].Lift + 14. * Bend);
            Limb(Overall, Hip + Side * (S * 9.), Knee, 9., 7.5);
            Limb(Overall, Knee, Ankle, 7.5, 6.);
            Limb(Hair, Ankle - Up * 4. - Face * 5., Ankle - Up * 5. + Face * 17., 6., 4.5);
        }
        Limb(Shirt, Hip - Up * 4., Chest, 13., 17.);
        Limb(HiVis, FMath::Lerp(Hip, Chest, 0.55), FMath::Lerp(Hip, Chest, 0.75), 16.8, 17.6);
        const FVector Neck = Chest + Up * 6. + Face * (5. * Bend);
        Limb(Skin, Neck, Neck + Up * 17. + Face * 2., 8., 9.5);
        Limb(Shirt, Neck + Up * 16. + Face * 2., Neck + Up * 22. + Face * 2., 10.5, 7.);
        for (int32 Hand = 0; Hand < 2; ++Hand)
        {
            const double S = Hand ? 1. : -1.;
            const FVector Shoulder = Chest + Side * (S * 20.) - Up * 3.;
            FVector Wrist;
            if (bPush) Wrist = Foot + Side * (S * 17.) + Face * 42. + Up * 92.;
            else if (Index >= 5 && Index < 7) Wrist = Shoulder + Face * (30. + 8. * Agent.Work) - Up * (18. - (Hand ? 22. : 6.) * Agent.Work);
            else if (Index == 7) Wrist = Shoulder + Face * 22. - Up * 46.;
            else Wrist = Shoulder + Face * (-Gait[Hand].Reach * 0.6) - Up * 52.;
            const FVector Elbow = (Shoulder + Wrist) * 0.5 + Side * (S * 9.) - Face * 4.;
            Limb(Shirt, Shoulder, Elbow, 6.5, 5.);
            Limb(Shirt, Elbow, Wrist, 5., 4.);
            Limb(Skin, Wrist, Wrist + (Wrist - Elbow).GetSafeNormal() * 9., 4., 3.);
        }
    }

    for (int32 Trolley = 0; Trolley < PaddockPlan::Trolleys; ++Trolley)
    {
        const FVector2D At = PaddockPlan::TrolleyCentre(Trolley, Seconds);
        const PaddockPlan::FAgent Pusher = PaddockPlan::Person(Trolley, Seconds);
        const FVector Centre = Ground.At(At.X, At.Y), Up = FVector::UpVector;
        FVector Face = (Centre - Ground.At(Pusher.At.X, Pusher.At.Y)).GetSafeNormal2D();
        const FVector Side = FVector::CrossProduct(Up, Face);
        Limb(Metal, Centre + Up * 30. - Face * 52., Centre + Up * 30. + Face * 52., 9., 9.);
        for (const double X : {-1., 1.})
        {
            Limb(Metal, Centre + Side * (X * 26.) + Up * 30. - Face * 55., Centre + Side * (X * 19.) + Up * 92. - Face * 60., 2.5, 2.5);
            for (const double Y : {-1., 1.})
                Limb(Hair, Centre + Face * (Y * 38.) + Side * (X * 24.) + Up * 11., Centre + Face * (Y * 38.) + Side * (X * 34.) + Up * 11., 11., 11.);
        }
        if (Trolley == 0)
        {
            // Two tyres stacked flat.
            for (int32 Tyre = 0; Tyre < 2; ++Tyre)
                Limb(Hair, Centre + Up * (40. + 30. * Tyre), Centre + Up * (68. + 30. * Tyre), 33., 33.);
        }
        else
        {
            Limb(HiVis, Centre + Up * 40. - Face * 24., Centre + Up * 74. - Face * 24., 26., 26.);
            Limb(Overall, Centre + Up * 40. + Face * 27., Centre + Up * 66. + Face * 27., 25., 25.);
        }
    }
}

void UVenuePaddockActivity::ApplyPictureTime(double Seconds)
{
    if (bFrozen) Seconds = 0.;
    if (!IsValid(Mesh) || !FMath::IsFinite(Seconds) || (bPosed && Seconds == LastSeconds)) return;
    LastSeconds = Seconds;
    bPosed = true;
    auto Pose = MakeShared<FVenueCrowdPose, ESPMode::ThreadSafe>();
    Emit(Seconds, *Pose, nullptr);
    Mesh->SetPose(MoveTemp(Pose));
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

namespace
{
    double Clearance(const FVector2D& P, const TArray<FBox2D>& Boxes)
    {
        double Best = 1.e9;
        for (const FBox2D& Box : Boxes) Best = FMath::Min(Best, FMath::Sqrt(Box.ComputeSquaredDistanceToPoint(P)));
        return Best;
    }
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenuePaddockRouteTest, "RaceSpectator.Paddock.Routes",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FVenuePaddockRouteTest::RunTest(const FString&)
{
    constexpr double BodyM = 0.35, TrolleyM = 0.6, GapM = 0.3;
    const TArray<FBox2D> Boxes = PaddockPlan::Obstacles();
    // The checker itself must reject a point inside and one too close.
    TestTrue(TEXT("Checker rejects a walker on the office side of the wall"), Clearance({3890.0, 55.8}, Boxes) < BodyM + GapM);
    TestTrue(TEXT("Checker rejects a route through the transporter"), Clearance({3880.0, 60.0}, Boxes) < BodyM + GapM);
    TestTrue(TEXT("Checker rejects a point 0.29 m clear of a body"), Clearance({3882.6 + BodyM + 0.29, 60.0}, Boxes) < BodyM + GapM);
    double Obstacle = 1.e9, Apart = 1.e9, Edge = 1.e9, Jump = 0.;
    TArray<FVector2D> Previous;
    for (int32 Step = 0; Step <= 3600 * 30; ++Step)
    {
        const double T = Step / 30.;
        TArray<FVector2D> Spots;
        TArray<double> Radius;
        for (int32 I = 0; I < PaddockPlan::People; ++I) { Spots.Add(PaddockPlan::Person(I, T).At); Radius.Add(BodyM); }
        for (int32 I = 0; I < PaddockPlan::Trolleys; ++I) { Spots.Add(PaddockPlan::TrolleyCentre(I, T)); Radius.Add(TrolleyM); }
        for (int32 I = 0; I < Spots.Num(); ++I)
        {
            Obstacle = FMath::Min(Obstacle, Clearance(Spots[I], Boxes) - Radius[I]);
            Edge = FMath::Min3(Edge, FMath::Min(Spots[I].X - 3857.5, 3917.5 - Spots[I].X), FMath::Min(Spots[I].Y - 56.1, 70.1 - Spots[I].Y));
            if (!Previous.IsEmpty()) Jump = FMath::Max(Jump, FVector2D::Distance(Spots[I], Previous[I]));
            for (int32 J = 0; J < I; ++J)
            {
                // A pusher and its own trolley are meant to be close.
                if (I >= PaddockPlan::People && J == I - PaddockPlan::People) continue;
                Apart = FMath::Min(Apart, FVector2D::Distance(Spots[I], Spots[J]) - Radius[I] - Radius[J]);
            }
        }
        Previous = MoveTemp(Spots);
    }
    AddInfo(FString::Printf(TEXT("obstacle=%.2f apart=%.2f edge=%.2f jump=%.3f"), Obstacle, Apart, Edge, Jump));
    TestTrue(TEXT("Nothing comes within 0.3 m of a solid object"), Obstacle >= GapM);
    TestTrue(TEXT("Staff and trolleys never overlap"), Apart >= 0.05);
    TestTrue(TEXT("Everything stays inside the yard"), Edge >= 0.0);
    TestTrue(TEXT("No teleporting between frames"), Jump < 0.15);
    // Pure function of time.
    const FVector2D First = PaddockPlan::Person(0, 123.4).At;
    PaddockPlan::Person(0, 500.0);
    TestTrue(TEXT("Same time gives the same place"), PaddockPlan::Person(0, 123.4).At == First);
    return true;
}
#endif
