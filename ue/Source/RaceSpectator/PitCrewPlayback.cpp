#include "PitCrewPlayback.h"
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
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
    using RacePitCrew::FPose;
    constexpr double Gt3ParkedWorkEnd=9.06, FormulaWorkEnd=2.95, SettleTime=.18;
    constexpr double Gt3WithdrawStart=9.02;
    // The same timeline controls footsteps both before and after solver release.
    double RetreatRoute(double WorkAge,bool bFormula)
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
    double MixStep(double A,double B,double T)
    {
        const double V=FMath::Clamp((T-A)/(B-A),0.,1.);
        return V*V*(3.-2.*V);
    }
    FVector Flat(FVector V)
    {
        V.Z=0.;
        return V.GetSafeNormal();
    }
    FVector Segment(const FVector& A,const FVector& B,double From,double To,double T)
    {
        // Ease less than a full cubic so the worker doesn't visibly stop at every waypoint.
        const double U=FMath::Clamp((T-From)/(To-From),0.,1.);
        return FMath::Lerp(A,B,.72*U+.28*U*U*(3.-2.*U));
    }
    FVector Bend(const FVector& From,const FVector& To,FVector Side,double L1,double L2)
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

    bool ReadRoadPitDimensions(const FString& Filename,FRoadPitDimensions& Road)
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

    void ConfigureRoadWheel(UProceduralMeshComponent* Part,const FRoadPitDimensions& Road,int32 Ax)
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

    UProceduralMeshComponent* BuildProp(AActor* Owner,UMaterialInterface* Master,int32 Type)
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

    FPose Walk(const FVector& StandingBase,FVector Aim,double DistanceCm,double Pace)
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

    FPose ApronStance(const FVector& Gate,const FVector& Facing,const FVector& Watching,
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

    FPose Service(const FVector& At,const FVector& Tool,double Press,bool bJack)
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

    FVector CentreForCar(const FTrackGeometry& G,const SimCarStatus& A,const SimCarStatus& B,double Alpha)
    {
        return G.ToUe(A.s+Alpha*G.Delta(A.s,B.s),FMath::Lerp(A.t,B.t,Alpha));
    }

    RacePitHull::FHull ChassisHull(const FSimFrame& A,const FSimFrame& B,int32 Car,double Alpha,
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

    FPose Blend(const FPose& A,const FPose& B,double T)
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

void FPitCrewPlayback::FFormulaSignal::SetCue(uint8 Value)
{
    if(Cue==Value) return;
    Cue=Value;
    if(auto* Lamp=Red.Get()) Lamp->SetVisibility(Cue==1);
    if(auto* Lamp=Green.Get()) Lamp->SetVisibility(Cue==2);
}

bool FPitCrewPlayback::Build(UWorld* World,const FTrackGeometry& Track,const FString& PitJson,bool bFormula,bool bFormulaPitStops,bool bRoad,const FString& AssetsRoot)
{
    bRoadSport=bRoad;
    RoadDimensions.Reset();
    RoadLifts.Reset();
    if(bRoadSport)
    {
        RoadDimensions.SetNum(Cars);
        RoadLifts.SetNum(Cars);
        FRoadPitDimensions Family[RoadSportRoster::FamilyCount];
        for(int32 Id=0;Id<RoadSportRoster::FamilyCount;++Id)
        {
            const FString File=FPaths::Combine(AssetsRoot,TEXT("vehicles"),
                FString(RoadSportRoster::SpecNames[Id])+TEXT(".spec.json"));
            if(!ReadRoadPitDimensions(File,Family[Id])) return false;
        }
        for(int32 C=0;C<Cars;++C)
        {
            const int32 Id=RoadSportRoster::FamilyBySlot(C);
            if(!RoadSportRoster::IsFamily(Id)) return false;
            RoadDimensions[C]=Family[Id];
        }
    }
    bSingleSeater=bFormula && bFormulaPitStops;
    bFixedProbe=FParse::Param(FCommandLine::Get(),TEXT("SimAppFixedPitProbe"));
    if(!World || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPitCrew"))) return false;
    TSharedPtr<FJsonObject> Json;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PitJson),Json) || !Json) return false;
    double Count=0.,Lane=0.,Half=0.;
    if(!Json->TryGetNumberField(TEXT("box_first_s"),BoxFirst) ||
       !Json->TryGetNumberField(TEXT("box_spacing_m"),BoxSpacing) ||
       !Json->TryGetNumberField(TEXT("box_count"),Count) ||
       !Json->TryGetNumberField(TEXT("box_t"),BoxT) ||
       !Json->TryGetNumberField(TEXT("lane_t"),Lane) ||
       !Json->TryGetNumberField(TEXT("lane_half_width"),Half) ||
       !Json->TryGetNumberField(TEXT("bay_half_width"),BayHalf) ||
       !Json->TryGetNumberField(TEXT("garage_front_t"),Garage)) return false;
    const double Values[]={BoxFirst,BoxSpacing,Count,BoxT,Lane,Half,BayHalf,Garage};
    for(double A:Values) if(!FMath::IsFinite(A)) return false;
    if(BoxSpacing<8. || Half<1. || BayHalf<1. || Count<1. || Count>Cars || Garage<BoxT+3. ||
       BoxT<Lane+Half+.8) return false;
    LaneOuter=Lane+Half;
    BoxCount=int32(Count);
    Geometry=&Track;
    FActorSpawnParameters Params;
    Params.Name=TEXT("AoyamaAnimatedPitCrew");
    Owner=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if(auto* Actor=Owner.Get())
    {
        auto* Parent=NewObject<USceneComponent>(Actor,TEXT("PitCrewRoot"));
        Actor->SetRootComponent(Parent);
        Parent->RegisterComponent();
        if(auto* Mat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster")))
        {
            if(bFormula)
            {
                for(int32 Bay=0;Bay<BoxCount;++Bay)
                {
                    auto& Signal=FormulaSignals[Bay];
                    const double S=BoxFirst+Bay*BoxSpacing+3.20;
                    const FVector Centre=Track.ToUe(S,BoxT);
                    const FVector Along=Flat(Track.ToUe(S+1.,BoxT)-Track.ToUe(S-1.,BoxT));
                    const FVector Left=Flat(Track.ToUe(S,BoxT+1.)-Centre);
                    const FVector Head=Track.ToUe(S,BoxT,2.09);
                    const auto Fixture=[&](int32 Type,const FVector& At,const FVector& Dir,bool bVisible)
                    {
                        auto* Piece=BuildProp(Actor,Mat,Type);
                        Piece->SetWorldLocationAndRotation(At,Dir.Rotation());
                        Piece->SetVisibility(bVisible);
                        return Piece;
                    };
                    Signal.Support=Fixture(16,Track.ToUe(S,BoxT+3.12),-Left,true);
                    Signal.Housing=Fixture(10,Head,-Along,true);
                    Signal.Red=Fixture(11,Head+FVector(0,0,8.),-Along,false);
                    Signal.Green=Fixture(12,Head-FVector(0,0,8.),-Along,false);
                }
            }
            if(bRoadSport)
                for(int32 Bay=0;Bay<BoxCount;++Bay)
                {
                    for(int32 Side=0;Side<2;++Side)
                    {
                        RoadLifts[Bay].Rails[Side]=BuildProp(Actor,Mat,18);
                        RoadLifts[Bay].Decks[Side]=BuildProp(Actor,Mat,19);
                        RoadLifts[Bay].Rails[Side]->SetVisibility(true);
                        RoadLifts[Bay].Decks[Side]->SetVisibility(true);
                    }
                    const double S=BoxFirst+Bay*BoxSpacing;
                    const FVector Fwd=Flat(Track.ToUe(S+1.,BoxT)-Track.ToUe(S-1.,BoxT));
                    const FVector Center=Track.ToUe(S,BoxT);
                    const FVector Left=Flat(Track.ToUe(S,BoxT+1.)-Center);
                    const FVector Origin=Center-Fwd*((RoadDimensions[Bay].FrontFraction-.5)*RoadDimensions[Bay].Wheelbase);
                    SetRoadLift(Bay,Origin,Fwd,Left,0.,0.);
                }
            const auto Person=[&](double S,double T,double Offset,int32 Team,double Phase)
            {
                const FVector C=Track.ToUe(S,T,0.);
                const FVector Tangent=(Track.ToUe(S+1.,T)-Track.ToUe(S-1.,T)).GetSafeNormal2D();
                const FVector Face=(Track.ToUe(S,T+(T>0.?-2.:2.))-C).GetSafeNormal2D();
                RacePitCrew::FRig Rig;
                Rig.Build(Actor,Parent,Mat,Team,0);
                FPose Idle=Walk(C+Tangent*Offset,Face,0.,0.);
                const FVector R=FVector::CrossProduct(FVector::UpVector,Face);
                Idle.Hand[0]+=Face*Phase+FVector(0,0,Phase*.76);
                Idle.Elbow[0]=Bend(Idle.Shoulder[0],Idle.Hand[0],-Face-R*.45,27.,27.);
                Rig.Pose(Idle);
                Rig.SetVisible(true);
            };
            for(int32 Bay:{1,7,13,19})
            {
                const double S=FMath::Fmod(BoxFirst+BoxSpacing*Bay,Track.Length);
                Person(S,FMath::Max(Garage-.86,Track.At(S).WidthLeft+3.20),0.,Bay%5+1,29.);
            }
            for(double S:{3190.,3450.})
                if(S<Track.Length-120.) Person(S,-(Track.At(S).WidthRight+16.70),95.,6,16.);
        }
        return true;
    }
    return false;
}

int32 FPitCrewPlayback::ParkedBay(const FSimFrame& Frame,int32 Car) const
{
    if(!Geometry || Car<0 || Car>=int32(Frame.CarCount) || Car>=Cars) return INDEX_NONE;
    const SimCarStatus& S=Frame.Status[Car];
    if(S.run_state!=SIM_RUN_RUNNING || S.pit_phase!=SIM_PIT_STATIONARY ||
       !FMath::IsFinite(S.speed_mps) || FMath::Abs(S.speed_mps)>.24 ||
       !FMath::IsFinite(S.s) || !FMath::IsFinite(S.t) ||
       FMath::Abs(S.t-BoxT)>FMath::Min(BayHalf,.86) || S.t<LaneOuter+1.10) return INDEX_NONE;
    const double Along=Geometry->Delta(BoxFirst,S.s);
    const double Box=Along/BoxSpacing;
    const int32 Bay=FMath::RoundToInt(Box);
    return Bay>=0 && Bay<BoxCount && FMath::Abs(Along-Bay*BoxSpacing)<3.5 ? Bay : INDEX_NONE;
}

void FPitCrewPlayback::Scan(const FSimRecording& Recording,int64 Through)
{
    const int64 Last=FMath::Min(Through,Recording.NumPublished()-1);
    for(;Scanned<Last;)
    {
        const auto& F=Recording.Get(++Scanned);
        for(int32 Car=0;Car<FMath::Min(int32(F.CarCount),Cars);++Car)
        {
            const int32 Bay=ParkedBay(F,Car);
            auto& V=Stops[Car];
            if(V.Num() && V.Last().End==MAX_int64)
            {
                if(Bay==V.Last().Bay) continue;
                V.Last().End=Scanned;
            }
            if(Bay!=INDEX_NONE) V.Add({Scanned,MAX_int64,Bay});
        }
    }
}

bool FPitCrewPlayback::FindService(const FSimRecording& Recording,int32 Ordinal,int64& At,int32& Car)
{
    if(!Owner.IsValid()) return false;
    const int64 Last=Recording.NumPublished()-1;
    Scan(Recording,Last);
    struct FCandidate { int64 Start; int32 Driver; int32 Bay; };
    TArray<FCandidate> List;
    for(int32 C=0;C<Cars;++C)
        for(const FStop& W:Stops[C])
            if(FMath::Min(W.End,Last+1)-W.Start>=FMath::CeilToInt64((bSingleSeater ? 2.75 : Gt3ParkedWorkEnd)*SimFrameHz))
                List.Add({W.Start,C,W.Bay});
    List.Sort([](const FCandidate& A,const FCandidate& B){return A.Start<B.Start;});
    bool Used[Cars]={};
    for(const auto& K:List)
    {
        if(Used[K.Bay]) continue;
        Used[K.Bay]=true;
        if(Ordinal-->0) continue;
        At=K.Start; Car=K.Driver; ProbeCar=Car;
        const auto& P=Recording.Get(At).Status[Car];
        ProbeEye=Geometry->ToUe(P.s-5.5,P.t+4.4,3.65);
        ProbeTarget=Geometry->ToUe(P.s+.20,P.t+.70,.87);
        if(bFixedProbe)
        {
            const double BoxS=BoxFirst+K.Bay*BoxSpacing;
            ProbeEye=Geometry->ToUe(BoxS+7.6,BoxT-10.80,7.1);
            ProbeTarget=Geometry->ToUe(BoxS-.32,BoxT+3.05,1.05);
        }
        return true;
    }
    return false;
}

FPose FPitCrewPlayback::GaragePose(const FPose& Mark,double BoxS,double Progress,int32 Role,
    bool bLeaving) const
{
    if(Progress>=1.) return Mark;
    const FVector Box=Geometry->ToUe(BoxS,BoxT);
    const FVector Fwd=Flat(Geometry->ToUe(BoxS+1.,BoxT)-Box);
    const FVector Feet=FVector(Mark.Pelvis.X,Mark.Pelvis.Y,
        (Mark.Foot[0].Z+Mark.Foot[1].Z)*.5-9.);
    const double X=(Feet-Box).Dot(Fwd)*.01;
    const FVector Out=Flat(Geometry->ToUe(BoxS,BoxT+1.)-Box);
    const double Y=BoxT+(Feet-Box).Dot(Out)*.01;
    // Walk back through the corresponding open shutter, not through the
    // painted working lane between the tire marks. Stagger crossings near the
    // shutter so role rows stay apart. Origins are inside the garage,
    // clear of the back wall, not on the running surface.
    // Formula has two handlers at each corner. Their parking marks
    // often have the same longitudinal s, so clamping all of them to the
    // same door coordinate lets paired bodies overlap inside the garage.
    // Fan rear-to-front through separate standing lanes in the wide shutter.
    const int32 Rank[10]={6,8,5,7,4,2,3,1,9,0};
    const double OrderedX=.79*(Rank[FMath::Clamp(Role,0,9)]-4.5);
    const double ShutterX=bSingleSeater ? OrderedX : FMath::Clamp(X,-3.8,3.8);
    const double HomeX=bSingleSeater ? OrderedX :
        FMath::Clamp(ShutterX+(Role%2 ? .30:-.30),-4.05,4.05);
    const FVector Home=Geometry->ToUe(BoxS+HomeX,Garage+7.65);
    const FVector Door=Geometry->ToUe(BoxS+ShutterX,Garage+.64+.11*(Role%3));
    const double Route=Progress;
    // Lane-side AX handlers must skirt the nose/tail before crossing to
    // the garage side. Use the already qualified tyre marks, then go around
    // the car at the corresponding end without entering the fast lane.
    const bool bAround=bSingleSeater && (Role==2 || Role==3 || Role==6 || Role==7);
    const double DetourX=bLeaving ? (Role<4 ? (Role&1 ? 5.32 : 4.54) : (Role&1 ? -5.21 : -4.43))
        : Role<4 ? 4.88 : -4.56;
    const FVector Turn=Geometry->ToUe(BoxS+DetourX,
        BoxT+(bLeaving && bAround ? (Role&1 ? 3.60 : 2.87) : 2.70));
    const FVector End=Geometry->ToUe(BoxS+DetourX,Y);
    FVector RouteNode[5]={Home,Door,bAround?Turn:Feet,bAround?End:Feet,Feet};
    double TotalRun=0.;
    for(int32 K=0;K<4;++K) TotalRun+=(RouteNode[K+1]-RouteNode[K]).Size();
    const double Cadence=Route*TotalRun;
    double Remain=Cadence;
    FVector Base=Feet, After=Feet-Door;
    for(int32 K=0;K<4;++K)
    {
        const FVector D=RouteNode[K+1]-RouteNode[K];
        const double Length=D.Size();
        if(Length<.001) continue;
        if(Remain<=Length+.001)
        {
            Base=FMath::Lerp(RouteNode[K],RouteNode[K+1],FMath::Clamp(Remain/Length,0.,1.));
            After=D;
            if(K+2<5 && Remain>Length-50.)
            {
                const FVector Next=RouteNode[K+2]-RouteNode[K+1];
                if(!Next.IsNearlyZero())
                    After=FMath::Lerp(D.GetSafeNormal(),Next.GetSafeNormal(),MixStep(Length-50.,Length,Remain));
            }
            break;
        }
        Remain-=Length;
    }
    const FVector Heading=(bLeaving?-1.:1.)*After;
    // The path parameter counts DOWN on withdrawal. Turn the phase too,
    // so that a planted boot does not slide twice as fast as its wearer.
    const double Jog=.85;
    FPose Moving=Walk(Base,Heading,(bLeaving ? TotalRun-Cadence : Cadence)/Jog,
        Jog*MixStep(0.,.11,Route));
    if(bLeaving)
        // Withdraw backwards at the working line before turning for the
        // garage doorway. Holding the original intent avoids a snap at 1.
        Moving.Forward=Flat(FMath::Lerp(Heading,Mark.Forward,MixStep(.65,.94,Route)));
    const double PoseMix=MixStep(.88,1.,Route);
    FPose P=Blend(Moving,Mark,PoseMix);
    // Blend joint orientation, not the travelled anchor: blending the two
    // world positions cuts a diagonal across the corner of the planned path.
    if(bSingleSeater) P=RacePitHull::Translate(P,(Base-Feet)*PoseMix);
    return P;
}

bool FPitCrewPlayback::MainRoadClear(const FPose& P,double HintS)
{
    const auto Gap=[&](const FVector& World,double Radius)
    {
        double S=HintS;
        // Local longitudinal solve, independent of S wrapping at the finish.
        for(int32 I=0;I<2;++I)
        {
            const FVector C=Geometry->ToUe(S,0.);
            const FVector Tangent=Flat(Geometry->ToUe(S+1.,0.)-Geometry->ToUe(S-1.,0.));
            S+=FMath::Clamp((World-C).Dot(Tangent)*.01,-12.,12.);
        }
        const FVector C=Geometry->ToUe(S,0.);
        const FVector Out=Flat(Geometry->ToUe(S,1.)-C);
        return (World-C).Dot(Out)-100.*Geometry->At(S).WidthLeft-Radius;
    };
    double Worst=FMath::Min3(Gap(P.Pelvis,26.),Gap(P.Chest,27.),Gap(P.Head,16.));
    for(int32 Side=0;Side<2;++Side)
        Worst=FMath::Min3(Worst,Gap(P.Foot[Side],18.),Gap(P.Knee[Side],12.));
    for(int32 Side=0;Side<2;++Side)
        Worst=FMath::Min3(Worst,Gap(P.Hand[Side],12.),Gap(P.Elbow[Side],12.));
    MinMainRoadGap=FMath::Min(MinMainRoadGap,Worst);
    if(Worst<0.) ++MainRoadRejected;
    return Worst>=0.;
}

void FPitCrewPlayback::RememberProbe(int32 Car,int32 Role,const FPose& P)
{
    if(Car!=ProbeCar || Role<0 || Role>=10) return;
    auto& Report=ProbeWorkers[Role];
    Report={P.Pelvis,P.Foot[0],P.Foot[1],true};
    for(int32 I=0;I<2;++I)
    {
        Report.BoneCm[I][0]=FVector::Dist(P.Hip[I],P.Knee[I]);
        Report.BoneCm[I][1]=FVector::Dist(P.Knee[I],P.Foot[I]);
        Report.BoneCm[I][2]=FVector::Dist(P.Shoulder[I],P.Elbow[I]);
        Report.BoneCm[I][3]=FVector::Dist(P.Elbow[I],P.Hand[I]);
        Report.Toe[I]=P.ToeLift[I];
        const FVector Boot=Flat(P.Forward).RotateAngleAxis(I?6.:-6.,FVector::UpVector);
        const FVector Axis=(P.Foot[I]-P.Hip[I]).GetSafeNormal();
        const FVector Pole=P.Knee[I]-P.Hip[I];
        const FVector Actual=(Pole-Axis*Pole.Dot(Axis)).GetSafeNormal();
        const FVector Expected=(Boot-Axis*Boot.Dot(Axis)).GetSafeNormal();
        Report.KneeBootDot[I]=Actual.Dot(Expected);
        Report.KneeForwardCm[I]=Pole.Dot(Boot);
    }
}

void FPitCrewPlayback::SetRoadLift(int32 Bay,FVector Origin,FVector Forward,FVector Left,double Deploy,double Lift)
{
    auto& Fixture=RoadLifts[Bay];
    const auto& Road=RoadDimensions[Bay];
    // Rails stay at least 12cm inside the narrowest inner tyre edge.
    // Only the raised deck extends towards the sill after parking.
    const double Inside=FMath::Min(Road.Track[0]*.5-Road.HalfWidth[0],Road.Track[1]*.5-Road.HalfWidth[1])-12.;
    const double Pad=Road.Width*.5-13.;
    const double LengthScale=(Road.Wheelbase*.5-43.)/45.;
    for(int32 Side=0;Side<2;++Side)
    {
        const FVector Out=Left*(Side==0 ? 1. : -1.);
        if(auto* Part=Fixture.Rails[Side].Get())
            Part->SetWorldTransform(FTransform(Out.Rotation(),Origin+Out*Inside,FVector(1.,LengthScale,1.)));
        if(auto* Part=Fixture.Decks[Side].Get())
        {
            const double Raised=FMath::Lerp(4.,FMath::Min(Road.Ride[0],Road.Ride[1])+BodyTravelCm*Lift,Deploy);
            Part->SetWorldTransform(FTransform(Out.Rotation(),Origin+Out*FMath::Lerp(Inside,Pad,Deploy),
                FVector(1.+FMath::Max(0.,Pad-Inside)*Deploy/14.,LengthScale,Raised/12.)));
        }
    }
    Fixture.bActive=Deploy>0. || Lift>0.;
}

void FPitCrewPlayback::Apply(const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha)
{
    auto* Actor=Owner.Get();
    if(!Actor) return;
    Scan(Recording,Frame+FMath::CeilToInt64(CrewLead*SimFrameHz));
    const FSimFrame& A=Recording.Get(Frame);
    const FSimFrame& B=Recording.Get(Next);
    bool Used[Pool]={};
    bool ActiveRoadLift[Cars]={};
    int32 BayOwner[Cars];
    for(int32& Id:BayOwner) Id=INDEX_NONE;
    ActiveNow=ReadyNow=ApproachNow=ReleaseNow=0; LastAge=-1.; PoseHash=0;
    for(auto& W:ProbeWorkers) W.bShown=false;
    SelectedGearCue=0; SelectedCuePhase=INDEX_NONE; SelectedCrewRoute=1.; SelectedController=false;
    SelectedProbeTick=Frame+Alpha; SelectedBox=INDEX_NONE;
    for(int32 Car=0;Car<Cars;++Car) { bCamera[Car]=bWideCamera[Car]=false; LastVisible[Car]=0; WheelOffByCar[Car]=0; BodyLift[Car]=0.; Gt3LegGap[Car]=1000.; Gt3WheelRoom[Car]=0.; }
    // Evaluate all bays before reclaiming slots. A seek must not need a
    // second distinct frame to display the same ready crew.
    int32 BayByCar[Cars], ReadyByCar[Cars]={};
    double AgeByCar[Cars]={}, StageByCar[Cars]={}, SinceReleaseByCar[Cars]={};
    for(double& Since:SinceReleaseByCar) Since=-1.;
    for(int32& Bay:BayByCar) Bay=INDEX_NONE;
    for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
    {
        const auto& T=A.Status[Car];
        if(T.run_state!=SIM_RUN_RUNNING || !FMath::IsFinite(T.s) || !FMath::IsFinite(T.t)) continue;
        const int32 Actual=ParkedBay(A,Car);
        StageByCar[Car]=1.;
        const auto& Timeline=Stops[Car];
        if(Actual!=INDEX_NONE)
        {
            const auto* W=Timeline.FindByPredicate([&](const FStop& S){return S.Start<=Frame && Frame<S.End;});
            if(!W) continue;
            const double Elapsed=(Frame+Alpha-W->Start)/SimFrameHz;
            BayByCar[Car]=Actual;
            AgeByCar[Car]=Elapsed;
            if(ParkedBay(B,Car)!=Actual) { ++MovingRejected; ReadyByCar[Car]=2; }
            else if(!bSingleSeater && Elapsed<SettleTime) ReadyByCar[Car]=1;
            else if(Elapsed>=(bSingleSeater ? FormulaWorkEnd : Gt3WithdrawStart)) ReadyByCar[Car]=2;
            if(ReadyByCar[Car]==2) StageByCar[Car]=RetreatRoute(Elapsed,bSingleSeater);
            continue;
        }
        // Use actual registered bay and both edges of the recorded stop
        // instead of showing/hiding instantly at phase or distance gates.
        // A queued/stationary glitch shorter than settling cannot claim a bay.
        const double Time=Frame+Alpha;
        for(const auto& W:Timeline)
        {
            if(W.Bay<0 || W.Bay>=BoxCount) continue;
            if(W.End!=MAX_int64 && W.End-W.Start<=FMath::CeilToInt64(SettleTime*SimFrameHz)) continue;
            const double Until=(W.Start-Time)/SimFrameHz;
            const double Since=W.End==MAX_int64 ? -1. : (Time-W.End)/SimFrameHz;
            if(Until>0. && Until<CrewLead)
            {
                BayByCar[Car]=W.Bay; ReadyByCar[Car]=1;
                StageByCar[Car]=1.-MixStep(CrewReadyTime,CrewLead,Until);
                break;
            }
            if(Since>=0. && Since<CrewReturn)
            {
                BayByCar[Car]=W.Bay; ReadyByCar[Car]=2;
                AgeByCar[Car]=(Time-W.Start)/SimFrameHz;
                StageByCar[Car]=RetreatRoute(AgeByCar[Car],bSingleSeater);
                SinceReleaseByCar[Car]=Since;
                break;
            }
        }
    }
    if(bSingleSeater)
    {
        // Resolve a signal from the recorded bay occupant before allocating
        // any animated crew slots. A working car wins over an arriving car.
        int32 SignalCar[Cars];
        for(auto& Car:SignalCar) Car=INDEX_NONE;
        for(int32 Pass=0;Pass<2;++Pass)
        for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
        {
            const int32 Bay=BayByCar[Car];
            if(Bay!=INDEX_NONE && (ReadyByCar[Car]!=0)==(Pass!=0) && SignalCar[Bay]==INDEX_NONE)
                SignalCar[Bay]=Car;
        }
        for(int32 Bay=0;Bay<BoxCount;++Bay)
        {
            const int32 Car=SignalCar[Bay];
            uint8 Cue=0;
            if(Car!=INDEX_NONE)
            {
                const double Since=SinceReleaseByCar[Car];
                const bool bReleased=A.Status[Car].pit_phase==SIM_PIT_RELEASED;
                Cue=bReleased && Since<.90 ? 2 : Since<0. ? 1 : 0;
            }
            FormulaSignals[Bay].SetCue(Cue);
        }
    }
    for(auto& Existing:Slot)
    {
        if(!Existing.bBuilt || Existing.Car==INDEX_NONE) continue;
        if(BayByCar[Existing.Car]==INDEX_NONE)
        {
            for(auto& Rig:Existing.Rig) Rig.SetVisible(false);
            for(auto& Prop:Existing.Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
            Existing.Car=INDEX_NONE;
        }
    }
    // Service wins any duplicate bay claim; then readiness (normal App
    // plans have distinct assigned bays).
    for(int32 Pass=0;Pass<2;++Pass)
    for(int32 Car=0;Car<FMath::Min(int32(A.CarCount),Cars);++Car)
    {
        const int32 Bay=BayByCar[Car], Ready=ReadyByCar[Car];
        const bool bReady=Ready!=0;
        const double Age=AgeByCar[Car];
        const double Staging=StageByCar[Car];
        if(Bay==INDEX_NONE || bReady!=(Pass!=0) || BayOwner[Bay]!=INDEX_NONE) continue;
        int32 I=INDEX_NONE;
        for(int32 K=0;K<Pool;++K) if(Slot[K].Car==Car && !Used[K]) { I=K;break; }
        if(I==INDEX_NONE)
        {
            for(int32 K=0;K<Pool;++K) if(!Used[K] && Slot[K].Car==INDEX_NONE) { I=K;break; }
        }
        if(I==INDEX_NONE) continue;
        auto& Crew=Slot[I];
        Used[I]=true; BayOwner[Bay]=Car;
        if(!Crew.bBuilt)
        {
            UMaterialInterface* Mat=LoadObject<UMaterialInterface>(nullptr,
                TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
            if(!Mat) continue;
            if (bSingleSeater)
            {
                // Two handlers per corner, two jack operators. The existing
                // GT3 three-person choreography is never time-compressed.
                for (int32 R=0;R<10;++R)
                    Crew.Rig[R].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,R>=8 ? 2 : R%2);
                for (int32 J=0;J<16;++J)
                    Crew.Prop[J]=J<8 ? FFormulaGrid::CreatePitWheel(Actor,J<4)
                                    : BuildProp(Actor,Mat,J<12 ? 4 : J<14 ? 9 : 17);
            }
            else
            {
                for(int32 Role=0;Role<4;++Role) Crew.Rig[Role].Build(Actor,Actor->GetRootComponent(),Mat,Bay%6,
                    Role==3 ? 2 : Role);
                for(int32 K=13;K<16;++K) Crew.Prop[K]=BuildProp(Actor,Mat,K);
                for(int32 Type=2;Type<13;++Type)
                    if(!bRoadSport || (Type!=3 && (Type<6 || Type>8)))
                        Crew.Prop[Type]=BuildProp(Actor,Mat,bRoadSport && Type==2 ? 20 : Type<9 ? Type : Type<11 ? 0 : 1);
            }
            Crew.bBuilt=true;
        }
        if(Crew.Car!=Car)
        {
            Crew.Car=Car;
            for(auto& Rig:Crew.Rig) Rig.SetTeam(Bay%6);
        }
        // The GT3 prop mask is built from this recorded frame; do not hide
        // then re-show an unchanged tool, since each transition dirties its
        // render state. Formula owns its separate reconciliation.
        uint32 VisibleGt3Props=0;
        const auto& T=A.Status[Car];
        const double BoxS=BoxFirst+Bay*BoxSpacing;
        // Fixed high pit-wall view across the lane. Keep the whole working
        // line in depth, instead of hiding the crew under the HUD/garage shadow.
        const auto FrameWide=[&]()
        {
            Eye[Car]=Geometry->ToUe(BoxS+3.15,BoxT-9.90,5.60);
            Target[Car]=Geometry->ToUe(BoxS-1.36,BoxT+1.25,1.12);
            bWideCamera[Car]=true;
        };
        const double S=bReady?BoxS:T.s;
        const double Lateral=bReady?BoxT:T.t;
        const FVector Center=Geometry->ToUe(S,Lateral);
        const FVector Along=Flat(Geometry->ToUe(S+1.,Lateral)-Geometry->ToUe(S-1.,Lateral));
        const FVector Left=Flat(Geometry->ToUe(S,Lateral+1.)-Center);
        const auto Ground=[&](double X,double Y)
        {
            return Geometry->ToUe(S+X*.01,Lateral+Y*.01);
        };
        // Secondary parked or moving vehicles may cross this bay. Keep work
        // disabled if anyone other than the serviced car occupies its apron.
        bool bOccupied=false;
        for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
        {
            if(Other==Car || A.Status[Other].run_state==SIM_RUN_WITHDRAWN) continue;
            const auto& O=A.Status[Other];
            if(O.t>LaneOuter-.12 && FMath::Abs(Geometry->Delta(S,O.s))<6.9)
            { bOccupied=true;break; }
        }
        const bool bReleased=T.pit_phase==SIM_PIT_RELEASED;
        const double Since=SinceReleaseByCar[Car];
        const bool bSignalGreen=bReleased && (Since<0. || Since<.90);
        if(Car==ProbeCar)
        {
            SelectedGearCue=bSignalGreen ? 2 : Since<0. ? 1 : 0;
            SelectedCuePhase=int32(T.pit_phase);
            SelectedBox=Bay;
            SelectedCrewRoute=Staging;
        }
        const auto Place=[&](int32 Id,const FVector& At,const FVector& Dir)
        {
            if(auto* P=Crew.Prop[Id].Get())
            {
                P->SetWorldLocationAndRotation(At,Dir.Rotation());
                VisibleGt3Props|=1u<<Id;
            }
        };
        if (bSingleSeater)
        {
            MarkCue(bSignalGreen,Since,Ready,Staging,bReleased);
            FormulaService(Crew,Car,Bay,Ready,Age,bOccupied,A,B,Alpha,Staging);
            continue;
        }
        // The controller is the one person who stays by the safe garage-side
        // edge while crew and tools move away. Never walk across the car's nose.
        auto& Controller=Crew.Rig[3];
        bool bControllerVisible=false;
        const double GuideT=FMath::Min(BoxT+3.25,Garage-1.40);
        if(GuideT>BoxT+2.65)
        {
            const FVector Foot=Geometry->ToUe(BoxS+3.40,GuideT);
            const FVector Driver=CentreForCar(*Geometry,T,B.Status[Car],Alpha);
            FPose P=Walk(Foot,Driver-Foot,0.,0.);
            const FVector Side=FVector::CrossProduct(FVector::UpVector,P.Forward);
            const double Gesture=bSignalGreen ? FMath::Sin(UE_PI*FMath::Clamp((Since<0.?0.:Since)/.9,0.,1.)) : 0.;
            P.Hand[1]=P.Shoulder[1]+P.Forward*(bSignalGreen ? 17.+26.*Gesture : 35.)+FVector(0,0,bSignalGreen ? -19.+14.*Gesture : -18.);
            P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],Side-P.Forward*.5,27.,27.);
            P.HeadForward=(Driver+FVector(0.,0.,82.)-P.Head).GetSafeNormal();
            const double GuideRoute=Since>=0. ? 1.-MixStep(.90,5.95,Since) : Ready==1 ? Staging : 1.;
            P=GaragePose(P,BoxS,GuideRoute,3,Since>=0.);
            if(MainRoadClear(P,BoxS))
            {
                Controller.Pose(P); bControllerVisible=true; RememberProbe(Car,3,P);
                const FVector Paddle= P.Hand[1]+FVector(0.,0.,27.);
                const FVector Face=Flat(Driver-Paddle);
                if(Since<0. || bSignalGreen) Place(bSignalGreen?14:13,Paddle,Face);
                ++ControllerSamples;
                if(Car==ProbeCar) SelectedController=true;
            }
            Place(15,Geometry->ToUe(BoxS+2.42,BoxT,.014),Along);
        }
        MarkCue(bSignalGreen,Since,Ready,Staging,bReleased);
        const auto Lat=[&](const FVector& V){return Lateral+.01*FVector::DotProduct(V-Center,Left);};
        // Occupancy blocks manual wheel work below; it must not collapse an
        // already raised lift under the parked car when adjacent traffic moves.
        const auto Support=RoadPitTimeline::Evaluate(Age,!bReady,Bay==Car);
        const double Rise=bRoadSport ? Support.Lift : !bOccupied && !bReady
            ? MixStep(LiftBegin,LiftTop,Age)*(1.-MixStep(DropBegin,DropDone,Age)) : 0.;
        BodyLift[Car]=BodyTravelCm*Rise;
        const auto Hub=[&](int32 Index){
            return FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Car*4+Index].position),
                SimCoords::ToUeLocation(B.Wheel[Car*4+Index].position),Alpha)+FVector(0,0,5.*Rise);
        };
        const int32 FrontGarage=FVector::DotProduct(Hub(1)-Hub(0),Left)>0. ? 1 : 0;
        const int32 RearGarage=FVector::DotProduct(Hub(3)-Hub(2),Left)>0. ? 3 : 2;
        if(!bRoadSport && Rise>.012)
        {
            for(int32 Leg=0;Leg<3;++Leg)
            {
                if(auto* Foot=Crew.Prop[6+Leg].Get())
                {
                    const FVector Pad=Ground(Leg<2?129.:-134.,Leg==0?59.:Leg==1?-59.:0.);
                    Foot->SetWorldTransform(FTransform(FRotator(90.,0.,0.),Pad,
                        FVector((10.+BodyLift[Car])/15.,1.,1.)));
                    VisibleGt3Props|=1u<<(6+Leg);
                }
            }
        }
        FVector Staged[3];
        int32 N=0, Waiting=0;

        // A tyre may extend slightly past the paint, never past the clear
        // edge strip. Leave the crew on the apron. Check both recorded
        // frames for other cars before borrowing this strip.
        TArray<RacePitHull::FHull,TInlineAllocator<4>> Adjacent;
        bool bClearEdge=!bOccupied;
        for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
        {
            if(Other==Car) continue;
            const auto Near=[&](const SimCarStatus& O)
            {
                return O.run_state!=SIM_RUN_WITHDRAWN && O.t>LaneOuter-1.83 &&
                    FMath::Abs(Geometry->Delta(S,O.s))<7.5;
            };
            if(!Near(A.Status[Other]) && !Near(B.Status[Other])) continue;
            bClearEdge=false;
            // The second car can be pointing 18 degrees into its own
            // box. A 7.5 m rectangular proximity test alone used to move
            // the mechanic by metres even when no part of that car came
            // close. Preserve both recorded frames for the narrow phase.
            const auto AddShell=[&](const FSimFrame& Sample)
            {
                const auto& V=Sample.Status[Other];
                if(V.run_state!=SIM_RUN_WITHDRAWN)
                    Adjacent.Add(ChassisHull(Sample,Sample,Other,0.,Geometry->ToUe(V.s,V.t),Left,0.,false,
                        bRoadSport ? &RoadDimensions[Other] : nullptr));
            };
            AddShell(A);
            AddShell(B);
        }
        // Keep the existing outer bound on the apron shoulder. Below we
        // check the moving shell against the full pose, not just the feet.
        // Wheel staging still obeys the conservative paint-line check.
        const double CrewEdge=LaneOuter-.37;
        const double LaneX=FMath::Max(-150.,(CrewEdge-Lateral)*100.+21.);
        const auto Hull=ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,T,B.Status[Car],Alpha),
            Left,BodyLift[Car],false,bRoadSport ? &RoadDimensions[Car] : nullptr);
        // Stand off the garage-side fender. Reach the flank from outside;
        // do not make the air-jack operator reach over/into the bonnet.
        const FRoadPitDimensions* Road=bRoadSport ? &RoadDimensions[Car] : nullptr;
        const auto TyreRadius=[&](int32 K){return Road ? Road->Radius[K/2] : 36.;};
        const auto HalfWidth=[&](int32 K){return Road ? Road->HalfWidth[K/2] : 15.8;};
        const auto TreadAxis=[&](int32 K){
            return Road ? FQuat::Slerp(SimCoords::ToUeRotation(A.Wheel[Car*4+K].orientation),
                SimCoords::ToUeRotation(B.Wheel[Car*4+K].orientation),Alpha).GetRightVector() : Left;
        };
        FVector RoadJackAnchor=Center, RoadJackGrip=Center;
        if(Road)
        {
            if(Support.Deploy>0. || Support.Lift>0.)
            {
                // Rails remain in the bay and are visible long before the car arrives.
                // The operator extends both padded lifting beams only when parked.
                FVector Origin=Hull.Origin; Origin.Z=Center.Z;
                const FVector Nominal=Geometry->ToUe(BoxS,BoxT)-Along*((Road->FrontFraction-.5)*Road->Wheelbase);
                Origin=FMath::Lerp(Nominal,Origin,Support.Deploy);
                SetRoadLift(Bay,Origin,Flat(FMath::Lerp(Along,Flat(Hull.Fwd),Support.Deploy)),
                    Flat(FMath::Lerp(Left,Flat(Hull.Side),Support.Deploy)),Support.Deploy,Support.Lift);
                ActiveRoadLift[Bay]=true;
            }
            RoadJackAnchor=Hull.Origin+Flat(Hull.Side)*(Road->Width*.5+24.);
            RoadJackAnchor.Z=Center.Z;
            RoadJackGrip=RoadJackAnchor+Flat(Hull.Side)*38.+FVector(0,0,89.);
        }
        const FVector Coupler=Road ? RoadJackGrip : Ground(226.,101.)+FVector(0,0,58.+BodyLift[Car]);

        for(int32 Role=0;Role<3;++Role)
        {
            auto& Rig=Crew.Rig[Role];
            if(bOccupied && !bReady) { Rig.SetVisible(false);++Blocked;continue; }
            const bool bJack=Role==2, bLane=Role==1;
            const double Side=bLane?-1.:1.;
            const double GateX=bJack?269.:bLane?((Ready==2 || Age>=9.02)?-386.:345.):-113.;
            const FVector Gate=Geometry->ToUe(BoxS+GateX*.01,FMath::Min(BoxT+3.07,Garage-1.50));
            if(bReady || Age>=9.02)
            {
                // Keep all feet and equipment behind the working line,
                // regardless of how the arriving car steers into its box.
                const double GateT=FMath::Min(BoxT+3.07,Garage-1.50);
                const double GuardT=FMath::Max(BoxT+2.45,LaneOuter+1.90);
                if(GateT-.43<GuardT) { Rig.SetVisible(false); ++Blocked; continue; }
                const double GateS=BoxS+GateX*.01;
                double Stand=1.;
                for(int32 Other=0;Other<FMath::Min(int32(A.CarCount),Cars);++Other)
                {
                    const auto& O=A.Status[Other];
                    const auto& Q=B.Status[Other];
                    if(O.run_state==SIM_RUN_WITHDRAWN) continue;
                    if(!FMath::IsFinite(O.s) || !FMath::IsFinite(Q.s) ||
                        !FMath::IsFinite(O.t) || !FMath::IsFinite(Q.t)) continue;
                    const double DS=Geometry->Delta(GateS,O.s)+Alpha*Geometry->Delta(O.s,Q.s);
                    const double DT=FMath::Lerp(O.t,Q.t,Alpha)-GateT;
                    const double Threat=(1.-MixStep(2.20,5.70,FMath::Abs(DS)))*
                        (1.-MixStep(.58,2.55,FMath::Abs(DT)));
                    Stand=FMath::Min(Stand,1.-.24*Threat);
                }
                const double Route=FMath::Min(Staging,Stand);
                // Feet stay planted across the working line. Track the arriving
                // driver with the helmet and transfer weight once, progressively
                // lowering the torso and presenting the tool, never stepping out.
                const auto& NextStatus=B.Status[Car];
                const double CarS=T.s+Alpha*Geometry->Delta(T.s,NextStatus.s);
                const FVector Watching=Geometry->ToUe(CarS,FMath::Lerp(T.t,NextStatus.t,Alpha),1.05);
                const double Brace=Ready==1 ? RaceCrewMotion::ReadyWeight(Geometry->Delta(CarS,BoxS),Role) : 0.;
                const FVector Facing=Flat(-Along*.45-Left);
                auto P=ApronStance(Gate,Facing,Watching,Brace,Role,Frame+Alpha);
                bool Moved=false;
                const double Shell=GuardCrew(P,Hull,Along,Left,[&](const FPose& Q)
                    {return FMath::Min(Lat(Q.Foot[0]),Lat(Q.Foot[1]))>GuardT+.11 && Lat(Q.Pelvis)<Garage-.25;},Moved);
                RecordChassis(Shell,Moved,Car,Role,Age);
                P=GaragePose(P,BoxS,Route,Role,Ready==2);
                if(!MainRoadClear(P,BoxS)) { Rig.SetVisible(false); continue; }
                if(Ready==2 && Route<1. && Route>0.)
                    RecordWithdraw(Hull.PoseGap(P),P,Geometry->ToUe(BoxS,BoxT),Along,Car,Role,Age);
                if(Route<1.) ++GarageMotionSamples;
                const int32 ToolId=bJack?2:4+Role;
                if(auto* Held=Crew.Prop[ToolId].Get())
                {
                    Held->SetWorldLocationAndRotation(P.Hand[1]+P.HandForward[1]*4.,P.HandForward[1].Rotation());
                    VisibleGt3Props|=1u<<ToolId;
                }
                Rig.Pose(P); Rig.SetVisible(true);
                RememberProbe(Car,Role,P);
                ++Waiting; ++ActiveNow; ++LastVisible[Car]; ++ReadyNow;
                const double LineMargin=(GateT-.43-GuardT)*100.;
                MinReadyMargin=FMath::Min(MinReadyMargin,LineMargin);
                if(Ready==1 && T.pit_phase==SIM_PIT_IN_LANE) { ++ApproachNow; ++ApproachSamples; }
                if(Ready==2 || !bReady) { ++ReleaseNow; ++ReleaseSamples; }
                for(const FVector& V:{P.Foot[0],P.Foot[1],P.Head,P.Hand[1]})
                    for(int32 Axis=0;Axis<3;++Axis)
                        PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(V[Axis]*10.)));
                continue;
            }
            const int32 Front=bLane ? 1-FrontGarage : FrontGarage;
            const int32 Rear=bLane ? 5-RearGarage : RearGarage;
            const bool bRear=Age>=4.16;
            const int32 Corner=bRear ? Rear : Front;
            constexpr double RearDelay=3.16;
            const double Job=Age-(bRear ? RearDelay : 0.);
            const bool bTravelRear=Age>3.38 && Age<4.38;
            // Move between the two tyres, not across one of them. The
            // operator has a boot-width reserve on each side of the stance.
            const double RunningY=bLane ? LaneX : 153.;
            constexpr double Split=66.;
            const auto Transfer=[](double Clock){return MixStep(2.44,3.085,Clock);};
            const FVector Out=Side*Flat(Hull.Side);
            const FVector Forward=Flat(Hull.Fwd);
            const auto WheelStand=[&](int32 W,double Delta)
            {
                const FVector Pin=Hub(W);
                FVector Floor=Pin+Forward*Delta+Out*((bLane?147.:149.)-(Pin-Hull.Origin).Dot(Out));
                if(bLane) Floor+=Left*FMath::Max(0.,100.*(CrewEdge-Lat(Floor))+21.);
                Floor.Z=Center.Z;
                return Floor;
            };
            const auto FeetAt=[&](double Now)
            {
                if(bJack)
                {
                    FVector Jack=Road ? RoadJackAnchor+Flat(Hull.Side)*50. : Ground(288.,134.);
                    if(Road) Jack.Z=Center.Z;
                    return Now<1.45 ? Segment(Gate,Jack,.18,1.45,Now) :
                        Segment(Jack,Gate,7.86,8.99,Now);
                }
                const bool Reared=Now>=4.16;
                const double Clock=Now-(Reared ? RearDelay : 0.);
                const double Shift=Split*(1.-2.*Transfer(Clock));
                const FVector FrontWork=WheelStand(Front,Split);
                const FVector FrontDone=WheelStand(Front,-Split);
                const FVector RearWork=WheelStand(Rear,Split);
                const FVector RearDone=WheelStand(Rear,-Split);
                if(Now<2.05)
                {
                    if(!bLane) return Segment(Gate,FrontWork,.18,1.78,Now);
                    const FVector Bend=Ground(347.,RunningY);
                    return Now<1.29 ? Segment(Gate,Bend,.18,1.29,Now) :
                        Segment(Bend,FrontWork,1.29,1.91,Now);
                }
                if(Now>=3.38 && Now<4.39) return Segment(FrontDone,RearWork,3.38,4.39,Now);
                if(Now>=6.54)
                {
                    if(!bLane) return Segment(RearDone,Gate,6.54,8.87,Now);
                    const FVector Bend=Ground(-386.,RunningY);
                    const FVector Stow=Geometry->ToUe(BoxS-3.86,FMath::Min(BoxT+3.07,Garage-1.50));
                    const double StepOut=MixStep(6.42,6.67,Now)*(1.-MixStep(6.71,7.,Now));
                    return Now<7.38 ? Segment(RearDone,Bend,6.54,7.38,Now)+Out*(1.05*StepOut) :
                        Segment(Bend,Stow,7.38,9.02,Now);
                }
                return WheelStand(Reared?Rear:Front,Shift);
            };
            const FVector At=FeetAt(Age), Travel=FeetAt(Age+.045)-FeetAt(Age-.045);
            const double Pace=MixStep(.8,16.,Travel.Size2D());
            const FVector WorkHub=Hub(Corner);
            const FVector AirAnchor=Ground(292.,264.)+FVector(0,0,3.);
            const double HoldLine=bJack ? MixStep(1.72,2.12,Age)*(1.-MixStep(6.72,7.25,Age)) : 0.;
            const FVector Tool=bJack?Coupler:WorkHub+Out*32.;
            // Integrate the piecewise-linear route, not distance to the
            // start, which decreases on the way back and inverts the gait.
            double Distance=0.;
            FVector LastMark=Gate;
            for(double Time:{1.29,1.45,1.78,2.05,2.44,3.085,3.38,4.39,5.60,6.245,6.54,7.38,7.86})
            {
                if(Age<=Time) break;
                const FVector Mark=FeetAt(Time);
                Distance+=FVector::Dist2D(LastMark,Mark);
                LastMark=Mark;
            }
            Distance+=FVector::Dist2D(LastMark,At);
            const FVector CrossAim=bJack ? Flat(Tool-At) : -Out;
            const double StepAcross=MixStep(3.24,3.64,Age)*(1.-MixStep(4.20,4.60,Age));
            const FVector Aim=Flat(FMath::Lerp(FMath::Lerp(CrossAim,Flat(Travel),Pace*.44),
                -Along*.996-Out*.08,StepAcross));
            const double Squat=bJack ?
                FMath::Max(.74*HoldLine,
                    FMath::Max(MixStep(1.05,1.49,Age)*(1.-MixStep(1.76,2.29,Age)),
                               MixStep(6.76,7.02,Age)*(1.-MixStep(7.29,7.57,Age)))) :
                MixStep(bRear?4.13:1.38,bRear?4.62:1.90,Age)*
                    (1.-MixStep(bRear?6.495:3.34,bRear?6.96:3.81,Age));
            const double Press=bJack ? 0. : RaceCrewMotion::GunPulse(Job,false);
            const FVector Up=FVector::UpVector;
            const double Change=Transfer(Job);
            const double ReachSide=1.-2.*Change;
            const FVector WorkDir=Flat(-Forward*ReachSide-.54*Out);
            auto Working=Service(At,bJack?Tool:At+WorkDir*50.,Press,bJack);
            if(!bJack)
            {
                const double Pull=4.*Change*(1.-Change);
                const FVector Crouch=Up*(-11.+18.*Pull);
                const double Window=MixStep(2.7,3.13,Job)*(1.-MixStep(3.42,3.94,Job));
                const FVector Lean=Crouch+WorkDir*(2.4-4.*Pull)+Out*(5.+12.*Pull+10.5*Window);
                Working.Pelvis+=Crouch;
                Working.Chest+=Lean; Working.Head+=Lean+Out*(3.+1.*Pull);
                for(int32 H=0;H<2;++H)
                {
                    const double D=H ? 1. : -1.;
                    Working.Shoulder[H]+=Lean;
                    const double NearSide=120.-(Working.Shoulder[H]-Hull.Origin).Dot(Out);
                    Working.Shoulder[H]+=Out*FMath::Max(0.,NearSide);
                    Working.Hip[H]=Working.Pelvis+Along*Side*9.*D;
                    Working.Foot[H]=At+Along*Side*D*12.+Out*(D*4.)+Up*9.;
                    Working.Knee[H]=Bend(Working.Hip[H],Working.Foot[H],Out*.22+Forward*D*Side,43.,43.);
                }
            }
            auto P=Blend(Walk(At,Aim,Distance,Pace),Working,Squat);
            // Keep the incoming brace when the car stops and the folded
            // stance as work ends. Release and work use the same door mark.
            const double Start=1.-MixStep(SettleTime,SettleTime+.24,Age);
            const double ExitBlend=MixStep(8.68,Gt3WithdrawStart,Age);
            if(Start>0. || ExitBlend>0.)
            {
                const FVector Facing=Flat(-Along*.45-Left);
                const FVector Watching=Center+FVector::UpVector*105.;
                const auto Mark=ApronStance(At,Facing,Watching,Start>0.?1.:0.,Role,Frame+Alpha);
                P=Blend(P,Mark,FMath::Max(Start,ExitBlend));
            }
            const double AxialWant=Road ? 2.*HalfWidth(Corner)+2.25 : 33.85;
            const double TyreStrip=LaneOuter-(bClearEdge ? .60 : 0.);
            const double AxialSpace=bLane ? (Lat(WorkHub)-TyreStrip)*100.-(Road?HalfWidth(Corner)+.9:16.7) : 50.;
            const double Axial=FMath::Min(AxialWant,AxialSpace);
            const bool bCanSwap=Axial>=(Road?2.*HalfWidth(Corner)+.4:32.) && !bJack && (!Road || Support.CanRemove());
            const double T0=bRear?2.05:2.14;
            const double From=T0+.035;
            const double OffEnd=3.12;
            const double OnEnd=3.24;
            const double Pull=MixStep(From,From+.35,Job);
            const double SetAside=Change;
            const double NewLead=1.-Change;
            const double Seat=MixStep(OffEnd,OnEnd,Job);
            const double RestZ=Center.Z+(Road?TyreRadius(Corner):bRear?35.5:34.5);
            const auto KeepGrounded=[&](FVector V,double A){V.Z=FMath::Lerp(WorkHub.Z,RestZ,A);return V;};
            const FVector Off=KeepGrounded(WorkHub+Out*Axial*Pull-Forward*(2.*Split*SetAside),SetAside);
            const FVector On=KeepGrounded(WorkHub+Out*Axial*(1.-Seat)+Forward*(2.*Split*NewLead),NewLead);
            const bool bOff=bCanSwap && Job>=From && Job<OnEnd;
            const int32 GunHand=bJack || bLane==(Change>.5) ? 1 : 0;
            const bool bGun=!bJack && !bOff && !bTravelRear && (Job>=1.72 && Job<3.35);
            const double HandOver=MixStep(2.535,2.919,Job);
            const FVector Handling=FMath::Lerp(Off,On,HandOver);
            if(!bJack)
            {
                // Keep the gun in the working hand through the nut impulse.
                // The other hand braces the tyre. Handover follows a short
                // arc above the tread, leading the upper body through the turn.
                const double Holding=MixStep(From,From+.265,Job)*(1.-MixStep(2.99,3.24,Job));
                const double Reach=MixStep(1.45,1.86,Job)*(1.-MixStep(3.35,3.64,Job));
                const FVector R=FVector::CrossProduct(Up,P.Forward);
                FVector End=WorkHub+Out*(Road?HalfWidth(Corner)+.1:15.9);
                if(Road)
                {
                    // Visit the road wheel bolt circle instead of aiming every
                    // impact at the GT3 centre-lock. Timing follows this service replay.
                    const double Phase=Job<From ? (Job-1.72)/(From-1.72) : (Job-OnEnd)/(.18);
                    const int32 Bolt=FMath::Clamp(FMath::FloorToInt(Phase*5.),0,4);
                    const double Angle=double((Bolt*2)%5)*2.*UE_PI/5.;
                    End+=4.15*(Forward*FMath::Sin(Angle)+Up*FMath::Cos(Angle));
                }
                const FVector Axis=-Out;
                const FVector GunGrip=End-Axis*(23.4+.30*(1.-Press));
                for(int32 H=0;H<2;++H)
                {
                    const double D=H?1.:-1.;
                    const FVector Brace=WorkHub+(Forward*ReachSide*.66+Up*.76)*44.5+Out*34.;
                    const FVector OldHand=Off+(Forward*.75+Up*.66)*44.+Out*(D*3.5+6.);
                    const FVector NewHand=On+(-Forward*.75+Up*.66)*44.+Out*(D*3.5+6.);
                    const double Arc=4.*HandOver*(1.-HandOver);
                    const FVector Regrip=FMath::Lerp(OldHand,NewHand,HandOver)+Up*(12.*Arc)+Out*(9.*Arc);
                    const FVector Rest=P.Shoulder[H]+P.Forward*6.+R*D*4.+Out*7.-Up*46.;
                    FVector Want=FMath::Lerp(Rest,FMath::Lerp(H==GunHand ? GunGrip : Brace,Regrip,Holding),Reach);
                    const double Wide=MixStep(1.23,1.72,Age)*(1.-MixStep(6.58,7.,Age));
                    const double Outside=FMath::Lerp(125.,119.8,H==GunHand?Reach:0.);
                    Want+=Out*(Wide*FMath::Max(0.,Outside-(Want-Hull.Origin).Dot(Out)));
                    // A small protraction at the shoulder closes the socket
                    // without scaling either forearm or the tool in motion.
                    const FVector Arm=Want-P.Shoulder[H];
                    const double Advance=FMath::Clamp(Arm.Size()-53.76,0.,6.8);
                    P.Shoulder[H]+=Arm.GetSafeNormal()*(Advance*Reach);
                    P.Hand[H]=P.Shoulder[H]+(Want-P.Shoulder[H]).GetClampedToMaxSize(53.8);
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],-P.Forward*.82+Out*1.52+R*D*.36-Up*.46,27.,27.);
                    const FVector Tip=FMath::Lerp(H==GunHand ? End : WorkHub,Handling,Holding);
                    P.HandForward[H]=FMath::Lerp(P.Hand[H]-P.Elbow[H],Tip-P.Hand[H],Reach).GetSafeNormal();
                }
            }
            if(bJack && Road)
            {
                const double Reach=MixStep(1.18,1.48,Age)*(1.-MixStep(7.53,7.91,Age));
                for(int32 H=0;H<2;++H)
                {
                    const FVector Across=Flat(Hull.Fwd)*(H?5.:-5.);
                    const FVector Relax=P.Shoulder[H]+P.Forward*10.-Up*42.;
                    const FVector Wanted=FMath::Lerp(Relax,RoadJackGrip+Across,Reach);
                    P.Hand[H]=P.Shoulder[H]+(Wanted-P.Shoulder[H]).GetClampedToMaxSize(53.);
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Out+Across*.08-Up*.55,27.,27.);
                    P.HandForward[H]=(RoadJackAnchor-P.Hand[H]).GetSafeNormal();
                }
            }
            else if(bJack)
            {
                // Air lance connects once, supports both jobs and is pulled
                // clear before the operator checks both mechanics and waves.
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                // Keep tension off the coupling, holding its upper span
                // while the nozzle stays fixed. Glance across both front
                // mechanics, then check down the sides before release.
                const FVector Grip=FMath::Lerp(AirAnchor,Coupler,.81);
                const double Connect=MixStep(1.24,1.63,Age)*(1.-MixStep(7.25,7.79,Age));
                const FVector Guide=P.Shoulder[0]+R*4.+Out*8.-Up*39.;
                P.Hand[0]=P.Shoulder[0]+(FMath::Lerp(Guide,Grip,Connect)-P.Shoulder[0]).GetClampedToMaxSize(53.);
                P.Elbow[0]=Bend(P.Shoulder[0],P.Hand[0],Out+Along*.75-Up*.53,27.,27.);
                P.HandForward[0]=HoldLine>.1 ? (AirAnchor-Coupler).GetSafeNormal() : P.Forward;
                const double Wave=MixStep(7.48,7.68,Age)*(1.-MixStep(8.10,8.29,Age));
                const FVector Direction=Flat(Along*.28+Out*1.);
                const FVector LanceSeat=Coupler+Direction*26.;
                const FVector Low=FMath::Lerp(P.Shoulder[1]+P.Forward*8.+Out*7.-Up*45.,LanceSeat,Connect);
                const FVector Raise=P.Shoulder[1]+R*9.+P.Forward*34.+Up*29.;
                P.Hand[1]=P.Shoulder[1]+(FMath::Lerp(Low,Raise,Wave)-P.Shoulder[1]).GetClampedToMaxSize(53.);
                P.HandForward[1]=FMath::Lerp(-Direction,P.Forward,Wave);
                P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],R*.58+Out*.79+Along*.76-Up*.57,27.,27.);
            }
            P.HeadForward=FMath::Lerp(P.Forward,(Tool-P.Head).GetSafeNormal(),Squat*.72);
            if(HoldLine>0.)
            {
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                const double Watch=MixStep(2.22,2.68,Age)-2.*MixStep(3.51,4.15,Age)+1.63*MixStep(5.44,5.95,Age);
                P.HeadForward=(P.Forward+R*(Watch*.31*HoldLine)-FVector::UpVector*.28).GetSafeNormal();
            }
            const auto Margin=[&](const FVector& V,double R){return 100.*(Lat(V)-CrewEdge)-R;};
            // At the line, shorten the lateral part of the step instead of
            // briefly dropping the worker between the front and rear jobs.
            for(int32 Leg=0;Leg<2;++Leg)
            {
                const double Under=FMath::Max(0.,.7-Margin(P.Foot[Leg],13.));
                P.Foot[Leg]+=Left*Under;
                P.Knee[Leg]+=Left*(Under*.45);
            }
            // Aim a planted knee between the walk pole and the open
            // crouch pole. The old linearly interpolated solver would flip
            // through the thigh when the two bends crossed.
            if(!bJack)
            {
                const double FacingAngle=FMath::Atan2(Aim.Dot(Forward)*Side,-Aim.Dot(Out));
                for(int32 Leg=0;Leg<2;++Leg)
                {
                    const double D=Leg?1.:-1.;
                    const double Turn=FMath::Lerp(FacingAngle,1.76*D,Squat);
                    const FVector Pole=-Out*FMath::Cos(Turn)+Forward*(Side*FMath::Sin(Turn));
                    const FVector Delta=P.Foot[Leg]-P.Hip[Leg];
                    if(Delta.SizeSquared()>85.88*85.88)
                        P.Foot[Leg]=P.Hip[Leg]+Delta.GetSafeNormal()*85.88;
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],Pole,43.,43.);
                }
            }
            // Keep boot/knee volumes out of all four actual wheel envelopes.
            // A tangent plane at the outer sidewall is conservative. We
            // correct the affected joint toward the safe apron, not hide the actor.
            for(int32 Leg=0;Leg<2;++Leg) for(int32 K=0;K<4;++K)
            {
                const FVector W=Hub(K);
                const double Direction=K==FrontGarage || K==RearGarage ? 1. : -1.;
                const auto Clear=[&](FVector& Joint,double Radius)
                {
                    const FVector Offset=Joint-W;
                    const double Radial=FMath::Sqrt(FMath::Square(FVector::DotProduct(Offset,Along))+FMath::Square(Offset.Z));
                    const double AxleDist=Direction*FVector::DotProduct(Offset,Left);
                    // Correct only nearby joints, never pull a joint from
                    // the opposite side of the car through the chassis.
                    if(Radial>(Road?Road->Radius[K/2]:36.)+Radius || AxleDist<-(Road?HalfWidth(K)+1.2:17.) || AxleDist>HalfWidth(K)+Radius) return;
                    const double Want=HalfWidth(K)+Radius+.7;
                    const FVector Nudge=Left*Direction*(Want-AxleDist);
                    if(Margin(Joint+Nudge,Radius)>=0.) Joint+=Nudge;
                    else Joint+=Along*(FVector::DotProduct(Offset,Along)>=0.?1.:-1.)*
                        FMath::Max(0.,(Road?Road->Radius[K/2]:36.)+Radius+.7-FMath::Abs(FVector::DotProduct(Offset,Along)));
                };
                Clear(P.Knee[Leg],9.);
                Clear(P.Foot[Leg],12.);
            }
            if(!bJack && bOff)
            {
                // Roll the spare through the path between the pad and hub.
                // Offset a knee or boot longitudinally away from the rim,
                // with the same stand-off as the stationary-tyre test.
                for(const FVector* V:{&Off,&On}) for(int32 Leg=0;Leg<2;++Leg)
                    for(FVector* Joint:{&P.Foot[Leg],&P.Knee[Leg]})
                    {
                        const FVector D=*Joint-*V;
                        const double ZDiff=D.Z, XDiff=FVector::DotProduct(D,Along);
                        const double Radius=Joint==&P.Foot[Leg]?12.:9.;
                        const double Tread=Road?Road->Radius[Corner/2]:36.;
                        if(FMath::Abs(FVector::DotProduct(D,Left))>=HalfWidth(Corner)+Radius || FMath::Abs(ZDiff)>=Tread+Radius) continue;
                        const double Need=FMath::Sqrt(FMath::Max(0.,FMath::Square(Tread+Radius)-ZDiff*ZDiff));
                        if(FMath::Abs(XDiff)<Need)
                            *Joint+=Along*(XDiff<0. ? -1. : 1.)*(Need+.4-FMath::Abs(XDiff));
                    }
            }
            // A shift away from a carried wheel can push a joint back into
            // the hub envelope (or the spare). Solve their union along the
            // working line after the initial pose, without edging the crew
            // into live traffic. Both candidate shifts are monotonic.
            const auto ClearCombinedTread=[&](FVector& Joint,double JointRadius)
            {
                TArray<FVector2D,TInlineAllocator<6>> Forbidden;
                const auto Add=[&](const FVector& Wheel,int32 K)
                {
                    const FVector Delta=Joint-Wheel;
                    const double Width=HalfWidth(K)+JointRadius+.65;
                    const double Radius=(Road?Road->Radius[K/2]:36.)+JointRadius+.65;
                    if(FMath::Abs(Delta.Dot(Left))>=Width || FMath::Abs(Delta.Z)>=Radius) return;
                    const double Half=FMath::Sqrt(FMath::Square(Radius)-FMath::Square(Delta.Z));
                    const double CenterShift=-Delta.Dot(Along);
                    Forbidden.Add(FVector2D(CenterShift-Half,CenterShift+Half));
                };
                for(int32 K=0;K<4;++K) Add(Hub(K),K);
                if(bOff) { Add(Off,Corner); Add(On,Corner); }
                double Back=0., Forward=0.;
                for(int32 Pass=0;Pass<Forbidden.Num();++Pass)
                {
                    for(const FVector2D& Band:Forbidden)
                    {
                        if(Back>Band.X && Back<Band.Y) Back=Band.X-.02;
                        if(Forward>Band.X && Forward<Band.Y) Forward=Band.Y+.02;
                    }
                }
                Joint+=Along*(FMath::Abs(Back)<FMath::Abs(Forward) ? Back : Forward);
            };
            for(int32 Leg=0;Leg<2;++Leg)
            {
                ClearCombinedTread(P.Knee[Leg],9.);
                ClearCombinedTread(P.Foot[Leg],12.);
            }
            const auto TrafficGap=[&](const FPose& Q)
            {
                double Space=1000.;
                if(bLane)
                    for(const auto& OtherHull:Adjacent)
                        Space=FMath::Min(Space,OtherHull.PoseGap(Q));
                return Space;
            };
            constexpr double TrafficBuffer=6.;
            if(!bClearEdge && bLane)
            {
                // Load the inboard foot by the missing clearance only;
                // never snap to a different side of the parked car.
                const double Need=FMath::Clamp(TrafficBuffer-TrafficGap(P),0.,37.);
                if(Need>0.) P=RacePitHull::Translate(P,Left*Need);
            }
            bool Moved=false;
            const double Shell=GuardCrew(P,Hull,Along,Left,[&](const FPose& Q)
            {
                if(TrafficGap(Q)<TrafficBuffer) return false;
                if(FMath::Min3(Margin(Q.Pelvis,19.),Margin(Q.Foot[0],13.),Margin(Q.Foot[1],13.))<0. ||
                    Lat(Q.Pelvis)>Garage-.21) return false;
                for(int32 K=0;K<4;++K)
                {
                    const FWheelEnvelope W={Hub(K),TreadAxis(K),TyreRadius(K),HalfWidth(K)};
                    for(int32 J=0;J<2;++J)
                        if(W.Clearance(Q.Knee[J])<9.3 || W.Clearance(Q.Foot[J])<12.3) return false;
                }
                if(bOff) for(const FVector* V:{&Off,&On})
                {
                    const FWheelEnvelope W={*V,Left,TyreRadius(Corner),HalfWidth(Corner)};
                    for(int32 J=0;J<2;++J)
                        if(W.Clearance(Q.Knee[J])<9.3 || W.Clearance(Q.Foot[J])<12.3) return false;
                }
                for(int32 K=0;K<N;++K)
                    if(FVector::DistSquared2D(Q.Pelvis,Staged[K])<FMath::Square(47.)) return false;
                return true;
            },Moved);
            RecordChassis(Shell,Moved,Car,Role,Age);
            const double Gap=FMath::Min3(Margin(P.Pelvis,19.),Margin(P.Foot[0],13.),Margin(P.Foot[1],13.));
            const auto TyreGap=[&](const FVector& Point,const FVector& W,double Half,double R,double Joint,FVector Axis)
            {
                return FWheelEnvelope{W,Axis,R,Half}.Clearance(Point)-Joint;
            };
            double LegGap=1000.;
            for(int32 Leg=0;Leg<2;++Leg)
            {
                for(int32 K=0;K<4;++K)
                {
                    // The same bound covers all five GT3 tyre packs.
                    LegGap=FMath::Min3(LegGap,TyreGap(P.Foot[Leg],Hub(K),HalfWidth(K),TyreRadius(K),12.,TreadAxis(K)),TyreGap(P.Knee[Leg],Hub(K),HalfWidth(K),TyreRadius(K),9.,TreadAxis(K)));
                }
                if(bOff) for(const FVector* V:{&Off,&On})
                    LegGap=FMath::Min3(LegGap,TyreGap(P.Foot[Leg],*V,HalfWidth(Corner),TyreRadius(Corner),12.,Left),TyreGap(P.Knee[Leg],*V,HalfWidth(Corner),TyreRadius(Corner),9.,Left));
            }
            Gt3WheelRoom[Car]=bLane ? AxialSpace : Gt3WheelRoom[Car];
            bool bFits=Gap>=0. && Lat(P.Pelvis)<Garage-.21 && TrafficGap(P)>=0.
                && (!Road || (Shell>=-.001 && LegGap>=-.001));
            for(int32 K=0;K<N;++K)
            {
                const double D=FVector::Dist2D(Staged[K],P.Pelvis);
                MinWorkerGap=FMath::Min(MinWorkerGap,D);
                if(D<36.) {bFits=false;break;}
            }
            if(!bFits || !MainRoadClear(P,BoxS)) { Rig.SetVisible(false); ++Blocked; continue; }
            LowestLaneGap=FMath::Min(LowestLaneGap,Gap);
            Gt3LegGap[Car]=FMath::Min(Gt3LegGap[Car],LegGap);
            Staged[N++]=P.Pelvis;
            Rig.Pose(P); Rig.SetVisible(true);
            RememberProbe(Car,Role,P);
            const auto Prop=[&](int32 K,const FVector& Point,const FRotator& Q,const FVector& Scale)
            {
                if(auto* Part=Crew.Prop[K].Get())
                {
                    Part->SetWorldTransform(FTransform(Q,Point,Scale));
                    VisibleGt3Props|=1u<<K;
                }
            };
            if(bJack && Road)
            {
                // One linked lift, operated with the handheld switch. Keep
                // the switch in the hand also while the operator withdraws.
                Prop(2,P.Hand[1]+P.HandForward[1]*4.,P.HandForward[1].Rotation(),FVector::OneVector);
                if(Support.Lift>0.) ++JackSamples;
            }
            else if(bJack)
            {
                const double Connect=MixStep(1.28,LiftBegin,Age)*(1.-MixStep(DropDone,7.84,Age));
                const FVector Nozzle=FMath::Lerp(P.Hand[1]+P.Forward*4.,Coupler,Connect);
                const FVector Delta=Nozzle-AirAnchor;
                Prop(2,Nozzle,(-Along).Rotation(),FVector::OneVector);
                Prop(3,AirAnchor,Delta.Rotation(),FVector(Delta.Size()/81.,1.,1.));
                ++JackSamples;
            }
            if(!bJack && !bOff)
            {
                const FVector AimGun=P.HandForward[GunHand].IsNearlyZero() ?
                    (P.Hand[GunHand]-P.Elbow[GunHand]).GetSafeNormal() : P.HandForward[GunHand].GetSafeNormal();
                Prop(4+Role,P.Hand[GunHand]+AimGun*(bGun?0.:4.),AimGun.Rotation(),FVector(23.4/17.1,1.,1.));
            }
            if(bCanSwap)
            {
                const double TyreR=Road?TyreRadius(Corner):(bRear?35.5:34.5);
                const double TyreW=Road?2.*HalfWidth(Corner):(bRear?31.:30.);
                const FVector Scale=Road ? FVector::OneVector : FVector(TyreW/26.,TyreR/33.9,TyreR/33.9);
                if(Road && Job>=T0-.05 && Job<3.35)
                    for(int32 K:{9+Role,11+Role})
                    {
                        const uint32 Key=uint32(1+2*Car+Corner/2);
                        if(Crew.RoadWheelKey[K-9]!=Key)
                            if(auto* Part=Crew.Prop[K].Get())
                            {
                                ConfigureRoadWheel(Part,*Road,Corner/2);
                                Crew.RoadWheelKey[K-9]=Key;
                            }
                    }
                const auto WheelRot=[&](double Carry,double Angle)
                {
                    if(!Road) return Out.Rotation()+FRotator(0,0,Angle);
                    FVector Ax=TreadAxis(Corner);
                    if(Ax.Dot(Out)<0.) Ax=-Ax;
                    Ax=FMath::Lerp(Ax,Out,Carry).GetSafeNormal();
                    return (FQuat(Ax,FMath::DegreesToRadians(Angle))*FQuat::FindBetweenNormals(FVector::ForwardVector,Ax)).Rotator();
                };
                if(Job>=From && Job<3.35)
                    Prop(9+Role,Off,WheelRot(Pull,195.*SetAside),Scale);
                if(Job>=T0-.05 && Job<OnEnd)
                    Prop(11+Role,On,WheelRot(1.-Seat,125.*(1.-NewLead)),Scale);
                if(bOff)
                {
                    WheelOffByCar[Car]|=1u<<Corner;
                    ++TireSamples;
                }
            }
            else if(bLane && Job>=From && Job<OnEnd) ++NoLaneRoom;
            ++ActiveNow; ++LastVisible[Car];
            for(const FVector& V:{P.Foot[0],P.Foot[1],P.Chest,P.Hand[0],P.Hand[1]})
                for(int32 K=0;K<3;++K) PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(V[K]*10.)));
        }
        // Reconcile before either camera branch (or early-out), including
        // hidden, blocked and released shots and arbitrary replay seeks.
        for(int32 J=0;J<16;++J)
            if(auto* P=Crew.Prop[J].Get();P)
            {
                const bool bVisible=(VisibleGt3Props&(1u<<J))!=0;
                if(P->IsVisible()!=bVisible) P->SetVisibility(bVisible);
            }
        Controller.SetVisible(bControllerVisible);
        if(!N && !Waiting) continue;
        PeakCrew=FMath::Max(PeakCrew,ActiveNow);
        if(bReady || Age>=8.78)
        {
            FrameWide();
            bCamera[Car]=Staging>.75 && FMath::Abs(Geometry->Delta(BoxS,T.s))<12.;
            if(bReady) continue;
        }
        else
        {
            // A high service cut sees both sides, rather than hiding the
            // lane mechanic through the car from the old garage angle.
            Eye[Car]=Geometry->ToUe(S+(Age<3.6?5.62:-5.62),Lateral-4.30,5.45);
            Target[Car]=Geometry->ToUe(S+(Age<3.6?.72:-.78),Lateral,.69);
            bWideCamera[Car]=true;
            bCamera[Car]=true;
        }
        const int32 Phase=Age<1.97?0:Age<3.38?1:Age<4.43?2:Age<7.01?3:4;
        StageMask|=1u<<Phase;
        CarsSeen|=1u<<Car;
        ++Samples;
        LastAge=Age;
        if(FirstShown==INDEX_NONE) { FirstShown=Frame; FirstCar=Car; FirstBay=Bay; }
    }
    if(bRoadSport)
        for(int32 Bay=0;Bay<BoxCount;++Bay)
            if(!ActiveRoadLift[Bay] && RoadLifts[Bay].bActive)
            {
                const double S=BoxFirst+Bay*BoxSpacing;
                const FVector Center=Geometry->ToUe(S,BoxT);
                const FVector Forward=Flat(Geometry->ToUe(S+1.,BoxT)-Geometry->ToUe(S-1.,BoxT));
                const FVector Left=Flat(Geometry->ToUe(S,BoxT+1.)-Center);
                SetRoadLift(Bay,Center-Forward*((RoadDimensions[Bay].FrontFraction-.5)*RoadDimensions[Bay].Wheelbase),Forward,Left,0.,0.);
            }
    for(int32 I=0;I<Pool;++I)
    {
        if(Used[I]) continue;
        if(Slot[I].Car!=INDEX_NONE && Slot[I].bBuilt)
        {
            for(auto& Rig:Slot[I].Rig) Rig.SetVisible(false);
            for(auto& Prop:Slot[I].Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
        }
        Slot[I].Car=INDEX_NONE;
    }
}

