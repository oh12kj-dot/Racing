#include "GT3Cockpit.h"
#include "RaceRoster.h"
#include "GT3ShiftLamps.h"
#include "RaceCrewMotion.h"
#include "SimRecording.h"
#include "SimCoords.h"
#include "TrackMesh.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "StaticMeshResources.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "Materials/MaterialInterface.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"

namespace
{
    // CPU copy is enabled only for the single greenhouse mesh per vehicle.
    // All coordinates are in the same pre-wheelbase-scale mesh space.
    struct FCabinEnvelope
    {
        struct FTriangle { FVector A,B,C; double X0,X1,Y0,Y1; };
        TArray<FTriangle> Surface;
        explicit FCabinEnvelope(const UStaticMesh* Shell)
        {
            if(!Shell || !Shell->bAllowCPUAccess || !Shell->GetRenderData() ||
                Shell->GetRenderData()->LODResources.IsEmpty()) return;
            const auto& L=Shell->GetRenderData()->LODResources[0];
            const auto& V=L.VertexBuffers.PositionVertexBuffer;
            const FIndexArrayView I=L.IndexBuffer.GetArrayView();
            if(!I.Num() || !V.GetNumVertices()) return;
            for(int32 K=0;K+2<I.Num();K+=3)
            {
                const FVector A(V.VertexPosition(I[K])), B(V.VertexPosition(I[K+1])), C(V.VertexPosition(I[K+2]));
                const double Det=(B.X-A.X)*(C.Y-A.Y)-(B.Y-A.Y)*(C.X-A.X);
                if(FMath::Abs(Det)<.0001) continue;
                Surface.Add({A,B,C,FMath::Min3(A.X,B.X,C.X),FMath::Max3(A.X,B.X,C.X),
                    FMath::Min3(A.Y,B.Y,C.Y),FMath::Max3(A.Y,B.Y,C.Y)});
            }
        }
        double Height(double X,double Y) const
        {
            double Z=-1000.;
            for(const auto& T:Surface)
            {
                if(X<T.X0-.001 || X>T.X1+.001 || Y<T.Y0-.001 || Y>T.Y1+.001) continue;
                const FVector U=T.B-T.A, V=T.C-T.A;
                const double D=U.X*V.Y-U.Y*V.X;
                const double M=((X-T.A.X)*V.Y-(Y-T.A.Y)*V.X)/D;
                const double N=(U.X*(Y-T.A.Y)-U.Y*(X-T.A.X))/D;
                if(M>=-.0001 && N>=-.0001 && M+N<=1.0001) Z=FMath::Max(Z,T.A.Z+M*U.Z+N*V.Z);
            }
            return Z;
        }
        void Fit(FVector& P,double Margin=2.2) const
        {
            const double Z=Height(P.X,P.Y);
            if(Z>-500.) P.Z=FMath::Min(P.Z,Z-Margin);
        }
    };
    // A full-size helmet and its entire permitted replay movement fit
    // below the actual shell. All distances are in mesh centimetres.
    constexpr double HeadStand=34., HeadRadius=12.65, RoofAir=3.25;
    constexpr double HeadForeMin=-2.60, HeadForeMax=3.20, HeadSideMax=3.40, HeadHeave=.58;
    struct FShape
    {
        TArray<FVector> P, N;
        TArray<int32> I;
        TArray<FVector2D> UV;
        TArray<FLinearColor> C;
        void Point(FVector V,FVector Normal,FColor Color)
        {
            auto L=FLinearColor::FromSRGBColor(Color);
            L.A=Color.A/255.f;
            P.Add(V); N.Add(Normal);
            // Orthogonal centimetre UVs on formed parts. The dashboard and door skins
            // are smooth continuous surfaces; the display's UVs are set separately.
            if(FMath::Abs(Normal.Z)>.68) UV.Add(FVector2D(V.X,V.Y));
            else if(FMath::Abs(Normal.Y)>.68) UV.Add(FVector2D(V.X,V.Z));
            else UV.Add(FVector2D(V.Y,V.Z));
            C.Add(L);
        }
        void Face(int32 A,int32 B,int32 D)
        {
            // PMC uses the same front-face winding as the built-in UE box.
            if (FVector::DotProduct(FVector::CrossProduct(P[B]-P[A],P[D]-P[A]),N[A]+N[B]+N[D])>0)
                Swap(B,D);
            I.Append({A,B,D});
        }
        void Box(FVector Mid,FVector Half,FColor Color,FQuat Q=FQuat::Identity)
        {
            const FVector Dir[]={FVector::ForwardVector,FVector::RightVector,FVector::UpVector};
            for(int32 A=0;A<3;++A)
            for(double S : {-1.,1.})
            {
                const int32 U=(A+1)%3,V=(A+2)%3;
                const FVector B=Dir[A]*S*Half[A], D=Dir[U]*Half[U], E=Dir[V]*Half[V];
                const int32 J=P.Num();
                for (FVector F : {B-D-E,B+D-E,B+D+E,B-D+E})
                    Point(Mid+Q.RotateVector(F),Q.RotateVector(Dir[A]*S),Color);
                Face(J,J+1,J+2); Face(J,J+2,J+3);
            }
        }
        // Bevelled enclosure made from three octagonal rings; edges catch light without boxy masses.
        void Enclosure(FVector Mid,FVector Half,double Corner,double Bevel,FColor Color,FQuat Q=FQuat::Identity)
        {
            auto Ring=[&](double Inset,double Z)
            {
                const double X=Half.X-Inset,Y=Half.Y-Inset;
                const double K=FMath::Min(Corner, FMath::Min(X,Y)*.75);
                return TArray<FVector>{{-X+K,-Y,Z},{X-K,-Y,Z},{X,-Y+K,Z},{X,Y-K,Z},
                    {X-K,Y,Z},{-X+K,Y,Z},{-X,Y-K,Z},{-X,-Y+K,Z}};
            };
            const TArray<FVector> Bottom=Ring(Bevel*.72,-Half.Z), Lower=Ring(0,-Half.Z+Bevel),
                Upper=Ring(0,Half.Z-Bevel), Top=Ring(Bevel*.72,Half.Z);
            auto Wall=[&](const TArray<FVector>& A,const TArray<FVector>& B)
            {
                for(int32 I0=0;I0<8;++I0)
                {
                    const int32 I1=(I0+1)%8;
                    const FVector Normal=Q.RotateVector(FVector::CrossProduct(A[I1]-A[I0],B[I0]-A[I0]).GetSafeNormal());
                    const int32 X=P.Num();
                    for(FVector V : {A[I0],A[I1],B[I1],B[I0]}) Point(Mid+Q.RotateVector(V),Normal,Color);
                    Face(X,X+1,X+2); Face(X,X+2,X+3);
                }
            };
            Wall(Bottom,Lower); Wall(Lower,Upper); Wall(Upper,Top);
            for(int32 Side : {-1,1})
            {
                const int32 J=P.Num();
                const auto& R=Side>0 ? Top : Bottom;
                for(FVector V:R) Point(Mid+Q.RotateVector(V),Q.RotateVector(FVector(0,0,Side)),Color);
                for(int32 K=1;K<7;++K) Face(J,J+K,J+K+1);
            }
        }
        // A single curved skin, sampled across its section, with shared normals.
        void Skin(const TArray<FVector>& Grid,int32 Rows,int32 Cols,FColor Color,bool Flip=false)
        {
            check(Grid.Num()==Rows*Cols);
            const int32 Start=P.Num();
            for(int32 R=0;R<Rows;++R)
            for(int32 C0=0;C0<Cols;++C0)
            {
                const FVector A=Grid[FMath::Min(R+1,Rows-1)*Cols+C0]-
                    Grid[FMath::Max(R-1,0)*Cols+C0];
                const FVector B=Grid[R*Cols+FMath::Min(C0+1,Cols-1)]-
                    Grid[R*Cols+FMath::Max(C0-1,0)];
                Point(Grid[R*Cols+C0],FVector::CrossProduct(A,B).GetSafeNormal()*(Flip?-1.:1.),Color);
                if(R && C0)
                {
                    const int32 J=Start+R*Cols+C0;
                    Face(J,J-1,J-Cols-1); Face(J,J-Cols-1,J-Cols);
                }
            }
        }
        void Glass(FVector Center,FQuat Q,double HalfWidth,double HalfHeight)
        {
            const FVector Normal=Q.RotateVector(-FVector::ForwardVector);
            const int32 J=P.Num();
            for(int32 Y=0;Y<2;++Y)
            for(int32 X=0;X<2;++X)
            {
                Point(Center+Q.RotateVector(FVector(-3.64,HalfWidth*(X==0 ? -1 : 1),
                    HalfHeight*(Y==0 ? 1 : -1))),Normal,FColor::White);
                UV.Last()=FVector2D(X,Y);
            }
            Face(J,J+1,J+3); Face(J,J+3,J+2);
        }
        void Oval(FVector Mid,FVector Radii,FColor Color,FQuat Q=FQuat::Identity,
                  int32 Ny=8,int32 Nx=14,double A0=0.,double A1=2.*PI,double B0=0.,double B1=PI)
        {
            const int32 J=P.Num();
            for(int32 Y=0;Y<=Ny;++Y)
            for(int32 X=0;X<=Nx;++X)
            {
                const double A=FMath::Lerp(A0,A1,double(X)/Nx);
                const double B=FMath::Lerp(B0,B1,double(Y)/Ny);
                const FVector V(FMath::Cos(A)*FMath::Sin(B),FMath::Sin(A)*FMath::Sin(B),FMath::Cos(B));
                const FVector G(V.X/Radii.X,V.Y/Radii.Y,V.Z/Radii.Z);
                Point(Mid+Q.RotateVector(V*Radii),Q.RotateVector(G.GetSafeNormal()),Color);
                if(X && Y)
                {
                    const int32 K=J+Y*(Nx+1)+X;
                    Face(K,K-1,K-Nx-2); Face(K,K-Nx-2,K-Nx-1);
                }
            }
        }
        void Tube(FVector A,FVector B,double R0,double R1,FColor Color,int32 Sides=10,int32 CapMask=3)
        {
            const FQuat Q=FRotationMatrix::MakeFromX(B-A).ToQuat();
            const int32 J=P.Num();
            for(int32 V=0;V<2;++V)
            for(int32 U=0;U<Sides;++U)
            {
                const double Angle=U*2.*PI/Sides;
                const FVector Nrm=Q.RotateVector(FVector(0,FMath::Cos(Angle),FMath::Sin(Angle)));
                Point((V ? B : A)+Nrm*(V ? R1 : R0),Nrm,Color);
            }
            for(int32 U=0;U<Sides;++U)
            {
                const int32 V=(U+1)%Sides;
                Face(J+U,J+V,J+U+Sides); Face(J+V,J+V+Sides,J+U+Sides);
            }
            // Flat caps have axial normals and are emitted only on exposed ends.
            // Two fitted parts sharing the same end plane must not both cap it.
            for(int32 End=0;End<2;++End)
            {
                if(!(CapMask&(1<<End))) continue;
                const FVector Normal=Q.RotateVector(FVector(End?1.:-1.,0.,0.));
                const int32 Hub=P.Num();
                Point(End?B:A,Normal,Color);
                for(int32 U=0;U<Sides;++U)
                {
                    const FVector RimPoint=P[J+Sides*End+U];
                    Point(RimPoint,Normal,Color);
                }
                for(int32 U=0;U<Sides;++U)
                    Face(Hub,Hub+U+1,Hub+(U+1)%Sides+1);
            }
        }
        // Open duct wall, recessed bore and a radiused rim without coplanar disk faces.
        void Duct(FVector Base,FVector End,double Radius,FColor Housing,FColor Lip,FColor Bore)
        {
            const FVector Axis=(End-Base).GetSafeNormal();
            const FQuat Frame=FRotationMatrix::MakeFromX(Axis).ToQuat();
            constexpr int32 Sectors=28;
            const auto Wall=[&](FVector From,FVector To,double R0,double R1,FColor Ink,bool Inside)
            {
                const int32 J=P.Num();
                for(int32 Ring=0;Ring<2;++Ring)
                    for(int32 K=0;K<Sectors;++K)
                    {
                        const double Angle=K*2.*PI/Sectors;
                        const FVector Radial=Frame.RotateVector(FVector(0,FMath::Cos(Angle),FMath::Sin(Angle)));
                        Point((Ring?To:From)+Radial*(Ring?R1:R0),Inside?-Radial:Radial,Ink);
                    }
                for(int32 K=0;K<Sectors;++K)
                {
                    const int32 M=(K+1)%Sectors;
                    Face(J+K,J+M,J+M+Sectors);
                    Face(J+K,J+M+Sectors,J+K+Sectors);
                }
            };
            Wall(Base,End-Axis*.34,Radius*.87,Radius,Housing,false);
            Wall(End-Axis*.34,End,Radius,Radius*.95,Lip,false);
            Wall(End,End-Axis*.18,Radius*.95,Radius*.80,Lip,true);
            Wall(End-Axis*.18,Base,Radius*.80,Radius*.57,Bore,true);
            Tube(Base-Axis*.2,Base,Radius*.59,Radius*.59,Bore,20);
        }
        UProceduralMeshComponent* Create(UStaticMeshComponent* Parent,UMaterialInterface* Material)
        {
            auto* Owner=Parent->GetOwner();
            auto* Comp=NewObject<UProceduralMeshComponent>(Owner);
            Owner->AddInstanceComponent(Comp);
            Comp->SetupAttachment(Parent);
            Comp->SetCollisionEnabled(ECollisionEnabled::NoCollision);
            Comp->SetGenerateOverlapEvents(false);
            Comp->SetCastShadow(false);
            Comp->SetMaterial(0,Material);
            Comp->RegisterComponent();
            Comp->CreateMeshSection_LinearColor(0,P,I,N,UV,C,{},false,false);
            return Comp;
        }
    };

    const FColor Carbon(34,37,41,215), Coating(51,55,59,200), Metal(92,99,108,120), Steel(126,136,146,115);
    const FColor Rubber(30,28,31,231), Black(21,23,26,155), SeatShell(37,39,44,240);
    const FColor Cloth(53,60,70,240), Seam(82,91,102,240), Glove(47,50,55,240), GloveTop(201,203,202,219);
    const FColor Strap(170,36,28,207), Stitch(224,192,165,228), Visor(38,61,75,57);
    const FVector ColumnAxis=FVector(1.,0.,-0.32).GetSafeNormal();

    // Continuous loom or flexible hose between real sockets. Transport
    // the previous section around each bend to avoid flips on verticals.
    void RoutedHose(FShape& Shape,const TArray<FVector>& Points,double Radius,FColor Jacket,int32 Ribs=0)
    {
        const int32 Sides=Ribs?18:8;
        const int32 Segments=Points.Num()-1;
        const int32 Rows=Ribs?Ribs*4:Segments*4;
        const int32 Base=Shape.P.Num();
        auto Path=[&](double Fraction)
        {
            const double Param=FMath::Clamp(Fraction,0.,1.)*Segments;
            const int32 I=FMath::Min(Segments-1,FMath::FloorToInt(Param));
            const FVector A=Points[I], B=Points[I+1];
            const FVector DA=(B-Points[FMath::Max(I-1,0)])*.5;
            const FVector DB=(Points[FMath::Min(I+2,Segments)]-A)*.5;
            return FMath::CubicInterp(A,DA,B,DB,Param-I);
        };
        FVector Axis=FVector::RightVector;
        for(int32 I=0;I<=Rows;++I)
        {
            const double T=double(I)/Rows;
            const FVector Middle=Path(T);
            const FVector Along=(Path(T+.001)-Path(T-.001)).GetSafeNormal();
            Axis=FVector::VectorPlaneProject(Axis,Along).GetSafeNormal();
            if(Axis.IsNearlyZero()) Axis=FRotationMatrix::MakeFromX(Along).GetUnitAxis(EAxis::Y);
            const FVector Cross=FVector::CrossProduct(Axis,Along);
            const double Fold=Ribs?FMath::Sin(I*PI*.5):0.;
            const double R=Radius*(1.+.07*Fold);
            for(int32 J=0;J<=Sides;++J)
            {
                const double Angle=2.*PI*J/Sides;
                const FVector Normal=Axis*FMath::Cos(Angle)+Cross*FMath::Sin(Angle);
                Shape.Point(Middle+Normal*R,Normal,Fold>.90?Coating:Jacket);
                if(!I || !J) continue;
                const int32 K=Base+I*(Sides+1)+J;
                Shape.Face(K,K-1,K-Sides-2); Shape.Face(K,K-Sides-2,K-Sides-1);
            }
        }
    }

    // Crest / 2020 GT3 reference. Build the driver's cell in local cm.
    // The compact display lives under a single uninterrupted flocked
    // eyelid. All attachments use the live hub and measured screen, not
    // the world-space actor origin or the centre of the windscreen.
    FVector CrestScuttle(const FVector& Hub,const FVector& Screen,double T,double Y)
    {
        const double D=FMath::Abs(Y-Screen.Y);
        const double Arch=FMath::Sqrt(FMath::Max(0.,1.-FMath::Square(D/17.5)));
        const double Corner=FMath::Square(Y/58.);
        const double X=Hub.X+18.7+1.6*Corner+T*(22.-4.6*Corner)+Arch*3.35;
        const double Z=Hub.Z+2.5+1.3*FMath::Sin(T*PI)-8.25*T*T-3.5*Corner
            +Arch*(Screen.Z-Hub.Z+5.8)*(1.-T*T);
        return FVector(X,Y,Z);
    }

    void CrestElectrics(FShape& Cell,const FVector& W)
    {
        // Inset breaker, single ribbed air nozzle, then a separate
        // horizontal row of tip switches above the sloping switch island.
        const FQuat Face(FVector::RightVector,-PI*.5);
        const FVector Plate=W+FVector(18.65,2.0-W.Y,-1.7);
        Cell.Enclosure(Plate,FVector(3.88,12.5,.74),2.8,.35,Coating,Face);
        Cell.Enclosure(Plate-FVector(.76,0,0),FVector(3.46,12.02,.18),2.58,.12,Carbon,Face);
        const FVector Cutoff=Plate+FVector(-1.17,-3.1,.11);
        Cell.Enclosure(Cutoff,FVector(1.63,1.22,.33),.22,.15,Black,Face);
        Cell.Enclosure(Cutoff-FVector(.38,0,0),FVector(1.12,.56,.33),.18,.12,Strap,Face);
        const FVector Vent=Plate+FVector(-.52,7.21,-.36);
        const FVector Axis=FVector(-1.,-.19,-.15).GetSafeNormal();
        const FVector Out=Vent+Axis*6.3;
        Cell.Duct(Vent,Out,3.49,Metal,Steel,Black);
        for(int32 Ring=0;Ring<12;++Ring)
        {
            const double T=.075+.065*Ring;
            const FVector P=FMath::Lerp(Vent,Out,T);
            const double R=3.49*(.87+.14*T)+.07;
            Cell.Tube(P-Axis*.05,P+Axis*.04,R-.11,R,Steel,28,0);
            Cell.Tube(P+Axis*.04,P+Axis*.15,R,R-.11,Steel,28,0);
        }
        Cell.Tube(Out-Axis*1.75,Out-Axis*.25,.60,.51,Steel,12);
        for(int32 J=0;J<6;++J)
        {
            const double Angle=J*PI/3.;
            const FVector Ray=FVector(0,FMath::Cos(Angle),FMath::Sin(Angle));
            Cell.Tube(Out-Axis*.45,Out-Axis*.65+Ray*2.93,.115,.17,Rubber,7);
        }
        const FVector Rail=Plate+FVector(-.56,0,-6.24);
        Cell.Enclosure(Rail,FVector(2.38,11.56,.68),1.28,.29,Carbon,Face);
        for(int32 I=-3;I<=3;++I)
        {
            const FVector Sw=Rail+FVector(-.80,I*2.96,0);
            Cell.Enclosure(Sw,FVector(1.29,.97,.27),.25,.12,Black,Face);
            Cell.Enclosure(Sw-FVector(.32,0,0),FVector(1.06,.78,.23),.24,.10,I?Metal:Strap,
                Face*FQuat(FVector::RightVector,I%2?.18:-.18));
            Cell.Box(Sw+FVector(-.61,0,.48),FVector(.025,.26,.083),Stitch);
        }
        for(double S:{-1.,1.})
            for(const FVector& P:{Plate,Rail})
            {
                const FVector Bolt=P+FVector(-.69,S*10.14,0);
                Cell.Tube(Bolt,Bolt-FVector(.33,0,0),.25,.22,Steel,8);
            }
    }

