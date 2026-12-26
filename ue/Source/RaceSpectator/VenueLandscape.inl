// Additional visual landscape layered onto the existing, unchanged terrain.
// Heights are in cm, placement ribbons in authored (s,t) metres.
struct FWoodlandBelt
{
    const TCHAR* Name;
    double Start, End, Side, Near, Far, PineShare;
    int32 TreeBudget, ShrubBudget;
};
const FWoodlandBelt WoodlandBelts[] = {
    {TEXT("fast"), 1008,1249,-1,43,117,0.82,136,94},
    {TEXT("infield"), 2410,2673,1,45,105,0.22,86,102},
    {TEXT("ridge"), 3224,3480,-1,49,101,0.43,61,86},
    {TEXT("approach"), 3705,4064,-1,57,92,0.18,40,74},
};

enum EPlantMaterial { Timber, PineDark, PineLight, LeafDark, LeafLight, Scrub, YoungScrub, Stone, PlantMaterialCount };

// The canopy that moves with the venue wind, or null (-SimAppNoTreeSway, or the assets are not cooked).
UMaterialInterface* SwayCanopy()
{
    return VenueMotion::TreeSwayWanted() ? LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_AoyamaCanopySway.M_AoyamaCanopySway")) : nullptr;
}

// The sway leaves the shadow pass still, so the cached shadows never need redrawing.
void HoldPlantShadows(UPrimitiveComponent* Component)
{
    if (SwayCanopy()) { Component->ShadowCacheInvalidationBehavior=EShadowCacheInvalidationBehavior::Static; }
}

constexpr double CanopyRange=2.8;

// Foliage added next belongs to a plant rooted here: it sways by its height above the root.
void RootPlant(FMesh* M,const FVector& Base,uint32 Key)
{
    for (int32 I=0; I<PlantMaterialCount; ++I) { M[I].RootZ=Base.Z; M[I].Phase=2.0*UE_PI*Unit(Key+617u); }
    if (!CourseLook::CanopyTone()) { return; }
    // Every plant its own brightness and hue. Vertex colours stop at 1, so the palette carries CanopyRange.
    const double Light=.72+.62*Unit(Key+1709u), Hue=Unit(Key+2203u)-.5, Turning=Unit(Key+2711u);
    FLinearColor Leaf(float(1.+.34*Hue),1.f,float(1.-.30*Hue));
    FLinearColor Needle(float(1.+.14*Hue),1.f,float(1.-.16*Hue));
    // Mid-autumn: some broadleaf trees have begun to turn, a few already have.
    if (Turning>.70) { Leaf=FMath::Lerp(Leaf,FLinearColor(1.85f,.90f,.52f),float(FMath::Min(1.,(Turning-.70)/.24))); }
    for (int32 I=0; I<PlantMaterialCount; ++I)
    {
        const bool bNeedle=I==PineDark || I==PineLight;
        const FLinearColor C=(bNeedle ? Needle : Leaf)*float(Light/CanopyRange);
        M[I].Tint=FLinearColor(FMath::Min(C.R,1.f),FMath::Min(C.G,1.f),FMath::Min(C.B,1.f),1.f);
    }
}

void PlantStem(FMesh& M,const FVector& Base,const FVector& Upper,double Radius,double TipRadius)
{
    constexpr int32 Sides=5;
    const FVector Axis=(Upper-Base).GetSafeNormal();
    const FVector Side=FVector::CrossProduct(Axis,FVector::RightVector).GetSafeNormal();
    const FVector Other=FVector::CrossProduct(Axis,Side).GetSafeNormal();
    auto N=[&](int32 I){
        const double A=I*2.*UE_PI/Sides;
        return FMath::Cos(A)*Side+FMath::Sin(A)*Other;
    };
    for(int32 I=0;I<Sides;++I)
    {
        const FVector A=N(I),B=N(I+1);
        M.CrownFace(Base+Radius*A,Base+Radius*B,Upper+TipRadius*A,A,B,A);
        M.CrownFace(Base+Radius*B,Upper+TipRadius*B,Upper+TipRadius*A,B,B,A);
    }
}

