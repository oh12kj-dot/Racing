struct FTerrainGrid { FVector2D Origin; double TerrainStep; int32 NX, NY; };

FLinearColor TerrainTint(const FTerrainGrid& Grid,const FMesh& Turf,const FVector& P)
{
    // The colours of the terrain grid (its vertices come first in the mesh), spread as over its two triangles.
    const double U=(P.X-Grid.Origin.X)/Grid.TerrainStep, V=(P.Y-Grid.Origin.Y)/Grid.TerrainStep;
    const int32 I=FMath::Clamp(FMath::FloorToInt(U),0,Grid.NX-2), J=FMath::Clamp(FMath::FloorToInt(V),0,Grid.NY-2), K=J*Grid.NX+I;
    const float A=float(U-I), B=float(V-J);
    const FLinearColor &SW=Turf.Color[K], &SE=Turf.Color[K+1], &NW=Turf.Color[K+Grid.NX], &NE=Turf.Color[K+Grid.NX+1];
    return B<=A ? SW+(SE-SW)*A+(NE-SE)*B : SW+(NE-NW)*A+(NW-SW)*B;
}

// Grass behind the hairpin wall (-SimAppLegacyGroundSeams: before). The two walls stand up to 86 cm above the terrain there and close
// to each other, so the terrain between them read as holes and ledges. One sheet from wall foot to wall foot replaces
// that; at its open end it runs down into the terrain. It carries the terrain's own colours and material.
void AddHairpinInfield(const FTrackGeometry& Track,const FVenueScene& Scene,const FTerrainGrid& Grid,FMesh& Turf)
{
    if (!CourseLook::GroundSeams() || !Track.IsAoyamaRing()) { return; }
    constexpr double ApexS=3329.5, LengthM=132., OpenM=40., StepM=2.;
    constexpr int32 Across=20;
    const int32 Rows=FMath::RoundToInt(LengthM/StepM), First=Turf.V.Num();
    for (int32 R=0; R<=Rows; ++R)
    {
        const double D=FMath::Max(R*StepM,.2);
        FVector3d A,B;
        if (!Track.WallFoot(true,ApexS-D,A) || !Track.WallFoot(true,ApexS+D,B)) { Turf.V.SetNum(First); Turf.Color.SetNum(First); Turf.UV.SetNum(First); return; }
        const double Down=LandBlend((D-(LengthM-OpenM))/OpenM);
        for (int32 C=0; C<=Across; ++C)
        {
            FVector P=ToUeCm(FMath::Lerp(A,B,double(C)/Across));
            const double Land=Scene.Height(P.X,P.Y);
            P.Z=FMath::Max(FMath::Lerp(P.Z-5.,Land,Down),Land+(R==Rows ? -3. : 4.));
            Turf.V.Add(P);
            Turf.Color.Add(TerrainTint(Grid,Turf,P));
            Turf.UV.Add(FVector2D(P.X,P.Y)*.01);
        }
    }
    const auto At=[&](int32 R,int32 C) -> const FVector& { return Turf.V[First+FMath::Clamp(R,0,Rows)*(Across+1)+FMath::Clamp(C,0,Across)]; };
    for (int32 R=0; R<=Rows; ++R)
        for (int32 C=0; C<=Across; ++C)
        {
            const FVector N=FVector::CrossProduct(At(R+1,C)-At(R-1,C),At(R,C+1)-At(R,C-1)).GetSafeNormal(1.e-8,FVector::UpVector);
            Turf.Normal.Add(N.Z<0. ? -N : N);
            if (R==Rows || C==Across) { continue; }
            const int32 K=First+R*(Across+1)+C, Up=K+Across+1;
            // The same winding as the terrain grid: clockwise from above.
            const bool bFlip=FVector::CrossProduct(Turf.V[Up]-Turf.V[K],Turf.V[Up+1]-Turf.V[K]).Z>0.;
            if (bFlip) { Turf.Tri.Append({K,Up+1,Up,K,K+1,Up+1}); }
            else { Turf.Tri.Append({K,Up,Up+1,K,Up+1,K+1}); }
        }
}
