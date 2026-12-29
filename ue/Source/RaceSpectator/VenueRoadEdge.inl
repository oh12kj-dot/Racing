// Presentation layers over the exact baked wheel-surface triangles. No
// collision meshes, contact sampling, friction or track limits are changed.
enum ERoadEdgePart { DrainConcrete, DrainIron, DrainSlots, KerbRubber, KerbScuff, GravelDust, GravelDarker, AsphaltPatina, RoadEdgeParts };

struct FRoadEdgeCounts
{
    int32 Areas=0, Channels=0, Grates=0, Marks=0, Gravel=0, Patina=0, Excursions=0, Scattered=0;
};
struct FRoadEdgeArt
{
    FStrip Parts[RoadEdgeParts];
    FRoadEdgeCounts Counts;

    static FVector Point(const FVenueSurfaceQuad& Q,const FVector2D& P,bool bFirst,double LiftCm)
    {
        const FVector3d A=bFirst ? Q.P[0] : Q.P[3];
        const FVector3d X=bFirst ? Q.P[2]-A : A-Q.P[1];
        const FVector3d Y=bFirst ? Q.P[1]-A : A-Q.P[2];
        return UePos(A+X*(bFirst ? P.X : P.X-1.0)+Y*(bFirst ? P.Y : P.Y-1.0))+FVector(0,0,LiftCm);
    }

    // U is along the lap; V is across the band, inner to outer. Clip each
    // overlay against the base mesh's B-C diagonal before triangulation.
    // Corner-only bilerp would cut across a banked, non-planar surface.
    static bool Patch(FStrip& Out,const FVenueSurfaceQuad& Q,const TArrayView<const FVector2D>& Shape,double LiftCm)
    {
        for(const FVector2D& P:Shape)
            if(P.X<0 || P.X>1 || P.Y<0 || P.Y>1) { return false; }
        bool bAdded=false;
        for (bool bFirst : {true,false})
        {
            TArray<FVector2D,TInlineAllocator<8>> Fragment;
            const auto Plane=[bFirst](const FVector2D& P) { return (1.0-P.X-P.Y)*(bFirst ? 1.0 : -1.0); };
            for (int32 I=0; I<Shape.Num(); ++I)
            {
                const FVector2D A=Shape[I], B=Shape[(I+1)%Shape.Num()];
                const double X=Plane(A), Y=Plane(B);
                if (X>=0) { Fragment.Add(A); }
                if ((X<0 && Y>0) || (X>0 && Y<0)) { Fragment.Add(FMath::Lerp(A,B,X/(X-Y))); }
            }
            if (Fragment.Num()<3) { continue; }
            const FVector A=Point(Q,Fragment[0],bFirst,LiftCm);
            for(int32 I=1; I+1<Fragment.Num(); ++I)
            {
                const FVector B=Point(Q,Fragment[I],bFirst,LiftCm), C=Point(Q,Fragment[I+1],bFirst,LiftCm);
                FVector N=FVector::CrossProduct(B-A,C-A).GetSafeNormal();
                if (N.IsNearlyZero()) { continue; }
                if (N.Z<0) { N=-N; }
                const int32 K=Out.Verts.Num();
                Out.Verts.Append({A,B,C}); Out.Normals.Append({N,N,N});
                Out.Tris.Append({K,K+1,K+2,K,K+2,K+1});
                bAdded=true;
            }
        }
        return bAdded;
    }

    static bool Rect(FStrip& Out,const FVenueSurfaceQuad& Q,double U0,double U1,double V0,double V1,double Lift)
    {
        if (U1<=U0 || V1<=V0) { return false; }
        const FVector2D Box[]={{U0,V0},{U1,V0},{U1,V1},{U0,V1}};
        return Patch(Out,Q,MakeArrayView(Box),Lift);
    }
    // Pointed ends so a raked pass fades out instead of ending in a square cut.
    static bool Streak(FStrip& Out,const FVenueSurfaceQuad& Q,double U0,double U1,double V0,double V1,double Lift)
    {
        if (U1<=U0 || V1<=V0) { return false; }
        const double Um0=U0+0.22*(U1-U0), Um1=U1-0.22*(U1-U0), Vm=0.5*(V0+V1);
        const FVector2D Shape[]={{U0,Vm},{Um0,V0},{Um1,V0},{U1,Vm},{Um1,V1},{Um0,V1}};
        return Patch(Out,Q,MakeArrayView(Shape),Lift);
    }
    static double Rand(uint32 N)
    {
        N=(N^(N>>16u))*0x7feb352du;
        N=(N^(N>>15u))*0x846ca68bu;
        return double((N^(N>>16u))&0xffffu)/65535.0;
    }