void PlantLobe(FMesh& M,const FVector& Center,const FVector& Radii,double Spin,uint32 Key,bool bNear)
{
    // Smooth normals on an irregular ellipsoid give a rounded canopy under
    // the sun; independent lobes break the toy sphere/cone silhouettes.
    const int32 Sides=bNear?11:7, Rings=bNear?4:3;
    const int32 First=M.V.Num();
    for(int32 J=0;J<=Rings;++J)
        for(int32 I=0;I<Sides;++I)
        {
            const double T=UE_PI*J/Rings,A=2.*UE_PI*I/Sides;
            const FVector UnitVector(FMath::Sin(T)*FMath::Cos(A),FMath::Sin(T)*FMath::Sin(A),FMath::Cos(T));
            const double Ripple=1.+FMath::Sin(3.*A+Spin+1.2*T)*(bNear?.198:.143)*FMath::Sin(T);
            const double Random=1.+(Unit(Key+23u*I+97u*J)-.5)*.15*FMath::Sin(T);
            const auto Rotate=[&](const FVector& V){
                return FVector(FMath::Cos(Spin)*V.X-FMath::Sin(Spin)*V.Y,
                    FMath::Sin(Spin)*V.X+FMath::Cos(Spin)*V.Y,V.Z);
            };
            M.V.Add(Center+Rotate(UnitVector*Radii)*(Ripple*Random));
            M.Normal.Add(Rotate(UnitVector/Radii).GetSafeNormal());
            const FVector Vert=M.V.Last();
            // Stable leaf UV phase in metres. Mix in Z so steep sides are not
            // flattened to one line. All solid wood/stone remain a separate pass.
            M.UV.Add(FVector2D(Vert.X+.51*Vert.Z,Vert.Y+.37*Vert.Z)*.01+
                FVector2D(Unit(Key+131u),Unit(Key+237u))*.65);
            M.Color.Add(M.Tint);
            M.Sway.Add(FVector2D(FMath::Max(0.0,Vert.Z-M.RootZ)*.01,M.Phase));
        }
    const auto Face=[&](int32 A,int32 B,int32 C){
        const FVector Cross=FVector::CrossProduct(M.V[B]-M.V[A],M.V[C]-M.V[A]);
        if(Cross.SizeSquared()<1.e-5) return;
        if(FVector::DotProduct(Cross,M.Normal[A]+M.Normal[B]+M.Normal[C])>0.) Swap(B,C);
        M.Tri.Append({A,B,C});
    };
    for(int32 J=0;J<Rings;++J)
        for(int32 I=0;I<Sides;++I)
        {
            const int32 Next=(I+1)%Sides;
            const int32 Ring=First+J*Sides, Other=Ring+Sides;
            if(J>0) Face(Ring+I,Ring+Next,Other+I);
            if(J+1<Rings) Face(Ring+Next,Other+Next,Other+I);
        }
}

void PlantPine(FMesh* M,const FVector& Base,double H,double R,uint32 Key,bool bNear=true)
{
    // Conifer: a straight leader with drooping tiers that shrink to a point. Each tier is a ring of
    // flattened needle masses (one wide mass far away); light and dark tiers alternate.
    RootPlant(M,Base,Key);
    const double Spin=2.*UE_PI*Unit(Key+87);
    const FVector Lean(R*.12*FMath::Cos(Spin),R*.12*FMath::Sin(Spin),0.);
    PlantStem(M[Timber],Base,Base+Lean+FVector(0,0,H*.93),H*.021,H*.006);
    const int32 Tiers=bNear?9:5;
    for(int32 I=0;I<Tiers;++I)
    {
        const double T=double(I)/(Tiers-1);
        const double Level=H*(.25+.68*T);
        const double Spread=R*(1.12-.92*T)*(.88+.24*Unit(Key+17u*I));
        const double Angle=Spin+2.39996*I;
        const FVector Centre=Base+Lean*T+FVector(0,0,Level);
        EPlantMaterial Tone=((Key+I*7)%3==0 || T>.82)?PineLight:PineDark;
        if(bNear)
        {
            for(int32 K=0;K<3;++K)
            {
                const double A=Angle+K*2.0944;
                const FVector Dir(FMath::Cos(A),FMath::Sin(A),0.);
                if(T<.6 && K==0) PlantStem(M[Timber],Centre,Centre+Dir*Spread*.45,H*.009,H*.004);
                PlantLobe(M[Tone],Centre+Dir*Spread*.50-FVector(0,0,H*.012*K),
                    FVector(Spread*.60,Spread*.40,H*(.075-.03*T)),A,Key+41u*I+K,true);
            }
        }
        else
        {
            PlantLobe(M[Tone],Centre,FVector(Spread*.91,Spread*.79,H*(.146-.066*T)),Angle,Key+41u*I,false);
        }
    }
    PlantLobe(M[PineLight],Base+Lean+FVector(0,0,H*.95),FVector(R*.13,R*.13,H*.075),Spin,Key+313u,bNear);
}

