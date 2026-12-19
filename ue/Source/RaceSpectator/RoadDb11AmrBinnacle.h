#pragma once
namespace EuroRoad
{
    // DB11 AMR only. X is toward the bonnet; the dial stands proud of both
    // side panels under a continuous leather instrument hood. Same-car
    // driver close-up and side appearance measurements are in the guide.
    inline FVector DbClusterOval(double A,double T,double D)
    {
        const double U=FMesh::Round(FMath::Cos(A),.51), V=FMesh::Round(FMath::Sin(A),.62);
        return {43.35+D+.16*T*T*U*U+.44*T*V,
            -37.+T*14.75*U*(1.-.075*V),
            88.55+T*((V>0.?8.80:6.63)*V-(V>0.?1.27:-.34)*U*U)};
    }
    inline FVector DbDialPoint(double Y0,double Z0,double Depth=0.)
    {
        return {45.10+Depth+.067*Z0,-37.+Y0,88.18+Z0};
    }
    inline void DbAmrBinnacle(FMesh& M)
    {
        constexpr FColor Hood(34,36,40,228), Shell(25,27,30,207),
            Fuzz(17,20,24,207), TFT(15,20,26,158), Dial(13,18,23,153),
            BlackRoll(36,38,42,176), Machined(93,94,95,143), DialShadow(27,32,39,205);
        struct FEdge { double T,D; FColor Shade; };
        const FEdge Edges[]={{1.168,9.40,Hood},{1.168,4.72,Hood},{1.135,-1.40,Hood},
            {1.091,-3.26,Hood},{1.054,-3.51,Shell},{1.017,-2.72,Shell},
            {.997,-1.16,Fuzz},{.969,1.56,Fuzz},{.940,3.08,Fuzz}};
        for(int32 R=0;R<UE_ARRAY_COUNT(Edges)-1;++R)
            M.Patch(2,64,[&](int32 J,int32 K){
                const auto E=Edges[R+J];
                const double A=-UE_DOUBLE_PI*2.*K/64.;
                return DbClusterOval(A,E.T,E.D);
            },Edges[R].Shade,true);
        // An opaque side TFT panel bonded to the edge of the recess, rather
        // than a separate indicator card sitting above or below the wheel.
        M.Patch(5,64,[&](int32 J,int32 K){
            const double A=-UE_DOUBLE_PI*2.*K/64.;
            return DbClusterOval(A,FMath::Lerp(.940,.003,J/4.),3.08);
        },TFT,true);
        const auto At=[](double A,double R,double D){
            return DbDialPoint(FMath::Cos(A)*R,FMath::Sin(A)*R,D);
        };
        // The central register has a recessed face and its own turned lip.
        // The surrounding two screens remain on the deeper dash plane.
        const FEdge Gauge[]={{6.20,2.26,DialShadow},{6.20,.96,BlackRoll},
            {6.14,.23,BlackRoll},{6.00,-.18,Machined},{5.86,-.22,Machined},
            {5.72,-.11,BlackRoll},{5.44,.31,DialShadow},{5.14,.44,Dial}};
        for(int32 R=0;R<UE_ARRAY_COUNT(Gauge)-1;++R)
            M.Patch(2,64,[&](int32 J,int32 K){
                const auto E=Gauge[R+J];
                return At(-UE_DOUBLE_PI*2.*K/64.,E.T,E.D);
            },Gauge[R].Shade,true);
        M.Patch(5,64,[&](int32 J,int32 K){
            return At(-UE_DOUBLE_PI*2.*K/64.,FMath::Lerp(5.14,.002,J/4.),.44);
        },Dial,true);
    }
    inline FMesh DbAmrReadout(int32 Gear,int32 RPMBand)
    {
        FMesh M;
        constexpr FColor Faint(58,78,89,152), Light(149,197,203,62), RedStart(207,61,54,31);
        const auto P=[](double Y0,double Z0){return DbDialPoint(Y0,Z0,.35);};
        const auto Arc=[&](double A,double R){return P(R*FMath::Sin(A),R*FMath::Cos(A));};
        for(int32 I=0;I<48;++I)
        {
            const double L=2.*PI*I/48.,R=2.*PI*(I+1)/48.;
            M.Line(Arc(L,4.90),Arc(R,4.90),-X,.09,Light);
            M.Line(Arc(L,2.38),Arc(R,2.38),-X,.047,Faint);
        }
        for(int32 I=0;I<28;++I)
        {
            const double A=PI*FMath::Lerp(-.720,.720,I/27.);
            const auto Fill=I>=23?RedStart:(I*18<=FMath::Clamp(RPMBand,0,18)*27?Light:Faint);
            M.Line(Arc(A,I%3==0?4.19:4.51),Arc(A,4.78),-X,I%3==0?.108:.064,Fill);
        }
        const int32 Seg[]={63,6,91,79,102,109,125,7,127,111};
        const int32 On=Seg[FMath::Clamp(Gear,0,9)];
        // Keep the same mesh vertex count across all gear/RPM values:
        // UpdateMeshSection refreshes vertices, not the index buffer.
        const auto G=[&](int Mask,double A,double B,double C,double D){
            M.Line(P(A,B),P(C,D),-X,.19,On&Mask?Pixel:FColor(13,18,23,153));
        };
        G(1,-.69,1.37,.69,1.37); G(2,.69,1.37,.69,0.); G(4,.69,0.,.69,-1.37);
        G(8,.69,-1.37,-.69,-1.37); G(16,-.69,-1.37,-.69,0.);
        G(32,-.69,0.,-.69,1.37); G(64,-.69,0.,.69,0.);
        const double A=PI*FMath::Lerp(-.72,.72,FMath::Clamp(RPMBand,0,18)/18.);
        M.Line(Arc(A,3.68),Arc(A,4.84),-X,.19,RPMBand>=15?RedStart:Light);
        return M;
    }
}
