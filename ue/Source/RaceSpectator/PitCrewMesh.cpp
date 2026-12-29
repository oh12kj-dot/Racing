#include "PitCrewMesh.h"

#include "GameFramework/Actor.h"
#include "Components/SceneComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Math/RotationMatrix.h"
#include "ProceduralMeshComponent.h"

namespace RacePitCrew
{
namespace
{
    enum EPart { Torso, Pelvis, Head, UpperArm0, Forearm0, Glove0, Thigh0, Shin0, Boot0,
                 UpperArm1, Forearm1, Glove1, Thigh1, Shin1, Boot1, Neck, PartCount };
    enum EMaterial { Suit, DarkCloth, Panel, HelmetShell, Visor, Leather, Trim, MaterialCount };

    struct FSurface
    {
        TArray<FVector> V, N;
        TArray<int32> I;

        void Point(const FVector& P,const FVector& FaceNormal)
        {
            V.Add(P);
            N.Add(FaceNormal.GetSafeNormal());
        }

        void Face(int32 A,int32 B,int32 C)
        {
            const FVector Cross=FVector::CrossProduct(V[B]-V[A],V[C]-V[A]);
            if (Cross.SizeSquared()<1.e-12) { return; }
            if (FVector::DotProduct(Cross,N[A]+N[B]+N[C])>0.) { Swap(B,C); }
            I.Append({A,B,C});
        }

        void Quad(int32 A,int32 B,int32 C,int32 D)
        {
            Face(A,B,C);
            Face(B,D,C);
        }
    };

    using FGeometries = TArray<FSurface,TInlineAllocator<MaterialCount>>;
    struct FRing { double X,YRadius,ZRadius; double Y=0.,Z=0.; };
    void Loft(FSurface& M,std::initializer_list<FRing> Sections,int32 Sides=12)
    {
        const int32 Base=M.V.Num();
        const FRing* Rings=Sections.begin();
        const int32 Count=static_cast<int32>(Sections.size());
        for (int32 R=0;R<Count;++R)
        {
            const FRing& C=Rings[R];
            const FRing& A=Rings[FMath::Max(R-1,0)];
            const FRing& B=Rings[FMath::Min(R+1,Count-1)];
            for (int32 J=0;J<Sides;++J)
            {
                const double Angle=2.*UE_PI*J/Sides;
                const double Cn=FMath::Cos(Angle),Sn=FMath::Sin(Angle);
                const FVector V(C.X,C.Y+C.YRadius*Cn,C.Z+C.ZRadius*Sn);
                const FVector Along(B.X-A.X,B.Y-A.Y+(B.YRadius-A.YRadius)*Cn,
                    B.Z-A.Z+(B.ZRadius-A.ZRadius)*Sn);
                const FVector Across(0.,-C.YRadius*Sn,C.ZRadius*Cn);
                M.Point(V,FVector::CrossProduct(Across,Along));
            }
            if (!R) { continue; }
            for (int32 J=0;J<Sides;++J)
            {
                const int32 K=(J+1)%Sides;
                M.Quad(Base+(R-1)*Sides+J,Base+(R-1)*Sides+K,Base+R*Sides+J,Base+R*Sides+K);
            }
        }
        for (int32 End : {0,Count-1})
        {
            const FVector Normal=End ? FVector::ForwardVector : -FVector::ForwardVector;
            const int32 Center=M.V.Num();
            M.Point(FVector(Rings[End].X,Rings[End].Y,Rings[End].Z),Normal);
            for (int32 J=0;J<Sides;++J)
            {
                // Point appends to this same array. Copy before a possible reallocation.
                const FVector RingVertex=M.V[Base+End*Sides+J];
                M.Point(RingVertex,Normal);
            }
            for (int32 J=0;J<Sides;++J)
                M.Face(Center,Center+1+J,Center+1+(J+1)%Sides);
        }
    }

    // Crown-normal ellipsoid patch. Longitude zero is the front of the visor.
    void Patch(FSurface& M,const FVector& Center,const FVector& R,double W0,double W1,
        double V0,double V1,int32 Columns,int32 Rows)
    {
        const int32 Base=M.V.Num();
        for (int32 J=0;J<=Rows;++J)
        {
            const double V=FMath::Lerp(V0,V1,double(J)/Rows);
            for (int32 I=0;I<=Columns;++I)
            {
                const double W=FMath::Lerp(W0,W1,double(I)/Columns);
                const FVector P(FMath::Cos(V)*FMath::Cos(W),FMath::Cos(V)*FMath::Sin(W),FMath::Sin(V));
                M.Point(Center+P*R,P/R);
                if (J && I)
                {
                    const int32 K=Base+J*(Columns+1)+I;
                    M.Quad(K-Columns-2,K-Columns-1,K-1,K);
                }
            }
        }
    }

