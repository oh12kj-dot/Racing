// Buildings behind the spectators and the paddock (venue-liveliness-2, J): VenueBackdropSites.h says where,
// docs/venue/notes.md says what each one is for. Included in VenueFacilities.cpp's anonymous namespace.
// Presentation only: no collision, no shadow, one component per neighbourhood, not drawn beyond 900 m.
enum EBackdropPart { BackWall, BackPanel, BackRoof, BackGlass, BackAccent, BackMetal, BackLamp, BackParts };

struct FBackdropGround { double Floor=0.0, Skirt=0.0; bool bOk=false; };

// Floor on the highest ground under the footprint; the skirt reaches the lowest.
FBackdropGround BackdropGround(const FVenueScene& Scene,const FFixture& F,double HalfX,double HalfY)
{
    double Low=TNumericLimits<double>::Max(), High=-Low;
    for (double X : {-HalfX,0.0,HalfX})
        for (double Y : {-HalfY,0.0,HalfY})
        {
            const FVector P=F.Point(X,Y,0.0);
            const double Z=Scene.Height(P.X,P.Y);
            if (!FMath::IsFinite(Z) || Z<-1.0e8) { return {}; }
            Low=FMath::Min(Low,Z); High=FMath::Max(High,Z);
        }
    return {High,(Low-High)/100.0-0.3,High-Low<260.0};
}

// Each of these fits HalfX x HalfY x Tall of its site. +Y faces the spectators (the road).
void BackdropKiosk(FBatch* B,const FFixture& F,double Skirt)
{
    F.Box(B[BackMetal],-7.0,7.0,-2.0,2.0,Skirt,0.08);
    for (int32 Unit=0; Unit<2; ++Unit)
    {
        const double C=Unit ? 3.6 : -3.6;
        F.Box(B[BackWall],C-3.0,C+3.0,-1.7,0.9,0.08,3.0);
        F.Box(B[BackGlass],C-2.4,C+2.4,0.90,0.95,1.15,2.35);          // open hatch
        F.Box(B[BackPanel],C-2.5,C+2.5,0.90,1.35,1.02,1.14);          // counter
        F.Box(B[Unit ? BackAccent : BackPanel],C-3.05,C+3.05,0.88,0.98,2.62,3.35); // fascia
        F.Box(B[BackRoof],C-3.1,C+3.1,-1.8,1.0,3.0,3.12);
        // Awning over the counter, sloping to the queue.
        B[Unit ? BackAccent : BackWall].Quad(F.Point(C-2.7,0.95,2.62),F.Point(C+2.7,0.95,2.62),F.Point(C+2.7,1.95,2.25),F.Point(C-2.7,1.95,2.25));
        F.Box(B[BackMetal],C-0.35,C+0.35,1.45,1.85,0.08,0.95);        // bin beside the queue
    }
}

void BackdropToilets(FBatch* B,const FFixture& F,double Skirt)
{
    F.Box(B[BackMetal],-5.4,5.4,-1.0,1.0,Skirt,0.06);
    for (int32 I=0; I<8; ++I)
    {
        const double C=-4.55+1.3*I;
        F.Box(B[I%4==3 ? BackPanel : BackAccent],C-0.55,C+0.55,-0.6,0.6,0.06,2.25);
        F.Box(B[BackWall],C-0.40,C+0.40,0.60,0.63,0.16,2.08);         // door
        F.Box(B[BackRoof],C-0.58,C+0.58,-0.63,0.63,2.25,2.42);
    }
}

void BackdropLightTower(FBatch* B,const FFixture& F,double Skirt)
{
    F.Box(B[BackWall],-0.7,0.7,-0.7,0.7,Skirt,0.5);
    F.Taper(B[BackMetal],0.0,0.0,0.5,16.9,0.26,0.26,0.12,0.12,6);
    for (double Z : {16.7,17.5})
    {
        F.Box(B[BackMetal],-0.88,0.88,-0.06,0.06,Z-0.05,Z+0.05);
        for (double X : {-0.62,0.0,0.62}) { F.Box(B[BackLamp],X-0.22,X+0.22,0.06,0.22,Z-0.18,Z+0.18); }
    }
    F.Box(B[BackMetal],-0.05,0.05,-0.05,0.05,16.9,17.9);
}

