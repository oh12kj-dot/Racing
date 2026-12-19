#include "VenueRoadDetail.h"
#include "VenueScene.h"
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
    // Mount both legs behind the actual exported wall, including curved
    // sections where a fixed offset from the white line is not safe.
    bool CornerAnchor(const FTrackGeometry& Track, double S, bool bLeft, FVector& Centre, FVector& Along)
    {
        for (const FVenueWall& Wall:Track.VenueWalls)
        {
            const auto& Points=Wall.Points;
            if (Wall.bLeft!=bLeft || Points.Num()<2 || S<Points[0].S || S>Points.Last().S) continue;
            int32 Lo=0,Hi=Points.Num()-1;
            while (Hi-Lo>1)
            {
                const int32 Mid=(Lo+Hi)/2;
                if (Points[Mid].S<=S) Lo=Mid; else Hi=Mid;
            }
            const auto& A=Points[Lo];
            const auto& B=Points[Hi];
            const double T=(S-A.S)/(B.S-A.S);
            const FVector3d In=FMath::Lerp(A.Inward,B.Inward,T);
            const FVector3d P=FMath::Lerp(A.Top,B.Top,T);
            const FVector3d Edge=B.Top-A.Top;
            Centre=100.*FVector(P.X,P.Z,P.Y)-185.*FVector(In.X,In.Z,0.).GetSafeNormal();
            Along=FVector(Edge.X,Edge.Z,0.).GetSafeNormal();
            return !Along.IsNearlyZero();
        }
        return false;
    }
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
// The ridges lie 11-25 km out, beyond the clear-sky height-fog cutoff (RaceClearSky::Apply), so they
// are not tinted by the fog's saturated ambient blue: these colours are the lit result, pale and
// bluer with distance. (Under the fog they rendered as a dark navy band against the pale horizon.)
static void SpawnDistantRidges(UWorld* World,const FTrackGeometry& Track,UMaterialInterface* Master)
{
    if (!World || !Master || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRidges"))) { return; }
    FVector Centre=FVector::ZeroVector;
    constexpr int32 Samples=64;
    for (int32 I=0; I<Samples; ++I) { Centre+=Track.ToUe(Track.Length*I/Samples,0.0)/Samples; }
    struct FRidge { double Radius,Height; FLinearColor Color; double Phase; };
    const FRidge Ridges[]={
        {1.10e6,0.62e5,FLinearColor(0.340f,0.420f,0.480f),0.7},
        {1.75e6,1.15e5,FLinearColor(0.450f,0.530f,0.610f),2.9},
        {2.50e6,1.55e5,FLinearColor(0.560f,0.640f,0.740f),4.6}};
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

bool SpawnVenueRoadDetail(UWorld* World,const FTrackGeometry& Track,const FVenueScene& Scene)
{
    UMaterialInterface* Master=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
    if (!World || !Master || !RunVenueRoadDetailTest()) { return false; }
    FStrip Signs[3], FlagPole, FlagPanel, FlagBack, CornerPost, CornerPanel, CornerDigit;
    // Marshal flag stations on the outside barrier, roughly every 260 m: a pole, an unlit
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
            if (S>=3190.0 || S<120.0) { continue; }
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
        FVector Centre,Along;
        if (!CornerAnchor(Track,S,A.Exterior>0.,Centre,Along)) continue;
        const FVector Across=(Track.ToUe(S,1.)-Track.ToUe(S,0.)).GetSafeNormal2D();
        auto P=[&](double Fwd,double X,double Z) { return Centre+100.0*(Along*Fwd+Across*X+FVector(0,0,Z)); };
        for (double Side:{-0.85,0.85})
            for (double Fwd:{-0.05,0.05})
                CornerPost.Quad(P(Fwd,Side-0.04,-2.5),P(Fwd,Side+0.04,-2.5),P(Fwd,Side+0.04,3.1),P(Fwd,Side-0.04,3.1),-Along);
        CornerPanel.Quad(P(-0.06,-1.05,2.0),P(-0.06,1.05,2.0),P(-0.06,1.05,3.3),P(-0.06,-1.05,3.3),-Along);
        CornerPanel.Quad(P(0.06,1.05,2.0),P(0.06,-1.05,2.0),P(0.06,-1.05,3.3),P(0.06,1.05,3.3),Along);
        VenueDigits(I+1,1,0.95,[&](double X0,double X1,double Z0,double Z1) {
            CornerDigit.Quad(P(-0.075,-X0,2.65+Z0),P(-0.075,-X1,2.65+Z0),
                P(-0.075,-X1,2.65+Z1),P(-0.075,-X0,2.65+Z1),-Along);
        });
        ++CornerSigns;
    }

    // Track-side marshals and pit-wall engineers. Active pit mechanics
    // at the service bays are animated separately from recorded telemetry.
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
        // One batched mesh, not 17 full articulated rigs. Tapered sections
        // communicate the silhouette, planted stance and bent arms at race distance.
        auto Person=[&](const FVector& Foot,FVector Face,int32 Shirt,double Scale,uint32 Key)
        {
            Face=Face.GetSafeNormal2D().RotateAngleAxis((Unit(Key+3)-.5)*35.,FVector::UpVector);
            const FVector Side=FVector::CrossProduct(FVector::UpVector,Face);
            const double K=Scale*(.95+.1*Unit(Key+9));
            auto Part=[&](FStrip& M,FVector A,FVector B,double R0,double R1,double Width=1.)
            {
                const FVector Axis=(B-A).GetSafeNormal();
                const FVector X=FVector::CrossProduct(Side,Axis).GetSafeNormal();
                const FVector Y=FVector::CrossProduct(Axis,X)*Width;
                const auto Ray=[&](int32 I){return X*FMath::Cos(I*UE_PI*.25)+Y*FMath::Sin(I*UE_PI*.25);};
                for(int32 I=0;I<8;++I)
                {
                    const FVector L=Ray(I),R=Ray(I+1);
                    M.Quad(Foot+K*(A+L*R0),Foot+K*(A+R*R0),Foot+K*(B+R*R1),
                        Foot+K*(B+L*R1),(L+R).GetSafeNormal());
                }
            };
            FStrip& Suit=PShirt[Shirt];
            const FVector Up=FVector::UpVector;
            const FVector Hip=Up*87.,Chest=Up*139.+Face*4.;
            for(double D:{-1.,1.})
            {
                const FVector Ankle=Side*(D*14.)+Face*(D*7.)+Up*9.;
                const FVector Knee=Side*(D*12.)+Face*(D*4.+4.)+Up*48.;
                Part(PLegs,Ankle-Up*3.-Face*6.,Ankle-Up*3.+Face*17.,6.,4.);
                Part(Suit,Ankle-Up*3.,Knee,6.5,8.);
                Part(Suit,Knee,Hip+Side*(D*9.),8.,10.5);
                const FVector Elbow=Chest+Side*(D*24.)-Up*29.+Face*5.;
                const FVector Palm=Elbow+Face*17.-Side*(D*11.)+Up*(D>0.?18.:4.);
                Part(Suit,Chest+Side*(D*17.),Elbow,8.,6.);
                Part(Suit,Elbow,Palm,6.,4.5);
                Part(PLegs,Palm,Palm+Face*7.,4.5,3.);
            }
            Part(Suit,Hip-Up*7.,Chest,11.,12.,1.72);
            Part(Suit,Chest,Chest+Up*8.,12.,7.,1.72);
            Part(PShirt[3],Hip+Up*20.+Face*1.6,Hip+Up*25.+Face*2.,11.9,12.,1.74);
            Part(PSkin,Chest+Up*7.,Chest+Up*17.,6.,9.);
            Part(PLegs,Chest+Up*17.,Chest+Up*24.,9.,10.);
            Part(PShirt[3],Chest+Up*24.,Chest+Up*30.,11.,9.);
            Part(PShirt[3],Chest+Up*30.,Chest+Up*34.,9.,0.);
            ++People;
        };
        // Marshals: orange overalls beside every flag pole, two at the busier posts.
        int32 Post=0;
        for (double S=330.0; S<Track.Length-120.0; S+=260.0,++Post)
        {
            if (S>=3190.0 || S<120.0) { continue; }
            const FTrackStation F=Track.At(S);
            const double T=-(F.WidthRight+15.2+1.5);
            const FVector C=Track.ToUe(S,T,0.0);
            const FVector Along=(Track.ToUe(S+1,T)-Track.ToUe(S-1,T)).GetSafeNormal2D();
            const FVector Across=(Track.ToUe(S,T+1)-C).GetSafeNormal2D();
            Person(C+Along*95.0,Across,0,1.0,9000u+Post*17u);
            if (Post%2==0) { Person(C-Along*150.0,Across+Along*0.3,0,0.98,9100u+Post*23u); }
        }
        // Keep the numbered signs and equipment. Pit-area spectators use the humanoid rig.
        constexpr double BoxFirst=3820.0,BoxSpacing=15.0,BoxT=20.0;
        for (int32 Bay=0; Bay<24; ++Bay)
        {
            const double S=FMath::Fmod(BoxFirst+BoxSpacing*Bay,Track.Length);
            {
                const FVector Along=(Track.ToUe(S+1.,BoxT)-Track.ToUe(S-1.,BoxT)).GetSafeNormal2D();
                const FVector Inward=(Track.ToUe(S,BoxT+1.)-Track.ToUe(S,BoxT)).GetSafeNormal2D();
                // Keep all static equipment inboard of the waiting row (t=24.6)
                // and outside the centre of the door. No collisions or new actors.
                const FVector Stack=Track.ToUe(S+5.5,BoxT+6.15,0.);
                const int32 Color[]={0,1,2,4,5,1};
                FStrip& Team=PShirt[Color[Bay%6]];
                for(int32 Ty=0;Ty<3;++Ty)
                {
                    const FVector C=Stack+Along*(Ty==1?2.5:0.)+FVector(0,0,Ty*28.);
                    auto Radial=[&](int32 I)
                    {
                        return Along*FMath::Cos(UE_PI*I/10.)+Inward*FMath::Sin(UE_PI*I/10.);
                    };
                    for(int32 I=0;I<20;++I)
                    {
                        const FVector A=Radial(I),B=Radial(I+1),N=(A+B).GetSafeNormal();
                        auto Band=[&](FStrip& M,double R0,double H0,double R1,double H1,FVector Normal)
                        {
                            const FVector L=C+FVector(0,0,H0),U=C+FVector(0,0,H1);
                            M.Quad(L+A*R0,L+B*R0,U+B*R1,U+A*R1,Normal.GetSafeNormal());
                        };
                        Band(PLegs,32.,0.,34.,2.,N-FVector::UpVector);
                        Band(PHair,34.,2.,34.,26.,N);
                        Band(PLegs,34.,26.,32.,28.,N+FVector::UpVector);
                        Band(PLegs,32.,28.,23.,28.,FVector::UpVector);
                        Band(PHair,23.,28.,23.,0.,-N);
                    }
                }
                // Equipment trolley, recessed front, painted drawer rails and handles.
                const FVector Cart=Track.ToUe(S+4.17,BoxT+6.15,0.);
                Box(PLegs,Cart,Along,Inward,54.,32.,8.,96.);
                Box(Team,Cart,Along,Inward,56.,33.,96.,101.);
                for(int32 Row=0;Row<4;++Row)
                {
                    Box(Team,Cart-Inward*33.,Along,Inward,50.,1.2,13.+20.*Row,31.+20.*Row);
                    Box(PShirt[3],Cart-Inward*35.,Along,Inward,23.,1.1,27.+20.*Row,29.+20.*Row);
                }
                for(double X:{-44.,44.}) for(double Y:{-23.,23.})
                    Box(PHair,Cart+Along*X+Inward*Y,Along,Inward,5.,5.,0.,9.);
                // Inset team marks and uninterrupted safety stripe trace the apron,
                // sampled in track coordinates through the lap seam.
                auto Paint=[&](FStrip& M,double Start,double End,double T0,double T1)
                {
                    auto At=[&](double X,double T){return Track.ToUe(S+X,BoxT+T,.022);};
                    M.Quad(At(Start,T0),At(End,T0),At(End,T1),At(Start,T1),FVector::UpVector);
                };
                for(int32 Panel=-3;Panel<3;++Panel)
                {
                    Paint(PShirt[3],Panel*2.5,(Panel+1)*2.5,3.68,3.78);
                    Paint(Signs[2],Panel*2.5,(Panel+1)*2.5,3.78,4.08);
                }
                Paint(Team,-2.65,2.65,3.31,3.59);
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
    Add(FlagPanel,FLinearColor(0.046f,0.056f,0.064f));
    Add(CornerPost,FLinearColor(0.30f,0.31f,0.33f));
    Add(CornerPanel,FLinearColor(0.02f,0.05f,0.12f));
    Add(CornerDigit,FLinearColor(0.82f,0.82f,0.78f));
    Add(Signs[0],FLinearColor(0.05f,0.07f,0.08f));
    Add(Signs[1],FLinearColor(0.72f,0.72f,0.66f));
    Add(Signs[2],FLinearColor(0.019f,0.25f,0.27f));
    SpawnDistantRidges(World,Track,Master);
    if (Scene.IsReady() && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRidges")))
    {
        const FVector Eye=Track.ToUe(1057.,6.,10.), Aim=Track.ToUe(1102.,-20.,2.);
        const FVector Forward=FVector(Aim.X-Eye.X,Aim.Y-Eye.Y,0).GetSafeNormal(), Right(-Forward.Y,Forward.X,0);
        FStrip Town, Roof, Windows; int32 Visible=0;
        for(int32 I=0; I<22; ++I)
        {
            const FVector XY=Eye+Forward*(35000.+(I%4)*1400.)+Right*((I-10.5)*1700.);
            const double Ground=Scene.Height(XY.X,XY.Y); if(Ground < -1.e8) continue;
            const double H=260.+(I%5)*75.; const FVector Top(XY.X,XY.Y,Ground+H);
            bool Clear=true;
            for(int32 K=1; K<100; ++K) { const FVector Q=FMath::Lerp(Eye,Top,double(K)/100.); if(Scene.Height(Q.X,Q.Y)>Q.Z-100.) { Clear=false; break; } }
            if(!Clear) continue;
            const FVector B(XY.X,XY.Y,Ground-50.), W=Right*(200.+(I%3)*45.), V(0,0,H+50.);
            const FVector D=Forward*(240.+(I%3)*40.); const FVector A=B-W-D, C=B+W-D, E=B-W+D, F=B+W+D;
            Town.Quad(A,C,C+V,A+V,-Forward); Town.Quad(C,F,F+V,C+V,Right);
            Town.Quad(F,E,E+V,F+V,Forward); Town.Quad(E,A,A+V,E+V,-Right);
            const FVector Apex=B+V+FVector(0,0,120.);
            Roof.Quad(A+V,C+V,Apex+W,Apex-W,FVector(0,0,1));
            Roof.Quad(F+V,E+V,Apex-W,Apex+W,FVector(0,0,1));
            const FVector Front=B-D-Forward*2.;
            for(int32 J=-1; J<=1; ++J) { const FVector Q=Front+W*(J*.50)+V*.5; const FVector WW=Right*32., HH(0,0,55.); Windows.Quad(Q-WW-HH,Q+WW-HH,Q+WW+HH,Q-WW+HH,-Forward); }
            ++Visible;
        }
        UE_LOG(LogRaceSpectator,Log,TEXT("Distant settlement visible=%d"),Visible);
        if(Visible) { AActor* A=World->SpawnActor<AActor>(); if(A) {
            auto* M=NewObject<UProceduralMeshComponent>(A,TEXT("DistantSettlement"));
            M->SetCollisionEnabled(ECollisionEnabled::NoCollision); M->SetCastShadow(false);
            A->SetRootComponent(M); M->RegisterComponent();
            M->CreateMeshSection_LinearColor(0,Town.P,Town.Tri,Town.N,{}, {},{},false);
            auto* Mat=UMaterialInstanceDynamic::Create(Master,M);
            Mat->SetVectorParameterValue(TEXT("BaseColor"),FLinearColor(.40f,.43f,.44f));
            Mat->SetScalarParameterValue(TEXT("Roughness"),1.f); M->SetMaterial(0,Mat);
            M->CreateMeshSection_LinearColor(1,Roof.P,Roof.Tri,Roof.N,{}, {},{},false);
            auto* RM=UMaterialInstanceDynamic::Create(Master,M); RM->SetVectorParameterValue(TEXT("BaseColor"),FLinearColor(.20f,.19f,.17f)); RM->SetScalarParameterValue(TEXT("Roughness"),1.f); M->SetMaterial(1,RM);
            M->CreateMeshSection_LinearColor(2,Windows.P,Windows.Tri,Windows.N,{}, {},{},false);
            auto* WM=UMaterialInstanceDynamic::Create(Master,M); WM->SetVectorParameterValue(TEXT("BaseColor"),FLinearColor(.08f,.11f,.13f)); WM->SetScalarParameterValue(TEXT("Roughness"),.7f); M->SetMaterial(2,WM);
        } }
    }

    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP road detail braking_boards=%d people=%d corner_signs=%d"),
        Boards,People,CornerSigns);
    return true;
}
