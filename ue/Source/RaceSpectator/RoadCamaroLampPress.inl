// Members of FGmRoadCoach: local optical carrier coordinates, outward/up.
// MY24 ZL1 1LE, standard lamps (not the deleted bumper-mounted DRLs).
// Source: same unmodified manual example, VIN ending 118333; axial/low quarter.
    struct FCamLampXY { double X,Y; };
    inline static constexpr FCamLampXY CamaroEyeRim[] = {
        {+0.97879,+1.17560}, {+0.83472,+1.17560}, {+0.54185,+1.17560}, {+0.18376,+0.92473},
        {-0.17762,+0.74607}, {-0.53680,+0.62720}, {-0.90415,+0.56589}, {-1.03106,+0.33102},
        {-1.11541,-0.07383}, {-1.10093,-0.46020}, {-0.90661,-0.62315}, {-0.71019,-0.74671},
        {-0.31225,-1.06620}, {-0.09596,-1.10208}, {+0.17887,-1.00273}, {+0.49473,-0.83094},
        {+0.65310,-0.63531}, {+0.76190,-0.33223}, {+0.84279,+0.23616},
    };
    inline static constexpr FCamLampXY CamaroEyeGuide[] = {
        {+0.86896,+0.91963}, {+0.79524,+0.49741}, {+0.73117,+0.10811}, {+0.66694,-0.26278},
        {+0.60744,-0.48514}, {+0.46599,-0.65512}, {+0.25127,-0.79520}, {+0.00582,-0.90111},
        {-0.13874,-0.93265}, {-0.26840,-0.91220}, {-0.45438,-0.77122}, {-0.61084,-0.62408},
        {-0.72411,-0.53148},
    };
    static FVector2D CamaroEyeBoundary(double U,double V)
    {
        const double Len=FMath::Sqrt(U*U+V*V);
        if(Len<1.e-10) return {0.,0.};
        const double X0=U/Len,Y0=V/Len;
        double First=1.e10;
        constexpr int Count=sizeof(CamaroEyeRim)/sizeof(*CamaroEyeRim);
        for(int K=0;K<Count;++K)
        {
            const auto& A=CamaroEyeRim[K]; const auto& B=CamaroEyeRim[(K+1)%Count];
            const double Dx=B.X-A.X,Dy=B.Y-A.Y,Den=X0*Dy-Y0*Dx;
            if(FMath::Abs(Den)<1.e-12) continue;
            const double T=(A.X*Dy-A.Y*Dx)/Den, E=(A.X*Y0-A.Y*X0)/Den;
            if(T>0. && E>=-1.e-9 && E<=1.+1.e-9) First=FMath::Min(First,T);
        }
        const double Scale=First<1.e9?First:1.;
        return {U*Scale,V*Scale};
    }
    // Stamped inboard passive reflecting bay, not a second headlight projector.
    // The outer clear cover, body paint, dark gutter and vehicle lights remain unchanged.
    inline static constexpr FCamLampXY CamaroReflectorBay[4] = {
        {-.3369,.3261},{-.8028,.3337},{-.9639,-.2821},{-.4806,-.2145}
    };
    template<class SeatFn>
    void CamaroInboardReflector(SeatFn Seat)
    {
        static constexpr int Cells=6;
        // An exposed lip, a returned top wall, then the tilted/fluted reflector floor.
        // Depths in cm behind the curved cover carrier. No light is emitted here.
        static constexpr double YRow[]={0.,.15,.65,1.};
        static constexpr double Depth[]={1.41,1.86,2.06,1.29};
        auto At=[&](int I,int J){
            const double U=double(I)/(2*Cells), V=YRow[J];
            const auto& P=CamaroReflectorBay;
            double O=FMath::Lerp(FMath::Lerp(P[0].X,P[1].X,U),FMath::Lerp(P[3].X,P[2].X,U),V);
            double H=FMath::Lerp(FMath::Lerp(P[0].Y,P[1].Y,U),FMath::Lerp(P[3].Y,P[2].Y,U),V);
            const double Rib=(I%2 && (J==1 || J==2))?.32:0.;
            return Seat(O,H)-X*(Depth[J]-Rib);
        };
        for(int I=0;I<2*Cells;++I)
        for(int J=0;J<3;++J)
        {
            const FVector A=At(I,J),B=At(I+1,J),C=At(I+1,J+1),D=At(I,J+1);
            FVector Normal=FVector::CrossProduct(B-A,D-A).GetSafeNormal();
            // End faces are mirrored, hard normals follow the actual stamped facets.
            if(FVector::DotProduct(Normal,X)<0.) Normal=-Normal;
            const int Base=Optics.Reflectors.P.Num();
            const auto Tint=J==0?FColor(125,130,137,119):Steel;
            for(const FVector& P0:{A,B,C,D}) Optics.Reflectors.Vertex(P0,Normal,Tint);
            Optics.Reflectors.Tri(Base,Base+1,Base+2); Optics.Reflectors.Tri(Base,Base+2,Base+3);
        }
    }
