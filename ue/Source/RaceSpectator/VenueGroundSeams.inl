// Seams between the ground layers (-SimAppLegacyGroundSeams: before; docs/course-ground/2026-12-29). Drawing only: the wheel
// surface, collision and heights the cars use are not touched. Included by TrackMesh.cpp after VenueRoadEdge.inl.
namespace GroundSeams
{
    // The verge stops just behind the face of the wall instead of running on to its full 14 m, where the wall stands
    // nearer. Not beside the pits: there the strip also closes the ground under the lane and the buildings.
    double VergeEdge(const FTrackGeometry& Track,const FTrackStation& St,double Offset,bool bLeft)
    {
        if (!CourseLook::GroundSeams()) { return Offset; }
        for (const FVenueSurfaceStrip& Strip : Track.VenueSurfaces)
            if (Strip.bOverlay && Strip.bLeft==bLeft && Strip.Start<=St.S && St.S<Strip.End) { return Offset; }
        FVector3d Foot;
        if (!Track.WallFoot(bLeft,St.S,Foot)) { return Offset; }
        return FMath::Min(Offset,FMath::Abs(FVector3d::DotProduct(Foot-St.Pos,St.Lateral))+.10);
    }

    struct FPitGround { FStrip Grass; TArray<FVector2D> UV; };

    // Ground behind the pit lane. Wide pieces hold the buildings: paved up to a strip of grass along the wall. Narrow ones
    // carry on the verge. UV.x is metres from the pavement, as on the verge; without it the whole piece looked like the
    // bare soil of a road shoulder.
    void AddPitGround(const FVenueSurfaceQuad& Q,FStrip& Paving,FPitGround& Out)
    {
        constexpr double GrassM=5., NarrowM=12., WideM=24.;
        const auto Paved=[](double W) { return FMath::Clamp((W-NarrowM)/(WideM-NarrowM),0.,1.)*FMath::Max(0.,W-GrassM); };
        const double W0=FVector3d::Dist(Q.P[0],Q.P[1]), W1=FVector3d::Dist(Q.P[2],Q.P[3]), P0=Paved(W0), P1=Paved(W1);
        const FVector A=UePos(Q.P[0]), B=UePos(Q.P[1]), C=UePos(Q.P[2]), D=UePos(Q.P[3]), N0=UeVec(Q.N[0]), N1=UeVec(Q.N[2]);
        const FVector S0=FMath::Lerp(A,B,P0/FMath::Max(W0,.01)), S1=FMath::Lerp(C,D,P1/FMath::Max(W1,.01));
        if (P0+P1>0.) { Paving.AddQuad(A,S0,C,S1,N0,N1); }
        Out.Grass.AddQuad(S0,B,S1,D,N0,N1);
        const double E0=P0>.5 ? 0. : 3., E1=P1>.5 ? 0. : 3.;
        Out.UV.Append({{E0,0.},{E0+W0-P0,0.},{E1,0.},{E1+W1-P1,0.}});
    }

    // Turf from the end line of a strip (inner to outer edge, from the share From on) 1.2 m outward, sinking from the lift of
    // the rounded turf into the verge, which lies up to a few cm lower: an edge above it showed as a dark line.
    void Flap(FStrip& Turf,const FVector3d& Inner,const FVector3d& Outer,const FVector3d& Along,double From)
    {
        const FVector3d A=FMath::Lerp(Inner,Outer,From), Out=Along.GetSafeNormal()*1.2;
        const int32 K=Turf.Verts.Num();
        Turf.Verts.Append({UePos(A)+FVector(0.,0.,2.3),UePos(Outer)+FVector(0.,0.,2.3),UePos(Outer+Out)+FVector(0.,0.,-15.),UePos(A+Out)+FVector(0.,0.,-15.)});
        for (int32 I=0; I<4; ++I) { Turf.Normals.Add(FVector::UpVector); }
        Turf.Tris.Append({K,K+1,K+2,K,K+2,K+1,K,K+2,K+3,K,K+3,K+2});
    }

