#if !UE_BUILD_SHIPPING
    // The calibrated branch is strictly Development-only until native body, hands,
    // paddles and the full-frame safety/LOD gates pass. Authored reference is V17.
    #include "GT3AllCalibratedGrip.inl"
    #include "GT3RidgeMesaBodyBounds.inl"
    #include "GT3RidgeMesaNarrowCage.inl"

    const FGT3GripPose* GT3Grip(int32 Style,int32 Side)
    {for(const auto& G:GT3CalibratedGripPoses)if(G.Style==Style&&G.Side==Side)return &G;return nullptr;}

    double GT3V17Pole(int32 Style,int32 Side,double SignedWheel)
    {
        const double Neutral=Side?-.45:.12;
        const double End=SignedWheel<0.?(Style==2?(Side?-.20:-.45):(Side?-.45:-.20)):-.45;
        const double Peak=SignedWheel<0.&&Style==2?27.712457023553:50.802454742778;
        const double T=FMath::Clamp(FMath::Abs(SignedWheel)/Peak,0.,1.);
        return FMath::Lerp(Neutral,End,T*T*(3.-2.*T));
    }

    // Exact closed-grid front triangulation of the weighted molded pad.
    bool GT3V17BackCross(int32 Style,const FVector& P)
    {
        const bool Ridge=Style==2;
        const double R=(P.Z-(Ridge?GT3Style2BackZ0:GT3Style3BackZ0))/(Ridge?GT3Style2BackDZ:GT3Style3BackDZ);
        const double C=(P.Y-(Ridge?GT3Style2BackY0:GT3Style3BackY0))/(Ridge?GT3Style2BackDY:GT3Style3BackDY);
        if(R<0.||R>33.||C<0.||C>28.)return false;
        const int32 I=FMath::Min(FMath::FloorToInt(R),32),J=FMath::Min(FMath::FloorToInt(C),27);
        const double U=R-I,V=C-J;
        const auto& X=Ridge?GT3Style2BackX:GT3Style3BackX;
        const double A=X[I][J],B=X[I][J+1],D=X[I+1][J+1],E=X[I+1][J];
        const double Surface=U+V<=1.?A+(E-A)*U+(B-A)*V:D+(B-D)*(1.-U)+(E-D)*(1.-V);
        return P.X<Surface-.10;
    }

    FBox GT3TurnBox(const FBox& B,const FVector& Origin,const FQuat& Q)
    {
        FBox Result(ForceInit);
        for(int32 I=0;I<8;++I)
            Result+=Origin+Q.RotateVector(FVector((I&1)?B.Max.X:B.Min.X,(I&2)?B.Max.Y:B.Min.Y,(I&4)?B.Max.Z:B.Min.Z));
        return Result;
    }
    bool GT3TriCross(const FGT3FitTri& A,const FGT3FitTri& B)
    {
        const FVector X[]={A.A,A.B,A.C},Y[]={B.A,B.B,B.C};
        FBox XB(ForceInit),YB(ForceInit);for(int32 I=0;I<3;++I){XB+=X[I];YB+=Y[I];}
        if(!XB.Intersect(YB))return false;
        FVector P,N;
        for(int32 I=0;I<3;++I)
            if(FMath::SegmentTriangleIntersection(X[I],X[(I+1)%3],Y[0],Y[1],Y[2],P,N)
            || FMath::SegmentTriangleIntersection(Y[I],Y[(I+1)%3],X[0],X[1],X[2],P,N))return true;
        return false;
    }
    template<SIZE_T NG,SIZE_T NT> bool GT3V17CageNarrow(const FGT3FitGroup (&Groups)[NG],const FGT3FitStoredTri (&Tris)[NT],const FVector& Origin,const FQuat& Q,const FVector& AdultH)
    {
        // Cage group bounds include the original .3cm padded broad-phase.
        // AABB overlap alone is not a collision (Mesa's measured positive turn).
        // Exact rigid helmet triangles and exact original cage faces decide the
        // Development guard. This is not a claim of a .3cm narrow-phase margin.
        static const FBox HelmetLocal=[](){FBox B(ForceInit);for(const auto& HG:GT3V17HelmetGroups)B+=HG.Box;return B;}();
        const FBox Helmet=GT3TurnBox(HelmetLocal,Origin,Q);
        // Do not accept an unmeasured excursion beyond the exported cage region.
        const FBox Region(AdultH+FVector(-50.,-23.,49.),AdultH+FVector(5.,23.,91.));
        if(Helmet.Min.X<Region.Min.X||Helmet.Min.Y<Region.Min.Y||Helmet.Min.Z<Region.Min.Z||
            Helmet.Max.X>Region.Max.X||Helmet.Max.Y>Region.Max.Y||Helmet.Max.Z>Region.Max.Z)return false;
        for(const auto& CG:Groups)
        {
            if(!CG.Box.Intersect(Helmet))continue;
            for(const auto& HG:GT3V17HelmetGroups)
            {
                if(!CG.Box.Intersect(GT3TurnBox(HG.Box,Origin,Q)))continue;
                for(int32 I=HG.First;I<HG.First+HG.Count;++I)
                {
                    const FGT3FitTri T=GT3V17HelmetTris[I].Decode();
                    const FGT3FitTri R={Origin+Q.RotateVector(T.A),Origin+Q.RotateVector(T.B),Origin+Q.RotateVector(T.C)};
                    FBox B(ForceInit);B+=R.A;B+=R.B;B+=R.C;
                    if(!B.Intersect(CG.Box))continue;
                    for(int32 J=CG.First;J<CG.First+CG.Count;++J)if(GT3TriCross(R,Tris[J].Decode()))return false;
                }
            }
        }
        return true;
    }
    bool GT3V17CageClear(int32 Style,const FVector& Origin,const FQuat& Q)
    {
        return Style==2?GT3V17CageNarrow(GT3Style2CageGroups,GT3Style2CageTris,Origin,Q,FVector(-15.132923126,-28.494998932,35.771808624)):
            GT3V17CageNarrow(GT3Style3CageGroups,GT3Style3CageTris,Origin,Q,FVector(-34.,-28.286499023,39.271808624));
    }
#endif
