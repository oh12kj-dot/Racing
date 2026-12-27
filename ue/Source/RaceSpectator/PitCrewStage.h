#pragma once

#include "PitCrewHull.h"
#include "FormulaGrid.h"
#include "RoadSportRoster.h"
#include "RoadPitTimeline.h"
#include "Misc/Paths.h"
#include "RaceCrewMotion.h"
#include "AthleteKinematics.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "TrackMesh.h"
#include "Components/SceneComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "Misc/FileHelper.h"
#include "ProceduralMeshComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

/** Timing, poses and clearances of the pit crews that FPitCrewPlayback puts on the screen. Lengths in cm. */
namespace PitCrewStage
{
    using RacePitCrew::FPose;
    constexpr double Gt3ParkedWorkEnd=9.06, FormulaWorkEnd=2.95, SettleTime=.18;
    constexpr double Gt3WithdrawStart=9.02;
    // The same timeline controls footsteps both before and after solver release.
    inline double RetreatRoute(double WorkAge,bool bFormula)
    {
        const double Begin=bFormula ? FormulaWorkEnd : Gt3WithdrawStart;
        const double Duration=bFormula ? 4.8 : 5.25;
        return 1.-FMath::Clamp((WorkAge-Begin)/Duration,0.,1.);
    }
    // Cameras may find the crew before the car turns into the box, not
    // materialize it on the last 32 m of the pit lane.
    // These are presentation-key times only. All motion is sampled using
    // recorded Both-Frames-Parked time; nothing feeds back into physics.
    constexpr double LiftBegin=1.52, LiftTop=1.97, DropBegin=7.01, DropDone=7.53;
    constexpr double BodyTravelCm=9.;
    // A few seconds to jog out of the garage and settle before turn-in.
    // Staff clear as their work ends, independently of the actual release.
    constexpr double CrewLead=8.0, CrewReadyTime=1.55, CrewReturn=6.45;
    inline double MixStep(double A,double B,double T)
    {
        const double V=FMath::Clamp((T-A)/(B-A),0.,1.);
        return V*V*(3.-2.*V);
    }
    inline FVector Flat(FVector V)
    {
        V.Z=0.;
        return V.GetSafeNormal();
    }
    inline FVector Segment(const FVector& A,const FVector& B,double From,double To,double T)
    {
        // Ease less than a full cubic so the worker doesn't visibly stop at every waypoint.
        const double U=FMath::Clamp((T-From)/(To-From),0.,1.);
        return FMath::Lerp(A,B,.72*U+.28*U*U*(3.-2.*U));
    }
    inline FVector Bend(const FVector& From,const FVector& To,FVector Side,double L1,double L2)
    {
        const FVector Delta=To-From;
        const FVector Axis=Delta.GetSafeNormal();
        const double D=FMath::Clamp(Delta.Size(),1.,L1+L2-.1);
        const double Along=(L1*L1-L2*L2+D*D)/(2.*D);
        const double Drop=FMath::Sqrt(FMath::Max(0.,L1*L1-Along*Along));
        return From+Along*Axis+FVector::VectorPlaneProject(Side,Axis).GetSafeNormal()*Drop;
    }