void PlantBroad(FMesh* M,const FVector& Base,double H,double R,uint32 Key,bool bNear=true)
{
    // Broadleaf: a short trunk that forks, and a crown made of many small leaf masses on a shell,
    // lighter at the top and darker underneath, instead of three large lobes.
    RootPlant(M,Base,Key);
    const double Spin=2.*UE_PI*Unit(Key+87);
    const FVector Lean(R*.20*FMath::Cos(Spin),R*.20*FMath::Sin(Spin),0.);
    const FVector Fork=Base+Lean*.5+FVector(0,0,H*.42);
    PlantStem(M[Timber],Base,Fork,H*.030,H*.016);
    const int32 Forks=bNear?3:2;
    for(int32 F=0;F<Forks;++F)
    {
        const double A=Spin+2.0944*F+Unit(Key+9u*F)*.8;
        const FVector Dir(FMath::Cos(A),FMath::Sin(A),0.);
        PlantStem(M[Timber],Fork,Base+Lean+Dir*R*.42+FVector(0,0,H*.72),H*.014,H*.006);
    }
    const int32 Clumps=bNear?13:6;
    for(int32 I=0;I<Clumps;++I)
    {
        const double A=Spin+2.39996*I;
        const double Height=.50+.46*FMath::Pow(Unit(Key+63u+193u*I),.8);
        // Narrower toward the top so the crown is rounded, not a flat disc.
        const double Shell=FMath::Sqrt(FMath::Max(.0,1.-FMath::Square((Height-.72)/.30)));
        const double Out=R*(.20+.62*Unit(Key+29u*I+3))*(.45+.55*Shell);
        const FVector Dir(FMath::Cos(A),FMath::Sin(A),0.);
        const FVector Origin=Base+Lean*.85+Dir*Out+FVector(0,0,H*Height);
        const double Wide=R*(bNear?.30:.62)*(.78+.44*Unit(Key+30u+24u*I));
        const EPlantMaterial Tone=Height>.80 ? LeafLight : (Height>.64 && I%3==0 ? LeafLight : LeafDark);
        PlantLobe(M[Tone],Origin,FVector(Wide,Wide*(.80+.28*Unit(Key+55u+7u*I)),H*(.075+.05*Unit(Key+12u*I))*(bNear?1.:1.5)),
            A,Key+63u*I,bNear);
    }
    PlantLobe(M[LeafLight],Base+Lean*.80+FVector(0,0,H*.90),FVector(R*.40,R*.40,H*.10),Spin,Key+231u,bNear);
}

void PlantColumn(FMesh* M,const FVector& Base,double H,double R,uint32 Key,bool bNear=true)
{
    // Tall narrow tree (poplar / cypress): short trunk, a stack of narrow foliage masses.
    RootPlant(M,Base,Key);
    const double Spin=2.*UE_PI*Unit(Key+87);
    const FVector Lean(R*.06*FMath::Cos(Spin),R*.06*FMath::Sin(Spin),0.);
    PlantStem(M[Timber],Base,Base+Lean+FVector(0,0,H*.30),H*.016,H*.010);
    const int32 Parts=bNear?7:4;
    for(int32 I=0;I<Parts;++I)
    {
        const double T=double(I)/(Parts-1);
        const double Taper=FMath::Sin(UE_PI*(.18+.78*T))*(.60+.40*(1.-T));
        const FVector Centre=Base+Lean*T+FVector(FMath::Cos(Spin+I)*R*.05,FMath::Sin(Spin+I)*R*.05,H*(.28+.66*T));
        PlantLobe(M[(T>.6||I%3==1)?LeafLight:LeafDark],Centre,
            FVector(R*.40*Taper,R*.40*Taper,H*(bNear?.095:.14)),Spin+I,Key+37u*I,bNear);
    }
}