    // Surveyed scuttle sections, Y running out towards the passenger
    // door. Each X/Z is relative to the movable column centre (cm). Fixed
    // geometry is authored here because the runtime hides GLB fit guides.
    struct FDashRail
    {
        double Y, FrontX, LipZ, CrownZ, ToeZ;
    };
    FVector FormedScuttle(int32 Style,const FVector& W,double T,double Y)
    {
        static constexpr FDashRail RearEngine[]={
            {-58.,19.,-12.,-7.,-14.},{-46.,18.,-9.,-2.,-12.},{-35.,18.,-8.,2.,-9.},
            {-20.,19.,-8.,3.,-8.},{-9.,20.,-8.,-2.,-9.},{3.,18.,-8.,-4.,-10.},
            {21.,16.,-9.,-4.,-10.},{45.,16.,-9.,-4.,-11.},{58.,18.,-12.,-6.,-14.}};
        static constexpr FDashRail Touring[]={
            {-58.,19.,-11.,-6.,-13.},{-44.,18.,-9.,-4.,-10.},{-34.,20.,-9.,-4.,-10.},
            {-23.,20.,-9.,-4.,-10.},{-13.,17.,-9.,-3.,-10.},{2.,18.,-7.,-1.,-10.},
            {17.,17.,-7.,-2.,-10.},{44.,16.,-8.,-3.,-11.},{58.,18.,-11.,-6.,-14.}};
        static constexpr FDashRail Pony[]={
            {-58.,18.,-11.,-7.,-12.},{-48.,17.,-9.,-3.,-9.},{-40.,20.,-7.,1.,-9.},
            {-25.,21.,-6.,2.,-8.},{-12.,20.,-7.,1.,-9.},{0.,19.,-6.,-1.,-11.},
            {25.,19.,-6.,-1.,-11.},{45.,19.,-6.,-2.,-11.},{58.,19.,-11.,-7.,-13.}};
        static constexpr FDashRail MidEngine[]={
            {-58.,20.,-14.,-8.,-14.},{-43.,18.,-10.,-7.,-12.},{-34.,20.,-9.,-6.,-11.},
            {-21.,21.,-9.,-4.,-12.},{-13.,17.,-10.,-6.,-13.},{0.,18.,-8.,-5.,-12.},
            {19.,18.,-8.,-4.,-11.},{38.,20.,-11.,-7.,-12.},{58.,21.,-14.,-9.,-15.}};
        const FDashRail* Profile=Style==1?RearEngine:Style==2?Touring:Style==3?Pony:MidEngine;
        int32 J=0;
        while(J<7 && Y>Profile[J+1].Y) ++J;
        const FDashRail& L=Profile[J];
        const FDashRail& R=Profile[J+1];
        const double S=FMath::SmoothStep(L.Y,R.Y,Y);
        const double X0=FMath::Lerp(L.FrontX,R.FrontX,S);
        const double Z0=FMath::Lerp(L.LipZ,R.LipZ,S);
        const double Z1=FMath::Lerp(L.CrownZ,R.CrownZ,S);
        const double Z2=FMath::Lerp(L.ToeZ,R.ToeZ,S);
        const double Z=T<.30 ? FMath::Lerp(Z0,Z1,FMath::SmoothStep(0.,.30,T)) :
            FMath::Lerp(Z1,Z2,FMath::SmoothStep(.30,1.,T));
        return FVector(W.X+FMath::Lerp(X0,39.-3.*FMath::Square(Y/58.),T),Y,W.Z+Z);
    }

    FVector IgnitionBox(FVector W) { return W+FVector(24,0,-11); }
    constexpr double FootwellFloorOffset=18.;
    FVector KneeFor(FVector Hip,double Side) { return Hip+FVector(30.,Side*8.,2.); }
    FVector FootFor(FVector Hip,double Side) { return Hip+FVector(57.,Side*7.,-8.); }

    FVector PaddleHinge(int32 Side) {return FVector(3.25,Side==0 ? -5.20 : 5.20,2.25);}

    struct FShiftPose {int32 Side=INDEX_NONE; double Curl=0.,Pull=0.;};
    FShiftPose ShiftPose(const FSimRecording& R,int64 Frame,double Alpha,int32 Car)
    {
        // Sample published telemetry only. No timers or mutable event queues: replay
        // seeks, freezes and different playback rates reconstruct this same pose.
        constexpr int32 Window=10;
        const double Cursor=double(Frame)+Alpha;
        for(int64 I=Frame;I>0 && Frame-I<Window;--I)
        {
            const auto& After=R.Get(I);
            const int32 From=R.Get(I-1).Gear[Car], To=After.Gear[Car];
            if(From==To) continue;
            if(From<=0 || To<=0 || From>9 || To>9 || After.SimTick<After.GreenTick) break;
            const double Age=Cursor-double(I);
            const auto Smooth=[](double T){
                const double X=FMath::Clamp(T,0.,1.);
                return X*X*(3.-2.*X);
            };
            FShiftPose P;
            P.Side=To>From ? 1 : 0;
            P.Curl=Smooth((Age+0.35)/1.60)*(1.-Smooth((Age-3.1)/6.20));
            P.Pull=Smooth((Age+0.1)/2.15)*(1.-Smooth((Age-2.65)/4.5));
            return P;
        }
        return {};
    }

    double RoadSteer(const FSimFrame& F,int32 C)
    {
        const auto Body=SimCoords::ToUeRotation(F.Body[C].orientation);
        double Sum=0.;
        for(int32 Side=0;Side<2;++Side)
        {
            const auto Tire=SimCoords::ToUeRotation(F.Wheel[C*4+Side].orientation);
            const FVector Axle=Body.UnrotateVector(Tire.GetRightVector());
            Sum+=FMath::Atan2(-Axle.X,Axle.Y);
        }
        return Sum*0.5;
    }
    FVector Acceleration(const FSimRecording& R,int64 Frame,int32 C)
    {
        // A 60 Hz recorded, causal double difference. Previously a frame could
        // anticipate braking by nine ticks in a replay but not during live play.
        constexpr int32 Span=5;
        if(Frame<2*Span) return FVector::ZeroVector;
        const auto Position=[&](int64 Index)
        {
            return SimCoords::ToUeLocation(R.Get(Index).Body[C].position);
        };
        const auto Load=[&](int64 Index)
        {
            return Position(Index)-2.*Position(Index-Span)+Position(Index-2*Span);
        };
        // Overshoot on release is deliberately small. Blend in the same frame
        // basis, not different axes when the car yaws. No displacement at rest.
        const FVector P=1.08*Load(Frame)-.08*Load(FMath::Max<int64>(2*Span,Frame-5));
        return SimCoords::ToUeRotation(R.Get(Frame).Body[C].orientation).UnrotateVector(P)
            *(double(SimFrameHz*SimFrameHz)/(100.*Span*Span));
    }
    void Put(UProceduralMeshComponent* C,FVector At,FQuat Q=FQuat::Identity,FVector Scale=FVector::OneVector)
    {
        if(C) { C->SetRelativeTransform(FTransform(Q,At,Scale)); }
    }
    // Local +X is up the tilted control panel. A thin film on each
    // switch cap, in real centimetres. No text atlas or new draw calls.
    void SwitchLegend(FShape& Mesh,FVector At,FQuat Q,int32 Symbol,double Size,FColor Dye)
    {
        const FVector Normal=Q.RotateVector(FVector::UpVector);
        auto Stroke=[&](double X0,double Y0,double X1,double Y1)
        {
            const FVector A=At+Q.RotateVector(FVector(Y0,X0,0))*Size;
            const FVector B=At+Q.RotateVector(FVector(Y1,X1,0))*Size;
            const FVector T=(B-A).GetSafeNormal()*(Size*.096);
            const FVector D=FVector::CrossProduct(Normal,T);
            const int32 J=Mesh.P.Num();
            Mesh.Point(A-T+D,Normal,Dye); Mesh.Point(B+T+D,Normal,Dye);
            Mesh.Point(B+T-D,Normal,Dye); Mesh.Point(A-T-D,Normal,Dye);
            Mesh.Face(J,J+1,J+2); Mesh.Face(J,J+2,J+3);
        };
        auto Arc=[&](double X,double Y,double R,double A,double B)
        {
            for(int32 J=0;J<9;++J)
            {
                const double T=A+(B-A)*J/9., U=A+(B-A)*(J+1)/9.;
                Stroke(X+R*FMath::Cos(T),Y+R*FMath::Sin(T),X+R*FMath::Cos(U),Y+R*FMath::Sin(U));
            }
        };
        switch(Symbol%16)
        {
            case 0: // passing light
                Arc(.06,0,.62,-PI*.5,PI*.5); Stroke(.06,-.62,.06,.62);
                for(double R:{-.43,0.,.43}) Stroke(-.26,R,-.76,R-.12);
                break;
            case 1: // wiper
                Arc(0,-.55,1.,.72,PI-.72); Stroke(-.76,.11,-.43,-.55);
                Stroke(.76,.11,.43,-.55); Stroke(0,-.55,.33,.19); break;
            case 2: // warning
                Stroke(0,.73,.75,-.57); Stroke(.75,-.57,-.75,-.57);
                Stroke(-.75,-.57,0,.73); Stroke(0,.10,0,-.17); break;
            case 3: Arc(0,0,.67,2.14,7.28); Stroke(0,.72,0,.02); break;
            case 4: Stroke(.22,.7,-.43,-.07); Stroke(-.43,-.07,.38,.07); Stroke(.38,.07,-.22,-.7); break;
            case 5: // vent
                for(int32 J=0;J<3;++J)
                    Arc(.35*FMath::Cos(J*2.*PI/3.),.35*FMath::Sin(J*2.*PI/3.),.31,0.,2.*PI);
                break;
            case 6: Stroke(0,.69,.49,-.02); Stroke(0,.69,-.49,-.02); Arc(0,-.02,.49,PI,2.*PI); break;
            case 7: Stroke(-.53,-.66,-.53,.65); Stroke(-.53,.65,.18,.65); Stroke(-.53,-.07,.18,-.07);
                Arc(.18,.29,.36,-PI*.5,PI*.5); break;
            case 8: // defog
                for(double X:{-.46,0.,.46})
                {
                    Stroke(X-.07,-.51,X+.08,-.05); Stroke(X+.08,-.05,X-.07,.5);
                }
                Stroke(-.66,-.69,.66,-.69); break;
            case 9: Stroke(-.6,0,.6,0); Stroke(0,-.6,0,.6); break;
            case 10: Stroke(-.6,0,.6,0); break;
            case 11: Arc(0,0,.65,0,PI*2.); Stroke(-.48,-.48,.48,.48); break;
            case 12: // radio
                for(double R:{.34,.73}) {Arc(0.,0.,R,-.93,.93); Arc(0.,0.,R,PI-.93,PI+.93);}
                Stroke(0,-.31,0,.31); break;
            case 13: Stroke(-.61,0,.53,0); Stroke(.53,0,.04,.5); Stroke(.53,0,.04,-.5); break;
            case 14: Stroke(-.61,0,.55,0); Stroke(-.61,0,-.13,.5); Stroke(-.61,0,-.13,-.5); break;
            default: Arc(0,0,.67,0,2.*PI); Stroke(0,.13,0,.42); Stroke(0,.13,.34,-.16); break;
        }
    }
    // The arm meshes are now authored at their actual bone length. A one-unit
    // longitudinal mesh scaled 25x made even shallow folds shade like saw teeth.
    // Keep the physical joint solution; only adapt length on full extension.
    constexpr double ArmSpan=25.5;
    void SuitSleeve(FShape& Shape,bool Upper,double Side,FColor Trim)
    {
        // Longitudinal distance and radius (cm). Fold the upper sleeve all
        // the way around the elbow instead of showing flat caps at the pivot.
        static const FVector2D Bicep[]={{-2.,3.87},{1.3,4.52},{5.4,4.76},{9.8,4.70},
            {15.,4.34},{18.9,4.08},{20.8,4.17},{22.3,3.94},{24.,3.86},{25.5,3.82},
            {26.94,3.57},{28.17,2.71},{29.0,1.54},{29.32,.04}};
        static const FVector2D Forearm[]={{0.,3.22},{1.9,3.48},{3.5,3.62},{5.4,3.65},
            {8.25,3.66},{12.,3.34},{16.,2.98},{18.,2.80},{19.4,2.88},{20.9,2.46},{23.,2.31}};
        const FVector2D* Profile=Upper?Bicep:Forearm;
        const int32 Count=Upper?UE_ARRAY_COUNT(Bicep):UE_ARRAY_COUNT(Forearm);
        // Compress the weave near the inside of the elbow and above the cuff.
        // Subdivide longitudinally before shaping the folds; their *normals*
        // must follow the gathered cloth, not the undeformed arm profile.
        constexpr int32 Sides=24;
        const int32 Start=Shape.P.Num();
        TArray<FVector2D,TInlineAllocator<48>> Rings;
        for(int32 I=0;I<Count-1;++I)
        {
            const int32 Steps=FMath::CeilToInt((Profile[I+1].X-Profile[I].X)/.79);
            for(int32 J=0;J<Steps;++J)
                Rings.Add(FMath::Lerp(Profile[I],Profile[I+1],double(J)/Steps));
        }
        Rings.Add(Profile[Count-1]);
        for(const FVector2D& Ring:Rings)
        {
            const double X=Ring.X;
            const double Fold=FMath::Exp(-FMath::Square((X-(Upper?20.9:5.0))/4.1));
            const double Hem=FMath::Exp(-FMath::Square((X-(Upper?8.1:17.7))/2.9));
            for(int32 J=0;J<=Sides;++J)
            {
                const double Angle=2.*PI*J/Sides;
                const double C=FMath::Cos(Angle), S=FMath::Sin(Angle);
                const double Diagonal=Side*C*2.3+.78*S;
                const double Tuck=.048*Fold*FMath::Sin(X*1.94+Diagonal)
                    +.029*Hem*FMath::Sin(X*2.09-Diagonal)+.009*FMath::Sin(X*.37+3.*Angle);
                const double R=Ring.Y*(1.+Tuck);
                // Stitched inset along the outer sleeve, following the same
                // contour as the cloth. No detached badge mesh on the elbow.
                const int32 D=FMath::Abs(J-(Side>0.?3:9));
                const bool Inset=Upper ? (X>1. && X<18.) : (X>6. && X<19.6);
                const FColor Dye=Inset && D<=1 ? Trim : (D==2 ? Seam : Cloth);
                Shape.Point(FVector(X,R*C,R*S*.96),FVector(0,C,S),Dye);
                Shape.UV.Last()=FVector2D(X,23.*J/Sides);
            }
        }
        for(int32 I=0;I<Rings.Num();++I)
        {
            const int32 Base=Start+I*(Sides+1);
            for(int32 J=0;J<=Sides;++J)
            {
                const int32 A=Base+J;
                const FVector Around=Shape.P[Base+(J+1)%Sides]-Shape.P[Base+(J+Sides-1)%Sides];
                const FVector Along=Shape.P[I+1<Rings.Num()?A+Sides+1:A]-Shape.P[I?A-Sides-1:A];
                Shape.N[A]=FVector::CrossProduct(Around,Along).GetSafeNormal();
                if(!J || !I) continue;
                Shape.Face(A,A-1,A-Sides-2); Shape.Face(A,A-Sides-2,A-Sides-1);
            }
        }
        if(!Upper)
        {
            // Glove gauntlet with a turned fabric border; the forearm ends
            // underneath it and the wrist endpoint remains inside the glove.
            Shape.Tube(FVector(19.92,0,0),FVector(27.3,0,0),2.96,2.34,Glove,20,0);
            Shape.Tube(FVector(19.8,0,0),FVector(20.28,0,0),3.0,3.0,Seam,20,0);
            Shape.Tube(FVector(20.28,0,0),FVector(20.57,0,0),3.0,2.98,Trim,20,0);
            Shape.Tube(FVector(21.1,0,0),FVector(21.33,0,0),2.94,2.91,GloveTop,20,0);
        }
    }