    void Ellipse(FSurface& M,const FVector& Center,const FVector& Radius,int32 Sides=12,int32 Rows=8)
    {
        Patch(M,Center,Radius,-UE_PI,UE_PI,-UE_PI*.5,UE_PI*.5,Sides,Rows);
    }

    void CoreShape(FGeometries& G,EPart Part,int32 Side)
    {
        const double Mirror=Side ? -1. : 1.;
        switch(Part)
        {
        case Torso:
            // Upper torso X follows the pelvis-to-shoulder axis. Clothing hangs
            // around the back and tapers at the waist, not a rectangular chest.
            Loft(G[Suit],{{-8,9,8},{2,15.2,10},{18,15.7,10.6},{22,16.5,11.3},{26,15.8,10.3},
                {32,17.2,11.2},{38,17.7,10.9},{49,18.4,11.7},{62,20.2,12.1},
                {67,20.8,12.1},{87,22,11.1},{99,19,8.1},{107,11,5.8},{110,5.7,4.7}},20);
            Loft(G[DarkCloth],{{95,7.4,6.6},{104,7.3,6.2},{112,6.1,5.7},{119,5.2,5.2}},12);
            // A team-colour shoulder yoke, contrast waistband and reflective
            // piping follow the suit loft, including the back seen when kneeling.
            // Use the same azimuth samples as the garment underneath.
            // Mismatched 16/20-sided sections left little holes in the yoke.
            Loft(G[Panel],{{66.1,20.99,12.29},{67,21.03,12.31},{87,22.24,11.36},{95,20.24,9.41}},20);
            Loft(G[Trim],{{63,20.61,12.36},{66,20.98,12.37}},20);
            Loft(G[DarkCloth],{{11,15.77,10.58},{19,16.14,10.91}},20);
            Loft(G[Panel],{{13,15.99,10.80},{15,16.09,10.88}},20);
            // Embroidered ID chevrons on the back of the jacket. Follow
            // the local fall of the shoulder so the stitch lies on the cloth.
            for(int32 I=-1;I<=1;++I)
            {
                const double Y=2.45*I;
                Loft(G[DarkCloth],{{70,.63,.14,Y-1.,12.26-.014*(Y-1.)*(Y-1.)},
                    {77,.71,.14,Y,11.94-.014*Y*Y},{84,.59,.14,Y+1.,11.62-.014*(Y+1.)*(Y+1.)}},8);
            }
            // Local -Z follows the sternum, +Z the back. Reinforced placket
            // down the front; elastic gussets under each arm, not armour.
            Loft(G[DarkCloth],{{21,.49,.59,0,-11.1},{33,.46,.56,0,-11.0},
                {51,.44,.55,0,-11.52},{69,.50,.57,0,-11.93},{94,.46,.62,0,-9.37}},8);
            for(double S:{-1.,1.})
                Loft(G[DarkCloth],{{20,.67,1.29,S*15.51,0.},{39,1.11,3.13,S*16.92,0.},
                    {53,.97,4.81,S*18.32,0.},{65,.77,4.13,S*19.62,0.}},10);
            break;
        case Pelvis:
            Ellipse(G[Suit],{-1,0,1},{10.3,15.8,13.2},18,9);
            for(double S:{-1.,1.})
                Ellipse(G[Suit],{-4.2,S*6.9,-2.4},{8.12,8.86,8.31},12,8);

            break;
        case Neck:
            // Soft fireproof balaclava joins the shoulder collar and helmet.
            // Extra overlap is hidden inside both surfaces as the head turns.
            Loft(G[DarkCloth],{{-15,6.5,6.4},{4,6.8,6.6},{32,6.1,5.9},
                {62,5.45,5.55},{89,5.8,5.7},{105,5.2,5.1}},12);
            break;
        case Head:
            Ellipse(G[HelmetShell],{0,0,0},{11.5,9.55,11.95},28,16);
            // Chin bar returns under the visor, with a recessed air intake.
            Loft(G[HelmetShell],{{-5.1,6.1,3.2,0,-5.35},{-1.2,8.6,5.5,0,-5.8},
                {4.8,8.41,4.9,0,-6.41},{8.81,6.7,4.31,0,-6.66},
                {11.81,4.55,3.15,0,-6.53},{12.71,2.3,2.44,0,-6.25}},16);
            Loft(G[DarkCloth],{{11.23,4.5,1.4,0,-6.06},{12.88,2.35,1.11,0,-5.89}},14);
            for(double H:{-6.42,-5.67})
                Ellipse(G[Panel],{12.89,0.,H},{.13,2.12,.12},10,5);
            // Helmet ID band and ear protection read at the approach camera.
            Patch(G[Panel],{0,0,0},{11.68,9.71,12.11},-UE_PI,UE_PI,.49,.72,20,3);
            Patch(G[Trim],{0,0,0},{11.7,9.73,12.13},-UE_PI,UE_PI,.72,.79,20,2);
            // Curved smoked visor, black gasket and a fine brow highlight.
            Patch(G[DarkCloth],{0,0,0},{11.84,9.83,12.18},-1.06,1.06,-.305,.455,18,7);
            Patch(G[Visor],{0,0,0},{12.00,9.98,12.34},-.99,.99,-.245,.405,18,7);
            Patch(G[Trim],{0,0,0},{12.02,10.02,12.38},-.84,.84,.327,.344,14,2);
            for(double S:{-1.,1.})
            {
                Ellipse(G[DarkCloth],{.4,S*9.2,-1},{3.6,1.66,3.78},16,9);
                Ellipse(G[Panel],{.4,S*10.48,-1},{2.23,.65,2.55},13,7);
                Ellipse(G[Trim],{4.88,S*8.77,.92},{1.08,.63,1.08},12,7);
            }
            Patch(G[Panel],{0.,0.,0.},{11.71,9.76,12.08},1.85,4.44,-.79,-.63,20,3);
            // Overhanging brow and vented rear lip. The shell and ear
            // protectors remain inside the 14 cm head capsule.
            Loft(G[HelmetShell],{{6.5,7.7,.84,0.,5.12},{9.7,6.83,.61,0.,5.06},
                {11.63,4.88,.43,0.,4.95},{12.71,1.53,.19,0.,4.86}},14);
            Loft(G[DarkCloth],{{-11.73,3.17,.42,0.,-3.2},{-10.23,5.93,.83,0.,-3.29},
                {-8.87,6.89,.74,0.,-3.49}},14);
            for(double S:{-1.,1.})
            {
                Loft(G[DarkCloth],{{.31,.70,.36,2.51*S,11.57},{2.84,.79,.53,2.43*S,11.21},
                    {6.23,.68,.45,2.76*S,9.71},{7.17,.34,.17,2.95*S,8.82}},9);
                Ellipse(G[Trim],{.27,S*11.09,-.97},{.55,.19,.61},10,5);
            }

            break;
        case UpperArm0:
            Loft(G[Suit],{{-21,2.5,2.5},{-15,5.6,6.5},{-4,7.01,7.36},{3,7.41,7.51},{21,7.5,7.3},
                {42,6.6,6.2},{50,6.93,6.5},{64,6.15,5.9},{70,6.59,6.21},{75,5.91,5.41},
                {82,6.14,5.82},{93,5.53,5.24},{99,5.51,5.11},{112,4.8,4.8},{119,2.2,2.2}},16);
            Loft(G[Panel],{{4,7.58,7.77},{21,7.7,7.52},{38,7.06,6.66}},16);
            break;
        case Forearm0:
            Loft(G[Suit],{{-18,2.6,2.5},{-7,5,5.2},{3,5.75,5.35},{9,5.15,5.18},
                {15,5.65,5.62},{22,5.28,5.21},{31,5.65,5.28},{43,5.31,5.07},
                {53,4.83,4.89},{57,5.08,5.15},{71,4.6,4.6},{93,4.15,4.35},{105,3.95,4.1}},16);
            Loft(G[Panel],{{73,4.79,4.77},{87,4.5,4.57}},16);
            Loft(G[DarkCloth],{{91,4.4,4.55},{101,4.45,4.57},{109,4.15,4.2}},12);
            break;
        case Glove0:
            // Palm ends before the last knuckle. Individual curled fingers
            // and an opposed thumb wrap a tool handle rather than decorating
            // a large oval that completely covers the tool.
            Loft(G[Leather],{{-2.,3.31,2.96},{1.,3.94,2.93},{3.8,4.18,2.49},
                {6.1,4.21,2.25,0.,.38},{8.37,3.89,1.77,0.,.69}},14);
            for(int32 I=0;I<4;++I)
            {
                const double Y=(I-1.5)*1.88;
                const double X=11.72-.58*FMath::Abs(I-1.35);
                Loft(G[Leather],{{6.8,1.22,1.21,Y,.62},{8.66,1.06,1.23,Y,.91},
                    {X-1.4,1.04,1.14,Y,.56},{X,.96,1.12,Y,-.14},
                    {X+.78,.71,.93,Y,-.82}},9);
                Ellipse(G[Leather],{X-.09,Y,-1.32},{.95,.94,1.67},9,6);
                Ellipse(G[Leather],{X-.87,Y,-2.54},{1.28,.88,.84},9,5);
            }
            Loft(G[Leather],{{1.19,1.38,1.40,Mirror*2.44,-.64},
                {3.3,1.67,1.57,Mirror*3.21,-1.12},{6.85,1.21,1.14,Mirror*3.79,-2.38},
                {8.51,.79,.89,Mirror*3.41,-2.99}},12);
            break;
        case Thigh0:
            Loft(G[Suit],{{-23,3.,3.},{-13,8,8},{1,10.6,10.3},{20,10.2,10.2},{42,9.6,9.5},
                {53,9.13,9.01},{57,9.47,9.39},{62,8.79,8.61},{70,8.4,8.5},
                {78,7.77,7.93},{82,8.18,8.17},{87,7.43,7.63},{103,7.0,7.0},
                {113,5.5,5.3},{119,2.5,2.6}},16);
            break;
        case Shin0:
            Loft(G[Suit],{{-15,2.8,2.8},{-6,6.5,6.8},{13,7.1,7.4},{35,7.25,7.6},
                {55,6.45,6.2},{68,5.2,5.3},{72,5.85,5.9},{77,5.15,5.21},
                {83,5.64,5.5},{96,4.5,4.4},{106,4.35,4.3}},16);
            // Articulated kneeling pad: follows the shin, not the thigh.
            Loft(G[DarkCloth],{{-16,3.34,3.92},{-8,6.32,6.88},{6,7.33,7.65},
                {19,7.38,7.57},{23,7.15,7.31}},16);
            Loft(G[DarkCloth],{{-8,3.8,1.61,0,5.31},{3,5.42,1.18,0,6.93},
                {13,5.3,1.01,0,7.15},{19,3.28,.69,0,7.15}},12);
            break;
        case Boot0:
            Loft(G[Leather],{{-6.4,2.1,2.5,0,-4.2},{-4.7,4.5,3.9,0,-3.2},
                {-.7,5.5,5.6,0,-2.0},{4.8,5.5,5.35,0,-2.7},{10.9,5.4,3.9,0,-4.1},
                {16.7,5.1,2.8,0,-5.4},{20,3.8,2.0,0,-5.9},{21.1,2.1,1.3,0,-6.1}},14);
            Ellipse(G[Leather],{.4,0,.9},{6.2,5.4,7.1},16,9);
            for(int32 I=0;I<4;++I)
                Ellipse(G[DarkCloth],{4.49+I*1.81,0.,4.11-I*1.22},{.56,3.31,.51},10,5);
            for(double S:{-1.,1.})
                Loft(G[DarkCloth],{{-4.,.36,.46,4.54*S,-3.21},{3.,.58,1.09,5.18*S,-3.72},
                    {9.61,.49,.79,5.25*S,-4.11},{16.4,.25,.36,4.68*S,-5.56}},8);
            Loft(G[DarkCloth],{{-6.2,2.45,.7,0,-7.5},{-3.2,5.25,1.05,0,-7.7},
                {4.8,5.7,1.05,0,-7.75},{12.5,5.6,1.03,0,-7.75},
                {18.2,5,1.0,0,-7.8},{21.3,2.95,.7,0,-7.5}},12);
            break;
        default: break;
        }
    }