    void AddRunoff(const FVenueSurfaceStrip& Surface, bool bLegacySurfaceMarks)
    {
        if(Surface.bOverlay) { return; } // leave all pit overlays alone
        bool bChannel=false,bTouched=false;
        int32 PavedIndex=0;
        double S=Surface.Start, CountedStation=-1.0;
        // Excursions (venue-liveliness stage 2): a car that ran wide leaves two wheel grooves curving out into
        // the gravel and back, with a little gravel thrown beside them. Up to two per gravel strip, fixed by the
        // strip's position; not tied to the race recording. -SimAppNoRunoffWear removes them.
        struct FExcursion { double D0, Len, Reach; };
        TArray<FExcursion,TInlineAllocator<2>> Excursions;
        double GravelLength=0.0;
        for (const FVenueSurfaceQuad& G : Surface.Quads)
            if (G.Material==2) { GravelLength+=FVector3d::Dist(G.P[0],G.P[2]); }
        static const bool bRunoffWear=!FSimAppOptions::Get().bNoRunoffWear;
        if (bRunoffWear && !bLegacySurfaceMarks && GravelLength>40.0)
        {
            const uint32 Seed=static_cast<uint32>(Surface.Start*131.0)+(Surface.bLeft ? 7u : 3u);
            for (int32 E=0; E<2; ++E)
            {
                if (Rand(Seed+E*977u)<(E==0 ? 0.30 : 0.70)) { continue; }
                const double Len=14.0+10.0*Rand(Seed+E*977u+1u);
                Excursions.Add({6.0+(GravelLength-Len-12.0)*Rand(Seed+E*977u+2u),Len,2.2+2.8*Rand(Seed+E*977u+3u)});
            }
            Counts.Excursions+=Excursions.Num();
        }
        const bool bScatter=VenueGround::Varied() && !bLegacySurfaceMarks && GravelLength>40.0;
        double GravelAt=0.0;
        for(int32 I=0; I<Surface.Quads.Num(); ++I)
        {
            const FVenueSurfaceQuad& Q=Surface.Quads[I];
            const double GravelQuadStart=GravelAt;
            if (Q.Material==2) { GravelAt+=FVector3d::Dist(Q.P[0],Q.P[2]); }
            const double Width=0.5*(FVector3d::Dist(Q.P[0],Q.P[1])+FVector3d::Dist(Q.P[2],Q.P[3]));
            if (Width<0.06) { continue; }
            const uint32 Pattern=static_cast<uint32>(Surface.Start*97+I*11);
            if(Q.Material==3 && Width>2.0)
            {
                // A covered gutter on the paved side of the gravel boundary;
                // its cast iron grates and slots are thin surface treatments.
                const double Inner=1.0-0.50/Width, Outer=1.0-0.12/Width;
                bTouched|=Rect(Parts[DrainConcrete],Q,0.0,1.0,Inner,Outer,1.0);
                bChannel=true;
                const double Len=FVector3d::Dist(Q.P[1],Q.P[3]);
                if(Len>0.005)
                {
                    // 0.96 m inspection covers every 16 m, clipped to each
                    // exported run-off quad so they continue across its seams.
                    const double Centre=Surface.Start+4.0+16.0*FMath::RoundToDouble((S-Surface.Start-4.0)/16.0);
                    const auto RunRect=[&](FStrip& Part,double Start,double End,double V0,double V1,double Lift)
                    {
                        return Rect(Part,Q,FMath::Clamp((Start-S)/Len,0.0,1.0),FMath::Clamp((End-S)/Len,0.0,1.0),V0,V1,Lift);
                    };
                    if (RunRect(Parts[DrainIron],Centre-0.48,Centre+0.48,Inner+0.045/Width,Outer-0.045/Width,1.45))
                    {
                        if(CountedStation!=Centre) { ++Counts.Grates; CountedStation=Centre; }
                        for(int32 Slot=-3; Slot<=3; ++Slot)
                            RunRect(Parts[DrainSlots],Centre+Slot*0.123-0.030,Centre+Slot*0.123+0.030,
                                    Inner+0.082/Width,Outer-0.082/Width,1.90);
                    }
                    S+=Len;
                }
                if (bScatter && Len>0.05)
                {
                    // Gravel dragged back onto the paved edge at the corner exit: small stones and thin dust,
                    // thickest at the gravel itself and gone 0.6 m in. A stain only: no height, no collision.
                    const double Along=double(I)/Surface.Quads.Num();
                    const double Dense=FMath::Clamp((Along-0.45)/0.20,0.0,1.0)*FMath::Clamp((1.0-Along)/0.12,0.0,1.0);
                    const int32 Stones=FMath::FloorToInt(Len*16.0*Dense+Rand(Pattern+200));
                    for (int32 K=0; K<Stones; ++K)
                    {
                        const uint32 Key=Pattern*31u+static_cast<uint32>(K)*7u+401u;
                        const double In=0.48*FMath::Pow(Rand(Key),2.2), Size=0.04+0.05*Rand(Key+1u);
                        const double U=Rand(Key+2u), Du=0.5*Size*(0.8+0.6*Rand(Key+3u))/Len, Dv=0.5*Size/Width;
                        const double V=1.0-(In+0.5*Size+0.004)/Width;
                        const FVector2D Stone[]={{U-Du,V-0.3*Dv},{U-0.2*Du,V-Dv},{U+Du,V-0.2*Dv},{U+0.4*Du,V+Dv}};
                        Counts.Scattered+=Patch(Parts[Rand(Key+4u)>0.35 ? GravelDust : GravelDarker],Q,MakeArrayView(Stone),1.2) ? 1 : 0;
                    }
                    if (Rand(Pattern+210)<0.62*Dense)
                    {
                        const double Deep=(0.08+0.34*Rand(Pattern+211))/Width, U0=0.05+0.25*Rand(Pattern+212), U1=0.70+0.25*Rand(Pattern+213);
                        const double Edge=1.0-0.002/Width;
                        const FVector2D Drift[]={{U0,Edge},{FMath::Lerp(U0,U1,0.35),1.0-Deep},{FMath::Lerp(U0,U1,0.6),1.0-0.7*Deep},{U1,Edge}};
                        Counts.Scattered+=Patch(Parts[GravelDust],Q,MakeArrayView(Drift),1.15) ? 1 : 0;
                    }
                }
                if (++PavedIndex%7==0 && !CourseLook::GroundSeams()) // plain plates: they stayed dry in the rain
                {
                    const double D=0.71+0.15*Rand(Pattern);
                    const FVector2D F[]={{0.12,D-0.06},{0.76,D-0.042},{0.92,D+0.038},{0.16,D+0.022}};
                    Counts.Patina+=Patch(Parts[AsphaltPatina],Q,MakeArrayView(F),0.8) ? 1 : 0;
                }
            }
            // Textured gravel already has its own wear and broken aggregate.
            // Flat overlays would imprint repeated triangles along the edge.
            else if(bLegacySurfaceMarks && Q.Material==2 && Width>3.0)
            {
                // Keep the hard physical edge. Broken, lightly discoloured
                // gravel patches give it an uneven-looking transition.
                const double V0=0.016+0.033*Rand(Pattern+19), V1=V0+0.026+0.032*Rand(Pattern+42);
                if (Rand(Pattern+9)>0.22)
                {
                    const FVector2D Dust[]={{0.06,V0},{0.94,V0+0.013},{0.92,V1},{0.16,V1+0.014}};
                    Counts.Gravel+=Patch(Parts[GravelDust],Q,MakeArrayView(Dust),0.90) ? 1 : 0;
                }
                if (Rand(Pattern+51)>0.25)
                {
                    const double V=0.14+0.76*Rand(Pattern+101);
                    const FVector2D Grain[]={{0.10,V},{0.72,V-0.008},{0.94,V+0.006},{0.36,V+0.022}};
                    Counts.Gravel+=Patch(Parts[GravelDarker],Q,MakeArrayView(Grain),0.90) ? 1 : 0;
                }
            }
            else if(!bLegacySurfaceMarks && Q.Material==2 && Width>3.0)
            {
                const double QuadLen=FVector3d::Dist(Q.P[0],Q.P[2]);
                for (const FExcursion& X : Excursions)
                {
                    const double A=FMath::Max(GravelQuadStart,X.D0), B=FMath::Min(GravelQuadStart+QuadLen,X.D0+X.Len);
                    if (B-A<0.05 || QuadLen<0.05) { continue; }
                    // Metres out from the inner (road-side) edge along the excursion, and the two wheel tracks.
                    const auto Out=[&](double D) { return 0.25+X.Reach*FMath::Pow(FMath::Sin(UE_PI*FMath::Clamp((D-X.D0)/X.Len,0.0,1.0)),0.7); };
                    const int32 Steps=FMath::Max(1,FMath::CeilToInt((B-A)/1.0));
                    for (int32 K=0; K<Steps; ++K)
                    {
                        const double D0=FMath::Lerp(A,B,double(K)/Steps), D1=FMath::Lerp(A,B,double(K+1)/Steps);
                        const double U0=(D0-GravelQuadStart)/QuadLen, U1=(D1-GravelQuadStart)/QuadLen;
                        for (const double Wheel : {0.0,1.55})
                        {
                            const double V0=(Out(D0)+Wheel)/Width, V1=(Out(D1)+Wheel)/Width, Groove=0.24/Width, Spill=0.14/Width;
                            if (FMath::Max(V0,V1)+Groove+Spill>0.97) { continue; }
                            const FVector2D Rut[]={{U0,V0},{U1,V1},{U1,V1+Groove},{U0,V0+Groove}};
                            Patch(Parts[GravelDarker],Q,MakeArrayView(Rut),0.95);
                            const FVector2D Thrown[]={{U0,V0+Groove},{U1,V1+Groove},{U1,V1+Groove+Spill},{U0,V0+Groove+Spill}};
                            Patch(Parts[GravelDust],Q,MakeArrayView(Thrown),0.93);
                        }
                    }
                }
                // Textured gravel: short raked passes left by a maintenance
                // vehicle (a groove with a pale ridge beside it) and a thin
                // pale deposit against the outer edge. Positions are
                // deterministic per quad and change at each seam, so the
                // result reads as separate passes, not a repeated pattern.
                if(Rand(Pattern+7)>0.40)
                {
                    const int32 Lines=2+static_cast<int32>(Rand(Pattern+8)*2.99);
                    const double U0=0.03+0.12*Rand(Pattern+14), U1=0.80+0.17*Rand(Pattern+15);
                    const double Base=0.16+0.50*Rand(Pattern+9);
                    for(int32 K=0; K<Lines; ++K)
                    {
                        const double V=Base+K*0.36/Width;
                        if(V+0.12/Width>0.88) { break; }
                        const double A=U0+0.04*Rand(Pattern+60+K), B=U1-0.06*Rand(Pattern+70+K);
                        Counts.Gravel+=Streak(Parts[GravelDarker],Q,A,B,V,V+0.055/Width,0.9) ? 1 : 0;
                        Streak(Parts[GravelDust],Q,A,B,V+0.09/Width,V+0.15/Width,0.9);
                    }
                }
                if(Rand(Pattern+33)>0.70)
                    Counts.Gravel+=Streak(Parts[GravelDust],Q,0.10+0.2*Rand(Pattern+34),0.60+0.3*Rand(Pattern+35),
                                        1.0-(0.30+0.25*Rand(Pattern+36))/Width,1.0-0.06/Width,0.9) ? 1 : 0;
            }
            // Textured curbs already have varied paint abrasion; no hard-edged duplicate marks.
            else if (bLegacySurfaceMarks && Q.Material<=1 && Width>0.10 && Rand(Pattern)>0.56)
            {
                const double V=0.27+0.33*Rand(Pattern+13);
                const bool bRubber=Rand(Pattern+31)>0.26;
                const double U=0.07+0.14*Rand(Pattern+12),UE=0.65+0.32*Rand(Pattern+45);
                const FVector2D Scuff[]={{U,V},{UE,V+0.094},{UE-0.043,V+0.21},{U+0.005,V+0.137}};
                const double Lift=bRubber ? 0.80 : 0.92;
                Counts.Marks+=Patch(Parts[bRubber ? KerbRubber : KerbScuff],Q,MakeArrayView(Scuff),Lift) ? 1 : 0;
            }
            bTouched=true;
        }
        Counts.Areas+=bTouched ? 1 : 0;
        Counts.Channels+=bChannel ? 1 : 0;
    }
};