// Two storeys with a glazed upper floor. bTerrace: an open upper deck with parasols (hospitality);
// otherwise a flat roof with plant and a dish (media centre).
void BackdropPavilion(FBatch* B,const FFixture& F,double Skirt,double X,double Y,bool bTerrace)
{
    F.Box(B[BackRoof],-X,X,-Y,Y,Skirt,0.12);
    const double Front=bTerrace ? Y-3.2 : Y-0.5;
    F.Box(B[BackWall],-X+0.4,X-0.4,-Y+0.4,Front,0.12,3.6);
    F.Box(B[BackPanel],-X+0.2,X-0.2,-Y+0.2,bTerrace ? Y-0.2 : Front+0.25,3.6,3.95);
    F.Box(B[BackWall],-X+0.4,X-0.4,-Y+0.4,Front,3.95,7.1);
    F.Box(B[BackAccent],-X+0.2,X-0.2,-Y+0.2,Front+(bTerrace ? 1.1 : 0.25),7.1,7.45);
    const int32 Bays=FMath::RoundToInt32((2.0*X-1.6)/2.6);
    for (int32 I=0; I<Bays; ++I)
    {
        const double C=-X+0.8+(I+0.5)*(2.0*X-1.6)/Bays;
        F.Box(B[BackGlass],C-1.12,C+1.12,Front,Front+0.05,4.35,6.85);
        if (I%3!=1) { F.Box(B[BackGlass],C-1.12,C+1.12,Front,Front+0.05,1.0,2.9); }
        else { F.Box(B[BackMetal],C-0.8,C+0.8,Front,Front+0.06,0.12,2.6); }
        F.Box(B[BackGlass],C-0.9,C+0.9,-Y+0.35,-Y+0.4,4.9,6.4);
    }
    if (bTerrace)
    {
        for (double P=-X+0.5; P<=X-0.4; P+=(2.0*X-1.0)/6.0)
        {
            F.Box(B[BackMetal],P-0.08,P+0.08,Y-0.45,Y-0.29,0.12,3.6);
            F.Box(B[BackMetal],P-0.04,P+0.04,Y-0.34,Y-0.26,3.95,5.0);
        }
        F.Box(B[BackMetal],-X+0.4,X-0.4,Y-0.34,Y-0.26,4.95,5.02);
        F.Box(B[BackGlass],-X+0.4,X-0.4,Y-0.31,Y-0.29,4.1,4.9);
        for (double C : {-9.0,-3.0,3.0,9.0})
        {
            F.Box(B[BackMetal],C-0.04,C+0.04,Y-1.75,Y-1.67,3.95,6.2);
            F.Taper(B[BackWall],C,Y-1.71,6.0,6.5,1.25,1.25,0.08,0.08,6);
        }
    }
    else
    {
        F.Box(B[BackMetal],-X+3.0,-X+6.5,-2.5,1.0,7.45,8.5);
        F.Box(B[BackMetal],X-8.0,X-5.5,-2.0,0.5,7.45,8.3);
        F.Taper(B[BackWall],X-3.0,0.0,7.45,8.55,0.12,0.12,0.85,0.85,6);
    }
}