    // Only four small indexed props per reusable three-person crew.
    struct FPropShape
    {
        TArray<FVector> V,N;
        TArray<int32> T;
        void Quad(FVector A,FVector B,FVector C,FVector D,FVector Normal)
        {
            const int32 J=V.Num();
            V.Append({A,B,C,D}); N.Append({Normal,Normal,Normal,Normal});
            if(FVector::DotProduct(FVector::CrossProduct(B-A,C-A),Normal)>0.) T.Append({J,J+2,J+1,J,J+3,J+2});
            else T.Append({J,J+1,J+2,J,J+2,J+3});
        }
        void Box(FVector A,FVector B)
        {
            const FVector P[]={A,FVector(B.X,A.Y,A.Z),FVector(B.X,B.Y,A.Z),FVector(A.X,B.Y,A.Z),
                FVector(A.X,A.Y,B.Z),FVector(B.X,A.Y,B.Z),B,FVector(A.X,B.Y,B.Z)};
            Quad(P[0],P[1],P[2],P[3],-FVector::UpVector); Quad(P[4],P[5],P[6],P[7],FVector::UpVector);
            Quad(P[0],P[1],P[5],P[4],-FVector::RightVector); Quad(P[3],P[2],P[6],P[7],FVector::RightVector);
            Quad(P[0],P[3],P[7],P[4],-FVector::ForwardVector); Quad(P[1],P[2],P[6],P[5],FVector::ForwardVector);
        }
        void Ring(double X0,double X1,double R0,double R1,int32 Sides=22)
        {
            const auto P=[&](double X,double R,int32 I){
                const double A=I*2.*UE_PI/Sides;
                return FVector(X,FMath::Cos(A)*R,FMath::Sin(A)*R);
            };
            for(int32 I=0;I<Sides;++I)
            {
                const FVector A=P(X0,R0,I), B=P(X0,R0,I+1), C=P(X1,R0,I+1), D=P(X1,R0,I);
                const FVector E=P(X0,R1,I), F=P(X0,R1,I+1), G=P(X1,R1,I+1), H=P(X1,R1,I);
                const FVector Nrm=(A+B-FVector(2.*X0,0,0)).GetSafeNormal();
                Quad(A,B,C,D,Nrm); Quad(H,G,F,E,-Nrm);
                Quad(A,B,F,E,-FVector::ForwardVector); Quad(D,C,G,H,FVector::ForwardVector);
            }
        }
        void Add(UProceduralMeshComponent* P,UMaterialInterface* Master,int32 Index,FLinearColor Color)
        {
            P->CreateMeshSection_LinearColor(Index,V,T,N,{}, {}, {},false);
            auto* Mat=UMaterialInstanceDynamic::Create(Master,P);
            Mat->SetVectorParameterValue(TEXT("BaseColor"),Color);
            Mat->SetScalarParameterValue(TEXT("Roughness"),.72f);
            P->SetMaterial(Index,Mat);
        }
    };