    // Gravel and paved run-off ended in a square cut across the grass. Turf over the outer corners rounds both ends; its
    // edge wanders a little, and the bare soil of the verge material breaks it up.
    void RoundEnds(const FVenueSurfaceStrip& Surface,FStrip& Turf,TArray<FVector2D>& UV)
    {
        if (Surface.bOverlay) { return; }
        // One outline over both: it crosses the pavement in its first metres, and the gravel begins where it has crossed.
        const double Crossing=Surface.Quads.ContainsByPredicate([](const FVenueSurfaceQuad& Q) { return Q.Material==3; }) ? 3.5 : 0.;
        for (const uint8 Kind : {uint8(2),uint8(3)})
        {
            double Total=0.;
            for (const FVenueSurfaceQuad& Q : Surface.Quads) { if (Q.Material==Kind) { Total+=FVector3d::Dist(Q.P[0],Q.P[2]); } }
            const double Reach=FMath::Min(Kind==2 ? 16. : Crossing,Total/3.), Kept=Kind==2 ? 0. : .30, Skip=Kind==2 ? Crossing : 0.;
            if (Reach<1.) { continue; }
            // Share of the width that stays gravel or pavement at a distance along the strip.
            const auto Limit=[&](double Along)
            {
                const double D=FMath::Clamp((FMath::Min(Along,Total-Along)-Skip)/Reach,0.,1.);
                const double Round=FMath::Sqrt(FMath::Max(0.,1.-FMath::Square(1.-D)));
                const double Wander=.045*(FMath::Sin(Along*1.9+Surface.Start)+.6*FMath::Sin(Along*4.3+1.7*Surface.Start))*(1.-D);
                return FMath::Clamp(Kept+(1.-Kept)*Round+Wander*FMath::Min(1.,D*6.),0.,1.);
            };
            double At=0.;
            for (const FVenueSurfaceQuad& Q : Surface.Quads)
            {
                if (Q.Material!=Kind) { continue; }
                const double Len=FVector3d::Dist(Q.P[0],Q.P[2]), V0=Limit(At), V1=Limit(At+Len);
                At+=Len;
                const double Width=.5*(FVector3d::Dist(Q.P[0],Q.P[1])+FVector3d::Dist(Q.P[2],Q.P[3]));
                if (Len<.01 || Width<.06 || FMath::Min(V0,V1)>.995) { continue; }
                const FVector2D Shape[]={{0.,V0},{1.,V1},{1.,1.},{0.,1.}};
                const int32 First=Turf.Verts.Num();
                FRoadEdgeArt::Patch(Turf,Q,MakeArrayView(Shape),2.3);
                // The verge ends a hair before the strip: the first and the last piece run on over it.
                if (At-Len<.01) { Flap(Turf,Q.P[0],Q.P[1],Q.P[0]-Q.P[2],V0); }
                if (Total-At<.01) { Flap(Turf,Q.P[2],Q.P[3],Q.P[2]-Q.P[0],V1); }
                const FVector2D O(UePos(Q.P[0])), Run=(FVector2D(UePos(Q.P[2]))-O).GetSafeNormal();
                for (int32 I=First; I<Turf.Verts.Num(); ++I)
                {
                    const FVector2D R=(FVector2D(Turf.Verts[I])-O)*.01;
                    const double Edge=FMath::Lerp(V0,V1,FMath::Clamp(FVector2D::DotProduct(R,Run)/Len,0.,1.))*Width;
                    // Where nothing of the gravel is left there is no edge for soil to gather along.
                    UV.Emplace(FMath::Max(0.,FMath::Abs(FVector2D::CrossProduct(Run,R))-Edge)+(Edge<.02*Width ? 1.5 : 0.),0.);
                }
            }
        }
    }
}
