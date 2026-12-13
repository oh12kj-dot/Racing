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
            Loft(G[Suit],{{-8,9,8},{2,15.2,10},{20,15.6,10.4},{43,18,11},{67,20.8,12.1},
                {87,22,11.1},{99,19,8.1},{107,11,5.8},{110,5.7,4.7}},16);
            Loft(G[DarkCloth],{{95,7.4,6.6},{104,7.3,6.2},{112,6.1,5.7},{119,5.2,5.2}},12);
            // A team-colour shoulder yoke, contrast waistband and reflective
            // piping follow the suit loft, including the back seen when kneeling.
            Loft(G[Panel],{{66,20.96,12.29},{86,22.24,11.36},{95,20.1,9.35}},16);
            Loft(G[Trim],{{63,20.64,12.21},{66,20.98,12.32}},16);
            Loft(G[DarkCloth],{{11,15.77,10.58},{19,15.94,10.68}},16);
            Loft(G[Panel],{{13,15.89,10.7},{15,15.92,10.73}},16);
            break;
        case Pelvis:
            Ellipse(G[Suit],{-1,0,1},{10.3,15.8,13.2},16,8);

            break;
        case Neck:
            // Soft fireproof balaclava joins the shoulder collar and helmet.
            // Extra overlap is hidden inside both surfaces as the head turns.
            Loft(G[DarkCloth],{{-15,6.5,6.4},{4,6.8,6.6},{32,6.1,5.9},
                {62,5.45,5.55},{89,5.8,5.7},{105,5.2,5.1}},12);
            break;
        case Head:
            Ellipse(G[HelmetShell],{0,0,0},{11.5,9.55,11.95},18,11);
            Ellipse(G[HelmetShell],{4.15,0,-6.55},{8.05,7.75,5.1},16,8);
            // Helmet ID band and ear protection read at the approach camera.
            Patch(G[Panel],{0,0,0},{11.68,9.71,12.11},-UE_PI,UE_PI,.49,.72,20,3);
            Patch(G[Trim],{0,0,0},{11.7,9.73,12.13},-UE_PI,UE_PI,.72,.79,20,2);
            // Curved smoked visor, black gasket and a fine brow highlight.
            Patch(G[DarkCloth],{0,0,0},{11.84,9.83,12.18},-1.06,1.06,-.305,.455,18,7);
            Patch(G[Visor],{0,0,0},{12.00,9.98,12.34},-.99,.99,-.245,.405,18,7);
            Patch(G[Trim],{0,0,0},{12.02,10.02,12.38},-.84,.84,.327,.344,14,2);
            Ellipse(G[DarkCloth],{.4,-9.2,-1},{2.8,1.08,2.8},10,5);
            Ellipse(G[DarkCloth],{.4,9.2,-1},{2.8,1.08,2.8},10,5);

            break;
        case UpperArm0:
            Loft(G[Suit],{{-20,2.5,2.5},{-10,5.6,6.5},{1,7.4,7.6},{21,7.5,7.3},
                {44,6.6,6.2},{79,5.8,5.2},{98,5.45,5.4},{112,4.8,4.8},{119,2.2,2.2}},12);
            Loft(G[Panel],{{4,7.58,7.77},{21,7.7,7.52},{38,7.06,6.66}},12);
            break;
        case Forearm0:
            Loft(G[Suit],{{-18,2.6,2.5},{-7,5,5.2},{13,5.6,5.6},{38,5.3,5.1},
                {71,4.6,4.6},{93,4.15,4.35},{105,3.95,4.1}},12);
            Loft(G[Panel],{{73,4.79,4.77},{87,4.5,4.57}},12);
            Loft(G[DarkCloth],{{91,4.4,4.55},{101,4.45,4.57},{109,4.15,4.2}},12);
            break;
        case Glove0:
            Ellipse(G[Leather],{5.6,0,0},{8.2,4.4,3.35},12,8);
            Ellipse(G[Leather],{5.3,Mirror*3.2,-.7},{5.4,1.9,1.85},10,6);
            for (int32 I=0;I<4;++I)
                Ellipse(G[Leather],{10.7-FMath::Abs(I-1.4)*.68,(I-1.5)*1.72,-.7},
                    {3.1,1.15,1.5},8,5);
            break;
        case Thigh0:
            Loft(G[Suit],{{-23,3.,3.},{-13,8,8},{1,10.6,10.3},{20,10.2,10.2},{42,9.6,9.5},
                {68,8.4,8.5},{86,7.4,7.6},{103,7.0,7.0},{113,5.5,5.3},{119,2.5,2.6}},14);
            break;
        case Shin0:
            Loft(G[Suit],{{-15,2.8,2.8},{-6,6.5,6.8},{13,7.1,7.4},{35,7.25,7.6},
                {55,6.45,6.2},{77,5.0,5.0},{96,4.5,4.4},{106,4.35,4.3}},14);
            break;
        case Boot0:
            Loft(G[Leather],{{-6.4,2.1,2.5,0,-4.2},{-4.7,4.5,3.9,0,-3.2},
                {-.7,5.5,5.6,0,-2.0},{4.8,5.5,5.35,0,-2.7},{10.9,5.4,3.9,0,-4.1},
                {16.7,5.1,2.8,0,-5.4},{20,3.8,2.0,0,-5.9},{21.1,2.1,1.3,0,-6.1}},14);
            Ellipse(G[Leather],{.4,0,.9},{6.2,5.4,7.1},12,7);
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
        Attach(Boot0+K,W.Foot[I],Ground);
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
    HelmetMaterial->SetVectorParameterValue(TEXT("BaseColor"),FMath::Lerp(Neutral,FLinearColor::White,BuildRole==2?.76f:.34f));
    CurrentTeam=Team;
}

void FRig::SetVisible(bool bShow)
{
    if (bShow==bVisible) { return; }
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