    void Limb(UProceduralMeshComponent* C,FVector A,FVector B,double AuthoredLength=1.)
    {
        if(C) { Put(C,A,FRotationMatrix::MakeFromX(B-A).ToQuat(),FVector(FVector::Distance(A,B)/AuthoredLength,1,1)); }
    }
    // Geometry coordinates are car-local cm. Rear-glass rake and stay lengths come from
    // the three shipped bodies; no common upright wall and no pretend fuel-cell placement.
    void BuildRearCabin(FShape& Shape,const FVector& Hip,const FBox& Cage,const FBox& Liner,int32 Layout)
    {
        const FColor Deck(41,45,49,247), Recess(28,31,35,247), Edge(54,58,64,215);
        const FColor Plate(63,68,74,130), Hardware(132,141,149,116);
        // Layout also includes the Mustang and Huracan families. The old 3-entry
        // swatch overran for both, even though all 5 cages were being built.
        const FColor CagePaint[]={FColor(58,61,67,133),FColor(99,94,82,133),FColor(74,89,84,133),
            FColor(57,61,65,133),FColor(87,88,89,133)};
        if(Layout<0 || Layout>=UE_ARRAY_COUNT(CagePaint)) return;
        const FColor Belt(154,34,25,247), BeltEdge(94,22,17,247);
        const double Rail=Cage.Max.Y-1.8;
        const double StayX=Cage.Min.X+1.5, HoopX=(StayX+26.)*.72;
        const double EndX=Liner.Min.X-3.0;
        const double Floor=Liner.Max.Z;
        const double BreakX=FMath::Lerp(HoopX,EndX,Layout==4 ? .19 : Layout==3 ? .54 : Layout==1 ? .26 : Layout==2 ? .41 : .37);
        const double Half=FMath::Clamp(Rail+10.,47.,56.);
        // Under the rear window, the crown fades out and the last station tucks under the sill.
        // A sloped closeout gives the compartment depth without blocking the window.
        const double X[]={Hip.X-23., BreakX+10., BreakX+2.8, BreakX-4.4, EndX+12., EndX};
        const double Z[]={Hip.Z-FootwellFloorOffset+2.8, Floor+.75, Floor+2., Floor+(Layout==1?11.:8.), Floor+4., Floor+.6};
        const double HalfWidth[]={Half,Half,Half-.7,Half-1.,Half-4.,Half-7.};
        constexpr double Across[]={-1.,-.87,-.65,-.35,0.,.35,.65,.87,1.};
        TArray<FVector> Surface;
        auto At=[&](int32 J,double T)
        {
            const double EdgeRoll=FMath::Square(T);
            return FVector(X[J]+EdgeRoll*(J==5 ? 5. : 2.),HalfWidth[J]*T,Z[J]+EdgeRoll*2.4);
        };
        for(int32 J=0;J<UE_ARRAY_COUNT(X);++J)
            for(double T:Across) Surface.Add(At(J,T));
        Shape.Skin(Surface,UE_ARRAY_COUNT(X),UE_ARRAY_COUNT(Across),Deck,true);
        for(double Side:{-1.,1.})
        {
            TArray<FVector> Cheek;
            for(int32 J=0;J<UE_ARRAY_COUNT(X);++J)
            {
                const auto V=At(J,Side);
                Cheek.Append({V+FVector(0,0,-2.),V+FVector(0,Side*1.7,2.2),V+FVector(0,Side*3.,5.4)});
            }
            Shape.Skin(Cheek,UE_ARRAY_COUNT(X),3,Edge,Side>0);
            for(int32 J=1;J<UE_ARRAY_COUNT(X)-1;++J)
            {
                const FVector Head=At(J,.91*Side)+FVector(0,0,.15);
                Shape.Tube(Head,Head+FVector(0,0,.39),.55,.44,Hardware,6);
            }
            // The existing rear stays terminate near these feet, adjacent to the panel flanges.
            const double FootY=Side*FMath::Min(Rail,Half-4.);
            const auto ZAt=[&](double AtX,double AtY)
            {
                for(int J=0;J<UE_ARRAY_COUNT(X)-1;++J)
                {
                    const auto A=At(J,AtY/HalfWidth[J]), B=At(J+1,AtY/HalfWidth[J+1]);
                    if(AtX>=B.X)
                        return FMath::Lerp(A.Z,B.Z,FMath::Clamp((A.X-AtX)/(A.X-B.X),0.,1.));
                }
                return At(UE_ARRAY_COUNT(X)-1,AtY/HalfWidth[UE_ARRAY_COUNT(X)-1]).Z;
            };
            const double FootZ=ZAt(StayX,FootY);
            Shape.Enclosure(FVector(StayX,FootY,FootZ-.15),FVector(5.1,4.7,1.2),1.1,.36,Plate);
            for(double DX:{-3.25,3.25})
                Shape.Tube(FVector(StayX+DX,FootY+Side*2.8,FootZ+.65),
                    FVector(StayX+DX,FootY+Side*2.8,FootZ+1.45),.57,.45,Hardware,6);
        }
        // Raised flanges and pressed ribs break up the shelf, leaving its edges serviceable.
        for(double T:{-.57,-.29,0.,.29,.57})
        {
            const auto P=At(3,T)+FVector(-2.,0,.38), Q=At(4,T)+FVector(3.,0,.34);
            Shape.Enclosure((P+Q)*.5,FVector(FVector::Dist(P,Q)*.43,1.25,.58),.83,.33,Edge,
                FRotationMatrix::MakeFromXY(Q-P,FVector::RightVector).ToQuat());
        }
        for(double S:{-.88,.88})
        {
            const auto P=At(2,S), Q=At(3,S);
            Shape.Tube(P+FVector(0,0,.4),Q+FVector(0,0,.4),.46,.39,Plate,8);
        }
        const double BarZ=Hip.Z+16.6;
        Shape.Tube(FVector(HoopX,-Rail,BarZ),FVector(HoopX,Rail,BarZ),1.54,1.54,CagePaint[Layout],16);
        for(double S:{-1.,1.})
        {
            Shape.Tube(FVector(HoopX,S*(Rail-3.25),BarZ),FVector(HoopX,S*Rail,BarZ),1.83,1.83,Plate,12);
            const double SeatY=Hip.Y+S*7.15, LoopY=Hip.Y+S*8.05;
            const FVector Slot=Hip+FVector(-23.0,S*7.15,23.2);
            const FVector Loop(HoopX+.30,LoopY,BarZ+1.78);
            // Dark guide sits in the visible seat-back shell; web runs to the real crossbar.
            Shape.Enclosure(Slot+FVector(-.15,0,0),FVector(.72,2.68,1.3),.48,.24,Recess);
            const FVector Run=Loop-Slot;
            const FQuat WebRot=FRotationMatrix::MakeFromXY(Run,FVector::RightVector).ToQuat();
            Shape.Box((Slot+Loop)*.5,FVector(Run.Size()*.5,2.06,.16),Belt,WebRot);
            Shape.Box(FMath::Lerp(Slot,Loop,.47),FVector(1.72,2.16,.34),Hardware,WebRot);
            Shape.Box(FMath::Lerp(Slot,Loop,.47)+WebRot.RotateVector(FVector(0,0,.32)),
                FVector(1.0,1.58,.16),BeltEdge,WebRot);
            Shape.Tube(FVector(HoopX,LoopY-2.06,BarZ),FVector(HoopX,LoopY+2.06,BarZ),
                1.81,1.81,Belt,16);
            const FQuat ShellLean(FVector::RightVector,-.17);
            Shape.Enclosure(Hip+FVector(-19.4,S*10.8,12.0),FVector(1.4,1.95,7.4),.68,.48,Edge,ShellLean);
            Shape.Tube(FVector(Hip.X-20.8,SeatY, Hip.Z+8.5),FVector(Hip.X-21.1,SeatY,Hip.Z+8.5),
                .45,.45,Hardware,6);
        }
    }

    FVector ElbowFor(FVector Shoulder,FVector Wrist,FVector Bend)
    {
        // Solve the two-bone elbow between a body-attached shoulder and a rim-attached wrist.
        constexpr double Upper=ArmSpan;
        const FVector D=Wrist-Shoulder;
        const FVector Forward=D.GetSafeNormal();
        const double Dist=FVector::Distance(Shoulder,Wrist);
        const double Along=FMath::Min(Dist*0.5,Upper);
        const double Height=FMath::Sqrt(FMath::Max(0.,Upper*Upper-Along*Along));
        return Shoulder+Forward*Along+FVector::VectorPlaneProject(Bend,Forward).GetSafeNormal()*Height;
    }
}