// AX-26: one team per occupied bay, evaluated from recording time rather
// than delta time. Seeking back during a change reattaches the old wheels.
void FPitCrewPlayback::FormulaService(FSlot& Crew,int32 Car,int32 Bay,int32 Ready,double Age,
    bool bOccupied,const FSimFrame& A,const FSimFrame& B,double Alpha,double Staging)
{
    const auto& Status=A.Status[Car];
    const bool bWorking=Ready==0 && !bOccupied;
    if(bOccupied && Ready==0)
    {
        ++Blocked;
        for(auto& Rig:Crew.Rig) Rig.SetVisible(false);
        for(auto& Prop:Crew.Prop) if(Prop.IsValid()) Prop->SetVisibility(false);
        return;
    }
    // Only changed visibility should invalidate render state. A full F1 crew
    // has 160 articulated components before tools; hide/show of already
    // visible parts every frame forces unnecessary scene-proxy recreation.
    uint32 VisibleRigs=0, VisibleProps=0;
    const double BoxS=BoxFirst+Bay*BoxSpacing;
    // The parked axle is not necessarily on the painted stopping mark.
    // Step back to the fixed departure marks while still inside the bay,
    // once the last socket is off. Do not snap the crew on the release tick.
    const double Handoff=bWorking ? MixStep(2.39,2.90,Age) : Ready==2 ? 1. : 0.;
    const double MarkDelta=Geometry->Delta(BoxS,Status.s);
    // When the tyres are nearly stopped, settle onto the actual parked
    // coordinate, including the final few cm of lateral offset.
    const double NearMark=Ready==1 ? 1.-MixStep(.26,1.62,FMath::Abs(MarkDelta)) : 0.;
    const double S=BoxS+(bWorking ? MarkDelta*(1.-Handoff) : NearMark*FMath::Clamp(MarkDelta,-.26,.26));
    const double T=FMath::Lerp(BoxT,double(Status.t),bWorking ? 1.-Handoff : NearMark);
    const FVector Up=FVector::UpVector;
    const FVector Centre=Geometry->ToUe(S,T);
    const FVector Fwd=Flat(Geometry->ToUe(S+1.,T)-Centre);
    const FVector Left=Flat(Geometry->ToUe(S,T+1.)-Centre);
    const FVector Origin=Centre+13.6*Fwd; // CG to axle midpoint
    bool bClearEdge=true;
    for(int32 O=0;O<FMath::Min(int32(A.CarCount),Cars) && bClearEdge;++O)
    {
        if(O==Car) continue;
        const auto Near=[&](const SimCarStatus& N)
        {
            return N.run_state!=SIM_RUN_WITHDRAWN && N.t>LaneOuter-1.82 &&
                FMath::Abs(Geometry->Delta(S,N.s))<8.5;
        };
        bClearEdge=!Near(A.Status[O]) && !Near(B.Status[O]);
    }
    const double LaneRoom=100.*(T-LaneOuter)+(bClearEdge ? 31.*(1.-Handoff):0.);
    const auto LaneClear=[&](FVector Pos){return LaneRoom+(Pos-Centre).Dot(Left);};
    // The lane-side rear old tyre is already away when the final gun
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
        if(!EarlyRearOld(Role)) return Staging;
        // Clear the rear wing early, then merge back into the original
        // spacing before the shared garage aisle. This monotone ease
        // reduces walking speed without a stop, snap or backward motion.
        const double Lead=(FormulaWorkEnd-RearOldDone)*(1.-MixStep(3.28,4.37,Age));
        return 1.-FMath::Clamp((Age-FormulaWorkEnd+Lead)/WalkHomeSeconds,0.,1.);
    };
    // Settle the departing handler onto the nominal bay path before
    // beginning the walk; switching the car phase cannot move that anchor.
    const double Separation=MixStep(1.91,2.40,Age)*(1.-MixStep(2.48,3.20,Age));
    const auto PreparedOffset=[&](int32 Role)
    {
        if((Role!=2 && Role!=6) || (!bWorking && Ready!=2)) return FVector::ZeroVector;
        const FVector Nominal=Role==6 && bWorking ? (Geometry->ToUe(BoxS,BoxT)-Centre)*
            MixStep(2.12,RearOldDone,Age) : FVector::ZeroVector;
        // Two short steps in opposite directions create a handoff lane
        // without putting the rear handler across the sculpted sidepod.
        return Nominal+Fwd*((Role==2 ? 14. : -20.)*Separation);
    };
    const auto SetProp=[&](int32 J,FVector Pos,FVector Dir,FVector Scale=FVector::OneVector,double Roll=0.)
    {
        if(auto* P=Crew.Prop[J].Get())
        {
            const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
            Pos+=PreparedOffset(Role);
            const double PropRoute=RoleRoute(Role);
            if((!bWorking || EarlyRearOld(Role)) && PropRoute<1.)
            {
                const FVector Ground(Pos.X,Pos.Y,Centre.Z);
                const FPose Mark=Walk(Ground,Dir,0.,0.);
                const FPose Carried=GaragePose(Mark,BoxS,PropRoute,Role,Ready==2 || EarlyRearOld(Role));
                Pos+=Carried.Pelvis-Mark.Pelvis;
            }
            const FQuat Facing=J<8 ? FQuat(Dir,Roll)*FRotationMatrix::MakeFromYZ(Dir,Up).ToQuat()
                                     : FRotationMatrix::MakeFromX(Dir).ToQuat();
            P->SetWorldTransform(FTransform(Facing,Pos,Scale));
            VisibleProps|=1u<<J;
        }
    };
    // Safe extra space on the garage side is always available during
    // staging. The occupancy interlock above still forbids work at this bay.
    const double Route=Staging;
    const auto DepartureHull=ChassisHull(A,B,Car,Alpha,
        CentreForCar(*Geometry,Status,B.Status[Car],Alpha),Left,0.,true);
    FVector Staged[10];
    int32 StagedRole[10];
    FVector CarryCorrection[10];
    for(FVector& Offset:CarryCorrection) Offset=FVector::ZeroVector;
    int32 Shown=0;
    const auto AuditFormulaWithdraw=[&](const RacePitHull::FHull& H,const FPose& P,int32 Role)
    {
        const double G=H.PoseGap(P);
        if(G<MinWithdrawGap)
        {
            // Split the exact pose audit into shoe / leg / trunk / arm at
            // the worst sample. No speculative safety clearance claim.
            const auto Bone=[&](FVector A0,FVector B0,double R)
            {
                double Gap=1000.;
                const int32 Count=FMath::Clamp(FMath::CeilToInt(FVector::Distance(A0,B0)/9.),2,12);
                for(int32 N=0;N<=Count;++N) Gap=FMath::Min(Gap,H.Gap(FMath::Lerp(A0,B0,double(N)/Count),R));
                return Gap;
            };
            WorstWithdrawPart[0]=WorstWithdrawPart[1]=WorstWithdrawPart[3]=1000.;
            WorstWithdrawPart[2]=FMath::Min(FMath::Min3(H.Gap(P.Pelvis,18.),H.Gap(P.Chest,21.),
                H.Gap(P.Head,14.)),Bone(P.Pelvis,P.Chest,17.5));
            for(int32 K=0;K<2;++K)
            {
                WorstWithdrawPart[0]=FMath::Min(WorstWithdrawPart[0],H.Gap(P.Foot[K]+P.Forward*6.,14.));
                WorstWithdrawPart[1]=FMath::Min3(WorstWithdrawPart[1],
                    Bone(P.Hip[K],P.Knee[K],10.5),Bone(P.Knee[K],P.Foot[K],8.));
                const FVector Aim=P.HandForward[K].IsNearlyZero() ?
                    (P.Hand[K]-P.Elbow[K]).GetSafeNormal() : P.HandForward[K].GetSafeNormal();
                const double Arm=FMath::Min3(Bone(P.Shoulder[K],P.Elbow[K],8.7),
                    Bone(P.Elbow[K],P.Hand[K],6.),H.Gap(P.Hand[K]+Aim*6.,6.6));
                WorstWithdrawPart[3]=FMath::Min(WorstWithdrawPart[3],Arm);
            }
        }
        RecordWithdraw(G,P,Geometry->ToUe(BoxS,BoxT),Fwd,Car,Role,Age);
    };
    const auto Show=[&](int32 J,FPose P)
    {
        P=RacePitHull::Translate(P,PreparedOffset(J));
        const auto TuckArms=[&](double Amount)
        {
            if(Amount<=.001) return;
            const FVector Facing=P.Forward;
            const FVector Across=FVector::CrossProduct(Up,Facing);
            for(int32 H=0;H<2;++H)
            {
                const double Side=H ? 1. : -1.;
                const FVector Palm=P.Shoulder[H]+Across*(1.5*Side)+Facing*9.-Up*43.;
                P.Hand[H]=FMath::Lerp(P.Hand[H],Palm,Amount);
                P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Across*(Side*.16)-Facing*.65,27.,27.);
            }
        };
        const double WorkerRoute=RoleRoute(J);
        const bool bLeaving=Ready==2 || EarlyRearOld(J);
        if(!bWorking || bLeaving)
        {
            P=GaragePose(P,BoxS,WorkerRoute,J,bLeaving);
            if(WorkerRoute<1.)
            {
                ++GarageMotionSamples;
                const double Unspread=Ready==1 ? 1.-MixStep(.90,1.,Route) : 0.;
                // The garage entrance can fan out arriving crews. During
                // withdrawal each runner gets a fixed route; a passing
                // teammate must never repel an actor back along this track.
                for(int32 Pass=0;Pass<2 && Unspread>.001;++Pass)
                    for(int32 Other=0;Other<Shown;++Other)
                    {
                        FVector Gap=P.Pelvis-Staged[Other]; Gap.Z=0.;
                        const double Dist=Gap.Size();
                        if(Dist<46. && Unspread>.001)
                        {
                            if(Dist<.001) Gap=Fwd;
                            auto Q=RacePitHull::Translate(P,Gap.GetSafeNormal()*((46.-Dist)*Unspread));
                            const double Along=(Q.Pelvis-Centre).Dot(Fwd);
                            const double Far=(Q.Pelvis-Centre).Dot(Left);
                            if((Far<(Garage-BoxT-.25)*100. || FMath::Abs(Along)<410.) &&
                                LaneClear(Q.Pelvis)>28.)
                                P=Q;
                        }
                    }
            }
        }
        if(J==6 && (bWorking || Ready==2))
        {
            // The lane-side rear worker's inner boot would otherwise pass
            // underneath the floor. Turn that boot onto a narrow, staggered
            // rail while leaving the pelvis/outer boot inside the apron.
            const double Rail=MixStep(1.90,2.25,Age)*(1.-MixStep(2.82,3.30,Age));
            if(Rail>.001)
            {
                const double Stripe=100.*(T-LaneOuter)+(P.Foot[1]-Centre).Dot(Left);
                const double Step=FMath::Clamp(26.*Rail,0.,FMath::Max(0.,Stripe-12.));
                P.Foot[1]-=Left*Step;
                const double HeelWindow=MixStep(2.12,2.35,Age)*(1.-MixStep(2.48,2.76,Age));
                const double Heel=FMath::Clamp(27.-(P.Foot[1]-P.Foot[0]).Dot(Fwd),0.,12.)*HeelWindow;
                P.Foot[1]+=Fwd*(2.*Heel/3.);
                P.Foot[0]-=Fwd*(Heel/3.);
                // Settle body weight into the longer stride. Moving only
                // the ankle here would lengthen the shin or slide a boot.
                double Settle=0.;
                for(int32 Leg=0;Leg<2;++Leg)
                {
                    const FVector D=P.Hip[Leg]-P.Foot[Leg];
                    const double Height=FMath::Sqrt(FMath::Max(0.,FMath::Square(85.8)-D.X*D.X-D.Y*D.Y));
                    Settle=FMath::Max(Settle,D.Z-Height);
                }
                P.Pelvis.Z-=Settle; P.Chest.Z-=Settle; P.Head.Z-=Settle;
                for (int32 Leg=0;Leg<2;++Leg)
                {
                    P.Hip[Leg].Z-=Settle;
                    P.Shoulder[Leg].Z-=Settle; P.Elbow[Leg].Z-=Settle; P.Hand[Leg].Z-=Settle;
                    // A worker turns along the apron before backing past
                    // the sill. Preserve the planted boot, but don't retain
                    // the service kneel that projects a knee toward the car.
                    const double Turn=MixStep(2.04,2.26,Age)*(1.-MixStep(2.45,2.70,Age));
                    const FVector Old=(P.Knee[Leg]-P.Hip[Leg]).GetSafeNormal();
                    const FVector RailKnee=(-Fwd-.45*Left).GetSafeNormal();
                    const FVector KneeDir=FMath::Lerp(Old,RailKnee,Turn);
                    P.Knee[Leg]=Bend(P.Hip[Leg],P.Foot[Leg],KneeDir,43.,43.);
                }
            }
        }
        if(bLeaving && WorkerRoute<1. && WorkerRoute>0.)
        {
            // The anchored route keeps the worker outside the nominal car.
            // A small continuous allowance handles yaw of the departing wing;
            // avoid the discrete pose search/repulsion used during active work.
            const FVector Before=P.Pelvis;
            const double Travel=1.-WorkerRoute;
            // Narrow the arm swing until the wing has passed. The worker
            // turns with their tool rather than swinging it across the car.
            const double Tuck=MixStep(0.,.025,Travel)*(1.-MixStep(.12,.26,Travel));
            TuckArms(Tuck);
            const double Gap=DepartureHull.PoseGap(P);
            const double Need=FMath::Clamp(1.65-Gap,0.,37.);
            const FVector Local=DepartureHull.Local(P.Pelvis);
            const double Lean=FMath::Clamp(Local.Y/48.,-1.,1.);
            const double LaneMargin=FMath::Min3(LaneClear(P.Pelvis)-17.,
                LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.);
            const double Across=Need*Lean;
            const double ClearAcross=FMath::Max(Across,-FMath::Max(0.,LaneMargin));
            const double AlongEnd=(J<4 || J==8) ? 1. : -1.;
            const FVector Shift=Left*ClearAcross+Fwd*(AlongEnd*(Need-FMath::Abs(ClearAcross)));
            P=RacePitHull::Translate(P,Shift);
            if(DepartureHull.PoseGap(P)<.25)
            {
                // Plan narrowly in the same channel. No projection across its
                // partner, and any infeasible pose is rejected by the audit.
                bool bAdjusted=false;
                GuardCrew(P,DepartureHull,Fwd,Left,[&](const FPose& Q)
                {
                    if(FVector::DistSquared2D(Q.Pelvis,Before)>FMath::Square(45.)) return false;
                    if(FMath::Min3(LaneClear(Q.Pelvis)-17.,LaneClear(Q.Foot[0])-9.,LaneClear(Q.Foot[1])-9.)<0.)
                        return false;
                    for(int32 K=0;K<Shown;++K)
                        if(FVector::DistSquared2D(Q.Pelvis,Staged[K])<FMath::Square(42.)) return false;
                    return true;
                },bAdjusted);
            }
            CarryCorrection[J]=P.Pelvis-Before;
            AuditFormulaWithdraw(DepartureHull,P,J);
        }
        if((J==2 || J==6) && bWorking && !bLeaving && Separation>.001)
        {
            TuckArms(.70*Separation);
            const auto RaisedHull=ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
                Left,BodyLift[Car],true);
            AuditFormulaWithdraw(RaisedHull,P,J);
        }
        if(!MainRoadClear(P,BoxS)) return;
        const double Margin=FMath::Min3(LaneClear(P.Pelvis)-17.,LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.);
        if (Margin<0.) { ++NoLaneRoom; return; }
        for(int32 K=0;K<Shown;++K)
        {
            const double PairGap=FVector::Dist2D(Staged[K],P.Pelvis);
            MinWorkerGap=FMath::Min(MinWorkerGap,PairGap);
            const bool bPairLeaving=Ready==2 ||
                (EarlyRearOld(6) && (J==6 || StagedRole[K]==6)) ||
                (bWorking && Separation>.001 &&
                    (J==2 || J==6 || StagedRole[K]==2 || StagedRole[K]==6));
            if(bPairLeaving && PairGap<MinWithdrawalWorkerGap)
            {
                MinWithdrawalWorkerGap=PairGap; WorstSpacingCar=Car;
                WorstSpacingRoles[0]=StagedRole[K]; WorstSpacingRoles[1]=J; WorstSpacingAge=Age;
            }
        }
        StagedRole[Shown]=J;
        Staged[Shown++]=P.Pelvis;
        LowestLaneGap=FMath::Min(LowestLaneGap,Margin);
        if (!bWorking)
        {
            ++ReadyNow;
            MinReadyMargin=FMath::Min(MinReadyMargin,Margin);
            if (Ready==1) { ++ApproachNow; ++ApproachSamples; }
            if (Ready==2) { ++ReleaseNow; ++ReleaseSamples; }
        }
        auto& Rig=Crew.Rig[J];
        Rig.Pose(P);
        VisibleRigs|=1u<<J;
        RememberProbe(Car,J,P);
        for (int32 K=0;K<3;++K)
            PoseHash=HashCombineFast(PoseHash,GetTypeHash(FMath::RoundToInt(P.Hand[1][K]*10.)));
    };
    const double Lift=bWorking ? MixStep(.12,.45,Age)*(1.-MixStep(2.15,2.45,Age)) : 0.;
    BodyLift[Car]=BodyTravelCm*Lift;
    const double HubLift=HubLiftCm(Car);
    const auto Hull=Ready==2 ? RacePitHull::FHull{Origin,Fwd,Left,Up,true,1.} :
        ChassisHull(A,B,Car,Alpha,CentreForCar(*Geometry,Status,B.Status[Car],Alpha),
            Left,BodyLift[Car],true);
    const double Approach=Ready==1 ? 1.-MixStep(1.,18.,Geometry->Delta(Status.s,BoxS)) : 0.;
    // The shaft remains connected while the front operator swivels aside;
    // contact is dropped at the end of the tyre work, not at the green light.
    const double ApproachNose=Ready==1 ? Approach : bWorking ? 1. : 0.;
    struct FCornerService
    {
        FVector Hub, Mark, Out, Axis, Tyre[2];
        double Width, Radius;
        bool bOff, bShow[2];
    };
    FCornerService Corners[4];
    TArray<FWheelEnvelope,TInlineAllocator<12>> Obstacles;
    const double Leave=MixStep(.45,.82,Age);
    const double OldSweep=MixStep(.76,1.25,Age);
    const double NewSweep=1.-MixStep(1.12,1.62,Age);
    const double Arrive=1.-MixStep(1.57,1.93,Age);
    for (int32 Corner=0;Corner<4;++Corner)
    {
        const bool bFront=Corner<2;
        const int32 Index=Car*4+Corner;
        const bool bLane=(Corner&1)!=0;
        auto& W=Corners[Corner];
        W.Out=bLane ? -Left : Left;
        W.Axis=bFront ? Fwd : -Fwd;
        W.Width=bFront ? 28. : 37.5;
        W.Radius=bFront ? 35.25 : 35.5;
        const double Track=bFront ? 81. : 76.25;
        W.Mark=Origin+W.Axis*170.;
        const FVector AtMark=W.Mark+W.Out*Track+Up*W.Radius;
        const FVector Physical=FMath::Lerp(SimCoords::ToUeLocation(A.Wheel[Index].position),
            SimCoords::ToUeLocation(B.Wheel[Index].position),Alpha)+Up*HubLift;
        W.Hub=bWorking ? Physical : FMath::Lerp(AtMark,Physical,NearMark);
        W.bOff=bWorking && Age>=.45 && Age<1.93;
        if (W.bOff) { WheelOffByCar[Car]|=uint8(1u<<Corner); ++TireSamples; }
        else Obstacles.Add({W.Hub,W.Out,W.Radius,.5*W.Width});
        // Clear the axle before rolling along the car. The old wheel and its
        // replacement occupy opposite ends of this short corridor. Keep the
        // new tyre clear of the live lane, even at the wider rear corners.
        const double PullOut=bLane ? FMath::Clamp(LaneClear(W.Hub)-.5*W.Width-3.,26.,W.Width+5.) : W.Width+12.;
        for(int32 Role=0;Role<2;++Role)
        {
            const bool bNew=Role!=0;
            const double D=bNew ? 1. : -1.;
            const double Sweep=bNew ? NewSweep : OldSweep;
            const double Pull=bNew ? Arrive : Leave;
            const double StagingOffset=bLane ? FMath::Min(110.,LaneRoom-.5*W.Width-5.) : 149.;
            const FVector Parked=W.Mark+W.Axis*(D*77.)+W.Out*StagingOffset+Up*W.Radius;
            W.Tyre[Role]=bWorking ? FMath::Lerp(W.Hub+W.Out*(PullOut*Pull),Parked,Sweep) : Parked;
            // Once fitted, the spare is no longer rendered as a separate
            // prop. Its positional channel now leads the incoming operator
            // back to the end of the work strip, before starting the walk.
            if(bWorking && bNew && Age>2.38)
                W.Tyre[Role]=FMath::Lerp(W.Hub,Parked,MixStep(2.38,2.90,Age));
            // Only a genuinely staged spare (or the removed wheel) is
            // rendered outside a working phase. Both sides stage behind paint.
            W.bShow[Role]=bWorking ? (bNew ? Age<1.93 : Age>=.45) : bNew!=(Ready==2);
            if(W.bShow[Role])
            {
                const double Roll=(W.Tyre[Role]-Parked).Dot(FVector::CrossProduct(W.Out,Up))/W.Radius;
                SetProp(2*Corner+Role,W.Tyre[Role],W.Out,FVector::OneVector,Roll);
                Obstacles.Add({W.Tyre[Role],W.Out,W.Radius,.5*W.Width});
            }
        }
    }

    const auto BodyGap=[&](const FPose& P)
    {
        double Gap=1000.;
        for(const auto& O:Obstacles)
        {
            if(FVector::DistSquared2D(P.Pelvis,O.Center)>FMath::Square(160.)) continue;
            Gap=FMath::Min(Gap,O.BodyClearance(P));
        }
        return Gap;
    };
    const auto RoomFor=[&](const FPose& P,double Margin)
    {
        if(FMath::Min3(LaneClear(P.Pelvis)-17.,LaneClear(P.Foot[0])-9.,LaneClear(P.Foot[1])-9.)<0.) return false;
        if(Ready!=2)
            for(int32 I=0;I<Shown;++I)
                if(FVector::DistSquared2D(P.Pelvis,Staged[I])<FMath::Square(Margin)) return false;
        return BodyGap(P)>=.35;
    };
    const auto SettleCrowd=[&](FPose& P)
    {
        if(Ready==2) return;
        bool bNear=false;
        for(int32 I=0;I<Shown;++I) bNear|=FVector::DistSquared2D(P.Pelvis,Staged[I])<FMath::Square(38.);
        if(!bNear) return;
        const FPose Old=P;
        const FVector Local=Hull.Local(P.Pelvis);
        const FVector Across=Left*(Local.Y<0.?-1.:1.);
        const FVector End=Fwd*(Local.X<0.?-1.:1.);
        for(double Dist:{4.,8.,13.,20.,28.,39.,50.,65.,83.,109.,147.,190.})
            for(FVector Way:{End,Across,(End+Across).GetSafeNormal(),-End,(Across-End).GetSafeNormal()})
            {
                const FPose Q=RacePitHull::Translate(Old,Dist*Way);
                if(RoomFor(Q,38.) && Hull.PoseGap(Q)>=.26) { P=Q; return; }
            }
    };
    for (int32 Corner=0;Corner<4;++Corner)
    {
        const bool bLane=(Corner&1)!=0;
        const auto& W=Corners[Corner];
        for(int32 Role=0;Role<2;++Role)
        {
            const bool bNew=Role!=0;
            const FVector Away=W.Axis*(bNew ? 1. : -1.);
            const bool bGun=bWorking && !W.bOff && Age<2.38 && bNew==(Age>=1.93);
            const FVector Tyre=W.Tyre[Role];
            const FVector GunTip=W.Hub+W.Out*(.5*W.Width+.5);
            // Follow the old wheel away, and let the replacement mechanic
            // settle from guiding the tyre to holding the wheel gun. Keep
            // both spine and feet travelling continuously across the hand-off.
            const double Tool=bNew ? (bWorking ? MixStep(1.72,2.11,Age)*(1.-MixStep(2.38,2.91,Age)) : 0.) :
                (bWorking ? 1.-MixStep(.30,.65,Age) : Ready==2 ? 0. : 1.);
            const FVector Focus=FMath::Lerp(Tyre+Up*W.Radius,GunTip,Tool);
            const FVector Anchor=bNew && Age>2.38 ? Tyre : FMath::Lerp(Tyre,W.Hub,Tool);
            // Stand past the tread circle instead of astride it. Kneel in
            // the wheel's plane (toe/heel clear of the sidewall), and put the
            // wrists on the near upper tread; only gloves may touch rubber.
            // Outside the endplate/diffuser: treat the marked departure
            // stance separately from the crouch used for lifting the tyre.
            const int GunHand=FVector::CrossProduct(Up,-Away).Dot(W.Out)>0. ? 1 : 0;
            const auto TakePose=[&](double Retreat)
            {
                const double Brace=.35+(bNew?.305:.635)*(bWorking?1.:Approach);
                const double Work=bNew?MixStep(.13,.69,Age):MixStep(0.,.26,Age);
                const double Set=bWorking ? FMath::Lerp(Brace,1.,Work)*
                    (1.-MixStep(bNew?2.39:1.92,2.90,Age)) : Ready==1 ? Brace : 0.;
                const double Press=bGun ? RaceCrewMotion::GunPulse(Age,true) : 0.;
                const double LiftOff=Ready==2 ? 1. : bWorking ? MixStep(bNew?2.39:2.00,bNew?2.90:2.40,Age) : 0.;
                const double Stage=bLane ? FMath::Min(15.,LaneClear(Anchor)-26.) : 16.;
                const double Across=(Anchor-Centre).Dot(W.Out);
                const double Pad=FMath::Max(21.,(bNew && Corner<2 ? 157. : 141.)-Across);
                const double Depth=bLane ? FMath::Min(Pad,LaneClear(Anchor)-25.) : Pad;
                const double Outward=FMath::Lerp(Depth,Stage,LiftOff);
                const double Operate=bNew ? (bWorking ? MixStep(1.69,1.94,Age)*(1.-MixStep(2.37,2.57,Age)) : 0.) :
                    bWorking ? 1.-MixStep(.365,.57,Age) : Ready==1 ? 1. : 0.;
                const double OffsetAtNut=FMath::Clamp(64.-(Depth-48.)*.27,60.,65.);
                const double ForeAft=FMath::Lerp(FMath::Lerp(69.,OffsetAtNut,Operate),72.,LiftOff);
                FVector Feet=Anchor+Away*(ForeAft+Retreat)+W.Out*Outward;
                Feet.Z=Centre.Z;
                FPose P=Service(Feet,Focus,Press,false);
                // Reach the hub from a low split squat, not a drop onto
                // laterally folded knees. Raise the hips while keeping the
                // upper-body reach and both soles on the apron.
                const FVector Down=Up*(-3.5*Operate);
                const FVector HipRise=Up*(7.5+2.5*(1.-Operate));
                const FVector Lean=Down+P.Forward*FMath::Lerp(-4.,1.5,Operate);
                P.Pelvis+=Down+HipRise;
                P.Chest+=Lean;
                P.Head+=Lean;
                // Use the same body/boot frame for foot placement and knee
                // flexion. The wheel's axle stays a tool target, not a joint
                // axis: it can point almost backwards relative to the boot.
                const FVector R=FVector::CrossProduct(Up,P.Forward);
                for(int32 H=0;H<2;++H)
                {
                    const double Side=H ? 1. : -1.;
                    P.Hip[H]+=Down+HipRise;
                    P.Shoulder[H]+=Lean;
                    const double Lead=H==GunHand ? 1. : -1.;
                    P.Foot[H]=Feet+R*Side*(bLane?14.:16.)+
                        P.Forward*(Lead*(Lead>0.?16.:21.)-6.)+Up*9.;
                    P.Knee[H]=Bend(P.Hip[H],P.Foot[H],P.Forward+R*(Side*.105),43.,43.);
                }
                FPose Stance=Walk(Feet,Focus-Feet,0.,0.);
                for(int32 H=0;H<2;++H)
                {
                    Stance.Foot[H]+=W.Out*4.;
                    Stance.Knee[H]=Bend(Stance.Hip[H],Stance.Foot[H],Stance.Forward,43.,43.);
                }
                P=Blend(Stance,P,Set);
                for(int32 H=0;H<2;++H)
                {
                    const FVector Boot=P.Forward+R*((H?1.:-1.)*.105);
                    P.Knee[H]=Bend(P.Hip[H],P.Foot[H],Boot,43.,43.);
                }
                const double Hold=bNew ? (W.bShow[Role] ? 1.-MixStep(1.62,1.93,Age) : 0.) :
                    bWorking ? MixStep(.24,.43,Age)*(1.-MixStep(1.84,2.35,Age)) : 0.;
                const double AimTool=bNew ? (bWorking ? MixStep(1.69,1.93,Age)*(1.-MixStep(2.38,2.58,Age)) : 0.) :
                    Ready==1 ? .62+.38*Approach : bWorking ? 1.-MixStep(.41,.65,Age) : 0.;
                for(int32 H=0;H<2;++H)
                {
                    const double Side=H ? 1. : -1.;
                    // Opposed hands over the tread, or a bracing hand at
                    // the rim while the socket is operating. Land at the
                    // wrist, not inside the wheel.
                    const FVector Tread=(Away*.60+Up*.80).GetSafeNormal();
                    const double Palm=.31*W.Width;
                    const FVector Reach=Tyre+Tread*(W.Radius+10.3)+W.Out*((H==GunHand?1.:-1.)*Palm);
                    const FVector Axis=(-W.Out*.95-Away*.32).GetSafeNormal();
                    const FVector GunGrip=GunTip-Axis*(20.1+.68*(1.-Press));
                    const FVector BraceGrip=W.Hub+Tread*(W.Radius+9.7)+W.Out*(.5*W.Width);
                    const FVector Rest=P.Shoulder[H]+P.Forward*7.5+R*Side*4.8+W.Out*4.2-Up*44.;
                    const FVector Handling=FMath::Lerp(Rest,Reach,Hold);
                    // Draw the gun hand around the sidewall, never through it.
                    const double ClearRim=H==GunHand ? 4.*AimTool*(1.-AimTool) : 0.;
                    const FVector Want=FMath::Lerp(Handling,H==GunHand ? GunGrip : BraceGrip,AimTool)+
                        W.Out*(12.*ClearRim)+Up*(7.*ClearRim);
                    P.Hand[H]=P.Shoulder[H]+(Want-P.Shoulder[H]).GetClampedToMaxSize(53.75);
                    const FVector ArmBend=(R*Side*.51-P.Forward*1.22+W.Out*.37-Up*.37).GetSafeNormal();
                    P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],ArmBend,27.,27.);
                    const FVector Glove=(P.Hand[H]-P.Elbow[H]).GetSafeNormal();
                    P.HandForward[H]=FMath::Lerp(FMath::Lerp(Glove,-Tread,Hold),
                        H==GunHand?(GunTip-P.Hand[H]).GetSafeNormal():-Tread,AimTool).GetSafeNormal();
                }
                if(Ready==1)
                {
                    const FVector Watch=CentreForCar(*Geometry,Status,B.Status[Car],Alpha)+Up*68.;
                    const FVector Look=Flat(Watch-P.Head);
                    P.HeadForward=(P.Forward*.55+Look*.45-Up*(bNew?.14:.045)).GetSafeNormal();
                }
                else P.HeadForward=FMath::Lerp(P.Forward,(Focus-P.Head).GetSafeNormal(),
                    .28+.72*Set).GetSafeNormal();
                return P;
            };
            FPose P=TakePose(0.);
            double Gap=BodyGap(P);
            // Rare extreme wheel positions (turn-in on the paint) get a
            // small retreat along the working line, not a hidden mechanic.
            for(double Step:{6.,12.,18.,24.})
            {
                if(Gap>=.5) break;
                auto Q=TakePose(Step);
                const double QGap=BodyGap(Q);
                if(QGap>Gap) { P=Q; Gap=QGap; }
            }
            bool Moved=false;
            GuardCrew(P,Hull,Fwd,Left,[&](const FPose& Q){return RoomFor(Q,35.);},Moved);
            SettleCrowd(P);
            RecordChassis(Hull.PoseGap(P),Moved,Car,2*Corner+Role,Age);
            Gap=BodyGap(P);
            WheelBodyGap=FMath::Min(WheelBodyGap,Gap);
            if(Gap<0.) ++WheelBodyClips;
            if(bGun || (Ready==1 && !bNew && Route>=1.))
            {
                const FVector Aim=P.HandForward[GunHand].IsNearlyZero() ?
                    (GunTip-P.Hand[GunHand]).GetSafeNormal() : P.HandForward[GunHand].GetSafeNormal();
                SetProp(8+Corner,P.Hand[GunHand]+Aim*3.,Aim);
            }
            Show(Corner*2+Role,P);
        }
    }
    // Separate nose and tail jacks; withdraw laterally before the car
    // can leave. No GT air-jack coupler above the open nose.
    for(int32 J=0;J<2;++J)
    {
        const FVector Axis=J ? -Fwd : Fwd;
        const double Tip=J ? 211. : 276.;
        // The front jack waits under the nose mark. The rear jack can
        // enter only after the tail has passed.
        const double Attend=(J ? (bWorking ? MixStep(0.,.46,Age) : 0.) : ApproachNose)*
            (1.-MixStep(2.20,2.87,Age));
        const double SideStep=1.-Attend;
        const FVector Pad=Origin+Axis*(Tip+SideStep*48.)+Left*(SideStep*165.)+Up*1.;
        const double Swivel=J==0 && bWorking ?
            MixStep(.80,1.65,Age)*(1.-MixStep(2.20,2.87,Age)) : 0.;
        const FVector Handle=(Axis*(1.-.21*Swivel)+Left*(.51*Swivel)).GetSafeNormal();
        const FVector Pivot=Pad+Handle*37.+Up*7.;
        const FVector Grip=Pivot+Handle*(43.+9.*Lift)+Up*(72.-31.*Lift);
        const FVector Feet=Pad+Handle*112.-Up;
        const double Brace=Ready==1 ? .23+.38*Approach : .61;
        const double Press=bWorking ? FMath::Lerp(Brace,1.,MixStep(.04,.32,Age))*
            (1.-MixStep(2.34,2.9,Age)) : Ready==1 ? Brace : 0.;
        auto P=Blend(Walk(Feet,Grip-Feet,0.,0.),Service(Feet,Grip,0.,true),Press);
        const FVector Across=FVector::CrossProduct(Up,Handle);
        const double Hold=bWorking ? 1.-MixStep(2.46,2.90,Age) : Ready==1 ? 1. : 0.;
        for(int32 H=0;H<2;++H)
        {
            const double Side=H?1.:-1.;
            const FVector Contact=Grip-Across*(Side*11.8);
            const FVector Reach=(Contact-P.Shoulder[H]).GetSafeNormal();
            const FVector GripTarget=FMath::Lerp(P.Hand[H],Contact-Reach*7.,Hold);
            P.Hand[H]=P.Shoulder[H]+(GripTarget-P.Shoulder[H]).GetClampedToMaxSize(53.8);
            P.Elbow[H]=Bend(P.Shoulder[H],P.Hand[H],Handle*.73-Across*Side-Up*.52,27.,27.);
            P.HandForward[H]=FMath::Lerp((P.Hand[H]-P.Elbow[H]).GetSafeNormal(),Reach,Hold);
        }
        P.HeadForward=bWorking ? (Pivot-P.Head).GetSafeNormal() : Flat(-Fwd-Left*.58);
        bool Moved=false;
        GuardCrew(P,Hull,Fwd,Left,[&](const FPose& Q){return RoomFor(Q,35.);},Moved);
        SettleCrowd(P);
        RecordChassis(Hull.PoseGap(P),Moved,Car,8+J,Age);
        const double Gap=BodyGap(P);
        WheelBodyGap=FMath::Min(WheelBodyGap,Gap);
        if(Gap<0.) ++WheelBodyClips;
        Show(8+J,P);
        SetProp(12+J,Pad,Handle,FVector(1.,1.,1.+Lift*.5));
        SetProp(14+J,Pivot,Grip-Pivot,FVector((Grip-Pivot).Size()/81.,2.2,2.2));
        if (Lift>0.) ++JackSamples;
    }
    if(Ready==2 || EarlyRearOld(6))
        for(int32 J=0;J<16;++J)
            if(auto* Tool=Crew.Prop[J].Get();Tool && (VisibleProps&(1u<<J)))
            {
                const int32 Role=J<8 ? J : J<12 ? 2*(J-8) : 8+(J&1);
                Tool->SetWorldLocation(Tool->GetComponentLocation()+CarryCorrection[Role]);
            }
    // Reconcile the final state for this exact recorded frame. This also
    // clears props after a seek and leaves no previous-frame dependencies.
    for(int32 J=0;J<16;++J)
        if(auto* Tool=Crew.Prop[J].Get()) Tool->SetVisibility((VisibleProps&(1u<<J))!=0);
    for(int32 J=0;J<10;++J)
        Crew.Rig[J].SetVisible((VisibleRigs&(1u<<J))!=0);
    ActiveNow+=Shown;
    LastVisible[Car]=Shown;
    PeakCrew=FMath::Max(PeakCrew,ActiveNow);
    if (bWorking)
    {
        ++Samples;
        LastAge=Age;
        StageMask|=1u<<(Age<.45 ? 0 : Age<1.19 ? 1 : Age<1.61 ? 2 : Age<2.45 ? 3 : 4);
        CarsSeen|=1u<<Car;
        if (FirstShown==INDEX_NONE) { FirstShown=int64(A.SimTick); FirstCar=Car; FirstBay=Bay; }
    }
    Eye[Car]=Geometry->ToUe(BoxS-5.4,BoxT+5.85,4.45);
    Target[Car]=Geometry->ToUe(BoxS+.3,BoxT+.26,.65);
    bCamera[Car]=bWorking || (Staging>.75 && FMath::Abs(Geometry->Delta(BoxS,Status.s))<12.);
    bWideCamera[Car]=true;
}