void PlantRock(FMesh& M,const FVector& Base,double R,double H,uint32 Key)
{
    constexpr int32 Sides=7;
    auto P=[&](int32 I,bool bTop){
        const double A=2.0*UE_PI*(double(I%Sides)/Sides+Unit(Key+17));
        const double L=R*(0.82+0.32*Unit(Key+41u*(I%Sides)))*(bTop ? 0.57 : 1.0);
        return Base+FVector(L*FMath::Cos(A),L*0.76*FMath::Sin(A),bTop ? H*(0.78+0.22*Unit(Key+9u*(I%Sides))) : 0.0);
    };
    const FVector Top=Base+FVector(0,0,H);
    for(int32 I=0; I<Sides; ++I)
    {
        const FVector A=P(I,false), B=P(I+1,false), C=P(I,true), D=P(I+1,true);
        M.Triangle(A,B,C); M.Triangle(B,D,C); M.Triangle(C,D,Top);
    }
}

void AddPlantMeshes(UProceduralMeshComponent* Component,UMaterialInterface* Master,
    const FMesh* M,int32 StartSection,int32& TriangleCount)
{
    const FLinearColor Palette[PlantMaterialCount]={
        {.068f,.046f,.031f},{.024f,.055f,.025f},{.043f,.074f,.030f},
        {.035f,.072f,.023f},{.063f,.099f,.035f},
        {.052f,.078f,.028f},{.089f,.104f,.035f},{.182f,.165f,.128f},
    };
    UMaterialInterface* Sway=SwayCanopy();
    UMaterialInterface* Leaves=Sway ? Sway : LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_AoyamaCanopy.M_AoyamaCanopy"));
    for(int32 I=0;I<PlantMaterialCount;++I)
    {
        if(M[I].V.IsEmpty()) continue;
        const int32 Section=StartSection+I;
        const bool bFoliage=I!=Timber && I!=Stone;
        if(bFoliage && Sway)
            Component->CreateMeshSection_LinearColor(Section,M[I].V,M[I].Tri,M[I].Normal,M[I].UV,M[I].Sway,
                TArray<FVector2D>(),TArray<FVector2D>(),M[I].Color,TArray<FProcMeshTangent>(),false);
        else
            Component->CreateMeshSection_LinearColor(Section,M[I].V,M[I].Tri,M[I].Normal,M[I].UV,bFoliage ? M[I].Color : TArray<FLinearColor>(),{},false);
        auto* Surface=UMaterialInstanceDynamic::Create(bFoliage && Leaves?Leaves:Master,Component);
        Surface->SetVectorParameterValue(TEXT("BaseColor"),bFoliage && CourseLook::CanopyTone() ? Palette[I]*float(CanopyRange*(I==PineDark || I==PineLight ? 1.05 : .66)) : Palette[I]);
        Surface->SetScalarParameterValue(TEXT("Roughness"),.97f);
        Surface->SetScalarParameterValue(TEXT("Metallic"),0.f);
        Component->SetMaterial(Section,Surface);
        TriangleCount+=M[I].Tri.Num()/3;
    }
}

struct FPlantReport
{
    int32 Trees=0,Shrubs=0,Rocks=0;
};