void FGT3Cockpit::Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry& Geometry)
{
    Track=&Geometry;
    if(!World || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoGT3Cockpit"))) {return;}
    auto* Mat=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    if(!Mat) Mat=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/CabinSurfaces/M_GT3CabinSurfaces.M_GT3CabinSurfaces"));
    const bool bTrim=Mat!=nullptr;
    if(!Mat) Mat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Cockpit/M_GT3Cockpit.M_GT3Cockpit"));
    if(!Mat) {return;} // Never hide original furniture if the add-on is unavailable.
    auto* ScreenMat=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/RaceDisplay/M_GT3RaceDisplay.M_GT3RaceDisplay"));
    const bool bGearScreen=ScreenMat!=nullptr;
    if(!ScreenMat)
        ScreenMat=LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Game/Spike/Instruments/M_GT3Instruments.M_GT3Instruments"));
    Seats.SetNum(Actors.Num());
    TMap<const UStaticMesh*,FCabinEnvelope> Envelopes;
    TMap<const UStaticMesh*,TPair<double,int32>> HeadFits;
    for(int32 Car=0;Car<Actors.Num();++Car)
    {
        UStaticMeshComponent *Seat=nullptr,*Wheel=nullptr,*Display=nullptr,*Harness=nullptr,*Cage=nullptr,*TubDash=nullptr,*Liner=nullptr,*Canopy=nullptr;
        for(const auto& W : Actors[Car])
        {
            auto* Actor=Cast<AStaticMeshActor>(W.Get());
            auto* C=Actor ? Actor->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* M=C ? C->GetStaticMesh() : nullptr;
            if(!M) {continue;}
            if(M->GetFName()==TEXT("cockpit_seat")) {Seat=C;}
            else if(M->GetFName()==TEXT("steering_wheel")) {Wheel=C;}
            else if(M->GetFName()==TEXT("dash_display")) {Display=C;}
            else if(M->GetFName()==TEXT("seat_harness")) {Harness=C;}
            else if(M->GetFName()==TEXT("roll_cage")) {Cage=C;}
            else if(M->GetFName()==TEXT("cockpit_liner")) {Liner=C;}
            else if(M->GetFName()==TEXT("glass")) {Canopy=C;}
            else if(M->GetFName()==TEXT("cockpit_dash")) {TubDash=C;}
        }
        if(!Seat || !Wheel || !Display) {continue;}
        const FBox SB=Seat->GetStaticMesh()->GetBoundingBox(), WB=Wheel->GetStaticMesh()->GetBoundingBox();
        const FBox DB=Display->GetStaticMesh()->GetBoundingBox();
        if(!SB.IsValid || !WB.IsValid || !DB.IsValid) {continue;}
        auto& A=Seats[Car];
        // Bind runs before wheelbase replay scaling. The hidden seat owns
        // every live cabin mesh, but its placeholder asset has no inverse
        // wheelbase correction. The cage and glass *do* have it. Match their
        // actual exported frame once; do not stretch the driver with the car.
        if(Cage && Canopy)
        {
            const FVector Frame=Cage->GetComponentScale();
            if(Frame.X>0. && Frame.Y>0. && Frame.Equals(Canopy->GetComponentScale(),.0001))
            {
                A.Cage=Cage; A.Canopy=Canopy; A.Seat=Seat;
                A.CameraX=Frame.X/Frame.Y;
                Seat->SetWorldScale3D(Frame);
            }
        }
        A.Wheel=FVector(DB.GetCenter().X-10.,WB.GetCenter().Y,DB.GetCenter().Z+1.5);
        A.Sign=A.Wheel.Y<0 ? -1. : 1.;
        A.Hip=FVector(FMath::Clamp(SB.Min.X+19.,A.Wheel.X-47.,A.Wheel.X-37.),A.Wheel.Y,SB.Min.Z+10.5);
        const UStaticMesh* RoofMesh=Canopy?Canopy->GetStaticMesh():nullptr;
        if(!Envelopes.Contains(RoofMesh)) Envelopes.Emplace(RoofMesh,FCabinEnvelope(RoofMesh));
        const auto& Envelope=Envelopes.FindChecked(RoofMesh);
        struct FSweepFit { double Limit=1000.; int32 SampleCount=0; };
        auto MeasureHead=[&](const FVector& Hip)
        {
            FSweepFit Fit;
            const double CenterX=Hip.X-3.2;
            constexpr double Step=1.75, Pad=Step*.72;
            const double X0=HeadForeMin-HeadRadius-Pad, X1=HeadForeMax+HeadRadius+Pad;
            const double Y1=HeadSideMax+HeadRadius+Pad;
            for(double DX=X0;DX<=X1+Step*.9;DX+=Step)
            for(double DY=-Y1;DY<=Y1+Step*.9;DY+=Step)
            {
                const double A0=FMath::Max(0.,FMath::Max(HeadForeMin-DX,DX-HeadForeMax)-Pad);
                const double B0=FMath::Max(0.,FMath::Abs(DY)-HeadSideMax-Pad);
                const double R2=A0*A0+B0*B0;
                if(R2>HeadRadius*HeadRadius) continue;
                const double Top=Envelope.Height(CenterX+DX,Hip.Y+DY);
                if(Top<=-500.) continue;
                const double H=FMath::Sqrt(HeadRadius*HeadRadius-R2);
                Fit.Limit=FMath::Min(Fit.Limit,Top-H);
                ++Fit.SampleCount;
            }
            return Fit;
        };
        // Fit the seat and whole occupant to the roof, not a tiny helmet or
        // a detached head. Movement continues about the fitted seat pose.
        const double InitialHipZ=A.Hip.Z;
        FSweepFit Fit;
        // The model's meshes share the same anchors for all liveries.
        if(const auto* Saved=HeadFits.Find(RoofMesh))
        {
            Fit.Limit=Saved->Key; Fit.SampleCount=Saved->Value;
        }
        else
        {
            Fit=MeasureHead(A.Hip);
            HeadFits.Emplace(RoofMesh,TPair<double,int32>(Fit.Limit,Fit.SampleCount));
        }
        if(Fit.SampleCount<200 && Canopy)
        {
            const FBox Bounds=Canopy->GetStaticMesh()->GetBoundingBox();
            if(Bounds.IsValid) Fit.Limit=FMath::Min(Fit.Limit,Bounds.Max.Z-HeadRadius-5.5);
        }
        if(Fit.Limit>900.) Fit.Limit=103.0;
        A.HeadLimit=Fit.Limit-RoofAir;
        A.SeatDrop=FMath::Max(0.,A.Hip.Z+HeadStand+HeadHeave-A.HeadLimit);
        A.HeadFitSamples=Fit.SampleCount;
        A.Hip.Z-=A.SeatDrop;
        A.HeadFitGap=Fit.Limit-(A.Hip.Z+HeadStand+HeadHeave);
        A.OriginalHeadFitGap=Fit.Limit-(FMath::Min(InitialHipZ+34.0,103.7)+HeadHeave);
        // Match the 992 wheel/column to its compact seat-to-windscreen
        // package. The seat stays where it passed the roof/hip fit audit.
        const bool bPorsche=Seat->GetStaticMesh()->GetPathName().Contains(TEXT("gt_grid_flare"));
        if(bPorsche) A.Wheel.X-=11.;
        const auto H=A.Hip, W=A.Wheel;
        const FVector Root=W-ColumnAxis*1.2, Base=IgnitionBox(W);
        const FQuat Pitch(FVector::RightVector,-0.28);
        const FColor Livery[]={FColor(222,224,222,109),FColor(233,186,52,103),FColor(195,56,57,110),
            FColor(59,122,189,112),FColor(71,166,146,114),FColor(224,109,50,107)};

        const FString Asset=Seat->GetStaticMesh()->GetPathName();
        A.Style=Asset.Contains(TEXT("gt_grid_crest")) ? 0 : Asset.Contains(TEXT("gt_grid_flare")) ? 1 :
            Asset.Contains(TEXT("gt_grid_ridge")) ? 2 : Asset.Contains(TEXT("gt_grid_mesa")) ? 3 :
            Asset.Contains(TEXT("gt_grid_ion")) ? 4 : INDEX_NONE;
        const bool bMesa=A.Style==3, bIon=A.Style==4;
        const bool bCrest=A.Style==0 || bMesa, bFlare=A.Style==1 || bIon, bRidge=A.Style==2;
        const bool bCoachCrest=A.Style==0;
        FShape Cabin;
        if(Cage && Liner)
        {
            const FBox CageBounds=Cage->GetStaticMesh()->GetBoundingBox();
            const FBox LinerBounds=Liner->GetStaticMesh()->GetBoundingBox();
            const int32 Layout=A.Style;
            if(CageBounds.IsValid && LinerBounds.IsValid && Layout>=0 && Layout<UE_ARRAY_COUNT(RearBound))
            {
                BuildRearCabin(Cabin,H,CageBounds,LinerBounds,Layout);
                ++RearBound[Layout];
            }
        }
        // Build one dashboard from the column opening to the bulkhead. A raised brow
        // over the cluster is part of the skin, not a separate pedestal.
        // The photos show three distinct mounts: inset beneath the AMG brow,
        // nested in the Porsche fascia, and a lower exposed pod on the BMW.
        FVector Screen=W+(bCoachCrest ? FVector(15.9,.15,5.12) : bMesa ? FVector(16.7,.42,3.5) : bIon ? FVector(12.65,1.10,2.85) : bCrest ? FVector(17.5,.80,-.85) :
            bFlare ? FVector(13.75,4.60,1.80) : FVector(16.3,.50,3.65));
        const FQuat ScreenQ=FQuat(FVector::UpVector,bFlare?-.14:bRidge?-.18:-.10)*
            FQuat(FVector::RightVector,bFlare?.085:bRidge?.13:.105);
        const double ScreenHalfWidth=bCoachCrest ? 8.65 : bMesa ? 12.35 : bIon ? 9.35 : bFlare ? 11.45 : bRidge ? 10.85 : 10.20;
        const double ScreenHalfHeight=bCoachCrest ? 5.48 : bIon ? 4.78 : bFlare ? 5.68 : bRidge ? 5.35 : 5.60;
        const auto FitScreen=[&](const FVector& P)
        {
            double Gap=1000.;
            // Ion has a shallow pod; the trailing shade is fitted point by
            // point below. A fictitious 7.2 cm deep box depressed this
            // display below the hub in the wedge-shaped greenhouse.
            for(double Y : {-ScreenHalfWidth-1.7,0.,ScreenHalfWidth+1.7})
            for(double X : {-3.8,1.8,(bPorsche || bIon)?3.0:7.2})
            {
                const FVector Corner=P+ScreenQ.RotateVector(FVector(X,Y,ScreenHalfHeight+1.7));
                const double RoofZ=Envelope.Height(Corner.X,Corner.Y);
                if(RoofZ>-500.) Gap=FMath::Min(Gap,RoofZ-Corner.Z);
            }
            return FMath::Max(0.,(bPorsche?2.15:3.0)-Gap);
        };
        // For the 992 the display is a shallow high inset, not a long
        // pedestal beneath the wheel. Find a safe fit in the actual cooked
        // windscreen envelope; favour the centre above the steering hub.
        if(bPorsche)
        {
            double Best=-1.e6;
            for(double X : {13.0,13.75,14.5,15.5})
            for(double Y : {4.6,6.8,9.0,11.2})
            {
                const FVector Test=W+FVector(X,Y,3.25);
                const double Drop=FitScreen(Test);
                const double Score=Test.Z-Drop-.12*(Y-4.6)-.08*FMath::Abs(X-14.5);
                if(Score<=Best) continue;
                Best=Score; Screen=Test; A.DisplayDrop=Drop;
            }
        }
        else A.DisplayDrop=FitScreen(Screen);
        Screen.Z-=A.DisplayDrop;
        A.Instrument=Screen;
        const FColor DashMat=bFlare ? FColor(68,69,72,230) : bRidge ? FColor(54,57,62,205) : FColor(63,65,68,247);
        const FColor Felt(32,34,39,254), PanelMat(48,51,57,215);
        const FColor Woven(38,41,46,215), DarkMetal(73,77,83,131);
        // Keep the upper dash below the windscreen, with separate open
        // cavities for the occupants rather than a solid forward shelf.
        const double FloorZ=H.Z-FootwellFloorOffset;
        const double ToeX=H.X+74.;
        const double DoorSide=TubDash ? FMath::Clamp(TubDash->GetStaticMesh()->GetBoundingBox().Max.Y-4.,49.,56.) : 52.;
        const FColor FloorMat=bMesa ? FColor(156,161,168,180) : bRidge ? FColor(83,84,89,180) : bFlare ? FColor(44,47,53,239) : FColor(35,39,46,239);
        const FColor SillMat=bMesa ? FColor(139,145,153,178) : bRidge ? FColor(103,106,111,185) : FColor(55,59,66,230);
        TArray<FVector> Fairing;
        constexpr int32 DashRows=12, DashCols=49;
        for(int32 R=0;R<DashRows;++R)
        {
            const double T=double(R)/(DashRows-1);
            for(int32 C=0;C<DashCols;++C)
            {
                const double Y=FMath::Lerp(-58.,58.,double(C)/(DashCols-1));
                if(bCoachCrest)
                {
                    FVector CrownPoint=CrestScuttle(W,Screen,T,Y);
                    Envelope.Fit(CrownPoint);
                    Fairing.Add(CrownPoint);
                    continue;
                }
                FVector P=FormedScuttle(A.Style,W,T,Y);
                // The screen is now lower in the dash. Recess only the part
                // crossing the active display footprint, not the whole cowl.
                FVector L=ScreenQ.UnrotateVector(P-Screen);
                if(FMath::Abs(L.Y)<ScreenHalfWidth+1.7 && L.X<-2.82 && L.Z>-ScreenHalfHeight-.50)
                {
                    L.Z=-ScreenHalfHeight-.50;
                    P=Screen+ScreenQ.RotateVector(L);
                }
                Envelope.Fit(P);
                Fairing.Add(P);
            }
        }
        Cabin.Skin(Fairing,DashRows,DashCols,DashMat);
        // The demister shelf bridges to the existing cowl without filling
        // the footwells. It slopes forward and down behind the windscreen.
        if(Liner)
        {
            const FBox B=Liner->GetStaticMesh()->GetBoundingBox();
            TArray<FVector> CowlTrim;
            for(int32 R=0;R<5;++R)
            for(int32 C=0;C<DashCols;++C)
            {
                const double T=R/4.;
                const FVector Start=Fairing[(DashRows-1)*DashCols+C];
                const FVector End(FMath::Max(Start.X+2.,B.Max.X-3.0),Start.Y*.94,
                    W.Z-(bCrest ? 15. : bFlare ? 23. : 20.)-2.*FMath::Square(Start.Y/58.));
                FVector V=FMath::Lerp(Start,End,T);
                Envelope.Fit(V);
                CowlTrim.Add(V);
            }
            Cabin.Skin(CowlTrim,5,DashCols,DashMat);
        }
        const auto RearLip=[&](int32 C) { return Fairing[C]; };
        TArray<FVector> Apron;
        for(int32 R=0;R<4;++R)
        for(int32 C=0;C<DashCols;++C)
        {
            const double U=R/3.;
            const auto V=RearLip(C);
            if(bCoachCrest)
            {
                const double Depth=V.Z-(W.Z-12.4+2.6*FMath::Square(V.Y/58.));
                Apron.Add(V+FVector(2.6*U*U,0,-Depth*U));
                continue;
            }
            Apron.Add(V+FVector(3.0*U,0,-(5.0+2.5*FMath::Exp(-FMath::Square(V.Y/15.)))*U));
        }
        Cabin.Skin(Apron,4,DashCols,PanelMat,true);
        // Thin return lip closes the dashboard itself, not the space below it.
        TArray<FVector> ReturnLip;
        for(int32 R=0;R<2;++R)
        for(int32 C=0;C<DashCols;++C)
            ReturnLip.Add(Apron[3*DashCols+C]+FVector(R*11.,0.,R*2.3));
        Cabin.Skin(ReturnLip,2,DashCols,FloorMat,true);
        for(double S : {-1.,1.})
        {
            // Seat rails and the pedal box sit in the bottom of a pressed tub.
            // The two open bays span from the narrow tunnel to the formed sills.
            TArray<FVector> Pan;
            const double PanX[]={H.X-29.,H.X-17.,H.X+10.,H.X+27.,H.X+51.,H.X+66.,ToeX};
            const double Rise[]={2.,.65,0.,0.,0.,.10,2.2};
            for(int32 I=0;I<7;++I)
            {
                const double Side=DoorSide+(I>=5 ? -2.0 : 2.0);
                const double X=PanX[I], Z=FloorZ+Rise[I];
                Pan.Append({FVector(X,S*4.,Z+1.0),FVector(X,S*10.,Z+.12),
                    FVector(X,S*21.,Z),FVector(X,S*37.,Z),FVector(X,S*(Side-4.),Z+.05),
                    FVector(X,S*Side,Z+4.5),FVector(X,S*(Side+1.4),Z+13.0)});
            }
            Cabin.Skin(Pan,7,7,FloorMat,S<0.);
            TArray<FVector> Firewall;
            for(int32 I=0;I<4;++I)
            {
                const double U=I/3.;
                for(double Y : {3.5,11.,24.,39.,DoorSide-2.})
                    Firewall.Add(FVector(ToeX+4.*U,S*Y,FloorZ+2.0+19.*U));
            }
            Cabin.Skin(Firewall,4,5,FloorMat,S<0.);
            // Turn the top edge back into the underside of the demister,
            // spanning just the toe-box end. Preserve the open pedal sweep.
            TArray<FVector> ToeReturn;
            for(double T:{0.,.32,.80,1.})
                for(int32 J=0;J<5;++J)
                {
                    const FVector Lower=Firewall[15+J];
                    const double C0=(Lower.Y+58.)/116.*(DashCols-1);
                    const int32 C=FMath::FloorToInt(C0);
                    const FVector Upper=FMath::Lerp(Fairing[(DashRows-1)*DashCols+C],
                        Fairing[(DashRows-1)*DashCols+C+1],C0-C);
                    ToeReturn.Add(FMath::Lerp(Lower,Upper,T)+FVector(1.9*FMath::Sin(T*PI),0,0));
                }
            Cabin.Skin(ToeReturn,4,5,Carbon,S<0.);
            for(double Y : {16.,43.})
                Cabin.Enclosure(FVector(H.X+30.,S*Y,FloorZ+.32),FVector(28.,.79,.52),.58,.24,SillMat);
            // Shoulder and recessed centre of the passenger-side floor
            // fixings: keep them on the raised rib, clear of the pedal sweep.
            if(S*A.Sign<0.)
            {
                for(double X:{9.,29.,51.})
                {
                    const FVector Bolt(H.X+X,S*43.,FloorZ+.81);
                    Cabin.Tube(Bolt,Bolt+FVector(0,0,.12),.56,.54,DarkMetal,14,2);
                    Cabin.Tube(Bolt+FVector(0,0,.11),Bolt+FVector(0,0,.31),.35,.32,Metal,6,2);
                    Cabin.Tube(Bolt+FVector(0,0,.30),Bolt+FVector(0,0,.33),.15,.14,Black,6,2);
                }
            }
            Cabin.Tube(FVector(H.X-26.,S*(DoorSide+.8),FloorZ+11.5),
                FVector(H.X+58.,S*(DoorSide+.8),FloorZ+10.4),1.25,1.0,SillMat);
            if(bRidge)
            {
                // Exposed pressed-metal passenger toe panel, fastened to the
                // existing floor with rounded hems rather than a deep box.
                for(double In:{18.,24.,30.,36.})
                {
                    const FVector Pos(H.X+47.,S*In,FloorZ+.50);
                    Cabin.Enclosure(Pos,FVector(19.,.47,.36),.37,.15,SillMat);
                }
                for(double X:{H.X+32.,H.X+60.})
                    for(double In:{14.,41.})
                    {
                        const FVector Point(X,S*In,FloorZ+.29);
                        Cabin.Tube(Point,Point+FVector(0,0,.31),.42,.37,DarkMetal,8);
                    }
            }
        }
        // The authored stays stop at windscreen height. Sleeve each original
        // end down to a bolted spreader atop the outer pressed floor, never a
        // second bar running beside the one in the glass. In the authored cm
        // frame the tip is cowl -22/-30, belt +2.5, 91% of hoop half-width.
        if(Cage && Liner)
        {
            const auto B=Cage->GetStaticMesh()->GetBoundingBox();
            const auto L=Liner->GetStaticMesh()->GetBoundingBox();
            if(B.IsValid && L.IsValid)
                for(double Side:{-1.,1.})
                {
                    const FVector End(L.Max.X+13.-(bCrest?22.:30.),Side*.91*(B.Max.Y-1.8),B.Min.Z+12.5);
                    A.StayEnd=End;
                    const FVector Shoe(H.X+60.5,Side*(DoorSide-8.5),FloorZ+.69);
                    const FVector Down=(Shoe-End).GetSafeNormal();
                    Cabin.Tube(End-Down*.68,Shoe,1.79,1.82,DarkMetal,18,0);
                    Cabin.Oval(End,FVector(1.87),DarkMetal,FQuat::Identity,8,16);
                    Cabin.Tube(End+Down*.92,End+Down*2.1,1.96,1.95,Metal,18);
                    Cabin.Enclosure(Shoe,FVector(4.7,3.74,.61),1.04,.31,DarkMetal);
                    Cabin.Tube(Shoe,Shoe-Down*2.0,2.35,1.94,Coating,16,2);
                    for(double X:{-3.18,3.18})
                        for(double Y:{-2.37,2.37})
                        {
                            const FVector Bolt=Shoe+FVector(X,Y,.52);
                            Cabin.Tube(Bolt,Bolt+FVector(0,0,.46),.43,.38,Steel,6);
                        }
                    ++StayFeet;
                }
        }
        // The rear bulkhead meets the seat pan at its lowered forward station.
        Cabin.Tube(Root,Base,2.15,2.5,Steel,14);
        Cabin.Tube(W+ColumnAxis*3.,W+ColumnAxis*11.,4.6,3.3,Coating,14);
        Cabin.Tube(W+ColumnAxis*2.,W+ColumnAxis*4.0,3.4,3.4,Metal,14);
        const FQuat FaceQ=ScreenQ*FQuat(FVector::RightVector,-PI*.5);
        const auto DisplayAt=[&](double X,double Y,double Z){ return Screen+ScreenQ.RotateVector(FVector(X,Y,Z)); };
        const double WH=ScreenHalfWidth, HT=ScreenHalfHeight;
        Cabin.Enclosure(Screen,FVector(HT+.87,WH+1.06,2.61),bFlare?1.14:1.62,.50,Coating,FaceQ);
        // Display surface is x=-3.64 cm. The front lip is an open ring,
        // beginning behind that plane, so it cannot mask live telemetry.
        const double MountFaceFront=-3.35;
        Cabin.Enclosure(DisplayAt(-3.02,0.,0.),FVector(HT+.29,WH+.47,.24),.62,.12,Black,FaceQ);
        if(bCoachCrest)
        {
            // Roll the brow over the square opening and knit it to the
            // first scuttle row behind the display. No closed front panel.
            TArray<FVector> InstrumentBrow;
            for(double T:{0.,.14,.37,.68,1.})
                for(int32 J=0;J<=32;++J)
                {
                    const double A0=PI*J/32.;
                    const double Y=FMath::Cos(A0);
                    const double Z=FMath::Max(0.,FMath::Sin(A0));
                    const FVector Inner=DisplayAt(MountFaceFront,
                        (WH+1.18)*FMath::Sign(Y)*FMath::Pow(FMath::Abs(Y),.38),
                        (HT+1.31)*FMath::Pow(Z,.38)-.27);
                    const FVector End=CrestScuttle(W,Screen,.015,Screen.Y+Y*17.5);
                    InstrumentBrow.Add(FMath::Lerp(Inner,End,T)+FVector(0,0,1.32*FMath::Sin(PI*T)*Z));
                }
            Cabin.Skin(InstrumentBrow,5,33,DashMat,true);
            CrestElectrics(Cabin,W);
        }
        else if(bCrest || bFlare)
        {
            // Join the instrument opening to the dash top with a continuous
            // shroud. The driver can see through the rectangular opening.
            constexpr int32 Sides=24;
            const double OuterW=WH+(bCrest?5.4:7.35);
            const double OuterH=HT+(bCrest?3.5:2.50);
            constexpr double Tier[]={0.,.25,.65,1.};
            TArray<FVector> Brow;
            for(double T:Tier)
                for(int32 I=0;I<=Sides;++I)
                {
                    const double Theta=PI*I/Sides;
                    const double Y=FMath::Cos(Theta), Z=FMath::Sin(Theta);
                    const double Pow=bCrest?.47:.28;
                    const double Wd=FMath::Lerp(WH+1.58,OuterW,T);
                    const double Rh=FMath::Lerp(HT+1.0,OuterH,T);
                    const double Height=Rh*FMath::Pow(FMath::Max(0.,Z),Pow)-(.40+7.0*T*T);
                    FVector Edge=DisplayAt(FMath::Lerp(MountFaceFront,bCrest?15.8:bIon?12.1:10.4,T),
                        FMath::Sign(Y)*FMath::Pow(FMath::Abs(Y),Pow)*Wd,Height);
                    if(bFlare) Envelope.Fit(Edge,1.95);
                    Brow.Add(Edge);
                }
            Cabin.Skin(Brow,4,Sides+1,bCrest?DashMat:Woven,true);
            for(double Side:{-1.,1.})
            {
                TArray<FVector> Cheek;
                for(double T:{0.,.35,.72,1.})
                    for(double Y:{0.,.63,1.})
                        Cheek.Add(DisplayAt(FMath::Lerp(1.,13.,T),
                            Side*FMath::Lerp(WH+.98,OuterW-.35,Y),
                            FMath::Lerp(-HT-1.9,-12.2,T)-1.1*Y));
                Cabin.Skin(Cheek,4,3,bCrest?DashMat:Woven,Side<0.);
            }
        }
        else
        {
            // The reference BMW pod is exposed rather than moulded into a
            // wide hood. Its folded chassis tabs are visible from the side.
            Cabin.Enclosure(DisplayAt(-.2,0.,HT+.57),FVector(.52,WH+.96,1.83),.49,.25,Black,FaceQ);
            for(double Side : {-1.,1.})
            {
                const FVector Ear=DisplayAt(1.30,Side*(WH-.44),-HT-.21);
                const FVector Chassis=DisplayAt(7.7,Side*(WH-1.82),-HT-6.21);
                const FQuat Bracket=FRotationMatrix::MakeFromXZ(Chassis-Ear,FVector::UpVector).ToQuat();
                Cabin.Enclosure((Ear+Chassis)*.5,FVector(FVector::Dist(Chassis,Ear)*.54,1.46,.30),
                    .60,.14,DarkMetal,Bracket);
                Cabin.Tube(Ear,Ear-FVector(.42,0,0),.41,.35,Steel,12);
                Cabin.Tube(Chassis,Chassis+FVector(0,0,.56),.46,.39,Metal,12);
            }
        }
        for(double Side : {-1.,1.})
        {
            const FVector Bolt=DisplayAt(MountFaceFront,Side*(WH+.71),-HT-.13);
            Cabin.Tube(Bolt,Bolt-ScreenQ.GetForwardVector()*.19,.27,.25,Steel,12);
        }
        double ReadableGap=1000.;
        for(const FVector& Point:Fairing)
        {
            const FVector Local=ScreenQ.UnrotateVector(Point-Screen);
            if(FMath::Abs(Local.Y)<=WH && FMath::Abs(Local.Z)<=HT)
                ReadableGap=FMath::Min(ReadableGap,Local.X+3.64);
        }
        MinInstrumentSightGap=FMath::Min(MinInstrumentSightGap,ReadableGap);
        if(ScreenMat)
        {
            FShape DisplayMesh;
            DisplayMesh.Glass(Screen,ScreenQ,ScreenHalfWidth,ScreenHalfHeight);
            auto* Panel=DisplayMesh.Create(Seat,ScreenMat);
            A.Dash=UMaterialInstanceDynamic::Create(ScreenMat,Panel);
            if(A.Dash.IsValid())
            {
                if(bGearScreen) A.Dash->SetScalarParameterValue(TEXT("ClusterStyle"),float(A.Style));
                Panel->SetMaterial(0,A.Dash.Get());
                ++DashBound;
                if(bGearScreen) ++GearDiscs;
            }
        }
        else
        {
            Cabin.Box(Screen+ScreenQ.RotateVector(FVector(-3,0,0)),FVector(.12,ScreenHalfWidth,ScreenHalfHeight),FColor(30,51,62,110),ScreenQ);
        }
        // Locate a single switch plane before building the tunnel. The loft stays
        // behind the panel face even at the rear edge of the upright consoles.
        const double TX=W.X;
        const FVector Bank(TX+(bCoachCrest?-.8:bMesa?4.2:bIon?4.8:bFlare?5.2:7.2), bIon?3.4:bFlare?2.5:bRidge?1.:0.,
            W.Z+(bCoachCrest?-14.3:bMesa?-9.6:bIon?-6.7:bFlare?-5.0:-6.5));
        const double PanelTilt=bCoachCrest?-.36:bMesa?-.69:bIon?-.81:bFlare?-.85:-.98;
        const FQuat Q(FVector::RightVector,PanelTilt);
        const double PanelLength=bMesa?12.7:bIon?11.8:bFlare?13.4:bRidge?12.1:15.8;
        const double PanelWidth=bCoachCrest?8.95:bMesa?8.5:bIon?8.25:bFlare?10.:8.9;
        const FVector Up=Q.GetUpVector();
        const auto OnPanel=[&](double Xv,double Yv,double Z){return Bank+Q.RotateVector(FVector(Xv,Yv,Z));};
        const double PX[]={H.X-12.,H.X+9.,TX-9.,TX+5.,TX+12.,TX+19.,TX+27.,TX+35.,TX+43.};
        const double PanelSpan=Q.GetForwardVector().X*PanelLength+1.55;
        TArray<double> Stops;
        Stops.Append(PX,UE_ARRAY_COUNT(PX));
        Stops.Add(Bank.X-PanelSpan);
        Stops.Add(Bank.X+PanelSpan);
        Stops.Sort();
        double Clearance=1000.;
        const int32 ClipCols=25;
        const double HW[]={5.8,6.5,7.5,8.4,8.8,9.1,9.4,10.3,11.3};
        const double DZ[]={-18.,-16.5,-14.2,-12.9,-10.9,-9.7,-8.1,-11.6,-16.2};
        TArray<FVector> Tunnel;
        for(double X : Stops)
        {
            int32 R=0;
            while(R<7 && X>PX[R+1]) ++R;
            const double Tm=FMath::Clamp((X-PX[R])/(PX[R+1]-PX[R]),0.,1.);
            for(int32 C=0;C<ClipCols;++C)
            {
                const double Angle=FMath::Lerp(-PI*.5,PI*.5,double(C)/(ClipCols-1));
                const double Y=FMath::Lerp(HW[R],HW[R+1],Tm)*FMath::Sin(Angle);
                const double Z=W.Z+FMath::Lerp(DZ[R],DZ[R+1],Tm)-(bFlare?2.3:bRidge?1.1:0.);
                FVector P(X,Y,FMath::Lerp(FloorZ+.4,Z,FMath::Pow(FMath::Max(0.,FMath::Cos(Angle)),bRidge?.19:.60)));
                if(FMath::Abs(P.X-Bank.X)<=PanelSpan+1.e-5)
                {
                    const double D=FVector::DotProduct(P-Bank,Up);
                    if(D>-.93) P.Z-= (D+.93)/Up.Z;
                    Clearance=FMath::Min(Clearance,-.63-FVector::DotProduct(P-Bank,Up));
                }
                Tunnel.Add(P);
            }
        }
        MinConsoleGap=FMath::Min(MinConsoleGap,Clearance);
        Cabin.Skin(Tunnel,Stops.Num(),ClipCols,Carbon);
        // The AMG island's dark fitted cheeks connect its sloped hardware
        // panel to the raised tunnel instead of leaving a floating edge.
        if(bCoachCrest)
            for(double Side:{-1.,1.})
            {
                TArray<FVector> Island;
                for(double X : {-13.9,-11.6,-4.,4.,10.4,13.7})
                {
                    const double T=1.-.15*FMath::Square(X/14.);
                    Island.Add(OnPanel(X,Side*(PanelWidth-.46)*T,-.60));
                    Island.Add(OnPanel(X,Side*(PanelWidth+.83)*T,-1.8));
                    Island.Add(OnPanel(X,Side*(PanelWidth+1.23)*T,-4.8));
                }
                Cabin.Skin(Island,6,3,Carbon,Side<0.);
            }
        // A visible return under each inclined switch bank meets the actual loft.
        // Sample the tunnel at the nearest station/column on each side, leaving
        // the lower bay open for the loom and the driver's knees.
        if(!bCoachCrest)
            for(double Side:{-1.,1.})
            {
                TArray<FVector> Bracket;
                for(double R:{-.83,-.50,0.,.48,.83})
                {
                    const FVector Edge=OnPanel(R*PanelLength,Side*(PanelWidth-.8),-.54);
                    const double Station=FMath::Clamp(Edge.X+2.1,Stops[0],Stops.Last());
                    int32 J=0;
                    while(J+2<Stops.Num() && Station>Stops[J+1]) ++J;
                    const int32 K=Side<0.?6:ClipCols-7;
                    const double A0=(Station-Stops[J])/FMath::Max(.001,Stops[J+1]-Stops[J]);
                    const FVector Mount=FMath::Lerp(Tunnel[J*ClipCols+K],Tunnel[(J+1)*ClipCols+K],A0);
                    Bracket.Append({Edge,Edge-Up*.85,Mount+FVector(0,0,-.15)});
                }
                Cabin.Skin(Bracket,5,3,Carbon,Side<0.);
            }
        // Bolted frame, perimeter seal and family-specific switch hardware.
        Cabin.Enclosure(Bank,FVector(PanelLength,PanelWidth,.63),bCrest?3.1:1.42,.37,Carbon,Q);
        Cabin.Enclosure(OnPanel(.1,0,.645),FVector(PanelLength-.68,PanelWidth-.62,.12),bCrest?2.6:1.2,.075,DarkMetal,Q);
        Cabin.Enclosure(OnPanel(.1,0,.73),FVector(PanelLength-1.1,PanelWidth-.88,.13),bCrest?2.4:1.03,.09,FColor(32,35,38,248),Q);
        if(!bCoachCrest)
        {
            double Rearward=1000.;
            for(const FVector& Vertex : Apron)
                if(FMath::Abs(Vertex.Y-Bank.Y)<PanelWidth+2.8) Rearward=FMath::Min(Rearward,Vertex.X);
            // In plan view, the key face and the dashboard never overlap. This
            // also protects the lower switches from any apron tessellation.
            const double FaceForward=OnPanel(PanelLength,0,-.63).X;
            MinConsoleDashGap=FMath::Min(MinConsoleDashGap,Rearward-FaceForward);
        }
        for(double X : {-1.,1.})
        for(double Y : {-1.,1.})
        {
            const FVector P=OnPanel(X*(PanelLength-1.6),Y*(PanelWidth-1.40),.90);
            Cabin.Tube(P-Up*.11,P+Up*.12,.28,.25,Steel,10);
            Cabin.Tube(P+Up*.10,P+Up*.16,.13,.12,Black,6);
            if(X<0. || bCrest)
            {
                const FVector Mount=OnPanel(-PanelLength+1.4,Y*(PanelWidth-1.6),-.68);
                const FVector Anchor(Mount.X+3.,Y*4.6,FloorZ+.65);
                Cabin.Tube(Anchor,Mount,.68,.61,DarkMetal,12);
            }
        }
        auto Knob=[&](double X,double Y,double Radius,FColor Ink)
        {
            const auto P=OnPanel(X,Y,.89);
            Cabin.Tube(P-Up*.065,P+Up*.34,Radius,Radius,Metal,20);
            for(int32 J=0;J<=8;++J)
            {
                const double A0=(J-4.)*.59;
                const FVector Arc(FMath::Cos(A0),FMath::Sin(A0),0.);
                const FVector Tick=OnPanel(X,Y,1.25)+Q.RotateVector(Arc)*(Radius*.88);
                Cabin.Box(Tick,FVector(Radius*.086,.047,.043),J==4?Strap:Stitch,Q*FQuat(FVector::UpVector,A0));
            }
            Cabin.Tube(P+Up*.34,P+Up*1.11,Radius*.76,Radius*.70,Ink,20,2);
            Cabin.Box(OnPanel(X-.01,Y,2.033),FVector(Radius*.55,.16,.052),Stitch,Q);
        };
        // Colour 19 in the finish channel is a thin backlit legend.
        int32 Legend=0;
        auto Film=[&](FVector P,double Scale,bool Isolator=false)
        {
            const int32 Id=Isolator ? 3 : Legend++%16;
            const FColor Ink=Isolator ? FColor(255,236,211,19)
                : (Id==2 || Id==4) ? FColor(255,164,59,19)
                : bRidge ? (Id==5 || Id==7 ? FColor(65,227,115,19) : FColor(103,211,254,19))
                : bIon ? FColor(239,225,164,19)
                : bFlare ? FColor(166,203,255,19) : FColor(220,229,236,19);
            SwitchLegend(Cabin,P,Q,Id,Scale,Ink);
        };
        auto Key=[&](double X,double Y,double HX,double HY,FColor Ink,bool bInlay)
        {
            Cabin.Enclosure(OnPanel(X,Y,1.02),FVector(HX,HY,.19),.38,.095,Ink,Q);
            if(bInlay) Cabin.Enclosure(OnPanel(X,Y,1.185),FVector(HX-.18,HY-.18,.10),.24,.068,Black,Q);
            if(!bIon || !bInlay)
                Film(OnPanel(X,Y,bInlay?1.308:1.233),FMath::Min(HX,HY)*.84,!bInlay);
        };
        if(bCoachCrest)
        {
            // Paired adjusters, guarded master and a recessed six-key
            // tail. Positions follow the tapered transmission cover.
            for(double Side:{-1.,1.})
            {
                Knob(10.7,Side*3.32,1.51,Side>0?FColor(42,112,167,148):FColor(199,167,51,160));
                Knob(6.55,Side*3.32,1.24,Black);
                for(int32 J=0;J<3;++J) Key(-2.2-J*3.63,Side*2.18,1.29,1.57,Coating,true);
            }
            Knob(2.12,3.4,1.30,DarkMetal);
            Key(1.84,-2.,1.50,1.35,Strap,false);
            for(double X:{.69,3.02})
                Cabin.Tube(OnPanel(X,-3.5,1.),OnPanel(X,-3.5,3.14),.30,.30,Strap,12);
            Cabin.Tube(OnPanel(.69,-3.5,3.14),OnPanel(3.02,-3.5,3.14),.30,.30,Strap,12);
            Knob(-12.06,0.,1.09,Strap);
        }
        else if(bMesa)
        {
            // The photographed Mustang GT3 has a tall split switch bank
            // and yellow guards on its inboard tunnel. No street-car clock
            // or decorative vent bank across the passenger side.
            const FColor Guard(213,198,62,194);
            Cabin.Enclosure(OnPanel(2.,-3.3,.945),FVector(8.48,3.20,.10),.41,.063,Carbon,Q);
            for(int32 J=0;J<5;++J)
                for(int32 K=0;K<2;++K)
                    Key(8.24-3.15*J,-4.8+3.0*K,1.28,1.21,Metal,true);
            for(int32 J=0;J<3;++J)
            {
                const double X=7.8-4.45*J;
                for(double Y:{2.1,5.05})
                {
                    const FVector At=OnPanel(X,Y,.96);
                    Cabin.Tube(At-Up*.15,At+Up*.34,.95,.87,DarkMetal,16);
                    Cabin.Tube(At+Up*.30,At+Up*1.03,.69,.54,(J==1 && Y>3.)?Strap:Black,16,2);
                    Cabin.Enclosure(OnPanel(X-1.3,Y,.95),FVector(.27,.92,.10),.10,.065,Guard,Q);
                }
            }
            Knob(-6.95,1.8,1.54,Guard);
            Knob(-6.95,5.35,1.22,Rubber);
            // Power module on the side of the transmission tunnel and
            // separately clamped harnesses. Leave the centre of the pan clear.
            const FVector Unit(H.X+50.,12.0,FloorZ+7.6);
            const FQuat SideFace(FVector::ForwardVector,-PI*.5);
            Cabin.Enclosure(Unit,FVector(9.45,6.70,1.71),1.16,.42,Carbon,SideFace);
            Cabin.Enclosure(Unit+FVector(0,1.60,0),FVector(8.87,6.04,.48),.8,.24,Coating,SideFace);
            for(double X:{-6.86,6.86})
            {
                // Feet span the clearance between the base casting and pan.
                const FVector Tab=Unit+FVector(X,.87,-7.06);
                Cabin.Enclosure(Tab,FVector(1.33,2.21,.62),.54,.23,DarkMetal);
                const FVector Bolt=Tab+FVector(0,1.71,.56);
                Cabin.Tube(Bolt,Bolt+FVector(0,0,.42),.38,.33,Metal,6);
                Cabin.Enclosure(Unit+FVector(X,-3.13,-.4),FVector(1.06,2.22,3.50),.48,.17,Coating);
            }
            for(int32 I=0;I<7;++I)
                Cabin.Enclosure(Unit+FVector(-7.85+2.61*I,2.17,0),FVector(.33,5.67,.19),.16,.11,Black,SideFace);
            for(double X:{-8.5,8.5})
                for(double Z:{-5.4,5.4})
                {
                    const FVector Bolt=Unit+FVector(X,1.82,Z);
                    Cabin.Tube(Bolt,Bolt+FVector(0,.56,0),.44,.39,Metal,6);
                }
            // Across the sill, offset the lines on the floor instead of
            // running them through the driver's shins or through the stay.
            for(int32 I=0;I<2;++I)
            {
                const double Y=16.+I*2.3;
                const FVector Plug=Unit+FVector(8.,.64,2.18-I*4.);
                const FVector Sock(H.X+75.1,Y+3.,FloorZ+9.8-I*5.);
                Cabin.Tube(Plug,Plug+FVector(3.0,0,0),1.45,1.14,Black,16);
                Cabin.Tube(Plug+FVector(2.3,0,0),Plug+FVector(2.84,0,0),1.23,1.23,
                    I?FColor(34,89,162,150):Metal,16);
                RoutedHose(Cabin,{Plug+FVector(2.82,0,0),Plug+FVector(6.,.8,0),
                    FVector(H.X+69.,Y+2.,Sock.Z),Sock},.59,Rubber);
                Cabin.Tube(Sock-FVector(.7,0,0),Sock+FVector(1.8,0,0),1.18,1.32,DarkMetal,16);
                const FVector Lead=Unit+FVector(-8.55,.55,1.4-I*3.);
                const FVector Rail(H.X+23.,Y,FloorZ+1.63);
                const FVector Lug(H.X+2.8,Y+5.,FloorZ+1.92);
                Cabin.Tube(Lead,Lead-FVector(2.4,0,0),1.34,1.19,Black,16);
                RoutedHose(Cabin,{Lead-FVector(2.2,0,0),Lead+FVector(-5.,.84,-1.1),
                    FVector(H.X+32.,Y,FloorZ+1.8),Rail,Rail-FVector(9.,-.64,0.),Lug},.51,Rubber);
                Cabin.Enclosure(Rail-FVector(0,0,.35),FVector(.57,.92,1.12),.24,.16,DarkMetal);
                Cabin.Enclosure(Lug-FVector(0,0,.56),FVector(2.,1.05,1.2),.56,.28,Black);
                Cabin.Tube(Lug,Lug+FVector(0,0,1.32),.54,.47,Steel,8);
            }
        }
        else if(bIon)
        {
            // The EVO2 has individually bordered round switches; the
            // reference's red rectangular isolator breaks the pattern.
            const FColor Safety(216,207,47,184);
            for(int32 J=0;J<4;++J)
            for(int32 K=-1;K<=1;++K)
            {
                const double X=6.25-J*4.22,Y=K*4.39;
                if(K==1 && J==1) Key(X,Y,1.31,1.4,Strap,false);
                else
                {
                    Key(X,Y,1.65,1.79,Safety,true);
                    const FVector P=OnPanel(X,Y,1.31);
                    Cabin.Tube(P-Up*.055,P+Up*.47,.97,.86,Coating,18);
                    Film(P+Up*.493,.82);
                }
            }
            // EVO2: route a short coiled lead between stationary terminals
            // under the pod and behind the shift paddles. Do not connect
            // either end to the rotating face or across the LCD.
            const FVector Start=W+FVector(7.8,4.58,-3.57);
            const FVector End=DisplayAt(-1.65,WH-.7,-HT-1.93);
            Cabin.Tube(Start-FVector(0,1.59,0),Start,.74,.61,DarkMetal,14);
            Cabin.Tube(Start-FVector(0,.54,0),Start+FVector(0,.07,0),.64,.59,Metal,12);
            Cabin.Tube(End+FVector(0,0,1.66),End,.71,.58,Black,14);
            Cabin.Tube(End+FVector(0,0,.64),End-FVector(0,0,.06),.61,.53,Metal,12);
            TArray<FVector> Coil;
            const FVector Right=FVector::CrossProduct(End-Start,FVector::UpVector).GetSafeNormal();
            for(int32 I=0;I<=48;++I)
            {
                const double Faz=double(I)/48.;
                const double Turn=Faz*16.*PI;
                const double EnvelopeR=.64*FMath::Min(1.,Faz*(1.-Faz)*12.);
                Coil.Add(FMath::Lerp(Start,End,Faz)+Right*(EnvelopeR*FMath::Cos(Turn))+
                    FVector(0,0,EnvelopeR*FMath::Sin(Turn)-2.73*FMath::Sin(PI*Faz)));
            }
            RoutedHose(Cabin,Coil,.124,Rubber);
            const FVector Vent=W+FVector(18.,18.-W.Y,-7.3);
            // Seat the face ahead of the sloped fairing. The old bore
            // exposed a horizontal strip of the cowl across the outlet.
            Cabin.Duct(Vent+FVector(3.,0,0),Vent-FVector(3.4,0,0),3.51,Carbon,Metal,Black);
            Cabin.Tube(Vent-FVector(1.46,0,0),Vent-FVector(1.63,0,0),2.69,2.69,Black,28);
            for(int32 V=-2;V<=2;++V)
            {
                const double Z=.94*V;
                Cabin.Enclosure(Vent+FVector(-2.47,0,Z),FVector(.48,FMath::Sqrt(2.72*2.72-Z*Z),.085),
                    .12,.035,DarkMetal,FQuat(FVector::RightVector,.22));
            }
            Cabin.Enclosure(Vent-FVector(2.87,0,0),FVector(.27,.61,.22),.19,.07,Coating);
        }
        else if(bFlare)
        {
            // Porsche 992: nearly upright carbon panel with dark backlit keys
            // and a separate passenger-side round air duct.
            const FColor Backlit(75,108,166,177);
            for(int32 R=0;R<5;++R)
            for(int32 C=0;C<3;++C)
                Key(-3.8+3.45*R,-5.8+3.85*C,1.21,1.23,Backlit,true);
            Knob(-8.8,-3.,.94,Strap);
            Knob(8.5,6.0,1.28,FColor(189,154,45,156));
            // The real 992 has a fluted tube immediately to the right
            // of the binnacle as well as a low outlet beside the keypad.
            const FVector Inlet=DisplayAt(5.9,WH+5.9,-.65);
            const FVector Outlet=DisplayAt(-4.6,WH+5.9,-.65);
            const FVector Nozzle=(Outlet-Inlet).GetSafeNormal();
            Cabin.Duct(Inlet,Outlet,3.24,Coating,Rubber,Black);
            for(int32 I=0;I<15;++I)
            {
                const double T=.16+.049*I;
                const FVector P=FMath::Lerp(Inlet,Outlet,T);
                const double R=3.24*(.87+.135*T)+.08;
                Cabin.Tube(P-Nozzle*.04,P+Nozzle*.06,R-.12,R,DarkMetal,28,0);
                Cabin.Tube(P+Nozzle*.06,P+Nozzle*.16,R,R-.12,DarkMetal,28,0);
            }
            const FVector Duct=OnPanel(-5.5,8.5,.4)+FVector(0,3.,0);
            const FVector Mouth=Duct+FVector(-5.,3.2,0.);
            Cabin.Duct(Duct,Mouth,3.45,DarkMetal,Rubber,Black);
            const FVector Battery(ToeX-10.,-A.Sign*(DoorSide-8.3),FloorZ+3.75);
            Cabin.Enclosure(Battery,FVector(7.,5.,3.45),.95,.42,Black);
            Cabin.Box(Battery+FVector(0,0,3.38),FVector(7.35,1.15,.38),Metal);
            for(double Side:{-1.,1.})
            {
                const FVector T=Battery+FVector(4.6,Side*3.05,3.51);
                Cabin.Tube(T,T+FVector(0,0,1.10),.91,.84,Side>0?Strap:Rubber);
                Cabin.Tube(T+FVector(0,0,.85),T+FVector(4.,Side*2.,.85),.31,.31,Rubber);
            }
        }
        else
        {
            // BMW: the flexible demister duct runs along the passenger
            // well below the electronics rail. A ribbed boot meets the vent.
            const FVector Air(W.X+18.,30.,W.Z-15.);
            const FVector Boot(H.X+18.,24.,FloorZ+4.55);
            Cabin.Enclosure(Boot-FVector(0,0,1.22),FVector(4.26,4.4,3.12),.87,.47,Carbon);
            const FVector SeatLip=Boot+FVector(0,0,1.83);
            Cabin.Tube(SeatLip,SeatLip+FVector(0,0,.37),3.95,3.78,DarkMetal,24);
            for(double X:{-3.36,3.36})
                for(double Y:{-3.43,3.43})
                {
                    const FVector Stud=SeatLip+FVector(X,Y,0.);
                    Cabin.Tube(Stud,Stud+FVector(0,0,.49),.42,.32,Steel,6);
                }
            RoutedHose(Cabin,{SeatLip,SeatLip+FVector(.90,.25,3.20),Boot+FVector(10.,1.9,7.7),
                Air-FVector(18.,.66,1.10),Air-FVector(7.,0,.1),Air},3.02,Rubber,28);
            Cabin.Tube(Air-FVector(3.22,0,0),Air+FVector(2.7,0,0),3.38,3.51,DarkMetal,20);
            for(double X:{1.58,2.54})
                Cabin.Tube(Air-FVector(X,0,0),Air-FVector(X-.38,0,0),3.49,3.49,Metal,20);
            // M4: compact four-column square keypad with a distinct lower switch panel.
            const FColor KeyBorder(103,108,116,188);
            for(int32 R=0;R<4;++R)
            for(int32 C=0;C<4;++C)
                Key(-1.4+3.12*R,-5.4+3.55*C,1.18,1.30,KeyBorder,true);
            Knob(-7.45,-4.5,1.04,Strap);
            Knob(-7.45,0.,1.04,Strap);
            Knob(-7.45,4.5,1.04,DarkMetal);
        }
        Cabin.Enclosure(FVector(H.X+56.,H.Y,FloorZ+.45),FVector(14.2,15.3,.7),2.15,.32,Coating);
        Cabin.Enclosure(FVector(H.X+65.,H.Y,FloorZ+3.9),FVector(4.,14.1,3.55),1.3,.5,DarkMetal);
        // Low heel rest underneath the boots; open air in front of the knees.
        Cabin.Enclosure(FVector(H.X+53.,H.Y,FloorZ+2.3),FVector(6.4,12.4,2.3),1.4,.70,Coating);
        for(double X : {50.,53.,56.})
            Cabin.Box(FVector(H.X+X,H.Y,FloorZ+4.64),FVector(.44,11.1,.15),Rubber);
        // Bucket lower rails, cushion, shell and side/head bolsters.
        for(double S : {-1.,1.})
        {
            // Folded brackets under the bucket, not four posts ending
            // above the pan. Each base spans the pressed ribs and each
            // upper cheek reaches inside the side of the carbon shell.
            const FVector Runner=H+FVector(3,S*13.,-8.);
            Cabin.Enclosure(Runner,FVector(18.8,1.49,1.42),1.04,.53,DarkMetal);
            Cabin.Enclosure(Runner+FVector(0,S*1.43,.19),FVector(17.9,.19,.51),.17,.1,Metal);
            for(double X : {-11.,14.})
            {
                const FVector Pad(H.X+X,H.Y+S*13.,FloorZ+.64);
                Cabin.Enclosure(Pad,FVector(5.08,2.16,.69),.81,.31,DarkMetal);
                Cabin.Enclosure(Pad+FVector(0,S*.28,4.98),FVector(2.73,.69,4.53),.59,.26,Coating);
                Cabin.Enclosure(Pad+FVector(0,S*.58,11.42),FVector(2.58,.71,3.25),.67,.37,Carbon);
                for(double Dx:{-3.87,3.87})
                {
                    const FVector Bolt=Pad+FVector(Dx,0,.64);
                    Cabin.Tube(Bolt,Bolt+FVector(0,0,.54),.59,.50,Steel,6);
                }
                for(double Z:{4.3,12.24})
                {
                    const FVector Lug=Pad+FVector(0,S*.72,Z);
                    Cabin.Tube(Lug,Lug+FVector(0,S*.84,0),.72,.68,Metal,12);
                    Cabin.Tube(Lug+FVector(0,S*.78,0),Lug+FVector(0,S*1.12,0),.46,.40,DarkMetal,6);
                }
            }
            const double PadSide=bFlare?15.6:bRidge?15.0:14.7;
            const double Wing=bFlare?9.1:bRidge?7.5:8.35;
            const FVector HeadSide=H+FVector(-11.3,S*(bFlare?13.15:12.85),30.9);
            Cabin.Oval(H+FVector(.5,S*PadSide,.25),FVector(bCrest?20.:18.4,3.05,bRidge?5.5:4.8),Carbon);
            Cabin.Oval(H+FVector(-1.,S*(PadSide-.7),1.12),FVector(17.,2.28,3.9),Cloth);
            Cabin.Oval(H+FVector(-12.,S*13.7,18.2),FVector(5.45,3.2,17.3),Carbon,Pitch);
            Cabin.Enclosure(HeadSide,FVector(Wing,2.2,bFlare?6.35:5.7),2.1,1.22,Carbon,Pitch);
            Cabin.Enclosure(HeadSide+FVector(.25,-S*1.78,.15),FVector(Wing-.9,1.23,4.93),
                1.64,.78,Cloth,Pitch);
        }
        Cabin.Oval(H+FVector(3,0,-3.9),FVector(20,14.1,3.75),Carbon);
        Cabin.Oval(H+FVector(3.4,0,-2.25),FVector(17.8,12.8,3.65),Cloth);
        Cabin.Oval(H+FVector(-15.9,0,15.2),FVector(5.32,14.7,20.7),Carbon,Pitch);
        Cabin.Oval(H+FVector(-12.4,0,14.6),FVector(2.9,10.8,17.),Cloth,Pitch);
        Cabin.Oval(H+FVector(-19,0,27.6),FVector(5.3,12.3,10.7),Coating,Pitch);
        // A formed demister strip rather than floating thin pieces on the curved dash.
        // Bilinear patches follow the same fairing samples, spaced 3.4 mm above it
        // to avoid a grazing view intersecting or depth-fighting the surface.
        const auto TopSample=[&](double Row,double Col)
        {
            const int32 R=FMath::FloorToInt(Row), C=FMath::FloorToInt(Col);
            return FMath::Lerp(
                FMath::Lerp(Fairing[R*DashCols+C],Fairing[R*DashCols+C+1],Col-C),
                FMath::Lerp(Fairing[(R+1)*DashCols+C],Fairing[(R+1)*DashCols+C+1],Col-C),Row-R);
        };
        for(int32 Slot=0;Slot<14;++Slot)
        {
            const double Col=9.+Slot*2.;
            TArray<FVector> Louvre;
            for(double R : {9.15,9.50,9.85})
                for(double C : {Col-.38,Col,Col+.38})
                    Louvre.Add(TopSample(R,C)+FVector(0,0,.34));
            Cabin.Skin(Louvre,3,3,FColor(26,29,33,242));
        }
        if(bMesa)
        {
            // Full-width folded return on the passenger carbon shelf.
            // Follow the real front edge rather than projecting a flat
            // decorative applique through its curved upper surface.
            TArray<FVector> Return;
            for(int32 I=21;I<DashCols;++I)
            {
                const FVector At=Fairing[I];
                Return.Append({At+FVector(.25,0.,.16),At+FVector(-.42,0.,-.08),
                    At+FVector(-.49,0.,-1.12),At+FVector(.75,0.,-2.12)});
            }
            Cabin.Skin(Return,DashCols-21,4,Carbon,true);
            for(int32 I:{29,35,40,45})
            {
                const FVector At=Fairing[I]+FVector(-.41,0.,-.65);
                Cabin.Tube(At+FVector(.08,0,0),At-FVector(.22,0,0),.27,.23,Metal,8);
            }
        }
        if(bPorsche || bRidge)
        {
            for(double Y:{-49.,39.,49.})
            {
                if(bRidge && Y==39.) continue; // supplied by the flexible hose
                const FVector Vent(W.X+19.9,Y,W.Z-15.0);
                Cabin.Enclosure(Vent,FVector(1.9,bRidge ? 4.55 : 3.55,2.33),.70,.43,DarkMetal);
                Cabin.Box(Vent-FVector(1.95,0,0),FVector(.12,bRidge ? 3.93 : 3.12,1.79),Black);
                for(double Z:{-.89,0.,.89})
                    Cabin.Box(Vent+FVector(-2.18,0,Z),FVector(.19,bRidge ? 3.93 : 3.12,.13),Coating);
            }
        }
        for(double S : {-1.,1.})
        {
            TArray<FVector> Door;
            constexpr double Long[]={-25.,-19.,-4.,20.,34.,43.};
            constexpr double Drop[]={12.,3.,0.,.5,3.3,10.};
            for(int32 R=0;R<6;++R)
            for(int32 C=0;C<5;++C)
            {
                const double V=C/4.;
                Door.Add(FVector(H.X+Long[R],S*(DoorSide-4.5*FMath::Sin(V*PI)),
                    H.Z-16.+V*(19.-Drop[R])));
            }
            Cabin.Skin(Door,6,5,Woven,S<0);
            const FVector Trim(H.X+(bRidge?21.:bFlare?17.:20.),S*(DoorSide-2.95),H.Z+(bFlare?-.9:.4));
            Cabin.Enclosure(Trim,FVector(bCrest?6.9:5.6,1.2,bFlare?2.12:1.55),1.04,.32,Carbon);
            const FVector Left=Trim+FVector(-4.05,-S*1.12,.28),Right=Trim+FVector(4.05,-S*1.12,.28);
            const FVector Center=Trim+FVector(0.,-S*2.18,-.88);
            // Curved woven door pull between its two inset anchors, not two sticks.
            TArray<FVector> Loop;
            for(int32 K=0;K<=8;++K)
            {
                const double T=K/8., U=1.-T;
                const FVector RimPoint=U*U*Left+2.*U*T*(2.*Center-.5*(Left+Right))+T*T*Right;
                const FVector Width(0,0,.58-.08*FMath::Sin(T*PI));
                Loop.Append({RimPoint-Width,RimPoint+Width});
            }
            Cabin.Skin(Loop,9,2,bRidge?Rubber:Strap,S>0.);
            for(const FVector P:{Left,Right})
                Cabin.Enclosure(P,FVector(.82,.74,.77),.30,.25,DarkMetal);
            for(double X : {-15.,4.,27.,37.})
                Cabin.Tube(FVector(H.X+X,S*(DoorSide-2.75),H.Z-10),
                    FVector(H.X+X,S*(DoorSide-3.05),H.Z-10),.36,.36,DarkMetal,8);
        }
        if(Cage)
        {
            const FBox B=Cage->GetStaticMesh()->GetBoundingBox();
            if(B.IsValid)
            {
                // Inboard of the OEM bar and behind the screen: no changes to glass or the exterior.
                const double Rail=FMath::Clamp(B.Max.Y-3.5,37.,49.);
                const double HeaderZ=B.Max.Z-.4;
                const double Back=FMath::Max(B.Min.X+6.,H.X-42.);
                const double Front=FMath::Min(W.X+4.,B.Max.X-19.);
                TArray<FVector> Roof;
                for(int32 R=0;R<8;++R)
                for(int32 C=0;C<15;++C)
                {
                    const double T=R/7., S=(C-7.)/7.;
                    Roof.Add(FVector(FMath::Lerp(Back,Front,T)-1.7*S*S*T,
                        (Rail+5.)*S,HeaderZ+1.35*(1.-S*S)-1.8*T*T));
                }
                Cabin.Skin(Roof,8,15,Felt,true);
                // Front stays are the body-fitted cage mesh, not a second set of tubes.
                // Net is deliberately placed on the window side, not across the spectator camera.
                const FVector A0(H.X-22.,A.Sign*(Rail+1.),H.Z+15.);
                const FVector A1(H.X-22.,A.Sign*(Rail+1.),H.Z+30.);
                const FVector Tip(W.X+22.,A.Sign*(Rail+5.),W.Z+4.);
                const FColor BeltWeb(37,38,41,249);
                auto Web=[&](FVector X,FVector Y,double Width,FColor Color)
                {
                    const FVector Along=(Y-X).GetSafeNormal();
                    Cabin.Box((X+Y)*.5,FVector(FVector::Dist(X,Y)*.5,.14,Width*.5),Color,
                        FRotationMatrix::MakeFromXY(Along,FVector::RightVector).ToQuat());
                };
                for(int32 Row=0;Row<4;++Row)
                {
                    const FVector L=FMath::Lerp(A0,A1,Row/3.);
                    Web(L,Tip,Row==0 || Row==3 ? 1.24 : .9,BeltWeb);
                }
                for(double T : {.18,.35,.52,.69,.86})
                    Web(FMath::Lerp(A0,Tip,T),FMath::Lerp(A1,Tip,T),1.05,BeltWeb);
                const FVector NetAnchor=Tip+FVector(7.6,0,-2.10);
                Web(Tip,NetAnchor,1.16,BeltWeb);
                const FQuat Pull=FRotationMatrix::MakeFromXY(Tip-NetAnchor,FVector::RightVector).ToQuat();
                Cabin.Enclosure(NetAnchor,FVector(1.44,.53,.97),.39,.20,DarkMetal,Pull);
                Cabin.Tube(NetAnchor+FVector(0,-.73,0),NetAnchor+FVector(0,.73,0),.34,.34,Metal,12);
                Web(Tip+FVector(1.,0,-.5),Tip+FVector(-1.,0,-5.),1.53,Strap);
                for(double Z : {2.,5.})
                {
                    const FVector Anchor=A1+FVector(-4.,0,-Z);
                    Web(A1-FVector(0,0,Z),Anchor,1.13,BeltWeb);
                    Cabin.Enclosure(Anchor,FVector(1.18,.43,.77),.29,.18,DarkMetal);
                }
            }
        }
        const FVector Bottle(H.X-12.,-A.Sign*(DoorSide-8.),FloorZ+5.35);
        for(double Long : {-4.8,5.5})
            Cabin.Enclosure(Bottle+FVector(Long,0,-3.85),FVector(1.8,5.0,1.5),.66,.49,DarkMetal);
        Cabin.Tube(Bottle-FVector(9.5,0,0),Bottle+FVector(9.5,0,0),3.9,3.9,Strap,12);
        Cabin.Tube(Bottle+FVector(9.0,0,0),Bottle+FVector(11.1,0,0),2.2,1.7,Metal);
        Cabin.Tube(Bottle-FVector(5.9,0,0),Bottle-FVector(3.8,0,0),4.08,4.08,Coating);
        Cabin.Tube(Bottle+FVector(5.1,0,0),Bottle+FVector(7.2,0,0),4.08,4.08,Coating);

        // The pedal/boot match uses only recorded controls. No simulation writes.
        // Fixed thighs and the initial calf point are shared with the planted heel plate.
        for(int32 Side=0;Side<2;++Side)
        {
            const double S=Side==0 ? -1. : 1.;
            const FVector Hip=H+FVector(1,S*7,0), Knee=KneeFor(H,S), Foot=FootFor(H,S);
            Cabin.Tube(Hip,Knee,6.,5.,Cloth);
            Cabin.Oval(Knee,FVector(5.2,5.2,5.2),Cloth);
            A.PedalPivot[Side]=Foot+FVector(9.6,0,-4.1);
            FShape Calf,Boot,Pedal;
            Calf.Tube(FVector(-.06,0,0),FVector(1.05,0,0),4.95,3.15,Cloth);
            Boot.Oval(FVector(2,0,-1),FVector(6.0,3.45,3.2),Rubber);
            Boot.Enclosure(FVector(3.1,0,-2.45),FVector(4.65,3.13,.66),1.,.23,SeatShell);
            const double PadWidth=Side==0 ? (bCrest?3.35:3.05) : (bFlare?1.82:2.34);
            const double HalfTall=Side==0 ? 3.35 : 4.17;
            Pedal.Tube(FVector(.28,0,-1),FVector(.45,0,7.4),.61,.52,DarkMetal);
            Pedal.Enclosure(FVector(0,0,5.4),FVector(HalfTall,PadWidth,.65),
                .61,.31,bRidge?Coating:Metal,FQuat(FVector::RightVector,-PI*.5));
            for(int32 J=0;J<4;++J)
            for(double Y : {-1.,0.,1.})
            {
                const FVector P(-.68,Y*(PadWidth-.66),3.0+J*1.54);
                Pedal.Tube(P,P-FVector(.18,0,0),.29,.26,Rubber,8);
            }
            // The two meshes rotate around the same pivot. A separating plane
            // in pivot-local X remains separating at every pedal angle.
            double ToeForward=-1000., PadRearward=1000.;
            for(const FVector& Vertex : Boot.P) ToeForward=FMath::Max(ToeForward,Vertex.X-9.6);
            for(const FVector& Vertex : Pedal.P) PadRearward=FMath::Min(PadRearward,Vertex.X);
            MinBootPedalGap=FMath::Min(MinBootPedalGap,PadRearward-ToeForward);
            double ShoeFloorGap=1000.;
            for(int32 Step=0;Step<=24;++Step)
            {
                const auto Press=FQuat(FVector::RightVector,FMath::DegreesToRadians(Step*(Side==0?15.:23.)/24.));
                for(const FVector& Vertex : Boot.P)
                {
                    const auto P=Press.RotateVector(Vertex+FVector(-9.6,0,4.1))+A.PedalPivot[Side];
                    ShoeFloorGap=FMath::Min(ShoeFloorGap,P.Z-(FloorZ+4.80));
                }
            }
            MinShoeHeelGap=FMath::Min(MinShoeHeelGap,ShoeFloorGap);
            A.Calf[Side]=Calf.Create(Seat,Mat); A.Boot[Side]=Boot.Create(Seat,Mat);
            A.Pedal[Side]=Pedal.Create(Seat,Mat);
            Cabin.Tube(A.PedalPivot[Side]-FVector(0,1.2,0),A.PedalPivot[Side]+FVector(0,1.2,0),.75,.75,Metal);
        }

        FShape Driver;
        Driver.Oval(FVector(-1,0,9.9),FVector(8.4,13,15.3),Cloth,Pitch);
        Driver.Oval(FVector(-4.0,0,17.5),FVector(7,14.5,8.0),Cloth,Pitch);
        Driver.Oval(FVector(-3.0,0,23.6),FVector(6.4,9.0,3.0),Rubber);
        Driver.Tube(FVector(-3.1,0,23),FVector(-3.1,0,30.4),4.7,4.4,Black);
        Driver.Oval(FVector(6.3,0,9.4),FVector(2.1,8.2,8.5),Seam,Pitch);
        for(double S : {-1.,1.})
        {
            Driver.Oval(FVector(-4.2,S*12.6,18.4),FVector(5.3,4.0,5.0),Cloth);
            Driver.Box(FVector(5.2,S*7.9,15.7),FVector(0.9,1.9,7.6),Strap,FQuat(FVector::ForwardVector,S*0.16)*Pitch);
            Driver.Box(FVector(6.7,S*5.9,6.2),FVector(0.85,1.7,4.8),Strap,FQuat(FVector::ForwardVector,S*0.35)*Pitch);
            Driver.Box(FVector(6.85,S*7.8,16),FVector(.49,1.6,1.02),Metal,Pitch);
            Driver.Box(FVector(7.1,S*4.4,3.5),FVector(.58,3.8,1.60),Strap,FQuat(FVector::ForwardVector,S*0.12));
        }
        Driver.Box(FVector(8.2,0,4.6),FVector(1.45,2.3,2.0),Metal);
        Driver.Box(FVector(9.8,0,4.6),FVector(.42,1.0,.9),Strap);

        FShape Head;
        // Helmet in the car's own paint (immersion idea 6): shell = livery body, chin bar = accent.
        // The vertex alpha keeps the old helmet table's value. -SimAppNoRoster keeps the old 6 colours.
        const FColor OldShell=Livery[Car%UE_ARRAY_COUNT(Livery)];
        const RaceRoster::FLivery& Paint=RaceRoster::LiveryOf(Car);
        const bool bPaint=RaceRoster::Enabled();
        const FColor Shell=bPaint ? FColor(Paint.Body.R,Paint.Body.G,Paint.Body.B,OldShell.A) : OldShell;
        const FColor Chin=bPaint ? FColor(Paint.Accent.R,Paint.Accent.G,Paint.Accent.B,OldShell.A) : OldShell;
        Head.Oval(FVector::ZeroVector,FVector(11.4,9.7,11.6),Shell,FQuat::Identity,24,40);
        // Tucked neck roll, lower skirt and a two-stage brow seal. All
        // helmet fittings stay inside the existing swept head envelope.
        Head.Oval(FVector(0.,0.,-.04),FVector(11.51,9.79,11.66),Rubber,FQuat::Identity,4,36,-PI,PI,2.26,2.43);
        Head.Oval(FVector(.11,0.,.08),FVector(11.54,9.82,11.72),GloveTop,FQuat::Identity,2,36,-PI,PI,.75,.79);
        Head.Oval(FVector(.11,0.,.08),FVector(11.54,9.82,11.72),Carbon,FQuat::Identity,2,36,-PI,PI,.79,.85);
        // Rounded full-face visor and separate tucked chin bar, both follow the head.
        Head.Oval(FVector(0.28,0,0.14),FVector(11.63,9.81,11.74),Visor,FQuat::Identity,6,16,-1.08,1.08,1.05,1.80);
        Head.Oval(FVector(0.25,0,0.12),FVector(11.78,9.90,11.81),Black,FQuat::Identity,2,16,-1.11,1.11,1.00,1.065);
        Head.Oval(FVector(6.6,0,-5.25),FVector(4.10,7.6,3.60),Chin,FQuat::Identity,7,14);
        Head.Enclosure(FVector(10.38,0,-5.1),FVector(.45,3.25,.94),.38,.21,Carbon);
        for(double Z:{-5.48,-4.88})
            Head.Enclosure(FVector(10.81,0.,Z),FVector(.22,2.78,.13),.16,.085,Black);
        for(double S : {-1.,1.})
        {
            Head.Oval(FVector(4.7,S*8.55,1.1),FVector(2.1,1.2,2.1),Black);
            Head.Oval(FVector(4.7,S*9.58,1.1),FVector(1.49,.50,1.49),Coating);
            Head.Tube(FVector(4.7,S*9.95,1.1),FVector(4.7,S*10.19,1.1),.78,.74,Metal,16);
            Head.Tube(FVector(4.7,S*10.12,1.1),FVector(4.7,S*10.24,1.1),.32,.32,Black,6);
            Head.Tube(FVector(-2.,S*9.17,-3.),FVector(-2.,S*9.71,-3.),.97,.77,Steel,16);
            Head.Tube(FVector(-2.,S*9.63,-3.),FVector(-2.,S*9.88,-3.),.52,.52,Coating,12);
        }

        FShape Rim;
        auto YZ=[&](double Y,double Z){return FVector(0.32*Z,Y,Z);};
        // The 992, M4 and EVO2 have open-top wheels. Keep the grip line
        // and the paddle hinge frame, but shape the lower return per family.
        if(bIon || bRidge || bPorsche)
        {
            TArray<FVector> Path;
            constexpr int32 Spans=40, Sides=14;
            for(int32 I=0;I<=Spans;++I)
            {
                const double Start=bPorsche?.88:.945;
                const double Angle=FMath::Lerp(Start,2.*PI-Start,double(I)/Spans);
                const double Y=FMath::Sin(Angle),Z=FMath::Cos(Angle);
                const double Power=bRidge?.56:bPorsche?.48:.74;
                Path.Add(YZ(12.28*FMath::Sign(Y)*FMath::Pow(FMath::Abs(Y),Power),
                    (bPorsche?8.52:8.76)*FMath::Sign(Z)*FMath::Pow(FMath::Abs(Z),Power)));
            }
            TArray<FVector> Hoop;
            for(int32 I=0;I<=Spans;++I)
            {
                const FVector Along=(Path[FMath::Min(I+1,Spans)]-Path[FMath::Max(I-1,0)]).GetSafeNormal();
                const FVector Across=FVector::CrossProduct(ColumnAxis,Along).GetSafeNormal();
                const double Wrap=FMath::SmoothStep(7.,11.5,FMath::Abs(Path[I].Y));
                for(int32 J=0;J<=Sides;++J)
                {
                    const double T0=2.*PI*J/Sides;
                    Hoop.Add(Path[I]+Across*FMath::Sin(T0)*(1.12+.27*Wrap)
                        +ColumnAxis*FMath::Cos(T0)*(1.26+.30*Wrap));
                }
            }
            Rim.Skin(Hoop,Spans+1,Sides+1,bIon?Glove:Rubber);
            for(double S:{-1.,1.})
            {
                const FVector Tip=Path[S<0.?Spans:0];
                Rim.Oval(Tip,FVector(1.36,1.22,1.10),bIon?Glove:Rubber);
                Rim.Tube(Tip,YZ(S*8.45,bPorsche?5.48:4.47),1.30,1.16,Carbon,12);
                if(bPorsche) Rim.Tube(YZ(S*10.47,-6.78),FVector(-1.89,S*6.22,-4.25),1.21,1.16,Carbon,14);
                if(bRidge) Rim.Tube(YZ(S*11.48,-4.75),FVector(-1.90,S*7.9,-3.12),1.07,1.16,Carbon,14);
            }
        }
        if(bCrest)
        {
            for(double Side:{-1.,1.})
            {
                // Open sculpted rim, straight through both finger zones.
                // The cross sections run from thumb recess to palm stop.
                TArray<FVector> Grip;
                for(double Z:{-6.1,-5.6,-4.8,-3.6,-2.,0.,1.7,3.4,4.65,5.22,5.57})
                {
                    const double End=FMath::Pow(FMath::Abs(Z+.25)/5.87,4.);
                    const double Radius=(bMesa?1.50:1.35)+.31*FMath::Square(Z/5.9)-.57*End;
                    for(int32 K=0;K<=16;++K)
                    {
                        const double Theta=K*PI/8.;
                        Grip.Add(YZ(Side*(12.18-1.55*End),Z)
                            +FVector(Radius*1.17*FMath::Cos(Theta),Radius*FMath::Sin(Theta),0.));
                    }
                }
                Rim.Skin(Grip,11,17,Rubber);
                const FVector Thumb=YZ(Side*10.9,5.22);
                Rim.Tube(Thumb,Thumb+FVector(-.63,0,.82),.99,.79,
                    Side>0?FColor(42,96,177,151):FColor(193,158,59,148),18);
                Rim.Oval(YZ(Side*10.9,-5.78),FVector(1.28,1.17,.79),Rubber);
            }
        }
        // A formed face with family-specific shoulders and centre waist.
        const double FaceY[]={-10.5,-8.55,-6.35,-3.6,0.,3.6,6.35,8.55,10.5};
        const double CrestTop[]={5.0,4.6,3.7,2.6,2.55,2.6,3.7,4.6,5.0};
        const double CrestLow[]={-4.5,-4.85,-3.3,-2.6,-2.5,-2.6,-3.3,-4.85,-4.5};
        const double FlareTop[]={5.95,6.1,4.55,3.8,3.65,3.8,4.55,6.1,5.95};
        const double FlareLow[]={-.5,-1.8,-5.2,-6.6,-6.9,-6.6,-5.2,-1.8,-.5};
        const double RidgeTop[]={5.2,5.95,3.7,2.5,2.4,2.5,3.7,5.95,5.2};
        const double RidgeLow[]={-2.15,-2.9,-4.0,-5.6,-6.5,-5.6,-4.0,-2.9,-2.15};
        const double IonTop[]={4.45,5.36,3.65,1.87,1.88,1.87,3.65,5.36,4.45};
        const double IonLow[]={-.89,-1.26,-1.72,-3.45,-6.83,-3.45,-1.72,-1.26,-.89};
        const double PonyTop[]={4.86,4.59,3.21,2.67,2.47,2.67,3.21,4.59,4.86};
        const double PonyLow[]={-2.43,-3.23,-2.95,-3.28,-4.16,-3.28,-2.95,-3.23,-2.43};
        const double* T=bMesa?PonyTop:bIon?IonTop:bFlare?FlareTop:bRidge?RidgeTop:CrestTop;
        const double* Bottom=bMesa?PonyLow:bIon?IonLow:bFlare?FlareLow:bRidge?RidgeLow:CrestLow;
        TArray<FVector> FrontFace,BackFace;
        for(int32 J=0;J<9;++J)
        for(double Z:{Bottom[J],T[J]})
        {
            const double X=-2.26+.075*Z;
            FrontFace.Add(FVector(X,FaceY[J],Z));
            BackFace.Add(FVector(X+.60,FaceY[J],Z));
        }
        Rim.Skin(FrontFace,9,2,bRidge?Coating:Carbon,true);
        Rim.Skin(BackFace,9,2,DarkMetal);
        for(int32 J=0;J<9;++J)
        for(int32 Edge:{0,1})
        {
            const int32 I=J*2+Edge, Next=J<8?I+2:(Edge==0?I+1:I-1);
            const FVector EdgeStart=FrontFace[I]+FVector(.22,0,0), EdgeEnd=FrontFace[Next]+FVector(.22,0,0);
            Rim.Tube(EdgeStart,EdgeEnd,.31,.31,bIon?FColor(208,195,39,202):Carbon,8);
        }
        // The closed rims meet the hub through two separate spokes.
        if(bCrest)
        {
            for(double S:{-1.,1.})
            {
                Rim.Tube(FVector(-.15,S*8.0,-2.8),YZ(S*10.9,-5.2),1.4,1.32,Carbon,12);
                Rim.Tube(FVector(-.15,S*8.4,1.7),YZ(S*10.9,4.8),1.4,1.54,Carbon,12);
                Rim.Tube(YZ(S*10.9,4.8),YZ(S*10.85,5.7),1.31,1.24,Rubber,12);
            }
        }
        Rim.Tube(-ColumnAxis*1.47,ColumnAxis*2.,bIon?2.25:3.11,bIon?2.25:3.11,Coating,20);
        if(!bIon)
        {
            Rim.Tube(FVector(-2.22,0,0),FVector(-2.77,0,0),bCrest?2.12:1.48,bCrest?2.03:1.38,DarkMetal,22);
            Rim.Tube(FVector(-2.77,0,0),FVector(-2.93,0,0),bCrest?1.83:1.12,bCrest?1.83:1.12,Coating,20,2);
        }
        for(double S : {-1.,1.})
        {
            // Hinge belongs to the wheel; blade and its markings are a separate moving part.
            const int32 Side=S>0 ? 1 : 0;
            const FVector Pivot=PaddleHinge(Side);
            Rim.Tube(Pivot-FVector(0,0,1.30),Pivot+FVector(0,0,1.30),.62,.62,Metal,12);
            FShape Blade;
            Blade.Enclosure(FVector(3.24,S*8.80,2.21)-Pivot,FVector(.49,2.45,3.25),.56,.23,DarkMetal,
                FQuat(FVector::ForwardVector,-S*.23));
            Blade.Tube(FVector(0,0,0),FVector(0,S*2.4,-.35),.55,.62,Metal,12);
            Blade.Box(FVector(2.68,S*8.77,3.92)-Pivot,FVector(.085,.90,.22),Steel);
            if(S>0) Blade.Box(FVector(2.68,S*8.77,3.92)-Pivot,FVector(.088,.22,.85),Steel);
            A.Paddles[Side]=Blade.Create(Seat,Mat);
            const FColor Colors[]={Strap,FColor(62,142,192,176),FColor(222,182,65,174),FColor(98,182,118,175)};
            if(bRidge || bIon)
            {
                // The BMW wheel has six switches per shoulder and three
                // large rotary controls. The Italian wheel has two wings of
                // four, yellow surrounds, twin lower switches and three dials.
                const FColor Yellow(227,202,42,202),Blue(48,142,216,182),Green(117,188,47,201);
                auto Dial=[&](double Y,double Z,double R,FColor Line)
                {
                    const FVector At(-2.26+.075*Z,Y,Z);
                    Rim.Tube(At+FVector(.1,0,0),At-FVector(.23,0,0),R,R,Line,22);
                    for(int32 I=-4;I<=4;++I)
                    {
                        const FQuat Orientation(FVector::ForwardVector,I*.58);
                        const FVector Marker=At+Orientation.RotateVector(FVector(-.254,0,R*.907));
                        Rim.Box(Marker,FVector(.035,.043,.081),I==0?Stitch:Black,Orientation);
                    }
                    Rim.Tube(At-FVector(.21,0,0),At-FVector(.87,0,0),R*.83,R*.78,Rubber,20,2);
                    const FQuat Rot(FVector::ForwardVector,.46*FMath::Sign(Y));
                    Rim.Enclosure(At-FVector(1.,0,0),FVector(.25,.32,R*.66),.18,.11,Coating,Rot);
                    Rim.Box(At-FVector(1.24,0,0)+Rot.RotateVector(FVector(0,0,R*.41)),
                        FVector(.041,.10,R*.24),Line,Rot);
                };
                auto Button=[&](double Y,double Z,FColor Dye)
                {
                    const FVector At(-2.26+.075*Z,S*Y,Z);
                    Rim.Tube(At+FVector(.12,0,0),At-FVector(.31,0,0),.70,.67,bIon?Yellow:Dye,12);
                    Rim.Tube(At-FVector(.28,0,0),At-FVector(.54,0,0),.53,.47,Black,12,2);
                    Rim.Box(At-FVector(.55,0,0),FVector(.044,.22,.072),Dye);
                };
                if(bRidge)
                {
                    Button(9.44,4.39,Blue); Button(7.94,3.72,Blue);
                    Button(6.43,3.05,Yellow); Button(6.59,1.44,Yellow);
                    Button(6.77,-.17,Strap); Button(6.98,-1.75,Strap);
                    Dial(S*3.22,.71,1.55,S<0.?Strap:Blue);
                    if(S>0.) Dial(0.,-3.90,1.51,Green);
                }
                else
                {
                    Button(7.18,3.26,Yellow); Button(7.55,1.78,S<0.?Green:Strap);
                    Button(7.85,.24,Yellow); Button(9.48,.09,S<0.?Yellow:Blue);
                    Button(1.01,-4.43,FColor(222,125,35,190));
                    Dial(S*3.88,-1.39,1.23,S<0.?Green:FColor(231,145,29,194));
                    if(S>0.) Dial(0.,-.20,1.34,Yellow);
                }
                continue;
            }
            if(bPorsche)
            {
                const FColor Blue(62,126,215,175), Violet(177,108,204,184), Green(65,164,117,179);
                const FColor ButtonsLeft[]={Blue,Green,Coating,Strap,Colors[2],Violet};
                const FColor ButtonsRight[]={Strap,Blue,Coating,Colors[2],Blue,Violet};
                const FVector2D Keys[]={{9.49,4.86},{7.96,4.41},{6.48,3.85},
                    {6.28,1.47},{6.28,-.11},{6.31,-1.69}};
                for(int32 B=0;B<UE_ARRAY_COUNT(Keys);++B)
                {
                    const FVector At(-2.26+.075*Keys[B].Y,S*Keys[B].X,Keys[B].Y);
                    Rim.Tube(At+FVector(.11,0,0),At-FVector(.42,0,0),.72,.68,Black,16);
                    Rim.Tube(At-FVector(.40,0,0),At-FVector(.64,0,0),.54,.48,
                        S<0?ButtonsLeft[B]:ButtonsRight[B],16,2);
                }
                for(int32 Row=0;Row<2;++Row)
                {
                    const FVector P(-2.26+.075*(Row?-2.69:1.75),S*(Row?3.35:3.61),Row?-2.69:1.75);
                    const FColor Ink=Row?(S>0?Blue:Colors[2]):(S>0?Green:Strap);
                    Rim.Tube(P+FVector(.05,0,0),P-FVector(.34,0,0),1.59,1.52,Ink,24);
                    Rim.Tube(P-FVector(.31,0,0),P-FVector(.96,0,0),1.25,1.15,Rubber,20,2);
                    const FQuat Tilt(FVector::ForwardVector,(Row?-.57:.26)*S);
                    Rim.Enclosure(P-FVector(1.07,0,0),FVector(.33,.26,1.14),.20,.09,Coating,Tilt);
                    Rim.Box(P-FVector(1.41,0,0)+Tilt.RotateVector(FVector(0,0,.80)),FVector(.044,.08,.22),Stitch,Tilt);
                }
                continue;
            }
            // The front-engine GT3s use individual, collared push switches.
            for(int32 B=0;B<3;++B)
            {
                const FVector At(-2.22,S*(4.84+B*1.48),1.48-B*1.42);
                Rim.Tube(At+FVector(.34,0,0),At,.60,.60,bMesa?Colors[2]:Black,16);
                Rim.Tube(At,At-FVector(.34,0,0),.47,.44,bMesa?Black:Colors[B],16,2);
            }
            const FVector KnobAt(-2.38,S*4.45,-1.67);
            Rim.Tube(KnobAt+FVector(.18,0,0),KnobAt-FVector(.24,0,0),1.18,1.18,bMesa?Colors[2]:Metal,20);
            Rim.Tube(KnobAt-FVector(.21,0,0),KnobAt-FVector(.96,0,0),.82,.74,Rubber,16,2);
            Rim.Box(KnobAt-FVector(1.,0,0),FVector(.07,.53,.11),Steel);
        }

        // Turning around X does not change the rim's longitudinal envelope.
        double RimForward=-1000.;
        for(const FVector& Vertex:Rim.P) RimForward=FMath::Max(RimForward,Vertex.X);
        double DashRearward=1000.;
        for(const FVector& Vertex:Fairing) DashRearward=FMath::Min(DashRearward,Vertex.X);
        MinRimDashGap=FMath::Min(MinRimDashGap,DashRearward-W.X-RimForward);
        // The forward interior only. Under-floor components and intentional
        // cage/door brackets are outside this dashboard clearance invariant.
        for(FVector& V:Cabin.P)
            if(V.X>=W.X+8. && V.Z>W.Z-13.) Envelope.Fit(V,2.4);
        A.Static=Cabin.Create(Seat,Mat); A.Torso=Driver.Create(Seat,Mat);
        A.Head=Head.Create(Seat,Mat); A.Rim=Rim.Create(Seat,Mat);
        for(int32 Side=0;Side<2;++Side)
        {
            FShape Upper,Lower,Hand,Fingers;
            const double S=Side ? 1. : -1.;
            const FColor Accent(Shell.R,Shell.G,Shell.B,240);
            SuitSleeve(Upper,true,S,Accent);
            SuitSleeve(Lower,false,S,Accent);
            Hand.Oval(FVector(-.15,0.,.10),FVector(3.24,2.30,3.71),Glove,FQuat::Identity,10,18);
            Hand.Oval(FVector(-1.79,0.,.33),FVector(1.63,2.11,2.93),GloveTop,FQuat::Identity,10,16);
            // Fitted back-of-hand pad above the bending fingers.
            Hand.Oval(FVector(-2.21,S*.13,.32),FVector(1.34,1.98,2.48),Glove,FQuat::Identity,10,16);
            for(double Offset:{-.65,.05,.75})
                Hand.Tube(FVector(-3.36,S*.55,Offset+.64),FVector(-3.55,-S*.36,Offset+.19),.105,.105,Accent,8);
            for(int32 F=0;F<4;++F)
            {
                auto& Target=F<2 ? Hand : Fingers;
                const FVector Knuckle=F<2 ? FVector::ZeroVector : FVector(-.25,S*.70,.50);
                Target.Oval(FVector(.7,S*.9,F*1.32-2.05)-Knuckle,
                    FVector(2.4,1.15,.72),Glove,FQuat::Identity,5,12);
            }
            Hand.Oval(FVector(-.85,-S*1.75,1.67),FVector(1.9,.91,1.41),Glove);
            A.Upper[Side]=Upper.Create(Seat,Mat); A.Lower[Side]=Lower.Create(Seat,Mat); A.Glove[Side]=Hand.Create(Seat,Mat);
            A.Fingers[Side]=Fingers.Create(Seat,Mat);
        }

        Seat->SetVisibility(false,false); Wheel->SetVisibility(false,false);
        Display->SetVisibility(false,false); if(Harness) {Harness->SetVisibility(false,false);}
        if(TubDash) {TubDash->SetVisibility(false,false);}
        if(Liner) {Liner->SetVisibility(false,false);} // belt-height placeholder, not a floor
        ++Bound; if(bTrim) ++TrimBound;
    }
}

FVector FGT3Cockpit::PassengerMotion(const FSimRecording& R,double Seconds,int32 Car,FRotator& Angle) const
{
    Angle=FRotator::ZeroRotator;
    if(!Seats.IsValidIndex(Car) || R.NumPublished()<24) return FVector::ZeroVector;
    const double Tick=Seconds*SimFrameHz;
    const int64 Last=FMath::Min<int64>(FMath::FloorToInt64(Tick),R.NumPublished()-1);
    if(Last<24 || Car>=int32(R.Get(Last).CarCount)) return FVector::ZeroVector;
    const auto Sample=[&](int64 I,int64 Step)
    {
        const auto P=[&](int64 K){return SimCoords::ToUeLocation(R.Get(K).Body[Car].position);};
        if(I<Step*2) return FVector::ZeroVector;
        return (P(I)-2.*P(I-Step)+P(I-Step*2))*(double(SimFrameHz*SimFrameHz)/(100.*Step*Step));
    };
    const FQuat Basis=SimCoords::ToUeRotation(R.Get(Last).Body[Car].orientation);
    const auto At=[&](int64 Frame)
    {
        FVector Sum=FVector::ZeroVector;
        double Weight=0.;
        // Finite damped spring impulse response with slight rebound. Only
        // past recorded ticks are used, so pause and seek reproduce the pose.
        for(int32 I=0;I<10;++I)
        {
            const double T=(I+.5)*.046;
            const double W=FMath::Exp(-12.*T)*FMath::Sin(14.*T);
            Sum+=Basis.UnrotateVector(Sample(Frame-I*3,6))*W;
            Weight+=W;
        }
        return Sum/FMath::Max(.05,Weight);
    };
    const double Frac=FMath::Clamp(Tick-double(Last),0.,1.);
    const int64 Next=FMath::Min<int64>(Last+1,R.NumPublished()-1);
    const FVector G=FMath::Lerp(At(Last),At(Next),Frac);
    const FVector Quick=Basis.UnrotateVector(FMath::Lerp(Sample(Last,3),Sample(Next,3),Frac));
    // A short vertical kick is sourced only from the sharp part of the
    // recorded chassis acceleration (kerb/contact/track transition).
    const double Kick=FMath::Clamp(Quick.Z-G.Z,-10.,10.);
    Angle=FRotator(FMath::Clamp(.068*G.X-.027*Kick,-1.18,1.18),
        FMath::Clamp(-.040*G.Y,-.82,.82),FMath::Clamp(-.097*G.Y,-1.55,1.55));
    return FVector(FMath::Clamp(-.18*G.X,-2.2,2.2),FMath::Clamp(-.16*G.Y,-2.35,2.35),
        FMath::Clamp(-.036*G.Z-.042*Kick,-.82,.82));
}

double FGT3Cockpit::DriverGaze(const FSimRecording& R,int64 Frame,int32 Car,double Degrees,bool& bMirrorCheck) const
{
    bMirrorCheck=false;
    if(!Track) return Degrees*.19;
    const auto& F=R.Get(Frame);
    const auto& Own=F.Status[Car];
    if(Own.pit_phase!=SIM_PIT_RACING || Own.speed_mps<5.) return Degrees*.13;
    const FVector Pos=SimCoords::ToUeLocation(F.Body[Car].position);
    const FQuat Basis=SimCoords::ToUeRotation(F.Body[Car].orientation);
    const FVector Ahead=Basis.UnrotateVector(Track->ToUe(Own.s+FMath::Clamp(Own.speed_mps*.84,12.,37.),Own.t*.48)-Pos);
    double Yaw=FMath::Clamp(.70*FMath::RadiansToDegrees(FMath::Atan2(Ahead.Y,FMath::Max(100.,Ahead.X))),-16.,16.);
    if(FMath::Abs(Yaw)>10. || F.Pedals[Car].brake>.48 || Own.speed_mps<13.) return Yaw;
    auto Quarter=[](const FSimFrame& S,int32 Self,int32 Other)
    {
        const FVector Ref=SimCoords::ToUeLocation(S.Body[Self].position);
        return SimCoords::ToUeRotation(S.Body[Self].orientation).UnrotateVector(
            SimCoords::ToUeLocation(S.Body[Other].position)-Ref);
    };
    double Best=2300.;
    int32 OtherCar=INDEX_NONE;
    FVector Threat=FVector::ZeroVector;
    for(int32 Other=0;Other<int32(F.CarCount);++Other)
    {
        if(Other==Car || F.Status[Other].run_state!=SIM_RUN_RUNNING || F.Status[Other].pit_phase!=SIM_PIT_RACING ||
            F.Status[Other].speed_mps<Own.speed_mps-1.2 ||
            FMath::Abs(Track->Delta(Own.s,F.Status[Other].s))>25.) continue;
        const FVector V=Quarter(F,Car,Other);
        if(V.X< -210. && V.X> -Best && FMath::Abs(V.Y)>95. && FMath::Abs(V.Y)<520.)
        {Best=-V.X; OtherCar=Other; Threat=V;}
    }
    if(OtherCar==INDEX_NONE) return Yaw;
    // Only the onset of a new/closing rear-quarter presence triggers a
    // glance. An unchanged neighbour yields neutral gaze after ~0.6 s.
    for(int32 Age=3;Age<=39 && Frame>=Age;Age+=3)
    {
        const FVector Past=Quarter(R.Get(Frame-Age),Car,OtherCar);
        if(Past.X< -2310. || Past.X> -195. || FMath::Abs(Past.Y)<88. || FMath::Abs(Past.Y)>535. || Past.Y*Threat.Y<0.)
        {
            const double T=double(Age)/SimFrameHz;
            const double Blend=FMath::SmoothStep(0.,.11,T)*(1.-FMath::SmoothStep(.40,.66,T));
            bMirrorCheck=Blend>.1;
            return FMath::Lerp(Yaw,FMath::Sign(Threat.Y)*32.,Blend);
        }
    }
    return Yaw;
}

void FGT3Cockpit::Apply(int32 Car,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha)
{
    if(!Seats.IsValidIndex(Car)) {return;}
    auto& A=Seats[Car];
    if(!A.Rim.IsValid() || (A.LastFrame==Frame && FMath::Abs(A.LastAlpha-Alpha)<1.e-4)) {return;}
    A.LastFrame=int32(Frame); A.LastAlpha=Alpha;
    const auto& Now=Recording.Get(Frame);
    const auto& Then=Recording.Get(Next);
    if(auto* Dash=A.Dash.Get())
    {
        // A discrete value: the selected frame, not an interpolation or speed estimate.
        const int32 Gear=Now.Gear[Car];
        if(Gear!=A.LastGear)
        {
            static const FName GearKey(TEXT("Gear"));
            Dash->SetScalarParameterValue(GearKey,float(Gear));
            A.LastGear=Gear;
            if(Gear>=-1 && Gear<=9) GearMask|=1u<<(Gear+1);
            ++GearUpdates;
        }
        const auto Q=[](double Value,double Max,int32 Steps)
        {
            return FMath::RoundToInt(FMath::Clamp(FMath::IsFinite(Value) ? Value/Max : 0.,0.,1.)*Steps);
        };
        const double EngineRpm=FMath::Lerp(Now.EngineRpm[Car],Then.EngineRpm[Car],Alpha);
        const FIntVector4 Values(
            Q(FMath::Lerp(Now.Status[Car].speed_mps,Then.Status[Car].speed_mps,Alpha)*3.6,399.,399),
            RaceGT3ShiftLamps::Lit(EngineRpm,A.TachLimit),
            Q(FMath::Lerp(Now.Pedals[Car].throttle,Then.Pedals[Car].throttle,Alpha),1.,24),
            Q(FMath::Lerp(Now.Pedals[Car].brake,Then.Pedals[Car].brake,Alpha),1.,24));
        if(FMath::IsFinite(EngineRpm)) A.PeakRpm=FMath::Max(A.PeakRpm,FMath::RoundToInt(EngineRpm));
        PeakRpm=FMath::Max(PeakRpm,A.PeakRpm);
        A.PeakLamps=FMath::Max(A.PeakLamps,Values.Y);
        if(Values!=A.Displayed)
        {
            static const FName SpeedKey(TEXT("Speed")), RpmKey(TEXT("Rpm")), GasKey(TEXT("Gas")), BrakeKey(TEXT("Brake"));
            if(Values.X!=A.Displayed.X) Dash->SetScalarParameterValue(SpeedKey,float(Values.X));
            if(Values.Y!=A.Displayed.Y) Dash->SetScalarParameterValue(RpmKey,float(Values.Y)/RaceGT3ShiftLamps::Count);
            if(Values.Z!=A.Displayed.Z) Dash->SetScalarParameterValue(GasKey,Values.Z/24.f);
            if(Values.W!=A.Displayed.W) Dash->SetScalarParameterValue(BrakeKey,Values.W/24.f);
            A.Displayed=Values;
            ++DashUpdates;
            PeakSpeed=FMath::Max(PeakSpeed,Values.X);

            PeakGas=FMath::Max(PeakGas,Values.Z*100/24);
            PeakBrake=FMath::Max(PeakBrake,Values.W*100/24);
        }
    }
    const double Road=FMath::Lerp(RoadSteer(Now,Car),RoadSteer(Then,Car),Alpha);
    const double Degrees=FMath::Clamp(FMath::RadiansToDegrees(Road)*8.4,-53.,53.);
    const FQuat Turn(ColumnAxis, -FMath::DegreesToRadians(Degrees));
    const FVector G=FMath::Lerp(Acceleration(Recording,Frame,Car),Acceleration(Recording,Next,Car),Alpha);
    const double Fore=RaceCrewMotion::Restraint(-G.X*.23,HeadForeMin,HeadForeMax);
    const double Side=RaceCrewMotion::Restraint(-G.Y*.21,-HeadSideMax,HeadSideMax);
    const double Heave=RaceCrewMotion::Restraint(-G.Z*.06,-HeadHeave,HeadHeave);
    const FVector BodyShift(Fore*.30,Side*.32,Heave*.35);
    const FQuat Lean(FRotator(-Fore*1.5,0.,-Side*1.85));
    const FVector HeadAt(A.Hip.X-3.2+Fore,A.Hip.Y+Side,
                         FMath::Min(A.Hip.Z+HeadStand+Heave,A.HeadLimit));
    // Share the seven overlapping observations between the two interpolants.
    // Work only from the recorded wheel and opponent positions at each sample.
    bool bMirror=false;
    double Cue[8];
    const bool bAdvance=Next==Frame+1 && Alpha>0.;
    for(int32 K=0;K<(bAdvance?8:7);++K)
    {
        const int64 Id=FMath::Max<int64>(0,Frame+K-6);
        bool bCheck=false;
        const double WheelDegrees=FMath::Clamp(FMath::RadiansToDegrees(RoadSteer(Recording.Get(Id),Car))*8.4,-53.,53.);
        Cue[K]=DriverGaze(Recording,Id,Car,WheelDegrees,bCheck);
        if(K==6 || K==7) bMirror|=bCheck;
    }
    const double GazeA=RaceCrewMotion::Gaze([&](int Age){return Cue[6-Age];});
    const double GazeB=bAdvance?RaceCrewMotion::Gaze([&](int Age){return Cue[7-Age];}):GazeA;
    const double Yaw=FMath::Lerp(GazeA,GazeB,Alpha);
    MaxDriverYaw=FMath::Max(MaxDriverYaw,FMath::Abs(Yaw));
    if(bMirror) ++DriverMirrorSamples;
    // Keep the visual horizon steadier than the shoulders. A cornering gaze
    // counteracts outward roll, without rolling into a straight-line mirror check.
    const double CounterLean=FMath::Clamp(-Side*Yaw*.045,0.,1.45);
    const FQuat Look(FRotator(Fore*-1.22,Yaw,-Side*1.55+FMath::Sign(Side)*CounterLean));
    Put(A.Rim.Get(),A.Wheel,Turn);
    Put(A.Torso.Get(),A.Hip+BodyShift,Lean);
    Put(A.Head.Get(),HeadAt,Look);
    const auto Shift=ShiftPose(Recording,Frame,Alpha,Car);
    for(int32 I=0;I<2;++I)
    {
        const double S=I ? 1. : -1.;
        const FVector Grip=A.Wheel+Turn.RotateVector(FVector(.45,S*12.05,1.4));
        const FVector Shoulder=A.Hip+BodyShift+Lean.RotateVector(FVector(-3.0,S*12.7,18.0));
        const FVector Wrist=Grip+Turn.RotateVector(FVector(-2.35,0.,-1.2));
        const FVector Elbow=ElbowFor(Shoulder,Wrist,FVector(-.45,S*.7,-1.));
        Limb(A.Upper[I].Get(),Shoulder,Elbow,ArmSpan);
        Limb(A.Lower[I].Get(),Elbow,Wrist,ArmSpan);
        Put(A.Glove[I].Get(),Grip,Turn);
        const bool bMoving=Shift.Side==I;
        const double Curl=bMoving ? Shift.Curl : 0.;
        const double Pull=bMoving ? Shift.Pull : 0.;
        const FVector Pivot=PaddleHinge(I);
        const FQuat PaddleTurn(FVector::UpVector,S*FMath::DegreesToRadians(12.5*Pull));
        Put(A.Paddles[I].Get(),A.Wheel+Turn.RotateVector(Pivot),Turn*PaddleTurn);
        const FVector FingerRoot(-.25,S*(.70-.38*Curl),.50);
        const FQuat FingerCurl(FVector::UpVector,-S*FMath::DegreesToRadians(61.*Curl));
        Put(A.Fingers[I].Get(),Grip+Turn.RotateVector(FingerRoot),Turn*FingerCurl);
        if(Pull>.01)
        {
            ++ShiftSamples[I];
            MaxPaddle[I]=FMath::Max(MaxPaddle[I],12.5*Pull);
        }
        if(auto* Part=A.Glove[I].Get())
            MaxGripError=FMath::Max(MaxGripError,(Part->GetRelativeLocation()-Grip).Size());
    }
    for(int32 I=0;I<2;++I)
    {
        const double S=I==0 ? -1. : 1.;
        const double V0=I==0 ? Now.Pedals[Car].brake : Now.Pedals[Car].throttle;
        const double V1=I==0 ? Then.Pedals[Car].brake : Then.Pedals[Car].throttle;
        const double Input=FMath::Clamp(FMath::Lerp(V0,V1,Alpha),0.,1.);
        const double Deflection=Input*(I==0 ? 15. : 23.);
        const FQuat Press(FVector::RightVector,FMath::DegreesToRadians(Deflection));
        const FVector Pivot=A.PedalPivot[I];
        const FVector Foot=Pivot+Press.RotateVector(FVector(-9.6,0,4.1));
        Put(A.Pedal[I].Get(),Pivot,Press);
        Put(A.Boot[I].Get(),Foot,Press);
        Limb(A.Calf[I].Get(),KneeFor(A.Hip,S),Foot);
        MaxPedal[I]=FMath::Max(MaxPedal[I],Deflection);
    }
    ++PoseUpdates;
    MaxSteering=FMath::Max(MaxSteering,FMath::Abs(Degrees));
    MaxHeadFore=FMath::Max(MaxHeadFore,FMath::Abs(Fore));
    MaxHeadSide=FMath::Max(MaxHeadSide,FMath::Abs(Side));
}

FVector FGT3Cockpit::MirrorAnchor(int32 Car) const
{
    return FVector(Seats.IsValidIndex(Car)?(Seats[Car].Wheel.X+35.5)*Seats[Car].CameraX:52.,0.,113.);
}

bool FGT3Cockpit::View(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Rim.IsValid()) {return false;}
    const auto& A=Seats[Car];
    Eye=FVector(A.Hip.X-29.,-A.Sign*31.,FMath::Min(102.5,A.HeadLimit-1.3));
    Target=FVector(A.Wheel.X+12.,A.Sign*17.,A.Wheel.Z+4.0);
    // The director transforms these positions by wheelbase/2.75 too.
    Eye.X*=A.CameraX; Target.X*=A.CameraX;
    return true;
}