bool FPitCrewPlayback::Camera(int32 Car,FVector& At,FVector& Look,bool bProbe) const
{
    if(bProbe && ProbeCar!=INDEX_NONE)
    {
        if(!bFixedProbe && bWideCamera[ProbeCar])
        {
            At=Eye[ProbeCar]; Look=Target[ProbeCar];
        }
        else
        {
            At=ProbeEye; Look=ProbeTarget;
        }
        return true;
    }
    if(Car<0 || Car>=Cars || !bCamera[Car]) return false;
    At=Eye[Car]; Look=Target[Car];
    return true;
}

void FPitCrewPlayback::WriteReport(const FString& Path) const
{
    int32 StopsFound=0, ServiceCars=0;
    for(int32 I=0;I<Cars;++I)
    {
        if(CarsSeen&(1u<<I)) ++ServiceCars;
        for(const auto& W:Stops[I]) if(FMath::Min(W.End,Scanned+1)-W.Start>SettleTime*SimFrameHz) ++StopsFound;
    }
    const int32 Pick=ProbeCar>=0 && ProbeCar<Cars ? ProbeCar : 0;
    FString Report=FString::Printf(TEXT(
        "observed_stops=%d\nservice_cars=%d\nsamples=%d\npeak_crew=%d\nactive_crew=%d\n"
        "selected_wide_camera=%d\nstage_mask=%u\nfirst_shown_frame=%lld\nfirst_car=%d\nfirst_bay=%d\n"
        "min_lane_margin_cm=%.3f\nmin_worker_separation_cm=%.3f\n"
        "lane_side_no_room=%d\nblocked_poses=%d\nmoving_rejected=%d\nlast_service_age=%.4f\npose_hash=%u\n"
        "ready_workers=%d\napproach_workers=%d\nrelease_workers=%d\n"
        "approach_samples=%d\nrelease_samples=%d\nmin_ready_margin_cm=%.3f\n"
        "jack_samples=%d\ntire_samples=%d\nselected_body_lift_cm=%.3f\nselected_hub_lift_cm=%.3f\nselected_workers=%d\nselected_off_mask=%u\ngt3_selected_leg_gap_cm=%.3f\ngt3_selected_axial_room_cm=%.3f\nmin_wheel_body_clearance_cm=%.3f\nwheel_body_clip_samples=%d\n"
        "min_chassis_clearance_cm=%.3f\nchassis_clip_samples=%d\nchassis_adjusted_samples=%d\n"
        "worst_chassis_car=%d\nworst_chassis_role=%d\nworst_chassis_age=%.3f\n"
        "min_main_track_worker_clearance_cm=%.3f\nmain_track_rejected_workers=%d\ngarage_walk_poses=%d\n"),
        StopsFound,ServiceCars,Samples,PeakCrew,ActiveNow,
        int32(ProbeCar>=0 && ProbeCar<Cars && bWideCamera[ProbeCar]),StageMask,FirstShown,FirstCar+1,FirstBay+1,
        LowestLaneGap,MinWorkerGap,NoLaneRoom,Blocked,MovingRejected,LastAge,PoseHash,ReadyNow,ApproachNow,ReleaseNow,ApproachSamples,ReleaseSamples,MinReadyMargin,JackSamples,TireSamples,BodyLiftCm(ProbeCar),HubLiftCm(ProbeCar),
        ProbeCar>=0 && ProbeCar<Cars ? LastVisible[ProbeCar] : 0,
        ProbeCar>=0 && ProbeCar<Cars ? uint32(WheelOffByCar[ProbeCar]) : 0u,Gt3LegGap[Pick],Gt3WheelRoom[Pick],WheelBodyGap,WheelBodyClips,ChassisGap,ChassisClips,ChassisAdjusted,WorstChassisCar+1,WorstChassisRole,WorstChassisAge,
        MinMainRoadGap,MainRoadRejected,GarageMotionSamples);
    Report+=FString::Printf(TEXT("withdrawal_pose_samples=%d\nmin_withdrawal_body_clearance_cm=%.3f\nwithdrawal_body_clips=%d\n"),
        WithdrawSamples,MinWithdrawGap,WithdrawClips);
    Report+=FString::Printf(TEXT("selected_probe_tick=%.6f\nselected_box=%d\nwithdrawal_min_bay_margin_cm=%.3f\nwithdrawal_outside_bay=%d\n"),
        SelectedProbeTick,SelectedBox,MinWithdrawBayMargin,WithdrawOutsideBay);
    Report+=FString::Printf(TEXT("withdrawal_worst_parts_foot_leg_trunk_arm_cm=%.3f,%.3f,%.3f,%.3f\n"),
        WorstWithdrawPart[0],WorstWithdrawPart[1],WorstWithdrawPart[2],WorstWithdrawPart[3]);
    Report+=FString::Printf(TEXT("withdrawal_worst_car=%d\nwithdrawal_worst_role=%d\nwithdrawal_worst_age=%.6f\n"),
        WorstWithdrawCar,WorstWithdrawRole,WorstWithdrawAge);
    Report+=FString::Printf(TEXT("withdrawal_worst_spacing_car=%d\nwithdrawal_worst_spacing_roles=%d,%d\nwithdrawal_worst_spacing_age=%.6f\n"),
        WorstSpacingCar,WorstSpacingRoles[0],WorstSpacingRoles[1],WorstSpacingAge);
    Report+=FString::Printf(TEXT("withdrawal_min_worker_spacing_cm=%.3f\n"),MinWithdrawalWorkerGap);
    Report+=FString::Printf(TEXT("selected_cue=%d\nselected_pit_phase=%d\nselected_crew_route=%.6f\nselected_controller=%d\n"),
        SelectedGearCue,SelectedCuePhase,SelectedCrewRoute,int32(SelectedController));
    Report+=FString::Printf(TEXT("crew_red_samples=%d\ncrew_green_samples=%d\ncrew_premature_green=%d\nheld_withdrawal_samples=%d\ngt3_controller_samples=%d\n"),
        RedCueSamples,GreenCueSamples,PrematureGreen,HeldWithdrawalSamples,ControllerSamples);
    int32 Fixtures=0,SignalRed=0,SignalGreen=0;
    for(int32 Bay=0;Bay<BoxCount;++Bay)
    {
        const auto& Signal=FormulaSignals[Bay];
        const auto* Head=Signal.Housing.Get();
        const auto* Post=Signal.Support.Get();
        if(Head && Head->IsVisible() && Post && Post->IsVisible()) ++Fixtures;
        if(const auto* Lamp=Signal.Red.Get(); Lamp && Lamp->IsVisible()) ++SignalRed;
        if(const auto* Lamp=Signal.Green.Get(); Lamp && Lamp->IsVisible()) ++SignalGreen;
    }
    Report+=FString::Printf(TEXT("formula_pit_fixtures=%d\nformula_pit_red=%d\nformula_pit_green=%d\n"),Fixtures,SignalRed,SignalGreen);
    for(int32 I=0;I<10;++I)
    {
        const auto& W=ProbeWorkers[I];
        if(!W.bShown) continue;
        Report+=FString::Printf(TEXT("worker_%d_xyz=%.3f,%.3f,%.3f;%.3f,%.3f,%.3f;%.3f,%.3f,%.3f\n"),
            I,W.Pelvis.X,W.Pelvis.Y,W.Pelvis.Z,W.LeftFoot.X,W.LeftFoot.Y,W.LeftFoot.Z,
            W.RightFoot.X,W.RightFoot.Y,W.RightFoot.Z);
        for(int32 J=0;J<2;++J)
            Report+=FString::Printf(TEXT("worker_%d_bones_%d=%.3f,%.3f,%.3f,%.3f,%.3f\n"),
                I,J,W.BoneCm[J][0],W.BoneCm[J][1],W.BoneCm[J][2],W.BoneCm[J][3],W.Toe[J]);
        for(int32 J=0;J<2;++J)
            Report+=FString::Printf(TEXT("worker_%d_knee_%d=%.4f,%.3f\n"),
                I,J,W.KneeBootDot[J],W.KneeForwardCm[J]);
    }
    FFileHelper::SaveStringToFile(Report,*Path);
}

void FPitCrewPlayback::Stop()
{
    if(auto* A=Owner.Get()) A->Destroy();
    Owner.Reset();
    for(auto& Signal:FormulaSignals) Signal=FFormulaSignal{};
    // The crews' parts went with Owner: forget them, so a later Build/Apply makes new ones.
    for(FSlot& Crew:Slot) Crew=FSlot{};
}
