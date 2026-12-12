#include "VenueRoadDetail.h"
#include "TrackMesh.h"
#include "RaceSpectator.h"

#include "VenueGlyphs.h"
#include "Engine/World.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"
#include "VenueRubber.h"

namespace
{
    struct FApproach { double TurnIn; double Exterior; int32 FirstBoard; };
    // Distances are measured back from these authored turn-in references,
    // not recommended speeds or an estimate of a car's actual braking point.
    constexpr FApproach Approaches[] = {
        {991.0,-1.0,150}, {1460.0,-1.0,150}, {1845.0,-1.0,100},
        {2007.0,1.0,100}, {2380.0,-1.0,150}, {2848.0,-1.0,100},
        {3300.0,-1.0,150}, {3532.0,1.0,150},
    };
    constexpr double BoardOffsetM=2.65;
    struct FStrip
    {
        TArray<FVector> P,N;
        TArray<int32> Tri;
        TArray<FVector2D> UV;
        void Quad(const FVector& A,const FVector& B,const FVector& C,const FVector& D,
            const FVector& Normal)
        {
            const int32 I=P.Num();
            P.Append({A,B,C,D}); N.Append({Normal,Normal,Normal,Normal});
            Tri.Append({I,I+1,I+2,I,I+2,I+3,I,I+2,I+1,I,I+3,I+2});
        }
    };

    double Unit(uint32 N)
    {
        N^=N>>16; N*=0x7feb352du; N^=N>>15; N*=0x846ca68bu; N^=N>>16;
        return static_cast<double>(N&0xffffu)/65535.0;
    }

}

bool RunVenueRoadDetailTest()
{
    for (const FApproach& A:Approaches)
    {
        if (A.TurnIn-A.FirstBoard<600.0 || A.TurnIn+32.0>3570.0 ||
            FMath::Abs(A.Exterior)!=1.0 || A.FirstBoard%50!=0) { return false; }
    }
    for(int32 I=0;I<VenueRubber::LineCount;++I)
    {
        const int32 J=(I+1)%VenueRubber::LineCount;
        if(!FMath::IsFinite(VenueRubber::LeftWheelRubber[I]) || !FMath::IsFinite(VenueRubber::RightWheelRubber[I])
           || VenueRubber::LeftWheelRubber[I]-VenueRubber::RightWheelRubber[I]<.80f
           || VenueRubber::LeftWheelRubber[I]-VenueRubber::RightWheelRubber[I]>2.40f
           || FMath::Abs(VenueRubber::LeftWheelRubber[I]-VenueRubber::LeftWheelRubber[J])>1.0f
           || FMath::Abs(VenueRubber::RightWheelRubber[I]-VenueRubber::RightWheelRubber[J])>1.0f)
            return false;
    }
    return FMath::IsNearlyEqual(VenueRubber::WheelOffset(0.,true),VenueRubber::WheelOffset(VenueRubber::LineLengthM,true),.00001);
}