bool FGT3Cockpit::InstrumentView(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Dash.IsValid()) {return false;}
    const auto& A=Seats[Car];
    Target=A.Instrument;
    Eye=Target+FVector(-45.,31.,13.5);
    Eye.X*=A.CameraX; Target.X*=A.CameraX;
    return true;
}

bool FGT3Cockpit::ShiftView(int32 Car,FVector& Eye,FVector& Target) const
{
    if(!Seats.IsValidIndex(Car) || !Seats[Car].Rim.IsValid()) return false;
    const FVector Wheel=Seats[Car].Wheel;
    Eye=Wheel+FVector(18.,29.,13.);
    Target=Wheel+FVector(.7,7.5,1.3);
    Eye.X*=Seats[Car].CameraX; Target.X*=Seats[Car].CameraX;
    return true;
}

void FGT3Cockpit::WriteReport(const FString& Path) const
{
    if(Path.IsEmpty()) {return;}
    FString Aux=FString::Printf(TEXT("driver_max_yaw=%.3f\ndriver_mirror_samples=%d\n"),MaxDriverYaw,DriverMirrorSamples);
    for(int32 J=0;J<Seats.Num();++J)
    {
        const auto& S=Seats[J];
        // Test-only: use actual transforms after the director applied the
        // physical wheelbase. Measure all rendered helmet vertices vertically
        // in the canopy frame, not the seat's placeholder bounding box.
        if(S.Cage.IsValid() && S.Static.IsValid() && S.Canopy.IsValid() && S.Seat.IsValid() && S.Head.IsValid())
        {
            const FTransform& Chassis=S.Cage->GetComponentTransform();
            const FTransform& Cell=S.Static->GetComponentTransform();
            const FTransform& Glass=S.Canopy->GetComponentTransform();
            const FTransform& Mount=S.Seat->GetComponentTransform();
            const FTransform& Head=S.Head->GetComponentTransform();
            double Error=0., GlassError=0.;
            for(double Sign:{-1.,1.})
            {
                const FVector Joint(S.StayEnd.X,Sign*S.StayEnd.Y,S.StayEnd.Z);
                const FVector Point=Cell.TransformPosition(Joint);
                Error=FMath::Max(Error,FVector::Distance(Chassis.TransformPosition(Joint),Point));
                GlassError=FMath::Max(GlassError,FVector::Distance(Glass.TransformPosition(Joint),Point));
            }
            const FCabinEnvelope Roof(S.Canopy->GetStaticMesh());
            int32 Vertices=0, Covered=0;
            double Gap=1000.;
            if(const auto* Section=S.Head->GetProcMeshSection(0))
            {
                for(const auto& Vertex:Section->ProcVertexBuffer)
                {
                    ++Vertices;
                    const FVector Local=Glass.InverseTransformPosition(Head.TransformPosition(Vertex.Position));
                    const double Z=Roof.Height(Local.X,Local.Y);
                    if(Z<=-500.) continue;
                    ++Covered;
                    Gap=FMath::Min(Gap,(Z-Local.Z)*Glass.GetScale3D().Z);
                }
            }
            Aux+=FString::Printf(TEXT("cabin_mount car=%d x=%.3f y=%.3f z=%.3f cage_scale=%.6f glass_scale=%.6f seat_scale=%.6f cabin_scale=%.6f cage_delta_cm=%.4f glass_delta_cm=%.4f head_gap_cm=%.4f covered=%d vertices=%d\n"),
                J+1,S.StayEnd.X,S.StayEnd.Y,S.StayEnd.Z,Chassis.GetScale3D().X,Glass.GetScale3D().X,
                Mount.GetScale3D().X,Cell.GetScale3D().X,Error,GlassError,Gap,Covered,Vertices);
        }
        if(S.Rim.IsValid())
            Aux+=FString::Printf(TEXT("%d wheel=%s hip=%s head_roof_fit=%.3f original_gap=%.3f seat_drop_cm=%.3f roof_samples=%d\n"),
                J+1,*S.Wheel.ToString(),*S.Hip.ToString(),S.HeadFitGap,S.OriginalHeadFitGap,S.SeatDrop,S.HeadFitSamples);
        if(S.Dash.IsValid())
            Aux+=FString::Printf(TEXT("instrument car=%d style=%d relative_hub_cm=%s roof_drop_cm=%.3f\n"),
                J+1,S.Style,*(S.Instrument-S.Wheel).ToString(),S.DisplayDrop);
        if(S.Dash.IsValid())
            Aux+=FString::Printf(TEXT("dash_lamps car=%d style=%d limiter_rpm=%.0f first_rpm=%.0f full_rpm=%.0f peak_rpm=%d peak_lamps=%d last_gear=%d\n"),
                J+1,S.Style,S.TachLimit,S.TachLimit*RaceGT3ShiftLamps::LimitFractions[0],
                S.TachLimit*RaceGT3ShiftLamps::LimitFractions[RaceGT3ShiftLamps::Count-1],S.PeakRpm,S.PeakLamps,S.LastGear);
    }
    FFileHelper::SaveStringToFile(FString::Printf(TEXT(
        "cockpits=%d\npose_updates=%d\nsteering_deg=%.3f\nhead_fore_cm=%.3f\nhead_side_cm=%.3f\ngrip_error_cm=%.6f\n"),
        Bound,PoseUpdates,MaxSteering,MaxHeadFore,MaxHeadSide,MaxGripError)
        +FString::Printf(TEXT("dash_cars=%d\ndash_updates=%d\npeak_kmh=%d\npeak_rpm=%d\npeak_throttle=%d\npeak_brake=%d\n"),
            DashBound,DashUpdates,PeakSpeed,PeakRpm,PeakGas,PeakBrake)
        +FString::Printf(TEXT("pedal_brake_deg=%.3f\npedal_throttle_deg=%.3f\n"),MaxPedal[0],MaxPedal[1])
        +FString::Printf(TEXT("gear_displays=%d\ngear_updates=%d\ngear_mask=%u\n"),GearDiscs,GearUpdates,GearMask)
        +FString::Printf(TEXT("trim_cars=%d\nshift_down_samples=%d\nshift_up_samples=%d\nmax_down_deg=%.3f\nmax_up_deg=%.3f\n"),
            TrimBound,ShiftSamples[0],ShiftSamples[1],MaxPaddle[0],MaxPaddle[1])
        +FString::Printf(TEXT("rear_crest=%d\nrear_flare=%d\nrear_ridge=%d\nrear_mesa=%d\nrear_ion=%d\n"),RearBound[0],RearBound[1],RearBound[2],RearBound[3],RearBound[4])
        +FString::Printf(TEXT("tunnel_panel_gap_cm=%.4f\nboot_pedal_gap_cm=%.4f\nboot_heelrest_gap_cm=%.4f\nrim_dash_gap_cm=%.4f\nconsole_dash_gap_cm=%.4f\n"),
            MinConsoleGap,MinBootPedalGap,MinShoeHeelGap,MinRimDashGap,MinConsoleDashGap)
        +FString::Printf(TEXT("stay_feet=%d\ninstrument_front_clearance_cm=%.4f\n"),StayFeet,MinInstrumentSightGap)+Aux,*Path);
}
