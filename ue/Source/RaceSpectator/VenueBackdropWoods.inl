// Woods behind the existing landscape (venue-liveliness-2, J), in the places VenueBackdropSites.h names.
// Included in VenueScene.cpp's anonymous namespace. One component per wood: no collision, no shadow, not drawn
// beyond 900 m. -SimAppNoBackdropWoods removes the woods and the buildings.
void AddBackdropWoods(AActor* Actor,UProceduralMeshComponent* Parent,UMaterialInterface* Master,
    const FVenueScene& Scene,const FTrackGeometry& Track,const TArray<FVector>& Reference)
{
    if (FParse::Param(FCommandLine::Get(),TEXT("SimAppNoBackdropWoods"))) { return; }
    int32 Trees=0, Triangles=0, Components=0;
    for (int32 I=0; I<UE_ARRAY_COUNT(VenueBackdrop::Woods); ++I)
    {
        const VenueBackdrop::FWoods& Wood=VenueBackdrop::Woods[I];
        FMesh M[PlantMaterialCount];
        TArray<FVector2D> Roots;
        const uint32 Seed=90407u+15731u*I;
        for (int32 J=0; J<Wood.Trees*14 && Roots.Num()<Wood.Trees; ++J)
        {
            const uint32 Key=Seed+613u*J;
            const double S=FMath::Lerp(Wood.From,Wood.To,Unit(Key));
            const double T=FMath::Lerp(Wood.Near,Wood.Far,FMath::Pow(Unit(Key+71u),0.8));
            FVector Root=Track.ToUe(S,Wood.bLeft ? T : -T);
            // Clumps and gaps, not an even plantation.
            if (LandNoise(Root.X,Root.Y,3600.,1553u)<0.30+0.22*Unit(Key+5u)) { continue; }
            const FVector2D XY(Root.X,Root.Y);
            if (Roots.ContainsByPredicate([&](const FVector2D& Other) { return FVector2D::DistSquared(XY,Other)<FMath::Square(470.0); }))
                { continue; }
            if (Reference.ContainsByPredicate([&](const FVector& Road) {
                return FVector::DistSquared2D(Root,Road)<FMath::Square(100.0*VenueBackdrop::WoodsRoadClearM+300.0); })) { continue; }
            Root.Z=Scene.Height(Root.X,Root.Y)-12.0;
            if (!FMath::IsFinite(Root.Z) || Root.Z<-1.0e8) { continue; }
            const double H=100.0*VenueBackdrop::WoodsTallestM*(0.56+0.40*Unit(Key+22u)), R=H*(0.23+0.11*Unit(Key+33u));
            if (Unit(Key+501u)<0.07) { PlantColumn(M,Root,H,R*0.6,Key,false); }
            else if (Unit(Key+92u)<Wood.PineShare) { PlantPine(M,Root,H,R*0.9,Key,false); }
            else { PlantBroad(M,Root,H,R*1.15,Key,false); }
            Roots.Add(XY);
        }
        if (Roots.IsEmpty()) { continue; }
        UProceduralMeshComponent* Mesh=NewObject<UProceduralMeshComponent>(Actor,*FString::Printf(TEXT("BackdropWoods%d"),I));
        Mesh->SetupAttachment(Parent);
        Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Mesh->SetCastShadow(false);
        Mesh->SetCullDistance(90000.0f);
        Mesh->RegisterComponent();
        AddPlantMeshes(Mesh,Master,M,0,Triangles);
        Trees+=Roots.Num();
        ++Components;
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue backdrop woods=%d trees=%d triangles=%d"),Components,Trees,Triangles);
}