bool AddPlantedLandscape(AActor* Actor,UProceduralMeshComponent* Parent,UMaterialInterface* Master,
    const FVenueScene& Scene,const FTrackGeometry& Track,const TArray<FVector>& Reference,
    int32 BackgroundTrees,int32 GroveTrees,int32 BackgroundTriangles,bool bTurf)
{
    FString ReportPath;
    const bool bReport=FParse::Value(FCommandLine::Get(),TEXT("SimAppLandscapeReport="),ReportPath) && !ReportPath.IsEmpty();
    const bool bEnabled=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoWoodland"));
    FString Output=FString::Printf(TEXT(
        "enabled=%d\nbackground_trees=%d\nwooded_hill_trees=%d\nbackground_triangles=%d\nvertex_gradient_turf=%d\ncanopy_material=%d\n"),
        bEnabled ? 1 : 0,BackgroundTrees,GroveTrees,BackgroundTriangles,bTurf?1:0,
        FindObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_AoyamaCanopy.M_AoyamaCanopy"))?1:0);
    if (!bEnabled)
    {
        if (bReport) { FFileHelper::SaveStringToFile(Output,*ReportPath); }
        return true;
    }
    FMesh M[PlantMaterialCount];
    // Shrubs and rocks keep off the grass spectator banks (VenueSpectatorBanks.h), crown included.
    const bool bBanks=VenueSpectatorBanks::Enabled() && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1;
    const auto OnBank=[&](double S,double T) { return bBanks && VenueSpectatorBanks::OnBank(S,T,3.0); };
    TArray<FVector2D> TallCenters;
    TallCenters.Reserve(240);
    int32 TotalTrees=0,TotalShrubs=0,TotalRocks=0;
    double TreeClear=TNumericLimits<double>::Max(),LowClear=TreeClear;
    FString Positions;
    // Track references are at most ~4 m apart in the packaged circuit.
    // Conservative clearances also reserve room for the full crown, not just
    // the trunk. All fixed cameras sit much closer to the track than this.
    const auto GetBase=[&](FVector& P,double Clear,double& Min) {
        // Keep the two authored service approaches clear of shrubs and rocks,
        // including the width of their foliage rather than only their roots.
        if (FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
        {
            for (const auto& Site : {TPair<double,double>(1105.0,-35.0),TPair<double,double>(2565.0,-38.0)})
            {
                const FVector Centre=Track.ToUe(Site.Key,Site.Value);
                const FVector Along=(Track.ToUe(Site.Key+1.,0.)-Track.ToUe(Site.Key-1.,0.)).GetSafeNormal2D();
                const FVector Across=(Track.ToUe(Site.Key,1.)-Track.ToUe(Site.Key,0.)).GetSafeNormal2D();
                const FVector A=Centre+Along*500.-Across*600.;
                const FVector B=Centre+Along*500.-Across*3100.;
                const FVector2D Segment(B.X-A.X,B.Y-A.Y), Offset(P.X-A.X,P.Y-A.Y);
                const double T=FMath::Clamp(FVector2D::DotProduct(Offset,Segment)/Segment.SizeSquared(),0.,1.);
                if ((Offset-Segment*T).SizeSquared()<FMath::Square(430.)) return false;
            }
        }
        double D2=TNumericLimits<double>::Max();
        for (const FVector& q:Reference)
        {
            const double Curr=FVector::DistSquared2D(P,q);
            if(Curr<FMath::Square(Clear)) { return false; }
            D2=FMath::Min(D2,Curr);
        }
        const double Terrain=Scene.Height(P.X,P.Y);
        if (!FMath::IsFinite(Terrain) || Terrain<-1.0e8) { return false; }
        P.Z=Terrain-8.0;
        Min=FMath::Min(Min,FMath::Sqrt(D2));
        return true;
    };
    for (int32 I=0; I<UE_ARRAY_COUNT(WoodlandBelts); ++I)
    {
        const FWoodlandBelt& Belt=WoodlandBelts[I];
        FPlantReport Curr;
        const uint32 Seed=4883u+17779u*I;
        for (int32 Row=0; Row<5 && Curr.Trees<Belt.TreeBudget; ++Row)
        {
            const double T=FMath::Lerp(FMath::Max(Belt.Near+16.0,68.0),Belt.Far,Row*0.25);
            for (int32 J=0; Belt.Start+8.0*J<Belt.End && Curr.Trees<Belt.TreeBudget; ++J)
            {
                const uint32 Key=Seed+1487u*Row+53u*J;
                const double S=Belt.Start+8.0*J+6.0*Unit(Key);
                const double Grove=0.54+0.27*FMath::Sin(J*0.73+0.51*Row+I)+0.16*FMath::Sin(J*1.81+Row*1.92);
                if (S>Belt.End || Unit(Key+29)>Grove+(Row>1 ? 0.15 : 0.0)) { continue; }
                FVector P=Track.ToUe(S,Belt.Side*(T+7.0*(Unit(Key+48)-0.5)));
                if (!GetBase(P,6500.0,TreeClear)) { continue; }
                const FVector2D XY(P.X,P.Y);
                if (TallCenters.ContainsByPredicate([&](const FVector2D& Other) { return FVector2D::DistSquared(XY,Other)<FMath::Square(420.0); }))
                    { continue; }
                TallCenters.Add(XY);
                const double H=655.0+765.0*Unit(Key+22), R=155.0+193.0*Unit(Key+33);
                if (Unit(Key+501)<.09) { PlantColumn(M,P,H*.95,R*.62,Key); }
                else if (Unit(Key+92)<Belt.PineShare) { PlantPine(M,P,H,R,Key); }
                else { PlantBroad(M,P,H,R,Key); }
                if (bReport) { Positions+=FString::Printf(TEXT("tree,%s,%.3f,%.3f,%.3f,%.3f\n"),Belt.Name,P.X,P.Y,P.Z,H); }
                ++Curr.Trees;
            }
        }
        for (int32 J=0; Belt.Start+5.0*J<Belt.End && Curr.Shrubs<Belt.ShrubBudget; ++J)
        {
            const uint32 Key=Seed+7801u+87u*J;
            const double S=Belt.Start+5.0*J+4.2*Unit(Key+41);
            if (S>Belt.End || Unit(Key+71)<0.14) { continue; }
            const double T=Belt.Near+12.0*Unit(Key+51)+4.0*FMath::Sin(J*0.68+I);
            for (int32 K=0; K<2 && Curr.Shrubs<Belt.ShrubBudget; ++K)
            {
                const uint32 Rnd=Key+439u*K;
                if (K==1 && Unit(Rnd)<0.35) { continue; }
                const double At=FMath::Min(Belt.End,S+2.6*K);
                if (OnBank(At,Belt.Side*(T+4.9*K))) { continue; }
                FVector P=Track.ToUe(At,Belt.Side*(T+4.9*K));
                if (!GetBase(P,4200.0,LowClear)) { continue; }
                const double W=78.0+105.0*Unit(Rnd+4), H=58.0+130.0*Unit(Rnd+25);
                const double Spin=2.0*UE_PI*Unit(Rnd+12);
                RootPlant(M,P,Rnd);
                PlantLobe(M[Scrub],P+FVector(0,0,H*.45),FVector(W,W*.78,H*.55),Spin,Rnd,false);
                FVector Side=P+FVector(W*.61,W*.18,0.);
                Side.Z=Scene.Height(Side.X,Side.Y)-8.;
                PlantLobe(M[YoungScrub],Side+FVector(0,0,H*.30),
                    FVector(W*.69,W*.54,H*.36),Spin+1.,Rnd+89u,false);
                if (bReport) { Positions+=FString::Printf(TEXT("shrub,%s,%.3f,%.3f,%.3f,%.3f\n"),Belt.Name,P.X,P.Y,P.Z,H); }
                ++Curr.Shrubs;
                if (I==2 && K==0 && Unit(Rnd+19)>0.69)
                {
                    FVector Rock=Track.ToUe(At+3.0,Belt.Side*(T+2.9));
                    if (!OnBank(At+3.0,Belt.Side*(T+2.9)) && GetBase(Rock,4200.0,LowClear))
                    {
                        const double RockHeight=56.0+79.0*Unit(Rnd+72);
                        PlantRock(M[Stone],Rock,95.0+85.0*Unit(Rnd+29),RockHeight,Rnd);
                        if (bReport) { Positions+=FString::Printf(TEXT("rock,%s,%.3f,%.3f,%.3f,%.3f\n"),Belt.Name,Rock.X,Rock.Y,Rock.Z,RockHeight); }
                        ++Curr.Rocks;
                    }
                }
            }
        }
        TotalTrees+=Curr.Trees; TotalShrubs+=Curr.Shrubs; TotalRocks+=Curr.Rocks;
        if (bReport)
            Output+=FString::Printf(TEXT("%s_trees=%d\n%s_shrubs=%d\n%s_rocks=%d\n"),
                Belt.Name,Curr.Trees,Belt.Name,Curr.Shrubs,Belt.Name,Curr.Rocks);
    }

    auto* Habitat=NewObject<UProceduralMeshComponent>(Actor,TEXT("WoodlandBelts"));
    Habitat->SetupAttachment(Parent);
    Habitat->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    HoldPlantShadows(Habitat);
    Habitat->RegisterComponent();
    int32 Triangles=0;
    AddPlantMeshes(Habitat,Master,M,0,Triangles);
    if(bReport)
    {
        Output+=FString::Printf(TEXT("trees=%d\nshrubs=%d\nrocks=%d\ntriangles=%d\ntree_headway_m=%.3f\nlow_headway_m=%.3f\n"),
            TotalTrees,TotalShrubs,TotalRocks,Triangles,TreeClear/100.0,LowClear/100.0);
        FFileHelper::SaveStringToFile(Output,*ReportPath);
        FFileHelper::SaveStringToFile(TEXT("kind,zone,x_cm,y_cm,base_cm,height_cm\n")+Positions,*(ReportPath+TEXT(".csv")));
    }
    return true;
}