    UMaterialInstanceDynamic* MakeMat(AActor* Owner,UMaterialInterface* Master,FLinearColor Color,float Roughness)
    {
        UMaterialInstanceDynamic* D=UMaterialInstanceDynamic::Create(Master,Owner);
        // M_VehicleMaster uses linear RGB; preserve small fabric tones in direct sun.
        D->SetVectorParameterValue(TEXT("BaseColor"),Color);
        D->SetScalarParameterValue(TEXT("Roughness"),Roughness);
        D->SetScalarParameterValue(TEXT("Metallic"),0.f);
        return D;
    }

    FVector AxisOr(const FVector& Candidate,const FVector& Fallback)
    {
        const FVector N=Candidate.GetSafeNormal();
        return N.IsNearlyZero() ? Fallback : N;
    }
}

void FRig::Build(AActor* Owner,USceneComponent* Parent,UMaterialInterface* Master,int32 Team,int32 Role)
{
    if (!Owner || !Master || Parts[Torso]) { return; }
    BuildRole=Role;
    SuitMaterial=MakeMat(Owner,Master,{.010f,.012f,.017f,1.f},.94f);
    TeamPanel=MakeMat(Owner,Master,{.024f,.031f,.041f,1.f},.90f);
    HelmetMaterial=MakeMat(Owner,Master,{.017f,.021f,.027f,1.f},.55f);
    SetTeam(Team);
    UMaterialInterface* Materials[MaterialCount]={
        SuitMaterial,
        MakeMat(Owner,Master,{.008f,.010f,.013f,1.f},.94f),
        TeamPanel,
        HelmetMaterial,
        MakeMat(Owner,Master,{.002f,.004f,.007f,1.f},.28f),
        MakeMat(Owner,Master,{.009f,.011f,.013f,1.f},.84f),
        MakeMat(Owner,Master,{.54f,.59f,.62f,1.f},.46f),
    };

    for (int32 Slot=0;Slot<PartCount;++Slot)
    {
        const int32 Side=Slot>=UpperArm1 && Slot<=Boot1 ? 1 : 0;
        const int32 Kind=Side ? Slot-(UpperArm1-UpperArm0) : Slot;
        FGeometries Geometry;
        Geometry.SetNum(MaterialCount);
        CoreShape(Geometry,static_cast<EPart>(Kind),Side);
        auto* Comp=NewObject<UProceduralMeshComponent>(Owner);
        Owner->AddInstanceComponent(Comp);
        if (Parent) { Comp->SetupAttachment(Parent); }
        else if (Owner->GetRootComponent()) { Comp->SetupAttachment(Owner->GetRootComponent()); }
        else { Owner->SetRootComponent(Comp); }
        Comp->SetMobility(EComponentMobility::Movable);
        Comp->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Comp->SetGenerateOverlapEvents(false);
        // One team member has very small accessories: avoid their shadow passes.
        Comp->SetCastShadow(Kind==Torso || Kind==Pelvis || Kind==Head || Kind==Thigh0 || Kind==Shin0 || Kind==Neck);
        Comp->SetVisibility(false);
        Comp->RegisterComponent();
        for(int32 M=0;M<MaterialCount;++M)
        {
            const auto& Src=Geometry[M];
            if(Src.I.IsEmpty()) { continue; }
            Comp->CreateMeshSection_LinearColor(M,Src.V,Src.I,Src.N,{},{},{},false,false);
            Comp->SetMaterial(M,Materials[M]);
        }
        Parts[Slot]=Comp;
    }
}

void FRig::Attach(int32 Slot,const FVector& Center,const FQuat& Rotation,const FVector& Scale)
{
    if (auto* Part=Parts[Slot])
    {
        const FTransform& Old=Part->GetComponentTransform();
        if (!Old.GetLocation().Equals(Center,.004) || !Old.GetScale3D().Equals(Scale,.0003) ||
            !Old.GetRotation().Equals(Rotation,.00008))
            Part->SetWorldTransform(FTransform(Rotation,Center,Scale),false,nullptr,ETeleportType::TeleportPhysics);
    }
}

void FRig::Pose(const FPose& W)
{
    if (!Parts[Torso]) { return; }
    const FVector F=AxisOr(FVector(W.Forward.X,W.Forward.Y,0.),FVector::ForwardVector);
    const FVector Up=FVector::UpVector;
    const FVector R=FVector::CrossProduct(Up,F).GetSafeNormal();
    const FQuat Ground=FRotationMatrix::MakeFromXZ(F,Up).ToQuat();
    const FVector Spine=W.Chest-W.Pelvis;
    const FVector SpineAxis=AxisOr(Spine,Up);
    const FVector ShoulderSide=AxisOr(W.Shoulder[1]-W.Shoulder[0],R);
    const FVector ActualRight=FVector::DotProduct(ShoulderSide,R)>=0. ? ShoulderSide : -ShoulderSide;
    Attach(Torso,W.Pelvis,FRotationMatrix::MakeFromXY(SpineAxis,ActualRight).ToQuat(),
        FVector(FMath::Clamp(Spine.Size()*.01,.20,.85),1.,1.));
    Attach(Pelvis,W.Pelvis,Ground);
    // Neck collar is in the body mesh. Head pitch follows the crouch slightly,
    // without burying helmet/visor in the shoulders at full leg flexion.
    const FVector HeadLook=AxisOr(W.HeadForward,AxisOr(F+SpineAxis*.12-Up*.20,F));
    Attach(Head,W.Head,FRotationMatrix::MakeFromXZ(HeadLook,Up).ToQuat());

    auto Limb=[&](int32 Part,const FVector& A,const FVector& B)
    {
        const FVector Delta=B-A;
        Attach(Part,A,FRotationMatrix::MakeFromXY(AxisOr(Delta,-Up),ActualRight).ToQuat(),
            FVector(FMath::Clamp(Delta.Size()*.01,.07,.85),1.,1.));
    };
    Limb(Neck,W.Chest-SpineAxis*2.0,W.Head-HeadLook*1.1-Up*8.0);
    for (int32 I=0;I<2;++I)
    {
        const int32 K=I*(UpperArm1-UpperArm0);
        Limb(UpperArm0+K,W.Shoulder[I],W.Elbow[I]);
        Limb(Forearm0+K,W.Elbow[I],W.Hand[I]);
        Limb(Thigh0+K,W.Hip[I],W.Knee[I]);
        Limb(Shin0+K,W.Knee[I],W.Foot[I]);
        const FVector HandDirection=AxisOr(W.HandForward[I],AxisOr(W.Hand[I]-W.Elbow[I],F));
        Attach(Glove0+K,W.Hand[I],FRotationMatrix::MakeFromXY(HandDirection,ActualRight).ToQuat());
        // Only the recovering foot tips off the floor. Keep the planted
        // sole flat; the difference in left/right toe-out is a few degrees.
        const FQuat Boot=Ground*FRotator(W.ToeLift[I],I?6.:-6.,0.).Quaternion();
        Attach(Boot0+K,W.Foot[I],Boot);
    }
}

void FRig::SetTeam(int32 Team)
{
    if (!SuitMaterial || !TeamPanel || !HelmetMaterial || Team==CurrentTeam) { return; }
    const FLinearColor Palette[]={{.58f,.105f,.016f},{.032f,.17f,.53f},{.60f,.025f,.038f},
        {.02f,.39f,.29f},{.48f,.42f,.12f},{.30f,.12f,.48f},{.51f,.53f,.56f},{.06f,.11f,.36f}};
    constexpr int32 Count=static_cast<int32>(UE_ARRAY_COUNT(Palette));
    const FLinearColor TeamColor=Palette[(Team%Count+Count)%Count];
    const FLinearColor Charcoal(.009f,.012f,.017f,1.f);
    const FLinearColor Neutral(.016f,.019f,.027f,1.f);
    SuitMaterial->SetVectorParameterValue(TEXT("BaseColor"),
        FMath::Lerp(Charcoal,TeamColor,.055f+.018f*(BuildRole%3)));
    TeamPanel->SetVectorParameterValue(TEXT("BaseColor"),FMath::Lerp(TeamColor,FLinearColor::White,.095f));
    const FLinearColor Shell=FMath::Lerp(Neutral,TeamColor,.12f);
    HelmetMaterial->SetVectorParameterValue(TEXT("BaseColor"),FMath::Lerp(Shell,FLinearColor::White,BuildRole==2?.41f:.017f));
    CurrentTeam=Team;
}

void FRig::SetVisible(bool bShow)
{
    // Not made yet: the mark must stay off, or the parts would come hidden and stay so.
    if (!Parts[Torso] || bShow==bVisible) { return; }
    bVisible=bShow;
    for (auto* Part : Parts) { if (Part) { Part->SetVisibility(bShow); } }
}

void FRig::Destroy()
{
    for(auto*& Part:Parts)
    {
        if(Part) { Part->DestroyComponent(); }
        Part=nullptr;
    }
    SuitMaterial=nullptr;
    TeamPanel=nullptr;
    HelmetMaterial=nullptr;
    CurrentTeam=INDEX_NONE;
    bVisible=false;
}
}