void BuildBackdropBuildings(const FTrackGeometry& Track,FVenueScene& Scene,AActor* Actor,UProceduralMeshComponent* Parent,
    UMaterialInterface* Structure,UMaterialInterface* Master)
{
    using namespace VenueBackdrop;
    if (FParse::Param(FCommandLine::Get(),TEXT("SimAppNoBackdropWoods"))) { return; }
    struct FNeighbourhood { int32 Key; FBatch Batch[BackParts]; };
    TArray<TUniquePtr<FNeighbourhood>> Groups;
    int32 Built=0, Skipped=0, Triangles=0;
    for (const FBuilding& Site : Buildings)
    {
        FFixture F=At(Track,Site.S,Site.T);
        // +Y toward the road on either side. Buildings in the paddock face it (and so the pits) too.
        if (Site.T>0.0) { F.Along=-F.Along; F.Across=-F.Across; }
        const FBackdropGround Ground=BackdropGround(Scene,F,Site.HalfX,Site.HalfY);
        if (!Ground.bOk) { ++Skipped; continue; }
        F.Origin.Z=Ground.Floor;
        const int32 Key=FMath::FloorToInt32(Site.S/300.0)*2+(Site.T>0.0 ? 1 : 0);
        TUniquePtr<FNeighbourhood>* Found=Groups.FindByPredicate([&](const TUniquePtr<FNeighbourhood>& G) { return G->Key==Key; });
        if (!Found) { Found=&Groups.Add_GetRef(MakeUnique<FNeighbourhood>()); (*Found)->Key=Key; }
        FBatch* B=(*Found)->Batch;
        switch (Site.Kind)
        {
        case Kiosk: BackdropKiosk(B,F,Ground.Skirt); break;
        case Toilets: BackdropToilets(B,F,Ground.Skirt); break;
        case LightTower: BackdropLightTower(B,F,Ground.Skirt); break;
        case MediaCentre: BackdropPavilion(B,F,Ground.Skirt,Site.HalfX,Site.HalfY,false); break;
        case Hospitality: BackdropPavilion(B,F,Ground.Skirt,Site.HalfX,Site.HalfY,true); break;
        }
        // The camera sight model sees the roof edges. Light masts are thin and are left out, like the fences.
        if (Site.Kind!=LightTower)
            for (double Y : {-Site.HalfY,Site.HalfY})
                Scene.AddSightBarrier(F.Point(-Site.HalfX,Y,Site.Tall),F.Point(Site.HalfX,Y,Site.Tall));
        ++Built;
    }
    const FLinearColor Palette[BackParts]={{0.56f,0.55f,0.51f},{0.10f,0.16f,0.21f},{0.21f,0.22f,0.23f},{0.030f,0.046f,0.058f},
        {0.030f,0.17f,0.20f},{0.16f,0.17f,0.18f},{0.62f,0.62f,0.58f}};
    for (const TUniquePtr<FNeighbourhood>& G : Groups)
    {
        UProceduralMeshComponent* Mesh=NewObject<UProceduralMeshComponent>(Actor,*FString::Printf(TEXT("BackdropBuildings%d"),G->Key));
        Mesh->SetupAttachment(Parent);
        Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Mesh->SetCastShadow(false);
        Mesh->SetCullDistance(90000.0f);
        Mesh->RegisterComponent();
        for (int32 I=0; I<BackParts; ++I)
        {
            const FBatch& Part=G->Batch[I];
            if (Part.Vertices.IsEmpty()) { continue; }
            Mesh->CreateMeshSection_LinearColor(I,Part.Vertices,Part.Indices,Part.Normals,{},{},{},false);
            const bool bWeathered=Structure && I!=BackGlass && I!=BackLamp;
            UMaterialInstanceDynamic* M=UMaterialInstanceDynamic::Create(bWeathered ? Structure : Master,Mesh);
            M->SetVectorParameterValue(TEXT("BaseColor"),Palette[I]);
            M->SetScalarParameterValue(TEXT("Roughness"),I==BackGlass ? 0.18f : 0.80f);
            M->SetScalarParameterValue(TEXT("Metallic"),0.0f);
            if (bWeathered) { M->SetScalarParameterValue(TEXT("Mode"),1.0f); M->SetScalarParameterValue(TEXT("Weather"),1.0f); }
            Mesh->SetMaterial(I,M);
            Triangles+=Part.Indices.Num()/3;
        }
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue backdrop buildings=%d skipped=%d groups=%d triangles=%d"),
        Built,Skipped,Groups.Num(),Triangles);
}