// Presentation only: three hazy ridge silhouettes far beyond the venue terrain, so the horizon is
// not a flat grass edge. Distance-faded colours stand in for atmospheric perspective.
static void SpawnDistantRidges(UWorld* World,const FTrackGeometry& Track,UMaterialInterface* Master)
{
    if (!World || !Master || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRidges"))) { return; }
    FVector Centre=FVector::ZeroVector;
    constexpr int32 Samples=64;
    for (int32 I=0; I<Samples; ++I) { Centre+=Track.ToUe(Track.Length*I/Samples,0.0)/Samples; }
    struct FRidge { double Radius,Height; FLinearColor Color; double Phase; };
    const FRidge Ridges[]={
        {1.10e6,0.62e5,FLinearColor(0.150f,0.205f,0.200f),0.7},
        {1.75e6,1.15e5,FLinearColor(0.225f,0.295f,0.335f),2.9},
        {2.50e6,1.55e5,FLinearColor(0.300f,0.375f,0.425f),4.6}};
    FActorSpawnParameters Params;
    Params.Name=TEXT("AoyamaDistantRidges");
    AActor* Actor=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if (!Actor) { return; }
    auto* Mesh=NewObject<UProceduralMeshComponent>(Actor,TEXT("Ridges"));
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Mesh->SetCastShadow(false);
    Actor->SetRootComponent(Mesh); Mesh->RegisterComponent();
    int32 Section=0;
    for (const FRidge& R : Ridges)
    {
        constexpr int32 Segs=288;
        TArray<FVector> P,N; TArray<int32> T;
        for (int32 I=0; I<=Segs; ++I)
        {
            const double A=2.0*UE_PI*I/Segs;
            const double Shape=0.52+0.24*FMath::Sin(2.0*A+R.Phase)+0.14*FMath::Sin(5.0*A+1.7*R.Phase)
                +0.07*FMath::Sin(13.0*A+R.Phase)+0.04*FMath::Sin(31.0*A+2.0*R.Phase);
            const FVector Dir(FMath::Cos(A),FMath::Sin(A),0.0);
            const FVector Base=Centre+Dir*R.Radius;
            P.Add(FVector(Base.X,Base.Y,Centre.Z-40000.0)); N.Add(-Dir);
            P.Add(FVector(Base.X,Base.Y,Centre.Z+R.Height*FMath::Clamp(Shape,0.08,1.0))); N.Add(-Dir);
        }
        for (int32 I=0; I<Segs; ++I)
        {
            const int32 B=2*I;
            T.Append({B,B+1,B+2,B+2,B+1,B+3,B,B+2,B+1,B+2,B+3,B+1});
        }
        Mesh->CreateMeshSection_LinearColor(Section,P,T,N,{}, {},{},false);
        auto* M=UMaterialInstanceDynamic::Create(Master,Mesh);
        M->SetVectorParameterValue(TEXT("BaseColor"),R.Color);
        M->SetScalarParameterValue(TEXT("Roughness"),1.0f);
        M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
        Mesh->SetMaterial(Section++,M);
    }
}

bool SpawnVenueRoadDetail(UWorld* World,const FTrackGeometry& Track)
{
    UMaterialInterface* Master=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
    if (!World || !Master || !RunVenueRoadDetailTest()) { return false; }
    FStrip Signs[3], FlagPole, FlagPanel, FlagBack, CornerPost, CornerPanel, CornerDigit;
    // Marshal flag stations on the outside barrier, roughly every 260 m: a pole, a yellow
    // flag/light panel and a dark backing, facing oncoming traffic. Presentation only.
    int32 FlagStations=0;
    {
        auto Box=[](FStrip& F,const FVector& C,const FVector& Along,const FVector& Across,double HL,double HW,double H0,double H1)
        {
            const FVector A=Along*HL,B=Across*HW;
            const FVector P[8]={C-A-B+FVector(0,0,H0),C+A-B+FVector(0,0,H0),C+A+B+FVector(0,0,H0),C-A+B+FVector(0,0,H0),
                C-A-B+FVector(0,0,H1),C+A-B+FVector(0,0,H1),C+A+B+FVector(0,0,H1),C-A+B+FVector(0,0,H1)};
            F.Quad(P[0],P[1],P[2],P[3],-FVector::UpVector);
            F.Quad(P[4],P[5],P[6],P[7],FVector::UpVector);
            F.Quad(P[0],P[1],P[5],P[4],-Across); F.Quad(P[2],P[3],P[7],P[6],Across);
            F.Quad(P[1],P[2],P[6],P[5],Along); F.Quad(P[3],P[0],P[4],P[7],-Along);
        };
        for (double S=330.0; S<Track.Length-120.0; S+=260.0)
        {
            const FTrackStation F=Track.At(S);
            // Keep clear of the pit complex and the start/finish gantries.
            if (S>3560.0 || S<120.0) { continue; }
            const double T=-(F.WidthRight+15.2+1.6);
            const FVector C=Track.ToUe(S,T,0.0);
            const FVector Along=(Track.ToUe(S+1,T)-Track.ToUe(S-1,T)).GetSafeNormal2D();
            const FVector Across=(Track.ToUe(S,T+1)-C).GetSafeNormal2D();
            Box(FlagPole,C,Along,Across,4.5,4.5,0.0,300.0);
            // The panel stands on the track side of the pole (+Across is left, towards the road for t<0).
            Box(FlagBack,C+Across*7.5,Along,Across,38.0,1.8,190.0,262.0);
            Box(FlagPanel,C+Across*10.5,Along,Across,32.0,0.9,198.0,254.0);
            Box(FlagPanel,C+Across*7.5-Along*0.0,Along,Across,3.0,2.6,150.0,190.0);
            ++FlagStations;
        }
    }
    int32 Boards=0;
    for (const FApproach& A:Approaches)
    {
        for (int32 D=A.FirstBoard; D>=50; D-=50)
        {
            const double S=A.TurnIn-D;
            const FTrackStation F=Track.At(S);
            const double Edge=A.Exterior>0.0 ? F.WidthLeft : F.WidthRight;
            const double T=A.Exterior*(Edge+BoardOffsetM);
            const FVector Centre=Track.ToUe(S,T,0.0);
            const FVector Along=(Track.ToUe(S+1,T)-Track.ToUe(S-1,T)).GetSafeNormal2D();
            const FVector Across=(Track.ToUe(S,T+1)-Centre).GetSafeNormal2D();
            auto P=[&](double Fwd,double X,double Z) { return Centre+100.0*(Along*Fwd+Across*X+FVector(0,0,Z)); };
            // Brackets and panel, with an upstream-facing number.
            Signs[0].Quad(P(0.04,-0.53,0.56),P(0.04,0.53,0.56),P(0.04,0.53,1.44),P(0.04,-0.53,1.44),-Along);
            Signs[1].Quad(P(-0.015,-0.56,0.54),P(-0.015,0.56,0.54),P(-0.015,0.56,1.47),P(-0.015,-0.56,1.47),-Along);
            Signs[2].Quad(P(-0.027,-0.56,0.54),P(-0.027,0.56,0.54),P(-0.027,0.56,0.63),P(-0.027,-0.56,0.63),-Along);
            for (double Side:{-0.39,0.39})
                Signs[0].Quad(P(0.04,Side-0.034,-0.24),P(0.04,Side+0.034,-0.24),
                    P(0.04,Side+0.034,0.58),P(0.04,Side-0.034,0.58),-Along);
            VenueDigits(D,1,0.48,[&](double X0,double X1,double Z0,double Z1) {
                Signs[0].Quad(P(-0.034,-X0,1.04+Z0),P(-0.034,-X1,1.04+Z0),
                    P(-0.034,-X1,1.04+Z1),P(-0.034,-X0,1.04+Z1),-Along);
            });
            ++Boards;
        }
    }


    // Corner number signs: a dark panel with a white number on two posts, beside each turn-in,
    // facing the approaching cars (turns are numbered in lap order).
    int32 CornerSigns=0;
    for (int32 I=0; I<UE_ARRAY_COUNT(Approaches); ++I)
    {
        const FApproach& A=Approaches[I];
        const double S=A.TurnIn+8.0;
        const FTrackStation F=Track.At(S);
        const double Edge=A.Exterior>0.0 ? F.WidthLeft : F.WidthRight;
        const double T=A.Exterior*(Edge+5.4);
        const FVector Centre=Track.ToUe(S,T,0.0);
        const FVector Along=(Track.ToUe(S+1,T)-Track.ToUe(S-1,T)).GetSafeNormal2D();
        const FVector Across=(Track.ToUe(S,T+1)-Centre).GetSafeNormal2D();
        auto P=[&](double Fwd,double X,double Z) { return Centre+100.0*(Along*Fwd+Across*X+FVector(0,0,Z)); };
        for (double Side:{-0.85,0.85})
            for (double Fwd:{-0.05,0.05})
                CornerPost.Quad(P(Fwd,Side-0.04,0.0),P(Fwd,Side+0.04,0.0),P(Fwd,Side+0.04,3.1),P(Fwd,Side-0.04,3.1),-Along);
        CornerPanel.Quad(P(-0.06,-1.05,2.0),P(-0.06,1.05,2.0),P(-0.06,1.05,3.3),P(-0.06,-1.05,3.3),-Along);
        CornerPanel.Quad(P(0.06,1.05,2.0),P(0.06,-1.05,2.0),P(0.06,-1.05,3.3),P(0.06,1.05,3.3),Along);
        VenueDigits(I+1,1,0.95,[&](double X0,double X1,double Z0,double Z1) {
            CornerDigit.Quad(P(-0.075,-X0,2.65+Z0),P(-0.075,-X1,2.65+Z0),
                P(-0.075,-X1,2.65+Z1),P(-0.075,-X0,2.65+Z1),-Along);
        });
        ++CornerSigns;
    }

    // Track-side people: marshals at the flag stations and crews in front of the garages and on the
    // pit wall. Simple boxy figures (legs, torso, arms, head) in team colours; presentation only.
    FStrip PLegs, PSkin, PHair, PShirt[6];
    int32 People=0, PitBoards=0;
    {
        auto Box=[](FStrip& F,const FVector& C,const FVector& Along,const FVector& Across,double HL,double HW,double H0,double H1)
        {
            const FVector A=Along*HL,B=Across*HW;
            const FVector P[8]={C-A-B+FVector(0,0,H0),C+A-B+FVector(0,0,H0),C+A+B+FVector(0,0,H0),C-A+B+FVector(0,0,H0),
                C-A-B+FVector(0,0,H1),C+A-B+FVector(0,0,H1),C+A+B+FVector(0,0,H1),C-A+B+FVector(0,0,H1)};
            F.Quad(P[0],P[1],P[2],P[3],-FVector::UpVector);
            F.Quad(P[4],P[5],P[6],P[7],FVector::UpVector);
            F.Quad(P[0],P[1],P[5],P[4],-Across); F.Quad(P[2],P[3],P[7],P[6],Across);
            F.Quad(P[1],P[2],P[6],P[5],Along); F.Quad(P[3],P[0],P[4],P[7],-Along);
        };
        // Facing: Face is the horizontal direction the person looks towards (unit).
        auto Person=[&](const FVector& Foot,FVector Face,int32 Shirt,double Scale,uint32 Key)
        {
            Face.Z=0.0; Face=Face.GetSafeNormal();
            const double Yaw=(Unit(Key+3)-0.5)*0.7;
            Face=FVector(Face.X*FMath::Cos(Yaw)-Face.Y*FMath::Sin(Yaw),Face.X*FMath::Sin(Yaw)+Face.Y*FMath::Cos(Yaw),0.0);
            const FVector Side=FVector::CrossProduct(FVector::UpVector,Face);
            const double K=Scale*(0.95+0.1*Unit(Key+9));
            const double Stride=1.5+3.5*Unit(Key+21);
            for (const double Leg:{-1.0,1.0})
                Box(PLegs,Foot+Side*Leg*9.0*K+Face*Leg*Stride*0.4,Face,Side,6.5*K,6.2*K,0.0,86.0*K);
            Box(PShirt[Shirt],Foot,Face,Side,10.0*K,19.0*K,86.0*K,146.0*K);
            for (const double Arm:{-1.0,1.0})
            {
                const double Raise=(Unit(Key+33+(Arm>0?1:0))<0.2) ? 18.0 : 0.0;
                Box(PShirt[Shirt],Foot+Side*Arm*23.5*K+Face*Raise*0.5,Face,Side,5.0*K,4.8*K,78.0*K+Raise*K,142.0*K+Raise*K);
                Box(PSkin,Foot+Side*Arm*23.5*K+Face*Raise*0.5,Face,Side,4.0*K,3.8*K,70.0*K+Raise*K,78.0*K+Raise*K);
            }
            Box(PSkin,Foot+FVector(0,0,0),Face,Side,8.5*K,8.0*K,146.0*K,168.0*K);
            Box(PHair,Foot-Face*1.0,Face,Side,9.0*K,8.6*K,162.0*K,172.0*K);
            ++People;
        };
        // Marshals: orange overalls beside every flag pole, two at the busier posts.
        int32 Post=0;
        for (double S=330.0; S<Track.Length-120.0; S+=260.0,++Post)
        {
            if (S>3560.0 || S<120.0) { continue; }
            const FTrackStation F=Track.At(S);
            const double T=-(F.WidthRight+15.2+1.5);
            const FVector C=Track.ToUe(S,T,0.0);
            const FVector Along=(Track.ToUe(S+1,T)-Track.ToUe(S-1,T)).GetSafeNormal2D();
            const FVector Across=(Track.ToUe(S,T+1)-C).GetSafeNormal2D();
            Person(C+Along*95.0,Across,0,1.0,9000u+Post*17u);
            if (Post%2==0) { Person(C-Along*150.0,Across+Along*0.3,0,0.98,9100u+Post*23u); }
        }
        // Pit crews between the lane and the garage doors, and engineers behind the pit wall.
        constexpr double BoxFirst=3820.0,BoxSpacing=15.0,BoxT=20.0;
        for (int32 Bay=0; Bay<24; ++Bay)
        {
            const double S=FMath::Fmod(BoxFirst+BoxSpacing*Bay,Track.Length);
            const int32 Team=Bay%5+1;
            const int32 Crew=2+(Bay%3==0 ? 1 : 0);
            for (int32 I=0; I<Crew; ++I)
            {
                const uint32 Key=12000u+Bay*31u+I*7u;
                const double Off=(I-0.5*(Crew-1))*1.6+(Unit(Key)-0.5)*0.5;
                const FVector C=Track.ToUe(S+Off,BoxT+3.3+0.5*Unit(Key+5),0.0);
                const FVector Toward=(Track.ToUe(S+Off,BoxT-3.0)-C).GetSafeNormal2D();
                Person(C,Toward,Team,1.0,Key);
            }
            {
                // Spare tyre stack beside each box (three black tyres, slightly offset) and a pit-wall
                // number board for every box, facing the approaching cars.
                const FVector Along=(Track.ToUe(S+1,BoxT+3.0)-Track.ToUe(S-1,BoxT+3.0)).GetSafeNormal2D();
                const FVector Cross=FVector::CrossProduct(FVector::UpVector,Along);
                const FVector Stack=Track.ToUe(S+4.4,BoxT+3.9,0.0);
                for (int32 Ty=0; Ty<3; ++Ty)
                    Box(PLegs,Stack+Along*(Ty%2?6.0:-4.0),Along,Cross,34.0,34.0,Ty*24.0,Ty*24.0+23.0);
                const FTrackStation F=Track.At(S);
                const double T=F.WidthLeft+2.25+1.1;
                const FVector Wall=Track.ToUe(S-3.0,T,0.0);
                const FVector WAlong=(Track.ToUe(S-2,T)-Track.ToUe(S-4,T)).GetSafeNormal2D();
                const FVector WCross=FVector::CrossProduct(FVector::UpVector,WAlong);
                Box(PLegs,Wall+WCross*0.0,WAlong,WCross,3.0,60.0,0.0,165.0);
                Box(PShirt[3],Wall,WAlong,WCross,3.6,52.0,115.0,215.0);
                Box(PHair,Wall-WAlong*3.9,WAlong,WCross,0.6,36.0,128.0,200.0);
                VenueDigits(Bay+1,1,0.62,[&](double X0,double X1,double Z0,double Z1) {
                    // Number on the upstream face, readable by cars approaching the box.
                    const FVector Base=Wall-WAlong*4.7;
                    PShirt[3].Quad(Base+WCross*X0*100.0+FVector(0,0,164.0+Z0*100.0),Base+WCross*X1*100.0+FVector(0,0,164.0+Z0*100.0),
                        Base+WCross*X1*100.0+FVector(0,0,164.0+Z1*100.0),Base+WCross*X0*100.0+FVector(0,0,164.0+Z1*100.0),-WAlong);
                });
                ++PitBoards;
            }
            if (Bay%3==1)
            {
                const FTrackStation F=Track.At(S);
                const double T=F.WidthLeft+2.25+0.95;
                const FVector C=Track.ToUe(S,T,0.0);
                Person(C,(Track.ToUe(S,T-4.0)-C).GetSafeNormal2D(),Team,1.0,15000u+Bay*13u);
            }
        }
    }

    FActorSpawnParameters Params;
    Params.Name=TEXT("AoyamaRoadDetail");
    AActor* Actor=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if (!Actor) { return false; }
    auto* Mesh=NewObject<UProceduralMeshComponent>(Actor,TEXT("RoadDetail"));
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Actor->SetRootComponent(Mesh); Mesh->RegisterComponent();
    int32 Section=0;
    auto Add=[&](const FStrip& F,const FLinearColor& Color) {
        Mesh->CreateMeshSection_LinearColor(Section,F.P,F.Tri,F.N,{}, {},{},false);
        auto* M=UMaterialInstanceDynamic::Create(Master,Mesh);
        M->SetVectorParameterValue(TEXT("BaseColor"),Color);
        M->SetScalarParameterValue(TEXT("Roughness"),0.91f);
        M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
        Mesh->SetMaterial(Section++,M);
    };
    Add(PLegs,FLinearColor(0.025f,0.030f,0.050f));
    Add(PSkin,FLinearColor(0.34f,0.20f,0.13f));
    Add(PHair,FLinearColor(0.012f,0.010f,0.010f));
    {
        const FLinearColor Shirts[6]={FLinearColor(0.80f,0.19f,0.01f),FLinearColor(0.02f,0.07f,0.50f),
            FLinearColor(0.50f,0.02f,0.02f),FLinearColor(0.70f,0.70f,0.66f),FLinearColor(0.02f,0.30f,0.28f),
            FLinearColor(0.70f,0.52f,0.02f)};
        for (int32 I=0; I<6; ++I) { Add(PShirt[I],Shirts[I]); }
    }
    Add(FlagPole,FLinearColor(0.30f,0.31f,0.33f));
    Add(FlagBack,FLinearColor(0.025f,0.028f,0.032f));
    Add(FlagPanel,FLinearColor(0.62f,0.46f,0.015f));
    Add(CornerPost,FLinearColor(0.30f,0.31f,0.33f));
    Add(CornerPanel,FLinearColor(0.02f,0.05f,0.12f));
    Add(CornerDigit,FLinearColor(0.82f,0.82f,0.78f));
    Add(Signs[0],FLinearColor(0.05f,0.07f,0.08f));
    Add(Signs[1],FLinearColor(0.72f,0.72f,0.66f));
    Add(Signs[2],FLinearColor(0.019f,0.25f,0.27f));
    SpawnDistantRidges(World,Track,Master);
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP road detail braking_boards=%d people=%d corner_signs=%d"),
        Boards,People,CornerSigns);
    return true;
}