    inline bool ReadRoadPitDimensions(const FString& Filename,FRoadPitDimensions& Road)
    {
        FString Text;
        TSharedPtr<FJsonObject> Json;
        if(!FFileHelper::LoadFileToString(Text,*Filename) ||
            !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Json) || !Json) return false;
        const TSharedPtr<FJsonObject>* Dim=nullptr;
        const TSharedPtr<FJsonObject>* Tyre=nullptr;
        const TSharedPtr<FJsonObject>* Mass=nullptr;
        if(!Json->TryGetObjectField(TEXT("dimensions"),Dim) || !Dim || !Dim->IsValid() ||
           !Json->TryGetObjectField(TEXT("tyre"),Tyre) || !Tyre || !Tyre->IsValid() ||
           !Json->TryGetObjectField(TEXT("mass"),Mass) || !Mass || !Mass->IsValid()) return false;
        const auto Read=[](const FJsonObject& Obj,const TCHAR* Key,double& Value,double Scale=100.)
        {
            if(!Obj.TryGetNumberField(Key,Value) || !FMath::IsFinite(Value) || Value<=0.) return false;
            Value*=Scale;
            return true;
        };
        const auto& D=**Dim;
        if(!Read(D,TEXT("width"),Road.Width) || !Read(D,TEXT("height"),Road.Height) ||
           !Read(D,TEXT("wheelbase"),Road.Wheelbase) || !Read(D,TEXT("front_overhang"),Road.FrontOverhang) ||
           !Read(D,TEXT("rear_overhang"),Road.RearOverhang) ||
           !Read(D,TEXT("ride_height_front"),Road.Ride[0]) || !Read(D,TEXT("ride_height_rear"),Road.Ride[1]) ||
           !Read(D,TEXT("track_front"),Road.Track[0]) || !Read(D,TEXT("track_rear"),Road.Track[1]) ||
           !Read(**Mass,TEXT("distribution_front"),Road.FrontFraction,1.) || Road.FrontFraction>=1.)
            return false;
        for(int32 Ax=0;Ax<2;++Ax)
        {
            const TSharedPtr<FJsonObject>* End=nullptr;
            if(!(*Tyre)->TryGetObjectField(Ax==0?TEXT("front"):TEXT("rear"),End) || !End || !End->IsValid() ||
               !Read(**End,TEXT("radius"),Road.Radius[Ax]) || !Read(**End,TEXT("width"),Road.HalfWidth[Ax],50.) ||
               !Read(**End,TEXT("rim_diameter_in"),Road.RimRadius[Ax],1.27) ||
               Road.RimRadius[Ax]>=Road.Radius[Ax]) return false;
        }
        return true;
    }

    inline void ConfigureRoadWheel(UProceduralMeshComponent* Part,const FRoadPitDimensions& Road,int32 Ax)
    {
        // Exact axle outer diameter, sidewall width and rim diameter. The
        // road spare has five separate wheel-bolt positions, not a centre-lock.
        const double W=Road.HalfWidth[Ax], R=Road.Radius[Ax], Rim=Road.RimRadius[Ax];
        FPropShape Rubber, Metal;
        Rubber.Ring(-W+.5,W-.5,R,Rim+.05,32);
        Metal.Ring(-W+.48,W-.48,Rim,Rim-2.6,32);
        Metal.Ring(-W*.67,-W*.48,7.,2.,16);
        for(int32 I=0;I<5;++I)
        {
            const double Angle=I*2.*UE_PI/5.;
            const FQuat Spin(FVector::ForwardVector,Angle);
            const int32 First=Metal.V.Num();
            Metal.Box({W*.53,5.2,-1.25},{W*.62,Rim-1.,1.25});
            Metal.Box({W*.65,3.15,-1.35},{W*.80,5.15,1.35});
            for(int32 J=First;J<Metal.V.Num();++J)
            {
                Metal.V[J]=Spin.RotateVector(Metal.V[J]);
                Metal.N[J]=Spin.RotateVector(Metal.N[J]);
            }
        }
        // Keep the material instances already bound to the two mesh sections.
        Part->CreateMeshSection_LinearColor(0,Rubber.V,Rubber.T,Rubber.N,{}, {}, {},false);
        Part->CreateMeshSection_LinearColor(1,Metal.V,Metal.T,Metal.N,{}, {}, {},false);
    }

    inline UProceduralMeshComponent* BuildProp(AActor* Owner,UMaterialInterface* Master,int32 Type)
    {
        auto* P=NewObject<UProceduralMeshComponent>(Owner);
        P->SetupAttachment(Owner->GetRootComponent());
        P->SetMobility(EComponentMobility::Movable);
        P->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        P->SetCastShadow(false);
        P->RegisterComponent();
        P->SetVisibility(false);
        FPropShape Shape, Metal;
        if(Type<2)
        {
            Shape.Ring(-13.,13.,33.9,23.6);
            Metal.Ring(-12.7,13.2,23.4,20.8);
            Metal.Ring(-8.,8.,6.,1.8,12);
            for(int32 I=0;I<5;++I)
            {
                const int32 First=Metal.V.Num();
                Metal.Box(FVector(-8.,5.2,-1.45),FVector(-6.0,22.,1.45));
                const FQuat Spin(FVector::ForwardVector,I*2.*UE_PI/5.);
                for(int32 J=First;J<Metal.V.Num();++J)
                {
                    Metal.V[J]=Spin.RotateVector(Metal.V[J]);
                    Metal.N[J]=Spin.RotateVector(Metal.N[J]);
                }
            }
        }
        else if(Type==2)
        {
            Shape.Ring(0.,7.,2.4,1.5,12);
            Metal.Ring(-6.,0.,2.9,1.6,12);
        }
        else if(Type==3 || Type==17)
        {
            Shape.Ring(0.,81.,.92,.56,12);
            if(Type==17)
            {
                // Car-jack handle only. The GT3 air hose shares the shaft
                // primitive but isn't rigid and doesn't get a crossbar.
                Metal.Box({79.85,-7.3,-.75},{81.87,7.3,.75});
                for(double S:{-1.,1.})
                    Shape.Box({79.49,5.45*S-1.69,-1.07},{82.13,5.45*S+1.69,1.07});
            }
        }
        else if(Type==18)
        {
            // Permanently placed, low-profile base of a paired portable
            // hydraulic chassis lift. The tyres roll outside these rails.
            Shape.Box({-8.,-52.,0.},{8.,52.,2.4});
            Metal.Box({-6.,-49.,2.4},{6.,49.,3.1});
        }
        else if(Type==19)
        {
            // Upper beam and two padded sill contact points. Z scales with
            // the common lifting stroke, not a whole air-jack plunger.
            Shape.Box({-5.,-50.,10.5},{5.,50.,11.5});
            for(double Y:{-45.,45.})
            {
                Shape.Box({-7.,Y-5.,11.5},{7.,Y+5.,12.});
                for(double Sign:{-1.,1.})
                {
                    const int32 First=Metal.V.Num();
                    Metal.Box({-3.,-14.,-.6},{3.,14.,.6});
                    const FQuat Tilt(FVector::ForwardVector,Sign*.36);
                    for(int32 V=First;V<Metal.V.Num();++V)
                    {
                        Metal.V[V]=Tilt.RotateVector(Metal.V[V])+FVector(0.,Y*.73,5.8);
                        Metal.N[V]=Tilt.RotateVector(Metal.N[V]);
                    }
                }
            }
        }
        else if(Type==20)
        {
            // Handheld, wired up/down switch for both hydraulic frames.
            Shape.Box({-3.,-2.,-1.},{3.,2.,1.});
            Metal.Box({-.7,-1.4,1.},{.7,-.2,1.4});
            Metal.Box({-.7,.2,1.},{.7,1.4,1.4});
        }
        else if(Type==9)
        {
            // Toe and wheeled lifting yoke; +X points from underfloor towards operator.
            Shape.Box({0.,-9.,0.},{49.,9.,2.1});
            Metal.Box({25.,-12.,2.},{41.,12.,7.});
            Shape.Box({25.,-17.,0.},{42.,-12.,9.});
            Shape.Box({25.,12.,0.},{42.,17.,9.});
        }
        else if(Type>=10)
        {
            if(Type==10) // release-lamp fixture; X is the upstream viewing axis
            {
                Shape.Box({-4.,-15.,-18.},{4.,15.,18.});
                for(double Z:{-8.,8.})
                {
                    const int32 First=Metal.V.Num();
                    Metal.Ring(4.01,5.50,7.6,0.,24);
                    for(int32 I=First;I<Metal.V.Num();++I) Metal.V[I].Z+=Z;
                }
            }
            else if(Type==11 || Type==12)
                Shape.Ring(5.69,5.96,7.25,0.,24);
            else if(Type==13 || Type==14) // two faces of the controller's paddle
            {
                Shape.Ring(-1.,1.,12.5,0.,24);
                Metal.Box({-.7,-1.6,-32.},{.7,1.6,-11.});
            }
            else if(Type==16)
            {
                // Anchored to the garage side; span crosses over the bay with
                // no post in either driving path. Hang the optical unit below.
                Shape.Box({-10.,-9.,0.},{9.,9.,258.});
                Shape.Box({5.,-6.,245.},{321.,6.,258.});
                Shape.Box({307.,-5.,208.},{318.,5.,251.});
                Metal.Box({-19.,-18.,0.},{22.,18.,4.});
            }
            else // straight stop mark and bright approach tabs
            {
                Shape.Box({-5.,-82.,-.3},{5.,82.,.3});
                Shape.Box({-27.,-82.,-.3},{5.,-73.,.3});
                Shape.Box({-27.,73.,-.3},{5.,82.,.3});
            }
        }
        else if(Type>=6)
        {
            // The model's local X is the cylinder axis. The component is
            // rotated nose-up to put its round foot on the pit pavement.
            Metal.Ring(0.,14.,2.45,1.75,12);
            Shape.Ring(0.,1.6,5.4,2.25,14);
            Shape.Ring(10.5,15.,3.2,2.0,12);
        }
        else
        {
            Shape.Box(FVector(1.5,-3.8,-1.4),FVector(8.1,3.8,5.2));
            Shape.Box(FVector(2.8,-2.3,-7.2),FVector(6.85,2.3,1.6));
            Metal.Ring(7.8,12.8,3.0,1.45,12);
            Metal.Ring(12.6,17.1,1.90,1.05,10);
        }
        const FLinearColor Signal=(Type==11 || Type==13) ? FLinearColor(1.f,.025f,.012f)
            : (Type==12 || Type==14) ? FLinearColor(.016f,.93f,.11f)
            : Type==15 ? FLinearColor(.86f,.83f,.72f) : FLinearColor(.018f,.021f,.022f);
        if(!Shape.V.IsEmpty()) Shape.Add(P,Master,0,Type>=10 ? Signal : Type==2?FLinearColor(.20f,.10f,.025f):
            Type>=4 && Type<6?FLinearColor(.19f,.10f,.025f):FLinearColor(.018f,.021f,.022f));
        if(!Metal.V.IsEmpty()) Metal.Add(P,Master,1,
            Type==10 ? FLinearColor(.050f,.053f,.054f) : FLinearColor(.21f,.23f,.24f));
        return P;
    }

    inline FPose Walk(const FVector& StandingBase,FVector Aim,double DistanceCm,double Pace)
    {
        FPose P;
        P.Forward=Flat(Aim);
        if(P.Forward.IsNearlyZero()) P.Forward=FVector::ForwardVector;
        const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
        const auto Body=RaceAnatomy::Footstep(DistanceCm,0,Pace);
        // Load the stance side instead of bouncing the whole body like a
        // piston. The pelvis and shoulder girdle counter-rotate over a step.
        P.Pelvis=StandingBase-R*Body.Transfer+FVector(0,0,91.+Body.Rise);
        P.Chest=P.Pelvis+P.Forward*(4.+Pace*6.4)+R*(Body.Transfer*.48)+FVector(0,0,43.-1.25*Pace);
        P.Head=P.Chest+P.Forward*(4.+Pace*2.1)+R*(Body.Transfer*.24)+FVector(0,0,24.-.42*Body.Rise);
        for(int32 I=0;I<2;++I)
        {
            const double Side=I?1.:-1.;
            const auto Step=RaceAnatomy::Footstep(DistanceCm,I,Pace);
            P.Hip[I]=P.Pelvis+R*Side*10.+P.Forward*(Step.Reach*.073);
            P.Shoulder[I]=P.Chest+R*Side*18.5-P.Forward*(Step.Reach*.087);
            P.Foot[I]=StandingBase+R*Side*11.+P.Forward*Step.Reach+FVector(0,0,9.+Step.Lift);
            P.ToeLift[I]=Step.Toe;
            P.Knee[I]=Bend(P.Hip[I],P.Foot[I],P.Forward+R*(.07*Side),43.,43.);
            P.Hand[I]=P.Shoulder[I]+P.Forward*(Pace*11.-Step.Reach*.64)+R*Side*3.5-
                FVector(0,0,49.-Pace*13.-FMath::Abs(Step.Reach)*.11);
            P.Elbow[I]=Bend(P.Shoulder[I],P.Hand[I],-P.Forward+R*Side*.47,27.,27.);
            P.HandForward[I]=(P.Hand[I]-P.Elbow[I]).GetSafeNormal();
        }
        return P;
    }

    inline FPose ApronStance(const FVector& Gate,const FVector& Facing,const FVector& Watching,
        double Brace,int32 Role,double Tick)
    {
        auto P=Walk(Gate,Facing,0.,0.);
        const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
        const double Set=Brace*(.77+.08*Role);
        const double Breath=FMath::Sin(Tick*.043+.8*Role);
        const FVector Shift=Set*(P.Forward*4.6-FVector::UpVector*13.)+
            R*(1.4*Breath)+FVector(0,0,.8*Breath);
        const FVector Lean=Shift+Brace*(P.Forward*10.-FVector::UpVector*3.);
        P.Pelvis+=Shift; P.Chest+=Lean; P.Head+=Lean;
        const FVector Look=(Watching-P.Head).GetSafeNormal();
        const double NeckYaw=FMath::Clamp(FMath::Atan2(FVector::DotProduct(Look,R),
            FVector::DotProduct(Look,P.Forward)),-1.16,1.16);
        P.HeadForward=P.Forward*FMath::Cos(NeckYaw)+R*FMath::Sin(NeckYaw)+FVector(0,0,Look.Z);
        for(int32 H=0;H<2;++H)
        {
            const double D=H?1.:-1.;
            P.Foot[H]+=P.Forward*(D*(H?13.:10.))+R*(D*5.);
            P.Hip[H]+=Shift;
            P.Knee[H]=Bend(P.Hip[H],P.Foot[H],P.Forward,43.,43.);
            P.Shoulder[H]+=Lean;
            P.Hand[H]+=Lean+P.Forward*((H?18.:3.)+Brace*(H?10.:14.))+
                FVector(0,0,(H?15.:1.)+Brace*(H?12.:5.));
            P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],D*R*.54-P.Forward*.5,27.,27.);
        }
        P.HandForward[1]=Flat(P.Forward+R*.12)-FVector(0,0,.32);
        return P;
    }

    inline FPose Service(const FVector& At,const FVector& Tool,double Press,bool bJack)
    {
        FPose P;
        P.Forward=Flat(Tool-At);
        if(P.Forward.IsNearlyZero()) P.Forward=FVector::ForwardVector;
        const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
        const double Lean=bJack ? 23. : 28.;
        P.Pelvis=At+FVector(0,0,bJack?61.:54.);
        P.Chest=P.Pelvis+P.Forward*(Lean+1.82*Press)+FVector(0,0,bJack?34.:31.-1.51*Press);
        P.Head=P.Chest+P.Forward*(bJack?12.9:15.3)+FVector(0,0,bJack?20.:18.);
        for(int32 I=0;I<2;++I)
        {
            const double Side=I?1.:-1.;
            P.Hip[I]=P.Pelvis+R*Side*10.;
            P.Shoulder[I]=P.Chest+R*Side*17.8;
            P.Foot[I]=At+R*Side*(I?20.:15.)+P.Forward*(I?22.:-26.)+FVector(0,0,9.);
            P.Knee[I]=Bend(P.Hip[I],P.Foot[I],P.Forward+R*(Side*.48),43.,43.);
            const FVector Desired=Tool+R*Side*(bJack?11.:8.)-P.Forward*(2.1*Press);
            const FVector Reach=Desired-P.Shoulder[I];
            P.Hand[I]=P.Shoulder[I]+Reach.GetClampedToMaxSize(53.);
            P.Elbow[I]=Bend(P.Shoulder[I],P.Hand[I],R*Side-FVector::UpVector*.65,27.,27.);
        }
        return P;
    }

    // Evaluate the physical tread cylinder, not an arbitrary distance to the
    // wheel center. Positive means the sampled body capsule clears the rubber.
    struct FWheelEnvelope
    {
        FVector Center, Axle;
        double Radius, HalfWidth;
        double Clearance(FVector Point) const
        {
            const FVector Offset=Point-Center;
            const double L=Offset.Dot(Axle);
            const double R=(Offset-Axle*L).Size()-Radius;
            const double X=FMath::Abs(L)-HalfWidth;
            return FVector2D(FMath::Max(0.,R),FMath::Max(0.,X)).Size()+
                FMath::Min(0.,FMath::Max(R,X));
        }
        double BodyClearance(const FPose& P) const
        {
            const auto Joint=[&](FVector Pos,double Size){return Clearance(Pos)-Size;};
            double D=FMath::Min3(Joint(P.Pelvis,17.),Joint(P.Chest,21.),Joint(P.Head,14.));
            for(int32 H=0;H<2;++H)
            {
                D=FMath::Min3(D,Joint(P.Knee[H],9.),Joint(P.Foot[H]+P.Forward*8.,14.));
                for(double V:{.25,.5,.75})
                {
                    D=FMath::Min3(D,Joint(FMath::Lerp(P.Hip[H],P.Knee[H],V),10.5),
                        Joint(FMath::Lerp(P.Knee[H],P.Foot[H],V),8.));
                    D=FMath::Min3(D,Joint(FMath::Lerp(P.Shoulder[H],P.Elbow[H],V),8.),
                        Joint(FMath::Lerp(P.Elbow[H],P.Hand[H],V),5.));
                }
                D=FMath::Min(D,Joint(P.Elbow[H],7.));
            }
            return D;
        }
    };

    inline FVector CentreForCar(const FTrackGeometry& G,const SimCarStatus& A,const SimCarStatus& B,double Alpha)
    {
        return G.ToUe(A.s+Alpha*G.Delta(A.s,B.s),FMath::Lerp(A.t,B.t,Alpha));
    }

    inline RacePitHull::FHull ChassisHull(const FSimFrame& A,const FSimFrame& B,int32 Car,double Alpha,
        FVector Centre,FVector Left,double Lift,bool bFormula,const FRoadPitDimensions* Road=nullptr)
    {
        const FQuat Rot=FQuat::Slerp(SimCoords::ToUeRotation(A.Body[Car].orientation),
            SimCoords::ToUeRotation(B.Body[Car].orientation),Alpha).GetNormalized();
        const FVector Fwd=Rot.GetForwardVector(), Up=Rot.GetUpVector();
        FVector Side=Rot.GetRightVector();
        if(Side.Dot(Left)<0.) Side=-Side;
        FVector Hub[4];
        for(int32 W=0;W<4;++W)
            Hub[W]=FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Car*4+W].position),
                              SimCoords::ToUeLocation(B.Wheel[Car*4+W].position),Alpha);
        const FVector Front=(Hub[0]+Hub[1])*.5, Rear=(Hub[2]+Hub[3])*.5;
        FVector Mid=(Front+Rear)*.5;
        const double AxleScale=bFormula || Road ? 1. : FMath::Clamp((Front-Rear).Dot(Fwd)/275.,.89,1.12);
        // Wheel midpoint follows the car through turn-in and movement on the
        // marks. Track floor locates the shell's local base; the lift applies
        // only to the chassis and not to the ground or the planted crew.
        Mid.Z=Centre.Z+Lift;
        return {Mid,Fwd,Side,Up,bFormula,AxleScale,Road};
    }

    template<typename FAllowed>
    double GuardCrew(FPose& Pose,const RacePitHull::FHull& Hull,FVector Along,FVector Left,
        FAllowed Allowed,bool& Moved)
    {
        double Gap=RacePitHull::Protect(Pose,Hull,Along,Left,Allowed,Moved);
        if(Gap>=.0) return Gap;
        // Very narrow side of a box: if a full kneel cannot fit between
        // painted lane, tread and body, use a planted half-turn with the arm
        // tucked. Feasible positions are selected from a compact floor
        // search, rather than pushing single bone centres through the shell.
        const FVector Local=Hull.Local(Pose.Pelvis);
        const FVector Out=Left*(Local.Y<0. ? -1. : 1.);
        FVector Base=(Pose.Foot[0]+Pose.Foot[1])*.5;
        Base.Z=FMath::Min(Pose.Foot[0].Z,Pose.Foot[1].Z)-9.;
        const FVector Aim=Pose.Forward;
        const auto Attend=[&](const FVector& Floor)
        {
            for(const FVector A:{Aim,(Along*.85-Out*.28).GetSafeNormal(),(-Along*.85-Out*.28).GetSafeNormal()})
            {
                FPose Q=Walk(Floor,A,0.,0.);
                Q.HeadForward=(Pose.HeadForward*.52+Aim*.48).GetSafeNormal();
                const FVector R=FVector::CrossProduct(FVector::UpVector,Q.Forward);
                for(int32 H=0;H<2;++H)
                {
                    const double S=H?1.:-1.;
                    Q.Elbow[H]=Q.Shoulder[H]+(R*S*4.-FVector::UpVector*24.).GetSafeNormal()*27.;
                    Q.Hand[H]=Q.Elbow[H]+(Q.Forward*12.+Out*6.-FVector::UpVector*15.).GetSafeNormal()*27.;
                    Q.HandForward[H]=(Q.Hand[H]-Q.Elbow[H]).GetSafeNormal();
                }
                if(!Allowed(Q)) continue;
                const double DQ=Hull.PoseGap(Q);
                if(DQ>Gap) { Pose=Q; Gap=DQ; Moved=true; }
                if(Gap>=.3) return true;
            }
            return false;
        };
        for(double Room:{0.,6.,12.,21.,34.,54.,82.,115.,157.,210.,275.,346.})
            for(double D:{0.,1.,-1.})
                if(Attend(Base+((D==0.) ? Out : Along*D)*Room)) return Gap;
        if(!Hull.bFormula)
        {
            // When the clear strip closes mid-stop, move toward the working
            // line only at one end of the car. Searching exclusively along
            // the old lateral line cannot restore the missing boot room.
            for(double Room:{20.,40.,65.,95.,140.,190.,255.,330.,410.,480.})
                for(double Across:{14.,27.,44.,63.,82.,104.})
                    for(double D:{1.,-1.})
                        if(Attend(Base+Along*(D*Room)-Out*Across)) return Gap;
        }
        return Gap;
    }

    inline FPose Blend(const FPose& A,const FPose& B,double T)
    {
        FPose R;
        R.Forward=Flat(FMath::Lerp(A.Forward,B.Forward,T));
        if(R.Forward.IsNearlyZero()) R.Forward=B.Forward;
        R.Pelvis=FMath::Lerp(A.Pelvis,B.Pelvis,T);
        R.Chest=FMath::Lerp(A.Chest,B.Chest,T);
        R.Head=FMath::Lerp(A.Head,B.Head,T);
        R.HeadForward=FMath::Lerp(A.HeadForward,B.HeadForward,T);
        for(int32 I=0;I<2;++I)
        {
            R.Hip[I]=FMath::Lerp(A.Hip[I],B.Hip[I],T);
            R.Shoulder[I]=FMath::Lerp(A.Shoulder[I],B.Shoulder[I],T);
            R.Foot[I]=FMath::Lerp(A.Foot[I],B.Foot[I],T);
            R.ToeLift[I]=FMath::Lerp(A.ToeLift[I],B.ToeLift[I],T);
            R.Knee[I]=FMath::Lerp(A.Knee[I],B.Knee[I],T);
            R.Elbow[I]=FMath::Lerp(A.Elbow[I],B.Elbow[I],T);
            R.Hand[I]=FMath::Lerp(A.Hand[I],B.Hand[I],T);
            R.HandForward[I]=FMath::Lerp(A.HandForward[I],B.HandForward[I],T);
            if(T>0. && T<1.)
            {
                // Interpolating a bent leg directly shortens it half way
                // through the kneel. The two planted endpoints are primary.
                R.Knee[I]=Bend(R.Hip[I],R.Foot[I],R.Knee[I]-R.Hip[I],43.,43.);
                R.Elbow[I]=Bend(R.Shoulder[I],R.Hand[I],R.Elbow[I]-R.Shoulder[I],27.,27.);
            }
        }
        return R;
    }
}
